#!/usr/bin/env python3
"""Builds the mini-boss and rare foe sounds (`godot/assets/audio/sfx/enemies/`) from raw takes.

Usage: build_minis.py [NAME ...]     e.g.  build_minis.py tollbar_wake   (default: all)

Replaces process.sh for these files. Every sound starts from its own take, `raw/enemies/NAME.mp3`
(generate.py); BUILD says which ones are layered, re-timed or filtered and from what: their own
take, the takes of siblings, the `parts` of prompts.json (`raw/parts/`) and shipped sounds. All of
them end in `finish`: 60 Hz high-pass, trimmed, faded, spiky ones pressed towards a common level
with a soft clip, peak -1 dBFS (steady loud ones -2.5), mono 16-bit 44.1 kHz.

Needs ffmpeg and numpy.
"""
import json, os, subprocess, sys, wave

import numpy as np

ROOT = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
SFX = os.path.join(ROOT, "godot", "assets", "audio", "sfx")
SR = 44100


def db(v):
    return 10 ** (v / 20)


def load(path):
    raw = subprocess.check_output(["ffmpeg", "-v", "error", "-i", path, "-ac", "1", "-ar", str(SR),
                                   "-f", "f32le", "-"])
    x = np.frombuffer(raw, np.float32).astype(np.float64)
    # The last 30 ms of a take often hold a click.
    x = x[:-int(0.03 * SR)] if path.endswith(".mp3") else x
    return trim(x / (np.abs(x).max() + 1e-9))


def raw(name):
    """A take by name: `tollbar_wake`, `parts/tube_chime`; peak 1."""
    return load(os.path.join(ROOT, "raw", name if "/" in name else f"enemies/{name}") + ".mp3")


def ship(name):
    """A sound already in the game: `enemies/ballast_clang`."""
    return load(os.path.join(SFX, name + ".wav"))


def trim(x, floor=-50):
    on = np.nonzero(np.abs(x) > db(floor) * (np.abs(x).max() + 1e-9))[0]
    return x[on[0]:on[-1] + 1] if len(on) else x


def cut(x, a=0.0, b=None, fade=0.02):
    """Seconds a..b, faded out."""
    return fade_out(x[int(a * SR):None if b is None else int(b * SR)].copy(), fade)


def fade_out(x, s):
    n = min(len(x), int(s * SR))
    x = x.copy()
    x[len(x) - n:] *= np.linspace(1, 0, n) ** 1.5
    return x


def fade_in(x, s):
    n = min(len(x), int(s * SR))
    x = x.copy()
    x[:n] *= np.linspace(0, 1, n) ** 1.5
    return x


def speed(x, a, b=None):
    """Plays at speed a (gliding to b): pitch and length change together."""
    b = a if b is None else b
    n = int(len(x) * 2 / (a + b))
    pos = np.cumsum(np.linspace(a, b, n))
    return np.interp(pos[pos < len(x) - 1], np.arange(len(x)), x)


