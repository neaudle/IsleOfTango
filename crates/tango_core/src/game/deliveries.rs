// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::{DAY, Game};
use crate::bot::{self, Load};
use crate::island;
use crate::people::{Chore, Put};

impl Game {
    /// The shelf a tin is standing on: `false` the depot's, `true` the relay's.
    pub fn tin_shelved(&self, t: usize) -> Option<bool> {
        let it = &self.items[self.tins[t].item];
        [false, true].into_iter().find(|&mast| it.carried && it.pos.distance(self.shelves[mast as usize][t].0) < 0.05)
    }

    /// A tin on its shelf counts as carried, so that it stays put for whoever
    /// comes for it, but nobody has hold of it and the claw may.
    pub fn tin_waits(&self, item: usize) -> bool {
        (0..self.tins.len()).any(|t| self.tins[t].item == item && self.tin_shelved(t).is_some())
    }

    /// The claw is going for this. If it is on a shelf it only stands there now.
    pub(super) fn reach_for(&mut self, item: usize) {
        if self.tin_waits(item) {
            self.items[item].carried = false;
        }
    }

    /// Whose a dinner tin is to deal with: Renn's while his dinner is in
    /// it, the depot's once it is empty.
    pub fn tin_for(&self, item: usize) -> Option<usize> {
        self.tins.iter().find(|t| t.item == item).map(|t| if t.full { island::RENN } else { island::MARO })
    }

    /// Work out who would move which tin where, and what the depot's
    /// cooler has on its rack. Nobody is sent anywhere: each of them takes
    /// a tin up when it is within their own reach.
    pub(super) fn plan_chores(&mut self) -> Load {
        self.chores.clear();
        let Some(bot) = &self.bot else {
            return Load::default();
        };
        let loading = bot.loading(self.minute_of_day(), self.day());
        let home = bot.leg == bot::Leg::Depot && bot.standing_at(bot::BAY);
        let at_mast = bot.at_mast();
        let mut load = Load::default();
        for (t, tin) in self.tins.iter().enumerate() {
            let it = &self.items[tin.item];
            let shelf = self.tin_shelved(t);
            let on_bot = bot.carries(it);
            let holder = self.people.iter().position(|p| p.carrying == Some(tin.item));
            load.full |= on_bot && tin.full;
            load.empty |= on_bot && !tin.full;
            load.empty_waiting |= shelf == Some(true) && !tin.full;
            let put = |mast: bool| {
                let (at, stand) = self.shelves[mast as usize][t];
                Put::Shelf { at, stand, lie: glam::Quat::IDENTITY }
            };
            // The depot sends dinner up and takes the empty in. The relay
            // keeps dinner and sends the empty down.
            let maro = (island::MARO, if tin.full && loading { Put::Rack } else { put(false) }, shelf == Some(false), home && !loading);
            let renn = (island::RENN, if !tin.full && at_mast { Put::Rack } else { put(true) }, shelf == Some(true), at_mast);
            // On the player's rack it is on its way to somebody: only the
            // one it is for takes it off.
            let passing = self.aboard(tin.item).then(|| if tin.full { island::RENN } else { island::MARO });
            let flown = self.drone_fetches(t);
            for (who, to, there, unloading) in [maro, renn] {
                let done = if to == Put::Rack { on_bot } else { there };
                // What is on the cooler's rack stays there until it has stopped for them.
                if done || flown || holder.is_some_and(|h| h != who) || (on_bot && !unloading) || passing.is_some_and(|p| p != who) {
                    continue;
                }
                self.chores.push(Chore { who, item: tin.item, to, shelved: shelf.is_some() });
            }
        }
        load
    }

    /// Dinner gets eaten and tins get filled, in their own time.
    pub(super) fn turn_tins(&mut self) {
        for t in 0..self.tins.len() {
            let shelf = self.tin_shelved(t);
            let held = self.people.iter().any(|p| p.carrying == Some(self.tins[t].item));
            let clock = self.clock;
            let tin = &mut self.tins[t];
            // Left in mid-air by somebody who was called away: it drops.
            if shelf.is_none() && !held && self.items[tin.item].carried {
                self.items[tin.item].carried = false;
                self.items[tin.item].wake();
            }
            let due = match (shelf, tin.full) {
                // Eaten a couple of hours after it reaches the relay.
                (Some(true), true) => Some(clock + 2.0 * 3600.0),
                // Filled for the next run at half past eleven.
                (Some(false), false) => {
                    let at = (clock / DAY).floor() * DAY + 11.5 * 3600.0;
                    Some(if at > clock { at } else { at + DAY })
                }
                _ => None,
            };
            match (due, tin.turns) {
                (None, _) => tin.turns = None,
                (Some(at), None) => tin.turns = Some(at),
                (Some(_), Some(at)) if clock >= at => {
                    tin.full = !tin.full;
                    tin.turns = None;
                }
                _ => {}
            }
        }
    }
}
