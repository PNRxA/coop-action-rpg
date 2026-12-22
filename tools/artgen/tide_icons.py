"""Slackwater (act 5) item, gear and relic icons (16x16), appended to `ui.ICONS` at the very end
(existing atlas cells never move). Keys match the game data: materials (`mat_*` from
`items.rs icon_hint`), `professions.json` icons, `gear_tidewrought_*`, `relic_<id>`.

The act's palette: wine and rust-coral shell, cream salt crust, verdigris ferry brass, pearl, the
green-black of the sea and the lime-gold of a drowned light."""
from __future__ import annotations

import math

import raster as R
import prof_art as P
from painter import ramp
from palette import *  # noqa: F401,F403

LIGHT = hx("e6ff80")          # a drowned light: core, mid, deep
LIGHT_M = hx("b8e04a")
LIGHT_D = hx("6c9a2c")
FOAM = hx("dff5d8")
SALT = hx("fff6de")
WINE = hx("3a1822")

LIGHT_R = ramp(hx("35501c"), LIGHT_D, LIGHT_M, LIGHT, hx("fbffe0"))
CORAL_R = ramp(WINE, hx("6e2c38"), hx("a84c4a"), hx("d07a62"), hx("f0b090"))
SALT_R = ramp(hx("7a5c50"), hx("b89c7a"), hx("dcc8a0"), hx("efe2c4"), SALT)
VERD_R = ramp(hx("16362f"), hx("2f6a5a"), hx("5aa78a"), hx("9ad4b0"), hx("e0f6d8"))
BRASS_R = ramp(hx("4a3a1e"), hx("7e6a34"), hx("b89a50"), hx("e2cc84"), SALT)
PEARL_R = ramp(hx("5c5468"), hx("9a8c9c"), hx("d4c4c8"), hx("f4e8e0"), WHITE)
STEEL_P = ramp(hx("3c4a52"), hx("70868a"), hx("aec2bc"), hx("e2eee0"), WHITE)   # pearlsteel
SEA_R = ramp(hx("0a201d"), hx("14352e"), hx("2f6e5c"), hx("6cb092"), FOAM)
INK_R = ramp(hx("0c0a16"), hx("1c1630"), hx("342a50"), hx("5c4c80"), hx("a894c8"))
LAV_R = ramp(hx("3c2c54"), hx("6a5490"), hx("9c84c0"), hx("ccb8e4"), hx("f4ecfa"))
TAR_R = ramp(hx("141c20"), hx("26343a"), hx("405258"), hx("6c8080"), hx("a8b8ac"))
ROPE_R = ramp(hx("4a3a2a"), hx("7a6244"), hx("aa8c62"), hx("d4ba8a"), hx("f2e2b8"))
FLESH_R = ramp(hx("6a3a3a"), hx("a8605a"), hx("dc9a80"), hx("f4ccac"), SALT)


def _dots(p, pts, c):
    for x, y in pts:
        p.put(p.px(x, y), c)


def _arc(p, cx, cy, rx, ry, a0, a1, r, n=14):
    """A thick arc (angles in degrees, y down)."""
    m = R.empty(16, 16)
    pts = [(cx + rx * math.cos(math.radians(a0 + (a1 - a0) * k / n)),
            cy + ry * math.sin(math.radians(a0 + (a1 - a0) * k / n))) for k in range(n + 1)]
    for a, b in zip(pts, pts[1:]):
        m |= p.cap(a, b, r)
    return m


# --- materials --------------------------------------------------------------------------------

def i_lure_filament(p):
    """A Wicklure's lure: a bent stalk with its lit bulb hanging off the end."""
    p.seg(p.ell(11.4, 10.4, 2.9, 3.3), LIGHT_R)
    p.put(p.ell(11.0, 10.0, 1.2, 1.4), hx("fbffe0"))
    p.seg(_arc(p, 7.0, 8.0, 4.6, 5.4, 175, 350, 0.75) | p.cap((2.4, 8), (3.4, 13), 0.8), VERD_R)
    p.seg(p.cap((2.5, 13.5), (4.8, 14), 1.1), CORAL_R)
    _dots(p, ((14, 14), (8, 13), (15, 6)), LIGHT_M)


