// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Where the otters lie up, in the crook of the bay east of the jetty.
//! Tove can hear them from her boat.

use super::*;
use crate::otters::Cove;

pub(super) fn place() -> Place {
    Place {
        name: crate::otters::COVE,
        kind: PlaceKind::Shore,
        pos: crate::otters::BEACH,
        radius: 9.0,
        note: "The crook of the bay, where the swell gives up and the kelp lies flat. Sea otters raft here, wound up in the weed so they do not drift off asleep. They do not care for noise or hurry. Stand still a while and see who comes to look at you.",
        charger: false,
    }
}

pub(super) fn sight(world: &World) -> Option<Sight> {
    let cove = Cove::find(world)?;
    Some(Sight {
        who: TOVE,
        errand: PAINT_ERRAND,
        place: world.place_named(crate::otters::COVE)?,
        stand: cove.shore + Vec2::new(-2.0, -2.2),
        look: Vec3::new(cove.middle.x, cove.level + 0.2, cove.middle.y),
    })
}
