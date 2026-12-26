# Old Fathom

The giant that friends call each other for: one foe far bigger than the screen's usual scale, in a place of its own. The one
place where its names, numbers and rules are fixed. (The word *fathom* in [the Sounding](ENDGAME.md) is where it has its name from.)

## The idea

The wardens measured the deep in fathoms. A fathom is a pair of arms held wide. In all those years nobody asked *whose*.

Whatever falls off the world falls past **Old Fathom**: stair ends, street lamps, kettles, doors, once a whole row of
houses. It picks them up and keeps them safe in its beard. Now that the balance hangs level and the lamps are lit again it can see where they came
from, and it has taken hold of the wardens' old line and comes up, hand over hand, to give everything back. It doesn't know
that it weighs more than the Underways do.

So nobody has to kill it, and nobody could. It has to **let go**: loosen its hands, take back what it brought, and keep the lamp
burning down there, so that it sees somebody is home. Then it is content, puts something down for everybody who helped, waves, and
sinks. Until the next time.

**Tone**: as the rest of the game: dry, kind, a little sad. It means no harm, and every hand it puts down is a ton.

## The place: the Lowest Landing

The last thing on the wardens' line: a mooring of dressed slate two tiles thick, sixty wide, with nothing under it but evening. Edda Trice looks
after the line down to it. In the middle stands the **Low Lamp**; at either end a **winch**; hung slabs over it to climb on. A covered alcove on the west side has the shrine, where whoever fell
is back within seconds; no blow reaches in there.

It is a room of its own like the Trials' halls (`godot/levels/landing/`), no place on the world map. One goes down by **the
Low Line**, a winch in Riggers' Rest, and while Old Fathom is on its way from every waypoint and shrine too. Friends who aren't that far may be brought along.

## When it comes

- **By the clock**: every two hours on the server's clock (at even hours, UTC), the same for everybody. A far, low horn ten minutes before, again one minute before.
  From then on it waits at the landing for twenty minutes: it only comes up when somebody is there.
- **When it is called**: whoever has levelled the Great Balance can send a light down the line at any time, for 400 coins (one player pays for all). The
  whole world reads it and has two minutes to come; whoever stands at the landing's bell can start sooner.
- **After a defeat** it hasn't gone far: the next call within a quarter of an hour is free. So is the next one for whoever paid for a fight that broke off.
- Nothing about it runs out: no season, no list for today, no reward that can be missed.

## The fight (6 to 10 minutes; alone up to 11)

What has to come down isn't its life but its **hold**. The bar says so. Each part goes on at several places at once, so there is always something of use to do: strike, shoot,
climb, crank, carry, or guard whoever does.

**The Low Lamp** is the party's own life: 100 of flame. Whoever falls dims it (alone by 30, among eight by 8); a hand that covers it, too. A lost lantern that is carried to it feeds it. When it
is out Old Fathom can't see the landing any more, and goes. If everybody is down at once (among two or more), it goes as well, and sets them down gently. So it does with nobody out on the
landing for 40 seconds, and, tired, after a quarter of an hour.

**Lost lanterns** drop out of the beard: now and then, and whenever something of its hold comes loose. Pick one up (Up), carry it to the Low Lamp (the bearer can jump and run but not strike); each one
feeds the flame, and when enough have come (four alone, one for every player more, fourteen at most) the lamp **flares**: Old Fathom looks into it, blinks, and for nine
seconds everything of it lies open.

### 1. Hands on the edge

Two hands come up out of the dusk and take hold of the landing, and over the edge a brow with a row of crooked houses on it, and two eyes.

- **Low**: round each wrist the line is wound and sealed: the **knot**. Strike it while the hand lies on the landing. When it comes undone, the hand
  lies open for a while, and the arm is a way up.
- **High**: at its temples two **snags** hold the hair of lines back: for bows, focuses and climbers. Each one loosened makes the hands slower.
- Its moves: **slap** (the hand goes up, its shadow stands on the floor, then it comes down; a low wave both ways), **sweep** (the hand is drawn flat over half the landing: jump it, or stand on a slab),
  **drumming** (four fingers, four marks, one after the other), **flick** (a bit of masonry, which can be struck back).

