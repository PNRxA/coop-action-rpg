# UI kit and rules

Every screen is built in code (no `.tscn`) on a 640x360 design canvas. The play world is drawn
into a 640x360 world view and shown at a whole-number scale (or fit); the UI is drawn on top at
the window's own resolution, on the same 640x360 coordinates (`nodes/display.rs`), so a layout
that fits at 640x360 fits at every window size and stays crisp. Settings -> Video -> UI scale
grows HUD pieces and small dialogs about the point of the view they hug, as far as they fit
without running into each other; Settings -> Access adds larger text and high contrast
([SETTINGS.md](SETTINGS.md)).

## The kit

How it looks, and why, is in [art/UI_STYLE.md](art/UI_STYLE.md): tarred boards bound in brass, where
brass and lantern yellow mean "lit" (chosen, focused, yours, now). One theme (`nodes/theme.rs`, built
once and applied to every screen root with `theme::apply`) made from generated art
(`tools/artgen/redraw/ui_*.py` -> `godot/assets/ui/`). Every nine-slice is in `PIECES` on both sides:
`redraw/ui_frames.py` draws it and writes its margins to `ui.json` / `kit/kit.json`, `theme.rs` adds
the room around the content; a test fails if the margins differ.

| Piece | Theme type | Use |
| --- | --- | --- |
| Panel (`panel.png`) | `PanelContainer` | every window: menus, stations, settings, trade, party window |
| Inset (`kit/inset.png`) | `InsetPanel` | the details / description box inside a window |
| Button (`button_*.png`) | `Button` | actions; it stands on a lip, sinks when pressed, is flat when disabled |
| Tab (`tab_*.png`) | `TabButtonActive` / `TabButton` via `theme::set_tab` | tab rows; the open tab is taller, joins the window, gold text |
| List row (`kit/row_*.png`) | `RowButton` / `RowButtonSelected` via `theme::set_row` | rows of a list (stations, quests, Help topics); the chosen row has a brass tick |
| Slot (`slot*.png`, `cell*.png`) | `SlotButton`, `theme::slot_style` | item slots; one more corner stud per grade of rarity; `cell` is the pale one of the wardrobe |
| Toast (`kit/toast.png`) | `ToastPanel` | "this happened": level-ups, the world-event tracker and results |
| Hint card (`kit/hint.png`) | `HintPanel`, `HintLabel` | "learn this": the onboarding "Tip" box at the right edge (teal, never gold) |
| HUD strip (`kit/hud_strip.png`) | `HudStrip`, `HudPanel`, `FeedLabel` | translucent backing for HUD text over the world (quest tracker, party list, feed, map names) |
| Prompt (`kit/prompt.png`) | `PromptPanel` via `glyphs::prompt_panel` | the backing of a prompt over the world ("[W] talk to ...", the gathering checks) |
| Text field (`kit/edit*.png`) | `LineEdit` | server, world code, outfit code, chat, notes |
| Slider (`kit/slider*.png`) | `HSlider` + `theme::show_focus` | settings: a small lantern on a groove that burns up to the value |
| Check box (`kit/check_*.png`) | `CheckBox`, `CheckButton` | an empty pane, or one with a flame; in a window with empty boxes around it (`host_window.rs`), or it is as high as a button |
| Scrollbar (`kit/scroll_*.png`) | `VScrollBar` / `HScrollBar` | every scroll container |
| Focus ring (`kit/focus.png`) | `focus` of every button type, `FocusRing` | keyboard / gamepad focus: a ring 3 px *outside* the control with thick corners (inside it on list rows, which touch the clipped edge of their list) |
| Tooltip (`tooltip.png`) | `TooltipPanel`, `TooltipLabel` | mouse tooltips |

The engine's other widgets (popup menus, item lists, trees, text areas, separators) are themed too, so a
screen built only from the theme matches without any work.

