//! Display layout, engine-free: where the 640x360 world goes in a window of any size, how big
//! the UI is drawn, and how one HUD piece or window grows with the UI scale. `nodes::display`
//! applies it.
//!
//! Units: the root canvas is in *logical* pixels, `window / sigma` (Godot's
//! `content_scale_factor = sigma`), so one world pixel is one logical pixel. In integer mode
//! `sigma` is a whole number `k`; in fit mode it is the largest factor that fits.

/// The world (and the UI's design canvas) in world pixels.
pub const VIEW_W: f32 = 640.0;
pub const VIEW_H: f32 = 360.0;
/// Gap a grown HUD piece keeps from the edge of the view.
pub const EDGE: f32 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layout {
    /// Screen pixels per logical pixel (`content_scale_factor`).
    pub sigma: f32,
    /// Logical size of the whole window.
    pub canvas: (f32, f32),
    /// Top-left of the 640x360 world rectangle, logical pixels.
    pub origin: (f32, f32),
    /// Whole screen pixels per world pixel in integer mode; in fit mode the largest whole
    /// number not above `sigma` (the UI is drawn at that, so its pixels stay even).
    pub whole: f32,
    /// UI canvas layers: scale (logical per UI pixel at 100 %) and top-left. 1 and `origin`
    /// in integer mode; in fit mode `whole / sigma`, centred.
    pub ui_layer_scale: f32,
    pub ui_origin: (f32, f32),
    /// The UI scale applied to HUD pieces and windows (1 = 100 %).
    pub ui_scale: f32,
    /// True when the world rectangle does not cover the window (a border is drawn around).
    pub letterboxed: bool,
}

impl Default for Layout {
    fn default() -> Self {
        compute((VIEW_W, VIEW_H), true, 1.0)
    }
}

/// Layout for a window of `window` screen pixels. `integer`: whole-number scaling (may
/// letterbox); otherwise the world fills the window's shorter side. `ui_scale`: the
/// requested UI scale (see `logic::prefs::effective_ui_scale`; applied here as given).
pub fn compute(window: (f32, f32), integer: bool, ui_scale: f32) -> Layout {
    let (w, h) = (window.0.max(1.0), window.1.max(1.0));
    let fit = (w / VIEW_W).min(h / VIEW_H);
    // A window smaller than 640x360 can only fit.
    let sigma = if integer && fit >= 1.0 {
        fit.floor()
    } else {
        fit
    };
    let canvas = (w / sigma, h / sigma);
    // Origin on whole screen pixels.
    let ox = ((w - VIEW_W * sigma) / 2.0).floor().max(0.0) / sigma;
    let oy = ((h - VIEW_H * sigma) / 2.0).floor().max(0.0) / sigma;
    let whole = sigma.floor().max(1.0);
    let (ui_layer_scale, ui_origin) = if (whole - sigma).abs() < 1e-4 {
        (1.0, (ox, oy))
    } else {
        let u = whole / sigma;
        let ux = ((w - VIEW_W * whole) / 2.0).floor().max(0.0) / sigma;
        let uy = ((h - VIEW_H * whole) / 2.0).floor().max(0.0) / sigma;
        (u, (ux, uy))
    };
    Layout {
        sigma,
        canvas,
        origin: (ox, oy),
        whole,
        ui_layer_scale,
        ui_origin,
        ui_scale: ui_scale.max(1.0),
        letterboxed: canvas.0 > VIEW_W + 0.5 || canvas.1 > VIEW_H + 0.5,
    }
}

/// Crisp UI scale steps at `whole` screen pixels per UI pixel: every `n / whole` from 1 up.
fn crisp_floor(f: f32, whole: f32) -> f32 {
    if whole < 1.5 {
        // At 1x only whole steps are even; callers keep 1.
        return f.floor().max(1.0);
    }
    ((f * whole + 1e-3).floor() / whole).max(1.0)
}

/// The point of the view a piece hugs: the left / right edge or the middle, the top /
/// bottom edge or the middle, by which third of the view the piece's centre is in.
pub fn anchor(rect: (f32, f32, f32, f32)) -> (f32, f32) {
    let (x, y, w, h) = rect;
    let cx = x + w / 2.0;
    let cy = y + h / 2.0;
    let px = if cx < VIEW_W / 3.0 {
        0.0
    } else if cx > VIEW_W * 2.0 / 3.0 {
        VIEW_W
    } else {
        VIEW_W / 2.0
    };
    let py = if cy < VIEW_H / 3.0 {
        0.0
    } else if cy > VIEW_H * 2.0 / 3.0 {
        VIEW_H
    } else {
        VIEW_H / 2.0
    };
    (px, py)
}

