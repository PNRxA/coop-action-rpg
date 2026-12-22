#!/usr/bin/env python3
"""Text contrast of the UI, measured on screenshots (docs/UI.md, "Contrast").

    python3 scripts/ui_contrast.py <gallery dir with the UI tour's PNGs>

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
import sys

import numpy as np
from PIL import Image

# Theme text colours (nodes/theme.rs), 0..255.
COLOURS = {
    "text": (235, 235, 224),
    "dim": (158, 163, 179),
    "accent": (255, 214, 102),
    "hint": (140, 240, 224),
    "good": (115, 230, 115),
    "bad": (242, 102, 97),
    # Key names in running text, the gamepad / XP blue.
    "key": (250, 235, 166),
    "xp": (89, 166, 255),
    # Settings -> Access -> High contrast (theme::HC_TEXT / HC_DIM).
    "hc_text": (255, 255, 255),
    "hc_dim": (214, 219, 235),
}
TARGET = {"text": 4.5, "dim": 3.0, "accent": 4.5, "hint": 4.5, "good": 3.0, "bad": 3.0,
          "key": 4.5, "xp": 3.0, "hc_text": 7.0, "hc_dim": 4.5}


def lum(rgb):
    c = np.asarray(rgb, dtype=np.float64) / 255.0
    c = np.where(c <= 0.03928, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)
    return 0.2126 * c[..., 0] + 0.7152 * c[..., 1] + 0.0722 * c[..., 2]


def ratio(a, b):
    hi, lo = max(a, b), min(a, b)
    return (hi + 0.05) / (lo + 0.05)


def measure(path):
    im = np.asarray(Image.open(path).convert("RGB")).astype(np.int16)
    out = {}
    all_text = np.zeros(im.shape[:2], bool)
    masks = {}
    for name, c in COLOURS.items():
        m = np.all(np.abs(im - np.array(c)) <= 6, axis=-1)
        masks[name] = m
        all_text |= m
    for name, m in masks.items():
        if m.sum() < 40:
            continue
        ring = np.zeros_like(m)
        for dy in (-2, -1, 0, 1, 2):
            for dx in (-2, -1, 0, 1, 2):
                ring |= np.roll(np.roll(m, dy, 0), dx, 1)
        ring &= ~all_text
        bg = im[ring]
        if len(bg) == 0:
            continue
        lb = lum(bg)
        # Outline ink (near-black) belongs to the glyph, not the background.
        lb = lb[lb > 0.004] if (lb > 0.004).sum() > 20 else lb
        lt = float(lum(np.array(COLOURS[name])))
        med = float(np.median(lb))
        worst = float(lb.max()) if lt < 0.5 else float(lb.min())
        # 95th percentile: a lit pixel or two must not decide it.
        p95 = float(np.percentile(lb, 95)) if lt >= 0.5 else float(np.percentile(lb, 5))
        out[name] = (ratio(lt, med), ratio(lt, p95), ratio(lt, worst), int(m.sum()))
    return out


def main():
    d = sys.argv[1]
    files = sorted(f for f in os.listdir(d) if f.endswith(".png"))
    fails = 0
    print(f"{'screen':28} {'colour':7} {'median':>7} {'p95':>6} {'worst':>6}  px")
    for f in files:
        for name, (med, p95, worst, n) in measure(os.path.join(d, f)).items():
            flag = "" if med >= TARGET[name] else "  < target"
            fails += bool(flag)
            print(f"{f[:-4]:28} {name:7} {med:7.1f} {p95:6.1f} {worst:6.1f}  {n}{flag}")
    print(f"{fails} below target (median background)")


if __name__ == "__main__":
    main()
