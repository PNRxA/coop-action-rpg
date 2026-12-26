# Daily and weekly challenges

Three small goals a day and three bigger ones a week, picked to suit the character. They pay a few
coins, a material and **glints** (chips of lamp glass), which buy looks and nothing else. A daily is
5 to 15 minutes of ordinary play, a weekly about an hour spread over the week.

Code: rules `crates/client/src/logic/challenges/` (pure, unit-tested: `mod.rs` goals, saves and pay,
`pool.rs` what suits whom and the picking, `board.rs` counting, paying and the page's rows, `shop.rs`
the glint shelf, `walk.rs` where one gets to alone), play and pages `crates/client/src/nodes/game/challenges.rs`.

## Playing

- **Where**: character menu -> **Challenges**, or the **Bounty Board** in Lanternrest (tabs
  *Bounties*, *Challenges*, *Glint shelf*). There is nothing to accept or hand in: a challenge
  counts from the moment its set is there and pays the moment it is done.
- **The list** has today's three, what was begun yesterday, the week's three and what was begun last
  week, each with progress and time left. The details say whose deeds count, where to go (the
  nearest places you know) and what it pays. Below, *Also today*: the notices the Bounty Board has for this character, the week's featured
  [Lantern Trial](TRIALS.md) and the [Sounding](ENDGAME.md), so one page shows all that starts anew.
- **Notices**: steps are silent. A finished challenge says one line in the feed, with a soft
  sound. No popup, no banner, no word about a new day.
- **Opening**: at Combat 5, so that the first quests belong to the story, and once the character knows **three zones with foes** whose level is at most 8 above
  their Combat level and that they can get to alone (`OPENS_AT_ZONES`, see "Known" below). Until then the page says "Challenges
  open at Combat 5, once you know three places with foes." and which of the two is missing. A character of an older build who has a set
  already goes on (`may_open`). When they open, one tip says what they are and where to find them. Places a friend took a new character to, far
  above them, don't count.

## The goals

Counts grow in a straight line with Combat level; the table has them at Combat 1 and 50.

| Goal (template id) | Daily | Weekly | Whose deeds | Offered when |
| --- | --- | --- | --- | --- |
| Defeat foes of a kind (`kind`) | 10-16 | - | party kills in your zone | the Bounty Board would hunt it in the known zones (`bounties::hunts`: 2 or more of it, placed elites too); at most 3 times as many as there are (so never under 6) |
| Defeat foes in a biome (`band`) | - | 50-90 | party kills in your zone | 10 or more spawners there in known zones, placed elites too |
| Defeat elites (`elites`) | - | 5-10 | party kills in your zone | 2 or more elites placed in known zones by the level files, at most 3 times as many as there are. Which other foes turn out elite is rolled anew each session: those count too, but nothing is asked on their account |
| Defeat foes in a row unhurt (`unhurt`) | 5-8 | - | your own | always |
| Defeat a named foe (`named`) | 1 | 1 | party kills in your zone | its zone is known and at most 2 levels above. The list (`NAMED`) is the 31 mini-bosses |
| Defeat foes with a weapon (`style`) | 10-15 | 50-80 | your own: foes you hit with it | a usable weapon of the style is worn or in the bag, or Pell's training one is affordable |
| Land hits off the ground (`air`) | 20-35 | 121-200 | your own hits; an arrow, needle or coal counts by where you stood when it left your hand, echoes and burning ground never | always |
| Defeat foes with abilities (`ability`) | 6-10 | - | your own: foes an ability of yours hit | an ability that hurts foes is on the bar |
| Defeat a boss again (`boss`) | - | 1 | party kills in your zone | the character has defeated it and its arena is known |
| Visit different places (`visit`) | 4-6 | 8-16 | your own steps; Lanternrest doesn't count | 3 (weekly: 8) known zones besides Lanternrest and the arenas; never more than there are |
| Go to a zone (`reach`) | 1 | - | your own steps | a known zone two or more exits from Lanternrest, no arena |
| Gather with a skill (`gather`) | 6-10 units | 30-50 units | your own, anywhere | 2 or more nodes the skill is high enough for. Angling asks half (3-5, 15-25): a pool gives one fish at a time |
| Craft with a skill (`craft`) | 3-4 | 12-16 | your own | a repeatable recipe known from the start, at their level, made of what Pell always sells and their nodes give |
| Clear Lantern Trials (`trials`) | 1 | 3-4 | your own run, alone or together | Combat 5 |
| Clear one given trial (`trial`) | 1 | - | the same | Combat 5 |
| Clear the featured trial (`featured`) | - | 1 | the same | Combat 5 |
| Clear fathoms of the Sounding (`fathoms`) | 3 | 10 | your own dive, any depth | Combat 40 and the zone with the well known |
| See world events through (`events`) | - | 2-3 | you took part, alone or together | from the next day to the week's end (not during the tutorial, when none start around a lone player) the real schedule has at least 96 events in known zones (3 are asked from 144 on) |
| Hand in bounties (`bounties`) | - | 4 | your own | at least half of the hunts the board can post for them are of known zones, and 5 or more days of the week are left after today |
| Play written tunes (`tunes`) | 3-5 | 12-20 | your own: a [sheet](INSTRUMENTS.md) played through well (six notes in ten), any one, again or not | an instrument and at least one sheet are theirs |

