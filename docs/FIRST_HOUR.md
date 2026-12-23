# The first hour

What a new player meets, minute by minute, what was wrong with it when eight changes had just landed
together, and what is still to be decided. Played by the human-like pilot with real key events after
real menu keys (`--pilot-story`), and by scripted keys, consoles and two clients over a relay for the
rest; nobody human has played it yet.

## Check it again

```sh
scripts/smoke.sh first-minutes                 # ten minutes with a blade, ten with a bow
godot --headless --fixed-fps 60 --path godot -- --input-script=scripts/input/first_minutes.txt \
  --pilot-story=600 --seed=7 > run.log         # one run (about 90 s); add --weapon=sling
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
| 0:00 | Title, character select, name, look, Solo | A ready-made "Wanderer" stands first; a line says how to make one's own |
| 0:08 | Lanternrest. Wick, four lines and a choice (skip the tutorial) | tracker |
| 0:36 | Run, jump, dash, slash, break a crate | "Wayfaring 2" |
| 0:53 | Wick: tonics, Shellgrubs west of town | Quest complete, then New quest |
| 0:56 | Mossgate Walk: two Shellgrubs, a Bloomspitter between them | "Thornblade 2" |
| 1:30 | Skills page, first points, back to Wick | Quest complete, New quest |
| 2:00 | Pell, Bran, Odile (her candles), Hask; the first rest | New quest: Candle Ends |
| 2:45 | Wick: the lamps, the belfry | Quest complete, New quest; a title |
| 3:10 | The wax trail ends at the Wickling | tip: Your companion |
| 3:45 | Odile; then up the scaffold | tip: Gathering, at the first node one stops at |
| 5:00 | Sunken Belfry (foes level 8, player Combat 1): Mott | |
| 5:40 | Wick; then the Whisper Nook, above the belfry (level 11) | |

With a bow the "Shooting" tip comes in the first second; everything else is the same.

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

Before and after, ten minutes from a fresh install:

| | Before, blade | Before, bow | After, blade | After, bow |
| --- | --- | --- | --- | --- |
| Quests done | 1 | 1 | 5 | 5 |
| Falls | 4 | 6 | 2 | 0 |
| First kill quest | not done | not done | 28 s | 43 s |
| Most tips in a minute | 2 | 3 | 1 | 1 |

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

## Open decisions

1. **The story outruns the character.** Combat 1-4 where foes are 8 to 26. Recommended: each main quest from *The
   Dimming* on names a Combat level ("Wick thinks you want Combat 8 for this"), and side quests and bounties
   fill the way there; or lower the levels of the first two acts' zones. Now there is only the warning.
2. **A starting weapon.** There is no choice: everyone starts with a short blade and a training weapon costs 67
   coins, affordable after the second quest. Recommended: Wick hands over one training weapon of the player's
   choice after the first quest.
3. **The ready-made Wanderer.** Pressing Enter through the menus skips name and look, and two new friends
   look the same and stand on the same spot. Recommended: a first Play opens "New character".
4. **A friend's kills.** Next to a level-15 friend a newcomer went from Combat 1 to 4 in nine kills they hardly
   touched. Recommended: count a foe as at most 5 levels above you for shared XP.
5. **A wrong server address** ends in a solo game with a grey line. Recommended: back to the connect screen, as a
   refused join does (the smoke stage `reconnect` holds the present way).
6. **Fixed elites.** Every new character meets the same rolled elites (Rootwound: a
   Bloomspitter with 802 HP; the belfry: a Shellgrub with 895). Recommended: seed the roll by session too; the world's authority already tells the others.
7. **The board offers foes from later acts** (14 of 19 kinds). Recommended: only kinds of zones one has been to.

## Known, not fixed

- On a gamepad, moving Attack, Jump, Interact or the tonic to another button breaks the ability cast on it (older).
- A Shellgrub knocked into the Mossgate thorn pit stays alive down there: one has to go in after it.
- At 150 % UI scale tracker, tip, party list and chat together still leave a strip of the world, and the quick bar
  can hide spikes at the bottom of a zone. (The prompt no longer covers anybody, the event tracker follows the scale.)
- Not looked at: a human's hands, sound, other screen shapes, more than two players in the tutorial.
