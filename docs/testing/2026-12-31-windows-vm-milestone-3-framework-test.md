# Framework test on a Windows virtual machine: 2026-12-31, milestone 3

This report records a Windows test pass of Vide against commit `61872e3` on `main` (milestone 3, widgets, styling and responsive layout). The goal was to look for functional, visual, input, accessibility and documentation problems, and to record the outcome even where nothing failed.

An earlier Windows report on the same date covered milestone 2 at commit `28460bf`. This pass re-ran the contributor checks and the live checklist against the milestone 3 tree.

## Summary

The automated suite, documentation checks, extra headless interaction checks and the live example windows all ran on this machine. Formatting, Clippy, rustdoc, license checks, shaders, the book and the link checker passed. GPU tests, screenshot comparisons and window tests passed on lavapipe with validation enabled.

Several product issues showed up once the milestone 3 widgets, themes and overlays were exercised on a light system theme:

- A menu does not reopen on the first click after Escape, an outside click, or a second click on the same File button.
- A checked checkbox draws two short bars rather than a tick.
- `.selected()` on buttons, tabs and the settings sidebar has no visual selected state.
- Overlay dismiss layers become unlabeled buttons and collect the labels of their children.
- Menus and dropdowns open at the click point, so the panel overlaps the control.
- Older examples still paint with the dark `palette` constants, so several labels disappear or lose contrast when the window follows the light system theme.
- `resizable(false)` still lets the Palette window maximize on this Windows desktop.
- With no Vulkan ICD, `hello_window` leaves a blank window on screen, uses a full CPU core, and never shows the documented error dialog.

