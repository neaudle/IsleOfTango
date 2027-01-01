// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The world waits while the driver tries builds. Keep only the parts touched by
//! each exchange, plus the suspension and drive state lost in a rebuild.
use super::Game;
use crate::cargo::Item;
use crate::chompy::Task;
use crate::rover::{Rover, parts::{self, Slot}};
use glam::{Vec3, Vec3Swizzles};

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

    /// A pennant marks a patch of ground where parts can be laid out together.
    fn by_pennant(&self, within: impl Fn(Vec3) -> bool) -> bool {
        let p = self.rover.pos;
        self.world.obstacles_near(p.x, p.z).any(|o| o.look == crate::world::Look::Pennant && within(o.centre - Vec3::Y * o.half.y - p))
    }

    pub fn approaching_workshop(&self) -> bool {
        self.hands_free() && self.by_pennant(|to| to.length() < crate::world::PENNANT_NOTICE && to.dot(self.rover.vel) > 0.0)
    }

    pub fn at_workshop(&self) -> bool {
        self.stands_for_it() && self.hands_free()
            && (self.world.hall_at(self.rover.pos.xz()).is_some() || self.by_pennant(|to| to.length() < 4.0))
    }

    fn same_floor(&self, p: Vec3) -> bool {
        self.world.hall_at(self.rover.pos.xz()).is_none_or(|hall| hall.covers(p.xz()))
    }

    pub fn workshop_parts(&self) -> impl Iterator<Item = usize> {
        self.items.iter().enumerate().filter_map(|(i, it)| {
            (!it.carried && it.kind.comes_off() && it.pos.distance(self.rover.pos) < 5.0
                && it.vel.length() < 0.6 && self.same_floor(it.pos) && self.could_fit(i)).then_some(i)
        })
    }

    /// Find clear ground for the old parts before disturbing any of them.
    /// Keep both sides of the rover available even when one is against a wall.
    fn lay_out(&self, old: &[usize]) -> Option<Vec<Item>> {
        let mut laid: Vec<Item> = Vec::new();
        for &i in old {
            let kind = self.items[i].kind;
            let radius = self.items[i].half.length();
            let place = (0..48).find_map(|n| {
                let side = if n % 2 == 0 { 1.0 } else { -1.0 };
                let row = [0, 1, -1, 2, -2, 3, -3, 4][n / 2 % 8];
                let local = Vec3::new(side * (1.1 + 0.7 * (n / 16) as f32), 0.0, row as f32 * 0.57);
                let at = self.rover.pos + self.rover.rot * local;
                let part = Item::on_ground(kind, &self.world, at.x, at.z, 0.0);
                let p = part.pos;
                let clear = self.same_floor(p) && p.distance(at) < 0.75 && p.y - part.half.y >= self.world.water_level(p.x, p.z)
                    && self.trailer.as_ref().is_none_or(|t| t.body.pos.distance(p) > t.body.spec.body_half.length() + radius)
                    && self.world.solids_near(p.x, p.z).all(|o| crate::touch::outside(o, p).0 > radius)
                    && self.items.iter().filter(|it| !it.carried).chain(&laid).all(|it| it.pos.distance(p) > radius + it.half.length());
                clear.then_some(part)
            })?;
            laid.push(place);
        }
        Some(laid)
    }

    /// Validate against the finished rover, so wheels can arrive or leave with
    /// their frame. Nothing moves until every displaced part has somewhere to go.
    pub fn workshop_change(&mut self, order: &[(Slot, Option<usize>)]) -> Result<Exchange, &'static str> {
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
                if !loose.contains(&i) || !self.slots_with_hubs(i, hubs).any(|s| s == slot) {
                    return Err(INVALID);
                }
            }
            if let Some(i) = parts::in_slot(&self.items, slot) {
                if !self.could_strip().any(|(j, _)| j == i) {
                    return Err(INVALID);
                }
                old.push(i);
            } else if part.is_none() {
                return Err(INVALID);
            }
        }
        let laid = self.lay_out(&old).ok_or("Need clear ground beside the rover.")?;
        let exchange = Exchange {
            rover: self.rover.clone(),
            parts: old.iter().copied().chain(order.iter().filter_map(|&(_, i)| i))
                .map(|i| (i, self.items[i].clone())).collect(),
        };
        for (i, place) in old.into_iter().zip(laid) {
            let it = &mut self.items[i];
            (it.fitted, it.carried) = (None, false);
            it.stand(place.pos, place.rot);
        }
        for &(slot, part) in order {
            if let Some(i) = part {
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
