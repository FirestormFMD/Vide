//! Load Wavefront OBJ files as untrusted input.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use vide_scene::{Color, SceneModel, Texture, Vertex};

/// A loaded model ready to share between views.
#[derive(Clone, Debug)]
pub struct Model {
    /// GPU-neutral mesh.
    pub scene: Arc<SceneModel>,
}

/// Errors from reading an OBJ file.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum LoadError {
    /// The file could not be read.
    #[error("could not read {path}: {reason}")]
    Io {
        /// Path that failed.
        path: PathBuf,
        /// Operating-system message.
        reason: String,
    },
    /// The file is larger than the configured limit.
    #[error("model is {size} bytes, larger than the {limit} byte limit")]
    TooLarge {
        /// Actual size.
        size: usize,
        /// Limit.
        limit: usize,
    },
    /// The OBJ data is damaged or empty.
    #[error("could not load model: {0}")]
    Invalid(String),
}

const MAX_BYTES: usize = 64 * 1024 * 1024;
const MAX_VERTICES: usize = 1_000_000;

/// Loads an OBJ file and its optional MTL from disk.
pub fn load_obj(path: impl AsRef<Path>) -> Result<Model, LoadError> {
    let path = path.as_ref();
    let bytes = std::fs::read(path).map_err(|e| LoadError::Io {
        path: path.to_path_buf(),
        reason: e.to_string(),
    })?;
    load_obj_bytes(&bytes, path.parent())
}

/// Loads OBJ bytes. `dir` is used to resolve MTL and texture paths.
pub fn load_obj_bytes(bytes: &[u8], dir: Option<&Path>) -> Result<Model, LoadError> {
    if bytes.len() > MAX_BYTES {
        return Err(LoadError::TooLarge {
            size: bytes.len(),
            limit: MAX_BYTES,
        });
    }
    let mut cursor = std::io::Cursor::new(bytes);
    let options = tobj::LoadOptions {
        triangulate: true,
        single_index: true,
        ..tobj::LoadOptions::default()
    };
    let (models, materials) = tobj::load_obj_buf(&mut cursor, &options, |p| {
        let resolved = confined(dir, p).ok_or(tobj::LoadError::OpenFileFailed)?;
        tobj::load_mtl_buf(&mut std::io::BufReader::new(
            std::fs::File::open(&resolved).map_err(|_| tobj::LoadError::OpenFileFailed)?,
        ))
    })
    .map_err(|e| LoadError::Invalid(e.to_string()))?;
    let materials = materials.unwrap_or_default();
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    let mut albedo = Color::hex(0xC8D0D4);
    let mut map = None;
    for mesh in models {
        let mesh = mesh.mesh;
        if mesh.positions.len() / 3 > MAX_VERTICES {
            return Err(LoadError::Invalid("model has too many vertices".into()));
        }
        let base = vertices.len() as u32;
        let normals = if mesh.normals.len() == mesh.positions.len() {
            mesh.normals
        } else {
            generate_normals(&mesh.positions, &mesh.indices)
        };
        let has_uv = mesh.texcoords.len() / 2 == mesh.positions.len() / 3;
        for i in 0..mesh.positions.len() / 3 {
            let uv = if has_uv {
                [mesh.texcoords[i * 2], 1.0 - mesh.texcoords[i * 2 + 1]]
            } else {
                [0.0, 0.0]
            };
            vertices.push(Vertex {
                position: [
                    mesh.positions[i * 3],
                    mesh.positions[i * 3 + 1],
                    mesh.positions[i * 3 + 2],
                ],
                normal: [normals[i * 3], normals[i * 3 + 1], normals[i * 3 + 2]],
                uv,
            });
        }
        indices.extend(mesh.indices.iter().map(|i| i + base));
        if let Some(id) = mesh.material_id
            && let Some(material) = materials.get(id)
        {
            if let Some(kd) = material.diffuse {
                albedo = Color::from_f32(kd[0], kd[1], kd[2], material.dissolve.unwrap_or(1.0));
            }
            if map.is_none()
                && let Some(name) = material.diffuse_texture.as_deref()
                && let Some(dir) = dir
                && let Some(texture_path) = confined(Some(dir), Path::new(name))
                && let Ok(decoded) = vide_media::decode_path(&texture_path)
            {
                map = Some(match decoded {
                    vide_media::Decoded::Still(image) => image.texture,
                    vide_media::Decoded::Animated(animation) => {
                        animation.frames[0].0.texture.clone()
                    }
                });
            }
        }
    }
    if vertices.is_empty() || indices.len() < 3 {
        return Err(LoadError::Invalid("model has no triangles".into()));
    }
    Ok(Model {
        scene: Arc::new(SceneModel::new(vertices, indices, albedo, map)),
    })
}

