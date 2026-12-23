//! Presentation of the wash-house loads. The simulation owns each coat and its deadlines.
use std::{collections::HashMap, sync::LazyLock};

use bevy::prelude::*;
use serde::Deserialize;
use sim_core::{Act, wash_house::Laundry};

use crate::{
    Feed,
    bridge::Frame,
    interior,
    scene::{self, ResidentMeshes},
};

const BASIN: &str = "models/tango/wash_house/laundry_basin.glb#Scene0";
const RACK: &str = "models/tango/wash_house/laundry_drying_rack.glb#Scene0";
const WASHER: Vec3 = Vec3::new(0., 0., 0.70);

#[derive(Clone, Copy, Deserialize)]
pub(crate) struct Motion {
    pub turn: f32,
    pub hip_drop: f32,
    pub trunk_pitch: f32,
    pub arm_r: [f32; 2],
    pub arm_l: [f32; 2],
    cloth: [f32; 3],
    hang: f32,
}

#[derive(Deserialize)]
struct Retarget {
    rows: Vec<Motion>,
}

static MOTION: LazyLock<Option<Retarget>> = LazyLock::new(|| {
    let glb = include_bytes!("../assets/models/tango/wash_house/laundry_hand_wash.glb");
    let len = u32::from_le_bytes(glb[12..16].try_into().ok()?) as usize;
    let json: serde_json::Value = serde_json::from_slice(glb.get(20..20 + len)?).ok()?;
    let retarget = json["nodes"]
        .as_array()?
        .iter()
        .find_map(|node| node["extras"]["retarget"].as_str())?;
    serde_json::from_str(retarget).ok()
});

pub(crate) fn washing(frame: &Frame, resident: usize) -> Option<&Laundry> {
    let pose = &frame.poses[resident];
    let room = frame.wash_house?.room;
    if pose.act != Act::Personal || pose.room != room {
        return None;
    }
    frame
        .laundry
        .iter()
        .find(|load| load.owner == resident && frame.minute < load.washed_at)
}

pub(crate) fn motion(frame: &Frame) -> Option<Motion> {
    let rows = &MOTION.as_ref()?.rows;
    if rows.len() < 2 {
        return None;
    }
    // The exported loop samples every two frames at 30 fps.
    let sample = (frame.visual_time() * 15.).rem_euclid((rows.len() - 1) as f64);
    let index = sample as usize;
    let t = sample.fract() as f32;
    let (a, b) = (rows[index], rows[index + 1]);
    let lerp = |a, b| a + (b - a) * t;
    let pair = |a: [f32; 2], b: [f32; 2]| [lerp(a[0], b[0]), lerp(a[1], b[1])];
    Some(Motion {
        turn: lerp(a.turn, b.turn),
        hip_drop: lerp(a.hip_drop, b.hip_drop),
        trunk_pitch: lerp(a.trunk_pitch, b.trunk_pitch),
        arm_r: pair(a.arm_r, b.arm_r),
        arm_l: pair(a.arm_l, b.arm_l),
        cloth: Vec3::from_array(a.cloth)
            .lerp(Vec3::from_array(b.cloth), t)
            .to_array(),
        hang: lerp(a.hang, b.hang),
    })
}

fn basin(feed: &Feed, room: usize) -> Transform {
    let r = &feed.data.rooms[room];
    let q = scene::facing(&feed.data, room);
    Transform::from_translation(
        scene::center(r)
            + q * Vec3::new(
                -0.34 * r.width as f32,
                interior::FLOOR,
                0.19 * r.depth as f32,
            ),
    )
    .with_rotation(q)
}

pub(crate) fn washer_pose(feed: &Feed) -> (Vec3, Option<f64>, bool) {
    let basin = basin(feed, feed.view.wash_house.unwrap().room);
    let front = basin.rotation * Vec3::NEG_Z;
    (
        basin.transform_point(WASHER),
        Some(front.z.atan2(front.x).into()),
        false,
    )
}

#[derive(Component)]
pub(crate) struct Coat(u32);

