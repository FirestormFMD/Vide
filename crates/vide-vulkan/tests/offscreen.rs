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

mod drawing {
    use super::*;
    use vide_scene::{
        GlyphQuad, GlyphRun, Gradient, ImageDraw, PixelRect, Quad, Rect, Shadow, Texture,
        TextureFormat,
    };

    const RED: Color = Color::rgb(255, 0, 0);
    const BLUE: Color = Color::rgb(0, 0, 255);

    struct Canvas {
        pixels: Vec<u8>,
        width: u32,
    }

    impl Canvas {
        fn at(&self, x: u32, y: u32) -> [u8; 4] {
            let i = ((y * self.width + x) * 4) as usize;
            self.pixels[i..i + 4].try_into().unwrap()
        }
        #[track_caller]
        fn near(&self, x: u32, y: u32, want: [u8; 4]) {
            let got = self.at(x, y);
            assert!(
                got.iter().zip(want).all(|(a, b)| a.abs_diff(b) <= 3),
                "pixel ({x}, {y}) is {got:?}, expected {want:?}"
            );
        }
    }

    fn with_canvas(check: impl FnOnce(&dyn Fn(&DisplayList) -> Canvas)) {
        let Some(renderer) = renderer() else { return };
        let log = renderer.validation_log();
        let target = std::cell::RefCell::new(
            renderer
                .create_offscreen_target(PhysicalSize::new(100, 100))
                .unwrap(),
        );
        check(&|list| Canvas {
            pixels: target.borrow_mut().render(list).unwrap(),
            width: 100,
        });
        drop(target);
        drop(renderer);
        assert_eq!(log.errors(), Vec::<String>::new());
    }

    const BLACK: [u8; 4] = [0, 0, 0, 255];
    const WHITE: [u8; 4] = [255; 4];

    #[test]
    fn fills_exact_pixels_and_blends() {
        with_canvas(|draw| {
            let mut list = DisplayList::new(Color::BLACK);
            list.fill_rect(Rect::new(10.0, 20.0, 30.0, 40.0), Color::WHITE);
            list.fill_rect(
                Rect::new(60.0, 60.0, 20.0, 20.0),
                Color::rgba(255, 0, 0, 128),
            );
            let c = draw(&list);
            c.near(10, 20, WHITE);
            c.near(39, 59, WHITE);
            c.near(9, 20, BLACK);
            c.near(40, 59, BLACK);
            c.near(10, 60, BLACK);
            c.near(70, 70, [128, 0, 0, 255]);
        });
    }

    #[test]
    fn rounds_corners_and_draws_borders() {
        with_canvas(|draw| {
            let mut list = DisplayList::new(Color::BLACK);
            list.quad(
                Quad::new(Rect::new(10.0, 10.0, 80.0, 80.0), BLUE)
                    .radius(20.0)
                    .border(4.0, RED),
            );
            let c = draw(&list);
            c.near(10, 10, BLACK);
            c.near(50, 11, RED.to_rgba8());
            c.near(50, 50, BLUE.to_rgba8());
            c.near(50, 15, BLUE.to_rgba8());
        });
    }

    #[test]
    fn draws_gradients() {
        with_canvas(|draw| {
            let mut list = DisplayList::new(Color::BLACK);
            list.fill_rect(
                Rect::new(0.0, 0.0, 100.0, 50.0),
                Gradient::linear(90.0, Color::BLACK, Color::WHITE),
            );
            list.fill_rect(
                Rect::new(0.0, 50.0, 100.0, 50.0),
                Gradient::radial(Color::WHITE, Color::BLACK),
            );
            let c = draw(&list);
            c.near(0, 10, [1, 1, 1, 255]);
            c.near(50, 10, [129, 129, 129, 255]);
            c.near(99, 10, [254, 254, 254, 255]);
            assert!(c.at(50, 75)[0] > 240);
            assert!(c.at(0, 50)[0] < 5);
        });
    }

