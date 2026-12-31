//! OBJ loading, cameras and lighting for Vide model views.
//!
//! Applications use these types through the `vide` crate.

#![forbid(unsafe_code)]

mod camera;
mod obj;

pub use camera::{Orbit, auto_frame, switch_projection};
pub use camera::{OrthoView, ortho_camera, orthographic, perspective};
pub use obj::{LoadError, Model, cube, load_obj, load_obj_bytes};
pub use vide_scene::{Camera, Lighting, Projection, SceneModel, ShadeMode};
