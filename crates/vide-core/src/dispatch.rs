//! Routing input through the tree.

use vide_scene::{Point, Rect};

use crate::event::{
    ClickEvent, Event, InputEvent, Key as K, KeyEvent, Modifiers, Phase, PointerButton,
    PointerEvent, WheelEvent,
};
use crate::reactive;
use crate::style::WidgetState;
use crate::tree::{Key, PAINT, STYLE, Shared};
use crate::widget::EventCx;

fn set_state(tree: &Shared, key: Key, f: impl FnOnce(&mut WidgetState)) {
    let mut t = tree.borrow_mut();
    if let Some(n) = t.nodes.get_mut(key) {
        let before = n.state;
        f(&mut n.state);
        if n.state != before {
            t.mark(key, STYLE | PAINT);
        }
    }
}

fn local(rect: Rect, p: Point) -> Point {
    Point::new(p.x - rect.x, p.y - rect.y)
}

#[derive(Default)]
struct Outcome {
    stopped: bool,
    prevented: bool,
}

/// Delivers an event to one widget. Returns `false` to stop propagation.
fn deliver(
    tree: &Shared,
    target: Key,
    key: Key,
    phase: Phase,
    make: &dyn Fn(Rect) -> Event,
    out: &mut Outcome,
) {
    let (mut cx, mut handlers, mut widget, scope) = {
        let mut t = tree.borrow_mut();
        let (tid, cid) = (t.wid(target), t.wid(key));
        let text = t.text.clone();
        let Some(n) = t.nodes.get_mut(key) else {
            return;
        };
        if n.fragment {
            return;
        }
        let cx = EventCx {
            target: tid,
            current: cid,
            phase,
            bounds: n.rect,
            state: n.state,
            stopped: false,
            prevented: false,
            capture: None,
            focus: false,
            dirty: 0,
            text,
        };
        let widget = if phase == Phase::Bubble {
            n.widget.take()
        } else {
            None
        };
        (cx, std::mem::take(&mut n.handlers), widget, n.scope.0)
    };
    let event = make(cx.bounds);
    reactive::in_scope(scope, || {
        if let Some(w) = widget.as_mut() {
            w.event(&mut cx, &event);
        }
        for (p, h) in &mut handlers {
            if *p == phase {
                h(&mut cx, &event);
            }
        }
    });
    {
        let mut t = tree.borrow_mut();
        if let Some(n) = t.nodes.get_mut(key) {
            handlers.append(&mut n.handlers);
            n.handlers = std::mem::take(&mut handlers);
            if widget.is_some() {
                n.widget = widget.take();
            }
            if cx.dirty != 0 {
                t.mark(key, cx.dirty);
            }
            match cx.capture {
                Some(true) => t.captured = Some(key),
                Some(false) if t.captured == Some(key) => t.captured = None,
                _ => {}
            }
        }
    }
    drop(handlers);
    drop(widget);
    if cx.focus {
        set_focus(tree, Some(key), false);
    }
    out.stopped |= cx.stopped;
    out.prevented |= cx.prevented;
}

fn propagate(tree: &Shared, target: Key, make: impl Fn(Rect) -> Event) -> Outcome {
    let mut out = Outcome::default();
    let path = tree.borrow().path(target);
    for &k in &path {
        deliver(tree, target, k, Phase::Capture, &make, &mut out);
        if out.stopped {
            return out;
        }
    }
    for &k in path.iter().rev() {
        deliver(tree, target, k, Phase::Bubble, &make, &mut out);
        if out.stopped {
            break;
        }
    }
    out
}

fn direct(tree: &Shared, key: Key, event: Event) {
    deliver(
        tree,
        key,
        key,
        Phase::Bubble,
        &|_| event.clone(),
        &mut Outcome::default(),
    );
}

pub(crate) fn set_focus(tree: &Shared, key: Option<Key>, visible: bool) {
    let old = {
        let mut t = tree.borrow_mut();
        if let Some(k) = key
            && !t.can_focus(k)
        {
            return;
        }
        let old = t.focused;
        t.focused = key;
        t.focus_visible = visible && key.is_some();
        old
    };
    if old == key {
        if let Some(k) = key {
            set_state(tree, k, |s| s.focus_visible = visible);
        }
        return;
    }
    if let Some(k) = old {
        set_state(tree, k, |s| {
            s.focused = false;
            s.focus_visible = false;
        });
        direct(tree, k, Event::FocusLost);
    }
    if let Some(k) = key {
        set_state(tree, k, |s| {
            s.focused = true;
            s.focus_visible = visible;
        });
        direct(tree, k, Event::FocusGained);
    }
}

