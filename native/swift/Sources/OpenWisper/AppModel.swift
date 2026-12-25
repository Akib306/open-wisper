import AppKit
import Combine
import Foundation
import UniformTypeIdentifiers
import WisperCore
import WisperPlatform

extension AVAudioCapture: AudioCapture {}
extension WhisperTranscriber: Transcriber {}

@MainActor final class AppModel: ObservableObject {
    let coordinator: SessionCoordinator
    let permissions: PermissionsService
    let store: SettingsStore
    let capture: AVAudioCapture
    private(set) var hotkeys: GlobalHotkey?
    @Published var settings: AppSettings
    @Published var settingsOpen = false
    @Published var notice: String?
    @Published var engineDescription = "Choose a local engine profile to get started."
    @Published var engineReady = false
    @Published var checkingEngine = false
    @Published private(set) var needsAppleDownload = false
    private var appleTranscriber: AppleLiveTranscriber?
    private let keyStore = OpenAIKeyStore()
    private var grammarClient: OpenAIGrammar?
    @Published private(set) var changingKey = false
    @Published private(set) var keyNotice: String?
    @Published var permissionRefresh = 0
    var onPhase: ((SessionPhase) -> Void)?
    var onNeedsSetup: (() -> Void)?
    private var settingsWritable = true
    private var verification: Task<Void, Never>?
    private var hashVerification: Task<String, Error>?
    private var settingsGeneration = UUID()
    private let preview: Bool

    init(profileURL: URL? = nil, preview: Bool = false, previewSession: SessionCoordinator? = nil) {
        self.preview = preview
        let store = SettingsStore()
        self.store = store
        var initial = AppSettings()
        var loadError: String?
        do { if !preview { initial = try store.load() } }
        catch { loadError = "Settings could not be loaded. Your file has been preserved. \(error.localizedDescription)" }
        if let profileURL {
            initial.engineProfilePath = profileURL.path
            initial.whisperModel = .custom
            initial.appleSpeech = nil
        } else { initial.resolveModelProfile(resources: Bundle.main.resourceURL) }
        self.settings = initial
        self.notice = loadError
        self.settingsWritable = loadError == nil
        let permissions = PermissionsService()
        self.permissions = permissions
        let capture = AVAudioCapture()
        self.capture = capture
        self.coordinator = previewSession ?? SessionCoordinator(capture: capture, transcriber: WhisperTranscriber(),
                                              permissions: permissions, delivery: AccessibilityDelivery())
        capture.onDurationLimit = { [weak coordinator] id in coordinator?.recordingLimitReached(sessionID: id) }
        coordinator.onTransition = { [weak self] phase in
            if phase == .completed, self?.coordinator.grammarIssue == .authentication {
                // Don't keep sending transcripts to a provider that rejected this key.
                self?.grammarClient = nil
                self?.keyNotice = "OpenAI rejected the key. Replace it or turn cleanup off and back on to retry."
            }
            self?.objectWillChange.send()
            self?.onPhase?(phase)
        }
        if preview {
            settings.automaticInsertion = false
            engineReady = true
            engineDescription = "UI preview · No microphone, engine, clipboard, or insertion."
        } else {
            do {
                let hotkeys = try GlobalHotkey()
                self.hotkeys = hotkeys
                hotkeys.onPress = { [weak self] in self?.toggle() }
                try hotkeys.replace(with: initial.hotkey)
            } catch { self.notice = error.localizedDescription }
            verifyEngine()
            // Resolve once per launch only for opt-in users. A Keychain
            // authorization dialog must never be part of each dictation.
            if settings.openAIGrammar == true { enableGrammar() }
            Task { [weak self] in
                do { _ = try await Task.detached(priority: .utility) { try WhisperTranscriber.recoverStaleSessions() }.value }
                catch { self?.notice = "Some old temporary audio could not be safely cleaned up. See the Swift README’s recovery instructions." }
            }
        }
    }

    var shortcutLabel: String { hotkeys?.combination?.displayName ?? settings.hotkey.displayName }
    var grammarActive: Bool { settings.openAIGrammar == true && (preview || grammarClient != nil) }

    func toggle() {
        if coordinator.phase == .recording { coordinator.stop(); return }
        guard !coordinator.phase.isActive else { return }
        guard engineReady, preview || settings.appleSpeech == appleTranscriber?.model else {
            notice = "Finish setting up the local model in Settings before recording."
            settingsOpen = true
            onNeedsSetup?()
            return
        }
        notice = nil
        var configuration = SessionConfiguration(profileURL: URL(fileURLWithPath: settings.engineProfilePath),
                                                  workerTimeout: settings.workerTimeout,
                                                  maximumDuration: settings.maximumDuration,
                                                  automaticInsertion: settings.automaticInsertion)
        configuration.liveTranscriber = appleTranscriber
        if !preview, settings.openAIGrammar == true {
            configuration.transform = { [grammarClient] text in
                guard let grammarClient else { throw GrammarError.unavailable }
                return try await grammarClient.correct(text)
            }
        }
        coordinator.start(configuration: configuration)
    }

    func cancel() { coordinator.requestCancel() }

