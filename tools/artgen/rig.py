"""Shared character skeleton + every animation pose.

All paper-doll layers are drawn from the Skeleton produced here, so they stay
registered. Angle convention (degrees): 0 = straight down, 90 = forward (+x,
the facing direction), 180 = up, -90 = backward.
"""
from __future__ import annotations

import math
from dataclasses import dataclass, field

from raster import angdir, add

CELL = 48
ANCHOR = (24, 46)          # feet bottom-centre (lowest opaque pixel row = 46)

GROUND_Y = 45.0             # ankle centre height when standing
HIP_Y = 35.0
TORSO_LEN = 7.5
THIGH = 5.2
SHIN = 5.0
UPPER_ARM = 4.0
FOREARM = 3.8
HEAD_UP = 5.4               # neck -> head centre

# (name, frames, fps, loop)
ANIMS = [
    ("idle", 4, 6, True),
    ("run", 6, 12, True),
    ("jump", 2, 10, False),
    ("fall", 2, 8, True),
    ("dash", 2, 14, False),
    ("slash_side", 4, 18, False),
    ("slash_up", 4, 18, False),
    ("slash_down", 4, 18, False),
    ("hurt", 1, 1, False),
    ("death", 4, 8, False),
    ("wall_slide", 1, 1, True),
]
COLS = 6


@dataclass
class Pose:
    hip: tuple = (0.0, 0.0)          # offset of pelvis from default
    lean: float = 0.0                # torso tilt, + = forward
    head: tuple = (0.0, 0.0)         # extra head offset
    head_rot: float | None = None    # head rotation (deg); default from lean
    arm_f: tuple = (10, 30)          # (upper, forearm) absolute angles
    arm_b: tuple = (-8, 12)
    foot_f: tuple = (2.5, 0.0)       # ankle targets relative to (24, GROUND_Y)
    foot_b: tuple = (-2.0, 0.0)
    toe_f: float | None = None       # foot pointing angle override
    toe_b: float | None = None
    weapon: float | None = None      # weapon direction angle; None = fore+90
    hair: tuple = (0.0, 0.0)         # (sway back px, lift px) secondary motion
    cape: float = 0.15               # 0 hanging .. 1 streaming straight back
    cape_lift: float = 0.0           # upward billow (falling)
    face: str = "normal"
    smear: bool = False              # weapon motion smear frame
    hat: tuple | None = None         # (x, y, rot, 'air'|'ground') knocks headgear off


@dataclass
class Skeleton:
    hip: tuple
    neck: tuple
    up: tuple
    head: tuple
    head_rot: float
    sh_f: tuple
    sh_b: tuple
    el_f: tuple
    el_b: tuple
    hand_f: tuple
    hand_b: tuple
    hip_f: tuple
    hip_b: tuple
    knee_f: tuple
    knee_b: tuple
    ank_f: tuple
    ank_b: tuple
    toe_f: tuple
    toe_b: tuple
    weapon_dir: float
    fore_f: float
    pose: Pose = field(repr=False, default=None)


def _ik(hip, target, l1, l2, knee_forward=True):
    dx, dy = target[0] - hip[0], target[1] - hip[1]
    d = math.hypot(dx, dy)
    d = min(d, l1 + l2 - 1e-3)
    d = max(d, abs(l1 - l2) + 1e-3)
    # angle at hip between hip->target and hip->knee
    a = math.acos((l1 * l1 + d * d - l2 * l2) / (2 * l1 * d))
    base = math.atan2(dy, dx)
    sign = -1 if knee_forward else 1
    # screen coords: y down. knee forward = rotate towards +x when leg points down.
    ka = base + sign * a
    knee = (hip[0] + math.cos(ka) * l1, hip[1] + math.sin(ka) * l1)
    # re-scale ankle to actual reach
    ang = math.atan2(target[1] - knee[1], target[0] - knee[0])
    ank = (knee[0] + math.cos(ang) * l2, knee[1] + math.sin(ang) * l2)
    return knee, ank


