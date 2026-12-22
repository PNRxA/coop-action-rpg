"""NPCs: named characters for the quest/dialogue system.

Humanoid NPCs are built from the paper-doll parts (same rig, same layers) posed for idle and a
talking gesture, tinted with fixed colours and topped with a hand-drawn accessory each (the
lamplighter's pole, the smith's apron, the cartographer's map roll...). Mott the Jarkeeper is
drawn freehand (too tall for the rig). Writes, under godot/assets/npcs/:

- <id>.png          48x48 cells (Mott 48x64), rows `idle` (4) and `talk` (4); feet at the anchor
- portraits.png     48x48 head-and-shoulders portraits, one row per NPC: neutral, talking
- stalls.png        32x32 furniture rescued NPCs set up in the hub (map table, cot, workbench)
- marks.png         12x12 quest markers (available "!", turn-in "?" in a gold badge, pending
                    hourglass, talking "...")
- npcs.json         sheet manifest (props.json format; `portraits`, `stalls`, `marks` included)
"""
from __future__ import annotations

import json
import math
import os

import numpy as np
from PIL import Image

import parts as P
import raster as R
import rig
from compose import over, tint
from painter import Painter, ramp
from palette import *  # noqa: F401,F403
from tide_tiles import BRASS_R as TBRASS_R, GLASS_R, LIGHT_R, OUT as TIDE_OUT, ROPE_R, SALT_R, TAR_R, VERD_R

CELL = rig.CELL

# layer -> (variant number, tint rgb); None tint = keep greyscale (white)
LOOKS = {
    "wick": {"body": (1, hx("e2a77f")), "face": (6, None), "hair": (1, hx("f2f0f5")),
             "top": (9, hx("c49a3d")), "bottom": (1, hx("5a4a3a")), "headgear": (1, hx("7a4c36")),
             "cape": (3, hx("b0483f"))},
    "bran": {"body": (1, hx("b87452")), "face": (2, None), "hair": (5, hx("3a3550")),
             "top": (5, hx("6b4b4a")), "bottom": (5, hx("7a8497")), "weapon": (3, hx("b9c2cf"))},
    "odile": {"body": (1, hx("f6d2b4")), "face": (1, None), "hair": (6, hx("b8a8c8")),
              "top": (4, hx("7a5aa8")), "bottom": (6, hx("4b3a5e"))},
    "hask": {"body": (1, hx("7a4a35")), "face": (7, None), "headgear": (3, hx("a8b4c8")),
             "top": (7, hx("7a8497")), "bottom": (1, hx("3a3a48")), "weapon": (4, hx("c49a3d")),
             "cape": (1, hx("b0483f"))},
    "tamsin": {"body": (1, hx("e2a77f")), "face": (8, None), "hair": (4, hx("d65a4a")),
               "headgear": (8, hx("c49a3d")), "top": (2, hx("1f6170")), "bottom": (4, hx("6b4b4a"))},
    "fen": {"body": (1, hx("bfe0c8")), "face": (4, None), "hair": (3, hx("e8e0d0")),
            "headgear": (10, hx("4f8a4a")), "top": (4, hx("6e8a6a")), "bottom": (6, hx("4d6a48")),
            "weapon": (7, hx("8ff0e0"))},
    "jory": {"body": (1, hx("e2a77f")), "face": (6, None), "hair": (8, hx("5b3a2e")),
             "headgear": (2, hx("d4a03a")), "top": (6, hx("b0483f")), "bottom": (8, hx("3f6fb0")),
             "cape": (2, hx("7a4c36"))},
    "nell": {"body": (1, hx("f6d2b4")), "face": (8, None), "hair": (2, hx("ef8d3c")),
             "headgear": (8, hx("7a8497")), "top": (10, hx("8a7a6a")), "bottom": (2, hx("47323a"))},
    # Corra Windlass, the last warden of the Galewell: weathered, wind-burnt, rope and prayer cloth.
    "corra": {"body": (1, hx("8a5a40")), "face": (7, None), "hair": (5, hx("d8dce0")),
              "top": (7, hx("6a7a8a")), "bottom": (4, hx("3a4450")), "cape": (2, hx("c06478"))},
    # Hesper Marl, Ferrykeeper of Lantern Quay: elderly, tarred longcoat, brass half-moon
    # spectacles, a silver bun and the ferry pole with its lamp.
    "marl": {"body": (1, hx("d8a888")), "face": (5, None), "mouth": (1, None), "brows": (1, hx("d8dce0")),
             "hair": (21, hx("e4e6ea")),
             "top": (31, hx("5a4644")), "bottom": (26, hx("3a3034"))},
    # Dregs, wreck-diver: young, freckled, a patched diving helmet pushed back, a bulging net bag.
    "dregs": {"body": (1, hx("a86a48")), "face": (8, None), "hair": (20, hx("d8743c")),
              "top": (18, hx("e4d4b0")), "bottom": (21, hx("3f7a6c"))},
}

