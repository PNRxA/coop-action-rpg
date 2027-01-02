"""The paper doll's alignment check: composes garments, hats, hair and full outfits on every frame
and flags what should never show. `verify.py` runs it on the shipped sheets.

    python3 tools/artgen/doll_check.py                       # everything, drawn from the code
    python3 tools/artgen/doll_check.py hats hair             # only checks of these layers
    python3 tools/artgen/doll_check.py --files               # the shipped sheets instead
    python3 tools/artgen/doll_check.py --moves=hammer        # only the moves of these weapon classes (`moves.py`)

Checks (pixels over all frames: the base sheets', then every weapon class's moves):

- top / bottom:   skin showing through: filled body pixels of the torso, the arms (as far as the
                  sleeves reach, third field of the TOP row) and the legs (except the parts named
                  in the third field of the BOTTOM row) that the garment leaves open
- hat x hair:     every hat with every hair style: hair above a hat's lower edge (`through`),
                  scalp the hair covered until the hat's mask cut it (`scalp`), and hair cut to a
                  raw edge without outline against the background (`raw`)
- raw edges:      any part, and full outfits: filled pixels that touch the background without an
                  outline (glowing and `LOOSE` parts excepted)
- cell edge:      parts that reach the border of their cell
"""
from __future__ import annotations

import functools
import multiprocessing as mp
import os
import sys
from concurrent.futures import ProcessPoolExecutor

import numpy as np
from PIL import Image, ImageDraw

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import characters as CH  # noqa: E402
import moves  # noqa: E402
import parts as P  # noqa: E402
import raster as R  # noqa: E402
import rig  # noqa: E402
from redraw import doll_kit as D  # noqa: E402

ROOT = os.path.join(HERE, "..", "..", "godot", "assets", "characters")
C = rig.CELL
# Known and accepted: {finding: why}. Every entry is shown in the art pass report.
EXCEPTIONS = {}
FRAMES, HEIGHT, OWN = [], 0, {}              # OWN: {weapon class: its slice of the sheets' rows}
FILES = False
_sheets = {}


def frames_of(classes=None):
    """The frames to look at, as rows of one tall sheet: the base sheets (not if `classes` are named),
    then the moves."""
    out, own, top = [], {}, 0
    if classes is None:
        out = [(r, c, f"{n}:{i}", sk, P.body_slot_map(sk)) for r, c, n, i, sk in rig.all_frames()]
        top = len(rig.ANIMS)
    for cls in moves.table() if classes is None else classes:
        out += [(top + r, c, f"{cls}:{n}", sk, P.body_slot_map(sk)) for r, c, n, sk in moves.frames(cls)]
        own[cls] = slice(top * C, (top + moves.height(cls)) * C)
        top += moves.height(cls)
    return out, top * C, own


@functools.cache
def packed(cls):
    return moves.unpack(os.path.join(ROOT, "moves", cls + ".pack"))[1]


def shipped(layer, stem):
    """A sheet as it ships, the moves below it (a file that isn't there is blank)."""
    blank = lambda h: np.zeros((h, CH.SHEET_W, 4), np.uint8)
    path = os.path.join(ROOT, layer, stem + ".png")
    base = HEIGHT - sum(s.stop - s.start for s in OWN.values())
    bits = [np.array(Image.open(path).convert("RGBA")) if os.path.exists(path) else blank(base)] if base else []
    return np.vstack(bits + [packed(cls).get(stem, blank(s.stop - s.start)) for cls, s in OWN.items()])


def no_line(m):
    """The fishing line is a bare one-pixel thread."""
    for r, c, n, _, _ in FRAMES:
        if n.startswith("fish:"):
            m[box(r, c)] = False


def foreign(layer, num):
    """Rows of other weapons' moves: this one is never seen there."""
    m = np.zeros((HEIGHT, CH.SHEET_W), bool)
    for cls, s in OWN.items():
        m[s] = layer == "weapon" and P.weapon_class(num) != cls
    return m


def box(r, c):
    return np.s_[r * C:(r + 1) * C, c * C:(c + 1) * C]


def load(layer, num):
    """(alpha, ink, glow, cut or None) sheets of a part, from the code or the shipped files."""
    key = (layer, num)
    if key in _sheets:
        return _sheets[key]
    cut = None
    if FILES:
        a, m, cut = (shipped(layer, f"{layer}_{num:02d}{end}") for end in ("", "_dye", "_hair"))
        cut = cut[..., 3] > 0 if cut.any() else None
    else:
        idx = [e[2] for e in P.VARIANTS[layer]].index(num) if layer == "hair_back" else num - 1
        a, m = CH.render_sheet(layer, idx, [(r, c, sk, b) for r, c, _, sk, b in FRAMES], HEIGHT)
        a[foreign(layer, num)] = 0
        if layer == "headgear":
            cut = CH.hair_cut_sheet(P.VARIANTS[layer][idx], a, [(r, c, sk, b) for r, c, _, sk, b in FRAMES])
            cut = None if cut is None else cut[..., 3] > 0
    alpha = a[..., 3] > 0
    ink = alpha & (a[..., :3].max(axis=-1) <= 60)
    glow = m[..., 2] > 0 if m is not None else np.zeros_like(alpha)
    glow &= alpha
    _sheets[key] = (alpha, ink, glow, cut)
    return _sheets[key]


