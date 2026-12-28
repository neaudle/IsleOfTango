// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Which of the things that happen are worth a line across the top of the
//! screen, and what the line says. Most are left to be seen.

use crate::Play;
use tango_core::game::Event;

pub fn announce(play: &mut Play, event: Event) {
    match event {
        Event::Exploration(event) => exploration::announce(play, event),
        Event::Motion(event) => motion::announce(play, event),
        Event::Service(event) => service::announce(play, event),
        Event::Cargo(event) => cargo::announce(play, event),
        Event::People(event) => people::announce(play, event),
        Event::Bot(event) => bot::announce(play, event),
        Event::Ferry(event) => ferry::announce(play, event),
        Event::Flock(event) => flock::announce(play, event),
        Event::Wall(event) => wall::announce(play, event),
    }
}

mod exploration;
mod motion;
mod service;
mod cargo;
mod people;
mod bot;
mod ferry;
mod flock;
mod wall;
