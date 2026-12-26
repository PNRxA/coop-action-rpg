"""Old Fathom's hands. One rig: joints of four fingers and a thumb (x, y, z, r), a palm, a wrist; a pose is a table of those.

Poses are written for the hand on the LEFT of the screen (the wrist at the outer edge, the thumb inside); `side=1` mirrors
the joints, not the pixels, so both hands are lit from the upper right. y = 0 is the landing's floor, x = 0 the middle of
the hand. Rings and seals differ from hand to hand."""
from __future__ import annotations

import artkit as K
import raster as R
from redraw.fathom_kit import BLOOD, EDGE, INK, LINE, PEWTER, PLUM, SIX, Sculpt, rope, tidy, wax

W, H = 264, 216
OX, OY = 138, 156                 # where (0, 0) of a pose lies on the canvas: the anchor of every hand sprite

# Fingers from the little one (outside) to the first (inside); joints: knuckle, middle joint, end joint, tip.
GRIP = dict(
    view="back",
    palm=[(0, -20, 0, 56, 22, 36, 0), (-28, -24, 0, 36, 21, 32, 0), (30, -20, 2, 34, 20, 30, 0)],
    fingers=[
        [(-38, -25, 24, 12), (-43, -5, 42, 12.6), (-44, 12, 42, 11.2), (-43, 20, 36, 10)],
        [(-13, -29, 30, 13.2), (-15, -7, 52, 14), (-15, 17, 50, 12.4), (-14, 28, 43, 11)],
        [(14, -30, 30, 13.6), (14, -7, 54, 14.4), (15, 20, 52, 12.8), (15, 32, 45, 11.2)],
        [(40, -27, 26, 13), (43, -6, 50, 13.6), (45, 15, 48, 12.2), (45, 25, 42, 10.8)],
    ],
    thumb=[(52, -20, 6, 17), (68, -13, 22, 14.6), (81, -10, 26, 12.6), (87, -9, 22, 10.6)],
    wrist=[(-46, -25, -4, 23), (-92, -31, -14, 24)],
)
# High over somebody: the palm towards us, fingers spread, their ends already bending forward. (0, 0) is the middle of the
# palm's lower edge. WAVE and FLINCH start from here.
RAISED = dict(
    view="palm",
    palm=[(2, -36, 0, 46, 38, 30, 0), (-22, -24, 6, 25, 27, 32, -12), (26, -22, 8, 27, 25, 34, 28), (4, -56, 6, 44, 18, 30, 5)],
    fingers=[
        [(-32, -55, 10, 13), (-50, -76, 18, 12.6), (-61, -90, 28, 11.6), (-65, -96, 34, 10.8)],
        [(-11, -64, 12, 14), (-20, -93, 20, 13.8), (-25, -112, 32, 12.6), (-27, -119, 38, 11.6)],
        [(13, -65, 12, 14), (15, -96, 20, 14), (17, -117, 32, 12.8), (17, -124, 38, 11.8)],
        [(34, -56, 10, 13.4), (45, -84, 18, 13.2), (52, -101, 30, 12.2), (54, -107, 36, 11.4)],
    ],
    thumb=[(38, -20, 14, 17), (60, -36, 22, 15), (74, -48, 30, 13), (79, -52, 34, 12)],
    wrist=[(-4, -6, -4, 25), (-12, 34, -10, 25)],
    lines=[[(-34, -44), (-14, -50), (10, -46), (30, -54)], [(-32, -34), (-8, -37), (14, -34), (32, -40)], [(28, -44), (12, -32), (4, -18), (6, -4)]],
)
# On its way up or to another place: it hangs from the wrist, the fingers limp.
HANG = dict(
    view="back",
    palm=[(-8, -34, 0, 44, 24, 34, 14), (-34, -42, 0, 30, 20, 30, 14), (20, -28, 2, 32, 21, 30, 10)],
    fingers=[
        [(-34, -28, 24, 12), (-38, -8, 32, 12.4), (-36, 9, 30, 11), (-34, 18, 24, 9.8)],
        [(-12, -26, 30, 13.2), (-13, -2, 40, 13.8), (-10, 20, 38, 12.2), (-7, 31, 32, 10.8)],
        [(12, -23, 30, 13.6), (14, 3, 42, 14), (18, 25, 40, 12.6), (21, 35, 34, 11)],
        [(33, -20, 26, 13), (39, 4, 38, 13.4), (44, 23, 36, 12), (47, 32, 30, 10.6)],
    ],
    thumb=[(40, -30, 6, 17), (57, -14, 20, 14.6), (67, 2, 22, 12.6), (70, 9, 18, 10.8)],
    wrist=[(-50, -46, -4, 23), (-84, -66, -14, 24)],
)
# It falls palm first: fingers and thumb thrown up and out by the air.
FALL = dict(
    view="back",
    palm=[(0, -20, 0, 54, 20, 40, 0), (-28, -26, 0, 34, 19, 32, 0), (30, -20, 2, 32, 18, 32, 0)],
    fingers=[
        [(-40, -28, 24, 12.4), (-56, -40, 36, 12.6), (-66, -50, 40, 11.4), (-70, -55, 38, 10.4)],
        [(-14, -28, 34, 13.6), (-22, -38, 52, 14), (-28, -52, 58, 12.8), (-30, -59, 56, 11.6)],
        [(14, -28, 34, 13.8), (18, -39, 54, 14.4), (21, -54, 60, 13), (22, -61, 58, 11.8)],
        [(40, -26, 28, 13.2), (53, -36, 44, 13.6), (62, -47, 48, 12.4), (65, -53, 46, 11.2)],
    ],
    pads=(0, 1, 2, 3, 4),
    thumb=[(52, -16, 10, 16), (72, -20, 24, 14.4), (86, -26, 28, 12.6), (92, -30, 26, 11)],
    wrist=[(-46, -27, -4, 23), (-90, -42, -14, 24)],
)
# It has struck: spread flat, wider than ever.
FLAT = dict(
    view="back",
    palm=[(0, -13, 0, 62, 18, 34, 0), (-30, -17, 0, 40, 18, 30, 0), (34, -14, 2, 38, 17, 30, 0)],
    fingers=[
        [(-44, -15, 26, 12.6), (-60, 2, 38, 13), (-70, 14, 38, 11.8), (-73, 20, 34, 10.6)],
        [(-16, -18, 32, 14), (-24, 5, 48, 14.6), (-29, 26, 46, 13), (-30, 35, 40, 11.6)],
        [(14, -18, 32, 14.2), (17, 6, 50, 15), (20, 29, 48, 13.4), (21, 39, 42, 11.8)],
        [(42, -16, 28, 13.6), (54, 3, 44, 14.2), (62, 21, 42, 12.8), (65, 29, 38, 11.4)],
    ],
    thumb=[(54, -11, 8, 16), (78, -8, 20, 14.8), (93, -6, 22, 13), (99, -5, 20, 11.2)],
    wrist=[(-48, -20, -4, 23), (-92, -27, -14, 24)],
)
# The edge of the hand over the floor: long, low, the fingers together and pointing inwards.
EDGE_ON = dict(
    view="back",
    palm=[(-16, -20, 0, 46, 19, 34, 0), (6, -17, 4, 38, 16, 30, 0)],
    fingers=[
        [(12, -27, 14, 11.4), (44, -28, 18, 11.8), (66, -27, 18, 10.8), (76, -25, 16, 9.8)],
        [(16, -22, 24, 12.6), (54, -22, 28, 13), (80, -20, 28, 12), (91, -18, 25, 10.8)],
        [(16, -16, 34, 13), (58, -15, 38, 13.4), (85, -13, 38, 12.2), (96, -12, 34, 11)],
        [(12, -11, 44, 12.4), (48, -9, 48, 12.8), (72, -8, 48, 11.8), (82, -8, 44, 10.8)],
    ],
    pads=(0, 1, 2, 3), nails=False,
    thumb=[(-18, -14, 40, 15), (0, -5, 54, 13.4), (18, -1, 58, 12), (26, 0, 55, 10.8)],
    wrist=[(-50, -23, -4, 22), (-92, -30, -14, 24)], rings=False,
)
# Let go: on its back on the floor, fingers limp and a little curled.
OPEN = dict(
    view="palm",
    palm=[(-22, -21, 0, 48, 21, 34, 0), (4, -20, 4, 34, 19, 30, 0)],
    fingers=[
        [(12, -29, 6, 11.6), (40, -34, 8, 11.8), (57, -47, 10, 10.8), (59, -58, 10, 10)],
        [(18, -26, 16, 12.8), (52, -28, 20, 13), (72, -42, 22, 11.8), (74, -56, 22, 11)],
        [(18, -21, 28, 13.4), (58, -20, 32, 13.6), (81, -32, 34, 12.4), (85, -47, 34, 11.4)],
        [(14, -15, 40, 13), (50, -13, 46, 13.2), (73, -17, 48, 12), (83, -29, 48, 11)],
    ],
    thumb=[(-30, -17, 30, 17), (-18, -28, 48, 15), (-4, -43, 54, 13), (2, -53, 52, 12)],
    wrist=[(-54, -23, -4, 23), (-92, -29, -14, 24)],
    thumb_front=True,
    lines=[[(-34, -36), (-12, -33), (10, -36)]],
)
# A fist round a taut mooring line, (0, 0) under its middle; the line runs through at LINE_AT.
HAUL = dict(
    view="back",
    palm=[(-4, -34, 0, 50, 27, 34, 0), (-28, -34, 0, 34, 24, 30, 0)],
    fingers=[
        [(-41, -38, 26, 12.4), (-46, -20, 44, 12.8), (-44, -9, 38, 11.4), (-41, -4, 26, 10)],
        [(-18, -42, 30, 13.4), (-22, -21, 50, 14), (-20, -7, 44, 12.4), (-18, -2, 30, 11)],
        [(7, -43, 30, 13.8), (5, -21, 52, 14.4), (7, -6, 46, 12.8), (8, -1, 32, 11)],
        [(31, -40, 26, 13), (32, -20, 48, 13.6), (33, -7, 42, 12.2), (33, -3, 30, 11)],
    ],
    thumb=[(46, -40, 20, 16), (56, -26, 42, 14.4), (45, -14, 60, 13), (36, -11, 64, 11.6)],
    thumb_front=True, nails=False,
    wrist=[(-50, -36, -4, 23), (-90, -44, -14, 24)],
)
LINE_AT = -21
# Two fingers go out for the lamp, the others are kept out of the way.
REACH = dict(
    view="back",
    palm=[(-16, -20, 0, 42, 23, 34, 8), (6, -14, 4, 30, 20, 30, 8)],
    fingers=[
        [(-22, -8, 24, 12), (-22, 12, 38, 12.4), (-32, 20, 30, 11), (-37, 14, 20, 10)],
        [(-3, -6, 30, 13), (1, 16, 44, 13.4), (-9, 26, 36, 12), (-16, 20, 24, 10.8)],
        [(18, -10, 32, 13.6), (46, 4, 42, 13.6), (60, 24, 44, 12.4), (64, 34, 40, 11)],
        [(24, -20, 24, 13), (58, -14, 30, 13.2), (80, 2, 34, 12), (87, 11, 32, 10.8)],
    ],
    thumb=[(8, -2, 40, 15), (28, 14, 56, 13.4), (42, 26, 60, 12), (47, 33, 56, 10.8)],
    wrist=[(-50, -26, -4, 23), (-92, -34, -14, 24)],
)
# Over the Low Lamp: a cage of fingers, wide apart, and the light between them. (It is held LIFTED 46 px over the floor.)
COVER = dict(
    view="back",
    palm=[(0, -18, 0, 54, 20, 36, 0), (-28, -22, 0, 34, 19, 30, 0), (28, -18, 2, 32, 18, 30, 0)],
    fingers=[
        [(-40, -20, 24, 12), (-55, 2, 40, 12.4), (-53, 26, 42, 11.2), (-47, 37, 38, 10)],
        [(-14, -24, 30, 13), (-19, 4, 52, 13.2), (-20, 30, 54, 12), (-18, 41, 50, 10.8)],
        [(15, -24, 30, 13.2), (18, 5, 54, 13.6), (19, 31, 56, 12.4), (17, 42, 52, 11)],
        [(42, -20, 26, 13), (57, 2, 44, 13), (56, 26, 46, 11.8), (50, 37, 42, 10.6)],
    ],
    thumb=[(52, -14, 6, 16), (78, -2, 20, 14.2), (88, 16, 24, 12.4), (88, 25, 22, 10.8)],
    wrist=[(-46, -23, -4, 23), (-92, -30, -14, 24)],
)
# Puts something down between thumb and first finger; GIVE_AT is where it stands.
GIVE = dict(
    view="back",
    palm=[(-20, -22, 0, 44, 22, 34, 0), (2, -20, 4, 32, 20, 30, 0)],
    fingers=[
        [(-24, -16, 24, 12), (-26, 0, 40, 12.4), (-32, -3, 30, 11), (-34, -8, 20, 10)],
        [(-4, -18, 30, 13), (-3, 0, 46, 13.4), (-10, -2, 36, 12), (-15, -8, 26, 10.8)],
        [(18, -24, 30, 13.4), (32, -12, 46, 13.6), (30, -1, 40, 12), (22, 0, 32, 10.8)],
        [(26, -30, 22, 13), (58, -36, 28, 13.2), (76, -22, 34, 12), (79, -12, 34, 10.8)],
    ],
    thumb=[(16, -14, 42, 15), (42, -14, 56, 13.4), (60, -11, 58, 12), (67, -9, 54, 10.8)],
    wrist=[(-52, -25, -4, 23), (-92, -31, -14, 24)],
)
GIVE_AT = (74, 0)
FLICK = dict(
    view="back",
    palm=GRIP["palm"],
    fingers=[GRIP["fingers"][0], GRIP["fingers"][1], GRIP["fingers"][2], [(40, -30, 26, 13), (62, -44, 40, 13.4), (80, -34, 52, 12.2), (76, -22, 58, 11)]],
    thumb=[(46, -14, 20, 16.4), (64, -8, 44, 14.4), (78, -14, 62, 12.8), (82, -21, 64, 11.4)],
    wrist=GRIP["wrist"], thumb_front=True,
)


