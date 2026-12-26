//! Companions in play (rules: `logic/companion`; design: docs/COMPANIONS.md): meeting them, bonding,
//! petting and calling, what each does for its owner, and other players' companions.
//!
//! The local companion's perk only ever touches what is this player's own (their drops, their copy
//! of a chest or a node), so nothing here is the zone's business. The only message is
//! `GameEvent::Companion`, for a petting or a call; how a companion looks is part of its owner's
//! `Appearance`, which the relay hands to whoever joins later.

use std::collections::{BTreeSet, HashMap};

use coop_protocol::{ClientMsg, GameEvent, PlayerId};
use godot::classes::Node2D;
use godot::prelude::*;

use super::{Game, Session};
use crate::logic::audio::ev;
use crate::logic::companion::{Act, Deed, Perk, Row, bond, perk};
use crate::logic::cosmetic_catalog::{self, Extra, catalog, extra_unlocked};
use crate::logic::interact::{Candidate, Source};
use crate::logic::math::V2;
use crate::logic::zone::TILE;
use crate::nodes::companion::Companion;
use crate::nodes::{audio, theme};

/// Stand still this long and the companion can be petted (Up)...
const PET_AFTER: f32 = 0.8;
/// ...and its prompt shows until then (it is always there: it need not say so for ever).
const PROMPT_UNTIL: f32 = 6.0;
/// How often drops, chests and the way on are looked at.
const LOOK_EVERY: f32 = 0.25;

/// Where the first companion waits (its quest's `reach` objective).
const TRAIL_QUEST: &str = "candle_ends";
const TRAIL_ZONE: &str = "mossgate_walk";
const TRAIL_END: (i32, i32) = (47, 18);

/// Companion state of a session.
#[derive(Default)]
pub(super) struct CompanionSession {
    /// "Up: pet Pip", while that is what Up does.
    pub prompt: Option<String>,
    /// The wax trail of the first quest, while it is there: all of it, and the one who waits.
    trail: Option<(Gd<Node2D>, Option<Gd<godot::classes::Sprite2D>>)>,
    /// Who the account had met when last looked (a new one is announced once).
    known: Option<BTreeSet<&'static str>>,
    known_t: f32,
    look_t: f32,
    /// Up pressed on the companion: a petting if it was only a tap.
    tap: crate::logic::companion::Tap,
    names_t: f32,
    /// Seconds until a petting counts again.
    pet_t: f32,
    /// Kills and harvests since the last rest that counted.
    since_rest: u32,
    /// Position of the drop it was sent for.
    fetching: Option<V2>,
    /// What the treasure nose chimed about, and when.
    chimed: HashMap<String, f32>,
    guide_t: f32,
    /// The guide points at this after it was called.
    ask_way: bool,
    /// Seconds after arriving somewhere until it greets its owner.
    greet_t: f32,
    /// It was asleep last tick (logged when that changes).
    asleep: bool,
    /// Pettings so far.
    pub pets: u32,
    /// Counters for tests (`[companion] ...` lines carry them).
    pub fetched: u32,
}

impl Game {
    /// Name the player knows companion `num` by.
    fn companion_called(&self, num: u8) -> String {
        let b = bond::record(self.acct(), num);
        if b.name.is_empty() {
            catalog().extra(Extra::Companion, num).map_or_else(
                || "your companion".to_owned(),
                |e| format!("the {}", e.name),
            )
        } else {
            b.name
        }
    }

    /// Takes companion `num` out (0: sends it home). Only one the account has met.
    pub(super) fn companion_take_out(&mut self, num: u8) -> bool {
        let known = self.companion_put_out(num);
        if known {
            self.companion_changed();
        }
        known
    }

    /// The character's look has companion `num` out from now on, the way the account keeps it
    /// (the caller shows and sends the new look). False if the account hasn't met it.
    pub(super) fn companion_put_out(&mut self, num: u8) -> bool {
        if num != 0 && bond::owned(self.acct(), num).is_none() {
            return false;
        }
        crate::logic::lend::lend(
            self,
            |g| &mut g.character.appearance.style,
            |g, style| bond::dress(g.account(), style, num),
        );
        let style = &self.character.appearance.style;
        godot_print!(
            "[companion] out: {num} name='{}' colour={} wears={} bond={}",
            style.companion_name,
            style.companion_colour,
            style.companion_wears,
            style.companion_bond
        );
        true
    }

