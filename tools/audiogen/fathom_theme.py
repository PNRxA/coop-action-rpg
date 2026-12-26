#!/usr/bin/env python3
"""Old Fathom's theme, `godot/assets/audio/music/boss_fathom.ogg`: composed and played in code, no
service involved.

Usage: fathom_theme.py [--stems DIR]     (--stems also writes each group by itself, to measure it)

A slow lullaby in D minor, in three, 76 beats a minute, 40 bars: the tune low in the horns over a
drone and a lute (8 bars), again with the glowbars and a choir (8), a warmer middle in F for the
violins over a walking bass (8), then the tune with everybody (16), thinning out over the last bars.

Lute, glowbars and frame drum are the game's own samples (instruments.py). Strings, horns, choir and
the big drums are synthesised here: every section is several players, each a little out of tune, out
of time and with a vibrato of their own, on one band-limited saw, through the resonances of its body.
Everything is mixed into a ring as long as the piece, the echo of the room too, so the end runs into
the start by itself; the file is the ring and a bit of its beginning again.

Numpy with fixed seeds: the same samples each time. Needs ffmpeg.
"""
import json, os, re, subprocess, sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import measure as M  # noqa: E402
import render_tune as T  # noqa: E402

SR = M.SR
OUT = os.path.join(M.AUDIO, "music", "boss_fathom.ogg")
MANIFEST = os.path.join(M.AUDIO, "music", "manifest.json")
BPM, BARS = 76, 40
BEAT = 60 / BPM
N = 4177920                              # the ring: 40 bars to within a millisecond, and quick to transform
LOOP_START = 2.5 * BEAT                  # back in under a held chord, no new note for a while
GAME_EARLY = 0.05                        # the game starts its crossfade so long before the loop end
TAIL = 2.5
LUFS = -16.0

NAMES = {"C": 0, "D": 2, "E": 4, "F": 5, "G": 7, "A": 9, "B": 11}


def midi(s):
    """`Bb3`, `C#4` -> MIDI."""
    m = re.fullmatch(r"([A-G])([b#]?)(\d)", s)
    return 12 * (int(m[3]) + 1) + NAMES[m[1]] + {"": 0, "b": -1, "#": 1}[m[2]]


def tune(src):
    """`D4:2 F4 | ...` -> [(beat, beats, midi)]: a bar is three beats, a note one if it says nothing."""
    out = []
    for i, bar in enumerate(src.split("|")):
        at = 3.0 * i
        for w in bar.split():
            n, _, d = w.partition(":")
            d = float(d or 1)
            if n != "r":
                out.append((at, d, midi(n)))
            at += d
        assert abs(at - 3 * (i + 1)) < 1e-6, f"bar {i + 1} has {at - 3 * i} beats: {bar}"
    return out


# --- the piece ------------------------------------------------------------------------------

TUNE_1 = "D4:2 F4 | F4:2 D4 | A4:2 G4 | G4:2 E4 | Bb4:2 A4 | A4:2 F4 | D4 F4 G4 | E4:3"
TUNE_2 = "D4:2 F4 | F4:2 Bb4 | C5:2 A4 | G4:2 C5 | Bb4:2 A4 | A4 G4 F4 | G4:2 E4 | D4:3"
MIDDLE = "A4 C5:2 | G4 C5:2 | F4 A4:2 | F4 Bb4 A4 | A4 C5:2 | E5:2 C5 | D5:2 Bb4 | C#5:3"
# What the violas and cellos sing against the tune.
UNDER_1 = "A3 G3 F3 | D3:2 F3 | C4 A3 C4 | E3:2 G3 | D3 G3 Bb3 | A3:2 D3 | F3 D3 Bb3 | A3:2 C#4"
UNDER_2 = "F3:2 A3 | D4:2 Bb3 | A3 C4 F3 | E3 G3:2 | D4:2 Bb3 | C4:2 A3 | E3 G3 Bb3 | A3:3"
UNDER_M = "F3:3 | E3:3 | D3:2 F3 | D3:3 | F3:2 A3 | G3:3 | Bb3:2 G3 | E3:2 A3"

