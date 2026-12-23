# Darker worlds

After the story, whoever made a world may let it get darker, in three steps, and light it again. Rules and numbers:
`crates/client/src/logic/dusk.rs` (tested without the engine); play and the page: `nodes/game/dusk.rs`; the server's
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

## Left out

- A darker world per zone or player, and a fourth step: one number everybody understands.
- Elites that rise again, and new moves for each boss: much to learn and to test for little more than the falling dark.
- Records or a table of who beat what how dark it was.
- Showing the step in the list of worlds: a server tells it only to who may come in.
