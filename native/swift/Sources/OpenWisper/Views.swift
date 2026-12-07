import AppKit
import SwiftUI
import WisperCore

@MainActor final class WindowNavigation: ObservableObject {
    @Published var reviewSelected: Bool

    init(reviewSelected: Bool = false) {
        self.reviewSelected = reviewSelected
    }
}

@MainActor struct MainView: View {
    @ObservedObject var model: AppModel
    @ObservedObject var session: SessionCoordinator
    var previewMemory: TranscriptionMemory? = nil
    var useLiveWindowEffects = true
    @ObservedObject var navigationState = WindowNavigation()
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @FocusState private var focusedTab: Tab?

    private enum Tab: Int, CaseIterable, Identifiable {
        case ready, review, settings
        var id: Self { self }
        var title: String {
            switch self {
            case .ready: "Ready"
            case .review: "Review"
            case .settings: "Settings"
            }
        }
        var symbol: String {
            switch self {
            case .ready: "mic"
            case .review: "doc.text"
            case .settings: "slider.horizontal.3"
            }
        }
    }

    private var palette: PrismPalette { PrismPalette(model.settings.colorTheme) }
    private var selectedTab: Tab {
        if model.settingsOpen { return .settings }
        return navigationState.reviewSelected && !session.phase.isActive ? .review : .ready
    }

    var body: some View {
        VStack(spacing: 0) {
            titleBar
            VStack(spacing: 0) {
                navigation.padding(.top, 12)
                switch selectedTab {
                case .ready: readyPanel
                case .review: reviewPanel
                case .settings: SettingsView(model: model)
                }
                footer
            }
            .frame(maxWidth: 540)
            .padding(.horizontal, 16)
            .frame(maxWidth: .infinity)
        }
        .foregroundStyle(palette.ink)
        .tint(palette.accent)
        .environment(\.colorScheme, .dark)
        .frame(minWidth: 340, idealWidth: 414, minHeight: 420, idealHeight: 440)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background { PrismWindowBackground(palette: palette) }
        .ignoresSafeArea(.container, edges: .top)
        .onChange(of: session.transcript) { _, transcript in
            if !transcript.isEmpty { navigationState.reviewSelected = true }
        }
        .onChange(of: session.failure) { _, failure in
            if failure != nil { navigationState.reviewSelected = true }
        }
        .onChange(of: session.phase) { _, phase in
            if phase == .preparing { navigationState.reviewSelected = false }
        }
    }

    private var titleBar: some View {
        HStack(spacing: 7) {
            Image(systemName: "mic").foregroundStyle(palette.accent).accessibilityHidden(true)
            Text("Open Wisper")
        }
        .font(.system(size: 13, weight: .semibold))
        .frame(height: 48)
        .frame(maxWidth: .infinity)
        .allowsHitTesting(false)
        .overlay(alignment: .bottom) { rule }
    }

    private var rule: some View {
        Rectangle().fill(palette.accent.opacity(0.2))
            .frame(height: 1).allowsHitTesting(false).accessibilityHidden(true)
    }

    private var navigation: some View {
        let shape = RoundedRectangle(cornerRadius: 14)
        return HStack(spacing: 0) {
            ForEach(Tab.allCases) { tab in
                Button { select(tab) } label: {
                    Label(tab.title, systemImage: tab.symbol)
                        .font(.system(size: 12, weight: .semibold))
                        .foregroundStyle(selectedTab == tab ? palette.ink : palette.secondary)
                        .frame(maxWidth: .infinity, minHeight: 44)
                        .contentShape(Rectangle())
                }
                .buttonStyle(PrismControlStyle(hoverTint: palette.accent, navigation: true))
                .disabled(tab == .review && session.phase.isActive)
                .keyboardShortcut(KeyEquivalent(Character(String(tab.rawValue + 1))), modifiers: .command)
                .focused($focusedTab, equals: tab)
                .overlay {
                    if focusedTab == tab {
                        RoundedRectangle(cornerRadius: 10).strokeBorder(palette.accent, lineWidth: 2)
                            .allowsHitTesting(false)
                    }
                }
                .accessibilityAddTraits(selectedTab == tab ? .isSelected : [])
                .accessibilityLabel("\(tab.title) tab")
            }
        }
        .background {
            GeometryReader { geometry in
                let segment = geometry.size.width / CGFloat(Tab.allCases.count)
                PrismHighlight(palette: palette, useLiveEffects: useLiveWindowEffects)
                    .frame(width: segment)
                    .offset(x: segment * CGFloat(selectedTab.rawValue))
                    .animation(reduceMotion ? nil : .easeOut(duration: 0.28), value: selectedTab)
            }
            .allowsHitTesting(false)
        }
        .padding(3)
        .background(palette.depth.opacity(0.55), in: shape)
        .overlay { shape.strokeBorder(palette.accent.opacity(0.28)).allowsHitTesting(false) }
        .onMoveCommand { direction in
            guard let focusedTab, direction == .left || direction == .right else { return }
            let tabs = Tab.allCases.filter { $0 != .review || !session.phase.isActive }
            guard let index = tabs.firstIndex(of: focusedTab) else { return }
            let step = direction == .left ? -1 : 1
            let next = tabs[(index + step + tabs.count) % tabs.count]
            select(next)
            self.focusedTab = next
        }
    }