PAIR_BACK = {3: 1, 4: 2, 7: 3, 10: 4}   # hair variant -> hair_back variant


def _poses(kind):
    """4 idle poses (the rig's) or 4 talking poses (forearm up, open hand, head bob)."""
    out = []
    for i in range(4):
        b = 1 if i in (2, 3) else 0
        if kind == "idle":
            out.append(rig.Pose(hip=(0, b), lean=2, head=(0, 0),
                                arm_f=(12 - b * 3, 40 - b * 6), arm_b=(-6, 8 + b * 4),
                                foot_f=(2.5, 0), foot_b=(-2.5, 0),
                                weapon=118 - b * 6, hair=([0, 0.3, 0.6, 0.3][i], 0), cape=0.12 + 0.05 * b))
        else:
            lift = [0, 12, 4, 16][i]
            out.append(rig.Pose(hip=(0, b * 0.5), lean=3 + (i % 2), head=(0.3 * (i % 2), -0.3 * (i % 2)),
                                arm_f=(40 + lift, 120 + lift), arm_b=(-8, 10),
                                foot_f=(2.5, 0), foot_b=(-2.5, 0),
                                weapon=150, hair=(0.3, 0), cape=0.15))
    return out


def _mouth(sk, open_):
    """Mask of an open mouth (talk frames) in the head frame."""
    hf = P.head_frame(sk)
    m = R.empty(CELL, CELL)
    if not open_:
        return m
    for x, y in ((3.2, 3.1), (4.0, 3.1), (3.2, 3.9), (4.0, 3.9)):
        p = hf.p(x, y)
        xi, yi = int(math.floor(p[0])), int(math.floor(p[1]))
        if 0 <= xi < CELL and 0 <= yi < CELL:
            m[yi, xi] = True
    return m


def _compose(look, sk):
    bcv = P.body_slot_map(sk)
    out = np.zeros((CELL, CELL, 4), dtype=np.uint8)
    layers = dict(look)
    hair = layers.get("hair")
    if hair and hair[0] in PAIR_BACK:
        layers["hair_back"] = (PAIR_BACK[hair[0]], hair[1])
    # faces were split into eyes / mouth / brows (round 3): old face N = eyes N + mouth N
    face = layers.get("face")
    if face and "mouth" not in layers:
        layers["mouth"] = (face[0], None)
        if face[0] == 2 and "brows" not in layers:
            layers["brows"] = (1, (40, 40, 48))
    for layer in P.LAYERS:
        if layer not in layers:
            continue
        n, col = layers[layer]
        cv = P.render_part(layer, n - 1, sk, bcv)
        px = cv.rgba
        if col is not None:
            px = tint(px, col)
        out = over(out, px)
    return out


# ---------------------------------------------------------------------------
# Accessories (drawn over the composed figure, per frame)
# ---------------------------------------------------------------------------

def _acc_wick(p, sk, f, talk):
    # A lamplighter's pole held in the back hand, with a hooked tip and a little flame.
    hx_, hy = sk.hand_b
    x = int(round(hx_)) - 4
    p.put(p.line((x, int(hy) + 6), (x, 6)), WOOD_D)
    p.put(p.line((x + 1, int(hy) + 6), (x + 1, 7)), WOOD)
    p.put(p.line((x, 6), (x + 3, 4)), STEEL)
    fl = [AMBER, CREAM, ORANGE, AMBER][f]
    p.put(p.px(x + 3, 3) | p.px(x + 4, 3) | p.px(x + 3, 2), fl)
    p.put(p.px(x + 4, 2), CREAM)


def _acc_bran(p, sk, f, talk):
    # Leather apron over the vest.
    hx_, hy = sk.hip
    apron = p.poly([(hx_ - 3, hy - 6), (hx_ + 4, hy - 6), (hx_ + 5, hy + 4), (hx_ - 3, hy + 4)])
    p.seg(apron, ramp(EARTH_D, EARTH, EARTH_L, WOOD_L), top=0, bottom=1, back=1)
    p.put(p.line((hx_ - 2, hy - 6), (hx_ - 1, hy - 10)), EARTH_D)


def _acc_odile(p, sk, f, talk):
    # Spectacles and a ledger.
    hf = P.head_frame(sk)
    for x in (2.1, 4.4):
        q = hf.p(x, 0.6)
        p.put(p.px(q[0], q[1]), GOLD_L)
    hx_, hy = sk.hand_f
    book = p.rect(hx_ - 1, hy - 3, hx_ + 3, hy + 1)
    p.seg(book, ramp(EMBER_D, RUST, RED, ORANGE), top=1, bottom=0, back=0)
    p.put(p.line((hx_ - 1, hy - 1), (hx_ + 3, hy - 1)), BONE)


def _acc_hask(p, sk, f, talk):
    # A warden's badge on the chest.
    nx, ny = sk.neck
    p.put(p.rect(nx + 1, ny + 2, nx + 2, ny + 3), GOLD_L)
    p.put(p.px(nx + 1, ny + 3), GOLD)


