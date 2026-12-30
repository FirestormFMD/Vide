# Introduction

Vide is a desktop UI framework for Rust. You describe your interface in plain Rust, Vide keeps that interface alive between frames, and it draws everything directly with Vulkan.

Vide is built for Windows, macOS and Linux. The goal is an interface toolkit that is pleasant to write, uses almost no power while idle, and handles the details that make a desktop app feel native.

## What works today

Vide is at the very beginning of development. Right now you can:

- Open one or more windows.
- Fill each window with a color.
- Draw rounded rectangles, gradients, shadows and images.
- Draw styled, wrapped text.
- Resize, minimize and close windows.

Widgets, layout and animation come next. The [roadmap](https://github.com/FirestormFMD/Vide/blob/main/docs/plan/roadmap.md) lists what is planned. Expect the API to change often before 1.0.

## Where to go next

Start with [Installation](installation.md), then open [your first window](first-window.md).
