// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Gentle beaches with a road close by, where something could wash in and a
//! rover could go for it: `cargo run --release -p tango_core --example shore`.

use tango_core::game::Game;
use tango_core::glam::{Vec2, Vec3Swizzles};

fn main() {
    let game = Game::new(42);
    let w = &game.world;
    let village = Vec2::new(2600.0, 2400.0);
    let mut found: Vec<Vec2> = Vec::new();
    for r in &w.roads {
        for p in r.pts.iter().step_by(3).map(|p| p.xz()) {
            for k in 0..16 {
                let d = Vec2::from_angle(k as f32 * std::f32::consts::TAU / 16.0);
                for m in 2..30 {
                    let q = p + d * m as f32 * 2.0;
                    let (h, out) = (w.height(q.x, q.y), q + d * 6.0);
                    let good = (0.12..0.35).contains(&h) && w.slope_at(q.x, q.y) < 0.3 && w.height(out.x, out.y) < -0.05 && w.off_road(q.x, q.y, 1.0);
                    if good && found.iter().all(|f| f.distance(q) > 25.0) {
                        println!("{:<16} {:.0},{:.0} slope {:.2}, {} m from the road, {:.0} from the village", r.name, q.x, q.y, w.slope_at(q.x, q.y), m * 2, q.distance(village));
                        found.push(q);
                        break;
                    }
                }
            }
        }
    }
}
