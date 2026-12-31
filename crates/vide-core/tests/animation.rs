//! Clock-driven animation tests, including interruption.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use vide_core::prelude::*;
use vide_core::{AnimationHandle, Easing, IntoElement, Transition, Ui, UiConfig};

fn ui_with(build: impl FnOnce(Cx) -> vide_core::AnyElement) -> Ui {
    Ui::new(UiConfig::default(), build)
}

#[test]
fn tween_moves_a_signal_over_time() {
    let seen = Rc::new(Cell::new(0.0_f32));
    let seen_clone = seen.clone();
    let mut ui = ui_with(move |cx| {
        let value = cx.signal(0.0_f32);
        cx.animate(
            value,
            10.0,
            Transition::tween(Duration::from_millis(100)).easing(Easing::Linear),
        );
        let seen = seen_clone.clone();
        cx.effect(move || seen.set(value.get()));
        column().into_element()
    });
    ui.advance(Duration::from_millis(50));
    ui.frame();
    let mid = seen.get();
    assert!(mid > 4.0 && mid < 6.0, "midpoint was {mid}");
    ui.advance(Duration::from_millis(100));
    ui.frame();
    assert!((seen.get() - 10.0).abs() < 0.01);
    assert!(!ui.needs_frame());
}

#[test]
fn spring_keeps_velocity_when_retargeted() {
    let seen = Rc::new(Cell::new(0.0_f32));
    let signal_out = Rc::new(Cell::new(None));
    let cx_out = Rc::new(RefCell::new(None::<Cx>));
    let seen_clone = seen.clone();
    let signal_clone = signal_out.clone();
    let cx_clone = cx_out.clone();
    let mut ui = ui_with(move |cx| {
        let signal = cx.signal(0.0_f32);
        signal_clone.set(Some(signal));
        *cx_clone.borrow_mut() = Some(cx.clone());
        cx.animate(signal, 1.0, Transition::spring());
        let seen = seen_clone.clone();
        cx.effect(move || seen.set(signal.get()));
        column().into_element()
    });
    ui.advance(Duration::from_millis(48));
    ui.frame();
    let before = seen.get();
    assert!(before > 0.05 && before < 0.95, "value was {before}");
    let signal = signal_out.get().unwrap();
    cx_out
        .borrow()
        .as_ref()
        .unwrap()
        .animate(signal, 0.0, Transition::spring());
    ui.advance(Duration::from_millis(800));
    ui.frame();
    assert!(
        seen.get().abs() < 0.05,
        "retargeted spring should settle at 0, got {}",
        seen.get()
    );
}

#[test]
fn reduced_motion_jumps_to_the_end() {
    let seen = Rc::new(Cell::new(0.0_f32));
    let seen_clone = seen.clone();
    let mut ui = Ui::new(
        UiConfig {
            reduced_motion: true,
            ..UiConfig::default()
        },
        move |cx| {
            let value = cx.signal(0.0_f32);
            cx.animate(value, 1.0, Transition::tween(Duration::from_millis(400)));
            let seen = seen_clone.clone();
            cx.effect(move || seen.set(value.get()));
            column().into_element()
        },
    );
    ui.frame();
    assert_eq!(seen.get(), 1.0);
    assert!(!ui.needs_frame());
}

#[test]
fn interrupted_opacity_transition_can_reverse() {
    let handle = Handle::<vide_core::Container>::new();
    let handle_clone = handle.clone();
    let mut ui = ui_with(move |_| {
        column()
            .size(40, 40)
            .opacity(1.0)
            .transition(Transition::tween(Duration::from_millis(100)).easing(Easing::Linear))
            .handle(&handle_clone)
            .into_element()
    });
    ui.frame();
    handle.set_opacity(0.0);
    ui.advance(Duration::from_millis(50));
    ui.frame();
    handle.set_opacity(1.0);
    ui.advance(Duration::from_millis(160));
    ui.frame();
    assert!(!ui.needs_frame());
}

#[test]
fn exit_keeps_the_widget_until_the_fade_finishes() {
    let open = Rc::new(Cell::new(None::<Signal<bool>>));
    let open_clone = open.clone();
    let mut ui = ui_with(move |cx| {
        let visible = cx.signal(true);
        open_clone.set(Some(visible));
        column()
            .child(show(visible, |_| {
                column()
                    .id("panel")
                    .size(80, 20)
                    .exit(Transition::tween(Duration::from_millis(80)).easing(Easing::Linear))
            }))
            .into_element()
    });
    ui.frame();
    assert!(
        ui.widgets()
            .iter()
            .any(|w| w.test_id.as_deref() == Some("panel"))
    );
    open.get().unwrap().set(false);
    ui.update();
    ui.frame();
    assert!(
        ui.widgets()
            .iter()
            .any(|w| w.test_id.as_deref() == Some("panel")),
        "exit should keep the panel mounted"
    );
    ui.advance(Duration::from_millis(80));
    ui.frame();
    assert!(
        ui.widgets()
            .iter()
            .all(|w| w.test_id.as_deref() != Some("panel")),
        "panel should be gone after the exit"
    );
}

