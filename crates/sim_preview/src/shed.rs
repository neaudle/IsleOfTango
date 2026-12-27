//! Yard sheds as things that can be broken and mended.
//!
//! `plot` plans a shed and `scene` builds it as four boarded walls. This
//! knows where each one stands, so the delivery bot can run into a wall,
//! go through it at speed, and drive in and out of the gap afterwards. A
//! gap is drawn as what is left of the wall round it, with the splintered
//! ends of the boards, the shed's dim inside, and the boards that flew
//! lying where they came to rest. A mend is drawn board by board, each as
//! it was held when it was nailed (`sim_core::bot_shed`), and a mend made
//! without the bot is a sheet of old roofing under two battens.
use crate::bridge::*;
use crate::cladding::CladMaterial;
use bevy::prelude::*;
use sim_core::{BOARD, HOLE_HIGH, HOLE_WIDE, Hole, Mend};
use std::collections::HashMap;
use std::sync::RwLock;
use std::time::Instant;

pub const ACROSS: f32 = 4.8;
pub const DEEP: f32 = 3.6;
pub const LOW: f32 = 2.3;
const THICK: f32 = 0.1;
/// The gap, metres.
pub const GAP: f32 = HOLE_WIDE as f32 / 100.;
pub const HIGH: f32 = HOLE_HIGH as f32 / 100.;
/// A patching board, metres.
pub const PLANK: Vec3 = Vec3::new(2.15, BOARD as f32 / 100., 0.035);
const FRESH_WOOD: u32 = 0xd8bd88;
const OLD_WOOD: u32 = 0x8d8a80;
const RUST: u32 = 0x8a5638;

#[derive(Clone, Copy, Debug)]
pub struct Shed {
    pub room: usize,
    /// The middle of its floor, on the ground.
    pub at: Vec3,
    pub turn: Quat,
}

/// One standing wall of a shed, as `scene` built it.
#[derive(Component, Clone, Copy)]
pub struct Wall {
    pub room: usize,
    pub wall: u8,
}

static SHEDS: RwLock<Vec<Shed>> = RwLock::new(Vec::new());
/// Walls gone through this moment, until the island has heard: the home,
/// the wall and centimetres along it.
static FRESH: RwLock<Vec<(usize, u8, i16, Instant)>> = RwLock::new(Vec::new());
/// Boards sent flying, to be picked up by `draw`.
static BURSTS: RwLock<Vec<Burst>> = RwLock::new(Vec::new());
/// What the bot's arm is doing at a mend.
static BENCH: RwLock<Bench> = RwLock::new(Bench { held: None, hammering: None, blow: None, taken: 0 });

/// The mend as the bot's arm has it this frame (`rover::mend`).
#[derive(Clone, Copy)]
pub struct Bench {
    /// The board in the claw.
    pub held: Option<(Vec3, Quat)>,
    /// The home whose owner is swinging the hammer.
    pub hammering: Option<usize>,
    /// The last blow, to jolt the board.
    pub blow: Option<Instant>,
    /// Boards off the stack that the island has not counted yet.
    pub taken: usize,
}

struct Burst {
    room: usize,
    wall: u8,
    at: Vec3,
    way: Vec3,
    speed: f32,
}

pub fn record(shed: Shed) {
    let mut all = SHEDS.write().unwrap();
    all.retain(|s| s.room != shed.room);
    all.push(shed);
}

pub fn of(room: usize) -> Option<Shed> {
    SHEDS.read().unwrap().iter().copied().find(|s| s.room == room)
}

