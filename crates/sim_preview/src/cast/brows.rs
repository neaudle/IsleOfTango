//! The two brows share a material and arrive in one mesh. Keep their
//! common lift on the parent and let each turn about its own centre.
use super::eyes::{BrowMesh, Lids};
use super::face::Faces;
use bevy::mesh::Indices;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use sim_core::Act;

#[derive(Component)]
pub(crate) struct Brow {
    id: usize,
    key: &'static str,
    /// 0 for the brow on the -x side.
    side: usize,
    axis: Vec3,
    rest: Vec3,
}

type Pair = [(Handle<Mesh>, Vec3); 2];

fn axis(centre: Vec3) -> Vec3 {
    Vec3::new(0.24, 0., centre.x.signum()).normalize()
}

fn separate(source: &Mesh) -> Option<[(Mesh, Vec3); 2]> {
    let positions = source.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?;
    let mut sides = [Vec::new(), Vec::new()];
    let indices: Vec<_> = source.indices()?.iter().collect();
    for tri in indices.chunks_exact(3) {
        let side = positions[tri[0]][0] > 0.;
        if tri.iter().any(|&i| (positions[i][0] > 0.) != side) {
            return None;
        }
        sides[side as usize].extend(tri.iter().map(|&i| i as u32));
    }
    if sides.iter().any(Vec::is_empty) {
        return None;
    }
    Some(sides.map(|indices| {
        let mut bounds = (Vec3::MAX, Vec3::MIN);
        for &i in &indices {
            let p = Vec3::from(positions[i as usize]);
            bounds = (bounds.0.min(p), bounds.1.max(p));
        }
        let centre = (bounds.0 + bounds.1) * 0.5;
        let mesh = source.clone().with_inserted_indices(Indices::U32(indices))
            .translated_by(-centre);
        (mesh, centre)
    }))
}

pub(crate) fn split(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut cache: Local<HashMap<&'static str, Pair>>,
    faces: Query<(Entity, &BrowMesh, &Mesh3d, &MeshMaterial3d<StandardMaterial>)>,
) {
    for (entity, &BrowMesh(id, key), mesh, paint) in &faces {
        if !cache.contains_key(key) {
            let Some(parts) = meshes.get(mesh).and_then(separate) else { continue };
            cache.insert(key, parts.map(|(m, c)| (meshes.add(m), c)));
        }
        commands.entity(entity)
            .remove::<(Mesh3d, MeshMaterial3d<StandardMaterial>)>()
            .with_children(|parent| {
                for (mesh, centre) in &cache[key] {
                    // Mirror the rotation and follow the outward turn of the eyes.
                    let axis = axis(*centre);
                    parent.spawn((
                        Brow { id, key, side: (centre.x > 0.) as usize, axis, rest: *centre },
                        Mesh3d(mesh.clone()),
                        paint.clone(),
                        Transform::from_translation(*centre),
                    ));
                }
            });
    }
}

/// Lift the inner ends in worry. Good spirits soften the slope and
/// raise both brows, even between smiles. Sleep relaxes the face.
pub(super) fn expression(act: Act, spirits: f32) -> (f32, f32) {
    if act == Act::Sleep {
        return (0., 0.);
    }
    (spirits.min(0.) * 0.36 - spirits.max(0.) * 0.09, spirits.max(0.) * 0.18)
}

/// How far a brow rises for one unit of lift when its eye has not been
/// measured yet.
const TALL: f32 = 0.012;

/// Put each brow where the face has it. The face is already eased.
pub(crate) fn animate(
    faces: Res<Faces>,
    lids: Res<Lids>,
    mut brows: Query<(&Brow, &mut Transform)>,
) {
    for (brow, mut transform) in &mut brows {
        let look = faces.of(brow.id);
        let target = Quat::from_axis_angle(brow.axis, look.brow_tilt.clamp(-0.45, 0.4));
        if !transform.rotation.abs_diff_eq(target, 1e-5) {
            transform.rotation = target;
        }
        let tall = lids.tall(brow.key).unwrap_or(TALL);
        let at = brow.rest + Vec3::Y * (look.brow_lift[brow.side].clamp(-0.5, 1.2) * tall);
        if !transform.translation.abs_diff_eq(at, 1e-6) {
            transform.translation = at;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cast::{DESIGNS, Paint, Role, eyes};
    use bevy::{asset::RenderAssetUsages, mesh::PrimitiveTopology};

    #[test]
    fn brows_part_at_the_nose_and_lift_at_the_inner_ends() {
        let (worry, _) = expression(Act::Talk, -1.);
        assert_eq!(expression(Act::Sleep, -1.), (0., 0.));
        assert_eq!(expression(Act::Wait, 0.), (0., 0.));
        let (happy, lift) = expression(Act::Eat, 1.);
        assert!(lift > 0. && worry < happy && happy <= 0.);
        for design in DESIGNS {
            let Some(tint) = eyes::brow_tint(design.key) else { continue };
            let head = design.parts.iter().find(|p| p.role == Role::Head).unwrap();
            let i = head.paint.iter().position(|&p| p == Paint::Hex(tint)).unwrap();
            let glb = gltf::Gltf::open(format!("assets/{}", crate::cast::path(design.key))).unwrap();
            let prim = glb.meshes().nth(head.mesh).unwrap().primitives().nth(i).unwrap();
            let reader = prim.reader(|_| glb.blob.as_deref());
            let points: Vec<_> = reader.read_positions().unwrap().collect();
            let indices: Vec<_> = reader.read_indices().unwrap().into_u32().collect();
            let n = indices.len();
            let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
                .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points.clone())
                .with_inserted_indices(Indices::U32(indices));
            let mut count = 0;
            for (half, centre) in separate(&mesh).unwrap() {
                let at = half.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
                let rotation = Quat::from_axis_angle(axis(centre), worry);
                let mut lifted = 0;
                for i in half.indices().unwrap().iter() {
                    count += 1;
                    let p = Vec3::from(at[i]);
                    assert!((centre + p).abs_diff_eq(Vec3::from(points[i]), 1e-6));
                    let turned = rotation * p;
                    assert!((turned.x + centre.x) * centre.x > 0., "{}", design.key);
                    if p.x * centre.x.signum() < -0.02 && turned.y > p.y + 0.005 {
                        lifted += 1;
                    }
                }
                assert!(lifted > 0, "{}", design.key);
            }
            assert_eq!(count, n);
        }
    }
}
