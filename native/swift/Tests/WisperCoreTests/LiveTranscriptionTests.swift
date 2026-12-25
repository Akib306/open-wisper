import Foundation
import Testing
@testable import WisperCore

private actor StreamProbe: LiveTranscriber {
    var received = Data()
    var cancelled = false
    let holdAfterStop: Bool

    init(holdAfterStop: Bool = false) { self.holdAfterStop = holdAfterStop }

    func transcribe(pcm: AsyncStream<Data>) async throws -> String {
        defer { cancelled = Task.isCancelled }
        for await block in pcm { received.append(block) }
        if holdAfterStop { try await Task.sleep(for: .seconds(8)) }
        return "we was there"
    }
}

private actor GrammarProbe {
    var inputs: [String] = []
    func record(_ text: String) { inputs.append(text) }
}

@MainActor @Suite("Streaming and optional grammar")
struct LiveTranscriptionTests {
    let capture = FakeCapture()
    let delivery = FakeDelivery()
    let worker = FakeTranscriber(text: "we was there")
    private let grammar = GrammarProbe()

    var config: SessionConfiguration {
        SessionConfiguration(profileURL: URL(fileURLWithPath: "/fixture/engine.json"))
    }

    func session() -> SessionCoordinator {
        SessionCoordinator(capture: capture, transcriber: worker, permissions: FakePermissions(), delivery: delivery)
    }

    @Test func consumesBeforeStopAndOnlyDeliversCorrectedFinalTextOnce() async throws {
        let live = StreamProbe(), coordinator = session()
        var settings = config
        settings.liveTranscriber = live
        settings.transform = { [grammar] text in
            await grammar.record(text)
            return "We were there."
        }
        coordinator.start(configuration: settings)
        try await eventually { coordinator.phase == .recording }
        let receive = try #require(capture.onPCM)
        try receive(Data([1, 2]))
        let deadline = ContinuousClock.now.advanced(by: .seconds(2))
        while await live.received.isEmpty && ContinuousClock.now < deadline { await Task.yield() }
        #expect(await live.received == Data([1, 2]))
        #expect(await grammar.inputs.isEmpty)
        #expect(coordinator.transcript.isEmpty && delivery.snapshots == 0 && delivery.insertions == 0)
        try receive(Data([3, 4]))
        delivery.token = TargetToken()
        coordinator.stop()
        coordinator.stop()
        try await eventually { coordinator.phase == .idle }
        #expect(await live.received == Data([1, 2, 3, 4]))
        #expect(await worker.calls == 0)
        #expect(await grammar.inputs == ["we was there"])
        #expect(delivery.deliveredText == ["We were there."])
        #expect(delivery.deliveredTokens == [delivery.token] && delivery.snapshots == 1)
        #expect(coordinator.originalTranscript == "we was there")
        #expect(coordinator.metrics?.live == true && coordinator.metrics?.realTimeFactor == nil)
        #expect(throws: WisperError.self) { try receive(Data([5, 6])) }
        coordinator.dismissResult()
        #expect(coordinator.originalTranscript == nil && coordinator.transcript.isEmpty)
    }

    @Test(arguments: [false, true])
    func cancelCaptureOrFinalizationRevokesStreamingAndGrammar(finishing: Bool) async throws {
        let live = StreamProbe(holdAfterStop: true), coordinator = session()
        var settings = config
        settings.liveTranscriber = live
        settings.transform = { [grammar] text in await grammar.record(text); return text }
        coordinator.start(configuration: settings)
        try await eventually { coordinator.phase == .recording }
        try capture.onPCM?(Data([1, 2]))
        if finishing {
            coordinator.stop()
            try await eventually { coordinator.phase == .transcribing }
        }
        await coordinator.cancel()
        #expect(coordinator.deliveryResult?.outcome == .cancelled)
        #expect(coordinator.transcript.isEmpty && delivery.insertions == 0)
        #expect(await grammar.inputs.isEmpty)
        #expect(await worker.calls == 0)
        #expect(throws: WisperError.self) { try capture.onPCM?(Data([3, 4])) }
    }

    @Test func lateLiveResultTimesOutWithoutUsingAnotherModel() async throws {
        let live = StreamProbe(holdAfterStop: true), coordinator = session()
        var settings = config
        settings.liveTranscriber = live
        settings.workerTimeout = 0.05
        coordinator.start(configuration: settings)
        try await eventually { coordinator.phase == .recording }
        coordinator.stop()
        try await eventually { coordinator.phase == .idle }
        #expect(coordinator.failure?.contains("timed out") == true)
        #expect(await live.cancelled)
        #expect(await worker.calls == 0)
        #expect(delivery.insertions == 0)
    }

    @Test func overflowFailsInsteadOfDroppingSpeech() async throws {
        struct Paused: LiveTranscriber {
            func transcribe(pcm: AsyncStream<Data>) async throws -> String {
                try await Task.sleep(for: .seconds(5))
                return ""
            }
        }
        let live = LiveTranscription(Paused())
        #expect(throws: WisperError.self) {
            for _ in 0..<257 { try live.receive(Data([1, 2])) }
        }
        await live.cancel()
    }

    @Test func cancellingAtTransformDoesNotSendTheTranscript() async throws {
        let coordinator = session()
        var settings = config
        settings.transform = { [grammar] text in await grammar.record(text); return text }
        coordinator.onTransition = { [weak coordinator] phase in
            if phase == .transforming { coordinator?.requestCancel() }
        }
        coordinator.start(configuration: settings)
        try await eventually { coordinator.phase == .recording }
        coordinator.stop()
        try await eventually { coordinator.phase == .idle }
        #expect(await grammar.inputs.isEmpty)
        #expect(delivery.insertions == 0 && coordinator.deliveryResult?.outcome == .cancelled)
    }

    @Test func noSpeechNeverReachesGrammar() async throws {
        let coordinator = SessionCoordinator(capture: capture, transcriber: FakeTranscriber(text: " \n "),
                                             permissions: FakePermissions(), delivery: delivery)
        var settings = config
        settings.transform = { [grammar] text in await grammar.record(text); return text }
        coordinator.start(configuration: settings)
        try await eventually { coordinator.phase == .recording }
        coordinator.stop()
        try await eventually { coordinator.phase == .idle }
        #expect(await grammar.inputs.isEmpty)
        #expect(coordinator.failure != nil && delivery.insertions == 0)
    }

    @Test(arguments: ["blank", "error", "key", "timeout"])
    func grammarFailurePreservesOriginalAndHidesErrorBody(mode: String) async throws {
        let coordinator = session()
        var settings = config
        settings.transform = { _ in
            if mode == "blank" { return "  " }
            if mode == "timeout" { throw URLError(.timedOut) }
            if mode == "key" { throw GrammarError.authentication }
            throw WisperError.message("private data")
        }
        coordinator.start(configuration: settings)
        try await eventually { coordinator.phase == .recording }
        #expect(capture.onPCM == nil)
        coordinator.stop()
        try await eventually { coordinator.phase == .idle }
        #expect(delivery.deliveredText == ["we was there"])
        #expect(coordinator.transcript == "we was there" && coordinator.originalTranscript == nil)
        #expect(coordinator.failure == nil && coordinator.grammarNotice?.contains("private data") == false)
        if mode == "key" { #expect(coordinator.grammarNotice?.contains("key") == true) }
        coordinator.dismissResult()
        #expect(coordinator.grammarNotice == nil)
    }
}
