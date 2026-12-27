//! Gulls: on the piers, along the strands, afloat off them and wheeling
//! over the nesting stack.
//!
//! A gull stands, floats or flies. It flies by steering: a heading that can
//! only turn so fast, a bank that follows the turn, wings that beat to climb
//! and are held in a shallow M to glide. Nothing schedules a flock: a bird
//! gets restless, or someone walks or drives too close and the ones nearest
//! go up, and the ones beside those follow.
use super::loft::{Lofted, Ring, mix, smooth, speckle};
use super::seal::Shore;
use crate::{bridge::Feed, terrain, water};
use bevy::prelude::*;
use sim_core::ecology::{Fauna, Visibility as Sighting};

/// Birds wheeling or sitting at the stack for each group the kernel reports.
const PER_GROUP: u8 = 4;
/// And out on the stack itself.
const ON_STACK: u8 = 6;
/// A walker this close puts a standing gull up.
const FLUSH: f32 = 3.2;
/// Cruising speed in metres a second.
const CRUISE: f32 = 8.5;
/// Past this distance from the camera a flock is neither drawn nor moved.
const FAR: f32 = 900.;
/// These are big northern gulls, drawn a little bigger still so they read
/// from the height the island is usually watched from.
const SIZE: f32 = 1.3;
const INNER: f32 = 0.3;
const OUTER: f32 = 0.38;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Goal {
    Perch(usize),
    Float(usize),
    /// Circle the flock's own air until the clock reaches this.
    Soar(f32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    Stand,
    Float,
    Fly(Goal),
}

#[derive(Component)]
pub(crate) struct Gull {
    flock: usize,
    index: u8,
    state: State,
    until: f32,
    at: Vec3,
    yaw: f32,
    bank: f32,
    pitch: f32,
    speed: f32,
    /// 1 with the wings shut along the flanks, 0 spread.
    fold: f32,
    /// How hard the wings are beating, 0 (held still) to 1.
    beat: f32,
    /// A step or two on foot: where to, on the ground.
    walk: Option<Vec2>,
    clock: f32,
    choices: u32,
    placed: bool,
}

#[derive(Component)]
pub(crate) struct Wings {
    inner: [Entity; 2],
    outer: [Entity; 2],
    legs: Entity,
}

#[derive(Clone, Copy)]
struct Perch {
    at: Vec2,
    /// A built surface to stand on; otherwise the ground under `at`.
    deck: Option<f32>,
}

pub(crate) struct Flock {
    /// The habitat whose season and weather decide how many are about.
    site: Option<usize>,
    /// The place people come to, whose visitors can put the birds up.
    room: Option<usize>,
    centre: Vec3,
    perches: Vec<Perch>,
    floats: Vec<Vec2>,
    /// Radius and height above `centre` of the air this flock circles in.
    air: (f32, f32),
    pub(super) birds: u8,
    /// Birds about for each group the kernel reports at `site`.
    per_group: u8,
}

#[derive(Resource, Default)]
pub(crate) struct Flocks(pub Vec<Flock>);

fn hash(a: u32, b: u32) -> f32 {
    let mut x = a.wrapping_mul(0x9E37_79B9) ^ b.wrapping_mul(0x85EB_CA6B).rotate_left(13);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    x = x.wrapping_mul(0x297A_2D39);
    x ^= x >> 15;
    (x >> 8) as f32 / (1 << 24) as f32
}

impl Flocks {
    /// Where gulls gather: the nesting stack while the colony is in, every
    /// pier, and every strand with sea in front of it.
    pub(super) fn find(feed: &Feed) -> Self {
        let ground = |p: Vec2| {
            terrain::surface(&feed.ground, f64::from(p.x), f64::from(p.y)) as f32
        };
        let mut flocks = Vec::new();
        for (site, (habitat, _)) in feed.view.wildlife.iter().enumerate() {
            if habitat.fauna != Fauna::Seabirds {
                continue;
            }
            let centre = super::center(*habitat);
            let perches = (0..18)
                .map(|k| {
                    let turn = Vec2::from_angle(k as f32 * 2.39996);
                    Perch {
                        at: centre.xz() + turn * (2.5 + 0.55 * k as f32),
                        deck: None,
                    }
                })
                .collect();
            flocks.push(Flock {
                site: Some(site),
                room: Some(habitat.room),
                centre,
                perches,
                floats: Vec::new(),
                air: (16., 9.),
                birds: habitat.fauna.members() * PER_GROUP,
                per_group: PER_GROUP,
            });
            // The stack itself, out in the sea: the top of it white with
            // birds and the air round it full of them.
            if let Some(stack) = feed.data.landmarks.iter().find(|l| l.name == "West Stack") {
                let top = Vec2::new(stack.x as f32, stack.y as f32);
                let perches: Vec<_> = (0..40)
                    .map(|k| top + Vec2::from_angle(k as f32 * 2.39996) * (4. + 9. * (k as f32).sqrt()))
                    .filter(|p| ground(*p) > water::LEVEL + 6.)
                    .map(|at| Perch { at, deck: None })
                    .collect();
                if !perches.is_empty() {
                    flocks.push(Flock {
                        site: Some(site),
                        room: None,
                        centre: Vec3::new(top.x, ground(top), top.y),
                        perches,
                        floats: Vec::new(),
                        air: (65., 22.),
                        birds: habitat.fauna.members() * ON_STACK,
                        per_group: ON_STACK,
                    });
                }
            }
        }
        for (room, r) in feed.data.rooms.iter().enumerate() {
            if let Some(pier) = feed.fleet.piers.room(room) {
                let head = pier.head();
                // Inside the kerb that runs along each edge.
                let edge = crate::scene::PIER_WIDTH / 2. - 1.1;
                let length = head.z - pier.shore.z;
                let perches = (0..10)
                    .map(|k| {
                        let side = if k % 2 == 0 { -1. } else { 1. };
                        Perch {
                            at: Vec2::new(
                                pier.shore.x + side * edge,
                                pier.shore.z + length * (0.3 + 0.07 * k as f32),
                            ),
                            deck: Some(head.y),
                        }
                    })
                    .collect();
                let floats = (0..6)
                    .map(|k| {
                        let side = if k % 2 == 0 { -1. } else { 1. };
                        Vec2::new(
                            pier.shore.x + side * (9. + 4. * k as f32),
                            head.z - 12. * k as f32 + 8.,
                        )
                    })
                    .collect();
                flocks.push(Flock {
                    site: None,
                    room: Some(room),
                    centre: head.with_z(pier.shore.z + length * 0.6),
                    perches,
                    floats,
                    air: (22., 9.),
                    birds: 9,
                    per_group: 0,
                });
            } else if r.key.contains("strand") {
                let centre = crate::scene::center(r);
                let Some(shore) = Shore::read(centre.xz(), ground, 90.) else {
                    continue;
                };
                let tide_line = shore.edge * 0.72;
                let spot = |k: u32, out: f32| {
                    shore.centre
                        + shore.seaward * (tide_line + out)
                        + shore.along * ((hash(room as u32 + 11, k) - 0.5) * 34.)
                };
                let perches: Vec<_> = (0..10)
                    .map(|k| spot(k, -1. - 4. * hash(room as u32, k)))
                    .filter(|p| ground(*p) > water::LEVEL + 0.35)
                    .map(|at| Perch { at, deck: None })
                    .collect();
                let floats: Vec<_> = (0..6)
                    .map(|k| spot(k + 40, shore.edge * 0.4 + 4. + 9. * hash(room as u32, k + 40)))
                    .filter(|p| ground(*p) < water::LEVEL - 0.4)
                    .collect();
                if perches.len() < 3 {
                    continue;
                }
                let middle = shore.centre + shore.seaward * tide_line;
                flocks.push(Flock {
                    site: None,
                    room: Some(room),
                    centre: Vec3::new(middle.x, water::LEVEL + 1., middle.y),
                    perches,
                    floats,
                    air: (18., 8.),
                    birds: 7,
                    per_group: 0,
                });
            }
        }
        Self(flocks)
    }
}

const WHITE: [f32; 3] = [0.95, 0.95, 0.93];
const MANTLE: [f32; 3] = [0.58, 0.62, 0.66];
const TIP: [f32; 3] = [0.30, 0.32, 0.35];
const BILL: [f32; 3] = [0.93, 0.74, 0.18];
const BROWN: [f32; 3] = [0.50, 0.43, 0.36];

fn at(z: f32, y: f32, w: f32, h: f32) -> Ring {
    Ring {
        at: Vec3::new(0., y, z),
        half: Vec2::new(w, h),
        flat: 0.25,
    }
}

/// Tail tip to bill tip along +Z, about 0.6 m. `young` is a first-winter
/// bird: mottled brown all over, with a dark bill.
fn body(young: bool) -> Lofted {
    let rings = [
        at(-0.31, 0.012, 0.04, 0.006),
        at(-0.22, 0.01, 0.052, 0.018),
        at(-0.13, 0.005, 0.072, 0.052),
        at(-0.03, 0., 0.094, 0.082),
        at(0.06, 0.004, 0.09, 0.084),
        at(0.13, 0.022, 0.066, 0.066),
        at(0.18, 0.046, 0.05, 0.052),
        at(0.215, 0.062, 0.05, 0.05),
        at(0.245, 0.062, 0.04, 0.04),
        at(0.262, 0.056, 0.018, 0.02),
        at(0.295, 0.05, 0.013, 0.015),
        at(0.318, 0.042, 0.004, 0.006),
    ];
    Lofted::new(&rings, 12, |s| {
        let bill = s.along > 0.8;
        if young {
            let mottle = speckle(s.at * 38., 3.);
            let c = mix(BROWN, [0.78, 0.72, 0.64], mottle * 0.9 - 0.15 * s.up);
            return if bill { [0.16, 0.14, 0.13] } else { c };
        }
        if bill {
            // A red spot near the tip of the lower mandible.
            return if s.along > 0.88 && s.along < 0.95 && s.up < -0.2 {
                [0.8, 0.2, 0.12]
            } else {
                BILL
            };
        }
        let back = smooth(0.1, 0.5, s.up) * smooth(0.14, 0.24, s.along) * (1. - smooth(0.4, 0.5, s.along));
        mix(WHITE, MANTLE, back)
    })
}

/// One half of a wing, from its joint at the origin out along +Z.
fn wing(length: f32, chords: [f32; 4], outer: bool, young: bool) -> Lofted {
    let rings = [0., 0.35, 0.75, 1.].map(|t: f32| {
        let k = (t * 3.).round() as usize;
        Ring {
            // The leading edge runs straight; the chord trails behind it.
            at: Vec3::new(chords[k] * 0.5 - 0.05, 0., t * length),
            half: Vec2::new(chords[k] * 0.5, 0.012 * (1.3 - t)),
            flat: 0.6,
        }
    });
    Lofted::new(&rings, 10, |s| {
        if young {
            return mix(BROWN, [0.3, 0.26, 0.22], if outer { s.along } else { 0.2 });
        }
        if s.up < -0.2 {
            return WHITE;
        }
        // White along the trailing edge, dark toward the tip of the hand.
        let trailing = smooth(0.55, 0.95, s.side);
        let c = if outer {
            mix(MANTLE, TIP, smooth(0.35, 0.9, s.along))
        } else {
            MANTLE
        };
        mix(c, WHITE, trailing.max(if outer { smooth(0.93, 1., s.along) } else { 0. }))
    })
}

#[derive(Resource)]
pub(super) struct Art {
    body: [Handle<Mesh>; 2],
    inner: [Handle<Mesh>; 2],
    outer: [Handle<Mesh>; 2],
    eye: Handle<Mesh>,
    leg: Handle<Mesh>,
    plumage: Handle<StandardMaterial>,
    dark: Handle<StandardMaterial>,
    pink: Handle<StandardMaterial>,
}

impl Art {
    pub(super) fn new(meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>) -> Self {
        let both = [false, true];
        let mut paint = |color: Color, rough: f32| {
            materials.add(StandardMaterial {
                base_color: color,
                perceptual_roughness: rough,
                double_sided: true,
                cull_mode: None,
                ..default()
            })
        };
        Self {
            body: both.map(|young| meshes.add(body(young).mesh())),
            inner: both
                .map(|young| meshes.add(wing(INNER, [0.2, 0.2, 0.19, 0.18], false, young).mesh())),
            outer: both
                .map(|young| meshes.add(wing(OUTER, [0.18, 0.15, 0.09, 0.02], true, young).mesh())),
            eye: meshes.add(Sphere::new(1.).mesh().ico(1).unwrap()),
            leg: meshes.add(Cuboid::new(0.012, 0.11, 0.012)),
            plumage: paint(Color::WHITE, 0.8),
            dark: paint(Color::srgb(0.05, 0.05, 0.05), 0.3),
            pink: paint(Color::srgb(0.84, 0.6, 0.55), 0.7),
        }
    }
}

pub(super) fn spawn(commands: &mut Commands, art: &Art, flock: usize, index: u8) {
    let key = flock as u32 * 97 + u32::from(index);
    let head = Gull {
        flock,
        index,
        state: State::Stand,
        until: 0.,
        at: Vec3::ZERO,
        yaw: 0.,
        bank: 0.,
        pitch: 0.,
        speed: 0.,
        fold: 1.,
        beat: 0.,
        walk: None,
        clock: hash(key, 2) * 60.,
        choices: 0,
        placed: false,
    };
    bird(commands, art, key, head);
}

/// A gull flown by something other than its flock (`snatch`): the body is
/// the same, and whoever has it says where it is and what its wings do.
#[derive(Component)]
pub(crate) struct Puppet(pub u8);

/// How many puppets stand by.
pub(crate) const PUPPETS: u8 = 5;

pub(super) fn spawn_puppets(commands: &mut Commands, art: &Art) {
    for k in 0..PUPPETS {
        bird(commands, art, 9000 + u32::from(k) * 13, Puppet(k));
    }
}

/// What a puppet looks like this frame.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Flown {
    pub at: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub bank: f32,
    /// 1 with the wings shut, 0 spread.
    pub fold: f32,
    /// How hard they are beating, 0 to 1.
    pub beat: f32,
    pub clock: f32,
    pub standing: bool,
}