def band(x, lo=None, hi=None, order=2):
    f = np.fft.rfftfreq(len(x) + SR // 4, 1 / SR)
    g = np.ones_like(f)
    if lo:
        g /= np.sqrt(1 + (lo / np.maximum(f, 1e-3)) ** (2 * order))
    if hi:
        g /= np.sqrt(1 + (f / hi) ** (2 * order))
    return np.fft.irfft(np.fft.rfft(x, len(x) + SR // 4) * g, len(x) + SR // 4)[:len(x)]


def ramp(x, a, b):
    """Gain in dB gliding from a to b over the sound."""
    return x * 10 ** (np.linspace(a, b, len(x)) / 20)


def drive(x, g):
    """Soft clip: adds overtones, so that a low sound is heard on small speakers too."""
    return np.tanh(x / np.abs(x).max() * db(g)) / np.tanh(db(g))


def decay(x, t):
    """Dies away by 60 dB in t seconds."""
    return x * 10 ** (-3 * np.arange(len(x)) / SR / t)


def throb(x, a, b, depth=0.6):
    """Tremolo whose rate glides from a to b per second."""
    ph = np.cumsum(np.linspace(a, b, len(x))) / SR
    return x * (1 - depth * (0.5 + 0.5 * np.cos(2 * np.pi * ph)))


def mix(*layers):
    """Layers of (sound, start s, gain dB)."""
    n = max(int(t * SR) + len(x) for x, t, _ in layers)
    out = np.zeros(n)
    for x, t, g in layers:
        i = int(t * SR)
        out[i:i + len(x)] += x * db(g)
    return out


def loudness(x):
    """RMS (dB) of the 10 ms windows within 30 dB of the loudest."""
    h = SR // 100
    m = max(1, len(x) // h)
    e = (np.resize(x, m * h).reshape(m, h) ** 2).mean(1)
    return 10 * np.log10(e[e > e.max() * 1e-3].mean() + 1e-12)


def finish(x, want=-15.0, lo=60):
    x = fade_out(trim(band(x, lo), -45), 0.06)
    x = x / np.abs(x).max()
    y, g = x, 0.0
    while loudness(y) < want and g < 8:
        g += 0.5
        y = np.tanh(x * db(g))
        y /= np.abs(y).max()
    n = int(0.002 * SR)
    y[:n] *= np.linspace(0, 1, n)
    return y / np.abs(y).max() * db(-1.0 if loudness(y) < want + 4 else -2.5)


def chime(semis):
    return speed(raw("parts/tube_chime"), 2 ** (semis / 12))


def ping(semis):
    return speed(raw("glasshare_idle"), 2 ** (semis / 12))


BUILD = {
    # --- the voices they wake with ---
    "tollbar_wake": lambda: speed(raw("tollbar_wake"), 0.88),
    "tangle_wake": lambda: mix((band(raw("tangle_wake"), 90), 0, 0),
                               (band(raw("tangle_wake"), 500), 0, 5)),
    # The same bell a little sharp on top of itself: the crack beats.
    "clapper_wake": lambda: mix((speed(raw("clapper_wake"), 0.86), 0, 0),
                                (speed(raw("clapper_wake"), 0.89), 0.015, -4)),
    "wickweaver_wake": lambda: mix((band(raw("wickweaver_wake"), 300), 0, 0),
                                   (band(raw("parts/flame_up"), 120), 0.62, 0)),
    # Seven blades, seven rising pings.
    "sevenfold_wake": lambda: mix((band(raw("sevenfold_wake"), 1500), 0, -7),
                                  *[(decay(ping(s), 0.7), 0.1 * i, -5 + i * 0.7) for i, s in
                                    enumerate([-12, -9, -7, -4, -2, 0, 3])]),
    # Its cry, and the same cry again from further off.
    "echoheron_wake": lambda: (lambda c: mix((c, 0, 0), (band(c, 300, 1800), 0.62, -9)))(
        speed(cut(raw("echoheron_wake"), 0.39, 0.86, 0.08), 0.85)),
    "snuffer_wake": lambda: mix((raw("snuffer_wake"), 0, 0),
                                (band(raw("parts/flame_up")[::-1], 250), 0.6, -8)),
    "slagwife_wake": lambda: mix((raw("slagwife_wake"), 0, 0), (raw("slagwife_own"), 0.45, -11),
                                 (drive(raw("tangle_own"), 8), 0.1, -8)),
    # The tumblers, then the bolt.
    "strongbox_wake": lambda: mix((band(raw("strongbox_wake"), 200), 0, -3),
                                  (raw("strongbox_own"), 0.92, 0)),
    "kiteabbot_wake": lambda: mix(
        (band(raw("parts/flag_snap"), 120), 0, -2),
        (ramp(drive(speed(raw("parts/monk_hum"), 1.25), 9), -10, 0), 0.15, -3)),
    # Three chimes going down, and the voice under them.
    "cantor_wake": lambda: mix((ramp(raw("cantor_wake"), -14, 0), 0.1, -6),
                               (chime(6.5), 0, 0), (chime(3.5), 0.24, 0), (chime(-0.5), 0.48, 0)),
    "standard_wake": lambda: mix((raw("standard_wake"), 0, 0), (speed(raw("standard_wake"), 0.9), 0.3, 0),
                                 (band(speed(raw("parts/flag_snap"), 0.9), 150), 0.55, 0)),
    "heldbreath_wake": lambda: ramp(speed(raw("heldbreath_wake"), 0.8, 1.35), -5, 2),
    # Swells out of nothing (the chord backwards) and stays.
    "saintnobody_wake": lambda: mix((cut(raw("saintnobody_wake"), 0, 0.55)[::-1], 0, 0),
                                    (raw("saintnobody_wake"), 0.54, 0)),
    "saltwidow_wake": lambda: mix((band(raw("saltwidow_wake"), 400), 0, -3),
                                  (fade_in(band(ship("enemies/lacuna_death"), 200), 0.25), 0.15, -3)),
    "sluicejaw_wake": lambda: mix((band(raw("sluicejaw_wake"), 80), 0, 0),
                                  (cut(ship("enemies/false_pincer"), 0, 0.3, 0.1), 0.78, -3),
                                  (cut(ship("enemies/false_pincer"), 0, 0.3, 0.1), 0.98, -1)),
    "figurehead_wake": lambda: mix((ramp(raw("figurehead_wake"), 0, -8), 0, -5),
                                   (drive(raw("parts/hull_wail"), 6), 0.12, 0)),
    # A breath through the hose (the draught, filtered to a tube), then the bubbles.
    "divernought_wake": lambda: mix(
        (fade_in(band(speed(raw("siphon_own"), 0.9), 350, 1100, 3), 0.25), 0, 7),
        (cut(raw("divernought_wake"), 0.52), 0.55, 0)),
    # Three slabs, each a step higher, and the trowel.
    "stairwright_wake": lambda: (lambda s: mix((speed(s, 0.8), 0, 0), (s, 0.27, 0), (speed(s, 1.25), 0.5, 0),
                                               (drive(speed(cut(raw("stairwright_own"), 0.13), 0.7), 12), 0.72, -6)))(
        cut(raw("stairwright_wake"), 0, 0.22, 0.1)),
    "upstairs_wake": lambda: mix((drive(raw("upstairs_wake"), 6), 0, -2),
                                 (fade_in(drive(speed(raw("parts/grumble"), 1.15), 8), 0.04), 0.78, -6)),
    "deadweight_wake": lambda: drive(speed(raw("deadweight_wake"), 0.8), 6),
    # --- rare foes: what gives them away ---
    "mosswink_idle": lambda: band(raw("mosswink_idle"), 150, 5000),
    # Two short notes, the second higher.
    "crumbcaller_idle": lambda: (lambda n: mix((n, 0, -2), (speed(n, 1.26), 0.2, 0)))(
        band(cut(raw("crumbcaller_idle"), 0, 0.15, 0.05), 600, 6000)),
    "glasshare_idle": lambda: mix((cut(raw("glasshare_idle"), 0, 0.3, 0.2), 0, 0),
                                  (raw("glasshare_idle"), 0.19, -2)),
    # Laid over itself a third of a semitone off: it wavers.
    "stillshard_idle": lambda: mix((raw("stillshard_idle"), 0, 0), (speed(raw("stillshard_idle"), 1.012), 0, -2)),
    "coldcoal_idle": lambda: band(raw("coldcoal_idle"), 110, 7000),
    "ratchethen_idle": lambda: mix((cut(raw("ratchethen_idle"), 0, 0.24), 0, -4),
                                   (raw("parts/hen_cluck"), 0.27, 0)),
    "windhopper_idle": lambda: band(raw("windhopper_idle"), 450, None, 3),
    # A crinkle, then a tiny hum that asks something.
    "prayerleaf_idle": lambda: mix((cut(raw("prayerleaf_idle"), 0, 0.36, 0.05), 0, 0),
                                   (fade_out(fade_in(speed(cut(raw("parts/monk_hum"), 0.1, 0.9), 3.2, 4.4), 0.03), 0.1),
                                    0.36, -6)),
    # Two short toots and a long proud one.
    "loftling_idle": lambda: (lambda x: mix((cut(x, 0.02, 0.24), 0, -3), (speed(cut(x, 0.36, 0.48), 0.6), 0.26, 0)))(
        band(raw("loftling_idle"), 300, 6000)),
    # The purse shuts, twice.
    "brassshrimp_idle": lambda: (lambda c: mix((c, 0, 0), (speed(c, 1.12), 0.27, -3)))(
        cut(band(raw("brassshrimp_idle"), 400), 0, 0.25)),
    # Four ticks, each higher and softer.
    "strayounce_idle": lambda: (lambda t: mix(*[(speed(t, 1.13 ** i), 0.15 * i, -3 * i) for i in range(4)]))(
        cut(raw("strayounce_idle"), 0, 0.2, 0.12)),
    "threadbare_idle": lambda: mix((raw("threadbare_idle"), 0, -4),
                                   (cut(speed(ship("enemies/splicer_snap"), 1.5), 0, 0.2, 0.12), 0.32, -4),
                                   (cut(speed(ship("enemies/splicer_snap"), 1.9), 0, 0.2, 0.12), 0.46, -4)),
    # --- their own things ---
    "tangle_own": lambda: drive(speed(raw("tangle_own"), 1.25, 1.6), 9),
    "clapper_own": lambda: throb(speed(raw("clapper_own"), 0.75, 1.0), 5, 13, 0.75),
    "siphon_own": lambda: fade_out(ramp(speed(band(mix((raw("siphon_own"), 0, 0), (raw("siphon_own")[::-1], 0.42, 0)),
                                          120, 5000), 0.7, 1.35), -16, 0), 0.12),
    # Struck, and struck again softer.
    "echoheron_own": lambda: mix((decay(raw("echoheron_own"), 1.1), 0, 0),
                                 (decay(raw("echoheron_own"), 1.0), 0.5, -7)),
    "snuffer_own": lambda: mix((drive(speed(raw("snuffer_own"), 1.2, 0.8), 8), 0.12, 0),
                               (fade_in(speed(band(raw("siphon_own"), 200, 3000), 1.5, 0.7), 0.2), 0, -9)),
    # The steam climbs and the lid rattles faster.
    "grist_own": lambda: mix((ramp(speed(band(raw("grist_own"), 300, 9000), 0.7, 1.2), -13, 0), 0, 0),
                             *[(cut(raw("strongbox_wake"), 0, 0.07), t, -6 + 4 * t)
                               for t in (0.05, 0.27, 0.46, 0.62, 0.75, 0.86, 0.95, 1.03, 1.1)]),
    "slagwife_own": lambda: mix((band(raw("slagwife_own"), 150, 7000), 0, -2),
                                (drive(speed(raw("tangle_own"), 1.7), 9), 0, -5)),
    "clutchstone_own": lambda: mix((cut(ship("enemies/lintelhob_death"), 0, 0.5, 0.2), 0, -2),
                                   (raw("clutchstone_own"), 0.03, 0)),
    "strongbox_own": lambda: mix((raw("strongbox_own"), 0, 0), (cut(raw("strongbox_wake"), 0, 0.07), 0.36, -2),
                                 (cut(raw("strongbox_wake"), 0, 0.07), 0.46, 0)),
    "weathercock_own": lambda: speed(raw("weathercock_own"), 0.72),
    "gantry_own": lambda: speed(raw("gantry_own"), 0.8, 1.2),
    "kiteabbot_own": lambda: mix((speed(ship("enemies/splicer_snap"), 0.6, 0.85), 0, 0),
                                 (speed(ship("enemies/splicer_snap"), 0.9), 0.1, -6),
                                 (band(raw("kiteabbot_own"), 100), 0.03, -7),
                                 (band(raw("parts/flag_snap"), 150), 0.3, -4)),
    # Its phrase: three notes, evenly spaced.
    "cantor_own": lambda: mix((chime(-0.5), 0, 0), (chime(3.5), 0.34, 0), (chime(6.5), 0.68, 0)),
    "standard_own": lambda: mix((drive(raw("standard_own"), 5), 0, 0),
                                (band(raw("parts/flag_snap"), 200), 0.2, -4)),
    "saintnobody_own": lambda: throb(raw("saintnobody_own"), 4, 11, 0.7),
    "figurehead_own": lambda: mix((raw("figurehead_own"), 0, 0), (band(raw("gantry_wake"), 700), 0.1, -4)),
    # Two scrapes in the mortar, then the slap.
    "stairwright_own": lambda: (lambda x: mix((cut(x, 0.13, 0.3), 0, 9), (speed(cut(x, 0.13, 0.3), 0.85), 0.24, 11),
                                              (drive(cut(x, 0, 0.13, 0.05), 5), 0.56, 0)))(raw("stairwright_own")),
    # Falls *up* (a rising glide), then stamps, and plaster crumbles.
    "upstairs_own": lambda: mix((ramp(ship("world/hollow_light"), -8, 0)[:int(0.62 * SR)], 0, -5),
                                (drive(raw("upstairs_own"), 9), 0.6, 0),
                                (speed(raw("rare_ruins_fall"), 0.8), 0.7, -8)),
    "linewalker_own": lambda: speed(raw("linewalker_own"), 0.72),
    "deadweight_own": lambda: mix((drive(speed(raw("deadweight_own"), 0.62), 10), 0, 0),
                                  (speed(band(raw("tollbar_own"), 300, 4000), 0.6), 0, -13)),
    # --- blows: a wind-up, and the whoosh about 0.6 s in (they start with the telegraph) ---
    "mini_ruins_swing": lambda: swing(speed(band(raw("tollbar_own"), 200, 5000), 0.8, 1.2), raw("mini_ruins_swing"), 0.5),
    "mini_crystal_swing": lambda: swing(decay(cut(ping(-5), 0, 0.46), 0.9)[::-1] * 3, raw("mini_crystal_swing"), 0.38),
    "mini_foundry_swing": lambda: swing(band(speed(raw("grist_own"), 0.8, 1.3), 300, 7000),
                                        speed(raw("mini_foundry_swing"), 0.75), 0.48),
    "mini_gale_swing": lambda: mix((speed(raw("mini_gale_swing"), 0.85), 0, 0),
                                   (band(raw("parts/flag_snap"), 150), 0.45, -4)),
    "mini_tide_swing": lambda: swing(speed(raw("divernought_own"), 1.6),
                                     mix((fade_out(band(raw("mini_tide_swing"), 80, 5000), 0.2), 0, 0),
                                         (ship("world/water_kick"), 0.1, -1)), 0.35),
    "mini_dusk_swing": lambda: swing(speed(ship("world/hollow_light"), 0.7), drive(raw("mini_dusk_swing"), 9), 0.52),
    # --- the big ones break and settle ---
    "mini_ruins_fall": lambda: mix((raw("mini_ruins_fall"), 0, 0), (speed(raw("tollbar_wake"), 0.7), 0, -7),
                                   (speed(raw("rare_ruins_fall"), 0.6), 0.75, -8)),
    "mini_crystal_fall": lambda: mix((raw("mini_crystal_fall"), 0, 0), (ping(-8), 0.35, -8),
                                     (ping(-3), 0.6, -10), (ping(2), 0.9, -13)),
    "mini_foundry_fall": lambda: mix((raw("mini_foundry_fall"), 0, 0),
                                     (speed(ship("enemies/ballast_clang"), 0.7), 0.25, -2),
                                     (ramp(speed(band(raw("grist_own"), 1500), 1.0, 0.6), 0, -20), 0.6, -10)),
    "mini_gale_fall": lambda: mix((band(raw("mini_gale_fall"), 100), 0, 0),
                                  *[(decay(chime(s), 0.6), t, -7 - 5 * t) for s, t in
                                    ((3, .18), (-2, .33), (7, .42), (0, .6), (-5, .72), (5, .95))]),
    "mini_tide_fall": lambda: mix((raw("mini_tide_fall"), 0, 0), (ship("world/water_splash"), 0.15, -1),
                                  (ramp(speed(raw("divernought_own"), 1.1, 0.8), 0, -10), 0.6, -6)),
    "mini_dusk_fall": lambda: mix((band(raw("mini_dusk_fall"), 60, 2500), 0, 0),
                                  (speed(ship("world/hollow_heavy"), 0.8), 0.2, -4),
                                  (decay(speed(raw("echoheron_own"), 0.25), 1.8), 0.1, -8)),
    # --- the small ones ---
    "rare_ruins_fall": lambda: mix((band(speed(raw("rare_ruins_fall"), 0.75), 200, 4500), 0, 0),
                                   (band(raw("rare_gale_fall"), 150, 2000), 0, -5)),
    "rare_gale_fall": lambda: mix((band(raw("rare_gale_fall"), 350, None, 3), 0, 6),
                                  (band(raw("windhopper_idle"), 600, 7000), 0.12, 0)),
    "rare_tide_fall": lambda: (lambda p: mix((p, 0, 0), (speed(p, 1.35), 0.17, -5), (speed(p, 1.7), 0.29, -9)))(
        cut(raw("rare_tide_fall"), 0, 0.2, 0.08)),
    "rare_dusk_fall": lambda: mix((raw("rare_dusk_fall"), 0, 0),
                                  (cut(speed(ship("enemies/splicer_snap"), 1.2), 0, 0.3, 0.2), 0.2, -4)),
    "rare_ruins_act": lambda: mix((raw("rare_ruins_act"), 0, -2), (speed(raw("rare_ruins_act"), 1.15), 0.2, 0)),
    "rare_foundry_act": lambda: mix((cut(raw("rare_foundry_act"), 0, 0.3), 0, -2),
                                    (speed(cut(raw("grist_wake"), 0.1, 0.45, 0.1), 1.9, 2.3), 0.26, -5)),
    # --- rewards ---
    # The take is a chord of E, G and B: G, B and D lead up to it, a low C under it makes it warm.
    "mini_reward": lambda: mix((chime(-5.2), 0, -6), (chime(-1.2), 0.14, -5), (chime(1.8), 0.28, -4),
                               (chime(3.8), 0.42, -5), (chime(-12.2), 0.42, -4), (raw("mini_reward"), 0.42, 0)),
    "rare_glint": lambda: mix((raw("rare_glint"), 0, 0), (decay(ping(7), 0.5), 0.03, -6)),
}


def swing(windup, whoosh, at):
    """A quiet rising wind-up up to `at` seconds, then the blow through the air."""
    w = windup[:int((at + 0.08) * SR)]
    return mix((fade_out(ramp(w, -14, 0), 0.1), 0, -7), (whoosh, at, 0))


# Loudness the short window level is pressed towards.
def want(name):
    if name.endswith("_idle") or name.startswith("rare_"):
        return -16.0
    return -14.0


def main(names):
    book = json.load(open(os.path.join(ROOT, "tools", "audiogen", "prompts.json")))["sounds"]
    ours = [k[8:] for k in book if k.startswith("enemies/") and
            (k.endswith(("_wake", "_idle", "_own")) or k[8:].startswith(("mini_", "rare_")))]
    for n in names or ours:
        x = finish(BUILD.get(n, lambda: raw(n))(), want(n))
        with wave.open(os.path.join(SFX, "enemies", n + ".wav"), "wb") as w:
            w.setnchannels(1)
            w.setsampwidth(2)
            w.setframerate(SR)
            w.writeframes((x * 32767).astype("<i2").tobytes())
        print(f"{n}: {len(x) / SR:.2f} s, {loudness(x):.1f} dB{' (layered)' if n in BUILD else ''}")


if __name__ == "__main__":
    main(sys.argv[1:])
