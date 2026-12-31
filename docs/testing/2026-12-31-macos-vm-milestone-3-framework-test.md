# Framework test on a macOS virtual machine: 2026-12-31, milestone 3

This report records a macOS test pass of Vide against commit `1e92ce0` on `main` (milestone 3, widgets, styling and responsive layout). The goal was to look for functional, input, accessibility and documentation problems, and to record the outcome even where nothing failed.

An earlier macOS report on the same date covered milestone 2 at commit `28460bf`. This pass re-ran the contributor checks and the headless milestone 3 checks against the current tree.

## Summary

Formatting, Clippy, rustdoc, license checks, shaders, the book and the link checker passed. Headless unit tests, integration tests, example interaction tests and doctests passed. This machine still cannot render with Vide: KosmicKrisp reports that it found no GPU it can use. Offscreen GPU tests therefore skipped, screenshot comparison could not run, and window tests failed with `GraphicsUnsupported`.

Headless checks found the same milestone 3 product issues already recorded on Windows, plus a few macOS-specific gaps:

- A menu does not reopen on the first click after Escape. The second File click opens it.
- Overlay dismiss layers become unlabeled buttons and collect the labels of their children.
- Menus and dropdowns open at the click point, so the panel overlaps the control.
- Dialog focus starts on the dialog, and Escape leaves the dialog open.
- `.selected()` is exposed to accessibility, and the stored settings screenshots show no selected sidebar or tab style.
- The stored settings screenshots show a checked checkbox as two short bars.
- `split_pane` asks for a 6-pixel splitter, then `.fill()` replaces that width. In a 600-pixel headless window the splitter measured 150 pixels wide.
- `vide::test::window` keeps Control shortcuts and the dark theme, so it does not exercise Command shortcuts or the light macOS appearance.
- Older examples still paint with the dark `palette` constants. This desktop is light, so those colors would clash once a window can draw. This run could not confirm that on a live painted window.

Chinese and Japanese layout still prints the ICU4X segmentation error already described in the Text guide. While the missing-device alert is up, `hello_window` leaves a blank light window on screen and uses most of one CPU core.

The [roadmap](../plan/roadmap.md) still asks for verification on real macOS hardware. This machine was a macOS 26.6.2 virtual machine with a paravirtual Metal device.

## Environment

| Item | Value |
| --- | --- |
| OS | macOS 26.6.2 (25G83), Darwin 25.6.0, arm64 |
| CPU | Apple M5 Pro (Virtual), 6 cores, 10 GB RAM |
| Metal | `AppleParavirtGPU` |
| Display | 1280 × 800 |
| System theme | Light (`AppleInterfaceStyle` unset) |
| Vulkan | SDK 1.4.370.0 with KosmicKrisp; `vulkaninfo --summary` failed with `vkEnumeratePhysicalDevices failed with ERROR_INITIALIZATION_FAILED` |
| Rust | 1.98.1 for the main run; 1.96.0 for the MSRV check |
| Vide revision | `1e92ce0ad9a44f99546ea81f1ddc930728b3f09b4895f88113c483f1bfbdc647` |

Vulkan SDK 1.4.370.0 was already installed from the earlier macOS run. After `source ~/VulkanSDK/setup-env.sh`, the loader found KosmicKrisp. Device enumeration still failed.

