//! Video playback behind a backend trait.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use vide_scene::{PhysicalSize, Texture, TextureFormat};

/// Playback state reported to widgets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PlaybackState {
    /// No file is loaded.
    #[default]
    Idle,
    /// A file is opening.
    Opening,
    /// Frames are advancing.
    Playing,
    /// Playback is paused.
    Paused,
    /// Playback reached the end.
    Ended,
    /// Opening or decoding failed.
    Failed,
}

/// What the current backend can do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VideoCapabilities {
    /// Backend name.
    pub backend: &'static str,
    /// Whether local files can be opened.
    pub available: bool,
    /// Whether audio output is available.
    pub audio: bool,
}

/// Errors from opening or controlling playback.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum VideoError {
    /// The backend is not available on this machine.
    #[error("video playback is unavailable: {0}")]
    Unavailable(String),
    /// The file could not be opened or decoded.
    #[error("could not play {path}: {reason}")]
    Open {
        /// Path that failed.
        path: PathBuf,
        /// Backend message.
        reason: String,
    },
}

/// One decoded frame as luma and chroma planes, or as RGBA.
#[derive(Clone, Debug)]
pub struct VideoFrameData {
    /// Frame size.
    pub size: PhysicalSize,
    /// Presentation timestamp.
    pub pts: Duration,
    /// Luma plane, or RGBA when `chroma` is `None`.
    pub luma: Vec<u8>,
    /// Interleaved chroma, if the frame is YUV.
    pub chroma: Option<Vec<u8>>,
    /// `true` when luma uses the limited 16–235 range.
    pub limited_range: bool,
    /// `true` for BT.709, otherwise BT.601.
    pub bt709: bool,
}

/// A pluggable decoder. The default implementation uses `alhazen-core`.
pub trait VideoBackend: Send {
    /// Opens `path`.
    fn open(&mut self, path: &Path) -> Result<(), VideoError>;
    /// Starts or resumes playback.
    fn play(&mut self);
    /// Pauses playback.
    fn pause(&mut self);
    /// Seeks to `position`.
    fn seek(&mut self, position: Duration) -> Result<(), VideoError>;
    /// Sets volume in `0..=1`.
    fn set_volume(&mut self, volume: f32);
    /// Mutes or unmutes audio.
    fn set_muted(&mut self, muted: bool);
    /// Sets playback rate. `1.0` is normal speed.
    fn set_rate(&mut self, rate: f32);
    /// Enables looping.
    fn set_looping(&mut self, looping: bool);
    /// Current position.
    fn position(&self) -> Duration;
    /// Media duration, if known.
    fn duration(&self) -> Option<Duration>;
    /// Current state.
    fn state(&self) -> PlaybackState;
    /// Frame due now, if any.
    fn current_frame(&mut self) -> Option<VideoFrameData>;
    /// Releases decoder resources.
    fn close(&mut self);
}

/// Handle shared by the `Video` widget.
#[derive(Clone)]
pub struct VideoPlayerHandle {
    inner: Arc<std::sync::Mutex<Player>>,
}

struct Player {
    backend: Box<dyn VideoBackend>,
    looping: bool,
    path: Option<PathBuf>,
    failed: bool,
    volume: Option<f32>,
    muted: Option<bool>,
    rate: Option<f32>,
}

impl VideoPlayerHandle {
    /// Creates a player using the default backend.
    pub fn new() -> Self {
        Self::with_backend(default_backend())
    }

    /// Creates a player that decodes through a custom [`VideoBackend`].
    ///
    /// Pass the handle to `video_with` or `video_player_with` to show its frames.
    pub fn with_backend(backend: impl VideoBackend + 'static) -> Self {
        Self {
            inner: Arc::new(std::sync::Mutex::new(Player {
                backend: Box::new(backend),
                looping: false,
                path: None,
                failed: false,
                volume: None,
                muted: None,
                rate: None,
            })),
        }
    }

    /// Reports backend capabilities.
    pub fn capabilities() -> VideoCapabilities {
        VideoCapabilities {
            backend: "alhazen",
            available: true,
            audio: true,
        }
    }

    /// Opens a local file.
    pub fn open(&self, path: impl AsRef<Path>) -> Result<(), VideoError> {
        let path = path.as_ref().to_path_buf();
        let mut player = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let player = &mut *player;
        let result = player.backend.open(&path);
        player.failed = result.is_err();
        result?;
        // Settings chosen before the file opened still apply.
        if let Some(volume) = player.volume {
            player.backend.set_volume(volume);
        }
        if let Some(muted) = player.muted {
            player.backend.set_muted(muted);
        }
        if let Some(rate) = player.rate {
            player.backend.set_rate(rate);
        }
        player.backend.set_looping(player.looping);
        player.path = Some(path);
        Ok(())
    }

