"""The cells and rows of every weapon class that moves its own way (see `moves.py`).

Coordinates are cell pixels: feet on y 45 about x 24, hips at (24, 35), a standing head's middle at about
(25, 22). `hold(weapon angle, near hand, ...)`; angles as in `rig.py` (0 down, 90 forward, 180 up, 270 back).
The near hand leads; `grip` puts the far one on the shaft as well.
"""
from __future__ import annotations

from moves import hold


def _hammer():
    """Heaved overhead with both hands, thrown down with the whole body, and it takes a while to
    get it up again. The second swing (two-blow combos) tears it up from the floor."""
    lunge = dict(foot_f=(8.0, 0), foot_b=(-8.0, 0), toe_b=52)
    cells = {
        # on the toes, arched back, the head of the hammer far behind
        "heave": hold(225, (17, 16), grip=-3.5, hip=(-1.5, -1.5), lean=-16, foot_f=(4.5, -1.5), foot_b=(-3.5, 0),
                      toe_f=70, toe_b=62, hair=(-0.6, -1.0), cape=0.04, cape_lift=-0.1),
        # the hips go first, hands and hammer come over
        "over": hold(161, (34, 22), grip=-3.5, hip=(1.0, 0), lean=18, foot_f=(8.0, -2.0), foot_b=(-6.0, 0),
                     toe_f=104, toe_b=48, hair=(1.6, -0.2), cape=0.12, cape_lift=-0.1, smear=True),
        "slam": hold(72, (30, 37), grip=-4, hip=(-2.5, 5), lean=46, **lunge,
                     hair=(2.4, 2.2), cape=0.30, cape_lift=0.5, smear=True),
        # everything has come down but the cloak; the head bounces off the stone
        "sink": hold(90, (31, 38), grip=-4, hip=(-2.0, 6), lean=40, head=(0, 1), **lunge,
                     hair=(1.0, 1.4), cape=0.86, cape_lift=0.35),
        "drag": hold(63, (29, 34), grip=-4, hip=(-0.5, 2.5), lean=22, foot_f=(6.5, 0), foot_b=(-6.0, 0), toe_b=70,
                     hair=(0.4, 0.4), cape=0.60, cape_lift=0.05),
        "heft": hold(135, (29, 32), grip=-3, hip=(-1.5, 1), lean=-4, foot_f=(5.0, 0), foot_b=(-4.0, 0),
                     hair=(-0.2, 0), cape=0.22),
        # second swing: torn up from behind the heel
        "low": hold(-45, (21, 35), grip=-3.5, bend=(1, -1), edge=1, hip=(-2, 4), lean=24, foot_f=(6.0, 0), foot_b=(-6.0, 0),
                    hair=(0.4, 1.2), cape=0.30),
        "rip": hold(108, (33, 28), grip=-4, edge=-1, hip=(1, 1.5), lean=6, foot_f=(7.5, 0), foot_b=(-6.5, 0), toe_b=58,
                    hair=(1.2, 0.8), cape=0.20, cape_lift=-0.1, smear=True),
        "rip_air": hold(108, (33, 25), grip=-4, edge=-1, hip=(0.5, -4), lean=4, foot_f=(4.0, -7.0), foot_b=(-5.5, -4.0),
                        toe_f=66, toe_b=0, hair=(1.0, 1.0), cape=0.24, cape_lift=0.2, smear=True),
        "carry": hold(161, (32, 19), grip=-3.5, edge=-1, hip=(0, -0.5), lean=-14, foot_f=(6.0, -1.0), foot_b=(-4.5, 0),
                      toe_f=116, hair=(-0.4, -1.2), cape=0.10, cape_lift=-0.15),
        "sway": hold(206, (19, 17), grip=-3.5, hip=(-1, 0), lean=-12, foot_f=(4.5, 0), foot_b=(-4.0, 0),
                     hair=(-0.4, 0.4), cape=0.26, cape_lift=0.1),
        # up: out of the knees
        "squat": hold(0, (28, 31), grip=-3, hip=(-0.5, 5), lean=20, foot_f=(5.0, 0), foot_b=(-5.0, 0),
                      hair=(0.2, 1.4), cape=0.14),
        "hoist": hold(180, (31, 14), grip=-4, edge=-1, hip=(0.5, -1), lean=-4, foot_f=(4.0, -0.6), foot_b=(-3.5, -0.6),
                      toe_f=60, toe_b=60, hair=(0.4, -1.6), cape=0.06, cape_lift=-0.3, smear=True),
        "topple": hold(206, (18, 16), grip=-4, edge=-1, hip=(0, 0.5), lean=-16, foot_f=(4.5, 0), foot_b=(-4.5, 0),
                       hair=(-0.4, 0.6), cape=0.20, cape_lift=0.2),
        # down: curled over the hammer, the body's weight on top of it
        "arch": hold(206, (17, 12), grip=-3.5, hip=(-0.5, -6), lean=-16, foot_f=(2.0, -7.0), foot_b=(-5.0, -8.5),
                     toe_f=30, toe_b=-40, hair=(0, 1.0), cape=0.20, cape_lift=0.4),
        "drop": hold(0, (26, 31), grip=-4.5, hip=(-1.5, -7), lean=38, foot_f=(3.5, -11.0), foot_b=(-7.5, -9.5),
                     toe_f=70, toe_b=-30, hair=(0.4, 2.8), cape=0.34, cape_lift=1.0, smear=True),
        "ride": hold(0, (26, 32), grip=-4.5, hip=(-1.0, -6), lean=32, foot_f=(4.0, -9.5), foot_b=(-7.0, -10.5),
                     toe_f=60, toe_b=-50, hair=(0.4, 3.0), cape=0.42, cape_lift=1.0),
        # in the air: folds over the blow like a jackknife, then the weight pulls the arms through
        "fly": hold(225, (16, 12), grip=-3.5, hip=(-0.5, -5), lean=-18, foot_f=(2.0, -5.0), foot_b=(-5.5, -6.5),
                    toe_f=30, toe_b=-20, hair=(-0.4, 0.4), cape=0.12, cape_lift=0.2),
        "fold": hold(63, (34, 28), grip=-4, hip=(-2, -5), lean=40, foot_f=(4.5, -7.0), foot_b=(-8.0, -6.5),
                     toe_f=70, toe_b=0, hair=(1.8, 2.0), cape=0.34, cape_lift=0.7, smear=True),
        "trail": hold(18, (29, 31), grip=-4, hip=(-1, -5), lean=32, foot_f=(4.5, -8.0), foot_b=(-6.0, -6.0),
                      toe_f=80, toe_b=10, hair=(0.8, 2.4), cape=0.70, cape_lift=0.7),
        "gather": hold(0, (28, 27), grip=-3, hip=(-0.5, -4), lean=18, foot_f=(4.0, -7.5), foot_b=(-3.5, -6.5),
                       toe_f=60, toe_b=10, hair=(0.2, 1.6), cape=0.20, cape_lift=0.4),
        "launch": hold(180, (31, 11), grip=-4, edge=-1, hip=(0.5, -4), lean=-6, foot_f=(2.0, -3.0), foot_b=(-3.0, -2.0),
                       toe_f=20, toe_b=10, hair=(0.4, -1.0), cape=0.10, cape_lift=-0.2, smear=True),
        "hang": hold(206, (18, 13), grip=-4, edge=-1, hip=(0, -4), lean=-16, foot_f=(4.0, -5.5), foot_b=(-3.0, -2.5),
                     toe_f=60, toe_b=10, hair=(0, 1.6), cape=0.24, cape_lift=0.5),
    }
    rows = {
        "side": (2, [("heave", .040), ("over", .015), ("slam", .130), ("sink", .130), ("drag", .130), ("heft", .140)]),
        "side_b": (1, [("low", .045), ("rip", .095), ("carry", .120), ("sway", .160), ("heft", .140)]),
        "up": (1, [("squat", .045), ("hoist", .125), ("topple", .150), ("sway", .120), ("heft", .140)]),
        "down": (1, [("arch", .045), ("drop", .115), ("ride", .200)]),
        "air_side": (1, [("fly", .045), ("fold", .100), ("trail", .200)]),
        "air_side_b": (1, [("gather", .045), ("rip_air", .095), ("hang", .200)]),
        "air_up": (1, [("gather", .045), ("launch", .115), ("hang", .200)]),
    }
    return cells, rows



