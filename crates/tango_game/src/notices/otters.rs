// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::Play;
use tango_core::game::events::OttersEvent;

/// Nothing to say: they are there to be looked at.
pub(super) fn announce(_: &mut Play, event: OttersEvent) {
    match event {
        OttersEvent::MetOtters | OttersEvent::Came => {}
    }
}
