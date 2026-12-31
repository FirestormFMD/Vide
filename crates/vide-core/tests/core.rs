//! Behavior of the widget tree, driven through the headless harness.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use vide_core::prelude::*;
use vide_core::{
    Accessibility, Event, InputEvent, Invalidate, MeasureCx, Modifiers, PaintCx, Phase,
    ShortcutConvention, Style, UiConfig, Widget, WidgetState,
};
use vide_scene::DrawCommand;
use vide_test::TestUi;

fn block(id: &str) -> Element {
    column().id(id).background(Color::WHITE)
}

fn bounds(ui: &mut TestUi, id: &str) -> Rect {
    ui.by_id(id).bounds
}

#[test]
fn root_fills_window_and_column_stacks() {
    let mut ui = TestUi::with_size(400.0, 300.0, |_| {
        column()
            .id("root")
            .padding(10)
            .gap(5)
            .child(block("a").height(50))
            .child(block("b").height(Length::Fill))
    });
    assert_eq!(bounds(&mut ui, "root"), Rect::new(0.0, 0.0, 400.0, 300.0));
    assert_eq!(bounds(&mut ui, "a"), Rect::new(10.0, 10.0, 380.0, 50.0));
    assert_eq!(bounds(&mut ui, "b"), Rect::new(10.0, 65.0, 380.0, 225.0));
    ui.resize(500.0, 400.0);
    assert_eq!(bounds(&mut ui, "b").height, 325.0);
}

#[test]
fn row_alignment_and_sizing() {
    let mut ui = TestUi::with_size(400.0, 100.0, |_| {
        row()
            .align(Align::Center)
            .justify(Justify::SpaceBetween)
            .child(block("a").size(percent(25.0), 20))
            .child(block("b").size(100, 40).max_width(60))
    });
    assert_eq!(bounds(&mut ui, "a"), Rect::new(0.0, 40.0, 100.0, 20.0));
    assert_eq!(bounds(&mut ui, "b"), Rect::new(340.0, 30.0, 60.0, 40.0));
}

#[test]
fn grid_and_stack() {
    let mut ui = TestUi::with_size(320.0, 200.0, |_| {
        grid()
            .columns([Track::Px(100.0), Track::Fr(1.0), Track::Fr(1.0)])
            .gap(10)
            .child(block("a").height(50))
            .child(block("b").height(50).column_span(2))
            .child(
                stack()
                    .cell(1, 1)
                    .height(100)
                    .center()
                    .child(block("under").fill())
                    .child(block("over").size(20, 20)),
            )
    });
    assert_eq!(bounds(&mut ui, "b"), Rect::new(110.0, 0.0, 210.0, 50.0));
    assert_eq!(
        bounds(&mut ui, "under"),
        Rect::new(110.0, 60.0, 100.0, 100.0)
    );
    assert_eq!(bounds(&mut ui, "over"), Rect::new(150.0, 100.0, 20.0, 20.0));
}

#[test]
fn auto_columns_reflow() {
    let mut ui = TestUi::with_size(300.0, 300.0, |_| {
        grid()
            .auto_columns(100)
            .children((0..4).map(|i| block(&i.to_string()).height(10)))
    });
    assert_eq!(bounds(&mut ui, "3"), Rect::new(0.0, 10.0, 100.0, 10.0));
    ui.resize(400.0, 300.0);
    assert_eq!(bounds(&mut ui, "3"), Rect::new(300.0, 0.0, 100.0, 10.0));
}

#[test]
fn absolute_positioning_is_relative_to_parent() {
    let mut ui = TestUi::new(|_| {
        column().padding(20).child(
            column()
                .height(100)
                .child(block("pin").size(10, 10).absolute((5, 6))),
        )
    });
    assert_eq!(bounds(&mut ui, "pin"), Rect::new(25.0, 26.0, 10.0, 10.0));
}

