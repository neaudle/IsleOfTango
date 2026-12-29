// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Nose up. Each tyre fills from the bottom with strut load. An empty
//! outline means airborne, a single bar means touching but barely loaded.
//! Skidding tyres get an amber pair of tracks outside the wheel. The shafts
//! that turn are lit, the dead ones dim, and a bar across a lit pair is its
//! differential locked.

use super::*;
use tango_core::rover::{GRAVITY, Wheel};

fn slipping(w: &Wheel) -> bool {
    w.grounded && w.load > 0.0 && w.slip > 0.35
}

fn bars(w: &Wheel, share: f32) -> usize {
    if !w.grounded {
        return 0;
    }
    // A broad middle band keeps the display quiet on level roads.
    1 + usize::from(w.load >= share * 0.6) + usize::from(w.load >= share * 1.4)
}

pub(super) fn draw(p: &egui::Painter, origin: Pos2, s: f32, rover: &Rover) -> bool {
    let share = rover.spec.mass * GRAVITY / rover.wheels.len() as f32;
    let centre = origin + V2::new(24.0, 44.0) * s;
    let line = |a, b, width, ink| {
        p.line_segment([a, b], Stroke::new((width + 2.5) * s, Color32::BLACK));
        p.line_segment([a, b], Stroke::new(width * s, ink));
    };
    let span = 26.0 * s;
    let nose = centre - V2::Y * span;
    line(nose, centre + V2::Y * span, 2.0, if rover.spec.all_driven() { GLOW } else { DIM });
    for side in [-1.0, 1.0] {
        line(nose + V2::new(5.0 * side, 0.0) * s, nose - V2::Y * 5.0 * s, 2.0, GLOW);
    }
    let mut skid = false;
    for (i, (mount, w)) in rover.spec.wheels.iter().zip(&rover.wheels).enumerate() {
        // An end up on blocks has no tyres to read.
        if rover.spec.axles.get(i / 2) == Some(&false) {
            continue;
        }
        let side = mount.attach.x.signum();
        // Space the axle rows evenly so the tyres stay distinct at short wheelbases.
        let row = if mount.attach.z < 0.0 { -1.0 } else if rover.spec.axle && mount.attach.z < tango_core::kit::axle::Z { 0.0 } else { 1.0 };
        let hub = centre + V2::new(side * 14.0, row * 25.0) * s;
        line(Pos2::new(centre.x, hub.y), hub, 2.0, if mount.driven { GLOW } else { DIM });
        if w.locked {
            line(Pos2::new(centre.x, hub.y - 3.5 * s), Pos2::new(centre.x, hub.y + 3.5 * s), 7.0, GLOW);
        }
        let ink = if slipping(w) {
            skid = true;
            for y in [-3.0, 3.0] {
                line(hub + V2::new(side * 9.0, y) * s, hub + V2::new(side * 13.0, y - 3.0) * s, 2.0, AMBER);
            }
            AMBER
        } else {
            GLOW
        };
        let (sin, cos) = w.steer.sin_cos();
        let across = V2::new(cos, sin) * s;
        let down = V2::new(-sin, cos) * s;
        let tyre = |half: f32, color| {
            let x = across * half;
            let y = down * (half + 4.0);
            p.add(egui::Shape::convex_polygon(vec![hub - x - y, hub + x - y, hub + x + y, hub - x + y], color, Stroke::NONE));
        };
        tyre(7.0, Color32::BLACK);
        tyre(5.5, ink);
        tyre(4.0, CASE);
        for i in 0..bars(w, share) {
            let mid = hub + down * (5.0 - i as f32 * 5.0);
            p.line_segment([mid - across * 3.0, mid + across * 3.0], Stroke::new(3.5 * s, ink));
        }
    }
    skid
}

#[test]
fn fitting_the_trailing_axle_gives_each_tyre_its_own_reading() {
    let mut play = Play::fresh(42);
    play.game.fit(tango_core::kit::Fitting::Axle);
    for _ in 0..60 {
        play.game.tick(&Default::default(), 1.0 / 60.0);
    }
    let ctx = egui::Context::default();
    let frame = ctx.run(Default::default(), |ctx| osd(ctx, &play));
    let mut hubs = Vec::new();
    for shape in frame.shapes {
        if let egui::Shape::Path(path) = shape.shape
            && path.fill == CASE
        {
            let hub = Rect::from_points(&path.points).center();
            assert!(hubs.iter().all(|other: &Pos2| other.distance(hub) >= 24.0 * scale(&ctx)));
            hubs.push(hub);
        }
    }
    assert_eq!(hubs.len(), 6);
}

#[test]
fn a_handbrake_turn_marks_only_the_sliding_tyres() {
    use crate::input::tests::{driving_desk, hold, play};
    use KeyCode::*;

    let mut app = driving_desk();
    let ctx = egui::Context::default();
    for _ in 0..75 {
        hold(&mut app, &[KeyW]);
    }
    for _ in 0..45 {
        hold(&mut app, &[KeyD, Space]);
        let driver = play(&app);
        let tyres = &driver.game.rover.wheels;
        let sliding = tyres.iter().filter(|w| w.load > 0.0 && w.slip > 0.35).count();
        if sliding > 0 && sliding < tyres.len() {
            let frame = ctx.run(Default::default(), |ctx| osd(ctx, driver));
            let amber = frame.shapes.iter().filter(|s| matches!(&s.shape, egui::Shape::Path(path) if path.fill == AMBER));
            assert_eq!(amber.count(), sliding);
            return;
        }
    }
    panic!("no partial skid in the turn");
}
