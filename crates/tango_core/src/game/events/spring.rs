// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SpringEvent {
    /// The gap in the runnel came clear, and whether it was the rover's doing.
    Ran(bool),
    /// Something got stuck in it, and whether that was.
    Stopped(bool),
    /// The pool is warm for the first time.
    Warmed,
}
