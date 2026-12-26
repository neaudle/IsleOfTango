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
    /// How far the stride has opened since the walk began, 0 to 1.
    gain: f32,
    /// Seen at least once, so a walk that begins now begins from standing.
    seen: bool,
    /// The stride as it was when the walk ended, until someone takes it.
    stopped: Option<Frame>,
    /// How far the legs are sunk in what is being walked through, in leg
    /// lengths (`tracks`). Set before `observe`.
    pub deep: f32,
}

/// How open the first step is: half a stride. Its foot leaves the ground
/// as the stride opens further.
const START: f32 = 0.5;
/// Strides of ground over which a walk opens out from standing.
const OPEN: f32 = 0.5;

#[derive(Clone, Copy, Default)]
pub(crate) struct Frame {
    pub phase: f32,
    pub hip: f32,
    pub running: bool,
    /// Extra forward lean the body is balancing with (`balance`), radians.
    pub lean: f32,
    /// How open the stride is: 0 standing, 1 in full stride. A walk begins
    /// with a short step and lengthens.
    pub gain: f32,
    /// How far the legs are sunk in lying snow, in leg lengths: 0 on firm
    /// ground. Someone wading takes shorter steps, lifts each knee to get
    /// the foot clear, leans into it and works the arms.
    pub deep: f32,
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
        let first = !std::mem::replace(&mut self.seen, true);
        if !walking {
            if self.previous.take().is_some() {
                let phase = self.phase;
                self.stopped = Some(Frame { phase, hip, running, lean: 0., gain: self.gain, deep: self.deep });
            }
            self.phase = 0.25;
            self.gain = 0.;
            return Frame { phase: 0.25, hip, running: false, lean: 0., gain: 0., deep: self.deep };
        }
        self.stopped = None;
        let frame = Frame { hip, running, phase: self.phase, lean: 0., gain: 1., deep: self.deep };
        let cycle = (frame.stride() * drawn_scale).max(0.01);
        match self.previous.replace(at) {
            Some(last) if at.distance_squared(last) < 10_000.0 => {
                let ground = at.distance(last) / cycle;
                let opened = (self.gain + ground / OPEN).min(1.) - self.gain;
                self.gain += opened;
                // The foot on the ground stays where it is while the stride
                // lengthens under it: the cycle turns by the ground covered
                // and by what the longer stride would otherwise drag.
                let stance = frame.stance();
                let held = [0., 0.5]
                    .map(|lag| (self.phase + lag).fract())
                    .into_iter()
                    .find(|p| *p < stance)
                    .map_or(0., |p| stance * 0.5 - p);
                let turn = (ground + held * opened) / self.gain;
                // At map-fast rates a full cycle can pass between rendered
                // frames. Do not alias back to the same pose every frame.
                self.phase = (self.phase + turn.clamp(0., 0.23)).fract();
            }
            // First sight of someone already under way, or a timeline jump.
            Some(_) => (self.phase, self.gain) = (0.25, 1.),
            None if first => (self.phase, self.gain) = (0.25, 1.),
            // Setting off from standing: the feet are together, and the
            // foot that is free swings out into a first short step.
            None => (self.phase, self.gain) = (0.25, START),
        }
        Frame { phase: self.phase, gain: self.gain, ..frame }
    }

    /// The stride a walk ended in, once: where the feet were left.
    pub fn take_stop(&mut self) -> Option<Frame> {
        self.stopped.take()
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
        2. * reach * (1. - 0.55 * self.deep) * self.hip / self.stance()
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
        let reach = offset * self.stride() / self.hip * self.gain;
        let angle = -reach.asin();
        let clearance = self.clearance();
        // Wading, the thigh comes up and forward to carry the foot out of
        // the snow; the hip stays where the standing leg holds it, except
        // that a leg swung through upright is not driven into the ground.
        let raised = angle - self.wade(side);
        // Allow for the toe of a rigid boot as it rolls onto the ground.
        let toe = reach.abs().max(raised.sin().abs()) * 0.12;
        let height = angle.cos().max(raised.cos()) - 1. + toe + swing * clearance;
        (raised, self.hip * height, self.hip * swing * clearance)
    }

    /// How far the thigh is raised ahead of its ordinary swing to lift the
    /// foot out of what it is sunk in, radians. Nothing on the planted foot.
    pub fn wade(self, side: f32) -> f32 {
        let p = (self.phase + if side < 0. { 0.5 } else { 0. }).fract();
        let stance = self.stance();
        if self.deep <= 0. || p < stance {
            return 0.;
        }
        let u = (p - stance) / (1. - stance);
        // Up early, held, and down late: the foot is pulled out, carried
        // over and pushed in again.
        let carry = (PI * u).sin().powf(0.7);
        self.up() * (2.6 * self.deep).min(1.15) * carry
    }

    /// How high the foot is carried above its ordinary swing while wading,
    /// in model units.
    pub fn wade_lift(self, side: f32) -> f32 {
        self.wade(side) / 1.15 * 0.5 * self.hip
    }

    /// How far the knee folds through the stride, the shin swinging back:
    /// a little give under the weight, then a fold that carries the foot
    /// clear and opens again before it lands.
    pub fn knee(self, side: f32) -> f32 {
        let p = (self.phase + if side < 0. { 0.5 } else { 0. }).fract();
        let stance = self.stance();
        if p < stance {
            let give = if self.running { 0.15 } else { 0.06 };
            self.up() * give * (PI * p / stance).sin()
        } else {
            let u = (p - stance) / (1. - stance);
            let fold = if self.running { 1.35 } else { 0.8 };
            // The shin hangs under a knee lifted to wade.
            self.up() * fold * (PI * u.powf(0.8)).sin() + self.wade(side) * 1.25
        }
    }

    /// Where the foot on `side` is: how far ahead of the hip in leg lengths,
    /// and how far through its swing if it is off the ground.
    pub fn planted(self, side: f32) -> (f32, Option<f32>) {
        let p = (self.phase + if side < 0. { 0.5 } else { 0. }).fract();
        let stance = self.stance();
        let reach = -self.foot(side).0.sin();
        (reach, (p >= stance).then(|| (p - stance) / (1. - stance)))
    }

    /// How high a foot is carried at the top of its swing, in leg lengths.
    pub fn clearance(self) -> f32 {
        self.up() * if self.running { 0.19 } else { 0.10 }
    }

    /// How much of a full step's lift and knee fold this one has: the
    /// first of a walk barely leaves the ground.
    fn up(self) -> f32 {
        self.gain * ((self.gain - START) / 0.3).clamp(0., 1.)
    }

    pub fn arm(self, side: f32) -> f32 {
        if self.running {
            -0.28 * self.gain - self.foot(side).0 * 1.15
        } else {
            // Wading is worked at with the whole body: the arms drive.
            -(self.foot(side).0 + self.wade(side)) * (0.68 + 1.1 * self.deep) - 0.3 * self.deep * self.gain
        }
    }

    pub fn pitch(self) -> f32 {
        self.lean + if self.running { 0.20 * self.gain } else { 0. } + 0.55 * self.deep * self.gain
    }

    fn rise(self) -> f32 {
        // Walking peaks over the supporting foot. Running compresses
        // there and peaks between toe-off and the next landing.
        let wave = (TAU * (2. * self.phase - self.stance())).cos();
        self.gain
            * if self.running {
                self.hip * (-0.025 - 0.045 * wave)
            } else {
                // Each step into snow drops the body onto it.
                self.hip * (0.012 + 0.09 * self.deep) * (wave - 1.)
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
    use bevy::prelude::default;

    #[test]
    fn wading_shortens_the_step_lifts_the_knee_and_leans_in() {
        let firm = Frame { phase: 0.75, hip: 0.9, running: false, lean: 0., gain: 1., deep: 0. };
        let snow = Frame { deep: 0.4, ..firm };
        // On firm ground nothing is different.
        assert_eq!(firm.wade(1.), 0.);
        assert_eq!(firm.wade_lift(1.), 0.);
        assert!(snow.stride() < firm.stride() * 0.85);
        assert!(snow.pitch() > firm.pitch() + 0.15);
        // The foot in the air (side 1 at this phase) comes up under a knee
        // lifted well ahead; the one in the snow is where it would be.
        assert!(snow.wade(1.) > 0.8 && snow.wade_lift(1.) > 0.3);
        assert!(snow.foot(1.).0 < firm.foot(1.).0 - 0.8);
        assert!(snow.knee(1.) > firm.knee(1.) + 0.8);
        assert_eq!(snow.wade(-1.), 0.);
        // The lift comes and goes with the swing: none at toe-off or landing.
        for phase in [0.5, 0.999] {
            assert!(Frame { phase, ..snow }.wade(1.) < 0.12);
        }
        // The first short step of a walk does not kick up out of the snow.
        assert_eq!(Frame { gain: START, ..snow }.wade(1.), 0.);
    }

    #[test]
    fn planted_feet_hold_their_ground_at_different_sizes() {
        for (running, deep) in [(false, 0.), (true, 0.), (false, 0.2), (false, 0.45)] {
            for (hip, scale) in [(0.6, 0.52), (0.91, 1.), (1.16, 2.5)] {
                let mut cursor = Cursor { deep, ..default() };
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

    #[test]
    fn a_walk_opens_out_of_standing_and_leaves_its_feet_where_it_stops() {
        let hip = 0.9;
        let mut cursor = Cursor::default();
        // Seen standing first, so the walk that follows begins here.
        let still = cursor.observe(Vec2::ZERO, false, hip, 1., false);
        assert_eq!((still.foot(1.), still.foot(-1.)), ((0., 0., 0.), (0., 0., 0.)));
        assert!(cursor.take_stop().is_none());
        let mut last = still;
        let mut slip = 0.;
        let mut anchor = [None::<f32>; 2];
        let mut frames = 0;
        for i in 1..=180 {
            let z = i as f32 * 1.4 / 60.;
            let frame = cursor.observe(Vec2::Y * z, true, hip, 1., false);
            for (k, side) in [1., -1.].into_iter().enumerate() {
                // Nothing jumps between two frames: not the thigh, the
                // knee, the lift of the foot or the swing of the arm.
                let (now, was) = (frame.foot(side), last.foot(side));
                assert!((now.0 - was.0).abs() < 0.09, "frame {i} thigh {} {}", was.0, now.0);
                assert!((now.2 - was.2).abs() < 0.02 * hip, "frame {i} lift");
                let fold = if i < 4 { 0.08 } else { 0.25 };
                assert!((frame.knee(side) - last.knee(side)).abs() < fold, "frame {i} knee");
                assert!((frame.arm(side) - last.arm(side)).abs() < 0.07, "frame {i} arm");
                // How far a foot on the ground was dragged along it.
                let (reach, swing) = frame.planted(side);
                let ground = z + reach * hip;
                if let (None, Some(held)) = (swing, anchor[k]) {
                    slip += f32::abs(ground - held);
                }
                anchor[k] = swing.is_none().then_some(ground);
            }
            if frame.gain < 1. {
                frames = i;
            }
            last = frame;
        }
        // In full stride within a step, and no foot was dragged to get there.
        assert!((8..40).contains(&frames), "{frames}");
        assert!(slip < 0.005, "{slip}");
        assert_eq!(last.gain, 1.);
        // Stopping hands over the stride as it stood, once.
        cursor.observe(Vec2::Y * 4.2, false, hip, 1., false);
        let stop = cursor.take_stop().unwrap();
        assert_eq!((stop.phase, stop.gain), (last.phase, 1.));
        assert!(cursor.take_stop().is_none());
        let (a, b) = (stop.planted(1.), stop.planted(-1.));
        assert!(a.1.is_some() != b.1.is_some());
        // Someone first seen already walking is in full stride.
        assert_eq!(Cursor::default().observe(Vec2::ZERO, true, hip, 1., false).gain, 1.);
    }
}
