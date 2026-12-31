//! Interaction tests for the milestone 3 widget set.

use vide_core::Role;
use vide_core::prelude::*;
use vide_test::TestUi;
use vide_widgets::{
    TextFieldExt, checkbox, dialog, dropdown, radio_group, slider, switch, tabs, text, text_field,
};

#[test]
fn checkbox_switch_and_radio_update_state() {
    let mut ui = TestUi::new(|cx| {
        let wifi = cx.signal(false);
        let mute = cx.signal(false);
        let theme = cx.signal("Dark");
        column()
            .gap(8)
            .child(checkbox("Wi-Fi", wifi))
            .child(switch("Mute", mute))
            .child(radio_group(theme, ["Light", "Dark"]))
    });
    ui.click("Wi-Fi");
    assert_eq!(ui.get("Wi-Fi").accessibility.checked, Some(true));
    ui.click("Mute");
    assert_eq!(ui.get("Mute").accessibility.checked, Some(true));
    ui.click("Light");
    assert_eq!(ui.get("Light").accessibility.selected, Some(true));
}

#[test]
fn text_field_accepts_typed_text() {
    let mut ui = TestUi::new(|cx| {
        let name = cx.signal(String::new());
        text_field(name).placeholder("Name").label("Name")
    });
    ui.click("Name");
    ui.type_text("Ada");
    assert_eq!(ui.get("Name").accessibility.value.as_deref(), Some("Ada"));
}

#[test]
fn slider_moves_with_the_keyboard() {
    let mut ui = TestUi::new(|cx| {
        let volume = cx.signal(0.5);
        slider(volume).label("Volume")
    });
    ui.click("Volume");
    ui.key(vide_core::Key::Right);
    assert!(ui.get("Volume").accessibility.numeric_value.unwrap() > 0.5);
}

#[test]
fn tabs_switch_panels() {
    let mut ui = TestUi::new(|cx| {
        let selected = cx.signal(0usize);
        tabs(
            selected,
            [
                vide_widgets::tab("General", |_| text("General settings")),
                vide_widgets::tab("About", |_| text("About this app")),
            ],
        )
    });
    ui.click("About");
    assert!(ui.exists("About this app"));
}

#[test]
fn dropdown_and_dialog_open() {
    let mut ui = TestUi::new(|cx| {
        let theme = cx.signal("Dark");
        let open = cx.signal(false);
        column()
            .child(dropdown(theme, ["Light", "Dark"]))
            .child(vide_widgets::button("About").on_click(move |_| open.set(true)))
            .child(dialog(open, "About Vide", |_| text("A settings dialog")))
    });
    ui.click("Dark");
    let light = ui.by_role(Role::MenuItem, "Light");
    ui.click_on(&light);
    assert!(ui.exists("Light"));
    ui.click("About");
    assert!(ui.exists("About Vide"));
    ui.click("Close");
    assert!(!ui.exists("About Vide"));
}

#[allow(dead_code)]
fn _role() {
    let _ = Role::Dialog;
}
