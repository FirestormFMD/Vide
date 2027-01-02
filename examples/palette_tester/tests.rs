//! Tests for the palette tester example.

#[allow(dead_code)]
#[path = "../palette_tester.rs"]
mod palette_tester;

use std::cell::RefCell;

use palette_tester::model::{self, Choices, Token};
use vide::prelude::*;
use vide::test::TestUi;
use vide_scene::{Brush, DrawCommand};
use vide_test::{ScreenshotHarness, Tolerance, assert_matches_reference};

fn open() -> TestUi {
    vide::test::window(&palette_tester::options(), palette_tester::tester)
}

fn hex_field(ui: &mut TestUi) -> String {
    ui.get("Hex color").accessibility.value.unwrap()
}

fn enter(ui: &mut TestUi, value: &str) {
    ui.click("Hex color");
    ui.shortcut(Shortcut::primary('a'));
    ui.type_text(value);
}

fn select(ui: &mut TestUi, token: &str) {
    let row = ui.by_id(&format!("token-{token}"));
    ui.click_on(&row);
}

fn paints(ui: &mut TestUi, color: Color) -> bool {
    ui.display_list()
        .commands()
        .iter()
        .any(|c| matches!(c, DrawCommand::Quad(q) if q.fill == Brush::Solid(color)))
}

#[test]
fn hex_round_trips() {
    for s in ["#000000", "#1F5FBF", "#1F5FBF80"] {
        assert_eq!(model::to_hex(model::parse_hex(s).unwrap()), s);
    }
    assert_eq!(model::parse_hex(" fa0 "), Some(Color::hex(0xFFAA00)));
    for bad in ["", "#", "#12", "#GGGGGG", "+12345", "#ééé"] {
        assert_eq!(model::parse_hex(bad), None, "{bad}");
    }
    for hex in [0x1F5FBF, 0xF47C7C, 0x4CC38A, 0x808080] {
        let c = Color::hex(hex);
        assert_eq!(
            model::to_hex(model::from_hsv(model::to_hsv(c), 1.0)),
            model::to_hex(c)
        );
    }
}

#[test]
fn contrast_matches_wcag() {
    assert!((model::contrast(Color::BLACK, Color::WHITE) - 21.0).abs() < 0.01);
    assert!((model::contrast(Color::hex(0x777777), Color::WHITE) - 4.48).abs() < 0.01);
    assert!((model::contrast(Color::TRANSPARENT, Color::WHITE) - 1.0).abs() < 0.01);
}

#[test]
fn default_palettes_pass_every_check() {
    assert_eq!(Token::main().len(), 8);
    assert_eq!(Token::charts().len(), 5);
    assert_eq!(Token::derived().len(), 19);
    assert!(Token::LineAccent.optional());
    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        let failed: Vec<_> = Choices::defaults(scheme)
            .resolve()
            .checks()
            .into_iter()
            .filter(|c| !c.passes())
            .collect();
        assert!(failed.is_empty(), "{scheme:?}: {failed:?}");
    }
}

#[test]
fn derived_colors_follow_unless_overridden() {
    let mut c = Choices::defaults(ColorScheme::Dark);
    let before = c.resolve();
    c.set(Token::Caret, Color::hex(0xFF0000));
    c.set(Token::Text, Color::hex(0xFFFFEE));
    c.set(Token::Accent, Color::hex(0xFF9900));
    let after = c.resolve();
    assert_ne!(before[Token::Focus], after[Token::Focus]);
    assert_eq!(after[Token::Caret], Color::hex(0xFF0000));
    c.clear(Token::Caret);
    c.clear(Token::Text);
    assert_eq!(c.resolve()[Token::Caret], Color::hex(0xFFFFEE));
}

#[test]
fn semantic_colors_derive_from_their_sources() {
    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        let mut c = Choices::defaults(scheme);
        c.set(Token::Loss, Color::hex(0xD04050));
        c.set(Token::Gain, Color::hex(0x30A060));
        c.set(Token::Accent, Color::hex(0x8060E0));
        c.set(Token::OnAccent, Color::hex(0xFAFAFA));
        c.set(Token::Muted, Color::hex(0x909090));
        let p = c.resolve();
        assert_eq!(p[Token::Problem], p[Token::Loss]);
        assert_eq!(p[Token::Danger], p[Token::Loss]);
        assert_eq!(p[Token::Success], p[Token::Gain]);
        assert_eq!(p[Token::ItemMark], p[Token::Accent]);
        assert_eq!(p[Token::ItemMarkText], p[Token::OnAccent]);
        assert_eq!(p[Token::UnknownItem], p[Token::Muted]);
    }
}

