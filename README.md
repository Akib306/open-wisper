# Open Wisper

English dictation for macOS. Press a shortcut to record, then press it again to insert the transcript at your cursor. Speech recognition runs on your Mac with no account required.

## Download for macOS

**[Download Open Wisper Swift 1.0.0-rc.4](https://github.com/Akib306/open-wisper/releases/download/swift-v1.0.0-rc.4/Open-Wisper-Swift-1.0.0-rc.4-macos-arm64.zip)**

Requires an **Apple Silicon Mac** (M-series) and **macOS 14 or later**. The approximately 610 MB ZIP includes the app, speech engine, and three English models.

1. Unzip the download, drag **Open Wisper Swift.app** to **Applications**, and open it there.
2. If macOS blocks the app, dismiss the warning. Open **System Settings → Privacy & Security**, scroll to **Security**, and click **Open Anyway** for **Open Wisper Swift**. Authenticate if macOS asks, then confirm. [First-launch guide](native/swift/README.md#if-macos-blocks-the-first-launch)
3. Open the app from the menu bar. Choose **Enable cursor insertion…** and allow **Open Wisper Swift** under **System Settings → Privacy & Security → Accessibility**. Allow microphone access when you first record.
4. Put your cursor in a text field. Press **Command–Shift–Space** to start recording and press it again to stop. You can change the shortcut in Settings. If the field cannot receive the transcript, the app offers Review and Copy.

[Release notes and SHA-256 checksum](https://github.com/Akib306/open-wisper/releases/tag/swift-v1.0.0-rc.4) · [Swift install and usage guide](native/swift/README.md) · [Swift changelog](native/swift/CHANGELOG.md)

## Swift 1.0.0-rc.5

The locally packaged candidate adds live, on-device Apple Speech and Apple Dictation on macOS 26 or later. Whisper works on macOS 14 or later and bundles Base English and Small English. Optional grammar cleanup sends the final transcript to OpenAI using your API key and is off by default.

[Build and packaging instructions](native/swift/README.md#build-from-source-developers) · [Model comparison](native/swift/SpeechModels.md) · [Candidate verification and checksum](docs/releases/swift-v1.0.0.md#fifth-candidate--december-25-2026)

## Project guides

- [Swift app](native/swift/README.md#build-from-source-developers) for source builds, engine provisioning, and tests. [Release record](docs/releases/swift-v1.0.0.md) · [Verification status](docs/swift-status.md)
- [Rust app](native/rust/README.md) for the independent native implementation. [Verification status](docs/rust-status.md) · [Rust handoff](docs/rust-handoff.md)
- [Native behavior contract](docs/native-contract.md), [implementation plan](docs/native-plan.md), and [macOS signing and updates](docs/macos-updates.md)