def i_ballast_plate(p):
    """One plate of a Ballastback: a ribbed, salt-rimmed shell slab with an iron ring."""
    m = p.poly([(2, 11.5), (3, 5.5), (7, 2.5), (12, 3.5), (14, 8), (13, 13), (7, 14)])
    ribs = p.line((6, 4), (5, 12)) | p.line((10, 4), (10, 13))
    p.seg(m, CORAL_R, top=2, details=[(ribs, 3)])
    p.put(m & ~R.shift(m, 0, -1) | (m & ~R.shift(m, 0, -2)), SALT_R[5])
    _dots(p, ((4, 12), (8, 13), (11, 12)), SALT_R[3])
    p.seg(p.ell(8, 7.5, 2.4, 2.4) & ~p.ell(8, 7.5, 1.1, 1.1), VERD_R)


def i_sting_thread(p):
    """A Knelljelly's stinging thread, wound on a little shell bobbin."""
    p.seg(p.cap((7.5, 3), (7.5, 13), 1.2), SALT_R)
    p.seg(p.rect(4, 2, 11, 3) | p.rect(4, 13, 11, 14), SALT_R)
    coil = p.ell(7.5, 8, 4.4, 4.0)
    p.seg(coil, ramp(hx("4a3a6a"), hx("7a62a8"), hx("b09ad8"), hx("dcccf4"), WHITE),
          details=[(p.line((3, 7), (11, 5)) | p.line((3, 10), (11, 8)) | p.line((5, 12), (11, 11)), 3)])
    tail = [(11.5, 10), (13, 11.5), (12.4, 13), (14, 14.4)]
    for a, b in zip(tail, tail[1:]):
        p.put(p.line(a, b), hx("dcccf4"))
    _dots(p, ((14, 14), (13, 11)), LIGHT)


def i_ink_sac(p):
    """An Inkcuttle's ink sac: a taut dark bladder, tied off, one drip escaping."""
    p.seg(p.taper((7.5, 3), (7.5, 7), 1.0, 1.8), FLESH_R)
    sac = p.ell(7.5, 9.6, 4.9, 4.4)
    p.seg(sac, INK_R)
    p.put(p.line((5, 4), (10, 4)), ROPE_R[5])
    p.put(p.ell(5.6, 8.2, 1.0, 1.4), INK_R[6])
    p.put(p.line((8, 12), (10, 11)), INK_R[5])
    p.seg(p.ell(13.4, 13.0, 1.0, 1.4), INK_R)


def i_ferry_toll(p):
    """The coin the drowned pay with: a holed verdigris token stamped with an oar and a wave."""
    c = p.ell(8, 8, 6, 6)
    p.seg(c, VERD_R, details=[(p.ell(8, 8, 4.6, 4.6) & ~p.ell(8, 8, 3.8, 3.8), 3)])
    p.put(p.line((8, 5), (8, 9)), SALT)
    p.put(p.rect(7, 4, 8, 5), SALT)
    _dots(p, ((5, 10), (6, 9), (7, 10), (8, 10), (9, 9), (10, 10), (11, 9)), LIGHT)


def i_choir_shell(p):
    """A Brinechoir shell: a coiled cream horn, a note still humming in its mouth."""
    horn = p.taper((9, 10), (3.0, 2.6), 4.8, 0.8)
    whorls = p.line((7, 3), (3, 7)) | p.line((9, 5), (4, 10)) | p.line((5, 2), (2, 5))
    p.seg(horn, SALT_R, top=2, details=[(whorls, 3)])
    p.put(p.ell(10.2, 11.0, 3.0, 2.4, -0.7) & horn, CORAL_R[4])
    p.put(p.ell(10.4, 11.2, 2.1, 1.6, -0.7) & horn, WINE)
    p.put(p.ell(10.4, 11.2, 1.0, 0.9), LIGHT)
    p.put(p.line((13, 2), (13, 6)) | p.px(14, 3) | p.px(15, 4) | p.rect(11, 6, 12, 7), LIGHT_M)


