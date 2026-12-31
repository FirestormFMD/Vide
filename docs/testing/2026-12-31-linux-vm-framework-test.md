# Framework test: 2026-12-31

This report records a full test of Vide at commit `28460bf` (`main`, milestone 2). The run looked for build, lint, documentation, headless, GPU, window and example issues. Findings are listed even where the suite passed.

## Summary

Contributor checks, headless tests, GPU tests, screenshot comparisons, window tests and the published examples all passed on this Linux virtual machine. Lavapipe provided a Vulkan 1.4 software device. Validation was enabled for the GPU and window runs. The live examples opened, drew, resized, accepted input and closed cleanly.

No crash, validation error, screenshot mismatch or broken example showed up in the paths this machine can execute. The findings below are a missing-driver user-experience issue, a misleading error message, skipped-test reporting, a debug-build memory measurement, and a few documentation mismatches.

GitHub CI for the same commit succeeded on Linux, Windows, macOS and the docs job.

## Environment

| Item | Value |
| --- | --- |
| Date | 2026-12-31 |
| Commit | `28460bf23cec3920564117546ba0811198390f2a65859d2f12326b5c5ccc6251` |
| OS | Ubuntu 24.04.5 LTS, Linux 6.12.120+, x86_64 |
| CPU | Intel Xeon, 4 cores, 15 GB RAM |
| GPU | None. Mesa lavapipe / llvmpipe 25.2.8, Vulkan 1.4.318 |
| Vulkan loader | 1.3.275 |
| Validation layer | Khronos validation 1.3.275 |
| Rust used for the main run | 1.101.0 |
| MSRV check | 1.96.0 |
| Display | X11, Xfwm4, 1920 × 1200 at 96 DPI; also Xvfb and headless Weston |

The machine started with Rust 1.83 and no Vulkan driver. Rust 1.101.0, Rust 1.96.0, `mesa-vulkan-drivers`, `vulkan-validationlayers`, Weston and the documentation tools were installed for this run. Tests used `VK_DRIVER_FILES=/usr/share/vulkan/icd.d/lvp_icd.json`, matching CI.

`vulkaninfo --summary` failed on `DISPLAY=:1` with an X11 `BadMatch` while creating its probe window. The same driver worked headlessly and Vide opened windows on that display, so the `vulkaninfo` failure is an environment quirk, not a Vide failure.

## Commands and results

### Contributor checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check` | Passed |
| `scripts/build-shaders.sh --check` with glslang 16.7.0 | Passed |
| `cargo clippy --workspace --all-targets --locked` with `RUSTFLAGS=-D warnings` | Passed |
| `cargo run --locked -p vide-vulkan --example gpu_info` | Passed: llvmpipe reported as supported |
| `VIDE_REQUIRE_GPU=1 cargo test --workspace --locked` | Passed: 152 tests reported ok, 0 failed, 0 ignored |
| `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked` | Passed |
| `cargo deny --locked check` | Passed: advisories, bans, licenses and sources ok |
| `mdbook build docs/book` | Passed |
| `mdbook test docs/book` | Passed |
| `lychee --offline --include-fragments --exclude-path target --exclude-path docs/book/book './**/*.md'` | Passed: 157 links, 0 errors |
| `cargo +1.96.0 check --workspace --all-targets --locked` | Passed |
| `cargo +1.96.0 test --workspace --locked` | Passed |

`cargo test --workspace --locked` was also run with `VIDE_REQUIRE_GPU=1` and synchronization validation. Window tests were run separately because the default suite skips them.

The 152 passing tests are 97 unit and integration tests plus 55 doctests. `lifecycle` and `vide-vulkan` window tests print a skip line and still count as a successful binary when `VIDE_WINDOW_TESTS` is unset.

### Headless example coverage

These tests in `examples/book_screenshots.rs` passed:

- `counter_example_works`
- `task_list_example_works`
- `custom_widget_example_works`

