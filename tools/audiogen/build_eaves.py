#!/usr/bin/env python3
"""Builds the Eaves' sounds (docs/EAVES.md): its lights, its foes, the Caretaker, its mini-bosses and
rare foes, a wooden footstep and the loft's ambience; and lists them in the SFX manifest.

Usage: build_eaves.py [NAME ...]     e.g.  build_eaves.py keeper_sweep   (default: all)

Replaces process.sh for these files, with the tools of build_minis.py. BUILD says what is made from
what: `take` is one of the fifteen takes `raw/parts/eaves_*.mp3` (generate.py), `ship` a sound the game
already has; tin, iron, clockwork, dust and the toy piano (eaves_players.py) are synthesised, with fixed
seeds. WHEN is the moment each is meant for; it goes into the manifest. A sound that starts with a
wind-up rises until the second named there.

Needs ffmpeg and numpy.
"""
import json, os, subprocess, sys, wave

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from build_minis import (ROOT, SFX, SR, band, cut, db, decay, drive, fade_in, fade_out, finish,  # noqa: E402
                         loudness, mix, ramp, raw, ship, speed, throb)
from eaves_players import midi, saw, smooth, tick, toy  # noqa: E402

MANIFEST = os.path.join(SFX, "manifest.json")


def take(name):
    return raw("parts/eaves_" + name)


def rng(seed):
    return np.random.default_rng(seed)


def unit(x):
    return x / (np.abs(x).max() + 1e-9)


# --- made of nothing ------------------------------------------------------------------------

def modes(s, *parts, click=0.3, seed=1):
    """Something struck: (Hz, gain, seconds to fall by 60 dB) each, and the knock of it."""
    t = np.arange(int(s * SR)) / SR
    r = rng(seed)
    x = sum(a * np.sin(2 * np.pi * f * t + r.uniform(0, 1)) * 10 ** (-3 * t / d) for f, a, d in parts)
    c = r.standard_normal(len(t)) * np.exp(-t / 0.002)
    return fade_out(unit(x / np.abs(x).max() + click * unit(c)) * np.clip(t / 0.0006, 0, 1), 0.04)


def tin(p=1.0, s=0.4):
    """A cone of tin set down."""
    return modes(s, (610 * p, .8, .22), (1130 * p, 1, .30), (1890 * p, .8, .24), (2710 * p, .6, .2), (3950 * p, .4, .13),
                 (5600 * p, .25, .08), click=.5, seed=2)


def iron(f, s, ring=1.0):
    """A clock's bell: hum, strike note, a third that beats, and what is over them."""
    return modes(s, (f * .5, .35, 2.2 * ring), (f, 1, 1.6 * ring), (f * 1.006, .4, 1.5 * ring), (f * 1.19, .6, 1.1 * ring), (f * 1.51, .4, .8 * ring),
                 (f * 2, .7, .8 * ring), (f * 2.62, .35, .5 * ring), (f * 3.02, .25, .35 * ring), (f * 4.2, .2, .2 * ring), click=.35, seed=3)


def dust(s, lo, hi, a=None, b=None, seed=1):
    """Air with dust in it: noise between two frequencies, its level gliding from a to b dB."""
    x = band(rng(seed).standard_normal(int(s * SR)), lo, hi)
    x = x / (3.2 * x.std())
    return x if a is None else ramp(x, a, b)


def opening(s, f0, f1, seed=1):
    """Dust that gets brighter (or duller): a low-pass gliding from f0 to f1."""
    x, out = rng(seed).standard_normal(int(s * SR)), 0
    where = np.linspace(0, 6, len(x))
    for i in range(7):
        out = out + band(x, f0 * 0.25, f0 * (f1 / f0) ** (i / 6)) * np.clip(1 - np.abs(where - i), 0, 1)
    return out / (3.2 * out.std())


def grains(s, n, f0=3000, f1=6500, early=1.0, seed=1):
    """Crumbs: n tiny knocks, thinning out (early > 1: crowded at the start; < 1: at the end)."""
    r, out = rng(seed), np.zeros(int((s + 0.05) * SR))
    for u in r.uniform(size=n) ** early:
        t = np.arange(int(0.02 * SR)) / SR
        g = np.sin(2 * np.pi * r.uniform(f0, f1) * t) * np.exp(-t / r.uniform(.001, .004)) * r.uniform(.2, 1)
        i = int(u * s * SR)
        out[i:i + len(g)] += g
    return unit(out)


def squeal(s, f0, f1, shake=0.02, seed=4):
    """Tin dragged over tin, or a dry axle: a thin tone that climbs, rough."""
    n = int(s * SR)
    r = rng(seed)
    wob = smooth(r.standard_normal(n), np.hanning(900))
    f = f0 * (f1 / f0) ** (np.linspace(0, 1, n) ** 1.3) * (1 + shake * wob / wob.std())
    ph = 2 * np.pi * np.cumsum(f) / SR
    y = np.sin(ph) + .5 * np.sin(2 * ph) + .35 * np.sin(3 * ph) + .2 * np.sin(4.03 * ph)
    rough = smooth(np.abs(r.standard_normal(n)), np.hanning(300))
    return unit(y * (rough / rough.mean()) ** 3)


