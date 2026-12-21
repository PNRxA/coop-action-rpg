//! Profession tree bonuses: effects that only make sense for the skill whose tree holds the node
//! (`yield_pct` in the Delving tree means more ore, in the Hearthcraft tree more portions).
//! They live in the shared bonus aggregate (`kit::relic::Bonuses::prof`), keyed by skill id.

use crate::logic::kit::data::EffectKind;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ProfBonus {
    /// Chance of one extra unit (gathering) / one extra output (crafting), percent.
    pub yield_pct: i32,
    /// Wider timing windows (mini-games, the crafting focus hit), percent.
    pub window_pct: i32,
    /// Rare finds (gems, trinkets, rarer catches), percent.
    pub rare_find_pct: i32,
    /// This skill's nodes grow back sooner, percent.
    pub respawn_pct: i32,
    /// Extra chance (points) that a respawned node is rich.
    pub rich_chance_pct: i32,
    /// Chance of a fine result without a perfect focus hit, percent.
    pub quality_pct: i32,
    /// Chance not to use up one input when crafting, percent.
    pub input_save_pct: i32,
    /// Meals / coatings made with this skill last longer, percent.
    pub buff_secs_pct: i32,
    /// Meals / coatings / bombs made with this skill are stronger, percent.
    pub buff_power_pct: i32,
}

impl ProfBonus {
    /// Whether `kind` is one of the per-skill profession effects.
    pub fn handles(kind: EffectKind) -> bool {
        matches!(
            kind,
            EffectKind::YieldPct
                | EffectKind::WindowPct
                | EffectKind::RareFindPct
                | EffectKind::RespawnPct
                | EffectKind::RichChancePct
                | EffectKind::QualityPct
                | EffectKind::InputSavePct
                | EffectKind::BuffSecsPct
                | EffectKind::BuffPowerPct
        )
    }

    pub fn add(&mut self, kind: EffectKind, v: i32) {
        let f = match kind {
            EffectKind::YieldPct => &mut self.yield_pct,
            EffectKind::WindowPct => &mut self.window_pct,
            EffectKind::RareFindPct => &mut self.rare_find_pct,
            EffectKind::RespawnPct => &mut self.respawn_pct,
            EffectKind::RichChancePct => &mut self.rich_chance_pct,
            EffectKind::QualityPct => &mut self.quality_pct,
            EffectKind::InputSavePct => &mut self.input_save_pct,
            EffectKind::BuffSecsPct => &mut self.buff_secs_pct,
            EffectKind::BuffPowerPct => &mut self.buff_power_pct,
            _ => return,
        };
        *f += v;
    }

    pub fn merged(mut self, o: &ProfBonus) -> Self {
        self.yield_pct += o.yield_pct;
        self.window_pct += o.window_pct;
        self.rare_find_pct += o.rare_find_pct;
        self.respawn_pct += o.respawn_pct;
        self.rich_chance_pct += o.rich_chance_pct;
        self.quality_pct += o.quality_pct;
        self.input_save_pct += o.input_save_pct;
        self.buff_secs_pct += o.buff_secs_pct;
        self.buff_power_pct += o.buff_power_pct;
        self
    }

    /// Caps so stacking can't break anything.
    pub fn clamped(mut self) -> Self {
        self.yield_pct = self.yield_pct.clamp(0, 100);
        self.window_pct = self.window_pct.clamp(0, 80);
        self.rare_find_pct = self.rare_find_pct.clamp(0, 300);
        self.respawn_pct = self.respawn_pct.clamp(0, 60);
        self.rich_chance_pct = self.rich_chance_pct.clamp(0, 40);
        self.quality_pct = self.quality_pct.clamp(0, 90);
        self.input_save_pct = self.input_save_pct.clamp(0, 50);
        self.buff_secs_pct = self.buff_secs_pct.clamp(0, 100);
        self.buff_power_pct = self.buff_power_pct.clamp(0, 50);
        self
    }
}

/// Player-facing text of a profession effect (`v` already times the ranks).
pub fn describe(kind: EffectKind, v: i32) -> Option<String> {
    Some(match kind {
        EffectKind::YieldPct => format!("{v}% chance of one more"),
        EffectKind::WindowPct => format!("{v:+}% wider timing windows"),
        EffectKind::RareFindPct => format!("{v:+}% rare finds"),
        EffectKind::RespawnPct => format!("-{v}% regrow time"),
        EffectKind::RichChancePct => format!("{v:+}% chance of rich nodes"),
        EffectKind::QualityPct => format!("{v}% chance of a fine batch"),
        EffectKind::InputSavePct => format!("{v}% chance to save an ingredient"),
        EffectKind::BuffSecsPct => format!("{v:+}% buff duration"),
        EffectKind::BuffPowerPct => format!("{v:+}% buff strength"),
        _ => return None,
    })
}
