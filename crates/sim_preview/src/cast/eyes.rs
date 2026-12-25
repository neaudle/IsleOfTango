//! Eyelids for the generated cast. The modelled eyes are always open, so a
//! closed lid and its lash line are made here from the iris of each design
//! once its mesh has loaded: the same lens, grown to cover the whole eye.
//! They hang on the iris primitive, are hidden while the eye is open, and
//! show for a blink now and then and for as long as the resident sleeps.
//! A second, heavy lid hangs over the top of the eye of someone worn out,
//! and a lash arched the other way shuts the eyes of someone who is smiling.
//! A brow lies over each eye all the time, and rises and sinks with the face.
use crate::bridge::Feed;
use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use sim_core::Act;

/// The iris colour a design was modelled with, which names its eye primitive.
pub(crate) fn iris(key: &str) -> Option<u32> {
    Some(match key {
        "human" => 0x6b4a2e,
        "human-b" => 0x4f7f5a,
        "human-c" => 0x8a5a30,
        "human-d" => 0x5a8fb0,
        "wolf" => 0x4fa3c4,
        "wolf-b" => 0x8a5a26,
        "wolf-c" => 0xe0b040,
        "fox" => 0xd9a23a,
        "fox-b" => 0x6fb7c9,
        "fox-c" => 0x30877c,
        "lynx" => 0x8fb04a,
        "lynx-b" => 0xe6c23c,
        "lynx-c" => 0x4f9fd0,
        "otter" => 0xd58b38,
        "seal" => 0x407f94,
        _ => return None,
    })
}

