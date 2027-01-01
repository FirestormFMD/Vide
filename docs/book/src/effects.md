# Visual effects

Widgets can cast a drop shadow, wear an inner or outer glow, and take a classic bevel or glass shine. Win 7, Win XP and Pixel apply those classic looks automatically. Dark, Light and OLED stay flat unless you ask for an effect.

## Smallest example

```rust,ignore
column()
    .padding(16)
    .radius(12)
    .background(theme.colors.surface)
    .shadow(Shadow::drop(Rect::new(0.0, 0.0, 0.0, 0.0), Color::BLACK.with_alpha(0.4)))
    .glow(theme.colors.accent)
```

The rectangle on a `Shadow` is replaced by the widget's bounds when the effect is painted.

## Options

| Method | Effect |
| --- | --- |
| `.shadow(shadow)` | One drop or inset shadow |
| `.effect(shadow)` | Adds another shadow to the widget |
| `.glow(color)` | Outer glow with no offset |
| `.inner_shadow(color)` | Soft shadow inside the edges |
| `.inner_glow(color)` | Colored glow inside the edges |
| `.bevel(Bevel::Raised)` | Light top and left, dark bottom and right |
| `.bevel(Bevel::Sunken)` | The inverse, used for fields and pressed buttons |
| `.shine(Shine::Glass)` | A highlight across the top half |

`Shadow::drop`, `Shadow::glow`, `Shadow::inner` and `Shadow::inner_glow` build the common shapes. `Shadow` also has `offset`, `blur`, `spread` and `inset()`, matching CSS `box-shadow`.

A `Canvas` can draw the same effects with `shadow`, `glow`, `inner_shadow` and `inner_glow`. Draw outer effects before the fill and inset effects after it.

## Themes

| Theme | Default control look |
| --- | --- |
| Dark, Light, OLED | Flat |
| Win 7 | Bevel plus glass shine |
| Win XP, Pixel | Bevel |

Text fields use a sunken bevel on the classic themes. Pressing a raised control inverts the bevel.

## Realistic example

```rust,ignore
{{#include ../../../examples/effects.rs:effects}}
```

![The effects gallery with shadow, glow, bevel and shine swatches](images/effects.png)

Run `cargo run --example effects` and switch themes. The studio example uses the same effects on cards and toolbars.

![The studio shell with menus, a toolbar and project cards](images/studio.png)

## Platform differences and limitations

- Effects look the same on Windows, macOS and Linux.
- Group blur, backdrop blur and arbitrary CSS filter stacks are not supported.
- A widget paints one primary `.shadow` plus any extra `.effect`, `.glow` and inset helpers. Bound effect colors update in place.

## Common mistakes

- Drawing an outer shadow after the fill on a `Canvas`. The shadow then covers the shape instead of sitting behind it.
- Expecting `.glow` to change layout. Effects paint outside or inside the existing bounds.
- Hard-coding a bevel on every control. Classic themes already apply one to filled widgets.

## See also

- [Styling and themes](themes.md)
- [Drawing shapes](drawing.md)
- [`examples/effects.rs`](https://github.com/FirestormFMD/Vide/blob/main/examples/effects.rs)
- [`examples/studio.rs`](https://github.com/FirestormFMD/Vide/blob/main/examples/studio.rs)
