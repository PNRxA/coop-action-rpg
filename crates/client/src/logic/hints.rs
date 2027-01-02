//! Onboarding: short, once-per-character hints shown the first time a system becomes relevant
//! (`nodes/game/hints.rs` decides when and draws the card), and the pause menu's Help pages,
//! generated from the same table so the two never disagree.
//!
//! Hint text names actions as `{action}` (an input action id from `logic::bindings`); the UI
//! replaces each with the current binding for the device in use ("[G]", "[LB]"), so a rebind
//! or a gamepad shows the right key. Engine-free.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::bindings::Prompt;
use super::math::Rect;

/// One hint / help page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hint {
    pub id: &'static str,
    /// Help topic it is listed under.
    pub topic: &'static str,
    pub title: &'static str,
    /// One or two short sentences with `{action}` placeholders.
    pub text: &'static str,
    /// Also shown as a first-time card in play (false: Help only).
    pub card: bool,
}

const fn h(
    id: &'static str,
    topic: &'static str,
    title: &'static str,
    text: &'static str,
    card: bool,
) -> Hint {
    Hint {
        id,
        topic,
        title,
        text,
        card,
    }
}

/// Every hint, in Help order. Ids are stored in saves: never rename one.
pub const HINTS: &[Hint] = &[
    h(
        "basics",
        "Basics",
        "Moving and fighting",
        "{jump} jumps (hold for higher), {attack} slashes, {dash} dashes through danger. In the air, {move_down} and a slash bounce you off foes.",
        false,
    ),
    h(
        "ranged",
        "Basics",
        "Shooting",
        "{attack} shoots where you steer, left click at the pointer; hold for the special. {aim} plants your feet. The quiver refills by itself.",
        true,
    ),
    h(
        "magic",
        "Basics",
        "Magic",
        "{attack} casts where you steer, left click at the pointer. Gold glow hits harder, too hot goes dark. Hold and let go: it pours out.",
        true,
    ),
    h(
        "limned",
        "Basics",
        "Limned foes",
        "Magic leaves a pale light on foes. A friend's blow, or any ability, strikes it out: more damage, and the caster's glow cools.",
        false,
    ),
    h(
        "hides",
        "Basics",
        "Thick hides",
        "Bosses shrug off part of every arrow, stone and cast; blades and abilities do full harm. A shooter or caster they bump into is thrown clear and hurt less.",
        false,
    ),
    h(
        "tonic",
        "Basics",
        "Tonics",
        "{use_potion} drinks a tonic. At a shrine or waypoint, {move_up}, then Rest, refills health and kindle; fallen foes return too.",
        false,
    ),
    h(
        "menus",
        "Basics",
        "Your menu",
        "{inventory} opens your bag, character, quests, skills and kit. {world_map} shows the map.",
        false,
    ),
    h(
        "skill_point",
        "Growing",
        "A skill point!",
        "Everything you do trains a skill. Spend its point in that skill's tree: {inventory}, then Skills.",
        true,
    ),
    h(
        "profession_node",
        "Growing",
        "Gathering",
        "Stand at a resource node and press {move_up}, then strike when the marker is in the bright zone. Materials cook, brew and forge into gear.",
        true,
    ),
    h(
        "chart_scrap",
        "Growing",
        "A scrap of a chart",
        "Four scraps make a treasure chart. Piece them together under Charts in the character menu ({inventory}).",
        true,
    ),
    h(
        "chart_hand",
        "Growing",
        "A chart in hand",
        "The picture is a real place somewhere you've been. Find it, stand where the cross belongs and press {move_up}. Fold it up under Charts ({inventory}).",
        true,
    ),
    h(
        "chart_friend",
        "Growing",
        "A friend's chart",
        "You see what a friend unfolds. Look for the place together: everybody at the dig gets a whole share, and nobody can empty it for you.",
        true,
    ),
    h(
        "dead_lamp",
        "World",
        "A dead lamp",
        "Off the way stand lamps that went out. Each has its own reason: press {move_up} at it. Put it right, and the lamp that burns there from then on is yours to build.",
        true,
    ),
    h(
        "relic_slot",
        "Growing",
        "Relics",
        "You found a relic: wear it in the Kit tab ({inventory}, then Kit) for a passive effect. More slots open as your total level grows.",
        true,
    ),
    h(
        "ability",
        "Growing",
        "Abilities",
        "Put learned abilities on your bar in the Kit tab; cast them with the ability keys. They burn kindle, which fighting refills.",
        false,
    ),
    h(
        "challenges",
        "Growing",
        "Challenges",
        "Three small goals a day, three bigger ones a week: Challenges, at the foot of your menu ({inventory}). They pay glints, which buy looks; with a friend, more.",
        true,
    ),
    h(
        "waypoint",
        "World",
        "Waypoints",
        "This one is lit now. {move_up}: Rest here, or travel to any other waypoint you have lit.",
        true,
    ),
    h(
        "fallen",
        "World",
        "The fallen stay down",
        "Foes you beat don't come back by themselves. At a shrine or waypoint, {move_up}, then Rest: they return, all over the world.",
        true,
    ),
    h(
        "mini_asleep",
        "World",
        "A sleeping giant",
        "It wakes only when struck, and it is strong. Leave it for later if you like: walk away and it sleeps again. Beaten, it gives something of its own.",
        true,
    ),
    h(
        "mirror",
        "World",
        "The mirror",
        "Change your look any time at the mirror. Looks never change your stats; save outfits and share them as codes.",
        true,
    ),
    h(
        "sounding",
        "World",
        "The Sounding",
        "A weekly dive through remixed rooms. At each landing everyone votes on a modifier; deeper fathoms pay more.",
        true,
    ),
    h(
        "tide",
        "World",
        "Deep water",
        "Water floats you up. Hold {move_down} to sink, {jump} to kick; from the surface a jump is a full jump. The tide is a lift.",
        true,
    ),
    h(
        "tide_bell",
        "World",
        "The tide bell",
        "A bell and rising bubbles mean the tide is about to come in. Be on the water, or above it. High water always ebbs again.",
        true,
    ),
    h(
        "hollow_light",
        "World",
        "A light hollow",
        "Motes rising, lines hanging slack: you weigh little here. Hold {jump} for a leap of seven tiles, and take your time steering the way down.",
        true,
    ),
    h(
        "hollow_heavy",
        "World",
        "A heavy hollow",
        "Motes streaming down, lines dead straight: jumps are short, falls are fast. Where they tremble and a chime rings, it is about to turn.",
        true,
    ),
    h(
        "dust_light",
        "World",
        "Dust in the light",
        "Up here light can hold you: where it falls, dust gathers into ledges. When they crumble at the edges it is about to go.",
        true,
    ),
    h(
        "wakelamp",
        "World",
        "A wakelamp",
        "It lights when you come near, and burns on for a few breaths once you go: cross before it is out. With a friend beside it, it stays lit.",
        true,
    ),
    h(
        "lamp_capped",
        "World",
        "A cone on the lamp",
        "Something has put this lamp out, and it stays out for a while. Strike the cone until it comes off. Dousers leave lamps alone that somebody stands beside.",
        true,
    ),
    h(
        "great_sheet",
        "World",
        "The great sheet",
        "It falls on the whole room, and no jump clears it. Only the light of a burning lamp spares you: when it goes up, run to a lamp and stay there.",
        true,
    ),
    h(
        "world_event",
        "Together",
        "World event",
        "Anyone in the world can join a world event. Go by waypoint or {party} to travel to a friend. Everyone who helps is rewarded.",
        true,
    ),
    h(
        "player_near",
        "Together",
        "Another player",
        "{move_up} next to them: trade or a duel. {ping}: ping (hold for the wheel). {emote}: emote. {party}: party window and travel.",
        true,
    ),
    h(
        "market",
        "Together",
        "The market",
        "At the stall in Lanternrest you sell to the players of your world and buy from them. It sells while you are away. The chest there is for all of you.",
        false,
    ),
    h(
        "trials",
        "Together",
        "Lantern Trials",
        "Open a trial at the Trial Gate ({move_up}); friends join from the gate. Ring the bell to begin. Ranks pay seals for the trial shop.",
        true,
    ),
    h(
        "trial_lantern",
        "Together",
        "Gloam Crossing",
        "{move_up} takes or sets down the lantern. Its bearer can't fight, so guard them, and stay in its light: the gloom bites.",
        true,
    ),
    h(
        "giant",
        "Together",
        "Old Fathom",
        "{move_up} at the bell of the Lowest Landing calls it. Undo what it holds on by; mind the marks on the floor. Whoever falls is soon up again.",
        true,
    ),
    h(
        "giant_light",
        "Together",
        "The Low Lamp",
        "{move_up} picks up a lost lantern: carry it to the Low Lamp. Enough of them and it flares, and all of Old Fathom lies open. If the lamp goes out, it leaves.",
        true,
    ),
    h(
        "giant_winch",
        "Together",
        "The winches",
        "{move_up} at a winch takes hold, and you turn it until you move. Others keep the ravels off you.",
        true,
    ),
    h(
        "lodging",
        "World",
        "Your lodging",
        "The lodging door ({move_up}) east of the Trial Gate leads to your own room, or a friend's. Bram's cart beside it sells furnishings.",
        true,
    ),
    h(
        "decorating",
        "World",
        "Decorating",
        "{move_up} at the ledger by the door: Decorate. {jump} places or picks up, {attack} flips, {use_potion} stores. Trophies hang themselves.",
        true,
    ),
    h(
        "revive",
        "Together",
        "Reviving",
        "A downed friend can be brought back: stand by them and hold {interact} (or tap it, with the Revive setting on Toggle).",
        false,
    ),
    h(
        "companion",
        "Style",
        "Companions and outfits",
        "Companions you meet follow you around; save whole outfits in the dressing room at the mirror or from Wardrobe.",
        false,
    ),
    h(
        "companion_met",
        "Style",
        "Your companion",
        "It grows fond of you as you play. Menu > Companions: name it, dress it. {move_up} pets it when you stand still; {emote} > Call companion brings it.",
        true,
    ),
    h(
        "instrument",
        "Together",
        "Your instrument",
        "{instrument} takes it out. Press any letter keys: in the easy scale they all sound right. {music_book} then opens the tune book.",
        true,
    ),
    h(
        "music_beat",
        "Together",
        "Playing together",
        "Instrument in hand, {music_beat} sets a beat for everyone here. You hear each other a bar later, in time. Without it, play freely.",
        true,
    ),
    h(
        "host_online",
        WITH_FRIENDS,
        "Host online",
        "Play, Host online: your computer runs the world while you play. Give friends the code from the Party window ({party}). It is new every time.",
        false,
    ),
    h(
        "join_code",
        WITH_FRIENDS,
        "Join with code",
        "Play, Join with code: type or paste what your friend sees. Your character comes along, with its level, bag and quests.",
        false,
    ),
    h(
        "host_goods",
        WITH_FRIENDS,
        "What stays with the host",
        "Chest, market, gifts and coins from sales rest on the host's computer. Nothing is lost, but you reach it only while they host.",
        false,
    ),
    h(
        "host_remove",
        WITH_FRIENDS,
        "Who may come in",
        "Whoever has the code. The host can remove somebody, change the code, or close the world to new guests: {party}, last row.",
        false,
    ),
    h(
        "ip_address",
        WITH_FRIENDS,
        "Your IP address",
        "Host and guests can see each other's. A box where you host or type the code hides yours (slower). A host who hides hides everyone's.",
        false,
    ),
];

