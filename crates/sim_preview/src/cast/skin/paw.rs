//! A forward knee, raised hock and independently planted toe pad.
//! All measurements here are in the unscaled figure's space (+Z forward).
use super::{Corner, smooth};
use crate::gait::Frame;
use bevy::prelude::*;

pub(super) const KNEE: f32 = 0.41;
const HOCK: f32 = 0.71;
const PAD: f32 = 0.075;
/// How far the knee stands forward of the hip and the hock behind the pad,
/// in hip heights: the leg of something that walks on its toes. The
/// generator (`assets/blender-cast.py` `FORE`, `AFT`) shapes the skin on
/// the same two numbers. They are small, so that the cast stands up over
/// its toes and not in a squat; with the hock much less than 0.12 behind,
/// a running stride pulls it straight.
const FORE: f32 = 0.06;
const AFT: f32 = 0.12;

#[derive(Component, Clone, Copy)]
pub(crate) struct Paw {
    pub hock: Entity,
    pub pad: Entity,
}

impl Paw {
    pub(super) fn applies(key: &str) -> bool {
        matches!(key, "wolf" | "wolf-b" | "wolf-c" | "fox" | "fox-b" | "fox-c" | "lynx" | "lynx-b" | "lynx-c")
    }

    /// Distance forward of the original straight leg. Keep the toe box
    /// intact and leave the uppermost cloth stitched to the pelvis.
    fn profile(h: f32, y: f32) -> f32 {
        let s = 1. - y / h;
        h * (FORE * smooth(0.04, KNEE, s)
            - (FORE + AFT) * smooth(KNEE, HOCK, s)
            + AFT * smooth(HOCK, 1. - PAD / h, s))
    }

    pub(super) fn joints(h: f32) -> [Vec3; 3] {
        [h * (1. - KNEE), h * (1. - HOCK), PAD]
            .map(|y| Vec3::new(0., y, Self::profile(h, y)))
    }

    pub(super) fn shape(h: f32, (mut p, mut n, tone): Corner) -> Corner {
        // Inverse transpose of the shear, including on the divided
        // triangles along the trouser seam.
        let slope = (Self::profile(h, p.y + 0.001) - Self::profile(h, p.y - 0.001)) / 0.002;
        n.y -= slope * n.z;
        p.z += Self::profile(h, p.y);
        (p, n.normalize_or_zero(), tone)
    }

    pub(super) fn weights(h: f32, s: f32) -> ([u16; 4], [f32; 4]) {
        if s < 0.2 {
            let thigh = smooth(-0.04, 0.12, s);
            return ([0, 1, 2, 3], [1. - thigh, thigh, 0., 0.]);
        }
        let shin = smooth(KNEE - 0.09, KNEE + 0.09, s);
        let heel = smooth(HOCK - 0.07, HOCK + 0.07, s);
        let pad = smooth(1. - 0.13 / h, 1. - 0.06 / h, s);
        ([1, 2, 3, 4], [1. - shin, shin - heel, heel - pad, pad])
    }
}

/// Solve the two segments below the knee in the swinging thigh's frame.
/// The hock always takes the rear solution. The paw stays level under
/// weight, then points down as the leg is picked up.
pub(super) fn stride(step: Frame, side: f32) -> [f32; 3] {
    let h = step.hip;
    let [knee, heel, pad] = Paw::joints(h);
    let (angle, lift, clearance) = step.foot(side);
    let toe = 2.2 * clearance / h;
    let rock = lift + h * (1. - angle.cos()) - clearance;
    // Tuck the hock up and back in swing. Ease out before contact so
    // the pad is moving backwards at ground speed when it lands.
    let tuck = clearance * clearance / h;
    // Wading, the paw is drawn up under the lifted knee, out of the snow.
    let wade = step.wade_lift(side);
    let target = Quat::from_rotation_x(-angle)
        * (Vec3::new(0., 2. * tuck - rock + wade, -2.5 * tuck - 0.25 * wade)
            + Quat::from_rotation_x(toe) * pad);
    let a = heel - knee;
    let b = pad - heel;
    let reach = target - knee;
    let direction = |v: Vec3| (-v.z).atan2(-v.y);
    let cosine = (reach.length_squared() + a.length_squared() - b.length_squared())
        / (2. * reach.length() * a.length());
    let lower = direction(reach) + cosine.clamp(-1., 1.).acos() - direction(a);
    let ankle = direction(reach - Quat::from_rotation_x(lower) * a) - direction(b);
    [lower, ankle - lower, toe - angle - ankle]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cloth_and_paw_blend_without_negative_weights() {
        for h in [0.64, 0.74, 0.78, 0.82, 0.84, 0.86, 0.88, 0.95] {
            for i in -100..=1010 {
                let (_, weights) = Paw::weights(h, i as f32 / 1000.);
                assert!(weights.iter().all(|w| (0. ..=1.).contains(w)));
                assert!((weights.iter().sum::<f32>() - 1.).abs() < 1e-6);
            }
        }
    }

    #[test]
    fn pad_stays_flat_and_planted_then_toes_clear_the_ground() {
        for h in [0.64, 0.78, 0.95] {
            let [knee, heel, pad] = Paw::joints(h);
            for running in [false, true] {
                for i in 0..1000 {
                    let phase = i as f32 / 1000.;
                    let step = Frame { phase, hip: h, running, lean: 0., gain: 1., deep: 0. };
                    let body = Quat::from_rotation_x(step.pitch());
                    let mut limb = Transform::IDENTITY;
                    step.place_leg(&mut limb, 1., false);
                    let [lower, ankle, toe] = stride(step, 1.);
                    // The hock must never lock straight, even at full reach.
                    let a = heel - knee;
                    let b = Quat::from_rotation_x(ankle) * (pad - heel);
                    assert!(a.cross(b).x < -1e-4, "{h} {running} {phase}");
                    let shin = Quat::from_rotation_x(lower);
                    let foot = shin * Quat::from_rotation_x(ankle);
                    let sole = knee + shin * (heel - knee) + foot * (pad - heel);
                    let world = |z| {
                        let p = sole + foot * Quat::from_rotation_x(toe) * Vec3::new(0., -PAD, z);
                        let mount = Vec3::Y * (h - 0.7);
                        step.body_offset(body) + body * (mount
                            + limb.transform_point(p + Vec3::Y * (0.35 - h)))
                    };
                    let contact = if running { 0.35 } else { 0.5 };
                    if phase < contact {
                        let reach = if running { 0.45 } else { 0.32 };
                        let anchor = h * reach * (1. - 2. * phase / contact);
                        for z in [0., 0.22] {
                            assert!(world(z).distance(Vec3::Z * (anchor + z)) < 1e-5);
                        }
                    }
                    assert!(world(0.22).y >= -1e-5, "{h} {running} {phase}");
                }
            }
        }
    }
}
