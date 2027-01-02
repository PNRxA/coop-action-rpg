# Treasure charts

A picture of a real place, drawn in brown ink, and something buried there. Nothing on the map points to it: finding
the place is the game. Alone or with any number of friends.

Code: `crates/client/src/logic/charts/` (pure, unit-tested: `places` where a chart can lead, `sketch` the picture, `clue` the
words, `loot` and `gifts` what lies there, `mod` the chart itself and the save), play `nodes/game/charts.rs`, the page
`charts_page.rs`, the picture on the HUD `nodes/chart_hud.rs`; the zone's side `crates/sim/src/digs.rs` (the words) and
`zone_sim/dig.rs` (guards); art `tools/artgen/redraw/halfpace.py` and `doll_halfpace.py`.

## Playing

- **Tamsin** has a whole chart for you once you have brought her home (the side quest *Short Legs*, after *Lost Lines*). They are
  all by Halfpace, who mapped the Underways before her on very short legs: **one pace is one flagstone** (a tile).
- **Scraps** turn up from then on: foes (1.2 %, elites 6 %, bosses 15 %), chests (30 %), and heaps of rubbish (Scrounging, 5 %).
  Any four make a chart: *Use* them in the bag, or piece them together on the **Charts** page (character menu, bottom row).
- **In hand**: a chart you unfold hangs under the player frame, in place of the quest tracker, until you fold it up (at its own size
  whatever the UI scale; in a fight it steps aside with its spade, and is back after five calm seconds; where there is no room for a long riddle, with large text or a larger UI scale, its words are on the Charts page alone). Up, where
  nothing else answers it, puts a spade into the ground where you stand. Wrong place: *only packed earth*; within five
  paces: *it sounds hollow here*. Within a pace and a half of the place it is the strike check of the professions.
- Then it lies open, or something was buried with it.
- Used up is a chart only when its owner has had their share. Whoever falls, leaves or loses the connection digs again.

## Grades

The better the chart, the less it says. What it says is read off the level, so it is always true and leads to one place.

| Grade | Rarity | The picture | The words | Guards | Places |
| --- | --- | --- | --- | --- | --- |
| Plain | Common | whole, with the cross | the name of the zone | none | 1 |
| Faded | Uncommon | whole, no cross | the region; paces from something in the picture, or from the end of a floor | 2 | 1 |
| Crooked | Rare | whole, the cross in a wrong place | the region; by how much the cross lies | 2 | 1-2 |
| Torn | Epic | the side with the cross is torn off | the region; paces past the tear, paces below the upper edge | 3 | 1-2 |
| Riddled | Legendary | a piece out of the middle | the region; a riddle: what is under, over and beside the place | 4 | 1-3 |

Which grade four scraps make depends on how many hunts one has followed to the end (`grade_odds`): plain ones first, all five
from the eleventh on. A hunt of several places hands over its next chart in the cache of the one before, never in the
same zone twice running.

A riddle takes as few facts as will do, the vague ones first (`clue::riddle`); if the picture has several such places it says which,
counted from the left.

## Places

There is no list of places. Every zone on the map takes part by being there, except the town and zones with a boss; a new zone
needs nothing. `places::ground` finds, on entry of nothing but the level:

- three tiles of level rock or planks, two tiles of air over them;
- that one gets to from an entrance with starting movement (no double or wall jump), by travelling stones and dust in the light, too;
- three tiles or more from whatever else answers Up or hurts, [dead lamp posts](OWN_LAMPS.md) among them, four from ways out, seven from people and shops, clear of
  spawners and of the mini-boss, not under water, in a draught, in the way of a travelling stone, on dust that bears only in the light, or inside a secret wall.

The walk over the tiles (`Walk`) gives a player less than they can do, since it runs in the game when a chart is made (under a
millisecond). `every_place_can_be_reached_with_starting_movement` holds every place of every zone against the real
movement controller (`logic/reach.rs`, [LEVELS.md](LEVELS.md)).

