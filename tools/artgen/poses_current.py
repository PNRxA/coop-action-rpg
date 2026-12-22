"""Pose table of the paper doll the game ships today (see `poses.py`)."""
from __future__ import annotations

import math

from rig import WALL_X, Pose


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


def _wall_slide():
    return [Pose(hip=(-1.5, -1), lean=-6, arm_f=(60, 95), arm_b=(-100, -95),
                 foot_f=(3, -2.5), foot_b=(WALL_X - 24 + 1.2, -4.5), toe_b=180, weapon=140,
                 hair=(0, -2), cape=0.1, cape_lift=0.6)]


# ---------------------------------------------------------------------------
# Cosmetic rows: stances, emotes, profession poses
# ---------------------------------------------------------------------------

def _idle_b():
    # relaxed: weight on the back leg, front hand on the hip
    out = []
    for i in range(4):
        b = [0, 0, 1, 1][i]
        sw = [0, 0.3, 0.6, 0.3][i]
        out.append(Pose(hip=(-0.5, b), lean=-2, head=(0, 0), arm_f=(-40, 40 - b * 4),
                        arm_b=(-10, 4 + b * 3), foot_f=(4.0, 0), foot_b=(-2.0, 0),
                        tool="sheathed", hair=(sw, 0), cape=0.1 + 0.04 * b))
    return out


def _idle_c():
    # proud: wide stance, arms folded across the chest
    out = []
    for i in range(4):
        b = [0, 0, 1, 1][i]
        out.append(Pose(hip=(0, b * 0.8), lean=-4, head=(0, -0.2 * b), arm_f=(30, 150 + 6 * b),
                        arm_b=(20, 140), foot_f=(4.5, 0), foot_b=(-4.5, 0),
                        tool="sheathed", hair=([0, 0.3, 0.5, 0.3][i], 0), cape=0.12))
    return out


def _sit():
    out = []
    for i in range(4):
        b = [0, 0, 0.6, 0.6][i]
        out.append(Pose(hip=(-2.5, 8.0), lean=-6 + b, head=(0, b * 0.4), arm_f=(20, 60),
                        arm_b=(-30, -10), foot_f=(7.5, 0), foot_b=(6.0, 0), toe_f=150, toe_b=150,
                        tool="sheathed", hair=(0.3 * i % 2, 0), cape=0.0, face="calm"))
    return out


def _lean():
    # leaning back, arms crossed, back foot crossed behind
    out = []
    for i in range(4):
        b = [0, 0, 0.6, 0.6][i]
        out.append(Pose(hip=(1.5, 0.4 + b * 0.5), lean=-14, head=(0, 0), arm_f=(30, 152),
                        arm_b=(25, 140), foot_f=(3.5, 0), foot_b=(5.2, 0), toe_b=120,
                        tool="sheathed", hair=(-0.3, 0), cape=0.05, face="calm"))
    return out


def _cheer():
    out = []
    for i in range(4):
        up = [0, -2, -3, -1][i]
        a = [112, 128, 134, 122][i]
        out.append(Pose(hip=(0, up), lean=-6, head_rot=-14, arm_f=(a, a + 45), arm_b=(a - 8, a + 35),
                        foot_f=(2.5, up * 0.8), foot_b=(-2.0, up * 0.8), toe_f=60 if up else None,
                        toe_b=60 if up else None, tool="sheathed", hair=(0.3, -0.4 * up),
                        cape=0.25, cape_lift=-0.1 * up, face="happy"))
    return out


def _wave():
    out = []
    for i in range(4):
        sw = [-20, 0, 20, 0][i]
        out.append(Pose(hip=(0, 0), lean=-2, arm_f=(96, 168 + sw), arm_b=(-8, 10),
                        foot_f=(2.5, 0), foot_b=(-2.5, 0), tool="sheathed",
                        hair=([0, 0.3, 0.6, 0.3][i], 0), cape=0.12, face="happy"))
    return out


def _dance():
    out = []
    for i in range(6):
        t = i / 6
        s = math.sin(2 * math.pi * t)
        c = math.cos(2 * math.pi * t)
        up = -1.5 * abs(s)
        out.append(Pose(hip=(1.2 * s, up + 0.5), lean=8 * s, arm_f=(110 + 40 * c, 150 + 30 * c),
                        arm_b=(110 - 40 * c, 150 - 30 * c),
                        foot_f=(3.0 + 1.5 * s, min(0.0, -2.5 * s)), foot_b=(-2.5 + 1.5 * s, min(0.0, 2.5 * s)),
                        tool="sheathed", hair=(1.0 * s, 0.5 * c), cape=0.3 + 0.2 * abs(s),
                        face="happy"))
    return out


