//! A storm-stripped roof seen from outside. For each house the kernel lists
//! in `Frame::stripped`, half of the front roof slope shows a dark gap and
//! the torn boards lie in the yard below. A house whose rafters held keeps
//! them across the gap. Where they snapped, the look follows the rebuild
//! (`sim_core` `storm_rebuild.rs`): the broken rafters lie in the yard, then
//! props lean on the front wall, a stack of fresh driftwood appears when the
//! builder brings it, and new rafters go up over the gap. Once a crew boards
//! it over, the gap gives way to a patch of pale new boards for a few days.
//! Nothing is kept between frames: the pieces are a pure function of the
//! frame.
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
/// another before the first is mended, and the freshly mended ones.
const HOUSES: usize = 4;
const RAFTERS: usize = 4;
const BOARDS: usize = 6;
const PROPS: usize = 2;
const STACK: usize = 3;
// Piece numbers within a house, in order: the gap, rafters, thrown boards,
// props, the timber stack, and the new-board patch.
const FIRST_BOARD: usize = 1 + RAFTERS;
const FIRST_PROP: usize = FIRST_BOARD + BOARDS;
const FIRST_STACK: usize = FIRST_PROP + PROPS;
const PATCH: usize = FIRST_STACK + STACK;
const PER_HOUSE: usize = PATCH + 1;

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

/// What a house shows: the damage and the rebuild stage, with whether the
/// builder has the timber at the house right now; or a fresh repair.
#[derive(Clone, Copy, Debug, PartialEq)]
enum StormLook {
    Broken(Option<sim_core::Rebuild>, bool),
    Fresh,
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
    let fresh = materials.add(Color::srgb(0.88, 0.78, 0.60));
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
                    k if k < FIRST_BOARD => rafter.clone(),
                    k if k < FIRST_PROP => board.clone(),
                    k if k < FIRST_STACK => rafter.clone(),
                    _ => fresh.clone(),
                }),
                Transform::default(),
                Visibility::Hidden,
            ));
        }
    }
}

