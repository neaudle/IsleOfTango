//! A folded wool cap, fitted to the hair and carried by the neck joint.
use crate::bridge::Feed;
use bevy::gltf::GltfAssetLabel;
use bevy::prelude::*;
use sim_core::Act;

pub(super) const FILE: &str = "watch-cap";

#[derive(Component)]
pub(crate) struct Cap(usize);

pub(super) fn fit(key: &str, id: usize) -> Option<Transform> {
    // Skull radii and centre relative to the head pivot in blender-cast.py.
    // The cloud of curls and the beast ears won't fit under this pattern.
    let radius = match key {
        "human" => 0.1385,
        "human-b" => 0.1401,
        "human-c" => 0.1356,
        _ => return None,
    };
    let mixed = (id as u64 ^ 0xca9).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    (mixed >> 63 == 0).then(|| {
        Transform::from_xyz(0., 1.08 * radius, 0.015).with_scale(Vec3::splat(radius))
    })
}

pub(super) fn spawn(
    head: &mut ChildSpawnerCommands,
    server: &AssetServer,
    id: usize,
    fit: Transform,
    paints: [Handle<StandardMaterial>; 2],
) {
    head.spawn((Cap(id), fit, Visibility::Hidden))
        .with_children(|cap| {
            for (primitive, paint) in paints.into_iter().enumerate() {
                let label = GltfAssetLabel::Primitive { mesh: 0, primitive };
                cap.spawn((
                    Mesh3d(server.load(label.from_asset(super::path(FILE)))),
                    MeshMaterial3d(paint),
                ));
            }
        });
}

pub(crate) fn show(feed: Res<Feed>, mut caps: Query<(&Cap, &mut Visibility)>) {
    for (&Cap(id), mut visibility) in &mut caps {
        let worn = feed.view.weather.celsius <= 8
            && feed.view.poses.get(id).is_some_and(|p| {
                // Keep it on for a whole outdoor leg, including walks
                // between two indoor rooms in different buildings.
                let end = if p.act == Act::Travel { p.target } else { p.room };
                p.act != Act::Sleep
                    && !crate::roof_cutaway::same_building(&feed.data, Some(p.room), end)
            });
        visibility.set_if_neq(if worn {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cap_matches_head_rigs_and_yarn_order() {
        let glb = gltf::binary::Glb::from_slice(include_bytes!(
            "../../assets/models/tango/cast/watch-cap.glb"
        )).unwrap();
        let doc: serde_json::Value = serde_json::from_slice(&glb.json).unwrap();
        let prims = doc["meshes"][0]["primitives"].as_array().unwrap();
        assert_eq!(prims.len(), 2);
        for (prim, paint) in prims.iter().zip(["hex:fff0cf", "slot:coat"]) {
            let index = prim["material"].as_u64().unwrap() as usize;
            assert_eq!(doc["materials"][index]["name"], paint);
        }
        for design in super::super::DESIGNS {
            let count = (0..100).filter(|&id| fit(design.key, id).is_some()).count();
            if matches!(design.key, "human" | "human-b" | "human-c") {
                assert!(super::super::skin::applies(design.key));
                assert!((45..55).contains(&count));
            } else {
                assert_eq!(count, 0);
            }
        }
    }
}
