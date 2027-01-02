# audiogen — ElevenLabs SFX/music regeneration

- `prompts.json` — every SFX: prompt text, duration, prompt_influence, loop flag, suggested game event.
- `generate.py <category/name> ...` (or `--all`) — regenerate SFX to `raw/<category>/<name>.mp3`; prints what each cost (about 11 credits a second).
- `process.sh [names...]` — trim silence, peak-normalise (-1 dBFS; world ambience -12 dBFS), write WAV (mono 16-bit 44.1 kHz) / OGG into `godot/assets/audio/sfx/`.
- `build_minis.py [names...]` — does for the mini-boss and rare foe sounds (`*_wake`, `*_own`, `*_idle`, `mini_*`, `rare_*`) what
  `process.sh` does for the others, and layers them: its `BUILD` table is the record of what is made from what. Its extra
  raw material (`raw/parts/`) has its prompts under `parts` in `prompts.json`; none of it ships by itself. Don't run `process.sh` on these.
- `build_weather.py [names...]` — the same for the loops of the weather (`weather_*`): layers their takes on a ring, so without a seam, and writes
  their manifest entries. Don't run `process.sh` on these either.
- `build_fathom.py [names...]` — the same for Old Fathom and the ravels (`fathom_*`, `ravel_*`), and writes their manifest entries.
  Don't run `process.sh` on these either.
- `build_afterlit.py [names...]` — the same for the afterlit bosses' own moves (`false_foghorn`, `false_landfall`, and from the game's own sounds `poise_lend`, `poise_settle`).
- `build_eaves.py [names...]` — the same for everything of the Eaves (act 7: lights, foes, the Caretaker, mini-bosses, rare foes,
  wooden footsteps, `ambience_eaves_loop`), and writes their manifest entries. Don't run `process.sh` on these either.
