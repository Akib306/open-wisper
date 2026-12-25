# Swift dictation models · December 25, 2026

**Try Apple Speech first on macOS 26 or later.** It had the shortest wait after Stop on the test Mac and transcribed the short sample accurately. Apple Dictation is the closest public API to keyboard dictation. On older macOS versions, Base English is a practical starting point. Keep Small if it recognizes your speech better and the extra wait is acceptable.

These are choices in the [new Swift build](README.md#live-transcription-and-grammar-cleanup). Build 5 bundles Base and Small. The Tiny timing below is from the older rc.4 bundle. Both Apple engines use macOS language assets.

## How long did the Mac keep working after speech ended?

Median of three runs per duration on an M2 Pro, macOS 27.2.1, with grammar cleanup off. Timings exclude cursor insertion. The 66-second recording repeats the same 11-second speech six times.

| Local engine | 11 seconds of audio | 66 seconds of audio | When recognition runs |
| --- | ---: | ---: | --- |
| Apple Speech, Canadian English | 0.203 s | 0.250 s | During recording |
| Apple Dictation, Canadian English | 0.384 s | 0.686 s | During recording |
| Whisper Tiny English, Q5_1 (rc.4 only) | 0.445 s | 1.402 s | After Stop |
| Whisper Base English | 0.755 s | 2.521 s | After Stop |
| Whisper Small English | 2.264 s | 7.576 s | After Stop |

All three Whisper models and Apple Speech got the words in the short sample right, with punctuation differences. Apple Dictation changed “Americans” to “America” in the timed short runs. A single historical recording is a useful timing fixture and a poor basis for ranking accuracy across speakers, names, accents or noisy rooms. The repeated clip stresses duration and can affect decoding. No personal microphone audio was used.

### What the timings include

- **Whisper.** The rc.4 Swift app’s `--transcribe-wav` command ran against each bundled profile. Timings cover starting the CLI, reading the WAV, validating the profile, creating a private audio file, running and reaping the worker, and cleanup. There was one warm-up per condition, then three timed runs in rotating model order with warm filesystem caches. The app uses whisper.cpp v1.8.1, four CPU threads, Apple Accelerate and beam size five. An independent `--check-profile` run took a median 0.239 s for Small. Even eliminating that entire cost would leave most of the 7.576 s wait.
- **Apple.** A Swift debug harness fed the same [public JFK fixture](https://github.com/ggml-org/whisper.cpp/blob/a91dd3be72f70dd1b3cb6e252f35fa17b93f596c/samples/jfk.wav) through the app’s PCM converter and live adapter in 20 ms chunks at normal speed. The clock started at the last chunk and stopped after converter flush, analyzer finalization and transcript assembly. English assets were already installed. For the 66-second case, Apple Speech ranged from 0.230 to 0.258 s and Apple Dictation from 0.674 to 0.722 s.
- **Limits.** These are measurements of the remaining work, with differences in process startup and file handling. Microphone setup, real editors, clipboard restoration, model installation and network requests are outside the measurement. The app’s info button reports actual session time through delivery or Review separately. Paste can add a delay even after transcription completes.

In a source checkout with the whisper.cpp sample and both English assets installed, this runs the two 11-second replays without microphone, Accessibility, Keychain or API access.

```sh
OPEN_WISPER_TEST_APPLE_SPEECH=1 swift test --package-path native/swift --no-parallel --filter AppleLiveTranscriberTests
```

## Why these engines

The existing capture queue already drains and converts microphone samples during recording. Previously, every recognizer waited for the complete WAV. The Apple path feeds those same samples into a bounded stream, including the converter’s final partial buffer. Recognition can run while a sentence is being spoken. Stop freezes the insertion target, closes the stream and waits for the last results. There is one delivery attempt, with the same cancellation and target checks as Whisper. No partial text reaches the editor. On overflow or failure, the app reports an interruption instead of inserting a truncated result or switching models.

Apple’s [SpeechAnalyzer](https://developer.apple.com/documentation/speech/speechanalyzer) supports both of these on-device modules.

- [SpeechTranscriber](https://developer.apple.com/documentation/speech/speechtranscriber) is designed for general conversation and longer speech. The app uses its final transcription preset.
- [DictationTranscriber](https://developer.apple.com/documentation/speech/dictationtranscriber) uses the same speech recognition models as system dictation. The app uses its long dictation preset with punctuation. Keyboard integration, device, locale and OS version can change what appears on an iPhone.

The app checks for a usable 16 kHz mono PCM16 format. [Apple documents](https://developer.apple.com/documentation/speech/speechmodule/availablecompatibleaudioformats) that a missing asset yields an empty format list. This matters because this Mac reported shared, usable models with an inventory status of “supported.” [AssetInventory](https://developer.apple.com/documentation/speech/assetinventory) manages explicit downloads in Settings. The app uses no second microphone tap and requires no third-party speech library for these engines.

## Other options checked

These candidates were reviewed from upstream documentation. They were neither bundled nor timed here.

| Option | Relevance to the Swift app |
| --- | --- |
| [NVIDIA Parakeet EOU 120M and Parakeet Unified 0.6B via FluidAudio](https://github.com/FluidInference/FluidAudio/blob/main/Documentation/Models.md#streaming-transcription-true-real-time) | Local streaming models. EOU offers small chunks and end-of-utterance detection. Unified adds punctuation and capitalization. Good next candidates for a separate Swift benchmark if Apple accuracy falls short. |
| [NVIDIA Nemotron Speech Streaming 0.6B](https://huggingface.co/nvidia/nemotron-speech-streaming-en-0.6b) | Streaming English recognition. FluidAudio provides Core ML variants with different chunk sizes. A new model bundle, dependency and license review would be needed. |
| [Parakeet TDT v3](https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3) | Multilingual batch model. A fast batch decoder can shorten the wait, but the app would need separate logic to process overlapping windows during speech. |
| [Whisper models](https://github.com/openai/whisper#available-models-and-languages), [WhisperKit](https://github.com/argmaxinc/argmax-oss-swift) and [whisper.cpp v1.9.6](https://github.com/ggml-org/whisper.cpp/releases/tag/v1.9.6) | Medium English, large-v3 and turbo are options beyond the bundled weights. WhisperKit is a Swift/Core ML runtime. The newer whisper.cpp release is an engine update. Changing weights or updating the binary alone would leave the current Stop-first workflow in place. |
| OpenAI [GPT-Live-Transcribe](https://developers.openai.com/api/docs/guides/realtime-transcription) and [GPT-Transcribe](https://developers.openai.com/api/docs/guides/speech-to-text) | Cloud choices for streaming and recorded files. Both require sending audio off the Mac and incurring API usage. The Swift app keeps speech local even with grammar cleanup enabled. |

## Grammar and privacy

The optional [GPT-6 Luna](https://developers.openai.com/api/docs/models/gpt-6-luna) integration uses the [Responses API](https://developers.openai.com/api/docs/guides/text) with reasoning effort set to `none` and a [structured output](https://developers.openai.com/api/docs/guides/structured-outputs) containing only the correction. It makes one text request after recognition. The app rejects redirects, caps response size and requests no stored response. [OpenAI’s retention policy](https://developers.openai.com/api/docs/guides/your-data) still applies. A provider failure, timeout or questionable edit falls back to the original text. Checks for changed numbers, negations, links, unexpected line breaks and large wording changes are heuristics. Review sensitive text before using it.

Provider responses were simulated, including denied access, quota errors, invalid output and network failure. No paid API call was made. The key lifecycle was exercised using a disposable Keychain item. Live provider latency and real editing quality remain unmeasured. The [installation check](../../docs/swift-status.md) covers macOS permissions after re-signing.

For a future key-free cleanup option, Apple’s [SystemLanguageModel](https://developer.apple.com/documentation/foundationmodels/systemlanguagemodel) runs on device where Apple Intelligence is available. Its availability and editing quality need separate testing.