def build(p: Pose) -> Skeleton:
    hip = (24.0 + p.hip[0], HIP_Y + p.hip[1])
    lean = math.radians(p.lean)
    up = (math.sin(lean), -math.cos(lean))
    neck = add(hip, up, TORSO_LEN)
    hr = p.head_rot if p.head_rot is not None else p.lean * 0.35
    head = add(add(neck, up, HEAD_UP - 0.4), (0.4 * math.sin(lean), 0))
    head = add(head, p.head)
    # shoulders sit 1.6 below the neck along the torso
    sh = add(neck, up, -1.6)
    fwd = (math.cos(lean), math.sin(lean))
    sh_f = add(sh, fwd, 0.6)
    sh_b = add(sh, fwd, -0.9)
    el_f = add(sh_f, angdir(p.arm_f[0]), UPPER_ARM)
    hand_f = add(el_f, angdir(p.arm_f[1]), FOREARM)
    el_b = add(sh_b, angdir(p.arm_b[0]), UPPER_ARM)
    hand_b = add(el_b, angdir(p.arm_b[1]), FOREARM)
    hip_f = add(hip, fwd, 0.9)
    hip_b = add(hip, fwd, -0.9)
    tf = (24.0 + p.foot_f[0], GROUND_Y + p.foot_f[1])
    tb = (24.0 + p.foot_b[0], GROUND_Y + p.foot_b[1])
    knee_f, ank_f = _ik(hip_f, tf, THIGH, SHIN)
    knee_b, ank_b = _ik(hip_b, tb, THIGH, SHIN)

    def toe(knee, ank, override, planted):
        if override is not None:
            return add(ank, angdir(override), 2.3)
        if planted:
            return add(ank, (1.0, 0.0), 2.3)
        shin = math.degrees(math.atan2(ank[0] - knee[0], ank[1] - knee[1]))
        # feet stay mostly flat; follow the shin a little
        return add(ank, angdir(90 + shin * 0.5), 2.3)

    wd = p.weapon if p.weapon is not None else p.arm_f[1] + 90
    return Skeleton(hip, neck, up, head, hr, sh_f, sh_b, el_f, el_b, hand_f, hand_b,
                    hip_f, hip_b, knee_f, knee_b, ank_f, ank_b,
                    toe(knee_f, ank_f, p.toe_f, p.foot_f[1] >= -0.01), toe(knee_b, ank_b, p.toe_b, p.foot_b[1] >= -0.01),
                    wd, p.arm_f[1], p)


# ---------------------------------------------------------------------------
# Animation poses
# ---------------------------------------------------------------------------

def _idle():
    out = []
    for i in range(4):
        b = 1 if i in (2, 3) else 0          # breathe: settle 1px
        sw = [0, 0.3, 0.6, 0.3][i]
        out.append(Pose(hip=(0, b), lean=2, head=(0, 0),
                        arm_f=(12 - b * 3, 40 - b * 6), arm_b=(-6, 8 + b * 4),
                        foot_f=(2.5, 0), foot_b=(-2.5, 0),
                        weapon=118 - b * 6, hair=(sw, 0), cape=0.12 + 0.05 * b))
    return out


def _run():
    out = []
    n = 6
    for i in range(n):
        t = i / n
        def foot(ph):
            c = math.cos(2 * math.pi * ph)
            x = 5.0 * c
            if (ph % 1.0) < 0.5:
                y = 0.0  # planted, sweeping back
            else:
                y = -3.6 * math.sin(math.pi * ((ph % 1.0) - 0.5) * 2)
            return (x + 0.5, y)
        ff, fb = foot(t), foot(t + 0.5)
        bob = [1, 0, -1, 1, 0, -1][i]
        sw = math.cos(2 * math.pi * t)
        out.append(Pose(hip=(1, bob - 0.5), lean=12,
                        arm_f=(-35 * sw + 10, -35 * sw + 75), arm_b=(35 * sw - 5, 35 * sw + 55),
                        foot_f=ff, foot_b=fb,
                        weapon=140 - 20 * sw,
                        hair=(1.5 + 0.5 * (bob + 1), 0), cape=0.55 + 0.1 * sw))
    return out


