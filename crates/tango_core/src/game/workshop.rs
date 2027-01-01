// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The world waits while the driver tries builds. Keep only the parts touched by
//! each exchange, plus the suspension and drive state lost in a rebuild.
use super::Game;
use crate::cargo::{ADRIFT, Item};
use crate::chompy::Task;
use crate::rover::{Rover, build::Build, parts::{self, Slot}};
use glam::{Quat, Vec3, Vec3Swizzles};

const FIT_RANGE: f32 = 4.0;

#[derive(Debug)]
pub struct BuildPlan {
    pub order: Vec<(Slot, Option<usize>)>,
    old: Vec<usize>,
    pub rack: Vec<(usize, Vec3)>,
}

pub struct Exchange {
    rover: Rover,
    parts: Vec<(usize, Item)>,
}

impl Exchange {
    pub fn undo(self, game: &mut Game) {
        game.rover = self.rover;
        game.arm.spec.base.x = game.rover.socket.x();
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

    pub fn roadside_builds(&self) -> bool {
        !self.builds.is_empty() && self.stands_for_it() && self.hands_free()
            && self.can_take_picker().is_none() && !self.at_workshop()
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

    /// Only loose spares the driver has actually acquired. Leave other people's
    /// loads alone and keep the local tray responsible for anything in reach.
    pub fn away_parts(&self) -> impl Iterator<Item = usize> {
        self.items.iter().enumerate().filter_map(|(i, it)| {
            (it.acquired && !it.carried && it.kind.comes_off()
                && !self.on_rover(i) && !self.on_trailer(i)
                && (it.pos.distance(self.rover.pos) >= 5.0 || !self.same_floor(it.pos)))
                .then_some(i)
        })
    }

    pub fn recover_part(&mut self, i: usize) -> Result<Exchange, &'static str> {
        if !self.at_workshop() || !self.away_parts().any(|j| j == i) {
            return Err("Part unavailable.");
        }
        let exchange = Exchange { rover: self.rover.clone(), parts: vec![(i, self.items[i].clone())] };
        self.store_part(i);
        Ok(exchange)
    }

    fn store_part(&mut self, i: usize) {
        let it = &mut self.items[i];
        it.acquired = true;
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

    pub fn current_build(&self) -> Build {
        Build::of(&self.rover, &self.items)
    }

    /// Put the rover together as written down, as one undo step. Nothing if it
    /// already is.
    pub fn fit_build(&mut self, build: &Build) -> Result<Option<Exchange>, String> {
        let plan = self.build_order(build)?;
        if plan.order.is_empty() && self.set_up_as(build) {
            return Ok(None);
        }
        let exchange = self.exchange(&plan.order, plan.old);
        for (i, p) in plan.rack {
            self.load_spare(i, p);
        }
        self.adjust(build.socket, build.ride);
        Ok(Some(exchange))
    }

    pub fn set_up_as(&self, build: &Build) -> bool {
        (build.socket, build.ride) == (self.rover.socket, self.rover.spec.ride)
    }

    /// Keep matching parts in place. Reuse anything coming off before
    /// reaching for spares, including when two mounts trade parts.
    pub fn build_order(&self, build: &Build) -> Result<BuildPlan, String> {
        let roadside = !self.at_workshop();
        if roadside {
            if !self.roadside_builds() { return Err("Park on solid ground with Chompy free.".into()); }
            if [Slot::Frame, Slot::Bed].into_iter().any(|s|
                parts::in_slot(&self.items, s).map(|i| self.items[i].kind) != build.at(s)) {
                return Err("Change the frame or bed at a workshop.".into());
            }
        }
        let mut order = Vec::new();
        let mut available = Vec::new();
        for (i, slot, kind) in parts::fitted(&self.items) {
            if kind.comes_off() && build.at(slot) != Some(kind) {
                available.push(i);
                if build.at(slot).is_none() {
                    order.push((slot, None));
                }
            }
        }
        if roadside {
            available.extend(self.nearby_parts().filter(|&i| self.on_rover(i)));
        } else {
            available.extend(self.stored_parts());
            available.extend(self.nearby_parts());
        }
        for &(slot, kind) in &build.parts {
            if parts::in_slot(&self.items, slot).is_some_and(|i| self.items[i].kind == kind) {
                continue;
            }
            let Some(n) = available.iter().position(|&i| self.items[i].kind == kind) else {
                if roadside { return Err(format!("Missing {}. Pack it on the rack first.", kind.name())); }
                if self.away_parts().any(|i| self.items[i].kind == kind) {
                    return Err(format!("Missing {}. Recover it in Pack.", kind.name()));
                }
                return Err(format!("Bring a {} to the workshop.", kind.name()));
            };
            order.push((slot, Some(available.remove(n))));
        }
        let old = if order.is_empty() { Vec::new() } else { self.check_order(&order, roadside)? };
        let mut rack = Vec::new();
        if roadside {
            // Incoming parts vacate their spots together. A part moving between
            // mounts never needs a spot, even on a completely full bed.
            let incoming: Vec<_> = order.iter().filter_map(|&(_, i)| i).collect();
            let extras = old.iter().copied().filter(|i| !incoming.contains(i));
            rack = self.plan_load(extras, &incoming)
                .map_err(|_| "No room for removed parts. Clear the rack or use a workshop.")?;
        }
        Ok(BuildPlan { order, old, rack })
    }

    /// Preview a rearrangement using the same clearance and mounting rules as fitting.
    pub fn can_rearrange(&self, order: &[(Slot, Option<usize>)]) -> bool {
        self.check_order(order, false).is_ok()
    }

    /// Validate against the finished rover, so wheels can arrive or leave with
    /// their frame. Nothing moves until every displaced part has somewhere to go.
    fn check_order(&self, order: &[(Slot, Option<usize>)], roadside: bool) -> Result<Vec<usize>, &'static str> {
        const INVALID: &str = "These parts no longer fit here.";
        if (!roadside && !self.at_workshop()) || order.is_empty() {
            return Err(INVALID);
        }
        let frame = order.iter().find(|(s, _)| *s == Slot::Frame);
        let hubs = match frame {
            Some((_, Some(_))) => 6,
            Some((_, None)) => {
                if (0..self.items.len()).any(|j| self.on_rover(j)) {
                    return Err("Unload the bed before shortening the rover.");
                }
                if parts::fitted(&self.items).any(|(_, s, _)| s.on_extension() && !order.contains(&(s, None))) {
                    return Err(INVALID);
                }
                4
            }
            None => self.rover.wheels.len(),
        };
        let after = |slot| match order.iter().find(|(s, _)| *s == slot) {
            Some((_, part)) => part.and_then(|i| self.items.get(i)).map(|it| it.kind),
            None => parts::in_slot(&self.items, slot).map(|i| self.items[i].kind),
        };
        for (i, side) in [(2, Slot::Left), (3, Slot::Right)] {
            if let Some(kind) = after(Slot::Twin(i))
                && (after(Slot::Wheel(i)) != Some(kind) || after(side).is_some()) {
                return Err("Outer tyres need matching wheels and clear sides.");
            }
        }
        let loose: Vec<_> = self.nearby_parts().chain(self.stored_parts())
            .filter(|&i| !roadside || self.on_rover(i)).collect();
        let mut old = Vec::new();
        for (n, &(slot, part)) in order.iter().enumerate() {
            if order[..n].iter().any(|&(s, i)| s == slot || (part.is_some() && i == part)) {
                return Err(INVALID);
            }
            if let Some(i) = part {
                let Some(item) = self.items.get(i) else { return Err(INVALID) };
                let moving = item.fitted.is_some_and(|from| order.iter().any(|&(s, _)| s == from && s != slot));
                if slot == Slot::Frame && !self.could_fit(i) {
                    return Err("Leave room behind the rover for the frame.");
                }
                if slot == Slot::Bed && !self.could_fit(i) {
                    return Err("Clear the deck before fitting the bed.");
                }
                if (!moving && !loose.contains(&i)) || !self.slots_with_hubs(i, hubs).any(|s| s == slot) {
                    return Err(INVALID);
                }
            }
            if let Some(i) = parts::in_slot(&self.items, slot) {
                if !self.could_strip().any(|(j, _)| j == i)
                    && !matches!(slot, Slot::Wheel(n) if order.iter().any(|(s, _)| *s == Slot::Twin(n))) {
                    return Err(if slot == Slot::Bed { "Unload before removing the bed." } else { INVALID });
                }
                old.push(i);
            } else if part.is_none() {
                return Err(INVALID);
            }
        }
        Ok(old)
    }

    /// Apply a complete build (including a change of arm alone) in one undo step.
    pub fn workshop_build(&mut self, order: &[(Slot, Option<usize>)], socket: crate::arm::Socket, ride: crate::rover::Ride) -> Result<Exchange, &'static str> {
        let exchange = if order.is_empty() && self.at_workshop() {
            Exchange { rover: self.rover.clone(), parts: Vec::new() }
        } else {
            self.workshop_change(order)?
        };
        self.adjust(socket, ride);
        Ok(exchange)
    }

