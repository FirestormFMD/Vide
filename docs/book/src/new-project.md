# Start a new project

This page creates a new Cargo crate that depends on Vide and opens a window. Install the [prerequisites](installation.md) first.

## Create the crate

```sh
cargo new hello-vide
cd hello-vide
```

Add Vide to `Cargo.toml`. The crate is not published on crates.io, so depend on Git:

```toml
[package]
name = "hello-vide"
version = "0.1.0"
edition = "2024"

[dependencies]
vide = { git = "https://github.com/FirestormFMD/Vide" }
```

Vide needs Rust 1.96 or newer. Set `edition = "2024"` to match the framework.

To work from a local checkout instead of Git:

```toml
vide = { path = "../Vide/crates/vide" }
```

Adjust the path so it points at the `crates/vide` directory in your clone.

## Write the program

Replace `src/main.rs` with:

```rust,ignore
use vide::prelude::*;

fn main() -> vide::Result<()> {
    App::new("Hello Vide")
        .window(WindowOptions::new("Hello Vide").size(480, 320), |cx| {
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

Run it:

```sh
cargo run
```

The first build compiles Vulkan, text and media dependencies, so it takes longer than later builds.

## Run the examples from this repository

If you cloned Vide, you can skip creating a crate and run a sample program:

```sh
git clone https://github.com/FirestormFMD/Vide.git
cd Vide
cargo run --example counter
```

[Examples](../../../examples/README.md) lists every sample.

## Headless tests

Enable the `test` feature to drive an interface without a window:

```toml
[dev-dependencies]
vide = { git = "https://github.com/FirestormFMD/Vide", features = ["test"] }
```

See [Testing your app](testing.md).

## Common mistakes

- **`package vide is not found`**: the dependency name is `vide`, and the Git URL must be reachable from your machine.
- **A Rust compiler older than 1.96**: run `rustup update`.
- **`no suitable Vulkan 1.3 device`**: finish [Installation](installation.md), then see [Troubleshooting](troubleshooting.md).
- **On macOS, Vulkan is missing after install**: source the SDK environment in the same terminal, for example `source ~/VulkanSDK/1.4.370.0/setup-env.sh`.

## See also

- [How Vide works](how-it-works.md)
- [Your first window](first-window.md)
- [Your first app](first-app.md)
- [Packaging](packaging.md)
