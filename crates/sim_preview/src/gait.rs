use bevy::prelude::Vec2;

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
}

impl Cursor {
    /// `hip` is in model units; `drawn_scale` is the figure's drawn scale.
    pub fn observe(&mut self, at: Vec2, walking: bool, hip: f32, drawn_scale: f32) -> Frame {
        if !walking {
            self.previous = None;
            self.phase = 0.25;
            return Frame {
                phase: 0.25,
                hip,
                running: false,
            };
        }
        let cycle = (4.0 * travel(hip) * drawn_scale).max(0.35);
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
            running: false,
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
        let stance = if self.running { 0.35 } else { 0.5 };
        let (offset, swing) = if p < stance {
            (1. - 2. * p / stance, 0.)
        } else {
            let u = (p - stance) / (1. - stance);
            (
                2. * u * u * (3. - 2. * u) - 1.,
                (std::f32::consts::PI * u).sin(),
            )
        };
        let hip = self.hip.max(0.2);
        let reach = if self.running {
            0.52
        } else {
            travel(hip) / hip
        };
        let angle = -(offset * reach).asin();
        // Keep the nominal sole on the ground and give a rigid toe some
        // clearance at the extremes of its arc.
        let y = hip * (angle.cos() - 1.) + angle.sin().abs() * hip * 0.12;
        let lift = if self.running { 0.4 } else { 0.16 };
        (angle, y + swing * hip * lift)
    }

    pub fn arm(self, side: f32) -> f32 {
        if self.running {
            -0.28 - self.foot(side).0 * 1.15
        } else {
            -self.foot(side).0 * 0.68
        }
    }

    pub fn flight(self) -> f32 {
        let step = (2. * self.phase).fract();
        let airborne = ((step - 0.7) / 0.3).max(0.);
        (std::f32::consts::PI * airborne).sin() * self.hip * 0.16
    }
}
