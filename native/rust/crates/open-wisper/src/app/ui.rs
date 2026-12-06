use super::{policy, Delegate, Page};
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyObject, Bool};
use objc2::{class, define_class, msg_send, sel, DefinedClass, MainThreadOnly};
use objc2_app_kit::{NSButton, NSView};
use objc2_foundation::{MainThreadMarker, NSPoint, NSRect, NSSize, NSString};
use wisper_core::{Model, Phase, Settings};
use wisper_platform::delivery::ReviewReason;
use wisper_platform::permissions::MicrophoneStatus;

#[derive(Clone, Copy)]
pub(super) enum Role {
    Surface,
    Ink,
    Secondary,
    SeaGlass,
    Teal,
    PrimaryInk,
}

fn components(role: Role, dark: bool) -> (f64, f64, f64) {
    match (role, dark) {
        (Role::Surface, false) | (Role::PrimaryInk, false) => (1.0, 0.973, 0.933),
        (Role::Surface, true) | (Role::PrimaryInk, true) => (0.08, 0.15, 0.15),
        (Role::Ink, false) => (0.129, 0.247, 0.251),
        (Role::Ink, true) => (0.91, 0.95, 0.91),
        (Role::Secondary, false) => (0.349, 0.420, 0.396),
        (Role::Secondary, true) => (0.69, 0.79, 0.74),
        (Role::SeaGlass, false) => (0.851, 0.910, 0.875),
        (Role::SeaGlass, true) => (0.15, 0.27, 0.25),
        (Role::Teal, false) => (0.157, 0.357, 0.349),
        (Role::Teal, true) => (0.43, 0.76, 0.69),
    }
}

pub(super) fn rect(x: f64, y: f64, width: f64, height: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(width, height))
}

pub(super) unsafe fn color(r: f64, g: f64, b: f64) -> Retained<AnyObject> {
    msg_send![class!(NSColor), colorWithSRGBRed: r, green: g, blue: b, alpha: 1.0f64]
}

unsafe fn dark(appearance: &AnyObject) -> bool {
    let names = array(&[
        NSString::from_str("NSAppearanceNameAqua").as_ref(),
        NSString::from_str("NSAppearanceNameDarkAqua").as_ref(),
    ]);
    let matched: Option<Retained<NSString>> =
        msg_send![appearance, bestMatchFromAppearancesWithNames: &*names];
    matched.is_some_and(|name| name.to_string().contains("Dark"))
}

// NSColor resolves both text and backgrounds in the view's effective appearance.
// Never combine a fixed ivory surface with inherited dark control text.
pub(super) unsafe fn palette(role: Role) -> Retained<AnyObject> {
    let provider = block2::RcBlock::new(move |appearance: &AnyObject| -> *mut AnyObject {
        let (r, g, b) = unsafe { components(role, dark(appearance)) };
        Retained::autorelease_ptr(unsafe { color(r, g, b) })
    });
    msg_send![class!(NSColor), colorWithName: std::ptr::null::<AnyObject>(), dynamicProvider: &*provider]
}

pub(super) unsafe fn array(objects: &[&AnyObject]) -> Retained<AnyObject> {
    let pointers: Vec<*const AnyObject> =
        objects.iter().map(|object| *object as *const _).collect();
    msg_send![class!(NSArray), arrayWithObjects: pointers.as_ptr(), count: pointers.len()]
}

pub(super) unsafe fn font(size: f64) -> Retained<AnyObject> {
    msg_send![class!(NSFont), systemFontOfSize: size]
}

pub(super) unsafe fn rounded(view: &AnyObject, radius: f64, color: &AnyObject) {
    let _: () = msg_send![view, setWantsLayer: Bool::YES];
    let layer: Retained<AnyObject> = msg_send![view, layer];
    let _: () = msg_send![&layer, setCornerRadius: radius];
    let _: () = msg_send![&layer, setMasksToBounds: Bool::YES];
    let cg_color: *const std::ffi::c_void = msg_send![color, CGColor];
    let _: () = msg_send![&layer, setBackgroundColor: cg_color];
}

