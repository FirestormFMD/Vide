//! Video and VideoPlayer widgets.

use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;
use std::time::Duration;

use vide_core::{
    Accessibility, AnyElement, Cx, Element, Invalidate, MeasureCx, PaintCx, Prop, Role, Signal,
    Widget, column, component, row,
};
use vide_media::{PlaybackState, VideoPlayerHandle};
use vide_scene::{ImageDraw, Size, Texture, VideoDraw};

use crate::button::button;
use crate::controls::{SliderExt, checkbox, slider};
use crate::text::text;

/// Plays a local video file.
pub struct Video {
    player: VideoPlayerHandle,
    luma: Option<Texture>,
    chroma: Option<Texture>,
    last_pts: Option<Duration>,
    limited_range: bool,
    bt709: bool,
    label: String,
    tick: Signal<u64>,
    cx: Cx,
    armed: Rc<Cell<bool>>,
    /// Repaints left while a paused player waits for a frame.
    settle: Rc<Cell<u32>>,
}

/// About two seconds of repaints for a frame that arrives while paused.
const SETTLE_TICKS: u32 = 125;

/// Plays `path`.
pub fn video(path: impl AsRef<Path>) -> Element<Video> {
    video_with(path, VideoPlayerHandle::new(), true)
}

/// Link from the transport controls to the picture they drive.
#[derive(Clone)]
struct Refresh {
    tick: Signal<u64>,
    settle: Rc<Cell<u32>>,
}

impl Refresh {
    fn new(cx: &Cx) -> Self {
        Self {
            tick: cx.signal(0),
            settle: Rc::new(Cell::new(SETTLE_TICKS)),
        }
    }

    fn now(&self) {
        self.settle.set(SETTLE_TICKS);
        self.tick.update(|n| *n += 1);
    }
}

/// Plays `path` through an existing player handle.
pub fn video_with(
    path: impl AsRef<Path>,
    player: VideoPlayerHandle,
    autoplay: bool,
) -> Element<Video> {
    let refresh = Refresh::new(&Cx::current());
    surface(path, player, autoplay, refresh)
}

fn surface(
    path: impl AsRef<Path>,
    player: VideoPlayerHandle,
    autoplay: bool,
    refresh: Refresh,
) -> Element<Video> {
    let path = path.as_ref().to_path_buf();
    let cx = Cx::current();
    let Refresh { tick, settle } = refresh;
    let open_player = player.clone();
    let open_path = path.clone();
    cx.spawn(move || open_player.open(&open_path), {
        let player = player.clone();
        move |result: Result<(), vide_media::VideoError>| {
            if result.is_ok() && autoplay {
                player.play();
            }
            tick.update(|n| *n += 1);
        }
    });
    Element::new(Video {
        label: path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("Video")
            .to_string(),
        player,
        luma: None,
        chroma: None,
        last_pts: None,
        limited_range: true,
        bt709: true,
        tick,
        cx,
        armed: Rc::new(Cell::new(false)),
        settle,
    })
    .size(320, 180)
    .role(Role::Video)
    .bind(
        Prop::bound(move || tick.get()),
        Invalidate::Paint,
        |_, _| {},
    )
}

impl Video {
    fn arm_if_needed(&self) {
        match self.player.state() {
            PlaybackState::Playing | PlaybackState::Opening => {}
            PlaybackState::Paused if self.settle.get() > 0 => {
                if !self.armed.get() {
                    self.settle.set(self.settle.get() - 1);
                }
            }
            _ => return,
        }
        if self.armed.replace(true) {
            return;
        }
        let armed = self.armed.clone();
        let tick = self.tick;
        // Repaint once more even after playback stops, so the last frame shows.
        self.cx.after(Duration::from_millis(16), move || {
            armed.set(false);
            tick.update(|n| *n += 1);
        });
    }
}

impl Widget for Video {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> Size {
        let mut size = Size::new(320.0, 180.0);
        if let Some(w) = cx.width().definite() {
            size.width = w;
        }
        if let Some(h) = cx.height().definite() {
            size.height = h;
        }
        size
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let _ = self.tick.get();
        let bounds = cx.content();
        if bounds.width > 0.0
            && bounds.height > 0.0
            && let Some((limited, bt709)) =
                self.player
                    .take_frame(&mut self.luma, &mut self.chroma, &mut self.last_pts)
        {
            self.limited_range = limited;
            self.bt709 = bt709;
            self.settle.set(0);
        }
        match (&self.luma, &self.chroma) {
            (Some(luma), Some(chroma)) => {
                let mut draw = VideoDraw::new(luma, chroma, bounds);
                draw.limited_range = self.limited_range;
                draw.bt709 = self.bt709;
                cx.video(draw);
            }
            (Some(rgba), None) => {
                cx.image(ImageDraw::new(rgba, bounds));
            }
            _ => {
                cx.fill_rect(bounds, cx.style().theme.colors.raised);
            }
        }
        self.arm_if_needed();
    }

