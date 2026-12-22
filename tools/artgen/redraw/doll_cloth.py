"""Hanging and flying cloth: one spine that every cloak, cape and streamer is hung on."""
from __future__ import annotations

import math

import raster as R
from redraw import doll_kit as D
from redraw.doll_kit import H, W, lerp


FLOOR = 44.6          # the spine of cloth that lies on the ground


class Cloth:
    """A strip of cloth from the shoulders. The top follows the body, the hem follows the air a
    little later (pose.cape: 0 hangs, 1 streams back; pose.cape_lift billows it up).

    length, top (half width at the shoulders), spread (extra half width at the hem), at (where it
    hangs from, in the torso frame), hem: [(t, k)] = cut points along the hem, t from the back
    edge (0) to the front edge (1), k = length in or out."""

    def __init__(self, sk, length=14.5, top=2.8, spread=3.4, at=(-1.4, -7.2), hem=((0, 0), (0.5, 0.5), (1, 0)),
                 n=9, stiff=0.0, swing=0.0):
        p = sk.pose
        self.F = F = D.torso_frame(sk)
        flow, lift = p.cape * (1 - stiff), p.cape_lift * (1 - stiff)
        length = length + 1.5 * flow
        lying = max(0.0, min(1.0, (F.deg - 50) / 20))         # face down: draped over the back
        x, y = F.p(at[0] - 2.6 * lying, at[1])
        mid, wid = [(x, y)], [top]
        lies = False                                          # reaches the floor: a flat edge
        for i in range(1, n + 1):
            t = i / n
            a = -(3 + swing + (65 - swing) * flow) - t * (24 * flow + 6) - 62 * lift * t
            if t > 0.6:
                a += 26 * flow * (t - 0.6) / 0.4            # the tail droops again: an S, not a flag
            d = D.direction(a)
            w = top + max(0.0, spread - 2.3 * flow) * min(1.0, t * 1.25)
            if y + d[1] * length / n > FLOOR:                 # the rest lies on the floor behind
                d, w = (-1.5, 0.0), min(w, 3.0)
                y, lies = min(y, FLOOR), True
            x, y = x + d[0] * length / n, y + d[1] * length / n
            mid.append((x, y))
            wid.append(w)
        self.n, self.front, self.back = n, [], []
        for i, (cx, cy) in enumerate(mid):
            a, b = mid[max(0, i - 1)], mid[min(n, i + 1)]
            dx, dy = b[0] - a[0], b[1] - a[1]
            l = math.hypot(dx, dy) or 1.0
            nx, ny = -dy / l, dx / l                          # towards the back / upper side
            self.back.append((max(2.0, cx + nx * wid[i]), min(46.0, cy + ny * wid[i])))
            self.front.append((max(2.0, cx - nx * wid[i]), min(46.0, cy - ny * wid[i])))
        self.d = d = (mid[-1][0] - mid[-2][0], mid[-1][1] - mid[-2][1])
        cut = []
        for t, k in hem:
            k = 0 if lies else k
            q = lerp(self.back[-1], self.front[-1], t)
            cut.append((max(2.0, q[0] + d[0] * k), min(46.0, q[1] + d[1] * k)))
        m = D.poly(self.back + cut + self.front[::-1])
        self.mask = R.clean(m)
        self.mask[46:] = False

    def q(self, t, l):
        """The point t across (0 = back edge, 1 = front edge, beyond = outside) and l along the
        length (0 = shoulders, 1 = hem, more = below it), inside the cell and above the floor."""
        k = min(max(l, 0.0), 1.0) * self.n
        i = min(int(k), self.n - 1)
        a = lerp(self.back[i], self.back[i + 1], k - i)
        b = lerp(self.front[i], self.front[i + 1], k - i)
        x, y = lerp(a, b, t)
        over = (l - min(max(l, 0.0), 1.0)) * self.n
        return (max(2.0, x + self.d[0] * over), min(46.0, y + self.d[1] * over))

    def shape(self, *pts):
        """Polygon through cloth points (t, l)."""
        return D.poly([self.q(*p) for p in pts])

    def strip(self, t0, t1, l0=0.0, l1=1.0):
        """The part of the cloth between t0 and t1 across (0 = back edge, 1 = front edge) and l0
        to l1 along its length: folds, stripes, linings."""
        i0, i1 = int(round(l0 * self.n)), int(round(l1 * self.n))
        a = [lerp(self.back[i], self.front[i], t0) for i in range(i0, i1 + 1)]
        b = [lerp(self.back[i], self.front[i], t1) for i in range(i0, i1 + 1)]
        if i1 == self.n:
            for s in (a, b):
                s.append((s[-1][0] + self.d[0] * 2.5, s[-1][1] + self.d[1] * 2.5))
        return D.poly(a + b[::-1])

    def folds(self):
        """The usual tone planes: a lit back edge, two folds, the shadow by the body."""
        return [(self.strip(-0.1, 0.26, 0.1), 4), (self.strip(0.30, 0.44, 0.33), 2),
                (self.strip(0.44, 0.62, 0.22), 4), (self.strip(0.76, 1.1, 0.1), 2)]

    def hem(self, rows=1):
        """The last `rows` pixels along the hem (and the free edges near it)."""
        e = self.strip(-0.2, 1.2, 1 - 1.0 / self.n * (rows + 0.5))
        return self.mask & e & ~R.erode(self.mask) if rows == 1 else self.mask & e & ~R.erode(R.erode(self.mask))
