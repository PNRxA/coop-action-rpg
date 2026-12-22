"""Hairstyles: a front piece (layer `hair`) and for some a back piece (`hair_back`, drawn behind
the body, same number). Dyed by the hair colour; `parts.hair_tips` blends the tips to the second
dye; ties and beads are trim, glowing strands glowing trim. Grid rules: doll_kit.py."""
from __future__ import annotations

from redraw import doll_kit as D
from redraw.doll_kit import Art, trail

SCRUFFY = Art("""
......55..5....
..55.5555554...
.45555554455455
.44555444445545
4444554444444544
.444444454444444
.334444444..34..
..3344443...4...
.3334443........
333443334.......
.33333334.......
...33333........
...3333.........
....33..........
""", 8, 7)


def front(art, **kw):
    """The usual front piece: the pixels behind the head trail the pose's hair motion."""
    def draw(sk, cv):
        sw, lift = sk.pose.hair
        D.draw(cv, art.moved(lambda c: trail(c, sw, lift, **kw)), D.head_frame(sk), 4, inner=D.flesh(sk))
    return draw


HAIR = [("Scruffy", front(SCRUFFY))]
HAIR_BACK = []
