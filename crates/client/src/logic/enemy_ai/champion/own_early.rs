//! What only the mini-bosses of the Mossy Ruins and the Crystal Caverns have (docs/MINIBOSSES.md, "Only its own").

use super::super::defs::Own;
use super::own::Hooks;

pub(super) fn hooks(_own: Own) -> Option<&'static dyn Hooks> {
    None
}
