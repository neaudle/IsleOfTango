// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Typed commands, as a playtester would give them.
//!
//! Each part of the game keeps its own commands in a file of its own under
//! `commands/`. A file offers one `command` function that answers the words
//! it knows and returns `None` for the rest, so a new feature adds a file
//! and one line to `HANDLERS` without touching anybody else's.

mod arm;
mod bot;
mod drone;
mod driving;
mod ferry;
mod gesture;
mod hearth;
mod herd;
mod island;
mod pad;
mod panels;
mod places;
mod runs;
mod sights;
mod talk;
mod truck;
mod view;
mod wagon;
mod walls;
mod washer;
mod wear;
mod winch;
mod works;

use crate::Play;
use tango_core::rover::Controls;

/// What a command did and how many seconds to let the game run before looking.
pub type Reply = Result<(String, f32), String>;

type Handler = fn(&mut Play, &Cmd) -> Option<Reply>;

/// Asked in this order; the first to know the word answers. `places` goes
/// last: it takes anything left over as somebody's name or a place's.
const HANDLERS: &[Handler] = &[
    arm::command,
    bot::command,
    drone::command,
    driving::command,
    ferry::command,
    gesture::command,
    hearth::command,
    herd::command,
    island::command,
    pad::command,
    panels::command,
    runs::command,
    sights::command,
    talk::command,
    truck::command,
    view::command,
    wagon::command,
    walls::command,
    washer::command,
    wear::command,
    winch::command,
    works::command,
    places::command,
];

/// One typed line, split up the way every handler wants it.
pub struct Cmd<'a> {
    /// The whole line as typed.
    pub text: &'a str,
    pub words: Vec<&'a str>,
    /// The first word, in lower case.
    pub verb: String,
    /// Everything after the first word.
    pub rest: String,
}

impl<'a> Cmd<'a> {
    fn new(text: &'a str) -> Option<Self> {
        let words: Vec<&str> = text.split_whitespace().collect();
        let verb = words.first()?.to_lowercase();
        let rest = words[1..].join(" ");
        Some(Self { text, words, verb, rest })
    }

    pub fn word(&self, i: usize) -> Option<&'a str> {
        self.words.get(i).copied()
    }

    pub fn number(&self, i: usize) -> Option<f32> {
        self.words.get(i).and_then(|w| w.parse().ok())
    }
}

/// Nobody at the controls: no stand-in driver and nothing held.
fn hands_off(play: &mut Play) {
    play.driver = None;
    play.held = Controls::default();
}

pub fn command(play: &mut Play, text: &str) -> Reply {
    let cmd = Cmd::new(text).ok_or("empty command")?;
    HANDLERS.iter().find_map(|handler| handler(play, &cmd)).unwrap_or_else(|| Err(format!("no place or command called {text}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CamMode, Panel};
    use bevy::prelude::*;

    #[test]
    fn every_part_of_the_game_answers_its_own_words() {
        let mut play = Play::fresh(42);
        // One word from each file, and what it changed.
        assert!(command(&mut play, "throttle 0.5").is_ok());
        assert_eq!(play.held.throttle, 0.5);
        assert!(command(&mut play, "stop").is_ok());
        assert_eq!(play.held.throttle, 0.0);
        assert!(command(&mut play, "arm 20 10").is_ok());
        assert!(command(&mut play, "cam mount").is_ok());
        assert_eq!(play.cam, CamMode::Mount);
        assert!(command(&mut play, "cinema").is_ok());
        assert_eq!(play.cam, CamMode::Cinema);
        let report = crate::harness::report::state(&play);
        assert!(report["cinema"].is_object());
        assert!(report.get("tv").is_none());
        assert!(command(&mut play, "tv").is_err());
        assert!(command(&mut play, "cinema off").is_ok());
        assert!(command(&mut play, "look rover").is_ok());
        assert!(play.look.is_some());
        assert!(command(&mut play, "weather rain").is_ok());
        assert!(play.game.weather.forced.is_some());
        assert!(command(&mut play, "mud 0.5").is_ok());
        assert_eq!(play.game.wear.mud, 0.5);
        assert!(command(&mut play, "auklet").is_ok());
        assert!(command(&mut play, "ferry").is_ok());
        assert!(play.game.on_ferry());
        assert!(command(&mut play, "ewe").is_ok());
        assert!(command(&mut play, "minimap").is_ok());
        assert!(play.minimap);
        assert!(command(&mut play, "menu controls q f1").is_ok());
        assert_eq!(play.settings.keys.print("<Q>"), "F1");
        assert!(command(&mut play, "menu controls esc f1").is_err());
        assert!(command(&mut play, "crowd 100").is_ok());
        assert_eq!(play.game.people.len(), 100);
        assert!(command(&mut play, "crowd 50").is_err() && command(&mut play, "crowd").is_err());
        assert!(command(&mut play, "wiggle").is_ok());
        assert_eq!(play.acting.map(|(g, _)| g), Some(tango_core::gesture::Gesture::Wiggle));
    }

    #[test]
    fn leftover_words_are_a_name_or_a_place_and_nothing_else() {
        let mut play = Play::fresh(42);
        let (name, pos) = (play.game.world.places[1].name, play.game.world.places[1].pos);
        assert!(command(&mut play, name).is_ok());
        assert!(play.game.rover.pos.xz().distance(pos) < 2.0);
        assert_eq!(command(&mut play, "frobnicate now"), Err("no place or command called frobnicate now".into()));
        assert_eq!(command(&mut play, "  "), Err("empty command".into()));
    }

    #[test]
    fn the_map_takes_pins_only_while_it_is_open() {
        let mut play = Play::fresh(42);
        assert!(command(&mut play, "pin 100 100").is_err());
        assert_eq!(play.pin, None);
        play.panel = Panel::Map;
        assert!(command(&mut play, "pin 100 100").is_ok());
        assert!(play.pin.is_some());
    }
}
