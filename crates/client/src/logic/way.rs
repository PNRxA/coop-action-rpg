//! How strong the foes of a place are, said where one chooses the way, and what fits somebody whom the
//! story leads further up than they can go yet.

use std::collections::BTreeSet;

use super::bounties::{Goal, kind_plural};
use super::character::Character;
use super::party::far_above;
use super::quests::data::{ObjKind, QuestCatalog, QuestDef, QuestKind};
use super::quests::places::leads_to;
use super::quests::state::{QuestSave, QuestWorld};
use super::world::{WorldDef, on_map};
use super::zone::ZoneDef;

/// The level of a zone's foes, as dark as the world is now. None: nobody to fight lives there.
pub fn foes(z: &ZoneDef) -> Option<u16> {
    (z.miniboss.is_some() || !z.enemy_spawns().is_empty()).then(|| super::dusk::foe_level(&z.id))
}

/// By its name on the map: "14", or "14!" far above somebody of Combat level `mine`.
pub fn level(z: &ZoneDef, mine: u16) -> Option<String> {
    let f = foes(z)?;
    let far = if far_above(f, mine) { "!" } else { "" };
    Some(format!("{f}{far}"))
}

/// In the map's list: "Hollow Drop 14", or "Hollow Drop 14!" far above somebody of Combat level `mine`.
pub fn on_chart(z: &ZoneDef, mine: u16) -> String {
    level(z, mine).map_or(z.name.clone(), |l| format!("{} {l}", z.name))
}

/// In a list: "Hollow Drop (foes 14)", or "Hollow Drop (foes 14!)" far above one.
pub fn in_list(z: &ZoneDef, mine: u16) -> String {
    match foes(z) {
        Some(f) if far_above(f, mine) => format!("{} (foes {f}!)", z.name),
        Some(f) => format!("{} (foes {f})", z.name),
        None => z.name.clone(),
    }
}

/// In a place's brackets: "Hollow Drop, foes 14!".
pub fn beside(z: &ZoneDef, mine: u16) -> String {
    in_list(z, mine).replace(" (", ", ").replace(')', "")
}

/// A line with [`in_list`] in it, for the ear.
pub fn aloud(line: &str) -> String {
    line.replace("!)", ", far above you)")
        .replace("(foes ", "(foes level ")
        .replace(", foes ", ", foes level ")
}

/// In a sentence, and for the ear: "Hollow Drop, foes level 14, far above your 3".
pub fn in_words(z: &ZoneDef, mine: u16) -> String {
    match foes(z) {
        Some(f) if far_above(f, mine) => {
            format!("{}, foes level {f}, far above your {mine}", z.name)
        }
        Some(f) => format!("{}, foes level {f}", z.name),
        None => z.name.clone(),
    }
}

/// Somebody on their way through the story.
pub struct Traveller<'a> {
    pub cat: &'a QuestCatalog,
    pub q: &'a QuestSave,
    pub w: &'a dyn QuestWorld,
    pub world: &'a WorldDef,
    /// Zones they have been to.
    pub been: &'a BTreeSet<String>,
    pub level: u16,
    /// Hunts they have taken: the goals still open.
    pub hunts: Vec<Goal>,
    /// Nobody else is in the zone.
    pub alone: bool,
}

/// The goals of the bounties `c` has taken and not done.
pub fn open_hunts(c: &Character) -> Vec<Goal> {
    let open = c.econ.bounties.iter().filter(|b| !b.done(c));
    open.map(|b| b.goal.clone()).collect()
}

