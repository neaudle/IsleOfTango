use crate::{bridge::Feed, scene::color, terrain::surface};
use bevy::prelude::*;
use sim_core::AirDisruption;
use sim_core::geography::landmark_forms::{AIR_FREIGHT_PICKUP, AIRSTRIP, HARDSTAND, TAXIWAY};

#[derive(Component)]
pub(crate) struct Airframe;

#[derive(Component)]
pub(crate) struct Propeller;

#[derive(Component)]
pub(crate) struct FreightSack(usize);

#[derive(Component)]
pub(crate) struct RunwayMarker(AirDisruption);

pub(crate) fn build(
    mut commands: Commands,
    server: Res<AssetServer>,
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
    let dark = materials.add(color(0x26373f));
    commands
        .spawn((Airframe, Transform::default(), Visibility::Hidden))
        .with_children(|plane| {
            plane.spawn((
                SceneRoot(server.load("models/tango/transport/island_freighter.glb#Scene0")),
                Transform::from_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)),
            ));
            plane.spawn((
                Propeller,
                Mesh3d(block.clone()),
                MeshMaterial3d(dark),
                Transform::from_xyz(4.77, 1.5, 0.).with_scale(Vec3::new(0.09, 2.66, 0.17)),
            ));
        });

    let edge = AIRSTRIP[0][1] * 1000. + 19.;
    for (state, ink, count) in [
        (AirDisruption::Delayed, 0xf8be42, 1),
        (AirDisruption::Diverted, 0xf67a32, 2),
        (AirDisruption::Incident, 0xe03734, 3),
    ] {
        let paint = materials.add(StandardMaterial {
            unlit: true,
            base_color: color(ink),
            ..default()
        });
        for index in 0..count {
            let x = TAXIWAY.0 + (index as f64 - (count - 1) as f64 / 2.) * 14.;
            let height = surface(&feed.ground, x, edge);
            commands.spawn((
                RunwayMarker(state),
                Mesh3d(block.clone()),
                MeshMaterial3d(paint.clone()),
                Transform::from_xyz(x as f32, height as f32 + 1.5, edge as f32)
                    .with_scale(Vec3::new(10., 3., 3.)),
                Visibility::Hidden,
            ));
        }
    }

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
    mut rotors: Query<&mut Transform, (With<Propeller>, Without<Airframe>, Without<FreightSack>)>,
    mut plane: Query<(&mut Transform, &mut Visibility), With<Airframe>>,
    mut sacks: Query<(&FreightSack, &mut Transform, &mut Visibility), Without<Airframe>>,
    mut markers: Query<(&RunwayMarker, &mut Visibility), (Without<Airframe>, Without<FreightSack>)>,
) {
    let Some((flight, stock)) = feed.view.air_service else {
        return;
    };
    let disruption = flight.disruption();
    for (marker, mut visible) in &mut markers {
        *visible = if marker.0 == disruption {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    let t = flight
        .dispatched
        .map_or(-1., |start| feed.view.visual_time() - start as f64);
    let [x, z] = AIR_FREIGHT_PICKUP;
    for (sack, mut pose, mut visible) in &mut sacks {
        let unloading = disruption == AirDisruption::None && (10. ..12.).contains(&t);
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
    let flying = match disruption {
        AirDisruption::None => (0. ..35.).contains(&t),
        AirDisruption::Diverted => (2. ..7.).contains(&t),
        _ => false,
    };
    if !flying {
        *visible = Visibility::Hidden;
        return;
    }

    // Stop the engine on the apron, and freeze it when the island is paused.
    let running = t - (t - 10.).clamp(0., 15.);
    for mut rotor in &mut rotors {
        rotor.rotation = Quat::from_rotation_x((running * 53.) as f32);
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
    // Turn away from the same approach position reached at minute two.
    let diverted = [
        (2., west[0] * 1000. - 1510., runway, 150.),
        (3., west[0] * 1000. - 665., runway - 170., 150.),
        (4., west[0] * 1000. - 450., runway - 680., 210.),
        (7., west[0] * 1000. - 2900., runway - 2300., 420.),
    ];
    let path: &[_] = if disruption == AirDisruption::Diverted {
        &diverted
    } else {
        &stages
    };
    let pair = path.windows(2).find(|p| t < p[1].0).unwrap();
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
    pose.translation = Vec3::new(px as f32, height as f32, pz as f32);
    let heading = if start == 10. {
        0.
    } else {
        (z - next_z).atan2(next_x - x)
    };
    pose.rotation = Quat::from_rotation_y(heading as f32);
    *visible = Visibility::Inherited;
}
