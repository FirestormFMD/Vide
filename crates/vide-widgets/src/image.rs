//! Image widget with asynchronous loading, fit modes and animation.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use vide_core::{
    Accessibility, Cx, Element, Invalidate, MeasureCx, PaintCx, Prop, Role, Signal, Widget,
};
use vide_media::{Decoded, ImageCache, ImageSource, rasterize_svg};
use vide_scene::{Color, ImageDraw, PhysicalSize, PixelRect, Rect, Size, Texture};

/// How an image fills its box.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ObjectFit {
    /// Scale to fit entirely inside the box.
    #[default]
    Contain,
    /// Scale to cover the box, cropping overflow.
    Cover,
    /// Stretch to the box.
    Fill,
    /// Keep the intrinsic size.
    None,
    /// Like [`Contain`](Self::Contain), but never scale up.
    ScaleDown,
}

/// Where the image sits in its box, from 0 (start) to 1 (end).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImageAlign {
    /// Horizontal alignment.
    pub x: f32,
    /// Vertical alignment.
    pub y: f32,
}

impl Default for ImageAlign {
    fn default() -> Self {
        Self { x: 0.5, y: 0.5 }
    }
}

/// Status of an image load.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImageStatus {
    /// Decoding has not finished.
    Loading,
    /// Pixels are ready.
    Ready,
    /// Decoding failed.
    Error(String),
}

#[derive(Clone)]
enum Loaded {
    Still,
    Animated {
        frames: Vec<(Texture, Duration)>,
        index: usize,
    },
}

type ImageLoad = Result<(Decoded, Option<Arc<[u8]>>), String>;

/// A still, animated or SVG image.
pub struct ImageView {
    #[allow(dead_code)]
    source: ImageSource,
    fit: ObjectFit,
    align: ImageAlign,
    tint: Color,
    radius: f32,
    alt: String,
    status: ImageStatus,
    texture: Option<Texture>,
    loaded: Option<Loaded>,
    intrinsic: Size,
    svg_bytes: Option<Arc<[u8]>>,
    last_svg: Option<PhysicalSize>,
    pending: Rc<RefCell<Option<ImageLoad>>>,
    generation: Signal<u64>,
    cx: Cx,
}

/// Shows an image from a file, bytes or pixels.
///
/// Decoding runs on a worker thread. Until it finishes the widget shows a
/// placeholder. Animated GIFs advance on their own timers. SVGs are
/// rasterized at the displayed pixel size.
///
/// ```
/// use vide_core::prelude::*;
/// use vide_test::TestUi;
/// use vide_widgets::{ImageExt, image};
///
/// let mut ui = TestUi::new(|_| {
///     image(vide_media::ImageSource::pixels(1, 1, vec![255, 0, 0, 255])).alt("Dot")
/// });
/// ui.wait_for_tasks();
/// assert_eq!(ui.get("Dot").accessibility.value, None);
/// ```
pub fn image(source: impl Into<ImageSource>) -> Element<ImageView> {
    let source = source.into();
    let cx = Cx::current();
    let generation = cx.signal(0);
    let pending = Rc::new(RefCell::new(None));
    let view = ImageView {
        source: source.clone(),
        fit: ObjectFit::Contain,
        align: ImageAlign::default(),
        tint: Color::WHITE,
        radius: 0.0,
        alt: String::new(),
        status: ImageStatus::Loading,
        texture: None,
        loaded: None,
        intrinsic: Size::new(64.0, 64.0),
        svg_bytes: None,
        last_svg: None,
        pending: pending.clone(),
        generation,
        cx: cx.clone(),
    };
    let load_source = source.clone();
    cx.spawn(
        move || {
            let bytes = if vide_media::is_svg(&load_source) {
                vide_media::source_bytes(&load_source).ok().flatten()
            } else {
                None
            };
            let decoded = ImageCache::shared()
                .get_or_decode(&load_source)
                .map_err(|e| e.to_string())?;
            Ok((decoded, bytes))
        },
        move |result: ImageLoad| {
            *pending.borrow_mut() = Some(result);
            generation.update(|g| *g += 1);
        },
    );
    Element::new(view).role(Role::Image).bind(
        Prop::bound(move || generation.get()),
        Invalidate::Layout,
        |view, _| view.on_generation(),
    )
}