def clicks(times, part, start=-10.0, end=0.0, pitch=(1.0, 1.0)):
    """The same knock at each time, louder and higher (or not) as it goes."""
    k = np.linspace(0, 1, len(times))
    return mix(*[(speed(part, pitch[0] + (pitch[1] - pitch[0]) * u), t, start + (end - start) * u) for t, u in zip(times, k)])


def quicker(n, s, first):
    """n moments up to s seconds, starting `first` seconds apart, ever closer."""
    gaps = np.geomspace(first, first * 0.25, n - 1)
    t = np.concatenate([[0], np.cumsum(gaps)])
    return t / t[-1] * s


def song(notes, s, level=0.8, seed=6):
    """The bowed saw: [(start, length, 'D5')]."""
    return unit(saw([(a, d, midi(n), level) for a, d, n in notes], s, rng(seed)))


def bell_toy(*notes, hard=.5, s=1.6):
    """The toy piano: (start s, 'D5', dB)."""
    return mix(*[(toy(midi(n), s, hard), t, g) for t, n, g in notes])


# --- made of takes --------------------------------------------------------------------------

def thump(rate=1.0, g=9, s=0.4):
    """Something soft and heavy comes down on boards."""
    return fade_out(band(drive(speed(take("sheet_fall"), rate * 1.3)[int(0.12 * SR):int((0.12 + s) * SR)], g), 45, 3500), s * 0.7)


def knock(i=0, rate=1.0, s=0.16):
    """Wood on wood: one of the footstool's."""
    a = (0.09, 0.26)[i]
    return fade_out(speed(cut(take("tumble"), a, a + s, 0.05), rate), 0.05)


def creak(a, b, r0=1.0, r1=None):
    """A stretch of the beam's creak; the boom under it kept out."""
    return band(speed(cut(take("creak"), a, b, 0.05), r0, r1), 180, 6000)


def rustle(s, r0=1.0, r1=None, lo=250):
    """The sheet moving, as long as it takes (there and back again)."""
    x = band(take("sheet_billow"), lo, 9000)
    x = unit(np.concatenate([x[int(.1 * SR):int(.75 * SR)], x[int(.1 * SR):int(.75 * SR)][::-1]] * 5))
    return cut(speed(x, r0, r1), 0, s, 0.04)


def stroke(s, rate=1.0, back=False):
    """One stroke of the broom by itself, there or back."""
    x = cut(speed(take("broom"), rate), .02, .02 + s, .01)
    return (x[::-1] if back else x) * np.sin(np.pi * np.linspace(0, 1, len(x)) ** .7) ** 1.3


def drawer(rate):
    """A drawer shoved out to its stop."""
    x = band(drive(band(take("drawer"), 90), 6), 120)
    return mix((cut(speed(x, rate), .02, .34, .1), 0, 0), (cut(dust(.12, 300, 2600, seed=21), 0, .12, .05), 0, -8), (knock(0, .85 * rate, .14), .1, -1))


def step(i):
    """One of three steps on boards."""
    a = (0.27, 0.40, 0.84)[i]
    return cut(take("steps"), a, a + 0.19, 0.1)


