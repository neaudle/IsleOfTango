// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The map, the pause and the save.

use super::{Cmd, Reply};
use crate::input::keys::named;
use crate::{Page, Panel, Play};
use bevy::prelude::*;

pub fn command(play: &mut Play, cmd: &Cmd) -> Option<Reply> {
    Some(match cmd.verb.as_str() {
        "flag" => flag(play, cmd),
        "map" => map(play, cmd),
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

/// `map` opens it, and `map X Z METRES` on a piece that many metres across.
fn map(play: &mut Play, cmd: &Cmd) -> Reply {
    if let (Some(x), Some(z), Some(across)) = (cmd.number(1), cmd.number(2), cmd.number(3)) {
        play.chart.show(Vec2::new(x, z), across);
    }
    play.panel = Panel::Map;
    Ok(("Map opened.".into(), 1.5))
}

/// `flag X Z` clicks the map there, open or not. `flag off` takes it up.
fn flag(play: &mut Play, cmd: &Cmd) -> Reply {
    if cmd.word(1) == Some("off") {
        play.plant_flag(None);
        return Ok(("No flag.".into(), 0.2));
    }
    let (Some(x), Some(z)) = (cmd.number(1), cmd.number(2)) else { return Err("flag X Z, or flag off".into()) };
    if !(0.0..=tango_core::world::WORLD_W).contains(&x) || !(0.0..=tango_core::world::WORLD_D).contains(&z) {
        return Err("Outside the chart".into());
    }
    crate::hud::flag_at(play, Vec2::new(x, z));
    Ok((play.way.as_ref().map_or("No flag.".into(), |way| format!("Flag at {}: {}.", way.flag, way.words())), 0.5))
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