    private func select(_ tab: Tab) {
        model.settingsOpen = tab == .settings
        if tab == .settings { model.refreshPermissions() }
        else { navigationState.reviewSelected = tab == .review }
    }

    private var readyPanel: some View {
        GeometryReader { geometry in
            ScrollView {
                VStack(spacing: 0) {
                    ready
                    recovery
                }
                .padding(.horizontal, 3)
                .padding(.vertical, 14)
                .frame(maxWidth: .infinity)
                .frame(minHeight: geometry.size.height)
            }
        }
    }

    private var ready: some View {
        let recording = session.phase == .recording
        let active = session.phase.isActive
        return VStack(spacing: 0) {
            Text(recording ? "Recording" : active ? session.phase.title : model.engineReady ? "Ready to dictate" : model.checkingEngine ? "Checking engine" : "Set up dictation")
                .font(.system(size: 32, weight: .semibold)).tracking(-1.1)
                .accessibilityAddTraits(.isHeader)
            Text(active ? activeDescription : model.engineReady ? "Place your cursor, then use the shortcut." : "Choose a local model in Settings.")
                .font(.system(size: 12)).foregroundStyle(palette.secondary)
                .frame(maxWidth: 305)
                .padding(.top, 7)
            Button {
                if !active && !model.engineReady { select(.settings) }
                else { model.toggle() }
            } label: {
                VStack(spacing: 4) {
                    Image(systemName: recording ? "stop.fill" : active ? "ellipsis" : "mic")
                        .font(.system(size: 24, weight: .medium)).accessibilityHidden(true)
                    Text(recording ? "Stop" : active ? "Working" : model.checkingEngine ? "Verifying" : model.engineReady ? "Start" : "Set up")
                        .font(.system(size: 12, weight: .semibold))
                }
                .frame(width: 82, height: 82)
                .background {
                    Circle()
                        .fill(recording ? palette.recording : palette.accent.opacity(0.25))
                        .overlay {
                            Circle().fill(.radialGradient(colors: [.white.opacity(0.32), .clear],
                                                          center: UnitPoint(x: 0.43, y: 0.04),
                                                          startRadius: 0, endRadius: 58))
                        }
                        .overlay { Circle().strokeBorder(.white.opacity(0.52)) }
                        .shadow(color: .black.opacity(0.28), radius: 9, x: 0, y: 7)
                }
                .contentShape(Circle())
            }
            .buttonStyle(PrismControlStyle())
            .padding(.top, 17)
            .accessibilityLabel(recording ? "Stop recording" : active ? session.phase.title : model.checkingEngine ? "Verifying engine" : model.engineReady ? "Start dictation" : "Set up local transcription")
            .accessibilityHint(!model.engineReady && !active ? "Opens Settings" : "")
            .keyboardShortcut(.return, modifiers: [.command])
            .disabled((active && !recording) || (!active && model.checkingEngine))
            if recording, let started = session.recordingStartedAt {
                Text(started, style: .timer).font(.caption.monospacedDigit()).foregroundStyle(palette.secondary).padding(.top, 8)
            }
            if active {
                Button("Cancel dictation") { model.cancel() }
                    .font(.caption).padding(.top, 8)
                    .keyboardShortcut(.escape, modifiers: []).disabled(session.phase == .cancelling)
            } else if !model.settings.automaticInsertion {
                Text("Automatic insertion is off. Review and copy after dictating.")
                    .font(.caption).foregroundStyle(palette.secondary).padding(.top, 10)
            }
        }
        .multilineTextAlignment(.center)
        .fixedSize(horizontal: false, vertical: true)
    }