def outside(alpha):
    """Empty pixels next to a drawn one, cell by cell (cells do not touch: edges stay empty)."""
    return R.dilate(alpha) & ~alpha


def raw(alpha, ink, glow):
    """Filled, unlit pixels that touch the background."""
    return alpha & ~ink & ~glow & R.dilate(~alpha)


def worst(mask):
    """(total, 'frame count, frame count ...') of a sheet mask."""
    if not mask.any():
        return 0, ""
    per = sorted(((int(mask[box(r, c)].sum()), n) for r, c, n, _, _ in FRAMES), reverse=True)
    return int(mask.sum()), ", ".join(f"{n} {k}" for k, n in per[:3] if k)


# Thin loose bits that are drawn without a full outline on purpose.
LOOSE = {"face", "mouth", "brows"}


def part_findings(job):
    layer, i = job
    e = P.VARIANTS[layer][i]
    num = e[2] if layer == "hair_back" else i + 1
    alpha, ink, glow, _ = load(layer, num)
    out = []

    def add(kind, mask):
        n, where = worst(mask)
        if n:
            out.append((f"{layer} {num} {e[0]}: {kind}", n, where))

    if layer in ("top", "bottom"):
        bare = np.zeros_like(alpha)
        for r, c, _, sk, b in FRAMES:
            fill = b.fill
            if layer == "top":
                need = (b.slot == 3) & fill & (D.torso_frame(sk).local()[1] >= -6.0)
                need &= R.erode(b.slot == 3)
                for front, slot in ((True, 5), (False, 1)):
                    sh, el, hd = D.arm(sk, front)
                    k = e[2] - 0.2
                    if k > 0:
                        m = D.cap(sh, D.lerp(sh, el, min(1.0, k)), 1.45)
                        if k > 1:
                            m |= D.cap(el, D.lerp(el, hd, min(k - 1, 0.55)), 1.3)
                        need |= m & fill & (b.slot == slot)
            else:
                need = fill & ((b.slot == 0) | (b.slot == 2))
                need |= (b.slot == 3) & fill & (D.torso_frame(sk).local()[1] >= 0.0)
                free = D.none()
                for front in (True, False):
                    hp, kn, an, to = D.leg(sk, front)
                    if "thigh" in e[2]:
                        free |= D.cap(hp, kn, 2.4)
                    if "shin" in e[2]:
                        free |= D.cap(kn, an, 2.4)
                    if "foot" in e[2]:
                        free |= D.cap(an, to, 2.4)
                need &= ~free
            bare[box(r, c)] = need & ~alpha[box(r, c)]
        add("skin shows", bare)
    if layer not in LOOSE and layer != "hair_back":
        m = raw(alpha, ink, glow)
        for r, c, _, sk, b in FRAMES:       # an edge cut by the body is closed by the body's outline
            m[box(r, c)] &= ~R.dilate(b.drawn)
        if layer == "weapon":
            no_line(m)
        add("raw edge", m)
    rim = np.zeros_like(alpha)
    rim[::C], rim[C - 1::C], rim[:, ::C], rim[:, C - 1::C] = True, True, True, True
    add("touches the cell edge", alpha & rim)
    return out


def hat_findings(hat):
    e = P.VARIANTS["headgear"][hat - 1]
    ha, hi, hg, cut = load("headgear", hat)
    out = []
    body = np.zeros_like(ha)
    scalp, on = np.zeros_like(ha), np.zeros_like(ha)
    lower = np.zeros_like(ha)                # above the hat's lower edge, in the hat's columns
    for r, c, _, sk, b in FRAMES:
        body[box(r, c)] = b.drawn
        if sk.pose.hat is not None:
            continue
        on[box(r, c)] = True
        X, Y = D.head_frame(sk).local()
        scalp[box(r, c)] = (b.slot == 4) & b.fill & ((Y < -2) | ((X < -1) & (Y < 2)))
        cell = ha[box(r, c)]
        below = np.cumsum(cell[::-1], axis=0)[::-1] > 0
        lower[box(r, c)] = below & ~cell
    keep = len(e) > 2 and e[2] == "keep"
    for h in range(1, len(P.VARIANTS["hair"]) + 1):
        a, i, g, _ = load("hair", h)
        full = a
        a2 = a if cut is None else a & ~cut
        back = np.zeros_like(a), np.zeros_like(a), np.zeros_like(a)
        if any(x[2] == h for x in P.VARIANTS["hair_back"]):
            back = load("hair_back", h)[:3]
        b2 = back[0] if cut is None else back[0] & ~cut
        found = {}
        if not keep:
            found["through"] = (a2 | (b2 & ~body)) & lower & on
        found["scalp"] = scalp & full & ~a2 & ~ha
        # raw: visible hair fill that touches the empty background, but did not without the hat
        alpha = body | a2 | b2 | ha
        ink = np.where(ha, hi, np.where(a2, i, np.where(body, True, back[1])))
        glow = np.where(ha, hg, np.where(a2, g, back[2] & ~body))
        was = raw(body | full | back[0], np.where(full, i, np.where(body, True, back[1])), g | back[2])
        found["raw"] = raw(alpha, ink, glow) & on & ~ha & ~was
        for kind, m in found.items():
            n, where = worst(m)
            if n:
                out.append((f"hat {hat} {e[0]} x hair {h} {P.VARIANTS['hair'][h - 1][0]}: {kind}", n, where))
    return out


