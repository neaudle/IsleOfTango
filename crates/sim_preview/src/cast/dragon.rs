//! Shared motion and attachment sockets for the organic dragon bodies.
use super::{Design, Dress, Paint, Role, path};
use crate::figure::Slot;
use crate::scene::{Base, Figure};
use bevy::camera::visibility::NoFrustumCulling;
use bevy::gltf::GltfAssetLabel;
use bevy::prelude::*;
use bevy::scene::SceneInstanceReady;
use std::f32::consts::{FRAC_PI_2, TAU};

pub(super) fn curled(line: usize) -> bool {
    line % 3 == 2
}

pub(super) fn rigged_key(key: &str, line: usize) -> Option<&'static str> {
    match key {
        // The curled horns share the short muzzle, grip and fallback mesh.
        "dragon" if curled(line) => Some("dragon-curled-rigged"),
        "dragon" => Some("dragon-rigged"),
        "dragon-swept" => Some("dragon-swept-rigged"),
        _ => None,
    }
}

#[derive(Component, Default)]
pub(crate) struct Rig {
    player: Option<(Entity, [AnimationNodeIndex; 3])>,
    eye_frame: Quat,
    gaze: f32,
    yaw: Option<f32>,
    turn_phase: f32,
    sit: f32,
    still: f32,
    delivery: f32,
    attention: Attention,
    laugh: f32,
    fatigue: f32,
    reach: f32,
    gesture: f32,
    rest_arm: [Quat; 2],
    swept: bool,
    joints: Vec<(Entity, Joint, Option<Transform>)>,
}

impl Rig {
    // Midpoint of the eyes in the standing and settled Sit clip frames.
    // Use the neutral pose so two nodding partners don't chase each other.
    pub(crate) fn eyes(&self) -> Vec3 {
        Vec3::new(0., 1.95 - 0.175 * self.sit, 0.42 + 0.024 * self.sit)
    }

    pub(crate) fn focus(&mut self, pitch: Option<f32>, dt: f32) {
        // The seated clip already lifts the muzzle five degrees.
        let target = pitch.map_or(0., |angle| angle + 0.087 * self.sit);
        self.gaze += (target - self.gaze) * (1. - (-10. * dt).exp());
    }

