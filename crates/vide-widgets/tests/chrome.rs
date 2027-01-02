//! Tests for the shadow and margin of custom window chrome.

use vide_core::prelude::*;
use vide_core::{
    Decorations, RESIZE_BORDER, RESIZE_OUTSET, ResizeEdge, WindowChrome, WindowCommand,
    WindowShadow, resize_edge,
};
use vide_scene::DrawCommand;
use vide_test::{ScreenshotHarness, TestUi, UiConfig};
use vide_widgets::{MenuItem, button, chrome_shell, dialog, menu, text, title_bar, toast};

const SIZE: Size = Size::new(640.0, 480.0);

fn chrome(shadow: Option<WindowShadow>) -> WindowChrome {
    WindowChrome {
        decorations: Decorations::Custom,
        ..WindowChrome::default()
    }
    .with_shadow(shadow)
}

fn mount<E: IntoElement>(state: WindowChrome, build: impl FnOnce(Cx) -> E) -> TestUi {
    let mut ui = TestUi::with_config(
        UiConfig {
            size: SIZE,
            decorations: Decorations::Custom,
            reduced_motion: true,
            ..UiConfig::default()
        },
        |cx| chrome_shell(build(cx)),
    );
    ui.ui().set_chrome(state);
    ui.settle();
    ui
}

fn content(cx: Cx) -> impl IntoElement {
    let clicks = cx.signal(0);
    column()
        .fill()
        .id("content")
        .child(title_bar("Notes"))
        .child(button("Add").on_click(move |_| clicks.update(|c| *c += 1)))
        .child(text(move || format!("Clicks {}", clicks.get())))
}

fn shadows(ui: &mut TestUi) -> Vec<Shadow> {
    ui.display_list()
        .commands()
        .iter()
        .filter_map(|c| match c {
            DrawCommand::Shadow(s) if s.color.to_f32()[3] > 0.0 => Some(*s),
            _ => None,
        })
        .collect()
}

#[test]
fn default_shadow_falls_down_and_right() {
    let i = WindowShadow::default().insets();
    assert!(i.bottom > i.top && i.right > i.left);
    assert_eq!(i, Insets::new(16.0, 28.0, 32.0, 20.0));
}

#[test]
fn insets_follow_offset_blur_and_spread() {
    let hard = WindowShadow::default().offset(-5.0, 7.0).blur(0.0);
    assert_eq!(hard.insets(), Insets::new(0.0, 0.0, 7.0, 5.0));
    let glow = WindowShadow::default()
        .offset(0.0, 0.0)
        .blur(10.0)
        .spread(2.0);
    assert_eq!(glow.insets(), Insets::all(17.0));
    assert_eq!(glow.opacity(0.0).insets(), Insets::default());
}

#[test]
fn extreme_values_are_bounded() {
    let max = WindowShadow::MAX_EXTENT;
    let s = WindowShadow::default()
        .offset(f32::NAN, -1e9)
        .blur(1e9)
        .spread(f32::INFINITY)
        .clamped();
    assert_eq!(s.offset, Point::new(0.0, -max));
    assert_eq!((s.blur, s.spread), (max, max));
    assert_eq!(WindowShadow::default().blur(-3.0).clamped().blur, 0.0);
}

#[test]
fn shell_draws_the_configured_shadow() {
    let color = Color::rgba(20, 40, 200, 120);
    let state = chrome(Some(WindowShadow::new(color).offset(6.0, 10.0).blur(12.0)));
    let mut ui = mount(state, content);
    let frame = state.frame(SIZE);
    assert_eq!(ui.by_id("content").bounds, frame);
    assert_eq!(ui.display_list().background(), Color::TRANSPARENT);
    let drawn = shadows(&mut ui);
    assert_eq!(drawn.len(), 1);
    assert_eq!(drawn[0].rect, frame);
    assert_eq!(drawn[0].color, color);
    assert_eq!(drawn[0].offset, Point::new(6.0, 10.0));
    assert_eq!(drawn[0].blur, 12.0);
}

#[test]
fn disabled_maximized_and_fullscreen_windows_fill_the_surface() {
    let on = chrome(Some(WindowShadow::default()));
    let mut ui = mount(on, content);
    for state in [
        chrome(None),
        WindowChrome {
            maximized: true,
            ..on
        },
        WindowChrome {
            fullscreen: true,
            ..on
        },
    ] {
        ui.ui().set_chrome(state);
        assert_eq!(
            ui.by_id("content").bounds,
            Rect::new(0.0, 0.0, 640.0, 480.0)
        );
        assert!(shadows(&mut ui).is_empty());
        assert_ne!(ui.display_list().background(), Color::TRANSPARENT);
        ui.ui().set_chrome(on);
        assert_eq!(ui.by_id("content").bounds, on.frame(SIZE));
    }
}

#[test]
fn uniform_margin_still_works() {
    let state = WindowChrome {
        shadow_margin: 8.0,
        ..chrome(None)
    };
    let mut ui = mount(state, content);
    assert_eq!(
        ui.by_id("content").bounds,
        Rect::new(8.0, 8.0, 624.0, 464.0)
    );
    assert_eq!(shadows(&mut ui).len(), 1);
}

