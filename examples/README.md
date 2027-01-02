# Examples

Run an example from the repository root with `cargo run --example <name>`.

Start with `hello_window`, then `counter`, then `task_list`. The [Vide Book](../docs/book/src/SUMMARY.md) walks through those programs.

## Getting started

| Example | Shows |
| --- | --- |
| [`hello_window`](hello_window.rs) | The smallest Vide program |
| [`two_windows`](two_windows.rs) | Several windows, size limits and a parsed CSS color |
| [`counter`](counter.rs) | Signals, buttons and keyboard input |
| [`task_list`](task_list.rs) | Dynamic lists, memos, conditional content and shortcuts |

## Layout, widgets and themes

| Example | Shows |
| --- | --- |
| [`layout`](layout.rs) | Rows, columns, grids and stacks |
| [`settings`](settings.rs) | Widgets, themes and a layout that adapts from narrow to wide |
| [`line_accent`](line_accent.rs) | A separate accent color for sliders, switches and other thin marks |
| [`palette_tester`](palette_tester.rs) | Editing light and dark palettes beside a live preview, with contrast checks |
| [`themes`](themes.rs) | An interactive settings menu for Dark, Light, OLED, Win 7, Win XP and Pixel |
| [`effects`](effects.rs) | Shadows, group opacity, blur, backdrop blur and bevels |
| [`chrome`](chrome.rs) | A custom title bar, drag region, window buttons and a configurable shadow |
| [`studio`](studio.rs) | A desktop shell with a custom frame, menus, a toolbar and fake project data |
| [`custom_widget`](custom_widget.rs) | A custom slider, handles, timers and background work |
| [`animation`](animation.rs) | Transitions, springs, enter and exit, and layout motion |

## Media

| Example | Shows |
| --- | --- |
| [`images`](images.rs) | PNG, SVG, fit modes and tinting |
| [`model_browser`](model_browser.rs) | OBJ viewing, thumbnails and projection switching |
| [`video`](video.rs) | Local video playback with transport controls |
| [`data_table`](data_table.rs) | 10,000 rows with typed sorting, icons, aligned amounts and filtering |
| [`gallery`](gallery.rs) | Widgets, images, models and video in one app |
| [`media_browser`](media_browser.rs) | Tutorial app that browses images, a model and a clip |
| [`dashboard`](dashboard.rs) | Tables, charts, a tree, a date picker and pagination |
| [`charts`](charts.rs) | Chart axes, a zero line, legends, hover readouts and theme switching |
| [`browser`](browser.rs) | Address bar and an HTML document drawn with Vide widgets |

## Drawing

| Example | Shows |
| --- | --- |
| [`hello_canvas`](hello_canvas.rs) | The smallest drawing with a shape and text |
| [`shapes`](shapes.rs) | Rounded rectangles, borders, gradients, shadows, images and clipping |
| [`text`](text.rs) | Text styles, wrapping, rich text, alignment and truncation |
| [`mock_interface`](mock_interface.rs) | A static dashboard combining shapes, images and text |

To list the GPUs Vide can use, run `cargo run -p vide-vulkan --example gpu_info`.

`reference/` holds the images that the screenshot tests compare against. Book screenshots live in `docs/book/src/images`.