def _long_blade():
    """Both hands on a long hilt: the hips turn, the blade comes round wide after them. The second
    blow is thrown over the shoulder and ends low behind the front knee."""
    lunge = dict(foot_f=(8.0, 0), foot_b=(-7.5, 0), toe_b=58)
    cells = {
        "coil": hold(-108, (19, 29), grip=-3, bend=(1, -1), hip=(-2.5, 1.5), lean=-6, foot_f=(4.5, -0.6), foot_b=(-5.0, 0),
                     toe_f=108, hair=(-0.4, 0.2), cape=0.08),
        "sweep": hold(90, (31, 29), grip=-3, hip=(-1.0, 2.5), lean=20, **lunge,
                      hair=(2.4, 0.4), cape=0.24, smear=True),
        "past": hold(27, (31, 31), grip=-3, hip=(0, 2.5), lean=26, **lunge,
                     hair=(2.0, 1.2), cape=0.80, cape_lift=0.10),
        "low": hold(-27, (25, 33), grip=-3, bend=(1, -1), hip=(0, 1.5), lean=20, foot_f=(6.5, 0), foot_b=(-5.5, 0),
                    hair=(0.6, 2), cape=0.66, cape_lift=0.06),
        "ready": hold(63, (28, 31), grip=-3, hip=(-0.5, 0.5), lean=6, foot_f=(4.5, 0), foot_b=(-4.0, 0),
                      hair=(0, 0.2), cape=0.28),
        # second blow
        "shoulder": hold(206, (19, 18), grip=-3, hip=(-2, 0), lean=-14, foot_f=(5.0, -2.0), foot_b=(-4.5, 0),
                         toe_f=112, hair=(-0.6, -0.4), cape=0.06),
        "cleave": hold(63, (32, 32), grip=-3, hip=(-0.5, 4), lean=34, foot_f=(8.5, 0), foot_b=(-9.0, 0), toe_b=50,
                       hair=(2.6, 1.6), cape=0.26, cape_lift=0.3, smear=True),
        "bury": hold(18, (31, 34), grip=-3, hip=(0, 4.5), lean=38, foot_f=(8.5, 0), foot_b=(-9.0, 0), toe_b=50,
                     hair=(1.8, 1.8), cape=0.90, cape_lift=0.28),
        "rise": hold(18, (29, 32), grip=-3, hip=(-0.5, 2), lean=18, foot_f=(6.5, 0), foot_b=(-6.0, 0), toe_b=70,
                     hair=(0.4, 0.4), cape=0.58, cape_lift=0.05),
        # up: a great circle from behind the knee to behind the head
        "dip": hold(-45, (22, 33), grip=-3, bend=(1, -1), hip=(-0.5, 3.5), lean=20, foot_f=(5.0, 0), foot_b=(-4.5, 0),
                    hair=(0.2, 1.6), cape=0.14),
        "arc": hold(162, (33, 15), grip=-3, edge=-1, hip=(0.5, -0.5), lean=-2, foot_f=(4.5, 0), foot_b=(-4.0, -0.6), toe_b=60,
                    hair=(0.6, -1.4), cape=0.08, cape_lift=-0.25, smear=True),
        "over": hold(225, (18, 16), grip=-3, edge=-1, hip=(0.5, 0), lean=-16, foot_f=(4.5, -0.6), foot_b=(-4.0, 0),
                     toe_f=108, hair=(-0.4, -1.0), cape=0.14, cape_lift=-0.1),
        # down: the same circle under the feet
        "raise": hold(135, (32, 20), grip=-3, hip=(-0.5, -6), lean=-6, foot_f=(3.0, -9.0), foot_b=(-4.0, -8.0),
                      toe_f=50, toe_b=0, hair=(0, 0.8), cape=0.22, cape_lift=0.35),
        "under": hold(0, (27, 30), grip=-3, hip=(-1.0, -6.5), lean=30, foot_f=(5.0, -11.0), foot_b=(-7.5, -9.0),
                      toe_f=80, toe_b=-20, hair=(0.6, 2.4), cape=0.40, cape_lift=0.9, smear=True),
        "behind": hold(-45, (23, 31), grip=-3, bend=(1, -1), hip=(-0.5, -6), lean=26, foot_f=(4.0, -10.0),
                       foot_b=(-6.0, -9.5), toe_f=60, toe_b=-40, hair=(0.6, 2.8), cape=0.56, cape_lift=0.9),
        # in the air the legs swing against the blade
        "wind": hold(-108, (20, 25), grip=-3, bend=(1, -1), hip=(-0.5, -4), lean=-6, foot_f=(4.5, -6.5), foot_b=(-2.5, -3.0),
                     toe_f=70, toe_b=10, hair=(0, 1.2), cape=0.14, cape_lift=0.1),
        "reel": hold(90, (32, 25), grip=-3, hip=(-1, -4), lean=18, foot_f=(2.0, -3.5), foot_b=(-7.5, -6.0),
                     toe_f=40, toe_b=-20, hair=(2.0, 1.0), cape=0.40, cape_lift=0.3, smear=True),
        "round": hold(18, (30, 29), grip=-3, hip=(-0.5, -4), lean=24, foot_f=(3.0, -4.5), foot_b=(-7.0, -6.5),
                      toe_f=50, toe_b=-30, hair=(1.4, 2.0), cape=0.76, cape_lift=0.5),
        "perch": hold(206, (18, 13), grip=-3, hip=(-0.5, -5), lean=-14, foot_f=(4.0, -8.0), foot_b=(-4.5, -6.0),
                      toe_f=60, toe_b=-10, hair=(-0.4, 0.6), cape=0.12, cape_lift=0.2),
        "fell": hold(45, (32, 29), grip=-3, hip=(-1.5, -4.5), lean=34, foot_f=(5.0, -6.0), foot_b=(-8.0, -6.0),
                     toe_f=70, toe_b=-10, hair=(1.6, 2.0), cape=0.36, cape_lift=0.6, smear=True),
        "loft": hold(162, (32, 14), grip=-3, edge=-1, hip=(0.5, -4), lean=-4, foot_f=(2.0, -3.0), foot_b=(-4.0, -2.5),
                     toe_f=20, toe_b=0, hair=(0.4, -0.8), cape=0.12, cape_lift=-0.15, smear=True),
    }
    rows = {
        "side": (1, [("coil", .045), ("sweep", .095), ("past", .100), ("low", .120), ("ready", .060)]),
        "finish": (1, [("shoulder", .045), ("cleave", .105), ("bury", .130), ("rise", .140), ("ready", .100)]),
        "up": (1, [("dip", .045), ("arc", .105), ("over", .160), ("ready", .100)]),
        "down": (1, [("raise", .045), ("under", .100), ("behind", .200)]),
        "air_side": (1, [("wind", .045), ("reel", .095), ("round", .200)]),
        "air_finish": (1, [("perch", .045), ("fell", .100), ("round", .200)]),
        "air_up": (1, [("wind", .045), ("loft", .110), ("perch", .200)]),
    }
    return cells, rows


