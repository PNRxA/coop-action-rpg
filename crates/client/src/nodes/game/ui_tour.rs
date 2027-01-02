//! `--ui-tour[=DIR]`: walks every screen the game can show solo (title, character select,
//! creator, play menu, settings tabs, the HUD, a dialogue, every character-menu tab and a skill
//! tree, the dressing room, every station, the world map, a waypoint menu, the pause menu, the
//! emote wheel, chat and a busy HUD: boss bar + world event + a party of eight + toasts + quest
//! banner + chat), runs the layout check (`nodes/ui_check.rs`) on each and, with a display,
//! saves `DIR/<family>_<screen>.png`. Logs `[ui-tour] total N issue(s)` and quits.
//!
//! `--ui-tour-pad` shows gamepad prompts instead of keys (the gallery's pad variant);
//! `--ui-tour-ui=125|150` runs it at that UI scale, `--ui-tour-large-text` with the larger
//! font, `--ui-tour-largest-text` with the largest, `--ui-tour-plain-font` with the smooth
//! typeface and `--ui-tour-contrast` with the high-contrast UI (each saved in the run's profile);
//! `--ui-tour-only=a,b` runs only the named steps (and the ones they build on, [`needs`]);
//! `--ui-tour-scale=N` captures the whole window (N x 640x360, set by the caller with
//! `--resolution` and the saved window size) instead of the 640x360 view, through X11's
//! `import` (the gallery's window-size variants under xvfb).
//! The busy HUD uses made-up party rows and a made-up boss bar ([`fake`]); nothing else is
//! faked. The inspect panel is opened on a made-up player standing next to us (a dressed look,
//! title, gear and skills), and the trade window with made-up offers; what co-op really looks
//! like is captured by the co-op stages' own shot flags (`--party-shots`).

use std::cell::RefCell;

use godot::classes::{DisplayServer, Os};
use godot::prelude::*;

use coop_protocol::{EquipSlot, Rarity, Slot, StoreState};

use super::Game;
use super::host_window::{self, Page};
use super::menus::{Focus, Tab};
use super::station::Screen;
use crate::logic::access::Group;
use crate::logic::character::Look;
use crate::logic::companion::{Bond, bond};
use crate::logic::inventory::{Show, SortBy};
use crate::logic::items::Item;
use crate::logic::online::{self, DevTools, Line, Removal, Route, Row, Trip, Trouble};
use crate::logic::stats::WeaponClass;
use crate::nodes::combat_hud::PartyEntry;

/// Made-up HUD content for the busy-HUD shots (read by the combat HUD and the boss bar).
#[derive(Default)]
pub(crate) struct Fake {
    pub party: Vec<PartyEntry>,
    pub boss: Option<(String, i32, i32, u8, u8)>,
    /// A mini-boss's bar at the top.
    pub boss_top: bool,
    /// The real bag while a step shows a made-up one.
    pub bag: Option<crate::logic::inventory::Inventory>,
    /// The real stash, likewise.
    pub stash: Option<crate::logic::account::Stash>,
    /// The real weapon while the ranged and magic steps wield theirs.
    pub weapon: Option<Option<crate::logic::items::Item>>,
    /// A made-up Lantern Trial tracker is on screen (the trial tick leaves it alone).
    pub trial: bool,
    /// The real companions (unlocks, records, who is out) while the tour shows made-up ones.
    pub companions: Option<Real>,
    /// The real challenges and purse while the tour shows made-up ones.
    pub challenges: Option<super::challenges::Real>,
    /// The real account and tracked deed while the tour shows made-up ones.
    pub deeds: Option<super::deeds::Real>,
    /// The bag and the book of charts as they really are.
    charts: Option<super::charts::Real>,
    /// A made-up world event tracker is on screen (the event tick leaves it alone).
    pub event: bool,
    /// The real bindings and the modifier's way, while a layout for one hand is shown.
    pub controls: Option<(
        crate::logic::bindings::Bindings,
        crate::logic::prefs::HoldMode,
    )>,
    /// Menus and windows show what they have online.
    pub online: bool,
    /// An online server is known: hosting and joining with a code are offered.
    pub online_server: bool,
    /// The story is over: the pause menu has "Darker worlds".
    pub dusk: bool,
    /// Our world is online, as the Party window tells it.
    pub host: Option<super::host_window::Shown>,
    /// The World page is of a world hosted from inside a game.
    pub hosted: bool,
    /// The connection line of the HUD.
    pub net: Option<crate::nodes::hud::NetLine>,
    /// The strip of a duel; whether a duel's menu or card may stand without one to fight.
    pub duel: Option<crate::nodes::duel_hud::View>,
    pub duel_menu: bool,
    /// The real music, coins and lodging (it is given stands for instruments) while the tour
    /// shows made-up ones.
    pub music: Option<(
        crate::logic::music::MusicSave,
        u32,
        crate::logic::lodging::LodgingSave,
    )>,
}

/// The account's cosmetics and companions and the character's style.
pub(crate) type Real = (
    std::collections::BTreeSet<String>,
    std::collections::BTreeMap<String, Bond>,
    coop_protocol::Style,
);

thread_local! {
    static FAKE: RefCell<Fake> = RefCell::new(Fake::default());
}

/// Runs `f` on the made-up HUD content.
pub(crate) fn fake<R>(f: impl FnOnce(&mut Fake) -> R) -> R {
    FAKE.with(|x| f(&mut x.borrow_mut()))
}

