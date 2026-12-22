# Interface style

How the interface looks and why. World art follows [ART_STYLE.md](../ART_STYLE.md); how screens are
built and checked is in [UI.md](../UI.md). Code: `tools/artgen/redraw/ui_*.py` (the art),
`crates/client/src/nodes/theme.rs` (colours, margins). Piece sheet: `tools/artgen/ui_sheet.py`.

**In one line: the lamplighter's case. Tarred boards, bound in brass, lit by one lantern from above.**

![Every frame](ui_pieces.png)

The key screens (HUD in a fight, inventory, dialogue, settings, world map, title), captured in the game:

![Key screens](ui_screens.png)

## Idea

The player carries the only warm light into a dark place, and the interface is the case that light
came in. So the interface is darker and calmer than the world behind it, and **brass and lantern
yellow mean "lit": chosen, focused, yours, now**. Whatever is not lit is iron or bare board. A
player can find the active thing on any screen by looking for the light.

## Palette (`artkit.py`)

| Ramp | Tones, dark to light | Used for |
| --- | --- | --- |
| `BOARD` | `120c1a` `1b1324` `261b2e` `33253a` `4a3340` `6b4a4a` | pit (text boxes), well (slots, bars), window face, lit face, raised button, its edge |
| `IRON` | `1e1a2c` `332d44` `514a62` `787086` `a69db0` `d8cfd2` | fittings that are not lit: idle rims, disabled, scrollbars, key caps |
| `BRASS` (= `GOLD`) | `3a1c2c` `74402c` `b3712c` `e3a83c` `f9d96c` `fff6bc` | fittings that are lit: window frames, hover, chosen, focus |
| `EMBER` | two middle tones | the corner rivets; the health and kindle fills |
| `TEAL` | top tones | onboarding only ("learn this"), never danger or reward |

Text (`theme::COL_*`): text `f4e9d2`, dim `b8aaa4`, accent `ffcf6b`, hint `8fe6d2`, good `9ade6e`,
bad `ff806a`, key names `ffe8a0`, XP `86bcff`, chat `c3dcf5`. Body text is at least 4.5:1 and dim text at
least 3:1 on every surface it is drawn on (`scripts/ui_contrast.py` reads the colours from `theme.rs`).

## Frame anatomy

Outside in, on a window (`panel.png`, 32x32, 8 px margins):

1. 1 px `INK`, corners cut by one step: the outline every object of the game has.
2. 1 px brass: `BRASS[3]` on top (it faces the lantern), `[2]` at the sides, `[1]` underneath.
3. 1 px pit: the shadow gap between metal and board. It separates the frame from any content.
4. The board: a lit band of `BOARD[3]` under the top edge, then flat `BOARD[2]`.
5. Corner straps: a brass bracket with one ember rivet. All ornament lives inside the corner margins,
   because the edges and the centre are stretched.

Smaller pieces drop steps from the inside: a toast has no lit band, a list row no brass, a HUD strip only
a translucent board. **One brass line per nesting level**: a box inside a window is iron or pit.

## States

A state never differs by colour alone.

| State | Colour | Shape |
| --- | --- | --- |
| Normal button | raised board, iron rim | a lower lip: it stands out from the window |
| Hover | warmer face | brass rim |
| Focus (keyboard, gamepad) | lantern yellow | a ring *outside* the control with thick corner brackets |
| Pressed | dark | the lip is gone and the label sinks 1 px |
| Disabled | iron on bare board | flat: no lip, no rim light |
| Chosen tab | gold text | taller, joins the window, a brass cap with a lit rivet |
| Chosen row | gold text | brass tick at the left |
| Rarity | grey, green, blue, violet, gold | 0, 1, 2, 3, 4 corner studs on the slot frame |

## Text

5x7 glyphs with real descenders, spaced by letter width, not on a grid; digits keep one width, so
numbers don't jump. Text never touches a frame: windows keep 6 px, buttons 4 px at the sides.

## HUD

The HUD sits on the picture, so it is smaller and quieter than a window: no lit band, thin rims, translucent
strips behind loose text. It covers no more of the play area than before the restyle. Health is the
loudest thing in it. Text over the world always has a strip or an outline behind it.

## Accessibility

High contrast makes windows, boxes, HUD strips and tooltips flat and black with a pale rim, the text white
and the focus ring thicker; buttons, tabs, rows and slots keep their art, so every shape rule above holds.
Larger text swaps the font of body text and is measured by the same layout check.
