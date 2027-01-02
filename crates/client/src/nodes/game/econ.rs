//! Economy glue for a play session: the account save (stash, compendium, unlocks), kill/chest/
//! zone hooks feeding bounties and the compendium, milestone rewards, zone-scaled kill XP and
//! loot context. The screens themselves are in `game/station.rs`.
//!
//! Audio/feedback: every economy action calls [`ui_event`] with a stable name (`shop_buy`,
//! `forge_upgrade`, `milestone`...), which plays the matching audio event.

use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

use coop_protocol::normalize_world_code;
use godot::prelude::*;

use super::station::Station;
use super::{Game, Session};
use crate::logic::account::{Account, account_path};
use crate::logic::balance::balance;
use crate::logic::bounties;
use crate::logic::character::Character;
use crate::logic::ledger;
use crate::logic::loot::{KillCtx, Rng};
use crate::nodes::theme;

/// Single hook for economy feedback (sounds, particles...). Names are stable: `shop_buy`,
/// `shop_sell`, `shop_buyback`, `shop_unlock`, `forge_craft`, `forge_upgrade`, `forge_reroll`,
/// `forge_salvage`, `stash_deposit`, `stash_withdraw`, `bounty_accept`, `bounty_complete`,
/// `milestone`, `title_set`, `gift_take`, `glint_buy`, `challenge_done`, `station_open`, `station_close`,
/// `ui_error`, `ui_move`. Mapped to
/// the audio director's named events here.
pub(crate) fn ui_event(name: &'static str) {
    use crate::logic::audio::ev;
    let sound = match name {
        "shop_buy" | "shop_sell" | "shop_buyback" | "stash_deposit" | "stash_withdraw" => ev::COIN,
        "shop_unlock" | "title_set" | "gift_take" | "glint_buy" => ev::EQUIP,
        "challenge_done" => ev::COIN,
        "forge_craft" | "forge_salvage" | "forge_upgrade" => ev::ITEM,
        "forge_reroll" | "milestone" => ev::RARE_ITEM,
        "prof_craft_cook" => ev::PROF_SIZZLE,
        "prof_craft_brew" => ev::PROF_BUBBLE,
        "bounty_complete" => ev::LEVEL_UP,
        "market_sold" => ev::COIN,
        "market_bought" => ev::TRADE_DONE,
        "market_list" => ev::TRADE_READY,
        "market_take" => ev::ITEM,
        "station_open" => ev::INVENTORY_OPEN,
        "station_close" => ev::INVENTORY_CLOSE,
        "ui_error" | "bounty_abandon" => ev::UI_CANCEL,
        "ui_move" => ev::UI_MOVE,
        _ => ev::UI_CONFIRM,
    };
    crate::nodes::audio::play(sound);
}

/// Economy state that lives on `Game` (outside a session).
#[derive(Default)]
pub(super) struct EconState {
    pub(super) account: Option<Account>,
    path: PathBuf,
    dirty: bool,
    save_t: f32,
    sync_t: f32,
    pub(super) rng: Option<Rng>,
    /// The account file was written by a newer game version: play with a fresh account in
    /// memory and never write over that file.
    pub(super) readonly: bool,
    /// There was an account file to load.
    found: bool,
    /// The account and the character files have been brought together since it was loaded
    /// (`logic/ledger.rs`).
    settled: bool,
    /// What the player should hear of that, once there is a session to say it in.
    news: Vec<String>,
    pub stash_test: super::stash_test::StashTest,
    pub bag_test: super::bag_test::BagTest,
    pub station: Option<Station>,
    pub layer: Option<Gd<godot::classes::CanvasLayer>>,
    pub selftest: Option<super::econ_selftest::EconSelfTest>,
    pub selftest_checked: bool,
    /// Haggling XP of the sale just made (`shop::sale_xp`), granted by `skills_station`.
    pub sale_xp: u32,
    /// What the purchase just made bought (`skills_station` remembers it with its XP).
    pub bought: Option<crate::logic::items::Item>,
}

/// Nothing may be moved into a file that will not be saved.
const NEWER_ACCOUNT: &str = "Can't: your stash was saved by a newer version of the game";

