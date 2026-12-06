# Open Wisper

Offline English dictation for macOS. Press a shortcut to record, then press it again to insert the transcript at your cursor. Everything runs on your Mac, with no account required.

## Download for macOS

**[Download Open Wisper Swift 1.0.0-rc.3](https://github.com/Akib306/open-wisper/releases/download/swift-v1.0.0-rc.3/Open-Wisper-Swift-1.0.0-rc.3-macos-arm64.zip)**

Requires an **Apple Silicon Mac** (M-series) and **macOS 14 or later**. The approximately 610 MB ZIP includes the app, speech engine, and three English models.

1. Unzip the download, drag **Open Wisper Swift.app** to **Applications**, and open it there.
2. If macOS blocks the app, dismiss the warning. Open **System Settings → Privacy & Security**, scroll to **Security**, and click **Open Anyway** for **Open Wisper Swift**. Authenticate if macOS asks, then confirm. [First-launch guide](native/swift/README.md#if-macos-blocks-the-first-launch)
3. Open the app from the menu bar. Choose **Enable cursor insertion…** and allow **Open Wisper Swift** under **System Settings → Privacy & Security → Accessibility**. Allow microphone access when you first record.
4. Put your cursor in a text field. Press **Command–Shift–Space** to start recording and press it again to stop. You can change the shortcut in Settings. If the field cannot receive the transcript, the app offers Review and Copy.

[Release notes and SHA-256 checksum](https://github.com/Akib306/open-wisper/releases/tag/swift-v1.0.0-rc.3) · [Swift install and usage guide](native/swift/README.md) · [Swift changelog](native/swift/CHANGELOG.md)

## Project guides

- [Swift app](native/swift/README.md#build-from-source-developers) for source builds, engine provisioning, and tests. [Release record](docs/releases/swift-v1.0.0.md) · [Verification status](docs/swift-status.md)
- [Rust app](native/rust/README.md) for the independent native implementation. [Verification status](docs/rust-status.md) · [Rust handoff](docs/rust-handoff.md)
- [Electron MVP](mvp/README.md) for the original reference implementation. [Historical measurements](mvp/BENCHMARK.md)
- [Native behavior contract](docs/native-contract.md), [implementation plan](docs/native-plan.md), and [macOS signing and updates](docs/macos-updates.md)