    /// Changes the account's record of companion `num` (name, colour, accessory); if it is out it
    /// changes at once, for everyone.
    pub(super) fn companion_edit(&mut self, num: u8, f: impl FnOnce(&mut bond::Bond)) {
        let Some(e) = bond::owned(self.acct(), num) else {
            return;
        };
        let acct = self.account();
        f(acct.companions.entry(e.id.clone()).or_default());
        bond::sanitize(acct);
        if self.character.appearance.style.companion == num {
            crate::logic::lend::lend(
                self,
                |g| &mut g.character.appearance.style,
                |g, style| bond::dress(g.account(), style, num),
            );
        }
        self.companion_changed();
    }

    fn companion_changed(&mut self) {
        // (At once: with a menu open a solo game stands still, autosave and all.)
        self.econ_save();
        self.save_character_soon();
        if let Some(mut s) = self.session.take() {
            self.sync_character(&mut s);
            self.lodging_companion_changed(&mut s);
            self.session = Some(s);
        }
    }

    /// Brings the character's companion and the account's record of it together (a character is
    /// loaded, an outfit was put on).
    pub(super) fn companion_reconcile(&mut self) {
        let new = crate::logic::lend::lend(
            self,
            |g| &mut g.character,
            |g, c| {
                let acct = g.account();
                let before = acct.companions.len();
                bond::reconcile(acct, &mut c.appearance);
                acct.companions.len() != before
            },
        );
        if new {
            self.econ_mark_dirty();
        }
    }

    /// Test hook `--companion=...`: met and out before the session starts, so everyone sees it from
    /// the first moment.
    pub(super) fn companion_launch(&mut self) {
        let Some(want) = self.opts.companion.clone() else {
            return;
        };
        match want.apply(self.account()) {
            Ok(num) => {
                self.econ_save();
                self.companion_put_out(num);
            }
            Err(e) => godot_warn!("--companion: {e}"),
        }
    }

    /// One line about the companions here, for the console and tests: ours (how far from us, what
    /// it does), then everyone else's, as this client shows them.
    pub(super) fn companion_where(s: &Session) -> Vec<String> {
        let line = |who: &str, c: Option<Gd<Companion>>, feet: V2| match c {
            Some(c) => format!("{who}: {}", c.bind().describe(feet)),
            None => format!("{who}: nobody"),
        };
        let p = s.player.bind();
        let mut out = vec![format!(
            "{} fetched={} drops={} zone={}",
            line("mine", p.companion(), p.feet()),
            s.companions.fetched,
            s.rpg.pickups.len(),
            s.zone.zone_id
        )];
        out.extend(s.remotes.iter().map(|(id, r)| {
            let r = r.bind();
            line(&s.remote_name(*id), r.companion(), r.feet())
        }));
        out
    }

    /// Another player came, or changed their look: who follows them, as this client shows it.
    pub(super) fn companion_seen(s: &Session, id: PlayerId) {
        if let Some(r) = s.remotes.get(&id)
            && let Some(c) = r.bind().companion()
        {
            godot_print!(
                "[companion] {} has out: {}",
                s.remote_name(id),
                c.bind().looks()
            );
        }
    }

    /// The player did something with a companion out: they grow closer.
    pub(super) fn companion_deed(&mut self, s: &mut Session, deed: Deed) {
        let sess = &mut s.companions;
        match deed {
            Deed::Kill | Deed::Boss | Deed::Harvest => sess.since_rest += 1,
            Deed::Rest => {
                if std::mem::take(&mut sess.since_rest) < bond::REST_AFTER {
                    return;
                }
            }
            Deed::Pet => {
                if sess.pet_t > 0.0 {
                    return;
                }
                sess.pet_t = bond::PET_EVERY;
            }
            Deed::Zone | Deed::Quest => {}
        }
        self.companion_bond(s, deed.bond());
    }