def _short_blade():
    """One hand, a light step, the other arm for balance: down, back up the same way, and a long
    flat cut behind a full lunge."""
    cells = {
        "lift": hold(206, (20, 20), (31, 30), hip=(-1.5, 0.5), lean=-6, foot_f=(4.0, -0.8), foot_b=(-4.0, 0),
                     toe_f=108, hair=(-0.4, 0), cape=0.08),
        "cut": hold(72, (33, 29), (14, 32), bend=(1, -1), hip=(0, 1.5), lean=18, foot_f=(7.0, 0), foot_b=(-5.5, 0), toe_b=64,
                    hair=(1.8, 0.4), cape=0.30, smear=True),
        "done": hold(27, (30, 34), (14, 30), bend=(1, -1), hip=(0.5, 1.5), lean=18, foot_f=(7.0, 0), foot_b=(-5.5, 0), toe_b=64,
                     hair=(1.2, 0.8), cape=0.64, cape_lift=0.08),
        "ease": hold(90, (30, 33), (17, 33), bend=(1, -1), hip=(0, 0.5), lean=8, foot_f=(5.0, 0), foot_b=(-4.0, 0),
                     hair=(0.2, 0.3), cape=0.34),
        # back up
        "turn": hold(18, (24, 35), (18, 34), bend=(1, -1), hip=(0, 2), lean=20, foot_f=(6.0, 0), foot_b=(-5.0, 0), toe_b=70,
                     hair=(0.6, 0.8), cape=0.40),
        "flick": hold(108, (34, 27), (15, 34), bend=(1, -1), edge=-1, hip=(1, 1), lean=8, foot_f=(7.0, 0), foot_b=(-5.5, 0),
                      toe_b=60, hair=(1.2, -0.4), cape=0.26, smear=True),
        "high": hold(162, (32, 19), (15, 33), bend=(1, -1), edge=-1, hip=(0.5, 0.5), lean=-4, foot_f=(6.5, 0), foot_b=(-5.0, 0),
                     hair=(0, -1.0), cape=0.20, cape_lift=-0.1),
        # the last one
        "draw": hold(-90, (16, 30), (32, 29), bend=(-1, 1), hip=(-3, 2), lean=2, foot_f=(4.5, 0), foot_b=(-5.5, 0),
                     hair=(-1, 1), cape=0.06),
        "lunge": hold(90, (34, 30), (11, 29), bend=(1, -1), hip=(0, 4.5), lean=32, foot_f=(9.0, 0), foot_b=(-9.5, 0), toe_b=46,
                      hair=(2.8, 0.8), cape=0.40, cape_lift=0.05, smear=True),
        "stay": hold(45, (33, 33), (11, 32), bend=(1, -1), hip=(0.5, 4.5), lean=32, foot_f=(9.0, 0), foot_b=(-9.5, 0), toe_b=46,
                     hair=(1.8, 1.4), cape=0.90, cape_lift=0.16),
        "up_from": hold(0, (26, 35), (32, 31), hip=(-0.5, 2.5), lean=14, foot_f=(4.5, 0), foot_b=(-4.0, 0),
                        hair=(0, 1.0), cape=0.12),
        "up_cut": hold(162, (31, 15), (16, 33), bend=(1, -1), edge=-1, hip=(0.5, -0.5), lean=-4, foot_f=(4.0, 0),
                       foot_b=(-3.5, -0.8), toe_b=56, hair=(0.4, -1.2), cape=0.10, cape_lift=-0.2, smear=True),
        "up_end": hold(206, (20, 17), (15, 31), bend=(1, -1), edge=-1, hip=(0.5, 0), lean=-10, foot_f=(4.0, 0), foot_b=(-3.5, 0),
                       hair=(0, -0.8), cape=0.18),
        "poise": hold(206, (20, 15), (32, 24), hip=(-0.5, -6), lean=-8, foot_f=(3.5, -9.0), foot_b=(-3.0, -7.5),
                      toe_f=60, toe_b=10, hair=(0, 0.6), cape=0.24, cape_lift=0.35),
        "stab": hold(0, (28, 32), (13, 22), bend=(1, -1), hip=(-0.5, -6), lean=24, foot_f=(4.0, -11.0), foot_b=(-5.5, -7.5),
                     toe_f=70, toe_b=-10, hair=(0.6, 2.2), cape=0.44, cape_lift=0.9, smear=True),
        "after": hold(-27, (25, 32), (13, 20), bend=(1, -1), hip=(-0.5, -6), lean=18, foot_f=(4.0, -9.5), foot_b=(-5.0, -8.0),
                      toe_f=60, toe_b=-10, hair=(0.4, 2.6), cape=0.48, cape_lift=1.0),
        "fly_cut": hold(72, (33, 25), (13, 24), bend=(1, -1), hip=(0, -4), lean=16, foot_f=(4.5, -6.5), foot_b=(-6.0, -4.0),
                        toe_f=66, toe_b=10, hair=(1.6, 0.8), cape=0.36, cape_lift=0.3, smear=True),
        "fly_back": hold(108, (34, 23), (14, 28), bend=(1, -1), edge=-1, hip=(0.5, -4), lean=6, foot_f=(3.5, -5.0),
                         foot_b=(-5.0, -5.0), toe_f=50, toe_b=0, hair=(1.0, 0.4), cape=0.28, cape_lift=0.15, smear=True),
        "fly_end": hold(27, (30, 30), (14, 26), bend=(1, -1), hip=(0, -4), lean=18, foot_f=(4.0, -5.5), foot_b=(-5.5, -4.5),
                        toe_f=60, toe_b=0, hair=(1.0, 1.8), cape=0.60, cape_lift=0.5),
        "fly_lunge": hold(90, (34, 27), (10, 25), bend=(1, -1), hip=(0, -4), lean=30, foot_f=(6.5, -7.0), foot_b=(-9.0, -5.0),
                          toe_f=80, toe_b=20, hair=(2.4, 1.0), cape=0.56, cape_lift=0.3, smear=True),
        "fly_up": hold(162, (31, 11), (16, 29), bend=(1, -1), edge=-1, hip=(0.5, -4), lean=-4, foot_f=(2.5, -5.0),
                       foot_b=(-3.0, -2.5), toe_f=40, toe_b=10, hair=(0.4, -0.6), cape=0.14, cape_lift=-0.1, smear=True),
    }
    rows = {
        "side": (1, [("lift", .035), ("cut", .100), ("done", .125), ("ease", .060)]),
        "side_b": (1, [("turn", .035), ("flick", .095), ("high", .130), ("ease", .060)]),
        "finish": (1, [("draw", .045), ("lunge", .110), ("stay", .150), ("ease", .080)]),
        "up": (1, [("up_from", .035), ("up_cut", .100), ("up_end", .130), ("ease", .060)]),
        "down": (1, [("poise", .035), ("stab", .110), ("after", .200)]),
        "air_side": (1, [("poise", .035), ("fly_cut", .100), ("fly_end", .200)]),
        "air_side_b": (1, [("after", .035), ("fly_back", .100), ("fly_end", .200)]),
        "air_finish": (1, [("poise", .045), ("fly_lunge", .120), ("fly_end", .200)]),
        "air_up": (1, [("after", .035), ("fly_up", .110), ("poise", .200)]),
    }
    return cells, rows