    fn adjust(&mut self, socket: crate::arm::Socket, ride: crate::rover::Ride) {
        if self.rover.spec.ride != ride {
            self.rover.rebuild(parts::made_of(&self.items, ride));
        }
        self.rover.socket = socket;
        self.arm.spec.base.x = socket.x();
    }

    pub fn workshop_change(&mut self, order: &[(Slot, Option<usize>)]) -> Result<Exchange, &'static str> {
        let old = self.check_order(order, false)?;
        Ok(self.exchange(order, old))
    }

    fn exchange(&mut self, order: &[(Slot, Option<usize>)], old: Vec<usize>) -> Exchange {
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
        if !order.is_empty() { self.refit(); }
        // Hold the frame up until the first suspension step after leaving.
        for (wheel, was) in self.rover.wheels.iter_mut().zip(&exchange.rover.wheels) {
            wheel.grounded = was.grounded;
        }
        exchange
    }
}

impl Game {
    /// Centre and half extents in the rover's axes, including any rotation of
    /// the load. Use the same envelope for the packing plan and clearance.
    pub fn rack_bounds(&self, i: usize) -> (Vec3, Vec3) {
        let it = &self.items[i];
        let inv = self.rover.rot.inverse();
        let axes = glam::Mat3::from_quat(inv * it.rot);
        (inv * (it.pos - self.rover.pos), axes.abs() * it.half)
    }

