# Lodgings

Every character has a room of their own: a place to show what they have done and made, and to
have friends over. The room is reached from a door in Lanternrest, decorated in an edit mode with
furnishings earned all over the game, hangs the character's trophies by itself, and keeps a guest
book.

Code: rules `crates/client/src/logic/lodging/` (pure, unit-tested: `catalog.rs`, `layout.rs`,
`trophies.rs`, `guest.rs`, `visit.rs`, `keep.rs`, `wire.rs`, the save and sources in `mod.rs`), play
`crates/client/src/nodes/game/lodging.rs`, edit mode `lodging_edit.rs`, test hooks
`lodging_test.rs`; the room `godot/levels/lodgings/lodge.zone`; art and the catalogue
`tools/artgen/lodgings_art.py` (`godot/data/furnishings.json`), drawings in
`tools/artgen/redraw/furnish_*.py` and `lodge_*.py` (`godot/assets/lodgings/`).

## Playing

- **The door** stands on the Trial Gate's ledge in Lanternrest (the ledge runs east of the
  gate), with **Bram's furnishing cart** beside it. Up at the door opens a list: *Enter your
  lodging*, *Visit Ann's lodging* for every other player in the world (`(home)` when they are in
  it), and in a world the server keeps ([WORLD_STORE.md](WORLD_STORE.md)) also `(away)` for
  players who have been here before: the last one here first, twelve at a time (*Show more*).
- **Visiting** knocks first: the owner's client answers wherever they are; for an owner who is
  away the server does. If the door lets you in, you travel into the room, and everyone who visits
  that owner meets there. Travelling to a player who is in their lodging from the Party window
  works too: you knock on arrival and are sent back to Lanternrest if the door says no.
- **In the room**: the door by the entrance leads back to Lanternrest; the **ledger** next to it
  is the owner's control panel (and the visitors' guest book). Pieces with a function answer Up:
  seats and beds (sit), the mirror (the dressing room), the mannequin, racks, the music box,
  the keeper's chest and instruments on their stands. The **trophy board** on the west wall answers Up with every plaque's text.
- **The ledger (owner)**: *Decorate* (edit mode), *Walls*, *Floor*, *Lighting* (cycle the six
  wall styles, six floor styles and four moods: Lanternlight, Moonlit, Bright Morning, Candle
  Dusk), *Music box* (a tune for everyone in the room, once a music box stands in it), *Door*
  (open / party only / closed), *Guest book* (read, clear), *Trophies*.
- **The ledger (visitor)**: *Sign the guest book* (type a note, or pick one of five ready-made
  ones with a gamepad), *Admire the room* (once a day), *Trophies*.
  In a kept world a note always goes by way of the server, so one signed for an owner whose
  connection has silently died is there when they come back.
- A visitor can also emote, inspect the owner and other visitors as anywhere, sit, read the
  trophies, look closer at racks (what they hold), save the mannequin's outfit to their
  wishlist, use the mirror, and play an instrument on its stand if they own one like it.

### Decorating (edit mode)

A cursor on the room's grid (8 px cells), the pieces in storage along a palette, and a line
saying what the cursor is on or why a piece can't go there (green / red outline as well as
words). The panel moves to the top of the screen while you work near the floor.

| | keyboard | gamepad | mouse |
| --- | --- | --- | --- |
| move the cursor | arrows / WASD | D-pad / stick | move |
| place what you hold, or pick up what is under the cursor | Space / Enter | (A) | left click |
| flip (mirror) | J / X | (X) | right click |
| put back into storage | Q | (Y) | - |
| previous / next piece | G / Shift | LB / RB | click the palette, or the wheel |
| done (drops what you hold back where it was) | Esc | (B) / Start | the Done button |

Rotation isn't offered: in a side view a piece can only face left or right, so flipping is the
one turn that makes sense. While you decorate, the HUD (with its message feed), the quest tracker
and the skill toasts step aside, so nothing covers the room. The cursor follows the mouse only
when the mouse moves (the camera follows the cursor, so a resting mouse never pulls it back).

### Placement rules and the budget (`logic/lodging/layout.rs`)

- Mounts: **floor** pieces stand on the floor; **small** pieces stand on the floor or on a
  surface (a table, a crate, a cupboard: fully on it); **wall** pieces hang between the floor and
  the ceiling; **ceiling** pieces hang from it; **rugs** lie on the floor.
