//! The wild places residents walk out to (a ridge trail, a meadow, two bits of
//! coast): the kernel keeps them as ordinary rooms, so the preview only has to
//! furnish them. Everything here is local decor around a real room.
use crate::Feed;
use crate::scene::{center, color};
use bevy::prelude::*;

pub fn build(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    feed: Res<Feed>,
) {
    let d = &feed.data;
    let cube = meshes.add(Cuboid::default());
    let rock = meshes.add(Sphere::new(0.5).mesh().ico(1).unwrap());
    let log = meshes.add(Cylinder::new(0.5, 1.0));
    let mut paint = |c: u32| materials.add(color(c));
    let (leaf, fruit) = (paint(0x3f6b3a), paint(0xb23a3a));
    let (wood, stone, drift, post) = (
        paint(0x8b6b4a),
        paint(0x7b8078),
        paint(0xb9ab94),
        paint(0x5b4636),
    );
    for t in &d.settlements {
        for (key, shore) in [(&t.trail, false), (&t.shore, true)] {
            let Some(j) = key
                .as_ref()
                .and_then(|k| d.rooms.iter().position(|r| &r.key == k))
            else {
                continue;
            };
            let r = &d.rooms[j];
            if r.building != "outside" || r.private {
                continue;
            }
            let at = center(r);
            let yaw = Quat::from_rotation_y(d.yaw(j) as f32);
            let mut put =
                |m: &Handle<Mesh>, mat: &Handle<StandardMaterial>, p: Vec3, q: Quat, s: Vec3| {
                    commands.spawn((
                        Mesh3d(m.clone()),
                        MeshMaterial3d(mat.clone()),
                        Transform {
                            translation: at + yaw * p,
                            rotation: yaw * q,
                            scale: s,
                        },
                    ));
                };
            let id = Quat::IDENTITY;
            // A trail post with its sign, where the walk arrives.
            put(
                &cube,
                &post,
                Vec3::new(14., 1.2, -10.),
                id,
                Vec3::new(0.3, 2.4, 0.3),
            );
            put(
                &cube,
                &wood,
                Vec3::new(14., 2.1, -10.),
                id,
                Vec3::new(2.0, 0.6, 0.15),
            );
            // A bench to sit on and look from.
            put(
                &cube,
                &wood,
                Vec3::new(-10., 0.45, 9.),
                id,
                Vec3::new(4., 0.25, 1.1),
            );
            put(
                &cube,
                &post,
                Vec3::new(-11.4, 0.2, 9.),
                id,
                Vec3::new(0.3, 0.4, 0.9),
            );
            put(
                &cube,
                &post,
                Vec3::new(-8.6, 0.2, 9.),
                id,
                Vec3::new(0.3, 0.4, 0.9),
            );
            // Where a resource is gathered, the thing gathered grows: berry
            // bushes on a meadow someone picks, laid out around the clearing.
            if d.resources
                .iter()
                .any(|x| x.work == j && x.edible && x.name.contains("berr"))
            {
                for k in 0..9 {
                    let (a, rad) = (k as f32 * 2.4, 8. + (k % 3) as f32 * 4.);
                    let p = Vec3::new(a.cos() * rad * 1.5, 0.7, a.sin() * rad * 0.9 - 3.);
                    put(
                        &rock,
                        &leaf,
                        p,
                        Quat::from_rotation_y(a),
                        Vec3::new(3.0, 1.7, 2.6),
                    );
                    for f in 0..4 {
                        let o = Vec3::new(
                            ((f * 3 + k) % 5) as f32 * 0.5 - 1.,
                            0.9,
                            ((f + k * 2) % 4) as f32 * 0.5 - 0.7,
                        );
                        put(&rock, &fruit, p + o, id, Vec3::splat(0.35));
                    }
                }
            }
            if shore {
                // Driftwood logs and stones thrown up by the tide.
                for (k, (x, z, a)) in [(-4., -9., 0.3), (3., -11., -0.5), (9., 8., 1.1)]
                    .into_iter()
                    .enumerate()
                {
                    put(
                        &log,
                        &drift,
                        Vec3::new(x, 0.3, z),
                        Quat::from_rotation_y(a)
                            * Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
                        Vec3::new(0.5 + k as f32 * 0.1, 5. + k as f32, 0.5),
                    );
                }
                for (x, z) in [(-14., -2.), (12., 2.), (6., 11.)] {
                    put(
                        &rock,
                        &stone,
                        Vec3::new(x, 0.3, z),
                        id,
                        Vec3::new(2.4, 1.0, 1.8),
                    );
                }
            } else {
                // A cairn on the high ground.
                for (k, s) in [2.6, 1.9, 1.2].into_iter().enumerate() {
                    put(
                        &rock,
                        &stone,
                        Vec3::new(0., 0.5 + k as f32 * 1.1, -4.),
                        Quat::from_rotation_y(k as f32),
                        Vec3::new(s, 1.2, s),
                    );
                }
            }
        }
    }
}