type Step = (&'static str, u32, fn(&mut Game));

pub(super) struct UiTour {
    dir: Option<String>,
    steps: Vec<Step>,
    next: usize,
    /// Frames until the current step's capture.
    wait: u32,
    /// Name of the screen waiting for its capture.
    pending: Option<&'static str>,
    issues: usize,
    started: bool,
}

fn arg(prefix: &str) -> Option<String> {
    Os::singleton()
        .get_cmdline_user_args()
        .as_slice()
        .iter()
        .map(|a| a.to_string())
        .find_map(|a| a.strip_prefix(prefix).map(str::to_owned))
}

fn with_session(g: &mut Game, f: impl FnOnce(&mut Game, &mut super::Session)) {
    if let Some(mut s) = g.session.take() {
        f(g, &mut s);
        g.session = Some(s);
    }
}

/// The layouts for the right hand and the right half of a gamepad, or the player's own again.
fn one_hand(on: bool) {
    use crate::logic::bindings::Layout;
    if on {
        crate::nodes::prefs::update_unsaved(|s| {
            let was = (s.controls.clone(), s.access.ability_mod);
            fake(|f| {
                f.controls.get_or_insert(was);
            });
            Layout::RightHand.apply(&mut s.controls);
            Layout::RightPad.apply(&mut s.controls);
        });
    } else if let Some((controls, tap)) = fake(|f| f.controls.take()) {
        crate::nodes::prefs::update_unsaved(|s| {
            (s.controls, s.access.ability_mod) = (controls, tap);
        });
    }
}

fn close_all(g: &mut Game) {
    if crate::nodes::prefs::captions() {
        crate::nodes::prefs::update(|s| s.access.captions = false);
        crate::nodes::captions::clear();
    }
    g.hints_clear();
    fake(|f| {
        f.party.clear();
        f.boss = None;
        f.boss_top = false;
        f.online = false;
        f.online_server = false;
        f.dusk = false;
        f.host = None;
        f.net = None;
    });
    with_session(g, |g, s| g.duel_tour(s, 9));
    g.dev_close();
    // (Closing a station saves the account: the real one.)
    companions_back(g);
    if let Some(stash) = fake(|f| f.stash.take()) {
        g.account().stash = stash;
    }
    music_back(g);
    g.photo_tour_end();
    one_hand(false);
    g.close_menu();
    g.close_station();
    g.close_pause();
    if g.dressing_is_open() {
        g.close_dressing(false);
    }
    with_session(g, |g, s| {
        s.zone.close_overlay();
        if s.quests.dialogue_open() {
            g.quests_close_dialogue(s);
        }
        s.social.close_wheel_now();
        s.coop.wev.close_results();
        s.coop.trade.close();
        if let Some(mut w) = s.coop.window.take() {
            w.root.queue_free();
        }
        g.world_page_close(s);
        g.host_window_close(s);
        if fake(|f| std::mem::take(&mut f.event)) {
            Game::wev_tour_clear(s);
        }
        fake(|f| f.trial = false);
        g.trials_tour_clear(s);
        s.social.close_chat_now();
        s.lodging.close_window();
    });
}

fn party_row(i: u32, name: &str, elsewhere: Option<&str>) -> PartyEntry {
    PartyEntry {
        key: 1000 + i,
        name: name.to_owned(),
        level: 12 + i as u16 * 3,
        hp: 40 + (i as i32 * 17) % 60,
        max_hp: 100,
        downed: i == 3,
        dead: false,
        is_me: false,
        elsewhere: elsewhere.map(str::to_owned),
        kindle: elsewhere.is_none().then_some(0.3 + 0.1 * i as f32),
        bearing: if elsewhere.is_none() {
            format!("->{}m", 4 + i * 3)
        } else {
            String::new()
        },
    }
}

/// The rows of a party of eight besides us.
fn full_party() -> Vec<PartyEntry> {
    vec![
        party_row(1, "Bramblewick", None),
        party_row(2, "Odessa", None),
        party_row(3, "Tamsin-the-Bold", None),
        party_row(4, "Quill", None),
        party_row(5, "Marrow", Some("Cinder Gate")),
        party_row(6, "Ysolde", Some("The Sough Arena")),
        party_row(7, "Pip", Some("Rootwound Hollows")),
    ]
}

/// Runs `f` with every zone discovered, every waypoint lit and a made-up party in other zones,
/// then puts the real progress back (nothing is saved in between).
fn with_full_world(s: &mut super::Session, f: impl FnOnce(&mut super::Session)) {
    let progress = s.zone.progress.clone();
    let party = s.zone.party.clone();
    let zones: Vec<String> = s.zone.world.zones.keys().cloned().collect();
    s.zone.progress.discovered.extend(zones.iter().cloned());
    s.zone.progress.waypoints.extend(zones);
    for (i, (name, zone)) in FULL_PARTY.iter().take(7).enumerate() {
        let id = coop_protocol::PlayerId(9000 + i as u32);
        s.zone.party.insert(
            id,
            coop_protocol::PartyMember {
                id,
                name: (*name).to_owned(),
                zone: (*zone).to_owned(),
                who: coop_protocol::PublicId(1 + i as u64),
            },
        );
    }
    f(s);
    s.zone.progress = progress;
    s.zone.party = party;
}

/// Made-up party members of the full map (more than fit its list).
const FULL_PARTY: [(&str, &str); 11] = [
    ("Bramblewick", "hub"),
    ("Odessa", "hub"),
    ("Tamsin-the-Bold-of-Hollow", "hollow_reliquary"),
    ("Quill", "cinder_gate"),
    ("Marrow", "cinder_gate"),
    ("Ysolde", "sough_arena"),
    ("Pip", "rootwound"),
    ("Fenwick", "geode_hollow"),
    ("Isolde", "ember_vault"),
    ("Corrin", "whisper_nook"),
    ("Thistle", "chime_spires"),
];

/// The item of the tour's ranged and magic steps: the longest name of `class`, legendary (three affixes).
fn ranged_item(g: &mut Game, class: WeaponClass) -> Option<Item> {
    let def = crate::logic::items::ITEM_DB
        .iter()
        .filter(|d| d.weapon_class() == Some(class))
        .max_by_key(|d| (d.name.len(), d.id))?;
    let rarity = Some(Rarity::Legendary);
    let s = g.session.as_mut()?;
    Some(crate::logic::dev::content::make(
        def.id, rarity, 50, &mut s.rng,
    ))
}

/// Wields a ranged weapon or a focus of `class` (the real one comes back with [`unwield`]).
fn wield(g: &mut Game, class: WeaponClass) {
    let Some(it) = ranged_item(g, class) else {
        return;
    };
    let was = g.character.equipment.insert(EquipSlot::Weapon, it);
    fake(|f| {
        f.weapon.get_or_insert(was);
    });
    with_session(g, |g, s| g.apply_character(s));
}

fn unwield(g: &mut Game) {
    match fake(|f| f.weapon.take()) {
        Some(Some(it)) => {
            g.character.equipment.insert(EquipSlot::Weapon, it);
        }
        Some(None) => {
            g.character.equipment.remove(&EquipSlot::Weapon);
        }
        None => return,
    }
    if let Some(bag) = fake(|f| f.bag.take()) {
        g.character.bag = bag;
    }
    with_session(g, |g, s| g.apply_character(s));
}

/// Made-up companions: none at all, or a few that know us more or less well with one of them
/// out. Only in memory, and the real ones come back with the next screen ([`companions_back`]).
fn companions_made_up(g: &mut Game, some: bool) {
    let style = g.character.appearance.style.clone();
    let acct = g.account();
    let real = (acct.cosmetics.clone(), acct.companions.clone(), style);
    fake(|f| {
        f.companions.get_or_insert(real);
    });
    acct.cosmetics.retain(|k| !k.starts_with("companion/"));
    acct.companions.clear();
    if some {
        // (The longest names there are; bond, colour, accessory.)
        for (id, name, xp, colour, wears) in [
            ("wickling", "Pip", 210, 1, 1),
            ("glow_moth", "", 0, 0, 0),
            ("drowned_wisp", "Marzipan Tuppe", 640, 2, 4),
            ("rivet_beetle", "Button", 1000, 3, 3),
            ("lantern_jelly", "", 30, 0, 0),
        ] {
            bond::grant(acct, id);
            let b = Bond {
                xp,
                name: name.into(),
                colour,
                wears,
            };
            acct.companions.insert(id.into(), b);
        }
        // (Every accessory there is to find: the widest row.)
        for a in &crate::logic::cosmetic_catalog::catalog().accessories {
            crate::logic::dev::companion::find_wear(acct, a.num);
        }
        bond::sanitize(acct);
    }
    let out = if some { 13 } else { 0 };
    let mut style = std::mem::take(&mut g.character.appearance.style);
    bond::dress(g.account(), &mut style, out);
    g.character.appearance.style = style;
}

/// Made-up companions, challenges, deeds or music are shown: nothing may be saved now.
pub(crate) fn made_up() -> bool {
    fake(|f| {
        f.companions.is_some()
            || f.challenges.is_some()
            || f.deeds.is_some()
            || f.music.is_some()
            || f.stash.is_some()
    })
}

/// Made-up music: every instrument, most sheets, two tunes of our own, one given.
fn music_made_up(g: &mut Game, coins: u32) {
    use crate::logic::music::wire::Stroke;
    use crate::logic::music::{Instrument, MusicSave, tunes};
    let c = &g.character;
    let real = (c.music.clone(), c.coins, c.lodging.clone());
    fake(|f| {
        f.music.get_or_insert(real);
    });
    let mut m = MusicSave::default();
    for i in Instrument::ALL {
        m.give(i);
    }
    for t in tunes::tunes().iter().filter(|t| t.id != "galewell_rope") {
        m.give_sheet(&t.id);
    }
    m.learned.insert("mossgate_step".into());
    let mut play = |by: &str, inst, secs: f64| {
        let k = |at, on| Stroke { at, note: 4, on };
        m.keep(by, inst, &[k(0.0, true), k(1.0, false), k(secs, true)]);
    };
    play("Tamsin-the-Bold", Instrument::Bellows, 31.0);
    play("Wanderer", Instrument::Lute, 12.0);
    play("Wanderer", Instrument::Whistle, 38.0);
    let given = m.own.remove(0);
    m.receive(given);
    g.character.music = m;
    g.character.coins = coins;
}

const FRIEND: coop_protocol::PlayerId = coop_protocol::PlayerId(9_002);

/// A made-up player beside us.
fn music_friend(g: &Game, s: &mut super::Session) -> coop_protocol::PlayerId {
    use crate::logic::math::V2;
    let mut r = crate::nodes::remote_player::RemotePlayer::new_alloc();
    s.world_root.add_child(&r);
    let look = g.character.effective_appearance();
    r.bind_mut().setup("Tamsin-the-Bold", &look);
    let feet = s.player.bind().feet() + V2::new(28.0, 0.0);
    let state = coop_protocol::PlayerState {
        pos: feet.arr(),
        facing: -1,
        hp: 74,
        max_hp: 90,
        ..Default::default()
    };
    let now = crate::nodes::now_secs();
    r.bind_mut().push_state(now, state);
    r.bind_mut().update(now + 0.2, 0.0);
    s.remotes.insert(FRIEND, r);
    FRIEND
}

/// The real music again, the made-up one put away.
fn music_back(g: &mut Game) {
    if let Some((controls, tap)) = fake(|f| f.controls.take()) {
        crate::nodes::prefs::update_unsaved(|s| {
            s.controls = controls;
            s.access.ability_mod = tap;
        });
    }
    if fake(|f| f.music.is_none()) {
        return;
    }
    with_session(g, |g, s| {
        if let Some(mut b) = s.music.book.take() {
            b.free();
        }
        g.music_put_away(s, None);
        s.music.band.others.clear();
        s.music.band.beat = Default::default();
        if let Some(mut r) = s.remotes.remove(&FRIEND) {
            r.queue_free();
        }
    });
    if let Some((music, coins, lodging)) = fake(|f| f.music.take()) {
        let c = &mut g.character;
        (c.music, c.coins, c.lodging) = (music, coins, lodging);
    }
}

/// `inst` in hand, everything owned. `friend`: somebody beside us plays the fiddle.
fn music_play(g: &mut Game, inst: crate::logic::music::Instrument, full: bool, friend: bool) {
    close_all(g);
    music_made_up(g, 300);
    g.character.music.full = full;
    with_session(g, |g, s| {
        g.music_take_out(s, inst);
        if friend {
            use coop_protocol::MusicMsg;
            let id = music_friend(g, s);
            g.music_on_event(s, id, MusicMsg::Hold { instrument: 3 });
            g.music_set_beat(s, 2);
            g.music_on_event(s, id, MusicMsg::Tune { tune: 7, bar: 1 });
        }
    });
}

/// Presses a note key (`note_N` / `note_pad_N`) of the device the prompts are for.
fn music_press(actions: &[&str]) {
    use crate::logic::bindings::Bind;
    use godot::classes::{Input, InputEvent, InputEventJoypadButton, InputEventKey};
    use godot::global::{JoyButton, Key};
    for a in actions {
        let ev: Gd<InputEvent> = match crate::nodes::prefs::prompt_bind(a) {
            Some(Bind::Key { code }) => {
                let mut k = InputEventKey::new_gd();
                k.set_physical_keycode(Key::from_ord(code as i32));
                k.set_pressed(true);
                k.upcast()
            }
            Some(Bind::Button { index }) => {
                let mut b = InputEventJoypadButton::new_gd();
                b.set_button_index(JoyButton::from_ord(i32::from(index)));
                b.set_pressed(true);
                b.upcast()
            }
            Some(Bind::Axis { axis, positive }) => {
                let mut m = godot::classes::InputEventJoypadMotion::new_gd();
                m.set_axis(godot::global::JoyAxis::from_ord(i32::from(axis)));
                m.set_axis_value(if positive { 1.0 } else { -1.0 });
                m.upcast()
            }
            _ => continue,
        };
        Input::singleton().parse_input_event(&ev);
    }
}

/// Opens the sheet of `tune` on the strip, the first `played` notes already played.
fn music_guide(g: &mut Game, tune: &str, played: usize) {
    with_session(g, |g, s| {
        let Some(t) = crate::logic::music::tunes::by_id(tune) else {
            return;
        };
        g.music_start_tune(s, t);
        let inst = s.music.playing();
        if let (Some(gd), Some(inst)) = (&mut s.music.guide, inst) {
            for i in 0..played {
                gd.press(inst, t.note(i).note);
            }
        }
    });
}

/// The strip with the bindings of one hand, in the full scale or with a tune to follow.
fn music_one_hand(
    g: &mut Game,
    keys: crate::logic::bindings::Layout,
    pad: crate::logic::bindings::Layout,
    guide: bool,
) {
    music_play(g, crate::logic::music::Instrument::Lute, !guide, false);
    crate::nodes::prefs::update_unsaved(|s| {
        let was = (s.controls.clone(), s.access.ability_mod);
        fake(|f| {
            f.controls.get_or_insert(was);
        });
        keys.apply(&mut s.controls);
        pad.apply(&mut s.controls);
        s.access.ability_mod = crate::logic::prefs::HoldMode::Toggle;
    });
    if guide {
        music_guide(g, "pells_last_price", 5);
    }
}

fn music_page(g: &mut Game, page: super::music_book::Page, row: usize, give: bool) {
    music_play(g, crate::logic::music::Instrument::Lute, false, true);
    with_session(g, |g, s| g.music_book_tour(s, page, row, give));
}

fn companions_back(g: &mut Game) {
    if let Some((cosmetics, companions, style)) = fake(|f| f.companions.take()) {
        let acct = g.account();
        (acct.cosmetics, acct.companions) = (cosmetics, companions);
        g.character.appearance.style = style;
    }
    if let Some(real) = fake(|f| f.deeds.take()) {
        g.deeds_tour_end(real);
    }
    if let Some(real) = fake(|f| f.charts.take()) {
        with_session(g, |g, s| g.charts_tour_end(s, real));
    }
    if let Some(real) = fake(|f| f.challenges.take()) {
        g.challenges_tour_end(real);
    }
}

/// Opens the deeds' page with made-up ones, tab `tab`, the first row that says `row` in focus.
fn deeds(g: &mut Game, tab: usize, row: &str) {
    close_all(g);
    let real = g.deeds_tour();
    fake(|f| f.deeds = Some(real));
    g.open_station_here(Screen::Deeds);
    g.station_tour_focus(tab, row);
}

/// Takes a made-up chart of this grade in hand, the one with the most to say; `page`: on its page, with others.
fn charts(g: &mut Game, grade: crate::logic::charts::Grade, page: bool) {
    close_all(g);
    with_session(g, |g, s| {
        let real = g.charts_tour(s, grade);
        fake(|f| f.charts = Some(real));
    });
    if page {
        g.open_station_here(Screen::Charts);
        g.station_tour_focus(0, "in hand");
    }
}

/// Opens the challenge pages (or the board's tabs of them) with made-up challenges, tab `tab`,
/// the row that holds `row` in focus.
fn challenges(g: &mut Game, screen: Screen, tab: usize, row: &str) {
    close_all(g);
    let real = g.challenges_tour(true);
    fake(|f| f.challenges = Some(real));
    g.open_station_here(screen);
    g.station_tour_focus(tab, row);
}

/// A ranged or magic skill's tree, its longest node text in the details column.
fn ranged_tree(g: &mut Game, class: WeaponClass) {
    let id = crate::logic::skills::data::class_key(class);
    let Some(def) = crate::logic::skills::data::skills()
        .skills
        .iter()
        .find(|s| s.weapon.as_deref() == Some(id))
    else {
        return;
    };
    g.act_open_tree(&def.id);
    let longest = (0..def.tree.len()).max_by_key(|i| def.tree[*i].name.len());
    g.menu_focus(Focus::Node(longest.unwrap_or(0)));
}

/// The bag with three hundred stacks more, or (`over`) the real one again.
fn many_things(g: &mut Game, over: bool) {
    if over {
        if let Some(bag) = fake(|f| f.bag.take()) {
            g.character.bag = bag;
        }
        crate::nodes::prefs::update_unsaved(|s| s.lists = Default::default());
        return;
    }
    let real = g.character.bag.clone();
    super::bag_test::fill(
        &mut g.character.bag,
        300,
        &mut crate::logic::loot::Rng::new(7),
    );
    fake(|f| f.bag = Some(real));
    g.menu_tour_lists(Show::All);
}

/// A bag of 24 stacks for the trade window: gear with the longest names, every rarity, stacks.
fn trade_bag(g: &mut Game) {
    use crate::logic::items::{ITEM_DB, roll_affixes};
    let mut gear: Vec<_> = ITEM_DB
        .iter()
        .filter(|d| d.equip_slot().is_some())
        .collect();
    gear.sort_by_key(|d| std::cmp::Reverse(d.name.len()));
    let mut n = 0;
    let mut bag = crate::logic::inventory::Inventory::default();
    let rarities = [
        Rarity::Common,
        Rarity::Uncommon,
        Rarity::Rare,
        Rarity::Epic,
        Rarity::Legendary,
    ];
    for (i, d) in gear.iter().take(12).enumerate() {
        let mut it = Item::new(d.id, 1);
        it.rarity = rarities[i % rarities.len()];
        it.ilvl = 30;
        it.affixes = roll_affixes(it.rarity, it.ilvl, |of| {
            n += 7;
            n % of.max(1)
        });
        let _ = bag.add(it);
    }
    for d in ITEM_DB.iter().filter(|d| d.stackable()).take(12) {
        let _ = bag.add(Item::new(d.id, d.max_stack));
    }
    let real = std::mem::replace(&mut g.character.bag, bag);
    fake(|f| {
        f.bag.get_or_insert(real);
    });
}

/// Earlier steps a step builds on (it only turns a page of their screen).
fn needs(name: &str) -> &'static [&'static str] {
    match name {
        "front_new_look" => &["front_new_name"],
        n if n.starts_with("front_") || n == "settings_audio" => &[],
        n if n.starts_with("settings_") => &["settings_audio"],
        n if n.starts_with("music_") => &["hud_hub", "music_done"],
        "hud_dialogue_toast" => &["hud_hub", "hud_dialogue"],
        n if n.starts_with("menu_companions") => &["hud_hub"],
        "hud_dialogue_long" | "hud_dialogue_choices" => &["hud_hub", "hud_dialogue"],
        "menu_kit_full" => &["hud_hub", "menu_inventory", "menu_wardrobe"],
        "menu_skill_tree" => &["hud_hub", "menu_inventory", "menu_skills"],
        "hud_hint_ranged" => &["hud_hub", "ranged_done"],
        "menu_ranged_bag" | "hud_hint_ranged_busy" => {
            &["hud_hub", "hud_hint_ranged", "ranged_done"]
        }
        n if n.starts_with("menu_ranged_") => &[
            "hud_hub",
            "hud_hint_ranged",
            "menu_ranged_bag",
            "ranged_done",
        ],
        "hud_hint_magic" => &["hud_hub", "magic_done"],
        "menu_magic_bag" | "hud_hint_magic_busy" => &["hud_hub", "hud_hint_magic", "magic_done"],
        n if n.starts_with("menu_magic_") => {
            &["hud_hub", "hud_hint_magic", "menu_magic_bag", "magic_done"]
        }
        n if n.contains("_magic") || n == "magic_done" => {
            &["hud_hub", "hud_hint_magic", "magic_done"]
        }
        n if n.contains("_ranged") || n == "ranged_done" => {
            &["hud_hub", "hud_hint_ranged", "ranged_done"]
        }
        n if n.starts_with("menu_") => &["hud_hub", "menu_inventory"],
        n if n.starts_with("dressing_") => &["hud_hub", "dressing_room"],
        n if n.contains("trade_") && !n.starts_with("map_") => {
            &["hud_hub", "trade_window", "hud_trade_invitation"]
        }
        n if n.contains("duel_") => &["hud_hub", "duel_menu"],
        "pause_settings" => &["hud_hub", "pause_menu"],
        "photo_away" => &["hud_hub", "photo_page"],
        n if n.starts_with("pause_help_") => &["hud_hub", "pause_help"],
        // (The second one also closes it.)
        "social_inspect" => &["hud_hub", "social_inspect_done"],
        "social_inspect_done" => &["hud_hub", "social_inspect"],
        "lodge_trophies" => &["hud_hub", "lodge_room", "lodge_edit"],
        "lodge_ledger" | "lodge_edit" | "lodge_book" | "lodge_sign" => &["hud_hub", "lodge_room"],
        _ => &["hud_hub"],
    }
}

