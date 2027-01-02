//! `--feel-log`: how a fight feels on this screen, measured frame by frame (`scripts/feel.sh`).
//!
//! - `[feel] dodge`: from the first frame on which a foe's warning shows to the first on which its strike can
//!   hurt; for a foe that shoots, to the first on which its shot can. `set`: how long the wind-up was said to be.
//! - `[feel] hit`: from a hit of ours to the first frame on which the foe flashes, is pushed, has a shorter
//!   bar, and from our last one until it is down (-: it wasn't within a second). `[feel] down`: it is down by our own count alone.
//! - `[feel] light`: a lamp or a clocked light comes or goes on this screen (`at`: Unix seconds, to compare screens).
//!   `[feel] fell`: our player lost the dust under it; `left`: how long that had yet to bear a frame before.
//!   `[feel] nothing`: a friend was shown standing on dust that wasn't there, for so long.

use std::cell::RefCell;
use std::collections::BTreeMap;

use coop_protocol::{EntityId, PlayerId};
use godot::prelude::*;

use super::Session;
use crate::logic::enemy_ai::Mode;
use crate::logic::math::V2;
use crate::nodes::enemy::EnemyNode;
use crate::nodes::projectiles::ShotKey;

/// A warning whose strike hasn't come this long after it went out was none (s).
const LATEST: f64 = 1.0;
/// A foe drawn this far from where it was, along the blow, has been pushed (px).
const PUSHED: f32 = 2.0;
/// Whoever is in the air so soon after standing on dust has lost it (s).
const LOST: f64 = 0.15;

struct Warning {
    since: f64,
    set: f32,
    /// What was left of it a frame ago.
    left: f32,
    attack: &'static str,
    /// The last frame it showed.
    shown: f64,
    struck: bool,
    shot: bool,
}

struct Blow {
    foe: EntityId,
    at: f64,
    /// Our last blow at it.
    last: f64,
    way: f32,
    from: V2,
    hp: i32,
    flash: Option<f64>,
    push: Option<f64>,
    bar: Option<f64>,
    down: Option<f64>,
}

#[derive(Default)]
struct Probe {
    warnings: BTreeMap<EntityId, Warning>,
    blows: Vec<Blow>,
    /// Shots that could hurt already.
    live: Vec<ShotKey>,
    /// Which lights were there; the dust our player stood on last: how long it had yet, and when that was.
    lights: Vec<bool>,
    stood: Option<(f32, f64)>,
    /// Friends on dust that isn't there: since when, and where they were.
    nothing: BTreeMap<PlayerId, (f64, V2)>,
}

thread_local! {
    static PROBE: RefCell<Option<Probe>> = RefCell::new(asked().then(Probe::default));
}

fn asked() -> bool {
    let args = godot::classes::Os::singleton().get_cmdline_user_args();
    args.as_slice().iter().any(|a| *a == "--feel-log")
}

/// A hit of ours lands on `foe` in this frame.
pub(super) fn hits(foe: EntityId, e: &EnemyNode, knock: V2, now: f64) {
    PROBE.with_borrow_mut(|p| {
        let Some(p) = p else { return };
        // (One at a time: the next one's flash would be taken for this one's.)
        if let Some(b) = p.blows.iter_mut().find(|b| b.foe == foe) {
            b.last = now;
        } else if e.alive() {
            p.blows.push(Blow {
                foe,
                at: now,
                last: now,
                way: knock.x.signum(),
                from: e.drawn(),
                hp: e.bar_hp(),
                flash: None,
                push: None,
                bar: None,
                down: None,
            });
        }
    });
}

/// `foe` goes down by our own count.
pub(super) fn down(foe: EntityId) {
    PROBE.with_borrow(|p| {
        if p.is_some() {
            godot_print!("[feel] down e={}", foe.0);
        }
    });
}

/// A frame is done: what it shows, and what can hurt from now on.
pub(super) fn frame(s: &Session, now: f64) {
    PROBE.with_borrow_mut(|p| {
        if let Some(p) = p {
            p.dodge(s, now);
            p.felt(s, now);
            p.dust(s, now);
        }
    });
}