/// Put each puppet where `flown` says, or out of sight.
pub(crate) fn fly_puppets(
    flown: impl Fn(u8) -> Option<Flown>,
    puppets: &mut Query<(&Puppet, &Wings, &mut Transform, &mut Visibility), Without<Gull>>,
    parts: &mut Query<(&mut Transform, &mut Visibility), (Without<Gull>, Without<Puppet>, Without<crate::boat::Skiff>)>,
) {
    for (puppet, wings, mut transform, mut visibility) in puppets.iter_mut() {
        let Some(f) = flown(puppet.0) else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        visibility.set_if_neq(Visibility::Inherited);
        transform.translation = f.at + Vec3::Y * if f.standing { 0.165 * SIZE } else { 0. };
        transform.scale = Vec3::splat(SIZE);
        transform.rotation = Quat::from_rotation_y(f.yaw) * Quat::from_rotation_x(f.pitch) * Quat::from_rotation_z(f.bank);
        if let Ok((_, mut legs)) = parts.get_mut(wings.legs) {
            legs.set_if_neq(if f.standing { Visibility::Inherited } else { Visibility::Hidden });
        }
        let (inner, outer) = wing_turns(f.fold, f.beat, f.clock);
        for k in 0..2 {
            if let Ok((mut t, _)) = parts.get_mut(wings.inner[k]) {
                t.rotation = inner[k].0;
                t.scale = inner[k].1;
            }
            if let Ok((mut t, _)) = parts.get_mut(wings.outer[k]) {
                t.rotation = outer[k];
            }
        }
    }
}