    /// Adds bond to the companion that is out.
    pub(super) fn companion_bond(&mut self, s: &mut Session, xp: u32) {
        let num = self.character.appearance.style.companion;
        let Some(e) = bond::owned(self.acct(), num) else {
            return;
        };
        let b = self.account().companions.entry(e.id.clone()).or_default();
        let levels = b.add(xp);
        self.econ_mark_dirty();
        if levels.is_empty() {
            return;
        }
        let who = self.companion_called(num);
        for l in levels {
            godot_print!("[companion] bond {} level {l}", e.id);
            s.rpg.hud.push(
                &format!(
                    "Bond with {who}: {l} ({})",
                    bond::level_brings(e, l).join(", ")
                ),
                theme::COL_ACCENT,
            );
        }
        audio::play(ev::COSMETIC_UNLOCK);
        crate::logic::lend::lend(
            self,
            |g| &mut g.character.appearance.style,
            |g, style| bond::dress(g.account(), style, num),
        );
        self.sync_character(s);
        self.companion_act(s, Act::Cheer);
    }

    /// Our companion does something everyone sees.
    fn companion_act(&mut self, s: &mut Session, act: Act) {
        if let Some(mut c) = s.player.bind().companion() {
            c.bind_mut().act(act);
            s.send(ClientMsg::Event(GameEvent::Companion { act: act as u8 }));
        }
    }

    pub(super) fn companion_on_event(&mut self, s: &mut Session, from: PlayerId, act: u8) {
        let Some(act) = Act::from_wire(act) else {
            return;
        };
        let Some(c) = s.remotes.get(&from).and_then(|r| r.bind().companion()) else {
            return;
        };
        let mut c = c;
        // (Hidden ones are silent, too.)
        if c.is_visible() {
            c.bind_mut().act(act);
        }
        godot_print!("[companion] {}'s: {act:?}", s.remote_name(from));
    }

    /// Something good for everyone to see happened to a player: their companion is happy too.
    pub(super) fn companion_cheer(s: &mut Session, who: Option<PlayerId>) {
        let c = match who {
            None => s.player.bind().companion(),
            Some(id) => s.remotes.get(&id).and_then(|r| r.bind().companion()),
        };
        if let Some(mut c) = c {
            c.bind_mut().act(Act::Cheer);
        }
    }

    /// The emote wheel's "Call companion".
    pub(super) fn companion_call(&mut self, s: &mut Session) {
        if s.player.bind().companion().is_none() {
            s.toast(if bond::met(self.acct()) == 0 {
                "No companion yet (menu > Companions says where to look)"
            } else {
                "Nobody is out: pick a companion in the menu"
            });
            return;
        }
        if s.player.bind().companion().is_some_and(|c| !c.is_visible()) {
            s.toast("Asleep on its bed: let it be");
            return;
        }
        self.companion_act(s, Act::Called);
        s.companions.ask_way = true;
        godot_print!("[companion] called");
    }

    /// A quest brought a companion the account already has (another character's first one): it comes
    /// along with this character too, if nobody else does.
    pub(super) fn companion_again(&mut self, s: &mut Session, id: &str) {
        let Some(e) = catalog().companions.iter().find(|e| e.id == id) else {
            return;
        };
        if self.character.appearance.style.companion != 0 || !self.companion_put_out(e.num) {
            return;
        }
        let who = self.companion_called(e.num);
        s.rpg
            .hud
            .push(&format!("{who} comes along"), theme::COL_ACCENT);
        audio::play(ev::COMPANION_FOUND);
        self.save_character_soon();
        self.sync_character(s);
        self.companion_act(s, Act::Cheer);
    }

    /// Its owner pets it.
    pub(super) fn companion_pet(&mut self, s: &mut Session) {
        self.companion_act(s, Act::Petted);
        s.companions.pets += 1;
        godot_print!("[companion] petted");
        self.deeds_petted();
        self.companion_deed(s, Deed::Pet);
    }

