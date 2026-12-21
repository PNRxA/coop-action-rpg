"""Lantern Trials props (docs/TRIALS.md): the Trial Gate in Lanternrest (a stone arch with three
hanging lanterns over a sealed seam of light), a trial room's bell, the Twinlock Vault's
pressure plate, the Gloam Crossing's lantern and its altar. Registered into props.PROPS
(props/trial_*.png).

The trials' look: weathered lantern-stone (the hub's) with brass fittings and a teal "seal"
light that marks every trial mechanic (plates, the bell, the gate's seam), so the mechanic
pieces read the same in all three rooms against ruins, foundry and crystal rock.
"""
from __future__ import annotations

import math

from painter import Painter, ramp
from palette import *  # noqa: F401,F403

STONE_R = ramp(STONE_D, STONE, STONE_L, STONE_LL, MIST)
BRASS_R = ramp(GOLD_D, GOLD_D, GOLD, GOLD_L, CREAM)
IRON_R = ramp(NIGHT, STONE_D, STEEL_D, STEEL, STEEL_L)
SEAL_R = ramp(TEAL_D, TEAL, CYAN, AQUA, WHITE)
FLAME_R = ramp(RUST, ORANGE, AMBER, CREAM, WHITE)
WOOD_R = ramp(EARTH_D, WOOD_D, WOOD, WOOD_L, hx("c89a6a"))
OUT = INK
SEAL_GLOW = (143, 240, 224)
WARM_GLOW = (245, 196, 90)


def _flame(p, cx, base, h, f, scale=1.0):
    fl = [0.0, 0.6, 1.0, 0.4, -0.3, 0.2][f % 6] * scale
    outer = p.poly([(cx - 2 * scale, base), (cx + fl * 0.6, base - h - fl), (cx + 2 * scale, base)]) \
        | p.ell(cx, base - 1, 2.2 * scale, 1.6 * scale)
    p.seg(outer, FLAME_R, top=0, bottom=0, back=0, outline=False, details=[(outer, 4)])
    p.put(p.ell(cx, base - 1, 1.0 * scale, 0.9 * scale), CREAM)


def _inside(p):
    """Everything but the cell's outer ring (glows never touch the cell's edges)."""
    h, w = p.rgba.shape[:2]
    return p.rect(1, 1, w - 2, h - 2)


def _halo(p, cx, cy, r, color, alpha):
    clear = p.rgba[..., 3] == 0
    p.put(p.ell(cx, cy, r, r) & clear & _inside(p), (*color, alpha))


def _small_lantern(p, cx, top, f, lit=True):
    """A hand lantern hanging from (cx, top): brass cap, glass, flame."""
    p.put(p.line((cx, top), (cx, top + 2)), STEEL_D)
    body = p.rect(cx - 3, top + 3, cx + 3, top + 10)
    if lit:
        _halo(p, cx, top + 7, 6.5 + (f % 3) * 0.4, WARM_GLOW, 55)
        p.put(body, (178, 102, 48, 255))
        p.put(p.rect(cx - 2, top + 4, cx + 2, top + 9), (226, 150, 70, 255))
        _flame(p, cx, top + 9, 4, f, 0.8)
    else:
        p.put(body, (58, 52, 74, 255))
    p.put(p.line((cx - 3, top + 3), (cx - 3, top + 10)) | p.line((cx + 3, top + 3), (cx + 3, top + 10)), OUT)
    p.seg(p.rect(cx - 3, top + 2, cx + 3, top + 3), BRASS_R, top=1, bottom=0, back=0)
    p.seg(p.rect(cx - 3, top + 10, cx + 3, top + 11), BRASS_R, top=1, bottom=0, back=0)


