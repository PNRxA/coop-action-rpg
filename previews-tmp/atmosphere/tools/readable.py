#!/usr/bin/env python3
"""How well things stand out: readable.py DIR SCENE NAME=X,Y,W,H ...   (pixels of the 1280x720 stills)

For each box: the distance (CIE Lab, about 2 = just visible) between the brightest third of what is in
the box and the middle colour of the ring round it, in every mood, for ordinary sight and as the three
kinds of colour blindness see it (the worst of the three is printed after the slash).
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image

# Machado, Oliveira, Fernandes 2009, full strength (linear RGB).
CVD = {
    "protan": [[0.152286, 1.052583, -0.204868], [0.114503, 0.786281, 0.099216], [-0.003882, -0.048116, 1.051998]],
    "deutan": [[0.367322, 0.860646, -0.227968], [0.280085, 0.672501, 0.047413], [-0.011820, 0.042940, 0.968881]],
    "tritan": [[1.255528, -0.076749, -0.178779], [-0.078411, 0.930809, 0.147602], [0.004733, 0.691367, 0.303900]],
}
MOODS = ["now", "a", "b", "c", "d"]


def linear(im):
    c = np.asarray(im.convert("RGB"), dtype=np.float64) / 255
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def lab(c):
    m = np.array([[0.4124, 0.3576, 0.1805], [0.2126, 0.7152, 0.0722], [0.0193, 0.1192, 0.9505]])
    x = np.clip(c, 0, 1) @ m.T / np.array([0.95047, 1.0, 1.08883])
    f = np.where(x > 0.008856, np.cbrt(x), 7.787 * x + 16 / 116)
    return np.stack([116 * f[..., 1] - 16, 500 * (f[..., 0] - f[..., 1]), 200 * (f[..., 1] - f[..., 2])], -1)


def stands_out(c, box, ring=14):
    x, y, w, h = box
    l = lab(c[max(y - ring, 0): y + h + ring, max(x - ring, 0): x + w + ring])
    inside = np.zeros(l.shape[:2], bool)
    oy, ox = min(ring, y), min(ring, x)
    inside[oy: oy + h, ox: ox + w] = True
    a, b = l[inside], l[~inside]
    a = a[a[:, 0] >= np.quantile(a[:, 0], 0.67)].mean(0)
    return float(np.linalg.norm(a - np.median(b, 0)))


if __name__ == "__main__":
    src, scene = Path(sys.argv[1]), sys.argv[2]
    boxes = [(n, [int(v) for v in b.split(",")]) for n, b in (a.split("=") for a in sys.argv[3:])]
    pics = {m: linear(Image.open(src / f"{scene}_{m}.png")) for m in MOODS}
    print(f"| {scene} | " + " | ".join(MOODS) + " |\n|" + "---|" * 6)
    for name, box in boxes:
        row = []
        for m in MOODS:
            worst = min(stands_out(np.clip(pics[m] @ np.array(k).T, 0, 1), box) for k in CVD.values())
            row.append(f"{stands_out(pics[m], box):.0f} / {worst:.0f}")
        print(f"| {name} | " + " | ".join(row) + " |")
