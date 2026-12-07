# Approved native UI direction

Accepted November 14, 2026 for native Swift and the independent Rust application. [ADR-0002](docs/decisions/0002-bottom-pill.md) supersedes the shape and placement decision in ADR-0001. Swift and the Rust developer preview implement the bottom pill. See [Swift verification status](docs/swift-status.md) and [Rust verification status](docs/rust-status.md) for evidence and limitations; Rust's native appearance and interaction have not yet been validated live.

## Recording indicator

Both native variants use one solid, nonactivating capsule at the bottom of the display. Swift uses the selected Prism palette, and Rust uses petrol. Center and bound it within the usable work area, with its bottom at `visibleFrame.minY + 28` pt, above the Dock. The indicator renders the coordinator's current state. Stop and Cancel accept the first click without activating the app. Review opens the transcript and setup opens Settings. Success and cancellation receive brief feedback, while fallback review persists until user action. Display placement and focus conformance require native verification.

The status button opens the separate main window, which uses Prism in Swift and Pebble in the Rust design.

## Swift main window

- Follow the [Prism concept](docs/ui-concepts/liquid-glass.html) for Ready, Review, and Settings. The resizable AppKit window starts at 414 × 440 pt with a 340 × 420 pt minimum and native window controls.
- Midnight Blue is the default. Appearance in Settings also offers Smoked Amber, Black Cherry, and Graphite. Each dark palette uses its own tinted light field and accent across the window. The selected tab uses native Liquid Glass on macOS 26 with a styled fallback and respects Reduce Motion and Reduce Transparency.
- Keep the centered recording action, status and shortcut footer, and selectable transcript with pinned Clear and Copy controls. Settings and long transcripts scroll. Existing setup, permission recovery, and transcription peak details are available in the native window.

## Pebble main window reference for Rust

- Use Pebble's compact centered layout and circular primary action in a normal app window with a title bar and native close/minimize behavior. It is not a modal, an attached popover, or an expanded indicator.
- Follow the reference's single-line microphone/wordmark, text-only segmented navigation, two-line Ready heading, and action label inside the circular button. Review is its own surface, not a transcript appended below Ready. Settings uses unboxed, separated groups with advanced engine details disclosed on demand.
- Clicking the recording indicator explicitly opens/focuses this window; the recording indicator remains compact. A menu-bar action can also open it.
- Closing or minimizing the window does not stop recording. Activation and successful completion never open it automatically.
- The mockup's 296 px window width is a starting proportion. Native sizing must accommodate real model selection, engine controls/status, readable transcript text, localization, and scrollable settings; do not remove capabilities to fit the sketch.
- Keep Ready, current-session Review, and Settings readily accessible. Use system typography, SF Symbols or equivalent consistent native icons, semantic control states, selectable text, and native keyboard behavior. No saved transcript history by default.

## Pebble palette and typography

| Role | Reference color |
| --- | --- |
| Warm ivory window surface | `#fff8ee` |
| Petrol ink / indicator | `#213f40` |
| Teal primary action | `#285b59` |
| Sea-glass secondary surface | `#d9e8df` |
| Supporting text on ivory | `#596b65` |
| Copper Stop/recovery accent | `#9b4a30` on `#f6e3d3` |

Color never carries state alone: pair it with phase text, recognizable controls, and accessible names. Use system fonts with a clear hierarchy, comfortable text spacing, and tabular timer digits. Preserve macOS appearance support and verify contrast in both appearances; the HTML palette is a reference, not a claim that native dark-mode tokens have been finished. Respect Reduce Motion; reveal the indicator and the separate window independently, without a shared expansion or decorative audio simulation.

## Interaction and safety

1. Idle: neither recording indicator nor main window opens automatically; the menu-bar app stays available.
2. Intentional activation (`Command+Shift+Space` by default): start recording and show only the nonactivating pill. Keep the editor focused.
3. Explicit indicator click opens or focuses the separate window and recording continues. This user action may activate the app.
4. Stop: process and attempt cursor insertion only within the existing [native behavior contract](docs/native-contract.md). If stopping with Wisper focused, or if the target cannot be established/revalidated, offer Review/Copy rather than guessing a previous app or moving focus for delivery.
5. Completion briefly confirms success or cancellation and dismisses the indicator. Recovery opens the main window after an explicit action.

Retain feature-scoped microphone and Accessibility setup, clear insertion-permission recovery, disclosure of temporary clipboard use, the real Edit menu, and accessible labels on icon-only controls. Empty, recording, processing, cancelled, error/recovery, and completed states must remain explicit. Use system typography and actual session data. Preserve local model provisioning and selection.

HTML studies establish visual intent only. Real focus behavior, permission flows, supported safe areas, appearance variants, and native delivery require the implementation and manual checks tracked in [Swift verification status](docs/swift-status.md) and the native behavior contract.
