"""Glow maps cut down to what is lit.

Most of a glow map is nothing: two eyes in a cell of 96x80. So its frames are not stored by the cell but each cut to
the box of its lit pixels, packed close, and every picture that is the same only once. Where a frame is kept and where
it goes in its cell stands in the sheet's entry of enemies.json, `cut`: one piece per frame of the sheet (row-major,
as the body's), `x,y,w,h,dx,dy`, separated by `;`. (x, y, w, h): the piece in the file; (dx, dy): its top left corner
in the cell. A frame with nothing lit is an empty piece, a 1x1 one of the file's corner that is never painted.

The game reads it in `crates/sim/src/sheet.rs` and draws it in `nodes/sheet_sprite.rs`."""
from __future__ import annotations

import numpy as np

PAD = 1                 # between two pieces, and round the edge: nothing of a neighbour can show
NOTHING = (0, 0, 1, 1, 0, 0)


def frames(entry):
    """How many frames the sheet has room for, by its entry (`columns`, `animations`)."""
    cols = entry["columns"]
    last = max(a["row"] * cols + a.get("col", 0) + a["frames"] - 1 for a in entry["animations"].values())
    return (last // cols + 1) * cols


def cut(sheet, entry):
    """A whole glow map -> (what is stored, its `cut`)."""
    cw, ch = entry["cell"]
    cols = entry["columns"]
    pieces, at = {}, []
    for i in range(frames(entry)):
        r, c = divmod(i, cols)
        f = sheet[r * ch:(r + 1) * ch, c * cw:(c + 1) * cw]
        ys, xs = np.nonzero(f[..., 3])
        if not len(ys):
            at.append(None)
            continue
        x, y = int(xs.min()), int(ys.min())
        p = f[y:int(ys.max()) + 1, x:int(xs.max()) + 1]
        key = (p.shape[0], p.shape[1], p.tobytes())
        pieces.setdefault(key, p)
        at.append((key, x, y))
    # shelves of falling height, about as wide as they are high in all
    order = sorted(pieces, key=lambda k: (-k[0], -k[1], k[2]))
    area = sum((k[0] + PAD) * (k[1] + PAD) for k in order)
    width = max([int(np.ceil(np.sqrt(area) * 1.05))] + [k[1] for k in order]) + 2 * PAD + 1
    place, x, y, high = {}, PAD + 1, PAD, 0
    for k in order:
        h, w = k[:2]
        if x + w + PAD > width:
            x, y, high = PAD, y + high + PAD, 0
        place[k] = (x, y)
        x, high = x + w + PAD, max(high, h)
    out = np.zeros((y + high + PAD, width, 4), np.uint8)
    for k, (x, y) in place.items():
        out[y:y + k[0], x:x + k[1]] = pieces[k]
    text = ";".join(",".join(map(str, NOTHING if a is None else (*place[a[0]], a[0][1], a[0][0], a[1], a[2]))) for a in at)
    whole = put_back(out, {**entry, "cut": text})
    assert np.array_equal(whole, sheet[:whole.shape[0], :whole.shape[1]] * (whole[..., 3:] > 0)), "a glow map came back different"
    assert not sheet[whole.shape[0]:, :, 3].any()
    return out, text


def put_back(stored, entry):
    """The whole glow map again, frame by frame on the body's grid."""
    cw, ch = entry["cell"]
    cols = entry["columns"]
    rows = [tuple(map(int, p.split(","))) for p in entry["cut"].split(";")]
    out = np.zeros((-(-len(rows) // cols) * ch, cols * cw, 4), np.uint8)
    for i, (x, y, w, h, dx, dy) in enumerate(rows):
        r, c = divmod(i, cols)
        assert dx + w <= cw and dy + h <= ch and y + h <= stored.shape[0] and x + w <= stored.shape[1], (i, x, y, w, h, dx, dy)
        out[r * ch + dy:r * ch + dy + h, c * cw + dx:c * cw + dx + w] = stored[y:y + h, x:x + w]
    return out