impl Traveller<'_> {
    /// Of `zones`, the one with the foes nearest to what one can take, if they fit. With how far off.
    fn fitting(&self, zones: &[String]) -> Option<(u16, &ZoneDef)> {
        zones
            .iter()
            .filter_map(|z| self.world.zone(z))
            .filter_map(|z| Some((foes(z)?, z)))
            .filter(|(f, _)| !far_above(*f, self.level))
            // (Two levels above one is a good place to learn.)
            .map(|(f, z)| (f.abs_diff(self.level + 2), z))
            .min_by(|a, b| (a.0, &a.1.id).cmp(&(b.0, &b.1.id)))
    }

    /// The step of `d` one is at, or its first, is a fight that fits: where.
    fn fight(&self, d: &QuestDef) -> Option<(u16, &ZoneDef)> {
        let p = self.q.active.get(&d.id);
        let step = d.steps.get(p.map_or(0, |p| p.step))?;
        let counts = |i: usize| p.and_then(|p| p.counts.get(i).copied()).unwrap_or(0);
        let mut open = (step.objectives.iter().enumerate())
            .filter(|(i, o)| !o.optional && counts(*i) < o.count)
            .map(|(_, o)| &o.kind);
        let fights = open.clone().any(|k| matches!(k, ObjKind::Kill { .. }));
        let company = open.any(|k| {
            matches!(
                k,
                ObjKind::Kill {
                    with_ally: true,
                    ..
                } | ObjKind::Combo
            )
        });
        if !fights || (company && self.alone) || p.is_some_and(|p| p.failed) {
            return None;
        }
        self.fitting(&leads_to(
            self.cat, self.q, self.w, self.world, self.been, &d.id,
        ))
    }

    /// Of some quests the one whose fight fits best.
    fn best<'q>(&self, of: Vec<&'q QuestDef>) -> Option<(u16, &'q QuestDef, &ZoneDef)> {
        of.into_iter()
            .filter_map(|d| self.fight(d).map(|(n, z)| (n, d, z)))
            .min_by(|a, b| (a.0, &a.1.id).cmp(&(b.0, &b.1.id)))
    }

    /// One thing that fits now, if the followed quest leads more than [`FAR_ABOVE`](super::party::FAR_ABOVE) levels up: a quest one has, a
    /// hunt one has taken, a quest somebody offers, or a place to fight at. One of them, the same as long as nothing changes.
    pub fn meanwhile(&self) -> Option<String> {
        if self.q.onboarding(self.cat) {
            return None;
        }
        let followed = self.q.followed(self.cat)?;
        let goal = leads_to(self.cat, self.q, self.w, self.world, self.been, &followed);
        let mut levels = goal
            .iter()
            .filter_map(|z| self.world.zone(z))
            .filter_map(foes)
            .peekable();
        levels.peek()?;
        if levels.any(|f| !far_above(f, self.level)) {
            return None;
        }
        let have = self.q.active.keys().filter(|id| **id != followed);
        if let Some((_, d, z)) = self.best(have.filter_map(|id| self.cat.quest(id)).collect()) {
            return Some(format!("{}, {}", d.name, z.name));
        }
        for g in &self.hunts {
            if let Goal::Defeat { kind, .. } = g {
                let mut at = super::bestiary::homes(self.world, kind);
                at.retain(|z| self.been.contains(z));
                if let Some((_, z)) = self.fitting(&at) {
                    return Some(format!("your hunt for {}, {}", kind_plural(kind), z.name));
                }
            }
        }
        let asked = self.cat.quests.values().filter(|d| {
            d.kind == QuestKind::Side
                && !self.q.is_active(&d.id)
                && !self.q.is_done(&d.id)
                && (d.available.as_ref()).is_some_and(|c| self.q.check(self.cat, c, self.w))
        });
        if let Some((_, d, _)) = self.best(asked.collect()) {
            let who = self.cat.npc(&d.giver).map_or("", |n| n.name.as_str());
            return Some(format!("{}, a quest of {who}", d.name));
        }
        let places: Vec<String> = (self.been.iter())
            .filter(|z| on_map(z) && !self.arena(z))
            .cloned()
            .collect();
        let (_, z) = self.fitting(&places)?;
        Some(format!("train in {}", in_words(z, self.level)))
    }

    /// Where a boss waits: no place to train at.
    fn arena(&self, zone: &str) -> bool {
        let boss = |k: &str| {
            super::enemy_ai::catalog()
                .by_name(k)
                .is_some_and(super::enemy_ai::EnemyDef::is_boss)
        };
        let z = self.world.zone(zone);
        z.is_some_and(|z| z.enemy_spawns().iter().any(|(k, _)| boss(k)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::quests::quests;

    struct Nobody;
    impl QuestWorld for Nobody {
        fn skill_level(&self, _: &str) -> u16 {
            1
        }
        fn item_count(&self, _: u16) -> u32 {
            0
        }
        fn take_items(&mut self, _: u16, _: u32) -> bool {
            false
        }
        fn boss_defeated(&self, _: &str) -> bool {
            false
        }
        fn coins(&self) -> u32 {
            0
        }
        fn zone(&self) -> &str {
            "hub"
        }
        fn tile_pos(&self) -> (f32, f32) {
            (0.0, 0.0)
        }
        fn allies_here(&self) -> usize {
            0
        }
        fn now(&self) -> u64 {
            0
        }
        fn discovered(&self, _: crate::logic::quests::data::DiscoverWhat, _: Option<&str>) -> u32 {
            0
        }
    }

    fn levels() -> WorldDef {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../godot/levels");
        WorldDef::load_dir(&dir).unwrap_or_else(|e| panic!("{}", e.join("\n")))
    }

    /// Somebody at the first step of main quest `id`, the ones before it done.
    fn at(id: &str) -> QuestSave {
        let cat = quests();
        let mut q = QuestSave::default();
        let here = cat.quest(id).unwrap();
        for d in cat.quests.values() {
            if d.is_main() && (d.act, d.order) < (here.act, here.order) {
                q.done.insert(d.id.clone());
            }
        }
        q.start(cat, id, &mut Nobody);
        q.tracked = Some(id.to_owned());
        q
    }

    fn line(
        q: &QuestSave,
        world: &WorldDef,
        been: &[&str],
        level: u16,
        hunts: &[Goal],
    ) -> Option<String> {
        Traveller {
            cat: quests(),
            q,
            w: &Nobody,
            world,
            been: &been.iter().map(|z| (*z).to_owned()).collect(),
            level,
            hunts: hunts.to_vec(),
            alone: true,
        }
        .meanwhile()
    }

    #[test]
    fn a_place_says_how_strong_its_foes_are() {
        let w = levels();
        let drop = w.zone("hollow_drop").unwrap();
        assert_eq!(on_chart(drop, 3), "Hollow Drop 14!");
        assert_eq!(on_chart(drop, 6), "Hollow Drop 14");
        assert_eq!(in_list(drop, 3), "Hollow Drop (foes 14!)");
        assert_eq!(beside(drop, 3), "Hollow Drop, foes 14!");
        assert_eq!(
            in_words(drop, 3),
            "Hollow Drop, foes level 14, far above your 3"
        );
        assert_eq!(
            aloud("Travel: Hollow Drop (foes 14!)"),
            "Travel: Hollow Drop (foes level 14, far above you)"
        );
        // Nobody to fight, nothing to say.
        assert_eq!(on_chart(w.zone("hub").unwrap(), 1), "Lanternrest");
        assert_eq!(in_list(w.zone("lantern_quay").unwrap(), 1), "Lantern Quay");
        // Who can train no further isn't warned.
        assert_eq!(
            on_chart(w.zone("clock_case").unwrap(), 50),
            "The Clock Case 72"
        );
    }

    #[test]
    fn something_fits_while_the_story_leads_too_far_up() {
        let w = levels();
        let q = at("down_the_hollow");
        let been = ["hub", "mossgate_walk", "rootwound", "sunken_belfry"];
        // Near enough: no word.
        assert_eq!(line(&q, &w, &been, 14, &[]), None);
        // Too far: what somebody offers.
        let said = line(&q, &w, &been, 3, &[]).unwrap();
        assert_eq!(said, "Grub Cull, a quest of Warden Hask");
        assert_eq!(
            line(&q, &w, &been, 3, &[]).unwrap(),
            said,
            "it stays the same"
        );
        // A hunt one has taken comes before that, a quest one has before both.
        let hunt = [Goal::Defeat {
            kind: "shellgrub".into(),
            count: 8,
        }];
        assert_eq!(
            line(&q, &w, &been, 3, &hunt).unwrap(),
            "your hunt for Shellgrubs, Rootwound Terrace"
        );
        let mut has = q.clone();
        has.start(quests(), "grub_cull", &mut Nobody);
        has.tracked = Some("down_the_hollow".into());
        assert_eq!(
            line(&has, &w, &been, 3, &hunt).unwrap(),
            "Grub Cull, Rootwound Terrace"
        );
        // Nothing else left: a place one knows.
        let mut idle = q.clone();
        idle.done.extend(
            quests()
                .quests
                .values()
                .filter(|d| !d.is_main())
                .map(|d| d.id.clone()),
        );
        assert_eq!(
            line(&idle, &w, &been, 3, &[]).unwrap(),
            "train in Rootwound Terrace, foes level 5"
        );
        // The tutorial is left alone, and so is whoever follows something near.
        assert_eq!(line(&at("moss_and_teeth"), &w, &["hub"], 1, &[]), None);
        has.tracked = Some("grub_cull".into());
        assert_eq!(line(&has, &w, &been, 3, &hunt), None);
    }

    /// Along the whole story, at every level: never a place as far above one, and always short.
    #[test]
    fn what_it_names_is_always_within_reach() {
        let w = levels();
        let mut told = 0;
        for d in quests()
            .quests
            .values()
            .filter(|d| d.is_main() && !d.onboarding)
        {
            let q = at(&d.id);
            for level in (1..=50).step_by(7) {
                let known = |z: &&ZoneDef| foes(z).is_none_or(|f| f <= level + 12);
                let been: Vec<&str> = w
                    .zones
                    .values()
                    .filter(known)
                    .map(|z| z.id.as_str())
                    .collect();
                let Some(l) = line(&q, &w, &been, level, &[]) else {
                    continue;
                };
                told += 1;
                assert!(l.len() <= 64, "{l}");
                let named = w.zones.values().filter(|z| l.contains(&z.name));
                for z in named {
                    assert!(
                        foes(z).is_some_and(|f| !far_above(f, level)),
                        "{}: {l} at {level}",
                        d.id
                    );
                }
            }
        }
        assert!(told > 60, "{told}");
    }
}