/// The two halves of each wing: spread and beating from the shoulder with
/// the hand a beat behind, held in a shallow M, or laid back along the
/// flank.
fn wing_turns(fold: f32, beat: f32, clock: f32) -> ([(Quat, Vec3); 2], [Quat; 2]) {
    let phase = clock * 20.;
    let reach = 0.1 + 0.62 * beat;
    let arm = 0.14 + reach * phase.sin() - 0.1 * beat;
    let hand = -0.24 * (1. - beat) + reach * 0.9 * (phase - 1.1).sin();
    let side = [1f32, -1.];
    (
        side.map(|side| {
            (
                Quat::from_rotation_y(side * 1.42 * fold) * Quat::from_rotation_z(side * (arm * (1. - fold) - 0.25 * fold)),
                Vec3::new(1. - 0.42 * fold, 1., 1. - 0.3 * fold),
            )
        }),
        side.map(|side| Quat::from_rotation_y(side * 0.1 * fold) * Quat::from_rotation_z(side * hand * (1. - fold))),
    )
}

fn bird(commands: &mut Commands, art: &Art, key: u32, head: impl Bundle) {
    let young = usize::from(hash(key, 1) < 0.22);
    let mut wings = Wings {
        inner: [Entity::PLACEHOLDER; 2],
        outer: [Entity::PLACEHOLDER; 2],
        legs: Entity::PLACEHOLDER,
    };
    let root = commands
        .spawn((head, Transform::default(), Visibility::Hidden))
        .with_children(|bird| {
            bird.spawn((
                Mesh3d(art.body[young].clone()),
                MeshMaterial3d(art.plumage.clone()),
                Transform::IDENTITY,
            ));
            for side in [1., -1.] {
                bird.spawn((
                    Mesh3d(art.eye.clone()),
                    MeshMaterial3d(art.dark.clone()),
                    Transform::from_xyz(side * 0.043, 0.075, 0.225).with_scale(Vec3::splat(0.009)),
                ));
            }
            wings.legs = bird
                .spawn((Transform::IDENTITY, Visibility::Inherited))
                .with_children(|legs| {
                    for side in [1., -1.] {
                        legs.spawn((
                            Mesh3d(art.leg.clone()),
                            MeshMaterial3d(art.pink.clone()),
                            Transform::from_xyz(side * 0.035, -0.11, -0.02),
                        ));
                    }
                })
                .id();
            for (k, side) in [1., -1.].into_iter().enumerate() {
                // The half wings are modelled along +Z; turn each to its side.
                let lie = Transform::from_rotation(Quat::from_rotation_y(
                    side * std::f32::consts::FRAC_PI_2,
                ))
                .with_scale(Vec3::new(side, 1., 1.));
                wings.inner[k] = bird
                    .spawn((
                        Transform::from_xyz(side * 0.05, 0.045, 0.06),
                        Visibility::Inherited,
                    ))
                    .with_children(|arm| {
                        arm.spawn((
                            Mesh3d(art.inner[young].clone()),
                            MeshMaterial3d(art.plumage.clone()),
                            lie,
                        ));
                        wings.outer[k] = arm
                            .spawn((
                                Transform::from_xyz(side * INNER, 0., 0.),
                                Visibility::Inherited,
                            ))
                            .with_children(|hand| {
                                hand.spawn((
                                    Mesh3d(art.outer[young].clone()),
                                    MeshMaterial3d(art.plumage.clone()),
                                    lie,
                                ));
                            })
                            .id();
                    })
                    .id();
            }
        })
        .id();
    commands.entity(root).insert(wings);
}

