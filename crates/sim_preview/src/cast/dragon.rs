//! Shared motion and attachment sockets for both organic dragon bodies.
use super::{Design, Dress, Paint, Role, path};
use crate::figure::Slot;
use crate::scene::{Base, Figure};
use bevy::camera::visibility::NoFrustumCulling;
use bevy::gltf::GltfAssetLabel;
use bevy::prelude::*;
use bevy::scene::SceneInstanceReady;
use std::f32::consts::{FRAC_PI_2, TAU};

pub(super) fn rigged_key(key: &str) -> Option<&'static str> {
    match key {
        "dragon" => Some("dragon-rigged"),
        "dragon-swept" => Some("dragon-swept-rigged"),
        _ => None,
    }
}

#[derive(Component, Default)]
pub(crate) struct Rig {
    player: Option<(Entity, [AnimationNodeIndex; 3])>,
    yaw: Option<f32>,
    turn_phase: f32,
    sit: f32,
    still: f32,
    delivery: f32,
    reach: f32,
    swept: bool,
    joints: Vec<(Entity, Joint, Option<Transform>)>,
}

impl Rig {
    pub(crate) fn pose(
        &mut self,
        players: &mut Query<&mut AnimationPlayer>,
        yaw: f32,
        stride: Option<f32>,
        seat: Option<f32>,
        dt: f32,
    ) -> f32 {
        // Sit starts standing, so its first frame is also the neutral pose.
        let seat = seat.unwrap_or(0.);
        self.sit += (seat - self.sit).clamp(-dt / 0.8, dt / 0.8);
        let previous = self.yaw.unwrap_or(yaw);
        let difference = (yaw - previous).sin().atan2((yaw - previous).cos());
        let (clip, time, yaw) = if let Some(phase) = stride {
            (0, phase * (32. / 30.), yaw)
        } else if seat > 0. || self.sit > 0. {
            (2, self.sit * 0.8, yaw)
        } else if difference.abs() > 0.04 {
            // The clip counters 90 degrees of root yaw per cycle. Reverse
            // playback for a rightward pivot to keep the planted foot in phase.
            let step = difference.clamp(-FRAC_PI_2 * dt, FRAC_PI_2 * dt);
            self.turn_phase = (self.turn_phase - step / FRAC_PI_2).rem_euclid(1.);
            (1, self.turn_phase * (32. / 30.), previous + step)
        } else {
            (2, 0., yaw)
        };
        self.yaw = Some(yaw.rem_euclid(TAU));
        let target = if clip == 2 { 1. } else { 0. };
        self.still += (target - self.still).clamp(-dt * 5., dt * 3.);
        if let Some((entity, clips)) = self.player
            && let Ok(mut player) = players.get_mut(entity)
        {
            let node = clips[clip];
            if !player.is_playing_animation(node) {
                player.stop_all();
            }
            player.play(node).pause().set_seek_time(time);
        }
        yaw
    }
}