#[test]
fn updates_touch_only_what_changed() {
    let mut signals = None;
    let mut ui = TestUi::new(|cx| {
        let color = cx.signal(Color::WHITE);
        let height = cx.signal(10.0f32);
        let fade = cx.signal(1.0f32);
        signals = Some((color, height, fade));
        column()
            .child(row().children((0..5).map(|_| column().size(10, 10).background(Color::BLACK))))
            .child(column().size(10, height).background(color).opacity(fade))
    });
    let (color, height, fade) = signals.unwrap();
    let frames = ui.stats().frames;
    ui.settle();
    assert_eq!(ui.stats().frames, frames, "idle trees draw nothing");

    color.set(Color::BLACK);
    ui.settle();
    let s = ui.stats();
    assert_eq!((s.styled, s.laid_out, s.painted), (1, 0, 1));

    fade.set(0.5);
    ui.settle();
    let s = ui.stats();
    assert_eq!((s.styled, s.laid_out, s.painted), (0, 0, 0));

    height.set(20.0);
    ui.settle();
    let s = ui.stats();
    assert_eq!(s.painted, 1);
    assert!(s.laid_out <= 3, "clean siblings were laid out again: {s:?}");
}

#[test]
fn events_capture_then_bubble() {
    let log = Rc::new(RefCell::new(Vec::new()));
    let stop = Rc::new(Cell::new(false));
    let (l, st) = (log.clone(), stop.clone());
    let mut ui = TestUi::new(move |_| {
        let note = |name: &'static str| {
            let l = l.clone();
            move |_: &mut vide_core::EventCx, e: &Event| {
                if matches!(e, Event::PointerDown(_)) {
                    l.borrow_mut().push(name);
                }
            }
        };
        let inner = note("inner");
        column()
            .on_event_capture(note("outer capture"))
            .on_event(note("outer"))
            .child(
                column()
                    .size(50, 50)
                    .on_event_capture(note("inner capture"))
                    .on_event(move |cx, e| {
                        inner(cx, e);
                        if st.get() {
                            cx.stop_propagation();
                        }
                    }),
            )
    });
    ui.click_at((10.0, 10.0));
    assert_eq!(
        *log.borrow(),
        ["outer capture", "inner capture", "inner", "outer"]
    );
    log.borrow_mut().clear();
    stop.set(true);
    ui.click_at((10.0, 10.0));
    assert_eq!(*log.borrow(), ["outer capture", "inner capture", "inner"]);
}

#[test]
fn pointer_capture_and_hover() {
    let moves = Rc::new(RefCell::new(Vec::new()));
    let hovers = Rc::new(RefCell::new(Vec::new()));
    let (m, h) = (moves.clone(), hovers.clone());
    let mut ui = TestUi::new(move |_| {
        column().child(
            column()
                .size(50, 50)
                .label("knob")
                .cursor(Cursor::Grab)
                .on_hover(move |on| h.borrow_mut().push(on))
                .on_event(move |cx, e| match e {
                    Event::PointerDown(_) => cx.capture_pointer(),
                    Event::PointerMove(p) if cx.state().pressed => {
                        m.borrow_mut().push(p.position.x);
                    }
                    _ => {}
                }),
        )
    });
    ui.hover("knob");
    assert_eq!(ui.ui().cursor(), Cursor::Grab);
    ui.drag((25.0, 25.0), (225.0, 25.0));
    assert_eq!(moves.borrow().last(), Some(&225.0));
    assert_eq!(*hovers.borrow(), [true, false]);
    assert_eq!(ui.ui().cursor(), Cursor::Default);
}

#[test]
fn releasing_outside_cancels_click() {
    let clicks = Rc::new(Cell::new(0));
    let c = clicks.clone();
    let mut ui = TestUi::new(move |_| {
        column().child(column().size(50, 50).on_click(move |_| c.set(c.get() + 1)))
    });
    ui.drag((10.0, 10.0), (200.0, 200.0));
    assert_eq!(clicks.get(), 0);
    ui.click_at((10.0, 10.0));
    assert_eq!(clicks.get(), 1);
}

