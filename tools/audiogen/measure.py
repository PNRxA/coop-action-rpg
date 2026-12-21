#!/usr/bin/env python3
"""Objective audio checks for every shipped sound and music track (no listening needed).

Per file: duration, sample peak (dBFS), loudness (integrated LUFS via ffmpeg's ebur128 for
anything >= 0.4 s, RMS dBFS for shorter clips), leading silence (below -50 dBFS) and, for
looping assets, the seam: how far the last sample jumps to the first (relative to the peak) and
how different the loudness of the last / first 30 ms is. Each category has target ranges
(TARGETS); anything outside is reported as an outlier.

Usage:
  measure.py                 # table of every file + outliers; exit 1 if any
  measure.py --json out.json # also write the measurements
  measure.py --fix           # trim leading silence of one-shots, crossfade bad loop seams
                             # (rewrites the files in place, same format)
  measure.py --only NAME ... # just these files (substring match on the path)

Needs ffmpeg / ffprobe and numpy. Looping assets: names ending in `_loop`, plus every music
track (they loop in game).
"""
import json, os, subprocess, sys, tempfile

import numpy as np

ROOT = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
AUDIO = os.path.join(ROOT, "godot", "assets", "audio")
SR = 44100
SILENCE_DB = -50.0

# category -> (duration s min/max, peak dBFS min/max, loudness min/max (LUFS or RMS dBFS),
#              lead silence max s). Short one-shots are peak-normalised to -1 dBFS by
# process.sh; ambience to -12; music to -16 LUFS.
TARGETS = {
    "player": ((0.05, 3.0), (-3.0, -0.5), (-34.0, -6.0), 0.03),
    "enemies": ((0.05, 3.5), (-3.0, -0.5), (-34.0, -8.0), 0.03),
    "abilities": ((0.05, 3.5), (-3.0, -0.5), (-34.0, -8.0), 0.03),
    "ui": ((0.03, 3.0), (-3.0, -0.5), (-36.0, -8.0), 0.03),
    "dialogue": ((0.02, 2.5), (-3.0, -0.5), (-36.0, -8.0), 0.03),
    "world": ((0.05, 4.0), (-3.0, -0.5), (-34.0, -8.0), 0.03),
    "professions": ((0.05, 3.0), (-3.0, -0.5), (-34.0, -8.0), 0.03),
    "loop": ((0.8, 30.0), (-3.0, -0.5), (-40.0, -10.0), None),
    "ambience": ((2.0, 60.0), (-14.0, -8.0), (-45.0, -20.0), None),
    "music": ((30.0, 400.0), (-6.0, -0.1), (-18.0, -14.0), None),
}
# Loop seam limits: the sample step at the seam as a share of the peak, and the loudness change
# (dB) between the last and the first 30 ms.
SEAM_JUMP_MAX = 0.25
SEAM_DB_MAX = 6.0
# Music crossfades at its loop point; a level jump bigger than this still reads as a cut.
MUSIC_SEAM_DB_MAX = 9.0
# The game's music loop crossfade (`godot/data/tuning.json` music.loop_crossfade, equal power)
# and the deepest dip (dB, short-term loudness through the simulated seam, against the level
# just before it) that may not be heard as the music dropping out.
LOOP_XFADE = 0.6
SEAM_DIP_DB_MAX = 4.0


# Reported but accepted (with the reason); the test fails on any other outlier.
ACCEPTED = {}


def decode(path, channels=1):
    raw = subprocess.check_output(["ffmpeg", "-v", "error", "-i", path, "-ac", str(channels),
                                   "-ar", str(SR), "-f", "f32le", "-"])
    x = np.frombuffer(raw, np.float32)
    return x.reshape(-1, channels) if channels > 1 else x


def probe(path):
    o = json.loads(subprocess.check_output(
        ["ffprobe", "-v", "error", "-show_entries", "stream=codec_name,channels,sample_rate",
         "-of", "json", path]))
    return o["streams"][0]


def probe_bitrate(path):
    o = json.loads(subprocess.check_output(
        ["ffprobe", "-v", "error", "-show_entries", "stream=bit_rate", "-of", "json", path]))
    try:
        return int(o["streams"][0]["bit_rate"])
    except (KeyError, ValueError, IndexError):
        return None


