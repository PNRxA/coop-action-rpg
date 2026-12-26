//! Item commands: give, wear, unlock, kits (what they do to a character: `logic/dev/content.rs`).

use super::{Command, Out, say};
use crate::logic::dev::content::{self, RARITIES, Thing};
use crate::logic::dev::registry::{opt, req};
use crate::logic::dev::{Args, Domain, Kind, Names, Section, Spec, grow};
use crate::logic::items::{DefId, item_def};
use crate::logic::math::V2;
use crate::nodes::game::{Game, Session};

const ITEM: Kind = Kind::Name(Domain::Item);
const RARITY: Kind = Kind::Word(RARITIES);
const LEVEL: Kind = Kind::Int(1, content::MAX_ITEM_LEVEL as i64);

const fn spec(name: &'static str, about: &'static str) -> Spec {
    Spec::new(name, Section::Items, about)
}

pub(super) const COMMANDS: &[Command] = &[
    Command::session(
        spec("give", "Puts items in your bag, or furnishings in your lodging's storage")
            .args(&[
                req("item", ITEM),
                opt("n", Kind::Int(1, 999)),
                opt("rarity", RARITY),
                opt("level", LEVEL),
            ])
            .more("Gear is rolled at your level or the zone's (the higher), unless you give one. What the bag can't hold isn't given.")
            .examples(&["give red_tonic 20", "give riveted_helm 1 epic", "give \"Copper Ore\" 50"]),
        give,
    ),
    Command::session(
        spec("equip", "Gives a piece of gear and puts it on, whatever level it asks for")
            .args(&[req("item", ITEM), opt("rarity", RARITY), opt("level", LEVEL)])
            .more("What you wore there goes to the bag. Relics: `relic`.")
            .examples(&["equip gloamreap_scythe legendary 40"]),
        equip,
    ),
    Command::session(
        spec("take", "Takes items out of your bag (all of them if no number is given)")
            .args(&[req("item", ITEM), opt("n", Kind::Int(1, 999))]),
        take,
    ),
    Command::session(
        spec("drop_coins", "Lays coins on the floor beside you, yours alone like any drop")
            .args(&[req("n", Kind::Int(1, 99_999)), opt("px", Kind::Int(-600, 600))])
            .more("px: how far off, negative to the left (30 if left out). For fetching companions and the magnet's reach.")
            .examples(&["drop_coins 10 90"]),
        |g, s, a| {
            let (n, px) = (a.int("n").unwrap_or(1), a.int("px").unwrap_or(30));
            let at = s.player.bind().feet() + V2::new(px as f32, 0.0);
            g.coins_at(s, at, n as u32);
            say(format!("{n} coins at {:.0} {:.0}", at.x, at.y))
        },
    ),
    Command::session(
        spec("empty_bag", "Empties your bag (what you wear stays)"),
        |g, s, _| {
            let n = g.character.bag.used();
            g.character.bag = Default::default();
            g.dev_character_changed(s);
            say(format!("{n} slot(s) emptied"))
        },
    ),
    Command::session(
        spec("unlock", "Unlocks a cosmetic, or everything of a kind")
            .args(&[req(
                "what",
                Kind::NameOr(
                    Domain::Cosmetic,
                    &["all", "cosmetics", "recipes", "compendium", "map", "abilities", "titles"],
                ),
            )])
            .more("All but map and abilities are shared by every character of the account. The compendium pays its milestones."),
        unlock,
    ),
    Command::session(
        spec("deed", "Brings a deed on, or finishes it")
            .args(&[req("deed", Kind::Name(Domain::Deed)), opt("n", Kind::Int(1, 100_000))])
            .more("n: how many more. It pays as if it had been done, once for the account.")
            .examples(&["deed not_there 90", "deed long_way_down 1", "deed jack"]),
        |g, _, a| {
            let id = a.need("deed");
            let d = crate::logic::deeds::deed(id).ok_or(format!("`{id}` is not a deed"))?;
            say(g.deeds_dev(d, a.int("n").map(|n| n as u32)))
        },
    ),
    Command::session(
        spec("fathom_pays", "Pays you as if you had fought Old Fathom to the end")
            .args(&[opt("how", Kind::Word(&["won", "lost"])), opt("days", Kind::Int(0, 1000))])
            .more("days: as if it were so many days later (each first win of a day brings the next gift).")
            .examples(&["fathom_pays", "fathom_pays won 1", "fathom_pays lost"]),
        fathom_pays,
    ),
    Command::session(
        spec("kit", "Makes you a typical player of the zone's level: skills, gear, tonics")
            .args(&[opt("level", LEVEL)])
            .more("Name and look stay; skills and the weapon, head, body and leg slots are replaced. In town: your own level.")
            .examples(&["kit", "kit 26"]),
        kit,
    ),
];

