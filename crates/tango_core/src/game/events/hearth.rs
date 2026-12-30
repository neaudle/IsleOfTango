// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// Each names whoever it happened to, and ends with their house.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HearthEvent {
    /// Wood the rover brought went on somebody's pile.
    Warmed(usize, usize),
    /// Somebody burned the last of theirs.
    RanOut(usize, usize),
    /// The first sent some round to the second.
    Lent(usize, usize, usize),
}
