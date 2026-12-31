# Troubleshooting

## "the Vulkan loader could not be loaded"

The Vulkan loader is missing. On Windows, reinstall your graphics driver. On Linux, install `libvulkan1` or `vulkan-loader`. On macOS, install the Vulkan SDK and run `source ~/VulkanSDK/<version>/setup-env.sh`.

## "no suitable Vulkan 1.3 device was found"

The message names each GPU and what it lacks. Run this for a full report:

```sh
cargo run -p vide-vulkan --example gpu_info
```

Update your graphics driver. If your GPU has no Vulkan 1.3 driver, Vide cannot run on it.

## Only MoltenVK is installed on macOS

Vide does not use MoltenVK. Install a current Vulkan SDK, which includes KosmicKrisp.

## Virtual machines

Many virtual machines expose no Vulkan 1.3 GPU. On Linux and Windows you can use lavapipe, Mesa's software renderer. KosmicKrisp does not run in most macOS virtual machines.

## "a single frame uses more than N textures"

One drawing uses too many separate `Texture`s. Combine small images into one larger texture and draw parts of it with `ImageDraw::source`.

## Some characters show as boxes

Neither the built-in font nor any system font covers them. Add a font that does with `App::font`. On Linux, check that fontconfig and fonts for that script are installed.

## ICU4X segmentation error for Chinese or Japanese

Laying out Chinese or Japanese text currently prints `No segmentation model for complex script: Chinese/Japanese`. The text still draws and wraps between characters. See [Text](text.md#platform-differences-and-limitations).

## The interface does not update

A signal read directly in the builder is read only once. Pass the signal itself or a closure such as `move || count.get()`. See [State and signals](signals.md).

## "cannot be used for a property of type"

The value or the closure's result has the wrong type. Convert it, for example with `.to_string()` or `as f32`.

## Video does not play

The sample clip is WebM (VP9). H.264 or HEVC files may need `ffmpeg` on the `PATH` when the platform decoder cannot open them. On Linux, the build also needs ALSA development files and `nasm`. See [Video](video.md).

## The GPU reset

Vide rebuilds the renderer after device loss and redraws from the retained widget tree. After three failed recoveries the app returns an error. See [Performance and debugging](performance.md).

## Logging

Vide emits logs through the [`tracing`](https://docs.rs/tracing) crate. Install a subscriber such as `tracing-subscriber` at the start of `main` to see which GPU was chosen and any validation messages.
