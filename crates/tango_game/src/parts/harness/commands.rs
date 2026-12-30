// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Typed commands, as a playtester would give them.
mod rover;
mod view;

use crate::Play;

/// What a command did and how many seconds to let the game run before looking.
pub type Reply = Result<(String, f32), String>;


/// One typed command.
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


pub fn command(play: &mut Play, text: &str) -> Reply {
    let cmd = Cmd::new(text).ok_or("empty command")?;
    rover::command(play, &cmd).or_else(|| view::command(play, &cmd)).unwrap_or_else(|| Err(format!("unknown command {text}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::CamMode;

    #[test]
    fn camera_commands() {
        let mut play = Play::fresh(42);
        assert!(command(&mut play, "cam mount").is_ok());
        assert_eq!(play.cam, CamMode::Mount);
        assert!(command(&mut play, "cinema").is_ok());
        assert_eq!(play.cam, CamMode::Cinema);
        let report = crate::harness::report::state(&play);
        assert!(report["cinema"].is_object());
        assert!(command(&mut play, "cinema off").is_ok());
    }
}