/// Options for [`image`].
pub trait ImageExt: Sized {
    /// Sets the fit mode.
    fn fit(self, fit: ObjectFit) -> Self;
    /// Sets alignment inside the box.
    fn align_image(self, x: f32, y: f32) -> Self;
    /// Tints the image.
    fn tint(self, color: impl Into<Color>) -> Self;
    /// Rounds the corners.
    fn radius(self, radius: f32) -> Self;
    /// Accessible name.
    fn alt(self, alt: impl Into<String>) -> Self;
}

impl ImageExt for Element<ImageView> {
    fn fit(self, fit: ObjectFit) -> Self {
        self.bind(Prop::Fixed(fit), Invalidate::Layout, |view, fit| {
            view.fit = fit;
        })
    }

    fn align_image(self, x: f32, y: f32) -> Self {
        self.bind(
            Prop::Fixed(ImageAlign { x, y }),
            Invalidate::Paint,
            |view, align| view.align = align,
        )
    }

    fn tint(self, color: impl Into<Color>) -> Self {
        self.bind(
            Prop::Fixed(color.into()),
            Invalidate::Paint,
            |view, tint| {
                view.tint = tint;
            },
        )
    }

    fn radius(self, radius: f32) -> Self {
        self.bind(Prop::Fixed(radius), Invalidate::Paint, |view, radius| {
            view.radius = radius;
        })
    }

    fn alt(self, alt: impl Into<String>) -> Self {
        let alt = alt.into();
        self.label(alt.clone())
            .bind(Prop::Fixed(alt), Invalidate::Paint, |view, alt| {
                view.alt = alt;
            })
    }
}

impl ImageView {
    fn on_generation(&mut self) {
        let pending = self.pending.borrow_mut().take();
        if let Some(result) = pending {
            match result {
                Ok((decoded, bytes)) => {
                    self.svg_bytes = bytes;
                    self.apply(decoded);
                }
                Err(e) => self.status = ImageStatus::Error(e),
            }
            return;
        }
        self.advance_gif();
    }

    fn apply(&mut self, decoded: Decoded) {
        match decoded {
            Decoded::Still(image) => {
                self.intrinsic = Size::new(image.size.width as f32, image.size.height as f32);
                self.texture = Some(image.texture.clone());
                self.loaded = Some(Loaded::Still);
                self.status = ImageStatus::Ready;
            }
            Decoded::Animated(animation) => {
                let frames: Vec<(Texture, Duration)> = animation
                    .frames
                    .into_iter()
                    .map(|(image, delay)| (image.texture, delay))
                    .collect();
                if let Some((texture, _)) = frames.first() {
                    self.intrinsic =
                        Size::new(texture.size().width as f32, texture.size().height as f32);
                    self.texture = Some(texture.clone());
                }
                self.loaded = Some(Loaded::Animated { frames, index: 0 });
                self.status = ImageStatus::Ready;
                self.schedule_gif();
            }
        }
    }

    fn advance_gif(&mut self) {
        let Some(Loaded::Animated { frames, index }) = &mut self.loaded else {
            return;
        };
        if frames.len() < 2 {
            return;
        }
        *index = (*index + 1) % frames.len();
        self.texture = Some(frames[*index].0.clone());
        self.schedule_gif();
    }

    fn schedule_gif(&self) {
        let Some(Loaded::Animated { frames, index }) = &self.loaded else {
            return;
        };
        if frames.len() < 2 {
            return;
        }
        let delay = frames[*index].1.max(Duration::from_millis(20));
        let generation = self.generation;
        self.cx.after(delay, move || {
            generation.update(|g| *g += 1);
        });
    }
}

