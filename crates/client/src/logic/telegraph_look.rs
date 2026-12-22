//! How a wind-up and a stun look on an enemy: a coloured rim around the drawn pose
//! (`shaders/enemy_rim.gdshader`) and a weak tint on the body, instead of flooding the sprite.
//!
//! - **Wind-up**: a red rim that beats, gets hotter and doubles in width just before the strike.
//! - **Vulnerable** (stunned, staggered, gills open): a gold rim with a shimmer running round it.
//! - Settings -> Flashes scales the beat, the shimmer and the body tint: at 0 the rim is steady
//!   (it still ramps up once per wind-up, which is information, not a flash).
//! - Settings -> Status colours (colour-blind): other hues *and* patterns: a wide orange / dark
//!   hazard-striped rim for wind-ups, a plain thin blue one for the opening.
//! - Settings -> High contrast: every rim a texel wider, solid on the outline, never fainter
//!   than full, with a dark edge around it.

/// The strongest body tint a wind-up reaches (at the strike).
pub const MAX_TINT: f32 = 0.15;
/// Beats per second of the rim (below the 3 Hz limit for safe flashing).
pub const BEAT_HZ: f32 = 2.5;
/// From this progress on the wind-up rim is at its widest: "now".
pub const NOW: f32 = 0.7;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tell {
    /// Winding up, `0..=1` towards the strike.
    Windup(f32),
    Vulnerable,
}

/// Parameters of the rim shader plus the body tint (uses `color`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    pub color: [f32; 3],
    /// The other stripe of a dashed rim.
    pub stripe: [f32; 3],
    pub strength: f32,
    /// Opacity of the recoloured outline pixels (the ring outside them is 1).
    pub inner: f32,
    /// Texels outside the outline.
    pub ring_px: f32,
    /// Dark band outside the ring, in texels.
    pub edge: f32,
    /// Stripe period in texels (0 = solid).
    pub dash: f32,
    pub march: f32,
    /// Body tint for the hit-flash shader (before the Flashes setting, which scales it).
    pub tint: f32,
}

/// The rim shader's uniforms, in the order `nodes/fx.rs` `set_rim` sets them.
pub const PARAMS: [&str; 8] = [
    "rim_color",
    "stripe_color",
    "strength",
    "inner",
    "ring_px",
    "edge",
    "dash",
    "march",
];

/// The settings that change the look.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Options {
    /// Flashes, 0..1.
    pub flashes: f32,
    pub colorblind: bool,
    pub high_contrast: bool,
}

/// The look at `clock` seconds.
pub fn look(tell: Tell, clock: f32, o: Options) -> Look {
    let mut l = base_look(tell, clock, o.flashes.clamp(0.0, 1.0), o.colorblind);
    if o.high_contrast {
        l.strength = 1.0;
        l.inner = 1.0;
        l.ring_px += 1.0;
        l.edge = 1.0;
    }
    l
}

