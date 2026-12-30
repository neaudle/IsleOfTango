// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ScreeEvent {
    /// The rain brought a stone down onto a road: which thing.
    Fell(usize),
    /// The rover got one off the carriageway.
    Cleared(usize),
}
