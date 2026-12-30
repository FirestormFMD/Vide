<p align="center">
  <img src="assets/branding/vide.svg" alt="Vide logo" width="160">
</p>

<h1 align="center">Vide</h1>

<p align="center">A retained-mode desktop UI framework for Rust, rendered with Vulkan.</p>

## Status

Vide is in early development. It can open resizable windows and draw shapes, images and text through Vulkan 1.3. Widgets and layout are not built yet. Read the [project plan](docs/plan/README.md) for the design and the [roadmap](docs/plan/roadmap.md) for what comes next.

## Quick start

After [installing the prerequisites](docs/book/src/installation.md), run:

```sh
cargo run --example mock_interface
```

<img src="docs/book/src/images/mock_interface.png" alt="The mock_interface example" width="720">

```rust
use vide::prelude::*;

fn main() -> vide::Result<()> {
    App::new("Hello")
        .canvas_window(WindowOptions::new("Hello, Vide").size(640, 400), |canvas| {
            let card = canvas.bounds().inset(80.0);
            canvas.quad(Quad::new(card, Color::hex(0x00B8B0)).radius(16.0));
            canvas.text_centered("Hello, Vide", card, &TextStyle::new().size(32.0).bold());
        })
        .run()
}
```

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

[Apache-2.0](LICENSE). The bundled Inter font is under the [SIL Open Font License 1.1](crates/vide-text/fonts/OFL.txt).
