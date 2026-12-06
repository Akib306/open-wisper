mod delivery_flow;
mod menus;
mod preview;
mod settings;
mod ui;
use menus::{action_menu, make_menu};
use ui::{button, color, rect, rounded};

pub fn check_ui(output: Option<&std::path::Path>) -> Result<(), String> {
    preview::check(output)
}

use crate::{policy, storage};
use objc2::rc::{autoreleasepool, Allocated, Retained};
use objc2::runtime::{AnyObject, Bool};
use objc2::{class, define_class, msg_send, sel, MainThreadOnly};
use objc2_app_kit::NSPanel;
use objc2_foundation::{
    MainThreadMarker, NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString,
};
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use wisper_core::{
    Cancellation, EngineManifest, Generation, Model, Phase, SessionCoordinator, SessionWorkspace,
    Settings, SettingsStore, ValidatedEngineProfile,
};
use wisper_platform::audio::{CaptureSession, CaptureStatus};
use wisper_platform::delivery::{
    self, DeliveryCancellation, DeliveryOutcome, DeliveryStart, PendingDelivery, ReviewReason,
    TargetSnapshot,
};
use wisper_platform::hotkey::GlobalHotkey;
use wisper_platform::permissions::{self, MicrophoneRequest, MicrophoneStatus};
use wisper_platform::MainThread;

thread_local! {
    static STATE: RefCell<Option<App>> = const { RefCell::new(None) };
}

define_class!(
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    impl Delegate {
        #[unsafe(method(action:))]
        fn action(&self, sender: &AnyObject) {
            let tag: isize = unsafe { msg_send![sender, tag] };
            STATE.with(|state| {
                if let Some(app) = state.borrow_mut().as_mut() {
                    app.action(tag);
                }
            });
        }

        #[unsafe(method(tick:))]
        fn tick(&self, _timer: &AnyObject) {
            autoreleasepool(|_| STATE.with(|state| {
                if let Some(app) = state.borrow_mut().as_mut() {
                    app.tick();
                }
            }));
        }

        #[unsafe(method(applicationShouldTerminate:))]
        fn should_terminate(&self, _sender: &AnyObject) -> usize {
            STATE.with(|state| {
                if let Some(app) = state.borrow_mut().as_mut() {
                    app.action(9);
                }
            });
            0
        }
    }
);

define_class!(
    #[unsafe(super = NSPanel)]
    #[thread_kind = MainThreadOnly]
    struct PillPanel;

    impl PillPanel {
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key(&self) -> Bool { Bool::NO }

        #[unsafe(method(canBecomeMainWindow))]
        fn can_become_main(&self) -> Bool { Bool::NO }
    }
);

enum WorkerResult {
    Profile(Result<Box<ValidatedEngineProfile>, String>),
    Transcript(Result<wisper_core::Transcription, String>),
    Check(Result<(), String>),
}

struct Completion {
    generation: Option<Generation>,
    job: u64,
    result: WorkerResult,
}

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Ready,
    Review,
    Settings,
}

