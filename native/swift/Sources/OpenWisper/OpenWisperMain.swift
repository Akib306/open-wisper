import AppKit
import Foundation
import SwiftUI
import WisperCore
import WisperPlatform

@main struct OpenWisperMain {
    @MainActor static func main() async {
        let arguments = Array(CommandLine.arguments.dropFirst())
        func value(after flag: String) -> String? {
            guard let index = arguments.firstIndex(of: flag), index + 1 < arguments.count else { return nil }
            return arguments[index + 1]
        }
        let profile = value(after: "--profile").map { URL(fileURLWithPath: $0) }
        do {
            if arguments.contains("--help") {
                print("""
                Open Wisper — native, local macOS dictation

                  OpenWisper [--profile /absolute/path/manifest.json]
                  OpenWisper --check-delivery
                  OpenWisper --check-profile --profile /path/manifest.json
                  OpenWisper --transcribe-wav /path/audio.wav --profile /path/manifest.json
                  OpenWisper --render-preview /path/preview.png [--preview-settings] [--preview-compact|--preview-wide]
                  OpenWisper --render-indicator /path/indicator.png [--preview-state recording|processing|review|failure|cancelled]
                  OpenWisper --preview-ui [--preview-state recording|processing|review|failure|cancelled]

                Indicator previews show the bottom-of-screen capsule.
                Preview states also include idle, long-review, copied, and copy-failed.
                --preview-engine ready|apple|apple-grammar|missing|checking|failed simulates engine setup without verification.
                --preview-theme blue|amber|cherry|graphite selects a Prism palette.
                The CLI never requests microphone or Accessibility permission.
                --transcribe-wav requires mono 16 kHz signed 16-bit PCM WAV and prints the transcript.
                Use the packaged .app for microphone capture and a stable permission identity.
                """)
                return
            }
            if arguments == ["--check-delivery"] {
                // Read-only: no recorder, hotkey, prompt, clipboard, or insertion.
                let settings = try SettingsStore().load()
                let report: DeliveryReadinessReport
                if let running = await DeliveryDiagnostics.queryRunningApp() { report = running }
                else {
                    report = DeliveryDiagnostics.report(automaticInsertion: settings.automaticInsertion,
                        source: "standalone CLI; macOS may use the launching terminal's permission identity")
                }
                let encoder = JSONEncoder()
                encoder.outputFormatting = [.sortedKeys, .prettyPrinted]
                let data = try encoder.encode(report)
                print(String(decoding: data, as: UTF8.self))
                return
            }
            if arguments.contains("--check-profile") {
                guard let profile else { throw WisperError.message("Pass --profile /path/to/manifest.json.") }
                let description = try await Task.detached { try EngineProfileCheck.check(profile) }.value
                print(description)
                return
            }
            if let path = value(after: "--transcribe-wav") {
                guard let profile else { throw WisperError.message("Pass --profile /path/to/manifest.json.") }
                let audio = try readWAV(URL(fileURLWithPath: path))
                let result = try await WhisperTranscriber().transcribe(audio: audio, profileURL: profile, timeout: 120)
                print(result.text)
                return
            }
            if let path = value(after: "--render-preview") {
                try await renderPreview(to: URL(fileURLWithPath: path), settings: arguments.contains("--preview-settings"),
                                  memory: arguments.contains("--preview-memory"), light: arguments.contains("--preview-light"),
                                  compact: arguments.contains("--preview-compact"), wide: arguments.contains("--preview-wide"),
                                  engine: value(after: "--preview-engine") ?? "ready", state: value(after: "--preview-state") ?? "idle",
                                  indicator: false, theme: value(after: "--preview-theme"))
                return
            }
            if let path = value(after: "--render-indicator") {
                try await renderPreview(to: URL(fileURLWithPath: path), settings: false, memory: false, light: false,
                    compact: false, wide: false, engine: value(after: "--preview-engine") ?? "ready",
                    state: value(after: "--preview-state") ?? "recording",
                    indicator: true, theme: value(after: "--preview-theme"))
                return
            }
            if arguments.contains("--preview-ui") {
                let app = NSApplication.shared
                let state = value(after: "--preview-state") ?? "recording"
                let session = UIPreview.makeSession(copySucceeds: state != "copy-failed", longTranscript: state == "long-review")
                let model = AppModel(preview: true, previewSession: session)
                try UIPreview.configureEngine(model, state: value(after: "--preview-engine") ?? "ready")
                try UIPreview.configureTheme(model, theme: value(after: "--preview-theme"))
                let delegate = AppDelegate(model: model)
                app.delegate = delegate
                Task { @MainActor in
                    do {
                        try await UIPreview.configure(session, state: state)
                        if state == "idle" { delegate.showWindow() }
                    }
                    catch {
                        FileHandle.standardError.write(Data((error.localizedDescription + "\n").utf8))
                        app.terminate(nil)
                    }
                }
                withExtendedLifetime(delegate) { app.run() }
                return
            }
            guard arguments.isEmpty || (arguments.count == 2 && arguments[0] == "--profile" && profile != nil) else {
                throw WisperError.message("Unknown or incomplete arguments. Run OpenWisper --help.")
            }
            guard let instanceLock = try ApplicationInstanceLock.acquire() else {
                DistributedNotificationCenter.default().postNotificationName(AppDelegate.reopenNotification,
                    object: nil, userInfo: nil, deliverImmediately: true)
                return
            }
            let app = NSApplication.shared
            let delegate = AppDelegate(profileURL: profile)
            app.delegate = delegate
            withExtendedLifetime((delegate, instanceLock)) { app.run() }
        } catch {
            FileHandle.standardError.write(Data((error.localizedDescription + "\n").utf8))
            exit(1)
        }
    }

