# Vide documentation

This is the map of the repository documentation. Pick the path that matches what you are doing.

## Use Vide in an app

1. [Install the prerequisites](book/src/installation.md).
2. [Start a new project](book/src/new-project.md), or clone this repo and run `cargo run --example counter`.
3. Read [How Vide works](book/src/how-it-works.md).
4. Follow [Your first window](book/src/first-window.md) and [Your first app](book/src/first-app.md).
5. Keep [The Vide Book](book/src/SUMMARY.md) open for concepts, widgets and shipping.

API details live in rustdoc:

```sh
cargo doc -p vide --open
```

## Understand the implementation

- [Architecture](architecture.md): crates, the frame loop, the Vulkan renderer and threading
- [Decision records](decisions/README.md): why 1.0 works this way
- Crate sources under `crates/`

Application developers only depend on the `vide` crate. The other crates are internal.

## Contribute

- [CONTRIBUTING.md](../CONTRIBUTING.md): setup, checks, shaders, GPU tests and the manual checklist
- [AGENTS.md](../AGENTS.md): repository map and working rules for coding agents
- [Documentation standards](../CONTRIBUTING.md#documentation)

## Other files

| File | Purpose |
| --- | --- |
| [`README.md`](../README.md) | Project overview and quick start |
| [`CHANGELOG.md`](../CHANGELOG.md) | What landed in 1.0 |
| [`examples/README.md`](../examples/README.md) | Runnable programs, grouped by topic |
| [`assets/branding/README.md`](../assets/branding/README.md) | Logo files and usage |
