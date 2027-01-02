"""The paper doll's parts: every variant of every layer, and how one frame of one is rendered.

The drawings live in `redraw/doll_*.py`, one module per kind of part, on the shared kit
`redraw/doll_kit.py` (canvas, slots, frames, hand-placed pixels). Variant N of a layer is entry
N - 1 of its table: numbers are saved and sent, so tables are append-only.
"""
from __future__ import annotations

import dataclasses

import numpy as np

import raster as R
from redraw import (doll_body, doll_bottoms, doll_capes, doll_deeds, doll_dusk, doll_eaves, doll_face, doll_face_acc, doll_giant, doll_hair, doll_halfpace, doll_hats,
                    doll_hip, doll_magic, doll_named, doll_ranged, doll_tally, doll_tide, doll_tops, doll_weapons)
from redraw.doll_kit import (GOLD, H, PRIMARY, SECONDARY, T, TRIM, W, Canvas, arm, disc, head_frame,  # noqa: F401
                             torso_frame)

# Back to front.
LAYERS = ["cape", "hair_back", "body", "bottom", "top", "hip", "face", "mouth", "brows",
          "face_acc", "hair", "headgear", "weapon"]
TINTED = {"cape": "cloth", "hair_back": "hair", "body": "skin", "bottom": "cloth",
          "top": "cloth", "hip": "cloth", "face": None, "mouth": None, "brows": "hair",
          "face_acc": "cloth", "hair": "hair", "headgear": "cloth", "weapon": None}

# {layer: [(name, draw(sk, cv), ...)]}; a hair_back entry ends with the hair style's number, a
# headgear entry may end with how it treats the hair (see `characters.hair_cut`).
VARIANTS = {
    "cape": doll_capes.CAPE, "hair_back": doll_hair.HAIR_BACK, "body": doll_body.BODY, "bottom": doll_bottoms.BOTTOM,
    "top": doll_tops.TOP, "hip": doll_hip.HIP, "face": doll_face.FACE, "mouth": doll_face.MOUTH,
    "brows": doll_face.BROWS, "face_acc": doll_face_acc.FACE_ACC, "hair": doll_hair.HAIR,
    "headgear": doll_hats.HEADGEAR, "weapon": doll_weapons.WEAPON + doll_ranged.WEAPON + doll_magic.WEAPON,
}
for _late in (doll_tide, doll_dusk, doll_tally, doll_named, doll_deeds, doll_giant, doll_eaves, doll_halfpace):
    # acts 5 and 6, the challenges' shop, named gear, deeds, Old Fathom, act 7, Halfpace's charts: after the layers' own tables, append to the last
    for _layer, _rows in _late.ROWS.items():
        VARIANTS[_layer] = VARIANTS[_layer] + _rows

# Item data of the equippable variants (the first ones of each layer; later ones are looks only).
RARITY = {
    "headgear": ["common", "uncommon", "rare", "common", "common", "rare", "uncommon", "uncommon", "epic", "rare"],
    "top": ["common", "uncommon", "rare", "rare", "common", "common", "uncommon", "uncommon", "epic", "common"],
    "bottom": ["common", "common", "uncommon", "common", "rare", "uncommon", "common", "uncommon"],
    "cape": ["common", "uncommon", "uncommon", "rare", "epic"],
    "weapon": ["common", "rare", "uncommon", "uncommon", "common", "uncommon", "rare", "epic"],
}
WEAPON_INFO = [  # class, suggested reach px (from body centre), feel
    ("short_blade", 26, "fast"), ("long_blade", 32, "balanced"), ("hammer", 30, "slow, heavy"),
    ("spear", 38, "long poke"), ("dagger", 20, "very fast"), ("axe", 28, "heavy"),
    ("staff", 30, "magic focus"), ("scythe", 34, "wide arc"),
]
RANGED_INFO = {     # reach = how far the shot carries (godot/data/ranged.json has the real numbers)
    "bow": (230, "quick, on the move"), "arbalest": (420, "slow, heavy, far"), "sling": (300, "lobbed, bounces"),
}
MAGIC_INFO = {      # reach = how far the light, needle or coal goes (godot/data/magic.json has the real numbers)
    "wisplamp": (230, "steers its light"), "spindle": (280, "threads foes together"), "censer": (200, "lobbed, smoulders"),
}
CLASS_INFO = {cls: (reach, feel) for cls, reach, feel in WEAPON_INFO} | RANGED_INFO | MAGIC_INFO
RANGED_RARITY = dict.fromkeys((33, 34, 35, 57, 58, 59), "common")       # the plain ones are items like the first eight