def _jump():
    return [
        Pose(hip=(0, -2), lean=6, arm_f=(150, 170), arm_b=(-40, -20),
             foot_f=(1.5, -1), foot_b=(-1.5, -0.5), toe_f=50, toe_b=60, weapon=200,
             hair=(0.5, -1.5), cape=0.2, cape_lift=-0.4),
        Pose(hip=(0, -3), lean=4, arm_f=(120, 160), arm_b=(-70, -40),
             foot_f=(3.5, -5), foot_b=(-2.0, -3), toe_f=60, toe_b=40, weapon=185,
             hair=(1, -1), cape=0.3, cape_lift=-0.3),
    ]


def _fall():
    out = []
    for i in range(2):
        k = i
        out.append(Pose(hip=(0, -3), lean=-4, arm_f=(115 + 10 * k, 150 + 10 * k),
                        arm_b=(-110 - 10 * k, -140 - 10 * k),
                        foot_f=(3, -1.5 - k), foot_b=(-2.5, -0.5), toe_f=45, toe_b=10,
                        weapon=150 + 10 * k, hair=(0.5, 2 + k), cape=0.25,
                        cape_lift=0.8 + 0.2 * k))
    return out


def _dash():
    return [
        Pose(hip=(-1, 2), lean=35, arm_f=(-70, -40), arm_b=(-90, -60),
             foot_f=(6, 0), foot_b=(-8, -1.5), toe_f=100, toe_b=60, weapon=-110,
             hair=(3.5, 0), cape=0.95),
        Pose(hip=(0, 2), lean=38, arm_f=(-75, -45), arm_b=(-95, -65),
             foot_f=(7, -0.5), foot_b=(-8.5, -2.0), toe_f=100, toe_b=60, weapon=-105,
             hair=(4, 0.5), cape=1.0),
    ]


def _slash_side():
    return [
        Pose(hip=(-1, 0), lean=-6, arm_f=(170, 200), arm_b=(-20, 20),
             foot_f=(3.5, 0), foot_b=(-3, 0), weapon=215, hair=(0, 0), cape=0.2),
        Pose(hip=(-2.5, 1), lean=14, arm_f=(100, 95), arm_b=(-40, -10),
             foot_f=(6, 0), foot_b=(-3.5, 0), weapon=92, hair=(1.5, 0), cape=0.45,
             smear=True),
        Pose(hip=(-0.5, 1), lean=18, arm_f=(55, 40), arm_b=(-50, -20),
             foot_f=(6.5, 0), foot_b=(-3.5, 0), weapon=48, hair=(2, 0), cape=0.5),
        Pose(hip=(-0.5, 1), lean=10, arm_f=(35, 70), arm_b=(-25, 0),
             foot_f=(5, 0), foot_b=(-3, 0), weapon=110, hair=(1, 0), cape=0.3),
    ]


def _slash_up():
    # hands stay in front of the face at chin height; the blade does the overhead arc
    return [
        Pose(hip=(0, 1), lean=4, arm_f=(-10, 30), arm_b=(-10, 20),
             foot_f=(3, 0), foot_b=(-3, 0), weapon=-65, hair=(0.5, 0), cape=0.2),
        Pose(hip=(0, -1), lean=-4, arm_f=(95, 125), arm_b=(-40, -10),
             foot_f=(2.5, 0), foot_b=(-2.5, 0), weapon=150, hair=(0.5, -0.5), cape=0.3,
             smear=True),
        Pose(hip=(0, -1), lean=-8, arm_f=(105, 140), arm_b=(-45, -15),
             foot_f=(2.5, 0), foot_b=(-2.5, 0), weapon=195, hair=(0, -1), cape=0.3),
        Pose(hip=(0, 0), lean=-2, arm_f=(80, 120), arm_b=(-25, 0),
             foot_f=(2.5, 0), foot_b=(-2.5, 0), weapon=165, hair=(0, 0), cape=0.2),
    ]


