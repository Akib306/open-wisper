import Foundation

/// Ordered little-endian 16 kHz, mono PCM16 from the conversion queue.
public typealias PCMHandler = @Sendable (Data) throws -> Void

public protocol LiveTranscriber: Sendable {
    func transcribe(pcm: AsyncStream<Data>) async throws -> String
}

/// One bounded input and one consumer per recording. The capture queue never
/// waits for the recognizer and an overflow cannot produce a partial insertion.
struct LiveTranscription: Sendable {
    private let input: AsyncStream<Data>.Continuation
    private let result: Task<String, Error>

    init(_ transcriber: any LiveTranscriber) {
        let (stream, continuation) = AsyncStream<Data>.makeStream(bufferingPolicy: .bufferingOldest(256))
        input = continuation
        result = Task(priority: .userInitiated) {
            defer { continuation.finish() }
            try Task.checkCancellation()
            return try await transcriber.transcribe(pcm: stream)
        }
    }

    var receive: PCMHandler {
        { [input] data in
            guard case .enqueued = input.yield(data) else {
                throw WisperError.message("Live transcription stopped accepting audio. Retry or choose Whisper in Settings.")
            }
        }
    }

    func finish(timeout: TimeInterval) async throws -> TranscriptionResult {
        let start = ContinuousClock.now
        input.finish()
        let deadline = Task {
            try await Task.sleep(for: .seconds(timeout))
            result.cancel()
        }
        defer { deadline.cancel() }
        let output = await result.result
        try Task.checkCancellation()
        guard !result.isCancelled else {
            throw WisperError.message("Live transcription timed out. Retry or choose Whisper in Settings.")
        }
        let elapsed = start.duration(to: .now)
        return TranscriptionResult(text: try output.get(), elapsed: elapsed.seconds)
    }

    func cancel() async {
        result.cancel()
        input.finish()
        _ = await result.result
    }
}
