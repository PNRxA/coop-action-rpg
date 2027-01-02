# NPCs, dialogue and quests

Lanternrest has people now: eighteen named NPCs, a dialogue box, a quest log and a story
in seven acts. Everything is data in `godot/data/` (loaded from `res://data/` at startup; the build
embeds the same files as the fallback):

| File | What |
| --- | --- |
| `npcs.json` | who they are, where they stand (`appear`), which dialogue starts (`dialogue` rules) |
| `dialogue.json` | every conversation: lines, conditional text, choices, effects |
| `quests.json` | quests: steps, objectives, rewards, chains |
| `skills.json` `quest_xp` | the skill XP quests and talking pay (no numbers in code) |

Code: `crates/client/src/logic/quests/` (engine-free, unit-tested: `data` the formats, `state`
the per-character save and the quest engine, `dialogue` the dialogue runner, `text` log /
tracker text), session glue `nodes/game/quests.rs`, the quest log tab `nodes/game/quest_log.rs`,
the dialogue box `nodes/dialogue_box.rs`, the HUD tracker `nodes/quest_hud.rs`, test drivers
`nodes/game/quest_selftest.rs`. Art: `tools/artgen/redraw/<name>.py` (`assets/npcs/`).

## The story (spoilers)

You are a *spark*: you woke at Lanternrest's shrine with an ember in your chest that won't go
out, just as the lamps of the Underways began guttering one by one — all their light running
downhill. Act 1 (the ruins) finds Mott the Jarkeeper "rescuing" lights into jars and brings the
cartographer Tamsin home; act 2 (the caverns) brings back Sister Fen and puts down the Lantern
Colossus, the lamp-bearer that once carried fire up from the kiln and now hoards it; act 3 (the
Cinderworks) rescues Nell, a foundry apprentice, and learns that Mott cracked the old kiln seal
for "one jar" and woke the Kilnwraith, which has been drinking every lamp since. Quench it and
the lamps of Lanternrest relight — and Mott, listening at the cold kiln, hears a draught below
the floor: the kiln was a lid. Act 4 (the Galewell) follows the draught down the Cinder Lift's
old shaft into a wind-scoured chasm, where Corra Windlass, the last of its wardens, explains: the
chasm is the Underways' breath. Warmth sinks down to the Soughmother and she breathes it back up
as the draughts that keep every lamp alive; since the kiln-lid cracked she only breathes in. The
lamplighters' old song ("light goes down to the long breath, and the long breath sends it home")
and the wardens' records agree on the cure: make her gasp. Beaten, she breathes out, every lamp in
the Underways flares at once, and Mott opens (or keeps) his last jar. Corra keeps the Sounding,
the wardens' lantern line into the deep (the endgame, [ENDGAME.md](ENDGAME.md)).

Act 5 (the Slackwater): her breath also moves a sunless sea under the Galewell, and now that she
breathes again its tide has turned: Corra's well comes up wet and salt. Past the west door of the
Soughing Throat, Hesper Marl still keeps a ferry nobody has taken in years. Every lamp that goes
out sinks down here as a drowned light; the ferryfolk rowed them to the far shore, and what they
became there Marl never knew. Wick does, without knowing it: the left page of his ledger lists
every lamp that went out, the right page every spark that woke at the shrine, and they match. You
were a small lamp by the shrine (called Tuppence, if you ask); nobody rowed you, you swam. No
spark has woken since, because the Falselight, a leviathan wearing a drowned lighthouse, lures
the lights and keeps them. Put out its lamp and they queue at the quay; Marl rows, and the first
new spark in years comes up at Lanternrest, where you are the one who waves.

