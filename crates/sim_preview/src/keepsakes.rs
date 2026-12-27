//! Keepsakes and personal bags (reference/visual/blender-props/README.md, batch 5)
//! drawn where the kernel says they are.
//!
//! * The shelf on top of each home's peg rail, by the door, holds the
//!   trinkets its residents own. A
//!   beachcombing find appears there when it comes home, and leaves the
//!   shelf for another home when it is given away.
//! * The home table shows a real carving project at its current stage: a
//!   roughed blank, the two pieces of a split prototype, or a later shallow
//!   relief. Each visible stage follows the item the resident actually owns.
//! * A resident with a backpack or shopping bag of their own wears it while
//!   away and leaves it on the floor under the coats when home. Stopped
//!   indoors anywhere else, a backpack stands by their feet (`set_down`).
//!
//! The models are true size, as with the household goods.
use std::f32::consts::{FRAC_PI_2, PI};

use bevy::prelude::*;
use sim_core::Content;

use crate::{
    Feed, furniture,
    interior::{self, FLOOR},
    scene::{Part, center, facing},
};

/// Trinket item key, model, and spot on the peg rail's shelf in the rail's
/// own frame (front +Z, shelf top at `SHELF`). Largest at the cape end.
const TRINKETS: [(&str, &str, [f32; 2]); 7] = [
    (
        "whale-vertebra",
        "models/tango/keepsakes/whale_vertebra.glb#Scene0",
        [-0.58, -0.04],
    ),
    (
        "glass-float",
        "models/tango/keepsakes/glass_float.glb#Scene0",
        [-0.2, -0.04],
    ),
    (
        "driftwood-burl",
        "models/tango/keepsakes/driftwood_burl.glb#Scene0",
        [0.17, -0.04],
    ),
    (
        "urchin-test",
        "models/tango/keepsakes/urchin_test.glb#Scene0",
        [0.42, -0.02],
    ),
    (
        "ptarmigan-feather",
        "models/tango/keepsakes/ptarmigan_feather.glb#Scene0",
        [0.6, -0.08],
    ),
    (
        "agate-pebble",
        "models/tango/keepsakes/agate_pebble.glb#Scene0",
        [0.6, 0.02],
    ),
    (
        "chiton-plate",
        "models/tango/keepsakes/chiton_plate.glb#Scene0",
        [0.72, 0.],
    ),
];

/// The home-table carving project, drawn as the actual stage the resident
/// owns. The split model is one authored scene containing both fragments of
/// the single split-carving Thing; it is not a second piece of simulated stock.
const CARVINGS: [(&str, &str, f32, f32); 3] = [
    (
        "carving-blank",
        "models/tango/fungus/carving-blank.glb#Scene0",
        -0.52,
        -0.25,
    ),
    (
        "split-carving",
        "models/tango/fungus/carving-split.glb#Scene0",
        0.0,
        0.45,
    ),
    (
        "shallow-carving",
        "models/tango/fungus/carving-shallow.glb#Scene0",
        0.52,
        0.15,
    ),
];

/// Separate lanes for multiple residents' simultaneous projects on their
/// shared home table. Models are roughly 16 cm long, with their narrow side
/// along the lane, so 18 cm leaves a little breathing room.
const CARVING_OWNER_PITCH: f32 = 0.18;

/// Container category and the model drawn for it.
const BAGS: [(&str, &str); 2] = [
    ("backpack", "models/tango/keepsakes/backpack.glb#Scene0"),
    ("bag", "models/tango/keepsakes/tote.glb#Scene0"),
];

/// Top of the peg rail's shelf board (scripts/blender-props.py `peg_rail`).
const SHELF: f32 = 1.9;

/// What one displayed home item represents.
#[derive(Clone, Copy, PartialEq)]
enum Shown {
    Item(usize),
}

/// An item displayed in a home, shown only while one of its residents owns it.
#[derive(Component)]
pub struct HomeKeepsake {
    residents: Vec<usize>,
    shown: Shown,
    /// Carving projects are real `ThingRecord`s on this home's table, not
    /// merely items in a resident's inventory.
    room: Option<usize>,
}

