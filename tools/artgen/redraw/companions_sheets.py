"""Lays the companions out: `companions/<id>.png` and `<id>_glow.png` (four colours of the four rows idle,
move, happy, sleep: row = colour * 4 + row of companions_data.ROWS), `lodgings/naps.png`, and the anchors
that companions.json carries. The drawings are in companions_a, _b, _tide, _c, _d, _dusk, _eaves, _giant and _naps.
"""
from __future__ import annotations

import functools

import artkit as kit
from companions_data import COLOURS, COMPANIONS, ROWS
from redraw import companions_a, companions_b, companions_c, companions_d, companions_dusk, companions_eaves, companions_giant, companions_naps, companions_tide
from redraw.companions_kit import CELL

IDS = [row[0] for row in COMPANIONS]
PETS = {cid: s for m in (companions_a, companions_b, companions_tide, companions_c, companions_d, companions_dusk, companions_eaves, companions_giant)
        for cid, s in m.PETS.items()}
assert set(PETS) == set(companions_naps.NAPS) == set(IDS)


@functools.lru_cache(maxsize=None)
def frames(cid):
    """[idle, move, happy, sleep], four Pets each; asleep it holds each breath for two frames."""
    out, full = companions_naps.NAPS[cid]
    rows = [*PETS[cid].rows(), [out, out, full, full]]
    for (name, n, _), row in zip(ROWS, rows, strict=True):
        assert len(row) == n, f"{cid}/{name}: {len(row)} frames, not {n}"
    return rows


def sheet(cid, glow=False):
    s = PETS[cid]
    paint = (lambda f, key: f.glow(key, s.lit)) if glow else (lambda f, key: f.paint(key))
    return kit.pack([[paint(f, {**key, **companions_naps.DOZE}) for f in row] for key in s.keys for row in frames(cid)],
                    (CELL, CELL), 4)


def naps():
    return kit.pack([[f.paint({**PETS[cid].keys[0], **companions_naps.DOZE}) for f in companions_naps.NAPS[cid]] for cid in IDS],
                    (CELL, CELL), 2)


def anchors():
    """{id: {"head": [[x, y] of the 16 frames], "neck": [...]}}, facing right."""
    return {cid: {at: [list(getattr(f, at)) for row in frames(cid) for f in row] for at in ("head", "neck")} for cid in IDS}


assert all(len(s.keys) == COLOURS for s in PETS.values())
FILES = {**{f"companions/{cid}.png": functools.partial(sheet, cid) for cid in IDS},
         **{f"companions/{cid}_glow.png": functools.partial(sheet, cid, True) for cid in IDS},
         "lodgings/naps.png": naps}
