# Companions

Small creatures that keep you company. They are a way to make a character yours first, and a little
useful second: a companion never fights, heals, blocks or draws a foe.

There were twelve before, as a cosmetic (one drawing each, a name, picked in the dressing room). They
are all still here, and whoever earned one keeps it, with its name. This is what they grew into: twenty-five
kinds, colours and accessories, bonding, one small perk each, and a life of their own.

Table (names, colours, perks, homes): `tools/artgen/companions_data.py`; where they come from:
`tools/artgen/cos_catalog.py`; both are written into `godot/data/cosmetics.json`. Rules:
`crates/client/src/logic/companion/` (`follow`, `bond`, `perk`); in play:
`nodes/game/companions.rs`; the creature: `nodes/companion.rs`; the menu tab:
`nodes/game/companions_tab.rs`.

## Who they are

| Companion | Home | Act | Moves | How you meet it | Perk |
| --- | --- | --- | --- | --- | --- |
| **Wickling** | Lanternrest | 1 | walks | *Candle Ends*: something is at Odile's candles | Lamplight |
| Glow-moth | Mossy Ruins | 1 | flies | Mott's quest *Bottled Sparks* | Lamplight |
| Pot-lid Crab | Mossy Ruins | 1 | walks | Kinship 10 | Fetcher |
| Moss Sprite | Mossy Ruins | 1+ | walks | Tending 40 | Forager |
| **Crumb Mouse** | Lanternrest | 1 | walks | cooked: *Crumb Mouse* at a kitchen, Hearthcraft 6 | Fetcher |
| **Lily Hopper** | Mossy Ruins | 1 | hops | fished up in the ruins (5 % of catches) | Forager |
| **Vigil Owlet** | Mossy Ruins | 1+ | flies | the first world event seen through to its goal | Wayfinder |
| Lantern Jelly | Crystal Caverns | 2+ | floats | Kinship 50 | Lamplight |
| Pebble Snail | Crystal Caverns | 2+ | walks | Foraging 50 | Forager |
| Ink Bat | Crystal Caverns | 2 | flies | a secret: a group photo with friends | Treasure Nose |
| **Geode Urchin** | Crystal Caverns | 2 | walks | rare drop (2 %) of the caverns' Stonehorns and Driplurks | Treasure Nose |
| **Little Bearer** | Crystal Caverns | 2 | walks | boss: the Lantern Colossus | Treasure Nose |
| Spark | Cinderworks | 3+ | flies | Emberlore 50 | Lamplight |
| Ember Newt | Cinderworks | 3 | walks | boss: the Kilnwraith | Treasure Nose |
| **Rivet Beetle** | Cinderworks | 3 | walks | forged: *Rivet Beetle* at a forge, Anvilwork 20 | Fetcher |
| Breath Wisp | Galewell | 4 | floats | boss: the Soughmother | Wayfinder |
| Fathom Ray | Galewell | 4 | flies | the Sounding: clear fathom 15 | Wayfinder |
| **Thistle Wren** | Galewell | 4 | flies | rare drop (2.5 %) of Galeshrikes | Wayfinder |
| Drowned Light | Slackwater | 5 | floats | boss: the Falselight | Lamplight |
| Ferry Crab | Slackwater | 5 | walks | Marl's quest *Bell Ringer* | Fetcher |
| **Pennyweight** | The Plumbless | 6 | walks | boss: the Counterpoise | Treasure Nose |
| **Kiteling** | The Plumbless | 6 | flies | Farthing's quest *Loose Change* | Wayfinder |
| **Ravel** | The Plumbless | 6 | walks | out of [Old Fathom](OLD_FATHOM.md)'s beard: the third first win of a day | Fetcher |
| **Tuffet** | The Eaves | 7 | walks | Whisk's quest *Odd Buttons* | Fetcher |
| **Glim** | The Eaves | 7 | walks | boss: the Caretaker | Lamplight |

(Bold: new. "1+": can be had from that act on, takes longer.) Companions belong to the account, like
every look: all your characters can take one out.

**The first one.** Once *A Light in Lanternrest* is done, Odile (the stash, in the hub) has an offer:
somebody eats her candle ends. The wax leads along the Mossgate Walk, where the story sends you anyway;
at its end a Wickling is waiting. It comes along at once, a tip box says what companions are about, and
Odile tells the rest when you bring it home. About ten minutes into the game.

## The perks

One each, from bond level 2; a little keener at level 10. Nothing a boss measurement could notice.

| Perk | What it does | At level 10 |
| --- | --- | --- |
| Fetcher | runs to a coin or drop lying just out of the magnet's reach (up to 105 px, same height, not through walls) and sends it over; not within 2 s of a blow | 130 px |
| Treasure Nose | chimes, sparkles and looks when an unopened chest (200 px) or an unfound secret passage (140 px) is near; every 25 s at most for the same one | 260 / 180 px |
| Forager | 8 % of harvests bring one more of the same | 12 % |
| Lamplight | its light is stronger and reaches farther | a little more |
| Wayfinder | when you stand still for 3 s, or call it, it goes a few steps towards the tracked quest: whoever or whatever it names in this zone, else the passage that leads there | - |

**No double counting in co-op.** Loot, chests and harvests are each player's own copy already, and a
perk only touches its owner's: a fetcher sees only your drops, a forager's extra item goes to your bag
and is *not* reported to quests, bounties or a world event's shared tally. Two companions of one kind
don't add up, for neither knows of the other.

## Bonding

Up pets it whenever you stand still and nothing else is in reach. The prompt for it shows only for six seconds after it has come
to you: you called it, it greets you after a journey (bond 5), or it is new (`Follow::just_came`).

