//! Treasure charts in play (docs/CHARTS.md): the chart in hand and its picture, the digging, the cache, and
//! friends who see and dig along. Rules are in `logic/charts`; guards are the zone's (`coop_sim::digs`).
//!
//! What goes over the wire is made of messages there are for other things: a chart is shown to a
//! friend as a trade offer that is none ([`charts::SHOWN`]), and what happens at the dig is said as
//! a hazard's id. Games that don't know charts pass over both.

use std::collections::{BTreeMap, BTreeSet};

use coop_protocol::{ClientMsg, GameEvent, PlayerId, TradeStep};
use coop_sim::digs::Said;
use godot::classes::image::Format;
use godot::classes::{CanvasLayer, Image, ImageTexture, Node2D, Texture2D};
use godot::prelude::*;

use super::professions::GameView;
use super::{Game, Session};
use crate::logic::assist;
use crate::logic::audio::ev;
use crate::logic::charts::friends::Friends;
use crate::logic::charts::places::Atlas;
use crate::logic::charts::sketch::{self, Art, Images, Pixels};
use crate::logic::charts::{self, CHART, Chart, Grade, Ground, SCRAP, SCRAPS, clue, gifts, loot};
use crate::logic::interact::{Candidate, Source};
use crate::logic::items::Item;
use crate::logic::loot::Drop;
use crate::logic::math::V2;
use crate::logic::movement::MoveInput;
use crate::logic::prof::data::{GameKind, prof};
use crate::logic::prof::minigame::{GameInput, Hit, MiniGame, Status};
use crate::logic::speech::Priority;
use crate::logic::zone::ZoneDef;
use crate::nodes::chart_hud::{ChartHud, ChartView};
use crate::nodes::sheet_sprite::{PROPS_MANIFEST, SheetSprite, manifest, texture};
use crate::nodes::zone_view::{biome_tiles, z};
use crate::nodes::{audio, gv, prefs, speech, theme};

/// A spade in the wrong place takes this long.
const PROBE: f32 = 0.75;
/// Up doesn't dig again for this long after a dig.
const LOCK: f32 = 0.5;
/// If the zone says nothing (its answer got lost), the cache lies open after this long.
const SILENCE: f32 = 1.5;
/// Guards nobody has beaten are gone after this long, if the zone doesn't say so (its patience, and a little).
const GIVE_UP: f32 = 250.0;
/// A cache waits this long for whoever is still on the way.
const CACHE_SECS: f32 = 300.0;
/// Index of the dig itself among [`Source::Dig`]'s candidates; caches come after it.
const SPADE: usize = 0;

/// Whose chart is in hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Whose {
    Ours,
    Of(PlayerId),
}

struct Dig {
    chart: Chart,
    game: MiniGame,
    view: GameView,
    at: V2,
    hp: i32,
    t: f32,
}

/// We have dug something up, and wait for the zone.
struct Waiting {
    chart: Chart,
    t: f32,
    guarded: bool,
}

struct Cache {
    chart: Chart,
    at: V2,
    root: Gd<Node2D>,
    sprite: Option<SheetSprite>,
    left: f32,
    taken: bool,
}

pub(super) struct ChartSession {
    atlas: Option<std::rc::Rc<Atlas>>,
    hud: ChartHud,
    /// Charts friends have unfolded.
    friends: Friends<PlayerId>,
    /// The one in hand: whose, and its number.
    hand: Option<(Whose, u32)>,
    /// Who has been shown which chart of ours.
    told: BTreeSet<(PlayerId, u32)>,
    /// Who we were when we told them (after a lost connection we are somebody else).
    told_as: Option<PlayerId>,
    dig: Option<Dig>,
    /// A probe that goes on: seconds left, and what it will find.
    probe: Option<(f32, Ground)>,
    waiting: Option<Waiting>,
    /// Digs somebody else has done here: how long ago, and whether guards are up.
    theirs: BTreeMap<u32, (f32, bool)>,
    caches: Vec<Cache>,
    lock: f32,
    /// Out of the way of a fight.
    aside: bool,
    /// How often we have dug somewhere.
    pub probes: u32,
    images: Images,
    pictures: BTreeMap<u32, Gd<Texture2D>>,
    /// Test hook `--chart-bot`: seconds until it does the next thing.
    bot_t: f32,
}

impl ChartSession {
    /// A cache waits for us here.
    pub(super) fn lies_open(&self) -> bool {
        self.caches.iter().any(|c| !c.taken)
    }

    /// We have had our share of one here.
    pub(super) fn is_shared(&self) -> bool {
        self.caches.iter().any(|c| c.taken)
    }

    pub fn new(layer: &mut Gd<CanvasLayer>) -> Self {
        Self {
            atlas: None,
            hud: ChartHud::new(layer),
            friends: Friends::default(),
            hand: None,
            told: BTreeSet::new(),
            told_as: None,
            dig: None,
            probe: None,
            waiting: None,
            theirs: BTreeMap::new(),
            caches: Vec::new(),
            lock: 0.0,
            aside: false,
            probes: 0,
            images: Images::default(),
            pictures: BTreeMap::new(),
            bot_t: 1.0,
        }
    }

    pub fn free(&mut self) {
        self.hud.free();
    }

    pub fn busy(&self) -> bool {
        self.dig.is_some() || self.probe.is_some()
    }

    /// A window lies over the HUD, or somebody speaks.
    pub fn set_covered(&mut self, on: bool) {
        self.hud.set_covered(on);
    }

    /// It has the place of the quest tracker: on the screen, or out of the way of a fight for the moment.
    pub fn holds_place(&self) -> bool {
        self.hud.on_screen() || self.aside
    }

