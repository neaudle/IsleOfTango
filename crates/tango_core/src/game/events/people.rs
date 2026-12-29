// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::game::Game;
use crate::ledger::Deed;
use crate::people::Answer;
use crate::people::enough::Manner;
use glam::{Vec2, Vec3Swizzles};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PeopleEvent {
    /// The rover came close enough to a resident to be greeted, the first time.
    Met(usize),
    /// A resident took a thing into their own hands: who, what.
    Handed(usize, usize),
    /// The rover ran into somebody hard enough to matter.
    Bumped(usize),
    /// And knocked them off their feet.
    Floored(usize),
    /// A resident had had enough, picked the rover up and got rid of it: who, how.
    PutOut(usize, Manner),
    /// A resident got over what the rover had done to them, for something it brought: who.
    MadeUp(usize),
    /// A resident tipped the rover back onto its wheels.
    Righted(usize),
    /// The work an errand was holding up is finished.
    Finished(usize),
    /// A resident read the rover's screen and answered it: who, how.
    Answered(usize, Answer),
    /// A resident fixed a keepsake of theirs to the rover: who.
    Gifted(usize),
    /// A resident wound their crank pack down into the rover's battery: who.
    Charged(usize),
    /// A resident pushed the rover out of where it was spinning its wheels: who.
    Pushed(usize),
    /// A resident got their boat off the green and into the water: who.
    Launched(usize),
    /// A child got down in front of the rover's lens for a good look: who.
    Peered(usize),
    /// A child sat in the sled pointed out where they would like to go: who, where.
    Urged(usize, usize),
    /// A child had a ride in the sled and got down off it: who.
    Sledged(usize),
    /// And got down where they wanted to go: who, where.
    Lifted(usize, usize),
    /// A child came off the sled on the way: who.
    Spilled(usize),
    /// A resident walked the rover to a place of theirs and is showing it: who, where.
    Showed(usize, usize),
}

impl PeopleEvent {
    pub(in crate::game) fn history(self, game: &Game) -> Option<(Deed, Vec2)> {
        let here = game.rover.pos.xz();
        let person_at = |p: usize| game.people[p].pos.xz();
        Some(match self {
            Self::Finished(e) => (Deed::Finished(e), person_at(game.errands[e].who)),
            Self::Met(p) => (Deed::Met(p), person_at(p)),
            Self::Bumped(p) => (Deed::Bumped(p), person_at(p)),
            Self::Floored(p) => (Deed::Floored(p), person_at(p)),
            Self::PutOut(p, Manner::March) => (Deed::Marched(p), here),
            Self::PutOut(p, Manner::Throw) => (Deed::Threw(p), here),
            Self::PutOut(p, Manner::Upend) => (Deed::Upended(p), here),
            Self::MadeUp(p) => (Deed::MadeUp(p), person_at(p)),
            Self::Righted(p) => (Deed::Righted(p), here),
            Self::Answered(p, Answer::Point) => match game.in_question() {
                Some(i) => (Deed::Pointed(p, i), person_at(p)),
                None => return None,
            },
            Self::Answered(p, Answer::Directions(place)) => (Deed::Directed(p, place), person_at(p)),
            Self::Gifted(p) if game.wear.latest_from(p) == Some(crate::wear::Keepsake::DeckMat) => (Deed::Matted(p), here),
            Self::Gifted(p) => (Deed::Gifted(p), here),
            Self::Charged(p) => (Deed::Charged(p), here),
            Self::Pushed(p) => (Deed::Pushed(p), here),
            Self::Launched(p) => (Deed::Launched(p), person_at(p)),
            Self::Showed(p, place) => (Deed::Showed(p, place), here),
            Self::Peered(p) => (Deed::Peered(p), here),
            Self::Urged(p, place) => (Deed::Directed(p, place), person_at(p)),
            Self::Sledged(p) => (Deed::Sledged(p), here),
            Self::Lifted(p, place) => (Deed::Jaunted(p, place), here),
            Self::Spilled(p) => (Deed::Spilled(p), person_at(p)),
            Self::Answered(p, Answer::Post(place)) => (Deed::Directed(p, place), person_at(p)),
            Self::Handed(..) | Self::Answered(..) => return None,
        })
    }
}