A chart goes to a zone its owner has been to, at most four levels over their Combat level; zones more than twelve levels under it come
a third as often. The chart keeps the place itself (zone and tile), so it leads to the same spot in every version that has it.
If a zone is rebuilt and the place is gone, its words say so.

### Telling places apart

`Atlas::distinct` lays the picture over every other view of every zone, in every position, and counts the tiles of
rock and plank that differ. Something one knows a place by (a shrine, a vein, a lamp) that stands in one and not in the other
counts as six tiles, and another region's hatching as 5 % of them. Only what is left of a torn picture counts. Less than
**10 %** to the nearest look-alike, and that cut of the place is not used. Views of the same zone up to seven tiles away are the same
place. `every_picture_can_be_told_from_every_other_view_of_the_world` checks it over charts of every grade and level.

`cargo test --release -p coop-client --lib charts::tests::dbg_places -- --ignored --nocapture` prints the places of every zone and how near
their nearest look-alike is; `CHARTS_OUT=<dir> ... dbg_sketches` writes pictures. Every zone
that takes part has a place; the Ivy Cistern has just one, over the ride on the stone, and a few have only two or three.

## The picture

`sketch::draw`: 27 x 15 tiles at 10 px, from the level's own rock, planks, plants, props, veins and water. Rock is hatched in every
region's own way (`hatch`; a region without one gets shingles). Things are traced from their sprites: the outline, and the
dark parts of it, in ink on bare paper. Foes, people, pots and crates are left out: they don't stay. It takes about 20 ms in an optimised
build, once for each chart.

The same zone, tile and seed give the same pixels. Without a renderer (headless) the sprites are missing, the rest is there.

With *Read aloud* on, the picture is said in words, too, when a chart is unfolded and on its page (`clue::picture`): how it ends on either
side, what stands in it from left to right with the paces between, and where the cross or the tear is. Nothing that isn't to be seen.

## Together

- Whoever unfolds a chart holds it up for everybody in the world, wherever they are; who comes later is shown it too. For them it
  stays folded: one line in the feed, and the quest tracker stays. On the Charts page (character menu) they take it in hand, and
  then have it as if it were theirs: picture, words, spade. From then on the next charts of the same owner open by themselves,
  until one is folded up or either leaves (`logic/charts/friends.rs`). A share of the cache needs no chart in hand.
- Anybody can dig. The owner has to be in the zone when the place is hit.
- **Everybody has a whole share of their own**: the same rolls, the same chances, whoever's chart it is. The cache waits
  five minutes for whoever is still on the way, and nobody can take anything from it that is somebody else's.
- Nobody is paid twice for one chart (`ChartBook::paid`, by its number; the last 200), also not if it changes hands.
- Charts and scraps can be traded, sold and left in the friends' chest like any item.

### Guards

The zone sends them (`zone_sim/dig.rs`): of its own kinds, of its level, at the sides of the hole, one more for every second player. Those
that can't fight by themselves wherever they are set down stay away (turrets, ceiling hangers, burrowers, menders...). Two hunts of
three have them; the last place of a longer hunt always. None under planks, and none in a zone without foes. Once they are down the cache is
open. While the guards of four digs are up in a zone, a fifth dig has none. Guards nobody beats go back after four minutes, and one digs again. They give XP and loot as foes do.

### On the wire

Charts have no messages of their own; they use what is there:

| What | Message |
| --- | --- |
| A chart shown to a friend | `Trade { to, Offer { rev: 65535, items: [the chart], coins: 0 } }`, never while a trade is open between the two |
| A dig, its guards, the cache | `HazardTriggered { id: "chart:dug:..." }`, `"chart:guarded:..."`, `"chart:open:..."`, `"chart:gone:..."` |
| A chart in the bag, a trade, the market, the chest | the item's JSON, with the picture in a field `chart` |

A game that knows nothing of charts passes over all three. When a zone says nothing about a dig, the one who dug says after a second and a half
that the cache is open: nobody waits for an answer that got lost. An older game that loads a save drops the charts and scraps in it, as it does
with every item it doesn't know.

