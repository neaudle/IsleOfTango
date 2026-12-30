// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DriftEvent {
    /// The sea left a thing on the sand.
    Beached(usize),
    /// The sea took a thing back, off a beach or out of the whale.
    Taken(usize),
    /// Somebody set a piece in its place on the whale, and whether the
    /// rover had brought it: who, what.
    Placed(usize, usize, bool),
    /// The rover knocked a piece out of it, or pulled it out.
    Dislodged(usize),
    /// The last rib or eye went on: who.
    Whole(usize),
}
