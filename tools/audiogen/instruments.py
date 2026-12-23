#!/usr/bin/env python3
"""Synthesises every sample of the playable instruments (and the metronome) from nothing.

Usage:
  instruments.py             # rewrite godot/assets/audio/instruments/ (wav files + manifest.json)
  instruments.py --check     # render again in memory and compare with the committed files
  instruments.py --only lute # just this instrument (the manifest is not touched)

Numpy only, fixed seeds. Every pitched voice is a sum of partials placed at exact frequencies and
never above 18 kHz, so tuning is right by construction and nothing aliases:

  lute     damped string modes (pluck position, finger width, stiffness, two polarisations)
           driving a small wooden body (air, top and plate resonances)
  whistle  a few harmonics over breath noise coloured by the pipe, with a chiff
  fiddle   sawtooth partials through viola-like body resonances; the vibrato sweeps the partials
           across the resonances, so the timbre moves with it
  bars     tuned bar modes struck by a soft mallet (finite contact time)
  bellows  two free reeds a slow beat apart in a wooden box
  drum     round membrane modes with a tension glide, skin and finger noise, wood and jingles

`hold` voices end in a loop written as a WAV `smpl` chunk. Everything in the loop (pitch, vibrato,
beating, noise) has a whole number of cycles in it, so it repeats sample for sample.
"""
import json, os, struct, sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import measure as M  # noqa: E402

SR = M.SR
OUT = os.path.join(M.AUDIO, "instruments")
RES = "res://assets/audio/instruments"
TAU = 2 * np.pi
TOP_HZ = 18000.0       # highest partial: still below Nyquist after resampling up 2 semitones
ROOT_STEP = 4          # a sample every 4 semitones, so at most 2 semitones of resampling
SPAN = 36              # last root above the base; reaches base + 38
LOUDNESS = -20.5       # note-on loudness of the lowest note (max 400 ms momentary LUFS)
TILT = -1.5            # LU from the lowest to the highest root (high notes sound nearer)
PEAK_MAX = -3.3
GUARD = 64             # samples after the loop end, for the mixer's interpolation

INSTRUMENTS = {        # key: (kind, base MIDI, release ms)
    "lute": ("ring", 48, 90),
    "whistle": ("hold", 60, 70),
    "fiddle": ("hold", 48, 110),
    "bars": ("ring", 60, 160),
    "bellows": ("hold", 48, 80),
    "drum": ("drum", 0, 0),
    "metronome": ("drum", 0, 0),
}


def hz(midi):
    return 440.0 * 2.0 ** ((midi - 69) / 12.0)


def rng(*key):
    """A fixed random stream per sound (RandomState's streams are frozen across numpy versions)."""
    seed = 2166136261
    for c in "/".join(map(str, key)).encode():
        seed = ((seed ^ c) * 16777619) & 0xFFFFFFFF
    return np.random.RandomState(seed)


def times(dur):
    return np.arange(int(round(dur * SR))) / SR


def smooth(t, a, b):
    """0 before a, 1 after b, a raised cosine between."""
    return 0.5 - 0.5 * np.cos(np.pi * np.clip((t - a) / (b - a), 0.0, 1.0))


def resonances(f, modes, floor=0.0):
    """Complex response at frequencies `f` of parallel resonances [(hz, Q, gain)] plus a floor."""
    f = np.asarray(f, float)
    h = np.full(f.shape, complex(floor))
    for f0, q, g in modes:
        h += g * (1j * f * f0 / q) / (f0 * f0 - f * f + 1j * f * f0 / q)
    return h


def through(x, response):
    """Filters x by a causal response given as a function of frequency."""
    n = 1 << int(np.ceil(np.log2(len(x) + SR)))
    return np.fft.irfft(np.fft.rfft(x, n) * response(np.fft.rfftfreq(n, 1 / SR)), n)[:len(x)]