def lufs(path):
    out = subprocess.run(["ffmpeg", "-nostats", "-hide_banner", "-i", path, "-af", "ebur128",
                          "-f", "null", "-"], capture_output=True, text=True).stderr
    vals = [float(l.split("I:")[1].split("LUFS")[0]) for l in out.splitlines()
            if l.strip().startswith("I:") and "LUFS" in l]
    return vals[-1] if vals else None


def db(v):
    return 20 * np.log10(max(float(v), 1e-9))


def category(rel):
    name = os.path.basename(rel).rsplit(".", 1)[0]
    if rel.startswith("music/"):
        return "music"
    if name.endswith("_loop"):
        return "ambience" if rel.startswith("sfx/world/") else "loop"
    return rel.split("/")[1] if rel.startswith("sfx/") else "world"


def music_loop_ends():
    """Music loop points (the game crossfades from `suggested_loop_end_s` into the top)."""
    m = json.load(open(os.path.join(AUDIO, "music", "manifest.json")))
    return {t["name"]: t.get("suggested_loop_end_s") for t in m.get("tracks", [])}


def music_loop_starts():
    """Where each track comes back in after its loop point (`loop_start_s`, default the top)."""
    m = json.load(open(os.path.join(AUDIO, "music", "manifest.json")))
    return {t["name"]: t.get("loop_start_s", 0.0) for t in m.get("tracks", [])}


def _dip(seq, ref):
    """How far (dB) the quietest 100 ms of `seq` falls below `ref`."""
    w = int(0.1 * SR)
    rms = lambda v: np.sqrt((v ** 2).mean()) + 1e-9  # noqa: E731
    return ref - min(db(rms(seq[i:i + w])) for i in range(0, len(seq) - w, w))


def seam_dip(x, end, start=0.0, xfade=LOOP_XFADE):
    """Simulates the game's loop: an equal-power crossfade of `xfade` s from `end` into
    `start`. Returns how far (dB) the short-term loudness (100 ms windows) through the seam
    and the following second falls below the level of the 3 s before the loop point."""
    sr = SR
    e, s0, n = int(end * sr), int(start * sr), int(xfade * sr)
    if e - n - sr < 0 or s0 + n + sr > len(x):
        return 0.0
    if n:
        t = np.linspace(0, np.pi / 2, n, dtype=np.float32)
        mixed = x[e - n:e] * np.cos(t) + x[s0:s0 + n] * np.sin(t)
    else:
        mixed = x[e:e]
    seq = np.concatenate([mixed, x[s0 + n:s0 + n + sr]])
    rms = lambda v: np.sqrt((v ** 2).mean()) + 1e-9  # noqa: E731
    ref = db(rms(x[max(0, e - n - 3 * sr):e - n]))
    return max(0.0, _dip(seq, ref))


def dip_baseline(x, end, xfade=LOOP_XFADE):
    """The same measure taken every 2 s inside the track (no seam): how deep the music dips
    on its own. A seam is judged by how much deeper than this it goes."""
    n = int(xfade * SR)
    rms = lambda v: np.sqrt((v ** 2).mean()) + 1e-9  # noqa: E731
    out = [_dip(x[int(p * SR):int(p * SR) + n + SR], db(rms(x[int(p * SR) - 3 * SR:int(p * SR)])))
           for p in np.arange(5.0, end - 3.0, 2.0)]
    return float(np.median(out)) if out else 0.0


def seam(x, end=None):
    """(jump as a share of the peak, loudness change in dB) across the loop point: the end of
    the file, or `end` seconds for music with a manifest loop point."""
    if end is not None:
        x = x[: int(end * SR)]
    pk = np.abs(x).max() + 1e-9
    n = int(0.03 * SR)
    tail, head = x[-n:], x[:n]
    jump = abs(float(x[-1]) - float(x[0])) / pk
    # Compare the step to what's normal between neighbouring samples near the seam.
    rms = lambda a: np.sqrt((a ** 2).mean()) + 1e-9
    return jump, abs(db(rms(tail)) - db(rms(head)))