    /// Our companion as something Up can act on: only when we stand still, out of a fight.
    /// (`logic::interact`: it only wins when nothing else is in reach.)
    pub(super) fn companion_candidates(&self, s: &Session, cands: &mut Vec<Candidate>) {
        if self.opts.bot || s.enc.boss_active || s.time - s.combat.last_fight_t < 4.0 {
            return;
        }
        let Some(c) = s.player.bind().companion() else {
            return;
        };
        let c = c.bind();
        if c.base().is_visible() && c.owner_still() > PET_AFTER && !c.on_errand() {
            // (Its place beside us is near enough; a flier hovers above it.)
            let feet = s.player.bind().feet();
            if s.enemies.values().any(|e| e.bind().threatens(feet)) {
                return;
            }
            cands.push(Candidate::new(Source::Companion, 0, feet, 24.0));
        }
    }

    // -- each tick ------------------------------------------------------------------------------

    pub(super) fn companions_tick(&mut self, s: &mut Session, dt: f32) {
        // Other players' companions: names go with their nameplates, or nothing at all.
        if let Some((_, Some(sp))) = &mut s.companions.trail {
            let frame = (s.time * Row::Idle.fps()) as i32 % 4;
            sp.set_frame(frame);
            for g in sp.get_children().iter_shared() {
                if let Ok(mut g) = g.try_cast::<godot::classes::Sprite2D>() {
                    g.set_frame(frame);
                }
            }
        }
        s.companions.names_t -= dt;
        if s.companions.names_t <= 0.0 {
            s.companions.names_t = 0.1;
            let mine = s.player.bind().companion();
            names_tick(mine, s.player.bind().feet(), s.remotes.values());
        }
        self.companion_news(s, dt);
        s.companions.pet_t = (s.companions.pet_t - dt).max(0.0);
        s.companions.guide_t = (s.companions.guide_t - dt).max(0.0);
        s.companions.prompt = None;
        let Some(mut c) = s.player.bind().companion() else {
            s.companions.fetching = None;
            return;
        };
        // Up is a direction, too: only a tap of it pets, never aiming or slashing upwards.
        let mine = s.interact.of(Source::Companion).is_some();
        let input = godot::classes::Input::singleton();
        let weapon = input.is_action_pressed("attack")
            || input.is_action_pressed("aim")
            || s.ranged.aiming()
            || s.magic.aiming()
            || s.player.bind().swing_age().is_some();
        let held = input.is_action_pressed("move_up");
        let longest = crate::logic::companion::TAP_SECS * crate::nodes::prefs::timing();
        if s.companions
            .tap
            .tick(mine && s.interact.pressed, held, weapon, longest, dt)
        {
            self.companion_pet(s);
        }
        if mine && c.bind().owner_still() < PROMPT_UNTIL && c.bind().row() != Row::Happy {
            let who = self.companion_called(self.character.appearance.style.companion);
            s.companions.prompt = Some(format!("Up: pet {who}"));
        }
        let asleep = c.bind().row() == Row::Sleep;
        if std::mem::replace(&mut s.companions.asleep, asleep) != asleep {
            let what = if asleep { "lies down" } else { "wakes" };
            let feet = s.player.bind().feet();
            godot_print!("[companion] {what}: {}", c.bind().describe(feet));
        }
        // (Shots and abilities don't show in the body's animation.)
        if s.time - s.combat.last_fight_t < 0.2 || s.ranged.aiming() || s.magic.aiming() {
            c.bind_mut().note_fight();
        }
        // It greets its owner after a journey.
        if s.companions.greet_t > 0.0 {
            s.companions.greet_t -= dt;
            let there = s.companions.greet_t <= 0.0;
            if there {
                godot_print!(
                    "[companion] in {}: {}",
                    s.zone.zone_id,
                    c.bind().describe(s.player.bind().feet())
                );
            }
            if there && self.character.appearance.style.companion_bond >= bond::GREET_LEVEL {
                c.bind_mut().act(Act::Called);
            }
        }
        // A fetched drop flies to its owner from here.
        if c.bind_mut().take_reached()
            && let Some(at) = s.companions.fetching.take()
        {
            let mut n = 0;
            for p in s
                .rpg
                .pickups
                .iter_mut()
                .filter(|p| (p.body.pos - at).length() < 14.0)
            {
                p.body.magnetised = true;
                n += 1;
            }
            if n > 0 {
                s.companions.fetched += n;
                godot_print!(
                    "[companion] fetched {n} drop(s) total={}",
                    s.companions.fetched
                );
            }
        }
        if !c.bind().on_errand() {
            s.companions.fetching = None;
        }
        s.companions.look_t -= dt;
        if s.companions.look_t > 0.0 || !s.player.bind().alive() || !c.is_visible() {
            return;
        }
        s.companions.look_t = LOOK_EVERY;
        let Some((perk, keen)) = bond::active_perk(&self.character.appearance.style) else {
            s.companions.ask_way = false;
            return;
        };
        match perk {
            Perk::Fetch => self.companion_fetch(s, &mut c, keen),
            Perk::Nose => Self::companion_nose(s, &mut c, keen),
            Perk::Guide => self.companion_guide(s, &mut c),
            Perk::Forage | Perk::Lamp => {}
        }
        s.companions.ask_way = false;
    }

