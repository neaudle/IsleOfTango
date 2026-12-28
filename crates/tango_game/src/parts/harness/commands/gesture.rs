// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rover's body language, made with the same jabs at the throttle,
//! the wheel and the lamp switch a player would give.

use super::{Cmd, Reply, hands_off};
use crate::Play;
use tango_core::gesture::Gesture;

pub fn command(play: &mut Play, cmd: &Cmd) -> Option<Reply> {
    let (gesture, said) = match cmd.verb.as_str() {
        "nod" => (Gesture::Nod, "Jabbing the throttle forward and back."),
        "wiggle" => (Gesture::Wiggle, "Swinging the wheel left and right."),
        "flash" => (Gesture::Flash, "Flicking the lamp switch twice."),
        _ => return None,
    };
    hands_off(play);
    play.acting = Some((gesture, 0.0));
    Some(Ok((said.into(), 2.0)))
}