def _spear():
    """Straight lines only. The far hand guides, the near one drives the shaft through it; the last
    thrust lets go in front and throws the whole length after the point."""
    cells = {
        "load": hold(90, (14, 30), grip=9, bend=(-1, 1), hip=(-3.5, 2), lean=-4, foot_f=(5.0, -0.6), foot_b=(-5.5, 0),
                     toe_f=104, hair=(-1, 0), cape=0.06),
        "thrust": hold(90, (29, 30), grip=7, hip=(0, 3), lean=22, foot_f=(8.5, 0), foot_b=(-8.0, 0), toe_b=54,
                       hair=(2.4, 0.2), cape=0.34, smear=True),
        "pin": hold(90, (29, 31), grip=7, hip=(0.5, 3), lean=24, foot_f=(8.5, 0), foot_b=(-8.0, 0), toe_b=54,
                    hair=(1.8, 1.0), cape=0.82, cape_lift=0.06),
        "haul": hold(90, (19, 31), grip=8, bend=(-1, 1), hip=(-1, 1.5), lean=8, foot_f=(6.0, 0), foot_b=(-5.5, 0),
                     hair=(0.2, 1.2), cape=0.50),
        "load2": hold(90, (12, 30), grip=10, bend=(-1, 1), hip=(-4.5, 3), lean=-8, foot_f=(4.5, -2.0), foot_b=(-6.0, 0),
                      toe_f=116, hair=(-1.2, 1), cape=0.02),
        "full": hold(90, (34, 30), (9, 30), bend=(1, -1), hip=(0.5, 5), lean=42, foot_f=(9.5, 0), foot_b=(-10.5, 0), toe_b=40,
                     hair=(3.0, 0.6), cape=0.50, cape_lift=0.1, smear=True),
        "full2": hold(90, (33, 32), (9, 32), bend=(1, -1), hip=(1.0, 5.5), lean=42, foot_f=(9.5, 0), foot_b=(-10.5, 0), toe_b=40,
                      hair=(2.0, 1.4), cape=0.94, cape_lift=0.2),
        "crouch": hold(162, (25, 37), grip=8, hip=(-0.5, 4.5), lean=14, foot_f=(5.0, 0), foot_b=(-4.5, 0),
                       hair=(-0.5, 1.8), cape=0.14),
        "skewer": hold(180, (30, 24), grip=7, hip=(0.5, -1.5), lean=-4, foot_f=(3.0, -0.8), foot_b=(-3.0, -0.8), toe_f=56,
                       toe_b=56, hair=(0.3, -1.6), cape=0.04, cape_lift=-0.3, smear=True),
        "skewer2": hold(180, (30, 22), grip=7, hip=(0.5, -0.5), lean=-8, foot_f=(3.5, 0), foot_b=(-3.5, 0),
                        hair=(0.1, -0.8), cape=0.12),
        "plant": hold(0, (29, 17), grip=6, hip=(-0.5, -6), lean=-6, foot_f=(3.0, -9.0), foot_b=(-3.0, -8.0),
                      toe_f=50, toe_b=20, hair=(0, 0.6), cape=0.20, cape_lift=0.35),
        "pierce": hold(0, (28, 27), grip=6, hip=(-1, -7), lean=18, foot_f=(4.5, -11.5), foot_b=(-5.0, -11.0), toe_f=70,
                       toe_b=-20, hair=(0.3, 2.8), cape=0.28, cape_lift=1.0, smear=True),
        "pierce2": hold(0, (28, 28), grip=6, hip=(-1, -6), lean=20, foot_f=(4.0, -10.0), foot_b=(-5.5, -9.5), toe_f=60,
                        toe_b=-30, hair=(0.3, 3.0), cape=0.34, cape_lift=1.0),
        "air_load": hold(90, (15, 26), grip=9, bend=(-1, 1), hip=(-2, -4), lean=-6, foot_f=(4.0, -7.0), foot_b=(-4.0, -3.5),
                         toe_f=70, toe_b=10, hair=(-0.4, 0.4), cape=0.12, cape_lift=0.1),
        "air_thrust": hold(90, (27, 27), grip=7, hip=(0, -4), lean=24, foot_f=(4.0, -6.0), foot_b=(-8.0, -5.0), toe_f=60,
                           toe_b=10, hair=(2.0, 0.8), cape=0.46, cape_lift=0.25, smear=True),
        "air_pin": hold(90, (25, 27), grip=7, hip=(0, -4), lean=20, foot_f=(4.0, -6.5), foot_b=(-7.0, -4.5), toe_f=66,
                        toe_b=10, hair=(1.2, 1.6), cape=0.72, cape_lift=0.4),
        "air_full": hold(90, (34, 27), (9, 25), bend=(1, -1), hip=(0, -4), lean=44, foot_f=(2.0, -5.0), foot_b=(-10.0, -6.5),
                         toe_f=40, toe_b=20, hair=(2.6, 0.8), cape=0.76, cape_lift=0.2, smear=True),
        "air_gather": hold(162, (26, 32), grip=8, hip=(-0.5, -4), lean=10, foot_f=(4.0, -8.0), foot_b=(-3.5, -7.0),
                           toe_f=60, toe_b=10, hair=(0, 1.2), cape=0.20, cape_lift=0.4),
        "air_skewer": hold(180, (30, 20), grip=7, hip=(0.5, -4), lean=-4, foot_f=(2.0, -2.5), foot_b=(-3.0, -1.5),
                           toe_f=14, toe_b=10, hair=(0.3, -0.8), cape=0.10, cape_lift=-0.2, smear=True),
    }
    rows = {
        "side": (1, [("load", .045), ("thrust", .105), ("pin", .070), ("haul", .140), ("load", .050)]),
        "finish": (1, [("load2", .050), ("full", .120), ("full2", .150), ("haul", .140)]),
        "up": (1, [("crouch", .045), ("skewer", .115), ("skewer2", .140), ("haul", .100)]),
        "down": (1, [("plant", .045), ("pierce", .115), ("pierce2", .200)]),
        "air_side": (1, [("air_load", .045), ("air_thrust", .105), ("air_pin", .200)]),
        "air_finish": (1, [("air_load", .045), ("air_full", .140), ("air_pin", .200)]),
        "air_up": (1, [("air_gather", .045), ("air_skewer", .120), ("air_pin", .200)]),
    }
    return cells, rows