    /// Announces what the account just met now instead of at the next look (the console's `grant`).
    pub(super) fn companion_news_now(&mut self, s: &mut Session) {
        s.companions.known_t = 0.0;
        self.companion_news(s, 0.0);
    }

    /// *Candle Ends*: wax drips along the Mossgate Walk and, at their end, whoever left them, for
    /// a character who is following the trail.
    fn companion_trail(&mut self, s: &mut Session) {
        let (x, y) = TRAIL_END;
        let want = s.zone.zone_id == TRAIL_ZONE
            && self
                .character
                .quests
                .active
                .get(TRAIL_QUEST)
                .is_some_and(|p| p.step == 0);
        if want == s.companions.trail.is_some() {
            return;
        }
        if let Some((mut n, _)) = s.companions.trail.take() {
            n.queue_free();
            return;
        }
        let Some(root) = &mut s.zone.root else { return };
        let mut trail = Node2D::new_alloc();
        trail.set_name("WaxTrail");
        for (i, tx) in (x + 3..s.level.width as i32 - 2).step_by(3).enumerate() {
            let at = V2::new(tx as f32 * TILE + (i * 5 % 9) as f32, (y - 1) as f32 * TILE);
            let Some(floor) = s.level.ground_below(at) else {
                continue;
            };
            // A flat drop with a brighter top, wider or narrower.
            let w = 5.0 + (i % 3) as f32;
            for (dy, h, w, c) in [
                (0.0, 1.0, w + 2.0, Color::from_rgb(0.80, 0.68, 0.48)),
                (-2.0, 2.0, w, Color::from_rgb(0.98, 0.91, 0.72)),
            ] {
                let mut r = godot::classes::ColorRect::new_alloc();
                r.set_color(c);
                // (Pale enough to follow in the dark.)
                r.set_material(&crate::nodes::lighting::unshaded_material());
                r.set_size(Vector2::new(w, h));
                r.set_position(Vector2::new((at.x - w / 2.0).round(), floor + dy));
                trail.add_child(&r);
            }
        }
        let feet = crate::logic::zone::cell_feet(x, y);
        let sprite = Companion::waiting("wickling").map(|mut sp| {
            sp.set_position(crate::nodes::gv(feet));
            // (Looking the way you come from.)
            trail.add_child(&sp);
            sp
        });
        trail.set_z_index(crate::nodes::zone_view::z::PROPS);
        root.add_child(&trail);
        godot_print!("[companion] a trail of wax in {TRAIL_ZONE}");
        s.companions.trail = Some((trail, sprite));
    }