Act 6 (the Plumbless, [PLUMBLESS.md](PLUMBLESS.md)): the new spark, Farthing, goes to break a crate and doesn't
come down again, and Wick's kettle hangs two feet over its hook. Marl saw them drift out past the False
Harbour, where down stops. There Edda Trice, the last of sixty-one riggers, minds the lines, and hers
leans. The answer is at home: Tamsin's oldest map only fits upside down, and under Bran's anvil is a pin
that ticks twice every night. Nobody dug the Underways; they are **hung** from that pin over an open
dusk and kept level by the Great Balance, which weighs every light that crosses. You let them all go in
one evening, and it tipped. The Counterpoise had been weighing them so long, unthanked, that it began to keep
them until they came out even, which is not what a scale is for: they only wanted weighing fairly, one at a time,
by somebody who looks. Edda does that now (Farthing weighs one: one Farthing). The ticks were hers, a
rigger's 'still here' at nine o'clock, unanswered since a new smith took the anvil and nobody told him. Bran knocks back,
the kettle stays on its hook, and Wick, told that there is nothing under the world but evening, says that every lamp he
ever lit was hanging from something.

Act 7 (the Eaves, [EAVES.md](EAVES.md)): something is drawing a sheet over the world. There is dust on every lamp, noon goes
dark in strips, and Bran's pin knocks three times, from *above*. Edda has always wondered what the main line hangs from, and
hoped it would stay up without being asked. Up the Long Rope is a loft, and on its landing Nan Tallow, the first lamp there ever was: too little of
her was left to sink, so she went up. The Caretaker of the loft was told to put away what nobody uses, and has found something it missed. One light
is a mistake; a great many are somebody at home, so Nan would like a great many. Whisk, one of its own hand-brushes, lifted a corner once, saw a colour and
ran away; it knows of a note by the shutter, under dust. At home Bran hears that the knocking is a nail being put in, properly, and Tamsin finds half a
line round the pinhole at the top of her map: *night-light, do not*. The Underways are somebody's **night-light**. Whose, nobody knows. The Caretaker
has to be made to listen, and then Whisk dusts the note: *Night-light. Do not put away. Still in use.* It reads it twice, and writes a line in its own book:
*leave the landing light on*. The shutter stays open, by a hand or by two, and a stripe of morning walks across Lanternrest. (The Caretaker never speaks: Whisk says what it does.
It is never evil, and who hung the light is never told. Nan remembers a thumb and something said quietly; the Tallboy kept forty pairs of small socks, all the one size.)

