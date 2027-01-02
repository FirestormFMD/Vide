# Changelog

## Unreleased

### Added

- `WindowOptions::shadow` and `WindowShadow` set the offset, blur, spread, color and opacity of the Linux window shadow, or turn it off.
- `WindowChrome` gains `shadow`, `with_shadow`, `shadow_insets`, `active_shadow`, `frame` and `resize_edge`.
- `theme.colors.line_accent`, an optional accent for sliders, progress bars, switches and other thin marks, and `theme.colors.indicator()` to read it. It falls back to `accent`.
- A `palette_tester` example for trying light and dark palettes and checking their contrast.
- Charts draw axis labels, a zero line, a legend and a readout of the values under the pointer. `ChartExt` adds `labels`, `format_label`, `format_value`, `format_tick`, `axes`, `zero_line`, `include_zero`, `legend`, `tooltip` and `hovered`.
- `ChartExt` is part of the prelude.
- Tables with sorting, selection and keyboard movement.
- Line, bar and pie charts.
- `html_view` and `browser` for HTML documents drawn with Vide widgets.
- Tree views, date pickers, toasts, spinners, breadcrumbs, accordions, banners, combo boxes, pagination, number fields, password fields and file-drop targets.
- Native file dialogs, window file drops, and a standard macOS application menu.
- Clearer Vulkan diagnostics when a macOS virtual machine has no KosmicKrisp-capable GPU.
- Group opacity, content blur and backdrop blur as compositing layers.
- Backdrop blur samples through faded or blurred ancestors, and group opacity fades the frost with the layer.
- A custom frame and title bar on the studio example.
- `data_table` and `DataColumn` for tables over any row type, with sorting by value, aligned columns, custom cells and selection by key.
- `tabular_numbers` on text and `TextOptions` for equal-width digits.

### Changed

- The default Linux window shadow falls down and to the right, and its margin is sized per side to fit it. `WindowChrome::shadow_margin` now reports the largest side. Struct literals that list every `WindowChrome` field need `shadow`.
- `theme.colors` has a new `line_accent` field. Struct literals that list every color field need to add it.
- Chart axes snap to round values, series share one horizontal scale, and default series colors follow the light or dark theme.

### Fixed

- The Linux window shadow is no longer cut off or drawn over an opaque background.
- Resize edges follow the visible frame, and overlays stay inside it.
- Charts on screen now repaint when the theme changes.
- Effects are building blocks: `Shadow`, opacity, blur and backdrop blur. Named glow, inner-shadow, inner-glow and glass-shine helpers are gone.
- Classic themes apply a bevel only. Win 7 no longer paints a glass shine.
- Opacity fades a widget and its descendants as one group, so overlapping shapes no longer show through each other.
- The `vide-3d` manifest no longer disables workspace default features, so Cargo 1.96 can load the workspace.
- Tables build only the rows near the visible area. Rows have a fixed height and long text ends with an ellipsis.
- The selection of `table` is the index in `rows`, so it stays on the same row after sorting.
- Tables follow keyboard selection by scrolling, respond to Page Up and Page Down, and have a draggable scrollbar.

### Fixed

- Clicking a table header now reorders the rows, and changing `rows` updates them.
- Table columns line up across rows.
- Sorting a column that mixes numbers and text no longer risks a panic.

### Documentation

- Reorganized repository documentation around a single index, a current architecture page, and a getting-started path for new projects.
- Removed the pre-1.0 project plan and milestone test reports. Decision records remain.
- Documented the effect building blocks and the studio custom frame.

## 1.0.0

Vide 1.0 is a retained-mode desktop UI framework for Rust, rendered with Vulkan 1.3 on Windows, macOS and Linux. The public crate is still unpublished; depend on this Git repository.

### Added

- Cargo workspace with the `vide` facade and internal crates for core, widgets, text, animation, scene, Vulkan, platform, media, 3D and tests.
- `App`, `WindowOptions` and one or more windows, with redraw on demand.
- Retained widget tree, typed handles, signals, memos, effects, `show` and `for_each`.
- Pointer and keyboard events, focus, Tab navigation and shortcuts.
- Flexbox and grid layout through `row`, `column`, `grid` and `stack`.
- Built-in widgets: text, rich text, button, icon button, checkbox, radio group, switch, slider, progress bar, text field, text area, dropdown, menu, menu bar, toolbar, status bar, card, group box, badge, separator, context menu, tooltip, dialog, tabs, scroll view, virtualized list and split pane.
- Text editing with caret, selection, clipboard shortcuts and IME composition.
- Themes: Dark, Light, OLED, Win 7, Win XP and Pixel, with design tokens and breakpoints at 640 and 960 pixels.
- Drop shadows, inner shadows, glows, bevel and glass shine.
- Transitions, tweens, springs, timelines, enter and exit fades, and layout animation.
- Native, integrated and custom window decorations, plus a default `title_bar`.
- Image loading for PNG, JPEG, WebP, GIF, BMP and SVG.
- OBJ loading and `ModelView`, with perspective and orthographic cameras and opt-in orbit, pan and zoom.
- Local video playback through `alhazen-core`, with `video` and `video_player` widgets. HTTP and HLS are not enabled.
- AccessKit tree for screen readers.
- Headless `TestUi` harness, available as `vide::test` with the `test` feature.
- `Canvas` drawing for static shapes, gradients, shadows, images and text.
- Bundled Inter font, `App::font`, and a persisted pipeline cache.
- Device-loss recovery.
- Examples for each feature, the Vide Book, rustdoc, packaging scripts and decision records.

### Changed

- `App::window` takes a builder that creates the window content. Pass `|_| empty()` for a blank window.
- The minimum Rust version is 1.96.

### Known limitations

- Intel Macs and macOS before 26 are not supported.
- Video playback is limited to local files.
- Chinese and Japanese wrap between characters. Laying out that text can print an ICU4X segmentation message; glyphs still draw when a system font covers them.
- Free-form vector paths and arbitrary CSS filter stacks are not supported.