def i_falselight_lens(p):
    """The Falselight's great lens in its brass ring, cracked across and still throwing light."""
    for a in range(8):
        c, q = math.cos(a * math.pi / 4 + 0.39), math.sin(a * math.pi / 4 + 0.39)
        p.put(p.px(8 + 7.5 * c, 7.6 + 7.4 * q), LIGHT_M)
    p.seg(p.ell(8, 7.6, 5.9, 5.9), BRASS_R)
    p.put(p.ell(8, 7.6, 4.5, 4.5), LIGHT_D)
    p.put(p.ell(8, 7.6, 3.8, 3.8), LIGHT_M)
    p.put(p.ell(7.6, 7.0, 2.7, 2.7), LIGHT)
    p.put(p.ell(6.8, 6.2, 1.3, 1.3), WHITE)
    p.put(p.line((11, 4), (9, 7)) | p.line((9, 7), (10, 9)) | p.line((10, 9), (8, 11)), hx("35501c"))
    p.seg(p.rect(4, 13, 11, 14), SALT_R)


# --- professions ------------------------------------------------------------------------------

def i_pearlstone(p):
    chunk = p.poly([(1.6, 12.8), (2.6, 6.5), (6.4, 2.6), (12.6, 3.6), (14.6, 10.6), (10, 14.4)])
    p.seg(chunk, CORAL_R)
    for x, y, r in ((6, 7.4, 2.4), (11.2, 7.4, 1.7), (8.8, 11.8, 1.8)):
        p.put(p.ell(x + 0.4, y + 0.6, r + 0.5, r + 0.4) & chunk, WINE)
        m = p.ell(x, y, r, r)
        p.put(m, PEARL_R[5])
        p.put(m & ~R.shift(m, 0, -1), PEARL_R[4])
        p.put(p.px(x - 0.8, y - 0.8), WHITE)
    _dots(p, ((3, 11), (4, 11), (9, 4), (10, 4)), SALT_R[5])


def i_saltlavender(p):
    """Three flower spikes crusted with salt, tied at the foot."""
    stems = p.line((5, 8), (7, 14)) | p.line((10, 8), (8, 14)) | p.line((7, 7), (7, 14))
    p.put(R.dilate(stems), INK)
    for a, b in (((4.8, 9.2), (2.8, 4.0)), ((10.6, 9.2), (12.8, 4.2)), ((7.6, 8.4), (7.6, 1.8))):
        m = p.taper(a, b, 1.8, 1.0)
        p.seg(m, LAV_R)
        for k in (0.1, 0.5, 0.9):
            x, y = a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k
            p.put(p.px(x, y), LAV_R[6])
            p.put(p.px(x + 1, y + 1) & m, LAV_R[3])
    p.put(stems, VERD_R[4])
    p.put(p.rect(6, 11, 8, 12), ROPE_R[5])
    _dots(p, ((2, 3), (7, 1), (13, 3), (9, 5)), SALT)


def i_lampsole(p):
    """A flat fish the colour of the sea floor with a lamp on its back."""
    body = p.ell(7, 9.6, 5.6, 3.6) | p.poly([(11, 9.5), (15.5, 6.5), (15.5, 12.8)])
    fins = p.ell(7, 9.6, 6.2, 4.6) & p.rect(3, 0, 11, 15)
    p.seg(fins, SALT_R)
    p.seg(body, FLESH_R, outline=False, details=[(p.line((4, 10), (11, 10)), 3)])
    p.put(p.px(2, 8) | p.px(4, 7), INK)
    p.put(p.line((7, 5), (6, 3)), VERD_R[3])
    p.seg(p.ell(6, 2.6, 1.7, 1.6), LIGHT_R)
    _dots(p, ((8, 8), (10, 11), (6, 11)), LIGHT_M)


def i_moonfin(p):
    """A drowned moonfin: a dark deep-bodied fish with one great crescent of pale fin."""
    fin = p.ell(8.0, 7.0, 5.4, 5.6) & ~p.ell(9.6, 9.2, 5.2, 5.4)
    p.seg(fin | p.cap((8, 3), (12, 4), 0.8), PEARL_R)
    body = p.ell(6.4, 9.6, 5.0, 3.4) | p.poly([(10.5, 9.6), (15, 6), (13.6, 9.6), (15, 13.4)])
    p.seg(body, SEA_R, details=[(p.line((4, 12), (9, 12)), 5)])
    p.put(p.rect(3, 8, 4, 9), LIGHT)
    p.put(p.px(4, 9), INK)
    _dots(p, ((7, 9), (9, 10), (11, 9)), PEARL_R[5])


