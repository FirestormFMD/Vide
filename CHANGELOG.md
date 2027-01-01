# Changelog

## Unreleased

### Added

- Drop shadows, inner shadows, outer glow, inner glow, bevel and glass shine, including `Shadow::drop`, `Shadow::glow`, `Shadow::inner` and `Shadow::inner_glow`.
- Win 7 controls draw a bevel and glass shine. Win XP and Pixel draw a bevel. Text fields use a sunken bevel on those themes.
- Shell widgets: `menu_bar`, `toolbar`, `status_bar`, `card`, `group_box`, `badge` and `separator`.
- Menu separators, disabled commands, and Up/Down/Home/End movement. Dropdowns close on a second click.
- `effects` example and a visual-effects guide chapter.
- `studio` example: a desktop shell with File, Edit, View, Tools and Help menus, a toolbar, sidebar, fake project cards and dialogs.
- Image loading for PNG, JPEG, WebP, GIF, BMP and SVG, with fit modes, tinting, a shared cache and background decoding.
- `image` widget and `images` example.
- OBJ loading, `ModelView`, perspective and orthographic cameras, and opt-in orbit, pan and zoom.
- `model_browser` example.
- Video playback through `alhazen-core`, with `video` and `video_player` widgets and a `video` example. Playback opens local files; HTTP and HLS are not enabled. `VideoPlayerHandle::with_backend` plugs in a custom `VideoBackend`.
- Gallery app, media-browser tutorial, packaging guides and device-loss recovery.
- Decision records for images/3D and the video backend.

### Fixed

- Menus reopen on the next click after Escape, an outside click or choosing an item.
- Bound `.glow`, `.inner_shadow`, `.inner_glow` and `.effect` values update in place instead of stacking another copy.
- Menus and dropdowns open under the control instead of at the pointer.
- Overlay dismiss layers are groups, so they no longer steal menu-item labels.
- Dialogs close on Escape, and Close takes focus when a dialog opens.
- Checked checkboxes draw a check mark.
- Selected buttons, tabs and sidebar items use the accent fill.
- `split_pane` keeps a 6-pixel splitter instead of stretching to fill.
- A non-resizable window is also not maximizable.
- Milestone 2 examples read theme colors, so they stay readable on a light system theme.
- A missing Vulkan driver no longer maps a blank window before the error dialog.
- Older guide pages no longer say that widgets still use the dark `palette` or that text cannot be edited.

### Added

- Named themes: OLED, Win 7, Win XP and Pixel, selectable with `ThemePreference` or `Cx::set_theme`.
- `themes` example: an interactive settings menu that changes the window theme.
- Native, integrated and custom window decorations, a default `title_bar`, and drag, resize, minimize, maximize and close.
- `chrome` example and a window chrome guide chapter.
- Transitions, tweens, springs and timelines, including enter and exit fades and layout animation.
- `Animatable` interpolation for numbers, Oklab colors, points, sizes and transforms.
- Reduced-motion support from the operating system, and frames only while an animation is running.
- `animation` example and an animation guide chapter.

### Added

- Core widgets: checkbox, radio group, switch, slider, progress bar, icon button, text field, text area, dropdown, menu, context menu, tooltip, dialog, tabs, scroll view, virtualized list and split pane.
- Text editing with caret, selection, clipboard shortcuts and IME composition.
- Light and dark themes, design tokens, window breakpoints at 640 and 960 pixels, and `Cx::set_theme_preference` for changing the scheme later.
- Overlay layer for menus, tooltips and modal dialogs.
- AccessKit tree for screen readers, published from each window.
- `settings` example and guide pages for widgets, themes and accessibility.

### Documentation

- Recorded the 2026-12-31 Windows test findings in `docs/testing/`, including Chinese and Japanese line-breaking limits.
- Recorded the 2026-12-31 Windows milestone 3 test findings in `docs/testing/`, including menu reopening, theme contrast and overlay issues.
- Recorded the 2026-12-31 macOS milestone 3 test findings in `docs/testing/`, including the missing GPU on this virtual Mac and the headless widget issues.

### Added

- `vide-core`: retained widget tree, typed `Handle`s, `Signal`, `Memo`, effects, `show` and `for_each`.
- Pointer and keyboard events with capture and bubble phases, pointer capture, focus, Tab navigation and shortcuts.
- Flexbox and grid layout through `row`, `column`, `grid` and `stack`.
- Redraw on demand, with incremental style, layout and paint.
- `Widget` trait for custom widgets, and `vide-widgets` with `text`, `rich_text` and `button`.
- Timers and background work through `Cx::after`, `Cx::every` and `Cx::spawn`.
- Headless `TestUi` harness in `vide-test`, available as `vide::test` with the `test` feature.
- `counter`, `task_list`, `layout` and `custom_widget` examples and matching guide chapters.

- 2D renderer for rounded rectangles, borders, linear and radial gradients, soft shadows, images and nested clipping.
- `App::canvas_window` and `Canvas` for drawing static content in a window.
- `vide-text`: text shaping, wrapping, alignment, ellipsis truncation, rich text, color emoji and a glyph atlas, with the Inter font bundled.
- `App::font` for adding custom fonts.
- `Texture` handles with partial uploads and automatic release.
- Persisted pipeline cache, controlled by `App::pipeline_cache`.
- `hello_canvas`, `shapes`, `text` and `mock_interface` examples and guide pages for drawing and text.

- Cargo workspace with `vide`, `vide-scene`, `vide-platform`, `vide-vulkan` and `vide-test`.
- `App` and `WindowOptions` for opening one or more windows filled with a background color.
- Vulkan 1.3 renderer with swapchain presentation, resize handling and offscreen rendering.
- `PowerPreference` for choosing between integrated and discrete GPUs.
- Native error dialog when Vulkan is unavailable.
- Screenshot test harness in `vide-test`.
- CI for Linux, Windows and macOS, and the first chapters of the Vide Book.

### Changed

- `App::window` now takes a second argument that builds the window content. Pass `|_| empty()` for a blank window.
- `App` no longer implements `Clone`.
- The minimum Rust version is now 1.96.