def band_noise(r, n, shape):
    """Noise with a period of exactly n samples, unit RMS, amplitude spectrum shape(f)."""
    f = np.fft.rfftfreq(n, 1 / SR)
    s = shape(f) * (r.standard_normal(len(f)) + 1j * r.standard_normal(len(f)))
    s[0] = 0
    s[f > TOP_HZ] = 0
    x = np.fft.irfft(s, n)
    return x / np.sqrt((x ** 2).mean())


def bell(f, centre, octaves):
    """A bump on a log-frequency axis."""
    return np.exp(-0.5 * (np.log2(np.maximum(f, 1.0) / centre) / octaves) ** 2)


def fade_end(x, dur):
    n = int(dur * SR)
    x[-n:] *= 0.5 + 0.5 * np.cos(np.pi * np.arange(1, n + 1) / n)
    return x


# --- ring -----------------------------------------------------------------------------------

LUTE_BODY = [(128, 7, 0.45), (246, 8, 0.7), (395, 9, 0.7), (560, 10, 0.65), (830, 9, 0.6),
             (1240, 8, 0.6), (1900, 6, 0.7), (2900, 4, 0.7)]


def lute(midi):
    u = (midi - 48) / SPAN
    r = rng("lute", midi)
    dur = 3.0 - 1.0 * u
    t = times(dur)
    f0 = hz(midi)
    stiff = 3e-5 * 3.0 ** u
    pluck = 0.21 + 0.05 * u + 0.01 * r.uniform(-1, 1)
    force = np.zeros(len(t))
    n = 1
    while True:
        f = f0 * n * np.sqrt((1 + stiff * n * n) / (1 + stiff))
        if f > TOP_HZ or n > 90:
            break
        # Bridge force of a string pulled aside at `pluck` by a finger of some width.
        a = np.sin(np.pi * n * pluck) / n * np.exp(-(f / 6500.0) ** 1.3)
        loss = 0.27 + 0.00048 * f + 1.5e-7 * f * f        # 1 / T60
        for share, k in ((0.62, 1.35), (0.38, 0.62)):     # across the top, along the top
            force += share * a * np.cos(TAU * f * t) * np.exp(-6.908 * loss * k * t)
        n += 1
    # What the body hears is the change of the force when the finger lets go.
    force = force - force[0] * np.exp(-t / 0.004)
    x = through(force, lambda f: resonances(f, LUTE_BODY, 0.0)
                + 0.9 * (1j * f / 1500) / (1 + 1j * f / 1500))
    x /= np.abs(x).max()
    skin = band_noise(r, len(t), lambda f: bell(f, 1700, 0.8)) * np.exp(-t / 0.0035)
    x += 0.09 * skin * smooth(t, -0.0004, 0.0004)
    return fade_end(x, 0.45 * dur), None


BAR_MODES = [(1.0, 1.0, 1.0), (2.756, 0.07, 0.28), (3.984, 0.42, 0.50), (9.21, 0.20, 0.16)]


def bars(midi):
    u = (midi - 60) / SPAN
    r = rng("bars", midi)
    dur = 2.9 - 0.9 * u
    t = times(dur)
    f0 = hz(midi)
    t60 = 3.0 - 1.1 * u
    x = np.zeros(len(t))
    for ratio, amp, decay in BAR_MODES:
        f = f0 * ratio
        if f > TOP_HZ:
            continue
        env = np.exp(-6.908 * t / (t60 * decay))
        x += amp * np.sin(TAU * f * t) * env
        if ratio == 1.0:
            # The bar is not quite even: a pair of weak neighbours makes a faint slow shimmer.
            x += 0.05 * (np.sin(TAU * (f - 1.1) * t) + np.sin(TAU * (f + 1.1) * t)) * env
    # The mallet stays on the bar for a moment, which rounds the start and the high modes.
    c = int((0.00042 - 0.0003 * u) * SR)
    pulse = np.sin(np.pi * (np.arange(c) + 0.5) / c)
    x = np.convolve(x, pulse / pulse.sum())[:len(t)]
    x /= np.abs(x).max()
    knock = band_noise(r, len(t), lambda f: bell(f, 620, 0.6)) * np.exp(-t / 0.006)
    x += 0.10 * knock * smooth(t, -0.0005, 0.0008)
    return fade_end(x, 0.5 * dur), None


