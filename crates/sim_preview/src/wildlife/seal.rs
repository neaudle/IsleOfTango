//! Harbour seals at the haul-out: bodies with a spine, not markers.
//!
//! Each seal is one lofted skin on five joints (hips, tail, chest, neck,
//! head) with four flippers. What it does comes from where it is and what is
//! near it: it loafs above the tide line, shuffles up the sand when the tide
//! reaches it, goes for a swim and hauls out again, lifts its head when
//! someone comes close and makes for the water when they come too close.
//! Out there it bobs upright and watches until the beach is quiet.
use super::loft::{Lofted, Spot, mix, ring, smooth, speckle};
use crate::{bridge::Feed, terrain, water};
use bevy::camera::visibility::NoFrustumCulling;
use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::prelude::*;
use sim_core::ecology::{Fauna, Visibility as Sighting};

/// Seals drawn for each group the kernel reports in view.
const PER_GROUP: u8 = 3;
/// Nose to the root of the hind flippers, in metres, for a full-grown seal.
const LENGTH: f32 = 1.6;
/// Someone this close has every head up.
const WARY: f32 = 10.;
/// Someone this close sends them to the water.
const FLEE: f32 = 5.;
/// How far a seal has to be left alone before it comes back, in metres.
const CLEAR: f32 = 18.;
/// Seconds the beach must stay clear before a frightened seal returns.
const SETTLE: f32 = 45.;
/// The first and last day of the year with pups on the sand.
const PUPS: std::ops::RangeInclusive<u64> = 250..=345;

fn z(along: f32) -> f32 {
    (along - 0.5) * LENGTH
}

/// Where each joint turns, in the seal's own space.
const TAIL: Vec3 = Vec3::new(0., 0.09, -0.37);
const CHEST: Vec3 = Vec3::new(0., 0.12, 0.08);
const NECK: Vec3 = Vec3::new(0., 0.13, 0.38);
const HEAD: Vec3 = Vec3::new(0., 0.15, 0.56);

#[derive(Clone, Copy, Default, Debug, PartialEq)]
struct Pose {
    /// Hind flippers lifted, radians.
    tail: f32,
    chest: f32,
    neck: f32,
    head: f32,
    /// Head turned to one side.
    look: f32,
    /// Rolled onto a flank.
    roll: f32,
    /// The whole body stood on end, as a seal treads water.
    rise: f32,
    fore: [f32; 2],
}

impl Pose {
    const FLAT: Self = Self {
        tail: 0.04,
        chest: 0.,
        neck: -0.04,
        head: 0.03,
        look: 0.,
        roll: 0.,
        rise: 0.,
        fore: [0.; 2],
    };

    fn toward(self, to: Self, t: f32) -> Self {
        let l = |a: f32, b: f32| a + (b - a) * t;
        Self {
            tail: l(self.tail, to.tail),
            chest: l(self.chest, to.chest),
            neck: l(self.neck, to.neck),
            head: l(self.head, to.head),
            look: l(self.look, to.look),
            roll: l(self.roll, to.roll),
            rise: l(self.rise, to.rise),
            fore: [l(self.fore[0], to.fore[0]), l(self.fore[1], to.fore[1])],
        }
    }
}

/// What a seal lying out is doing with itself.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Idle {
    Flat,
    /// Head and hind flippers both off the sand.
    Banana,
    Look(f32),
    Side(f32),
    Scratch(f32),
}

