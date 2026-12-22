"""The doll's body (dyed by the skin tone). It defines the silhouette every garment fits on."""
from __future__ import annotations

from redraw import doll_kit as D
from redraw.doll_kit import Art, SECONDARY, edge, trail

HEAD = Art("""
..3444444..
.344444444.
33444455555
33444555555
34445555555
33344555555
34344555555
.3344555554
..34445554.
....33444..
""", 5, 4)


def draw_body(sk, cv):
    for front, slot in ((False, 0), (True, 2)):
        m = D.leg_mask(sk, front)
        cv.part(m, slot, 4 if front else 3, [(edge(m, -1, 0), 3 if front else 2)], soft=1)
        if not front:
            m = D.arm_mask(sk, False)
            cv.part(m, 1, 3, [(edge(m, 0, 1), 2)], soft=1)
    F = D.torso_frame(sk)
    neck = D.cap(sk.neck, F.p(0, -9.0), 1.5)
    m = D.torso_mask(sk) | neck
    cv.part(m, 3, 4, [(edge(m, -1, 0), 3), (F.poly([(0.6, -6.8), (3.8, -6.8), (3.4, -4.2), (0.8, -4.0)]), 5),
                      (F.line((0.6, -2.2), (0.8, -1.2)), 3)])
    D.draw(cv, HEAD, D.head_frame(sk), 4, inner=m)
    m = D.arm_mask(sk, True)
    hd = D.hand(sk.hand_f)
    cv.part(m, 5, 4, [(edge(m, 0, -1), 5), (hd, 5), (edge(m, 0, 1), 3)])


# --- variants: the same body with something added ------------------------------------------------
# Hair and hats are drawn over the body, and hair fills x -8..7, y -8..1: what should show with any
# style reaches past that box.
POINTED_EAR = Art("""
44..........
.444........
.34444......
..344444444.
..334444334.
....3333334.
.......3334.
""", 11, 4)
LONG_EAR = Art("""
.......3444.
...444444344
.4444443344.
44443333....
4433........
""", 12, 0)
SMALL_HORNS = Art("""
f........f
fe......ef
eed....eed
.eed..eed.
.ddd..ddd.
.ccd..dcc.
.ddd..ddd.
""", 4, 10)
RAM_HORN = Art("""
...eeeee....
..edddeeee..
.edccdddeee.
edc...ccddee
edc.....cddd
ddc.ee...ccc
cddc.de.....
.cddddd.....
..cccc......
""", 13, 7)
MOTH_ANTENNAE = Art("""
eee.........eee
eddee.....eedde
.eedde...eddee.
..eede...edee..
....dd...dd....
.....d...d.....
.....c...c.....
.....c...c.....
.....c...c.....
""", 5, 12)
GLOW_ANTENNAE = Art("""
....&@@...&@@
....&&@...&&@
....&&&...&&&
....cd....cd.
...cc....cc..
...c.....c...
..cc....cc...
..c.....c....
..c.....c....
""", 4, 13)


def grown(art, ch=0, sway=0.0):
    """The body with an `Art` on the head; sway: how much it follows the hair motion."""
    def draw(sk, cv):
        draw_body(sk, cv)
        sw, lift = sk.pose.hair
        a = art.moved(lambda c: trail(c, sw * sway, lift * sway, start=-4)) if sway else art
        with cv.channel(ch, pattern=False):
            D.draw(cv, a, D.head_frame(sk), 4)
    return draw


def antennae(art):
    """Stalks that bend back from the root up; the tips keep their shape."""
    def draw(sk, cv):
        draw_body(sk, cv)
        k = max(-1.0, min(2.0, sk.pose.hair[0]))
        a = art.moved(lambda c: {(x - int(round(k * min(4, max(0, -5 - y)) / 4.0)), y): ch for (x, y), ch in c.items()})
        with cv.channel(SECONDARY, pattern=False):
            D.draw(cv, a, D.head_frame(sk), 4)
    return draw


