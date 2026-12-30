// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ShoppingEvent {
    /// The rover stopped somebody's shopping getting away, or brought it back: who, what.
    Saved(usize, usize),
}
