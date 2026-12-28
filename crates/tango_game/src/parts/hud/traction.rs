// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::{AMBER, CASE, DIM, GLOW, mono};
#[cfg(test)]
use bevy::prelude::Vec2;
use bevy_egui::egui::{self, Align2, Stroke, Vec2 as V2};
use tango_core::rover::{GRAVITY, Rover, STEP};

#[derive(Default)]
pub struct Traction {
    load: [f32; 4],
    skid: [f32; 4],
}

impl Traction {
    // Read every suspension tick. Damp the springs and hold brief skids
    // long enough to see even when they start and end between frames.
    pub fn sample(&mut self, rover: &Rover) {
        let static_load = rover.spec.mass * GRAVITY / 4.0;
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

    pub(super) fn draw(&self, ui: &mut egui::Ui, rover: &Rover) {
        let (rect, _) = ui.allocate_exact_size(V2::new(88.0, 46.0), egui::Sense::hover());
        let paint = ui.painter();
        let centre = rect.min + V2::new(62.0, 23.0);
        let axle = V2::new(13.0, 0.0);
        let spine = V2::new(0.0, 11.5);
        let line = Stroke::new(2.0_f32, DIM);
        paint.line_segment([centre - spine, centre + spine], line);
        for mid in [centre - spine, centre + spine] {
            paint.line_segment([mid - axle, mid + axle], line);
        }
        let mut lift = false;
        for (i, w) in rover.wheels.iter().enumerate() {
            let hub = centre + if i < 2 { -spine } else { spine }
                + if i % 2 == 0 { -axle } else { axle };
            let (sin, cos) = w.steer.sin_cos();
            let down = V2::new(-sin, cos);
            let side = V2::new(cos, sin);
            let loose = !w.grounded;
            lift |= loose;
            let edge = if loose { AMBER } else { DIM };
            // Hollow tyre off the ground. Five tread bars show load.
            let x = side * 6.0;
            let y = down * 9.0;
            paint.add(egui::Shape::convex_polygon(
                vec![hub - x - y, hub + x - y, hub + x + y, hub - x + y],
                CASE, Stroke::new(1.5_f32, edge),
            ));
            if !loose {
                let bars = (self.load[i] * 3.0).round().clamp(1.0, 5.0) as i32;
                let ink = if self.skid[i] > 0.0 { AMBER } else { GLOW };
                for k in 0..bars {
                    let row = hub + down * (6.0 - k as f32 * 3.0);
                    paint.line_segment([row - side * 4.0, row + side * 4.0], Stroke::new(2.0_f32, ink));
                }
            }
        }
        let slip = self.skid.iter().any(|&s| s > 0.0);
        let label = if slip { "SLIP" } else if lift { "LIFT" } else { "GRIP" };
        paint.text(rect.left_center(), Align2::LEFT_CENTER, label, mono(13.0),
            if lift || slip { AMBER } else { GLOW });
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
