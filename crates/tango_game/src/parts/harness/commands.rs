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
mod driving;
mod pad;
mod panels;
mod view;

use crate::Play;
use tango_core::rover::Controls;

/// What a command did and how many seconds to let the game run before looking.
pub type Reply = Result<(String, f32), String>;

type Handler = fn(&mut Play, &Cmd) -> Option<Reply>;

const HANDLERS: &[Handler] = &[
    arm::command,
    driving::command,
    pad::command,
    panels::command,
    view::command,
];

/// One typed line, split up the way every handler wants it.
pub struct Cmd<'a> {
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
        Some(Self { words, verb, rest })
    }

    pub fn word(&self, i: usize) -> Option<&'a str> {
        self.words.get(i).copied()
    }

    pub fn number(&self, i: usize) -> Option<f32> {
        self.words.get(i).and_then(|w| w.parse().ok())
    }
}

/// Nobody at the controls: nothing held.
fn hands_off(play: &mut Play) {
    play.held = Controls::default();
}

pub fn command(play: &mut Play, text: &str) -> Reply {
    let cmd = Cmd::new(text).ok_or("empty command")?;
    HANDLERS.iter().find_map(|handler| handler(play, &cmd)).unwrap_or_else(|| Err(format!("unknown command {text}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::CamMode;
    use bevy::prelude::*;

    #[test]
    fn controls_and_camera_commands() {
        let mut play = Play::fresh(42);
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
        assert!(command(&mut play, "menu settings q f1").is_ok());
        assert_eq!(play.settings.keys.print("<Q>"), "F1");
        assert!(command(&mut play, "menu settings esc f1").is_err());
    }

    #[test]
    fn a_flag_goes_down_and_comes_up_again() {
        let mut play = Play::fresh(42);
        assert!(command(&mut play, "flag 100").is_err() && command(&mut play, "flag -5 100").is_err());
        assert!(command(&mut play, "flag 2700 1700").is_ok());
        assert!(play.way.as_ref().is_some_and(|way| way.flag == Vec2::new(2700.0, 1700.0)));
        assert!(command(&mut play, "flag off").is_ok());
        assert!(play.way.is_none());
    }
}
