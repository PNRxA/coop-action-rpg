//! What only the mini-bosses of the Cinderworks and the Galewell have (docs/MINIBOSSES.md, "Only its own").

mod foundry;
mod gale;

pub use foundry::{BLOW_REACH, POOL_LIFE, blow, door_open, pool_width, pressure};
pub use gale::{HANDS, STRING, WARD, by_banner, hands_shown, hands_there, peg, planted, wind};

use super::super::defs::Own;
use super::own::Hooks;

pub(super) fn hooks(own: Own) -> Option<&'static dyn Hooks> {
    Some(match own {
        Own::Pressure => &foundry::Pressure,
        Own::Pools => &foundry::Pools,
        Own::Blow => &foundry::Blow,
        Own::Locked => &foundry::Locked,
        Own::Rail => &foundry::Rail,
        Own::String => &gale::Tether,
        Own::Vane => &gale::Vane,
        Own::Sequence => &gale::Sequence,
        Own::Banner => &gale::Banner,
        Own::Breath => &gale::Breath,
        Own::Hands => &gale::Hands,
        _ => return None,
    })
}