def _acc_tamsin(p, sk, f, talk):
    # A rolled map under the arm; a quill behind the ear when idle.
    hx_, hy = sk.hand_b
    roll = p.cap((hx_ - 5, hy - 2), (hx_ + 3, hy - 4), 1.4)
    p.seg(roll, ramp(hx("8a7a5a"), hx("bfae86"), BONE, WHITE), top=1, bottom=1, back=0)
    p.put(p.px(hx_ - 5, hy - 2), RED)


def _acc_fen(p, sk, f, talk):
    # A satchel of herbs at the hip.
    hx_, hy = sk.hip
    bag = p.ell(hx_ - 3, hy + 1, 2.4, 2.2)
    p.seg(bag, ramp(EARTH_D, EARTH, EARTH_L, WOOD_L))
    p.put(p.px(hx_ - 4, hy - 2) | p.px(hx_ - 2, hy - 2), LEAF)
    p.put(p.px(hx_ - 3, hy - 3), LIME)


def _acc_jory(p, sk, f, talk):
    # An overstuffed pack with a pan and a lantern hanging off it.
    nx, ny = sk.neck
    pack = p.rect(nx - 9, ny - 1, nx - 2, ny + 10)
    p.seg(pack, ramp(WOOD_D, WOOD, WOOD_L, hx("c8905a")), top=1, bottom=1, back=1)
    p.put(p.line((nx - 9, ny + 4), (nx - 2, ny + 4)), EARTH_D)
    pan = p.ell(nx - 10, ny + 7, 1.8, 1.8)
    p.seg(pan, STEEL_RAMP)
    p.put(p.px(nx - 6, ny - 3) | p.px(nx - 6, ny - 2), GOLD_L if f % 2 else AMBER)


def _acc_nell(p, sk, f, talk):
    # Soot on the cheek and a big wrench-shaped spanner on the back.
    hf = P.head_frame(sk)
    q = hf.p(4.6, 2.4)
    p.put(p.px(q[0], q[1]), hx("5a5a5a"))
    nx, ny = sk.neck
    p.put(p.line((nx - 4, ny + 1), (nx - 1, ny + 8)), STEEL)
    p.put(p.px(nx - 5, ny) | p.px(nx - 3, ny), STEEL_L)


def _acc_corra(p, sk, f, talk):
    # A coil of rope over the shoulder and a small teal wind-lantern on a line at the hip.
    nx, ny = sk.neck
    coil = p.ell(nx - 2, ny + 4, 4.2, 3.2) & ~p.ell(nx - 2, ny + 4, 2.4, 1.6)
    p.seg(coil, ramp(hx("2e2a2c"), hx("5e5652"), hx("8e8276"), hx("bcae9c"), hx("e8dcc8")), top=1, back=1)
    hx_, hy = sk.hip
    sway = [0, 1, 0, -1][f % 4]
    p.put(p.line((hx_ + 2, hy), (hx_ + 3 + sway, hy + 5)), hx("bcae9c"))
    lan = p.rect(hx_ + 2 + sway, hy + 5, hx_ + 4 + sway, hy + 8)
    p.put(lan, hx("cfd0d0"))
    p.put(p.px(hx_ + 3 + sway, hy + 6) | p.px(hx_ + 3 + sway, hy + 7), AQUA)


