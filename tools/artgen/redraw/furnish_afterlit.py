"""What the afterlit bosses leave for the room (docs/REMATCHES.md, lodgings_art.py)."""
from __future__ import annotations

import artkit as K
from artkit import INK, MOSS, STONE
from redraw import afterlit_colossus as A
from redraw.colossus import IRON

R = K.R


def road_lamp():
    """The Colossus's post cut down to a room's height, in a block of its own road; 32x56."""
    s = K.Spr(32, 56)
    A.post(s, (8, 34), 1, 5, 1, 20, 18)
    block = s.poly([(1, 55), (2, 46), (5, 43), (17, 43), (21, 46), (22, 55)])
    s.put(R.dilate(block) & ~block, INK)
    s.put(block, STONE[2])
    s.put(block & s.poly([(3, 47), (6, 43), (17, 43), (20, 47)]), STONE[4])
    s.put(block & s.rect(0, 53, 31, 55), STONE[1])
    s.put((s.line((12, 47), (10, 51)) | s.line((10, 51), (11, 54))) & block, STONE[1])
    s.put(block & s.rect(18, 47, 22, 55), STONE[1])
    hole = s.rect(6, 43, 10, 44)
    s.put(hole, INK)
    s.put(s.rect(7, 40, 9, 43), IRON[2])
    s.put(s.rect(7, 40, 7, 43), IRON[4])
    for x, y in ((2, 46), (3, 45), (4, 45), (15, 43), (16, 43), (17, 44)):                       # the road had grown over
        s.put(s.rect(x, y, x + 1, y + 1), MOSS[3])
        s.put(s.px((x, y)), MOSS[4])
    return s


FURNISH = {"road_lamp": road_lamp}
