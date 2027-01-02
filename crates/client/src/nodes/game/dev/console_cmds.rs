//! The console's own commands: help, aliases, key binds, scripts.

use godot::classes::Os;
use godot::global::Key;
use godot::obj::Singleton;

use super::{Command, Out, Wait, commands, find, say};
use crate::logic::dev::names::Named;
use crate::logic::dev::registry::{opt, req};
use crate::logic::dev::{Args, Domain, Kind, Names, Section, Spec};
use crate::nodes::game::{Game, Session};

pub(super) const COMMANDS: &[Command] = &[
    Command::game(
        Spec::new("help", Section::Console, "Lists the commands, or explains one")
            .args(&[opt("command", Kind::Name(Domain::Command))])
            .harmless()
            .anywhere()
            .examples(&["help", "help tp"]),
        help,
    ),
    Command::game(
        Spec::new("echo", Section::Console, "Prints a line")
            .args(&[opt("text", Kind::Rest)])
            .harmless()
            .anywhere(),
        |_, a| say(a.need("text")),
    ),
    Command::game(
        Spec::new("clear", Section::Console, "Empties the console's log")
            .harmless()
            .anywhere(),
        |g, _| {
            g.dev.log.clear();
            g.dev.log_rev += 1;
            Ok(Vec::new())
        },
    ),
    Command::game(
        Spec::new("alias", Section::Console, "Names a line of commands; without one, lists or removes")
            .args(&[opt("name", Kind::Text), opt("line", Kind::Rest)])
            .harmless()
            .anywhere()
            .more("`alias <name>` alone removes it. What follows the alias goes to its last command.")
            .examples(&["alias arena \"god on; boss\"", "arena lantern_colossus"]),
        alias,
    ),
    Command::game(
        Spec::new("bind", Section::Console, "Runs a line of commands when a key is pressed in play")
            .args(&[opt("key", Kind::Text), opt("line", Kind::Rest)])
            .harmless()
            .anywhere()
            .more("Keys by Godot name (F5, KP 1, H). `bind <key>` alone removes it, `bind` lists them.")
            .examples(&["bind F5 \"snapshot save quick\""]),
        bind,
    ),
    Command::game(
        Spec::new("exec", Section::Console, "Runs the commands of a file (one per line, # comments)")
            .args(&[req("file", Kind::Rest)])
            .harmless()
            .anywhere()
            .more("A path, or a file in the game's user folder. Zone changes finish before the next command."),
        |g, a| {
            let n = g.dev_exec_file(a.need("file"))?;
            say(format!("{n} command(s) queued"))
        },
    ),
    Command::game(
        Spec::new("wait", Section::Console, "In a script: waits this many seconds of game time")
            .args(&[req("seconds", Kind::Num(0.0, 600.0))])
            .harmless()
            .anywhere(),
        |g, a| {
            g.dev.wait = Some(Wait::Secs(a.num("seconds").unwrap_or(0.0)));
            Ok(Vec::new())
        },
    ),
    Command::session(
        Spec::new("waitfor", Section::Console, "In a script: waits until something is so")
            .args(&[
                req("what", Kind::Word(&["clear", "boss", "noboss", "mini", "nomini", "event", "noevent", "alive", "welcome", "friend", "bots", "reach", "go", "cache", "share"])),
                opt("seconds", Kind::Num(0.0, 600.0)),
            ])
            .harmless()
            .more("clear: no enemy stands; boss / noboss: a boss fight runs / doesn't; mini / nomini: the same of a mini-boss near you; event / noevent: a world event runs here / doesn't; alive: you do; welcome: the server answered; friend: another player is in your zone; bots: every local bot is in your zone; reach: the reach check is done; go: the file named by `--go=FILE` is there; cache: a treasure chart's cache lies open here; share: you have taken one here. Gives up after 30 s unless told otherwise."),
        waitfor,
    ),
];

pub(super) fn names(g: &Game, n: &mut Names) {
    n.set(
        Domain::Command,
        commands()
            .map(|c| Named::new(c.spec.name, "").grouped(c.spec.section.name()))
            .collect(),
    );
    n.set(
        Domain::Alias,
        g.dev
            .store
            .aliases
            .iter()
            .map(|(k, v)| Named::new(k, v))
            .collect(),
    );
}

