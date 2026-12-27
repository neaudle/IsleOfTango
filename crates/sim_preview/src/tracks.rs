//! Snow that is walked through. Lying snow (`snow.rs`) is painted on the
//! ground, so until now people crossed it as they cross a lawn and left it
//! as they found it. Here the snow holds people and remembers them:
//!
//! - whoever stands or walks in it is sunk in it, by how deep it lies where
//!   they are and how long their legs are, and wades (`gait::Frame::deep`):
//!   a child is in to the thigh where a grown wolf is in to the shin;
//! - every step leaves a print, and ground that has been crossed a few
//!   times is trodden to a path that the next person sinks less in, so the
//!   way from a door to the road is broken by whoever went first and used
//!   by everyone after;
//! - the delivery bot's wheels leave ruts the same way;
//! - a fresh fall fills prints in and a thaw takes them.
//!
//! The dug roads, door trenches, boards, piers and floors are bare, and the
//! lanes are packed already: it is stepping off them that is deep.
//! What has been trodden is this window's memory of what it has shown, not
//! the island's: it is not saved, and a still of a moment never watched
//! shows the paths every dug door has (`seed`), which is where they go.

use crate::Feed;
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use std::collections::{HashMap, VecDeque};

/// Snow thinner than this is walked on, not in, centimetres.
const BEARS: f32 = 4.;
/// How much of the lying depth a foot goes down through.
const GIVES: f32 = 0.85;
/// What a well-trodden path leaves of that.
const PACKED: f32 = 0.3;
/// The deepest anyone wades, in leg lengths.
pub const DEEPEST: f32 = 0.45;
/// Side of a square of ground whose treading is counted, metres.
const CELL: f32 = 0.6;
/// Crossings that make a path.
const PATH: f32 = 6.;
/// Prints and patches kept; the oldest go first.
const KEPT: usize = 9000;
/// Centimetres of fresh snow that fill a print in.
const FILLS: f32 = 6.;

#[derive(Clone, Copy)]
struct Print {
    at: Vec3,
    /// Along the foot or the rut.
    ahead: Vec2,
    /// Half length and half width, metres.
    size: Vec2,
    /// How much of it shows, 0 to 1.
    strength: f32,
    normal: Vec3,
}

#[derive(Clone, Copy, Default)]
struct Walker {
    last: Option<Vec2>,
    /// Ground covered since the last print.
    since: f32,
    left: bool,
}

#[derive(Resource, Default)]
pub struct Tracks {
    prints: VecDeque<Print>,
    trodden: HashMap<(i32, i32), f32>,
    walkers: Vec<Walker>,
    /// How far each person is sunk, in leg lengths, eased.
    deep: Vec<f32>,
    wheels: [Walker; 4],
    /// The town depth the prints were last weathered at.
    cm: f32,
    /// Doorsteps with a trench dug to them, and how many doors that was.
    trenches: (usize, Vec<Vec2>),
    seeded: bool,
    dirty: bool,
    /// Seconds since the mesh was last rebuilt.
    stale: f32,
}

#[derive(Component)]
struct Trodden;

pub struct TracksPlugin;
impl Plugin for TracksPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Tracks>()
            .add_systems(Startup, setup)
            .add_systems(Update, (weather, draw).chain());
    }
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    commands.spawn((
        Trodden,
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::WHITE,
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 1.,
            reflectance: 0.1,
            depth_bias: 40.,
            ..default()
        })),
        NoFrustumCulling,
        bevy::light::NotShadowCaster,
        Visibility::Hidden,
    ));
}

/// Centimetres of snow lying on the open ground at a height, as the turf
/// draws it (`turf.wgsl`).
fn lying_cm(feed: &Feed, y: f32) -> f32 {
    let levels = &feed.view.snow;
    let h = (y - crate::water::LEVEL - 2.7).max(0.) / crate::bridge::SNOW_HEIGHT_STEP;
    let i = (h as usize).min(levels.len() - 2);
    let t = (h - i as f32).clamp(0., 1.);
    levels[i] + (levels[i + 1] - levels[i]) * t
}

