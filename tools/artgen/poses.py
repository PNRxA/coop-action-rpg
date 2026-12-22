"""The pose table of the paper doll: 128 frames, one `Pose` each, in the rows of `rig.ANIMS`.

`rig.all_frames()` reads it and everything uses that: `parts.py`, `characters.py`, previews and
`verify.py`. After a change here every variant has to be regenerated together
(`generate.py characters cos_catalog`) and checked (`doll_check.py`).

Every pose goes through `pose()`, which nudges the head by less than half a pixel so that its
centre always lies on a pixel centre: hats, hair and faces keep exactly the same pixels from frame
to frame instead of boiling. Raised arms are a little longer (`reach`): a hand that is up has to
clear the hat to be read at 1x.
"""
from __future__ import annotations

import math

import rig
from raster import add
from rig import Pose


# Directions whose pixel steps are even (slopes 0, 1:3, 1:2, 1:1 ...): blades and shafts keep them.
CLEAN = sorted(q + s * a for q in range(-360, 361, 90) for a in (0.0, 18.434949, 26.565051, 45.0) for s in (-1, 1))


def pose(**kw):
    kw.setdefault("head_rot", 0.0)
    for k in ("weapon", "tool_dir"):
        if kw.get(k) is not None:
            kw[k] = min(CLEAN, key=lambda a: (abs(a - kw[k]), a))
    p = Pose(**kw)
    x, y = rig.build(p).head
    p.head = (p.head[0] + math.floor(x) + 0.5 - x, p.head[1] + math.floor(y) + 0.5 - y)
    return p


REST_HAIR = ((0, 0), (0, 0), (0, 0.5), (0.5, 0))
BREATH = (0, 1, 1, 0)           # the hips and chest sink first ...
NOD = (0, -1, 0, 1)             # ... the head follows one frame later


def _idle():
    out = []
    for i in range(4):
        out.append(pose(hip=(0, BREATH[i]), lean=3, head=(0, NOD[i]),
                        arm_f=((14, 44), (12, 40), (9, 36), (12, 40))[i],
                        arm_b=((-14, 16), (-12, 20), (-9, 24), (-12, 20))[i],
                        foot_f=(3.5, 0), foot_b=(-3.0, 0), weapon=116,
                        hair=REST_HAIR[i], cape=(0.14, 0.12, 0.16, 0.20)[i],
                        cape_lift=(0, 0, 0.04, 0.06)[i]))
    return out


def _run():
    # Two steps of three frames: contact, down (the other leg passes), push-off.
    step = [
        dict(hip=(1, 1), lean=17, near=(7.4, -0.4), far=(-6.2, -2.0), toe_n=112, toe_f=48),
        dict(hip=(1, 1), lean=19, near=(1.0, 0.0), far=(-5.4, -4.6), toe_n=None, toe_f=14),
        dict(hip=(1, 0), lean=16, near=(-5.6, -0.1), far=(6.0, -4.4), toe_n=58, toe_f=84),
    ]
    swing = [1.0, 0.45, -0.5, -1.0, -0.45, 0.5]          # +1: near leg in front
    capes = [(0.70, 0.02), (0.78, 0.10), (0.74, -0.06)] * 2
    hairs = [(1.6, 0.6), (2.2, 1.2), (1.8, -0.4)] * 2
    heads = [0, 0, 1] * 2                                # the head smooths the bob out
    out = []
    for i in range(6):
        s, sw = step[i % 3], swing[i]
        near_is_f = i < 3
        ff, fb = (s["near"], s["far"]) if near_is_f else (s["far"], s["near"])
        tf, tb = (s["toe_n"], s["toe_f"]) if near_is_f else (s["toe_f"], s["toe_n"])
        out.append(pose(hip=s["hip"], lean=s["lean"], head=(0, heads[i]),
                        arm_f=(-4 - 30 * sw, 62 - 22 * sw), arm_b=(-2 + 44 * sw, 48 + 40 * sw),
                        foot_f=ff, foot_b=fb, toe_f=tf, toe_b=tb, weapon=112 - 9 * sw,
                        hair=hairs[i], cape=capes[i][0], cape_lift=capes[i][1]))
    return out


