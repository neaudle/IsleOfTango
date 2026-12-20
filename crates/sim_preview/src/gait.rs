use bevy::prelude::Vec2;

/// One visual stride, advanced by ground distance rather than simulation
/// time. No simulation or travel speed is changed.
#[derive(Clone, Copy, Default)]
pub(crate) struct Cursor {
    previous: Option<Vec2>,
    phase: f32,
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Frame {
    pub phase: f32,
    pub hip: f32,
}

impl Cursor {
    pub fn observe(&mut self, at: Vec2, walking: bool, hip: f32, base_scale: f32) -> Frame {
        if !walking {
            self.previous = None;
            self.phase = 0.25;
            return Frame { phase: 0.25, hip };
        }
        let cycle = (4.0 * travel(hip) * base_scale).max(0.35);
        match self.previous.replace(at) {
            Some(last) if at.distance_squared(last) < 10_000.0 => {
                // At map-fast rates a full cycle can pass between rendered
                // frames. Do not alias back to the same pose every frame.
                self.phase = (self.phase + (at.distance(last) / cycle).min(0.23)).fract();
            }
            // New traveling pose, timeline jump, or a reposition.
            _ => self.phase = 0.25,
        }
        Frame {
            phase: self.phase,
            hip,
        }
    }
}

fn travel(hip: f32) -> f32 {
    hip * 0.32
}

impl Frame {
    /// Feet alternate. During contact the foot moves backwards relative
    /// to the body exactly as far as the body advances on flat ground.
    /// The forward return is eased and lifted. Angles drive the existing
    /// rigid whole-leg part; this is not full terrain-aware inverse kinematics.
    pub fn foot(self, side: f32) -> (f32, f32) {
        let p = (self.phase + if side < 0. { 0.5 } else { 0. }).fract();
        let (offset, swing) = if p < 0.5 {
            (1. - p * 4., 0.)
        } else {
            let u = (p - 0.5) * 2.;
            (
                2. * u * u * (3. - 2. * u) - 1.,
                (std::f32::consts::PI * u).sin(),
            )
        };
        let hip = self.hip.max(0.2);
        let angle = -(offset * travel(hip) / hip).asin();
        // Keep the nominal sole on the ground and give a rigid toe some
        // clearance at the extremes of its arc.
        let y = hip * (angle.cos() - 1.) + angle.sin().abs() * hip * 0.12;
        (angle, y + swing * hip * 0.16)
    }

    pub fn arm(self, side: f32) -> f32 {
        -self.foot(side).0 * 0.68
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_ground_distance_gives_the_same_pose_at_different_frame_speeds() {
        let hip = 0.91;
        let visit = |n: usize| {
            let mut walk = Cursor::default();
            walk.observe(Vec2::ZERO, true, hip, 1.);
            for i in 1..n {
                walk.observe(Vec2::X * i as f32 * 0.60 / n as f32, true, hip, 1.);
            }
            walk.observe(Vec2::X * 0.60, true, hip, 1.)
        };
        let slow = visit(40);
        let fast = visit(8);
        assert!((slow.phase - fast.phase).abs() < 1e-5);
        assert!((slow.foot(1.).0 - fast.foot(1.).0).abs() < 1e-5);
    }

    #[test]
    fn a_stance_foot_stays_at_the_same_flat_ground_point() {
        let hip = 0.91;
        let mut walk = Cursor::default();
        let foot_world = |at: f32, pose: Frame| at - hip * pose.foot(1.).0.sin();
        let a = walk.observe(Vec2::ZERO, true, hip, 1.);
        let b = walk.observe(Vec2::X * 0.09, true, hip, 1.);
        assert!((foot_world(0., a) - foot_world(0.09, b)).abs() < 1e-5);
        assert!(b.foot(-1.).1 > b.foot(1.).1);
    }

    #[test]
    fn pause_and_reposition_do_not_make_phantom_steps() {
        let mut walk = Cursor::default();
        let hip = 0.9;
        let a = walk.observe(Vec2::ZERO, true, hip, 1.);
        let b = walk.observe(Vec2::ZERO, true, hip, 1.);
        assert_eq!(a.phase, b.phase);
        walk.observe(Vec2::X * 0.2, true, hip, 1.);
        let c = walk.observe(Vec2::X * 1000., true, hip, 1.);
        assert_eq!(a.phase, c.phase);
        walk.observe(Vec2::X * 1000., false, hip, 1.);
        assert_eq!(a.phase, walk.observe(Vec2::Y, true, hip, 1.).phase);
    }
}