#        bass, and the chord above it
CHORDS = {
    "Dm": ("D2", "A3 D4 F4"), "Bb": ("Bb1", "Bb3 D4 F4"), "F": ("F2", "A3 C4 F4"), "C": ("C2", "G3 C4 E4"),
    "Gm": ("G2", "Bb3 D4 G4"), "FA": ("A1", "A3 C4 F4"), "A": ("A1", "A3 C#4 E4"),
}
H1 = "Dm Bb F C Gm Dm Bb A".split()
H2 = "Dm Bb F C Gm FA C Dm".split()
HM = "F C Dm Bb F C Gm A".split()
HARMONY = H1 + H2 + HM + H1 + H2


def chord(bar, at=3.0):
    """(bass, three notes above it) at a beat of a bar. In the bar before home the leading note is
    held back for half the bar, unless the tune has it."""
    b, up = CHORDS[HARMONY[bar % BARS]]
    up = [midi(n) for n in up.split()]
    if HARMONY[bar] == "A" and at < 1.5 and bar != 23:
        up[1] = midi("D4")
    return midi(b), up


def moved(notes, bars, up=0):
    return [(b + 3 * bars, d, m + up) for b, d, m in notes]


# --- the players ----------------------------------------------------------------------------

class Ring:
    """Stereo, as long as the piece; what goes past the end comes in at the start."""

    def __init__(self):
        self.x = np.zeros((N, 2))

    def add(self, y, beat, gain=1.0, pan=0.0, late=0.0):
        i = int(round((beat * BEAT + late) * SR))
        a = (pan + 1) * np.pi / 4
        k = np.arange(i, i + len(y)) % N
        self.x[k, 0] += y * gain * np.cos(a)
        self.x[k, 1] += y * gain * np.sin(a)


def hz(m):
    return 440 * 2 ** ((m - 69) / 12)


TABLES = {}


def table(f, bright):
    """One period of a bowed string: 1/k partials, the high ones softer the softer it is played."""
    key = (round(12 * np.log2(f)), round(bright / 250))
    if key not in TABLES:
        k = np.arange(1, int(15000 / f) + 1)
        a = np.exp(-k * f / (250 * key[1])) / k
        ph = np.arange(4096) / 4096
        t = (a[:, None] * np.sin(2 * np.pi * k[:, None] * ph)).sum(0)
        TABLES[key] = np.append(t, t[0]) / np.sqrt((t ** 2).mean())
    return TABLES[key]