- Pieces of one plane don't overlap (floor and small pieces; wall and ceiling pieces; rugs). A
  rug lies under a table, a map hangs behind a chair.
- A surface with something on it can't be moved or stored (take the candle off first).
- Kept clear: the trophy board's wall (west) and the door's corner (east: the ledger, the way
  out and where visitors arrive).
- **Budget**: at most 90 points (each piece costs 1-3), 48 pieces and 8 lights, and per room at
  most 2 mannequins, 2 racks / shelves, 1 mirror, companion bed, music box and keeper's chest.
  A room at the budget stays inside the performance budgets (perf scene `lodge-full`, below).
- You can place as many of a piece as you own (up to 9 of each).

## Furnishings (110)

| Source | Count | How |
| --- | --- | --- |
| Starter | 4 | every lodging starts with a cot, a stool, a crate and a tallow lamp |
| Odile's quest *A Place of Your Own* | 5 | a table, a chair, a rug, a hanging lantern, a book nook |
| Bram's cart (coins) | 41 | 50-640 coins; includes every functional piece |
| Crafted | 22 | `furn_<key>` recipes, category *Furnishings*: 11 Anvilwork (forge), 6 Hearthcraft (kitchen), 5 Stillwork (still), from existing materials |
| The trial shop (seals) | 4 | sold at Bram's cart for trial seals (20-40) |
| The challenges' shelf (glints) | 2 | the Almanac Board (90) and the Jar of Glints (70), bought with glints |
| [Deeds](DEEDS.md) | 7 | Five Lantern Pegs, for 25 finished deeds, one for each afterlit boss, and A Lamp at Home, for ten [lamps of one's own](OWN_LAMPS.md) |
| [Old Fathom](OLD_FATHOM.md#rewards) | 2 | the Thumbprint with the first win ever, the Lost Door with a later one |
| [Treasure charts](CHARTS.md#rewards) | 3 | Nearly a Chart, Halfpace's Stool and Somebody's Box, now and then in a cache |
| [The Dead Mile](LAMP_CART.md#what-it-pays) | 2 | Patience's Lamp with the first journey brought home, Patience's Bell on a later day (Up rings it) |
| Bosses | 6 | the first victory over the Lantern Colossus, the Kilnwraith, the Soughmother, the Falselight, the Counterpoise, the Caretaker |
| World events | 3 | the first Lantern Vigil, Elite Hunt and Glowfall completed |
| The Sounding | 3 | fathoms 5, 10 and 15 |
| Your instruments | 6 | a stand for each instrument you own, as soon as you own it ([INSTRUMENTS.md](INSTRUMENTS.md)) |

Earned pieces (quest, boss, event, depth, instrument, Old Fathom) are granted by rule from the save every couple of
seconds, once each (`LodgingSave::claimed`), so a character from before lodgings gets what it
already earned the first time it plays.

**Functional pieces**: the **mannequin** shows one of your saved outfits (dressing room ->
Outfits; it carries the outfit code, so visitors see the look); the **weapon rack** and **relic
shelf** show up to four weapons / relics you own (display only: nothing moves out of the bag,
the gear or the stash, and a piece you sell or trade away simply disappears from the display);
the **mirror** opens the dressing room; the **companion bed** has your companion nap on it while
you are home (it stops following you in the room); the **music box** plays the chosen tune for
everyone in the room (six tracks; without a box the room plays Lanternrest's own theme); the
**keeper's chest** opens your account stash; an **instrument on its stand** takes that instrument
out to play (Up; the owner, or a visitor who owns one too: others only get to look).

**The stash chest is the existing account stash**, not new storage: the same slots Odile keeps,
the same code path, owner only. There is no second store of items, so there is no new way to
duplicate one.

## Trophies (`logic/lodging/trophies.rs`)

Plaques hang on the trophy board by themselves, read from the save (never stored), so existing
characters show what they already did. Up at the board lists them with their plaque text.

| Trophies | For |
| --- | --- |
| 6 | the first victory over each boss (`bosses_defeated`) |
| 3 | a Gold rank in each Lantern Trial (`trials.bests`) |
| 4 | the Sounding: fathoms 5, 10, 15, 20 (`sounding.best`) |
| 7 | compendium: every creature kind of acts 1-3, every kind of acts 4-5, every kind of the Plumbless (act 6), every kind of the Eaves (act 7), 30 zones, 100 items, 25 recipes (the account's compendium) |
| 3 | Total level 250, 500, 800 |
| 4 | professions: 25 and 250 crafts, 100 and 1000 materials gathered (`prof`) |
| 5 | co-op: a world event, ten world events, a trial cleared together, Kinship 25, a trial with four or more |
| 24 | mastery: each skill at level 50 |

## Guest book and admiring (`logic/lodging/guest.rs`)

- A note is printable ASCII (the game's font), control and invisible characters (direction
  marks, zero-width spaces) removed, spaces collapsed, at most 80 characters. The book keeps the
  newest 30 notes; one visitor may leave two a day. The owner reads it at the ledger and can
  clear it. Notes are shown to the owner only.
- **Admire** pays Kinship (18 base XP, through the usual flat-XP scaling) to the visitor and the
  owner, once a day per pair (both sides keep the day's names in their save), and an owner is
  paid for at most 5 admirers a day. Your own room can't be admired.

## Networking and saves (protocol v16)

- **One event**, `GameEvent::Lodging { to, msg }`. With `to` the relay delivers it to that player
  alone in any zone of the world (the routing `Trade` uses); without `to` it stays in the
  sender's zone. Messages (`LodgingMsg`): `Knock`, `Layout(LodgingLayout)`, `Refused { reason }`,
  `Note { text }`, `Admire { day }`, `Admired { ok }`. The relay changed by one routing line.
- **The owner is the authority** for the layout, from their save: they answer knocks wherever they
  are, send the layout to whoever walks into the room, and while editing send it to the room at
  most every 0.25 s (changes in between coalesce). A visitor shows only layouts from the room's
  owner, or from the server for them (anything else is logged and ignored); one sender's reliable
  messages arrive in order, so the latest is the newest.
- **Bounded and validated** (`wire.rs`): a layout carries at most 64 pieces, 4 displayed items
  per piece, 96 bytes of text and 96 trophies (constants in the protocol crate). The receiver
  clamps counts and styles, skips unknown ids, drops pieces that break the placement rules or the
  budget, keeps only item ids the game knows on racks, cleans texts and drops unknown trophies,
  and never panics on any input (a test feeds it 3,000 mutated messages). A layout over the
  relay's 256 KiB message limit gets its sender disconnected by the relay; everyone else carries
  on.
- **Door privacy** is decided by the owner's client: *open* admits anyone in the world; *party
  only* admits players who have shared a zone with the owner this session (everyone in a world is
  in its party, so this means your actual companions, not strangers on a public world); *closed*
  admits nobody. For an absent owner the server applies the last setting it was given; there
  *party only* means anyone who has ever shared a zone with them. A refusal answers a knock, and a
  player who walks in anyway (following someone) is sent back to Lanternrest. (A modified client
  could ignore it: cheating is out of scope, as everywhere in this game.)
- **The owner leaves or drops** while visitors are inside: visitors keep the last layout they
  had, read-only (nobody can edit it), and stay until they walk out. When the owner is back in
  the world, the visitors' clients knock again and show the owner's live room from then on (a
  door that says no to that knock throws nobody out). When the owner walks in, the room gets the
  layout at once.
- **While the owner is away** (kept worlds): the owner's client gives the room to the server
  (`ClientMsg::KeepLodging`) after joining, 1.5 s after the last change (not while decorating),
  every 20 s if anything else changed it (a trophy, the companion, a sold sword), and before
  leaving. `KnockStored` asks for it; `StoredLodging` runs through the same `wire.rs` as a layout
  from a player. A player has one kept room per world: that of the character they played last.
- **Notes and admires for an absent owner** go into the server's custody as parcels without goods
  (`lodge/note`, `lodge/admire` with the day number) and come with the owner's next visit, once,
  also with a full bag. They follow the same limits, counted for the day they were left (the
  server's clock; 40 days with admirers are remembered). The visitor gets their Kinship when the
  server has taken the admire; if it can't (the owner's letter box is full: 100 parcels, 20 from
  one player), the visitor is told and may admire again.
- **Saves**: `Character::lodging` (`LodgingSave`: pieces owned, earned sources claimed, the room,
  the door, the guest book, the day's admires, a revision), a defaulted field inside save v5;
  older saves load with the starter room (`trophies::tests::an_old_save_gets_what_it_earned`).
- A room is an instanced zone, `lodge-p<16 hex>` after who its owner is to the world (`PublicId`:
  the same on every visit), or `lodge-<player id, hex>` for a player without an identity (solo:
  `lodge-0`), built from `levels/lodgings/lodge.zone` on every client, like the Sounding's rooms
  and trial runs: not in the world graph, never saved as the last zone, not on the map.
  Interest management works as for any zone (there are no enemies).

## Economy (no new grind, nothing to resell)

- Furnishings live in the lodging save, never in a bag, a trade or the stash: they can't be sold,
  traded or salvaged, so buying at the cart is a pure coin sink (`exploits.rs`
  `furnishings_cannot_be_resold_or_duplicated`). Rearranging a room never touches coins or items.
- Crafted furnishings cost existing materials and coins at the usual crafting XP; they produce no
  sellable item.
- Earned furnishings are granted once (`claimed`), whatever is placed or stored.

## Onboarding

Hint cards (`logic/hints.rs`): *Your lodging* (near the door or the cart) and *Decorating* (the
first time in your own room), both also in the pause menu's Help under *World*. Odile (Keeper of
the Stash) offers *A Place of Your Own* once *Kindred Flames* is done: visit your lodging, place a
furnishing, tell her; it pays 60 coins, Kinship XP and the five quest furnishings.

## Tests

- `cargo test -p coop-client lodging`: the catalogue (ids, sizes, every function and source
  present, prices), placement rules (mounts, collisions, surfaces, reserved corners, budget,
  limits, ownership, sanitising an old room), trophies (from the save, an old save without the
  field), the guest book (cleaning, bounds, per-visitor limit), admiring (can't be farmed),
  layouts (round trip, hostile input clamped, random bytes), zone ids, door rules, buying,
  earned pieces granted once, displays never move items, the base room fits the grid and is
  walkable; what waits for an absent owner (days, limits, news), the list of doors, when a room is
  given to the server; `exploits::furnishings_cannot_be_resold_or_duplicated`; protocol
  `lodging_layouts_stay_small`; the relay test
  `lodging_messages_go_to_their_player_or_stay_in_the_room`.
- Smoke stages: `lodge-solo` (core: decorate, restart, same room), `lodge-visit` (a visitor
  follows six live edits to the owner's hash), `lodge-owner-leaves` (the owner walks out, then
  drops: the visitor keeps the layout; the owner comes back into the same room), `lodge-away` (the
  owner leaves, the server restarts: two visitors see the same room, sign and admire; the owner
  finds both once; a closed door), `lodge-input` (edit mode through real key, mouse-wheel and
  gamepad events: palette, place, flip, move, store, done, nothing covering the room; the guest
  book signed by typing on a keyboard and with a ready-made note on a gamepad; an absent owner's
  door chosen by keys, gamepad and mouse; `scripts/input/lodge_*.txt`), `lodge-door` (party only
  admits a player who met the owner and refuses one who didn't; closed refuses), `lodge-guestbook`
  (a note, an admire paid to both once, the note saved, a second admire refused), `lodge-eight`
  (eight in one room on the owner's layout after edits), `lodge-hostile` (hostile layouts clamped,
  an oversized note cut, a layout over the relay's limit drops only its sender).
- `--ui-tour` shows the door menu, the cart, the empty room, the ledger, edit mode, the trophies,
  the guest book and signing it; perf scene `lodge-full` (a room at the budget) has budgets in
  `scripts/perf-budgets.txt`.
- Test hooks: `--lodge-give=key:n,...` (pieces into storage), `--lodge-home`,
  `--lodge-home-wait=N`, `--lodge-decorate=sparse|themed|full`, `--lodge-quit`, `--lodge-check`,
  `--lodge-door=open|party|closed`, `--lodge-wait=N`, `--lodge-edits=N`,
  `--lodge-leave-after=SECS`, `--lodge-hostile`, `--lodge-visit[=Name]`,
  `--lodge-visit-away=Name`, `--lodge-sign=TEXT`, `--lodge-admire`, `--lodge-shots=DIR`,
  `--lodge-veteran` (pictures: a character with bosses, depths, masteries and trial golds),
  `--zone=lodge-0` (start in your room, solo).
