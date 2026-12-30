// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The Slack Tide, the one house in Saltgrass everybody has the run of. It
//! is a home like the rest, laid out by [`rooms`] and lived in by whoever
//! keeps it, with a bar along the back and two long tables.
//!
//! Going there is a stretch of somebody's day like any other: a spot on its
//! front step with [`Act::Drink`] there. Whoever comes to such a spot goes
//! in, takes the first free place, and keeps it until their evening is over.

use super::rooms::Place;
use super::*;
use crate::world::{Look, Obstacle};

pub const NAME: &str = "the Slack Tide";
/// The paint number that marks it out. No other house is given it.
pub const TINT: u8 = 9;
/// When whoever keeps it stands behind the bar, island minutes.
pub const OPEN: (f32, f32) = (17.0 * 60.0, 23.0 * 60.0);
/// Places at the bar.
const BAR: u8 = 4;
/// Every place there is for a visitor, in the order they are taken.
const PLACES: [Place; 14] = {
    use Place::*;
    [Table(0), Bar(1), Table(7), Table(2), Bar(2), Table(5), Table(1), Settee(0), Table(6), Bar(0), Table(3), Table(4), Settee(1), Bar(3)]
};
/// The bar: half its top and how high that is, and the middle of it.
pub const COUNTER: Vec3 = Vec3::new(2.2, 1.12, 0.26);
pub const COUNTER_AT: Vec2 = Vec2::new(-2.4, -2.15);
/// The way round the end of it.
const GATE: Vec2 = Vec2::new(0.35, -2.95);

pub fn is(ob: &Obstacle) -> bool {
    ob.look == Look::House && ob.tint == TINT
}

/// Which of the world's obstacles it is, on an island that has one.
pub fn find(world: &World) -> Option<usize> {
    world.obstacles.iter().position(is)
}

/// Stood at the bar, or behind it: how far along.
fn along(n: u8) -> f32 {
    -3.95 + 1.15 * n.min(BAR - 1) as f32
}

/// Feet, facing and where to come from, for the places only this house has.
pub(super) fn spot(place: Place) -> Option<(Vec2, Vec2, Vec2)> {
    let v = Vec2::new;
    Some(match place {
        Place::Bar(n) => (v(along(n), -1.42), Vec2::NEG_Y, v(along(n), -0.75)),
        Place::Tap(n) => (v(along(n), GATE.y), Vec2::Y, GATE),
        _ => return None,
    })
}

/// Behind the bar, where there is only one way out.
pub(super) fn behind(place: Place) -> bool {
    matches!(place, Place::Tap(_))
}

/// Whoever has come in without a place yet takes the first that is free.
pub(super) fn seat(people: &mut [Resident]) {
    for i in 0..people.len() {
        let Some((house, _)) = people[i].visiting.filter(|_| people[i].place.is_none()) else { continue };
        let taken = |place: &Place| people.iter().any(|q| q.visiting.is_some_and(|(h, _)| h == house) && q.place == Some(*place));
        let free = PLACES.iter().find(|p| !taken(p)).copied();
        people[i].place = Some(free.unwrap_or(Place::Window));
    }
}

/// What a visitor means to be at.
pub(super) fn visit(p: &Resident) -> (Place, Act) {
    match p.place.unwrap_or(Place::Window) {
        place @ Place::Table(_) => (place, Act::Eat),
        place @ Place::Settee(_) => (place, Act::Sit),
        place => (place, Act::Drink),
    }
}

/// Whoever keeps the house works along the bar while it is open, to
/// whoever is stood at it, and wipes it down when nobody is.
pub(super) fn keep(people: &[Resident], house: usize, clock: f64) -> Option<(Place, Act)> {
    let minute = (clock.rem_euclid(86_400.0) / 60.0) as f32;
    if !(OPEN.0..OPEN.1).contains(&minute) {
        return None;
    }
    let at_bar = |q: &Resident| match q.place {
        Some(Place::Bar(n)) if q.visiting.is_some_and(|(h, _)| h == house) => Some(n),
        _ => None,
    };
    let mut served: Vec<u8> = people.iter().filter_map(at_bar).collect();
    served.sort();
    let n = if served.is_empty() { 2 } else { served[(minute / 7.0) as usize % served.len()] };
    Some((Place::Tap(n), Act::Serve))
}

impl Resident {
    /// The house they are in, if they are in one: their own, or one they
    /// have gone to for the evening.
    pub fn under(&self) -> Option<usize> {
        self.visiting.map(|(house, _)| house).or(self.house)
    }

    /// The step outside whichever house that is.
    pub fn threshold(&self) -> Vec2 {
        self.visiting.map_or(self.door, |(_, at)| at)
    }

    /// In somebody else's house for the evening.
    pub fn out_for_the_evening(&self) -> bool {
        self.visiting.is_some()
    }

    /// Go in at this door for the evening, if it is a house's.
    pub(super) fn go_in(&mut self, world: &World, step: Vec2) -> bool {
        self.take_leave();
        self.visiting = rooms::house_at(world, step).map(|house| (house, step));
        if self.visiting.is_some() {
            self.doing = Doing::Indoors;
            self.room = None;
        }
        self.visiting.is_some()
    }

    /// Up from the place they had, and off to the door or at it.
    pub(super) fn seeing_themself_out(&self) -> bool {
        self.out_for_the_evening() && self.place.is_some() && self.room.as_ref().is_some_and(|r| r.place == Place::Door)
    }

    /// And out again.
    pub(super) fn take_leave(&mut self) {
        (self.visiting, self.place) = (None, None);
    }
}