define_class!(
    #[unsafe(super = NSView)]
    #[thread_kind = MainThreadOnly]
    struct PebbleDocument;

    impl PebbleDocument {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> Bool { Bool::YES }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, bounds: NSRect) {
            unsafe {
                let _: () = msg_send![&*palette(Role::Surface), setFill];
                let path: Retained<AnyObject> = msg_send![class!(NSBezierPath), bezierPathWithRect: bounds];
                let _: () = msg_send![&path, fill];
            }
        }

        #[unsafe(method(viewDidChangeEffectiveAppearance))]
        fn appearance_changed(&self) {
            unsafe {
                let _: () = msg_send![super(self), viewDidChangeEffectiveAppearance];
                let _: () = msg_send![self, setNeedsDisplay: Bool::YES];
            }
        }
    }
);

#[derive(Clone, Copy)]
pub(super) enum ButtonStyle {
    Primary,
    Secondary,
    Navigation(bool),
    Pill,
    Checkbox,
}

struct ButtonIvars {
    style: ButtonStyle,
}

define_class!(
    #[unsafe(super = NSButton)]
    #[thread_kind = MainThreadOnly]
    #[ivars = ButtonIvars]
    struct PebbleButton;

    impl PebbleButton {
        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _event: Option<&AnyObject>) -> Bool { Bool::YES }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, dirty: NSRect) {
            unsafe {
                let background = match self.ivars().style {
                    ButtonStyle::Primary => Some(Role::Teal),
                    ButtonStyle::Secondary | ButtonStyle::Navigation(true) => Some(Role::SeaGlass),
                    _ => None,
                };
                if let Some(role) = background {
                    let bounds: NSRect = msg_send![self, bounds];
                    let radius = if matches!(self.ivars().style, ButtonStyle::Primary) {
                        bounds.size.height / 2.0
                    } else { 9.0 };
                    let _: () = msg_send![&*palette(role), setFill];
                    let path: Retained<AnyObject> = msg_send![class!(NSBezierPath), bezierPathWithRoundedRect: bounds, xRadius: radius, yRadius: radius];
                    let _: () = msg_send![&path, fill];
                }
                let _: () = msg_send![super(self), drawRect: dirty];
            }
        }

        #[unsafe(method(viewDidChangeEffectiveAppearance))]
        fn appearance_changed(&self) {
            unsafe {
                let _: () = msg_send![super(self), viewDidChangeEffectiveAppearance];
                let _: () = msg_send![self, setNeedsDisplay: Bool::YES];
            }
        }
    }
);

pub(super) unsafe fn enabled(button: &AnyObject, enabled: bool) {
    let _: () = msg_send![button, setEnabled: Bool::new(enabled)];
    let _: () = msg_send![button, setAlphaValue: if enabled { 1.0f64 } else { 0.42f64 }];
}

pub(super) unsafe fn set_title(button: &AnyObject, title: &str, style: ButtonStyle) {
    let ink = match style {
        ButtonStyle::Primary => palette(Role::PrimaryInk),
        ButtonStyle::Pill => color(1.0, 0.973, 0.933),
        _ => palette(Role::Ink),
    };
    let face = font(if matches!(style, ButtonStyle::Primary) {
        17.0
    } else {
        13.0
    });
    let keys = [NSString::from_str("NSColor"), NSString::from_str("NSFont")];
    let keys: Vec<*const AnyObject> = keys
        .iter()
        .map(|key| Retained::as_ptr(key).cast())
        .collect();
    let values = [Retained::as_ptr(&ink), Retained::as_ptr(&face)];
    let attributes: Retained<AnyObject> = msg_send![class!(NSDictionary), dictionaryWithObjects: values.as_ptr(), forKeys: keys.as_ptr(), count: 2usize];
    let string: Allocated<AnyObject> = msg_send![class!(NSAttributedString), alloc];
    let string: Retained<AnyObject> =
        msg_send![string, initWithString: &*NSString::from_str(title), attributes: &*attributes];
    let _: () = msg_send![button, setAttributedTitle: &*string];
    let _: () = msg_send![button, setAccessibilityLabel: &*NSString::from_str(title)];
}

