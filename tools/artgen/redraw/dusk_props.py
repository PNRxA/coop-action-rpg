"""Props of the Plumbless (docs/PLUMBLESS.md): the plumb line that tells what a hollow does to you, the
chime that rings before it turns, and what the riggers left hanging about.

`plumb_line`, `hung_lamp`, `inverted_door`, `scale_pan` and `slab_chain` hang: they go into the air cell right under
a ceiling, and the top of the sheet is the top of that cell (anchor y 16, like `chain_hoist`). The others stand on
the floor. Bronze and gold have no place here: metal is pewter, light is primrose.
"""
from __future__ import annotations

import artkit as K
import raster as R
from artkit import INK, Spr, hx
from redraw.dusk_kit import BLOOD, EDGE, LINE, NIGHT, PEWTER, PLUM, STAR, add, bob, chain, glint, part, seal
from redraw.ruins_props import calm

PK = {"K": INK, "0": PEWTER[0], "1": PEWTER[1], "2": PEWTER[2], "3": PEWTER[3], "4": PEWTER[4], "5": PEWTER[5],
      "r": BLOOD[2], "R": BLOOD[3], "Q": BLOOD[4], "l": LINE[2], "L": LINE[3], "W": LINE[4]}


def edge(m, dx, dy):
    """The pixels of a mask whose neighbour in direction (dx, dy) lies outside it."""
    return m & ~R.shift(m, -dx, -dy)


