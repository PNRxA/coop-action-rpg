# Weather and photos

## The weather underground

Rain off the roofs, spores, falling ash, rolling mist, glass dust, draughts. It comes and goes with the world's clock, so everybody
in a world sees the same at the same time. Looks and sound only: no combat rule knows of it, and nothing is sent or saved.

| Kind | What it is | At home in |
| --- | --- | --- |
| Rain | drops from real roofs to real floors, heavier in curtains; splashes, rings on water, wet steps | the ruins, the Slackwater, some of Glimmerdeep |
| Spores | soft clumps that turn and glow a little | the ruins, now and then the Slackwater |
| Ash | grey-brown flakes, a few with a glowing edge, in drifts; a line of it on the floors | the Cinderworks |
| Mist | banks that roll through, high up and along the floors | everywhere but most of the Cinderworks |
| Glass | small slivers that turn and take the lamps' colours | Glimmerdeep, the Plumbless |
| Draught | torn streaks, dust along the floors; plants and hanging lamps lean. Always one way in a zone | the Galewell, the Cinderworks, the Plumbless |

Each also tints its region a little, so that a zone in weather looks different at a glance. The numbers are held down by the
contrast check: behind who is to be seen there is no room for a paler distance.

### Which one, when

`logic/weather.rs`, a pure function of the world's code, the zone and the shared clock (`econ::cycle_clock`):

- Time is cut into slots of five minutes, with a phase for each zone. A hash of its own (the same on every machine, not
  std's) draws one kind for each from the region's mix in `godot/data/weather.json`.
- A kind drawn twice running makes a pause: the second slot is clear. With that it is still and clear about half the time.
- Six seconds to go, six to come: at a change there is nothing for a moment. A clock a second off is hardly seen.
- Always calm: zones with a boss of their own, Trials, the lowest landing, lodgings. Rooms of the Sounding have their region's mix.
- While a boss or a mini-boss fights, less than a third of it is left.

`weather.json` names mixes per region, per zone where one differs, and a `default` for every other region: a new one works
without an entry. `kinds` holds what each does to the air of its region (`Push`: so much more mist, haze, shade; factors on tones).

### How it is drawn

- What it does to mist, haze and colours goes into the passes the air has anyway ([ATMOSPHERE.md](ATMOSPHERE.md)); far drops
  and flakes are one more texture in the pass behind the rock. No pass is added.
- What falls near by is `nodes/weather.rs` (`WeatherLife`): pixels and small flat shapes behind the characters, worked out each
  frame from the air's clock and from places in the world. Nothing is kept, nothing outside the view is worked on, nothing falls through rock
  or shows in a secret place.
- It stays off the roofs, for what hangs there may hide, and the air must not clear for it.
- It thins out round whatever the air clears for: players, foes that show themselves, shots, loot, thorns, chests. "Dim the background" and
  high contrast thin it further, darkness puts it out.
- Its tones come from the region's look, so it suits a new one.

### Settings

*Graphics > Weather*, also on *Access > Seeing* ([SETTINGS.md](SETTINGS.md)): **Full**; **Light**: single drops and flakes and the
tint, no mist that rolls, no shapes; **Off**: none, and silent. It needs the atmosphere: none without it, at most Light with a
reduced one. With the calm picture or without ambient effects nothing falls or drifts; a part of the tint (`light`) and the sound stay.

### Sound

A loop for rain, ash, glass and draughts over the region's bed, as loud as the weather is strong, on the Ambience volume. Mist and spores make none.
They are synthesised (`tools/audiogen/build_weather.py`, [ASSETS.md](ASSETS.md)). It tells nothing, so there is no caption.

### Trying it

- `--weather=rain` or `--weather=mist:0.5`: that one for this run, in every zone but the Trials; `--weather-slot=SECONDS`: shorter slots.
- Console: `weather`, `weather ash 0.7`, `weather setting`; `atmosphere reload` reads `weather.json` anew too.
- Log: `[weather] zone=rootwound kind=rain next=clear in=143 level=Full` on entering a zone and at a change. The world's code is never in it: it lets people in.
- `scripts/contrast_weather.sh`: whether anything is harder to see, in every zone with every kind it can have, at full strength
  ([DEVELOPMENT.md](DEVELOPMENT.md#does-the-air-hide-anything)). Run it after any change to the numbers.
- Smoke stages `weather`, `weather-coop`, `contrast`. Cost: [PERFORMANCE.md](PERFORMANCE.md#the-weather).

## Photo mode
