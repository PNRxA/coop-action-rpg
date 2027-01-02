"""What the ordinary foes share to move by: tweens between hand-placed shapes, the other way round for a turn, and
the streaks of something fast. Bodies, poses and timing are each kind's own (one module a kind)."""
from __future__ import annotations

import copy
import functools
import inspect

import numpy as np

import artkit as K
import raster as R


def mix(a, b, t):
    """Between two shapes of the same make (numbers, points, lists of them), `t` of the way."""
    if isinstance(a, (tuple, list)):
        return tuple(mix(x, y, t) for x, y in zip(a, b, strict=True))
    return a + (b - a) * t


def mirrored(s, ax):
    """The sprite the other way round, about the feet at column `ax` of its cell, as the game turns it."""
    o = copy.copy(s)
    o.rgba = np.zeros_like(s.rgba)
    for x in range(s.w):
        to = 2 * ax - 1 - x
        if 0 <= to < s.w:
            o.rgba[:, to] = s.rgba[:, x]
    return o


def streaks(s, *runs):
    """What the eye keeps of something fast: lines (x0, y0, x1, y1, colour) behind it, without an outline."""
    for x0, y0, x1, y1, col in runs:
        m = s.line((x0, y0), (x1, y1))
        s.put(m & ~s.alpha, col)


def under(s, mask, col):
    """Paints only where nothing is yet, with a ring of ink."""
    free = ~s.alpha
    s.put(R.dilate(mask) & ~mask & free, K.INK)
    s.put(mask & free, col)


def roomy(painter, w, h, ox, oy):
    """A canvas of a painter that knows `at`, whose poses are written from (ox, oy) on."""
    p = painter(w, h)
    p.at = (ox, oy)
    return p


def apart(fall_apart, src, seeds, floor, extra=None, **k):
    """A kit's `fall_apart` for a drawing in a roomier cell: seeds, floor and what `extra` draws stay in the pose's pixels."""
    ox, oy = src.at

    def more(p, i):
        p.at = (ox, oy)
        extra(p, i)
    return fall_apart(src, tuple((a + ox, b + oy, *c) for a, b, *c in seeds), floor=floor + oy, **({"extra": more} if extra else {}), **k)


# --- mini-bosses: what lies between their poses ---------------------------------------------------
PLACES = ("x", "y", "deg", "sdeg", "needle", "fwd", "back", "swing", "dx")     # whole numbers that are places or angles; the others count something

BITS = ("coins", "splashes", "puff", "gas", "bits", "shards", "spray", "drops", "sparks", "wax", "left", "fling", "loose", "carry", "motes", "spill")      # what flies about: there, or there


def keyed(fn):
    """A kind's drawing function that remembers what each picture was drawn from, so that more can be drawn between them."""
    given = {k: v.default for k, v in inspect.signature(fn).parameters.items()}
    counts = {k for k, v in given.items() if type(v) is int and k not in PLACES}

    def draw(*first, **pose):
        pose = {**dict(zip(given, first)), **pose}
        p = fn(**pose)
        p.pose = {**given, **pose}
        return p
    draw.counts = counts
    return draw


def posed(fn, ground, tag=""):
    """As `keyed`, for a function that gives its picture unfinished: `fx` paints on it, then it is done."""
    @functools.wraps(fn)
    def whole(*, fx=None, **pose):
        p = fn(**pose)
        if fx:
            fx(p)
        return p.done(ground, tag)
    sig = inspect.signature(fn)
    whole.__signature__ = sig.replace(parameters=[*sig.parameters.values(), inspect.Parameter("fx", inspect.Parameter.KEYWORD_ONLY, default=None)])
    return keyed(whole)


def _number(v):
    return isinstance(v, (int, float)) and not isinstance(v, bool)


def _blend(k, a, b, t):
    """One thing of a pose, `t` of the way: numbers and shapes of the same make move, all else changes at the half."""
    if k == "f" or k in BITS or a is None or b is None:
        return a if t < 0.5 else b
    if k == "ph":                                        # once round is where it began
        return (a + ((b - a + 0.5) % 1.0 - 0.5) * t) % 1.0
    if k == "dx":
        return round(a + (b - a) * t)
    if _number(a) and _number(b):
        return a + (b - a) * t
    if isinstance(a, dict) and isinstance(b, dict) and a.keys() == b.keys():
        return {n: _blend(None, v, b[n], t) for n, v in a.items()}
    if isinstance(a, (tuple, list)) and isinstance(b, (tuple, list)) and len(a) == len(b):
        return tuple(_blend(None, x, y, t) for x, y in zip(a, b, strict=True))
    return a if t < 0.5 else b