unsafe fn styled_button(
    parent: &AnyObject,
    delegate: &Delegate,
    title: &str,
    tag: isize,
    frame: NSRect,
    style: ButtonStyle,
) -> Retained<AnyObject> {
    let allocated = PebbleButton::alloc(MainThreadMarker::new().expect("main thread"))
        .set_ivars(ButtonIvars { style });
    let button: Retained<PebbleButton> = msg_send![super(allocated), initWithFrame: frame];
    let _: () = msg_send![&button, setBordered: Bool::NO];
    let _: () = msg_send![&button, setTarget: delegate];
    let _: () = msg_send![&button, setAction: sel!(action:)];
    let _: () = msg_send![&button, setTag: tag];
    let _: () = msg_send![&button, setFocusRingType: 0usize];
    set_title(&button, title, style);
    let _: () = msg_send![parent, addSubview: &*button];
    Retained::cast_unchecked(button)
}

pub(super) unsafe fn button(
    parent: &AnyObject,
    delegate: &Delegate,
    title: &str,
    tag: isize,
    frame: NSRect,
    pill: bool,
) -> Retained<AnyObject> {
    styled_button(
        parent,
        delegate,
        title,
        tag,
        frame,
        if pill {
            ButtonStyle::Pill
        } else {
            ButtonStyle::Secondary
        },
    )
}

unsafe fn stretch(view: &AnyObject) {
    let _: () = msg_send![view, setAutoresizingMask: 2usize];
}

unsafe fn label(
    parent: &AnyObject,
    title: &str,
    frame: NSRect,
    size: f64,
    role: Role,
) -> Retained<AnyObject> {
    let view: Retained<AnyObject> =
        msg_send![class!(NSTextField), wrappingLabelWithString: &*NSString::from_str(title)];
    let _: () = msg_send![&view, setFrame: frame];
    let _: () = msg_send![&view, setFont: &*font(size)];
    let _: () = msg_send![&view, setTextColor: &*palette(role)];
    let _: () = msg_send![&view, setSelectable: Bool::YES];
    let _: () = msg_send![&view, setMaximumNumberOfLines: 0isize];
    stretch(&view);
    let _: () = msg_send![parent, addSubview: &*view];
    view
}

unsafe fn popup(
    parent: &AnyObject,
    names: &[String],
    frame: NSRect,
    name: &str,
) -> Retained<AnyObject> {
    let view: Allocated<AnyObject> = msg_send![class!(NSPopUpButton), alloc];
    let view: Retained<AnyObject> = msg_send![view, initWithFrame: frame, pullsDown: Bool::NO];
    for title in names {
        let _: () = msg_send![&view, addItemWithTitle: &*NSString::from_str(title)];
    }
    let _: () = msg_send![&view, setAccessibilityLabel: &*NSString::from_str(name)];
    stretch(&view);
    let _: () = msg_send![parent, addSubview: &*view];
    view
}

unsafe fn seconds_picker(
    parent: &AnyObject,
    current: u32,
    defaults: &[u32],
    frame: NSRect,
    name: &str,
) -> Retained<AnyObject> {
    let mut values = defaults.to_vec();
    if !values.contains(&current) {
        values.push(current);
    }
    let names: Vec<_> = values
        .iter()
        .map(|seconds| {
            if seconds % 60 == 0 {
                format!(
                    "{} minute{}",
                    seconds / 60,
                    if *seconds == 60 { "" } else { "s" }
                )
            } else {
                format!("{seconds} seconds (saved)")
            }
        })
        .collect();
    let picker = popup(parent, &names, frame, name);
    for (index, seconds) in values.iter().enumerate() {
        let item: Retained<AnyObject> = msg_send![&picker, itemAtIndex: index as isize];
        let _: () = msg_send![&item, setTag: *seconds as isize];
        if *seconds == current {
            let _: () = msg_send![&picker, selectItemAtIndex: index as isize];
        }
    }
    picker
}