    /// Announces companions the account has met since the last look, however they came (a quest, a
    /// boss, a drop, the forge, a friend's dev menu...).
    fn companion_news(&mut self, s: &mut Session, dt: f32) {
        s.companions.known_t -= dt;
        if s.companions.known_t > 0.0 {
            return;
        }
        s.companions.known_t = 0.5;
        self.companion_trail(s);
        let now: BTreeSet<&'static str> = catalog()
            .companions
            .iter()
            .filter(|e| extra_unlocked(self.acct(), Extra::Companion, e))
            .map(|e| e.id.as_str())
            .collect();
        let Some(before) = s.companions.known.replace(now.clone()) else {
            return;
        };
        let mut new = now.difference(&before).peekable();
        if new.peek().is_none() {
            return;
        }
        let mut last = 0;
        for id in new {
            let Some(e) = catalog().companions.iter().find(|e| e.id == *id) else {
                continue;
            };
            godot_print!("[companion] met {id}");
            s.rpg.hud.push(
                &format!("New companion: {}! (menu > Companions)", e.name),
                theme::COL_ACCENT,
            );
            last = e.num;
        }
        audio::play(ev::COMPANION_FOUND);
        self.econ_save();
        // It comes along at once unless someone else already does.
        let out = self.character.appearance.style.companion;
        if bond::owned(self.acct(), out).is_none() && self.companion_put_out(last) {
            self.save_character_soon();
            self.sync_character(s);
            self.companion_act(s, Act::Cheer);
        }
    }

    fn companion_fetch(&self, s: &mut Session, c: &mut Gd<Companion>, keen: bool) {
        if s.companions.fetching.is_some() || s.time - s.combat.last_fight_t < 2.0 {
            return;
        }
        let feet = s.player.bind().feet();
        let ready: Vec<V2> = s
            .rpg
            .pickups
            .iter()
            .filter(|p| p.body.delay <= 0.0 && p.body.grounded && !p.body.magnetised)
            .filter(|p| !p.discarded)
            // (With a full bag it would bring the same thing for ever.)
            .filter(|p| match &p.drop {
                crate::logic::loot::Drop::Item(it) => self.character.bag.can_fit(it),
                _ => true,
            })
            .map(|p| p.body.pos)
            .collect();
        let magnet = s
            .rpg
            .pickups
            .first()
            .map_or(crate::logic::pickups::MAGNET_RADIUS, |p| p.body.magnet);
        let solids = &s.level.solids;
        let clear = |a: V2, b: V2| {
            let n = ((b - a).length() / 6.0).ceil().max(1.0);
            (1..n as i32).all(|i| {
                let p = a + (b - a) * (i as f32 / n);
                let p = p - V2::new(0.0, 5.0);
                !solids.iter().any(|r| r.contains(p))
            })
        };
        if let Some(i) = perk::fetch_target(feet, magnet, keen, ready.iter().copied(), clear)
            && c.bind_mut().send(ready[i])
        {
            s.companions.fetching = Some(ready[i]);
        }
    }

    fn companion_nose(s: &mut Session, c: &mut Gd<Companion>, keen: bool) {
        let feet = s.player.bind().feet();
        let near = |p: V2| {
            let d = p - feet;
            // (Flat: a floor up or down is a different place.)
            (d.x * d.x + d.y * d.y * 4.0).sqrt()
        };
        let reach = perk::nose_reach(keen);
        let chest = s.zone.props.as_ref().and_then(|props| {
            props
                .chests()
                .filter(|(.., open)| !open)
                .map(|(id, p, _)| (id.to_owned(), p))
                .filter(|(_, p)| near(*p) < reach)
                .min_by(|a, b| near(a.1).total_cmp(&near(b.1)))
        });
        let secret = s
            .zone
            .secrets
            .hidden_spots()
            .map(|(i, p)| (format!("{}#{i}", s.zone.zone_id), p))
            .filter(|(_, p)| near(*p) < reach * 0.7)
            .min_by(|a, b| near(a.1).total_cmp(&near(b.1)));
        let Some((id, at)) = chest.into_iter().chain(secret).find(|(id, _)| {
            s.companions
                .chimed
                .get(id)
                .is_none_or(|t| s.time - t > perk::NOSE_AGAIN)
        }) else {
            return;
        };
        let spot = perk::guide_spot(feet, at);
        if c.bind_mut().send(spot) {
            godot_print!("[companion] nose: {id}");
            s.companions.chimed.insert(id, s.time);
            audio::play_at(ev::COMPANION_NOSE, spot);
            s.combat
                .fx
                .bind_mut()
                .play("pickup_sparkle", "", spot - V2::new(0.0, 10.0), 1.0);
        }
    }

