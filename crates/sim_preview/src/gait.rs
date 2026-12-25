use bevy::prelude::{Quat, Transform, Vec2, Vec3};
use std::f32::consts::{PI, TAU};

/// One visual stride, advanced by ground distance rather than simulation
/// time. No simulation or travel speed is changed. The stride length scales
/// with the size the figure is drawn at, so an enlarged overview figure takes
/// proportionally fewer, longer steps over the same ground.
#[derive(Clone, Copy, Default)]
pub(crate) struct Cursor {
    previous: Option<Vec2>,
    phase: f32,
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Frame {
    pub phase: f32,
    pub hip: f32,
    pub running: bool,
    /// Extra forward lean the body is balancing with (`balance`), radians.
    pub lean: f32,
}

impl Cursor {
    /// `hip` is in model units; `drawn_scale` is the figure's drawn scale.
    pub fn observe(
        &mut self,
        at: Vec2,
        walking: bool,
        hip: f32,
        drawn_scale: f32,
        running: bool,
    ) -> Frame {
        if !walking {
            self.previous = None;
            self.phase = 0.25;
            return Frame {
                phase: 0.25,
                hip,
                running: false,
                lean: 0.,
            };
        }
        let frame = Frame { hip, running, phase: self.phase, lean: 0. };
        let cycle = (frame.stride() * drawn_scale).max(0.01);
        match self.previous.replace(at) {
            Some(last) if at.distance_squared(last) < 10_000.0 => {
                // At map-fast rates a full cycle can pass between rendered
                // frames. Do not alias back to the same pose every frame.
                self.phase = (self.phase + (at.distance(last) / cycle).min(0.23)).fract();
            }
            // New traveling pose, timeline jump, or a reposition.
            _ => self.phase = 0.25,
        }
        Frame { phase: self.phase, ..frame }
    }
}

impl Frame {
    // A runner spends less of the cycle on each foot and covers more ground
    // during that contact. Use the same two measurements for both the clock
    // and the leg, including at overview scale.
    fn stance(self) -> f32 {
        if self.running { 0.35 } else { 0.5 }
    }

    fn stride(self) -> f32 {
        let reach = if self.running { 0.45 } else { 0.32 };
        2. * reach * self.hip / self.stance()
    }

    /// Thigh angle, vertical offset of the leg mount and ground clearance
    /// for an articulated paw (independent of the rigid boot's roll).
    pub(crate) fn foot(self, side: f32) -> (f32, f32, f32) {
        let p = (self.phase + if side < 0. { 0.5 } else { 0. }).fract();
        let stance = self.stance();
        let (offset, swing) = if p < stance {
            (stance * 0.5 - p, 0.)
        } else {
            // Hermite return with the same backward velocity at toe-off
            // and landing as in stance. The boot can trail, then lead,
            // without snapping to a halt at either end.
            let u = (p - stance) / (1. - stance);
            (stance * 0.5 - p + u * u * (3. - 2. * u), (PI * u).sin())
        };
        let reach = offset * self.stride() / self.hip;
        let angle = -reach.asin();
        let clearance = if self.running { 0.19 } else { 0.10 };
        // Allow for the toe of a rigid boot as it rolls onto the ground.
        let height = angle.cos() - 1. + reach.abs() * 0.12 + swing * clearance;
        (angle, self.hip * height, self.hip * swing * clearance)
    }

    /// How far the knee folds through the stride, the shin swinging back:
    /// a little give under the weight, then a fold that carries the foot
    /// clear and opens again before it lands.
    pub fn knee(self, side: f32) -> f32 {
        let p = (self.phase + if side < 0. { 0.5 } else { 0. }).fract();
        let stance = self.stance();
        if p < stance {
            let give = if self.running { 0.15 } else { 0.06 };
            give * (PI * p / stance).sin()
        } else {
            let u = (p - stance) / (1. - stance);
            let fold = if self.running { 1.35 } else { 0.8 };
            fold * (PI * u.powf(0.8)).sin()
        }
    }

    pub fn arm(self, side: f32) -> f32 {
        if self.running {
            -0.28 - self.foot(side).0 * 1.15
        } else {
            -self.foot(side).0 * 0.68
        }
    }

    pub fn pitch(self) -> f32 {
        self.lean + if self.running { 0.20 } else { 0. }
    }

    fn rise(self) -> f32 {
        // Walking peaks over the supporting foot. Running compresses
        // there and peaks between toe-off and the next landing.
        let wave = (TAU * (2. * self.phase - self.stance())).cos();
        if self.running {
            self.hip * (-0.025 - 0.045 * wave)
        } else {
            self.hip * 0.012 * (wave - 1.)
        }
    }

    pub fn body_offset(self, rotation: Quat) -> Vec3 {
        // Lean from the hip so a forward pitch doesn't drag both feet.
        let pivot = Vec3::Y * self.hip;
        pivot - rotation * pivot + Vec3::Y * self.rise()
    }

    pub fn place_leg(self, tr: &mut Transform, side: f32, crawler: bool) {
        let (angle, lift, _) = self.foot(side);
        let (pitch, rise) = if crawler { (0., 0.) } else { (self.pitch(), self.rise()) };
        // The cast mount aligns every hip with the block figure's pivot.
        // Express vertical clearance in the leaning body's local axes.
        let correction = Quat::from_rotation_x(-pitch) * Vec3::Y * (lift - rise);
        tr.rotation = Quat::from_rotation_x(angle - pitch);
        let center = correction - tr.rotation * Vec3::Y * 0.35;
        tr.translation.y = 0.7 + center.y;
        tr.translation.z = center.z;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn planted_feet_hold_their_ground_at_different_sizes() {
        for running in [false, true] {
            for (hip, scale) in [(0.6, 0.52), (0.91, 1.), (1.16, 2.5)] {
                let mut cursor = Cursor::default();
                let mut planted = [None::<f32>; 2];
                let mut contacts = [0; 2];
                let mut airborne = false;
                for i in 0..=500 {
                    let z = i as f32 * hip * scale * 0.01;
                    let mut frame = cursor.observe(Vec2::Y * z, true, hip, scale, running);
                    // Balancing into a gust or back down a hill as it goes.
                    frame.lean = 0.15 * (i as f32 * 0.05).sin();
                    let body = Quat::from_rotation_x(frame.pitch());
                    let root = Vec3::Z * z + frame.body_offset(body) * scale;
                    for (j, side) in [1., -1.].into_iter().enumerate() {
                        let mut leg = Transform::IDENTITY;
                        frame.place_leg(&mut leg, side, false);
                        // Follow the cast mesh from its mount to the sole.
                        let mount = Vec3::Y * (hip - 0.7);
                        let foot = mount + leg.transform_point(Vec3::Y * (0.35 - hip));
                        let sole = root + body * foot * scale;
                        let tilt = (body * leg.rotation * Vec3::Y).z.abs();
                        let gap = sole.y - tilt * hip * 0.12 * scale;
                        assert!(gap >= -1e-5);
                        let phase = (frame.phase + j as f32 * 0.5).fract();
                        if phase < frame.stance() {
                            contacts[j] += 1;
                            assert!(gap.abs() < 1e-5);
                            let anchor = planted[j].get_or_insert(sole.z);
                            assert!((sole.z - *anchor).abs() < 1e-4);
                        } else {
                            planted[j] = None;
                        }
                    }
                    airborne |= planted == [None, None];
                }
                assert_eq!(airborne, running);
                assert!(contacts.into_iter().all(|n| n > 100));
            }
        }
    }
}
