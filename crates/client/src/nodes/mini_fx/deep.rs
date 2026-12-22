//! What is drawn around the mini-bosses of the Slackwater and the Plumbless alone.

use godot::classes::Node2D;
use godot::prelude::*;

use super::Extra;
use crate::logic::enemy_ai::defs::Own;

pub fn extra(_own: Own, _parent: &mut Gd<Node2D>) -> Option<Box<dyn Extra>> {
    None
}
