//! Travel commands: zones, trials, the Sounding, lodgings, bosses, shrines.
//!
//! All of them end in `start_travel`, the way exits and waypoints work, so a script's next
//! command waits for the zone. Rules (places, dive rooms): `logic/dev/places.rs`.

use coop_protocol::{ClientMsg, GameEvent, LodgingItem, LodgingLayout};

use godot::obj::WithBaseField;

use super::{Command, Out, Wait, say};
use crate::logic::dev::names::Named;
use crate::logic::dev::places::{self, Place};
use crate::logic::dev::registry::{opt, req};
use crate::logic::dev::{Args, Domain, Kind, Names, Section, Spec};
use crate::logic::enemy_ai::catalog;
use crate::logic::math::V2;
use crate::logic::trials::{FEATURED_MODS, Phase, TrialKind, featured};
use crate::logic::zone::{GateTrigger, ObjKind, ZoneDef};
use crate::nodes::game::travel::{Arrival, world_def};
use crate::nodes::game::{Game, Session, trials};

/// Furnished sample rooms: (name, wallpaper, floor, mood, music); the pieces are the lodging
/// test's plans.
const SAMPLES: [(&str, [u8; 4]); 3] = [
    ("cosy", [5, 4, 3, 2]),
    ("sparse", [0, 0, 0, 0]),
    ("themed", [3, 2, 0, 4]),
];
/// The sample rooms' "owners": players nobody can be (ids count up from 1).
const SAMPLE_OWNER: u32 = 0xffff_ff00;

pub(super) const COMMANDS: &[Command] = &[
    Command::game(
        Spec::new("tp", Section::Travel, "Travels to a zone, or to a place in it")
            .aliases(&["zone"])
            .args(&[
                req("zone", Kind::Name(Domain::Zone)),
                opt("entry", Kind::Name(Domain::Entry)),
            ])
            .more("Entries: spawn, an exit's digit, shrine, waypoint, an NPC, a station, chest_1... In the zone you are in, you just move. Menus close, and the fallen get up first.")
            .examples(&["tp hub", "tp hub forge", "tp glimmer_hall 2"]),
        tp,
    ),
    Command::game(
        Spec::new("goto", Section::Travel, "Moves you to a position in this zone (pixels)")
            .args(&[
                req("x", Kind::Num(0.0, 100_000.0)),
                req("y", Kind::Num(0.0, 100_000.0)),
            ])
            .more("Inside a wall, you end up at the nearest free spot. `[status]` lines in the log show positions."),
        goto,
    ),
    Command::game(
        Spec::new("shrine", Section::Travel, "Travels to a zone's shrine")
            .args(&[req("zone", Kind::Name(Domain::Shrine))]),
        |g, a| {
            let zone = a.need("zone").to_owned();
            go(g, |g, s| travel_to(g, s, &zone, "shrine"))
        },
    ),
    Command::game(
        Spec::new("boss", Section::Travel, "Travels into a boss's arena: the fight starts at once")
            .args(&[req("boss", Kind::Name(Domain::Boss))])
            .more("A beaten boss gets up again (online: on whoever runs the arena)."),
        boss,
    ),
    Command::game(
        Spec::new("trial", Section::Travel, "Opens a new Lantern Trial and walks in")
            .args(&[
                req("trial", Kind::NameOr(Domain::Trial, &["featured"])),
                opt("rules", Kind::Word(&["auto", "solo", "party"])),
                opt("modifier", Kind::NameOr(Domain::Modifier, &["none", "featured"])),
            ])
            .more("Rules: how long plates hold, tether size and window go by the number of players. auto: who is there; solo: as if alone; party: as if two (alone, most locks are then out of reach). They hold while you run the room's enemies.")
            .examples(&["trial twinlock_vault", "trial tethered_hall party sharp_teeth", "trial featured"]),
        trial,
    ),
    Command::session(
        Spec::new("trial_begin", Section::Travel, "Rings the trial's bell"),
        |g, s, _| match s.trials.run.as_ref().map(|r| r.phase) {
            _ if s.trials.room.is_none() => Err("trial_begin: you are not in a trial (`trial <id>` opens one)".into()),
            Some(Phase::Lobby) => {
                g.trials_begin(s);
                say("the bell rings")
            }
            _ => Err("trial_begin: this trial has begun already".into()),
        },
    ),
    Command::game(
        Spec::new("trial_leave", Section::Travel, "Leaves the trial, back to the Trial Gate"),
        |g, _| {
            go(g, |g, s| {
                if s.trials.room.is_none() {
                    return Err("trial_leave: you are not in a trial".into());
                }
                g.trials_leave(s);
                say("leaving the trial")
            })
        },
    ),
    Command::game(
        Spec::new("sounding", Section::Travel, "Dives to a fathom of the Sounding")
            .args(&[
                req("fathom", Kind::Int(1, 400)),
                opt("seed", Kind::Text),
            ])
            .more("The seed (week:run, or a run of this week) makes a dive repeatable. Each landing on the way adds the first modifier it offers. Clearing the fathom counts for your records.")
            .examples(&["sounding 6", "sounding 21 2900:7"]),
        sounding,
    ),
    Command::game(
        Spec::new("lodge", Section::Travel, "Travels to your lodging, or to a furnished sample")
            .args(&[opt("room", Kind::Word(&["home", "cosy", "sparse", "themed"]))])
            .more("Samples are shown like a friend's room: nothing in your own changes and nothing is saved."),
        lodge,
    ),
    Command::game(
        Spec::new("play", Section::Travel, "Starts a solo game with the current character")
            .anywhere(),
        |g, _| {
            if g.session.is_some() {
                return Err("play: a game is running already (`title` ends it)".into());
            }
            if g.dressing_is_open() {
                return Err("play: finish the character first".into());
            }
            g.read_play_fields();
            g.save_character();
            // (At once, also right after `title`: a session must start cleanly in the tick
            // another one ended. Smoke stage dev-zones runs `title; play`.)
            g.dev_play_solo();
            say(format!("playing as {}", g.character.name))
        },
    ),
    Command::game(
        Spec::new("title", Section::Travel, "Saves, ends the game and goes to the title screen")
            .anywhere()
            .harmless(),
        |g, _| {
            let Some(s) = g.session.take() else {
                return Err("title: no game is running".into());
            };
            g.end_session(s);
            // (Nor does our world stay online, or the way to a friend's.)
            g.online_leave();
            g.show_title();
            say("back on the title screen")
        },
    ),
    Command::game(
        Spec::new("quit", Section::Travel, "Saves and closes the game")
            .anywhere()
            .harmless(),
        |g, _| {
            g.base().get_tree().quit();
            say("bye")
        },
    ),
    Command::game(
        Spec::new("tpall", Section::Travel, "Visits every zone once and checks that it was entered")
            .more("Prints `zone i/n <id> ok` for each: a quick check that every area loads."),
        tpall,
    ),
];

