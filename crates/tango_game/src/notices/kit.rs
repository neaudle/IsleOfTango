// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::Play;
use tango_core::game::events::KitEvent;
use tango_core::kit::Fitting;

/// A fitting going on says what the rover can do now, and the key for it;
/// one coming off says so.
pub(super) fn announce(play: &mut Play, event: KitEvent) {
    let (KitEvent::Fitted(i) | KitEvent::Unfitted(i)) = event else { return };
    let Some(fitting) = play.game.items.get(i).and_then(|it| Fitting::of(it.kind)) else { return };
    if matches!(event, KitEvent::Unfitted(_)) {
        play.say(format!("{} OFF", fitting.name().to_uppercase()));
        return;
    }
    play.say(match fitting {
        Fitting::Rack => "LID RACK ON  \u{00b7}  rails hold a load aboard".to_string(),
        Fitting::Screen => "NOSE SCREEN ON  \u{00b7}  <E> / <G> turn its dial: hello, thanks, ?".to_string(),
        Fitting::Lamps => "LAMP BAR ON  \u{00b7}  <H> switches the lamps".to_string(),
        Fitting::Blower => "DRIVE BLOWER ON  \u{00b7}  it cuts in when the drive runs hot".to_string(),
        Fitting::Winch => "LINE WINCH ON  \u{00b7}  <2> throws the hook where you look".to_string(),
        Fitting::Crane => "CRANE ON  \u{00b7}  <Q> works the claw".to_string(),
        Fitting::Axle if play.game.kit.layout.rear_steer => "TRAILING AXLE ON  ·  rear steering, watch the tail swing".to_string(),
        Fitting::Axle => "TRAILING AXLE ON  \u{00b7}  six wheels, a longer lid and a wider turn".to_string(),
        Fitting::Pack => format!("SECOND PACK ON  \u{00b7}  {:.0} Wh between the two", play.game.rover.battery_wh),
        Fitting::Pennant => format!("{} PENNANT UP", play.game.kit.pennant().unwrap_or("").to_uppercase()),
    });
}