struct App {
    main: MainThread,
    native: Retained<AnyObject>,
    delegate: Retained<Delegate>,
    _lock: storage::InstanceLock,
    _status_item: Retained<AnyObject>,
    timer: Retained<AnyObject>,
    window: Retained<AnyObject>,
    pill: Retained<PillPanel>,
    pill_status: Retained<AnyObject>,
    pill_stop: Retained<AnyObject>,
    pill_cancel: Retained<AnyObject>,
    content: Option<Retained<AnyObject>>,
    message_view: Option<Retained<AnyObject>>,
    model_picker: Option<Retained<AnyObject>>,
    shortcut_picker: Option<Retained<AnyObject>>,
    profile_field: Option<Retained<AnyObject>>,
    duration_picker: Option<Retained<AnyObject>>,
    timeout_picker: Option<Retained<AnyObject>>,
    verify_button: Option<Retained<AnyObject>>,
    choose_button: Option<Retained<AnyObject>>,
    save_button: Option<Retained<AnyObject>>,
    insertion_button: Option<Retained<AnyObject>>,
    record_button: Option<Retained<AnyObject>>,
    shortcut_names: Vec<String>,
    page: Page,
    coordinator: SessionCoordinator,
    settings: Settings,
    settings_invalid: bool,
    store: SettingsStore,
    sessions: PathBuf,
    resources: PathBuf,
    hotkey: Option<GlobalHotkey>,
    capture: Option<CaptureSession>,
    permission: Option<(Generation, MicrophoneRequest)>,
    profile: Option<ValidatedEngineProfile>,
    target: Option<Result<TargetSnapshot, ReviewReason>>,
    pending_delivery: Option<(Generation, PendingDelivery)>,
    cancellation: Cancellation,
    delivery_cancel: DeliveryCancellation,
    worker: Option<JoinHandle<()>>,
    worker_job: u64,
    last_run: Option<(Duration, Option<u64>)>,
    sender: Sender<Completion>,
    receiver: Receiver<Completion>,
    transcript: String,
    review_reason: Option<ReviewReason>,
    permission_view: Option<Retained<AnyObject>>,
    setup_button: Option<Retained<AnyObject>>,
    transcript_view: Option<Retained<AnyObject>>,
    copy_button: Option<Retained<AnyObject>>,
    dismiss_button: Option<Retained<AnyObject>>,
    accessibility: bool,
    microphone: MicrophoneStatus,
    permission_checked: Instant,
    message: String,
    feedback_until: Option<Instant>,
    recording_since: Option<Instant>,
    quitting: bool,
}

