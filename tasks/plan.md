# Rust application implementation

## Goal and architecture

Implement the independent macOS Rust application specified by `docs/rust-handoff.md` and `docs/native-contract.md`, under `native/rust`. Keep Swift and Electron unchanged. Use native AppKit surfaces, not a WebView, with a separate Rust bundle identity and preferences. Reuse the existing verified whisper.cpp artifacts and packaging utility rather than rebuilding or downloading models unnecessarily.

## Implementation boundaries

1. **Core (Terra, high):** `native/rust/crates/wisper-core/**`. Own the serialized session state machine, validated settings, engine manifest validation, supervised transcription, private workspaces, and unit tests. No macOS UI dependencies.
2. **Platform (Sol, medium):** `native/rust/crates/wisper-platform/**`. Own Rust macOS capture, permissions, global shortcut, focus-safe delivery, clipboard and single-instance adapters. Standalone public API; no dependency on the core crate. Conservative Review/Copy fallback is mandatory whenever target safety cannot be established.
3. **Application (after both APIs exist):** workspace root, `crates/open-wisper/**`, resources, packaging, and native/rust README. Own main-thread AppKit UI and integration; no rewriting the two upstream crates without coordination.

The core/platform crates can be implemented concurrently. The application ticket depends on both. The main agent accepts each boundary, reviews security and cancellation, then performs build/test/package validation.

## Acceptance criteria

- Cargo tests cover stale callbacks, cancellation, exactly-once delivery, settings and manifest rejection, bounded process output and timeout, private cleanup, and audio/delivery policy where feasible.
- Native application compiles independently of Swift; idle launch does not record or open a window.
- Menu, configurable registered toggle shortcut, nonactivating bottom indicator and explicit Pebble Review/Settings provide the dictation workflow.
- Explicit capture produces mono 16 kHz PCM16 WAV, invokes the pinned offline worker, and preserves Review/Copy on unsafe delivery.
- Cancellation/quit invalidate delivery and terminate/reap the owned worker. No shell execution of transcripts, automatic Return, content logs, or persistent transcript history.
- Packaged identity is `dev.akib.openwisper.rust`, with microphone usage description and third-party notices; packaging reuses verified model cache.
- Documentation distinguishes automated validation from unperformed live microphone, permission and editor acceptance checks; no performance or release-conformance claims without evidence.

## Constraints and risks

- No commits, pushes, new branches, signing-account setup, permission changes, or live microphone/editor interaction during implementation.
- Rust tooling is absent on this machine; use a temporary Rust installation in `/tmp/open-wisper-cargo` and `/tmp/open-wisper-rustup` for validation, leaving the user's shell configuration untouched.
- Baseline accounts/MFA: zero. The separate Rust app requires its own macOS microphone grant and Accessibility setup if insertion is enabled; ad-hoc rebuilds can require renewed consent.
- Fail closed for unknown AX ancestry, focus, selection or process identity. Do not claim Command-V/AX success proves insertion. Explicitly document incomplete native conformance gates.


## November 14 continuation — Rust 0.2.0

The user asked to own the full continuation toward the Swift baseline rather than
limit work to the screenshot. The requested Terra High UI/recovery and Luna High
presentation workers failed at the ChatGPT usage limit. Only a policy draft
survived; the main agent reviewed it and completed the bounded tickets inline.
No provider switch or native fork was attempted.

Completed source work:

- Adaptive Pebble Ready/Review/Settings, native fixtures, actionable permission
  recovery, long-text wrapping, selected navigation and coherent action states.
- Guarded one-shot Paste with bounded/lazy/ownership-aware clipboard handling,
  original target revalidation, terminal/secure-input blocking and no ambiguous retry.
- Marked and locked private workspaces with bounded stale recovery after 24 hours;
  legacy/unknown entries retained, no recursive deletion.
- Profile chooser and cancellable verification without recording; UI duration/
  timeout controls; last-worker elapsed time and OS-reported peak RSS.
- Timer-driven exit wakeup; separate named bundle staging; version/changelog and
  verification documentation. Swift and Electron remain unchanged.

Validation and remaining live gates are recorded in `docs/rust-status.md`.
Packaging creates `native/rust/dist/Open Wisper Rust Next.app` without replacing
or launching the existing app. Account login/MFA count remains zero. Use this
single final artifact for live acceptance; ad-hoc identity changes may require
one renewed macOS grant. No current grant was changed in this continuation.