def _acc_marl(p, sk, f, talk):
    # Brass half-moon spectacles low on the nose, a pinned bun, a coral scarf, and the ferry
    # pole, taller than its keeper, its crook hung with a drowned light.
    nx, ny = sk.neck
    hf = P.head_frame(sk)
    q = hf.p(1.2, 0.9)
    ax, ay = int(math.floor(q[0])), int(math.floor(q[1]))
    skin = p.rect(ax, ay - 1, ax + 4, ay + 1) & (p.rgba[..., 3] > 0)
    p.put(skin, hx("d8a888"))
    p.put(p.rect(ax, ay - 1, ax + 4, ay - 1) & skin, hx("b08468"))          # lined brow
    for x in (1, 3):                                                       # eyes over the rims
        p.put(p.px(ax + x, ay) & skin, INK)
        p.put(p.px(ax + x, ay + 1) & skin, TBRASS_R[5])
    for x in (0, 2, 4):
        p.put(p.px(ax + x, ay) & skin, TBRASS_R[4])
    p.put(p.px(ax - 1, ay), TBRASS_R[3])
    bun = p.ell(sk.head[0] - 3.6, sk.head[1] - 8.0, 2.9, 2.5)
    p.seg(bun, ramp(hx("7c7f8a"), hx("a4a8b2"), hx("cfd2d8"), hx("eef0f2"), WHITE), outline_color=TIDE_OUT)
    p.put(p.line((sk.head[0] - 6, sk.head[1] - 10), (sk.head[0] - 1, sk.head[1] - 7)), TBRASS_R[4])
    p.put(p.rect(nx - 2, ny - 1, nx + 3, ny), hx("a84c4a"))
    p.put(p.rect(nx - 1, ny - 1, nx + 3, ny - 1), hx("d07a62"))
    p.put(p.px(nx - 3, ny) | p.px(nx - 4, ny + 1) | p.px(nx - 4, ny + 2) | p.px(nx - 3, ny + 3), hx("a84c4a"))
    # coat buttons
    for k in (4, 7, 10):
        p.put(p.px(nx + 2, ny + k), TBRASS_R[5])
    hx_, hy = sk.hand_b
    x = int(round(hx_)) - 7
    pole = p.rect(x, 5, x + 1, 46)
    p.put(R.dilate(pole) & ~pole & (p.rgba[..., 3] == 0) & p.rect(1, 1, 46, 46), TIDE_OUT)
    p.put(pole, TAR_R[4])
    p.put(p.rect(x + 1, 5, x + 1, 46), TAR_R[5])
    for y in (14, 30, 45):
        p.put(p.rect(x, y, x + 1, y), TBRASS_R[4])
    # back arm out to the pole, and the hand on it
    arm = p.cap((nx - 2, ny + 4), (x + 2, int(hy) - 3), 1.1)
    p.seg(arm, ramp(hx("241c1e"), hx("3a2c2c"), hx("4e3c3a"), hx("6a5450")), top=1, bottom=0, back=0, outline_color=TIDE_OUT)
    p.seg(p.ell(x + 1, int(hy) - 3, 1.5, 1.5), ramp(hx("8a6250"), hx("b08468"), hx("d8a888"), hx("f0c8a8")), outline_color=TIDE_OUT)
    # crook and lamp, swinging a little
    sway = [0, 0, 1, 0][f % 4]
    crook = p.line((x, 5), (x - 1, 3)) | p.line((x - 1, 3), (x - 3, 2)) | p.line((x - 3, 2), (x - 5, 3)) | p.px(x - 5, 4)
    p.put(crook, TBRASS_R[4])
    lx = x - 5 + sway
    halo = p.ell(lx + 0.5, 8.5, 5.4, 5.4) & (p.rgba[..., 3] == 0) & p.rect(1, 1, 46, 46)
    p.put(halo, (*LIGHT_R[4][:3], 60))
    lamp = p.rect(lx - 1, 7, lx + 1, 10)
    p.seg(lamp, TBRASS_R, top=0, bottom=0, back=0, outline_color=TIDE_OUT)
    p.put(lamp, LIGHT_R[4])
    p.put(p.rect(lx, 8, lx, 10), LIGHT_R[6 if f % 2 else 5])
    p.put(p.rect(lx - 1, 5, lx + 1, 6), TBRASS_R[4])
    p.put(p.px(lx, 5) | p.px(lx + 1, 5), TBRASS_R[6])
    p.put(p.rect(lx - 1, 11, lx + 1, 11), TBRASS_R[3])


def _acc_dregs(p, sk, f, talk):
    # A copper diving helmet tipped back off the head like a hood, porthole to the sky.
    cx, cy = sk.head[0] - 4.2, sk.head[1] - 3.6
    face = p.ell(sk.head[0] + 2.6, sk.head[1] + 1.6, 4.6, 4.6)
    dome = (p.ell(cx, cy, 7.4, 6.8) & ~face)
    p.seg(dome & p.rect(1, 1, 46, 46), TBRASS_R, top=1, bottom=1, back=1, outline_color=TIDE_OUT)
    # open rim resting on the hair
    rim = p.ell(cx + 4.4, cy + 2.6, 3.2, 6.4, 0.62) & ~p.ell(cx + 5.4, cy + 3.2, 3.2, 6.0, 0.62) & ~face
    p.put(rim & p.rect(1, 1, 46, 46), TBRASS_R[6])
    # porthole on top, one patched pane
    port = p.ell(cx - 1.4, cy - 2.0, 2.9, 2.7)
    p.seg(port, VERD_R, top=1, bottom=1, back=0, outline_color=TBRASS_R[2])
    p.put(p.ell(cx - 1.4, cy - 2.0, 1.6, 1.5), GLASS_R[2])
    p.put(p.px(cx - 2, cy - 3), GLASS_R[6])
    p.put(p.rect(cx - 5, cy + 2, cx - 3, cy + 4) & dome, VERD_R[4])                     # a verdigris patch, riveted
    p.put((p.px(cx - 5, cy + 2) | p.px(cx - 3, cy + 4)) & dome, SALT_R[6])
    # net bag of finds on the back hip
    hx_, hy = sk.hip
    sw = [0, 0, 1, 1][f % 4]
    bx, by = hx_ - 7 - sw * 0.5, hy + 1.5
    p.put(p.line((hx_ + 1, hy - 8), (bx + 2, by - 3)), ROPE_R[5])                         # strap
    bag = p.ell(bx, by, 4.6, 4.8)
    p.seg(bag, ramp(hx("241c1c"), hx("3a2e2a"), hx("4c3e36"), hx("6a5444")), top=0, bottom=1, back=1, outline_color=TIDE_OUT)
    for x, y, c in ((-2, 1, SALT_R[5]), (-1, 1, SALT_R[6]), (1, -1, TBRASS_R[5]), (2, -1, TBRASS_R[4]), (0, 3, hx("d07a62")),
                    (1, 2, hx("a84c4a")), (-2, -2, GLASS_R[5])):
        p.put(p.px(bx + x, by + y) & bag, c)
    yy, xx = np.indices((CELL, CELL))
    p.put(bag & ((xx + yy) % 4 == 0), ROPE_R[4])
    p.put(p.px(bx + 2 * (f % 2), by - 4), LIGHT_R[5])
    # waders' brass buckles and a jersey stripe or two
    nx, ny = sk.neck
    p.put(p.px(nx + 1, ny + 7) | p.px(nx - 1, ny + 7), TBRASS_R[5])