def glow(s, x, y, r, a=40):
    """Two flat rings of starlight on the empty pixels round a lamp."""
    e = ~s.alpha
    s.put(s.ell(x, y, r, r) & e, (*STAR[3][:3], a // 2))
    s.put(s.ell(x, y, r * 0.66, r * 0.66) & e, (*STAR[3][:3], a))


# --- the plumb line ----------------------------------------------------------------------------
def _staple(s, x=8):
    s.stamp(["K44443332K", ".KK3322KK.", "...K32K...", "...KKKK..."], x - 5, 0, PK)


def _thread(s, pts, lit=3):
    """The line along whole pixels, with ink down both sides so that it reads on any ground."""
    q = [(int(round(x)), int(round(y))) for x, y in K.spline(pts, closed=False, steps=8)]
    m = s.line(*q)
    s.put((R.shift(m, 1, 0) | R.shift(m, -1, 0)) & ~s.alpha, INK)
    s.put(m, LINE[lit])


def _bob_at(s, x, y, deg, w=8.0, h=12.0):
    """The lead, hung at (x, y) and turned: 0 = point down, + = clockwise."""
    r = w / 2
    pts = [(-r * 0.45, 0), (r * 0.45, 0), (r, h * 0.26), (r * 0.9, h * 0.44), (0.5, h), (-0.5, h), (-r * 0.9, h * 0.44), (-r, h * 0.26)]
    m = s.poly(K.xform(pts, (x, y), deg))
    s.put(R.dilate(m) & ~m, INK)
    s.solid(m, PEWTER, tones=(1, 2, 3, 4), outline=None, radius=3)
    band = s.poly(K.xform([(-r, h * 0.3), (r, h * 0.3), (r, h * 0.42), (-r, h * 0.42)], (x, y), deg)) & m
    s.put(band, BLOOD[3])
    return m


def plumb_line(state, f=0):
    """light: the line has gone slack and the lead lolls beside it, point up. turning: it trembles, half
    drawn. heavy: dead straight, a hand longer, the lead bearing down on a stretched line."""
    s = Spr(16, 64)
    if state == "light":
        a = K.wave(f, 6)
        b = K.wave(f, 6, 0.2)
        end = (9.0 + b * 0.7, 43 + round(a))
        _thread(s, [(8, 3), (5.4 - a, 11), (4.0, 20), (6.4 + a * 0.6, 29), (11.6, 37 + a), (13, 43 + a), (11.6, 47 + a), end], 3)
        _bob_at(s, end[0], end[1] + 1, 166 + b * 6, 8.0, 11.0)
    elif state == "turning":
        d = (-1, 1, 0, 1)[f]
        _thread(s, [(8, 3), (8 + d * 0.8, 16), (8 - d * 1.2, 30), (8 + d, 43)], 3)
        _bob_at(s, 8 + d * 0.5, 43, d * 9)
    else:
        s.put(s.rect(7, 3, 9, 50), INK)
        s.put(s.rect(8, 3, 8, 50), LINE[4])
        _bob_at(s, 8.5, 49, 0, 9.0, 13.0)
    _staple(s)
    return calm(s)


# --- the chime ---------------------------------------------------------------------------------
def turn_chime(f=None):
    """A little gallows with three glass rods and a lead clapper on a red line. Ringing, the rods swing
    out of step and the middle one flashes."""
    s = Spr(16, 32)
    for x in (1, 13):                       # the frame
        s.put(s.rect(x - 1, 5, x + 2, 31), INK)
        s.put(s.rect(x, 5, x, 30), PEWTER[2])
        s.put(s.rect(x + 1, 5, x + 1, 30), PEWTER[3 if x == 1 else 4])
    s.stamp(["KKKKKKKKKKKKKKKK", "K33444444444444K", "K22222333333333K", "KKKKKKKKKKKKKKKK"], 0, 3, PK)
    s.stamp([".KKKK.", "K3445K", ".KKKK."], 5, 1, PK)
    s.stamp(["KKKKK", "K234K", "KKKKK"], 0, 29, PK)
    s.stamp(["KKKKK", "K234K", "KKKKK"], 11, 29, PK)
    glass = [NIGHT[4], EDGE[3], EDGE[5]]
    for i, (x, n) in enumerate(((4, 12), (7, 16), (10, 9))):
        d = 0 if f is None else K.wave(f, 6, i * 0.3, 1.5)
        s.put(s.rect(x, 7, x + 1, 8), LINE[2])
        for k in range(n):
            xx = max(3, min(11, x + int(round(d * k / n))))
            s.put(s.px((xx, 9 + k)), glass[0])
            s.put(s.px((xx + 1, 9 + k)), glass[2] if k in (1, 2, 3) else glass[1])
    d = 0 if f is None else int(round(K.wave(f, 6, 0.5, 2)))
    s.put(s.line((8, 26), (8 + d, 27)), BLOOD[3])
    s.stamp(["33", "33", "22"], 7 + d, 27, PK)
    if f is not None and f % 3 == 1:
        glint(s, 6 if f == 1 else 10, 13)
    return s


# --- hanging things ----------------------------------------------------------------------------
def hung_lamp(f=0):
    """A street lamp turned over: its post comes out of the ceiling, the lamp room is at the bottom."""
    s = Spr(16, 48)
    s.stamp(["K222333444K", "K112223334K", ".KKK23KKKK.", "...K23K....", "...KKKK...."], 2, 0, PK)
    s.put(s.rect(6, 4, 9, 28), INK)
    s.put(s.rect(7, 3, 7, 28), NIGHT[2])
    s.put(s.rect(8, 3, 8, 28), NIGHT[4])
    for y in (10, 22):
        s.stamp(["KKKKKK", "K2234K", "KKKKKK"], 5, y, PK)
    s.stamp([
        "...KKKKKK...",
        "..K223344K..",
        ".K22233344K.",
        "KKKKKKKKKKKK"], 2, 26, PK)
    room = s.poly([(3, 30), (13, 30), (11.6, 41), (4.4, 41)])
    s.put(R.dilate(room) & ~room, INK)
    s.put(room, STAR[2])
    k = (0, 1, 0, 0)[f]
    core = s.ell(8, 35, 3.6, 4.8 - k * 0.6)
    s.put(core & room, STAR[3])
    s.put(s.ell(8, 34.6, 2.2, 3.2 + k * 0.5) & room, STAR[4])
    s.put(s.ell(8, 34.4, 1.1, 2.0) & room, STAR[5])
    s.put(s.line((3, 30), (4, 40)) | s.line((12, 30), (11, 40)), PEWTER[3])
    s.put(s.rect(5, 30, 5, 40) & room, STAR[1])
    s.stamp([
        "KKKKKKKKKK",
        "K22333444K",
        ".K123334K.",
        "..KK34KK..",
        "...K33K...",
        "....KK...."], 3, 40, PK)
    glow(s, 8, 35, 7.6)
    return s


def inverted_door(_f=0):
    """Somebody's front door, sill at the ceiling, its fanlight down here. Shut, and sealed."""
    s = Spr(32, 48)
    arch = s.rect(4, 5, 27, 30) | s.ell(16, 31, 12, 12.6)
    add(s, arch)
    s.put(arch, NIGHT[2])                                       # the surround, dressed blocks
    s.put(arch & s.rect(16, 5, 31, 47), NIGHT[3])
    for y in (12, 20, 28):
        s.put(arch & (s.rect(4, y, 8, y) | s.rect(24, y, 27, y)), NIGHT[0])
    for a, b in (((6, 38), (10, 35)), ((26, 38), (22, 35)), ((14, 44), (15, 39)), ((18, 44), (17, 39))):
        s.put(s.line(a, b) & arch, NIGHT[0])
    s.put(edge(arch, 0, 1) & s.rect(0, 32, 31, 47), NIGHT[1])
    s.put(edge(arch, 1, 0), EDGE[2])
    leaf = s.rect(8, 5, 23, 30) | s.ell(16, 31, 8, 8.2)
    s.put(leaf, INK)
    wood = s.rect(9, 5, 22, 27)
    s.put(wood, PLUM[2])
    for x in (9, 14, 19):                                       # boards
        s.put(s.rect(x, 5, x, 27), PLUM[1])
        s.put(s.rect(x + 1, 5, x + 1, 27), PLUM[3])
    for y in (8, 22):                                           # straps
        s.put(s.rect(9, y, 20, y + 1), PEWTER[2])
        s.put(s.rect(9, y, 20, y), PEWTER[3])
        s.put(s.rect(9, y + 2, 20, y + 2), PLUM[0])
    s.stamp([".33.", "3KK4", "3K.4", ".34."], 18, 13, PK)        # the ring stands up on its plate
    s.put(s.rect(19, 17, 20, 18), PEWTER[1])
    fan = s.ell(16, 31, 6.8, 7) & s.rect(0, 30, 31, 47)          # the fanlight, a little light behind it
    s.put(fan, STAR[1])
    s.put(fan & s.ell(17, 31, 4.6, 4.8), STAR[2])
    for b in ((9, 35), (13, 38), (18, 38), (23, 35)):
        s.put(s.line((16, 30), b) & fan, INK)
    step = s.rect(2, 0, 29, 4)                                  # the sill and one step
    add(s, step)
    s.put(step, NIGHT[3])
    s.put(s.rect(2, 3, 29, 4), NIGHT[2])
    s.put(s.rect(2, 4, 29, 4), EDGE[1])
    s.put(s.rect(11, 0, 11, 4) | s.rect(22, 0, 22, 4), NIGHT[1])
    s.put(s.line((10, 18), (16, 20)) | s.line((16, 20), (23, 17)), BLOOD[2])
    seal(s, 15.5, 19.5, 2.4)
    return calm(s)


def scale_pan(_f=0):
    """One pan of some smaller balance, on three chains from a pewter hook. Whatever was in it has gone up."""
    s = Spr(48, 64)
    s.stamp([".KKKKKKKK.", "K22334444K", ".KKK34KKK.", "...K34K...", "...K34KKK.", "..K34KK45K", "..K23K.K4K", "...K2334K.", "....KKKK.."], 19, 0, PK)
    for x1, tone in ((24, 1), (5, 3), (43, 4)):
        a, b = (24, 9), (x1, 50)
        n = b[1] - a[1]
        for i in range(n):
            x = int(round(a[0] + (b[0] - a[0]) * i / n))
            k = i % 5
            pts = [(x, a[1] + i)] if k in (0, 4) else [(x - 1, a[1] + i), (x + 1, a[1] + i)]
            m = s.px(*pts)
            s.put(R.dilate(m) & ~m & ~s.alpha, INK)
            s.put(m, PEWTER[tone if k not in (0, 4) else max(tone - 1, 1)])
    dish = s.poly([(3, 50), (45, 50), (42.4, 55), (36, 59.4), (28, 61.4), (20, 61.4), (12, 59.4), (5.6, 55)])
    part(s, dish, PEWTER, tones=(1, 2, 3), radius=6)
    lip = s.rect(2, 48, 45, 50)
    add(s, lip, PEWTER[0])
    s.put(lip, PEWTER[3])
    s.put(s.rect(2, 48, 45, 48), PEWTER[4])
    s.put(s.rect(26, 48, 44, 48), PEWTER[5])
    s.put(s.rect(2, 50, 45, 50), PEWTER[1])
    s.stamp(["1.11.1.11.1"], 18, 55, PK)                        # the maker's marks
    seal(s, 11.5, 51, 2.2)                                      # stamped and passed, once
    return calm(s)


def slab_chain(_f=0):
    """The chain that carries a piece of street: heavy links, face on and edge on. It runs off both ends of the
    cell, so chains can be hung one under the other."""
    s = Spr(16, 48)
    for y in range(0, 48, 12):
        s.stamp(["KK44KK..", "K3KK4K..", "K3KK4K..", "K2KK4K..", "K2KK3K..", "KK23KK..",
                 ".K33K...", ".K34K...", ".K34K...", ".K24K...", ".K23K...", ".K23K..."], 5, y, PK)
    s.stamp([".RR.", "RQQR", "rRR.", ".r.R", ".r..", "r..."], 6, 25, PK)
    return s


# --- standing things ---------------------------------------------------------------------------
def rigger_winch(_f=0):
    """A drum of line on two iron cheeks, taller than a rigger: crank, ratchet, the end of the line going
    straight up."""
    s = Spr(48, 48)
    far = s.poly([(16, 45), (22, 12), (26, 12), (34, 45), (29, 45), (24, 22), (20, 45)])
    part(s, far, NIGHT, tones=(1, 2), radius=2, bias=-0.1)
    s.put(s.rect(33, 0, 35, 22), INK)
    s.put(s.rect(34, 0, 34, 22), LINE[4])
    drum = s.rect(11, 15, 36, 33)                               # the drum lies on its side: turns of line
    add(s, drum)
    s.put(drum, LINE[2])
    for x in range(11, 37, 3):
        s.put(s.rect(x, 15, x, 33), LINE[1])
        s.put(s.rect(x + 1, 15, x + 1, 24) & drum, LINE[3])
    s.put(s.rect(11, 15, 36, 16), LINE[4])
    s.put(s.rect(11, 29, 36, 33), LINE[1])
    s.put(s.rect(11, 32, 36, 33), LINE[0])
    for x in range(12, 37, 3):
        s.put(s.rect(x, 29, x, 31), LINE[2])
    for x in (7, 37):                                           # flanges
        m = s.rect(x, 11, x + 3, 37)
        add(s, m)
        s.put(m, PEWTER[2])
        s.put(s.rect(x + 2, 11, x + 3, 37), PEWTER[3])
        s.put(s.rect(x, 11, x + 3, 12), PEWTER[4])
        s.put(s.rect(x, 36, x + 3, 37), PEWTER[1])
    near = s.poly([(4, 46), (9.6, 23), (13, 21), (16.4, 23), (22, 46), (17, 46), (13, 31), (9, 46)])     # near cheek
    part(s, near, NIGHT, tones=(2, 3, 4), radius=2.5)
    beam = s.rect(2, 42, 45, 46)
    add(s, beam)
    s.put(beam, NIGHT[3])
    s.put(s.rect(2, 42, 45, 42), EDGE[3])
    s.put(s.rect(2, 45, 45, 46), NIGHT[1])
    for x in (6, 24, 41):
        s.put(s.rect(x, 44, x + 1, 44), PEWTER[4])
    hub = s.ell(13, 24.5, 4.4, 4.4)
    part(s, hub, PEWTER, tones=(2, 3, 4), radius=3)
    s.put(s.rect(12, 24, 13, 25), PEWTER[0])
    crank = s.limb([(13, 24.5), (4.6, 14.6)], 1.3)
    part(s, crank & ~hub, PEWTER, tones=(3, 4), radius=1)
    s.stamp(["KKKKKK", "KRRQQK", "KrrRRK", "KKKKKK"], 0, 11, PK)  # its handle, wound with red
    pawl = s.poly([(38, 38), (44, 30), (46, 31), (42, 41), (38, 41)])
    part(s, pawl, PEWTER, tones=(2, 3), radius=1)
    return calm(s)


def lead_stack(_f=0):
    """Lead, as Edda counts it: five ingots and a ring weight, every one stamped."""
    s = Spr(32, 32)

    def ingot(x, y, mark, lit=0):
        front = s.poly([(x + 1.5, y + 3), (x + 11.5, y + 3), (x + 13, y + 9), (x, y + 9)])
        top = s.poly([(x + 3, y), (x + 12, y), (x + 12, y + 3), (x + 1, y + 3)])
        add(s, front | top, PEWTER[0])
        s.put(front, PEWTER[2])
        s.put(front & s.rect(0, y + 7, 31, y + 8), PEWTER[1])
        s.put(top, PEWTER[3 + lit])
        s.put(top & s.rect(0, y, 31, y), PEWTER[4 + (lit and x > 14)])
        s.stamp(mark, x + 5, y + 4, PK)
    for x, m in ((2, ["1.1", ".1."]), (16, ["11.", ".11"])):
        ingot(x, 21, m)
    s.put(s.rect(15, 27, 16, 30), PEWTER[0])
    ingot(2, 13, ["111", "1.1"])
    ingot(15, 13, [".1.", "111"], 1)
    ring = s.ell(12.5, 4.6, 3, 2.8) & ~s.ell(12.5, 4.8, 1.4, 1.3)
    body = s.poly([(8.6, 6), (16.4, 6), (18.4, 9), (18.4, 13), (6.6, 13), (6.6, 9)])
    part(s, ring, PEWTER, tones=(2, 4), radius=1)
    part(s, body, PEWTER, tones=(1, 2, 3, 4), radius=3)
    s.put(s.rect(7, 10, 17, 10), BLOOD[3])
    s.put(s.line((16, 11), (20, 16)) | s.line((17, 11), (22, 14)), BLOOD[3])
    seal(s, 21.5, 16.5, 1.8)
    return calm(s)


def star_jar(f=0):
    """A pickle jar with a very small star in it. It hangs in the middle of the glass, of course."""
    s = Spr(16)
    jar = s.blob([(3, 8), (4.6, 5), (11.4, 5), (13, 8), (13, 13.4), (11.6, 15), (4.4, 15), (3, 13.4)])
    s.put(R.dilate(jar) & ~jar, INK)
    s.put(jar, hx("6c6692"))                                    # pale glass, the dusk in the middle of it
    s.put(jar & s.ell(8, 10.4, 4.0, 3.8), hx("3e3862"))
    s.put(edge(jar, -1, 0), EDGE[2])
    s.put(edge(jar, 1, 0), EDGE[4])
    s.put(jar & s.rect(5, 6, 6, 6), EDGE[4])
    s.put(edge(jar, 0, 1), EDGE[1])
    s.stamp(["KKKKKKKK", "KrRRRRQK", ".KKKKKK."], 4, 1, PK)      # a wax lid
    s.put(s.rect(5, 4, 10, 4), EDGE[3])
    y = 10 + (0, 0, 1, 1)[f]
    if f == 3:
        glint(s, 8, y, False)
    else:
        glint(s, 8, y)
    return s


ROWS = {
    # name: (cell, anchor, note, {row: (frames, fps)}, draw(row, f))
    "plumb_line": ((16, 64), (8, 16), "hangs: place it in the air cell under the ceiling. The state of its hollow: slack (light), trembling "
                   "(turning), dead straight (heavy)", {"light": (6, 5), "turning": (4, 14), "heavy": (1, 1)}, plumb_line),
    "turn_chime": ((16, 32), (8, 31), "stands on the floor; rings before a hollow turns", {"idle": (1, 1), "ring": (6, 12)},
                   lambda row, f: turn_chime(None if row == "idle" else f)),
    "hung_lamp": ((16, 48), (8, 16), "hangs: place it in the air cell under the ceiling; lamp at (8, 35), light colour fbf2c4",
                  {"idle": (4, 4)}, lambda row, f: hung_lamp(f)),
    "rigger_winch": ((48, 48), (24, 47), None, {"idle": (1, 1)}, lambda row, f: rigger_winch()),
    "lead_stack": ((32, 32), (16, 31), None, {"idle": (1, 1)}, lambda row, f: lead_stack()),
    "inverted_door": ((32, 48), (16, 16), "hangs: place it in the air cell under the ceiling", {"idle": (1, 1)}, lambda row, f: inverted_door()),
    "star_jar": ((16, 16), (8, 15), "star at (8, 10), light colour fbf2c4", {"idle": (4, 4)}, lambda row, f: star_jar(f)),
    "scale_pan": ((48, 64), (24, 16), "hangs: place it in the air cell under the ceiling", {"idle": (1, 1)}, lambda row, f: scale_pan()),
    "slab_chain": ((16, 48), (8, 16), "hangs: place it in the air cell under the ceiling; repeats every 48 px downwards",
                   {"idle": (1, 1)}, lambda row, f: slab_chain()),
}


def _sheet(name):
    _, _, _, rows, draw = ROWS[name]
    return lambda: {row: [draw(row, f) for f in range(n)] for row, (n, _) in rows.items()}


PROPS = {k: _sheet(k) for k in ROWS}
EDGE_OK = {**dict.fromkeys(("plumb_line", "hung_lamp", "inverted_door", "scale_pan"), ("top",)), "slab_chain": ("top", "bottom"),
           "plumb_line": ("top", "left", "right"), "turn_chime": ("bottom", "left", "right"), "hung_lamp": ("top", "left", "right"),
           **dict.fromkeys(("lead_stack", "star_jar"), ("bottom",)), "rigger_winch": ("top", "bottom", "left", "right")}