impl Widget for ImageView {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> Size {
        let mut size = self.intrinsic;
        if let Some(w) = cx.width().definite() {
            size.width = w;
        }
        if let Some(h) = cx.height().definite() {
            size.height = h;
        }
        size
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let bounds = cx.content();
        if let Some(bytes) = &self.svg_bytes {
            let scale = cx.scale();
            let pixels = PhysicalSize::new(
                (bounds.width * scale).round().max(1.0) as u32,
                (bounds.height * scale).round().max(1.0) as u32,
            );
            if self.last_svg != Some(pixels)
                && let Ok(image) = rasterize_svg(bytes, Some(pixels), Default::default())
            {
                self.texture = Some(image.texture);
                self.last_svg = Some(pixels);
            }
        }
        if let Some(texture) = &self.texture {
            let (dest, source) = fit_rect(self.fit, self.align, bounds, texture.size());
            cx.clip(bounds, self.radius, |cx| {
                cx.image(
                    ImageDraw::new(texture, dest)
                        .source(source)
                        .radius(self.radius)
                        .tint(self.tint),
                );
            });
        } else {
            let theme = cx.style().theme;
            let label = match &self.status {
                ImageStatus::Error(_) => "Image failed",
                _ => "Loading image",
            };
            cx.fill_rect(bounds, theme.colors.raised);
            let style = cx.text_style();
            let mut layout = cx.layout_text(label, &style, &vide_text::TextOptions::new());
            cx.draw_text_colored(
                &mut layout,
                vide_scene::Point::new(bounds.x + 8.0, bounds.y + 8.0),
                theme.colors.muted,
            );
        }
    }

    fn accessibility(&self, info: &mut Accessibility) {
        info.role = Role::Image;
        info.label = if self.alt.is_empty() {
            "Image".into()
        } else {
            self.alt.clone()
        };
        info.value = match &self.status {
            ImageStatus::Error(e) => Some(e.clone()),
            ImageStatus::Loading => Some("Loading".into()),
            ImageStatus::Ready => None,
        };
    }
}

fn fit_rect(
    fit: ObjectFit,
    align: ImageAlign,
    bounds: Rect,
    size: PhysicalSize,
) -> (Rect, PixelRect) {
    let iw = size.width as f32;
    let ih = size.height as f32;
    let full = PixelRect::new(0, 0, size.width, size.height);
    if iw <= 0.0 || ih <= 0.0 || bounds.width <= 0.0 || bounds.height <= 0.0 {
        return (bounds, full);
    }
    match fit {
        ObjectFit::Fill => (bounds, full),
        ObjectFit::None => {
            let x = bounds.x + (bounds.width - iw) * align.x;
            let y = bounds.y + (bounds.height - ih) * align.y;
            (Rect::new(x, y, iw, ih), full)
        }
        ObjectFit::Contain | ObjectFit::ScaleDown => {
            let mut scale = (bounds.width / iw).min(bounds.height / ih);
            if fit == ObjectFit::ScaleDown {
                scale = scale.min(1.0);
            }
            let w = iw * scale;
            let h = ih * scale;
            let x = bounds.x + (bounds.width - w) * align.x;
            let y = bounds.y + (bounds.height - h) * align.y;
            (Rect::new(x, y, w, h), full)
        }
        ObjectFit::Cover => {
            let scale = (bounds.width / iw).max(bounds.height / ih);
            let vis_w = (bounds.width / scale).min(iw);
            let vis_h = (bounds.height / scale).min(ih);
            let sx = ((iw - vis_w) * align.x).round() as u32;
            let sy = ((ih - vis_h) * align.y).round() as u32;
            (
                bounds,
                PixelRect::new(sx, sy, vis_w.round() as u32, vis_h.round() as u32),
            )
        }
    }
}

/// Loads `source` in the background and stores the texture in `ready`.
pub fn load_image(cx: &vide_core::Cx, source: ImageSource, ready: Signal<Option<Texture>>) {
    cx.spawn(
        move || ImageCache::shared().get_or_decode(&source),
        move |result| {
            if let Ok(Decoded::Still(image)) = result {
                ready.set(Some(image.texture));
            }
        },
    );
}
