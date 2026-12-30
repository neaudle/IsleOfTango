// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FerryEvent {
    /// The rover drove onto the ferry's deck.
    Boarded,
    /// The ferry left a slip with the rover aboard: bound for the east one?
    Sailed(bool),
    /// The ferry's ramp came down with the rover aboard: at the east slip?
    Landed(bool),
}
