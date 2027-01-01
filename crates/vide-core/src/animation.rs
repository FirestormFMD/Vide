//! Transitions, signal animation, enter and exit, and layout motion.

use std::cell::Cell;
use std::fmt;
use std::rc::Rc;
use std::time::Duration;

use vide_anim::{Animatable, Easing, Repeat, Spring, SpringMotion, Tween};
use vide_scene::{Brush, Corners, Point};

use crate::cx::Cx;
use crate::element::Builder;
use crate::reactive::Signal;
use crate::style::Style;
use crate::tree::{COMPOSE, Key, PAINT, Shared, WidgetId};

type CompleteFn = Box<dyn FnOnce()>;
type AnyWrite = Box<dyn FnMut(&dyn std::any::Any)>;
type SpringRetarget = Box<dyn FnMut(&dyn std::any::Any) -> bool>;
type TweenSample = Box<dyn Fn(Duration) -> Box<dyn std::any::Any>>;
type TweenDone = Box<dyn Fn(Duration) -> bool>;
type SpringSample = Box<dyn FnMut(f32, bool) -> (Box<dyn std::any::Any>, bool)>;

/// How a property moves from its current value to a new one.
///
/// ```
/// use std::time::Duration;
/// use vide_core::Transition;
///
/// let fade = Transition::ease_out(Duration::from_millis(180));
/// assert!(fade.is_tween());
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transition {
    kind: TransitionKind,
    delay: Duration,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum TransitionKind {
    Tween { duration: Duration, easing: Easing },
    Spring(Spring),
}

impl Transition {
    /// A tween with the default CSS `ease` curve.
    pub fn tween(duration: Duration) -> Self {
        Self {
            kind: TransitionKind::Tween {
                duration,
                easing: Easing::Ease,
            },
            delay: Duration::ZERO,
        }
    }

    /// A tween that slows down at the end.
    pub fn ease_out(duration: Duration) -> Self {
        Self::tween(duration).easing(Easing::EaseOut)
    }

    /// A tween that slows down at the start.
    pub fn ease_in(duration: Duration) -> Self {
        Self::tween(duration).easing(Easing::EaseIn)
    }

    /// A snappy spring. Interruptions keep the current velocity.
    pub fn spring() -> Self {
        Self::with_spring(Spring::snappy())
    }

    /// A spring with custom parameters.
    pub fn with_spring(spring: Spring) -> Self {
        Self {
            kind: TransitionKind::Spring(spring),
            delay: Duration::ZERO,
        }
    }

    /// Waits before the motion starts.
    pub fn delay(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }

    /// Sets the easing curve of a tween. Springs ignore this.
    pub fn easing(mut self, easing: Easing) -> Self {
        if let TransitionKind::Tween { duration, .. } = self.kind {
            self.kind = TransitionKind::Tween { duration, easing };
        }
        self
    }

    /// Returns `true` for duration-based tweens.
    pub fn is_tween(self) -> bool {
        matches!(self.kind, TransitionKind::Tween { .. })
    }
}

impl Default for Transition {
    fn default() -> Self {
        Self::ease_out(Duration::from_millis(180))
    }
}

/// Controls a running animation.
///
/// Dropping the handle leaves the animation running. [`cancel`](Self::cancel)
/// stops it at the current value. [`finish`](Self::finish) jumps to the end.
#[derive(Clone)]
pub struct AnimationHandle {
    cancelled: Rc<Cell<bool>>,
    finished: Rc<Cell<bool>>,
    finish_now: Rc<Cell<bool>>,
    on_complete: Rc<std::cell::RefCell<Option<CompleteFn>>>,
}

impl fmt::Debug for AnimationHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AnimationHandle")
            .field("cancelled", &self.cancelled.get())
            .field("finished", &self.finished.get())
            .finish()
    }
}

impl AnimationHandle {
    fn new() -> Self {
        Self {
            cancelled: Rc::new(Cell::new(false)),
            finished: Rc::new(Cell::new(false)),
            finish_now: Rc::new(Cell::new(false)),
            on_complete: Rc::new(std::cell::RefCell::new(None)),
        }
    }

    fn idle() -> Self {
        let handle = Self::new();
        handle.finished.set(true);
        handle
    }

    /// Stops the animation at its current value. Completion callbacks do not run.
    pub fn cancel(&self) {
        self.cancelled.set(true);
    }

    /// Jumps to the end value and runs the completion callback.
    pub fn finish(&self) {
        self.finish_now.set(true);
    }

    /// Runs `f` when the animation finishes on its own or through [`finish`](Self::finish).
    pub fn on_complete(self, f: impl FnOnce() + 'static) -> Self {
        *self.on_complete.borrow_mut() = Some(Box::new(f));
        self
    }

    /// Returns `true` after the animation has finished or been cancelled.
    pub fn is_done(&self) -> bool {
        self.finished.get() || self.cancelled.get()
    }
}

type StartClip = Rc<dyn Fn(&Cx) -> AnimationHandle>;

type DueClip = (StartClip, Duration);

/// A sequence or parallel group of animations bound to signals.
///
/// ```
/// use std::time::Duration;
/// use vide_core::{Cx, Timeline, Transition};
///
/// let cx = Cx::new();
/// let x = cx.signal(0.0_f32);
/// let _timeline = Timeline::animate(x, 10.0, Transition::tween(Duration::from_millis(100)));
/// ```
pub struct Timeline {
    inner: vide_anim::Timeline,
    clips: Vec<Clip>,
}

enum Clip {
    Animate(StartClip),
    Nested(Timeline),
}

