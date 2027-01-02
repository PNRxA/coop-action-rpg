#!/usr/bin/env python3
"""Builds Old Fathom's sounds and the ravels' (`godot/assets/audio/sfx/enemies/fathom_*`, `ravel_*`)
from raw takes, and lists them in the SFX manifest.

Usage: build_fathom.py [NAME ...]     e.g.  build_fathom.py fathom_slap   (default: all)

Replaces process.sh for these files, with the tools of build_minis.py. The takes are
`raw/enemies/NAME.mp3` and `raw/parts/fathom_murmur.mp3` (generate.py); BUILD says what is made
from what. A giant is low, and low is nothing on a small speaker: whatever has its weight below
200 Hz is driven, so that its overtones carry it there.

Needs ffmpeg and numpy.
"""
import json, os, sys, wave

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from build_minis import (ROOT, SFX, SR, band, cut, db, decay, drive, fade_in, fade_out, finish,  # noqa: E402
                         loudness, mix, ramp, raw, ship, speed, throb)

MANIFEST = os.path.join(SFX, "manifest.json")
D2 = 73.42      # fits the boss's theme (A minor)


def pitch_track(x, lo=55.0, hi=220.0):
    """The pitch of a voice every 10 ms (autocorrelation over 60 ms)."""
    x = band(x, 40, 900)
    n, out = int(0.06 * SR), []
    a, b = int(SR / hi), int(SR / lo)
    for i in range(0, len(x) - n - b, SR // 100):
        w = x[i:i + n]
        c = np.array([np.dot(w, x[i + k:i + k + n]) / (np.linalg.norm(x[i + k:i + k + n]) + 1e-6)
                      for k in range(a, b, 2)])
        # The shortest lag that is nearly as good as the best: no octave down.
        k = int(np.argmax(c > 0.93 * c.max()))
        while k + 1 < len(c) and c[k + 1] > c[k]:
            k += 1
        out.append(SR / (a + 2 * k))
    p = np.array(out)
    return np.array([np.median(p[max(0, i - 4):i + 5]) for i in range(len(p))])


def one_note(x, hz):
    """The same voice on one note: re-timed so that its pitch stays at hz, its level evened out."""
    p = pitch_track(x)
    rate = np.interp(np.arange(len(x)) / (SR / 100) - 3, np.arange(len(p)), hz / p)
    # Read position after so many output samples: the pitch divided out.
    t = np.cumsum(1 / rate)
    y = np.interp(np.arange(int(t[-1])), t, x)
    h = int(0.05 * SR)
    e = np.sqrt(np.convolve(y ** 2, np.ones(h) / h, "same")) + 0.02
    return y / e


def join(a, b, s):
    """b after a, crossfaded over s seconds."""
    n = int(s * SR)
    t = np.linspace(0, np.pi / 2, n)
    return np.concatenate([a[:-n], a[-n:] * np.cos(t) + b[:n] * np.sin(t), b[n:]])


def voice(s, hz=D2):
    """The giant hums one note for s seconds. The singer of the take can't keep to one: its two
    steady stretches in turn, as often as it takes."""
    x = raw("fathom_hum")
    parts = [one_note(x[int(a * SR):int(b * SR)], hz) for a, b in ((0.03, 0.56), (1.4, 1.97))]
    parts = [p[int(0.04 * SR):-int(0.06 * SR)] for p in parts]
    y, i = parts[0], 1
    while len(y) < s * SR:
        y, i = join(y, parts[i % 2], 0.16), i + 1
    return y[:int(s * SR)]


def closing(x, hz, a, b):
    """Goes dull: between seconds a and b everything above hz is shut out."""
    g = np.clip((np.arange(len(x)) / SR - a) / (b - a), 0, 1)
    return x * (1 - g) + band(x, None, hz) * g


def twang(hz, s, glide=0.9):
    """A rope as thick as a leg goes taut: a stiff string that sags a little."""
    t = np.arange(int(s * SR)) / SR
    ph = np.cumsum(hz * (glide + (1 - glide) * np.exp(-6 * t))) / SR
    return sum(np.sin(2 * np.pi * k * np.sqrt(1 + 0.002 * k * k) * ph + k * k) / k ** 0.8
               * np.exp(-(2.2 + 0.9 * k) * t) for k in range(1, 15))


def thump(rate=1.0, g=8):
    return band(drive(speed(raw("fathom_slap"), rate), g), 45, 5000)


def groan(a, b=None, rate=0.9):
    """A stretch of the hull's groan."""
    return drive(speed(cut(raw("fathom_rise"), a, b, 0.2), rate), 6)


def winch():
    """1.2 s of a ratchet: six pawl clicks, evenly spaced, whose tails run over into the start."""
    x = band(raw("fathom_winch_loop"), 150, 6500, 3)
    h = SR // 200
    e = np.sqrt((x[:len(x) // h * h].reshape(-1, h) ** 2).mean(1))
    # The loudest clicks of the take, each at least 60 ms after the one before it.
    at = [i for i in range(4, len(e) - 40) if e[i] == e[max(0, i - 6):i + 7].max() and e[i] > 0.4 * e.max()]
    out = np.zeros(int(1.2 * SR))
    clunk = decay(band(raw("fathom_winch_home"), 90, 3000), 0.35)
    for n in range(6):
        i = at[n % len(at)] * h - h
        c = speed(fade_out(x[i:i + int(0.075 * SR)], 0.03), 0.62)
        c = mix((c / np.abs(c).max(), 0, -3), (speed(clunk, 1.0 + 0.05 * (n % 2)), 0.004, -4 if n % 3 == 0 else -9))
        k = (np.arange(len(c)) + int((0.2 * n + 0.04) * SR)) % len(out)
        np.add.at(out, k, c)
    # The axle grinds along under them (noise shaped in a ring, so that it has no seam).
    f = np.fft.rfftfreq(len(out), 1 / SR)
    w = np.fft.irfft(np.fft.rfft(np.random.RandomState(1).standard_normal(len(out))) * (f > 180) / (1 + (f / 700) ** 2), len(out))
    out = out / np.abs(out).max() + w / w.std() * db(-30)
    return out / np.abs(out).max() * db(-1)


BUILD = {
    # Far off: no treble, and once more off the evening.
    "fathom_horn": lambda: (lambda h: fade_out(cut(mix((band(h, None, 1500), 0, 0), (band(h, None, 700), 0.5, -8)),
                                                   0, 3.4), 1.0))(fade_in(drive(speed(raw("fathom_horn"), 0.885), 5), 0.35)),
    "fathom_rise": lambda: cut(mix((drive(speed(raw("fathom_rise"), 0.92), 6), 0, 0),
                                   (fade_in(drive(speed(raw("parts/fathom_murmur"), 0.5, 0.66), 8), 0.5), 0.5, -7)),
                               0, 3.4, 0.6),
    "fathom_grip": lambda: mix((drive(speed(raw("fathom_grip"), 0.85), 9), 0, 0),
                               (cut(speed(raw("fathom_lift"), 0.8), 0.1, 0.6, 0.2), 0.12, -13)),
    # Winds up: the rope creaks faster and higher.
    "fathom_lift": lambda: cut(mix((ramp(band(speed(raw("fathom_lift"), 0.75, 1.25), 150, 6000), -9, 0), 0, -2),
                                   (ramp(groan(0.6, 1.8, 1.0), -10, 0), 0, -9)), 0, 1.0, 0.08),
    "fathom_slap": lambda: cut(mix((thump(0.95), 0, 0), (thump(0.6, 10), 0.004, -4)), 0, 0.85, 0.4),
    "fathom_draw": lambda: cut(mix((ramp(drive(speed(band(raw("fathom_sweep"), 60, 3500), 0.55, 0.75), 6), -8, 0), 0, 0),
                                   (ramp(speed(raw("fathom_lift"), 0.7, 0.9), -12, 0), 0, -9)), 0, 1.0, 0.1),
    "fathom_sweep": lambda: cut(drive(speed(band(raw("fathom_sweep"), 60, 6000), 0.95), 7), 0, 0.85, 0.15),
    "fathom_tap": lambda: mix((ramp(cut(speed(raw("fathom_lift"), 1.2, 1.7), 0.25, 0.65, 0.06), -6, 0), 0, -2),
                              (cut(thump(1.8, 6), 0, 0.15, 0.1), 0, -20)),
    "fathom_drum_01": lambda: mix((cut(thump(1.25, 9), 0, 0.4, 0.25), 0, 0), (band(ship("player/shot_hit_stone_01"), 200, 4000), 0, -14)),
    "fathom_drum_02": lambda: mix((cut(thump(1.12, 9), 0, 0.42, 0.25), 0, 0), (band(ship("player/shot_hit_stone_02"), 200, 4000), 0, -14)),
    "fathom_cock": lambda: mix((ramp(cut(speed(raw("fathom_haul"), 1.0, 1.9), 0, 0.6, 0.05), -10, 0), 0, 0),
                               (ramp(voice(0.6), -16, 0), 0, -14)),
    # A knock, and the stone turns over and over on its way.
    "fathom_flick": lambda: mix((cut(thump(1.5, 9), 0, 0.2, 0.12), 0, 0), (ship("player/shot_hit_stone_03"), 0, -5),
                                (throb(ramp(drive(speed(cut(raw("fathom_flick"), 0.18), 1.3, 0.9), 5), 0, -8), 26, 13, 0.8), 0.04, -2)),
    "fathom_breath": lambda: cut(mix((ramp(drive(band(raw("fathom_breath"), 170, 4000), 8), -14, 0), 0, 0),
                                     (ramp(band(speed(ship("enemies/sough_inhale"), 0.8, 1.2), 200, 2500), -14, 0), 0, -7)),
                                 0, 1.25, 0.1),
    "fathom_sigh": lambda: cut(mix((drive(speed(raw("fathom_sigh"), 0.92), 11), 0, -3),
                                   (fade_in(ramp(band(speed(ship("enemies/sough_inhale"), 1.0, 0.65), 180, 2600), 0, -12), 0.15), 0.1, 2)),
                               0, 2.45, 0.6),
    # The breath stops in the cheeks: a note that is pressed upwards.
    "fathom_swell": lambda: mix((ramp(cut(drive(speed(voice(1.2), 0.85, 1.5), 7), 0, 0.85, 0.05), -15, 0), 0, 0),
                                (ramp(band(cut(raw("fathom_breath"), 0, 0.85, 0.05), 200, 3000), -8, 0), 0, -4)),
    "fathom_hum": lambda: fade_out(fade_in(drive(voice(1.65), 5), 0.12), 0.5),
    "fathom_tremble": lambda: cut(mix((ramp(speed(raw("fathom_tremble"), 0.8, 1.9), -10, 0), 0, 0),
                                      (ramp(groan(0.8, 2.0, 1.1), -14, 0), 0, -14)), 0, 1.0, 0.08),
    "fathom_shake": lambda: mix((drive(raw("fathom_shake"), 5), 0, 0), (speed(raw("fathom_tremble"), 1.3), 0.15, -9),
                                (cut(groan(1.0, 2.4), 0, 1.1, 0.4), 0, -6)),
    "fathom_shed": lambda: cut(mix((band(speed(raw("fathom_shed"), 0.8), 80, 7000), 0, 0),
                                   (speed(ship("world/platform_crumble"), 0.7), 0.35, -4),
                                   (cut(thump(0.8), 0, 0.4, 0.2), 0.05, -9)), 0, 1.4, 0.3),
    # The strands give, the line cracks and whips past, its end comes down.
    "fathom_undone": lambda: mix((ramp(cut(speed(raw("fathom_undone"), 1.2, 1.8), 0, 0.42, 0.04), -8, 0), 0, -1),
                                 (ramp(cut(drive(speed(band(ship("enemies/poise_line_snap"), 150, 5000), 0.62), 5), 0, 0.6, 0.35), 0, -12), 0.4, -4),
                                 (speed(band(ship("player/sling_throw_02"), 120, 5000), 0.55), 0.46, -4),
                                 (cut(thump(0.8), 0, 0.6, 0.35), 0.86, 0)),
    "fathom_winding": lambda: mix((ramp(cut(speed(raw("fathom_undone"), 1.9, 2.3), 0, 0.2, 0.03), -6, 0), 0, -4),
                                  (speed(ship("enemies/splicer_snap"), 0.7), 0.17, 0),
                                  (cut(thump(1.4), 0, 0.25, 0.15), 0.3, -8)),
    # A creak, and a small question.
    "fathom_reach": lambda: mix((ramp(cut(band(speed(raw("fathom_lift"), 0.7, 0.9), 150, 6000), 0, 0.95, 0.15), -6, -2), 0, 3),
                                (fade_out(fade_in(cut(drive(speed(voice(0.85), 1.0, 1.75), 6), 0, 0.6), 0.08), 0.12), 0.38, -4)),
    "fathom_cover": lambda: mix((cut(drive(speed(raw("fathom_grip"), 0.75), 8), 0, 0.6, 0.3), 0, -2),
                                (closing(band(raw("fathom_cover"), 90), 420, 0.15, 0.75), 0.05, -1)),
    "fathom_haul": lambda: mix((twang(49, 1.3), 0, -1), (cut(groan(0.7, 2.2, 0.85), 0, 1.5, 0.4), 0.12, -4),
                               (ramp(speed(raw("fathom_haul"), 0.75), 0, -8), 0.1, -7)),
    "fathom_winch_loop": winch,
    "fathom_winch_home": lambda: mix((speed(raw("fathom_winch_home"), 0.9), 0, 0), (cut(thump(1.1), 0, 0.35, 0.2), 0.0, -7)),
    # The whoosh of the oil, and the glass: its note, the fifth over it, the octave.
    "fathom_flare": lambda: (lambda g: cut(mix((band(ship("player/smoulder_flare"), 120, 6000), 0, -3), (g, 0, 0),
                                               (fade_in(speed(g, 1.5), 0.1), 0.22, -7), (fade_in(speed(g, 2.0), 0.1), 0.44, -10),
                                               (fade_in(g, 0.2), 0.5, -3), (fade_in(speed(g, 1.5), 0.2), 0.8, -10)),
                                           0, 1.9, 0.7))(cut(raw("fathom_flare"), 0.42)),
    "fathom_lamp_low": lambda: mix((drive(band(raw("fathom_lamp_low"), 120, 7000), 9), 0, 0),
                                   (ramp(speed(band(ship("player/glow_gutter"), 150, 6000), 0.85), 0, -8), 0.1, -6)),
    "fathom_content": lambda: (lambda m: cut(mix((m, 0, 0), (band(m, 230), 0, 7)), 0, 2.4, 0.5))(
        drive(speed(raw("parts/fathom_murmur"), 0.8), 12)),
    "fathom_gives": lambda: mix((band(raw("fathom_gives"), 100, 6000), 0, 0), (cut(thump(1.3, 5), 0, 0.3, 0.2), 0, -9)),
    # Its note sinks a fourth, and the hull goes down with it.
    "fathom_goes": lambda: fade_out(cut(mix((drive(speed(voice(2.8, D2 * 1.335), 1.0, 0.7), 5), 0, 0),
                                            (band(speed(raw("fathom_horn"), 1.18, 0.85), None, 1200), 0.05, -6),
                                            (ramp(band(groan(0.5, None, 0.75), None, 1500), 0, -14), 0, -8)), 0, 3.3), 1.6),
    # --- ravels ---
    "ravel_hop": lambda: mix((drive(speed(raw("ravel_hop"), 1.35), 6), 0, 0), (speed(band(ship("ui/cloth_rustle"), 300, 6000), 1.4), 0, -9)),
    "ravel_undone": lambda: mix((speed(raw("ravel_undone"), 1.1), 0, 0),
                                *[(cut(ship("player/quiver_empty"), 0, 0.12, 0.08), t, g)
                                  for t, g in ((0.5, -5), (0.62, -9), (0.7, -13), (0.75, -17))]),
    "ravel_idle": lambda: band(raw("ravel_idle"), 150, 7000),
}

# Loudness the short window level is pressed towards (build_minis.finish): what has to be heard over
# a fight a little more, the quiet ones less.
WANT = {"fathom_slap": -12.0, "fathom_undone": -13.0, "fathom_tap": -17.0, "fathom_gives": -18.0,
        "ravel_hop": -16.0, "ravel_idle": -17.0, "ravel_undone": -16.0}


def main(names, build=BUILD, want=WANT, by="build_fathom.py"):
    book = json.load(open(os.path.join(ROOT, "tools", "audiogen", "prompts.json")))["sounds"]
    man = json.load(open(MANIFEST))
    for n in names or build:
        x = build[n]() if n.endswith("_loop") else finish(build[n](), want.get(n, -14.5))
        with wave.open(os.path.join(SFX, "enemies", n + ".wav"), "wb") as w:
            w.setnchannels(1)
            w.setsampwidth(2)
            w.setframerate(SR)
            w.writeframes((x * 32767).astype("<i2").tobytes())
        # Without a take of its own: made of the others'.
        p = book.get("enemies/" + n)
        row = {"name": n, "path": f"res://assets/audio/sfx/enemies/{n}.wav", "category": "enemies",
               "duration_s": round(len(x) / SR, 3), "format": "wav pcm16 mono 44.1kHz", "loop": n.endswith("_loop"),
               "event": n.removesuffix("_loop").removesuffix("_01").removesuffix("_02")}
        row |= ({"prompt": p["text"], "requested_duration_s": p["duration"], "prompt_influence": p["influence"]} if p
                else {"made_from": "other takes, by tools/audiogen/" + by})
        old = [i for i, s in enumerate(man["sounds"]) if s["name"] == n]
        if old:
            man["sounds"][old[0]] = row
        else:
            man["sounds"].append(row)
        print(f"{n}: {len(x) / SR:.2f} s, {loudness(x):.1f} dB, over 250 Hz {loudness(band(x, 250)):.1f} dB")
    with open(MANIFEST, "w") as f:
        f.write(json.dumps(man, indent=1, ensure_ascii=False))


if __name__ == "__main__":
    main(sys.argv[1:])