    #[test]
    fn shadow_fades_and_spares_its_caster() {
        with_canvas(|draw| {
            let mut list = DisplayList::new(Color::BLACK);
            list.shadow(
                Shadow::new(Rect::new(30.0, 30.0, 40.0, 40.0), Color::WHITE)
                    .offset(0.0, 0.0)
                    .blur(16.0),
            );
            let c = draw(&list);
            c.near(50, 50, BLACK);
            let (near, far) = (c.at(71, 50)[0], c.at(80, 50)[0]);
            assert!(near > 60 && near < 128, "{near}");
            assert!(far > 0 && far < near, "{far}");
            c.near(99, 50, BLACK);
        });
    }

    #[test]
    fn group_opacity_fades_overlapping_shapes_together() {
        with_canvas(|draw| {
            let mut list = DisplayList::new(Color::BLACK);
            list.push_layer(vide_scene::Layer::new(Rect::new(10.0, 10.0, 70.0, 40.0)).opacity(0.5));
            list.fill_rect(Rect::new(10.0, 10.0, 50.0, 40.0), Color::WHITE);
            list.fill_rect(Rect::new(30.0, 10.0, 50.0, 40.0), Color::WHITE);
            list.pop_layer();
            let c = draw(&list);
            c.near(20, 30, [128, 128, 128, 255]);
            c.near(40, 30, [128, 128, 128, 255]);
            c.near(70, 30, [128, 128, 128, 255]);
            c.near(5, 30, BLACK);
        });
    }

    #[test]
    fn backdrop_blur_softens_the_pixels_behind_a_layer() {
        with_canvas(|draw| {
            let mut list = DisplayList::new(Color::BLACK);
            list.fill_rect(Rect::new(0.0, 0.0, 50.0, 100.0), Color::WHITE);
            list.push_layer(
                vide_scene::Layer::new(Rect::new(30.0, 30.0, 40.0, 40.0)).backdrop_blur(16.0),
            );
            list.pop_layer();
            let c = draw(&list);
            c.near(10, 50, WHITE);
            c.near(90, 50, BLACK);
            let edge = c.at(50, 50)[0];
            assert!(edge > 20 && edge < 235, "blurred edge {edge}");
        });
    }

    #[test]
    fn backdrop_blur_stays_inside_rounded_corners() {
        with_canvas(|draw| {
            let mut list = DisplayList::new(Color::BLACK);
            list.fill_rect(Rect::new(0.0, 0.0, 50.0, 100.0), Color::WHITE);
            list.push_layer(
                vide_scene::Layer::new(Rect::new(30.0, 30.0, 40.0, 40.0))
                    .radius(16.0)
                    .backdrop_blur(16.0),
            );
            list.pop_layer();
            let c = draw(&list);
            c.near(69, 31, BLACK);
            let edge = c.at(50, 50)[0];
            assert!(edge > 20 && edge < 235, "blurred edge {edge}");
        });
    }

    #[test]
    fn backdrop_blur_sees_pixels_behind_a_faded_parent() {
        with_canvas(|draw| {
            let mut list = DisplayList::new(Color::BLACK);
            list.fill_rect(Rect::new(0.0, 0.0, 50.0, 100.0), Color::WHITE);
            list.push_layer(vide_scene::Layer::new(Rect::new(0.0, 0.0, 100.0, 100.0)).opacity(0.5));
            list.push_layer(
                vide_scene::Layer::new(Rect::new(30.0, 30.0, 40.0, 40.0)).backdrop_blur(16.0),
            );
            list.pop_layer();
            list.pop_layer();
            let c = draw(&list);
            let edge = c.at(50, 50)[0];
            assert!(
                edge > 20 && edge < 235,
                "nested blurred edge {edge}, parent fade should still see the split"
            );
        });
    }

