# Instruments

Six instruments a player takes out and really plays: every button is a note, and it sounds the moment
it is pressed. Others nearby hear and see it, in time. There are written tunes to collect and play
along with, and one can record tunes and give them away. Nothing in a fight asks for music.

Code: rules `crates/client/src/logic/music/` (engine-free, unit-tested: `scale` buttons and notes,
`beat` the shared clock and beat, `wire` notes over the network, `tunes` the guide, `save`,
`catalog`), play `nodes/game/music.rs`, keys `nodes/music_input.rs`, voices `nodes/music_voices.rs`,
held sprites and notes in the air `nodes/music_fx.rs`, the strip `nodes/music_hud.rs`, the tune book
`nodes/game/music_book.rs`, sheets lying about `nodes/game/music_found.rs`. Data:
`godot/data/tunes.json`, `godot/data/music.json` (where things come from),
`assets/audio/instruments/`, `assets/instruments/`.

## The instruments

| | Sound | From |
| --- | --- | --- |
| Reed Whistle | blown, holds | Odile's quest *Nobody Came Back For It* (after Kindred Flames) |
| Hearth Drum | hand drum, seven strokes | Jory's pack, 160 coins |
| Wicklute | plucked | Jory's pack, 240 coins |
| Moth Fiddle | bowed, holds | Jory's pack, 520 coins |
| Bellowbox | reeds, holds | Nell's quest *A Smaller Bellows* |
| Glowbars | struck, rings | Odile's quest *Three Tunes* |

Each comes with a stand for the lodging (Up: play it). Instruments, sheets and tunes belong to the
character.

## Playing

**N** takes the last instrument out (gamepad: emote wheel, then Y), Esc / Start puts it away. All
keys are the instrument's meanwhile; Enter still opens the chat. Every key is in the table of
Settings -> Controls. The note keys are a set of their own there, so they may share a key with
walking or slashing.

| | Keyboard | Gamepad |
| --- | --- | --- |
| Notes | three rows of seven, an octave a row: Z-M, A-J, Q-U | D-pad down, left, up, right, then A, X, Y, B: eight notes upwards |
| Octave down / up | - (the rows) | hold LT / RT |
| Easy / full scale | 1 | R3 |
| Sharp (full scale) | hold Space | hold RB |
| Shared beat: walking, lively, slow, off | 2 | L3 |
| Tune book | 3 or Tab | LB or Back |
| Record | 4 | in the tune book |

- **One hand**: the [layouts](CONTROLS.md#an-instrument-with-one-hand) for it have the easy scale in three octaves.
- **Easy scale** (default): C D E G A, the five notes of which no two clash, in every octave. The last
  two keys of a row are the first two of the next. **Full scale**: the white notes, and the sharp
  button for the rest. Range: three octaves on both devices.
- Whistle, fiddle and bellows sound as long as the key is held (8 s at most); the rest ring out.
- The drum's keys are seven strokes, its rows soft, plain and strong (LT / RT on a gamepad).
- Not in a fight, a trial, the air, deep water, or while down. A blow (given or taken) puts the
  instrument away.
- The game's own music steps back while somebody near plays.

## Playing together

Nobody can hear another in the same instant over a network. So:

- **Without a beat** others hear every note a **quarter of a second** after it was played, always the
  same, so the rhythm is the player's. Good for playing to somebody.
- **With the shared beat** (one key, for the whole zone) others hear every note **exactly one bar**
  after it was played. It then falls on the same beat of the bar, so a drum pattern, a bass line or a
  tune fits what you play now, for both sides. The pulse (a soft knock, four lamps on the strip) comes
  at the same moment for everyone. Three tempi: 72, 96, 120.
- The written tunes are **rounds at one bar**: two who play the same sheet to the beat sound
  right to both. Who opens a sheet somebody is playing joins in at the same place.

How it works (protocol v21):

- `GameEvent::Music { to, msg }`: `Hold` (what is in the hands), `Notes`, `Beat`, `Tune` (which sheet,
  since which bar) in the sender's zone; `Give` to its `to` alone. The relay routes, nothing else.
- **Notes** go out in batches, at most one per 80 ms: the send time and, per press or release, how many
  milliseconds before it was. About 15 bytes a batch. At most 20 presses a second (40 at once), cut on
  both sides; own notes always sound.
- **Playback** (`wire::Inbox`): played time + the fixed delay, on the sender's clock as first seen in
  the phrase, or on the shared clock with a beat. More than 60 ms too late: left out. A release is never
  left out.
- **The clock**: `ClientMsg::Clock` is answered with the server's time; of the last
  two minutes the quickest question and the quickest answer set it, each for its own way (behind an
  uneven network better than the quickest round trip). It is asked 24 times in the first five
  seconds, then once a second while somebody here has an instrument out. No note is placed by it before the fourth answer (under a second); the first
  five seconds of answers set it at once, later ones move it by 1.5 ms at a time
  at most while notes sound, and what waits to be played moves with it.
- **The beat** is a tempo and when it was set; the newest wins. Beat `k` falls at `k * 60000 / bpm` ms of
  the server's clock, so there is nothing to send per beat, and late joiners have it at once (whoever
  is there tells them, and what they hold).
