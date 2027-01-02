//! Tests for chart axes, hover readouts and theme changes.

use std::cell::RefCell;
use std::rc::Rc;

use vide_core::prelude::*;
use vide_core::{InputEvent, Theme, ThemePreference};
use vide_scene::{Color, DrawCommand, Texture};
use vide_test::TestUi;
use vide_widgets::{ChartExt, ChartSeries, bar_chart, line_chart, pie_chart};

fn texture(ui: &mut TestUi) -> Texture {
    ui.display_list()
        .commands()
        .iter()
        .find_map(|c| match c {
            DrawCommand::Image(i) => Some(i.texture.clone()),
            _ => None,
        })
        .expect("chart texture")
}

fn count_color(texture: &Texture, color: Color) -> usize {
    let want = color.to_rgba8();
    texture.with_pixels(|p| p.as_chunks::<4>().0.iter().filter(|c| **c == want).count())
}

fn glyph_runs(ui: &mut TestUi) -> usize {
    ui.display_list()
        .commands()
        .iter()
        .filter(|c| matches!(c, DrawCommand::Glyphs(_)))
        .count()
}

fn value(ui: &mut TestUi) -> String {
    ui.by_id("chart").accessibility.value.unwrap_or_default()
}

fn move_to(ui: &mut TestUi, x: f32, y: f32) {
    let b = ui.by_id("chart").bounds;
    ui.send(InputEvent::PointerMoved(Point::new(b.x + x, b.y + y)));
}

fn labels(names: &[&str]) -> Vec<String> {
    names.iter().map(|s| s.to_string()).collect()
}

fn two_series() -> Vec<ChartSeries> {
    vec![
        ChartSeries::new("Income", vec![100.0, 1250.5, 300.0]),
        ChartSeries::new("Net", vec![-80.0, 40.0, 10.0]),
    ]
}

#[test]
fn chart_repaints_when_the_theme_changes() {
    let mut ui = TestUi::new(|_| column().child(line_chart(two_series())));
    let dark = Theme::dark().colors;
    let light = Theme::light().colors;
    assert!(count_color(&texture(&mut ui), dark.surface) > 1000);
    ui.ui().set_theme_preference(ThemePreference::Light);
    ui.settle();
    let t = texture(&mut ui);
    assert!(count_color(&t, light.surface) > 1000);
    assert!(count_color(&t, light.accent) > 0);
    assert_eq!(count_color(&t, dark.surface), 0);
}

#[test]
fn axes_and_legend_draw_text() {
    let runs = |axes: bool, legend: bool| {
        let mut ui = TestUi::new(move |_| {
            column().child(line_chart(two_series()).axes(axes).legend(legend))
        });
        glyph_runs(&mut ui)
    };
    assert_eq!(runs(false, false), 0);
    assert!(runs(true, false) > 3);
    assert_eq!(runs(false, true), 2);
}

#[test]
fn zero_line_appears_only_when_zero_is_in_range() {
    let muted = Theme::dark().colors.muted;
    let zero_pixels = |values: Vec<f32>, show: bool, include: bool| {
        let mut ui = TestUi::new(move |_| {
            column().child(
                line_chart(vec![ChartSeries::new("A", values)])
                    .zero_line(show)
                    .include_zero(include),
            )
        });
        count_color(&texture(&mut ui), muted)
    };
    assert!(zero_pixels(vec![-5.0, 5.0], true, false) > 100);
    assert_eq!(zero_pixels(vec![-5.0, 5.0], false, false), 0);
    assert_eq!(zero_pixels(vec![50.0, 90.0], true, false), 0);
    assert!(zero_pixels(vec![50.0, 90.0], true, true) > 100);
}

#[test]
fn tick_and_label_formatters_are_used() {
    let ticks = Rc::new(RefCell::new(Vec::new()));
    let seen = Rc::new(RefCell::new(Vec::new()));
    let (t, s) = (ticks.clone(), seen.clone());
    let mut ui = TestUi::new(move |_| {
        column().child(
            line_chart(vec![ChartSeries::new("A", vec![0.0; 365])])
                .format_tick(move |v| {
                    t.borrow_mut().push(v);
                    format!("{v} kg")
                })
                .format_label(move |i| {
                    s.borrow_mut().push(i);
                    format!("Day {}", i + 1)
                }),
        )
    });
    assert!(glyph_runs(&mut ui) > 0);
    assert!(ticks.borrow().contains(&0.0));
    assert!(seen.borrow().contains(&0));
    assert!(seen.borrow().len() < 40, "crowded labels are thinned");
}