    func enableGrammar(key: String? = nil) {
        guard !preview, !changingKey, !coordinator.phase.isActive, settingsWritable else { return }
        changingKey = true
        keyNotice = nil
        Task {
            defer { changingKey = false }
            do {
                let value: String
                if let key { value = key.trimmingCharacters(in: .whitespacesAndNewlines) }
                else { value = try await keyStore.load() }
                let client = try OpenAIGrammar(key: value)
                if key != nil { try await keyStore.save(value) }
                if settings.openAIGrammar != true {
                    var proposed = settings
                    proposed.openAIGrammar = true
                    save(proposed)
                }
                if settings.openAIGrammar == true { grammarClient = client }
            } catch {
                keyNotice = (error as? WisperError)?.localizedDescription ?? "Couldn’t access the OpenAI key."
            }
        }
    }

    func disableGrammar(removeKey: Bool = false) {
        guard !preview, !changingKey, !coordinator.phase.isActive else { return }
        var proposed = settings
        proposed.openAIGrammar = false
        save(proposed)
        guard settings.openAIGrammar == false else { return }
        grammarClient = nil
        keyNotice = nil
        guard removeKey else { return }
        changingKey = true
        Task {
            defer { changingKey = false }
            do {
                try await keyStore.remove()
                var updated = settings
                updated.openAIGrammar = nil
                save(updated)
            } catch {
                keyNotice = "Grammar cleanup is off. Couldn’t delete the key from Keychain."
            }
        }
    }

    func save(_ proposed: AppSettings) {
        if preview { settings = proposed; return }
        guard !coordinator.phase.isActive else { notice = "Finish dictation before changing settings."; return }
        guard settingsWritable else { notice = "The existing settings file could not be read. Reveal it and move it aside before restarting; it has not been overwritten."; return }
        do {
            if let hotkeys {
                try saveSettingsTransaction(proposed, previous: settings, store: store, hotkeys: hotkeys)
            } else {
                try store.save(proposed)
            }
            let profileChanged = proposed.engineProfilePath != settings.engineProfilePath ||
                proposed.appleSpeech != settings.appleSpeech
            settings = proposed
            notice = nil
            if profileChanged { verifyEngine() }
        } catch { notice = error.localizedDescription }
    }

    func chooseProfile() {
        let picker = NSOpenPanel()
        picker.title = "Choose a local engine profile"
        picker.prompt = "Use Profile"
        picker.allowedContentTypes = [.json]
        picker.canChooseDirectories = false
        picker.allowsMultipleSelection = false
        guard picker.runModal() == .OK, let url = picker.url else { return }
        var updated = settings
        updated.engineProfilePath = url.path
        updated.whisperModel = .custom
        updated.appleSpeech = nil
        save(updated)
    }

    func chooseModel(_ model: WhisperModel) {
        if model == .custom { chooseProfile(); return }
        var updated = settings
        updated.whisperModel = model
        updated.appleSpeech = nil
        updated.resolveModelProfile(resources: Bundle.main.resourceURL)
        save(updated)
    }

    func verifyEngine(install: Bool = false) {
        verification?.cancel()
        hashVerification?.cancel()
        appleTranscriber = nil
        needsAppleDownload = false
        engineReady = false
        checkingEngine = false
        if let model = settings.appleSpeech {
            guard !preview else { engineReady = true; return }
            checkingEngine = true
            engineDescription = install ? "Downloading English speech model…" : "Checking Apple speech model…"
            verification = Task { [weak self] in
                do {
                    let transcriber = try await AppleLiveTranscriber.prepare(model, install: install)
                    guard let self, !Task.isCancelled else { return }
                    self.appleTranscriber = transcriber
                    self.engineReady = transcriber != nil
                    self.needsAppleDownload = transcriber == nil
                    if let locale = transcriber?.locale {
                        let name = Locale.current.localizedString(forIdentifier: locale.identifier) ?? "English"
                        self.engineDescription = "\(name) · Transcribes on your Mac as you speak."
                    } else {
                        self.engineDescription = "Download the English model from Apple once to transcribe on this Mac."
                    }
                    self.checkingEngine = false
                } catch {
                    guard let self, !Task.isCancelled else { return }
                    self.engineDescription = (error as? WisperError)?.localizedDescription ??
                        "Couldn’t set up Apple speech. Check your connection and try again, or choose Whisper."
                    self.checkingEngine = false
                }
            }
            return
        }
        guard !settings.engineProfilePath.isEmpty else {
            engineDescription = "Choose a local engine profile to get started."
            return
        }
        let url = URL(fileURLWithPath: settings.engineProfilePath)
        let generation = UUID()
        settingsGeneration = generation
        checkingEngine = true
        engineDescription = "Verifying engine and model…"
        let hashTask = Task.detached(priority: .utility) {
            try EngineProfileCheck.check(url)
        }
        hashVerification = hashTask
        verification = Task { [weak self] in
            do {
                // Hash verification runs off the main actor. The worker also
                // revalidates the profile immediately before every invocation.
                let description = try await hashTask.value
                guard let self, self.settingsGeneration == generation, !Task.isCancelled else { return }
                self.engineDescription = description
                self.engineReady = true
                self.checkingEngine = false
            } catch {
                guard let self, self.settingsGeneration == generation, !Task.isCancelled else { return }
                self.engineDescription = error.localizedDescription
                self.checkingEngine = false
            }
        }
    }

    func refreshPermissions() { permissionRefresh += 1 }

    func revealSettings() {
        NSWorkspace.shared.activateFileViewerSelecting([store.fileURL])
    }

    func shutdown() async {
        hotkeys?.invalidate()
        verification?.cancel()
        hashVerification?.cancel()
        await coordinator.shutdown()
    }
}
