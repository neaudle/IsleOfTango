//! A blanket out of doors, as it is seen.
//!
//! The island says where a blanket is down, which way the wind lay when it
//! was spread, what is on each corner, who is sitting where, and each time
//! a corner went: the second of the gust, who saw to it and how
//! (`sim_core::picnic`). This lays the cloth square to that wind on the
//! ground of the place, folds each corner back over the blanket at the
//! second the island gives and lays it flat again when somebody's weight
//! or a stone is on it, sits people on the corners they hold, walks out
//! and back whoever went for a stone, and runs the cloth down the wind
//! when it got clean away.
//!
//! Stones left in a square by a blanket gone home are drawn where it lay.
//!
//! Nothing here decides anything.
use crate::bridge::*;
use crate::camp::Posture;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use sim_core::picnic::{Fix, Flap, Hold, LONG, Picnic, WIDE};
use std::collections::HashMap;

/// Squares along the wind and across it.
const NU: usize = 13;
const NV: usize = 11;
/// How much of a corner turns back: metres from the tip to the fold.
const FOLD: f32 = 1.05;
/// Seconds from the gust to somebody moving, and for the move.
const NOTICE: f32 = 1.6;
const SHUFFLE: f32 = 2.6;
/// How far off the stones are.
const STONES_OFF: f32 = 7.5;
/// The thickness of wool on grass.
const NAP: f32 = 0.035;

fn ground(feed: &Feed, p: Vec3) -> Vec3 {
    crate::roadbed::stand(feed, crate::ground_walker(feed, p))
}

fn heading(face: Vec3) -> Option<f64> {
    Some(f64::from(face.z.atan2(face.x)))
}