def _jump():
    return [
        pose(hip=(0, 1), lean=16, arm_f=(-30, 20), arm_b=(-60, -35), foot_f=(3.5, -2.5),
             foot_b=(-3.0, -1.0), toe_f=70, toe_b=50, weapon=100, hair=(0, 1.0),
             cape=0.25, cape_lift=0.25),
        pose(hip=(0.5, -4), lean=5, arm_f=(84, 122), arm_b=(-38, -14), foot_f=(2.8, -6.6),
             foot_b=(-3.4, -2.2), toe_f=66, toe_b=14, weapon=146, hair=(0.8, -1.2),
             cape=0.26, cape_lift=-0.12),
    ]


def _fall():
    return [
        pose(hip=(0, -3), lean=-3, arm_f=(82, 120), arm_b=(-100, -140), foot_f=(4.2, -4.2),
             foot_b=(-2.8, -1.4), toe_f=62, toe_b=20, weapon=140, hair=(0.6, 2.0),
             cape=0.40, cape_lift=0.80),
        pose(hip=(0, -3), lean=-5, arm_f=(86, 124), arm_b=(-108, -150), foot_f=(4.2, -4.8),
             foot_b=(-3.2, -1.0), toe_f=58, toe_b=14, weapon=146, hair=(0.6, 3.0),
             cape=0.46, cape_lift=0.96),
    ]


def _dash():
    return [
        pose(hip=(-1, 2), lean=36, head_rot=8, arm_f=(-62, -48), arm_b=(-84, -64),
             foot_f=(6.5, 0), foot_b=(-8.5, -1.0), toe_f=100, toe_b=50, weapon=-98,
             hair=(3.0, 0.5), cape=0.94, cape_lift=0.0),
        pose(hip=(0, 2), lean=40, head_rot=8, arm_f=(-70, -56), arm_b=(-92, -70),
             foot_f=(7.5, -1.2), foot_b=(-8.8, -2.2), toe_f=92, toe_b=40, weapon=-94,
             hair=(4.0, 1.0), cape=1.0, cape_lift=0.12),
    ]


def _slash_side():
    return [
        # coiled: weight on the back leg, blade behind the head
        pose(hip=(-3, 1), lean=-13, arm_f=(212, 226), arm_b=(48, 86), foot_f=(4.0, -0.8),
             foot_b=(-4.0, 0), toe_f=112, weapon=-112, hair=(-0.6, 0), cape=0.06),
        # impact: a deep lunge, the whole side of the body drives the blade
        pose(hip=(-2.0, 2), lean=27, arm_f=(72, 88), arm_b=(-78, -58), foot_f=(8.0, 0),
             foot_b=(-7.0, 0), toe_b=60, weapon=88, hair=(2.6, 0.5), cape=0.42,
             cape_lift=0.05, smear=True),
        pose(hip=(0.5, 2), lean=30, arm_f=(52, 52), arm_b=(-92, -72), foot_f=(8.0, 0),
             foot_b=(-7.0, 0), toe_b=60, weapon=58, hair=(2.2, 1.2), cape=0.86,
             cape_lift=0.12),
        # the blade has swung through low, the cloak arrives last
        pose(hip=(0, 1), lean=16, arm_f=(6, 18), arm_b=(-40, -16), foot_f=(6.5, 0),
             foot_b=(-4.5, 0), weapon=36, hair=(0.6, 0.5), cape=0.62, cape_lift=0.05),
    ]