    fn companion_guide(&mut self, s: &mut Session, c: &mut Gd<Companion>) {
        let asked = s.companions.ask_way;
        let still = c.bind().owner_still();
        if !asked && (s.companions.guide_t > 0.0 || !(perk::GUIDE_AFTER..20.0).contains(&still)) {
            return;
        }
        let (what, at) = match self.companion_way(s) {
            Some((what, Some(at))) => (what, at),
            Some((what, None)) => {
                if asked {
                    s.toast(format!("It is right here: {what}"));
                }
                return;
            }
            None => {
                if asked {
                    s.toast("Nothing to show the way to: track a quest that names a place");
                }
                return;
            }
        };
        let feet = s.player.bind().feet();
        let spot = perk::guide_spot(feet, at);
        if c.bind_mut().send(spot) {
            s.companions.guide_t = perk::GUIDE_AGAIN;
            c.bind().chirp();
            s.combat
                .fx
                .bind_mut()
                .play("pickup_sparkle", "", spot - V2::new(0.0, 10.0), 1.0);
            godot_print!("[companion] shows the way: {what}");
            if asked {
                s.toast(format!("This way: {what}"));
            }
        }
    }

    /// Where the tracked quest wants us, as a place in this zone: whoever or whatever it names
    /// here, else the passage that leads towards it.
    fn companion_way(&mut self, s: &Session) -> Option<(String, Option<V2>)> {
        let cat = crate::logic::quests::quests();
        let world = &s.zone.world;
        let (def, goals) = self.with_quests(s, |q, w| {
            let id = q.tracked.clone().or_else(|| q.pick_tracked(cat))?;
            let mut goals = q.goal_places(cat, &id);
            // Where the people it names are, as this character's story has it.
            for g in &mut goals {
                if let Some(n) = &g.npc {
                    let appear = cat.npc(n).map(|d| &d.appear);
                    g.homes = world
                        .zones
                        .values()
                        .filter(|z| {
                            z.objects.iter().any(
                                |o| matches!(&o.kind, crate::logic::zone::ObjKind::Npc(id) if id == n),
                            ) && appear
                                .and_then(|a| a.get(&z.id))
                                .is_none_or(|c| q.check(cat, c, w))
                        })
                        .map(|z| z.id.clone())
                        .collect();
                }
            }
            Some((cat.quest(&id)?, goals))
        })?;
        // Someone or somewhere in this very zone.
        for g in &goals {
            if let Some(npc) = &g.npc
                && let Some(pos) = s.quests.npc_pos(npc)
            {
                return Some((def.name.clone(), Some(pos)));
            }
            if let Some(at) = g.at
                && g.homes.contains(&s.zone.zone_id)
            {
                return Some((def.name.clone(), Some(at)));
            }
        }
        // Somewhere about this zone (foes, a chest): no better than that.
        if goals.iter().any(|g| g.homes.contains(&s.zone.zone_id)) {
            return Some((def.name.clone(), None));
        }
        let exit = world.exit_towards(&s.zone.zone_id, |z| {
            goals.iter().any(|g| g.homes.iter().any(|h| h == z))
        })?;
        let to = world
            .zone(&exit.target_zone)
            .map_or("", |z| z.name.as_str());
        Some((format!("{} (by way of {to})", def.name), Some(exit.arrival)))
    }

    // -- where they come from -------------------------------------------------------------------

    /// A kill may leave a companion behind (`source` drop with `foes`).
    pub(super) fn companion_kill_drop(&mut self, s: &mut Session, kind: Option<&str>) {
        let Some(foe) = kind.and_then(|k| {
            crate::logic::enemy_ai::catalog()
                .kinds
                .iter()
                .find(|d| d.key == k)
        }) else {
            return;
        };
        let boss = foe.is_boss();
        let foe = foe.id;
        self.companion_deed(s, if boss { Deed::Boss } else { Deed::Kill });
        let biome = s.zone.zone().biome.id();
        let got = cosmetic_catalog::companion_drops(self.acct(), biome, foe)
            .find(|(_, pm)| s.rng.below(1000) < *pm)
            .map(|(id, _)| id);
        if let Some(id) = got {
            bond::grant(self.account(), id);
            self.econ_mark_dirty();
        }
    }