    pub fn in_hand(&self) -> bool {
        self.hand.is_some()
    }

    pub fn is_unfolded(&self, id: u32) -> bool {
        self.hand.is_some_and(|h| h.1 == id)
    }

    /// A picture that is drawn already.
    pub fn picture(&self, id: u32) -> Option<Gd<Texture2D>> {
        self.pictures.get(&id).cloned()
    }

    pub fn friends(&self) -> impl Iterator<Item = (&str, &Chart)> {
        self.friends.all().map(|(n, c)| (n.as_str(), c))
    }
}

/// An image of the game's as pixels. `None` without a renderer, which keeps none.
fn read_image(path: &str) -> Option<Pixels> {
    let mut img = texture(path)?.get_image()?;
    if img.is_compressed() {
        let _ = img.decompress();
    }
    img.convert(Format::RGBA8);
    Some(Pixels {
        w: img.get_width(),
        h: img.get_height(),
        rgba: img.get_data().to_vec(),
    })
}

fn to_texture(p: &Pixels) -> Option<Gd<Texture2D>> {
    let data = PackedByteArray::from(p.rgba.as_slice());
    let img = Image::create_from_data(p.w, p.h, false, Format::RGBA8, &data)?;
    Some(ImageTexture::create_from_image(&img)?.upcast())
}

impl Game {
    // ---- Charts one has ------------------------------------------------------------------------------

    /// A chart of ours by its number.
    fn chart_of_ours(&self, id: u32) -> Option<&Chart> {
        charts::in_bag(&self.character.bag)
            .map(|(_, c)| c)
            .find(|c| c.id == id)
    }

    /// The chart in hand, and whose it is.
    fn chart_in_hand(&self, s: &Session) -> Option<(Whose, Chart)> {
        let (whose, id) = s.charts.hand?;
        let c = match whose {
            Whose::Ours => self.chart_of_ours(id)?.clone(),
            Whose::Of(p) => s.charts.friends.of(p).map(|f| f.1.clone())?,
        };
        (c.id == id).then_some((whose, c))
    }

    /// The chart in hand leads to where `feet` stand: a spade comes before the lamp post beside it (one drawn before there
    /// were any may lead there).
    pub(super) fn chart_digs_here(&self, s: &Session, feet: V2) -> bool {
        self.chart_in_hand(s)
            .is_some_and(|(_, c)| c.digs(&s.zone.zone_id, feet) == Ground::Here)
    }

    /// The picture of `c`, drawn once.
    pub(super) fn chart_picture(s: &mut Session, c: &Chart) -> Option<Gd<Texture2D>> {
        if let Some(t) = s.charts.pictures.get(&c.id) {
            return Some(t.clone());
        }
        let world = s.zone.world.clone();
        let zone = world.zone(&c.zone)?;
        let t0 = std::time::Instant::now();
        let images = std::cell::RefCell::new(std::mem::take(&mut s.charts.images));
        let p = draw(zone, c, &images);
        s.charts.images = images.into_inner();
        godot_print!("[chart] drew {:x} in {:?}", c.id, t0.elapsed());
        let t = to_texture(&p)?;
        if s.charts.pictures.len() > 24 {
            s.charts.pictures.clear();
        }
        s.charts.pictures.insert(c.id, t.clone());
        Some(t)
    }

    /// What stands on `c`.
    pub(super) fn chart_lines(s: &Session, c: &Chart) -> Vec<String> {
        let Some(zone) = s.zone.world.zone(&c.zone).filter(|z| c.leads_somewhere(z)) else {
            return vec!["It shows a place this game doesn't know.".to_owned()];
        };
        let name = biome_tiles(zone.biome).map(|b| b.catalog.biome_name.clone());
        let region = charts::region(name.as_deref().unwrap_or("Underways"));
        clue::lines(zone, c, &region)
    }

    /// Its picture in words, if the game is read aloud.
    pub(super) fn chart_in_words(s: &Session, c: &Chart) -> Option<String> {
        let zone = s.zone.world.zone(&c.zone)?;
        (speech::on() && c.leads_somewhere(zone)).then(|| clue::picture(zone, c))
    }

    /// A new chart for this character. `None`: they don't know a place to send them to.
    fn chart_make(&self, s: &mut Session, grade: Grade) -> Option<Chart> {
        let (world, atlas) = (s.zone.world.clone(), Self::chart_atlas(s));
        let seen = &s.zone.progress.discovered;
        let known = |z: &str| seen.contains(z);
        let level = self.character.combat_level();
        let last = &self.character.charts.last;
        charts::make(&world, &atlas, known, level, grade, last, &mut s.rng)
    }

    fn chart_atlas(s: &mut Session) -> std::rc::Rc<Atlas> {
        let world = s.zone.world.clone();
        let atlas = &mut s.charts.atlas;
        atlas
            .get_or_insert_with(|| std::rc::Rc::new(Atlas::new(&world)))
            .clone()
    }

    /// *Use* on something in the bag. `None`: it is no chart and no scrap.
    pub(super) fn charts_use_item(&mut self, slot: usize) -> Option<String> {
        let it = self.character.bag.get(slot)?;
        if !matches!(it.def, SCRAP | CHART) {
            return None;
        }
        let id = it.chart.as_ref().map(|c| c.id);
        let Some(mut s) = self.session.take() else {
            return Some("Not now".to_owned());
        };
        let said = match id {
            Some(id) => self.chart_toggle(&mut s, id),
            None => self.charts_piece(&mut s),
        };
        self.session = Some(s);
        Some(said)
    }