pub(super) fn spawn(
    commands: &mut Commands,
    server: &AssetServer,
    base: &Handle<Mesh>,
    id: usize,
    design: &'static Design,
    scale: f32,
    dress: &Dress,
    key: &str,
    paint: &mut dyn FnMut(&Paint) -> Handle<StandardMaterial>,
) -> (Entity, Entity, Option<Entity>) {
    let root = commands
        .spawn((
            Figure(id),
            Rig { swept: key == "dragon-swept-rigged", ..default() },
            Transform::from_scale(Vec3::splat(scale)),
            Visibility::Inherited,
        ))
        .id();
    commands.entity(root).with_child((
        Base(id),
        Mesh3d(base.clone()),
        MeshMaterial3d(dress.coat.clone()),
        crate::scene::activity_marker_transform(),
        bevy::light::NotShadowCaster,
    ));

    // Keep the same mounting frames for tools and shopping bags. Once the
    // scene is ready these mounts move with their respective hand joints.
    let right = commands
        .spawn((
            Transform::from_translation(design.shoulder().into()),
            Visibility::Inherited,
        ))
        .id();
    let left_shoulder = design
        .parts
        .iter()
        .find(|p| p.role == Role::Arm(-1.))
        .unwrap();
    let left = commands
        .spawn((
            Transform::from_translation(left_shoulder.pivot.into()),
            Visibility::Inherited,
        ))
        .id();
    commands.entity(root).add_children(&[right, left]);

    let file = path(key);
    let colours = [
        Paint::Slot(Slot::Body),
        Paint::Slot(Slot::Cloth),
        Paint::Slot(Slot::Coat),
        Paint::Slot(Slot::Ink),
        Paint::Slot(Slot::Pale),
        Paint::Hex(if key == "dragon-rigged" {
            0x283840
        } else {
            0x423646
        }),
        Paint::Hex(0x73c9ba),
        Paint::Hex(0xa84635),
        Paint::Hex(0xc8643c),
    ];
    let wardrobe: Vec<(Handle<Mesh>, Handle<StandardMaterial>)> = colours
        .iter()
        .enumerate()
        .map(|(primitive, colour)| {
            (
                server.load(
                    GltfAssetLabel::Primitive { mesh: 0, primitive }.from_asset(file.clone()),
                ),
                paint(colour),
            )
        })
        .collect();
    let clips: [Handle<AnimationClip>; 3] =
        [0, 1, 2].map(|i| server.load(GltfAssetLabel::Animation(i).from_asset(file.clone())));
    let hand = Vec3::from_array(design.hand);
    let scene = commands
        .spawn(SceneRoot(
            server.load(GltfAssetLabel::Scene(0).from_asset(file)),
        ))
        .observe(
            move |ready: On<SceneInstanceReady>,
                  mut commands: Commands,
                  children: Query<&Children>,
                  entities: Query<(Option<&Name>, Option<&Mesh3d>, Has<AnimationPlayer>)>,
                  joints: Query<(&Transform, &ChildOf)>,
                  mut graphs: ResMut<Assets<AnimationGraph>>,
                  mut rigs: Query<&mut Rig>| {
                for entity in children.iter_descendants(ready.entity) {
                    let Ok((name, mesh, player)) = entities.get(entity) else {
                        continue;
                    };
                    if let Some(part) = name.and_then(|n| Joint::named(n.as_str()))
                        && let Ok(mut rig) = rigs.get_mut(root)
                    {
                        rig.joints.push((entity, part, None));
                    }
                    if player && let Ok(mut rig) = rigs.get_mut(root) {
                        let (graph, nodes) = AnimationGraph::from_clips(clips.clone());
                        commands
                            .entity(entity)
                            .insert(AnimationGraphHandle(graphs.add(graph)));
                        rig.player = Some((entity, [nodes[0], nodes[1], nodes[2]]));
                    }
                    if let Some(mesh) = mesh
                        && let Some((_, material)) =
                            wardrobe.iter().find(|(handle, _)| *handle == mesh.0)
                    {
                        // Animated tail and wing bounds can extend beyond the bind mesh.
                        commands
                            .entity(entity)
                            .insert((MeshMaterial3d(material.clone()), NoFrustumCulling));
                    }
                    let (mount, left_at) = match name.map(Name::as_str) {
                        Some("grip.R") => (right, None),
                        Some("hand.L") => (left, Some(Vec3::from_array(left_shoulder.pivot))),
                        _ => continue,
                    };
                    // SceneReady can run before transform propagation. Build the
                    // bind frame from locals so attachment orientation is stable.
                    let mut bind = Transform::IDENTITY;
                    let mut joint = entity;
                    while joint != ready.entity {
                        let Ok((local, parent)) = joints.get(joint) else {
                            break;
                        };
                        bind = local.mul_transform(bind);
                        joint = parent.parent();
                    }
                    let at = left_at.unwrap_or(bind.translation - hand);
                    let local = GlobalTransform::from_translation(at)
                        .reparented_to(&GlobalTransform::from(bind));
                    commands.entity(entity).add_child(mount);
                    commands.entity(mount).insert(local);
                }
            },
        )
        .id();
    commands.entity(root).add_child(scene);
    (root, right, Some(left))
}