#[test]
fn pointer_reads_exact_values() {
    let mut hovered = None;
    let mut ui = TestUi::new(|cx| {
        let h = cx.signal(None);
        hovered = Some(h);
        column().child(
            line_chart(two_series())
                .id("chart")
                .padding(10)
                .axes(false)
                .legend(false)
                .labels(labels(&["Mon", "Tue", "Wed"]))
                .hovered(h),
        )
    });
    let hovered = hovered.unwrap();
    let before = texture(&mut ui).id();
    move_to(&mut ui, 24.0, 100.0);
    assert_eq!(hovered.get(), Some(0));
    assert_eq!(value(&mut ui), "Mon, Income: 100, Net: -80");
    move_to(&mut ui, 180.0, 100.0);
    assert_eq!(value(&mut ui), "Tue, Income: 1,250.5, Net: 40");
    assert!(glyph_runs(&mut ui) > 0);
    assert_eq!(texture(&mut ui).id(), before, "hover reuses the texture");
    ui.send(InputEvent::PointerLeft);
    assert_eq!(hovered.get(), None);
    assert_eq!(value(&mut ui), "Income: 3, Net: 3");
    assert_eq!(glyph_runs(&mut ui), 0);
}

#[test]
fn custom_format_and_hidden_tooltip() {
    let mut hovered = None;
    let mut ui = TestUi::new(|cx| {
        let h = cx.signal(None);
        hovered = Some(h);
        column().child(
            bar_chart(vec![ChartSeries::new("Sales", vec![2.0, 4.0])])
                .id("chart")
                .axes(false)
                .format_value(|v| format!("${v:.2}"))
                .tooltip(false)
                .hovered(h),
        )
    });
    move_to(&mut ui, 300.0, 100.0);
    assert_eq!(hovered.unwrap().get(), Some(1));
    assert_eq!(value(&mut ui), "Sales: $4.00");
    assert_eq!(glyph_runs(&mut ui), 0);
}

#[test]
fn pie_slices_respond_to_the_pointer() {
    let mut ui = TestUi::new(|_| {
        column().child(
            pie_chart(ChartSeries::new("Share", vec![1.0, 3.0]))
                .id("chart")
                .legend(false)
                .labels(labels(&["A", "B"])),
        )
    });
    move_to(&mut ui, 220.0, 70.0);
    assert_eq!(value(&mut ui), "Share, A: 1 (25.0%)");
    move_to(&mut ui, 140.0, 110.0);
    assert_eq!(value(&mut ui), "Share, B: 3 (75.0%)");
    move_to(&mut ui, 5.0, 5.0);
    assert_eq!(value(&mut ui), "Share: 2");
}

#[test]
fn keys_step_through_values_and_data_changes_clear_them() {
    let mut data = None;
    let mut ui = TestUi::new(|cx| {
        let d = cx.signal(vec![ChartSeries::new("A", vec![1.0, f32::NAN, 3.0])]);
        data = Some(d);
        column().child(
            line_chart(vec![])
                .id("chart")
                .series(d)
                .focusable(true)
                .autofocus(),
        )
    });
    ui.key(Key::Right);
    assert_eq!(value(&mut ui), "A: 1");
    ui.key(Key::Right);
    assert_eq!(value(&mut ui), "A: 3");
    ui.key(Key::Home);
    assert_eq!(value(&mut ui), "A: 1");
    ui.key(Key::End);
    data.unwrap().set(vec![ChartSeries::new("A", vec![7.0])]);
    ui.settle();
    assert_eq!(value(&mut ui), "A: 1");
    ui.key(Key::Right);
    assert_eq!(value(&mut ui), "A: 7");
    ui.key(Key::Escape);
    assert_eq!(value(&mut ui), "A: 1");
}

#[test]
fn empty_and_tiny_charts_do_not_panic() {
    for values in [vec![], vec![5.0], vec![f32::NAN], vec![f32::MAX, f32::MIN]] {
        let s = ChartSeries::new("A very long series name that cannot fit", values);
        let mut ui = TestUi::new(move |_| {
            column()
                .child(line_chart(vec![s.clone(), s.clone()]).id("chart"))
                .child(bar_chart(vec![s.clone()]).size(20, 10))
                .child(pie_chart(s).legend(true).size(30, 30))
        });
        move_to(&mut ui, 180.0, 110.0);
        ui.display_list();
    }
}

#[test]
fn first_series_uses_the_line_accent() {
    let line = Color::hex(0xA78401);
    let mut ui = TestUi::new(|cx| {
        let mut theme = Theme::light();
        theme.colors.line_accent = Some(line);
        cx.set_theme(theme);
        column().child(line_chart(vec![ChartSeries::new(
            "One",
            vec![1.0, 3.0, 2.0],
        )]))
    });
    let t = texture(&mut ui);
    assert!(count_color(&t, line) > 0);
    assert_eq!(count_color(&t, Theme::light().colors.accent), 0);
}