fn ss(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// Where a blanket lies: its middle, the way the wind went over it, and
/// the way across.
#[derive(Clone, Copy, Debug)]
pub struct Lie {
    pub centre: Vec3,
    pub down: Vec3,
    pub across: Vec3,
}

impl Lie {
    /// The middle of the spot people use at a place: the level ground a
    /// party would pick there, off the path and clear of the water.
    pub fn spot(feed: &Feed, room: usize) -> Vec3 {
        ground(feed, crate::camp::site(feed, room).fire)
    }

    pub fn of(feed: &Feed, p: &Picnic) -> Self {
        let b = p.wind_from.to_radians();
        // Map y runs south and is the world's z; the wind goes where it
        // does not come from.
        let down = Vec3::new(-b.sin(), 0., b.cos());
        Lie { centre: Self::spot(feed, p.room), down, across: Vec3::new(-down.z, 0., down.x) }
    }

    /// A point `u` metres down the wind and `v` across from the middle,
    /// on the ground.
    pub fn at(&self, feed: &Feed, u: f32, v: f32) -> Vec3 {
        ground(feed, self.centre + self.down * u + self.across * v)
    }
}

/// A corner's place on the cloth: metres down the wind and across.
pub fn corner(c: usize) -> Vec2 {
    let (u, v) = [(-1., -1.), (-1., 1.), (1., 1.), (1., -1.)][c % 4];
    Vec2::new(u * LONG * 0.5, v * WIDE * 0.5)
}

/// Where the weight of somebody sitting on a corner is.
fn corner_seat(c: usize) -> Vec2 {
    corner(c) * 0.7
}

/// Where the `k`th of those in the middle sits.
fn middle_seat(k: usize) -> Vec2 {
    let a = 0.6 + k as f32 * 2.1;
    Vec2::new(a.cos() * 0.5, a.sin() * 0.42)
}

fn picnic_of(feed: &Feed, i: usize) -> Option<&Picnic> {
    let a = feed.view.poses.get(i)?;
    if feed.view.picnics.is_empty() || feed.data.chores[a.chore?].kind != sim_core::picnic::KIND {
        return None;
    }
    feed.view.picnics.iter().find(|p| p.room == a.room && p.sitters.iter().any(|s| s.who == i && s.gone.is_none()))
}

/// The moment of a flap, in island minutes.
fn when(f: &Flap) -> f64 {
    f.at as f64 + f64::from(f.second) / 60.
}

/// Seconds since something that happened at island minute `t`.
fn since(feed: &Feed, t: f64) -> f32 {
    ((feed.view.visual_time() - t) * 60.) as f32
}

/// How far up corner `c` should be now: 0 flat, 1 folded right back.
fn wanted(feed: &Feed, p: &Picnic, c: usize) -> f32 {
    let now = feed.view.visual_time();
    let mut up = 0.0f32;
    for f in feed.view.picnic_flaps.iter().filter(|f| f.picnic == p.serial && f.corner as usize == c) {
        let t = since(feed, when(f));
        if t < 0. {
            continue;
        }
        let down = match (f.by, f.down) {
            // Sat on within the minute: flat when they have got there.
            (Some((_, Fix::Sat)), _) => Some(when(f) + f64::from(NOTICE + SHUFFLE) / 60.),
            (_, Some(d)) => Some(d as f64 + 3. / 60.),
            _ => None,
        };
        if down.is_none_or(|d| now < d) {
            up = 1.;
        }
    }
    if p.adrift.is_some_and(|a| now >= a.at as f64 + f64::from(a.second) / 60. && now < a.at as f64 + 1.) {
        up = 1.;
    }
    up
}

/// How far down the wind the cloth has gone, having got away, and how far
/// through the chase it is (0..1), if it is away now.
fn adrift(feed: &Feed, p: &Picnic) -> Option<(f32, f32)> {
    let a = p.adrift?;
    let t = since(feed, a.at as f64 + f64::from(a.second) / 60.);
    let whole = (60. - a.second).max(12.);
    if !(0. ..whole).contains(&t) {
        return None;
    }
    // Off down the wind in the first six seconds, lying there, then
    // carried back over the last third.
    let out = ss(0., 6., t);
    let back = ss(whole * 0.62, whole, t);
    Some((a.metres * out * (1. - back), t / whole))
}

struct Seat {
    at: Vec2,
    sitting: bool,
    walking: bool,
    face: Vec2,
}

/// Where sitter `i` of this blanket is on it or about it, in the cloth's
/// own metres.
fn seat(feed: &Feed, p: &Picnic, i: usize) -> Option<Seat> {
    let s = p.sitters.iter().find(|s| s.who == i && s.gone.is_none())?;
    let k = p.sitters.iter().filter(|x| x.gone.is_none()).position(|x| x.who == i).unwrap_or(0);
    let middle = middle_seat(k);
    let own = s.on.map_or(middle, |c| corner_seat(c as usize));
    let toward = |at: Vec2| if at.length() > 0.2 { -at.normalize() } else { Vec2::new(1., 0.) };
    // The cloth has gone: whoever is after it is after it, and the rest
    // are on their feet looking.
    if let (Some((gone, part)), Some(a)) = (adrift(feed, p), p.adrift) {
        let cloth = Vec2::new(gone, 0.);
        if a.after == i {
            let lag = Vec2::new((gone - 1.2).max(own.x), own.y * (1. - part));
            return Some(Seat { at: lag, sitting: false, walking: part > 0.02 && part < 0.97, face: toward(lag - cloth) });
        }
        let stand = own * 1.5;
        return Some(Seat { at: stand, sitting: false, walking: false, face: toward(stand - cloth) });
    }
    // Off for a stone, and back with it.
    if let Some((from, until, c)) = s.away {
        let start = feed
            .view
            .picnic_flaps
            .iter()
            .rev()
            .find(|f| f.picnic == p.serial && f.corner == c && f.at == from)
            .map_or(from as f64, when)
            + f64::from(NOTICE) / 60.;
        let end = until as f64 + 2. / 60.;
        let now = feed.view.visual_time();
        if now >= start {
            let part = ((now - start) / (end - start).max(0.05)).clamp(0., 1.) as f32;
            // Out to where the stones are, a stoop there, and back to the
            // corner it is for.
            let a = 0.9 + (i % 7) as f32 * 0.8;
            let far = Vec2::new(a.cos(), a.sin()) * STONES_OFF;
            let to = corner(c as usize) * 1.12;
            let (at, walking) = if part < 0.45 {
                (own.lerp(far, ss(0., 0.45, part)), true)
            } else if part < 0.55 {
                (far, false)
            } else {
                (far.lerp(to, ss(0.55, 1., part)), part < 0.98)
            };
            let face = if part < 0.5 { far - own } else { to - far };
            return Some(Seat { at, sitting: false, walking, face: face.normalize_or(Vec2::X) });
        }
        return Some(Seat { at: own, sitting: true, walking: false, face: toward(own) });
    }
    // Shuffling over to a corner that has just gone.
    if let Some(c) = s.on
        && let Some(f) = feed.view.picnic_flaps.iter().rev().find(|f| f.picnic == p.serial && f.corner == c && f.by == Some((i, Fix::Sat)))
    {
        let t = since(feed, when(f)) - NOTICE;
        if t < SHUFFLE {
            let at = middle.lerp(own, ss(0., SHUFFLE, t));
            return Some(Seat { at, sitting: true, walking: false, face: toward(at) });
        }
    }
    Some(Seat { at: own, sitting: true, walking: false, face: toward(own) })
}

/// Where someone at a blanket is, the way they face (the island's
/// convention) and whether they are walking; `base_pose` asks.
pub fn pose(feed: &Feed, i: usize) -> Option<(Vec3, Option<f64>, bool)> {
    let p = picnic_of(feed, i)?;
    let lie = Lie::of(feed, p);
    let s = seat(feed, p, i)?;
    let face = lie.down * s.face.x + lie.across * s.face.y;
    Some((lie.at(feed, s.at.x, s.at.y), heading(face), s.walking))
}

/// How they hold themselves: down on the wool, or up after something.
pub fn posture(feed: &Feed, i: usize) -> Option<Posture> {
    let p = picnic_of(feed, i)?;
    let s = seat(feed, p, i)?;
    Some(if s.sitting { Posture::Sit(NAP + 0.02) } else { Posture::Stand })
}

/// What is going on at the blanket this resident is at, for under the picture.
pub fn caption(feed: &Feed, i: usize) -> Option<String> {
    let p = picnic_of(feed, i)?;
    let first = |who: usize| feed.data.people[who].name.split_whitespace().next().unwrap_or("").to_owned();
    let host = first(p.sitters.first().map_or(p.host, |s| s.who));
    if adrift(feed, p).is_some() {
        return Some(format!("{host}'s blanket has gone. {} is after it.", first(p.adrift?.after)));
    }
    let up: Vec<usize> = (0..4).filter(|&c| wanted(feed, p, c) > 0.).collect();
    let away = p.sitters.iter().find(|s| s.gone.is_none() && s.away.is_some());
    Some(match (up.len(), away) {
        (0, None) => {
            let n = p.sitters.iter().filter(|s| s.gone.is_none()).count();
            match n {
                1 => format!("{host} has the blanket out."),
                n => format!("{n} on {host}'s blanket."),
            }
        }
        (0, Some(s)) => format!("{} has gone for a stone.", first(s.who)),
        (1, Some(s)) => format!("A corner is up. {} has gone for a stone.", first(s.who)),
        (1, None) => format!("A corner of {host}'s blanket is up."),
        (n, _) => format!("{n} corners of {host}'s blanket are up."),
    })
}

/// Whoever a story about a blanket should be watched through, while it
/// is still down.
pub fn story_subject(frame: &Frame, event: &sim_core::Event, serial: u32) -> Option<usize> {
    let p = frame.picnics.iter().find(|p| p.serial == serial)?;
    let on = |who: usize| p.sitters.iter().any(|s| s.who == who && s.gone.is_none());
    [Some(event.actor), event.peer, Some(p.host)].into_iter().flatten().find(|&who| on(who))
}

// ----- what lies there --------------------------------------------------------

/// Two colours a cloth is woven of, and how: 0 checks, 1 plain with a
/// border, 2 stripes.
fn weave(cloth: usize) -> (u32, u32, u8) {
    match cloth % 5 {
        0 => (0xa33a32, 0xe6dcc6, 0),
        1 => (0x3d5f86, 0x2c4666, 1),
        2 => (0xc29a2e, 0x8a6a1e, 1),
        3 => (0x39694a, 0x24402f, 0),
        _ => (0x8d8f92, 0x54585e, 2),
    }
}

#[derive(Resource)]
struct Kit {
    cube: Handle<Mesh>,
    ball: Handle<Mesh>,
    can: Handle<Mesh>,
    wicker: Handle<StandardMaterial>,
    wicker_dark: Handle<StandardMaterial>,
    flask: Handle<StandardMaterial>,
    cap: Handle<StandardMaterial>,
    stone: Handle<StandardMaterial>,
}

struct Laid {
    root: Entity,
    cloth: Handle<Mesh>,
    basket: Entity,
    flask: Entity,
    stones: [Entity; 4],
    up: [f32; 4],
    /// The ground under each point of the cloth, got once.
    bed: Vec<Vec3>,
}

pub struct PicnicPlugin;
impl Plugin for PicnicPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, kit).add_systems(Update, (blankets, left_stones));
    }
}