#[derive(Clone, Copy)]
enum Joint {
    Eyes,
    Lash,
    Jaw,
    Chest,
    Neck,
    Head,
    Tail(f32),
    UpperArm,
    Forearm,
}

impl Joint {
    fn named(name: &str) -> Option<Self> {
        Some(match name {
            "upper_arm.R" => Self::UpperArm,
            "forearm.R" => Self::Forearm,
            "eyes" => Self::Eyes,
            "lash" => Self::Lash,
            "jaw" => Self::Jaw,
            "chest" => Self::Chest,
            "neck" => Self::Neck,
            "head" => Self::Head,
            "tail.03" => Self::Tail(0.),
            "tail.04" => Self::Tail(1.),
            _ => return None,
        })
    }
}

// Restore before sampling clips. The face has no animation tracks, and
// even a tracked joint may not be written while a clip is loading.
pub(crate) fn restore(mut rigs: Query<&mut Rig>, mut bones: Query<&mut Transform>) {
    for mut rig in &mut rigs {
        for (entity, _, saved) in &mut rig.joints {
            if let Some(base) = saved.take()
                && let Ok(mut tr) = bones.get_mut(*entity)
            {
                *tr = base;
            }
        }
    }
}

/// Rotations in the chest frame, layered on the sampled arm pose.
#[derive(Default)]
struct Reach {
    shoulder: f32,
    across: f32,
    elbow: f32,
}

impl Reach {
    fn drink(t: f32, seat: f32, swept: bool) -> (Self, f32) {
        // Pause with the cup at the lips, then lower it back to the table.
        // Keep both hands on the authored pose while settling into the chair.
        let ramp = ((t.rem_euclid(6.8) - 1.55).abs() - 0.31).clamp(0., 1.);
        let sip = (1. - ramp * ramp * (3. - 2. * ramp))
            * ((seat - 0.7) / 0.3).clamp(0., 1.);
        let (lift, extend) = if swept { (1.61, 1.72) } else { (1.49, 1.52) };
        (Self {
            shoulder: -lift * sip,
            across: -0.28 * sip,
            elbow: extend * sip,
        }, sip)
    }

    fn tool(pitch: f32) -> Self {
        // Keep the implement's requested pitch while bending the elbow.
        Self { shoulder: pitch * 0.72, elbow: pitch * 0.28, across: 0. }
    }

    fn apply(&self, joint: Joint, upper: Quat, tr: &mut Transform) {
        match joint {
            Joint::UpperArm => {
                tr.rotate_x(self.shoulder);
                tr.rotate_y(self.across);
            }
            Joint::Forearm => {
                // The elbow inherits the upper arm's roll. Express the
                // chest's lateral axis in that frame before flexing.
                tr.rotate_axis(upper.inverse() * Dir3::X, self.elbow);
            }
            _ => {}
        }
    }
}

struct Expression {
    lids: f32,
    jaw: f32,
    breath: f32,
    glance: f32,
    nod: f32,
    tilt: f32,
    sway: f32,
    phase: f32,
}

impl Expression {
    fn sample(t: f32, still: f32, seat: f32, act: sim_core::Act, speech: f32) -> Self {
        use sim_core::Act;
        let asleep = act == Act::Sleep;
        let talking = act == Act::Talk;
        let blink = (t + 0.48 * (0.83 * t).sin()).rem_euclid(5.3);
        let lids = if asleep { 0. } else { ((blink - 0.1).abs() / 0.095).min(1.) };
        let breath = (t * if asleep { 1.13 } else { 1.69 }).sin();
        let awake = if asleep { 0. } else { still };
        // Keep attention on a partner or a meal. Between tasks hold
        // the glance briefly at each end of the turn.
        let look = match act {
            Act::Talk | Act::Eat | Act::Work => 0.03,
            _ => 0.21,
        };
        let glance = awake * look * (2.6 * (0.71 * t + (0.36 * t).sin()).sin()).tanh();
        let emphasis = (t * 5.2).sin().max(0.).powi(3);
        let nod = if talking {
            0.065 + emphasis * (0.08 + 0.08 * speech)
        } else if act == Act::Eat {
            0.14 + 0.045 * (3.1 * t).sin()
        } else {
            0.03 * (t * 1.21).sin()
        };
        Self {
            lids,
            jaw: if asleep { 0. } else { speech },
            breath: still * breath,
            glance,
            nod: awake * nod,
            tilt: awake * (if talking { 0.095 } else { 0.043 }) * (1.46 * t).sin(),
            sway: awake * (1. - 0.65 * seat),
            phase: t * 1.42 + 0.38 * (0.8 * t).sin(),
        }
    }

