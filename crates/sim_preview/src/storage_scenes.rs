//! Show existing inventory containers where residents go to use them.
use bevy::prelude::*;
use sim_core::Content;

use crate::{
    Feed,
    scene::{Part, center, facing},
};

const PANTRY: &str = "models/tango/home/pantry_cupboard.glb#Scene0";
const CABINET: &str = "models/tango/home/storage_cabinet.glb#Scene0";

fn placements(
    data: &Content,
) -> impl Iterator<Item = (usize, usize, &'static str, Transform)> + '_ {
    data.containers
        .iter()
        .enumerate()
        .filter_map(|(id, container)| {
            let (path, along_wall) = match container.key.as_str() {
                "reach-pantry" | "bay-pantry" => (PANTRY, 1.5),
                "reach-tool-cabinet" => (CABINET, 7.5),
                _ => return None,
            };
            let j = container.room?;
            let room = data.rooms.get(j)?;
            if room.outdoor || room.width < 16. || room.depth < 18. {
                return None;
            }
            // Against the left wall, facing inward. Keep the entrance, dining
            // rows, counter and existing workshop benches clear.
            let q = facing(data, j);
            let local = Vec3::new(-room.width as f32 * 0.5 + 0.8, 0.19, along_wall);
            let transform = Transform::from_translation(center(room) + q * local)
                .with_rotation(q * Quat::from_rotation_y(std::f32::consts::FRAC_PI_2));
            Some((id, j, path, transform))
        })
}

pub fn cabinet_top(data: &Content, id: usize) -> Option<Transform> {
    let (_, _, _, mut transform) =
        placements(data).find(|&(container, _, _, _)| container == id)?;
    transform.translation.y += 1.9;
    Some(transform)
}

pub fn build(mut commands: Commands, server: Res<AssetServer>, feed: Res<Feed>) {
    for (_, room, path, transform) in placements(&feed.data) {
        commands.spawn((
            SceneRoot(server.load(path)),
            transform,
            Visibility::Inherited,
            Part {
                room,
                roof: false,
                wall: false,
            },
        ));
    }
}

#[test]
fn authored_storage_follows_real_indoor_container_locations() {
    let feed = Feed::at(42, 0);
    let data = &feed.data;
    let mut seen = Vec::new();
    for (_, id, path, transform) in placements(data) {
        let room = &data.rooms[id];
        let local = facing(data, id).inverse() * (transform.translation - center(room));
        assert!((local.x + room.width as f32 * 0.5 - 0.8).abs() < 0.005);
        assert!((local.y - 0.19).abs() < 0.001);
        assert!(local.z.abs() + 0.8 < room.depth as f32 * 0.5);
        seen.push((room.key.as_str(), path));
    }
    seen.sort_unstable();
    assert_eq!(
        seen,
        [
            ("bay-market", PANTRY),
            ("reach-co-op-shop", PANTRY),
            ("reach-workshop", CABINET)
        ]
    );
}