pub(crate) fn show(
    mut commands: Commands,
    feed: Res<Feed>,
    server: Res<AssetServer>,
    meshes: Res<ResidentMeshes>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut palette: Local<HashMap<u32, Handle<StandardMaterial>>>,
    mut fixtures: Local<Option<(Entity, [Vec<Entity>; 2])>>,
    mut coats: Query<(Entity, &Coat, &mut Transform)>,
) {
    let Some(wash) = feed.view.wash_house else {
        if let Some((basin, racks)) = fixtures.take() {
            commands.entity(basin).despawn();
            for rack in racks.into_iter().flatten() {
                commands.entity(rack).despawn();
            }
        }
        for (entity, _, _) in &coats {
            commands.entity(entity).despawn();
        }
        return;
    };
    let r = &feed.data.rooms[wash.room];
    let basin = basin(&feed, wash.room);
    let q = basin.rotation;
    let rack_at = |sheltered: bool, index: usize| {
        let x = 0.30 * r.width as f32 - index as f32 * 1.8;
        let z = -0.5 * r.depth as f32 + if sheltered { 1. } else { -1.3 };
        let mut at = scene::center(r) + q * Vec3::new(x, 0., z);
        at.y = if sheltered {
            r.z as f32 + interior::FLOOR
        } else {
            crate::terrain::surface(&feed.ground, at.x.into(), at.z.into()) as f32
        };
        Transform::from_translation(at).with_rotation(q)
    };
    let (_, racks) = fixtures.get_or_insert_with(|| {
        (
            commands.spawn((SceneRoot(server.load(BASIN)), basin)).id(),
            [Vec::new(), Vec::new()],
        )
    });
    let mut slots = [0usize; 2];
    let mut poses = HashMap::new();
    for load in &feed.view.laundry {
        let transform = if feed.view.minute < load.washed_at {
            let Some(row) = washing(&feed.view, load.owner).and_then(|_| motion(&feed.view)) else {
                continue;
            };
            let rotation = q * Quat::from_rotation_y(std::f32::consts::PI);
            let held = basin.transform_point(WASHER) + rotation * Vec3::from_array(row.cloth);
            let height = 0.15 + 0.50 * row.hang;
            Transform::from_translation(held - Vec3::Y * height * 0.5)
                .with_rotation(rotation)
                .with_scale(Vec3::new(0.42, height, 0.10))
        } else {
            let slots = &mut slots[usize::from(load.sheltered)];
            let rack = rack_at(load.sheltered, *slots / 2);
            let x = if *slots % 2 == 0 { -0.36 } else { 0.36 };
            *slots += 1;
            Transform::from_translation(rack.transform_point(Vec3::new(x, 1.502, 0.)))
                .with_rotation(q)
                .with_scale(Vec3::new(0.55, 0.94, 0.16))
        };
        poses.insert(load.serial, transform);
    }
    for (index, racks) in racks.iter_mut().enumerate() {
        let needed = slots[index].div_ceil(2).max(1);
        while racks.len() > needed {
            commands.entity(racks.pop().unwrap()).despawn();
        }
        while racks.len() < needed {
            racks.push(
                commands
                    .spawn((
                        SceneRoot(server.load(RACK)),
                        rack_at(index == 1, racks.len()),
                    ))
                    .id(),
            );
        }
    }
    for (entity, coat, mut transform) in &mut coats {
        if let Some(pose) = poses.remove(&coat.0) {
            transform.set_if_neq(pose);
        } else {
            commands.entity(entity).despawn();
        }
    }
    for (serial, pose) in poses {
        let Some(item) = feed
            .view
            .storied_objects
            .iter()
            .find(|coat| coat.serial == serial)
            .and_then(|coat| coat.item)
        else {
            continue;
        };
        let Some(&(_, tint, binding, ..)) = scene::WORN_CUTS
            .iter()
            .find(|cut| cut.0 == feed.data.items[item].key)
        else {
            continue;
        };
        let mut paint = |tint| {
            palette
                .entry(tint)
                .or_insert_with(|| {
                    materials.add(StandardMaterial {
                        base_color: scene::color(tint),
                        perceptual_roughness: 0.87,
                        ..default()
                    })
                })
                .clone()
        };
        commands
            .spawn((Coat(serial), pose, Visibility::Inherited))
            .with_children(|coat| {
                for (tint, transform) in [
                    (tint, Transform::from_scale(Vec3::new(0.82, 1., 0.8))),
                    (
                        binding,
                        Transform::from_xyz(0., 0.40, 0.).with_scale(Vec3::new(0.58, 0.18, 1.)),
                    ),
                    (
                        tint,
                        Transform::from_xyz(-0.37, 0.12, 0.)
                            .with_rotation(Quat::from_rotation_z(-0.18))
                            .with_scale(Vec3::new(0.23, 0.55, 0.85)),
                    ),
                    (
                        tint,
                        Transform::from_xyz(0.37, 0.12, 0.)
                            .with_rotation(Quat::from_rotation_z(0.18))
                            .with_scale(Vec3::new(0.23, 0.55, 0.85)),
                    ),
                ] {
                    coat.spawn((
                        Mesh3d(meshes.cube.clone()),
                        MeshMaterial3d(paint(tint)),
                        transform,
                    ));
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shipped_hand_wash_samples_close_the_loop_and_reach_the_basin() {
        let rows = &MOTION.as_ref().expect("HandWash retarget metadata").rows;
        assert_eq!(rows.len(), 49);
        assert_eq!(rows[0].cloth, rows[48].cloth);
        assert_eq!(rows[0].arm_r, rows[48].arm_r);
        assert_eq!(rows[0].arm_l, rows[48].arm_l);
        assert!(rows.iter().any(|row| row.cloth[1] < 0.80));
        assert!(rows.iter().any(|row| row.cloth[1] > 0.95 && row.hang > 0.8));
    }
}
