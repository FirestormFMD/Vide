//! `ModelView` widget for static OBJ models.

use std::sync::Arc;

use vide_3d::{Orbit, OrthoView, auto_frame, cube, load_obj, ortho_camera, switch_projection};
use vide_core::{
    Accessibility, Element, Event, EventCx, MeasureCx, PaintCx, PointerButton, Role, Widget,
};
use vide_scene::{
    Camera, Color, ImageDraw, Lighting, PhysicalSize, Projection, SceneModel, ShadeMode, Size,
    Texture, ViewportDraw,
};

/// Projection used by a model view.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ModelProjection {
    /// Perspective camera.
    #[default]
    Perspective,
    /// Orthographic camera.
    Orthographic,
}

/// Displays a static 3D model.
pub struct ModelView {
    model: Arc<SceneModel>,
    camera: Camera,
    orbit: Orbit,
    projection: ModelProjection,
    interactive: bool,
    mode: ShadeMode,
    lighting: Lighting,
    texture: Option<Texture>,
    cache_key: Option<CacheKey>,
    renders: u64,
    label: String,
    dragging: bool,
    panning: bool,
    last_pointer: vide_scene::Point,
    pending: std::rc::Rc<std::cell::RefCell<Option<Result<vide_3d::Model, String>>>>,
    #[allow(dead_code)]
    generation: Option<vide_core::Signal<u64>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct CacheKey {
    size: PhysicalSize,
    camera: Camera,
    mode: ShadeMode,
    model: u64,
}

/// Shows `model` in the layout.
pub fn model_view(model: vide_3d::Model) -> Element<ModelView> {
    view_from_scene(model.scene, "Model")
}

/// Shows the built-in cube, useful when no file is available.
pub fn model_cube() -> Element<ModelView> {
    view_from_scene(cube().scene, "Cube")
}

/// Loads an OBJ file on a worker thread. Failure labels the view with the error.
pub fn model_file(path: impl AsRef<std::path::Path>) -> Element<ModelView> {
    let path = path.as_ref().to_path_buf();
    let cx = vide_core::Cx::current();
    let generation = cx.signal(0);
    let pending = std::rc::Rc::new(std::cell::RefCell::new(None));
    let load_path = path.clone();
    let slot = pending.clone();
    cx.spawn(
        move || load_obj(&load_path).map_err(|e| e.to_string()),
        move |result| {
            *slot.borrow_mut() = Some(result);
            generation.update(|g| *g += 1);
        },
    );
    let orbit = vide_3d::Orbit::from_model(&cube().scene);
    let camera = vide_3d::auto_frame(
        &cube().scene,
        vide_scene::Projection::Perspective {
            fov_y: 45_f32.to_radians(),
            near: 0.05,
            far: 500.0,
        },
    );
    Element::new(ModelView {
        model: cube().scene,
        camera,
        orbit,
        projection: ModelProjection::Perspective,
        interactive: false,
        mode: ShadeMode::Lit,
        lighting: Lighting::default(),
        texture: None,
        cache_key: None,
        renders: 0,
        label: path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("Model")
            .to_string(),
        dragging: false,
        panning: false,
        last_pointer: vide_scene::Point::ZERO,
        pending,
        generation: Some(generation),
    })
    .size(240, 180)
    .role(Role::Model)
    .bind(
        vide_core::Prop::bound(move || generation.get()),
        vide_core::Invalidate::Layout,
        |view, _| view.take_pending(),
    )
}

fn view_from_scene(scene: Arc<SceneModel>, label: impl Into<String>) -> Element<ModelView> {
    let orbit = Orbit::from_model(&scene);
    let camera = auto_frame(
        &scene,
        Projection::Perspective {
            fov_y: 45_f32.to_radians(),
            near: 0.05,
            far: 500.0,
        },
    );
    Element::new(ModelView {
        model: scene,
        camera,
        orbit,
        projection: ModelProjection::Perspective,
        interactive: false,
        mode: ShadeMode::Lit,
        lighting: Lighting::default(),
        texture: None,
        cache_key: None,
        renders: 0,
        label: label.into(),
        dragging: false,
        panning: false,
        last_pointer: vide_scene::Point::ZERO,
        pending: std::rc::Rc::new(std::cell::RefCell::new(None)),
        generation: None,
    })
    .size(240, 180)
    .role(Role::Model)
}

/// Options for [`model_view`].
pub trait ModelExt: Sized {
    /// Enables orbit, pan and zoom. The model itself stays fixed.
    fn orbit(self, enabled: bool) -> Self;
    /// Switches projection, keeping the apparent size.
    fn projection(self, projection: ModelProjection) -> Self;
    /// Looks at the model from a named orthographic view.
    fn view(self, view: OrthoView) -> Self;
    /// Sets the shading mode.
    fn shade(self, mode: ShadeMode) -> Self;
    /// Accessible name.
    fn alt(self, label: impl Into<String>) -> Self;
}

impl ModelExt for Element<ModelView> {
    fn orbit(self, enabled: bool) -> Self {
        self.bind(
            vide_core::Prop::Fixed(enabled),
            vide_core::Invalidate::Paint,
            |view, enabled| {
                view.interactive = enabled;
            },
        )
    }