/// Applies focus requests and drops focus from unusable widgets.
pub(crate) fn settle_focus(tree: &Shared) {
    let pending = std::mem::take(&mut tree.borrow_mut().pending_focus);
    for (k, visible) in pending {
        set_focus(tree, k, visible);
    }
    let stale = {
        let t = tree.borrow();
        t.focused.is_some_and(|k| !t.can_focus(k))
    };
    if stale {
        set_focus(tree, None, false);
    }
}

fn move_focus(tree: &Shared, backward: bool) {
    let next = {
        let t = tree.borrow();
        let order: Vec<Key> = t.walk().into_iter().filter(|&k| t.can_focus(k)).collect();
        if order.is_empty() {
            return;
        }
        let n = order.len();
        let at = t.focused.and_then(|f| order.iter().position(|&k| k == f));
        let i = match (at, backward) {
            (None, false) => 0,
            (None, true) => n - 1,
            (Some(i), false) => (i + 1) % n,
            (Some(i), true) => (i + n - 1) % n,
        };
        order[i]
    };
    set_focus(tree, Some(next), true);
}

pub(crate) fn update_hover(tree: &Shared) {
    let (old, new) = {
        let mut t = tree.borrow_mut();
        let new = t
            .pointer
            .and_then(|p| t.hit(p))
            .map(|k| t.path(k))
            .unwrap_or_default();
        if new == t.hovered {
            return;
        }
        (std::mem::replace(&mut t.hovered, new.clone()), new)
    };
    for &k in old.iter().rev().filter(|k| !new.contains(k)) {
        set_state(tree, k, |s| s.hovered = false);
        direct(tree, k, Event::PointerLeave);
    }
    for &k in new.iter().filter(|k| !old.contains(k)) {
        set_state(tree, k, |s| s.hovered = true);
        direct(tree, k, Event::PointerEnter);
    }
}

fn pointer_target(tree: &Shared) -> Option<(Key, Point, Modifiers)> {
    let t = tree.borrow();
    let p = t.pointer?;
    let target = t.captured.or_else(|| t.hit(p))?;
    // A disabled widget swallows pointer input.
    t.is_enabled(target).then_some((target, p, t.modifiers))
}

fn pointer_event(
    rect: Rect,
    p: Point,
    button: PointerButton,
    modifiers: Modifiers,
) -> PointerEvent {
    PointerEvent {
        position: local(rect, p),
        window_position: p,
        button,
        modifiers,
    }
}

fn activate_window_control(tree: &Shared, key: Key) {
    let control = {
        let t = tree.borrow();
        t.path(key)
            .into_iter()
            .rev()
            .find_map(|k| t.nodes.get(k).and_then(|n| n.window_control))
    };
    let Some(control) = control else { return };
    let command = match control {
        crate::chrome::WindowControl::Minimize => crate::chrome::WindowCommand::Minimize,
        crate::chrome::WindowControl::Maximize => crate::chrome::WindowCommand::ToggleMaximize,
        crate::chrome::WindowControl::Close => crate::chrome::WindowCommand::Close,
    };
    let mut t = tree.borrow_mut();
    t.window_command = Some(command);
    t.needs_frame = true;
}

fn clickable_ancestor(tree: &Shared, key: Key) -> Option<Key> {
    let t = tree.borrow();
    t.path(key)
        .into_iter()
        .rev()
        .find(|&k| t.nodes[k].clickable)
}

fn end_press(tree: &Shared) -> Option<(Key, PointerButton)> {
    let pressed = tree.borrow_mut().pressed.take()?;
    if let Some(c) = clickable_ancestor(tree, pressed.0) {
        set_state(tree, c, |s| s.pressed = false);
    }
    set_state(tree, pressed.0, |s| s.pressed = false);
    Some(pressed)
}

