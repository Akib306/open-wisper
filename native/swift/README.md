# Open Wisper Swift for macOS

English dictation in a native macOS menu-bar app. Transcription runs locally and follows the text field and selection captured at Stop. Review and Copy are available when insertion needs your attention.

**Latest packaged candidate is 1.0.0-rc.5 (bundle 1.0.0, build 5).** It includes [live Apple engines and optional grammar cleanup](#live-transcription-and-grammar-cleanup). The GitHub download below is rc.4. [Changelog](CHANGELOG.md) · [Release record](../../docs/releases/swift-v1.0.0.md)

## Download and install

1. **[Download Open Wisper Swift for Apple Silicon](https://github.com/Akib306/open-wisper/releases/download/swift-v1.0.0-rc.4/Open-Wisper-Swift-1.0.0-rc.4-macos-arm64.zip)**. The ZIP is about 610 MB and includes the offline engine and three English models. On the [GitHub release page](https://github.com/Akib306/open-wisper/releases/tag/swift-v1.0.0-rc.4), the app ZIP is under **Assets**.
2. Unzip the download and drag **Open Wisper Swift.app** into **Applications**. If you are updating, quit the old app before replacing it.
3. Open the app from **Applications**. Its controls live in the menu bar. On your first recording, allow microphone access. For automatic insertion, turn on **Open Wisper Swift** under **System Settings → Privacy & Security → Accessibility**. The app’s **Enable cursor insertion…** button takes you there.

The app requires an Apple Silicon Mac with macOS 14 or later. Updates to the ad-hoc-signed app can require renewed macOS permissions.

### If macOS blocks the first launch

The app is ad-hoc signed and lacks Apple notarization. If you downloaded it from this project’s release page and trust it, approve this app in macOS.

1. Try opening **Open Wisper Swift.app** from **Applications**. Dismiss the warning with **Done**.
2. Open **System Settings → Privacy & Security** and scroll down to **Security**. Find the message about **Open Wisper Swift** and click **Open Anyway**. Apple makes this button available for about an hour after the blocked attempt. Try opening the app again if the button has expired.
3. Authenticate with Touch ID or your Mac password if prompted, then confirm **Open** or **Open Anyway**. macOS saves the exception for this app.

![macOS Privacy & Security showing Open Anyway beside a blocked app under Security](https://cdsassets.apple.com/live/7WUAS350/images/macos/sequoia/macos-sequoia-system-settings-privacy-and-security-open-app-anyway.png)

Apple’s screenshot shows “Example App.” Look for **Open Wisper Swift** in the same spot. [Apple’s first-launch guidance](https://support.apple.com/en-ca/102445)

Gatekeeper’s **Open Anyway** lets the app launch. The separate **Accessibility** switch lets it insert text in other apps.

## Use

1. Choose **Enable cursor insertion…** in Open Wisper and enable this app in **System Settings → Privacy & Security → Accessibility**. This is needed once for inserting into other apps; macOS may require renewed access after re-signing. The app cannot grant itself access.
2. Place the cursor in a text field. Press **Command–Shift–Space** to start recording, then press again to stop. A nonactivating pill stays visible at the bottom of the display, above the Dock. The shortcut can be changed in Settings; an occupied combination leaves the previous registration intact. Allow microphone access on the first recording.
3. After local transcription and any enabled cleanup, words go to the field and selection captured at Stop. The app does not pop up or take focus. Web editors use one targeted Paste, even if they report writable `AXSelectedText`. Native fields use direct selected-text replacement where supported, otherwise Paste. It checks process identity, element, selection, editability, and security before writing. Keep the destination unchanged while transcription finishes.
4. If insertion cannot proceed, the quiet indicator offers **Review** and **Copy**. Only choosing Review opens the app. To review every transcript, open Settings and turn off **Insert at cursor after Stop** (**Insert at cursor when dictation stops** in rc.4). Closing/dismissing review or starting another session clears the in-memory transcript. Closing the window during recording leaves the visible indicator and menu controls running.

At Start, the app asks the foreground editor to expose its accessibility tree using Electron’s `AXManualAccessibility` handshake and queries the application role and focus to initialize Chrome and WebKit. It repeats preparation if you switch apps while recording. The destination is captured at Stop. For apps launched outside Launch Services, Open Wisper checks the process start time with macOS if the launch date is missing.

Text fields, text areas, search fields and editable combo boxes can receive dictation. Some web editors appear as a focused group or web area. Open Wisper requires evidence of editability and a selection it can recheck, including a single range from a range list or the two opaque endpoints of a WebKit selection. It never reads the selected text. Web editors must expose a writable value or explicitly report editability because even read-only web fields can advertise writable `AXSelectedText`.

Focus resolution follows explicit focus links within the same process, bounded to 16 elements and 250 ms. If neither the system nor the application reports a focused element, Open Wisper checks the focused window’s explicit focus link. It never searches for the first available input. The secure-field check allows 128 ancestors and 250 ms. Missing ancestry, secure fields, disabled controls and changed selections block insertion. A missing optional `AXEnabled` is accepted only when macOS reports that the attribute is unsupported and the editor provides positive editability evidence.

Paste temporarily puts the transcript on the clipboard. Up to 8 MiB, 16 items, and 32 types per item are preserved in memory; declared promised-file data is rejected. Text is supplied when requested, with a two-second request timeout and a 500 ms restoration grace period after a request. Ownership-marker reads do not consume text. The previous contents are restored only while the clipboard change count and the app’s unique marker still match. A newer user/app copy is left alone. A clipboard manager can also request text, so neither a data request nor the grace period proves insertion; external editors and clipboard managers still need compatibility testing. No request observed means an ambiguous outcome, not permission to retry automatically.

The app never activates another app to deliver text, writes a whole document value, presses Return, submits a form, or retries an ambiguous insertion. Known terminals and secure fields are blocked. AX success or emitted Paste is an **insertion request**, not verified final text. A focus race across processes cannot be eliminated by these checks; live editor conformance remains a release gate.

**Cancel** immediately revokes delivery, stops capture, and terminates the worker. An unresponsive worker is killed after two seconds. Quit waits for normal cleanup. Cancel and Quit do not wait for an unanswered microphone permission request; any late response cannot start the cancelled session, though macOS controls the dialog itself. Recording automatically stops at the selected limit (five minutes maximum); the hard audio-frame cap also stops hardware if the UI timer is delayed. Device/format changes and sleep interrupt capture instead of silently resuming it.

Use **Command-comma** for Settings and **Command-Q** to quit. The Edit menu supports Copy and Select All in selectable text and Paste in the API key field.

Use **Command-1**, **Command-2**, and **Command-3** for Ready, Review, and Settings. **Command-Return** starts/stops from the window or opens engine setup when needed; **Command-Shift-C** copies in Review. Copy and Clear remain visible with long transcripts. Closing the window or starting a new recording clears the current transcript; no history is saved.

### Live transcription and grammar cleanup

In rc.5, open **Settings → Transcription**. Start with **Apple Speech** on macOS 26 or later. **Apple Dictation** uses the same model family as system Dictation. Both process speech on your Mac while you talk and insert the final text once, after Stop. The indicator says **Live**. No draft text goes into the editor. The app uses your Mac’s English locale or US English for a non-English locale. If needed, choose **Download English model** once. macOS manages the assets. No speech is sent to Apple for recognition.

**Whisper** still works offline on macOS 14 or later, with Base English and Small English. Base is the default for new installs and replaces Tiny for anyone who had selected it. It processes the full recording after Stop. Your existing model choice is preserved when you try Apple and switch back. An unsupported or missing live model offers setup or a return to Whisper. [See model options, timings and limitations](SpeechModels.md).

**Grammar cleanup is off by default.** Choose **Settings → Grammar cleanup → Add key…**, paste your own OpenAI API key and choose **Save & enable**. The switch lets you pause cleanup without reentering the key. **Remove key** deletes the login Keychain entry on this Mac and disables cleanup. Revoke a key with OpenAI separately if needed. The app reads an enabled key once at launch or when you enable it. It never writes the key into the settings file.

When enabled, every nonempty final transcript, including review-only dictation, can be sent to OpenAI after Stop to fix grammar, capitalization and punctuation. The app sends no audio, partial results, clipboard contents or surrounding editor text. OpenAI API charges and [provider retention policies](https://developers.openai.com/api/docs/guides/your-data) apply. The request uses `store: false`, which does not disable abuse-monitoring retention. Cancel prevents a pending insertion but cannot retract an already sent request. Leave cleanup off for entirely local dictation.

Cleanup adds a network round trip. The request times out after five seconds. Missing credentials, rejected edits or network failures keep the original transcript and show a notice. If OpenAI rejects your key, further requests pause until you replace or reenable it, or relaunch. A model can still change meaning. Expand **Original transcript** in Review to compare changes. Both versions clear on dismissal, window close or a new recording. Turn off automatic insertion to check edits before using them.

Local dictation needs **zero account logins or MFA prompts**. An existing API key also needs zero account sign-ins inside the app. To get a new key, you may need one provider sign-in with its required MFA and API billing setup. macOS may ask for Keychain access after re-signing or when the login Keychain is locked. No per-dictation login or key entry is required.

### Peak transcription memory

The Ready and Review screens keep **Transcription peak** visible in a footer, including at the minimum window size, with a placeholder before the first run. This is the engine worker's maximum resident set size (RSS), collected with macOS `wait4` / `ru_maxrss` when reaping the process, including workers too brief to appear in Activity Monitor. It includes model and engine working memory, excludes the GUI and system services, and is not Activity Monitor's physical-footprint metric or a combined app-tree peak. macOS reports this value in bytes; the UI formats it using memory units.

The reading survives dismissing a transcript and starting or cancelling another recording. It is replaced when another engine run returns successfully. Apple engines use system services and report **Unavailable**. Failed or cancelled engine runs leave the previous reading intact. The value stays in memory only and resets when the app quits. The info button shows audio duration, Whisper worker time or Apple finalization time, cleanup duration when applicable, and time from Stop through delivery or Review.

The recording pill and transcript use solid surfaces. The window navigation and Ready shortcut use Liquid Glass on macOS 26 and newer when built with the macOS 26 SDK, with a frosted material fallback on earlier versions.

macOS may request Touch ID or a password when changing Accessibility settings. A fresh packaged app needs microphone access and one Accessibility setup flow for cursor insertion; review-only mode needs no Accessibility access. The Carbon shortcut does not request Input Monitoring. Local dictation requires no AppleScript Automation, Screen Recording, cloud account, API key or subscription. The development bundle uses ad-hoc signing tied to the executable hash, so rebuilding can require renewed Accessibility approval. A stable bundle ID alone does not guarantee permission continuity; validate it after an update.

## Build from source (developers)

The app is implemented in Swift 6, AppKit, and SwiftUI, with AVAudioEngine capture and a C11 atomic ring for realtime buffer handoff. Source builds require macOS 14 or later, an Apple Swift 6 toolchain, and Python 3 for provisioning and packaging. Build with Swift 6.2 and the macOS 26 SDK or later for Apple live transcription. Building the engine from scratch also requires CMake. Run from the repository root.

```sh
python3 tools/engine/provision.py
bash native/swift/scripts/build-app.sh
open 'native/swift/dist/Open Wisper Swift.app'
```

The first command reuses and verifies the existing engine profile. If artifacts are absent, use `python3 tools/engine/provision.py --build` instead. See [engine provisioning](../../tools/engine/README.md) for offline imports and provenance.

The build script downloads and verifies `base.en` and `small.en` at a pinned upstream revision, caching them under `tools/engine/runtime/models` (override with `OPEN_WISPER_MODEL_CACHE`). It bundles both models and the verified engine with relative manifests and approximately 636 MB of model data. Packaging requires network access on a cache miss. Bundled Whisper dictation with grammar cleanup off needs no network, login or model download. The Settings picker defaults to base.en and persists the choice. Custom profiles for Base and Small remain supported. Set `OPEN_WISPER_PROFILE=/absolute/path/manifest.json` to provide the engine profile used for packaging. Missing or hash-mismatched assets fail verification rather than silently selecting another model.

The build script refuses to replace a running app, because rebuilding does not update its loaded code or in-memory settings. Quit the app after keeping any transcript you need before rebuilding its bundle. The default development output is `native/swift/dist/Open Wisper Swift.app`. To update the installed app, quit it and run `OPEN_WISPER_APP_DIR="/Applications/Open Wisper Swift.app" bash native/swift/scripts/build-app.sh`, then open that installed bundle.

The local bundle is ad-hoc signed with the stable ID `dev.akib.openwisper.swift`. It is not notarized. To use an existing signing identity, set `SIGNING_IDENTITY` when building. Rebuilding an ad-hoc-signed app may require renewed macOS permission setup; keep one packaged copy at a stable location while testing.

Packaging assembles and validates a fresh staging bundle before replacing the stopped app, signs the nested worker before recording its packaged hash, and rejects engines with non-system dynamic dependencies. Failed downloads or signing leave the previous installation untouched. For durable signing and the proposed Sparkle OTA workflow, see [macOS updates and permissions](../../docs/macos-updates.md). No automatic updater is enabled yet.

The bundle includes engine/model licenses at `Contents/Resources/THIRD-PARTY-NOTICES.txt`, copied from [the source notice file](Resources/THIRD-PARTY-NOTICES.txt) before signing. These third-party notices do not select a license for the project's own source code.

Current development choice: keep ad-hoc signing without Apple Developer account setup. Revisit Sparkle only after the Rust app is implemented and the UI is polished; permission renewal may remain necessary in the meantime.

Only one GUI instance runs per user, including when launching a second bundle copy. Opening another copy returns to the existing app; an active recording keeps its nonactivating indicator. CLI checks and transcription commands can still run independently. Moving the bundle preserves settings and resolves its bundled engine profile at the new location.

## Development and verification

```sh
swift build --package-path native/swift
swift test --package-path native/swift --no-parallel
native/swift/.build/debug/OpenWisper --check-profile --profile tools/engine/runtime/manifest.json
native/swift/.build/debug/OpenWisper --transcribe-wav /path/audio.wav --profile tools/engine/runtime/manifest.json
```

Check cursor-insertion readiness without recording, posting events, reading document text, or changing the clipboard:

```sh
'/Applications/Open Wisper Swift.app/Contents/MacOS/OpenWisper' --check-delivery
```

Copy fallback can mean Accessibility is unavailable or that Open Wisper could not verify the destination. Check the running app’s report and reason before changing settings. If access is granted, toggling permissions will not fix a field that hides its selection. Readiness describes the current focus and cannot confirm that the editor accepted a past insertion.

The report includes `automaticInsertion`, `accessibilityGranted`, `eligibleFocusedField`, a failure `reason`, and content-free role/ancestry metadata. When the GUI is running, `source` is `running Swift app`: the command queries that process without activating it or changing the session’s saved target. If the GUI does not reply within two seconds, the report explicitly identifies the standalone CLI, whose permissions macOS may attribute to the launching terminal. A false Accessibility result from the running app requires enabling **Open Wisper Swift.app** in System Settings → Privacy & Security → Accessibility. A false eligible-field result can simply mean Settings or another noneditable surface is focused. This command never prompts, records, reads document text, or pastes.

The CLI accepts mono 16 kHz signed 16-bit PCM RIFF WAV, including extra metadata chunks, up to five minutes. It prints only the requested transcript; errors contain no worker stdout/stderr. CLI paths never request microphone or Accessibility permission. Use the packaged app for live capture, so macOS grants permissions to the application identity.

UI render checks without microphone access:

```sh
native/swift/.build/debug/OpenWisper --render-preview /tmp/open-wisper.png
native/swift/.build/debug/OpenWisper --render-preview /tmp/open-wisper-settings.png --preview-settings
native/swift/.build/debug/OpenWisper --render-preview /tmp/open-wisper-memory.png --preview-memory
native/swift/.build/debug/OpenWisper --render-indicator /tmp/open-wisper-pill.png --preview-state recording
native/swift/.build/debug/OpenWisper --render-indicator /tmp/open-wisper-processing.png --preview-state processing
native/swift/.build/debug/OpenWisper --preview-ui --preview-state recording
```

`--preview-memory` supplies an illustrative 128 MB reading for layout checks. Use `--preview-theme blue|amber|cherry|graphite` to choose a Prism palette or `--preview-compact` for the 340 × 420 pt minimum. The main window defaults to 414 × 440 pt. Settings and long transcripts scroll, and the transcription peak appears on Ready and Review. Offscreen bitmap renders use the styled fallback for the selected tab.

`--preview-state` accepts `idle`, `recording`, `processing`, `review`, `failure`, or `cancelled`. `--render-indicator` previews the bottom pill. `--preview-ui` exercises the real AppKit indicator/window lifecycle with fake capture, permissions, transcription, and delivery: no audio capture, inference, clipboard writes, insertion, global-hotkey registration, or settings-file writes. Stop finishes a sample transcript after two seconds; Cancel discards it. Preview settings start from defaults, not personal settings. Do not use its OS permission setup controls for validation; permission and actual insertion checks belong to the packaged production app.

Additional synthetic states are `long-review`, `copied`, and `copy-failed`. Copy success/failure in preview never changes the clipboard. `--preview-engine ready|apple|apple-grammar|missing|checking|failed` simulates engine availability. The Apple previews do not access a Keychain entry, speech service or grammar provider. `--preview-wide` renders 900 × 720 pt. `--preview-ui --preview-state idle` explicitly opens the test window. The [November 15 UX audit](../../docs/research/ui-audit-2026-11-15.md) records scores, native screenshots and validation limits.

### Bottom pill and Prism

Swift uses a single solid capsule in the selected Prism palette for all visible states, centered and bounded in the usable area at `visibleFrame.minY + 28` pt, above the Dock, without notch integration. Idle launch leaves both surfaces hidden. Placement follows the display selected at activation and responds to display configuration changes. Source changes alone do not replace the installed app.

Click the indicator's status to open the Prism window. Review selects transcript review and setup opens Settings. Stop and Cancel accept the first click without activating the app. Recording continues if you close or minimize Prism. The indicator briefly reports “Inserted” for verified insertion or “Insertion requested” for an unverified paste. Recovery remains available through explicit Review or Copy. The main window opens on request. Choose a palette for both the window and the pill under **Settings → General → Color theme** (**Appearance** in rc.4). The latest installation and permission checkpoint is recorded in [Swift verification status](../../docs/swift-status.md).

Copy and Dismiss update the pill even when used in Prism. Successful Copy hides the recovery pill and failed Copy leaves recovery available. Closing an idle review window clears its in-memory transcript. Starting another recording cancels any old completion-dismissal timer.

Tests exercise lifecycle races, cancellation at every stage, stale completions, one-time delivery, permission denial and cancellation before an unanswered request completes, settings/shortcut rollback, WAV framing and native conversion, anti-alias rejection, bounded ring behavior, engine integrity, hostile worker output, timeout/escalation, process-group cleanup, and safe stale-file recovery. See [verification status](../../docs/swift-status.md) for actual results and remaining manual checks.

## Storage and recovery

Settings: `~/Library/Application Support/dev.akib.openwisper.swift/settings.json`, versioned, validated, atomically replaced, and mode `0600`. Version 1 preview settings adopt cursor insertion in memory while keeping the selected shortcut, engine, and limits; the next save writes version 2. A version 2 explicit opt-out is preserved. Unsupported/corrupt settings are preserved and must be moved aside explicitly before restarting. No transcript/audio history is persisted there.

Whisper inference uses private `0700` directories named `session-<UUID>` within the current user's OS temporary directory, under `open-wisper-swift-sessions-v1-<uid>`. Only `.owner` and `audio.wav` are expected. Files are `0600`. Normal completion, failure, cancellation, and timeout clean them up. Startup recovery removes recognized, unlocked entries older than 24 hours without following symlinks. Unknown contents are left untouched. If recovery reports a problem, inspect only that app-owned directory manually. Deletion is not secure erasure, and abrupt OS/process termination can leave audio until recovery. Apple live transcription consumes in-memory audio without writing a session WAV or launching a Whisper worker.

## Scope

The Swift source supports local English dictation, Apple live transcription, optional OpenAI grammar correction, a configurable toggle shortcut, a recording indicator, native conversion, cancellation and limits, supervised Whisper, profile validation, guarded cursor insertion, review and copy, atomic settings and content-free timings.

Hold or Fn-only shortcuts, a device picker, streaming Whisper, voice activity detection, history, snippets, launch at login, multilingual profiles, an updater, and external comparative memory benchmarks remain outside this build. The release record retains the outstanding live acceptance gates.
