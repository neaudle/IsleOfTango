//! Pricked ears grow out of the skull mesh. The hound has soft hanging ears. Bend the shell, lining and
//! tufts together, leaving the crown and the hair between the ears still.
use super::smooth;
use crate::gait::Frame;
use bevy::prelude::*;
use sim_core::Act;

#[derive(Clone, Copy)]
pub(super) enum Ears {
    Pricked([Vec3; 2]),
    Lop,
}

pub(super) fn ears(key: &str) -> Option<Ears> {
    // Skull radii in blender-cast.py. The hound has hanging ears instead.
    let radius = match key {
        "wolf-b" => return Some(Ears::Lop),
        "wolf" => 0.1636,
        "fox-b" => 0.1573,
        "lynx-b" => 0.1506,
        "lynx-c" => 0.1591,
        "fox-c" => 0.1527,
        "fox" => 0.1473,
        "wolf-c" => 0.16,
        "lynx" => 0.1553,
        _ => return None,
    };
    // The longhair's shorter ears fan out from lower on the skull.
    let (x, y) = if key == "lynx-c" { (0.72, 1.58) } else { (0.6, 1.68) };
    Some(Ears::Pricked([-1., 1.].map(|s| Vec3::new(s * x * radius, y * radius, 0.015 - 0.08 * radius))))
}

impl Ears {
    pub(super) fn roots(self) -> [Vec3; 2] {
        match self {
            Self::Pricked(pair) => pair,
            Self::Lop => [-1., 1.].map(|s| Vec3::new(s * 0.155 * LOP, 0.255 * LOP, 0.015)),
        }
    }

    // The hound's flaps are the only head primitive wider than the cheek
    // ruff. The same paint also covers hair and brows above the fold.
    pub(super) fn applies(self, points: &[[f32; 3]]) -> bool {
        matches!(self, Self::Pricked(_)) || points.iter().any(|p| p[0].abs() > 0.25 * LOP)
    }