fn help(_: &mut Game, a: &Args) -> Out {
    if let Some(c) = a.str("command").and_then(find) {
        return Ok(c.spec.help());
    }
    let mut out = Vec::new();
    for sec in Section::ALL {
        let list: Vec<&str> = commands()
            .filter(|c| c.spec.section == sec)
            .map(|c| c.spec.name)
            .collect();
        if !list.is_empty() {
            out.push(format!("{}: {}", sec.name(), list.join(" ")));
        }
    }
    out.push("`help <command>` explains one. Tab completes, Up / Down recall.".into());
    Ok(out)
}

fn alias(g: &mut Game, a: &Args) -> Out {
    let Some(name) = a.str("name").map(str::to_owned) else {
        if g.dev.store.aliases.is_empty() {
            return say("no aliases yet: alias <name> \"command; command\"");
        }
        let list = g.dev.store.aliases.iter();
        return Ok(list.map(|(k, v)| format!("{k} = {v}")).collect());
    };
    let out = match a.str("line") {
        Some(_) if find(&name).is_some() => {
            return Err(format!("alias: `{name}` is a command: pick another name"));
        }
        Some(line) => {
            g.dev.store.aliases.insert(name.clone(), line.to_owned());
            format!("{name} = {line}")
        }
        None if g.dev.store.aliases.remove(&name).is_some() => format!("{name} removed"),
        None => return Err(format!("alias: there is no `{name}`")),
    };
    g.dev.save_store();
    g.dev.forget_names();
    say(out)
}

fn bind(g: &mut Game, a: &Args) -> Out {
    let Some(key) = a.str("key") else {
        if g.dev.store.binds.is_empty() {
            return say("no key runs a command yet: bind <key> \"command\"");
        }
        let list = g.dev.store.binds.iter();
        return Ok(list.map(|(k, v)| format!("{k} = {v}")).collect());
    };
    let code = Os::singleton().find_keycode_from_string(key);
    if code == Key::NONE {
        return Err(format!(
            "bind: `{key}` is not a key: expected a name like F5, H or KP 1"
        ));
    }
    let key = Os::singleton().get_keycode_string(code).to_string();
    let out = match a.str("line") {
        Some(line) => {
            g.dev.store.binds.insert(key.clone(), line.to_owned());
            format!("{key} = {line}")
        }
        None if g.dev.store.binds.remove(&key).is_some() => format!("{key} removed"),
        None => return Err(format!("bind: `{key}` runs nothing")),
    };
    g.dev.save_store();
    say(out)
}

fn waitfor(g: &mut Game, _: &mut Session, a: &Args) -> Out {
    let what = a.need("what").to_owned();
    let check: fn(&Game, &Session) -> bool = match what.as_str() {
        "clear" => |_, s| !s.enemies.values().any(|e| e.bind().stands()),
        "boss" => |_, s| s.enc.boss_active,
        "noboss" => |_, s| !s.enc.boss_active,
        "mini" => |_, s| s.enc.mini_seen.is_some(),
        "nomini" => |_, s| s.enc.mini_seen.is_none(),
        "friend" => |_, s| s.remotes.values().any(|r| r.bind().has_state()),
        "bots" => |g, s| g.dev.net.bots_here(s),
        "go" => |g, _| {
            let file = g.opts.go.as_deref();
            file.is_some_and(|f| std::path::Path::new(f).exists())
        },
        "cache" => |_, s| s.charts.lies_open(),
        "share" => |_, s| s.charts.is_shared(),
        "reach" => |g, _| !g.dev.debug.view.checking_reach(),
        "event" => |_, s| s.coop.wev.zone_runs_it(),
        "noevent" => |_, s| !s.coop.wev.running_here(),
        "welcome" => |_, s| s.net.is_none() || s.my_id.is_some(),
        _ => |_, s| s.combat.vitals.is_alive() && s.player.bind().alive(),
    };
    g.dev.wait = Some(Wait::Until {
        what,
        check,
        left: a.num("seconds").unwrap_or(30.0),
    });
    Ok(Vec::new())
}
