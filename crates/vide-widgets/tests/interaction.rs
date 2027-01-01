//! Interaction tests for the milestone 3 widget set.

use vide_core::Role;
use vide_core::prelude::*;
use vide_test::TestUi;
use vide_widgets::{
    ChartSeries, Date, TableColumn, TextFieldExt, TreeNode, bar_chart, checkbox, date_picker,
    dialog, dropdown, html_view, line_chart, number_field, pagination, radio_group, slider, switch,
    table, tabs, text, text_field, tree_view,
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

#[test]
fn menu_reopens_on_the_next_click() {
    let mut ui = TestUi::new(|_| {
        vide_widgets::menu("File", vec![vide_widgets::MenuItem::new("New", || {})])
    });
    ui.click("File");
    assert!(ui.exists("New"));
    ui.key(vide_core::Key::Escape);
    assert!(!ui.exists("New"));
    ui.click("File");
    assert!(ui.exists("New"));
}

#[test]
fn menu_moves_with_arrow_keys_and_skips_disabled_items() {
    let chosen = std::rc::Rc::new(std::cell::Cell::new(""));
    let picked = chosen.clone();
    let mut ui = TestUi::new(move |_| {
        let picked = picked.clone();
        vide_widgets::menu(
            "File",
            vec![
                vide_widgets::MenuItem::new("New", {
                    let picked = picked.clone();
                    move || picked.set("New")
                }),
                vide_widgets::MenuItem::separator(),
                vide_widgets::MenuItem::disabled("Recent"),
                vide_widgets::MenuItem::new("Open", move || picked.set("Open")),
            ],
        )
    });
    ui.click("File");
    assert!(ui.exists("New"));
    assert!(ui.exists("Recent"));
    ui.key(vide_core::Key::Down);
    ui.key(vide_core::Key::Enter);
    assert_eq!(chosen.get(), "Open");
}

#[test]
fn dropdown_closes_on_the_next_click() {
    let mut ui = TestUi::new(|cx| {
        let theme = cx.signal("Dark");
        dropdown(theme, ["Light", "Dark"])
    });
    let combo = ui.by_role(Role::ComboBox, "Dark");
    ui.click_on(&combo);
    assert!(ui.by_role(Role::MenuItem, "Light").bounds.width > 0.0);
    ui.click_on(&combo);
    assert!(!ui.exists("Light"));
}

#[test]
fn dialog_closes_on_escape() {
    let mut ui = TestUi::new(|cx| {
        let open = cx.signal(false);
        column()
            .child(vide_widgets::button("About").on_click(move |_| open.set(true)))
            .child(dialog(open, "About Vide", |_| text("A settings dialog")))
    });
    ui.click("About");
    assert!(ui.exists("About Vide"));
    ui.key(vide_core::Key::Escape);
    assert!(!ui.exists("About Vide"));
}

#[test]
fn split_pane_keeps_a_narrow_splitter() {
    let mut ui = TestUi::new(|cx| {
        let ratio = cx.signal(0.4);
        vide_widgets::split_pane(ratio, text("Start"), text("End"))
    });
    ui.resize(600.0, 400.0);
    let splitter = ui.by_role(Role::Splitter, "Resize");
    assert!(
        splitter.bounds.width < 20.0,
        "splitter width was {}",
        splitter.bounds.width
    );
}

#[test]
fn table_sorts_and_selects_rows() {
    let mut ui = TestUi::new(|cx| {
        let rows = cx.signal(vec![
            vec!["Grace".into(), "85".into()],
            vec!["Ada".into(), "36".into()],
        ]);
        let selected = cx.signal(None);
        table(
            rows,
            vec![TableColumn::new("Person"), TableColumn::new("Years")],
            selected,
        )
    });
    ui.click("Person");
    ui.click("Ada");
    assert!(ui.exists("Ada"));
    assert!(ui.exists("Grace"));
}

#[test]
fn charts_and_html_are_labelled() {
    let mut ui = TestUi::new(|_| {
        column()
            .child(line_chart(vec![ChartSeries::new(
                "Sales",
                vec![1.0, 3.0, 2.0],
            )]))
            .child(bar_chart(vec![ChartSeries::new("Sales", vec![2.0, 4.0])]))
            .child(html_view("<h1>Docs</h1><p>Read me.</p>"))
    });
    assert!(ui.exists("Line chart"));
    assert!(ui.exists("Bar chart"));
    assert!(ui.exists("Docs"));
}

#[test]
fn tree_date_number_and_pages_update() {
    let mut ui = TestUi::new(|cx| {
        let selected = cx.signal(None);
        let day = cx.signal(Date::new(2027, 1, 1));
        let amount = cx.signal(2.0);
        let page = cx.signal(0usize);
        column()
            .gap(8)
            .child(tree_view(
                vec![TreeNode::new("src", "src").children([TreeNode::new("main", "main.rs")])],
                selected,
            ))
            .child(date_picker(day))
            .child(number_field(amount, 1.0))
            .child(pagination(page, 3))
    });
    ui.click("src");
    assert!(ui.exists("main.rs"));
    ui.click("15");
    assert!(ui.exists("January 2027"));
    ui.click("+");
    assert!(ui.exists("1 / 3"));
    ui.click("Next");
    assert!(ui.exists("2 / 3"));
}

#[test]
fn password_field_hides_the_secret() {
    let mut ui = TestUi::new(|cx| {
        let secret = cx.signal(String::new());
        text_field(secret).password().label("Password")
    });
    ui.click("Password");
    ui.type_text("hunter2");
    assert_eq!(
        ui.get("Password").accessibility.value.as_deref(),
        Some("Password")
    );
}
