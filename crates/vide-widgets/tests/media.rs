//! Headless tests for image, model and video widgets.

use std::path::PathBuf;
use std::time::Duration;

use vide_core::Role;
use vide_test::TestUi;
use vide_widgets::{
    ImageExt, ModelExt, ModelProjection, VideoExt, image, model_cube, video, video_player,
};

#[test]
fn image_loads_pixels_off_the_ui_thread() {
    let mut ui =
        TestUi::new(|_| image(vide_media::ImageSource::pixels(2, 2, vec![255; 16])).alt("Swatch"));
    ui.wait_for_tasks();
    let widget = ui.get("Swatch");
    assert_eq!(widget.accessibility.role, Role::Image);
    assert_eq!(widget.accessibility.value, None);
}

#[test]
fn missing_image_reports_an_error() {
    let mut ui = TestUi::new(|_| image("definitely-missing-vide-image.png").alt("Missing"));
    ui.wait_for_tasks();
    let value = ui.get("Missing").accessibility.value.unwrap_or_default();
    assert!(value.contains("could not read") || value.contains("Missing") || !value.is_empty());
}

#[test]
fn model_view_is_labelled() {
    let mut ui = TestUi::new(|_| model_cube().orbit(true).alt("Cube"));
    assert_eq!(ui.get("Cube").accessibility.role, Role::Model);
}

#[test]
fn video_player_exposes_transport_controls() {
    let mut ui = TestUi::new(|_| video_player("missing-vide-clip.webm"));
    assert!(ui.exists("Play"));
    assert!(ui.exists("Pause"));
    assert!(ui.exists("Seek"));
    assert!(ui.exists("Mute"));
    assert!(ui.exists("Loop"));
    ui.click("Pause");
}

#[test]
fn model_projection_is_reported() {
    let mut ui = TestUi::new(|_| {
        model_cube()
            .projection(ModelProjection::Orthographic)
            .alt("Cube")
    });
    assert_eq!(
        ui.get("Cube").accessibility.value.as_deref(),
        Some("Orthographic")
    );
}

#[test]
fn sample_clip_decodes_a_frame() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/assets/clip.webm");
    let player = vide_media::VideoPlayerHandle::new();
    player.open(path).unwrap();
    player.play();
    let (mut luma, mut chroma, mut pts) = (None, None, None);
    let deadline = std::time::Instant::now() + Duration::from_secs(20);
    while player
        .take_frame(&mut luma, &mut chroma, &mut pts)
        .is_none()
    {
        assert_ne!(player.state(), vide_media::PlaybackState::Failed);
        assert!(std::time::Instant::now() < deadline, "no frame arrived");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(luma.is_some());
}

#[test]
fn missing_clip_reports_failure() {
    let mut ui = TestUi::new(|_| video("missing-vide-clip.webm").alt("Clip"));
    ui.wait_for_tasks();
    assert_eq!(
        ui.get("Clip").accessibility.value.as_deref(),
        Some("Failed")
    );
}

#[test]
fn play_resumes_repainting_after_pause() {
    let player = FixedBackend::handle();
    let shared = player.clone();
    let mut ui = TestUi::new(move |_| vide_widgets::video_player_with("clip.webm", shared));
    ui.wait_for_tasks();
    let state = |ui: &mut TestUi| ui.get("Video").accessibility.value.unwrap_or_default();
    assert_eq!(state(&mut ui), "Playing");
    ui.click("Pause");
    ui.advance(Duration::from_millis(20));
    assert_eq!(state(&mut ui), "Paused");
    ui.click("Play");
    assert_eq!(state(&mut ui), "Playing");
    // The repaint timer is running again, so a later stop is noticed.
    player.pause();
    ui.advance(Duration::from_millis(20));
    assert_eq!(state(&mut ui), "Paused");
}

/// A backend that shows one fixed frame per position.
struct FixedBackend {
    state: vide_media::PlaybackState,
    position: std::time::Duration,
}

impl FixedBackend {
    fn handle() -> vide_media::VideoPlayerHandle {
        vide_media::VideoPlayerHandle::with_backend(Self {
            state: vide_media::PlaybackState::Idle,
            position: std::time::Duration::ZERO,
        })
    }
}

impl vide_media::VideoBackend for FixedBackend {
    fn open(&mut self, _: &std::path::Path) -> Result<(), vide_media::VideoError> {
        self.state = vide_media::PlaybackState::Paused;
        Ok(())
    }
    fn play(&mut self) {
        self.state = vide_media::PlaybackState::Playing;
    }
    fn pause(&mut self) {
        self.state = vide_media::PlaybackState::Paused;
    }
    fn seek(&mut self, position: std::time::Duration) -> Result<(), vide_media::VideoError> {
        self.position = position;
        Ok(())
    }
    fn set_volume(&mut self, _: f32) {}
    fn set_muted(&mut self, _: bool) {}
    fn set_rate(&mut self, _: f32) {}
    fn set_looping(&mut self, _: bool) {}
    fn position(&self) -> std::time::Duration {
        self.position
    }
    fn duration(&self) -> Option<std::time::Duration> {
        Some(std::time::Duration::from_secs(2))
    }
    fn state(&self) -> vide_media::PlaybackState {
        self.state
    }
    fn current_frame(&mut self) -> Option<vide_media::VideoFrameData> {
        let (size, luma) = (
            vide_scene::PhysicalSize::new(2, 2),
            vec![self.position.as_millis() as u8; 16],
        );
        Some(vide_media::VideoFrameData {
            size,
            pts: self.position,
            luma,
            chroma: None,
            limited_range: false,
            bt709: true,
        })
    }
    fn close(&mut self) {
        self.state = vide_media::PlaybackState::Idle;
    }
}
