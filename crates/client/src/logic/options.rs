//! Launch options from Godot user command-line args (everything after `--`).
//!
//! ```text
//! godot --path godot -- --connect=ws://127.0.0.1:7777 --world=test --name=Ada --bot
//! godot --path godot -- --solo
//! godot --path godot -- --solo --bot --fight
//! godot --path godot -- --customise
//! godot --path godot -- --solo --rpg-selftest --shots=/tmp/shots
//! ```

#[derive(Debug, Clone, PartialEq, Default)]
pub struct LaunchOptions {
    /// Connect immediately to this server URL (skips the menu).
    pub connect: Option<String>,
    pub world: Option<String>,
    /// Host our world online at once (docs/HOST_ONLINE.md).
    pub host_online: bool,
    /// Testing: with `--host-online`: who may use the developer tools there (`off`, `host`, `everyone`),
    /// as if chosen on the page before.
    pub host_dev: Option<super::online::DevTools>,
    /// Join a friend's world at once: with this code, or with the one in this file as soon as it
    /// is there (tests: the code is never logged, so a second game reads it from the first).
    pub join_code: Option<String>,
    pub join_code_file: Option<String>,
    /// Testing: write the code of the world we host here whenever there is a new one.
    pub host_code_file: Option<String>,
    pub name: Option<String>,
    /// Start solo immediately (skips the menu).
    pub solo: bool,
    /// Drive the local player with a scripted input pattern (for headless smoke tests).
    pub bot: bool,
    /// With `--bot`: seek and fight enemies (and revive downed teammates) instead of wandering.
    pub fight: bool,
    /// Debug/testing: cap the character's max HP (e.g. to exercise downed/revive in tests).
    pub max_hp: Option<i32>,
    /// Testing: drop to 0 HP this many seconds into an online session (once, with others
    /// present), to exercise the downed/revive flow deterministically.
    pub down_after: Option<f32>,
    /// Open the character creator directly.
    pub customise: bool,
    /// Save-profile suffix, so several local instances don't share a save file.
    pub profile: Option<String>,
    /// Run the scripted RPG-layer self-test (see `nodes/game/selftest.rs`).
    pub rpg_selftest: bool,
    /// Directory to save self-test screenshots into (needs a non-headless renderer).
    pub shots: Option<String>,
    /// Testing: every enemy spawner of the zone spawns this kind (`data/enemies.json` key).
    pub enemies: Option<String>,
    /// Testing: multiply the damage of the local player's hits.
    pub hit_mul: Option<f32>,
    /// Testing: the local player takes no damage.
    pub invulnerable: bool,
    /// Testing: every (re)spawn is an elite.
    pub all_elite: bool,
    /// Testing: the first rare foe roll of every zone gives this kind (`--rare=cutpurse`), later ones
    /// are real; `off`: none ever. Without it bots (`--bot`) meet none, so their fights stay the same
    /// every time.
    pub rare: Option<String>,
    /// Testing: this mini-boss sleeps near the start of every zone we enter (`--mini=tollbar`).
    pub mini: Option<String>,
    /// Testing: this session's number in the elite rolls, instead of `--seed` or the clock's.
    /// 0: the same foes roll elite in every session.
    pub elite_seed: Option<u32>,
    /// Testing: the station screens show the stock and notices of this day (days since 1970).
    pub shop_day: Option<u32>,
    /// With `--fight --shots`: seconds between combat screenshots (default 0.45, up to 40 shots;
    /// with this set, up to 150).
    pub shot_every: Option<f32>,
    /// With `--bot --fight`: the bot also casts its abilities and Hearthmend.
    pub kit_bot: bool,
    /// Testing: learn every ability (and both movement unlocks) at session start.
    pub learn_all: bool,
    /// Testing: put these abilities (`abilities.json` ids) on the bar.
    pub bar: Vec<String>,
    /// Testing: wear these relics (`relics.json` ids; granted if missing).
    pub relics: Vec<String>,
    /// Testing: drop to 40% HP this many seconds into the session (to receive heals).
    pub hurt_self: Option<f32>,
    /// Testing: the kindle meter stays full.
    pub kindle_full: bool,
    /// Testing (windowed): open the Abilities tab a few seconds in, save a PNG of it here,
    /// close it again.
    pub menu_shot: Option<String>,
    /// Scripted front-end flow test: title -> new character -> solo -> pause -> settings
    /// (rebinding) -> return to title -> delete (see `nodes/game/frontend_selftest.rs`).
    pub frontend_test: bool,
    /// Co-op social test: emote + chat to another player, inspect them (`game/social.rs`).
    pub social_test: bool,
    /// Cosmetics test (`game/cosmetics_test.rs`): `coop-a` / `coop-b` (live look change and
    /// companion seen by the other client, group photo, wishlist), `codes` (outfit codes and
    /// saved outfits round trip), `migrate` (log an old save's upgraded look), `crowd=N`
    /// (N dressed puppets around you; draw calls and frame time).
    pub cosmetics_test: Option<String>,
    /// Draw characters one sprite per layer (the old renderer), for performance comparisons.
    pub layered_rig: bool,
    /// Testing: buy skill-tree nodes as soon as they can be afforded (and log their effect).
    pub skill_bot: bool,
    /// Testing: grant skill XP at session start (`id:xp,id:xp`).
    pub skill_xp: Vec<(String, u32)>,
    /// Testing: spend every tree's points in its default order at session start.
    pub skill_auto: bool,
    /// Testing (windowed): screenshots of the Skills screen, two trees, a level-up toast in
    /// play and the HUD, saved here (`game/skills_menu.rs`).
    pub skills_shot: Option<String>,
    /// Testing: the bot policy plays every professions check (mini-game) that's started.
    pub prof_bot: bool,
    /// Testing: a treasure chart at session start (`plain[:zone[:x:y[:places]]]`, or `scraps`).
    pub chart_give: Option<String>,
    /// Testing: a bot that goes where the chart in hand leads, digs and takes its share.
    pub chart_bot: bool,
    /// Testing: the professions self-test (`solo` or `coop`, see `nodes/game/prof_test.rs`).
    pub prof_test: Option<String>,
    /// With `--prof-test=coop`: cook a feast at the camp-fire once an ally is there.
    pub prof_feast: bool,
    /// Testing (windowed): professions screenshots saved here during `--prof-test`.
    pub prof_shots: Option<String>,
    /// Soak test: random input for this many seconds, then save and quit (`logic/monkey.rs`).
    pub monkey: Option<f32>,
    /// Seed of the monkey's presses.
    pub monkey_seed: u32,
    /// Testing: our own foe bodies beside the engine's (`nodes/game/foe_physics.rs`), in the zones whose
    /// id has one of these in it (none: in all).
    pub foe_physics: Option<Vec<String>>,
    /// Test hook: the bot stands still until this many players (itself included) are in its
    /// zone (a stage that needs a teammate present before the fight starts).
    pub wait_for_party: Option<usize>,
    /// Soak test (with `--monkey`): every this many seconds travel to the next zone of a
    /// fixed tour, and every other time put on a different outfit (leak hunting).
    pub soak_hop: Option<f32>,
    /// Testing: log how smoothly remote players move on screen every 5 s (`[interp]`).
    pub interp_log: bool,
    /// Testing: our own count takes every blow of ours for so many times what it does, so that foes go down by
    /// it which the zone knows to stand.
    pub overcount: Option<i32>,
    /// Testing: `.0` seconds into the session the game stands still for `.1` (its main thread is blocked, as
    /// when somebody drags the window).
    pub block_after: Option<(f32, f32)>,
    /// Testing: after `.0` seconds the fight bot stops fighting and walks to x = `.1` (px).
    pub walk_to: Option<(f32, f32)>,
    /// Developer tools: commands to run at start (`--console="god; tp hub"`), a script file
    /// (`--exec=FILE`), the tools off whatever the settings say (`--no-dev-tools`).
    pub console: Option<String>,
    pub exec: Option<String>,
    pub no_dev_tools: bool,
    /// Testing: wield this at session start: a class (`bow`, `arbalest`, `hammer`...) or an item
    /// id, optionally `:item level`.
    pub weapon: Option<(String, Option<u16>)>,
    /// Testing: wear these items (ids) from the start, made at this item level.
    pub wear: Option<(Vec<u16>, Option<u16>)>,
    /// Testing: the next try at any source of named gear brings a piece.
    pub named_luck: bool,
    /// Testing: no doorway and no fall leads out of the zone.
    pub stay: bool,
    /// Testing: always next to this player while they are in our zone (set down there if need be).
    pub beside: Option<String>,
    /// Testing: the file `waitfor go` waits for (a test's word that the script may go on).
    pub go: Option<String>,
    /// Testing: the solo world is this dark.
    pub dusk: Option<u8>,
    /// Testing: after `.1` seconds ask for the world to be this dark, story or not.
    pub dusk_ask: Option<(u8, f32)>,
    /// Testing: this companion is met and out from the start, looking like this
    /// (`--companion=wickling[:name[:colour[:accessory[:bond]]]]`).
    pub companion: Option<super::dev::companion::Launch>,
    /// The tour of every screen (`game/ui_tour.rs` reads its options).
    pub ui_tour: bool,
    /// Testing: keep about this many ranged shots in the air (perf scene `ranged-storm`).
    pub shot_storm: Option<usize>,
    /// Go straight to the title on a fresh install, without the first-launch accessibility step.
    pub no_access_step: bool,
}

