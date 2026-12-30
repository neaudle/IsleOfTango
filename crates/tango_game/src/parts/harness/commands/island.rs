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
        "skiff" => skiff(play),
        "crowd" => crowd(play, cmd),
        // The same yard in the game that is up, round whatever it is driving.
        "yard" => {
            crate::workbench::test_yard(play);
            Ok(("Every part is in the stores at Tern Holm.".into(), 0.6))
        }
        "workshop" => {
            play.go(crate::play::Exit::Game(None));
            if let Some(error) = &play.storage_error {
                return Some(Err(error.clone()));
            }
            crate::workbench::test_yard(play);
            Ok(("Fresh workshop at Tern Holm.".into(), 0.6))
        }
        // What New Game on the menu does.
        "opening" => {
            play.go(crate::play::Exit::Game(None));
            if let Some(error) = &play.storage_error {
                return Some(Err(error.clone()));
            }
            Ok(("A new game, in the depot workshop.".into(), 0.6))
        }
        _ => return None,
    })
}

/// A tool for timing the game with more people in it than live here yet.
fn crowd(play: &mut Play, cmd: &Cmd) -> Reply {
    let n = cmd.word(1).and_then(|w| w.parse::<usize>().ok()).filter(|n| (1..=500).contains(n)).ok_or("crowd takes how many people there should be, up to 500")?;
    let here = play.game.people.len();
    if n <= here {
        return Err(format!("{here} people live here already"));
    }
    tango_core::people::crowd::fill(&mut play.game, n);
    Ok((format!("{n} people on the islands. {} of them are made up.", n - here), 1.0))
}

/// A tool for reaching the day Tove's skiff floats: her paint is on and
/// long dry, and her paddle is back. She does the rest in her own time.
fn skiff(play: &mut Play) -> Reply {
    use tango_core::island::{PADDLE_ERRAND, PAINT_ERRAND};
    let then = play.game.clock - 6.0 * 3600.0;
    for e in [PAINT_ERRAND, PADDLE_ERRAND] {
        let errand = play.game.errands.get_mut(e).ok_or("no such errand on this island")?;
        errand.stage = tango_core::people::Stage::Done;
        errand.progress = 1.0;
        errand.known = true;
        errand.delivered.get_or_insert(then);
        errand.finished.get_or_insert(then);
    }
    Ok(("The skiff has its paint and its paddle. It goes in the water in daylight, when the rover is not beside it.".into(), 1.0))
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

/// What the WAIT tool does: the island runs on until a time by itself.
fn wait(play: &mut Play, cmd: &Cmd) -> Reply {
    if !play.game.parked() {
        return Err("the rover has to be parked to wait".into());
    }
    if cmd.rest == "dial" {
        crate::waiting::show_dial(play);
        return Ok(("The dial is up.".into(), 0.3));
    }
    let until = if cmd.rest.is_empty() {
        crate::waiting::target(play)
    } else if let Some(hours) = cmd.number(1) {
        play.game.clock + hours.clamp(0.05, 24.0) as f64 * 3600.0
    } else {
        let asked = cmd.rest.to_uppercase();
        let all = crate::waiting::moments(play);
        let names = || all.iter().map(|m| m.1.to_lowercase()).collect::<Vec<_>>().join(", ");
        all.iter().find(|m| m.1 == asked).ok_or_else(|| format!("wait HOURS, or for one of: {}", names()))?.0
    };
    let hours = (until - play.game.clock) / 3600.0;
    crate::waiting::begin(play, Some(until));
    // Gathering way and easing off again take about three seconds between them.
    Ok((format!("Waiting {} until {}.", crate::waiting::span(hours * 3600.0), crate::waiting::hhmm(until)), 3.5 + hours as f32 * 0.65))
}

/// A tool for reaching an hour of the day: everybody is stood where their day has them.
fn clock(play: &mut Play, cmd: &Cmd) -> Reply {
    let (h, m) = (cmd.number(1).ok_or("clock needs HOUR [MINUTE]")?, cmd.number(2).unwrap_or(0.0));
    let day = (play.game.clock / 86_400.0).floor();
    let mut clock = day * 86_400.0 + (h as f64 * 60.0 + m as f64) * 60.0;
    if clock < play.game.clock {
        clock += 86_400.0;
    }
    set_clock(play, clock);
    Ok((format!("The island clock now reads {}.", crate::hud::clock_text(play)), 0.5))
}

pub(super) fn set_clock(play: &mut Play, clock: f64) {
    play.game.clock = clock;
    play.game.sail();
    tango_core::people::settle(&mut play.game.people, &play.game.errands, &play.game.world, clock);
    play.game.look_up();
    let minute = play.game.minute_of_day();
    if let Some(flock) = &mut play.game.flock {
        flock.settle(&play.game.world, minute);
    }
}
