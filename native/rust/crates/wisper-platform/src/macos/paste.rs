use super::*;
use crate::delivery::PasteWait;
use objc2::{define_class, AnyThread, DefinedClass};
use objc2_app_kit::{
    NSPasteboard, NSPasteboardItem, NSPasteboardItemDataProvider, NSPasteboardType,
};
use objc2_foundation::{NSObject, NSObjectProtocol};
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

const TEXT: &str = "public.utf8-plain-text";
const MARKER: &str = "dev.akib.openwisper.rust.paste-session";
const MAX_BYTES: usize = 8 * 1024 * 1024;

struct TextIvars {
    text: String,
    provided: AtomicBool,
}

define_class!(
    #[unsafe(super = NSObject)]
    #[ivars = TextIvars]
    struct TextProvider;

    unsafe impl NSObjectProtocol for TextProvider {}
    unsafe impl NSPasteboardItemDataProvider for TextProvider {
        #[unsafe(method(pasteboard:item:provideDataForType:))]
        fn provide(
            &self,
            _pasteboard: Option<&NSPasteboard>,
            item: &NSPasteboardItem,
            kind: &NSPasteboardType,
        ) {
            if kind.to_string() != TEXT {
                return;
            }
            let supplied: Bool = unsafe {
                msg_send![item, setString: &*NSString::from_str(&self.ivars().text), forType: kind]
            };
            if supplied.as_bool() {
                self.ivars().provided.store(true, Ordering::Release);
            }
        }
    }
);

// The provider may be called by AppKit on another thread. It owns an immutable
// Rust String and one atomic flag; it never reaches the main-thread transaction.
unsafe impl Send for TextProvider {}
unsafe impl Sync for TextProvider {}

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn CGPreflightPostEventAccess() -> bool;
    fn CGEventSourceCreate(state: i32) -> NativeRef;
    fn CGEventCreateKeyboardEvent(source: NativeRef, key: u16, down: bool) -> NativeRef;
    fn CGEventSetFlags(event: NativeRef, flags: u64);
    fn CGEventPostToPid(pid: i32, event: NativeRef);
}

unsafe fn array(objects: &[&AnyObject]) -> Retained<AnyObject> {
    let pointers: Vec<*const AnyObject> =
        objects.iter().map(|object| *object as *const _).collect();
    unsafe {
        msg_send![class!(NSArray), arrayWithObjects: pointers.as_ptr(), count: pointers.len()]
    }
}

fn count(pasteboard: &AnyObject) -> isize {
    unsafe { msg_send![pasteboard, changeCount] }
}

fn string(pasteboard: &AnyObject, kind: &str) -> Option<String> {
    let value: Option<Retained<NSString>> =
        unsafe { msg_send![pasteboard, stringForType: &*NSString::from_str(kind)] };
    value.map(|value| value.to_string())
}

fn snapshot(pasteboard: &AnyObject) -> Result<Vec<Retained<AnyObject>>, ReviewReason> {
    let items: Option<Retained<AnyObject>> = unsafe { msg_send![pasteboard, pasteboardItems] };
    let Some(items) = items else {
        let types: Option<Retained<AnyObject>> = unsafe { msg_send![pasteboard, types] };
        let number: usize = types
            .as_ref()
            .map_or(0, |types| unsafe { msg_send![types, count] });
        return if number == 0 {
            Ok(Vec::new())
        } else {
            Err(ReviewReason::ClipboardUnavailable)
        };
    };
    let number: usize = unsafe { msg_send![&items, count] };
    if number > 16 {
        return Err(ReviewReason::ClipboardUnavailable);
    }
    let mut total = 0usize;
    let mut saved = Vec::with_capacity(number);
    for index in 0..number {
        let item: Retained<AnyObject> = unsafe { msg_send![&items, objectAtIndex: index] };
        let types: Retained<AnyObject> = unsafe { msg_send![&item, types] };
        let type_count: usize = unsafe { msg_send![&types, count] };
        if type_count == 0 || type_count > 32 {
            return Err(ReviewReason::ClipboardUnavailable);
        }
        let copy: Retained<AnyObject> = unsafe { msg_send![class!(NSPasteboardItem), new] };
        for type_index in 0..type_count {
            let kind: Retained<NSString> = unsafe { msg_send![&types, objectAtIndex: type_index] };
            let name = kind.to_string();
            if name.len() > 256 || name.to_ascii_lowercase().contains("promise") {
                return Err(ReviewReason::ClipboardUnavailable);
            }
            let data: Option<Retained<AnyObject>> =
                unsafe { msg_send![&item, dataForType: &*kind] };
            let data = data.ok_or(ReviewReason::ClipboardUnavailable)?;
            let length: usize = unsafe { msg_send![&data, length] };
            if length > MAX_BYTES - total {
                return Err(ReviewReason::ClipboardUnavailable);
            }
            total += length;
            let copied: Bool = unsafe { msg_send![&copy, setData: &*data, forType: &*kind] };
            if !copied.as_bool() {
                return Err(ReviewReason::ClipboardUnavailable);
            }
        }
        saved.push(copy);
    }
    Ok(saved)
}

