//! Session glue for NPCs, dialogue and quests (rules in `logic/quests`):
//!
//! - NPC nodes in the current zone (sprite, idle/talk animation, facing, quest marker, barks,
//!   the stall of a rescued NPC), shown when their `appear` condition holds for this character;
//! - the dialogue box (typewriter, blips per voice, choices, effects), opened with Up next to an
//!   NPC or at a hub station (which belongs to its keeper); the world keeps running, and other
//!   players see a "talking" bubble (`GameEvent::Talking`);
//! - quest events from the rest of the game (a queue drained once a frame), the periodic check
//!   of state objectives, notes -> toasts, banners, stingers, rewards and skill XP;
//! - the HUD tracker and world-map markers.
//!
//! Co-op: quest state is per character. Kills by anyone in the zone reach every client
//! (`EntityDied`), so they count for everyone present with that objective; levers pulled by an
//! ally count as discovered for everyone in the zone (shared props); hand-ins take the items of
//! the player who talks; rescues and story flags are per character (each player's hub shows
//! their own story). Nothing a quest does blocks a zone, so a friend can always follow.

use std::collections::{BTreeSet, HashSet};

use coop_protocol::{ClientMsg, GameEvent, PlayerId};
use godot::classes::{CanvasLayer, Input, Label, Node2D};
use godot::prelude::*;

use super::{Game, Session};
use crate::logic::account::Account;
use crate::logic::character::Character;
use crate::logic::interact::{Candidate, Source};
use crate::logic::items::{Item, item_def};
use crate::logic::math::V2;
use crate::logic::quests::data::{Action, DiscoverWhat, Effect, OpenScreen, QuestCatalog};
use crate::logic::quests::dialogue::{self, Run};
use crate::logic::quests::text::{fill_keys, reward_lines, step_lines};
use crate::logic::quests::{Note, QuestEvent, QuestSave, QuestWorld, quests};
use crate::logic::skills::skills;
use crate::logic::zone::{ObjKind, TILE};
use crate::nodes::dialogue_box::{DialogueBox, NPCS_MANIFEST};
use crate::nodes::quest_hud::{QuestHud, Tracked};
use crate::nodes::sheet_sprite::{PROPS_MANIFEST, SheetSprite};
use crate::nodes::speech;
use crate::nodes::zone_view::z;
use crate::nodes::{audio, gv, theme};

/// How close (px, horizontally) the player must be to talk.
const TALK_REACH: f32 = 22.0;
const CHECK_EVERY: f32 = 0.25;
/// Seconds between two looks for what fits on the way to a quest (`quests_meanwhile`).
const WAY_EVERY: f32 = 3.0;
/// Where the first light over hangs, seen from the foot of the shrine.
const FIRST_LIGHT: V2 = V2::new(0.0, -68.0);
/// Who stands at the merchant's stall.
const MERCHANT: &str = "pell";
const BARK_RANGE: f32 = 72.0;
const BARK_SECS: f32 = 3.0;
const BARK_COOLDOWN: f32 = 25.0;
/// Seconds a bark lasts once a dialogue opens.
const BARK_CUT: f32 = 0.3;
/// Characters a line of a bark, and lines at most.
const BARK_COLS: usize = 28;
const BARK_LINES: usize = 3;

/// A few words in the world, in `parent`, and how big they are.
pub(super) fn bark_label(text: &str, parent: &mut Gd<Node2D>) -> (Gd<Label>, Vector2) {
    let lines = crate::logic::social::wrap_even(text, BARK_COLS, BARK_LINES);
    let mut l = Label::new_alloc();
    theme::apply(&mut l);
    l.set_text(&lines.join("\n"));
    theme::world_text_backing(&mut l);
    l.add_theme_font_size_override("font_size", theme::FONT_SMALL);
    l.add_theme_color_override("font_color", theme::text());
    l.add_theme_constant_override("line_spacing", 1);
    l.set_material(&crate::nodes::lighting::unshaded_material());
    l.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
    l.set_z_index(5);
    l.set_visibility_layer(crate::nodes::display::part::NEVER);
    parent.add_child(&l);
    let size = l.get_combined_minimum_size();
    l.set_size(size);
    (l, size)
}

struct NpcView {
    id: String,
    node: Gd<Node2D>,
    sprite: Option<SheetSprite>,
    mark: Option<SheetSprite>,
    mark_kind: &'static str,
    stall: Option<Gd<Node2D>>,
    pos: V2,
    visible: bool,
    /// Station keepers are talked to through their station.
    interactive: bool,
    bark: Option<(Gd<Label>, f32)>,
    bark_cd: f32,
}

impl NpcView {
    /// Height of the sprite's cell: the head is a little under it.
    fn height(&self) -> f32 {
        self.sprite.as_ref().map_or(48.0, |s| s.def.cell[1] as f32)
    }

    /// The quest marker over the head, in the world, while there is one.
    fn mark_rect(&self) -> Option<Rect2> {
        (self.visible && !self.mark_kind.is_empty()).then(|| {
            let at = Vector2::new(self.pos.x - 6.0, self.pos.y - self.height() - 3.0);
            Rect2::new(at, Vector2::new(12.0, 12.0))
        })
    }

    /// Shows `text` over the head for a moment, on the same strip as a player's name: clear of
    /// the quest `marks` around it and inside the zone (`zone_w` pixels wide).
    fn say(&mut self, text: &str, marks: &[Rect2], zone_w: f32) {
        if let Some((mut l, _)) = self.bark.take() {
            l.queue_free();
        }
        let (mut l, size) = bark_label(text, &mut self.node);
        let x = (self.pos.x - size.x / 2.0)
            .min(zone_w - size.x - 2.0)
            .max(2.0)
            .round();
        let mut r = Rect2::new(
            Vector2::new(x, self.pos.y - self.height() + 4.0 - size.y),
            size,
        );
        // (Lowest marker first: climbing over one may meet the next.)
        let mut marks: Vec<&Rect2> = marks.iter().collect();
        marks.sort_by(|a, b| b.position.y.total_cmp(&a.position.y));
        for m in marks {
            if r.intersects(*m) {
                r.position.y = m.position.y - 1.0 - size.y;
            }
        }
        l.set_position(r.position - gv(self.pos));
        self.bark = Some((l, crate::nodes::notices::secs(BARK_SECS)));
    }
}

/// A dialogue in progress.
struct Talk {
    run: Run,
    ui: DialogueBox,
    choices: Vec<(usize, String)>,
    sel: usize,
    speaker: String,
    /// A station screen to open when the dialogue ends.
    open: Option<OpenScreen>,
    /// The rest of a talk that has counted (`QuestSession::rest`).
    counted: bool,
    age: f32,
    voice: String,
    bot_t: f32,
}

/// [`QuestSession::dialogue_view`].
pub(super) struct TalkView {
    pub text: String,
    pub sel: usize,
    pub choices: usize,
    pub offer: Option<usize>,
    pub rack: Option<usize>,
}

pub(super) struct QuestSession {
    events: Vec<QuestEvent>,
    /// Kinds of the zone's own regular foes felled since the last tick.
    pub(super) fallen: std::collections::BTreeSet<&'static str>,
    /// Kinds a quest or bounty wants more of, none of which stand in this zone any more.
    pub(super) dry: std::collections::BTreeSet<String>,
    /// Things the active quests want brought, with how many are in the bag and in the stash.
    held: Vec<(u16, (u32, u32))>,
    /// Kinds with fallen ones in the zone we just came (back) to, to be looked at once we stand
    /// in it.
    pub(super) arrived: Vec<&'static str>,
    npcs: Vec<NpcView>,
    talk: Option<Talk>,
    /// What is left of a talk while Wick's rack, asked for in its middle, is open.
    rest: Option<Run>,
    pub(super) hud: QuestHud,
    layer: Gd<CanvasLayer>,
    /// Interaction hint when next to an NPC.
    pub prompt: Option<String>,
    near: Option<usize>,
    /// The first light over, at the shrine of Lanternrest (`places::first_light_over`).
    arrival: Option<(SheetSprite, V2)>,
    check_t: f32,
    /// What the tracker's "On the way there" was looked up for (quest, step, level), and when to look again.
    way_for: (String, usize, u16),
    way_at: f32,
    /// Objectives whose XP was paid this session (quest, step, objective).
    paid: HashSet<(String, usize, usize)>,
    /// Remote players currently in a dialogue: their bubble.
    talking: std::collections::BTreeMap<PlayerId, Gd<Node2D>>,
    /// Ground run in one direction (px), for the tutorial's "move" action.
    run_px: f32,
    run_dir: f32,
    last_x: f32,
    sound_t: f32,
    /// A character-menu tab to open after this tick (tests; menus need the session back).
    pub(super) open_tab: Option<super::menus::Tab>,
    /// Self-test drivers (see `game/quest_selftest.rs`).
    pub(super) test: Option<super::quest_selftest::QuestTest>,
}