/// `--ui-tour-only=a,b`: the named steps and what they need, in tour order.
fn only(steps: Vec<Step>, names: &str) -> Vec<Step> {
    let mut keep: Vec<&str> = Vec::new();
    for n in names.split(',').map(str::trim).filter(|n| !n.is_empty()) {
        if !steps.iter().any(|s| s.0 == n) {
            godot_error!("[ui-tour] no step `{n}`");
        }
        keep.push(n);
        keep.extend(needs(n));
    }
    steps.into_iter().filter(|s| keep.contains(&s.0)).collect()
}

fn world_page(g: &mut Game, state: StoreState, last: bool) {
    close_all(g);
    with_session(g, |g, s| g.world_page_tour(s, state, last, false));
}

fn world_page_hosted(g: &mut Game, state: StoreState) {
    fake(|f| f.hosted = true);
    world_page(g, state, false);
    fake(|f| f.hosted = false);
}

/// `n` friends in our world.
fn hosting(line: Line, n: usize) -> host_window::Shown {
    let rows = full_party().into_iter().take(n).enumerate();
    let guest = |(i, p): (usize, PartyEntry)| Row {
        // (Last: a place held without playing.)
        players: if i == 6 {
            Vec::new()
        } else {
            vec![(coop_protocol::PlayerId(p.key), p.name)]
        },
        tunnel: None,
        route: Some(if i % 3 == 1 {
            Route::Relayed
        } else {
            Route::Direct
        }),
        ping: std::time::Duration::from_millis(9 + 37 * i as u64),
    };
    host_window::Shown {
        code: (!matches!(line, Line::Starting | Line::Failed(_))).then(|| "7K3M-QX9D".into()),
        line,
        open: true,
        rows: rows.map(guest).collect(),
        seats: 7,
        code_seats: 7,
        kept: true,
        dev: DevTools::Off,
    }
}

fn host_page(g: &mut Game, shown: host_window::Shown, page: host_window::Page) {
    close_all(g);
    with_session(g, |g, s| g.host_window_show(s, shown, page, true));
}

/// A page of the play menu, as it is with an online server; `code`, `world`: in its fields.
fn front_code(g: &mut Game, code: &str, world: &str, failed: Option<(Trouble, bool)>) {
    fake(|f| f.online_server = true);
    let trip = Trip::by_code(code.into(), world, false);
    if let Some((why, asks_world)) = failed {
        let f = super::online::Failed {
            asks_world,
            ..super::online::Failed::at(trip)
        };
        g.join_failed(why.text("Tamsin-the-Bold-of-Hollo"), Some(f));
    } else {
        g.fe.join_error = None;
        g.online_note_failed(None);
        g.joining_way(&trip);
        g.show_code_page();
    }
}

/// `f` with the address hidden in both ways. (Not in the file.)
fn hiding(f: impl FnOnce()) {
    let set = |both: (bool, bool)| {
        crate::nodes::prefs::update_unsaved(|p| {
            (p.online.hide_hosting, p.online.hide_joining) = both;
        });
    };
    let real = crate::nodes::prefs::get().online;
    set((true, true));
    f();
    set((real.hide_hosting, real.hide_joining));
}

fn hud_net(g: &mut Game, silent: Option<String>) {
    close_all(g);
    fake(|f| {
        f.net = Some(crate::nodes::hud::NetLine::Online {
            world: "In Tamsin-the-~'s world".into(),
            players: 8,
            host: false,
            hosted: true,
            relayed: true,
            silent,
        });
    });
}