### 2. The haul

It takes a mooring line in either hand and pulls. On its side the landing goes **heavy**, on the other **light**.

- **Hold**: the two winches take the line back, as long as somebody turns them (hold Up). One turner is enough, three are quicker. Let go, and it runs back slowly.
- **Guard**: **ravels**, tangles of line with one button eye, climb out of the beard and go for whoever turns or carries. They are weak: work for anybody.
- **High**: the snags again, and the brow. With both winches home its hands come off the lines, and it lies with its chin on the landing for a moment.

### 3. Arm over arm

It comes all the way up. The chin lies on the landing, the crown stands above the highest slab, and everything it ever caught hangs in front of it.

- **Low**: the **Keeping**, the net under its chin with the lost lanterns in it.
- **High**: the wardens' **old line**, wound round the crown between the houses; one stands on their roofs. It shakes its head now and then: the roofs tremble first.
- **Protect**: a hand goes out for the Low Lamp, to see it closer. Strike it and it draws back; else it closes over the lamp.
- New moves: **sigh** (its breath shoves everybody along the floor; dash against it, or be on a slab or a hand), **hum** (one low note: rings over the floor, to be jumped), **double slap**, **shedding** (masonry on marked spots).

### Letting go

The bar is empty, everything stops. It looks at the lamp. One finger puts something down on the landing, very carefully. Then one hand lets go, and the other. Far down it lifts an arm and waves.

## Alone, with friends, with thirty

- **Its hold** grows with the players who take part, not with those who only stand about, and glides to the new number over some seconds, keeping its share: nobody sees it jump.
- **Harm** doesn't grow with the number of players. What grows is how much goes on at once: more marks, more ravels, more lanterns to carry.
- **No melting**: blows that come faster than a part can come undone count for less and less. **No dragging**: past its time in a part it gets tired, and everything counts for more.
- **Late joiners** find it as it stands. Whoever loses the connection finds it so again.
- **Fallen**: friends can get one up as ever. Else one stands at the landing's shrine six seconds later, whatever shrine was the last. A fall there costs no coins.

## Rewards

Everybody who took part is paid, once for each fight, by what they did for the time they were there: blows count, and so do cranking, carrying, guarding and getting friends up, each only up to a cap. Nobody
sees a table of who did most. (Rules: `crates/client/src/logic/giant.rs`; handed out in `nodes/game/giant_pay.rs`.)

- **The share** goes from 0.5 (only stood there) to 1.2. One kind of work done well is a full share, two or three are the most; more damage than a fair part
  adds nothing. Whoever comes for the last two minutes and lends a hand has a good share. Whoever did nothing and was there for less than 30 seconds took no part.
- **The first win ever**: *the Fathomed* (title), **Thumbprint** (for the lodging: a slab of slate it leaned on) and the named coat **Deep Pockets**.
- **Every first win of a day** after that, one more thing out of the beard, in this order: **Someone's Kettle**, the companion **Ravel**, the named cape **Owed and Paid**, **Crooked Chimney**,
  **Rope-Bound Coat**, **Beard of Lines**, **Lost Door** (for the lodging). After eight such wins one has it all; from then on it is one more lot of loot. Looks, title and companion belong to the
  account: another character gets what it still lacks.
