# Packaging

Ship a Vide app as a normal native binary. Each platform still needs a Vulkan 1.3 driver. macOS apps must bundle KosmicKrisp.

## Windows

1. Build a release binary: `cargo build --release`.
2. Copy `target/release/myapp.exe` into your installer.
3. Rely on the GPU vendor driver for Vulkan. Most Windows 10 and 11 machines already have one.

## macOS

Follow [Bundling KosmicKrisp](platforms.md#bundling-kosmickrisp-on-macos). The repository script wraps a binary:

```sh
cargo build --release
scripts/bundle-macos.sh target/release/myapp
```

Users need Apple Silicon and macOS 26 or newer.

## Linux

Install the Vulkan loader with the app's other native dependencies, or document that the user must install `libvulkan1` / `vulkan-loader` and a GPU driver. A release binary is otherwise a normal ELF executable.

The repository script copies a release binary into a folder ready to archive:

```sh
cargo build --release
scripts/package-linux.sh target/release/myapp
```

Video playback that falls back to FFmpeg needs `ffmpeg` on the user's `PATH` for H.264 and HEVC.

## Checklist

- Test a release build, not only `cargo run`.
- On macOS, launch the `.app` with no Vulkan SDK in the environment.
- Confirm the window opens, resizes and closes.
- If the app plays video, try one local file on the target machine.

## See also

- [Installation](installation.md)
- [Start a new project](new-project.md)
- [Platform differences](platforms.md)
- [Troubleshooting](troubleshooting.md)
