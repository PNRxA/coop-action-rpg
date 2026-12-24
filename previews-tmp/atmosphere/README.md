# Atmosphere mock-ups: now beside D, the mix

Pictures of the real game with a rough prototype (`--mood=d`, or `mood d` in the console; `mood now` is
today's look). Nothing here is meant for main.

| | |
|---|---|
| `rootwound_sheet.png`, `hub_sheet.png`, `crystal_sheet.png`, `hot_sheet.png`, `boss_sheet.png` | now beside D, with a close-up |
| `<scene>/<scene>_now.png`, `_d.png` | the single stills, 1280x720 |
| `clips/rootwound_now.mp4`, `clips/rootwound_d.mp4` | the same walk of 8 seconds |

## What is flat or busy today (20 zones looked at)

- Darkness is even: away from lamps, rock, back wall and backdrop sit close together in brightness.
- Most zones have one light, the player's. Long stretches have no lamp of their own.
- The back wall ends in hard rectangular steps against the backdrop (caverns, Galewell, Cinderworks).
- Almost nothing moves by itself but small motes. Plants and lamps stand still.
- What works and must stay: the cold steel and hot ember of the Cinderworks, the lit town, the drowned
  lamps of the Slackwater, foes and shots that pop.

## What D is made of, and what it takes to make it real

| Part | Work | New art | By hand, per zone |
|---|---|---|---|
| Shade and region colours (a pass behind the characters) | medium | none | no: data per region |
| Lamps | small in code, most of the hand work | a lamp per region that no shot looks like | **yes, every zone** |
| Mist and pale distance | medium | none | strength only |
| Light shafts with dust | small | none | where a shaft makes sense |
| Dark shapes before the camera | small | drawn for all six regions (first version) | off where they are in the way |
| Swaying plants and lamps that part | small to medium | none | no |
| Insects, drips, motes | small | drawn (first version) | no |

## Does it still read? Measured, and not yet good enough

Distance in colour between a thing and its surroundings (CIE Lab; higher stands out more), ordinary
sight / the worst of three kinds of colour blindness. One hand-placed box per thing, one still per scene.

| | now | D |
|---|---|---|
| Chest, Rootwound | 13 / 9 | **57 / 49** |
| Chest, crystal hall | 41 / 25 | **80 / 55** |
| Trial gate, hub | 48 / 43 | **61 / 49** |
| Fire shot, Crucible Hall | 54 / 47 | **61 / 51** |
| Ground marks, boss | 16 / 14 | **20 / 16** |
| Player, Rootwound | **30 / 28** | 23 / 22 |
| Player, crystal hall | **32 / 29** | 21 / 17 |
| Player, boss | **32 / 31** | 23 / 22 |
| Thorns, Rootwound | **27 / 24** | 18 / 17 |
| Thorns, crystal hall | **17 / 16** | 13 / 13 |
| Seed shot, Rootwound | **92 / 64** | 42 / 32 |
| Falling quill, boss | **58 / 47** | 48 / 36 |
| Boss | **51 / 46** | 43 / 37 |

Chests, gates and marks gain. The player, thorns, the boss and some shots lose: the lit mist behind them is paler than
today's dark air. The real version has to keep the air behind them darker. In the Crucible Hall the new
lamps have the orange of the fire shots; they need another colour or shape.

Flashing: `scripts/flash_check.py` finds none over its limit in either clip (a walk, not a fight).
Reduced flashing and the calm picture have not been tried with the prototype.

## Cost

`scripts/perf.sh`, release library, two runs of each. **This machine has no graphics card**: the drawing
times are a software renderer's. They show that D draws clearly more, not what a player's computer needs.

| | now | D | budget |
|---|---|---|---|
| Game logic per frame, hub | 0.15 ms | 0.18-0.20 ms | 1.0 |
| Game logic per frame, fight (22 foes) | 0.50-0.51 ms | 0.56-0.60 ms | 2.5 |
| Nodes, hub / fight | 374 / 652 | 385 / 661 | 450 / 800 |
| Draw calls, hub / fight | 91 / 110 | 104 / 115 | none set |
| Whole frame in software, hub / fight | 28-29 / 28 ms | **54 / 53 ms** | none set |
| Allocations a frame with a window, hub | 74 | 148 | (100, without a window) |

The drawing nearly doubles in software. The cause is the prototype's full-view passes (two of mist, one
of haze, two of shafts, one of shade), most of which work out their noise and all lamps for every pixel.
They can be merged and most of it drawn into small textures beforehand.

**Reduced** would keep colours, lamps and the still shapes, and leave out moving mist, dust, insects and
sway. **Off** is today's look.

**First steps:** the shade pass with region colours and the lamps, zone by zone, with the contrast check
running from the first day; then mist and shafts in one cheap pass; plants and insects last.
