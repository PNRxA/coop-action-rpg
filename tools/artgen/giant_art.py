"""Old Fathom's sheets (docs/OLD_FATHOM.md, docs/ASSETS.md): writes giant/*.png + giant/giant.json. The figure is a cut-out: every
piece is drawn in redraw/fathom_*.py, cropped here to what its frames need, and put together by the engine on whole pixels."""
from __future__ import annotations

import json
import os
from concurrent.futures import ProcessPoolExecutor

import numpy as np
from PIL import Image

import artkit as K

WIDEST = 2048
SIDES = ("left", "right")
# Files of the hands: frames that need about the same cell.
HANDS = {
    "grip": ("grip_0", "grip_1", "grip_tap_0", "grip_tap_1", "grip_tap_2", "grip_tap_3"), "drum": ("drum_0", "drum_1", "drum_2", "drum_3"),
    "open": ("open_0", "open_1", "open_2"), "haul": ("haul_0", "haul_1", "haul_2"), "cover": ("cover_0", "cover_1"), "give": ("give_0", "give_1"),
    **{n: (n,) for n in ("hang", "raised_0", "raised_1", "flinch", "slap_fall", "slap_hit", "slap_settle", "sweep_0", "sweep_1", "flick_0", "flick_1", "reach_0", "reach_1",
                         "wave_0", "wave_1", "wave_2")},
}
# What a hand shows while it does something (crates/sim/src/giant/mod.rs, `Does`). "k": up to that share of the move; "t": up to
# that many seconds, the last one for the rest; "loop": seconds a frame.
DOES = {
    "Rise": {"by": "k", "frames": [[0.66, "raised_1"], [0.80, "hang"], [0.90, "slap_settle"], [1, "grip_0"]]},
    "Grip": {"by": "loop", "each": 0.7, "frames": ["grip_0", "grip_1"], "now_and_then": {"each": 0.10, "frames": ["grip_tap_0", "grip_tap_1", "grip_tap_2", "grip_tap_3"]}},
    "Shift": {"by": "k", "frames": [[0.10, "grip_1"], [0.88, "hang"], [1, "slap_settle"]]},
    "Lift": {"by": "k", "frames": [[0.14, "grip_1"], [0.40, "hang"], [0.62, "raised_0"], [1, "raised_1"]]},
    "Slap": {"by": "t", "frames": [[0.03, "raised_0"], [0.12, "slap_fall"], [0.45, "slap_hit"], [0.70, "slap_settle"], [9, "grip_0"]]},
    "Draw": {"by": "k", "frames": [[0.12, "grip_1"], [1, "sweep_0"]]},
    "Sweep": {"by": "k", "frames": [[0.08, "sweep_0"], [0.94, "sweep_1"], [1, "slap_settle"]]},
    "Tap": {"by": "k", "frames": [[0.10, "drum_3"], [0.20, "drum_2"], [0.30, "drum_1"], [1, "drum_0"]]},
    "Drum": {"by": "t", "frames": [[0.06, "drum_0"], [0.34, "drum_1"], [0.62, "drum_2"], [0.90, "drum_3"], [9, "grip_0"]]},
    "Cock": {"by": "k", "frames": [[1, "flick_0"]]},
    "Flick": {"by": "t", "frames": [[0.40, "flick_1"], [9, "grip_0"]]},
    "Open": {"by": "loop", "each": 0.7, "frames": ["open_0", "open_1", "open_0", "open_2"]},
    "Haul": {"by": "loop", "each": 0.4, "frames": ["haul_0", "haul_1", "haul_0", "haul_2"]},
    "Reach": {"by": "k", "frames": [[0.10, "grip_1"], [0.30, "hang"], [0.62, "reach_0"], [1, "reach_1"]]},
    "Cover": {"by": "loop", "each": 0.6, "frames": ["cover_0", "cover_1"]},
    "Flinch": {"by": "k", "frames": [[0.70, "flinch"], [0.92, "hang"], [1, "slap_settle"]]},
    "Sink": {"by": "k", "frames": [[0.18, "slap_settle"], [1, "hang"]]},
    "Give": {"by": "k", "frames": [[0.60, "give_0"], [1, "give_1"]]},
    "Wave": {"by": "loop", "each": 0.24, "frames": ["wave_0", "wave_1", "wave_2", "wave_1"]},
}
LOOKS = {                                # head sheet, moustache frames, brow frame, seconds a moustache frame
    "Calm": ("calm", ["rest", "sway"], "open", 0.9), "Breath": ("breath", ["drawn"], "wide", 1), "Sigh": ("blow", ["blown_0", "blown_1"], "half", 0.12),
    "Swell": ("full", ["drawn"], "half", 1), "Hum": ("full", ["hum_0", "hum_1"], "shut", 0.08), "Tremble": ("calm", ["rest", "sway"], "worried", 0.12),
    "Shake": ("calm", ["sway", "lifted"], "shut", 0.10), "Shed": ("calm", ["rest", "sway"], "worried_half", 0.3), "Dazzled": ("calm", ["rest"], "dazzled", 1),
}