fn list(val: Option<String>) -> Vec<String> {
    val.map(|v| {
        v.split(',')
            .map(str::trim)
            .filter(|x| !x.is_empty())
            .map(str::to_owned)
            .collect()
    })
    .unwrap_or_default()
}

impl LaunchOptions {
    /// Hosting, or joining with a code, skips the menu.
    pub fn online_at_once(&self) -> bool {
        self.host_online || self.join_code.is_some() || self.join_code_file.is_some()
    }

    /// Tests and bots expect the title, the flags that start a session never come to it.
    pub fn skips_access_step(&self) -> bool {
        self.no_access_step
            || self.connect.is_some()
            || self.online_at_once()
            || self.solo
            || self.bot
            || self.customise
            || self.frontend_test
            || self.rpg_selftest
            || self.social_test
            || self.cosmetics_test.is_some()
            || self.prof_test.is_some()
            || self.monkey.is_some()
            || self.foe_physics.is_some()
            || self.shot_storm.is_some()
    }

    pub fn parse<I, S>(args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut o = Self::default();
        for a in args {
            let a = a.as_ref();
            let (key, val) = match a.split_once('=') {
                Some((k, v)) => (k, Some(v.to_owned())),
                None => (a, None),
            };
            match key {
                "--connect" => o.connect = val.filter(|v| !v.is_empty()),
                "--world" => o.world = val,
                "--host-dev" => {
                    o.host_dev = val.as_deref().and_then(super::online::DevTools::from_key);
                }
                "--host-online" => o.host_online = true,
                "--join-code" => o.join_code = val.filter(|v| !v.is_empty()),
                "--join-code-file" => o.join_code_file = val.filter(|v| !v.is_empty()),
                "--host-code-file" => o.host_code_file = val.filter(|v| !v.is_empty()),
                "--name" => o.name = val,
                "--profile" => o.profile = val.filter(|v| !v.is_empty()),
                "--solo" => o.solo = true,
                "--no-access-step" => o.no_access_step = true,
                "--bot" => o.bot = true,
                "--fight" => o.fight = true,
                "--console" => o.console = val.filter(|v| !v.is_empty()),
                "--exec" => o.exec = val.filter(|v| !v.is_empty()),
                "--no-dev-tools" => o.no_dev_tools = true,
                "--weapon" => {
                    o.weapon = val
                        .filter(|v| !v.is_empty())
                        .map(|v| match v.split_once(':') {
                            Some((w, l)) => (w.to_owned(), l.parse().ok()),
                            None => (v, None),
                        });
                }
                "--wear" => {
                    o.wear = val.map(|v| {
                        let (ids, level) = match v.split_once(':') {
                            Some((i, l)) => (i.to_owned(), l.parse().ok()),
                            None => (v, None),
                        };
                        let ids = list(Some(ids));
                        (ids.iter().filter_map(|i| i.parse().ok()).collect(), level)
                    });
                }
                "--named-luck" => o.named_luck = true,
                "--stay" => o.stay = true,
                "--beside" => o.beside = val,
                "--go" => o.go = val,
                "--dusk" => o.dusk = val.and_then(|v| v.parse().ok()),
                "--dusk-ask" => {
                    o.dusk_ask = val.and_then(|v| {
                        let (n, t) = v.split_once('@').unwrap_or((&v, "3"));
                        Some((n.parse().ok()?, t.parse().ok()?))
                    });
                }
                "--companion" => {
                    o.companion = val.and_then(|v| super::dev::companion::Launch::parse(&v));
                }
                "--shot-storm" => o.shot_storm = val.and_then(|v| v.parse().ok()),
                "--interp-log" => o.interp_log = true,
                "--overcount" => o.overcount = val.and_then(|v| v.parse().ok()),
                "--block-after" => {
                    o.block_after = val.and_then(|v| {
                        let (t, secs) = v.split_once(':')?;
                        Some((t.parse().ok()?, secs.parse().ok()?))
                    })
                }
                "--walk-to" => {
                    o.walk_to = val.and_then(|v| {
                        let (t, x) = v.split_once(':')?;
                        Some((t.parse().ok()?, x.parse().ok()?))
                    })
                }
                "--down-after" => o.down_after = val.and_then(|v| v.parse().ok()),
                "--max-hp" => o.max_hp = val.and_then(|v| v.parse().ok()).filter(|v| *v > 0),
                "--customise" => o.customise = true,
                "--ui-tour" => o.ui_tour = true,
                "--rpg-selftest" => o.rpg_selftest = true,
                "--shots" => o.shots = val.filter(|v| !v.is_empty()),
                "--enemies" => o.enemies = val.filter(|v| !v.is_empty()),
                "--hit-mul" => o.hit_mul = val.and_then(|v| v.parse().ok()).filter(|v| *v > 0.0),
                "--invulnerable" => o.invulnerable = true,
                "--rare" => o.rare = val.filter(|v| !v.is_empty()),
                "--mini" => o.mini = val.filter(|v| !v.is_empty()),
                "--all-elite" => o.all_elite = true,
                "--elite-seed" => o.elite_seed = val.and_then(|v| v.parse().ok()),
                "--shop-day" => o.shop_day = val.and_then(|v| v.parse().ok()),
                "--frontend-test" => o.frontend_test = true,
                "--social-test" => o.social_test = true,
                "--cosmetics-test" => o.cosmetics_test = val.filter(|v| !v.is_empty()),
                "--layered-rig" => o.layered_rig = true,
                "--kit-bot" => o.kit_bot = true,
                "--skill-bot" => o.skill_bot = true,
                "--prof-bot" => o.prof_bot = true,
                "--chart-give" => o.chart_give = val,
                "--chart-bot" => o.chart_bot = true,
                "--monkey" => {
                    o.monkey = Some(val.and_then(|v| v.parse().ok()).unwrap_or(120.0));
                }
                "--monkey-seed" => o.monkey_seed = val.and_then(|v| v.parse().ok()).unwrap_or(0),
                "--foe-physics" => {
                    let list = val.unwrap_or_default();
                    let zones = list.split(',').filter(|z| !z.is_empty());
                    o.foe_physics = Some(zones.map(str::to_owned).collect());
                }
                "--soak-hop" => o.soak_hop = val.and_then(|v| v.parse().ok()),
                "--wait-for-party" => o.wait_for_party = val.and_then(|v| v.parse().ok()),
                "--prof-feast" => o.prof_feast = true,
                "--prof-test" => {
                    o.prof_test = Some(
                        val.filter(|v| !v.is_empty())
                            .unwrap_or_else(|| "solo".into()),
                    )
                }
                "--prof-shots" => o.prof_shots = val.filter(|v| !v.is_empty()),
                "--skill-auto" => o.skill_auto = true,
                "--skills-shot" => o.skills_shot = val.filter(|v| !v.is_empty()),
                "--skill-xp" => {
                    o.skill_xp = list(val)
                        .iter()
                        .filter_map(|e| {
                            let (k, v) = e.split_once(':')?;
                            Some((k.to_owned(), v.parse().ok()?))
                        })
                        .collect()
                }
                "--learn-all" => o.learn_all = true,
                "--kindle-full" => o.kindle_full = true,
                "--menu-shot" => o.menu_shot = val.filter(|v| !v.is_empty()),
                "--bar" => o.bar = list(val),
                "--relics" => o.relics = list(val),
                "--hurt-self" => o.hurt_self = val.and_then(|v| v.parse().ok()),
                "--shot-every" => {
                    o.shot_every = val.and_then(|v| v.parse().ok()).filter(|v: &f32| *v > 0.05)
                }
                _ => {}
            }
        }
        o
    }