def _slash_down():
    # airborne downward strike: legs tucked, blade sweeps forward -> down
    return [
        Pose(hip=(0, -6), lean=-6, arm_f=(115, 140), arm_b=(-60, -30),
             foot_f=(3, -7), foot_b=(-2, -6), toe_f=50, toe_b=30, weapon=110,
             hair=(0, 1), cape=0.3, cape_lift=0.5),
        Pose(hip=(0, -6), lean=8, arm_f=(60, 30), arm_b=(-60, -30),
             foot_f=(3, -8), foot_b=(-2.5, -7), toe_f=50, toe_b=30, weapon=12,
             hair=(0, 1.5), cape=0.3, cape_lift=0.7, smear=True),
        Pose(hip=(0, -6), lean=10, arm_f=(20, 5), arm_b=(-60, -30),
             foot_f=(3, -8), foot_b=(-2.5, -7), toe_f=50, toe_b=30, weapon=-5,
             hair=(0, 2), cape=0.3, cape_lift=0.8),
        Pose(hip=(0, -6), lean=6, arm_f=(30, 15), arm_b=(-50, -20),
             foot_f=(3, -7), foot_b=(-2, -6), toe_f=40, toe_b=30, weapon=10,
             hair=(0, 1.5), cape=0.3, cape_lift=0.7),
    ]


def _hurt():
    return [Pose(hip=(-2, 0), lean=-16, head=(-0.5, 0), arm_f=(60, 110), arm_b=(-120, -150),
                 foot_f=(3.5, 0), foot_b=(-3, -0.5), weapon=150, hair=(-1, -1),
                 cape=0.1, cape_lift=-0.2, face="hurt")]


def _death():
    return [
        Pose(hip=(-2, 0), lean=-20, arm_f=(70, 120), arm_b=(-120, -150),
             foot_f=(3.5, 0), foot_b=(-3, -0.5), weapon=150, hair=(-1, -1), cape=0.1,
             face="hurt"),
        Pose(hip=(0, 3), lean=25, arm_f=(10, 20), arm_b=(-10, 0),
             foot_f=(4, 0), foot_b=(-3, 0), toe_b=150, weapon=95, hair=(0, 1), cape=0.1,
             face="dead"),
        Pose(hip=(1, 4.5), lean=62, head_rot=40, hat=(33.0, 24.0, 35, "air"), arm_f=(60, 85), arm_b=(0, 10),
             foot_f=(3, 0), foot_b=(-4, 0), toe_f=150, toe_b=160, weapon=178, hair=(0, 1),
             cape=0.8, face="dead"),
        Pose(hip=(-4, 4.0), lean=88, head_rot=80, hat=(38.0, 44.4, -12, "ground"), head=(0, -0.6), arm_f=(80, 80), arm_b=(70, 75),
             foot_f=(-10, -3.6), foot_b=(-11, -2.8), toe_f=180, toe_b=180, weapon=170,
             hair=(0, 0), cape=1.0, face="dead"),
    ]


WALL_X = 15.5  # wall contact plane for wall_slide (wall is behind = -x)


def _wall_slide():
    return [Pose(hip=(-1.5, -1), lean=-6, arm_f=(60, 95), arm_b=(-100, -95),
                 foot_f=(3, -2.5), foot_b=(WALL_X - 24 + 1.2, -4.5), toe_b=180, weapon=140,
                 hair=(0, -2), cape=0.1, cape_lift=0.6)]


POSES = {
    "idle": _idle(), "run": _run(), "jump": _jump(), "fall": _fall(), "dash": _dash(),
    "slash_side": _slash_side(), "slash_up": _slash_up(), "slash_down": _slash_down(),
    "hurt": _hurt(), "death": _death(), "wall_slide": _wall_slide(),
}

for _n, _f, _, _ in ANIMS:
    assert len(POSES[_n]) == _f, _n


def all_frames():
    """Yield (row, col, anim_name, frame_idx, Skeleton)."""
    for row, (name, n, _, _) in enumerate(ANIMS):
        for col in range(n):
            yield row, col, name, col, build(POSES[name][col])