def weapon_class(num):
    """Class key of weapon variant `num`: eight melee classes over and over, from 33 on three ranged ones, from 57
    on three magic ones, from 81 on one named weapon of each, 95-100 the Daybright bow, arbalest, sling and focuses."""
    if num >= doll_eaves.FIRST:
        return doll_eaves.CLASSES[num - doll_eaves.FIRST]
    if num >= doll_named.FIRST:
        return doll_named.CLASSES[(num - doll_named.FIRST) % len(doll_named.CLASSES)]
    if num >= doll_magic.FIRST:
        return doll_magic.CLASSES[(num - doll_magic.FIRST) % 3]
    k = num - doll_ranged.FIRST
    return WEAPON_INFO[(num - 1) % 8][0] if k < 0 else doll_ranged.CLASSES[k % 3]


def body_slot_map(sk):
    """The plain body of one frame: what hides what (its `slot`)."""
    cv = Canvas()
    doll_body.draw_body(sk, cv)
    trim_cell(cv)
    return cv


def trim_cell(cv):
    """Nothing goes below the ground row (46) or touches the cell's other edges. A shape cut there
    gets its outline back, so cloth on the floor ends in a clean line."""
    out = np.ones((H, W), dtype=bool)
    out[1:47, 1:-1] = False
    cut = R.dilate(out) & cv.fill & ~out
    cv.erase(out)
    cv.rgba[cut] = T[1]
    cv.ink[cut] = True
    cv.dye[cut, 2] = 0
    cv.pat[cut] = False


def sheathed(sk):
    """The skeleton a weapon is drawn on when it rests on the back: the grip behind the far
    shoulder, the blade pointing down and back."""
    sh = sk.sh_b
    return dataclasses.replace(sk, hand_f=(sh[0] - 3.8, sh[1] + 0.2), weapon_dir=-26.565051)


def cut_out(cv, mask):
    """Erases `mask` and closes the cut with the outline."""
    rim = cv.fill & ~mask & R.dilate(mask & cv.drawn)
    cv.erase(mask)
    cv.rgba[rim] = T[1]
    cv.ink[rim] = True
    cv.dye[rim, 2] = 0
    cv.pat[rim] = False


def drop_scraps(cv, least=8):
    """Erases what is left of a shape as crumbs of fewer than `least` connected pixels."""
    left = cv.drawn
    while left.any():
        y, x = np.argwhere(left)[0]
        blob = np.zeros((H, W), dtype=bool)
        blob[y, x] = True
        while True:
            more = R.dilate(blob, diag=True) & left
            if (more == blob).all():
                break
            blob = more
        left &= ~blob
        if blob.sum() < least:
            cv.erase(blob)


def hair_tips(cv, sk, back):
    """Hair tips: pixels far from the head's centre blend towards the second dye (three steps).
    Pixels a style already put on another channel keep it."""
    a = cv.drawn
    X, Y = R.grid(W, H)
    d = np.sqrt((X - sk.head[0]) ** 2 + (Y - sk.head[1]) ** 2)
    r0, r1 = (7.0, 13.0) if back else (6.0, 9.6)
    q = np.round(np.round(np.clip((d - r0) / (r1 - r0), 0.0, 1.0), 6) * 2.0) / 2.0
    free = a & (cv.dye[..., 0] == 0) & (cv.dye[..., 1] == 0)
    cv.dye[..., 0][free] = (q[free] * 255).astype(np.uint8)
    cv.pat[:] = False


def render_part(layer, vidx, sk, body_cv=None):
    """One frame of variant `vidx` (0-based) of `layer` as a Canvas."""
    fn = VARIANTS[layer][vidx][1]
    cv = Canvas()
    body_cv = body_cv or body_slot_map(sk)
    near = body_cv.slot == 5
    if layer == "weapon":
        if sk.pose.tool == "sheathed":
            fn(sheathed(sk), cv)
            trim_cell(cv)
            cut_out(cv, R.dilate(body_cv.slot >= 0, diag=True))   # behind the body
            drop_scraps(cv)
            return cv
        if sk.pose.tool is not None:
            doll_weapons.draw_tool(sk, cv, sk.pose.tool)
        else:
            fn(sk, cv)
        trim_cell(cv)
        cv.erase(cv.thread & cv.ink & body_cv.drawn)              # a string on the body needs no outline
        cv.erase(disc(sk.hand_f, 1.45) & near)                    # the fingers wrap the grip
        if sk.pose.both:
            cv.fingers.append((sk.hand_b, 1))
        for at, slot in cv.fingers:                               # also the far hand's, where it holds on
            cv.erase(disc(at, 1.45) & (body_cv.slot == slot))
        return cv
    fn(sk, cv)
    trim_cell(cv)
    if layer in ("hair", "hair_back"):
        hair_tips(cv, sk, layer == "hair_back")
    if layer in ("body", "cape", "hair_back"):
        return cv
    cv.erase((body_cv.slot > cv.slot) & (cv.slot > -99))
    if layer in ("face", "brows"):
        cv.erase(~body_cv.fill)                                   # never on the head's outline
    if layer == "hip":
        cut_out(cv, R.dilate(near))                               # leaves the sleeve its outline
    return cv