def i_ferry_brass(p):
    """Scrap brass off a ferry: a rowlock and a cleat, gone green."""
    p.seg(_arc(p, 6, 5.5, 3.2, 3.6, 20, 160, 1.1) | p.cap((6, 9), (6, 13.5), 1.1), VERD_R)
    p.seg(p.rect(3, 13, 9, 14), BRASS_R)
    p.seg(p.cap((9.5, 8), (14, 5), 1.1) | p.cap((11.8, 6.5), (12.6, 10), 0.9), BRASS_R)
    _dots(p, ((3, 5), (13, 5), (6, 11)), SALT)


def i_chowder(p):
    P.bowl(ramp(hx("8a7a58"), hx("c8b488"), hx("ecdcb0"), hx("fbf2d4"), WHITE), LIGHT_D)(p)
    p.seg(p.poly([(9, 9), (12.6, 5.6), (13, 9)]), FLESH_R)       # a tail poking out
    p.put(p.px(4, 9) | p.px(5, 10), hx("e08a5a"))


def i_supper(p):
    """Moonfin Supper: the crescent fish on a shell plate with a slice of something sour."""
    p.seg(p.ell(8, 11.4, 7, 3), SALT_R, details=[(p.ell(8, 11.4, 5, 1.6), 5)])
    p.seg(p.ell(8, 6.8, 3.6, 3.2) & ~p.ell(9.4, 8.6, 3.4, 3.2), PEARL_R)
    p.seg(p.ell(7, 9.4, 4.4, 2.2) | p.poly([(10.4, 9.4), (14, 6.6), (13.6, 11.4)]), SEA_R)
    p.put(p.px(4, 8), LIGHT)
    p.put(p.rect(10, 12, 11, 12) | p.px(3, 12), LIGHT_M)
    _dots(p, ((4, 3), (5, 2), (11, 2), (10, 3)), MIST)


def i_feast(p):
    """Ferryfolk's Table: a black pot of shells and a loaf, a drowned light for a candle."""
    p.seg(p.ell(6.4, 10.4, 5.4, 4.0) & p.rect(0, 8, 15, 15), TAR_R)
    p.seg(p.ell(6.4, 8.2, 5.0, 1.8), ramp(hx("6e2c38"), hx("a84c4a"), hx("d07a62"), hx("f0b090"), SALT), outline=False)
    for x in (3.4, 6.6, 9.2):
        p.seg(p.ell(x, 7.2, 1.4, 1.2), SALT_R)
    p.seg(p.rect(12, 9, 13, 13), SALT_R)
    p.put(p.ell(12.9, 6.8, 1.3, 1.9), LIGHT)
    p.put(p.px(12, 7), WHITE)
    p.put(p.line((11, 14), (15, 14)), VERD_R[4])


def i_cordial(p):
    """Slackwater Cordial: a squat flask, black-green at the bottom and lit at the top."""
    body = p.ell(7.5, 10, 5.2, 4.2)
    p.seg(body | p.rect(6, 3, 8, 7), P.GLASS_R)
    inner = R.erode(body)
    p.put(inner & p.rect(0, 8, 15, 15), SEA_R[4])
    p.put(inner & p.rect(0, 11, 15, 15), SEA_R[3])
    p.put(inner & p.rect(0, 8, 15, 8), FOAM)
    p.put(p.ell(8, 10.6, 1.6, 1.6), LIGHT_M)
    p.put(p.px(8, 10) | p.px(7, 10), hx("fbffe0"))
    p.put(p.rect(5, 1, 9, 2), CORAL_R[4])
    p.put(p.px(4, 9), WHITE)


def i_brine_bomb(p):
    """A net-float bomb: a glass ball of angry brine in a knotted net, fuse lit lime."""
    p.seg(p.ell(7.5, 9.3, 5.1, 5.1), SEA_R)
    net = R.empty(16, 16)
    for k in range(-2, 4):
        net |= p.line((k * 5 - 1, 4), (k * 5 + 9, 14)) | p.line((k * 5 + 9, 4), (k * 5 - 1, 14))
    p.put(net & p.ell(7.5, 9.3, 5.1, 5.1), ROPE_R[4])
    p.put(p.px(5, 6) | p.px(4, 7), WHITE)
    p.seg(p.rect(6, 2, 8, 4), VERD_R)
    p.put(p.line((8, 1), (11, 1)), ROPE_R[5])
    _dots(p, ((12, 0), (12, 2), (13, 1), (12, 1)), LIGHT)