/// How far an eye can stand off from `from` along `dir`, up to `want`,
/// before a shed's walls come between: outside one, short of where the
/// line goes in; inside one, short of where it comes out.
pub fn room_along(from: Vec3, dir: Vec3, want: f32) -> f32 {
    let mut free = want;
    for shed in SHEDS.read().unwrap().iter() {
        if shed.at.distance_squared(from) > (want + 4.) * (want + 4.) || (shed.at.y - from.y).abs() > 3. {
            continue;
        }
        let back = shed.turn.inverse();
        let (p, d) = ((back * (from - shed.at)).xz(), (back * dir).xz());
        let half = Vec2::new(ACROSS / 2., DEEP / 2.);
        // Where the line crosses the slab between each pair of walls.
        let (mut enter, mut exit) = (f32::MIN, f32::MAX);
        for k in 0..2 {
            if d[k].abs() < 1e-5 {
                if p[k].abs() > half[k] {
                    enter = f32::MAX;
                }
                continue;
            }
            let (a, b) = ((-half[k] - p[k]) / d[k], (half[k] - p[k]) / d[k]);
            enter = enter.max(a.min(b));
            exit = exit.min(a.max(b));
        }
        if enter > exit || exit < 0. {
            continue;
        }
        free = free.min(if enter <= 0. { exit - 0.35 } else { enter - 0.25 });
    }
    free
}

/// Gaps this session has made that the island has not shown yet.
pub fn fresh() -> Vec<(usize, u8, i16)> {
    FRESH.read().unwrap().iter().map(|f| (f.0, f.1, f.2)).collect()
}

pub fn all() -> Vec<Shed> {
    SHEDS.read().unwrap().clone()
}

pub fn set_bench(bench: Bench) {
    *BENCH.write().unwrap() = bench;
}

pub fn bench() -> Bench {
    *BENCH.read().unwrap()
}

/// Whether the owner at this home is nailing a board this moment.
pub fn hammering(room: usize) -> bool {
    BENCH.read().unwrap().hammering == Some(room)
}

/// A wall in the shed's own frame: its middle at the foot, the way along
/// it, the way out of the shed through it, and its length.
fn wall_local(wall: u8) -> (Vec3, Vec3, Vec3, f32) {
    let inset = THICK / 2.;
    match wall {
        0 => (Vec3::new(0., 0., DEEP / 2. - inset), Vec3::X, Vec3::Z, ACROSS),
        1 => (Vec3::new(0., 0., -DEEP / 2. + inset), Vec3::X, Vec3::NEG_Z, ACROSS),
        2 => (Vec3::new(-ACROSS / 2. + inset, 0., 0.), Vec3::Z, Vec3::NEG_X, DEEP),
        _ => (Vec3::new(ACROSS / 2. - inset, 0., 0.), Vec3::Z, Vec3::X, DEEP),
    }
}

/// The whole wall as one box, for `scene`: its middle and its size in the
/// shed's frame.
pub fn wall_box(wall: u8) -> (Vec3, Vec3) {
    let (mid, along, _, len) = wall_local(wall);
    // The end walls stand between the long ones.
    let len = if along == Vec3::Z { len - 2. * THICK } else { len };
    (mid + Vec3::Y * (LOW / 2.), piece_size(along, len, LOW, THICK))
}

fn piece_size(along: Vec3, len: f32, high: f32, thick: f32) -> Vec3 {
    if along == Vec3::X { Vec3::new(len, high, thick) } else { Vec3::new(thick, high, len) }
}

impl Shed {
    /// A wall in the world: the middle of its foot, the way along it, the
    /// way out through it, and its length.
    pub fn wall(&self, wall: u8) -> (Vec3, Vec3, Vec3, f32) {
        let (mid, along, out, len) = wall_local(wall);
        (self.at + self.turn * mid, self.turn * along, self.turn * out, len)
    }

    /// Where on a wall a gap may be, metres from its middle. The front
    /// wall has the door and the window in it and does not break; an end
    /// wall breaks toward the back, clear of what is kept by the door.
    pub fn gap_range(wall: u8) -> Option<(f32, f32)> {
        match wall {
            0 => None,
            1 => Some((-(ACROSS - GAP) / 2. + 0.05, (ACROSS - GAP) / 2. - 0.05)),
            _ => Some((-(DEEP - GAP) / 2. + 0.15, 0.25)),
        }
    }
}

