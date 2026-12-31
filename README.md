<p align="center">
  <img src="assets/branding/vide.svg" alt="Vide logo" width="160">
</p>

<h1 align="center">Vide</h1>

<p align="center">A retained-mode desktop UI framework for Rust, rendered with Vulkan.</p>

## Status

Vide is in early development. It has a retained widget tree with reactive state, flexbox and grid layout, a core widget set, input handling, animation and a headless test harness. Rendering goes through Vulkan 1.3. Read the [project plan](docs/plan/README.md) for the design and the [roadmap](docs/plan/roadmap.md) for what comes next.

## Quick start

After [installing the prerequisites](docs/book/src/installation.md), run:

```sh
cargo run --example counter
```

<img src="docs/book/src/images/task_list.png" alt="The task_list example" width="440">

```rust
use vide::prelude::*;

fn main() -> vide::Result<()> {
    App::new("Counter")
        .window(WindowOptions::new("Counter").size(480, 320), |cx| {
            let count = cx.signal(0);
            column()
                .padding(24)
                .gap(12)
                .center()
                .child(text(move || format!("Count: {}", count.get())).font_size(28))
                .child(button("Add one").primary().on_click(move |_| count.update(|c| *c += 1)))
        })
        .run()
}
```

- [The Vide Book](docs/book/src/SUMMARY.md)
- [Examples](examples/README.md)
- [Contributing](CONTRIBUTING.md)
- [Changelog](CHANGELOG.md)

## Features

Available now:

- Retained-mode widget tree with reactive state
- Flexbox and grid layout
- Tweens, springs, timelines and enter or exit fades
- Named themes, including OLED, Win 7, Win XP and Pixel
- Custom title bars and window borders
- Windows, macOS and Linux support
- Guides, examples and API documentation

Planned:

- Static 3D model viewing for OBJ files, with perspective and orthographic cameras
- Images and video playback

## License

[Apache-2.0](LICENSE). The bundled Inter font is under the [SIL Open Font License 1.1](crates/vide-text/fonts/OFL.txt).