pub fn run() -> Result<(), String> {
    let main = MainThread::acquire().map_err(|error| error.to_string())?;
    let home = PathBuf::from(std::env::var_os("HOME").ok_or("HOME is unavailable.")?);
    let support = home.join("Library/Application Support");
    for parent in [home.clone(), home.join("Library"), support.clone()] {
        let metadata = std::fs::symlink_metadata(&parent)
            .map_err(|_| "Application Support is unavailable.")?;
        use std::os::unix::fs::MetadataExt;
        if !metadata.is_dir() || metadata.uid() != unsafe { libc::geteuid() } {
            return Err(
                "Application Support must be an owned directory, not a symbolic link.".into(),
            );
        }
    }
    let root = support.join("OpenWisper-Rust");
    let instance = storage::InstanceLock::acquire(&root).map_err(|error| error.to_string())?;
    let sessions = root.join("sessions");
    storage::private_directory(&sessions).map_err(|error| error.to_string())?;
    let store = SettingsStore::new(SettingsStore::default_path(&home));
    let (settings, settings_invalid, mut message) = match store.load() {
        Ok(settings) => (settings, false, "Ready. Local dictation, no account.".to_owned()),
        Err(_) => (Settings::default(), true, "Settings are invalid. Recording is disabled. Review and explicitly save Settings to replace them.".to_owned()),
    };
    match SessionWorkspace::recover_stale(&sessions, Duration::from_secs(86_400)) {
        Ok(report) if report.retained > 0 => {
            message.push_str(" Recent or unrecognized interrupted-session files remain private. Only marked, unlocked sessions older than one day are cleaned automatically.");
        }
        Err(_) => {
            message.push_str(" Interrupted-session cleanup could not be completed safely. Private session files were retained.");
        }
        _ => (),
    }
    let executable = std::env::current_exe().map_err(|error| error.to_string())?;
    let resources = executable
        .parent()
        .and_then(|path| path.parent())
        .ok_or("Missing executable directory.")?
        .join("Resources");
    let hotkey = if settings_invalid {
        None
    } else {
        match policy::shortcut_name(&settings.shortcut)
            .and_then(|name| {
                name.parse()
                    .map_err(|error: wisper_platform::PlatformError| error.to_string())
            })
            .and_then(|shortcut| {
                GlobalHotkey::new(&main, shortcut).map_err(|error| error.to_string())
            }) {
            Ok(hotkey) => Some(hotkey),
            Err(_) => {
                message.push_str(" Shortcut unavailable. Use the menu or choose a different shortcut in Settings.");
                None
            }
        }
    };
    let marker = MainThreadMarker::new().ok_or("AppKit requires the main thread.")?;
    autoreleasepool(|_| unsafe {
        let native: Retained<AnyObject> = msg_send![class!(NSApplication), sharedApplication];
        let _: Bool = msg_send![&native, setActivationPolicy: 1isize];
        let delegate: Retained<Delegate> = msg_send![Delegate::alloc(marker), init];
        let _: () = msg_send![&native, setDelegate: &*delegate];
        let menu = make_menu(&delegate);
        let _: () = msg_send![&native, setMainMenu: &*menu];
        let status_bar: Retained<AnyObject> = msg_send![class!(NSStatusBar), systemStatusBar];
        let status_item: Retained<AnyObject> =
            msg_send![&status_bar, statusItemWithLength: -1.0f64];
        let status_button: Retained<AnyObject> = msg_send![&status_item, button];
        let _: () = msg_send![&status_button, setTitle: &*NSString::from_str("◉")];
        let _: () = msg_send![&status_button, setAccessibilityLabel: &*NSString::from_str("Open Wisper Rust")];
        let status_menu = action_menu(&delegate);
        let _: () = msg_send![&status_item, setMenu: &*status_menu];
        let window: Allocated<AnyObject> = msg_send![class!(NSWindow), alloc];
        let window: Retained<AnyObject> = msg_send![window, initWithContentRect: rect(0.0, 0.0, 360.0, 480.0), styleMask: 15usize, backing: 2usize, defer: Bool::NO];
        let _: () = msg_send![&window, setReleasedWhenClosed: Bool::NO];
        let _: () = msg_send![&window, setTitle: &*NSString::from_str("Open Wisper Rust")];
        let _: () = msg_send![&window, setContentMinSize: NSSize::new(340.0, 420.0)];
        let _: () = msg_send![&window, setBackgroundColor: &*ui::palette(ui::Role::Surface)];
        let _: () = msg_send![&window, center];
        let pill: Retained<PillPanel> = msg_send![PillPanel::alloc(marker), initWithContentRect: rect(0.0, 0.0, 340.0, 52.0), styleMask: 128usize, backing: 2usize, defer: Bool::NO];
        let _: () = msg_send![&pill, setReleasedWhenClosed: Bool::NO];
        let _: () = msg_send![&pill, setOpaque: Bool::NO];
        let clear: Retained<AnyObject> = msg_send![class!(NSColor), clearColor];
        let _: () = msg_send![&pill, setBackgroundColor: &*clear];
        let _: () = msg_send![&pill, setHasShadow: Bool::YES];
        let _: () = msg_send![&pill, setLevel: 25isize];
        let _: () = msg_send![&pill, setCollectionBehavior: (1usize | 16 | 256)];
        let _: () = msg_send![&pill, setHidesOnDeactivate: Bool::NO];
        let pill_content: Retained<AnyObject> = msg_send![&pill, contentView];
        rounded(&pill_content, 26.0, &color(0.129, 0.247, 0.251));
        let pill_status = button(
            &pill_content,
            &delegate,
            "Status",
            10,
            rect(8.0, 8.0, 190.0, 36.0),
            true,
        );
        let pill_stop = button(
            &pill_content,
            &delegate,
            "Stop",
            4,
            rect(202.0, 8.0, 60.0, 36.0),
            true,
        );
        let pill_cancel = button(
            &pill_content,
            &delegate,
            "Cancel",
            5,
            rect(264.0, 8.0, 68.0, 36.0),
            true,
        );
        let timer: Retained<AnyObject> = msg_send![class!(NSTimer), timerWithTimeInterval: 0.04f64, target: &*delegate, selector: sel!(tick:), userInfo: std::ptr::null::<AnyObject>(), repeats: Bool::YES];
        let run_loop: Retained<AnyObject> = msg_send![class!(NSRunLoop), mainRunLoop];
        let _: () = msg_send![&run_loop, addTimer: &*timer, forMode: &*NSString::from_str("kCFRunLoopCommonModes")];
        let (sender, receiver) = mpsc::channel();
        let app = App {
            main,
            native: native.clone(),
            delegate,
            _lock: instance,
            _status_item: status_item,
            timer,
            window,
            pill,
            pill_status,
            pill_stop,
            pill_cancel,
            content: None,
            message_view: None,
            model_picker: None,
            shortcut_picker: None,
            profile_field: None,
            duration_picker: None,
            timeout_picker: None,
            verify_button: None,
            choose_button: None,
            save_button: None,
            insertion_button: None,
            record_button: None,
            shortcut_names: Vec::new(),
            page: Page::Ready,
            coordinator: SessionCoordinator::new(),
            settings,
            settings_invalid,
            store,
            sessions,
            resources,
            hotkey,
            capture: None,
            permission: None,
            profile: None,
            target: None,
            pending_delivery: None,
            cancellation: Cancellation::new(),
            delivery_cancel: DeliveryCancellation::default(),
            worker: None,
            worker_job: 0,
            last_run: None,
            sender,
            receiver,
            transcript: String::new(),
            review_reason: None,
            permission_view: None,
            setup_button: None,
            transcript_view: None,
            copy_button: None,
            dismiss_button: None,
            accessibility: false,
            microphone: MicrophoneStatus::NotDetermined,
            permission_checked: Instant::now(),
            message,
            feedback_until: None,
            recording_since: None,
            quitting: false,
        };
        STATE.with(|state| *state.borrow_mut() = Some(app));
        let _: () = msg_send![&native, run];
        STATE.with(|state| {
            if let Some(mut app) = state.borrow_mut().take() {
                app.cancel();
                let _: () = msg_send![&app.timer, invalidate];
                if let Some(worker) = app.worker.take() {
                    let _ = worker.join();
                }
            }
        });
        Ok(())
    })
}

