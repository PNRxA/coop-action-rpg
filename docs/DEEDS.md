# Deeds

The game's achievements: 90 of them in ten groups. Each is something worth doing or a nudge towards something
players miss. A deed is a small lantern on a string: dark until it is done, lit bit by bit when it has
steps, behind a shutter while it is a secret.

Code: rules `crates/client/src/logic/deeds/` (pure, unit-tested: `list.rs` the deeds, `measure.rs` what is read
off the save, `notes.rs` what play notes, `body.rs` jumps, falls and floats, `herald.rs` what is said, `mod.rs`
counting and paying), play and the page `crates/client/src/nodes/game/deeds.rs`, art
`tools/artgen/redraw/{deeds_art,doll_deeds}.py`.

## Playing

- **Where**: character menu -> **Deeds**. Tabs: *All* (by group), *Nearly there* (begun ones, the closest
  first), *Done*. The header says how many are finished.
- **Details**: what to do, each step with what it brings, a picture of it if it is something to wear or put
  up. Of a shuttered one only a riddle shows until it is done.
- **Tracking**: Confirm on a deed keeps it in sight as one dim line under the tracked quest, also when that is
  folded; Confirm again lets it go. Its progress never unfolds the quest list. It is the character's own choice and is gone when the deed is done.
- **When one is done** the feed says so in one line with what it brought, with the sound of a coin. No popup, no
  banner. More than two within ten seconds: two lines, then one for the rest.
- **An old save** gets everything it can show at the first start, in one line ("9 deeds were yours already, 14 more in part."),
  and nobody else hears of it. The same goes for whatever a session finds done when it begins.
- **Friends** read a line for the big ones ("Ada: The Long Way Down"), wherever they are in the world. At most
  three a minute from the same friend, whatever their game sends.
- **No hurry**: nothing runs out, nothing counts days in a row, and every deed stays possible for every
  character, alone unless it stands under *Together*.

## What they bring

Looks, dyes, titles, a stance, a furnishing and a little coin; no XP, no items, no stash space, nothing that makes
anyone stronger.

| | |
| --- | --- |
| Worn | Paper Boat (hat), Tin Mug (hip), Scarf for Two and Lantern-Strung Cloak (back), Moonless Blindfold (face) |
| Name | badges Two Notes and Strung Lanterns, title style Shuttered, 22 titles |
| Stance | Off Duty: leaning on nothing (the row of the *lean* emote) |
| Dyes | Cistern Green, Facet Violet, Soot Plum, Pennant Rose, Salt Crust, Lilac Slate, Ticking Blue, Paprika, Moonless Blue |
| Furnishing | Five Lantern Pegs, for the room of every character; a trophy for each [afterlit boss](REMATCHES.md) |