/// Stage-specific carving geometry, tied to one resident's actual project.
/// At most one object of each stage is possible per resident, but different
/// residents can each be working on their own blank or split piece.
fn carving_spot(table: Vec2, owner: usize, owners: usize, x: f32, angle: f32) -> Transform {
    let lane = (owner as f32 - (owners.saturating_sub(1) as f32 / 2.)) * CARVING_OWNER_PITCH;
    Transform::from_xyz(table.x + x, 0.95, table.y + lane)
        .with_rotation(Quat::from_rotation_y(angle))
}

/// A resident's own bag: worn on the figure, or set down at home.
#[derive(Component)]
pub struct Bag {
    owner: usize,
    worn: bool,
    /// For a worn backpack, where it sits on the bare back and where it sits
    /// over a raincoat or poncho, whose box stands well proud of the back.
    over_coat: Option<(Vec3, Vec3)>,
}

impl Bag {
    /// Whose back this is on, if it is a backpack on a figure.
    pub(crate) fn worn_pack(&self) -> Option<usize> {
        (self.worn && self.over_coat.is_some()).then_some(self.owner)
    }
}

/// A shopping bag hung from the fist of the arm it is a child of. `fist`
/// is the middle of the fist in the arm's frame; `hang` keeps the bag
/// upright below it however the arm swings.
#[derive(Component)]
pub struct Hang {
    fist: Vec3,
}

/// The tote's handles reach 0.5 m above its base; the fist closes a little
/// below their top.
const HANDLE_GRIP: f32 = 0.47;

/// Depth of the backpack model, front to back, halved: the pack's centre
/// sits this far behind the surface it rests on, less a centimetre pressed
/// into the cloth so no gap shows from the side.
const PACK_HALF_DEPTH: f32 = 0.14;

/// The backpack's height; its top meets the shoulders.
const PACK_DROP: f32 = 0.57;

/// The model of the bag this resident owns, if any, and whether it is the
/// shopping bag (carried at the side) rather than a backpack.
pub fn bag_of(data: &Content, person: usize) -> Option<(&'static str, bool)> {
    data.containers
        .iter()
        .filter(|c| c.owner == Some(person))
        .find_map(|c| {
            BAGS.iter()
                .find(|(category, _)| *category == c.category)
                .map(|&(category, path)| (path, category == "bag"))
        })
}

/// The worn backpack, to spawn as a figure child. `back` is the middle of
/// the figure's back surface at shoulder height and `coat_back` how far back
/// a worn raincoat reaches, both in figure space. A shopping bag is not worn
/// on the body; see `hung`.
pub fn worn(
    server: &AssetServer,
    data: &Content,
    person: usize,
    back: Vec3,
    coat_back: f32,
    figure_scale: f32,
) -> Option<impl Bundle> {
    let (path, tote) = bag_of(data, person)?;
    if tote {
        return None;
    }
    // The figure faces +Z; the flap and pocket face away from the body.
    let bare = back + Vec3::new(0., -PACK_DROP, -PACK_HALF_DEPTH);
    let coated = Vec3::new(bare.x, bare.y, coat_back - PACK_HALF_DEPTH);
    Some((
        SceneRoot(server.load(path)),
        Transform::from_translation(bare)
            .with_rotation(Quat::from_rotation_y(PI))
            .with_scale(Vec3::splat(figure_scale.recip())),
        Visibility::Hidden,
        Bag {
            owner: person,
            worn: true,
            over_coat: Some((bare, coated)),
        },
    ))
}

/// The shopping bag carried by its handles in the left fist, to spawn as a
/// child of the left arm. `fist` is the middle of that fist in the arm's
/// frame. Backpacks are worn instead; see `worn`.
pub fn hung(
    server: &AssetServer,
    data: &Content,
    person: usize,
    fist: Vec3,
    figure_scale: f32,
) -> Option<impl Bundle> {
    let (path, tote) = bag_of(data, person)?;
    if !tote {
        return None;
    }
    Some((
        SceneRoot(server.load(path)),
        // Posed by `hang` each frame; this is the arm at rest.
        Transform::from_translation(fist - Vec3::Y * HANDLE_GRIP)
            .with_rotation(Quat::from_rotation_y(-FRAC_PI_2))
            .with_scale(Vec3::splat(figure_scale.recip())),
        Visibility::Hidden,
        Bag {
            owner: person,
            worn: true,
            over_coat: None,
        },
        Hang { fist },
    ))
}

