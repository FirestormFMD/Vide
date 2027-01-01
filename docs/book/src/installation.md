# Installation

You need Rust 1.96 or newer and a Vulkan 1.3 driver. Vulkan is the graphics API Vide draws with. Install Rust from [rustup.rs](https://rustup.rs).

## Windows

Install the Visual Studio C++ build tools when rustup asks for them. Current graphics drivers from Intel, AMD and NVIDIA include Vulkan.

## macOS

Vide needs an Apple Silicon Mac running macOS 26 or newer. macOS has no built-in Vulkan, so Vide uses **KosmicKrisp**, a driver that implements Vulkan on top of Metal.

1. Install the Xcode command line tools: `xcode-select --install`.
2. Install the [Vulkan SDK for macOS](https://vulkan.lunarg.com/sdk/home#mac), version 1.4.370.0 or newer. KosmicKrisp is included.
3. Before running your app, load the SDK environment:

```sh
source ~/VulkanSDK/1.4.370.0/setup-env.sh
```

When you ship an app, bundle the driver with it. See [Platform differences](platforms.md#bundling-kosmickrisp-on-macos).

## Linux

Install a C linker, the Vulkan loader and your GPU's Vulkan driver. On Debian and Ubuntu:

```sh
sudo apt install build-essential pkg-config libvulkan1 mesa-vulkan-drivers \
  libxkbcommon-x11-0 libwayland-client0 libasound2-dev nasm
```

On Fedora:

```sh
sudo dnf install gcc vulkan-loader mesa-vulkan-drivers libxkbcommon-x11 alsa-lib-devel nasm
```

NVIDIA users should install the proprietary driver.

## Try it

Clone the repository and run the first example:

```sh
git clone https://github.com/FirestormFMD/Vide.git
cd Vide
cargo run --example counter
```

To check which GPUs Vide can see:

```sh
cargo run -p vide-vulkan --example gpu_info
```

## Add Vide to your project

Vide is not on crates.io yet. Depend on it from Git or a local checkout, then follow [Start a new project](new-project.md):

```toml
[dependencies]
vide = { git = "https://github.com/FirestormFMD/Vide" }
```

## See also

- [Start a new project](new-project.md)
- [How Vide works](how-it-works.md)
- [Troubleshooting](troubleshooting.md)
