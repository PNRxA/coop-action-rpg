"""World props: writes props/*.png + props.json. The shared props (chest, shrine, gate, spikes, drops ...)
are drawn in redraw/; here is the merchant, and the props of the other modules are collected."""
from __future__ import annotations

import json
import os

import numpy as np
from PIL import Image

import artkit
import layout
import redraw
from painter import Painter, ramp
from palette import *  # noqa: F401,F403

WOOD_R = ramp(WOOD_D, WOOD_D, WOOD, WOOD_L, hx("c99064"))
GOLD_R = ramp(GOLD_D, GOLD_D, GOLD, GOLD_L, CREAM)
STEEL_R = ramp(STEEL_D, STEEL_D, STEEL, STEEL_L, WHITE)
CLOTH_R = ramp(NIGHT, DUSK, PLUM, MAUVE, LILAC)


def merchant(f):
    """48x48 NPC: a hooded moth-folk merchant with an enormous backpack + lantern."""
    p = Painter(48, 48)
    bob = [0, 0, 1, 1][f]
    sway = [0, 1, 1, 0][f]
    # backpack (behind)
    pack = p.rect(8, 14 + bob, 21, 36 + bob)
    p.seg(pack, WOOD_R, top=1, bottom=1, back=1,
          details=[(p.line((8, 22 + bob), (21, 22 + bob)) | p.line((8, 30 + bob), (21, 30 + bob)), 2)])
    roll = p.ell(14.5, 12.5 + bob, 7.5, 2.6)
    p.seg(roll, CLOTH_R, top=1, bottom=1, back=1, details=[(p.line((10, 12 + bob), (19, 12 + bob)), 3)])
    pans = p.ell(7, 27 + bob, 2.4, 2.4)
    p.seg(pans, STEEL_R, top=1, bottom=1, back=1)
    p.seg(p.rect(18, 17 + bob, 21, 19 + bob), GOLD_R)
    # legs
    for x, ramp_ in ((22, CLOTH_R), (27, CLOTH_R)):
        p.seg(p.rect(x, 38, x + 3, 45), ramp_, top=0, bottom=1, back=1)
        p.seg(p.ell(x + 2.5, 45.5, 2.6, 1.2) & p.rect(0, 0, 47, 46), WOOD_R)
    # robe
    robe = p.poly([(19, 20 + bob), (31, 20 + bob), (34, 40), (18, 40)])
    p.seg(robe, ramp(hx("1e2f5a"), hx("2b4785"), hx("3f6fb0"), hx("78a6da"), hx("c4dcf5")), top=1, bottom=1, back=1,
          details=[(p.line((26, 22 + bob), (27, 40)), 2), (p.rect(19, 30, 34, 31), 5)])
    p.put(p.px(26, 30) | p.px(27, 30), GOLD_L)
    # head: hood + moth face (fuzzy, big eyes)
    hood = p.ell(26.5, 14 + bob, 7, 6.6)
    face = p.ell(29, 15.5 + bob, 4.2, 3.6)
    p.seg(hood, ramp(hx("1e2f5a"), hx("2b4785"), hx("3f6fb0"), hx("78a6da"), hx("c4dcf5")), top=1, bottom=1, back=1)
    p.seg(face, ramp(MAUVE, LILAC, MIST, BONE, WHITE), top=1, bottom=1, back=1, outline=False)
    blink = f == 3
    for ex in (28, 31):
        if blink:
            p.put(p.line((ex - 0.6, 15 + bob), (ex + 0.6, 15 + bob)), INK)
        else:
            p.put(p.rect(ex - 0.6, 14 + bob, ex + 0.4, 15 + bob), INK)
            p.put(p.px(ex, 14 + bob), WHITE)
    # antennae poking out of the hood
    for k, (bx, tx) in enumerate(((25, 30 + sway), (27, 34 + sway))):
        p.put(p.line((bx, 8 + bob), (tx, 3 + bob)), LILAC if k else MAUVE)
        p.put(p.px(tx, 3 + bob) | p.px(tx + 1, 3 + bob), MIST)
    # arm holding a lantern on a staff
    staff = p.line((36, 22 + bob), (36, 45))
    p.put(staff, WOOD)
    p.put(p.line((37, 22 + bob), (37, 45)), WOOD_D)
    hand = p.ell(34.5, 28 + bob, 1.8, 1.8)
    p.seg(hand, ramp(MAUVE, LILAC, MIST, BONE, WHITE))
    lx, ly = 40 + sway, 23 + bob
    p.put(p.line((37, 20 + bob), (lx, 19 + bob)), WOOD_D)
    glow = p.ell(lx, ly, 6, 6) & (p.rgba[..., 3] == 0)
    p.put(glow, (245, 196, 90, 50))
    cage = p.rect(lx - 2, ly - 2, lx + 2, ly + 3)
    p.seg(cage, GOLD_R, top=0, bottom=0, back=0, details=[(p.rect(lx - 1, ly - 1, lx + 1, ly + 2), 6)])
    p.put(p.px(lx, ly) | p.px(lx, ly + 1), AMBER if f % 2 else CREAM)
    return p.rgba


PROPS = {
    "merchant": dict(cell=(48, 48), anchor=[24, 46], collision=None, rows=lambda: [
        ("idle", [merchant(f) for f in range(4)], 4, True)],
        note="NPC 'Pell the Wandering Moth' - talk/shop trigger"),
}

import econ_art as _econ  # noqa: E402
PROPS.update(_econ.PROPS)
import world2_art as _w2  # noqa: E402
PROPS.update(_w2.PROPS)
import prof_art as _prof  # noqa: E402
PROPS.update(_prof.PROPS)
import coop_art as _coop  # noqa: E402
PROPS.update(_coop.PROPS)
import gale_art as _gale  # noqa: E402
PROPS.update(_gale.PROPS)
import trials_art as _trials  # noqa: E402
PROPS.update(_trials.PROPS)
import lodgings_art as _lodgings  # noqa: E402
PROPS.update(_lodgings.PROPS)


def _legacy(key, spec):
    rows = spec["rows"]()
    entry = {"sheet": f"res://assets/props/{key}.png", "cell": list(spec["cell"]),
             "columns": max(len(fr) for _, fr, _, _ in rows), "anchor": spec["anchor"],
             "collision": spec["collision"],
             "animations": {n: {"row": i, "frames": len(fr), "fps": fps, "loop": loop}
                            for i, (n, fr, fps, loop) in enumerate(rows)}}
    if "note" in spec:
        entry["note"] = spec["note"]
    return artkit.sheet_for(entry, {n: fr for n, fr, _, _ in rows}), entry


def build(out_root):
    d = os.path.join(out_root, "props")
    os.makedirs(d, exist_ok=True)
    new, frozen = redraw.tables()["PROPS"], layout.load()["props"]
    meta = {}
    for key in dict.fromkeys([*frozen, *PROPS]):
        if key in new:
            entry = dict(frozen[key])
            sheet = artkit.sheet_for(entry, new[key]())
        elif key in PROPS:
            sheet, entry = _legacy(key, PROPS[key])
        else:
            continue            # drawn elsewhere (dressing_mirror: cos_catalog.py)
        Image.fromarray(sheet, "RGBA").save(os.path.join(d, f"{key}.png"))
        meta[key] = entry
    with open(os.path.join(d, "props.json"), "w") as f:
        json.dump(meta, f, indent=2)