    #[test]
    fn group_opacity_fades_backdrop_blur_with_the_layer() {
        with_canvas(|draw| {
            let sharp = {
                let mut list = DisplayList::new(Color::BLACK);
                list.fill_rect(Rect::new(0.0, 0.0, 50.0, 100.0), Color::WHITE);
                draw(&list).at(50, 50)[0]
            };
            let blurred = {
                let mut list = DisplayList::new(Color::BLACK);
                list.fill_rect(Rect::new(0.0, 0.0, 50.0, 100.0), Color::WHITE);
                list.push_layer(
                    vide_scene::Layer::new(Rect::new(30.0, 30.0, 40.0, 40.0)).backdrop_blur(16.0),
                );
                list.pop_layer();
                draw(&list).at(50, 50)[0]
            };
            let faded = {
                let mut list = DisplayList::new(Color::BLACK);
                list.fill_rect(Rect::new(0.0, 0.0, 50.0, 100.0), Color::WHITE);
                list.push_layer(
                    vide_scene::Layer::new(Rect::new(30.0, 30.0, 40.0, 40.0))
                        .backdrop_blur(16.0)
                        .opacity(0.5),
                );
                list.pop_layer();
                draw(&list).at(50, 50)[0]
            };
            let mid = (u16::from(sharp) + u16::from(blurred)) / 2;
            let faded = u16::from(faded);
            assert!(
                faded.abs_diff(mid) <= 24,
                "faded {faded} sharp {sharp} blurred {blurred}"
            );
        });
    }

    #[test]
    fn faded_layer_still_draws_a_viewport_image() {
        use std::sync::Arc;
        use vide_scene::{
            Camera, ImageDraw, Lighting, Projection, SceneModel, ShadeMode, Texture, Vertex,
            ViewportDraw,
        };

        let Some(renderer) = renderer() else { return };
        let log = renderer.validation_log();
        let mut target = renderer
            .create_offscreen_target(PhysicalSize::new(32, 32))
            .unwrap();
        let model = Arc::new(SceneModel::new(
            [
                Vertex {
                    position: [-0.5, -0.5, 0.0],
                    normal: [0.0, 0.0, 1.0],
                    uv: [0.0, 0.0],
                },
                Vertex {
                    position: [0.5, -0.5, 0.0],
                    normal: [0.0, 0.0, 1.0],
                    uv: [1.0, 0.0],
                },
                Vertex {
                    position: [0.0, 0.5, 0.0],
                    normal: [0.0, 0.0, 1.0],
                    uv: [0.5, 1.0],
                },
            ],
            [0, 1, 2],
            Color::hex(0x3DCCC7),
            None,
        ));
        let texture =
            Texture::transparent(PhysicalSize::new(32, 32), vide_scene::TextureFormat::Rgba8)
                .unwrap();
        let mut list = DisplayList::new(Color::BLACK);
        list.push_layer(vide_scene::Layer::new(Rect::new(0.0, 0.0, 32.0, 32.0)).opacity(0.5));
        list.viewport(ViewportDraw {
            texture: texture.clone(),
            model,
            camera: Camera {
                eye: [0.0, 0.0, 2.0],
                target: [0.0, 0.0, 0.0],
                up: [0.0, 1.0, 0.0],
                projection: Projection::Perspective {
                    fov_y: 45_f32.to_radians(),
                    near: 0.1,
                    far: 10.0,
                },
            },
            lighting: Lighting::default(),
            mode: ShadeMode::Lit,
            background: Color::hex(0x12181C),
        });
        list.image(ImageDraw::new(&texture, Rect::new(0.0, 0.0, 32.0, 32.0)));
        list.pop_layer();
        let pixels = target.render(&list).unwrap();
        let center = &pixels[(16 * 32 + 16) * 4..][..4];
        assert!(
            center[1] > 20,
            "viewport image missing inside a faded layer: {center:?}"
        );
        drop((target, renderer));
        assert_eq!(log.errors(), Vec::<String>::new());
    }

    #[test]
    fn inset_shadow_stays_inside_its_caster() {
        with_canvas(|draw| {
            let mut list = DisplayList::new(Color::BLACK);
            list.fill_rect(Rect::new(20.0, 20.0, 60.0, 60.0), Color::WHITE);
            list.shadow(
                Shadow::inner(
                    Rect::new(20.0, 20.0, 60.0, 60.0),
                    Color::BLACK.with_alpha(0.9),
                )
                .offset(0.0, 0.0)
                .blur(10.0),
            );
            let c = draw(&list);
            c.near(10, 10, BLACK);
            c.near(90, 90, BLACK);
            let edge = c.at(22, 50)[0];
            let center = c.at(50, 50)[0];
            assert!(center > edge, "center {center} edge {edge}");
        });
    }