def _dagger():
    """No wind-up to speak of: the shoulder shoots forward and is back before the foe has seen it. High,
    low, high, and then the whole body behind the fourth."""
    cells = {
        "guard": hold(90, (26, 31), (30, 28), bend=(-1, 1), hip=(-1, 2), lean=10, foot_f=(4.5, 0), foot_b=(-4.5, 0), toe_b=74,
                      hair=(0, 0.2), cape=0.14),
        "jab": hold(90, (35, 27), (20, 29), bend=(1, -1), hip=(1, 2), lean=16, foot_f=(6.5, 0), foot_b=(-5.0, 0), toe_b=64,
                    hair=(1.4, 0.2), cape=0.24, smear=True),
        "snap": hold(108, (29, 31), (28, 30), bend=(-1, 1), hip=(0, 2), lean=12, foot_f=(6.0, 0), foot_b=(-5.0, 0), toe_b=68,
                     hair=(0.8, 0.5), cape=0.44, cape_lift=0.05),
        "duck": hold(90, (21, 33), (31, 28), bend=(-1, 1), hip=(-0.5, 4), lean=20, foot_f=(5.5, 0), foot_b=(-5.0, 0), toe_b=66,
                     hair=(0.2, 0.8), cape=0.26),
        "gut": hold(108, (34, 32), (19, 27), bend=(1, -1), edge=-1, hip=(1, 3.5), lean=20, foot_f=(7.0, 0), foot_b=(-5.5, 0),
                    toe_b=60, hair=(1.2, 0.4), cape=0.30, smear=True),
        "spring": hold(-90, (15, 28), (32, 29), bend=(-1, 1), hip=(-2.5, 3), lean=4, foot_f=(4.0, -0.6), foot_b=(-5.5, 0),
                       toe_f=100, hair=(-0.5, 1), cape=0.06),
        "bite": hold(72, (36, 30), (10, 26), bend=(1, -1), hip=(2, 4), lean=40, foot_f=(9.5, 0), foot_b=(-8.5, 0), toe_b=44,
                     hair=(3.0, 1.0), cape=0.44, cape_lift=0.15, smear=True),
        "held": hold(63, (35, 32), (11, 28), bend=(1, -1), hip=(2, 4.5), lean=38, foot_f=(9.5, 0), foot_b=(-8.5, 0), toe_b=44,
                     hair=(1.8, 1.5), cape=0.92, cape_lift=0.2),
        "coiled": hold(162, (28, 33), (19, 33), bend=(1, -1), hip=(0, 3.5), lean=10, foot_f=(4.0, 0), foot_b=(-4.0, 0),
                       hair=(0, 1.0), cape=0.14),
        "prick": hold(180, (31, 13), (17, 32), bend=(1, -1), hip=(0.5, -1.5), lean=-2, foot_f=(3.0, -0.8), foot_b=(-3.5, -1.2),
                      toe_f=56, toe_b=46, hair=(0.3, -1.4), cape=0.06, cape_lift=-0.25, smear=True),
        "sink": hold(162, (31, 21), (18, 32), bend=(1, -1), hip=(0, 0.5), lean=-2, foot_f=(4.0, 0), foot_b=(-3.5, 0),
                     hair=(0, 0.6), cape=0.20, cape_lift=0.1),
        # both hands on the hilt, point down
        "perch": hold(0, (30, 18), grip=-3, hip=(-0.5, -6), lean=-4, foot_f=(3.5, -10.5), foot_b=(-3.5, -9.5),
                      toe_f=70, toe_b=0, hair=(0, 0.8), cape=0.20, cape_lift=0.4),
        "dive": hold(0, (28, 33), grip=-3, hip=(-1, -7), lean=34, foot_f=(4.0, -12.0), foot_b=(-7.0, -11.5),
                     toe_f=70, toe_b=-40, hair=(0.5, 2.8), cape=0.34, cape_lift=1.0, smear=True),
        "air_guard": hold(90, (26, 27), (31, 25), bend=(-1, 1), hip=(-0.5, -4), lean=8, foot_f=(4.5, -7.5), foot_b=(-3.5, -4.5),
                          toe_f=66, toe_b=10, hair=(0, 0.8), cape=0.24, cape_lift=0.3),
        "air_jab": hold(90, (35, 24), (18, 26), bend=(1, -1), hip=(1, -4), lean=16, foot_f=(3.0, -5.0), foot_b=(-6.0, -4.5),
                        toe_f=44, toe_b=6, hair=(1.4, 0.8), cape=0.36, cape_lift=0.25, smear=True),
        "air_gut": hold(108, (34, 28), (18, 23), bend=(1, -1), edge=-1, hip=(1, -4), lean=20, foot_f=(4.0, -8.0),
                        foot_b=(-5.5, -4.0), toe_f=70, toe_b=10, hair=(1.2, 1.0), cape=0.40, cape_lift=0.35, smear=True),
        "air_bite": hold(72, (36, 27), (9, 23), bend=(1, -1), hip=(1, -4), lean=42, foot_f=(3.5, -6.0), foot_b=(-9.5, -6.5),
                         toe_f=50, toe_b=10, hair=(2.6, 1.2), cape=0.70, cape_lift=0.35, smear=True),
        "air_prick": hold(180, (31, 11), (17, 28), bend=(1, -1), hip=(0.5, -4), lean=-4, foot_f=(2.5, -5.0), foot_b=(-3.0, -2.0),
                          toe_f=40, toe_b=10, hair=(0.3, -0.6), cape=0.12, cape_lift=-0.1, smear=True),
    }
    rows = {
        "side": (1, [("guard", .030), ("jab", .085), ("snap", .145)]),
        "side_b": (1, [("duck", .030), ("gut", .085), ("snap", .145)]),
        "finish": (1, [("spring", .035), ("bite", .115), ("held", .140), ("guard", .060)]),
        "up": (1, [("coiled", .030), ("prick", .100), ("sink", .130)]),
        "down": (1, [("perch", .030), ("dive", .230)]),
        "air_side": (1, [("air_guard", .030), ("air_jab", .085), ("air_guard", .145)]),
        "air_side_b": (1, [("air_guard", .030), ("air_gut", .085), ("air_guard", .145)]),
        "air_finish": (1, [("air_guard", .035), ("air_bite", .130), ("air_guard", .145)]),
        "air_up": (1, [("air_guard", .030), ("air_prick", .110), ("air_guard", .145)]),
    }
    return cells, rows