impl QuestSession {
    pub fn new(layer: &mut Gd<CanvasLayer>) -> Self {
        Self {
            events: Vec::new(),
            fallen: Default::default(),
            dry: Default::default(),
            held: Vec::new(),
            arrived: Vec::new(),
            npcs: Vec::new(),
            talk: None,
            rest: None,
            hud: QuestHud::new(layer),
            layer: layer.clone(),
            prompt: None,
            near: None,
            arrival: None,
            check_t: 0.0,
            way_for: Default::default(),
            way_at: 0.0,
            paid: HashSet::new(),
            talking: Default::default(),
            run_px: 0.0,
            run_dir: 0.0,
            last_x: 0.0,
            sound_t: 0.0,
            open_tab: None,
            test: None,
        }
    }

    pub fn push(&mut self, ev: QuestEvent) {
        self.events.push(ev);
    }

    /// Their bubble goes. Before the player's node does: it hangs on that, and would be a freed
    /// node to whoever touched it later.
    pub fn stops_talking(&mut self, who: PlayerId) {
        if let Some(mut b) = self.talking.remove(&who) {
            b.queue_free();
        }
    }

    pub fn dialogue_open(&self) -> bool {
        self.talk.is_some()
    }

    /// The y below the dialogue box while one is open (toasts go there).
    pub fn dialogue_bottom(&self) -> Option<f32> {
        self.talk.as_ref().map(|t| t.ui.bottom())
    }

    /// The bark on screen, in the world (x, y, w, h): names keep clear of it.
    pub(super) fn bark_rect(&self) -> Option<[f32; 4]> {
        self.npcs.iter().find_map(|n| {
            let (l, _) = n.bark.as_ref()?;
            let (p, s) = (l.get_position(), l.get_size());
            Some([n.pos.x + p.x, n.pos.y + p.y, s.x, s.y])
        })
    }

    /// UI tour: the NPC nearest to `x` says the longest bark of the game, for as long as a step.
    pub(super) fn tour_bark(&mut self, x: f32, zone_w: f32) {
        let marks: Vec<Rect2> = self.npcs.iter().filter_map(NpcView::mark_rect).collect();
        let text = quests()
            .npcs
            .values()
            .flat_map(|n| &n.barks)
            .map(|b| &b.say);
        let near = self.npcs.iter_mut().filter(|n| n.visible);
        if let Some(text) = text.max_by_key(|b| b.len())
            && let Some(n) = near.min_by(|a, b| (a.pos.x - x).abs().total_cmp(&(b.pos.x - x).abs()))
        {
            n.say(text, &marks, zone_w);
        }
    }

    /// UI tour: the open box shows the longest line of the game, or its longest choice list.
    pub(super) fn tour_dialogue(&mut self, choices: bool) {
        let Some(t) = &mut self.talk else { return };
        let lines = quests().dialogues.values().flat_map(|d| &d.lines);
        let line = if choices {
            lines.max_by_key(|l| l.choices.len())
        } else {
            lines.max_by_key(|l| l.say.len())
        };
        let Some(l) = line else { return };
        let (name, role) = ("Wick Amberly", "Lamplighter of Lanternrest");
        let text = fill_keys(&l.say, &crate::nodes::prefs::key_label);
        t.ui.show_line(name, role, theme::COL_ACCENT, "wick", &text);
        t.ui.finish_typing();
        t.choices = l
            .choices
            .iter()
            .map(|c| c.say.clone())
            .enumerate()
            .collect();
        let c: Vec<String> = t.choices.iter().map(|(_, c)| c.clone()).collect();
        t.ui.set_choices(&c, 0);
        t.ui.set_hint(!c.is_empty());
    }

    /// Player input goes to the dialogue box.
    pub fn captures_input(&self) -> bool {
        self.talk.is_some()
    }

    pub fn set_hud_visible(&mut self, v: bool) {
        self.hud.set_visible(v);
    }

    /// Where NPCs stand (each carries a small warm light, see `travel.rs` `tick_lighting`).
    pub fn light_spots(&self) -> impl Iterator<Item = V2> + '_ {
        let lit = |n: &&NpcView| n.visible && n.sprite.is_some();
        self.npcs.iter().filter(lit).map(|n| n.pos)
    }

    pub fn dialogue_typing(&self) -> bool {
        self.talk.as_ref().is_some_and(|t| !t.ui.typing_done())
    }

    /// The story pilot's look at the open box: its text, the choice in focus, how many there are
    /// (0: none, or still typing), the one that leads to one of `want`'s quests, and the one that
    /// leads to Wick's rack.
    pub(super) fn dialogue_view(&self, want: &[String]) -> Option<TalkView> {
        let t = self.talk.as_ref()?;
        let offer = t
            .choices
            .iter()
            .position(|(i, _)| want.iter().any(|q| t.run.offers(quests(), *i, q)));
        let n = if t.ui.typing_done() {
            t.choices.len()
        } else {
            0
        };
        let rack = t
            .choices
            .iter()
            .position(|(i, _)| t.run.opens(quests(), *i, OpenScreen::Rack));
        Some(TalkView {
            text: t.ui.text(),
            sel: t.sel,
            choices: n,
            offer,
            rack,
        })
    }

    pub fn dialogue_has_choices(&self) -> bool {
        self.talk.as_ref().is_some_and(|t| !t.choices.is_empty())
    }

    /// Feet of NPC `id` if it stands (visible) in this zone.
    pub fn npc_pos(&self, id: &str) -> Option<V2> {
        self.npcs
            .iter()
            .find(|n| n.id == id && n.visible)
            .map(|n| n.pos)
    }

    pub fn free(&mut self) {
        if let Some(mut t) = self.talk.take() {
            t.ui.free();
            speech::end_talk();
        }
        self.clear_npcs();
        self.hud.free();
    }

    fn clear_npcs(&mut self) {
        for mut n in self.npcs.drain(..) {
            n.node.queue_free();
        }
        self.near = None;
        self.prompt = None;
        self.arrival = None;
    }

    /// The glow of [`Self::arrival`].
    pub(super) fn push_lights(&self, l: &mut crate::nodes::lighting::Lighting) {
        use crate::nodes::lighting::{LightSize, Source};
        if let Some((_, at)) = self
            .arrival
            .as_ref()
            .filter(|(sp, _)| sp.sprite.is_visible())
        {
            let lime = Color::from_rgba(0.88, 1.0, 0.5, 1.0);
            l.push(Source::new(gv(*at), lime, 0.8, LightSize::Medium).flicker(0.05));
        }
    }
}

/// The quest engine's view of the game.
struct Qw<'a> {
    c: &'a mut Character,
    zone: &'a str,
    tile: (f32, f32),
    allies: usize,
    discovered: &'a BTreeSet<String>,
    waypoints: &'a BTreeSet<String>,
    start: &'a str,
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