fn empty_account() -> &'static Account {
    static A: OnceLock<Account> = OnceLock::new();
    A.get_or_init(Account::default)
}

/// Server clock minus local clock in seconds (set from `Welcome::server_time`; 0 solo).
static CLOCK_OFFSET: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);

fn local_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Adopts the server's clock for daily rotations (`None`: solo, the local clock).
pub(super) fn set_server_time(server_unix_secs: Option<u64>) {
    let offset = server_unix_secs.map_or(0, |t| t as i64 - local_unix_secs() as i64);
    CLOCK_OFFSET.store(offset, std::sync::atomic::Ordering::Relaxed);
    CYCLE_OFFSET.store(first_offset(offset), std::sync::atomic::Ordering::Relaxed);
}

/// Now on the server's clock (Unix seconds; the local clock solo): world event schedule.
pub(super) fn server_now() -> u64 {
    (local_unix_secs() as i64 + CLOCK_OFFSET.load(std::sync::atomic::Ordering::Relaxed)).max(0)
        as u64
}

/// Server clock minus local clock in milliseconds, for what cycles. First from the welcome's whole seconds, then
/// from what was measured ([`cycle_measured`]).
static CYCLE_OFFSET: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);
/// A measured offset this near to the one in use changes nothing (ms).
const CLOCK_NEAR: i64 = 30;

fn local_secs() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64())
}

/// What the welcome's seconds are worth: within the second they are rounded to our own clock is as good.
fn first_offset(secs: i64) -> i64 {
    if secs.abs() <= 1 { 0 } else { secs * 1000 }
}

/// The offset from now on, `used` until now.
fn next_offset(used: i64, server_ms: f64, local_ms: f64) -> i64 {
    let measured = (server_ms - local_ms).round() as i64;
    if (measured - used).abs() > CLOCK_NEAR {
        measured
    } else {
        used
    }
}

/// The server's clock shows `server_ms` right now, as measured over several questions and answers (the way there
/// and back taken out: `logic/music/beat.rs`).
pub(super) fn cycle_measured(server_ms: f64) {
    use std::sync::atomic::Ordering::Relaxed;
    let used = CYCLE_OFFSET.load(Relaxed);
    let next = next_offset(used, server_ms, local_secs() * 1000.0);
    if next != used {
        CYCLE_OFFSET.store(next, Relaxed);
        godot_print!("[net] what runs on the clock goes by the server's: {next} ms from ours");
    }
}

/// Now for everything that cycles on the wall clock (tides, vents, gusts, platforms, light): Unix
/// seconds, online the server's.
pub(super) fn cycle_clock() -> f64 {
    local_secs() + CYCLE_OFFSET.load(std::sync::atomic::Ordering::Relaxed) as f64 / 1000.0
}

/// Today by this computer's own clock, whatever a server says.
pub(super) fn own_day() -> u32 {
    crate::logic::shop::day_number(local_unix_secs())
}

/// Today's shop / bounty day. Online it follows the server's clock, so a party near
/// midnight UTC (or with a wrong local clock) still sees the same stock and notices.
pub(super) fn now_day() -> u32 {
    crate::logic::shop::shared_day(
        local_unix_secs(),
        CLOCK_OFFSET.load(std::sync::atomic::Ordering::Relaxed),
    )
}

impl Game {
    /// Where the account file lives for the current profile directory.
    pub(super) fn account_file(&self) -> PathBuf {
        self.rpg
            .store
            .as_ref()
            .map(|s| account_path(s.dir()))
            .unwrap_or_default()
    }

    /// The account, loaded on first use.
    pub(super) fn account(&mut self) -> &mut Account {
        let path = self.account_file();
        let e = &mut self.rpg.econ;
        if e.account.is_none() || e.path != path {
            e.readonly = false;
            e.settled = false;
            e.found = path.exists() || crate::logic::savefile::backup_path(&path).exists();
            let acct = if path.as_os_str().is_empty() {
                Account::default()
            } else {
                match Account::load_from(&path) {
                    Ok(a) => a,
                    Err(crate::logic::character::SaveError::TooNew(v)) => {
                        // Renaming it away (as for broken files) lost the stash and unlocks
                        // to an older build; keep it and don't save over it.
                        godot_warn!(
                            "account save is from a newer game version ({v}); not touching it"
                        );
                        e.readonly = true;
                        Account::default()
                    }
                    Err(err) => {
                        // Keep the unreadable file for inspection instead of overwriting it.
                        godot_warn!("account save unreadable ({err}); starting a fresh one");
                        std::fs::rename(&path, path.with_extension("json.broken")).ok();
                        e.found = false;
                        Account::default()
                    }
                }
            };
            godot_print!("[econ] account loaded: {}", path.display());
            e.account = Some(acct);
            e.path = path;
        }
        e.account.get_or_insert_with(Account::default)
    }

