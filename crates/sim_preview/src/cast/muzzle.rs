//! Draw lips directly on the curved snout. A flat mouth would disappear
//! into the cheeks in profile. Sample rays from inside the muzzle for
//! each aperture, sharing the finished meshes across residents.
use super::{Paint, Piece, Slot, mouth::Mouth};
use bevy::{
    asset::RenderAssetUsages,
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};
use std::collections::{HashMap, hash_map::Entry};

#[derive(Component)]
pub(crate) struct Muzzle {
    key: &'static str,
    fur: [Handle<Mesh>; 2],
    speech: Entity,
}

fn supported(key: &str) -> bool {
    matches!(key.split('-').next(), Some("wolf" | "fox" | "lynx"))
}

pub(super) fn spawn(
    head: &mut ChildSpawnerCommands,
    id: usize,
    key: &'static str,
    piece: &Piece,
    parts: &[(Handle<Mesh>, Handle<StandardMaterial>)],
    ink: &Handle<StandardMaterial>,
) {
    if !supported(key) {
        return;
    }
    let find = |slot| {
        piece.paint.iter().position(|p| *p == Paint::Slot(slot))
            .map(|i| parts[i].0.clone())
    };
    let (Some(body), Some(pale)) = (find(Slot::Body), find(Slot::Pale)) else {
        return;
    };
    // Read the same aperture as human lips without scaling the fitted surface.
    let speech = head.spawn((Mouth(id), Transform::IDENTITY, Visibility::Hidden)).id();
    head.spawn((
        Muzzle { key, fur: [body, pale], speech },
        MeshMaterial3d(ink.clone()),
        Transform::IDENTITY,
        NotShadowCaster,
    ));
}

const STEPS: usize = 6;
const ACROSS: usize = 32;
const DOWN: usize = 6;

fn lips(faces: &[[Vec3; 3]], origin: Vec3, cat: bool, open: f32) -> Option<Mesh> {
    let mut points = Vec::with_capacity((ACROSS + 1) * (DOWN + 1));
    let mut order = Vec::with_capacity(ACROSS * DOWN * 6);
    for i in 0..=ACROSS {
        let t = 2. * i as f32 / ACROSS as f32 - 1.;
        // Two soft lobes under the cat's nose, longer smile lines on dogs.
        let yaw = t * if cat { 1.04 } else { 1.82 };
        let arch = if cat { 0.19 * (std::f32::consts::PI * t).sin().abs() } else { 0.08 };
        let top = 0.23 + arch - 0.21 * t * t;
        let gap = 0.12 * (1. - 0.65 * t * t) + open * 0.68 * (1. - t * t).powi(2);
        for j in 0..=DOWN {
            let pitch = top + gap * j as f32 / DOWN as f32;
            let dir = Vec3::new(yaw.sin() * pitch.cos(), -pitch.sin(), yaw.cos() * pitch.cos());
            let ray = Ray3d::new(origin, Dir3::new(dir).ok()?);
            let distance = faces.iter()
                .filter_map(|face| crate::scene_pick::triangle(ray, *face))
                .min_by(f32::total_cmp)?;
            // Leave two millimetres for the chord across each facet.
            points.push(ray.get_point(distance + 0.002).to_array());
            if i > 0 && j > 0 {
                let d = points.len() as u32 - 1;
                let b = d - DOWN as u32 - 1;
                order.extend([b - 1, b, d, d, d - 1, b - 1]);
            }
        }
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
        .with_inserted_indices(Indices::U32(order));
    mesh.compute_smooth_normals();
    Some(mesh)
}

fn fit(muzzle: &Muzzle, meshes: &mut Assets<Mesh>) -> Vec<Handle<Mesh>> {
    let mut faces = Vec::new();
    for part in &muzzle.fur {
        let Ok(triangles) = meshes.get(part).unwrap().triangles() else {
            return Vec::new();
        };
        faces.extend(triangles.map(|f| f.vertices));
    }
    // Head-local coordinates. The nose pad is ink, so the furthest fur
    // vertex is the tip of the muzzle on both long and short faces.
    let tip = faces.iter().flatten().map(|v| v.z).fold(0., f32::max);
    let origin = Vec3::new(0., 0.106, tip - 0.053);
    faces.retain(|f| f.iter().any(|p| p.z > origin.z - 0.05 && p.y < 0.16));
    let cat = muzzle.key.starts_with("lynx");
    (0..=STEPS)
        .map(|s| lips(&faces, origin, cat, s as f32 / STEPS as f32).map(|m| meshes.add(m)))
        .collect::<Option<Vec<_>>>()
        .unwrap_or_default()
}

pub(crate) fn animate(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut cache: Local<HashMap<&'static str, Vec<Handle<Mesh>>>>,
    speech: Query<(&Visibility, &Transform), With<Mouth>>,
    mouths: Query<(Entity, &Muzzle, Option<&Mesh3d>)>,
) {
    for (entity, muzzle, current) in &mouths {
        if let Entry::Vacant(entry) = cache.entry(muzzle.key) {
            if !muzzle.fur.iter().all(|part| meshes.contains(part)) {
                continue;
            }
            entry.insert(fit(muzzle, &mut meshes));
        }
        let Ok((vis, pose)) = speech.get(muzzle.speech) else {
            continue;
        };
        let step = if *vis == Visibility::Hidden {
            0
        } else {
            (pose.scale.y * STEPS as f32).round() as usize
        };
        let Some(shape) = cache[muzzle.key].get(step.min(STEPS)) else {
            continue;
        };
        if current.is_none_or(|m| m.0 != *shape) {
            commands.entity(entity).insert(Mesh3d(shape.clone()));
        }
    }
}

#[test]
fn speech_fits_the_shipped_snouts() {
    use super::{DESIGNS, Role};
    for design in DESIGNS {
        let key = design.key;
        if !supported(key) {
            continue;
        }
        let head = design.parts.iter().find(|p| p.role == Role::Head).unwrap();
        let glb = gltf::Gltf::open(format!("assets/{}", super::path(key))).unwrap();
        let data = glb.blob.as_deref().unwrap();
        let model = glb.meshes().nth(head.mesh).unwrap();
        let mut meshes = Assets::default();
        let fur = [Slot::Body, Slot::Pale].map(|slot| {
            let index = head.paint.iter().position(|p| *p == Paint::Slot(slot)).unwrap();
            let primitive = model.primitives().nth(index).unwrap();
            let reader = primitive.reader(|_| Some(data));
            let points = reader.read_positions().unwrap().collect::<Vec<_>>();
            let indices = reader.read_indices().unwrap().into_u32().collect();
            meshes.add(Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
                .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
                .with_inserted_indices(Indices::U32(indices)))
        });
        let muzzle = Muzzle { key, fur, speech: Entity::PLACEHOLDER };
        let shapes = fit(&muzzle, &mut meshes);
        assert_eq!(shapes.len(), STEPS + 1, "{key}");
        let mut last = 0.;
        for (step, shape) in shapes.iter().enumerate() {
            let mesh = meshes.get(shape).unwrap();
            let points = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
            let middle = ACROSS / 2 * (DOWN + 1);
            let height = points[middle][1] - points[middle + DOWN][1];
            assert!(height > last, "{key} {step}");
            last = height;
        }
    }
}
