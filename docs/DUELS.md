# Friendly duels

Two players who stand face to face can fight a duel: a small ring, a countdown, a fight that costs nobody anything.
Rules: `crates/client/src/logic/duel/` (pure, tested without the engine); glue: `nodes/game/duel.rs`, the menu, the card and the
strip `nodes/game/duel_ui.rs` and `nodes/duel_hud.rs`, test bots `nodes/game/duel_bot.rs`; messages `crates/protocol/src/duel.rs`.

## For players

**Asking.** Up next to a player opens a small menu: *Trade* (in focus) and *Friendly duel...*; so does their row in the Party
window. The duel's page has its rules, as they were last time, and *Ask for a duel* in focus:

| Rule | |
| --- | --- |
| Until | *the last light*: each has a light of 100; whoever's goes out first loses the round. *12 hits*: each has twelve flames, a blow takes one, a hard one up to two |
| Rounds | one, or best of 3 |
| Even footing | on: gear, levels, crits, skill trees, named gear and assist options don't count, everybody has the plain moves (no double jump, no wall jump). Off: gear counts, softly |

The other one gets a card at the right edge that names the rules: hold Jump to accept, Dash for no, or click, for 20 s (longer with
*Messages stay* and *Time to react*). Like a trade's ([COOP.md](COOP.md#trading)) it is
answered by a hold that began standing still, never by jumping or dashing about, and waits while they are busy.
After a no the same player has to wait for a minute before another card comes up. Asking each other is a yes; the rules are then those of whoever came into the world first. Settings -> Gameplay ->
*Requests from players* turns duels, trades or both off: whoever asks reads "Ada doesn't take duels just now", and no card comes up.

**The fight.** Two lantern posts and a line of chalk mark the ring: up to nine tiles to each side of the two, ending at walls and
three tiles before a drop or a way out. Both go to their places (after 8 s it begins wherever they stand), 3, 2, 1, Go, large over the middle of the ring
for everybody who sees it, and a bell.
The strip at the top shows both lights and the rounds won, as pale lilac bars with notches, or twelve flames in a duel to hits: a
look of its own, so nobody takes it for health. (With a larger UI it stands between the player frame and
the party list, the lights under the names.) The nameplates and the player frame show the light in place of health too, for
everybody in the zone.

- **Everything one can fight with works**: slashes, charged swings, bouncing off the other's head, arrows, bolts and stones, wisps,
  needles, coals and burning ground, abilities. It meets the opponent alone: not foes, not those who watch.
- **Dodge** with a dash or a blink. **Deflect** with a slash towards the blow or the shot as it arrives; two slashes at the same
  moment both ring off. Whoever's blade is turned aside is thrown back a little. Splinters, burning ground and clouds can only be
  dodged.
- After a blow one is safe for half a second (1.75 s in a duel to hits).
- Out of the ring there are three seconds to come back, or the round is lost. A round lasts 90 s at most, then more light wins.
  Even, or both out at the same moment: the round is played again, once in a duel.
- Kindle, cooldowns, quiver and glow are full, or cold, at the start of each round. Ailments don't take (a blow's weight has them
  in it). There is no mending, nothing from the bag, no trading, travelling or music until it is over.
- *Give up the duel* is in the pause menu. Leaving the zone gives up too, and so does going twenty tiles beyond the ring. Before the
  first round has begun nobody wins by that: the duel is off.

**Afterwards** everything is as it was: health, kindle, cooldowns, ailments, quiver, glow, meals, bag, coins. No XP, no coins,
nothing for quests, challenges or the compendium, and no deed but two of its own ([DEEDS.md](DEEDS.md)): *No Hard Feelings* and
*Nothing Personal*, won or lost. A tally is kept, which others see when they inspect you ("Duels: 4 won of 7").
A lost connection, a closed or frozen game, or a foe that joins in breaks the duel off: it counts for nobody.