    fn apply(&self, part: Joint, tr: &mut Transform) {
        match part {
            Joint::UpperArm | Joint::Forearm => {}
            Joint::Eyes | Joint::Lash => {
                // Retract the iris behind the dark rim as the lids meet.
                let closed = 1. - self.lids;
                let depth = if matches!(part, Joint::Lash) { 0.018 } else { -0.045 };
                tr.translation += tr.rotation * Vec3::Z * (depth * closed * closed);
                tr.scale.y *= 1. - 0.88 * closed;
            }
            Joint::Jaw => tr.rotate_local_x(0.31 * self.jaw),
            Joint::Chest => {
                tr.translation.y += 0.009 * self.breath;
                tr.rotate_local_x(-0.016 * self.breath);
            }
            Joint::Neck => {
                tr.rotate_local_y(self.glance * 0.4);
                tr.rotate_local_x(self.nod * 0.35);
            }
            Joint::Head => {
                tr.rotate_local_y(self.glance * 0.6);
                tr.rotate_local_x(self.nod * 0.65 + 0.012 * self.breath);
                tr.rotate_local_z(self.tilt);
            }
            Joint::Tail(segment) => {
                tr.rotate_local_z(self.sway * (0.095 + 0.08 * segment)
                    * (self.phase - 0.74 * segment).sin());
            }
        }
    }
}

#[test]
fn dragon_expression_respects_sleep_stride_and_chair() {
    use sim_core::Act;
    for frame in 0..600 {
        let t = frame as f32 / 60.;
        let asleep = Expression::sample(t, 1., 0., Act::Sleep, 1.);
        assert_eq!((asleep.lids, asleep.jaw, asleep.sway), (0., 0., 0.));
        let walking = Expression::sample(t, 0., 0., Act::Travel, 0.);
        let seated = Expression::sample(t, 1., 1., Act::Talk, 1.);
        for part in [Joint::Chest, Joint::Neck, Joint::Head, Joint::Tail(0.), Joint::Tail(1.)] {
            let mut tr = Transform::IDENTITY;
            walking.apply(part, &mut tr);
            assert_eq!(tr, Transform::IDENTITY);
            seated.apply(part, &mut tr);
            assert!(tr.rotation.is_normalized());
            assert!(tr.translation.length() < 0.01);
            if matches!(part, Joint::Tail(_)) {
                assert!(tr.rotation.angle_between(Quat::IDENTITY) < 0.065);
            }
        }
    }
}