/// Where one piece sits in the house's own frame (front wall at +Z), its
/// rotation and size, and whether it belongs to the roof (and so hides with
/// the roof cutaway); None when this look doesn't show it. `side` is the
/// half of the house away from the door.
fn piece(
    d: &sim_core::Content,
    room: usize,
    wall: f32,
    k: usize,
    look: StormLook,
) -> Option<(Vec3, Quat, Vec3, bool)> {
    use sim_core::RoofWork as W;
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
    let (work, timber_here) = match look {
        StormLook::Broken(work, here) => (work.map(|w| w.stage), here),
        StormLook::Fresh => {
            // Pale new boards where the gap was.
            let at = top + tilt * Vec3::new(side * w / 4., 0.21, slope / 2.);
            return (k == PATCH).then_some((at, tilt, Vec3::new(span, 0.06, slope * 0.7), true));
        }
    };
    if k == 0 {
        let at = top + tilt * Vec3::new(side * w / 4., 0.19, slope / 2.);
        Some((at, tilt, Vec3::new(span, 0.06, slope * 0.7), true))
    } else if k < FIRST_BOARD {
        match work {
            // Sound rafters, old or newly raised, span the gap.
            None | Some(W::Board) => {
                let step = span / RAFTERS as f32;
                let x = side * w / 4. + (k as f32 - 0.5 - RAFTERS as f32 / 2.) * step;
                let at = top + tilt * Vec3::new(x, 0.27, slope / 2.);
                Some((at, tilt, Vec3::new(0.14, 0.14, slope * 0.72), true))
            }
            // Two snapped rafters lie broken among the boards until the crew
            // clears them.
            Some(W::Shore) if k <= 2 => {
                let b = k as f32;
                let x = side * (w / 4. + 0.6 * b - 0.9);
                let z = l / 2. + 1.2 + 0.8 * b;
                let lie = Quat::from_rotation_y(1.1 + 0.9 * b) * Quat::from_rotation_x(0.12);
                Some((
                    Vec3::new(x, 0.12, z),
                    lie,
                    Vec3::new(0.14, 0.14, slope * 0.4),
                    false,
                ))
            }
            _ => None,
        }
    } else if k < FIRST_PROP {
        // Thrown boards lie in the yard below the gap, clear of the door.
        let b = (k - FIRST_BOARD) as f32;
        let x = side * (w / 4. + (b * 1.7).sin() * w * 0.12);
        let z = l / 2. + 0.9 + (b * 0.9).cos().abs() * 2.;
        let lie = Quat::from_rotation_y(0.4 + b * 0.83) * Quat::from_rotation_z(0.05 * (b - 2.));
        let at = Vec3::new(x, 0.06 + 0.06 * (b % 2.), z);
        Some((at, lie, Vec3::new(2.1, 0.06, 0.3), false))
    } else if k < FIRST_STACK {
        // Props lean from the yard up to the eaves under the gap once the
        // crew has shored the wall, until the boards are back on.
        if !matches!(work, Some(W::Fetch | W::Frame | W::Board)) {
            return None;
        }
        let out = 1.3;
        let lean = (out / wall).atan();
        let length = wall.hypot(out);
        let x = side * w / 4. + if k == FIRST_PROP { -0.9 } else { 0.9 };
        let at = Vec3::new(x, wall / 2., l / 2. + out / 2.);
        Some((
            at,
            Quat::from_rotation_x(-lean),
            Vec3::new(0.16, length, 0.16),
            false,
        ))
    } else if k < PATCH {
        // The builder's driftwood, stacked in the yard while they raise the
        // frame with it.
        if work != Some(W::Frame) || !timber_here {
            return None;
        }
        let n = (k - FIRST_STACK) as f32;
        let at = Vec3::new(side * (w / 4. + 1.4), 0.07 + 0.13 * n, l / 2. + 2.6);
        Some((
            at,
            Quat::from_rotation_y(0.08 * n),
            Vec3::new(2.4, 0.12, 0.26),
            false,
        ))
    } else {
        None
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
    let houses: Vec<(usize, StormLook)> = f
        .stripped
        .iter()
        .map(|&(room, _, work)| {
            let street = d.rooms[room].parent;
            let here = work
                .filter(|w| w.stage == sim_core::RoofWork::Frame)
                .and_then(|w| f.poses.get(w.carrier?))
                .is_some_and(|p| p.room == street);
            (room, StormLook::Broken(work, here))
        })
        .chain(
            f.storm_mended
                .iter()
                .filter(|(_, _, fresh)| *fresh)
                .map(|&(room, ..)| (room, StormLook::Fresh)),
        )
        .collect();
    for (p, mut tr, mut vis) in &mut pieces {
        let Some(&(room, look)) = houses.get(p.house).filter(|_| !plain) else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        let r = &d.rooms[room];
        let Some((at, rot, size, roof)) = piece(d, room, interior::wall_height(d, room), p.k, look)
        else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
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
    use sim_core::{Rebuild, RoofWork};
    let feed = Feed::at(42, 0);
    let d = &feed.data;
    let j = d.rooms.iter().position(|r| r.key == "reach-red").unwrap();
    let r = &d.rooms[j];
    let wall = interior::wall_height(d, j);
    let repair = StormLook::Broken(None, false);
    let (gap, _, size, roof) = piece(d, j, wall, 0, repair).unwrap();
    assert!(roof && gap.y > wall && gap.z > 0. && size.x > 1.);
    // The gap is on the half of the house away from the door.
    assert!(gap.x * r.door_x as f32 <= 0.);
    for k in FIRST_BOARD..FIRST_PROP {
        let (board, _, _, roof) = piece(d, j, wall, k, repair).unwrap();
        assert!(!roof && board.y < 0.3 && board.z > r.depth as f32 / 2.);
    }
    // A repair keeps its rafters on the roof and shows no rebuild pieces.
    assert!(piece(d, j, wall, 1, repair).unwrap().3);
    assert!((FIRST_PROP..PER_HOUSE).all(|k| piece(d, j, wall, k, repair).is_none()));
    // Each rebuild stage looks different from the street.
    let stage = |stage, here| {
        StormLook::Broken(
            Some(Rebuild {
                stage,
                ..Rebuild::default()
            }),
            here,
        )
    };
    let shown = |look| {
        (0..PER_HOUSE)
            .filter(|&k| piece(d, j, wall, k, look).is_some())
            .collect::<Vec<_>>()
    };
    let snapped = piece(d, j, wall, 1, stage(RoofWork::Shore, false)).unwrap();
    assert!(
        !snapped.3 && snapped.0.y < 0.3,
        "snapped rafters lie in the yard"
    );
    let looks = [
        shown(stage(RoofWork::Shore, false)),
        shown(stage(RoofWork::Fetch, false)),
        shown(stage(RoofWork::Frame, true)),
        shown(stage(RoofWork::Board, false)),
        shown(StormLook::Fresh),
    ];
    for (a, b) in looks.iter().zip(&looks[1..]) {
        assert_ne!(a, b);
    }
    assert_eq!(shown(stage(RoofWork::Frame, false)), looks[1]);
    assert_eq!(looks[4], vec![PATCH]);
    // Props reach from the yard up to the eaves at the front wall.
    let (prop, _, size, _) = piece(d, j, wall, FIRST_PROP, stage(RoofWork::Fetch, false)).unwrap();
    assert!(prop.z > r.depth as f32 / 2. && size.y >= wall);
}