- `eaves_players.py` — the toy piano, saw and clock that play in `build_eaves.py`, synthesised.
- `music_prompts.json`, `music.py <name>`, `process_music.sh` — same for music (`/v1/music`, music_v1, instrumental) into `godot/assets/audio/music/` (-16 LUFS OGG).
- `measure.py` — objective checks against per-category targets: duration, peak, loudness (LUFS / RMS), leading silence, loop seams (sample jump and level change at the loop point; music as the game loops it: its 0.6 s crossfade from `suggested_loop_end_s` into `loop_start_s`, failing if the level dips more than 4 dB below the track's own dips). `--fix` trims leading silence, crossfades bad loop seams and pulls over-full-scale peaks to -1 dBFS (keeping the format and bit rate). `python3 -m unittest tools/audiogen/test_measure.py` fails on any outlier not listed in `ACCEPTED`.
- `check.py` — mechanical sanity stats (format, duration, peak/RMS, active fraction, spectral centroid). Not a substitute for listening.

Playable instruments (`godot/assets/audio/instruments/`, tunes in `godot/data/tunes.json`), synthesised, no service involved:

- `instruments.py` — renders every sample and the manifest from numpy with fixed seeds, the same bytes each time; `--check` compares
  the committed files with a fresh render. One sample every 4 semitones. Change a sound here, never in the WAV.
- Held voices loop through a WAV `smpl` chunk. Godot stops one sample before the end point in the file, so the end written
  is the first sample after the loop (other samplers may play that one sample twice).
- `measure.py --instruments` — table of tuning (cents from A4 = 440), start, loudness, decay and loop seam per sample; the unit test runs the same checks.
- `render_tune.py` — `render_tune.py brans_second_hammer lute fiddle:1 drum -o out.ogg` plays a tune with the shipped samples as the
  game would, parts a number of bars late; `--check` validates the tunes and counts the clashes of each with itself one bar later.

The ranged sounds (`player/bow_*`, `arbalest_*`, `sling_*`, `stone_*`, `shot_hit_*`, `quiver_*`) were picked from several takes
per prompt and edited further than `process.sh` does: tails cut short with a fade, a high-pass (60 Hz, 130 Hz on one throw),
the treble of the brightest ones lowered 6 dB above 5 kHz, takes of one event evened out in level. `stone_shatter_*` are layers of
three or four takes (crack, debris, a low thump). `sling_whirl_loop` is slowed to 82 % and starts in a lull.

The magic sounds (`player/wisp_*`, `needle_throw_*`, `knot_tie_*`, `threads_snap`, `coal_lob_*`, `smoulder_*`, `cast_hit_*`, `glow_*`,
`limn_strike`) were picked, trimmed, high-passed and faded the same way, with the treble of the brightest ones lowered 4 to 9 dB above
about 5 kHz, a soft limiter on the peakiest, and the peak at -2.9 dBFS on the densest (hum, needles, wisp out / home, `glow_bright`).
`prompts.json` holds the prompt of each one's main take; most are layers. `wisp_hum_loop` is two sustained glass notes tuned to 220,
330 and 440 Hz, each looped in phase, with a slow swell; `wisp_home` and `glow_bright` are one note laid twice, a fourth down and a
fourth up; `wisp_out` is a pluck plus a breath of air; `glow_gutter` three flame puffs, a hiss and a pluck both slowed to fall;
`threads_snap` a creak sped up, then another take's tear; `coal_lob_*` a chain plus a whoosh cut from `smoulder_flare`'s fire;
`cast_hit_*` a mallet knock, a thump and a sparkle from a `wisp_burst` take. Prompts that said "magic", "airy" or "light" mostly gave
hiss above 10 kHz: name a physical source instead.

The companion sounds were picked the same way. `companion_nose` is one bell take laid over itself a fourth higher, 0.2 s later;
`companion_pet` has a 60 Hz high-pass and a fade; the two `companion_chirp_mid_*` were evened out in level (a limiter on `_01`).

The Plumbless's sounds (act 6) were edited from takes with speed ramps, gain ramps and layers, so that wind-ups rise and blows start
hard: regenerating one from its prompt alone gives only its raw material. `hollow_turn` is one music box note laid three times at
three speeds; `hollow_light` is a falling glide played backwards, `hollow_heavy` the same glide slowed, plus a thump; `poise_pan` is
a chain haul ramped up, then `poise_level`'s clang; `poise_tip` a ratchet ramped up, then `lodehulk_press`'s thump; `poise_whirl` one
whoosh repeated faster and higher; `poise_heave`, `poise_death`, `splicer_tie`, `lacuna_step` and `thudkin_land_*` are layers;
`lodehulk_lift` and `thudkin_windup` are ramped up in pitch and level.

The mini-boss and rare foe sounds hold their beats in one file: `mini_<biome>_swing` starts with the telegraph, a quiet wind-up and the
whoosh about 0.35-0.6 s in; `cantor_wake` falls through the three notes that `cantor_own` climbs; `upstairs_own` stamps at 0.6 s.

Old Fathom's voice is one bass singer's take slowed to about two thirds, which makes it a giant's. The singer didn't keep to one
note, so `one_note` divides the pitch out: `fathom_hum`, `_swell`, `_reach` and `_goes` are the same voice on D, gliding or not. The
blows are one sandbag at several speeds. All of it is low, so it is driven until its overtones carry it on a small speaker.

Old Fathom's theme `boss_fathom` was asked for at 165 s and cut by hand instead of by `process_music.sh`: from 31.05 s of the take, just
before a strong beat, 56 bars and a tail of 2 s, nothing below 25 Hz. Its beats after the loop end fall on those after the loop start.

The Eaves' sounds (act 7) come from fifteen short takes (`parts/eaves_*` in `prompts.json`: a beam's creak, a sheet, a broom, keys, a
stool, castors, pins, a drawer, a bird, buttons, steps, a sigh, a quiet loft; 346 credits with one retake), sounds the game had, and
synthesis: tin, iron bells, clockwork, dust and the toy piano are made of numbers. Wind-ups rise by a ramp in level and pitch, or by
ticks that come closer together, until the moment of the blow. `WHEN` in `build_eaves.py`, and `when` in the manifest, say what
moment each file is for and at which second its blow falls. `keeper_unveil` plays four notes on the toy piano,
`keeper_death` ends on a D. `ambience_eaves_loop` is a ring from the start: made-up air under a take of a quiet loft, without
its rumble, and creaks far off. `boss_caretaker` was generated (62 s for 939 credits, about 15 a second); its loop is 56 bars.
`exploration_eaves` is one of three takes of 72 s (3,273 credits), chosen by measurement: in C major as asked (another had turned to A minor), at
76 beats a minute by its onsets, with an even level; 18 of its bars are the loop.

Auth: the scripts send no API key. In the Claude Code cloud environment the network proxy injects it.
Elsewhere the caller must supply an `xi-api-key` header — set `ELEVENLABS_API_KEY` and the scripts send it.
Never commit a key.

Licensing: all audio here except the playable instruments (our own synthesis) was generated with ElevenLabs on a paid plan (Starter, later Pro), which grants commercial-use rights per ElevenLabs' terms at generation time. Prompts name no existing game, soundtrack or artist.
Generation is non-deterministic: rerunning a name produces a new take, not the same file.
