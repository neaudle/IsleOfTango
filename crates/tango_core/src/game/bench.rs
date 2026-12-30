// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The spanners off a charging post, used on what bolts to the rover: any
//! fitting on it or lying near it goes on, comes off or moves about the lid
//! by hand, the crane like the rest. Anywhere else a part is only cargo,
//! and has to be hauled to a post. In a workshop what comes off goes into
//! the stores (`stores.rs`); at a post it is laid on the ground.

use super::{Event, Game};
use crate::game::events::KitEvent;
use crate::kit::{End, Fitting, Spot};
use crate::world::World;
use glam::{Quat, Vec2, Vec3, Vec3Swizzles};

/// How far from the rover a loose part can lie and still be fetched, m.
pub const FETCH: f32 = 7.0;

/// What the spanners say anywhere they are not to be had.
pub const NO_SPANNERS: &str = "NO SPANNERS HERE  stop by a charging post or in the depot workshop";

/// In the order the bench lists them.
const ORDER: [Fitting; 24] = [Fitting::Front, Fitting::Back, Fitting::Drive, Fitting::Battery, Fitting::Tracks, Fitting::Axle,Fitting::Crane, Fitting::Rack, Fitting::Winch, Fitting::Blower, Fitting::Gearbox, Fitting::Controller, Fitting::Rear, Fitting::Locks, Fitting::Pump, Fitting::Gauge, Fitting::Motors, Fitting::Pack, Fitting::Generator, Fitting::Washer, Fitting::Bin, Fitting::Lamps, Fitting::Pennant, Fitting::SurveyOsd];

const NO_ROOM: &str = "NO ROOM BESIDE THE ROVER  clear some floor space first";

/// Where a fitting comes in the bench's list.
fn rank(f: Fitting) -> usize {
    ORDER.iter().position(|o| *o == f).unwrap_or(ORDER.len())
}

impl Game {
    /// The fittings the spanners can work on from here: what is on the
    /// rover, what lies near it and what the stores here have: the driver's
    /// own, on or off, and after those whatever is for sale.
    pub fn bench_parts(&self) -> Vec<usize> {
        let here = self.rover.pos;
        let hall = self.world.hall_at(here.xz());
        let near = |i: usize| {
            let it = &self.items[i];
            !it.carried && self.arm.held.is_none_or(|h| h.item != i) && (it.pos.xz().distance(here.xz()) < FETCH || hall.is_some_and(|h| h.covers(it.pos.xz()))) && (it.pos.y - here.y).abs() < 2.0
        };
        let mut parts: Vec<((bool, usize), usize)> = (0..self.items.len())
            .filter_map(|i| {
                let fitting = Fitting::of(self.items[i].kind)?;
                (self.kit.wears(self.items[i].tag) || near(i) || self.in_stock(i)).then_some(((self.owing(i).is_some(), rank(fitting)), i))
            })
            .collect();
        parts.sort_by_key(|&(order, i)| (order, self.items[i].tag));
        parts.into_iter().map(|(_, i)| i).collect()
    }

    /// Where a fitting is now.
    pub fn spot_of(&self, i: usize) -> Spot {
        let it = &self.items[i];
        let layout = self.kit.layout;
        match Fitting::of(it.kind).filter(|_| self.kit.wears(it.tag)) {
            None => Spot::Ground,
            Some(Fitting::Axle) if layout.rear_steer => Spot::Steer,
            Some(Fitting::Drive) if layout.drive == End::Nose => Spot::Front,
            Some(Fitting::Drive) => Spot::Back,
            Some(f) => layout.mount(f).map_or(Spot::On, Spot::At),
        }
    }

