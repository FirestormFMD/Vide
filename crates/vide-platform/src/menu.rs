//! Application menu bar.

/// Installs the platform application menu when the OS expects one.
///
/// On macOS this adds the standard application, Edit and Window menus so
/// Quit, Hide, Copy, Paste and Minimize work from the menu bar. Windows and
/// Linux already expose those commands through window chrome and shortcuts,
/// so this is a no-op there.
pub fn install_app_menu() {
    #[cfg(target_os = "macos")]
    macos::install();
}

#[cfg(target_os = "macos")]
mod macos {
    use objc2::runtime::Sel;
    use objc2_app_kit::{NSApplication, NSMenu, NSMenuItem};
    use objc2_foundation::{MainThreadMarker, NSString};

    pub(super) fn install() {
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        // SAFETY: `mtm` proves this is the main thread. The menu objects stay
        // alive because `NSApplication` retains the main menu.
        unsafe {
            let app = NSApplication::sharedApplication(mtm);
            if app.mainMenu().is_some() {
                return;
            }
            let menubar = NSMenu::new(mtm);
            menubar.addItem(&submenu(mtm, "Vide", app_items(mtm)));
            menubar.addItem(&submenu(mtm, "Edit", edit_items(mtm)));
            menubar.addItem(&submenu(mtm, "Window", window_items(mtm)));
            app.setMainMenu(Some(&menubar));
        }
    }

    unsafe fn item(
        mtm: MainThreadMarker,
        title: &str,
        action: Option<Sel>,
        key: &str,
    ) -> objc2::rc::Retained<NSMenuItem> {
        // SAFETY: Caller holds the main-thread marker. Empty titles are valid.
        unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                mtm.alloc::<NSMenuItem>(),
                &NSString::from_str(title),
                action,
                &NSString::from_str(key),
            )
        }
    }

    unsafe fn submenu(
        mtm: MainThreadMarker,
        title: &str,
        items: Vec<objc2::rc::Retained<NSMenuItem>>,
    ) -> objc2::rc::Retained<NSMenuItem> {
        // SAFETY: Caller holds the main-thread marker. Titles and items are
        // valid Objective-C objects owned by this function until the menu
        // retains them.
        unsafe {
            let root = NSMenuItem::new(mtm);
            root.setTitle(&NSString::from_str(title));
            let menu = NSMenu::new(mtm);
            menu.setTitle(&NSString::from_str(title));
            for item in items {
                menu.addItem(&item);
            }
            root.setSubmenu(Some(&menu));
            root
        }
    }

    unsafe fn app_items(mtm: MainThreadMarker) -> Vec<objc2::rc::Retained<NSMenuItem>> {
        // SAFETY: Caller holds the main-thread marker.
        unsafe {
            vec![
                item(mtm, "Hide", Some(objc2::sel!(hide:)), "h"),
                NSMenuItem::separatorItem(mtm),
                item(mtm, "Quit", Some(objc2::sel!(terminate:)), "q"),
            ]
        }
    }

    unsafe fn edit_items(mtm: MainThreadMarker) -> Vec<objc2::rc::Retained<NSMenuItem>> {
        // SAFETY: Caller holds the main-thread marker.
        unsafe {
            vec![
                item(mtm, "Cut", Some(objc2::sel!(cut:)), "x"),
                item(mtm, "Copy", Some(objc2::sel!(copy:)), "c"),
                item(mtm, "Paste", Some(objc2::sel!(paste:)), "v"),
                item(mtm, "Select All", Some(objc2::sel!(selectAll:)), "a"),
            ]
        }
    }

    unsafe fn window_items(mtm: MainThreadMarker) -> Vec<objc2::rc::Retained<NSMenuItem>> {
        // SAFETY: Caller holds the main-thread marker.
        unsafe {
            vec![
                item(mtm, "Minimize", Some(objc2::sel!(performMiniaturize:)), "m"),
                item(mtm, "Close", Some(objc2::sel!(performClose:)), "w"),
            ]
        }
    }
}
