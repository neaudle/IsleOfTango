// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::game::Game;
use crate::ledger::Deed;
use glam::{Vec2, Vec3Swizzles};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BotEvent {
    /// A resident set a thing on the rack of the depot's cooler: who, what.
    Loaded(usize, usize),
    /// Its own drone set a thing on its rack.
    Hoisted(usize),
    /// A resident tipped the depot's cooler back onto its wheels.
    SetUp(usize),
    /// The rover hailed the depot's cooler, which winked its beacon back.
    BotAnswered,
    /// The rover came close to the depot's cooler for the first time.
    MetBot,
}

impl BotEvent {
    pub(in crate::game) fn history(self, game: &Game) -> Option<(Deed, Vec2)> {
        let here = game.rover.pos.xz();
        let person_at = |p: usize| game.people[p].pos.xz();
        Some(match self {
            Self::Loaded(p, i) => (Deed::Loaded(p, i), person_at(p)),
            Self::SetUp(p) => (Deed::SetUp(p), person_at(p)),
            Self::MetBot => (Deed::MetBot, here),
            Self::BotAnswered | Self::Hoisted(_) => return None,
        })
    }
}