def _axe():
    """Chops: the elbow leads, the head of the axe comes last and the body drops with it. One down, one
    hooked back up, and the last from both hands."""
    cells = {
        "cock": hold(225, (17, 20), (32, 27), bend=(-1, 1), hip=(-2, 0), lean=-10, foot_f=(4.5, -1.2), foot_b=(-4.0, 0),
                     toe_f=112, hair=(-0.5, 1), cape=0.06),
        "chop": hold(63, (32, 30), (15, 27), bend=(1, -1), hip=(0, 3), lean=28, foot_f=(7.5, 0), foot_b=(-6.0, 0), toe_b=58,
                     hair=(2.2, 1.4), cape=0.28, cape_lift=0.2, smear=True),
        "stuck": hold(45, (31, 33), (15, 30), bend=(1, -1), hip=(0.5, 3.5), lean=28, foot_f=(7.5, 0), foot_b=(-6.0, 0), toe_b=58,
                      hair=(1.4, 1.4), cape=0.74, cape_lift=0.2),
        "wrench": hold(63, (28, 32), (18, 32), bend=(1, -1), hip=(-0.5, 1.5), lean=10, foot_f=(6.0, 0), foot_b=(-5.0, 0),
                       hair=(0.2, 0.4), cape=0.46, cape_lift=0.05),
        # hooked back up
        "drop": hold(-27, (22, 35), (31, 30), bend=(1, 1), edge=1, hip=(-0.5, 3.5), lean=22, foot_f=(6.0, 0), foot_b=(-5.5, 0),
                     toe_b=70, hair=(0.4, 1.0), cape=0.34),
        "hook": hold(117, (33, 27), (15, 33), bend=(1, -1), edge=-1, hip=(1, 1), lean=4, foot_f=(7.0, 0), foot_b=(-6.0, 0),
                     toe_b=56, hair=(1.2, -0.2), cape=0.20, cape_lift=-0.05, smear=True),
        "flung": hold(180, (30, 15), (15, 32), bend=(1, -1), edge=-1, hip=(0.5, 0), lean=-12, foot_f=(6.0, -0.8), foot_b=(-5.0, 0),
                      toe_f=112, hair=(-0.2, -1.2), cape=0.14, cape_lift=-0.1),
        # the last one, two-handed
        "tower": hold(225, (17, 15), grip=-3, hip=(-1, -1.5), lean=-14, foot_f=(5.0, -3.5), foot_b=(-3.5, 0), toe_f=96,
                      toe_b=64, hair=(-0.5, -1.0), cape=0.04, cape_lift=-0.1),
        "fell": hold(63, (32, 34), grip=-3.5, hip=(-0.5, 5), lean=42, foot_f=(8.5, 0), foot_b=(-8.0, 0), toe_b=48,
                     hair=(2.6, 2.4), cape=0.30, cape_lift=0.5, smear=True),
        "deep": hold(45, (31, 36), grip=-3.5, hip=(0, 6), lean=42, foot_f=(8.5, 0), foot_b=(-8.0, 0), toe_b=48,
                     hair=(1.8, 1.8), cape=0.88, cape_lift=0.4),
        "pull": hold(63, (27, 33), grip=-3, hip=(-1.5, 2.5), lean=8, foot_f=(6.5, 0), foot_b=(-6.0, 0),
                     hair=(0.2, 0.4), cape=0.56),
        "swing_up": hold(162, (31, 15), (16, 33), bend=(1, -1), edge=-1, hip=(0.5, -0.5), lean=-4, foot_f=(4.0, 0),
                         foot_b=(-3.5, -0.8), toe_b=56, hair=(0.4, -1.4), cape=0.06, cape_lift=-0.25, smear=True),
        "over": hold(225, (18, 17), (16, 31), bend=(1, -1), edge=-1, hip=(0, 0.5), lean=-14, foot_f=(4.5, 0), foot_b=(-4.0, 0),
                     hair=(-0.3, 0), cape=0.20, cape_lift=0.1),
        "hang": hold(225, (17, 13), grip=-3, hip=(-0.5, -6), lean=-14, foot_f=(3.0, -8.5), foot_b=(-4.5, -8.0),
                     toe_f=50, toe_b=-20, hair=(0, 1.2), cape=0.18, cape_lift=0.35),
        "split": hold(0, (28, 31), grip=-3.5, hip=(-1, -6.5), lean=34, foot_f=(4.5, -11.5), foot_b=(-7.0, -9.0), toe_f=80,
                      toe_b=-20, hair=(0.5, 2.6), cape=0.36, cape_lift=1.0, smear=True),
        "split2": hold(-27, (25, 32), grip=-3.5, bend=(1, -1), hip=(-0.5, -6), lean=28, foot_f=(4.0, -10.0), foot_b=(-6.5, -10.0),
                       toe_f=60, toe_b=-40, hair=(0.5, 2.8), cape=0.46, cape_lift=1.0),
        "air_chop": hold(63, (32, 26), (14, 23), bend=(1, -1), hip=(-0.5, -4), lean=26, foot_f=(5.0, -7.0), foot_b=(-6.5, -5.0),
                         toe_f=74, toe_b=0, hair=(1.8, 1.6), cape=0.34, cape_lift=0.5, smear=True),
        "air_end": hold(18, (30, 31), (14, 26), bend=(1, -1), hip=(0, -4), lean=24, foot_f=(4.5, -7.5), foot_b=(-6.0, -5.5),
                        toe_f=70, toe_b=0, hair=(1.0, 2.0), cape=0.62, cape_lift=0.6),
        "air_hook": hold(117, (33, 23), (14, 29), bend=(1, -1), edge=-1, hip=(0.5, -4), lean=4, foot_f=(3.0, -4.5),
                         foot_b=(-5.5, -5.0), toe_f=40, toe_b=-10, hair=(1.0, 0.2), cape=0.24, cape_lift=0.1, smear=True),
        "air_fell": hold(45, (31, 30), grip=-3.5, hip=(-1.5, -5), lean=40, foot_f=(5.0, -8.0), foot_b=(-8.0, -7.0),
                         toe_f=80, toe_b=-10, hair=(1.8, 2.2), cape=0.36, cape_lift=0.8, smear=True),
        "air_up": hold(162, (31, 11), (16, 29), bend=(1, -1), edge=-1, hip=(0.5, -4), lean=-4, foot_f=(2.5, -4.0),
                       foot_b=(-3.5, -2.0), toe_f=30, toe_b=10, hair=(0.3, -0.8), cape=0.12, cape_lift=-0.1, smear=True),
    }
    rows = {
        "side": (1, [("cock", .045), ("chop", .100), ("stuck", .130), ("wrench", .120)]),
        "side_b": (1, [("drop", .045), ("hook", .100), ("flung", .160), ("wrench", .100)]),
        "finish": (1, [("tower", .050), ("fell", .110), ("deep", .160), ("pull", .140)]),
        "up": (1, [("drop", .045), ("swing_up", .110), ("over", .150), ("wrench", .100)]),
        "down": (1, [("hang", .045), ("split", .115), ("split2", .200)]),
        "air_side": (1, [("hang", .045), ("air_chop", .105), ("air_end", .200)]),
        "air_side_b": (1, [("air_end", .045), ("air_hook", .105), ("air_end", .200)]),
        "air_finish": (1, [("hang", .045), ("air_fell", .110), ("air_end", .200)]),
        "air_up": (1, [("air_end", .045), ("air_up", .110), ("hang", .200)]),
    }
    return cells, rows


