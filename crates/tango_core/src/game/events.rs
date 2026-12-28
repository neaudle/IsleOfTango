// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A single ordered stream, including events raised between simulation steps.
//! Each feature defines its own variants and decides what goes in the ledger.
//! These are transient. Only the resulting deeds are saved.

mod exploration;
mod motion;
mod service;
mod cargo;
mod people;
mod bot;
mod ferry;
mod flock;
mod wall;

pub use exploration::ExplorationEvent;
pub use motion::MotionEvent;
pub use service::ServiceEvent;
pub use cargo::CargoEvent;
pub use people::PeopleEvent;
pub use bot::BotEvent;
pub use ferry::FerryEvent;
pub use flock::FlockEvent;
pub use wall::WallEvent;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Exploration(ExplorationEvent),
    Motion(MotionEvent),
    Service(ServiceEvent),
    Cargo(CargoEvent),
    People(PeopleEvent),
    Bot(BotEvent),
    Ferry(FerryEvent),
    Flock(FlockEvent),
    Wall(WallEvent),
}