fn kit(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let mut matte = |c: u32, rough: f32| {
        materials.add(StandardMaterial { base_color: crate::style::color(c), perceptual_roughness: rough, reflectance: 0.25, ..default() })
    };
    commands.insert_resource(Kit {
        cube: meshes.add(Cuboid::default()),
        ball: meshes.add(Sphere::new(0.5).mesh().ico(1).unwrap()),
        can: meshes.add(Cylinder::new(0.5, 1.)),
        wicker: matte(0xb08a52, 0.9),
        wicker_dark: matte(0x7d5f36, 0.9),
        flask: matte(0x4f6f63, 0.45),
        cap: matte(0xd8d2c2, 0.5),
        stone: matte(0x7b7a76, 0.95),
    });
}

/// The cloth's own point `(a, b)` of the grid, in metres.
fn grid(a: usize, b: usize) -> Vec2 {
    Vec2::new((a as f32 / NU as f32 - 0.5) * LONG, (b as f32 / NV as f32 - 0.5) * WIDE)
}

/// Where a point of the cloth is with these corners turned back: metres
/// down the wind, up, and across.
fn folded(at: Vec2, up: [f32; 4], t: f32) -> Vec3 {
    let mut p = Vec3::new(at.x, 0., at.y);
    for (c, &a) in up.iter().enumerate() {
        if a <= 0.001 {
            continue;
        }
        let tip = corner(c);
        let out = tip.normalize();
        // How far past the fold line this point is, towards the tip.
        let q = (Vec2::new(p.x, p.z).dot(out) - (tip.length() - FOLD)).max(0.);
        if q <= 0. {
            continue;
        }
        // Over and back onto itself, never quite still.
        let flutter = 0.22 * (t * 8.3 + q * 5. + c as f32 * 1.7).sin() * a * (q / FOLD);
        let turn = a * 2.55 + flutter;
        let lift = turn.sin() * q + 0.03 * a;
        let reach = q * (1. - turn.cos());
        p.x -= out.x * reach;
        p.z -= out.y * reach;
        p.y += lift;
    }
    p
}

