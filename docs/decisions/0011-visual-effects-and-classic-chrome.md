# 0011. Visual effects and classic chrome

Status: Accepted, 2026-12-31

## Context

Named themes already included Win 7, Win XP and Pixel, but those themes only changed color and corner radius. Application shells also needed drop shadows, glows and a few structural widgets. Milestone 3 test reports recorded menu, overlay, dialog, splitter and selected-state defects that blocked a usable desktop shell.

## Decisions

- **Effects stay in the existing shadow pipeline.** `Shadow` gains an `inset` flag. Outer glow is a shadow with no offset. Inner shadow and inner glow reuse the blurred rounded-rectangle shader and clip to the caster.
- **Bevel and shine are paint passes, not new GPU kinds.** A raised or sunken bevel draws 1-pixel highlight and shade edges. Glass shine draws a clipped vertical gradient.
- **Classic themes opt in through `Theme::look`.** `Flat` is the default. `Aero` adds bevel and shine. `Bevel` adds only the 3D edges. Apps can override a widget with `.bevel` and `.shine`.
- **Shell widgets are ordinary retained widgets.** `menu_bar`, `toolbar`, `status_bar`, `card`, `group_box`, `badge` and `separator` compose existing layout and overlay pieces.
- **Menus keep desktop keyboard and structure.** Separators, disabled items and arrow-key movement belong on `MenuItem` and the menu overlay, not on each application.
- **Windows stay hidden until the renderer is ready.** That matches the earlier accessibility note and keeps a missing Vulkan driver from leaving a blank window on screen.

## Consequences

- Screenshot tests that include Win 7, Win XP or Pixel change because those themes now draw bevels.
- Image, video and 3D model widgets keep their own rendering paths; effects apply to ordinary 2D widgets.
- Backdrop blur and free-form filters stay out of scope.