**Where not**: in a trial or the Sounding, in the arena of a boss that lives, in a lodging, while a world event runs in the zone, within 5 s of a
real fight, with a foe awake nearby (20 tiles), while either is down or in a menu, or without eleven tiles of open floor. Lanternrest's
streets are fine.

## Weights

A blow's weight is a share of a whole light, from a table by weapon class (`logic/duel/weights.rs`), times how well it was done:
the draw and distance of a shot, bounces, a bright focus, how many lights go up (0.4 to 1.5). An ability's comes from its power in
`abilities.json`. Reach and speed land more blows, so they weigh less; what takes long to draw weighs more.

The table was set by letting bots with the real movement, blades, quivers and focuses fight all pairs on a flat ring, with a
network's delay between them (`logic/duel/sim.rs`, 24 rounds a pair, 4368 in all; `cargo test -p coop-client --lib duel::sim -- --nocapture`
prints it again, `duel::sim::tune -- --ignored --nocapture` looks for better numbers). Points are of a light of 100.

| Weapon | Blow | Charged | A second in reach | A round | Rounds won | To 12 hits: an ordinary blow | a round | won |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Short blade | 4.0 | 6.5 | 4.8 | 37 s | 51 % | 1.5 | 22 s | 54 % |
| Long blade | 3.4 | 5.5 | 3.7 | 40 s | 57 % | 1 | 23 s | 46 % |
| Hammer | 7.4 | 11.2 | 12.3 | 29 s | 48 % | 2 | 18 s | 62 % |
| Spear | 2.9 | 4.7 | 3.1 | 40 s | 62 % | 1 | 22 s | 66 % |
| Dagger | 5.3 | 8.6 | 7.2 | 31 s | 47 % | 2 | 19 s | 56 % |
| Axe | 5.0 | 7.9 | 5.2 | 34 s | 47 % | 1.5 | 22 s | 54 % |
| Staff | 3.5 | 5.8 | 4.1 | 39 s | 54 % | 1 | 23 s | 63 % |
| Scythe | 2.8 | 4.5 | 5.4 | 40 s | 61 % | 1 | 23 s | 50 % |
| Bow | 3.2 | 5.1 | 4.8 | 33 s | 51 % | 1.5 | 18 s | 65 % |
| Arbalest | 12.4 | 17.8 | 10.7 | 31 s | 43 % | 2 | 19 s | 28 % |
| Sling | 8.6 | 12.8 | 9.4 | 31 s | 47 % | 2 | 20 s | 44 % |
| Wisplamp | 5.0 | 12.4 | 5.7 | 30 s | 45 % | 1.5 | 19 s | 26 % |
| Spindle | 3.2 | 5.4 | 4.1 | 34 s | 52 % | 1.5 | 19 s | 54 % |
| Censer | 2.8 | 5.3 | 6.1 | 29 s | 46 % | 1 | 18 s | 38 % |

*A second in reach* is measured against somebody who stands there and takes it. It is not even on purpose: who has to come close, or
stand still to draw, gets fewer of those seconds. What is even is who wins, 43 to 62 %. Pairs last 18 to 56 s a round.
**A duel to 12 hits** counts blows, not weights, so reach and speed would decide it: at one flame a blow the classes won 7 to 99 % of
their rounds. So a blow of what is slow or short (hammer, dagger, arbalest, sling) takes two flames, of what lies between one and a
half, of a long or sweeping arm one; charged swings, full draws and abilities take two for everybody; six or seven bites of burning ground
make one. With 1.75 s to part after each hit a round lasts 18 to 23 s (20 s on average) and the classes win 26 to 66 %. That is as even
as halves get it: arbalest and wisplamp do better, spear and bow worse, in a duel to the last light.
The bots are middling; good players will find other favourites.

With even footing off a blow is worth (their strength / ours) ^ ¼ times its weight, within 0.6 and 1.7, where strength is Attack with
crits times Max HP behind Defence: four times both make a blow worth twice as much. Speed, reach and moves from gear and trees are one's own then.