#[test]
fn tab_order_skips_disabled_and_hidden() {
    let mut ui = TestUi::new(|cx| {
        let n = cx.signal(0);
        let b = |name: &str| {
            column()
                .size(40, 20)
                .label(name)
                .on_click(move |_| n.update(|n| *n += 1))
        };
        column()
            .child(b("one"))
            .child(b("off").enabled(false))
            .child(b("gone").hidden(true))
            .child(b("two"))
            .child(column().label(n))
    });
    let focused = |ui: &mut TestUi| ui.focused().unwrap().accessibility.label;
    ui.key(Key::Tab);
    assert_eq!(focused(&mut ui), "one");
    assert!(ui.focused().unwrap().state.focus_visible);
    ui.key(Key::Tab);
    assert_eq!(focused(&mut ui), "two");
    ui.key(Key::Tab);
    assert_eq!(focused(&mut ui), "one");
    ui.shortcut(Shortcut::new(Key::Tab).shift());
    assert_eq!(focused(&mut ui), "two");
    ui.key(Key::Enter);
    ui.key(Key::Space);
    ui.click("off");
    assert!(ui.exists("2"));
    ui.click("one");
    assert!(ui.exists("3"));
    assert!(!ui.focused().unwrap().state.focus_visible);
}

#[test]
fn shortcuts_follow_platform_convention() {
    for (convention, meta) in [
        (ShortcutConvention::Control, false),
        (ShortcutConvention::Command, true),
    ] {
        let hits = Rc::new(Cell::new(0));
        let h = hits.clone();
        let config = UiConfig {
            shortcuts: convention,
            ..UiConfig::default()
        };
        let mut ui = TestUi::with_config(config, move |_| {
            column().shortcut(Shortcut::primary('s'), move || h.set(h.get() + 1))
        });
        ui.send(InputEvent::ModifiersChanged(Modifiers {
            meta,
            ctrl: !meta,
            ..Modifiers::NONE
        }));
        ui.send(InputEvent::KeyDown {
            key: Key::Char('s'),
            repeat: false,
        });
        assert_eq!(hits.get(), 1);
        ui.key('s');
        assert_eq!(hits.get(), 1);
    }
}

#[test]
fn show_builds_and_frees_content() {
    let built = Rc::new(Cell::new(0));
    let freed = Rc::new(Cell::new(0));
    let (b, f) = (built.clone(), freed.clone());
    let mut ui = TestUi::new(move |cx| {
        let open = cx.signal(false);
        let other = cx.signal(0);
        column()
            .child(
                column()
                    .size(20, 20)
                    .label("toggle")
                    .on_click(move |_| open.toggle()),
            )
            .child(
                column()
                    .size(20, 20)
                    .label("other")
                    .on_click(move |_| other.update(|o| *o += 1)),
            )
            .child(
                show(
                    move || {
                        other.get();
                        open.get()
                    },
                    move |cx| {
                        b.set(b.get() + 1);
                        let f = f.clone();
                        cx.on_cleanup(move || f.set(f.get() + 1));
                        column().label("body")
                    },
                )
                .otherwise(|_| column().label("closed")),
            )
    });
    assert!(ui.exists("closed"));
    ui.click("toggle");
    ui.click("other");
    assert!(ui.exists("body") && !ui.exists("closed"));
    assert_eq!(built.get(), 1);
    ui.click("toggle");
    assert_eq!(freed.get(), 1);
}

#[test]
fn for_each_preserves_survivors() {
    let mut list = None;
    let mut ui = TestUi::new(|cx| {
        let items = cx.signal(vec![(1, "a"), (2, "b"), (3, "c")]);
        list = Some(items);
        column().gap(10).child(for_each(
            items,
            |i| i.0,
            |cx, item| {
                let marked = cx.signal(false);
                column()
                    .height(20)
                    .role(Role::ListItem)
                    .label(move || {
                        format!("{}{}", item.get().1, if marked.get() { "*" } else { "" })
                    })
                    .on_click(move |_| marked.toggle())
            },
        ))
    });
    let items = list.unwrap();
    let before = ui.get("b");
    assert_eq!(
        before.bounds.y, 30.0,
        "items take part in the parent's layout"
    );
    ui.click("b");
    items.set(vec![(2, "B"), (4, "d"), (1, "a")]);
    assert_eq!(ui.labels(Role::ListItem), ["B*", "d", "a"]);
    let after = ui.get("B*");
    assert_eq!(after.id, before.id);
    assert_eq!(after.bounds.y, 0.0);
    assert!(after.state.focused);
}

