// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Orbit controls and clearance for the external driving camera.
use bevy::prelude::*;
use tango_core::homes::Home;
use tango_core::world::{Look, World};

pub struct Chase {
    pub held: bool,
    pub orbit: Vec2,
    pub distance: f32,
    extension: f32,
    pub close: bool,
    work_orbit: Vec2,
    work_distance: f32,
    blend: f32,
    /// Something is being aimed, so the view may tip up past level.
    pub aiming: bool,
}

/// The lowest the camera goes round to, and how much further than that the
/// view tips up while something is aimed, radians.
const LEVEL: f32 = -0.25;
const TIP: f32 = 0.7;

impl Default for Chase {
    fn default() -> Self {
        Self {
            held: false,
            orbit: Vec2::ZERO,
            distance: 2.5,
            extension: 1.0,
            close: false,
            work_orbit: Vec2::new(0.85, 0.74),
            work_distance: 1.65,
            blend: 0.0,
            aiming: false,
        }
    }
}

impl Chase {
    pub fn adjust(&mut self, held: bool, motion: Vec2, scroll: f32) {
        self.held = held;
        let lowest = if self.aiming { LEVEL - TIP } else { LEVEL };
        let (orbit, distance) = if self.close {
            (&mut self.work_orbit, &mut self.work_distance)
        } else {
            (&mut self.orbit, &mut self.distance)
        };
        if held {
            orbit.x = crate::camera::wrap(orbit.x + motion.x * 0.005);
            orbit.y = (orbit.y + motion.y * 0.004).clamp(lowest.min(orbit.y), 1.1);
        }
        *distance = (*distance * (-scroll * 0.1).exp()).clamp(1.2, 14.0);
    }

    pub fn follow(&mut self, moving: bool, dt: f32) {
        if moving {
            self.close = false;
        }
        let step = if self.close { 2.5 } else { -2.5 };
        self.blend = (self.blend + dt * step).clamp(0.0, 1.0);
        if moving && !self.held {
            self.orbit.x *= (-0.7 * dt).exp();
        }
        if !self.aiming {
            // Back down to level once there is nothing to aim.
            for orbit in [&mut self.orbit, &mut self.work_orbit] {
                orbit.y += (LEVEL - orbit.y).max(0.0) * (1.0 - (-6.0 * dt).exp());
            }
        }
    }

    /// How far up past level an orbit has the view tipped, radians.
    pub fn tip(orbit: Vec2) -> f32 {
        (LEVEL - orbit.y).max(0.0)
    }

    // Keep the driving and claw angles independent, including Alt and zoom.
    pub fn framing(&self) -> (Vec2, f32, f32) {
        let t = self.blend * self.blend * (3.0 - 2.0 * self.blend);
        let mut delta = self.work_orbit - self.orbit;
        delta.x = crate::camera::wrap(delta.x);
        (self.orbit + delta * t, self.distance.lerp(self.work_distance, t), t)
    }

    // Walk out from the subject so even a wall entirely between us and
    // the chosen viewpoint stops the camera. Keep a little room for the
    // near plane. In tight quarters trade horizontal room for height.
    pub fn eye(&mut self, world: &World, at: Vec3, back: Vec3, pitch: f32, distance: f32, dt: f32) -> Vec3 {
        let run = distance * pitch.cos();
        let mut clear = 0.0_f32;
        let slope = pitch.tan();
        let blocked = |step: f32| {
            let p = at + (back + Vec3::Y * slope) * step;
            world.solids_near(p.x, p.z).any(|o| {
                let q = o.to_local(p);
                let (margin, roof) = match o.look {
                    Look::House => (0.48, Home::of(world, o).over(Vec2::new(o.half.x, o.half.z), Vec2::new(q.x, q.z))),
                    Look::Depot | Look::Shed | Look::Hut => (0.5, o.half.x * 0.6),
                    Look::Spruce | Look::Alder | Look::Line | Look::StreetLamp | Look::Post | Look::Gauge | Look::Signpost | Look::GoalPost => return false,
                    _ => (0.16, 0.0),
                };
                if o.look == Look::Vault && q.y < -o.half.y - 0.12 {
                    return false;
                }
                q.x.abs() < o.half.x + margin && q.z.abs() < o.half.z + margin
                    && q.y < o.half.y + roof + 0.12
            })
        };
        while clear < run {
            let step = (clear + 0.12).min(run);
            if blocked(step) {
                // Resolve the last interval to avoid visible steps when
                // reversing slowly toward a wall.
                let mut end = step;
                for _ in 0..5 {
                    let mid = (clear + end) * 0.5;
                    if blocked(mid) {
                        end = mid;
                    } else {
                        clear = mid;
                    }
                }
                break;
            }
            clear = step;
        }
        // Retract immediately, ease back out after passing the corner.
        let limit = clear / run;
        self.extension = limit - (limit - self.extension).max(0.0) * (-6.0 * dt).exp();
        let reach = (self.extension * run).max(0.01);
        let tight = (1.0 - reach / 2.1).max(0.0);
        let lift = 1.7 * tight * tight * (3.0 - 2.0 * tight);
        let rise = reach * slope + lift * (1.0 - self.extension).min(0.25) * 4.0;
        at + back * reach + Vec3::Y * rise
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tango_core::world::{Obstacle, Surface};

    #[test]
    fn full_turn_then_side_view_stays_until_release() {
        let mut c = Chase::default();
        c.adjust(true, Vec2::new(1571.0, 0.0), 0.0);
        c.follow(true, 3.0);
        assert!((c.orbit.x - std::f32::consts::FRAC_PI_2).abs() < 0.01);
        c.held = false;
        c.follow(true, 1.0);
        assert!((0.7..0.8).contains(&c.orbit.x));
    }

    #[test]
    fn it_looks_up_only_while_something_is_aimed() {
        let mut c = Chase::default();
        c.adjust(true, Vec2::new(0.0, -1000.0), 0.0);
        assert_eq!(Chase::tip(c.orbit), 0.0);
        c.aiming = true;
        c.adjust(true, Vec2::new(0.0, -1000.0), 0.0);
        assert_eq!(Chase::tip(c.orbit), TIP);
        c.aiming = false;
        c.adjust(true, Vec2::ZERO, 0.0);
        c.follow(false, 0.1);
        assert!((0.1..TIP).contains(&Chase::tip(c.orbit)));
        c.follow(false, 3.0);
        assert!(Chase::tip(c.orbit) < 0.001);
    }

    #[test]
    fn rotated_wall_between_rover_and_lens_then_clear_road() {
        let mut w = World::bench(Surface::Grass, 0.0, 0.0);
        let p = Vec3::new(1000.0, 50.6, 1000.0);
        w.add_obstacle(Obstacle {
            look: Look::House, centre: p + Vec3::Z * 2.0,
            half: Vec3::new(3.0, 2.0, 1.0), yaw: 0.3, tint: 0,
        });
        let mut c = Chase::default();
        let eye = c.eye(&w, p, Vec3::Z, 0.3, 9.0, 0.016);
        assert!(eye.z < p.z + 0.6 && eye.y > p.y + 1.4);
        let away = c.eye(&w, p, -Vec3::Z, 0.3, 9.0, 0.016);
        assert!(away.distance(p) < 2.0);
        for _ in 0..120 {
            c.eye(&w, p, -Vec3::Z, 0.3, 9.0, 0.016);
        }
        assert!((c.eye(&w, p, -Vec3::Z, 0.3, 9.0, 0.016).distance(p) - 9.0).abs() < 0.01);
    }
}
