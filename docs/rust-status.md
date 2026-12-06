# Rust developer preview verification

Date: November 14, 2026. This is an independent implementation under
[`native/rust`](../native/rust/README.md), not a Swift wrapper or WebView. It is a
developer preview **0.2.0/build 2**, not a conformance-certified replacement for
the Swift release. See the [Rust changelog](../native/rust/CHANGELOG.md).

Staged artifact: `native/rust/dist/Open Wisper Rust Next.app`, bundle identity
`dev.akib.openwisper.rust`, version 0.2.0/build 2. Main executable SHA-256:
`a59494419b613c3c93d2e70a85c96bbece70adcd6dc2d2fa7e5c1dde0b1e5912`.
The final packaged executable passed both native CLI checks below. The previously
running Rust app was preserved; this artifact was not launched in normal app mode.

## Implemented

- Native AppKit menu-bar app, explicit Ready/Review/Settings Pebble window and
  nonactivating bottom pill; idle launch has no capture or permission request.
- Rust-owned CoreAudio capture with a preallocated bounded callback handoff,
  worker-side anti-aliased conversion and final-frame flush to mono 16 kHz PCM16.
- Serialized generation-tagged coordination, one validation/inference worker,
  cancellation and stale-result rejection, one-time delivery authorization,
  direct-argv bounded process supervision, deadlines and TERM/KILL/reaping.
- Strict pinned engine profiles and artifact hashes; bundled `base.en` default,
  `tiny.en-q5_1` and `small.en`, with explicit custom-profile support.
- Focus/process/selection/security-checked native selected-text delivery, guarded
  browser/unsupported-selection Paste, and explicit Review/Copy. AX/Paste requests
  are not called verified insertion; ambiguous native results never retry.
- Adaptive light/dark Pebble UI, selected navigation, wrapping long transcripts,
  direct Accessibility recovery and permission refresh preserving unsaved forms.
- Native profile chooser, worker-based verification without recording, recording
  and inference limit controls, and correctly labeled worker time/peak RSS.
- Marked, lifetime-locked private workspaces and bounded owned stale recovery.
- Atomic settings, transactional registered shortcuts, private owned WAV sessions,
  a lifetime instance lock and separate `dev.akib.openwisper.rust` identity.
- Cached-model packaging, nested-worker digest verification, third-party notices
  and ad-hoc signing without an Apple account or changes to the Swift app.

## Automated validation

On Apple Silicon, Rust 1.100.0, with `MACOSX_DEPLOYMENT_TARGET=14.0`:

- `cargo test --locked --workspace`: **40 passed** (13 core, 17 platform, 10 app).
- `cargo fmt --all --check`: passed.
- `cargo clippy --locked --workspace --all-targets -- -D warnings`: passed.
- Packaging safety tests: **4 passed**.
- `--ui-check`: **48 synthetic cases passed** (eight states × two appearances ×
  three sizes), including long-text scroll range, action state and timed app-loop
  exit. Actual offscreen native PNGs were inspected in two bounded rounds.
- `--clipboard-check`: passed using only an isolated named pasteboard, covering
  lazy text supply, marker reads, valid rich restoration, newer-copy preservation,
  cancellation, oversized data and file promises. The malformed initial RTF
  fixture was correctly refused and then replaced with valid synthetic RTF.
- Mutation check: removing browser routing to Paste made the targeted regression
  fail; the mutation was restored before all final validation.
- Release build, content-free CLI self-check, source-profile validation and all
  three packaged engine/model profile checks passed during implementation.
- Packaged plist and strict/deep code-signature checks passed during implementation;
  the executable is arm64 with a macOS 14.0 deployment target.

The main agent independently reran tests, formatting, lint, release build, source
profile validation and packaging checks before handoff.
Unit tests compile/link native frameworks. The separate native checks create
synthetic views and a named scratch pasteboard. None registers a live shortcut,
requests permissions, starts the microphone, inspects real editor contents, uses
the general clipboard or injects input. The named-pasteboard check required a
sandbox exception for local pasteboard IPC; it required no login or OS grant.
No Rust-versus-Swift accuracy, memory, latency or performance result is claimed.

## Independent review follow-up

- Failed transcription/WAV operations now explicitly attempt cleanup and report
  any cleanup failure separately. Two regression tests cover confirmed cleanup
  and an interrupted workspace whose audio cannot safely be removed.
- Ready explains that stopping in the activated app uses Review/Copy. Use the
  nonactivating pill or shortcut with the editor focused for cursor insertion;
  the app never guesses or reactivates a previous editor.
- A suspected resampler filter-delay truncation was not reproduced. A new
  synthetic impulse test checks both recording boundaries at seven input rates
  from 8 kHz to 192 kHz, including 44.1 and 48 kHz. Impulse peaks remain within
  two output samples of their expected positions, including immediately before
  Stop. Existing final-partial-buffer, anti-aliasing and duration tests also pass;
  no speculative filter-delay adjustment was made.
- Cancelled/stale worker completion now unlocks existing controls without reopening
  a hidden indicator. Settings actions also follow the shared busy state.
- Timer-driven app-loop exit now posts an event after Stop and passed a native
  synthetic run-loop check. Real capture/worker teardown still needs live testing.
- The requested Terra High UI/recovery and Luna High policy delegates failed at
  the ChatGPT usage limit. Only the policy draft remained; the main agent reviewed
  it and completed implementation/verification inline under the skill fallback.
  No provider switching or native-agent retry was used.

## Known deviations from the target contract

- Guarded Paste is implemented but has not been accepted against real native,
  browser/contenteditable or Electron editor fields. Conservative metadata checks
  still reject missing/unknown ancestry, selection or process information.
  Multiline delivery is limited to recognized native document apps or eligible
  web text areas; known terminals reject all automatic insertion.
- Safe crash recovery applies only to new marked workspaces older than one day.
  Legacy/unmarked, fresh, active and unknown entries remain private; entries with
  invalid ownership, permissions, markers or file shape are retained for inspection; no recursive deletion or secure-erasure claim is made.
- There is no persistent transcript history, updater, notarized Rust download,
  GUI/worker resource dashboard, or supported Windows/Linux native application.
  Worker peak RSS is available; comparative resource/performance evidence is not.
- This continuation stages a separate `Open Wisper Rust Next.app`; it does not
  overwrite, install, launch, quit, or change permissions for the user's current app.

## Pending manual release gates

- [ ] Packaged launch, idle invisibility and second-instance behavior.
- [ ] Microphone allow/deny/revoke, explicit Accessibility setup and shortcut conflicts.
- [ ] Real capture, five-minute automatic Stop, overflow/device changes and teardown.
- [ ] End-to-end offline dictation with original or consented synthetic fixtures.
- [ ] Stop/Cancel first-click focus, no activation on completion, display/Dock/fullscreen placement.
- [ ] Interactive resizing/settings scrolling, VoiceOver, keyboard navigation and live appearance changes. Synthetic long-text/light/dark checks passed.
- [ ] Native editor, terminal, browser, secure-field and changed-selection/focus matrix.
- [ ] No wrong-target insertion, duplicate delivery, submission or post-cancel input.
- [ ] Quit/timeout/forced worker termination with real inference and owned-file cleanup.
- [ ] Offline/content-egress observation and source-build reproducibility/provenance review.

Local baseline requires **zero account logins/MFA** and reuses the existing engine
cache. Rust is a separate app: it requires its own initial microphone grant and
Accessibility settings flow if insertion is enabled. Ad-hoc rebuilds may require
renewed macOS consent. Do not run Swift and Rust with the same registered shortcut.