## Rewards

| | |
| --- | --- |
| Coins | 45 to 110 % of a bounty at the level of the place, by grade; 40 % of that on the way. At most the level of whoever digs plus four |
| Materials | one to three lots of what the zone's foes and veins leave |
| A scrap | every fourth last cache |
| A note | one of eight, in order, with every last cache until all are read (the page's second tab) |
| A gift | in 15 / 35 / 50 / 65 / 100 % of last caches by grade, one you don't have yet |

The gifts (`gifts::GIFTS`), each once, for the one who found it or helped: the **Halfpace** set (Halfpace's Hat, Measured Coat, Bundle of
Charts), the furnishings *Nearly a Chart*, *Halfpace's Stool* and *Somebody's Box*, and the tune *Half a Pace*. No gear, no stats.

Why it is no farm: a chart's worth of scraps is some 250 kills (one in twelve an elite), nothing sells for more than it is made of,
and there are over two hundred places, so nobody knows them all by heart. (`a_place_pays_no_more_than_a_bounty_and_a_little`, on
the coins; `what_a_place_gives_is_worth_two_bounties_at_most`, with what the materials sell for; `scraps_are_no_farm`.)

### Measured

- **Scraps**: by the odds it is 2.9 an hour at 180 kills, so a chart about every 1 h 20 min of fighting. (At the 0.8 % there were first,
  the odds said 2.2 an hour; the pilot had three in an hour and a half, 304 kills in six zones.) A heap of rubbish comes back after 65
  to 100 s and has one in twenty times: standing by one gives some two an hour.
- **Time**: from a zone's entrance to a place it is 10 to 190 tiles of way, 45 on average: seconds, not minutes. Guards took the
  pilot 6 to 14 s (two or three of them, four fights) and 16 and 54 s (four of them, two fights). A dig takes three. All the rest is recognising the place.
- **Pay** (coins, and what the materials sell for; whole hunts, by 300 rolls each):

| Level | Plain | Faded | Crooked | Torn | Riddled | A bounty's coins | A minute of foes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 10 | 73 + 133 | 98 + 156 | 142 + 229 | 173 + 240 | 248 + 272 | 184 | 115 |
| 24 | 129 + 195 | 176 + 237 | 258 + 356 | 299 + 378 | 438 + 444 | 380 | 224 |
| 40 | 200 + 530 | 280 + 546 | 403 + 939 | 495 + 889 | 725 + 1153 | 604 | 359 |
| 50 | 316 + 584 | 431 + 612 | 672 + 1083 | 750 + 1001 | 1176 + 1242 | 1144 | 450 |

  The materials are worth more than the coins. A chart pays what one and a half (plain) to five and a half (riddled) minutes of foes do, and one comes every hour and a third: a little
  extra, never the quickest way to coins.

## Save

`Character::charts` (`ChartBook`, defaulted, left out while empty): hunts done, shares, paid numbers, gifts, notes, where the last one led, Tamsin's first chart (whoever has lost it gets the same one again). A
chart is an item (`1802`) with a field `chart`; scraps are `1801`. Given without a picture (Tamsin, the developer tools), a chart gets a plain one
at once.

## Tests

Unit tests: `logic/charts/tests.rs`, `digs.rs`, `zone_sim/dig.rs`. Flags: `--chart-give=plain|faded|crooked|torn|riddled[:zone[:x:y[:places]]]`
or `--chart-give=scraps`; `--chart-bot` goes where the chart in hand leads, digs and takes its share. Smoke stages `charts`,
`charts-quest`, `charts-input` (keys, then gamepad), `charts-coop`, `charts-late` (a friend comes when the hunt has gone on), `charts-hands` (traded, and through the
friends' chest), `charts-lost` (the server dies during a dig), `charts-left` (restarts, loot left lying, the same chart again). Everything logs `[chart] ...`.