- "Known" always means three things:
  - discovered;
  - at most 8 levels above the character's Combat level (`party::FAR_ABOVE`). At Combat 50, where
    training ends, no place they have been to is too far (`pool::suits`);
  - within reach **alone** (`walk.rs`): on foot from Lanternrest or from a waypoint they lit. An arena
    whose boss they never beat lets nobody through, and the old lift in Lanternrest only opens from
    below. So places a friend took them to count once they could go back there by themselves.
- **Your own kill** means you hit the foe, with a weapon, an ability, a bomb, a shot sent back or
  thorns; a friend may land the last blow. Losing health to anything, a burn or poison too, starts an
  unhurt run over, but the best run stays as progress.
- **Going somewhere** counts when you come in. Already being there doesn't: leave and come back.
- Foes that other foes call up (hushmotes, a boss's helpers) never count: there is no end of them.
- **A tune** has to be played: nothing counts while nobody touches a key, nor when it ends sooner after
  the last one than half the time it is written for (`in_tempo`: on a drum any stroke is right, so
  drumming on the keys would get through a sheet in seconds).
- No chest goals: chests only fill again in a new session.
- **Every challenge can be done alone.** Company is a bonus, see [Pay](#pay).

## How the date picks a set

- Each slot ranks all templates, and each template its options (which foe, which skill), by a hash
  of the day or week, the slot and a stable id (`pool::rank`). The character gets the first that
  suits them.
- World code, class and name play no part. Friends who can do the same get the same set, and
  knowing one more place changes little (tested: with one zone fewer, at least 85 % of the dailies are
  the same).
- Slot 1 is a fight (Fight, Style or Boss), slot 2 something calmer (Explore, Craft, Together or Music), slot 3
  anything. No category turns up twice in a set, and no goal is in the day's and the week's set at
  once. The categories are in `Goal::category`.
- A set is rolled when its day or week is first seen and **stored whole**. Levelling up, learning or
  losing something changes nothing in it.

## Days, weeks and clocks

- Days are UTC days and weeks the Sounding's: the day number divided by 7, so a new week starts
  **Thursday 00:00 UTC**. Online the clock is the server's, solo the computer's, as for the bounties.
- **A day that turns mid-fight takes nothing away.** A begun daily stays open until the end of the
  next day, a begun weekly through the first day of the next week, and pays for its own day or
  week. Untouched ones go. What you do meanwhile counts for the old one and the new ones.
- **A Lantern Trial** counts for the day and the week it was begun in, even if the challenge was
  untouched until then, and for those it is cleared in. The featured one counts only for the week
  whose featured trial it was.
- **A clock that goes back** a day or a week (solo clock against server clock) finds that day's set as it
  was: the sets next to the current one are kept, not rolled again. So are those of this computer's
  own day and week, next to those of a server whose clock is far off: a visit there costs nothing.
- **No streaks.** Nothing counts days in a row, and a missed day costs only that day's pay.

## In a world that goes on

A server keeps its worlds ([WORLD_STORE.md](WORLD_STORE.md)); sets, progress and pay stay in the
player's own files, so a server that dies or restarts changes nothing in them.

- What lies there already counts for nothing: foes that were down when one came, gates that stand
  open. A kill counts when it is reported while one is in the zone.
- The zone a session begins in is not gone to, after a reconnect either.
- Which foe we hit is forgotten when we change zones and when it comes back to life: foes are numbered
  anew in every zone.
- A gate somebody opened there stays open, so more may be within reach than `walk.rs` says, never
  less. Foes come back when someone rests, as ever.

## Per character, per account

| | Where | Why |
| --- | --- | --- |
| Sets and progress | the character (`Character::challenges`) | they have to suit who plays them |
| Glints and the ledger of paid slots | the account (`Account::challenges`) | looks are the account's, and more characters must not mean more pay |

A slot (day or week, and its place in the set) **pays once per account**, whichever character finishes
it. For the others its row says "paid to Ada". The ledger keeps the last 64 daily and 32 weekly
payments (21 days, 10 weeks). So each challenge also notes that it is **settled**: paid, or refused
because its slot had paid before. A character nobody played for months is not paid again.

A challenge that was finished but not paid (the game stopped in between, or the account's file
couldn't be written) is paid when the character is next played. Its set is kept until then, however
old (16 daily and 16 weekly sets at most, the oldest go first). The page says why it isn't paid.
The glint shelf sells nothing while the account can't be written.

Pay and purchases change both files (glints, paid slots and most pieces are the account's; coins, the
material, `settled` and furnishings the character's), so both are moves in the log between them
([ARCHITECTURE.md](ARCHITECTURE.md#two-files-one-move)): after a crash between the two saves the file
that is behind gets its side. If either can't be written, both go back to what they were.

Both save fields are defaulted: older saves load with none. In a save from before `settled` the ledger
decides once more. A goal this build doesn't know (a save
from a newer one; also a zone it doesn't have) is dropped and its slot picked again.

## Pay

| | Glints | With friends | Coins | Material |
| --- | --- | --- | --- | --- |
| Daily | 10 | 15 | 40 % of a level-matched bounty | 1-2 |
| Weekly | 30 | 45 | a whole one | 3 |

- The coins are a share of what a bounty pays at the character's Combat level
  (`Balance::bounty_reward`) and follow it wherever it goes. For scale: a daily pays 23 at Combat 1 and
  157 at 25, a weekly 58 and 394 (tested).
- The material is one that foes drop in the biome of the hardest known zone that isn't above the
  character. A biome whose zones all lie above Combat 50 is therefore never the paid one. With a full
  bag it goes to the stash; with that full too, its worth comes as coins.
- No XP and no gear.
- **Friends' bonus**: half as many glints again if at least half of the steps were made with
  another player in your zone. Going somewhere is such a step if someone is there, or comes after
  you, within 5 seconds (`ARRIVAL`); online it is therefore counted that much later when you are
  alone (counted from when the zone has answered). Only glints: coins and material stay the same.
- A full week is 300 glints alone and 450 in company. An account holds at most 999,999.
- All numbers are in `PAY` and `FRIENDS_PCT` (`challenges/mod.rs`).

What `logic/exploits.rs` holds the pay to, at Combat 1, 10, 25 and 50:

| | Bound |
| --- | --- |
| A day's three, coins | at most half of what the day's three bounties pay |
| A day's three, coins and average materials sold | at most half of the bounties' coins and materials |
| A week's three, coins | at most three bounties |
| A week's three, the dearest materials sold | at most half of three bounties' coins |
| The same, sold by the friend who haggles best | at most three bounties' coins |
| Goods passed round (market, chest, gifts, stash, Pell) | move no challenge; what a "bring N" bounty took is gone |
| What glints buy | is no item: it can't be sold, listed or given away |
| XP | none |
| Other characters, new ones, a set thrown away, the clock a day back and forth, reloads | each slot pays once |

## The glint shelf

| Piece | Kind | Glints | In its week |
| --- | --- | --- | --- |
| Tallowlight | dye | 60 | 45 |
| Wickblue | dye | 60 | 45 |
| Lampblack Rose | dye | 80 | 60 |
| *Day-Keeper* | title | 60 | 45 |
| *Wick-Trimmer* | title | 80 | 60 |
| *the Everlit* | title | 200 | 150 |
| Pocket Almanac | look (hip) | 100 | 75 |
| Glintglass Brim | look (headgear) | 150 | 112 |
| Tallykeeper's Mantle | look (cape) | 180 | 135 |
| Tally Lamp | badge | 90 | 67 |
| Glintworked | title style | 120 | 90 |
| Jar of Glints | furnishing | 70 | 52 |
| Almanac Board | furnishing | 90 | 67 |

- All 13 pieces come to 1340 glints: about four and a half full weeks alone, three in company.
- **Everything is always on sale and nothing ever leaves the shelf**, so a break costs no piece. One
  piece a week is 25 % off (rounded down), every piece in turn: 13 weeks for a round.
- Pieces are the account's, for every character. Furnishings go to the storage of the room of the
  character who buys them ([LODGINGS.md](LODGINGS.md)).
- Each piece is sold once (a furnishing once per character). They can't be earned any other way.

## Adding to it

**A goal** (`logic/challenges/` unless named otherwise):

1. `mod.rs`: append a variant to `Goal` (saved: never rename one), with its `count`, `category`, `key`
   and, if it names something, `is_known`. If nothing reports it yet, a `Deed`.
2. `board.rs`: how a deed counts (`step`), the `title` and whose deeds count (`detail`).
3. `pool.rs`: a template in `TEMPLATES` with its counts and when it is possible. The template's id goes
   into the hash: never rename it. If it has a place, add it to `Known::places`.
4. `nodes/game/challenges.rs`: send the deed, and read the goal in `goal()` for `--challenge-set`.
5. `tests.rs`: `Judge::problem` (is it possible, worked out from the data and not from the pool),
   a case in `each_goal_counts_its_own_deeds`, and `deed_for`.

It must be possible alone, on any day, for everyone it is offered to.

**A named foe** (rare foe, mini-boss): append it to `NAMED` in `mod.rs` (id, name, the zones it can
turn up in) and send `Deed::Named` with its id when the party fells it, besides the ordinary
`Deed::Kill`. It is then offered, daily and weekly, to characters who know one of its zones. It has
to be there for a lone player who goes looking, on any day: the 400-day test only checks that they
know one of its zones, not how often it turns up. Ids are saved: never rename one.

**A biome, zone or foe**: nothing here. Foes, elites, bosses and nodes are read from the level files,
zone levels from `crates/sim/data/zone_levels.json`, materials from `balance.json`, names from `compendium::ENEMY_KINDS`. A biome without
a table in `loot.biomes` would pay the ruins' materials. `exploits::challenge_pay_stays_modest` checks
the pay against every biome's materials at Combat 50 by itself. Every zone needs its level in
`zone_levels.json`: a goal to go to one without is dropped.

**A weapon style**: automatic. Every skill in `skills.json` with a weapon class is in the pool, once the
character has a weapon of it or Pell sells a training one they can pay for.

**A shelf piece**, by kind:

| Kind | Where |
| --- | --- |
| Dye | `cosmetics::DYE_CATALOG`, source `Challenge(price)` |
| Title | its name in `compendium::TITLES`, its price in `challenges/shop.rs` `TITLES` |
| Look, badge, title style, pattern, stance, companion | source kind `challenge` with a `price`: `CHALLENGE_SHOP` in `tools/artgen/cos_catalog.py` |
| Furnishing | source `G` and a price in `tools/artgen/lodgings_art.py` |

Prices are 50 to 200 glints (furnishings from 60; tested). A piece without a price is not for sale. A new
piece changes whose turn the weekly reduction is, nothing else. Never take one off the shelf.

## Tests

- `cargo test -p coop-client challenges`:
  - every set of 400 days for a new, a middle and a finished character, one in the tutorial and one
    whom a friend took past a boss is full, varied and possible
    alone, checked against the level files, recipes and schedules without the pool's own code;
  - every template turns up for the finished character and none is over 20 % of the dailies or 22 % of
    the weeklies picked (34 % for the new one, who has less to pick from); every foe, biome and
    weapon style comes from the data;
  - the ranking is pinned (a new build must pick the same); friends get the same;
  - what counts for each goal and what doesn't; the friends' bonus; a made-up named foe from pick
    to done;
  - days, weeks and clocks; a slot pays once per account, also when the ledger has forgotten it;
    what is owed waits; a full bag loses nothing;
  - damaged, oversized and newer saves; the shelf sells each piece once, all or nothing, and each has
    its week.
- `exploits::challenge_slots_pay_once_whatever_is_tried` and `exploits::challenge_pay_stays_modest`.
- `tests/save_compat.rs` `challenges_default_and_round_trip`: saves of older versions load with no
  challenges, what is played afterwards survives, and a save without `settled` isn't paid twice.
- Smoke stages: `challenges-solo` (counted and paid once, over a restart and with a second
  character; an account that can't be written; thorns and burning), `challenges-rollover` (the day turns mid-fight), `challenges-coop` (party kills, going
  places together, the friends' bonus), `challenges-kept` (the server dies in mid-challenge),
  `glint-kill` (killed between the saves of pay and purchases),
  `challenges-mouse` (also clicks while a friend's kills change the page), `challenges-input` (the pages with real keys and a gamepad),
  `prof` (crafts count at once), `music-tunes` (a written tune counts), `ui-audit` (the page, also while a friend plays on).
- Test hooks: `--challenge-day=N`, `--challenge-turn=SECS`, `--challenge-set=<goal,...>`,
  `--challenge-glints=N`; the log lines start with `[challenge]`.