A companion grows fond of you while it is out: kills 2, harvests 3, petting 3 (once in 3 minutes), a
rest 6 (if at least three kills or harvests lie between it and the last), a new zone 10, a finished
quest 12, a boss 25. Playing it 16 notes on an instrument counts like a petting (and shares its three
minutes). Ten levels:

| Level | Bond in all | Brings |
| --- | --- | --- |
| 1 | 0 | just met |
| 2 | 20 | its perk |
| 3 | 60 | first accessory |
| 4 | 120 | second colour |
| 5 | 200 | greets you after a journey |
| 6 | 300 | second accessory |
| 7 | 430 | third colour |
| 8 | 590 | third accessory |
| 9 | 780 | dances when you do |
| 10 | 1000 | fourth colour, a keener perk |

**Why its own track and not a 28th skill.** Skills belong to a character, feed the Total level (relic
slots, milestones, what others see) and have a tree with points. A bond belongs to one creature of
the account, and there are twenty-five. As a skill it would either be one number for all of them (nothing
to do with *this* mouse), or twenty-five skills that move everyone's Total and make cuddling worth power.
So bond is ten plain levels per companion, no tree, no points, nothing it adds to a character.

## Making it yours

- A **name** (up to 14 characters, cleaned like player names: trimmed, no control characters, shown as
  plain text), four **colours**, and up to three **accessories** out of six: Ribbon Bow, Little Bell,
  Tiny Lantern, Knit Scarf, Glowmoss Sprig, Paper Crown. Six more are found, not brought by bonding (`"found": true`
  in the catalogue): Moss Monocle, Shard Pin, Ember Stud, Prayer Tag, Pearl Drop, Latch Key, Odd Button, each from the first
  of a rare foe ([MINIBOSSES.md](MINIBOSSES.md#rare-foes)); any companion may wear them.
- **Menu -> Companions**: everyone met and, as silhouettes with a hint where to look, everyone not;
  take one out, rename it, colour and dress it, see how close you are. The dressing room's Style tab
  still picks and names one with an outfit; outfit codes hold the kind only.
- Six more accessories are **found**: the first of a hiding rare foe in each biome leaves one behind ([MINIBOSSES.md](MINIBOSSES.md)).
  They are the account's (`cosmetics` key `wear/<id>`), have a row of their own in the tab, and suit every companion at any bond.
- Name, colour and accessory are kept per companion on the account, so it looks the same whichever
  character takes it out.

## What it does all day

Everything follows from what its owner does, which every client sees anyway:

- trails 22 px behind its owner (walkers at their feet, fliers beside the head), runs along at their
  pace, waits on the floor through their jumps, doesn't stand over a pit, and is simply there again beyond
  220 px (zone changes, fast travel, a respawn). No collision, so it can't get stuck;
- **in a fight** (2.5 s after its owner's last blow) it keeps 40 px back and turns 60 % solid, so it
  never covers a wind-up. It has no hurtbox and foes don't know it exists;
- **lies down** when its owner rests or sits, and after 30 s of standing about; **cowers** when they
  are down; **cheers** at a level-up and a new bond level;
- **Up** pets it, when you stand still out of a fight and nothing and nobody else is in reach (the
  prompt shows for a few seconds only); *Call companion* on the emote wheel brings it over, wakes it,
  and asks a Wayfinder for the way.

## Co-op

Protocol v19 (append-only): `Style::{companion_colour, companion_wears, companion_bond}` at the end of
the appearance, and `GameEvent::Companion { act }` (petted, called, cheer), relayed in the zone. The
appearance is what the relay already hands to whoever joins later, so a late joiner sees everyone's
companion as it is; the server needed no new code, only the new version. Following, sleeping and
cheering at level-ups cost no traffic at all.

A crowd stays cheap: up to three sprites each, frames set only when they change, names only with their
owner's nameplate (the nearest eight). **Settings -> Video -> Other players' companions: Hide** removes
them, their voices and their lights.

## Saves

`Account::companions` (`characters.account.json`): bond, name, colour and accessory by companion, a
defaulted field. A character keeps who is out in `appearance.style`, as before, with three defaulted
fields. A companion that was out before this update gets its record the first time the character is
played, with the name it had. Who has been met is the unlock list it always was (`cosmetics`).

## Art and sound

`companions/<id>.png` + `_glow.png`: 16x16 cells, 4 columns, for each of 4 colours the rows `idle`,
`move`, `happy`, `sleep`; `accessories.png`: 12x12 cells, one row each. `companions.json` holds the
head and neck anchor of every frame. `tools/artgen/companions_preview.py OUT.png` draws them all.
Sounds: `companion_chirp_small` / `_mid`, `companion_pet`, `companion_nose`, `companion_found`.

## Adding one

A row at the end of `COMPANIONS` in `companions_data.py`, a source (and a hint) in `cos_catalog.py`,
its stamps, colours and anchors in `redraw/companions_*.py`, a nap; then `generate.py`, `verify.py`.
Numbers are saved, sent and in outfit codes (at most 31): never reorder.

## Tests

Unit tests in `logic/companion` (following, errands, fights, sleep, bond levels, records, perks and
no double counting), `crates/protocol` (v19 bytes), `tests/save_compat.rs` (golden save with bonds).
Smoke stages: `companion-quest`, `companion-travel`, `companion-coop` (names, colours, a late
joiner), `companion-fetch`, `companion-pilot`, `companion-tab` (the menu tab with keys, gamepad, mouse). Dev tools: `companion` in the console
([DEVTOOLS.md](DEVTOOLS.md)); `--companion=wickling:Pip:2:bow:10` at launch
([DEVELOPMENT.md](DEVELOPMENT.md#launch-flags)).
