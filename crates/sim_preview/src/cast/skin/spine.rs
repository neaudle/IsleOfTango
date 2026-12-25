//! The pelvis stays on the figure. Chest and head share the neck, while
//! arms and anything worn on the shoulders travel with the rib cage.
use super::{Chain, Rig};
use crate::bridge::Feed;
use crate::cast::{Design, Role};
use crate::scene::{Figure, SwayClock};
use bevy::prelude::*;
use sim_core::Act;

#[derive(Component)]
pub(crate) struct Spine {
    pub(super) ears: Option<(super::ears::Ears, [Entity; 2])>,
    chest: Entity,
    head: Entity,
    waist: Vec3,
    eyes: Vec3,
}

pub(crate) fn spawn(c: &mut ChildSpawnerCommands, design: &Design) -> Rig {
    let pivot = |role| Vec3::from_array(design.parts.iter().find(|p| p.role == role).unwrap().pivot);
    let neck = pivot(Role::Head);
    let hip = pivot(Role::Leg(1.)).y;
    let length = neck.y - hip;
    let figure = c.target_entity();
    // Keep the chest frame at the figure origin at rest. Existing shoulder
    // sockets and their inverse binds then work in either frame.
    let chest = c.spawn((Transform::IDENTITY, Visibility::default())).id();
    let head = c.commands().spawn((
        ChildOf(chest),
        Transform::from_translation(neck),
        Visibility::default(),
    )).id();
    let ears = super::ears::ears(design.key).map(|kind| {
        let joints = kind.roots().map(|root| c.commands().spawn((
            ChildOf(head),
            Transform::from_translation(root),
            Visibility::default(),
        )).id());
        (kind, joints)
    });
    c.commands().entity(figure).insert(Spine {
        ears,
        chest,
        head,
        // Approximate the iris centre relative to each family's head pivot.
        eyes: neck + match design.key {
            "seal" => Vec3::new(0., 0.208, 0.224),
            "otter" => Vec3::new(0., 0.182, 0.201),
            key if crate::cast::is_human(key) => Vec3::new(0., 0.156, 0.145),
            _ => Vec3::new(0., 0.176, 0.173),
        },
        waist: Vec3::Y * (hip + length * 0.22),
    });
    Rig {
        chain: Chain::Spine,
        root: Vec3::ZERO,
        upper: Vec3::ZERO,
        mid: neck,
        length,
        joints: [figure, chest, head],
        paw: None,
    }
}

fn motion(
    waist: Vec3,
    phase: f32,
    step: Option<crate::gait::Frame>,
    act: Act,
    gaze: f32,
    cue: Option<bool>,
) -> (Transform, Quat) {
    let breath = phase.sin();
    let mut lift = 0.007 * breath;
    let (chest, look) = if let Some(step) = step {
        // Right foot forward means right shoulder back. Use both arms so
        // the runner's constant elbow lead doesn't bias the turn.
        let twist = (step.arm(1.) - step.arm(-1.)) * if step.running { 0.14 } else { 0.22 };
        lift = 0.;
        let roll = 0.035 * (std::f32::consts::TAU * step.phase).sin();
        (
            Quat::from_rotation_y(twist) * Quat::from_rotation_z(roll),
            Quat::from_rotation_y(twist * 0.18) * Quat::from_rotation_x(-step.pitch() * 0.82),
        )
    } else if matches!(act, Act::Sleep | Act::Wake) {
        lift = 0.;
        (Quat::IDENTITY, Quat::IDENTITY)
    } else if act == Act::Talk {
        // With the lines on screen the head follows them: whoever is
        // speaking keeps the chin up and marks the words with small beats,
        // whoever listens cocks the head and nods slowly.
        let (nod, tilt) = match cue {
            Some(true) => (
                SPEAK_BEAT * (phase * 5.1).sin().max(0.).powi(2) - SPEAK_CHIN,
                0.03 * (phase * 0.9).sin(),
            ),
            Some(false) => (
                LISTEN_NOD * (phase * 1.6).sin().max(0.).powi(3),
                0.09 * (phase * 0.4).sin(),
            ),
            None => (0.11 * (phase * 2.3).sin().max(0.).powi(3), 0.07 * (phase * 0.62).sin()),
        };
        (
            Quat::from_rotation_x(0.046 + 0.036 * breath),
            Quat::from_rotation_x(gaze + nod) * Quat::from_rotation_z(tilt),
        )
    } else {
        (
            Quat::from_rotation_x(-0.018 * breath),
            Quat::from_rotation_y(0.07 * (phase * 0.58).sin()),
        )
    };
    let mut trunk = Transform::from_rotation(chest);
    trunk.translation = waist - chest * waist + Vec3::Y * lift;
    (trunk, chest.inverse() * look)
}