BUILD = {
    # --- the lights ---
    # Dust gathers: the air brightens, two high notes far away.
    "light_on": lambda: mix((fade_out(fade_in(opening(.75, 700, 4500), .25), .4), 0, -8),
                            (bell_toy((.12, "A5", -5), (.24, "D6", -7), hard=.25, s=.8), 0, 0)),
    # A dry creak that runs down, crumbs falling out of it.
    "light_going": lambda: cut(mix((ramp(creak(0, 1.2, 1.0, .62), 0, -9), 0, 0),
                                   (grains(1.35, 60, early=.8, seed=7), .1, -13)), 0, 1.5, .3),
    "lamp_wake": lambda: mix((band(ship("player/smoulder_light"), 150, 7000), 0, -4),
                             (bell_toy((.07, "D5", -3), (.17, "A5", -2), (.27, "D6", -5)), 0, 0)),
    "lamp_out": lambda: mix((band(ship("player/glow_gutter"), 200, 5000)[:int(.5 * SR)], 0, -7),
                            (speed(bell_toy((.02, "A5", 0), (.16, "D5", 0), hard=.3, s=.8), 1.0, .82), 0, -3)),
    "lamp_cap": lambda: mix((tin(.8, .5), 0, 0), (tin(1.02, .3), .055, -8), (thump(1.3, 6, .25), 0, -3),
                            (fade_out(dust(.35, 300, 1500, 0, -20), .1), .04, -9)),
    # --- dustkin ---
    "dustkin_gather": lambda: mix((ramp(throb(opening(.5, 350, 2200, 3), 12, 26, .55), -14, 0), 0, 0),
                                  (ramp(rustle(.5, 1.6, 2.3), -14, -4), 0, -5)),
    "dustkin_roll": lambda: mix((throb(dust(.6, 120, 1100, 0, -8, 4), 15, 11, .85), 0, 0),
                                (clicks((0, .13, .27, .43), thump(1.9, 5, .12), 0, -8), 0, -3)),
    "dustkin_death": lambda: mix((fade_out(opening(.4, 3200, 500, 5), .32), 0, -2), (cut(speed(take("sheet_snap"), 1.5), 0.02, .2, .1), 0, -5),
                                 (cut(speed(take("buttons"), 1.15), .15, .3, .08), .2, -12)),
    # --- douser ---
    "douser_step": lambda: mix((cut(tin(1.5, .09), 0, .08, .05), 0, 0), (cut(tin(1.75, .07), 0, .06, .04), .07, -4)),
    # Reaches out: the cone squeals along its pole, its legs tick faster; the cap itself is lamp_cap.
    "douser_cap": lambda: cut(mix((ramp(band(squeal(1.2, 480, 1250), 350, 7000), -16, -3), 0, -5),
                                  (clicks(quicker(11, 1.14, .19), cut(tin(1.6, .08), 0, .07, .04), -13, 0, (.9, 1.2)), 0, 0)), 0, 1.22, .04),
    "douser_drop": lambda: mix((ramp(band(squeal(.5, 700, 1500, .012), 400, 7000), -18, -6), 0, -4),
                               (cut(tin(1.6, .08), 0, .07, .04), 0, -8), (tin(.9, .45), .55, 0), (thump(1.5, 7, .2), .55, -3)),
    "douser_death": lambda: mix((tin(1.0, .4), 0, 0), (clicks(quicker(7, .5, .16), tin(1.25, .14), -4, -16, (1, 1.15)), .13, 0),
                                (fade_out(dust(.4, 300, 2600, 0, -18, 6), .2), .05, -11)),
    # --- swathe ---
    "swathe_breath": lambda: mix((fade_out(fade_in(rustle(.95, .8, .6), .35), .5), 0, 0),
                                 (fade_out(fade_in(dust(.95, 180, 900, seed=8), .4), .5), 0, -7)),
    "swathe_billow": lambda: cut(mix((ramp(rustle(.62, .75, 1.35), -20, 0), 0, 0), (ramp(creak(.2, .8, .8, 1.1), -14, -4), 0, -8)), 0, .62, .04),
    "swathe_fall": lambda: mix((thump(.95, 9, .5), 0, 0), (fade_out(speed(band(take("sheet_billow"), 300, 8000)[int(.12 * SR):], 1.2, .8), .4), 0, -4)),
    "swathe_death": lambda: mix((fade_out(speed(band(take("sheet_billow"), 250, 7000)[int(.12 * SR):], 1.0, .6), .6), 0, 0),
                                (thump(1.2, 7, .3), .42, -4), (knock(0, .9), .5, -8)),
    # --- castor ---
    # The wheels spin up on the spot for half a second, then it is off.
    "castor_run": lambda: (lambda w: mix((ramp(cut(speed(w, .55, 1.15), 0, .55, .03), -13, -1), 0, 0), (ramp(cut(speed(w, 1.2, 1.1), 0, .6, .3), 0, -5), .5, 0),
                                         (ramp(band(squeal(.5, 900, 1500, .03, 9), 500), -20, -8), 0, -7)))(band(take("castors"), 130, 7000)),
    "castor_bounce": lambda: mix((knock(0, 1.0), 0, 0), (knock(1, 1.25), .035, -5), (cut(band(speed(take("castors"), 1.5), 300), .1, .3, .12), .06, -7)),
    # Over it goes; the wheels run out in the air.
    "castor_tip": lambda: mix((band(take("tumble"), 80)[int(.09 * SR):], 0, 0), (clicks(.8 - quicker(12, .8, .16)[::-1], cut(tin(2.1, .05), 0, .04, .02), -7, -20), .26, 0)),
    "castor_death": lambda: mix((band(take("tumble"), 80)[int(.06 * SR):], 0, 0), (speed(band(take("tumble"), 200), 1.4), .16, -4), (cut(ship("enemies/oarsman_death"), 0, .5, .3), 0, -6),
                                (clicks((.42, .55, .65, .72), cut(tin(1.9, .07), 0, .06, .03), -9, -18), 0, 0)),
    # --- pincushion ---
    "pincushion_swell": lambda: cut(mix((ramp(band(squeal(.6, 210, 520, .02, 11), 150, 3500), -12, 0), 0, -3), (ramp(rustle(.6, 1.2, 2.0, 500), -14, -2), 0, -3),
                                        (grains(.55, 22, 5000, 9000, .5, 12), 0, -14)), 0, .6, .03),
    # Eight at once, or nearly.
    "pincushion_pins": lambda: mix(*[(speed(band(ship(f"player/needle_throw_0{1 + i % 3}"), 500), 1.05 + .04 * i), .011 * i, -2 - .8 * (i % 3)) for i in range(8)],
                                   (cut(take("pins"), .02, .3, .2), .05, -7), (thump(2.0, 6, .14), 0, -5)),
    "pincushion_death": lambda: mix((fade_out(opening(.35, 2600, 500, 13), .25), 0, -3), (thump(1.5, 6, .2), 0, -3), (ramp(cut(take("pins"), 0, .65, .3), 0, -8), .12, -3)),
    # --- quarterjack ---
    # Its arms go up in clicks of the works, 0.9 s, to the stroke.
    "quarterjack_raise": lambda: cut(mix((clicks(quicker(12, .84, .13), mix((tick(True), 0, 0), (cut(tin(.7, .08), 0, .06, .03), 0, -6)), -11, 0, (.8, 1.1)), 0, 0),
                                         (ramp(band(squeal(.9, 260, 420, .015, 14), 200, 4000), -18, -7), 0, -6)), 0, .9, .02),
    "quarterjack_strike": lambda: mix((iron(392, 1.5, .8), 0, 0), (cut(ship("player/slash_clank"), 0, .15, .1), 0, -7),
                                      (fade_out(throb(dust(.7, 150, 900, 0, -14, 15), 17, 9, .6), .3), .03, -8)),
    "quarterjack_death": lambda: mix((iron(330, 1.0, .5), 0, -5), (speed(ship("enemies/oarsman_death"), .85), 0, -5),
                                     (clicks(.7 - quicker(9, .62, .14)[::-1], tick(), -2, -12, (1.1, .7)), .2, -2), (tin(.55, .5), .3, -3)),
    # --- the Caretaker ---
    # It straightens up: joints, a long breath, a hundred keys.
    "keeper_wake": lambda: cut(mix((band(drive(speed(take("sigh"), .72), 9), 260, None, 1), 0, 0), (ramp(creak(0, 1.4, .6, .8), -8, 0), .15, -6),
                                   (band(speed(take("keys"), .85), 300), 1.45, -7)), 0, 2.7, .5),
    # Drawn back along the boards; the sweep at 0.70 s.
    "keeper_sweep": lambda: mix((ramp(cut(speed(take("broom")[::-1], .62, .8), .28, .94, .06), -15, -7), 0, 0), (cut(speed(take("broom"), .92), 0, .7, .3), .70, 0),
                                (speed(ship("enemies/oar_sweep"), .75), .68, -3)),
    # Held up high, the wood complaining; down at 0.85 s.
    "keeper_beat": lambda: mix((ramp(creak(.1, 1.0, .85, 1.25), -14, -3), 0, -4), (ramp(rustle(.8, .7, 1.1, 500), -18, -8), 0, -4),
                               (thump(.8, 11, .6), .85, 0), (knock(0, .7, .2), .85, -2), (cut(speed(take("broom"), 1.1), 0, .35, .25), .86, -7)),
    # The pole slides out through its hand, the cone squeals; lamp_cap when it is on.
    "keeper_cap": lambda: cut(mix((ramp(throb(dust(1.0, 250, 2200, seed=16), 9, 22, .5), -14, -2), 0, -3), (ramp(band(squeal(1.0, 300, 820, .012, 17), 220, 6000), -16, -3), 0, -5),
                                  (creak(.6, 1.3, .9, 1.2), .05, -11)), 0, 1.0, .04),
    # Two corners, and up: rises for two seconds (all of the quick one), then stands taut.
    "keeper_sheet_up": lambda: cut(mix((ramp(rustle(2.0, .6, 1.25), -16, -1), 0, 0), (rustle(.62, 1.25, 1.3), 1.97, -2),
                                       (ramp(song([(0, 2.0, "D4"), (.7, 1.0, "A4"), (1.4, 1.2, "D5")], 2.6), -14, -2), 0, -9),
                                       (ramp(band(speed(take("creak"), .6, .8), 180, 5000), -12, -2), .1, -9),
                                       (throb(dust(.6, 200, 1200, seed=18), 14, 20, .7), 2.0, -9)), 0, 2.6, .05),
    # All over the room at once.
    "keeper_sheet_fall": lambda: mix((thump(.62, 12, .9), 0, 0), (thump(1.0, 9, .4), .03, -3),
                                     (fade_out(speed(band(take("sheet_billow"), 200, 7000)[int(.12 * SR):], .85, .55), .8), .02, -3),
                                     (fade_out(dust(1.3, 200, 1800, 0, -26, 19), .4), .05, -8)),
    # Shaken once to loosen it, and hard: the mothball flies at 0.50 s.
    "keeper_shake": lambda: mix((ramp(rustle(.48, 1.0, 1.7), -14, -5), 0, 0), (cut(speed(take("sheet_snap"), 1.25), .05, .3, .1), .46, 0),
                                (cut(ship("enemies/splicer_snap"), 0, .2, .12), .5, -6), (cut(take("buttons"), .13, .3, .1), .54, -13)),
    # Half a second of bristles stamped straight, then stroke upon stroke across the room.
    "keeper_clean": lambda: mix((clicks((0, .17, .33), mix((cut(speed(take("broom"), 1.6), 0, .12, .06), 0, 0), (knock(0, 1.1, .12), 0, -3)), -8, -3), 0, 0),
                                *[(stroke(.27, 1.0 + .06 * i, i % 2), .55 + .29 * i, -.8 * i) for i in range(6)],
                                (ramp(band(speed(take("keys"), 1.1), 400), -2, -8), .55, -10), (ramp(band(speed(take("keys"), 1.2), 400), -4, -12), 1.3, -10)),
    # The sheet slides off for good, and there is the light: the head of the region's tune.
    "keeper_unveil": lambda: fade_out(cut(mix((ramp(rustle(.8, 1.3, .8), -6, 0), 0, 0), (thump(1.1, 7, .4), .8, -5),
                                              (bell_toy((.95, "D5", 0), (1.25, "F#5", -1), (1.4, "E5", -2), (1.55, "A5", 0), (1.55, "D4", -4), s=1.7), 0, 1),
                                              (fade_in(song([(0, 1.9, "D4")], 1.9), .5), .9, -9)), 0, 3.1), .9),
    # The broom goes over, the keys, the sheet over all of it; a last bar.
    "keeper_death": lambda: fade_out(cut(mix((ramp(creak(0, 1.4, 1.0, .6), 0, -6), 0, -2), (band(take("tumble"), 80), .55, -1), (band(take("keys"), 300), .85, -4),
                                             (thump(.8, 9, .6), 1.2, -1), (fade_out(speed(band(take("sheet_billow"), 250, 6000)[int(.12 * SR):], .8, .6), .8), 1.15, -7),
                                             (bell_toy((1.75, "F#5", 0), (2.05, "E5", -2), (2.4, "D5", -1), (2.4, "D4", -5), s=1.4), 0, 0)), 0, 3.4), .8),
    # --- mini-bosses ---
    # The rope takes its weight; under the tassel a hand-bell that is full of dust.
    "bellpull_wake": lambda: mix((ramp(creak(0, 1.0, 1.3, .9), -4, 0), 0, 0), (band(iron(523, .7, .35), 150, 1800), .5, -2), (band(iron(494, .8, .4), 150, 1800), .78, -3),
                                 (fade_out(dust(.5, 300, 2200, 0, -15, 20), .3), .5, -10)),
    # Wrings itself tight as a towel, lets go at 0.80 s: the fringe flies round for 0.9 s.
    "bellpull_own": lambda: mix((ramp(creak(0, 1.2, 1.1, 1.9), -13, -1), 0, 0), (ramp(rustle(.8, .9, 1.9, 500), -16, -4), 0, -3),
                                (ramp(throb(rustle(.95, 1.7, 1.3, 200), 9, 6, .85), 0, -9), .80, 0), (ramp(throb(dust(.95, 150, 900, seed=25), 9, 6, .85), 0, -9), .80, -2)),
    # Pulled down; far up the bell answers.
    "bellpull_rung": lambda: mix((ramp(speed(ship("enemies/splicer_tie"), 1.0, 1.4), -4, 0)[:int(.3 * SR)], 0, -4), (thump(1.3, 8, .25), .26, -3),
                                 (drive(iron(262, 1.8, 1.1), 3), .34, 0), (band(iron(262, 1.5, 1.0), None, 900), .68, -8)),
    "wingchair_wake": lambda: mix((drive(speed(creak(.1, 1.2, .7, .9), .9), 6), 0, 0), (clicks((.2, .38, .52), modes(.4, (190, 1, .5), (311, .7, .4), (523, .4, .3), (842, .3, .2), click=.1), -6, -3, (1, 1.25)), 0, -4),
                                  (thump(1.0, 7, .4), .7, -2)),
    # Its springs are drawn; off at 0.80 s, and the wings shut at 1.0 s.
    "wingchair_own": lambda: mix((ramp(creak(.1, 1.0, .9, 1.4), -12, -2), 0, -3), (clicks((.1, .28, .44, .58, .7), modes(.3, (190, 1, .4), (311, .7, .3), (523, .4, .2), (842, .3, .15), click=.1), -9, -3, (1, 1.5)), 0, -4),
                                 (ramp(rustle(.26, 1.4, 2.0), -4, 0), .78, -3), (thump(1.05, 10, .4), 1.0, 0), (knock(0, .75, .2), 1.0, -2), (knock(1, .8, .2), 1.06, -5)),
    "housemartlet_wake": lambda: mix((ramp(band(take("bird"), 110), 0, -7), 0, 0), (speed(ship("enemies/flyer_wing_flap"), .75), .45, 0), (cut(speed(take("broom"), 1.6), 0, .3, .2), .1, -10)),
    # Settles into its nest, muttering: twigs tucked in here and there.
    "housemartlet_own": lambda: mix((speed(ship("enemies/flyer_wing_flap"), .9), 0, -5), *[(speed(cut(band(take("bird"), 200), .1 * i, .1 * i + .13, .06), 1.5 - .1 * i), t, -5 - i) for i, t in enumerate((.3, .5, .78))],
                                    *[(stroke(.13, 1.5 + .1 * i, i % 2), .4 + .19 * i, -4 - i) for i in range(5)], (clicks((.55, .86, 1.12), knock(1, 1.9, .06), -9, -12), 0, 0)),
    # What it took comes out of its feathers: twigs, a button or two, a spoon.
    "housemartlet_drop": lambda: mix((speed(cut(band(take("bird"), 150), 0, .3, .1), 1.25), 0, -2), (cut(speed(take("broom"), 1.4), 0, .4, .25), .2, -4), (thump(1.7, 6, .18), .42, -3),
                                     (cut(take("buttons"), .1, .5, .2), .4, -4), (cut(tin(1.9, .3), 0, .3, .1), .55, -9)),
    "tallboy_wake": lambda: mix(*[(speed(band(take("drawer"), 110), 1.25 - .12 * i), .27 * i, -4 + 1.3 * i) for i in range(4)], (clicks((.1, .36, .62, .9), cut(tin(1.3, .12), 0, .1, .05), -9, -6), 0, 0),
                                (creak(.2, 1.1, .7), .1, -9)),
    # Rattles; the bottom drawer, the middle, the top at 0.70, 1.15 and 1.60 s, and the top one empties.
    "tallboy_own": lambda: mix((ramp(creak(.1, 1.0, 1.1, 1.5), -14, -3), 0, -3), (clicks(quicker(7, .64, .16), cut(tin(1.3, .12), 0, .1, .05), -14, -6), 0, 0),
                               *[(drawer(1 + .14 * i), t, 0) for i, t in enumerate((.70, 1.15, 1.60))],
                               (cut(take("buttons"), .05, .5, .25), 1.86, -5), (thump(1.5, 7, .25), 1.98, -4), (rustle(.3, 1.5, 1.1), 1.86, -9)),
    # The works clear their throat, and it strikes the half.
    "halfpast_wake": lambda: mix((clicks(quicker(10, .62, .12), tick(True), -10, -1, (.9, 1.2)), 0, 0), (ramp(throb(dust(.65, 400, 3000, seed=22), 24, 40, .7), -14, -3), 0, -7),
                                 (iron(587, 1.1, .7), .7, 0)),
    # Wound up click by click; the swing with its whole weight at 0.90 s.
    "halfpast_own": lambda: mix((clicks(quicker(11, .84, .14), mix((tick(True), 0, 0), (cut(tin(.7, .08), 0, .06, .03), 0, -5)), -11, -2, (.8, 1.25)), 0, 0), (ramp(throb(dust(.88, 300, 2200, seed=22), 18, 34, .7), -16, -5), 0, -6),
                                (fade_out(ship("enemies/mini_dusk_swing")[int(.45 * SR):], .15), .86, 0), (fade_out(iron(147, .7, .6), .3), 1.0, -13)),
    # Still for a moment at the end of its swing.
    "halfpast_tock": lambda: mix((tick(True), 0, 0), (cut(iron(880, .3, .25), 0, .28, .14), 0, -7)),
    # The telegraph's own; the blow through the air at 0.50 s.
    "mini_eaves_swing": lambda: mix((ramp(creak(.2, .9, 1.0, 1.5), -14, -2), 0, -5), (ramp(rustle(.5, .9, 1.7), -16, -4), 0, -4),
                                    (speed(ship("enemies/oar_sweep"), .9), .5, 0), (cut(speed(take("sheet_billow"), 1.5), .1, .5, .2), .5, -5)),
    "mini_eaves_fall": lambda: mix((thump(.75, 11, .7), 0, 0), (band(take("tumble"), 80)[int(.06 * SR):], .03, 0), (speed(band(take("tumble"), 150), .7), .3, -5),
                                   (ramp(creak(.3, 1.3, .8, .55), -2, -16), .5, -5), (grains(.8, 40, 1500, 5000, 1.5, 23), .3, -14)),
    # --- rare foes ---
    # A page turns by itself, many feet.
    "silverfish_idle": lambda: mix((clicks(quicker(14, .42, .05), cut(speed(ship("player/quiver_empty"), 1.9), 0, .03, .015), -9, 0, (.9, 1.2)), 0, 0),
                                   (fade_out(fade_in(dust(.35, 2500, 8000, seed=24), .1), .2), .25, -11)),
    "buttonjar_idle": lambda: mix((cut(take("buttons"), .05, .3, .1), 0, 0), (cut(speed(take("buttons"), 1.2), .12, .45, .2), .24, -4)),
    # Quite softly, to itself.
    "dinnergong_idle": lambda: fade_out(mix((band(modes(1.1, (196, 1, 1.4), (199, .5, 1.3), (311, .7, .9), (392, .6, 1.0), (547, .5, .7), (733, .35, .5), (1010, .2, .3), click=.08), 120, 2500), 0, 0),
                                            (band(modes(.8, (392, 1, .7), (311, .6, .7), (547, .5, .5), click=.05), 120, 2500), .5, -9)), .4),
    "rare_eaves_act": lambda: mix((speed(rustle(.3, 1.6, 2.4), 1.0), 0, -4), (bell_toy((.02, "A5", 0), (.1, "E6", 0), hard=.8, s=.35), 0, 0), (cut(tin(2.0, .1), 0, .08, .04), 0, -7)),
    "rare_eaves_fall": lambda: mix((thump(1.9, 5, .14), 0, -4), (cut(speed(take("buttons"), 1.1), .13, .6, .25), .02, 0), (bell_toy((.2, "D6", -6), hard=.5, s=.4), 0, 0)),
    # --- under the feet ---
    "footstep_wood_01": lambda: step(0),
    "footstep_wood_02": lambda: step(1),
    "footstep_wood_03": lambda: step(2),
}