    pub(super) fn weights(self, p: Vec3, skull: [f32; 3]) -> (u16, [f32; 4]) {
        match self {
            Self::Pricked(pair) => {
                let (joint, share) = weight(p, pair);
                (joint, [skull[0], skull[1], skull[2] - share, share])
            }
            Self::Lop => {
                // Even the lowest tips belong wholly to the head, though
                // they hang down into the chest's neck blend.
                let share = smooth(0., 0.115 * LOP, 0.225 * LOP - p.y);
                (3 + u16::from(p.x > 0.), [0., 0., 1. - share, share])
            }
        }
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct Expression {
    pub tired: bool,
    pub pleased: bool,
    pub spirits: f32,
}

// A hanging ear swings out on landing and trails behind in flight.
// Positive roll lifts the tip away from the cheek on either side.
pub(super) fn lop_rotation(
    side: f32,
    phase: f32,
    step: Option<Frame>,
    act: Act,
    face: Expression,
    cue: Option<bool>,
) -> Quat {
    let (lift, trail) = if matches!(act, Act::Sleep | Act::Wake) {
        (0., 0.12)
    } else if let Some(step) = step {
        let beat = std::f32::consts::TAU * 2. * step.phase + side * 0.24;
        if step.running {
            (0.32 + 0.24 * beat.sin(), 0.39 + 0.22 * beat.cos())
        } else {
            (0.09 + 0.065 * beat.sin(), 0.08 + 0.08 * beat.cos())
        }
    } else if face.tired {
        (0., 0.)
    } else {
        let flick = (phase * (0.74 + 0.09 * side) + side * 2.).cos().max(0.).powi(22);
        let worry = (-face.spirits).max(0.);
        let (lift, trail) = match cue.filter(|_| act == Act::Talk) {
            Some(false) => (0.23 + 0.04 * flick, -0.16),
            Some(true) => (0.09 + 0.04 * (phase * 5.3 + side * 0.4).sin(), 0.04),
            None => (if face.pleased { 0.16 } else { 0.025 } + 0.13 * flick, 0.08 * flick),
        };
        // A lop ear already hangs down. Let it fall close to the cheek
        // and trail back, still lifting a little for the other voice.
        (lift * (1. - 0.65 * worry), trail + 0.16 * worry)
    };
    Quat::from_rotation_z(side * lift) * Quat::from_rotation_x(trail)
}

/// The hound's skull beside the 0.2 m one its flaps were first measured on.
const LOP: f32 = 0.1571 / 0.2;

fn weight(p: Vec3, roots: [Vec3; 2]) -> (u16, f32) {
    let side = usize::from(p.x > 0.);
    let delta = p - roots[side];
    // The bands were measured on a 0.2 m skull; the roots sit 1.68 radii up.
    let k = roots[1].y / 0.336;
    let bend = smooth(0., 0.13 * k, delta.y);
    let outer = smooth(0.015 * k, 0.085 * k, p.x.abs());
    let shell = 1. - smooth(0.045 * k, 0.105 * k, delta.z.abs());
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
    face: Expression,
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
    } else if face.tired {
        (0.57, -0.38)
    } else {
        // A brief independent swivel, then listen forward again.
        let flick = (phase * (0.74 + 0.09 * side) + side * 2.).cos().max(0.).powi(22);
        let talking = act == Act::Talk || act == Act::Assist;
        let (rest, tilt): (f32, f32) = if face.pleased {
            (0.25, 0.15)
        } else if talking {
            (-0.11, 0.19)
        } else {
            (0.045, 0.)
        };
        let (spread, pitch) = match cue.filter(|_| act == Act::Talk) {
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
        };
        // Fold out and back in sympathy with the brows. A worried
        // listener still turns forward, and the idle flick has less room.
        let worry = (-face.spirits).max(0.);
        (spread + worry * (0.43 - 0.2 * spread), pitch - worry * (0.32 + 0.2 * pitch))
    };
    Quat::from_rotation_z(-side * spread) * Quat::from_rotation_x(pitch)
}

/// What the feeling of a line adds to an ear: laid back in anger, let fall
/// in apology, pricked for a laugh, one cocked for a question. `lead` is
/// positive for the ear on the side of the leading hand.
pub(super) fn felt(kind: Ears, lead: f32, side: f32, cue: crate::cast::acting::Cue) -> Quat {
    use crate::cast::acting::{Part, TAKE_IN, Tone};
    let near = lead > 0.;
    // How far the ear falls outward, and how far it tips forward.
    let (spread, pitch): (f32, f32) = match (cue.part, cue.tone) {
        (Part::Hearing, _) if cue.age < TAKE_IN => (0., 0.),
        (Part::Hearing, Tone::Cross) => (0.45, -0.5),
        (Part::Hearing, Tone::Refuse) => (0.3, -0.2),
        (Part::Hearing, Tone::Sorry) => (0.1, -0.05),
        (Part::Hearing, Tone::Warm | Tone::Merry | Tone::Greet) => (-0.05, 0.1),
        // Both ears hard forward for news of somebody else.
        (Part::Hearing, Tone::Confide) => (-0.1, 0.26),
        (Part::Hearing, _) => (0., 0.),
        (_, Tone::Confide) => if near { (-0.06, 0.16) } else { (0.2, -0.05) },
        (_, Tone::Doubt) => (0.24, -0.3),
        (_, Tone::Cross) => (0.3, -0.45),
        (_, Tone::Gripe) => (0.2, -0.2),
        (_, Tone::Sorry) => (0.5, -0.25),
        (_, Tone::Weary) => (0.4, -0.2),
        (_, Tone::Worry) => (0.3, -0.3),
        (_, Tone::Refuse) => (0.15, -0.25),
        (_, Tone::Merry | Tone::Greet) => (-0.06, 0.14),
        (_, Tone::Warm) => (0.08, 0.05),
        (_, Tone::Shrug) => (0.26, -0.05),
        // One ear forward and the other let go.
        (_, Tone::Ask) => if near { (-0.08, 0.2) } else { (0.25, -0.05) },
        (_, Tone::Think) => if near { (0.3, -0.15) } else { (-0.04, 0.1) },
        _ => (0., 0.),
    };
    let ease = if cue.part == Part::Spoke { 0.6 } else { 1. };
    let (spread, pitch) = (spread * ease, pitch * ease);
    match kind {
        Ears::Pricked(_) => Quat::from_rotation_z(-side * spread) * Quat::from_rotation_x(pitch),
        // A hanging ear has less to say: it lifts a little or trails back.
        Ears::Lop => Quat::from_rotation_z(-side * 0.35 * spread) * Quat::from_rotation_x(-0.5 * pitch),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cast::{DESIGNS, Role};

    #[test]
    fn each_tip_follows_its_own_joint_but_the_face_stays_on_the_skull() {
        let mut count = 0;
        for design in DESIGNS {
            let Some(Ears::Pricked(pair)) = ears(design.key) else { continue };
            count += 1;
            let neck = design.parts.iter().find(|p| p.role == Role::Head).unwrap().pivot[1];
            for (i, root) in pair.into_iter().enumerate() {
                let tip = Vec3::new(root.x * 1.4, design.top - neck, -0.02);
                assert_eq!(weight(tip, pair), (3 + i as u16, 1.), "{}", design.key);
                assert_eq!(weight(root, pair).1, 0.);
                let k = root.y / 0.336;
                assert_eq!(weight(Vec3::new(root.x, 0.25 * k, 0.18 * k), pair).1, 0.);
                assert_eq!(weight(Vec3::new(root.x, 0.4 * k, 0.17 * k), pair).1, 0.);
            }
        }
        assert_eq!(count, 8);

    }

    #[test]
    fn hound_flaps_swing_free_of_the_ruff_and_neck() {
        use crate::cast::{Paint, path};
        let key = "wolf-b";
        let kind = ears(key).unwrap();
        let design = DESIGNS.iter().find(|d| d.key == key).unwrap();
        let head = design.parts.iter().find(|p| p.role == Role::Head).unwrap();
        let glb = gltf::Gltf::open(format!("assets/{}", path(key))).unwrap();
        let model = glb.meshes().nth(head.mesh).unwrap();
        let mut tips = [false; 2];
        for (primitive, paint) in model.primitives().zip(head.paint) {
            let points: Vec<_> = primitive.reader(|_| glb.blob.as_deref()).read_positions().unwrap().collect();
            assert_eq!(kind.applies(&points), *paint == Paint::Hex(0x5a3d2b));
            if !kind.applies(&points) {
                continue;
            }
            for point in points {
                let p = Vec3::from(point);
                let (joint, weights) = kind.weights(p, [0., 0.4, 0.6]);
                assert_eq!(weights[0] + weights[1], 0.);
                assert_eq!(weights[2] + weights[3], 1.);
                if p.y < 0. {
                    assert_eq!(weights[3], 1.);
                    let side = usize::from(p.x > 0.);
                    assert_eq!(joint as usize, 3 + side);
                    tips[side] = true;
                }
                if p.z > 0.14 * LOP || p.y > 0.23 * LOP {
                    assert_eq!(weights[3], 0.);
                }
            }
        }
        assert_eq!(tips, [true; 2]);
    }

    #[test]
    fn lop_tips_lift_to_listen_and_trail_on_the_run() {
        for side in [-1., 1.] {
            let tip = Vec3::new(side * 0.061, -0.28, 0.024);
            let talk = |cue| lop_rotation(side, 0., None, Act::Talk, Expression::default(), Some(cue)) * tip;
            assert!(talk(false).z > talk(true).z + 0.04);
            assert!(talk(false).y > talk(true).y);
            let run = |phase| {
                let step = Frame { phase, running: true, hip: 0.82, lean: 0., gain: 1., deep: 0. };
                lop_rotation(side, 0., Some(step), Act::Travel, Expression::default(), None) * tip
            };
            for n in 0..100 {
                let phase = n as f32 / 100.;
                let p = run(phase);
                assert!(p.distance(run(phase + 0.5)) < 1e-5);
                assert!(p.x.abs() > tip.x.abs() && p.z < 0.);
            }
            assert!(run(0.125).y > run(0.375).y + 0.04);
        }
    }

    #[test]
    fn ears_listen_forward_and_fold_outward_at_rest() {
        for side in [-1., 1.] {
            let axis = |act, tired| rotation(side, 0., None, act, Expression { tired, ..default() }, None) * Vec3::Y;
            let alert = axis(Act::Talk, false);
            let tired = axis(Act::Talk, true);
            let asleep = axis(Act::Sleep, true);
            assert!(alert.z > 0.15 && alert.x * side < 0.);
            assert!(tired.z < 0. && tired.x * side > 0.4);
            assert!(asleep.y < tired.y && asleep.z < tired.z);
            assert_eq!(asleep, rotation(side, 5., None, Act::Sleep, Expression::default(), None) * Vec3::Y);
        }
    }

    #[test]
    fn worry_lowers_both_ears_but_keeps_the_change_of_speaker_visible() {
        for side in [-1., 1.] {
            for (rotate, tip) in [
                (rotation as fn(_, _, _, _, _, _) -> Quat, Vec3::new(side * 0.1, 0.2, 0.)),
                (lop_rotation, Vec3::new(side * 0.061, -0.28, 0.024)),
            ] {
                for n in 0..100 {
                    let pose = |spirits, cue| {
                        let face = Expression { spirits, ..default() };
                        rotate(side, n as f32 * 0.1, None, Act::Talk, face, Some(cue)) * tip
                    };
                    for cue in [false, true] {
                        let low = pose(-1., cue);
                        let neutral = pose(0., cue);
                        assert!(low.y < neutral.y && low.z < neutral.z, "{tip:?} {cue} {low:?} {neutral:?}");
                        assert!(pose(-0.5, cue).z > low.z);
                    }
                    assert!(pose(-1., false).z > pose(-1., true).z + 0.02);
                }
            }
        }
    }

    #[test]
    fn independent_flicks_and_two_springs_per_stride() {
        let mut apart = false;
        for n in 0..100 {
            let phase = n as f32 / 100.;
            let idle = |side| rotation(side, phase * 10., None, Act::Wait, Expression::default(), None) * Vec3::Y;
            apart |= (idle(-1.).z - idle(1.).z).abs() > 0.2;
            let run = |phase| {
                let step = Frame { phase, running: true, hip: 0.8, lean: 0., gain: 1., deep: 0. };
                rotation(1., 0., Some(step), Act::Travel, Expression::default(), None) * Vec3::Y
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
                let axis = |act, cue| rotation(side, phase, None, act, Expression::default(), cue) * Vec3::Y;
                let (hear, say) = (axis(Act::Talk, Some(false)), axis(Act::Talk, Some(true)));
                assert!(hear.z > say.z + 0.1 && hear.x * side < say.x * side);
                assert!(hear.z > 0.25 && say.z > 0.);
                // Outside a talk the cue means nothing.
                assert_eq!(axis(Act::Wait, Some(false)), axis(Act::Wait, None));
            }
            let held = |phase| rotation(side, phase, None, Act::Talk, Expression::default(), Some(false)) * Vec3::Y;
            let free = |phase| rotation(side, phase, None, Act::Talk, Expression::default(), None) * Vec3::Y;
            let swing = |f: &dyn Fn(f32) -> Vec3| {
                let z: Vec<f32> = (0..400).map(|n| f(n as f32 * 0.05).z).collect();
                z.iter().cloned().fold(f32::MIN, f32::max) - z.iter().cloned().fold(f32::MAX, f32::min)
            };
            assert!(swing(&held) < 0.4 * swing(&free));
        }
    }
}
