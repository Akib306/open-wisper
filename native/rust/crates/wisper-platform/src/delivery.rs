use crate::{MainThread, PlatformError};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

pub const MAX_TEXT_BYTES: usize = 1_048_576;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReviewReason {
    Unsupported,
    AccessibilityRequired,
    TargetUnavailable,
    TargetChanged,
    SecurityUnknown,
    SecureField,
    NotEditable,
    WebPasteUnsupported,
    TerminalUnsafe,
    InvalidText,
    Cancelled,
    ReplacementUnavailable,
    AmbiguousNativeResult,
    ClipboardUnavailable,
    ClipboardChanged,
    PasteUnavailable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeliveryOutcome {
    InsertionRequested,
    Review(ReviewReason),
}

/// A Paste request settles through main-thread polling, keeping the event loop
/// responsive to Cancel and allowing lazy clipboard data requests to arrive.
pub enum DeliveryStart {
    Complete(DeliveryOutcome),
    Pending(PendingDelivery),
}

pub struct PendingDelivery {
    #[cfg(target_os = "macos")]
    pub(crate) native: crate::macos::paste::PasteTransaction,
    _main: MainThread,
}

impl PendingDelivery {
    #[cfg(target_os = "macos")]
    pub(crate) fn from_native(
        native: crate::macos::paste::PasteTransaction,
        main: MainThread,
    ) -> Self {
        Self {
            native,
            _main: main,
        }
    }
    pub fn poll(&mut self) -> Option<DeliveryOutcome> {
        #[cfg(target_os = "macos")]
        {
            self.native.poll()
        }
        #[cfg(not(target_os = "macos"))]
        {
            Some(DeliveryOutcome::Review(ReviewReason::Unsupported))
        }
    }
}

#[derive(Clone, Default)]
pub struct DeliveryCancellation(Arc<AtomicBool>);

impl DeliveryCancellation {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

pub struct TargetSnapshot {
    #[cfg(target_os = "macos")]
    pub(crate) native: crate::macos::NativeTarget,
    _main: MainThread,
}

impl TargetSnapshot {
    pub fn at_stop(main: &MainThread) -> Result<Self, ReviewReason> {
        #[cfg(target_os = "macos")]
        {
            Ok(Self {
                native: crate::macos::snapshot()?,
                _main: *main,
            })
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = main;
            Err(ReviewReason::Unsupported)
        }
    }

    pub fn replace_selected_text(
        self,
        text: &str,
        cancellation: &DeliveryCancellation,
    ) -> DeliveryOutcome {
        if cancellation.is_cancelled() {
            return DeliveryOutcome::Review(ReviewReason::Cancelled);
        }
        #[cfg(target_os = "macos")]
        {
            crate::macos::replace_selected(self.native, text, cancellation)
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = text;
            DeliveryOutcome::Review(ReviewReason::Unsupported)
        }
    }

    /// Consumes the snapshot once. An ambiguous native request is never retried
    /// through Paste. A pending transaction restores only its own clipboard data.
    pub fn deliver(self, text: &str, cancellation: &DeliveryCancellation) -> DeliveryStart {
        if cancellation.is_cancelled() {
            return DeliveryStart::Complete(DeliveryOutcome::Review(ReviewReason::Cancelled));
        }
        #[cfg(target_os = "macos")]
        {
            crate::macos::deliver(self.native, text, cancellation, self._main)
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = text;
            DeliveryStart::Complete(DeliveryOutcome::Review(ReviewReason::Unsupported))
        }
    }
}

pub fn prepare_from_user_action(_main: &MainThread) {
    #[cfg(target_os = "macos")]
    crate::macos::prepare_target();
}

/// Tests the native adapter using an isolated named pasteboard. Does not inspect
/// or modify the general clipboard, inspect focus, prompt, or post input.
pub fn check_clipboard_adapter(_main: &MainThread) -> Result<(), &'static str> {
    #[cfg(target_os = "macos")]
    {
        crate::macos::paste::check_adapter()
    }
    #[cfg(not(target_os = "macos"))]
    {
        Err("Native clipboard checking requires macOS.")
    }
}

pub(crate) fn terminal_bundle(bundle: &str) -> bool {
    matches!(
        bundle,
        "com.apple.Terminal"
            | "com.googlecode.iterm2"
            | "dev.warp.Warp"
            | "dev.warp.Warp-Stable"
            | "com.mitchellh.ghostty"
            | "net.kovidgoyal.kitty"
            | "org.alacritty"
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Route {
    Native,
    Paste,
}

pub(crate) fn route(web: bool, selected_text: bool) -> Route {
    if web || !selected_text {
        Route::Paste
    } else {
        Route::Native
    }
}

#[derive(Default)]
pub(crate) struct PasteWait {
    provided_at: Option<std::time::Duration>,
}

impl PasteWait {
    pub(crate) fn finished(
        &mut self,
        elapsed: std::time::Duration,
        provided: bool,
        owns: bool,
        cancelled: bool,
    ) -> bool {
        use std::time::Duration;
        if !owns || cancelled {
            return true;
        }
        if provided && self.provided_at.is_none() {
            self.provided_at = Some(elapsed.min(Duration::from_secs(2)));
        }
        match self.provided_at {
            Some(at) => elapsed >= at + Duration::from_millis(500),
            None => elapsed >= Duration::from_secs(2),
        }
    }
}

pub fn copy_from_user_action(_main: &MainThread, text: &str) -> Result<(), PlatformError> {
    if text.len() > MAX_TEXT_BYTES || text.contains('\0') {
        return Err(PlatformError::ResourceLimit);
    }
    #[cfg(target_os = "macos")]
    {
        crate::macos::copy_text(text)
    }
    #[cfg(not(target_os = "macos"))]
    {
        Err(PlatformError::Unsupported)
    }
}

pub(crate) fn text_policy(text: &str, terminal: bool, web: bool) -> Result<(), ReviewReason> {
    if text.is_empty()
        || text.len() > MAX_TEXT_BYTES
        || text
            .chars()
            .any(|character| character.is_control() && !matches!(character, '\n' | '\r' | '\t'))
    {
        return Err(ReviewReason::InvalidText);
    }
    if web {
        return Err(ReviewReason::WebPasteUnsupported);
    }
    if terminal
        && text
            .chars()
            .any(|character| character.is_control() || matches!(character, '\u{2028}' | '\u{2029}'))
    {
        return Err(ReviewReason::TerminalUnsafe);
    }
    Ok(())
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum AncestryStep {
    Root,
    Continue,
}

pub(crate) fn ancestry_policy(
    role: &str,
    subrole: Option<&str>,
) -> Result<AncestryStep, ReviewReason> {
    if role == "AXSecureTextField" || subrole == Some("AXSecureTextField") {
        return Err(ReviewReason::SecureField);
    }
    if matches!(role, "AXApplication" | "AXWindow") {
        return Ok(AncestryStep::Root);
    }
    if role.is_empty() || subrole.is_none() {
        return Err(ReviewReason::SecurityUnknown);
    }
    Ok(AncestryStep::Continue)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn web_and_unsupported_selection_use_paste_exclusively() {
        assert_eq!(route(true, true), Route::Paste);
        assert_eq!(route(true, false), Route::Paste);
        assert_eq!(route(false, false), Route::Paste);
        assert_eq!(route(false, true), Route::Native);
        for bundle in [
            "com.apple.Terminal",
            "com.googlecode.iterm2",
            "dev.warp.Warp",
            "com.mitchellh.ghostty",
            "net.kovidgoyal.kitty",
            "org.alacritty",
        ] {
            assert!(terminal_bundle(bundle));
        }
        assert!(!terminal_bundle("com.apple.TextEdit"));
        assert!(!terminal_bundle("com.apple.Safari"));
    }

    #[test]
    fn lazy_paste_waits_for_data_and_then_grace_without_unbounded_waiting() {
        let mut wait = PasteWait::default();
        assert!(!wait.finished(Duration::from_millis(1999), false, true, false));
        assert!(wait.finished(Duration::from_secs(2), false, true, false));
        let mut wait = PasteWait::default();
        assert!(!wait.finished(Duration::from_millis(1900), true, true, false));
        assert!(!wait.finished(Duration::from_millis(2399), true, true, false));
        assert!(wait.finished(Duration::from_millis(2400), true, true, false));
        let mut wait = PasteWait::default();
        assert!(!wait.finished(Duration::ZERO, true, true, false));
        assert!(wait.finished(Duration::from_millis(500), true, true, false));
    }

    #[test]
    fn lost_clipboard_ownership_or_cancellation_ends_wait_immediately() {
        assert!(PasteWait::default().finished(Duration::ZERO, false, false, false));
        assert!(PasteWait::default().finished(Duration::ZERO, false, true, true));
        let mut wait = PasteWait::default();
        assert!(!wait.finished(Duration::ZERO, true, true, false));
        assert!(wait.finished(Duration::from_millis(1), true, false, false));
    }
    #[test]
    fn web_never_uses_selected_text_fallback() {
        assert_eq!(
            text_policy("hello", false, true),
            Err(ReviewReason::WebPasteUnsupported)
        );
    }
    #[test]
    fn terminal_blocks_submission_and_controls() {
        for text in [
            "one\ntwo",
            "one\rtwo",
            "one\ttwo",
            "one\u{2028}two",
            "one\u{2029}two",
        ] {
            assert_eq!(
                text_policy(text, true, false),
                Err(ReviewReason::TerminalUnsafe)
            );
        }
        assert!(text_policy("hello", true, false).is_ok());
        assert!(text_policy("hello\0", false, false).is_err());
        assert!(text_policy("hello\u{1b}", false, false).is_err());
        assert!(text_policy("one\ntwo", false, false).is_ok());
    }
    #[test]
    fn cancellation_is_shared_and_sticky() {
        let cancellation = DeliveryCancellation::default();
        let other = cancellation.clone();
        other.cancel();
        assert!(cancellation.is_cancelled());
        assert!(text_policy(&"x".repeat(MAX_TEXT_BYTES + 1), false, false).is_err());
    }

    #[test]
    fn secure_or_missing_ancestor_metadata_fails_closed() {
        assert_eq!(
            ancestry_policy("AXTextField", None),
            Err(ReviewReason::SecurityUnknown)
        );
        assert_eq!(
            ancestry_policy("", Some("AXUnknown")),
            Err(ReviewReason::SecurityUnknown)
        );
        assert_eq!(
            ancestry_policy("AXTextField", Some("AXSecureTextField")),
            Err(ReviewReason::SecureField)
        );
        assert_eq!(
            ancestry_policy("AXSecureTextField", None),
            Err(ReviewReason::SecureField)
        );
        assert_eq!(
            ancestry_policy("AXWindow", Some("AXSecureTextField")),
            Err(ReviewReason::SecureField)
        );
        assert_eq!(ancestry_policy("AXWindow", None), Ok(AncestryStep::Root));
        assert_eq!(
            ancestry_policy("AXTextArea", Some("AXUnknown")),
            Ok(AncestryStep::Continue)
        );
    }
}
