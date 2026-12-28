// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A playtester's controller: `pad` and any of `ls X Y`, `rs X Y`, `lt V`,
//! `rt V`, `tap BUTTON`, `hold BUTTON`, `let BUTTON`, `sony`, `idle`, `off`
//! in one line. Sticks, triggers and held buttons stay as they are put.
//! Everything goes through the same reading as a real controller's.

use super::{Cmd, Reply};
use crate::Play;
use crate::pad::{Btn, Family, Raw};
use bevy::prelude::*;

pub fn command(play: &mut Play, cmd: &Cmd) -> Option<Reply> {
    (cmd.verb == "pad").then(|| work(play, cmd))
}

fn work(play: &mut Play, cmd: &Cmd) -> Reply {
    let mut raw = play.pad.script.unwrap_or_default();
    let mut taps = Vec::new();
    let mut words = cmd.words[1..].iter();
    fn number<'a>(words: &mut impl Iterator<Item = &'a &'a str>) -> Result<f32, String> {
        let v: f32 = words.next().and_then(|w| w.parse().ok()).ok_or("sticks and triggers need numbers")?;
        Ok(v.clamp(-1.0, 1.0))
    }
    fn button<'a>(words: &mut impl Iterator<Item = &'a &'a str>) -> Result<Btn, String> {
        words.next().and_then(|w| Btn::named(w)).ok_or("tap, hold and let need a button: a b x y lb rb view menu l3 r3 up down left right".into())
    }
    while let Some(word) = words.next() {
        match *word {
            "ls" => raw.left = Vec2::new(number(&mut words)?, number(&mut words)?),
            "rs" => raw.right = Vec2::new(number(&mut words)?, number(&mut words)?),
            "lt" => raw.lt = number(&mut words)?,
            "rt" => raw.rt = number(&mut words)?,
            // One after another, with time between to let go.
            "tap" => taps.push((button(&mut words)?, 0.1)),
            "hold" => raw.set(button(&mut words)?, true),
            "let" => raw.set(button(&mut words)?, false),
            "sony" => raw.family = Family::Sony,
            "idle" => raw = Raw { family: raw.family, ..Raw::default() },
            "off" => {
                play.pad.script = None;
                play.pad.active = false;
                play.held = default();
                return Ok(("Controller put down.".into(), 0.2));
            }
            other => return Err(format!("no such thing on the pad: {other}")),
        }
    }
    if taps.len() > 1 {
        return Err("one tap at a time".into());
    }
    play.driver = None;
    play.pad.script = Some(raw);
    play.pad.taps = taps;
    Ok((format!("Pad: {}.", cmd.rest), 0.4))
}
