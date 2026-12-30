// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// Each names the road-mender and which of the works it was.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WorksEvent {
    /// A load of timber got to the site, on the rover or some other way.
    Stacked(usize, usize, bool),
    /// The last board went down.
    Built(usize, usize),
}
