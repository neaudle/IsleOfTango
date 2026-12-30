// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FootballEvent {
    /// A goal: at which pitch, whether it went in off the rover, and how
    /// many of today's have.
    Scored(usize, bool, u32),
    /// The rover went off with the ball in the middle of a game: which pitch.
    Taken(usize),
    /// And brought it back.
    Returned(usize),
}