    /// A fish landed: something else may have held on to the line.
    pub(super) fn companion_catch(&mut self, s: &mut Session) {
        let biome = s.zone.zone().biome.id();
        let got = cosmetic_catalog::companion_catches(self.acct(), biome)
            .find(|(_, pm)| s.rng.below(1000) < *pm)
            .map(|(id, _)| id);
        if let Some(id) = got {
            bond::grant(self.account(), id);
            self.econ_mark_dirty();
        }
    }

    /// A harvest of our own node: bond, and perhaps one more (which counts for nobody else: quests,
    /// bounties and a world event's shared tally already have theirs).
    pub(super) fn companion_harvest(&mut self, s: &mut Session, item: u16) {
        self.companion_deed(s, Deed::Harvest);
        let Some((Perk::Forage, keen)) = bond::active_perk(&self.character.appearance.style) else {
            return;
        };
        let n = perk::forage_extra(keen, s.rng.below(100));
        if n == 0 {
            return;
        }
        let extra = crate::logic::items::Item::new(item, n);
        let label = extra.label();
        if self.character.add_item(extra).is_ok() {
            let who = self.companion_called(self.character.appearance.style.companion);
            s.rpg
                .hud
                .push(&format!("{label} (found by {who})"), theme::COL_ACCENT);
            godot_print!("[companion] foraged {label}");
            if let Some(mut c) = s.player.bind().companion() {
                c.bind_mut().act(Act::Called);
            }
        }
    }

    /// A new zone was built around us.
    pub(super) fn companions_zone_entered(&mut self, s: &mut Session) {
        crate::nodes::companion::set_ground(&s.level);
        s.companions.fetching = None;
        s.companions.ask_way = false;
        // (It went with the old zone.)
        s.companions.trail = None;
        s.companions.greet_t = 1.2;
    }
}

/// Other players' companions: whether they show at all, and whose name does. A name goes with its
/// owner's nameplate, and gives way to a nearer one it would run into (ours first).
pub(super) fn names_tick<'a>(
    mine: Option<Gd<Companion>>,
    feet: V2,
    others: impl Iterator<Item = &'a Gd<crate::nodes::remote_player::RemotePlayer>>,
) {
    let show = crate::nodes::prefs::others_companions();
    let mut taken: Vec<(f32, f32, f32)> = Vec::new();
    if let Some(c) = &mine {
        taken.extend(c.bind().name_spot());
    }
    let mut rest: Vec<(f32, Gd<Companion>)> = Vec::new();
    for r in others {
        let r = r.bind();
        let Some(mut c) = r.companion() else { continue };
        let mut b = c.bind_mut();
        b.set_wanted(show);
        if !show || !r.plate_shown() {
            b.set_named(false);
            continue;
        }
        let d = (b.feet() - feet).length();
        drop(b);
        rest.push((d, c));
    }
    rest.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, mut c) in rest {
        let spot = c.bind().name_spot();
        let free = spot.is_some_and(|(x, y, w)| {
            !taken
                .iter()
                .any(|(a, b, v)| (x - a).abs() < (w + v) / 2.0 + 3.0 && (y - b).abs() < 9.0)
        });
        if free {
            taken.extend(spot);
        }
        c.bind_mut().set_named(free);
    }
}

#[cfg(test)]
mod tests {
    /// The one who waits sits where the quest sends you.
    #[test]
    fn the_wax_trail_ends_at_the_quests_spot() {
        use crate::logic::quests::data::ObjKind;
        let q = crate::logic::quests::quests()
            .quest(super::TRAIL_QUEST)
            .expect("the first companion's quest");
        assert!(q.steps[0].objectives.iter().any(|o| matches!(
            &o.kind,
            ObjKind::Reach { zone, x, y, .. }
                if zone == super::TRAIL_ZONE && (*x, *y) == super::TRAIL_END
        )));
    }
}