impl QuestWorld for Qw<'_> {
    fn skill_level(&self, id: &str) -> u16 {
        self.c.skill_level(id)
    }
    fn item_count(&self, item: u16) -> u32 {
        self.c.bag.count_of(item)
    }
    fn take_items(&mut self, item: u16, n: u32) -> bool {
        self.c.remove_items(item, n.min(u32::from(u16::MAX)) as u16)
    }
    fn boss_defeated(&self, kind: &str) -> bool {
        self.c.bosses_defeated.contains(kind)
    }
    fn coins(&self) -> u32 {
        self.c.coins
    }
    fn zone(&self) -> &str {
        self.zone
    }
    fn tile_pos(&self) -> (f32, f32) {
        self.tile
    }
    fn allies_here(&self) -> usize {
        self.allies
    }
    fn now(&self) -> u64 {
        unix_now()
    }
    fn discovered(&self, what: DiscoverWhat, id: Option<&str>) -> u32 {
        match what {
            DiscoverWhat::Zone => match id {
                Some(z) => u32::from(self.discovered.contains(z)),
                None => self.discovered.len() as u32,
            },
            DiscoverWhat::Waypoint => match id {
                Some(z) => u32::from(z == self.start || self.waypoints.contains(z)),
                None => {
                    self.waypoints.len() as u32 + u32::from(!self.waypoints.contains(self.start))
                }
            },
            _ => 0,
        }
    }
}

/// A read-only view for conditions outside the session tick (menus).
pub(super) struct CharWorld<'a>(pub &'a Character);

impl QuestWorld for CharWorld<'_> {
    fn skill_level(&self, id: &str) -> u16 {
        self.0.skill_level(id)
    }
    fn item_count(&self, item: u16) -> u32 {
        self.0.bag.count_of(item)
    }
    fn take_items(&mut self, _: u16, _: u32) -> bool {
        false
    }
    fn boss_defeated(&self, kind: &str) -> bool {
        self.0.bosses_defeated.contains(kind)
    }
    fn coins(&self) -> u32 {
        self.0.coins
    }
    fn zone(&self) -> &str {
        ""
    }
    fn tile_pos(&self) -> (f32, f32) {
        (0.0, 0.0)
    }
    fn allies_here(&self) -> usize {
        0
    }
    fn now(&self) -> u64 {
        unix_now()
    }
    fn discovered(&self, _: DiscoverWhat, _: Option<&str>) -> u32 {
        0
    }
}

fn npc_color(c: [u8; 3]) -> Color {
    Color::from_rgba8(c[0], c[1], c[2], 255)
}

fn objective_skill_key(o: &crate::logic::quests::data::Objective) -> &'static str {
    use crate::logic::quests::data::ObjKind as K;
    match &o.kind {
        K::Kill {
            with_ally: true, ..
        } => "kill_with_ally",
        K::Kill { .. } => "kill",
        K::Enter { .. } => "enter",
        K::Discover { .. } => "discover",
        K::Reach { .. } => "reach",
        K::Race { .. } => "race",
        K::Collect { .. } => "collect",
        K::Deliver { .. } => "deliver",
        K::Craft => "craft",
        K::Upgrade => "upgrade",
        K::Salvage => "salvage",
        K::Buy => "buy",
        K::Sell => "sell",
        K::SkillLevel { .. } => "skill_level",
        K::BuyNode { .. } => "buy_node",
        K::Ability { .. } => "ability",
        K::Revive => "revive",
        K::Emote { .. } => "emote",
        K::Talk { .. } => "talk",
        K::Chest { .. } => "chest",
        K::Break => "break",
        K::Action { .. } => "action",
        K::Flag { .. } => "flag",
        K::Party => "party",
        K::Gather { .. } => "gather",
        K::Catch { .. } => "catch",
        K::Produce { .. } => "produce",
        K::Feast { .. } => "feast",
        K::Combo => "combo",
        K::Trade => "trade",
        K::WorldEvent { .. } => "world_event",
        K::Music { .. } => "music",
    }
}

impl Game {
    /// Runs `f` with the character's quest save and the engine's world view.
    pub(super) fn with_quests<R>(
        &mut self,
        s: &Session,
        f: impl FnOnce(&mut QuestSave, &mut dyn QuestWorld) -> R,
    ) -> R {
        let feet = s.player.bind().feet();
        let start = s.zone.world.start.clone();
        crate::logic::lend::lend(
            &mut self.character,
            |c| &mut c.quests,
            |c, q| {
                let mut w = Qw {
                    c,
                    zone: &s.zone.zone_id,
                    tile: (feet.x / TILE, feet.y / TILE),
                    allies: s.remotes.len(),
                    discovered: &s.zone.progress.discovered,
                    waypoints: &s.zone.progress.waypoints,
                    start: &start,
                };
                f(q, &mut w)
            },
        )
    }

    /// First thing in a session: place the character in the story (new characters start the
    /// tutorial; older saves skip it), tidy the save.
    pub(super) fn quests_session_started(&mut self, s: &mut Session) {
        let cat = quests();
        let veteran = self.character.skills.total_level() > skills().skills.len() as u32
            || !self.character.bosses_defeated.is_empty();
        let first = !self.character.quests.started;
        let notes = self.with_quests(s, |q, w| {
            q.sanitize(cat);
            q.bootstrap(cat, veteran, w);
            for id in q.continue_chains(cat, w) {
                godot_print!("[quest] chain continues: {id} (new content)");
            }
            Vec::<Note>::new()
        });
        if first {
            godot_print!(
                "[quest] bootstrap: {} -> active=[{}] done={}",
                if veteran {
                    "returning character"
                } else {
                    "new character"
                },
                self.character
                    .quests
                    .active
                    .keys()
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(", "),
                self.character.quests.done.len()
            );
        }
        self.quests_notes(s, notes);
        s.quests.test = super::quest_selftest::QuestTest::from_opts(&self.opts);
        self.quests_refresh(s);
        self.save_character();
    }

    /// The zone was (re)built: spawn its NPCs.
    pub(super) fn quests_zone_built(&mut self, s: &mut Session, root: &mut Gd<Node2D>) {
        s.quests.clear_npcs();
        s.quests.dry.clear();
        s.quests.arrived.clear();
        for (_, mut b) in std::mem::take(&mut s.quests.talking) {
            b.queue_free();
        }
        if let Some(mut t) = s.quests.talk.take() {
            t.ui.free();
            speech::end_talk();
        }
        let cat = quests();
        let zone = s.zone.zone().clone();
        for o in &zone.objects {
            let id = match &o.kind {
                ObjKind::Npc(id) => id,
                // (Drawn by their stall, as every keeper talked to through their station.)
                ObjKind::Merchant => MERCHANT,
                _ => continue,
            };
            let Some(def) = cat.npc(id) else {
                godot_warn!("[quest] {}: unknown npc `{id}`", zone.id);
                continue;
            };
            let mut node = Node2D::new_alloc();
            node.set_name(&format!("Npc_{id}"));
            node.set_z_index(z::PROPS);
            let pos = o.feet();
            node.set_position(gv(pos));
            let mut sprite = match def.under.get(&zone.id) {
                Some(k) => SheetSprite::new(NPCS_MANIFEST, "stalls", k),
                None => SheetSprite::new(NPCS_MANIFEST, &def.sprite, "idle"),
            };
            if let Some(sp) = &mut sprite {
                // Like players: the hit-flash shader lifts them out of the biome's darkness.
                sp.sprite.set_material(&crate::nodes::fx::person_material());
                node.add_child(&sp.sprite);
            } else if !def.sprite.is_empty() {
                godot_warn!("[quest] npc sheet `{}` missing", def.sprite);
            }
            let mut mark = SheetSprite::new(NPCS_MANIFEST, "marks", "available");
            if let Some(m) = &mut mark {
                let h = sprite.as_ref().map_or(48.0, |s| s.def.cell[1] as f32);
                m.sprite.set_position(Vector2::new(0.0, -h + 8.0));
                m.sprite.set_visible(false);
                m.sprite
                    .set_material(&crate::nodes::lighting::unshaded_material());
                m.sprite
                    .set_visibility_layer(crate::nodes::display::part::NAMES);
                node.add_child(&m.sprite);
            }
            let stall = def
                .stalls
                .get(&zone.id)
                .or(def.stall.as_ref().filter(|_| zone.start))
                .and_then(|k| SheetSprite::new(NPCS_MANIFEST, "stalls", k))
                .map(|sp| {
                    let mut n = Node2D::new_alloc();
                    n.set_z_index(z::DECOR);
                    n.set_position(gv(pos + V2::new(22.0, 0.0)));
                    n.add_child(&sp.sprite);
                    root.add_child(&n);
                    n
                });
            root.add_child(&node);
            s.quests.npcs.push(NpcView {
                id: id.to_owned(),
                node,
                sprite,
                mark,
                mark_kind: "",
                stall,
                pos,
                visible: true,
                interactive: def.station.is_none(),
                bark: None,
                bark_cd: 4.0,
            });
        }
        // (Only the start zone's shrine; drawn in front of it.)
        let shrine = zone
            .objects
            .iter()
            .find(|o| matches!(o.kind, ObjKind::Shrine));
        if zone.start
            && let Some(o) = shrine
            && let Some(mut sp) = SheetSprite::new(PROPS_MANIFEST, "drowned_light", "idle")
        {
            let at = o.feet() + FIRST_LIGHT;
            sp.sprite.set_position(gv(at));
            sp.sprite.set_z_index(z::PROPS + 1);
            sp.sprite
                .set_material(&crate::nodes::lighting::unshaded_material());
            sp.sprite.set_visible(false);
            root.add_child(&sp.sprite);
            s.quests.arrival = Some((sp, at));
        }
        self.quests_refresh(s);
    }