## How two clients agree

- **Each owns their light.** The attacker's client tests its blows against the opponent as it shows them (a body of 10x26 at the
  displayed feet) and says `Blow` with a kind and a weight. The victim's client decides when it arrives: dodged (in a dash, or
  within 0.1 s of one), deflected (its slash is at most the deflect window + 0.1 s old and faces it), taken, or nothing (still
  shaken, no round on). `Met` tells the zone what it cost and what is left. So nobody is hit where they didn't see it, at the price of a
  blow that looked good now and then being dodged.
- **A round is decided by two words.** Whoever's round is over (light out, too long outside, time up, or the other one says it is
  over) says the light they have left, and has no more to lose in it. Both hear both words and work out the result alike. Two who put each other out
  at once both say 0: drawn. There is no referee, so nothing hangs on the zone's authority.
- **`State`** carries everything (rules, ring, phase, light, all words so far, the strength of the character). Each says theirs on
  every change, once a second, when somebody comes in and when the zone's authority changes. Watchers and late joiners build ring, strip and the
  feed's lines from it alone (`logic/duel/watch.rs`).
- Nothing heard for 6 s breaks a duel off.
- One side can miss an end that the other one had (a connection that dies with the last word on it): then one tally has the duel and the other doesn't. Both winning
  is impossible, whatever is late, lost or cut off (`logic/duel/tests.rs`).
- **Foes** don't look at duellists: the zone's authority leaves out whoever is in a duel by the word of both, as long as they are at the
  ring (three tiles around it): a duel is no way past them. If something real hurts one
  all the same, that is real and the duel is off.

| Message (`GameEvent::Duel { to, msg }`, protocol v30) | To | |
| --- | --- | --- |
| `Ask { id, rules }`, `Withdraw { id }` | the one asked, in any zone | |
| `Accept { id, ring }`, `Decline { id, why }` | the asker | who accepts works out the ring |
| `State(DuelSnap)` | the zone | both fighters |
| `Blow { id, round, seq, kind, weight, from, knock }` | the zone | the attacker |
| `Met { id, seq, how, cost, light }` | the zone | the victim |
| `Off { id, why }` | the zone | broken off, no result |

`logic/inbound.rs` cuts what arrives to size (weight, cost, light, rounds, rules); a ring that can't be one is refused.

Questions and answers count only when addressed to one player, a yes only from who was asked, with a ring they stand at; a second
question of the same player within a second, or while the card is up, is dropped without a word.

**What is put back.** At the start `duel.rs` notes kindle, cooldowns, ailments, quiver, glow, meals, the tonic's pause and what the
skills were about to learn, and puts it back however the duel ends. Health is never touched: nothing hurts or heals it meanwhile.
None of that is in the save, and nothing that is can be used up in a duel, so a crash at any moment leaves the character as it was.
What really happened meanwhile stays: a wound, an ailment of a foe's, XP for something found. A meal waits.
The tally is `Character::duels`, a defaulted field. The one function that leaves anything behind is `Game::duel_finished`.

## Tests

- `cargo test -p coop-client --lib duel`: both clients played out over a connection that is late, crossed, loses a tenth of the messages
  or is cut after any of the first 90; the ring in made-up levels and in the hub; judging; asking; watchers; the weights.
- `cargo test -p coop-server --test relay duels`: who gets which message.
- Smoke stages: `duel` (best of three, a watcher, everything as before), `duel-styles` (bow, focuses, abilities against a blade; both logs agree on
  every blow), `duel-refused`, `duel-leaves` (walks out, gives up, killed, frozen, server gone), `duel-authority`, `duel-input` (real keys and
  a gamepad). The menu, the rules, the card and the strip are in the UI tour.
- `--duel-test=ask,with:Bryn,light,three` and `--duel-test=accept` make two bots fight ([DEVELOPMENT.md](DEVELOPMENT.md#bots-and-self-tests));
  every step is logged as `[duel] ...`.
