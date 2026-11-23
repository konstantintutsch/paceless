// The Mac has no Live Activities, a menu bar item shows the running timer instead.
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, Sel};
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSApplication, NSCellImagePosition, NSFont, NSImage, NSMenu, NSMenuItem, NSStatusBar,
    NSStatusItem, NSVariableStatusItemLength,
};
use objc2_foundation::NSString;
use slint::SharedString;
use std::cell::RefCell;
use std::ffi::CStr;
use std::rc::Rc;
use std::time::Duration;

use crate::app::{self, App};

define_class!(
    // Target of the items of the menu
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "PacelessMenuBarActions"]
    struct Actions;

    impl Actions {
        /// Pauses working on the task
        #[unsafe(method(pause:))]
        fn pause(&self, _sender: Option<&AnyObject>) {
            later(|app| app.toggle());
        }

        /// Completes the task
        #[unsafe(method(done:))]
        fn done(&self, _sender: Option<&AnyObject>) {
            later(|app| app.done());
        }

        /// Brings the app with its windows to the front
        #[unsafe(method(show:))]
        fn show(&self, _sender: Option<&AnyObject>) {
            let app = NSApplication::sharedApplication(self.mtm());
            // activate() needs macOS 14
            #[allow(deprecated)]
            app.activateIgnoringOtherApps(true);
            for window in app.windows() {
                window.deminiaturize(None);
                window.makeKeyAndOrderFront(None);
            }
        }
    }
);

impl Actions {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        unsafe { msg_send![Self::alloc(mtm), init] }
    }
}

/// Runs `f` with the app once AppKit is done with the menu, which the change may remove
fn later(f: fn(&Rc<App>)) {
    slint::Timer::single_shot(Duration::ZERO, move || app::with(f));
}

/// Actions of the menu, in its order
const SELECTORS: [&CStr; 3] = [c"pause:", c"done:", c"show:"];

/// Menu bar item of the running timer, only there while a task is worked on
#[derive(Default)]
pub struct MenuBar {
    item: RefCell<Option<Item>>,
}

struct Item {
    status: Retained<NSStatusItem>,
    entries: Vec<Retained<NSMenuItem>>,
    _actions: Retained<Actions>,
}

impl MenuBar {
    /// Shows the item for the task worked on, or removes it without one. `labels` name the
    /// items of its menu, in the order of `SELECTORS`.
    pub fn task(&self, title: Option<&str>, labels: &[SharedString]) {
        let mut item = self.item.borrow_mut();
        let Some(title) = title else {
            if let Some(item) = item.take() {
                NSStatusBar::systemStatusBar().removeStatusItem(&item.status);
            }
            return;
        };

        let mtm = MainThreadMarker::new().expect("Menu bar is used off the main thread");
        let item = item.get_or_insert_with(|| {
            let status =
                NSStatusBar::systemStatusBar().statusItemWithLength(NSVariableStatusItemLength);
            let actions = Actions::new(mtm);
            let menu = NSMenu::new(mtm);
            let entries: Vec<_> = SELECTORS
                .iter()
                .map(|selector| {
                    let entry = unsafe {
                        NSMenuItem::initWithTitle_action_keyEquivalent(
                            NSMenuItem::alloc(mtm),
                            &NSString::new(),
                            Some(Sel::register(selector)),
                            &NSString::new(),
                        )
                    };
                    unsafe { entry.setTarget(Some(&actions)) };
                    entry
                })
                .collect();
            // showing the app is set apart from the timer
            menu.addItem(&entries[0]);
            menu.addItem(&entries[1]);
            menu.addItem(&NSMenuItem::separatorItem(mtm));
            menu.addItem(&entries[2]);
            status.setMenu(Some(&menu));

            let button = status.button(mtm).expect("Status item has no button");
            let size = NSFont::menuBarFontOfSize(0.).pointSize();
            button.setFont(Some(&NSFont::monospacedDigitSystemFontOfSize_weight(
                size, 0.,
            )));
            if let Some(image) = NSImage::imageWithSystemSymbolName_accessibilityDescription(
                &NSString::from_str("timer"),
                None,
            ) {
                image.setTemplate(true);
                button.setImage(Some(&image));
                button.setImagePosition(NSCellImagePosition::ImageLeading);
            }
            Item {
                status,
                entries,
                _actions: actions,
            }
        });
        if let Some(button) = item.status.button(mtm) {
            button.setToolTip(Some(&NSString::from_str(title)));
        }
        for (entry, label) in item.entries.iter().zip(labels) {
            entry.setTitle(&NSString::from_str(label));
        }
    }

    /// Shows `clock` while the item is there
    pub fn clock(&self, clock: &str) {
        let mtm = MainThreadMarker::new().expect("Menu bar is used off the main thread");
        if let Some(item) = self.item.borrow().as_ref()
            && let Some(button) = item.status.button(mtm)
        {
            button.setTitle(&NSString::from_str(&format!(" {clock}")));
        }
    }
}
