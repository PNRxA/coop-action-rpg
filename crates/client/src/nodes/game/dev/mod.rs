//! Developer tools in the game: the command table, running commands, the queue behind scripts,
//! and lines from other players' consoles. The dev menu and the console (`ui.rs`) only submit
//! command lines here. The engine-free part is `logic/dev/`; docs: docs/DEVTOOLS.md.
//!
//! **Adding a command:** one [`Command`] in a file's `COMMANDS` (its [`Spec`] and the function
//! that runs it); a row for the menu in `logic/dev/menu_<tab>.rs`; then regenerate the list in
//! docs/DEVTOOLS.md (see [`tests::the_docs_list_every_command`]).

mod character;
mod companion;
mod console_cmds;
mod debug;
mod debug_view;
mod items;
mod network;
mod quests;
mod save;
mod travel;
mod ui;
mod world;

use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::rc::Rc;

use coop_protocol::{ClientMsg, GameEvent, PlayerId};
use godot::prelude::*;

pub(super) use world::is_dev_enemy;

use super::{Game, Session};
use crate::logic::dev::menu::View;
use crate::logic::dev::parse::{self, MAX_NET_LINE};
use crate::logic::dev::store::ConsoleStore;
use crate::logic::dev::{Args, Cheats, Names, Scope, Spec};

/// What a command says: lines for the console, or an error that says what was expected.
pub(super) type Out = Result<Vec<String>, String>;

/// One line of output.
pub(super) fn say(s: impl Into<String>) -> Out {
    Ok(vec![s.into()])
}

pub(super) enum Run {
    /// Works on the game as a whole (`Game::session` is in place, or `None` on the title screen).
    Game(fn(&mut Game, &Args) -> Out),
    /// Works on the running session.
    Session(fn(&mut Game, &mut Session, &Args) -> Out),
}

pub(super) struct Command {
    pub spec: Spec,
    pub run: Run,
    /// For a line sent to other clients ([`Scope::Authority`] / [`Scope::Zone`]): writes what
    /// they can't know (where we stand, our cursor) into it. `None`: the line as typed.
    pub forward: Option<fn(&Session, &Args) -> String>,
}

impl Command {
    pub const fn game(spec: Spec, f: fn(&mut Game, &Args) -> Out) -> Self {
        Self {
            spec,
            run: Run::Game(f),
            forward: None,
        }
    }
    pub const fn session(spec: Spec, f: fn(&mut Game, &mut Session, &Args) -> Out) -> Self {
        Self {
            spec,
            run: Run::Session(f),
            forward: None,
        }
    }
    pub const fn forward(mut self, f: fn(&Session, &Args) -> String) -> Self {
        self.forward = Some(f);
        self
    }
}

/// Every command, in the order `help` and the docs list them.
pub(super) fn commands() -> impl Iterator<Item = &'static Command> {
    [
        travel::COMMANDS,
        character::COMMANDS,
        companion::COMMANDS,
        items::COMMANDS,
        world::COMMANDS,
        quests::COMMANDS,
        debug::COMMANDS,
        save::COMMANDS,
        network::COMMANDS,
        console_cmds::COMMANDS,
    ]
    .into_iter()
    .flatten()
}

pub(super) fn specs() -> Vec<Spec> {
    commands().map(|c| c.spec).collect()
}

fn find(name: &str) -> Option<&'static Command> {
    commands().find(|c| c.spec.is(name))
}

/// Who asked for a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Origin {
    Console,
    Menu,
    /// `exec`, `--exec=`, `--console=`: waits for a session instead of refusing.
    Script,
    /// A key bound with `bind`.
    Bind,
    /// Another player's console.
    Net(PlayerId),
}

struct Job {
    line: String,
    origin: Origin,
    /// Aliases are already replaced ([`expand_front`]).
    expanded: bool,
}

impl Job {
    fn typed(line: String, origin: Origin) -> Self {
        Self {
            line,
            origin,
            expanded: false,
        }
    }
}

/// A line of another player's console. It doesn't wait for our own scripts, and only counts in
/// the zone it was sent in.
struct NetJob {
    line: String,
    from: PlayerId,
    zone: String,
}

/// Replaces the aliases of the command that is next. Only then: the commands before it in the
/// same script may have defined them.
fn expand_front(queue: &mut VecDeque<Job>, aliases: &BTreeMap<String, String>) {
    while queue.front().is_some_and(|j| !j.expanded) {
        let Some(job) = queue.pop_front() else {
            return;
        };
        for line in parse::expand(&job.line, aliases).into_iter().rev() {
            queue.push_front(Job {
                line,
                origin: job.origin,
                expanded: true,
            });
        }
    }
}

