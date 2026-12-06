use super::Delegate;
use objc2::rc::{Allocated, Retained};
use objc2::runtime::AnyObject;
use objc2::{class, msg_send, sel};
use objc2_foundation::NSString;

unsafe fn item(
    menu: &AnyObject,
    delegate: Option<&Delegate>,
    title: &str,
    action: objc2::runtime::Sel,
    key: &str,
    tag: isize,
) -> Retained<AnyObject> {
    let item: Allocated<AnyObject> = msg_send![class!(NSMenuItem), alloc];
    let item: Retained<AnyObject> = msg_send![item, initWithTitle: &*NSString::from_str(title), action: action, keyEquivalent: &*NSString::from_str(key)];
    if let Some(delegate) = delegate {
        let _: () = msg_send![&item, setTarget: delegate];
    }
    let _: () = msg_send![&item, setTag: tag];
    let _: () = msg_send![menu, addItem: &*item];
    item
}

pub(super) unsafe fn action_menu(delegate: &Delegate) -> Retained<AnyObject> {
    let menu: Retained<AnyObject> = msg_send![class!(NSMenu), new];
    for (title, tag) in [
        ("Open Wisper Rust", 1),
        ("Review", 2),
        ("Settings…", 3),
        ("Record / Stop", 4),
        ("Cancel", 5),
        ("Quit Open Wisper Rust", 9),
    ] {
        item(
            &menu,
            Some(delegate),
            title,
            sel!(action:),
            if tag == 9 { "q" } else { "" },
            tag,
        );
    }
    menu
}

pub(super) unsafe fn make_menu(delegate: &Delegate) -> Retained<AnyObject> {
    let menu: Retained<AnyObject> = msg_send![class!(NSMenu), new];
    let application_item = item(&menu, None, "Open Wisper Rust", sel!(action:), "", 0);
    let submenu = action_menu(delegate);
    let _: () = msg_send![&application_item, setSubmenu: &*submenu];
    let edit_item = item(&menu, None, "Edit", sel!(action:), "", 0);
    let edit_menu: Retained<AnyObject> = msg_send![class!(NSMenu), new];
    for (title, selector, key) in [
        ("Undo", sel!(undo:), "z"),
        ("Cut", sel!(cut:), "x"),
        ("Copy", sel!(copy:), "c"),
        ("Paste", sel!(paste:), "v"),
        ("Select All", sel!(selectAll:), "a"),
    ] {
        item(&edit_menu, None, title, selector, key, 0);
    }
    let _: () = msg_send![&edit_item, setSubmenu: &*edit_menu];
    menu
}
