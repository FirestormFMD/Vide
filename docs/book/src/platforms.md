# Platform differences

The same Vide code runs on every supported platform. This page lists where behavior or setup differs.

| | Windows | macOS | Linux |
| --- | --- | --- | --- |
| Supported systems | Windows 10 and 11 (x86_64) | macOS 26+ on Apple Silicon | x86_64 with Wayland or X11 |
| Vulkan driver | GPU vendor driver | KosmicKrisp | Mesa or vendor driver |
| Error dialog | Native message box | Native alert | `zenity` or `kdialog`, if installed |
| Primary shortcut modifier | Ctrl | Cmd | Ctrl |
| Light and dark theme | Follows the system | Follows the system | Follows the system when the desktop reports it |
| Clipboard and IME | System clipboard and IME | System clipboard and IME | System clipboard and IME |
| Application menu | Window menus | Standard App, Edit and Window menus | Window menus |
| File dialogs | Native dialog | Native dialog | Native dialog |
| File drop | Dropped paths | Dropped paths | Dropped paths |
| Screen readers | AccessKit | AccessKit | AccessKit |
| Reduced motion | Client-area animation setting | Reduce motion | GNOME or GTK animation setting |
| Custom window chrome | Caption removed with `WM_NCCALCSIZE` | Transparent full-size title bar | Undecorated window; configurable shadow needs alpha compositing |
| System fonts | DirectWrite | Core Text | fontconfig, if installed |
| Pipeline cache | `%LOCALAPPDATA%\<app>\cache` | `~/Library/Caches/<app>` | `~/.cache/<app>` or `$XDG_CACHE_HOME/<app>` |

Intel Macs and versions of macOS before 26 are not supported.

KosmicKrisp needs Metal 4. A paravirtual GPU in a macOS virtual machine often reports only an older Metal feature set, so Vide cannot open a Vulkan device there. CPU tests still run. GPU and window tests need a real Apple Silicon Mac.

## Bundling KosmicKrisp on macOS

Your users will not have the Vulkan SDK, so ship the Vulkan loader and KosmicKrisp inside your app bundle:

```text
MyApp.app/Contents/
  MacOS/myapp
  Frameworks/libvulkan.1.dylib
  Frameworks/libvulkan_kosmickrisp.dylib
  Resources/vulkan/icd.d/libkosmickrisp_icd.json
```

In the manifest, set `library_path` to `../../../Frameworks/libvulkan_kosmickrisp.dylib`. Vide looks for the loader in `Contents/Frameworks` first.

The repository includes a script that builds this layout:

```sh
cargo build --release --example hello_window
scripts/bundle-macos.sh target/release/examples/hello_window
```

The script applies an ad-hoc signature for local testing. Sign and notarize with your own Developer ID before distributing.