# The moment each is meant for.
WHEN = {
    "light_on": "a timed shaft opens: its ledges bear", "light_going": "1.6 s before a light goes (warning; done by then)",
    "lamp_wake": "a wakelamp lights", "lamp_out": "a wakelamp burns out", "lamp_cap": "the cone is on the lamp (blow of Cap and Reach)",
    "dustkin_gather": "Tumble, wind-up from its start; rises for 0.5 s", "dustkin_roll": "Tumble, it rolls", "dustkin_death": "death",
    "douser_step": "a hop or step", "douser_cap": "Cap, wind-up from its start; rises for 1.2 s, then lamp_cap",
    "douser_drop": "Drop, from the start of the wind-up; the cone lands at 0.55 s", "douser_death": "death",
    "swathe_breath": "asleep, once in a while (its tell)", "swathe_billow": "Billow, wind-up from its start; rises for 0.6 s",
    "swathe_fall": "Billow, it comes down", "swathe_death": "death",
    "castor_run": "Run, from the start of the wind-up; off at 0.5 s", "castor_bounce": "off a wall or a beam's end", "castor_tip": "tips over", "castor_death": "death",
    "pincushion_swell": "Pins, wind-up from its start; rises for 0.6 s", "pincushion_pins": "the pins fly", "pincushion_death": "death",
    "quarterjack_raise": "Strike, arms up; the last 0.9 s before the stroke", "quarterjack_strike": "the stroke, on the clock", "quarterjack_death": "death",
    "keeper_wake": "the fight begins", "keeper_sweep": "Sweep, from the start of the wind-up; the broom at 0.70 s",
    "keeper_beat": "Beat, from the start of the wind-up; down at 0.85 s", "keeper_cap": "Reach, wind-up from its start; rises for 1.0 s, then lamp_cap",
    "keeper_sheet_up": "Cover, wind-up from its start; full at 2.0 s, holds to 2.6 s (phase 3: cut it off with the fall)", "keeper_sheet_fall": "Cover, the sheet lands",
    "keeper_shake": "Shake, from its start for each mothball; it flies at 0.50 s", "keeper_clean": "Spring Clean, from the start of the wind-up; off at 0.55 s, 2.3 s in all",
    "keeper_unveil": "phase 3: the sheet comes off", "keeper_death": "the end of the fight",
    "bellpull_wake": "wakes", "bellpull_own": "move c, from the start of the wind-up; the fringe flies from 0.80 to 1.7 s", "bellpull_rung": "pulled down the third time: the bell answers at 0.34 s", "wingchair_wake": "wakes",
    "wingchair_own": "move c, from the start of the wind-up; off at 0.80 s, the wings shut at 1.0 s", "housemartlet_wake": "wakes", "housemartlet_own": "move c, from the start of the wind-up: into its nest", "housemartlet_drop": "struck out of the air, or its nest scattered",
    "tallboy_wake": "wakes", "tallboy_own": "move c, from the start of the wind-up; the drawers at 0.70, 1.15 and 1.60 s, the top one empties at 1.9 s", "halfpast_wake": "wakes", "halfpast_own": "move c, from the start of the wind-up; the swing at 0.90 s", "halfpast_tock": "at each end of its swing",
    "mini_eaves_swing": "a mini-boss's telegraph; the blow at about 0.5 s", "mini_eaves_fall": "a mini-boss falls",
    "silverfish_idle": "what gives it away", "buttonjar_idle": "what gives it away", "dinnergong_idle": "what gives it away",
    "rare_eaves_act": "a rare foe bolts, opens or calls", "rare_eaves_fall": "a rare foe falls",
    "footstep_wood": "a step on boards", "ambience_eaves": "the region's bed",
}

