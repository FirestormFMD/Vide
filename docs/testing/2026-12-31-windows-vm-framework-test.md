# Framework test on a Windows virtual machine: 2026-12-31

This report records a Windows test pass of Vide against commit `28460bf` on `main` (milestone 2, retained core). The goal was to look for functional, visual, input and documentation problems, and to record the outcome even where nothing failed.

## Summary

The automated suite, the example apps and the extra interaction checks all ran on this machine. No crashes, validation errors, screenshot mismatches or broken example flows showed up.

One product issue did show up: laying out Chinese or Japanese text prints ICU4X errors to standard error, and line breaks fall between characters rather than at dictionary word boundaries. Glyphs themselves still draw when a system CJK font is installed. Details are under [Issues found](#issues-found).

This pass is **not** the real-hardware verification the [roadmap](../plan/roadmap.md) still asks for. The machine was a Windows Server 2022 virtual machine with a software Vulkan device, not a Windows 10/11 PC with a vendor GPU driver.

## Environment

| Item | Value |
| --- | --- |
| OS | Windows Server 2022 Datacenter, build 20348, x86_64 |
| Display | 1024 × 768, one virtual display, 100% scale |
| GPU reported by Windows | Virtual Display Driver, plus a VirtIO GPU adapter with no Vulkan ICD |
| Vulkan device used | `llvmpipe (LLVM 23.1.8, 256 bits)`, Mesa lavapipe 26.3.3, Vulkan 1.4.363 |
| Validation | Khronos validation layer from Vulkan SDK 1.4.370.0 |
| Rust | 1.101.0, `x86_64-pc-windows-msvc` |
| Linker | MSVC 14.44 from Visual Studio 2022 Build Tools |
| Vide revision | `28460bf23cec3920564117546ba0811198390f2a65859d2f12326b5c5ccc6251` |

`cargo run -p vide-vulkan --example gpu_info` reported the lavapipe device as supported, with a maximum texture size of 16384 and the descriptor-indexing features Vide requires.

## What was run

### Repository checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check` | Passed |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | Passed |
| `RUSTFLAGS=-D warnings cargo build --workspace --all-targets --examples --locked` | Passed |
| `VIDE_REQUIRE_GPU=1 VIDE_WINDOW_TESTS=1 cargo test --workspace --locked` | Passed |
| `RUSTDOCFLAGS=-D warnings cargo doc --workspace --no-deps --locked` | Passed |

`mdbook`, `cargo-deny` and `lychee` were not installed on this machine, so those documentation and license checks were not re-run here. GitHub CI for the same commit had already passed the Linux, Windows, macOS and Docs jobs.

### Automated tests

With a GPU required and window tests enabled:

- Unit, integration and example tests passed, including offscreen drawing, screenshot comparisons against the book and example reference images, and the retained-core interaction tests.
- `lifecycle` opened two windows, resized one, delivered keyboard input, and reported `frames_presented: 9`, `resized: true`, `ui_frames: 4`, `idle_frames: 0`, `validation_enabled: true` and no validation errors.
- `vide-vulkan` `window` tests reported `window: ok`.
- Doc-tests passed for every crate.

Screenshot tests matched the stored reference images at 100%, 150% and 200% scale for the mock interface.

### Extra headless checks

A temporary harness drove the public test API beyond the checked-in tests. These all passed:

- Counter: arrow keys, disabled Reset, Tab focus, visible focus ring, Enter activation.
- A clipped 12-item list, Ctrl+N, and wheel input on a list that cannot scroll.
- Layout reflow and `auto_columns` wrapping when the window shrinks.
- Clicks on disabled buttons, Unicode and truncated text, state surviving a resize, headless timers staying still until `advance`, stacked buttons, `App::run` with no windows, and a zero-size window.

### Example apps on a real window

Each example opened, drew, and exited with code 0 after the close button:

`hello_window`, `counter`, `task_list`, `mock_interface`, `two_windows`, `layout`, `shapes`, `text`, `custom_widget`, `hello_canvas`.

Observed behavior:

- `hello_window` filled the client area with `#00B8B0`. After a resize to 800 × 500 and after minimize/restore, the fill still covered the window. Closing returned exit code 0.
- `counter` started at `Count: 0` with Reset disabled. Clicking `+1` changed the count to 1 and enabled Reset. Up arrow incremented again. Tab moved a visible focus ring. Enter and Space activated the focused button and changed the count. Hover was delivered over `+1`.
- `task_list` showed the three starting tasks and `2 remaining`. Ctrl+N added `Record a demo` and updated the header to `3 remaining`.
- `mock_interface` matched the book screenshot. Enlarging the window reflowed the cards and un-truncated the middle project title.
- `two_windows` opened Studio and Palette. Closing Studio left Palette open. Closing Palette ended the process with exit code 0.
- `layout`, `shapes`, `text`, `custom_widget` and `hello_canvas` matched the corresponding book screenshots.
- Idle `counter` and `task_list` used 0 ms of CPU over a 3 second sample. Working set was about 88 MB.

## Issues found

### Chinese and Japanese line breaking lacks dictionary data

**Severity:** medium for CJK interfaces; Latin UI is unaffected.

Vide depends on `parley` 0.14 with default features. That build does not enable Parley's `complex-scripts` feature, so ICU4X has no Chinese/Japanese segmentation model.

What happened on this machine:

- Drawing or wrapping Japanese or Chinese text printed `ICU4X data error: No segmentation model for complex script: Chinese/Japanese` to standard error, once per layout.
- With Windows CJK fonts installed (Yu Gothic, Microsoft YaHei, Malgun Gothic and others), a real window drew `日本語テスト 中文测试 한국어` correctly.
- At a 120 px wrap width, both Japanese and Chinese wrapped, and each line stayed inside the width. Breaks fell between characters, including inside words such as `単語` and `必要`.
- The same ICU4X message appeared with only the bundled font.

The [Text](../book/src/text.md) guide already notes limited line breaking for Thai, Lao, Khmer and Burmese. It does not mention the Chinese/Japanese dictionary gap or the standard-error message. The `text` example also says Vide has "full Unicode support", which overstates wrapping quality for CJK.

A likely fix is to enable `parley`'s `complex-scripts` feature, or to supply dictionaries at runtime, and then document the remaining limits.

### No other product defects in this pass

The following were checked and did not fail:

- Window open, resize, minimize, restore and close
- Multi-window lifetime
- Pointer click, hover, keyboard focus, Enter, Space, arrow keys and Ctrl+N
- Idle redraw (lifecycle `idle_frames` was 0; example processes used no measurable CPU while idle)
- Vulkan validation on lavapipe
- Screenshot comparison against stored references
- Headless `TestUi` interaction for the current widget set

An early automated click on `counter` missed the `+1` button because the click coordinates were guessed. A later click in client coordinates incremented the count, so that miss was a test-script error, not a framework bug.

## Already documented limitations confirmed, not new defects

These match the current guides and were not treated as regressions:

- Scrolling is not implemented; overflow is clipped.
- Text editing, IME and selection are not available yet.
- The built-in widget set is `text`, `rich_text` and `button`.
- Themes are not available yet; the default look is dark.
- `TestUi` uses only the bundled font, so missing-glyph boxes can appear in headless tests even when a real window would fall back to a system font.

## What this pass did not cover

- A vendor Vulkan driver on Windows 10 or 11 hardware
- Moving a window between displays with different scale factors
- macOS or Linux in this run (those platforms were not the machine under test)
- Touch, pen, IME, clipboard and screen readers
- Performance targets other than a short idle-CPU sample
- `mdbook`, `cargo-deny` and `lychee` on this machine
- Device-loss recovery

## Outcome

Vide's current Windows build is usable for the milestone 0–2 feature set on this lavapipe VM: windows, drawing, text, widgets, input and the headless harness all worked. The open defect from this pass is CJK dictionary line breaking and the ICU4X error printed while laying out Chinese or Japanese text.
