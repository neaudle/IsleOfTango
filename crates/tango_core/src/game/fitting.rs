// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Parts going on the rover and coming off it (`rover/parts.rs`).

use super::Game;
use crate::cargo::{Item, ItemKind};
use crate::chompy::Task;
use crate::rover::parts::{self, Slot};
use glam::{Quat, Vec3, Vec3Swizzles};

impl Game {
    /// Whether this part could go on the rover here and now: anywhere it
    /// stands still on its wheels, however steep.
    pub fn could_fit(&self, item: usize) -> bool {
        self.stands_for_it() && self.next_slot(item).is_some_and(|slot| slot != Slot::Bed || self.clear_to_swap_bed(item))
    }

    /// Standing still, on its wheels or on whatever it has instead. Chompy bobbing with a bed
    /// in his mouth rocks it on its springs at 0.33 m/s, and that is not going anywhere.
    fn stands_for_it(&self) -> bool {
        let r = &self.rover;
        let borne = if r.spec.tyres().count() < 4 { r.grounded_wheels() > 0 || r.scraping || r.at_rest() } else { r.grounded_wheels() >= 3 };
        !r.tipped() && !r.swimming() && borne && r.vel.length() < 0.5
    }

    /// Nothing lies on the bed, or where it goes, but for this.
    fn clear_to_swap_bed(&self, item: usize) -> bool {
        let (middle, half) = (self.rover.spec.place(Slot::Bed, ItemKind::Flatbed).0, ItemKind::Flatbed.facts().half);
        self.items.iter().enumerate().filter(|(i, it)| *i != item && !it.carried).all(|(_, it)| {
            let off = (self.rover.rot.inverse() * (it.pos - self.rover.pos) - middle).abs();
            off.x > half.x + 0.05 || off.z > half.z + 0.05 || off.y > 0.5
        })
    }

    /// The places this can go as things are. With a trailer on there is no getting at the tail
    /// or behind it, and a frame wants room to stand.
    pub fn slots_for(&self, item: usize) -> impl Iterator<Item = Slot> + use<> {
        let trailer = self.trailer.as_ref().is_some_and(|t| t.hitched);
        let kind = self.items[item].kind;
        let backed_up = kind == ItemKind::LadderFrame && (trailer || !self.room_behind());
        let hubs = self.rover.wheels.len();
        kind.slots().iter().copied().filter(move |slot| match slot {
            Slot::Wheel(i) => (*i as usize) < hubs,
            Slot::Tail => !trailer,
            Slot::Frame => !backed_up,
            _ => true,
        })
    }

    /// Nothing solid stands where a second frame would go, or it has one already.
    fn room_behind(&self) -> bool {
        let r = &self.rover;
        if r.spec.links > 0 {
            return true;
        }
        let half = ItemKind::LadderFrame.facts().half;
        (0..18).all(|k| {
            let share = Vec3::new((k % 3) as f32 - 1.0, (k / 9) as f32, (k / 3 % 3) as f32 * 0.5);
            let p = r.pos + r.rot * Vec3::new(share.x * half.x, share.y * 0.1, r.spec.tail() + 0.03 + share.z * parts::LINK);
            self.world.height(p.x, p.z) < p.y && self.world.solids_near(p.x, p.z).all(|ob| crate::touch::outside(ob, p).0 > 0.0)
        })
    }

    /// Where it goes if nobody says: the first place with nothing in it, or else the
    /// first with something of another kind.
    pub fn next_slot(&self, item: usize) -> Option<Slot> {
        let there = |slot: &Slot| parts::in_slot(&self.items, *slot).map(|i| self.items[i].kind);
        let kind = self.items[item].kind;
        let empty = self.slots_for(item).find(|slot| there(slot).is_none());
        empty.or_else(|| self.slots_for(item).find(|slot| there(slot) != Some(kind))).or_else(|| self.slots_for(item).next())
    }

    /// There is a place for it with nothing in it.
    pub(super) fn room_for(&self, item: usize) -> bool {
        self.items[item].kind.comes_off() && self.slots_for(item).any(|slot| parts::in_slot(&self.items, slot).is_none())
    }