fn run_shortcut(tree: &Shared, target: Key, key: K, modifiers: Modifiers) -> bool {
    let (path, convention) = {
        let t = tree.borrow();
        let mut path = t.path(target);
        if target == t.root {
            // With nothing focused, shortcuts on top-level widgets apply.
            path.extend(t.nodes[t.root].layout_children.iter().copied());
        }
        (path, t.convention)
    };
    for k in path.into_iter().rev() {
        let (mut list, scope) = {
            let mut t = tree.borrow_mut();
            if !t.is_enabled(k) || !t.is_visible(k) {
                continue;
            }
            let n = &mut t.nodes[k];
            if !n
                .shortcuts
                .iter()
                .any(|(s, _)| s.matches(key, modifiers, convention))
            {
                continue;
            }
            (std::mem::take(&mut n.shortcuts), n.scope.0)
        };
        if let Some((_, f)) = list
            .iter_mut()
            .find(|(s, _)| s.matches(key, modifiers, convention))
        {
            reactive::in_scope(scope, f);
        }
        if let Some(n) = tree.borrow_mut().nodes.get_mut(k) {
            n.shortcuts = list;
        }
        return true;
    }
    false
}

pub(crate) fn dispatch(tree: &Shared, input: InputEvent) {
    let _hold = reactive::hold();
    match input {
        InputEvent::PointerMoved(p) => {
            if !p.x.is_finite() || !p.y.is_finite() {
                return;
            }
            tree.borrow_mut().pointer = Some(p);
            update_hover(tree);
            if let Some((target, p, m)) = pointer_target(tree) {
                let b = tree
                    .borrow()
                    .pressed
                    .map_or(PointerButton::Primary, |(_, b)| b);
                propagate(tree, target, |r| {
                    Event::PointerMove(pointer_event(r, p, b, m))
                });
            }
        }
        InputEvent::PointerLeft => {
            if tree.borrow().captured.is_none() {
                tree.borrow_mut().pointer = None;
                update_hover(tree);
            }
        }
        InputEvent::PointerDown(button) => {
            let Some((target, p, m)) = pointer_target(tree) else {
                return;
            };
            let out = propagate(tree, target, |r| {
                Event::PointerDown(pointer_event(r, p, button, m))
            });
            if !tree.borrow().nodes.contains_key(target) {
                return;
            }
            end_press(tree);
            tree.borrow_mut().pressed = Some((target, button));
            if button == PointerButton::Primary {
                let c = clickable_ancestor(tree, target).unwrap_or(target);
                set_state(tree, c, |s| s.pressed = true);
                if !out.prevented {
                    let focus = {
                        let t = tree.borrow();
                        t.path(target).into_iter().rev().find(|&k| t.can_focus(k))
                    };
                    set_focus(tree, focus, false);
                }
            }
        }
        InputEvent::PointerUp(button) => {
            let pressed = end_press(tree);
            let (captured, p, m, hit) = {
                let mut t = tree.borrow_mut();
                let hit = t.pointer.and_then(|p| t.hit(p));
                (t.captured.take(), t.pointer, t.modifiers, hit)
            };
            let Some(p) = p else { return };
            if let Some(target) = captured.or(hit)
                && tree.borrow().is_enabled(target)
            {
                propagate(tree, target, |r| {
                    Event::PointerUp(pointer_event(r, p, button, m))
                });
            }
            if let Some((down, PointerButton::Primary)) = pressed
                && button == PointerButton::Primary
                && tree.borrow().nodes.contains_key(down)
            {
                let click = match (clickable_ancestor(tree, down), hit) {
                    (Some(c), Some(h)) if tree.borrow().path(h).contains(&c) => Some(c),
                    (None, Some(h)) => {
                        // Plain widgets: click the nearest shared ancestor.
                        let t = tree.borrow();
                        let (a, b) = (t.path(down), t.path(h));
                        a.iter()
                            .zip(&b)
                            .take_while(|(x, y)| x == y)
                            .last()
                            .map(|(x, _)| *x)
                    }
                    _ => None,
                };
                if let Some(c) = click
                    && tree.borrow().is_enabled(c)
                {
                    propagate(tree, c, |r| {
                        Event::Click(ClickEvent {
                            position: local(r, p),
                            modifiers: m,
                            keyboard: false,
                        })
                    });
                    activate_window_control(tree, c);
                }
            }
            update_hover(tree);
        }
        InputEvent::Wheel(delta) => {
            if let Some((target, p, m)) = pointer_target(tree) {
                let out = propagate(tree, target, |r| {
                    Event::Wheel(WheelEvent {
                        delta,
                        position: local(r, p),
                        modifiers: m,
                    })
                });
                if !out.prevented && !out.stopped {
                    scroll_from(tree, target, delta);
                }
            }
        }
        InputEvent::Text(text) => {
            let target = tree.borrow().focused.unwrap_or(tree.borrow().root);
            propagate(tree, target, |_| Event::TextInput(text.clone()));
        }
        InputEvent::Ime(ime) => {
            let target = tree.borrow().focused.unwrap_or(tree.borrow().root);
            propagate(tree, target, |_| Event::Ime(ime.clone()));
        }
        InputEvent::ModifiersChanged(m) => tree.borrow_mut().modifiers = m,
        InputEvent::KeyDown { key, repeat } => {
            let (target, modifiers) = {
                let t = tree.borrow();
                (t.focused.unwrap_or(t.root), t.modifiers)
            };
            let event = KeyEvent {
                key,
                modifiers,
                repeat,
            };
            let out = propagate(tree, target, |_| Event::KeyDown(event));
            if out.prevented || run_shortcut(tree, target, key, modifiers) {
                return;
            }
            let shift_only = Modifiers {
                shift: true,
                ..Modifiers::NONE
            };
            match key {
                K::Tab if modifiers.is_empty() || modifiers == shift_only => {
                    move_focus(tree, modifiers.shift);
                }
                K::Enter | K::Space if modifiers.is_empty() && !repeat => {
                    let center = {
                        let t = tree.borrow();
                        t.nodes
                            .get(target)
                            .filter(|n| n.clickable && t.focused == Some(target))
                            .map(|n| Point::new(n.rect.width / 2.0, n.rect.height / 2.0))
                    };
                    if let Some(position) = center {
                        set_focus(tree, Some(target), true);
                        propagate(tree, target, |_| {
                            Event::Click(ClickEvent {
                                position,
                                modifiers,
                                keyboard: true,
                            })
                        });
                        activate_window_control(tree, target);
                    }
                }
                _ => {}
            }
        }
        InputEvent::KeyUp(key) => {
            let (target, modifiers) = {
                let t = tree.borrow();
                (t.focused.unwrap_or(t.root), t.modifiers)
            };
            let event = KeyEvent {
                key,
                modifiers,
                repeat: false,
            };
            propagate(tree, target, |_| Event::KeyUp(event));
        }
        InputEvent::WindowFocus(focused) => {
            if !focused {
                end_press(tree);
                let mut t = tree.borrow_mut();
                t.captured = None;
                t.modifiers = Modifiers::NONE;
            }
        }
        InputEvent::FilesDropped(paths) => {
            let root = tree.borrow().root;
            propagate(tree, root, |_| Event::FilesDropped(paths.clone()));
        }
    }
}

fn scroll_from(tree: &Shared, start: Key, delta: Point) {
    let chain = tree.borrow().path(start);
    for key in chain.into_iter().rev() {
        let mut t = tree.borrow_mut();
        let Some(node) = t.nodes.get_mut(key) else {
            continue;
        };
        if !node.layout.scroll {
            continue;
        }
        let pad = node.computed.padding;
        let view_w = (node.rect.width - pad.left - pad.right).max(0.0);
        let view_h = (node.rect.height - pad.top - pad.bottom).max(0.0);
        let max_x = (node.content_size.width - view_w).max(0.0);
        let max_y = (node.content_size.height - view_h).max(0.0);
        if max_x <= 0.0 && max_y <= 0.0 {
            continue;
        }
        let before = node.scroll;
        node.scroll.x = (node.scroll.x + delta.x).clamp(0.0, max_x);
        node.scroll.y = (node.scroll.y + delta.y).clamp(0.0, max_y);
        if node.scroll != before {
            t.mark(key, crate::tree::COMPOSE | crate::tree::PAINT);
            // Children moved, so their composed bounds must be refreshed.
            t.needs_frame = true;
            return;
        }
    }
}
