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

impl Spine {
    /// The waist, where the chest bends, above the soles in model units.
    pub(crate) fn waist_height(&self) -> f32 {
        self.waist.y
    }

    /// The chest and the head on it.
    pub(crate) fn joints(&self) -> [Entity; 2] {
        [self.chest, self.head]
    }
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
        // The centre of the head at iris height, on its turning axis.
        eyes: neck + Vec3::Y * if crate::cast::is_coastal(design.key) {
            0.155
        } else if crate::cast::is_human(design.key) {
            0.139
        } else {
            0.15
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
    gaze: Quat,
    cue: Option<bool>,
    acted: Option<crate::cast::acting::Pose>,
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
    } else if let Some(figure) = acted {
        // The line has a feeling: chest and head take its shape, and the
        // eyes stay on whoever it is said to.
        lift = 0.004 * breath + figure.lift;
        (
            Quat::from_rotation_y(figure.twist)
                * Quat::from_rotation_x(figure.lean + 0.02 * breath)
                * Quat::from_rotation_z(figure.roll),
            gaze * Quat::from_rotation_y(figure.turn)
                * Quat::from_rotation_x(figure.nod)
                * Quat::from_rotation_z(figure.tilt),
        )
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
            gaze * Quat::from_rotation_x(nod) * Quat::from_rotation_z(tilt),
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

// A seat can fix the hips at an angle to the other person. Aim from
// the neck at eye height, rather than from the unturned snout, which
// would make both faces overshoot. Fade out behind the shoulders so a
// partner crossing directly behind cannot whip the head from side to side.
fn face_partner(root: Quat, delta: Vec3) -> Quat {
    let local = root.inverse() * delta;
    let yaw = local.x.atan2(local.z.max(0.1)).clamp(-1.05, 1.05);
    let reach = (1. + local.z / local.xz().length().max(0.1)).clamp(0., 1.);
    Quat::from_rotation_y(yaw * reach) * Quat::from_rotation_x(gaze_angle(local))
}

fn gaze_angle(delta: Vec3) -> f32 {
    -delta.y.atan2(delta.xz().length().max(0.1)).clamp(-0.38, 0.38)
}

pub(crate) fn pose(
    feed: Res<Feed>,
    time: Res<Time>,
    mut contexts: bevy_egui::EguiContexts,
    mut clock: Local<SwayClock>,
    walk: Res<crate::activity::Walking>,
    stage: Res<crate::cast::acting::Stage>,
    stoops: Res<crate::balance::Stoop>,
    stances: Res<crate::cast::stance::Stances>,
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
    let partner = |i: usize| {
        let a = &feed.view.poses[i];
        // Whoever the line on screen is between comes first.
        if let Some(j) = stage.cue(i).and_then(|cue| cue.with).filter(|&j| j != i)
            && feed.view.poses.get(j).is_some_and(|b| b.room == a.room)
        {
            return Some((*eyes.get(j)?)? - eyes[i]?);
        }
        let j = a.partner?;
        let b = feed.view.poses.get(j)?;
        if b.partner != Some(i) || b.act != a.act {
            return None;
        }
        Some(eyes[j]? - eyes[i]?)
    };
    for (&Figure(i), mut rig, _) in &mut dragons {
        rig.focus(partner(i).map(gaze_angle), time.delta_secs());
    }
    for (&Figure(i), spine, root) in &figures {
        let a = &feed.view.poses[i];

        let step = walk.0[i].then(|| walk.1[i]);
        let phase = now * (1.55 + 0.07 * (i % 5) as f32) + i as f32 * 1.37;
        let cue = ctx.as_deref().and_then(|ctx| crate::cast::mouth::cue(ctx, i, a.partner));
        // A line can be said by someone the simulation has waiting or
        // resting; they act it all the same, unless they are asleep.
        let lined = stage.cue(i).filter(|_| step.is_none() && !matches!(a.act, Act::Sleep | Act::Wake));
        let talking = step.is_none() && (a.act == Act::Talk || lined.is_some());
        let gaze = if talking {
            partner(i).map_or(Quat::IDENTITY, |delta| face_partner(root.rotation, delta))
        } else {
            Quat::IDENTITY
        };
        let acted = lined
            .filter(|cue| cue.tone != crate::cast::acting::Tone::Plain)
            .map(|cue| crate::cast::acting::pose(cue, i, phase));
        let (mut trunk, mut look) = motion(spine.waist, phase, step, a.act, gaze, cue, acted);
        if let Some(g) = crate::passing::gaze(&feed, i) {
            // Passing somebody on the lane: the head goes to them, or
            // pointedly the other way, and dips for a nod.
            let local = root.rotation.inverse() * (g.toward - root.translation);
            let bearing = local.x.atan2(local.z.max(0.1)).clamp(-1.05, 1.05);
            // Away is a definite turn of the head, however nearly ahead
            // the other is.
            let yaw = if g.turn < 0. { -bearing.signum() * 0.95 * -g.turn } else { bearing * g.turn };
            look = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(g.dip) * look;
        }
        if let Some(&stoop) = stoops.0.get(i).filter(|s| **s > 0.) {
            // Bent over work: the chest turns forward about the waist and
            // carries head, shoulders and arms with it.
            let bend = Quat::from_rotation_x(stoop);
            trunk.translation = spine.waist + bend * (trunk.translation - spine.waist);
            trunk.rotation = bend * trunk.rotation;
        }
        if let Some(tip) = stances.get(i).map(|body| body.counter()).filter(|tip| tip.abs() > 1e-4) {
            // Hips over one leg: the chest tips back the other way, so the
            // head stays over the feet and the shoulders cross the hips.
            let tip = Quat::from_rotation_z(tip);
            trunk.translation = spine.waist + tip * (trunk.translation - spine.waist);
            trunk.rotation = tip * trunk.rotation;
        }
        if let Some(kick) = crate::field_game::kick(&feed, i) {
            // Turn the opposite shoulder through the strike while keeping
            // the eyes on the ball and the pelvis over the planted foot.
            let turn = Quat::from_rotation_y(0.32 * kick.side * kick.balance());
            trunk.rotation = turn * trunk.rotation;
            trunk.translation = turn * trunk.translation;
            look = look * turn.inverse();
        }
        if let Some(lean) = crate::field_game::lean(&feed, i) {
            // Selling a dummy: the shoulders drop to one side over the hips.
            let tip = Quat::from_rotation_z(lean);
            trunk.translation = spine.waist + tip * (trunk.translation - spine.waist);
            trunk.rotation = tip * trunk.rotation;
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
                    let felt = lined.map_or(Quat::IDENTITY, |cue| {
                        super::ears::felt(kind, side * crate::cast::acting::hand(i), side, cue)
                    });
                    let target = rotate(side, phase, step, a.act, face, cue) * felt;
                    let blend = 1. - (-15. * time.delta_secs()).exp();
                    ear.rotation = ear.rotation.slerp(target, blend);
                }
            }
        }
        if let Ok([mut chest, mut head]) = joints.get_many_mut([spine.chest, spine.head]) {
            // A talker's chest and head ease between speaking, listening
            // and one feeling and the next.
            if talking {
                let turn = chest.rotation.slerp(trunk.rotation, 1. - (-6. * time.delta_secs()).exp());
                let rise = trunk.translation.y - (spine.waist - trunk.rotation * spine.waist).y;
                chest.rotation = turn;
                chest.translation = spine.waist - turn * spine.waist + Vec3::Y * rise;
                head.rotation = head.rotation.slerp(look, 1. - (-10. * time.delta_secs()).exp());
            } else {
                *chest = trunk;
                head.rotation = look;
            }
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
                let step = Frame { phase: i as f32 / 1000., hip: 0.82, running, lean: 0., gain: 1., deep: 0. };
                let (trunk, head) = motion(waist, 0., Some(step), Act::Talk, Quat::IDENTITY, None, None);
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
                    let (trunk, head) = motion(Vec3::Y, i as f32 * 0.01, None, Act::Talk, Quat::IDENTITY, cue, None);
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
    fn seated_partners_meet_each_others_gaze_across_a_rotated_bench() {
        for side in [-1., 1.] {
            let bench = Quat::from_rotation_y(2.4);
            let root = bench * Quat::from_rotation_y(side * 0.61);
            let delta = bench * Vec3::new(side * 1.1, side * 0.23, 0.);
            let gaze = face_partner(root, delta);
            for cue in [None, Some(true), Some(false)] {
                let (chest, head) = motion(Vec3::Y, 0., None, Act::Talk, gaze, cue, None);
                let forward = root * chest.rotation * head * Vec3::Z;
                assert!(forward.dot(delta.normalize()) > 0.999);
            }
        }
    }

    #[test]
    fn neck_has_a_limit_and_relaxes_when_the_partner_is_behind() {
        for x in [-1., 0., 1.] {
            let gaze = face_partner(Quat::IDENTITY, Vec3::X * x);
            assert!((gaze * Vec3::Z).z > 0.49);
            let behind = face_partner(Quat::IDENTITY, Vec3::new(x * 0.01, 0., -1.));
            assert!(behind.abs_diff_eq(Quat::IDENTITY, 0.001));
        }
    }

    #[test]
    fn short_and_tall_partners_look_toward_each_other() {
        for dy in [-0.6, 0.6] {
            let gaze = face_partner(Quat::IDENTITY, Vec3::new(0., dy, 0.75));
            let (trunk, head) = motion(Vec3::Y, 0., None, Act::Talk, gaze, None, None);
            let forward = trunk.rotation * head * Vec3::Z;
            assert!(forward.y * dy > 0.2);
            assert!(forward.z > 0.9);
        }
    }
}
