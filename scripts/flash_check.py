#!/usr/bin/env python3
"""Counts flashes in a recording of the game, after WCAG 2.3.1 (three flashes or below threshold).

    scripts/flash_check.py fight.avi [more.avi ...] [--limit=3] [--fps=30] [--csv=out.csv]
    scripts/flash_check.py frames_dir/              (PNG or JPEG files in name order)

To make a recording (the game's clock runs with the frames, however slow the machine is):

    xvfb-run -a -s "-screen 0 1280x720x24" godot --rendering-driver opengl3 --path godot \\
        --resolution 640x360 --fixed-fps 30 --write-movie /tmp/fight.avi -- \\
        --solo --bot --fight --kit-bot --learn-all --kindle-full --invulnerable --zone=wraith_arena --seed=7

What is counted, on blocks of 4x4 pixels of the 640x360 picture:
- a change: relative luminance goes up or down by 0.10 or more and the darker end is under 0.80
  (red: a saturated red comes or goes);
- a large change: 25 % or more of any window of a third by a third of the view (341x256 of
  1024x768) changes the same way within a tenth of a second;
- a flash: a pair of opposite large changes. More than three in any second fails.
The same with 10 % of the window is printed as well: not a limit, but it shows a difference sooner.

This is an approximation, not a certified test. Exit code 1 if a recording has more than --limit
flashes in a second. Needs numpy and Pillow; about 10 s for a minute of film.
"""
from __future__ import annotations

import io
import mmap
import os
import struct
import sys

import numpy as np
from PIL import Image

W, H = 160, 90
WIN_W, WIN_H = W // 3, H // 3
AREA = 0.25
SMALL_AREA = 0.10
SMOOTH = 0.1  # seconds within which changes the same way are one


def avi_frames(path):
    """The pictures of an MJPEG .avi as Godot writes it, and its frame rate."""
    with open(path, "rb") as f:
        data = mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ)
    at = data.find(b"avih")
    if data[:4] != b"RIFF" or at < 0:
        raise SystemExit(f"{path}: not an .avi")
    fps = 1e6 / max(struct.unpack_from("<I", data, at + 8)[0], 1)

    def frames():
        # (From chunk to chunk: a picture may hold any bytes.)
        pos = data.find(b"movi") + 4
        while pos + 8 <= len(data):
            tag, size = data[pos:pos + 4], struct.unpack_from("<I", data, pos + 4)[0]
            if tag in (b"00dc", b"00db"):
                yield Image.open(io.BytesIO(data[pos + 8:pos + 8 + size]))
            elif not tag[:2].isdigit():
                return
            pos += 8 + size + (size & 1)
    return frames(), fps


def dir_frames(path):
    names = sorted(n for n in os.listdir(path) if n.lower().endswith((".png", ".jpg", ".jpeg")))
    return (Image.open(os.path.join(path, n)) for n in names)


def small(im):
    im.draft("RGB", (W * 2, H * 2))
    return np.asarray(im.convert("RGB").resize((W, H), Image.BOX))


LINEAR = np.array([c / 12.92 if c <= .04045 else ((c + .055) / 1.055) ** 2.4 for c in np.arange(256) / 255])


class Changes:
    """Follows each block's extremes and says which ones just went up or down by `step`."""

    def __init__(self, step):
        self.step, self.lo = step, None

    def feed(self, v, dark=None):
        if self.lo is None:
            self.lo, self.hi, self.way = v.copy(), v.copy(), np.zeros(v.shape, np.int8)
        self.lo, self.hi = np.minimum(self.lo, v), np.maximum(self.hi, v)
        up = (v - self.lo >= self.step) & (self.way <= 0)
        down = (self.hi - v >= self.step) & (self.way >= 0)
        if dark is not None:
            up &= self.lo < dark
            down &= v < dark
        down &= ~up
        self.way[up], self.way[down] = 1, -1
        for m in (up, down):
            self.lo[m] = self.hi[m] = v[m]
        return up, down


def worst_window(m):
    """Largest share of any window that is set."""
    s = np.zeros((H + 1, W + 1), np.int32)
    s[1:, 1:] = np.cumsum(np.cumsum(m, 0), 1)
    a = s[WIN_H:, WIN_W:] - s[:-WIN_H, WIN_W:] - s[WIN_H:, :-WIN_W] + s[:-WIN_H, :-WIN_W]
    return a.max() / (WIN_W * WIN_H)


def analyse(frames, fps):
    """{kind: (up shares, down shares)} per frame for `general` and `red`."""
    lum, red = Changes(.10), Changes(20 / 320)
    keep = max(1, round(SMOOTH * fps))
    recent, out = [], {"general": ([], []), "red": ([], [])}
    for im in frames:
        rgb = LINEAR[im if isinstance(im, np.ndarray) else small(im)]
        u, d = lum.feed(rgb @ [.2126, .7152, .0722], .8)
        r, g, b = rgb[..., 0], rgb[..., 1], rgb[..., 2]
        pure = np.where(r / (r + g + b + 1e-6) >= .8, np.clip(r - g - b, 0, 1), 0)
        ru, rd = red.feed(pure)
        recent = (recent + [(u, d, ru, rd)])[-keep:]
        for i, shares in enumerate((*out["general"], *out["red"])):
            shares.append(worst_window(np.any([x[i] for x in recent], 0)))
    return out


def changes(shares, area):
    """Frames at which large changes happen, each opposite to the one before."""
    out, last = [], 0
    for i, (u, d) in enumerate(zip(*shares)):
        way = 1 if u >= area and u >= d else -1 if d >= area else 0
        if way and way != last:
            out.append(i)
            last = way
    return out


def worst_second(at, fps):
    """(flashes, start in seconds) of the second with most of them."""
    best = (0.0, 0.0)
    for i in at:
        n = sum(1 for x in at if i <= x < i + fps) / 2
        if n > best[0]:
            best = (n, i / fps)
    return best


def report(name, shares, fps, limit):
    """Prints the numbers of one recording; whether it passes."""
    n = len(shares["general"][0])
    secs = n / fps
    ok = True
    print(f"{name}: {n} frames, {secs:.1f} s")
    for kind in ("general", "red"):
        for area in (AREA, SMALL_AREA):
            at = changes(shares[kind], area)
            worst, t = worst_second(at, fps)
            bad = area == AREA and worst > limit
            ok &= not bad
            print(f"  {kind:8} over {area:4.0%} of the window: worst second {worst:.1f} flashes (t={t:.1f} s), "
                  f"{len(at) / 2 / max(secs / 60, 1e-6):.0f} a minute{'  TOO MANY' if bad else ''}")
    print(f"  largest change: {max(map(max, shares['general'])):.0%} of the window")
    return ok


def main(argv):
    opts = dict(a[2:].split("=", 1) for a in argv if a.startswith("--") and "=" in a)
    paths = [a for a in argv if not a.startswith("--")]
    if not paths or "--help" in argv:
        print(__doc__)
        return 2
    ok = True
    for p in paths:
        fps = float(opts.get("fps", 30))
        if os.path.isdir(p):
            frames = dir_frames(p)
        else:
            frames, fps = avi_frames(p)
        shares = analyse(frames, fps)
        if not shares["general"][0]:
            print(f"{p}: no pictures")
            ok = False
            continue
        ok &= report(p, shares, fps, float(opts.get("limit", 3)))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
