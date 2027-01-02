//! Tests for the optional line accent of a theme.

use vide_core::prelude::*;
use vide_core::{AnyElement, Cx, Theme};
use vide_scene::{Brush, Color, DrawCommand};
use vide_test::TestUi;
use vide_widgets::{
    ButtonExt, TableColumn, TreeNode, button, checkbox, progress, radio, slider, split_pane,
    switch, tab, table, tabs, text, text_field, tree_view,
};

const FILL: Color = Color::hex(0xFFCB00);
const INK: Color = Color::hex(0x1B1B1B);
const LINE: Color = Color::hex(0xA78401);

fn theme(line: Option<Color>) -> Theme {
    let mut t = Theme::light();
    t.colors.background = Color::hex(0xFFFFFF);
    t.colors.surface = Color::hex(0xF9FAFA);
    t.colors.accent = FILL;
    t.colors.on_accent = INK;
    t.colors.focus = Color::hex(0x0000FF);
    t.colors.selection = Color::TRANSPARENT;
    t.colors.line_accent = line;
    t
}

fn mount(theme: Theme, build: impl FnOnce(Cx) -> AnyElement) -> TestUi {
    TestUi::new(|cx| {
        cx.set_theme(theme);
        column().fill().child(build(cx))
    })
}

/// Fill and border colors drawn.
fn colors(ui: &mut TestUi) -> Vec<Color> {
    let mut out = Vec::new();
    for c in ui.display_list().commands() {
        if let DrawCommand::Quad(q) = c {
            if let Brush::Solid(c) = q.fill {
                out.push(c);
            }
            out.extend(q.border.map(|b| b.color));
        }
    }
    out
}

type Case = (&'static str, fn(Cx) -> AnyElement, f32);

fn indicators() -> Vec<Case> {
    vec![
        ("progress", |_| progress(0.5).into_element(), 1.0),
        ("slider", |cx| slider(cx.signal(0.5)).into_element(), 1.0),
        (
            "switch",
            |cx| switch("On", cx.signal(true)).into_element(),
            1.0,
        ),
        (
            "radio",
            |cx| radio("One", cx.signal(true)).into_element(),
            1.0,
        ),
        (
            "checkbox",
            |cx| checkbox("One", cx.signal(true)).into_element(),
            1.0,
        ),
        (
            "field",
            |cx| {
                text_field(cx.signal(String::new()))
                    .autofocus()
                    .into_element()
            },
            1.0,
        ),
        (
            "table",
            |cx| {
                let rows = cx.signal(vec![vec!["a".to_owned()]]);
                table(rows, vec![TableColumn::new("A")], cx.signal(Some(0)))
            },
            0.18,
        ),
        (
            "tree",
            |cx| {
                let selected = cx.signal(Some("a".to_owned()));
                tree_view(vec![TreeNode::new("a", "A")], selected)
            },
            0.18,
        ),
    ]
}

#[test]
fn indicators_use_the_line_accent_or_fall_back() {
    for (name, build, alpha) in indicators() {
        let drawn = colors(&mut mount(theme(Some(LINE)), build));
        assert!(drawn.contains(&LINE.with_alpha(alpha)), "{name}");
        assert!(!drawn.contains(&FILL.with_alpha(alpha)), "{name}");

        let drawn = colors(&mut mount(theme(None), build));
        assert!(drawn.contains(&FILL.with_alpha(alpha)), "{name}");
    }
}

#[test]
fn hovered_splitter_uses_the_line_accent() {
    let mut ui = mount(theme(Some(LINE)), |cx| {
        split_pane(cx.signal(0.5), text("a"), text("b"))
    });
    ui.hover("Resize");
    assert!(colors(&mut ui).contains(&LINE));
}

#[test]
fn filled_buttons_keep_the_main_accent() {
    let mut ui = mount(theme(Some(LINE)), |_| {
        button("Save").primary().into_element()
    });
    let drawn = colors(&mut ui);
    assert!(drawn.contains(&FILL));
    assert!(!drawn.contains(&LINE));
}

#[test]
fn selected_tabs_keep_the_fill_and_outline_with_the_line_accent() {
    let mut ui = mount(theme(Some(LINE)), |cx| {
        tabs(cx.signal(0), [tab("One", |_| text("Body"))])
    });
    let outlined = ui.display_list().commands().iter().any(|c| {
        matches!(c, DrawCommand::Quad(q)
            if q.fill == Brush::Solid(FILL) && q.border.is_some_and(|b| b.color == LINE))
    });
    assert!(outlined);
}

#[test]
fn check_mark_stays_visible_on_the_line_accent() {
    let check = |t: Theme| {
        colors(&mut mount(t, |cx| {
            checkbox("One", cx.signal(true)).into_element()
        }))
    };
    assert!(check(theme(Some(LINE))).contains(&INK));
    let dark = check(theme(Some(Color::hex(0x202020))));
    assert!(!dark.contains(&INK));
    assert!(dark.contains(&theme(None).colors.surface));
}

#[test]
fn built_in_themes_have_no_line_accent() {
    for t in [
        Theme::dark(),
        Theme::light(),
        Theme::oled(),
        Theme::windows_7(),
        Theme::windows_xp(),
        Theme::pixel(),
    ] {
        assert_eq!(t.colors.line_accent, None);
        assert_eq!(t.colors.indicator(), t.colors.accent);
    }
}