#[test]
fn cancel_skips_the_completion_callback() {
    let done = Rc::new(Cell::new(false));
    let done_clone = done.clone();
    let handle_out = Rc::new(RefCell::new(None::<AnimationHandle>));
    let handle_clone = handle_out.clone();
    let mut ui = ui_with(move |cx| {
        let value = cx.signal(0.0_f32);
        let handle = cx
            .animate(value, 1.0, Transition::tween(Duration::from_millis(100)))
            .on_complete({
                let done = done_clone.clone();
                move || done.set(true)
            });
        *handle_clone.borrow_mut() = Some(handle);
        column().into_element()
    });
    ui.advance(Duration::from_millis(20));
    handle_out.borrow().as_ref().unwrap().cancel();
    ui.advance(Duration::from_millis(100));
    ui.frame();
    assert!(!done.get());
}

#[test]
fn timeline_sequence_starts_the_second_clip_later() {
    let first = Rc::new(Cell::new(0.0_f32));
    let second = Rc::new(Cell::new(0.0_f32));
    let first_clone = first.clone();
    let second_clone = second.clone();
    let mut ui = ui_with(move |cx| {
        let a = cx.signal(0.0_f32);
        let b = cx.signal(0.0_f32);
        cx.play(Timeline::sequence([
            Timeline::animate(
                a,
                1.0,
                Transition::tween(Duration::from_millis(100)).easing(Easing::Linear),
            ),
            Timeline::animate(
                b,
                1.0,
                Transition::tween(Duration::from_millis(100)).easing(Easing::Linear),
            ),
        ]));
        let first = first_clone.clone();
        let second = second_clone.clone();
        cx.effect(move || {
            first.set(a.get());
            second.set(b.get());
        });
        column().into_element()
    });
    ui.frame();
    ui.advance(Duration::from_millis(50));
    ui.frame();
    assert!(
        first.get() > 0.3 && first.get() < 0.7,
        "first was {}",
        first.get()
    );
    assert_eq!(second.get(), 0.0);
    ui.advance(Duration::from_millis(150));
    ui.frame();
    assert!((first.get() - 1.0).abs() < 0.01);
    assert!(
        second.get() > 0.3 && second.get() < 0.7,
        "second was {}",
        second.get()
    );
    ui.advance(Duration::from_millis(200));
    ui.frame();
    assert!((second.get() - 1.0).abs() < 0.01);
    assert!(!ui.needs_frame());
}

#[test]
fn layout_animation_moves_a_sibling_over_time() {
    let width = Rc::new(Cell::new(None::<Signal<f32>>));
    let width_clone = width.clone();
    let mut ui = ui_with(move |cx| {
        let width = cx.signal(80.0_f32);
        width_clone.set(Some(width));
        row()
            .layout_animation(Transition::tween(Duration::from_millis(100)).easing(Easing::Linear))
            .child(column().id("lead").height(20).width(move || width.get()))
            .child(column().id("side").size(40, 20))
            .into_element()
    });
    ui.frame();
    let start = ui
        .widgets()
        .into_iter()
        .find(|w| w.test_id.as_deref() == Some("side"))
        .unwrap()
        .bounds
        .x;
    width.get().unwrap().set(160.0);
    ui.update();
    ui.frame();
    ui.advance(Duration::from_millis(50));
    ui.frame();
    let mid = ui
        .widgets()
        .into_iter()
        .find(|w| w.test_id.as_deref() == Some("side"))
        .unwrap()
        .bounds
        .x;
    ui.advance(Duration::from_millis(100));
    ui.frame();
    let end = ui
        .widgets()
        .into_iter()
        .find(|w| w.test_id.as_deref() == Some("side"))
        .unwrap()
        .bounds
        .x;
    assert!(
        end > start + 70.0,
        "side should move right, {start} -> {end}"
    );
    assert!(
        mid > start + 10.0 && mid < end - 10.0,
        "mid layout should sit between {start} and {end}, got {mid}"
    );
}
