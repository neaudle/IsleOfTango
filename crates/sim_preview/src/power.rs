//! The plant, service lines and pilot lamps read the same supply as work and windows.

use crate::{bridge::Feed, lights::Glow, scene::center, style::raw, terrain::surface};
use bevy::{light::NotShadowCaster, prelude::*};
use sim_core::power::{FEEDERS, SITE};

pub fn plant(feed: &Feed) -> Option<Vec3> {
    let yard = feed.data.rooms.iter().find(|room| room.key == SITE)?;
    Some(at_ground(feed, center(yard) + Vec3::new(10., 0., -6.)))
}

fn at_ground(feed: &Feed, mut at: Vec3) -> Vec3 {
    at.y = surface(&feed.ground, at.x.into(), at.z.into()).max(0.) as f32;
    at
}

pub fn build(
    mut commands: Commands,
    feed: Res<Feed>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Some(base) = plant(&feed) else { return };
    let cube = meshes.add(Cuboid::default());
    let steel = materials.add(raw(0x34434a));
    let enamel = materials.add(raw(0x9a672f));
    let concrete = materials.add(raw(0x797e7a));
    let pilot = materials.add(StandardMaterial {
        base_color: raw(0x8ff0bf),
        unlit: true,
        ..default()
    });
    let mut block = |at: Vec3, scale, material: &Handle<StandardMaterial>| {
        commands.spawn((
            Mesh3d(cube.clone()),
            MeshMaterial3d(material.clone()),
            Transform::from_translation(at).with_scale(scale),
        ));
    };
    block(base + Vec3::Y * 0.25, Vec3::new(10., 0.7, 6.), &concrete);
    block(base + Vec3::Y * 2.2, Vec3::new(7., 3.4, 4.2), &enamel);
    block(
        base + Vec3::new(-3., 4., 0.5),
        Vec3::new(0.8, 5.8, 0.8),
        &steel,
    );
    for row in 0..4 {
        block(
            base + Vec3::new(1.1, 1.4 + row as f32 * 0.55, 2.13),
            Vec3::new(3.7, 0.19, 0.16),
            &steel,
        );
    }
    let mut indicators = vec![(base + Vec3::new(-1.65, 3.35, 2.2), None)];
    let mut cables = Vec::new();
    for (key, _) in FEEDERS {
        let Some((j, room)) = feed
            .data
            .rooms
            .iter()
            .enumerate()
            .find(|(_, room)| room.key == key)
        else {
            continue;
        };
        let edge = at_ground(
            &feed,
            center(room) + (base - center(room)).with_y(0.).normalize() * 20.,
        );
        let mut last = base + Vec3::Y * 5.5;
        let segments = (base.distance(edge) / 62.).ceil() as u32;
        for step in 1..=segments {
            let foot = at_ground(&feed, base.lerp(edge, step as f32 / segments as f32));
            let top = foot + Vec3::Y * 8.;
            block(foot + Vec3::Y * 4., Vec3::new(0.48, 8., 0.48), &steel);
            block(top, Vec3::new(2., 0.27, 0.55), &steel);
            cables.push((last, top));
            last = top;
        }
        block(edge + Vec3::Y, Vec3::new(1.5, 2., 1.), &enamel);
        indicators.push((edge + Vec3::Y * 2.13, Some(j)));
    }
    for (from, to) in cables {
        let midpoint = from.lerp(to, 0.5) - Vec3::Y * 1.35;
        for (a, b) in [(from, midpoint), (midpoint, to)] {
            commands.spawn((
                Mesh3d(cube.clone()),
                MeshMaterial3d(steel.clone()),
                Transform::from_translation(a.lerp(b, 0.5))
                    .with_rotation(Quat::from_rotation_arc(Vec3::Y, (b - a).normalize()))
                    .with_scale(Vec3::new(0.15, a.distance(b), 0.15)),
                NotShadowCaster,
            ));
        }
    }
    for (at, room) in indicators {
        commands.spawn((
            Glow::GridPilot(room),
            Mesh3d(cube.clone()),
            MeshMaterial3d(pilot.clone()),
            Transform::from_translation(at).with_scale(Vec3::splat(0.85)),
            Visibility::Hidden,
            NotShadowCaster,
        ));
    }
}
