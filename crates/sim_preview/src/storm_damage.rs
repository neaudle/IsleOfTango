//! A storm-stripped roof seen from outside. For each house the kernel lists
//! in `Frame::stripped`, half of the front roof slope shows a dark gap with
//! bare rafters across it, and the torn boards lie in the yard below. All of
//! it goes when a crew re-roofs the house. Nothing is kept between frames:
//! the pieces are a pure function of the frame.
use crate::{
    bridge::*,
    exterior::Role,
    interior,
    roof_cutaway::roof_hidden,
    room_cutaway::framed_room,
    scene::{center, facing, world},
};
use bevy::prelude::*;

/// More than one storm's worth of houses, in case a second storm strips
/// another before the first is mended.
const HOUSES: usize = 4;
const RAFTERS: usize = 4;
const BOARDS: usize = 6;
const PER_HOUSE: usize = 1 + RAFTERS + BOARDS;

#[derive(Component)]
pub struct StormPiece {
    house: usize,
    k: usize,
}

#[derive(Component)]
pub struct StormBedroll {
    guest: usize,
    pillow: bool,
}

pub fn build(
    mut commands: Commands,
    feed: Res<Feed>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let cube = meshes.add(Cuboid::default());
    let gap = materials.add(Color::srgb(0.08, 0.07, 0.06));
    let rafter = materials.add(Color::srgb(0.74, 0.60, 0.42));
    let board = materials.add(Color::srgb(0.40, 0.34, 0.30));
    let blanket = materials.add(Color::srgb(0.25, 0.38, 0.52));
    let pillow = materials.add(Color::srgb(0.76, 0.73, 0.62));
    for guest in 0..feed.data.people.len() {
        for (is_pillow, material) in [(false, &blanket), (true, &pillow)] {
            commands.spawn((
                StormBedroll {
                    guest,
                    pillow: is_pillow,
                },
                Mesh3d(cube.clone()),
                MeshMaterial3d(material.clone()),
                Transform::default(),
                Visibility::Hidden,
            ));
        }
    }
    for house in 0..HOUSES {
        for k in 0..PER_HOUSE {
            commands.spawn((
                StormPiece { house, k },
                Mesh3d(cube.clone()),
                MeshMaterial3d(match k {
                    0 => gap.clone(),
                    k if k <= RAFTERS => rafter.clone(),
                    _ => board.clone(),
                }),
                Transform::default(),
                Visibility::Hidden,
            ));
        }
    }
}

/// Where one piece sits in the house's own frame (front wall at +Z), its
/// rotation and size, and whether it belongs to the roof (and so hides with
/// the roof cutaway). `side` is the half of the house away from the door.
fn piece(d: &sim_core::Content, room: usize, wall: f32, k: usize) -> (Vec3, Quat, Vec3, bool) {
    let r = &d.rooms[room];
    let (w, l) = (r.width as f32, r.depth as f32);
    let role = Role::of(d, room);
    let angle = role.pitch(r);
    let ridge = wall + role.rise(r);
    let slope = (l / 2. + 0.48) / angle.cos();
    // The front slope, as `scene.rs` lays the roof cover.
    let tilt = Quat::from_rotation_x(angle);
    let top = Vec3::Y * (ridge + 0.13);
    let side = if r.door_x >= 0. { -1. } else { 1. };
    let span = w * 0.45;
    if k == 0 {
        let at = top + tilt * Vec3::new(side * w / 4., 0.19, slope / 2.);
        (at, tilt, Vec3::new(span, 0.06, slope * 0.7), true)
    } else if k <= RAFTERS {
        let step = span / RAFTERS as f32;
        let x = side * w / 4. + (k as f32 - 0.5 - RAFTERS as f32 / 2.) * step;
        let at = top + tilt * Vec3::new(x, 0.27, slope / 2.);
        (at, tilt, Vec3::new(0.14, 0.14, slope * 0.72), true)
    } else {
        // Thrown boards lie in the yard below the gap, clear of the door.
        let b = (k - RAFTERS - 1) as f32;
        let x = side * (w / 4. + (b * 1.7).sin() * w * 0.12);
        let z = l / 2. + 0.9 + (b * 0.9).cos().abs() * 2.;
        let lie = Quat::from_rotation_y(0.4 + b * 0.83) * Quat::from_rotation_z(0.05 * (b - 2.));
        let at = Vec3::new(x, 0.06 + 0.06 * (b % 2.), z);
        (at, lie, Vec3::new(2.1, 0.06, 0.3), false)
    }
}

pub fn show(
    feed: Res<Feed>,
    view: Res<crate::View>,
    mut pieces: Query<(&StormPiece, &mut Transform, &mut Visibility)>,
) {
    let (d, f) = (&feed.data, &feed.view);
    let plain = std::env::args().any(|a| a == "--plain");
    let framed = f
        .poses
        .get(view.selected)
        .and_then(|p| framed_room(d, &view, p.room));
    for (p, mut tr, mut vis) in &mut pieces {
        let Some(&(room, _)) = f.stripped.get(p.house).filter(|_| !plain) else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        let r = &d.rooms[room];
        let (at, rot, size, roof) = piece(d, room, interior::wall_height(d, room), p.k);
        let inspecting = framed.is_some_and(|j| d.rooms[j].building == r.building);
        if roof && roof_hidden(false, false, true, view.roofs, inspecting, view.span) {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        }
        let q = facing(d, room);
        tr.translation = center(r) + q * at;
        tr.rotation = q * rot;
        tr.scale = size;
        vis.set_if_neq(Visibility::Inherited);
    }
}

pub fn show_bedrolls(
    feed: Res<Feed>,
    mut bedrolls: Query<(&StormBedroll, &mut Transform, &mut Visibility)>,
) {
    for (piece, mut tr, mut vis) in &mut bedrolls {
        let Some(bed) = feed.view.poses.get(piece.guest).and_then(|p| {
            p.storm_lodging
                .filter(|bed| p.act == sim_core::Act::Sleep && p.room == bed.room)
        }) else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        let Some(at) = feed.data.storm_bedroll(bed.room, bed.slot) else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        let facing = facing(&feed.data, bed.room);
        let (size, offset) = if piece.pillow {
            (Vec3::new(0.7, 0.13, 0.43), Vec3::new(0., 0.19, 0.86))
        } else {
            (Vec3::new(1.08, 0.15, 2.45), Vec3::Y * 0.09)
        };
        tr.translation = world(at) + facing * offset;
        tr.rotation = facing;
        tr.scale = size;
        vis.set_if_neq(Visibility::Inherited);
    }
}

#[test]
fn the_gap_sits_on_the_front_slope_and_the_boards_in_the_yard() {
    let feed = Feed::at(42, 0);
    let d = &feed.data;
    let j = d.rooms.iter().position(|r| r.key == "reach-red").unwrap();
    let r = &d.rooms[j];
    let wall = interior::wall_height(d, j);
    let (gap, _, size, roof) = piece(d, j, wall, 0);
    assert!(roof && gap.y > wall && gap.z > 0. && size.x > 1.);
    // The gap is on the half of the house away from the door.
    assert!(gap.x * r.door_x as f32 <= 0.);
    for k in RAFTERS + 1..PER_HOUSE {
        let (board, _, _, roof) = piece(d, j, wall, k);
        assert!(!roof && board.y < 0.3 && board.z > r.depth as f32 / 2.);
    }
}