# --- Tidewrought gear (forge tier 5): pearlsteel edges, verdigris ferry brass, coral, rope ------

def _shine(p, a, b):
    return [(p.line(a, b), 6)]


def _barnacle(p, x, y):
    p.put(p.ell(x, y, 1.0, 1.0), SALT_R[5])
    p.put(p.px(x, y), WINE)


def g_shortblade(p):
    """A cutlass-short blade with a cupped shell guard."""
    p.seg(p.taper((6.5, 9.5), (13, 2.5), 1.7, 0.8), STEEL_P, details=_shine(p, (7, 8), (12, 3)))
    p.seg(p.ell(5.4, 10.4, 2.6, 2.2, -0.8), CORAL_R)
    p.put(p.px(5, 10) | p.px(6, 11) | p.px(4, 9), SALT)
    p.seg(p.cap((2.5, 13.5), (4, 12), 0.9), ROPE_R)
    p.put(p.px(10, 7) | p.px(8, 9), LIGHT)


def g_longblade(p):
    """A long wave-edged blade, a light set in the crossbar."""
    p.seg(p.taper((5, 11), (14, 1.5), 1.6, 0.7), STEEL_P, details=_shine(p, (6, 10), (13, 2)))
    _dots(p, ((9, 8), (11, 6), (13, 4)), STEEL_P[3])
    p.seg(p.cap((2, 8), (8, 14), 0.9), VERD_R)
    p.seg(p.cap((2, 14), (4, 12), 0.8), ROPE_R)
    p.seg(p.ell(5, 11, 1.5, 1.5), LIGHT_R)


def g_maul(p):
    """A mooring-stone maul: a pearlsteel-banded lump of coral rock."""
    p.seg(p.cap((2, 14), (9.5, 6.5), 0.9), ROPE_R)
    head = p.poly([(7, 1), (15, 8.5), (11.5, 12), (3.5, 4.5)])
    p.seg(head, CORAL_R)
    p.put(p.poly([(9.4, 3.2), (12.2, 6), (8.4, 9.4), (5.8, 6.8)]) & head, STEEL_P[4])
    p.put(p.line((9, 4), (12, 6)), STEEL_P[6])
    p.put(p.line((6, 7), (8, 9)), STEEL_P[3])
    _barnacle(p, 12.5, 9.5)
    _barnacle(p, 6.0, 3.6)


def g_pike(p):
    """A boat-hook pike: spear point with a brass back-hook."""
    p.seg(p.cap((1.5, 14.5), (9.5, 6.5), 0.8), ROPE_R)
    p.seg(_arc(p, 12.4, 9.0, 2.2, 2.4, 160, 330, 0.8), VERD_R)
    p.seg(p.poly([(8, 6.5), (14.8, 1), (10.5, 9)]), STEEL_P)
    p.put(p.line((10, 6), (13, 3)), WHITE)
    p.seg(p.ell(8.4, 7.8, 1.3, 1.3), LIGHT_R)


def g_dagger(p):
    """An oyster knife, stout and leaf-shaped."""
    blade = p.poly([(6.5, 8), (9.5, 3.4), (14, 2), (12.6, 6.5), (8.2, 9.8)])
    p.seg(blade, STEEL_P, details=_shine(p, (8, 8), (12, 4)))
    p.seg(p.cap((4.6, 8.4), (7.8, 11.6), 0.9), VERD_R)
    p.seg(p.taper((5, 11), (2.6, 13.4), 1.1, 1.4), CORAL_R)
    p.put(p.px(2, 13), SALT)


def g_hatchet(p):
    """A wrecker's axe with a barbed beard."""
    p.seg(p.cap((3, 14), (10, 3), 0.9), ROPE_R)
    blade = p.poly([(7.6, 2), (13, 1), (15, 5.5), (14, 11), (11.4, 8), (9.4, 8.4)])
    p.seg(blade, STEEL_P, details=[(p.line((14, 4), (13, 9)), 6)])
    p.seg(p.ell(9.2, 4.6, 1.6, 1.6), VERD_R)
    p.put(p.px(9, 4), LIGHT)


