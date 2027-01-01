<p align="center">
  <img src="assets/branding/vide.svg" alt="Vide logo" width="160">
</p>

<h1 align="center">Vide</h1>

<p align="center">Vulkan based UI framework for Rust. Created with Grok Build.</p>

Vide keeps a tree of widgets alive between frames and redraws only when something changes. Application code is ordinary Rust: you build the interface once, keep state in signals, and bind properties to that state. Vide 1.0 runs on Windows, macOS and Linux.

## Start here

| You want to | Open |
| --- | --- |
| Use Vide in an app | [Documentation index](docs/README.md) → [Installation](docs/book/src/installation.md) → [Start a new project](docs/book/src/new-project.md) |
| Understand how Vide works | [How Vide works](docs/book/src/how-it-works.md) and [Architecture](docs/architecture.md) |
| Browse runnable programs | [Examples](examples/README.md) |
| Change the framework | [Contributing](CONTRIBUTING.md) and [agent guide](AGENTS.md) |

## Quick start

Install the [prerequisites](docs/book/src/installation.md), then clone this repository and run the counter:

```sh
git clone https://github.com/FirestormFMD/Vide.git
cd Vide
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

To add Vide to your own crate, depend on this repository and follow [Start a new project](docs/book/src/new-project.md):

```toml
[dependencies]
vide = { git = "https://github.com/FirestormFMD/Vide" }
```

## What 1.0 includes

- Retained widget tree with reactive signals, handles, focus and shortcuts
- Flexbox and grid layout, plus breakpoints for narrow and wide windows
- Built-in controls, menus, dialogs, scrolling, tables, charts and an HTML document view
- Six themes, visual effects, and native, integrated or custom window chrome
- Animation with transitions, tweens, springs and timelines
- Images, SVG, local video playback and static OBJ model views
- Headless tests through `vide::test`
- Guide, examples and rustdoc

## Requirements

- Rust 1.96 or newer
- A Vulkan 1.3 driver
- Apple Silicon Mac running macOS 26 or newer, with KosmicKrisp

## License

[Apache-2.0](LICENSE). The bundled Inter font is under the [SIL Open Font License 1.1](crates/vide-text/fonts/OFL.txt).