pub(super) fn shortcut_names(settings: &Settings) -> Vec<String> {
    let mut names: Vec<_> = policy::SHORTCUTS
        .iter()
        .map(|(name, _, _)| (*name).to_owned())
        .collect();
    if let Ok(current) = policy::shortcut_name(&settings.shortcut) {
        if !names.contains(&current) {
            names.push(current);
        }
    }
    names
}

pub(super) fn permission_text(accessibility: bool, microphone: MicrophoneStatus) -> String {
    let insertion = if accessibility {
        "Accessibility ready"
    } else {
        "Accessibility needed for insertion"
    };
    let microphone = match microphone {
        MicrophoneStatus::Authorized => "Microphone ready",
        MicrophoneStatus::NotDetermined => "Microphone asks on Record",
        MicrophoneStatus::Denied => "Microphone denied — enable in System Settings",
        MicrophoneStatus::Restricted => "Microphone restricted by macOS",
        MicrophoneStatus::Unsupported => "Microphone unavailable",
    };
    format!("{insertion}. {microphone}.")
}

pub(super) struct ViewState<'a> {
    pub page: Page,
    pub phase: Phase,
    pub busy: bool,
    pub settings_invalid: bool,
    pub settings: &'a Settings,
    pub shortcuts: &'a [String],
    pub message: &'a str,
    pub transcript: &'a str,
    pub review_reason: Option<ReviewReason>,
    pub accessibility: bool,
    pub microphone: MicrophoneStatus,
    pub size: NSSize,
    pub metrics: Option<(std::time::Duration, Option<u64>)>,
}

pub(super) struct Views {
    pub root: Retained<AnyObject>,
    pub message: Retained<AnyObject>,
    pub model: Option<Retained<AnyObject>>,
    pub shortcut: Option<Retained<AnyObject>>,
    pub profile: Option<Retained<AnyObject>>,
    pub duration: Option<Retained<AnyObject>>,
    pub timeout: Option<Retained<AnyObject>>,
    pub verify: Option<Retained<AnyObject>>,
    pub choose: Option<Retained<AnyObject>>,
    pub save: Option<Retained<AnyObject>>,
    pub insertion: Option<Retained<AnyObject>>,
    pub record: Option<Retained<AnyObject>>,
    pub permission: Option<Retained<AnyObject>>,
    pub setup: Option<Retained<AnyObject>>,
    pub transcript: Option<Retained<AnyObject>>,
    pub copy: Option<Retained<AnyObject>>,
    pub dismiss: Option<Retained<AnyObject>>,
}

