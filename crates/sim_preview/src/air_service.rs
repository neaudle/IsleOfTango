use crate::{bridge::Feed, scene::color, terrain::surface};
use bevy::prelude::*;
use sim_core::geography::landmark_forms::{AIR_FREIGHT_PICKUP, AIRSTRIP, HARDSTAND, TAXIWAY};

#[derive(Component)]
pub(crate) struct Airframe;

#[derive(Component)]
pub(crate) struct FreightSack(usize);

pub(crate) fn build(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    feed: Res<Feed>,
) {
    if feed.view.air_service.is_none() {
        return;
    }
    let block = meshes.add(Cuboid::default());
    let sphere = meshes.add(Sphere::new(0.5));
    let ivory = materials.add(color(0xf4e9ce));
    let orange = materials.add(color(0xe86329));
    let dark = materials.add(color(0x26373f));
    commands
        .spawn((Airframe, Transform::default(), Visibility::Hidden))
        .with_children(|plane| {
            for (mesh, paint, at, size) in [
                (&sphere, &ivory, [0., 1.5, 0.], [10., 2., 2.]),
                (&sphere, &dark, [2.2, 2.0, 0.], [2.9, 1.3, 1.7]),
                (&block, &ivory, [0.3, 2.25, 0.], [2.1, 0.22, 15.]),
                (&block, &orange, [-4., 1.8, 0.], [1.7, 0.16, 5.]),
                (&sphere, &orange, [-4., 2.36, 0.], [1.75, 2.4, 0.24]),
                (&block, &dark, [4.9, 1.5, 0.], [0.1, 2.7, 0.24]),
                (&sphere, &dark, [0.8, 0.43, 1.1], [0.85, 0.86, 0.36]),
                (&sphere, &dark, [0.8, 0.43, -1.1], [0.85, 0.86, 0.36]),
                (&sphere, &dark, [-3.6, 0.4, 0.], [0.56, 0.8, 0.4]),
            ] {
                plane.spawn((
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(paint.clone()),
                    Transform::from_translation(Vec3::from_array(at))
                        .with_scale(Vec3::from_array(size)),
                ));
            }
        });

    let [x, z] = AIR_FREIGHT_PICKUP;
    let height = surface(&feed.ground, x, z) as f32;
    let wood = materials.add(color(0x93603e));
    commands.spawn((
        Mesh3d(block.clone()),
        MeshMaterial3d(wood),
        Transform::from_xyz(x as f32, height + 0.35, z as f32).with_scale(Vec3::new(4.2, 0.7, 1.6)),
    ));
    for slot in 0..3 {
        commands.spawn((
            FreightSack(slot),
            Mesh3d(sphere.clone()),
            MeshMaterial3d(ivory.clone()),
            Transform::from_xyz(x as f32 + slot as f32 * 1.3 - 1.3, height + 0.99, z as f32)
                .with_scale(Vec3::new(1.15, 0.62, 0.95)),
            Visibility::Hidden,
        ));
    }
}

pub(crate) fn update(
    feed: Res<Feed>,
    mut plane: Query<(&mut Transform, &mut Visibility), With<Airframe>>,
    mut sacks: Query<(&FreightSack, &mut Transform, &mut Visibility), Without<Airframe>>,
) {
    let Some((flight, stock)) = feed.view.air_service else {
        return;
    };
    let t = flight
        .dispatched
        .map_or(-1., |start| feed.view.visual_time() - start as f64);
    let [x, z] = AIR_FREIGHT_PICKUP;
    for (sack, mut pose, mut visible) in &mut sacks {
        let unloading = !flight.held && (10. ..12.).contains(&t);
        let fraction = if sack.0 >= stock && unloading {
            (t - 10.) / 2.
        } else {
            1.
        };
        let depth = HARDSTAND.0[1] + (z - HARDSTAND.0[1]) * fraction;
        let height = surface(&feed.ground, x, depth) as f32;
        pose.translation = Vec3::new(
            x as f32 + sack.0 as f32 * 1.3 - 1.3,
            height + 0.99,
            depth as f32,
        );
        *visible = if sack.0 < stock || unloading {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    let Ok((mut pose, mut visible)) = plane.single_mut() else {
        return;
    };
    if flight.held || !(0. ..35.).contains(&t) {
        *visible = Visibility::Hidden;
        return;
    }

    let [west, east] = AIRSTRIP;
    let runway = west[1] * 1000.;
    let taxi = TAXIWAY.0;
    let park = HARDSTAND.0[1];
    let stages = [
        (0., west[0] * 1000. - 3200., runway, 300.),
        (4., west[0] * 1000. + 180., runway, 0.),
        (8., taxi, runway, 0.),
        (10., taxi, park, 0.),
        (25., taxi, park, 0.),
        (27., taxi, runway, 0.),
        (30., east[0] * 1000. - 350., runway, 0.),
        (35., east[0] * 1000. + 3800., runway, 320.),
    ];
    let pair = stages.windows(2).find(|p| t < p[1].0).unwrap();
    let [(start, x, z, alt), (end, next_x, next_z, next_alt)] = [pair[0], pair[1]];
    let f = (t - start) / (end - start);
    let px = x + (next_x - x) * f;
    let pz = z + (next_z - z) * f;
    let runway_height = surface(&feed.ground, taxi, runway);
    let ground = surface(&feed.ground, px, pz).max(0.);
    let height = if alt > 0. || next_alt > 0. {
        (runway_height + alt + (next_alt - alt) * f).max(ground)
    } else {
        ground
    };
    pose.translation = Vec3::new(px as f32, height as f32 + 0.28, pz as f32);
    let heading = if start == 10. {
        0.
    } else {
        (z - next_z).atan2(next_x - x)
    };
    pose.rotation = Quat::from_rotation_y(heading as f32);
    *visible = Visibility::Inherited;
}