    /// Read-only view (a fresh account if none is loaded yet).
    pub(super) fn acct(&self) -> &Account {
        self.rpg
            .econ
            .account
            .as_ref()
            .unwrap_or_else(|| empty_account())
    }

    /// Brings the account and the characters' saves together (`logic/ledger.rs`): with every
    /// character the first time after the account was loaded, then with the one being played.
    /// Not from [`Self::account`]: that may run while the character is taken out of `self`.
    pub(super) fn stash_settle(&mut self) {
        self.account();
        let Some(store) = self.rpg.store.clone().filter(|_| !self.rpg.econ.readonly) else {
            return;
        };
        let mut acct = self.rpg.econ.account.take().unwrap_or_default();
        let active = self.rpg.profile_id.clone();
        let first = !std::mem::replace(&mut self.rpg.econ.settled, true);
        let mut others = if first {
            store.others(active.as_deref())
        } else {
            Vec::new()
        };
        let mut chars: Vec<&mut Character> = others.iter_mut().map(|(_, c)| c).collect();
        if active.is_some() {
            chars.push(&mut self.character);
        }
        let r = ledger::settle(&mut acct, self.rpg.econ.found, &mut chars);
        let begins = active.is_some() && ledger::begin(&mut acct, &mut self.character);
        self.rpg.econ.account = Some(acct);
        for l in &r.log {
            godot_print!("[stash] {l}");
        }
        self.rpg.econ.news.extend(r.loud.iter().cloned());
        if r.account {
            self.econ_save();
        }
        // (Twice: the backup must know its id as well, or it could not be told that it is behind.)
        if r.new_id {
            self.econ_save();
        }
        for i in r.chars {
            if let Some((id, c)) = others.get(i) {
                if let Err(e) = store.save(id, c) {
                    godot_warn!("failed to save character '{id}': {e}");
                }
            } else {
                self.save_character();
            }
        }
        if begins {
            self.save_character();
            self.save_character();
        }
    }

    /// Does something that may move things between the character and the account: both logs hear
    /// of it (`logic/ledger.rs`). Save both files after it ([`Self::save_both`]). Refused if the
    /// account can't be saved.
    pub(super) fn with_account<R>(
        &mut self,
        f: impl FnOnce(&mut Character, &mut Account) -> R,
    ) -> Result<R, String> {
        self.account();
        if self.rpg.econ.readonly {
            return Err(NEWER_ACCOUNT.to_owned());
        }
        if !self.rpg.econ.settled {
            self.stash_settle();
        }
        Ok(crate::logic::lend::lend(
            self,
            |g| &mut g.character,
            |g, c| ledger::both(g.account(), c, f),
        ))
    }

    /// Saves both files. The character first: if it ends in between, the account catches up from
    /// the log, while the log doesn't have all a move did to the character (XP, quests, seals).
    /// False: one of them is not on disk.
    pub(super) fn save_both(&mut self) -> bool {
        self.stash_test_dies("before");
        if self.rpg.econ.stash_test.account_first() {
            self.econ_save();
            self.stash_test_dies("account");
        }
        let character = self.save_path.as_os_str().is_empty() || self.try_save_character();
        self.stash_test_dies("character");
        let account = self.econ_save();
        self.stash_test_dies("both");
        character && account
    }

    /// [`Self::save_both`] on the background writer, in the same order: when nothing waits for it to be
    /// on the disk (whoever owns thousands of things would feel each one).
    pub(super) fn save_both_soon(&mut self) {
        // (The tests that kill the game between the two files.)
        if self.rpg.econ.stash_test.waits() {
            self.save_both();
            return;
        }
        self.save_character_soon();
        self.econ_save_soon();
    }