def envelope(n, attack, release, swell=0.0):
    """Rises, holds (swelling and easing a little), and falls over the last `release` seconds."""
    a, r = min(n // 2, int(attack * SR)), min(n // 2, int(release * SR))
    e = 1 + swell * np.sin(np.linspace(0, np.pi, n))
    e[:a] *= np.sin(np.linspace(0, np.pi / 2, a)) ** 2
    e[n - r:] *= np.cos(np.linspace(0, np.pi / 2, r)) ** 2
    return e


def section(ring, notes, rng, players, level, bright, attack=0.16, release=0.35, centre=0.0, width=0.5,
            cents=7.0, vibrato=0.0035, swell=0.18, late=0.012, bow=0.03):
    """`players` of one kind play each note. level(beat) in 0..1 is how loud, and how bright."""
    seat = np.linspace(-1, 1, players) if players > 1 else np.zeros(1)
    # The hair on the string: a little noise that goes with the bow.
    hair = eq(rng.standard_normal(8 * SR), lambda f: (f / 2500) ** 1.5 / (1 + (f / 5000) ** 3))
    hair /= hair.std()
    for b, d, m in notes:
        loud = level(b)
        if loud <= 0:
            continue
        n = int((d * BEAT + release * 0.8) * SR)
        t = np.arange(n) / SR
        e = envelope(n, attack, release, swell)
        tab = table(hz(m), bright * (0.45 + 0.75 * loud))
        for s in seat:
            f = hz(m) * 2 ** (rng.normal(0, cents) / 1200)
            rate, ph = rng.uniform(4.6, 5.9), rng.uniform(0, 2 * np.pi)
            # The vibrato comes in once the note stands; the pitch wanders a little as well.
            depth = vibrato * rng.uniform(0.7, 1.3) * np.clip((t - 0.15) / 0.35, 0, 1)
            bend = depth * np.sin(2 * np.pi * rate * t + ph) + 0.0012 * np.sin(2 * np.pi * rng.uniform(0.3, 0.8) * t + ph)
            p = (rng.uniform() + np.cumsum(f * (1 + bend)) / SR) % 1 * 4096
            i = p.astype(int)
            y = tab[i] * (1 - p + i) + tab[i + 1] * (p - i)
            y = (y + bow * np.take(hair, np.arange(n) + rng.integers(len(hair)), mode="wrap")) * e
            ring.add(y, b, loud / np.sqrt(players) * rng.uniform(0.85, 1.15), np.clip(centre + s * width, -1, 1),
                     rng.uniform(0, 2 * late))


def horns(ring, notes, rng, players, level, centre=-0.25, width=0.25, attack=0.09, release=0.3, hard=1.0):
    """Partials that open and close with the breath: soft is nearly a sine, loud is brass."""
    for b, d, m in notes:
        loud = level(b)
        if loud <= 0:
            continue
        n = int((d * BEAT + release * 0.7) * SR)
        t = np.arange(n) / SR
        e = envelope(n, attack, release, 0.15)
        for s in np.linspace(-1, 1, players) if players > 1 else (0,):
            f = hz(m) * 2 ** (rng.normal(0, 4) / 1200)
            # The lip finds the note from a little below.
            ph = np.cumsum(f * (1 - 0.012 * np.exp(-t / 0.035) + 0.0016 * np.sin(2 * np.pi * rng.uniform(4, 5) * t)
                                * np.clip(t - 0.3, 0, 1))) / SR + rng.uniform()
            open_ = (130 + 720 * hard * loud) * (0.25 + 0.75 * e) * (1 + 0.5 * np.exp(-t / 0.09))
            y = sum(k ** 0.1 * np.exp(-(k - 1) * f / open_) * np.sin(2 * np.pi * k * ph) for k in range(1, 17) if k * f < 9000)
            ring.add(y * e, b, loud / np.sqrt(players), centre + s * width, rng.uniform(0, 0.02))


def boom(rng, f=52.0, s=1.6, hard=0.5):
    """A big skin: the pitch drops as it settles; a soft beater, some skin noise. Its second and
    third modes are what a small speaker plays."""
    t = np.arange(int(s * SR)) / SR
    ph = np.cumsum(f * (1 + 0.35 * np.exp(-t / 0.045))) / SR
    y = sum(a * np.sin(2 * np.pi * r * ph) * np.exp(-t * q) for r, a, q in
            ((1, 1, 3.2), (1.59, 0.55, 5.5), (2.14, 0.42, 7.5), (2.65, 0.3, 9), (3.6, 0.2 * hard, 13), (5.1, 0.16 * hard, 18)))
    noise = eq(rng.standard_normal(len(t)), lambda f: 1 / (1 + (f / 900) ** 2) * (f > 90))
    y += (0.2 + 0.7 * hard) * noise / np.abs(noise).max() * np.exp(-t / 0.028)
    y *= np.clip(t / 0.003, 0, 1)
    return y * np.clip((s - t) / 0.2, 0, 1)


def eq(x, gain):
    """Gain by frequency; in a ring no edge is seen."""
    f = np.fft.rfftfreq(len(x), 1 / SR)
    g = gain(np.maximum(f, 1.0))
    return np.fft.irfft(np.fft.rfft(x, axis=0) * (g[:, None] if x.ndim > 1 else g), len(x), axis=0)


def body(*peaks, low=40, high=6000, slope=2):
    """Resonances (Hz, dB, width as a share) between a low and a high cut."""
    def g(f):
        d = sum(p * np.exp(-0.5 * (np.log(f / c) / w) ** 2) for c, p, w in peaks)
        return 10 ** (d / 20) / np.sqrt(1 + (low / f) ** 4) / np.sqrt(1 + (f / high) ** (2 * slope))
    return g


def room(x, rng, seconds=2.6):
    """A great open place: a dense tail, longer in the lows, different on either side."""
    n = int(3.6 * SR)
    t = np.arange(n) / SR
    out = np.zeros_like(x)
    f = np.fft.rfftfreq(N, 1 / SR)
    for c in (0, 1):
        h = np.zeros(N)
        for lo, hi, share in ((0, 250, 1.1), (250, 1200, 1.0), (1200, 4000, 0.7), (4000, 9000, 0.4)):
            w = eq(rng.standard_normal(n), lambda f: (f >= lo) & (f < hi))
            h[:n] += w * 10 ** (-3 * t / (seconds * share))
        h[:n] *= np.clip(t / 0.03, 0, 1)            # it builds up
        h = np.roll(h / np.sqrt((h ** 2).sum()), int(0.022 * SR))
        wet = 0.75 * x[:, c] + 0.25 * x[:, 1 - c]
        out[:, c] = np.fft.irfft(np.fft.rfft(wet) * np.fft.rfft(h) / np.sqrt(1 + (120 / np.maximum(f, 1)) ** 4), N)
    return out


def steps(*points):
    """Loudness over the piece: (bar, level) joined by lines."""
    bars, lv = zip(*points)
    return lambda beat: float(np.interp(beat / 3, bars, lv))


def play():
    """{name: (dry ring, share sent to the room)}"""
    g = {}

    def group(name, wet):
        g[name] = (Ring(), wet)
        return g[name][0], np.random.default_rng(sum(map(ord, name)))

    low = [(b + 3 * 8 * i, d, m - 12) for i, src in ((0, TUNE_1), (1, TUNE_2), (3, TUNE_1), (4, TUNE_2)) for b, d, m in tune(src)]
    high = moved(tune(MIDDLE), 16) + moved(tune(TUNE_1), 24) + moved(tune(TUNE_2), 32)
    under = moved(tune(UNDER_2), 8) + moved(tune(UNDER_M), 16) + moved(tune(UNDER_1), 24) + moved(tune(UNDER_2), 32)

    # The tune: two horns, four when everybody plays.
    r, rng = group("horns", 0.42)
    horns(r, low, rng, 3, steps((0, .72), (8, .74), (15, .7), (24, .95), (36, 1), (38, .8), (40, .72)))
    # The giant's own horn, a fifth from far below, where a part begins.
    call = [(b + 3 * at, d, m) for at in (0, 8, 16, 24, 32) for b, d, m in tune("D2:3 | r r r | A2:3 | A2:3")
            if at != 16] + [(48, 3, midi("F2")), (51, 3, midi("C2"))]
    horns(r, [n for n in call if n[0] % 24 < 3 or n[0] >= 48 and n[0] < 54], rng, 2, lambda b: 0.55, 0.15, 0.2, 0.35, 0.9, 1.3)

    # The drone and the bass line: basses, and cellos an octave up, which small speakers can play.
    r, rng = group("low strings", 0.3)
    bass, lv = [], steps((0, .62), (8, .66), (16, .72), (24, .85), (36, .9), (38.5, .66), (40, .62))
    for bar in range(BARS):
        b, _ = chord(bar)
        bass.append((3 * bar, 3, b))
    section(r, bass, rng, 4, lv, 900, 0.22, 0.5, 0.15, 0.2, 5, 0.002)
    section(r, [(b, d, m + 12) for b, d, m in bass], rng, 6, lambda b: 0.8 * lv(b), 1500, 0.2, 0.5, 0.35, 0.3, 6)
    section(r, [(24 * i, 24, midi("D3")) for i in (0, 1)] + [(24 * i, 24, midi("A2")) for i in (0, 1)], rng, 3,
            lambda b: 0.34, 1200, 0.8, 1.2, 0.2, 0.4)

    # Violas and second violins hold the chords; the leading note comes late in the bar before home.
    r, rng = group("pad", 0.45)
    held = []
    for bar in range(BARS):
        for early, m in zip(chord(bar, 0)[1], chord(bar)[1]):
            held += [(3 * bar, 3, m)] if early == m else [(3 * bar, 1.5, early), (3 * bar + 1.5, 1.5, m)]
    section(r, held, rng, 5, steps((0, .3), (6, .36), (8, .4), (16, .42), (24, .5), (36, .52), (38, .4), (40, .3)),
            2600, 0.35, 0.6, 0.0, 0.8, 8)
    section(r, under, rng, 6, steps((8, .34), (16, .5), (24, .68), (36, .68), (39, .45), (40, 0)), 3000, 0.14, 0.35, 0.45, 0.3)

    # The violins: the middle, then the tune over the horns.
    r, rng = group("violins", 0.42)
    lv = steps((16, .62), (22, .82), (24, .8), (36, .9), (38, .62), (40, .42))
    section(r, high, rng, 9, lv, 4600, 0.13, 0.35, -0.4, 0.45, 7, 0.0045)
    section(r, [n for n in moved(tune(TUNE_1), 24, 12) + moved(tune(TUNE_2), 32, 12) if n[0] < 114], rng, 7,
            steps((24, .3), (32, .48), (36, .5), (38, .3)), 4600, 0.15, 0.4, -0.35, 0.5, 7, 0.0045)

    # What makes it busier: the lower strings bounce in eighths, later the violas in sixteenths.
    r, rng = group("bounce", 0.25)
    walk, run = [], []
    for bar in range(16, 38):
        b, up = chord(bar)
        b += 12 if b < midi("C2") else 0
        third = min(m for m in up if (m - b) % 12 in (3, 4)) - 12
        walk += [(3 * bar + i / 2, 0.3, m) for i, m in enumerate((b, b + 7, b + 12, third + (12 if third < b + 12 else 0), b + 12, b + 7))]
        if bar >= 24:
            for i in range(12):
                a, c, e = chord(bar, i / 4)[1]
                run.append((3 * bar + i / 4, 0.2, (a, c, e, c)[i % 4]))
    accent = lambda b: 1.0 if b % 3 == 0 else 0.8 if b % 1 == 0 else 0.62  # noqa: E731
    grow = steps((16, .5), (24, .72), (36, .8), (38, .45))
    section(r, walk, rng, 5, lambda b: grow(b) * accent(b), 3400, 0.012, 0.12, 0.35, 0.3, 6, 0, 0, 0.006, 0.09)
    section(r, run, rng, 4, lambda b: 0.5 * steps((24, .4), (32, .75), (36, .8), (38, .3))(b) * accent(b), 4200, 0.01, 0.08,
            -0.1, 0.5, 6, 0, 0, 0.006, 0.09)

    # A choir that only says "oo".
    r, rng = group("choir", 0.6)
    sung = [(b, d, m) for b, d, m in held if 24 <= b < 48 or b >= 72] + [(b, d, m) for b, d, m in moved(tune(TUNE_2), 32) if b < 114]
    section(r, sung, rng, 6, steps((8, .3), (15, .4), (16, 0), (23.9, 0), (24, .42), (32, .55), (36, .6), (39, .3), (40, .1)), 2600, 0.3, 0.6,
            0, 0.9, 11, 0.006, bow=0.06)

    kit = T.Kit()
    # The lute rocks the cradle.
    r, rng = group("lute", 0.3)
    for bar in range(BARS):
        b, up = chord(bar)
        b += 12 if b < midi("C3") else 0
        b += 12 if b < midi("C3") else 0
        a, _, e = up
        early, c = chord(bar, 0)[1][1], up[1]
        full = 0.8 if bar < 8 else 0.9 if bar < 38 else 0.75
        for i, m in enumerate((b, a, early, e, c, a)):
            if bar < 4 and i in (1, 5):
                continue
            r.add(kit.note("lute", m, 1), 3 * bar + i / 2, full * (1.0 if i == 0 else 0.62) * rng.uniform(0.9, 1.1), -0.3,
                  rng.uniform(0, 0.012))
    # The little houses in its beard: glowbars an octave up, first the tune, then only its first notes.
    r, rng = group("bars", 0.45)
    for b, d, m in moved(tune(TUNE_2), 8) + moved(tune(MIDDLE), 16) + moved(tune(TUNE_1), 24) + moved(tune(TUNE_2), 32):
        r.add(kit.note("bars", m + 12, d * BEAT), b, 0.75 if b < 48 or b >= 72 else 0.5, 0.35, rng.uniform(0, 0.012))
        if b < 48 and d == 2:                        # an echo in the gap
            r.add(kit.note("bars", m + 24, 0.5), b + 1.5, 0.22, 0.55)
    for bar in (2, 3, 6, 7, 39):                     # a few drops before
        r.add(kit.note("bars", chord(bar)[1][2] + 12, 1), 3 * bar + 2, 0.4, 0.4)

    # Hands coming down.
    r, rng = group("drums", 0.38)
    for bar in range(BARS):
        hits = [(0, 0.75)] if bar % 2 == 0 else []
        if bar >= 8:
            hits = [(0, 0.8), (2, 0.35)] if bar % 2 == 0 else [(0, 0.6)]
        if bar >= 16:
            hits = [(0, 0.9), (1.5, 0.35), (2, 0.5)]
        if bar >= 24:
            hits = [(0, 1.0), (1, 0.35), (1.5, 0.55), (2.5, 0.5)] + ([(2, 0.4), (2.75, 0.45)] if bar % 4 == 3 else [])
        if bar >= 38:
            hits = [(0, 0.75)]
        for at, v in hits:
            # Tuned to the bass, so that the two don't beat against each other.
            f = hz(chord(bar)[0])
            r.add(boom(rng, f if f < 80 else f / 2 if at == 0 else f, 1.6 if at == 0 else 0.9, v), 3 * bar + at, v, 0.0 if at == 0 else 0.25)
        if 16 <= bar < 38:                           # the frame drum keeps the beat between them
            for i in range(6):
                k = 0 if i == 0 else 2 if i % 2 else 1
                r.add(kit.note("drum", k, 0), 3 * bar + i / 2, (0.8 if bar >= 24 else 0.55) * (0.7 if i % 2 else 1), -0.2, rng.uniform(0, 0.008))
    # The rigging: a rope's rustle on the off beats, once it is under way.
    drums = r, rng
    r, rng = group("rustle", 0.3)
    for bar in range(8, 38):
        for i, v in enumerate((0, .5, .75, .5, 1, .6) if bar >= 16 else (0, 0, .7, 0, 1, 0)):
            if v:
                n = int(0.16 * SR)
                t = np.arange(n) / SR
                w = eq(rng.standard_normal(n), lambda f: (f / 4500) ** 2 / (1 + (f / 7500) ** 4))
                w *= np.clip(t / 0.02, 0, 1) * np.exp(-t / 0.035)
                r.add(w / np.abs(w).max(), 3 * bar + i / 2, v * (1 if bar >= 24 else .6) * rng.uniform(.8, 1.1), 0.4 if i % 2 else 0.2,
                      rng.uniform(0, 0.01))
    # Wind that swells into the next part.
    r, rng = drums
    for bar, v in ((8, 0.5), (16, 0.8), (24, 1.0), (32, 0.8)):
        s = 6 * BEAT
        t = np.arange(int(s * SR)) / SR
        w = eq(rng.standard_normal(len(t)), lambda f: (f / 700) / (1 + (f / 1400) ** 3))
        r.add(w / w.std() * (t / s) ** 3 * np.clip((s - t) / 0.06, 0, 1), 3 * bar - 6, 0.16 * v)
    return g


BODIES = {
    "horns": body((330, 3, .4), low=60, high=2600),
    "low strings": body((110, 3, .3), (230, 3, .3), (420, 3, .3), (800, -3, .4), low=48, high=4000),
    "pad": body((240, 2, .3), (450, 3, .3), (1100, 2, .4), low=150, high=7000, slope=1),
    "violins": body((290, 2, .2), (480, 3, .25), (750, -3, .3), (1200, 2, .3), (2800, 4, .35), low=190, high=9000, slope=1),
    "bounce": body((230, 3, .3), (450, 4, .3), (1300, 2, .5), low=70, high=7500, slope=1),
    "choir": body((330, 9, .35), (850, 5, .25), (1700, -8, .3), (2700, 1, .2), low=170, high=3400),
    "lute": body((4500, 5, .5), low=70, high=12000),
    "bars": body(low=200, high=9000),
    "drums": body((300, 2, .5), low=36, high=9000),
    "rustle": body(low=1500, high=12000),
}
# How loud each group is (dB, RMS over the bars it plays in), against the horns.
LEVEL = {"horns": -1.5, "low strings": -1.0, "pad": -7.0, "violins": -3.0, "bounce": -3.5, "choir": -8, "lute": -6.5,
         "bars": -8.5, "drums": -2, "rustle": -7}


def master(x):
    """Rounds off the peaks, then to the loudness of the other tracks."""
    x = eq(x, lambda f: 10 ** (0.15 * np.clip(np.log2(f / 2000), 0, 1.7)))
    x = x / np.sqrt((x ** 2).mean()) * 10 ** (-19 / 20)
    x = np.tanh(x * 1.15) / 1.15
    return x


def write(path, x, gain=1.0):
    subprocess.run(["ffmpeg", "-y", "-v", "error", "-f", "f32le", "-ar", str(SR), "-ac", "2", "-i", "-", "-c:a", "libvorbis",
                    "-q:a", "6", path], input=np.asarray(x * gain, "<f4").tobytes(), check=True)


def main(argv):
    stems = argv[1] if argv[:1] == ["--stems"] else None
    if stems:
        os.makedirs(stems, exist_ok=True)
    mix = np.zeros((N, 2))
    rng = np.random.default_rng(1)
    for name, (ring, wet) in play().items():
        x = eq(ring.x, BODIES[name])
        e = (x ** 2).mean(1)
        x *= 10 ** (LEVEL[name] / 20) * 0.1 / np.sqrt(e[e > e.max() * 1e-5].mean())
        x = x + wet * room(x, rng) * 1.1
        mix += x
        if stems:
            write(os.path.join(stems, name.replace(" ", "_") + ".ogg"), x)
        print(f"{name}: {10 * np.log10((x ** 2).mean()):.1f} dB")
    x = master(mix)
    tail = int(TAIL * SR) + int(LOOP_START * SR)
    x = np.concatenate([x, x[:tail]])
    fade = int(1.2 * SR)
    x[-fade:] *= np.linspace(1, 0, fade)[:, None] ** 1.5
    write(OUT, x)
    # Loudness as measured, then once more at the right gain.
    write(OUT, x, 10 ** ((LUFS - M.lufs(OUT)) / 20))
    seconds = len(x) / SR
    man = json.load(open(MANIFEST))
    row = {
        "name": "boss_fathom", "path": "res://assets/audio/music/boss_fathom.ogg",
        "format": "ogg vorbis stereo 44.1kHz, -16 LUFS", "duration_s": round(seconds, 2),
        "use": "Old Fathom's fight at the Lowest Landing (loop)",
        "made_by": "tools/audiogen/fathom_theme.py: composed and synthesised in code, with the game's own instrument samples; no service involved",
        "suggested_loop_end_s": round(LOOP_START + N / SR + GAME_EARLY, 3),
        "loop_start_s": round(LOOP_START, 3),
        "loop_note": "One whole round of 40 bars at 76 beats a minute, so the crossfade lays equal bars on each other. Measured, not listened to.",
    }
    man["tracks"] = [t for t in man["tracks"] if t["name"] != row["name"]] + [row]
    with open(MANIFEST, "w") as f:
        f.write(json.dumps(man, indent=1, ensure_ascii=False))
    print(f"{OUT}: {seconds:.1f} s, {os.path.getsize(OUT) // 1000} kB, {M.lufs(OUT):.1f} LUFS, peak {M.db(np.abs(M.decode(OUT, 2)).max()):.1f} dBFS")


if __name__ == "__main__":
    main(sys.argv[1:])
