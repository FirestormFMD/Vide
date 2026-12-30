//! Offscreen rendering behavior.

use vide_scene::{Color, DisplayList, PhysicalSize};
use vide_vulkan::{Renderer, RendererConfig, Validation, VulkanError};

fn renderer() -> Option<Renderer> {
    let required = std::env::var("VIDE_REQUIRE_GPU").is_ok_and(|v| !v.is_empty() && v != "0");
    let config = RendererConfig {
        validation: if required {
            Validation::Required
        } else {
            Validation::IfAvailable
        },
        ..Default::default()
    };
    match Renderer::new_headless(&config) {
        Ok(r) => Some(r),
        Err(e) if !required && e.is_unsupported() => {
            eprintln!("skipping: {e}");
            None
        }
        Err(e) => panic!("{e}"),
    }
}

#[test]
fn reuses_a_target_and_outlives_the_renderer_handle() {
    let Some(renderer) = renderer() else { return };
    let log = renderer.validation_log();
    let mut a = renderer
        .create_offscreen_target(PhysicalSize::new(16, 8))
        .unwrap();
    let mut b = renderer
        .create_offscreen_target(PhysicalSize::new(3, 3))
        .unwrap();
    drop(renderer);
    for i in 0..5 {
        let (ca, cb) = if i % 2 == 0 {
            (Color::WHITE, Color::BLACK)
        } else {
            (Color::BLACK, Color::WHITE)
        };
        assert_eq!(
            a.render(&DisplayList::new(ca)).unwrap(),
            ca.to_rgba8().repeat(128)
        );
        assert_eq!(
            b.render(&DisplayList::new(cb)).unwrap(),
            cb.to_rgba8().repeat(9)
        );
    }
    drop((a, b));
    assert_eq!(log.errors(), Vec::<String>::new());
}

#[test]
fn rejects_invalid_sizes() {
    let Some(renderer) = renderer() else { return };
    let too_big = renderer.adapter().max_texture_size + 1;
    for size in [PhysicalSize::new(0, 4), PhysicalSize::new(too_big, 4)] {
        assert!(matches!(
            renderer.create_offscreen_target(size),
            Err(VulkanError::InvalidSize { .. })
        ));
    }
}

#[test]
fn enumerates_a_supported_adapter() {
    let Some(renderer) = renderer() else { return };
    let adapters = vide_vulkan::enumerate_adapters().unwrap();
    assert!(adapters.contains(renderer.adapter()));
}