def g_staff(p):
    """A ferry pole with its lamp: a caged drowned light on a crook."""
    p.seg(p.cap((3, 15), (5, 4), 0.8), ROPE_R)
    p.seg(p.rect(9, 7, 13, 12), VERD_R)
    p.seg(_arc(p, 8.2, 4.4, 3.2, 2.8, 180, 360, 0.8) | p.cap((11.4, 4), (11.4, 6), 0.6), VERD_R)
    p.put(p.rect(10, 8, 12, 11), LIGHT)
    p.put(p.rect(11, 9, 11, 10), hx("fbffe0"))
    _barnacle(p, 4.4, 10.0)


def g_scythe(p):
    """An anchor's fluke ground to an edge."""
    p.seg(p.cap((3.4, 15), (6.4, 3), 0.9), ROPE_R)
    blade = p.ell(8.2, 7.6, 6.8, 6.2) & ~p.ell(7.2, 9.2, 6.0, 5.8) & p.rect(6, 0, 16, 12)
    p.seg(blade | p.poly([(11.8, 7), (15.6, 6.4), (14, 12)]), STEEL_P)
    p.put(p.line((8, 1), (12, 3)), WHITE)
    p.seg(p.ell(6.4, 2.8, 2.0, 2.0) & ~p.ell(6.4, 2.8, 0.7, 0.7), VERD_R)


def g_hood(p):
    """A shell-plated hood, salt at the brow, a light inside."""
    hood = p.ell(8, 8, 6.2, 6.4) & p.rect(0, 1, 16, 14)
    ribs = p.line((8, 1), (8, 5)) | p.line((4, 3), (5, 6)) | p.line((12, 3), (11, 6))
    p.seg(hood, CORAL_R, details=[(ribs, 3)])
    p.put(p.ell(8, 9.6, 3.8, 4.0) & hood, WINE)
    rim = p.ell(8, 9.4, 4.6, 4.8) & ~p.ell(8, 9.8, 3.6, 4.2) & hood & p.rect(0, 4, 16, 12)
    p.put(rim, SALT_R[5])
    _dots(p, ((6, 9), (10, 9)), LIGHT)
    p.put(p.rect(4, 13, 11, 13), VERD_R[4])


def g_coat(p):
    """A tarred coat with coral shoulder shells and brass toggles."""
    body = p.poly([(4, 2), (12, 2), (14.4, 7), (12.4, 8.4), (13, 14.6), (3, 14.6), (3.6, 8.4), (1.6, 7)])
    p.seg(body, TAR_R, details=[(p.line((8, 4), (8, 14)), 2), (p.rect(3, 13, 13, 14), 5)])
    for x in (3.4, 12.6):
        p.seg(p.ell(x, 4.4, 2.6, 2.0), CORAL_R)
        p.put(p.px(x, 3) | p.px(x + 1, 5), SALT)
    for y in (6, 9, 12):
        p.put(p.rect(7, y, 9, y), VERD_R[5])
    p.seg(p.poly([(5, 1.4), (11, 1.4), (8, 5)]), SALT_R)


def g_leggings(p):
    legs = p.poly([(4, 1.6), (12, 1.6), (13.2, 11), (9, 11), (8, 6), (7, 11), (2.8, 11)])
    p.seg(legs, TAR_R, bottom=0)
    p.put(p.rect(4, 2, 11, 2), VERD_R[5])
    for x in (5.0, 11.0):
        p.seg(p.ell(x, 7.0, 1.9, 1.8), CORAL_R)
        p.put(p.px(x, 6), SALT)
    p.seg(p.rect(3, 11, 6, 14) | p.rect(9, 11, 12, 14), SALT_R, details=[(p.rect(0, 13, 15, 13), 3)])


def g_cloak(p):
    """A net-weighted cloak: sea cloth fading to foam, glass floats at the hem."""
    m = p.poly([(5, 1.6), (11, 1.6), (14.4, 13), (12, 12), (10, 14), (8, 12.2), (6, 14), (4, 12), (1.6, 13)])
    net = R.empty(16, 16)
    for k in range(-1, 5):
        net |= p.line((k * 6 - 4, 3), (k * 6 + 6, 13)) | p.line((k * 6 + 6, 3), (k * 6 - 4, 13))
    p.seg(m, SEA_R, details=[(net, 5)])
    p.put(m & ~R.shift(m, 0, -1), FOAM)
    p.seg(p.rect(4, 1, 11, 2), VERD_R)
    for x in (2.6, 8, 13.4):
        p.seg(p.ell(x, 13.8, 1.1, 1.1), LIGHT_R)