fn steps() -> Vec<Step> {
    use super::music_book::Page as Music;
    use crate::logic::bindings::Layout;
    use crate::logic::music::Instrument;
    vec![
        // -- front end --------------------------------------------------------------------
        ("front_access_step", 40, |g| g.show_access_step("see")),
        ("front_in_use", 30, |g| g.show_in_use()),
        ("front_title", 40, |g| g.show_title()),
        ("front_characters", 30, |g| g.show_character_select()),
        // (Nobody made yet, or the last one deleted.)
        ("front_characters_none", 30, |g| {
            let real = (g.rpg.store.take(), g.rpg.profile_id.take());
            g.show_character_select();
            (g.rpg.store, g.rpg.profile_id) = real;
        }),
        ("front_new_name", 30, |g| g.fe_new_character(true)),
        ("front_new_look", 40, |g| g.fe_create_confirm()),
        ("front_play_menu", 30, |g| {
            g.close_dressing(false);
            g.fe_new_cancel();
            g.show_play_menu();
        }),
        // Refused by a server: why, under the longest thing one can have typed.
        ("front_play_refused", 30, |g| {
            let was = std::mem::replace(
                &mut g.last_world,
                "sunken-lantern-of-the-hollow-042#a password of some length".into(),
            );
            let trip = Trip::to_address(String::new(), String::new());
            let failed = super::online::Failed::refused(trip, true);
            g.join_failed(crate::net::version_refusal(1, 2), Some(failed));
            g.last_world = was;
        }),
        ("front_connecting", 30, |g| {
            // (A port of our own that takes the connection and says nothing.)
            let Ok(l) = std::net::TcpListener::bind("127.0.0.1:0") else {
                return;
            };
            if let Ok(a) = l.local_addr() {
                let world = "lantern-friends".into();
                g.begin_join(Trip::to_address(format!("ws://{a}"), world));
            }
            std::mem::forget(l);
        }),
        ("front_join_failed", 30, |g| {
            g.cancel_join();
            let url = "wss://relay.a-rather-long-name.example.com";
            let text = crate::net::join_failure("timed out", url);
            // (Twice in a frame: the fields of both screens want the focus, and it must settle.)
            g.join_failed(text.clone(), None);
            g.join_failed(text, None);
        }),
        // The same menu with an online server, and the pages behind it.
        ("front_play_online", 30, |g| {
            fake(|f| f.online_server = true);
            g.show_play_menu();
        }),
        ("front_host", 30, |g| g.show_host_page()),
        ("front_host_hidden", 30, |g| {
            hiding(|| g.show_host_page());
        }),
        ("front_code", 30, |g| front_code(g, "", "", None)),
        ("front_code_wrong", 30, |g| {
            front_code(g, "7K3M-QX9D-7K3M", "", None);
        }),
        ("front_code_address", 30, |g| {
            front_code(g, "wss://relay.example.com:7777", "", None);
        }),
        ("front_code_failed", 30, |g| {
            front_code(g, "7K3M-QX9D", "", Some((Trouble::Unreachable, false)));
        }),
        ("front_code_version", 30, |g| {
            let why = Trouble::OtherVersion(Some(coop_protocol::PROTOCOL_VERSION + 1));
            front_code(g, "7K3M-QX9D", "", Some((why, false)));
        }),
        ("front_code_hidden", 30, |g| {
            hiding(|| front_code(g, "7K3M-QX9D", "", None));
        }),
        // A host who hides everybody's address: heard of on the way, and known on the page after it.
        ("front_connecting_hidden", 30, |g| {
            g.joining_tour_hidden("7K3M-QX9D");
        }),
        ("front_code_locked", 30, |g| {
            g.cancel_join();
            front_code(g, "7K3M-QX9D", "", Some((Trouble::HostFull, false)));
            g.fe.code_hides = None;
        }),
        ("front_code_dark", 30, |g| {
            use crate::logic::dusk;
            front_code(g, "7K3M-QX9D", "", None);
            let trip = Trip::by_code("7K3M-QX9D".into(), "", false);
            let failed = super::online::Failed {
                dark: Some(2),
                ..super::online::Failed::at(trip)
            };
            let me = dusk::Strength::of(&g.character);
            hiding(|| g.join_failed(dusk::warning(2, me), Some(failed)));
        }),
        ("front_code_world", 30, |g| {
            let world = "sunken-lantern-of-the-hollow-042#a password";
            front_code(g, "7K3M-QX9D", world, Some((Trouble::HostClosed, true)));
        }),
        // The most there can be to read on it.
        ("front_code_other_server", 30, |g| {
            hiding(|| {
                let trip = Trip::by_code("7K3M-QX9D".into(), "moth#hush", true);
                let failed = super::online::Failed {
                    new_key: Some(Vec::new()),
                    ..super::online::Failed::at(trip)
                };
                g.join_failed(online::ANOTHER_SERVER.into(), Some(failed));
            });
        }),
        ("front_host_failed", 30, |g| {
            fake(|f| f.online_server = true);
            let trip = Trip::to_our_own(false);
            let failed = super::online::Failed {
                cant_keep: true,
                ..super::online::Failed::at(trip)
            };
            let why = crate::host::HostError::CantWrite("No space left on device".into());
            g.join_failed(why.text(), Some(failed));
        }),
        ("front_play_plain", 30, |g| {
            fake(|f| f.online_server = false);
            g.show_play_menu();
        }),
        ("front_creator", 40, |g| g.show_creator()),
        ("front_creator_weapon", 30, |g| {
            g.show_creator();
            g.dressing_set_tab(super::dressing::DTab::Weapon, 0);
        }),
        ("settings_audio", 30, |g| {
            close_all(g);
            g.show_title();
            g.settings_open_tab(super::settings::SettingsTab::Audio);
        }),
        ("settings_video", 20, |g| {
            g.settings_open_tab(super::settings::SettingsTab::Video)
        }),
        ("settings_gameplay", 20, |g| {
            g.settings_open_tab(super::settings::SettingsTab::Gameplay)
        }),
        ("settings_friends", 20, |g| {
            fake(|f| f.online_server = true);
            let tab = super::settings::SettingsTab::Gameplay;
            g.settings_tour_at(tab, "online_server");
            fake(|f| f.online_server = false);
        }),
        ("settings_controls", 20, |g| {
            g.settings_open_tab(super::settings::SettingsTab::Controls)
        }),
        ("settings_controls_music", 20, |g| {
            let key = "bind:note_1:Keyboard:0";
            g.settings_tour_at(super::settings::SettingsTab::Controls, key);
        }),
        ("settings_graphics", 20, |g| {
            g.settings_open_tab(super::settings::SettingsTab::Graphics)
        }),
        ("settings_access", 20, |g| g.access_tour(Group::Presets)),
        ("settings_access_seeing", 20, |g| {
            g.access_tour(Group::Seeing)
        }),
        ("settings_access_hearing", 20, |g| {
            g.access_tour(Group::Hearing)
        }),
        ("settings_access_reading", 20, |g| {
            g.access_tour(Group::Reading)
        }),
        ("settings_access_hands", 20, |g| g.access_tour(Group::Hands)),
        ("settings_access_assist", 20, |g| {
            g.access_tour(Group::Assist)
        }),
        ("settings_access_motion", 20, |g| {
            g.access_tour(Group::Motion)
        }),
        ("settings_video_keep", 20, |g| {
            g.settings_open_tab(super::settings::SettingsTab::Video);
            g.settings_tour_pending_change();
        }),
        // -- in play ----------------------------------------------------------------------
        ("hud_hub", 240, |g| {
            g.clear_ui();
            g.start_session(None);
        }),
        // The longest thing an NPC says in passing.
        ("hud_bark", 20, |g| {
            with_session(g, |_, s| {
                let w = s.zone.zone().width as f32 * crate::logic::zone::TILE;
                s.quests.tour_bark(s.player.bind().feet().x, w);
            });
        }),
        ("hud_dialogue", 90, |g| {
            with_session(g, |g, s| {
                g.quests_talk_to(s, "wick");
            })
        }),
        // A quest's reward levels a skill up while its giver still talks.
        ("hud_dialogue_toast", 20, |g| {
            with_session(g, |_, s| {
                s.skills
                    .toasts
                    .level_up("Stride", "stride", 7, "Tree point");
            });
        }),
        // The longest line and the longest list of choices of the game.
        ("hud_dialogue_long", 20, |g| {
            with_session(g, |_, s| s.quests.tour_dialogue(false));
        }),
        ("hud_dialogue_choices", 20, |g| {
            with_session(g, |_, s| s.quests.tour_dialogue(true));
        }),
        ("menu_inventory", 30, |g| {
            close_all(g);
            g.open_menu(Tab::Inventory);
        }),
        // Very much in the bag, the choice of kinds with the longest name, an order turned round.
        ("menu_inventory_many", 20, |g| {
            many_things(g, false);
            g.menu_focus(Focus::SortBy(SortBy::Newest));
        }),
        ("menu_inventory_foods", 20, |g| {
            g.menu_tour_lists(Show::Food);
            g.menu_focus(Focus::Show);
        }),
        ("menu_character", 20, |g| {
            many_things(g, true);
            g.menu_set_tab(Tab::Character);
        }),
        ("menu_quests", 20, |g| g.menu_set_tab(Tab::Quests)),
        ("menu_skills", 20, |g| g.menu_set_tab(Tab::Skills)),
        ("menu_skill_tree", 20, |g| {
            g.act_open_tree("vaulting");
        }),
        ("menu_kit", 20, |g| g.menu_set_tab(Tab::Abilities)),
        // A bag full of relics (made up; the real bag comes back with the next step).
        ("menu_kit_full", 20, |g| {
            let real = g.character.bag.clone();
            for r in &crate::logic::kit::kit().relics {
                let def = crate::logic::kit::data::RELIC_ITEM_BASE + r.num;
                if g.character
                    .bag
                    .add(crate::logic::items::Item::new(def, 1))
                    .is_err()
                {
                    break;
                }
            }
            fake(|f| f.bag = Some(real));
            g.menu_set_tab(Tab::Abilities);
        }),
        ("menu_wardrobe", 20, |g| {
            if let Some(bag) = fake(|f| f.bag.take()) {
                g.character.bag = bag;
            }
            g.menu_set_tab(Tab::Wardrobe);
        }),
        ("menu_companions_none", 20, |g| {
            close_all(g);
            companions_made_up(g, false);
            g.open_menu(Tab::Companions);
        }),
        ("menu_companions", 20, |g| {
            close_all(g);
            companions_made_up(g, true);
            g.comp_tour("wickling", None);
        }),
        ("menu_companions_locked", 20, |g| {
            close_all(g);
            companions_made_up(g, true);
            g.comp_tour("geode_urchin", None);
        }),
        // The longest name, a colour it hasn't earned tried on.
        ("menu_companions_colour", 20, |g| {
            close_all(g);
            companions_made_up(g, true);
            g.comp_tour("drowned_wisp", Some(Focus::CompColour(3)));
        }),
        ("menu_companions_rename", 20, |g| {
            close_all(g);
            companions_made_up(g, true);
            g.comp_tour("rivet_beetle", None);
            g.act_comp_rename();
        }),
        ("dressing_room", 40, |g| {
            close_all(g);
            g.open_dressing(false);
        }),
        ("dressing_top", 30, |g| {
            g.dressing_set_tab(super::dressing::DTab::Top, 0)
        }),
        ("dressing_style", 30, |g| {
            g.dressing_set_tab(super::dressing::DTab::Style, 0)
        }),
        ("dressing_outfits", 30, |g| {
            g.dressing_set_tab(super::dressing::DTab::Outfits, 0)
        }),
        ("station_shop", 30, |g| {
            close_all(g);
            g.open_station_here(Screen::Shop);
        }),
        ("station_forge", 30, |g| {
            close_all(g);
            g.open_station_here(Screen::Forge);
        }),
        ("station_stash", 30, |g| {
            close_all(g);
            g.open_station_here(Screen::Stash);
        }),
        // Three hundred stacks to take out.
        ("station_stash_withdraw", 30, |g| {
            close_all(g);
            let mut much = crate::logic::account::Stash::default();
            let mut rng = crate::logic::loot::Rng::new(9);
            super::bag_test::fill(&mut much, 300, &mut rng);
            let real = std::mem::replace(&mut g.account().stash, much);
            fake(|f| f.stash = Some(real));
            g.open_station_here(Screen::Stash);
            g.station_tour_focus(1, "x99");
            g.station_tour_choose();
        }),
        ("station_stash_many", 30, |g| {
            close_all(g);
            g.open_station_here(Screen::Stash);
            many_things(g, false);
            g.station_tour_focus(0, "(L)");
            g.station_tour_choose();
        }),
        ("station_rack", 30, |g| {
            close_all(g);
            many_things(g, true);
            g.open_station_here(Screen::Rack);
        }),
        ("station_rack_bow", 20, |g| g.station_tour_focus(0, "Bow")),
        ("station_rack_censer", 20, |g| {
            g.station_tour_focus(0, "Censer")
        }),
        ("station_rack_hidden", 20, |g| {
            g.character.set_look(Slot::Weapon, Some(Look::Hidden));
            g.station_tour_focus(0, "Bow");
        }),
        ("station_rack_hidden_take", 20, Game::station_tour_choose),
        ("station_board", 30, |g| {
            close_all(g);
            g.character.set_look(Slot::Weapon, None);
            // (A day whose board has a hunt: a new character's says why there is none yet.)
            let day = g.opts.shop_day.replace(20_001);
            g.open_station_here(Screen::Board);
            g.opts.shop_day = day;
        }),
        ("station_board_far", 30, |g| {
            close_all(g);
            with_session(g, |g, s| {
                with_full_world(s, |s| g.open_station(s, Screen::Board));
            });
        }),
        ("station_market_alone", 30, |g| {
            close_all(g);
            g.market_tour(Screen::Market, 0, false, false);
        }),
        ("station_market", 30, |g| {
            close_all(g);
            g.market_tour(Screen::Market, 0, true, false);
        }),
        ("station_market_buy", 30, |g| {
            close_all(g);
            g.market_tour(Screen::Market, 0, true, true);
        }),
        ("station_market_sell", 30, |g| {
            close_all(g);
            g.market_tour(Screen::Market, 1, true, true);
        }),
        ("station_market_stall", 30, |g| {
            close_all(g);
            g.market_tour(Screen::Market, 2, true, true);
        }),
        ("station_market_sold", 30, |g| {
            close_all(g);
            g.market_tour(Screen::Market, 3, true, false);
        }),
        ("station_chest_alone", 30, |g| {
            close_all(g);
            g.market_tour(Screen::Chest, 0, false, false);
        }),
        ("station_chest", 30, |g| {
            close_all(g);
            g.market_tour(Screen::Chest, 0, true, true);
        }),
        ("station_chest_many", 30, |g| {
            close_all(g);
            g.market_tour(Screen::Chest, 0, true, false);
            g.chest_tour_many(200);
        }),
        ("station_chest_gift", 30, |g| {
            close_all(g);
            g.market_tour(Screen::Chest, 2, true, true);
        }),
        ("station_chest_log", 30, |g| {
            close_all(g);
            g.market_tour(Screen::Chest, 3, true, false);
        }),
        ("station_compendium", 30, |g| {
            close_all(g);
            g.open_station_here(Screen::Compendium);
        }),
        ("station_compendium_companions", 30, |g| {
            close_all(g);
            companions_made_up(g, true);
            g.open_station_here(Screen::Compendium);
            g.station_tour_focus(6, "Pip");
        }),
        ("station_bestiary", 30, |g| {
            close_all(g);
            for kind in ["tollbar", "upstairs", "crumbcaller", "shellgrub"] {
                g.account().compendium.add_kill(kind);
            }
            g.open_station_here(Screen::Compendium);
            g.station_tour_focus(7, "Old Tollbar");
        }),
        ("station_bestiary_unknown", 20, |g| {
            g.station_tour_focus(7, "not met yet")
        }),
        // Open pages: the longest words and the largest bodies.
        ("station_bestiary_rumour", 30, |g| {
            g.bestiary_tour("soughmother", 0, 0, 0)
        }),
        ("station_bestiary_about", 30, |g| {
            g.bestiary_tour("counterpoise", 9, 0, 0)
        }),
        ("station_bestiary_blows", 60, |g| {
            g.bestiary_tour("falselight", 9, 1, 4)
        }),
        ("station_bestiary_spoils", 30, |g| {
            g.bestiary_tour("colossus", 9, 2, 0)
        }),
        ("station_bestiary_habits", 30, |g| {
            g.bestiary_tour("kilnwraith", 9, 3, 0)
        }),
        ("station_bestiary_small", 30, |g| {
            g.bestiary_tour("driplurk", 40, 1, 1)
        }),
        ("station_bestiary_fathom", 30, |g| {
            g.bestiary_tour("fathom", 4, 0, 0)
        }),
        // Named gear: one found (the longest words of all), one heard of, a rumour.
        ("station_compendium_gear", 30, |g| {
            close_all(g);
            let book = &mut g.account().compendium;
            book.items.extend([1708, 1716]);
            book.named_seen.extend([1712, 1714]);
            g.open_station_here(Screen::Compendium);
            g.station_tour_focus(8, "The Last Straw");
        }),
        ("station_compendium_gear_heard", 20, |g| {
            g.station_tour_focus(8, "Guest Fire")
        }),
        ("station_compendium_gear_rumour", 20, |g| {
            g.station_tour_focus(8, "???")
        }),
        ("station_dusk", 30, |g| {
            close_all(g);
            g.dusk_page_open();
            g.station_tour_focus(0, "Moonless");
        }),
        ("station_kitchen", 30, |g| {
            close_all(g);
            g.open_station_here(Screen::Kitchen);
        }),
        ("station_still", 30, |g| {
            close_all(g);
            g.open_station_here(Screen::Still);
        }),
        ("station_camp", 30, |g| {
            close_all(g);
            g.open_station_here(Screen::Camp);
        }),
        // Challenges, made up: the longest words there are, rows of every kind.
        ("station_deeds", 30, |g| deeds(g, 0, "The Long Way Down")),
        ("station_deeds_steps", 30, |g| {
            deeds(g, 0, "Let Sleeping Things Lie")
        }),
        ("station_deeds_long", 30, |g| deeds(g, 0, "Worn Soles")),
        ("station_deeds_two", 30, |g| deeds(g, 0, "A Light in Every")),
        ("station_deeds_look", 30, |g| deeds(g, 0, "A Rising Tide")),
        ("station_deeds_plate", 30, |g| deeds(g, 0, "Loose Shutters")),
        ("station_deeds_friend", 30, |g| deeds(g, 0, "After You")),
        ("station_deeds_shut", 30, |g| deeds(g, 0, "???")),
        ("station_deeds_near", 30, |g| deeds(g, 1, "tracked")),
        ("station_deeds_done", 30, |g| deeds(g, 2, "done")),
        // One kept in sight, under the quest.
        ("hud_deed", 30, |g| {
            close_all(g);
            let real = g.deeds_tour();
            fake(|f| f.deeds = Some(real));
            g.deeds_tour_tracked();
        }),
        ("hud_chart", 30, |g| {
            charts(g, crate::logic::charts::Grade::Riddled, false)
        }),
        ("station_chart_riddled", 30, |g| {
            charts(g, crate::logic::charts::Grade::Riddled, true)
        }),
        ("station_chart_crooked", 30, |g| {
            charts(g, crate::logic::charts::Grade::Crooked, true)
        }),
        ("station_charts_buried", 30, |g| {
            charts(g, crate::logic::charts::Grade::Plain, false);
            g.open_station_here(Screen::Charts);
            g.station_tour_focus(1, "With a child");
        }),
        ("station_challenges_soon", 30, |g| {
            close_all(g);
            let real = g.challenges_tour(false);
            fake(|f| f.challenges = Some(real));
            g.open_station_here(Screen::Challenges);
        }),
        ("station_challenges", 30, |g| {
            challenges(g, Screen::Challenges, 0, "Defeat")
        }),
        ("station_challenges_live", 30, |g| {
            challenges(g, Screen::Challenges, 0, "Defeat");
            g.challenges_tour_live();
        }),
        ("station_challenges_done", 30, |g| {
            challenges(g, Screen::Challenges, 0, "Go to")
        }),
        ("station_challenges_paid", 30, |g| {
            challenges(g, Screen::Challenges, 0, "Make")
        }),
        ("station_challenges_late", 30, |g| {
            challenges(g, Screen::Challenges, 0, "in a row")
        }),
        ("station_challenges_week", 30, |g| {
            challenges(g, Screen::Challenges, 0, " + ")
        }),
        ("station_challenges_unpaid", 30, |g| {
            challenges(g, Screen::Challenges, 0, "Hand in")
        }),
        ("station_challenges_bounty", 30, |g| {
            challenges(g, Screen::Challenges, 0, "Bounty")
        }),
        ("station_challenges_trial", 30, |g| {
            challenges(g, Screen::Challenges, 0, "bonus")
        }),
        ("station_challenges_sounding", 30, |g| {
            challenges(g, Screen::Challenges, 0, "Sounding")
        }),
        ("station_shelf", 30, |g| {
            challenges(g, Screen::Challenges, 1, "dye")
        }),
        ("station_shelf_poor", 30, |g| {
            challenges(g, Screen::Challenges, 1, "Everlit")
        }),
        ("station_shelf_buy", 30, |g| {
            challenges(g, Screen::Challenges, 1, "Pocket Almanac");
            g.station_tour_choose();
        }),
        // The last rows: the badge, the title style, the furnishings.
        ("station_shelf_badge", 30, |g| {
            challenges(g, Screen::Challenges, 1, "badge")
        }),
        ("station_shelf_furnishing", 30, |g| {
            challenges(g, Screen::Challenges, 1, "furnishing")
        }),
        ("station_board_challenges", 30, |g| {
            challenges(g, Screen::Board, 1, "Defeat")
        }),
        ("station_board_shelf", 30, |g| {
            challenges(g, Screen::Board, 2, "dye")
        }),
        ("map_world", 30, |g| {
            close_all(g);
            with_session(g, |g, s| g.open_map(s));
        }),
        ("map_waypoint_menu", 30, |g| {
            close_all(g);
            with_session(g, |g, s| g.open_shrine_menu(s, true));
        }),
        // The dense case: every zone known, every waypoint lit, a full party, many quests.
        ("map_world_full", 30, |g| {
            close_all(g);
            with_session(g, |g, s| g.tour_map_full(s));
        }),
        ("map_waypoint_full", 30, |g| {
            close_all(g);
            with_session(g, |g, s| {
                with_full_world(s, |s| g.open_shrine_menu(s, true));
            });
        }),
        ("map_party_full", 30, |g| {
            close_all(g);
            fake(|f| f.online = true);
            with_session(g, |g, s| {
                with_full_world(s, |s| g.party_window_open(s));
            });
        }),
        // The World page: a kept world with many players (its start, its end), our own without a password, one that isn't
        // kept, and everything else a server may say.
        // -- our world online -------------------------------------------------------------
        ("map_party_hosting", 30, |g| {
            close_all(g);
            fake(|f| {
                f.online = true;
                f.host = Some(hosting(Line::Online, 0));
            });
            with_session(g, |g, s| with_full_world(s, |s| g.party_window_open(s)));
        }),
        ("host_starting", 30, |g| {
            host_page(g, hosting(Line::Starting, 0), Page::Main);
        }),
        ("host_empty", 30, |g| {
            host_page(g, hosting(Line::Online, 0), Page::Main);
        }),
        ("host_guests", 30, |g| {
            host_page(g, hosting(Line::Online, 3), Page::Main);
        }),
        ("host_full", 30, |g| {
            let line = Line::Retrying(Trouble::Unreachable);
            host_page(g, hosting(line, 7), Page::Main);
        }),
        ("host_closed", 30, |g| {
            let mut v = hosting(Line::Online, 2);
            (v.open, v.dev) = (false, DevTools::Everyone);
            host_page(g, v, Page::Main);
        }),
        ("host_hidden", 30, |g| {
            crate::nodes::prefs::update_unsaved(|p| p.online.hide_code = true);
            host_page(g, hosting(Line::Online, 1), Page::Main);
            crate::nodes::prefs::update_unsaved(|p| p.online.hide_code = false);
        }),
        ("host_failed", 30, |g| {
            host_page(g, hosting(Line::Failed(Trouble::NotTrusted), 1), Page::Main);
        }),
        ("host_cant_hide", 30, |g| {
            let mut v = hosting(Line::Retrying(Trouble::CantHide), 0);
            v.code = None;
            host_page(g, v, Page::Main);
        }),
        ("host_too_old", 30, |g| {
            host_page(g, hosting(Line::Online, 7), Page::Main);
            with_session(g, |g, s| {
                g.host_window_tour_removed(s, Removal::CodeStays, "Tamsin-the-Bold-of-Hollo");
            });
        }),
        // Only the key is refused; with the most text above the guests.
        ("host_removed", 30, |g| {
            let line = Line::Retrying(Trouble::Unreachable);
            host_page(g, hosting(line, 7), Page::Main);
            with_session(g, |g, s| {
                g.host_window_tour_removed(s, Removal::LockedOut, "Tamsin-the-Bold-of-Hollo");
            });
        }),
        ("host_new_code", 30, |g| {
            host_page(g, hosting(Line::Online, 3), Page::NewCode);
        }),
        ("host_code_coming", 30, |g| {
            host_page(g, hosting(Line::Starting, 3), Page::Main);
            with_session(g, |g, s| g.host_window_tour_code(s, true, "7K3M-QX9D"));
        }),
        ("host_code_new", 30, |g| {
            host_page(g, hosting(Line::Online, 3), Page::Main);
            with_session(g, |g, s| g.host_window_tour_code(s, true, "2B4C-DFGH"));
        }),
        // No new one, and the world closed instead.
        ("host_code_stays", 30, |g| {
            let mut v = hosting(Line::Online, 7);
            v.open = false;
            host_page(g, v, Page::Main);
            with_session(g, |g, s| g.host_window_tour_code(s, false, "7K3M-QX9D"));
        }),
        ("host_remove", 30, |g| {
            let v = hosting(Line::Online, 3);
            let row = v.rows[2].clone();
            host_page(g, v, Page::Remove(row));
        }),
        ("host_stop", 30, |g| {
            host_page(g, hosting(Line::Online, 7), Page::Stop);
        }),
        ("hud_friends_world", 60, |g| hud_net(g, None)),
        ("hud_host_silent", 60, |g| {
            let host = "Tamsin-the-Bold-of-Hollo";
            let text = online::silence(host, online::SILENT);
            hud_net(g, text.clone());
            with_session(g, |_, s| s.rpg.hud.warning(&text.unwrap_or_default()));
        }),
        ("world_kept", 90, |g| world_page(g, StoreState::Kept, false)),
        ("world_kept_end", 90, |g| {
            world_page(g, StoreState::Kept, true)
        }),
        // Our own, still without the password we typed.
        ("world_open", 90, |g| {
            close_all(g);
            with_session(g, |g, s| {
                g.world_page_tour(s, StoreState::Kept, false, true)
            });
        }),
        ("world_not_kept", 30, |g| {
            world_page(g, StoreState::Off, false)
        }),
        // Hosted by a friend: kept there, and not kept.
        ("world_hosted", 90, |g| {
            world_page_hosted(g, StoreState::Kept)
        }),
        ("world_hosted_not_kept", 30, |g| {
            world_page_hosted(g, StoreState::Off)
        }),
        ("world_trouble", 30, |g| {
            world_page(g, StoreState::Trouble, false)
        }),
        ("world_full", 30, |g| world_page(g, StoreState::Full, false)),
        ("world_unreadable", 30, |g| {
            world_page(g, StoreState::Unreadable, false)
        }),
        ("map_sounding_well", 30, |g| {
            close_all(g);
            with_session(g, |g, s| g.sounding_open(s, crate::logic::math::V2::ZERO));
        }),
        ("map_sounding_landing", 30, |g| {
            close_all(g);
            with_session(g, |g, s| {
                // A landing room's vote menu (the room is set only while it is built).
                let old = s.sounding.room;
                s.sounding.room = Some(crate::logic::sounding::RoomId {
                    week: 1,
                    run: 1,
                    depth: crate::logic::sounding::LANDING_EVERY,
                    mods: 0,
                });
                g.sounding_open(s, crate::logic::math::V2::ZERO);
                s.sounding.room = old;
            });
        }),
        // Lantern Trials: the board at the Trial Gate, the shop, a room's bell.
        ("map_trial_gate", 30, |g| {
            close_all(g);
            with_session(g, |g, s| g.trials_gate_menu(s));
        }),
        ("map_trial_shop", 30, |g| {
            close_all(g);
            with_session(g, |g, s| g.trials_shop(s, 0));
        }),
        ("map_trial_bell", 30, |g| {
            close_all(g);
            with_session(g, |g, s| g.trials_tour_bell(s));
        }),
        ("pause_menu", 30, |g| {
            close_all(g);
            g.open_pause();
        }),
        ("pause_settings", 30, |g| g.pause_settings()),
        // The longer menu online (Party, World).
        ("pause_menu_online", 30, |g| {
            close_all(g);
            fake(|f| (f.online, f.dusk) = (true, true));
            g.open_pause();
        }),
        ("photo_page", 40, |g| {
            close_all(g);
            g.photo_tour(false, false);
        }),
        // The page put away: its keys alone.
        ("photo_away", 20, |g| g.photo_tour(true, false)),
        // One hand: one set of directions for the page and for the camera; online.
        ("photo_one_hand", 40, |g| {
            close_all(g);
            one_hand(true);
            g.photo_tour(false, true);
        }),
        ("pause_help", 30, |g| {
            close_all(g);
            g.open_pause();
            g.open_help();
        }),
        ("pause_help_friends", 20, |g| {
            fake(|f| f.online_server = true);
            let i = crate::logic::hints::topics()
                .iter()
                .position(|t| *t == crate::logic::hints::WITH_FRIENDS)
                .unwrap_or(0);
            g.help_set_topic(i);
        }),
        ("pause_help_together", 20, |g| {
            let i = crate::logic::hints::topics()
                .iter()
                .position(|t| *t == "Together")
                .unwrap_or(0);
            g.help_set_topic(i);
        }),
        ("pause_help_controls", 20, |g| {
            g.help_set_topic(crate::logic::hints::topics().len());
        }),
        // Developer tools (`game/dev/ui.rs`).
        ("dev_menu_travel", 20, |g| {
            close_all(g);
            g.dev_tour_menu(0, "");
        }),
        ("dev_menu_character", 20, |g| g.dev_tour_menu(1, "")),
        ("dev_menu_items", 20, |g| g.dev_tour_menu(2, "")),
        ("dev_menu_world", 20, |g| g.dev_tour_menu(3, "")),
        ("dev_menu_quests", 20, |g| g.dev_tour_menu(4, "")),
        ("dev_menu_debug", 20, |g| g.dev_tour_menu(5, "")),
        ("dev_menu_save", 20, |g| g.dev_tour_menu(6, "")),
        ("dev_menu_network", 20, |g| g.dev_tour_menu(7, "")),
        ("dev_menu_search", 20, |g| g.dev_tour_menu(0, "hall")),
        ("dev_menu_search_command", 20, |g| {
            g.dev_tour_menu(5, "line")
        }),
        ("dev_menu_no_match", 20, |g| {
            g.dev_tour_menu(
                1,
                "nothing is called this, however long one looks for it in here",
            )
        }),
        ("dev_console_help", 20, |g| {
            // (The search is remembered: leave the menu as it was.)
            g.dev_tour_menu(1, "");
            g.dev_tour_menu(0, "");
            g.dev_tour_console("help; help waitfor", "");
        }),
        ("dev_console_complete", 20, |g| {
            g.dev_tour_console("no_such_command; echo a line", "e")
        }),
        ("dev_console_options", 20, |g| {
            g.dev_tour_console("help help", "help ")
        }),
        ("hud_dev_marker", 30, |g| {
            close_all(g);
            g.dev_tour_marker(true);
        }),
        ("hud_dev_marker_off", 10, |g| g.dev_tour_marker(false)),
        ("hud_hint", 60, |g| {
            close_all(g);
            g.hints_show("player_near", true);
        }),
        ("hud_hint_tide", 30, |g| g.hints_show("tide", true)),
        ("hud_hint_tide_bell", 30, |g| {
            g.hints_show("tide_bell", true)
        }),
        ("hud_hint_hollow", 30, |g| {
            g.hints_show("hollow_light", true)
        }),
        ("hud_hint_heavy", 30, |g| g.hints_show("hollow_heavy", true)),
        ("hud_hint_capped", 30, |g| g.hints_show("lamp_capped", true)),
        ("hud_hint_sheet", 30, |g| g.hints_show("great_sheet", true)),
        ("hud_hint_skill", 30, |g| g.hints_show("skill_point", true)),
        ("hud_hint_event", 30, |g| g.hints_show("world_event", true)),
        // The tallest card with the least room: a full party, a boss, a trial's tracker.
        ("hud_hint_full", 90, |g| {
            close_all(g);
            fake(|f| {
                f.party = full_party();
                f.boss = Some(("The Lantern Colossus".into(), 3400, 5200, 2, 3));
                f.trial = true;
            });
            with_session(g, |g, s| g.trials_tour_tracker(s));
            g.hints_show("player_near", true);
        }),
        // Eight in one zone: those who are well fold.
        ("hud_hint_crowd", 90, |g| {
            fake(|f| {
                f.party = full_party();
                for (i, p) in f.party.iter_mut().enumerate() {
                    if p.elsewhere.is_some() {
                        *p = party_row(20 + i as u32, "Marrow", None);
                    }
                }
                f.boss = Some(("The Lantern Colossus".into(), 3400, 5200, 2, 3));
            });
            g.hints_show("player_near", true);
        }),
        // A mini-boss's smaller bar with the longest name, and its reward's banner.
        ("hud_mini_boss", 30, |g| {
            close_all(g);
            fake(|f| f.boss = Some(("The Upstairs Neighbour".into(), 900, 1400, 0, 0)));
            with_session(g, |_, s| {
                let head = "First victory over The Upstairs Neighbour";
                crate::nodes::banners::hush();
                s.enc.hud.banner("First victory!", 0.5);
                s.rpg.hud.push(
                    &format!("{head}! Broom-End (relic)"),
                    crate::nodes::theme::COL_ACCENT,
                );
            });
        }),
        // Its bar at the top (it lives at the bottom of its zone): alone, under an event's tracker
        // beside a full party, and with a tip.
        ("hud_mini_boss_top", 60, |g| {
            close_all(g);
            fake(|f| {
                f.boss = Some(("The Upstairs Neighbour".into(), 900, 1400, 0, 0));
                f.boss_top = true;
            });
        }),
        ("hud_mini_boss_top_busy", 90, |g| {
            fake(|f| {
                f.party = full_party();
                f.event = true;
            });
            with_session(g, |_, s| {
                Game::wev_tour_tracker(s, false);
                s.skills
                    .toasts
                    .level_up("Stride", "stride", 7, "Tree point");
            });
            g.hints_show("player_near", true);
        }),
        ("social_emote_wheel", 20, |g| {
            close_all(g);
            fake(|f| f.event = false);
            with_session(g, |_, s| Game::open_wheel(s, false));
        }),
        ("social_chat", 20, |g| {
            close_all(g);
            with_session(g, |_, s| Game::open_chat(s));
        }),
        ("hud_trial_tracker", 40, |g| {
            close_all(g);
            fake(|f| f.trial = true);
            with_session(g, |g, s| g.trials_tour_tracker(s));
        }),
        ("hud_trial_results", 40, |g| {
            close_all(g);
            fake(|f| f.trial = true);
            with_session(g, |g, s| {
                g.trials_tour_tracker(s);
                Game::trials_results_sample(s);
            });
        }),
        ("hud_event_results", 40, |g| {
            close_all(g);
            with_session(g, |_, s| Game::wev_results_sample(s));
        }),
        ("hud_captions", 20, |g| {
            close_all(g);
            // Settings -> Access -> Sound captions, three cues at once.
            crate::nodes::prefs::update(|s| s.access.captions = true);
            crate::nodes::captions::boss_telegraph("The Lantern Colossus", "slam");
            crate::nodes::captions::ally_down("Odessa");
            crate::nodes::captions::cue(crate::logic::audio::ev::TRIAL_BELL, None);
        }),
        // The longest line on what felled one, and the longest on what fits meanwhile.
        ("hud_felled", 30, |g| {
            close_all(g);
            with_session(g, |g, s| {
                g.felled_sample(s);
                g.meanwhile_sample(s);
            });
        }),
        ("hud_busy", 150, |g| {
            close_all(g);
            fake(|f| {
                f.party = full_party();
                f.boss = Some(("The Lantern Colossus".into(), 3400, 5200, 2, 3));
            });
            with_session(g, |g, s| {
                crate::nodes::banners::hush();
                s.quests
                    .hud
                    .banner("New quest", "A Light in Lanternrest", 6.0);
                s.skills
                    .toasts
                    .level_up("Stride", "stride", 7, "Tree point");
                s.rpg.hud.chat("Odessa", "on my way, hold the left door");
                s.rpg
                    .hud
                    .chat("Bramblewick", "boss at 60%, save your tonics");
                s.rpg.hud.message("Picked up Ember Shard x3");
                s.rpg
                    .hud
                    .message("World event: Glowfall in Windbreak Gallery");
                g.ui_tour_hurt(s);
            });
        }),
        // A made-up player beside us (co-op only otherwise), inspected.
        ("social_inspect", 60, |g| {
            close_all(g);
            fake(|f| *f = Fake::default());
            with_session(g, |g, s| g.ui_tour_inspect(s, false));
        }),
        ("social_inspect_done", 10, |g| {
            with_session(g, |g, s| g.ui_tour_inspect(s, true));
        }),
        // A trade at its fullest (made up: eight stacks from each side; the real bag comes back
        // with the invitation).
        ("trade_window", 30, |g| {
            close_all(g);
            fake(|f| *f = Fake::default());
            trade_bag(g);
            with_session(g, |g, s| g.trade_tour(s, 0));
        }),
        ("trade_window_theirs", 20, |g| {
            with_session(g, |g, s| g.trade_tour(s, 1));
        }),
        ("trade_window_ready", 20, |g| {
            with_session(g, |g, s| g.trade_tour(s, 2));
        }),
        ("trade_window_coins", 20, |g| {
            with_session(g, |g, s| g.trade_tour(s, 5));
        }),
        ("trade_window_settling", 20, |g| {
            with_session(g, |g, s| g.trade_tour(s, 4));
        }),
        ("hud_trade_invitation", 30, |g| {
            if let Some(bag) = fake(|f| f.bag.take()) {
                g.character.bag = bag;
            }
            with_session(g, |g, s| g.trade_tour(s, 3));
        }),
        // Friendly duels: the menu of two who face each other, the rules, the card, the strip.
        ("duel_menu", 30, |g| {
            close_all(g);
            fake(|f| *f = Fake::default());
            with_session(g, |g, s| g.duel_tour(s, 0));
        }),
        ("duel_rules", 20, |g| {
            with_session(g, |g, s| g.duel_tour(s, 1));
        }),
        ("duel_rules_hits", 20, |g| {
            with_session(g, |g, s| g.duel_tour(s, 5));
        }),
        ("hud_duel_card", 60, |g| {
            with_session(g, |g, s| g.duel_tour(s, 2));
        }),
        ("hud_duel", 20, |g| {
            with_session(g, |g, s| g.duel_tour(s, 3));
        }),
        ("hud_duel_hits", 20, |g| {
            with_session(g, |g, s| g.duel_tour(s, 4));
        }),
        // A character with a ranged weapon: the quiver and its hint, tooltip and comparison, the
        // skill list and trees, stations, looks.
        // (Long enough for the last toasts to go: a card waits for them in play.)
        ("hud_hint_ranged", 300, |g| {
            close_all(g);
            fake(|f| *f = Fake::default());
            wield(g, WeaponClass::Bow);
            g.hints_show("ranged", true);
        }),
        // The same beside a full party list, a boss bar and a world event.
        ("hud_hint_ranged_busy", 60, |g| {
            fake(|f| {
                f.party = (1..8).map(|i| party_row(i, "Bramblewick", None)).collect();
                f.boss = Some(("The Lantern Colossus".into(), 3400, 5200, 2, 3));
                f.event = true;
            });
            with_session(g, |_, s| Game::wev_tour_tracker(s, false));
            g.hints_show("ranged", true);
        }),
        // The tip's all-up case, with a quiver.
        ("hud_hint_ranged_full", 90, |g| {
            close_all(g);
            fake(|f| {
                f.party = full_party();
                f.boss = Some(("The Lantern Colossus".into(), 3400, 5200, 2, 3));
                f.trial = true;
            });
            with_session(g, |g, s| g.trials_tour_tracker(s));
            g.hints_show("ranged", true);
        }),
        // A world event, a party and level-ups around the player frame and the quiver.
        ("hud_event_ranged", 60, |g| {
            close_all(g);
            fake(|f| {
                f.event = true;
                f.party = full_party();
            });
            with_session(g, |_, s| {
                Game::wev_tour_tracker(s, false);
                s.skills
                    .toasts
                    .level_up("Stride", "stride", 7, "Tree point");
            });
        }),
        // An event elsewhere: the quest tracker is up too, until the toasts and the banner come.
        ("hud_event_ranged_away", 300, |g| {
            close_all(g);
            fake(|f| f.event = true);
            with_session(g, |_, s| Game::wev_tour_tracker(s, true));
        }),
        ("hud_event_ranged_news", 30, |g| {
            with_session(g, |_, s| {
                for _ in 0..3 {
                    s.skills
                        .toasts
                        .level_up("Stride", "stride", 7, "Tree point");
                }
                crate::nodes::banners::hush();
                s.quests
                    .hud
                    .banner("New quest", "A Light in Lanternrest", 1.0);
            });
        }),
        ("hud_dialogue_ranged", 90, |g| {
            with_session(g, |g, s| {
                g.quests_talk_to(s, "wick");
                s.quests.tour_dialogue(true);
            });
        }),
        ("menu_ranged_bag", 30, |g| {
            close_all(g);
            let real = g.character.bag.clone();
            fake(|f| {
                f.bag.get_or_insert(real);
            });
            let mut at = None;
            for c in [WeaponClass::Arbalest, WeaponClass::Sling, WeaponClass::Bow] {
                if let Some(it) = ranged_item(g, c) {
                    let _ = g.character.bag.add(it);
                }
                at = at.or_else(|| {
                    g.character
                        .bag
                        .iter()
                        .find(|(_, it)| {
                            it.def().and_then(|d| d.weapon_class()) == Some(WeaponClass::Arbalest)
                        })
                        .map(|(i, _)| i)
                });
            }
            g.open_menu(Tab::Inventory);
            g.menu_focus(Focus::Bag(at.unwrap_or(0)));
        }),
        ("menu_ranged_worn", 20, |g| {
            g.menu_focus(Focus::Equip(EquipSlot::Weapon))
        }),
        ("menu_ranged_character", 20, |g| {
            g.menu_set_tab(Tab::Character)
        }),
        ("menu_ranged_skills", 20, |g| {
            g.menu_set_tab(Tab::Skills);
            let last = crate::logic::skills::data::skills().skills.len() - 1;
            g.menu_focus(Focus::Skill(last));
        }),
        ("menu_ranged_tree_bow", 20, |g| {
            ranged_tree(g, WeaponClass::Bow)
        }),
        ("menu_ranged_tree_arbalest", 20, |g| {
            ranged_tree(g, WeaponClass::Arbalest)
        }),
        ("menu_ranged_tree_sling", 20, |g| {
            ranged_tree(g, WeaponClass::Sling)
        }),
        ("menu_ranged_kit", 20, |g| g.menu_set_tab(Tab::Abilities)),
        ("station_ranged_craft", 30, |g| {
            close_all(g);
            g.open_station_here(Screen::Forge);
            g.station_tour_focus(0, "Arbalest");
        }),
        ("station_ranged_upgrade", 20, |g| {
            g.station_tour_focus(1, "Arbalest")
        }),
        ("station_ranged_reroll", 20, |g| {
            g.station_tour_focus(2, "Arbalest")
        }),
        ("station_ranged_sell", 20, |g| {
            close_all(g);
            g.open_station_here(Screen::Shop);
            g.station_tour_focus(1, "Sling");
        }),
        ("station_ranged_items", 20, |g| {
            close_all(g);
            for d in crate::logic::items::ITEM_DB {
                if d.weapon_class().is_some_and(|c| c.is_ranged()) {
                    g.account().compendium.items.insert(d.id);
                    g.account().compendium.looks.extend(d.visual);
                }
            }
            g.open_station_here(Screen::Compendium);
            g.station_tour_focus(1, "Arbalest");
        }),
        ("station_ranged_looks", 20, |g| {
            g.station_tour_focus(2, "Sling")
        }),
        ("dressing_ranged", 30, |g| {
            close_all(g);
            g.open_dressing(false);
            g.dressing_set_tab(super::dressing::DTab::Weapon, 0);
        }),
        ("ranged_done", 10, |g| {
            close_all(g);
            unwield(g);
        }),
        // The same with a focus: the glow meter in its three states, tooltips, trees, stations.
        ("hud_hint_magic", 300, |g| {
            close_all(g);
            fake(|f| *f = Fake::default());
            wield(g, WeaponClass::Spindle);
            g.hints_show("magic", true);
        }),
        ("hud_hint_magic_busy", 60, |g| {
            fake(|f| {
                f.party = (1..8).map(|i| party_row(i, "Bramblewick", None)).collect();
                f.boss = Some(("The Lantern Colossus".into(), 3400, 5200, 2, 3));
                f.event = true;
            });
            with_session(g, |_, s| Game::wev_tour_tracker(s, false));
            g.hints_show("magic", true);
        }),
        ("hud_magic_calm", 20, |g| {
            close_all(g);
            fake(|f| *f = Fake::default());
            with_session(g, |_, s| s.magic.tour_glow(35.0, 0.0));
        }),
        ("hud_magic_bright", 20, |g| {
            with_session(g, |_, s| s.magic.tour_glow(85.0, 0.0));
        }),
        ("hud_magic_guttered", 20, |g| {
            with_session(g, |_, s| s.magic.tour_glow(100.0, 1.6));
        }),
        // The widest meter (most pips) beside a world event, a full party and level-ups.
        ("hud_event_magic", 60, |g| {
            close_all(g);
            fake(|f| {
                f.event = true;
                f.party = full_party();
            });
            with_session(g, |_, s| {
                s.magic.tour_glow(85.0, 0.0);
                Game::wev_tour_tracker(s, false);
                s.skills
                    .toasts
                    .level_up("Stride", "stride", 7, "Tree point");
            });
        }),
        ("hud_dialogue_magic", 90, |g| {
            close_all(g);
            with_session(g, |g, s| {
                g.quests_talk_to(s, "wick");
                s.quests.tour_dialogue(true);
            });
        }),
        ("menu_magic_bag", 30, |g| {
            close_all(g);
            let real = g.character.bag.clone();
            fake(|f| {
                f.bag.get_or_insert(real);
            });
            for c in [WeaponClass::Censer, WeaponClass::Wisplamp] {
                if let Some(it) = ranged_item(g, c) {
                    let _ = g.character.bag.add(it);
                }
            }
            let at = g.character.bag.iter().find(|(_, it)| {
                it.def().and_then(|d| d.weapon_class()) == Some(WeaponClass::Censer)
            });
            let at = at.map_or(0, |(i, _)| i);
            g.open_menu(Tab::Inventory);
            g.menu_focus(Focus::Bag(at));
        }),
        ("menu_magic_worn", 20, |g| {
            g.menu_focus(Focus::Equip(EquipSlot::Weapon))
        }),
        ("menu_magic_character", 20, |g| {
            g.menu_set_tab(Tab::Character)
        }),
        ("menu_magic_tree_wisplamp", 20, |g| {
            ranged_tree(g, WeaponClass::Wisplamp)
        }),
        ("menu_magic_tree_spindle", 20, |g| {
            ranged_tree(g, WeaponClass::Spindle)
        }),
        ("menu_magic_tree_censer", 20, |g| {
            ranged_tree(g, WeaponClass::Censer)
        }),
        ("menu_magic_kit", 20, |g| g.menu_set_tab(Tab::Abilities)),
        ("station_magic_craft", 30, |g| {
            close_all(g);
            g.open_station_here(Screen::Forge);
            g.station_tour_focus(0, "Wisplamp");
        }),
        ("station_magic_upgrade", 20, |g| {
            g.station_tour_focus(1, "Spindle")
        }),
        ("station_magic_reroll", 20, |g| {
            g.station_tour_focus(2, "Censer")
        }),
        ("station_magic_buy", 20, |g| {
            close_all(g);
            g.open_station_here(Screen::Shop);
            g.station_tour_focus(0, "Training Wisplamp");
        }),
        ("station_magic_items", 20, |g| {
            close_all(g);
            for d in crate::logic::items::ITEM_DB {
                if d.weapon_class().is_some_and(|c| c.is_magic()) {
                    g.account().compendium.items.insert(d.id);
                    g.account().compendium.looks.extend(d.visual);
                }
            }
            g.open_station_here(Screen::Compendium);
            g.station_tour_focus(1, "Wisplamp");
        }),
        ("station_magic_looks", 20, |g| {
            g.station_tour_focus(2, "Censer")
        }),
        ("dressing_magic", 30, |g| {
            close_all(g);
            g.open_dressing(false);
            g.dressing_set_tab(super::dressing::DTab::Weapon, 0);
        }),
        // A named weapon in the bag beside the one in hand: the longest tooltip there is.
        ("menu_magic_named", 30, |g| {
            close_all(g);
            wield(g, WeaponClass::Wisplamp);
            let real = g.character.bag.clone();
            fake(|f| {
                f.bag.get_or_insert(real);
            });
            let mut made = Vec::new();
            if let Some(s) = g.session.as_mut() {
                for id in [1712, 1708] {
                    made.push(crate::logic::dev::content::make(id, None, 60, &mut s.rng));
                }
            }
            for it in made {
                let _ = g.character.bag.add(it);
            }
            let at = g.character.bag.iter().find(|(_, it)| it.def == 1712);
            let at = at.map_or(0, |(i, _)| i);
            g.open_menu(Tab::Inventory);
            g.menu_focus(Focus::Bag(at));
        }),
        ("magic_done", 10, |g| {
            close_all(g);
            unwield(g);
        }),
        // Instruments: the strip with keys down in both scales, a drum, with company; following a
        // tune; the tune book's pages; Jory's shelf.
        ("music_strip", 40, |g| {
            music_play(g, Instrument::Lute, false, false);
            music_press(&["note_6", "note_pad_3"]);
        }),
        ("music_strip_full", 40, |g| {
            music_play(g, Instrument::Whistle, true, false);
            with_session(g, |g, s| {
                g.music_set_beat(s, 2);
                g.music_toggle_record(s);
            });
            music_press(&["note_11", "note_pad_5"]);
        }),
        ("music_strip_drum", 40, |g| {
            music_play(g, Instrument::Drum, false, false);
            music_press(&["note_20", "note_pad_6"]);
        }),
        ("music_strip_join", 40, |g| {
            music_play(g, Instrument::Bellows, false, true);
        }),
        ("music_strip_guide", 60, |g| {
            music_play(g, Instrument::Fiddle, false, false);
            music_guide(g, "pells_last_price", 5);
        }),
        // One hand: fewer keys, what taps left on in words, and which octave the tune asks for.
        ("music_strip_left", 60, |g| {
            music_one_hand(g, Layout::LeftHand, Layout::LeftPad, false);
            music_press(&["music_sharp", "note_10", "note_pad_3"]);
        }),
        ("music_strip_left_guide", 60, |g| {
            music_one_hand(g, Layout::LeftHand, Layout::LeftPad, true);
            music_press(&["music_up"]);
        }),
        ("music_strip_right_guide", 60, |g| {
            music_one_hand(g, Layout::RightHand, Layout::RightPad, true);
            music_press(&["music_down"]);
        }),
        // To the beat, a bar and more after it began.
        ("music_strip_guide_beat", 420, |g| {
            music_play(g, Instrument::Lute, true, true);
            music_guide(g, "glimmer_hall_both_ways", 0);
        }),
        ("music_strip_guide_wait", 60, |g| {
            music_play(g, Instrument::Bars, false, false);
            with_session(g, |g, s| g.music_set_beat(s, 1));
            music_guide(g, "slack_before_the_turn", 0);
        }),
        ("music_strip_guide_drum", 60, |g| {
            music_play(g, Instrument::Drum, false, false);
            music_guide(g, "brans_second_hammer", 3);
        }),
        // The longest messages beside the strip.
        ("music_strip_feed", 60, |g| {
            music_play(g, Instrument::Whistle, true, false);
            with_session(g, |_, s| {
                for _ in 0..3 {
                    s.toast("Tamsin-the-Bold gives you a tune: Slow Lantern (in your tune book)");
                }
            });
            music_guide(g, "pells_last_price", 12);
        }),
        ("music_book_instruments", 20, |g| {
            music_page(g, Music::Instruments, 2, false)
        }),
        // Nothing owned but the drum: where the others are.
        ("music_book_instruments_few", 20, |g| {
            music_page(g, Music::Instruments, 0, false);
            with_session(g, |g, s| {
                g.character.music = Default::default();
                g.character.music.give(Instrument::Drum);
                g.music_book_tour(s, Music::Instruments, 4, false);
            });
        }),
        ("music_book_sheets", 20, |g| {
            music_page(g, Music::Sheets, 2, false)
        }),
        ("music_book_sheets_missing", 20, |g| {
            music_page(g, Music::Sheets, 5, false)
        }),
        ("music_book_own", 20, |g| {
            music_page(g, Music::Own, 1, false)
        }),
        ("music_book_own_given", 20, |g| {
            music_page(g, Music::Own, 0, false)
        }),
        ("music_book_give", 20, |g| {
            music_page(g, Music::Own, 1, true)
        }),
        ("music_book_players", 20, |g| {
            music_page(g, Music::Players, 0, false)
        }),
        ("music_book_players_mute", 20, |g| {
            music_page(g, Music::Players, 4, false)
        }),
        ("music_shelf", 20, |g| {
            close_all(g);
            music_made_up(g, 300);
            g.character.music = Default::default();
            g.character.music.give(Instrument::Drum);
            with_session(g, |g, s| g.music_book_tour(s, Music::Shelf, 2, false));
        }),
        ("music_done", 10, close_all),
        // Lamps of one's own: the strip one builds them with, on its longest names, then on words.
        ("lamp_strip", 20, |g| {
            close_all(g);
            with_session(g, |g, s| g.strip_tour(s, 1));
        }),
        ("lamp_words", 20, |g| {
            with_session(g, |g, s| g.strip_tour(s, 4));
        }),
        ("lamp_done", 10, |g| {
            with_session(g, |g, s| g.strip_close(s, false));
            close_all(g);
        }),
        // Lodgings (last: it travels into the room): the hub door, Bram's cart, the room, its
        // ledger, edit mode, the trophies, the guest book and signing it.
        ("lodge_door", 30, |g| {
            close_all(g);
            fake(|f| *f = Fake::default());
            with_session(g, |g, s| g.lodging_door_menu(s));
        }),
        ("lodge_vendor", 30, |g| {
            close_all(g);
            with_session(g, |g, s| g.lodging_vendor_window(s));
        }),
        ("lodge_room", 200, |g| {
            close_all(g);
            with_session(g, |g, s| {
                s.lodging.close_window();
                g.lodging_menu_pick(s, super::lodging::LodgeAct::EnterMine);
            });
        }),
        ("lodge_ledger", 30, |g| {
            close_all(g);
            with_session(g, |g, s| g.lodging_ledger_menu(s, 0));
        }),
        ("lodge_edit", 40, |g| {
            close_all(g);
            with_session(g, |g, s| g.lodging_open_edit(s));
        }),
        ("lodge_trophies", 30, |g| {
            close_all(g);
            with_session(g, |g, s| {
                g.lodging_close_edit(s, false);
                g.lodging_trophies_window(s);
            });
        }),
        ("lodge_book", 30, |g| {
            close_all(g);
            with_session(g, |g, s| {
                g.lodging_menu_pick(s, super::lodging::LodgeAct::Book)
            });
        }),
        ("lodge_sign", 30, |g| {
            close_all(g);
            with_session(g, |g, s| {
                g.lodging_menu_pick(s, super::lodging::LodgeAct::Sign)
            });
        }),
    ]
}

