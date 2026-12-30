// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HitchEvent {
    /// A wagon's bar dropped on the tail hook: which thing.
    Hitched(usize),
    /// The driver let it go.
    Unhitched(usize),
    /// The ring was wrenched off the hook.
    Jumped(usize),
}
