#!/usr/bin/env python3
"""Plays godot/data/tunes.json with the shipped instrument samples, the way the game does: the
nearest sample resampled by 2^(n/12), its loop for as long as a key is held, a release_ms fade
after key-up; plucked and struck notes ring on. For previews; nothing here ships.

Usage:
  render_tune.py TUNE PART [PART ...] -o out.wav|out.ogg [--bars FROM TO]
      PART is instrument[:bars late[:semitones up]], e.g. `lute fiddle:1 drum bars:0:12`.
      `drum` plays a plain accompaniment, `metronome` the beat.
  render_tune.py --check     # tunes.json: format, and each tune against itself one bar later
"""
import json, os, subprocess, sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import measure as M  # noqa: E402

SR = M.SR
TUNES = os.path.join(M.ROOT, "godot", "data", "tunes.json")
LADDER = (0, 2, 4, 7, 9)     # C D E G A
MIX = 0.6                    # headroom for several voices at once
# (beat, stroke) over two bars.
DRUM = ((0, 0), (1.5, 2), (2, 1), (3, 2), (3.5, 2), (4, 0), (5, 2), (5.5, 2), (6, 1), (7, 3), (7.5, 5))
# Pitch classes a second apart (or its inversions) grate on a strong beat.
CLASH = {1, 2, 10, 11}


def load_tunes():
    with open(TUNES) as f:
        return {t["id"]: t for t in json.load(f)["tunes"]}


