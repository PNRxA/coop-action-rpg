//! Cosmetics in play: earning (rule unlocks claimed with the compendium sync, rare drops on
//! kills, secrets), body poses for gathering and crafting, and the group photo (everyone nearby
//! strikes a pose and a screenshot is saved to `user://screenshots/`).

use coop_protocol::{AnimState, ClientMsg, GameEvent, PlayerId};
use godot::prelude::*;

use super::{Game, Session};
use crate::logic::cosmetic_catalog::{self, Earned};
use crate::logic::deeds::notes;
use crate::logic::math::V2;
use crate::logic::social::{PHOTO_RADIUS, PHOTO_SECS};
use crate::nodes::theme;

/// The inspect panel's outfit column: every worn piece by name, the companion and badge.
pub(super) fn outfit_column(look: &coop_protocol::Appearance) -> Gd<godot::classes::VBoxContainer> {
    use godot::classes::{Label, VBoxContainer};
    let mut col = VBoxContainer::new_alloc();
    col.add_theme_constant_override("separation", 0);
    let mut h = Label::new_alloc();
    h.set_text("Outfit");
    h.set_theme_type_variation("HeaderLabel");
    col.add_child(&h);
    let cat = cosmetic_catalog::catalog();
    for (slot, part) in look.layers() {
        if matches!(
            slot,
            coop_protocol::Slot::Body
                | coop_protocol::Slot::Face
                | coop_protocol::Slot::Mouth
                | coop_protocol::Slot::Brows
        ) {
            continue;
        }
        let Some(it) = cat.item(slot, part.id) else {
            continue;
        };
        let mut l = Label::new_alloc();
        let set = it
            .set
            .as_deref()
            .and_then(|x| cat.set(x))
            .map_or(String::new(), |s| format!(" ({})", s.name));
        l.set_text(&format!("{}{set}", it.name));
        l.set_theme_type_variation("DimLabel");
        l.add_theme_color_override(
            "font_color",
            crate::nodes::color(part.tint).lerp(theme::text(), 0.6),
        );
        col.add_child(&l);
    }
    let st = &look.style;
    if let Some(who) = crate::logic::companion::view::card(st) {
        let mut l = Label::new_alloc();
        l.set_text(&format!("With {who}"));
        // (With a long name and colour it is three times as wide as the pieces above.)
        l.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD_SMART);
        l.set_custom_minimum_size(Vector2::new(110.0, 0.0));
        l.set_theme_type_variation("DimLabel");
        l.add_theme_color_override("font_color", theme::COL_ACCENT);
        col.add_child(&l);
    }
    col
}

/// Cosmetic play state that lives on `Game`.
#[derive(Default)]
pub(super) struct CosPlay {
    /// Seconds until the pending group-photo screenshot.
    photo_in: Option<f32>,
    /// Photos taken this run (file names).
    pub photos: u32,
    /// `--cosmetics-test` state (`game/cosmetics_test.rs`).
    pub test: super::cosmetics_test::CosTest,
}

impl Game {
    /// Rule-based cosmetic unlocks (skills, bosses, quests, bounties, compendium), claimed with
    /// the compendium sync. Returns toast lines.
    pub(super) fn cosmetics_claim(&mut self) -> Vec<String> {
        let got = crate::logic::lend::lend(
            self,
            |g| &mut g.character,
            |g, c| {
                if crate::logic::giant::sync(g.account(), c) {
                    g.econ_mark_dirty();
                }
                cosmetic_catalog::claim_earned(g.account(), c)
            },
        );
        if got.is_empty() {
            return Vec::new();
        }
        crate::logic::lend::lend(
            self,
            |g| &mut g.character,
            |g, c| g.account().sync_character(c),
        );
        self.econ_mark_dirty();
        Self::earned_lines(&got)
    }