GitHub CI for the same commit succeeded: [run 53036947083](https://github.com/FirestormFMD/Vide/actions/runs/53036947083). Linux and Windows ran GPU and window tests on lavapipe. The macOS job bundled KosmicKrisp, found no usable GPU, and skipped GPU and window tests.

## What was run

### Repository checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check` | Passed |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | Passed |
| `cargo test --workspace --locked -- --nocapture` | Passed: 108 unit, integration and example tests, plus 75 doctests |
| `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked` | Passed |
| `cargo deny --locked check` | Passed: advisories, bans, licenses and sources ok |
| `mdbook build docs/book` | Passed |
| `mdbook test docs/book` | Passed |
| `lychee --offline --include-fragments --exclude-path target --exclude-path docs/book/book './**/*.md'` | Passed: 191 links ok, 0 errors |
| `scripts/build-shaders.sh --check` with glslang 16.7.0 | Passed |
| `cargo +1.96.0 check --workspace --all-targets --locked` | Passed |
| `cargo +1.96.0 test --workspace --locked` | Passed: 183 tests reported ok |

The workspace test run used `RUSTFLAGS="-D warnings"` and the Vulkan SDK environment. Example interaction tests `counter_example_works`, `task_list_example_works`, `custom_widget_example_works` and `settings_example_adapts_to_width` passed. `settings_example_adapts_to_width` resizes to 480 and 960 pixels and switches the settings theme to Light.

### GPU and window coverage on this machine

| Check | Result |
| --- | --- |
| `cargo run --locked -p vide-vulkan --example gpu_info` | Failed: `no suitable Vulkan 1.3 device was found: the Vulkan driver found no GPU it can use` |
| Offscreen tests in `vide-vulkan`, `vide-test` and `vide-examples` | Skipped: 20 tests printed a skip message and still reported ok |
| `VIDE_REQUIRE_GPU=1 cargo test --workspace --locked` | Failed as designed: four screenshot tests in `vide-examples` panicked because no device was available. Cargo stopped at that package. |
| `VIDE_REQUIRE_GPU=1` on `vide-test` screenshots and `vide-vulkan` offscreen tests | Failed as designed: 3 screenshot tests and 13 offscreen tests panicked |
| `VIDE_WINDOW_TESTS=1` lifecycle test | Failed: `GraphicsUnsupported` with the missing-device reason and the macOS driver hint |
| Bundled `gpu_info.app` with no SDK environment | Loader and KosmicKrisp loaded from the bundle; still no usable GPU |
| `hello_window` | Showed a native alert over a blank light window, then exited with code 1 after OK |
| `gpu_info` with the SDK environment unset | Failed with `the Vulkan loader could not be loaded` |

`hello_window` left standard output and standard error empty. The alert title was `Hello cannot start`. The body named the missing GPU and the macOS driver hint. While the alert was up, the process used 2.72 seconds of CPU over a 3 second sample and stayed near 90% CPU.

### Extra headless checks

A temporary harness drove the public test API beyond the checked-in tests. These passed:

- Dropdown open and overlay inspection.
- Tooltip remaining hidden until 400 ms.
- `scroll_view` moving `Row 0` from y = 0 to y = -80.
- `virtual_list` hiding later rows before scroll and mounting nearby rows after scroll.
- Settings at 720 pixels showing a sidebar, at 500 and 639 pixels showing tabs, and at 640 pixels showing the sidebar again.
- Command select-all, copy, cut and paste on a text field.
- `ThemePreference::System` with a light system scheme resolving to the light theme.

The same harness found the menu reopen failure, the overlay accessibility labels, dialog focus order, dropdown placement and splitter width recorded below.

## Issues found

### Menus do not reopen on the first click after they close

**Severity:** high for menu use.

`menu()` keeps a local `open` signal. A click on File sets `open` to true and mounts the overlay. Escape closes the overlay. The local `open` flag stays true. The next File click then sets `open` to false and returns without opening the menu. A second File click is required to open it again.

In this run, File opened `New`. Escape closed the menu. The first later File click left `New` absent. The second later File click opened it.

Dropdowns do not use this toggle flag, so they reopen on the next click.

The checked-in menu tests open a menu once. They do not close and reopen it.

### Checked checkboxes draw two bars instead of a tick

**Severity:** medium. The control still toggles.

`CheckBox::paint` draws the checked mark as two axis-aligned quads: a 4×2 bar and a 7×2 bar. The stored settings screenshots, captured on a machine with a GPU, show that mark as two dashes. This Mac could not redraw those screenshots. The headless checkbox still reported `checked: Some(true)`.

### Selected buttons, tabs and sidebar items have no visual selected state

**Severity:** medium for keyboard and pointer users who need to see the current section.

`.selected()` updates accessibility state. `Button::style` never reads `WidgetState::selected`. Tabs and the settings sidebar are subtle buttons with `.selected(...)`. Headless settings at 720 pixels reported `General` as selected. The stored settings screenshots show General and Appearance with the same sidebar treatment, and the compact tab labels with the same treatment.

The [features plan](../plan/features.md) asks for state styles for selected.

### Overlay dismiss layers become buttons and collect child labels

**Severity:** medium for tests and screen readers.

`open_menu` mounts a full-window `stack().fill().on_click(...)`. A clickable node with the default role becomes `Role::Button`. If that node has no label, Vide joins the labels of its descendants. After opening File, the tree contained:

```text
Button "New" [0, 0, 800x600]
```

A dropdown produced `Button "Comfortable Compact"`. A context menu produced `Button "Rename"`. The About dialog produced a button labeled `About Vide Dialog body Close`, in addition to the dialog and the Close button.

Two widgets were labeled `Compact` after the dropdown opened: the menu item and the label inside it. `ui.click("New")` matches more than one widget, or matches the overlay instead of the menu item.

### Menus and dropdowns open at the click point

**Severity:** low to medium. The menu is usable, but it covers the control that opened it.

The overlay places the panel at the pointer position plus 4 pixels. In an 800×600 headless window, the Comfortable dropdown button occupied `[0, 0, 112x35.6]` and the menu opened at `[56, 21.8]`, overlapping the button. File opened its menu at `[25.8, 21.8]` over a 51.7×35.6 button.

### Dialog focus starts on the dialog, and Escape leaves it open

**Severity:** medium for keyboard use.

The accessibility guide says Tab stays inside an open dialog. Before any key, nothing was focused. The first Tab focused `Dialog "About Vide"`. The second Tab focused `Button "About Vide Dialog body Close"`. Escape left the dialog open. The accessibility guide documents Escape for menus, not for dialogs.

### Split panes ignore the 6-pixel splitter width

**Severity:** medium. The divider is much wider than the layout code requests.

`split_pane` builds the splitter with `.width(6).fill()`. `fill()` sets both width and height to fill the parent, so the 6-pixel width is discarded. In a 600×400 headless window with a 0.5 ratio, the splitter bounds were `[300, 0, 150x400]`.

### Headless window tests keep Control shortcuts and the dark theme

**Severity:** medium for macOS test coverage.

A real macOS window uses Command shortcuts and `ThemePreference::System`. `vide::test::window` starts from `UiConfig::default()`, which uses Control shortcuts and the dark theme. The [Testing your app](../book/src/testing.md) guide already says test shortcuts use Control unless the caller sets Command. An app tested only through `vide::test::window` on macOS therefore never sends Command clipboard shortcuts, and never follows the light system appearance of this desktop.

With `ShortcutConvention::Command`, Mod+A, Mod+C, Mod+X and Mod+V edited a field from `Ada` to empty and back to `Ada`. Control+A followed by typing `Z` left `AdaZ`, because Control is not the primary modifier.

### Dark `palette` colors remain in older examples

**Severity:** high for those examples on a light desktop, once a window can draw.

Real windows default to `ThemePreference::System`. This machine is light. Several milestone 2 examples still hard-code `palette` colors, which are the dark theme: `counter`, `task_list`, `layout` and `custom_widget`. Built-in widgets read the active theme. Headless screenshot tests stay on the dark theme, so the stored book images still show the dark look.

This run could not paint those examples, so it did not re-observe the live contrast failures recorded on Windows. The source and the light system theme are enough to expect the same clash on a Mac that can render.

### Missing GPU leaves a blank window and spins while the alert is up

**Severity:** medium on this missing-device path.

`hello_window` opened a blank light `Hello, Vide` window and a native `Hello cannot start` alert. The process stayed near 90% CPU until the alert was dismissed, then exited with code 1. The dialog itself matches the documented missing-device path from the milestone 2 macOS run. The idle spin while the alert is visible is the extra cost on this machine.

### Chinese and Japanese line breaking still lacks dictionary data

**Severity:** medium for CJK interfaces. Already documented.

Laying out `日本語の単語が必要です。` and `中文测试需要换行。` with system fonts printed `ICU4X data error: No segmentation model for complex script: Chinese/Japanese`. Both strings wrapped to two lines at 120 px. The bundled-font layout printed the same error. The [Text](../book/src/text.md) guide already describes this. The `text` example still says Vide shapes text with "full Unicode support".

### Documentation mismatches

These did not fail the test run. They are inconsistencies found while following the docs:

- [README](../../README.md) still lists "Theming and a full widget set" under Planned. Milestone 3 has landed, and the introduction page already says those features work.
- [Widgets and handles](../book/src/widgets.md) still says `palette` holds the colors the built-in widgets use. Built-in widgets now read the active theme.
- [Text](../book/src/text.md) still says text cannot be selected or edited. Fields, selection and clipboard shortcuts are in milestone 3. The same page still says the default canvas text color is white.
- [Installation](../book/src/installation.md) asks for Vulkan SDK 1.4.363.1 or newer, then shows `source ~/VulkanSDK/1.4.370.0/setup-env.sh`.
- [CONTRIBUTING](../../CONTRIBUTING.md) check commands omit `--locked`. CI passes `--locked` and sets `RUSTFLAGS=-D warnings`.
- [Testing your app](../book/src/testing.md) says `ScreenshotHarness::new_or_skip()` creates an offscreen renderer when a GPU is available. It does not say that a missing GPU skips the test and still reports it as passed.
- `WindowOptions::DEFAULT_BACKGROUND` is documented as a dark slate. The unpainted `hello_window` client area on this light desktop was light, before any Vide frame was presented.

## Checks that found no defect

The following were checked and did not fail on this machine, aside from the issues above:

- Contributor formatting, Clippy, rustdoc, license, shader, book and link checks
- Headless widget interaction already covered by the checked-in tests
- Settings layout switching at the 640-pixel breakpoint in the headless harness
- Command clipboard shortcuts when the harness is given the Command convention
- System theme resolution to light when the harness is given a light system scheme
- Tooltip delay, scrolling and virtual-list windowing
- The native missing-device dialog on `hello_window`
- KosmicKrisp loading from a bundled app

Linux CI for this commit presented frames with validation enabled and no validation errors, on both X11 and Wayland. Windows CI compared screenshots and reported `window: ok`.

## Already documented limitations confirmed

These match the current guides and were not treated as new defects:

- Headless tests default to the dark theme so screenshots stay stable.
- `TestUi` uses only the bundled font, so missing-glyph boxes can appear in headless tests even when a real window would fall back to a system font.
- IME composition depends on the platform input method. Headless tests type committed text only.
- AccessKit is published on a real window when a screen reader is listening. Headless tests inspect roles and labels instead.
- Image, video, 3D model and title-bar widgets come in later milestones.
- KosmicKrisp does not expose a usable GPU on this virtual Mac.

## What this pass did not cover

- Rendering, screenshots, validation layers and painted window behavior on a physical Mac
- The [manual checklist](../../CONTRIBUTING.md#manual-checklist) on a live Vide window
- Live light-theme contrast for the older examples
- A live screen reader such as VoiceOver
- IME composition with a real input method
- Touch and pen
- Release-build cold start, frame time and memory on the hardware named in the plan
- Device-loss recovery
- Animation, custom chrome, images, video and 3D models, which later milestones own

## Outcome

Vide's milestone 3 headless framework, docs checks and MSRV build passed on this macOS 26 virtual machine. Rendering could not be tested here because KosmicKrisp found no usable GPU. The open defects from the headless pass are menu reopening, the checkbox mark, missing selected styles, overlay accessibility labels, popup placement, dialog keyboard behavior, the split-pane width, dark palette colors in older examples, and the documentation mismatches above. Real Mac hardware verification is still outstanding.