# Loudness the short window level is pressed towards (build_minis.finish; its default is -14.5 here).
WANT = {n: -17.0 for n in ("light_on", "swathe_breath", "douser_step", "lamp_out", "footstep_wood_01", "footstep_wood_02", "footstep_wood_03")}
WANT |= {n: -16.0 for n in ("light_going", "lamp_wake", "silverfish_idle", "buttonjar_idle", "dinnergong_idle", "rare_eaves_act", "rare_eaves_fall", "halfpast_tock",
                            "keeper_unveil", "keeper_death")}

FOLDER = {n: "world" for n in ("light_on", "light_going", "lamp_wake", "lamp_out", "lamp_cap")} | {f"footstep_wood_0{i}": "player" for i in (1, 2, 3)}


def ambience():
    """Twenty seconds of the loft, a ring from the start: air that comes and goes under the tiles, the
    take of a quiet loft (without its rumble), and three creaks and a stir of cloth a long way off."""
    n, r = 20 * SR, rng(31)
    t = np.arange(n) / n
    f = np.fft.rfftfreq(n, 1 / SR)
    out = np.zeros((n, 2))

    def ring(x):
        """Noise without an end, so shaped."""
        return np.fft.irfft(np.fft.rfft(x) * (f > 70) / (1 + (f / 260) ** 1.6) / (1 + (f / 5000) ** 4), n)

    both = ring(r.standard_normal(n))
    for c in (0, 1):
        x = .6 * both + .8 * ring(r.standard_normal(n))
        out[:, c] = x / x.std() * (1 + .35 * np.sin(2 * np.pi * (2 * t + .3 * c)) + .15 * np.sin(2 * np.pi * (5 * t + .1)))
    # The take, its two good stretches faded in and out over the air.
    p = os.path.join(ROOT, "raw", "parts", "eaves_loft.mp3")
    y = np.frombuffer(subprocess.check_output(["ffmpeg", "-v", "error", "-i", p, "-ac", "2", "-ar", str(SR), "-f", "f32le", "-"]),
                      np.float32).reshape(-1, 2).astype(np.float64)
    far = []
    for at, a, b, g in ((1.0, .1, 3.4, 1.3), (8.5, 5.2, 11.8, 1.3)):
        z = np.stack([band(y[int(a * SR):int(b * SR), c], 160, 6000) for c in (0, 1)], 1)
        z = z / z.std() * np.hanning(len(z))[:, None] ** .5
        far.append((at, z, g, 0))
    for at, x, g, pan in ((4.6, creak(0, .8, .55, .45), 3.6, -.6), (11.8, creak(.6, 1.2, .7, .6), 3, .7), (17.2, creak(.2, .7, .5), 2.6, .1),
                          (14.6, fade_out(fade_in(rustle(1.1, .7, .55), .5), .6), 3.5, -.3)):
        # Far off: no treble, and the room after it.
        x = np.concatenate([band(x, 150, 1900), np.zeros(int(1.2 * SR))])
        h = r.standard_normal(int(1.1 * SR)) * 10 ** (-3 * np.arange(int(1.1 * SR)) / SR / 1.0)
        x = unit(x) + .8 * unit(np.fft.irfft(np.fft.rfft(x, 1 << 18) * np.fft.rfft(h, 1 << 18), 1 << 18)[:len(x)])
        far.append((at, x[:, None] * np.array([np.sqrt((1 - pan) / 2), np.sqrt((1 + pan) / 2)]), g, 0))
    for at, z, g, _ in far:
        out[(np.arange(len(z)) + int(at * SR)) % n] += z * g * (1 if z.std() < .9 else .6)
    # The knocks of the take rounded off: they would keep all the rest down.
    out = np.tanh(out / 5.5)
    return out / np.abs(out).max() * db(-12.5)