    fn earned_lines(got: &[Earned]) -> Vec<String> {
        got.iter()
            .inspect(|e| godot_print!("[cosmetics] unlocked {} ({})", e.key, e.name))
            // (A new companion has its own welcome, `game/companions.rs`.)
            // (What a deed brings is said with the deed.)
            .filter(|e| !e.key.starts_with("companion/") && !crate::logic::deeds::brings(&e.key))
            .map(|e| format!("New look unlocked: {}", e.name))
            .collect()
    }

    fn cosmetics_toast(s: &mut Session, lines: &[String]) {
        if !lines.is_empty() {
            crate::nodes::audio::play(crate::logic::audio::ev::COSMETIC_UNLOCK);
        }
        for l in lines {
            s.rpg.hud.push(l, theme::COL_ACCENT);
        }
    }

    /// A kill may drop one of the biome's rare cosmetics (account-wide, once each).
    pub(super) fn cosmetic_kill_drop(&mut self, s: &mut Session) {
        let biome = s.zone.zone().biome.id();
        let roll = s.rng.below(1000);
        let got = cosmetic_catalog::roll_drop(self.account(), biome, roll);
        if let Some(e) = got {
            self.econ_mark_dirty();
            crate::logic::lend::lend(
                self,
                |g| &mut g.character,
                |g, c| g.account().sync_character(c),
            );
            let lines = Self::earned_lines(&[e]);
            Self::cosmetics_toast(s, &lines);
        }
    }

    /// Grants a secret's cosmetics (with toasts).
    pub(super) fn cosmetic_secret(&mut self, s: &mut Session, secret: &str) {
        let got = cosmetic_catalog::grant_secret(self.account(), secret);
        if got.is_empty() {
            return;
        }
        godot_print!("[cosmetics] secret found: {secret}");
        self.econ_mark_dirty();
        crate::logic::lend::lend(
            self,
            |g| &mut g.character,
            |g, c| g.account().sync_character(c),
        );
        let lines = Self::earned_lines(&got);
        Self::cosmetics_toast(s, &lines);
    }

    /// Emote side effects: dancing in front of the hub mirror is a secret.
    pub(super) fn cosmetic_emote_hook(&mut self, s: &mut Session, id: u8) {
        if id != 12 {
            return;
        }
        let feet = s.player.bind().feet();
        let near_mirror = s.zone.zone().objects.iter().any(|o| {
            matches!(
                o.kind,
                crate::logic::zone::ObjKind::Station(crate::logic::zone::Station::Mirror)
            ) && (o.feet() - feet).length() < 48.0
        });
        if near_mirror {
            self.cosmetic_secret(s, "mirror_dance");
        }
    }

    /// Profession poses: others see you swing a pick, crouch over plants or hold a rod.
    pub(super) fn cosmetic_gather_pose(s: &mut Session, skill: &str, active: bool) {
        let pose = match skill {
            "delving" => AnimState::Mine,
            "angling" => AnimState::Fish,
            _ => AnimState::Forage,
        };
        let mut p = s.player.bind_mut();
        if active {
            p.set_pose(Some(pose), None);
        } else if p.pose == Some(pose) {
            p.set_pose(None, None);
        }
    }

    /// Working at a station (forge, kitchen, still, camp-fire): the crafting pose.
    pub(super) fn cosmetic_craft_pose(s: &mut Session) {
        s.player.bind_mut().set_pose(Some(AnimState::Craft), None);
    }

    /// Saves an inspected player's look to the account wishlist (as an outfit code).
    pub(super) fn wishlist_save(&mut self, s: &mut Session, id: PlayerId) {
        let Some(r) = s.remotes.get(&id) else { return };
        let (name, look) = {
            let r = r.bind();
            (r.player_name.clone(), r.appearance.clone())
        };
        let code = crate::logic::outfit::encode(&look);
        let acct = self.account();
        if acct.wishlist.iter().any(|w| w.code == code) {
            s.rpg.hud.message("Already on your wishlist");
            return;
        }
        acct.wishlist.insert(
            0,
            crate::logic::outfit::SavedOutfit {
                name: format!("{name}'s look"),
                code: code.clone(),
            },
        );
        acct.wishlist.truncate(40);
        self.econ_mark_dirty();
        self.econ_save();
        godot_print!("[wardrobe] wishlist + {name} {code}");
        s.rpg.hud.push(
            &format!("Saved {name}'s look to your wishlist (dressing room > Outfits)"),
            theme::COL_ACCENT,
        );
    }