# --- poses made of poses -------------------------------------------------------------------------------------------------
def _all(pose, fn, wrist=True):
    out = dict(pose)
    out["palm"] = [(*fn(p[0], p[1]), *p[2:]) for p in pose["palm"]]
    out["fingers"] = [[(*fn(p[0], p[1]), *p[2:]) for p in f] for f in pose["fingers"]]
    out["thumb"] = [(*fn(p[0], p[1]), *p[2:]) for p in pose["thumb"]]
    out["lines"] = [[fn(*p) for p in ln] for ln in pose.get("lines", ())]
    if wrist:
        out["wrist"] = [(*fn(p[0], p[1]), *p[2:]) for p in pose["wrist"]]
    return out


def moved(pose, dx, dy, wrist=False):
    return _all(pose, lambda x, y: (x + dx, y + dy), wrist)


def turned(pose, deg, pivot, wrist=False):
    """All of the hand round `pivot` (the wrist), clockwise for the left hand."""
    out = _all(pose, lambda x, y: K.xform([(x, y)], pivot, deg, pivot=pivot)[0], wrist)
    out["palm"] = [(*p[:6], p[6] + deg) for p in out["palm"]]
    return out


def mixed(a, b, k):
    """Between two poses of the same view, joint by joint."""
    def m(p, q):
        return tuple(u + (v - u) * k for u, v in zip(p, q))
    out = dict(a)
    for key in ("palm", "thumb", "wrist"):
        out[key] = [m(p, q) for p, q in zip(a[key], b[key])]
    out["fingers"] = [[m(p, q) for p, q in zip(f, g)] for f, g in zip(a["fingers"], b["fingers"])]
    return out


