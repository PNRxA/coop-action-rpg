"""The lamp cart's sheets (docs/LAMP_CART.md, docs/ASSETS.md): writes haul/*.png + haul/haul.json. Patience is a cut-out like the giant:
wheels, body, lamp and bell are pieces, set on whole pixels by the engine (nodes/haul_view.rs). Drawn in redraw/haul_*.py."""
from __future__ import annotations

import json
import os

import numpy as np
from PIL import Image

import artkit as K
from giant_art import _pack


def _lit(sheet):
    """What shines by itself: fire, and whatever looks out of the dark."""
    m = np.zeros(sheet.shape[:2], bool)
    for c in (*K.EMBER[2:], K.hx("c9b8f0")):
        m |= np.all(sheet == np.array(c, np.uint8), axis=-1)
    return np.where(m[..., None], sheet, 0).astype(np.uint8)


def build(out_root):
    from redraw import haul_cart as C, haul_props as P
    d = os.path.join(out_root, "haul")
    os.makedirs(d, exist_ok=True)
    meta = {}
    for name, (fn, at) in sorted({**C.FRAMES, **P.FRAMES}.items()):
        frames = [(n, s.rgba, at) for n, s in fn()]
        sheet, cell, anchor, cols = _pack(frames)
        Image.fromarray(sheet, "RGBA").save(os.path.join(d, f"{name}.png"))
        g = _lit(sheet)
        lit = bool(g[..., 3].any())
        if lit:
            Image.fromarray(g, "RGBA").save(os.path.join(d, f"{name}_glow.png"))
        meta[name] = {"file": f"res://assets/haul/{name}.png", "cell": cell, "anchor": anchor, "frames": len(frames), "cols": cols,
                      "names": [f[0] for f in frames], "glow": f"res://assets/haul/{name}_glow.png" if lit else None}
    keep = {f"{n}.png" for n in meta} | {f"{n}_glow.png" for n in meta if meta[n]["glow"]}
    for n in sorted(os.listdir(d)):                              # pieces that are no more
        if n.removesuffix(".import").endswith(".png") and n.removesuffix(".import") not in keep:
            os.remove(os.path.join(d, n))
    with open(os.path.join(d, "haul.json"), "w") as f:
        json.dump({"pieces": meta, "points": C.points()}, f, indent=1)
        f.write("\n")