# --- hold -----------------------------------------------------------------------------------

def loop_length(f0, lo, hi, extra=0.0):
    """A length in samples in which f0 makes a whole number of cycles (plus `extra`)."""
    n = np.arange(int(lo * SR), int(hi * SR))
    c = f0 * n / SR - extra
    best = int(n[np.argmin(np.abs(c - np.round(c)) / c)])
    return best, int(round(f0 * best / SR - extra))


def wander(r, t, n, top_hz):
    """Slow noise with period n samples, about unit size."""
    k = np.arange(1, max(2, int(top_hz * n / SR)) + 1)
    a, p = r.standard_normal(len(k)), r.uniform(0, TAU, len(k))
    return sum(ai * np.sin(TAU * ki * t * SR / n + pi) for ai, ki, pi in zip(a, k, p)) / np.sqrt(len(k) / 2)


def close_loop(x, start, n, period):
    """Moves the loop start (within one period) to where neighbouring samples differ least, cuts
    the file just after the loop and makes the samples past its end repeat its start."""
    s = start + int(np.argmin(np.abs(np.diff(x[start - 1:start + period]))))
    x = x[:s + n + GUARD].copy()
    x[s + n:] = x[s:s + GUARD]
    return x, (s, s + n)


def vibrato(t, n, cycles, cents, a, b):
    """(time offset in seconds, frequency factor) of a vibrato with whole cycles per n samples."""
    w = TAU * cycles * SR / n
    d = (2 ** (cents / 1200) - 1) * smooth(t, a, b)
    return -d / w * np.cos(w * t), 1 + d * np.sin(w * t)


def whistle(midi):
    u = (midi - 60) / SPAN
    r = rng("whistle", midi)
    f0 = hz(midi)
    n, k = loop_length(f0, 1.08, 1.12)
    f = k * SR / n
    start = 0.62
    t = times(start + 1.12 + 0.02)
    off, ratio = vibrato(t, n, 6, 8.0, 0.30, 0.60)
    # The pitch climbs into place while the jet settles.
    scoop = 0.016 * 0.018 * np.exp(-t / 0.018)
    phase = f * (t + off + scoop) + 0.010 * wander(r, t, n, 9)
    puff = 1 + 0.07 * (ratio - 1) / 0.00463 + 0.018 * wander(r, t, n, 8)
    rise = 1 - np.exp(-(t / (0.022 - 0.006 * u)) ** 1.5)
    x = np.zeros(len(t))
    # Mostly fundamental, purer towards the top; the upper harmonics speak first in the chiff.
    levels = [0.0, -13 - 6 * u, -17 - 9 * u, -29 - 8 * u, -33 - 8 * u, -42 - 6 * u, -46 - 6 * u]
    for i, lv in enumerate(levels, 1):
        if f * i > TOP_HZ:
            break
        speak = rise + (0.0 if i == 1 else (1.6 if i < 4 else 0.8) * (t / 0.012) * np.exp(1 - t / 0.012))
        x += 10 ** (lv / 20) * speak * puff ** (1 + 0.6 * (i - 1)) * np.sin(TAU * i * phase + 0.7 * i)
    breath = band_noise(r, n, lambda q: 0.9 * bell(q, 2.1 * f0, 0.55) + 0.55 * bell(q, 5200, 0.9)
                        + 0.6 * bell(q, f0, 0.12))
    air = breath[(np.arange(len(t)) - int(start * SR)) % n]
    chiff = 0.17 * smooth(t, -0.0006, 0.004) * np.exp(-t / 0.022)
    x += air * (0.027 * (0.35 + 0.65 * rise) * puff + chiff)
    return close_loop(x, int(start * SR), n, int(SR / f) + 1)