impl fmt::Debug for Timeline {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Timeline").finish_non_exhaustive()
    }
}

impl Timeline {
    /// Animates `signal` toward `to`.
    pub fn animate<T: Animatable>(signal: Signal<T>, to: T, transition: Transition) -> Self {
        Self {
            inner: vide_anim::Timeline::clip(planned_duration(transition)),
            clips: vec![Clip::Animate(Rc::new(move |cx| {
                cx.animate(signal, to.clone(), transition)
            }))],
        }
    }

    /// Waits for `delay`.
    pub fn wait(delay: Duration) -> Self {
        Self {
            inner: vide_anim::Timeline::clip(delay),
            clips: Vec::new(),
        }
    }

    /// Plays children one after another.
    pub fn sequence(children: impl IntoIterator<Item = Timeline>) -> Self {
        let children: Vec<_> = children.into_iter().collect();
        Self {
            inner: vide_anim::Timeline::sequence(children.iter().map(|c| c.inner.clone())),
            clips: children.into_iter().map(Clip::Nested).collect(),
        }
    }

    /// Plays children together.
    pub fn parallel(children: impl IntoIterator<Item = Timeline>) -> Self {
        let children: Vec<_> = children.into_iter().collect();
        Self {
            inner: vide_anim::Timeline::parallel(children.iter().map(|c| c.inner.clone())),
            clips: children.into_iter().map(Clip::Nested).collect(),
        }
    }

    /// Plays children in parallel, each delayed by `gap` after the previous.
    pub fn stagger(children: impl IntoIterator<Item = Timeline>, gap: Duration) -> Self {
        Self::parallel(
            children
                .into_iter()
                .enumerate()
                .map(|(i, child)| child.delay(gap.saturating_mul(i as u32))),
        )
    }

    /// Waits before this timeline starts.
    pub fn delay(mut self, delay: Duration) -> Self {
        self.inner = self.inner.delay(delay);
        self
    }

    /// Repeats the timeline.
    pub fn repeat(mut self, repeat: Repeat) -> Self {
        self.inner = self.inner.repeat(repeat);
        self
    }
}

fn planned_duration(transition: Transition) -> Duration {
    match transition.kind {
        TransitionKind::Tween { duration, .. } => transition.delay.saturating_add(duration),
        TransitionKind::Spring(_) => transition.delay.saturating_add(Duration::from_millis(600)),
    }
}

pub(crate) struct Animations {
    tracks: Vec<Track>,
    last: Duration,
    /// When set, a timeline clip starts as if the clock were this instant.
    clip_origin: Option<Duration>,
}

impl Default for Animations {
    fn default() -> Self {
        Self {
            tracks: Vec::new(),
            last: Duration::ZERO,
            clip_origin: None,
        }
    }
}

enum Track {
    Signal(SignalTrack),
    Property(Box<PropertyTrack>),
    Player(TimelinePlayer),
}

struct SignalTrack {
    handle: AnimationHandle,
    signal_key: u64,
    delay_until: Duration,
    spring_at: Duration,
    motion: Motion,
    write: AnyWrite,
    finish_write: Box<dyn FnMut()>,
    retarget_spring: Option<SpringRetarget>,
    set_finish: AnyWrite,
}

enum Motion {
    Tween {
        start: Duration,
        sample: TweenSample,
        done: TweenDone,
    },
    Spring {
        sample: SpringSample,
    },
}

struct PropertyTrack {
    key: Key,
    kind: PropertyKind,
    handle: AnimationHandle,
    delay_until: Duration,
    started_at: Duration,
    transition: Transition,
    from_f32: f32,
    to_f32: f32,
    from_point: Point,
    to_point: Point,
    from_style: Option<Style>,
    to_style: Option<Style>,
    spring_f32: Option<SpringMotion<f32>>,
    spring_point: Option<SpringMotion<Point>>,
}

