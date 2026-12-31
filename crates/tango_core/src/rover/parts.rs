// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What can be taken off the rover and swapped for another. A part is a loose
//! thing like any other (`cargo`) until it is fitted: then it rides along
//! `carried` and `fitted`, and the `RoverSpec` is worked out again from the
//! runabout and whatever is on it. What comes off is a loose thing again, in
//! Chompy's mouth, so nothing is ever used up and anything can be put back.
//!
//! Part data is in `cargo/kinds/`, placements in `island::FINDS`, slots and
//! fitting in `slot` and `fit`, and models in
//! `tango_game/src/parts/rover_view/fittings.rs`.

use super::RoverSpec;
use crate::cargo::{Item, ItemKind};

/// Where on the rover a part goes. There is room for one in each.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Slot {
    Tyres,
    Motor,
    Springs,
    /// Along both flanks, outside the wheels.
    Sides,
    /// On Chompy's head.
    Hat,
}

impl ItemKind {
    /// Where this goes on a rover, if it is a part of one.
    pub fn slot(self) -> Option<Slot> {
        Some(match self {
            ItemKind::RoadTyres | ItemKind::BushTyres => Slot::Tyres,
            ItemKind::StockMotor | ItemKind::RallyMotor | ItemKind::Clockwork => Slot::Motor,
            ItemKind::StockSprings | ItemKind::LongSprings => Slot::Springs,
            ItemKind::StepBoards | ItemKind::Floats | ItemKind::PulseJets => Slot::Sides,
            ItemKind::HardHat | ItemKind::Sombrero | ItemKind::SouWester | ItemKind::CaptainsCap | ItemKind::Duck => Slot::Hat,
            _ => return None,
        })
    }

    /// What having it on changes. The runabout's own parts, and hats, change
    /// nothing.
    fn fit(self, spec: &mut RoverSpec) {
        match self {
            // Bigger, softer and lugged. They claw at turf, mud and scree,
            // and squirm on paving.
            ItemKind::BushTyres => {
                spec.wheel_radius += 0.025;
                spec.tyre_half += 0.014;
                spec.loose *= 1.45;
                spec.grip *= 0.9;
                spec.top -= 0.7;
                spec.mass += 1.2;
                for w in &mut spec.wheels {
                    w.attach.x += 0.014 * w.attach.x.signum();
                }
            }
            // More than the tyres can put down from a standstill, slung out
            // behind the back wheels and driving mostly those, so that a heavy
            // foot brings the tail round and leaves the front ones to steer.
            ItemKind::RallyMotor => {
                spec.pull *= 1.6;
                spec.power *= 2.5;
                spec.front_share = 0.38;
                spec.top += 6.0;
                spec.top_reverse += 2.0;
                spec.brakes *= 1.2;
                spec.mass += 2.6;
                spec.balance.z += 0.015;
            }
            // Not much of a motor. It is the spring that does it (`clockwork`).
            ItemKind::Clockwork => {
                spec.winds = 2000.0;
                spec.power *= 0.95;
                spec.top -= 0.5;
                spec.front_share = 0.4;
                spec.mass += 2.0;
                spec.balance.z += 0.01;
            }
            // Clears what would have caught the belly, and leans on a bend.
            ItemKind::LongSprings => {
                spec.strut += 0.055;
                spec.travel += 0.055;
                spec.spring *= 0.85;
                spec.bump *= 0.95;
                spec.rebound *= 0.95;
                spec.sway_bar *= 0.75;
                spec.mass += 0.8;
            }
            // It rides on the water with its deck dry and Chompy free to work.
            // On land it is wide, heavy and slower for it.
            ItemKind::Floats => {
                spec.buoyant = 2.3;
                spec.paddles = 5.5;
                spec.outrigger = 0.425;
                spec.top -= 1.5;
                spec.mass += 3.4;
            }
            // They push on the rover and not the road (`jets`). Wide, and in
            // the way of the floats.
            ItemKind::PulseJets => {
                spec.jets = 185.0;
                spec.mass += 4.6;
            }
            _ => {}
        }
    }
}

impl RoverSpec {
    /// The runabout with these on it.
    pub fn with(parts: impl IntoIterator<Item = ItemKind>) -> RoverSpec {
        let mut spec = RoverSpec::runabout();
        parts.into_iter().for_each(|part| part.fit(&mut spec));
        spec
    }
}

/// What is on the rover, each by its place in the game's list.
pub fn fitted(items: &[Item]) -> impl Iterator<Item = (usize, ItemKind)> {
    items.iter().enumerate().filter(|(_, it)| it.fitted).map(|(i, it)| (i, it.kind))
}

/// Which thing is in a slot.
pub fn in_slot(items: &[Item], slot: Slot) -> Option<usize> {
    fitted(items).find(|(_, kind)| kind.slot() == Some(slot)).map(|(i, _)| i)
}
