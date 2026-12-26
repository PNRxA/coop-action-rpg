# Named gear and the darker world

The plan, kept as the reference: what a piece does, where it comes from, how odds and bad luck work, what may be
traded. Rules and numbers live in `crates/client/src/logic/named/` (tested without the engine), play in
`crates/client/src/nodes/game/named.rs`.

## Landing 1: named gear

- **29 pieces** (ids 1701-1729; three more, 1730-1732, only in darker worlds, and two, 1733 and 1734, from
  [Old Fathom](OLD_FATHOM.md)): one weapon for each of the 14 classes, 15 pieces of armour (four hats, four coats, three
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
- **Compendium page "Named"**: a piece is a *rumour* (a hint) until its source has been met, then *heard of*
  (effect, source, odds, how far the count is), then *found*. Seeing a friend wear one makes it heard of too.
- **Tradable** face to face, as a gift and through the friends' chest. **Not on the market**: what one hunts for
  together should not be bought. Stash, salvage, reroll and forge treat it as any Legendary piece.

## Landing 2: a darker world

- The world's owner, after the main story, may set the world to one of three steps of dusk, and back: stronger foes that
  fight differently, better odds, three pieces found nowhere else. As built: [DUSK.md](DUSK.md).

## Left out, on purpose

- Trinkets: they show nothing on the body, and five slots are enough for five sets.
- A sixth set, set pieces for sale, a currency or a forge recipe for named gear: more pages, not more play.
- Named gear with rolled effects: one clear effect is what makes a piece worth a name.
- A darker world per zone or per player: friends in one world should meet the same foes.

## The pieces

(A test holds this list to the code: `the_docs_list_them_all` prints it when it is out of date.)

### Night Door

*Stand between your friends and the dark.* Two pieces: Every 18 seconds in a fight a shell grows round you and friends within 6 tiles. Four: Friends within 6 tiles take a third less, and you a part of that. A shell of yours that breaks throws back everyone round you.

| Id | Piece | | Effect | Source |
| --- | --- | --- | --- | --- |
| 1702 | The Long Pause | long blade | Wait a second between blows and the next does 260% damage. Blows in a hurry do 85%. | Lantern Trials |
| 1703 | Cellar Door | hammer | A down-slash that ends a fall of 2 tiles or more bursts all round. The deeper the fall, the harder. | Lantern Colossus |
| 1712 | Come-Along | wisplamp | Foes within 6 tiles of your wisp go after it, not after you. The big ones know better. | The Falselight |
| 1715 | Keyhole Helm | head | Stand still for a moment and whatever flies at you from in front rings off, if a blade could strike it down. | The Falselight |
| 1716 | Doorkeeper's Coat | top | Once you are hit, you stand your ground: 30% less from every blow for 4 seconds, and nothing moves you. | Lantern Colossus |
| 1717 | Heavy Welcome | bottom | Landing from 4 tiles or more shakes everyone near you off their feet. | The Counterpoise |

### Sickroom Candles

*Mend, and get people up again.* Two pieces: Hearthmend costs 20% less and mends friends within 6 tiles too, two thirds as much. Four: You revive twice as fast, and whoever you revive gets up in a shell with 30% more health. A deadly blow leaves you standing, once in 4 minutes.

| Id | Piece | | Effect | Source |
| --- | --- | --- | --- | --- |
| 1707 | Kind Regards | staff | Every 6th blow that lands rings the bell: friends within 6 tiles get back 4% of their health, you 2%. | The Upstairs Neighbour |
| 1708 | The Last Straw | scythe | Blows do 88% damage. A foe below 25% of its health falls to the next one; the big ones take 150% then. | The Counterpoise |
| 1714 | Guest Fire | censer | Your burning ground is a hearth to you and your friends: who stands in it takes 20% less and gets back 2% every 2.5 seconds. | foes of `slag_galleries` |
| 1718 | Matron's Cap | head | A tonic you drink also does friends within 6 tiles half as much good. Yours do you 20% more. | the Sounding |
| 1719 | Nightwatch Blanket | cape | Blows don't break your Hearthmend, and do half as much while you kneel. | The Snuffer |
| 1720 | Lamplit Apron | top | Each foe that falls near you sends a light to whoever of you is worst hurt: 4% of their health. | Lantern Trials |

### Call and Answer

*Set it up, and let a friend finish it.* Two pieces: Your abilities and charged blows limn foes: the next blow of a friend, or of another kind, does far more. Four: When a light of yours is struck out, your abilities come round 1.5 seconds sooner, and you and friends within 6 tiles get 6 kindle.

| Id | Piece | | Effect | Source |
| --- | --- | --- | --- | --- |
| 1705 | Small Print | dagger | Every blow adds a slip to a foe, up to 5. A charged blow collects them: +28% each. | The Assayer |
| 1706 | Round Trip | axe | The last blow of a combo throws the axe's ghost. It cuts on the way out and on the way home (40%). | Kilnwraith |
| 1713 | Hand-Me-Down | spindle | When a knotted foe falls, its knots go to the next one within 8 tiles. | Threadbare |
| 1721 | Prompter's Hat | head | Using an ability quickens you and friends within 6 tiles for 2.5 seconds. | Tuning Toad |
| 1722 | Echo Waistcoat | top | After an ability, your next blow lands twice (45% the second time). | foes of `echo_pools` |
| 1723 | Cue Cloak | cape | Blows on a foe that burns, freezes, is poisoned or limned bring 4 more kindle. | The Last Standard |

### Featherweight

*Stay up as long as you can.* Two pieces: Every blow you land without touching the ground makes the next 4% harder, up to 32%. Four: Coming down after 3 such blows or more lets it all go in a burst round you.

| Id | Piece | | Effect | Source |
| --- | --- | --- | --- | --- |
| 1704 | Arm's Length | spear | The far end of your reach does 140% damage, anything nearer 85%. | The Weathercock |
| 1709 | Homesick | bow | Arrows that hit nobody turn round and fly home, through whoever is in the way (45%), and back into the quiver. | The Soughmother |
| 1711 | Knock-On Effect | sling | Wherever a stone skips, it knocks: everyone round that spot takes 35%. | The Figurehead |
| 1724 | Stilt Breeches | bottom | A down-slash that lands bounces you a third higher. | Windhopper |
| 1725 | Paper Wings | cape | Hold Jump while you fall to glide, for 1.5 seconds a flight. | The Soughmother |
| 1726 | Juggler's Cap | head | An up-slash keeps a foe hanging in the air for a moment. The big ones stay where they are. | foes of `whisper_nook` |

### Close Shave

*Dodge late, strike at once.* Two pieces: Dash through a blow or a shot: 12 kindle, and your next blow is a sure crit. Four: It also slows everyone within 5 tiles for 1.5 seconds.

| Id | Piece | | Effect | Source |
| --- | --- | --- | --- | --- |
| 1701 | The Other Hand | short blade | Your dash leaves a shade behind for 1.4 seconds. When you slash, it slashes too, from where it stands (60%). | Cutpurse Newt |
| 1710 | Running Repairs | arbalest | A dash loads a bolt at once. Left alone, it loads at 60% of the usual pace. | foes of `wreckers_row` |
| 1727 | Moth-Eaten Duster | top | Dashing through a foe cuts it (40%). | the Sounding |
| 1728 | Quick Goodbyes | bottom | Dash through a foe and you may dash again at once. | Kilnwraith |
| 1729 | Stand-In | cape | When you are hit, a stand-in takes your place for 2 seconds and foes go for it. It needs 12 seconds to dress again. | The Ferrymaster |

### In no set

Only in darker worlds, and out of Old Fathom's beard.

| Id | Piece | | Effect | Source |
| --- | --- | --- | --- | --- |
| 1730 | Candle Thief | head | When an elite falls near you, you take what made it one: its shell, haste or cover for 8 seconds, or its fire goes off among the others. | any act's boss, Dusk or darker |
| 1731 | Long Shadow | cape | A blow of yours that fells a foe goes on: the next one within 5 tiles takes 60% of it. | any act's boss, Nightfall or darker |
| 1732 | Yesterday's Coat | top | A blow that would cost you 25% of your health or more doesn't: you are where you stood 2 seconds ago. It needs 20 seconds for the next. | any act's boss, Moonless or darker |
| 1733 | Deep Pockets | top | Shots you strike out of the air go into your pockets, up to 3. Your next charged blow gives them all back (195% each). | Old Fathom (one after the other, no dice) |
| 1734 | Owed and Paid | cape | A third of every blow you take is only owed: it comes off over 6 seconds. Every blow you land in that time pays off a part of it. | Old Fathom (one after the other, no dice) |

Notes on the last two:

- **Deep Pockets**: the pockets take every shot struck down as long as there is room, also one struck in time to send it straight back
  (that does 150%; it counts as sent back, and for the deeds, when the pockets are turned out). With three in there the next flies back as ever. They also take
  what an arrow, a bolt or a light of ours meets in the air. Waves along the floor don't fit. The beads at the hip count
  what is in there. Given back, each one flies at another foe within 17 tiles, the nearest first.
- **Owed and Paid**: foes' blows only. A blow of ours pays 8% of the debt, at most four times a second, so a slow
  weapon and a quick one come to much the same: about a tenth to a fifth less harm for whoever keeps striking, none for whoever
  runs. What is owed never takes the last point of health, and taking the cape off settles nothing. The slips over the head
  say how much it is.
- They come from the [list of gifts](OLD_FATHOM.md#rewards): no odds, and no count for bad luck.