ACCESSORY = {"marl": _acc_marl, "dregs": _acc_dregs, "corra": _acc_corra, "wick": _acc_wick, "bran": _acc_bran, "odile": _acc_odile, "hask": _acc_hask,
             "tamsin": _acc_tamsin, "fen": _acc_fen, "jory": _acc_jory, "nell": _acc_nell}


def humanoid_frames(npc):
    rows = {}
    for kind in ("idle", "talk"):
        frames = []
        for f, pose in enumerate(_poses(kind)):
            sk = rig.build(pose)
            img = _compose(LOOKS[npc], sk)
            p = Painter(CELL, CELL)
            p.rgba[:] = img
            ACCESSORY[npc](p, sk, f, kind == "talk")
            if kind == "talk":
                p.put(_mouth(sk, f % 2 == 1), hx("2a1418"))
            frames.append((p.rgba.copy(), sk))
        rows[kind] = frames
    return rows


# ---------------------------------------------------------------------------
# Mott the Jarkeeper (freehand, 48x64)
# ---------------------------------------------------------------------------

MOTT_COAT = ramp(hx("1b2430"), hx("26364a"), hx("35506a"), hx("4f7290"), hx("7fa2bc"))


def mott(f, talk):
    p = Painter(48, 64)
    bob = [0, 0, 1, 1][f]
    sway = [0, 1, 0, -1][f]
    # stilt legs
    for x in (21, 26):
        p.put(p.line((x, 44), (x, 62)), WOOD_D)
        p.put(p.line((x + 1, 44), (x + 1, 62)), WOOD)
        p.put(p.rect(x - 1, 62, x + 2, 62), INK)
    # long coat
    coat = p.poly([(18, 18 + bob), (30, 18 + bob), (34, 48), (15, 48)])
    p.seg(coat, MOTT_COAT, top=1, bottom=1, back=1,
          details=[(p.line((24, 20 + bob), (24, 48)), 2)])
    # belt of jars
    for k, jx in enumerate((15, 19, 29, 33)):
        jy = 40 + (k % 2) + (sway if k % 2 else 0)
        jar = p.rect(jx - 1, jy, jx + 2, jy + 4)
        p.seg(jar, ramp(hx("2c4a48"), hx("3f6a68"), hx("6fb0a8"), hx("bff0e0")), top=1, bottom=0, back=0)
        glow = [CREAM, AMBER, AQUA, hx("c8f080")][(k + f) % 4]
        p.put(p.px(jx, jy + 2) | p.px(jx + 1, jy + 2), glow)
        p.put(p.rect(jx - 1, jy - 1, jx + 2, jy - 1), WOOD)
    # arms: long, thin; the front one gestures when talking
    p.put(p.line((29, 22 + bob), (32, 32 + bob)), INK)
    if talk:
        hand = (36, 20 + bob - (f % 2) * 2)
        p.put(p.line((29, 22 + bob), hand), INK)
        p.put(p.line((30, 22 + bob), (hand[0], hand[1] + 1)), MOTT_COAT[4])
    else:
        hand = (31, 33 + bob)
        p.put(p.line((30, 22 + bob), hand), MOTT_COAT[4])
    p.seg(p.ell(hand[0], hand[1], 1.3, 1.3), ramp(MAUVE, LILAC, MIST, BONE))
    # head: long pale face, tall hat
    head = p.ell(25, 13 + bob, 4.2, 5.2)
    p.seg(head, ramp(hx("8a8a7a"), hx("b8b8a2"), hx("dcdcc6"), hx("f0f0e0")), top=1, bottom=1, back=1)
    eyes_y = 12 + bob
    blink = f == 3 and not talk
    for ex in (25, 28):
        if blink:
            p.put(p.px(ex, eyes_y + 1), INK)
        else:
            p.put(p.px(ex, eyes_y), INK)
            p.put(p.px(ex, eyes_y + 1), AQUA)
    if talk and f % 2:
        p.put(p.rect(26, 16 + bob, 27, 17 + bob), hx("2a1418"))
    else:
        p.put(p.line((26, 16 + bob), (27, 16 + bob)), INK)
    brim = p.rect(17, 8 + bob, 33, 9 + bob)
    crown = p.poly([(20, 0 + bob + 1), (30, 1 + bob), (31, 8 + bob), (19, 8 + bob)])
    hat = ramp(hx("161a22"), hx("222a36"), hx("303c4c"), hx("4a5a70"))
    p.seg(crown, hat, top=1, bottom=0, back=1)
    p.seg(brim, hat, top=1, bottom=1, back=0)
    p.put(p.rect(20, 6 + bob, 30, 6 + bob), hx("6fb0a8"))
    return p.rgba


