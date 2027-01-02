//! Test hooks of the lamps of one's own (docs/OWN_LAMPS.md#tests).
//!
//! | Flag | Effect |
//! |---|---|
//! | `--lamp-bot[=1,3]` | Set down beside the dead posts of the zone (or only these), mends each, builds and dresses a lamp |
//! | `--lamp-idle` | With it: only looks on, but is set down at the first of them |
//! | `--lamp-help` | With it: does one thing about a post, then leaves the rest to the others |
//! | `--lamp-warm` | Warms its hands at every lamp of others here |
//! | `--lamp-share` | Hangs something on a lamp one was asked to share |
//! | `--lamp-wait=N` | Begins only when N players are here |
//! | `--lamp-hurt` | With it: takes a blow in the middle of building |
//! | `--lamp-quit` | Quits when there is nothing left to do |
//! | `--lamp-pilot[=1,3]` | With `--pilot --prof-bot`: a player's keys put right the zone's posts one after another (set down beside each), and say how long each took |
//! | `--lamp-parade[=N]` | So many made-up lamps in a row where one comes in; `0`: one on every post of the zone (pictures, measuring) |

use std::collections::BTreeMap;

use coop_protocol::{Lamp, LampDesign, LampKeeper, PublicId};
use coop_sim::lamps::work::{EMPTY, MENDED, ROUSED};
use coop_sim::lamps::{Post, Reason, posts_in};
use godot::prelude::*;

use super::lamps::{Pick, whose, whose_name};
use super::{Game, Session};
use crate::logic::lamps::parts::Kind;
use crate::logic::math::V2;
use crate::logic::pilot::haul::Does;
use crate::logic::pilot::{Fight, Keys, Order};
use crate::logic::zone::{Cell, TILE, ZoneDef};

pub(super) struct LampBot {
    /// (`Some` of none: all of them.)
    posts: Option<Vec<u8>>,
    idle: bool,
    help: bool,
    warm: bool,
    share: bool,
    wait: usize,
    quit: bool,
    hurt: bool,
    parade: Option<usize>,
    /// Posts a player's keys are still to put right; the one in hand, and for how long (s).
    play: Option<Vec<u8>>,
    at: Option<(u8, f32)>,
    t: f32,
    placed: bool,
    calm: f32,
    step: usize,
}

fn arg(name: &str) -> Option<String> {
    let all = crate::nodes::args();
    all.into_iter().find_map(|a| {
        let (k, v) = a.split_once('=').unwrap_or((a.as_str(), ""));
        (k == name).then(|| v.to_owned())
    })
}

impl LampBot {
    pub fn from_args() -> Self {
        let num = |n: &str| arg(n).and_then(|v| v.parse().ok());
        Self {
            posts: arg("--lamp-bot").map(|v| v.split(',').filter_map(|p| p.parse().ok()).collect()),
            idle: arg("--lamp-idle").is_some(),
            help: arg("--lamp-help").is_some(),
            warm: arg("--lamp-warm").is_some(),
            share: arg("--lamp-share").is_some(),
            wait: num("--lamp-wait").unwrap_or(1),
            quit: arg("--lamp-quit").is_some(),
            hurt: arg("--lamp-hurt").is_some(),
            parade: arg("--lamp-parade").map(|v| v.parse().unwrap_or(5)),
            play: arg("--lamp-pilot").map(|v| match v.as_str() {
                "" => (1..=8).collect(),
                v => v.split(',').filter_map(|p| p.parse().ok()).collect(),
            }),
            at: None,
            t: 0.0,
            placed: false,
            calm: 0.0,
            step: 0,
        }
    }

    /// It stays where it sat down, whatever the fighting one would do.
    pub fn sits(&self) -> bool {
        self.posts.is_some() && !self.idle
    }