impl App {
    fn action(&mut self, tag: isize) {
        if self.quitting {
            return;
        }
        match tag {
            1 => self.open(Page::Ready),
            2 => self.open(Page::Review),
            3 => self.open(Page::Settings),
            4 => self.toggle(),
            5 => {
                self.cancel();
                self.message = "Cancelled".into();
                self.feedback_until = Some(Instant::now() + Duration::from_millis(1200));
                self.refresh();
            }
            6 => {
                if !self.transcript.is_empty() && self.pending_delivery.is_none() {
                    self.message =
                        match delivery::copy_from_user_action(&self.main, &self.transcript) {
                            Ok(()) => {
                                "Copied explicitly. Clipboard now contains the transcript.".into()
                            }
                            Err(_) => "Copy failed. Select the text and use Edit → Copy.".into(),
                        };
                    self.refresh();
                }
            }
            7 => {
                if self.worker.is_none()
                    && self.pending_delivery.is_none()
                    && !matches!(
                        self.coordinator.phase(),
                        Phase::Starting | Phase::Recording | Phase::Stopping | Phase::Transcribing
                    )
                {
                    self.cancel();
                    self.message = "Ready. Transcript dismissed; no history retained.".into();
                    self.feedback_until = None;
                    self.page = Page::Ready;
                    unsafe {
                        let _: () = msg_send![&self.pill, orderOut: std::ptr::null::<AnyObject>()];
                    }
                    self.render();
                }
            }
            8 => self.save_settings(),
            13 => self.verify_model(),
            14 => self.choose_profile(),
            9 => {
                self.quitting = true;
                self.cancel();
                self.message = "Quitting — waiting for worker cleanup…".into();
                self.refresh();
            }
            10 => self.open(
                if !self.transcript.is_empty() && self.pending_delivery.is_none() {
                    Page::Review
                } else if self.coordinator.phase() == Phase::Idle {
                    Page::Settings
                } else {
                    Page::Ready
                },
            ),
            11 | 12 => {
                let opened = if tag == 11 {
                    permissions::open_accessibility_settings_from_user_action(&self.main)
                } else {
                    permissions::open_microphone_settings_from_user_action(&self.main)
                };
                if opened.is_ok() {
                    self.message = if tag == 11 {
                        "Enable Open Wisper Rust in Privacy & Security → Accessibility. This applies to future dictations; copy the current words when ready."
                    } else {
                        "Enable Open Wisper Rust in Privacy & Security → Microphone, then start a new recording."
                    }.into();
                    self.refresh();
                } else {
                    self.message = "Could not open permission settings.".into();
                    self.refresh();
                }
            }
            _ => (),
        }
    }