    fn gesture_weight(&self, dt: f32, speaking: Option<bool>, free: bool) -> f32 {
        if !free {
            return 0.;
        }
        let target = if speaking == Some(true) { self.still } else { 0. };
        self.gesture + (target - self.gesture) * (1. - (-7. * dt).exp())
    }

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
    let curled = key == "dragon-curled-rigged";
    // Leave primitive 6 on its embedded eye painting.
    let mane = match key {
        "dragon-rigged" => 0x283840,
        "dragon-curled-rigged" => 0x522d36,
        _ => 0x423646,
    };
    let colours = [
        (0, Paint::Slot(Slot::Body)),
        (1, Paint::Slot(Slot::Cloth)),
        (2, Paint::Slot(Slot::Coat)),
        (3, Paint::Slot(Slot::Ink)),
        (4, Paint::Slot(Slot::Pale)),
        (5, Paint::Hex(mane)),
        (7, Paint::Hex(0xa84635)),
        (8, Paint::Hex(if curled { 0xffbb65 } else { 0xc8643c })),
    ];
    let wardrobe: Vec<(Handle<Mesh>, Handle<StandardMaterial>)> = colours
        .into_iter()
        .map(|(primitive, colour)| {
            (
                server.load(
                    GltfAssetLabel::Primitive { mesh: 0, primitive }.from_asset(file.clone()),
                ),
                paint(&colour),
            )
        })
        .collect();
    let clips: [Handle<AnimationClip>; 3] =
        [0, 1, 2].map(|i| server.load(GltfAssetLabel::Animation(i).from_asset(file.clone())));
    let hand = Vec3::from_array(design.hand);
    let lining = paint(&Paint::Hex(0x492634));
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
                  mut meshes: ResMut<Assets<Mesh>>,
                  mut graphs: ResMut<Assets<AnimationGraph>>,
                  mut rigs: Query<&mut Rig>| {
                let mut left_wrist = None;
                let mut right_grip = None;
                for entity in children.iter_descendants(ready.entity) {
                    let Ok((name, mesh, player)) = entities.get(entity) else {
                        continue;
                    };
                    if let Some(part) = name.and_then(|n| Joint::named(n.as_str()))
                        && let Ok(mut rig) = rigs.get_mut(root)
                    {
                        if let Some(index) = part.arm_index()
                            && let Ok((local, _)) = joints.get(entity)
                        {
                            rig.rest_arm[index] = local.rotation;
                        }
                        if matches!(part, Joint::Eyes)
                            && let Ok((local, _)) = joints.get(entity)
                        {
                            rig.eye_frame = local.rotation;
                        }
                        rig.joints.push((entity, part, None));
                        if matches!(part, Joint::Jaw) {
                            let inside = commands.spawn((
                                ChildOf(entity),
                                Mesh3d(meshes.add(Sphere::new(1.).mesh().uv(24, 12))),
                                MeshMaterial3d(lining.clone()),
                                opening(rig.swept, 0.),
                                bevy::light::NotShadowCaster,
                            )).id();
                            let swept = rig.swept;
                            rig.joints.push((inside, Joint::Mouth(swept), None));
                        }
                    }
                    if player && let Ok(mut rig) = rigs.get_mut(root) {
                        let (graph, nodes) = AnimationGraph::from_clips(clips.clone());
                        commands
                            .entity(entity)
                            .insert(AnimationGraphHandle(graphs.add(graph)));
                        rig.player = Some((entity, [nodes[0], nodes[1], nodes[2]]));
                    }
                    if let Some(mesh) = mesh {
                        // Animated bounds can extend beyond the bind mesh.
                        commands.entity(entity).insert(NoFrustumCulling);
                        if let Some((_, material)) =
                            wardrobe.iter().find(|(handle, _)| *handle == mesh.0)
                        {
                            commands.entity(entity).insert(MeshMaterial3d(material.clone()));
                        }
                    }
                    let socket = match name.map(Name::as_str) {
                        Some("grip.R") => &mut right_grip,
                        Some("hand.L") => &mut left_wrist,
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
                    *socket = Some((entity, bind));
                }
                if let Some((entity, bind)) = right_grip {
                    let palm = bind.translation;
                    commands.entity(entity).add_child(right);
                    commands.entity(right).insert(mount_at(bind, palm, hand));
                    // Only the right fist has an authored grip. Both hands
                    // mirror one another in the bind pose, before animation.
                    if let Some((wrist, rest)) = left_wrist {
                        let target = Vec3::new(-palm.x, palm.y, palm.z);
                        let offset = Vec3::new(0., hand.y, hand.z);
                        commands.entity(wrist).add_child(left);
                        commands.entity(left).insert(mount_at(rest, target, offset));
                    }
                }
            },
        )
        .id();
    commands.entity(root).add_child(scene);
    (root, right, Some(left))
}

fn mount_at(bind: Transform, palm: Vec3, offset: Vec3) -> Transform {
    GlobalTransform::from_translation(palm - offset)
        .reparented_to(&GlobalTransform::from(bind))
}

#[derive(Clone, Copy)]
enum Joint {
    Brow(f32),
    Ear(f32),
    Eyes,
    Lash,
    Jaw,
    Mouth(bool),
    Chest,
    Neck,
    Head,
    Tail(f32),
    UpperArm,
    Forearm,
}

impl Joint {
    fn arm_index(self) -> Option<usize> {
        match self {
            Self::UpperArm => Some(0),
            Self::Forearm => Some(1),
            _ => None,
        }
    }