def music_seam(x, end, start=0.0):
    """Music: the loudness change (dB) between the 0.5 s before the loop point and the first
    0.5 s after the loop start (the crossfade hides clicks, not a big level jump)."""
    if end is None:
        end = len(x) / SR
    n = int(0.5 * SR)
    a = x[max(0, int(end * SR) - n): int(end * SR)]
    b = x[int(start * SR):int(start * SR) + n]
    rms = lambda v: np.sqrt((v ** 2).mean()) + 1e-9
    return 0.0, abs(db(rms(a)) - db(rms(b)))


def measure(path):
    rel = os.path.relpath(path, AUDIO).replace(os.sep, "/")
    cat = category(rel)
    x = decode(path)
    dur = len(x) / SR
    pk = db(np.abs(x).max())
    loud = lufs(path) if dur >= 0.4 else None
    if loud is None or loud < -69:
        loud = db(np.sqrt((x ** 2).mean()))
        unit = "RMS"
    else:
        unit = "LUFS"
    above = np.nonzero(np.abs(x) > 10 ** (SILENCE_DB / 20))[0]
    lead = (above[0] / SR) if len(above) else dur
    looping = cat in ("loop", "ambience", "music")
    r = {"file": rel, "category": cat, "duration": round(dur, 3), "peak_db": round(float(pk), 1),
         "loudness": round(float(loud), 1), "unit": unit, "lead_silence": round(float(lead), 3),
         "loop": looping}
    if looping:
        end = None
        if cat == "music":
            end = music_loop_ends().get(os.path.basename(rel).rsplit(".", 1)[0])
            r["loop_end"] = end
            # The game crossfades ~1 s at the loop point: compare 0.5 s windows there.
        start = 0.0
        if cat == "music":
            start = music_loop_starts().get(os.path.basename(rel).rsplit(".", 1)[0], 0.0)
            r["loop_start"] = start
        j, d = seam(x, end) if cat != "music" else music_seam(x, end, start)
        r["seam_jump"] = round(float(j), 3)
        r["seam_db"] = round(float(d), 1)
        # Music as the game loops it (its crossfade from the loop end into the loop start):
        # how much deeper than the music's own dips the level falls through the seam (a drum
        # gap is not a seam). Short sfx loops and sparse ambience are judged by the seam
        # jump / level change above instead (too short for a baseline).
        r["seam_dip"] = 0.0
        if cat == "music":
            e_ = end if end is not None else len(x) / SR
            r["seam_dip"] = round(max(0.0, seam_dip(x, e_, start) - dip_baseline(x, e_)), 1)
    t = TARGETS.get(cat, TARGETS["world"])
    out = []
    if not t[0][0] <= dur <= t[0][1]:
        out.append(f"duration {dur:.2f}s not in {t[0]}")
    if not t[1][0] <= pk <= t[1][1]:
        out.append(f"peak {pk:.1f} dBFS not in {t[1]}")
    if not t[2][0] <= loud <= t[2][1]:
        out.append(f"loudness {loud:.1f} {unit} not in {t[2]}")
    if t[3] is not None and lead > t[3]:
        out.append(f"leading silence {lead * 1000:.0f} ms")
    lim = MUSIC_SEAM_DB_MAX if cat == "music" else SEAM_DB_MAX
    if cat == "music" and r.get("loop_end") is None:
        out.append("no loop point in the music manifest")
    if looping and (r["seam_jump"] > SEAM_JUMP_MAX or r["seam_db"] > lim):
        out.append(f"loop seam: jump {r['seam_jump']:.2f} of peak, {r['seam_db']:.1f} dB")
    if looping and r["seam_dip"] > SEAM_DIP_DB_MAX:
        out.append(f"loop seam dips {r['seam_dip']:.1f} dB below the track's own dips")
    r["outliers"] = out
    return r


def write_like(path, data, channels):
    """Writes float samples back in the file's own format (wav pcm16 / ogg vorbis)."""
    st = probe(path)
    with tempfile.NamedTemporaryFile(suffix=".f32", delete=False) as f:
        f.write(np.ascontiguousarray(data, np.float32).tobytes())
        tmp = f.name
    if path.endswith(".wav"):
        codec = ["-c:a", "pcm_s16le"]
    else:
        # Keep the source bit rate (music is ~192 kb/s; a plain -q 5 re-encode lost ~30%).
        br = probe_bitrate(path)
        codec = ["-c:a", "libvorbis"] + (["-b:a", str(br)] if br else ["-q:a", "6"])
    out = path + ".tmp" + os.path.splitext(path)[1]
    subprocess.check_call(["ffmpeg", "-y", "-v", "error", "-f", "f32le", "-ar", str(SR), "-ac",
                           str(channels), "-i", tmp, "-ar", str(st.get("sample_rate", SR))]
                          + codec + [out])
    os.replace(out, path)
    os.unlink(tmp)