    private var reviewPanel: some View {
        let hasTranscript = !session.transcript.isEmpty
        return VStack(alignment: .leading, spacing: 9) {
            Text(session.failure != nil ? "Dictation interrupted" : hasTranscript ? "Review transcript" : "No transcript yet")
                .font(.system(size: 17, weight: .semibold)).tracking(-0.35)
                .accessibilityAddTraits(.isHeader)
            ScrollView {
                VStack(alignment: .leading, spacing: 10) {
                    if hasTranscript {
                        Text(session.transcript)
                            .textSelection(.enabled)
                            .font(.system(size: 14)).lineSpacing(5)
                    } else {
                        if session.failure == nil {
                            Text("Start a dictation to add a transcript.")
                                .font(.system(size: 12)).foregroundStyle(palette.secondary)
                        }
                        Button("Go to Ready") { select(.ready) }
                            .buttonStyle(PrismActionStyle(palette: palette))
                    }
                    recovery
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(hasTranscript ? 12 : 0)
            }
            .frame(maxHeight: .infinity)
            .background(palette.depth.opacity(hasTranscript ? 0.96 : 0), in: RoundedRectangle(cornerRadius: 11))
            .overlay {
                if hasTranscript {
                    RoundedRectangle(cornerRadius: 11).strokeBorder(palette.accent.opacity(0.23)).allowsHitTesting(false)
                }
            }
            if hasTranscript { reviewActions }
        }
        .padding(.top, 15).padding(.bottom, 10)
    }

    private var reviewActions: some View {
        let failed = copyFailed(session)
        let copied = session.deliveryResult?.outcome == .copied
        return HStack(spacing: 8) {
            Text(session.deliveryResult?.message ?? "Transcript ready to copy.")
                .font(.caption)
                .foregroundStyle(failed ? palette.warning : palette.secondary)
                .fixedSize(horizontal: false, vertical: true)
                .frame(maxWidth: .infinity, alignment: .leading)
            Button("Clear") { session.dismissResult() }
                .buttonStyle(PrismActionStyle(palette: palette))
                .accessibilityLabel("Clear transcript")
                .help("Closing this window or starting a new recording also clears the transcript.")
            Button(copied ? "Copied" : failed ? "Retry Copy" : "Copy") { session.copyResult() }
                .buttonStyle(PrismActionStyle(palette: palette, prominent: true))
                .keyboardShortcut("c", modifiers: [.command, .shift])
        }
    }

    private var footer: some View {
        VStack(spacing: 0) {
            if selectedTab != .settings {
                TranscriptionMemoryView(memory: previewMemory ?? session.lastTranscriptionMemory,
                                        metrics: session.metrics, secondary: palette.secondary)
            }
            rule
            HStack(spacing: 7) {
                Circle().fill(session.phase == .recording ? palette.warning : palette.accent)
                    .frame(width: 6, height: 6).accessibilityHidden(true)
                Text(session.phase == .recording ? "Recording" : session.phase.isActive ? session.phase.title : "Local dictation")
                    .foregroundStyle(palette.secondary)
                Spacer(minLength: 8)
                Text(model.shortcutLabel)
                    .fontWeight(.semibold)
                    .accessibilityLabel("Dictation shortcut: \(model.shortcutLabel)")
            }
            .font(.system(size: 11))
            .padding(.vertical, 9)
        }
    }

    @ViewBuilder private var recovery: some View {
        if let message = session.failure ?? model.notice {
            Label(message, systemImage: "exclamationmark.triangle")
                .font(.callout).foregroundStyle(palette.warning).fixedSize(horizontal: false, vertical: true)
                .padding(10).frame(maxWidth: .infinity, alignment: .leading)
                .background(palette.warningSurface, in: RoundedRectangle(cornerRadius: 10))
                .accessibilityLabel("Attention: \(message)").padding(.top, 10)
        }
        if model.settings.automaticInsertion && !model.permissions.accessibilityGranted && !session.phase.isActive {
            VStack(spacing: 6) {
                Text("Allow Accessibility once so dictation can appear at your cursor.").fixedSize(horizontal: false, vertical: true)
                Button("Enable cursor insertion…") { model.permissions.openAccessibilitySettings() }
                    .buttonStyle(PrismActionStyle(palette: palette))
            }
            .font(.caption).foregroundStyle(palette.secondary).multilineTextAlignment(.center).padding(.top, 10)
        }
    }

    private var activeDescription: String {
        if session.phase == .cancelling { return "Cleaning up this dictation." }
        if session.automaticallyStopped { return "The recording limit was reached. Finishing your transcript." }
        if session.phase == .recording {
            return model.settings.automaticInsertion
                ? "Stop here to review or copy your transcript. Use \(model.shortcutLabel) in your editor to insert at the cursor."
                : "Stop to review or copy your transcript."
        }
        return "You can cancel dictation at any time."
    }
}

@MainActor private func copyFailed(_ session: SessionCoordinator) -> Bool {
    session.deliveryResult?.outcome == .copyFailed
}

private struct TranscriptionMemoryView: View {
    let memory: TranscriptionMemory?
    let metrics: SessionMetrics?
    let secondary: Color
    @State private var showsExplanation = false