    /// See [`QuestSession::held`].
    fn quests_held(&self) -> Vec<(u16, (u32, u32))> {
        let cat = quests();
        let q = &self.character.quests;
        (q.active.iter())
            .filter_map(|(id, p)| cat.quest(id)?.steps.get(p.step))
            .flat_map(|step| &step.objectives)
            .filter_map(|o| match &o.kind {
                crate::logic::quests::data::ObjKind::Deliver { item, .. } => Some(*item),
                _ => None,
            })
            .map(|item| (item, self.in_bag_and_stash(item)))
            .collect()
    }

    /// How many of `item` are in the bag and in the stash.
    pub(super) fn in_bag_and_stash(&self, item: u16) -> (u32, u32) {
        let bag = self.character.bag.count_of(item);
        (bag, self.acct().stash.count_of(item))
    }

    /// Recomputes NPC visibility, quest markers and the tracker.
    pub(super) fn quests_refresh(&mut self, s: &mut Session) {
        let cat = quests();
        let zone = s.zone.zone_id.clone();
        let (vis, marks, tracked) = self.with_quests(s, |q, w| {
            let wanted = q.wanted_npcs(cat);
            let mut vis = Vec::new();
            let mut marks = Vec::new();
            for id in s.quests.npcs.iter().map(|n| n.id.clone()) {
                let def = cat.npc(&id);
                let show = def
                    .and_then(|d| d.appear.get(&zone))
                    .is_none_or(|c| q.check(cat, c, w));
                vis.push(show);
                let ready = wanted.get(&id).copied();
                let turn_in = cat
                    .quests
                    .keys()
                    .any(|qid| q.is_active(qid) && q.turn_in(cat, qid, &id, w));
                let mark = if turn_in {
                    "turn_in"
                } else if !q.offers(cat, &id, w).is_empty()
                    || def
                        .and_then(|d| d.offers.as_ref())
                        .is_some_and(|c| q.check(cat, c, w))
                {
                    "available"
                } else if ready.is_some() {
                    "pending"
                } else {
                    ""
                };
                marks.push(mark);
            }
            let mut tracked = tracked_view(cat, q, &s.quests.dry, &|i| {
                let at = s.quests.held.iter().find(|(item, _)| *item == i);
                at.map_or((0, 0), |(_, n)| *n)
            });
            // The free weapon waits: one line more while the tutorial lasts and its giver is
            // about (the marker over their head stays).
            if q.onboarding(cat)
                && let Some(t) = &mut tracked
            {
                for (n, show) in s.quests.npcs.iter().zip(&vis) {
                    let def = cat.npc(&n.id);
                    let offers = def.and_then(|d| d.offers.as_ref());
                    if let Some(d) = def
                        && *show
                        && offers.is_some_and(|c| q.check(cat, c, w))
                    {
                        let first = d.name.split(' ').next().unwrap_or(&d.name);
                        let line = format!("{first}: a free training weapon");
                        t.lines.push((line, false, true));
                    }
                }
            }
            (vis, marks, tracked)
        });
        for (i, n) in s.quests.npcs.iter_mut().enumerate() {
            if n.visible != vis[i] {
                n.visible = vis[i];
                n.node.set_visible(n.visible);
                if let Some(st) = &mut n.stall {
                    st.set_visible(n.visible);
                }
            }
            if n.mark_kind != marks[i] {
                n.mark_kind = marks[i];
                if let Some(m) = &mut n.mark {
                    m.sprite.set_visible(!marks[i].is_empty());
                    if !marks[i].is_empty() {
                        m.play(marks[i]);
                    }
                }
            }
        }
        s.quests.hud.set(tracked);
        self.quests_meanwhile(s);
        let over = crate::logic::quests::places::first_light_over(&self.character.quests);
        if let Some((sp, _)) = &mut s.quests.arrival
            && sp.sprite.is_visible() != over
        {
            sp.sprite.set_visible(over);
            if over {
                godot_print!("[quest] the first light over is at the shrine");
            }
        }
    }

    /// The tracker's line on what fits while the quest leads too far up: looked up anew when the quest,
    /// its step or the level is another, and now and then.
    fn quests_meanwhile(&mut self, s: &mut Session) {
        let q = &self.character.quests;
        let id = q.followed(quests()).unwrap_or_default();
        let step = q.active.get(&id).map_or(0, |p| p.step);
        let level = self.character.combat_level();
        let now = (id, step, level);
        if s.quests.way_for == now && s.time < s.quests.way_at {
            return;
        }
        (s.quests.way_for, s.quests.way_at) = (now, s.time + WAY_EVERY);
        let hunts = crate::logic::way::open_hunts(&self.character);
        let line = self.with_quests(s, |q, w| {
            crate::logic::way::Traveller {
                cat: quests(),
                q,
                w,
                world: &s.zone.world,
                been: &s.zone.progress.discovered,
                level,
                hunts,
                alone: s.remotes.is_empty(),
            }
            .meanwhile()
        });
        s.quests.hud.set_meanwhile(line);
    }

    /// UI tour: a long line on what fits meanwhile, until the next look.
    pub(super) fn meanwhile_sample(&mut self, s: &mut Session) {
        s.quests.way_at = s.time + WAY_EVERY;
        let line = "train in Cinderworks Gate, foes level 32";
        s.quests.hud.set_meanwhile(Some(line.to_owned()));
    }

    /// The zones the followed quest leads to.
    pub(super) fn quest_way(&self, s: &Session) -> Vec<String> {
        let (q, w) = (&self.character.quests, CharWorld(&self.character));
        let been = &s.zone.progress.discovered;
        let to = |id: String| {
            crate::logic::quests::places::leads_to(quests(), q, &w, &s.zone.world, been, &id)
        };
        q.followed(quests()).map(to).unwrap_or_default()
    }

    /// Evaluates a quest condition for this character now.
    pub(super) fn quests_check_cond(
        &mut self,
        s: &Session,
        c: &crate::logic::quests::data::Cond,
    ) -> bool {
        let cat = quests();
        self.with_quests(s, |q, w| q.check(cat, c, w))
    }

    /// Test helpers: move the open dialogue on / show its text / close it.
    pub(super) fn quests_dialogue_next(&mut self, s: &mut Session) {
        let Some(t) = &mut s.quests.talk else { return };
        if !t.ui.typing_done() {
            t.ui.finish_typing();
            return;
        }
        if !t.choices.is_empty() {
            return;
        }
        let moved = t.run.advance(quests());
        for e in &moved.effects {
            self.quests_effect(s, e);
        }
        if moved.ended {
            self.quests_end_dialogue(s, true);
        } else {
            self.quests_show_line(s);
        }
    }

    pub(super) fn quests_finish_typing(&mut self, s: &mut Session) {
        if let Some(t) = &mut s.quests.talk {
            t.ui.finish_typing();
            let c: Vec<String> = t.choices.iter().map(|(_, c)| c.clone()).collect();
            t.ui.set_choices(&c, t.sel);
            t.ui.set_hint(!c.is_empty());
        }
    }

    pub(super) fn quests_close_dialogue(&mut self, s: &mut Session) {
        self.quests_end_dialogue(s, false);
    }

    /// Queues a quest event from code that doesn't hold the session.
    pub(super) fn quest_event_now(&mut self, ev: QuestEvent) {
        if let Some(s) = &mut self.session {
            s.quests.push(ev);
        }
    }

