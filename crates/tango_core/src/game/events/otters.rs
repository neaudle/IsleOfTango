// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OttersEvent {
    /// One of them swam in for a look at the rover, the first time.
    Came,
}