    fn toggle(&mut self) {
        if self.coordinator.phase() == Phase::Starting {
            self.action(5);
            return;
        }
        if self.coordinator.phase() == Phase::Recording {
            self.stop();
            return;
        }
        if self.worker.is_some()
            || self.pending_delivery.is_some()
            || !matches!(self.coordinator.phase(), Phase::Idle | Phase::Ready)
        {
            return;
        }
        if self.settings_invalid {
            self.fail(
                "Settings are invalid. Open Settings and explicitly save a valid configuration.",
            );
            return;
        }
        let path = match policy::profile_path(&self.settings, &self.resources) {
            Ok(path) => path,
            Err(error) => {
                self.fail(&error);
                return;
            }
        };
        self.cancel();
        self.transcript.clear();
        let generation = self.coordinator.start();
        self.cancellation = Cancellation::new();
        self.delivery_cancel = DeliveryCancellation::default();
        self.message = "Checking local model…".into();
        self.feedback_until = None;
        let cancellation = self.cancellation.clone();
        self.spawn(Some(generation), move || WorkerResult::Profile(EngineManifest::load_validated(&path, &cancellation).map(Box::new).map_err(|_| "Selected engine profile failed validation. Check Settings; no recording started.".into())));
        self.refresh();
    }

    fn spawn(
        &mut self,
        generation: Option<Generation>,
        work: impl FnOnce() -> WorkerResult + Send + 'static,
    ) {
        if self.worker.is_some() {
            self.fail("Previous worker is still cleaning up.");
            return;
        }
        self.worker_job = self
            .worker_job
            .checked_add(1)
            .expect("worker identity exhausted");
        let job = self.worker_job;
        let sender = self.sender.clone();
        match std::thread::Builder::new()
            .name("wisper-offline-worker".into())
            .spawn(move || {
                let result = work();
                let _ = sender.send(Completion {
                    generation,
                    job,
                    result,
                });
            }) {
            Ok(worker) => self.worker = Some(worker),
            Err(_) => self.fail("Could not create the offline worker."),
        }
    }

    fn request_capture(&mut self, generation: Generation) {
        if self.coordinator.generation() != Some(generation) {
            return;
        }
        match permissions::microphone_status() {
            MicrophoneStatus::Authorized => self.start_capture(generation),
            MicrophoneStatus::NotDetermined => {
                match MicrophoneRequest::request_from_user_action(&self.main) {
                    Ok(request) => {
                        self.permission = Some((generation, request));
                        self.message = "Waiting for microphone permission…".into();
                        self.refresh();
                    }
                    Err(_) => {
                        self.fail("Microphone request failed. Open Settings to check permissions.")
                    }
                }
            }
            _ => self.fail("Microphone permission is unavailable. Open Settings to enable it."),
        }
    }

    fn start_capture(&mut self, generation: Generation) {
        if self.coordinator.generation() != Some(generation) {
            return;
        }
        match CaptureSession::start() {
            Ok(capture) => {
                if self.coordinator.recording_started(generation) {
                    self.capture = Some(capture);
                    delivery::prepare_from_user_action(&self.main);
                    self.recording_since = Some(Instant::now());
                    self.message = "Listening. Stop to transcribe locally.".into();
                    self.refresh();
                } else {
                    let _ = capture.cancel();
                }
            }
            Err(_) => self
                .fail("Could not start microphone capture. Check the input device and permission."),
        }
    }

