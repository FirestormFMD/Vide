# Framework test: 2026-12-31

This report records a full test of Vide at commit `28460bf` (`main`, milestone 2). The run looked for build, lint, documentation, headless, GPU, window and example issues. Findings are listed even where the suite passed.

## Summary

Headless and CPU tests passed. Formatting, Clippy, rustdoc, license checks, shaders, the book and the link checker also passed. The published examples' interaction tests passed.

This machine cannot render with Vide. Metal reports an Apple Paravirtual device, and KosmicKrisp reports that it found no GPU it can use. Offscreen GPU tests therefore skipped, window tests and the manual checklist could not run, and `hello_window` exited after showing the documented missing-device dialog.

No Vide product defect showed up in the paths this machine can execute. The findings below are coverage gaps, test-reporting behavior, a dependency warning, and small documentation mismatches.

GitHub CI for the same commit succeeded on Linux, Windows, macOS and the docs job. Linux and Windows ran GPU and window tests on lavapipe. GitHub-hosted macOS skipped GPU tests for the same missing-device reason.

## Environment

| Item | Value |
| --- | --- |
| Date | 2026-12-31 |
| Commit | `28460bf23cec3920564117546ba0811198390f2a65859d2f12326b5c5ccc6251` |
| OS | macOS 26.6.2 (25G83), Darwin 25.6.0, arm64 |
| CPU | Apple M5 Pro (Virtual), 6 cores, 10 GB RAM |
| Metal | Apple Paravirtual device |
| Rust used for the main run | 1.98.1 |
| MSRV check | 1.96.0 |
| Vulkan SDK | 1.4.370.0 with KosmicKrisp, installed for this run |
| Display | 1280 × 800 |

Vulkan SDK 1.4.370.0 was installed because the machine had no loader or driver at the start of the run. After `source ~/VulkanSDK/setup-env.sh`, the loader found `libkosmickrisp_icd.json`. `vulkaninfo --summary` then failed with `vkEnumeratePhysicalDevices failed with ERROR_INITIALIZATION_FAILED`.

## Commands and results

### Contributor checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check` | Passed |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | Passed |
| `cargo test --workspace --locked` | Passed: 152 tests reported ok, 0 failed, 0 ignored |
| `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked` | Passed |
| `cargo deny --locked check` | Passed: advisories, bans, licenses and sources ok |
| `scripts/build-shaders.sh --check` with glslang 16.7.0 | Passed |
| `mdbook build docs/book` | Passed |
| `mdbook test docs/book` | Passed |
| `lychee --offline --include-fragments --exclude-path target --exclude-path docs/book/book './**/*.md'` | Passed: 157 links, 0 errors |
| `cargo +1.96.0 check --workspace --all-targets --locked` | Passed |
| `cargo +1.96.0 test --workspace --locked` | Passed |

`cargo test --workspace --locked` was run with `RUSTFLAGS="-D warnings"` and the Vulkan SDK environment loaded.

### Headless example coverage

These tests in `examples/book_screenshots.rs` passed:

- `counter_example_works`
- `task_list_example_works`
- `custom_widget_example_works`

They drive the same builders as the examples: counter clicks and keys, task-list toggles and shortcuts, and the custom slider, mute lock, background analysis and timer.

Workspace unit tests, crate tests and doctests for `vide`, `vide-core`, `vide-platform`, `vide-scene`, `vide-test`, `vide-text`, `vide-vulkan` and `vide-widgets` also passed. `vide-core` covered layout, events, focus, shortcuts, timers and background work.

### GPU and window coverage on this machine

| Check | Result |
| --- | --- |
| `cargo run -p vide-vulkan --example gpu_info` | Failed as expected: `no suitable Vulkan 1.3 device was found: the Vulkan driver found no GPU it can use` |
| Offscreen tests in `vide-vulkan`, `vide-test` and `vide-examples` | Skipped: 20 tests printed a skip message and still reported ok |
| `VIDE_REQUIRE_GPU=1 cargo test --workspace --locked` | Failed as designed: four screenshot tests in `vide-examples` panicked because no device was available |
| `VIDE_WINDOW_TESTS=1` lifecycle test | Failed: `GraphicsUnsupported` with the missing-device reason and the macOS driver hint |
| Bundled `gpu_info.app` with no SDK environment | Loader and KosmicKrisp loaded from the bundle; still no usable GPU |
| `hello_window` | Showed a native alert, then exited with code 1 after OK |
| `gpu_info` with the SDK environment unset | Failed with `the Vulkan loader could not be loaded` |

`hello_window` printed:

```text
Error: GraphicsUnsupported { reason: "no suitable Vulkan 1.3 device was found: the Vulkan driver found no GPU it can use", hint: "Vulkan on macOS needs an Apple Silicon Mac running macOS 26 or newer, with the KosmicKrisp driver bundled in the app or installed through the Vulkan SDK." }
```