    /// What could be taken off here and now, and where each is in the world.
    pub fn could_strip(&self) -> impl Iterator<Item = (usize, Vec3)> {
        let stands = self.stands_for_it() && self.arm.held.is_none();
        let trailer = self.trailer.as_ref().is_some_and(|t| t.hitched);
        let off = move |&(i, slot, kind): &(usize, Slot, ItemKind)| {
            let free = match slot {
                Slot::Frame => !trailer,
                Slot::Bed => self.clear_to_swap_bed(i),
                _ => true,
            };
            stands && kind.comes_off() && free
        };
        parts::fitted(&self.items).filter(off).map(|(i, slot, kind)| (i, self.bolted_at(slot, kind).0))
    }

    /// Where this would be in the world, bolted on there, and how it would lie.
    pub fn bolted_at(&self, slot: Slot, kind: ItemKind) -> (Vec3, Quat) {
        let (at, turn) = self.rover.spec.place(slot, kind);
        (self.rover.pos + self.rover.rot * at, self.rover.rot * turn)
    }

    /// Put on what is in the claw. What was there before is in the claw instead.
    pub(super) fn fit_held(&mut self, slot: Slot) {
        let Some(item) = self.arm.held.map(|h| h.item) else { return };
        if !self.stands_for_it() || !self.slots_for(item).any(|s| s == slot) {
            return self.arm.chompy.start(Task::Draw);
        }
        self.arm.open();
        let Some(old) = self.fit_at(item, slot) else { return self.arm.chompy.start(Task::Rest) };
        self.hand_back(old);
        self.arm.chompy.took_off = true;
    }

    /// Take this off, into the claw. He is as ready to put it on somewhere else.
    pub(super) fn strip(&mut self, item: usize) {
        if !self.could_strip().any(|(i, _)| i == item) {
            return self.arm.chompy.start(Task::Rest);
        }
        self.take_off(item);
        self.refit();
        self.hand_back(item);
    }

    /// What has just come off is in his mouth.
    fn hand_back(&mut self, item: usize) {
        let (at, turn) = (self.arm.grip(&self.rover), self.arm.claw_rot(&self.rover));
        self.items[item].stand(at, turn);
        self.arm.take(&self.items[item], item, &self.rover);
        self.arm.chompy.start(Task::Draw);
    }

    fn take_off(&mut self, item: usize) {
        if self.items[item].fitted == Some(Slot::Frame) {
            // Whatever is on its hubs drops off them.
            for (i, slot, kind) in parts::fitted(&self.items).filter(|(_, slot, _)| matches!(slot, Slot::Wheel(4..))).collect::<Vec<_>>() {
                let (at, turn) = self.bolted_at(slot, kind);
                (self.items[i].fitted, self.items[i].carried) = (None, false);
                self.items[i].stand(at, turn);
            }
        }
        (self.items[item].fitted, self.items[item].carried) = (None, false);
    }

    /// The rover rises or settles on what it has now.
    fn refit(&mut self) {
        // The spring stays as it is unless it was that which came off.
        self.rover.rebuild(parts::made_of(&self.items));
        self.rover.wound = self.rover.wound.min(self.rover.spec.winds);
    }

    /// Put this part on in the next place there is for it, and give back what was
    /// there, which has yet to be set down somewhere.
    pub fn fit(&mut self, item: usize) -> Option<usize> {
        let slot = self.next_slot(item)?;
        self.fit_at(item, slot)
    }

    /// Put it on there, and give back what was there.
    pub fn fit_at(&mut self, item: usize, slot: Slot) -> Option<usize> {
        let old = parts::in_slot(&self.items, slot).filter(|&old| old != item);
        if let Some(old) = old {
            self.take_off(old);
        }
        (self.items[item].fitted, self.items[item].carried) = (Some(slot), true);
        self.refit();
        old
    }

    /// Take this off, wherever it is, and lay it beside the rover. False if it was not on.
    pub fn remove(&mut self, item: usize) -> bool {
        if self.items[item].fitted.is_none() {
            return false;
        }
        self.take_off(item);
        self.refit();
        let at = self.rover.pos + self.rover.rot * Vec3::X * 0.9;
        let laid = Item::on_ground(self.items[item].kind, &self.world, at.x, at.z, 0.0);
        self.items[item].stand(laid.pos, laid.rot);
        true
    }

    /// Every place on it with nothing in it has back what it came with, wherever that was left:
    /// the yard is paved, and with no wheels on there Chompy could not so much as drag it off.
    pub(super) fn make_whole(&mut self) {
        for new in parts::own(self.rover.pos) {
            if new.fitted.is_some_and(|slot| parts::in_slot(&self.items, slot).is_some()) {
                continue;
            }
            match self.items.iter_mut().find(|it| it.kind == new.kind && it.tag == new.tag && it.fitted.is_none()) {
                Some(left) => *left = new,
                // Its own is on somewhere else, or was never saved: another like it.
                None => match self.items.iter_mut().find(|it| it.kind == new.kind && !it.carried) {
                    Some(like) => (like.fitted, like.carried, like.asleep) = (new.fitted, true, true),
                    None => self.items.push(new.tagged("")),
                },
            }
        }
        self.refit();
    }

