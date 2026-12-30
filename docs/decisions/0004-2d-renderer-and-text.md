# 0004. 2D renderer and text stack

Status: Accepted, 2026-12-30

## Context

Milestone 1 adds the first drawing pipeline and text. Several details in the plan were open, and the newest text crates need a newer compiler than the minimum set in [decision 0003](0003-initial-toolchain-and-api.md).

## Decisions

- **Rust 1.96 minimum.** `parley` 0.14 requires it. `vello_cpu` 0.5 requires 1.89. Staying on 1.88 would have pinned releases several versions behind.
- **Glyph rasterization through `vello_cpu`'s text support.** `parley_draw` does not exist on crates.io or in the Parley repository. `vello_cpu` draws outlines, COLR glyphs and bitmap emoji through `glifo`, which uses `skrifa`. Vide uses `skrifa` directly to measure glyphs and detect color glyphs. The portable SIMD path is used so reference images match across CPUs.
- **Inter as the bundled font.** One variable font file covers every weight. It is licensed under the SIL Open Font License 1.1, which is kept beside the font.
- **fontconfig is loaded at runtime on Linux**, so building needs no extra development packages.
- **Own geometry types.** `vide-scene` keeps small `f32` types. `kurbo` is used only inside `vide-text` through `vello_cpu`.
- **Logical coordinates in the display list.** A `DisplayList` carries a scale factor and the renderer snaps shape edges to physical pixels. Glyphs are the exception and are placed in physical pixels, because they are rasterized for one scale.
- **Textures are CPU-side shared handles.** The renderer uploads them on first use, uploads only changed regions later, and frees them when the last handle is gone. This keeps display lists self-contained and prepares for device-loss recovery. Textures are limited to 4096 pixels per side, which every Vulkan 1.3 device supports.
- **Texture table.** Up to 1024 textures, or fewer if the device limit is lower. Idle textures are evicted when the table is full. A single frame needing more fails with an error.
- **Clipping.** Square clips become scissor rectangles. Rounded clips form a chain evaluated in the shader, so any nesting depth works.
- **Corner radii** are capped at half the shorter side, which keeps the distance function in the shader simple.
- **Glyph atlas.** Pages double in size as they fill. Growth and resets create a new texture, so display lists built earlier remain valid. When a page of the maximum size is full, the cache starts over.
- **Pipeline cache.** Stored in the per-user cache directory with a checksum and driver identity. `Renderer` leaves persistence off unless given a directory; `App` turns it on.
- **Shaders** are compiled with a pinned glslang 16.7.0 by `scripts/build-shaders.sh`, and CI checks that the committed SPIR-V matches.
- **Provisional drawing API.** `App::canvas_window` and `Canvas` expose the renderer until the widget API arrives in milestone 2.
- **Deferred.** Offscreen layers for group opacity and blur, CPU-rasterized vector paths, and a distance-field path for very large text are not needed for milestone 1 and wait until a later milestone uses them.

## Consequences

- Applications carry about 0.9 MB of font data and must include the font license when distributing.
- Every texture is held in both CPU and GPU memory. Milestone 6 may add a way to drop the CPU copy of large images.
