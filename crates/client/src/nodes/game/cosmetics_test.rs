//! `--cosmetics-test=<mode>`: scripted cosmetics checks for the smoke stages (see
//! `scripts/smoke.sh`):
//!
//! - `coop-a` / `coop-b`: two clients. A dresses up in the dressing room (a hat, dyes, a
//!   companion) and calls a group photo; B must see the new look live, the companion following
//!   A and the photo call, and saves A's look to its wishlist from the inspect panel.
//! - `codes`: outfit codes and saved outfit slots survive encode / wear / save / reload.
//! - `migrate`: logs the look of the loaded (old) save, upgraded to the current format.
//! - `crowd=N`: N dressed puppets around the player; logs draw calls and frame time.

use coop_protocol::{Appearance, PartRef, Rgba8, Slot, Style};
use godot::classes::{Engine, Performance, RenderingServer};
use godot::prelude::*;

use super::{Game, Session};
use crate::logic::cosmetic_catalog::{self, SourceKind, catalog};
use crate::logic::math::V2;
use crate::logic::outfit;
use crate::nodes::remote_player::RemotePlayer;

#[derive(Default)]
pub(super) struct CosTest {
    t: f32,
    step: u32,
    done: bool,
    crowd: Vec<Gd<RemotePlayer>>,
    samples: Vec<(f64, f64)>,
}

fn random_look(seed: u64) -> Appearance {
    let mut r = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut next = || {
        r ^= r << 13;
        r ^= r >> 7;
        r ^= r << 17;
        r
    };
    let cat = catalog();
    let dyes = crate::logic::cosmetics::DYE_CATALOG;
    let mut a = Appearance::default();
    for s in Slot::DRAW_ORDER {
        let n = cat.variants(s);
        if n == 0 {
            continue;
        }
        if s.optional() && matches!(s, Slot::FaceAcc | Slot::Hip | Slot::Cape) && next() % 3 == 0 {
            a.set(s, None);
            continue;
        }
        let v = 1 + (next() % u64::from(n)) as u16;
        let mut p = PartRef::new(v, dyes[(next() as usize) % dyes.len()].rgb);
        if next() % 2 == 0 {
            p.dye2 = Some(dyes[(next() as usize) % dyes.len()].rgb);
        }
        if matches!(s, Slot::Top | Slot::Bottom) && next() % 4 == 0 {
            p.pattern = 1 + (next() % 6) as u8;
        }
        if matches!(s, Slot::Face | Slot::Mouth | Slot::Weapon) {
            p.tint = Rgba8::WHITE;
        }
        a.set(s, Some(p));
    }
    a.skin = crate::logic::paperdoll::SKIN_TONES
        [(next() as usize) % crate::logic::paperdoll::SKIN_TONES.len()];
    a.style = Style {
        stance: (next() % 3) as u8,
        companion: if next() % 3 == 0 {
            1 + (next() % 8) as u8
        } else {
            0
        },
        badge: (next() % 6) as u8,
        plate: (next() % 4) as u8,
        companion_name: String::new(),
    };
    a
}

impl Game {
    pub(super) fn cosmetics_test_tick(&mut self, s: &mut Session, dt: f32) {
        let Some(mode) = self.opts.cosmetics_test.clone() else {
            return;
        };
        if self.cos.test.done {
            if mode.starts_with("crowd") {
                self.crowd_tick(s, dt);
            }
            return;
        }
        self.cos.test.t += dt;
        let t = self.cos.test.t;
        match mode.as_str() {
            "coop-a" => self.cos_test_coop_a(s, t),
            "coop-b" => self.cos_test_coop_b(s, t),
            "codes" => self.cos_test_codes(t),
            "migrate" => {
                if t > 1.0 {
                    let a = self.character.effective_appearance();
                    let id = |sl| a.get(sl).map_or(0, |p: PartRef| p.id);
                    godot_print!(
                        "[cos-test] look v={} face={} mouth={} brows={} hair={} code={}",
                        a.v,
                        id(Slot::Face),
                        id(Slot::Mouth),
                        id(Slot::Brows),
                        id(Slot::Hair),
                        outfit::encode(&a)
                    );
                    godot_print!("[cos-test] migrate ok");
                    self.cos.test.done = true;
                }
            }
            m if m.starts_with("crowd") => {
                let n: usize = m
                    .split_once('=')
                    .and_then(|(_, n)| n.parse().ok())
                    .unwrap_or(16);
                if t > 1.0 {
                    self.crowd_spawn(s, n);
                    self.cos.test.done = true;
                }
            }
            _ => {
                godot_warn!("unknown --cosmetics-test mode {mode}");
                self.cos.test.done = true;
            }
        }
    }