def fingers(pose, table, **more):
    """`table`: {finger: joints}."""
    out = dict(pose, **more)
    out["fingers"] = [table.get(i, f) for i, f in enumerate(pose["fingers"])]
    return out


def drum(up):
    """GRIP with the fingers of `up` thrown up: we look at their pads."""
    table = {}
    for i in up:
        k = GRIP["fingers"][i]
        x, y, z, r = k[0]
        d = (x - 2) * 0.10
        h = (0.86, 1.0, 1.04, 0.95)[i]
        table[i] = [(x, y - 1, z + 4, r), (x + d, y - 23 * h, z + 14, k[1][3]), (x + 2 * d, y - 43 * h, z + 26, k[2][3] + 0.4), (x + 2.4 * d, y - 52 * h, z + 32, k[3][3] + 0.6)]
    return fingers(GRIP, table, pads=tuple(up))


def tapped(i, by):
    f = GRIP["fingers"][i]
    return fingers(GRIP, {i: [f[0], (f[1][0], f[1][1] - by * 0.5, f[1][2] + 3, f[1][3]), (f[2][0], f[2][1] - by, f[2][2] + 6, f[2][3]), (f[3][0], f[3][1] - by * 1.2, f[3][2] + 8, f[3][3])]})


def breathed(pose, by=1):
    """The back of the hand a pixel higher; fingertips and wrist stay."""
    out = dict(pose)
    out["palm"] = [(p[0], p[1] - by, *p[2:]) for p in pose["palm"]]
    out["fingers"] = [[(x, y - (by if j == 0 else 0), z, r) for j, (x, y, z, r) in enumerate(f)] for f in pose["fingers"]]
    return out


