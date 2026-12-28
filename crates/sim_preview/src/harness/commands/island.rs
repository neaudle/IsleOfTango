// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The island's weather and its clock.

use super::{Cmd, Reply};
use crate::Play;

pub fn command(play: &mut Play, cmd: &Cmd) -> Option<Reply> {
    Some(match cmd.verb.as_str() {
        "weather" => weather(play, cmd),
        "wait" => wait(play, cmd),
        "clock" => clock(play, cmd),
        _ => return None,
    })
}

/// A tool for looking at a kind of day: one sky over the whole map.
fn weather(play: &mut Play, cmd: &Cmd) -> Reply {
    use tango_core::weather::Sky;
    let wind = Sky::FAIR.wind;
    let word = cmd.word(1).map(|w| w.to_ascii_lowercase()).unwrap_or_default();
    let sky = match word.as_str() {
        "fair" => Some(Sky::FAIR),
        "overcast" => Some(Sky { cover: 0.85, rain: 0.0, fog: 0.0, wet: 0.0, wind: wind * 1.6 }),
        "drizzle" => Some(Sky { cover: 0.9, rain: 0.2, fog: 0.1, wet: 0.7, wind: wind * 1.4 }),
        "rain" => Some(Sky { cover: 1.0, rain: 0.8, fog: 0.2, wet: 1.0, wind: wind * 2.2 }),
        "wet" => Some(Sky { cover: 0.4, rain: 0.0, fog: 0.0, wet: 0.9, wind }),
        "fog" => Some(Sky { cover: 0.5, rain: 0.0, fog: 0.85, wet: 0.3, wind: wind * 0.4 }),
        "auto" => None,
        _ => return Err("weather fair|overcast|drizzle|rain|wet|fog|auto".into()),
    };
    play.game.force_sky(sky);
    Ok((format!("The sky is {word}."), 1.5))
}

/// What holding TAB does: the island runs on while the rover stands.
fn wait(play: &mut Play, cmd: &Cmd) -> Reply {
    if !play.game.parked() {
        return Err("the rover has to be parked to wait".into());
    }
    play.rate = 10;
    let seconds = cmd.number(1).unwrap_or(5.0).clamp(1.0, 10.0);
    Ok((format!("Let the time go by for {seconds} s at 10x."), seconds))
}

/// A tool for reaching an hour of the day: everybody is stood where their day has them.
fn clock(play: &mut Play, cmd: &Cmd) -> Reply {
    let (h, m) = (cmd.number(1).ok_or("clock needs HOUR [MINUTE]")?, cmd.number(2).unwrap_or(0.0));
    let day = (play.game.clock / 86_400.0).floor();
    let mut clock = day * 86_400.0 + (h as f64 * 60.0 + m as f64) * 60.0;
    if clock < play.game.clock {
        clock += 86_400.0;
    }
    play.game.clock = clock;
    play.game.sail();
    tango_core::people::settle(&mut play.game.people, &play.game.errands, &play.game.world, clock);
    play.game.look_up();
    let minute = play.game.minute_of_day();
    if let Some(flock) = &mut play.game.flock {
        flock.settle(&play.game.world, minute);
    }
    Ok((format!("The island clock now reads {}.", crate::hud::clock_text(play)), 0.5))
}
