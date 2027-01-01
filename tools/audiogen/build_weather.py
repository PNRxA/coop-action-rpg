#!/usr/bin/env python3
"""Builds the loops of the weather (`godot/assets/audio/sfx/world/weather_*_loop.ogg`) from raw takes, and
lists them in the SFX manifest.

Usage: build_weather.py [NAME ...]     e.g.  build_weather.py rain   (default: all)

Replaces process.sh for these files. The takes are `raw/world/weather_NAME_loop.mp3` and
`raw/parts/weather_puddles.mp3` (generate.py); KINDS says what is made from what. A take becomes a ring, its end
laid over its start; layers are the same ring at another speed, turned by a share of its length, and filters
and levels go round it too. So there is no seam. They lie over a region's bed and under everything else:
the treble is lowered, single loud drops are pressed.

Needs ffmpeg (for the Ogg Vorbis files) and numpy.
"""
import json, os, subprocess, sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import measure as M  # noqa: E402

SR = M.SR
RAW = os.path.join(M.ROOT, "raw")
OUT = os.path.join(M.AUDIO, "sfx", "world")
MANIFEST = os.path.join(M.AUDIO, "sfx", "manifest.json")
PROMPTS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "prompts.json")
LONGEST = 28.0      # s
PEAK_DB = (-13.5, -9.0)     # as measure.py reads it: at least, at most
OWN, PUDDLES = "", "parts/weather_puddles"

# Layers (take, speed, dB, turned by), high-pass (Hz), treble shelf (Hz, dB), low-pass (Hz), how much its level is
# evened out (0 to 1) over how long (s), loudness wished for (LUFS).
KINDS = {
    "rain": ([(OWN, 1, 0, 0), (OWN, .92, -2, .43), (PUDDLES, .9, 0, .2), (PUDDLES, 1, -2, .6)], 120, (3500, -6), 9000, (.5, .5), -25),
    "ash": ([(OWN, 1, 0, 0), (OWN, .9, -2, .4), (OWN, .8, -3, .7)], 90, (3500, -8), 9000, (.4, .5), -27),
    "glass": ([(OWN, .6, 0, 0)], 200, (4500, -8), 9000, (.4, 1.5), -27),
    "draught": ([(OWN, .85, 0, 0), (OWN, .75, -2, .5)], 90, (2500, -8), 7000, (.6, 1), -26),
    "mist": ([(OWN, .55, 0, 0), (OWN, .5, 0, .3), (OWN, .6, 0, .65)], 80, (500, -12), 1500, (.7, 1), -28),
    "spores": ([(OWN, .8, 0, 0), (OWN, .8, 0, .37)], 150, (4000, -8), 8000, (.7, .3), -28),
}


def rms(x):
    return np.sqrt((x ** 2).mean()) + 1e-12


def peak(path):
    return M.db(np.abs(M.decode(path)).max())


def write(path, x):
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "f32le", "-ar", str(SR), "-ac", "2", "-i", "-", "-c:a", "libvorbis",
                    "-q:a", "4", "-map_metadata", "-1", "-fflags", "+bitexact", "-flags:a", "+bitexact", path],
                   input=x.astype("<f4").tobytes(), check=True)


def ring(x, speed, n):
    """The take at that speed, laid round a ring of `n` samples."""
    t = np.arange(int(len(x) / speed)) * speed
    x = np.stack([np.interp(t, np.arange(len(x)), c) for c in x.T], 1)
    k = SR // 2
    a = np.linspace(0, np.pi / 2, k)[:, None]
    y = x[:n].copy()
    y[:k] = y[:k] * np.sin(a) + x[n:n + k] * np.cos(a)
    return y


def filtered(x, shape):
    return np.fft.irfft(np.fft.rfft(x, axis=0) * shape[:, None], len(x), axis=0)


def render(kind):
    layers, hp, (shelf, cut), lp, (even, secs), _ = KINDS[kind]
    name = lambda t: t or f"world/weather_{kind}_loop"  # noqa: E731
    src = {t: M.decode(os.path.join(RAW, name(t) + ".mp3"), 2).astype(np.float64) for t, *_ in layers}
    n = int(min(LONGEST, min(len(src[t]) / speed / SR for t, speed, *_ in layers) - 0.6) * SR)
    y = sum(np.roll(ring(src[t], speed, n), int(turn * n), 0) * 10 ** (g / 20) for t, speed, g, turn in layers)
    f = np.fft.rfftfreq(n, 1 / SR)
    u = (f / shelf) ** 2
    y = filtered(y, (1 + 10 ** (cut / 20) * u) / (1 + u) / np.sqrt(1 + (f / lp) ** 8) * (f / hp) ** 3 / np.sqrt(1 + (f / hp) ** 6))
    level = np.sqrt(np.maximum(filtered((y ** 2).mean(1, keepdims=True), np.exp(-0.5 * (f * secs * 2) ** 2)), 1e-14))
    return y * (level / np.median(level) + 0.05) ** -even


def begin(z):
    """The ring turned so that the file begins where the level before and after is the same."""
    m, k = z.mean(1), int(0.03 * SR)
    e = np.convolve(np.concatenate([m, m[:k]]) ** 2, np.ones(k), "valid") + 1e-12
    at = min(range(k, len(m) - k, 97), key=lambda i: abs(10 * np.log10(e[i] / e[i - k])) + 200 * abs(m[i] - m[i - 1]))
    return np.roll(z, -at, 0)


def ship(kind, path):
    y, want = render(kind), KINDS[kind][-1]
    for press in (8, 5, 3.5, 2.5, 1.8, 1.3):     # (no harder than it takes)
        z = np.tanh(y / (rms(y) * press))
        z -= z.mean(0)
        z = begin(z * 0.1 / np.abs(z).max())
        write(path, z)
        z *= 10 ** (max(want - M.lufs(path), PEAK_DB[0] - peak(path)) / 20)
        write(path, z)
        if peak(path) <= PEAK_DB[1]:
            break
    return len(z) / SR


def main(names):
    man, book = json.load(open(MANIFEST)), json.load(open(PROMPTS))["sounds"]
    for k in names or KINDS:
        name = f"weather_{k}_loop"
        path, p = os.path.join(OUT, name + ".ogg"), book[f"world/{name}"]
        secs = ship(k, path)
        row = {"name": name, "path": f"res://assets/audio/sfx/world/{name}.ogg", "category": "world", "duration_s": round(secs, 2),
               "format": "ogg vorbis stereo 44.1kHz", "loop": True, "event": p["event"], "prompt": p["text"],
               "requested_duration_s": p["duration"], "prompt_influence": p["influence"],
               "made_from": "layered and evened out by tools/audiogen/build_weather.py"}
        old = [i for i, s in enumerate(man["sounds"]) if s["name"] == name]
        if old:
            man["sounds"][old[0]] = row
        else:
            man["sounds"].append(row)
        print(f"{name}: {secs:.2f} s, {M.lufs(path)} LUFS, {os.path.getsize(path) // 1024} KB")
    with open(MANIFEST, "w") as f:
        f.write(json.dumps(man, indent=1, ensure_ascii=False))


if __name__ == "__main__":
    main(sys.argv[1:])
