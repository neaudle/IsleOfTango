// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::Play;
use tango_core::game::events::ServiceEvent;

pub(super) fn announce(play: &mut Play, event: ServiceEvent) {
    match event {
        ServiceEvent::ChargerOn if play.banner.is_none() => play.say("CHARGING"),
        ServiceEvent::JettyPower(true) => play.say("SALTGRASS JETTY  \u{00b7}  charger back online"),
        ServiceEvent::JettyPower(false) => play.say("SALTGRASS JETTY  \u{00b7}  charger dark"),
        // The rover rising on its struts and the card say it.
        ServiceEvent::Tuned(_) | ServiceEvent::Refitted => {}
        ServiceEvent::ChargerOn | ServiceEvent::ChargerOff => {}
    }
}
