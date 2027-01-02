# Next ideas

A design paper, of which only four of the small ones are built: where the game is thin, three proposals for the next larger piece, five small ones, and which to take.
Counted from the data, the levels and the docs at `dd730be`; names, numbers and sizes of the proposals are first guesses.

## 1. Where it is thin

| Who | What is thin | Evidence |
|---|---|---|
| First two hours | **The story asks for little fighting** | The first 8 main quests, the Lantern Colossus included, want **4 foes** beaten. He is level 30: 5.8 h of fighting by the simulation, some 20 minutes on foot ([FIRST_HOUR](FIRST_HOUR.md)) |
| | **No place says how strong it is** | A red line comes on arrival, *after* the walk. World map, quest log and tracker show no level |
| | **The town is quiet** | The four at the stations (Pell, Bran, Odile, Hask) have **0** lines to say in passing, everybody else 2 to 4 |
| The middle, alone | **Few places for many hours** | Combat 10 to 30 is 5.3 h of fighting, with 6 zones (levels 11 to 26) and 4 main quests. The rest is lists: bounties, challenges, charts |
| | **Nothing one does stays** | A kept world remembers gates and levers, but in none of the **47** zones stands anything a player *chose* |
| Four friends, story done | **Mostly one place, one fight** | Trials (par 5 min), world events (2.5 to 4), Old Fathom (6 to 10), the dive, soon the cart (10 to 15): one zone, nearly always foes. Else music, feasts and photos, minutes each |
| | **The story hardly knows them** | One of 44 main quests mentions a friend, as an option. Of 61 side quests 4 need one (three fights, one trade), 5 more have a goal for two as an extra |
| | **Nobody moves together** | But for lamps held in the Eaves, dash, pogo and hollows serve one's own way. Nothing is thrown, caught or handed over in a leap |
| Everybody | **One's look ends at one's skin** | 435 looks, 25 companions, 107 furnishings: on the body, or behind a door one has to knock at |

Not thin: looks, rewards, calendars, things to fight. So no proposal adds a region, a currency or a list.

## 2. Three proposals

Sizes are against the lamp cart (1.0 = some 10,500 added lines, 6,700 of them Rust).

### A. Lamps of Your Own (personalisation; for one, and for friends)

*Wick's ledger has a page of lamps that were never on his round. "They don't want a lamplighter. They want somebody."* ([picture](../previews-tmp/next-ideas/1-your-own-lamps.png))

**Minute by minute.** From *The Dimming* on, two to four dead posts stand in every zone with foes, off the way. **0-3**: the map says only that there is one; moths circle it.
**3-6**: it went out for a reason: *dry* (carry oil through the zone, hands full), *nested* (something lives in it), *crooked* (three blows in time), *choked* (climb along the vine to its root), *shy* (burns only
while somebody sits by it, or plays to it), *somebody's* (one of the seventeen people knows the name on it). **6-8**: build it: foot, head, glass (the colour of its light), something hung on it, a few words; one
press repeats the last design. **8**: it burns for good, and a little life comes back: moths, a bench, somebody from the story passing through.

**Why one comes back.** Some 100 posts in 36 zones, always some at one's level; parts from all over the game (the Falselight's tower as a head). Passers-by warm their hands once a day, and the lamp
keeps count. Dressing it anew is free. In a friend's world other lamps stand.

**Builds on** the lodging's pieces and text cleaning, the charts' finder of reachable places, carried lanterns, kept worlds. **New**: no zone, no foe; some 35 parts (a third exist as furnishings) and a dead post for each
region; 10 sounds; on the wire a zone's lamps in its welcome, one request, one notice. The server keeps them per world, alone the character does.

**What could go wrong.** *Alone* it is a chore: so six reasons, never one twice running, paid like a bounty. *Eight*: one builds, seven watch: so up to four keepers hang something on a lamp, and nests grow with
the party. *Strangers*: one lamp a player in a zone, words can be hidden, the founder can take a lamp down, and it goes after 60 days away (the parts come home). *Light over a warning*: glow is capped, behind all that
fights. It gives no rest and no power.

**Size** 0.6. **Tests**: every post reached with starting movement, clear of spawners and ways; each reason solved alone; hostile words and parts tamed; old saves; smoke alone, with four keepers, after a server restart;
`contrast.sh` with full lamps; the pilot lights ten in a row, timed.

### B. The Warm Hand (friends in motion; works alone)

*A lamp that is out for good wants fire from another lamp, and fire doesn't keep in a pocket. No hand can stand it for long.* ([picture](../previews-tmp/next-ideas/2-the-warm-hand.png))