# ---------------------------------------------------------------------------
# Portraits
# ---------------------------------------------------------------------------

PORTRAIT_BG = {
    "wick": hx("4a3a28"), "pell": hx("23304f"), "bran": hx("4a2a22"), "odile": hx("3a2c4a"),
    "hask": hx("3a2a2a"), "tamsin": hx("1f3a44"), "fen": hx("243a2c"), "jory": hx("4a3a1e"),
    "mott": hx("1a2630"), "nell": hx("44302a"), "corra": hx("22303a"),
    "marl": hx("16302a"), "dregs": hx("3c1c26"),
}
# Portrait rows added after the first set was published: appended, so existing rows never move.
PORTRAIT_LATER = ("marl", "dregs")


def _frame_portrait(bg, crop, scale):
    """48x48: a vignetted background panel with `crop` scaled up and centred."""
    p = Painter(48, 48)
    base = np.array(bg[:3], dtype=np.float32)
    yy, xx = np.mgrid[0:48, 0:48]
    d = np.hypot(xx - 23.5, yy - 20) / 34.0
    shade = np.clip(1.25 - d, 0.55, 1.2)[..., None]
    p.rgba[..., :3] = np.clip(base * shade, 0, 255).astype(np.uint8)
    p.rgba[..., 3] = 255
    # dithered light from the top left
    p.put(((xx + yy) % 4 == 0) & (xx + yy < 18), tuple(int(min(255, c * 1.35)) for c in bg[:3]) + (255,))
    big = np.kron(crop, np.ones((scale, scale, 1), dtype=np.uint8))
    h, w = big.shape[:2]
    oy, ox = 48 - h, (48 - w) // 2
    region = p.rgba[max(oy, 0):, max(ox, 0):max(ox, 0) + w]
    src = big[max(-oy, 0):, max(-ox, 0):max(-ox, 0) + region.shape[1]]
    p.rgba[max(oy, 0):, max(ox, 0):max(ox, 0) + w] = over(region, src[: region.shape[0]])
    # frame
    p.put(p.rect(0, 0, 47, 0) | p.rect(0, 47, 47, 47) | p.rect(0, 0, 0, 47) | p.rect(47, 0, 47, 47), INK)
    p.put(p.rect(1, 1, 46, 1) | p.rect(1, 1, 1, 46), GOLD_L)
    p.put(p.rect(1, 46, 46, 46) | p.rect(46, 1, 46, 46), GOLD_D)
    return p.rgba


def _crop_head(img, cx, cy, w=22, h=24):
    """Head-and-shoulders crop around (cx, cy) (head centre), padded with transparency."""
    pad = np.zeros((img.shape[0] + 64, img.shape[1] + 64, 4), dtype=np.uint8)
    pad[32:32 + img.shape[0], 32:32 + img.shape[1]] = img
    x0, y0 = int(round(cx)) - w // 2 + 32, int(round(cy)) - 12 + 32
    return pad[y0:y0 + h, x0:x0 + w]


def portraits(humanoids, mott_rows):
    import props as PR
    out = {}
    for npc, rows in humanoids.items():
        pair = []
        for img, sk in (rows["idle"][0], rows["talk"][1]):
            # face the viewer a little: mirror so the figure looks right-to-left at the player
            crop = _crop_head(img, sk.head[0] + 1, sk.head[1])
            pair.append(_frame_portrait(PORTRAIT_BG[npc], crop, 2))
        out[npc] = pair
    pair = []
    for img in (mott_rows["idle"][0], mott_rows["talk"][1]):
        crop = _crop_head(img, 25, 13, w=22, h=24)
        pair.append(_frame_portrait(PORTRAIT_BG["mott"], crop, 2))
    out["mott"] = pair
    # Pell is the merchant prop (moth-folk); talking = antennae twitch + blink.
    pair = []
    for f in (0, 3):
        img = PR.merchant(f)
        crop = _crop_head(img, 27, 14, w=22, h=24)
        pair.append(_frame_portrait(PORTRAIT_BG["pell"], crop, 2))
    out["pell"] = pair
    return out