    private static func readWAV(_ url: URL) throws -> RecordedAudio {
        let size = try url.resourceValues(forKeys: [.fileSizeKey]).fileSize ?? 0
        guard size >= 44, size <= 9_665_536 else { throw WisperError.message("Choose a PCM WAV no longer than five minutes.") }
        let file = try FileHandle(forReadingFrom: url)
        defer { try? file.close() }
        return try RecordedAudio(wavData: file.read(upToCount: 9_665_537) ?? Data())
    }

    @MainActor private static func renderPreview(to url: URL, settings: Bool, memory: Bool, light: Bool, compact: Bool,
                                                wide: Bool, engine: String, state: String, indicator: Bool,
                                                theme: String? = nil) async throws {
        let app = NSApplication.shared
        app.setActivationPolicy(.prohibited)
        app.appearance = NSAppearance(named: light ? .aqua : .darkAqua)
        let session = try await UIPreview.session(state: state)
        let model = AppModel(preview: true, previewSession: session)
        try UIPreview.configureEngine(model, state: engine)
        try UIPreview.configureTheme(model, theme: theme)
        model.settingsOpen = settings
        let screenFrame = NSScreen.main?.frame ?? CGRect(x: 0, y: 0, width: 1440, height: 900)
        let visibleFrame = NSScreen.main?.visibleFrame ?? screenFrame
        let feedback: IndicatorFeedback = state == "cancelled" ? .cancelled :
            IndicatorFeedback(phase: session.phase, needsReview: session.needsReview, outcome: session.deliveryResult?.outcome)
        let layout = IndicatorLayout(screen: screenFrame, visibleFrame: visibleFrame,
            phase: session.phase, feedback: feedback)
        let size = indicator ? layout.frame.size : NSSize(width: wide ? 900 : compact ? 340 : 414, height: wide ? 720 : compact ? 420 : 440)
        let window = NSWindow(contentRect: NSRect(origin: .zero, size: size),
                              styleMask: [.borderless], backing: .buffered, defer: false)
        let content: AnyView = indicator
            ? AnyView(RecordingIndicatorView(model: model, session: session, layout: layout,
                feedback: feedback,
                setupRequired: false, stop: {}, cancel: {}, review: {}, copy: {}, dismiss: {}))
            : AnyView(MainView(model: model, session: session,
                previewMemory: memory ? TranscriptionMemory(peakResidentBytes: 128 * 1_024 * 1_024) : nil,
                // AppKit bitmap caching cannot composite live glass layers.
                useLiveWindowEffects: false,
                navigationState: WindowNavigation(reviewSelected: !session.transcript.isEmpty || session.failure != nil)))
        let view = NSHostingView(rootView: content)
        view.frame = NSRect(origin: .zero, size: size)
        window.contentView = view
        window.isOpaque = !indicator
        window.backgroundColor = indicator ? .clear : .windowBackgroundColor
        view.layoutSubtreeIfNeeded()
        guard let bitmap = view.bitmapImageRepForCachingDisplay(in: view.bounds) else { throw WisperError.message("Couldn’t create the UI preview bitmap.") }
        view.cacheDisplay(in: view.bounds, to: bitmap)
        guard let png = bitmap.representation(using: .png, properties: [:]) else { throw WisperError.message("Couldn’t encode the UI preview.") }
        try png.write(to: url)
        await session.shutdown()
        window.close()
    }
}
