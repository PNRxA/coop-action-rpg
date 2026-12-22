"""Automatic checks of the icon atlas; `verify.py` runs them on the shipped sheet.

    python3 tools/artgen/icon_check.py                 # the modules as they are now
    python3 tools/artgen/icon_check.py --ref origin/main    # any committed atlas
    python3 tools/artgen/icon_check.py --only fish_ meal_   # findings about these ids

- build: hard alpha, a full ink ring, palette discipline (few colours, few stray pixels)
- twins: every two icons of the same kind (items, abilities, skills, nodes) are laid over each
  other (best of the 1 px shifts). `shape` is the overlap of the silhouettes (1 = the same),
  `look` the mean colour difference over both (CIE76, 0 = the same), also with simulated red-green
  colour blindness. Too close in look, or nearly the same shape without a clear difference: a twin.
- contrast: on every slot background of the game, a brass frame and the panels, how much of the
  icon's edge stands out (contrast ratio of the pixels just inside the ink ring), and whether the
  whole icon is lighter than the slot.
"""
from __future__ import annotations

import argparse
import io
import json
import os
import subprocess
import sys

import numpy as np
from PIL import Image

import artkit as K
import raster as R

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
UI = os.path.join(ROOT, "godot", "assets", "ui")

LOOK, LOOK_CB = 17.0, 13.0        # least mean colour difference of two icons (also colour-blind)
SHAPE, LOOK_SAME = 0.90, 26.0     # silhouettes this alike need a clearer colour difference
EDGE_RATIO, EDGE_SHARE = 1.7, 0.50
MEAN_RATIO = 1.9
COLOURS, STRAYS = 16, 14

INKS = (0x150f22, 0x1a1426)          # the art kit's ink and the one of the atlas before the art pass
BACKED = ("ability_", "skill_", "node_")
# Machado, Oliveira, Fernandes 2009, severity 1.0, on linear RGB.
CVD = {"deutan": np.array([[0.367322, 0.860646, -0.227968], [0.280085, 0.672501, 0.047413], [-0.011820, 0.042940, 0.968881]]),
       "protan": np.array([[0.152286, 1.052583, -0.204868], [0.114503, 0.786281, 0.099216], [-0.003882, -0.048116, 1.051998]])}


# --- colour ----------------------------------------------------------------------------------
def linear(rgb):
    return np.where(rgb <= 0.04045, rgb / 12.92, ((rgb + 0.055) / 1.055) ** 2.4)


def gamma(rgb):
    rgb = np.clip(rgb, 0, 1)
    return np.where(rgb <= 0.0031308, rgb * 12.92, 1.055 * rgb ** (1 / 2.4) - 0.055)


def simulate(kind):
    return lambda rgb: gamma(linear(rgb) @ CVD[kind].T)


def lab(rgb):
    m = np.array([[0.4124, 0.3576, 0.1805], [0.2126, 0.7152, 0.0722], [0.0193, 0.1192, 0.9505]])
    xyz = linear(rgb) @ m.T / np.array([0.9505, 1.0, 1.089])
    f = np.where(xyz > 0.008856, np.cbrt(xyz), 7.787 * xyz + 16 / 116)
    return np.stack([116 * f[..., 1] - 16, 500 * (f[..., 0] - f[..., 1]), 200 * (f[..., 1] - f[..., 2])], axis=-1)


def luminance(rgb):
    return linear(rgb) @ np.array([0.2126, 0.7152, 0.0722])


def ratio(a, b):
    hi, lo = np.maximum(a, b), np.minimum(a, b)
    return (hi + 0.05) / (lo + 0.05)


# --- the atlas -------------------------------------------------------------------------------
def cells(sheet, items):
    a = np.array(sheet.convert("RGBA"))
    return {i["id"]: a[i["atlas"][1] * 16:i["atlas"][1] * 16 + 16, i["atlas"][0] * 16:i["atlas"][0] * 16 + 16] for i in items}