#[test]
fn handler_can_remove_its_own_widget() {
    let seen = Rc::new(Cell::new(0));
    let s = seen.clone();
    let mut ui = TestUi::new(move |_| {
        column().child(component(move |cx| {
            let mine = cx.signal(7);
            let handle = Handle::new();
            let h = handle.clone();
            column()
                .size(20, 20)
                .label("x")
                .handle(&handle)
                .on_click(move |_| {
                    h.remove();
                    s.set(mine.get());
                })
        }))
    });
    ui.click("x");
    assert!(!ui.exists("x"));
    assert_eq!(seen.get(), 7);
}

#[test]
fn handles_change_widgets_and_tolerate_removal() {
    let h = Handle::new();
    let mut ui =
        TestUi::new(|_| column().child(column().id("p").height(10).focusable(true).handle(&h)));
    h.set_height(Length::Px(30.0));
    h.push_child(column().label("added"));
    h.focus();
    assert_eq!(bounds(&mut ui, "p").height, 30.0);
    assert!(ui.exists("added") && h.is_focused());
    h.set_enabled(false);
    assert!(ui.focused().is_none());
    h.remove();
    assert!(!h.is_mounted());
    h.set_hidden(true);
    h.push_child(column());
    assert_eq!(h.bounds(), None);
}

struct Dial(u32);

impl Widget for Dial {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> Size {
        Size::new(40.0, 40.0)
    }
    fn style(&self, state: WidgetState, style: &mut Style) {
        style.background = if state.hovered {
            Color::WHITE
        } else {
            Color::BLACK
        }
        .into();
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        cx.fill_rect(cx.bounds().inset(10.0), Color::hex(0xFF0000));
    }
    fn event(&mut self, cx: &mut vide_core::EventCx, e: &Event) {
        assert_eq!(cx.phase(), Phase::Bubble);
        if let Event::Wheel(_) = e {
            self.0 += 1;
            cx.request_paint();
        }
    }
    fn accessibility(&self, info: &mut Accessibility) {
        info.role = Role::Slider;
        info.label = "Dial".into();
        info.value = Some(self.0.to_string());
    }
}

#[test]
fn custom_widgets_work() {
    let h = Handle::new();
    let mut value = None;
    let mut ui = TestUi::new(|cx| {
        let v = cx.signal(3u32);
        value = Some(v);
        column().align(Align::Start).child(
            vide_core::custom(Dial(0))
                .bind(
                    vide_core::Prop::bound(move || v.get()),
                    Invalidate::Paint,
                    |d, v| d.0 = v,
                )
                .handle(&h),
        )
    });
    let dial = ui.by_role(Role::Slider, "Dial");
    assert_eq!(dial.bounds.size(), Size::new(40.0, 40.0));
    assert_eq!(dial.accessibility.value.as_deref(), Some("3"));
    ui.hover("Dial");
    match &ui.display_list().commands()[0] {
        DrawCommand::Quad(q) => assert_eq!(q.fill, Color::WHITE.into()),
        other => panic!("{other:?}"),
    }
    ui.scroll((0.0, 10.0));
    assert_eq!(h.with(|d| d.0), Some(4));
    value.unwrap().set(9);
    ui.settle();
    assert_eq!(h.with(|d| d.0), Some(9));
}

