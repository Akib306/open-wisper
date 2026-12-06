# Rust developer preview changes

## 0.2.0 — November 14, 2026

### Added

- One guarded Paste for eligible browser fields and editable fields without native
  selected-text replacement. Clipboard snapshots are bounded and memory-only;
  lazy text delivery waits up to two seconds for a data request and then allows
  500 ms grace. Restoration requires the same change count and ownership marker.
- Safe startup cleanup of marked, unlocked Rust audio sessions older than one
  day. Active, recent, legacy, unrecognized and invalid ownership/file shapes are retained.
- A native profile chooser, verification without recording, recording/worker
  limit controls, and last-completed-worker time and peak resident memory.
- Permission-free native UI fixtures and a separate isolated named-pasteboard
  adapter check. Neither sends input or touches the general clipboard.
- Separate named bundle staging without replacing a running Rust app.

### Fixed

- Unreadable controls caused by dark appearance over a fixed ivory surface.
- Review recovery now explains the reason and offers Accessibility setup directly
  when required, preserving the current words for Copy. Grants affect future
  dictations; the old transcript is never retried automatically.
- Long transcripts wrap and scroll; selected navigation and disabled actions are
  explicit. Permission status refresh preserves unsaved settings.
- Timer-driven app-loop exit now posts a wake event after requesting Stop.
- Known terminals and secure keyboard input block automatic delivery.

This remains a developer preview. Native editor/browser compatibility,
microphone/device behavior, actual permission dialogs, VoiceOver and display/
focus conformance still require the live matrix in `docs/rust-status.md`.
An input request is not verified insertion. This build does not change Swift.