    /// [`Self::save_both`]; if that fails, everything is again as it `was` before the move, in the
    /// files as well.
    pub(super) fn save_both_or_undo(&mut self, was: (Account, Character)) -> bool {
        if self.save_both() {
            return true;
        }
        self.rpg.econ.account = Some(was.0);
        self.character = was.1;
        // (Twice: the backups must not know of the move either.)
        for _ in 0..2 {
            self.save_character();
            self.econ_save();
        }
        // (What else was new in the account is written later, if it still can't be now.)
        self.econ_mark_dirty();
        false
    }

    /// Forgets the loaded account (it is re-read from disk on next use, and settled again before
    /// anything moves).
    pub(super) fn reload_account(&mut self) {
        self.rpg.econ.account = None;
    }

    pub(super) fn econ_rng(&mut self) -> &mut Rng {
        self.rpg.econ.rng.get_or_insert_with(|| {
            Rng::new(
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_or(7, |d| d.subsec_nanos())
                    ^ std::process::id(),
            )
        })
    }

    /// Writes the account now. False: it is not on disk.
    pub(super) fn econ_save(&mut self) -> bool {
        // Never the UI tour's made-up companions: later, when the real ones are back.
        if super::ui_tour::made_up() {
            self.rpg.econ.dirty = true;
            return false;
        }
        self.rpg.econ.dirty = false;
        let path = self.rpg.econ.path.clone();
        if self.rpg.econ.readonly {
            return false;
        }
        if !path.as_os_str().is_empty()
            && let Some(a) = &self.rpg.econ.account
            && let Err(e) = a.save_to(&path)
        {
            godot_warn!("failed to save account: {e}");
            return false;
        }
        true
    }

    /// [`Self::econ_save`] on the background writer.
    fn econ_save_soon(&mut self) {
        let e = &mut self.rpg.econ;
        // (See there.)
        e.dirty = super::ui_tour::made_up();
        if e.dirty || e.readonly || e.path.as_os_str().is_empty() {
            return;
        }
        if let Some(a) = &e.account {
            a.save_to_soon(&e.path);
        }
    }

    /// Writes the account if something in it changed since (a session or the game ends).
    pub(super) fn econ_flush(&mut self) {
        if self.rpg.econ.dirty {
            self.econ_save();
        }
    }

    pub(super) fn econ_mark_dirty(&mut self) {
        self.rpg.econ.dirty = true;
    }

    /// Skill milestones: records the character's Total / best skill / Combat level in the
    /// compendium (milestones are claimed with the others on the next sync).
    pub(super) fn econ_skills_milestones(&mut self) {
        let c = &self.character;
        let total = c.total_level();
        let best = c.skills.top(1).first().map_or(1, |(_, l)| u32::from(*l));
        let combat = u32::from(c.combat_level());
        if self.account().compendium.see_skills(total, best, combat) {
            self.econ_mark_dirty();
        }
    }

    /// Shares unlocks with the active character, records discoveries and grants milestones.
    /// Returns the milestone messages (already logged and saved).
    fn econ_claim(&mut self) -> Vec<String> {
        let claimed = self.with_account(|c, acct| {
            acct.sync_character(c);
            let (reached, coins) = acct.claim_milestones();
            c.coins = c.coins.saturating_add(coins);
            reached
        });
        // (Of an account that can't be saved everything would be claimed again each time.)
        let Ok(reached) = claimed else {
            return Vec::new();
        };
        let mut names: Vec<String> = reached
            .iter()
            .map(|m| format!("{}: {}", m.metric.name(), m.reward.describe()))
            .collect();
        // Cosmetics earned through skills, bosses, quests, bounties (`game/cosmetics_play.rs`).
        names.extend(self.cosmetics_claim());
        if !names.is_empty() {
            ui_event("milestone");
            for n in &names {
                godot_print!("[econ] milestone reached: {n}");
            }
            self.save_both_soon();
        }
        names
    }

    /// [`Self::econ_claim`] with HUD toasts, for when the session is stored in `self`.
    pub(super) fn econ_sync(&mut self) {
        let names = self.econ_claim();
        if let Some(s) = &mut self.session {
            for n in &names {
                s.rpg
                    .hud
                    .push(&format!("Compendium! {n}"), theme::COL_ACCENT);
            }
        }
    }