    fn accessibility(&self, info: &mut Accessibility) {
        info.role = Role::Video;
        info.label = self.label.clone();
        info.value = Some(state_name(self.player.state()).into());
    }
}

/// Options for [`video`].
pub trait VideoExt: Sized {
    /// Accessible name.
    fn alt(self, label: impl Into<String>) -> Self;
}

impl VideoExt for Element<Video> {
    fn alt(self, label: impl Into<String>) -> Self {
        let label = label.into();
        self.label(label.clone())
            .bind(Prop::Fixed(label), Invalidate::Paint, |view, label| {
                view.label = label
            })
    }
}

/// Video with standard transport controls.
pub fn video_player(path: impl AsRef<Path>) -> AnyElement {
    video_player_with(path, VideoPlayerHandle::new())
}

/// Video with standard transport controls, driven by an existing player handle.
pub fn video_player_with(path: impl AsRef<Path>, player: VideoPlayerHandle) -> AnyElement {
    let path = path.as_ref().to_path_buf();
    component(move |cx| {
        let playing = cx.signal(true);
        let looping = cx.signal(false);
        let muted = cx.signal(false);
        let volume = cx.signal(1.0_f32);
        let position = cx.signal(0.0_f32);
        let status = cx.signal(String::from("Opening"));
        let refresh = Refresh::new(&cx);
        schedule_controls(cx.clone(), player.clone(), position, status, playing);
        cx.effect({
            let player = player.clone();
            move || player.set_volume(volume.get())
        });
        cx.effect({
            let player = player.clone();
            move || player.set_muted(muted.get())
        });
        cx.effect({
            let player = player.clone();
            move || player.set_looping(looping.get())
        });
        cx.effect({
            let player = player.clone();
            let refresh = refresh.clone();
            move || {
                let t = position.get();
                let Some(duration) = player.duration() else {
                    return;
                };
                let target = duration.mul_f32(t);
                if player.position().abs_diff(target) > Duration::from_millis(400) {
                    let _ = player.seek(target);
                    vide_core::untracked(|| refresh.now());
                }
            }
        });
        let play_player = player.clone();
        let pause_player = player.clone();
        let rate_player = player.clone();
        let play_cx = cx.clone();
        let play_controls = player.clone();
        let play_refresh = refresh.clone();
        column()
            .gap(8)
            .child(surface(&path, player, true, refresh).alt("Video"))
            .child(slider(position).range(0.0, 1.0).label("Seek"))
            .child(
                row()
                    .gap(8)
                    .child(button("Play").on_click(move |_| {
                        play_player.play();
                        play_refresh.now();
                        playing.set(true);
                        schedule_controls(
                            play_cx.clone(),
                            play_controls.clone(),
                            position,
                            status,
                            playing,
                        );
                    }))
                    .child(button("Pause").on_click(move |_| {
                        pause_player.pause();
                        playing.set(false);
                    }))
                    .child(button("1.5x").on_click(move |_| rate_player.set_rate(1.5)))
                    .child(checkbox("Mute", muted))
                    .child(checkbox("Loop", looping))
                    .child(text(move || status.get())),
            )
            .child(slider(volume).label("Volume"))
    })
}

fn schedule_controls(
    cx: Cx,
    player: VideoPlayerHandle,
    position: Signal<f32>,
    status: Signal<String>,
    playing: Signal<bool>,
) {
    cx.after(Duration::from_millis(100), {
        let cx = cx.clone();
        move || {
            let duration = player.duration().unwrap_or(Duration::ZERO).as_secs_f32();
            let pos = player.position().as_secs_f32();
            if duration > 0.0 {
                position.set_if_changed((pos / duration).clamp(0.0, 1.0));
            }
            status.set(format!("{} {:.1}s", state_name(player.state()), pos));
            playing.set_if_changed(player.state() == PlaybackState::Playing);
            let state = player.state();
            if state == PlaybackState::Idle {
                // The file is still opening in the background.
                status.set(String::from("Opening"));
                playing.set_if_changed(true);
            }
            if matches!(
                state,
                PlaybackState::Playing | PlaybackState::Opening | PlaybackState::Idle
            ) {
                schedule_controls(cx, player, position, status, playing);
            }
        }
    });
}

fn state_name(state: PlaybackState) -> &'static str {
    match state {
        PlaybackState::Idle => "Idle",
        PlaybackState::Opening => "Opening",
        PlaybackState::Playing => "Playing",
        PlaybackState::Paused => "Paused",
        PlaybackState::Ended => "Ended",
        PlaybackState::Failed => "Failed",
    }
}