def _mine():
    # pick raised overhead, then struck down in front
    return [
        Pose(hip=(-0.5, 0.5), lean=-8, arm_f=(165, 200), arm_b=(150, 190), foot_f=(4, 0),
             foot_b=(-3.5, 0), tool="pick", tool_dir=230, hair=(0, -0.5), cape=0.15),
        Pose(hip=(0, 0.5), lean=6, arm_f=(120, 140), arm_b=(110, 130), foot_f=(4, 0),
             foot_b=(-3.5, 0), tool="pick", tool_dir=150, hair=(0.5, 0), cape=0.2),
        Pose(hip=(0.5, 1.5), lean=22, arm_f=(70, 60), arm_b=(60, 55), foot_f=(4.5, 0),
             foot_b=(-3.5, 0), tool="pick", tool_dir=60, hair=(1.2, 0), cape=0.3),
        Pose(hip=(0.5, 1.5), lean=20, arm_f=(65, 50), arm_b=(55, 45), foot_f=(4.5, 0),
             foot_b=(-3.5, 0), tool="pick", tool_dir=40, hair=(1.0, 0.5), cape=0.25),
    ]


def _forage():
    # crouched, reaching for a plant at the feet
    out = []
    for i in range(4):
        r = [0, 6, 12, 6][i]
        out.append(Pose(hip=(-1.5, 5.0), lean=34, head=(0.5, 0), arm_f=(40 - r, 20 - r),
                        arm_b=(30, 10), foot_f=(4.5, 0), foot_b=(-3.0, 0), toe_b=110,
                        tool="sheathed", hair=(1.0, 0.5), cape=0.3, face="calm"))
    return out


def _fish():
    # rod held out in front, bobbing a little
    out = []
    for i in range(4):
        b = [0, 1, 0, -1][i]
        out.append(Pose(hip=(0, 0), lean=-3, arm_f=(70 + 2 * b, 110 + 4 * b), arm_b=(40, 95),
                        foot_f=(3.0, 0), foot_b=(-3.0, 0), tool="rod", tool_dir=145 + 3 * b,
                        hair=([0, 0.3, 0.6, 0.3][i], 0), cape=0.12, face="calm"))
    return out


def _craft():
    # hammering on a work surface at waist height
    return [
        Pose(hip=(0, 0.5), lean=10, arm_f=(150, 175), arm_b=(55, 85), foot_f=(3.5, 0),
             foot_b=(-3.0, 0), tool="mallet", tool_dir=200, hair=(0.3, 0), cape=0.15),
        Pose(hip=(0, 0.5), lean=12, arm_f=(115, 135), arm_b=(55, 85), foot_f=(3.5, 0),
             foot_b=(-3.0, 0), tool="mallet", tool_dir=150, hair=(0.5, 0), cape=0.15),
        Pose(hip=(0, 1.0), lean=16, arm_f=(70, 85), arm_b=(55, 85), foot_f=(3.5, 0),
             foot_b=(-3.0, 0), tool="mallet", tool_dir=95, hair=(0.8, 0.3), cape=0.2),
        Pose(hip=(0, 1.0), lean=15, arm_f=(80, 95), arm_b=(55, 85), foot_f=(3.5, 0),
             foot_b=(-3.0, 0), tool="mallet", tool_dir=110, hair=(0.6, 0.2), cape=0.18),
    ]


POSES = {
    "idle": _idle(), "run": _run(), "jump": _jump(), "fall": _fall(), "dash": _dash(),
    "slash_side": _slash_side(), "slash_up": _slash_up(), "slash_down": _slash_down(),
    "hurt": _hurt(), "death": _death(), "wall_slide": _wall_slide(),
    "idle_b": _idle_b(), "idle_c": _idle_c(), "sit": _sit(), "lean": _lean(), "cheer": _cheer(),
    "wave": _wave(), "dance": _dance(), "mine": _mine(), "forage": _forage(), "fish": _fish(),
    "craft": _craft(),
}