def trial_gate(f=0):
    """48x64: two pillars and a lintel of lantern-stone; three lanterns hang from it; between
    the pillars a sealed door with a teal seam that breathes; a brass plaque."""
    p = Painter(48, 64)
    # Pillars and lintel.
    for x0 in (3, 37):
        p.seg(p.rect(x0, 12, x0 + 7, 63), STONE_R, top=1, bottom=0, back=1, outline_color=OUT,
              details=[(p.line((x0, 26), (x0 + 7, 26)), 2), (p.line((x0, 42), (x0 + 7, 42)), 2)])
        p.seg(p.rect(x0 - 1, 58, x0 + 8, 63), STONE_R, top=1, bottom=0, back=1, outline_color=OUT)
    arch = p.poly([(1, 13), (6, 5), (24, 1), (42, 5), (47, 13), (40, 14), (24, 10), (8, 14)])
    p.seg(arch, STONE_R, top=1, bottom=1, back=1, outline_color=OUT,
          details=[(p.line((12, 9), (36, 9)), 3)])
    # Keystone with the seal mark.
    p.seg(p.poly([(20, 1), (28, 1), (27, 9), (21, 9)]), STONE_R, top=1, bottom=1, back=1, outline_color=OUT)
    p.put(p.ell(24, 5, 1.6, 1.6), SEAL_R[4])
    # The sealed door: dark stone leaves with a breathing seam of light.
    door = p.rect(11, 15, 36, 63)
    p.put(door, hx("1c1828"))
    p.seg(p.rect(11, 15, 23, 63), STONE_R, top=0, bottom=0, back=1, front=0, outline=False,
          details=[(p.line((13, 30), (21, 30)), 1), (p.line((13, 46), (21, 46)), 1)])
    p.seg(p.rect(25, 15, 36, 63), STONE_R, top=0, bottom=0, back=1, front=0, outline=False,
          details=[(p.line((26, 30), (34, 30)), 1), (p.line((26, 46), (34, 46)), 1)])
    breathe = 0.5 + 0.5 * math.sin(f * math.pi / 3)
    seam = p.rect(23, 16, 24, 62)
    p.put(seam, (*SEAL_GLOW, int(170 + 85 * breathe)))
    p.put(p.rect(22, 20, 25, 58) & ~seam & ~p.rect(11, 15, 22, 63) & ~p.rect(26, 15, 36, 63),
          (*SEAL_GLOW, int(60 + 60 * breathe)))
    # Three lanterns from the lintel.
    for k, x in enumerate((13, 24, 35)):
        _small_lantern(p, x, 11 + (2 if k == 1 else 0), (f + k * 2) % 6)
    # Brass plaque.
    p.seg(p.rect(16, 50, 31, 55), BRASS_R, top=1, bottom=1, back=1, outline_color=OUT)
    p.put(p.line((18, 52), (29, 52)), GOLD_D)
    return p.rgba


def trial_bell(ring=0, f=0):
    """32x48: a wooden frame on a stone foot with a brass bell; `ring` swings it."""
    p = Painter(32, 48)
    p.seg(p.poly([(4, 47), (6, 42), (26, 42), (28, 47)]), STONE_R, top=1, bottom=1, back=1, outline_color=OUT)
    for x in (7, 23):
        p.seg(p.rect(x, 9, x + 2, 42), WOOD_R, top=0, bottom=0, back=1, outline_color=OUT)
    p.seg(p.rect(5, 7, 27, 10), WOOD_R, top=1, bottom=1, back=1, outline_color=OUT)
    swing = [0, 2.5, 0, -2.5][f % 4] * ring
    a = math.radians(swing * 6)
    cx, top = 16, 11
    def rot(x, y):
        dx, dy = x - cx, y - top
        return (cx + dx * math.cos(a) - dy * math.sin(a), top + dx * math.sin(a) + dy * math.cos(a))
    bell = p.poly([rot(13, 12), rot(19, 12), rot(21, 20), rot(24, 26), rot(8, 26), rot(11, 20)])
    p.seg(bell, BRASS_R, top=1, bottom=1, back=1, outline_color=OUT,
          details=[(p.line(rot(10, 23), rot(22, 23)), 2)])
    clap = p.ell(*rot(16 - swing * 0.6, 27.5), 1.6, 1.6)
    p.seg(clap, IRON_R, top=1, bottom=0, back=0, outline_color=OUT)
    # The seal mark on the foot; it glows while ringing.
    p.put(p.ell(16, 44.5, 2, 1.2), SEAL_R[5] if ring else SEAL_R[3])
    if ring:
        for k in range(3):
            r = 9 + k * 4 + (f % 2)
            arc = p.ell(16, 19, r, r * 0.8) & ~p.ell(16, 19, r - 1, r * 0.8 - 1) & (p.rgba[..., 3] == 0)
            arc &= ~p.rect(9, 6, 23, 30) & _inside(p)
            p.put(arc, (*SEAL_GLOW, 140 - k * 35))
    return p.rgba