    fn named(name: &str) -> Option<Self> {
        Some(match name {
            "upper_arm.R" => Self::UpperArm,
            "forearm.R" => Self::Forearm,
            "brow.L" => Self::Brow(-1.),
            "brow.R" => Self::Brow(1.),
            "pinna.L" => Self::Ear(-1.),
            "pinna.R" => Self::Ear(1.),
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
        let (lift, extend) = if swept { (1.25, 0.89) } else { (1.21, 0.77) };
        (Self {
            shoulder: -lift * sip,
            across: -0.37 * sip,
            elbow: extend * sip,
        }, sip)
    }

    fn speak(phase: f32, seat: f32, weight: f32) -> Self {
        // The seated clip already has a folded elbow and the hand above
        // the table. Lift from the shoulder and let the elbow open a bit.
        let beat = -crate::activity::talk_arm(true, true, phase) * weight;
        Self {
            shoulder: -0.55 * beat,
            elbow: (-0.95 + 1.27 * seat) * beat,
            across: crate::activity::talk_sweep(true, true, phase) * weight,
        }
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

const JAW_ANGLE: f32 = 0.38;

// The lip line belongs to the upper snout. Fill the gap down to the
// moving chin, midway between them in the jaw bone's local frame.
fn opening(swept: bool, jaw: f32) -> Transform {
    let (width, tip) = if swept { (0.052, 0.182) } else { (0.062, 0.154) };
    let half = JAW_ANGLE * jaw * 0.5;
    let mid = Quat::from_rotation_x(-half);
    Transform {
        translation: mid * Vec3::new(0., -0.003, tip * 0.57),
        rotation: mid,
        scale: Vec3::new(width, 0.002 + 0.86 * tip * half.sin(), tip * 0.43),
    }
}

#[derive(Default)]
struct Attention {
    listening: f32,
    ears: f32,
    spirits: f32,
    angles: Vec2,
}

// The card can linger after a line. Let the speaker settle without
// nodding at their own words, and keep the listener's existing pose.
fn line_role(mine: Option<bool>, theirs: Option<bool>) -> Option<bool> {
    match (mine, theirs) {
        (Some(true), _) => Some(true),
        (_, Some(_)) => Some(false),
        _ => None,
    }
}

#[test]
fn lingering_lines_do_not_reverse_the_roles() {
    assert_eq!(line_role(Some(true), None), Some(true));
    assert_eq!(line_role(Some(false), None), None);
    assert_eq!(line_role(None, Some(true)), Some(false));
    assert_eq!(line_role(None, Some(false)), Some(false));
}

impl Attention {
    // Hold the listener's head to one side, with a single delayed nod
    // after the handoff. A breath between words is still the same turn.
    fn update(&mut self, dt: f32, t: f32, speaking: Option<bool>) -> Vec2 {
        let target = match speaking {
            Some(false) => {
                self.listening = (self.listening + dt).min(1.);
                let phase = ((self.listening - 0.25) / 0.75).clamp(0., 1.);
                let dip = 0.085 * (1. - (phase * TAU).cos());
                Vec2::new(dip, 0.115 * (0.63 * t).sin())
            }
            Some(true) => {
                let beat = (t * 5.2).sin().max(0.).powi(3);
                Vec2::new(-0.06 + 0.075 * beat, 0.025 * (1.46 * t).sin())
            }
            None => Vec2::ZERO,
        };
        if speaking != Some(false) {
            self.listening = 0.;
        }
        self.angles = self.angles.lerp(target, 1. - (-11. * dt).exp());
        self.angles
    }

    fn convey(&mut self, dt: f32, act: sim_core::Act, spirits: f32, face: &mut Expression) {
        let asleep = act == sim_core::Act::Sleep;
        let ease = 1. - (-7. * dt).exp();
        let target = if asleep { 0. } else { spirits };
        self.spirits += (target - self.spirits) * ease;
        // The ears turn toward the speaker before the slower answering nod.
        let perk = if self.listening > 0. { 0.28 } else { 0. };
        let rest = if asleep { -0.52 } else { 0.24 * self.spirits + perk };
        self.ears += (rest - self.ears) * (1. - (-12. * dt).exp());
        face.ears += self.ears;
        let (slope, lift) = super::brows::expression(act, self.spirits);
        face.slope = slope;
        face.lift += 0.055 * lift + 0.023 * perk;
    }
}

struct Expression {
    ears: f32,
    slope: f32,
    lift: f32,
    lids: f32,
    jaw: f32,
    breath: f32,
    eye_frame: Quat,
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
        let nod = if talking {
            0.065
        } else if act == Act::Eat {
            0.14 + 0.045 * (3.1 * t).sin()
        } else {
            0.03 * (t * 1.21).sin()
        };
        Self {
            ears: 0.,
            slope: 0.,
            lift: 0.,
            lids,
            jaw: if asleep { 0. } else { speech },
            breath: still * breath,
            eye_frame: Quat::IDENTITY,
            glance,
            nod: awake * nod,
            tilt: if talking { 0. } else { awake * 0.043 * (1.46 * t).sin() },
            sway: awake * (1. - 0.65 * seat),
            phase: t * 1.42 + 0.38 * (0.8 * t).sin(),
        }
    }

    // A laugh lifts the snout and squeezes the eyes shut together.
    // A tired dragon lets the head hang and takes longer to blink.
    fn react(&mut self, t: f32, still: f32, fatigue: f32, laugh: f32) {
        self.lids = (self.lids - 0.4 * fatigue).max(0.) * (1. - laugh);
        self.nod += still * (0.105 * fatigue * (1. - laugh)
            - laugh * (0.17 + 0.035 * (t * 17.).sin()));
        self.glance *= 1. - laugh;
        self.ears -= 0.26 * fatigue + 0.17 * laugh;
        self.lift += 0.009 * (laugh - fatigue);
    }

    fn apply(&self, part: Joint, tr: &mut Transform) {
        match part {
            Joint::UpperArm | Joint::Forearm => {}
            Joint::Ear(side) => {
                tr.rotate_local_z(self.ears * side);
                tr.rotate_local_y(-0.42 * self.ears * side);
            }
            Joint::Brow(side) => {
                // Follow the sloping plane of the eye around the temple.
                let normal = Vec3::new(0.625, 0., 0.78 * side).normalize();
                tr.translation += tr.rotation * Vec3::Y * (0.56 * self.lift);
                tr.rotate_local(Quat::from_axis_angle(normal, self.slope));
            }
            Joint::Eyes | Joint::Lash => {
                // Retract the iris behind the dark rim as the lids meet.
                let closed = 1. - self.lids;
                if matches!(part, Joint::Eyes) {
                    tr.translation -= tr.rotation * Vec3::Z * (0.004 * closed.powi(8));
                }
                tr.scale.y *= 1. - 0.88 * closed;
            }
            Joint::Jaw => tr.rotate_local_x(JAW_ANGLE * self.jaw),
            Joint::Mouth(swept) => *tr = opening(swept, self.jaw),
            Joint::Chest => {
                tr.translation.y += 0.009 * self.breath;
                tr.rotate_local_x(-0.016 * self.breath);
            }
            Joint::Neck => {
                tr.rotate_local_y(self.glance * 0.4);
                tr.rotate_local_x(self.nod * 0.35);
            }
            Joint::Head => {
                // The two head bones have different rolls. Turn in the
                // eyes' frame so a nod doesn't twist the snout sideways.
                let turn = Quat::from_euler(
                    EulerRot::YXZ,
                    self.glance * 0.6,
                    self.nod * 0.65 + 0.012 * self.breath,
                    self.tilt,
                );
                tr.rotate_local(self.eye_frame * turn * self.eye_frame.inverse());
            }
            Joint::Tail(segment) => {
                tr.rotate_local_z(self.sway * (0.095 + 0.08 * segment)
                    * (self.phase - 0.74 * segment).sin());
            }
        }
    }
}

#[test]
fn the_opening_follows_the_chin_at_half_its_angle() {
    for swept in [false, true] {
        let mut previous = 0.;
        for frame in 0..=60 {
            let jaw = frame as f32 / 60.;
            let face = Expression::sample(1., 1., 0., sim_core::Act::Talk, jaw);
            let mut chin = Transform::IDENTITY;
            let mut inside = Transform::IDENTITY;
            face.apply(Joint::Jaw, &mut chin);
            face.apply(Joint::Mouth(swept), &mut inside);
            let world = chin.mul_transform(inside);
            assert!(world.scale.y > previous);
            previous = world.scale.y;
            let middle = (Vec3::Z + chin.rotation * Vec3::Z).normalize();
            assert!((world.rotation * Vec3::Z).abs_diff_eq(middle, 1e-5));
            // The leading edge stays behind the modelled lip.
            let lip = if swept { 0.190 } else { 0.162 };
            assert!(world.transform_point(Vec3::Z).length() < lip);
        }
    }
}

#[test]
fn tired_and_laughing_dragons_move_the_eyes_and_neck_together() {
    let sample = || Expression::sample(1., 1., 0., sim_core::Act::Talk, 0.8);
    let mut tired = sample();
    tired.react(1., 1., 1., 0.);
    assert!(tired.lids < sample().lids && tired.nod > sample().nod);
    let mut laughing = sample();
    laughing.react(1., 1., 1., 1.);
    assert_eq!(laughing.lids, 0.);
    assert!(laughing.nod < sample().nod);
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
    view: Res<crate::View>,
    mut rigs: Query<(&Figure, &mut Rig)>,
    mut bones: Query<&mut Transform>,
    mut contexts: bevy_egui::EguiContexts,
    feed: Res<crate::bridge::Feed>,
    time: Res<Time<Real>>,
    walking: Res<crate::activity::Walking>,
    faces: Res<super::face::Faces>,
) {
    let ctx = contexts.ctx_mut().ok();
    for (figure, mut rig) in &mut rigs {
        let i = figure.0;
        let Some(pose) = feed.view.poses.get(i) else { continue };
        let now = time.elapsed_secs();
        let t = now + i as f32 * 2.37;
        // Use the same real-time floor as the other actor when dialogue
        // is hidden. A visible line takes precedence, including favors.
        use sim_core::Act;
        let partner = pose.partner.filter(|&j| {
            feed.view.poses.get(j).is_some_and(|p| p.act == pose.act && p.partner == Some(i))
        });
        let line = |id| ctx.as_deref().and_then(|ctx| crate::panel::line_cue(ctx, id));
        let mine = line(i);
        let theirs = partner.and_then(line);
        let cue = mine.or(theirs.map(|_| false));
        let act = if pose.act == Act::Assist && cue.is_some() { Act::Talk } else { pose.act };
        // The jaw, lids and brows take the one face every resident has
        // (`face::Look`): a laugh, a glare and a mouthful all reach a dragon.
        let look = faces.of(i);
        let target = look.open;
        let step = time.delta_secs().min(0.25) * 14.;
        rig.delivery += (target - rig.delivery).clamp(-step, step);
        let laugh = look.cheek > 0.5 && look.lid[0] > 0.8;
        rig.laugh += (laugh as u8 as f32 - rig.laugh).clamp(-step * 0.28, step * 0.45);
        rig.fatigue += (pose.drowsy as u8 as f32 - rig.fatigue).clamp(-step * 0.15, step * 0.15);
        let mut expression = Expression::sample(t, rig.still, rig.sit, act, rig.delivery);
        let speaking = if act != Act::Talk {
            None
        } else if cue.is_some() {
            line_role(mine, theirs)
        } else {
            Some(partner.is_none_or(|j| super::mouth::floor(now, i, j).is_some()))
        };
        expression.eye_frame = rig.eye_frame;
        if act == Act::Talk && partner.is_some() {
            expression.nod = rig.still * rig.gaze;
        }
        let angles = rig.attention.update(time.delta_secs(), t, speaking);
        if act != Act::Sleep {
            expression.nod += rig.still * angles.x;
            expression.tilt += rig.still * angles.y;
            expression.react(t, rig.still, rig.fatigue, rig.laugh);
            expression.lids = expression.lids.min(1. - 0.5 * (look.lid[0] + look.lid[1]));
        }
        rig.attention.convey(time.delta_secs(), act, pose.spirits, &mut expression);
        if act != Act::Sleep {
            expression.slope = look.brow_tilt;
        }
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
        let free = !moving
            && held.is_none()
            && !pose.umbrella_open
            && pose.hand_object.is_none()
            && pose.work_tool.is_none()
            && pose.load.is_none()
            && pose.bench.is_none()
            && feed.view.household_hands[i][0].is_none()
            && crate::table_game::seated(&feed, i).is_none();
        // Follow the same handoff as the face. Ease back to the clip
        // between lines, but give a newly occupied hand up immediately.
        rig.gesture = rig.gesture_weight(time.delta_secs(), speaking, free);
        // The bind pose already bends the dragon's elbow forward.
        let reach = if pose.umbrella_open {
            Reach { shoulder: -0.4, elbow: -0.78, across: 0.26 }
        } else if held == Some(Kind::Cup) && !moving {
            let (reach, sip) = Reach::drink(t, rig.sit, rig.swept);
            let dip = 0.16;
            expression.nod += (dip - expression.nod) * sip;
            expression.glance *= 1. - sip;
            expression.tilt *= 1. - sip;
            expression.jaw *= 1. - sip;
            reach
        } else if free && let Some((_, weight, beat)) = view.rover.wave_back(i) {
            Reach {
                shoulder: -1.1 * weight,
                elbow: -1.22 * weight,
                across: (0.38 + 0.27 * beat) * weight,
            }
        } else if rig.gesture > 0.001 {
            Reach::speak(t, rig.sit, rig.gesture)
        } else {
            Reach::tool(rig.reach)
        };
        // Read the unmodified parent first, regardless of scene traversal order.
        let upper = rig.joints.iter().find(|(_, part, _)| matches!(part, Joint::UpperArm))
            .and_then(|(e, _, _)| bones.get(*e).ok()).map(|tr| tr.rotation);

        // Keep the carrying arm out of the walk cycle, but preserve the
        // sampled transforms for restore() when the umbrella folds.
        let rest = rig.rest_arm;
        let upper = if pose.umbrella_open { Some(rest[0]) } else { upper };
        for (entity, part, saved) in &mut rig.joints {
            if let Ok(mut tr) = bones.get_mut(*entity) {
                *saved = Some(*tr);
                if pose.umbrella_open && let Some(index) = part.arm_index() {
                    tr.rotation = rest[index];
                }
                expression.apply(*part, &mut tr);
                if let Some(rotation) = upper {
                    reach.apply(*part, rotation, &mut tr);
                }
            }
        }
    }
}

#[test]
fn both_dragons_nod_straight_toward_a_partner_standing_or_seated() {
    // Local eyes rotations in the two exported rigs.
    for eye_frame in [
        Quat::from_xyzw(-0.19988, -0.07462, -0.07462, 0.97412).normalize(),
        Quat::from_xyzw(-0.07616, 0.39409, 0.39409, 0.82680).normalize(),
    ] {
        for sit in [0., 0.5, 1.] {
            for pitch in [-0.28, 0.32] {
                let mut rig = Rig { sit, ..default() };
                for _ in 0..60 {
                    rig.focus(Some(pitch), 1. / 60.);
                }
                let mut face = Expression::sample(0., 1., sit, sim_core::Act::Talk, 0.);
                face.eye_frame = eye_frame;
                face.nod = rig.gaze;
                let mut neck = Transform::IDENTITY;
                let mut head = Transform::from_rotation(
                    Quat::from_rotation_x(-0.087 * sit) * eye_frame.inverse(),
                );
                face.apply(Joint::Neck, &mut neck);
                face.apply(Joint::Head, &mut head);
                let forward = neck.rotation * head.rotation * eye_frame * Vec3::Z;
                assert!(forward.distance(Quat::from_rotation_x(pitch) * Vec3::Z) < 0.001);
                rig.focus(None, 1. / 60.);
                assert!(rig.gaze.abs() > 0.1);
                rig.focus(None, 1.);
                assert!(rig.gaze.abs() < 0.001);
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
        let lip = if swept { Vec3::new(0.01, 1.59, 0.64) } else { Vec3::new(0.006, 1.59, 0.61) };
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

#[test]
fn a_dragon_acknowledges_the_handoff_once_then_listens() {
    for fps in [30, 60, 120] {
        let mut attention = Attention::default();
        let dt = 1. / fps as f32;
        let mut deepest = 0_f32;
        let mut previous = Vec2::ZERO;
        let mut dips = 0;
        for frame in 0..6 * fps {
            let t = frame as f32 * dt;
            let speaking = !(1.0..5.0).contains(&t);
            let angles = attention.update(dt, t, Some(speaking));
            assert!(angles.distance(previous) < 0.045);
            if angles.x > 0.1 && previous.x <= 0.1 {
                dips += 1;
            }
            if speaking && (0.5..1.).contains(&t) {
                assert!(angles.x < 0.02);
            }
            if (2.5..5.).contains(&t) {
                assert!(angles.x.abs() < 0.001);
            }
            deepest = deepest.max(angles.x);
            previous = angles;
        }
        assert_eq!(dips, 1);
        assert!(deepest > 0.14);
        assert!(previous.x < -0.02);
        assert!(attention.update(1., 7., None).length() < 0.001);
    }
}

#[test]
fn dragon_mount_centres_the_handle_in_the_palm() {
    let bind = Transform::from_xyz(-0.24, 0.98, 0.23)
        .with_rotation(Quat::from_rotation_z(2.8) * Quat::from_rotation_y(0.5));
    let palm = Vec3::new(-0.23, 0.87, 0.29);
    let offset = Vec3::new(0., -0.5, 0.08);
    let mount = bind.mul_transform(mount_at(bind, palm, offset));
    assert!(mount.transform_point(offset).abs_diff_eq(palm, 1e-5));
    assert!((mount.rotation * Vec3::Y).abs_diff_eq(Vec3::Y, 1e-5));
    assert!((mount.rotation * Vec3::Z).abs_diff_eq(Vec3::Z, 1e-5));
}

#[test]
fn mirrored_ears_lead_the_nod_and_brows_follow_mood() {
    use sim_core::Act;
    let mut attention = Attention::default();
    let mut listening = Expression::sample(1., 1., 1., Act::Talk, 0.);
    let angles = attention.update(0.1, 1., Some(false));
    attention.convey(0.1, Act::Talk, 0., &mut listening);
    assert_eq!(angles.x, 0.);
    assert!(listening.ears > 0.1 && listening.ears < 0.28);
    attention.update(1., 2., Some(true));
    let mut worried = Expression::sample(2., 1., 1., Act::Talk, 0.);
    attention.convey(1., Act::Talk, -1., &mut worried);
    for side in [-1., 1.] {
        let ear = |face: &Expression| {
            let mut tr = Transform::IDENTITY;
            face.apply(Joint::Ear(side), &mut tr);
            tr.rotation * (Vec3::X * side)
        };
        assert!(ear(&listening).y > 0. && ear(&listening).z > 0.);
        assert!(ear(&worried).y < 0.);
        let mut brow = Transform::IDENTITY;
        worried.apply(Joint::Brow(side), &mut brow);
        let inner = Vec3::new(-0.78 * side, 0., 0.625);
        assert!((brow.rotation * inner).y > 0.25);
    }
    let mut sleeping = Expression::sample(3., 1., 0., Act::Sleep, 0.);
    attention.convey(1., Act::Sleep, 1., &mut sleeping);
    assert!(sleeping.ears < worried.ears);
    assert_eq!(sleeping.slope, 0.);
}

#[test]
fn dragon_speech_gives_the_hand_back_to_the_clip_or_tool() {
    for fps in [30, 60, 120] {
        let mut rig = Rig { still: 1., ..default() };
        let dt = 1. / fps as f32;
        for frame in 0..fps {
            rig.gesture = rig.gesture_weight(dt, Some(true), true);
            let t = frame as f32 * dt;
            let standing = Reach::speak(t, 0., rig.gesture);
            let seated = Reach::speak(t, 1., rig.gesture);
            assert!(standing.elbow < 0. && seated.elbow > 0.);
            assert!(seated.shoulder + seated.elbow < 0.);
        }
        assert!(rig.gesture > 0.99);
        assert_eq!(rig.gesture_weight(dt, Some(true), false), 0.);
        for _ in 0..fps {
            let next = rig.gesture_weight(dt, Some(false), true);
            assert!(next < rig.gesture && rig.gesture - next < 0.22);
            rig.gesture = next;
        }
        assert!(rig.gesture < 0.001);
    }
}
