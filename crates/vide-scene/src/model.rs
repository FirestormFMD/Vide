//! Backend-neutral 3D scene data drawn by [`ViewportDraw`].

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::{Color, Texture};

static NEXT_MODEL: AtomicU64 = AtomicU64::new(1);

/// One mesh vertex in model space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertex {
    /// Position.
    pub position: [f32; 3],
    /// Unit normal.
    pub normal: [f32; 3],
    /// Texture coordinates.
    pub uv: [f32; 2],
}

/// Indexed triangle mesh shared by every view of the same model.
#[derive(Clone, Debug)]
pub struct SceneModel {
    /// Identifier used to share GPU buffers.
    pub id: u64,
    /// Vertices.
    pub vertices: Arc<[Vertex]>,
    /// Triangle indices.
    pub indices: Arc<[u32]>,
    /// Unique undirected edges as a line list, for wireframe drawing.
    pub edges: Arc<[u32]>,
    /// Diffuse color used when `map` is missing.
    pub albedo: Color,
    /// Optional diffuse texture.
    pub map: Option<Texture>,
    /// Axis-aligned bounds: min then max.
    pub bounds: ([f32; 3], [f32; 3]),
}

impl SceneModel {
    /// Builds a model and assigns it a process-wide identifier.
    pub fn new(
        vertices: impl Into<Arc<[Vertex]>>,
        indices: impl Into<Arc<[u32]>>,
        albedo: Color,
        map: Option<Texture>,
    ) -> Self {
        let vertices = vertices.into();
        let indices = indices.into();
        let edges = unique_edges(&indices);
        let bounds = bounds_of(&vertices);
        Self {
            id: NEXT_MODEL.fetch_add(1, Ordering::Relaxed),
            vertices,
            indices,
            edges: edges.into(),
            albedo,
            map,
            bounds,
        }
    }

    /// Center of the bounding box.
    pub fn center(&self) -> [f32; 3] {
        let (min, max) = self.bounds;
        [
            (min[0] + max[0]) * 0.5,
            (min[1] + max[1]) * 0.5,
            (min[2] + max[2]) * 0.5,
        ]
    }

    /// Length of the bounding-box diagonal.
    pub fn diagonal(&self) -> f32 {
        let (min, max) = self.bounds;
        let dx = max[0] - min[0];
        let dy = max[1] - min[1];
        let dz = max[2] - min[2];
        (dx * dx + dy * dy + dz * dz).sqrt().max(1e-4)
    }
}

fn unique_edges(indices: &[u32]) -> Vec<u32> {
    let mut edges = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for tri in indices.as_chunks::<3>().0 {
        for (a, b) in [(tri[0], tri[1]), (tri[1], tri[2]), (tri[2], tri[0])] {
            let key = if a < b { (a, b) } else { (b, a) };
            if seen.insert(key) {
                edges.push(key.0);
                edges.push(key.1);
            }
        }
    }
    edges
}

fn bounds_of(vertices: &[Vertex]) -> ([f32; 3], [f32; 3]) {
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for v in vertices {
        for i in 0..3 {
            min[i] = min[i].min(v.position[i]);
            max[i] = max[i].max(v.position[i]);
        }
    }
    if !min[0].is_finite() {
        return ([0.0; 3], [0.0; 3]);
    }
    (min, max)
}

/// How the camera projects the model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Projection {
    /// Perspective with a vertical field of view in radians.
    Perspective {
        /// Vertical field of view in radians.
        fov_y: f32,
        /// Near plane.
        near: f32,
        /// Far plane.
        far: f32,
    },
    /// Orthographic with a vertical size in model units.
    Orthographic {
        /// Visible height in model units.
        height: f32,
        /// Near plane.
        near: f32,
        /// Far plane.
        far: f32,
    },
}

/// Camera looking at the model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// Eye position.
    pub eye: [f32; 3],
    /// Point the camera looks at.
    pub target: [f32; 3],
    /// Up direction.
    pub up: [f32; 3],
    /// Projection.
    pub projection: Projection,
}

/// Key light, fill light and ambient term.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lighting {
    /// Direction toward the key light.
    pub key_dir: [f32; 3],
    /// Direction toward the fill light.
    pub fill_dir: [f32; 3],
    /// Ambient intensity in `0..=1`.
    pub ambient: f32,
}

impl Default for Lighting {
    fn default() -> Self {
        Self {
            key_dir: [0.45, 0.8, 0.4],
            fill_dir: [-0.5, 0.2, 0.3],
            ambient: 0.22,
        }
    }
}

/// How the mesh is shaded.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShadeMode {
    /// Smooth normals and lighting.
    #[default]
    Lit,
    /// Face lighting with generated face normals.
    Flat,
    /// Line drawing of unique edges.
    Wireframe,
}

/// A 3D view rendered into `texture` before the 2D pass composites it.
#[derive(Clone, Debug)]
pub struct ViewportDraw {
    /// Destination texture. Its size is the viewport size in pixels.
    pub texture: Texture,
    /// Model to draw.
    pub model: Arc<SceneModel>,
    /// Camera.
    pub camera: Camera,
    /// Lighting.
    pub lighting: Lighting,
    /// Shading mode.
    pub mode: ShadeMode,
    /// Clear color.
    pub background: Color,
}

impl PartialEq for ViewportDraw {
    fn eq(&self, other: &Self) -> bool {
        self.texture == other.texture
            && self.model.id == other.model.id
            && self.camera == other.camera
            && self.lighting == other.lighting
            && self.mode == other.mode
            && self.background == other.background
    }
}
