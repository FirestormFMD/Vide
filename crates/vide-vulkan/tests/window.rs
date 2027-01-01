//! Exercises swapchain presentation, resizing and teardown in a real window.

use vide_platform::{EventContext, EventHandler, WindowConfig, WindowEvent, WindowId};
use vide_scene::{Color, DisplayList, ImageDraw, PhysicalSize, Quad, Rect, Texture};
use vide_vulkan::{FrameStatus, Renderer, RendererConfig, Validation, ValidationLog, WindowTarget};

fn flag(name: &str) -> bool {
    std::env::var(name).is_ok_and(|v| !v.is_empty() && v != "0")
}

fn present(target: &mut WindowTarget, color: Color) {
    // A fresh texture each frame exercises uploads and slot reuse while
    // earlier frames are still in flight.
    let texture =
        Texture::from_rgba8(PhysicalSize::new(2, 2), &color.to_rgba8().repeat(4)).unwrap();
    let mut list = DisplayList::new(color);
    for i in 0..300 {
        let x = (i % 30) as f32 * 8.0;
        list.quad(
            Quad::new(Rect::new(x, (i / 30) as f32 * 8.0, 6.0, 6.0), Color::WHITE).radius(2.0),
        );
    }
    list.push_clip(Rect::new(10.0, 10.0, 50.0, 50.0), 8.0);
    list.image(ImageDraw::new(&texture, Rect::new(0.0, 0.0, 100.0, 100.0)));
    list.pop_clip();
    for _ in 0..10 {
        match target.render(&list).unwrap() {
            FrameStatus::Presented => return,
            FrameStatus::Retry => {}
            FrameStatus::Hidden => panic!("window unexpectedly hidden"),
        }
    }
    panic!("swapchain stayed out of date");
}

#[derive(Default)]
struct Test {
    log: Option<ValidationLog>,
}

impl EventHandler for Test {
    fn start(&mut self, cx: &EventContext<'_>) {
        let window = cx
            .create_window(&WindowConfig::new("swapchain test"))
            .unwrap();
        window.set_visible(true);
        let config = RendererConfig {
            validation: if flag("VIDE_REQUIRE_GPU") {
                Validation::Required
            } else {
                Validation::IfAvailable
            },
            ..Default::default()
        };
        let renderer = Renderer::new_for_window(&config, &window).unwrap();
        self.log = Some(renderer.validation_log());
        let mut target = renderer.create_window_target(&window).unwrap();
        let size = target.size();
        assert!(!size.is_empty());

        // More frames than there are in flight.
        for i in 0..8 {
            present(&mut target, Color::rgb(i * 30, 100, 200));
        }

        // A zero size is treated as minimized and recovers afterwards.
        target.resize(PhysicalSize::new(0, 0));
        assert_eq!(
            target.render(&DisplayList::default()).unwrap(),
            FrameStatus::Hidden
        );
        target.resize(window.inner_size());
        present(&mut target, Color::WHITE);
        assert_eq!(target.size(), size);

        // A second window shares the device.
        let other = cx.create_window(&WindowConfig::new("second")).unwrap();
        other.set_visible(true);
        let mut other_target = renderer.create_window_target(&other).unwrap();
        present(&mut other_target, Color::BLACK);
        present(&mut target, Color::BLACK);

        // Dropping with work in flight, after releasing our own handles.
        drop(renderer);
        drop(window);
        present(&mut target, Color::WHITE);
        drop(other_target);
        drop(target);
        cx.exit();
    }

    fn window_event(&mut self, _: &EventContext<'_>, _: WindowId, _: WindowEvent) {}
}

fn main() {
    if !flag("VIDE_WINDOW_TESTS") {
        println!("window: skipped (set VIDE_WINDOW_TESTS=1 to run)");
        return;
    }
    let mut test = Test::default();
    vide_platform::run(&mut test).unwrap();
    let errors = test.log.expect("test ran").errors();
    assert!(errors.is_empty(), "validation errors: {errors:#?}");
    println!("window: ok");
}