/// One of the six pieces that can lie over the eyes of resident `.0`.
#[derive(Component)]
pub(crate) struct Lid(pub usize, pub Part);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Part {
    /// The closed lid, and the lash line that lies low across it.
    Lid,
    Lash,
    /// The half lid of a tired face, and the lash along its edge.
    Heavy,
    HeavyLash,
    /// The lash of eyes shut in a smile: an arch over the closed lid.
    Smile,
    /// The brow over the eye, which is always there.
    Brow(&'static str),
}

const PARTS: [Part; 5] =
    [Part::Lid, Part::Lash, Part::Heavy, Part::HeavyLash, Part::Smile];

/// A lid still waiting for the iris mesh it is shaped from.
#[derive(Component)]
pub(crate) struct Unshaped {
    key: &'static str,
    iris: Handle<Mesh>,
    part: Part,
}

/// The meshes of a design, in the order of `PARTS`.
#[derive(Resource, Default)]
pub(crate) struct Lids(HashMap<&'static str, ([Handle<Mesh>; 5], f32)>);

/// Hang the lid and lash of resident `id` on their iris primitive.
pub(crate) fn spawn(
    eye: &mut ChildSpawnerCommands,
    id: usize,
    key: &'static str,
    iris: &Handle<Mesh>,
    skin: &Handle<StandardMaterial>,
    ink: &Handle<StandardMaterial>,
) {
    for part in PARTS {
        let material = match part {
            Part::Lid | Part::Heavy => skin,
            _ => ink,
        };
        eye.spawn((
            Lid(id, part),
            Unshaped {
                key,
                iris: iris.clone(),
                part,
            },
            MeshMaterial3d(material.clone()),
            Transform::IDENTITY,
            Visibility::Hidden,
            NotShadowCaster,
        ));
    }
}

/// How the iris lens grows into the lid: across, up and out of the face.
const LID: [f32; 3] = [1.85, 1.52, 1.7];
/// The lash line: as wide as the lid where it lies, thin, and proud of it.
const LASH: [f32; 3] = [1.7, 0.11, 1.95];
/// How far under the middle of the eye the lash lies, in iris heights, and
/// how much its ends rise.
const LASH_DROP: f32 = 0.42;
const LASH_CURVE: f32 = 0.3;

/// The smiling lash: how far its ends lie under the middle of the eye and
/// how far its crown rises over them, in iris heights.
const SMILE_DROP: f32 = 0.5;
const SMILE_ARCH: f32 = 0.85;

/// The generator gives each pair its own primitive. Humans recolour
/// this primitive to match their hair when dressed.
pub(crate) fn brow_tint(key: &str) -> Option<u32> {
    Some(match key {
        "wolf" => 0x8f989d,
        "fox" => 0x8a3c1e,
        "lynx" => 0x6e5335,
        key if super::is_human(key) => 0x30241f,
        "wolf-b" => 0x5a3d2c,
        "wolf-c" => 0x22242a,
        "fox-b" => 0x1d1a1d,
        "fox-c" => 0x394154,
        "lynx-b" => 0x55545c,
        "lynx-c" => 0xb9a48a,
        "otter" => 0x34231d,
        "seal" => 0xe1e4da,
        _ => return None,
    })
}

/// How much of the closed lid's height the heavy lid keeps, from the top.
const HEAVY: f32 = 0.42;

/// Lid and lash positions from the iris vertices of both eyes.
#[cfg(test)]
fn closed(positions: &[[f32; 3]], normals: &[[f32; 3]]) -> (Vec<[f32; 3]>, Vec<[f32; 3]>) {
    let [lid, lash, ..] = lids(positions, normals).0;
    (lid, lash)
}

/// Closed lid, its lash, heavy lid, its lash and the smiling lash
/// from the iris vertices, and the height of the iris.
fn lids(positions: &[[f32; 3]], _normals: &[[f32; 3]]) -> ([Vec<[f32; 3]>; 5], f32) {
    let mut lid = positions.to_vec();
    let mut lash = positions.to_vec();
    let mut heavy = positions.to_vec();
    let mut heavy_lash = positions.to_vec();
    let mut smile = positions.to_vec();
    let mut height = 0.;
    for side in [-1., 1.] {
        let own: Vec<usize> = (0..positions.len())
            .filter(|i| positions[*i][0] * side > 0.)
            .collect();
        if own.is_empty() {
            continue;
        }
        let sum = |of: &[[f32; 3]]| own.iter().map(|i| Vec3::from_array(of[*i])).sum::<Vec3>();
        let centre = sum(positions) / own.len() as f32;
        let out = thin(own.iter().map(|i| Vec3::from_array(positions[*i]) - centre));
        let up = (Vec3::Y - out * out.y).try_normalize().unwrap_or(Vec3::Y);
        let across = up.cross(out);
        let part = |i: usize| {
            let d = Vec3::from_array(positions[i]) - centre;
            Vec3::new(d.dot(across), d.dot(up), d.dot(out))
        };
        let reach = |axis: usize| own.iter().map(|i| part(*i)[axis].abs()).fold(1e-4, f32::max);
        let (wide, tall) = (reach(0), reach(1));
        let proud = own.iter().map(|i| part(*i).z).fold(0., f32::max);
        height = tall;
        // The heavy lid is the closed one pressed up against its top edge,
        // and its lower edge stands as proud of the eye as its middle.
        let (top, front) = (tall * LID[1], proud * LID[2]);
        let edge = |x: f32| {
            let round = (1. - (x / (wide * LID[0])).powi(2)).max(0.).sqrt();
            top - HEAVY * top * (1. + round)
        };
        for &i in &own {
            let d = part(i);
            let put = |v: Vec3| (centre + across * v.x + up * v.y + out * v.z).to_array();
            lid[i] = put(d * Vec3::from_array(LID));
            let bend = LASH_CURVE * tall * ((d.x / wide).powi(2) - 0.5);
            lash[i] = put(d * Vec3::from_array(LASH) + Vec3::Y * (bend - LASH_DROP * tall));
            let arch = SMILE_ARCH * tall * (1. - (d.x / wide).powi(2));
            smile[i] = put(d * Vec3::from_array(LASH) + Vec3::Y * (arch - SMILE_DROP * tall));
            let full = d * Vec3::from_array(LID);
            let low = ((top - full.y) / (2. * top)).clamp(0., 1.);
            heavy[i] = put(Vec3::new(
                full.x,
                top - (top - full.y) * HEAVY,
                full.z + (front - full.z) * low,
            ));
            let line = d * Vec3::from_array(LASH);
            heavy_lash[i] = put(Vec3::new(
                line.x,
                edge(line.x) + line.y,
                line.z.max(front * 1.04),
            ));
        }
    }
    ([lid, lash, heavy, heavy_lash, smile], height)
}

/// The way an eye faces: the axis its lens is thinnest along, out of the
/// face. The lens is closed, so its normals cancel and cannot tell.
fn thin(points: impl Iterator<Item = Vec3>) -> Vec3 {
    let spread = points.fold(Mat3::ZERO, |m, d| m + Mat3::from_cols(d * d.x, d * d.y, d * d.z));
    let trace = spread.x_axis.x + spread.y_axis.y + spread.z_axis.z;
    // The least spread is the greatest of what is left of the trace.
    let rest = Mat3::from_diagonal(Vec3::splat(trace)) - spread;
    let mut out = Vec3::new(0.05, -0.05, 1.);
    for _ in 0..80 {
        out = (rest * out).try_normalize().unwrap_or(Vec3::Z);
    }
    if out.z < 0. { -out } else { out }
}

// These eyes wrap around the skull. Widening the lens in its tangent
// plane would leave the corners floating and the glint poking through.
// Use the same skull and eye coordinates as face() in blender-coast.py.
fn coastal_lids(key: &str, r: f32, positions: &[[f32; 3]]) -> ([Vec<[f32; 3]>; 5], f32) {
    let (w, h) = if key == "seal" { (0.272, 0.303) } else { (0.253, 0.246) };
    let mut parts = std::array::from_fn(|_| Vec::with_capacity(positions.len()));
    for &[x, y, _] in positions {
        let side = x.signum();
        let u = ((x / r - side * 0.456) / w + side * 0.10) / 0.83;
        let v = ((y / r - 0.904) / h - side * u * 0.087 + 0.02) / 0.96;
        let point = |a: f32, b: f32, lash: f32| {
            let x = side * 0.456 + a * w;
            let y = 0.074 + b * h;
            let skull = 0.96 * (1. - x * x - (y / 0.93).powi(2)).max(0.).sqrt();
            let depth = 0.145 - 0.066 * (a * a + b * b) + lash;
            [r * x, r * (0.83 + y), 0.015 + r * (skull + depth)]
        };
        let curve = 0.31 * u * u;
        parts[0].push(point(1.34 * u, 1.37 * v, 0.));
        parts[1].push(point(1.15 * u, 0.11 * v - 0.35 + curve, 0.022));
        parts[2].push(point(1.34 * u, 0.65 * v + 0.72, 0.));
        parts[3].push(point(1.09 * u, 0.10 * v + 0.07 + curve, 0.022));
        parts[4].push(point(1.07 * u, 0.11 * v + 0.26 - 1.55 * curve, 0.022));
    }
    (parts, r * h)
}

fn shaped(key: &str, source: &Mesh) -> Option<([Mesh; 5], f32)> {
    let positions = source.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?;
    let normals = source
        .attribute(Mesh::ATTRIBUTE_NORMAL)
        .and_then(VertexAttributeValues::as_float3)?;
    let order: Vec<u32> = match source.indices() {
        Some(indices) => indices.iter().map(|i| i as u32).collect(),
        None => (0..positions.len() as u32).collect(),
    };
    let mesh = |at: Vec<[f32; 3]>| {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals.to_vec())
            .with_inserted_indices(Indices::U32(order.clone()))
    };
    let (parts, tall) = match super::coast_radius(key) {
        Some(r) => coastal_lids(key, r, positions),
        None => lids(positions, normals),
    };
    Some((parts.map(mesh), tall))
}

/// Give each waiting lid its mesh once the iris it copies has loaded.
pub(crate) fn shape(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut lids: ResMut<Lids>,
    waiting: Query<(Entity, &Unshaped)>,
) {
    for (entity, wait) in &waiting {
        let (set, _) = match lids.0.get(wait.key) {
            Some(set) => set.clone(),
            None => {
                let Some(source) = meshes.get(&wait.iris) else {
                    continue;
                };
                let Some((made, tall)) = shaped(wait.key, source) else {
                    commands.entity(entity).remove::<Unshaped>();
                    continue;
                };
                let set = (made.map(|mesh| meshes.add(mesh)), tall);
                lids.0.insert(wait.key, set.clone());
                set
            }
        };
        let mesh = set[PARTS.iter().position(|p| *p == wait.part).unwrap_or(0)].clone();
        commands
            .entity(entity)
            .insert(Mesh3d(mesh))
            .remove::<Unshaped>();
    }
}

/// How long a blink keeps the eye shut, in real seconds.
const BLINK: f32 = 0.13;

/// Whether resident `id` has their eyes shut at real time `seconds`. A
/// drowsy blink is slow. `cue` is what the lines on screen say of them
/// (see mouth::cue): someone listening holds the gaze and blinks less often.
fn shut(act: Act, drowsy: bool, seconds: f32, id: usize, cue: Option<bool>) -> bool {
    if act == Act::Sleep {
        return true;
    }
    // Everyone blinks at their own pace, and not in step.
    let every = 2.9 + 0.47 * (id % 7) as f32;
    let every = if cue == Some(false) { every * LISTEN_HOLD } else { every };
    let long = if drowsy { 2.4 * BLINK } else { BLINK };
    (seconds + id as f32 * 1.37).rem_euclid(every) < long
}

/// How much longer a listener goes between blinks.
const LISTEN_HOLD: f32 = 1.7;

/// How long the blink lasts that someone starts their own line with.
const TURN_BLINK: f32 = 0.17;

/// When each resident last began a line of their own: whether they are
/// speaking now, and the real time the line began.
#[derive(Default)]
pub(crate) struct Turns(HashMap<usize, (bool, f32)>);

impl Turns {
    /// Notes the cue of resident `id` at `now` and says whether they are in
    /// the blink that opens a line: people blink as they take their turn.
    fn opening(&mut self, id: usize, cue: Option<bool>, now: f32) -> bool {
        let speaking = cue == Some(true);
        let entry = self.0.entry(id).or_insert((false, f32::MIN));
        if speaking && !entry.0 {
            entry.1 = now;
        }
        entry.0 = speaking;
        speaking && now - entry.1 < TURN_BLINK
    }
}

/// How long the brows stay up at the start of a line of one's own.
const BROW_HOLD: f32 = 0.7;

impl Turns {
    /// How long resident `id` has been at their line, or for ever if silent.
    fn since(&self, id: usize, now: f32) -> f32 {
        match self.0.get(&id) {
            Some((true, began)) => now - began,
            _ => f32::MAX,
        }
    }
}

/// How long eyes stay shut in a smile, in real seconds.
const SMILE: f32 = 1.5;

/// Whether a pleased resident `id` is smiling with their eyes at real time
/// `seconds`: a spell now and then, each at their own pace.
pub(crate) fn smiling(seconds: f32, id: usize) -> bool {
    let every = 6.1 + 0.83 * (id % 5) as f32;
    (seconds + id as f32 * 2.71).rem_euclid(every) < SMILE
}

/// Whether `part` shows on a face.
fn shows(part: Part, closed: bool, drowsy: bool, smile: bool) -> bool {
    match part {
        Part::Lid => closed || smile,
        Part::Lash => closed && !smile,
        // The heavy lid gives way to the closed one for a blink, a smile
        // and for sleep.
        Part::Heavy | Part::HeavyLash => drowsy && !closed && !smile,
        Part::Smile => smile,
        Part::Brow(_) => true,
    }
}

/// How high the brows of a face sit over their rest, in iris heights: up as
/// a line of one's own begins and a little for as long as one speaks or
/// smiles, a touch up to listen, and low over tired or sleeping eyes.
fn brow(act: Act, drowsy: bool, smile: bool, cue: Option<bool>, opening: bool) -> f32 {
    if act == Act::Sleep {
        return -0.22;
    }
    let talk = match cue {
        Some(true) if opening => 0.45,
        Some(true) => 0.16,
        Some(false) => 0.08,
        None => 0.,
    };
    talk + if smile { 0.25 } else { 0. } - if drowsy { 0.3 } else { 0. }
}

/// How fast a brow goes to where the face wants it, per second.
const BROW_EASE: f32 = 9.;

pub(crate) fn blink(
    feed: Res<Feed>,
    time: Res<Time<Real>>,
    mut contexts: bevy_egui::EguiContexts,
    mut turns: Local<Turns>,
    shapes: Res<Lids>,
    mut lids: Query<(&Lid, &mut Visibility, &mut Transform)>,
) {
    let now = time.elapsed_secs();
    let ease = (BROW_EASE * time.delta_secs()).min(1.);
    let ctx = contexts.ctx_mut().ok();
    for (&Lid(id, part), mut visibility, mut transform) in &mut lids {
        let Some(pose) = feed.view.poses.get(id) else {
            continue;
        };
        let cue = (pose.act == Act::Talk)
            .then(|| ctx.as_deref().and_then(|ctx| super::mouth::cue(ctx, id, pose.partner)))
            .flatten();
        let opening = turns.opening(id, cue, now);
        let closed = shut(pose.act, pose.drowsy, now, id, cue) || opening;
        let smile = pose.pleased && pose.act != Act::Sleep && smiling(now, id);
        if let Part::Brow(key) = part {
            let Some(&(_, tall)) = shapes.0.get(key) else { continue };
            // The brow stays up a while after the blink that opens a line.
            let up = turns.since(id, now) < BROW_HOLD;
            let (_, lift) = super::brows::expression(pose.act, pose.spirits);
            let want = (brow(pose.act, pose.drowsy, smile, cue, opening || up) + lift) * tall;
            let y = transform.translation.y;
            if (want - y).abs() > 1e-6 {
                transform.translation.y = y + (want - y) * ease;
            }
        }
        let want = if shows(part, closed, pose.drowsy, smile) {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != want {
            *visibility = want;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cast::{DESIGNS, Paint, Role};

    #[test]
    fn every_generated_design_has_one_iris_on_its_head() {
        for design in DESIGNS {
            let Some(colour) = iris(design.key) else {
                continue;
            };
            let head = design.parts.iter().find(|p| p.role == Role::Head).unwrap();
            let count = head.paint.iter().filter(|p| **p == Paint::Hex(colour)).count();
            assert_eq!(count, 1, "{}", design.key);
            assert!(crate::cast::skin::applies(design.key));
        }
        assert!(iris("tanny").is_none());
    }

    /// A flat lens facing +Z at each eye, like the modelled iris.
    fn lens() -> (Vec<[f32; 3]>, Vec<[f32; 3]>) {
        let mut at = Vec::new();
        for side in [-1., 1.] {
            for i in 0..24 {
                let a = i as f32 / 24. * std::f32::consts::TAU;
                for (ring, z) in [(1., 0.), (0.6, 0.008), (0., 0.012)] {
                    at.push([side * 0.08 + 0.03 * ring * a.cos(), 0.1 + 0.035 * ring * a.sin(), 0.2 + z]);
                }
            }
        }
        let normals = vec![[0., 0., 1.]; at.len()];
        (at, normals)
    }

    #[test]
    fn a_closed_lid_covers_the_eye_and_the_lash_lies_low_across_it() {
        let (at, normals) = lens();
        let (lid, lash) = closed(&at, &normals);
        let span = |of: &[[f32; 3]], axis: usize, right: bool| {
            let side = of.iter().filter(|p| (p[0] > 0.) == right);
            let (low, high) = side.fold((f32::MAX, f32::MIN), |(l, h), p| (l.min(p[axis]), h.max(p[axis])));
            (low, high)
        };
        for right in [false, true] {
            let x = if right { 0.08 } else { -0.08 };
            // The white of the eye is 1 / 0.7 as wide as the iris.
            let (l, h) = span(&lid, 0, right);
            assert!(l < x - 0.03 / 0.7 && h > x + 0.03 / 0.7);
            let (l, h) = span(&lid, 1, right);
            assert!(l < 0.1 - 0.035 / 0.74 && h > 0.1 + 0.035 / 0.74);
            // Proud of the highlight, which is 1.25 as deep as the iris.
            assert!(span(&lid, 2, right).1 > 0.2 + 0.012 * 1.25);
            let (low, high) = span(&lash, 1, right);
            assert!(high < 0.1 && high - low < 0.03, "{low} {high}");
            assert!(span(&lash, 2, right).1 > span(&lid, 2, right).1);
            let (l, h) = span(&lash, 0, right);
            assert!(h - l > 0.09);
        }
        // Nothing crosses to the other eye.
        assert!(lid.iter().zip(&at).all(|(a, b)| a[0] * b[0] > 0.));
    }

    #[test]
    fn a_heavy_lid_hangs_over_the_top_of_the_eye_only() {
        let (at, normals) = lens();
        let [lid, _, heavy, line, ..] = lids(&at, &normals).0;
        let bounds = |of: &[[f32; 3]], axis: usize| {
            of.iter()
                .filter(|p| p[0] > 0.)
                .fold((f32::MAX, f32::MIN), |(l, h), p| (l.min(p[axis]), h.max(p[axis])))
        };
        // Same top and width as the closed lid, but it stops above the
        // middle of the iris and leaves the pupil free.
        assert!((bounds(&heavy, 1).1 - bounds(&lid, 1).1).abs() < 1e-5);
        assert_eq!(bounds(&heavy, 0), bounds(&lid, 0));
        let low = bounds(&heavy, 1).0;
        assert!(low > 0.1 && low < 0.1 + 0.035 * 0.5, "{low}");
        // Its lower edge is proud of the highlight, and the lash runs along it.
        let edge = heavy.iter().filter(|p| p[0] > 0. && p[1] < low + 0.002);
        assert!(edge.fold(f32::MAX, |z, p| z.min(p[2])) > 0.2 + 0.012 * 1.25);
        let (l, h) = bounds(&line, 1);
        assert!(l > low - 0.006 && h < bounds(&lid, 1).1, "{l} {h}");
        assert!(bounds(&line, 2).0 > bounds(&heavy, 2).1);
        // A drowsy blink lasts longer.
        let count =
            |drowsy| (0..20_000).filter(|s| shut(Act::Wait, drowsy, *s as f32 * 0.01, 5, None)).count();
        assert!(count(true) > 2 * count(false));
    }

    #[test]
    fn a_closed_lens_turned_on_the_skull_still_knows_which_way_it_faces() {
        // A whole ellipsoid, as modelled: thin along a normal that leans
        // outward and down. Its normals sum to nothing.
        let out = Vec3::new(0.35, -0.3, 0.89).normalize();
        let up = (Vec3::Y - out * out.y).normalize();
        let across = up.cross(out);
        let mut points = Vec::new();
        for ring in 0..=6 {
            let tilt = ring as f32 / 6. * std::f32::consts::PI;
            for step in 0..10 {
                let turn = step as f32 / 10. * std::f32::consts::TAU;
                points.push(
                    across * 0.026 * tilt.sin() * turn.cos()
                        + out * 0.02 * tilt.sin() * turn.sin()
                        + up * 0.03 * tilt.cos(),
                );
            }
        }
        assert!(thin(points.iter().copied()).dot(out) > 0.999);
        // The heavy lid of such an eye stands proud of it down to its edge.
        let at: Vec<[f32; 3]> = points.iter().map(|p| (*p + Vec3::new(0.08, 0.1, 0.2)).to_array()).collect();
        let normals: Vec<[f32; 3]> = points.iter().map(|p| p.normalize().to_array()).collect();
        let [_, _, heavy, ..] = lids(&at, &normals).0;
        let centre = Vec3::new(0.08, 0.1, 0.2);
        let edge = heavy
            .iter()
            .map(|p| Vec3::from_array(*p) - centre)
            .min_by(|a, b| a.dot(up).total_cmp(&b.dot(up)))
            .unwrap();
        assert!(edge.dot(out) > 0.02 * 1.5, "{}", edge.dot(out));
    }

    #[test]
    fn smiling_eyes_shut_under_an_arch_for_a_spell_now_and_then() {
        let (at, normals) = lens();
        let [lid, lash, _, _, smile] = lids(&at, &normals).0;
        let right = |of: &[[f32; 3]]| -> Vec<[f32; 3]> {
            of.iter().filter(|p| p[0] > 0.).copied().collect()
        };
        let (smile, lash, lid) = (right(&smile), right(&lash), right(&lid));
        // The crown of the arch is over the middle of the eye and its ends
        // hang below it: the other way up from the sleeping lash.
        let height = |of: &[[f32; 3]], inner: bool| {
            let part = of.iter().filter(|p| ((p[0] - 0.08).abs() < 0.012) == inner);
            let (sum, n) = part.fold((0., 0.), |(s, n), p| (s + p[1], n + 1.));
            sum / n
        };
        assert!(height(&smile, true) > 0.1 && height(&smile, true) > height(&smile, false) + 0.01);
        assert!(height(&lash, true) < height(&lash, false));
        // It lies on the closed lid, proud of it, and inside its outline.
        let most = |of: &[[f32; 3]], axis: usize| of.iter().map(|p| p[axis]).fold(f32::MIN, f32::max);
        let least = |of: &[[f32; 3]], axis: usize| of.iter().map(|p| p[axis]).fold(f32::MAX, f32::min);
        assert!(most(&smile, 2) > most(&lid, 2));
        assert!(most(&smile, 1) < most(&lid, 1) && least(&smile, 1) > least(&lid, 1));
        // The lid shows under one lash or the other, never both, and a
        // smile takes the heavy lid's place.
        for (closed, drowsy, smile) in [(false, true, true), (true, false, true), (true, true, false)] {
            assert!(shows(Part::Lid, closed, drowsy, smile));
            assert!(shows(Part::Lash, closed, drowsy, smile) != shows(Part::Smile, closed, drowsy, smile));
            assert!(!shows(Part::Heavy, closed, drowsy, smile));
        }
        assert!(shows(Part::Heavy, false, true, false) && !shows(Part::Lid, false, true, false));
        // A fifth to a quarter of the time, in spells of about SMILE.
        for id in 0..40 {
            let on = (0..20_000).filter(|s| smiling(*s as f32 * 0.01, id)).count() as f32 / 20_000.;
            assert!((0.14..0.26).contains(&on), "{id}: {on}");
        }
    }

    #[test]
    fn shut_human_and_coastal_lids_hide_the_eye_highlights() {
        for key in ["otter", "seal", "human", "human-b", "human-c", "human-d"] {
            let design = DESIGNS.iter().find(|d| d.key == key).unwrap();
            let head = design.parts.iter().find(|p| p.role == Role::Head).unwrap();
            let glb = gltf::Gltf::open(format!("assets/{}", crate::cast::path(key))).unwrap();
            let model = glb.meshes().nth(head.mesh).unwrap();
            let primitive = |colour| {
                let i = head.paint.iter().position(|p| *p == Paint::Hex(colour)).unwrap();
                model.primitives().nth(i).unwrap()
            };
            let eye = primitive(iris(key).unwrap());
            let reader = eye.reader(|_| glb.blob.as_deref());
            let points: Vec<_> = reader.read_positions().unwrap().collect();
            let order: Vec<_> = reader.read_indices().unwrap().into_u32().collect();
            let (lid, white, bottom) = match crate::cast::coast_radius(key) {
                Some(r) => (coastal_lids(key, r, &points).0[0].clone(), primitive(0xfff6df), 0.9 * r),
                None => (closed(&points, &[]).0, primitive(0xfff7e4), 0.),
            };
            let reader = white.reader(|_| glb.blob.as_deref());
            // The seal also uses white for whiskers, below the eyes.
            let mut checked = 0;
            for p in reader.read_positions().unwrap().filter(|p| p[1] > bottom) {
                let ray = Ray3d::new(Vec3::from(p), Dir3::Z);
                assert!(order.chunks_exact(3).any(|f| {
                    let tri = std::array::from_fn(|i| Vec3::from(lid[f[i] as usize]));
                    crate::scene_pick::triangle(ray, tri).is_some()
                }), "{key} {p:?}");
                checked += 1;
            }
            assert!(checked > 0);
        }
    }

    #[test]
    fn shipped_brows_move_without_hair_or_ears() {
        for design in DESIGNS.iter().filter(|d| iris(d.key).is_some()) {
            let key = design.key;
            let head = design.parts.iter().find(|p| p.role == Role::Head).unwrap();
            let glb = gltf::Gltf::open(format!("assets/{}", crate::cast::path(key))).unwrap();
            let model = glb.meshes().nth(head.mesh).unwrap();
            let bounds = |tint| {
                let paint = Paint::Hex(tint);
                let index = head.paint.iter().position(|p| *p == paint).unwrap();
                let prim = model.primitives().nth(index).unwrap();
                prim.bounding_box()
            };
            let eyes = bounds(iris(key).unwrap());
            let line = bounds(brow_tint(key).unwrap());
            let height = eyes.max[1] - eyes.min[1];
            let centre = (eyes.min[1] + eyes.max[1]) * 0.5;
            // A narrow strip above both eyes, entirely on the front of
            // the head. A shared hair or ear material extends behind them.
            assert!(line.min[0] < eyes.min[0] && line.max[0] > eyes.max[0], "{key}");
            assert!(line.min[1] > centre && line.max[1] - line.min[1] < height, "{key}");
            if crate::cast::is_human(key) {
                // These brows follow the forehead around the temples. Check
                // their distance from the actual skin at every vertex.
                let primitive = |paint| {
                    let i = head.paint.iter().position(|p| *p == paint).unwrap();
                    model.primitives().nth(i).unwrap()
                };
                let skin = primitive(Paint::Slot(crate::figure::Slot::Body));
                let reader = skin.reader(|_| glb.blob.as_deref());
                let points: Vec<_> = reader.read_positions().unwrap().map(Vec3::from).collect();
                let order: Vec<_> = reader.read_indices().unwrap().into_u32().collect();
                let brow = primitive(Paint::Hex(brow_tint(key).unwrap()));
                for p in brow.reader(|_| glb.blob.as_deref()).read_positions().unwrap() {
                    let ray = Ray3d::new(Vec3::from(p) + Vec3::Z * 0.1, Dir3::NEG_Z);
                    let depth = order.chunks_exact(3).filter_map(|f| {
                        let tri = std::array::from_fn(|i| points[f[i] as usize]);
                        crate::scene_pick::triangle(ray, tri)
                    }).fold(f32::INFINITY, f32::min);
                    assert!((depth - 0.1).abs() < 0.018, "{key} {p:?} {depth}");
                }
                continue;
            }
            // The round coastal heads curve back above the eyes. Their
            // outer brow tips lie behind the iris but forward of half a radius.
            // A drawn iris is a thin sheet on the face: a brow that wraps
            // onto the temple may end a little behind it.
            let back = crate::cast::coast_radius(key).map_or(eyes.min[2] - 0.03, |r| r * 0.5);
            assert!(line.min[2] > back, "{key}");
        }
    }

    #[test]
    fn a_brow_lies_over_each_eye_and_moves_with_the_face() {
        let (at, normals) = lens();
        let (_, tall) = lids(&at, &normals);
        assert!((tall - 0.035).abs() < 1e-4);
        // Up into a line, a little up while speaking, low when worn out.
        let rest = brow(Act::Wait, false, false, None, false);
        assert_eq!(rest, 0.);
        let speaking = brow(Act::Talk, false, false, Some(true), false);
        assert!(brow(Act::Talk, false, false, Some(true), true) > speaking + 0.2);
        assert!(speaking > brow(Act::Talk, false, false, Some(false), false));
        assert!(brow(Act::Talk, false, false, Some(false), false) > rest);
        assert!(brow(Act::Wait, true, false, None, false) < -0.2);
        assert!(brow(Act::Sleep, false, false, None, false) < -0.2);
        assert!(brow(Act::Wait, false, true, None, false) > 0.2);
        let mut turns = Turns::default();
        turns.opening(5, Some(true), 3.);
        assert!(turns.since(5, 3.4) < BROW_HOLD && turns.since(5, 4.) > BROW_HOLD);
        assert_eq!(turns.since(6, 4.), f32::MAX);
    }

    #[test]
    fn sleepers_keep_their_eyes_shut_and_the_awake_only_blink() {
        for id in 0..40 {
            let samples = 20_000;
            let closed = (0..samples)
                .filter(|s| shut(Act::Wait, false, *s as f32 * 0.01, id, None))
                .count() as f32
                / samples as f32;
            assert!((0.015..0.06).contains(&closed), "{id}: {closed}");
            assert!((0..100).all(|s| shut(Act::Sleep, false, s as f32, id, None)));
        }
        // Two neighbours do not blink together all the time.
        let together = (0..20_000)
            .filter(|s| shut(Act::Wait, false, *s as f32 * 0.01, 3, None) && shut(Act::Wait, false, *s as f32 * 0.01, 4, None))
            .count();
        assert!(together < 200);
    }

    #[test]
    fn a_listener_holds_the_gaze_and_a_speaker_blinks_into_the_line() {
        let share = |cue| {
            (0..40_000).filter(|s| shut(Act::Talk, false, *s as f32 * 0.01, 5, cue)).count()
        };
        // Listening, the eyes are shut clearly less of the time.
        assert!(share(Some(false)) * 3 < share(Some(true)) * 2);
        assert_eq!(share(Some(true)), share(None));
        // A line of one's own opens with one short blink, and only once.
        let mut turns = Turns::default();
        assert!(!turns.opening(5, Some(false), 10.));
        assert!(turns.opening(5, Some(true), 10.2));
        assert!(turns.opening(5, Some(true), 10.3));
        assert!(!turns.opening(5, Some(true), 10.5));
        assert!(!turns.opening(5, Some(false), 12.));
        assert!(!turns.opening(5, None, 12.1));
        assert!(turns.opening(5, Some(true), 14.));
        // The partner, who only listens, does not blink with them.
        assert!(!turns.opening(6, Some(false), 14.));
    }
}