/// Keep each hung bag plumb below its fist: undo the arm's swing about the
/// shoulder so the bag turns about the handles instead, its broad side
/// running fore and aft along the leg. Runs after the arms are posed.
pub fn hang(
    chain: Query<(&Transform, Option<&ChildOf>), Without<Hang>>,
    mut bags: Query<(&Hang, &ChildOf, &mut Transform)>,
) {
    for (bag, parent, mut tr) in &mut bags {
        let undo = crate::hand_objects::upright(&chain, parent.parent());
        tr.rotation = undo * Quat::from_rotation_y(-FRAC_PI_2);
        tr.translation = bag.fist + undo * (-Vec3::Y * HANDLE_GRIP);
    }
}

/// Every home with a peg rail, its residents and the rail's pose.
fn homes(data: &Content) -> Vec<(usize, Vec<usize>, Transform)> {
    (0..data.rooms.len())
        .filter(|&j| interior::home_door(data, j))
        .filter_map(|j| {
            let residents: Vec<usize> = data
                .people
                .iter()
                .filter(|p| p.home == j)
                .map(|p| p.id)
                .collect();
            if residents.is_empty() {
                return None;
            }
            let room = &data.rooms[j];
            let size = Vec2::new(room.width as f32, room.depth as f32);
            let rail = furniture::home_fixtures(size, room.door_x as f32)[2].pose;
            Some((j, residents, rail))
        })
        .collect()
}

pub fn build(mut commands: Commands, server: Res<AssetServer>, feed: Res<Feed>) {
    let data = &feed.data;
    let trinkets: Vec<_> = TRINKETS
        .iter()
        .filter_map(|&(key, path, at)| Some((data.item_id(key)?, server.load::<Scene>(path), at)))
        .collect();
    for (j, residents, rail) in homes(data) {
        let room = &data.rooms[j];
        let q = facing(data, j);
        let mut put =
            |local: Transform, scene: Handle<Scene>, extra: (Option<HomeKeepsake>, Option<Bag>)| {
                let mut child = commands.spawn((SceneRoot(scene), Visibility::Hidden));
                if let Some(shelf) = extra.0 {
                    child.insert(shelf);
                }
                if let Some(bag) = extra.1 {
                    child.insert(bag);
                }
                let child = child.id();
                // The room's cutaway drives the parent's visibility; ownership
                // drives the model's own.
                commands
                    .spawn((
                        Transform::from_translation(
                            center(room) + q * (local.translation + FLOOR * Vec3::Y),
                        )
                        .with_rotation(q * local.rotation)
                        .with_scale(local.scale),
                        Visibility::Inherited,
                        Part {
                            room: j,
                            roof: false,
                            wall: false,
                        },
                    ))
                    .add_child(child);
            };
        for (item, scene, [x, z]) in &trinkets {
            put(
                rail * Transform::from_xyz(*x, SHELF, *z),
                scene.clone(),
                (
                    Some(HomeKeepsake {
                        residents: residents.clone(),
                        shown: Shown::Item(*item),
                        room: None,
                    }),
                    None,
                ),
            );
        }
        let table = furniture::home_table(Vec2::new(room.width as f32, room.depth as f32));
        for (owner, &resident) in residents.iter().enumerate() {
            for &(key, path, x, angle) in &CARVINGS {
                if let Some(item) = data.item_id(key) {
                    put(
                        carving_spot(table, owner, residents.len(), x, angle),
                        server.load(path),
                        (
                            Some(HomeKeepsake {
                                residents: vec![resident],
                                shown: Shown::Item(item),
                                room: Some(j),
                            }),
                            None,
                        ),
                    );
                }
            }
        }
        // Bags go on the floor under the coats, clear of the sea boots.
        let mut side = [-0.5, 0.5].into_iter();
        for &owner in &residents {
            let Some((path, _)) = bag_of(data, owner) else {
                continue;
            };
            let Some(x) = side.next() else {
                break;
            };
            put(
                rail * Transform::from_xyz(x, 0., 0.05),
                server.load(path),
                (
                    None,
                    Some(Bag {
                        owner,
                        worn: false,
                        over_coat: None,
                    }),
                ),
            );
        }
    }
}

