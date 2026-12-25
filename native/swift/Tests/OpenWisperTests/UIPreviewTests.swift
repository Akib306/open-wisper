import Foundation
import Testing
import WisperCore
@testable import OpenWisper

@Suite("Permission-free UI fixtures") @MainActor
struct UIPreviewTests {
    @Test(arguments: ["idle", "recording", "processing", "review", "long-review", "copied", "copy-failed", "failure", "cancelled"])
    func fixturesReachTheirDeclaredState(state: String) async throws {
        let session = try await UIPreview.session(state: state)
        switch state {
        case "idle": #expect(session.phase == .idle && !session.needsReview)
        case "recording": #expect(session.phase == .recording && session.recordingStartedAt != nil)
        case "processing": #expect(session.phase == .transcribing)
        case "review": #expect(session.needsReview && !session.transcript.isEmpty)
        case "long-review": #expect(session.needsReview && session.transcript.count > 3_000)
        case "copied": #expect(!session.transcript.isEmpty && session.deliveryResult?.outcome == .copied)
        case "copy-failed": #expect(session.needsReview && session.deliveryResult?.outcome == .copyFailed)
        case "failure": #expect(session.needsReview && session.failure != nil)
        case "cancelled": #expect(!session.phase.isActive && session.transcript.isEmpty)
        default: Issue.record("Unexpected preview state")
        }
        await session.shutdown()
    }

    @Test func previewSettingsStayInMemoryAndUseNoHotkey() {
        let model = AppModel(preview: true)
        #expect(model.hotkeys == nil)
        #expect(model.engineReady)
        #expect(!model.settings.automaticInsertion)
        var settings = model.settings
        settings.maximumDuration = 60
        model.save(settings)
        #expect(model.settings.maximumDuration == 60)
    }

    @Test func clearingProfileWhileVerificationIsRunningStopsChecking() {
        let model = AppModel(preview: true)
        model.settings.engineProfilePath = "/fixture/missing-profile.json"
        model.verifyEngine()
        #expect(model.checkingEngine)
        model.settings.engineProfilePath = ""
        model.verifyEngine()
        #expect(!model.checkingEngine)
        #expect(!model.engineReady)
        #expect(model.engineDescription == "Choose a local engine profile to get started.")
    }

    @Test func invalidFixtureIsRejected() async {
        await #expect(throws: WisperError.self) { try await UIPreview.session(state: "unknown") }
    }

    @Test func liveAndGrammarPreviewNeverLoadsOrSavesAKey() throws {
        let model = AppModel(preview: true)
        try UIPreview.configureEngine(model, state: "apple-grammar")
        #expect(model.settings.appleSpeech == .speech && model.grammarActive)
        model.enableGrammar(key: "preview-only")
        model.disableGrammar(removeKey: true)
        #expect(!model.changingKey && model.keyNotice == nil)
        #expect(model.settings.openAIGrammar == true)
        model.chooseModel(.small)
        #expect(model.settings.appleSpeech == nil && model.settings.whisperModel == .small)
    }
}