    fn projection(self, projection: ModelProjection) -> Self {
        self.bind(
            vide_core::Prop::Fixed(projection),
            vide_core::Invalidate::Paint,
            |view, projection| view.set_projection(projection),
        )
    }

    fn view(self, view: OrthoView) -> Self {
        self.bind(
            vide_core::Prop::Fixed(view),
            vide_core::Invalidate::Paint,
            |model, view| model.set_view(view),
        )
    }

    fn shade(self, mode: ShadeMode) -> Self {
        self.bind(
            vide_core::Prop::Fixed(mode),
            vide_core::Invalidate::Paint,
            |view, mode| {
                view.mode = mode;
            },
        )
    }

    fn alt(self, label: impl Into<String>) -> Self {
        let label = label.into();
        self.label(label.clone()).bind(
            vide_core::Prop::Fixed(label),
            vide_core::Invalidate::Paint,
            |view, label| view.label = label,
        )
    }
}

impl ModelView {
    /// Number of times the viewport was asked to redraw. Tests use this to
    /// confirm a still model does no extra GPU work.
    pub fn renders(&self) -> u64 {
        self.renders
    }

    fn set_projection(&mut self, projection: ModelProjection) {
        if self.projection == projection {
            return;
        }
        self.projection = projection;
        let next = match projection {
            ModelProjection::Perspective => Projection::Perspective {
                fov_y: 45_f32.to_radians(),
                near: 0.05,
                far: 500.0,
            },
            ModelProjection::Orthographic => Projection::Orthographic {
                height: self.model.diagonal() * 1.2,
                near: -500.0,
                far: 500.0,
            },
        };
        self.camera = switch_projection(self.camera, next, 180.0);
    }

    fn set_view(&mut self, view: OrthoView) {
        self.projection = ModelProjection::Orthographic;
        self.camera = ortho_camera(&self.model, view);
        self.cache_key = None;
    }

    fn take_pending(&mut self) {
        let Some(result) = self.pending.borrow_mut().take() else {
            return;
        };
        match result {
            Ok(model) => {
                self.orbit = Orbit::from_model(&model.scene);
                self.camera = auto_frame(&model.scene, self.camera.projection);
                self.model = model.scene;
                self.cache_key = None;
            }
            Err(e) => self.label = e,
        }
    }
}

impl Widget for ModelView {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> Size {
        let mut size = Size::new(240.0, 180.0);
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
        let scale = cx.scale();
        let size = PhysicalSize::new(
            (bounds.width * scale).round().max(1.0) as u32,
            (bounds.height * scale).round().max(1.0) as u32,
        );
        if size.width > 4096 || size.height > 4096 {
            return;
        }
        if self.texture.as_ref().is_none_or(|t| t.size() != size) {
            self.texture = Texture::transparent(size, vide_scene::TextureFormat::Rgba8).ok();
            self.cache_key = None;
        }
        let Some(texture) = self.texture.clone() else {
            return;
        };
        let key = CacheKey {
            size,
            camera: self.camera,
            mode: self.mode,
            model: self.model.id,
        };
        if self.cache_key != Some(key) {
            cx.viewport(ViewportDraw {
                texture: texture.clone(),
                model: self.model.clone(),
                camera: self.camera,
                lighting: self.lighting,
                mode: self.mode,
                background: Color::hex(0x12181C),
            });
            self.cache_key = Some(key);
            self.renders += 1;
        }
        cx.image(ImageDraw::new(&texture, bounds));
    }

    fn event(&mut self, cx: &mut EventCx, event: &Event) {
        if !self.interactive {
            return;
        }
        match event {
            Event::PointerDown(p) if p.button == PointerButton::Primary => {
                self.dragging = true;
                self.panning = false;
                self.last_pointer = p.position;
                cx.capture_pointer();
            }
            Event::PointerDown(p)
                if p.button == PointerButton::Middle || p.button == PointerButton::Secondary =>
            {
                self.panning = true;
                self.dragging = false;
                self.last_pointer = p.position;
                cx.capture_pointer();
            }
            Event::PointerMove(p) if self.dragging => {
                let dx = p.position.x - self.last_pointer.x;
                let dy = p.position.y - self.last_pointer.y;
                self.last_pointer = p.position;
                self.orbit.drag(dx, dy);
                self.camera = self.orbit.camera(self.camera.projection);
                cx.request_paint();
            }
            Event::PointerMove(p) if self.panning => {
                let dx = p.position.x - self.last_pointer.x;
                let dy = p.position.y - self.last_pointer.y;
                self.last_pointer = p.position;
                self.orbit.pan(dx, dy);
                self.camera = self.orbit.camera(self.camera.projection);
                cx.request_paint();
            }
            Event::PointerUp(_) => {
                self.dragging = false;
                self.panning = false;
            }
            Event::Wheel(w) => {
                self.orbit.zoom(-w.delta.y / 80.0);
                self.camera = self.orbit.camera(self.camera.projection);
                cx.request_paint();
            }
            _ => {}
        }
    }

    fn accessibility(&self, info: &mut Accessibility) {
        info.role = Role::Model;
        info.label = self.label.clone();
        info.value = Some(match self.projection {
            ModelProjection::Perspective => "Perspective".into(),
            ModelProjection::Orthographic => "Orthographic".into(),
        });
    }
}