FIDDLE_BODY = [(222, 9, 0.8), (395, 10, 0.9), (505, 11, 1.0), (760, 7, 0.55), (1080, 6, 0.6),
               (1650, 5, 0.5), (2350, 2.4, 1.2), (3600, 3, 0.3)]


def fiddle(midi):
    u = (midi - 48) / SPAN
    r = rng("fiddle", midi)
    f0 = hz(midi)
    n, k = loop_length(f0, 1.06, 1.10)
    f = k * SR / n
    start = 0.50
    t = times(start + 1.10 + 0.02)
    off, ratio = vibrato(t, n, 6, 11.0, 0.16, 0.46)
    settle = -0.006 * 0.02 * np.exp(-t / 0.02)            # the bow bites a touch sharp
    phase = f * (t + off + settle) + 0.016 * wander(r, t, n, 9)
    swell = 1 + 0.022 * wander(r, t, n, 7)
    grid = np.linspace(20.0, 20000.0, 4000)
    body = resonances(grid, FIDDLE_BODY, 0.16)
    gain = np.abs(body) ** 0.8
    turn = np.unwrap(np.angle(body))
    x = np.zeros(len(t))
    i = 1
    while f * i <= min(TOP_HZ, 13500):
        q = f * i
        a = i ** -0.88 * np.exp(-(q / 5600.0) ** 1.2) * (1 - 0.45 * np.cos(TAU * i * 0.115))
        late = 0.020 + 0.018 * min(1.0, q / 4000.0) - 0.004 * u
        rise = 1 - np.exp(-(t / late) ** 1.35)
        x += a * rise * np.interp(q * ratio, grid, gain) * np.sin(
            TAU * i * phase + np.interp(q, grid, turn))
        i += 1
    level = np.sqrt((x[int(start * SR):] ** 2).mean())
    hair = band_noise(r, n, lambda q: np.abs(resonances(q, FIDDLE_BODY, 0.3)) * bell(q, 2300, 1.0))
    hair = hair[(np.arange(len(t)) - int(start * SR)) % n]
    # Rosin noise follows the stick and slip of the string.
    grip = 1 + 0.6 * np.sin(TAU * phase)
    bite = 0.16 * smooth(t, -0.0008, 0.005) * np.exp(-t / 0.028)
    x = x * swell + level * hair * grip * (0.028 * (1 - np.exp(-t / 0.02)) + bite)
    return close_loop(x, int(start * SR), n, int(SR / f) + 1)


BELLOWS_BOX = [(310, 3, 0.5), (640, 2.5, 0.9), (1150, 2.5, 0.8), (2100, 3, 0.45)]


def bellows(midi):
    r = rng("bellows", midi)
    f0 = hz(midi)
    # Two reeds `beat` cycles per loop apart; their power-weighted mean is the exact pitch.
    beat = 1 if midi < 56 else 2 if midi < 72 else 3
    amps = (1.0, 0.42)
    share = amps[1] ** 2 / (amps[0] ** 2 + amps[1] ** 2)
    n, k = loop_length(f0, 1.0, 1.06, share * beat)
    start = 0.24
    t = times(start + 1.06 + 0.02)
    meet = TAU * beat * SR / n * 0.07                    # the reeds agree just after the start
    push = 1 + 0.02 * wander(r, t, n, 5)
    x = np.zeros(len(t))
    for reed, amp in enumerate(amps):
        f = (k + reed * beat) * SR / n
        lag = 0.003 * reed
        i = 1
        while f * i <= min(TOP_HZ, 11000):
            q = f * i
            a = i ** -0.62 * (1.0 if i % 2 else 0.82) / np.sqrt(1 + (q / 2900.0) ** 4)
            h = resonances(q, BELLOWS_BOX, 0.35)
            late = 0.013 + 0.022 * min(1.0, q / 3500.0) + lag
            rise = 1 - np.exp(-(t / late) ** 1.6)
            # The reed swings below pitch for its first few turns.
            start_flat = 0.004 * 0.02 * np.exp(-t / 0.02)
            x += amp * a * abs(h) * rise * np.sin(
                TAU * q * (t + start_flat) + np.angle(h) + 0.16 * i * i / (1 + 0.12 * i) - reed * i * meet)
            i += 1
    level = np.sqrt((x[int(start * SR):] ** 2).mean())
    air = band_noise(r, n, lambda q: bell(q, 1500, 1.2))[(np.arange(len(t)) - int(start * SR)) % n]
    pad = band_noise(r, len(t), lambda q: bell(q, 480, 0.7)) * np.exp(-t / 0.007)
    x = x * push + level * (0.008 * air + 0.22 * pad * smooth(t, -0.0006, 0.0012))
    return close_loop(x, int(start * SR), n, int(SR / f0) + 1)