def load(ref=None):
    if ref:
        def show(p):
            return io.BytesIO(subprocess.run(["git", "-C", ROOT, "show", f"{ref}:godot/assets/ui/{p}"],
                                             capture_output=True, check=True).stdout)
        return cells(Image.open(show("icons.png")), json.load(show("ui.json"))["icons"]["items"])
    with open(os.path.join(UI, "ui.json")) as f:
        items = json.load(f)["icons"]["items"]
    return cells(Image.open(os.path.join(UI, "icons.png")), items)


def drawn():
    import redraw
    out = load()
    out.update({k: fn() for k, fn in redraw.tables()["ICONS"].items()})
    return out


def pixels(cell):
    return getattr(cell, "rgba", cell)


def kind(name):
    return next((b for b in BACKED if name.startswith(b)), "item")


def ink_of(rgba):
    return np.isin((rgba[..., :3].astype(int) << (16, 8, 0)).sum(axis=-1), INKS)


def body_of(name, cell):
    """The drawn thing without ink: for the backed kinds, without the medallion as well."""
    if hasattr(cell, "subject"):
        return cell.subject
    rgba = pixels(cell)
    a = (rgba[..., 3] > 0) & ~ink_of(rgba)
    if kind(name) == "item":
        return a
    # only a committed sheet at hand: everything in the middle that isn't the colour of the backing
    yy, xx = np.mgrid[0:16, 0:16]
    r = (yy - 7.5) ** 2 + (xx - 7.5) ** 2
    code = (rgba[..., :3].astype(int) << (16, 8, 0)).sum(axis=-1)
    near = sorted(code[a & (r > 16) & (r < 30)].tolist())
    return a & (r < 30) & (code != max(sorted(set(near)), key=near.count))


# --- checks ----------------------------------------------------------------------------------
def build(name, cell):
    out, rgba = [], pixels(cell)
    a = rgba[..., 3]
    if ((a > 0) & (a < 255)).any():
        out.append("half-transparent pixels")
    body = body_of(name, cell)
    if kind(name) == "item":
        ring = R.dilate(body) & ~body
        if not (a[ring] > 0).all() or body[0].any() or body[-1].any() or body[:, 0].any() or body[:, -1].any():
            out.append("ink ring not closed")
        if body.sum() < 34:
            out.append(f"thin: {int(body.sum())} px")
    if K.colours(rgba) > COLOURS:
        out.append(f"{K.colours(rgba)} colours")
    if K.strays(rgba) > STRAYS:
        out.append(f"{K.strays(rgba)} stray pixels")
    return out


def shifted(m, dx, dy):
    out = np.zeros_like(m)
    out[max(dy, 0):16 + min(dy, 0), max(dx, 0):16 + min(dx, 0)] = m[max(-dy, 0):16 + min(-dy, 0), max(-dx, 0):16 + min(-dx, 0)]
    return out


def twins(icons, only=None):
    """[(look, look_cb, shape, a, b)] of the pairs that are too close, closest first."""
    out = []
    for group in ("item",) + BACKED:
        names = [n for n in icons if kind(n) == group]
        masks = np.stack([body_of(n, icons[n]) if group != "item" else pixels(icons[n])[..., 3] > 0 for n in names])
        rgb = np.stack([pixels(icons[n])[..., :3] / 255.0 for n in names])
        views = [lab(rgb), lab(simulate("deutan")(rgb)), lab(simulate("protan")(rgb))]
        n = len(names)
        look, shape = np.full((3, n, n), 1e9), np.zeros((n, n))
        for dx in (-1, 0, 1):
            for dy in (-1, 0, 1):
                m2 = np.stack([shifted(m, dx, dy) for m in masks])
                v2 = [np.stack([shifted(v, dx, dy) for v in view]) for view in views]
                for i in range(n):
                    both, either = masks[i] & m2, masks[i] | m2
                    size = np.maximum(either.sum(axis=(1, 2)), 1)
                    shape[i] = np.maximum(shape[i], both.sum(axis=(1, 2)) / size)
                    for k in range(3):
                        d = np.minimum(np.sqrt(((views[k][i] - v2[k]) ** 2).sum(axis=-1)), 60)
                        d = np.where(both, d, 60.0) * either
                        look[k, i] = np.minimum(look[k, i], d.sum(axis=(1, 2)) / size)
        for i in range(n):
            for j in range(i + 1, n):
                lk, cb, sh = look[0, i, j], min(look[1, i, j], look[2, i, j]), shape[i, j]
                if (lk < LOOK or cb < LOOK_CB or (sh >= SHAPE and lk < LOOK_SAME)) and \
                        (not only or any(names[q].startswith(tuple(only)) for q in (i, j))):
                    out.append((round(float(lk), 1), round(float(cb), 1), round(float(sh), 2), names[i], names[j]))
    return sorted(out)