    /// After the local player's tick: tutorial actions.
    pub(super) fn quests_after_player(
        &mut self,
        s: &mut Session,
        out: &crate::nodes::player::TickOut,
    ) {
        let e = &out.events;
        if e.wall_jumped {
            s.quests.push(QuestEvent::Action(Action::WallJump));
        } else if e.air_jumped {
            s.quests.push(QuestEvent::Action(Action::AirJump));
        } else if e.jumped {
            s.quests.push(QuestEvent::Action(Action::Jump));
        }
        if e.dashed {
            s.quests.push(QuestEvent::Action(Action::Dash));
        }
        if e.attack.is_some() {
            s.quests.push(QuestEvent::Action(Action::Slash));
        }
        // Running: one "move" per 3 tiles in one direction.
        let x = s.player.bind().feet().x;
        let vx = (x - s.quests.last_x) * 60.0;
        s.quests.last_x = x;
        if vx.abs() > 20.0 && vx.abs() < 600.0 {
            let dir = vx.signum();
            if dir != s.quests.run_dir {
                s.quests.run_dir = dir;
                s.quests.run_px = 0.0;
            }
            s.quests.run_px += vx.abs() / 60.0;
            if s.quests.run_px >= 48.0 {
                s.quests.run_px = -1.0e9;
                s.quests.push(QuestEvent::Action(Action::Move));
            }
        }
    }

    /// Per tick, before the zone's props: NPCs, the dialogue, quest events and checks.
    pub(super) fn quests_tick(&mut self, s: &mut Session, dt: f32) {
        s.quests.hud.tick(dt);
        s.quests.sound_t = (s.quests.sound_t - dt).max(0.0);
        self.quest_test_tick(s, dt);
        self.quests_npcs(s, dt);
        self.quests_say_rest(s);
        if s.quests.talk.is_some() {
            self.quests_dialogue_tick(s, dt);
        }
        let held = self.quests_held();
        if held != s.quests.held {
            s.quests.held = held;
            self.quests_refresh(s);
        }
        // Events.
        let mut events = std::mem::take(&mut s.quests.events);
        if s.coop.duel.on() {
            // (What one does in a duel is no lesson learnt.)
            events.retain(|e| !matches!(e, QuestEvent::Action(_) | QuestEvent::Ability { .. }));
        }
        self.challenges_quest_events(s, &events);
        self.deeds_quest_events(s, &events);
        if !events.is_empty() {
            let cat = quests();
            let near = self.quests_near_things(s);
            let mut notes = Vec::new();
            for mut ev in events {
                if let QuestEvent::Emote { near: n, .. } | QuestEvent::Music { near: n, .. } =
                    &mut ev
                {
                    *n = near.clone();
                }
                notes.extend(self.with_quests(s, |q, w| q.on_event(cat, &ev, w)));
            }
            self.quests_notes(s, notes);
            let fallen: Vec<_> = std::mem::take(&mut s.quests.fallen).into_iter().collect();
            self.quests_none_left(s, &fallen);
        }
        s.quests.check_t -= dt;
        if s.quests.check_t <= 0.0 {
            s.quests.check_t = CHECK_EVERY;
            // Somebody rested, or they are back on their own: no longer empty.
            if !s.quests.dry.is_empty() {
                let up = Self::quests_standing(s).0;
                let rested = s.zone.resting.is_some();
                s.quests.dry.retain(|k| !rested && !up.contains(k.as_str()));
            }
            let arrived = std::mem::take(&mut s.quests.arrived);
            self.quests_none_left(s, &arrived);
            let cat = quests();
            let notes = self.with_quests(s, |q, w| q.tick(cat, CHECK_EVERY, w));
            self.quests_notes(s, notes);
            self.quests_refresh(s);
        }
    }

    /// Which kinds of the zone's own foes still stand where one can get at them, and which have
    /// fallen. One behind a shut gate doesn't stand: nobody looking for more can see a way to it.
    fn quests_standing(
        s: &Session,
    ) -> (
        std::collections::BTreeSet<&'static str>,
        std::collections::BTreeSet<&'static str>,
    ) {
        let shut = s.zone.props.as_ref().map(|p| p.closed_gate_cells());
        let near = shut
            .filter(|g| !g.is_empty())
            .map(|g| s.zone.zone().open_from(s.player.bind().feet(), &g))
            .filter(|n| !n.is_empty());
        let mut standing = std::collections::BTreeSet::new();
        let mut down = std::collections::BTreeSet::new();
        for e in s.enemies.values() {
            let e = e.bind();
            if e.brain().summon_only || e.is_boss() || e.id.0 == crate::logic::minis::MINI_ID {
                continue;
            }
            if !e.stands() {
                down.insert(e.kind_key());
            }
            let shut_in = near.as_ref().is_some_and(|n| {
                let c = e.center();
                !n.contains(&((c.x / TILE).floor() as i32, (c.y / TILE).floor() as i32))
            });
            if (e.stands() || e.brain().rest_pending()) && !shut_in {
                standing.insert(e.kind_key());
            }
        }
        (standing, down)
    }