# --- relics -------------------------------------------------------------------------------------

def r_tide_gauge(p):
    """A brass gauge with a needle that always knows how high the water is."""
    p.seg(p.rect(5, 0, 10, 2), VERD_R)
    p.seg(p.ell(7.5, 8.6, 6.2, 6.2), BRASS_R)
    face = p.ell(7.5, 8.6, 4.6, 4.6)
    p.put(face, SALT)
    p.put(face & p.rect(0, 10, 15, 15), SEA_R[4])
    _dots(p, ((4, 10), (6, 10), (8, 10), (10, 10)), FOAM)
    p.put(p.line((7, 9), (10, 6)), CORAL_R[4])
    p.put(p.px(7, 9) | p.px(7, 5) | p.px(4, 8) | p.px(11, 8), INK)


def r_drowned_wick(p):
    """A candle stub that burns under water."""
    p.seg(p.rect(5, 9, 10, 14), SALT_R, details=[(p.line((6, 10), (6, 12)), 3)])
    p.put(p.px(4, 11) | p.px(11, 12) | p.px(11, 13), SALT_R[5])
    flame = p.poly([(5, 7), (7.5, 0.5), (10.4, 6.6)]) | p.ell(7.6, 6.2, 2.7, 2.2)
    p.seg(flame, LIGHT_R)
    p.put(p.ell(7.6, 6.4, 1.2, 1.6), hx("fbffe0"))
    p.put(p.px(7, 8), INK)
    for x, y in ((2, 7), (13, 4), (12, 9)):
        p.put(p.ell(x, y, 1.1, 1.1), SEA_R[5])
        p.put(p.px(x, y), FOAM)


def r_barnacle_heart(p):
    """A coral heart that grew a coat of barnacles; one is open and lit."""
    heart = p.ell(4.8, 5.4, 3.7, 3.6) | p.ell(10.8, 5.4, 3.7, 3.6) | p.poly([(1.3, 6.6), (14.4, 6.6), (7.8, 14.8)])
    p.seg(heart, CORAL_R, top=2)
    for x, y in ((4, 8), (12, 4), (8, 12)):
        m = p.ell(x + 0.5, y + 0.5, 1.5, 1.5)
        p.put(m & heart, SALT_R[5])
        p.put(p.px(x, y + 1) | p.px(x + 1, y + 1), SALT_R[3])
        p.put(p.px(x, y), WINE)
    p.put(p.ell(8.4, 7.4, 2.7, 2.5), WINE)
    p.put(p.ell(8.4, 7.0, 2.2, 2.0), SALT_R[5])
    p.put(p.ell(8.4, 7.0, 1.2, 1.2), LIGHT_M)
    p.put(p.px(8, 6), hx("fbffe0"))


def r_ferrymans_coin(p):
    """The ferryman's own coin: a gold crescent-cut piece with a skiff on it."""
    c = p.ell(8, 8, 6.4, 6.4)
    p.seg(c, BRASS_R, top=2)
    p.put(p.ell(8, 8, 4.8, 4.8), BRASS_R[3])
    p.put(p.poly([(4, 8), (12, 8), (10, 11), (6, 11)]), SALT)
    p.put(p.line((8, 4), (8, 8)), SALT)
    p.put(p.rect(9, 4, 10, 5), LIGHT)
    p.put(p.line((5, 12), (10, 12)), SEA_R[4])
    p.put(p.px(4, 4), WHITE)


