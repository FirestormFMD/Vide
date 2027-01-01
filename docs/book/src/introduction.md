# Introduction

Vide is a desktop UI framework for Rust. You describe your interface in plain Rust, Vide keeps that interface alive between frames, and it draws everything directly with Vulkan.

Vide 1.0 runs on Windows, macOS and Linux. An idle window uses almost no CPU. Windows snap, resize, handle high-DPI scaling, accept IME input and work with screen readers.

## What you can build

You can:

- Open one or more windows, including custom title bars and borders.
- Build interfaces from the built-in controls and your own widgets.
- Connect state to the interface with signals.
- Arrange content with flexbox and grid layout, and adapt to window width.
- Animate properties with tweens, springs and timelines.
- Show images, play local video and inspect static OBJ models.
- Test interfaces without opening a window.

Vide does not target mobile or the web, does not include a markup language, and is not a general 3D engine.

## Where to go next

1. [Install the prerequisites](installation.md).
2. [Start a new project](new-project.md), or clone this repository and run the examples.
3. Read [How Vide works](how-it-works.md).
4. Open [your first window](first-window.md) and build [your first app](first-app.md).

The repository [documentation index](../../README.md) lists the guide, architecture notes, examples and contributor docs.
