use std::path::{Path, PathBuf};
use wisper_core::{Model, Settings, Shortcut};

pub struct ReviewPresentation {
    pub message: &'static str,
    pub offers_accessibility_setup: bool,
}

pub fn review_presentation(reason: wisper_platform::delivery::ReviewReason) -> ReviewPresentation {
    use wisper_platform::delivery::ReviewReason;

    let (message, offers_accessibility_setup) = match reason {
        ReviewReason::Unsupported | ReviewReason::ReplacementUnavailable => (
            "This insertion method is not supported here. Review these words, then copy them into the intended field.",
            false,
        ),
        ReviewReason::AccessibilityRequired => (
            "Accessibility access is off for Open Wisper Rust. Enable it in System Settings > Privacy & Security > Accessibility for future dictations; copy these words now.",
            true,
        ),
        ReviewReason::TargetUnavailable => (
            "The original destination could not be confirmed. Copy these words. Next time, keep your editor focused and stop with the shortcut or bottom pill.",
            false,
        ),
        ReviewReason::TargetChanged => (
            "The destination changed before insertion. These words were not sent to the new field. Review and copy these words into the intended editor.",
            false,
        ),
        ReviewReason::SecurityUnknown => (
            "Open Wisper could not verify that this field is safe to edit. Review these words and copy them only to the intended destination.",
            false,
        ),
        ReviewReason::SecureField => (
            "This appears to be a secure field, so automatic insertion was stopped. Review these words and copy them only if appropriate.",
            false,
        ),
        ReviewReason::NotEditable => (
            "The focused item is not editable, so these words were not inserted. Focus an editable field for a new dictation, or copy these words.",
            false,
        ),
        ReviewReason::WebPasteUnsupported => (
            "This browser field needs Paste rather than direct text replacement. Review and copy these words if Paste is unavailable.",
            false,
        ),
        ReviewReason::TerminalUnsafe => (
            "Automatic insertion is disabled in terminals and for multiline text in unvalidated fields. Review these words and copy them only where intended.",
            false,
        ),
        ReviewReason::InvalidText => (
            "This text cannot be safely inserted as written. Review it and copy only the words you intend to use.",
            false,
        ),
        ReviewReason::Cancelled => (
            "Insertion was cancelled. Review these words and copy them if you still need them.",
            false,
        ),
        ReviewReason::AmbiguousNativeResult => (
            "Insertion may have happened. Check the destination before copying; copying now could duplicate these words.",
            false,
        ),
        ReviewReason::ClipboardUnavailable => (
            "The clipboard could not be preserved safely. Review and copy these words when you are ready.",
            false,
        ),
        ReviewReason::ClipboardChanged => (
            "The clipboard changed before Paste, so insertion stopped. Your newer clipboard was kept. Review and copy these words when ready.",
            false,
        ),
        ReviewReason::PasteUnavailable => (
            "macOS could not prepare Paste. Check Accessibility access for Open Wisper Rust, or copy these words.",
            false,
        ),
    };

    ReviewPresentation {
        message,
        offers_accessibility_setup,
    }
}

pub const SHORTCUTS: &[(&str, u32, u32)] = &[
    ("Command+Shift+Space", 49, 3),
    ("Option+Control+Space", 49, 12),
    ("Command+Shift+D", 2, 3),
    ("Command+Shift+V", 9, 3),
    ("Command+Shift+T", 17, 3),
    ("Command+Shift+S", 1, 3),
    ("Command+Shift+K", 40, 3),
    ("Command+Shift+L", 37, 3),
];

pub fn shortcut_name(shortcut: &Shortcut) -> Result<String, String> {
    let key = match shortcut.key_code {
        49 => "Space",
        2 => "D",
        9 => "V",
        17 => "T",
        1 => "S",
        40 => "K",
        37 => "L",
        _ => return Err("Unsupported shortcut key.".into()),
    };
    if shortcut.modifiers & !15 != 0 || shortcut.modifiers & 13 == 0 {
        return Err("Unsupported shortcut modifiers.".into());
    }
    let mut parts = Vec::new();
    for (bit, name) in [(1, "Command"), (2, "Shift"), (4, "Option"), (8, "Control")] {
        if shortcut.modifiers & bit != 0 {
            parts.push(name);
        }
    }
    parts.push(key);
    Ok(parts.join("+"))
}

pub fn profile_path(settings: &Settings, resources: &Path) -> Result<PathBuf, String> {
    settings.validate().map_err(|_| "Invalid settings.")?;
    let name = match settings.model {
        Model::Tiny => "tiny.en-q5_1",
        Model::Base => "base.en",
        Model::Small => "small.en",
        Model::Custom => return Ok(PathBuf::from(&settings.engine_profile_path)),
    };
    Ok(resources.join(format!("engine-profile-{name}.json")))
}

