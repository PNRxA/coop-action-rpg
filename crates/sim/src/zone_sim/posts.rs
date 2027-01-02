//! The dead lamp posts of a zone (docs/OWN_LAMPS.md): how far each is mended is a prop only the zone speaks for, so many
//! hands can work on one, and whoever comes late finds it as it stands. What lives in a nested one comes up like the guards
//! of a treasure chart. Who then builds what there is the world's affair.

use std::collections::BTreeMap;

use super::ZoneSim;
use crate::lamps::work::{Act, Comes, EMPTY, MENDED, ROUSED, done, sound};
use crate::lamps::{Post, post, post_of_prop, posts_in};
use crate::math::V2;
use coop_protocol::{EntityId, GameEvent, PlayerId};

/// Lodgers of a nest, before those for more players.
const LODGERS: u8 = 2;
/// Whom nobody has beaten for so long (s) moves out all the same: a nest asks for that much at most.
const PATIENCE: f32 = 45.0;
/// One that is so far off its nest (px) has had enough of it: nobody has to go and look for what fell down a shaft.
const STRAYS: (f32, f32) = (340.0, 120.0);

/// A nest whose lodgers are out.
struct Nest {
    post: u8,
    lodgers: Vec<EntityId>,
    t: f32,
}

#[derive(Default)]
pub struct Posts {
    nests: Vec<Nest>,
}

impl ZoneSim {
    /// Whether prop `id` is that of a post of this zone.
    pub(super) fn is_post(&self, id: &str) -> bool {
        post_of_prop(id).is_some_and(|n| post(&self.zone.id, n).is_some())
    }

    pub(super) fn post_ids(&self) -> Vec<String> {
        posts_in(&self.zone.id).iter().map(Post::prop).collect()
    }

    /// How the posts stood when the zone was left. Lodgers that were out are in again.
    pub(super) fn posts_from(&mut self, props: &BTreeMap<String, u8>) {
        for p in posts_in(&self.zone.id) {
            let id = p.prop();
            let state = sound(p.why, props.get(&id).copied().unwrap_or(0));
            if state == 0 {
                self.props.remove(&id);
            } else {
                self.props.insert(id, state);
            }
        }
    }

    fn post_set(&mut self, p: &Post, state: u8) {
        let id = p.prop();
        self.props.insert(id.clone(), state);
        if state == MENDED {
            self.log(format!("[lamp] post {} is mended ({})", p.id, p.why.id()));
        }
        self.say(GameEvent::PropChanged { id, state });
    }

    /// Somebody does something about a post.
    pub(super) fn post_worked(&mut self, from: PlayerId, n: u8, act: Act) {
        let Some(p) = post(&self.zone.id, n) else {
            return;
        };
        let state = self.props.get(&p.prop()).copied().unwrap_or(0);
        match done(p.why, state, act) {
            Comes::Nothing => {}
            Comes::Of(now) => self.post_set(p, now),
            Comes::Lodgers => {
                let up = self.dig_guards(p.feet(), LODGERS);
                self.log(format!(
                    "[lamp] #{} knocks at post {n}: {} come out",
                    from.0,
                    up.len()
                ));
                if up.is_empty() {
                    // (Nobody home, or too much going on.)
                    self.post_set(p, EMPTY);
                    return;
                }
                self.posts.nests.push(Nest {
                    post: n,
                    lodgers: up,
                    t: 0.0,
                });
                self.urgent = true;
                self.post_set(p, ROUSED);
            }
        }
    }