def _slash_up():
    return [
        pose(hip=(-0.5, 3), lean=20, arm_f=(-34, -6), arm_b=(30, 66), foot_f=(4.5, 0),
             foot_b=(-4.0, 0), weapon=-62, hair=(0, 1.0), cape=0.12),
        pose(hip=(0, 0), lean=0, arm_f=(96, 142), arm_b=(-46, -20), foot_f=(4.0, 0),
             foot_b=(-3.5, 0), weapon=153, hair=(0.5, -1.0), cape=0.10,
             cape_lift=-0.2, smear=True),
        pose(hip=(0.5, -1), lean=-10, arm_f=(118, 150), arm_b=(-64, -44), foot_f=(3.5, -0.8),
             foot_b=(-3.0, -0.8), toe_f=56, toe_b=56, weapon=186, hair=(0.5, -1.5), cape=0.16,
             cape_lift=-0.1),
        pose(hip=(0, 0), lean=-4, arm_f=(76, 122), arm_b=(-30, -4), foot_f=(3.5, 0),
             foot_b=(-3.0, 0), weapon=160, hair=(0, 1.0), cape=0.24, cape_lift=0.12),
    ]


def _slash_down():
    return [
        pose(hip=(-0.5, -6), lean=-10, arm_f=(122, 156), arm_b=(96, 138), foot_f=(4.0, -8.5),
             foot_b=(-2.6, -7.5), toe_f=62, toe_b=20, weapon=196, hair=(0, 0.5), cape=0.24,
             cape_lift=0.3),
        pose(hip=(-0.5, -6), lean=22, arm_f=(58, 30), arm_b=(48, 24), foot_f=(1.0, -8.0),
             foot_b=(-5.4, -7.5), toe_f=40, toe_b=-20, weapon=16, hair=(0.6, 1.8), cape=0.46,
             cape_lift=0.8, smear=True),
        pose(hip=(-0.5, -6), lean=18, arm_f=(34, 6), arm_b=(26, 4), foot_f=(0.4, -8.6),
             foot_b=(-6.0, -8.4), toe_f=30, toe_b=-40, weapon=0, hair=(0.4, 2.8), cape=0.5,
             cape_lift=1.0),
        pose(hip=(-0.5, -6), lean=10, arm_f=(30, 14), arm_b=(-40, -10), foot_f=(2.4, -7.8),
             foot_b=(-4.0, -7.0), toe_f=48, toe_b=10, weapon=10, hair=(0.4, 2.0), cape=0.42,
             cape_lift=0.8),
    ]


def _hurt():
    return [pose(hip=(-2, 1), lean=-18, arm_f=(74, 112), arm_b=(-118, -146), foot_f=(4.5, -1.0),
                 foot_b=(-4.0, 0), toe_f=112, weapon=142, hair=(-1, -0.6), cape=0.02,
                 cape_lift=-0.1, face="hurt")]


def _death():
    return [
        # struck, thrown back / knees give way / pitches forward, cap flies / face down, cap rolls
        pose(hip=(-2, 1), lean=-20, arm_f=(78, 122), arm_b=(-118, -150), foot_f=(4.5, -1.2),
             foot_b=(-4.0, 0), toe_f=114, weapon=146, hair=(-1, -1), cape=0.02, face="hurt"),
        pose(hip=(-1, 5), lean=14, arm_f=(4, 14), arm_b=(-16, -4), foot_f=(4.0, 0),
             foot_b=(-6.0, -0.5), toe_b=150, weapon=82, hair=(0, 1.6), cape=0.10,
             cape_lift=0.3, face="hurt"),
        pose(hip=(-2.6, 6), lean=54, head_rot=35, hat=(36.5, 25.5, 8, "air"), arm_f=(48, 80),
             arm_b=(20, 40), foot_f=(-5.5, 0), foot_b=(-8.0, 0), toe_f=120, toe_b=130, weapon=92,
             hair=(0, 1.8), cape=0.72, cape_lift=0.5, face="dead"),
        pose(hip=(-5, 8.0), lean=84, head_rot=78, hat=(34.5, 42.0, 0, "ground"),
             head=(-0.4, -1.4), arm_f=(76, 92), arm_b=(100, 92), foot_f=(-14.5, 0),
             foot_b=(-15.5, -1.6), toe_f=-84, toe_b=-88, weapon=91, hair=(0, 0),
             cape=0.98, cape_lift=0.0, face="dead"),
    ]