    /// Level resting places in chassis space. Long pieces bridge both end
    /// rails, with the overhang behind the rover to leave the arm clear.
    pub fn packing_places(&self, i: usize) -> Result<Vec<Vec3>, &'static str> {
        self.clear_places(i, &[])
    }

    fn clear_places(&self, i: usize, leaving: &[usize]) -> Result<Vec<Vec3>, &'static str> {
        use crate::cargo::RAIL_T;
        let spec = &self.rover.spec;
        let (front, back) = spec.rack();
        let h = self.items[i].half;
        let gap = 0.005;
        let side = spec.body_half.x - RAIL_T - h.x - gap;
        let length = back - front;
        if length < 0.01 { return Err("Fit a bed first."); }
        if side < 0.0 { return Err("Too wide for the rack."); }
        let bridge = h.z * 2.0 > length - 2.0 * (RAIL_T + gap);
        let (start, end, height) = if bridge {
            if h.z * 2.0 < length || h.z > length - 0.04 {
                return Err("Try a longer bed.");
            }
            (front + h.z, front + h.z, spec.rails)
        } else {
            (front + RAIL_T + gap + h.z, back - RAIL_T - gap - h.z, 0.0)
        };
        let y = spec.body_offset.y + spec.body_half.y + height + h.y + 0.002;
        let mut places: Vec<Vec3> = Vec::new();
        let narrow = h.x * 2.0 <= spec.body_half.x - RAIL_T - gap * 2.0;
        let xs = if narrow { [-side, side, 0.] } else { [0., -side, side] };
        for z in [start, end, (start + end) * 0.5] {
            for x in xs {
                let p = Vec3::new(x, y, z);
                if places.iter().any(|q| p.distance(*q) < 0.03) { continue; }
                if self.items.iter().enumerate().any(|(j, it)| {
                    if j == i || it.carried || it.pos.distance_squared(self.rover.pos) > 9.0 || leaving.contains(&j) { return false; }
                    let (centre, extent) = self.rack_bounds(j);
                    (centre - p).abs().cmplt(extent + h + Vec3::splat(0.002)).all()
                }) { continue; }
                places.push(p);
            }
        }
        if places.is_empty() { return Err("No clear spot. Move cargo or unpack a spare."); }
        Ok(places)
    }

    pub fn workshop_cargo(&mut self, i: usize, place: Option<usize>) -> Result<Exchange, &'static str> {
        if !self.at_workshop() || !(self.nearby_parts().any(|j| i == j) || self.stored_parts().any(|j| i == j)) {
            return Err("Part out of reach.");
        }
        let exchange = Exchange { rover: self.rover.clone(), parts: vec![(i, self.items[i].clone())] };
        if let Some(n) = place {
            let p = *self.packing_places(i)?.get(n).ok_or("Choose a clear spot.")?;
            self.load_spare(i, p);
        } else {
            self.store_part(i);
        }
        Ok(exchange)
    }
}

