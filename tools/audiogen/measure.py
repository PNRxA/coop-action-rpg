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
  measure.py --instruments   # the playable instruments: tuning, start, loop, loudness, ranges

Needs ffmpeg / ffprobe and numpy. Looping assets: names ending in `_loop`, plus every music
track (they loop in game).
"""
import json, os, struct, subprocess, sys, tempfile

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
    # Notes stack up into chords, so they are quieter than one-shots; check_instruments() has more.
    "instruments": ((0.05, 4.0), (-24.0, -3.0), (-45.0, -14.0), 0.002),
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
    if rel.startswith("instruments/"):
        return "instruments"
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


# --- Playable instruments (instruments.py) ---------------------------------------------------

INSTRUMENT_DIR = os.path.join(AUDIO, "instruments")
PITCH_CENTS_MAX = 5.0        # a sample against equal temperament, A4 = 440
PAIR_CENTS_MAX = 8.0         # two instruments playing the same note
RESAMPLE_MAX = 2             # semitones from a note to the nearest sample
RANGE = 38                   # semitones above the base: step 16 of the pentatonic ladder
LOUDNESS_SPREAD_MAX = 3.0    # LU between any two pitched samples
INSTRUMENT_PEAK_MAX = -3.0
START_MAX = 0.002            # s until the first sample above -40 dB of the file's peak
RISE_MAX = {"ring": 0.015, "drum": 0.015, "hold": 0.030}  # s until half the attack level
LOOP_MIN = 0.98


def read_wav(path):
    """(samples as floats, smpl loop (start, end) or None) of a mono 16-bit WAV. The end is the
    first sample after the loop, as Godot reads it."""
    with open(path, "rb") as f:
        b = f.read()
    assert b[:4] == b"RIFF" and b[8:12] == b"WAVE", path
    i, x, loop = 12, None, None
    while i + 8 <= len(b):
        tag, size = b[i:i + 4], struct.unpack("<I", b[i + 4:i + 8])[0]
        c = b[i + 8:i + 8 + size]
        if tag == b"fmt ":
            assert struct.unpack("<HHI", c[:8]) == (1, 1, SR) and c[14:16] == b"\x10\0", path
        elif tag == b"data":
            x = np.frombuffer(c, "<i2") / 32768.0
        elif tag == b"smpl" and struct.unpack("<I", c[28:32])[0]:
            loop = struct.unpack("<II", c[44:52])
        i += 8 + size + size % 2
    return x, loop


def k_weight(x):
    """The K-weighting filter of BS.1770 (treble shelf, low cut)."""
    n = 1 << int(np.ceil(np.log2(len(x) + SR // 4)))
    z = np.exp(-2j * np.pi * np.arange(n // 2 + 1) / n)
    k = np.tan(np.pi * 1681.974450955533 / SR)
    q, vh = 0.7071752369554196, 10 ** (3.999843853973347 / 20)
    vb, a0 = vh ** 0.4996667741545416, 1 + k / q + k * k
    h = ((vh + vb * k / q + k * k) + 2 * (k * k - vh) * z + (vh - vb * k / q + k * k) * z * z) / (
        a0 + 2 * (k * k - 1) * z + (1 - k / q + k * k) * z * z)
    k, q = np.tan(np.pi * 38.13547087602444 / SR), 0.5003270373238773
    a0 = 1 + k / q + k * k
    h = h * (1 - 2 * z + z * z) / (1 + 2 * (k * k - 1) / a0 * z + (1 - k / q + k * k) / a0 * z * z)
    return np.fft.irfft(np.fft.rfft(x, n) * h, n)[:len(x)]


def note_loudness(x):
    """How loud a note starts: the loudest 400 ms (momentary LUFS) of the file."""
    w = int(0.4 * SR)
    y = np.concatenate([k_weight(x), np.zeros(max(0, w - len(x)))])
    c = np.concatenate([[0.0], np.cumsum(y ** 2)])
    return -0.691 + 10 * np.log10(max((c[w:] - c[:-w]).max() / w, 1e-12))


def rough_pitch(x):
    """The period with the first clear autocorrelation peak: right octave, a few cents off."""
    n = 1 << int(np.ceil(np.log2(2 * len(x))))
    ac = np.fft.irfft(np.abs(np.fft.rfft(x - x.mean(), n)) ** 2, n)[:SR // 60]
    e = np.concatenate([[0.0], np.cumsum((x - x.mean()) ** 2)])
    lag = np.arange(len(ac))
    ac = 2 * ac / (e[len(x) - lag] + e[-1] - e[lag] + 1e-12)
    peaks = [i for i in range(8, len(ac) - 1) if ac[i - 1] < ac[i] >= ac[i + 1]]
    top = max(ac[i] for i in peaks)
    i = next(i for i in peaks if ac[i] > 0.9 * top)
    a, b, c = ac[i - 1:i + 2]
    return SR / (i + 0.5 * (a - c) / (a - 2 * b + c))


def pitch(x, harmonics=5):
    """Fundamental in Hz of a steady or decaying note: the power-weighted mean frequency around
    each of the first harmonics, so vibrato and beating reeds average out. `harmonics=1` reads
    the lowest strong mode alone (bars, whose other modes are not harmonic)."""
    n = 1 << int(np.ceil(np.log2(len(x)))) + 2
    power = np.abs(np.fft.rfft((x - x.mean()) * np.hanning(len(x)), n)) ** 2
    freqs = np.arange(len(power)) * SR / n
    if harmonics == 1:
        strong = np.nonzero(power > 0.05 * power.max())[0]
        hi = strong[0]
        while power[hi + 1] > power[hi]:
            hi += 1
        f = freqs[hi]
    else:
        f = rough_pitch(x)
    for _ in range(12):
        num = den = 0.0
        for h in range(1, harmonics + 1):
            half = max(8.0, 0.035 * h * f)
            lo, hi = int((h * f - half) * n / SR), int((h * f + half) * n / SR) + 1
            if hi >= len(power):
                break
            p = power[lo:hi]
            num += (p * freqs[lo:hi]).sum() / h
            den += p.sum()
        f = num / den
    return f


def midi_hz(m):
    return 440.0 * 2 ** ((m - 69) / 12)


def cents(f, ref):
    return 1200 * np.log2(f / ref)


def start_times(x, kind):
    """(s to the first sample above -40 dB of the peak, s to half the attack level: the largest
    5 ms RMS of the first 0.3 s)."""
    first = np.nonzero(np.abs(x) > 0.01 * np.abs(x).max())[0][0] / SR
    w = int(0.005 * SR)
    c = np.concatenate([[0.0], np.cumsum(np.concatenate([np.zeros(w - 1), x[:int(0.3 * SR)]]) ** 2)])
    env = np.sqrt((c[w:] - c[:-w]) / w)
    if kind == "hold":  # a low note's 5 ms RMS ripples: judge by its usual level
        level = np.percentile(env, 90)
    else:
        level = env.max()
    return first, np.nonzero(env >= 0.5 * level)[0][0] / SR


def t60(x):
    """Decay time from the slope of the level between 50 ms and the last clear 40 dB."""
    w = int(0.02 * SR)
    e = np.array([10 * np.log10((x[i:i + w] ** 2).mean() + 1e-12) for i in range(0, len(x) - w, w)])
    p = int(e.argmax())
    keep = [i for i in range(p + 1, int(len(e) * 0.6)) if e[i] > e[p] - 40]
    if len(keep) < 4:
        return None
    return -60 / (np.polyfit(np.array(keep) * w / SR, e[keep], 1)[0])


def centroid(x):
    s = np.abs(np.fft.rfft(x * np.hanning(len(x)))) ** 2
    return float((s * np.fft.rfftfreq(len(x), 1 / SR)).sum() / s.sum())


def load_instruments():
    with open(os.path.join(INSTRUMENT_DIR, "manifest.json")) as f:
        return json.load(f)["instruments"]


def res_path(p):
    return os.path.join(ROOT, "godot", p.removeprefix("res://"))


def measure_note(name, kind, midi, path):
    x, loop = read_wav(path)
    first, rise = start_times(x, kind)
    r = {"name": name, "kind": kind, "midi": midi, "duration": len(x) / SR, "loop": loop,
         "peak_db": db(np.abs(x).max()), "loudness": note_loudness(x), "first": first, "rise": rise,
         "dc": float(x.mean()), "end": float(np.abs(x[-32:]).max()), "problems": []}
    bad = r["problems"].append
    if kind != "drum":
        body = x[loop[0]:loop[1]] if loop else x[int(0.03 * SR):int(1.2 * SR)]
        r["hz"] = pitch(body, 1 if name == "bars" else 3 if kind == "ring" else 5)
        r["cents"] = cents(r["hz"], midi_hz(midi))
        r["centroid"] = centroid(x[:int(0.5 * SR)] if kind == "ring" else body)
        if abs(r["cents"]) > PITCH_CENTS_MAX:
            bad(f"{r['cents']:+.1f} cents")
    if kind == "ring":
        r["t60"] = t60(x)
    if r["peak_db"] > INSTRUMENT_PEAK_MAX:
        bad(f"peak {r['peak_db']:.1f} dBFS")
    if abs(r["dc"]) > 0.001:
        bad(f"DC {r['dc']:.4f}")
    if first > START_MAX:
        bad(f"starts after {first * 1000:.1f} ms")
    if rise > RISE_MAX[kind]:
        bad(f"half level after {rise * 1000:.0f} ms")
    if kind == "hold":
        if not loop or not 0 < loop[0] < loop[1] < len(x):
            bad("no loop in the smpl chunk")
        else:
            s, e = loop
            r["seam_jump"], r["seam_db"] = seam(x[s:e])
            # Past its end the file goes on as the loop began, and the step over the seam is no
            # bigger than steps inside it.
            tail = np.abs(x[e:] - x[s:s + len(x) - e]).max()
            step = abs(x[s] - x[e - 1]) / np.abs(np.diff(x[s:e])).max()
            if r["seam_jump"] > SEAM_JUMP_MAX or r["seam_db"] > SEAM_DB_MAX or tail > 1e-4 or step > 1:
                bad(f"loop seam: jump {r['seam_jump']:.2f}, {r['seam_db']:.1f} dB")
            if (e - s) / SR < LOOP_MIN:
                bad(f"loop of {(e - s) / SR:.2f} s")
    else:
        if loop:
            bad("loops")
        if r["end"] > 0.001:
            bad("cut off before silence")
    return r


def nearest(samples, midi):
    return min(samples, key=lambda s: (abs(s["midi"] - midi), s["midi"]))


def check_instruments():
    """(measurements, problems) for everything in the instruments folder."""
    man, rows, bad = load_instruments(), [], []
    listed = set()
    for name, ins in man.items():
        for s in ins["samples"]:
            p = res_path(s["path"])
            listed.add(os.path.relpath(p, INSTRUMENT_DIR))
            if not os.path.exists(p):
                bad.append(f"{s['path']} is in the manifest but not on disk")
                continue
            r = measure_note(name, ins["kind"], s["midi"], p)
            rows.append(r)
            bad += [f"{name}_{s['midi']}: {q}" for q in r["problems"]]
        if ins["kind"] != "drum":
            for m in range(ins["base"], ins["base"] + RANGE + 1):
                if abs(nearest(ins["samples"], m)["midi"] - m) > RESAMPLE_MAX:
                    bad.append(f"{name}: note {m} has no sample within {RESAMPLE_MAX} semitones")
    disk = {os.path.relpath(os.path.join(d, f), INSTRUMENT_DIR)
            for d, _, fs in os.walk(INSTRUMENT_DIR) for f in fs if f.endswith((".wav", ".ogg"))}
    bad += [f"{f} is on disk but not in the manifest" for f in sorted(disk - listed)]
    # Any two instruments on the same note, each playing it from its own nearest sample.
    off = {(r["name"], r["midi"]): r["cents"] for r in rows if "cents" in r}
    pitched = [k for k, v in man.items() if v["kind"] != "drum"]
    for i, a in enumerate(pitched):
        for b in pitched[i + 1:]:
            lo = max(man[a]["base"], man[b]["base"])
            for m in range(lo, min(man[a]["base"], man[b]["base"]) + RANGE + 1):
                d = off[a, nearest(man[a]["samples"], m)["midi"]] - off[b, nearest(man[b]["samples"], m)["midi"]]
                if abs(d) > PAIR_CENTS_MAX:
                    bad.append(f"{a} and {b} are {abs(d):.1f} cents apart on note {m}")
    loud = [r["loudness"] + man[r["name"]]["gain_db"] for r in rows if r["kind"] != "drum"]
    if max(loud) - min(loud) > LOUDNESS_SPREAD_MAX:
        bad.append(f"pitched notes are {max(loud) - min(loud):.1f} LU apart")
    return rows, bad


def print_instruments():
    rows, bad = check_instruments()
    print(f"{'sample':14} {'cents':>6} {'peak':>6} {'LUFS':>6} {'start':>7} {'half':>7} {'dur':>5} "
          f"{'T60':>5} {'centroid':>9}  loop")
    for r in rows:
        f = lambda k, w, p: f"{r[k]:{w}.{p}f}" if r.get(k) is not None else " " * w  # noqa: E731
        s = f"{(r['loop'][1] - r['loop'][0]) / SR:.3f} s, {r['seam_jump']:.3f}/{r['seam_db']:.1f}dB" if r["loop"] else ""
        print(f"{r['name'] + '_' + str(r['midi']):14} {f('cents', 6, 2)} {r['peak_db']:6.1f} {r['loudness']:6.1f} "
              f"{r['first'] * 1000:5.1f}ms {r['rise'] * 1000:5.1f}ms {r['duration']:5.2f} {f('t60', 5, 2)} "
              f"{f('centroid', 6, 0)} Hz  {s}")
    print(f"\n{len(rows)} samples, worst tuning {max(abs(r.get('cents', 0)) for r in rows):.2f} cents, "
          f"{len(bad)} problems")
    for b in bad:
        print("  " + b)
    return 1 if bad else 0


def main(argv):
    only, out_json, do_fix = [], None, False
    it = iter(argv)
    for a in it:
        if a == "--json":
            out_json = next(it)
        elif a == "--instruments":
            return print_instruments()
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