def _wall_slide():
    return [pose(hip=(-1.5, -1), lean=-6, arm_f=(62, 98), arm_b=(-104, -98), foot_f=(3.4, -3.0),
                 foot_b=(rig.WALL_X - 24 + 1.2, -4.5), toe_f=70, toe_b=180, weapon=140,
                 hair=(0, 2.0), cape=0.10, cape_lift=0.55)]


def _idle_b():
    out = []
    for i in range(4):
        b = BREATH[i]
        out.append(pose(hip=(-1, b), lean=-3, head=(0, NOD[i]), arm_f=(-46, 46 - 5 * b),
                        arm_b=(-12, 6 + 3 * b), foot_f=(4.5, 0), foot_b=(-2.0, 0),
                        tool="sheathed", hair=REST_HAIR[i], cape=(0.10, 0.08, 0.12, 0.16)[i]))
    return out


def _idle_c():
    out = []
    for i in range(4):
        b = BREATH[i]
        out.append(pose(hip=(0, b), lean=-4, head=(0, NOD[i]), arm_f=(26, 118 + 4 * b),
                        arm_b=(20, 128), foot_f=(5.0, 0), foot_b=(-5.0, 0), tool="sheathed",
                        hair=REST_HAIR[i], cape=(0.12, 0.10, 0.14, 0.18)[i]))
    return out


def _sit():
    out = []
    for i in range(4):
        out.append(pose(hip=(-3.5, 8.6), lean=-4, head=(0, (0, 0, 1, 1)[i]), arm_f=(44, 66),
                        arm_b=(-34, -8), foot_f=(4.6, 0), foot_b=(7.2, 0), toe_b=140,
                        tool="sheathed", hair=(0, (0, 0, 0, 0.5)[i]), cape=0.10, face="calm"))
    return out


def _lean():
    out = []
    for i in range(4):
        out.append(pose(hip=(1.5, 1), lean=-15, head=(0, (0, 0, 1, 1)[i]),
                        arm_f=(18, 112 + 2 * (i in (2, 3))), arm_b=(16, 124), foot_f=(3.8, 0),
                        foot_b=(6.6, -0.2), toe_b=126, tool="sheathed", hair=(-0.4, 0),
                        cape=0.0, face="calm"))
    return out


def _cheer():
    # crouch, spring, top, land: both arms thrown up in a V
    out = []
    for i in range(4):
        y = (2, -2, -4, 0)[i]
        air = min(0, y)
        a, f = ((74, 112), (104, 152), (108, 158), (100, 146))[i]
        out.append(pose(hip=(0, y), lean=(8, -4, -6, 0)[i], arm_f=(a, f), arm_b=(-a, -f),
                        reach=((1.15, 1.1), (1.6, 1.7), (1.7, 1.8), (1.55, 1.6))[i],
                        foot_f=((4.0, 0), (2.5, air), (4.0, air - 2.5), (3.5, 0))[i],
                        foot_b=((-3.5, 0), (-2.5, air), (-4.0, air - 1.5), (-3.0, 0))[i],
                        toe_f=48 if air else None, toe_b=30 if air else None, tool="sheathed",
                        hair=((0, 0), (0, -1.2), (0, 1.4), (0, 1.8))[i],
                        cape=(0.12, 0.10, 0.22, 0.28)[i], cape_lift=(0, -0.1, 0.3, 0.45)[i],
                        face="happy"))
    return out


def _wave():
    # the near arm up beside the hat, the forearm swings wide
    out = []
    for i in range(4):
        out.append(pose(hip=(0, (0, 0, 1, 0)[i]), lean=(-4, -2, 0, -2)[i],
                        arm_f=(94, (176, 158, 126, 150)[i]), reach=(1.65, 1.0), arm_b=(-34, 34), foot_f=(4.0, 0),
                        foot_b=(-3.0, 0), tool="sheathed", hair=REST_HAIR[i],
                        cape=(0.12, 0.14, 0.16, 0.14)[i], face="happy"))
    return out