    /// Takes a chart of ours in hand, or folds it up.
    pub(super) fn chart_toggle(&mut self, s: &mut Session, id: u32) -> String {
        if s.charts.is_unfolded(id) {
            if let Some((Whose::Of(p), _)) = s.charts.hand.take() {
                s.charts.friends.look(p, false);
            }
            audio::play(ev::INVENTORY_CLOSE);
            return "Folded it up".to_owned();
        }
        let ours = self.chart_of_ours(id).is_some();
        let whose = match s.charts.friends.who_has(id) {
            _ if ours => Whose::Ours,
            Some(p) => Whose::Of(p),
            None => return "It's gone".to_owned(),
        };
        s.charts.hand = Some((whose, id));
        audio::play(ev::INVENTORY_OPEN);
        godot_print!("[chart] unfolded {id:x} ({whose:?})");
        if let Whose::Of(p) = whose {
            s.charts.friends.look(p, true);
            return "Unfolded. It stays in view, and so will their next ones".to_owned();
        }
        "Unfolded. It stays in view; your friends can look at it too".to_owned()
    }

    /// Pieces a chart together from scraps.
    pub(super) fn charts_piece(&mut self, s: &mut Session) -> String {
        let have = self.character.bag.count_of(SCRAP);
        if have < u32::from(SCRAPS) {
            return format!("{have} of {SCRAPS} scraps: not enough for a whole chart yet");
        }
        let grade = charts::roll_grade(self.character.charts.done, &mut s.rng);
        let Some(c) = self.chart_make(s, grade) else {
            return "They fit, but you don't know the place. See more of the Underways first"
                .to_owned();
        };
        for _ in 0..SCRAPS {
            if let Some(i) = self.character.bag.find(SCRAP) {
                self.character.bag.take_one(i);
            }
        }
        let name = c.name();
        self.chart_given(s, c);
        format!("Pieced together: {name}")
    }

    /// A chart comes into our hands: into the bag, and unfolded if none is.
    pub(super) fn chart_given(&mut self, s: &mut Session, c: Chart) {
        godot_print!(
            "[chart] got {:x} {} leg {}/{} -> {} {:?}",
            c.id,
            c.grade.word(),
            c.leg,
            c.of,
            c.zone,
            c.spot()
        );
        let id = c.id;
        let _ = self.character.bag.add(c.item());
        if self.chart_in_hand(s).is_none() {
            s.charts.hand = Some((Whose::Ours, id));
        }
        audio::play(ev::INVENTORY_OPEN);
        self.save_character_soon();
    }

    /// Scraps among what a foe, a chest or a heap of rubbish leaves.
    pub(super) fn charts_found(
        &mut self,
        s: &mut Session,
        from: loot::Source,
        drops: &mut Vec<Drop>,
    ) {
        if self.charts_known() && loot::finds_scrap(from, &mut s.rng) {
            godot_print!("[chart] a scrap ({from:?})");
            drops.push(Drop::Item(Item::new(SCRAP, 1)));
        }
    }

    /// Whether this character has heard of charts (before that nobody knows what a scrap is).
    fn charts_known(&self) -> bool {
        self.character.quests.flag("tamsin_rescued")
    }