**NPCs**: Wick Amberly (lamplighter, guide), Pell (merchant, moth-folk), Bran Ironsides (smith),
Odile Fairweather (stash), Warden Hask (bounty board), Tamsin Quell (cartographer, rescued),
Sister Fen (healer, rescued), Jory Pocketts (wandering trader: Rootwound, later the Cinderworks
Gate), Mott the Jarkeeper (the odd recurring figure), Nell Tinder (foundry apprentice, rescued),
Corra Windlass (the last warden of the Galewell; stays in the Windbreak Gallery), Hesper Marl
(ferrykeeper; stays on Lantern Quay), Dregs (wreck-diver; found in Wreckers' Row, then on the quay),
Edda Trice (the last rigger; stays in Riggers' Rest), Farthing (the new spark, they/them; found in Upside Row, then in
Riggers' Rest, at the end in Lanternrest), Nan Tallow (the first lamp there was; stays on the Landing), Whisk (a hand-brush, it/its, speaks in lists; found in the
Covered Rooms, then on the Landing, at the Last Shutter to read the note, at the end in Lanternrest),
Hob Tallow (carter; Cinderworks Gate, no quest: he takes one along the Dead Mile,
[LAMP_CART.md](LAMP_CART.md)).
Rescued NPCs move into the hub with their furniture (map table, cot and herbs, workbench); after
the ending Mott moves in too.

**Main chain** (44): A Light in Lanternrest, Moss and Teeth, Kindred Flames (the tutorial),
The Dimming, Lost Lines, Down the Hollow, Glimmer and Grief, The Lamp-Bearer (Colossus), What It
Carried, Through the Cinderworks Gate, The Smoke Child, Heart of the Kiln, The Kilnwraith, Embers
Home; act 4: The Draught Below (Mott), The Last Warden, Ropes and Ribbons, What the Wind Carries
(a trip home to ask Wick), The Breathing Hall, The Soughmother, First Breath (Corra, then Wick and
Mott in Lanternrest); act 5: The Tide Turns (Corra), Lantern Quay (Marl, light the beacon),
Slack and Flood (ride the Tidelocks, find Dregs), The Ferryman's Toll (oarsmen, tolls for Marl),
Names on the Water (home: Wick's ledger, then Mott and Tamsin), The Bell Deeps, The Falselight,
The Last Crossing (Marl, then a wave at Lanternrest's shrine, then Wick; title Harbourmaster, dye
Drowned Light, the Falselight Shard); act 6: Loose Ends (Wick, then Marl; down the Loose Stair), Riggers' Rest (Edda, light
the beacon), Half a Farthing (find Farthing in Upside Row), Dead Weight (thud lead for Edda's plumb line), What
Holds It Up (home: Tamsin's map, Bran's pin), The Long Plumb, The Counterpoise, Even Keel (Edda, Farthing home,
Bran at nine o'clock, Wick; title Plumbwright, dye First Dusk, the Eye of the Counterpoise); act 7: Dust on the Lamps (Wick, Bran, Edda; up the Long Rope), The Landing (Nan, light the
beacon), Swept Under (find Whisk), Lights Out (four dousers' cones; wake three lamps on the Rafter Walk), Not Nine O'Clock (home: Bran's nail, Tamsin's pinhole, Wick), The Caretaker, Still in Use (the
note, Nan, Whisk home, Wick; title Nightlight, dye First Morning, the Landing Light). **Act 7 side quests** (6): Spring Cleaning (Nan, swathes; the Long Breakfast recipe), Odd Buttons (Whisk,
Scrounging; Tuffet), Beeswax (Fen, Foraging), Good Timber (Nell, Delving), On the Stroke (Hask, quarterjacks, optional co-op objectives) and, once those five are done,
The Lumber Room (Nan: the secret room and the Tallboy; title Still In Use). **Act 6 side quests** (6): True Vertical
(Edda, lintelhobs; the Level Table recipe), Loose Change (Farthing, Scrounging; the Kiteling), Night Bells (Fen, Foraging), Line and Sinker
(Nell, Delving), Cut the Cord (Hask, splicers, optional co-op objectives) and, once those five are done, The Assay (Edda:
the secret room and the Assayer; title the Levelheaded, the Even Scale). **Act 5 side quests** (6): Finders, Keepers (Dregs,
Scrounging) and The Captain's Share (Dregs: the secret Pearl Cellar and the Ferrymaster; the
Ferryman's Coin); Bell Ringer (combat, a new bell-rope) and The Usual, Twice (Angling; the
Ferryfolk's Table recipe) from Marl; Salt and Sleep (Fen, Foraging); Choir Practice (Hask, with
optional co-op objectives). **Act 4 side quests** (9): Shrike Season, Cut Lines, Chime Salvage
(Scrounging) from Corra; Twin Wards (co-op optional objective) and The Pipers' Hush from Hask;
Galeglass Samples (Nell, Delving), Windthistle Tea (Fen, Foraging), Fish That Fly (Wick, Angling),
Ride the Breath (Tamsin, Vaulting: the high east ledge of the Chime Spires; the updraft helps).
Saves that finished Embers Home before act 4 existed start The Draught Below on load
(`QuestSave::continue_chains`), saves that finished First Breath start The Tide Turns, saves that finished The Last Crossing start Loose Ends, and saves that finished Even Keel start Dust on the Lamps;
returning characters who already beat the Soughmother are placed at First Breath, those who beat
the Falselight at The Last Crossing, the Counterpoise at Even Keel, the Caretaker at Still in Use. **Side quests before act 4** (32), at least one per non-combat skill: Nobody's Round (Wick, after The Dimming: the first [lamp of one's own](OWN_LAMPS.md)), Proof of the Hammer, Small
Repairs (Anvilwork), Odile's Ledger (Gleaning), Candle Ends (Odile: the first companion), A Place
of Your Own (Odile: [LODGINGS.md](LODGINGS.md)), Nobody Came Back For It and Three Tunes (Odile: the
Reed Whistle, then the Glowbars), A Smaller Bellows (Nell: the Bellowbox; instruments:
[INSTRUMENTS.md](INSTRUMENTS.md)), A Coin Well Spent, Jory's Dropped Pack, Jory's
Hot Goods (Haggling), Blank Spaces, Beacon Run (Wayfaring), Shoulder to Shoulder, Signal Fires
(Kinship), Warm Hands (Tending), The Lamplighter's Dash (Stride, a timed run), Up the Flue
(Vaulting, reach a ledge), Practice Makes Steady (tree nodes), Bottled Sparks (Emberlore), Grub
Cull, Horns Down, Marked Foes (combat); for the professions: Rock and Root (Delving), The
Forager's Basket (Foraging), The One That Got Away (Angling), Treasure in the Rubbish
(Scrounging), Short Legs (Tamsin: the first [treasure chart](CHARTS.md)), Kitchen Duty (Hearthcraft), Something for the Cold (Stillwork) and A Feast for
the Kindled (a camp-fire feast for the party: Hearthcraft + Kinship). Quests use existing items
only (no quest-only item ids are allocated). Choices that matter later: Pell's cut (Haggling 5 gets
more), Jory paid or befriended (changes his line and the later reward: coins or a dye), Fen's
lesson (Tending or Barkhide XP), Mott's spark (a Lorestone or a relic; changes his lines),
the Colossus' light (trusted or refused: Wick's line), blaming or forgiving Mott (his coda), the
last jar (freed or kept: Mott's lines in act 5), asking your lamp's name or not (what Wick
writes; Farthing, an eighth of a Tuppence), how you brought Farthing down (your hand or a striped stone: their lines from then
on), what you said to Edda about letting the lights go (her report, pinned up at Wick's), how Whisk came out (behind you, or as a chair: Nan's greeting), what you told the Caretaker the light
is for (what it does in Nan's stairwell from then on), how far the shutter stays open (how wide the morning is: `nodes/morning.rs`), and how Whisk left (on your shoulder, or by itself, to the left).

## Playing it

- **Up** next to an NPC talks ("Up: talk to Wick"); at the merchant, forge, stash and board
  Up starts the keeper's dialogue, whose first choice opens the station. Once you've met the
  keeper, Up opens the station straight away unless they show a quest marker. One Up press
  acts on one thing: the nearest NPC, station, prop or node in reach (the one you face wins a
  near tie; `logic/interact.rs`), and only its prompt shows. Jump / A advances (and
  skips the typewriter), Up / Down pick a choice, Dash / Esc / B leaves. The box sits in the
  upper middle so the speakers stay in view. The world never pauses for a dialogue (in co-op
  or solo); others see a small "..." bubble over you.
- Markers over NPCs (shape, not only colour, tells them apart): gold `!` a quest to offer, a
  `?` in a round gold badge a turn-in, a grey hourglass someone a quest needs you to talk to
  later.
- Under the tracked quest, when it leads to foes more than 8 levels (`party::FAR_ABOVE`) above the character: **"On the way
  there: ..."**, one thing that fits now (`logic/way.rs`, `Traveller::meanwhile`): another active quest whose step is a fight, else a hunt taken from the board, else a side
  quest somebody offers, else a known place to train. Of several the one whose foes are nearest to two levels above. Nothing
  during the tutorial, nothing for two when alone. It hides with the tracker.
- HUD tracker (top left, under the status row): the tracked quest, its step and objectives with
  progress; `{action}` tokens in objective text show the bound key (`[Space]`), so the tutorial
  prompts follow rebinding and the device.
- Character menu → **Quests**: active, offered around town, finished; details with objectives
  and rewards; select a quest to track it.
- World map (M): a gold diamond on every zone an active objective points at, with a legend, the followed quest first
  (`logic/quests/places.rs`): zones to enter, the people to talk to where they stand in this character's story, and foes where
  they live. Ordinary foes, and things to gather or land (`item`), only for the followed quest, in the zones the character has been
  to (or the first of them); the talk that ends a step only once the rest of it is done. Crafting, and gathering of any kind, have no mark.

## Onboarding

A new character starts *A Light in Lanternrest*: Wick by the shrine (right next to the spawn).
The first three quests teach moving, jumping, dashing, slashing, breaking things, the pogo
(optional), healing (optional), the Skills tab, the stations, resting, abilities (optional) and
co-op (optional: "Host or Join a world"). Wick's first dialogue has *"I know the way (skip the
tutorial)"*: it finishes the tutorial quests without rewards and starts the story. Nothing in
the tutorial blocks movement or zones, so a friend who drops in is never held up, and their own
tutorial runs in their own save.

**Returning players**: a save without quests (any v5 save from before) is placed in the story
on its first session (`QuestSave::bootstrap`): no tutorial; the main chain starts at *The
Dimming*, or at *What It Carried* if the Colossus is already down, or at *Embers Home* after the
Kilnwraith; earlier quests count as done and their story flags apply (Tamsin / Fen / Nell are
home). "Returning" = more skill levels than a new character or any boss defeated.

## Co-op rules

- Quest state is **per character** and saved with it (`character.quests`).
- **Kills** by anyone in the zone count for everyone present with that objective (every client
  sees the kill through `EntityDied`). Bosses count for every participant (their defeated flag).
- **Levers** an ally pulls count as discovered for everyone in the zone (shared prop state).
  Zones, waypoints and secrets count for whoever walks there.
- **Hand-ins** are individual: only the items of the player who talks are taken, and only their
  quest advances.
- World events caused by quests are **per character**: rescued NPCs, Mott's whereabouts and the
  relit lamps follow your own story, so two friends can see different hubs. No quest locks a
  zone or a door, so a friend can always follow the host anywhere.
- The only network addition is `GameEvent::Talking { active }` (protocol v9), cosmetic.
- Co-op objectives exist (kills with an ally in the zone, revive an ally, play together, combos,
  trades, world events with a friend: Hask's *Many Lanterns* and *Kindred Strikes*, Pell's
  *Fair Exchange*) and are optional or side quests, so solo players are never stuck.

## Wick's training rack

One training weapon of the player's choice, free, once per character (`logic/gift.rs`; the screen is a
station screen, `Screen::Rack`). Wick offers it when the first quest is handed in, after the tutorial
skip, and in every later small talk (`gift_waiting`) until it is taken. Asked for, it opens at once: the talk counts from
there (the quest is handed in), and what Wick still had to say follows when the rack is closed (`QuestSession::rest`). Declining changes nothing about the
quests. While it waits he shows the `!`, and during the tutorial the tracker has a line for it in the
hub. What is on the rack is every item that is a training weapon (`ItemDef::is_starter`); a new weapon
class needs its line in `gift::plays`. It hangs under Melee, Ranged or Magic (`gift::section`).