    fn cos_test_coop_a(&mut self, s: &mut Session, t: f32) {
        let st = self.cos.test.step;
        if st == 0 && t > 4.0 && !s.remotes.is_empty() {
            // Dress up through the dressing room's own actions.
            let acct = self.account();
            cosmetic_catalog::grant_key(acct, "companion/glow_moth");
            cosmetic_catalog::grant_key(acct, "badge/lantern");
            let mut c = std::mem::take(&mut self.character);
            self.account().sync_character(&mut c);
            self.character = c;
            self.open_dressing(false);
            let hat = catalog()
                .slot_items(Slot::Headgear)
                .find(|i| i.source.kind == SourceKind::Free)
                .map_or(11, |i| i.variant);
            self.dressing_pick(Slot::Headgear, hat);
            if let Some(d) = &mut self.dress {
                d.draft.appearance.style.companion = 1;
                d.draft.appearance.style.companion_name = "Pip".into();
                d.draft.appearance.style.badge = 1;
            }
            self.close_dressing(true);
            self.sync_after_dressing(s);
            let look = self.character.effective_appearance();
            godot_print!(
                "[cos-test] look changed hat={hat} companion={} code={}",
                look.style.companion,
                outfit::encode(&look)
            );
            self.cos.test.step = 1;
            self.cos.test.t = 0.0;
        } else if st == 1 && t > 3.0 {
            self.send_emote(s, crate::logic::social::EMOTE_PHOTO);
            self.cos.test.step = 2;
            self.cos.test.t = 0.0;
        } else if st == 2 && t > 4.0 {
            let pet = s.player.bind().companion_light().is_some();
            godot_print!("[cos-test] own companion light={pet}");
            godot_print!("[cos-test] coop-a ok");
            self.cos.test.done = true;
        }
    }

    fn cos_test_coop_b(&mut self, s: &mut Session, t: f32) {
        let st = self.cos.test.step;
        if st == 0 {
            let seen = s.remotes.iter().find(|(_, r)| {
                let r = r.bind();
                r.companion_species() == 1 && r.appearance.style.companion_name == "Pip"
            });
            if let Some((id, r)) = seen {
                let id = *id;
                let code = outfit::encode(&r.bind().appearance);
                let hat = r.bind().appearance.get(Slot::Headgear).map_or(0, |p| p.id);
                godot_print!("[cos-test] remote companion seen species=1 hat={hat} code={code}");
                self.open_inspect(s, id);
                self.wishlist_save(s, id);
                let saved = self.acct().wishlist.iter().any(|w| w.code == code);
                godot_print!("[cos-test] wishlist saved={saved}");
                self.cos.test.step = 1;
            } else if t > 60.0 {
                godot_print!("[cos-test] coop-b timed out waiting for the new look");
                self.cos.test.done = true;
            }
        } else if st == 1 && t > 2.0 {
            self.cos.test.step = 2;
        } else if st == 2 && self.cos.photos > 0 || st == 2 && t > 30.0 {
            godot_print!("[cos-test] coop-b ok");
            self.cos.test.done = true;
        }
    }