    /// World code + day used to seed the shop and bounty board.
    pub(super) fn econ_world(s: &Session) -> String {
        normalize_world_code(&s.zone.code)
    }

    /// Kill XP scaled by the zone's level (`coop_sim::balance`).
    pub(super) fn scaled_kill_xp(&self, s: &Session, xp: u32, elite: bool) -> u32 {
        balance().kill_xp_for(xp, crate::logic::dusk::foe_level(&s.zone.zone_id), elite)
    }

    /// Loot context of a kill of `kind` in the current zone (`None`: a reward, nobody was beaten).
    pub(super) fn kill_ctx<'a>(s: &Session, kind: Option<&'a str>, elite: bool) -> KillCtx<'a> {
        KillCtx {
            elite,
            kind,
            biome: Some(s.zone.zone().biome.id()),
            zone_level: crate::logic::dusk::loot_level(&s.zone.zone_id),
        }
    }

    /// A kill counted for bounties and the compendium.
    pub(super) fn econ_kill(&mut self, kind: Option<&str>) {
        let Some(kind) = kind else {
            return;
        };
        bounties::on_kill(&mut self.character, kind);
        self.account().compendium.add_kill(kind);
        self.econ_mark_dirty();
    }

    pub(super) fn econ_chest(&mut self) {
        bounties::on_chest(&mut self.character);
        self.account().compendium.chests += 1;
        self.econ_mark_dirty();
    }

    /// A mini-boss's reward an older version owed us because the bag was full.
    fn pay_owed(&mut self, s: &mut Session) {
        if self.character.minis_owed.is_empty() {
            return;
        }
        let got = self.character.take_owed();
        if got.is_empty() {
            return;
        }
        for it in &got {
            self.account().compendium.see_item(it.def);
            s.rpg.hud.push(
                &format!("Received: {}", it.label()),
                theme::rarity_color(it.rarity),
            );
            godot_print!("[mini] owed reward handed over: {}", it.label());
        }
        crate::nodes::audio::play(crate::logic::audio::ev::RARE_ITEM);
        self.econ_mark_dirty();
        self.save_character_soon();
    }

    /// Per-tick: zone discovery, periodic sync/milestones and autosave.
    pub(super) fn econ_tick(&mut self, s: &mut Session, dt: f32) {
        let zone = s.zone.zone_id.clone();
        // (Every journey is a road of its own: no place to have been to.)
        if !coop_sim::haul::is_road(&zone) && self.account().compendium.see_zone(&zone) {
            godot_print!("[econ] compendium: found zone {zone}");
            self.econ_mark_dirty();
        }
        for n in std::mem::take(&mut self.rpg.econ.news) {
            godot_print!("[stash] told: {n}");
            s.rpg.hud.warning(&n);
        }
        let e = &mut self.rpg.econ;
        e.sync_t -= dt;
        e.save_t -= dt;
        if e.sync_t <= 0.0 {
            e.sync_t = 1.0;
            for n in self.econ_claim() {
                s.rpg
                    .hud
                    .push(&format!("Compendium! {n}"), theme::COL_ACCENT);
            }
            self.pay_owed(s);
        }
        if self.rpg.econ.dirty && self.rpg.econ.save_t <= 0.0 {
            self.rpg.econ.save_t = 3.0;
            self.econ_save_soon();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_cycles_goes_by_the_measured_clock() {
        // The welcome's whole seconds: within one our own clock will do.
        assert_eq!(
            [0, 1, -1, 2, -3600].map(first_offset),
            [0, 0, 0, 2000, -3_600_000]
        );
        let local = 1_800_000_000_000.0;
        // Measured it is right to a few hundredths, also where the seconds said nothing...
        assert_eq!(next_offset(0, local + 1612.4, local), 1612);
        assert_eq!(
            next_offset(-3_600_000, local - 3_599_020.0, local),
            -3_599_020
        );
        // ... and doesn't tremble.
        assert_eq!(next_offset(1612, local + 1630.0, local), 1612);
        assert_eq!(next_offset(0, local - 12.0, local), 0);
    }
}