# --- drum -----------------------------------------------------------------------------------

SKIN = [1.0, 1.594, 2.136, 2.296, 2.653, 2.918, 3.156, 3.501, 3.6, 4.06, 4.6]


def strike(x, at, f, amp, t60, glide=0.0, phase=0.0, soft=0.0012):
    """Adds one damped mode at `at` seconds; `glide` is how much sharper it starts."""
    i = int(at * SR)
    t = np.arange(len(x) - i) / SR
    turn = f * (t + glide * 0.03 * (1 - np.exp(-t / 0.03)))
    x[i:] += amp * np.sin(TAU * turn + phase) * np.exp(-6.908 * t / t60) * (1 - np.exp(-t / soft))


def hiss(x, r, at, amp, centre, width, decay, soft=0.0004):
    """Adds a noise burst with a bell-shaped spectrum."""
    i = int(at * SR)
    t = np.arange(len(x) - i) / SR
    x[i:] += amp * band_noise(r, len(t), lambda f: bell(f, centre, width)) * (
        1 - np.exp(-(t + 1 / SR) / soft)) * np.exp(-t / decay)


def tap(x, r, at, size, f0=205.0, bright=1.0):
    """One finger on the skin near the edge."""
    for j, m in enumerate(SKIN[:7]):
        strike(x, at, f0 * m * (1 + 0.004 * r.uniform(-1, 1)), size * (0.55, 1, .8, .6, .5, .35, .25)[j]
               * bright ** (j / 3), (0.20, .17, .13, .11, .09, .08, .06)[j], 0.02, soft=0.0006)
    hiss(x, r, at, 0.30 * size, 1900 * bright, 0.8, 0.005)