fn turn_toward(yaw: f32, want: f32, most: f32) -> f32 {
    let delta = (want - yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
        - std::f32::consts::PI;
    yaw + delta.clamp(-most, most)
}

impl Gull {
    fn roll(&mut self, salt: u32) -> f32 {
        self.choices = self.choices.wrapping_add(1);
        hash(self.flock as u32 * 7907 + u32::from(self.index) * 31 + salt, self.choices)
    }

    fn take_off(&mut self, goal: Goal) {
        self.state = State::Fly(goal);
        self.walk = None;
        self.speed = self.speed.max(3.);
    }

    /// Somewhere else in the flock's own ground or water to go and sit.
    fn elsewhere(&mut self, flock: &Flock, dry: bool) -> Goal {
        if (dry || flock.floats.is_empty()) && !flock.perches.is_empty() {
            Goal::Perch((self.roll(21) * flock.perches.len() as f32) as usize % flock.perches.len())
        } else if !flock.floats.is_empty() {
            Goal::Float((self.roll(22) * flock.floats.len() as f32) as usize % flock.floats.len())
        } else {
            Goal::Soar(self.clock + 20.)
        }
    }
}

/// What the world is like for a flock this frame.
struct Air<'a, G: Fn(Vec2) -> f32> {
    flock: &'a Flock,
    ground: &'a G,
    tide: f32,
    /// People and machines near enough to matter, on the ground.
    threats: &'a [Vec2],
    /// Where a neighbour has just gone up in alarm.
    alarm: Option<Vec3>,
    night: bool,
    windy: bool,
    /// A boat under way near this flock: something worth following.
    boat: Option<Vec3>,
}