    fn stop(&mut self) {
        if self.coordinator.phase() != Phase::Recording || self.worker.is_some() {
            return;
        }
        self.target = Some(TargetSnapshot::at_stop(&self.main));
        let Some(generation) = self.coordinator.stop() else {
            return;
        };
        let Some(capture) = self.capture.take() else {
            self.fail("Capture session is unavailable.");
            return;
        };
        let audio = match capture.stop() {
            Ok(audio) => audio,
            Err(_) => {
                self.fail("Capture failed; partial audio was discarded. Try another input device.");
                return;
            }
        };
        self.recording_since = None;
        let Some(profile) = self.profile.take() else {
            self.fail("Validated engine profile is unavailable.");
            return;
        };
        if !self.coordinator.audio_ready(generation) {
            return;
        }
        self.message = "Transcribing locally…".into();
        let root = self.sessions.clone();
        let cancellation = self.cancellation.clone();
        let timeout = Duration::from_secs(self.settings.worker_timeout_seconds.into());
        self.spawn(Some(generation), move || {
            let result = (|| {
                if cancellation.is_cancelled() {
                    return Err("Cancelled".into());
                }
                let mut workspace = SessionWorkspace::create(&root)
                    .map_err(|_| "Could not create a private audio workspace.".to_owned())?;
                let result = (|| {
                    workspace
                        .write_pcm16(&audio.samples)
                        .map_err(|_| "Could not write private audio.".to_owned())?;
                    wisper_core::transcribe(&profile, &workspace, &cancellation, timeout)
                        .map_err(|error| format!("Local transcription failed ({error:?})."))
                })();
                storage::finish_workspace(&mut workspace, result)
            })();
            WorkerResult::Transcript(result)
        });
        self.refresh();
    }

    fn cancel(&mut self) {
        self.worker_job = self
            .worker_job
            .checked_add(1)
            .expect("worker identity exhausted");
        self.delivery_cancel.cancel();
        self.pending_delivery = None;
        self.coordinator.cancel();
        self.target = None;
        self.cancellation.cancel();
        if let Some((_, request)) = self.permission.take() {
            request.cancel();
        }
        if let Some(capture) = self.capture.take() {
            let _ = capture.cancel();
        }
        self.profile = None;
        self.recording_since = None;
        self.transcript.clear();
        self.review_reason = None;
    }

    fn fail(&mut self, message: &str) {
        self.cancel();
        self.message = message.into();
        self.feedback_until = None;
        self.refresh();
    }

    fn tick(&mut self) {
        if self.worker.as_ref().is_some_and(JoinHandle::is_finished) {
            let joined = self.worker.take().expect("worker exists").join();
            match self.receiver.try_recv() {
                Ok(completion)
                    if self.coordinator.generation() == completion.generation
                        && completion.job == self.worker_job
                        && !self.quitting =>
                {
                    match completion.result {
                        WorkerResult::Profile(Ok(profile)) => {
                            self.profile = Some(*profile);
                            if let Some(generation) = completion.generation {
                                self.request_capture(generation);
                            }
                        }
                        WorkerResult::Transcript(Ok(text)) => {
                            if let Some(generation) = completion.generation {
                                self.complete(generation, text);
                            }
                        }
                        WorkerResult::Check(result) => {
                            self.message = match result {
                                Ok(()) => "Selected local engine and model verified. SHA-256 checks passed; no recording or inference started.".into(),
                                Err(error) => error,
                            };
                            self.refresh();
                        }
                        WorkerResult::Profile(Err(error))
                        | WorkerResult::Transcript(Err(error)) => self.fail(&error),
                    }
                }
                Ok(_) => (),
                Err(_) if joined.is_err() && !self.quitting => {
                    self.fail("Offline worker failed unexpectedly; no delivery was attempted.")
                }
                Err(_) => (),
            }
            // Reaping stale/cancelled work must also unlock existing controls,
            // without reopening an already-dismissed indicator.
            self.refresh_views();
        }
        self.poll_delivery();
        if self.quitting {
            if self.worker.is_none() {
                unsafe {
                    stop_application(&self.native);
                }
            }
            return;
        }
        if let Some((generation, allowed)) = self
            .permission
            .as_ref()
            .and_then(|(generation, request)| request.poll().map(|allowed| (*generation, allowed)))
        {
            self.permission = None;
            if allowed {
                self.start_capture(generation);
            } else {
                self.fail("Microphone access was denied. Open Settings to enable it.");
            }
        }
        if let Some(capture) = &self.capture {
            match capture.status() {
                CaptureStatus::Recording
                    if self.recording_since.is_some_and(|start| {
                        start.elapsed().as_secs() >= self.settings.maximum_duration_seconds.into()
                    }) =>
                {
                    self.stop()
                }
                CaptureStatus::DurationLimit => self.stop(),
                CaptureStatus::Failed(_) => {
                    self.fail("Audio capture failed; partial audio was discarded.")
                }
                _ => (),
            }
        }
        let visible: Bool = unsafe { msg_send![&self.window, isVisible] };
        if visible.as_bool() && self.permission_checked.elapsed() >= Duration::from_secs(1) {
            self.refresh_permissions();
        }
        let pressed = self
            .hotkey
            .as_mut()
            .is_some_and(|hotkey| hotkey.take_pressed());
        if pressed {
            self.toggle();
        }
        if self
            .feedback_until
            .is_some_and(|deadline| Instant::now() >= deadline)
        {
            self.feedback_until = None;
            unsafe {
                let _: () = msg_send![&self.pill, orderOut: std::ptr::null::<AnyObject>()];
            }
        }
        if self.coordinator.phase() == Phase::Recording {
            let seconds = self
                .recording_since
                .map_or(0, |start| start.elapsed().as_secs());
            unsafe {
                ui::set_title(
                    &self.pill_status,
                    &format!("Listening  {}:{:02}", seconds / 60, seconds % 60),
                    ui::ButtonStyle::Pill,
                );
            }
        }
    }