fn confined(dir: Option<&Path>, path: &Path) -> Option<PathBuf> {
    let dir = dir?;
    let base = dir.canonicalize().ok()?;
    let joined = if path.is_absolute() {
        path.to_path_buf()
    } else {
        base.join(path)
    };
    let resolved = joined.canonicalize().ok()?;
    resolved.starts_with(&base).then_some(resolved)
}

fn generate_normals(positions: &[f32], indices: &[u32]) -> Vec<f32> {
    let mut normals = vec![0.0; positions.len()];
    for tri in indices.as_chunks::<3>().0 {
        let i0 = tri[0] as usize;
        let i1 = tri[1] as usize;
        let i2 = tri[2] as usize;
        let p = |i: usize| [positions[i * 3], positions[i * 3 + 1], positions[i * 3 + 2]];
        let a = p(i0);
        let b = p(i1);
        let c = p(i2);
        let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        let n = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        for i in [i0, i1, i2] {
            normals[i * 3] += n[0];
            normals[i * 3 + 1] += n[1];
            normals[i * 3 + 2] += n[2];
        }
    }
    for n in normals.as_chunks_mut::<3>().0 {
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        if len > 1e-8 {
            n[0] /= len;
            n[1] /= len;
            n[2] /= len;
        } else {
            n[1] = 1.0;
        }
    }
    normals
}

/// A unit cube used by tests and the gallery when no file is supplied.
pub fn cube() -> Model {
    let positions = [
        // Front
        [-0.5, -0.5, 0.5],
        [0.5, -0.5, 0.5],
        [0.5, 0.5, 0.5],
        [-0.5, 0.5, 0.5],
        // Back
        [-0.5, -0.5, -0.5],
        [0.5, -0.5, -0.5],
        [0.5, 0.5, -0.5],
        [-0.5, 0.5, -0.5],
    ];
    let faces = [
        ([0, 1, 2, 0, 2, 3], [0.0, 0.0, 1.0]),
        ([1, 5, 6, 1, 6, 2], [1.0, 0.0, 0.0]),
        ([5, 4, 7, 5, 7, 6], [0.0, 0.0, -1.0]),
        ([4, 0, 3, 4, 3, 7], [-1.0, 0.0, 0.0]),
        ([3, 2, 6, 3, 6, 7], [0.0, 1.0, 0.0]),
        ([4, 5, 1, 4, 1, 0], [0.0, -1.0, 0.0]),
    ];
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for (idx, normal) in faces {
        let base = vertices.len() as u32;
        for (n, i) in idx.iter().enumerate() {
            let uv = match n % 4 {
                0 => [0.0, 1.0],
                1 => [1.0, 1.0],
                2 => [1.0, 0.0],
                _ => [0.0, 0.0],
            };
            vertices.push(Vertex {
                position: positions[*i],
                normal,
                uv,
            });
        }
        indices.extend_from_slice(&[base, base + 1, base + 2, base + 3, base + 4, base + 5]);
    }
    Model {
        scene: Arc::new(SceneModel::new(
            vertices,
            indices,
            Color::hex(0x3DCCC7),
            None::<Texture>,
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CUBE: &str = "\
v 0 0 0
v 1 0 0
v 1 1 0
v 0 1 0
f 1 2 3
f 1 3 4
";

    #[test]
    fn loads_a_simple_obj() {
        let model = load_obj_bytes(CUBE.as_bytes(), None).unwrap();
        assert!(model.scene.vertices.len() >= 4);
        assert!(model.scene.indices.len() >= 6);
    }

    #[test]
    fn rejects_empty_and_oversized_input() {
        assert!(load_obj_bytes(b"", None).is_err());
        assert!(load_obj_bytes(b"not an obj", None).is_err());
        let huge = vec![b'v'; MAX_BYTES + 1];
        assert!(matches!(
            load_obj_bytes(&huge, None),
            Err(LoadError::TooLarge { .. })
        ));
    }

    #[test]
    fn keeps_material_paths_inside_the_model_directory() {
        let dir = std::env::temp_dir().join(format!("vide-obj-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("cube.obj"), CUBE).unwrap();
        let outside = dir.parent().unwrap().join("vide-outside.mtl");
        std::fs::write(&outside, "newmtl x\nKd 1 0 0\n").unwrap();
        let escaped = format!(
            "mtllib ../{}\n{CUBE}",
            outside.file_name().unwrap().to_string_lossy()
        );
        // Loading still succeeds; the escaped material is ignored.
        let model = load_obj_bytes(escaped.as_bytes(), Some(&dir)).unwrap();
        assert_eq!(model.scene.albedo, vide_scene::Color::hex(0xC8D0D4));
        let _ = std::fs::remove_file(outside);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn truncated_obj_does_not_panic() {
        let _ = load_obj_bytes(b"v 0 0 0\nv 1 0", None);
        let _ = load_obj_bytes(&[0xff, 0xfe, 0xfd], None);
    }
}
