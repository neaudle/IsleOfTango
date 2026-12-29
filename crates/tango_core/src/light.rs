// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The light on Tern Holm and the clock that says when to go over to it.
//! It burns the oil that comes by `island/runs/oil.rs`, from dusk to
//! daylight and whenever fog shuts the bay in.

use crate::game::{DUSK, Game};
use crate::inspect::{Card, cap, who};
use crate::island;
use crate::tide;
use crate::world::STRAND_CROWN;

/// Real seconds the lens takes to go round once.
pub const TURN: f64 = 12.0;

/// An hour of the day the way a clock says it.
fn hour(t: f64) -> String {
    let minute = (t.rem_euclid(86_400.0) / 60.0) as u32;
    format!("{:02}:{:02}", minute / 60, minute % 60)
}

impl Game {
    /// Is there a flame in it just now?
    pub fn light_burns(&self) -> bool {
        let oil = self.world.place_named(island::HOLM).is_some() && self.runs.all.get(island::OIL_RUN).is_some_and(|r| r.store > 0.0);
        oil && (self.light_at(island::LIGHT) < DUSK || self.sky_at(island::LIGHT).fog > 0.45)
    }

    /// Whether the road over the sands is out of the water.
    pub fn strand_bare(&self) -> bool {
        self.world.tide() < STRAND_CROWN
    }

    /// How the sands stand and for how much longer, for whoever is about to
    /// set off over them.
    pub fn strand_line(&self) -> String {
        let (from, to) = tide::bare(self.clock, STRAND_CROWN);
        let left = |t: f64| ((t - self.clock) / 60.0).max(0.0) as u32;
        let span = |m: u32| if m < 60 { format!("{m} minutes") } else { format!("{} h {:02}", m / 60, m % 60) };
        if self.strand_bare() {
            format!("The road lies bare until {}, another {}.", hour(to), span(left(to)))
        } else {
            format!("Under water. The road lies bare from {} to {}, in {}.", hour(from), hour(to), span(left(from)))
        }
    }
}

pub(crate) fn clock_card(game: &Game, card: &mut Card) {
    card.title = "The tide clock".into();
    card.kind = "One hand, and it goes round once a tide".into();
    card.now.push(game.strand_line());
    card.now.push(if tide::rising(game.clock) { "The tide is making.".into() } else { "The tide is going out.".into() });
    card.about.push(format!("While the hand is in the green the road over the sands to {} is dry. In the blue there is only a row of poles. Each tide comes about twenty-five minutes later by the sun than the one before.", island::HOLM));
}

pub(crate) fn tower_card(game: &Game, card: &mut Card) {
    card.title = format!("The light on {}", island::HOLM);
    card.kind = "A stone tower with an oil lamp in the top of it".into();
    let Some(run) = game.runs.all.get(island::OIL_RUN) else { return };
    let oil = game.store_line(island::OIL_RUN);
    card.now.push(match (game.light_burns(), run.store > 0.0) {
        (true, _) => format!("Burning. The oil: {}", oil.to_lowercase()),
        (_, true) => format!("Trimmed and ready for dusk. The oil: {}", oil.to_lowercase()),
        _ => "Dark. There is no oil for it.".into(),
    });
    if game.aboard(run.item) && run.packed {
        card.now.push("You have a drum of it with you.".into());
    } else if run.packed && !game.run_taken(run) {
        card.now.push(format!("A drum of it is waiting, {}.", run.route.pick));
    }
    card.now.push(game.strand_line());
    card.about.push(format!("{} keeps it. Three nights to a drum, and it shows right across the bay.", cap(&who(game, island::VIGDIS))));
}
