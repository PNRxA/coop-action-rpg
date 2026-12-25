# Darker worlds

After the story, whoever made a world may let it get darker, in three steps, and light it again. Rules and numbers:
`crates/sim/src/dusk.rs`, who is ready for which step and the words `crates/client/src/logic/dusk.rs` (tested without the engine); play and the page: `nodes/game/dusk.rs`; the server's
part: `Hub::set_dusk` (`crates/server/src/hub.rs`).

| Step | Foes | Health (bosses), harm on top | Meant for | Elites | Strays | Named gear | The dark falls |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Lamplight | as always | | | | | | |
| Dusk | level 54 and up | x1.3 (1.6), x1.3 | Combat 45, gear 45 | +6 % | 25 % | x1.5 | every 13 s, once |
| Nightfall | level 60 and up | x1.5 (2.1), x1.55 | Combat 50, gear 54 | +10 % | 40 % | x2 | every 11 s, twice |
| Moonless | level 66 and up | x1.75 (2.3), x1.85 | Combat 50, gear 60 | +14 % | 55 % | x2.5 | every 10 s, three times |

- **Foes**: easy places stay a little easier than hard ones; the last zones go up by 2, 4 and 6 levels. "Gear" is the
  mean item level over the six slots, an empty one counting nothing.
- **Two more kinds of elite**: *Smouldering* ones leave flames where they go, so the floor gets small; *Warding* ones
  halve every blow on the foes within seven tiles, so they want to be first.
- **Strays**: ordinary foes from elsewhere stand in for some of the usual ones, never for the last of a kind, for one a
  gate waits for, or in a boss's arena (the rule of the rare foes, `minis::may_stand_in`).
- **Bosses** keep their moves. In their arenas the dark itself falls as well: a mark under every player's feet, 1.15 s
  before it strikes, in darker worlds more after it, ahead of whoever runs.
- **Rewards**: named gear comes oftener, and any act's boss may bring one of three pieces found nowhere else
  (1730 from Dusk on, 1731 from Nightfall, 1732 when Moonless; with the usual end to bad luck). What foes leave is never
  above the usual world's best item level: the dark brings other things, not stronger ones.
- **What stays**: the story, quests, places, gates and records. The Trials, the Sounding and lodgings have a strength of
  their own and don't change.

## Who sets it

*Pause > Darker worlds* (there once the story is over, or where it is dark). Online the world's founder (as for the password, [WORLD_STORE.md](WORLD_STORE.md)); in a hosted
world the host; alone the player. They must have beaten The Counterpoise. Nobody can in a world without a founder, like
the one of those who name none. The server refuses it while anybody in the world is in a fight (each client says so
when that changes), writes it to the world's file, empties what it remembers of the foes of every zone, and tells
everyone. Whoever stands in a zone sees its foes begin anew. Dives and trials under way go on.

## Who is not strong enough

A `Hello` says how dark a world the player walks into knowingly: what they are strong enough for. A darker one turns it
away before anybody hears of it, with the step (`RejectReason::Darker`). The connect screen then says how strong its foes
are and how strong the player is; *Join* once more goes in. **A fall there costs them nothing**: no coins drop, also when
the world got darker while they were in it.

## Measured

The bot (`DUSK=n GEAR=best scripts/boss_measure.sh`), of Combat 50 in the best a forge can make, solo, 15 minutes a run, two or three seeds: seconds of
the winning fight on average. All were won at the first attempt without a fall, but for the Colossus when Moonless: three attempts in
each of two runs without a win (2 % left at best), and a win in the third run.

| | Usual world | Dusk | Nightfall | Moonless |
|---|---|---|---|---|
| Lantern Colossus | 132 | 201 | 294 | 310 (1 of 3 runs) |
| Kilnwraith | 91 | 138 | 217 | 248 |
| Soughmother | 84 | 130 | 178 | 244 |
| Falselight | 82 | 147 | 242 | 300 |
| Counterpoise | 82 | 124 | 191 | 247 |

(The usual world's are from the arenas' own levels, 30 to 66.) Ordinary foes, in the balance model (`darker_worlds_are_hard_not_hopeless`): the best set
takes 0.84, 1.06 and 1.34 s to kill one and stands 20, 16 and 12 blows, where the last zone of the usual world is 0.95 s and 20.

## Left out

- A darker world per zone or player, and a fourth step: one number everybody understands.
- Elites that rise again, and new moves for each boss: much to learn and to test for little more than the falling dark.
- Records or a table of who beat what how dark it was.
- Showing the step in the list of worlds: a server tells it only to who may come in.