/// The colour of square `(a, b)` of a cloth.
fn square(cloth: usize, a: usize, b: usize) -> [f32; 4] {
    let (one, two, how) = weave(cloth);
    let second = match how {
        0 => (a / 2 + b / 2) % 2 == 1,
        1 => a == 0 || b == 0 || a == NU - 1 || b == NV - 1,
        _ => b % 3 == 1,
    };
    crate::style::color(if second { two } else { one }).to_linear().to_f32_array()
}

fn cloth_mesh(cloth: usize) -> Mesh {
    let quads = NU * NV;
    let mut colours = Vec::with_capacity(quads * 4);
    let mut indices = Vec::with_capacity(quads * 6);
    for a in 0..NU {
        for b in 0..NV {
            let k = colours.len() as u32;
            colours.extend([square(cloth, a, b); 4]);
            indices.extend([k, k + 1, k + 2, k, k + 2, k + 3]);
        }
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0f32; 3]; quads * 4]);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0f32, 1., 0.]; quads * 4]);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colours);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

/// Put the cloth where it is this frame.
fn drape(mesh: &mut Mesh, lie: &Lie, bed: &[Vec3], up: [f32; 4], gone: f32, t: f32) {
    let point = |a: usize, b: usize| {
        let f = folded(grid(a, b), up, t);
        let under = bed[a * (NV + 1) + b];
        // Away down the wind it keeps the lie of the ground it left;
        // near enough over a few metres of turf.
        let flat = grid(a, b);
        under + lie.down * (f.x - flat.x + gone) + lie.across * (f.z - flat.y) + Vec3::Y * (f.y + NAP + 0.25 * (gone > 0.2) as u8 as f32 * (t * 6. + a as f32).sin().abs())
    };
    let mut positions = Vec::with_capacity(NU * NV * 4);
    let mut normals = Vec::with_capacity(NU * NV * 4);
    for a in 0..NU {
        for b in 0..NV {
            let quad = [point(a, b), point(a, b + 1), point(a + 1, b + 1), point(a + 1, b)];
            let n = (quad[1] - quad[0]).cross(quad[3] - quad[0]).normalize_or(Vec3::Y);
            for q in quad {
                positions.push(q.to_array());
                normals.push(n.to_array());
            }
        }
    }
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
}