    /// Put a fitting somewhere with the spanners. Says what is in the way
    /// if it will not go.
    pub fn bench_put(&mut self, i: usize, spot: Spot) -> Result<(), &'static str> {
        if !self.at_post() {
            return Err(NO_SPANNERS);
        }
        if !self.bench_parts().contains(&i) {
            return Err("THAT PART IS TOO FAR OFF");
        }
        let goes = |f: &Fitting| match spot {
            Spot::Ground => true,
            Spot::At(m) => f.movable() && (!m.low || *f == Fitting::Winch),
            _ => !f.movable() && f.spots().contains(&spot),
        };
        let Some(fitting) = Fitting::of(self.items[i].kind).filter(goes) else {
            return Err("IT DOES NOT GO THERE");
        };
        let was = self.spot_of(i);
        if was == spot {
            // Off already, and wanted out of the way.
            if spot == Spot::Ground {
                self.store(i);
            }
            return Ok(());
        }
        // Re-pin the steering without disturbing the deck or moving the hook,
        // or turn the drive round to the other axle.
        if matches!(fitting, Fitting::Axle | Fitting::Drive) && was != Spot::Ground && spot != Spot::Ground {
            self.kit.layout = self.kit.layout.with(fitting, spot);
            self.keep_kit();
            return Ok(());
        }
        let held = self.arm.held.map(|h| h.item);
        if fitting == Fitting::Crane && held.is_some() {
            return Err("THE CLAW IS FULL  put that down first");
        }
        if fitting == Fitting::Winch && !self.winch.stowed() {
            return Err("THE HOOK IS OUT  wind it home first");
        }
        // The tow hook is on the front of a winch at the back.
        let astern = |s: Spot| matches!(s, Spot::At(m) if m.on_bumper() == Some(End::Tail));
        if fitting == Fitting::Winch && astern(was) != astern(spot) && self.towing().is_some() {
            return Err("THE WAGON IS ON THE HOOK  let it go first");
        }
        if fitting == Fitting::Axle {
            // The hook moves with the tail.
            if self.towing().is_some() {
                return Err("THE WAGON IS ON THE HOOK  let it go first");
            }
            if held.is_some() {
                return Err("THE CLAW IS FULL  put that down first");
            }
        }
        if matches!(fitting, Fitting::Front | Fitting::Back) && self.towing().is_some() {
            return Err("THE WAGON IS ON THE HOOK  let it go first");
        }
        // The belts go round both pairs of wheels.
        if matches!(fitting, Fitting::Front | Fitting::Back) && self.kit.has(Fitting::Tracks) {
            return Err("THE TRACKS ARE ROUND ITS WHEELS  take those off first");
        }
        if fitting == Fitting::Tracks && spot != Spot::Ground && !self.rover.spec.rolls() {
            return Err("NO WHEELS TO PUT THEM ROUND  it wants both axles");
        }
        // These change what there is of the lid to stand a load on.
        let lid = match fitting {
            Fitting::Winch => [was, spot].iter().any(|s| matches!(s, Spot::At(m) if !m.low)),
            f => matches!(f, Fitting::Crane | Fitting::Rack | Fitting::Blower | Fitting::Pack | Fitting::Generator | Fitting::Washer | Fitting::Bin | Fitting::Axle),
        };
        if lid && (0..self.items.len()).any(|k| k != i && held != Some(k) && self.aboard(k) && !self.binned(k) && !self.in_tow(k)) {
            return Err("THERE IS A LOAD ON THE LID  take it off first");
        }
        if let Spot::At(m) = spot
            && let Some(why) = fitting.clash(m, &self.rover.spec)
        {
            return Err(why);
        }
        // One the depot sells is paid for as it goes on.
        if let Some(price) = self.owing(i) {
            if self.stores.credit < price {
                return Err("NOT ENOUGH IN THE STORES BOOK  jobs off the boards pay into it");
            }
            self.buy(i);
        }
        let before = self.kit.clone();
        self.kit.layout = self.kit.layout.with(fitting, spot);
        if spot == Spot::Ground {
            let tag = self.items[i].tag;
            self.kit.fitted.retain(|t| t != tag);
            if fitting == Fitting::Axle && !self.shuffle() {
                self.kit = before;
                return Err("NO ROOM FOR WHAT IS ON ITS DECK  take something off first");
            }
            if !self.store(i) && !self.lay_beside(i) {
                self.kit = before;
                return Err(NO_ROOM);
            }
            self.record(Event::Kit(KitEvent::Unfitted(i)));
        } else if was == Spot::Ground {
            let start = self.events.len();
            self.seat(i);
            self.note_since(start);
        }
        self.keep_kit();
        if matches!(fitting, Fitting::Crane | Fitting::Axle) {
            self.arm.stow();
        }
        Ok(())
    }

    /// Withdraw the very same part that would otherwise be bolted on.
    pub fn dispense(&mut self, i: usize) -> Result<(), &'static str> {
        if !self.at_post() {
            return Err(NO_SPANNERS);
        }
        if !self.in_stock(i) || self.owing(i).is_some() {
            return Err("CHOOSE A PART FROM YOUR STORES");
        }
        self.lay_beside(i).then_some(()).ok_or(NO_ROOM)
    }

    /// Lay a part on the ground by the rover, where there is room for it.
    fn lay_beside(&mut self, i: usize) -> bool {
        let half = self.items[i].half;
        let radius = half.xz().length();
        let yaw = Quat::from_rotation_y(-self.rover.heading());
        let spec = &self.rover.spec;
        let tyre = spec.tyre_half();
        let out = spec.body_half.x + tyre + tyre.hypot(spec.wheel_radius) + half.x + 0.04;
        let row = [0.0, -0.4, 0.4, -0.8, 0.8];
        let stand = |x: f32, z: f32| {
            let at = (self.rover.pos + yaw * Vec3::new(x, 0.0, z)).xz();
            Vec3::new(at.x, self.world.height(at.x, at.y) + half.y + 0.004, at.y)
        };
        let clear = |p: &Vec3| {
            unbuilt(&self.world, *p, radius + 0.05)
                && (p.y - self.rover.pos.y).abs() < 0.6
                && self.items.iter().enumerate().all(|(k, it)| k == i || it.carried || it.pos.xz().distance(p.xz()) > radius + it.half.length())
                && self.people.iter().all(|r| r.pos.xz().distance(p.xz()) > radius + 0.32)
        };
        // The driver stands on the right to work on it.
        let Some(at) = [out, -out, out + 0.45, -out - 0.45]
            .into_iter()
            .flat_map(|x| row.map(|z| stand(x, z)))
            .find(clear) else { return false };
        let it = &mut self.items[i];
        it.carried = false;
        it.stand(at, yaw);
        true
    }
}

/// Nothing stands within `room` of a spot on the ground.
fn unbuilt(world: &World, p: Vec3, room: f32) -> bool {
    !world.obstacles_near(p.x, p.z).any(|ob| {
        let q = ob.to_local(p);
        q.xz().abs().cmplt(ob.half.xz() + Vec2::splat(room)).all() && q.y.abs() < ob.half.y + 0.3
    })
}
