#!/usr/bin/env python3
"""Makes the loops of the weather (`godot/assets/audio/sfx/world/weather_*_loop.ogg`) from nothing, and
lists them in the SFX manifest.

Usage: build_weather.py [NAME ...]     e.g.  build_weather.py rain   (default: all)

Numpy only, fixed seeds. Every loop is worked out on a ring: the noise has a whole number of periods in it,
what sounds over the end goes on at the start, and so does the echo of the cave. So there is no seam.
They lie over a region's bed and under everything else: nothing in them is sharp or sudden.

  rain     hiss of many drops far off, single ones near by (each a small bubble that rises in pitch)
  ash      hardly there: a warm hush, and now and then something brittle settles
  glass    slivers that touch: bar tones, thin and far apart
  draught  air in cracks: bands of noise that swell and sink, a low whistle that wanders

Needs ffmpeg (for the Ogg Vorbis files) and numpy.
"""
import json, os, subprocess, sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from instruments import SR, band_noise, bell, rng  # noqa: E402
from measure import AUDIO  # noqa: E402

OUT = os.path.join(AUDIO, "sfx", "world")
MANIFEST = os.path.join(AUDIO, "sfx", "manifest.json")
TAU = 2 * np.pi
SECS = 16.0
N = int(SECS * SR)
T = np.arange(N) / SR
PEAK_DB = -13.5     # as the quieter beds of the regions


def swell(r, parts=5):
    """0 to 1, slowly up and down, whole turns in the loop."""
    y = sum(np.sin(TAU * (k * T / SECS + r.rand())) / k ** 0.6 for k in range(1, parts + 1))
    return (y - y.min()) / (y.max() - y.min())


def echo(r, x, secs, dull, wet):
    """Adds the echo of a cave, round the ring. `dull`: nothing over that many Hz comes back."""
    n = int(secs * SR)
    ir = np.zeros(N)
    ir[:n] = r.standard_normal(n) * 10 ** (-3 * np.arange(n) / n)
    f = np.fft.rfftfreq(N, 1 / SR)
    h = np.fft.rfft(ir) / np.sqrt((ir ** 2).sum()) / np.sqrt(1 + (f / dull) ** 4) * (f > 120)
    return x + wet * np.fft.irfft(np.fft.rfft(x) * h, N)


def scatter(r, out, count, sound):
    """`count` sounds anywhere on the ring and between the ears: `sound(r)` gives (samples, gain)."""
    for _ in range(count):
        y, g = sound(r)
        at = (int(r.rand() * N) + np.arange(len(y))) % N
        pan = 0.15 + 0.7 * r.rand()
        out[0][at] += y * g * np.cos(pan * np.pi / 2)
        out[1][at] += y * g * np.sin(pan * np.pi / 2)


def struck(f, secs, rise=0.0, attack=0.0008):
    """A tone that dies away by 60 dB; `rise`: how much higher it ends."""
    t = np.arange(int(secs * SR)) / SR
    ph = TAU * f * (t + rise * t * t / (2 * secs))
    return np.sin(ph) * 10 ** (-3 * t / secs) * np.minimum(t / attack, 1)


def rain(r):
    far = band_noise(r, N, lambda f: bell(f, 2600, 1.15) + 0.35 * bell(f, 620, 0.8))
    return far * (0.75 + 0.25 * swell(r)) * 0.32


def rain_drops(out, r):
    def drop(r):
        f = 700 * 2 ** (2.6 * r.rand())
        return struck(f, 0.03 + 0.05 * r.rand(), 0.25 + 0.5 * r.rand()), 0.5 * r.rand() ** 3 + 0.05
    scatter(r, out, int(70 * SECS), drop)

    def plop(r):
        return struck(330 + 420 * r.rand(), 0.09 + 0.06 * r.rand(), 0.7, 0.002), 0.25 + 0.25 * r.rand()
    scatter(r, out, int(1.6 * SECS), plop)


def ash(r):
    hush = band_noise(r, N, lambda f: bell(f, 420, 0.9) + 0.16 * bell(f, 3000, 0.9))
    return hush * (0.6 + 0.4 * swell(r)) * 0.3


def ash_specks(out, r):
    def speck(r):
        y = struck(1500 * 2 ** (1.3 * r.rand()), 0.012 + 0.02 * r.rand())
        return y * (0.6 + 0.4 * r.standard_normal(len(y)).clip(-2, 2)), 0.5 * r.rand() ** 4 + 0.04
    scatter(r, out, int(11 * SECS), speck)