struct PropertySpec {
    key: Key,
    kind: PropertyKind,
    transition: Transition,
    from_f32: f32,
    to_f32: f32,
    from_point: Point,
    to_point: Point,
    from_style: Option<Style>,
    to_style: Option<Style>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PropertyKind {
    Opacity,
    Offset,
    LayoutShift,
    Style,
}

struct TimelinePlayer {
    handle: AnimationHandle,
    started: Duration,
    timeline: Timeline,
    started_clips: Vec<bool>,
    handles: Vec<AnimationHandle>,
    cx: Cx,
    iteration: u32,
}

impl Animations {
    pub fn active(&self) -> bool {
        self.tracks.iter().any(|track| match track {
            Track::Signal(t) => !t.handle.is_done(),
            Track::Property(t) => !t.handle.is_done(),
            Track::Player(t) => !t.handle.is_done(),
        })
    }
}

pub(crate) fn start_signal<T: Animatable>(
    tree: &Shared,
    signal: Signal<T>,
    to: T,
    transition: Transition,
) -> AnimationHandle {
    let (now, reduced) = {
        let t = tree.borrow();
        (t.animations.clip_origin.unwrap_or(t.now), t.reduced_motion)
    };
    if reduced {
        signal.set(to);
        return AnimationHandle::idle();
    }
    let Some(from) = signal.try_get() else {
        return AnimationHandle::idle();
    };
    if let Some(handle) = retarget_signal(tree, signal, to.clone(), transition) {
        return handle;
    }
    if from == to && transition.delay.is_zero() {
        return AnimationHandle::idle();
    }
    let handle = AnimationHandle::new();
    let write_signal = signal;
    let finish_to = Rc::new(std::cell::RefCell::new(to.clone()));
    let finish_to_write = finish_to.clone();
    let finish_to_set = finish_to.clone();
    let (motion, retarget_spring) = match transition.kind {
        TransitionKind::Tween { duration, easing } => {
            let tween = Tween::new(from, to).duration(duration).easing(easing);
            let sample_tween = tween.clone();
            (
                Motion::Tween {
                    start: now.saturating_add(transition.delay),
                    sample: Box::new(move |elapsed| Box::new(sample_tween.sample(elapsed))),
                    done: Box::new(move |elapsed| tween.finished(elapsed)),
                },
                None,
            )
        }
        TransitionKind::Spring(spring) => {
            let motion = Rc::new(std::cell::RefCell::new(SpringMotion::new(from, to)));
            let motion_tick = motion.clone();
            let motion_retarget = motion.clone();
            (
                Motion::Spring {
                    sample: Box::new(move |dt, finish| {
                        let mut motion = motion_tick.borrow_mut();
                        if finish {
                            let target = motion.target();
                            motion.snap(target);
                            (Box::new(motion.value()), false)
                        } else {
                            let moving = motion.advance(spring, dt);
                            (Box::new(motion.value()), moving)
                        }
                    }),
                },
                Some(Box::new(move |target: &dyn std::any::Any| {
                    let Some(target) = target.downcast_ref::<T>() else {
                        return false;
                    };
                    motion_retarget.borrow_mut().retarget(target.clone());
                    true
                })
                    as Box<dyn FnMut(&dyn std::any::Any) -> bool>),
            )
        }
    };
    let mut t = tree.borrow_mut();
    t.animations.tracks.push(Track::Signal(SignalTrack {
        handle: handle.clone(),
        signal_key: signal.raw_key(),
        delay_until: now.saturating_add(transition.delay),
        spring_at: now,
        motion,
        write: Box::new(move |value| {
            if let Some(v) = value.downcast_ref::<T>() {
                write_signal.set_if_changed(v.clone());
            }
        }),
        finish_write: Box::new(move || signal.set(finish_to_write.borrow().clone())),
        retarget_spring,
        set_finish: Box::new(move |value| {
            if let Some(v) = value.downcast_ref::<T>() {
                *finish_to_set.borrow_mut() = v.clone();
            }
        }),
    }));
    t.needs_frame = true;
    handle
}

fn retarget_signal<T: Animatable>(
    tree: &Shared,
    signal: Signal<T>,
    to: T,
    transition: Transition,
) -> Option<AnimationHandle> {
    let key = signal.raw_key();
    let mut t = tree.borrow_mut();
    let index = t.animations.tracks.iter().position(
        |track| matches!(track, Track::Signal(s) if s.signal_key == key && !s.handle.is_done()),
    )?;
    let Track::Signal(track) = &mut t.animations.tracks[index] else {
        return None;
    };
    let spring_to_spring =
        matches!(transition.kind, TransitionKind::Spring(_)) && track.retarget_spring.is_some();
    if spring_to_spring {
        let retargeted = track
            .retarget_spring
            .as_mut()
            .is_some_and(|retarget| retarget(&to));
        if retargeted {
            (track.set_finish)(&to);
            let handle = track.handle.clone();
            t.needs_frame = true;
            return Some(handle);
        }
    }
    track.handle.cancelled.set(true);
    track.handle.finished.set(true);
    None
}

pub(crate) fn play_timeline(tree: &Shared, cx: &Cx, timeline: Timeline) -> AnimationHandle {
    if tree.borrow().reduced_motion {
        snap_timeline(cx, &timeline);
        return AnimationHandle::idle();
    }
    let handle = AnimationHandle::new();
    let now = tree.borrow().now;
    let clip_count = clip_slots(&timeline).max(1);
    tree.borrow_mut()
        .animations
        .tracks
        .push(Track::Player(TimelinePlayer {
            handle: handle.clone(),
            started: now,
            timeline,
            started_clips: vec![false; clip_count],
            handles: Vec::new(),
            cx: cx.clone(),
            iteration: 0,
        }));
    tree.borrow_mut().needs_frame = true;
    handle
}

fn clip_slots(timeline: &Timeline) -> usize {
    timeline.clips.iter().fold(0, |n, clip| {
        n + match clip {
            Clip::Animate(_) => 1,
            Clip::Nested(child) => clip_slots(child).max(1),
        }
    })
}

fn snap_timeline(cx: &Cx, timeline: &Timeline) {
    for clip in &timeline.clips {
        match clip {
            Clip::Animate(start) => {
                start(cx).finish();
            }
            Clip::Nested(child) => snap_timeline(cx, child),
        }
    }
}

pub(crate) fn set_opacity(tree: &Shared, id: WidgetId, opacity: f32) {
    let opacity = if opacity.is_nan() {
        1.0
    } else {
        opacity.clamp(0.0, 1.0)
    };
    let mut t = tree.borrow_mut();
    let Some(node) = t.nodes.get_mut(id.key) else {
        return;
    };
    node.opacity_target = opacity;
    let transition = node.transition;
    let current = node.style.opacity;
    let entered = node.entered;
    let reduced = t.reduced_motion;
    drop(t);
    if let Some(transition) = transition
        && !reduced
        && entered
        && (current - opacity).abs() > f32::EPSILON
    {
        start_property(
            tree,
            PropertySpec {
                key: id.key,
                kind: PropertyKind::Opacity,
                transition,
                from_f32: current,
                to_f32: opacity,
                from_point: Point::ZERO,
                to_point: Point::ZERO,
                from_style: None,
                to_style: None,
            },
        );
        return;
    }
    let mut t = tree.borrow_mut();
    if let Some(node) = t.nodes.get_mut(id.key) {
        node.style.opacity = opacity;
        t.mark(id.key, COMPOSE);
    }
}

pub(crate) fn set_offset(tree: &Shared, id: WidgetId, offset: Point) {
    let offset = Point::new(crate::style::sane(offset.x), crate::style::sane(offset.y));
    let mut t = tree.borrow_mut();
    let Some(node) = t.nodes.get_mut(id.key) else {
        return;
    };
    node.offset_target = offset;
    let transition = node.transition;
    let current = node.style.offset;
    let entered = node.entered;
    let reduced = t.reduced_motion;
    drop(t);
    if let Some(transition) = transition
        && !reduced
        && entered
        && current != offset
    {
        start_property(
            tree,
            PropertySpec {
                key: id.key,
                kind: PropertyKind::Offset,
                transition,
                from_f32: 0.0,
                to_f32: 0.0,
                from_point: current,
                to_point: offset,
                from_style: None,
                to_style: None,
            },
        );
        return;
    }
    let mut t = tree.borrow_mut();
    if let Some(node) = t.nodes.get_mut(id.key) {
        node.style.offset = offset;
        t.mark(id.key, COMPOSE);
    }
}

fn start_property(tree: &Shared, spec: PropertySpec) {
    let mut t = tree.borrow_mut();
    start_property_locked(&mut t, spec);
}

fn start_property_locked(tree: &mut crate::tree::Tree, spec: PropertySpec) {
    let PropertySpec {
        key,
        kind,
        transition,
        from_f32,
        to_f32,
        from_point,
        to_point,
        from_style,
        to_style,
    } = spec;
    tree.animations.tracks.retain(|track| match track {
        Track::Property(p) => !(p.key == key && p.kind == kind),
        _ => true,
    });
    let now = tree.now;
    let spring_f32 = match (kind, transition.kind) {
        (PropertyKind::Opacity | PropertyKind::Style, TransitionKind::Spring(_)) => {
            Some(SpringMotion::new(from_f32, to_f32))
        }
        _ => None,
    };
    let spring_point = match (kind, transition.kind) {
        (PropertyKind::Offset | PropertyKind::LayoutShift, TransitionKind::Spring(_)) => {
            Some(SpringMotion::new(from_point, to_point))
        }
        _ => None,
    };
    tree.animations
        .tracks
        .push(Track::Property(Box::new(PropertyTrack {
            key,
            kind,
            handle: AnimationHandle::new(),
            delay_until: now.saturating_add(transition.delay),
            started_at: now.saturating_add(transition.delay),
            transition,
            from_f32,
            to_f32,
            from_point,
            to_point,
            from_style,
            to_style,
            spring_f32,
            spring_point,
        })));
    tree.needs_frame = true;
}

pub(crate) fn apply_resolved_style(tree: &mut crate::tree::Tree, key: Key, target: Style) {
    let (transition, ready, current, reduced) = {
        let node = &tree.nodes[key];
        (
            node.transition,
            node.style_ready,
            node.resolved.clone(),
            tree.reduced_motion,
        )
    };
    let target_changed = tree.nodes[key].style_target.as_ref() != Some(&target);
    tree.nodes[key].style_target = Some(target.clone());
    if transition.is_none() || reduced || !ready {
        tree.nodes[key].resolved = target;
        tree.nodes[key].style_ready = true;
        return;
    }
    if target_changed {
        start_property_locked(
            tree,
            PropertySpec {
                key,
                kind: PropertyKind::Style,
                transition: transition.unwrap(),
                from_f32: 0.0,
                to_f32: 1.0,
                from_point: Point::ZERO,
                to_point: Point::ZERO,
                from_style: Some(current.clone()),
                to_style: Some(target.clone()),
            },
        );
        tree.nodes[key].resolved = current;
    } else if let Some(displayed) = displayed_style(tree, key) {
        tree.nodes[key].resolved = displayed;
    } else {
        tree.nodes[key].resolved = target;
    }
}

fn displayed_style(tree: &crate::tree::Tree, key: Key) -> Option<Style> {
    tree.animations
        .tracks
        .iter()
        .rev()
        .find_map(|track| match track {
            Track::Property(p) if p.key == key && p.kind == PropertyKind::Style => {
                let from = p.from_style.as_ref()?;
                let to = p.to_style.as_ref()?;
                Some(mix_style(from, to, style_amount(p, tree.now)))
            }
            _ => None,
        })
}

fn style_amount(track: &PropertyTrack, now: Duration) -> f32 {
    if now < track.delay_until {
        return 0.0;
    }
    match track.transition.kind {
        TransitionKind::Tween { duration, easing } => {
            if duration.is_zero() {
                1.0
            } else {
                easing.sample(
                    now.saturating_sub(track.started_at).as_secs_f32() / duration.as_secs_f32(),
                )
            }
        }
        TransitionKind::Spring(_) => track
            .spring_f32
            .as_ref()
            .map(SpringMotion::value)
            .unwrap_or(1.0)
            .clamp(0.0, 1.0),
    }
}

pub(crate) fn mix_style(from: &Style, to: &Style, t: f32) -> Style {
    let t = t.clamp(0.0, 1.0);
    Style {
        background: mix_brush(&from.background, &to.background, t),
        border_width: from.border_width + (to.border_width - from.border_width) * t,
        border_color: from.border_color.mix_oklab(to.border_color, t),
        corners: Corners::new(
            mix(from.corners.top_left, to.corners.top_left, t),
            mix(from.corners.top_right, to.corners.top_right, t),
            mix(from.corners.bottom_right, to.corners.bottom_right, t),
            mix(from.corners.bottom_left, to.corners.bottom_left, t),
        ),
        shadow: match (from.shadow, to.shadow) {
            (Some(a), Some(b)) => Some(vide_scene::Shadow {
                rect: b.rect,
                corners: b.corners,
                color: a.color.mix_oklab(b.color, t),
                offset: Point::new(
                    mix(a.offset.x, b.offset.x, t),
                    mix(a.offset.y, b.offset.y, t),
                ),
                blur: mix(a.blur, b.blur, t),
                spread: mix(a.spread, b.spread, t),
                inset: b.inset,
            }),
            _ if t < 1.0 => from.shadow.or(to.shadow),
            _ => to.shadow,
        },
        effects: to.effects.clone(),
        bevel: to.bevel,
        blur: mix(from.blur, to.blur, t),
        backdrop_blur: mix(from.backdrop_blur, to.backdrop_blur, t),
        text_color: from.text_color.mix_oklab(to.text_color, t),
        font_size: mix(from.font_size, to.font_size, t),
        font_weight: if t < 0.5 {
            from.font_weight
        } else {
            to.font_weight
        },
        font_family: to.font_family.clone(),
        theme: to.theme,
    }
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn mix_brush(from: &Brush, to: &Brush, t: f32) -> Brush {
    match (from, to) {
        (Brush::Solid(a), Brush::Solid(b)) => Brush::Solid(a.mix_oklab(*b, t)),
        _ if t < 1.0 => from.clone(),
        _ => to.clone(),
    }
}

pub(crate) fn prepare_enter(tree: &Shared, key: Key) {
    let mut t = tree.borrow_mut();
    let reduced = t.reduced_motion;
    let Some(node) = t.nodes.get_mut(key) else {
        return;
    };
    if node.enter.is_none() || reduced {
        node.entered = true;
        return;
    }
    node.style.opacity = 0.0;
    node.entered = false;
}

fn start_enters(tree: &Shared) {
    let keys: Vec<Key> = tree
        .borrow()
        .nodes
        .iter()
        .filter(|(_, n)| n.enter.is_some() && !n.entered && !n.exiting)
        .map(|(k, _)| k)
        .collect();
    for key in keys {
        let (transition, target, reduced) = {
            let t = tree.borrow();
            let Some(node) = t.nodes.get(key) else {
                continue;
            };
            (node.enter.unwrap(), node.opacity_target, t.reduced_motion)
        };
        if let Some(node) = tree.borrow_mut().nodes.get_mut(key) {
            node.entered = true;
        }
        if reduced {
            if let Some(node) = tree.borrow_mut().nodes.get_mut(key) {
                node.style.opacity = target;
            }
            continue;
        }
        start_property(
            tree,
            PropertySpec {
                key,
                kind: PropertyKind::Opacity,
                transition,
                from_f32: 0.0,
                to_f32: target,
                from_point: Point::ZERO,
                to_point: Point::ZERO,
                from_style: None,
                to_style: None,
            },
        );
    }
}

pub(crate) fn subtree_has_exit(tree: &crate::tree::Tree, key: Key) -> bool {
    let Some(node) = tree.nodes.get(key) else {
        return false;
    };
    node.exit.is_some() || node.children.iter().any(|&c| subtree_has_exit(tree, c))
}

fn first_exit(tree: &crate::tree::Tree, key: Key) -> Option<Transition> {
    let node = tree.nodes.get(key)?;
    node.exit
        .or_else(|| node.children.iter().find_map(|&c| first_exit(tree, c)))
}

/// Starts an exit animation. Returns `true` if removal should wait.
pub(crate) fn begin_exit(tree: &Shared, key: Key) -> bool {
    let (reduced, has_exit, already, current) = {
        let t = tree.borrow();
        (
            t.reduced_motion,
            subtree_has_exit(&t, key),
            t.nodes.get(key).is_some_and(|n| n.exiting),
            t.nodes.get(key).map(|n| n.style.opacity).unwrap_or(1.0),
        )
    };
    if already {
        return true;
    }
    if reduced || !has_exit {
        return false;
    }
    let transition = first_exit(&tree.borrow(), key).unwrap_or_default();
    mark_exiting(tree, key);
    start_property(
        tree,
        PropertySpec {
            key,
            kind: PropertyKind::Opacity,
            transition,
            from_f32: current,
            to_f32: 0.0,
            from_point: Point::ZERO,
            to_point: Point::ZERO,
            from_style: None,
            to_style: None,
        },
    );
    true
}

fn mark_exiting(tree: &Shared, key: Key) {
    let children = {
        let mut t = tree.borrow_mut();
        let Some(node) = t.nodes.get_mut(key) else {
            return;
        };
        node.exiting = true;
        node.children.clone()
    };
    if tree.borrow().focused == Some(key) {
        tree.borrow_mut().focused = None;
    }
    for c in children {
        mark_exiting(tree, c);
    }
}

pub(crate) fn layout_moved(tree: &mut crate::tree::Tree, key: Key, ancestor_animates: bool) {
    let children = tree.nodes[key].children.clone();
    let self_animates = ancestor_animates || tree.nodes[key].layout_animation.is_some();
    if !tree.nodes[key].fragment {
        let loc = Point::new(
            tree.nodes[key].computed.location.x,
            tree.nodes[key].computed.location.y,
        );
        let previous = tree.nodes[key].layout_pos;
        tree.nodes[key].layout_pos = Some(loc);
        let moved = previous
            .is_some_and(|prev| (prev.x - loc.x).abs() > 0.5 || (prev.y - loc.y).abs() > 0.5);
        if self_animates && moved && !tree.reduced_motion {
            let prev = previous.unwrap();
            let visual = Point::new(
                prev.x + tree.nodes[key].layout_shift.x,
                prev.y + tree.nodes[key].layout_shift.y,
            );
            let delta = Point::new(visual.x - loc.x, visual.y - loc.y);
            if delta.x.abs() > 0.5 || delta.y.abs() > 0.5 {
                tree.nodes[key].layout_shift = delta;
                let transition = tree.nodes[key]
                    .layout_animation
                    .or_else(|| ancestor_transition(tree, key))
                    .unwrap_or_default();
                start_property_locked(
                    tree,
                    PropertySpec {
                        key,
                        kind: PropertyKind::LayoutShift,
                        transition,
                        from_f32: 0.0,
                        to_f32: 0.0,
                        from_point: delta,
                        to_point: Point::ZERO,
                        from_style: None,
                        to_style: None,
                    },
                );
            }
        }
    }
    for c in children {
        layout_moved(tree, c, self_animates);
    }
}

fn ancestor_transition(tree: &crate::tree::Tree, key: Key) -> Option<Transition> {
    let mut at = tree.nodes.get(key).and_then(|n| n.parent);
    while let Some(k) = at {
        if let Some(t) = tree.nodes.get(k).and_then(|n| n.layout_animation) {
            return Some(t);
        }
        at = tree.nodes.get(k).and_then(|n| n.parent);
    }
    None
}

/// Advances every animation to the tree clock.
pub(crate) fn tick(tree: &Shared) {
    let (now, dt) = {
        let mut t = tree.borrow_mut();
        let now = t.now;
        // Springs integrate elapsed time. Tests may jump the clock by more
        // than one frame, so pass the full step and let the spring subdivide.
        let dt = now.saturating_sub(t.animations.last).as_secs_f32();
        t.animations.last = now;
        (now, dt)
    };
    start_enters(tree);
    start_due_timeline_clips(tree, now);
    let mut completions: Vec<Box<dyn FnOnce()>> = Vec::new();
    let mut remove_keys: Vec<Key> = Vec::new();
    {
        let mut t = tree.borrow_mut();
        let mut i = 0;
        while i < t.animations.tracks.len() {
            let done = tick_track(&mut t, i, now, dt, &mut completions, &mut remove_keys);
            if done {
                t.animations.tracks.remove(i);
            } else {
                i += 1;
            }
        }
        if t.animations.active() {
            t.needs_frame = true;
        }
    }
    for key in remove_keys {
        if tree.borrow().nodes.contains_key(key) {
            crate::tree::remove(tree, key);
        }
    }
    flush_pending_shows(tree);
    for done in completions {
        done();
    }
}

fn tick_track(
    tree: &mut crate::tree::Tree,
    index: usize,
    now: Duration,
    dt: f32,
    completions: &mut Vec<Box<dyn FnOnce()>>,
    remove_keys: &mut Vec<Key>,
) -> bool {
    match &tree.animations.tracks[index] {
        Track::Signal(_) => tick_signal(tree, index, now, dt, completions),
        Track::Property(_) => tick_property(tree, index, now, dt, completions, remove_keys),
        Track::Player(_) => tick_player(tree, index, now, completions),
    }
}

fn take_complete(handle: &AnimationHandle, completions: &mut Vec<Box<dyn FnOnce()>>) {
    handle.finished.set(true);
    if let Some(f) = handle.on_complete.borrow_mut().take() {
        completions.push(f);
    }
}

fn tick_signal(
    tree: &mut crate::tree::Tree,
    index: usize,
    now: Duration,
    _dt: f32,
    completions: &mut Vec<Box<dyn FnOnce()>>,
) -> bool {
    let Track::Signal(track) = &mut tree.animations.tracks[index] else {
        return true;
    };
    if track.handle.cancelled.get() {
        track.handle.finished.set(true);
        return true;
    }
    if now < track.delay_until && !track.handle.finish_now.get() {
        return false;
    }
    let finish = track.handle.finish_now.get();
    let finished = match &mut track.motion {
        Motion::Tween {
            start,
            sample,
            done,
            ..
        } => {
            let elapsed = now.saturating_sub(*start);
            let value = sample(elapsed);
            (track.write)(value.as_ref());
            let finished = finish || done(elapsed);
            if finished {
                (track.finish_write)();
            }
            finished
        }
        Motion::Spring { sample } => {
            let spring_dt = now.saturating_sub(track.spring_at).as_secs_f32();
            track.spring_at = now;
            let (value, moving) = sample(spring_dt, finish);
            (track.write)(value.as_ref());
            let finished = finish || !moving;
            if finished {
                (track.finish_write)();
            }
            finished
        }
    };
    if finished {
        take_complete(&track.handle, completions);
        true
    } else {
        tree.needs_frame = true;
        false
    }
}

fn tick_property(
    tree: &mut crate::tree::Tree,
    index: usize,
    now: Duration,
    dt: f32,
    completions: &mut Vec<Box<dyn FnOnce()>>,
    remove_keys: &mut Vec<Key>,
) -> bool {
    let snapshot = {
        let Track::Property(track) = &tree.animations.tracks[index] else {
            return true;
        };
        (
            track.key,
            track.kind,
            track.handle.cancelled.get(),
            track.handle.finish_now.get(),
            track.delay_until,
        )
    };
    let (key, kind, cancelled, finish, delay_until) = snapshot;
    if cancelled || !tree.nodes.contains_key(key) {
        return true;
    }
    if now < delay_until && !finish {
        return false;
    }
    let mut finished = finish;
    match kind {
        PropertyKind::Opacity => {
            let (value, done) = sample_f32(tree, index, now, dt, finish);
            if let Some(node) = tree.nodes.get_mut(key) {
                node.style.opacity = value;
                node.dirty |= COMPOSE;
            }
            finished |= done;
        }
        PropertyKind::Offset => {
            let (value, done) = sample_point(tree, index, now, dt, finish);
            if let Some(node) = tree.nodes.get_mut(key) {
                node.style.offset = value;
                node.dirty |= COMPOSE;
            }
            finished |= done;
        }
        PropertyKind::LayoutShift => {
            let (value, done) = sample_point(tree, index, now, dt, finish);
            if let Some(node) = tree.nodes.get_mut(key) {
                node.layout_shift = value;
                node.dirty |= COMPOSE;
            }
            finished |= done;
        }
        PropertyKind::Style => {
            let (amount, done) = sample_f32(tree, index, now, dt, finish);
            let styles = {
                let Track::Property(track) = &tree.animations.tracks[index] else {
                    return true;
                };
                (track.from_style.clone(), track.to_style.clone())
            };
            if let (Some(from), Some(to), Some(node)) =
                (styles.0, styles.1, tree.nodes.get_mut(key))
            {
                node.resolved = mix_style(&from, &to, amount);
                node.dirty |= PAINT;
            }
            finished |= done;
        }
    }
    tree.needs_frame = true;
    if finished {
        if kind == PropertyKind::Opacity && tree.nodes.get(key).is_some_and(|n| n.exiting) {
            remove_keys.push(key);
        }
        let Track::Property(track) = &tree.animations.tracks[index] else {
            return true;
        };
        take_complete(&track.handle, completions);
        true
    } else {
        false
    }
}

fn sample_f32(
    tree: &mut crate::tree::Tree,
    index: usize,
    now: Duration,
    dt: f32,
    finish: bool,
) -> (f32, bool) {
    let Track::Property(track) = &mut tree.animations.tracks[index] else {
        return (1.0, true);
    };
    let from = track.from_f32;
    let to = track.to_f32;
    let started_at = track.started_at;
    let transition = track.transition;
    if finish {
        return (to, true);
    }
    match transition.kind {
        TransitionKind::Tween { duration, easing } => {
            if duration.is_zero() {
                (to, true)
            } else {
                let t = (now.saturating_sub(started_at).as_secs_f32() / duration.as_secs_f32())
                    .min(1.0);
                (mix(from, to, easing.sample(t)), t >= 1.0)
            }
        }
        TransitionKind::Spring(spring) => {
            let motion = track
                .spring_f32
                .get_or_insert_with(|| SpringMotion::new(from, to));
            let moving = motion.advance(spring, dt);
            (motion.value(), !moving)
        }
    }
}

fn sample_point(
    tree: &mut crate::tree::Tree,
    index: usize,
    now: Duration,
    dt: f32,
    finish: bool,
) -> (Point, bool) {
    let Track::Property(track) = &mut tree.animations.tracks[index] else {
        return (Point::ZERO, true);
    };
    let from = track.from_point;
    let to = track.to_point;
    let started_at = track.started_at;
    let transition = track.transition;
    if finish {
        return (to, true);
    }
    match transition.kind {
        TransitionKind::Tween { duration, easing } => {
            if duration.is_zero() {
                (to, true)
            } else {
                let t = (now.saturating_sub(started_at).as_secs_f32() / duration.as_secs_f32())
                    .min(1.0);
                (Point::lerp(&from, &to, easing.sample(t)), t >= 1.0)
            }
        }
        TransitionKind::Spring(spring) => {
            let motion = track
                .spring_point
                .get_or_insert_with(|| SpringMotion::new(from, to));
            let moving = motion.advance(spring, dt);
            (motion.value(), !moving)
        }
    }
}

fn start_due_timeline_clips(tree: &Shared, now: Duration) {
    let indices: Vec<usize> = tree
        .borrow()
        .animations
        .tracks
        .iter()
        .enumerate()
        .filter_map(|(i, track)| matches!(track, Track::Player(_)).then_some(i))
        .collect();
    for index in indices {
        start_player_clips(tree, index, now);
    }
}

fn start_player_clips(tree: &Shared, index: usize, now: Duration) {
    let (elapsed, finish, cx) = {
        let t = tree.borrow();
        let Some(Track::Player(player)) = t.animations.tracks.get(index) else {
            return;
        };
        if player.handle.cancelled.get() {
            return;
        }
        (
            now.saturating_sub(player.started),
            player.handle.finish_now.get(),
            player.cx.clone(),
        )
    };
    // Collect starters that should fire, then start them without borrowing the tree
    // through the player.
    let mut to_start: Vec<DueClip> = Vec::new();
    {
        let mut t = tree.borrow_mut();
        let Track::Player(player) = &mut t.animations.tracks[index] else {
            return;
        };
        let iteration = player.timeline.inner.iteration_index(elapsed);
        if iteration != player.iteration {
            for handle in &player.handles {
                handle.cancel();
            }
            player.handles.clear();
            player.started_clips.fill(false);
            player.iteration = iteration;
        }
        collect_due_clips(
            &player.timeline,
            elapsed,
            finish,
            true,
            &mut player.started_clips,
            &mut 0,
            &mut to_start,
        );
    }
    let mut handles = Vec::new();
    for (start, clip_elapsed) in to_start {
        tree.borrow_mut().animations.clip_origin = Some(now.saturating_sub(clip_elapsed));
        handles.push(start(&cx));
        tree.borrow_mut().animations.clip_origin = None;
        if finish {
            handles.last().unwrap().finish();
        }
    }
    if let Some(Track::Player(player)) = tree.borrow_mut().animations.tracks.get_mut(index) {
        player.handles.extend(handles);
    }
}

fn collect_due_clips(
    timeline: &Timeline,
    elapsed: Duration,
    finish: bool,
    armed: bool,
    flags: &mut [bool],
    cursor: &mut usize,
    out: &mut Vec<DueClip>,
) {
    let sample = timeline.inner.sample(elapsed);
    let started = armed && (finish || sample.finished || timeline.inner.has_started(elapsed));
    for (i, clip) in timeline.clips.iter().enumerate() {
        match clip {
            Clip::Animate(start) => {
                let slot = *cursor;
                *cursor += 1;
                if slot >= flags.len() || flags[slot] {
                    continue;
                }
                if started {
                    flags[slot] = true;
                    out.push((start.clone(), elapsed));
                }
            }
            Clip::Nested(child) => {
                let child_elapsed = timeline
                    .inner
                    .sample_child(elapsed, i)
                    .map(|s| s.local)
                    .unwrap_or(Duration::ZERO);
                let reached = started
                    && (finish || sample.finished || timeline.inner.child_reached(elapsed, i));
                collect_due_clips(
                    child,
                    child_elapsed,
                    finish || sample.finished,
                    reached,
                    flags,
                    cursor,
                    out,
                );
            }
        }
    }
}

fn tick_player(
    tree: &mut crate::tree::Tree,
    index: usize,
    now: Duration,
    completions: &mut Vec<Box<dyn FnOnce()>>,
) -> bool {
    let Track::Player(player) = &tree.animations.tracks[index] else {
        return true;
    };
    if player.handle.cancelled.get() {
        for handle in &player.handles {
            handle.cancel();
        }
        return true;
    }
    if player.handle.finish_now.get() {
        for handle in &player.handles {
            handle.finish();
        }
    }
    let elapsed = now.saturating_sub(player.started);
    let clips_done = player.handles.iter().all(AnimationHandle::is_done);
    let timeline_done = player.timeline.inner.sample(elapsed).finished;
    if (player.handle.finish_now.get() || timeline_done) && clips_done {
        take_complete(&player.handle, completions);
        true
    } else {
        tree.needs_frame = true;
        false
    }
}

pub(crate) struct PendingShow {
    pub parent: Key,
    pub show: bool,
    pub then: Builder,
    pub otherwise: Option<Builder>,
}

pub(crate) fn queue_show(tree: &Shared, pending: PendingShow) {
    let mut t = tree.borrow_mut();
    t.pending_shows.retain(|p| p.parent != pending.parent);
    t.pending_shows.push(pending);
}

pub(crate) fn flush_pending_shows(tree: &Shared) {
    loop {
        let next = {
            let t = tree.borrow();
            t.pending_shows.iter().position(|pending| {
                t.nodes.get(pending.parent).is_none_or(|n| {
                    n.children
                        .iter()
                        .all(|&c| t.nodes.get(c).is_none_or(|ch| !ch.exiting))
                })
            })
        };
        let Some(index) = next else { break };
        let pending = tree.borrow_mut().pending_shows.remove(index);
        if !tree.borrow().nodes.contains_key(pending.parent) {
            continue;
        }
        crate::tree::clear_children(tree, pending.parent);
        let branch = if pending.show {
            Some(pending.then)
        } else {
            pending.otherwise
        };
        if let Some(branch) = branch {
            crate::tree::mount_scoped(tree, pending.parent, move |cx| branch(cx));
        }
    }
}

/// Removes `key` immediately, or starts its exit animation.
pub(crate) fn remove_or_exit(tree: &Shared, key: Key) {
    if !begin_exit(tree, key) {
        crate::tree::remove(tree, key);
    }
}

impl Cx {
    /// Animates `signal` toward `to`.
    ///
    /// The animation uses this window's clock, so advancing time in tests
    /// drives it. Reduced motion jumps to `to` immediately.
    pub fn animate<T: Animatable>(
        &self,
        signal: Signal<T>,
        to: T,
        transition: Transition,
    ) -> AnimationHandle {
        if let Some(tree) = crate::tree::lookup(self.group) {
            start_signal(&tree, signal, to, transition)
        } else {
            signal.set(to);
            AnimationHandle::idle()
        }
    }

    /// Plays a [`Timeline`] of signal animations.
    pub fn play(&self, timeline: Timeline) -> AnimationHandle {
        if let Some(tree) = crate::tree::lookup(self.group) {
            play_timeline(&tree, self, timeline)
        } else {
            snap_timeline(self, &timeline);
            AnimationHandle::idle()
        }
    }

    /// Returns `true` when the operating system asked to reduce motion.
    pub fn reduced_motion(&self) -> bool {
        crate::tree::lookup(self.group)
            .and_then(|t| t.try_borrow().ok().map(|t| t.reduced_motion))
            .unwrap_or(false)
    }
}