pub(super) fn names(_g: &Game, n: &mut Names) {
    let w = world_def();
    let balance = crate::logic::balance::balance();
    let named = |z: &ZoneDef| {
        Named::new(&z.id, &z.name)
            .grouped(title_case(z.biome.id()))
            .noted(format!("level {}", balance.zone_level(&z.id)))
    };
    // The way the story goes: biomes by their first level, zones by level.
    let level = |z: &ZoneDef| balance.zone_level(&z.id);
    let mut zones: Vec<&ZoneDef> = w.zones.values().collect();
    zones.sort_by_key(|z| {
        let biome = w.zones.values().filter(|o| o.biome == z.biome);
        let first = biome.map(level).min();
        (first, z.biome.id(), !z.start, level(z))
    });
    n.set(Domain::Zone, zones.into_iter().map(named).collect());
    n.set(
        Domain::Shrine,
        w.zones
            .values()
            .filter(|z| z.shrine().is_some())
            .map(named)
            .collect(),
    );
    for z in w.zones.values() {
        let all = zone_places(z).into_iter().map(|p| p.name).collect();
        n.set_entries(&z.id, all);
    }
    let bosses = catalog().kinds.iter().filter(|d| d.is_boss());
    n.set(
        Domain::Boss,
        bosses
            .map(|d| {
                let at = places::arena(&w, d.id).map_or("", |(z, _)| z.name.as_str());
                Named::new(&d.key, &d.name).noted(at)
            })
            .collect(),
    );
    n.set(
        Domain::Trial,
        TrialKind::ALL
            .iter()
            .map(|k| Named::new(k.key(), k.name()))
            .collect(),
    );
    n.set(
        Domain::Modifier,
        FEATURED_MODS
            .iter()
            .map(|m| Named::new(modifier_id(m.name()), m.name()))
            .collect(),
    );
}

/// `Thick Hide` -> `thick_hide`.
fn modifier_id(name: &str) -> String {
    name.to_ascii_lowercase().replace(' ', "_")
}

fn title_case(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
}

fn zone_places(z: &ZoneDef) -> Vec<Place> {
    let people = crate::logic::quests::quests();
    places::places(z, &world_def(), |id| {
        people
            .npc(id)
            .map_or_else(|| id.to_owned(), |n| n.name.clone())
    })
}