_FO = OPEN["fingers"]
_CURL = {i: [f[0], (f[1][0], f[1][1] - 1, *f[1][2:]), (f[2][0] - 3, f[2][1] - 3, *f[2][2:]), (f[3][0] - 7, f[3][1] - 3, *f[3][2:])] for i, f in enumerate(_FO)}
_OUT = [(40, -30, 26, 13), (70, -34, 32, 13.4), (92, -40, 34, 12.2), (102, -43, 32, 11)]                       # the flicking finger, let go
_PALM_UP = (-12, 34)

# The frames of the hands: name -> (pose, the way the forearm runs from the elbow to the wrist, degrees, for the left hand).
FRAMES = {
    "grip_0": (GRIP, 55), "grip_1": (breathed(GRIP), 55), "grip_tap_0": (tapped(3, 7), 55), "grip_tap_1": (tapped(2, 7), 55),
    "grip_tap_2": (tapped(1, 7), 55), "grip_tap_3": (tapped(0, 6), 55),
    "hang": (HANG, 10),
    "raised_0": (turned(RAISED, 10, _PALM_UP), -70), "raised_1": (RAISED, -75),
    "slap_fall": (FALL, 10), "slap_hit": (FLAT, 45), "slap_settle": (mixed(FLAT, GRIP, 0.55), 55),
    "sweep_0": (turned(EDGE_ON, -9, (-92, -30)), 25), "sweep_1": (EDGE_ON, 20),
    "drum_0": (drum((0, 1, 2, 3)), 55), "drum_1": (drum((0, 1, 2)), 55), "drum_2": (drum((0, 1)), 55), "drum_3": (drum((0,)), 55),
    "flick_0": (FLICK, 55), "flick_1": (fingers(FLICK, {3: _OUT}, thumb=GRIP["thumb"], thumb_front=False), 55),
    "open_0": (OPEN, 55), "open_1": (breathed(OPEN), 55), "open_2": (fingers(OPEN, _CURL), 55),
    "haul_0": (HAUL, -40), "haul_1": (turned(HAUL, -4, (-90, -44)), -40), "haul_2": (turned(HAUL, 3, (-90, -44)), -40),
    "reach_0": (turned(REACH, -8, (-92, -34)), -5), "reach_1": (REACH, 0),
    "cover_0": (COVER, 5), "cover_1": (breathed(COVER, 2), 5),
    "flinch": (turned(fingers(RAISED, {}), -24, _PALM_UP), -50),
    "give_0": (GIVE, 55), "give_1": (fingers(GIVE, {3: [(26, -30, 22, 13), (58, -42, 28, 13.2), (82, -39, 34, 12), (91, -34, 34, 10.8)]},
                                           thumb=[(16, -14, 42, 15), (42, -9, 56, 13.4), (59, -3, 58, 12), (66, 1, 54, 10.8)]), 55),
    "wave_0": (turned(RAISED, -13, _PALM_UP), -75), "wave_1": (turned(RAISED, 2, _PALM_UP), -75), "wave_2": (turned(RAISED, 16, _PALM_UP), -75),
}


