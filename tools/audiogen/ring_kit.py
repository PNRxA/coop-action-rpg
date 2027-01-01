"""What `eaves_theme.py` and `build_eaves.py` play on: a ring as long as the piece (so that the end runs into the
start), strings of several players each, resonances, a room, the last rounding-off. Whoever uses it sets N, BEAT and BARS.
"""
import os, re, subprocess, sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import measure as M  # noqa: E402

SR = M.SR
N, BEAT, BARS = 0, 0.0, 0
GAME_EARLY = 0.05                        # the game starts its crossfade so long before the loop end
NAMES = {"C": 0, "D": 2, "E": 4, "F": 5, "G": 7, "A": 9, "B": 11}


def midi(s):
    """`Bb3`, `C#4` -> MIDI."""
    m = re.fullmatch(r"([A-G])([b#]?)(\d)", s)
    return 12 * (int(m[3]) + 1) + NAMES[m[1]] + {"": 0, "b": -1, "#": 1}[m[2]]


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


def master(x):
    """Rounds off the peaks, then to the loudness of the other tracks."""
    x = eq(x, lambda f: 10 ** (0.15 * np.clip(np.log2(f / 2000), 0, 1.7)))
    x = x / np.sqrt((x ** 2).mean()) * 10 ** (-19 / 20)
    x = np.tanh(x * 1.15) / 1.15
    return x


def write(path, x, gain=1.0):
    subprocess.run(["ffmpeg", "-y", "-v", "error", "-f", "f32le", "-ar", str(SR), "-ac", "2", "-i", "-", "-c:a", "libvorbis",
                    "-q:a", "6", path], input=np.asarray(x * gain, "<f4").tobytes(), check=True)