    /// Tips whose moment has come.
    pub(super) fn charts_hints(&self, s: &Session) -> Vec<&'static str> {
        match s.charts.hand {
            Some((Whose::Ours, _)) => vec!["chart_hand"],
            Some((Whose::Of(_), _)) => Vec::new(),
            None if s.charts.friends.all().next().is_some() => vec!["chart_friend"],
            None if self.character.bag.count_of(SCRAP) > 0 => vec!["chart_scrap"],
            None => Vec::new(),
        }
    }

    // ---- Zones -----------------------------------------------------------------------------------------

    /// We are in another zone: nothing of the last one goes on.
    pub(super) fn charts_enter_zone(&mut self, s: &mut Session) {
        self.chart_stop(s, None);
        s.charts.waiting = None;
        s.charts.theirs.clear();
        for mut c in s.charts.caches.drain(..) {
            if c.root.is_instance_valid() {
                c.root.queue_free();
            }
        }
    }

    // ---- Every tick --------------------------------------------------------------------------------------

    /// Whoever digs stands still.
    pub(super) fn charts_input(&self, s: &Session) -> Option<MoveInput> {
        s.charts.busy().then(MoveInput::default)
    }

    pub(super) fn charts_candidates(&self, s: &Session, feet: V2, out: &mut Vec<Candidate>) {
        if s.charts.hand.is_some()
            && !s.charts.aside
            && s.charts.lock <= 0.0
            && s.charts.waiting.is_none()
            && s.player.bind().on_floor()
        {
            out.push(Candidate::new(Source::Dig, SPADE, feet, 4.0));
        }
        for (i, c) in s.charts.caches.iter().enumerate() {
            if !c.taken {
                let at = Candidate::new(Source::Dig, SPADE + 1 + i, c.at, 26.0);
                out.push(at.vertical(20.0, 20.0));
            }
        }
    }

    pub(super) fn charts_tick(&mut self, s: &mut Session, dt: f32) {
        self.charts_blank_tick(s);
        self.charts_friends_tick(s);
        s.charts.lock = (s.charts.lock - dt).max(0.0);
        if s.charts.dig.is_some() {
            self.chart_dig_tick(s, dt);
        } else if s.charts.probe.is_some() {
            self.chart_probe_tick(s, dt);
        } else if s.player.bind().alive() && !s.zone.overlay_open() && !s.zone.fade_active() {
            if let Some(i) = s.interact.of(Source::Dig).filter(|i| *i > SPADE) {
                s.zone.prompt = Some("Up: open the cache");
                if s.interact.pressed_on(Source::Dig, i) {
                    self.chart_take(s, i - SPADE - 1);
                }
            } else if s.interact.pressed_on(Source::Dig, SPADE) {
                self.chart_spade(s);
            }
        }
        self.chart_waiting_tick(s, dt);
        self.chart_caches_tick(s, dt);
        self.chart_hud_tick(s);
        self.chart_bot_tick(s, dt);
    }

    /// A chart somebody gave us as a mere thing (Tamsin; the developer tools) gets its picture: a plain one.
    fn charts_blank_tick(&mut self, s: &mut Session) {
        let blank = |it: &Item| it.def == CHART && it.chart.is_none();
        let found = self.character.bag.iter().find(|(_, it)| blank(it));
        let Some(slot) = found.map(|(i, _)| i) else {
            return;
        };
        let made = self.chart_make(s, Grade::Plain).or_else(|| {
            // (Whoever has seen nothing yet is sent to the first place there is.)
            let (world, atlas) = (s.zone.world.clone(), Self::chart_atlas(s));
            let level = self.character.combat_level().max(4);
            charts::make(
                &world,
                &atlas,
                |_| true,
                level,
                Grade::Plain,
                "",
                &mut s.rng,
            )
        });
        self.character.bag.take(slot);
        if let Some(mut c) = made {
            if self.character.quests.is_active("short_legs") {
                c = self.character.charts.from_tamsin(c);
            }
            self.chart_given(s, c);
        }
    }

    /// Shows friends what we have in hand, and forgets those who have left.
    fn charts_friends_tick(&mut self, s: &mut Session) {
        // (One we have had our share of is of no use any more.)
        let (party, book) = (&s.zone.party, &self.character.charts);
        (s.charts.friends).forget(|p| party.contains_key(p), |id| book.was_paid(id));
        if self.chart_in_hand(s).is_none() {
            s.charts.hand = None;
        }
        let Some((Whose::Ours, c)) = self.chart_in_hand(s) else {
            return;
        };
        // (In a trade an offer is an offer. It waits until the window is closed on both sides.)
        if s.net.is_none() || s.my_id.is_none() || s.coop.trade.is_live() {
            return;
        }
        let me = s.my_id;
        if s.charts.told_as != me {
            s.charts.told_as = me;
            s.charts.told.clear();
        }
        let others = s.zone.party.keys().copied().filter(|p| Some(*p) != me);
        let new: Vec<PlayerId> = others
            .filter(|p| !s.charts.told.contains(&(*p, c.id)))
            .take(8)
            .collect();
        for to in new {
            s.charts.told.insert((to, c.id));
            let Some(json) = crate::logic::custody::pack(&c.clone().item()) else {
                return;
            };
            godot_print!("[chart] shown to #{}: {:x}", to.0, c.id);
            s.send(ClientMsg::Event(GameEvent::Trade {
                to,
                step: TradeStep::Offer {
                    rev: charts::SHOWN,
                    items: vec![json],
                    coins: 0,
                },
            }));
        }
    }

    /// Somebody shows us a chart.
    pub(super) fn chart_shown(&mut self, s: &mut Session, from: PlayerId, items: &[String]) {
        let Some(c) = charts::shown(items) else {
            return;
        };
        let name = s
            .zone
            .party
            .get(&from)
            .map_or_else(|| s.remote_name(from), |m| m.name.clone());
        godot_print!("[chart] {name}#{} shows {:x} in {}", from.0, c.id, c.zone);
        if self.chart_of_ours(c.id).is_some() {
            return;
        }
        s.rpg
            .hud
            .push(&format!("{name} holds up a chart"), theme::dim());
        let id = c.id;
        let paid = self.character.charts.was_paid(id);
        s.charts.friends.show(from, name, c);
        // (We look at it already, and it was another's, who has given it to them.)
        let same = s.charts.hand.is_some_and(|h| h.1 == id);
        if same {
            s.charts.friends.look(from, true);
        }
        // Only our own opens by itself, and that of whoever we look with.
        let free = (s.charts.hand).is_none_or(|h| h.0 == Whose::Of(from));
        if same || free && !paid && s.charts.friends.looks_with(from) {
            s.charts.hand = Some((Whose::Of(from), id));
            audio::play(ev::INVENTORY_OPEN);
        }
    }

    // ---- The spade --------------------------------------------------------------------------------------

    /// Up with a chart in hand, where nothing else answers.
    fn chart_spade(&mut self, s: &mut Session) {
        let Some((whose, c)) = self.chart_in_hand(s) else {
            return;
        };
        let feet = s.player.bind().feet();
        let found = c.digs(&s.zone.zone_id, feet);
        s.charts.probes += 1;
        if found != Ground::Here {
            s.charts.probe = Some((PROBE, found));
            Self::cosmetic_gather_pose(s, "delving", true);
            audio::play(ev::PROF_STRIKE);
            return;
        }
        let owner_away = match whose {
            Whose::Ours => false,
            Whose::Of(p) => !s.remotes.contains_key(&p),
        };
        if owner_away {
            let Whose::Of(p) = whose else { return };
            let name = s.charts.friends.of(p).map_or("them", |f| f.0.as_str());
            let line = format!("This is the place! But the chart is {name}'s: wait for them");
            s.rpg.hud.push(&line, theme::COL_ACCENT);
            s.charts.lock = 1.5;
            return;
        }
        let busy = s.charts.theirs.get(&c.id);
        let line = if s.charts.caches.iter().any(|k| k.chart.id == c.id) {
            Some("It lies open: take your share")
        } else if busy.is_some_and(|b| b.1) {
            Some("First what came up with it")
        } else {
            busy.map(|_| "Somebody has dug it up already")
        };
        if let Some(l) = line {
            s.rpg.hud.push(l, theme::COL_ACCENT);
            s.charts.lock = 1.0;
            return;
        }
        if self.character.charts.was_paid(c.id) {
            s.rpg
                .hud
                .push("You have had your share of this one", theme::dim());
            godot_print!("[chart] paid already: {:x}", c.id);
            s.charts.lock = 1.5;
            return;
        }
        let at = s.zone.world.zone(&c.zone).map_or(feet, |_| c.feet());
        let window = self.character.bonuses().prof_of("scrounging").window_pct;
        let game = MiniGame::new(
            &prof().tuning,
            GameKind::Strike,
            c.grade.tier(),
            window,
            None,
            s.rng.next_u32(),
        );
        let mut view = GameView::new(&mut s.prof.world_ui(), at - V2::new(0.0, 52.0));
        view.set_prompts(&game.prompts());
        godot_print!("[chart] digging for {:x}", c.id);
        Self::cosmetic_gather_pose(s, "delving", true);
        let hp = s.player.bind().hp;
        s.charts.dig = Some(Dig {
            chart: c,
            game,
            view,
            at,
            hp,
            t: 0.0,
        });
    }

    fn chart_probe_tick(&mut self, s: &mut Session, dt: f32) {
        let Some((t, found)) = s.charts.probe else {
            return;
        };
        if t > dt && s.player.bind().alive() {
            s.charts.probe = Some((t - dt, found));
            return;
        }
        s.charts.probe = None;
        s.charts.lock = LOCK / 2.0;
        Self::cosmetic_gather_pose(s, "delving", false);
        let (text, color) = match found {
            Ground::Hollow => (
                "It sounds hollow here. Close, but this isn't it",
                theme::COL_ACCENT,
            ),
            _ => ("Only packed earth", theme::dim()),
        };
        if found == Ground::Hollow {
            audio::play(ev::PROF_PRY);
        }
        godot_print!("[chart] probed: {found:?}");
        s.rpg.hud.push(text, color);
    }

    fn chart_dig_tick(&mut self, s: &mut Session, dt: f32) {
        let Some(mut d) = s.charts.dig.take() else {
            return;
        };
        d.t += dt;
        let (alive, hp) = {
            let p = s.player.bind();
            (p.alive(), p.hp)
        };
        let bot = self.opts.prof_bot || self.opts.chart_bot;
        let cancel = !bot && super::professions::just("dash");
        if !alive || cancel || hp < d.hp {
            let why = if hp < d.hp { "Interrupted!" } else { "Stopped" };
            s.charts.dig = Some(d);
            self.chart_stop(s, Some(why));
            return;
        }
        let input = if bot {
            d.game.bot()
        } else if self.menu_is_open() {
            GameInput::default()
        } else {
            super::professions::read_game_input()
        };
        let st = d.game.tick(assist::check_dt(dt, prefs::timing()), input);
        if let Some(hit) = d.game.take_hit() {
            let at = d.at - V2::new(0.0, 4.0);
            audio::play(match hit {
                Hit::Perfect => ev::PROF_STRIKE_PERFECT,
                Hit::Good => ev::PROF_STRIKE,
                Hit::Miss => ev::UI_CANCEL,
            });
            if hit != Hit::Miss {
                let mut fx = s.combat.fx.bind_mut();
                fx.hit_spark(at, V2::new(0.0, -1.0), hit == Hit::Perfect);
            }
        }
        d.view.show(d.game.view());
        d.view.set_prompts(&d.game.prompts());
        match st {
            Status::Running => s.charts.dig = Some(d),
            Status::Failed(why) => {
                godot_print!("[chart] the dig failed: {why}");
                s.charts.dig = Some(d);
                self.chart_stop(s, Some("The hole falls in. Try again"));
            }
            Status::Done(_) => {
                let chart = d.chart.clone();
                s.charts.dig = Some(d);
                self.chart_stop(s, None);
                self.chart_dug(s, chart);
            }
        }
    }

    /// Ends a dig, whatever became of it.
    fn chart_stop(&mut self, s: &mut Session, why: Option<&str>) {
        let digging = s.charts.busy();
        s.charts.probe = None;
        if let Some(mut d) = s.charts.dig.take() {
            d.view.free();
        }
        if digging {
            s.charts.lock = LOCK;
            Self::cosmetic_gather_pose(s, "delving", false);
        }
        if let Some(w) = why {
            s.rpg.hud.push(w, theme::dim());
        }
    }

    // ---- What was buried --------------------------------------------------------------------------------

    /// We are down to it: the zone says what comes of that.
    fn chart_dug(&mut self, s: &mut Session, c: Chart) {
        let guards = s.zone.world.zone(&c.zone).map_or(0, |z| c.guards(z));
        godot_print!("[chart] dug up {:x} guards={guards}", c.id);
        let word = Said::Dug {
            id: c.id,
            cell: c.spot(),
            guards,
        };
        // (Somebody was quicker, and what they woke is up: the zone may not say so again.)
        let guarded = s.charts.theirs.get(&c.id).is_some_and(|t| t.1);
        s.charts.waiting = Some(Waiting {
            chart: c,
            t: 0.0,
            guarded,
        });
        s.send(ClientMsg::Event(GameEvent::HazardTriggered {
            id: word.word(),
        }));
    }

    /// The server is gone and the zone goes on here. It knows nothing of a dig that was under way, and nobody would ever
    /// say that it lies open. What came up with it is still about, so nothing more does.
    pub(super) fn charts_zone_goes_on(&mut self, s: &mut Session) {
        s.charts.theirs.clear();
        let Some(w) = &mut s.charts.waiting else {
            return;
        };
        (w.t, w.guarded) = (0.0, false);
        let word = Said::Dug {
            id: w.chart.id,
            cell: w.chart.spot(),
            guards: 0,
        };
        s.send(ClientMsg::Event(GameEvent::HazardTriggered {
            id: word.word(),
        }));
    }

    /// Somebody, or the zone, says something about a dig.
    pub(super) fn charts_said(&mut self, s: &mut Session, from: PlayerId, said: Said) {
        match said {
            Said::Dug { id, .. } => {
                // (Guards that are up stay so, whoever digs there too.)
                s.charts.theirs.entry(id).or_insert((0.0, false)).0 = 0.0;
                let who = s.remote_name(from);
                if s.charts.friends.chart(id).is_some() || self.chart_of_ours(id).is_some() {
                    s.rpg
                        .hud
                        .push(&format!("{who} has dug something up!"), theme::COL_ACCENT);
                }
            }
            Said::Guarded { id } => {
                // (Said again to everybody whenever somebody else digs there.)
                let knew = match s.charts.waiting.as_mut().filter(|w| w.chart.id == id) {
                    Some(w) => std::mem::replace(&mut w.guarded, true),
                    None => (s.charts.theirs.insert(id, (0.0, true))).is_some_and(|b| b.1),
                };
                if !knew && self.chart_known_here(s, id).is_some() {
                    godot_print!("[chart] {id:x} is guarded");
                    audio::play(ev::ENEMY_SPAWNED);
                    s.toast("It wasn't buried alone!");
                }
            }
            Said::Open { id } => {
                s.charts.theirs.remove(&id);
                if s.charts.waiting.as_ref().is_some_and(|w| w.chart.id == id) {
                    s.charts.waiting = None;
                }
                if let Some(c) = self.chart_known_here(s, id) {
                    self.chart_cache(s, c);
                }
            }
            Said::Gone { id } => {
                s.charts.theirs.remove(&id);
                if s.charts.waiting.as_ref().is_some_and(|w| w.chart.id == id) {
                    Self::chart_gave_up(s);
                }
            }
        }
    }

    /// Somebody comes into the zone: a cache that lies open is open to them, too. (Everybody here says so: its
    /// owner may have gone on already.)
    pub(super) fn charts_on_player_joined(&mut self, s: &mut Session) {
        for c in &s.charts.caches {
            s.send(ClientMsg::Event(GameEvent::HazardTriggered {
                id: Said::Open { id: c.chart.id }.word(),
            }));
        }
    }

    /// The chart `id`, ours or a friend's, if it leads into this zone.
    fn chart_known_here(&self, s: &Session, id: u32) -> Option<Chart> {
        let waits = s.charts.waiting.as_ref().map(|w| &w.chart);
        let friends = s.charts.friends.chart(id);
        self.chart_of_ours(id)
            .into_iter()
            .chain(friends)
            .chain(waits)
            .find(|c| c.id == id && c.zone == s.zone.zone_id)
            .cloned()
    }

    fn chart_waiting_tick(&mut self, s: &mut Session, dt: f32) {
        s.charts.theirs.retain(|_, (t, guarded)| {
            *t += dt;
            *t < if *guarded { GIVE_UP } else { 2.0 * SILENCE }
        });
        let Some(w) = &mut s.charts.waiting else {
            return;
        };
        w.t += dt;
        if !w.guarded && w.t > SILENCE {
            // (A server from before charts: it has no guards to send, and no word to say.)
            let id = w.chart.id;
            godot_print!("[chart] the zone says nothing: {id:x} lies open");
            s.send(ClientMsg::Event(GameEvent::HazardTriggered {
                id: Said::Open { id }.word(),
            }));
            self.charts_said(s, s.me(), Said::Open { id });
        } else if w.t > GIVE_UP {
            Self::chart_gave_up(s);
        }
    }

    /// Nobody has beaten the guards.
    fn chart_gave_up(s: &mut Session) {
        s.charts.waiting = None;
        godot_print!("[chart] the guards have gone");
        s.rpg.hud.push(
            "They have gone back into the ground. Dig again",
            theme::dim(),
        );
    }

    /// The cache of `c` stands open to us.
    fn chart_cache(&mut self, s: &mut Session, c: Chart) {
        if s.charts.caches.iter().any(|k| k.chart.id == c.id)
            || self.character.charts.was_paid(c.id)
        {
            return;
        }
        let at = c.feet();
        let mut root = Node2D::new_alloc();
        root.set_name("ChartCache");
        root.set_position(gv(at));
        root.set_z_index(z::PROPS);
        let sprite = SheetSprite::new(PROPS_MANIFEST, "chart_cache", "closed")
            .or_else(|| SheetSprite::new(PROPS_MANIFEST, "chest", "closed"));
        if let Some(sp) = &sprite {
            root.add_child(&sp.sprite);
        }
        s.world_root.add_child(&root);
        s.combat.fx.bind_mut().sparkle(at);
        audio::play_at(ev::EVENT_FANFARE, at);
        godot_print!("[chart] {:x} lies open at {:.0},{:.0}", c.id, at.x, at.y);
        s.charts.caches.push(Cache {
            chart: c,
            at,
            root,
            sprite,
            left: CACHE_SECS,
            taken: false,
        });
    }

    fn chart_caches_tick(&mut self, s: &mut Session, dt: f32) {
        for c in &mut s.charts.caches {
            c.left -= dt;
            if let Some(sp) = &mut c.sprite {
                sp.advance(dt);
            }
            if c.left <= 0.0 && c.root.is_instance_valid() {
                c.root.queue_free();
            }
        }
        s.charts.caches.retain(|c| c.left > 0.0);
    }

    /// Our share of a cache. Everybody has one of their own.
    fn chart_take(&mut self, s: &mut Session, i: usize) {
        let Some(cache) = s.charts.caches.get_mut(i).filter(|c| !c.taken) else {
            return;
        };
        cache.taken = true;
        if let Some(sp) = &mut cache.sprite {
            sp.play("opening");
        }
        let (c, at) = (cache.chart.clone(), cache.at);
        if !self.character.charts.pay(c.id) {
            return;
        }
        s.quests.push(crate::logic::quests::QuestEvent::Action(
            crate::logic::quests::data::Action::DigUp,
        ));
        let slot = charts::in_bag(&self.character.bag)
            .find(|(_, b)| b.id == c.id)
            .map(|(i, _)| i);
        let ours = slot.and_then(|i| self.character.bag.take(i)).is_some();
        let level = self.character.combat_level();
        let materials = self.chart_materials(s);
        let drops = loot::share(&c, level, &materials, &mut s.rng);
        godot_print!("[chart] share of {:x} ours={ours}: {drops:?}", c.id);
        let found = gifts::find(&mut self.character.charts, &c, &mut s.rng);
        godot_print!("[chart] found {found:?}");
        self.spawn_drops(s, at, drops, 0.3);
        audio::play_at(ev::CHEST, at);
        self.skills_flat(s, "scrounging", 30.0 + 12.0 * f32::from(c.grade.tier()));
        if !s.remotes.is_empty() {
            self.skills_flat(s, crate::logic::skills::xp::ids::KINSHIP, 20.0);
        }
        if ours {
            self.character.charts.last = c.zone.clone();
            self.chart_goes_on(s, &c);
        } else {
            s.toast("Your share of the cache!");
        }
        if let Some(i) = found.gift {
            s.toast(format!("In the cache: {}", gifts::GIFTS[i].1));
            audio::play(ev::RARE_ITEM);
        }
        if let Some(i) = found.letter {
            s.rpg.hud.push(
                &format!("A note: {}. (Charts, What was buried)", gifts::LETTERS[i].0),
                theme::COL_ACCENT,
            );
        }
        self.save_character_soon();
    }

    /// The hunt of a chart of ours goes on, or is over.
    fn chart_goes_on(&mut self, s: &mut Session, c: &Chart) {
        let (world, atlas) = (s.zone.world.clone(), Self::chart_atlas(s));
        let seen = &s.zone.progress.discovered;
        let known = |z: &str| seen.contains(z);
        let level = self.character.combat_level();
        match charts::next_leg(&world, &atlas, known, level, c, &mut s.rng) {
            Some(n) => {
                s.toast(format!(
                    "There's another chart inside! {} of {}",
                    n.leg, n.of
                ));
                s.charts.hand = None;
                self.chart_given(s, n);
            }
            None => {
                self.character.charts.done += 1;
                s.toast("You've found what Halfpace hid!");
            }
        }
    }

    /// What lies about in this zone: of its foes and its nodes.
    fn chart_materials(&self, s: &Session) -> Vec<crate::logic::items::DefId> {
        let Some(zone) = s.zone.world.zone(&s.zone.zone_id) else {
            return Vec::new();
        };
        loot::materials_of(zone)
    }

    // ---- What is on the screen ---------------------------------------------------------------------------

    fn chart_hud_tick(&mut self, s: &mut Session) {
        let hidden = s.quests.hud.is_suppressed() || s.quests.dialogue_open();
        // (Folded for as long as a fight goes on and a few seconds after it, with its spade.)
        s.charts.aside = s.charts.hand.is_some()
            && crate::logic::party::in_fight(s.enc.boss_active, s.time - s.combat.last_fight_t);
        let aside = s.charts.aside;
        s.charts.hud.set_aside(aside);
        let view = (!hidden)
            .then(|| self.chart_in_hand(s))
            .flatten()
            .map(|(whose, c)| {
                let mut lines = Self::chart_lines(s, &c);
                if let Whose::Of(p) = whose
                    && let Some((name, _)) = s.charts.friends.of(p)
                {
                    lines.push(format!("{name}'s chart"));
                }
                let up = prefs::key_label("move_up");
                let keys = if s.charts.waiting.as_ref().is_some_and(|w| w.guarded) {
                    "Beat what came up with it".to_owned()
                } else if s.interact.of(Source::Dig).is_some_and(|i| i > SPADE) {
                    format!("{up} Open it")
                } else {
                    format!("{up} dig where you stand")
                };
                (
                    c.clone(),
                    ChartView {
                        id: c.id,
                        elsewhere: format!(
                            "Its words are under Charts ({})",
                            prefs::key_label("inventory")
                        ),
                        epoch: prefs::epoch(),
                        quiver: s.ranged.wielded() || s.magic.wielded(),
                        title: c.name(),
                        lines,
                        keys,
                    },
                )
            });
        let (chart, view) = view.unzip();
        let new = view
            .as_ref()
            .is_some_and(|v| s.charts.hud.picture_of() != Some(v.id));
        let seen = chart
            .as_ref()
            .filter(|_| new)
            .and_then(|c| Self::chart_in_words(s, c));
        let picture = chart
            .filter(|_| new)
            .and_then(|c| Self::chart_picture(s, &c));
        if let Some(v) = view.as_ref().filter(|_| new) {
            let mut words = format!("{}. {}", v.title, v.lines.join(" "));
            if let Some(p) = seen {
                words = format!("{words} {p}");
            }
            speech::say(&words, Priority::Normal);
        }
        s.charts.hud.show(view, picture);
    }

    /// For the UI tour: a chart of this grade in hand, the one with the most to say, every note read and every other
    /// gift found. What was there before, for [`Self::charts_tour_end`].
    pub(super) fn charts_tour(&mut self, s: &mut Session, grade: Grade) -> Real {
        let real = Real {
            bag: self.character.bag.clone(),
            book: self.character.charts.clone(),
        };
        let (world, atlas) = (s.zone.world.clone(), Self::chart_atlas(s));
        let mut rng = crate::logic::loot::Rng::new(7);
        let many =
            (0..30).filter_map(|_| charts::make(&world, &atlas, |_| true, 50, grade, "", &mut rng));
        let words = |c: &Chart| {
            Self::chart_lines(s, c)
                .iter()
                .map(String::len)
                .sum::<usize>()
        };
        if let Some(mut c) = many.max_by_key(words) {
            (c.leg, c.of) = (2, 3);
            s.charts.hand = Some((Whose::Ours, c.id));
            let _ = self.character.bag.add(c.item());
        }
        let _ = self.character.bag.add(Item::new(SCRAP, 3));
        let book = &mut self.character.charts;
        book.letters = gifts::LETTERS.len() as u8;
        // (They would be handed out. Only for the page that lists them.)
        let some = (gifts::GIFTS.iter().step_by(2)).filter(|_| grade == Grade::Plain);
        book.had = some.map(|g| g.0.to_owned()).collect();
        real
    }

    pub(super) fn charts_tour_end(&mut self, s: &mut Session, real: Real) {
        s.charts.hand = None;
        self.character.bag = real.bag;
        self.character.charts = real.book;
    }

    // ---- Tests -------------------------------------------------------------------------------------------

    /// Test hook `--chart-give=GRADE[:ZONE[:X:Y[:PLACES]]]` and `--chart-bot`: a chart of that grade, and a bot that
    /// is set down where it leads, digs and takes its share.
    fn chart_bot_tick(&mut self, s: &mut Session, dt: f32) {
        if let Some(give) = self.opts.chart_give.take() {
            self.chart_test_give(s, &give);
        }
        if !self.opts.chart_bot {
            return;
        }
        s.charts.bot_t -= dt;
        if s.charts.bot_t > 0.0 || s.charts.busy() || s.charts.waiting.is_some() {
            return;
        }
        s.charts.bot_t = 0.5;
        if let Some(i) = s.charts.caches.iter().position(|c| !c.taken) {
            let at = s.charts.caches[i].at;
            s.player.bind_mut().teleport(at);
            self.chart_take(s, i);
            return;
        }
        let Some((_, c)) = self.chart_in_hand(s) else {
            // (One that has come some other way, or a friend's, has to be taken out first.)
            let ours = charts::in_bag(&self.character.bag).map(|(_, c)| c.id);
            let theirs = s.charts.friends.all().map(|f| f.1.id);
            let book = &self.character.charts;
            let next = ours.chain(theirs).find(|id| !book.was_paid(*id));
            if let Some(id) = next {
                self.chart_toggle(s, id);
            }
            return;
        };
        if c.zone != s.zone.zone_id {
            if !s.zone.fade_active() && !s.zone.awaiting_welcome {
                godot_print!("[chart] bot goes to {}", c.zone);
                self.enter_zone(s, &c.zone, super::travel::Arrival::Pos(c.feet()), true);
            }
            return;
        }
        if self.character.charts.was_paid(c.id) {
            return;
        }
        s.player.bind_mut().teleport(c.feet());
        self.chart_spade(s);
    }

    fn chart_test_give(&mut self, s: &mut Session, what: &str) {
        let mut p = what.split(':');
        let word = p.next().unwrap_or_default();
        let grade = Grade::ALL
            .into_iter()
            .find(|g| g.word().eq_ignore_ascii_case(word))
            .unwrap_or(Grade::Plain);
        if word == "scraps" {
            let _ = self.character.bag.add(Item::new(SCRAP, SCRAPS));
            return;
        }
        let zone = p.next().map(str::to_owned);
        let (world, atlas) = (s.zone.world.clone(), Self::chart_atlas(s));
        let known = |z: &str| zone.as_deref().is_none_or(|w| w == z);
        let Some(mut c) = charts::make(&world, &atlas, known, 90, grade, "", &mut s.rng) else {
            godot_error!("[chart] --chart-give: no place for {what}");
            return;
        };
        if let (Some(x), Some(y)) = (
            p.next().and_then(|v| v.parse().ok()),
            p.next().and_then(|v| v.parse().ok()),
        ) {
            (c.x, c.y) = (x, y);
            // (Always with its guards, where its grade has any.)
            c.seed |= 1;
            c.seed += u32::from(c.seed.is_multiple_of(3)) * 2;
        }
        if zone.is_some() {
            c.of = p.next().and_then(|v| v.parse().ok()).unwrap_or(1);
        }
        self.chart_given(s, c);
    }
}

/// What the UI tour puts back.
pub(super) struct Real {
    bag: crate::logic::inventory::Inventory,
    book: charts::ChartBook,
}

fn draw(zone: &ZoneDef, c: &Chart, images: &std::cell::RefCell<Images>) -> Pixels {
    let props = manifest(PROPS_MANIFEST);
    let tiles = biome_tiles(zone.biome);
    let image = |p: &str| images.borrow_mut().get(p, read_image);
    let art = Art {
        props: &props,
        tiles: tiles.as_ref().map(|t| &*t.catalog),
        image: &image,
    };
    sketch::draw(zone, c.frame(zone), &c.look(zone), &art)
}
