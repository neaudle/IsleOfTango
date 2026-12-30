// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Pause and the save.

use super::{Cmd, Reply};
use crate::input::keys::named;
use crate::{Page, Panel, Play};

pub fn command(play: &mut Play, cmd: &Cmd) -> Option<Reply> {
    Some(match cmd.verb.as_str() {
        "close" => {
            play.panel = Panel::None;
            Ok(("Panel closed.".into(), 0.3))
        }
        "pause" => {
            play.paused = true;
            Ok(("Paused.".into(), 0.2))
        }
        "resume" => {
            play.paused = false;
            Ok(("Resumed.".into(), 0.2))
        }
        "save" => save(play),
        // Work the menu itself with the pad.
        "title" => {
            play.open_title();
            Ok(("The title screen.".into(), 1.0))
        }
        "menu" => menu(play, cmd),
        _ => return None,
    })
}

fn menu(play: &mut Play, cmd: &Cmd) -> Reply {
    play.page = match cmd.rest.as_str() {
        "" => Page::Top,
        "settings" => Page::Settings(None),
        "load" => {
            play.list_games();
            std::mem::take(&mut play.page)
        }
        _ if cmd.word(1) == Some("settings") => controls(play, cmd)?,
        _ => return Err("menu [load|settings [KEY [KEY]]]".into()),
    };
    play.paused = !play.title;
    play.panel = Panel::Menu;
    Ok(("Menu open.".into(), 0.5))
}

/// `settings Q` waits to be shown a key for it, and `settings Q F9` shows it one.
fn controls(play: &mut Play, cmd: &Cmd) -> Result<Page, String> {
    let key = |i| cmd.word(i).and_then(|name| named(&name.to_uppercase()));
    let control = key(2).ok_or("no key by that name")?;
    if cmd.word(3).is_none() {
        return Ok(Page::Settings(Some(control)));
    }
    let mut keys = play.settings.keys;
    if !keys.put(control, key(3).ok_or("no key by that name")?) {
        return Err("that is not a control that moves".into());
    }
    play.set(crate::settings::Settings { keys, ..play.settings });
    Ok(Page::Settings(None))
}

fn save(play: &mut Play) -> Reply {
    play.finish_save(true);
    let slot = play.slot.as_mut().ok_or("No playtest save folder")?;
    slot.save(&play.game)?;
    if !slot.load(&mut play.game)? {
        return Err("Playtest save disappeared".into());
    }
    play.saved = Some(play.game.clock);
    Ok(("Saved and reloaded in place.".into(), 0.5))
}