impl Probe {
    fn dust(&mut self, s: &Session, now: f64) {
        let Some(d) = s.zone.props.as_ref().and_then(|p| p.daylight()) else {
            return;
        };
        let day = &d.day;
        self.lights.resize(day.lights().len(), false);
        for (i, was) in self.lights.iter_mut().enumerate() {
            let on = day.light_left(i) > 0.0;
            if std::mem::replace(was, on) != on {
                let (at, word) = (super::econ::cycle_clock(), if on { "on" } else { "off" });
                godot_print!("[feel] light i={i} {word} at={at:.3}");
            }
        }
        let me = s.player.bind();
        if let Some(left) = day.bears(me.feet()).filter(|_| me.on_floor()) {
            self.stood = Some((left, now));
        } else if let Some((left, at)) = self.stood.filter(|_| !me.on_floor()) {
            // (The body finds out some frames later. Jumped off is another thing.)
            self.stood = None;
            if me.velocity().y >= 0.0 && now - at < LOST {
                godot_print!("[feel] fell left={left:.3}");
            }
        }
        for (id, r) in &s.remotes {
            let at = r.bind().feet();
            let on = day.dust_at(at).is_some_and(|c| day.left(c) <= 0.0);
            let was = self.nothing.get(id).copied();
            let still = was.is_none_or(|(_, p)| (p.y - at.y).abs() < 0.5);
            if on && still {
                self.nothing.entry(*id).or_insert((now, at));
            } else if let Some((since, _)) = self.nothing.remove(id) {
                godot_print!("[feel] nothing secs={:.3}", now - since);
            }
        }
    }

    fn dodge(&mut self, s: &Session, now: f64) {
        for (id, e) in &s.enemies {
            let e = e.bind();
            let b = e.brain();
            let strikes = matches!(b.mode, Mode::Attack | Mode::Fall);
            let shows = e.winding_up() && !strikes;
            let w = self.warnings.get_mut(id);
            let (len, left) = e.warned();
            if let Some(w) = w {
                if b.alive() && strikes && !w.struck {
                    w.struck = true;
                    say("strike", *id, b.def.key.as_str(), w, now);
                }
                if shows && !w.struck && !w.shot {
                    w.shown = now;
                }
                // (Another one begins, or this one is long over.)
                let anew = shows && (left > w.left + 0.01 || w.struck);
                w.left = left;
                if anew || !b.alive() || now - w.shown > LATEST {
                    self.warnings.remove(id);
                }
            }
            if shows && !self.warnings.contains_key(id) {
                let w = Warning {
                    since: now,
                    set: len.max(b.t),
                    attack: b.n.name(),
                    left,
                    shown: now,
                    struck: false,
                    shot: false,
                };
                self.warnings.insert(*id, w);
            }
        }
        let live = s.enc.shots.iter_keys().filter(|k| {
            let shot = s.enc.shots.get(k);
            shot.is_some_and(|s| s.p.live())
        });
        let live: Vec<ShotKey> = live.copied().collect();
        for k in live.iter().filter(|k| !self.live.contains(k)) {
            let Some(shot) = s.enc.shots.get(k) else {
                continue;
            };
            let Some(e) = s.enemies.get(&shot.owner) else {
                continue;
            };
            if let Some(w) = self.warnings.get_mut(&shot.owner).filter(|w| !w.shot) {
                w.shot = true;
                say(
                    "shot",
                    shot.owner,
                    e.bind().brain().def.key.as_str(),
                    w,
                    now,
                );
            }
        }
        self.live = live;
    }

    fn felt(&mut self, s: &Session, now: f64) {
        self.blows.retain_mut(|b| {
            let after = now - b.at;
            let gone = match s.enemies.get(&b.foe) {
                None => true,
                Some(e) => {
                    let e = e.bind();
                    let set = |o: &mut Option<f64>, yes: bool| {
                        if yes && o.is_none() {
                            *o = Some(after);
                        }
                    };
                    set(&mut b.flash, e.brain().flashing());
                    set(&mut b.push, (e.drawn().x - b.from.x) * b.way >= PUSHED);
                    set(&mut b.bar, e.bar_hp() < b.hp);
                    if !e.alive() {
                        b.down = Some(now - b.last);
                    }
                    b.down.is_some()
                }
            };
            if !gone && after < LATEST {
                return true;
            }
            let ms = |t: Option<f64>| t.map_or("-".to_owned(), |t| format!("{:.0}", t * 1000.0));
            godot_print!(
                "[feel] hit e={} flash={} push={} bar={} down={}",
                b.foe.0,
                ms(b.flash),
                ms(b.push),
                ms(b.bar),
                ms(b.down)
            );
            false
        });
    }
}

fn say(what: &str, id: EntityId, kind: &str, w: &Warning, now: f64) {
    godot_print!(
        "[feel] dodge {what} e={} k={kind} {} secs={:.3} set={:.3}",
        id.0,
        w.attack,
        now - w.since,
        w.set
    );
}