/// Clears what would hold up a jump (menus, dialogue, windows; a fallen player gets up, a trial's
/// lantern is set down), then runs `f` on the session.
fn go(g: &mut Game, f: impl FnOnce(&mut Game, &mut Session) -> Out) -> Out {
    g.close_menu();
    g.close_pause();
    if g.dressing_is_open() {
        g.close_dressing(false);
    }
    let Some(mut s) = g.session.take() else {
        return Err("needs a running game".into());
    };
    s.zone.close_overlay();
    if s.quests.dialogue_open() {
        g.quests_close_dialogue(&mut s);
    }
    s.social.close_wheel_now();
    s.social.close_chat_now();
    s.coop.close_for_travel();
    s.combat.hud.set_status("", None);
    s.trials.close_results();
    s.lodging.close_window();
    get_up(&mut s);
    if s.trials.carrying(s.my_id) {
        g.trials_request(&mut s, crate::logic::trials::Act::Drop, 0);
    }
    let out = f(g, &mut s);
    g.session = Some(s);
    out
}

/// A downed or dead player stands up where they are (and isn't sent to the checkpoint).
fn get_up(s: &mut Session) {
    let fallen = !s.combat.vitals.is_alive() || !s.player.bind().alive();
    if !fallen {
        return;
    }
    s.combat.vitals.life = crate::logic::coop::Life::Alive;
    {
        let mut p = s.player.bind_mut();
        let hp = p.max_hp;
        p.revive_in_place(hp);
    }
    s.zone.was_alive = true;
    s.send(ClientMsg::Event(GameEvent::PlayerRespawned));
}

/// Moves the player within the zone.
fn put(s: &mut Session, feet: V2) {
    s.player.bind_mut().teleport(feet);
    s.combat.camera.bind_mut().snap(feet);
    s.combat.fx.bind_mut().sparkle(feet);
}

fn tp(g: &mut Game, a: &Args) -> Out {
    let zone = a.need("zone").to_owned();
    let entry = a.str("entry").unwrap_or("spawn").to_owned();
    go(g, |g, s| travel_to(g, s, &zone, &entry))
}

fn travel_to(g: &mut Game, s: &mut Session, zone: &str, entry: &str) -> Out {
    let w = world_def();
    let z = w
        .zone(zone)
        .ok_or_else(|| format!("there is no zone `{zone}`"))?;
    let place = zone_places(z)
        .into_iter()
        .find(|p| p.name.id == entry)
        .ok_or_else(|| format!("{zone} has no `{entry}`"))?;
    let what = format!("{} ({})", z.name, place.name.label);
    if s.zone.zone_id == zone {
        put(s, place.feet);
        return say(format!("moved to {what}"));
    }
    g.start_travel(s, zone, Arrival::Pos(place.feet));
    say(format!("travelling to {what}"))
}

fn goto(g: &mut Game, a: &Args) -> Out {
    let want = V2::new(a.num("x").unwrap_or(0.0), a.num("y").unwrap_or(0.0));
    go(g, |_, s| {
        let size = s.zone.zone().pixel_size();
        if want.x >= size.x || want.y >= size.y {
            return Err(format!(
                "goto: {} is {:.0} x {:.0}: expected a position inside it",
                s.zone.zone_id, size.x, size.y
            ));
        }
        let at = places::settle(s.zone.zone(), want);
        put(s, at);
        say(format!("moved to {:.0} {:.0}", at.x, at.y))
    })
}

fn boss(g: &mut Game, a: &Args) -> Out {
    let key = a.need("boss").to_owned();
    let kind = crate::logic::enemy_ai::kind_id(&key).unwrap_or(0);
    let w = world_def();
    let Some((z, home)) = places::arena(&w, kind) else {
        return Err(format!(
            "boss: {key} has no arena (`spawn {key}` puts it here)"
        ));
    };
    let gate = z
        .objects_of(|k| *k == ObjKind::Gate(GateTrigger::Boss))
        .next()
        .map(|o| o.feet());
    let feet = places::beside_boss(z, home, gate);
    go(g, |g, s| {
        if s.zone.zone_id == z.id {
            put(s, feet);
            super::world::wake_boss(s, kind);
        } else {
            g.dev.world.wake = Some((z.id.clone(), kind));
            g.start_travel(s, &z.id, Arrival::Pos(feet));
        }
        say(format!("{} waits in {}", catalog_name(kind), z.name))
    })
}

fn catalog_name(kind: u16) -> &'static str {
    &crate::logic::enemy_ai::enemy_def(kind).name
}

fn trial(g: &mut Game, a: &Args) -> Out {
    let week = trials::week_now();
    let (this_week, its_mod) = featured(week);
    let which = a.need("trial");
    let kind = if which == "featured" {
        this_week
    } else {
        TrialKind::ALL
            .into_iter()
            .find(|k| k.key() == which)
            .ok_or("trial: expected a trial")?
    };
    let default = if which == "featured" {
        "featured"
    } else {
        "none"
    };
    let mods = match a.str("modifier").unwrap_or(default) {
        "none" => 0,
        "featured" => its_mod.bit(),
        m => FEATURED_MODS
            .iter()
            .find(|x| modifier_id(x.name()) == m)
            .map_or(0, |x| x.bit()),
    };
    let rules = match a.str("rules") {
        Some("solo") => Some(1),
        Some("party") => Some(2),
        _ => None,
    };
    go(g, |g, s| {
        s.trials.dev_next_rules = rules;
        g.trials_open(s, kind.num(), mods);
        say(format!(
            "{} opened{}: `trial_begin` rings the bell",
            kind.name(),
            match rules {
                Some(1) => " with the rules for one player",
                Some(_) => " with the rules for two players",
                None => "",
            }
        ))
    })
}

