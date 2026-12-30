// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Tools for what the rover's body shows.

use super::{Cmd, Reply};
use crate::Play;

pub fn command(play: &mut Play, cmd: &Cmd) -> Option<Reply> {
    match cmd.verb.as_str() {
        "keepsakes" => {
            // Everything anybody could have given it.
            for what in tango_core::wear::KEEPSAKES {
                if !play.game.wear.has(what) {
                    play.game.wear.gifts.push(tango_core::wear::Gift { what, t: play.game.clock });
                }
            }
            Some(Ok(("The rover wears every keepsake.".into(), 0.2)))
        }
        "mud" => Some(mud(play, cmd)),
        // In the depot's bay, with the parts sheet up.
        "bay" => {
            super::hands_off(play);
            let game = &mut play.game;
            let (at, heading) = game.world.plots.halls.first().map(|h| (h.out(tango_core::glam::Vec2::new(0.0, 0.6)), std::f32::consts::PI - h.yaw))?;
            game.place_rover(at, heading);
            game.tick(&Default::default(), 0.25);
            Some(Ok(("In the depot's bay.".into(), 1.0)))
        }
        // `rig front-shafts hot-motor` fits those for nothing, `rig` none.
        "rig" => {
            let parts: Option<Vec<_>> = cmd.words[1..].iter().map(|k| tango_core::kit::part(k)).collect();
            Some(parts.ok_or("rig [front-shafts] [balloon-tyres] [long-rails] [hot-motor]".into()).map(|parts| {
                play.game.rig(&parts);
                (format!("Fitted: {}.", cmd.rest), 1.0)
            }))
        }
        // So much in the depot's stores book.
        "credit" => Some(cmd.number(1).ok_or("credit needs an amount".into()).map(|n| {
            play.game.stores.credit = n.max(0.0) as u32;
            (format!("{} in the stores book.", play.game.stores.credit), 0.1)
        })),
        _ => None,
    }
}

/// This much road dirt on the rover, 0 clean to 1 caked.
fn mud(play: &mut Play, cmd: &Cmd) -> Reply {
    let mud = cmd.number(1).ok_or("mud needs an amount from 0 to 1")?.clamp(0.0, 1.0);
    play.game.wear.mud = mud;
    Ok((format!("Mud set to {mud:.2}."), 0.2))
}
