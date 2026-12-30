# 0002. Required descriptor indexing features

Status: Accepted, 2026-12-30

## Context

The 2D renderer plans to bind textures through one descriptor-indexed array. Descriptor indexing is optional in core Vulkan 1.3, so the plan asked for confirmation in milestone 0.

## Decision

Vide requires and enables these features:

- `shaderSampledImageArrayNonUniformIndexing`
- `runtimeDescriptorArray`
- `descriptorBindingPartiallyBound`
- `descriptorBindingSampledImageUpdateAfterBind`
- `descriptorBindingUpdateUnusedWhilePending`

The update-after-bind pair is included so that textures can be added while earlier frames are in flight, and because many drivers allow far more descriptors in update-after-bind layouts. The core minimum for `maxPerStageDescriptorSampledImages` is only 16, and the specification guarantees only that the update-after-bind limit is at least as large, so milestone 1 must size the array from the reported limit. `descriptorBindingVariableDescriptorCount` is not required, since a fixed upper bound is enough.

## Evidence

- The Vulkan specification requires all five together on any device reporting `descriptorIndexing`, and the Khronos Roadmap 2022 profile requires them.
- KosmicKrisp enables all five in Mesa's `kk_physical_device.c`, with a limit of 2^20 descriptors.
- Lavapipe, used in CI on Linux and Windows, supports all five, and the test suite checks this on every run.
- In the [Vulkan Hardware Database](https://vulkan.gpuinfo.org/listfeaturescore13.php), about 98.5% of Vulkan 1.3 reports across all platforms have `descriptorBindingInlineUniformBlockUpdateAfterBind`, which is mandatory exactly when `descriptorIndexing` is supported.

## Consequences

A small share of Vulkan 1.3 devices is rejected with an error naming the missing feature. Vide has no fallback path. If real desktop hardware turns out to be affected, milestone 1 can revisit this.
