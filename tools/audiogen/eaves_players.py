"""The Eaves' own instruments, made of numbers: a toy piano, a bowed saw, a clock. `build_eaves.py` plays them.

Numpy with fixed seeds: the same samples each time.
"""
import os, re, sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import measure as M  # noqa: E402

SR = M.SR
NAMES = {"C": 0, "D": 2, "E": 4, "F": 5, "G": 7, "A": 9, "B": 11}


def midi(s):
    """`Bb3`, `C#4` -> MIDI."""
    m = re.fullmatch(r"([A-G])([b#]?)(\d)", s)
    return 12 * (int(m[3]) + 1) + NAMES[m[1]] + {"": 0, "b": -1, "#": 1}[m[2]]


def hz(m):
    return 440 * 2 ** ((m - 69) / 12)


def eq(x, gain):
    """Gain by frequency; in a ring no edge is seen."""
    f = np.fft.rfftfreq(len(x), 1 / SR)
    g = gain(np.maximum(f, 1.0))
    return np.fft.irfft(np.fft.rfft(x, axis=0) * (g[:, None] if x.ndim > 1 else g), len(x), axis=0)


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