    var body: some View {
        HStack(alignment: .firstTextBaseline) {
            Label("Transcription peak", systemImage: "memorychip")
                .font(.caption.weight(.medium))
            Button { showsExplanation.toggle() } label: {
                Image(systemName: "info.circle")
            }
            .buttonStyle(.plain).foregroundStyle(secondary)
            .accessibilityLabel("About peak memory")
            .accessibilityHint("Shows memory and session timing details")
            .popover(isPresented: $showsExplanation) {
                VStack(alignment: .leading, spacing: 10) {
                    Text("Maximum resident memory used by the transcription engine during its last completed run, reported by macOS when the worker exits. Includes the model and engine working memory. Excludes the app and system services. This is RSS, not Activity Monitor’s physical footprint. Kept until the next engine result or until you quit; nothing is saved to disk.")
                    if let metrics {
                        Text(String(format: "%.1f s audio · %.1f s transcription", metrics.audioDuration, metrics.inferenceDuration))
                            .monospacedDigit()
                    }
                }.font(.callout).padding(18).frame(width: 320)
            }
            Spacer(minLength: 8)
            Text(memory?.formattedPeak ?? "—")
                .font(.caption.weight(.semibold).monospacedDigit())
                .textSelection(.enabled)
        }
        .foregroundStyle(secondary)
        .padding(.vertical, 7)
        .accessibilityElement(children: .contain)
    }
}

@MainActor struct SettingsView: View {
    @ObservedObject var model: AppModel
    @State private var advanced = false
    @State private var engineDetails = false
    private var palette: PrismPalette { PrismPalette(model.settings.colorTheme) }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 12) {
                if let notice = model.notice {
                    Label(notice, systemImage: "exclamationmark.triangle").foregroundStyle(palette.warning)
                }
                section("Appearance") {
                    settingsPicker("Color theme", selection: Binding(
                        get: { model.settings.colorTheme },
                        set: { theme in
                            var settings = model.settings
                            settings.prismTheme = theme
                            model.save(settings)
                        }
                    )) {
                        ForEach(PrismTheme.allCases, id: \.self) { theme in
                            Text(theme.title).tag(theme)
                        }
                    }
                }
                Divider()
                section("Transcription engine") {
                    settingsPicker("Local model", selection: Binding(
                        get: { model.settings.whisperModel ?? .base }, set: { model.chooseModel($0) }
                    )) {
                        Text("Tiny English (fastest)").tag(WhisperModel.tiny)
                        Text("Base English (default)").tag(WhisperModel.base)
                        Text("Small English").tag(WhisperModel.small)
                        Text("Custom profile…").tag(WhisperModel.custom)
                    }
                    Label(model.checkingEngine ? "Verifying engine and model…" : model.engineReady ? "Engine ready" : "Engine unavailable. Open details to set up.",
                          systemImage: model.checkingEngine ? "clock" : model.engineReady ? "checkmark.circle" : "exclamationmark.triangle")
                        .font(.caption.weight(.medium))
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
                Divider()
                section("Activation shortcut", detail: model.shortcutLabel) {
                    settingsPicker("Key", selection: settingsBinding(\.hotkey.keyCode)) {
                        ForEach(HotkeyCombination.supportedKeys, id: \.code) { key in Text(key.name).tag(key.code) }
                    }
                    LazyVGrid(columns: [GridItem(.flexible(), alignment: .leading), GridItem(.flexible(), alignment: .leading)], spacing: 10) {
                        modifier("Command", .command)
                        modifier("Shift", .shift)
                        modifier("Option", .option)
                        modifier("Control", .control)
                    }
                    .frame(maxWidth: 300)
                    Text("Press once to start, again to stop.")
                        .font(.caption).foregroundStyle(palette.secondary)
                }
                Divider()
                section("Text delivery") {
                    Toggle("Insert at cursor when dictation stops", isOn: settingsBinding(\.automaticInsertion))
                        .toggleStyle(.switch).controlSize(.small)
                    Label(model.permissions.accessibilityGranted ? "Accessibility allowed" : "Accessibility needed for cursor insertion",
                          systemImage: model.permissions.accessibilityGranted ? "checkmark.circle" : "accessibility")
                        .font(.caption)
                        .foregroundStyle(model.permissions.accessibilityGranted ? palette.accent : palette.secondary)
                    Text("Paste temporarily uses the clipboard and restores it only if nothing else was copied. If insertion fails, use Review or Copy.")
                        .font(.caption).foregroundStyle(palette.secondary).fixedSize(horizontal: false, vertical: true)
                    if model.settings.automaticInsertion && !model.permissions.accessibilityGranted {
                        Button("Enable cursor insertion…") { model.permissions.openAccessibilitySettings() }
                    }
                }
                Divider()
                section("Permissions") {
                    Label("Microphone: \(model.permissions.microphoneStatus)", systemImage: "mic")
                    HStack {
                        Button("Microphone settings…") { model.permissions.openMicrophoneSettings() }
                        Button("Refresh") { model.refreshPermissions() }
                    }
                    .controlSize(.small)
                }
                Divider()
                DisclosureGroup("Recording limits", isExpanded: $advanced) {
                    VStack(alignment: .leading, spacing: 10) {
                        Picker("Automatic stop", selection: settingsBinding(\.maximumDuration)) {
                            Text("1 minute").tag(60.0)
                            Text("3 minutes").tag(180.0)
                            Text("5 minutes").tag(300.0)
                        }
                        Picker("Transcription timeout", selection: settingsBinding(\.workerTimeout)) {
                            Text("1 minute").tag(60.0)
                            Text("2 minutes").tag(120.0)
                            Text("5 minutes").tag(300.0)
                        }
                        Button("Reveal settings file") { model.revealSettings() }
                    }
                    .padding(.top, 8)
                }
                .font(.system(size: 15, weight: .semibold))
            }
            .font(.system(size: 13))
            .frame(maxWidth: 540, alignment: .leading)
            .padding(.vertical, 13)
            .frame(maxWidth: .infinity)
            .disabled(model.coordinator.phase.isActive)
        }
        .onAppear { engineDetails = !model.engineReady }
        .onChange(of: model.engineReady) { _, ready in if !ready && !model.checkingEngine { engineDetails = true } }
        .onChange(of: model.checkingEngine) { _, checking in if !checking && !model.engineReady { engineDetails = true } }
    }

    private func section<Content: View>(_ title: String, detail: String? = nil,
                                        @ViewBuilder content: () -> Content) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack {
                Text(title).font(.system(size: 17, weight: .semibold)).tracking(-0.35)
                    .accessibilityAddTraits(.isHeader)
                if let detail {
                    Spacer()
                    Text(detail).font(.caption.weight(.medium)).foregroundStyle(palette.accent)
                        .padding(.horizontal, 8).padding(.vertical, 4)
                        .background(palette.depth, in: Capsule())
                        .accessibilityLabel("Current shortcut: \(detail)")
                }
            }
            content()
        }
        .frame(maxWidth: .infinity, alignment: .leading)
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
        })).toggleStyle(.checkbox).font(.caption)
    }
}