/// The topic about hosting and joining with a code: only there if the game can do that.
pub const WITH_FRIENDS: &str = "With friends";

/// The hint with this id.
pub fn hint(id: &str) -> Option<&'static Hint> {
    HINTS.iter().find(|h| h.id == id)
}

impl Hint {
    /// Its text for the device in use (`pad`: a gamepad; `aim`: what aims there; `half`: all
    /// of it is on one half).
    pub fn text_for(&self, pad: bool, aim: Prompt, half: bool) -> &'static str {
        match self.id {
            "ranged" if aim == Prompt::RightStick => RANGED_ON_PAD,
            "ranged" if aim == Prompt::None && pad => RANGED_NO_AIM_PAD,
            "ranged" if aim == Prompt::None => RANGED_NO_AIM,
            "ranged" if pad => RANGED_ON_AIM_PAD,
            "magic" if pad => MAGIC_ON_PAD,
            "instrument" if pad && half => INSTRUMENT_ON_HALF,
            "instrument" if pad => INSTRUMENT_ON_PAD,
            _ => self.text,
        }
    }
}

const RANGED_ON_PAD: &str = "{attack} shoots where you steer, eight ways; held, it draws the special. The right stick aims any way and shoots. The quiver refills by itself.";

/// (With nothing on Aim: the half of a gamepad whose stick walks, or a cleared binding.)
const RANGED_NO_AIM_PAD: &str = "{attack} shoots where you steer, eight ways; held, it draws the special. The quiver refills by itself.";