    #[test]
    fn clips_nest_and_scale_applies() {
        with_canvas(|draw| {
            let mut list = DisplayList::new(Color::BLACK);
            list.set_scale(2.0);
            list.push_clip(Rect::new(0.0, 0.0, 40.0, 40.0), 10.0);
            list.push_clip(Rect::new(0.0, 0.0, 25.0, 50.0), 0.0);
            list.fill_rect(Rect::new(0.0, 0.0, 50.0, 50.0), Color::WHITE);
            list.pop_clip();
            list.pop_clip();
            list.fill_rect(Rect::new(45.0, 45.0, 5.0, 5.0), RED);
            let c = draw(&list);
            c.near(1, 1, BLACK);
            c.near(40, 40, WHITE);
            c.near(49, 40, WHITE);
            c.near(50, 40, BLACK);
            c.near(40, 80, BLACK);
            c.near(90, 90, RED.to_rgba8());
        });
    }

    #[test]
    fn textures_upload_update_and_are_released() {
        let Some(renderer) = renderer() else { return };
        let log = renderer.validation_log();
        let mut target = renderer
            .create_offscreen_target(PhysicalSize::new(8, 4))
            .unwrap();
        let a = Texture::from_rgba8(PhysicalSize::new(2, 2), &RED.to_rgba8().repeat(4)).unwrap();
        let b = Texture::from_rgba8(PhysicalSize::new(2, 2), &BLUE.to_rgba8().repeat(4)).unwrap();
        let mut list = DisplayList::new(Color::BLACK);
        list.image(ImageDraw::new(&a, Rect::new(0.0, 0.0, 4.0, 4.0)));
        list.image(ImageDraw::new(&b, Rect::new(4.0, 0.0, 4.0, 4.0)));
        let c = Canvas {
            pixels: target.render(&list).unwrap(),
            width: 8,
        };
        c.near(1, 1, RED.to_rgba8());
        c.near(6, 1, BLUE.to_rgba8());
        assert_eq!(renderer.resident_textures(), 2);

        a.update(PixelRect::new(0, 1, 2, 1), &WHITE.repeat(2))
            .unwrap();
        let c = Canvas {
            pixels: target.render(&list).unwrap(),
            width: 8,
        };
        c.near(1, 0, RED.to_rgba8());
        c.near(1, 3, WHITE);

        drop((a, b, list));
        target.render(&DisplayList::default()).unwrap();
        assert_eq!(renderer.resident_textures(), 0);
        drop((target, renderer));
        assert_eq!(log.errors(), Vec::<String>::new());
    }

    #[test]
    fn evicts_idle_textures_and_reports_overflow() {
        let Some(renderer) = renderer() else { return };
        let log = renderer.validation_log();
        let mut target = renderer
            .create_offscreen_target(PhysicalSize::new(4, 4))
            .unwrap();
        let max = renderer.max_textures() as usize;
        let textures: Vec<_> = (0..=max)
            .map(|_| Texture::from_rgba8(PhysicalSize::new(1, 1), &WHITE).unwrap())
            .collect();
        let list_of = |ts: &[Texture]| {
            let mut list = DisplayList::default();
            for t in ts {
                list.image(ImageDraw::new(t, Rect::new(0.0, 0.0, 4.0, 4.0)));
            }
            list
        };
        target.render(&list_of(&textures[..max])).unwrap();
        assert_eq!(
            target.render(&list_of(&textures[max..])).unwrap()[..4],
            WHITE
        );
        assert_eq!(renderer.resident_textures(), max);
        assert_eq!(
            target.render(&list_of(&textures)),
            Err(VulkanError::TooManyTextures(max as u32))
        );
        // The renderer still works afterwards.
        assert_eq!(target.render(&list_of(&textures[..2])).unwrap()[..4], WHITE);
        drop((target, renderer));
        assert_eq!(log.errors(), Vec::<String>::new());
    }

    #[test]
    fn glyph_masks_are_tinted_texel_for_pixel() {
        with_canvas(|draw| {
            let atlas = Texture::from_raw(
                PhysicalSize::new(3, 1),
                TextureFormat::Alpha8,
                vec![0, 255, 128],
            )
            .unwrap();
            let mut list = DisplayList::new(Color::BLACK);
            list.glyphs(GlyphRun {
                atlas,
                color: RED,
                glyphs: vec![GlyphQuad {
                    x: 5,
                    y: 7,
                    source: PixelRect::new(1, 0, 2, 1),
                }],
            });
            let c = draw(&list);
            c.near(4, 7, BLACK);
            c.near(5, 7, RED.to_rgba8());
            c.near(6, 7, [128, 0, 0, 255]);
            c.near(7, 7, BLACK);
        });
    }

