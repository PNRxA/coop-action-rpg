//! The compendium's page of mini-bosses and rare foes: a portrait from the sheet (its shape until one
//! is beaten), where it is to be found, what is said of it until then, and what it brings.

use godot::classes::{AtlasTexture, ImageTexture, Texture2D};
use godot::prelude::*;

use super::Game;
use super::station::{Entry, Key};
use crate::logic::enemy_ai::{EnemyDef, enemy_def};
use crate::logic::minis;
use crate::nodes::sheet_sprite::{self, ENEMIES_MANIFEST};
use crate::nodes::theme;

/// A frame's outline filled in one colour.
fn shape(sheet: &Gd<Texture2D>, at: Rect2i) -> Option<Gd<Texture2D>> {
    let mut img = sheet.get_image()?;
    if img.is_compressed() {
        img.decompress();
    }
    let mut img = img.get_region(at)?;
    img.convert(godot::classes::image::Format::RGBA8);
    for y in 0..at.size.y {
        for x in 0..at.size.x {
            if img.get_pixel(x, y).a > 0.3 {
                img.set_pixel(x, y, theme::COL_IRON_DARK);
            }
        }
    }
    Some(ImageTexture::create_from_image(&img)?.upcast())
}

/// A biome in the words of the map.
fn land(biome: &str) -> &'static str {
    match biome {
        "ruins" => "Mossy Ruins",
        "crystal" => "Crystal Caverns",
        "foundry" => "Cinderworks",
        "gale" => "Galewell",
        "tide" => "Slackwater",
        "eaves" => "Eaves",
        _ => "Plumbless",
    }
}

impl Game {
    /// The portrait of a mini-boss or a rare foe: how it is found (asleep, or as it stands), and only
    /// its shape until one is beaten.
    pub(super) fn named_picture(&self, key: &Key) -> Option<Gd<Texture2D>> {
        if let Key::NamedGear(id) = key {
            return self.named_gear_picture(*id);
        }
        let Key::Named(id) = key else {
            return None;
        };
        let def = enemy_def(*id);
        let sheets = sheet_sprite::manifest(ENEMIES_MANIFEST);
        let sheet = sheets.get(&def.sprite)?;
        let row = ["rest", "idle"]
            .iter()
            .find_map(|a| sheet.animations.get(*a))?
            .row;
        let [w, h] = sheet.cell.map(|v| v as i32);
        let at = Rect2i::new(Vector2i::new(0, row as i32 * h), Vector2i::new(w, h));
        let tex = sheet_sprite::texture(&sheet.sheet)?;
        if self.acct().compendium.kills_of(&def.key) == 0 {
            return shape(&tex, at);
        }
        let mut cut = AtlasTexture::new_gd();
        cut.set_atlas(&tex);
        cut.set_region(at.to_rect2());
        Some(cut.upcast())
    }

    pub(super) fn named_entries(&self, out: &mut Vec<Entry>) {
        let seen = &self.acct().compendium;
        let row = |d: &'static EnemyDef| {
            let n = seen.kills_of(&d.key);
            let e = Entry::new(
                Key::Named(d.id),
                if n > 0 { d.name.as_str() } else { "???" },
                if n > 0 {
                    n.to_string()
                } else {
                    "not found yet".into()
                },
            );
            if n > 0 { e } else { e.color(theme::dim()) }
        };
        out.push(Entry::header(format!(
            "Mini-bosses beaten {}/{}",
            seen.minis.len(),
            minis::mini_kinds().count()
        )));
        out.extend(minis::mini_kinds().map(row));
        out.push(Entry::header(format!(
            "Rare foes caught {}/{}",
            seen.rares.len(),
            minis::rare_kinds().count()
        )));
        out.extend(minis::rare_kinds().map(row));
    }

    pub(super) fn named_lines(&self, id: u16) -> Vec<(String, Color)> {
        let def = enemy_def(id);
        let c = &self.character;
        let n = self.acct().compendium.kills_of(&def.key);
        let mut out = vec![(
            if n > 0 {
                def.name.clone()
            } else {
                "???".into()
            },
            theme::COL_ACCENT,
        )];
        let mut say = |t: String, col| out.push((t, col));
        if let Some(r) = &def.ai.rare {
            say(format!("Rare foe of the {}", land(&r.biome)), theme::dim());
        } else {
            let world = self.session.as_ref().map(|s| &s.zone.world);
            let homes = world.map(|w| minis::homes(w)).unwrap_or_default();
            let zone = homes
                .iter()
                .find(|(d, ..)| d.id == id)
                .and_then(|(_, z, _)| {
                    let known = n > 0 || self.acct().compendium.zones.contains(*z);
                    let name = world?.zone(z)?.name.clone();
                    Some(if known {
                        format!("{name} (level {})", crate::logic::dusk::foe_level(z))
                    } else {
                        "Somewhere you haven't been".to_owned()
                    })
                });
            say(zone.unwrap_or_else(|| "Mini-boss".into()), theme::dim());
        }
        if n == 0 {
            let hint = minis::hint_of(def);
            say(
                if def.is_rare() {
                    format!("What gives it away: {hint}.")
                } else {
                    hint.to_owned()
                },
                theme::text(),
            );
            if def.is_rare() {
                say(
                    "It stands in for an ordinary foe now and then.".into(),
                    theme::dim(),
                );
            } else {
                say(
                    "It never strikes first. A rest wakes it whole.".into(),
                    theme::dim(),
                );
            }
            return out;
        }
        say(format!("Beaten: {n}"), theme::text());
        let (what, mine) = if def.is_rare() {
            (minis::find_of(&def.key).map(minis::Find::describe), true)
        } else {
            (
                minis::reward_of(&def.key).map(minis::Reward::describe),
                c.minis_beaten.contains_key(&def.key),
            )
        };
        if let Some(w) = what {
            say(format!("First win: {w}"), theme::text());
        }
        if !mine {
            say("Not beaten by this character yet.".into(), theme::dim());
        }
        out
    }
}