def _staff():
    """It never stops turning: held in the middle, one end strikes and the other follows round. The
    last blow lets it run through a whole circle first."""
    cells = {
        "cross": hold(225, (20, 28), grip=5, bend=(-1, 1), hip=(-1.5, 0.5), lean=-6, foot_f=(4.5, -0.6), foot_b=(-4.0, 0),
                      toe_f=106, hair=(-1, 0.6), cape=0.08),
        "strike": hold(90, (30, 28), grip=-5, hip=(0, 1.5), lean=14, foot_f=(7.0, 0), foot_b=(-5.5, 0), toe_b=64,
                       hair=(1.8, 0.2), cape=0.28, smear=True),
        "through": hold(18, (30, 30), grip=-5, hip=(0.5, 1.5), lean=14, foot_f=(7.0, 0), foot_b=(-5.5, 0), toe_b=64,
                        hair=(1.4, 0.8), cape=0.66, cape_lift=0.08),
        "under": hold(-63, (26, 32), grip=-5, bend=(1, 1), hip=(0, 1), lean=8, foot_f=(6.0, 0), foot_b=(-5.0, 0),
                      hair=(0.6, 0.6), cape=0.56, cape_lift=0.04),
        "upright": hold(162, (29, 32), grip=-5, hip=(-0.5, 0), lean=0, foot_f=(4.5, 0), foot_b=(-4.0, 0),
                        hair=(0, 0.2), cape=0.30),
        # the last blow: over the head and round
        "twirl": hold(-45, (20, 17), grip=4, bend=(-1, 1), hip=(-1.5, -0.5), lean=-8, foot_f=(4.5, -2.5), foot_b=(-4.0, 0),
                      toe_f=110, toe_b=72, hair=(-0.6, -0.6), cape=0.10),
        "crack": hold(72, (31, 30), grip=-5.5, hip=(0.5, 3.5), lean=30, foot_f=(8.5, 0), foot_b=(-8.0, 0), toe_b=52,
                      hair=(2.6, 1.2), cape=0.34, cape_lift=0.2, smear=True),
        "carry": hold(0, (30, 31), grip=-5.5, hip=(0.5, 3), lean=24, foot_f=(8.5, 0), foot_b=(-8.0, 0), toe_b=52,
                      hair=(1.8, 1.2), cape=0.86, cape_lift=0.2),
        "turned": hold(-90, (25, 29), grip=-5, bend=(1, 1), hip=(0, 2), lean=12, foot_f=(6.5, 0), foot_b=(-6.0, 0),
                       hair=(0, 1.2), cape=0.64, cape_lift=0.08),
        # up: a wheel over the head
        "set": hold(45, (28, 32), grip=-5, hip=(-0.5, 3), lean=12, foot_f=(4.5, 0), foot_b=(-4.0, 0),
                    hair=(0, 1.0), cape=0.12),
        "wheel": hold(162, (30, 18), grip=-5, hip=(0.5, -1), lean=-4, foot_f=(4.0, 0), foot_b=(-3.5, -0.8), toe_b=58,
                      hair=(0.4, -1.4), cape=0.08, cape_lift=-0.25, smear=True),
        "wheel2": hold(225, (22, 12), grip=-4, hip=(0.5, -0.5), lean=-8, foot_f=(4.0, 0), foot_b=(-3.5, 0),
                       hair=(0, -1.0), cape=0.12, cape_lift=-0.1),
        # down: a wheel under the feet
        "above": hold(63, (29, 22), grip=-5, hip=(-0.5, -6), lean=0, foot_f=(4.0, -10.0), foot_b=(-3.5, -9.0),
                      toe_f=70, toe_b=0, hair=(0, 0.8), cape=0.22, cape_lift=0.35),
        "mill": hold(0, (28, 30), grip=-5, hip=(-0.5, -7), lean=22, foot_f=(5.0, -12.5), foot_b=(-6.0, -11.5),
                     toe_f=90, toe_b=-40, hair=(0.5, 2.4), cape=0.36, cape_lift=0.9, smear=True),
        "mill2": hold(-63, (25, 31), grip=-5, bend=(1, 1), hip=(-0.5, -6.5), lean=18, foot_f=(4.5, -11.5), foot_b=(-6.0, -11.0),
                      toe_f=70, toe_b=-40, hair=(0.5, 2.8), cape=0.48, cape_lift=1.0),
        "air_cross": hold(225, (17, 22), grip=5, bend=(-1, 1), hip=(-0.5, -4), lean=-6, foot_f=(4.0, -7.0), foot_b=(-3.0, -3.5),
                          toe_f=70, toe_b=10, hair=(-0.9, 1), cape=0.14, cape_lift=0.15),
        "air_strike": hold(90, (31, 24), grip=-5, hip=(0, -4), lean=14, foot_f=(2.5, -4.0), foot_b=(-6.5, -6.0),
                           toe_f=40, toe_b=-20, hair=(1.6, 0.8), cape=0.38, cape_lift=0.3, smear=True),
        "air_through": hold(0, (29, 27), grip=-5, hip=(0, -4), lean=14, foot_f=(4.0, -7.0), foot_b=(-5.5, -5.5),
                            toe_f=66, toe_b=-10, hair=(1.0, 1.8), cape=0.62, cape_lift=0.5),
        "air_crack": hold(63, (31, 28), grip=-5.5, hip=(-0.5, -4.5), lean=32, foot_f=(5.0, -7.5), foot_b=(-8.0, -7.0),
                          toe_f=76, toe_b=-10, hair=(2.2, 1.8), cape=0.46, cape_lift=0.6, smear=True),
        "air_wheel": hold(162, (30, 15), grip=-5, hip=(0.5, -4), lean=-4, foot_f=(2.5, -4.0), foot_b=(-3.5, -2.0),
                          toe_f=30, toe_b=10, hair=(0.3, -0.8), cape=0.12, cape_lift=-0.1, smear=True),
    }
    rows = {
        "side": (1, [("cross", .040), ("strike", .095), ("through", .070), ("under", .075), ("upright", .080)]),
        "finish": (2, [("twirl", .030), ("cross", .020), ("crack", .110), ("carry", .080), ("turned", .080), ("upright", .100)]),
        "up": (1, [("set", .040), ("wheel", .100), ("wheel2", .100), ("cross", .060), ("upright", .060)]),
        "down": (1, [("above", .040), ("mill", .100), ("mill2", .200)]),
        "air_side": (1, [("air_cross", .040), ("air_strike", .095), ("air_through", .200)]),
        "air_finish": (1, [("air_cross", .040), ("air_crack", .110), ("air_through", .200)]),
        "air_up": (1, [("air_through", .040), ("air_wheel", .100), ("air_cross", .200)]),
    }
    return cells, rows


