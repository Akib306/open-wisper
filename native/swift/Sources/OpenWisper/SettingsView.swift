import AppKit
import SwiftUI
import WisperCore
import WisperPlatform

// SwiftUI's segmented picker can keep its intrinsic width after resizing a
// window. Let AppKit distribute the available width among the three labels.
@MainActor private struct EnginePicker: NSViewRepresentable {
    @Binding var selection: AppleSpeechModel?
    let compact: Bool
    private static let engines: [AppleSpeechModel?] = [.speech, .dictation, nil]

    @MainActor final class Coordinator {
        var selection: Binding<AppleSpeechModel?>
        init(_ selection: Binding<AppleSpeechModel?>) { self.selection = selection }

        @objc func choose(_ sender: NSSegmentedControl) {
            guard engines.indices.contains(sender.selectedSegment) else { return }
            selection.wrappedValue = engines[sender.selectedSegment]
            sender.selectedSegment = engines.firstIndex(of: selection.wrappedValue) ?? -1
        }
    }

    func makeCoordinator() -> Coordinator { Coordinator($selection) }

    func makeNSView(context: Context) -> NSSegmentedControl {
        let control = NSSegmentedControl(labels: ["Apple Speech", "Apple Dictation", "Whisper"],
            trackingMode: .selectOne, target: context.coordinator, action: #selector(Coordinator.choose))
        control.setAccessibilityLabel("Transcription engine")
        control.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        return control
    }

    func updateNSView(_ control: NSSegmentedControl, context: Context) {
        context.coordinator.selection = $selection
        control.selectedSegment = Self.engines.firstIndex(of: selection) ?? -1
        control.isEnabled = context.environment.isEnabled
        control.controlSize = compact ? .small : .regular
        control.segmentDistribution = compact ? .fillProportionally : .fillEqually
    }

    func sizeThatFits(_ proposal: ProposedViewSize, nsView: NSSegmentedControl, context: Context) -> CGSize? {
        guard let width = proposal.width, width.isFinite else { return nil }
        return CGSize(width: width, height: nsView.intrinsicContentSize.height)
    }
}

@MainActor struct SettingsView: View {
    @ObservedObject var model: AppModel
    @State private var advanced = false
    @State private var engineDetails = false
    @State private var apiKey = ""
    @State private var editingKey = false
    @State private var confirmingRemoval = false
    private var palette: PrismPalette { PrismPalette(model.settings.colorTheme) }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 16) {
                if let notice = model.notice {
                    Label(notice, systemImage: "exclamationmark.triangle")
                        .foregroundStyle(palette.warning).fixedSize(horizontal: false, vertical: true)
                }
                transcription
                Divider()
                grammarControls
                Divider()
                shortcut
                Divider()
                delivery
                Divider()
                preferences
            }
            .font(.system(size: 13))
            .frame(minWidth: 0, maxWidth: .infinity, alignment: .leading)
            // Give even the expanded overlay scroller its own lane. The scroll
            // view spans the window, while the controls sit inside its margins.
            .padding(.horizontal, 26)
            .padding(.vertical, 12)
            .disabled(model.coordinator.phase.isActive)
        }
        .mask {
            VStack(spacing: 0) {
                LinearGradient(colors: [.clear, .white], startPoint: .top, endPoint: .bottom).frame(height: 8)
                Color.white
                LinearGradient(colors: [.white, .clear], startPoint: .top, endPoint: .bottom).frame(height: 12)
            }
        }
        .padding(.vertical, 7)
        .onAppear { engineDetails = !model.engineReady && !model.checkingEngine }
        .onDisappear { apiKey = "" }
        .onReceive(NotificationCenter.default.publisher(for: NSWindow.willCloseNotification)) { _ in apiKey = "" }
        .onChange(of: model.checkingEngine) { _, checking in
            if !checking && !model.engineReady { engineDetails = true }
        }
    }

    private var transcription: some View {
        VStack(alignment: .leading, spacing: 11) {
            heading("Transcription", icon: "waveform")
            if AppleLiveTranscriber.supported || model.settings.appleSpeech != nil {
                GeometryReader { area in
                    EnginePicker(selection: settingsBinding(\.appleSpeech), compact: area.size.width < 355)
                        .frame(maxHeight: .infinity)
                }
                .frame(height: 24)
            }
            if model.settings.appleSpeech == nil {
                whisperSettings
            } else {
                Label(model.engineDescription, systemImage: model.engineReady ? "checkmark.circle" :
                    model.checkingEngine ? "clock" : "arrow.down.circle")
                    .font(.callout).foregroundStyle(model.engineReady ? palette.accent : palette.secondary)
                    .fixedSize(horizontal: false, vertical: true)
                if model.engineReady {
                    hint(model.settings.appleSpeech == .speech ?
                        "Designed for conversation and longer speech." :
                        "Uses the same speech models as Apple’s system dictation.")
                }
                if !model.engineReady && !model.checkingEngine {
                    Button(model.needsAppleDownload ? "Download English model" : "Check again") {
                        model.verifyEngine(install: model.needsAppleDownload)
                    }.controlSize(.small)
                }
            }
        }
    }

    private var shortcut: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack {
                heading("Keyboard shortcut", icon: "keyboard")
                Spacer()
                Text(model.shortcutLabel)
                    .font(.system(size: 12, weight: .medium))
                    .padding(.horizontal, 8).padding(.vertical, 3)
                    .background(palette.depth.opacity(0.8), in: RoundedRectangle(cornerRadius: 6))
                    .accessibilityLabel("Current shortcut: \(model.shortcutLabel)")
            }
            settingsPicker("Key", selection: settingsBinding(\.hotkey.keyCode)) {
                ForEach(HotkeyCombination.supportedKeys, id: \.code) { key in Text(key.name).tag(key.code) }
            }
            ViewThatFits(in: .horizontal) {
                HStack(spacing: 16) { modifiers }.fixedSize()
                LazyVGrid(columns: [GridItem(.flexible(), alignment: .leading),
                                    GridItem(.flexible(), alignment: .leading)], spacing: 9) { modifiers }
            }
            hint("Press once to start recording and again to stop.")
        }
    }

    @ViewBuilder private var modifiers: some View {
        modifier("Command", .command)
        modifier("Shift", .shift)
        modifier("Option", .option)
        modifier("Control", .control)
    }

    private var delivery: some View {
        VStack(alignment: .leading, spacing: 10) {
            heading("Text delivery", icon: "text.cursor")
            settingSwitch("Insert at cursor after Stop", isOn: settingsBinding(\.automaticInsertion))
            if model.settings.automaticInsertion {
                if model.permissions.accessibilityGranted {
                    Label("Accessibility allowed", systemImage: "checkmark.circle")
                        .font(.callout).foregroundStyle(palette.accent)
                } else {
                    Button("Enable cursor insertion…") { model.permissions.openAccessibilitySettings() }
                }
                hint("Paste temporarily uses the clipboard. If insertion fails, use Review or Copy.")
            } else {
                hint("Review and copy your transcript after each recording.")
            }
        }
    }

    private var preferences: some View {
        VStack(alignment: .leading, spacing: 12) {
            heading("General", icon: "slider.horizontal.3")
            settingsPicker("Color theme", selection: Binding(
                get: { model.settings.colorTheme },
                set: { theme in
                    var settings = model.settings
                    settings.prismTheme = theme
                    model.save(settings)
                }
            )) {
                ForEach(PrismTheme.allCases, id: \.self) { theme in Text(theme.title).tag(theme) }
            }
            HStack {
                Label("Microphone", systemImage: "mic")
                Spacer()
                Text(model.permissions.microphoneStatus)
                    .multilineTextAlignment(.trailing).foregroundStyle(palette.secondary)
            }
            HStack {
                Button("Microphone settings…") { model.permissions.openMicrophoneSettings() }
                Button("Refresh") { model.refreshPermissions() }
            }
            .controlSize(.small)
            DisclosureGroup("Recording limits", isExpanded: $advanced) {
                VStack(alignment: .leading, spacing: 10) {
                    settingsPicker("Automatic stop", selection: settingsBinding(\.maximumDuration)) {
                        Text("1 minute").tag(60.0)
                        Text("3 minutes").tag(180.0)
                        Text("5 minutes").tag(300.0)
                    }
                    settingsPicker("Transcription timeout", selection: settingsBinding(\.workerTimeout)) {
                        Text("1 minute").tag(60.0)
                        Text("2 minutes").tag(120.0)
                        Text("5 minutes").tag(300.0)
                    }
                    Button("Reveal settings file") { model.revealSettings() }
                }
                .padding(.top, 8)
            }
            if let version = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String,
               let build = Bundle.main.object(forInfoDictionaryKey: "CFBundleVersion") as? String {
                hint("Open Wisper Swift \(version) · Build \(build)")
            }
        }
    }

    private var grammarControls: some View {
        VStack(alignment: .leading, spacing: 9) {
            HStack {
                heading("Grammar cleanup", icon: "text.badge.checkmark")
                Spacer()
                if let enabled = model.settings.openAIGrammar {
                    Toggle("Correct grammar with OpenAI", isOn: Binding(get: { enabled }, set: {
                        if $0 { model.enableGrammar() } else { model.disableGrammar() }
                    }))
                    .labelsHidden().toggleStyle(.switch)
                } else if !editingKey {
                    Button("Add key…") { editingKey = true }
                }
            }
            if model.settings.openAIGrammar == nil && !editingKey {
                hint("Fix grammar and punctuation with OpenAI.")
            } else {
                hint("When enabled, OpenAI receives the final transcript after Stop. Audio stays on your Mac. API charges may apply.")
            }
            if editingKey {
                SecureField("OpenAI API key", text: $apiKey)
                    .textFieldStyle(.roundedBorder).disabled(model.changingKey)
                Label("Saved in macOS Keychain", systemImage: "lock").font(.caption).foregroundStyle(palette.secondary)
                HStack {
                    Button("Save & enable") {
                        model.enableGrammar(key: apiKey)
                        apiKey = ""
                        editingKey = false
                    }
                    .disabled(apiKey.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                    Button("Cancel") { apiKey = ""; editingKey = false }
                    Spacer(minLength: 0)
                    Link("Get a key", destination: URL(string: "https://platform.openai.com/api-keys")!)
                        .font(.caption).accessibilityLabel("Get an OpenAI API key in your browser")
                }
            } else if model.settings.openAIGrammar != nil {
                HStack {
                    Button("Replace key…") { editingKey = true }
                    Button("Remove key…") { confirmingRemoval = true }
                        .confirmationDialog("Remove the saved OpenAI key from this Mac?", isPresented: $confirmingRemoval) {
                            Button("Remove key", role: .destructive) { model.disableGrammar(removeKey: true) }
                        } message: {
                            Text("This turns off grammar cleanup. The key stays active in your OpenAI account.")
                        }
                }
            }
            if model.changingKey { ProgressView().controlSize(.small) }
            if let notice = model.keyNotice ?? (model.settings.openAIGrammar == true ? model.coordinator.grammarNotice : nil) {
                Label(notice, systemImage: "exclamationmark.triangle")
                    .font(.caption).foregroundStyle(palette.warning).fixedSize(horizontal: false, vertical: true)
            }
        }
        .controlSize(.small)
        .disabled(model.changingKey)
    }

    @ViewBuilder private var whisperSettings: some View {
        settingsPicker("Whisper model", selection: Binding(
            get: { model.settings.whisperModel ?? .base }, set: { model.chooseModel($0) }
        )) {
            Text("Base English").tag(WhisperModel.base)
            Text("Small English").tag(WhisperModel.small)
            Text("Custom profile…").tag(WhisperModel.custom)
        }
        Label(model.checkingEngine ? "Verifying engine and model…" : model.engineReady ? whisperDescription : "Engine unavailable. Open details to set up.",
              systemImage: model.checkingEngine ? "clock" : model.engineReady ? "checkmark.circle" : "exclamationmark.triangle")
            .font(.callout)
            .foregroundStyle(model.checkingEngine ? palette.secondary : model.engineReady ? palette.accent : palette.warning)
            .fixedSize(horizontal: false, vertical: true)
        DisclosureGroup("Engine details", isExpanded: $engineDetails) {
            VStack(alignment: .leading, spacing: 8) {
                Text(model.engineDescription).foregroundStyle(model.engineReady ? palette.secondary : palette.warning)
                    .fixedSize(horizontal: false, vertical: true)
                if !model.settings.engineProfilePath.isEmpty {
                    Text(model.settings.engineProfilePath).font(.caption).foregroundStyle(palette.secondary)
                        .lineLimit(2).truncationMode(.middle).textSelection(.enabled)
                }
                HStack {
                    Button("Choose profile…") { model.chooseProfile() }
                    Button("Verify") { model.verifyEngine() }
                        .disabled(model.settings.engineProfilePath.isEmpty || model.checkingEngine)
                    if model.checkingEngine { ProgressView().controlSize(.small) }
                }
                .controlSize(.small)
            }
            .padding(.top, 8)
        }
        .font(.callout)
    }

    private var whisperDescription: String {
        AppleLiveTranscriber.supported ? "Whisper runs after Stop. Apple transcribes as you speak." :
            "Whisper transcribes on your Mac after Stop."
    }

    private func heading(_ title: String, icon: String) -> some View {
        HStack(spacing: 8) {
            Image(systemName: icon)
                .font(.system(size: 14, weight: .medium))
                .frame(width: 18)
                .foregroundStyle(palette.accent)
                .accessibilityHidden(true)
            Text(title).font(.system(size: 15, weight: .semibold)).tracking(-0.2)
        }
        .accessibilityAddTraits(.isHeader)
    }

    private func hint(_ text: String) -> some View {
        Text(text).font(.callout).foregroundStyle(palette.secondary)
            .fixedSize(horizontal: false, vertical: true)
    }

    private func settingSwitch(_ title: String, isOn: Binding<Bool>) -> some View {
        HStack {
            Text(title).accessibilityHidden(true)
            Spacer()
            Toggle(title, isOn: isOn).labelsHidden().toggleStyle(.switch).controlSize(.small)
        }
    }

    private func settingsPicker<Value: Hashable, Options: View>(
        _ title: String, selection: Binding<Value>, @ViewBuilder options: () -> Options
    ) -> some View {
        HStack {
            Text(title).accessibilityHidden(true)
            Spacer(minLength: 8)
            Picker(title, selection: selection, content: options)
                .labelsHidden()
                .pickerStyle(.menu)
        }
    }

    private func settingsBinding<T>(_ keyPath: WritableKeyPath<AppSettings, T>) -> Binding<T> {
        Binding(get: { model.settings[keyPath: keyPath] }, set: { value in
            var proposed = model.settings
            proposed[keyPath: keyPath] = value
            model.save(proposed)
        })
    }

    private func modifier(_ name: String, _ modifier: HotkeyModifiers) -> some View {
        Toggle(name, isOn: Binding(get: { model.settings.hotkey.modifiers.contains(modifier) }, set: { enabled in
            var proposed = model.settings
            if enabled { proposed.hotkey.modifiers.insert(modifier) }
            else { proposed.hotkey.modifiers.remove(modifier) }
            model.save(proposed)
        })).toggleStyle(.checkbox).font(.callout)
    }
}