/// Lay each blanket the island has down, and take up the ones gone home.
fn blankets(
    mut commands: Commands,
    feed: Res<Feed>,
    kit: Res<Kit>,
    time: Res<Time>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut laid: Local<HashMap<u32, Laid>>,
    mut places: Query<(&mut Transform, &mut Visibility)>,
) {
    let all = &feed.view.picnics;
    let gone: Vec<u32> = laid.keys().copied().filter(|serial| !all.iter().any(|p| p.serial == *serial)).collect();
    for serial in gone {
        if let Some(l) = laid.remove(&serial) {
            commands.entity(l.root).despawn();
        }
    }
    let t = time.elapsed_secs();
    for p in all {
        let lie = Lie::of(&feed, p);
        if !laid.contains_key(&p.serial) {
            let cloth = meshes.add(cloth_mesh(p.cloth()));
            let wool = materials.add(StandardMaterial {
                base_color: Color::WHITE,
                perceptual_roughness: 0.95,
                reflectance: 0.15,
                double_sided: true,
                cull_mode: None,
                ..default()
            });
            let bed: Vec<Vec3> = (0..=NU).flat_map(|a| (0..=NV).map(move |b| (a, b))).map(|(a, b)| lie.at(&feed, grid(a, b).x, grid(a, b).y)).collect();
            let root = commands.spawn((Transform::default(), Visibility::Inherited)).id();
            let mut basket = Entity::PLACEHOLDER;
            let mut flask = Entity::PLACEHOLDER;
            let mut stones = [Entity::PLACEHOLDER; 4];
            commands.entity(root).with_children(|c| {
                c.spawn((Mesh3d(cloth.clone()), MeshMaterial3d(wool), Transform::default(), bevy::camera::visibility::NoFrustumCulling));
                basket = c
                    .spawn((Transform::default(), Visibility::Inherited))
                    .with_children(|b| {
                        b.spawn((Mesh3d(kit.cube.clone()), MeshMaterial3d(kit.wicker.clone()), Transform::from_xyz(0., 0.13, 0.).with_scale(Vec3::new(0.46, 0.26, 0.3))));
                        b.spawn((Mesh3d(kit.cube.clone()), MeshMaterial3d(kit.wicker_dark.clone()), Transform::from_xyz(0., 0.27, 0.).with_scale(Vec3::new(0.5, 0.03, 0.34))));
                        // The handle: two uprights and a bar.
                        for side in [-1., 1.] {
                            b.spawn((Mesh3d(kit.cube.clone()), MeshMaterial3d(kit.wicker_dark.clone()), Transform::from_xyz(0.2 * side, 0.37, 0.).with_scale(Vec3::new(0.025, 0.2, 0.03))));
                        }
                        b.spawn((Mesh3d(kit.cube.clone()), MeshMaterial3d(kit.wicker_dark.clone()), Transform::from_xyz(0., 0.47, 0.).with_scale(Vec3::new(0.43, 0.025, 0.03))));
                    })
                    .id();
                flask = c
                    .spawn((Transform::default(), Visibility::Inherited))
                    .with_children(|b| {
                        b.spawn((Mesh3d(kit.can.clone()), MeshMaterial3d(kit.flask.clone()), Transform::from_xyz(0., 0.13, 0.).with_scale(Vec3::new(0.11, 0.26, 0.11))));
                        b.spawn((Mesh3d(kit.can.clone()), MeshMaterial3d(kit.cap.clone()), Transform::from_xyz(0., 0.285, 0.).with_scale(Vec3::new(0.09, 0.05, 0.09))));
                    })
                    .id();
                for (k, s) in stones.iter_mut().enumerate() {
                    let size = Vec3::new(0.3 + 0.05 * (k % 2) as f32, 0.17, 0.24 + 0.04 * (k / 2) as f32);
                    *s = c.spawn((Mesh3d(kit.ball.clone()), MeshMaterial3d(kit.stone.clone()), Transform::from_scale(size), Visibility::Hidden)).id();
                }
            });
            laid.insert(p.serial, Laid { root, cloth, basket, flask, stones, up: [0.; 4], bed });
        }
        let l = laid.get_mut(&p.serial).unwrap();
        // Each corner on its way to where it should be.
        let dt = time.delta_secs().min(0.1);
        for c in 0..4 {
            let want = wanted(&feed, p, c);
            let rate = if want > l.up[c] { 2.6 } else { 1.7 };
            l.up[c] += (want - l.up[c]).clamp(-rate * dt, rate * dt);
        }
        let away = adrift(&feed, p).map_or(0., |(gone, _)| gone);
        if let Some(mesh) = meshes.get_mut(&l.cloth) {
            drape(mesh, &lie, &l.bed, l.up, away, t);
        }
        // What is on the corners, and what has come off them.
        let yaw = Quat::from_rotation_y(-lie.down.z.atan2(lie.down.x));
        let on = |c: usize| {
            let at = corner(c) * 0.8;
            lie.at(&feed, at.x, at.y) + Vec3::Y * NAP
        };
        if let Ok((mut tr, _)) = places.get_mut(l.basket) {
            let held = (0..4).find(|&c| p.corners[c] == Hold::Basket);
            let at = held.map_or_else(|| lie.at(&feed, -0.25, -0.3) + Vec3::Y * NAP, on);
            *tr = Transform::from_translation(at).with_rotation(yaw * Quat::from_rotation_y(0.5));
        }
        if let Ok((mut tr, _)) = places.get_mut(l.flask) {
            *tr = match (0..4).find(|&c| p.corners[c] == Hold::Flask) {
                Some(c) => Transform::from_translation(on(c)),
                // Over on its side where it rolled to.
                None => Transform::from_translation(lie.at(&feed, -0.35, 0.35) + Vec3::Y * (NAP + 0.06)).with_rotation(yaw * Quat::from_rotation_z(1.5708)),
            };
        }
        for c in 0..4 {
            if let Ok((mut tr, mut vis)) = places.get_mut(l.stones[c]) {
                let there = p.corners[c] == Hold::Stone && l.up[c] < 0.5;
                *vis = if there { Visibility::Inherited } else { Visibility::Hidden };
                let at = corner(c) * 0.88;
                tr.translation = lie.at(&feed, at.x, at.y) + Vec3::Y * (NAP + 0.07);
                tr.rotation = Quat::from_rotation_y(c as f32 * 1.3);
            }
        }
    }
}