def _dance():
    # side to side: a hop with one knee up on each beat, one arm up and one on the hip, then swapped
    out = []
    for i in range(6):
        s = 1 if i < 3 else -1
        k = i % 3                                   # 0 dip, 1 hop with a kick, 2 land
        lift = (0, 1, 0)[k]
        ff = (4.0 + 3.6 * lift, -4.0 * lift) if s > 0 else (2.4, -0.6 * lift)
        fb = (-2.6, -0.6 * lift) if s > 0 else (-3.4 - 3.6 * lift, -4.4 * lift)
        up, down = (100 + 8 * lift, 152 + 12 * lift), (-58, 52)
        out.append(pose(hip=((1, -1, 0)[k] * s, (2, -2, 1)[k]), lean=((6, -8, -2)[k]) * s,
                        arm_f=down if s > 0 else up,
                        arm_b=(-up[0], -up[1]) if s > 0 else (50, 104),
                        reach=(1.0, 1.7) if s > 0 else (1.6, 1.1),
                        foot_f=ff, foot_b=fb, toe_f=(84 if s > 0 else 62) if lift else None,
                        toe_b=(10 if s < 0 else 62) if lift else None, tool="sheathed",
                        hair=((0.6, 0.8), (0, -1.0), (0.4, 1.4))[k],
                        cape=(0.28, 0.16, 0.36)[k], cape_lift=(0.15, -0.1, 0.35)[k], face="happy"))
    return out


def _mine():
    return [
        pose(hip=(-2, 0), lean=-12, arm_f=(150, 196), arm_b=(140, 186), foot_f=(4.0, 0),
             foot_b=(-4.0, 0), tool="pick", tool_dir=236, hair=(0, 0), cape=0.06),
        pose(hip=(0, 1), lean=14, arm_f=(110, 124), arm_b=(100, 116), foot_f=(5.0, 0),
             foot_b=(-4.0, 0), tool="pick", tool_dir=122, hair=(1.2, 0), cape=0.20),
        pose(hip=(1, 3), lean=30, arm_f=(58, 48), arm_b=(48, 40), foot_f=(5.5, 0),
             foot_b=(-4.5, 0), tool="pick", tool_dir=54, hair=(1.6, 1.6), cape=0.44,
             cape_lift=0.15),
        pose(hip=(0.5, 2), lean=24, arm_f=(56, 56), arm_b=(46, 48), foot_f=(5.5, 0),
             foot_b=(-4.5, 0), tool="pick", tool_dir=70, hair=(0.6, 1.0), cape=0.50,
             cape_lift=0.05),
    ]


def _forage():
    out = []
    for i in range(4):
        r = (0, 10, 14, 4)[i]
        out.append(pose(hip=(-2, 6), lean=30, head=(0, (0, 0, 1, 0)[i]), arm_f=(48 - r, 30 - r),
                        arm_b=(34, 74), foot_f=(4.5, 0), foot_b=(-4.5, 0), toe_b=60,
                        tool="sheathed", hair=(0.5, 0.5), cape=0.22, face="calm"))
    return out


def _fish():
    out = []
    for i in range(4):
        b = (0, 1, 0, -1)[i]
        out.append(pose(hip=(-0.5, 0), lean=-4, head=(0, (0, 0, 1, 1)[i]),
                        arm_f=(48 + 2 * b, 96 + 3 * b), arm_b=(34, 84), foot_f=(4.0, 0),
                        foot_b=(-3.5, 0), tool="rod", tool_dir=136 + 3 * b, hair=REST_HAIR[i],
                        cape=(0.12, 0.14, 0.16, 0.14)[i], face="calm"))
    return out


def _craft():
    return [
        pose(hip=(-1, 0), lean=0, arm_f=(126, 172), arm_b=(48, 84), foot_f=(4.0, 0),
             foot_b=(-3.5, 0), tool="mallet", tool_dir=206, hair=(0, 0), cape=0.10),
        pose(hip=(-0.5, 0), lean=8, arm_f=(100, 124), arm_b=(46, 82), foot_f=(4.0, 0),
             foot_b=(-3.5, 0), tool="mallet", tool_dir=140, hair=(0.6, 0), cape=0.16),
        pose(hip=(0, 1), lean=18, arm_f=(54, 78), arm_b=(38, 76), foot_f=(4.0, 0),
             foot_b=(-3.5, 0), tool="mallet", tool_dir=84, hair=(1.0, 1.2), cape=0.26,
             cape_lift=0.1),
        pose(hip=(0, 1), lean=14, arm_f=(64, 94), arm_b=(40, 78), foot_f=(4.0, 0),
             foot_b=(-3.5, 0), tool="mallet", tool_dir=112, hair=(0.4, 0.6), cape=0.30,
             cape_lift=0.05),
    ]