pub(crate) fn act(
    mut rigs: Query<(&Figure, &mut Rig)>,
    mut bones: Query<&mut Transform>,
    mut contexts: bevy_egui::EguiContexts,
    feed: Res<crate::bridge::Feed>,
    time: Res<Time>,
    walking: Res<crate::activity::Walking>,
) {
    let ctx = contexts.ctx_mut().ok();
    for (figure, mut rig) in &mut rigs {
        let i = figure.0;
        let Some(pose) = feed.view.poses.get(i) else { continue };
        let t = time.elapsed_secs() + i as f32 * 2.37;
        let target = ctx.as_deref().and_then(|c| crate::panel::speaking_for(c, i))
            .map_or(0., |s| (s * 13. + (s * 7.).sin()).sin().abs() * (0.74 + 0.26 * (19. * s).sin()));
        let step = time.delta_secs() * 14.;
        rig.delivery += (target - rig.delivery).clamp(-step, step);
        let mut expression = Expression::sample(t, rig.still, rig.sit, pose.act, rig.delivery);
        let moving = walking.0.get(i).copied().unwrap_or(false);
        let held = crate::activity::held(&feed.data, pose);
        use crate::activity::{Kind, arm, grip_pose};
        let using_tool = matches!(held, Some(Kind::Hammer | Kind::Rod | Kind::Book | Kind::OpenComic));
        let pitch = if grip_pose(&feed.data, pose, moving).is_some() || (!moving && using_tool) {
            arm(&feed.data, pose, i, 1., moving, feed.view.visual_time() as f32)
                * (1. - rig.sit)
        } else {
            0.
        };
        rig.reach += (pitch - rig.reach).clamp(-step, step);
        let reach = if held == Some(Kind::Cup) && !moving {
            let (reach, sip) = Reach::drink(t, rig.sit, rig.swept);
            let dip = 0.16;
            expression.nod += (dip - expression.nod) * sip;
            expression.glance *= 1. - sip;
            expression.tilt *= 1. - sip;
            reach
        } else {
            Reach::tool(rig.reach)
        };
        // Read the unmodified parent first, regardless of scene traversal order.
        let upper = rig.joints.iter().find(|(_, part, _)| matches!(part, Joint::UpperArm))
            .and_then(|(e, _, _)| bones.get(*e).ok()).map(|tr| tr.rotation);

        for (entity, part, saved) in &mut rig.joints {
            if let Ok(mut tr) = bones.get_mut(*entity) {
                *saved = Some(*tr);
                expression.apply(*part, &mut tr);
                if let Some(rotation) = upper {
                    reach.apply(*part, rotation, &mut tr);
                }
            }
        }
    }
}

#[test]
fn dragon_reaches_the_mug_to_each_snout() {
    // Sit at 0.8 s, in model metres. The mug is kept level by activity::cups.
    let upper = Quat::from_xyzw(0.954, 0.14, 0.045, 0.261).normalize();
    let lower = Quat::from_xyzw(-0.827, -0.123, 0.092, 0.54).normalize();
    let hand = Quat::from_xyzw(0.09, -0.321, 0.131, 0.934).normalize();
    let handle = Vec3::Y * 0.2341 + hand * Vec3::new(0.0381, 0.1097, -0.0237);
    let chest = Quat::from_rotation_x(0.17);
    let rim = |reach: Reach| {
        let mut arm = Transform::from_rotation(upper);
        let mut forearm = Transform::from_rotation(lower);
        reach.apply(Joint::UpperArm, upper, &mut arm);
        reach.apply(Joint::Forearm, upper, &mut forearm);
        Vec3::new(0.2, 1.201, 0.221)
            + chest * arm.rotation * (Vec3::Y * 0.2746 + forearm.rotation * handle)
            + Vec3::new(-0.085, 0.062, 0.)
    };
    for swept in [false, true] {
        let lip = if swept { Vec3::new(0.01, 1.57, 0.79) } else { Vec3::new(0.006, 1.57, 0.72) };
        let mut prev = rim(Reach::default());
        for frame in 0..=408 {
            let t = frame as f32 / 60.;
            let (reach, sip) = Reach::drink(t, 1., swept);
            let at = rim(reach);
            assert!(at.distance(prev) < 0.021);
            if sip > 0.999 {
                assert!(at.distance(lip) < 0.06, "{at:?} {lip:?}");
            }
            assert_eq!(Reach::drink(t, 0.5, swept).1, 0.);
            prev = at;
        }
        assert_eq!(Reach::drink(1.55, 1., swept).1, 1.);
    }
}

#[test]
fn dragon_elbow_preserves_tool_pitch_despite_arm_roll() {
    let upper = Quat::from_rotation_z(0.7) * Quat::from_rotation_x(2.9);
    let reach = Reach::tool(-1.2);
    let mut arm = Transform::from_rotation(upper);
    let mut elbow = Transform::IDENTITY;
    reach.apply(Joint::UpperArm, upper, &mut arm);
    reach.apply(Joint::Forearm, upper, &mut elbow);
    let expected = Quat::from_rotation_x(-1.2) * upper;
    assert!((arm.rotation * elbow.rotation).abs_diff_eq(expected, 1e-5));
}
