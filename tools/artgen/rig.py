"""Shared character skeleton and animation rows (the poses are in `poses.py`).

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
UPPER_ARM = 4.5
FOREARM = 4.3
FOOT = 2.5                  # ankle -> toe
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
    # Cosmetic rows (round 3): idle stances, emotes that move the body, profession poses.
    ("idle_b", 4, 5, True),
    ("idle_c", 4, 5, True),
    ("sit", 4, 3, True),
    ("lean", 4, 3, True),
    ("cheer", 4, 8, True),
    ("wave", 4, 8, True),
    ("dance", 6, 10, True),
    ("mine", 4, 8, True),
    ("forage", 4, 6, True),
    ("fish", 4, 4, True),
    ("craft", 4, 8, True),
    # Ranged rows (docs/RANGED.md): frame = 0 raising, 1 full draw, 2 loose, 3 follow-through.
    ("aim_side", 4, 10, False),
    ("aim_up", 4, 10, False),
    ("aim_high", 4, 10, False),
    ("aim_down", 4, 10, False),
    ("air_side", 4, 10, False),
    ("air_up", 4, 10, False),
    ("air_high", 4, 10, False),
    ("air_down", 4, 10, False),
    ("air_low", 4, 10, False),
    ("run_aim", 6, 12, True),
    ("run_aim_up", 6, 12, True),
]
# Rows where the weapon is sheathed on the back (or replaced by a profession tool).
EMOTE_ROWS = ("idle_b", "idle_c", "sit", "lean", "cheer", "wave", "dance", "forage")
TOOL_ROWS = {"mine": "pick", "fish": "rod", "craft": "mallet"}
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
    tool: str | None = None          # None = weapon in hand; 'sheathed' | 'pick' | 'rod' | 'mallet'
    tool_dir: float | None = None    # tool direction angle (from the front hand)
    reach: tuple = (1.0, 1.0)        # arm length factors (front, back): a raised arm clears the hat
    fore: tuple = (1.0, 1.0)         # forearm length factors on top of `reach`: an elbow set by hand
    # Ranged rows only (else None): how far the string is drawn, 0..1. There the far arm (`arm_b`)
    # is stretched out along the aim and holds the bow; the near one draws in front of the chest.
    draw: float | None = None
    nocked: bool = False             # an arrow / bolt lies on the string
    throw: int | None = None         # slash rows: what a sling does, 0 winding up, 1-3 thrown
    # Weapon moves only (`moves.py`):
    both: bool = False               # the far hand holds on to the weapon too
    edge: int | None = None          # side of the cutting edge: 1 below a level blade, -1 above; None = by angle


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
    sh_f = add(sh, fwd, 0.7)
    sh_b = add(sh, fwd, -1.2)
    kf, kb = p.reach
    el_f = add(sh_f, angdir(p.arm_f[0]), UPPER_ARM * kf)
    hand_f = add(el_f, angdir(p.arm_f[1]), FOREARM * kf * p.fore[0])
    el_b = add(sh_b, angdir(p.arm_b[0]), UPPER_ARM * kb)
    hand_b = add(el_b, angdir(p.arm_b[1]), FOREARM * kb * p.fore[1])
    hip_f = add(hip, fwd, 1.1)
    hip_b = add(hip, fwd, -1.2)
    tf = (24.0 + p.foot_f[0], GROUND_Y + p.foot_f[1])
    tb = (24.0 + p.foot_b[0], GROUND_Y + p.foot_b[1])
    knee_f, ank_f = _ik(hip_f, tf, THIGH, SHIN)
    knee_b, ank_b = _ik(hip_b, tb, THIGH, SHIN)

    def toe(knee, ank, override, planted):
        if override is not None:
            return add(ank, angdir(override), FOOT)
        if planted:
            return add(ank, (1.0, 0.0), FOOT)
        shin = math.degrees(math.atan2(ank[0] - knee[0], ank[1] - knee[1]))
        # feet stay mostly flat; follow the shin a little
        return add(ank, angdir(90 + shin * 0.5), FOOT)

    def r(v):       # the same skeleton on every machine
        return (round(v[0], 6), round(v[1], 6))

    wd = p.weapon if p.weapon is not None else p.arm_f[1] + 90
    toes = (toe(knee_f, ank_f, p.toe_f, p.foot_f[1] >= -0.01), toe(knee_b, ank_b, p.toe_b, p.foot_b[1] >= -0.01))
    return Skeleton(r(hip), r(neck), r(up), r(head), hr, *map(r, (
        sh_f, sh_b, el_f, el_b, hand_f, hand_b, hip_f, hip_b, knee_f, knee_b, ank_f, ank_b, *toes)),
        wd, p.arm_f[1], p)


WALL_X = 15.5  # wall contact plane for wall_slide (wall is behind = -x)


def all_frames():
    """Yield (row, col, anim_name, frame_idx, Skeleton) for every frame. Everything that draws or
    measures the doll goes through here."""
    import poses
    table = poses.table()
    for row, (name, n, _, _) in enumerate(ANIMS):
        for col in range(n):
            yield row, col, name, col, build(table[name][col])