    /// Starts playback.
    pub fn play(&self) {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .backend
            .play();
    }

    /// Pauses playback.
    pub fn pause(&self) {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .backend
            .pause();
    }

    /// Seeks to `position`.
    pub fn seek(&self, position: Duration) -> Result<(), VideoError> {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .backend
            .seek(position)
    }

    /// Sets volume.
    pub fn set_volume(&self, volume: f32) {
        let volume = volume.clamp(0.0, 1.0);
        let mut player = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        player.volume = Some(volume);
        player.backend.set_volume(volume);
    }

    /// Sets mute.
    pub fn set_muted(&self, muted: bool) {
        let mut player = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        player.muted = Some(muted);
        player.backend.set_muted(muted);
    }

    /// Sets playback rate.
    pub fn set_rate(&self, rate: f32) {
        let rate = rate.clamp(0.25, 4.0);
        let mut player = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        player.rate = Some(rate);
        player.backend.set_rate(rate);
    }

    /// Sets looping.
    pub fn set_looping(&self, looping: bool) {
        let mut player = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        player.looping = looping;
        player.backend.set_looping(looping);
    }

    /// Current position.
    pub fn position(&self) -> Duration {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .backend
            .position()
    }

    /// Duration if known.
    pub fn duration(&self) -> Option<Duration> {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .backend
            .duration()
    }

    /// Playback state.
    pub fn state(&self) -> PlaybackState {
        let player = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if player.failed {
            return PlaybackState::Failed;
        }
        player.backend.state()
    }

    /// Uploads the current frame into `luma` and `chroma`, creating textures as needed.
    ///
    /// Returns the frame's limited-range and BT.709 flags when a new frame arrived.
    pub fn take_frame(
        &self,
        luma: &mut Option<Texture>,
        chroma: &mut Option<Texture>,
        last_pts: &mut Option<Duration>,
    ) -> Option<(bool, bool)> {
        let mut player = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if player.looping && player.backend.state() == PlaybackState::Ended {
            let _ = player.backend.seek(Duration::ZERO);
            player.backend.play();
        }
        let frame = player.backend.current_frame()?;
        if *last_pts == Some(frame.pts) {
            return None;
        }
        *last_pts = Some(frame.pts);
        upload_frame(&frame, luma, chroma);
        Some((frame.limited_range, frame.bt709))
    }

    /// Closes the current file and releases decoder resources.
    pub fn close(&self) {
        let mut player = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        player.failed = false;
        player.backend.close();
    }
}

impl Default for VideoPlayerHandle {
    fn default() -> Self {
        Self::new()
    }
}

fn upload_frame(frame: &VideoFrameData, luma: &mut Option<Texture>, chroma: &mut Option<Texture>) {
    if let Some(chroma_bytes) = &frame.chroma {
        let chroma_size =
            PhysicalSize::new(frame.size.width.div_ceil(2), frame.size.height.div_ceil(2));
        ensure_plane(luma, frame.size, TextureFormat::R8, &frame.luma);
        ensure_plane(chroma, chroma_size, TextureFormat::Rg8, chroma_bytes);
    } else {
        ensure_plane(luma, frame.size, TextureFormat::Rgba8, &frame.luma);
        *chroma = None;
    }
}

fn ensure_plane(
    slot: &mut Option<Texture>,
    size: PhysicalSize,
    format: TextureFormat,
    bytes: &[u8],
) {
    let recreate = slot
        .as_ref()
        .is_none_or(|t| t.size() != size || t.format() != format);
    if recreate {
        *slot = Texture::from_raw(size, format, bytes.to_vec()).ok();
        return;
    }
    if let Some(texture) = slot {
        let _ = texture.update(texture.bounds(), bytes);
    }
}

fn default_backend() -> AlhazenBackend {
    AlhazenBackend::default()
}

#[derive(Default)]
struct AlhazenBackend {
    player: Option<alhazen_core::Player>,
    path: PathBuf,
    last: Option<VideoFrameData>,
}

impl VideoBackend for AlhazenBackend {
    fn open(&mut self, path: &Path) -> Result<(), VideoError> {
        self.close();
        let source = alhazen_core::Source::File(path.to_path_buf());
        let config = alhazen_core::PlayerConfig {
            frame_formats: vec![
                alhazen_core::FrameFormat::Yuv,
                alhazen_core::FrameFormat::Bgra,
            ],
            ..Default::default()
        };
        let player = alhazen_core::Player::open(source, config).map_err(|e| VideoError::Open {
            path: path.to_path_buf(),
            reason: e.to_string(),
        })?;
        self.path = path.to_path_buf();
        self.player = Some(player);
        Ok(())
    }

    fn play(&mut self) {
        if let Some(player) = &self.player {
            player.play();
        }
    }

    fn pause(&mut self) {
        if let Some(player) = &self.player {
            player.pause();
        }
    }

