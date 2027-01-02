// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Woolgather: the open grass below the Saddle Road, and a dry stone fold at the top of it.
//! The mouth of the fold is downhill, towards the grass, with a wall out to either side
//! to gather in whatever comes up to it. Who lives there is in `flock.rs`.

use crate::world::{Layout, Look, Obstacle, Place, RoadPlan, Surface, World};
use glam::{Vec2, Vec3};

pub const WOOLGATHER: &str = "Woolgather";
/// The middle of the fold, and half of it inside the walls, m.
pub const FOLD: Vec2 = Vec2::new(2870.0, 2326.0);
pub const HALF: Vec2 = Vec2::new(4.6, 3.4);
/// Half the way in, and how far each wing of wall goes out from it, m.
const MOUTH: f32 = 1.6;
const WING: Vec2 = Vec2::new(6.4, 9.0);
/// The middle of the grass they like best, and how far they go over it, m.
pub const GRASS: Vec2 = Vec2::new(2884.0, 2362.0);
pub const RANGE: f32 = 30.0;
/// How high the walls stand, and half how thick they are, m.
const HIGH: f32 = 0.85;
const THICK: f32 = 0.24;

pub(super) fn connect(layout: &mut Layout) {
    layout.roads.push(RoadPlan {
        name: "Woolgather Track",
        kind: Surface::Dirt,
        half_width: 1.1,
        max_grade: 0.2,
        through: vec![(2852.0, 2296.5), (2853.0, 2310.0), (2855.0, 2324.0), (2858.0, 2337.0), (2864.0, 2341.0), (2870.0, 2339.0)],
    });
    layout.places.push(Place { name: WOOLGATHER, pos: FOLD + Vec2::Y * 5.0, radius: 12.0 });
}

/// Whether this is inside the walls, by so much.
pub fn inside(p: Vec2, by: f32) -> bool {
    (p - FOLD).abs().cmplt(HALF - by).all()
}

/// The middle of the way in.
pub fn mouth() -> Vec2 {
    FOLD + Vec2::Y * HALF.y
}

/// Where to head for next to get in there from here, round the walls and not at them.
pub fn way_in(p: Vec2) -> Vec2 {
    if inside(p, 0.0) {
        // Up to the back, and out of the way of the next.
        return Vec2::new(p.x, FOLD.y - 1.0);
    }
    let d = p - FOLD;
    let side = if d.x < 0.0 { -1.0 } else { 1.0 };
    // How far apart the wings are, this far down.
    let open = MOUTH + (WING.x - MOUTH) * ((d.y - HALF.y) / (WING.y - HALF.y)).clamp(0.0, 1.0);
    if d.y > HALF.y && d.x.abs() < open {
        return if d.x.abs() > MOUTH * 0.7 && d.y < WING.y { FOLD + Vec2::Y * (HALF.y + 0.9) } else { mouth() + Vec2::NEG_Y };
    }
    FOLD + if d.y > WING.y {
        Vec2::Y * (WING.y + 1.0)
    } else if d.x.abs() > WING.x + 1.0 {
        Vec2::new(side * (WING.x + 2.0), WING.y + 1.5)
    } else if d.y > -HALF.y {
        // Out from behind the wing first.
        Vec2::new(side * (WING.x + 2.0), d.y.max(HALF.y * 0.5))
    } else {
        Vec2::new(side * (HALF.x + 3.0), d.y - 0.5)
    }
}

/// The walls, in lengths short enough for each to sit on its own ground.
pub(super) fn built(world: &World) -> Vec<Obstacle> {
    if world.place_named(WOOLGATHER).is_none() {
        return Vec::new();
    }
    let (x, z) = (HALF.x + THICK, HALF.y + THICK);
    let mut runs = vec![(Vec2::new(-x, -z), Vec2::new(x, -z))];
    for side in [-1.0, 1.0] {
        let at = |x: f32, z: f32| Vec2::new(side * x, z);
        runs.extend([(at(x, -z), at(x, z)), (at(x, z), at(MOUTH + THICK, z)), (at(MOUTH + THICK, z), WING * Vec2::new(side, 1.0))]);
    }
    let mut out = Vec::new();
    for (a, b) in runs {
        let (long, way) = (a.distance(b), (b - a).normalize());
        let pieces = (long / 1.7).ceil().max(1.0);
        for k in 0..pieces as usize {
            let at = FOLD + a + way * long * (k as f32 + 0.5) / pieces;
            // A little over, so that one runs into the next.
            let half = long / pieces * 0.5 + THICK * 0.5;
            let ends = [-1.0, 0.0, 1.0].map(|e| at + way * half * e).map(|p| world.height(p.x, p.y));
            let (low, high) = (ends.into_iter().fold(f32::MAX, f32::min) - 0.4, ends.into_iter().fold(f32::MIN, f32::max));
            let uneven = 0.06 * (world.scatter(at.x as i32, at.y as i32, 412) - 0.5);
            let top = high + HIGH + uneven;
            out.push(Obstacle {
                building: None,
                look: Look::Drystone,
                centre: Vec3::new(at.x, (top + low) * 0.5, at.y),
                half: Vec3::new(THICK, (top - low) * 0.5, half),
                yaw: way.x.atan2(way.y),
                tint: (world.scatter(at.x as i32, at.y as i32, 413) * 255.0) as u8,
            });
        }
    }
    out
}