def _m(pts, side):
    return [(side * -p[0] + OX if side > 0 else p[0] + OX, p[1] + OY, *p[2:]) for p in pts]


def _band(s, a, b, r, half, ramp, tones, bow=3.0, notch=0):
    """A ring round a finger whose middle line runs a -> b, seen from outside, at the middle of a and b."""
    cx, cy = (a[0] + b[0]) / 2, (a[1] + b[1]) / 2
    dx, dy = b[0] - a[0], b[1] - a[1]
    n = (dx * dx + dy * dy) ** 0.5
    ux, uy = dx / n, dy / n
    X, Y = R.grid(s.w, s.h)
    along, across = (X - cx) * ux + (Y - cy) * uy, (X - cx) * -uy + (Y - cy) * ux
    v = along - bow * (1 - (across / (r + 1)) ** 2)
    m = (abs(v) <= half) & (abs(across) <= r + 1.4)
    s.put(R.dilate(m) & ~m & s.alpha, INK)
    lit = across * (-uy) + 0                                     # its lit side faces right
    s.put(m, ramp[tones[1]])
    s.put(m & (X < cx - r * 0.45), ramp[tones[0]])
    s.put(m & (X > cx + r * 0.2) & (X < cx + r * 0.8), ramp[tones[2]])
    s.put(m & (v < -half + 1), ramp[tones[2]])
    s.put(m & (v < -half + 1) & (X > cx), ramp[tones[3]])
    return m