Fonts: the 6x8 bitmap font (`assets/fonts/`) at `FONT_SMALL` (8), `FONT` (10) and
`FONT_TITLE` (16), and its 8x12 large variant for body text with Settings -> Access -> Text size
(theme types `BodyLabel` (`theme::body_text`), `HintLabel`, `FeedLabel`, `TooltipLabel` and rich
text; `MapLabel` is the feed's strip for the dense world map, which keeps the small font); text
over the world uses the outlined variant (`theme::use_outline_font`), a
drop shadow (`theme::text_shadow`, drawn with the same glyphs) or sits on a HUD strip (bitmap
fonts cannot draw `outline_size` outlines; labels that set one also get the shadow).
Nameplates sit on a dark strip as wide as the name (`theme::world_text_backing`, type
`NameplateLabel`), and so does what NPCs say in passing (`NpcView::say`: wrapped at 28 characters,
above the quest markers around it, inside the zone; players' names climb over it or hide). Text in
the world keeps its size at any UI scale and text size. Glyphs are spaced by their width (digits all the same), so never compute a width as
characters times a cell: ask the font (`get_string_size`).

**World map** (`nodes/world_map.rs`, art `ui/map/` from `tools/artgen/redraw/ui_map.py`): a chart
on a tarred board. A zone is a plate with its biome's hue, pattern and edge (a biome without art
gets `zone_default`; add a `plate()` and a line in `biome_art`); the zone you are in has a lantern
ring and a gold name. Passages join known zones, a stub that breaks up leads into an unknown one.
Marks differ by shape and the legend names them. Mini-bosses this character has met stand about where
they live, with a tick once beaten (`add_mini_marks`; the name under the pointer). Names are placed so that none overlaps another or
a mark: on the plate, else beside it, else with a line to it (`place_names`). With larger text or a
larger UI scale all names grow while they fit, then those with room (`grow_names`). Lists in the legend
end with "+N more" when they are full. The `map` lines of the level files are drawn here and nowhere
else (they also sort the waypoint menu, north to south), so they are laid out for the names, not to
measure: the zones of a row leave room for their names between them, a long row alternates between
two heights, and a zone lies on the side its exit leaves by. Look at `map_world_full` and `map_party_full` (the
narrow chart beside the member list) when you add one; `names_stay_with_their_zones` checks both.
Beside a name stands the level of the zone's foes, none where nobody lives; far above one's own (`party::FAR_ABOVE`) it is red
and has a "!" (`logic/way.rs`, which words the same for the waypoint's list, the quest log and read aloud).

**Developer tools** (`nodes/game/dev/ui.rs`; [DEVTOOLS.md](DEVTOOLS.md)) are windows of the same
kit on canvas layer 110, above every other one (layers from 100 on keep their size at any UI
scale). Their text field always has the keyboard focus; rows and tabs are moved about in by the
raw input of `nodes/dev_input.rs`, never by Godot's focus. The dev menu's list has as many row
controls as fit and writes other text into them when it scrolls: use it as the model for lists
of hundreds. The `DEV ...` marker of the cheats in effect sits above the quick bar.

**With an instrument in hand** ([INSTRUMENTS.md](INSTRUMENTS.md)) a strip shows its keys (`nodes/music_hud.rs`,
drawn by one control, redrawn when something changes; `strip_issues` is its layout check), in the middle of
the bottom edge or at its right end when it would cover the player. At a larger UI scale, where it
fits neither way, the camera looks aside meanwhile (`GameCamera::look_aside`), so the player stands beside it. The quick bar steps aside for it. The
tune book and Jory's shelf (`game/music_book.rs`) are windows of the kit; every row has a key, so a list that
changes while it is open keeps the chosen row.

**Nameplates in a crowd** (`logic/nameplates.rs`, every 0.1 s): downed players and the nearest
eight keep their names; a name that would overlap one already placed climbs up to two rows,
else it hides (the health bar stays). Full names: the inspect panel and the party list.

Colour roles (`theme::COL_*`; `theme::text()` / `theme::dim()` for colours set every frame, so
they follow high contrast): text, dim (secondary), accent (titles, the open tab, focus,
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
   list top right, boss bar bottom centre, feed bottom left, the quiver of a ranged weapon or the glow of a focus between
   the player frame's status row and the quest tracker, quick bar bottom right (the DEV marker
   above it), the interaction prompt bottom centre, the hint card at the right edge under the zone
   name or the party list (below). The quest tracker folds to the
   quest and its next step after 12 s without a change (Settings -> Quest tracker: Auto) and
   its line "On the way there" (one thing that fits while the quest leads too far up, `logic/way.rs`) is as quiet as
   a tracked deed's: no sound, no unfolding, and none in the largest letters once folded. The tracker
   steps aside during a boss fight, a world event in the zone, a co-op window, the emote wheel
   or the chat line. Hint cards wait while anything more important is on screen. While the
   dialogue box is open the quest tracker, the quiver and the party list step aside, and whatever
   it grows into gives way to it. Menus,
   stations, overlays and the dressing room hide the HUD and fade the event tracker.
6. **Grow with the UI scale**: a HUD piece is a top-level control of its canvas layer (or of a
   full-view holder `Control` on it), never a container's child (containers reset the scale);
   pieces that sit together (a bar and its label) overlap or touch at 100 % so they grow as one.
   Long text that wraps is body text (`theme::body_text`) so it takes the larger font.
7. **Item details are the tooltip**: every list + details screen shows the focused or hovered
   item's lines (`Game::item_lines`: stats, the difference to what is worn, where to find it),
   so mouse, keyboard and gamepad see the same thing.
8. **A text field among buttons** goes through `frontend::types_at_once`: the engine's own ignores
   letters when reached with the arrow keys, and keeps the arrows once it takes them.

**Companions tab** (`nodes/game/companions_tab.rs`, words in `logic/companion/view.rs`): one row of
cells per act; an unmet companion is its bare shape with a "?", the one that is out says "out", what a
cell of the details needs stands under it ("Bond 7"). Focusing a colour or accessory tries it on in the
portrait. While a name is typed the menu's keys are only letters; Esc / B drops just the edit, and
*Suggest* gives names to players without a keyboard. Moving in the collection rebuilds only the
details, never the cells, so the focus stays where it is.

**Long lists** (`nodes/long_list.rs`): the bag's page, the Kit tab's relics, the trade window's bag and every station list with more than
60 rows build only the rows near the view, with a spacer above and below for the others. The wheel, the bar, the arrows (the engine's own focus: a few
rows beyond the view are always there), Ctrl / LT with Up / Down and Home / End all work on them; when the wheel leaves the row in focus behind,
the nearest one in view takes the focus. `--many-items=5000 --bag-measure` fills bag and stash and logs how long everything holds the game up (`[bag] measured`).

**Challenge pages** (`nodes/game/challenges.rs`, rules in `logic/challenges/`): two tabs of the station
screen, `Challenges` and `Glint shelf`, reached from the character menu's footer and as tabs of the
Bounty Board. Rows say how a challenge stands in words ("done", "paid", "taken 3/8"). Twice a second the
open page compares itself with how things are (`Game::station_update`): the time left is written in
place, new progress too; only other rows (a new day) rebuild the list, with the same thing in focus. A
finished challenge is one line in the feed and a coin's sound; nothing announces a new day. A row
with a picture (`Icon::Picture`) shows it small in the list and large over the details.

**Bestiary** (`nodes/game/bestiary.rs`, rules and texts in `logic/bestiary/`, [BESTIARY.md](BESTIARY.md)): a tab of the compendium. The list has
three filter buttons over it and a living stage (`nodes/bestiary_stage.rs`) over the details; a chosen row opens a page that takes the whole window body: the stage and its
*Moves* on the left, text, *Read* and *Pages* on the right. The page always has the same buttons, so the focus stays on the one in use while pages turn;
the keys that change tabs turn pages there. A chapter longer than its box goes on when its button is pressed again.

**Deeds** (`nodes/game/deeds.rs`, rules in `logic/deeds/`, [DEEDS.md](DEEDS.md)): a station screen of its own from the character
menu's footer, tabs *All*, *Nearly there*, *Done*. A row's picture is a lantern (`ui/deeds.png`: dark, lit in quarters, shuttered), over
the details stands what the next step brings if there is something to see (`Entry::preview`). Confirm on a row does the one thing
there is to do (track, or no longer), without a button in between. The tracked deed is one dim line at the end of the quest
tracker (`QuestHud::set_deed`): it stays when the list folds and never unfolds it.

**Lamps of one's own** (`nodes/game/lamp_strip.rs`, [OWN_LAMPS.md](OWN_LAMPS.md)): a strip of five cells over (or, where there is no room, under) the lamp one builds,
which is the picture itself: the camera comes up to it, twice as large (`GameCamera::look_close`). A cell has a small picture of its part. A blow closes the strip, all is kept. While it is open the HUD steps aside, as in a lodging's edit mode, whose layer it stands on. Screens of the tour: `lamp_strip`, `lamp_words`.

**Treasure charts** (`nodes/chart_hud.rs`, `nodes/game/charts_page.rs`, [CHARTS.md](CHARTS.md)): the chart in hand hangs where the quest tracker
does, which makes way for it; its words run wider until they fit over the feed, and with large text a long riddle
is only read on the page. The page is a station screen from the character menu's footer, there once one has a scrap. UI tour: `hud_chart`,
`station_chart_riddled`, `station_chart_crooked`, `station_charts_buried`.

**Photo mode** (`nodes/game/photo_page.rs`, [WEATHER_AND_PHOTOS.md](WEATHER_AND_PHOTOS.md#photo-mode)): a list at the right edge with a cursor of its own (nothing on it
takes the engine's focus, so the camera's keys can't move it; `speech::choice` reads it), as high as the view lets it be at the UI scale and scrolling
beyond that, and a strip with the keys in the room beside it. Rows that would do nothing are left out. All other layers of the interface are hidden while it is
open; its own (`PhotoPage`, layer 55) is no part of the picture. UI tour: `photo_page`, `photo_away`, `photo_one_hand`; `Page::show` is called every tick
and builds only what changed.

**World page** (`nodes/game/world_page.rs`, words in `logic/world_page.rs`): online only, from the pause
menu and the last row of the Party window (closing it leads back there). Its list has seven row
controls and writes other players into them when it scrolls. Names are strangers' text: every label of
a row sits in a clipping box, since letters our font hasn't come from a system font and are taller.
A founder who typed a password for a world that has none gets a button "Set the password you typed" in a row
over the list (one row shorter then): Up from Close leads to it, once the list stands at its top.
What was typed as the world (`code#password`) is shown only in its field; everything else, logs too,
uses `Session::world_code`.

**Darker worlds** (`nodes/game/dusk.rs`, words in `logic/dusk.rs`, [DUSK.md](DUSK.md)): a station screen without a station, from the
pause menu: a row for each step, what it means beside it, one button for whoever may choose.

**Host's window** (`nodes/game/host_window.rs`, words in `logic/online_page.rs`, [HOST_ONLINE.md](HOST_ONLINE.md)): from the last row of the Party
window, where closing it leads back to. It looks four times a second: pings are written in place, anything else builds it anew with the same control in focus (each has a
name, `Builder::keep`; *Copy code*, gone while a new code is on its way, gets it back). The Party window's row is kept up to date as often. A question takes the window's place, so the focus can't leave it. **Play menu** (`nodes/game/play_menu.rs`): a chooser with a page behind each way; a
failure comes back to the page one set out from. Whatever holds a join code goes through `notices::keep_secret`, or `Hud::private_message`: no log may have it.

## Onboarding

`logic/hints.rs` holds every hint (id, Help topic, title, text with `{action}` placeholders)
and `nodes/game/hints.rs` shows a card the first time each becomes relevant (a skill point, a
resource node in reach, a relic in the bag, a waypoint, the mirror, the Sounding well, deep
water, a tide bell, a world event announced, another player nearby): once per character (`Character::hints`, a defaulted
save field), one at a time, after a level-up's banner, never within 3 s of a blow or during a boss fight, dialogue, menu or window (a card that is up
hides then, and its time stops). It stays 6 s plus 0.06 s per character (`hints::card_secs`, 11 to
16 s), or goes as soon as the player does what it says (`Game::hint_deeds`: the point is spent, the
waypoint lit, the check started...). The key names follow the device in use while it is up. The
pause menu's **Help** lists the same hints by topic plus a controls reference generated from the
current bindings for the device in use. Settings -> Gameplay -> First-time hints turns the cards
off.

**Adding a hint:**

1. A row in `HINTS` with a new id (saved, so never renamed), its Help topic, title, text and
   `card: true`. The text is at most 160 characters (a test checks it; the card has to fit under a
   full party list) and names keys as `{action}`.
2. Its moment: `due.push("<id>")` under a condition in `Game::hints_due` (first pushed, first shown).
3. Optional: what counts as done, an arm in `Game::hint_deeds` that returns a count or 0 / 1; when it
   rises while the card is up, the card goes. Without one the card stays for its time.

The rest is the card's own doing: once per character, one at a time with 18 s between and 31 s from one to the next (two a minute at most), the time it
stays, the fade, waiting and stepping aside, its place and size, the keys of the device in use.

**What is said when.** New players read one thing at a time:

- a hint about a place (a waypoint, a node, the mirror...) waits until the player stands still there;
- `skill_point` waits until the first two quests, which lead to the Skills page themselves, are done,
  and never comes to somebody who has spent a point; `world_event` waits with the news of events
  ([COOP.md](COOP.md#world-events));
- the big banners in the middle take turns, whoever they are from: bosses, victories, named gear and a darker world, the name of
  the area, and quests ("Quest complete", then "New quest"). One with another waiting goes after 2.2 s. A quest's waits behind a
  dialogue or a menu and lets others pass, and goes under a level-up (`logic/banners.rs`; draw a new one with `nodes::banners`);
- what one line says no other repeats (a reward in the "Quest complete" line is not "received" again).

`scripts/first_hour_report.py LOG` lists what a run said minute by minute (`--notice-log`), and the
smoke stage `first-minutes` holds the first ten minutes to it ([FIRST_HOUR.md](FIRST_HOUR.md)).

**Where the card sits.** A 148 px "Tip" box docked to the right edge, right under whatever stands in
the top right corner: the zone name, or the party list when there is one. Alone in play that corner
is empty and farthest from the fight; the left edge is not free (the quest tracker grows and folds,
the feed comes and goes, chat lifts it), and the middle is where the player is. At a zone's edge the
player can walk under that corner too: the card fades out, its time stopped, until they are clear
of it (`hints::Duck`). It takes no input.
`nodes/display.rs` places it after all other pieces, at the largest step of the UI scale that has
the room (`logic::display::dock_right`). Where the asked scale has none, the least important things
in its column go first, for as long as the card is up (`display::tip_squeeze`): the party members in
other zones share one row ("+3 in other zones"), then the card drops its "More in Help" line, then
as many members of this zone as it takes join that row, but never the downed or badly hurt
(`combat_hud::fold_party`). With so many in trouble that this does not help, the list stays whole and
the card, last in the HUD priority, takes a smaller step; only when it has no room even at 100 % does
the party list step down.

**The player frame**, the row under it and the quiver are always at the asked UI scale, like the
dialogue box (firm pieces, `display::hang`), and so is the event or trial tracker. Above 100 % it takes
the lane between the grown frame and the party list, narrower and on more lines
(`logic::display::tracker_lane`); at 150 % the event tracker drops its last line (your part in it) and
keeps name, time and goal; an event elsewhere keeps the line that says how to get there, except under a dialogue box. Only under a dialogue box may it be smaller. Toasts
start below the frame, one at a time under a dialogue box, and the quest banner goes below them. The
quest tracker goes out of sight while it is in the way of any of these (`display::yields`).

**The interaction prompt** grown to more than 100 % would cover who stands beside the player. It
stands at the bottom edge between the feed and the quick bar; where it is too wide for that, a boss's
bar is there or somebody stands that low, in its old place or over the heads
(`logic::display::prompt_spot`). With the text at Largest the quest tracker folds after 6 s.

**The dialogue box** hangs from the top edge at every UI scale (`display::hang`) and grows downwards.
Above 100 % it is laid out narrower, so that it fills the view's width at the asked scale; lists of
more than six choices stand in two columns there, read down each column.

## For new features

What a new screen, sound or effect owes to players who use the Access page ([SETTINGS.md](SETTINGS.md#access)):

1. Text goes through the theme; whatever is a sentence is body text (`theme::body_text`), so it follows
   the text size, the typeface and high contrast. No fixed heights around it.
2. Whatever goes away by itself takes its time from `notices::secs`.
3. Good and bad come from `theme::good()` / `theme::bad()`, with a word, sign or shape beside them.
4. Movement and light that are only for effect ask `prefs::calm()`; flashes go through the flash limiter.
5. Every new sound gets a row in `logic/sounds.rs`: one that tells something has a caption and something
   to see (a test fails without the row).
6. A control that shows only a picture has a name for the voice (`speech::name`; the layout check reports
   `unnamed`), and a list with a cursor of its own says where it is (`speech::choice`).
   A button that changes a value elsewhere says the value (`speech::value`); a screen built anew by itself calls
   `speech::rebuilt`, so that the focus is not read again.
7. No hold without a tap in its place (`HoldMode`), no mashing: large numbers have large steps.
8. Actions, not buttons: prompts from `glyphs::prompt_row`, nothing fixed to a key or a pad button. In
   play ask `nodes::hands` (`just_pressed`, `pressed`, `list_step`, `back`), not `Input`: it knows the
   ability modifier, the taps and the one-handed layouts.
9. Every screen works with keys, pad and mouse; the focus can't leave a dialog for what is behind it.
   Text fields work with the on-screen keyboard and are never the only way on.
10. It has a step in the UI tour, with 0 issues at 150 % and with the larger text.
11. An option is a row in `access::OPTIONS`, not a control of its own.

## Checking a layout

- For every `hud_*` step the UI tour logs how much of the view the HUD covers (`ui_check::coverage`).
  A change should not raise it. At 100 %: hub 9.1 %, trial tracker 18.4 %, busy (boss, party of
  eight, event, toasts, chat) 24.1 %; before the restyle 10.2, 20.5 and 26.1. The hub with a
  hint card: 12.2 to 13.6 %.
- For every `hud_hint*` step it also checks the card's place: up, inside the view, right of x = 400
  (the fight), on top of no other HUD piece as drawn, at the UI scale (`display::tip_issues`). Every
  `hud_*` step fails if a firm piece is not at the UI scale (`display::firm_issues`).
- `nodes/ui_check.rs` walks every visible control on the screen-space canvas layers and reports
  text that is **offscreen**, past its **panel**, **clipped** (by its own clipping, a clipping
  parent that does not scroll, a rich text box that cannot scroll, or a clipping label too
  short for its glyphs) or **overlapping** other text (inside one screen, or between two
  non-modal screens such as HUD pieces). It compares where the text is drawn (alignment and
  font metrics), not the control boxes.
- `--ui-tour[=DIR]` opens every screen reachable solo (the first-launch step, front end with the new character's
  pages, the wait for a server and a failed join, the play menu's pages with an online server and what can go wrong there (`front_host*`, `front_code*`, `front_connecting_hidden`), the host's window in every state (`host_*`), settings tabs, every section of Access, HUD, a bark, dialogue
  with the longest line and the longest choice list,
  every menu tab, the challenge pages with made-up challenges (`station_challenges*`, `station_shelf*`; the save is not touched), the Companions tab with made-up companions (`menu_companions*`: nobody met, some, an unmet one, a locked colour, a name being typed; the save is not touched), a skill tree, everything a focus shows in (`*magic*`: the glow calm, bright and dark, tip, world event, tooltip, trees, stations, looks), everything a ranged weapon shows in (`*ranged*`: quiver, world event, dialogue, tip, tooltip, trees, stations, looks), the dressing room, every station, the world map, a waypoint
  menu, both and the party window again with every zone known (`map_world_full`,
  `map_waypoint_full`, `map_party_full`: made-up party and quests, the save is not touched), the World page (`world_*`: 60 made-up players with the longest names, not kept, and every trouble a server can have), the pause menu as it is online (`pause_menu_online`), a refused join (`front_play_refused`), the Sounding well and a landing vote, the trial board, shop and bell, pause, photo mode (`photo_*`), Help, the
  emote wheel, chat, a hint card, every tab of the dev menu with searches, the console with
  its log, help and options, the DEV marker, a trial's tracker and results, event results, a busy HUD with a boss bar, a world event, a party of eight, toasts, a
  quest banner and chat, the inspect panel on a made-up player beside us, a trade at its fullest (`trade_window*`, `hud_trade_invitation`: made-up bag and offers), and the lodging
screens (door, cart, room, ledger, edit mode, trophies, guest book); the quest tracker,
  quest banners and hint cards step aside while it is open), checks each and saves `DIR/<screen>.png` when there is a display.
  `--ui-tour-pad` uses gamepad prompts; `--ui-tour-scale=N` captures the whole N x window;
  `--ui-tour-ui=125|150`, `--ui-tour-large-text`, `--ui-tour-largest-text`, `--ui-tour-plain-font` and
  `--ui-tour-contrast` run it at a UI scale, with larger text, with the smooth typeface, with high contrast (and log how many pieces reached the asked scale). The
  check measures text in each control's own units, so scaled pieces are checked as drawn.
  The smoke stage `ui-audit` (group `core`) runs it headless with key and pad prompts, at 125 %
  and 150 %, with larger text, with larger text + 150 % + high contrast, with the largest text, with the plain typeface, with
  that and larger text, and with it, the largest text, 150 % and high contrast; it fails on any
  issue. Result: 0 issues in each of the ten runs (260 screens each).
- Input scripts can run the check with `check <name>`; any shot flag (`--party-shots`,
  `--skills-shot`, ...) runs it on each capture with `--ui-check`.
- `scripts/ui_contrast.py <dir>` (colours read from `theme.rs`) measures text contrast on captures (median and worst
  background around each text colour, WCAG ratio; 4.5:1 body, 3:1 secondary), including key
  names, the XP blue, chat and the high-contrast colours. On `hud_hint*` captures it also fails when
  the hint colour is missing or anywhere but in the right part of the view, and measures the card
  by itself (`[card]`). `--box=x,y,w,h` (in 640x360 units) measures one place, e.g. a bark. It matches exact colours, so art that
  happens to use one can show up as a false "below target": check flagged captures by eye.
  `--smooth` is for captures with the plain typeface, `--expect=contrast` fails a screen that ignores
  high contrast, `--colour=NAME:RRGGBB` measures an outline or the marker.
  Every screen of the tour at 100 % and 150 %, and with larger text + high contrast: 0 below target.

Gallery (outside the repository): `coop-action-rpg-previews/ui/{before,after}/`.
