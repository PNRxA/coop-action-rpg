# The Eaves (act 7)

The design of the seventh biome and act: the one place its names, ids and numbers are fixed. How each part works in
detail is in the document of its system ([LEVELS.md](LEVELS.md), [GAMEPLAY.md](GAMEPLAY.md), [QUESTS.md](QUESTS.md), ...).

## The idea

The Underways hang ([PLUMBLESS.md](PLUMBLESS.md)). So they hang *from* something. Up the long rope, past everything, is a
loft: beams as wide as streets, furniture under sheets the size of hills, dust, and daylight in the cracks between the
boards. Somebody hung a night-light up here once, with a whole small world in it, and pinned a note beside it, and went.

The loft has a caretaker. It was told to put away what nobody uses. For years no light came up from below, then in one evening
the lights went home and the floor began to shine; so it has found something that isn't put away. Lanternrest wakes to
grey dust on every lamp and a dark at noon that comes on in strips: something is drawing a sheet over the world. You climb up to say
that it is still in use.

**Look.** Walnut timber, planks and end grain; dust-grey linen over big soft shapes; behind them the slope of a roof with slits of
butter-yellow daylight, each a clean slanting shaft with dust turning in it. Below, through the floorboards, small warm lights.
**Sound.** An old house: a toy piano, a slow bowed saw, brushed cloth, a clock that has stopped, wood that creaks when it cools.
**Tone.** As the rest of the game: dry, kind, a little sad.

