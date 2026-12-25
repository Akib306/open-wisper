import AVFAudio
import Foundation
import Testing
@testable import WisperCore
@testable import WisperPlatform

/// Opt-in real-time replay of the public whisper.cpp fixture. Never opens a
/// microphone, installs language assets, or calls a grammar provider.
@Suite("On-device Apple speech replay", .serialized)
struct AppleLiveTranscriberTests {
    @Test(.enabled(if: ProcessInfo.processInfo.environment["OPEN_WISPER_TEST_APPLE_SPEECH"] == "1"),
          arguments: [AppleSpeechModel.speech, .dictation])
    func replay(model: AppleSpeechModel) async throws {
        let root = URL(fileURLWithPath: #filePath)
            .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        let url = root.appendingPathComponent("../../tools/engine/runtime/whisper.cpp/samples/jfk.wav")
        let file = try AVAudioFile(forReading: url)
        let format = file.processingFormat
        try #require(format.sampleRate == 16_000 && format.channelCount == 1 && file.length == 176_000)
        let buffer = try #require(AVAudioPCMBuffer(pcmFormat: format, frameCapacity: AVAudioFrameCount(file.length)))
        try file.read(into: buffer)
        let samples = try #require(buffer.floatChannelData?[0])
        let transcriber = try #require(await AppleLiveTranscriber.prepare(model), "Install the English model in Settings first.")
        let live = LiveTranscription(transcriber)
        do {
            let converter = try PCM16AudioConverter(inputSampleRate: format.sampleRate, channelCount: 1, onPCM: live.receive)
            let start = ContinuousClock.now
            for offset in stride(from: 0, to: Int(buffer.frameLength), by: 320) {
                let count = min(320, Int(buffer.frameLength) - offset)
                let end = start.advanced(by: .seconds(Double(offset + count) / format.sampleRate))
                try await Task.sleep(until: end, clock: .continuous)
                try converter.append(interleaved: .init(start: samples + offset, count: count), frameCount: count)
            }
            let stop = ContinuousClock.now
            _ = try converter.finish()
            let result = try await live.finish(timeout: 10)
            print("\(model) · \(transcriber.locale.identifier) · 11 s audio · \(stop.duration(to: .now)) after Stop")
            let words = result.text.lowercased()
            #expect(words.contains("fellow") && words.contains("for your country"))
        } catch {
            await live.cancel()
            throw error
        }
    }
}