def drum(stroke):
    r = rng("drum", stroke)
    if stroke == 0:                                      # deep boom: the heel of the hand, centre
        x = np.zeros(int(1.15 * SR))
        for m, a, d in ((1.0, 1.0, 0.95), (2.296, 0.42, 0.36), (3.6, 0.18, 0.18),
                        (1.594, 0.20, 0.42), (4.9, 0.05, 0.10)):
            strike(x, 0, 82.0 * m, a, d, 0.16, soft=0.0016)
        hiss(x, r, 0, 0.16, 420, 0.8, 0.011)
        hiss(x, r, 0, 0.03, 2200, 0.8, 0.004)
    elif stroke == 1:                                    # open tone: fingers near the edge, let go
        x = np.zeros(int(0.85 * SR))
        for m, a, d in zip(SKIN, (0.42, 1.0, 0.62, 0.42, 0.34, 0.26, 0.2, 0.13, 0.12, 0.08, 0.05),
                           (0.62, 0.60, 0.44, 0.36, 0.30, 0.25, 0.21, 0.17, 0.15, 0.12, 0.1)):
            strike(x, 0, 118.0 * m, a, d, 0.06, soft=0.0008)
        hiss(x, r, 0, 0.16, 1500, 0.9, 0.007)
    elif stroke == 2:                                    # low tap: a fingertip that stays down
        x = np.zeros(int(0.40 * SR))
        for m, a, d in ((1.0, 1.0, 0.20), (1.594, 0.6, 0.15), (2.296, 0.35, 0.10), (3.156, 0.2, 0.07)):
            strike(x, 0, 104.0 * m, a, d, 0.10, soft=0.0010)
        hiss(x, r, 0, 0.16, 800, 0.8, 0.008)
    elif stroke == 3:                                    # slap: flat fingers, skin choked
        x = np.zeros(int(0.42 * SR))
        for m, a, d in zip(SKIN, (0.25, 0.5, 0.6, 0.65, 0.7, 0.6, 0.55, 0.5, 0.4, 0.35, 0.3),
                           (0.10, 0.12, 0.13, 0.13, 0.12, 0.11, 0.10, 0.09, 0.08, 0.07, 0.06)):
            strike(x, 0, 176.0 * m, 0.5 * a, d, 0.05, soft=0.0004)
        hiss(x, r, 0, 0.85, 1500, 0.75, 0.016)
        hiss(x, r, 0, 0.45, 4200, 0.6, 0.009)
    elif stroke == 4:                                    # rim click: nail on the wooden hoop
        x = np.zeros(int(0.24 * SR))
        for f, a, d in ((640, 0.45, 0.075), (1130, 1.0, 0.065), (1785, 0.7, 0.05), (2690, 0.45, 0.035),
                        (3920, 0.25, 0.024), (5400, 0.12, 0.016)):
            strike(x, 0, f, a, d, soft=0.0002)
        strike(x, 0, 150, 0.18, 0.12, soft=0.001)
        hiss(x, r, 0, 0.18, 3000, 0.9, 0.002)
    elif stroke == 5:                                    # jingles: little brass pairs in the hoop
        x = np.zeros(int(0.75 * SR))
        for at, size in ((0.0, 0.9), (0.006, 0.6), (0.017, 0.7), (0.031, 0.45), (0.058, 0.35),
                         (0.094, 0.5), (0.108, 0.3), (0.131, 0.18)):
            base = r.uniform(3100, 4300)
            for m, a in ((1.0, 0.7), (1.47, 1.0), (1.83, 0.8), (2.21, 0.75), (2.74, 0.5), (3.32, 0.35)):
                f = base * m * (1 + 0.02 * r.uniform(-1, 1))
                if f < 14500:
                    d = 0.42 * (4000 / f) ** 0.6 * r.uniform(0.7, 1.2)
                    strike(x, at, f, size * a, d, phase=r.uniform(0, TAU), soft=0.0003)
                    strike(x, at, f * (1 + r.uniform(0.002, 0.006)), size * a * 0.6, d * 0.8,
                           phase=r.uniform(0, TAU), soft=0.0003)
            hiss(x, r, at, 0.5 * size, 7500, 0.5, 0.012)
    else:                                                # finger roll: little to index, rising
        x = np.zeros(int(0.66 * SR))
        at = 0.0
        for j, size in enumerate((0.55, 0.62, 0.72, 0.84, 0.62, 0.74, 1.0)):
            tap(x, r, at, size, 178.0 + 5 * (j % 4), 0.85 + 0.06 * (j % 4))
            at += 0.046 + 0.004 * r.uniform(-1, 1)
    x = through(x, lambda f: 1j * f / (30 + 1j * f))     # a hand drum moves no air below this
    return fade_end(x, min(0.12, 0.4 * len(x) / SR)), None


def metronome(beat):
    """A felt-covered knuckle on a plank: low, short, no ring, so it sits under the music."""
    r = rng("metronome", beat)
    x = np.zeros(int(0.16 * SR))
    f = 392.0 if beat == 0 else 330.0
    for m, a, d in ((1.0, 1.0, 0.075), (1.71, 0.45, 0.05), (2.63, 0.16, 0.03)):
        strike(x, 0, f * m, a, d, soft=0.0009)
    hiss(x, r, 0, 0.16, 700, 0.7, 0.005)
    return fade_end(x, 0.06), None