impl Game {
    /// Parts needed in addition to what travels with us. A different mount
    /// doesn't require a spare. Count each real part only once.
    pub fn packing_list(&self, build: &Build) -> Result<Vec<(usize, Vec3)>, String> {
        let mut need: Vec<_> = build.parts.iter().map(|&(_, k)| k).collect();
        for (i, it) in self.items.iter().enumerate() {
            if (it.fitted.is_some() || self.on_rover(i))
                && let Some(n) = need.iter().position(|&k| k == it.kind)
            {
                need.swap_remove(n);
            }
        }
        let mut stock = Vec::new();
        for i in self.stored_parts().chain(self.nearby_parts()) {
            if !self.on_rover(i) && let Some(n) = need.iter().position(|&k| k == self.items[i].kind) {
                need.swap_remove(n);
                stock.push(i);
            }
        }
        if let Some(k) = need.first() {
            let count = need.iter().filter(|&kind| kind == k).count();
            if self.away_parts().any(|i| self.items[i].kind == *k) {
                return Err(format!("Missing {} x {count}. Recover in Pack from the parts tray.", k.name()));
            }
            return Err(format!("Missing {} x {count}. Bring to the workshop.", k.name()));
        }
        if stock.is_empty() {
            return Err("All parts for this build are fitted or aboard.".into());
        }
        self.plan_load(stock, &[])
    }

    fn plan_load(&self, stock: impl IntoIterator<Item = usize>, leaving: &[usize]) -> Result<Vec<(usize, Vec3)>, String> {
        let mut options = Vec::new();
        for i in stock {
            options.push((i, self.clear_places(i, leaving)?));
        }
        // Try the least flexible pieces first. For identical pieces only
        // search combinations of spots, never permutations of the same load.
        options.sort_by_key(|(i, spots)| (spots.len(), self.items[*i].kind.name()));
        let mut plan = Vec::new();
        if self.arrange_spares(&options, &mut plan, 0) {
            Ok(plan)
        } else {
            Err("Set won't fit together. Try a longer bed or pack single parts.".into())
        }
    }

    fn arrange_spares(&self, options: &[(usize, Vec<Vec3>)], plan: &mut Vec<(usize, Vec3)>, start: usize) -> bool {
        let Some(((i, spots), rest)) = options.split_first() else { return true };
        let item = &self.items[*i];
        for (n, &p) in spots.iter().enumerate().skip(start) {
            if plan.iter().any(|&(j, q)| (q - p).abs().cmplt(self.items[j].half + item.half + Vec3::splat(0.002)).all()) {
                continue;
            }
            plan.push((*i, p));
            let same = rest.first().is_some_and(|(j, _)| self.items[*j].kind == item.kind);
            if self.arrange_spares(rest, plan, if same { n + 1 } else { 0 }) {
                return true;
            }
            plan.pop();
        }
        false
    }

    pub fn pack_build(&mut self, build: &Build) -> Result<Exchange, String> {
        if !self.at_workshop() { return Err("Stop at a workshop first.".into()); }
        let plan = self.packing_list(build)?;
        let mut parts = Vec::new();
        for (i, p) in plan {
            parts.push((i, self.items[i].clone()));
            self.load_spare(i, p);
        }
        Ok(Exchange { rover: self.rover.clone(), parts })
    }

    fn load_spare(&mut self, i: usize, p: Vec3) {
        self.items[i].acquired = true;
        self.items[i].carried = false;
        self.items[i].stand(self.rover.pos + self.rover.rot * p, self.rover.rot);
    }
}
