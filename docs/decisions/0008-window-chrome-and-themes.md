# 0008. Window chrome and named themes

Status: Accepted, 2026-12-31

## Context

Milestone 5 adds native, integrated and custom window decorations. The theme list also grew past light and dark so apps can offer OLED, Win 7, Win XP and Pixel from a settings menu.

## Decisions

- **Decorations are a per-window option.** `WindowOptions::decorations` chooses `Native`, `Integrated` or `Custom`. Native stays the default, so existing windows keep the system frame.
- **Title bars are widgets.** `title_bar` marks a drag region and window buttons. Interactive children keep their clicks. The host starts the platform move or resize.
- **Platform code stays in `vide-platform`.** Windows subclasses the window procedure for `WM_NCCALCSIZE` and `WM_NCHITTEST`. macOS uses a transparent full-size title bar. Linux removes decorations and asks the window system to move and resize.
- **Named themes are preferences.** `ThemePreference` includes OLED, Win 7, Win XP and Pixel. `Cx::set_theme` can pin a custom `Theme` until the preference changes again.
- **Pixel corners are a theme token.** Built-in controls square themselves when the theme radius is zero.

## Consequences

- Apps can ship a settings menu that changes the theme immediately.
- Custom chrome needs the platform checklist on real desktops before the milestone is verified.
- Headless tests see title-bar commands without opening a window.