pub fn self_check() -> Result<(), String> {
    for (name, key_code, modifiers) in SHORTCUTS {
        let actual = shortcut_name(&Shortcut {
            key_code: *key_code,
            modifiers: *modifiers,
        })?;
        if actual != *name || actual.parse::<wisper_platform::hotkey::Shortcut>().is_err() {
            return Err("Shortcut mapping check failed.".into());
        }
    }
    let mut coordinator = wisper_core::SessionCoordinator::new();
    let stale = coordinator.start();
    coordinator.cancel();
    let current = coordinator.start();
    if coordinator.recording_started(stale) || !coordinator.recording_started(current) {
        return Err("Generation check failed.".into());
    }
    coordinator.stop();
    if !coordinator.audio_ready(current)
        || !coordinator.transcription_ready(current)
        || !coordinator.authorize_delivery(current)
        || coordinator.authorize_delivery(current)
    {
        return Err("Exactly-once delivery check failed.".into());
    }
    coordinator.cancel();
    if coordinator.authorize_delivery(current) {
        return Err("Cancellation check failed.".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use wisper_platform::delivery::ReviewReason;

    #[test]
    fn shortcut_mapping_and_lifecycle() {
        self_check().unwrap();
        assert!(shortcut_name(&Shortcut {
            key_code: 0,
            modifiers: 3
        })
        .is_err());
        assert!(shortcut_name(&Shortcut {
            key_code: 49,
            modifiers: 2
        })
        .is_err());
    }

    #[test]
    fn models_resolve_without_fallback() {
        let root = Path::new("/fixture/Resources");
        let mut settings = Settings::default();
        assert_eq!(
            profile_path(&settings, root).unwrap(),
            root.join("engine-profile-base.en.json")
        );
        settings.model = Model::Tiny;
        assert_eq!(
            profile_path(&settings, root).unwrap(),
            root.join("engine-profile-tiny.en-q5_1.json")
        );
        settings.model = Model::Custom;
        assert!(profile_path(&settings, root).is_err());
        settings.engine_profile_path = "/custom/profile.json".into();
        assert_eq!(
            profile_path(&settings, root).unwrap(),
            Path::new("/custom/profile.json")
        );
    }

    #[test]
    fn accessibility_review_offers_setup_and_copy_for_future_dictations() {
        let presentation = review_presentation(ReviewReason::AccessibilityRequired);
        assert!(presentation.offers_accessibility_setup);
        assert!(presentation.message.contains("Accessibility access is off"));
        assert!(presentation.message.contains("future dictations"));
        assert!(presentation.message.contains("copy these words now"));
    }

    #[test]
    fn changed_secure_web_and_terminal_reviews_give_specific_recovery() {
        let changed = review_presentation(ReviewReason::TargetChanged);
        assert!(changed.message.contains("destination changed"));
        assert!(changed.message.contains("copy these words"));

        let secure = review_presentation(ReviewReason::SecureField);
        assert!(secure.message.contains("secure field"));
        assert!(secure.message.contains("copy"));

        let web = review_presentation(ReviewReason::WebPasteUnsupported);
        assert!(web.message.contains("browser field needs Paste"));
        assert!(web.message.contains("copy"));

        let terminal = review_presentation(ReviewReason::TerminalUnsafe);
        assert!(terminal.message.contains("disabled in terminals"));
        assert!(terminal.message.contains("Review"));
        assert!(terminal.message.contains("copy"));
    }

    #[test]
    fn ambiguous_result_warns_to_check_before_copying() {
        let presentation = review_presentation(ReviewReason::AmbiguousNativeResult);
        assert!(presentation.message.contains("may have happened"));
        assert!(presentation
            .message
            .contains("Check the destination before copying"));
        assert!(presentation.message.contains("duplicate"));
        assert!(!presentation.offers_accessibility_setup);
    }

    #[test]
    fn only_accessibility_review_offers_setup() {
        let reasons = [
            ReviewReason::Unsupported,
            ReviewReason::TargetUnavailable,
            ReviewReason::TargetChanged,
            ReviewReason::SecurityUnknown,
            ReviewReason::SecureField,
            ReviewReason::NotEditable,
            ReviewReason::WebPasteUnsupported,
            ReviewReason::TerminalUnsafe,
            ReviewReason::InvalidText,
            ReviewReason::Cancelled,
            ReviewReason::ReplacementUnavailable,
            ReviewReason::AmbiguousNativeResult,
            ReviewReason::ClipboardUnavailable,
            ReviewReason::ClipboardChanged,
            ReviewReason::PasteUnavailable,
        ];

        for reason in reasons {
            assert!(
                !review_presentation(reason).offers_accessibility_setup,
                "unexpected setup affordance for {reason:?}"
            );
        }
    }
}
