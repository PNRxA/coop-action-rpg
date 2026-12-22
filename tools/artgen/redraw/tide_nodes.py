"""The Slackwater's four resource nodes: drawings only. `resource_nodes.py` lays them into its sheets
(after `spent`, so no older row moves) and owns the shared helpers; the ramps are the tide tiles' own.
"""
from __future__ import annotations

import artkit as kit
from artkit import INK, Spr, ramp
from .tide_tiles import BRASS, CORAL, KELP, LAV, LIGHT, SALT, TAR

from .resource_nodes import JOINTS, LATE, SWAY, basin, done, edge, glint, leaf, piece, rim, rock, soil, tidy

R = kit.R
NACRE = ramp("4a3358", "8d7298", "c4aebf", "ecdcd6", "fff6ea", "ffffff")
BLACK = ramp("060d14", "0b1a20", "12292e", "1f4444", "3c6e66", "9cc8b0")
CRUSTED = [CORAL[0], CORAL[1], CORAL[2], SALT[2], SALT[4], SALT[5]]      # coral with a lip of salt


def pearl(s, x, y, r):
    """A pearl in its socket: a dark hollow, a round body lit from the upper right, a white spot."""
    s.put(s.ell(x - 0.3, y + 0.5, r + 1.4, r + 1.3) & s.alpha, CORAL[0])
    m = s.ell(x, y, r, r)
    s.put(m, NACRE[2])
    s.put(m & s.ell(x + r * 0.35, y - r * 0.35, r * 0.95, r * 0.95), NACRE[3])
    s.put(m & s.ell(x + r * 0.4, y - r * 0.4, r * 0.5, r * 0.5), NACRE[5])
    s.put(edge(m, 0, 1), NACRE[1])


def pearlstone(f):
    """A craggy red reef split by one slanting pocket, five pearls seated in it like ore; staghorn coral
    on both shoulders, so nobody takes the pearls for eyes."""
    s = Spr(32)
    for pts, w, t in (([(7, 18), (5, 11), (3, 8)], 1.4, 2), ([(8, 18), (8, 10), (10, 5)], 1.6, 3),
                      ([(26, 20), (28, 13), (29, 9)], 1.4, 2), ([(20, 16), (18, 9), (16, 5)], 1.4, 2),
                      ([(23, 18), (23, 11), (22, 7), (23, 2.5)], 1.9, 3), ([(23, 12), (26, 8), (27, 4)], 1.4, 3)):
        m = s.limb(pts, w, 0.9)
        s.put(R.dilate(m) & ~m & s.alpha, CORAL[0])
        s.put(m, CORAL[t])
        s.put(edge(m, 1, 0), CORAL[t + 1])
        s.put(edge(m, -1, 0), CORAL[t - 1])
        s.put(m & s.rect(0, 0, 31, int(pts[-1][1])), CORAL[t + 1])
    body = rock(s, [(2, 31), (1.6, 24), (4, 17), (9, 15), (12, 12), (18, 12), (21, 16), (27, 17), (29, 22), (30, 31)], CORAL, 2, [
        ([(0, 32), (0, 15), (4, 16), (5, 24), (4, 32)], 1),
        ([(4, 17), (9, 14), (12, 11), (18, 11), (21, 16), (14, 16), (8, 20)], 3),
        ([(21, 15), (28, 16), (31, 24), (26, 21)], 3)])
    s.put(s.poly([(9, 32), (14, 29), (31, 26), (31, 32)]) & body, CORAL[1])
    pocket = s.poly([(4, 27), (7, 21.6), (13, 16.6), (20, 15.6), (26, 19), (26.6, 23.6), (20, 27), (12, 29.6), (6, 29.6)])
    s.put(pocket, CORAL[0])
    s.put(R.shift(pocket, 0, 1) & ~pocket & s.alpha, CORAL[3])      # its lower lip catches the light
    for x, y, r in ((22.8, 21, 2.3), (18, 24.2, 1.9), (15.8, 19.8, 3.1), (12.6, 25.8, 2.2), (8.2, 25, 2.6)):
        pearl(s, x, y, r)
    glint(s, [(9, 24), (17, 18), (24, 20)], f, NACRE[5], NACRE[5])
    return done(s)


SAGE = ramp("20273a", "3c4a50", "667468", "949f82", "c6c9a6", "eeeace")     # leaves grey with salt
SPRAY = ["..cc..",
         "..cd..",
         ".bbcd.",
         ".bccd.",
         "abbcdd",
         "abbccd",
         ".abcc.",
         "aabccd",
         ".abbc.",
         "..bb.."]
SPRAY_S = [".cc.",
           ".cd.",
           "bbcd",
           "bbcd",
           "abcc",
           ".bb."]