#[test]
fn timers_and_background_work() {
    let mut ui = TestUi::new(|cx| {
        let ticks = cx.signal(0);
        let done = cx.signal("waiting");
        cx.every(Duration::from_millis(100), move || {
            ticks.update(|t| *t += 1)
        });
        cx.after(Duration::from_millis(250), move || ticks.set(100));
        cx.spawn(|| "ready", move |r| done.set(r));
        column()
            .child(column().label(ticks))
            .child(column().label(done))
    });
    ui.wait_for_tasks();
    assert!(ui.exists("ready"));
    ui.advance(Duration::from_millis(100));
    assert!(ui.exists("1"));
    ui.advance(Duration::from_millis(150));
    assert!(ui.exists("100"));
}

#[test]
fn nonsense_numbers_are_harmless() {
    let mut ui = TestUi::new(|_| {
        column()
            .gap(f32::NAN)
            .padding(-5)
            .child(column().width(f32::INFINITY).height(-3.0).opacity(f32::NAN))
            .child(
                grid()
                    .columns([Track::Fr(-1.0), Track::Px(f32::NAN)])
                    .child(column()),
            )
    });
    for w in ui.widgets() {
        assert!(w.bounds.width.is_finite() && w.bounds.height.is_finite());
    }
}

#[test]
fn breakpoints_follow_window_width() {
    use vide_core::Breakpoint;
    assert_eq!(Breakpoint::from_width(400.0), Breakpoint::Compact);
    assert_eq!(Breakpoint::from_width(640.0), Breakpoint::Medium);
    assert_eq!(Breakpoint::from_width(960.0), Breakpoint::Expanded);
}

#[test]
fn wheel_scrolls_overflowing_content() {
    let mut ui = TestUi::with_size(200.0, 120.0, |_| {
        column()
            .scroll(true)
            .fill()
            .id("view")
            .child(column().id("tall").height(400).background(Color::WHITE))
    });
    let before = bounds(&mut ui, "tall").y;
    let view = ui.by_id("view").bounds.center();
    ui.send(InputEvent::PointerMoved(view));
    ui.scroll((0.0, 80.0));
    assert!(bounds(&mut ui, "tall").y < before);
}

#[test]
fn overlay_content_sits_above_the_window() {
    let mut ui = TestUi::new(|cx| {
        let _ = cx.overlay(|_| column().id("menu").size(80, 40).background(Color::WHITE));
        column().id("body").fill()
    });
    assert!(ui.by_id("menu").bounds.width > 0.0);
    assert_eq!(
        ui.widgets().last().unwrap().test_id.as_deref(),
        Some("menu")
    );
}

#[test]
fn light_theme_can_be_selected() {
    use vide_core::{Theme, ThemePreference, Ui, UiConfig};
    let ui = Ui::new(
        UiConfig {
            theme: ThemePreference::Light,
            ..UiConfig::default()
        },
        |_| column(),
    );
    assert_eq!(ui.theme(), Theme::light());
}

#[test]
fn theme_preference_can_change_after_build() {
    use vide_core::{ColorScheme, Theme, ThemePreference, Ui, UiConfig};
    let mut ui = Ui::new(UiConfig::default(), |cx| {
        cx.set_theme_preference(ThemePreference::Light);
        column().background(move || cx.theme().colors.background)
    });
    assert_eq!(ui.theme(), Theme::light());
    ui.set_theme_preference(ThemePreference::Dark);
    assert_eq!(ui.theme().scheme, ColorScheme::Dark);
    ui.set_theme_preference(ThemePreference::Pixel);
    assert_eq!(ui.theme(), Theme::pixel());
    assert_eq!(ui.theme().radii.md, 0.0);
}

#[test]
fn resize_edges_cover_corners_and_ignore_maximized_windows() {
    use vide_core::{ResizeEdge, resize_edge};
    use vide_scene::{Point, Size};

    let size = Size::new(200.0, 100.0);
    assert_eq!(
        resize_edge(size, Point::new(1.0, 1.0), false),
        Some(ResizeEdge::NorthWest)
    );
    assert_eq!(
        resize_edge(size, Point::new(199.0, 50.0), false),
        Some(ResizeEdge::East)
    );
    assert_eq!(resize_edge(size, Point::new(100.0, 50.0), false), None);
    assert_eq!(resize_edge(size, Point::new(1.0, 1.0), true), None);
}
