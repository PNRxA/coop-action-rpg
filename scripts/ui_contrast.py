#!/usr/bin/env python3
"""Text contrast of the UI, measured on screenshots (docs/UI.md, "Contrast").

    python3 scripts/ui_contrast.py <gallery dir with the UI tour's PNGs> [--box=x,y,w,h]
        [--expect=contrast] [--smooth] [--colour=NAME:RRGGBB[:target]]

`--box` measures only that part of each capture, in 640x360 units (what an NPC says, a nameplate).

`--expect=contrast`: the captures were made with high contrast on; one that still shows the normal
text colours in quantity did not follow the option and fails.
`--smooth`: the plain typeface. Its edges are blends, so only the full-colour cores of the letters
count as text and the background is looked for past the blended pixels.
`--colour=me:ffffff:3` also measures a colour of your own: an outline, the marker (target 3:1).

For each text colour of the theme it finds the pixels drawn in exactly that colour (the
bitmap font has no anti-aliasing), looks at the background pixels around them (a 2-pixel ring,
minus other text pixels and the outline ink) and reports the WCAG contrast ratio against the
median and the worst (brightest or darkest, whichever is closer to the text) background. Works
on any capture, so HUD text over a lit zone is measured as the player sees it, lighting
included.

Targets: 4.5:1 for body text, 3:1 for dim / secondary text (median background); the worst
background is reported so lit spots behind HUD strips show up.
"""
from __future__ import annotations

import os
import re
import sys

import numpy as np
from PIL import Image

THEME = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "crates", "client", "src", "nodes", "theme.rs")
NAMES = {"text": "COL_TEXT", "dim": "COL_DIM", "accent": "COL_ACCENT", "hint": "COL_HINT", "good": "COL_GOOD",
         "bad": "COL_BAD", "key": "COL_KEY", "xp": "COL_XP", "chat": "COL_CHAT",
         "hc_text": "HC_TEXT", "hc_dim": "HC_DIM"}   # hc_*: Settings -> Access -> High contrast


def theme_colours():
    """The text colours, 0..255, read from nodes/theme.rs (`const NAME: Color = rgb(0xRRGGBB);`)."""
    with open(THEME) as f:
        consts = dict(re.findall(r"const (\w+): Color = rgb\(0x([0-9a-f]{6})\);", f.read()))
    return {k: tuple(int(consts[v][i:i + 2], 16) for i in (0, 2, 4)) for k, v in NAMES.items()}


COLOURS = theme_colours()
TARGET = {"text": 4.5, "dim": 3.0, "accent": 4.5, "hint": 4.5, "good": 3.0, "bad": 3.0,
          "key": 4.5, "xp": 3.0, "chat": 4.5, "hc_text": 7.0, "hc_dim": 4.5}


def lum(rgb):
    c = np.asarray(rgb, dtype=np.float64) / 255.0
    c = np.where(c <= 0.03928, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)
    return 0.2126 * c[..., 0] + 0.7152 * c[..., 1] + 0.0722 * c[..., 2]


def ratio(a, b):
    hi, lo = max(a, b), min(a, b)
    return (hi + 0.05) / (lo + 0.05)


def spread(m, r):
    """`m` grown by `r` pixels in every direction."""
    out = np.zeros_like(m)
    for dy in range(-r, r + 1):
        for dx in range(-r, r + 1):
            out |= np.roll(np.roll(m, dy, 0), dx, 1)
    return out


# Normal text in a capture that should have none, in pixels of the 640x360 design (a word has more).
STRAY = 60


def ignores_contrast(im):
    """What is wrong with a high-contrast capture: which normal text colours it still shows. Only
    letter-like marks count (a pixel or two wide in the design), not patches of the same colour in art."""
    k = max(1, round(im.shape[1] / 640))
    wrong = []
    for name in ("text", "dim"):
        m = np.all(np.abs(im - np.array(COLOURS[name])) <= 6, axis=-1)
        # (Taken away: everything thicker than a stem.)
        thick = 2 * k + 1
        core = m.copy()
        for d in range(1, thick):
            core &= np.roll(m, -d, 0) & np.roll(m, -d, 1) & np.roll(np.roll(m, -d, 0), -d, 1)
        n = int((m & ~spread(core, thick)).sum() / k / k)
        if n > STRAY:
            wrong.append(f"{n} px in the normal `{name}` colour")
    return ", ".join(wrong) or None


def measure(path, box=None, smooth=False):
    im = np.asarray(Image.open(path).convert("RGB")).astype(np.int16)
    if box:
        k = im.shape[1] / 640
        x, y, w, h = (int(v * k) for v in box)
        im = im[y:y + h, x:x + w]
    return measure_image(im, smooth)