def backgrounds():
    """{name: relative luminance}: the middle of every slot frame, and the windows, buttons and rows behind lists."""
    out = {}
    for s in ("slot", "slot_selected", "slot_common", "slot_uncommon", "slot_rare", "slot_epic", "slot_legendary",
              "ability_slot", "status_frame", "panel", "button_normal", "kit/row_normal", "kit/row_hover", "kit/row_selected"):
        im = Image.open(os.path.join(UI, s + ".png")).convert("RGBA")
        out[s] = im.getpixel((im.width // 2, im.height // 2))[:3]
    out.update({"brass frame": (38, 26, 40), "brown frame": (62, 42, 44), "high contrast": (0, 0, 0)})
    return {k: float(luminance(np.array(v) / 255.0)) for k, v in out.items()}


def contrast(name, cell, backs):
    """(worst share of the edge that stands out, on which background, worst mean ratio)"""
    rgba, body = pixels(cell), body_of(name, cell)
    lum = luminance(rgba[..., :3] / 255.0)
    if kind(name) != "item":
        # the subject against its own disc or plate
        solid = (rgba[..., 3] > 0) & ~body & ~ink_of(rgba)
        yy, xx = np.mgrid[0:16, 0:16]
        solid &= (yy - 7.5) ** 2 + (xx - 7.5) ** 2 < 5.4 ** 2
        backs = {"its backing": float(np.median(lum[solid])) if solid.any() else float(luminance(np.array(K.INK[:3]) / 255.0))}
    edge = body & ~R.erode(body)
    if not edge.any():
        return 0.0, "nothing drawn", 0.0
    share, where = min((round(float((ratio(lum[edge], b) >= EDGE_RATIO).mean()), 2), k) for k, b in backs.items())
    return share, where, round(min(float(ratio(lum[body].mean(), b)) for b in backs.values()), 2)


def report(icons, only=None):
    pick = [n for n in icons if not only or n.startswith(tuple(only))]
    backs = backgrounds()
    built = [f"build: {n}: {'; '.join(f)}" for n in pick if (f := build(n, icons[n]))]
    lost = []
    for n in pick:
        share, where, mean = contrast(n, icons[n], backs)
        if share < EDGE_SHARE or mean < MEAN_RATIO:
            lost.append(f"contrast: {n}: {share:.0%} of the edge visible on {where}, mean ratio {mean}")
    near = [f"twins: {a} / {b}: look {lk} (colour-blind {cb}), shape {sh}" for lk, cb, sh, a, b in twins(icons, only)]
    return built, lost, near


def failures():
    """For verify.py (that the shipped sheet is what the modules draw is `--reproduce`'s job)."""
    return [f"icons: {x}" for part in report(drawn()) for x in part]


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--ref")
    ap.add_argument("--only", nargs="+", metavar="PREFIX")
    a = ap.parse_args()
    icons = load(a.ref) if a.ref else drawn()
    parts = report(icons, a.only)
    print("\n".join(x for p in parts for x in p))
    print(f"{len(icons)} icons: {len(parts[0])} build, {len(parts[1])} contrast, {len(parts[2])} twins")
    return 1 if any(parts) else 0


if __name__ == "__main__":
    sys.exit(main())
