# Named gear and the darker world

The plan, kept as the reference: what a piece does, where it comes from, how odds and bad luck work, what may be
traded. Rules and numbers live in `crates/client/src/logic/named/` (tested without the engine), play in
`crates/client/src/nodes/game/named.rs`.

## Landing 1: named gear

- **29 pieces** (ids 1701-1729): one weapon for each of the 14 classes, 15 pieces of armour (four hats, four coats, three
  pairs of legs, four capes). Each has **one effect** that changes how one fights, one line of flavour, a look of its
  own (also in the dressing room) and **one source**.
- **5 sets** of three pieces of armour and two or three weapons, any one of which counts. Two pieces and four pieces
  each open something. Three sets are for the party (guard, mend, set up), two for one's own feet (stay in the air,
  dodge late). Four pieces leave two slots free.
- **Sideways**: always Legendary in colour, but its table is a share of the best forged tier of its level, so that with
  its effect it comes to about what a fully forged piece does, and a whole outfit of them stays under a fully forged
  one in plain numbers. The simulation holds every piece and every set to that.
- **Sources and odds**: a boss, a mini-boss, a rare foe, the foes of one zone, the trials, the Sounding. Each is rolled
  by every player for themselves. **Bad luck ends**: every source has a count at which the next piece is certain, and it
  is always one that this character has not had, as long as there is one.
- **Compendium page "Named gear"**: a piece is a *rumour* (a hint) until its source has been met, then *heard of*
  (effect, source, odds, how far the count is), then *found*. Seeing a friend wear one makes it heard of too.
- **Tradable** face to face, as a gift and through the friends' chest. **Not on the market**: what one hunts for
  together should not be bought. Stash, salvage, reroll and forge treat it as any Legendary piece.

## Landing 2: a darker world

- The world's owner, after the main story, may set the world to one of three steps of **dusk** (0: the usual world),
  and back. The server keeps it, refuses it while anybody fights, and tells everybody. Solo worlds have it in the save.
- Each step raises the foes' level where it is lower, and **changes how they fight**: new elite kinds, foes from other
  places among the usual ones, bosses with one more thing to watch. Not only health.
- Named gear drops more often with each step; a few pieces and looks only come from there.
- Whoever joins below its strength is told before they enter, and loses nothing by it: no coins on death there.
- The story, quests, gates and everybody's records stay as they are.

## Left out, on purpose

- Trinkets: they show nothing on the body, and five slots are enough for five sets.
- A sixth set, set pieces for sale, a currency or a forge recipe for named gear: more pages, not more play.
- Named gear with rolled effects: one clear effect is what makes a piece worth a name.
- A darker world per zone or per player: friends in one world should meet the same foes.
