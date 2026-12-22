"""Eyes, mouths, brows."""
from __future__ import annotations

from palette import hx
from redraw import doll_kit as D
from redraw.doll_kit import Art

EYE, EYE_W, BLUSH, LIP, TONGUE = hx("1d1430"), hx("f6efe4"), hx("dd8468"), hx("a5563f"), hx("c85a6a")
KEY = {"E": EYE, "w": EYE_W, "b": BLUSH, "m": LIP, "o": TONGUE}
EYES = {"normal": [".E.E", ".E.E"], "hurt": ["E..E", ".E.E", "E..E"], "dead": ["....", "EE.EE"],
        "happy": ["EE.EE"], "calm": ["....", "EE.EE"]}
MOUTHS = {"normal": "bb.mm", "hurt": "..mm.", "dead": "...m.", "happy": "b.mmm", "calm": "b..m."}


def eyes(sk, cv):
    D.stamp(cv, Art(EYES[sk.pose.face], -1, 0), D.head_frame(sk), 4, KEY)


def mouth(sk, cv):
    e = sk.pose.face
    D.stamp(cv, Art([MOUTHS[e]] + (["...o."] if e == "happy" else []), 0, -3), D.head_frame(sk), 4, KEY)


def brows(sk, cv):
    e = sk.pose.face
    if e != "dead":
        D.stamp(cv, Art(["##.##"] if e != "hurt" else [".#..#", "#..#."], -1, 2), D.head_frame(sk), 4, {"#": D.T[3]})


FACE, MOUTH, BROWS = [("Bright", eyes)], [("Smile", mouth)], [("Stern", brows)]
