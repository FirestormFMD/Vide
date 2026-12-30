<p align="center">
  <img src="assets/branding/vide.svg" alt="Vide logo" width="160">
</p>

<h1 align="center">Vide</h1>

<p align="center">A retained-mode desktop UI framework for Rust, rendered with Vulkan.</p>

## Status

Vide is in early development. It can open resizable windows and fill them with a color through Vulkan 1.3. Widgets, text and layout are not built yet. Read the [project plan](docs/plan/README.md) for the design and the [roadmap](docs/plan/roadmap.md) for what comes next.

## Quick start

After [installing the prerequisites](docs/book/src/installation.md), run:

```sh
cargo run --example hello_window
```

```rust
use vide::prelude::*;

fn main() -> vide::Result<()> {
    App::new("Hello")
        .window(
            WindowOptions::new("Hello, Vide")
                .size(640, 400)
                .background(Color::hex(0x00B8B0)),
        )
        .run()
}
```

<img src="docs/book/src/images/hello_window.png" alt="The hello_window example" width="320">

- [The Vide Book](docs/book/src/SUMMARY.md)
- [Examples](examples/README.md)
- [Contributing](CONTRIBUTING.md)
- [Changelog](CHANGELOG.md)

## Planned features

- Retained-mode widget tree with reactive state
- Animations, transitions and springs
- Static 3D model viewing for OBJ files, with perspective and orthographic cameras
- Images and video playback
- Custom title bars and window borders
- Clean, responsive layouts and theming
- Windows, macOS and Linux support
- Thorough guides, examples and API documentation

## License

[Apache-2.0](LICENSE)