def limb_points(sk):
    """Frames along the near arm and leg, x across and y down the limb."""
    (_, el, hd), (hp, kn, an, _) = D.arm(sk, True), D.leg(sk, True)
    return [D.Frame(D.lerp(a, b, 0.5), D.math.degrees(D.math.atan2(a[0] - b[0], b[1] - a[1])))
            for a, b in ((el, hd), (hp, kn), (kn, an))]


def marks(head, torso, limb, t, light=()):
    """The body with marks in the second dye: `head` an Art, `torso` / `limb` local pixels."""
    def draw(sk, cv):
        draw_body(sk, cv)
        F, near = D.torso_frame(sk), cv.slot
        m = F.px(*torso) & (near == 3)
        for fr, slot in zip(limb_points(sk), (5, 2, 2)):
            m |= fr.px(*limb) & (near == slot)
        for part in head.place(D.head_frame(sk)).values():
            m |= part & (near == 4)
        if light:
            hi = D.none()
            for dx, dy in light:
                hi |= D.R.shift(m, dx, dy)
            hi &= ~m & cv.fill
            cv.rgba[hi] = D.T[5]
        cv.tone(m, t, ch=SECONDARY)
    return draw


DAPPLES = marks(Art("""
..##.....#.
.###....##.
.##........
......#....
##...##....
##...##...#
..##.##...#
..##..##...
.......#...
""", 5, 4), [(-2, -5), (-1, -5), (-2, -4), (1, -3), (2, -3), (2, -2), (-2, -1), (-1, -1), (-1, 0)],
    [(0, -1), (0, 0), (-1, 0), (1, 2), (0, 2)], 3)
CRACKS = marks(Art("""
...#.......
...##....#.
....#...##.
.#..##.....
.##..#.....
..#..#.....
.....##....
......#....
.#....##...
.##........
""", 5, 4), [(-2, -7), (-2, -6), (-1, -5), (0, -5), (0, -4), (1, -3), (0, -2), (0, -1), (-1, 0), (2, -2)],
    [(-1, -2), (0, -1), (0, 0), (1, 1), (0, 2), (0, 3)], 2, light=((-1, 0),))


def tailed(sk, cv):
    """A lizard's tail behind the hips: thick at the root, the tip curling up; it lifts and stretches
    with the cape motion and lies on the ground when the body does."""
    draw_body(sk, cv)
    F, flow, lift = D.torso_frame(sk), min(1.0, sk.pose.cape), sk.pose.cape_lift
    r = F.p(-1.6, -0.6)
    pts = [r, (r[0] - 4.4, r[1] + 3.6 - 3.0 * flow - lift), (r[0] - 8.4 - flow, r[1] + 5.4 - 5.6 * flow - 3.0 * lift),
           (r[0] - 11.6 - 1.5 * flow, r[1] + 3.6 - 5.6 * flow - 4.0 * lift), (r[0] - 12.4 - 2.0 * flow, r[1] + 0.6 - 5.0 * flow - 4.0 * lift)]
    pts = [(x, min(y, 44.6 - w)) for (x, y), w in zip(pts, (2.0, 2.0, 1.5, 1.2, 0.6))]
    tail = D.none()
    for a, b, ra, rb in zip(pts, pts[1:], (2.4, 2.0, 1.6, 1.1), (2.0, 1.6, 1.1, 0.5)):
        tail |= D.taper(a, b, ra, rb)
    tail = D.R.clean(tail)
    ring = D.R.dilate(tail) & ~cv.drawn
    tail &= ~cv.drawn
    cv.part(tail, -1, 4, [(edge(tail, 0, 1), 3), (edge(tail, 0, -1), 5)], ring=False)
    cv.put(ring & ~tail, D.T[1], -1)
    cv.ink[ring & ~tail] = True


BODY = [("Base", draw_body), ("Pointed Ears", grown(POINTED_EAR)), ("Long Ears", grown(LONG_EAR, sway=0.8)),
        ("Small Horns", grown(SMALL_HORNS, SECONDARY)), ("Ram Horns", grown(RAM_HORN, SECONDARY)),
        ("Moth Antennae", antennae(MOTH_ANTENNAE)), ("Dappled", DAPPLES), ("Stoneborn", CRACKS),
        ("Glowing Antennae", antennae(GLOW_ANTENNAE)), ("Tailed", tailed)]
