// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FlockEvent {
    /// The dark ewe took to trailing after the rover, the first time.
    Followed,
    /// A sheep that had strayed is back with the others, with the rover's help.
    Herded(usize),
    /// They have come to something to eat that the rover brought, the first time.
    Fed,
}