# ---------------------------------------------------------------------------
# Hub stalls, quest marks
# ---------------------------------------------------------------------------

def stall_tamsin(f):
    p = Painter(32, 32)
    # map table on trestles, with a pinned map and an easel behind
    p.put(p.line((22, 8), (26, 30)) | p.line((29, 8), (26, 30)), WOOD_D)
    easel = p.rect(19, 6, 31, 18)
    p.seg(easel, ramp(hx("8a7a5a"), hx("bfae86"), BONE, WHITE), top=1, bottom=0, back=0)
    p.put(p.line((21, 9), (29, 15)) | p.line((22, 15), (28, 9)), hx("6b8aa8"))
    p.put(p.px(25, 12), RED)
    top = p.rect(2, 21, 22, 23)
    p.seg(top, WOOD_RAMP, top=1, bottom=1, back=0)
    for x in (4, 19):
        p.put(p.line((x, 24), (x, 30)), WOOD_D)
    p.put(p.rect(6, 19, 15, 20), BONE)
    p.put(p.px(8, 19) | p.px(12, 20), hx("6b8aa8"))
    p.put(p.px(17, 19) | p.px(17, 20), AMBER if f % 2 else CREAM)
    return p.rgba


def stall_fen(f):
    p = Painter(32, 32)
    # a low cot with a blanket, a kettle on a stand and herb pots
    cot = p.rect(1, 24, 20, 27)
    p.seg(cot, WOOD_RAMP, top=1, bottom=1, back=0)
    p.seg(p.rect(2, 22, 19, 24), ramp(hx("2f5a3f"), hx("4d8a48"), hx("8cc25a"), hx("c6e27a")), top=1, bottom=0, back=0)
    p.put(p.line((2, 28), (2, 30)) | p.line((19, 28), (19, 30)), WOOD_D)
    for k, x in enumerate((23, 28)):
        pot = p.rect(x - 2, 26, x + 1, 30)
        p.seg(pot, ramp(EMBER_D, RUST, hx("b0604a"), hx("d08a6a")), top=1, bottom=0, back=0)
        p.put(p.px(x - 1, 24 + (k + f) % 2) | p.px(x, 23) | p.px(x - 2, 23), LEAF)
        p.put(p.px(x - 1, 22), LIME)
    steam = (f % 2)
    p.put(p.px(11, 19 - steam) | p.px(12, 18 - steam), MIST)
    return p.rgba


def stall_nell(f):
    p = Painter(32, 32)
    # a workbench with a half-built metal bird and a toolbox
    bench = p.rect(4, 22, 27, 24)
    p.seg(bench, WOOD_RAMP, top=1, bottom=1, back=0)
    p.put(p.line((6, 25), (6, 30)) | p.line((25, 25), (25, 30)), WOOD_D)
    box = p.rect(8, 26, 15, 30)
    p.seg(box, ramp(EMBER_D, RUST, RED, ORANGE), top=1, bottom=0, back=0)
    bird = p.ell(18, 18, 3.2, 2.4)
    p.seg(bird, STEEL_RAMP)
    p.put(p.line((21, 17), (23, 16)), GOLD)
    p.put(p.px(19, 17), AQUA if f % 2 else CYAN)
    wing = p.poly([(16, 17), (13 - (f % 2), 13), (18, 16)])
    p.seg(wing, STEEL_RAMP, outline=True)
    p.put(p.px(9, 21) | p.px(10, 21) | p.px(12, 20), GOLD_L)
    return p.rgba