    /// This launch skips the menus or names its character: with no character saved it plays a
    /// ready-made one (`--name=`, else "Wanderer") instead of asking for one.
    pub fn ready_made(&self) -> bool {
        self.name.is_some()
            || self.solo
            || self.connect.is_some()
            || self.online_at_once()
            || self.customise
            || self.bot
            || self.rpg_selftest
            || self.ui_tour
    }

    /// Whether a player at the title screen is what comes first (no flag, test or script).
    pub fn into_menus(&self) -> bool {
        !self.ready_made() && !self.frontend_test && self.console.is_none() && self.exec.is_none()
    }

    /// `_<profile>`, as it is part of file names; empty without one.
    fn profile_suffix(&self) -> String {
        let fits = |c: &char| c.is_ascii_alphanumeric() || *c == '_' || *c == '-';
        let p = self.profile.as_ref();
        p.map_or(String::new(), |p| {
            let p: String = p.chars().filter(fits).take(32).collect();
            format!("_{p}")
        })
    }

    /// File name of the character save for this profile.
    pub fn save_file_name(&self) -> String {
        format!("character{}.json", self.profile_suffix())
    }

    /// The folder of the worlds this profile hosts online (docs/HOST_ONLINE.md).
    pub fn hosted_worlds(&self) -> String {
        format!("hosted_worlds{}", self.profile_suffix())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_args() {
        let o = LaunchOptions::parse([
            "--connect=ws://h:1",
            "--world=w",
            "--name=Ada",
            "--bot",
            "--profile=a/../b",
            "--unknown",
            "--fight",
            "--max-hp=6",
            "--rpg-selftest",
            "--shots=/tmp/x",
        ]);
        assert!(o.fight);
        assert_eq!(o.max_hp, Some(6));
        assert_eq!(
            LaunchOptions::parse(["--down-after=12.5"]).down_after,
            Some(12.5)
        );
        assert_eq!(LaunchOptions::parse(["--max-hp=x"]).max_hp, None);
        assert!(o.rpg_selftest);
        let k = LaunchOptions::parse([
            "--kit-bot",
            "--learn-all",
            "--bar=cinder_bolt, rootquake,",
            "--relics=ember_wick",
            "--hurt-self=9",
        ]);
        assert!(k.kit_bot && k.learn_all);
        let p = LaunchOptions::parse(["--prof-test", "--prof-bot", "--prof-shots=/tmp/p"]);
        assert_eq!(p.prof_test.as_deref(), Some("solo"));
        assert!(p.prof_bot && p.prof_shots.is_some());
        let p = LaunchOptions::parse(["--prof-test=coop", "--prof-feast"]);
        assert_eq!(p.prof_test.as_deref(), Some("coop"));
        assert!(p.prof_feast);
        let s = LaunchOptions::parse(["--skill-bot", "--skill-xp=stride:200,bad,hewing:5"]);
        assert!(s.skill_bot);
        assert_eq!(
            s.skill_xp,
            vec![("stride".to_owned(), 200), ("hewing".to_owned(), 5)]
        );
        assert_eq!(k.bar, vec!["cinder_bolt", "rootquake"]);
        assert_eq!(k.relics, vec!["ember_wick"]);
        assert_eq!(k.hurt_self, Some(9.0));
        let w = LaunchOptions::parse(["--weapon=bow:12"]);
        assert_eq!(w.weapon, Some(("bow".into(), Some(12))));
        let c = LaunchOptions::parse(["--companion=wickling:Pip:2:bow:7"]).companion;
        let c = c.unwrap();
        assert_eq!(
            (c.id.as_str(), c.name.as_deref()),
            ("wickling", Some("Pip"))
        );
        assert_eq!((c.wears.as_deref(), c.bond), (Some("bow"), Some(7)));
        assert_eq!(LaunchOptions::parse(["--companion="]).companion, None);
        let w = LaunchOptions::parse(["--weapon=1451"]);
        assert_eq!(w.weapon, Some(("1451".into(), None)));
        let w = LaunchOptions::parse(["--shot-storm=96"]);
        assert_eq!(w.shot_storm, Some(96));
        let t = LaunchOptions::parse(["--enemies=stonehorn", "--hit-mul=8", "--invulnerable"]);
        assert_eq!(t.enemies.as_deref(), Some("stonehorn"));
        assert_eq!(t.hit_mul, Some(8.0));
        assert!(t.invulnerable && !t.all_elite);
        assert_eq!((t.elite_seed, t.shop_day), (None, None));
        let e = LaunchOptions::parse(["--elite-seed=0", "--shop-day=20000"]);
        assert_eq!((e.elite_seed, e.shop_day), (Some(0), Some(20_000)));
        assert_eq!(
            LaunchOptions::parse(["--elite-seed=clock"]).elite_seed,
            None
        );
        let f = LaunchOptions::parse(["--frontend-test", "--social-test"]);
        assert!(f.frontend_test && f.social_test && !f.solo);
        assert_eq!(o.shots.as_deref(), Some("/tmp/x"));
        assert_eq!(o.connect.as_deref(), Some("ws://h:1"));
        assert_eq!(o.world.as_deref(), Some("w"));
        assert_eq!(o.name.as_deref(), Some("Ada"));
        assert!(o.bot && !o.solo);
        assert_eq!(o.save_file_name(), "character_ab.json");
        assert_eq!(o.hosted_worlds(), "hosted_worlds_ab");
        assert_eq!(LaunchOptions::default().hosted_worlds(), "hosted_worlds");
        for skips in [
            "--solo",
            "--connect=h:1",
            "--host-online",
            "--join-code=7K3M-QX9D",
            "--join-code-file=/tmp/code",
            "--name=Ada",
            "--customise",
            "--bot",
            "--ui-tour=x",
        ] {
            assert!(LaunchOptions::parse([skips]).ready_made(), "{skips}");
        }
        assert!(!LaunchOptions::parse(["--profile=x", "--seed=7", "--zone=hub"]).ready_made());
        assert_eq!(
            LaunchOptions::parse(["--solo"]).save_file_name(),
            "character.json"
        );
    }
}
