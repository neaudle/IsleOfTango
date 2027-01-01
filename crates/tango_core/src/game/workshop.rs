// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The world waits while the driver tries builds. Keep only the parts touched by
//! each exchange, plus the suspension and drive state lost in a rebuild.
use super::Game;
use crate::cargo::{ADRIFT, Item, ItemKind};
use crate::chompy::Task;
use crate::rover::{Rover, parts::{self, Slot}};
use glam::{Quat, Vec3, Vec3Swizzles};

const FIT_RANGE: f32 = 4.0;

pub struct Exchange {
    rover: Rover,
    parts: Vec<(usize, Item)>,
}

impl Exchange {
    pub fn undo(self, game: &mut Game) {
        game.rover = self.rover;
        for (i, item) in self.parts {
            game.items[i] = item;
        }
    }
}

impl Game {
    fn hands_free(&self) -> bool {
        !self.bed_passenger() && self.arm.chompy.task == Task::Rest && self.arm.held.is_none()
            && !self.trailer.as_ref().is_some_and(|t| t.hitched || t.could_hitch(&self.rover))
    }

    fn by_workbench(&self, within: impl Fn(Vec3) -> bool) -> bool {
        let p = self.rover.pos;
        self.world.obstacles_near(p.x, p.z).any(|o| o.look == crate::world::Look::FieldBench && within(o.centre - p))
    }

    pub fn approaching_workshop(&self) -> bool {
        // Allow a short lead for braking. At a crawl, wait until a stop
        // will actually put the driver within reach of the tools.
        let v = self.rover.vel;
        v.length_squared() >= 0.25 && self.hands_free() && self.by_workbench(|to| {
            let closing = to.dot(v);
            if closing <= 0.0 || to.length() >= crate::world::WORKBENCH_NOTICE {
                return false;
            }
            let ahead = (closing / v.length_squared()).min(0.8);
            (to - v * ahead).length() < FIT_RANGE
        })
    }

    pub fn at_workshop(&self) -> bool {
        self.stands_for_it() && self.hands_free()
            && (self.world.hall_at(self.rover.pos.xz()).is_some() || self.by_workbench(|to| to.length() < FIT_RANGE))
    }

    fn same_floor(&self, p: Vec3) -> bool {
        self.world.hall_at(self.rover.pos.xz()).is_none_or(|hall| hall.covers(p.xz()))
    }

    pub fn nearby_parts(&self) -> impl Iterator<Item = usize> {
        self.items.iter().enumerate().filter_map(|(i, it)| {
            (!it.carried && it.kind.comes_off() && it.pos.distance(self.rover.pos) < 5.0
                && it.vel.length() < 0.6 && self.same_floor(it.pos)).then_some(i)
        })
    }

    /// Shared stock uses the island's existing offstage location. Keep the real
    /// tagged items so refitting, undo and island upgrades preserve identity.
    pub fn stored_parts(&self) -> impl Iterator<Item = usize> {
        self.items.iter().enumerate().filter_map(|(i, it)| {
            (it.carried && it.fitted.is_none() && it.pos == ADRIFT && it.kind.comes_off()).then_some(i)
        })
    }

    pub fn workshop_parts(&self) -> impl Iterator<Item = usize> {
        self.nearby_parts().chain(self.stored_parts()).filter(|&i| self.could_fit(i))
    }

    fn store_part(&mut self, i: usize) {
        let it = &mut self.items[i];
        (it.fitted, it.carried) = (None, true);
        it.stand(ADRIFT, Quat::IDENTITY);
    }

    pub fn store_nearby(&mut self) -> Option<(Exchange, usize)> {
        if !self.at_workshop() {
            return None;
        }
        let parts: Vec<_> = self.nearby_parts().map(|i| (i, self.items[i].clone())).collect();
        let count = parts.len();
        for &(i, _) in &parts {
            self.store_part(i);
        }
        (count > 0).then(|| (Exchange { rover: self.rover.clone(), parts }, count))
    }

    pub fn current_build(&self) -> Vec<(Slot, ItemKind)> {
        parts::fitted(&self.items).filter(|(_, _, k)| k.comes_off()).map(|(_, s, k)| (s, k)).collect()
    }