/// The open gaps and the mends, the island's and this moment's.
fn holes(feed: &Feed) -> Vec<Hole> {
    let mut all = feed.view.rover_holes.clone();
    let mut fresh = FRESH.write().unwrap();
    fresh.retain(|f| {
        // Held until the island shows it, however long a paused island takes.
        f.3.elapsed().as_secs_f32() < 900. && !all.iter().any(|h| h.home == f.0 && h.wall == f.1 && h.open())
    });
    for &(home, wall, along, _) in fresh.iter() {
        all.retain(|h| !(h.home == home && h.wall == wall));
        all.push(Hole {
            id: 0,
            home,
            wall,
            along,
            at: 0,
            root: 0,
            saw: None,
            owner: None,
            found: None,
            blame: None,
            mend: Mend::Open,
            since: 0,
            owed: 0,
            again: 0,
            planks: Vec::new(),
        });
    }
    all
}

/// What a wheel or a claw ran into.
#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub room: usize,
    pub wall: u8,
    /// Metres along the wall from its middle.
    pub along: f32,
    /// The way out of the shed through this wall.
    pub out: Vec3,
    /// Where a gap would open if this went through, if one can.
    pub gap: Option<f32>,
}

/// The shed wall within `radius` of `p`, if any. A gap lets through
/// whatever is narrower than it; `shut` treats every gap as wall, for a
/// board held across one.
pub fn hit(feed: &Feed, p: Vec3, radius: f32, shut: bool) -> Option<Hit> {
    let sheds = SHEDS.read().unwrap();
    let near: Vec<Shed> = sheds.iter().copied().filter(|s| s.at.distance_squared(p) < 25.).collect();
    drop(sheds);
    if near.is_empty() {
        return None;
    }
    let gaps = holes(feed);
    let mut best: Option<(f32, Hit)> = None;
    for shed in near {
        if p.y > shed.at.y + LOW + 0.2 || p.y < shed.at.y - 1. {
            continue;
        }
        for wall in 0..4u8 {
            let (mid, along, out, len) = shed.wall(wall);
            let rel = p - mid;
            let (s, d) = (rel.dot(along), rel.dot(out));
            if d.abs() >= THICK / 2. + radius || s.abs() >= len / 2. + radius {
                continue;
            }
            let gap = gaps.iter().find(|h| h.home == shed.room && h.wall == wall && h.open());
            if let Some(h) = gap.filter(|_| !shut) {
                let a = f32::from(h.along) / 100.;
                if (s - a).abs() < GAP / 2. - radius * 0.6 && p.y < shed.at.y + HIGH {
                    continue;
                }
            }
            let breakable = Shed::gap_range(wall)
                .filter(|_| gap.is_none())
                .map(|(lo, hi)| s.clamp(lo, hi))
                .filter(|a| (s - a).abs() < 0.35);
            let hit = Hit { room: shed.room, wall, along: s, out, gap: breakable };
            if best.as_ref().is_none_or(|(near, _)| d.abs() < *near) {
                best = Some((d.abs(), hit));
            }
        }
    }
    best.map(|(_, hit)| hit)
}

/// The bot went through: open the gap now, and send the boards flying the
/// way it was going.
pub fn burst(hit: &Hit, gap: f32, at: Vec3, way: Vec3, speed: f32) -> i16 {
    let along = (gap * 100.).round() as i16;
    FRESH.write().unwrap().push((hit.room, hit.wall, along, Instant::now()));
    BURSTS.write().unwrap().push(Burst { room: hit.room, wall: hit.wall, at, way, speed });
    along
}

/// The gap on this wall in the world: the middle of its foot.
pub fn gap_at(shed: &Shed, h: &Hole) -> (Vec3, Vec3, Vec3) {
    let (mid, along, out, _) = shed.wall(h.wall);
    (mid + along * (f32::from(h.along) / 100.), along, out)
}

/// Where the owner stands to nail, and which way they face.
pub fn mender_spot(feed: &Feed, room: usize) -> Option<(Vec3, Vec3)> {
    let shed = of(room)?;
    let h = feed.view.rover_holes.iter().find(|h| h.home == room && h.mend == Mend::Agreed)?;
    let (foot, along, out) = gap_at(&shed, h);
    let mut at = foot + along * (GAP / 2. + 0.45) + out * 0.7;
    at.y = crate::roadbed::ground(feed, f64::from(at.x), f64::from(at.z));
    let face = (foot + along * (GAP / 2. - 0.2) - at).with_y(0.).normalize_or_zero();
    Some((at, face))
}

