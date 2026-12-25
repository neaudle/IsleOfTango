//! Eyelids for the generated cast. The modelled eyes are always open, so a
//! closed lid and its lash line are made here from the iris of each design
//! once its mesh has loaded: the same lens, grown to cover the whole eye.
//! They hang on the iris primitive, are hidden while the eye is open, and
//! show for a blink now and then and for as long as the resident sleeps.
//! A second, heavy lid hangs over the top of the eye of someone worn out.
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
        "lynx" => 0x8fb04a,
        "lynx-b" => 0xe6c23c,
        "lynx-c" => 0x4f9fd0,
        _ => return None,
    })
}

/// A lid (or its lash line) of resident `.0`: the closed one, or with `.1`
/// the heavy one of a tired face.
#[derive(Component)]
pub(crate) struct Lid(pub usize, pub bool);

/// A lid still waiting for the iris mesh it is shaped from.
#[derive(Component)]
pub(crate) struct Unshaped {
    key: &'static str,
    iris: Handle<Mesh>,
    lash: bool,
    heavy: bool,
}

/// Lid, lash, heavy lid and heavy lash meshes by design.
#[derive(Resource, Default)]
pub(crate) struct Lids(HashMap<&'static str, [Handle<Mesh>; 4]>);

/// Hang the lid and lash of resident `id` on their iris primitive.
pub(crate) fn spawn(
    eye: &mut ChildSpawnerCommands,
    id: usize,
    key: &'static str,
    iris: &Handle<Mesh>,
    skin: &Handle<StandardMaterial>,
    ink: &Handle<StandardMaterial>,
) {
    for (lash, heavy, material) in [
        (false, false, skin),
        (true, false, ink),
        (false, true, skin),
        (true, true, ink),
    ] {
        eye.spawn((
            Lid(id, heavy),
            Unshaped {
                key,
                iris: iris.clone(),
                lash,
                heavy,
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

/// How much of the closed lid's height the heavy lid keeps, from the top.
const HEAVY: f32 = 0.42;

/// Lid and lash positions from the iris vertices of both eyes.
#[cfg(test)]
fn closed(positions: &[[f32; 3]], normals: &[[f32; 3]]) -> (Vec<[f32; 3]>, Vec<[f32; 3]>) {
    let [lid, lash, _, _] = lids(positions, normals);
    (lid, lash)
}

/// Closed lid, its lash, heavy lid and its lash from the iris vertices.
fn lids(positions: &[[f32; 3]], normals: &[[f32; 3]]) -> [Vec<[f32; 3]>; 4] {
    let mut lid = positions.to_vec();
    let mut lash = positions.to_vec();
    let mut heavy = positions.to_vec();
    let mut heavy_lash = positions.to_vec();
    for side in [-1., 1.] {
        let own: Vec<usize> = (0..positions.len())
            .filter(|i| positions[*i][0] * side > 0.)
            .collect();
        if own.is_empty() {
            continue;
        }
        let sum = |of: &[[f32; 3]]| own.iter().map(|i| Vec3::from_array(of[*i])).sum::<Vec3>();
        let centre = sum(positions) / own.len() as f32;
        let out = sum(normals).try_normalize().unwrap_or(Vec3::Z);
        let up = (Vec3::Y - out * out.y).try_normalize().unwrap_or(Vec3::Y);
        let across = up.cross(out);
        let part = |i: usize| {
            let d = Vec3::from_array(positions[i]) - centre;
            Vec3::new(d.dot(across), d.dot(up), d.dot(out))
        };
        let reach = |axis: usize| own.iter().map(|i| part(*i)[axis].abs()).fold(1e-4, f32::max);
        let (wide, tall) = (reach(0), reach(1));
        let proud = own.iter().map(|i| part(*i).z).fold(0., f32::max);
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
    [lid, lash, heavy, heavy_lash]
}

fn shaped(source: &Mesh) -> Option<[Mesh; 4]> {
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
    Some(lids(positions, normals).map(mesh))
}

/// Give each waiting lid its mesh once the iris it copies has loaded.
pub(crate) fn shape(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut lids: ResMut<Lids>,
    waiting: Query<(Entity, &Unshaped)>,
) {
    for (entity, wait) in &waiting {
        let set = match lids.0.get(wait.key) {
            Some(set) => set.clone(),
            None => {
                let Some(source) = meshes.get(&wait.iris) else {
                    continue;
                };
                let Some(made) = shaped(source) else {
                    commands.entity(entity).remove::<Unshaped>();
                    continue;
                };
                let set = made.map(|mesh| meshes.add(mesh));
                lids.0.insert(wait.key, set.clone());
                set
            }
        };
        let mesh = set[wait.heavy as usize * 2 + wait.lash as usize].clone();
        commands
            .entity(entity)
            .insert(Mesh3d(mesh))
            .remove::<Unshaped>();
    }
}

/// How long a blink keeps the eye shut, in real seconds.
const BLINK: f32 = 0.13;

/// Whether resident `id` has their eyes shut at real time `seconds`. A
/// drowsy blink is slow.
fn shut(act: Act, drowsy: bool, seconds: f32, id: usize) -> bool {
    if act == Act::Sleep {
        return true;
    }
    // Everyone blinks at their own pace, and not in step.
    let every = 2.9 + 0.47 * (id % 7) as f32;
    let long = if drowsy { 2.4 * BLINK } else { BLINK };
    (seconds + id as f32 * 1.37).rem_euclid(every) < long
}

pub(crate) fn blink(
    feed: Res<Feed>,
    time: Res<Time<Real>>,
    mut lids: Query<(&Lid, &mut Visibility)>,
) {
    let now = time.elapsed_secs();
    for (&Lid(id, heavy), mut visibility) in &mut lids {
        let Some(pose) = feed.view.poses.get(id) else {
            continue;
        };
        // The heavy lid gives way to the closed one for a blink and for sleep.
        let closed = shut(pose.act, pose.drowsy, now, id);
        let show = if heavy { pose.drowsy && !closed } else { closed };
        let want = if show {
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
        let [lid, _, heavy, line] = lids(&at, &normals);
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
            |drowsy| (0..20_000).filter(|s| shut(Act::Wait, drowsy, *s as f32 * 0.01, 5)).count();
        assert!(count(true) > 2 * count(false));
    }

    #[test]
    fn sleepers_keep_their_eyes_shut_and_the_awake_only_blink() {
        for id in 0..40 {
            let samples = 20_000;
            let closed = (0..samples)
                .filter(|s| shut(Act::Wait, false, *s as f32 * 0.01, id))
                .count() as f32
                / samples as f32;
            assert!((0.015..0.06).contains(&closed), "{id}: {closed}");
            assert!((0..100).all(|s| shut(Act::Sleep, false, s as f32, id)));
        }
        // Two neighbours do not blink together all the time.
        let together = (0..20_000)
            .filter(|s| shut(Act::Wait, false, *s as f32 * 0.01, 3) && shut(Act::Wait, false, *s as f32 * 0.01, 4))
            .count();
        assert!(together < 200);
    }
}