/// Largest factor (at least 1) that keeps `rect` scaled about `pivot` inside the view
/// (minus [`EDGE`]); an edge already outside does not limit it below 1.
fn fit_limit(rect: (f32, f32, f32, f32), pivot: (f32, f32)) -> f32 {
    let (x, y, w, h) = rect;
    let edge = |pivot: f32, e: f32, lo: f32, hi: f32| -> f32 {
        let d = e - pivot;
        if d > 1e-3 {
            if e > hi { 1.0 } else { (hi - pivot) / d }
        } else if d < -1e-3 {
            if e < lo { 1.0 } else { (pivot - lo) / -d }
        } else {
            f32::MAX
        }
    };
    let (lo_x, hi_x, lo_y, hi_y) = (EDGE, VIEW_W - EDGE, EDGE, VIEW_H - EDGE);
    edge(pivot.0, x, lo_x, hi_x)
        .min(edge(pivot.0, x + w, lo_x, hi_x))
        .min(edge(pivot.1, y, lo_y, hi_y))
        .min(edge(pivot.1, y + h, lo_y, hi_y))
        .max(1.0)
}

/// Scales one piece may take, largest first, ending at 1: `want` when it fits, then the
/// even steps (`n / whole`) below.
fn steps(want: f32, limit: f32, whole: f32) -> Vec<f32> {
    let mut out = Vec::new();
    if want <= 1.0 + 1e-4 {
        return vec![1.0];
    }
    let top = want.min(limit);
    if top >= want - 1e-4 {
        out.push(want);
    }
    let mut f = crisp_floor(top, whole);
    if (f - want).abs() < 1e-4 {
        f = crisp_floor(f - 1e-3, whole);
    }
    while f > 1.0 + 1e-4 {
        if out.last().is_none_or(|l| (l - f).abs() > 1e-4) {
            out.push(f);
        }
        f = crisp_floor(f - 1e-3, whole);
    }
    out.push(1.0);
    out
}

fn scaled(rect: (f32, f32, f32, f32), pivot: (f32, f32), f: f32) -> (f32, f32, f32, f32) {
    (
        pivot.0 + (rect.0 - pivot.0) * f,
        pivot.1 + (rect.1 - pivot.1) * f,
        rect.2 * f,
        rect.3 * f,
    )
}

fn inflate(r: (f32, f32, f32, f32), by: f32) -> (f32, f32, f32, f32) {
    (r.0 - by, r.1 - by, r.2 + 2.0 * by, r.3 + 2.0 * by)
}

fn overlap(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
    let w = (a.0 + a.2).min(b.0 + b.2) - a.0.max(b.0);
    let h = (a.1 + a.3).min(b.1 + b.3) - a.1.max(b.1);
    w > 1.5 && h > 1.5
}

/// How one piece of UI grows: scaled about the point of the view it hugs ([`anchor`]), so
/// pieces stacked against the same edge keep their arrangement, never past the view's edge
/// (a window that fills the view stays at 100 %). Returns (scale, pivot): `want`, or when the
/// edge holds the piece back, the largest even step (`n / whole`) that fits.
pub fn grow(rect: (f32, f32, f32, f32), want: f32, whole: f32) -> (f32, (f32, f32)) {
    let pivot = anchor(rect);
    if want <= 1.0 + 1e-4 || rect.2 <= 0.0 || rect.3 <= 0.0 {
        return (1.0, pivot);
    }
    (steps(want, fit_limit(rect, pivot), whole)[0], pivot)
}

/// Grows every piece of a (non-modal) screen at once: each as [`grow`], then, while two
/// pieces that did not touch at 100 % overlap, the larger of the two steps down (to the next
/// even step, at worst 1). Pieces that already overlap at 100 % (a backing and its text), or
/// nearly touch and hug the same point (the player frame and the coin count under it), take
/// the same scale. Returns (scale, pivot) per piece.
pub fn plan(rects: &[(f32, f32, f32, f32)], want: f32, whole: f32) -> Vec<(f32, (f32, f32))> {
    let wants = vec![want; rects.len()];
    plan_each(rects, &wants, whole)
}