    /// Keep matching parts in place. Reuse anything coming off before
    /// reaching for spares, including when two mounts trade parts.
    pub fn build_order(&self, build: &[(Slot, ItemKind)]) -> Result<Vec<(Slot, Option<usize>)>, String> {
        let mut order = Vec::new();
        let mut available = Vec::new();
        for (i, slot, kind) in parts::fitted(&self.items) {
            if kind.comes_off() && !build.contains(&(slot, kind)) {
                available.push(i);
                if !build.iter().any(|&(s, _)| s == slot) {
                    order.push((slot, None));
                }
            }
        }
        available.extend(self.stored_parts());
        available.extend(self.nearby_parts());
        for &(slot, kind) in build {
            if parts::in_slot(&self.items, slot).is_some_and(|i| self.items[i].kind == kind) {
                continue;
            }
            let Some(n) = available.iter().position(|&i| self.items[i].kind == kind) else {
                return Err(format!("Bring a {} to the workshop.", kind.name()));
            };
            order.push((slot, Some(available.remove(n))));
        }
        if !order.is_empty() {
            self.check_order(&order)?;
        }
        Ok(order)
    }

    /// Validate against the finished rover, so wheels can arrive or leave with
    /// their frame. Nothing moves until every displaced part has somewhere to go.
    fn check_order(&self, order: &[(Slot, Option<usize>)]) -> Result<Vec<usize>, &'static str> {
        const INVALID: &str = "These parts no longer fit here.";
        if !self.at_workshop() || order.is_empty() {
            return Err(INVALID);
        }
        let frame = order.iter().find(|(s, _)| *s == Slot::Frame);
        let hubs = match frame {
            Some((_, Some(_))) => 6,
            Some((_, None)) => {
                if (0..self.items.len()).any(|j| self.on_rover(j)) {
                    return Err("Unload the bed before shortening the rover.");
                }
                if parts::fitted(&self.items).any(|(_, s, _)| matches!(s, Slot::Wheel(4..)) && !order.contains(&(s, None))) {
                    return Err(INVALID);
                }
                4
            }
            None => self.rover.wheels.len(),
        };
        let loose: Vec<_> = self.workshop_parts().collect();
        let mut old = Vec::new();
        for (n, &(slot, part)) in order.iter().enumerate() {
            if order[..n].iter().any(|&(s, i)| s == slot || (part.is_some() && i == part)) {
                return Err(INVALID);
            }
            if let Some(i) = part {
                let Some(item) = self.items.get(i) else { return Err(INVALID) };
                let moving = item.fitted.is_some_and(|from| order.iter().any(|&(s, _)| s == from && s != slot));
                if slot == Slot::Frame && !loose.contains(&i) {
                    return Err("Leave room behind the rover for the frame.");
                }
                if slot == Slot::Bed && !loose.contains(&i) {
                    return Err("Clear the deck before fitting the bed.");
                }
                if (!moving && !loose.contains(&i)) || !self.slots_with_hubs(i, hubs).any(|s| s == slot) {
                    return Err(INVALID);
                }
            }
            if let Some(i) = parts::in_slot(&self.items, slot) {
                if !self.could_strip().any(|(j, _)| j == i) {
                    return Err(if slot == Slot::Bed { "Unload before removing the bed." } else { INVALID });
                }
                old.push(i);
            } else if part.is_none() {
                return Err(INVALID);
            }
        }
        Ok(old)
    }

    pub fn workshop_change(&mut self, order: &[(Slot, Option<usize>)]) -> Result<Exchange, &'static str> {
        let old = self.check_order(order)?;
        let exchange = Exchange {
            rover: self.rover.clone(),
            parts: old.iter().copied().chain(order.iter().filter_map(|&(_, i)| i).filter(|i| !old.contains(i)))
                .map(|i| (i, self.items[i].clone())).collect(),
        };
        for i in old {
            self.store_part(i);
        }
        for &(slot, part) in order {
            if let Some(i) = part {
                self.items[i].stand(self.rover.pos, self.rover.rot);
                (self.items[i].fitted, self.items[i].carried) = (Some(slot), true);
            }
        }
        self.refit();
        // Hold the frame up until the first suspension step after leaving.
        for (wheel, was) in self.rover.wheels.iter_mut().zip(&exchange.rover.wheels) {
            wheel.grounded = was.grounded;
        }
        Ok(exchange)
    }
}