def put(man, name, row):
    at = [i for i, s in enumerate(man["sounds"]) if s["name"] == name]
    if at:
        man["sounds"][at[0]] = row
    else:
        man["sounds"].append(row)


def main(names):
    man = json.load(open(MANIFEST))
    for n in names or list(BUILD) + ["ambience_eaves_loop"]:
        if n == "ambience_eaves_loop":
            x = ambience()
            subprocess.run(["ffmpeg", "-y", "-v", "error", "-f", "f32le", "-ar", str(SR), "-ac", "2", "-i", "-", "-c:a", "libvorbis", "-q:a", "5",
                            os.path.join(SFX, "world", n + ".ogg")], input=x.astype("<f4").tobytes(), check=True)
            put(man, n, {"name": n, "path": f"res://assets/audio/sfx/world/{n}.ogg", "category": "world", "duration_s": round(len(x) / SR, 3),
                         "format": "ogg vorbis stereo 44.1kHz", "loop": True, "event": "ambience_eaves", "when": WHEN["ambience_eaves"],
                         "made_from": "a take and synthesis, by tools/audiogen/build_eaves.py"})
            continue
        x = finish(BUILD[n](), WANT.get(n, -14.5))
        folder = FOLDER.get(n, "enemies")
        with wave.open(os.path.join(SFX, folder, n + ".wav"), "wb") as w:
            w.setnchannels(1)
            w.setsampwidth(2)
            w.setframerate(SR)
            w.writeframes((x * 32767).astype("<i2").tobytes())
        event = n[:-3] if n[-3:-1] == "_0" else n
        put(man, n, {"name": n, "path": f"res://assets/audio/sfx/{folder}/{n}.wav", "category": folder,
                     "duration_s": round(len(x) / SR, 3), "format": "wav pcm16 mono 44.1kHz", "loop": False, "event": event,
                     "when": WHEN[event], "made_from": "takes, other sounds and synthesis, by tools/audiogen/build_eaves.py"})
        print(f"{n}: {len(x) / SR:.2f} s, {loudness(x):.1f} dB, over 250 Hz {loudness(band(x, 250)):.1f} dB")
    with open(MANIFEST, "w") as f:
        f.write(json.dumps(man, indent=1, ensure_ascii=False))


if __name__ == "__main__":
    main(sys.argv[1:])