def mark(kind, f):
    p = Painter(12, 12)
    bob = [0, 0, -1, -1][f]
    if kind == "talking":
        bubble = p.rect(1, 2, 10, 8)
        p.seg(bubble, ramp(hx("b8b0c8"), MIST, BONE, WHITE), top=1, bottom=0, back=0)
        p.put(p.px(3, 9) | p.px(4, 9) | p.px(3, 10), INK)
        p.put(p.px(4, 9), BONE)
        for k, x in enumerate((3, 5, 7)):
            if k <= f % 4 or f == 3:
                p.put(p.px(x + 0.5, 5), INK)
        return p.rgba
    # Shapes differ, not just colours: available = "!" on its own, turn-in = "?" in a round
    # gold badge, pending (talk to them later) = a grey hourglass.
    if kind == "available":
        r = ramp(GOLD_D, GOLD, AMBER, CREAM)
        glyph = p.rect(5, 1 + bob, 6, 6 + bob) | p.rect(5, 8 + bob, 6, 9 + bob)
        p.seg(glyph, r, top=1, bottom=0, back=0, diag=True)
        if f in (1, 2):
            p.put(p.px(8, 2 + bob), CREAM)
    elif kind == "turn_in":
        disc = p.ell(5.5, 6.0 + bob, 4.6, 4.6)
        p.seg(disc, ramp(GOLD_D, GOLD, AMBER, CREAM), top=1, bottom=1, back=0, diag=True)
        q = (p.rect(4, 3 + bob, 6, 3 + bob) | p.rect(7, 4 + bob, 7, 5 + bob)
             | p.rect(6, 6 + bob, 6, 6 + bob) | p.rect(5, 7 + bob, 5, 7 + bob)
             | p.rect(5, 9 + bob, 5, 9 + bob))
        p.put(q, INK)
        if f in (1, 2):
            p.put(p.px(3, 3 + bob), CREAM)
    else:
        r = ramp(STONE_D, STONE_L, STONE_LL, MIST)
        caps = p.rect(2, 1 + bob, 9, 1 + bob) | p.rect(2, 10 + bob, 9, 10 + bob)
        glass = (p.poly([(3, 2 + bob), (9, 2 + bob), (6.5, 6 + bob), (5.5, 6 + bob)])
                 | p.poly([(5.5, 6 + bob), (6.5, 6 + bob), (9, 10 + bob), (3, 10 + bob)]))
        p.seg(glass, ramp(STONE_LL, MIST, MIST, MIST), top=0, bottom=0, back=0, diag=True)
        p.seg(caps, r, top=1, bottom=0, back=0)
        # sand: a pile below and a trickle that blinks
        p.put(p.rect(4, 9 + bob, 7, 9 + bob) | p.rect(5, 8 + bob, 6, 8 + bob), AMBER)
        if f % 2 == 0:
            p.put(p.px(5, 6 + bob) | p.px(6, 7 + bob), AMBER)
    return p.rgba


def _sheet(rows, cw, ch):
    cols = max(len(r) for r in rows)
    out = np.zeros((len(rows) * ch, cols * cw, 4), dtype=np.uint8)
    for ri, frames in enumerate(rows):
        for ci, fr in enumerate(frames):
            out[ri * ch:(ri + 1) * ch, ci * cw:(ci + 1) * cw] = fr
    return out, cols


def build(out_root):
    d = os.path.join(out_root, "npcs")
    os.makedirs(d, exist_ok=True)
    meta = {}

    def save(key, rows, cell, anchor, anims, note=None):
        sheet, cols = _sheet(rows, *cell)
        Image.fromarray(sheet, "RGBA").save(os.path.join(d, f"{key}.png"))
        meta[key] = {"sheet": f"res://assets/npcs/{key}.png", "cell": list(cell), "columns": cols,
                     "anchor": anchor, "animations": anims}
        if note:
            meta[key]["note"] = note

    talk_anims = {"idle": {"row": 0, "frames": 4, "fps": 5, "loop": True},
                  "talk": {"row": 1, "frames": 4, "fps": 8, "loop": True}}
    humanoids = {}
    for npc in LOOKS:
        rows = humanoid_frames(npc)
        humanoids[npc] = rows
        save(npc, [[im for im, _ in rows["idle"]], [im for im, _ in rows["talk"]]], (CELL, CELL),
             list(rig.ANCHOR), talk_anims)
    mrows = {"idle": [mott(f, False) for f in range(4)], "talk": [mott(f, True) for f in range(4)]}
    save("mott", [mrows["idle"], mrows["talk"]], (48, 64), [24, 62], talk_anims,
         note="Mott the Jarkeeper: stilts and a tall hat, taller than the rig")

    pr = portraits(humanoids, mrows)
    order = sorted(k for k in pr if k not in PORTRAIT_LATER) + list(PORTRAIT_LATER)
    save("portraits", [pr[k] for k in order], (48, 48), [24, 24],
         {k: {"row": i, "frames": 2, "fps": 6, "loop": True} for i, k in enumerate(order)},
         note="dialogue portraits: one row per NPC, frame 0 neutral, frame 1 talking")
    stalls = {"tamsin_stall": stall_tamsin, "fen_stall": stall_fen, "nell_stall": stall_nell}
    sk = sorted(stalls)
    save("stalls", [[stalls[k](f) for f in range(2)] for k in sk], (32, 32), [16, 31],
         {k: {"row": i, "frames": 2, "fps": 2, "loop": True} for i, k in enumerate(sk)},
         note="hub furniture of rescued NPCs, drawn beside them")
    mk = ["available", "turn_in", "pending", "talking"]
    save("marks", [[mark(k, f) for f in range(4)] for k in mk], (12, 12), [6, 11],
         {k: {"row": i, "frames": 4, "fps": 4, "loop": True} for i, k in enumerate(mk)},
         note="quest markers over NPCs; `talking` = someone is in a dialogue")
    # Sheet keys for npcs.json `sprite` / `stall` / `portrait`.
    with open(os.path.join(d, "npcs.json"), "w") as f:
        json.dump(meta, f, indent=2)


if __name__ == "__main__":
    import sys
    root = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", "godot", "assets"))
    build(root)
    print("built npcs ->", os.path.join(root, "npcs"), file=sys.stderr)
