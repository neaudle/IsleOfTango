// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::{AMBER, CASE, DIM, GLOW, console::Board};
#[cfg(test)]
use bevy::prelude::Vec2;
use tango_core::rover::{GRAVITY, Rover, STEP};

#[derive(Default)]
pub struct Traction {
    load: [f32; 6],
    skid: [f32; 6],
}

impl Traction {
    // Read every suspension tick. Damp the springs and hold brief skids
    // long enough to see even when they start and end between frames.
    pub fn sample(&mut self, rover: &Rover) {
        let static_load = rover.spec.mass * GRAVITY / rover.wheels.len() as f32;
        for (i, w) in rover.wheels.iter().enumerate() {
            let weight = (w.load / static_load).min(2.0);
            self.load[i] += (weight - self.load[i]) * (STEP / 0.065);
            self.skid[i] = if w.load <= 0.0 {
                0.0
            } else if w.slip > 0.35 {
                0.14
            } else {
                (self.skid[i] - STEP).max(0.0)
            };
        }
    }

    /// The rover from above, nose up, about `centre`. A tyre fills with
    /// the load on it, goes amber as it skids and hollow off the ground.
    pub(super) fn draw(&self, b: &Board, centre: (f32, f32), rover: &Rover) {
        let (axle, spine) = (17.0, 14.0);
        b.path(&[(centre.0, centre.1 - spine), (centre.0, centre.1 + spine)], 2.0, DIM);
        // Three axles share the height of two, on smaller tyres.
        let axles = rover.wheels.len() / 2;
        let small: f32 = if axles > 2 { 0.72 } else { 1.0 };
        let row = |k: usize| spine * small.recip().min(1.2) * (2.0 * k as f32 / (axles - 1) as f32 - 1.0);
        for y in (0..axles).map(row) {
            b.line((centre.0 - axle, centre.1 + y), (centre.0 + axle, centre.1 + y), 2.0, DIM);
        }
        b.fill(&[(centre.0 - 4.0, centre.1 - 4.0), (centre.0, centre.1 - 10.0), (centre.0 + 4.0, centre.1 - 4.0)], DIM);
        for (i, w) in rover.wheels.iter().enumerate() {
            let hub = (centre.0 + if i % 2 == 0 { -axle } else { axle }, centre.1 + row(i / 2));
            let (sin, cos) = w.steer.sin_cos();
            let turn = |x: f32, y: f32| {
                let y = y * small;
                (hub.0 + x * cos - y * sin, hub.1 + x * sin + y * cos)
            };
            let tyre = |x: f32, y: f32| [turn(-x, -y), turn(x, -y), turn(x, y), turn(-x, y)];
            let skid = self.skid[i] > 0.0;
            if skid {
                b.fill(&tyre(10.0, 13.5), AMBER.gamma_multiply(0.22));
            }
            b.fill(&tyre(7.0, 10.5), if skid || !w.grounded { AMBER } else { DIM });
            b.fill(&tyre(5.4, 8.9), CASE);
            if w.grounded {
                let bars = (self.load[i] * 3.0).round().clamp(1.0, 5.0) as i32;
                for k in 0..bars {
                    let y = 6.6 - k as f32 * 3.3;
                    b.line(turn(-4.0, y), turn(4.0, y), 2.2, if skid { AMBER } else { GLOW });
                }
            }
        }
    }
}

// Show both sides of a verge, even while the first wheel is still on the road.
pub fn footing(rover: &Rover) -> String {
    let mut surfaces = rover.wheels.iter().filter(|w| w.grounded).map(|w| w.surface);
    let Some(first) = surfaces.next() else { return "AIR".into() };
    match surfaces.find(|&s| s != first) {
        Some(other) => format!("{} / {}", first.name(), other.name()),
        None => first.name().into(),
    }
}


#[test]
fn traction_recovers_and_ignores_airborne_tread() {
    use tango_core::{rover::RoverSpec, world::{Surface, World}};
    let world = World::bench(Surface::Mud, 0.0, 0.0);
    let mut rover = Rover::parked(RoverSpec::cooler(), &world, Vec2::splat(1000.0), 0.0);
    let mut dial = Traction::default();
    let wheel = &mut rover.wheels[0];
    wheel.grounded = true;
    wheel.surface = Surface::Mud;
    wheel.load = 64.0;
    wheel.slip = 2.0;
    dial.sample(&rover);
    rover.wheels[0].slip = 0.0;
    dial.sample(&rover);
    assert!(dial.skid[0] > 0.0);
    for _ in 0..60 { dial.sample(&rover); }
    assert_eq!(dial.skid[0], 0.0);
    assert!((dial.load[0] - 1.0).abs() < 0.05);
    rover.wheels[1].grounded = true;
    rover.wheels[1].surface = Surface::Rock;
    assert_eq!(footing(&rover), "MUD / ROCK");
    rover.wheels[0].grounded = false;
    assert_eq!(footing(&rover), "ROCK");
}