pub(super) unsafe fn build(delegate: &Delegate, state: &ViewState<'_>) -> Views {
    let width = state.size.width.max(340.0);
    let body_width = width - 40.0;
    let recovery = state.page == Page::Review
        && state
            .review_reason
            .is_some_and(|reason| policy::review_presentation(reason).offers_accessibility_setup);
    let mut height: f64 = match state.page {
        Page::Ready => 480.0,
        Page::Review if recovery => 484.0,
        Page::Review => 474.0,
        Page::Settings => 1044.0,
    };
    if state.metrics.is_some() && state.page != Page::Settings {
        height += 96.0;
    }
    let root: Allocated<AnyObject> = msg_send![class!(NSScrollView), alloc];
    let root: Retained<AnyObject> =
        msg_send![root, initWithFrame: rect(0.0, 0.0, width, state.size.height)];
    let _: () = msg_send![&root, setHasVerticalScroller: Bool::YES];
    let _: () = msg_send![&root, setDrawsBackground: Bool::YES];
    let _: () = msg_send![&root, setBackgroundColor: &*palette(Role::Surface)];
    let _: () = msg_send![&root, setAutoresizingMask: 18usize];
    let content: Retained<PebbleDocument> = msg_send![PebbleDocument::alloc(MainThreadMarker::new().expect("main thread")), initWithFrame: rect(0.0, 0.0, width, height.max(state.size.height))];
    stretch(&content);
    let _: () = msg_send![&root, setDocumentView: &*content];
    let wordmark = label(
        &content,
        "Open Wisper",
        rect(20.0, 16.0, body_width, 24.0),
        17.0,
        Role::Ink,
    );
    let _: () = msg_send![&wordmark, setAlignment: 1isize];
    let face: Retained<AnyObject> =
        msg_send![class!(NSFont), systemFontOfSize: 17.0f64, weight: 0.6f64];
    let _: () = msg_send![&wordmark, setFont: &*face];
    let nav: Allocated<AnyObject> = msg_send![class!(NSView), alloc];
    let nav: Retained<AnyObject> =
        msg_send![nav, initWithFrame: rect((width - 300.0) / 2.0, 54.0, 300.0, 32.0)];
    let _: () = msg_send![&nav, setAutoresizingMask: 5usize];
    let _: () = msg_send![&content, addSubview: &*nav];
    for (index, (title, page)) in [
        ("Ready", Page::Ready),
        ("Review", Page::Review),
        ("Settings", Page::Settings),
    ]
    .iter()
    .enumerate()
    {
        let button = styled_button(
            &nav,
            delegate,
            title,
            index as isize + 1,
            rect(index as f64 * 100.0, 0.0, 96.0, 32.0),
            ButtonStyle::Navigation(state.page == *page),
        );
        let _: () = msg_send![&button, setAccessibilityValue: &*NSString::from_str(if state.page == *page { "Selected" } else { "" })];
    }
    let heading = match state.page {
        Page::Ready => "A little space\nto speak.",
        Page::Review => "Review your words",
        Page::Settings => "Make it yours",
    };
    label(
        &content,
        heading,
        rect(
            22.0,
            108.0,
            body_width,
            if state.page == Page::Ready {
                68.0
            } else {
                34.0
            },
        ),
        25.0,
        Role::Ink,
    );
    let message_y = if state.page == Page::Ready {
        188.0
    } else {
        154.0
    };
    let message = label(
        &content,
        state.message,
        rect(
            22.0,
            message_y,
            body_width - 4.0,
            if state.page == Page::Review {
                72.0
            } else {
                106.0
            },
        ),
        13.0,
        Role::Secondary,
    );
    let mut views = Views {
        root,
        message,
        model: None,
        shortcut: None,
        profile: None,
        duration: None,
        timeout: None,
        verify: None,
        choose: None,
        save: None,
        insertion: None,
        record: None,
        permission: None,
        setup: None,
        transcript: None,
        copy: None,
        dismiss: None,
    };
    match state.page {
        Page::Ready => {
            let recording = state.phase == Phase::Recording;
            let primary = styled_button(
                &content,
                delegate,
                if recording { "Stop" } else { "Record" },
                4,
                rect((width - 104.0) / 2.0, 290.0, 104.0, 104.0),
                ButtonStyle::Primary,
            );
            let _: () = msg_send![&primary, setAutoresizingMask: 5usize];
            enabled(
                &primary,
                !state.settings_invalid
                    && (recording
                        || (!state.busy && matches!(state.phase, Phase::Idle | Phase::Ready))),
            );
            views.record = Some(primary);
            let shortcut = policy::shortcut_name(&state.settings.shortcut)
                .unwrap_or_else(|_| "Choose a shortcut in Settings".into());
            label(&content, &format!("{shortcut}\nKeep your editor focused. Use the shortcut or bottom pill to stop and insert; stopping here opens Review / Copy."), rect(22.0, 414.0, body_width - 4.0, 65.0), 12.0, Role::Secondary);
        }
        Page::Review => {
            let mut y = 238.0;
            if recovery {
                let setup = button(
                    &content,
                    delegate,
                    if state.accessibility {
                        "Accessibility enabled"
                    } else {
                        "Enable Accessibility…"
                    },
                    11,
                    rect(22.0, y, body_width - 4.0, 34.0),
                    false,
                );
                stretch(&setup);
                enabled(&setup, !state.accessibility);
                views.setup = Some(setup);
                y += 46.0;
            }
            if state.transcript.is_empty() {
                label(&content, "Your next transcript will appear here.\nStart a recording from Ready or your shortcut.", rect(22.0, y + 20.0, body_width - 4.0, 66.0), 14.0, Role::Secondary);
            }
            let scroll: Allocated<AnyObject> = msg_send![class!(NSScrollView), alloc];
            let scroll: Retained<AnyObject> = msg_send![scroll, initWithFrame: rect(20.0, y, body_width, if recovery { 128.0 } else { 164.0 })];
            stretch(&scroll);
            let _: () = msg_send![&scroll, setHasVerticalScroller: Bool::YES];
            let _: () = msg_send![&scroll, setDrawsBackground: Bool::YES];
            let _: () = msg_send![&scroll, setBackgroundColor: &*palette(Role::SeaGlass)];
            let text: Allocated<AnyObject> = msg_send![class!(NSTextView), alloc];
            let text: Retained<AnyObject> =
                msg_send![text, initWithFrame: rect(0.0, 0.0, body_width, 164.0)];
            let _: () = msg_send![&text, setString: &*NSString::from_str(state.transcript)];
            let _: () = msg_send![&text, setEditable: Bool::NO];
            let _: () = msg_send![&text, setSelectable: Bool::YES];
            let _: () = msg_send![&text, setRichText: Bool::NO];
            let _: () = msg_send![&text, setHorizontallyResizable: Bool::NO];
            let _: () = msg_send![&text, setVerticallyResizable: Bool::YES];
            let _: () = msg_send![&text, setMinSize: NSSize::new(0.0, 164.0)];
            let _: () = msg_send![&text, setMaxSize: NSSize::new(f64::MAX, f64::MAX)];
            let _: () = msg_send![&text, setTextContainerInset: NSSize::new(10.0, 10.0)];
            let _: () = msg_send![&text, setFont: &*font(15.0)];
            let _: () = msg_send![&text, setTextColor: &*palette(Role::Ink)];
            let _: () = msg_send![&text, setBackgroundColor: &*palette(Role::SeaGlass)];
            let _: () =
                msg_send![&text, setAccessibilityLabel: &*NSString::from_str("Current transcript")];
            stretch(&text);
            let container: Retained<AnyObject> = msg_send![&text, textContainer];
            let _: () =
                msg_send![&container, setContainerSize: NSSize::new(body_width - 20.0, f64::MAX)];
            let _: () = msg_send![&container, setWidthTracksTextView: Bool::YES];
            let _: () = msg_send![&scroll, setDocumentView: &*text];
            let _: () = msg_send![&scroll, setHidden: Bool::new(state.transcript.is_empty())];
            let _: () = msg_send![&content, addSubview: &*scroll];
            views.transcript = Some(text);
            let actions: Allocated<AnyObject> = msg_send![class!(NSView), alloc];
            let actions: Retained<AnyObject> = msg_send![actions, initWithFrame: rect((width - 300.0) / 2.0, y + if recovery { 144.0 } else { 180.0 }, 300.0, 36.0)];
            let _: () = msg_send![&actions, setAutoresizingMask: 5usize];
            let _: () = msg_send![&content, addSubview: &*actions];
            let copy = button(
                &actions,
                delegate,
                "Copy words",
                6,
                rect(0.0, 0.0, 144.0, 36.0),
                false,
            );
            enabled(&copy, !state.transcript.is_empty() && !state.busy);
            let dismiss = button(
                &actions,
                delegate,
                "Dismiss",
                7,
                rect(156.0, 0.0, 144.0, 36.0),
                false,
            );
            enabled(
                &dismiss,
                !state.transcript.is_empty()
                    && !state.busy
                    && matches!(state.phase, Phase::Idle | Phase::Ready),
            );
            views.copy = Some(copy);
            views.dismiss = Some(dismiss);
        }
        Page::Settings => {
            label(
                &content,
                "English model",
                rect(22.0, 270.0, body_width, 22.0),
                13.0,
                Role::Ink,
            );
            let model = popup(
                &content,
                &[
                    "base.en · balanced (default)".into(),
                    "tiny.en-q5_1 · compact".into(),
                    "small.en · larger".into(),
                    "Custom profile".into(),
                ],
                rect(20.0, 298.0, body_width, 30.0),
                "English model",
            );
            let selection = match state.settings.model {
                Model::Base => 0isize,
                Model::Tiny => 1,
                Model::Small => 2,
                Model::Custom => 3,
            };
            let _: () = msg_send![&model, selectItemAtIndex: selection];
            views.model = Some(model);
            label(
                &content,
                "Custom manifest · absolute path",
                rect(22.0, 344.0, body_width, 22.0),
                12.0,
                Role::Secondary,
            );
            let profile: Allocated<AnyObject> = msg_send![class!(NSTextField), alloc];
            let profile: Retained<AnyObject> =
                msg_send![profile, initWithFrame: rect(22.0, 374.0, body_width - 4.0, 28.0)];
            let _: () = msg_send![&profile, setStringValue: &*NSString::from_str(&state.settings.engine_profile_path)];
            let _: () = msg_send![&profile, setAccessibilityLabel: &*NSString::from_str("Custom engine manifest absolute path")];
            stretch(&profile);
            let _: () = msg_send![&content, addSubview: &*profile];
            views.profile = Some(profile);
            let choose = button(
                &content,
                delegate,
                "Choose profile…",
                14,
                rect(22.0, 414.0, 144.0, 34.0),
                false,
            );
            enabled(
                &choose,
                !state.busy && matches!(state.phase, Phase::Idle | Phase::Ready),
            );
            views.choose = Some(choose);
            let verify = button(
                &content,
                delegate,
                "Verify selected model",
                13,
                rect(width - 166.0, 414.0, 144.0, 34.0),
                false,
            );
            let _: () = msg_send![&verify, setAutoresizingMask: 1usize];
            enabled(
                &verify,
                !state.busy && matches!(state.phase, Phase::Idle | Phase::Ready),
            );
            views.verify = Some(verify);

            label(
                &content,
                "Toggle shortcut",
                rect(22.0, 474.0, body_width, 22.0),
                13.0,
                Role::Ink,
            );
            let shortcut = popup(
                &content,
                state.shortcuts,
                rect(20.0, 502.0, body_width, 30.0),
                "Registered toggle shortcut",
            );
            let current = policy::shortcut_name(&state.settings.shortcut).unwrap_or_default();
            let selected = state
                .shortcuts
                .iter()
                .position(|name| name == &current)
                .unwrap_or(0) as isize;
            let _: () = msg_send![&shortcut, selectItemAtIndex: selected];
            views.shortcut = Some(shortcut);
            let insertion = styled_button(
                &content,
                delegate,
                "Automatic cursor insertion",
                0,
                rect(22.0, 552.0, body_width - 4.0, 30.0),
                ButtonStyle::Checkbox,
            );
            let _: () = msg_send![&insertion, setButtonType: 3usize];
            let _: () = msg_send![&insertion, setState: if state.settings.automatic_insertion { 1isize } else { 0isize }];
            stretch(&insertion);
            views.insertion = Some(insertion);
            label(&content, "Uses Accessibility and, when needed, Paste. Paste briefly uses the clipboard and restores it if nothing newer was copied. Unsafe or changed destinations use Review.", rect(22.0, 592.0, body_width - 4.0, 62.0), 12.0, Role::Secondary);
            views.permission = Some(label(
                &content,
                &permission_text(state.accessibility, state.microphone),
                rect(22.0, 666.0, body_width - 4.0, 48.0),
                12.0,
                Role::Secondary,
            ));
            let setup = button(
                &content,
                delegate,
                if state.accessibility {
                    "Accessibility enabled"
                } else {
                    "Enable Accessibility…"
                },
                11,
                rect(22.0, 726.0, body_width - 4.0, 34.0),
                false,
            );
            stretch(&setup);
            enabled(&setup, !state.accessibility);
            views.setup = Some(setup);
            let mic = button(
                &content,
                delegate,
                "Microphone settings…",
                12,
                rect(22.0, 772.0, body_width - 4.0, 34.0),
                false,
            );
            stretch(&mic);

            label(
                &content,
                "Automatic stop",
                rect(22.0, 828.0, body_width, 22.0),
                13.0,
                Role::Ink,
            );
            views.duration = Some(seconds_picker(
                &content,
                state.settings.maximum_duration_seconds,
                &[60, 180, 300],
                rect(20.0, 856.0, body_width, 30.0),
                "Automatic recording stop",
            ));
            label(
                &content,
                "Transcription timeout",
                rect(22.0, 902.0, body_width, 22.0),
                13.0,
                Role::Ink,
            );
            views.timeout = Some(seconds_picker(
                &content,
                state.settings.worker_timeout_seconds,
                &[60, 120, 300],
                rect(20.0, 930.0, body_width, 30.0),
                "Transcription timeout",
            ));
            let save = button(
                &content,
                delegate,
                "Save settings",
                8,
                rect(22.0, 984.0, body_width - 4.0, 36.0),
                false,
            );
            stretch(&save);
            enabled(
                &save,
                !state.busy && matches!(state.phase, Phase::Idle | Phase::Ready),
            );
            views.save = Some(save);
        }
    }
    if let Some((elapsed, peak)) = state.metrics.filter(|_| state.page != Page::Settings) {
        let memory = peak.map_or_else(
            || "unavailable".to_owned(),
            |bytes| format!("{:.1} MiB", bytes as f64 / 1_048_576.0),
        );
        let summary = format!("Last engine run · {:.1}s · peak RSS {memory}\nEngine worker only; excludes the app. This is resident memory, not Activity Monitor footprint.", elapsed.as_secs_f64());
        label(
            &content,
            &summary,
            rect(22.0, height - 80.0, body_width - 4.0, 72.0),
            12.0,
            Role::Secondary,
        );
    }
    let clip: Retained<AnyObject> = msg_send![&views.root, contentView];
    let _: () = msg_send![&clip, scrollToPoint: NSPoint::new(0.0, 0.0)];
    let _: () = msg_send![&views.root, reflectScrolledClipView: &*clip];
    views
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance((r, g, b): (f64, f64, f64)) -> f64 {
        let linear = |v: f64| {
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
    }

    #[test]
    fn palette_keeps_text_readable_on_each_surface() {
        for dark in [false, true] {
            for (ink, surface) in [
                (Role::Ink, Role::Surface),
                (Role::Secondary, Role::Surface),
                (Role::Ink, Role::SeaGlass),
                (Role::PrimaryInk, Role::Teal),
            ] {
                let a = luminance(components(ink, dark));
                let b = luminance(components(surface, dark));
                assert!((a.max(b) + 0.05) / (a.min(b) + 0.05) >= 4.5);
            }
        }
    }
}