/// Where the boards for a mend lie: the middle of the stack on the
/// ground, and the way the boards run.
pub fn stack_at(feed: &Feed, shed: &Shed, h: &Hole) -> (Vec3, Vec3) {
    let (foot, along, out) = gap_at(shed, h);
    // Clear of where the bot stands, on the far side from the owner.
    let mut at = foot - along * (GAP / 2. + 0.55) + out * 1.0;
    at.y = crate::roadbed::ground(feed, f64::from(at.x), f64::from(at.z));
    (at, out)
}

/// A board on its way from the wall.
struct Chip {
    home: usize,
    wall: u8,
    entity: Entity,
    at: Vec3,
    vel: Vec3,
    turn: Quat,
    spin: Vec3,
    half: f32,
    rest: bool,
}

#[derive(Default, Resource)]
pub struct Sheds {
    shown: HashMap<(usize, u8), (u64, Vec<Entity>)>,
    chips: Vec<Chip>,
    stack: Vec<Entity>,
    held: Option<Entity>,
    wood: Option<(Handle<Mesh>, Handle<StandardMaterial>, Handle<StandardMaterial>, Handle<StandardMaterial>, Handle<StandardMaterial>)>,
}

fn signature(h: &Hole) -> u64 {
    let mut sig = u64::from(h.along as u16) | (u64::from(h.id) << 16);
    sig = sig.wrapping_mul(31).wrapping_add(match h.mend {
        Mend::Patched { helped } => 2 + u64::from(helped),
        _ => 1,
    });
    for p in &h.planks {
        sig = sig
            .wrapping_mul(1_000_003)
            .wrapping_add(u64::from(p.along as u16) ^ (u64::from(p.up as u16) << 16) ^ (u64::from(p.tilt as u8) << 32));
    }
    sig
}

fn noise(seed: u32, k: u32) -> f32 {
    let mut x = seed.wrapping_mul(0x9e37_79b9) ^ k.wrapping_mul(0x85eb_ca6b);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2c1b_3c6d);
    x ^= x >> 12;
    (x & 0xffff) as f32 / 65535.
}