impl UiTour {
    pub(super) fn from_args() -> Option<Self> {
        let has = Os::singleton()
            .get_cmdline_user_args()
            .as_slice()
            .iter()
            .any(|a| a.to_string().starts_with("--ui-tour"));
        if !has {
            return None;
        }
        let dir = arg("--ui-tour=").filter(|d| !d.is_empty());
        Some(Self {
            dir,
            steps: match arg("--ui-tour-only=") {
                Some(names) => only(steps(), &names),
                None => steps(),
            },
            next: 0,
            wait: 0,
            pending: None,
            issues: 0,
            started: false,
        })
    }
}

impl Game {
    pub(super) fn ui_tour_install(&mut self) {
        self.tour = UiTour::from_args();
        if self.tour.is_some() {
            if arg("--ui-tour-pad").is_some() {
                crate::nodes::prefs::force_device(crate::logic::bindings::Device::Gamepad);
            }
            // The audit at each UI scale / text size / contrast (smoke stage `ui-audit`).
            let ui = arg("--ui-tour-ui=").and_then(|v| v.parse::<u16>().ok());
            let large = arg("--ui-tour-large-text").is_some();
            let largest = arg("--ui-tour-largest-text").is_some();
            let plain = arg("--ui-tour-plain-font").is_some();
            let contrast = arg("--ui-tour-contrast").is_some();
            crate::nodes::prefs::update(|s| {
                if let Some(ui) = ui {
                    s.video.ui_scale = ui;
                }
                s.video.large_text = large || largest;
                s.access.largest_text = largest;
                s.access.plain_font = plain;
                s.access.high_contrast = contrast;
            });
            let v = crate::nodes::prefs::get();
            godot_print!(
                "[ui-tour] started (UI {}%, large text {}, largest {}, plain font {}, high contrast {})",
                v.video.ui_scale,
                v.video.large_text,
                v.access.largest_text,
                crate::nodes::theme::plain(),
                v.access.high_contrast
            );
        }
    }

