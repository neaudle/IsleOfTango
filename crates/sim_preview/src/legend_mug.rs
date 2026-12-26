//! The Mug That Breaks the World, wherever it really is (`sim_core::legends`).
//!
//! One chipped enamel mug. In a home it stands on the household table; in
//! any other room it is given a fish crate of its own by the front wall,
//! since nobody wants it on theirs; carried, it is in the carrier's hand.
use std::f32::consts::FRAC_PI_2;

use bevy::prelude::*;
use sim_core::Place;

use crate::{
    Feed,
    activity::Grip,
    scene::{center, facing},
    style::raw,
};

/// The top of a household table (`household_goods`).
const TABLE_TOP: f32 = 0.95;
const CRATE: f32 = 0.46;
/// Islanders are big and so is their crockery.
const TALL: f32 = 0.3;
const WIDE: f32 = 0.125;

#[derive(Component)]
pub struct Mug;

#[derive(Component)]
pub struct MugCrate;

pub fn build(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut paint = |colour: u32, rough: f32| {
        materials.add(StandardMaterial {
            base_color: raw(colour),
            perceptual_roughness: rough,
            ..default()
        })
    };
    let enamel = paint(0xe9e4d2, 0.35);
    let rim = paint(0x1f3350, 0.4);
    let dark = paint(0x2a1d14, 0.9);
    let rust = paint(0x7a3b20, 0.9);
    let wood = paint(0x8a6a48, 0.95);
    let slat = paint(0x6f5338, 0.95);
    let block = meshes.add(Cuboid::new(1., 1., 1.));
    commands
        .spawn((Mug, Transform::default(), Visibility::Hidden))
        .with_children(|mug| {
            // The body, a blue rim, and the tea-dark inside.
            mug.spawn((
                Mesh3d(meshes.add(Cylinder::new(WIDE, TALL))),
                MeshMaterial3d(enamel.clone()),
                Transform::from_xyz(0., TALL / 2., 0.),
            ));
            mug.spawn((
                Mesh3d(meshes.add(Torus::new(WIDE - 0.012, WIDE + 0.008))),
                MeshMaterial3d(rim.clone()),
                Transform::from_xyz(0., TALL, 0.),
            ));
            mug.spawn((
                Mesh3d(meshes.add(Cylinder::new(WIDE - 0.012, 0.004))),
                MeshMaterial3d(dark.clone()),
                Transform::from_xyz(0., TALL - 0.004, 0.),
            ));
            // A blue foot ring, as enamel ware has.
            mug.spawn((
                Mesh3d(meshes.add(Torus::new(WIDE - 0.01, WIDE + 0.004))),
                MeshMaterial3d(rim.clone()),
                Transform::from_xyz(0., 0.008, 0.),
            ));
            // The handle: a ring on edge, half inside the wall.
            mug.spawn((
                Mesh3d(meshes.add(Torus::new(0.06, 0.1))),
                MeshMaterial3d(enamel.clone()),
                Transform::from_xyz(WIDE + 0.03, TALL * 0.52, 0.)
                    .with_rotation(Quat::from_rotation_x(FRAC_PI_2))
                    .with_scale(Vec3::new(1., 1., 1.25)),
            ));
            // Where the enamel has gone: a chip out of the rim, and one
            // lower down that has rusted.
            mug.spawn((
                Mesh3d(block.clone()),
                MeshMaterial3d(dark.clone()),
                Transform::from_xyz(-WIDE * 0.72, TALL - 0.012, WIDE * 0.72)
                    .with_rotation(Quat::from_rotation_y(0.78))
                    .with_scale(Vec3::new(0.05, 0.035, 0.012)),
            ));
            mug.spawn((
                Mesh3d(block.clone()),
                MeshMaterial3d(rust.clone()),
                Transform::from_xyz(0., TALL * 0.34, WIDE * 0.99)
                    .with_scale(Vec3::new(0.034, 0.045, 0.008)),
            ));
            // A hairline down from the chip.
            mug.spawn((
                Mesh3d(block.clone()),
                MeshMaterial3d(dark.clone()),
                Transform::from_xyz(-WIDE * 0.715, TALL * 0.62, WIDE * 0.715)
                    .with_rotation(Quat::from_rotation_y(0.78) * Quat::from_rotation_z(0.12))
                    .with_scale(Vec3::new(0.006, TALL * 0.5, 0.006)),
            ));
        });
    // A fish crate stood on end, for wherever it is left.
    commands
        .spawn((MugCrate, Transform::default(), Visibility::Hidden))
        .with_children(|c| {
            c.spawn((
                Mesh3d(block.clone()),
                MeshMaterial3d(wood.clone()),
                Transform::from_xyz(0., CRATE / 2., 0.).with_scale(Vec3::new(0.5, CRATE, 0.38)),
            ));
            for y in [0.08, 0.23, 0.38] {
                c.spawn((
                    Mesh3d(block.clone()),
                    MeshMaterial3d(slat.clone()),
                    Transform::from_xyz(0., y, 0.).with_scale(Vec3::new(0.52, 0.045, 0.4)),
                ));
            }
        });
}

