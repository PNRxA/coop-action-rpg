# UI kit and rules

Every screen is built in code (no `.tscn`) on a 640x360 canvas that is integer-scaled to the
window (`window/stretch/mode="viewport"`), so a layout that fits at 640x360 fits at every window
size; Settings -> Video -> Window size only changes how big the pixels are.

## The kit

One theme (`nodes/theme.rs`, built once and applied to every screen root with `theme::apply`)
made from generated art (`tools/artgen/ui.py`, `ui2.py`, `ui_kit.py` -> `godot/assets/ui/`,
`assets/ui/kit/kit.json` lists the 9-slice margins):

| Piece | Theme type | Use |
| --- | --- | --- |
| Panel (`panel.png`) | `PanelContainer` | every window: menus, stations, settings, trade, party window |
| Inset (`kit/inset.png`) | `InsetPanel` | the details / description box inside a window |
| Button (`button_*.png`) | `Button` | actions |
| Tab (`tab_active` / `tab_inactive`) | `TabButtonActive` / `TabButton` via `theme::set_tab` | tab rows; the open tab is raised with gold text |
| List row (`kit/row_*.png`) | `RowButton` / `RowButtonSelected` via `theme::set_row` | rows of a list (stations, Help topics); the chosen row has a gold rule and a tick |
| Toast (`kit/toast.png`) | `ToastPanel` | "this happened": level-ups, the world-event tracker and results |
| Hint card (`kit/hint.png`) | `HintPanel`, `HintLabel` | "learn this": onboarding hints (teal, never gold) |
| HUD strip (`kit/hud_strip.png`) | `HudStrip`, `HudPanel`, `FeedLabel` | translucent backing for HUD text over the world (quest tracker, party list, feed, map names) |
| Scrollbar (`kit/scroll_*.png`) | `VScrollBar` / `HScrollBar` | every scroll container |
| Focus ring (`kit/focus.png`) | `focus` of buttons, tabs, rows | keyboard / gamepad focus; brighter corners so it reads without colour |
| Tooltip (`tooltip.png`) | `TooltipPanel`, `TooltipLabel` | mouse tooltips |

Fonts: the 6x8 bitmap font (`assets/fonts/`) at `FONT_SMALL` (8), `FONT` (10) and
`FONT_TITLE` (16); text over the world uses the outlined variant (`theme::use_outline_font`), a
drop shadow (`theme::text_shadow`, drawn with the same glyphs) or sits on a HUD strip (bitmap
fonts cannot draw `outline_size` outlines; labels that set one also get the shadow).
Nameplates sit on a dark strip as wide as the name (`theme::world_text_backing`, type
`NameplateLabel`). Disabled buttons are the button art dimmed (no longer a near-invisible box).

**Nameplates in a crowd** (`logic/nameplates.rs`, every 0.1 s): downed players and the nearest
eight keep their names; a name that would overlap one already placed climbs up to two rows,
else it hides (the health bar stays). Full names: the inspect panel and the party list.

Colour roles (`theme::COL_*`): text, dim (secondary), accent (titles, the open tab, focus,
"this happened"), hint (onboarding), key (key names in running text), good / bad (better /
worse, ready / not: always through `theme::good()` / `theme::bad()`, which follow Settings ->
Status colours). Rarity colours come from the item data.

Spacing scale: `SP_XS` 1, `SP_S` 2, `SP_M` 4, `SP_L` 6, `SP_XL` 10; windows keep
`SCREEN_MARGIN` (8 px) from the view edge.

## Rules

1. **Never clip or overlap text** at 640x360. Wrap long text in a fixed width; give a clipping
   label (`clip_text` or an overrun mode) two pixels over its font size in height; never put
   text where another screen's text can land.
2. **Never colour alone**: states carry a word, a sign or a shape too (`DOWN`, `+3`, the
   selected row's tick, the locked look's padlock, the raised open tab).
3. **One style per role**: no ad-hoc `StyleBoxFlat` panels; use the theme types above.
4. **Hints name real keys**: build them with `prefs::key_label` / `coop::hint_line` /
   `glyphs::prompt_row`, never "Jump confirm".
5. **HUD priority** (top to bottom of importance): boss bar and the downed / revive line, the
   world-event tracker, the party list, toasts, the quest tracker, the feed. Fixed homes so they
   never collide: player frame top left, quest tracker under it, event tracker top centre with
   the toast column below it (`SkillToasts::set_top`), quest banners under the toasts, party
   list top right, boss bar bottom centre, feed bottom left, quick bar bottom right, the
   interaction prompt bottom centre with the hint card above it. The quest tracker folds to the
   quest and its next step after 12 s without a change (Settings -> Quest tracker: Auto) and
   steps aside during a boss fight, a world event in the zone, a co-op window, the emote wheel
   or the chat line. Hint cards wait while anything more important is on screen. Menus,
   stations, overlays and the dressing room hide the HUD and fade the event tracker.
6. **Item details are the tooltip**: every list + details screen shows the focused or hovered
   item's lines (`Game::item_lines`: stats, the difference to what is worn, where to find it),
   so mouse, keyboard and gamepad see the same thing.

## Onboarding

`logic/hints.rs` holds every hint (id, Help topic, title, text with `{action}` placeholders)
and `nodes/game/hints.rs` shows a card the first time each becomes relevant (a skill point, a
resource node in reach, a relic in the bag, a waypoint, the mirror, the Sounding well, deep
water, a tide bell, a world event announced, another player nearby): once per character (`Character::hints`, a defaulted
save field), one at a time, 11 s, never during a boss fight, dialogue, menu or window. The
pause menu's **Help** lists the same hints by topic plus a controls reference generated from the
current bindings for the device in use. Settings -> Gameplay -> First-time hints turns the cards
off. To add one: a row in `HINTS` (a new, never renamed id) and, for a card, its condition in
`Game::hints_due`.

## Checking a layout

- `nodes/ui_check.rs` walks every visible control on the screen-space canvas layers and reports
  text that is **offscreen**, past its **panel**, **clipped** (by its own clipping, a clipping
  parent that does not scroll, a rich text box that cannot scroll, or a clipping label too
  short for its glyphs) or **overlapping** other text (inside one screen, or between two
  non-modal screens such as HUD pieces). It compares where the text is drawn (alignment and
  font metrics), not the control boxes.
- `--ui-tour[=DIR]` opens every screen reachable solo (front end, settings tabs, HUD, dialogue,
  every menu tab, a skill tree, the dressing room, every station, the world map, a waypoint
  menu, the Sounding well and a landing vote, the trial board, shop and bell, pause, Help, the
  emote wheel, chat, a hint card, a trial's tracker and results, event results, a busy HUD with a boss bar, a world event, a party of eight, toasts, a
  quest banner and chat, the inspect panel on a made-up player beside us, and the lodging
screens (door, cart, room, ledger, edit mode, trophies, guest book); the quest tracker,
  quest banners and hint cards step aside while it is open), checks each and saves `DIR/<screen>.png` when there is a display.
  `--ui-tour-pad` uses gamepad prompts; `--ui-tour-scale=N` captures the whole N x window.
  The smoke stage `ui-audit` (group `core`) runs it headless with key and pad prompts and fails
  on any issue.
- Input scripts can run the check with `check <name>`; any shot flag (`--party-shots`,
  `--skills-shot`, ...) runs it on each capture with `--ui-check`.
- `scripts/ui_contrast.py <dir>` measures text contrast on captures (median and worst
  background around each text colour, WCAG ratio; 4.5:1 body, 3:1 secondary).

Gallery (outside the repository): `coop-action-rpg-previews/ui/{before,after}/`.
