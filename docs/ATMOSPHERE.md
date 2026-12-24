# Atmosphere

What lies between the lamps: cool shade where no light reaches, a region's own colours, mist and light shafts,
insects, drips and motes, plants and hanging lamps that give way, dark shapes passing close to the camera. Looks
only: nothing of it is sent, saved or felt in play, and without a window (servers, headless tests) there is none.

- `godot/data/atmosphere.json`: a look per region; per zone factors on it and its **lamps**.
- `crates/client/src/logic/atmosphere.rs`: reading and checking it, the light map, how plants are pushed (tested).
- `crates/client/src/nodes/atmosphere.rs`, `godot/shaders/atmosphere*`: drawing it. `nodes/lighting.rs` owns it and
  tells it each frame about the lights that burn, who moves about and what has to be seen.
- `tools/artgen/redraw/atmosphere*.py`: its pictures ([ASSETS.md](ASSETS.md)).

## Setting

*Graphics > Atmosphere* ([SETTINGS.md](SETTINGS.md)): **Full**; **Reduced** keeps shade, colours, lamps, the paler distance
and the still shapes; **Off** is the look without any of it. The calm picture allows Reduced at most and nothing moves. With
Lighting off there is none.

## Reading the game comes first

- Players, foes, shots, loot and marks are drawn above the re-lit world and keep their colours.
- The mist parts round them, round thorns, vents and everything one uses, and it is a little darker right behind them, but
  with hardly any cool shade: the dark ones among the foes stand out by a lighter ground (`LightMap`, its fourth channel;
  `Lighting::clear`). Not round a foe that hides (`shows_itself`), nor through a secret wall, which is shaded like the rock
  beside it.
- Thorns, vents, chests, levers, signs, ledges and the edge of every floor are held out of shade and floor mist
  (`ground_map`).
- A front shape fades out before any of that, loot and people too, and comes back only from outside the view. Along the
  ground there are none in a boss fight, and none at all with the calm picture or the simple backdrop.
- "Dim the background" and high contrast thin the mist and the shafts; lamps go out when somebody puts out the lights.
- Lamps flicker by 5 %, at 1 to 2 Hz; nothing here flashes.
- `scripts/contrast_check.py` measures it over all zones, full and reduced
  ([DEVELOPMENT.md](DEVELOPMENT.md#does-the-air-hide-anything)): run it after any change to the numbers, the lamps or the shaders.

## Tuning

`atmosphere reload` in the console reads the file anew while playing, `atmosphere off` / `full` / `reduced` compares
([DEVTOOLS.md](DEVTOOLS.md)). Strengths of a region are 0 to 1; a test holds them to gentle ones.

Lamps are `[x, y, "hang" | "stand"]` in cells: `hang` from what is above the cell, `stand` on what is below. They
stand where a person would have put them, on the way that leads on: turnings, landings, exits, beside
shrines. None where fires or other lamps are near, none that points at a secret or a dead end. Stretches of dark between them are the point. A test refuses
one in rock, in an exit, on top of something, or hanging from nothing; the log names it when the zone is built.

## Cost

Two passes over the 640x360 view (Reduced: one, which never reads the picture back) and a light map of 90x55 cells worked
out from the pool's lights, however many lamps a zone has. What is out of view is neither moved nor drawn. Without a
window there is nothing of it to build. Numbers: [PERFORMANCE.md](PERFORMANCE.md#the-air-between-the-lamps).
