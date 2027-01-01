// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Sliding wings. A single one lifts its own side. Together they bank into turns
//! and trim to follow the flight path, trading height for speed.
use super::{Controls, Rover};
use crate::{cargo::ItemKind, world::World};
use glam::{Vec2, Vec3, Vec3Swizzles};
use crate::noise::smoothstep;

/// Sample a whole hillside along the wind. The air starts turning up
/// before the foot of a cliff and spills over the lip. Water covers
/// submerged slopes, and well above a ridge the flow levels out again.
pub fn airflow(world: &World, at: Vec3, wind: Vec2) -> Vec3 {
    let speed = wind.length();
    if speed < 0.01 { return Vec3::ZERO; }
    let surface = |p: Vec2| world.height(p.x, p.y).max(world.water_level(p.x, p.y));
    let p = at.xz();
    let height = at.y - surface(p);
    let run = wind / speed * 24.;
    let rise = surface(p + run) - surface(p - run);
    let slope = (rise / 48.).clamp(-0.32, 1.) * (1. - smoothstep(6., 48., height));
    // Boundary layer keeps the wheels in charge on the run-up.
    let exposed = 0.24 + 0.76 * smoothstep(0.4, 7., height);
    Vec3::new(wind.x, speed * slope, wind.y) * (exposed / (1. + slope * slope).sqrt())
}

pub(super) const ROOT: f32 = 0.46;
pub const PANELS: usize = 6;
pub const STEP: f32 = 0.26;

impl Rover {
    pub fn paired_wings(&self) -> bool {
        self.spec.bolted[..2] == [Some(ItemKind::GullWing); 2]
    }

    pub(super) fn glide(&mut self, world: &World, input: &Controls, dt: f32, wind: Vec2) {
        let [left, right, _] = self.spec.bolted.map(|k| k == Some(ItemKind::GullWing));
        if !left && !right {
            self.spread = 0.;
            return;
        }
        let up = self.up();
        let across = self.rot * Vec3::X;
        let forward = self.forward();
        let mut reach = if input.jets { (self.spread + dt * 2.8).min(1.) } else { (self.spread - dt * 4.).max(0.) };
        if reach == 0. {
            self.spread = 0.;
            return;
        }
        // Spring-loaded slides give way to a bank or a post. Both sides
        // share a cable, so the clear side comes in with the blocked one.
        let span = STEP * (PANELS - 1) as f32;
        for (slot, kind) in self.spec.bolts().filter(|(_, k)| *k == ItemKind::GullWing) {
            let root = self.spec.place(slot, kind).0;
            for i in 1..PANELS {
                let extension = (i as f32 * STEP).min(span * reach);
                let p = self.pos + self.rot * root + across * root.x.signum() * extension;
                if p.y < world.ground(p.x, p.z).hard + 0.11 ||
                    world.solids_near(p.x, p.z).any(|ob| {
                        let q = ob.to_local(p).abs() - ob.half;
                        q.y < 0.1 && q.x.max(q.z) < 0.31
                    }) {
                    reach = ((extension - STEP) / span).max(0.);
                    break;
                }
                if extension >= span * reach { break; }
            }
        }
        self.spread = reach;
        let v = self.vel - airflow(world, self.pos, wind);
        let speed = v.dot(forward).clamp(0., 30.);
        if speed < 1. || reach == 0. || self.swimming() { return; }
        let steer = input.steer.clamp(-1., 1.);
        let sink = -v.dot(up);
        let slip = v.dot(across);
        let incidence = sink.atan2(speed);
        // Lift perpendicular to travel. Below flying speed the nose falls
        // through, and pulling back too hard only adds drag.
        let air = (forward * v.dot(forward) - up * sink).normalize();
        let flare = (-input.throttle).max(0.);
        let lift = (0.81 + 2.1 * incidence + flare * 0.25).clamp(-0.55, 1.28);
        let drag = 0.075 + 0.065 * lift * lift + flare * 0.25;
        let force = (across.cross(air) * (1.8 * lift) - air * drag) * (2.0 * reach * speed * speed);
        let centre = self.centre_of_mass();
        if left != right {
            let at = centre + across * (if left { -1. } else { 1. }) * (ROOT + span * reach * 0.5);
            self.shove(at, force * 0.5);
            return;
        }
        self.shove(centre, force - across * (slip * speed * reach * 0.55));
        let rate = self.rot.inverse() * self.ang;
        // Ease the nose down as the climb steepens. Without damping a
        // burst of power pitches the rover up until it stalls, then
        // sends it diving through the next landing spot.
        let path = -0.17 + 0.28 * self.roars();
        let ease = ((air.y - path) * 0.32).clamp(-0.09, 0.16);
        let pitch = 0.066 + flare * 0.13 - incidence - ease;
        let roll = -steer * 0.48 - across.y;
        let yaw = across.y * 0.85 - slip / speed * 3.;
        let trim = Vec3::new(56. * pitch - 12. * rate.x, 7. * (yaw - rate.y), 42. * roll - 10. * rate.z);
        self.twist += self.rot * (self.spec.inertia() * trim) * (speed / 11.).min(2.) * reach;
    }
}
