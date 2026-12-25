import AVFAudio
import Foundation
import Speech
import WisperCore

/// SpeechAnalyzer works on device. Only an explicit Settings action may
/// install language assets. Never switch recognizers during a recording.
public struct AppleLiveTranscriber: LiveTranscriber {
    public let model: AppleSpeechModel
    public let locale: Locale

    public static var supported: Bool {
        #if compiler(>=6.2)
        if #available(macOS 26, *) { return true }
        #endif
        return false
    }

    public static func prepare(_ model: AppleSpeechModel, install: Bool = false) async throws -> Self? {
        #if compiler(>=6.2)
        if #available(macOS 26, *) {
            switch model {
            case .dictation:
                return try await prepare(model, install: install) { DictationTranscriber(locale: $0, preset: .longDictation) }
            case .speech:
                guard SpeechTranscriber.isAvailable else { throw unavailable }
                return try await prepare(model, install: install) { SpeechTranscriber(locale: $0, preset: .transcription) }
            }
        }
        #endif
        throw unavailable
    }

    private static let unavailable = WisperError.message("Apple live transcription needs macOS 26 or later and a supported English model. Choose Whisper to continue.")

    public func transcribe(pcm: AsyncStream<Data>) async throws -> String {
        #if compiler(>=6.2)
        if #available(macOS 26, *) {
            do {
                switch model {
                case .dictation:
                    let module = DictationTranscriber(locale: locale, preset: .longDictation)
                    return try await analyze(pcm, module: module) { String($0.text.characters) }
                case .speech:
                    let module = SpeechTranscriber(locale: locale, preset: .transcription)
                    return try await analyze(pcm, module: module) { String($0.text.characters) }
                }
            } catch {
                try Task.checkCancellation()
                throw WisperError.message("Apple transcription couldn’t finish. Check the model in Settings or choose Whisper.")
            }
        }
        #endif
        throw Self.unavailable
    }
}

#if compiler(>=6.2)
@available(macOS 26, *)
private extension AppleLiveTranscriber {
    static func prepare<M: LocaleDependentSpeechModule>(
        _ model: AppleSpeechModel, install: Bool, module: (Locale) -> M
    ) async throws -> Self? {
        let english = Locale.current.language.languageCode == .english ? Locale.current : Locale(identifier: "en_US")
        guard let locale = await M.supportedLocale(equivalentTo: english) else { throw unavailable }
        let selected = module(locale)
        let status = await AssetInventory.status(forModules: [selected])
        guard status != .unsupported else { throw unavailable }
        // Shared models can be installed and usable even when this app has
        // not reserved the locale and AssetInventory returns .supported.
        if await format(for: selected) == nil {
            guard install else { return nil }
            try Task.checkCancellation()
            if let request = try await AssetInventory.assetInstallationRequest(supporting: [selected]) {
                try await request.downloadAndInstall()
            }
            guard await format(for: module(locale)) != nil else { throw unavailable }
        }
        return Self(model: model, locale: locale)
    }

    static func format(for module: any SpeechModule) async -> AVAudioFormat? {
        await module.availableCompatibleAudioFormats.first {
            $0.sampleRate == 16_000 && $0.channelCount == 1 && $0.commonFormat == .pcmFormatInt16
        }
    }

    func analyze<M: SpeechModule>(_ pcm: AsyncStream<Data>, module: M,
                                  text: @escaping @Sendable (M.Result) -> String) async throws -> String {
        guard let format = await Self.format(for: module) else { throw Self.unavailable }
        let analyzer = SpeechAnalyzer(modules: [module])
        let inputs = pcm.map { data in
            try Task.checkCancellation()
            guard data.count > 0, data.count.isMultiple(of: 2), data.count <= 32_768,
                  let buffer = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: UInt32(data.count / 2)),
                  let samples = buffer.int16ChannelData?[0] else { throw Self.unavailable }
            buffer.frameLength = buffer.frameCapacity
            _ = data.copyBytes(to: UnsafeMutableRawBufferPointer(start: samples, count: data.count))
            return AnalyzerInput(buffer: buffer)
        }
        return try await withTaskCancellationHandler {
            try Task.checkCancellation()
            // These presets request final segments only. Preserve Apple's
            // inter-segment punctuation and spacing, including the last tail.
            let result = Task {
                var transcript = ""
                for try await segment in module.results {
                    try Task.checkCancellation()
                    transcript += text(segment)
                }
                return transcript
            }
            do {
                _ = try await analyzer.analyzeSequence(inputs)
                try Task.checkCancellation()
                try await analyzer.finalizeAndFinishThroughEndOfInput()
                return try await result.value
            } catch {
                result.cancel()
                await analyzer.cancelAndFinishNow()
                _ = await result.result
                throw error
            }
        } onCancel: {
            Task { await analyzer.cancelAndFinishNow() }
        }
    }
}
#endif