const RANGED_NO_AIM: &str = "{attack} shoots where you steer, left click at the pointer; hold for the special. The quiver refills by itself.";

/// (With a button on Aim.)
const RANGED_ON_AIM_PAD: &str = "{attack} shoots where you steer, eight ways; held, it draws the special. {aim} plants your feet to aim. The quiver refills by itself.";

const MAGIC_ON_PAD: &str = "{attack} casts where you steer and heats the focus: gold hits harder, too hot goes dark. Hold and let go to pour the glow out.";

const INSTRUMENT_ON_PAD: &str = "{emote}, then {use_potion} takes it out. The D-pad and face buttons are notes: in the easy scale all sound right. {music_book}: the tune book.";

const INSTRUMENT_ON_HALF: &str = "It is in the pause menu ({menu}). The buttons are notes: in the easy scale all sound right. Tap the stick up or down for another octave.";

/// Help topics in order, each once.
pub fn topics() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for h in HINTS {
        if !out.contains(&h.topic) {
            out.push(h.topic);
        }
    }
    out
}

/// Replaces every `{action}` with `label(action)`; an unknown placeholder stays as written.
pub fn render(text: &str, label: impl Fn(&str) -> Option<String>) -> String {
    let mut out = String::with_capacity(text.len() + 16);
    let mut rest = text;
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        match after.find('}') {
            Some(j) => {
                let name = &after[..j];
                match label(name) {
                    Some(l) => out.push_str(&l),
                    None => {
                        out.push('{');
                        out.push_str(name);
                        out.push('}');
                    }
                }
                rest = &after[j + 1..];
            }
            None => {
                out.push_str(&rest[i..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

/// What a character has been shown (a defaulted field of the character save: older saves
/// load with nothing seen).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HintSave {
    pub seen: BTreeSet<String>,
}

impl HintSave {
    pub fn seen(&self, id: &str) -> bool {
        self.seen.contains(id)
    }

    /// Marks `id` seen; true the first time.
    pub fn mark(&mut self, id: &str) -> bool {
        self.seen.insert(id.to_owned())
    }

    /// A card came down after `shown` of its `total` seconds because the player left the place it is
    /// about: one that was hardly up comes again the next time they are there.
    pub fn cut_short(&mut self, id: &str, shown: f32, total: f32) {
        if shown < total / 2.0 {
            self.seen.remove(id);
        }
    }
}

/// Hints about something that stands where it came up: in another zone they only puzzle.
pub fn of_a_place(id: &str) -> bool {
    matches!(
        id,
        "profession_node"
            | "waypoint"
            | "mini_asleep"
            | "mirror"
            | "sounding"
            | "tide"
            | "tide_bell"
            | "hollow_light"
            | "dust_light"
            | "wakelamp"
            | "lamp_capped"
            | "great_sheet"
            | "hollow_heavy"
            | "trials"
            | "trial_lantern"
            | "giant"
            | "giant_light"
            | "giant_winch"
            | "lodging"
            | "decorating"
    )
}

/// Seconds between two cards.
pub const CARD_GAP: f32 = 18.0;
/// Seconds from one card coming up to the next, however early the first one left: two a minute at
/// most.
pub const CARD_EVERY: f32 = 31.0;

/// How long a card with `text` stays (seconds): a moment to notice it, then slow reading speed,
/// since the player is busy playing.
pub fn card_secs(text: &str) -> f32 {
    6.0 + 0.06 * text.chars().count() as f32
}

/// Keeps the card off the player: at a zone's edge the camera stops and they can walk or climb
/// under it. Out of the way from [`Duck::NEAR`] px on, back once they were [`Duck::CLEAR`] px
/// away for [`Duck::BACK_SECS`], so a jump beside it does not make it flicker.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Duck {
    /// Seconds until it comes back (0: it is up).
    wait: f32,
}

impl Duck {
    pub const NEAR: f32 = 12.0;
    pub const CLEAR: f32 = 24.0;
    pub const BACK_SECS: f32 = 0.6;

    /// One tick; `body` and `card` in the same coordinates. True: out of the way.
    pub fn tick(&mut self, body: &Rect, card: &Rect, dt: f32) -> bool {
        let within = |by: f32| {
            Rect::new(
                body.pos.x - by,
                body.pos.y - by,
                body.size.x + 2.0 * by,
                body.size.y + 2.0 * by,
            )
            .intersects(card)
        };
        if within(Self::NEAR) || (self.wait > 0.0 && within(Self::CLEAR)) {
            self.wait = Self::BACK_SECS;
        } else {
            self.wait = (self.wait - dt).max(0.0);
        }
        self.wait > 0.0
    }
}

/// Picks the next card to show from the hints whose moment has come (`due`, in priority
/// order): the first one not seen yet.
pub fn next_card<'a>(
    save: &HintSave,
    due: impl IntoIterator<Item = &'a str>,
) -> Option<&'static Hint> {
    due.into_iter()
        .filter_map(hint)
        .find(|h| h.card && !save.seen(h.id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::bindings::{ACTIONS, Bind, Bindings, Device, Layout};

    const AIM: Prompt = Prompt::Press(Bind::Button { index: 4 });

    /// "Decorating" came up in the lodging and was read among the foes of Rootwound.
    #[test]
    fn a_tip_about_a_place_stays_there() {
        assert!(of_a_place("decorating") && of_a_place("tide_bell"));
        assert!(!of_a_place("skill_point") && !of_a_place("fallen") && !of_a_place("ranged"));
        // What stands in the world (but for the two that hold anywhere in it).
        for h in HINTS.iter().filter(|h| h.card && h.topic == "World") {
            assert!(of_a_place(h.id) || h.id == "fallen", "{}", h.id);
        }
        let mut save = HintSave::default();
        save.mark("decorating");
        save.cut_short("decorating", 9.0, 14.0);
        assert!(save.seen("decorating"), "read");
        save.cut_short("decorating", 1.0, 14.0);
        assert!(!save.seen("decorating"), "hardly up: once more");
    }

    #[test]
    fn no_hint_names_an_aim_that_is_nowhere() {
        let h = hint("ranged").unwrap();
        let mut without = 0;
        for l in Layout::ALL {
            let mut c = Bindings::default();
            l.apply(&mut c);
            for (dev, pad) in [(Device::Keyboard, false), (Device::Gamepad, true)] {
                let aim = c.how("aim", dev);
                let text = h.text_for(pad, aim, c.pad_half().is_some());
                let press = matches!(aim, Prompt::Press(_) | Prompt::Hold(..));
                assert_eq!(text.contains("{aim}"), press, "{} {dev:?}", l.label());
                assert_eq!(text.contains("right stick"), aim == Prompt::RightStick);
                without += u32::from(aim == Prompt::None);
            }
        }
        assert!(without > 0, "no layout leaves Aim out");
    }

    #[test]
    fn ids_unique_and_placeholders_are_actions() {
        let mut ids = BTreeSet::new();
        let texts = HINTS.iter().flat_map(|h| {
            [
                (false, AIM, false),
                (false, Prompt::None, false),
                (true, AIM, false),
                (true, Prompt::RightStick, false),
                (true, Prompt::None, false),
                (true, Prompt::None, true),
            ]
            .map(|(pad, aim, half)| (h, h.text_for(pad, aim, half)))
        });
        for (h, text) in texts {
            ids.insert(h.id);
            let mut rest = text;
            while let Some(i) = rest.find('{') {
                let j = rest[i..].find('}').expect("closed placeholder") + i;
                let name = &rest[i + 1..j];
                assert!(
                    ACTIONS.iter().any(|a| a.id == name),
                    "hint {} names unknown action {name}",
                    h.id
                );
                rest = &rest[j + 1..];
            }
            // Short enough for the card (it has to fit under a full party list).
            assert!(text.len() <= 160, "hint {} is too long", h.id);
        }
        assert_eq!(ids.len(), HINTS.len(), "duplicate hint id");
    }

    #[test]
    fn render_replaces_known_actions() {
        let s = render("{jump} up, {nope} stays, {attack}", |a| {
            (a != "nope").then(|| format!("[{a}]"))
        });
        assert_eq!(s, "[jump] up, {nope} stays, [attack]");
        assert_eq!(render("no braces", |_| None), "no braces");
        assert_eq!(render("open {brace", |_| Some("x".into())), "open {brace");
    }

    #[test]
    fn cards_show_once() {
        let mut save = HintSave::default();
        assert_eq!(
            next_card(&save, ["basics", "waypoint"]).unwrap().id,
            "waypoint"
        );
        assert!(save.mark("waypoint"));
        assert!(!save.mark("waypoint"));
        assert!(next_card(&save, ["waypoint"]).is_none());
        // Old saves: the field is missing.
        let old: HintSave = serde_json::from_str("{}").unwrap();
        assert!(old.seen.is_empty());
    }

    #[test]
    fn longer_cards_stay_longer() {
        assert_eq!(card_secs(""), 6.0);
        assert!((card_secs(&"x".repeat(100)) - 12.0).abs() < 1e-3);
        for h in HINTS.iter().filter(|h| h.card) {
            let t = card_secs(h.text);
            assert!((8.0..=16.0).contains(&t), "{}: {t} s", h.id);
        }
    }

    #[test]
    fn the_card_keeps_off_the_player() {
        let card = Rect::new(488.0, 30.0, 148.0, 80.0);
        let at = |x: f32| Rect::new(x, 60.0, 10.0, 26.0);
        let mut d = Duck::default();
        // 20 px to the left of it: it stays. 10 px, or under it: it goes.
        assert!(!d.tick(&at(458.0), &card, 0.1));
        assert!(d.tick(&at(468.0), &card, 0.1));
        assert!(d.tick(&at(550.0), &card, 0.1));
        // 20 px away again is not enough, however long.
        for _ in 0..50 {
            assert!(d.tick(&at(458.0), &card, 0.1));
        }
        // Clear: back after a moment; a hop back near it starts the wait again.
        assert!(d.tick(&at(400.0), &card, 0.4));
        assert!(d.tick(&at(470.0), &card, 0.1));
        assert!(d.tick(&at(400.0), &card, 0.4));
        assert!(!d.tick(&at(400.0), &card, 0.3));
        assert!(!d.tick(&at(458.0), &card, 0.1));
    }

    /// Whatever place a hint sends the player to is there, and where it says.
    #[test]
    fn hints_name_places_that_exist() {
        use crate::logic::zone::{LodgeObj, ObjKind as K, Station, ZoneObject};
        let world = crate::logic::world::WorldDef::load_dir(std::path::Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../godot/levels"
        )))
        .unwrap();
        let hub = world.zone(&world.start).unwrap();
        let at = |f: &dyn Fn(&K) -> bool| -> Option<&ZoneObject> {
            hub.objects.iter().find(|o| f(&o.kind))
        };
        type Is = fn(&K) -> bool;
        let places: [(&str, Is); 6] = [
            ("shrine", |k| matches!(k, K::Shrine)),
            ("waypoint", |k| matches!(k, K::Waypoint)),
            ("mirror", |k| matches!(k, K::Station(Station::Mirror))),
            ("Trial Gate", |k| matches!(k, K::TrialGate)),
            ("lodging door", |k| matches!(k, K::Lodge(LodgeObj::Door))),
            ("cart", |k| matches!(k, K::Lodge(LodgeObj::Cart))),
        ];
        for h in HINTS {
            for (word, is) in &places {
                assert!(
                    !h.text.contains(word) || at(is).is_some(),
                    "{}: no {word} in the hub",
                    h.id
                );
            }
        }
        let x = |f: Is| at(&f).unwrap().cell;
        let (gate, door) = (x(places[3].1), x(places[4].1));
        assert!(
            hint("lodging")
                .unwrap()
                .text
                .contains("east of the Trial Gate")
        );
        assert!(door.0 > gate.0 && door.1 == gate.1, "{gate:?} {door:?}");
    }

    #[test]
    fn topics_in_order() {
        assert_eq!(topics()[0], "Basics");
        assert!(topics().contains(&"Together"));
    }
}