    fn open(&mut self, page: Page) {
        self.page = page;
        self.refresh_permissions();
        self.render();
        unsafe {
            let _: () =
                msg_send![&self.window, makeKeyAndOrderFront: std::ptr::null::<AnyObject>()];
            let _: () = msg_send![&self.native, activateIgnoringOtherApps: Bool::YES];
        }
    }

    fn refresh_views(&mut self) {
        unsafe {
            if let Some(view) = &self.message_view {
                let _: () = msg_send![view, setStringValue: &*NSString::from_str(&self.message)];
            }
            let phase = self.coordinator.phase();
            for button in [&self.verify_button, &self.choose_button, &self.save_button]
                .into_iter()
                .flatten()
            {
                ui::enabled(
                    button,
                    !self.quitting
                        && self.worker.is_none()
                        && self.pending_delivery.is_none()
                        && matches!(phase, Phase::Idle | Phase::Ready),
                );
            }
            if let Some(button) = &self.record_button {
                ui::set_title(
                    button,
                    if phase == Phase::Recording {
                        "Stop"
                    } else {
                        "Record"
                    },
                    ui::ButtonStyle::Primary,
                );
                ui::enabled(
                    button,
                    !self.quitting
                        && !self.settings_invalid
                        && (phase == Phase::Recording
                            || (matches!(phase, Phase::Idle | Phase::Ready)
                                && self.worker.is_none()
                                && self.pending_delivery.is_none())),
                );
            }
            if let Some(view) = &self.transcript_view {
                let old: Retained<NSString> = msg_send![view, string];
                if old.to_string() != self.transcript {
                    let _: () = msg_send![view, setString: &*NSString::from_str(&self.transcript)];
                }
            }
            if let Some(button) = &self.copy_button {
                ui::enabled(
                    button,
                    !self.transcript.is_empty() && self.pending_delivery.is_none(),
                );
            }
            if let Some(button) = &self.dismiss_button {
                ui::enabled(
                    button,
                    self.worker.is_none()
                        && self.pending_delivery.is_none()
                        && matches!(phase, Phase::Idle | Phase::Ready)
                        && !self.transcript.is_empty(),
                );
            }
        }
    }