/// Where in a room the mug stands, in the room's own axes, and whether it
/// needs its crate.
fn stand(r: &sim_core::Room) -> (Vec3, bool) {
    let size = Vec2::new(r.width as f32, r.depth as f32);
    if r.private && !r.outdoor {
        let table = crate::furniture::home_table(size);
        // The far corner of the table, away from the plates.
        return (Vec3::new(table.x - 0.95, TABLE_TOP, table.y - 0.22), false);
    }
    (Vec3::new(-size.x / 2. + 1.1, CRATE, size.y / 2. - 0.75), true)
}

pub fn update(
    mut commands: Commands,
    feed: Res<Feed>,
    grips: Query<(Entity, &Grip)>,
    mut mug: Query<(Entity, &mut Transform, &mut Visibility, Option<&ChildOf>), (With<Mug>, Without<MugCrate>)>,
    mut stand_crate: Query<(&mut Transform, &mut Visibility), (With<MugCrate>, Without<Mug>)>,
) {
    let (Ok((entity, mut at, mut vis, attached)), Ok((mut crate_at, mut crate_vis))) =
        (mug.single_mut(), stand_crate.single_mut())
    else {
        return;
    };
    let data = &feed.data;
    let record = feed.view.mug.and_then(|serial| feed.view.story_object(serial));
    let mut parent = None;
    let mut placed = None;
    let mut crated = None;
    match record.map(|r| r.place) {
        Some(Place::Room(room)) => {
            // A home is one house, whichever of its rooms the mug was set down in.
            let room = if data.rooms[room].private { data.household_room(room) } else { room };
            let r = &data.rooms[room];
            let (local, on_crate) = stand(r);
            let turn = facing(data, room);
            let world = center(r) + turn * local;
            placed = Some(Transform::from_translation(world).with_rotation(turn * Quat::from_rotation_y(-0.6)));
            if on_crate {
                crated = Some(
                    Transform::from_translation(world - Vec3::Y * CRATE).with_rotation(turn * Quat::from_rotation_y(0.12)),
                );
            }
        }
        Some(Place::Carried(i)) => {
            if let Some((socket, _)) = grips.iter().find(|(_, grip)| grip.0 == i) {
                parent = Some(socket);
                // Held by the body, handle outward, a little below the fist.
                placed = Some(Transform::from_xyz(0., -TALL * 0.55, 0.03));
            }
        }
        _ => {}
    }
    vis.set_if_neq(if placed.is_some() { Visibility::Inherited } else { Visibility::Hidden });
    if let Some(placed) = placed {
        at.set_if_neq(placed);
    }
    if attached.map(ChildOf::parent) != parent {
        match parent {
            Some(parent) => {
                commands.entity(entity).insert(ChildOf(parent));
            }
            None => {
                commands.entity(entity).remove::<ChildOf>();
            }
        }
    }
    crate_vis.set_if_neq(if crated.is_some() { Visibility::Inherited } else { Visibility::Hidden });
    if let Some(crated) = crated {
        crate_at.set_if_neq(crated);
    }
}