# Note-on loudness of each stroke; the short ones may stop at PEAK_MAX before they reach it.
STROKE_LOUDNESS = {"drum": (-19.5, -20.5, -23.0, -23.0, -26.0, -22.0, -21.0), "metronome": (-28.0, -32.0)}


def finish(x, target):
    """Evens the loudness, keeps the peak in bounds and rounds to 16 bits."""
    g = 10 ** ((target - M.note_loudness(x)) / 20)
    g = min(g, 10 ** (PEAK_MAX / 20) / np.abs(x).max())
    return np.round(x * g * 32767.0).astype("<i2")


def wav_bytes(pcm, loop=None, root=60):
    """A mono 16-bit WAV. Godot plays a loop up to but not including the `smpl` end point, so
    the end written here is the first sample after the loop."""
    data = pcm.tobytes()
    chunks = b"fmt " + struct.pack("<IHHIIHH", 16, 1, 1, SR, SR * 2, 2, 16)
    if loop:
        body = struct.pack("<9I", 0, 0, round(1e9 / SR), root, 0, 0, 0, 1, 0)
        body += struct.pack("<6I", 0, 0, loop[0], loop[1], 0, 0)
        chunks += b"smpl" + struct.pack("<I", len(body)) + body
    chunks += b"data" + struct.pack("<I", len(data)) + data
    return b"RIFF" + struct.pack("<I", 4 + len(chunks)) + b"WAVE" + chunks


def keys(name):
    kind, base, _ = INSTRUMENTS[name]
    if kind == "drum":
        return range(len(STROKE_LOUDNESS[name]))
    return range(base, base + SPAN + 1, ROOT_STEP)


def render(name, key):
    kind, base, _ = INSTRUMENTS[name]
    x, loop = globals()[name](key)
    if kind == "drum":
        return wav_bytes(finish(x, STROKE_LOUDNESS[name][key]))
    return wav_bytes(finish(x, LOUDNESS + TILT * (key - base) / SPAN), loop, key)


def manifest():
    out = {}
    for name, (kind, base, release) in INSTRUMENTS.items():
        out[name] = {"kind": kind, "base": base, "gain_db": 0.0, "release_ms": release,
                     "samples": [{"midi": k, "path": f"{RES}/{name}/{name}_{k}.wav"} for k in keys(name)]}
    return (json.dumps({"instruments": out}, indent=1) + "\n").encode()


def files(only=None):
    """(path below the instruments folder, bytes) of everything this script makes."""
    for name in INSTRUMENTS:
        if only in (None, name):
            for k in keys(name):
                yield f"{name}/{name}_{k}.wav", render(name, k)
    if only is None:
        yield "manifest.json", manifest()


def compare(path, data):
    """"same", "rounding" (a sample or so differs by one step: another CPU or numpy build) or
    "different"."""
    try:
        with open(path, "rb") as f:
            old = f.read()
    except FileNotFoundError:
        return "missing"
    if old == data:
        return "same"
    if path.endswith(".wav") and len(old) == len(data):
        a = np.frombuffer(old[-2 * ((len(old) - 112) // 2):], "<i2").astype(int)
        b = np.frombuffer(data[-2 * ((len(data) - 112) // 2):], "<i2").astype(int)
        if old[:112] == data[:112] and np.abs(a - b).max() <= 1:
            return "rounding"
    return "different"


def main(argv):
    only = argv[argv.index("--only") + 1] if "--only" in argv else None
    if set(argv) - {"--check", "--only", only}:
        sys.exit(__doc__)
    bad = total = 0
    for rel, data in files(only):
        path = os.path.join(OUT, rel)
        total += len(data)
        if "--check" in argv:
            state = compare(path, data)
            if state != "same":
                print(f"{rel}: {state}")
            bad += state not in ("same", "rounding")
        else:
            os.makedirs(os.path.dirname(path), exist_ok=True)
            with open(path, "wb") as f:
                f.write(data)
    print(f"{'checked' if '--check' in argv else 'wrote'} {total / 1e6:.2f} MB, {bad} not as rendered")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