    pub(super) fn posts_tick(&mut self, dt: f32) {
        let mut over = Vec::new();
        for (i, n) in self.posts.nests.iter_mut().enumerate() {
            n.t += dt;
            let home = post(&self.zone.id, n.post).map_or(V2::ZERO, Post::feet);
            for id in &n.lodgers {
                let strays =
                    |at: V2| (at.x - home.x).abs() > STRAYS.0 || (at.y - home.y).abs() > STRAYS.1;
                if let Some(f) = self
                    .foes
                    .get_mut(id)
                    .filter(|f| f.alive() && strays(f.feet()))
                {
                    f.despawn();
                }
            }
            let up = |id: &EntityId| self.foes.get(id).is_some_and(|f| f.alive());
            if !n.lodgers.iter().any(up) || n.t > PATIENCE {
                over.push(i);
            }
        }
        for i in over.into_iter().rev() {
            let n = self.posts.nests.remove(i);
            for id in n.lodgers {
                if let Some(f) = self.foes.get_mut(&id).filter(|f| f.alive()) {
                    f.despawn();
                }
            }
            if let Some(p) = post(&self.zone.id, n.post) {
                self.post_set(p, EMPTY);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::Out;
    use super::super::dev::FIRST_ID;
    use super::super::scene::{fresh, heard, left, party, plays, stands};
    use super::*;
    use crate::lamps::{Reason, posts};

    /// A zone with a post that went out for `why`.
    fn with(why: Reason) -> (ZoneSim, &'static Post) {
        let mut all = posts()
            .iter()
            .flat_map(|(z, l)| l.iter().map(move |p| (z, p)));
        let (zone, p) = all.find(|(_, p)| p.why == why).expect("one of each");
        let mut z = fresh(zone, 0, 1_000, None);
        party(&mut z, 2);
        stands(&mut z, 1, p.feet());
        // (So that it knows that there are two.)
        let _ = plays(&mut z, 0.1);
        (z, p)
    }

    fn work(z: &mut ZoneSim, by: u32, p: &Post, act: Act) {
        let (what, arg) = act.wire();
        let post = p.id;
        z.hears(PlayerId(by), &GameEvent::LampWork { post, what, arg });
    }

    fn told(out: &[Out], p: &Post) -> Vec<u8> {
        let of = |e: &GameEvent| match e {
            GameEvent::PropChanged { id, state } if *id == p.prop() => Some(*state),
            _ => None,
        };
        heard(out).filter_map(of).collect()
    }

    #[test]
    fn two_mend_one_together_and_it_stays_mended() {
        let (mut z, p) = with(Reason::Choked);
        work(&mut z, 1, p, Act::Cut(0));
        work(&mut z, 2, p, Act::Cut(2));
        // (Nobody says for the zone how it stands.)
        let (id, state) = (p.prop(), MENDED);
        assert!(z.owns_prop(&id) && z.own_props().contains(&id));
        z.hears(PlayerId(2), &GameEvent::PropChanged { id, state });
        assert_eq!(told(&plays(&mut z, 0.1), p), [1, 5]);
        let mut z = left(&z);
        party(&mut z, 1);
        work(&mut z, 1, p, Act::Cut(1));
        assert_eq!(told(&plays(&mut z, 0.1), p), [MENDED]);
        assert_eq!(left(&z).props.get(&p.prop()), Some(&MENDED));
    }

    #[test]
    fn who_strays_has_had_enough() {
        let (mut z, p) = with(Reason::Nested);
        work(&mut z, 1, p, Act::Rouse);
        let _ = plays(&mut z, 0.2);
        for f in z.foes.range_mut(EntityId(FIRST_ID)..).map(|f| f.1) {
            f.body.feet.y -= STRAYS.1 * 2.0;
        }
        assert_eq!(told(&plays(&mut z, 0.2), p), [EMPTY]);
    }

    #[test]
    fn what_lives_in_it_comes_out_and_has_to_go() {
        let (mut z, p) = with(Reason::Nested);
        work(&mut z, 1, p, Act::Clear);
        work(&mut z, 1, p, Act::Rouse);
        work(&mut z, 2, p, Act::Rouse);
        assert_eq!(told(&plays(&mut z, 0.2), p), [ROUSED]);
        let up: Vec<EntityId> = z.foes.range(EntityId(FIRST_ID)..).map(|f| *f.0).collect();
        assert_eq!(up.len(), 3, "two, and one for the second player");
        // Left alone with them: they are in again.
        assert_eq!(left(&z).props.get(&p.prop()), None);
        for id in up {
            z.foes.get_mut(&id).unwrap().brain.mark_dead();
        }
        assert_eq!(told(&plays(&mut z, 0.2), p), [EMPTY]);
        work(&mut z, 2, p, Act::Clear);
        assert_eq!(told(&plays(&mut z, 0.1), p), [MENDED]);
    }

    #[test]
    fn nobody_is_heard_about_posts_there_are_not() {
        let (mut z, p) = with(Reason::Crooked);
        let _ = plays(&mut z, 0.1);
        for post in [0, 77, 255] {
            z.hears(
                PlayerId(1),
                &GameEvent::LampWork {
                    post,
                    what: 6,
                    arg: 0,
                },
            );
        }
        work(&mut z, 1, p, Act::Name);
        work(&mut z, 9, p, Act::Strike(2));
        let out = plays(&mut z, 0.1);
        assert!(heard(&out).all(|e| !matches!(e, GameEvent::PropChanged { .. })));
    }
}