pub(super) fn names(_g: &Game, _n: &mut Names) {
    // `content::fill` (called by `character::names`) lists the items with the rest.
}

fn fathom_pays(g: &mut Game, s: &mut Session, a: &Args) -> Out {
    use crate::logic::giant::{Mine, Outcome};
    let won = a.str("how") != Some("lost");
    let o = Outcome {
        won,
        secs: 480.0,
        hold: if won { 0.0 } else { 0.4 },
        level: crate::logic::balance::balance().zone_level("great_balance"),
        dusk: crate::logic::dusk::now(),
    };
    let m = Mine {
        present: 480.0,
        blows: 1.0,
        turned: 60.0,
        ..Mine::default()
    };
    let day = crate::nodes::game::econ::now_day() + a.int("days").unwrap_or(0) as u32;
    // (A number no real fight has: they count up from the start of the clock.)
    let fight = u64::MAX - u64::from(s.rng.below(u32::MAX));
    let pay = g.character.giant.settle(fight, &o, &m, day);
    let pay = pay.ok_or("that fight was paid already")?;
    let at = s.player.bind().feet();
    say(g.giant_pays(s, &pay, at).join("; "))
}

fn gear_level(g: &Game, s: &Session, a: &Args) -> u16 {
    a.int("level").map_or_else(
        || {
            crate::logic::balance::balance()
                .zone_level(&s.zone.zone_id)
                .max(g.character.combat_level())
        },
        |l| l as u16,
    )
}

fn item_arg(a: &Args) -> Result<Thing, String> {
    let id = a.need("item");
    content::thing(id).ok_or_else(|| format!("`{id}` is not an item"))
}

fn label(def: DefId) -> &'static str {
    item_def(def).map_or("?", |d| d.name)
}

fn give(g: &mut Game, s: &mut Session, a: &Args) -> Out {
    let n = a.int("n").unwrap_or(1) as u16;
    let level = gear_level(g, s, a);
    let rarity = a.str("rarity").and_then(content::rarity);
    match item_arg(a)? {
        Thing::Item(def) => {
            let got = content::give(&mut g.character, def, n, rarity, level, &mut s.rng);
            g.dev_character_changed(s);
            let name = label(def);
            if got < n {
                return Err(format!(
                    "give: the bag is full: {got} of {n} {name} fitted (`empty_bag` makes room)"
                ));
            }
            say(format!("{got} x {name}"))
        }
        Thing::Furnishing(key) => {
            let cat = crate::logic::lodging::catalog::catalog();
            let got = (0..n)
                .take_while(|_| g.character.lodging.grant(cat, key))
                .count();
            g.dev_character_changed(s);
            let name = cat.get(key).map_or(key, |d| d.name.as_str());
            if got < usize::from(n) {
                return Err(format!(
                    "give: {got} of {n} {name} added: you can own {} at most",
                    crate::logic::lodging::MAX_OWNED
                ));
            }
            say(format!("{got} x {name}, in your lodging's storage"))
        }
    }
}

fn equip(g: &mut Game, s: &mut Session, a: &Args) -> Out {
    let not_gear = || {
        format!(
            "equip: `{}` can't be worn: expected a weapon, armour, a cape or a trinket",
            a.need("item")
        )
    };
    let Thing::Item(def) = item_arg(a)? else {
        return Err(not_gear());
    };
    let slot = item_def(def)
        .and_then(|d| d.equip_slot())
        .ok_or_else(not_gear)?;
    let level = gear_level(g, s, a);
    let rarity = a.str("rarity").and_then(content::rarity);
    let it = content::make(def, rarity, level, &mut s.rng);
    let mut out = format!("wearing {} (item level {})", it.display_name(), it.ilvl);
    // Loading unlocks the looks of worn gear; do it now too.
    if let Some(look) = item_def(def).and_then(|d| d.visual) {
        g.character.owned_looks.insert(look);
    }
    if let Some(old) = g.character.equipment.insert(slot, it) {
        let name = old.display_name();
        out.push_str(&match g.character.add_item(old) {
            Ok(()) => format!(", {name} to the bag"),
            Err(_) => format!(", {name} is gone (bag full)"),
        });
    }
    g.dev_character_changed(s);
    say(out)
}

