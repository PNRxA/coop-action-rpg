#!/usr/bin/env python3
"""The Eaves' exploration theme, `godot/assets/audio/music/exploration_eaves.ogg`: composed and played
in code, no service involved.

Usage: eaves_theme.py [--stems DIR]     (--stems also writes each group by itself, to measure it)

D major, in four, 70 beats a minute, 28 bars: a toy piano alone with its left hand (8 bars), again
with a bowed saw under it and the one chord of G minor (8), the saw sings and the toy piano answers
(8), and four bars that thin out, in which a clock ticks and stops.

Toy piano, saw, cloth and clock are synthesised here; the strings behind them, the ring everything is
mixed into (so that the end runs into the start) and the room are fathom_theme.py's.

Numpy with fixed seeds: the same samples each time. Needs ffmpeg.
"""
import json, os, sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import fathom_theme as F  # noqa: E402
import measure as M  # noqa: E402
from fathom_theme import body, envelope, eq, hz, midi  # noqa: E402

SR = M.SR
OUT = os.path.join(M.AUDIO, "music", "exploration_eaves.ogg")
MANIFEST = os.path.join(M.AUDIO, "music", "manifest.json")
BPM, BARS = 70, 28
BEAT = 60 / BPM
N = 4233600                              # the ring: 28 bars, exactly
LOOP_START = 6.3 * BEAT                  # back in under a held note
TAIL = 2.5
LUFS = -16.0


# --- the players ----------------------------------------------------------------------------

def toy(m, s=2.2, hard=0.6, rng=None):
    """A toy piano: a plastic hammer on a steel rod. The rod's second mode is far up and soon gone;
    two rods are never quite alike, so the note beats a little."""
    rng = rng or np.random.default_rng(int(m))
    f = hz(m)
    t = np.arange(int(s * SR)) / SR
    ring = 1.9 * (440 / f) ** 0.45                        # seconds to fall by 60 dB
    x = np.zeros(len(t))
    for ratio, a, d in ((1, 1, 1), (1.0022, 0.35, 0.9), (2.003, 0.2, 0.55), (3.01, 0.1, 0.4),
                        (6.27, 0.34 * hard, 0.16), (9.4, 0.1 * hard, 0.09), (17.55, 0.08 * hard, 0.05)):
        if f * ratio < 15000:
            x += a * np.sin(2 * np.pi * f * ratio * t + rng.uniform(0, 0.6)) * 10 ** (-3 * t / (ring * d))
    knock = eq(rng.standard_normal(len(t)), lambda f: np.exp(-0.5 * (np.log2(f / 900) / 0.8) ** 2))
    x += 0.22 * hard * knock / np.abs(knock).max() * np.exp(-t / 0.006)
    x *= np.clip(t / 0.0012, 0, 1) * np.clip((s - t) / 0.15, 0, 1)
    return x / np.abs(x).max()


def smooth(y, w):
    """y averaged over the window w, its ends held."""
    p, size = len(w) // 2, len(y) + 2 * len(w)
    z = np.fft.irfft(np.fft.rfft(np.pad(y, len(w), "edge")) * np.fft.rfft(w / w.sum(), size), size)
    return z[len(w) + p:len(w) + p + len(y)]


