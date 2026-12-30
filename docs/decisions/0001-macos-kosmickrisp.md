# 0001. macOS support through KosmicKrisp only

Status: Accepted, 2026-12-30

## Context

The plan asked whether to support Intel Macs or macOS older than 26, and proposed not to. KosmicKrisp, Mesa's Vulkan driver over Metal 4, requires Apple Silicon and macOS 26 or later. MoltenVK covers older Macs but is deprecated, became an optional SDK component in Vulkan SDK 1.4.370.0, and relies on `VK_KHR_portability_subset`, which that SDK removed.

## Decision

Vide supports only KosmicKrisp on macOS. Intel Macs and macOS before 26 are unsupported.

- The renderer never enables `VK_KHR_portability_enumeration`, so the loader hides MoltenVK. Devices advertising `VK_KHR_portability_subset` are also rejected.
- Only the surface extensions required by `ash-window` are requested. Optional instance extensions that only MoltenVK offers, such as `VK_EXT_headless_surface`, would otherwise make instance creation fail.
- Apps ship the Vulkan loader in `Contents/Frameworks` and the driver manifest in `Contents/Resources/vulkan/icd.d`, following LunarG's guidance. Vide loads the bundled loader first. `scripts/bundle-macos.sh` produces this layout.
- CI pins Vulkan SDK 1.4.370.0.

## Consequences

- One Vulkan 1.3 code path serves all three platforms.
- GitHub-hosted macOS runners expose a paravirtualized GPU that KosmicKrisp does not support. CI there builds, lints, runs CPU tests and checks bundling. GPU tests on macOS need real hardware.
- KosmicKrisp is MIT licensed and the loader is Apache-2.0. Distributors must include their notices.

## Sources

- [LunarG macOS SDK getting started](https://vulkan.lunarg.com/doc/view/latest/mac/getting_started.html)
- [LunarG macOS SDK release notes](https://vulkan.lunarg.com/doc/view/latest/mac/release_notes.html)