def _wheel_ring(s, a, b, r):
    """The rim of a cart wheel, worn as a ring: a pewter tyre, wood under it, the stubs of three spokes still in it."""
    n = ((b[0] - a[0]) ** 2 + (b[1] - a[1]) ** 2) ** 0.5 or 1
    ux, uy = (b[0] - a[0]) / n, (b[1] - a[1]) / n
    cx, cy = (a[0] + b[0]) / 2, (a[1] + b[1]) / 2
    for u, ln in ((-0.62, 6), (0.05, 8), (0.68, 5)):
        x, y = cx - uy * u * r + ux * 2, cy + ux * u * r + uy * 2
        m = s.limb([(x, y), (x + ux * ln, y + uy * ln)], 1.6)
        s.put(R.dilate(m) & ~m & s.alpha, INK)
        s.put(m, PLUM[3])
        s.put(m & ~R.shift(m, -1, 0), PLUM[4])
    _band(s, a, b, r, 3.2, PEWTER, (1, 2, 3, 4), 3)
    m = _band(s, (a[0] + ux * 1.2, a[1] + uy * 1.2), (b[0] + ux * 1.2, b[1] + uy * 1.2), r - 0.4, 1.0, PLUM, (2, 3, 4, 4), 3)
    return m


def nail(c, p, q, r, bias=0.0):
    """On the back of a finger's end: p the end joint, q the tip."""
    dx, dy = q[0] - p[0], q[1] - p[1]
    n = max((dx * dx + dy * dy) ** 0.5, 0.1)
    ux, uy = dx / n, dy / n
    mx, my = q[0] + ux * r * 0.22, q[1] + uy * r * 0.22
    z = q[2] + r * 0.62
    b = c.ball(mx, my, z, r * 0.66, r * 0.74, r * 0.5, 0)
    c.part([b], EDGE, tag="nail", tones=SIX, bias=bias - 0.02, cuts=(0.12, 0.30, 0.52, 0.80, 0.97))


def loose(side):
    """The knot undone: the turns have slid off the wrist and lie about it. For OPEN, over the hand and the sleeve."""
    s = K.Spr(W, H)
    p = lambda *q: _m(q, side)  # noqa: E731
    dark = R.grid(W, H)[1] > OY - 6
    rope(s, p((-98, -5), (-80, 2), (-58, -3), (-48, -11), (-34, -4), (-24, 1)), 5, LINE, (1, 3, 4), INK, 6, dark=dark)
    rope(s, p((-60, -45), (-68, -28), (-66, -10), (-74, -1), (-90, -3)), 5, LINE, (1, 3, 4), INK, 6, 2, dark=dark)
    rope(s, p((-76, -52), (-86, -34), (-82, -14), (-70, -2), (-52, 2), (-40, -3)), 5, LINE, (1, 3, 4), INK, 6, 4, dark=dark)
    x, y = p((-80, -1))[0]
    o = K.Spr(W, H)
    wax(o, x, y, 11, drips=False)
    X, Y = R.grid(W, H)
    o.rgba[abs((X - x) * 0.8 + (Y - y) * 0.5) < 1.6] = 0
    s.over(o)
    return tidy(s, (BLOOD[4], BLOOD[5]))