def _scythe():
    """It is set down behind the foe and pulled: the blow lands at full reach, then hips and arms haul the
    blade home along the floor. The last one reaps in a great bow from behind."""
    cells = {
        "reach": hold(135, (29, 22), grip=-5, hip=(-1.5, 0), lean=-2, foot_f=(6.0, -1.5), foot_b=(-4.5, 0),
                      toe_f=108, hair=(-0.2, -0.4), cape=0.08),
        "set": hold(72, (31, 32), grip=-6, hip=(0, 4), lean=34, foot_f=(8.5, 0), foot_b=(-7.5, 0), toe_b=54,
                    hair=(2.4, 1.0), cape=0.30, cape_lift=0.2, smear=True),
        "haul": hold(72, (26, 33), grip=-6, hip=(-2.5, 4), lean=10, foot_f=(8.0, 0), foot_b=(-7.0, 0),
                     hair=(-0.6, 0.6), cape=0.66, cape_lift=0.05),
        "home": hold(63, (21, 33), grip=-5, bend=(-1, 1), hip=(-4, 3), lean=-12, foot_f=(7.0, -0.8), foot_b=(-6.0, 0), toe_f=112,
                     hair=(-1.0, 0), cape=0.14),
        "stand": hold(117, (27, 31), grip=-5, hip=(-1, 0.5), lean=2, foot_f=(5.0, 0), foot_b=(-4.5, 0),
                      hair=(-0.2, 0.3), cape=0.16),
        # the last one
        "behind": hold(225, (17, 22), grip=-5, hip=(-3, 1.5), lean=-8, foot_f=(4.5, 0), foot_b=(-5.5, 0),
                       hair=(-0.4, 0.2), cape=0.04),
        "reap": hold(90, (30, 34), grip=-6, hip=(0, 5.5), lean=34, foot_f=(9.0, 0), foot_b=(-9.5, 0), toe_b=46,
                     hair=(2.8, 0.8), cape=0.34, cape_lift=0.1, smear=True),
        "bow": hold(18, (30, 32), grip=-6, hip=(0.5, 5), lean=32, foot_f=(9.0, 0), foot_b=(-9.5, 0), toe_b=46,
                    hair=(1.8, 1.2), cape=0.92, cape_lift=0.15),
        "gather": hold(-27, (25, 30), grip=-5, bend=(1, -1), hip=(-1, 3), lean=18, foot_f=(7.0, 0), foot_b=(-6.5, 0),
                       hair=(0.4, 1.8), cape=0.60, cape_lift=0.05),
        # up: hooked over the head and pulled down
        "low": hold(45, (28, 34), grip=-5, hip=(-0.5, 4), lean=18, foot_f=(5.0, 0), foot_b=(-5.0, 0),
                    hair=(0.1, 1.2), cape=0.14),
        "sky": hold(180, (29, 18), grip=-5.5, edge=-1, hip=(0.5, -1), lean=-4, foot_f=(4.0, 0), foot_b=(-3.5, -0.8), toe_b=58,
                    hair=(0.3, -1.5), cape=0.06, cape_lift=-0.25, smear=True),
        "sky2": hold(206, (21, 19), grip=-5, edge=-1, hip=(-0.5, 1.5), lean=-12, foot_f=(5.0, 0), foot_b=(-4.5, 0),
                     hair=(-0.2, 0.4), cape=0.18, cape_lift=0.15),
        # down
        "lift": hold(162, (29, 15), grip=-5, hip=(-0.5, -6), lean=-8, foot_f=(3.0, -9.0), foot_b=(-4.0, -8.0),
                     toe_f=50, toe_b=-10, hair=(0, 0.6), cape=0.20, cape_lift=0.35),
        "mow": hold(0, (28, 29), grip=-6, hip=(-1, -7), lean=32, foot_f=(4.5, -12.5), foot_b=(-7.5, -11.0), toe_f=80,
                    toe_b=-40, hair=(0.5, 2.6), cape=0.36, cape_lift=1.0, smear=True),
        "mow2": hold(-27, (25, 30), grip=-6, bend=(1, -1), hip=(-0.5, -6), lean=26, foot_f=(4.0, -11.0), foot_b=(-7.0, -11.0),
                     toe_f=60, toe_b=-50, hair=(0.5, 2.9), cape=0.50, cape_lift=1.0),
        "air_set": hold(72, (31, 27), grip=-6, hip=(-0.5, -4), lean=28, foot_f=(4.5, -6.5), foot_b=(-7.0, -5.0),
                        toe_f=66, toe_b=0, hair=(1.8, 1.2), cape=0.38, cape_lift=0.4, smear=True),
        "air_home": hold(45, (25, 30), grip=-5, hip=(-2, -4), lean=8, foot_f=(5.5, -8.0), foot_b=(-3.5, -5.0),
                         toe_f=80, toe_b=10, hair=(0, 1.6), cape=0.44, cape_lift=0.5),
        "air_behind": hold(225, (17, 18), grip=-5, hip=(-0.5, -4), lean=-8, foot_f=(4.5, -6.5), foot_b=(-3.0, -3.0),
                           toe_f=70, toe_b=10, hair=(0, 0.4), cape=0.12, cape_lift=0.1),
        "air_reap": hold(90, (31, 27), grip=-6, hip=(-0.5, -4), lean=30, foot_f=(2.5, -4.5), foot_b=(-9.0, -7.0),
                         toe_f=40, toe_b=-10, hair=(2.2, 1.0), cape=0.52, cape_lift=0.35, smear=True),
        "air_sky": hold(180, (29, 15), grip=-5.5, edge=-1, hip=(0.5, -4), lean=-4, foot_f=(2.5, -4.0), foot_b=(-3.5, -2.0),
                        toe_f=30, toe_b=10, hair=(0.3, -0.8), cape=0.12, cape_lift=-0.1, smear=True),
    }
    rows = {
        "side": (1, [("reach", .045), ("set", .095), ("haul", .070), ("home", .160), ("stand", .120)]),
        "finish": (1, [("behind", .050), ("reap", .110), ("bow", .120), ("gather", .120), ("stand", .100)]),
        "up": (1, [("low", .045), ("sky", .110), ("sky2", .170), ("stand", .120)]),
        "down": (1, [("lift", .045), ("mow", .110), ("mow2", .200)]),
        "air_side": (1, [("lift", .045), ("air_set", .100), ("air_home", .200)]),
        "air_finish": (1, [("air_behind", .050), ("air_reap", .120), ("air_home", .200)]),
        "air_up": (1, [("air_home", .045), ("air_sky", .110), ("lift", .200)]),
    }
    return cells, rows


# In the order of `parts.WEAPON_INFO`; a class that isn't here keeps the base sheet's slashes.
DRAWN = {"short_blade": _short_blade, "long_blade": _long_blade, "hammer": _hammer, "spear": _spear,
         "dagger": _dagger, "axe": _axe, "staff": _staff, "scythe": _scythe}
MOVES = {c: DRAWN[c]() for c in ("short_blade", "long_blade", "hammer", "spear", "dagger", "axe", "staff", "scythe")}
# Side blows that come from below.
BACK = {"hammer": ("side_b",), "short_blade": ("side_b",), "axe": ("side_b",)}