- **Newcomers**: what somebody holds is said once, not with every note, so what we were told is cleared only
  with our own `SetZone` (`music_new_zone`, `logic/music/band.rs`), never later: the answers may be read in
  the very next tick. Notes to a beat that come before the clock is known wait for it.
- **No stuck notes**: a note ends with its release, when its player puts the instrument away, leaves,
  drops or is muted, when a menu, the chat, the book or another window takes the keys, and after 8 s
  whatever happens.

## Tunes

Eight short pieces, composed for this game (`tunes.json`; all in the easy scale), found as sheets:

| Tune | Level | From |
| --- | --- | --- |
| Wick Trims the Flame | 1 | *Nobody Came Back For It* |
| Mossgate Step | 1 | Jory's pack, 30 coins |
| Fen's Evening Count | 1 | lies in the Echo Pools |
| Slack Before the Turn | 2 | lies in Lantern Quay |
| Galewell Rope | 2 | lies in the Sighing Stair |
| Bran's Second Hammer | 2 | *A Smaller Bellows* |
| Glimmer Hall, Both Ways | 3 | lies in Glimmer Hall |
| Pell's Last Price | 3 | Jory's pack, 120 coins |

The **guide** shows the notes to come with the key each is on. Without a beat it waits for every note;
with one it runs with the bars and goes round. Any octave counts, and on a drum any stroke. Six notes
in ten and the tune is known *by heart*.

**Own tunes**: recorded up to 40 s, six kept. Play them back for everyone (from the next bar when a beat
is on), or give one to a player in the zone: it waits in their tune book until they keep or drop it.

What playing is good for (small, and never in a fight): 16 notes with a companion out count like
petting it, and share its wait; the first music with another musician each session trains Kinship.

## Courtesy

Settings -> Audio: a volume for *Players' music*, others' instruments on / off, the pulse on / off. The
tune book's *Players* page mutes one player by name (kept in the settings). Muted players send no
tunes either.

## Sound

Every sample is synthesised by `tools/audiogen/instruments.py` (same bytes each time), one every four
semitones, played at the right speed from the nearest. Shipped samples are within 1 cent of equal
temperament (A = 440), checked by `test_measure.py` with the loops, starts and loudness
([tools/audiogen](../tools/audiogen/README.md)).

## Measured

| | |
| --- | --- |
| Key to sound, end to end (a key pressed in the game's window by the window system until the sound card's stream moves; 60 fps, software rendering, 24 presses) | median 33 ms, 22 to 58 for the middle eight in ten |
| of which the game | the sound is asked for inside the key's event; then up to a frame until the event is handled and Godot's mix step and buffer (15 ms asked for) |
| Others hear a note, no beat (wanted 250 ms) | 250 to 268 ms, nine in ten within 5 to 13 ms of the middle |
| Others hear a note, to a beat of 120 (wanted 2000 ms) | 1987 to 2015 ms, nine in ten within 5 to 12 ms |
| The same behind 60 ms and 0 to 80 ms of jitter each way | the same: 1997 to 2015 ms |
| Traffic | about 100 bytes a second for a lively player |

(Two to three clients and the relay on one machine, which gives them one clock to be measured with. The
spread is mostly frames: 17 ms each.)

## Tests

- `cargo test -p coop-client --lib music`: scales, the clock through jitter, beats, batches over a
  jittery network, floods and bad messages, every tune playable and a round, recording, saves.
  `save_compat`: older saves. Relay: `music_stays_in_the_zone_and_the_clock_is_answered`.
- Smoke stages: `music-input` (real keys and gamepad), `music-one-hand` (the four
  layouts for one hand), `music-duet` (two players hear each other in
  time, also through simulated latency and jitter; two late joiners, one with a slow first tick, hear both),
  `music-leave` (dropped with a note held, muted, back again, another instrument, met again after a walk
  through the next zone, a blow), `music-tunes` (a sheet played through, a tune recorded and given).
- Test flags: `--music-give[=lute,drum]`, `--music-bot=lute` with `--music-notes=N`, `--music-beat=1..3`,
  `--music-tune=<id>`, `--music-then=drum`, `--music-hold`, `--music-give-tune`, `--music-wait=SECS`, `--music-quit=SECS`;
  `--music-watch`, `--music-log`, `--music-mute=Name`, `--netsim=ms,jitter`, `--music-sound` (voices also
  play headless). Details: `nodes/game/music_test.rs`.

**Adding an instrument**: a variant at the end of `catalog::Instrument` (its number is saved and sent),
samples in `instruments.py`, a row in the art (`tools/artgen/redraw/instruments_held.py`), a source in
`music.json`. **Adding a tune**: append to `tunes.json` (its place is its number), check it with
`render_tune.py --check`, and give it a source.