They drive the same builders as the examples: counter clicks and keys, task-list toggles and shortcuts, and the custom slider, mute lock, background analysis and timer.

Screenshot tests for the book images and for `mock_interface` at 100%, 150% and 200% matched the stored references.

### GPU and window coverage on this machine

| Check | Result |
| --- | --- |
| Offscreen tests in `vide-vulkan`, `vide-test` and `vide-examples` | Passed on lavapipe with validation |
| `VIDE_WINDOW_TESTS=1` on `DISPLAY=:1` | Passed. Lifecycle reported `frames_presented: 8`, `resized: true`, `idle_frames: 0`, `validation_enabled: true`, no validation errors |
| Same window tests under `xvfb-run` | Passed. Lifecycle reported 6 presented frames, validation on, no errors |
| Same window tests on headless Weston | Passed. Lifecycle reported 5 presented frames, validation on, no errors |
| GPU tests with no ICD and without `VIDE_REQUIRE_GPU` | Skipped. 20 GPU or screenshot tests printed a skip message and still reported ok |
| GPU tests with no ICD and `VIDE_REQUIRE_GPU=1` | Failed as designed |
| `gpu_info` with no ICD | Failed with `no compatible Vulkan driver is installed` |
| `hello_window` with no ICD | Showed a blank window and a `zenity` dialog, then exited with code 1 after OK |

### Live examples

Each example was started as a debug binary on the X11 desktop with lavapipe.

| Example | Result |
| --- | --- |
| `hello_window` | Opened filled with teal. Resize kept the fill. Minimize unmapped the window; restore brought the fill back. Close exited 0 |
| `counter` | Rendered the documented layout. Clicks on `+1`, `−1` and `Reset` updated the count. Reset stayed disabled at 0. Up and Down changed the count. Tab showed a focus ring; Enter activated the focused button. Idle CPU over 5 seconds was 0.00% of one core. Close exited 0 |
| `task_list` | Showed 2 remaining. Ctrl+N added `Record a demo` and changed the count to 3 remaining. Tab moved a visible focus ring. Close exited 0 |
| `mock_interface` | Drew the dashboard with sharp text, cards and thumbnails. Resize reflowed the cards and list. Close exited 0 |
| `two_windows` | Opened Studio and Palette together. Closing Palette left Studio running. Closing Studio exited 0 |
| `hello_canvas`, `shapes`, `text`, `layout` | Drew the documented content and closed with exit 0 |
| `custom_widget` | Drag changed volume to 97%. Left arrow changed it to 92%. Analyze showed `Analyzing…`, then `Peak level -0.8 dB`. Lock mute disabled Mute. After 3 seconds the status became `Ready`. Close ended the process |

The live windows matched the book screenshots for the same examples.

### GitHub CI for the same commit