The alert title was `Hello cannot start`. The body matched that reason and hint.

### GitHub CI for the same commit

[CI run 52989744893](https://github.com/FirestormFMD/Vide/actions/runs/52989744893) completed successfully.

| Job | Result |
| --- | --- |
| Linux | Clippy, `gpu_info` on llvmpipe, workspace tests, X11 window tests and Wayland window tests passed. Lifecycle reported `validation_enabled: true` and no validation errors. |
| Windows | Clippy, `gpu_info` on llvmpipe, workspace tests and window tests passed. Lifecycle reported `validation_enabled: true` and no validation errors. |
| macOS | Clippy, example builds and workspace tests passed. Bundled `gpu_info` reported no usable GPU, so CI skipped GPU and window tests. |
| Docs and licenses | `cargo deny`, rustdoc, mdBook and lychee passed |

## Findings

### No product defect in the executable headless paths

On this machine, retained-mode behavior that does not need a GPU worked: widget trees, signals, layout, input routing, text shaping, the headless harness and the example interaction tests. Contributor checks listed above also passed on Rust 1.98.1 and on the 1.96.0 MSRV.

Linux and Windows CI for this commit rendered with lavapipe, compared screenshots and ran window tests with validation enabled.

### This virtual Mac cannot run Vide's renderer

The OS and CPU match Vide's macOS requirements: Apple Silicon and macOS 26. Metal is available as `Apple Paravirtual device`. KosmicKrisp still enumerates no GPU. That matches [Troubleshooting](../book/src/troubleshooting.md#virtual-machines) and [decision 0001](../decisions/0001-macos-kosmickrisp.md).

Because of that, these checks remain open on real Mac hardware:

- Offscreen rendering, screenshot comparison and Vulkan validation
- Window lifecycle, resize, minimize and multi-window presentation
- The [manual checklist](../../CONTRIBUTING.md#manual-checklist) for `hello_window`, `mock_interface`, `counter` and `task_list`
- Idle CPU, resize sharpness and display-scale behavior

The [roadmap](../plan/roadmap.md) already marks milestones 0 through 2 as awaiting verification on real macOS and Windows hardware.

### Skipped GPU tests report as passed

Without `VIDE_REQUIRE_GPU`, missing-device GPU tests return early. libtest then prints `ok` and `0 ignored`. In this run, 20 GPU or screenshot tests skipped that way:

- 13 tests in `crates/vide-vulkan/tests/offscreen.rs`
- 3 tests in `crates/vide-test/tests/screenshots.rs`
- 4 screenshot tests in `examples/book_screenshots.rs`

`cargo test --workspace` still exited 0. A green local run on a machine with no Vulkan device therefore does not prove that rendering or screenshots were checked. `VIDE_REQUIRE_GPU=1` is the setting that turns this gap into a failure. The window tests print an explicit skip line when `VIDE_WINDOW_TESTS` is unset.

### Native missing-device dialog works, and the hint is generic

`hello_window` opened a modal alert and exited with code 1 after the alert was dismissed. The message named the missing GPU. The macOS hint tells the reader to use Apple Silicon, macOS 26 and KosmicKrisp. This VM already meets those OS requirements, so the more specific virtual-machine note lives on the troubleshooting page rather than in the dialog.

### Missing SDK environment produces a long loader error

With `VULKAN_SDK` unset, `gpu_info` failed with `the Vulkan loader could not be loaded` and a long `dlopen` search list. That matches the first troubleshooting entry. The message is accurate and noisy.

### Dependency warning: `block` 0.1.6

Every Cargo build printed a future-incompatibility warning for `block v0.1.6`:

```text
static of uninhabited type
static _NSConcreteStackBlock: Class;
```

Cargo traces this to the macOS windowing stack. It is a warning today. A future Rust release is expected to reject that crate until the dependency is updated.

### Documentation mismatches

These did not fail the test run. They are inconsistencies found while following the docs:

- [Installation](../book/src/installation.md) asks for Vulkan SDK 1.4.363.1 or newer, then shows `source ~/VulkanSDK/1.4.370.0/setup-env.sh`. CI and this run used 1.4.370.0.
- [Testing your app](../book/src/testing.md) says `ScreenshotHarness::new_or_skip()` skips when no GPU is available. It does not say that those tests still report as passed.

## What this run did not verify

- Rendering, screenshots, validation layers and window behavior on a physical Mac
- The manual visual and input checklist
- Linux and Windows on this machine; those results come from GitHub CI
- Features that the roadmap still lists as not started: later widgets, animation, custom chrome, images, 3D and video

## Conclusion

Vide's headless framework, docs checks and MSRV build passed on this macOS 26 virtual machine. Rendering could not be tested here because KosmicKrisp found no usable GPU on the paravirtual Metal device. The open items are real-hardware macOS GPU verification, the skipped-test reporting behavior, the `block` 0.1.6 warning, and the small documentation mismatches above.