    // -- group photo ----------------------------------------------------------------------------

    /// The photo emote: tell everyone nearby to pose, and take the picture shortly.
    pub(super) fn photo_call(&mut self, s: &mut Session) {
        let feet = s.player.bind().feet();
        s.send(ClientMsg::Event(GameEvent::GroupPhoto {
            pos: feet.arr(),
            radius: PHOTO_RADIUS,
            secs: PHOTO_SECS,
        }));
        let others = s
            .remotes
            .values()
            .filter(|r| (r.bind().feet() - feet).length() <= PHOTO_RADIUS)
            .count();
        godot_print!("[photo] group photo called ({others} others in frame)");
        self.cos.photo_in = Some(0.9);
        if others > 0 {
            notes::add("hold_still", 1);
            self.cosmetic_secret(s, "group_photo");
        }
    }

    /// Someone called a group photo: pose if we are in frame (and keep a copy of the picture).
    pub(super) fn photo_on_event(
        &mut self,
        s: &mut Session,
        from: PlayerId,
        pos: [f32; 2],
        radius: f32,
        secs: f32,
    ) {
        let feet = s.player.bind().feet();
        let d = (feet - V2::from_arr(pos)).length();
        let who = s.remote_name(from);
        if d > radius.min(PHOTO_RADIUS * 2.0) {
            godot_print!("[photo] {who} called a photo; out of frame ({d:.0} px)");
            return;
        }
        godot_print!("[photo] {who} called a photo; posing");
        s.player
            .bind_mut()
            .set_pose(Some(AnimState::Cheer), Some(secs.clamp(0.5, 6.0)));
        s.toast(format!("{who}: group photo! Say cheese"));
        self.cos.photo_in = Some(0.9);
        notes::add("hold_still", 1);
        self.cosmetic_secret(s, "group_photo");
    }

    /// Takes the pending photo when its time comes.
    pub(super) fn photo_tick(&mut self, s: &mut Session, dt: f32) {
        self.cosmetics_test_tick(s, dt);
        let Some(t) = self.cos.photo_in.as_mut() else {
            return;
        };
        *t -= dt;
        if *t > 0.0 {
            return;
        }
        self.cos.photo_in = None;
        crate::nodes::audio::play(crate::logic::audio::ev::CAMERA_SHUTTER);
        let dir = "user://screenshots";
        let _ = godot::classes::DirAccess::make_dir_recursive_absolute(dir);
        let stamp = godot::classes::Time::singleton()
            .get_datetime_string_from_system()
            .to_string()
            .replace([':', 'T'], "-");
        self.cos.photos += 1;
        let path = format!("{dir}/photo_{stamp}_{}.png", self.cos.photos);
        if godot::classes::DisplayServer::singleton().get_name() == "headless" {
            godot_print!("[photo] no frame to save (headless) {path}");
            return;
        }
        let img = self
            .base()
            .get_viewport()
            .and_then(|v| v.get_texture())
            .and_then(|t| t.get_image());
        match img {
            Some(img) if !img.is_empty() => {
                let ok = img.save_png(&path) == godot::global::Error::OK;
                godot_print!("[photo] saved {path} ok={ok}");
                if ok {
                    s.toast(format!(
                        "Photo saved: {}",
                        path.trim_start_matches("user://")
                    ));
                }
            }
            _ => godot_print!("[photo] no frame to save (headless)"),
        }
    }
}