impl Idle {
    fn pose(self, clock: f32) -> Pose {
        match self {
            Self::Flat => Pose::FLAT,
            Self::Banana => Pose {
                tail: 0.6,
                chest: 0.26,
                neck: 0.34,
                head: -0.22,
                ..Pose::FLAT
            },
            Self::Look(yaw) => Pose {
                chest: 0.2,
                neck: 0.5,
                head: -0.34,
                look: yaw + 0.12 * (clock * 0.7).sin(),
                ..Pose::FLAT
            },
            Self::Side(side) => Pose {
                roll: side * 1.25,
                neck: 0.1,
                fore: if side > 0. { [0.9, 0.] } else { [0., 0.9] },
                tail: 0.1,
                ..Pose::FLAT
            },
            Self::Scratch(side) => {
                let rub = 0.9 + 0.5 * (clock * 9.).sin();
                Pose {
                    roll: side * 0.55,
                    neck: 0.25,
                    look: -side * 0.5,
                    fore: if side > 0. { [rub, 0.] } else { [0., rub] },
                    ..Pose::FLAT
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    Loaf,
    /// Hitching over the sand, to a place to lie or to the water.
    Shuffle { to: Vec2, hurry: bool, swim: bool },
    /// In the water: heading for `to`, then treading there until `until`.
    Swim { to: Vec2, until: f32, home: bool },
}

#[derive(Component)]
pub(crate) struct Seal {
    site: usize,
    index: u8,
    pup: bool,
    size: f32,
    state: State,
    idle: Idle,
    idle_until: f32,
    at: Vec2,
    height: f32,
    yaw: f32,
    pose: Pose,
    /// Seconds this seal has been alive on screen; drives every small motion.
    clock: f32,
    /// How long the beach has been clear since it was frightened.
    quiet: Option<f32>,
    choices: u32,
    placed: bool,
}

#[derive(Component)]
pub(crate) struct Rig {
    hips: Entity,
    tail: Entity,
    chest: Entity,
    neck: Entity,
    head: Entity,
    fore: [Entity; 2],
}

/// The lie of one beach.
#[derive(Clone, Copy)]
pub(crate) struct Shore {
    pub centre: Vec2,
    pub seaward: Vec2,
    pub along: Vec2,
    /// Metres from the centre to water deep enough to swim in.
    pub edge: f32,
}

fn hash(a: u32, b: u32) -> f32 {
    let mut x = a.wrapping_mul(0x9E37_79B9) ^ b.wrapping_mul(0x85EB_CA6B).rotate_left(13);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    x = x.wrapping_mul(0x297A_2D39);
    x ^= x >> 15;
    (x >> 8) as f32 / (1 << 24) as f32
}

impl Shore {
    /// Read the beach round a haul-out from the ground itself: which way is
    /// the sea, and how far to swimming depth.
    pub(super) fn read(centre: Vec2, ground: impl Fn(Vec2) -> f32, reach: f32) -> Option<Self> {
        let sea = water::LEVEL;
        let mut best: Option<(f32, Vec2, f32)> = None;
        for k in 0..32 {
            let dir = Vec2::from_angle(k as f32 / 32. * std::f32::consts::TAU);
            // The first swimming water along this bearing, if the way there
            // only goes down.
            let mut edge = None;
            for step in 1..=(reach / 0.75) as u32 {
                let r = step as f32 * 0.75;
                let h = ground(centre + dir * r);
                if h > sea + 3.5 && reach < 50. {
                    break;
                }
                if h < sea - 0.6 {
                    edge = Some(r);
                    break;
                }
            }
            if let Some(edge) = edge
                && best.is_none_or(|(old, ..)| edge < old)
            {
                best = Some((edge, dir, edge));
            }
        }
        let (_, seaward, edge) = best?;
        Some(Self {
            centre,
            seaward,
            along: seaward.perp(),
            edge,
        })
    }

    /// A place on dry sand for seal `index`, its `attempt`th choice.
    fn lie(&self, index: u8, attempt: u32, tide: f32, ground: impl Fn(Vec2) -> f32) -> Vec2 {
        let key = u32::from(index) * 977 + attempt * 131;
        for tries in 0..16 {
            let u = (hash(key, tries * 2) - 0.5) * 22.;
            let v = hash(key, tries * 2 + 1) * (self.edge + 3.) - 3.;
            let p = self.centre + self.along * u + self.seaward * v;
            if (tide + 0.25..tide + 2.8).contains(&ground(p)) {
                return p;
            }
        }
        self.centre
    }

    /// Somewhere to swim to, off the beach.
    fn offing(&self, index: u8, attempt: u32, ground: impl Fn(Vec2) -> f32) -> Vec2 {
        let key = u32::from(index) * 613 + attempt * 89;
        let u = (hash(key, 1) - 0.5) * 26.;
        let mut out = self.edge + 3. + hash(key, 2) * 12.;
        // Keep going until there is water to float in.
        for _ in 0..12 {
            if ground(self.centre + self.along * u + self.seaward * out) < water::LEVEL - 0.7 {
                break;
            }
            out += 3.;
        }
        self.centre + self.along * u + self.seaward * out
    }
}

const COATS: [([f32; 3], [f32; 3], [f32; 3]); 4] = [
    // back, belly, spots
    ([0.50, 0.51, 0.52], [0.80, 0.78, 0.72], [0.20, 0.20, 0.22]),
    ([0.22, 0.22, 0.25], [0.47, 0.45, 0.43], [0.62, 0.60, 0.56]),
    ([0.47, 0.40, 0.32], [0.76, 0.69, 0.57], [0.22, 0.17, 0.13]),
    ([0.63, 0.63, 0.62], [0.86, 0.84, 0.79], [0.36, 0.36, 0.38]),
];

fn body(coat: usize) -> Lofted {
    // along, half width, half height, belly flattening, lift off the sand
    const RINGS: [[f32; 5]; 17] = [
        [0.00, 0.035, 0.030, 0.1, 0.03],
        [0.04, 0.075, 0.060, 0.2, 0.02],
        [0.10, 0.125, 0.100, 0.3, 0.01],
        [0.18, 0.180, 0.150, 0.4, 0.],
        [0.28, 0.235, 0.200, 0.45, 0.],
        [0.38, 0.265, 0.230, 0.5, 0.],
        [0.48, 0.270, 0.235, 0.5, 0.],
        [0.57, 0.250, 0.220, 0.45, 0.],
        [0.65, 0.215, 0.190, 0.4, 0.],
        [0.72, 0.170, 0.155, 0.3, 0.01],
        [0.78, 0.140, 0.135, 0.25, 0.025],
        [0.83, 0.135, 0.135, 0.2, 0.035],
        [0.88, 0.132, 0.128, 0.2, 0.04],
        [0.92, 0.112, 0.105, 0.2, 0.05],
        [0.955, 0.088, 0.075, 0.2, 0.065],
        [0.985, 0.060, 0.048, 0.2, 0.08],
        [1.00, 0.022, 0.018, 0.2, 0.10],
    ];
    let rings: Vec<_> = RINGS
        .iter()
        .map(|&[along, w, h, flat, lift]| ring(z(along), lift, w, h, flat))
        .collect();
    let (back, belly, spots) = COATS[coat];
    Lofted::new(&rings, 20, |s| {
        let seed = coat as f32 * 7.3;
        let mut c = mix(belly, back, smooth(-0.55, 0.3, s.up));
        // Spots gather on the back and thin out toward the belly.
        let blotch = speckle(s.at * 15., seed);
        c = mix(c, spots, smooth(0.6, 0.7, blotch) * smooth(-0.6, 0.1, s.up) * 0.85);
        let grain = 0.93 + 0.14 * speckle(s.at * 46., seed + 3.);
        c = c.map(|v| v * grain);
        // A pale muzzle with a dark nose on the end of it.
        c = mix(c, mix(belly, [0.9, 0.88, 0.84], 0.4), smooth(0.93, 0.97, s.along) * 0.8);
        if s.along > 0.99 || (s.along > 0.975 && s.up > 0.2) {
            c = [0.07, 0.06, 0.06];
        }
        c
    })
}

fn weigh(spot: Spot) -> [(u16, f32); 4] {
    let s = spot.along;
    let tail = 1. - smooth(0.15, 0.36, s);
    let chest = smooth(0.46, 0.64, s);
    let neck = smooth(0.68, 0.79, s);
    let head = smooth(0.82, 0.88, s);
    // Hips keep what the tail and the front leave: joints 0 and 1.
    if s < 0.42 {
        [(0, 1. - tail), (1, tail), (2, 0.), (3, 0.)]
    } else {
        [(0, 1. - chest), (2, chest - neck), (3, neck - head), (4, head)]
    }
}

/// A flat paddle from its root at the origin out along +Z.
fn flipper(length: f32, width: f32, tint: [f32; 3]) -> Lofted {
    let rings = [
        (0., 0.45, 0.9),
        (0.2, 0.75, 1.),
        (0.5, 1., 0.8),
        (0.8, 0.85, 0.55),
        (1., 0.3, 0.3),
    ]
    .map(|(t, w, thick): (f32, f32, f32)| {
        ring(t * length, -0.022 * thick, width * 0.5 * w, 0.022 * thick, 0.)
    });
    Lofted::new(&rings, 8, |s| mix(tint, [0.1, 0.1, 0.11], s.along * 0.5))
}

#[derive(Resource)]
pub(super) struct Art {
    bodies: [Handle<Mesh>; 4],
    fore: [Handle<Mesh>; 4],
    hind: [Handle<Mesh>; 4],
    eye: Handle<Mesh>,
    binds: Handle<SkinnedMeshInverseBindposes>,
    fur: Handle<StandardMaterial>,
    eye_paint: Handle<StandardMaterial>,
}

impl Art {
    pub(super) fn new(
        meshes: &mut Assets<Mesh>,
        materials: &mut Assets<StandardMaterial>,
        binds: &mut Assets<SkinnedMeshInverseBindposes>,
    ) -> Self {
        let coats = [0, 1, 2, 3];
        Self {
            bodies: coats.map(|c| meshes.add(body(c).skinned(weigh))),
            fore: coats.map(|c| meshes.add(flipper(0.34, 0.17, COATS[c].0).mesh())),
            hind: coats.map(|c| meshes.add(flipper(0.36, 0.2, COATS[c].0).mesh())),
            eye: meshes.add(Sphere::new(1.).mesh().ico(2).unwrap()),
            binds: binds.add(SkinnedMeshInverseBindposes::from(
                [Vec3::ZERO, TAIL, CHEST, NECK, HEAD]
                    .map(|at| Mat4::from_translation(-at))
                    .to_vec(),
            )),
            fur: materials.add(StandardMaterial {
                base_color: Color::WHITE,
                perceptual_roughness: 0.62,
                reflectance: 0.35,
                ..default()
            }),
            eye_paint: materials.add(StandardMaterial {
                base_color: Color::srgb(0.03, 0.025, 0.02),
                perceptual_roughness: 0.12,
                ..default()
            }),
        }
    }
}

/// How many seals one site can ever show: grown ones, then pups.
pub(super) fn most(fauna: Fauna) -> (u8, u8) {
    (fauna.members() * PER_GROUP, fauna.members())
}

pub(super) fn spawn(commands: &mut Commands, art: &Art, site: usize, index: u8, pup: bool) {
    let key = u32::from(index) + if pup { 100 } else { 0 };
    let coat = if pup { 3 } else { (hash(key, 7) * 3.99) as usize };
    let size = if pup {
        0.5 + 0.08 * hash(key, 8)
    } else {
        // A few big animals, most middling, some of last year's young.
        0.78 + 0.42 * hash(key, 8).powf(1.4)
    };
    let joint = |commands: &mut Commands, at: Vec3| {
        commands
            .spawn((Transform::from_translation(at), Visibility::Inherited))
            .id()
    };
    let hips = joint(commands, Vec3::ZERO);
    let tail = joint(commands, TAIL);
    let chest = joint(commands, CHEST);
    let neck = joint(commands, NECK - CHEST);
    let head = joint(commands, HEAD - NECK);
    commands.entity(hips).add_children(&[tail, chest]);
    commands.entity(chest).add_child(neck);
    commands.entity(neck).add_child(head);
    let part = |commands: &mut Commands, mesh: &Handle<Mesh>, at: Transform| {
        commands
            .spawn((Mesh3d(mesh.clone()), MeshMaterial3d(art.fur.clone()), at))
            .id()
    };
    let fore = [1., -1.].map(|side: f32| {
        let root = joint(commands, Vec3::new(side * 0.2, 0.06, z(0.6)) - CHEST);
        let paddle = part(
            commands,
            &art.fore[coat],
            Transform::from_rotation(Quat::from_rotation_y(side * 2.1)),
        );
        commands.entity(root).add_child(paddle);
        commands.entity(chest).add_child(root);
        root
    });
    for side in [1., -1.] {
        let paddle = part(
            commands,
            &art.hind[coat],
            Transform::from_translation(Vec3::new(side * 0.045, 0.07, z(0.03)) - TAIL)
                .with_rotation(Quat::from_rotation_y(std::f32::consts::PI + side * 0.2)),
        );
        commands.entity(tail).add_child(paddle);
    }
    for side in [1., -1.] {
        let eye = commands
            .spawn((
                Mesh3d(art.eye.clone()),
                MeshMaterial3d(art.eye_paint.clone()),
                Transform::from_translation(Vec3::new(side * 0.076, 0.21, z(0.93)) - HEAD)
                    .with_scale(Vec3::splat(0.037)),
            ))
            .id();
        commands.entity(head).add_child(eye);
    }
    let skin = commands
        .spawn((
            Mesh3d(art.bodies[coat].clone()),
            MeshMaterial3d(art.fur.clone()),
            SkinnedMesh {
                inverse_bindposes: art.binds.clone(),
                joints: vec![hips, tail, chest, neck, head],
            },
            NoFrustumCulling,
            Transform::IDENTITY,
        ))
        .id();
    commands
        .spawn((
            Seal {
                site,
                index,
                pup,
                size,
                state: State::Loaf,
                idle: Idle::Flat,
                idle_until: 0.,
                at: Vec2::ZERO,
                height: 0.,
                yaw: 0.,
                pose: Pose::FLAT,
                clock: hash(key, 3) * 100.,
                quiet: None,
                choices: 0,
                placed: false,
            },
            Rig {
                hips,
                tail,
                chest,
                neck,
                head,
                fore,
            },
            Transform::default(),
            Visibility::Hidden,
        ))
        .add_children(&[hips, skin]);
}

impl Seal {
    fn roll(&mut self, salt: u32) -> f32 {
        self.choices = self.choices.wrapping_add(1);
        hash(
            u32::from(self.index) * 31 + if self.pup { 7919 } else { 0 } + salt,
            self.choices,
        )
    }

    /// Pick what to do next while lying out.
    fn next_idle(&mut self) -> Idle {
        let side = if self.roll(1) < 0.5 { -1. } else { 1. };
        match self.roll(2) {
            r if r < 0.38 => Idle::Flat,
            r if r < 0.58 => Idle::Banana,
            r if r < 0.8 => Idle::Look((self.roll(3) - 0.5) * 2.2),
            r if r < 0.93 => Idle::Side(side),
            _ => Idle::Scratch(side),
        }
    }
}

fn turn_toward(yaw: f32, want: f32, most: f32) -> f32 {
    let delta = (want - yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
        - std::f32::consts::PI;
    yaw + delta.clamp(-most, most)
}

fn heading(dir: Vec2) -> f32 {
    dir.x.atan2(dir.y)
}

/// One seal for `dt` seconds. `threat` is the nearest person or machine.
/// Returns true the moment it takes fright.
fn step(
    seal: &mut Seal,
    shore: &Shore,
    dt: f32,
    tide: f32,
    threat: Option<Vec2>,
    ground: &impl Fn(Vec2) -> f32,
) -> bool {
    seal.clock += dt;
    let mut bolted = false;
    let near = threat.map(|t| (t, t.distance(seal.at)));
    let scared = near.is_some_and(|(_, d)| d < FLEE);
    // The beach is not quiet while anyone stands near the seal or its sand.
    let crowded = near.is_some_and(|(t, d)| d < CLEAR || t.distance(shore.centre) < CLEAR + 8.);
    if let Some(quiet) = &mut seal.quiet {
        *quiet = if crowded { 0. } else { *quiet + dt };
    }
    let ease = 1. - (-dt * 3.2).exp();
    match seal.state {
        State::Loaf => {
            seal.height = ground(seal.at);
            if scared {
                bolted = true;
                seal.quiet = Some(0.);
                seal.state = State::Shuffle {
                    to: shore.offing(seal.index, seal.choices, ground),
                    hurry: true,
                    swim: true,
                };
            } else if seal.height < tide + 0.1 {
                // The tide has come up to it.
                let attempt = seal.choices;
                seal.choices += 1;
                seal.state = State::Shuffle {
                    to: shore.lie(seal.index, attempt, tide + 0.3, ground),
                    hurry: false,
                    swim: false,
                };
            } else if let Some((at, d)) = near.filter(|(_, d)| *d < WARY) {
                // Head up, watching whoever it is.
                let bearing = heading(at - seal.at);
                let turn = (bearing - seal.yaw + std::f32::consts::PI)
                    .rem_euclid(std::f32::consts::TAU)
                    - std::f32::consts::PI;
                let lift = smooth(WARY, FLEE, d);
                seal.idle = Idle::Look(turn.clamp(-1.3, 1.3));
                seal.idle_until = seal.clock + 2.;
                let mut pose = Idle::Look(turn.clamp(-1.3, 1.3)).pose(0.);
                pose.chest += 0.2 * lift;
                pose.neck += 0.15 * lift;
                seal.pose = seal.pose.toward(pose, ease);
            } else {
                if seal.clock >= seal.idle_until {
                    let r = seal.roll(4);
                    if r < 0.05 && !seal.pup {
                        seal.state = State::Shuffle {
                            to: shore.offing(seal.index, seal.choices, ground),
                            hurry: false,
                            swim: true,
                        };
                    } else if r < 0.1 {
                        let attempt = seal.choices;
                        seal.state = State::Shuffle {
                            to: shore.lie(seal.index, attempt, tide, ground),
                            hurry: false,
                            swim: false,
                        };
                    } else {
                        seal.idle = seal.next_idle();
                        seal.idle_until = seal.clock + 5. + 16. * seal.roll(5);
                    }
                }
                seal.pose = seal.pose.toward(seal.idle.pose(seal.clock), ease * 0.6);
            }
        }
        State::Shuffle { to, hurry, swim } => {
            let hurry = hurry || scared;
            let delta = to - seal.at;
            let pace = if hurry { 1.7 } else { 0.5 } * seal.size.sqrt();
            // Each hitch throws the chest forward and the hips after it.
            let beat = seal.clock * if hurry { 11. } else { 6.5 };
            let surge = 0.55 + 0.45 * beat.sin();
            if let Some(dir) = delta.try_normalize() {
                seal.yaw = turn_toward(seal.yaw, heading(dir), dt * 2.4);
                let facing = Vec2::new(seal.yaw.sin(), seal.yaw.cos());
                seal.at += facing * pace * surge * dt * facing.dot(dir).max(0.2);
            }
            seal.height = ground(seal.at);
            seal.pose = seal.pose.toward(
                Pose {
                    chest: 0.2 + 0.2 * beat.sin(),
                    neck: 0.3,
                    head: -0.3,
                    tail: 0.12 - 0.2 * beat.sin(),
                    fore: [0.3 * beat.sin().max(0.), 0.3 * beat.sin().max(0.)],
                    ..Pose::FLAT
                },
                (ease * 2.5).min(1.),
            );
            let afloat = seal.height < tide - 0.3 * seal.size;
            if swim && afloat {
                seal.state = State::Swim {
                    to,
                    until: seal.clock + 40. + 90. * seal.roll(6),
                    home: false,
                };
            } else if delta.length() < 0.35 || (!swim && afloat) {
                seal.state = State::Loaf;
                seal.idle = Idle::Flat;
                seal.idle_until = seal.clock + 4. + 8. * seal.roll(7);
            }
        }
        State::Swim { to, until, home } => {
            let floor = ground(seal.at);
            let delta = to - seal.at;
            let arrived = delta.length() < 0.8;
            // Low in the water with the back awash; upright when it stops to look.
            let afloat = tide - 0.2 * seal.size;
            let treading = arrived && !home;
            let level = if treading { tide - 0.52 * seal.size } else { afloat };
            seal.height += (level.max(floor) - seal.height) * (1. - (-dt * 2.).exp());
            if !arrived && let Some(dir) = delta.try_normalize() {
                seal.yaw = turn_toward(seal.yaw, heading(dir), dt * 1.8);
                let facing = Vec2::new(seal.yaw.sin(), seal.yaw.cos());
                seal.at += facing * 1.3 * seal.size.sqrt() * dt;
            }
            let pose = if treading {
                // Face whoever is on the beach, or the beach itself.
                let watch = threat.unwrap_or(shore.centre);
                seal.yaw = turn_toward(seal.yaw, heading(watch - seal.at), dt * 1.2);
                Pose {
                    rise: 1.3,
                    head: -1.1,
                    neck: 0.1,
                    look: 0.25 * (seal.clock * 0.5).sin(),
                    fore: [0.5 + 0.2 * (seal.clock * 2.).sin(); 2],
                    ..Pose::FLAT
                }
            } else {
                Pose {
                    neck: 0.22,
                    head: -0.1,
                    tail: 0.08 * (seal.clock * 5.).sin(),
                    ..Pose::FLAT
                }
            };
            seal.pose = seal.pose.toward(pose, ease * 0.8);
            if home {
                // Wading in: once the sand carries it, it is shuffling again.
                if floor > tide - 0.25 * seal.size {
                    seal.state = State::Shuffle {
                        to,
                        hurry: false,
                        swim: false,
                    };
                }
            } else if arrived && seal.clock >= until {
                let settled = seal.quiet.is_none_or(|quiet| quiet >= SETTLE);
                if settled && seal.roll(8) < 0.6 {
                    seal.quiet = None;
                    let attempt = seal.choices;
                    seal.state = State::Swim {
                        to: shore.lie(seal.index, attempt, tide, ground),
                        until: 0.,
                        home: true,
                    };
                } else {
                    seal.state = State::Swim {
                        to: shore.offing(seal.index, seal.choices, ground),
                        until: seal.clock + 15. + 30. * seal.roll(9),
                        home: false,
                    };
                }
            }
        }
    }
    bolted
}

/// Seconds of seal life in one drawn frame: stopped when the island is,
/// and never so fast that the beach turns frantic.
pub(super) fn pace(feed: &Feed, real: f32) -> f32 {
    let speed = feed.view.speed.min(4) as f32;
    (real * speed).min(0.25)
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn animate(
    time: Res<Time>,
    feed: Res<Feed>,
    view: Res<crate::View>,
    drawn: Option<Res<terrain::HillsideGround>>,
    mut shores: Local<Vec<Option<Shore>>>,
    mut seen_minute: Local<u64>,
    mut seals: Query<(&mut Seal, &Rig, &mut Transform, &mut Visibility)>,
    mut joints: Query<&mut Transform, Without<Seal>>,
    mut told: Local<f32>,
) {
    *told = (*told - time.delta_secs()).max(0.);
    let f = &feed.view;
    let ground = |p: Vec2| {
        let (x, z) = (f64::from(p.x), f64::from(p.y));
        (match drawn.as_deref() {
            Some(drawn) => terrain::drawn_surface(&feed.ground, drawn, x, z),
            None => terrain::surface(&feed.ground, x, z),
        }) as f32
    };
    if shores.len() != f.wildlife.len() {
        *shores = f
            .wildlife
            .iter()
            .map(|(site, _)| {
                (site.fauna == Fauna::Seals)
                    .then(|| Shore::read(super::center(*site).xz(), ground, 45.))
                    .flatten()
            })
            .collect();
    }
    // A skip ahead or back is another hour: everyone is found lying out.
    let jumped = f.minute.abs_diff(*seen_minute) > 20;
    *seen_minute = f.minute;
    let dt = pace(&feed, time.delta_secs());
    let tide = water::surface_height(f.minute);
    let doy = f.minute / 1440 % 365;
    let mut threats: Vec<Option<Vec<Vec2>>> = vec![None; f.wildlife.len()];
    for (mut seal, rig, mut transform, mut visibility) in &mut seals {
        let (site, condition) = f.wildlife[seal.site];
        let Some(shore) = shores[seal.site] else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        let groups = match condition {
            Sighting::Visible(n) => n,
            _ => 0,
        };
        let shown = if seal.pup {
            PUPS.contains(&doy) && seal.index < groups
        } else {
            seal.index < groups * PER_GROUP
        };
        if !shown {
            visibility.set_if_neq(Visibility::Hidden);
            seal.placed = false;
            continue;
        }
        visibility.set_if_neq(Visibility::Inherited);
        if !seal.placed || jumped {
            seal.placed = true;
            // A pup lies against the flank of the seal with its number.
            seal.at = shore.lie(seal.index, 0, tide, ground)
                + if seal.pup {
                    Vec2::from_angle(f32::from(seal.index) * 2.4) * 0.75
                } else {
                    Vec2::ZERO
                };
            seal.yaw = heading(shore.seaward) + (seal.roll(10) - 0.5) * 3.4;
            seal.state = State::Loaf;
            seal.idle = seal.next_idle();
            seal.idle_until = seal.clock + 14. * seal.roll(11);
            seal.pose = seal.idle.pose(seal.clock);
            seal.quiet = None;
            seal.height = ground(seal.at);
        }
        let near = threats[seal.site].get_or_insert_with(|| {
            let mut all: Vec<Vec2> = f
                .poses
                .iter()
                .enumerate()
                .filter(|(_, pose)| pose.room == site.room)
                .map(|(who, _)| crate::location(&feed, who).xz())
                .collect();
            all.extend(view.rover.standing_at().map(|p| p.xz()));
            all.retain(|p| p.distance(shore.centre) < 80.);
            all
        });
        let threat = near
            .iter()
            .copied()
            .min_by(|a, b| a.distance(seal.at).total_cmp(&b.distance(seal.at)));
        let bolted = step(&mut seal, &shore, dt, tide, threat, &ground);
        // If it was the bot that did it, whoever came to watch has a word.
        if bolted
            && *told == 0.
            && let Some(bot) = view.rover.standing_at()
            && threat.is_some_and(|t| t.distance(bot.xz()) < 0.1)
            && let Some(watcher) = (0..f.poses.len()).find(|&who| {
                super::observed(f, who).is_some_and(|(seen, _)| seen.room == site.room)
            })
        {
            *told = 90.;
            let _ = feed.input.try_send(crate::bridge::Cmd::RoverScaredSeals(watcher));
        }

        // Lie along the slope of the sand; float level.
        let ashore = !matches!(seal.state, State::Swim { .. });
        let tilt = if ashore {
            let e = 0.4 * seal.size;
            let (dx, dz) = (
                ground(seal.at + Vec2::X * e) - ground(seal.at - Vec2::X * e),
                ground(seal.at + Vec2::Y * e) - ground(seal.at - Vec2::Y * e),
            );
            let normal = Vec3::new(-dx, 2. * e, -dz).normalize();
            Quat::from_rotation_arc(Vec3::Y, normal)
        } else {
            Quat::IDENTITY
        };
        let bob = if ashore { 0. } else { 0.03 * (seal.clock * 1.7).sin() };
        transform.translation = Vec3::new(seal.at.x, seal.height + bob, seal.at.y);
        transform.rotation = tilt * Quat::from_rotation_y(seal.yaw);
        transform.scale = Vec3::splat(seal.size);

        let pose = seal.pose;
        // Breathing: the chest swells a little, slowly.
        let breath = 0.012 * (seal.clock * 1.3).sin();
        let mut set = |joint: Entity, rotation: Quat| {
            if let Ok(mut t) = joints.get_mut(joint) {
                t.rotation = rotation;
            }
        };
        set(
            rig.hips,
            Quat::from_rotation_z(pose.roll) * Quat::from_rotation_x(-pose.rise),
        );
        set(rig.tail, Quat::from_rotation_x(pose.tail));
        set(rig.chest, Quat::from_rotation_x(-pose.chest - breath));
        set(
            rig.neck,
            Quat::from_rotation_y(pose.look * 0.5) * Quat::from_rotation_x(-pose.neck),
        );
        set(
            rig.head,
            Quat::from_rotation_y(pose.look * 0.5) * Quat::from_rotation_x(-pose.head),
        );
        for (k, side) in [1., -1.].into_iter().enumerate() {
            set(rig.fore[k], Quat::from_rotation_z(side * pose.fore[k]));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A beach that falls 1 m in 8 toward +X, with the sea at the datum.
    fn beach(p: Vec2) -> f32 {
        water::LEVEL + 1.5 - p.x / 8.
    }

    fn seal(shore: &Shore) -> Seal {
        Seal {
            site: 0,
            index: 2,
            pup: false,
            size: 1.,
            state: State::Loaf,
            idle: Idle::Flat,
            idle_until: 0.,
            at: shore.lie(2, 0, water::LEVEL, beach),
            height: 0.,
            yaw: 0.,
            pose: Pose::FLAT,
            clock: 0.,
            quiet: None,
            choices: 0,
            placed: true,
        }
    }

    #[test]
    fn the_shore_is_read_from_the_ground() {
        let shore = Shore::read(Vec2::ZERO, beach, 45.).unwrap();
        assert!(shore.seaward.x > 0.95, "{:?}", shore.seaward);
        // Swimming depth is 0.6 m under the sea: 2.1 m of fall, 16.8 m out.
        assert!((shore.edge - 16.8).abs() < 1., "{}", shore.edge);
        for index in 0..15 {
            let h = beach(shore.lie(index, 0, water::LEVEL, beach));
            assert!(h > water::LEVEL + 0.2 && h < water::LEVEL + 2.9, "{h}");
        }
        assert!(beach(shore.offing(3, 0, beach)) < water::LEVEL - 0.6);
    }

    #[test]
    fn a_seal_left_alone_stays_on_the_sand_or_goes_for_a_swim_and_comes_back() {
        let shore = Shore::read(Vec2::ZERO, beach, 45.).unwrap();
        let mut seal = seal(&shore);
        let (mut swam, mut returned) = (false, false);
        for _ in 0..(3600 * 10) {
            step(&mut seal, &shore, 0.1, water::LEVEL, None, &beach);
            let afloat = matches!(seal.state, State::Swim { .. });
            returned |= swam && seal.state == State::Loaf;
            swam |= afloat;
            if !afloat {
                assert!(beach(seal.at) > water::LEVEL - 0.45, "ashore under water");
            }
            assert!(seal.at.distance(shore.centre) < 60.);
        }
        assert!(swam && returned, "swam {swam}, returned {returned}");
    }

    #[test]
    fn a_crowded_seal_watches_then_bolts_and_returns_when_the_beach_is_quiet() {
        let shore = Shore::read(Vec2::ZERO, beach, 45.).unwrap();
        let mut seal = seal(&shore);
        let home = seal.at;
        // Someone stands eight metres up the beach: head up, staying put.
        let watcher = home - Vec2::X * 8.;
        for _ in 0..100 {
            step(&mut seal, &shore, 0.1, water::LEVEL, Some(watcher), &beach);
        }
        assert_eq!(seal.state, State::Loaf);
        assert!(seal.pose.neck > 0.3, "{:?}", seal.pose);
        assert!(matches!(seal.idle, Idle::Look(_)));
        // They walk right up to it.
        let close = home - Vec2::X * 3.;
        let mut afloat_at = None;
        for tick in 0..600 {
            step(&mut seal, &shore, 0.1, water::LEVEL, Some(close), &beach);
            if matches!(seal.state, State::Swim { .. }) {
                afloat_at.get_or_insert(tick);
            }
        }
        assert!(afloat_at.is_some_and(|t| t < 300), "in the water by {afloat_at:?}");
        // While they stand there it stays out.
        for _ in 0..3000 {
            step(&mut seal, &shore, 0.1, water::LEVEL, Some(close), &beach);
            assert!(matches!(seal.state, State::Swim { home: false, .. }));
        }
        // They leave; it hauls out again.
        let mut back = false;
        for _ in 0..12000 {
            step(&mut seal, &shore, 0.1, water::LEVEL, None, &beach);
            back |= seal.state == State::Loaf;
        }
        assert!(back, "still {:?}", seal.state);
    }

    #[test]
    fn a_rising_tide_moves_a_seal_up_the_beach() {
        let shore = Shore::read(Vec2::ZERO, beach, 45.).unwrap();
        let mut seal = seal(&shore);
        let before = beach(seal.at);
        let tide = before + 0.4;
        for _ in 0..1200 {
            step(&mut seal, &shore, 0.1, tide, None, &beach);
            if seal.state == State::Loaf && beach(seal.at) > tide + 0.1 {
                break;
            }
        }
        assert!(beach(seal.at) > tide + 0.1, "{} against tide {tide}", beach(seal.at));
    }

    #[test]
    fn every_vertex_follows_joints_that_add_up_to_one() {
        let body = body(0);
        for spot in &body.spots {
            let w = weigh(*spot);
            let total: f32 = w.iter().map(|(_, w)| w).sum();
            assert!((total - 1.).abs() < 1e-4);
            assert!(w.iter().all(|(_, w)| *w >= -1e-6));
        }
    }
}