def between(draw, a, b, t, **more):
    """The picture `t` of the way from picture a to picture b (beyond 1: past it)."""
    pose = {k: (v if t < 0.5 else b.pose[k]) if k in draw.counts else _blend(k, v, b.pose[k], t) for k, v in a.pose.items()}
    return draw(**{**pose, **more})


def _round(draw, frames, n):
    """A loop of these pictures in n."""
    out = []
    for i in range(n):
        u = i * len(frames) / n
        a, b = frames[int(u)], frames[(int(u) + 1) % len(frames)]
        out.append(a if u == int(u) else between(draw, a, b, u - int(u)))
    return out


def _blow(draw, frames):
    """A blow: its first picture is the hit, and stays; what lies between comes after, as it runs out."""
    a, *rest = frames
    out = [a, between(draw, a, rest[0], 0.2), *rest[:-1], between(draw, rest[-2], rest[-1], 0.5), rest[-1]]
    return out


def told(draw, *steps):
    """A death from its pictures: a number between two of them is the picture that far on the way from one to the next."""
    out = []
    for i, s in enumerate(steps):
        if _number(s):
            a = next(x for x in reversed(steps[:i]) if not _number(x))
            b = next(x for x in steps[i + 1:] if not _number(x))
            s = between(draw, a, b, s)
        out.append(s)
    return out


def enliven(draw, rows, ax, front, look, whole=("c",), past=1.14, wake=({},) * 5, warns=(), loops=(), rise="tired"):
    """A mini-boss's rows from its key poses: what lies between them, and what it does besides fighting.

    ax: its feet's column; front: what is different about it seen from the front, halfway round; look: what it does when
    nothing happens, pose by pose; whole: blows whose frames the game counts, which stay as they are; past: how far the
    last of a warning goes beyond its pose; wake: what else is different about it in each picture of its rising. An ordinary
    foe has names of its own for its rows: warns: those that warn of a blow, loops: those that go round, rise: the one it
    gets up from (None: it has a row for it)."""
    r = dict(rows)
    drawn = lambda n: all(hasattr(p, "pose") for p in r.get(n, ()))  # noqa: E731
    stand = r["idle"][0]
    add = lambda p, k: draw(**{**p.pose, **k})  # noqa: E731
    out = []
    for n, frames in r.items():
        if n in ("hurt", "death", "wake") or n in whole or not drawn(n):
            pass
        elif n in ("rest", "idle", "tired", "bare", "lean", *loops):
            frames = _round(draw, frames, 8)
        elif n == "walk":
            frames = _round(draw, frames, 8)
        elif n.endswith("windup") or n in warns:
            a, b, c = frames
            frames = [between(draw, stand, a, 0.55), a, between(draw, a, b, 0.55), b, between(draw, b, c, 0.5), c, between(draw, b, c, past)]
        else:
            frames = _blow(draw, frames)
        if n != "hurt":
            out.append((n, frames))
        if n == "rest" and drawn(n):                     # it stirs, thinks better of it, and is up, and a little more than up
            out.append(("wake", [between(draw, r["rest"][0], stand, t, **k) for t, k in zip((0.14, 0.04, 0.5, 1.12, 0.96), wake, strict=True)]))
        if n == "idle":
            key = [stand, *(add(stand, k) for k in look), stand]
            seen = []
            for a, b in zip(key, key[1:]):
                seen += [between(draw, a, b, 0.5), b]
            out.append(("idle_look", seen[:-1]))
            f = add(stand, front)
            out.append(("turn", [mirrored(between(draw, stand, f, 0.55), ax), mirrored(f, ax), f, between(draw, stand, f, 0.45)]))
        if n == rise and drawn(n):
            t0, h = r[n][0], r["hurt"][0]
            out.append((f"{n}_hit", [between(draw, t0, h, 0.5), between(draw, t0, h, 0.2)]))
            out.append(("rise", [between(draw, t0, stand, t) for t in (0.35, 0.8, 1.1)]))
        if n == "hurt":
            out.append(("flinch", [*frames, between(draw, frames[-1], stand, 0.65)]))
    return out