    #[test]
    fn grows_buffers_for_many_instances() {
        with_canvas(|draw| {
            let mut list = DisplayList::new(Color::BLACK);
            list.fill_rect(Rect::new(0.0, 0.0, 1.0, 1.0), Color::WHITE);
            draw(&list);
            for i in 0..2000 {
                let (x, y) = ((i % 100) as f32, (i / 100) as f32);
                list.fill_rect(Rect::new(x, y, 1.0, 1.0), RED);
            }
            draw(&list).near(99, 19, RED.to_rgba8());
        });
    }

    #[test]
    fn pipeline_cache_persists_and_survives_corruption() {
        if renderer().is_none() {
            return;
        }
        let dir = std::env::temp_dir().join(format!("vide-cache-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let config = RendererConfig {
            validation: Validation::IfAvailable,
            pipeline_cache_dir: Some(dir.clone()),
            ..Default::default()
        };
        let run = || {
            let renderer = Renderer::new_headless(&config).unwrap();
            let log = renderer.validation_log();
            let mut target = renderer
                .create_offscreen_target(PhysicalSize::new(4, 4))
                .unwrap();
            let mut list = DisplayList::default();
            list.fill_rect(Rect::new(0.0, 0.0, 4.0, 4.0), Color::WHITE);
            assert_eq!(target.render(&list).unwrap()[..4], WHITE);
            drop((target, renderer));
            assert_eq!(log.errors(), Vec::<String>::new());
        };
        run();
        let file = std::fs::read_dir(&dir)
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        run();
        std::fs::write(&file, b"garbage").unwrap();
        run();
        assert_ne!(std::fs::read(&file).unwrap(), b"garbage");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

#[test]
fn still_viewport_does_not_rewrite_its_texture() {
    use std::sync::Arc;
    use vide_scene::{
        Camera, ImageDraw, Lighting, Projection, Rect, SceneModel, ShadeMode, Texture, Vertex,
        ViewportDraw,
    };

    let Some(renderer) = renderer() else { return };
    let log = renderer.validation_log();
    let mut target = renderer
        .create_offscreen_target(PhysicalSize::new(32, 32))
        .unwrap();
    let model = Arc::new(SceneModel::new(
        [
            Vertex {
                position: [-0.5, -0.5, 0.0],
                normal: [0.0, 0.0, 1.0],
                uv: [0.0, 0.0],
            },
            Vertex {
                position: [0.5, -0.5, 0.0],
                normal: [0.0, 0.0, 1.0],
                uv: [1.0, 0.0],
            },
            Vertex {
                position: [0.0, 0.5, 0.0],
                normal: [0.0, 0.0, 1.0],
                uv: [0.5, 1.0],
            },
        ],
        [0, 1, 2],
        Color::hex(0x3DCCC7),
        None,
    ));
    let texture =
        Texture::transparent(PhysicalSize::new(32, 32), vide_scene::TextureFormat::Rgba8).unwrap();
    let mut list = DisplayList::new(Color::BLACK);
    list.viewport(ViewportDraw {
        texture: texture.clone(),
        model,
        camera: Camera {
            eye: [0.0, 0.0, 2.0],
            target: [0.0, 0.0, 0.0],
            up: [0.0, 1.0, 0.0],
            projection: Projection::Perspective {
                fov_y: 45_f32.to_radians(),
                near: 0.1,
                far: 10.0,
            },
        },
        lighting: Lighting::default(),
        mode: ShadeMode::Lit,
        background: Color::hex(0x12181C),
    });
    list.image(ImageDraw::new(&texture, Rect::new(0.0, 0.0, 32.0, 32.0)));
    target.render(&list).unwrap();
    let version = texture.version();
    assert!(version > 0);
    target.render(&list).unwrap();
    assert_eq!(texture.version(), version);
    drop((target, renderer));
    assert_eq!(log.errors(), Vec::<String>::new());
}