def fix(path, r):
    st = probe(path)
    ch = int(st.get("channels", 1))
    x = decode(path, ch)
    mono = x if ch == 1 else x.mean(axis=1)
    done = []
    if not r["loop"] and r["lead_silence"] > TARGETS.get(r["category"], TARGETS["world"])[3]:
        above = np.nonzero(np.abs(mono) > 10 ** (SILENCE_DB / 20))[0]
        start = max(0, above[0] - int(0.002 * SR)) if len(above) else 0
        x = x[start:]
        done.append(f"trimmed {start / SR * 1000:.0f} ms")
    if r["peak_db"] > -0.1:
        # Over full scale (decoded vorbis overshoot): limit to -1 dBFS.
        x = x * (10 ** ((-1.0 - r["peak_db"]) / 20))
        done.append(f"gain {-1.0 - r['peak_db']:.1f} dB (peak over full scale)")
    if r["category"] != "music" and r["loop"] and (
            r.get("seam_jump", 0) > SEAM_JUMP_MAX or r.get("seam_db", 0) > SEAM_DB_MAX):
        # Equal-power crossfade of the last `n` samples into the first `n`; the result is `n`
        # samples shorter and loops seamlessly (its end flows into its start).
        n = min(int(0.25 * SR), len(x) // 4)
        t = np.linspace(0, np.pi / 2, n, dtype=np.float32)
        fin, fout = np.sin(t), np.cos(t)
        if ch > 1:
            fin, fout = fin[:, None], fout[:, None]
        head = x[:n] * fin + x[-n:] * fout
        x = np.concatenate([head, x[n:-n]])
        done.append(f"crossfaded {n / SR * 1000:.0f} ms seam")
    if done:
        write_like(path, x, ch)
    return done


def files(only):
    out = []
    for d, _, fs in os.walk(AUDIO):
        for f in fs:
            if f.endswith((".wav", ".ogg")):
                p = os.path.join(d, f)
                if not only or any(o in p for o in only):
                    out.append(p)
    return sorted(out)


def main(argv):
    only, out_json, do_fix = [], None, False
    it = iter(argv)
    for a in it:
        if a == "--json":
            out_json = next(it)
        elif a == "--fix":
            do_fix = True
        elif a == "--only":
            only = list(it)
        else:
            sys.exit(__doc__)
    rows = [measure(p) for p in files(only)]
    if do_fix:
        for r in rows:
            if r["outliers"]:
                done = fix(os.path.join(AUDIO, r["file"]), r)
                if done:
                    print(f"fixed {r['file']}: {', '.join(done)}")
        rows = [measure(p) for p in files(only)]
    print(f"{'file':52} {'cat':11} {'dur':>6} {'peak':>6} {'loud':>11} {'lead':>6} seam")
    for r in rows:
        s = f"{r['seam_jump']:.2f}/{r['seam_db']:.1f}dB" if r["loop"] else ""
        print(f"{r['file']:52} {r['category']:11} {r['duration']:6.2f} {r['peak_db']:6.1f} "
              f"{r['loudness']:6.1f} {r['unit']:4} {r['lead_silence'] * 1000:4.0f}ms {s}")
    bad = [r for r in rows if r["outliers"] and r["file"] not in ACCEPTED]
    ok = [r for r in rows if r["outliers"] and r["file"] in ACCEPTED]
    print(f"\n{len(rows)} files, {len(bad)} outliers, {len(ok)} accepted")
    for r in bad:
        print(f"  {r['file']}: " + "; ".join(r["outliers"]))
    for r in ok:
        print(f"  (accepted) {r['file']}: " + "; ".join(r["outliers"]) + f" - {ACCEPTED[r['file']]}")
    if out_json:
        with open(out_json, "w") as f:
            json.dump(rows, f, indent=1)
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