def outfits(n=600):
    """A broad fixed sample: every part of every layer turns up, in many mixes."""
    sizes = {l: len(P.VARIANTS[l]) for l in P.LAYERS if l != "hair_back"}
    step = {"cape": 7, "body": 3, "bottom": 11, "top": 17, "hip": 5, "face": 1, "mouth": 1, "brows": 1,
            "face_acc": 7, "hair": 13, "headgear": 19, "weapon": 9}
    out = []
    for k in range(n):
        look = {l: (k * step[l] + k // max(1, sizes[l])) % sizes[l] + 1 for l in sizes if sizes[l]}
        for j, l in enumerate(("cape", "hip", "face_acc", "headgear")):
            if (k + j) % 4 == 0:
                look.pop(l, None)
        out.append(look)
    return out


def outfit_findings(look):
    alpha = np.zeros((HEIGHT, CH.SHEET_W), bool)
    ink, glow = alpha.copy(), alpha.copy()
    cut = load("headgear", look["headgear"])[3] if "headgear" in look else None
    for layer in P.LAYERS:
        num = look.get("hair" if layer == "hair_back" else layer)
        if not num or layer == "hair_back" and not any(x[2] == num for x in P.VARIANTS["hair_back"]):
            continue
        a, i, g, _ = load(layer, num)
        if cut is not None and layer in ("hair", "hair_back"):
            a = a & ~cut
        alpha |= a
        ink, glow = np.where(a, i, ink), np.where(a, g, glow)
    m = raw(alpha, ink, glow)
    no_line(m)
    n, where = worst(m)
    return [("outfit " + " ".join(f"{k}={v}" for k, v in look.items()) + ": raw edge", n, where)] if n else []


def findings(layers=(), files=False, classes=None):
    """[(what, pixels, worst frames)], most pixels first, without the accepted EXCEPTIONS."""
    global FRAMES, HEIGHT, OWN, FILES
    FRAMES, HEIGHT, OWN = frames_of(classes)
    FILES = files
    jobs = [(l, i) for l in P.LAYERS for i in range(len(P.VARIANTS[l])) if not layers or l in layers]
    hats = range(1, len(P.VARIANTS["headgear"]) + 1) if not layers or {"headgear", "hair", "hair_back"} & set(layers) else ()
    # Fork: verify.py runs at import, a spawned worker would run it again (see generate.py).
    fork = mp.get_context("fork") if "fork" in mp.get_all_start_methods() else None
    with ProcessPoolExecutor(os.cpu_count(), mp_context=fork) as pool:
        got = list(pool.map(part_findings, jobs, chunksize=4)) + list(pool.map(hat_findings, hats, chunksize=2))
        if not layers:
            got += list(pool.map(outfit_findings, outfits(), chunksize=10))
    return sorted((f for g in got for f in g if f[0] not in EXCEPTIONS), key=lambda f: (-f[1], f[0]))


def main(args):
    files = "--files" in args
    classes = next((a[8:].split(",") for a in args if a.startswith("--moves=")), None)
    names = {"hats": "headgear", "tops": "top", "bottoms": "bottom", "capes": "cape", "weapons": "weapon"}
    layers = [names.get(a, a) for a in args if not a.startswith("--")]
    bad = findings(layers, files, classes)
    for what, n, where in bad[:40]:
        print(f"{n:5} px  {what}  ({where})")
    hats, hair = len(P.VARIANTS["headgear"]), len(P.VARIANTS["hair"])
    print(f"{sum(f[1] for f in bad)} px in {len(bad)} findings; {sum(len(v) for v in P.VARIANTS.values())} parts x "
          f"{len(FRAMES)} frames, {hats} hats x {hair} hair styles" + ("" if layers else f", {len(outfits())} outfits"))
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