def trial_plate(state="off", f=0):
    """16x16 (feet at the bottom): a brass pressure plate set in a stone rim; its seal glyph
    is dark (off), bright and humming (held), or a calm steady ring once its lock is open."""
    p = Painter(16, 16)
    p.seg(p.rect(0, 12, 15, 15), STONE_R, top=1, bottom=0, back=1, outline_color=OUT)
    sink = 1 if state == "held" else 0
    p.seg(p.rect(2, 10 + sink, 13, 12), BRASS_R, top=1, bottom=0, back=1, outline_color=OUT)
    glyph = p.rect(6, 13, 9, 14)
    if state == "off":
        p.put(glyph, SEAL_R[2])
    elif state == "held":
        pulse = [0, 1, 2, 1][f % 4]
        p.put(glyph, SEAL_R[5])
        p.put(p.rect(4 - pulse // 2, 9 - pulse, 11 + pulse // 2, 9 - pulse) & (p.rgba[..., 3] == 0),
              (*SEAL_GLOW, 200))
    else:
        p.put(glyph, SEAL_R[4])
        p.put(p.rect(5, 9, 10, 9) & (p.rgba[..., 3] == 0), (*SEAL_GLOW, 110))
    return p.rgba


def trial_lantern(held=False, f=0):
    """16x24 (feet at the bottom): the trial's lantern, a tall brass-capped lantern with a
    big warm flame; on the ground it stands on its foot, held it hangs from its ring. (No
    painted halo: the game lights the room from it.)"""
    p = Painter(16, 24)
    p.put(p.ell(8, 3, 1.8, 1.6) & ~p.ell(8, 3, 0.8, 0.7), BRASS_R[3])
    p.seg(p.poly([(3, 7), (8, 3), (13, 7)]), BRASS_R, top=1, bottom=0, back=1, outline_color=OUT)
    glass = p.rect(4, 8, 12, 19)
    p.put(glass, (178, 102, 48, 255))
    p.put(p.rect(5, 9, 11, 18), (232, 160, 80, 255))
    _flame(p, 8, 18, 7, f, 1.1)
    p.put(p.line((4, 8), (4, 19)) | p.line((12, 8), (12, 19)) | p.line((8, 8), (8, 10)), OUT)
    p.seg(p.rect(3, 19, 13, 21), BRASS_R, top=1, bottom=1, back=1, outline_color=OUT)
    if not held:
        p.seg(p.poly([(4, 21), (12, 21), (13, 23), (3, 23)]), IRON_R, top=1, back=1, outline_color=OUT)
    return p.rgba


def trial_altar(lit=False, f=0):
    """32x32 (feet at the bottom): a stone altar with an empty brass cradle; lit, the lantern
    stands in it and the altar's seal ring glows."""
    p = Painter(32, 32)
    p.seg(p.poly([(3, 31), (5, 24), (27, 24), (29, 31)]), STONE_R, top=1, bottom=1, back=1, outline_color=OUT,
          details=[(p.line((7, 28), (25, 28)), 2)])
    p.seg(p.rect(9, 16, 23, 24), STONE_R, top=1, bottom=0, back=1, outline_color=OUT)
    p.seg(p.rect(6, 14, 26, 17), STONE_R, top=1, bottom=1, back=1, outline_color=OUT)
    ring = p.ell(16, 20, 4, 2.4) & ~p.ell(16, 20, 2.4, 1.2)
    p.put(ring, SEAL_R[5] if lit else SEAL_R[2])
    # The cradle (two brass prongs).
    for x in (11, 21):
        p.seg(p.rect(x - 1, 8, x, 14), BRASS_R, top=1, bottom=0, back=1, outline_color=OUT)
    if lit:
        lan = p.rect(13, 3, 19, 12)
        p.put(lan, (178, 102, 48, 255))
        p.put(p.rect(14, 4, 18, 11), (236, 170, 90, 255))
        _flame(p, 16, 11, 5, f, 1.0)
        p.put(p.line((13, 3), (13, 12)) | p.line((19, 3), (19, 12)), OUT)
        p.seg(p.rect(12, 2, 20, 3), BRASS_R, top=1, bottom=0, back=0)
        for k in range(4):
            a = k * math.pi / 2 + f * 0.25
            tip = (16 + 13 * math.cos(a), 8 + 6 * math.sin(a))
            p.put(p.px(int(tip[0]), int(tip[1])) & (p.rgba[..., 3] == 0) & _inside(p), (*SEAL_GLOW, 200))
    return p.rgba


PROPS = {
    "trial_gate": dict(cell=(48, 64), anchor=[24, 63], collision=None, rows=lambda: [
        ("idle", [trial_gate(f) for f in range(6)], 6, True)],
        note="the Trial Gate (Lanternrest): Up = the trial board"),
    "trial_bell": dict(cell=(32, 48), anchor=[16, 47], collision=None, rows=lambda: [
        ("idle", [trial_bell(0, 0)], 1, False),
        ("ring", [trial_bell(1, f) for f in range(4)], 10, True)],
        note="a trial room's bell: Up = begin / leave"),
    "trial_plate": dict(cell=(16, 16), anchor=[8, 15], collision=None, rows=lambda: [
        ("off", [trial_plate("off")], 1, False),
        ("held", [trial_plate("held", f) for f in range(4)], 10, True),
        ("open", [trial_plate("open")], 1, False)],
        note="Twinlock Vault pressure plate (off / held / its lock open)"),
    "trial_lantern": dict(cell=(16, 24), anchor=[8, 23], collision=None, rows=lambda: [
        ("lit", [trial_lantern(False, f) for f in range(6)], 9, True),
        ("held", [trial_lantern(True, f) for f in range(6)], 9, True)],
        note="Gloam Crossing's lantern (on the ground / carried)"),
    "trial_altar": dict(cell=(32, 32), anchor=[16, 31], collision=None, rows=lambda: [
        ("idle", [trial_altar(False)], 1, False),
        ("lit", [trial_altar(True, f) for f in range(6)], 9, True)],
        note="Gloam Crossing's altar (the lantern's goal)"),
}

# Everything stands on the bottom row of its cell (the anchor); the gate's pillars are full
# height, its lintel touches the top.
EDGE_OK = {k: ("bottom",) for k in PROPS}
EDGE_OK["trial_gate"] = ("bottom", "top", "left", "right")
EDGE_OK["trial_plate"] = ("bottom", "left", "right")