fn write(pasteboard: &AnyObject, items: &[Retained<AnyObject>]) -> bool {
    if items.is_empty() {
        return true;
    }
    let objects: Vec<_> = items.iter().map(|item| &**item).collect();
    let objects = unsafe { array(&objects) };
    let result: Bool = unsafe { msg_send![pasteboard, writeObjects: &*objects] };
    result.as_bool()
}

pub(crate) struct PasteTransaction {
    pasteboard: Retained<AnyObject>,
    saved: Vec<Retained<AnyObject>>,
    provider: Retained<TextProvider>,
    marker: String,
    owned_count: isize,
    cancellation: DeliveryCancellation,
    started: Instant,
    wait: PasteWait,
    finished: bool,
}

impl PasteTransaction {
    pub(super) fn start(
        target: NativeTarget,
        text: &str,
        cancellation: &DeliveryCancellation,
    ) -> Result<Self, ReviewReason> {
        delivery::text_policy(text, target.single_line_only, false)?;
        let (down, up) = unsafe {
            if !CGPreflightPostEventAccess() {
                return Err(ReviewReason::PasteUnavailable);
            }
            let source = OwnedRef::from_created(CGEventSourceCreate(-1))
                .ok_or(ReviewReason::PasteUnavailable)?;
            let down = OwnedRef::from_created(CGEventCreateKeyboardEvent(source.0, 9, true))
                .ok_or(ReviewReason::PasteUnavailable)?;
            let up = OwnedRef::from_created(CGEventCreateKeyboardEvent(source.0, 9, false))
                .ok_or(ReviewReason::PasteUnavailable)?;
            CGEventSetFlags(down.0, 1u64 << 20);
            CGEventSetFlags(up.0, 1u64 << 20);
            (down, up)
        };
        let pasteboard: Option<Retained<AnyObject>> =
            unsafe { msg_send![class!(NSPasteboard), generalPasteboard] };
        let pasteboard = pasteboard.ok_or(ReviewReason::ClipboardUnavailable)?;
        let mut transaction = Self::stage(pasteboard, text, cancellation, || revalidate(&target))?;
        if !transaction.owns() {
            return Err(ReviewReason::ClipboardChanged);
        }
        revalidate(&target)?;
        if !transaction.owns() {
            return Err(ReviewReason::ClipboardChanged);
        }
        // Only this focus/selection check lies between ownership validation and
        // one addressed Command-V pair. No whole-value write or Return exists.
        final_focus_check(&target, cancellation)?;
        unsafe {
            CGEventPostToPid(target.identity.pid, down.0);
            CGEventPostToPid(target.identity.pid, up.0);
        }
        transaction.started = Instant::now();
        Ok(transaction)
    }

