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

## Logging

Vide emits logs through the [`tracing`](https://docs.rs/tracing) crate. Install a subscriber such as `tracing-subscriber` at the start of `main` to see which GPU was chosen and any validation messages.