/// The stones a blanket left, in the square it lay in.
fn left_stones(mut commands: Commands, feed: Res<Feed>, kit: Res<Kit>, mut drawn: Local<HashMap<usize, (u8, Entity)>>) {
    let left = &feed.view.picnic_stones;
    let covered = |room: usize| feed.view.picnics.iter().any(|p| p.room == room);
    let stale: Vec<usize> = drawn
        .iter()
        .filter(|(room, (n, _))| covered(**room) || !left.iter().any(|&(r, k)| r == **room && k == *n))
        .map(|(room, _)| *room)
        .collect();
    for room in stale {
        if let Some((_, e)) = drawn.remove(&room) {
            commands.entity(e).despawn();
        }
    }
    for &(room, n) in left {
        if drawn.contains_key(&room) || covered(room) {
            continue;
        }
        let centre = Lie::spot(&feed, room);
        let root = commands.spawn((Transform::default(), Visibility::Inherited)).id();
        commands.entity(root).with_children(|c| {
            for k in 0..(n as usize).min(4) {
                let at = corner(k) * 0.88;
                let p = ground(&feed, centre + Vec3::new(at.x, 0., at.y));
                c.spawn((
                    Mesh3d(kit.ball.clone()),
                    MeshMaterial3d(kit.stone.clone()),
                    Transform::from_translation(p + Vec3::Y * 0.06).with_rotation(Quat::from_rotation_y(k as f32 * 1.3)).with_scale(Vec3::new(0.3, 0.17, 0.25)),
                ));
            }
        });
        drawn.insert(room, (n, root));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_corner_folds_back_over_the_blanket_and_the_rest_lies_still() {
        let tip = corner(0);
        // Flat, every point is where the weave put it.
        assert_eq!(folded(tip, [0.; 4], 0.), Vec3::new(tip.x, 0., tip.y));
        // Right up, the tip is off the ground and nearer the middle.
        let up = folded(tip, [1., 0., 0., 0.], 0.);
        assert!(up.y > 0.3, "{up}");
        assert!(Vec2::new(up.x, up.z).length() < tip.length() - 0.5, "{up}");
        // The middle and the other three corners have not moved.
        for at in [Vec2::ZERO, corner(1), corner(2), corner(3)] {
            assert_eq!(folded(at, [1., 0., 0., 0.], 3.), Vec3::new(at.x, 0., at.y));
        }
        // Nothing of a fold goes under the ground.
        for a in 0..=NU {
            for b in 0..=NV {
                assert!(folded(grid(a, b), [1.; 4], 1.3).y >= 0.);
            }
        }
    }

    #[test]
    fn corners_go_round_from_the_windward_left() {
        assert!(corner(0).x < 0. && corner(1).x < 0. && corner(2).x > 0. && corner(3).x > 0.);
        assert!(corner(0).y < 0. && corner(1).y > 0.);
        // A sitter on a corner is on the cloth, and each has room.
        for c in 0..4 {
            let s = corner_seat(c);
            assert!(s.x.abs() < LONG * 0.5 && s.y.abs() < WIDE * 0.5);
            assert!(s.distance(corner_seat((c + 1) % 4)) > 1.2);
        }
    }
}