All coins together come to about 9000, over the whole game: a third of what the foes of a single hour leave at
level 50 ([GAMEPLAY.md](GAMEPLAY.md#coins-in-and-out)). A test holds them to 9000, a single step under 400.

## Counting

Two ways, and the page says which:

- **From the save**: once a second what the character, its map and the account show is read. This knows what was done
  before there were deeds. The best any character of the account came to is kept, so another character, a sold sword or a
  furnishing put away takes nothing back.
- **In play**: a counter that began with version 0.3. The save has nothing about these, so nobody can know
  what was before. The page says "Counted since version 0.3."

What an old save cannot tell, and so starts at nothing: shots sent back, blows dodged, bounces, weapons used, foes in a row unhurt,
mini-bosses beaten unhurt, bosses beaten in a Moonless world, meals cooked by kind, perfect moments, signs read, everything
of *On foot, mostly*, everything of *Together*, the playful ones of each country, trials without a fall, and the
shuttered ones except *Head to Heel*. (World events are in the save, but only the last 32 and not who was there.)

Details:

- **Your own kill** means what it means for [challenges](CHALLENGES.md#the-goals): you hit the foe, whoever landed the
  last blow. What other foes call up and what the developer tools spawn never counts. *Bare hands* and *Own Goal*
  look at the last thing of yours that hit it.
- **Unhurt**: losing health to anything, poison too, ends the run. For *Not a Scratch* the fight begins when the
  mini-boss is at full health, so a second try after walking away counts afresh.
- **Dodges**: a blow or a shot that meets you while you dash. One blow is one dodge.
- **Friendly duels** ([DUELS.md](DUELS.md)) count for *No Hard Feelings* and *Nothing Personal*, when they were fought to the end, and for
  nothing else: no dodge, bounce or tile run in one counts, and none ends a run. A real wound does as ever.
- **Hats Off**: a cone counts when it comes off a lamp after a blow of yours, whoever landed the last one.
- **The Last of the Light, Somebody's Minding It**: dust bears by what your own game sees of the lights, as it does when you stand on it. A lamp is a friend's while
  somebody is beside it and you are not.
- **Meals**: recipes of the kitchen and the camp-fire (`cook_...`), not feasts.
- **Fish**: the thirteen kinds, not what else a pool gives up.

## Per account

Done is done for the whole account, like the compendium.

| | Where | Why |
| --- | --- | --- |
| A step is done and paid | `Account::milestones`, as `deed/<id>/<step>` | every version keeps milestones it doesn't know, 0.2.0 too, and the log between the two save files moves them |
| How far a deed is | `Account::deeds` (counters by id; `<id>/<thing>` for different things) | an older game drops it: then the save is read again, live counters go on from the last step done, and nothing is paid twice |
| Dyes and titles | the account's; given again when a done step's are missing | an older game drops those it doesn't know |
| Looks, furnishing | the catalogues name the step as their source, so they follow the marker by themselves | the same |
| The tracked deed | `Character::deed` | everybody has their own |

Coins go to the character that is played, once per account, in one move with the marker
([ARCHITECTURE.md](ARCHITECTURE.md#two-files-one-move)): a crash between the two files loses and doubles nothing.
While the account's file can't be written (made by a newer version) nothing counts, and the page says so.

The one gap: a crash between the two saves of a step, then 0.2.0 on the same files, then this version again. The old
game doesn't know the marker in the log, so the step is paid once more.

## On the network

`GameEvent::DeedDone { deed, step }` (protocol v30), relayed to the whole world like chat. It carries the number, never
a text; a receiver says nothing for a number it doesn't know, a step that isn't a big one, or a fourth in a minute.
What is credited from an old save is never sent.

## All of them

"Friends hear" marks the big ones.

<!-- deeds: written by a test, see "Adding a deed" -->

### Story (5)

| No. | Deed | What to do | Steps and what they bring | Counted |
| --- | --- | --- | --- | --- |
| 1 | **The Long Way Down** `long_way_down` | Finish the acts of the story, one after the other. There are seven. | 1: 40 coins, friends hear; 2: 60 coins, friends hear; 3: 80 coins, friends hear; 4: 100 coins, friends hear; 5: 120 coins, friends hear; 6: of the Long Way Down (title), friends hear; 7: and Back Up Again (title), friends hear | from the save, also what was before |
| 2 | **Odd Jobs** `odd_jobs` | Finish side quests. Somebody always needs something carried, cooked or put down. | 5: 40 coins; 20: 120 coins; 40: Odd-Jobber (title) | from the save, also what was before |
| 3 | **On First-Name Terms** `first_names` | Talk with everybody who has a name. Eighteen people do; most of them come home to Lanternrest. | 8: 40 coins; 15: 120 coins; 18: 40 coins | from the save, also what was before |
| 4 | **The Small Print** `small_print` | Read the signs of different places. Whoever put them up went to some trouble. | 10: 40 coins; 30: 120 coins | in play, from version 0.3 (different ones) |
| 5 | **Settled In** `settled_in` | Have ten furnishings standing or hanging in your own room in Lanternrest. | 10: 60 coins | from the save, also what was before |

### Places (16)

| No. | Deed | What to do | Steps and what they bring | Counted |
| --- | --- | --- | --- | --- |
| 20 | **Moss Between the Toes** `all_ruins` | Find all six places of the Mossy Ruins. One of them is behind a wall. | 6: Cistern Green (dye) | from the save, also what was before |
| 21 | **Every Facet** `all_crystal` | Find all six places of the Crystal Caverns. | 6: Facet Violet (dye) | from the save, also what was before |
| 22 | **Soot to the Elbows** `all_foundry` | Find all seven places of the Cinderworks. | 7: Soot Plum (dye) | from the save, also what was before |
| 23 | **A Draught in Every Door** `all_gale` | Find all seven places of the Galewell. | 7: Pennant Rose (dye) | from the save, also what was before |
| 24 | **High Water, Low Water** `all_tide` | Find all seven places of the Slackwater. One of them is a cellar. | 7: Salt Crust (dye) | from the save, also what was before |
| 25 | **All the Way Loose** `all_dusk` | Find all seven places of the Plumbless. Edda knows about the last one. | 7: Lilac Slate (dye) | from the save, also what was before |
| 26 | **The Bells Still Listen** `bells_listen` | Play an instrument in the Sunken Belfry. Odile has one that nobody came back for. | 1: 40 coins | in play, from version 0.3 |
| 27 | **Answering Back** `answering_back` | In the Crystal Caverns, slash a foe's shot just before it reaches you and send it back. | 1: 40 coins | in play, from version 0.3 |
| 28 | **Straight Up the Chimney** `chimney` | Climb the Bellows Shaft from its floor to the way out at the top without being hurt. | 1: 120 coins | in play, from version 0.3 |
| 29 | **Against the Wind** `against_wind` | Dash into a gust of the Galewell while it blows. It gives way sooner than you would think. | 1: 40 coins | in play, from version 0.3 |
| 30 | **A Rising Tide** `rising_tide` | Float in the Slackwater and let the tide carry you up eight tiles. No swimming, no hurry. | 1: Paper Boat (hat) | in play, from version 0.3 |
| 31 | **Hang Time** `hang_time` | Stay in the air of the Plumbless for four seconds, touching neither floor nor wall. | 4: 60 coins | in play, from version 0.3 |
| 32 | **Every Beacon** `every_beacon` | Light the waypoints, so that you can come back the short way. | 4: 40 coins; 9: 120 coins; 10: 40 coins | from the save, also what was before |
| 33 | **Behind the Wallpaper** `wallpaper` | Find the hidden passages. Some rock is only painted on. | 1: 20 coins; 6: 80 coins; 12: Wall-Walker (title), friends hear; 14: 60 coins | from the save, also what was before |
| 34 | **Upstairs, Mind Your Head** `all_eaves` | Find all seven places of the Eaves. One of them has been boarded up, a little too neatly. | 7: Ticking Blue (dye) | from the save, also what was before |
| 35 | **The Last of the Light** `last_of_light` | Jump off a ledge of dust in the Eaves in the last half-second before its light goes. | 1: 50 coins | in play, from version 0.3 |

### Big ones (18)

| No. | Deed | What to do | Steps and what they bring | Counted |
| --- | --- | --- | --- | --- |
| 50 | **Put That Down** `colossus` | Defeat the Lantern Colossus, which won't let go of the light. | 1: 60 coins | from the save, also what was before |
| 51 | **Out Cold** `kilnwraith` | Defeat the Kilnwraith. | 1: 80 coins | from the save, also what was before |
| 52 | **And Breathe Out** `soughmother` | Defeat the Soughmother. | 1: 100 coins | from the save, also what was before |
| 53 | **No Such Harbour** `falselight` | Defeat the Falselight. | 1: 120 coins | from the save, also what was before |
| 54 | **On the Level** `counterpoise` | Defeat the Counterpoise. | 1: 200 coins, friends hear | from the save, also what was before |
| 55 | **Let Sleeping Things Lie** `sleeping_things` | Wake the big sleepers off the beaten way and beat them. There are thirty-six, and they were asleep. | 1: 30 coins; 10: 120 coins; 31: 400 coins, friends hear; 36: 90 coins, friends hear | from the save, also what was before |
| 56 | **Blink and You'd Miss It** `blink` | Catch different rare foes. They look almost like the others, and leave when noticed. | 1: 30 coins; 6: 80 coins; 12: 200 coins | from the save, also what was before |
| 57 | **Not a Scratch** `not_a_scratch` | Beat one of the big sleepers without being hurt once in the whole fight. | 1: 150 coins, friends hear | in play, from version 0.3 |
| 58 | **Second Helping** `second_helping` | Defeat each of the six great bosses twice. The first time might have been luck. | 5: Twice for Luck (title); 6: 100 coins | from the save, also what was before |
| 59 | **Arms Wide** `arms_wide` | See Old Fathom off, so that it lets go. | 1: 150 coins, friends hear | from the save, also what was before |
| 60 | **All of Its Pockets** `its_pockets` | Get everything back that Old Fathom kept for you. | 10: Finder's Keeper (title) | from the save, also what was before |
| 61 | **Mind the Lamps** `road_lamps` | Defeat the Afterlit Colossus. The afterlight before its gate opens for who has beaten it once. | 1: Road Lamp (furnishing), friends hear | from the save, also what was before |
| 62 | **Shut That Door** `shut_that_door` | Defeat the Afterlit Kilnwraith. There is a draught. | 1: Glass Float (furnishing), friends hear | from the save, also what was before |
| 63 | **For Whom** `for_whom` | Defeat the Afterlit Soughmother, and let somebody else get the door. | 1: Quiet Bell (furnishing), friends hear | from the save, also what was before |
| 64 | **Fair Warning** `fair_warning` | Defeat the Afterlit Falselight. It did sound the horn first. | 1: Harbour Horn (furnishing), friends hear | from the save, also what was before |
| 65 | **Paid in Full** `paid_in_full` | Defeat the Afterlit Counterpoise. You come out even. | 1: Day and Night (furnishing), friends hear | from the save, also what was before |
| 66 | **As It Was** `as_it_was` | Defeat all five afterlit bosses. Somebody ought to remember them in one piece. | 5: the Remembrancer (title), friends hear | from the save, also what was before |
| 67 | **In Writing** `caretaker` | Defeat the Caretaker, who is only putting things away. | 1: 200 coins, friends hear | from the save, also what was before |

### Fighting (7)

| No. | Deed | What to do | Steps and what they bring | Counted |
| --- | --- | --- | --- | --- |
| 70 | **Return to Sender** `return_to_sender` | Slash a shot just before it hits you and it flies back at whoever sent it. | 1: 20 coins; 25: 80 coins; 100: Return to Sender (title) | in play, from version 0.3 |
| 71 | **Not There** `not_there` | Dash through blows and shots. While you dash there is nobody to hit. | 10: 20 coins; 100: 80 coins; 300: Usually Elsewhere (title) | in play, from version 0.3 |
| 72 | **Mind Your Heads** `bounce` | Bounce off foes with down-slashes, again and again without touching the ground. | 4: 30 coins; 10: 100 coins | in play, from version 0.3 |
| 73 | **Jack of All Blades** `jack` | Fell foes with different kinds of weapon. There are fourteen; bows, slings and lamps are among them. | 3: 30 coins; 8: 80 coins; 14: Jack of All Blades (title), friends hear | in play, from version 0.3 (different ones) |
| 74 | **In Fine Company** `fine_company` | Wear a relic in every slot. The fifth slot opens as your skills add up. | 5: 80 coins | from the save, also what was before |
| 75 | **A Clean Room** `clean_room` | Fell foes one after the other without being hurt in between. | 10: 40 coins; 25: 120 coins | in play, from version 0.3 |
| 76 | **Hats Off** `hats_off` | Knock the cones off lamps that a douser or the Caretaker has put out. | 1: 20 coins; 10: 80 coins | in play, from version 0.3 |

### Skills and trades (8)

| No. | Deed | What to do | Steps and what they bring | Counted |
| --- | --- | --- | --- | --- |
| 90 | **Well Rounded** `well_rounded` | Bring different skills to level 10. There are thirty to choose from. | 5: 40 coins; 12: 120 coins; 20: the Well-Rounded (title) | from the save, also what was before |
| 91 | **Master of Something** `master` | Bring one skill to level 50, where there is nothing left to teach you. | 50: 300 coins, friends hear | from the save, also what was before |
| 92 | **A Full Larder** `larder` | Cook different meals, in the kitchen or over a camp-fire. | 5: Paprika (dye); 10: Tin Mug (hip) | in play, from version 0.3 (different ones) |
| 93 | **One of Each** `one_of_each` | Land the different fish. Every country has its own, and the last ones swim in an old bath. | 3: 40 coins; 7: 100 coins; 11: Odd Fish (title); 13: 60 coins | from the save, also what was before |
| 94 | **Perfect Timing** `perfect_timing` | Hit the middle of the mark while you mine, pick, fish or rummage. | 10: 40 coins; 100: 120 coins | in play, from version 0.3 |
| 95 | **Signature Piece** `signature_piece` | Upgrade one piece of gear at the forge, as far as Bran will go. | 5: 50 coins; 10: 150 coins | from the save, also what was before |
| 96 | **Something with a Name** `with_a_name` | Find named gear. The Compendium knows the rumours of where each piece is. | 1: 50 coins; 8: 120 coins; 20: 250 coins | from the save, also what was before |
| 97 | **It Comes as a Set** `matching` | Wear four pieces of the same named set at once. | 4: 200 coins, friends hear | from the save, also what was before |

### On foot, mostly (5)

| No. | Deed | What to do | Steps and what they bring | Counted |
| --- | --- | --- | --- | --- |
| 110 | **No Floor Needed** `no_floor` | Jump off walls six times before you land. (Wall jumps are taught in the Vaulting tree.) | 6: of No Fixed Floor (title) | in play, from version 0.3 |
| 111 | **The Whole Repertoire** `repertoire` | Jump off a wall, jump again in mid-air and dash, all before you land. | 1: 60 coins | in play, from version 0.3 |
| 112 | **Soft Landing** `soft_landing` | Fall twelve tiles or more and let deep water catch you. The Slackwater is made for it. | 1: 60 coins | in play, from version 0.3 |
| 113 | **Last One Off** `last_one_off` | Jump off a crumbling ledge at the very moment it goes. The Cinderworks have plenty. | 1: 50 coins | in play, from version 0.3 |
| 114 | **Worn Soles** `worn_soles` | Cover ground on your own two feet. Counted in tiles. | 5000: 40 coins; 20000: 100 coins; 50000: the Footsore (title) | in play, from version 0.3 |

### Together (14)

| No. | Deed | What to do | Steps and what they bring | Counted |
| --- | --- | --- | --- | --- |
| 130 | **Got You** `got_you` | Get friends back on their feet when they are down. | 1: 40 coins; 10: 120 coins; 30: Good in a Pinch (title), friends hear | in play, from version 0.3 |
| 131 | **And You Got Me** `you_got_me` | Be got back on your feet by a friend. It takes some trust, and some carelessness. | 1: 30 coins | in play, from version 0.3 |
| 132 | **A Fair Swap** `fair_swap` | Trade something with a friend, face to face. | 1: 40 coins | in play, from version 0.3 |
| 133 | **A Table for Everyone** `table_for_all` | Cook a feast at a camp-fire with a friend near enough to eat it. | 1: 60 coins | in play, from version 0.3 |
| 134 | **More or Less in Time** `in_time` | Play music together with a friend. | 1: Two Notes (badge) | in play, from version 0.3 |
| 135 | **Hold Still** `hold_still` | Be in a group photo with a friend. It is on the emote wheel. | 1: 30 coins | in play, from version 0.3 |
| 136 | **House Call** `house_call` | Visit a friend's room and write something in the guest book. | 1: 40 coins | in play, from version 0.3 |
| 137 | **All Hands** `all_hands` | See world events through to the end with other players. | 1: 40 coins; 10: Scarf for Two (back), friends hear | in play, from version 0.3 |
| 138 | **After You** `after_you` | Strike Kindred Strikes: hit a foe that a friend has set alight, frozen or poisoned. | 10: 40 coins; 100: 150 coins | in play, from version 0.3 |
| 139 | **Manners** `manners` | Wave back when a friend waves at you. | 1: 20 coins | in play, from version 0.3 |
| 148 | **No Hard Feelings** `no_hard_feelings` | Fight friendly duels with a friend to the end. Losing counts just as much. | 1: 40 coins; 10: Good Sport (title) | in play, from version 0.3 |
| 149 | **Nothing Personal** `nothing_personal` | Fight a friendly duel to the end with three different friends. | 3: 80 coins | in play, from version 0.3 (different ones) |
| 140 | **Lamp-Bearers** `lamp_bearers` | Carry lost lanterns to the Low Lamp while Old Fathom holds on. | 5: 20 coins; 40: of the Low Lamp (title) | in play, from version 0.3 |
| 141 | **Somebody's Minding It** `minding_it` | In the Eaves, cross dust held up by a lamp that a friend stays beside. | 1: 50 coins | in play, from version 0.3 |

### The deep (5)

| No. | Deed | What to do | Steps and what they bring | Counted |
| --- | --- | --- | --- | --- |
| 150 | **A Long Line** `fathoms` | Clear fathoms of the Sounding. The well is in the Windbreak Gallery, and Corra holds the line. | 5: 80 coins; 10: Deep-Sounded (title); 20: 300 coins, friends hear | from the save, also what was before |
| 151 | **All That Glitters** `glitters` | Clear the Lantern Trials at Gold, each of the three. | 1: 80 coins; 3: Gold Standard (title), friends hear | from the save, also what was before |
| 152 | **Not One Foot Wrong** `surefooted` | Clear a Lantern Trial without anybody falling. | 1: 80 coins | in play, from version 0.3 |
| 153 | **Who Needs Daylight** `daylight` | Set foot in a world made darker after the story: Dusk, Nightfall or Moonless. A darker one counts for those before it. | 1: 40 coins; 2: 80 coins; 3: Moonless Blue (dye) | from the save, also what was before |
| 154 | **Nothing to See By** `nothing_to_see_by` | Defeat one of the great bosses in a Moonless world. | 1: Moonless Blindfold (face), Needs No Lamp (title), friends hear | in play, from version 0.3 |

### Belongings (8)

| No. | Deed | What to do | Steps and what they bring | Counted |
| --- | --- | --- | --- | --- |
| 170 | **Small Feet Behind You** `small_feet` | Meet companions. They are where nobody looks, and like being asked. | 1: 20 coins; 6: 80 coins; 15: 200 coins | from the save, also what was before |
| 171 | **Thick as Thieves** `thick_as_thieves` | Get as close to a companion as one can: a bond of 10. Travelling together does it. | 10: Somebody's Person (title) | from the save, also what was before |
| 172 | **Every Colour but Beige** `every_colour` | Come by dyes beyond the twelve that everybody has. | 8: 40 coins; 25: 120 coins | from the save, also what was before |
| 173 | **One-Person Band** `one_person_band` | Own the instruments there are. All six, though you have only two hands. | 2: 40 coins; 6: 120 coins | from the save, also what was before |
| 174 | **Something of My Own** `own_tune` | Record a tune of your own in the tune book. | 1: 40 coins | from the save, also what was before |
| 175 | **A Light in Every Window** `windows` | Finish other deeds, to the last step. | 10: Strung Lanterns (badge); 25: Five Lantern Pegs (furnishing); 50: Lantern-Strung Cloak (back), the Storied (title), friends hear | from the save, also what was before |
| 176 | **Loose Shutters** `loose_shutters` | Open five of the shuttered lanterns on this page. They say how, in their way. | 5: Shuttered (title style) | from the save, also what was before |
| 177 | **Somebody's Round** `somebodys_round` | Put dead lamps right, off the way in every zone with foes, and build your own there. | 1: 40 coins; 3: Somebody (title); 10: A Lamp at Home (furnishing); 25: 300 coins; 50: Keeper of Lamps (title), friends hear | from the save, also what was before |

### Shuttered (10)

| No. | Deed | What to do | Steps and what they bring | Counted |
| --- | --- | --- | --- | --- |
| 190 | **Own Goal** `own_goal` | Fell a foe with its own shot, sent back. *Riddle: Some foes throw things they would rather not see again.* | 1: 40 coins | in play, from version 0.3 |
| 191 | **Who's a Good Light?** `good_light` | Pet your companion ten times. *Riddle: Someone small goes wherever you go. When did you last say thank you?* | 10: 60 coins | in play, from version 0.3 |
| 192 | **Nowhere to Be** `nowhere_to_be` | Sit for two minutes and do nothing else. *Riddle: The world will wait. Have you ever sat down and let it?* | 1: Off Duty (stance) | in play, from version 0.3 |
| 193 | **Victory Lap** `victory_lap` | Dance in the hall of a boss that lies beaten. *Riddle: The hall is quiet, the floor is good, and its owner can't object.* | 1: 40 coins | in play, from version 0.3 |
| 194 | **Head to Heel** `head_to_heel` | Dye hat, top, legs and back all the same. *Riddle: Somebody at the mirror couldn't choose, and so chose once, for everything.* | 1: 40 coins | from the save, also what was before |
| 195 | **Seller's Remorse** `remorse` | Buy back something you sold. *Riddle: Pell has seen that face before. It is already back on the counter.* | 1: 30 coins | in play, from version 0.3 |
| 196 | **Bran Would Be Hurt** `bare_hands` | Fell a foe with your bare hands. *Riddle: A smith's worst dream: somebody who leaves it all in the bag and goes to work.* | 1: 50 coins | in play, from version 0.3 |
| 197 | **Down Was Quicker** `quicker_down` | Fall twenty-five tiles in one go. *Riddle: There are ledges. There are steps. They take such a long time.* | 1: 30 coins | in play, from version 0.3 |
| 198 | **Down to the Last Coin** `last_coin` | Buy something at Pell's and have nothing left. *Riddle: What Pell calls the perfect sale: nothing over, nothing owed.* | 1: 50 coins | in play, from version 0.3 |
| 199 | **It Waved** `it_waved` | Wave back when Old Fathom waves. *Riddle: Far down somebody lifts an arm. It would be rude to just stand there.* | 1: on Waving Terms (title) | in play, from version 0.3 |

<!-- /deeds -->

## Adding a deed

1. A row in `logic/deeds/list.rs`: a free number of its group's block, an id, name, goal, steps. Numbers go over the
   network and ids are saved: never change or reuse one. Keep it possible for ever and alone (or put it under
   `Together`), and the last step within what a full playthrough brings by itself.
2. How it is counted: `Save(f)` with a function in `measure.rs`, or `Live` / `Set` and a
   `notes::add("<id>", n)` / `notes::thing("<id>", what)` where it happens (any code may call them; nothing else has to be passed around).
   What needs the player's body tick by tick goes into `body.rs`. A test fails if a live deed has no sender.
3. What it brings: `Coins`, a `Dye` (`cosmetics::DYE_CATALOG`, source `Deed`), a `Title` (`compendium::TITLES`), a
   `Look` (`DEED_REWARDS` in `tools/artgen/cos_catalog.py` names `<id>/<step>`), a `Furnishing` (source `deed:<id>/<step>` in
   `tools/artgen/lodgings_art.py`). A test checks both directions.
4. Pin the number in `PINNED` (`tests.rs`) and write the list above anew:
   `DEEDS_WRITE=1 cargo test -p coop-client --lib deeds::tests::the_docs`.

Adding a zone, a waypoint, a hidden passage, a mini-boss, an instrument, a fish or a named person makes
`needs_match_what_there_is` fail until the deed that wants all of them asks for the new number. Whoever had finished it keeps it.

## Tests

- `cargo test -p coop-client --lib deeds`: numbers pinned, texts plain and short enough, every gift exists and names
  its deed, a finished character finishes them all, every live one has a sender, coins, paid once (reload, another
  character, a crash on either side, an older game in between), the feed's lines, the body's deeds.
- `tests/save_compat.rs` `deeds_default_and_are_credited_once`: every golden save. `crates/server/tests/relay.rs`
  `deeds_are_told_in_every_zone`.
- Smoke stages: `deeds` (counted and paid once over a restart, a second character, an account that can't be
  written), `deeds-old-save` (a save of 0.1.0 credited in one line; what 0.2.0 leaves of the file pays nothing
  again), `deeds-coop` (a big one is read in another zone, a small one isn't, a flood is cut), `deeds-input` (the page with keys and a gamepad),
  `ui-audit` (the page in every size).
- Developer console: `deed <id> [n]` ([DEVTOOLS.md](DEVTOOLS.md)). Log lines start with `[deed]`.
