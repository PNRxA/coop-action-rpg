# The Dead Mile (the lamp cart)

A journey in which everybody does something else. One lamp, one road, and more to do than one pair of hands has. This page fixes
its names, rules and numbers; what was measured stands at the end.

## The idea

The lamp at **Mile's End** was due its oil on a Tuesday, nineteen years ago. **Hob Tallow**, carter (Cinderworks Gate, from region 3 on), is late. The
road there is dead: no lamp on it has burned since, and the dark has moved in. So the oil goes as it always did: on **Patience**, a hand cart
with a lamp as tall as a door. ("That's her name. She hasn't any.") Tallow is no family: every carter on the Mile takes the name, after Nan, the first lamp there was ([EAVES.md](EAVES.md)). Where her light falls one can stand. Elsewhere not for long.

10 to 15 minutes, one player or any number, different every time. Nobody is given a part: things lie about that want doing, and whoever is next to one does it.

## The rules

- **The lamp** holds 100 of oil and eats it all the time. What is left is how far it shines (70 to 220 px) and how it looks: *bright* (60 and more), *good*, *low* (under 25), *out*.
- **Your wick**: 9 seconds in the dark. It fills again in any light (the cart's, a lit waylamp's, a can's small glow, the two ends, the rest). Empty, the dark takes 4 % of Max HP a second; armour doesn't help, and a hazard ward takes off half of it at most.
- **The cart** rolls while its lamp burns. Every foe that hangs on to it slows it and drinks.

| Job | How | Notes |
|---|---|---|
| **Push** | Up at the cart: shoulder to it until you move away | 4 are of use; downhill the same hands are the brake |
| **Oil** | Cans stand on ledges off the road, each with a small glow. Up takes one, at the cart it pours itself (+30) | Hands full: no fighting. Put down or dropped, it stays where it is |
| **Guard** | Foes come out of the dark for the cart and whoever works | Ordinary foes of the region |
| **Ahead** | Winches, planks, shutters and lamps of the next set piece | Can be done before the cart is there |
| **Waylamps** | A can brought to a dead lamp by the road lights it for good | Never needed (but in *the Three Lamps*): a safe island, and worth more at the end |

## The road

`Start - 3 set pieces - the Rest - 3 set pieces - the Long Hoist - Mile's End`, drawn from eight by the run's seed (no piece twice), each in two or three
variants, in the stone and with the foes of a region the level allows. The start teaches one thing at a time: push (the cart won't start alone here), one can in plain sight, then ten steps of dark.

| Set piece | What is different |
|---|---|
| **The Low Gate** | A grille too low for the lamp. Winches ahead of it, one of them high up |
| **The Short Planks** | A hole in the road. People hop it, the cart wants planks; they lie about |
| **The Thick** | The dark stands like wool: the cart only gets through with a bright lamp. Bring oil first |
| **The Draught** | Wind drinks the oil at thrice the rate. Shutters along the road stop it, and work loose again |
| **The Waiting Hall** | Something holds the wheels until it is fought off |
| **The Long Slope** | Downhill. Unheld she runs away, leaves everybody in the dark and spills oil at the bottom |
| **The Three Lamps** | A door of dark that opens when the lamps beside it are lit |
| **The Sunk Yard** | No oil by the road at all: it lies down in the yard, together, far out |

**The Rest**: a wayhouse with a fire. No dark, no foes, shrine, full lamp. The cart waits for a hand on its bell.
**The Long Hoist**: the cart goes up a shaft in a cage, by its winches, oil on the ledges it passes, foes from every side and the dark climbing after it. All the jobs at once. Whoever falls off climbs after it by the ledges, or goes up the chain at its foot (Up). At the top the lamp is given to Mile's End, and the whole road lights up behind you.

## Alone, with friends, with eight

Everything goes by who is there *now*; nothing is counted out once.

| Players | 1 | 2 | 4 | 8 |
|---|---|---|---|---|
| She rolls by herself (px/s), each pusher adds | 13, +5 | 8, +6 | 6, +6 +5 +4 | 5, +6 +5 +4 +3 |
| The lamp eats (a second) | 0.45 | 0.6 | 0.85 | 1.3 |
| Winches, planks, lamps, shutters wanted | 1 | 1 to 2 | 2 | 2 to 3 |
| Foes at once; between two waves | 2; 30 s | 3; 27 s | 5; 25 s | 8; 24 s |
| The hoist (px/s) with everybody at its winches | 7 | 10 | 10 | 8 |

Foes have half of their usual health and hit at 0.8 of it (one has a cart to mind as well); since a party meets more of them, each grows only for a third of it (4 to 6 players count as two, 7 to 9 as three). From four players on the hoist wants two at its winches. Nobody's absence costs a journey: whoever has done nothing for 20 seconds (no step of their own, no blow, no hand on anything) is no hand: winches, planks, lamps and shutters don't count on them, and the dark sends as many foes as the others can keep off; and where the cage wants two, one gets it up as well, at 4 px/s (the tracker says that one more is missing). What one has turned doesn't slip back while nobody else has a hand in it. Winches stay where they are when one person lets go, and slip back slowly among more. Whoever comes in stands at the cart. Whoever goes
drops what they carried where they stood. Somebody who falls costs the lamp some oil (alone 15, among eight 5) and gets up at the cart after six seconds, if no friend is quicker.

## Seen, heard, eased

A foe that strikes comes forward out of the dark as it winds up, with its mark and the line of its attack; shots fly over the dark. Under 25 % the oil's bar turns to the colour of a warning and a low
tone is heard, wherever one is, again every nine seconds. When she is out of the picture, a mark at its edge like a friend's points to her and says how full her lamp is; where she is is read aloud once. The quest tracker steps aside for the journey; what its line wants done is read aloud whenever it is something else. Whoever has only pushed for a while, with no foe about and the lamp not low, reads one of Hob's notes, tied to the
handle: at most six on a journey, none twice (`NOTES` in `logic/haul.rs`). Each player reads their own. Of the [assist options](GAMEPLAY.md#assist-options) *Time to react* lengthens your own wick, *Hazards*
eases what the dark takes, and for somebody alone *Foes' wind-ups* makes her oil last as much longer, as with the foes only until a second player is there.

## How it goes wrong

Low lamp: less light, a slower cart, more foes. **Out**: the cart stops, and the dark drags it back, at most to the last stop it had passed, while the **cold** climbs (70 s from nothing to full). One can relights
it, and the cold goes down again. Only a full cold ends it: the dark has the cart. Everybody is paid for the way they came, and Hob has the cart back by morning; they never say how.

If everybody leaves, the road waits 90 seconds (a lost connection) and is given up then: whoever comes by its name later is taken back to Hob. So long his menu has the way back to her, also after the game was started anew; to friends who are still on the road it leads anyway. Roads are never written to disk: a server that stops ends the journey (whoever goes back then stands at Hob's again, and is told). **"I'm stuck"** leads to her side, and for whoever stands there already off the road, back to where they came from.

## What it pays

- **The day's first journey**: 40 coins and 340 XP for each level, 3 lots of loot, 6 seals (the Trials'); with friends half of the XP goes to Kinship. Waylamps add 5 % each, up to 25 %.
- **More on the same day**: a sixth of it, one lot, one seal. **Lost**: up to half of that day's due by the way made, once a day; a later one that day a sixth by the way made. The first journey stays open.
- Once per run, to whoever was there for a minute or a third of it, whatever they did. Whoever leaves or drops out and comes back has been there as long as before.
- **Only to show**, one a day: *Patience's Lamp* (lodging), the title *Lamp-Carter* with it, the dye *Lamp Oil*, *Patience's Bell* (lodging: it rings). No power.

## How it is built

- **Rules** `crates/sim/src/haul/`: `road.rs` puts a zone together from the pieces in `crates/sim/data/road.txt` by its id, `haul-<seed>-<level>` (hex; the level is the opener's Combat level, at most 50), like the Trials; `run.rs`
  is the journey, a plain state machine. `zone_sim/haul.rs` runs it in the zone: cart, oil, cold, works, cans and waves are decided there.
- **Wire** (new messages, in commits of their own): `GameEvent::HaulState(HaulSnap)` on every change, every second and in `ZoneWelcome::haul`; `HaulAct { act, arg, pos }` (begin, push, take, drop, turn, rest, go on); `HaulNotice` to the whole world.
  Pouring, laying a plank and lighting a lamp the zone sees by where the bearer stands. The screens roll the cart on between two states.
- Your own wick and what the dark takes are yours, as all harm to you is.
- **Saves**: one defaulted field in the character (`haul`: today's pay, what one has been given, how often, and the journey one is on with the time there); the version stays 5. An older game drops the field, and with it only today's pay (so one more
  first journey that day) and the counts. The gifts are noted where every version keeps them, the furnishings in the lodging, title and dye in the account's milestones, and come back from there.
- **Bots**: the pilot (`--pilot`) has a strategy for the road (`logic/pilot/haul.rs`).

## Measured

The human-like pilot (`--pilot=competent`, real keys, real damage, a typical character) at level 32, start to end. It knows what to do next and
never stands about, so people take longer. Roads `7`, `2a`, `51` are the seeds.

| Pilots | Road | Time | Outcome | Lamp at its lowest | Nothing to do: longest, share | Only pushing: longest, share |
|---|---|---|---|---|---|---|
| 1 | 7 | 8:51 | home, no fall | 41 | 0 s | 35 s, 33 % |
| 1 | 2a | 10:34 | home, no fall | 7 | 0 s | 32 s, 25 % |
| 3 | 7 | 8:31 | home, no fall | 32 | 0 s | 51 s, 37 to 39 % |
| 3 | 51 | 9:34 | home, no fall | 31 | 0 s | 44 s, 29 to 45 % |
| 8 | 2a | 9:36 | home, no fall, 13 waylamps | 13 | the two on guard 20 s, 25 to 31 % | 32 s, 21 to 30 % |
| 8 | 51 | 10:15 | home, no fall, 9 waylamps | 28 | the two on guard 30 s, 29 to 34 % | 37 s, 20 to 38 % |

"Nothing" is no job, no foe near and empty hands; the time at the Rest doesn't count. The others of eight never stood idle. With the Eaves in the game one took 9:17 on road 51 and three 9:03 on road 7. Two pilots (an earlier build) took 11:11 on road 7, with one fall.

## Tests

- **Rules** (`cargo test -p coop-sim haul`): every road has its pieces, no two alike, and what is on it stands on something; hands that know what to do bring her home, alone and together; hands that do
  nothing lose her, in stages; whoever leaves or falls lets go of everything; one is set down on firm ground at her side all along the road; a bad state from the wire is tamed.
- **The way** (`cargo test -p coop-client dead_mile`): every can, winch and lamp can be walked to and back from, with the plain jumps.
- **Smoke** (`scripts/smoke.sh`): `lamp-cart-solo` (the whole journey, paid once; the second of the day little), `-coop` (two from the rest on), `-late` (somebody comes half-way), `-can` (somebody's
  game ends with a can in hand), `-left` (everybody leaves: back within a minute through Hob, and too late), `-lost`, `-8`.
- Flags: [DEVELOPMENT.md](DEVELOPMENT.md).