    /// Every foe of one of `kinds` here is down (the last just fell, or we came back to a cleared
    /// zone) while a quest or bounty wants more of them: say that a rest brings them back, for they
    /// don't return by themselves (once, for the first), and keep it in the tracker.
    fn quests_none_left(&mut self, s: &mut Session, kinds: &[&'static str]) {
        // (Dives and trials have their own rules: a rest changes nothing there.)
        if kinds.is_empty() || s.sounding.room.is_some() || s.trials.room.is_some() {
            return;
        }
        let (standing, down) = Self::quests_standing(s);
        let mut said = false;
        for kind in kinds {
            if standing.contains(kind) || !down.contains(kind) {
                continue;
            }
            let ev = QuestEvent::Kill {
                kind: (*kind).to_owned(),
                elite: false,
                boss: false,
            };
            let wanted = crate::logic::bounties::wants_kill(&self.character, kind)
                || self.with_quests(s, |q, w| q.wants_kill(quests(), &ev, w));
            if !wanted || !s.quests.dry.insert((*kind).to_owned()) {
                continue;
            }
            godot_print!("[quest] none left here: {kind}");
            if !said {
                said = true;
                s.toast(format!(
                    "No {} left standing here. Rest at a shrine or waypoint to bring them back.",
                    crate::logic::bounties::kind_plural(kind)
                ));
            }
        }
    }

    /// What the player stands next to, for emote objectives.
    fn quests_near_things(&self, s: &Session) -> Vec<String> {
        let feet = s.player.bind().feet();
        let mut v = Vec::new();
        let zone = s.zone.zone();
        let close = |p: V2| (p.x - feet.x).abs() < 48.0 && (p.y - feet.y).abs() < 48.0;
        if zone.waypoint().is_some_and(|w| close(w.feet())) {
            v.push("waypoint".to_owned());
        }
        if zone.shrine().is_some_and(|w| close(w.feet())) {
            v.push("shrine".to_owned());
        }
        for n in &s.quests.npcs {
            if n.visible && close(n.pos) {
                v.push(n.id.clone());
            }
        }
        v
    }

    fn quests_npcs(&mut self, s: &mut Session, dt: f32) {
        let feet = s.player.bind().feet();
        let speaking = s
            .quests
            .talk
            .as_ref()
            .filter(|t| !t.ui.typing_done())
            .map(|t| t.speaker.clone());
        let in_talk = s.quests.talk.as_ref().map(|t| t.run.npc.clone());
        let cat = quests();
        // One bark at a time: two NPCs a few tiles apart would print over each other.
        let mut barking = s.quests.npcs.iter().any(|n| n.bark.is_some());
        let marks: Vec<Rect2> = s
            .quests
            .npcs
            .iter()
            .filter_map(NpcView::mark_rect)
            .collect();
        let zone_w = s.zone.zone().width as f32 * TILE;
        if let Some((sp, _)) = &mut s.quests.arrival {
            sp.advance(dt);
        }
        for n in s.quests.npcs.iter_mut() {
            if let Some(sp) = &mut n.sprite {
                let want = if speaking.as_deref() == Some(n.id.as_str()) {
                    "talk"
                } else {
                    "idle"
                };
                // (What hides under a sheet has no mouth to move.)
                if sp.anim() != want && sp.has_anim(want) {
                    sp.play(want);
                }
                sp.advance(dt);
                // Face the player.
                sp.sprite.set_flip_h(feet.x < n.pos.x - 2.0);
            }
            if let Some(m) = &mut n.mark {
                m.advance(dt);
            }
            if let Some((l, t)) = &mut n.bark {
                *t -= dt;
                // The dialogue box speaks now.
                if in_talk.is_some() {
                    *t = t.min(BARK_CUT);
                }
                l.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, t.clamp(0.0, 1.0)));
                if *t <= 0.0 {
                    l.queue_free();
                    n.bark = None;
                }
            }
            if !n.visible {
                continue;
            }
            let dx = (n.pos.x - feet.x).abs();
            let dy = (n.pos.y - feet.y).abs();
            // Barks when walking by.
            n.bark_cd -= dt;
            if n.bark_cd <= 0.0 && dx < BARK_RANGE && dy < 40.0 && in_talk.is_none() && !barking {
                n.bark_cd = BARK_COOLDOWN;
                let now = cat.npc(&n.id).map(|d| {
                    let (q, w) = (&self.character.quests, CharWorld(&self.character));
                    q.barks(cat, d, &w)
                });
                if let Some(lines) = now.filter(|l| !l.is_empty()) {
                    let k = (s.time * 7.0) as usize % lines.len();
                    godot_print!("[quest] {} in passing: {}", n.id, lines[k]);
                    n.say(lines[k], &marks, zone_w);
                    barking = true;
                }
            }
        }
        s.quests.near = s.interact.of(Source::Npc);
        s.quests.prompt = s.quests.near.and_then(|i| {
            cat.npc(&s.quests.npcs[i].id)
                .map(|d| format!("Up: talk to {}", d.name))
        });
        if s.quests.talk.is_some() {
            s.quests.prompt = None;
            return;
        }
        if let Some(i) = s.quests.near
            && s.interact.pressed_on(Source::Npc, i)
        {
            let id = s.quests.npcs[i].id.clone();
            self.quests_talk_to(s, &id);
        }
    }

    /// NPCs the player could talk to, for the interaction arbiter.
    pub(super) fn quests_candidates(&self, s: &Session, _feet: V2, out: &mut Vec<Candidate>) {
        for (i, n) in s.quests.npcs.iter().enumerate() {
            if n.visible && n.interactive {
                out.push(Candidate::new(Source::Npc, i, n.pos, TALK_REACH).vertical(24.0, 24.0));
            }
        }
    }

    /// Opens `npc`'s current dialogue. Returns false if they have nothing to say.
    pub(super) fn quests_talk_to(&mut self, s: &mut Session, npc: &str) -> bool {
        if s.quests.talk.is_some() {
            return false;
        }
        let cat = quests();
        let Some(id) = self.with_quests(s, |q, w| dialogue::pick(cat, q, npc, w)) else {
            return false;
        };
        let Some((run, fx)) = Run::start(cat, &id) else {
            return false;
        };
        s.quests.rest = None;
        godot_print!("[dialogue] {npc}: {id}");
        self.quests_open_box(s, run, false);
        for e in fx {
            self.quests_effect(s, &e);
        }
        self.quests_show_line(s);
        true
    }

    /// What Wick still had to say when we asked for the rack, now that it is closed.
    fn quests_say_rest(&mut self, s: &mut Session) {
        if s.quests.talk.is_some() || self.station_is_open() {
            return;
        }
        let Some(run) = s.quests.rest.take() else {
            return;
        };
        // (Gone from there meanwhile, or down.)
        if s.quests.npc_pos(&run.npc).is_none() || !s.combat.vitals.is_alive() {
            return;
        }
        godot_print!("[dialogue] {}: {} goes on", run.npc, run.id);
        self.quests_open_box(s, run, true);
        self.quests_show_line(s);
    }

    /// `counted`: this talk has counted already.
    fn quests_open_box(&mut self, s: &mut Session, run: Run, counted: bool) {
        let npc = run.npc.clone();
        let ui = DialogueBox::new(&mut s.quests.layer);
        let voice = (quests().npc(&npc)).map_or("mid".to_owned(), |d| d.voice.clone());
        s.quests.talk = Some(Talk {
            run,
            ui,
            choices: Vec::new(),
            sel: 0,
            speaker: npc,
            open: None,
            counted,
            age: 0.0,
            voice,
            bot_t: 0.0,
        });
        s.send(ClientMsg::Event(GameEvent::Talking { active: true }));
        audio::play("dialogue_open");
    }

    /// A hub station was used: its keeper's dialogue (the station opens from a choice).
    pub(super) fn quests_station(&mut self, s: &mut Session, screen: OpenScreen) {
        let keeper = quests()
            .npcs
            .values()
            .find(|n| n.station == Some(screen))
            .map(|n| n.id.clone());
        // Repeat visitors go straight to the station: once you've met the keeper, their
        // dialogue only opens when they have something for you (a quest marker over them).
        let straight = keeper.as_ref().is_some_and(|k| {
            self.character.quests.talked.contains_key(k)
                && s.quests
                    .npcs
                    .iter()
                    .find(|n| &n.id == k)
                    .is_none_or(|n| n.mark_kind.is_empty())
        });
        if let Some(k) = keeper
            && !straight
            && self.quests_talk_to(s, &k)
        {
            return;
        }
        self.open_station(s, screen_of(screen));
    }

    fn quests_show_line(&mut self, s: &mut Session) {
        let cat = quests();
        let Some(run) = s.quests.talk.as_ref().map(|t| t.run.clone()) else {
            return;
        };
        let Some(view) = self.with_quests(s, |q, w| run.view(cat, q, w)) else {
            self.quests_end_dialogue(s, true);
            return;
        };
        let (name, role, color, portrait) = if view.speaker == "player" {
            (
                self.character.name.clone(),
                String::new(),
                theme::text(),
                String::new(),
            )
        } else {
            let d = cat.npc(&view.speaker);
            (
                d.map_or(view.speaker.clone(), |d| d.name.clone()),
                d.map_or(String::new(), |d| d.role.clone()),
                d.map_or(theme::COL_ACCENT, |d| npc_color(d.color)),
                d.map_or(String::new(), |d| d.portrait.clone()),
            )
        };
        let Some(t) = &mut s.quests.talk else { return };
        t.speaker = view.speaker.clone();
        t.voice = if view.speaker == "player" {
            "player".into()
        } else {
            cat.npc(&view.speaker)
                .map_or("mid".to_owned(), |d| d.voice.clone())
        };
        let text = fill_keys(&view.text, &crate::nodes::prefs::key_label);
        t.ui.show_line(&name, &role, color, &portrait, &text);
        if speech::on() {
            let mut said = format!("{name}: {text}");
            if !view.choices.is_empty() {
                // (The first one is chosen: say where the list begins.)
                said.push_str("\nYou can say");
                for (i, (_, c)) in view.choices.iter().enumerate() {
                    said.push_str(&format!("\n{}, {c}", i + 1));
                }
            }
            speech::say_as("dialogue", &said, speech::Priority::Talk);
        }
        t.choices = view.choices;
        t.sel = 0;
        t.ui.set_hint(false);
        godot_print!("[dialogue] {}: {}", view.speaker, view.text);
    }

    fn quests_dialogue_tick(&mut self, s: &mut Session, dt: f32) {
        let bot = self.opts.bot || s.quests.test.as_ref().is_some_and(|t| t.autopilot());
        // (`--wait-for-party=N`: it stays in its talk until they are there.)
        let stays = bot && self.party_missing(s);
        let Some(t) = &mut s.quests.talk else { return };
        t.age += dt;
        let typed = t.ui.type_on(dt);
        if typed > 0 && t.ui.typing_done() {
            let c: Vec<String> = t.choices.iter().map(|(_, c)| c.clone()).collect();
            t.ui.set_choices(&c, t.sel);
            t.ui.set_hint(!c.is_empty());
        }
        // Blips: one per few letters, pitched per voice group.
        if typed > 0 {
            t.bot_t += typed as f32;
            if t.bot_t >= 3.0 {
                t.bot_t = 0.0;
                audio::play(&format!("dialogue_blip_{}", t.voice));
            }
        }
        if t.age < 0.05 {
            return;
        }
        let i = Input::singleton();
        let just = |a: &str| !bot && i.is_action_just_pressed(a);
        let step = if bot {
            0
        } else {
            crate::nodes::hands::list_step()
        };
        let (confirm, cancel, up, down) = if bot {
            // Scripted: next / first choice every 0.2 s.
            let go = (t.age * 5.0) as u32 != ((t.age - dt) * 5.0) as u32;
            (go && !stays, false, false, false)
        } else {
            (
                just("jump") || just("attack") || just("ui_accept"),
                crate::nodes::hands::back(),
                step < 0,
                step > 0,
            )
        };
        if cancel {
            self.quests_end_dialogue(s, false);
            return;
        }
        let Some(t) = &mut s.quests.talk else { return };
        if !t.ui.typing_done() {
            if confirm {
                t.ui.finish_typing();
                let c: Vec<String> = t.choices.iter().map(|(_, c)| c.clone()).collect();
                t.ui.set_choices(&c, t.sel);
                t.ui.set_hint(!c.is_empty());
            }
            return;
        }
        let n = t.choices.len();
        if n > 0 && (up || down) {
            t.sel = if up {
                (t.sel + n - 1) % n
            } else {
                (t.sel + 1) % n
            };
            let c: Vec<String> = t.choices.iter().map(|(_, c)| c.clone()).collect();
            t.ui.set_choices(&c, t.sel);
            speech::choice(&c[t.sel]);
            audio::play(crate::logic::audio::ev::UI_MOVE);
        }
        if !confirm {
            return;
        }
        let cat = quests();
        let moved = if n > 0 {
            let pick = if bot {
                s.quests
                    .test
                    .as_ref()
                    .map_or(0, |q| q.pick(&t.run, &t.choices))
            } else {
                t.sel
            };
            let idx = t.choices[pick].0;
            godot_print!("[dialogue] chose: {}", t.choices[pick].1);
            audio::play(crate::logic::audio::ev::UI_CONFIRM);
            t.run.choose(cat, idx)
        } else {
            t.run.advance(cat)
        };
        for e in &moved.effects {
            self.quests_effect(s, e);
        }
        if moved.ended {
            self.quests_end_dialogue(s, true);
        } else if dialogue::shown_first(&moved) {
            // The talk counts from here on, as it did at its end: the rack gives nothing before the
            // first quest is handed in. What is left of it follows once the rack is closed.
            let rest = s.quests.talk.as_ref().map(|t| t.run.clone());
            self.quests_end_dialogue(s, true);
            s.quests.rest = rest;
        } else {
            self.quests_show_line(s);
        }
    }

    /// Closes the dialogue. A dialogue that ran to its end counts as talking to the NPC.
    fn quests_end_dialogue(&mut self, s: &mut Session, finished: bool) {
        let Some(mut t) = s.quests.talk.take() else {
            return;
        };
        t.ui.free();
        speech::end_talk();
        s.send(ClientMsg::Event(GameEvent::Talking { active: false }));
        let npc = t.run.npc.clone();
        godot_print!(
            "[dialogue] end {} ({})",
            t.run.id,
            if finished { "finished" } else { "left" }
        );
        if finished && !t.counted {
            s.quests.push(QuestEvent::Talk {
                npc: npc.clone(),
                dialogue: t.run.id.clone(),
            });
            let first = self.character.quests.record_talk(&npc, unix_now());
            if first {
                let x = &quests().xp;
                let skill = x.met_skill.clone();
                self.quests_xp(s, &skill, x.rate("met"));
            }
        }
        self.save_character_soon();
        if t.open == Some(OpenScreen::Instruments) {
            self.music_open_shelf(s);
        }
        if t.open == Some(OpenScreen::Haul) {
            self.haul_menu(s);
        }
        // (Left before the end, the first quest isn't handed in: the rack would refuse everything.
        // Wick asks again.)
        let shut = !finished && !crate::logic::gift::waiting(&self.character.quests);
        if let Some(screen) = t
            .open
            .filter(|o| !matches!(o, OpenScreen::Instruments | OpenScreen::Haul))
            .filter(|o| *o != OpenScreen::Rack || !shut)
        {
            self.open_station(s, screen_of(screen));
        }
    }

    fn quests_xp(&mut self, s: &mut Session, skill: &str, base: f32) {
        if base <= 0.0 || skills().skill(skill).is_none() {
            return;
        }
        let lvl = self.character.skill_level(skill);
        let xp = crate::logic::skills::xp::scaled(skills(), base, lvl).round() as u32;
        godot_print!("[quest] xp {skill}+{xp}");
        self.skills_grant(s, skill, xp);
    }

    /// Applies one dialogue / step effect.
    pub(super) fn quests_effect(&mut self, s: &mut Session, e: &Effect) {
        let cat = quests();
        match e {
            Effect::Start(q) => {
                let notes = self.with_quests(s, |qs, w| qs.start(cat, q, w));
                self.quests_notes(s, notes);
            }
            Effect::Retry(q) => {
                self.character.quests.retry(cat, q);
                godot_print!("[quest] retry {q}");
            }
            Effect::Flag(f) => {
                self.character.quests.flags.insert(f.clone());
                godot_print!("[quest] flag {f}");
            }
            Effect::Unflag(f) => {
                self.character.quests.flags.remove(f);
            }
            Effect::Give { item, n } => self.quests_give(s, *item, *n, false),
            Effect::Take { item, n } => {
                self.character.remove_items(*item, *n);
            }
            Effect::Coins(c) => {
                self.character.earn(*c);
                s.rpg.hud.push(
                    &format!("+{}", crate::logic::econ::coins(*c)),
                    theme::COL_COIN,
                );
                audio::play(crate::logic::audio::ev::COIN);
            }
            Effect::Pay(c) => {
                self.character.coins = self.character.coins.saturating_sub(*c);
            }
            Effect::Open(screen) => {
                if let Some(t) = &mut s.quests.talk {
                    t.open = Some(*screen);
                }
            }
            Effect::Waypoint(z) => {
                if s.zone.progress.unlock_waypoint(z) {
                    s.zone.save_progress();
                    let name = s.zone.world.zone(z).map_or(z.clone(), |d| d.name.clone());
                    s.toast(format!("Waypoint lit: {name}"));
                }
            }
            Effect::Xp { skill, rate, mul } => {
                let base = cat.xp.rate(rate) * mul;
                self.quests_xp(s, skill, base);
            }
            Effect::Title(t) => {
                if self.quests_unlock(s, |a| a.titles.insert(t.clone())) {
                    let name = crate::logic::compendium::title_name(t).unwrap_or(t);
                    s.toast(format!("Title unlocked: {name}"));
                    self.econ_mark_dirty();
                }
            }
            Effect::Dye(d) => {
                if self.quests_unlock(s, |a| a.dyes.insert(d.clone())) {
                    let name = crate::logic::cosmetics::DYE_CATALOG
                        .iter()
                        .find(|x| x.id == d)
                        .map_or(d.as_str(), |x| x.name);
                    s.toast(format!("Dye unlocked: {name}"));
                    self.econ_mark_dirty();
                }
            }
            // (`game/companions.rs` announces it and takes it out.)
            Effect::Companion(id) => {
                match self.with_account(|_, a| crate::logic::companion::bond::grant(a, id)) {
                    Ok(true) => self.econ_mark_dirty(),
                    Ok(false) => self.companion_again(s, id),
                    Err(e) => s.toast(e),
                }
            }
            Effect::SkipOnboarding => {
                let notes = self.with_quests(s, |q, w| q.skip_onboarding(cat, w));
                godot_print!("[quest] tutorial skipped");
                self.quests_notes(s, notes);
            }
        }
    }

    /// A quest's reward for the account. False if it had that (or can't be saved: it says so).
    fn quests_unlock(&mut self, s: &mut Session, f: impl FnOnce(&mut Account) -> bool) -> bool {
        self.with_account(|_, a| f(a)).unwrap_or_else(|e| {
            s.toast(e);
            false
        })
    }

    /// Into the bag; `named`: something on screen said what it is.
    fn quests_give(&mut self, s: &mut Session, item: u16, n: u16, named: bool) {
        let it = Item::new(item, n.max(1));
        let name = it.display_name();
        if self.character.add_item(it).is_ok() && !named {
            s.rpg.hud.push(&format!("Received {name}"), theme::good());
        }
    }

    /// Shows / applies what the quest engine reported.
    fn quests_notes(&mut self, s: &mut Session, notes: Vec<Note>) {
        let cat = quests();
        let mut queue: std::collections::VecDeque<Note> = notes.into();
        let mut any = false;
        while let Some(n) = queue.pop_front() {
            any = true;
            match n {
                Note::Started(q) => {
                    let name = cat.quest(&q).map_or(q.clone(), |d| d.name.clone());
                    godot_print!("[quest] started {q}");
                    s.quests.hud.banner("New quest", &name, 3.0);
                    audio::play("quest_accepted");
                }
                Note::Progress {
                    quest,
                    step,
                    obj,
                    now,
                    of,
                } => {
                    godot_print!("[quest] progress {quest} #{obj} {now}/{of}");
                    let Some(q) = cat.quest(&quest) else { continue };
                    if now >= of
                        && let Some(o) = q.steps.get(step).and_then(|st| st.objectives.get(obj))
                    {
                        if s.quests.sound_t <= 0.0 {
                            audio::play("quest_updated");
                            s.quests.sound_t = 0.4;
                        }
                        let key = objective_skill_key(o);
                        if s.quests.paid.insert((quest.clone(), step, obj))
                            && let Some(skill) = cat.xp.objective_skill.get(key).cloned()
                        {
                            self.quests_xp(s, &skill, cat.xp.rate("objective"));
                        }
                    }
                }
                Note::StepDone { quest, step } => {
                    godot_print!("[quest] step done {quest} #{step}");
                    let effects = cat
                        .quest(&quest)
                        .and_then(|q| q.steps.get(step))
                        .map(|st| st.effects.clone())
                        .unwrap_or_default();
                    for e in effects {
                        if !matches!(e, Effect::Flag(_) | Effect::Unflag(_)) {
                            self.quests_effect(s, &e);
                        }
                    }
                }
                Note::Completed(q) => {
                    self.companion_deed(s, crate::logic::companion::Deed::Quest);
                    let Some(def) = cat.quest(&q) else { continue };
                    godot_print!("[quest] complete {q}");
                    s.quests.hud.banner("Quest complete", &def.name, 3.5);
                    audio::play("quest_complete");
                    let r = def.rewards.clone();
                    // (A title or dye is announced as it is unlocked.)
                    let told = crate::logic::quests::data::Rewards {
                        title: None,
                        dye: None,
                        ..r.clone()
                    };
                    let lines = reward_lines(
                        &told,
                        &|i| item_def(i).map_or(format!("#{i}"), |d| d.name.to_owned()),
                        &|sk| skills().skill(sk).map_or(sk.to_owned(), |d| d.name.clone()),
                        &|_, v| super::travel::zone_label(s, v),
                    );
                    s.rpg.hud.push(
                        &format!("Quest complete: {}  ({})", def.name, lines.join(", ")),
                        theme::COL_ACCENT,
                    );
                    if r.coins > 0 {
                        self.character.earn(r.coins);
                    }
                    // (The line above names them.)
                    for (item, n) in &r.items {
                        self.quests_give(s, *item, *n, true);
                    }
                    for x in &r.xp {
                        let base = cat.xp.rate(&x.rate) * x.mul;
                        self.quests_xp(s, &x.skill, base);
                    }
                    if let Some(t) = &r.title {
                        self.quests_effect(s, &Effect::Title(t.clone()));
                    }
                    if let Some(d) = &r.dye {
                        self.quests_effect(s, &Effect::Dye(d.clone()));
                    }
                    if let Some(z) = &r.waypoint {
                        self.quests_effect(s, &Effect::Waypoint(z.clone()));
                    }
                    if def.is_main() && def.next.is_none() {
                        godot_print!("[quest] main chain complete");
                    }
                }
                Note::RaceFailed(q) => {
                    godot_print!("[quest] race failed {q}");
                    let giver = cat
                        .quest(&q)
                        .and_then(|d| cat.npc(&d.giver))
                        .map_or("the quest giver", |n| n.name.as_str());
                    s.toast(format!("Out of time! Talk to {giver} to try again."));
                }
                Note::Delivered { item, n, npc } => {
                    let name = item_def(item).map_or("items", |d| d.name);
                    godot_print!("[quest] delivered {item}x{n} to {npc}");
                    s.rpg
                        .hud
                        .push(&format!("Handed over {name} x{n}"), theme::dim());
                }
            }
        }
        if any {
            self.save_character();
            self.quests_refresh(s);
        }
    }

    /// Another player started / stopped talking to someone: a small bubble over them.
    pub(super) fn quests_on_remote_talking(
        &mut self,
        s: &mut Session,
        from: PlayerId,
        active: bool,
    ) {
        s.quests.stops_talking(from);
        if !active {
            return;
        }
        let Some(r) = s.remotes.get_mut(&from) else {
            return;
        };
        godot_print!("[quest] #{} is talking", from.0);
        let Some(sp) = SheetSprite::new(NPCS_MANIFEST, "marks", "talking") else {
            return;
        };
        let mut sp = sp;
        sp.sprite
            .set_material(&crate::nodes::lighting::unshaded_material());
        let mut n = Node2D::new_alloc();
        n.set_position(Vector2::new(10.0, -40.0));
        n.set_z_index(6);
        n.set_visibility_layer(crate::nodes::display::part::NAMES);
        n.add_child(&sp.sprite);
        r.add_child(&n);
        s.quests.talking.insert(from, n);
    }

    /// Quest zones on the world map: a gold diamond with the quest name in the legend.
    pub(super) fn quests_map_marks(&mut self, s: &Session, root: &mut Gd<godot::classes::Control>) {
        let world = &s.zone.world;
        let mine = self.character.combat_level();
        let marks = self.with_quests(s, |q, w| {
            crate::logic::quests::places::zone_marks(quests(), q, w, world)
        });
        crate::nodes::world_map::add_quest_marks(root, &s.zone.world, mine, &marks);
    }
}

