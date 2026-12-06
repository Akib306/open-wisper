//! Synthetic native views use the same builder as the app, with no app services.
use super::{ui, Delegate, Page};
use objc2::rc::{autoreleasepool, Allocated, Retained};
use objc2::runtime::{AnyObject, Bool};
use objc2::{class, define_class, msg_send, sel, MainThreadOnly};
use objc2_foundation::{MainThreadMarker, NSObject, NSPoint, NSRect, NSSize, NSString};
use std::path::Path;
use wisper_core::{Phase, Settings};
use wisper_platform::delivery::ReviewReason;
use wisper_platform::permissions::MicrophoneStatus;

define_class!(
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    struct PreviewStopper;

    impl PreviewStopper {
        #[unsafe(method(stop:))]
        fn stop(&self, timer: &AnyObject) {
            unsafe {
                let _: () = msg_send![timer, invalidate];
                let app: Retained<AnyObject> = msg_send![class!(NSApplication), sharedApplication];
                super::stop_application(&app);
            }
        }
    }
);

pub(super) fn check(output: Option<&Path>) -> Result<(), String> {
    let marker = MainThreadMarker::new().ok_or("UI checks require the main thread.")?;
    if let Some(directory) = output {
        std::fs::create_dir(directory)
            .map_err(|error| format!("Create a new snapshot directory: {error}"))?;
    }
    autoreleasepool(|_| unsafe {
        let application: Retained<AnyObject> = msg_send![class!(NSApplication), sharedApplication];
        let _: Bool = msg_send![&application, setActivationPolicy: 2isize];
        let delegate: Retained<Delegate> = msg_send![Delegate::alloc(marker), init];
        let settings = Settings::default();
        let shortcuts = ui::shortcut_names(&settings);
        let long = "These are synthetic preview words. A long transcript wraps at the edge of the review area, remains selectable, and scrolls to its final sentence.\n\n".repeat(100);
        let cases = [
            ("ready", Page::Ready, Phase::Idle, "Ready. Local dictation, no account.", "", None),
            ("review", Page::Review, Phase::Ready, "Review these words, then copy them where you need them.", "A little space to speak. Put your words where you are already writing.", None),
            ("accessibility", Page::Review, Phase::Ready, crate::policy::review_presentation(ReviewReason::AccessibilityRequired).message, "These preview words stay available while you enable Accessibility for future dictations.", Some(ReviewReason::AccessibilityRequired)),
            ("long", Page::Review, Phase::Ready, "A long synthetic transcript. Scroll to its final sentence.", long.as_str(), None),
            ("empty", Page::Review, Phase::Idle, "No transcript yet.", "", None),
            ("settings", Page::Settings, Phase::Idle, "Choose your local model, shortcut and insertion behavior.", "", None),
            ("settings-busy", Page::Settings, Phase::Transcribing, "Finish dictation before changing settings.", "", None),
            ("processing", Page::Ready, Phase::Transcribing, "Transcribing locally… You can cancel from the bottom pill.", "", None),
        ];
        let window: Allocated<AnyObject> = msg_send![class!(NSWindow), alloc];
        let window: Retained<AnyObject> = msg_send![window, initWithContentRect: ui::rect(0.0, 0.0, 360.0, 480.0), styleMask: 15usize, backing: 2usize, defer: Bool::NO];
        let _: () = msg_send![&window, setReleasedWhenClosed: Bool::NO];
        let mut checked = 0;
        for (theme, appearance_name) in [
            ("light", "NSAppearanceNameAqua"),
            ("dark", "NSAppearanceNameDarkAqua"),
        ] {
            let appearance: Option<Retained<AnyObject>> = msg_send![class!(NSAppearance), appearanceNamed: &*NSString::from_str(appearance_name)];
            let appearance = appearance.ok_or("The native appearance is unavailable.")?;
            let _: () = msg_send![&window, setAppearance: &*appearance];
            for (size_name, size) in [
                ("default", NSSize::new(360.0, 480.0)),
                ("minimum", NSSize::new(340.0, 420.0)),
                ("wide", NSSize::new(560.0, 680.0)),
            ] {
                let _: () = msg_send![&window, setContentSize: size];
                for (name, page, phase, message, transcript, reason) in cases {
                    let views = ui::build(
                        &delegate,
                        &ui::ViewState {
                            page,
                            phase,
                            busy: phase == Phase::Transcribing,
                            settings_invalid: false,
                            settings: &settings,
                            shortcuts: &shortcuts,
                            message,
                            transcript,
                            review_reason: reason,
                            accessibility: false,
                            microphone: MicrophoneStatus::NotDetermined,
                            size,
                            metrics: None,
                        },
                    );
                    let _: () = msg_send![&window, setContentView: &*views.root];
                    let _: () = msg_send![&views.root, layoutSubtreeIfNeeded];
                    let _: () = msg_send![&views.root, displayIfNeeded];
                    if let Some(copy) = &views.copy {
                        let enabled: Bool = msg_send![copy, isEnabled];
                        if enabled.as_bool() == transcript.is_empty() {
                            return Err(
                                "Copy's enabled state disagrees with the transcript.".into()
                            );
                        }
                    }
                    for button in [&views.verify, &views.choose, &views.save]
                        .into_iter()
                        .flatten()
                    {
                        let enabled: Bool = msg_send![button, isEnabled];
                        if enabled.as_bool() == (phase == Phase::Transcribing) {
                            return Err("Settings actions disagree with the worker state.".into());
                        }
                    }
                    if let Some(record) = &views.record {
                        let enabled: Bool = msg_send![record, isEnabled];
                        if enabled.as_bool() == (phase == Phase::Transcribing) {
                            return Err("Record is enabled while processing.".into());
                        }
                    }
                    if reason.is_some() && views.setup.is_none() {
                        return Err("Accessibility recovery is missing its action.".into());
                    }
                    if name == "long" {
                        let text = views
                            .transcript
                            .as_ref()
                            .ok_or("Missing transcript view.")?;
                        let container: Retained<AnyObject> = msg_send![text, textContainer];
                        let layout: Retained<AnyObject> = msg_send![text, layoutManager];
                        let _: () = msg_send![&layout, ensureLayoutForTextContainer: &*container];
                        let used: NSRect =
                            msg_send![&layout, usedRectForTextContainer: &*container];
                        let frame: NSRect = msg_send![text, frame];
                        if used.size.height < 164.0 || frame.size.height + 1.0 < used.size.height {
                            return Err("The long transcript does not have a complete vertical scroll range.".into());
                        }
                        let width_tracks: Bool = msg_send![&container, widthTracksTextView];
                        if !width_tracks.as_bool() {
                            return Err("The transcript does not wrap with the view width.".into());
                        }
                    }
                    if let Some(directory) = output {
                        snapshot(
                            &views.root,
                            &directory.join(format!("{name}-{theme}-{size_name}.png")),
                        )?;
                        if matches!(name, "settings" | "accessibility" | "long") {
                            let content: Retained<AnyObject> = msg_send![&views.root, documentView];
                            let frame: NSRect = msg_send![&content, frame];
                            let clip: Retained<AnyObject> = msg_send![&views.root, contentView];
                            let _: () = msg_send![&clip, scrollToPoint: NSPoint::new(0.0, (frame.size.height - size.height).max(0.0))];
                            let _: () = msg_send![&views.root, reflectScrolledClipView: &*clip];
                            snapshot(
                                &views.root,
                                &directory.join(format!("{name}-{theme}-{size_name}-bottom.png")),
                            )?;
                        }
                    }
                    checked += 1;
                }
            }
        }
        let _: () = msg_send![&window, close];
        let stopper: Retained<PreviewStopper> = msg_send![PreviewStopper::alloc(marker), init];
        let timer: Retained<AnyObject> = msg_send![class!(NSTimer), scheduledTimerWithTimeInterval: 0.02f64, target: &*stopper, selector: sel!(stop:), userInfo: std::ptr::null::<AnyObject>(), repeats: Bool::NO];
        let start = std::time::Instant::now();
        let _: () = msg_send![&application, run];
        let _: () = msg_send![&timer, invalidate];
        if start.elapsed() > std::time::Duration::from_secs(2) {
            return Err("The timer-driven application-loop exit was delayed.".into());
        }
        println!("Native UI check passed: {checked} synthetic page/appearance/size cases; no app services started.");
        Ok(())
    })
}

unsafe fn snapshot(view: &AnyObject, path: &Path) -> Result<(), String> {
    let bounds: NSRect = msg_send![view, bounds];
    let bitmap: Option<Retained<AnyObject>> =
        msg_send![view, bitmapImageRepForCachingDisplayInRect: bounds];
    let bitmap = bitmap.ok_or("Native bitmap capture is unavailable.")?;
    let _: () = msg_send![view, cacheDisplayInRect: bounds, toBitmapImageRep: &*bitmap];
    let properties: Retained<AnyObject> = msg_send![class!(NSDictionary), dictionary];
    let data: Option<Retained<AnyObject>> =
        msg_send![&bitmap, representationUsingType: 4usize, properties: &*properties];
    let data = data.ok_or("Native PNG encoding failed.")?;
    let written: Bool = msg_send![&data, writeToFile: &*NSString::from_str(path.to_str().ok_or("Invalid snapshot path.")?), atomically: Bool::YES];
    if written.as_bool() {
        Ok(())
    } else {
        Err("Could not write the synthetic snapshot.".into())
    }
}