impl Tracks {
    /// How deep the snow is for someone standing at `at`: nothing on a
    /// floor, a pier, a dug road or in a door's trench.
    fn snow_at(&self, feed: &Feed, at: Vec3) -> f32 {
        let cm = lying_cm(feed, at.y);
        if cm <= BEARS {
            return 0.;
        }
        let (x, z) = (f64::from(at.x), f64::from(at.z));
        let hit = feed.roads.get().and_then(|bed| bed.hit(x, z));
        let ground = match hit {
            Some(hit) => hit.y.max(crate::terrain::standing_surface(&feed.ground, x, z) as f32),
            None => crate::terrain::standing_surface(&feed.ground, x, z) as f32,
        };
        if (at.y - ground).abs() > 0.2 {
            return 0.;
        }
        let flat = Vec2::new(at.x, at.z);
        if self.trenches.1.iter().any(|t| t.distance_squared(flat) < 2.2 * 2.2) {
            return 0.;
        }
        // A way under snow is already packed: the trodden line of a path,
        // the wheel tracks of a road nobody has dug yet (`road.wgsl`).
        let Some(way) = hit.filter(|h| h.edge <= 0.3) else {
            return cm;
        };
        if way.kind != crate::roadbed::Kind::Path {
            let d = &feed.data;
            let dug = crate::snow::nearest_town(d, at).map_or(0., |t| feed.view.snow_scene.roads_dug(d, t));
            if dug > 0.5 {
                return 0.;
            }
        }
        BEARS + (cm - BEARS) * PACKED
    }

    fn cell(at: Vec2) -> (i32, i32) {
        ((at.x / CELL).floor() as i32, (at.y / CELL).floor() as i32)
    }

    /// How packed the snow is here, 0 fresh to 1 a path.
    fn packed(&self, at: Vec2) -> f32 {
        (self.trodden.get(&Self::cell(at)).copied().unwrap_or(0.) / PATH).min(1.)
    }

    /// Metres a foot goes down here.
    fn gives(&self, feed: &Feed, at: Vec3) -> f32 {
        let cm = self.snow_at(feed, at);
        if cm <= 0. {
            return 0.;
        }
        let packed = self.packed(Vec2::new(at.x, at.z));
        (cm - BEARS * 0.5) * 0.01 * GIVES * (1. - (1. - PACKED) * packed)
    }

    fn push(&mut self, print: Print) {
        if self.prints.len() >= KEPT {
            self.prints.pop_front();
        }
        self.prints.push_back(print);
        self.dirty = true;
    }

    /// The ground under a point, a little above it, and which way is up.
    fn lay(feed: &Feed, at: Vec2) -> (Vec3, Vec3) {
        let h = |p: Vec2| crate::roadbed::ground(feed, f64::from(p.x), f64::from(p.y));
        let e = 0.35;
        let normal = Vec3::new(
            h(at - Vec2::X * e) - h(at + Vec2::X * e),
            2. * e,
            h(at - Vec2::Y * e) - h(at + Vec2::Y * e),
        )
        .normalize();
        (Vec3::new(at.x, h(at) + 0.035, at.y), normal)
    }

    /// One crossing of the ground at `at`: the treading is counted, and
    /// ground crossed often enough becomes a path.
    fn cross(&mut self, feed: &Feed, at: Vec2, weight: f32) {
        let cell = Self::cell(at);
        let n = self.trodden.entry(cell).or_insert(0.);
        let before = *n;
        *n = (*n + weight).min(40.);
        let after = *n;
        for (mark, strength) in [(2., 0.3), (PATH, 0.4), (PATH * 2.5, 0.4)] {
            if before < mark && after >= mark {
                let centre = (Vec2::new(cell.0 as f32, cell.1 as f32) + 0.5) * CELL;
                let (at, normal) = Self::lay(feed, centre);
                self.push(Print { at, ahead: Vec2::X, size: Vec2::splat(CELL * 0.95), strength, normal });
            }
        }
    }

    /// Someone, or a wheel, has moved to `to`: prints go down behind them.
    fn walk(
        &mut self,
        feed: &Feed,
        mut walker: Walker,
        to: Vec3,
        pace: f32,
        foot: Vec2,
        gauge: f32,
    ) -> Walker {
        let flat = Vec2::new(to.x, to.z);
        let Some(from) = walker.last.replace(flat) else {
            return walker;
        };
        let moved = flat - from;
        let length = moved.length();
        // A jump of the clock, a door, a ferry: not a walk.
        if !(0.001..5.).contains(&length) {
            return walker;
        }
        let ahead = moved / length;
        let across = Vec2::new(-ahead.y, ahead.x);
        walker.since += length;
        let mut laid = 0;
        while walker.since >= pace && laid < 10 {
            walker.since -= pace;
            laid += 1;
            let centre = flat - ahead * walker.since.min(length);
            walker.left = !walker.left;
            let side = if walker.left { -gauge } else { gauge };
            let (at, normal) = Self::lay(feed, centre + across * side);
            self.push(Print { at, ahead, size: foot, strength: 0.8, normal });
            self.cross(feed, centre, 1.);
        }
        walker
    }