fn take(g: &mut Game, s: &mut Session, a: &Args) -> Out {
    let Thing::Item(def) = item_arg(a)? else {
        return Err("take: furnishings are in your lodging, not the bag".into());
    };
    let have = g.character.bag.count_of(def);
    let n = a.int("n").map_or(have, |n| have.min(n as u32));
    if n == 0 {
        return Err(format!("take: there is no {} in your bag", label(def)));
    }
    g.character
        .remove_items(def, n.min(u32::from(u16::MAX)) as u16);
    g.dev_character_changed(s);
    say(format!("{n} x {} gone", label(def)))
}

fn unlock(g: &mut Game, s: &mut Session, a: &Args) -> Out {
    let what = a.need("what");
    let all = what == "all";
    let mut out = Vec::new();
    if all || what == "abilities" {
        let n = content::learn_all(&mut g.character);
        out.push(format!("{n} ability(s), both movement unlocks"));
    }
    if all || what == "map" {
        out.push(g.dev_unlock_map(s));
    }
    let world = crate::nodes::game::travel::world_def();
    let acct = g.account();
    if all || what == "cosmetics" {
        out.push(format!("{} cosmetic(s)", content::unlock_cosmetics(acct)));
    }
    if all || what == "titles" {
        out.push(format!("{} title(s)", content::unlock_titles(acct)));
    }
    if all || what == "recipes" {
        out.push(format!("{} recipe(s)", content::unlock_recipes(acct)));
    }
    if all || what == "compendium" {
        let zones = world.zones.keys().cloned();
        let n = content::unlock_compendium(acct, zones);
        out.push(format!("{n} compendium entry(s)"));
    }
    if out.is_empty() {
        out.push(if content::unlock_cosmetic(acct, what) {
            what.to_owned()
        } else {
            format!("{what} was unlocked already")
        });
    }
    g.dev_account_changed();
    g.dev_character_changed(s);
    if g.rpg.econ.readonly {
        out.push("(the account file is from a newer game: nothing of it is saved)".into());
    }
    Ok(vec![format!("unlocked: {}", out.join(", "))])
}

fn kit(g: &mut Game, s: &mut Session, a: &Args) -> Out {
    let zone = crate::logic::balance::balance().zone_level(&s.zone.zone_id);
    let max = crate::logic::skills::skills().max_level;
    let level = a
        .int("level")
        .map_or(grow::typical_level(zone, g.character.combat_level()), |l| {
            l as u16
        })
        .min(max);
    crate::logic::pilot::preset::typical(&mut g.character, level);
    g.dev_character_changed(s);
    {
        let mut p = s.player.bind_mut();
        if p.alive() {
            p.hp = p.max_hp;
        }
    }
    say(format!(
        "a typical player of level {level}: Combat {}, {} healing tonics",
        g.character.combat_level(),
        g.character.healing_potions()
    ))
}

impl Game {
    /// Every zone on the map, every waypoint lit.
    fn dev_unlock_map(&mut self, s: &mut Session) -> String {
        let world = crate::nodes::game::travel::world_def();
        let p = &mut s.zone.progress;
        let before = (p.discovered.len(), p.waypoints.len());
        for z in world.zones.values() {
            p.discovered.insert(z.id.clone());
            if z.waypoint().is_some() {
                p.waypoints.insert(z.id.clone());
            }
        }
        let text = format!(
            "{} zone(s), {} waypoint(s)",
            p.discovered.len() - before.0,
            p.waypoints.len() - before.1
        );
        s.zone.save_progress();
        text
    }

    /// The account was changed: this character gets its share, and it is saved.
    fn dev_account_changed(&mut self) {
        crate::logic::lend::lend(
            self,
            |g| &mut g.character,
            |g, c| g.account().sync_character(c),
        );
        self.econ_save();
    }
}