/// What a script waits for (`wait`, `waitfor`).
pub(super) enum Wait {
    /// Seconds of game time.
    Secs(f32),
    /// Until the check passes, or an error after this many seconds.
    Until {
        what: String,
        check: fn(&Game, &Session) -> bool,
        left: f32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Tone {
    Input,
    Output,
    Error,
    /// The engine's own warnings and errors.
    Engine,
}

#[derive(Debug, Clone)]
pub(super) struct LogLine {
    pub tone: Tone,
    pub text: String,
}

/// Lines the console keeps for scrolling back.
const LOG_LINES: usize = 600;
/// Commands from other players waiting at once (more are dropped).
const NET_QUEUE: usize = 32;

/// The developer tools' state (`Game::dev`).
#[derive(Default)]
pub(super) struct DevState {
    pub cheats: Cheats,
    /// `--no-dev-tools`.
    pub forced_off: bool,
    /// The tools were on last tick.
    was_on: bool,
    queue: VecDeque<Job>,
    net_queue: VecDeque<NetJob>,
    pub wait: Option<Wait>,
    /// How long a script has waited for a session to start.
    starting: f32,
    pub log: Vec<LogLine>,
    /// Grows with every line logged (the console redraws on change).
    pub log_rev: u64,
    /// Lines logged so far (the console adds only the new ones).
    pub logged: u64,
    pub store: ConsoleStore,
    pub store_path: PathBuf,
    /// The save the automatic backup of this run was made of.
    backed_up: Option<PathBuf>,
    /// Physics frames to run while `cheats.paused` (`step`).
    pub steps: u32,
    names: RefCell<Option<Rc<Names>>>,
    pub ui: ui::DevUi,
    pub world: world::DevWorld,
    pub debug: debug::DevDebug,
    pub net: network::DevNet,
    pub save: save::DevSave,
}

impl DevState {
    pub fn print(&mut self, tone: Tone, text: impl Into<String>) {
        let text = text.into();
        let tag = match tone {
            Tone::Input => "> ",
            Tone::Error => "error: ",
            _ => "",
        };
        // (Engine lines come from the engine's log: printing them again would loop.)
        if tone != Tone::Engine {
            for l in text.lines() {
                godot_print!("[dev] {tag}{l}");
            }
        }
        self.logged += text.lines().count() as u64;
        self.log.extend(text.lines().map(|l| LogLine {
            tone,
            text: l.to_owned(),
        }));
        let cut = self.log.len().saturating_sub(LOG_LINES);
        self.log.drain(..cut);
        self.log_rev += 1;
    }

    pub fn save_store(&self) {
        if !self.store_path.as_os_str().is_empty()
            && let Err(e) =
                crate::logic::savefile::write_atomic(&self.store_path, &self.store.to_json())
        {
            godot_warn!("[dev] could not save the console's settings: {e}");
        }
    }

    /// Names changed (a snapshot made, a zone built): collect them again when next needed.
    pub fn forget_names(&self) {
        *self.names.borrow_mut() = None;
    }
}

impl Game {
    /// Settings -> Developer tools, unless `--no-dev-tools`.
    pub(super) fn dev_enabled(&self) -> bool {
        !self.dev.forced_off && crate::nodes::prefs::dev_tools()
    }

    /// At start-up: what the console remembers, launch scripts, the key listener.
    pub(super) fn dev_install(&mut self, user_dir: PathBuf) {
        self.dev.forced_off = self.opts.no_dev_tools;
        self.dev.store_path = user_dir.join("dev_console.json");
        self.dev.store = std::fs::read_to_string(&self.dev.store_path)
            .map(|t| ConsoleStore::from_json(&t))
            .unwrap_or_default();
        self.dev_ui_install();
        self.dev_debug_install();
        if let Some(line) = self.opts.console.clone() {
            self.dev_submit(&line, Origin::Script);
        }
        if let Some(file) = self.opts.exec.clone()
            && let Err(e) = self.dev_exec_file(&file)
        {
            self.dev.print(Tone::Error, e);
        }
    }

    /// Queues the commands of a line; they run from the next tick on, in order.
    pub(super) fn dev_submit(&mut self, text: &str, origin: Origin) {
        for cmd in parse::split_commands(text) {
            self.dev.queue.push_back(Job::typed(cmd, origin));
        }
    }

    /// Puts commands in front of what is queued (a script inside a script).
    pub(super) fn dev_submit_next(&mut self, text: &str) {
        for cmd in parse::split_commands(text).into_iter().rev() {
            self.dev.queue.push_front(Job::typed(cmd, Origin::Script));
        }
    }

    /// Runs a script file: an absolute path, or a file in the user folder.
    pub(super) fn dev_exec_file(&mut self, file: &str) -> Result<usize, String> {
        let mut path = PathBuf::from(file);
        if !path.is_absolute() && !path.exists() {
            path = self
                .dev
                .store_path
                .parent()
                .map(|d| d.join(file))
                .unwrap_or(path);
        }
        let text = std::fs::read_to_string(&path)
            .map_err(|e| format!("exec: can't read {}: {e}", path.display()))?;
        let n = parse::split_commands(&text).len();
        self.dev_submit_next(&text);
        Ok(n)
    }

    /// Everything commands can name right now.
    pub(super) fn dev_names(&self) -> Rc<Names> {
        if let Some(n) = &*self.dev.names.borrow() {
            return n.clone();
        }
        let mut n = Names::default();
        travel::names(self, &mut n);
        character::names(self, &mut n);
        items::names(self, &mut n);
        world::names(self, &mut n);
        quests::names(self, &mut n);
        debug::names(self, &mut n);
        save::names(self, &mut n);
        console_cmds::names(self, &mut n);
        let n = Rc::new(n);
        *self.dev.names.borrow_mut() = Some(n.clone());
        n
    }

    /// What the dev menu shows of the running game.
    pub(super) fn dev_view(&self) -> View {
        let mut v = View {
            cheats: self.dev.cheats.clone(),
            playing: self.session.is_some(),
            combat_level: self.character.combat_level(),
            coins: self.character.coins,
            ..Default::default()
        };
        if let Some(s) = &self.session {
            v.online = s.net.is_some();
            v.zone = s.zone.zone_id.clone();
        }
        character::view(self, &mut v);
        companion::view(self, &mut v);
        world::view(self, &mut v);
        quests::view(self, &mut v);
        debug::view(self, &mut v);
        network::view(self, &mut v);
        v
    }

    /// Every frame, before the session's tick (also while paused and on the title screen).
    pub(super) fn dev_tick(&mut self, dt: f32) {
        if self.dev.forced_off {
            return;
        }
        let on = self.dev_enabled();
        if std::mem::replace(&mut self.dev.was_on, on) && !on {
            self.dev_switched_off();
        }
        self.dev_restart_tick();
        self.dev_ui_tick(dt);
        self.dev_debug_tick(dt);
        self.dev_net_tick(dt);
        self.dev_net_lines();
        // A script can't hold up the frame: a bounded number of commands per tick.
        for _ in 0..50 {
            expand_front(&mut self.dev.queue, &self.dev.store.aliases);
            if !self.dev_ready(dt) {
                break;
            }
            let Some(job) = self.dev.queue.pop_front() else {
                break;
            };
            self.dev_run(&job.line, job.origin);
        }
    }

    /// The tools were switched off while playing: whatever they hold ends, because nothing could
    /// end it any more.
    fn dev_switched_off(&mut self) {
        self.dev_close();
        self.dev.queue.clear();
        self.dev.net_queue.clear();
        self.dev.wait = None;
        self.dev.steps = 0;
        self.dev_world_off();
        self.dev_net_off();
        self.dev.cheats = Cheats::default();
        let mut s = self.session.take();
        self.dev_debug_off(s.as_mut());
        if let Some(s) = &mut s {
            // (Out of the wall, if they flew.)
            self.dev_fly_tick(s);
        }
        self.session = s;
        godot_print!("[dev] switched off: cheats and views are off too");
    }

    /// Runs what other players' consoles sent, as soon as we are in the zone.
    fn dev_net_lines(&mut self) {
        if self.dev.net_queue.is_empty() || self.dev.save.restart.is_some() {
            return;
        }
        for _ in 0..NET_QUEUE {
            let Some(s) = &self.session else {
                return;
            };
            if s.zone.fade_active()
                || s.zone.awaiting_welcome
                || self.rpg.quit_requested
                || s.my_id.is_none()
            {
                return;
            }
            let here = s.zone.zone_id.clone();
            let Some(job) = self.dev.net_queue.pop_front() else {
                return;
            };
            if job.zone == here {
                self.dev_run(&job.line, Origin::Net(job.from));
            }
        }
    }

    /// May the next queued command run (nothing waited for, no zone change under way)?
    fn dev_ready(&mut self, dt: f32) -> bool {
        if (self.dev.queue.is_empty() && self.dev.wait.is_none()) || self.dev.debug.busy() {
            return false;
        }
        if self.dev.save.restart.is_some() {
            return false;
        }
        let busy = self.session.as_ref().is_some_and(|s| {
            s.zone.fade_active()
                || s.zone.awaiting_welcome
                // The session ends this tick (`reconnect`, `serve`): the rest is for the next.
                || self.rpg.quit_requested
                || (s.net.is_some() && s.my_id.is_none())
        });
        if busy {
            // A paused solo game would never finish the zone change.
            if self.menu_is_open() {
                self.close_menu();
                self.close_pause();
            }
            return false;
        }
        match self.dev.wait.take() {
            None => {}
            Some(Wait::Secs(t)) => {
                if t > 0.0 {
                    self.dev.wait = Some(Wait::Secs(t - dt));
                    return false;
                }
            }
            Some(Wait::Until { what, check, left }) => {
                let met = self.session.as_ref().is_some_and(|s| check(self, s));
                if met {
                    self.dev.print(Tone::Output, format!("{what}: yes"));
                } else if left <= 0.0 {
                    self.dev
                        .print(Tone::Error, format!("waitfor {what}: gave up"));
                } else {
                    self.dev.wait = Some(Wait::Until {
                        what,
                        check,
                        left: left - dt,
                    });
                    return false;
                }
            }
        }
        // Launch scripts start before the session does.
        let needs = self.dev.queue.front().is_some_and(|j| {
            j.origin == Origin::Script
                && self.session.is_none()
                && parse::words(&j.line)
                    .first()
                    .and_then(|w| find(&w.text))
                    .is_some_and(|c| c.spec.session)
        });
        if needs && self.dev.starting < 30.0 {
            self.dev.starting += dt;
            return false;
        }
        self.dev.starting = 0.0;
        true
    }

    fn dev_run(&mut self, line: &str, origin: Origin) {
        if !matches!(origin, Origin::Net(_)) {
            self.dev.print(Tone::Input, line);
        }
        match self.dev_try(line, origin) {
            Ok(lines) => {
                for l in lines {
                    self.dev.print(Tone::Output, l);
                }
            }
            Err(e) => self.dev.print(Tone::Error, e),
        }
    }

    fn dev_try(&mut self, line: &str, origin: Origin) -> Out {
        if !self.dev_enabled() {
            return Err("developer tools are off (Settings -> Gameplay -> Developer tools)".into());
        }
        let words = parse::words(line);
        let Some(first) = words.first() else {
            return Ok(Vec::new());
        };
        let name = first.text.as_str();
        let Some(cmd) = find(name) else {
            let c = crate::logic::dev::complete::complete(name, &specs(), &Names::default(), &[]);
            let near: Vec<String> = c.options.into_iter().take(5).map(|o| o.id).collect();
            return Err(if near.is_empty() {
                format!("unknown command `{name}`: type `help` for the list")
            } else {
                format!(
                    "unknown command `{name}`: did you mean {}?",
                    near.join(", ")
                )
            });
        };
        let spec = &cmd.spec;
        if self.fe.in_use && spec.name != "quit" {
            return Err(format!(
                "{}: first answer the question on the screen",
                spec.name
            ));
        }
        if spec.session && self.session.is_none() {
            return Err(format!(
                "{}: needs a running game (start one: `play`)",
                spec.name
            ));
        }
        let names = self.dev_names();
        let args = parse::check(spec, line, &names)?;
        let from_net = matches!(origin, Origin::Net(_));
        if let Some(s) = &self.session {
            let others = !s.remotes.is_empty();
            match spec.scope {
                Scope::Alone if others => {
                    return Err(format!(
                        "{}: only while nobody else is in your zone (it would put you out of step)",
                        spec.name
                    ));
                }
                Scope::Authority if !s.is_authority() => {
                    if from_net {
                        return Ok(Vec::new());
                    }
                    let who = s.authority.map_or_else(|| "?".into(), |a| s.remote_name(a));
                    Self::dev_send(s, cmd, line, &args);
                    return say(format!("sent to {who}, who runs this zone's enemies"));
                }
                Scope::Zone if !from_net && others => Self::dev_send(s, cmd, line, &args),
                _ => {}
            }
        }
        if spec.cheat && !from_net {
            self.dev_backup_once()?;
        }
        match cmd.run {
            Run::Game(f) => f(self, &args),
            Run::Session(f) => {
                let Some(mut s) = self.session.take() else {
                    return Err(format!("{}: needs a running game", spec.name));
                };
                let out = f(self, &mut s, &args);
                self.session = Some(s);
                out
            }
        }
    }

    fn dev_send(s: &Session, cmd: &Command, line: &str, args: &Args) {
        let line = cmd.forward.map_or_else(|| line.to_owned(), |f| f(s, args));
        s.send(ClientMsg::Event(GameEvent::Dev { line }));
    }

    /// A line from another player's console (`GameEvent::Dev`). Only commands about the zone's
    /// enemies and events are accepted: nothing a friend sends touches our character or save.
    pub(super) fn dev_on_net(&mut self, s: &Session, from: PlayerId, line: &str) {
        let ok = line.len() <= MAX_NET_LINE
            && self.dev.net_queue.len() < NET_QUEUE
            && parse::split_commands(line).len() == 1
            && parse::words(line)
                .first()
                .and_then(|w| find(&w.text))
                .is_some_and(|c| c.spec.scope.from_network());
        if !ok || !self.dev_enabled() {
            godot_print!("[dev] ignored a line from #{}", from.0);
            return;
        }
        let who = s.remote_name(from);
        self.dev.print(Tone::Output, format!("{who}: {line}"));
        self.dev.net_queue.push_back(NetJob {
            line: line.to_owned(),
            from,
            zone: s.zone.zone_id.clone(),
        });
    }

    /// The first cheat on a character makes a backup of its save; without one, no cheat.
    fn dev_backup_once(&mut self) -> Result<(), String> {
        if self.dev.backed_up.as_ref() == Some(&self.save_path)
            || self.save_path.as_os_str().is_empty()
        {
            return Ok(());
        }
        self.dev_backup_now()
    }

    /// Backs the save up as it is now, whatever was kept before (something is about to replace
    /// it).
    fn dev_backup_now(&mut self) -> Result<(), String> {
        let name = self
            .dev_backup()
            .map_err(|e| format!("nothing done, your save could not be backed up: {e}"))?;
        self.dev.backed_up = Some(self.save_path.clone());
        self.dev.print(
            Tone::Output,
            format!("your save is backed up: `snapshot load {name}` brings it back"),
        );
        Ok(())
    }

    /// The world stands still for the developer tools (`pause`, the dev menu when solo).
    pub(super) fn dev_paused(&self) -> bool {
        let Some(s) = &self.session else {
            return false;
        };
        if s.zone.fade_active() || s.zone.awaiting_welcome {
            return false;
        }
        (self.dev.cheats.paused && self.dev.steps == 0) || (s.net.is_none() && self.dev_menu_open())
    }

    /// Inside the session's tick, after the player and the zone moved.
    pub(super) fn dev_session_tick(&mut self, s: &mut Session, dt: f32) {
        self.dev.steps = self.dev.steps.saturating_sub(1);
        self.dev_world_tick(s, dt);
        self.dev_character_tick(s, dt);
    }

    /// Someone entered our zone.
    pub(super) fn dev_on_player_joined(&mut self, s: &mut Session) {
        self.dev_world_joined(s);
    }

    /// The session ended: what belonged to it goes.
    pub(super) fn dev_session_ended(&mut self) {
        self.dev_world_ended();
        self.dev_debug_ended();
        self.dev.cheats = Cheats::default();
        self.dev_net_ended();
        self.dev.net_queue.clear();
        self.dev.steps = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::dev::{docs, registry};

    #[test]
    fn the_command_table_is_sound() {
        assert_eq!(registry::lint(&specs()), Vec::<String>::new());
    }

    #[test]
    fn a_script_can_use_the_alias_it_defines() {
        let lines = |q: &VecDeque<Job>| q.iter().map(|j| j.line.clone()).collect::<Vec<_>>();
        let mut q: VecDeque<Job> = ["alias two \"echo a; echo b\"", "two c", "echo d"]
            .map(|l| Job::typed(l.into(), Origin::Script))
            .into();
        let mut aliases = BTreeMap::new();
        expand_front(&mut q, &aliases);
        assert_eq!(q.len(), 3, "the alias is not known yet: {:?}", lines(&q));
        q.pop_front();
        aliases.insert("two".to_owned(), "echo a; echo b".to_owned());
        expand_front(&mut q, &aliases);
        assert_eq!(lines(&q), ["echo a", "echo b c", "echo d"]);
        // What was replaced stays as it is; an alias for nothing just goes.
        aliases.insert("echo".to_owned(), String::new());
        expand_front(&mut q, &aliases);
        assert_eq!(lines(&q), ["echo a", "echo b c", "echo d"]);
        q.drain(..2);
        expand_front(&mut q, &aliases);
        assert!(q.is_empty());
    }

    #[test]
    fn commands_from_the_network_never_touch_a_character() {
        for c in commands().filter(|c| c.spec.scope.from_network()) {
            assert_eq!(
                c.spec.section,
                crate::logic::dev::Section::World,
                "{}: only world commands may be run by other clients",
                c.spec.name
            );
        }
    }

    /// Everything commands can name, without a game: the real lists where they come from data
    /// alone, a made-up name for the others.
    fn sample_names() -> Names {
        use crate::logic::dev::Domain as D;
        use crate::logic::dev::names::Named;
        let mut n = Names::default();
        for d in [
            D::Zone,
            D::Shrine,
            D::Enemy,
            D::Boss,
            D::Event,
            D::Trial,
            D::Modifier,
            D::Snapshot,
            D::View,
            D::Command,
            D::Alias,
        ] {
            n.set(d, vec![Named::new("sample", "Sample").grouped("Group")]);
        }
        n.set_entries("sample", vec![Named::new("spawn", "Start")]);
        crate::logic::dev::content::fill(&mut n);
        n
    }

    /// The menu can only do what the console can: each row's line, whatever is picked in it,
    /// is a command with arguments that pass.
    #[test]
    fn every_menu_row_is_a_command_that_parses() {
        use crate::logic::dev::menu::{Control, TABS, rows};
        let names = sample_names();
        let mut full = View {
            playing: true,
            online: true,
            zone: "sample".into(),
            combat_level: 26,
            boss_phases: 3,
            bots: 1,
            ..Default::default()
        };
        for q in crate::logic::quests::quests().quests.values() {
            full.quest_steps.insert(q.id.clone(), q.steps.len());
        }
        let specs = specs();
        let mut bad = Vec::new();
        for view in [View::default(), full] {
            for tab in TABS {
                let mut keys = std::collections::BTreeSet::new();
                for row in rows(tab, &names, &view) {
                    if row.control == Control::Heading {
                        continue;
                    }
                    if !keys.insert(row.key.clone()) {
                        bad.push(format!("{tab:?}: two rows have the key `{}`", row.key));
                    }
                    let mut lines = vec![row.command()];
                    match &row.control {
                        Control::Number { min, max, .. } => {
                            for at in [min, max] {
                                let mut r = row.clone();
                                if let Control::Number { value, .. } = &mut r.control {
                                    *value = *at;
                                }
                                lines.push(r.command());
                                r.adjust(if at == min { 1 } else { -1 });
                                lines.push(r.command());
                            }
                        }
                        Control::Choice { options, .. } => {
                            for i in 0..options.len() {
                                let mut r = row.clone();
                                if let Control::Choice { at, .. } = &mut r.control {
                                    *at = i;
                                }
                                lines.push(r.command());
                            }
                        }
                        _ => {}
                    }
                    for line in lines {
                        for cmd in parse::split_commands(&line) {
                            let name = parse::words(&cmd)
                                .first()
                                .map(|w| w.text.clone())
                                .unwrap_or_default();
                            match specs.iter().find(|s| s.is(&name)) {
                                None => bad.push(format!("{tab:?}: `{cmd}`: no such command")),
                                Some(s) => {
                                    if let Err(e) = parse::check(s, &cmd, &names) {
                                        bad.push(format!("{tab:?}: `{cmd}`: {e}"));
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{}", bad[..bad.len().min(20)].join("\n"));
    }

    /// docs/DEVTOOLS.md lists the table; `DEVTOOLS_WRITE=1 cargo test -p coop-client --lib
    /// the_docs_list_every_command` rewrites it.
    #[test]
    fn the_docs_list_every_command() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/DEVTOOLS.md");
        let text = std::fs::read_to_string(path).unwrap();
        let want = docs::replace(&text, &specs()).expect("docs/DEVTOOLS.md lost its markers");
        if std::env::var_os("DEVTOOLS_WRITE").is_some() {
            std::fs::write(path, want).unwrap();
            return;
        }
        assert!(
            text == want,
            "docs/DEVTOOLS.md is out of date: run it again with DEVTOOLS_WRITE=1"
        );
    }
}
