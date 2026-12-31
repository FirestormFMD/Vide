# Introduction

Vide is a desktop UI framework for Rust. You describe your interface in plain Rust, Vide keeps that interface alive between frames, and it draws everything directly with Vulkan.

Vide is built for Windows, macOS and Linux. The goal is an interface toolkit that is pleasant to write, uses almost no power while idle, and handles the details that make a desktop app feel native.

## What works today

You can:

- Open one or more windows.
- Build interfaces from text, buttons, fields and the other built-in controls.
- Connect state to the interface with signals.
- Arrange content with flexbox and grid layout, and adapt to window width.
- Handle pointer input, keyboard focus, text editing and shortcuts.
- Follow the system theme, or choose Dark, Light, OLED, Win 7, Win XP or Pixel.
- Draw a custom title bar and window border.
- Test interfaces without opening a window.
- Draw shapes, gradients, shadows, images and text.
- Animate properties with tweens, springs and timelines.
- Show images, play local video and inspect static OBJ models.

The [roadmap](https://github.com/FirestormFMD/Vide/blob/main/docs/plan/roadmap.md) lists remaining verification. Expect small API changes until 1.0 is published.

## Where to go next

Start with [Installation](installation.md), open [your first window](first-window.md), and build [your first app](first-app.md).