    /// Where everyone is this frame. Sinks whoever is in snow and lays
    /// their prints; `leg` gives a person's leg length in metres, or none
    /// for someone who is not on their own feet on the ground.
    pub fn tread(
        &mut self,
        feed: &Feed,
        shown: bool,
        poses: &[(Vec3, Option<f64>, bool)],
        leg: impl Fn(usize) -> Option<f32>,
        dt: f32,
    ) {
        self.walkers.resize(poses.len(), Walker::default());
        self.deep.resize(poses.len(), 0.);
        let snowing = shown && feed.view.snow[0].max(feed.view.snow[1]) > BEARS;
        if !snowing {
            if self.deep.iter().any(|d| *d != 0.) {
                self.deep.fill(0.);
            }
            for w in &mut self.walkers {
                w.last = None;
            }
            return;
        }
        self.dig(feed);
        if !std::mem::replace(&mut self.seeded, true) {
            self.seed(feed);
        }
        let ease = 1. - (-6. * dt).exp();
        for (i, (at, _, walking)) in poses.iter().copied().enumerate() {
            let length = leg(i);
            let gives = length.map_or(0., |_| self.gives(feed, at));
            let target = length.map_or(0., |leg| (gives / leg).min(DEEPEST));
            // A still, or first sight: already in it.
            let first = self.walkers[i].last.is_none() && !walking;
            self.deep[i] = if dt <= 0. || first && self.deep[i] == 0. {
                target
            } else {
                self.deep[i] + (target - self.deep[i]) * ease
            };
            if gives <= 0. || !walking {
                self.walkers[i].last = (gives > 0.).then_some(Vec2::new(at.x, at.z));
                continue;
            }
            let length = length.unwrap_or(0.8);
            let foot = Vec2::new(0.17, 0.085) * (length / 0.8).clamp(0.5, 1.6);
            let pace = (0.62 * length).max(0.25);
            self.walkers[i] = self.walk(feed, self.walkers[i], at, pace, foot, 0.12 * length);
        }
    }

    /// Each tyre packs its own path, including through a turn on the spot.
    pub fn roll(&mut self, feed: &Feed, shown: bool, rover: &crate::rover::Rover) {
        let Some((contacts, width)) = rover.contacts(feed).filter(|_| shown) else {
            self.wheels = default();
            return;
        };
        for (i, at) in contacts.into_iter().enumerate() {
            self.wheels[i] = if self.snow_at(feed, at) > 0. {
                self.walk(feed, self.wheels[i], at, 0.22, Vec2::new(0.16, width), 0.)
            } else {
                Walker::default()
            };
        }
    }

    /// How far person `i` is sunk, in leg lengths.
    pub fn deep(&self, i: usize) -> f32 {
        self.deep.get(i).copied().unwrap_or(0.)
    }

    /// The doorsteps that have been dug out, kept until another is.
    fn dig(&mut self, feed: &Feed) {
        let doors = &feed.view.snow_scene.doors;
        let dug = doors.iter().filter(|d| d.dug.is_some()).count();
        if dug == self.trenches.0 {
            return;
        }
        self.trenches = (
            dug,
            doors
                .iter()
                .filter(|d| d.dug.is_some())
                .map(|d| {
                    let (step, _) = crate::snow::doorstep(feed, d.home);
                    Vec2::new(step.x, step.z)
                })
                .collect(),
        );
    }