**Minute by minute.** Three rooms made of a region's own zones. **0:00** somebody takes the ember. The holder runs, jumps and dashes but can't strike, and after 8 s has to throw it; hands that held it need 6 s to cool.
In the air it glows up, on the floor it cools; cold, it is back at the last bracket. **0:30** it finds its shape: one throws over the gap, one is already in the air, one clears the landing, one is ahead at the lever.
**2:00, 4:00** a bracket, a breath, a room of another kind (gusts, tide, light and heavy). **6:00** uphill, every catch a leap. The dead lamp takes, and lights the way back from end to end.
**Alone** the other hand is the wall: throw it at a bracket ahead, which holds it for 12 s, dash after it, take it off.

**Why one comes back.** 12 set routes, one of them the week's; best times by size of party; a stamp if it never touched the floor; it is short. Looks as gifts, one a day.

**Builds on** the Sounding's rooms, the Trials' level, countdown, results and pay, the regions' hazards, pings. **New**: no zone files, no foes; route sheets; aim and catch for keys, pad, one hand and Access;
three poses on every layer of the doll; bracket, ember, dead lamp; 12 sounds and a tune; on the wire the ember (holder, flight, place), asks to take, throw and catch, the run.

**What could go wrong.** *Slow lines*: who caught it? The zone decides, by what the catcher saw; a throw is a slow arc with a wide reach. *Alone* it is a jumping test: a bracket every 10 tiles, a fall costs seconds, not the
run. *Eight*: two play, six run along: one ember for every three, and all must arrive. *Unequal friends*: the heat keeps the best from carrying alone.

**Size** 0.9, mostly feel and netcode. **Tests**: every route alone, by the real controller, throws included; the ember never lost or doubled under loss, jitter and a holder who drops; smoke alone, two, a late
joiner, eight, with simulated delay; the pilot measures how long each of eight has nothing to do.

### C. The Sheet Theatre (friends, no fight; personal by what it tells)

*Odile's largest bedsheet, Mott's brightest jar behind it, and a town that remembers it better.* ([picture](../previews-tmp/next-ideas/3-the-sheet-theatre.png))

**Minute by minute.** A yard behind Lanternrest. **0:00** pick a play from what *this* party has done: a boss, a mini-boss, a fall. Parts: yourselves, the boss on sticks (one of you), moon, waves, bell, music.
**0:40** the jar is lit, and behind the sheet all are black paper. A strip shows what comes: to the mark, leap, hold that pose, strike, ring. Three times the play asks *how was it?*: as it was, bigger, or quite differently. The set
changes, and the town has its say ("I was taller," says Mott). **4:30** the end as you told it, a bow, a thrown flower; a bill with your names hangs in your lodging.

**Why one comes back.** The repertoire grows with what one beats (42 bosses and mini-bosses), three choices make 27 tellings, people ask for a play now and then, and own plays are made on the strip and given away as a code.

**Builds on** poses, the shared beat, instruments, outfit codes, photo mode; a shadow needs no new sprites. **New**: one room, a shader, 25 paper pieces, a strip on the HUD, some 150 lines of talk, 12 sounds; on the
wire the play, a cue met, a choice.

**What could go wrong.** *Alone*: one works two parts by turns; the weakest of the three. *A rhythm exam*: nothing can fail, a missed cue becomes a joke. *Eight*: at least six cues a minute each, or the play isn't offered.
*Stale after five*: the real danger; it stands and falls with the writing. Own plays have ready-made lines only, no free text.

**Size** 0.7, a third of it writing. **Tests**: every play for 1 to 8 keeps the rule on cues and never waits for somebody who left; hostile codes; smoke alone, two, late, leaving; how near two screens show one leap.

## 3. Five small ones for the first two hours

At most a day each; no numbers, saves or messages change. **1, 2, 3 and 5 are built** ([UI.md](UI.md), [QUESTS.md](QUESTS.md#playing-it), [BESTIARY.md](BESTIARY.md)).

1. **Levels where one decides.** The level of a zone's foes on the world map, at the waypoint and in the quest log, marked when it is far above one's own.
2. **"On the way there."** If the followed quest leads more than 8 levels up, the tracker names one thing that fits now: a side quest, a bounty, a zone. The gentle half of FIRST_HOUR's first open decision.
3. **What felled you.** Under "You fell" the blow's name and the bestiary's answer ("Step back and let it land on nothing"). All 211 moves have one, but one has to look it up in the book.
4. **The rack shows the swing.** Wick's fourteen weapons differ by a line of text, and one picks once. The chosen row plays its swing or shot on one's own figure, as the dressing room can.
5. **The town says something.** Three lines in passing for Pell, Bran, Odile and Hask, changing with the first acts, some pointing at what is missed: the stash, the board, the lodging.

Still the owner's, as they change numbers: shared XP beside a far stronger friend (FIRST_HOUR), the Colossus' health (GAMEPLAY).

## 4. Recommendation

**A, Lamps of Your Own**, because it alone gives something to all three players, from the first evening to long after the story, and, as the smallest of the three, puts what one has made one's own out where friends walk past it.

Then B, the quick counterpart to the slow cart; C when there is time to write. Of the small ones 1 and 2 first, together.