- **What a first win of a day pays** besides: 68 coins and 570 XP (before the skill's own scaling) for each level of the fight, times the share, and four lots of good loot. That is what twelve to fifteen minutes
  in the last zones bring. With friends there, half of the XP goes to Kinship.
- **More wins on the same day**: 1.9 coins and 60 XP for each level, and one ordinary lot of loot: less than a third of what the same time in a zone brings, and less than a call costs. A thing that was missed today is
  there tomorrow and next year.
- **A defeat** pays up to six tenths of the coins and XP of such a win, by how far its hold came down. It brings no gift and doesn't use up the day's first win.
- **Darker worlds**: it is as much stronger as every boss, and the first win of a day may bring what those bring there.
- **Paid once, whatever happens**: a win is noted the moment it lets go. Whoever leaves, quits or crashes then is paid wherever they are next.
- A named piece that is sold or taken apart is gone: it is given once.
- **Deeds**: *Arms Wide*, *All of Its Pockets*, *Lamp-Bearers*, and a shuttered one ([DEEDS.md](DEEDS.md)).

## How it is built (protocol 32)

- **The rules** are `crates/sim/src/giant/` (no engine, no clock): `fight.rs` its course, `pose.rs` where its hands, its head and all one can stand on are, as a function of
  the state, `crew.rs` how it grows, `calls.rs` the clock, `seen.rs` what a game shows between two messages.
- **The zone** runs the fight (`crates/sim/src/zone_sim/giant.rs`). `GiantState` says how it stands: on every change, every two seconds, and in the
  welcome. `GiantAct` asks (call, ring, take, set down, bring, turn, let go). `GiantNotice` goes to the whole world. What can be struck are foes of the archetype `part`
  (ids 940 to 945; the ravels are 950 to 973): they don't think, the zone puts them where the pose has them.
- **Blows** are settled by each game for its own player, by the hand it shows. What a hand does begins on a screen when the message comes, and a blow waits for the end of its warning:
  a slow connection costs nobody their time to dodge. Flicked stones and falling masonry are shots of the zone like any foe's; the low waves are each game's own.
- **A break**: a zone that breaks goes on from the last state. One that can't is quiet again, everybody is told, and whoever paid has the next call free. A fight that everybody
  has left waits a minute and a half. If the server is gone, the game goes on with the fight alone, for the same pay.
- **The picture** (`nodes/giant_view.rs`) is a cut-out of some hundred pieces, put together from the pose ([ASSETS.md](ASSETS.md)). `pose.rs` and `tools/artgen/redraw/fathom_*.py` have the same
  numbers: change both.
- **For everybody**: every warning is a red rim, marks on the floor that fill up, a sound and its caption. High contrast makes the marks solid, the colour of hazards
  (Settings, Access) holds for them, the calm picture stops the swaying. Winches are held by one press, a lantern hands itself over at the lamp. Longer wind-ups hold for it, too, alone.

## Measured

By `--giant-bot`, which moves and is hurt like a player (a character of level 66; it climbs by a short cut):

| Players | Gear | Time |
|---|---|---|
| 1 | usual | 10.6 and 10.9 min, three or four falls |
| 1 | forged | 7.6 and 7.9 min |
| 1 | best | 6.6 min |
| 3 | usual | 9.7 and 10.1 min, 14 falls among them |
| 8 | usual | 8.7 min, 38 falls among them |

All of these were won. A bot does what is to be done without a word; people who don't know it yet will lose some.

The model party of the tests (`crates/sim/src/giant/tests.rs`) takes 8.8 min alone, 8.2 for two, 7.8 for eight and 6.9 for thirty; in the best gear there is 7.3 to 4.4.

A step of the fight costs the server 7 us alone, 24 us with eight and 54 us with thirty players on the landing who all fight (mean of the dearest part; a release build, one
core; 99 % of the steps with thirty take less than 0.11 ms). With thirty connections (`scripts/perf.sh net-giant30`) it is 28 us for the whole zone, and a game among them needs
1.7 ms of processor time a frame, 5.3 at the 99th percentile.

## Tests

- Smoke stages `giant-solo`, `giant-clock`, `giant-coop`, `giant-fall`, `giant-lost`, `giant-broken`, `giant-crowd` (`scripts/smoke.sh`).
- The bot's flags are in `game/giant_bot.rs`. The zone's: `--giant-in=SECS` (it comes so soon after a call), `--giant-every=SECS` (its clock), `--giant-hold=X` (its
  hold is so much weaker). Developer console: `tp lowest_landing`, `giant call|now|next|flare|out`, `fathom_pays`.
- `cargo test --release -p coop-sim giant -- --ignored --nocapture a_step_of_the_fight_costs`