    /// Make the rover over with these, wherever it is, out of what there is of them on the island and
    /// new ones if that is not enough. Wheels go on every hub. For trying a rover out.
    pub fn outfit(&mut self, kinds: &[ItemKind]) {
        let had: Vec<usize> = parts::fitted(&self.items).filter(|(_, _, kind)| kind.comes_off()).map(|(i, ..)| i).collect();
        for &i in &had {
            (self.items[i].fitted, self.items[i].carried) = (None, false);
        }
        for (slot, kind) in parts::made_over(kinds.iter().copied()) {
            let spare = |it: &Item| it.kind == kind && !it.carried;
            let i = self.items.iter().position(spare).unwrap_or_else(|| {
                self.items.push(Item::at(kind, self.rover.pos, Quat::IDENTITY));
                self.items.len() - 1
            });
            (self.items[i].fitted, self.items[i].carried) = (Some(slot), true);
        }
        for (k, i) in had.into_iter().filter(|&i| !self.items[i].carried).collect::<Vec<_>>().into_iter().enumerate() {
            let at = self.rover.pos + self.rover.rot * Vec3::new(1.2, 0.0, 0.4 * k as f32);
            let laid = Item::on_ground(self.items[i].kind, &self.world, at.x, at.z, 0.0);
            self.items[i].stand(laid.pos, laid.rot);
        }
        self.rover.rebuild(parts::made_of(&self.items));
    }

    /// A hat stays on as long as the head it is on stays up and dry.
    pub(super) fn mind_the_hat(&mut self) {
        if !(self.rover.tipped() || self.rover.swimming()) {
            return;
        }
        let Some(hat) = parts::in_slot(&self.items, Slot::Hat) else { return };
        let r = &self.rover;
        let it = &mut self.items[hat];
        (it.fitted, it.carried) = (None, false);
        // Clear of the machine it came off, whichever way up that is.
        it.stand(r.pos + r.forward() * 0.45 + Vec3::Y * 0.4, Quat::from_rotation_y(-r.heading()));
        it.vel = r.vel * 0.7 + Vec3::Y * 1.2;
    }
}

impl Game {
    fn hands_free(&self) -> bool {
        self.arm.chompy.task == Task::Rest && self.arm.held.is_none()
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

    /// Exchange a set in one operation. A bare mount on the order means removal.
    pub fn workshop_change(&mut self, order: &[(Slot, Option<usize>)]) -> bool {
        if !self.at_workshop() || order.is_empty() {
            return false;
        }
        let mut old = Vec::new();
        for (n, &(slot, part)) in order.iter().enumerate() {
            if order[..n].iter().any(|&(s, i)| s == slot || (part.is_some() && i == part)) {
                return false;
            }
            if let Some(i) = part {
                if !self.workshop_parts().any(|j| j == i) || !self.slots_for(i).any(|s| s == slot) {
                    return false;
                }
            }
            if let Some(i) = parts::in_slot(&self.items, slot) {
                if !self.could_strip().any(|(j, _)| j == i) || (slot == Slot::Frame && (order.len() > 1
                    || parts::fitted(&self.items).any(|(_, s, _)| matches!(s, Slot::Wheel(4..)))
                    || (0..self.items.len()).any(|j| self.on_rover(j)))) {
                    return false;
                }
                old.push(i);
            } else if part.is_none() {
                return false;
            }
        }
        let Some(laid) = self.lay_out(&old) else { return false };
        for (i, place) in old.into_iter().zip(laid) {
            self.take_off(i);
            self.items[i].stand(place.pos, place.rot);
        }
        for &(slot, part) in order {
            if let Some(i) = part {
                (self.items[i].fitted, self.items[i].carried) = (Some(slot), true);
            }
        }
        // The workshop holds the frame up while the wheels are off. Keep the
        // last contact samples until the first suspension step after leaving.
        let support: Vec<_> = self.rover.wheels.iter().map(|w| w.grounded).collect();
        self.refit();
        for (wheel, grounded) in self.rover.wheels.iter_mut().zip(support) {
            wheel.grounded = grounded;
        }
        true
    }
}