    fn stage(
        pasteboard: Retained<AnyObject>,
        text: &str,
        cancellation: &DeliveryCancellation,
        validate: impl Fn() -> Result<(), ReviewReason>,
    ) -> Result<Self, ReviewReason> {
        if cancellation.is_cancelled() {
            return Err(ReviewReason::Cancelled);
        }
        validate()?;
        let original_count = count(&pasteboard);
        let saved = snapshot(&pasteboard)?;
        if count(&pasteboard) != original_count {
            return Err(ReviewReason::ClipboardChanged);
        }
        let uuid: Retained<AnyObject> = unsafe { msg_send![class!(NSUUID), UUID] };
        let marker: Retained<NSString> = unsafe { msg_send![&uuid, UUIDString] };
        let marker = marker.to_string();
        let provider = TextProvider::alloc().set_ivars(TextIvars {
            text: text.into(),
            provided: AtomicBool::new(false),
        });
        let provider: Retained<TextProvider> = unsafe { msg_send![super(provider), init] };
        let item: Retained<AnyObject> = unsafe { msg_send![class!(NSPasteboardItem), new] };
        let kind = NSString::from_str(TEXT);
        let kinds = unsafe { array(&[kind.as_ref()]) };
        let lazy: Bool =
            unsafe { msg_send![&item, setDataProvider: &*provider, forTypes: &*kinds] };
        let marked: Bool = unsafe {
            msg_send![&item, setString: &*NSString::from_str(&marker), forType: &*NSString::from_str(MARKER)]
        };
        if !lazy.as_bool() || !marked.as_bool() {
            return Err(ReviewReason::ClipboardUnavailable);
        }
        validate()?;
        if cancellation.is_cancelled() {
            return Err(ReviewReason::Cancelled);
        }
        if count(&pasteboard) != original_count {
            return Err(ReviewReason::ClipboardChanged);
        }
        let cleared: isize = unsafe { msg_send![&pasteboard, clearContents] };
        if !write(&pasteboard, &[item]) {
            let failed_count = count(&pasteboard);
            if failed_count == cleared
                || (string(&pasteboard, MARKER).as_deref() == Some(&marker)
                    && count(&pasteboard) == failed_count)
            {
                let _: isize = unsafe { msg_send![&pasteboard, clearContents] };
                write(&pasteboard, &saved);
            }
            return Err(ReviewReason::ClipboardUnavailable);
        }
        let owned_count = count(&pasteboard);
        let transaction = Self {
            pasteboard,
            saved,
            provider,
            marker,
            owned_count,
            cancellation: cancellation.clone(),
            started: Instant::now(),
            wait: PasteWait::default(),
            finished: false,
        };
        if !transaction.owns() {
            return Err(ReviewReason::ClipboardChanged);
        }
        Ok(transaction)
    }

    fn owns(&self) -> bool {
        count(&self.pasteboard) == self.owned_count
            && string(&self.pasteboard, MARKER).as_deref() == Some(&self.marker)
            && count(&self.pasteboard) == self.owned_count
    }

    fn restore(&mut self) {
        if !self.finished && self.owns() {
            let _: isize = unsafe { msg_send![&self.pasteboard, clearContents] };
            write(&self.pasteboard, &self.saved);
        }
        self.finished = true;
    }

    pub(crate) fn poll(&mut self) -> Option<DeliveryOutcome> {
        if self.finished {
            return None;
        }
        let owns = self.owns();
        let supplied = self.provider.ivars().provided.load(Ordering::Acquire);
        if self.wait.finished(
            self.started.elapsed(),
            supplied,
            owns,
            self.cancellation.is_cancelled(),
        ) {
            self.restore();
            // A read (possibly by a clipboard manager) cannot verify insertion.
            Some(DeliveryOutcome::InsertionRequested)
        } else {
            None
        }
    }
}

impl Drop for PasteTransaction {
    fn drop(&mut self) {
        self.restore();
    }
}