    fn refresh(&mut self) {
        self.refresh_views();
        unsafe {
            let phase = self.coordinator.phase();
            let title = if self.pending_delivery.is_some() {
                "Finishing Paste…"
            } else {
                match phase {
                    Phase::Starting => "Preparing…",
                    Phase::Recording => "Listening…",
                    Phase::Stopping | Phase::Transcribing => "Transcribing…",
                    Phase::Ready if self.feedback_until.is_some() => "Insertion requested",
                    Phase::Ready => "Review / Copy",
                    Phase::Idle if self.feedback_until.is_some() => "Cancelled",
                    Phase::Idle => "Setup / Status",
                }
            };
            ui::set_title(&self.pill_status, title, ui::ButtonStyle::Pill);
            let _: () =
                msg_send![&self.pill_stop, setEnabled: Bool::new(phase == Phase::Recording)];
            let _: () = msg_send![&self.pill_cancel, setEnabled: Bool::new(phase != Phase::Idle || self.worker.is_some())];
            let screen: Option<Retained<AnyObject>> = msg_send![class!(NSScreen), mainScreen];
            if let Some(screen) = screen {
                let frame: NSRect = msg_send![&screen, visibleFrame];
                let width = 340.0f64.min((frame.size.width - 16.0).max(1.0));
                let origin = NSPoint::new(
                    frame.origin.x + (frame.size.width - width) / 2.0,
                    frame.origin.y + 28.0,
                );
                let _: () = msg_send![&self.pill, setFrameOrigin: origin];
                let _: () = msg_send![&self.pill, setContentSize: NSSize::new(width, 52.0)];
            }
            let _: () = msg_send![&self.pill, orderFrontRegardless];
        }
    }

    fn render(&mut self) {
        self.shortcut_names = ui::shortcut_names(&self.settings);
        let size: NSRect =
            unsafe { msg_send![&self.window, contentRectForFrameRect: self.window_frame()] };
        let views = unsafe {
            ui::build(
                &self.delegate,
                &ui::ViewState {
                    page: self.page,
                    phase: self.coordinator.phase(),
                    busy: self.worker.is_some() || self.pending_delivery.is_some(),
                    settings_invalid: self.settings_invalid,
                    settings: &self.settings,
                    shortcuts: &self.shortcut_names,
                    message: &self.message,
                    transcript: &self.transcript,
                    review_reason: self.review_reason,
                    accessibility: self.accessibility,
                    microphone: self.microphone,
                    size: size.size,
                    metrics: self.last_run,
                },
            )
        };
        unsafe {
            let _: () = msg_send![&self.window, setContentView: &*views.root];
        }
        self.content = Some(views.root);
        self.message_view = Some(views.message);
        self.model_picker = views.model;
        self.shortcut_picker = views.shortcut;
        self.profile_field = views.profile;
        self.duration_picker = views.duration;
        self.timeout_picker = views.timeout;
        self.verify_button = views.verify;
        self.choose_button = views.choose;
        self.save_button = views.save;
        self.insertion_button = views.insertion;
        self.record_button = views.record;
        self.permission_view = views.permission;
        self.setup_button = views.setup;
        self.transcript_view = views.transcript;
        self.copy_button = views.copy;
        self.dismiss_button = views.dismiss;
    }

    fn window_frame(&self) -> NSRect {
        unsafe { msg_send![&self.window, frame] }
    }

    fn refresh_permissions(&mut self) {
        self.accessibility = permissions::accessibility_trusted();
        self.microphone = permissions::microphone_status();
        self.permission_checked = Instant::now();
        unsafe {
            if let Some(view) = &self.permission_view {
                let text = ui::permission_text(self.accessibility, self.microphone);
                let _: () = msg_send![view, setStringValue: &*NSString::from_str(&text)];
            }
            if let Some(button) = &self.setup_button {
                ui::enabled(button, !self.accessibility);
                ui::set_title(
                    button,
                    if self.accessibility {
                        "Accessibility enabled"
                    } else {
                        "Enable Accessibility…"
                    },
                    ui::ButtonStyle::Secondary,
                );
            }
        }
    }
}

// stop: from a timer also needs an event to wake NSApplication's event wait.
unsafe fn stop_application(application: &AnyObject) {
    let _: () = msg_send![application, stop: std::ptr::null::<AnyObject>()];
    let event: Option<Retained<AnyObject>> = msg_send![class!(NSEvent), otherEventWithType: 15usize, location: NSPoint::new(0.0, 0.0), modifierFlags: 0usize, timestamp: 0.0f64, windowNumber: 0isize, context: std::ptr::null::<AnyObject>(), subtype: 0i16, data1: 0isize, data2: 0isize];
    if let Some(event) = event {
        let _: () = msg_send![application, postEvent: &*event, atStart: Bool::YES];
    }
}