def hand(pose, side=-1):
    """One frame, W x H, anchor (OX, OY). The wrist is bare and ends in the sleeve, which is drawn over it."""
    c = Sculpt(W, H)
    f = [_m(p, side) for p in pose["fingers"]]
    th = _m(pose["thumb"], side)
    wr = _m(pose["wrist"], side)
    back = pose["view"] == "back"
    pads = pose.get("pads", ())
    c.part([c.tube(wr)] + [c.ball(*_m([p[:3]], side)[0], p[3], p[4], p[5], p[6] * -side) for p in pose["palm"]]
           + ([c.ball(p[0][0], p[0][1] + 1, p[0][2] - 2, p[0][3] + 1, p[0][3], p[0][3]) for p in f] if back else []), melt=16, tag="palm")
    if back:
        for p, q in zip(f, f[1:]):                              # valleys between the tendons
            x, y = (p[0][0] + q[0][0]) / 2, (p[0][1] + q[0][1]) / 2
            c.groove([(x, y - 4), (x * 0.7 + wr[0][0] * 0.3, y - 6)], 4, 3, ("palm",))
    t = "thumb"
    if not pose.get("thumb_front"):
        c.part([c.tube(th)], tag=t, melt=8)
    for i in range(4):
        c.part([c.tube(f[i])], tag=f"f{i}", bias=(-0.04, 0, 0.02, 0)[i])
    if pose.get("thumb_front"):
        c.part([c.tube(th)], tag=t, melt=8)
    for i, p in enumerate(f + [th]):                             # wrinkles at the joints
        tag = (f"f{i}" if i < 4 else t,)
        nails = back and i not in pads
        for j in (1, 2):
            a, b = p[j - 1], p[j + 1]
            n = max(((b[0] - a[0]) ** 2 + (b[1] - a[1]) ** 2) ** 0.5, 1)
            ux, uy = (b[0] - a[0]) / n, (b[1] - a[1]) / n
            r = p[j][3]
            for o, wide in (((-3.4, 0.62), (0.4, 0.8), (4.2, 0.6)) if j == 1 and nails else ((-1.5, 0.7), (2.2, 0.55))):
                q = [(p[j][0] + ux * (o + 1.6 * (1 - u * u)) - uy * u * r * wide, p[j][1] + uy * (o + 1.6 * (1 - u * u)) + ux * u * r * wide) for u in (-1, -0.4, 0.4, 1)]
                c.groove(q, 2.6 if j == 1 else 1.8, 1.25, tag)
        if nails and (pose.get("nails", True) or i == 4):
            nail(c, p[2], p[3], p[3][3])
    for q in pose.get("lines", ()):                              # the palm's lines
        c.groove(_m([(x, y) for x, y in q], side), 5, 1.9, ("palm",))
    s = tidy(c.render())
    if back and pose.get("rings", True):
        i = 1 if side < 0 else 2
        if i not in pads:
            _band(s, f[i][0], f[i][1], f[i][1][3], 3.4, PEWTER, (1, 2, 3, 4), 4)                  # a barrel hoop
        i = 3 if side < 0 else 0
        if i not in pads and not pose.get("thumb_front"):
            _wheel_ring(s, f[i][1], f[i][2], f[i][1][3] - 0.6)
    return s


def frame(name, side):
    return hand(FRAMES[name][0], side)


def joints(name, side):
    """(wrist joint x, y from the anchor; forearm angle) of a frame."""
    pose, deg = FRAMES[name]
    x, y = pose["wrist"][-1][:2]
    return -side * x if side > 0 else x, y, (deg if side < 0 else 180 - deg) % 360


def knot_at(name, side):
    """The middle of the windings round the wrist, from the anchor."""
    (x0, y0, *_), (x1, y1, *_) = FRAMES[name][0]["wrist"]
    k = 0.52 if knot_way(name, -1).startswith("flat") else 0.60
    x, y = x0 + (x1 - x0) * k, y0 + (y1 - y0) * k
    return (-x if side > 0 else x), y


def knot_way(name, side):
    """Which of `fathom_foes.ROPE_WAYS` lies round this wrist."""
    (x0, y0, *_), (x1, y1, *_) = FRAMES[name][0]["wrist"]
    if abs(y1 - y0) > abs(x1 - x0):
        return "up"
    return "flat" if abs(y1 - y0) < 0.45 * abs(x1 - x0) else "slant_left" if side < 0 else "slant_right"


if __name__ == "__main__":
    import sys
    from PIL import Image
    names = sys.argv[2].split(",") if len(sys.argv) > 2 and sys.argv[2] != "all" else list(FRAMES)
    cols = 6
    bg = Image.new("RGBA", (W * cols, H * ((len(names) + cols - 1) // cols)), (74, 40, 80, 255))
    for i, n in enumerate(names):
        x, y = i % cols * W, i // cols * H
        bg.paste((30, 34, 62, 255), (x, y + OY, x + W - 6, y + OY + 32))
        bg.alpha_composite(frame(n, int(sys.argv[3]) if len(sys.argv) > 3 else -1).image(), (x, y))
    bg.save(sys.argv[1])
