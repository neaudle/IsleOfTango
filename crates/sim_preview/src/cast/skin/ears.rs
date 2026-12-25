//! Pricked ears grow out of the skull mesh. Bend the shell, lining and
//! tufts together, leaving the crown and the hair between the ears still.
use super::smooth;
use crate::gait::Frame;
use bevy::prelude::*;
use sim_core::Act;

pub(super) fn roots(key: &str) -> Option<[Vec3; 2]> {
    // Skull radii in blender-cast.py. The hound has hanging ears instead.
    let radius = match key {
        "wolf" => 0.19,
        "fox-b" => 0.185,
        "lynx-b" => 0.195,
        "lynx-c" => 0.21,
        "fox" | "wolf-c" | "lynx" => 0.2,
        _ => return None,
    };
    Some([-1., 1.].map(|s| Vec3::new(s * 0.6 * radius, 1.68 * radius, 0.015 - 0.08 * radius)))
}

pub(super) fn weight(p: Vec3, roots: [Vec3; 2]) -> (u16, f32) {
    let side = usize::from(p.x > 0.);
    let delta = p - roots[side];
    let bend = smooth(0., 0.13, delta.y);
    let outer = smooth(0.015, 0.085, p.x.abs());
    let shell = 1. - smooth(0.045, 0.105, delta.z.abs());
    (3 + side as u16, bend * outer * shell)
}

/// How much further a listener's ears close in and tip forward, and how far
/// a speaker's fall out and back. Radians.
const LISTEN_IN: f32 = 0.06;
const LISTEN_FORWARD: f32 = 0.13;
const SPEAK_OUT: f32 = 0.12;
const SPEAK_BACK: f32 = 0.1;

pub(super) fn rotation(
    side: f32,
    phase: f32,
    step: Option<Frame>,
    act: Act,
    tired: bool,
    pleased: bool,
    cue: Option<bool>,
) -> Quat {
    let (spread, pitch) = if matches!(act, Act::Sleep | Act::Wake) {
        (0.67, -0.52)
    } else if let Some(step) = step {
        // Two footfalls per stride, with a slight lag on the far ear.
        let bounce = (std::f32::consts::TAU * 2. * step.phase + side * 0.35).sin();
        if step.running {
            (0.24 + 0.08 * bounce, -0.53 + 0.13 * bounce)
        } else {
            (0.055 + 0.035 * bounce, -0.04 + 0.06 * bounce)
        }
    } else if tired {
        (0.57, -0.38)
    } else {
        // A brief independent swivel, then listen forward again.
        let flick = (phase * (0.74 + 0.09 * side) + side * 2.).cos().max(0.).powi(22);
        let talking = act == Act::Talk || act == Act::Assist;
        let (rest, tilt): (f32, f32) = if pleased {
            (0.25, 0.15)
        } else if talking {
            (-0.11, 0.19)
        } else {
            (0.045, 0.)
        };
        match cue.filter(|_| act == Act::Talk) {
            // Listening to the line being read: both ears turned hard
            // toward the speaker and held there, with only a trace of the
            // idle swivel.
            Some(false) => (rest.min(-0.11) - LISTEN_IN + 0.08 * flick, tilt.max(0.19) + LISTEN_FORWARD - 0.06 * flick),
            // Saying it: the ears let go a little and mark the words.
            Some(true) => {
                let beat = (phase * 5.3 + side * 0.4).sin();
                (rest + SPEAK_OUT + 0.025 * beat, tilt - SPEAK_BACK + 0.03 * beat)
            }
            None => (rest + 0.33 * flick, tilt - 0.26 * flick),
        }
    };
    Quat::from_rotation_z(-side * spread) * Quat::from_rotation_x(pitch)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cast::{DESIGNS, Role};

    #[test]
    fn each_tip_follows_its_own_joint_but_the_face_stays_on_the_skull() {
        let mut count = 0;
        for design in DESIGNS {
            let Some(pair) = roots(design.key) else { continue };
            count += 1;
            let neck = design.parts.iter().find(|p| p.role == Role::Head).unwrap().pivot[1];
            for (i, root) in pair.into_iter().enumerate() {
                let tip = Vec3::new(root.x * 1.4, design.top - neck, -0.02);
                assert_eq!(weight(tip, pair), (3 + i as u16, 1.), "{}", design.key);
                assert_eq!(weight(root, pair).1, 0.);
                assert_eq!(weight(Vec3::new(root.x, 0.25, 0.18), pair).1, 0.);
                assert_eq!(weight(Vec3::new(root.x, 0.4, 0.17), pair).1, 0.);
            }
        }
        assert_eq!(count, 7);
        assert!(roots("wolf-b").is_none());
    }

    #[test]
    fn ears_listen_forward_and_fold_outward_at_rest() {
        for side in [-1., 1.] {
            let axis = |act, tired| rotation(side, 0., None, act, tired, false, None) * Vec3::Y;
            let alert = axis(Act::Talk, false);
            let tired = axis(Act::Talk, true);
            let asleep = axis(Act::Sleep, true);
            assert!(alert.z > 0.15 && alert.x * side < 0.);
            assert!(tired.z < 0. && tired.x * side > 0.4);
            assert!(asleep.y < tired.y && asleep.z < tired.z);
            assert_eq!(asleep, rotation(side, 5., None, Act::Sleep, false, false, None) * Vec3::Y);
        }
    }

    #[test]
    fn independent_flicks_and_two_springs_per_stride() {
        let mut apart = false;
        for n in 0..100 {
            let phase = n as f32 / 100.;
            let idle = |side| rotation(side, phase * 10., None, Act::Wait, false, false, None) * Vec3::Y;
            apart |= (idle(-1.).z - idle(1.).z).abs() > 0.2;
            let run = |phase| {
                let step = Frame { phase, running: true, hip: 0.8 };
                rotation(1., 0., Some(step), Act::Travel, false, false, None) * Vec3::Y
            };
            assert!(run(phase).distance(run(phase + 0.5)) < 1e-5);
            assert!(run(phase).z < -0.3);
        }
        assert!(apart);
    }

    #[test]
    fn a_listener_pricks_the_ears_and_a_speaker_lets_them_go() {
        for side in [-1., 1.] {
            for n in 0..200 {
                let phase = n as f32 * 0.1;
                let axis = |act, cue| rotation(side, phase, None, act, false, false, cue) * Vec3::Y;
                let (hear, say) = (axis(Act::Talk, Some(false)), axis(Act::Talk, Some(true)));
                assert!(hear.z > say.z + 0.1 && hear.x * side < say.x * side);
                assert!(hear.z > 0.25 && say.z > 0.);
                // Outside a talk the cue means nothing.
                assert_eq!(axis(Act::Wait, Some(false)), axis(Act::Wait, None));
            }
            let held = |phase| rotation(side, phase, None, Act::Talk, false, false, Some(false)) * Vec3::Y;
            let free = |phase| rotation(side, phase, None, Act::Talk, false, false, None) * Vec3::Y;
            let swing = |f: &dyn Fn(f32) -> Vec3| {
                let z: Vec<f32> = (0..400).map(|n| f(n as f32 * 0.05).z).collect();
                z.iter().cloned().fold(f32::MIN, f32::max) - z.iter().cloned().fold(f32::MAX, f32::min)
            };
            assert!(swing(&held) < 0.4 * swing(&free));
        }
    }
}
