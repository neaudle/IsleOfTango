// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::{Game, STEP};
use crate::people;
use glam::Vec3;

impl Game {
    pub(super) fn step_community(&mut self) {
        self.step_kickabouts();
        self.step_leaps();
        self.step_residents();
        self.step_rods();
    }

    fn step_residents(&mut self) {
        // What it is saying with its body, to anybody placed to see it.
        let lit = self.rover.lamps(self.light()).0;
        self.body.step(&self.rover, lit, self.lights_asked(), STEP);
        let gesture = self.body.showing();
        // Throttle on, wheels going round, and the machine going nowhere. It
        // lingers a while after the driver lets up, and is over once it rolls.
        let r = &self.rover;
        let (pace, radius) = (r.speed(), r.spec.wheel_radius);
        let spinning = r.wheels.iter().any(|w| (w.spin * radius - pace).abs() > 0.6);
        // Up against something solid it is not stuck, it is being stopped:
        // nobody helps a machine through a wall or a neighbour.
        let way = r.throttle.signum();
        let lead = r.pos + r.rot * (r.spec.body_offset + Vec3::Z * (-way.signum() * r.spec.body_half.z - way * 0.3));
        let wall = self.world.obstacles_near(lead.x, lead.z).any(|ob| {
            let q = ob.to_local(lead).abs();
            q.x < ob.half.x + 0.3 && q.z < ob.half.z + 0.3 && q.y < ob.half.y + 0.4
        });
        let flat = |p: Vec3| glam::Vec2::new(p.x - lead.x, p.z - lead.z).length();
        let body = self.people.iter().any(|p| p.outdoors() && !matches!(p.doing, people::Doing::Pushing(_)) && flat(p.pos) < 0.75);
        let trying = r.throttle.abs() > 0.4 && spinning && r.vel.length() < 0.35 && !r.tipped() && !r.swimming() && !wall && !body;
        self.bogged = if trying { self.bogged + STEP } else if r.vel.length() > 1.5 { 0.0 } else { (self.bogged - 0.25 * STEP).max(0.0) };
        let around = people::Around {
            chores: &self.chores,
            gesture,
            world: &self.world,
            rover: &mut self.rover,
            trailer: self.trailer.as_mut(),
            drays: &mut self.drays,
            arm: &mut self.arm,
            items: &mut self.items,
            clock: self.clock,
            over: self.over,
            bogged: self.bogged,
        };
        people::step(&mut self.people, around, STEP);
        if let Some(trailer) = &mut self.trailer {
            people::trailer::round(&mut self.people, &self.world, &self.items, trailer);
            people::trailer::meet(&mut self.people, &self.world, trailer, STEP);
        }
        people::drays::meet(&mut self.people, &self.world, &mut self.drays, STEP);
    }

    fn step_kickabouts(&mut self) {
        let held = self.arm.held.map(|h| h.item);
        let r = &self.rover;
        let trailer = self.trailer.as_ref().filter(|t| t.hitched);
        let aboard = |items: &[crate::cargo::Item], i: usize| {
            let q = r.rot.inverse() * (items[i].pos - r.pos);
            held == Some(i) || r.spec.over_lid(q) && items[i].vel.distance(r.vel) < 1.0 || trailer.is_some_and(|t| t.holds(items[i].pos))
        };
        people::thanks::credit(&mut self.items, r, aboard, STEP);
        self.siding.no_favour(&mut self.items, held);
        self.kickabouts.step(&self.world, &mut self.people, &mut self.items, r, aboard, &self.lamplight, self.clock, STEP);
        self.umbrellas.step(&self.world, &self.weather, &mut self.people, &mut self.items, r, aboard, self.clock, STEP);
    }

    pub(super) fn step_otters(&mut self) {
        let Some(otters) = &mut self.otters else { return };
        let night = super::sun_height((self.clock.rem_euclid(super::DAY) / 60.0) as f32) < super::DUSK;
        otters.step(&self.world, &self.rover, night, STEP);
    }
}