def saltlavender(f):
    """A cushion of narrow salt-grey leaves on crusted ground, three full sprays of lavender over it."""
    s = Spr(24)
    a, b = SWAY[f], LATE[f]
    soil(s, 3, 20)
    key = {"a": LAV[1], "b": LAV[2], "c": LAV[3], "d": LAV[4]}
    dark = {"a": LAV[1], "b": LAV[1], "c": LAV[2], "d": LAV[3]}
    for foot, tip, art, k in (((9, 19), (4 + b, 12), SPRAY_S, dark), ((14, 19), (17 + b, 14), SPRAY, key),
                              ((11, 18), (10 + a, 11), SPRAY, key)):
        s.put(s.line(foot, (foot[0], 16), tip) | s.line((foot[0] + 1, foot[1]), (foot[0] + 1, 16), tip), SAGE[2])
        s.stamp(art, tip[0] - len(art[0]) // 2 + 1, tip[1] - len(art) + 1, k)
    for foot, tip, w, t in (((10, 22.6), (6.6, 14.6), 2.0, (1, 2, 3)), ((14, 22.6), (17, 14.6), 2.0, (1, 2, 3)),
                            ((9, 22.6), (1.8, 17.6), 2.2, (2, 3, 4)), ((15, 22.6), (21.4, 17.6), 2.2, (2, 3, 4)),
                            ((12, 23), (11.8, 15.4), 2.6, (2, 3, 4))):
        leaf(s, foot, tip, w, SAGE, t)
    for x, w in ((2, 5), (16, 5)):
        s.put(s.rect(x, 22, x + w, 23), SALT[2])
        s.put(s.rect(x + 1, 22, x + w, 22), SALT[4])
    tidy(s)
    return done(s)


def black(f):
    """Still black water in a salt-rimmed coral basin; a drowned light lies on the bottom and breathes,
    a moonfin's pale back slides past it."""
    s = Spr(48, 16)
    w = basin(s, CRUSTED, BLACK, f, (0, 1, 3))
    grow = (0, 1, 2, 1)[f]
    s.put(s.ell(31, 8.6, 9 + grow, 3.4) & w, BLACK[3])
    s.put(s.ell(31, 8.6, 5.6 + grow, 2.6) & w, LIGHT[1])
    s.put(s.ell(31, 8.6, 3.4, 1.9) & w, LIGHT[3])
    s.put(s.rect(30, 7, 32, 8), LIGHT[5] if grow else LIGHT[4])
    x = 9 + f * 2
    s.stamp(["dd..cccc..", ".ddccccccb", "dd..bbbbb."], x - 1, 6, {"b": BLACK[3], "c": NACRE[1], "d": NACRE[2]}, clip=w)
    rim(s, CRUSTED, JOINTS)
    s.stamp(["eeeeee", "ee.ee."], 8, 12, {"e": SALT[3]})
    s.stamp(["eeee", ".ee."], 31, 13, {"e": SALT[3]})
    for bx, art in ((2, [".hhh.", "gkkh.", "gkkhh", "ggggg", "ffgg."]), (41, [".hhh", "gkkh", "gkkh", "gggg", ".ffg"])):
        s.stamp(art, bx, 7, {"f": SALT[1], "g": SALT[2], "h": SALT[4], "k": INK})
    return done(s)


def hull(f):
    """The stove-in bow of a ferry, prow up: tarred strakes, bare ribs, a brass stem and maker's plate."""
    s = Spr(32, 24)
    for x, top in ((4, 9), (9, 6), (14, 4)):
        piece(s, s.limb([(x + 2, 20), (x + 1, 13), (x - 1, top)], 1.5, 1.0), TAR, (1, 2, 3), sep=INK)
    bow = s.poly([(2, 13), (9, 13), (16, 11.6), (21, 8.6), (24, 5), (25.4, 1.6), (29, 1.6), (30, 6), (29.4, 13), (27, 19), (23, 24), (3, 24)])
    s.put(R.dilate(bow) & ~bow & s.alpha, INK)
    s.put(bow, TAR[2])
    # strakes: the upper ones are lit, each parted from the next by one dark seam that rises to the prow
    seam1 = [(1, 17), (12, 16.4), (20, 13), (25, 8), (27, 4)]
    seam2 = [(2, 21.4), (13, 21), (21, 18), (26, 13), (29, 6)]
    s.put(bow & s.poly([(2, 10), (12, 10), (24, 0), (28, 1), (27, 4), (25, 8), (20, 13), (12, 16.4), (1, 17)]), TAR[3])
    s.put(edge(bow, 0, -1), TAR[4])
    s.put(bow & s.poly(seam2 + [(31, 25), (2, 25)]), TAR[1])
    for pts in (seam1, seam2):
        q = [(int(x), int(y)) for x, y in kit.spline(pts, closed=False, steps=5)]
        s.put(s.line(*q) & bow, TAR[0])
    hole = s.poly([(3, 18), (5, 16), (7, 17), (9, 15.6), (10, 18), (12, 19), (10, 21), (8, 20.6), (6, 22), (5, 20)]) & bow
    s.put(hole, INK)
    s.put(s.rect(7, 17, 8, 21) & hole, TAR[2])              # a frame behind the tear
    s.put(R.shift(hole, 0, 1) & ~hole & bow, TAR[4])
    stem = bow & ~R.shift(R.shift(bow, -1, 0), -1, 0) & s.rect(0, 0, 31, 14) | bow & s.rect(24, 0, 31, 3)
    s.put(R.dilate(stem) & ~stem & bow, TAR[0])
    s.put(stem, BRASS[2])
    s.put(edge(stem, 1, 0) | edge(stem, 0, -1), BRASS[3])
    plate = s.rect(14, 16, 20, 20)
    s.put(R.dilate(plate), INK)
    s.put(plate, BRASS[2])
    s.put(s.rect(14, 16, 20, 16) | s.rect(20, 16, 20, 19), BRASS[4])
    s.put(s.rect(16, 18, 18, 18), BRASS[0])
    s.put(s.rect(15 + 4 * f, 16, 15 + 4 * f, 17), BRASS[5])
    s.stamp(["..hh....", "hhgghhh.", "gfgggfgg"], 2, 21, {"f": SALT[1], "g": SALT[2], "h": SALT[4]})
    s.stamp(["c.d", "bcc", ".bc", ".b."], 21, 19, {"b": KELP[2], "c": KELP[3], "d": KELP[4]})
    tidy(s)
    return done(s)
