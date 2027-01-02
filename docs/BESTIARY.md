# The bestiary

A book of everybody one can fight: 97 pages, for every foe, rare foe, mini-boss and boss, and one for Old Fathom. It is the
compendium's page **Bestiary** (character menu -> Compendium). What a page says grows with meeting and beating its foe, for the
whole account.

## For players

- **The list**: region by region, with how many of each are beaten. Three buttons over it choose the region, the kind (foes, rare foes,
  mini-bosses, bosses) and the order (by place, by name, most beaten, nearly there); with Ctrl or the ability key they go back. Beside it
  whoever is pointed at stands on a small stage.
- **An open page**: a large stage on the left, in the light and on the floor of the foe's own region, and what is known of it on the right.
  The buttons under the stage go through its moves (a click on the stage, too); *Read* chooses between About, Blows, Spoils and Habits (pressed again,
  it goes on where the text is longer than the box); *Pages*, or the keys that change tabs, turn the page.
- **Steps**:

| Step | Foe | Rare foe | Mini-boss, boss | Old Fathom | What the page has from then on |
| --- | --- | --- | --- | --- | --- |
| Rumour | | | | | its shape and a line of hearsay; no name, and of a boss no shape either |
| Seen | in sight once | in sight, open | in sight, awake | in a fight once | name, what it is, where it lives, its first blow |
| Beaten | 1 | 1 | 1 | 1 | every blow: what gives it away and what to do; what it drops |
| Well known | 8 | 2 | 3 | 2 | habits and hide, the odds of every drop |
| Mastered | 30 | 4 | 6 | 4 | its numbers and a last word in the margin |

- **Everybody of a region beaten once** is a milestone, paid once per account: four titles (*Reader of Moss*, *the Soot-Fingered*, *Friend of Shrimps*, *Dust to Meet You*) and
  three dyes (*Heart of Geode*, *Ray-Wing*, *Splicer's Red*). No coins, nothing that makes stronger. The Lowest Landing pays nothing: one goes there by
  appointment.
- **What felled one** stands under "You fell" (or "DOWN"): "Felled by: Stonehorn, Charge. Stand in front of a wall, and then don't. ..."
  The rule: the blow and its answer only if the foe's page shows them at that moment (Seen: its first blow, Beaten: all); else only
  who it was, and nothing of somebody never seen. Whoever ran into a foe reads "Touching it is enough: keep a step away." A shot that could be two of its blows, and an afterlit boss
  have no blow named. It stays 2 s and 0.06 s for each letter, also back on one's feet, unless a duel, a boss or a window wants the place (`logic/bestiary/felled.rs`).
- When a page grows the feed says so in one quiet line. Nothing pops up.

## Where things are

| What | Where |
| --- | --- |
| Texts | `crates/client/data/bestiary.json` |
| Steps, filters, homes | `crates/client/src/logic/bestiary/mod.rs` |
| What a chapter says | `logic/bestiary/page.rs` |
| Drops | `logic/bestiary/drops.rs`: read from `balance.json`, `cosmetics.json`, `furnishings.json`, `logic/{minis,named,giant}.rs` |
| A foe going through its moves | `crates/sim/src/enemy_ai/show.rs` |
| The stage | `crates/client/src/nodes/bestiary_stage.rs` |
| List, page, whom one meets | `crates/client/src/nodes/game/bestiary.rs`, laid out by `station.rs` |

**The stage shows what play shows.** `Show` poses a real `EnemyBrain` (state, attack, phase, time left) and asks the functions that every
foe in a zone is drawn by (`EnemyBrain::sprite_anim`, `pose::clip`) for row and frames. Wind-ups last as long as in a usual world
(`show::windup_secs`, for bosses the same functions their brains use), with the rim and the mark of play. So a changed wind-up or sheet changes the page with it.

**Nothing that can be looked up is written by hand**: regions are checked against the zones, homes come from them; drops, odds, hide, statuses and health come from
the tables. The texts only have what no table knows.

## Saves

`Compendium::foes_met` (kinds seen and not beaten yet) and `Compendium::others` (wins over Old Fathom and what comes out of its beard, which are on none
of the lists that milestones count) are new, defaulted fields within account version 1; all other counts are the ones that were there (`kills`, `minis`, `rares`), so
an old account opens a book that is well filled. What a character has been through fills in the rest (`Account::read_up`). An older game leaves the two
fields out when it saves: whoever was only seen is seen again, Old Fathom's wins come back from the character. It throws out titles and dyes it has never
heard of, but keeps the note that their milestone was reached, and they are back with the next newer game (`Account::regrant`). No message of the protocol is new.

## A new foe

**In two lines**: a foe of a region that is there is an entry in `crates/client/data/bestiary.json`, and no code.
A new region is one more `Region` (its name and biome, in `ALL` and `PAID`), its name in `Metric::name` and a milestone `book_<region>` with a title or dye in `logic/compendium.rs`, and its biome in `bestiary_stage.rs`.

1. Give it an entry in `data/bestiary.json`, where its region's others are: `key`, `region`, `rumour` (rare foes and mini-bosses have theirs in `enemies.json` and
   `logic/minis.rs`), `text`, `margin`, if it has a trick `knack`, and for every attack `name`, `tell` (what one sees), `answer` (what one does).
   `every_foe_has_a_page` and `every_blow_is_told_of` fail until it is there.
2. A new archetype needs its attacks in `show::attacks`, its wind-ups in `windup_secs` and, if it isn't wind-up, blow, pause, its own line in `Show::script`.
3. Anything new it drops goes through the tables that `drops.rs` reads; `every_drop_shown_is_real` rolls 1,500 wins for every foe and compares.

**Further forms** of a foe (a harder rematch, say) go on the page of the first: `"forms": [{"key": "<kind>", "name": "...", "text": "..."}]`. Each is one more
scene on its stage, and a foe of `enemies.json` that is somebody's form needs no page of its own. Old Fathom's knots are forms.

The voice of the texts: dry and kind, one or two short sentences, no numbers (they change), nothing twice.