# --- ranged rows (docs/RANGED.md) ---------------------------------------------------------------
# The archer stands open to the viewer: the far arm is stretched out in front and holds the bow, the
# near one draws in front of the chest, its elbow behind. Both hands lie on pixel centres of one line
# in the aim direction, so bow, string and arrow keep their pixels.
AIMS = {"side": 90, "up": 135, "high": 180, "down": 45, "low": 0}
# From the neck (whole pixels) to the anchor of the drawing hand at full draw.
CHEEK = {"side": (3, 2), "up": (5, 1), "high": (9, 3), "down": (3, 4), "low": (8, 4)}
SPAN = {"side": 10, "up": 8, "high": 10, "down": 7, "low": 8}       # steps between the hands at full draw


# The near elbow, from its shoulder, in the four frames ...
ELBOW = {"side": ((-1.5, 4.2), (-4.8, 1.2), (-4.4, 1.0), (-3.4, 3.0)),
         "up": ((-1.0, 4.4), (-4.4, 2.6), (-4.2, 2.4), (-3.4, 3.0)),
         "high": ((1.6, 4.2), (1.2, 4.6), (-3.6, 2.6), (-3.2, 3.2)),
         "down": ((-1.8, 4.0), (-5.3, -0.7), (-4.6, -0.2), (-3.4, 3.0)),
         "low": ((-1.6, 3.8), (-3.6, 1.0), (-4.4, 0.4), (-3.4, 3.0))}
# ... and the string hand once it has let go: flung open behind the shoulder, then sinking.
FLUNG = {"side": (-7.8, -2.4), "up": (-7.8, 0.4), "high": (-7.2, 1.6), "down": (-7.8, -3.4), "low": (-7.8, -2.6)}
SUNK = (-2.6, 7.4)


def _limb(sh, el, to):
    """(upper, forearm, length factor, forearm factor) of an arm with a given elbow."""
    a, b = math.dist(sh, el), math.dist(el, to)
    k = a / rig.UPPER_ARM
    return (round(math.degrees(math.atan2(el[0] - sh[0], el[1] - sh[1])), 4),
            round(math.degrees(math.atan2(to[0] - el[0], to[1] - el[1])), 4),
            round(k, 6), round(b / rig.FOREARM / k, 6))


def _aim(way, i, span=None, shift=(0, 0), elbow=None, **body):
    """Frame i of an aim: 0 raising with the arrow on the string, 1 full draw, 2 loose, 3 follow-through."""
    deg = AIMS[way]
    d = (round(math.sin(math.radians(deg))), round(math.cos(math.radians(deg))))
    sk = rig.build(Pose(**body))
    n = span or SPAN[way]
    # the anchor at the cheek and the grip ahead of it, both on pixel centres
    x = math.floor(sk.neck[0]) + 0.5 + CHEEK[way][0] + shift[0]
    y = math.floor(sk.neck[1]) + 0.5 + CHEEK[way][1] + shift[1]
    grip = (x + d[0] * n, y + d[1] * n)
    pull = n // 2 if i == 0 else 0
    near, far = sk.sh_f, sk.sh_b
    hand = add(near, FLUNG[way]) if i == 2 else add(near, SUNK) if i == 3 else (x + d[0] * pull, y + d[1] * pull)
    f = _limb(near, add(near, elbow or ELBOW[way][i]), hand)
    mid = add(((far[0] + grip[0]) / 2, (far[1] + grip[1]) / 2), (0.0, 0.6))
    b = _limb(far, mid, grip)
    return pose(**body, arm_f=f[:2], arm_b=b[:2], reach=(f[2], b[2]), fore=(f[3], b[3]), weapon=deg,
                draw=(0.45, 1.0, 0.0, 0.0)[i], nocked=i < 2)


