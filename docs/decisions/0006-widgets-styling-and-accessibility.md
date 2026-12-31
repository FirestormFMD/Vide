# 0006. Widgets, themes and accessibility

Status: Accepted, 2026-12-31

## Context

Milestone 3 adds the controls, styling and accessibility path needed for a settings-style app. The retained API from [decision 0005](0005-retained-core-api.md) stays in place.

## Decisions

- **Themes are tokens, not a stylesheet language.** `Theme` holds colors, spacing, radii and type size. Windows follow the system by default. Apps can change the preference later with `Cx::set_theme_preference`. Headless tests stay on the dark theme so earlier screenshots remain valid. The dark colors match the milestone 2 palette.
- **Breakpoints are window-width classes** at 640 and 960 logical pixels. `Cx::breakpoint` reads the window size signal, so bindings update on resize.
- **Overlays are a passthrough layer** mounted as the last child of the root. Menus, tooltips and dialogs are ordinary widgets in that layer. A dialog marks itself modal so Tab cannot leave it.
- **Scrolling is a layout flag.** A scroll container clips overflow, keeps children from shrinking, and applies a scroll offset during compose. The wheel bubbles to the nearest scrollable ancestor.
- **Text editing lives in `vide-text`.** Widgets keep a `TextEditor` and never name Parley types. Clipboard access is a trait: windows use `arboard`, tests use memory. `arboard` depends on Boost Software License crates on Windows; those crates are allowed because BSL-1.0 is permissive and compatible with Apache-2.0.
- **AccessKit stays in `vide-platform`.** The core exposes a backend-neutral tree. The window starts hidden so the AccessKit adapter can attach before the first show. Conversion happens in the `vide` runner.
- **Image, video, model and title-bar widgets stay in later milestones.**

## Consequences

- A settings window can switch from tabs to a sidebar at the medium breakpoint and remain usable from the keyboard.
- Screen reader support depends on AccessKit and the platform adapter. The keyboard path works even when no screen reader is running.