def glass(r):
    return band_noise(r, N, lambda f: bell(f, 5200, 0.5)) * swell(r) ** 2 * 0.018


def glass_touches(out, r):
    def touch(r):
        # (A bar's own tones; the high ones are gone first.)
        f, secs = 1500 * 2 ** (1.1 * r.rand()), 0.5 + 0.7 * r.rand()
        y = struck(f, secs, 0, 0.002)
        for k, g in ((2.76, 0.4), (5.4, 0.12)):
            if f * k < 15000:
                p = struck(f * k, secs / k, 0, 0.002)
                y[:len(p)] += g * p
        return y, 0.12 + 0.5 * r.rand() ** 2
    scatter(r, out, int(1.9 * SECS), touch)


def draught(r):
    out = band_noise(r, N, lambda f: bell(f, 300, 1.1)) * (0.35 + 0.65 * swell(r)) * 0.5
    for f0, g in ((210, 0.5), (390, 0.45), (640, 0.33), (980, 0.2), (1500, 0.12)):
        out += band_noise(r, N, lambda f, f0=f0: bell(f, f0, 0.16)) * swell(r, 7) ** 2 * g
    return out


def draught_whistle(out, r):
    # A crack somewhere whistles while the wind is up: a wandering note that shivers.
    note = 520 + 160 * swell(rng("draught", "note"), 4)
    note *= round(note.mean() * SECS) / (note.mean() * SECS)     # (whole turns)
    ph = TAU * np.cumsum(note) / SR
    breath = band_noise(r, N, lambda f: (f < 14) * 1.0)
    y = np.sin(ph) * (0.6 + 0.4 * np.clip(breath, -1.5, 1.5)) * swell(r, 6) ** 3 * 0.14
    out[0] += y
    out[1] += y * 0.7


# Each ear's own noise, what is scattered between them, the echo (s, Hz, how much), what the manifest says.
KINDS = {
    "rain": (rain, rain_drops, (1.1, 3200, 0.3), "drops and hiss"),
    "ash": (ash, ash_specks, (0.7, 1800, 0.35), "a hush and brittle specks"),
    "glass": (glass, glass_touches, (2.0, 5000, 0.5), "bar tones"),
    "draught": (draught, draught_whistle, (1.4, 1500, 0.35), "bands of noise and a whistle"),
}


def render(kind):
    own, shared, room, _ = KINDS[kind]
    out = [own(rng("weather", kind, e)) for e in (0, 1)]
    shared(out, rng("weather", kind, "both"))
    out = np.array([echo(rng("weather", kind, "room", e), x, *room) for e, x in enumerate(out)])
    # (Rare high peaks are pressed: the rest would be too quiet beside them.)
    out = np.tanh(out / (np.percentile(np.abs(out), 99.9) * 1.6))
    return out / np.abs(out).max() * 10 ** (PEAK_DB / 20)


def main(names):
    man = json.load(open(MANIFEST))
    for k in names or KINDS:
        name = f"weather_{k}_loop"
        path = os.path.join(OUT, name + ".ogg")
        pcm = render(k).T.astype("<f4").tobytes()
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "f32le", "-ar", str(SR), "-ac", "2", "-i", "-", "-c:a", "libvorbis",
                        "-q:a", "4", "-map_metadata", "-1", "-fflags", "+bitexact", "-flags:a", "+bitexact", path], input=pcm, check=True)
        row = {"name": name, "path": f"res://assets/audio/sfx/world/{name}.ogg", "category": "world", "duration_s": SECS,
               "format": "ogg vorbis stereo 44.1kHz", "loop": True, "event": f"weather_{k}",
               "made_from": f"{KINDS[k][3]}, synthesised by tools/audiogen/build_weather.py"}
        old = [i for i, s in enumerate(man["sounds"]) if s["name"] == name]
        if old:
            man["sounds"][old[0]] = row
        else:
            man["sounds"].append(row)
        print(f"{name}: {os.path.getsize(path) // 1024} KB")
    with open(MANIFEST, "w") as f:
        f.write(json.dumps(man, indent=1, ensure_ascii=False))


if __name__ == "__main__":
    main(sys.argv[1:])