    fn seek(&mut self, position: Duration) -> Result<(), VideoError> {
        let Some(player) = &self.player else {
            return Ok(());
        };
        player.seek(position);
        Ok(())
    }

    fn set_volume(&mut self, volume: f32) {
        if let Some(player) = &self.player {
            player.set_volume(volume);
        }
    }

    fn set_muted(&mut self, muted: bool) {
        if let Some(player) = &self.player {
            player.set_muted(muted);
        }
    }

    fn set_rate(&mut self, rate: f32) {
        if let Some(player) = &self.player {
            player.set_speed(f64::from(rate));
        }
    }

    fn set_looping(&mut self, _looping: bool) {}

    fn position(&self) -> Duration {
        self.player
            .as_ref()
            .map(|p| p.position())
            .unwrap_or(Duration::ZERO)
    }

    fn duration(&self) -> Option<Duration> {
        self.player.as_ref().and_then(|p| p.duration())
    }

    fn state(&self) -> PlaybackState {
        let Some(player) = &self.player else {
            return PlaybackState::Idle;
        };
        match player.state() {
            alhazen_core::PlayerState::Playing => PlaybackState::Playing,
            alhazen_core::PlayerState::Paused => PlaybackState::Paused,
            alhazen_core::PlayerState::Ended => PlaybackState::Ended,
            alhazen_core::PlayerState::Error(_) => PlaybackState::Failed,
            _ => PlaybackState::Opening,
        }
    }

    fn current_frame(&mut self) -> Option<VideoFrameData> {
        let player = self.player.as_ref()?;
        let frame = player.current_frame()?;
        if let Some(last) = &self.last
            && last.pts == frame.pts()
        {
            return Some(last.clone());
        }
        let converted = convert_frame(frame)?;
        self.last = Some(converted.clone());
        Some(converted)
    }

    fn close(&mut self) {
        self.player = None;
        self.last = None;
    }
}

fn convert_frame(frame: alhazen_core::VideoFrame) -> Option<VideoFrameData> {
    match frame {
        alhazen_core::VideoFrame::Yuv(yuv)
            if yuv.layout != alhazen_core::decode::PixelLayout::I420
                || yuv.color.transfer.is_hdr()
                || yuv.color.matrix == alhazen_core::color::ColorMatrix::Bt2020 =>
        {
            // The shader handles SDR 4:2:0 only, so convert anything else here.
            let mut bgra = Vec::new();
            alhazen_core::convert::frame_to_bgra(&yuv, &mut bgra).ok()?;
            Some(rgba_frame(yuv.width, yuv.height, yuv.pts, bgra))
        }
        alhazen_core::VideoFrame::Yuv(yuv) => {
            let planes = yuv.u8_planes()?;
            let width = yuv.width;
            let height = yuv.height;
            let luma = copy_plane(&planes[0], yuv.strides[0], width as usize, height as usize);
            let cw = (width as usize).div_ceil(2);
            let ch = (height as usize).div_ceil(2);
            let u = copy_plane(&planes[1], yuv.strides[1], cw, ch);
            let v = copy_plane(&planes[2], yuv.strides[2], cw, ch);
            let mut chroma = vec![0u8; cw * ch * 2];
            for i in 0..cw * ch {
                chroma[i * 2] = *u.get(i).unwrap_or(&128);
                chroma[i * 2 + 1] = *v.get(i).unwrap_or(&128);
            }
            Some(VideoFrameData {
                size: PhysicalSize::new(width, height),
                pts: yuv.pts,
                luma,
                chroma: Some(chroma),
                limited_range: !yuv.color.full_range,
                bt709: !matches!(yuv.color.matrix, alhazen_core::color::ColorMatrix::Bt601),
            })
        }
        alhazen_core::VideoFrame::Bgra {
            width,
            height,
            bgra,
            pts,
        } => Some(rgba_frame(width, height, pts, bgra.to_vec())),
        _ => None,
    }
}

fn rgba_frame(width: u32, height: u32, pts: Duration, mut pixels: Vec<u8>) -> VideoFrameData {
    for px in pixels.as_chunks_mut::<4>().0 {
        px.swap(0, 2);
    }
    VideoFrameData {
        size: PhysicalSize::new(width, height),
        pts,
        luma: pixels,
        chroma: None,
        limited_range: false,
        bt709: true,
    }
}

fn copy_plane(src: &[u8], stride: usize, width: usize, height: usize) -> Vec<u8> {
    if stride == width {
        return src.get(..width * height).unwrap_or(src).to_vec();
    }
    let mut out = vec![0u8; width * height];
    for row in 0..height {
        let start = row * stride;
        if let Some(slice) = src.get(start..start + width) {
            out[row * width..row * width + width].copy_from_slice(slice);
        }
    }
    out
}
