# Lamps of your own

*Wick's ledger has a page of lamps that were never on his round. "They don't want a lamplighter. They want somebody."*

Off the way, in nearly every zone with foes, stand dead lamp posts: 90 of them in 35 zones. Find one, put right why it went out, and build your own lamp there. It burns for
good. Friends and strangers see it, warm their hands at it and are counted. It gives no rest and no power: it says that you were here.

## The rules

1. **One post, one lamp.** A player builds one lamp in a zone, and may share any number of others'. In one's own world (alone, or as its founder) as many as there are posts.
2. **Up to four keepers share a lamp.** Whoever built it says how it looks; each of the others hangs one thing of their own on it. Who helped to mend the post is asked by
   itself, others the keepers ask when they stand beside it.
3. **Mended once is mended.** A character puts each post right once. In another world they may light the same post at once, by one press, as it was.
4. **It burns for good.** Dressing it anew is free, at any time. Only its builder and the world's founder take it down.
5. **No rest, no power, no currency.** The mending pays once for each post, two thirds of a bounty at the level of the zone. Everybody who did something about it, or is there when it is done, has the whole of it. Lighting, dressing and warming pay nothing.

## Why it went out

Six reasons, no two alike within a zone. A post tells its own on a plate (Up), and its state is seen on it from afar. A quarter of a minute to a minute each, one and a half at most ([times](#times)).

| | What one does | Alone | With friends |
|---|---|---|---|
| **Dry** | Carry the can that stands somewhere in the zone to the post. Hands full: no fighting, no dash. Each blow taken spills a third; whatever is left on arrival is enough | fight first, then carry; or run for it | one carries, the others keep the way clear |
| **Nested** | Knock. What lives in it comes out and minds. Beat it, or hold out for three quarters of a minute; what strays far from the nest has had enough, too. Then take the empty nest out | two foes of the zone | one more for every second player |
| **Crooked** | The professions' strike, eight blows; one in the middle counts for two | 10 to 20 s | everybody hits the same post: with two it is straight in half the time |
| **Choked** | A vine leads from the post through the zone to three knots. Follow it, cut them | a small climb, no two knots on one floor where it can be helped | share the knots out |
| **Shy** | It burns only in company. Sit down by it; it tells three lines about itself, and its light grows with them | twenty seconds; half of that with an instrument played | each one who sits adds their own |
| **Somebody's** | The plate is rubbed out. Three things lie about that were theirs. Look at them, then say whose lamp it was, out of five names | a riddle; a wrong name costs ten seconds | each looks at something else |

How far a post is mended belongs to the zone, so hands add up, and who comes late (or after a restart) finds it half done. Nothing can fail for good.

## Building it

The moment the post is mended it burns: with your last design, or a plain one. So it is yours before anybody else can put theirs there. Then the strip opens over the lamp, with
the real lamp as the picture: **Foot, Head, Light, Hung on it, Words**. What one chooses stands there at once: the lamp changes on everybody's screen; closing it is saving it. (Left and right: the row; up and down: the part. Wheel and clicks do the same.)
The camera comes up until all is twice as large, in whole pixels, and the lamp stands before its builder; each cell has a little picture of its part. Where there are others, the strip says how a lamp is shared.

**A blow closes the strip** and keeps everything, also words half typed; Up at the lamp goes on with it. (Foes don't spare a builder: then the strip would be a place to hide in.)

- **41 parts**: 10 feet, 12 heads, 8 lights, 11 things to hang. Every one fits every other. From the start: 3 feet, 3 heads, 3 lights, 2 to hang.
- **The rest by play**, each with a line saying how: one foot for the first lamp in each of the seven regions; heads and things to hang from professions (levels 10 to 20), quests, bosses,
  charts, the Dead Mile; lights for the 3rd, 6th, 12th, 20th and 35th lamp. Parts are never used up, sold or traded.
- **Words**: 40 characters, cleaned as in the guest book, or one of twelve ready-made lines (gamepad).

## What comes when

| | |
|---|---|
| 0:45 to 1:00 h | After *The Dimming* Wick shows his page: *Nobody's Round*. He marks the post in **Mossgate Walk**, next to town (crooked: the shortest). Mend, build, come back: some five minutes |
| From then on | Moths circle every dead post, so the eye finds it first; the world map marks the ones one has read, and one's own lamps |
| One's level | Always some: one to four in a zone, level 3 to 74 |
| 3, 10, 50 | A deed, *Somebody's Round*: two titles and a furnishing |

**Why one comes back.** New parts make old lamps worth a visit. The lamp keeps count of hands, and coming in one hears how many came since. Alone, the
people of the story pass by: one to three a day, the last of them by name. In a friend's world other lamps stand.

## Who keeps what

| | Kept by |
|---|---|
| How far a post is mended | the zone (`lamp/<post>`, a prop like a pulled lever); in a kept world for good |
| The lamps of a world: parts, words, keepers, since when, hands | the world's record on the server (`Core::lamps`) |
| Which posts I have mended, my parts, my lamps as I last dressed them | the character (`lamps`, one defaulted field; version 5) |

| Where | What happens |
|---|---|
| **Alone** | The character is the record. Every lamp one ever built, in whatever world, stands in one's own |
| **A hosted world** | The world keeps them, whoever is there. The founder's own lamps come along: entering a zone, they are put up at posts that are free |
| **A dedicated server** | The same. Nobody's lamps come along by themselves; lighting one that is in one's book is one press |
| **A server that keeps nothing** | No lamps are kept there; the post says so. What one mends still counts, and the lamp stands in one's own world |
| **Strangers** | They see it, warm their hands once a day, can be asked to share. They can't change it. The game has had no way to hide a stranger's words so far; now it has: "Hide their words" at each lamp (that player's, everywhere, also their name); whoever is muted in the music book has their words hidden here without that, and *Words on others' lamps: Shown / Hidden* in the settings. The founder can take a lamp down |
| **A full zone** | With every post taken one shares, or builds elsewhere. Mending is still possible for a lamp that gives way (below), and every lamp stands in one's own world |
| **A keeper who never comes back** | Their lamp goes on burning. Only if somebody *wants the post* and none of its keepers has been in the world for 60 days (7, if they all only ever looked in for a day), it may be taken over. The old keeper loses nothing: book and parts are theirs |

## Limits

- **Places**: found by the charts' finder (level ground one walks to with starting movement), at least four steps off every way from door to door, not behind or before a gate, on a ledge that comes and
  goes, in boss, trial or run rooms; four tiles of air over them. No chart leads to a post any more. Written down in `crates/sim/data/lamp_posts.txt` with numbers that never change; tests hold
  them against the levels and the real movement.
- **Shape**: no lamp is lower than the post one found. Three heads are known by their outline alone: the lighthouse (tall), the paper lantern (wide), the prism (crooked).
- **Light**: the glass is the brightest thing about a lamp, foot and head are darkened a little so that nothing is washed out. A pool of its colour lies on the ground and the wall, behind everybody: by that one
  knows a lamp from a screen away. At most the strength of a lit shrine's, behind foes, shots, marks and hazards, no red light and no green near thorns, 5 % flicker. At most four in a zone burn, out of the pool there is. Off with Lighting off. Lights go
  by name in the strip, so nobody needs to tell colours apart.
- **Wire** (protocol 33): `LampWork` to the zone; `Lamp` / `LampNow` / `LampNo` with the world; a zone's lamps in its welcome; `MyLamps` for the list.
- **Saves**: an older game reads past `lamps` and drops it: posts would have to be mended again there, and the lamps of one's own solo world be built anew. Coins, deeds, titles and the
  furnishing stay. A kept world's lamps are its server's.

## Code

Rules `crates/sim/src/lamps/` (`mod.rs` the posts, `work.rs` what is done about one, `book.rs` who keeps which), the zone's side `zone_sim/posts.rs`, the server's
`hub/lamps.rs`, messages `crates/protocol/src/lamps.rs`. The game: `logic/lamps/` (`mod.rs` the save, `parts.rs` what a lamp is made of), play `nodes/game/lamps.rs`, the strip
`lamp_strip.rs`, the picture `nodes/lamp_view.rs`.

**A new part**: behind the others in `parts.rs` and in `FEET` / `HEADS` / `HUNG` (`redraw/own_lamps.py`) or `GLASSES` (`own_lamps_art.py`), then `generate.py own_lamps_art`. A test compares the two.
**A level rebuilt**: `logic/lamps/place.rs` says how to find places for the posts that don't fit any more.

## Tests

- `cargo test -p coop-sim lamps posts`, `-p coop-protocol lamps`, `-p coop-server --test store lamps`, `-p coop-client --lib lamps`, `--test save_compat lamps`.
- Smoke: `lamps-solo` (all six reasons, paid once, another day), `lamps-coop` (shared, a late joiner, a killed server), `lamps-input` (keys, a gamepad, read aloud, the layout), perf scene `lamps-eight`.
- `--pilot --pilot-level=N --prof-bot --lamp-pilot` plays every post of a zone with a player's keys and blows, and says how long each took (below).
- Flags: `game/lamps_bot.rs`.

## Times

From standing before the post to the lamp burning, alone, a character as strong as the zone, every key pressed by the pilot (blows, falls and the climb back counted), in seconds:

| | Posts | Half of them within | The longest three |
|---|---|---|---|
| **Dry** | 15 | 14 | 50, 59, 85 |
| **Nested** | 15 | 19 | 49, 56, 129 |
| **Crooked** | 22 | 3 | 26, 34, 84 |
| **Choked** | 15 | 13 | 22, 23, 27 |
| **Shy** | 14 | 22 | 62, 63, 79 |
| **Somebody's** | 8 | 12 | 19, 23, 26 |

- The pilot knows the way and the name and never misses the strike: people need longer, most of all for *Crooked*, *Choked* and *Somebody's*. What the table shows is how much of the time is walking, waiting and fighting.
- The long ones are foes that come by, and falls: in Windbreak Gallery (129) the nest was empty after 45 and the rest was the climb back up.
- Two posts (Bell Deeps 3, Hollow Drop 3) were given up in one run and took 27 to 49 and 9 to 11 in others: the pilot fell and didn't find the way back up. Rafter Walk 1 has no time: each time the pilot fell out of
  the zone's exit below it. That it can be reached is what the tests of the places say.
- Before this was measured, *Dry* wanted a whole can (up to 186, three not done in 240), and what belonged to four posts lay at another post or in the air, where one could hardly take it.