    /// The made-up posts of `--lamp-parade`, and what burns on them.
    pub fn parade(&self, z: &ZoneDef) -> Option<(Vec<Post>, BTreeMap<u8, Lamp>)> {
        let n = self.parade?;
        let cell = ((z.spawn.x / TILE) as i32, ((z.spawn.y - 1.0) / TILE) as i32);
        let stands = |x: i32| {
            let ground = (-3..4)
                .map(|d| cell.1 + d)
                .find(|y| z.cell(x, *y) == Cell::Air && z.cell(x, y + 1) != Cell::Air)?;
            Some((x, ground))
        };
        let row = (0..40).flat_map(|i| [cell.0 + 5 * i + 2, cell.0 - 5 * i - 3]);
        // (None: on the posts there are.)
        let made: Vec<Post> = (row.filter_map(stands).take(n).enumerate())
            .map(|(i, cell)| Post {
                id: i as u8 + 1,
                cell,
                why: Reason::Crooked,
                places: Vec::new(),
            })
            .collect();
        let posts = if n == 0 {
            posts_in(&z.id).to_vec()
        } else {
            made
        };
        let lamps = posts.iter().map(|p| {
            // (Foot, head, light, and what four keepers hung on it: all kinds of them, the first five for a picture.)
            const SHOWN: [(u8, u8, u8, [u8; 4], usize); 5] = [
                (3, 0, 0, [1, 2, 3, 4], 1),
                (1, 1, 2, [2, 3, 1, 4], 1),
                (0, 7, 1, [3, 1, 2, 4], 2),
                (2, 3, 3, [3, 2, 1, 4], 1),
                (7, 4, 4, [2, 3, 1, 4], 4),
            ];
            let i = p.id - 1;
            let turn = |n: u8, k: Kind| n % k.parts().len() as u8;
            let (foot, head, glass, hung, keepers) =
                SHOWN.get(usize::from(i)).copied().unwrap_or((
                    turn(i * 3, Kind::Foot),
                    turn(i * 5, Kind::Head),
                    turn(i, Kind::Glass),
                    [5, 7, 9, 11],
                    1 + usize::from(i % 4),
                ));
            let keeper = |k: usize| LampKeeper {
                who: PublicId(k as u64 + 1),
                name: ["Ada", "Bea", "Cy", "Dot"][k].to_owned(),
                hung: hung[k],
            };
            let lamp = Lamp {
                post: p.id,
                design: LampDesign {
                    foot,
                    head,
                    glass,
                    words: "Mind the third plank.".to_owned(),
                },
                keepers: (0..keepers).map(keeper).collect(),
                ..Default::default()
            };
            (p.id, lamp)
        });
        let lamps = lamps.collect();
        Some((posts, lamps))
    }
}

impl Game {
    pub(super) fn lamps_bot(&mut self, s: &mut Session, dt: f32) {
        let b = &mut s.lamps.bot;
        b.t -= dt;
        if b.posts.is_none() || b.t > 0.0 || s.zone.fade_active() || s.zone.awaiting_welcome {
            return;
        }
        s.lamps.bot.t = 0.4;
        if s.remotes.len() + 1 < s.lamps.bot.wait || !s.player.bind().alive() {
            return;
        }
        let zone = s.zone.zone_id.clone();
        let only = s.lamps.bot.posts.clone().unwrap_or_default();
        let mine = |p: &&Post| only.is_empty() || only.contains(&p.id);
        let posts: Vec<&'static Post> = posts_in(&zone).iter().filter(mine).collect();
        if s.lamps.bot.idle {
            if let Some(p) = posts.first().filter(|_| !s.lamps.bot.placed) {
                s.lamps.bot.placed = true;
                s.player.bind_mut().teleport(p.feet() + V2::new(20.0, 0.0));
            }
            return;
        }
        if s.lamps.dressing().is_some() {
            // (One of everything further on, then done.)
            let step = s.lamps.bot.step;
            s.lamps.bot.step += 1;
            if step == 2 && std::mem::take(&mut s.lamps.bot.hurt) {
                s.lamps.bot.step = 0;
                let x = s.player.bind().feet().x + 12.0;
                let took = s.player.bind_mut().take_damage(3, 0, x);
                godot_print!("[lamp] bot: a blow of {took:?}");
                return;
            }
            if step <= Kind::ALL.len() {
                self.strip_select(s, step);
                self.strip_step(s, 1);
            } else {
                s.lamps.bot.step = 0;
                self.strip_close(s, true);
            }
            return;
        }
        if s.lamps.busy() {
            return;
        }
        if s.lamps.bot.warm || s.lamps.bot.share {
            let me = self.lamps_me(s);
            let others = s
                .lamps
                .lamps
                .values()
                .filter(|l| l.keepers.iter().all(|k| k.who != me));
            let asked = |l: &&Lamp| l.asked.contains(&me);
            let share = s.lamps.bot.share;
            let next = others
                .filter(|l| share && asked(l) || !share && !s.lamps.warmed(&zone, l.post))
                .map(|l| l.post)
                .next();
            if share && next.is_none() {
                // (Whoever mends one asks those beside them.)
                let friend = s.remotes.values().next().map(|r| r.bind().feet());
                if let Some(at) = friend {
                    s.player.bind_mut().teleport(at);
                }
            }
            if let Some(post) = next {
                let p = posts_in(&zone).iter().find(|p| p.id == post);
                s.player.bind_mut().teleport(p.map_or(V2::ZERO, Post::feet));
                let pick = if share {
                    Pick::Hang(post)
                } else {
                    Pick::Warm(post)
                };
                self.lamps_menu_pick(s, pick);
                s.lamps.bot.calm = 0.0;
                return;
            }
        }
        let helped = s.lamps.bot.help;
        // (One lamp each in a zone of somebody else's world.)
        let me = self.lamps_me(s);
        let one = |l: &Lamp| l.keepers.first().is_some_and(|k| k.who == me);
        let has_one = s.net.is_some() && s.lamps.lamps.values().any(one);
        let open = posts.into_iter().find(|p| {
            !has_one && !s.lamps.lamps.contains_key(&p.id) && !(helped && s.lamps.has_helped(p.id))
        });
        let (Some(p), false) = (open, s.lamps.bot.warm || s.lamps.bot.share) else {
            s.lamps.bot.calm += 0.4;
            if s.lamps.bot.quit && s.lamps.bot.calm > 2.0 {
                godot_print!("[lamp] bot: done in {zone}");
                self.base().get_tree().quit();
            }
            return;
        };
        s.lamps.bot.calm = 0.0;
        let state = Self::post_state(s, p);
        let go = |s: &mut Session, at: V2| s.player.bind_mut().teleport(at);
        match p.why {
            _ if state >= MENDED => {
                go(s, p.feet());
                self.post_used(s, p);
                s.lamps.bot.t = 2.0;
            }
            Reason::Dry if s.lamps.can.is_none() => {
                go(s, p.place(0).unwrap_or(p.feet()));
                self.place_used(s, p, 0);
            }
            Reason::Choked => {
                let i = (0..3).find(|i| state & 1 << i == 0).unwrap_or(0);
                go(s, p.place(i).unwrap_or(p.feet()));
                self.place_used(s, p, i);
            }
            Reason::Nested if state == ROUSED => {}
            Reason::Named => {
                go(s, p.feet());
                self.lamps_menu_pick(s, Pick::Name(p.id, whose(&zone, p.id).0));
            }
            _ => {
                go(s, p.feet());
                self.post_used(s, p);
                if state == EMPTY {
                    s.lamps.bot.t = 1.0;
                }
            }
        }
    }