#[test]
fn editor_explains_semantic_colors() {
    let mut ui = open();
    assert!(ui.exists("! Overdue") && ui.exists("Sign-in failed."));
    assert!(ui.exists("× Wipe savings data"));
    select(&mut ui, "warning");
    assert!(ui.exists("Needs attention, such as something overdue."));
    ui.click("Derived");
    select(&mut ui, "muted");
    ui.scroll((0.0, 600.0));
    select(&mut ui, "danger");
    assert!(ui.exists("Irreversible actions, such as wiping data. From loss."));
}

#[test]
fn line_accent_follows_accent_until_set() {
    let mut c = Choices::defaults(ColorScheme::Light);
    c.set(Token::Accent, Color::hex(0xFFCB00));
    assert_eq!(c.resolve()[Token::LineAccent], Color::hex(0xFFCB00));
    c.set(Token::LineAccent, Color::hex(0xA78401));
    let colors = c.resolve().theme().colors;
    assert_eq!(colors.accent, Color::hex(0xFFCB00));
    assert_eq!(colors.indicator(), Color::hex(0xA78401));

    let mut ui = open();
    select(&mut ui, "line-accent");
    enter(&mut ui, "#AB12CD");
    assert!(paints(&mut ui, Color::hex(0xAB12CD)));
    assert!(ui.exists("Use auto"));
}

#[test]
fn export_holds_both_palettes() {
    let json = model::export(
        &Choices::defaults(ColorScheme::Light),
        &Choices::defaults(ColorScheme::Dark),
    );
    assert!(json.contains("\"light\"") && json.contains("\"dark\""));
    for t in Token::ALL {
        assert_eq!(json.matches(&format!("\"{}\": \"#", t.name())).count(), 2);
    }
}

#[test]
fn edits_apply_live_per_scheme_and_reset() {
    let mut ui = open();
    let start = hex_field(&mut ui);
    enter(&mut ui, "#AB12CD");
    assert!(paints(&mut ui, Color::hex(0xAB12CD)));

    ui.click("Light");
    assert!(!paints(&mut ui, Color::hex(0xAB12CD)));
    ui.click("Dark");
    assert_eq!(hex_field(&mut ui), "#AB12CD");

    ui.click("Reset dark");
    assert_eq!(hex_field(&mut ui), start);
    assert!(ui.exists("Dark palette reset."));
}

#[test]
fn invalid_hex_is_flagged_and_ignored() {
    let mut ui = open();
    let start = hex_field(&mut ui);
    enter(&mut ui, "nope");
    assert!(ui.exists("× Enter a hex color such as #1F5FBF or #1F5FBF80."));
    ui.click("Dark");
    assert_eq!(hex_field(&mut ui), start);
}

#[test]
fn unreadable_colors_fail_checks_and_leave_the_panel_alone() {
    let mut ui = open();
    assert!(ui.exists("✓ All contrast checks pass"));
    select(&mut ui, "text");
    enter(&mut ui, "#1A2129");
    assert!(
        ui.labels(Role::Label)
            .iter()
            .any(|l| l.ends_with("contrast checks fail"))
    );
    assert_eq!(ui.ui().theme(), Theme::dark());
    ui.click("Contrast");
    assert!(
        ui.labels(Role::Label)
            .iter()
            .any(|l| l == "text on surface")
    );
    ui.click("Reset dark");
    assert!(ui.exists("✓ All contrast checks pass"));
}

#[test]
fn derived_override_can_be_cleared() {
    let mut ui = open();
    ui.click("Derived");
    select(&mut ui, "muted");
    let auto = hex_field(&mut ui);
    assert!(!ui.exists("Use auto"));
    enter(&mut ui, "#CCCCCC");
    ui.click("Use auto");
    assert_eq!(hex_field(&mut ui), auto);
}

#[test]
fn picker_and_copy_work() {
    let saved = RefCell::new(None);
    let mut ui = vide::test::window(&palette_tester::options(), |cx| {
        *saved.borrow_mut() = Some(cx.clone());
        palette_tester::tester(cx)
    });
    let start = hex_field(&mut ui);
    ui.click("Hue");
    let picked = hex_field(&mut ui);
    assert_ne!(picked, start);
    ui.click("Copy JSON");
    let copied = saved.borrow().as_ref().unwrap().clipboard_text().unwrap();
    assert!(copied.contains(&format!("\"accent\": \"{picked}\"")));
    ui.click("JSON");
    assert_eq!(ui.get("Palette JSON").accessibility.value.unwrap(), copied);
}

#[test]
fn screenshot_matches() {
    let Some(harness) = ScreenshotHarness::new_or_skip() else {
        return;
    };
    let mut ui = open();
    let image = ui.screenshot(&harness).unwrap();
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../docs/book/src/images/palette_tester.png"
    );
    assert_matches_reference(&image, path, Tolerance::default());
    harness.finish();
}