pub(crate) fn check_adapter() -> Result<(), &'static str> {
    let board: Option<Retained<AnyObject>> =
        unsafe { msg_send![class!(NSPasteboard), pasteboardWithUniqueName] };
    let board = board.ok_or("Named pasteboard is unavailable.")?;
    let check = || -> Result<(), &'static str> {
        let original = "Synthetic original clipboard";
        let rich_representation = r"{\rtf1\ansi Synthetic rich representation}";
        let _: isize = unsafe { msg_send![&board, clearContents] };
        let rich: Retained<AnyObject> = unsafe { msg_send![class!(NSPasteboardItem), new] };
        let _: Bool = unsafe {
            msg_send![&rich, setString: &*NSString::from_str(original), forType: &*NSString::from_str(TEXT)]
        };
        let _: Bool = unsafe {
            msg_send![&rich, setString: &*NSString::from_str(rich_representation), forType: &*NSString::from_str("public.rtf")]
        };
        if !write(&board, &[rich]) {
            return Err("Preparing rich fixture failed.");
        }
        let mut transaction = PasteTransaction::stage(
            board.clone(),
            "Synthetic dictated words",
            &DeliveryCancellation::default(),
            || Ok(()),
        )
        .map_err(|_| "Could not stage the isolated clipboard transaction.")?;
        if !transaction.owns()
            || transaction
                .provider
                .ivars()
                .provided
                .load(Ordering::Acquire)
        {
            return Err("Marker-only ownership reads counted as text consumption.");
        }
        if string(&board, TEXT).as_deref() != Some("Synthetic dictated words")
            || !transaction
                .provider
                .ivars()
                .provided
                .load(Ordering::Acquire)
        {
            return Err("Lazy text was not supplied.");
        }
        transaction.started = Instant::now() - Duration::from_secs(3);
        if transaction.poll() != Some(DeliveryOutcome::InsertionRequested)
            || string(&board, TEXT).as_deref() != Some(original)
            || string(&board, "public.rtf").as_deref() != Some(rich_representation)
        {
            return Err("Rich clipboard restoration failed.");
        }
        drop(transaction);
        let transaction = PasteTransaction::stage(
            board.clone(),
            "Synthetic second result",
            &DeliveryCancellation::default(),
            || Ok(()),
        )
        .map_err(|_| "Could not stage the isolated clipboard transaction.")?;
        let _: isize = unsafe { msg_send![&board, clearContents] };
        let _: Bool = unsafe {
            msg_send![&board, setString: &*NSString::from_str("Newer user copy"), forType: &*NSString::from_str(TEXT)]
        };
        drop(transaction);
        if string(&board, TEXT).as_deref() != Some("Newer user copy") {
            return Err("A newer copy was overwritten.");
        }
        let cancelled = DeliveryCancellation::default();
        cancelled.cancel();
        if PasteTransaction::stage(board.clone(), "Cancelled result", &cancelled, || Ok(())).is_ok()
            || string(&board, TEXT).as_deref() != Some("Newer user copy")
        {
            return Err("Cancelled preparation changed the clipboard.");
        }
        let cancellation = DeliveryCancellation::default();
        let mut transaction = PasteTransaction::stage(
            board.clone(),
            "Cancelled after preparation",
            &cancellation,
            || Ok(()),
        )
        .map_err(|_| "Could not stage the isolated clipboard transaction.")?;
        cancellation.cancel();
        if transaction.poll() != Some(DeliveryOutcome::InsertionRequested)
            || string(&board, TEXT).as_deref() != Some("Newer user copy")
        {
            return Err("Cancellation did not settle and restore ownership.");
        }
        drop(transaction);
        let large = vec![0u8; MAX_BYTES + 1];
        let data: Retained<AnyObject> = unsafe {
            msg_send![class!(NSData), dataWithBytes: large.as_ptr().cast::<c_void>(), length: large.len()]
        };
        let _: isize = unsafe { msg_send![&board, clearContents] };
        let _: Bool = unsafe {
            msg_send![&board, setData: &*data, forType: &*NSString::from_str("public.data")]
        };
        let original_count = count(&board);
        if !matches!(
            PasteTransaction::stage(
                board.clone(),
                "Oversize blocked",
                &DeliveryCancellation::default(),
                || Ok(())
            ),
            Err(ReviewReason::ClipboardUnavailable)
        ) || count(&board) != original_count
        {
            return Err("Oversized snapshot was not refused without mutation.");
        }
        let _: isize = unsafe { msg_send![&board, clearContents] };
        let _: Bool = unsafe {
            msg_send![&board, setString: &*NSString::from_str("Unmaterialized file promise"), forType: &*NSString::from_str("com.apple.filepromise")]
        };
        let original_count = count(&board);
        if !matches!(
            PasteTransaction::stage(
                board.clone(),
                "Promise blocked",
                &DeliveryCancellation::default(),
                || Ok(())
            ),
            Err(ReviewReason::ClipboardUnavailable)
        ) || count(&board) != original_count
        {
            return Err("File-promise snapshot was not refused without mutation.");
        }
        Ok(())
    };
    let result = check();
    let _: () = unsafe { msg_send![&board, releaseGlobally] };
    result
}