    /// The world map with everything known, more party members and quests than its lists hold.
    /// Built from made-up arguments: the session and the save stay as they are.
    fn tour_map_full(&mut self, s: &mut super::Session) {
        use crate::nodes::world_map;
        let world = &s.zone.world;
        let zones: std::collections::BTreeSet<String> = world.zones.keys().cloned().collect();
        let feet = s.player.bind().feet();
        let party: Vec<world_map::MapMember> = FULL_PARTY
            .iter()
            .enumerate()
            .map(|(i, (name, zone))| world_map::MapMember {
                name: (*name).to_owned(),
                zone: (*zone).to_owned(),
                pos: (*zone == s.zone.zone_id)
                    .then(|| feet + crate::logic::math::V2::new(40.0 * i as f32 + 24.0, 0.0)),
            })
            .collect();
        let lit: Vec<(String, bool)> = zones
            .iter()
            .map(|z| (z.clone(), z == "glimmer_hall"))
            .collect();
        let quests = [
            ("chime_spires", "The Bell That Rang Itself"),
            ("cinder_gate", "Cold Iron"),
            ("crucible_hall", "Cold Iron"),
            ("hollow_drop", "A Light in Lanternrest"),
            ("hub", "Wick's Errand"),
            ("ivy_cistern", "Moss for the Still"),
        ];
        let marks: Vec<(String, Vec<String>)> = quests
            .iter()
            .map(|(z, q)| {
                let mut names = vec![(*q).to_owned()];
                if *z == "cinder_gate" {
                    names.push("Letters to the Foundry Below".to_owned());
                    names.push("Ember Tithe".to_owned());
                }
                ((*z).to_owned(), names)
            })
            .collect();
        let mut c = world_map::build(world, &zones, &s.zone.zone_id, feet, 1, &party, &lit);
        world_map::add_close_hint(&mut c);
        // A mini-boss in every zone that can have one, half of them beaten.
        let minis: Vec<world_map::MiniMark> = world
            .zones
            .values()
            .filter(|z| !z.start && !z.id.ends_with("_arena"))
            .enumerate()
            .map(|(i, z)| world_map::MiniMark {
                name: z.name.clone(),
                zone: z.id.clone(),
                pos: z.miniboss.as_ref().map_or(z.spawn, |(_, at)| *at),
                beaten: i % 2 == 0,
            })
            .collect();
        // (The longest line: name and zone.)
        let long = (0..minis.len()).max_by_key(|i| minis[*i].name.len());
        world_map::add_mini_marks(&mut c, world, &minis, long, true);
        world_map::add_quest_marks(&mut c, world, 1, &marks);
        world_map::add_hint(&mut c, "use_potion", "party: travel, trade");
        s.zone.show_map(c);
    }

