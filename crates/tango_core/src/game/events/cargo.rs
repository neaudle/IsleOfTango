// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CargoEvent {
    /// The claw took hold of a loose thing.
    Took(usize),
    /// The claw let a thing go on purpose.
    Released(usize),
    /// A thing was torn out of the claw.
    Slipped(usize),
    /// A thing lost in the water was fished out and put back where it belongs.
    FishedOut(usize),
    /// A part went on the rover.
    Fitted(usize),
}
