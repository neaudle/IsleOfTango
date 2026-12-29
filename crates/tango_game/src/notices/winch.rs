// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::Play;
use tango_core::game::events::WinchEvent;

/// The hook is small and a long way off: say what became of it, and what
/// the drum's lever does next.
pub(super) fn announce(play: &mut Play, event: WinchEvent) {
    play.say(match event {
        WinchEvent::Cast => "HOOK AWAY  \u{00b7}  <2> winds in  \u{00b7}  <3> pays out",
        WinchEvent::Bit { fast: true } => "HOOK FAST  \u{00b7}  it will hold whatever the drum can pull",
        WinchEvent::Bit { fast: false } => "HOOK DUG IN  \u{00b7}  off the brake, and drive with it",
        WinchEvent::Tore => "THE HOOK TORE OUT",
        WinchEvent::Freed => "HOOK DROPPED FREE  \u{00b7}  <2> winds it home",
        WinchEvent::Short => "LINE WOUND SHORT AND HOLDING  \u{00b7}  <2> again takes the hook in",
        WinchEvent::Home => "HOOK HOME",
        WinchEvent::Spent => "NO CHARGE TO TURN THE WINCH",
    });
}