[CI run 52989744893](https://github.com/FirestormFMD/Vide/actions/runs/52989744893) completed successfully.

| Job | Result |
| --- | --- |
| Linux | Clippy, `gpu_info` on llvmpipe, workspace tests, X11 window tests and Wayland window tests passed |
| Windows | Clippy, `gpu_info` on llvmpipe, workspace tests and window tests passed |
| macOS | Clippy, example builds and workspace tests passed. Bundled `gpu_info` reported no usable GPU, so CI skipped GPU and window tests |
| Docs and licenses | `cargo deny`, rustdoc, mdBook and lychee passed |

## Findings

### No product defect in the executable Linux paths

On this machine, retained-mode behavior, layout, input, text, drawing, offscreen rendering, screenshots and window presentation all worked. Contributor checks passed on Rust 1.101.0 and on the 1.96.0 MSRV. Window tests passed on the live X11 desktop, Xvfb and headless Wayland, with validation enabled and no validation errors.

The live checklist items that this VM can exercise also passed: teal fill, resize, minimize and restore, close with exit 0, mock-interface sharpness and reflow, button hover and press, Tab focus, Enter activation, Ctrl+N, and near-zero idle CPU.

### Missing driver leaves a blank window behind the error dialog

Vide creates the native window before it creates the Vulkan renderer. When no ICD is installed, `hello_window` therefore maps an empty `Hello, Vide` window, then shows `Hello cannot start`. After OK, the process exits 1 and prints:

```text
Error: GraphicsUnsupported { reason: "no suitable Vulkan 1.3 device was found: no driver supports presenting to windows (VK_KHR_surface is missing)", hint: "Install the Vulkan loader and a Vulkan 1.3 driver for your GPU, such as Mesa's Vulkan drivers or the NVIDIA driver." }
```

The dialog is the documented Linux path and `zenity` was present. The blank window stays visible until the dialog is dismissed.

### A missing driver is reported as a missing surface extension

The same missing-ICD setup produced two different reasons:

- `gpu_info` and the headless tests: `no compatible Vulkan driver is installed`
- `hello_window`: `no driver supports presenting to windows (VK_KHR_surface is missing)`

The windowed path checks required surface extensions before it reports that no driver is installed. The hint still tells the reader to install a driver, but the reason names the wrong missing piece.

### Skipped GPU tests report as passed

Without `VIDE_REQUIRE_GPU`, missing-device GPU tests return early. libtest then prints `ok` and `0 ignored`. In the no-ICD run, 20 GPU or screenshot tests skipped that way:

- 13 tests in `crates/vide-vulkan/tests/offscreen.rs`
- 3 tests in `crates/vide-test/tests/screenshots.rs`
- 4 screenshot tests in `examples/book_screenshots.rs`

`cargo test --workspace` still exited 0. A green local run on a machine with no Vulkan device therefore does not prove that rendering or screenshots were checked. `VIDE_REQUIRE_GPU=1` is the setting that turns this gap into a failure. The window tests print an explicit skip line when `VIDE_WINDOW_TESTS` is unset.

This machine did have lavapipe, so the main suite actually rendered. The skip behavior was confirmed afterwards by hiding the ICD.

### Debug `counter` used about 159 MB RSS

An idle debug `counter` process on lavapipe reported 162804 KB RSS, about 159 MB. The plan's memory target is under 100 MB for a simple window on a mid-range laptop. This measurement is a debug build on a software rasterizer, so it does not close or fail that target. A release build on real hardware was not measured here.

### Documentation mismatches

These did not fail the test run. They are inconsistencies found while following the docs:

- [Installation](../book/src/installation.md) asks for Vulkan SDK 1.4.363.1 or newer, then shows `source ~/VulkanSDK/1.4.370.0/setup-env.sh`. CI uses 1.4.370.0.
- [README](../../README.md) lists retained widgets, layout and platform support under "Available now", and leaves drawing, text and the headless harness to the book. The introduction page already says those drawing and text features work today.
- [Testing your app](../book/src/testing.md) says `ScreenshotHarness::new_or_skip()` skips when no GPU is available. It does not say that those tests still report as passed.
- [CONTRIBUTING](../../CONTRIBUTING.md) check commands omit `--locked`. CI passes `--locked` and sets `RUSTFLAGS=-D warnings`.

## What this run did not verify

- A real GPU, hardware Vulkan driver, or a second display with a different scale factor
- Windows and macOS on this machine; those results come from GitHub CI, and macOS GPU rendering is still unverified on CI
- The missing-loader path: this environment always had `libvulkan.so.1`, and hiding it was not permitted
- Release-build cold start, frame time and memory on the hardware named in the plan
- Features that the roadmap still lists as not started: later widgets, animation, custom chrome, image and video playback, and 3D models

## Conclusion

Vide's current milestone 2 feature set passed the contributor checks, GPU tests, window tests and live examples on this Linux virtual machine with lavapipe. The open items are the blank window and misleading reason on the missing-driver path, skipped GPU tests reporting as passed, the debug memory measurement, real-hardware verification, and the documentation mismatches above.