def _jobs():
    """[(piece, part of its frames)]: what one process draws at a time"""
    from redraw import fathom_arms as A, fathom_beard as B, fathom_head as H
    out = [(f"hand_{side}_{name}", None) for name in HANDS for side in SIDES]
    out += [(name, (d,)) for name, angles in _arms().items() for d in angles]
    out += [("brow", k) for k in H.LIDS]
    out += [("moustache", k) for k in H.MOUST]
    out += [("strands", i) for i in range(len(B.ROOTS))]
    return out + [(n, None) for n in ("head", "elbow", "eyeball", "pupil", "street", "old_line", "snag_left", "snag_right", "loose_line", "wrist_rope", "steps", "things", "chest", "shoulder", "far_figure")]


def _arms():
    """{piece: angles}. A forearm that lies and one that stands need other cells, so each half circle is six files."""
    from redraw import fathom_arms as A
    out = {}
    for side, angles in (("left", A.FORE_LEFT), ("right", A.FORE_RIGHT)):
        n = -(-len(angles) // 6)
        for k in range(6):
            out[f"fore_{side}_{k}"] = angles[k * n:(k + 1) * n]
    return {**out, "upper": A.UPPER_BOTH}


def _draw(job):
    """{piece: [(frame name, picture, anchor)]} of one job."""
    from redraw import fathom_arms as A, fathom_beard as B, fathom_crown as C, fathom_foes as F, fathom_hands as HN, fathom_head as H, fathom_props as P
    piece, k = job
    if piece.startswith("hand_"):
        _, side, name = piece.split("_", 2)
        return {piece: [(n, HN.frame(n, SIDES.index(side) * 2 - 1).rgba, (HN.OX, HN.OY)) for n in HANDS[name]]}
    if piece.startswith(("upper", "fore_")):
        fore = piece.startswith("fore_")
        way = A.FORE if fore else A.UPPER
        out = []
        for d in k:
            s = A.segment(d % 360, cuffed=fore, **way)
            out.append((str(round(d % 360, 2)), s.rgba, (s.w // 2, s.h // 2)))
        return {piece: out}
    if piece == "brow":
        return {f"brow_{side}": [(k, s.rgba, (H.EYES[i][0] - H.BROW_BOX[i][0], H.EYES[i][1] - H.BROW_BOX[i][1]))] for i, (side, s) in enumerate(zip(SIDES, H.brows(k)))}
    if piece == "moustache":
        return {piece: [(k, H.moustache(k).rgba, (H.CX + H.MX, 118))]}
    if piece == "strands":
        n = B.ROOTS[k][2]
        name, h = next((a, b) for a, b in (("strands_short", 76), ("strands_mid", 128), ("strands_long", 178)) if n + 4 <= b)
        return {name: [(f"{k}_{d}", s.rgba, B.STRAND_AT) for d, s in zip(B.DRIFT, B.swaying(k, h))]}
    face = (H.CX, 118)
    if piece == "head":
        return {piece: [(n, H.face(("open", "open"), eyes=False, cheeks=v)[0].rgba, face) for n, v in H.CHEEKS.items()]}
    if piece == "elbow":
        return {piece: [("elbow", A.elbow().rgba, (A.ELBOW_R + 12,) * 2)]}
    if piece == "eyeball":
        return {piece: [("eyeball", H.eyeball().rgba, (25, 25))]}
    if piece == "pupil":
        s = K.Spr(36, 22)
        H.pupil(s, 18, 10)
        return {piece: [("pupil", s.rgba, (18, 10))]}
    if piece == "street":
        return {piece: [(n, C.street(v).rgba, (C.CX, C.GROUND)) for n, v in (("lit", True), ("dim", False))]}
    if piece == "old_line":
        return {piece: [(n, C.old_line(n).rgba, (C.CX, C.GROUND)) for n in ("whole", "slack", "loose")]}
    if piece.startswith("snag_"):
        return {piece: [("loose", H.snag(-1 if piece == "snag_left" else 1, "loose").rgba, (33 if piece == "snag_left" else 27, 37))]}
    if piece == "loose_line":
        return {piece: [(side, HN.loose(v).rgba, (HN.OX, HN.OY)) for side, v in zip(SIDES, (-1, 1))]}
    if piece == "wrist_rope":
        return {piece: [(f"{n}_{lv}", F.wrist_rope(d, lv).rgba, (32, 32)) for n, d in F.ROPE_WAYS.items() for lv in (3, 2, 1)]}
    if piece == "steps":
        return {f"step_{n}": [(n, fn().rgba, at)] for n, (fn, at) in A.STEPS.items()}
    if piece == "things":
        return {f"lost_{n}": [(n, fn().rgba, at)] for n, (fn, at) in B.THINGS.items()}
    if piece == "shoulder":
        return {piece: [(side, P.shoulder(v).rgba, (118, 70)) for side, v in zip(SIDES, (-1, 1))]}
    if piece == "chest":
        return {piece: [("chest", P.chest().rgba, (330, 0))]}
    return {piece: [(str(f), P.far_figure(f).rgba, (76, 160)) for f in range(4)]}


def _pack(frames):
    """(sheet, cell, anchor, columns): the frames cut to the box all of them need round their anchor."""
    x0 = y0 = 10 ** 6
    x1 = y1 = -10 ** 6
    for _, a, (ax, ay) in frames:
        ys, xs = np.nonzero(a[..., 3])
        x0, x1, y0, y1 = min(x0, xs.min() - ax), max(x1, xs.max() + 1 - ax), min(y0, ys.min() - ay), max(y1, ys.max() + 1 - ay)
    x0, y0, x1, y1 = int(x0) - 1, int(y0) - 1, int(x1) + 1, int(y1) + 1
    w, h = x1 - x0, y1 - y0
    n = len(frames)
    cols = min(n, max(1, min(WIDEST // w, max(1, round((n * h / w) ** 0.5)))))
    if any(f[0].endswith("_-8") for f in frames):
        cols = 5                                                 # a strand a row
    sheet = np.zeros((-(-n // cols) * h, cols * w, 4), np.uint8)
    for i, (_, a, (ax, ay)) in enumerate(frames):
        r, c = divmod(i, cols)
        ys, xs = np.nonzero(a[..., 3])
        sheet[ys - ay - y0 + r * h, xs - ax - x0 + c * w] = a[ys, xs]
    return sheet, [w, h], [-x0, -y0], cols


def _glow(sheet):
    from redraw.dusk_kit import STAR
    m = np.zeros(sheet.shape[:2], bool)
    for c in STAR[3:]:
        m |= np.all(sheet == np.array(c, np.uint8), axis=-1)
    return np.where(m[..., None], sheet, 0).astype(np.uint8)


def points():
    from redraw import fathom_arms as A, fathom_beard as B, fathom_crown as C, fathom_hands as HN, fathom_head as H
    eye = (H.CX, 118)                    # the head's anchor: every place below is counted from it
    off = lambda x, y: [round(x - eye[0]), round(y - eye[1])]  # noqa: E731
    hands = {}
    for group, names in HANDS.items():
        for i, n in enumerate(names):
            e = hands[n] = {"piece": group, "frame": i}
            for side, s in zip(SIDES, (-1, 1)):
                x, y, deg = HN.joints(n, s)
                e[side] = {"wrist": [round(x), round(y)], "fore": deg, "knot": [round(v) for v in HN.knot_at(n, s)], "rope": HN.knot_way(n, s)}
    return {
        "chin": [0, 105], "eyes": [off(*e) for e in H.EYES], "look_max": list(H.LOOK_MAX), "crown": off(H.CROWN_AT[0] + C.CX, H.CROWN_AT[1] + C.GROUND),
        "snags": [off(*e) for e in H.SNAG_AT], "keeping": off(H.CX, 148), "nose": off(H.CX, 158),
        "walks": [[*off(x0 + H.CROWN_AT[0], y + H.CROWN_AT[1]), x1 - x0 + 1] for x0, x1, y in C.WALKS + C.PLANKS],
        "strands": [{"root": off(x, y), "length": n, "sheet": next(a for a, b in (("strands_short", 72), ("strands_mid", 124), ("strands_long", 174)) if n <= b),
                     "row": sum(1 for q in B.ROOTS[:i] if _long(q[2]) == _long(n)), "layer": shade, "thing": f"lost_{thing}"}
                    for i, (x, y, n, _, shade, thing) in enumerate(B.ROOTS)],
        "drift": list(B.DRIFT),
        "hands": hands,
        "haul_line": HN.LINE_AT, "give": list(HN.GIVE_AT),
        "arm": {"fore_length": A.FORE["length"], "upper_length": A.UPPER["length"], **{f"fore_{side}": [{"angle": d % 360, "piece": p, "frame": i} for p, ds in _arms().items() if p.startswith(f"fore_{side}") for i, d in enumerate(ds)] for side in SIDES},
                "upper": [{"angle": d, "piece": p, "frame": i} for p, ds in _arms().items() if p.startswith("upper") for i, d in enumerate(ds)], "steps": [{"piece": f"step_{n}", "at": list(at)} for n, at in zip(A.STEPS, A.STEP_AT)], "steps_fore": 55, "shoulder": [0, 0]},
    }


def _long(n):
    return 0 if n <= 72 else 1 if n <= 124 else 2


def build(out_root):
    d = os.path.join(out_root, "giant")
    os.makedirs(d, exist_ok=True)
    pieces = {}
    with ProcessPoolExecutor() as pool:
        for got in pool.map(_draw, _jobs()):
            for name, frames in got.items():
                pieces.setdefault(name, []).extend(frames)
    meta = {}
    for name in sorted(pieces):
        frames = pieces[name]
        sheet, cell, anchor, cols = _pack(frames)
        Image.fromarray(sheet, "RGBA").save(os.path.join(d, f"{name}.png"))
        g = _glow(sheet)
        lit = g[..., 3].any() and not name.startswith("pupil")
        if lit:
            Image.fromarray(g, "RGBA").save(os.path.join(d, f"{name}_glow.png"))
        meta[name] = {"file": f"res://assets/giant/{name}.png", "cell": cell, "anchor": anchor, "frames": len(frames), "cols": cols, "names": [f[0] for f in frames],
                      "glow": f"res://assets/giant/{name}_glow.png" if lit else None}
    looks = {k: {"head": h, "moustache": m, "brow": b, "each": t} for k, (h, m, b, t) in LOOKS.items()}
    keep = {f"{n}.png" for n in meta} | {f"{n}_glow.png" for n in meta if meta[n]["glow"]}
    for n in sorted(os.listdir(d)):                              # pieces that are no more
        if n.removesuffix(".import").endswith(".png") and n.removesuffix(".import") not in keep:
            os.remove(os.path.join(d, n))
    with open(os.path.join(d, "giant.json"), "w") as f:
        json.dump({"pieces": meta, "points": points(), "does": DOES, "looks": looks}, f, indent=1)
        f.write("\n")


def memory(out_root):
    """Bytes of all its pictures as textures."""
    d = os.path.join(out_root, "giant")
    return {n: Image.open(os.path.join(d, n)).size[0] * Image.open(os.path.join(d, n)).size[1] * 4 for n in sorted(os.listdir(d)) if n.endswith(".png")}