def saw(notes, seconds, rng, vibrato=0.011, glide=0.11):
    """A bowed saw, one voice: nearly a sine, gliding from note to note, with a slow wide shake
    that comes in once a note stands. notes: [(start s, length s, midi, level)]."""
    n = int(seconds * SR)
    t = np.arange(n) / SR
    pitch, level, shake = np.full(n, float(notes[0][2])), np.zeros(n), np.zeros(n)
    for a, d, m, v in notes:
        i, j = int(a * SR), min(n, int((a + d) * SR))
        pitch[i:] = m
        level[i:j] = v
        shake[i:j] = np.clip((t[i:j] - a - 0.25) / 0.6, 0, 1)
    k = np.hanning(int(2 * glide * SR))
    pitch = smooth(pitch, k)
    level = smooth(level, np.hanning(int(0.3 * SR)))
    wob = np.sin(2 * np.pi * np.cumsum(5.1 + 0.5 * np.sin(2 * np.pi * 0.13 * t)) / SR)
    f = hz(pitch) * (1 + vibrato * shake * wob)
    ph = 2 * np.pi * np.cumsum(f) / SR
    y = np.sin(ph) + 0.09 * np.sin(2 * ph + 0.4) + 0.045 * np.sin(3 * ph) + 0.02 * np.sin(5 * ph)
    y *= 1 + 0.12 * shake * np.roll(wob, SR // 40)
    hair = eq(rng.standard_normal(n), lambda f: (f / 3000) ** 1.2 / (1 + (f / 5200) ** 3))
    return (y + 0.02 * hair / hair.std()) * level


def brush(rng, s=0.42, bright=3200):
    """A cloth drawn over a board: noise that swells and goes."""
    t = np.linspace(0, 1, int(s * SR))
    x = eq(rng.standard_normal(len(t)), lambda f: (f / bright) ** 1.5 / (1 + (f / bright) ** 3.4))
    x *= np.sin(np.pi * t ** 0.6) ** 2 * (1 + 0.25 * np.sin(2 * np.pi * 9 * t + rng.uniform(0, 6)))
    return x / np.abs(x).max()


def tick(low=False):
    """One beat of a wooden clock."""
    rng = np.random.default_rng(5 + low)
    t = np.arange(int(0.16 * SR)) / SR
    f = 1150 if low else 1530
    x = sum(a * np.sin(2 * np.pi * f * r * t) * np.exp(-t / d) for r, a, d in
            ((1, 1, 0.012), (0.41, 0.7, 0.022), (2.3, 0.5, 0.005), (3.9, 0.25, 0.003)))
    c = rng.standard_normal(len(t)) * np.exp(-t / 0.0016)
    x = (x + 0.5 * c / np.abs(c).max()) * np.clip(t / 0.0004, 0, 1)
    return x / np.abs(x).max()


# --- the piece ------------------------------------------------------------------------------

def tune(src, bar0=0):
    """`D5 F#5:.5 r:2 | ...` -> [(beat, beats, midi)]: a bar is four beats, a note one if it says nothing."""
    out = []
    for i, bar in enumerate(src.split("|")):
        at = 4.0 * (bar0 + i)
        for w in bar.split():
            n, _, d = w.partition(":")
            d = float(d or 1)
            if n != "r":
                out.append((at, d, midi(n)))
            at += d
        assert abs(at - 4 * (bar0 + i + 1)) < 1e-6, f"bar {bar0 + i + 1}: {bar}"
    return out


TUNE_1 = ("D5 F#5:.5 E5:.5 A5:2 | F#5:1.5 E5:.5 D5:2 | B4 D5 G5 F#5 | E5:3 r |"
          "D5 F#5:.5 E5:.5 A5:2 | B5:1.5 A5:.5 F#5:2 | G5 F#5:.5 E5:.5 D5 B4 | C#5 E5:2 r")
TUNE_2 = ("D5 F#5:.5 E5:.5 A5:2 | C#6:1.5 A5:.5 F#5:2 | B5 A5:.5 G5:.5 D5:2 | Bb5 A5:.5 G5:.5 D5:2 |"
          "F#5 A5 D5:2 | F#5 E5:.5 D5:.5 B4:2 | G5 F#5:.5 E5:.5 E5 C#5 | D5:3 r")
# The saw: long notes under the second round, then its own song.
UNDER = "F#4:4 | A4:4 | B4:4 | Bb4:4 | A4:4 | F#4:4 | G4:2 A4:2 | F#4:4"
SONG = "D5:3 C#5 | B4:3 D5 | A4:2 F#5:2 | E5:4 | F#5:3 E5 | D5:2 G5:2 | G5 F#5 E5 B4 | D5:2 C#5:2"
HOME = "B4:2 D5:2 | Bb4:2 D5:2 | A4:4 | r:4"
# What the toy piano says while the saw sings.
ANSWER = ("r:3 F#5:.5 B5:.5 | r:3 G5:.5 B5:.5 | r:3 A5:.5 D6:.5 | r:2 C#6 A5 | r:3 D6:.5 B5:.5 | r:3 B5:.5 D6:.5 |"
          "r:4 | r:2 E5 A5")
LAST = "r:2 G5 B5 | r:2 G5 Bb5 | D5 F#5:.5 E5:.5 A5:2 | E5:2 r:2"

#          bass, the left hand (low to high) and what the strings hold
CHORDS = {
    "D": ("D3", "A3 D4 F#4", "D4 F#4 A4"), "Bm": ("B2", "F#3 B3 D4", "D4 F#4 B4"), "G": ("G2", "D3 G3 B3", "D4 G4 B4"),
    "A": ("A2", "E3 A3 C#4", "C#4 E4 A4"), "As": ("A2", "E3 A3 D4", "D4 E4 A4"), "Em": ("E3", "G3 B3 E4", "E4 G4 B4"),
    "F#m": ("F#2", "F#3 A3 C#4", "C#4 F#4 A4"), "Gm": ("G2", "D3 G3 Bb3", "D4 G4 Bb4"), "DA": ("A2", "A3 D4 F#4", "D4 F#4 A4"),
    "A/C#": ("C#3", "E3 A3 C#4", "C#4 E4 A4"),
}
# One or two chords a bar.
HARMONY = [c.split() for c in ("D|Bm|G|As A|D|Bm|Em|A|" "D|F#m|G|Gm|DA|Bm|Em A|D|"
                               "Bm|G|D|A/C#|Bm|G|Em|As A|" "G|Gm|D|As A").split("|")]


def chord(bar, beat=0.0):
    c = HARMONY[bar % BARS]
    b, left, held = CHORDS[c[int(beat // 2) if len(c) > 1 else 0]]
    return midi(b), [midi(x) for x in left.split()], [midi(x) for x in held.split()]


def steps(*points):
    """Loudness over the piece: (bar, level) joined by lines."""
    bars, lv = zip(*points)
    return lambda beat: float(np.interp(beat / 4, bars, lv))


def play():
    """{name: (dry ring, share sent to the room)}"""
    # The ring, the bow and the room are Old Fathom's, on this piece's clock.
    F.N, F.BEAT, F.BARS = N, BEAT, BARS
    g = {}

    def group(name, wet):
        g[name] = (F.Ring(), wet)
        return g[name][0], np.random.default_rng(sum(map(ord, name)))

    # The right hand; not a machine, so nothing is quite on the beat.
    r, rng = group("toy tune", 0.42)
    lv = steps((0, .8), (7, .78), (8, .9), (15, .8), (16, .5), (23, .5), (24, .5), (26, .72), (28, .8))
    for b, d, m in tune(TUNE_1) + tune(TUNE_2, 8) + tune(ANSWER, 16) + tune(LAST, 24):
        v = lv(b) * (1.0 if b % 2 == 0 else 0.84) * rng.uniform(0.92, 1.08)
        r.add(toy(m, 2.6, 0.35 + 0.4 * v, rng), b, v, 0.12, rng.uniform(0, 0.016))
        if 32 <= b < 64 and b % 4 == 0:                  # an octave over the bar's first note
            r.add(toy(m + 12, 1.8, 0.3, rng), b, 0.2 * v, 0.2, 0.02)
    # The left hand rocks: low, middle, high, middle, in eighths while the tune is on.
    r, rng = group("toy left", 0.4)
    for bar in range(BARS):
        thin = bar < 1 or bar >= 26
        for i in range(8):
            if thin and i % 2 or 16 <= bar < 24 and i in (5, 7) or bar == 27 and i > 4:
                continue
            _, left, _ = chord(bar, i / 2)
            m = left[(0, 1, 2, 1, 0, 2, 1, 2)[i]]
            r.add(toy(m, 2.0, 0.3, rng), 4 * bar + i / 2, (0.62 if i in (0, 4) else 0.42) * rng.uniform(0.9, 1.1),
                  -0.28, rng.uniform(0, 0.018))

    # The saw.
    r, rng = group("saw", 0.6)
    line = [(b, d, m, .34) for b, d, m in tune(UNDER, 8)] + [(b, d, m, .85 if b < 92 else .7) for b, d, m in tune(SONG, 16)]
    line += [(b, d, m, .5) for b, d, m in tune(HOME, 24)]
    first = 32
    # Notes that follow each other are one bow: it only eases before the next.
    y = saw([((b - first) * BEAT + 0.35, d * BEAT - 0.05, m, v) for b, d, m, v in line], (112 - first) * BEAT, rng)
    r.add(y, first, 1.0, -0.12, -0.35)

    # Strings, far behind; they breathe in and out over each chord. And a cello on the bass note.
    r, rng = group("strings", 0.6)
    held, bass = [], []
    for bar in range(BARS):
        for k in range(len(HARMONY[bar])):
            d = 4 / len(HARMONY[bar])
            b, _, up = chord(bar, 2.0 * k)
            held += [(4 * bar + k * d, d, m) for m in up]
            if k == 0:
                bass.append((4 * bar, 4, b))
    F.section(r, held, rng, 5, steps((0, .36), (8, .44), (16, .6), (23, .6), (26, .42), (28, .36)), 2200, 0.5, 0.9, 0, 0.85, 8, swell=0.3)
    r, rng = group("cello", 0.35)
    F.section(r, bass, rng, 3, steps((0, .5), (8, .62), (16, .75), (24, .6), (28, .5)), 1200, 0.3, 0.7, 0.2, 0.25, 5)

    # Somebody dusts: a stroke on the second beat and the fourth, a shorter one back.
    r, rng = group("cloth", 0.25)
    for bar in range(1, 26):
        for at, v, s in ((1, 0.8, .46), (2.5, 0.35, .26), (3, 1.0, .5)) if bar >= 8 else ((1, .7, .5), (3, .8, .5)):
            r.add(brush(rng, s, 3000 if at != 2.5 else 4200), 4 * bar + at - 0.12, v * rng.uniform(.85, 1.1), 0.45 if at == 3 else 0.2)

    # The clock starts, thinks better of it, and stops: at the end of the first two parts for a
    # moment, in the last bars longer and slower.
    r, rng = group("clock", 0.45)
    ticks = [(4 * 7 + i / 2, 1) for i in range(5)] + [(4 * 15 + i / 2, 1) for i in range(5)]
    at = 4 * 24.0
    for i in range(16):
        ticks.append((at, 1 - 0.035 * i))
        at += 0.5 + 0.022 * max(0, i - 7) ** 1.35
    for i, (b, v) in enumerate(ticks):
        r.add(tick(i % 2), b, v * (1 if i % 2 else 0.8), -0.5)
    return g


BODIES = {
    "toy tune": body((2600, 2, .5), low=180, high=11000, slope=1),
    "toy left": body((700, 2, .5), low=110, high=7000, slope=1),
    "saw": body((900, 2, .5), low=170, high=8000),
    "strings": body((300, 2, .3), (1100, 2, .4), low=170, high=6000, slope=1),
    "cello": body((230, 4, .3), (450, 3, .3), low=60, high=3000),
    "cloth": body(low=900, high=9000, slope=1),
    "clock": body(low=250, high=9000),
}
# How loud each group is (dB, RMS over the time it plays), against the toy piano's tune.
LEVEL = {"toy tune": 0, "toy left": -5.5, "saw": -4.5, "strings": -8.5, "cello": -7, "cloth": -12, "clock": -10}


def main(argv):
    stems = argv[1] if argv[:1] == ["--stems"] else None
    if stems:
        os.makedirs(stems, exist_ok=True)
    groups = play()
    mix = np.zeros((N, 2))
    rng = np.random.default_rng(1)
    for name, (ring, wet) in groups.items():
        x = eq(ring.x, BODIES[name])
        e = np.sort((x[:N // 441 * 441].reshape(-1, 441, 2) ** 2).mean((1, 2)))[::-1]
        x *= 10 ** (LEVEL[name] / 20) * 0.1 / np.sqrt(e[e > e[0] * 1e-3].mean())
        x = x + wet * F.room(x, rng, 2.1) * 0.9
        mix += x
        if stems:
            F.write(os.path.join(stems, name.replace(" ", "_") + ".ogg"), x)
        print(f"{name}: {10 * np.log10((x ** 2).mean()):.1f} dB")
    x = F.master(mix)
    x = np.concatenate([x, x[:int((TAIL + LOOP_START) * SR)]])
    fade = int(1.2 * SR)
    x[-fade:] *= np.linspace(1, 0, fade)[:, None] ** 1.5
    F.write(OUT, x)
    F.write(OUT, x, 10 ** ((LUFS - M.lufs(OUT)) / 20))
    man = json.load(open(MANIFEST))
    row = {
        "name": "exploration_eaves", "path": "res://assets/audio/music/exploration_eaves.ogg",
        "format": "ogg vorbis stereo 44.1kHz, -16 LUFS", "duration_s": round(len(x) / SR, 2),
        "use": "Exploration BGM for the Eaves, the loft over the world (loop)",
        "made_by": "tools/audiogen/eaves_theme.py: composed and synthesised in code; no service involved",
        "suggested_loop_end_s": round(LOOP_START + N / SR + F.GAME_EARLY, 3),
        "loop_start_s": round(LOOP_START, 3),
        "loop_note": "One whole round of 28 bars at 70 beats a minute, so the crossfade lays equal bars on each other. Measured, not listened to.",
    }
    at = [i for i, t in enumerate(man["tracks"]) if t["name"] == row["name"]]
    if at:
        man["tracks"][at[0]] = row
    else:
        man["tracks"].append(row)
    with open(MANIFEST, "w") as f:
        f.write(json.dumps(man, indent=1, ensure_ascii=False))
    print(f"{OUT}: {len(x) / SR:.1f} s, {os.path.getsize(OUT) // 1000} kB, {M.lufs(OUT):.1f} LUFS, "
          f"peak {M.db(np.abs(M.decode(OUT, 2)).max()):.1f} dBFS")


if __name__ == "__main__":
    main(sys.argv[1:])