/// How far a speaker's head dips on a stressed word, and how far the chin
/// is raised meanwhile; how deep a listener nods. Radians.
const SPEAK_BEAT: f32 = 0.05;
const SPEAK_CHIN: f32 = 0.03;
const LISTEN_NOD: f32 = 0.14;

fn gaze_angle(delta: Vec3) -> f32 {
    -delta.y.atan2(delta.xz().length().max(0.1)).clamp(-0.38, 0.38)
}

pub(crate) fn pose(
    feed: Res<Feed>,
    time: Res<Time>,
    mut contexts: bevy_egui::EguiContexts,
    mut clock: Local<SwayClock>,
    walk: Res<crate::activity::Walking>,
    figures: Query<(&Figure, &Spine, &Transform)>,
    mut dragons: Query<(&Figure, &mut crate::cast::dragon::Rig, &Transform)>,
    mut joints: Query<&mut Transform, Without<Figure>>,
    mut eyes: Local<Vec<Option<Vec3>>>,
) {
    let now = clock.tick(feed.view.visual_time(), feed.view.speed, time.delta_secs());
    let ctx = contexts.ctx_mut().ok();
    eyes.clear();
    eyes.resize(feed.view.poses.len(), None);
    for (Figure(i), spine, root) in &figures {
        eyes[*i] = Some(root.transform_point(spine.eyes));
    }
    for (Figure(i), rig, root) in &dragons {
        eyes[*i] = Some(root.transform_point(rig.eyes()));
    }
    let pitch = |i: usize| {
        let a = &feed.view.poses[i];
        let j = a.partner?;
        let b = feed.view.poses.get(j)?;
        if b.partner != Some(i) || b.act != a.act {
            return None;
        }
        Some(gaze_angle(eyes[j]? - eyes[i]?))
    };
    for (&Figure(i), mut rig, _) in &mut dragons {
        rig.focus(pitch(i), time.delta_secs());
    }
    for (&Figure(i), spine, _) in &figures {
        let a = &feed.view.poses[i];
        let gaze = pitch(i).unwrap_or_default();
        let step = walk.0[i].then(|| walk.1[i]);
        let phase = now * (1.55 + 0.07 * (i % 5) as f32) + i as f32 * 1.37;
        let cue = ctx.as_deref().and_then(|ctx| crate::cast::mouth::cue(ctx, i, a.partner));
        let (mut trunk, mut look) = motion(spine.waist, phase, step, a.act, gaze, cue);
        if let Some(kick) = crate::field_game::kick(&feed, i) {
            // Turn the opposite shoulder through the strike while keeping
            // the eyes on the ball and the pelvis over the planted foot.
            let turn = Quat::from_rotation_y(0.32 * kick.side * kick.balance());
            trunk.rotation = turn * trunk.rotation;
            trunk.translation = turn * trunk.translation;
            look = look * turn.inverse();
        }
        if let Some((kind, ears)) = spine.ears {
            let rotate = match kind {
                super::ears::Ears::Lop => super::ears::lop_rotation,
                super::ears::Ears::Pricked(_) => super::ears::rotation,
            };
            let face = super::ears::Expression {
                tired: a.drowsy,
                pleased: a.pleased,
                spirits: a.spirits,
            };
            for (id, side) in ears.into_iter().zip([-1., 1.]) {
                if let Ok(mut ear) = joints.get_mut(id) {
                    let target = rotate(side, phase, step, a.act, face, cue);
                    let blend = 1. - (-15. * time.delta_secs()).exp();
                    ear.rotation = ear.rotation.slerp(target, blend);
                }
            }
        }
        if let Ok([mut chest, mut head]) = joints.get_many_mut([spine.chest, spine.head]) {
            *chest = trunk;
            // A talker's head eases between speaking and listening.
            head.rotation = if a.act == Act::Talk && step.is_none() {
                head.rotation.slerp(look, 1. - (-10. * time.delta_secs()).exp())
            } else {
                look
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gait::Frame;

    #[test]
    fn all_generated_designs_anchor_the_hips_and_carry_the_shoulders() {
        for d in crate::cast::DESIGNS.iter().filter(|d| super::super::applies(d.key)) {
            let pivot = |role| Vec3::from_array(d.parts.iter().find(|p| p.role == role).unwrap().pivot);
            let hip = pivot(Role::Leg(1.)).y;
            let neck = pivot(Role::Head).y;
            let shoulder = pivot(Role::Arm(1.)).y;
            let weights = |y| super::super::shares(Chain::Spine, (y - hip) / (neck - hip));
            assert_eq!(pivot(Role::Body), Vec3::ZERO);
            assert_eq!(weights(hip), [1., 0., 0.]);
            assert_eq!(weights(shoulder), [0., 1., 0.], "{}", d.key);
            assert_eq!(weights(neck), [0., 0., 1.]);
            assert!(weights(neck - 0.04)[2] > 0.);
        }
    }

    #[test]
    fn shoulders_follow_the_arm_swing_while_the_runner_looks_ahead() {
        let waist = Vec3::Y * 0.94;
        for running in [false, true] {
            for i in 0..1000 {
                let step = Frame { phase: i as f32 / 1000., hip: 0.82, running };
                let (trunk, head) = motion(waist, 0., Some(step), Act::Talk, 0., None);
                assert!(trunk.transform_point(waist).distance(waist) < 1e-6);
                let forward = Quat::from_rotation_x(step.pitch()) * trunk.rotation * head * Vec3::Z;
                assert!(forward.dot(Vec3::Z) > 0.998);
                let right = trunk.rotation * Vec3::X;
                assert!(right.z * (step.arm(1.) - step.arm(-1.)) <= 1e-6);
            }
        }
    }

    #[test]
    fn a_listener_nods_and_a_speaker_keeps_the_chin_up() {
        // Positive is chin down.
        let range = |cue| {
            (0..4000)
                .map(|i| {
                    let (trunk, head) = motion(Vec3::Y, i as f32 * 0.01, None, Act::Talk, 0., cue);
                    -(trunk.rotation * head * Vec3::Z).y.asin()
                })
                .fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p), hi.max(p)))
        };
        let (speak_lo, speak_hi) = range(Some(true));
        let (listen_lo, listen_hi) = range(Some(false));
        // The speaker's chin comes up, in beats smaller than a nod.
        assert!(speak_lo < -0.02 && speak_hi < 0.04, "{speak_lo} {speak_hi}");
        // The listener never raises the chin and nods deeper than any beat.
        assert!(listen_lo > -0.01 && listen_hi > 0.12, "{listen_lo} {listen_hi}");
        // A talk nobody is reading keeps its old nod.
        assert!((range(None).1 - 0.11).abs() < 0.01);
    }

    #[test]
    fn short_and_tall_partners_look_toward_each_other() {
        for dy in [-0.6, 0.6] {
            let gaze = gaze_angle(Vec3::new(0., dy, 0.75));
            let (trunk, head) = motion(Vec3::Y, 0., None, Act::Talk, gaze, None);
            let forward = trunk.rotation * head * Vec3::Z;
            assert!(forward.y * dy > 0.2);
            assert!(forward.z > 0.9);
        }
    }
}
