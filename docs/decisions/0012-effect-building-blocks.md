# 0012. Effect building blocks

Status: Accepted, 2027-01-01

Supersedes the shine and named-effect helpers in [0011](0011-visual-effects-and-classic-chrome.md).

## Context

Vide 1.0 shipped named effect helpers: glow, inner shadow, inner glow and a hard-coded glass shine. The shine was a white gradient, not glass, and the helpers hid the few parameters needed to build other looks. Group opacity also faded each draw command on its own, so overlapping shapes showed through each other.

## Decisions

- **`Shadow` stays the shadow primitive.** Offset, blur, spread and inset cover drop shadows, glows and inner shadows. Widget helpers that only filled those fields are removed.
- **Layers composite groups.** A widget with opacity below 1, a content blur or a backdrop blur paints into an offscreen layer, then composites. Overlapping children fade together.
- **Glass is a translucent fill plus backdrop blur.** The blur is clipped to the widget rectangle and corner radii. There is no `Shine` preset. Backdrop blur samples the composed scene behind the layer, including when an ancestor is faded or blurred.
- **Classic themes keep bevels.** Win 7, Win XP and Pixel still opt into `Bevel`. They no longer add a shine pass.

## Consequences

- Screenshot tests for effects, themes and studio change.
- The renderer gains blur, composite and present passes, still confined to `vide-vulkan`.
- Backdrop blur is supported. Arbitrary filter stacks remain out of scope.
