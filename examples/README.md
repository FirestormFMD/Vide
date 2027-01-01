# Examples

Run an example with `cargo run --example <name>`.

| Example | Shows |
| --- | --- |
| [`counter`](counter.rs) | Signals, buttons and keyboard input |
| [`task_list`](task_list.rs) | Dynamic lists, memos, conditional content and shortcuts |
| [`layout`](layout.rs) | Rows, columns, grids and stacks |
| [`custom_widget`](custom_widget.rs) | A custom slider, handles, timers and background work |
| [`settings`](settings.rs) | Widgets, themes and a layout that adapts from narrow to wide |
| [`themes`](themes.rs) | An interactive settings menu for Dark, Light, OLED, Win 7, Win XP and Pixel |
| [`chrome`](chrome.rs) | A custom title bar, drag region and window buttons |
| [`effects`](effects.rs) | Drop shadows, glows, bevels and glass shine |
| [`studio`](studio.rs) | A full desktop shell with menus, a toolbar and fake project data |
| [`images`](images.rs) | PNG, SVG, fit modes and tinting |
| [`model_browser`](model_browser.rs) | OBJ viewing, thumbnails and projection switching |
| [`video`](video.rs) | Local video playback with transport controls |
| [`gallery`](gallery.rs) | A gallery of widgets, images, models and video |
| [`media_browser`](media_browser.rs) | Tutorial app that browses images, a model and a clip |
| [`animation`](animation.rs) | Transitions, springs, enter and exit, and layout motion |
| [`hello_window`](hello_window.rs) | The smallest Vide program |
| [`two_windows`](two_windows.rs) | Several windows, size limits and a parsed CSS color |
| [`hello_canvas`](hello_canvas.rs) | The smallest drawing with a shape and text |
| [`shapes`](shapes.rs) | Rounded rectangles, borders, gradients, shadows, images and clipping |
| [`text`](text.rs) | Text styles, wrapping, rich text, alignment and truncation |
| [`mock_interface`](mock_interface.rs) | A static dashboard combining shapes, images and text |

To list the GPUs Vide can use, run `cargo run -p vide-vulkan --example gpu_info`.

`reference/` holds the images that the screenshot tests compare against.
