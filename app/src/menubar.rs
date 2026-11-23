// The Mac has no Live Activities, a menu bar item shows the running timer instead.
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject};
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSApplication, NSCellImagePosition, NSFont, NSImage, NSStatusBar, NSStatusItem,
    NSVariableStatusItemLength,
};
use objc2_foundation::NSString;
use std::cell::RefCell;

define_class!(
    // Target of the item's clicks
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "PacelessMenuBarOpener"]
    struct Opener;

    impl Opener {
        /// Brings the app with its windows to the front
        #[unsafe(method(open:))]
        fn open(&self, _sender: Option<&AnyObject>) {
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

impl Opener {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        unsafe { msg_send![Self::alloc(mtm), init] }
    }
}

/// Menu bar item of the running timer, only there while a task is worked on
#[derive(Default)]
pub struct MenuBar {
    item: RefCell<Option<(Retained<NSStatusItem>, Retained<Opener>)>>,
}

impl MenuBar {
    /// Shows the item for the task worked on, or removes it without one
    pub fn task(&self, title: Option<&str>) {
        let mut item = self.item.borrow_mut();
        let Some(title) = title else {
            if let Some((item, _)) = item.take() {
                NSStatusBar::systemStatusBar().removeStatusItem(&item);
            }
            return;
        };

        let mtm = MainThreadMarker::new().expect("Menu bar is used off the main thread");
        let (item, _) = item.get_or_insert_with(|| {
            let item =
                NSStatusBar::systemStatusBar().statusItemWithLength(NSVariableStatusItemLength);
            let opener = Opener::new(mtm);
            let button = item.button(mtm).expect("Status item has no button");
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
            unsafe {
                button.setTarget(Some(&opener));
                button.setAction(Some(sel!(open:)));
            }
            (item, opener)
        });
        if let Some(button) = item.button(mtm) {
            button.setToolTip(Some(&NSString::from_str(title)));
        }
    }

    /// Shows `clock` while the item is there
    pub fn clock(&self, clock: &str) {
        let mtm = MainThreadMarker::new().expect("Menu bar is used off the main thread");
        if let Some((item, _)) = self.item.borrow().as_ref()
            && let Some(button) = item.button(mtm)
        {
            button.setTitle(&NSString::from_str(&format!(" {clock}")));
        }
    }
}