fn sounding(g: &mut Game, a: &Args) -> Out {
    let fathom = a.int("fathom").unwrap_or(1) as u16;
    let week = trials::week_now();
    let (week, run) = match a.str("seed") {
        Some(t) => places::dive_seed(t, week).map_err(|e| format!("sounding: {e}"))?,
        // A new run each time: its fathoms start uncleared.
        None => (week, (crate::nodes::now_secs() * 10.0) as u64 as u16),
    };
    let r = places::dive(week, run, fathom);
    go(g, |g, s| {
        g.start_travel(s, &r.zone_id(), Arrival::Spawn);
        let mods: Vec<&str> = crate::logic::sounding::modifiers(r.mods)
            .iter()
            .map(|m| m.name())
            .collect();
        say(format!(
            "{} (seed {week}:{run}), modifiers: {}",
            r.name(),
            if mods.is_empty() {
                "none".to_owned()
            } else {
                mods.join(", ")
            }
        ))
    })
}

fn lodge(g: &mut Game, a: &Args) -> Out {
    let room = a.str("room").unwrap_or("home").to_owned();
    go(g, |g, s| {
        let Some(i) = SAMPLES.iter().position(|(n, _)| *n == room) else {
            let zone = Game::lodging_my_zone(s);
            if s.zone.zone_id == zone {
                return Err("lodge: you are home already".into());
            }
            g.start_travel(s, &zone, Arrival::Spawn);
            return say("going home");
        };
        // Shown the way a friend's room is: a layout "heard" from an owner who isn't there.
        let owner = crate::logic::lodging::Owner::Conn(SAMPLE_OWNER + i as u32);
        let layout = sample(g, SAMPLES[i]);
        s.lodging.heard.insert(owner, layout);
        let zone = owner.zone_id();
        g.start_travel(s, &zone, Arrival::Spawn);
        say(format!("the {room} sample room: look, nothing is saved"))
    })
}

/// A sample room as its owner would send it.
fn sample(g: &Game, (name, [wall, floor, mood, music]): (&str, [u8; 4])) -> LodgingLayout {
    let cat = crate::logic::lodging::catalog::catalog();
    let look = crate::logic::outfit::encode(&g.character.effective_appearance());
    let items = crate::nodes::game::lodging_test::plan(name)
        .into_iter()
        .filter_map(|(key, x, y, flip)| {
            Some(LodgingItem {
                id: cat.get(key)?.id,
                x,
                y,
                flags: u8::from(flip),
                shown: Vec::new(),
                text: if key == "mannequin" {
                    look.clone()
                } else {
                    String::new()
                },
            })
        })
        .collect();
    LodgingLayout {
        rev: 1,
        wall,
        floor,
        mood,
        music,
        items,
        ..Default::default()
    }
}

/// Goes to the next zone of the list, then queues itself behind that zone change.
fn tpall(g: &mut Game, _: &Args) -> Out {
    let w = world_def();
    let ids: Vec<&String> = w.zones.keys().collect();
    let next = g.dev.world.tour.take().unwrap_or(0);
    let mut out = Vec::new();
    if let Some(id) = next.checked_sub(1).and_then(|i| ids.get(i)) {
        let here = g.session.as_ref().map(|s| s.zone.zone_id.clone());
        if here.as_deref() != Some(id.as_str()) {
            return Err(format!(
                "tpall: zone {next}/{} {id} was not entered (in {})",
                ids.len(),
                here.unwrap_or_default()
            ));
        }
        out.push(format!("zone {next}/{} {id} ok", ids.len()));
    }
    let Some(id) = ids.get(next) else {
        out.push(format!("all {} zones entered", ids.len()));
        return Ok(out);
    };
    // (Leave the first zone before "entering" it if we stand in it.)
    let here = g.session.as_ref().is_some_and(|s| s.zone.zone_id == **id);
    go(g, |g, s| {
        if here {
            g.enter_zone(s, id, Arrival::Spawn, true);
        } else {
            g.start_travel(s, id, Arrival::Spawn);
        }
        Ok(Vec::new())
    })?;
    g.dev.world.tour = Some(next + 1);
    // The zone runs for a moment before it counts.
    g.dev.wait = Some(Wait::Secs(0.3));
    g.dev_submit_next("tpall");
    Ok(out)
}