@MainActor struct RecordingIndicatorView: View {
    @ObservedObject var model: AppModel
    @ObservedObject var session: SessionCoordinator
    let layout: IndicatorLayout
    let feedback: IndicatorFeedback
    let setupRequired: Bool
    let stop: () -> Void
    let cancel: () -> Void
    let review: () -> Void
    let copy: () -> Void
    let dismiss: () -> Void
    private var palette: PrismPalette { PrismPalette(model.settings.colorTheme) }

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 5) {
                Button(action: review) {
                    HStack(spacing: 7) {
                        Image(systemName: session.phase == .recording ? "mic" : feedback == .copied || feedback == .inserted ? "checkmark" : session.needsReview ? "text.alignleft" : "waveform")
                            .font(.system(size: 14)).foregroundStyle(palette.accent)
                            .accessibilityHidden(true)
                        Text(title).font(.system(size: 12, weight: .medium)).lineLimit(1)
                        Spacer(minLength: 0)
                        if session.phase == .recording, let date = session.recordingStartedAt {
                            Text(date, style: .timer).font(.system(size: 11).monospacedDigit())
                                .frame(width: 38, alignment: .trailing)
                                .foregroundStyle(palette.secondary)
                                .accessibilityLabel("Recording duration")
                        }
                        Image(systemName: "chevron.down").font(.system(size: 9, weight: .medium))
                            .accessibilityHidden(true)
                    }
                    .frame(maxWidth: .infinity, minHeight: 32).contentShape(Rectangle())
                }
                .buttonStyle(.plain).help(session.failure ?? session.deliveryResult?.message ??
                    (setupRequired ? "Open Settings to set up the local engine" : "Open Open Wisper"))
                .accessibilityLabel("\(title). Open Open Wisper window")
                if session.phase == .recording {
                    Button(action: stop) {
                        Image(systemName: "stop.fill").font(.system(size: 10))
                            .frame(width: 28, height: 26)
                            .foregroundStyle(palette.night)
                            .background(palette.accent, in: Capsule())
                    }
                    .buttonStyle(.plain).accessibilityLabel("Stop recording").help("Stop recording")
                }
                if !session.phase.isActive && session.needsReview && !session.transcript.isEmpty && feedback != .copied {
                    Button(copyFailed(session) ? "Retry" : "Copy", action: copy).font(.system(size: 11, weight: .medium))
                        .buttonStyle(.plain).padding(.horizontal, 7).frame(height: 26)
                        .background(palette.accent.opacity(0.18), in: Capsule())
                        .accessibilityLabel(copyFailed(session) ? "Retry Copy" : "Copy")
                        .accessibilityHint("Copies the transcript to the clipboard")
                }
                Button(action: session.phase.isActive ? cancel : dismiss) {
                    Image(systemName: "xmark").font(.system(size: 11)).frame(width: 24, height: 28)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .help(session.phase.isActive ? "Cancel dictation" : "Dismiss")
                .accessibilityLabel(session.phase.isActive ? "Cancel dictation" : "Dismiss")
                .disabled(session.phase == .cancelling)
            }
            .padding(.horizontal, 12).frame(height: 44)
        }
        .foregroundStyle(palette.ink)
        .frame(width: layout.frame.width, height: layout.frame.height)
        .background(palette.indicator, in: Capsule())
        .overlay { Capsule().strokeBorder(palette.accent.opacity(0.22)).allowsHitTesting(false) }
    }
    private var title: String {
        if session.phase == .recording { return "Listening" }
        if session.phase == .preparing { return "Preparing" }
        if session.phase == .cancelling { return "Cancelling" }
        if session.phase == .transcribing { return "Transcribing" }
        if session.phase == .finalizing { return "Finishing" }
        if session.phase == .transforming { return "Preparing text" }
        if session.phase == .deliveryPending { return "Checking cursor" }
        if session.phase.isActive { return "Processing" }
        if feedback == .copied { return "Copied" }
        if session.needsReview { return copyFailed(session) ? "Copy failed" : session.failure != nil ? "Interrupted" : "Review" }
        if setupRequired { return "Set up engine" }
        switch feedback {
        case .inserted: return "Inserted"
        case .insertionRequested: return "Insertion requested"
        case .cancelled: return "Cancelled"
        default: return "Ready"
        }
    }
}