    /// The paths that were trodden before anyone was watching: from each
    /// dug door out to the nearest lane, the way its people went.
    fn seed(&mut self, feed: &Feed) {
        let Some(bed) = feed.roads.get() else {
            self.seeded = false;
            return;
        };
        // Shown at once, in a still too.
        self.stale = 1.;
        let doors: Vec<usize> =
            feed.view.snow_scene.doors.iter().filter(|d| d.dug.is_some()).map(|d| d.home).collect();
        for home in doors {
            let (step, out) = crate::snow::doorstep(feed, home);
            let from = Vec2::new(step.x, step.z) + Vec2::new(out.x, out.z) * 1.6;
            // The nearest lane or road, looked for along a fan of bearings.
            let reach = (0..16)
                .flat_map(|k| (2..40).map(move |r| (k, r as f32 * 0.75)))
                .filter_map(|(k, r)| {
                    let turn = Vec2::from_angle(k as f32 * std::f32::consts::TAU / 16.);
                    let to = from + turn * r;
                    bed.hit(f64::from(to.x), f64::from(to.y))
                        .filter(|h| h.edge <= 0.)
                        .map(|_| (r, to))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            let Some((length, to)) = reach else { continue };
            let mut walker = Walker { last: Some(from), ..default() };
            // A household's comings and goings since the fall.
            for pass in 0..9 {
                let wander = (pass as f32 - 4.) * 0.07;
                let steps = (length / 0.3).ceil() as usize;
                for s in 1..=steps {
                    let t = s as f32 / steps as f32;
                    let across = Vec2::new(-(to - from).y, (to - from).x).normalize_or_zero();
                    let bow = (t * std::f32::consts::PI).sin() * wander;
                    let at = from.lerp(to, t) + across * bow;
                    let y = crate::roadbed::ground(feed, f64::from(at.x), f64::from(at.y));
                    let at = Vec3::new(at.x, y, at.y);
                    if self.snow_at(feed, at) > 0. {
                        walker = self.walk(feed, walker, at, 0.5, Vec2::new(0.17, 0.085), 0.1);
                    } else {
                        walker.last = Some(Vec2::new(at.x, at.z));
                    }
                }
                walker.last = Some(from);
            }
        }
    }
}

/// A fresh fall fills the prints in; a thaw takes them.
fn weather(mut tracks: ResMut<Tracks>, feed: Res<Feed>) {
    let cm = feed.view.snow[0];
    let before = std::mem::replace(&mut tracks.cm, cm);
    if cm <= BEARS {
        if !tracks.prints.is_empty() || !tracks.trodden.is_empty() {
            tracks.prints.clear();
            tracks.trodden.clear();
            tracks.dirty = true;
        }
        tracks.seeded = false;
        return;
    }
    let fell = cm - before;
    if fell > 0.05 && before > 0. && !tracks.prints.is_empty() {
        let fill = fell / FILLS;
        for p in &mut tracks.prints {
            p.strength -= fill * 0.8;
        }
        tracks.prints.retain(|p| p.strength > 0.03);
        for n in tracks.trodden.values_mut() {
            *n *= (1. - fill).max(0.);
        }
        tracks.trodden.retain(|_, n| *n > 0.2);
        tracks.dirty = true;
    }
}

fn draw(
    mut tracks: ResMut<Tracks>,
    view: Res<crate::View>,
    time: Res<Time<Real>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut drawn: Single<(&Mesh3d, &mut Visibility), With<Trodden>>,
) {
    let show = view.atmosphere && !tracks.prints.is_empty();
    drawn.1.set_if_neq(if show { Visibility::Visible } else { Visibility::Hidden });
    tracks.stale += time.delta_secs();
    if !tracks.dirty || tracks.stale < 0.15 {
        return;
    }
    tracks.dirty = false;
    tracks.stale = 0.;
    let Some(mesh) = meshes.get_mut(&drawn.0.0) else {
        return;
    };
    const RIM: usize = 8;
    // A flat core, then a soft edge: centre, inner ring, outer ring.
    const CORE: f32 = 0.62;
    let n = tracks.prints.len();
    let mut positions = Vec::with_capacity(n * (2 * RIM + 1));
    let mut normals = Vec::with_capacity(n * (2 * RIM + 1));
    let mut colors = Vec::with_capacity(n * (2 * RIM + 1));
    let mut indices = Vec::with_capacity(n * RIM * 9);
    // Pressed snow: the blue of its own shadow.
    let tone = [0.30, 0.39, 0.56];
    for p in &tracks.prints {
        let base = positions.len() as u32;
        let ahead = Vec3::new(p.ahead.x, 0., p.ahead.y);
        let ahead = (ahead - p.normal * ahead.dot(p.normal)).normalize_or_zero();
        let across = p.normal.cross(ahead);
        positions.push(p.at.to_array());
        normals.push(p.normal.to_array());
        colors.push([tone[0], tone[1], tone[2], p.strength]);
        for (ring, alpha) in [(CORE, p.strength), (1., 0.)] {
            for k in 0..RIM {
                let a = k as f32 * std::f32::consts::TAU / RIM as f32;
                let rim = p.at + (ahead * a.cos() * p.size.x + across * a.sin() * p.size.y) * ring;
                positions.push(rim.to_array());
                normals.push(p.normal.to_array());
                colors.push([tone[0], tone[1], tone[2], alpha]);
            }
        }
        let rim = RIM as u32;
        for k in 0..rim {
            let next = (k + 1) % rim;
            let (i0, i1) = (base + 1 + k, base + 1 + next);
            let (o0, o1) = (i0 + rim, i1 + rim);
            indices.extend([base, i0, i1, i0, o0, o1, i0, o1, i1]);
        }
    }
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(Indices::U32(indices));
}

#[cfg(test)]
impl Tracks {
    /// Both sides of both axles should start printing on the same step.
    pub(crate) fn check_ruts(&self, start: Vec3) {
        let mut corners = [false; 4];
        for p in &self.prints {
            if p.size.y > 0.2 { continue }
            let delta = p.at - start;
            assert!((delta.x.abs() - 0.43).abs() < 0.04, "rut at {delta:?}");
            corners[usize::from(delta.x > 0.) + 2 * usize::from(delta.z > 0.)] = true;
        }
        assert!(corners.into_iter().all(|printed| printed), "{corners:?}");
    }
}