/// One piece for [`plan_pieces`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Piece {
    /// Where it is drawn at 100 %.
    pub rect: (f32, f32, f32, f32),
    /// The scale asked (1 = a piece that stays, but others must keep clear of it).
    pub want: f32,
    pub pivot: (f32, f32),
    /// Keeps its scale while the pieces in its way can still step down (the dialogue box).
    pub firm: bool,
}

impl Piece {
    /// A piece that hugs the point its place says ([`anchor`]).
    pub fn new(rect: (f32, f32, f32, f32), want: f32) -> Self {
        Self {
            rect,
            want,
            pivot: anchor(rect),
            firm: false,
        }
    }

    /// Hangs from the top edge however tall it gets.
    pub fn hung(mut self) -> Self {
        self.pivot.1 = 0.0;
        self
    }
}

/// [`plan`] with a scale asked per piece.
pub fn plan_each(
    rects: &[(f32, f32, f32, f32)],
    wants: &[f32],
    whole: f32,
) -> Vec<(f32, (f32, f32))> {
    let pieces: Vec<Piece> = rects
        .iter()
        .zip(wants)
        .map(|(r, w)| Piece::new(*r, *w))
        .collect();
    plan_pieces(&pieces, whole)
}

/// [`plan`] over [`Piece`]s.
pub fn plan_pieces(pieces: &[Piece], whole: f32) -> Vec<(f32, (f32, f32))> {
    let rects: Vec<_> = pieces.iter().map(|p| p.rect).collect();
    let pivots: Vec<_> = pieces.iter().map(|p| p.pivot).collect();
    let options: Vec<Vec<f32>> = pieces
        .iter()
        .map(|p| {
            if p.rect.2 <= 0.0 || p.rect.3 <= 0.0 {
                vec![1.0]
            } else {
                steps(p.want, fit_limit(p.rect, p.pivot), whole)
            }
        })
        .collect();
    let n = pieces.len();
    let mut at = vec![0usize; n];
    for _ in 0..(n * 4 + 8) {
        let mut changed = false;
        for i in 0..n {
            for j in i + 1..n {
                let same_anchor = pivots[i] == pivots[j];
                if overlap(rects[i], rects[j])
                    || (same_anchor && overlap(inflate(rects[i], 4.0), rects[j]))
                {
                    // Already on top of each other at 100 % (text on its backing): they grow
                    // as one, at the same scale, about the same point; hugging different
                    // points, only 100 % keeps them as they were.
                    let (fi, fj) = (options[i][at[i]], options[j][at[j]]);
                    let can_i = at[i] + 1 < options[i].len();
                    let can_j = at[j] + 1 < options[j].len();
                    if !same_anchor {
                        if can_i && fi > 1.0 {
                            at[i] += 1;
                            changed = true;
                        } else if can_j && fj > 1.0 {
                            at[j] += 1;
                            changed = true;
                        }
                    } else if (fi - fj).abs() > 1e-4 {
                        if fi > fj {
                            at[i] += 1
                        } else {
                            at[j] += 1
                        }
                        changed = true;
                    }
                    continue;
                }
                let a = scaled(rects[i], pivots[i], options[i][at[i]]);
                let b = scaled(rects[j], pivots[j], options[j][at[j]]);
                if !overlap(a, b) {
                    continue;
                }
                let (fi, fj) = (options[i][at[i]], options[j][at[j]]);
                let can_i = at[i] + 1 < options[i].len();
                let can_j = at[j] + 1 < options[j].len();
                let victim = match (can_i, can_j) {
                    (false, false) => continue,
                    (true, false) => i,
                    (false, true) => j,
                    _ if pieces[i].firm != pieces[j].firm => {
                        if pieces[i].firm {
                            j
                        } else {
                            i
                        }
                    }
                    _ if fi > fj => i,
                    _ if fj > fi => j,
                    // Same scale: the bigger piece gives way (it moved further).
                    _ if a.2 * a.3 >= b.2 * b.3 => i,
                    _ => j,
                };
                at[victim] += 1;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    (0..n).map(|i| (options[i][at[i]], pivots[i])).collect()
}

/// Where a piece of `size` (at 100 %) docks against the right edge of the view: right under
/// whatever stands in the upper half of its column, clear of what stands in the lower half,
/// at the largest scale up to `want` that has the room. `others`: the rectangles of the other
/// pieces as drawn. Returns (scale, top-left), or `None` when there is no room even at 100 %.
pub fn dock_right(
    size: (f32, f32),
    others: &[(f32, f32, f32, f32)],
    want: f32,
    whole: f32,
) -> Option<(f32, (f32, f32))> {
    steps(want, f32::MAX, whole).into_iter().find_map(|f| {
        let (w, h) = (size.0 * f, size.1 * f);
        let x = VIEW_W - EDGE - w;
        let (mut top, mut limit) = (EDGE, VIEW_H - EDGE);
        for o in others.iter().filter(|o| o.0 + o.2 > x - EDGE) {
            if o.1 + o.3 / 2.0 < VIEW_H / 2.0 {
                top = top.max(o.1 + o.3 + EDGE);
            } else {
                limit = limit.min(o.1 - EDGE);
            }
        }
        // On whole screen pixels, or the bitmap font smears.
        let snap = |v: f32| (v * whole).ceil() / whole;
        let y = snap(top);
        (y + h <= limit + 0.01).then_some((f, (snap(x), y)))
    })
}

/// The next even scale step below `f` (at least 1).
pub fn step_down(f: f32, whole: f32) -> f32 {
    crisp_floor(f - 1e-3, whole)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn integer_windows() {
        let l = compute((1920.0, 1080.0), true, 1.0);
        assert_eq!(l.sigma, 3.0);
        assert_eq!(l.canvas, (640.0, 360.0));
        assert_eq!(l.origin, (0.0, 0.0));
        assert!(!l.letterboxed);
        // 16:10: bars top and bottom, world still 3x.
        let l = compute((1920.0, 1200.0), true, 1.0);
        assert_eq!(l.sigma, 3.0);
        assert_eq!(l.origin, (0.0, 20.0));
        assert!(l.letterboxed);
        // Ultrawide: bars left and right.
        let l = compute((2560.0, 1080.0), true, 1.0);
        assert_eq!(l.sigma, 3.0);
        assert!((l.origin.0 - 320.0 / 3.0).abs() < 0.01);
        assert_eq!(l.ui_layer_scale, 1.0);
        // 1366x768: 2x with a border.
        let l = compute((1366.0, 768.0), true, 1.0);
        assert_eq!(l.sigma, 2.0);
        assert_eq!(l.origin, (43.0 / 2.0, 24.0 / 2.0));
        // Smaller than 640x360: fits.
        let l = compute((320.0, 180.0), true, 1.0);
        assert_eq!(l.sigma, 0.5);
    }

    #[test]
    fn fit_windows_keep_the_ui_on_whole_pixels() {
        let l = compute((1366.0, 768.0), false, 1.0);
        assert!((l.sigma - 2.1333).abs() < 0.001);
        assert_eq!(l.whole, 2.0);
        assert!((l.ui_layer_scale * l.sigma - 2.0).abs() < 1e-4);
        // The UI's 1280x720 sits centred in the window.
        assert!((l.ui_origin.0 * l.sigma - 43.0).abs() < 1e-3);
        assert!((l.ui_origin.1 * l.sigma - 24.0).abs() < 1e-3);
        // The world fills the height.
        assert!(l.origin.1.abs() < 1e-4);
    }

    #[test]
    fn pieces_grow_about_their_corner_and_stay_inside() {
        // Top-left player frame: grows from the view's top-left corner.
        let (f, p) = grow((4.0, 4.0, 120.0, 40.0), 1.5, 2.0);
        assert_eq!(f, 1.5);
        assert_eq!(p, (0.0, 0.0));
        // Bottom-centre boss bar: about the bottom middle.
        let (f, p) = grow((170.0, 330.0, 300.0, 20.0), 1.5, 2.0);
        assert_eq!(f, 1.5);
        assert_eq!(p, (320.0, 360.0));
        // A window filling the view does not grow.
        let (f, _) = grow((20.0, 16.0, 600.0, 328.0), 1.5, 3.0);
        assert_eq!(f, 1.0);
        // A small dialog grows only as far as it fits, on a crisp step (3x: 4/3).
        let (f, _) = grow((170.0, 60.0, 300.0, 240.0), 1.5, 3.0);
        assert!((f - 4.0 / 3.0).abs() < 1e-4, "{f}");
        // 100 % never scales.
        assert_eq!(grow((0.0, 0.0, 10.0, 10.0), 1.0, 2.0).0, 1.0);
    }

    #[test]
    fn crowded_pieces_step_down_until_they_part() {
        // Top-left frame and a top-centre tracker: both fit at 1.5 alone, not together; the
        // bigger one steps down to 4/3.
        let frame = (4.0, 4.0, 120.0, 40.0);
        let tracker = (220.0, 6.0, 200.0, 30.0);
        let p = plan(&[frame, tracker], 1.5, 3.0);
        let a = scaled(frame, p[0].1, p[0].0);
        let b = scaled(tracker, p[1].1, p[1].0);
        assert!(!overlap(a, b), "{p:?}");
        assert_eq!(p[0].0, 1.5);
        assert!((p[1].0 - 4.0 / 3.0).abs() < 1e-4, "{p:?}");
        // No room at all: both stay at 1.
        let p = plan(
            &[(4.0, 4.0, 170.0, 40.0), (177.0, 6.0, 286.0, 30.0)],
            1.5,
            3.0,
        );
        assert_eq!((p[0].0, p[1].0), (1.0, 1.0));
        // Steps at 3x for 150 %: 1.5, then 4/3, then 1.
        assert_eq!(steps(1.5, 9.0, 3.0), vec![1.5, 4.0 / 3.0, 1.0]);
        assert_eq!(steps(1.25, 9.0, 2.0), vec![1.25, 1.0]);
        // Pieces that overlap at 100 % (text on its backing) keep growing together.
        let back = (10.0, 300.0, 100.0, 20.0);
        let text = (12.0, 302.0, 90.0, 10.0);
        let p = plan(&[back, text], 1.5, 2.0);
        assert_eq!((p[0].0, p[1].0), (1.5, 1.5));
    }

    #[test]
    fn a_firm_piece_hangs_from_the_top_and_the_others_give_way() {
        // The dialogue box with a long list of choices, 420 wide so that 150 % fits the view;
        // the quick bar under it steps down, the player frame above it does not have to.
        let talk = |h: f32| Piece {
            firm: true,
            ..Piece::new((110.0, 62.0, 420.0, h), 1.5).hung()
        };
        let bar = Piece::new((512.0, 326.0, 122.0, 30.0), 1.5);
        let frame = Piece::new((3.0, 3.0, 168.0, 45.0), 1.5);
        let p = plan_pieces(&[bar, talk(150.0), frame], 2.0);
        assert_eq!(p[1], (1.5, (320.0, 0.0)));
        assert_eq!((p[0].0, p[2].0), (1.0, 1.5));
        // A short one leaves the bar alone; one too tall for the view steps down.
        let p = plan_pieces(&[bar, talk(96.0), frame], 2.0);
        assert!(p.iter().all(|p| p.0 == 1.5), "{p:?}");
        assert_eq!(plan_pieces(&[talk(200.0)], 2.0)[0].0, 1.0);
    }

    #[test]
    fn a_tip_docks_under_the_top_right_corner() {
        let zone = (560.0, 4.0, 76.0, 22.0);
        let bar = (520.0, 326.0, 114.0, 30.0);
        let tip = (148.0, 100.0);
        assert_eq!(
            dock_right(tip, &[zone, bar], 1.0, 2.0),
            Some((1.0, (488.0, 30.0)))
        );
        // Grows with the UI scale, about its corner.
        assert_eq!(
            dock_right(tip, &[zone, bar], 1.5, 2.0),
            Some((1.5, (414.0, 30.0)))
        );
        // Under a party list; pieces outside its column don't matter.
        let party = (504.0, 30.0, 132.0, 150.0);
        let boss = (164.0, 100.0, 312.0, 200.0);
        assert_eq!(
            dock_right(tip, &[zone, party, bar, boss], 1.0, 2.0),
            Some((1.0, (488.0, 184.0)))
        );
        // At 150 % there is only room for 100 % (2x: no step between).
        assert_eq!(
            dock_right(tip, &[zone, party, bar], 1.5, 2.0),
            Some((1.0, (488.0, 184.0)))
        );
        // A list grown to 150 % leaves none.
        let grown = (438.0, 30.0, 198.0, 225.0);
        assert_eq!(dock_right(tip, &[zone, grown, bar], 1.5, 2.0), None);
        assert_eq!(step_down(1.5, 2.0), 1.0);
    }
}