    /// What a player does about the posts here: the same keys, feet and blows as anybody's. (`None`: no such test.)
    pub(super) fn lamp_pilot(&mut self, s: &mut Session, dt: f32) -> Option<Does> {
        /// Nobody tries for longer than this (s).
        const ENOUGH: f32 = 240.0;
        s.lamps.bot.play.as_ref()?;
        let none = Some(Does::Keys(Keys::default()));
        let zone = s.zone.zone_id.clone();
        if let Some((post, t)) = s.lamps.bot.at {
            let p = posts_in(&zone).iter().find(|p| p.id == post)?;
            let t = t + dt;
            s.lamps.bot.at = Some((post, t));
            let done = s.lamps.dressing() == Some(post);
            if done || t > ENOUGH {
                let how = if done { "put right" } else { "GIVEN UP" };
                godot_print!(
                    "[lamp] played {zone}/{post} {}: {how} in {t:.1} s",
                    p.why.id()
                );
                self.strip_close(s, true);
                s.lamps.bot.at = None;
                return none;
            }
            if s.lamps.busy() {
                return none;
            }
            return Some(Does::Order(self.lamp_order(s, p)));
        }
        s.lamps.bot.t -= dt;
        if s.lamps.bot.t > 0.0 {
            return none;
        }
        s.lamps.bot.t = 1.0;
        let next = s.lamps.bot.play.as_mut().and_then(|l| {
            let here = |n: &u8| posts_in(&zone).iter().any(|p| p.id == *n);
            l.retain(here);
            (!l.is_empty()).then(|| l.remove(0))
        });
        match next.and_then(|n| posts_in(&zone).iter().find(|p| p.id == n)) {
            Some(p) => {
                s.player.bind_mut().teleport(p.feet());
                s.lamps.bot.at = Some((p.id, 0.0));
            }
            None => {
                godot_print!("[lamp] played: all of {zone}");
                self.base().get_tree().quit();
            }
        }
        none
    }

    fn lamp_order(&self, s: &Session, p: &Post) -> Order {
        let state = Self::post_state(s, p);
        let to = |at: V2, tap: u32| Order {
            go: Some((at, 6.0)),
            fight: Fight::Around(60.0),
            tap_up: Some(tap),
            ..Default::default()
        };
        // (What is done by now makes each Up a new one.)
        let n = u32::from(p.id) * 1000 + u32::from(state);
        match p.why {
            Reason::Dry if s.lamps.can.is_none() => {
                let at = s.lamps.lies(p).unwrap_or(p.feet());
                to(at, n + 300)
            }
            Reason::Choked => {
                let i = (0..3).find(|i| state & 1 << i == 0).unwrap_or(0);
                to(p.place(i).unwrap_or(p.feet()), n + 400 + i as u32)
            }
            Reason::Nested if state == ROUSED => Order {
                go: Some((p.feet(), 30.0)),
                fight: Fight::Near(p.feet(), 300.0),
                ..Default::default()
            },
            Reason::Named => {
                // (A look at all three, as somebody who doesn't know.)
                let i = (0..3).find(|i| !s.lamps.has_looked(p.id, *i));
                match i.and_then(|i| Some((i, p.place(i)?))) {
                    Some((i, at)) => to(at, n + 500 + i as u32),
                    None => Order {
                        menu: Some(whose_name(&s.zone.zone_id, p.id)),
                        ..to(p.feet(), n + 600)
                    },
                }
            }
            _ => to(p.feet(), n),
        }
    }
}