#[test]
fn resize_edges_follow_the_frame() {
    let state = chrome(Some(WindowShadow::default()));
    let f = state.frame(SIZE);
    let c = f.center();
    let at = |x, y| state.resize_edge(SIZE, Point::new(x, y));
    assert_eq!(at(f.x + 2.0, c.y), Some(ResizeEdge::West));
    assert_eq!(at(f.x - 5.0, c.y), Some(ResizeEdge::West));
    assert_eq!(at(f.right() + 5.0, c.y), Some(ResizeEdge::East));
    assert_eq!(at(c.x, f.y - 5.0), Some(ResizeEdge::North));
    assert_eq!(at(c.x, f.bottom() + 5.0), Some(ResizeEdge::South));
    assert_eq!(at(f.x - 5.0, f.y - 5.0), Some(ResizeEdge::NorthWest));
    assert_eq!(
        at(f.right() + 5.0, f.bottom() + 5.0),
        Some(ResizeEdge::SouthEast)
    );
    assert_eq!(at(f.x + RESIZE_BORDER + 1.0, c.y), None);
    assert_eq!(at(c.x, f.bottom() + RESIZE_OUTSET + 1.0), None);

    // A side without margin keeps the usual grab area.
    let hard = chrome(Some(WindowShadow::default().offset(8.0, 8.0).blur(0.0)));
    assert_eq!(
        hard.resize_edge(SIZE, Point::new(1.0, 1.0)),
        Some(ResizeEdge::NorthWest)
    );
    assert_eq!(
        hard.resize_edge(SIZE, Point::new(639.0, 100.0)),
        Some(ResizeEdge::East)
    );

    let p = Point::new(1.0, 100.0);
    assert_eq!(
        chrome(None).resize_edge(SIZE, p),
        resize_edge(SIZE, p, false)
    );
    let maximized = WindowChrome {
        maximized: true,
        ..state
    };
    assert_eq!(maximized.resize_edge(SIZE, p), None);
}

#[test]
fn input_reaches_widgets_inside_the_frame() {
    let state = chrome(Some(WindowShadow::default()));
    let f = state.frame(SIZE);
    let mut ui = mount(state, content);
    ui.click("Add");
    assert!(ui.exists("Clicks 1"));
    // The title is always clear of the window buttons, whichever side they
    // sit on.
    let title = ui.get("Notes").bounds.center();
    assert!(ui.ui().wants_drag(title));
    assert!(!ui.ui().wants_drag(Point::new(title.x, f.y - 4.0)));
    ui.click("Maximize");
    assert_eq!(
        ui.ui().take_window_command(),
        Some(WindowCommand::ToggleMaximize)
    );
}

#[test]
fn content_overflowing_into_the_margin_is_not_hit() {
    let state = chrome(Some(WindowShadow::default()));
    let f = state.frame(SIZE);
    let mut ui = mount(state, |cx| {
        let hit = cx.signal(false);
        column()
            .fill()
            .child(text(move || {
                if hit.get() { "hit" } else { "idle" }.to_owned()
            }))
            .child(
                column()
                    .absolute((0.0, 100.0))
                    .width(2000)
                    .height(100)
                    .on_click(move |_| hit.set(true)),
            )
    });
    ui.click_at((f.right() + 10.0, f.y + 150.0));
    assert!(ui.exists("idle"));
    ui.click_at((f.x + 10.0, f.y + 150.0));
    assert!(ui.exists("hit"));
}

#[test]
fn overlays_stay_inside_the_frame() {
    let state = chrome(Some(WindowShadow::default()));
    let f = state.frame(SIZE);
    let mut ui = mount(state, |cx| {
        let open = cx.signal(true);
        let message = cx.signal(Some("Saved".to_owned()));
        column()
            .fill()
            .child(dialog(open, "Confirm", |_| text("Continue?")))
            .child(toast(message))
    });
    assert_eq!(ui.by_role(Role::Dialog, "Confirm").bounds, f);
    let saved = ui.by_role(Role::Toast, "Saved").bounds;
    assert_eq!((saved.x, saved.y), (f.x, f.y));
}

#[test]
fn menus_keep_window_coordinates_and_close_from_the_margin() {
    let state = chrome(Some(WindowShadow::default()));
    let f = state.frame(SIZE);
    let mut ui = mount(state, |_| {
        column()
            .fill()
            .padding(40)
            .child(menu("File", vec![MenuItem::new("Open", || {})]))
    });
    let anchor = ui.get("File").bounds;
    ui.click("File");
    let item = ui.by_role(Role::MenuItem, "Open").bounds;
    assert!(
        (0.0..12.0).contains(&(item.x - anchor.x)),
        "{anchor:?} {item:?}"
    );
    assert!(item.y >= anchor.bottom() - 1.0 && item.y < anchor.bottom() + 12.0);
    ui.click_at((f.x + 100.0, f.bottom() + 20.0));
    assert!(!ui.exists("Open"));
}

#[test]
fn rendered_shadow_fades_out_before_the_surface_edge() {
    let Some(harness) = ScreenshotHarness::new_or_skip() else {
        return;
    };
    for shadow in [
        WindowShadow::default(),
        WindowShadow::new(Color::BLACK).offset(-7.5, 3.0).blur(21.0),
    ] {
        let state = chrome(Some(shadow));
        let f = state.frame(SIZE);
        let mut ui = mount(state, content);
        let image = ui.screenshot(&harness).unwrap();
        let alpha = |x: u32, y: u32| image.pixel(x, y).unwrap()[3];
        let (w, h) = (SIZE.width as u32, SIZE.height as u32);
        for x in 0..w {
            assert!(alpha(x, 0) <= 1 && alpha(x, h - 1) <= 1, "edge at x {x}");
        }
        for y in 0..h {
            assert!(alpha(0, y) <= 1 && alpha(w - 1, y) <= 1, "edge at y {y}");
        }
        assert!(alpha(w / 2, f.bottom() as u32 + 2) > 20);
        assert_eq!(alpha(w / 2, h / 2), 255);
    }
    harness.finish();
}