Chinese and Japanese layout still prints the ICU4X segmentation error already described in the Text guide. Details are under [Issues found](#issues-found).

The [roadmap](../plan/roadmap.md) still asks for verification on real Windows hardware. This machine was a Windows Server 2022 virtual machine with a software Vulkan device.

## Environment

| Item | Value |
| --- | --- |
| OS | Windows Server 2022 Datacenter, build 20348, x86_64 |
| Display | 1024 × 768, one virtual display, 100% scale |
| System theme | Light (`AppsUseLightTheme=1`) |
| Vulkan device used | `llvmpipe (LLVM 23.1.8, 256 bits)`, Mesa lavapipe 26.3.3, Vulkan 1.4.363 |
| Validation | Khronos validation layer from Vulkan SDK 1.4.370.0 |
| Rust | 1.101.0 for the main run; 1.96.0 for the MSRV check |
| Linker | MSVC 14.44 from Visual Studio 2022 Build Tools |
| Vide revision | `61872e34eaf4f2bccacc9f1f873936628f7ebde1adc9670e53b9777d3ba90c66` |

`cargo run --locked -p vide-vulkan --example gpu_info` reported the lavapipe device as supported, with a maximum texture size of 16384 and the descriptor-indexing features Vide requires.

GitHub CI for the same commit succeeded: [run 53027532309](https://github.com/FirestormFMD/Vide/actions/runs/53027532309), Linux, Windows, macOS and Docs and licenses.

## What was run

### Repository checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check` | Passed |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | Passed |
| `cargo run --locked -p vide-vulkan --example gpu_info` | Passed |
| `VIDE_REQUIRE_GPU=1 VIDE_WINDOW_TESTS=1 cargo test --workspace --locked` | Passed: 110 unit, integration and example tests, plus 75 doctests |
| `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked` | Passed |
| `cargo deny --locked check` | Passed: advisories, bans, licenses and sources ok |
| `mdbook build docs/book` | Passed |
| `mdbook test docs/book` | Passed |
| `lychee --offline --include-fragments --exclude-path target --exclude-path docs/book/book './**/*.md'` | Passed: 180 links ok, 0 errors |
| `scripts/build-shaders.sh --check` with glslang 16.7.0 | Passed |
| `cargo +1.96.0 check --workspace --all-targets --locked` | Passed |
| `cargo +1.96.0 test --workspace --locked` | Passed, including lifecycle and window tests |

The full workspace test run used `VIDE_REQUIRE_GPU=1` and `VIDE_WINDOW_TESTS=1`. `lifecycle` reported `frames_presented: 8`, `resized: true`, `ui_frames: 4`, `idle_frames: 0`, `validation_enabled: true` and no validation errors. `vide-vulkan` window tests reported `window: ok`. Screenshot tests matched the stored book and example reference images, including `mock_interface` at 100%, 150% and 200% scale.

### Extra headless checks

A temporary harness drove the public test API beyond the checked-in tests. These passed:

- Dropdown open, Escape close, and choosing Compact.
- Dialog open, Tab staying inside the dialog, and Close.
- Text field and text area: select all, copy, cut, paste, Backspace and typing.
- Tooltip remaining hidden until the delay elapses.
- `scroll_view` moving content, and `virtual_list` mounting later rows after scroll.
- Split-pane drag changing the ratio.
- Context menu on a secondary click, and the chosen action running.
- Settings About dialog, and choosing Light switching the theme.
- Checkbox, switch, slider arrows and icon button.
- Clipboard shortcuts on Windows using Control.

The same harness found the menu reopen failure, the overlay accessibility labels, dialog focus order and dropdown placement recorded below.

### Example apps on a real window

Each example opened, drew, accepted the checklist input that applied to it, and closed:

`hello_window`, `counter`, `task_list`, `mock_interface`, `two_windows`, `layout`, `shapes`, `text`, `custom_widget`, `hello_canvas`, `settings`.

Observed behavior that worked:

- `hello_window` filled the client area with teal. After a resize, the fill still covered the window. Minimize and restore worked. Closing returned exit code 0.
- `counter` started at `Count: 0`. Clicking `+1` and the arrow keys changed the count. Tab moved a visible focus ring. Reset stayed disabled at zero.
- `task_list` showed the starting tasks. Ctrl+N added a task. Undo, Done and Clear done updated the list. Remove still worked when clicked by position, even when its label was hard to see.
- `mock_interface` matched the book screenshot. Resizing reflowed the cards.
- `two_windows` opened Studio and Palette. Closing Studio left Palette open. Closing the last window ended the process.
- `settings` followed the light system theme on first open. A wide window showed a sidebar. A narrow window showed tabs. Typing edited the focused field. Light, Dark and System changed the scheme. Compact density applied. The About dialog trapped Tab. Closing About returned to the form.
- `layout`, `shapes`, `text`, `custom_widget` and `hello_canvas` opened and drew. Canvas examples stayed on their own dark drawing, which matches those examples.
- Idle debug `counter` used 0 ms of CPU over a 3 second sample and about 74 MB working set. Idle `settings` used 0 ms and about 80 MB.

## Issues found

### Menus do not reopen on the first click after they close

**Severity:** high for menu use.

`menu()` keeps a local `open` signal. A click on File sets `open` to true and mounts the overlay. Escape, an outside click, or choosing an item closes the overlay. The local `open` flag stays true. The next File click then sets `open` to false and returns without opening the menu. A second File click is required to open it again.

The same swallowed click happens after clicking File a second time while the menu is open: the overlay consumes that click and closes, and the following File click is ignored.

Dropdowns do not use this toggle flag, so they reopen on the next click.

The checked-in menu tests open a menu once. They do not close and reopen it.

### Checked checkboxes draw two bars instead of a tick

**Severity:** medium. The control still toggles.

`CheckBox::paint` draws the checked mark as two axis-aligned quads: a 4×2 bar and a 7×2 bar. On a real window and in the book screenshots, the mark looks like two dashes rather than a check. The settings example and the compact settings screenshot both show this glyph.

### Selected buttons, tabs and sidebar items have no visual selected state

**Severity:** medium for keyboard and pointer users who need to see the current section.

`.selected()` updates accessibility state. `Button::style` never reads `WidgetState::selected`. Tabs and the settings sidebar are subtle buttons with `.selected(...)`. On the live settings window, General and Appearance looked the same in the sidebar, and the narrow tab labels looked the same. Radio buttons paint their own selected mark, so the Theme radios did show the current choice.

The [features plan](../plan/features.md) asks for state styles for selected.

### Overlay dismiss layers become buttons and collect child labels

**Severity:** medium for tests and screen readers.

`open_menu` mounts a full-window `stack().fill().on_click(...)`. A clickable node with the default role becomes `Role::Button`. If that node has no label, Vide joins the labels of its descendants. After opening File, the tree contained:

```text
Button "New" [0, 0, 800x600]
```

A dropdown produced `Button "Comfortable Compact"`. A context menu produced `Button "Rename"`. The About dialog produced a tab stop labeled `About Vide Dialog body Close`, in addition to the dialog and the Close button.

`ui.click("New")` then matches more than one widget, or matches the overlay instead of the menu item. Headless tests that look up menu items by role still work.

### Menus and dropdowns open at the click point

**Severity:** low to medium. The menu is usable, but it covers the control that opened it.

The overlay places the panel at the pointer position plus 4 pixels. In an 800×600 headless window, the Comfortable dropdown button occupied `[0, 0, 112x36]` and the menu opened at `[56, 22]`, overlapping the button. File opened its menu at `[26, 22]` over a 52×36 button. A live click in the middle of Density would place the list over Compact rather than under the control.

### Dialog focus starts on the dialog, and Escape leaves it open

**Severity:** medium for keyboard use.

The accessibility guide says Tab stays inside an open dialog. Tab did stay inside. The cycle on the extra dialog was:

```text
About Vide
About Vide Dialog body Close
Close
```

The first stop is the dialog itself, with no visible control focused. Escape left the dialog open. Close still dismissed it. The accessibility guide documents Escape for menus, not for dialogs. A settings-style modal is still easier to leave if Escape closes it.

### `resizable(false)` still allows maximize

**Severity:** medium on Windows.

`two_windows` opens Palette with `.resizable(false)`. The live Palette window still showed a maximize button, and maximizing filled the 1024×768 desktop with the teal client area. `vide-platform` passes `with_resizable` to winit and does not disable maximize separately. The first-window guide captions that window as fixed-size.

### Dark `palette` colors clash with the light system theme

**Severity:** high for the older examples on a light desktop. Built-in widgets themselves followed the theme.

Windows default to `ThemePreference::System`. This machine is light, so widget windows opened with a light background and dark default text. Several milestone 2 examples still hard-code `palette` colors, which are the dark theme:

| Example | What the live window showed |
| --- | --- |
| `layout` | The sidebar stayed dark. `Library` used default theme text, so it was dark on dark. Tile labels `Aurora` … `Fjord` were dark on dark raised tiles. `Draft` sat on a dark pill. `Recent` and `Shared` stayed readable because they set accent and muted palette colors. |
| `task_list` | Rows stayed dark. Titles stayed readable because they set `palette::TEXT`. `Remove` is a subtle button, so it used light-theme dark text on the dark row and disappeared. `2 remaining` used `palette::MUTED` on the light window and was faint. |
| `counter` | The window followed the light theme. The hint `Use the Up and Down arrow keys too` used `palette::MUTED` and was faint on the light background. |
| `custom_widget` | The window followed the light theme. The percent and status strings used `palette::MUTED`. The slider track used `palette::RAISED`. The mixer remained usable. |

Headless screenshot tests stay on the dark theme, so the stored book images still show the dark look and did not catch this. `settings` reads theme tokens and stayed readable in both schemes.

`Style::default()` still uses `palette::TEXT`. The tree overrides inherited text from the active theme, so default text followed the light theme. Hard-coded dark surfaces did not.

### Missing Vulkan driver leaves a blank window and spins

**Severity:** high for the missing-driver path on Windows.

The lavapipe ICD was unregistered, then restored afterwards.

- `gpu_info` exited 1 and printed `no suitable Vulkan 1.3 device was found: no compatible Vulkan driver is installed`.
- GPU and screenshot tests without `VIDE_REQUIRE_GPU` printed a skip line and still reported `ok`. `enumerates_a_supported_adapter` did that in this run.
- `hello_window` opened a blank `Hello, Vide` window, stayed running, and used about 8 seconds of CPU over an 8 second sample. No `Hello cannot start` dialog appeared. Standard output and standard error were empty. The process was stopped by the test.

Vide creates the native window before it creates the renderer. On this Windows VM the missing-driver path never reached the error dialog.

### Chinese and Japanese line breaking still lacks dictionary data

**Severity:** medium for CJK interfaces. Already documented.

Laying out `日本語の単語が必要です。` and `中文测试需要换行。` printed `ICU4X data error: No segmentation model for complex script: Chinese/Japanese` once per layout. Both strings wrapped to two lines at 120 px. The [Text](../book/src/text.md) guide and [Troubleshooting](../book/src/troubleshooting.md) already describe this. The `text` example still says Vide shapes text with "full Unicode support".

### Documentation mismatches

These did not fail the test run. They are inconsistencies found while following the docs:

- [README](../../README.md) still lists "Theming and a full widget set" under Planned. Milestone 3 has landed, and the introduction page already says those features work.
- [Widgets and handles](../book/src/widgets.md) still says `palette` holds the colors the built-in widgets use. Built-in widgets now read the active theme.
- [Text](../book/src/text.md) still says text cannot be selected or edited. Fields, selection and clipboard shortcuts are in milestone 3. The same page still says the default canvas text color is white.
- [CONTRIBUTING](../../CONTRIBUTING.md) check commands omit `--locked`. CI passes `--locked` and sets `RUSTFLAGS=-D warnings`.
- [Testing your app](../book/src/testing.md) says `ScreenshotHarness::new_or_skip()` skips when no GPU is available. It does not say those tests still report as passed.
- `WindowOptions::DEFAULT_BACKGROUND` is documented as a dark slate. A window that keeps the default background now follows the theme background when that default is unchanged.

## Checks that found no defect

The following were checked and did not fail on this machine, aside from the issues above:

- Window open, resize, minimize, restore and close
- Multi-window lifetime
- Pointer click, hover, keyboard focus, Enter, Space, arrow keys and Ctrl+N
- Settings narrow and wide layout, theme switching, typing, and the About dialog Close button
- Text editing, clipboard shortcuts, scrolling, virtualized lists, split panes, tooltips and context menus
- Idle redraw (`idle_frames` was 0; example processes used no measurable CPU while idle)
- Vulkan validation on lavapipe
- Screenshot comparison against stored dark-theme references
- Headless interaction tests for the milestone 3 widget set
- Contributor documentation and license checks

The settings example leaves the Volume slider enabled while Mute is on. That is example state, not a framework control bug: the slider is not bound to the mute signal.

Debug example binaries opened a console window because they are console programs. That is normal for `cargo run` on Windows.

Canvas examples stayed dark because they draw their own background. That matches those examples.

First paint of a debug example on lavapipe took several seconds. The plan's 300 ms cold-start target is for a mid-range laptop with integrated graphics, which this software rasterizer is not.

## Already documented limitations confirmed

These match the current guides and were not treated as new defects:

- Headless tests default to the dark theme so screenshots stay stable.
- `TestUi` uses only the bundled font, so missing-glyph boxes can appear in headless tests even when a real window would fall back to a system font.
- IME composition depends on the platform input method. Headless tests type committed text only.
- AccessKit is published on a real window when a screen reader is listening. Headless tests inspect roles and labels instead.
- Image, video, 3D model and title-bar widgets come in later milestones.

## What this pass did not cover

- A vendor Vulkan driver on Windows 10 or 11 hardware
- Moving a window between displays with different scale factors
- macOS or Linux in this run
- A live screen reader such as Narrator
- IME composition with a real input method
- Touch and pen
- Release-build cold start, frame time and memory on the hardware named in the plan
- Device-loss recovery
- Animation, custom chrome, images, video and 3D models, which later milestones own

## Outcome

Vide's milestone 3 Windows build runs the contributor checks, GPU tests, window tests and example windows on this lavapipe VM. The open defects from this pass are menu reopening, the checkbox mark, missing selected styles, overlay accessibility labels, popup placement, dialog keyboard behavior, maximize on a non-resizable window, dark palette colors on a light system theme, the missing-driver hang, and the documentation mismatches above. Real Windows hardware verification is still outstanding.
