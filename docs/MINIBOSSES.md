# Mini-bosses and rare foes

The one place where their names, ids, moves and rules are fixed. The world has a named mini-boss in every
story zone where one fights (not in the hub, the rest stops without foes, the main bosses' arenas, trials and
lodgings), and three rare creatures per biome.

## Rules

- **A mini-boss never starts a fight.** It keeps to its own place, off the way, asleep or busy, harmless to touch,
  until somebody strikes it (`ai.mini.wakes_at` px, 0 for all: change it to have one notice whoever comes that close). So nobody
  stumbles into one, and a new character can walk by. No gate shuts. The Ferrymaster and the Assayer, who were
  here before, stand in secret rooms of their own and still go for whoever comes in.
- **Anyone can leave.** It doesn't follow further than `leash` px (300; Sluicejaw 380, its whole basin) from its place. With nobody within that for
  8 s (3 s if nobody stands at all) it goes home, falls asleep and is whole again.
- **No free spot.** It only makes a move whose danger can touch who it is meant for (`champion/reach.rs`: height, walls, the way there; else the
  next one it can get at). With nobody it can get at for 4 s it wards itself: blows and shots from any side do a quarter and trip nothing; after
  16 s it goes to sleep, whole. Moves it makes for itself (a drink, the dark, a banner) don't put that off.
- **It stays on its own floor.** Leaps, plunges, steps through the air and swings only go where it can get home from. Should one end up elsewhere all the
  same, it is put back in its place (a puff at both ends; with its HP, if it is awake). `champion/tests_ground.rs` tries all this in every one's own zone.
- **Between an elite and an act boss**: about a minute alone in the usual gear of the zone's level; HP grows with
  the number of players as for every foe. Its bar with its name stands at the foot of the screen for everyone near it
  (at the top where it lives at the very bottom of its zone and the bar would lie over the fight: `Game::fights_low`).
- **Two or three moves**, each with its own wind-up row held until the blow, the danger drawn on the ground in the warm warning
  colour, 0.55 s at least. Then a pause to strike back (`tired`, drawn open in gold).
- **One thing that is only its own** (the third move, or how it is hurt), from code of its own.
- **They come back when somebody rests**, like everything else that isn't an act boss. The signature reward comes once per character,
  with the first win; every later win is worth an elite's loot and less XP a minute than the ordinary foes round it, so rest and repeat
  is never the best way to earn (`a_repeat_mini_boss_is_no_farm`).
- They stand on the map from the first time a character has met (struck) one: a mark, greyed and ticked once beaten. The pointer over it says
  its name; the legend's first line names the one of the zone one is in, Left / Right goes on to the next, and at a waypoint it is the chosen place's.
- **Rare foes** stand in for an ordinary one. The zone rolls when it starts afresh (a new session, or after a rest) and
  when a rest brings an ordinary foe back: at most one rare in a zone. What it is travels in the snapshot (`EntityState::kind`), so late
  joiners have the same. It glints, and makes a sound of its own every few seconds.
  - *flee*: runs from whoever comes near, faster than a run but not than a dash, along the floor and up ledges; it tires. After 25 s in
    sight it is gone (no reward).
  - *hide*: looks like scenery; opens up now and then to peek and shuts when someone looks its way close by; only open it can be hurt
    properly (shut: 10 %). It bites when prodded.
  - *call*: calls every foe within 400 px to it, and keeps behind them.
- First of each kind: a dye, a companion accessory or a title for the account. Every one: coins, a gem, good materials.

## Rewards and upkeep

The rules are in `crates/sim/src/minis.rs` (where and when they stand) and `logic/minis.rs` (what they are worth), tested without the engine, what a session does with them in
`nodes/game/mini_play.rs` (bar, map mark, pay) and `nodes/game/rares.rs` (who stands in for whom).

- **First win of a character** (`Character::minis_beaten`, so it is the character's, not the world's): the signature
  reward goes straight into the bag (what an older version still owes for want of room, `Character::minis_owed`, comes at once), a Rare or better piece at the zone's level and 25 x level coins burst out.
  Everyone in the zone is paid when their client hears of the kill, standing or down.
- **Every later win**: three plain loot rolls (two if it has little health: `minis::STURDY`) and an elite's chance of a relic; XP by how long it takes (`minis::repeat_xp`), so
  that a minute of it is worth less XP and coins than a minute among the zone's ordinary foes (`a_repeat_mini_boss_is_no_farm`).