# Per frame: (hip x, hip y, lean) of the braced stances.
STANCE = {"side": ((0, 1, 2), (-0.5, 2, -5), (-1.5, 2, -11), (-0.5, 1, -4)),
          "up": ((-0.5, 1, -4), (-1, 2, -12), (-2, 2, -17), (-1, 1, -9)),
          "high": ((-1, 1, -8), (-1.5, 2, -16), (-1.5, 3, -18), (-1, 1, -11)),
          "down": ((-0.5, 1, 8), (-1, 2, 12), (-2, 2, 5), (-1, 1, 9))}


def _aim_row(way):
    out = []
    for i, (hx, hy, lean) in enumerate(STANCE[way]):
        out.append(_aim(way, i, shift=((0, 0), (0, 0), (1, 0), (0, 0))[i], hip=(hx, hy), lean=lean, foot_f=(6.0, 0),
                        foot_b=(-6.0, 0), hair=((0, 0), (0, 0), (-0.8, 0.4), (0.4, 0.6))[i],
                        cape=(0.16, 0.12, 0.06, 0.24)[i], cape_lift=(0, 0, -0.05, 0.08)[i]))
    return out


def _air_row(way):
    """The same arms on the legs of the jump's rise."""
    leans = {**{w: tuple(s[2] for s in v) for w, v in STANCE.items()}, "low": (12, 14, 6, 10)}[way]
    out = []
    for i, lean in enumerate(leans):
        out.append(_aim(way, i, shift=((0, 0), (0, 0), (1, 0), (0, 0))[i], hip=(0.5, -4), lean=lean,
                        foot_f=(2.8, -6.6), foot_b=(-3.4, -2.2), toe_f=66, toe_b=14,
                        hair=((0.4, 0), (0.4, 0.6), (-0.4, 1.0), (0.6, 1.6))[i], cape=(0.26, 0.28, 0.22, 0.34)[i],
                        cape_lift=(0.0, 0.12, 0.2, 0.34)[i]))
    return out


def _run_aim(way, elbow=None):
    """The run's legs, hips and lean, frame by frame, under a held full draw."""
    out = []
    for r in _run():
        out.append(_aim(way, 1, span={"side": 8, "up": 7}[way],
                        elbow=elbow or {"side": (-5.3, 1.2)}.get(way), hip=r.hip, lean=r.lean, foot_f=r.foot_f,
                        foot_b=r.foot_b, toe_f=r.toe_f, toe_b=r.toe_b, hair=r.hair, cape=r.cape, cape_lift=r.cape_lift))
    return out


for _row in (SLASHES := (_slash_side(), _slash_up(), _slash_down())):
    for _i, _p in enumerate(_row):
        _p.throw = _i

POSES = {
    "idle": _idle(), "run": _run(), "jump": _jump(), "fall": _fall(), "dash": _dash(),
    "slash_side": SLASHES[0], "slash_up": SLASHES[1], "slash_down": SLASHES[2],
    "hurt": _hurt(), "death": _death(), "wall_slide": _wall_slide(),
    "idle_b": _idle_b(), "idle_c": _idle_c(), "sit": _sit(), "lean": _lean(), "cheer": _cheer(),
    "wave": _wave(), "dance": _dance(), "mine": _mine(), "forage": _forage(), "fish": _fish(),
    "craft": _craft(),
    **{f"aim_{w}": _aim_row(w) for w in ("side", "up", "high", "down")},
    **{f"air_{w}": _air_row(w) for w in ("side", "up", "high", "down", "low")},
    "run_aim": _run_aim("side"), "run_aim_up": _run_aim("up"),
}


def table():
    """{animation: [Pose, ...]}, checked against `rig.ANIMS`."""
    for anim, frames, _, _ in rig.ANIMS:
        assert len(POSES[anim]) == frames, f"{anim} has {len(POSES[anim])} poses, not {frames}"
    return POSES
