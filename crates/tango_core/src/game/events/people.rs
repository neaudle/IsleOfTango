// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::people::Answer;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PeopleEvent {
    /// A resident took a thing into their own hands: who, what.
    Handed(usize, usize),
    /// The rover ran into somebody hard enough to matter.
    Bumped(usize),
    /// And knocked them off their feet.
    Floored(usize),
    /// A resident tipped the rover back onto its wheels.
    Righted(usize),
    /// The rover hailed a resident, who answered it: who, how.
    Answered(usize, Answer),
    /// A resident pushed the rover out of where it was spinning its wheels: who.
    Pushed(usize),
    /// A child got down in front of the rover's lens for a good look: who.
    Peered(usize),
}