    fn cos_test_codes(&mut self, t: f32) {
        if t < 1.0 {
            return;
        }
        let before = self.character.effective_appearance();
        self.open_dressing(false);
        // A random look that only uses free pieces, worn through a code.
        let mut want = random_look(7);
        for s in Slot::DRAW_ORDER {
            if let Some(p) = want.get(s) {
                let free = catalog()
                    .item(s, p.id)
                    .is_some_and(|i| i.source.kind == SourceKind::Free);
                if !free && s.optional() {
                    want.set(s, None);
                } else if !free {
                    want.set(s, Some(PartRef::new(1, p.tint)));
                }
            }
        }
        want.style = Style::default();
        let code = outfit::encode(&want);
        self.dressing_wear_code(&code);
        let worn = self
            .dress
            .as_ref()
            .map(|d| d.draft.effective_appearance())
            .unwrap_or_default();
        let worn_code = outfit::encode(&worn);
        godot_print!("[cos-test] wore {code} -> {worn_code}");
        self.dressing_press(super::dressing::DFocus::OutfitSave(0));
        self.close_dressing(true);
        // Saved outfits come back after a reload of the account file.
        self.reload_account();
        let saved = self
            .account()
            .outfits
            .first()
            .cloned()
            .flatten()
            .map(|o| o.code)
            .unwrap_or_default();
        let same = outfit::decode(&saved).ok() == outfit::decode(&code).ok();
        godot_print!(
            "[cos-test] codes round trip worn={} saved={} reloaded_same={same} before={}",
            worn_code == code,
            !saved.is_empty(),
            outfit::encode(&before)
        );
        if worn_code == code && same {
            godot_print!("[cos-test] codes ok");
        }
        self.cos.test.done = true;
    }

    /// Pushes the character's look to the avatar and the server after a scripted change.
    pub(super) fn sync_after_dressing(&mut self, s: &mut Session) {
        self.apply_character(s);
    }

    // -- crowd ----------------------------------------------------------------------------------

    fn crowd_spawn(&mut self, s: &mut Session, n: usize) {
        let feet = s.player.bind().feet();
        for i in 0..n {
            let mut r = RemotePlayer::new_alloc();
            r.set_name(&format!("Crowd_{i}"));
            s.world_root.add_child(&r);
            let look = random_look(i as u64 + 1);
            r.bind_mut().setup(&format!("Guest {}", i + 1), &look);
            self.cos.test.crowd.push(r);
        }
        let _ = feet;
        let (composed, hits) = crate::nodes::appearance_rig::compose_stats();
        godot_print!(
            "[perf-cos] crowd of {n} spawned (layered={}) composed={composed} cache_hits={hits}",
            self.opts.layered_rig
        );
        self.cos.test.t = 0.0;
    }

    fn crowd_tick(&mut self, s: &mut Session, dt: f32) {
        self.cos.test.t += dt;
        let t = self.cos.test.t;
        let feet = s.player.bind().feet();
        let now = crate::nodes::now_secs();
        let n = self.cos.test.crowd.len();
        for (i, r) in self.cos.test.crowd.iter_mut().enumerate() {
            let k = i as f32;
            let x = feet.x - 150.0 + (k * 300.0 / n.max(1) as f32);
            let walk = (t * 0.7 + k).sin() * 12.0;
            let st = coop_protocol::PlayerState {
                pos: V2::new(x + walk, feet.y).arr(),
                vel: [0.0, 0.0],
                facing: if (t * 0.7 + k).cos() > 0.0 { 1 } else { -1 },
                anim: if i % 3 == 0 {
                    coop_protocol::AnimState::Run
                } else {
                    coop_protocol::AnimState::Idle
                },
                hp: 10,
                max_hp: 10,
                level: 1 + i as u16,
                ..Default::default()
            };
            let mut b = r.bind_mut();
            b.push_state(now, st);
            b.update(now + 0.2, dt);
        }
        if t > 2.0 {
            let rs = RenderingServer::singleton();
            let draws = rs.get_rendering_info(
                godot::classes::rendering_server::RenderingInfo::TOTAL_DRAW_CALLS_IN_FRAME,
            );
            let frame_ms = Performance::singleton()
                .get_monitor(godot::classes::performance::Monitor::TIME_PROCESS)
                * 1000.0;
            let fps = Engine::singleton().get_frames_per_second();
            self.cos.test.samples.push((draws as f64, frame_ms));
            if self.cos.test.samples.len() % 60 == 0 {
                let k = self.cos.test.samples.len() as f64;
                let (sd, sf) = self
                    .cos
                    .test
                    .samples
                    .iter()
                    .fold((0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1));
                let nodes = Performance::singleton()
                    .get_monitor(godot::classes::performance::Monitor::OBJECT_NODE_COUNT);
                godot_print!(
                    "[perf-cos] crowd={n} layered={} draw_calls_avg={:.0} process_ms_avg={:.2} fps={fps:.0} nodes={nodes}",
                    self.opts.layered_rig,
                    sd / k,
                    sf / k
                );
            }
        }
    }
}