def semitone(step):
    return 12 * (step // 5) + LADDER[step % 5]


class Kit:
    """The shipped samples."""

    def __init__(self):
        self.man, self.wavs = M.load_instruments(), {}

    def note(self, name, midi, held):
        """One note held for `held` seconds."""
        ins = self.man[name]
        s = M.nearest(ins["samples"], midi)
        if s["path"] not in self.wavs:
            self.wavs[s["path"]] = M.read_wav(M.res_path(s["path"]))
        x, loop = self.wavs[s["path"]]
        rate = 2 ** ((midi - s["midi"]) / 12)
        if loop:
            fade = int(ins["release_ms"] / 1000 * SR)
            pos = np.arange(int(held * SR) + fade) * rate
            a, b = loop
            pos = np.where(pos < b, pos, a + (pos - a) % (b - a))
            env = np.ones(len(pos))
            env[-fade:] = np.linspace(1, 0, fade)
        else:
            pos, env = np.arange(int((len(x) - 1) / rate)) * rate, 1.0
        # Cubic interpolation between samples, as the engine's mixer does.
        i = pos.astype(int)
        p = np.concatenate([[0.0], x, np.zeros(3)])
        f = pos - i
        y0, y1, y2, y3 = p[i], p[i + 1], p[i + 2], p[i + 3]
        y = y1 + 0.5 * f * (y2 - y0 + f * (2 * y0 - 5 * y1 + 4 * y2 - y3 + f * (3 * (y1 - y2) + y3 - y0)))
        return y * env * 10 ** (ins["gain_db"] / 20)


def events(tune, name, late=0.0, up=0):
    """[(beat, length, instrument, midi)] of one part."""
    beats = tune["bars"] * 4
    if name == "drum":
        return [(b + at, 0, name, k) for b in range(0, beats, 8) for at, k in DRUM if b + at < beats]
    if name == "metronome":
        return [(b, 0, name, 0 if b % 4 == 0 else 1) for b in range(beats)]
    base = M.load_instruments()[name]["base"] + up
    return [(b + 4 * late, n, name, base + semitone(s)) for b, n, s in tune["notes"]]


def mix(kit, evs, bpm, first=0.0, last=1e9):
    """Mixes the events that start in beats [first, last)."""
    beat = 60.0 / bpm
    evs = [e for e in evs if first <= e[0] < last]
    out = np.zeros(int(SR * (beat * (max(e[0] + e[1] for e in evs) - first) + 5)))
    for b, n, name, midi in evs:
        y = kit.note(name, midi, n * beat)
        i = int(round((b - first) * beat * SR))
        out[i:i + len(y)] += y[:len(out) - i] * MIX
    loud = np.nonzero(np.abs(out) > 3e-4)[0]
    return out[:loud[-1] + 1]


def write(path, x):
    cmd = ["ffmpeg", "-y", "-v", "error", "-f", "f32le", "-ar", str(SR), "-ac", "1", "-i", "-"]
    cmd += ["-c:a", "libvorbis", "-q:a", "6"] if path.endswith(".ogg") else ["-c:a", "pcm_s16le"]
    subprocess.run(cmd + [path], input=np.asarray(x, np.float32).tobytes(), check=True)


# --- checks ---------------------------------------------------------------------------------

def sounding(notes, beat):
    return next((s for b, n, s in notes if b <= beat < b + n), None)


def round_report(tune):
    """The tune over itself one bar later. Counts of clashes on strong beats (1 and 3), on beats
    2 and 4 and on the half beats, and of consonant and lone / silent beats."""
    r = {"strong": 0, "weak": 0, "off": 0, "consonant": 0, "alone": 0}
    late = [[b + 4, n, s] for b, n, s in tune["notes"]]
    for i in range(0, 8 * (tune["bars"] + 1)):
        a, b = sounding(tune["notes"], i / 2), sounding(late, i / 2)
        if a is None or b is None:
            r["alone"] += i % 2 == 0
        elif (semitone(a) - semitone(b)) % 12 in CLASH:
            r["strong" if i % 4 == 0 else "weak" if i % 2 == 0 else "off"] += 1
        else:
            r["consonant"] += i % 2 == 0
    return r


def tune_problems(t):
    bad = []
    if set(t) != {"id", "name", "line", "bpm", "bars", "level", "notes"}:
        bad.append("wrong fields")
    if not t["id"].isascii() or not t["id"].replace("_", "").isalnum() or t["id"] != t["id"].lower():
        bad.append("bad id")
    if len(t["line"]) > 80:
        bad.append(f"line of {len(t['line'])} characters")
    if t["bpm"] not in (72, 96, 120) or not 8 <= t["bars"] <= 16 or not 1 <= t["level"] <= 3:
        bad.append("bpm, bars or level out of range")
    end = 0
    for b, n, s in t["notes"]:
        if b < end or n <= 0 or (4 * b) % 1 or (4 * n) % 1 or not isinstance(s, int) or not 0 <= s <= 16:
            bad.append(f"bad note at beat {b}")
        end = b + n
    if end > 4 * t["bars"] or end <= 4 * (t["bars"] - 1):
        bad.append(f"ends at beat {end}")
    steps = [s for _, _, s in t["notes"]]
    if sum(4 <= s <= 13 for s in steps) < 0.8 * len(steps):
        bad.append("mostly outside steps 4..13")
    r = round_report(t)
    if r["strong"]:
        bad.append(f"{r['strong']} clashes on strong beats as a round")
    return bad


def check():
    bad = 0
    print(f"{'tune':22} bpm bars lvl notes range  clashes: strong weak half-beats  consonant beats")
    for t in load_tunes().values():
        r, steps = round_report(t), [n[2] for n in t["notes"]]
        print(f"{t['id']:22} {t['bpm']:3} {t['bars']:4} {t['level']:3} {len(steps):5} {min(steps):2}-{max(steps):<2} "
              f"{r['strong']:15} {r['weak']:4} {r['off']:10} {r['consonant']:10}")
        for p in tune_problems(t):
            print("  " + p)
            bad += 1
    return 1 if bad else 0


def main(argv):
    if argv == ["--check"]:
        return check()
    parts, out, bars = [], None, None
    it = iter(argv)
    for a in it:
        if a == "-o":
            out = next(it)
        elif a == "--bars":
            bars = int(next(it)), int(next(it))
        else:
            parts.append(a)
    if len(parts) < 2 or not out:
        sys.exit(__doc__)
    tune = load_tunes()[parts[0]]
    evs = []
    for p in parts[1:]:
        name, late, up = (p.split(":") + ["0", "0"])[:3]
        evs += events(tune, name, float(late), int(up))
    span = (4 * bars[0], 4 * bars[1]) if bars else (0, 1e9)
    x = mix(Kit(), evs, tune["bpm"], *span)
    peak = np.abs(x).max()
    write(out, x)
    print(f"{out}: {len(x) / SR:.1f} s, peak {M.db(peak):.1f} dBFS{' CLIPS' if peak > 1 else ''}")
    return 1 if peak > 1 else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