/// Keepsakes follow ownership; bags follow their owner in and out.
pub fn show(
    feed: Res<Feed>,
    walk: Res<crate::activity::Walking>,
    rests: Res<crate::set_down::Rests>,
    mut shelf: Query<(&HomeKeepsake, &mut Visibility), Without<Bag>>,
    mut bags: Query<(&Bag, &mut Visibility, &mut Transform), Without<HomeKeepsake>>,
) {
    let poses = &feed.view.poses;
    let data = &feed.data;
    let vis = |on: bool| {
        if on {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        }
    };
    for (spot, mut v) in &mut shelf {
        let owned = spot.residents.iter().any(|&i| match spot.shown {
            Shown::Item(item) => spot.room.map_or_else(
                || poses[i].trinkets.contains(&item),
                |room| {
                    feed.view.storied_objects.iter().any(|thing| {
                        thing.owner == sim_core::Owner::Person(i)
                            && thing.item == Some(item)
                            && thing.place == sim_core::Place::Room(room)
                    })
                },
            ),
        });
        v.set_if_neq(vis(owned));
    }
    // Who has a raincoat or poncho on, so a backpack sits over it rather
    // than inside its box.
    let coats: Vec<usize> = (0..data.items.len())
        .filter(|&k| data.items[k].category == "outerwear")
        .collect();
    let coated: std::collections::BTreeSet<usize> = feed
        .view
        .storied_objects
        .iter()
        .filter(|thing| thing.item.is_some_and(|item| coats.contains(&item)))
        .filter_map(|thing| match thing.place {
            sim_core::Place::Worn(i) => Some(i),
            _ => None,
        })
        .collect();
    for (bag, mut v, mut tr) in &mut bags {
        let at_home = poses[bag.owner].room == data.people[bag.owner].home;
        let playing = crate::field_game::player(&feed.view, bag.owner).is_some()
            || crate::ring::at_rope(&feed.view, bag.owner).is_some()
            || crate::school::playing(&feed.view, bag.owner).is_some();
        // A pack stood on the floor beside its owner is not also on their
        // back (`set_down`).
        let off = bag.worn_pack().is_some_and(|owner| rests.off(owner));
        v.set_if_neq(vis(at_home != bag.worn && !playing && !off));
        if let Some((bare, over)) = bag.over_coat {
            let worn = if coated.contains(&bag.owner) {
                over
            } else {
                bare
            };
            // Nobody eats lunch with a pack on. On a yard bench it comes off
            // as they sit and stands on the boards behind them, and goes
            // back on as they rise.
            let lowered = walk.2.get(bag.owner).map_or(0., |s| -s.lowered()).max(0.);
            let at = if lowered > 0. && crate::hall_yard::seat(data, &poses[bag.owner]) {
                // Metres to the figure's own units.
                let k = tr.scale.x;
                let down = Vec3::new(0.3 * k, lowered * k, worn.z - 0.42 * k);
                worn.lerp(down, (lowered / 0.2).min(1.))
            } else {
                worn
            };
            if tr.translation != at {
                tr.translation = at;
            }
        }
    }
}



#[test]
fn a_bag_hangs_from_the_fist_through_elbow_and_wrist_motion() {
    use bevy::ecs::system::RunSystemOnce;
    let mut world = World::new();
    let yaw = Quat::from_rotation_y(1.2);
    let root = world.spawn(Transform::from_rotation(yaw)).id();
    let shoulder = Quat::from_rotation_x(0.6);
    let arm = world.spawn((ChildOf(root), Transform::from_rotation(shoulder))).id();
    let elbow = Quat::from_rotation_z(-0.7);
    let forearm = world.spawn((ChildOf(arm), Transform::from_rotation(elbow))).id();
    let mount = world.spawn((ChildOf(forearm), Transform::IDENTITY)).id();
    let fist = Vec3::new(-0.03, -0.48, 0.1);
    let bag = world.spawn((ChildOf(mount), Hang { fist }, Transform::IDENTITY)).id();
    for pitch in [-0.4, 0., 0.8] {
        let wrist = Quat::from_rotation_x(pitch);
        world.get_mut::<Transform>(mount).unwrap().rotation = wrist;
        world.run_system_once(hang).unwrap();
        let pose = world.get::<Transform>(bag).unwrap();
        let frame = yaw * shoulder * elbow * wrist;
        let drop = frame * (pose.translation - fist);
        assert!(drop.abs_diff_eq(-Vec3::Y * HANDLE_GRIP, 1e-5));
        assert!((frame * pose.rotation).abs_diff_eq(yaw * Quat::from_rotation_y(-FRAC_PI_2), 1e-5));
    }
}