def r_choir_pearl(p):
    """A pearl in an open shell, singing."""
    lower = p.ell(8, 11.6, 6.6, 3.0)
    upper = p.ell(8, 5.4, 6.4, 4.4) & p.rect(0, 0, 15, 7)
    ribs = R.empty(16, 16)
    for x in (3, 6, 9, 12):
        ribs |= p.line((8, 8), (x, 1))
    p.seg(upper, CORAL_R, details=[(ribs, 5)])
    p.seg(lower, SALT_R)
    p.put(p.ell(8, 10.6, 5.0, 1.6), CORAL_R[3])
    p.seg(p.ell(8, 9.0, 2.8, 2.8), PEARL_R)
    p.put(p.ell(7.2, 8.2, 1.0, 1.0), WHITE)
    _dots(p, ((1, 3), (0, 5), (14, 3), (15, 5)), LIGHT)


def r_falselight_shard(p):
    """A splinter of the false beam: lens glass, lime inside, one salt-crusted end."""
    sh = p.poly([(4, 14.5), (2.6, 9.5), (9.5, 0.8), (13, 4), (9.5, 12.5)])
    p.seg(sh, LIGHT_R, details=[(p.line((9, 2), (6, 12)), 6), (p.poly([(10, 2), (13, 4), (9.5, 12)]), 3)])
    p.put(p.line((5, 9), (9, 3)), hx("fbffe0"))
    p.put(p.poly([(4, 14.5), (2.8, 10), (6, 11.4), (8.6, 13)]) & sh, SALT_R[5])
    _dots(p, ((4, 13), (6, 13)), SALT_R[3])
    _dots(p, ((14, 9), (13, 11), (1, 5), (3, 3)), LIGHT_M)


ICONS = [
    ("mat_lure_filament", "Lure Filament", i_lure_filament),
    ("mat_ballast_plate", "Ballast Plate", i_ballast_plate),
    ("mat_sting_thread", "Sting Thread", i_sting_thread),
    ("mat_ink_sac", "Ink Sac", i_ink_sac),
    ("mat_ferry_toll", "Ferry Toll", i_ferry_toll),
    ("mat_choir_shell", "Choir Shell", i_choir_shell),
    ("mat_falselight_lens", "Falselight Lens", i_falselight_lens),
    ("ore_pearlstone", "Pearlstone", i_pearlstone),
    ("herb_saltlavender", "Saltlavender", i_saltlavender),
    ("fish_lampsole", "Lampsole", i_lampsole),
    ("fish_moonfin", "Drowned Moonfin", i_moonfin),
    ("mat_ferry_brass", "Ferry Brass", i_ferry_brass),
    ("bar_pearlsteel", "Pearlsteel Bar", P.bar(STEEL_P)),
    ("meal_lampsole_chowder", "Lampsole Chowder", i_chowder),
    ("meal_moonfin_supper", "Moonfin Supper", i_supper),
    ("feast_ferryfolk", "Ferryfolk's Table", i_feast),
    ("tonic_slackwater", "Slackwater Cordial", i_cordial),
    ("bomb_brine", "Brine Bomb", i_brine_bomb),
    ("gear_tidewrought_shortblade", "Tidewrought Shortblade", g_shortblade),
    ("gear_tidewrought_longblade", "Tidewrought Longblade", g_longblade),
    ("gear_tidewrought_maul", "Tidewrought Maul", g_maul),
    ("gear_tidewrought_pike", "Tidewrought Pike", g_pike),
    ("gear_tidewrought_dagger", "Tidewrought Dagger", g_dagger),
    ("gear_tidewrought_hatchet", "Tidewrought Hatchet", g_hatchet),
    ("gear_tidewrought_staff", "Tidewrought Staff", g_staff),
    ("gear_tidewrought_scythe", "Tidewrought Scythe", g_scythe),
    ("gear_tidewrought_hood", "Tidewrought Hood", g_hood),
    ("gear_tidewrought_coat", "Tidewrought Coat", g_coat),
    ("gear_tidewrought_leggings", "Tidewrought Leggings", g_leggings),
    ("gear_tidewrought_cloak", "Tidewrought Cloak", g_cloak),
    ("relic_tide_gauge", "Tide Gauge", r_tide_gauge),
    ("relic_drowned_wick", "Drowned Wick", r_drowned_wick),
    ("relic_barnacle_heart", "Barnacle Heart", r_barnacle_heart),
    ("relic_ferrymans_coin", "Ferryman's Coin", r_ferrymans_coin),
    ("relic_choir_pearl", "Choir Pearl", r_choir_pearl),
    ("relic_falselight_shard", "Falselight Shard", r_falselight_shard),
]