fn screen_of(o: OpenScreen) -> super::station::Screen {
    use super::station::Screen;
    match o {
        OpenScreen::Shop => Screen::Shop,
        OpenScreen::Forge => Screen::Forge,
        OpenScreen::Stash => Screen::Stash,
        OpenScreen::Board => Screen::Board,
        // (`quests_end_dialogue` sends these to `game/music_book.rs` and `game/haul.rs`.)
        OpenScreen::Instruments | OpenScreen::Haul => Screen::Shop,
        OpenScreen::Rack => Screen::Rack,
    }
}

/// The tracker's content for the tracked quest.
/// `dry`: the kinds none of which stand in this zone any more ([`Game::quests_none_left`]).
fn tracked_view(
    cat: &QuestCatalog,
    q: &QuestSave,
    dry: &std::collections::BTreeSet<String>,
    held: crate::logic::quests::text::Held,
) -> Option<Tracked> {
    let id = q.tracked.clone().or_else(|| q.pick_tracked(cat))?;
    let def = cat.quest(&id)?;
    let p = q.active.get(&id)?;
    let step = def.steps.get(p.step)?;
    let mut lines: Vec<(String, bool, bool)> = step_lines(def, p, held)
        .into_iter()
        .map(|(t, d, o)| (fill_keys(&t, &crate::nodes::prefs::key_label), d, o))
        .collect();
    // (The message that says so is gone after a few seconds; the empty zone isn't.)
    for ((line, done, _), o) in lines.iter_mut().zip(&step.objectives) {
        if let crate::logic::quests::data::ObjKind::Kill { kind: Some(k), .. } = &o.kind
            && !*done
            && dry.contains(k)
        {
            line.push_str(" (none left here: rest)");
        }
    }
    if p.failed {
        lines.push(("Out of time - talk to the giver".into(), false, false));
    }
    Some(Tracked {
        quest: def.name.clone(),
        main: def.is_main(),
        step: step.text.clone(),
        lines,
    })
}
