// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The player's hands at the bench, and what its buttons are called. The keys
//! come from `binds` like any others. The mouse, B, the D-pad and Escape stay put.
use super::*;
use crate::binds::{self, Held};
use crate::pad::Btn;
use std::ops::Range;

pub struct Hands<'a> {
    pub on: Held<'a>,
    /// Escape or Menu.
    pub esc: bool,
    /// The mouse was moved this frame.
    pub moved: bool,
    pub scroll: f32,
    pub window: Option<&'a Window>,
}

impl Workshop {
    /// A frame of the bench. False once the player has walked away from it.
    pub fn hands(&mut self, game: &mut Game, h: Hands) -> bool {
        let on = h.on;
        if h.esc || on.pad.tapped(Btn::B) || on.mouse.just_pressed(MouseButton::Right) {
            return self.cancel();
        }
        let (click, release) = (on.mouse.just_pressed(MouseButton::Left), on.mouse.just_released(MouseButton::Left));
        if self.drag.is_some() || self.orbit_from.is_some() {
            if on.tapped(Act::TurnLeft) { self.turn(-1); }
            if on.tapped(Act::TurnRight) { self.turn(1); }
            if let Some(w) = h.window && (release || h.moved || !on.mouse.pressed(MouseButton::Left)) {
                self.pointer(game,w,false,release || !on.mouse.pressed(MouseButton::Left));
            }
            return true;
        }
        let step = |act, button| i32::from(on.tapped(act) || on.pad.tapped(button));
        let dx = step(Act::Right, Btn::Right) - step(Act::Left, Btn::Left);
        let dy = step(Act::Back, Btn::Down) - step(Act::Ahead, Btn::Up);
        if !self.roadside && on.tapped(Act::Builds) {
            self.toggle_builds(game);
        } else if !self.roadside && on.tapped(Act::Trade) {
            self.toggle_moves(game);
        } else if !self.roadside && on.tapped(Act::Pack) {
            self.toggle_pack(game);
        } else if !self.roadside && on.tapped(Act::Socket) {
            self.toggle_setup(game);
        } else if on.tapped(Act::TurnLeft) {
            self.turn(-1);
        } else if on.tapped(Act::TurnRight) {
            self.turn(1);
        } else if on.tapped(Act::Undo) {
            self.undo(game);
        } else if !self.roadside && on.tapped(Act::Stow) {
            self.store(game);
        } else if dx != 0 {
            self.navigate(game, dx, 0);
        } else if dy != 0 {
            self.navigate(game, 0, dy);
        } else if h.scroll != 0.0 || on.mouse.just_pressed(MouseButton::Middle) {
            self.cycle(game, if h.scroll > 0.0 { -1 } else { 1 });
        } else if on.tapped(Act::Fit) {
            self.apply(game);
        } else if (Held { place: binds::WHEEL, ..on }).tapped(Act::Hitch) {
            // What opened it puts it away, unless the player has given it other work here.
            return self.cancel();
        } else if (click || release || h.moved)
            && let Some(w) = h.window
            && self.pointer(game, w, click, release)
        {
            self.apply(game);
        }
        true
    }
}

/// What to press for these, as `WASD`, `Q E` or `Up Down`. Empty if nothing does one of them.
pub(super) fn keyed(play: &Play, acts: &[Act]) -> String {
    let (binds, by_pad) = (&play.menu.binds, play.by_pad);
    if acts.iter().any(|&act| !binds.has(act, by_pad)) {
        return String::new();
    }
    let words: Vec<_> = acts.iter().map(|&act| binds.word(act, by_pad, play.menu.family)).collect();
    words.join(if words.len() > 2 && words.iter().all(|w| w.len() == 1) { "" } else { " " })
}

/// What moves about.
pub(super) fn steps(play: &Play) -> String {
    if play.by_pad { "D-pad".into() } else { keyed(play, &[Act::Ahead, Act::Left, Act::Back, Act::Right]) }
}

pub(super) fn leaving(play: &Play) -> String {
    if play.by_pad { binds::in_words(Btn::B.name(play.menu.family)) } else { "Esc".into() }
}

pub(super) fn turning(play: &Play) -> (String, &'static str) {
    (keyed(play, &[Act::TurnLeft, Act::TurnRight]), "turn")
}

/// The key and what it does, or only what it does if there is no room for both.
pub(super) fn fitting_key(play: &Play, act: Act, does: &str, room: usize) -> String {
    let key = keyed(play, &[act]);
    let both = ["  ", " "].map(|gap| format!("{key}{gap}{does}"));
    both.into_iter().find(|words| !key.is_empty() && width(words) <= room).unwrap_or_else(|| does.into())
}

/// A button along the top, which can be clicked as well.
pub(super) fn chip(sheet: &mut Sheet, play: &Play, x: Range<usize>, act: Act, does: &str) {
    let words = fitting_key(play, act, does, x.len() - 6);
    sheet.fill(x.clone(), 7..27, AMBER);
    write(sheet, &words, x.start + (x.len() - width(&words)) / 2, 14, DARK);
}

/// Along the foot, what matters most first, as many as there is room for.
pub(super) fn foot(sheet: &mut Sheet, all: &[(String, &str)]) {
    let mut x = 12;
    for (key, does) in all.iter().filter(|(key, _)| !key.is_empty()) {
        let words = format!("{key} {does}");
        if x + width(&words) > W - 12 {
            break;
        }
        write(sheet, &words, x, 267, PAPER);
        x += width(&words) + 18;
    }
}