def measure_image(im, smooth=False):
    out = {}
    all_text = np.zeros(im.shape[:2], bool)
    masks = {}
    for name, c in COLOURS.items():
        m = np.all(np.abs(im - np.array(c)) <= 6, axis=-1)
        masks[name] = m
        all_text |= m
    # A screen is either in normal or in high-contrast colours; the other set only matches art
    # (white glints, stars).
    hc = masks["hc_text"].sum() + masks["hc_dim"].sum() > masks["text"].sum() + masks["dim"].sum()
    for name, m in masks.items():
        if m.sum() < (15 if smooth else 40) or name in (("text", "dim") if hc else ("hc_text", "hc_dim")):
            continue
        ring = spread(m, 5) & ~spread(all_text, 3) if smooth else spread(m, 2) & ~all_text
        bg = im[ring]
        if len(bg) == 0:
            continue
        lb = lum(bg)
        # Outline ink (near-black) belongs to the glyph, not the background - unless nearly all of
        # the ring is that dark: then the text stands on a black surface.
        lit = lb > 0.004
        lb = lb[lit] if lit.mean() > 0.25 else lb
        lt = float(lum(np.array(COLOURS[name])))
        med = float(np.median(lb))
        worst = float(lb.max()) if lt < 0.5 else float(lb.min())
        # 95th percentile: a lit pixel or two must not decide it.
        p95 = float(np.percentile(lb, 95)) if lt >= 0.5 else float(np.percentile(lb, 5))
        out[name] = (ratio(lt, med), ratio(lt, p95), ratio(lt, worst), int(m.sum()))
    return out


def hint_card(path):
    """The hint card of a `hud_hint*` capture: (its rows as `measure` gives them, what is wrong).

    Its title is the only text in the hint colour on the HUD. It has to be there, right of the
    middle of the view (x >= 400 of 640), whatever the size of the capture."""
    im = np.asarray(Image.open(path).convert("RGB")).astype(np.int16)
    k = im.shape[1] / 640
    ys, xs = np.nonzero(np.all(np.abs(im - np.array(COLOURS["hint"])) <= 6, axis=-1))
    if len(xs) < 40:
        return {}, "no hint card"
    if xs.min() < 400 * k:
        return {}, f"hint colour at x = {xs.min() / k:.0f}, left of the card's place"
    # From the title's first pixel to the edge of the view, as tall as the tallest card.
    box = (slice(int(ys.min()), int(ys.min() + 170 * k)), slice(int(xs.min() - 2 * k), None))
    return measure_image(im[box]), None


def main():
    opts = dict(a[2:].split("=", 1) if "=" in a else (a[2:], "") for a in sys.argv[1:] if a.startswith("--"))
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    box = [float(v) for v in opts["box"].split(",")] if "box" in opts else None
    smooth, contrast = "smooth" in opts, opts.get("expect") == "contrast"
    if "colour" in opts:
        name, rgb, *target = opts["colour"].split(":")
        COLOURS[name] = tuple(int(rgb[i:i + 2], 16) for i in (0, 2, 4))
        TARGET[name] = float(target[0]) if target else 3.0
    d = args[0]
    files = sorted(f for f in os.listdir(d) if f.endswith(".png"))
    fails = 0

    def row(screen, name, values):
        med, p95, worst, n = values
        flag = "" if med >= TARGET[name] else "  < target"
        print(f"{screen:28} {name:7} {med:7.1f} {p95:6.1f} {worst:6.1f}  {n}{flag}")
        return bool(flag)

    print(f"{'screen':28} {'colour':7} {'median':>7} {'p95':>6} {'worst':>6}  px")
    for f in files:
        path = os.path.join(d, f)
        for name, values in measure(path, box, smooth).items():
            fails += row(f[:-4], name, values)
        if contrast:
            wrong = ignores_contrast(np.asarray(Image.open(path).convert("RGB")).astype(np.int16))
            if wrong:
                fails += 1
                print(f"{f[:-4]:28} ignores high contrast: {wrong}  < target")
        if f.startswith("hud_hint") and not box and not smooth:
            rows, wrong = hint_card(path)
            if wrong:
                fails += 1
                print(f"{f[:-4]:28} {wrong}  < target")
            for name in ("hint", "text", "hc_text", "dim", "hc_dim"):
                if name in rows:
                    fails += row(f[:-4] + " [card]", name, rows[name])
    print(f"{fails} below target (median background)")
    return 1 if contrast and fails else 0


if __name__ == "__main__":
    sys.exit(main())
