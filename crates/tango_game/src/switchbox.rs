// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::Play;
use tango_core::game::accessory::Switch;

impl Play {
    /// The panel, dedicated keys and custom bindings all press the same switch.
    pub fn press_switch(&mut self, source: Switch, direction: Option<bool>) {
        let game = &mut self.game;
        if !source.fitted(game) {
            self.say(format!("{}   Not fitted", source.name()));
            return;
        }
        let tyres = source.reaches(game, Switch::Tyres);
        let linked = Switch::ALL.into_iter().any(|s| source.reaches(game, s));
        source.send(game, direction);
        if !linked {
            self.say(format!("{}   No outputs connected", source.name()));
        } else if tyres {
            let soft = game.rover.tyres.soft;
            self.say(if soft { "TYRE VALVE   Soft ground" } else { "TYRE PUMP   Road" });
        }
    }
}