The weapon goes into the hand if a beginner's one is there (common, level 1, not upgraded), else into the
bag. Somebody who hides their weapon (the wardrobe's *Hide weapon*) reads at the rack that they will see nothing
of it and how to show it again (`gift::unseen`). Which one was taken is
`QuestSave::training_weapon`, in the same save write as the item; it belongs to the character, so friends
choose for themselves. A training weapon is worth next to nothing sold or salvaged, so new characters
can't be milked for theirs (`exploits` test). Dev tools: `quest first_light none` gives the choice back
(with the quest).

## Formats

### Conditions

Externally tagged JSON, used by NPC `appear` / `dialogue` rules, dialogue `alt` texts and
choice `when`s, and quest `available`:

| Condition | True when |
| --- | --- |
| `{"all": [...]}`, `{"any": [...]}`, `{"not": c}`, `"always"` | logic |
| `{"flag": "f"}` | a character flag is set |
| `{"active": "q"}`, `{"done": "q"}`, `{"new": "q"}` | quest state |
| `{"step": ["q", 1]}` | active at that step (0-based) |
| `{"ready": "q"}` | every required non-talk objective of the step is done; in an NPC's rules and dialogue it also needs an open talk / hand-in for *that* NPC (and the items) — use it for turn-ins |
| `{"failed": "q"}` | its race ran out of time |
| `{"skill": {"id": "tending", "level": 5}}` | skill level |
| `{"item": {"item": 953, "n": 4}}`, `{"coins": 100}` | carried |
| `{"boss": "colossus"}` | boss defeated by this character |
| `{"met": "wick"}`, `{"since": {"npc": "wick", "secs": 3600}}` | talked before / not for a while |
| `"onboarding"` | a tutorial quest is active |
| `"gift_waiting"` | the first quest is done and Wick's free training weapon not taken |

### Effects

On dialogue lines (`do`, when shown), choices (`do`, when picked) and quest steps (`do`, when
the step completes): `{"start": "q"}`, `{"retry": "q"}` (re-arm a failed race), `{"flag": "f"}`,
`{"unflag": "f"}`, `{"give": {"item": 901, "n": 2}}`, `{"take": {...}}`, `{"coins": 50}`,
`{"pay": 20}`, `{"open": "shop|forge|stash|board|instruments|rack"}` (after the dialogue ends; `instruments` is what
Jory sells),
`{"waypoint": "zone"}`, `{"xp": {"skill": "stride", "rate": "medium", "mul": 1.5}}`,
`{"title": "id"}`, `{"dye": "id"}`, `{"companion": "id"}`, `"skip_onboarding"`.

### npcs.json

```json
{"id": "tamsin", "name": "Tamsin Quell", "role": "Cartographer",
 "sprite": "tamsin", "portrait": "tamsin", "stall": "tamsin_stall",
 "voice": "high", "color": [130, 210, 255],
 "appear": {"whisper_nook": {"not": {"flag": "tamsin_rescued"}}, "hub": {"flag": "tamsin_rescued"}},
 "barks": ["North is wherever I say it is.", {"say": "So that is where the road went.", "when": {"done": "blank_spaces"}}],
 "dialogue": [
   {"when": {"all": [{"step": ["lost_lines", 0]}, {"ready": "lost_lines"}]}, "start": "tamsin_found"},
   {"start": "tamsin_greet"}]}
```

`sprite` / `portrait` / `stall` are keys in `assets/npcs/npcs.json` (`stall` is their corner in the hub; `stalls`: {zone: key} gives them one elsewhere, `under`: {zone: key} draws what they hide under in their place); `voice` picks the dialogue
blip (`low`, `mid`, `high`, `chirp`); `station` (`shop` / `forge` / `stash` / `board`) makes the
NPC the keeper of that hub station (their sprite isn't itself interactive: they must stand in the
station's reach, `station_reach` in `nodes/props.rs`). An NPC stands where
a zone places it (`legend N npc tamsin`, see [LEVELS.md](LEVELS.md)); `appear` lists, per zone,
when it is there (zones not listed: always); `barks` are said in passing, at random: plain text, or `{"say", "when"}` for a part of the story (at most three lines of 28 letters). `offers` is a condition: while it holds the NPC shows the
`!` of a side quest, for something else they have (Wick's rack).

### dialogue.json

```json
"wick_greet": {"npc": "wick", "lines": [
  {"say": "Ah, spark.", "alt": [{"when": {"flag": "lanterns_relit"}, "say": "Every lamp lit."}],
   "choices": [
     {"say": "Any work?", "when": {"new": "lamplighters_dash"}, "goto": "offer"},
     {"say": "Goodbye."}]},
  {"id": "offer", "say": "Race the match?", "choices": [
     {"say": "Strike it!", "do": [{"start": "lamplighters_dash"}]}, {"say": "Later."}]}
]}
```

Lines run in order; `goto` jumps to a line `id` (`"end"` stops); `end: true` ends after the
line; a choice without `goto` ends the dialogue. `who` sets the speaker (an NPC id or
`player`; default the dialogue's `npc`). A dialogue that runs to its end counts as talking to
the NPC (`talk` objectives, `met`); leaving with Dash / Esc doesn't.

### quests.json

```json
"lost_lines": {"name": "Lost Lines", "kind": "main", "act": 1, "order": 5, "giver": "wick",
  "summary": "...",
  "steps": [
    {"text": "Find the missing cartographer", "objectives": [
       {"type": "enter", "zone": "whisper_nook", "text": "Reach the Whisper Nook"},
       {"type": "talk", "npc": "tamsin", "text": "Find Tamsin"}],
     "do": [{"flag": "tamsin_rescued"}]},
    {"text": "...", "objectives": [...]}],
  "rewards": {"coins": 80, "waypoint": "ivy_cistern", "items": [[901, 2]], "title": "...",
              "dye": "...", "xp": [{"skill": "wayfaring", "rate": "medium"}]},
  "next": "down_the_hollow"}
```

Side quests have `"kind": "side"` and `"available"` (a condition: the giver shows `!` and
offers it — the offer is a choice in their dialogue with a `start` effect). `next` starts the
next quest when this one completes (the main chain). `onboarding: true` marks tutorial quests.

Objectives (`count` default 1, `optional` doesn't block the step, `text` may use `{action}`
key tokens):

| `type` | Fields | Counts |
| --- | --- | --- |
| `kill` | `kind`, `elite`, `boss`, `zone`, `with_ally` | kills in your zone (anyone's); a boss with `kind` counts if already defeated |
| `enter` | `zone` | being there (once reached, stays done) |
| `discover` | `what` (`zone`/`waypoint`/`secret`/`lever`/`lamp`), `id` | zones / waypoints from your saved progress (count = total, or that one); secrets, levers and wakelamps as they happen (each lamp once a visit, whoever of the party woke it, if it was near you) |
| `reach` | `zone`, `x`, `y`, `r` | standing near a tile (a ledge) |
| `race` | `zone`, `secs` | reaching a zone before the timer (from the step's start or a `retry`) runs out |
| `collect` | `item` | holding the items (can go back) |
| `deliver` | `item`, `npc` | talking to the NPC with the items (they are taken) |
| `craft`, `upgrade`, `salvage`, `buy`, `sell` | | forge / merchant actions |
| `skill_level` | `skill`, `level` | |
| `buy_node` | `skill` | tree ranks learned |
| `ability` | `ability` (`mend`, `special`, an id; any ability if absent) | casts |
| `revive` | | reviving a downed ally |
| `emote` | `emote`, `zone`, `near` (`waypoint`, `shrine`, an NPC id) | |
| `talk` | `npc`, `dialogue` | finishing a dialogue with them, once the rest of the step is done |
| `chest` | `zone` | chests opened |
| `break` | | pots / crates |
| `action` | `action`: `move`, `jump`, `air_jump`, `wall_jump`, `dash`, `slash`, `pogo`, `heal`, `skills_menu`, `kit_menu`, `quest_log`, `map`, `rest` | tutorial / challenges |
| `flag` | `flag` | a flag set (by a dialogue) |
| `party` | | another player in your zone |
| `gather` | `skill`, `item` | items harvested from resource nodes (`Game::on_gathered`) |
| `catch` | `item` | fish landed (`Game::on_caught`) |
| `produce` | `skill`, `recipe` | things made at a production station (`Game::on_crafted`) |
| `feast` | `with_ally` | a camp-fire feast cooked (someone else ate it too) |
| `combo` | | Kindred Strikes (hitting a foe an ally put a status on; [COOP.md](COOP.md)) |
| `trade` | | a finished face-to-face trade |
| `music` | `what` (`notes`/`tune`/`together`), `tune` (a tune id), `near` (as for `emote`) | playing an instrument: notes (they count in eights), a written tune played through well, playing together with another player |
| `world_event` | `kind` (`vigil`/`hunt`/`rush`), `with_ally` | world events completed (goal reached; with another player there) |

Any objective may have `"early": {"quest": "loose_ends", "flag": "glintwing_early"}`: done while that quest is active, or in
an earlier step of its own, it counts from the start, and the flag stays for a dialogue to speak of (Edda's glintwing).

### Skill XP (`skills.json` `quest_xp`)

`rates` names flat bases (`small`, `medium`, `large`, `objective`, `met`; scaled with the
skill's level like other flat sources) used by quest `rewards.xp` and dialogue `xp` effects.
Every finished objective pays `objective` to the skill `objective_skill` maps its type to
(discoveries → Wayfaring, trading and hand-ins → Haggling, chests → Gleaning, forge work →
Anvilwork, abilities → Emberlore, revives / emotes / co-op kills / talks / music → Kinship, races →
Stride, ledges → Vaulting). Meeting someone for the first time pays `met` to `met_skill`.

## Adding an NPC

1. Add the entry to `npcs.json` and its dialogues to `dialogue.json` (a greeting with no
   `when` last in its `dialogue` rules).
2. Art: a module `tools/artgen/redraw/<name>.py` with `frame` and `portrait` (copy `bran.py`; rules:
   [ART_STYLE.md](ART_STYLE.md), "People"), its id in `PEOPLE` (`npc_art.py`) and at the end of
   `PORTRAIT_ROWS` (`redraw/people_kit.py`). Put empty sheets of the right size in place once,
   then `python tools/artgen/generate.py npc_art` and `python tools/artgen/verify.py` (checks
   every NPC has its sprite, portrait and stall).
3. Place it: a header line `place <x> <y> npc <id>` in a zone file (a free air cell over a
   floor; `legend X npc <id>` + a grid char works too); list the zone in
   `appear` if it should only be there sometimes.
4. `cargo test -p coop-client quests` lints the content (below).

## Adding a quest

1. Add it to `quests.json`; give its giver a dialogue rule for the turn-in
   (`{"ready": "<id>"}`) and, for a side quest, an offer choice in their greeting.
2. `cargo test -p coop-client quests`: every reference must exist (zones, enemy kinds, items,
   NPCs, skills, abilities, emotes, dyes, titles, waypoints, xp rates, flags read are set
   somewhere, key tokens), NPCs named in `appear` must be placed there, reach targets must be
   floor cells; the content tests then **play everything**: the main chain from a new
   character through dialogue (whoever you must talk to must be reachable at that moment),
   every side quest from its giver's offer to its turn-in, the tutorial skip and the choice
   branches. A dead end fails the test.

## Tests

- `cargo test -p coop-client quests`: every objective type, conditions, dialogue flow, chains,
  the save round trip, old-save bootstrap, the tutorial skip, the content lint and play-throughs.
- Smoke (`scripts/smoke.sh`): `quest-eaves` plays the six side quests of the Eaves; `--quest-bot` plays the opening quests through the real
  dialogue box; `--quest-ff` fast-forwards the whole main chain (real travel, real dialogues,
  stand-ins for kills and bosses); two clients check that a shared kill objective advances for
  both and a hand-in only for the one who hands in.
- The main path for a new character, by what checks it (a break anywhere fails a stage):
  - the opening: `quest-open` (the fight bot plays the tutorial through real dialogue);
  - Wick's rack: `weapon-gift` (keys, gamepad, mouse, a restart, an old save, two clients);
  - the story's logic, travel and every talk: `quest-ff` (stand-ins for kills and bosses);
  - getting there: `exits` (every exit walked), `cargo test reach` (every exit, NPC, quest
    objective and sheet of music lying about reachable without double / wall jumps), `gale-walk`, `waypoints`;
  - the fights at the strength the story expects: `critical-path` (nightly): the human-like
    pilot (real keys, real damage, the typical character of the zone's level) sweeps every story
    zone from Mossgate Walk to the Clock Case for 4 minutes and fights the six bosses to
    the end; it prints downs per zone and fails on a zone that can't be played or a boss that
    isn't beaten: 25 minutes (about six attempts) in the gear one finds, then, as a player would,
    25 more in forged gear (8 of 8 runs against the Counterpoise won so at the first try, 6 of 6
    against each of the others); a sweep stays in its zone (walked back in
    once if it leaves);
  - each boss's mechanics: `boss` to `boss5` (fast fights) and their co-op stages.

  First `critical-path` run (pilot round 3, one run each, so noisy): 3 downs in 4 minutes at
  Mossgate Walk (level 3), Rootwound (5) and the Hollow Drop (14); the Colossus and the
  Soughmother not beaten in 15 minutes, the Kilnwraith after 21 downs. Most of that was the
  pilot (no relics, no answer to a boss's moves, walking through thorn pits) and two arena bugs;
  the bosses were then retuned against a kitted pilot: [GAMEPLAY.md](GAMEPLAY.md#bosses-measured).

  The Falselight's first numbers (beaten in 1 run of 3) and its retune are in the same section.
- `--quest-shots=DIR` (windowed) with `--quest-talk=npc@secs`, `--quest-flags`, `--quest-done`,
  `--quest-start`, `--quest-at=x,y`: screenshots of the dialogue, the log and the tracker.