/// Keep broken and mended walls drawn as they are, and fly the boards.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn draw(
    mut commands: Commands,
    feed: Res<Feed>,
    time: Res<Time<Real>>,
    mut sheds: ResMut<Sheds>,
    mut walls: Query<(&Wall, &Mesh3d, &MeshMaterial3d<CladMaterial>, &mut Visibility)>,
    clads: Res<Assets<CladMaterial>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut moved: Query<&mut Transform>,
) {
    let all = holes(&feed);
    let bursts = std::mem::take(&mut *BURSTS.write().unwrap());
    if all.is_empty() && sheds.shown.is_empty() && bursts.is_empty() {
        return;
    }
    let state = &mut *sheds;
    // Gaps and mends, rebuilt only when one changes.
    let mut live = Vec::new();
    for h in &all {
        let key = (h.home, h.wall);
        live.push(key);
        // Another wall of the same shed going changes what lines this one.
        let others = all.iter().filter(|o| o.home == h.home).count() as u64;
        let sig = signature(h) ^ (others << 56);
        if state.shown.get(&key).is_some_and(|(old, _)| *old == sig) {
            continue;
        }
        let Some(shed) = of(h.home) else { continue };
        let Some((_, mesh, clad, mut whole)) = walls.iter_mut().find(|(w, ..)| w.room == h.home && w.wall == h.wall)
        else {
            continue;
        };
        *whole = Visibility::Hidden;
        let (cube, clad) = (mesh.0.clone(), clad.0.clone());
        let paint = clads.get(&clad).map_or(Color::srgb(0.5, 0.5, 0.5), |m| m.base.base_color);
        let wood = state.wood.get_or_insert_with(|| {
            let flat = |c: u32| StandardMaterial {
                base_color: crate::scene::color(c),
                perceptual_roughness: 0.9,
                ..default()
            };
            (
                cube.clone(),
                mats.add(flat(FRESH_WOOD)),
                mats.add(flat(OLD_WOOD)),
                mats.add(flat(RUST)),
                mats.add(flat(0x2b2620)),
            )
        });
        let (fresh, old, rust, dark) = (wood.1.clone(), wood.2.clone(), wood.3.clone(), wood.4.clone());
        if let Some((_, parts)) = state.shown.remove(&key) {
            for e in parts {
                commands.entity(e).despawn();
            }
        }
        let mut parts = Vec::new();
        let (mid_l, along_l, out_l, len) = wall_local(h.wall);
        let len = if along_l == Vec3::Z { len - 2. * THICK } else { len };
        let a = f32::from(h.along) / 100.;
        let place = |local: Vec3| shed.at + shed.turn * local;
        let mut boarded = |parts: &mut Vec<Entity>, from: f32, to: f32, low: f32, high: f32| {
            if to - from < 0.02 {
                return;
            }
            let centre = mid_l + along_l * ((from + to) / 2.) + Vec3::Y * ((low + high) / 2.);
            parts.push(
                commands
                    .spawn((
                        Mesh3d(cube.clone()),
                        MeshMaterial3d(clad.clone()),
                        Transform {
                            translation: place(centre),
                            rotation: shed.turn,
                            scale: piece_size(along_l, to - from, high - low, THICK),
                        },
                    ))
                    .id(),
            );
        };
        boarded(&mut parts, -len / 2., a - GAP / 2., 0., LOW);
        boarded(&mut parts, a + GAP / 2., len / 2., 0., LOW);
        boarded(&mut parts, a - GAP / 2., a + GAP / 2., HIGH, LOW);
        // The broken ends: boards snapped off short, hanging from above
        // and standing up from the sill.
        let seed = (h.home as u32) * 7 + u32::from(h.wall);
        let stubs = 9;
        for k in 0..stubs {
            let s = a - GAP / 2. + GAP * (k as f32 + 0.5) / stubs as f32;
            let wide = GAP / stubs as f32 * 0.92;
            let hang = 0.04 + 0.28 * noise(seed, k).powi(2);
            let stand = 0.03 + 0.2 * noise(seed, k + 40).powi(2);
            let lean = (noise(seed, k + 80) - 0.5) * 0.5;
            for (y, tall, tip) in [(HIGH - hang / 2., hang, -lean), (stand / 2., stand, lean)] {
                let centre = mid_l + along_l * s + Vec3::Y * y + out_l * (tip * tall * 0.4);
                parts.push(
                    commands
                        .spawn((
                            Mesh3d(cube.clone()),
                            // Split wood, pale where the paint never was.
                            MeshMaterial3d(fresh.clone()),
                            Transform {
                                translation: place(centre),
                                rotation: shed.turn * Quat::from_axis_angle(along_l, tip),
                                scale: piece_size(along_l, wide, tall, THICK * 0.8),
                            },
                        ))
                        .id(),
                );
            }
        }
        // Inside: a trodden floor and what is kept by the door.
        let mut thing = |parts: &mut Vec<Entity>, mat: &Handle<StandardMaterial>, at: Vec3, size: Vec3, yaw: f32| {
            parts.push(
                commands
                    .spawn((
                        Mesh3d(cube.clone()),
                        MeshMaterial3d(mat.clone()),
                        Transform {
                            translation: place(at),
                            rotation: shed.turn * Quat::from_rotation_y(yaw),
                            scale: size,
                        },
                    ))
                    .id(),
            );
        };
        thing(&mut parts, &dark, Vec3::new(0., 0.03, 0.), Vec3::new(ACROSS - 0.25, 0.05, DEEP - 0.25), 0.);
        // Bare boards inside, dim under the roof.
        thing(&mut parts, &dark, Vec3::new(0., LOW - 0.03, 0.), Vec3::new(ACROSS - 0.22, 0.04, DEEP - 0.22), 0.);
        for other in 0..4u8 {
            if all.iter().any(|o| o.home == h.home && o.wall == other) {
                continue;
            }
            let (mid, along, out, len) = wall_local(other);
            let centre = mid - out * (THICK / 2. + 0.012) + Vec3::Y * (LOW / 2.);
            thing(&mut parts, &dark, centre, piece_size(along, len - 0.24, LOW - 0.02, 0.02), 0.);
        }
        thing(&mut parts, &old, Vec3::new(1.85, 0.3, 1.2), Vec3::new(0.7, 0.6, 0.6), 0.1);
        thing(&mut parts, &old, Vec3::new(1.9, 0.82, 1.22), Vec3::new(0.55, 0.42, 0.5), -0.2);
        thing(&mut parts, &rust, Vec3::new(-1.95, 0.45, 1.3), Vec3::new(0.5, 0.9, 0.5), 0.5);
        thing(&mut parts, &fresh, Vec3::new(0.9, 1.0, 1.55), Vec3::new(0.08, 2.0, 0.12), 0.);
        // The mend.
        let face = mid_l + along_l * a + out_l * (THICK / 2. + 0.02);
        match h.mend {
            Mend::Patched { helped: false } => {
                thing(&mut parts, &rust, face + Vec3::Y * (HIGH / 2. + 0.04), piece_size(along_l, GAP + 0.25, HIGH + 0.12, 0.03), 0.);
                for (y, tilt) in [(0.38, -0.07f32), (1.02, 0.1)] {
                    parts.push(
                        commands
                            .spawn((
                                Mesh3d(cube.clone()),
                                MeshMaterial3d(old.clone()),
                                Transform {
                                    translation: place(face + out_l * 0.035 + Vec3::Y * y),
                                    rotation: shed.turn * Quat::from_axis_angle(out_l, tilt),
                                    scale: piece_size(along_l, GAP + 0.5, 0.16, 0.035),
                                },
                            ))
                            .id(),
                    );
                }
            }
            _ => {
                for (k, p) in h.planks.iter().enumerate() {
                    let centre = face
                        + along_l * (f32::from(p.along) / 100.)
                        + Vec3::Y * (f32::from(p.up) / 100.)
                        + out_l * (0.012 * k as f32);
                    parts.push(
                        commands
                            .spawn((
                                Mesh3d(cube.clone()),
                                MeshMaterial3d(fresh.clone()),
                                Transform {
                                    translation: place(centre),
                                    rotation: shed.turn * Quat::from_axis_angle(out_l, f32::from(p.tilt).to_radians()),
                                    scale: piece_size(along_l, PLANK.x, PLANK.y, PLANK.z),
                                },
                            ))
                            .id(),
                    );
                }
            }
        }
        state.shown.insert(key, (sig, parts));
        let _ = paint;
    }
    // Boards knocked out of a wall.
    for b in bursts {
        let Some((_, mesh, clad, _)) = walls.iter().find(|(w, ..)| w.room == b.room && w.wall == b.wall) else {
            continue;
        };
        let paint = clads.get(&clad.0).map_or(Color::srgb(0.5, 0.5, 0.5), |m| m.base.base_color);
        let mat = mats.add(StandardMaterial { base_color: paint, perceptual_roughness: 0.9, ..default() });
        let side = Vec3::new(b.way.z, 0., -b.way.x);
        let seed = (time.elapsed_secs() * 1000.) as u32 ^ (b.room as u32) << 8;
        for k in 0..11u32 {
            let r = |n: u32| noise(seed, k * 9 + n);
            let long = 0.5 + 0.9 * r(0);
            let at = b.at + side * ((r(1) - 0.5) * GAP * 0.9) + Vec3::Y * (0.15 + 1.0 * r(2));
            // Most go on ahead of the bot; a few come back over it.
            let vel = b.way * (b.speed * (1.25 * r(3) - 0.4)) + side * ((r(4) - 0.5) * 5.) + Vec3::Y * (1.5 + 4.5 * r(5));
            let turn = Quat::from_euler(EulerRot::YXZ, r(6) * 6.28, r(7) * 6.28, r(8) * 6.28);
            let entity = commands
                .spawn((
                    Mesh3d(mesh.0.clone()),
                    MeshMaterial3d(mat.clone()),
                    Transform { translation: at, rotation: turn, scale: Vec3::new(long, 0.035, 0.19) },
                ))
                .id();
            state.chips.push(Chip {
                home: b.room,
                wall: b.wall,
                entity,
                at,
                vel,
                turn,
                spin: Vec3::new(r(6) - 0.5, r(7) - 0.5, r(8) - 0.5) * 16.,
                half: long / 2.,
                rest: false,
            });
        }
    }
    let dt = time.delta_secs().min(0.05);
    state.chips.retain_mut(|c| {
        // Tidied away once the wall is shut.
        let open = all.iter().any(|h| h.home == c.home && h.wall == c.wall && h.open());
        if !open {
            commands.entity(c.entity).despawn();
            return false;
        }
        if c.rest {
            return true;
        }
        c.vel.y -= 9.81 * dt;
        c.at += c.vel * dt;
        c.turn = (Quat::from_scaled_axis(c.spin * dt) * c.turn).normalize();
        let floor = crate::roadbed::ground(&feed, f64::from(c.at.x), f64::from(c.at.z)) + 0.03;
        if c.at.y < floor {
            c.at.y = floor;
            if c.vel.y < -1.2 {
                c.vel = Vec3::new(c.vel.x * 0.55, -c.vel.y * 0.28, c.vel.z * 0.55);
                c.spin *= 0.5;
            } else {
                c.vel = Vec3::new(c.vel.x * (1. - 6. * dt).max(0.), 0., c.vel.z * (1. - 6. * dt).max(0.));
                // Flat on the ground, whichever way it was turning.
                let lie = Quat::from_rotation_y(c.turn.to_euler(EulerRot::YXZ).0);
                c.turn = c.turn.slerp(lie, (10. * dt).min(1.));
                c.spin *= (1. - 8. * dt).max(0.);
                if c.vel.length() < 0.15 {
                    c.turn = lie;
                    c.rest = true;
                }
            }
        }
        let _ = c.half;
        if let Ok(mut t) = moved.get_mut(c.entity) {
            t.translation = c.at;
            t.rotation = c.turn;
        }
        true
    });
    // The boards for a mend, by the gap, and the one in the claw.
    let bench = bench();
    let waiting = all.iter().find(|h| {
        h.mend == Mend::Agreed
            && h.owner.is_some_and(|o| feed.view.poses.get(o).is_some_and(|p| p.yard == Some(sim_core::Doorstep::Patch)))
    });
    let want = waiting.map_or(0, |h| sim_core::BOARDS.saturating_sub(h.planks.len() + bench.taken));
    if let Some(wood) = state.wood.clone() {
        while state.stack.len() > want {
            commands.entity(state.stack.pop().unwrap()).despawn();
        }
        if let Some((h, shed)) = waiting.and_then(|h| of(h.home).map(|s| (h, s))) {
            let (at, along) = stack_at(&feed, &shed, h);
            let turn = Quat::from_rotation_arc(Vec3::X, along);
            for k in 0..want {
                let lie = Transform {
                    translation: at + Vec3::Y * (0.03 + 0.04 * k as f32),
                    rotation: turn * Quat::from_rotation_y((noise(h.id, k as u32) - 0.5) * 0.12),
                    scale: Vec3::new(PLANK.x, PLANK.z, PLANK.y),
                };
                match state.stack.get(k) {
                    Some(&e) => {
                        if let Ok(mut t) = moved.get_mut(e) {
                            *t = lie;
                        }
                    }
                    None => {
                        let e = commands.spawn((Mesh3d(wood.0.clone()), MeshMaterial3d(wood.1.clone()), lie)).id();
                        state.stack.push(e);
                    }
                }
            }
        }
        match (bench.held, state.held) {
            (Some((at, turn)), held) => {
                // A blow drives it against the wall and it springs back.
                let jolt = bench.blow.map_or(0., |t| {
                    let age = t.elapsed().as_secs_f32();
                    (1. - age / 0.16).max(0.) * 0.03
                });
                let pose = Transform {
                    translation: at - turn * Vec3::Z * jolt,
                    rotation: turn,
                    scale: PLANK,
                };
                match held {
                    Some(e) => {
                        if let Ok(mut t) = moved.get_mut(e) {
                            *t = pose;
                        }
                    }
                    None => {
                        state.held = Some(commands.spawn((Mesh3d(wood.0.clone()), MeshMaterial3d(wood.1.clone()), pose)).id());
                    }
                }
            }
            (None, Some(e)) => {
                commands.entity(e).despawn();
                state.held = None;
            }
            _ => {}
        }
    }
    let _ = live;
}