    /// Hurts the player a little so the HP bar and low-health cues show.
    fn ui_tour_hurt(&mut self, s: &mut super::Session) {
        let _ = self;
        let mut p = s.player.bind_mut();
        p.hp = (p.max_hp / 3).max(1);
    }

    pub(super) fn ui_tour_tick(&mut self) {
        let Some(mut t) = self.tour.take() else {
            return;
        };
        if !t.started {
            t.started = true;
            t.wait = 60;
        }
        if t.wait > 0 {
            t.wait -= 1;
            self.tour = Some(t);
            return;
        }
        if let Some(name) = t.pending.take() {
            let root = self.base().get_tree().get_root().upcast::<Node>();
            t.issues += crate::nodes::ui_check::check_and_log(root, name);
            if name.starts_with("music_strip") {
                let drawn = self.session.as_ref().map(|s| s.music.strip_issues());
                for i in drawn.into_iter().flatten() {
                    godot_print!("[ui-check] {name}: strip: {i}");
                    t.issues += 1;
                }
                // (Grown, the feed reaches where the camera puts whoever plays.)
                let over = self.session.as_ref().and_then(|s| {
                    let me = Rect2::from_components(
                        s.music.feet.x - 10.0,
                        s.music.feet.y - 40.0,
                        20.0,
                        40.0,
                    );
                    s.rpg.hud.feed_box().filter(|f| f.intersects(me))
                });
                if let Some(f) = over
                    && crate::nodes::display::ui_scale() > 1.0
                {
                    godot_print!("[ui-check] {name}: the feed {f:?} covers the player");
                    t.issues += 1;
                }
            }
            if name.starts_with("hud_hint") {
                for i in crate::nodes::display::tip_issues() {
                    godot_print!("[ui-check] {name}: place {i}");
                    t.issues += 1;
                }
            }
            // The player frame, the quiver and the dialogue box follow the UI scale.
            if name.starts_with("hud_") {
                for i in crate::nodes::display::firm_issues() {
                    godot_print!("[ui-check] {name}: not at the UI scale: {i}");
                    t.issues += 1;
                }
            }
            if name.starts_with("hud_") {
                let root = self.base().get_tree().get_root().upcast::<Node>();
                let c = crate::nodes::ui_check::coverage(root) * 100.0;
                godot_print!("[ui-tour] {name}: the HUD covers {c:.2}% of the view");
            }
            let (full, all) = crate::nodes::display::scaled_counts();
            if crate::nodes::display::ui_scale() > 1.0 {
                godot_print!("[ui-tour] {name}: {full} of {all} pieces at the asked UI scale");
            }
            if let Some(dir) = &t.dir {
                shot(self, dir, name);
            }
        }
        let Some((name, frames, f)) = t.steps.get(t.next).copied() else {
            godot_print!("[ui-tour] total {} issue(s)", t.issues);
            companions_back(self);
            fake(|f| *f = Fake::default());
            self.base().get_tree().quit();
            return;
        };
        t.next += 1;
        t.pending = Some(name);
        t.wait = frames;
        // The step may rebuild screens that read the tour state: keep it out meanwhile.
        f(self);
        self.tour = Some(t);
    }
}

fn shot(g: &Game, dir: &str, name: &str) {
    if DisplayServer::singleton().get_name() == "headless" {
        return;
    }
    std::fs::create_dir_all(dir).ok();
    let path = std::path::Path::new(dir).join(format!("{name}.png"));
    if arg("--ui-tour-scale=").is_some() {
        // The whole window as the player sees it (the engine only hands out the 640x360
        // view): X11's `import`, as the gallery script runs under xvfb.
        let args: PackedStringArray = ["-window", "root", &path.to_string_lossy()]
            .iter()
            .map(|s| GString::from(*s))
            .collect();
        Os::singleton().execute("import", &args);
        godot_print!("[ui-tour] shot {} (screen)", path.display());
        return;
    }
    let Some(img) = g
        .base()
        .get_viewport()
        .and_then(|v| v.get_texture())
        .and_then(|tex| tex.get_image())
    else {
        return;
    };
    img.save_png(path.to_string_lossy().as_ref());
    godot_print!("[ui-tour] shot {}", path.display());
}
