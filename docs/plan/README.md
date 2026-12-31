# Vide project plan

Vide is a desktop UI framework written in Rust. It keeps a persistent tree of widgets, redraws only when something changes, and renders directly through Vulkan. Application developers use it as an ordinary Rust crate.

This plan was written in December 2026. Crate choices reflect the ecosystem at that time, so check that each dependency is still maintained before adopting it.

## Contents

1. [Architecture](architecture.md): layers, crates, dependencies, the frame loop and the Vulkan renderer
2. [Features](features.md): design of each required feature
3. [Documentation](documentation.md): what documentation ships and how it stays accurate
4. [Roadmap](roadmap.md): milestones, exit criteria, testing and risks
5. [Test reports](../testing/README.md): recorded framework test runs and findings

## Requirements

| Requirement | Approach | Details |
| --- | --- | --- |
| Retained-mode GUI | Persistent widget tree in an arena, addressed by typed handles | [Retained mode](features.md#retained-mode-gui) |
| Animations | Built-in transitions, tweens, springs and timelines | [Animations](features.md#animations) |
| Static 3D models (OBJ), perspective and orthographic | `ModelView` widget that renders to a cached texture | [3D models](features.md#3d-model-rendering) |
| Images and video | `Image` and `Video` widgets over a shared texture system | [Images](features.md#images), [Video](features.md#video) |
| Runs in Rust | Pure Rust API and pure Rust core; no markup language or scripting runtime | [Public API](architecture.md#public-api) |
| Windows, macOS, Linux | `winit` plus a thin native layer; Vulkan 1.3, using KosmicKrisp on macOS | [Platforms](features.md#cross-platform-support) |
| Custom title bar and border | Native, integrated and fully custom decoration modes | [Window chrome](features.md#custom-title-bar-and-border) |
| Clean, responsive UI | Flexbox and grid layout, breakpoints, design tokens, low-latency frames | [Layout and styling](features.md#clean-responsive-ui) |
| Very good documentation | Guide book, full rustdoc, examples, enforced in CI | [Documentation](documentation.md) |

## Goals

- **Pleasant to write.** Common interfaces take a few lines of plain Rust, and compiler errors stay readable.
- **Efficient at rest.** An idle window uses close to zero CPU and GPU.
- **Smooth in motion.** Scrolling, resizing and animation hold the display's refresh rate on integrated graphics.
- **Native-feeling.** Windows snap, resize, handle high-DPI scaling, accept IME input and work with screen readers.
- **Well documented.** Every public item and every feature has documentation and a working example.

## Out of scope for 1.0

- Mobile and web targets
- A general 3D engine: no skeletal animation, physics, shadows or scene editor
- A separate markup or stylesheet language
- Rendering backends other than Vulkan
- Embedding web content

## Performance targets

These are initial targets, to be measured on a mid-range laptop with integrated graphics.

| Metric | Target |
| --- | --- |
| Idle CPU usage | Under 0.5% |
| Frame time with 2,000 visible widgets | Under 8 ms (120 Hz) |
| Cold start to first frame | Under 300 ms |
| Memory for a simple window | Under 100 MB |
| 3D viewport | Smooth camera movement with models up to about 200,000 triangles |

## Open questions

Each has a proposed default so work can proceed.

| Question | Proposed default | Decide by |
| --- | --- | --- |
| Should users be able to orbit the camera around a static model? | Settled: yes, as an opt-in control. See [decision 0009](../decisions/0009-images-and-3d.md). | Milestone 6 |
| Which video backend ships by default? | Settled: `alhazen-core`. See [decision 0010](../decisions/0010-video-backend.md). | Milestone 7 |
| Reserve the `vide` crate name on crates.io? | The name was free in December 2026. Reserving it is the owner's call. | Before first release |

Settled questions are recorded in [`docs/decisions/`](../decisions/README.md). Intel Macs and macOS before 26 are [not supported](../decisions/0001-macos-kosmickrisp.md).
