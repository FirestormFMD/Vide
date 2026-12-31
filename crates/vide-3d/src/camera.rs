//! Framing and orbit controls for a static model.

use glam::{Mat4, Vec3};
use vide_scene::{Camera, Projection, SceneModel};

/// Interactive orbit around a fixed model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Orbit {
    /// Yaw in radians.
    pub yaw: f32,
    /// Pitch in radians, clamped away from the poles.
    pub pitch: f32,
    /// Distance from the target.
    pub distance: f32,
    /// Look-at point.
    pub target: [f32; 3],
}

impl Orbit {
    /// Frames `model` in a three-quarter view.
    pub fn from_model(model: &SceneModel) -> Self {
        let diagonal = model.diagonal();
        Self {
            yaw: 0.7,
            pitch: 0.35,
            distance: diagonal * 1.8,
            target: model.center(),
        }
    }

    /// Applies a drag in logical pixels.
    pub fn drag(&mut self, dx: f32, dy: f32) {
        self.yaw += dx * 0.01;
        self.pitch = (self.pitch + dy * 0.01).clamp(-1.4, 1.4);
    }

    /// Zooms by a wheel delta. Positive values move closer.
    pub fn zoom(&mut self, delta: f32) {
        self.distance = (self.distance * (1.0 - delta * 0.1)).clamp(0.05, 1.0e5);
    }

    /// Pans the look-at point in the camera plane.
    pub fn pan(&mut self, dx: f32, dy: f32) {
        let scale = self.distance * 0.002;
        let right = [self.yaw.cos(), 0.0, -self.yaw.sin()];
        self.target[0] -= right[0] * dx * scale;
        self.target[2] -= right[2] * dx * scale;
        self.target[1] += dy * scale;
    }

    /// Builds a camera for `projection`.
    pub fn camera(self, projection: Projection) -> Camera {
        let target = Vec3::from_array(self.target);
        let rot = Mat4::from_rotation_y(self.yaw) * Mat4::from_rotation_x(self.pitch);
        let eye = target + rot.transform_vector3(Vec3::new(0.0, 0.0, self.distance));
        Camera {
            eye: eye.to_array(),
            target: self.target,
            up: [0.0, 1.0, 0.0],
            projection,
        }
    }
}

/// Builds a camera that frames `model` for the given projection.
pub fn auto_frame(model: &SceneModel, projection: Projection) -> Camera {
    Orbit::from_model(model).camera(projection)
}

/// Switches projection while keeping the model's apparent size.
pub fn switch_projection(camera: Camera, projection: Projection, viewport_height: f32) -> Camera {
    let eye = Vec3::from_array(camera.eye);
    let target = Vec3::from_array(camera.target);
    let distance = (eye - target).length().max(1e-3);
    let next = match (camera.projection, projection) {
        (Projection::Perspective { fov_y, .. }, Projection::Orthographic { near, far, .. }) => {
            Projection::Orthographic {
                height: 2.0 * distance * (fov_y * 0.5).tan(),
                near,
                far,
            }
        }
        (Projection::Orthographic { height, .. }, Projection::Perspective { near, far, .. }) => {
            let fov_y = 2.0 * ((height * 0.5) / distance).atan();
            Projection::Perspective { fov_y, near, far }
        }
        (_, other) => other,
    };
    let _ = viewport_height;
    Camera {
        projection: next,
        ..camera
    }
}

/// Default perspective projection.
pub fn perspective() -> Projection {
    Projection::Perspective {
        fov_y: 45_f32.to_radians(),
        near: 0.05,
        far: 500.0,
    }
}

/// Default orthographic projection sized to `model`.
pub fn orthographic(model: &SceneModel) -> Projection {
    Projection::Orthographic {
        height: model.diagonal() * 1.2,
        near: -500.0,
        far: 500.0,
    }
}

/// Named orthographic views.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrthoView {
    /// Looking along −Z.
    Front,
    /// Looking along −X.
    Side,
    /// Looking along −Y.
    Top,
    /// Classic isometric.
    Isometric,
}

/// Camera for a named orthographic view.
pub fn ortho_camera(model: &SceneModel, view: OrthoView) -> Camera {
    let target = model.center();
    let distance = model.diagonal() * 1.8;
    let (eye, up) = match view {
        OrthoView::Front => (
            [target[0], target[1], target[2] + distance],
            [0.0, 1.0, 0.0],
        ),
        OrthoView::Side => (
            [target[0] + distance, target[1], target[2]],
            [0.0, 1.0, 0.0],
        ),
        OrthoView::Top => (
            [target[0], target[1] + distance, target[2]],
            [0.0, 0.0, -1.0],
        ),
        OrthoView::Isometric => (
            [
                target[0] + distance,
                target[1] + distance,
                target[2] + distance,
            ],
            [0.0, 1.0, 0.0],
        ),
    };
    Camera {
        eye,
        target,
        up,
        projection: orthographic(model),
    }
}
