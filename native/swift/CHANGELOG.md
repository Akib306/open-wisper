# Open Wisper Swift changelog

## 1.0.0-rc.5 — December 25, 2026

- Choose Apple Speech or Apple Dictation to transcribe while recording on macOS 26 and later. Keep the existing Whisper choice when switching engines.
- Put all three engine choices at the top of Settings. Leave room for the scrollbar, adapt controls to compact windows and show the build number under General.
- Remove Tiny from Swift’s model menu and bundle. Existing Tiny selections move to Base while preserving other preferences.
- Optionally correct grammar and punctuation after Stop with a personal OpenAI API key stored in macOS Keychain. Cleanup is off by default. Review can show the original.
- Show finalization and cleanup timings in the memory details. [Model comparison and measurements](SpeechModels.md)

Local Apple Silicon package, bundle 1.0.0, build 5. [Release record and checksum](../../docs/releases/swift-v1.0.0.md#fifth-candidate--december-25-2026)

## 1.0.0-rc.4 — December 7, 2026

- Bring Prism Liquid Glass to the Ready, Review, and Settings window with four saved themes.
- Apply the chosen theme to the bottom recording pill, including its controls and status text. A visible pill updates when the theme changes.

[GitHub prerelease](https://github.com/Akib306/open-wisper/releases/tag/swift-v1.0.0-rc.4) · Bundle 1.0.0, build 4.

## 1.0.0-rc.3 — December 6, 2026

- Fix Chrome falling back to Copy when a focused editor has a caret but Chrome has yet to expose it to macOS Accessibility. Open Wisper now activates Chrome’s accessibility tree when recording starts.
- Add a first-launch guide for macOS **Open Anyway** and cursor-insertion permissions.

[GitHub prerelease](https://github.com/Akib306/open-wisper/releases/tag/swift-v1.0.0-rc.3) · Bundle 1.0.0, build 3.

## 1.0.0-rc.2 — November 15, 2026

The UI and cursor-delivery update is available as [GitHub prerelease `swift-v1.0.0-rc.2`](https://github.com/Akib306/open-wisper/releases/tag/swift-v1.0.0-rc.2). It packages the verified installed build without rebuilding or re-signing; bundle metadata remains 1.0.0/build 2. The first candidate remains available under its original tag.

### Fixed

- Simplify dictation and Settings copy, show actionable engine setup, and keep Copy/Clear visible with long transcripts.
- Show brief Copied feedback and a retryable Copy failure in the bottom pill while retaining the current-session privacy rules.
- Add Command-1/2/3 navigation for Ready, Review and Settings; retain visible transcription peak memory.
- Resolve text inputs exposed through focused accessibility containers while retaining destination and selection checks.
- Accept writable native text views that do not implement the optional Accessibility enabled attribute; explicit disabled states and failed reads still block insertion.
- Keep the last transcription's peak memory visible in Ready and Review, including at the minimum window size and before the first run.

## 1.0.0 — release candidate, November 14, 2026

The final Swift feature baseline before independent Rust development. See the [release record](../../docs/releases/swift-v1.0.0.md) for verification and pending live acceptance. The ready-to-run Apple Silicon app is available as [GitHub prerelease `swift-v1.0.0-rc.1`](https://github.com/Akib306/open-wisper/releases/tag/swift-v1.0.0-rc.1); stable acceptance remains pending.

### Added

- A ready-to-run macOS app ZIP and checksum in GitHub Releases, with download-and-drag installation and all engine/model assets included.
- Offline English menu-bar dictation with a configurable toggle shortcut, explicit microphone capture, and a five-minute maximum recording limit.
- Bundled `tiny.en-q5_1`, `base.en` (default), and `small.en` Whisper models, plus custom-profile selection while idle.
- A solid bottom recording pill and separate Pebble window for Settings and memory-only transcript review.
- Cursor insertion with target/selection validation and a quiet Review/Copy fallback; explicit opt-out remains available.
- Cancellation and worker cleanup, safe temporary-audio recovery, validated atomic settings, single-instance GUI behavior, read-only delivery diagnostics, and engine peak-RSS reporting.
- Packaged third-party license notices, version 1.0.0/build 2 metadata, release review records, and a Rust implementation handoff.

### Fixed

- Cancelling at the preparation, finalization, or transcription transition no longer starts the next operation after the session has been revoked.
- Clearing an engine profile during verification no longer leaves the app stuck in its checking state.
- Bottom-pill review actions stay synchronized with Copy and Dismiss in Pebble. Failed Copy keeps recovery available; closing idle review clears its transcript.
- Cancellation feedback remains visible after returning to idle, and completion timers from earlier sessions cannot hide a new recording indicator.

The pill/lifecycle fixes were implemented in the preceding `332e1df` baseline and are included in this candidate. Model selection remains experimental; live editor/device/display acceptance and controlled comparative benchmarks remain open. No automatic updater is enabled.