| | Colour family (`tools/artgen/redraw/eaves_kit.py`) |
| --- | --- |
| Air / backdrop | grey-mauve gloom, paler and warmer towards the slits; the slits butter yellow |
| Rock | walnut: plum-brown beams with long grain, boards, round end grain where a beam is cut |
| Lit edge | settled dust, pale oat grey, soft and uneven (it lies on things, it isn't a crust) |
| Cloth | linen, ecru to mauve-grey |
| Accent | hyacinth-blue ticking stripe and thread, small; bone buttons |

Never: green or teal, cyan, night blue stone, orange fire or brick (Cinderworks), salt cream crust (Slackwater).

## The mechanic: daylight on dust

Up here dust is so thick that **light can hold you**. Where a light falls, dust gathers into **motes**: a ledge to stand on, as
firm as a plank (one-way: jump up through it). Where no light falls it is only dust, and drawn as a faint dotted line. Three kinds of light (`crates/sim/src/daylight.rs`):

| | What it does | Zone text |
| --- | --- | --- |
| **shaft** | daylight through a slit: always there, or open and shut by the shared clock | `shaft <w> <h> [period] [phase] [on]` |
| **sweeping shaft** | walks to the side and back with the clock, resting at both ends; one walks with it | `shaft <w> <h> sweep <dx> <period> [phase]` |
| **wakelamp** | a cold lamp that lights when a spark comes near it: every player is one. It burns while anybody is beside it, and for some seconds after | `wakelamp <dx> <dy> <w> <h> [burn]` |

- `dust` is a cell of ledge (surface on the cell's top). It bears whoever stands on it while any light covers it.
- Shafts are functions of the shared clock, as tides and hollows are: nothing is sent. Whether a **wakelamp** still burns is memory, and the
  zone keeps it: it tells each change as the lamp's prop state, so players, foes and whoever comes later agree ([SIMULATION.md](SIMULATION.md)). No new
  message. A player who is down keeps a lamp burning too. If a friend at a lamp leaves, it burns on for its whole time.
- **Alone** a lamp is a run: touch it, cross, be over before it goes out. **With friends** one stays at the lamp and it never goes out, then the
  first over lights the next one and calls the last across. Nothing needs two players; everything is easier with two.
- **Reading it**: a light is a clear-edged slanting beam with motes turning in it; ledges in it are thick, bright on top and
  casting a soft shade; without light a dotted outline stays. 1.6 s before a light goes the ledges crumble at the
  edges and shed dust, and a creak sounds (caption: *the light is going*). Shape first, never colour alone, no flash.
  A cap puts the light out at once, but its ledges still crumble for 0.8 s first: nothing one sees as firm ever fails to bear.
- Falling never kills: there are nets, sheets and floors below every span, and a way back up without waiting for more than one cycle.
- Foes don't stand on dust, except those that are dust. Shots go through it.
- A burn is 8 s unless the level says otherwise (4 to 15). Rules, limits and how to write one: [LEVELS.md](LEVELS.md), "Designing with daylight".
- Design rules: from the lamp to safe ground on the far side in 65 % of its burn at an ordinary run (a test walks each); a shaft is open for at least 5 s, a
  sweeping one moves at 44 px/s at most (a run is 120); a rise between dust ledges is 3 tiles at most, a gap 4.

## Zones

| Id | Name | Level | What |
| --- | --- | --- | --- |
| `long_rope` | The Long Rope | 67 | from the Great Balance's far door (opens once the Counterpoise is down), up. Teaches: a still shaft with dust stairs over a safe floor; one that opens and shuts; a wakelamp and a short run. Dustkins, dousers. A shrine if the walk needs one. |
| `the_landing` | The Landing | 68 | the rest stop: waypoint, shrine, camp-fire, Nan Tallow. No fights. |
| `covered_rooms` | The Covered Rooms | 69 | long rooms of sheeted furniture as hills and caves; swathes that look like more of it, dustkins, pincushions. Whisk hides here. |
| `rafter_walk` | The Rafter Walk | 70 | beams over a great drop, sweeping shafts between; castors on the beams, dousers at the lamps, nets below. Secret wall to the Lumber Room. |
| `lumber_room` | The Lumber Room | 71 | optional, secret: what was put away first. The Tallboy, two chests. |
| `clock_case` | The Clock Case | 72 | up the inside of a stopped clock (it says nine), weights and a pendulum for ledges, then two room-gated halls of works. Quarterjacks and everything else. A shrine before the boss. |
| `last_shutter` | The Last Shutter | 74 | the boss's arena: the Caretaker. |

Biome key **`eaves`** (`Biome::Eaves`, tileset `eaves_tiles`, backdrops `eaves_bg_far|mid|near`, `fog_eaves`, `gate_eaves`, `signpost_eaves`,
`waypoint_eaves`, map plate, door surround). On the world map it lies over the west, above the Cinderworks (y -250 to -120).

## Foes

Feet anchor, size = hurtbox. All regular kinds: no `respawn`. Every wind-up at least 0.45 s with a row of its own, held on its last frame.

| Id | Key | Name | Archetype | Size | What it teaches |
| --- | --- | --- | --- | --- | --- |
| 34 | `dustkin` | Dustkin | `drifter` | 20x18 | **Hit it when it is thick.** A ball of fluff that drifts along the floor. Loose, a blow goes half through it (40 %). To strike it gathers itself (thick, dark, eyes) and rolls (**Tumble**): from the gathering until it has shaken loose again it takes everything. In a light it is always thick. |
| 35 | `douser` | Douser | `douser` | 18x26 | **Puts out lamps nobody minds.** A candle-snuffer on two thin legs. Goes for a burning wakelamp with nobody beside it and caps it (**Cap**, a ring round the lamp for 1.2 s): the lamp stays out until it is off again (6 s, or one blow). With no lamp to go for it hops at players and drops its cone over a marked spot (**Drop**). After either it is stuck for a moment. |
| 36 | `swathe` | Swathe | `shroud` | 26x40 | **Looks like furniture.** Stands under its sheet until somebody is within 70 px or strikes it; the sheet breathes, once in a while. Then it billows up (**Billow**) and comes down wide: walk out, or dash behind it. Then it lies flat and open. |
| 37 | `castor` | Castor | `rebounder` | 30x26 | **Comes back.** A footstool on wheels. Charges (**Run**), bounces off walls and beam ends, comes back a little slower, twice; then it tips over with its wheels in the air. Jump it, or down-slash it to tip it early. |
| 38 | `pincushion` | Pincushion | `bristler` | 24x22 | **Punishes hammering away.** Two blows within a second and it swells (0.6 s), then all its pins fly (**Pins**, a fan of eight that comes down again: a step back is under the lowest, further out they rain down one by one). Hit once or twice, step back, come in while it is bare (2.5 s, extra damage). Left alone it waddles up and jabs (**Jab**). |
| 39 | `quarterjack` | Quarterjack | `chimer` | 22x38 | **Keeps time.** A clock's iron bellman. All of them strike together on the shared clock, every 4 s: arms up for the last 0.9 s, then a hammer blow and a ring of sound along the floor (**Strike**). Between strokes they march and shove (**Shoulder**). Learn the beat and the whole hall is safe at once. |
| 69 | `tallboy` | The Tallboy | mini | 40x56 | the Lumber Room's mini-boss, see below |
| 106 | `caretaker` | The Caretaker | `boss`, style `keeper` | 48x92 | the act's boss |

(Ids of attacks and projectiles: [Numbers](#numbers).)

### The Caretaker

Four times your height and narrow: a clothes-horse of dark wood under grey linen, an apron with a hundred keys, a long pole with a cone
at its end in one hand, a broom in the other. Its face is a fold in the cloth until the sheet comes off; behind it, in its
ribs, somebody left a night-light burning. It is not angry. It is tidying up. The arena is the room under the last shutter: 44 tiles, three
wakelamps on the floor (left, middle, right), each with a pool of light 9 tiles wide and two dust ledges in it.

- **Sweep**: the broom drawn back along the floor, then a long low sweep in front with a roll of dust running on. Jump it, or be on a ledge.
- **Beat**: the broom held up high over a marked spot, then down: waves both ways.
- **Cap**: reaches out with the pole and puts the cone on a lamp (a ring round it first). That lamp stays dark until somebody has struck the cone off (three blows) or 14 s.
- **Cover**, the biome's mechanic: it takes the great sheet by two corners and holds it up (2.6 s); then it falls over the whole room, and there is no
  jumping it. Whoever stands in the light of a burning lamp is spared. One lamp is always left uncapped, and as the sheet goes up it lets go of any cap that would keep somebody from getting to a lamp in time. Afterwards it stands tangled in its own sheet, the
  night-light showing: open for 4 s, extra damage.
- Phase 2: **Shake** (mothballs shaken out of a cloth, one player after another; can be struck back) and **Turn Out** (dustkins and a douser come out of the wainscot).
  Two caps at a time.
- Phase 3: the sheet comes off for good: a bare frame with a light in it, quick. **Spring Clean**: runs the whole room behind its broom and back, low enough to jump, out of
  reach on the ledges. Cover comes with less warning (2.0 s).

Goals: solo typical gear 2 to 6 attempts and a winning fight of 4 to 5.5 minutes; forged gear over 2 minutes; as fair for 3 and 8.

## Mini-bosses and rare foes ([MINIBOSSES.md](MINIBOSSES.md))

| Id | Key | Name | Zone | Only its own |
| --- | --- | --- | --- | --- |
| 70 | `bellpull` | Old Bellpull | `long_rope` | a tassel the size of a calf on the end of a rope: pull it down three times (down-slash or blow while it hangs low) and the bell far up answers: it is stunned by its own ringing |
| 71 | `wingchair` | The Good Chair | `covered_rooms` | nobody was allowed to sit in it: it scoops whoever stands in front of it onto its seat and shuts its wings; three blows from inside or from friends free them; blows from behind ring on its frame |
| 72 | `housemartlet` | The Lodger | `rafter_walk` | a big untidy bird that nests in the rafters; each time it is struck out of the air it drops something it took: a nest of its own things that must be broken or it mends itself |
| 69 | `tallboy` | The Tallboy | `lumber_room` | a chest of drawers; pulls out one drawer after another: each open drawer is a step to stand on and its soft place, the top one empties itself on the floor |
| 73 | `halfpast` | Half-Past | `clock_case` | a pendulum with a face; it swings wall to wall on the beat and is only slow at the ends: strike it there; it never stops, but every blow on the beat shortens its swing |

Rare: 98 `silverfish` Silverfish (*flee*), 99 `buttonjar` Button Jar (*hide*), 105 `dinnergong` Dinner Gong (*call*).

## Sheets

`tools/artgen/redraw/eaves_foes*.py` on the ramps of `eaves_kit.py`; cells, rows and speeds in `tools/artgen/layout.json`, so in `enemies.json` under
`assets/enemies`. Everything faces right; `~` marks a row that loops, the number is its frames. A `*windup` row, `swell` and `raise` play once and hold their last frame.
The glow overlay is exactly the three daylight tones (`eaves_foes_kit.GLOWING`).

| Sheet | Cell | Feet | Rows |
| --- | --- | --- | --- |
| `dustkin` | 40x40 | (20, 39) | `idle` 8~ `idle_look` 8 `walk` 8~ `windup` 7 `roll` 4~ `recover` 6 `settle` 3 `notice` 4 `death` 10 `idle_thick` 8~ `walk_thick` 8~ `flinch` 3 |
| `douser` | 48x48 | (24, 47) | `idle` 8~ `idle_look` 9 `turn` 4 `walk` 8~ `windup` 7 `drop` 3 `stuck` 8~ `stuck_hit` 2 `rise` 3 `cap_windup` 7 `capping` 8~ `recover` 8~ `notice` 4 `settle` 3 `flinch` 3 `death` 11 |
| `swathe` | 96x64 | (48, 63) | `hidden` 10~ `hidden_look` 8 `rise` 5 `walk` 8~ `windup` 7 `billow` 3 `flat` 8~ `flat_hit` 2 `settle` 3 `flinch` 3 `death` 11 `lift` 3 `turn` 4 |
| `castor` | 56x48 | (28, 47) | `idle` 8~ `idle_look` 9 `turn` 4 `walk` 8~ `windup` 7 `run` 4~ `bounce` 5 `tipped` 8~ `tipped_hit` 2 `shake` 5 `notice` 4 `settle` 3 `flinch` 3 `death` 9 |
| `pincushion` | 56x48 | (27, 47) | `idle` 8~ `idle_look` 9 `turn` 4 `walk` 8~ `windup` 7 `jab` 5 `swell` 7 `pins` 5 `bare` 8~ `bare_hit` 2 `recover` 5 `notice` 4 `settle` 3 `flinch` 3 `death` 11 |
| `quarterjack` | 80x72 | (36, 71) | `idle` 8~ `idle_look` 9 `turn` 4 `walk` 8~ `raise` 7 `strike` 6 `shove_windup` 7 `shove` 5 `recover` 8~ `recover_hit` 2 `rise` 3 `notice` 4 `settle` 3 `flinch` 3 `death` 12 |
| `caretaker` | 192x176 | (96, 175) | packed in 8 columns (`col`). Per phase (none, `_2`, `_3`): `idle` 4~ `walk` 6~ `sweep_windup` 3 `sweep` 4 `beat_windup` 3 `beat` 3 `cap_windup` 3 `cap` 3 `cover_windup` 3 `cover` 3 `tangled` 4~ `hurt` 2. Phases 2 and 3: `shake_windup` 3 `shake` 3 `turnout_windup` 3 `turnout` 3. Phase 3: `clean_windup_3` 3 `clean_3` 4~. Once: `rest` 4~ `roar` 4 `unveil` 4 `death` 8 |

- **Dustkin**: `idle` / `walk` are the loose look (pale, asleep), `idle_thick` / `walk_thick` the same in a light (dark, eyes). `windup` gathers, `recover` shakes it loose again.
- **Douser**: `windup` then `drop` (0 leap, 1 fall: hold it, 2 landed), then `stuck`. `cap_windup` holds the cone out, `capping` sits on the lamp while its ring closes; tired after either: `recover`.
- **Swathe**: `hidden` is an armchair under its sheet and breathes once in its three seconds. `billow`: 0 falling, 1 down (as wide as it gets, 90 px, 36 high), 2 settling; `flat` is the opening.
- **Castor**: `bounce`: 0 against the wall, 1 thrown back, 2 landed; the engine turns it round between 0 and 1. **Quarterjack**: the hammer is on the floor from frame 1 of `strike`.
- **Pincushion**: `pins` 0 is the moment they leave; `bare` is the opening, `recover` grows new ones.
- **Caretaker**: whole; `_2` the sheet torn and off one shoulder; `_3` a bare frame. Broom down on the boards from frame 1 of `sweep` and `beat`, cone on the lamp from frame 1 of `cap`; in `cover_windup`'s
  held frame its hands are at (32, 23) and (164, 21), where the great sheet is held; `cover` lets go in frame 0. `clean` is about 60 px high. `unveil` starts in the look of phase 2 and ends in that of phase 3.
  In `death` it folds itself up and puts the night-light down: the light still burns at the end, lying low at (136, 163).
- What the six do between the blows (`idle_look`, `turn`, `notice`, `settle`, `flinch`, struck while open `<row>_hit`) is the same as everywhere
  ([ASSETS.md](ASSETS.md), "Life between the blows"). A Dustkin has no `turn`: it is round. The Swathe gets up from its opening by `lift`, because `rise` is its coming out of hiding.
  Their ends: the Dustkin sneezes and is a little fluff with a button on it; the Douser's cone comes down over it and rocks itself still; the Swathe's sheet stands a moment with nobody
  under it; the Castor loses a wheel and does the splits; the Pincushion's pins leave it one by one; the Quarterjack runs down and its key falls out.
- `meta.points` of the Caretaker (sheet pixels in the row's last frame, the one a wind-up holds): `light_tangled`, `light_tangled_2` and `light_<row>_3` for every row of phase 3, the night-light (its weak spot; in the other
  rows of phases 1 and 2 it can't be seen); `cone_cap*`, `cone_cap_windup*`, the middle of the cone's rim.

| Effect | For | Cell | Anchor | Rows |
| --- | --- | --- | --- | --- |
| `douser_mark` | the mark under a Douser's Drop, on the floor | 40x16 | (20, 10) | `warn` 4 |
| `pincushion_pin` | projectile 73 `pin`, point to the right | 24x16 | (12, 8) | `fly` 4~ |
| `quarterjack_ring` | projectile 72 `chime_ring` (ground) | 32x24 | (16, 23) | `roll` 4~ |
| `caretaker_mothball` | projectile 74 `mothball` | 24x24 | (12, 12) | `fly` 4~ `burst` 4 |
| `caretaker_dust` | projectile 75 `dust_roll` (ground) | 40x24 | (20, 23) | `roll` 4~ |
| `caretaker_wave` | projectile 76 `beat_wave` (ground) | 32x24 | (16, 23) | `roll` 4~ |
| `caretaker_cap` | the ring round a lamp about to be capped, by a Douser or the Caretaker: stretch `warn` over the wind-up | 64x64 | (32, 32) | `warn` 6 |
| `caretaker_cone` | the cone left on a lamp until it is struck off; anchored at the middle of its rim | 40x40 | (20, 39) | `sit` 4~ `knock` 2 `off` 4 |
| `caretaker_sheet` | the great sheet, see below | 64x48 | (0, 32) | `edge` 4~ `body` 4~ `top` 4~ `lie` 4~ `lift` 4 |

**The great sheet** is cloth in pieces that repeat every 64 px sideways and stand on each other every 48 px, all at the same frame: `edge` its lower front
(bright hem with weights; the hem swings between y 24 and 40), `body` any number of rows above it, `top` where it is held, all opaque. Lay eleven across and move them down;
what is above the hem is hidden, so draw it behind the players in the light and clip the lamps' pools out, or thin it with `modulate`. `lie` is the sheet on the floor (floor line = the
cell's lower edge), `lift` the same being drawn away.

## People

- **Nan Tallow** (`nan`). The first lamp there ever was in the Underways, a stub of candle in a tin holder grown into a small round old woman with a
  flame that bends when she laughs. When she went out she didn't sink: she was lighter than the rest, and went *up*. Minds the landing light. Calls everybody "dear" once and by
  their name after. In the Landing. The carters of the Dead Mile ([LAMP_CART.md](LAMP_CART.md)) took their name from her; she hears of Hob from whoever has brought Patience home once.
- **Whisk** (`whisk`), one of the Caretaker's own hand-brushes, knee-high, which began to wonder what was under the dust. Speaks in lists. It/its. Found in the Covered Rooms
  under a sheet of its own, then in the Landing, for one talk by the gate of the Last Shutter, at the end in Lanternrest, sweeping.
- **The Caretaker** never says a word: what it does and wants to know, Whisk tells.

## Main line (act 7, orders 38 to 44)

1. `dust_on_the_lamps` (Wick: dust on every lamp, noon goes dark in strips; Bran's pin knocks three times, and Edda never knocks three. Edda: the main line hums from the *top*. Up the Long Rope.)
2. `the_landing` (Nan Tallow; light the beacon)
3. `swept_under` (the Covered Rooms: find Whisk)
4. `lights_out` (dousers: four of their cones for Nan's landing light; light three lamps on the Rafter Walk)
5. `nine_oclock` (home: Bran's three knocks are a hammer putting in a nail; Tamsin's oldest map has a pinhole at the top and half a line of writing: *night-light, do not*; Wick: read the rest to it)
6. `the_caretaker` (the Clock Case, the Last Shutter)
7. `still_in_use` (Whisk dusts the note: *Night-light. Do not put away. Still in use.* The Caretaker reads it, twice, and writes a line in its own book: *leave the landing light on*. Home with Whisk; Wick. Title **Nightlight**. The shutter stays open, a hand's breadth or two as you say, and now and then a stripe of morning walks across Lanternrest, for whoever has opened it: every ten minutes, `nodes/morning.rs`.)

Sides: `spring_cleaning` (Nan, combat with swathes), `odd_buttons` (Whisk, Scrounging; companion Tuffet), `the_lumber_room` (Nan; the secret room and the Tallboy, once the others are done; title),
`beeswax` (Fen, Foraging), `good_timber` (Nell, Delving), `on_the_stroke` (Hask, quarterjacks, optional co-op).

## Decisions

- Nothing before act 7 changes: darker worlds and Old Fathom still open with the end of act six (`STORY_ENDS`, `GATE_BOSS` stay).
- The door out of the Great Balance is `gate clear` in the *right* wall on the floor row, so that no stored id moves (it becomes `gate1`).
- The loot cap follows the last boss's zone, so drops go on past level 66.

## Numbers

| What | Ids |
| --- | --- |
| Attacks | 69 Tumble, 70 Cap, 71 Drop (`Snuff` in the code: a Drop there is already), 72 Billow, 73 Run, 74 Pins, 75 Jab, 76 Strike, 77 Shoulder; the Caretaker's 78 Sweep (`Broom`), 79 Beat, 90 Shake, 91 TurnOut, 92 SpringClean, 93 Reach (its Cap), 94 Cover |
| Projectiles | 72 `chime_ring` (ground), 73 `pin`, 74 `mothball` (lobbed), 75 `dust_roll` (ground), 76 `beat_wave` (ground); the mini-bosses' 77 `bellpull_dust`, 78 `wingchair_wave`, 79 `housemartlet_loot`, 80 `housemartlet_nest` (stands still, harmless, there to be struck), 81 `tallboy_sock`, 82 `tallboy_wave`, 83 `tallboy_heap`, 84 `halfpast_hand` |
| Trophies (drops) | 991 Dust Skein, 992 Douser's Cone, 993 Linen Hem, 994 Castor Wheel, 995 Bent Pins, 996 Jack's Hammer, 997 Tallboy Handle, 998 Caretaker's Key |
| Gathered (node tier 10, level 50) | 1006 Heartwood (`heartwood_beam`), 1020 Beeswort (`beeswort`), 1038 Bone Button (`button_tin`), fish 1043 Rafter Bream and 1044 Dustfin (`rain_bath`) |
| Refined | 1114 Waxed Heartwood |
| Meals, tonic, bomb | 1215 Bream in Paper, 1216 Dustfin Toast, feast 1226 The Long Breakfast; tonic 1305 Beeswax Cordial; bomb 1327 Pin Bomb |
| Notes | 1362 Daybright Arms, 1363 The Long Breakfast |
| Tier VII **Daybright**: melee | 1481-1488 (short blade, long blade, maul, pike, dagger, hatchet, staff, scythe) |
| ranged, magic | 1489 bow, 1490 arbalest, 1491 sling; 1492 wisplamp, 1493 spindle, 1494 censer; looks 95-100 |
| armour | 1551 hood, 1552 coat, 1553 leggings, 1554 cloak |
| Relics (item = 700 + num) | 60 Wake Taper (more damage while standing in a light; how long a lamp burns is the zone's, the same for all), 61 Dust Cloth (foes' statuses wear off in half the time), 62 Pin Cushion (thorns), 63 Bellman's Beat (more damage on the quarterjacks' beat), 64 Landing Light (aura of Defence, better revives), 65 Night-Light (boss: shells, mending, damage in a light); mini-bosses' 66 and up, their gear 1617 and up |
| Companions | 24 `tuffet` Tuffet (a footstool that follows; Whisk's `odd_buttons`), 25 `nightlight` Glim (a night-light on two feet; boss) |
| Looks | set `housekeeper`: headgear 58, top 57, bottom 36, cape 41, hip 21; set `caretaker` (boss): headgear 59, top 58, cape 42, face_acc 21 (`redraw/doll_eaves.py`; Daybright's armour shows the housekeeper's: 58, 57, 36, 41) |
| Story dye | `first_morning` First Morning, rgb 255 206 150, from `still_in_use`: the warm light of the stripe, not the butter of Tallowlight |
| Icons | materials `mat_dust_skein mat_dousers_cone mat_linen_hem mat_castor_wheel mat_bent_pins mat_jacks_hammer mat_tallboy_handle mat_caretakers_key ore_heartwood herb_beeswort mat_bone_button fish_rafter_bream fish_dustfin bar_heartwood`; `meal_bream_paper meal_dustfin_toast feast_long_breakfast tonic_beeswax bomb_pin`; `gear_daybright_{shortblade,longblade,maul,pike,dagger,hatchet,staff,scythe,bow,arbalest,sling,wisplamp,spindle,censer,hood,coat,leggings,cloak}` (all by name: the bows and focuses too need an `icon`, there is no `weapon_95`); `relic_{wake_taper,dust_cloth,pin_cushion,bellmans_beat,landing_light,night_light,frayed_tassel,borrowed_teaspoon}`; `gear_mini_{wingchair,tallboy,halfpast}` |
| Furnishings | 98 `sheeted_chair`, 99 `landing_light`; the boss's trophy 6, compendium trophy 36 |
| Titles | `nightlight` Nightlight (story), `kept_in_use` Still In Use (`the_lumber_room`), `back_up_again` (deed) |
| Dyes | `first_morning` First Morning (story), `ticking_blue` Ticking Blue (deed) |
| Deeds | 34 `all_eaves`, 35 `last_of_light`, 61 `caretaker`, 76 `hats_off`, 141 `minding_it` |
| Trial | kind 3, letter `b`, room `borrowed_light`: **Borrowed Light** ([TRIALS.md](TRIALS.md)) |
| Sounds (events) | `light_on light_going lamp_wake lamp_out lamp_cap`; `dustkin_gather dustkin_roll dustkin_death douser_step douser_cap douser_drop douser_death swathe_breath swathe_billow swathe_fall swathe_death castor_run castor_bounce castor_tip castor_death pincushion_swell pincushion_pins pincushion_death quarterjack_raise quarterjack_strike quarterjack_death`; `keeper_wake keeper_sweep keeper_beat keeper_cap keeper_sheet_up keeper_sheet_fall keeper_shake keeper_clean keeper_unveil keeper_death`; `ambience_eaves footstep_wood`; mini-bosses' `<key>_wake`, `<key>_own`, `bellpull_rung housemartlet_drop halfpast_tock`, rare foes' `<key>_idle`, `mini_eaves_swing/_fall`, `rare_eaves_act/_fall` (moments: `when` in the SFX manifest) |
| Music | `exploration_eaves`, `boss_caretaker` |

Skills and Combat stop at 50 as before. Zones run to 74, drops to item level 76; Daybright is worn at Combat 50 and made at item level 66.

## Limits of tests that moved with it

- Forged gear above level 66: hits to live x2.65 instead of 2.6; a tier more than twenty levels outgrown: kills x1.1 instead of 1.2.
- The deeds' coins 9,000 instead of 8,200 (seven acts instead of six); the main chain up to 50 instead of 40 (it is 44).
- A tonic may cost a quarter of a kill above level 66 instead of 0.3: its price stops at the skill cap, what foes carry doesn't.

## Looked at on foot

Real keys, steered by what the log and pictures said, damage on, in a window at the real clock. The character was the finished one of
`tests/fixtures/characters/v0.4.1-finished.json` (everything Epic and +10; for the last four zones its skills were at 20): right for ways and signs, too
strong to judge a fight. Most sections were entered by `goto`, the Clock Case and the Covered Rooms in two parts each.

| | Seen |
| --- | --- |
| The far door | Open for whoever has beaten the Counterpoise before, as every door behind a boss: one runs past it in 7 s. In a party each sees it as their own story has it |
| The Long Rope | Sign, light and tip come at the right moment for each of the three kinds. A fall: 4 s and the wait for the light (at the shaft), 5 to 10 s (at the lamps) |
| The Landing | 7 s from the door to Nan. No fights, nothing to miss |
| The Covered Rooms | About 2.5 minutes. The first lamp burns 13 s, which is enough at a run. A fall costs a few seconds |
| The Rafter Walk | The walking light: 12 s over, up to 19 s of waiting for it. Each lamp span takes 2 of its 8 s. A fall into the net 12 s, to the very bottom 18 s and its foes |
| The Lumber Room | Up by the light in 50 s with two falls, out at the top without trouble. The Tallboy wasn't fought |
| The Clock Case | 1.5 minutes of climbing, 1.5 of fighting. The light that goes to and fro is the hardest piece of the region: a slip there costs 14 tiles and the wait for it |
| Half-Past | Five blows on the turn, 42 s: it stands. (Before, hardly one in two minutes counted: [`testing::TODAY`](../crates/sim/src/testing.rs)) |
| The Caretaker | Red teeth on the floor everywhere but in a light, arrows over the cold lamps, the sheet arches over whoever is in one. Numbers: [GAMEPLAY.md](GAMEPLAY.md#the-caretaker) |
| Borrowed Light | Two games, each its part, all four locks in 1:47 with the foes taken away; the first lock also with them |

What came of it is a rule each in [LEVELS.md](LEVELS.md), "Designing with daylight": nobody lives at an edge that timed light leads to, and no castor on the shore it ends at.

**Over a bad connection** (`scripts/feel.sh dust --net="150 30 3"`; 80, 150 and 250 ms each way with jitter and loss, four clients, a minute each): nobody fell
through a ledge they saw, in 24 falls that came as the light went. What bears a player and what they see is one number on their own screen. Two
screens turn a lamp's light on and off as far apart as the way is long (0.12, 0.20, 0.31 s at the 95th percentile), so a friend may be
shown on a ledge that is gone here, for up to about half a second (80 ms) to a second (250 ms).

Nobody has listened to the music and the sounds; they are measured.
