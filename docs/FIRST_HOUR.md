# The first hour

What a new player meets, minute by minute, what was wrong with it when eight changes had just landed
together, and what is still to be decided. Five of the seven decisions have since been taken and
built ([below](#decided-and-built)). Played by the human-like pilot with real key events after
real menu keys (`--pilot-story`), and by scripted keys, consoles and two clients over a relay for the
rest; nobody human has played it yet.

## Check it again

```sh
scripts/smoke.sh first-minutes                 # ten minutes with a blade, ten with Wick's bow
scripts/smoke.sh first-play join-fails weapon-gift elite-session bounty-board
godot --headless --fixed-fps 60 --path godot -- --input-script=scripts/input/first_minutes.txt \
  --pilot-story=600 --seed=7 > run.log         # one run (about 90 s); add --story-gift=sling
scripts/first_hour_report.py run.log           # what was said, minute by minute
```

The stage fails on more than 2 tips or 10 notices (tips, banners, level-ups, messages) in any 60 s, a
notice said twice within 2 s, two HUD pieces on each other, a tip or objective with a key name nobody
knows, a first kill quest that takes over two minutes, or more than 4 falls. `cargo test` holds that
the first kill quest can be done on the road, and that hints name places and menu tabs that exist.

The pilot reads at about 200 words a minute, does as the tracker says, and takes the one side quest that
lies on the way. It can't climb the scaffold to the belfry or the belfry itself in good time (its
planner, not the level: `cargo test reach` walks both) and is helped on after a while; the log says so
(`helped on to`).

## Minute by minute (blade, seed 7)

| Time | What happens | What is said |
| --- | --- | --- |
| 0:00 | Title, Play: name, look, Solo | A name and a look are there already, by chance: type over them, roll again, or press on |
| 0:08 | Lanternrest. Wick, four lines and a choice (skip the tutorial) | tracker |
| 0:36 | Run, jump, dash, slash, break a crate | "Wayfaring 2" |
| 0:53 | Wick: a training weapon off his rack, now or later; tonics, Shellgrubs west of town | Quest complete, then New quest |
| 0:56 | Mossgate Walk: two Shellgrubs, a Bloomspitter between them | "Thornblade 2" |
| 1:30 | Skills page, first points, back to Wick | Quest complete, New quest |
| 2:00 | Pell, Bran, Odile (her candles), Hask; the first rest | New quest: Candle Ends |
| 2:45 | Wick: the lamps, the belfry | Quest complete, New quest; a title |
| 3:10 | The wax trail ends at the Wickling | tip: Your companion |
| 3:45 | Odile; then up the scaffold | tip: Gathering, at the first node one stops at |
| 5:00 | Sunken Belfry (foes level 8, player Combat 1): Mott | |
| 5:40 | Wick; then the Whisper Nook, above the belfry (level 11) | |

Whoever takes a bow does so before the first fight, about six seconds longer at Wick's, and gets the
"Shooting" tip then; everything else is the same.

## What was wrong, worst first, and fixed

1. **The first kill quest could not be done by most new players.** It wanted three Shellgrubs. The first
   one on the road was a Swift elite with 470 HP (a new character hits for 8) for *everyone*, because
   the elite roll is seeded by zone and foe; the third is an elite behind a lever gate nobody mentions.
   In ten minutes the pilot never finished it: 4 falls with a blade, 6 with a bow. Now two, both on
   the road, no rolled elites below zone level 5: done within a minute.
2. **An empty zone did not say why.** "None left standing" stayed silent while a foe stood behind a shut
   gate, and was one grey line that was gone in seconds. The tracker now keeps saying it.
3. **Nothing told how strong a place is**, and the story walks a Combat 1-3 character into levels 8, 11, 14
   and 26. Arriving more than 8 levels too low, a red line says so; the Party window too.
4. **Enter in the Party window did nothing** (it opened the chat behind it): a newcomer could not join
   their friend the way the window says.
5. **The first tip of the game was about a world event** in a zone many hours away, with a tracker and
   news of it. Events are quiet until the tutorial is done, and alone until one knows the zone; none starts
   around somebody alone in the tutorial.
6. **"Quest complete" was never seen**: "New quest" replaced it in the same frame, and one quest was
   announced before the one leading to it was complete. Banners queue now and keep off a zone's name.
7. **Tips in the middle of a fight**, for things run past, and about the skill point a quest was just
   about to explain. They wait for calm, for standing still, and come two a minute at most.
8. **Gamepad players were shown keyboard keys** (abilities, Hearthmend, party, inspect; and the shooting tip
   fell back to the keyboard text on a change of device).
9. **Where to buy a bow was a secret**: training weapons were rows 14-23 of the shop. They have a heading,
   a line on how each shoots, a fair comparison; Pell mentions them; prices one can't pay are red. The
   creator's "Weapon" tab says it is only a look.
10. **Untrue or unclear words**: waypoints light by touch, not by Up; resting is Up, *then Rest*; the lodging is
    beside, not above, the Trial Gate; "I'm stuck" does not heal; the bounce objective needs a blade;
    Glimmerdeep's east gate now has a sign on the side one comes from.
11. **HUD**: the folded tracker kept its tall box, a level-up lay on "You fell", the zone's name on the quest
    banner, chat text ran out of its bubble, "pet Pip" was offered in boss fights, the first skill point led to
    a tree without one. "Respawning" says where to. Said once instead of twice: rewards, titles, new quests.

## Measured

Ten minutes from a fresh install: before the review, after its fixes, and now with the five decisions
built (the blade run declines Wick's weapon, the bow run takes his bow):

| | Before, blade | Before, bow | After, blade | After, bow | Now, blade | Now, bow |
| --- | --- | --- | --- | --- | --- | --- |
| Quests done | 1 | 1 | 5 | 5 | 5 | 6 |
| Falls | 4 | 6 | 2 | 0 | 0 | 0 |
| First kill quest | not done | not done | 28 s | 43 s | 27 s | 43 s |
| Most tips in a minute | 2 | 3 | 1 | 1 | 1 | 1 |
| Most notices in a minute | | | | | 8 | 8 |

Difficulty: a four-minute sweep (`--pilot-sweep=240 --respawn=20`) as the typical character of the
level the story brings one there with, and of the zone's own; blade, two runs each:

| Zone (level) | At story level: foes / falls | At its own level: foes / falls |
| --- | --- | --- |
| Mossgate Walk (3) | Combat 1: 20, 17 / 2, 1 | 24, 20 / 1, 0 |
| Rootwound (5) | Combat 3: 8, 9 / 3, 2 | 14, 14 / 2, 1 |
| Sunken Belfry (8) | Combat 2: 6, 2 / 1, 0 | 4, 8 / 0, 0 |
| Whisper Nook (11) | Combat 2: 8, 5 / 2, 0 | 9, 9 / 0, 0 |
| Hollow Drop (14) | Combat 3: 2, 4 / 1, 3 | 13, 12 / 3, 3 |
| Glimmerdeep Hall (26) | Combat 4: 4, 4 / 4, 6 | 20, 20 / 0, 1 |

Ranged, one run each (foes / falls):

| Zone, Combat | Bow | Arbalest | Sling |
| --- | --- | --- | --- |
| Mossgate Walk, 1 | 13 / 1 | 16 / 0 | 22 / 0 |
| Sunken Belfry, 2 | 5 / 0 | 11 / 1 | 6 / 0 |
| Rootwound, 3 | 13 / 2 | 4 / 1 | 15 / 1 |

One run is worth +-30 %. At their own level the early zones play as intended; a ranged start is no harder.

**The first boss is not in the first hour.** The Lantern Colossus is level 30; the balance simulation puts Combat
5 at 0.14 h of fighting, 10 at 0.46 h, 20 at 2.3 h and 30 at 5.8 h, while the quests lead to its door in a
fraction of that (an estimate of twenty minutes on foot; the pilot didn't get there). A pilot at level 30 beats it in 1-4 attempts
([GAMEPLAY.md](GAMEPLAY.md#bosses-measured)); a fresh one was not measured to the win.

Resting: 145 tiles and 7 foes to the first shrine past town (`cargo test rest_walk`), within the rule of
[LEVELS.md](LEVELS.md#rest-points); no change needed.

## Decided and built

1. **A starting weapon.** Handing in the first quest, Wick offers one training weapon, free: ten kinds, a
   line each on how it plays and which skill it trains. A beginner has it in hand at once. It can wait: a `!` over
   Wick and (in the tutorial) a tracker line say so, and every talk offers it, also to a character who skipped the
   tutorial or comes from an older save. Once per character; training weapons sell for a coin
   ([QUESTS.md](QUESTS.md), `weapon-gift`).
2. **The ready-made Wanderer.** A first Play opens "Your first character": a name and a look by chance, so that Enter
   all the way gives everyone their own. Nothing is saved before Done
   ([PLAYING.md](PLAYING.md), `first-play`).
3. **A wrong server address** leads back to the connect screen: what failed, what to try, the address still there,
   "Play solo instead". The game starts only once the server has answered (10 s at most, with Cancel). A connection
   lost while playing goes on solo, as before ([COOP.md](COOP.md), `join-fails`, `reconnect`).
4. **Fixed elites.** Each zone's elites come from a seed drawn once and kept with the zone, so they differ from
   session to session and are the same for everyone there. A rest rolls anew for the fallen it brings back, and
   for the zones nobody is in; foes still standing next to a player stay what they are. Mossgate Walk still rolls
   none, no main quest up to level 26 wants a foe that can (a test holds that for every kill quest), and trials and
   the Sounding keep their fixed rolls ([ARCHITECTURE.md](ARCHITECTURE.md), `elite-session`).
5. **The board** posts hunts only for kinds of which at least two live where the character has been: after Mossgate
   Walk Shellgrubs, after Rootwound also Bloomspitters and Gloam Moths. Before one has left town the hunt's place says
   how to get one; the two other notices are always there. Everywhere visited, it is the board of old
   ([GAMEPLAY.md](GAMEPLAY.md), `bounty-board`).

## Open decisions

1. **The story outruns the character.** Combat 1-4 where foes are 8 to 26. Recommended: each main quest from *The
   Dimming* on names a Combat level ("Wick thinks you want Combat 8 for this"), and side quests and bounties
   fill the way there; or lower the levels of the first two acts' zones. Since then the gentle half of it is there: map, waypoint and quest log
   say how strong a place is, and the tracker names one thing that fits meanwhile ("On the way there", [QUESTS.md](QUESTS.md#playing-it)). No number changed.
2. **A friend's kills.** Next to a level-15 friend a newcomer went from Combat 1 to 4 in nine kills they hardly
   touched. Recommended: count a foe as at most 5 levels above you for shared XP.

## With everything on

Seven large features landed after the tables above. Looked at again with four runs of ten minutes (blade with two seeds, bow, sling) and a picture
every ten seconds:

| | Blade, seed 7 | Blade, seed 11 | Bow | Sling |
| --- | --- | --- | --- | --- |
| Most notices / tips in a minute | 8 / 1 | 8 / 1 | 9 / 1 | 8 / 1 |
| Notices / tips in ten minutes | 27 / 2 | 27 / 2 | 29 / 3 | 28 / 3 |
| Falls | 1 | 1 | 1 | 1 |

On screen there is the player frame, one quest and its next step, the quick bar and the zone's name; a tip or a banner now and then, never two
things over each other. Wick's rack has fourteen kinds under three headings (melee, ranged, magic) and "Let me think" is an answer. Two things were
wrong:

- **"Daily challenge done: 10 glints" in minute nine**, right after the first fall, to somebody who had heard of neither. Challenges now
  open at Combat 5, some way into the first hour (Combat 1 to 2 after ten minutes of story) ([CHALLENGES.md](CHALLENGES.md)), and a tip says what they are when they do.
- **Old Tollbar** sleeps on a ledge of the first road, off the way. Nobody stumbles into him, but nothing said that he can wait, and a beginner at
  Combat 1 loses to him five or six times in a row. The first sleeping giant one comes near brings a tip ([MINIBOSSES.md](MINIBOSSES.md#measured)).

## A second look, by hand

Played live with real keys and a pad (`--input-follow`, [DEVELOPMENT.md](DEVELOPMENT.md)), looking at every step instead of at the code. Routes: a new
character with the creator's choices changed, to the first road with a bow; the creator, a hammer and a fall with console help; a veteran's second character; two players in one
world (trade, inspect, duel, one down, travel, photo mode, an event elsewhere); arrivals in the Glimmerdeep, the Hollow Drop and the Cinderworks; shop, bag, filters, lodging. Quest
steps, signs and tips were read, and where they say a direction it was checked on the map. Worst first:

1. Most pieces of armour were drawn as something else (a "Riveted Helm" as a green hood, the best breastplate as a ragged shirt). Names and pictures are matched now, and a test holds every gear name to its picture.
2. Downed beside a friend, the seconds left stood under the box of a world event.
3. A hat or shirt picked in the creator lies over all armour found later, without a word. Putting armour on says so now.
4. Mott "by the west wall" stood beside Wick in the middle of town; the sign at the hole spoke of an "east wall" that reads as the far end of town; Nell's wrench was "halfway up" and is near the top.
5. Tab keys did nothing in the dressing room, where a pad player makes their first character, nor in a shop with a row picked.
6. A tip about a place ("Decorating") followed the player into the next zone and counted as read.
7. "Something stands between you" when two who want to duel only stood near a drop.
8. A filter kept from last time hid an epic helmet just found; an empty ability slot was silent; locked looks asked for "the matching gear" without naming it.
9. Words: notes to the programmer in four relics, "(optional)" twice in 13 steps, eight prompts without a verb ("[W] Bo"), "1 coins", "Esc back" on the title, "C0" for a friend just arrived.

Smoke stage `second-look` and the lints in `logic/text_lint.rs` hold most of these. Not judged: sound, feel, real graphics cards, a human's hands; regions 5 and 6 were only read, not walked.

### And a second round

Falls alone, combat with an arbalest, a censer and a maul, an instrument with somebody listening, every menu page with a pad, arrivals in regions 2 and 3; and what the game promises, held against what it does. Worst first:

1. Coins lost at a death "where you fell" vanished with the zone, and most deaths lead to a rest point in another one. They wait now, with the character (stage `fallen-coins`).
2. "Bring Jory Horn Chips 0/2" stood there with five of them in the bag; and the stash, which takes all materials with one press, was never named.
3. "Drop" looked like a way to give a friend something. Only oneself saw it, and it was gone with the zone. The button is gone now; *Destroy* asks.
4. The emote wheel offered number keys to a gamepad.

## Regions 2 to 6

Gone through with `--input-follow`, at the level, gear and story state of each place, most of it set by the console. By hand: the main quests of all five
regions, talked through with real keys, foes mostly felled by the console; every `west of`, `behind` and `above` in quests, signs and talk held against the
zone files. By the pilot, one run each: twenty-two zones (three minutes) and five arenas with a blade, a bow, a wisplamp or a maul, real blows. By two
players on one server, in the Slackwater: a shared kill, a fall with and without help, a chest, the Falselight (felled by the console), a whistle, a lodging.
Worst first, and fixed:

1. Wick says that quest places are on the map. People, bosses and foes were not.
2. "Wave at the light in the shrine's glow", the end of act 5: there was no light, and no word on how to wave.
3. What an event or a Trial pays could enter a foe standing near in the bestiary as beaten (stage `reward-no-kill`).
4. Farthing "under Upside Row" is over its upper street; "down" into it is east; Nell's wrench "halfway up" is near the top.
5. The camp-fire listed a recipe "found by experimenting" and has no such page.
6. 35 px from a fallen friend (30 is the reach) holding the key did nothing, without a word.

Then region 4 was walked with a bow and nothing but keys, from the Sighing Stair's top to the Soughmother's gate and back, with one fall. It showed what no text does:

7. The sign "part them, or strike from above" stood at the far end of the bridges the Cairnwardens hold, and the one about Hushpipers behind the piper. Both come first now, and a test holds it.
8. The Sighing Stair's updraft was four tiles too tall, went through the rock and lifted whoever walked on the floor above. A test holds that none does.

Measured afterwards (`enemy_ai/tests_view.rs`), who begins a blow outside the picture its target is sure to have (280 px to the
side, 172 up, 142 down): left alone the five bosses across their arenas (up to 678 px), the Glintwing from overhead, a piper's
motes and four rare foes; shot from afar, 34 kinds. Waiting until they are in view would let one shoot them for free, so they keep
their ways and the one they aim at sees a sign at the edge of the picture. Three foes stood where one falls into a zone (Hollow
Drop, Prism Chimney, Sighing Stair) and struck before one had landed; they wait elsewhere, and a test holds it.

### The way to the boss on foot, regions 2, 3, 5 and 6

Keys from a script outside that steers by what the script line `state` says is in view, the game frozen between two moves to look at
the picture; damage on. Blade in 2, sling in 3, wisplamp in 5, maul in 6. The script fights badly. Where it could not win, the
character was set down further on by the console, so **none of the four was walked in one go**:

- **2**: Hollow Drop, the Glimmerdeep, Echoing Pools, Geode Hollow (both chests), Fen's quest to its end, the Colossus's gate; the Prism Chimney
  downwards. Set down behind the shard pit for the hall's east half; started again at a higher level twice (22, then 30).
- **3**: the Gate, the Slag Galleries (both chests), the foot of the Bellows Shaft; the Crucible Hall to its shut gate. Set down on ledges in the
  Galleries and the shaft. The shaft from row 46 up and the hall's gate came in the second round (below); the Great Kiln's gate and the Ember Vault only looked at. No quest played.
- **5**: the Weeping Steps, Lantern Quay, the Tidelocks with their lever, Wreckers' Row, on foot. In the Bell Deeps set down behind both room gates; then the
  Falselight's gate. Not seen: the Pearl Cellar. No quest step finished.
- **6**: the Loose Stair, Riggers' Rest, Upside Row by the low road (its upper street not), the Assay, the Slack Lines (set down once, after a
  fall into the nets), the Long Plumb; set down behind its two room gates; the Counterpoise's gate. No quest step finished.
- **Two players** (one server, the top third of the Weeping Steps): one ahead, the other fell, bled out, came back at the entrance, fetched the lost coins and
  caught up. Nothing to mend.

Found and fixed, worst first:

1. The Glimmerdeep's ferry and lift, on the only way east, never stood near enough for the jump for half a second at a time (48 px up, a
   full jump is 51). They share a period now, and a test measures every pair of platforms. Falling in near the far side left no way out there; it has a step.
2. A shut gate said nothing about what opens it. Stand before it and it does.
3. An elite stonehorn noticed whoever travels to the Geode Hollow, a shellgrub whoever gets up at the Hollow Drop's shrine. A test holds every rest place.
4. Signs about vents and crumbling ledges stood behind them (Cinderworks Gate); a test holds these as well. The one at the lift-gate did not say where one climbs to its lever.
5. The Loose Stair's first leap went head first into a hanging stone; the quay's west end had a hole one tile wide that caught every run; the tide was first
   explained three pools late. (No test: looked at before and after for the stair, changed by the picture for the other two.)

Then a second round, with the owner's answers. The pilot takes the keys for a fight and gives them back (`--pilot-while=FILE`):

- **Bellows Shaft.** That one knock costs thirty rows was true in two lanes only (beside the vault's floor, and along the right wall); three ledges
  reach a little further now and 18 rows is the most, held by a test. Measured, standing seven seconds at each end and the middle of every ledge (level
  36, 181 HP, two runs alike): between rows 43 and 31 there was no place without hits but behind the vault's secret wall, up to 83 HP. The
  cinderpot of the vault's floor stands at row 16 now: that floor is safe to drink and wait on, the ledges from row 13 up nearly so, rows 37
  to 31 stay hard (up to 88 HP), and rows 19 and 16 are harder than they were (up to 72).
  Climbed with keys alone then, blade, level 36: from the shrine into the Crucible Hall in about nine minutes with many knocks and no fall to 0 HP. (Before the
  change the same script never got past row 46; it has also learned since.)
- **Room gates.** No elite is rolled for a place a room's gate waits for; one the zone's file names stays (test). Two opened by fighting, by the
  pilot: the Crucible Hall's (about seven minutes, most of them under a sparkmite it can't reach; the line read at "5 left" before and at "1 left", then it was gone and
  the way free), and the first in the Bell Deeps, in under a minute, where two elites had been too much before.
- **Slag Galleries**: the sign at the entrance names the way to the lever too.
- The nets under the Slack Lines lead into the Assay: meant, and left.

### What nobody had played: side quests, room gates, two byways, three bosses

Real keys from a script outside, the pilot for the fights, the console only for the ways between places (level, gear and story state set).
Fourteen side quests, every one from its giver to its hand-in and paid: Jory's Hot Goods, Small Repairs (region 3); Finders, Keepers, Bell Ringer,
The Usual, Twice, Salt and Sleep, Choir Practice, The Captain's Share (5); True Vertical, Loose Change, Night Bells, Line and Sinker, Cut the Cord,
The Assay (6). All can be finished alone; Bell Ringer and Choir Practice take a rest, and say so. The gathering games were won by hand in slow motion,
most of them with god mode on. Worst first, and fixed:

1. Upside Row: the one way to Farthing, a main quest, is a light well whose light ended where its ledges began. Two of its leaps rose far enough only from the last
   ten pixels or so of the ledge (70 ms of a run). The light fills the well now; a test holds that no way in any hollow hangs on such a leap (chests may).
2. Two finished quests for one person were both handed in by one talk, and what is said at the second was never heard (Marl's supper).
3. Quests for plants, ore, fish and brass did not say that they take level 44 to 50 in the trade; one read it in front of the hull.
4. The map had no mark for where such a thing grows.

- **Room gates**, opened by fighting, no fall, the line counting down to 1 and gone with the gate: the second in the Bell Deeps (4 foes, two to three minutes, Combat 48),
  both in the Long Plumb (3 and 4 foes, half a minute and a whole one, Combat 50). A foe of the hall below does not count, and the line says "near".
- **Pearl Cellar**: the way in, down the ledges, the Ferrymaster (Combat 48, 47 s, no fall), the tide and nine leaps back out. Its chests were only seen.
- **Upside Row**: from the door over the light well along the upper street to Farthing, and down the turning well to the far door. The script fell
  twice at first, to a thudkin and a lacuna it did not fight. The attic's mini-boss was left alone.
- **Bosses** with the pilot as the typical character of the arena's level, one run each: see the table. Entrance, marks, phases, spoils and the way out are as they should be,
  and Wick, Marl and Edda have their words for it afterwards.

| Boss | Combat | Attempts | The fight that won |
| --- | --- | --- | --- |
| Kilnwraith | 42 | 5: three lost in its last phase, one while the script stood still | 4:00 |
| Falselight | 50 | 1 | 4:40 |
| Counterpoise | 50 | 1 | 5:10 |

(The Kilnwraith's three losses fit the 1 to 4 attempts measured in [GAMEPLAY.md](GAMEPLAY.md#bosses-measured); one run says nothing about its difficulty.)

Seen and left: *The Assay* asks for Scrounging, Foraging and Delving 50 through the quests before it, a long way for somebody who follows the story.

And a last round, with a gamepad, with two players, and at the stations. Fixed on the way:

1. An Anvilback struck in the middle of a talk with Jory at the Cinderworks Gate; a slagworm lived two tiles from Nell and a Shellgrub on the floor of Jory's first stall.
   They stay behind a step now; a test holds that no foe on foot has a level way to somebody or a station.
2. The list of a station slid down half a page each time something was made, until the row one was on had left the screen.
3. Hats, companions, furnishings and feasts "unlock a dye", said their recipes.
4. The gate behind a boss said "1 left" of it; it has a name now. The givers of the fourteen side quests never mentioned one again; spoken to soon after, they do.

- **Gamepad, region 4** (Combat 50): Corra and *Cut Lines* from her word to her thanks, the waypoint menu to town and back, a tonic from Pell, a meal at the camp-fire, the bag, the
  Banner Bridges from end to end (23 HP lost) and the Breathing Hall to the boss's door. The reelhooks fell with the pilot's help, that is with keys: the script
  fights badly with a pad. The Breathing Hall's second gate stood open from before. The Sighing Stair and the Chime Spires were not walked.
- **Two players** on one server: *Horns Down* (the Glimmerdeep, Combat 26) and *Choir Practice* (the Slackwater, 48), one of them coming late both times. Each keeps a count of their own,
  a kill counts for both wherever both are in the zone, and both are paid. A Kindred Strike counts for whoever lands it. One who walks out of the zone gets nothing, and reads where the other went.
- **Crafting**: a Riveted Helm at the forge, put on; a Grilled Mudskip in the kitchen, eaten (95 to 102 HP); Soot Smudges at the still, unlocked, not put on. The materials came from the console.

Not done: a whole region with the gamepad without help; a mini-boss fought by hand or by two; sound.

## Known, not fixed

- A Shellgrub knocked into the Mossgate thorn pit stays alive down there: one has to go in after it.
- At 150 % UI scale tracker, tip, party list and chat together still leave only a strip of the world. (The prompt no longer covers
  anybody, the event tracker follows the scale, the quick bar no longer hides the lowest floor.)
- Not looked at: a human's hands, sound, other screen shapes, more than two players in the tutorial.
