// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What can be taken off the rover and swapped for another. A part is a loose
//! thing like any other (`cargo`) until it is fitted: then it rides along
//! `carried` and `fitted`, and the `RoverSpec` is worked out again from the
//! runabout and whatever is on it. What comes off is a loose thing again, in
//! Chompy's mouth, so nothing is ever used up and anything can be put back.
//!
//! To add one: its kind in `cargo/kinds/`, where it lies in `island::FINDS`,
//! its line in `slot` and `fit` here, and how it looks in
//! `tango_game/src/parts/rover_view/fittings.rs`.

use super::RoverSpec;
use crate::cargo::{Item, ItemKind};

/// Where on the rover a part goes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Slot {
    Tyres,
    Motor,
    Springs,
    /// Along both flanks, outside the wheels.
    Sides,
    /// On Chompy's head.
    Hat,
    /// Over the step on either flank.
    Cells,
}

impl Slot {
    /// How many of them go on at once.
    pub fn room(self) -> usize {
        if self == Slot::Cells { 2 } else { 1 }
    }
}

impl ItemKind {
    /// Where this goes on a rover, if it is a part of one.
    pub fn slot(self) -> Option<Slot> {
        Some(match self {
            ItemKind::RoadTyres | ItemKind::GravelTyres | ItemKind::BushTyres => Slot::Tyres,
            ItemKind::StockMotor | ItemKind::TorqueMotor | ItemKind::RallyMotor => Slot::Motor,
            ItemKind::StockSprings | ItemKind::RallySprings | ItemKind::LongSprings => Slot::Springs,
            ItemKind::StepBoards | ItemKind::LeadBoards | ItemKind::Floats => Slot::Sides,
            ItemKind::HardHat | ItemKind::Sombrero | ItemKind::SouWester | ItemKind::CaptainsCap | ItemKind::Duck => Slot::Hat,
            ItemKind::Cell => Slot::Cells,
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
            // Better than its own on anything, and nowhere near the lugged
            // ones on turf.
            ItemKind::GravelTyres => {
                spec.tyre_half += 0.006;
                spec.loose *= 1.2;
                spec.grip *= 1.05;
                spec.mass += 0.6;
            }
            // Up a hill with a load on, where the little one runs out.
            ItemKind::TorqueMotor => {
                spec.pull *= 1.35;
                spec.power *= 1.7;
                spec.top += 2.0;
                spec.brakes *= 1.1;
                spec.mass += 1.2;
            }
            // More than the tyres can put down from a standstill, slung out
            // behind the back wheels.
            ItemKind::RallyMotor => {
                spec.pull *= 1.6;
                spec.power *= 2.5;
                spec.top += 6.0;
                spec.top_reverse += 2.0;
                spec.brakes *= 1.2;
                spec.mass += 2.6;
                spec.balance.z += 0.015;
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
            // Flat through a bend and no wallow after it. Rough ground comes
            // straight up through them, and catches the belly.
            ItemKind::RallySprings => {
                spec.strut -= 0.015;
                spec.travel -= 0.015;
                spec.spring *= 1.3;
                spec.bump *= 1.25;
                spec.rebound *= 1.2;
                spec.sway_bar *= 1.9;
            }
            // Weight where it does some good: hard to have over, slow away.
            ItemKind::LeadBoards => {
                spec.balance.y -= 0.03;
                spec.mass += 3.9;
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
            // Dead weight until it is let go all at once (`drive`).
            ItemKind::Cell => {
                spec.cells += 1.0;
                spec.mass += 4.0;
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