- The Ferrymaster and the Assayer (`ai.mini` without moves) follow the same rules and keep their own brains and spawners.
- **Relics** 748-759 (`relics.json`, `drop: 0`) and **gear** 1601-1616 (`logic/mini_gear.rs`) come from nowhere else. The gear is always
  Epic, keeps to the level curve like all looted gear (docs/GAMEPLAY.md, "Gear stats"), stays under what the forge makes for that level, and has one
  small effect of its own (its *twist*, about half a relic's) while worn.
- **Rare foes**: 6 x level coins, a gem or two good materials, an elite's XP and loot; the first of a kind (account) its dye, accessory or title.
- Kills are counted apart (`Compendium::minis`, `rares`), so the milestones that count kinds of foes mean what they always did.
  The two that were on the old lists before are on both.
- **State**: whether a mini-boss lives, and which foe a rare one stands in for, is nothing but the zone's snapshot (`EntityState::kind`, `hp`, `ai`).
  The only dice are `minis::rare_seed(elite seed, zone, rests)`; the elite seed is the zone's own (`Game::enc_zone_elite_seed`): online the server's (`ZoneWelcome::seed`), alone drawn from
  `--elite-seed` / `--seed` / the clock. A world the server keeps ([WORLD_STORE.md](WORLD_STORE.md)) has it all from the zone's record, after a restart too. The rests are those the session has heard of. A rest gives a fallen foe its new kind while it still lies there. In a zone picked up from memory with nobody in it a mini-boss sleeps at home, whole, and
  a rare foe is calm (`minis::starts_over`); in a zone that goes on after a lost connection, the fight goes on.
- **For other code**: `QuestEvent::MiniBeaten { key, first }` and `QuestEvent::RareFound { kind }` are pushed to `s.quests` for everyone who is paid,
  next to the usual `Kill` (`elite: true, boss: false`).
  The mini-bosses are the named foes of the challenges (`NAMED` in `logic/challenges/mod.rs`, `Deed::Named`); rare foes are not, for one can look for them all week.
- Never a rare foe: in the hub, lodgings, trials and Sounding rooms, zones with a boss or a gate that waits for every foe; in place of a foe
  a room gate waits for, an elite, a called minion, a flyer or the only one of its kind; below zone level 5 while the opening quests run.

## For everybody

- Every sound of theirs is in `logic/sounds.rs`: who wakes (always said), which move winds up in words (`minis::move_words`), the sound a rare foe
  gives itself away by, and where from. What the sound says shows too: the name and the bar, the held pose and the marked shape on the ground, the glint.
- Outlines, longer wind-ups, larger text and the calm picture hold for them as for every foe; with high contrast the Snuffer's dark is a dusk.
- The voice reads their pages in the [bestiary](BESTIARY.md), and on the map the mini-boss Left / Right goes to.
- With larger text and an event's tracker at the top, a bar that would hang there hangs at the foot.
- A rare foe that hides glints; the first time one is near, the feed says that it opens when struck from close by. From further than 90 px it only stays shut.
  Once it was struck the aim help finds it too.

## Mini-bosses


### Mossy Ruins

| Id | Key | Name | Zone (level) | Moves | Only its own | Reward |
| --- | --- | --- | --- | --- | --- | --- |
| 40 | `tollbar` | Old Tollbar | `mossgate_walk` (3) | a `cleave` 0.60 s, b `hail` 0.65 s, c `own` 0.80 s | Takes toll: a blow of its raised bar (move c, an overhead smash) also knocks coins out of your purse (2 %, at most 4 x zone level). It keeps them in its slot and pays every one back, doubled, when it falls (kept per player, in the save: a fight that ends any other way, a crash too, gives them back). | Bent Toll Penny (relic) |
| 41 | `tangle` | Mother Tangle | `rootwound` (5) | a `cleave` 0.65 s, b `downpour` 0.80 s, c `own` 0.70 s | Drinks deep: her roots glow and she gets back 4 % of Max HP every half second for 2.6 s, unless three blows land meanwhile: then she chokes and lies open (stun). | Tangleroot Switch (gear) |
| 42 | `clapper` | The Cracked Bell | `sunken_belfry` (8) | a `vault` 0.60 s, b `nova` 0.80 s, c `own` 0.60 s | A bell rings: side hits on its bronze do 40 %, but a down-slash (or a shot from above) on its crown rings it silly: stunned for 2.2 s, once in 7 s. Move c: it spins on its rim across the floor. | Cracked Clapper (relic) |
| 43 | `siphon` | Old Siphon | `ivy_cistern` (10) | a `barrage` 0.60 s, b `quake` 0.70 s, c `own` 0.80 s | Draught: sucks air in for 1.8 s and pulls everyone in front of it towards its mouth, then bites. Run or dash against it, or be behind it. It hiccups afterwards (open). | Siphon Waders (gear) |
| 44 | `eavesdrop` | The Eavesdropper | `whisper_nook` (11) | a `vault` 0.60 s, b `barrage` 0.65 s, c `own` 0.70 s | It has no eyes: it aims at whoever moved or struck last, at the spot where it heard them. Stand still for 0.6 s and its next blow goes to where you were. When nobody has made a sound for 1.2 s it cups its ears, leaning in: open. | Eavesdropper's Hood (gear) |
| 45 | `wickweaver` | Wickweaver | `hollow_drop` (14) | a `plunge` 0.70 s, b `hail` 0.60 s, c `own` 0.80 s | Hangs from its thread, out of easy reach. Each plunge leaves it at floor height for a moment; three blows while it is down cut the thread: it falls on its back, lamp up, open for 3 s. Move c: it swings on the thread from side to side, dripping burning wax. | Wick Spinneret (relic) |

### Crystal Caverns

| Id | Key | Name | Zone (level) | Moves | Only its own | Reward |
| --- | --- | --- | --- | --- | --- | --- |
| 46 | `sevenfold` | Sevenfold | `prism_chimney` (18) | a `cleave` 0.55 s, b `barrage` 0.60 s, c `own` 0.70 s | Mirror images: two false Sevenfolds stand either side of the real one and copy every move, harmless. Only the true one casts a shadow on the floor and wears the warning mark. Move c: it folds shut and the three change places. | Seventh Face (gear) |
| 47 | `echoheron` | The Twice-Heard | `echo_pools` (22) | a `cleave` 0.60 s, b `quake` 0.70 s, c `own` 0.75 s | Everything it does happens twice: 0.9 s after each blow the same blow falls again where the first one fell, as a pale ring of sound (a marked area). Step in after the second, not the first. | Second Tone (relic) |
| 48 | `clutchstone` | Clutchstone | `geode_hollow` (24) | a `rush` 0.70 s, b `hail` 0.65 s, c `own` 0.80 s | A geode on legs: while its shell is whole a blow does 35 %. Ten blows crack it: the halves fall open on a blazing heart (open, extra damage) for 6 s, then close again. | Geode Coat (gear) |
| 49 | `snuffer` | The Snuffer | `glimmer_hall` (26) | a `cleave` 0.60 s, b `quake` 0.75 s, c `own` 0.90 s | Puts out the lights: for 5 s the hall goes dark, save its own two eyes, the warnings and a small pool round every player. It steps up to someone while it is dark. Struck three times in the dark, the lights come back at once and it reels. | Snuffer's Cone (relic) |

### Cinderworks

| Id | Key | Name | Zone (level) | Moves | Only its own | Reward |
| --- | --- | --- | --- | --- | --- | --- |
| 50 | `grist` | Foreman Grist | `cinder_gate` (32) | a `cleave` 0.70 s, b `hail` 0.70 s, c `own` 1.00 s | Pressure: every blow it strikes makes the next come faster (wind-ups x1, 0.85, 0.7), steam rising from its hat, until after the third it must let off: a great burst all round (move c), then it sits down cold and open for 2.6 s. | Foreman's Shovel (gear) |
| 51 | `slagwife` | The Slagwife | `slag_galleries` (34) | a `cleave` 0.65 s, b `hail` 0.70 s, c `own` 0.80 s | Pours: her ladle leaves pools of slag on the floor (up to 4, 7 s each) that burn whoever stands in them. They cool from the edges in; fight her where the floor is still black. | Slag Ladle (relic) |
| 52 | `wheeze` | Wheeze | `bellows_shaft` (36) | a `cleave` 0.60 s, b `barrage` 0.65 s, c `own` 0.80 s | Blows: a blast of hot wind for 1.6 s shoves everyone in front of it away, sparks flying with it. Walk or dash into it, or be behind. Then it lies flat and empty (open). | Bellows Cloak (gear) |
| 53 | `strongbox` | The Strongbox | `ember_vault` (38) | a `cleave` 0.60 s, b `vault` 0.65 s, c `own` 0.70 s | Locked: with its door shut blows ring off it (10 %). The door is open only while it snaps (move a), spits (move c) and catches its breath after either: strike then. Coins fly out with every blow that lands inside. | Vault Key (relic) |
| 54 | `gantry` | Old Gantry | `crucible_hall` (38) | a `plunge` 0.75 s, b `downpour` 0.70 s, c `own` 0.80 s | Rides a rail under the roof and never walks. Its claw drops on a marked spot and bites into the floor: until it has pulled it out it hangs low and open. Move c: it runs along the rail letting hot ingots fall one after another; the marks run ahead of them. | Gantry Hook (gear) |

### Galewell

| Id | Key | Name | Zone (level) | Moves | Only its own | Reward |
| --- | --- | --- | --- | --- | --- | --- |
| 55 | `kiteabbot` | The Kite-Abbot | `gale_stair` (44) | a `plunge` 0.70 s, b `barrage` 0.60 s, c `own` 0.70 s | Flies on a string from a peg where it slept, 170 px long, and can reach nobody beyond it. Bait it: if a plunge or a sweep would carry it past the end, the string snaps taut, jerks it back and it hangs tangled and open for 3 s. | Abbot's Kite (gear) |
| 56 | `weathercock` | The Weathercock | `windbreak_gallery` (45) | a `cleave` 0.55 s, b `barrage` 0.65 s, c `own` 0.80 s | Turns with the wind: every 5 s its pennant swings round, and blows from the side the wind comes from ring off its iron plumage (15 %); from the sheltered side they land in full. The pennant shows the wind and flutters for 1 s before it turns. | Cob's Tail-feather (relic) |
| 57 | `cantor` | Cantor Nine | `chime_spires` (46) | a `cleave` 0.60 s, b `nova` 0.75 s, c `own` 0.50 s | Sings a phrase of three notes: three spots light up one after another; then the same spots burst in the same order, half a second apart. Remember it, and dance between. | Ninth Chime (gear) |
| 58 | `standard` | The Last Standard | `banner_bridges` (47) | a `cleave` 0.60 s, b `vault` 0.65 s, c `own` 0.70 s | Plants its banner: within 80 px of it, it stands its ground and takes 30 %. Lure it away with a leap (it always lands beside you), or strike it eight times by the banner to make it take it up again. | Last to Stand (title) |
| 59 | `heldbreath` | The Held Breath | `breathing_hall` (48) | a `rush` 0.65 s, b `quake` 0.70 s, c `own` 1.00 s | Holds its breath: it swells all the time, and its burst (move c) is as wide as it is full, from 44 to 120 px. Every blow lets a little out: keep at it and the burst stays small. After it, it is a flat empty skin: open. | Held Breath (relic) |
| 60 | `saintnobody` | Saint Nobody | `hollow_reliquary` (49) | a `cleave` 0.60 s, b `barrage` 0.60 s, c `own` 0.80 s | Six gold hands float round it: each one takes a blow for it, and each one it throws is gone. Without hands it kneels, empty and open, for 4 s until they come back. Strike a thrown hand back and it does not return (two always do). Risen again it holds on to its last hand until it has made a move. | Nobody's Halo (gear) |

### Slackwater

| Id | Key | Name | Zone (level) | Moves | Only its own | Reward |
| --- | --- | --- | --- | --- | --- | --- |
| 61 | `saltwidow` | The Salt Widow | `weeping_steps` (51) | a `cleave` 0.60 s, b `hail` 0.65 s, c `own` 0.80 s | Leaves herself behind: up to three statues of salt stand on the steps. She turns to salt in one place and steps out of another with a blow all round. The statue she is about to leave by cracks and leaks light first. | Widow's Veil (gear) |
| 62 | `sluicejaw` | Sluicejaw | `tidelocks` (53) | a `cleave` 0.65 s, b `barrage` 0.65 s, c `own` 0.80 s | Goes with the tide: at high water it is quick and its shell-gates are shut (60 % damage); at low water it is stranded, slow, its gates hanging open on a soft belly (150 %). Listen for the harbour bell. Move c: it opens its gates and rides out on a rush of water. | Sluice Plate (gear) |
| 63 | `figurehead` | The Figurehead | `wreckers_row` (54) | a `cleave` 0.65 s, b `quake` 0.75 s, c `own` 0.80 s | Throws its anchor to a marked spot, then hauls itself there along the chain through whoever stands between. Jump the chain, or strike the anchor while it is stuck: it hauls itself into nothing and falls on its face (stun). | Prow Nail (relic) |
| 64 | `divernought` | Diver Nought | `bell_deeps` (56) | a `cleave` 0.70 s, b `quake` 0.75 s, c `own` 0.70 s | Lets slow bubbles rise from its helmet towards everyone. A bubble closes round whoever it touches and carries them up for 1.6 s, helpless in the way of its next blow; a slash bursts a bubble, before or from inside. | Lead Boots (gear) |
| 24 | `ferrymaster` | The Ferrymaster | `pearl_cellar` (55) | sweep, overhead, lamp | throws the ferry's lamp (strike it back) | Ferryman's Due (title) |

### Plumbless

| Id | Key | Name | Zone (level) | Moves | Only its own | Reward |
| --- | --- | --- | --- | --- | --- | --- |
| 65 | `stairwright` | The Stairwright | `loose_stair` (59) | a `cleave` 0.65 s, b `downpour` 0.80 s, c `own` 0.80 s | Mixes heavy mortar: whoever its trowel hits (move c) is heavy for 4 s: short jumps, slow feet. A dash shakes it off. Then its steps come up out of the floor in a row (move b), and those want jumping. | Riser (gear) |
| 66 | `upstairs` | The Upstairs Neighbour | `upside_row` (61) | a `cleave` 0.60 s, b `downpour` 0.70 s, c `own` 0.80 s | Lives on the ceiling: falls *up*, stamps about overhead (plaster comes down on marked spots, three stamps), then falls back down onto a marked spot next to someone, broom first. While it is up there jump-slashes and shots still reach it, and one knocks it down. | Broom-End (relic) |
| 67 | `linewalker` | The Linewalker | `slack_lines` (62) | a `cleave` 0.55 s, b `barrage` 0.60 s, c `own` 0.70 s | Keeps its balance: blows from one side tip it further that way and blows from the other set it straight. Five more from one side than from the other and it goes over: down for 3.5 s. It leans to show how far. With a friend, stand on the same side. | Balancing Pole (gear) |
| 68 | `deadweight` | Deadweight | `long_plumb` (64) | a `plunge` 0.80 s, b `nova` 0.80 s, c `own` 0.90 s | Swings: a great pendulum across the hall, three passes, low enough to hit and to be jumped over, fastest in the middle, hanging still for a moment at each end: that is when it is open. | Dead Weight (relic) |
| 32 | `assayer` | The Assayer | `assay_room` (63) | cut, weight | steps twice through the dusk | Weighed and Found (title) |

### Eaves

| Id | Key | Name | Zone (level) | Moves | Only its own | Reward |
| --- | --- | --- | --- | --- | --- | --- |
| 70 | `bellpull` | Old Bellpull | `long_rope` (67) | a `plunge` 0.75 s, b `downpour` 0.80 s, c `own` 0.80 s | Wants pulling. It hangs on its rope, out of easy reach; after a plunge and after move c it hangs low and limp for 1.8 s, and the first blow then is a pull (a down-slash is worth two). At the third pull the bell far up answers: 3.2 s stunned by its own ringing, everything lands. Move c: it wrings itself tight as a towel, then lets go: its fringe flies round at floor height for 0.9 s, 36 px to either side; be further off, or above it. | Frayed Tassel (relic) |
| 71 | `wingchair` | The Good Chair | `covered_rooms` (69) | a `cleave` 0.65 s, b `quake` 0.75 s, c `own` 0.80 s | Nobody was allowed to sit in it. Move c: it lunges 60 px and scoops up whoever stands in front of it (one at a time), then shuts its wings. Three blows from inside or from friends open them; alone or not it lets go by itself after 2.4 s, with a pinch at every 0.8 s. Then it is sprung and open; if it scooped nobody, twice as long. Blows from behind ring on its frame (25 %). | Antimacassar (gear) |
| 72 | `housemartlet` | The Lodger | `rafter_walk` (70) | a `plunge` 0.70 s, b `barrage` 0.60 s, c `own` 0.80 s | Takes things. Three blows while it is in the air bring it down: 2.6 s on the beam, open, and it leaves a nest of what it had on it (one at a time). Move c: it goes and sits in that nest and mends itself, 3 % of Max HP every half second for 3 s at most. Three blows on the nest, with it inside or before, scatter it; if it sat there, it tumbles out, open. With no nest it doesn't make this move. | Borrowed Teaspoon (relic) |
| 69 | `tallboy` | The Tallboy | `lumber_room` (71) | a `hail` 0.65 s, b `quake` 0.75 s, c `own` 0.70 s | Shut it is solid walnut (35 % damage). Move c: it pulls out the bottom, the middle and the top drawer, 0.45 s apart, each a shove 32 px to the front at its own height; then the top one empties itself over three marked spots. The drawers stay out for 4 s, open: steps to stand on, and its soft place (130 % for blows from the front or from on top of them). | Sunday Best (gear) |
| 73 | `halfpast` | Half-Past | `clock_case` (72) | a `nova` 0.80 s, b `barrage` 0.60 s, c `own` 0.90 s | Keeps swinging: on the shared 4 s beat, wall to wall and back, fast and low in the middle (jump it), still for a moment at each end. Moves a and b come at the ends only; move c is a swing with its whole weight, the only one that hurts. A blow within 0.35 s of the turn shortens every swing after it by a fifth. At a third of its width it stands still with its glass open: 4 s, extra damage; then it is wound up again. | Minute Hand (gear) |

(The rows are in the order of the zones. Reward names and lines: Frayed Tassel, relic 66 `frayed_tassel`: *Ring for attention. Somebody always comes. Nobody you wanted.* Borrowed Teaspoon, relic 67
`borrowed_teaspoon`: *It was on its way back, the Lodger says.* Antimacassar, 1617, a cloak: *It kept heads off the good chair. Now it keeps the good chair off you.* Sunday Best, 1618, a coat:
*From the bottom drawer, where it was being kept for something.* Minute Hand, 1619, a pike: *The hour hand is still in use.*)

## Rare foes

| Id | Key | Name | Biome | Way | What gives it away | First one |
| --- | --- | --- | --- | --- | --- | --- |
| 80 | `cutpurse` | Cutpurse Newt | Mossy Ruins | flee | jingles when it thinks nobody looks | dye:cutpurse_gold |
| 81 | `mosswink` | Mosswink | Mossy Ruins | hide | a tuft that breathes | wear:moss_monocle |
| 82 | `crumbcaller` | Crumbcaller | Mossy Ruins | call | whistles, and is never alone | title:crumb_trail |
| 83 | `glasshare` | Glass Hare | Crystal Caverns | flee | a clear ping, twice | dye:hare_glass |
| 84 | `stillshard` | Stillshard | Crystal Caverns | hide | one crystal that hums off key | wear:shard_pin |
| 85 | `tuningtoad` | Tuning Toad | Crystal Caverns | call | croaks one note, and is answered | title:perfect_pitch |
| 86 | `cinderstoat` | Cinder Stoat | Cinderworks | flee | a scurry and a hot smell | dye:stoat_ember |
| 87 | `coldcoal` | Cold Coal | Cinderworks | hide | coal that sighs | wear:ember_stud |
| 88 | `ratchethen` | Ratchet Hen | Cinderworks | call | ticks, clucks, and lays something hot | title:mother_hen |
| 89 | `windhopper` | Windhopper | Galewell | flee | a flutter with no wind | dye:hopper_rose |
| 90 | `prayerleaf` | Prayerleaf | Galewell | hide | a slip that hangs against the wind | wear:prayer_tag |
| 91 | `loftling` | Loftling | Galewell | call | a small horn with a big opinion | title:small_horn |
| 92 | `brassshrimp` | Brass Shrimp | Slackwater | flee | clicks like a purse shutting | dye:shrimp_brass |
| 93 | `mockpearl` | Mock Pearl | Slackwater | hide | an oyster that giggles | wear:pearl_drop |
| 94 | `shoalmother` | Shoalmother | Slackwater | call | rings for supper | title:called_to_supper |
| 95 | `strayounce` | Stray Ounce | Plumbless | flee | ticks along the floor, lighter each step | dye:stray_pewter |
| 96 | `keyhole` | Keyhole | Plumbless | hide | a lock with no door | wear:latch_key |
| 97 | `threadbare` | Threadbare | Plumbless | call | a tug on a red thread | title:hanging_by_a_thread |
| 98 | `silverfish` | Silverfish | Eaves | flee | a dry rustle, like a page being turned | dye:silverfish_sheen |
| 99 | `buttonjar` | Button Jar | Eaves | hide | a jar that counts under its breath | wear:odd_button |
| 105 | `dinnergong` | Dinner Gong | Eaves | call | a very small, very firm *bong* | title:late_for_dinner |

## Measured

`NEAR=1 RUNS=8 scripts/mini_measure.sh`: the human-like bot, competent, alone, in the usual gear of the zone's level but 50 at most, each piece with an
affix of its own (`GEAR=mixed`), set down beside it. Eight runs each; seconds of the fights that were won: the median (shortest-longest). Not won: not within 300 s,
falls and fresh starts included.

| Level | Mini-boss | Alone, short blade | Alone, bow |
| --- | --- | --- | --- |
| 3 | Old Tollbar | 46 (41-88), 1 fall | 56 (45-92) |
| 5 | Mother Tangle | 42 (37-55) | 66 (57-81) |
| 8 | The Cracked Bell | 76 (64-91), 1 fall | 94 (86-122), 3 falls |
| 10 | Old Siphon | 62 (53-71) | 93 (79-109) |
| 11 | The Eavesdropper | 52 (37-71) | 74 (63-99) |
| 14 | Wickweaver | 84 (60-97), 7 of 8 won | 170 (130-176), 3 of 8 won, 5 falls |
| 18 | Sevenfold | 67 (50-84) | 117 (95-138), 7 of 8 won |
| 22 | The Twice-Heard | 124 (71-201), 4 falls | 100 (64-169), 2 falls |
| 24 | Clutchstone | 70 (60-82) | 102 (78-122), 7 of 8 won, 1 fall |
| 26 | The Snuffer | 78 (62-89), 6 of 8 won, 4 falls | 94 (83-108) |
| 32 | Foreman Grist | 72 (57-81) | 80 (57-99) |
| 34 | The Slagwife | 51 (44-76) | 60 (57-66) |
| 36 | Wheeze | 62 (40-77) | 95 (77-210), 3 of 8 won |
| 38 | Old Gantry | 71 (50-76), 4 of 8 won, 2 falls | 116 (92-127), 7 of 8 won |
| 38 | The Strongbox | 94 (74-118) | 122 (82-173) |
| 44 | The Kite-Abbot | 48 (39-65) | 76 (64-99) |
| 45 | The Weathercock | 100 (73-135), 1 fall | 90 (36-134), 7 of 8 won, 1 fall |
| 46 | Cantor Nine | 71 (64-93) | 73 (61-101) |
| 47 | The Last Standard | 72 (57-152) | 90 (76-122) |
| 48 | The Held Breath | 70 (43-96) | 64 (45-86) |
| 49 | Saint Nobody | 58 (40-78) | 54 (33-78) |
| 50 | The Salt Widow | 55 (39-82) | 58 (36-79), 7 of 8 won, 1 fall |
| 50 | Sluicejaw | 76 (64-125), 1 fall | 60 (34-83), 1 fall |
| 50 | The Figurehead | 55 (36-80) | 49 (36-64) |
| 50 | The Ferrymaster | 37 (29-52), 3 falls | 46 (24-74), 2 falls |
| 50 | Diver Nought | 58 (43-84), 1 fall | 61 (44-82) |
| 50 | The Stairwright | 68 (46-88) | 76 (55-93) |
| 50 | The Upstairs Neighbour | 56 (40-75) | 66 (56-105) |
| 50 | The Linewalker | 52 (38-74) | 54 (42-72) |
| 50 | The Assayer | 36 (24-46) | 53 (31-71) |
| 50 | Deadweight | 41 (37-61), 6 of 8 won | 52 (29-84) |
| 50 | Old Bellpull | 54 (33-81) | 78 (42-112) |
| 50 | The Good Chair | 88 (58-126) | 82 (47-109) |
| 50 | The Lodger | 74 (48-100) | 113 (93-133), 2 of 8 won |
| 50 | The Tallboy | 158 (108-196), 7 of 8 won, 12 falls | 160 (111-239), 4 of 8 won, 6 falls |
| 50 | Half-Past | 82 (63-116) | 78 (46-107) |

About a minute is meant. The median of all 36 is 67 s with the blade and 77 s with the bow (the old ones, two runs each, in gear with the same affix on all
four pieces, lay between 34 and 123 s for the blade). Longer than a minute and a half with the blade: the Tallboy by far (and it kills the most), the Twice-Heard, the
Weathercock, the Strongbox. The shortest are the Assayer, the
Ferrymaster and Deadweight, each about forty seconds.

**What would bring them to a minute and a quarter**, measured in a scratch copy, same gear and seeds, 8 runs each, *not* in the game (`hp` in `godot/data/enemies.json`):

| Mini-boss | Health now | Blade, bow now (s) | Tried: blade, bow (s) | Proposed first |
| --- | --- | --- | --- | --- |
| The Tallboy | 1150 | 158 (7 of 8 won, 12 falls), 160 (4 of 8, 6 falls) | 600: 94 (4 falls), 102 (1 fall). 450: 71 (2 falls), 75 | **450** |
| The Twice-Heard | 890 | 124 (4 falls), 100 (2 falls) | 600: 74 (2 falls), 66 | **600** |
| The Strongbox | 1000 | 94, 122 | 750: 73, 90 | **750** |
| The Weathercock | 950 | 100 (1 fall), 90 (7 of 8, 1 fall) | 750: 84, 80 | **750** |

The balance and mini-boss tests pass with the proposed health.

A fight not won was seldom a fight lost: the bot had backed off to where the mini-boss could not get at it, which warded itself and went back to
sleep, whole (the bow at Wickweaver, Wheeze and the Lodger, two to eleven fresh starts a run), or it couldn't get up to it or kept turning back on the way (the
blade at Old Gantry on his rail and at two of Deadweight's). That is the bot's footwork. Half-Past and Sluicejaw go by the
wall clock and are measured in real time; at the CPU's pace Half-Past hangs all but still, and was never beaten.

What follows was measured in the old gear (`GEAR=alike`), before the Eaves' five were there, and not again:

Two players: Old Tollbar 39, Old Siphon 60, The Snuffer 108, Foreman Grist 62, Cantor Nine 44, The Salt Widow 58, Deadweight 40 s. Four: Old Tollbar 28, Foreman Grist 54, Cantor Nine 40, Deadweight 35 s.
Eight with mixed weapons (one run each): Old Tollbar 34, Foreman Grist 136 s (6 falls); at Deadweight the bots fell off the narrow hall 71 times and
did not win in 200 s (18 % left): too crowded a place for eight bots, not tried with people.
Sluicejaw is measured in real time (the tide goes by the wall clock). At high water it shoots straight up at whoever floats over it, so the tide never
makes it ward itself or fall asleep; holding Down one sinks to it and stays on the bed, its gates shut but for the breath after a move. In two of the three
runs with a bow the bot backed out through the spiked drain, and the fight began anew.
Wheeze's wind sends a bow back down now and then.
The focuses, set down beside each of the 31 (one run each, 240 s, everything else as above): censer 29 won, spindle 29, wisplamp 21; wins took 42 to
160 s, 86 on average. Censer and spindle lost one or two each to Sluicejaw, Deadweight and Wheeze. Six of the wisplamp's ten lost runs had no fall in
them: its pilot backs off the ledge to keep its distance and steers from underneath, where the mini-boss can't get at it, so it wards itself and goes
back to sleep, as it should. That is the bot's footwork (docs/MAGIC.md, `logic/pilot/mage.rs`), not the fight; no number was changed for it.

At Combat 1 to 3 Old Tollbar is a fair first one for a competent player: with a blade 2 of 3 won at Combat 1 (1 to 3 tries), all at 2 and 3 (45 to 51 s); a beginner
wins at 2 after a fall or two and loses again and again at 1. So the first sleeping giant one comes near brings a tip: it wakes only when struck, and can wait.

## Sheets

One sheet each (`tools/artgen/redraw/mini_<biome>.py`, `rare_<biome>.py`), facing right, feet on the anchor row; names, cells, rows and effect sheets are in `tools/artgen/layout.json`.
Rows of a mini-boss: `rest` (as it is found), `wake` (1.1 s), `idle`, `idle_look`, `turn`, `walk` (not those that hang, fly or are rooted), `a_windup a b_windup b c_windup c` (a wind-up is in its full pose after about 60 % of its time and holds it; the last frame is its last 0.1 s; the blow lands at the start of the attack row), `tired` (open), `tired_hit`, `rise` (had its breath back), some a row of their own (`bare`, `lean`), `flinch`, `death`. The key poses are in each kind's `*_frames`; `foe_kit.enliven` draws what lies between them with the kind's own painter. A `c` the game counts the frames of (`champion/own*.rs`) keeps them one for one (`whole`).
The `death` of each is a small story of its own, 10 to 14 pictures at 9 a second (`foe_kit.told`: key pictures, a number between two of them is one that far on the way), held where it counts and ending in something that lies still:

| who | its end |
|---|---|
| `tollbar` | stands to attention; its bar falls shut for the last time, and it sits down behind it |
| `tangle` | all its flowers open once more; it dries up round itself, and one last flower opens on the knot |
| `clapper` | strikes the floor and tolls once, then rolls over on its side |
| `siphon` | all it ever drank goes back up the pipe; the skin lies down in it |
| `eavesdrop` | listens: nothing. Lays its ears over its face; one of them comes up once more |
| `wickweaver` | its thread parts, the legs draw in; the candle gutters, flares and is smoke |
| `sevenfold` | opens like the fan it was; the blades drop off the pin one by one and stay standing |
| `echoheron` | strikes its own fork into the floor, and the note breaks it; a last echo after |
| `clutchstone` | shuts itself up, a plain stone; then the stone opens, and there is its heart |
| `snuffer` | looks at the light it had under its cone all the time, and puts it out |
| `grist` | one last whistle with all the steam there is; the needle sinks, he sits down |
| `slagwife` | sets to cold slag from the hem up; only the arm with the ladle breaks off |
| `wheeze` | one long breath out to the very end, and a little one after it |
| `strongbox` | gives everything back, looks, is empty, and shuts |
| `gantry` | its chain lets go: the cab drops, and the whole chain comes down after it |
| `kiteabbot` | the string is let go: it flies as it likes, then comes down like a leaf |
| `weathercock` | the wind drops: turns slower and slower, stands, and folds up over its foot |
| `cantor` | its chimes drop one by one, each with its note; it sings the last one |
| `standard` | plants the standard, lets itself down the pole, and the cloth covers it |
| `heldbreath` | off round the room with all the air it held, and down |
| `saintnobody` | there never was anyone: the robe drops, the ring hangs on over nothing, then falls |
| `divernought` | the window opens and the sea runs out of the suit; the small fish that wore it swims off |
| `saltwidow` | draws her veil about her and is salt, and the salt runs away from the top down |
| `sluicejaw` | both leaves open, all its water and its light run out, the gates fall to over nothing |
| `figurehead` | goes down by the stern, looking out ahead as long as there is anything of her |
| `stairwright` | its last flight is itself; the level on top says it is true |
| `upstairs` | a stretch, a yawn, it nods off; and then there is nobody in the shirt |
| `linewalker` | over to one side, over to the other, and still on one toe; then a weight comes off |
| `deadweight` | hangs dead plumb for once; the ring gives, and it goes into the floor and on down |
| `tallboy` | it must be in one of them: pulls out every drawer, the bottom one first, and goes over with all three out |
| `bellpull` | rings for itself, with both hands; far up something answers; then the rope gives |
| `wingchair` | its springs go, it breathes out, and it shuts its wings round nobody and hangs up its cord |
| `housemartlet` | drops all it ever took, comes down among it, and puts its head under its wing |
| `halfpast` | swings less and less, its hands creep down to half past for good; then the rod lets go |

Rows of a rare foe (44x40, the Silverfish 48x32, the Button Jar and the Dinner Gong 40x40; the last frame of `act` is held until it happens): those that flee `idle`, `walk`, `run`, `turn`, `startle`, `hop`, `spent` (out of breath), `gone` (got away); those that hide `hidden`, `peek`, `idle` (open), `act` and `bite`, `spent`, `shut`; those that call `idle`, `walk`, `turn`, `notice`, `act`, `call`, `settle`; all of them `flinch`, `death` and a look round (`idle_look`, `hidden_look`).
Rows only some have, Eaves: `open` (the Tallboy, all three drawers out), `rung` (Old Bellpull, stunned by the bell), `shut` (the Good Chair with somebody in it). `c` of the Tallboy is one frame for each drawer and one for
emptying the top one, so its frames follow the stages of the move, not a clock; the `c` row of the Lodger is the bird in its nest. Old Bellpull hangs from (40, 14) of its sheet and Half-Past from (48, 8), in every row; from the
seventh picture of the death on nothing holds them (`HANGS` in `mini_fx/eaves.rs`). The rope (undyed cord, `8d7f8e` on `352b44`) and the rod (tarnished brass, `b98f66` on `2e1a30`) up to the roof are the game's to draw.
Open drawers, from the Tallboy's feet: tops at 17, 29 and 41 px, from its front to 46 px ahead of its middle. The nest (`housemartlet_nest`): `stand`, `mend` (the Lodger in it), `hit`, `break`.
