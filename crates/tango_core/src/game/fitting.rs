// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Parts going on the rover and coming off it (`rover/parts.rs`).

use super::Game;
use crate::cargo::ItemKind;
use crate::chompy::Task;
use crate::rover::parts::{self, Slot};
use glam::{Quat, Vec3};

impl Game {
    /// Whether this part could go on the rover here and now: anywhere it
    /// stands still on its wheels, however steep.
    pub fn could_fit(&self, item: usize) -> bool {
        self.stands_for_it() && self.next_slot(item).is_some()
    }

    /// Standing still on its wheels.
    fn stands_for_it(&self) -> bool {
        let r = &self.rover;
        !r.tipped() && r.grounded_wheels() >= 3 && r.vel.length() < 0.3
    }

    /// The places this can go as things are. With a trailer on there is no getting at the tail
    /// or behind it, and a frame wants room to stand.
    pub fn slots_for(&self, item: usize) -> impl Iterator<Item = Slot> + use<> {
        let trailer = self.trailer.as_ref().is_some_and(|t| t.hitched);
        let kind = self.items[item].kind;
        let backed_up = kind == ItemKind::LadderFrame && (trailer || !self.room_behind());
        kind.slots().iter().copied().filter(move |slot| match slot {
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

    /// There is somewhere to bolt it on that has nothing in it.
    pub(super) fn room_for(&self, item: usize) -> bool {
        self.items[item].kind.bolts_on() && self.slots_for(item).any(|slot| parts::in_slot(&self.items, slot).is_none())
    }

    /// What is bolted on and could be taken off here and now, and where each is in the world.
    pub fn could_strip(&self) -> impl Iterator<Item = (usize, Vec3)> {
        let stands = self.stands_for_it() && self.arm.held.is_none();
        let trailer = self.trailer.as_ref().is_some_and(|t| t.hitched);
        parts::fitted(&self.items).filter(move |(_, slot, kind)| stands && kind.bolts_on() && !(trailer && *slot == Slot::Frame)).map(|(i, slot, kind)| (i, self.bolted_at(slot, kind).0))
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
