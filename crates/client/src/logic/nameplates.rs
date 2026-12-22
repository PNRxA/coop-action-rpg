//! Nameplate declutter: with many players standing together their names used to run into one
//! unreadable band. Each frame the nearest players (and anyone downed) keep their name; a name
//! that would overlap one already placed moves up a row or two (stacking), and the rest show
//! only their health bar. Full names are always in the inspect panel and the party list.
//!
//! Pure geometry over plain rectangles (world pixels), no allocation once the buffers grew.

/// Most names shown at once (besides downed players, who always keep theirs).
pub const MAX_NAMES: usize = 8;
/// Height of one name row (bitmap font at the nameplate size, plus a pixel of air).
pub const ROW_H: f32 = 10.0;
/// How many rows a name may climb to clear the ones below it.
pub const MAX_STACK: u8 = 2;

/// One player's nameplate as laid out above their head (world pixels).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plate {
    /// Centre x of the name.
    pub x: f32,
    /// Top of the name row.
    pub top: f32,
    /// Width of the name text (with its backing).
    pub w: f32,
    /// Height of the whole plate (name, plus the title row under it when there is one).
    pub h: f32,
    /// Distance to the local player (nearer names win).
    pub dist: f32,
    /// Downed / being revived: always named.
    pub urgent: bool,
}

/// Where a plate's name ends up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Placed {
    pub shown: bool,
    /// Rows moved up to clear other names (0 = in place).
    pub rows: u8,
}

/// Reused buffers (one per session: the declutter runs every few frames).
#[derive(Debug, Default)]
pub struct Buffers {
    order: Vec<usize>,
    taken: Vec<[f32; 4]>,
    /// Other text over the world (x, y, w, h), e.g. what an NPC says: names climb over it or
    /// hide, except urgent ones.
    pub reserved: Vec<[f32; 4]>,
}

fn overlaps(a: [f32; 4], b: [f32; 4]) -> bool {
    // 1 px of air between names.
    a[0] < b[0] + b[2] + 1.0 && b[0] < a[0] + a[2] + 1.0 && a[1] < b[1] + b[3] && b[1] < a[1] + a[3]
}

/// Lays out `plates` into `out` (same order): urgent first, then nearest first; at most
/// `max` non-urgent names; a name that would overlap a placed one climbs up to
/// [`MAX_STACK`] rows, else it is hidden.
pub fn declutter(plates: &[Plate], max: usize, buf: &mut Buffers, out: &mut Vec<Placed>) {
    out.clear();
    out.resize(plates.len(), Placed::default());
    buf.order.clear();
    buf.order.extend(0..plates.len());
    buf.order.sort_by(|&a, &b| {
        let (pa, pb) = (&plates[a], &plates[b]);
        pb.urgent
            .cmp(&pa.urgent)
            .then(pa.dist.total_cmp(&pb.dist))
            .then(a.cmp(&b))
    });
    buf.taken.clear();
    let mut named = 0;
    for &i in &buf.order {
        let p = plates[i];
        if !p.urgent && named >= max {
            continue;
        }
        for rows in 0..=MAX_STACK {
            let r = [p.x - p.w / 2.0, p.top - f32::from(rows) * ROW_H, p.w, p.h];
            let other = !p.urgent && buf.reserved.iter().any(|t| overlaps(*t, r));
            if !other && buf.taken.iter().all(|t| !overlaps(*t, r)) {
                buf.taken.push(r);
                out[i] = Placed { shown: true, rows };
                if !p.urgent {
                    named += 1;
                }
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plate(x: f32, dist: f32) -> Plate {
        Plate {
            x,
            top: -60.0,
            w: 60.0,
            h: 9.0,
            dist,
            urgent: false,
        }
    }

    fn run(p: &[Plate], max: usize) -> Vec<Placed> {
        let mut out = Vec::new();
        declutter(p, max, &mut Buffers::default(), &mut out);
        out
    }

    #[test]
    fn far_apart_names_all_show_in_place() {
        let p: Vec<Plate> = (0..5).map(|i| plate(i as f32 * 100.0, i as f32)).collect();
        assert!(run(&p, MAX_NAMES).iter().all(|o| *o
            == Placed {
                shown: true,
                rows: 0
            }));
    }

    #[test]
    fn names_keep_clear_of_a_bark() {
        let mut out = Vec::new();
        let mut buf = Buffers::default();
        // One line over a name's row: the name climbs. Three rows: it hides, unless downed.
        buf.reserved.push([-40.0, -62.0, 80.0, 9.0]);
        let mut p = [plate(0.0, 1.0)];
        declutter(&p, MAX_NAMES, &mut buf, &mut out);
        assert_eq!((out[0].shown, out[0].rows), (true, 2));
        buf.reserved[0] = [-40.0, -90.0, 80.0, 40.0];
        declutter(&p, MAX_NAMES, &mut buf, &mut out);
        assert!(!out[0].shown);
        p[0].urgent = true;
        declutter(&p, MAX_NAMES, &mut buf, &mut out);
        assert_eq!((out[0].shown, out[0].rows), (true, 0));
    }

    #[test]
    fn a_crowd_never_overlaps_and_keeps_the_nearest() {
        // 30 players 12 px apart (the hub-crowd30 shot): names 60 px wide.
        let p: Vec<Plate> = (0..30)
            .map(|i| plate(i as f32 * 12.0, (i as f32 * 12.0 - 180.0).abs()))
            .collect();
        let out = run(&p, MAX_NAMES);
        let shown: Vec<usize> = (0..30).filter(|i| out[*i].shown).collect();
        assert!(!shown.is_empty() && shown.len() <= MAX_NAMES);
        // The nearest player (x = 180) is named, in place.
        assert_eq!(
            out[15],
            Placed {
                shown: true,
                rows: 0
            }
        );
        for (k, &a) in shown.iter().enumerate() {
            for &b in &shown[k + 1..] {
                let r = |i: usize| {
                    [
                        p[i].x - 30.0,
                        p[i].top - f32::from(out[i].rows) * ROW_H,
                        60.0,
                        9.0,
                    ]
                };
                assert!(!overlaps(r(a), r(b)), "{a} and {b} overlap");
            }
        }
        // Some names climbed instead of vanishing.
        assert!(shown.iter().any(|i| out[*i].rows > 0));
    }

    #[test]
    fn downed_players_are_always_named_and_first() {
        let mut p: Vec<Plate> = (0..12).map(|i| plate(i as f32 * 4.0, i as f32)).collect();
        p[11].urgent = true;
        let out = run(&p, 2);
        assert_eq!(
            out[11],
            Placed {
                shown: true,
                rows: 0
            }
        );
        assert!(out.iter().filter(|o| o.shown).count() <= 3);
    }
}