impl<G: Fn(Vec2) -> f32> Air<'_, G> {
    /// Where bird `index` stands on perch `k`: birds sharing one spread out.
    fn perch(&self, k: usize, index: u8) -> Vec3 {
        let perch = self.flock.perches[k];
        let jitter = hash(u32::from(index) * 53 + k as u32, 5) - 0.5;
        match perch.deck {
            Some(deck) => Vec3::new(perch.at.x, deck, perch.at.y + jitter * 5.),
            None => {
                let at = perch.at + Vec2::from_angle(jitter * 12.) * (0.4 + jitter.abs() * 2.2);
                Vec3::new(at.x, (self.ground)(at), at.y)
            }
        }
    }

    fn float(&self, k: usize, index: u8) -> Vec3 {
        let jitter = Vec2::from_angle(f32::from(index) * 2.4) * 1.6;
        let at = self.flock.floats[k] + jitter;
        Vec3::new(at.x, self.tide, at.y)
    }
}

/// One gull for `dt` seconds. Returns true if it went up in fright.
fn step<G: Fn(Vec2) -> f32>(gull: &mut Gull, air: &Air<G>, dt: f32) -> bool {
    gull.clock += dt;
    let flock = air.flock;
    let mut flushed = false;
    let ease = |rate: f32| 1. - (-dt * rate).exp();
    match gull.state {
        State::Stand | State::Float => {
            let standing = gull.state == State::Stand;
            let reach = if standing { FLUSH } else { FLUSH * 0.6 };
            let crowded = air.threats.iter().any(|t| t.distance(gull.at.xz()) < reach)
                || air.alarm.is_some_and(|a| a.distance(gull.at) < 4.5);
            if crowded {
                flushed = true;
                let until = gull.clock + 10. + 18. * gull.roll(1);
                gull.take_off(Goal::Soar(until));
            } else if gull.clock >= gull.until && !air.night {
                gull.until = gull.clock + 8. + 30. * gull.roll(2);
                let r = gull.roll(3);
                let restless = if air.boat.is_some() {
                    0.8
                } else if air.windy {
                    0.5
                } else {
                    0.3
                };
                if r < restless * 0.5 {
                    let dry = gull.roll(4) < 0.6;
                    let goal = gull.elsewhere(flock, dry);
                    gull.take_off(goal);
                } else if r < restless {
                    let until = gull.clock + 12. + 25. * gull.roll(5);
                    gull.take_off(Goal::Soar(until));
                } else if standing && r < 0.75 {
                    // A few steps along the sand, or a turn on the spot.
                    let step = Vec2::from_angle(gull.roll(6) * std::f32::consts::TAU)
                        * (0.3 + 1.2 * gull.roll(7));
                    gull.walk = Some(gull.at.xz() + step);
                }
            }
            if standing {
                if let Some(to) = gull.walk {
                    let delta = to - gull.at.xz();
                    let on_deck = (gull.at.y - (air.ground)(gull.at.xz())).abs() > 0.3;
                    if delta.length() < 0.06 || on_deck {
                        // On a rail there is nowhere to walk: just turn.
                        if on_deck {
                            gull.yaw = turn_toward(gull.yaw, delta.x.atan2(delta.y), dt * 2.);
                        }
                        if delta.length() < 0.06 || gull.clock > gull.until - 4. {
                            gull.walk = None;
                        }
                    } else {
                        let dir = delta.normalize();
                        gull.yaw = turn_toward(gull.yaw, dir.x.atan2(dir.y), dt * 5.);
                        let next = gull.at.xz() + dir * 0.45 * dt;
                        let h = (air.ground)(next);
                        if h > air.tide + 0.05 {
                            gull.at = Vec3::new(next.x, h, next.y);
                        } else {
                            gull.walk = None;
                        }
                    }
                }
                // The tide takes a bird's feet: it floats where it stood.
                if gull.at.y < air.tide - 0.02 && (air.ground)(gull.at.xz()) < air.tide {
                    gull.state = State::Float;
                }
            } else {
                gull.at.y = air.tide + 0.012 * (gull.clock * 1.9).sin();
                gull.yaw += 0.06 * dt * (gull.clock * 0.23).sin();
                // Left dry by the ebb, it stands.
                let floor = (air.ground)(gull.at.xz());
                if floor > air.tide - 0.04 {
                    gull.at.y = floor;
                    gull.state = State::Stand;
                }
            }
            gull.fold += (1. - gull.fold) * ease(5.);
            gull.beat += (0. - gull.beat) * ease(6.);
            gull.bank += (0. - gull.bank) * ease(8.);
            // A walking bird nods; a standing one now and then dips to peck.
            let peck = if standing && (gull.clock * 0.31 + f32::from(gull.index)).sin() > 0.93 {
                0.5
            } else {
                0.
            };
            let nod = if gull.walk.is_some() { 0.08 * (gull.clock * 9.).sin() } else { 0. };
            let rest = if standing { -0.28 } else { -0.1 };
            gull.pitch += (rest + peck + nod - gull.pitch) * ease(7.);
            gull.speed = 0.;
        }
        State::Fly(goal) => {
            // A boat under way draws the birds in the air down over its wake.
            let (soar_centre, room) = match air.boat {
                Some(boat) => (boat + Vec3::Y * 4.5, 7.),
                None => (flock.centre + Vec3::Y * flock.air.1, flock.air.0),
            };
            let (target, landing) = match goal {
                Goal::Perch(k) => (air.perch(k, gull.index), true),
                Goal::Float(k) => (air.float(k, gull.index), true),
                Goal::Soar(_) => {
                    // Chase a point a little further round the circle.
                    let lane = room * (0.55 + 0.6 * hash(u32::from(gull.index), 31));
                    let rel = (gull.at - soar_centre).xz();
                    let turn = if gull.index % 2 == 0 { 0.7 } else { -0.7 };
                    let ahead = Vec2::from_angle(rel.y.atan2(rel.x) + turn) * lane;
                    let swing = if air.boat.is_some() { 1.5 } else { flock.air.1 * 0.5 };
                    let lift = swing * (gull.clock * 0.13 + f32::from(gull.index)).sin();
                    (soar_centre + Vec3::new(ahead.x, lift, ahead.y), false)
                }
            };
            let delta = target - gull.at;
            let flat = delta.xz();
            let range = flat.length();
            let close = landing && range < 5.;
            let want = flat.x.atan2(flat.y);
            let rate = if close { 5. } else { 1.5 };
            let before = gull.yaw;
            gull.yaw = turn_toward(gull.yaw, want, dt * rate);
            let turned = (gull.yaw - before) / dt.max(1e-4);
            gull.bank += ((-turned * 0.45).clamp(-0.8, 0.8) - gull.bank) * ease(4.);
            let cruise = if close { (range * 1.4).clamp(1.2, CRUISE) } else { CRUISE };
            gull.speed += (cruise - gull.speed) * ease(1.6);
            // Come in above the mark and settle onto it.
            let aim_height = if landing && !close { target.y + (range * 0.3).min(6.) } else { target.y };
            let climb = ((aim_height - gull.at.y) * 1.3).clamp(-3.2, 3.);
            let facing = Vec3::new(gull.yaw.sin(), 0., gull.yaw.cos());
            gull.at += (facing * gull.speed + Vec3::Y * climb) * dt;
            // Never through a hillside.
            let floor = (air.ground)(gull.at.xz()).max(air.tide);
            if !close {
                gull.at.y = gull.at.y.max(floor + 1.2);
            }
            let working = climb > 0.6 || gull.speed < 6. || (gull.clock * 0.9).sin() > 0.55;
            gull.beat += (if working { 1. } else { 0. } - gull.beat) * ease(3.);
            gull.fold += (0. - gull.fold) * ease(7.);
            gull.pitch += ((-climb * 0.1).clamp(-0.4, 0.3) - if close { 0.35 } else { 0. } - gull.pitch)
                * ease(4.);
            match goal {
                // Nobody leaves a working boat for a perch.
                Goal::Soar(until) if (gull.clock >= until && air.boat.is_none()) || air.night => {
                    let dry = gull.roll(8) < 0.65;
                    let goal = gull.elsewhere(flock, dry);
                    gull.state = State::Fly(goal);
                }
                Goal::Perch(_) | Goal::Float(_) if range < 0.35 && delta.y.abs() < 0.8 => {
                    gull.at = target;
                    gull.state = if matches!(goal, Goal::Perch(_)) {
                        State::Stand
                    } else {
                        State::Float
                    };
                    gull.until = gull.clock + 6. + 30. * gull.roll(9);
                }
                _ => {}
            }
        }
    }
    flushed
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn animate(
    time: Res<Time>,
    feed: Res<Feed>,
    view: Res<crate::View>,
    flocks: Res<Flocks>,
    drawn: Option<Res<terrain::HillsideGround>>,
    camera: Query<&GlobalTransform, With<Camera3d>>,
    skiffs: Query<(Entity, &Transform), (With<crate::boat::Skiff>, Without<Gull>)>,
    mut wakes: Local<std::collections::HashMap<Entity, (Vec3, f32)>>,
    mut alarms: Local<Vec<Option<Vec3>>>,
    mut seen_minute: Local<u64>,
    mut gulls: Query<(&mut Gull, &Wings, &mut Transform, &mut Visibility)>,
    mut parts: Query<
        (&mut Transform, &mut Visibility),
        (Without<Gull>, Without<Puppet>, Without<crate::boat::Skiff>),
    >,
) {
    let f = &feed.view;
    let ground = |p: Vec2| {
        let (x, z) = (f64::from(p.x), f64::from(p.y));
        (match drawn.as_deref() {
            Some(drawn) => terrain::drawn_surface(&feed.ground, drawn, x, z),
            None => terrain::surface(&feed.ground, x, z),
        }) as f32
    };
    let eye = camera.iter().next().map(|t| t.translation());
    let jumped = f.minute.abs_diff(*seen_minute) > 20;
    *seen_minute = f.minute;
    let dt = super::seal::pace(&feed, time.delta_secs());
    let tide = water::surface_height(f.minute);
    let hour = f.minute % 1440 / 60;
    let night = !(6..20).contains(&hour) || f.weather.fog;
    let windy = f.weather.wind_kmh >= 28;
    alarms.resize(flocks.0.len(), None);
    // Which boats are making way: each one's speed, smoothed over a moment.
    let real = time.delta_secs().max(1e-3);
    let mut moving = Vec::new();
    wakes.retain(|boat, _| skiffs.contains(*boat));
    for (boat, at) in &skiffs {
        let (last, speed) = wakes.entry(boat).or_insert((at.translation, 0.));
        let now = at.translation.distance(*last) / real;
        // A jump is a new voyage or a skip, not a boat doing forty knots.
        *speed = if now > 30. { 0. } else { *speed + (now - *speed) * (real * 2.).min(1.) };
        *last = at.translation;
        if *speed > 0.6 && dt > 0. {
            moving.push(at.translation);
        }
    }
    let mut raised: Vec<Option<Vec3>> = vec![None; flocks.0.len()];
    let mut threats: Vec<Option<Vec<Vec2>>> = vec![None; flocks.0.len()];
    for (mut gull, wings, mut transform, mut visibility) in &mut gulls {
        let flock = &flocks.0[gull.flock];
        let about = match flock.site.map(|site| f.wildlife[site].1) {
            None => flock.birds,
            Some(Sighting::Visible(n)) => n * flock.per_group,
            Some(_) => 0,
        };
        let near = eye.is_none_or(|eye| eye.distance(flock.centre) < FAR);
        if gull.index >= about || !near {
            visibility.set_if_neq(Visibility::Hidden);
            gull.placed = false;
            continue;
        }
        visibility.set_if_neq(Visibility::Inherited);
        let near = threats[gull.flock].get_or_insert_with(|| {
            let mut all: Vec<Vec2> = f
                .poses
                .iter()
                .enumerate()
                .filter(|(_, pose)| Some(pose.room) == flock.room)
                .map(|(who, _)| crate::location(&feed, who).xz())
                .collect();
            all.extend(view.rover.standing_at().map(|p| p.xz()));
            all.retain(|p| p.distance(flock.centre.xz()) < 160.);
            all
        });
        let air = Air {
            flock,
            ground: &ground,
            tide,
            threats: near,
            alarm: alarms[gull.flock],
            night,
            windy,
            boat: flock
                .site
                .is_none()
                .then(|| {
                    moving
                        .iter()
                        .copied()
                        .filter(|boat| boat.distance(flock.centre) < 260.)
                        .min_by(|a, b| {
                            a.distance(flock.centre).total_cmp(&b.distance(flock.centre))
                        })
                })
                .flatten(),
        };
        if !gull.placed || jumped {
            gull.placed = true;
            gull.walk = None;
            gull.yaw = gull.roll(12) * std::f32::consts::TAU;
            gull.until = gull.clock + 25. * gull.roll(13);
            // Most of a colony is in the air; along the shore, the odd bird.
            let aloft = !night
                && if flock.site.is_some() { gull.index % 5 < 3 } else { gull.index % 5 == 4 };
            if aloft || (flock.perches.is_empty() && flock.floats.is_empty()) {
                let lane = Vec2::from_angle(gull.yaw) * flock.air.0 * 0.8;
                gull.at = flock.centre + Vec3::new(lane.x, flock.air.1, lane.y);
                gull.state = State::Fly(Goal::Soar(gull.clock + 20. + 40. * gull.roll(14)));
                gull.speed = CRUISE;
                gull.fold = 0.;
            } else {
                let dry = gull.roll(15) < 0.62;
                match gull.elsewhere(flock, dry) {
                    Goal::Perch(k) => {
                        gull.at = air.perch(k, gull.index);
                        gull.state = State::Stand;
                    }
                    Goal::Float(k) => {
                        gull.at = air.float(k, gull.index);
                        gull.state = State::Float;
                    }
                    Goal::Soar(_) => {}
                }
                gull.fold = 1.;
            }
        }
        if step(&mut gull, &air, dt) {
            raised[gull.flock] = Some(gull.at);
        }

        let standing = gull.state == State::Stand;
        let lift = if standing { 0.165 } else if gull.state == State::Float { 0.035 } else { 0. };
        transform.translation = gull.at + Vec3::Y * lift * SIZE;
        transform.scale = Vec3::splat(SIZE);
        transform.rotation = Quat::from_rotation_y(gull.yaw)
            * Quat::from_rotation_x(gull.pitch)
            * Quat::from_rotation_z(gull.bank);
        if let Ok((_, mut legs)) = parts.get_mut(wings.legs) {
            legs.set_if_neq(if standing { Visibility::Inherited } else { Visibility::Hidden });
        }
        let (inner, outer) = wing_turns(gull.fold, gull.beat, gull.clock);
        for k in 0..2 {
            if let Ok((mut t, _)) = parts.get_mut(wings.inner[k]) {
                t.rotation = inner[k].0;
                t.scale = inner[k].1;
            }
            if let Ok((mut t, _)) = parts.get_mut(wings.outer[k]) {
                t.rotation = outer[k];
            }
        }
    }
    *alarms = raised;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flock() -> Flock {
        Flock {
            site: None,
            room: None,
            centre: Vec3::new(0., 0., 0.),
            perches: (0..6)
                .map(|k| Perch {
                    at: Vec2::new(k as f32 * 3. - 8., -6.),
                    deck: None,
                })
                .collect(),
            floats: (0..4).map(|k| Vec2::new(k as f32 * 4. - 6., 12.)).collect(),
            air: (15., 8.),
            birds: 6,
            per_group: 0,
        }
    }

    /// Sand rising away from the sea at +Z.
    fn sand(p: Vec2) -> f32 {
        (-p.y * 0.2).max(-3.)
    }

    fn gull(air: &Air<fn(Vec2) -> f32>) -> Gull {
        Gull {
            flock: 0,
            index: 1,
            state: State::Stand,
            until: 1e9,
            at: air.perch(2, 1),
            yaw: 0.,
            bank: 0.,
            pitch: 0.,
            speed: 0.,
            fold: 1.,
            beat: 0.,
            walk: None,
            clock: 0.,
            choices: 0,
            placed: true,
        }
    }

    #[test]
    fn a_gull_goes_up_when_crowded_circles_and_comes_down_somewhere_it_can_sit() {
        let flock = flock();
        let ground: fn(Vec2) -> f32 = sand;
        let quiet = Air {
            flock: &flock,
            ground: &ground,
            tide: 0.,
            threats: &[],
            alarm: None,
            night: false,
            windy: false,
            boat: None,
        };
        let mut gull = gull(&quiet);
        let home = gull.at;
        // Left alone it stays down.
        for _ in 0..200 {
            assert!(!step(&mut gull, &quiet, 0.05));
        }
        assert_eq!(gull.state, State::Stand);
        assert!(gull.fold > 0.95);
        // Someone walks up to it.
        let walker = [home.xz() + Vec2::X];
        let crowded = Air {
            threats: &walker,
            ..quiet
        };
        assert!(step(&mut gull, &crowded, 0.05));
        assert!(matches!(gull.state, State::Fly(Goal::Soar(_))));
        let mut highest = 0f32;
        let mut landed = false;
        for _ in 0..(120 * 20) {
            step(&mut gull, &quiet, 0.05);
            highest = highest.max(gull.at.y - sand(gull.at.xz()).max(0.));
            // In the air it never goes through the ground or far from home.
            if matches!(gull.state, State::Fly(_)) {
                assert!(gull.at.y >= sand(gull.at.xz()).max(0.) - 0.05, "{:?}", gull.at);
                assert!(gull.at.distance(flock.centre) < 80., "{:?}", gull.at);
            } else {
                landed = true;
                break;
            }
        }
        assert!(highest > 3., "climbed {highest}");
        assert!(landed, "still {:?} at {:?}", gull.state, gull.at);
        match gull.state {
            State::Stand => assert!((gull.at.y - sand(gull.at.xz())).abs() < 0.01),
            State::Float => assert!(sand(gull.at.xz()) < 0.),
            State::Fly(_) => unreachable!(),
        }
    }

    #[test]
    fn one_bird_going_up_takes_its_neighbours_with_it() {
        let flock = flock();
        let ground: fn(Vec2) -> f32 = sand;
        let quiet = Air {
            flock: &flock,
            ground: &ground,
            tide: 0.,
            threats: &[],
            alarm: None,
            night: false,
            windy: false,
            boat: None,
        };
        let mut gull = gull(&quiet);
        let alarmed = Air {
            alarm: Some(gull.at + Vec3::X * 2.),
            ..quiet
        };
        assert!(step(&mut gull, &alarmed, 0.05));
        // One too far along the sand to care.
        let mut far = self::gull(&quiet);
        let distant = Air {
            alarm: Some(far.at + Vec3::X * 9.),
            ..quiet
        };
        assert!(!step(&mut far, &distant, 0.05));
    }

    #[test]
    fn birds_in_the_air_follow_a_boat_under_way_and_leave_it_when_it_stops() {
        let flock = flock();
        let ground: fn(Vec2) -> f32 = sand;
        let quiet = Air {
            flock: &flock,
            ground: &ground,
            tide: 0.,
            threats: &[],
            alarm: None,
            night: false,
            windy: false,
            boat: None,
        };
        let mut gull = gull(&quiet);
        gull.take_off(Goal::Soar(5.));
        let mut boat = Vec3::new(0., 0., 40.);
        let mut nearest = f32::MAX;
        for tick in 0..(60 * 20) {
            boat.x += 2.5 * 0.05;
            let with_boat = Air {
                boat: Some(boat),
                ..quiet
            };
            step(&mut gull, &with_boat, 0.05);
            // Long past its own time to land, it is still with the boat.
            assert!(matches!(gull.state, State::Fly(Goal::Soar(_))));
            if tick > 400 {
                nearest = nearest.min(gull.at.xz().distance(boat.xz()));
                assert!(gull.at.xz().distance(boat.xz()) < 30., "{:?} {boat:?}", gull.at);
            }
        }
        assert!(nearest < 12., "never closer than {nearest}");
        // The boat ties up: the bird goes and sits somewhere.
        let mut down = false;
        for _ in 0..(90 * 20) {
            step(&mut gull, &quiet, 0.05);
            down |= !matches!(gull.state, State::Fly(_));
        }
        assert!(down);
    }

    #[test]
    fn nobody_sets_out_at_night() {
        let flock = flock();
        let ground: fn(Vec2) -> f32 = sand;
        let dark = Air {
            flock: &flock,
            ground: &ground,
            tide: 0.,
            threats: &[],
            alarm: None,
            night: true,
            windy: true,
            boat: None,
        };
        let mut gull = gull(&dark);
        gull.until = 0.;
        for _ in 0..2000 {
            step(&mut gull, &dark, 0.05);
            assert_eq!(gull.state, State::Stand);
        }
    }
}