fn base_look(tell: Tell, clock: f32, flashes: f32, colorblind: bool) -> Look {
    // 1 at the start of a beat, dipping by `depth`.
    let beat = |hz: f32, depth: f32| {
        1.0 - depth * flashes * (0.5 - 0.5 * (clock * hz * std::f32::consts::TAU).cos())
    };
    match tell {
        Tell::Windup(p) => {
            let p = p.clamp(0.0, 1.0);
            let mix = |a: [f32; 3], b: [f32; 3]| std::array::from_fn(|i| a[i] + (b[i] - a[i]) * p);
            Look {
                color: if colorblind {
                    [1.0, 0.62, 0.15]
                } else {
                    mix([1.0, 0.18, 0.2], [1.0, 0.38, 0.26])
                },
                stripe: [0.10, 0.03, 0.10],
                strength: (0.9 + 0.1 * p) * beat(BEAT_HZ, 0.25 * (1.0 - p)),
                inner: 0.35 + 0.4 * p,
                ring_px: if colorblind || p >= NOW { 2.0 } else { 1.0 },
                edge: 0.0,
                dash: if colorblind { 8.0 } else { 0.0 },
                march: 0.0,
                tint: MAX_TINT * (0.25 + 0.75 * p),
            }
        }
        Tell::Vulnerable => Look {
            color: if colorblind {
                [0.40, 0.70, 1.0]
            } else {
                [1.0, 0.80, 0.25]
            },
            stripe: [1.0, 0.97, 0.75],
            strength: beat(1.0, 0.25),
            inner: 0.5,
            ring_px: 1.0,
            edge: 0.0,
            dash: if colorblind { 0.0 } else { 8.0 },
            march: (clock * 14.0 * flashes).floor(),
            tint: 0.06,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::{look as look_with, *};

    fn look(tell: Tell, clock: f32, flashes: f32, colorblind: bool) -> Look {
        let o = Options {
            flashes,
            colorblind,
            high_contrast: false,
        };
        look_with(tell, clock, o)
    }

    #[test]
    fn high_contrast_is_wider_and_steady_in_every_combination() {
        for tell in [Tell::Windup(0.0), Tell::Windup(1.0), Tell::Vulnerable] {
            for colorblind in [false, true] {
                for flashes in [0.0, 1.0] {
                    for i in 0..60 {
                        let clock = i as f32 / 30.0;
                        let plain = look(tell, clock, flashes, colorblind);
                        let hc = Options {
                            flashes,
                            colorblind,
                            high_contrast: true,
                        };
                        let l = look_with(tell, clock, hc);
                        assert_eq!((l.strength, l.inner, l.edge), (1.0, 1.0, 1.0));
                        assert_eq!(l.ring_px, plain.ring_px + 1.0);
                        // Hue, pattern and tint stay those of the other options.
                        assert_eq!((l.color, l.dash), (plain.color, plain.dash));
                        assert_eq!(l.tint, plain.tint);
                        // The shader looks at most 4 texels far.
                        assert!(l.ring_px + l.edge <= 4.0);
                    }
                }
            }
        }
    }

    #[test]
    fn rim_shader_has_every_parameter() {
        let shader = include_str!("../../../../godot/shaders/enemy_rim.gdshader");
        for p in PARAMS {
            assert!(
                shader
                    .lines()
                    .any(|l| l.starts_with("uniform ") && l.split([' ', ';']).any(|w| w == p)),
                "enemy_rim.gdshader: no uniform `{p}`"
            );
        }
        assert!(shader.contains("render_mode unshaded"));
    }

    fn series(tell: Tell, flashes: f32, cb: bool) -> Vec<Look> {
        (0..240)
            .map(|i| look(tell, i as f32 / 60.0, flashes, cb))
            .collect()
    }

    #[test]
    fn body_tint_stays_weak_and_ramps_up() {
        let mut last = 0.0;
        for i in 0..=20 {
            let l = look(Tell::Windup(i as f32 / 20.0), 0.3, 1.0, false);
            assert!(l.tint <= MAX_TINT + 1e-6 && l.tint > last, "{l:?}");
            last = l.tint;
        }
        assert!(look(Tell::Vulnerable, 0.0, 1.0, false).tint <= MAX_TINT);
    }

    #[test]
    fn rim_is_always_strong_and_widens_before_the_strike() {
        for cb in [false, true] {
            for p in [0.0, 0.3, 0.6, 0.9, 1.0] {
                for l in series(Tell::Windup(p), 1.0, cb) {
                    assert!(l.strength >= 0.65, "p={p} {l:?}");
                }
            }
            for l in series(Tell::Vulnerable, 1.0, cb) {
                assert!(l.strength >= 0.7);
            }
        }
        assert_eq!(look(Tell::Windup(0.2), 0.0, 1.0, false).ring_px, 1.0);
        assert_eq!(look(Tell::Windup(0.9), 0.0, 1.0, false).ring_px, 2.0);
    }

    #[test]
    fn no_strobing() {
        // With flashes off nothing changes over time; at full it never beats 3 times a second.
        for tell in [Tell::Windup(0.4), Tell::Vulnerable] {
            for cb in [false, true] {
                let s = series(tell, 0.0, cb);
                assert!(s.iter().all(|l| *l == s[0]), "{tell:?} cb={cb}");
                let s = series(tell, 1.0, cb);
                let dips = s
                    .windows(3)
                    .filter(|w| w[1].strength < w[0].strength && w[1].strength <= w[2].strength)
                    .count();
                assert!(dips <= 12, "{tell:?}: {dips} dips in 4 s");
            }
        }
    }

    #[test]
    fn colourblind_option_changes_hue_and_pattern() {
        for tell in [Tell::Windup(0.4), Tell::Vulnerable] {
            let (a, b) = (look(tell, 0.0, 1.0, false), look(tell, 0.0, 1.0, true));
            assert_ne!(a.color, b.color);
            assert_ne!(a.dash > 0.0, b.dash > 0.0, "{tell:?}");
        }
        // Wind-up and opening differ in hue (blue against orange) and pattern in that mode too.
        let w = look(Tell::Windup(0.4), 0.0, 1.0, true);
        let v = look(Tell::Vulnerable, 0.0, 1.0, true);
        assert!(w.color[0] > w.color[2] && v.color[2] > v.color[0]);
        assert!(w.dash > 0.0 && v.dash == 0.0 && w.ring_px > v.ring_px);
    }
}
