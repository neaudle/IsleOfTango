//! Keepsakes and personal bags (docs/visual/blender-props/README.md, batch 5)
//! drawn where the kernel says they are.
//!
//! * The shelf on top of each home's peg rail, by the door, holds the
//!   trinkets its residents own and a postcard someone sent them. A
//!   beachcombing find appears there when it comes home, and leaves the
//!   shelf for another home when it is given away.
//! * A resident with a backpack or shopping bag of their own wears it while
//!   away and leaves it on the floor under the coats when home.
//! * A resident carrying someone's postcard holds it up in their hand.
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
const POSTCARD: &str = "models/tango/keepsakes/postcard.glb#Scene0";

/// Container category and the model drawn for it.
const BAGS: [(&str, &str); 2] = [
    ("backpack", "models/tango/keepsakes/backpack.glb#Scene0"),
    ("bag", "models/tango/keepsakes/tote.glb#Scene0"),
];

/// Top of the peg rail's shelf board (scripts/blender-props.py `peg_rail`).
const SHELF: f32 = 1.9;

/// What one shelf spot shows.
#[derive(Clone, Copy, PartialEq)]
enum Shown {
    Trinket(usize),
    Card,
}

/// A keepsake spot on one home's shelf, shown while a resident of that home
/// owns it.
#[derive(Component)]
pub struct ShelfKeepsake {
    residents: Vec<usize>,
    shown: Shown,
}

/// A resident's own bag: worn on the figure, or set down at home.
#[derive(Component)]
pub struct Bag {
    owner: usize,
    worn: bool,
}

/// A postcard in a carrier's hand.
#[derive(Component)]
pub struct HeldCard(pub usize);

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

/// The worn bag, to spawn as a figure child: on the back for a backpack,
/// slung at the left side for a shopping bag. `back` is the middle of the
/// figure's back at shoulder-blade height and `side` just outside its left
/// shoulder, both in figure space.
pub fn worn(
    server: &AssetServer,
    data: &Content,
    person: usize,
    back: Vec3,
    side: Vec3,
    figure_scale: f32,
) -> Option<impl Bundle> {
    let (path, tote) = bag_of(data, person)?;
    // The figure faces +Z; the bag's front (flap, pocket) faces away from
    // the body. The tote turns edge-on so its broad side runs fore and aft.
    let pose = if tote {
        Transform::from_translation(side - Vec3::Y * 0.75)
            .with_rotation(Quat::from_rotation_y(-FRAC_PI_2))
    } else {
        Transform::from_translation(back + Vec3::new(0., -0.42, -0.12))
            .with_rotation(Quat::from_rotation_y(PI))
    };
    Some((
        SceneRoot(server.load(path)),
        pose.with_scale(Vec3::splat(figure_scale.recip())),
        Visibility::Hidden,
        Bag {
            owner: person,
            worn: true,
        },
    ))
}

/// A postcard held upright in the hand, address side out, to spawn under
/// the resident's grip.
pub fn held_card(server: &AssetServer, person: usize, figure_scale: f32) -> impl Bundle {
    (
        SceneRoot(server.load(POSTCARD)),
        // Stood on its long edge in front of the fist.
        Transform::from_xyz(0., 0.05, 0.12)
            .with_rotation(Quat::from_rotation_x(FRAC_PI_2))
            .with_scale(Vec3::splat(figure_scale.recip())),
        Visibility::Hidden,
        HeldCard(person),
    )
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
    let card = server.load::<Scene>(POSTCARD);
    for (j, residents, rail) in homes(data) {
        let room = &data.rooms[j];
        let q = facing(data, j);
        let mut put = |local: Transform,
                       scene: Handle<Scene>,
                       extra: (Option<ShelfKeepsake>, Option<Bag>)| {
            let local = rail * local;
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
                    .with_rotation(q * local.rotation),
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
                Transform::from_xyz(*x, SHELF, *z),
                scene.clone(),
                (
                    Some(ShelfKeepsake {
                        residents: residents.clone(),
                        shown: Shown::Trinket(*item),
                    }),
                    None,
                ),
            );
        }
        // Stood up against the wall behind the urchin, stamp top right.
        put(
            Transform::from_xyz(0.42, SHELF + 0.05, -0.14)
                .with_rotation(Quat::from_rotation_x(FRAC_PI_2)),
            card.clone(),
            (
                Some(ShelfKeepsake {
                    residents: residents.clone(),
                    shown: Shown::Card,
                }),
                None,
            ),
        );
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
                Transform::from_xyz(x, 0., 0.05),
                server.load(path),
                (None, Some(Bag { owner, worn: false })),
            );
        }
    }
}

/// Keepsakes follow ownership; bags follow their owner in and out.
pub fn show(
    feed: Res<Feed>,
    mut shelf: Query<(&ShelfKeepsake, &mut Visibility), (Without<Bag>, Without<HeldCard>)>,
    mut bags: Query<(&Bag, &mut Visibility), (Without<ShelfKeepsake>, Without<HeldCard>)>,
    mut cards: Query<(&HeldCard, &mut Visibility), (Without<ShelfKeepsake>, Without<Bag>)>,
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
            Shown::Trinket(item) => poses[i].trinkets.contains(&item),
            Shown::Card => poses[i].cards > 0,
        });
        v.set_if_neq(vis(owned));
    }
    for (bag, mut v) in &mut bags {
        let at_home = poses[bag.owner].room == data.people[bag.owner].home;
        v.set_if_neq(vis(at_home != bag.worn));
    }
    for (HeldCard(i), mut v) in &mut cards {
        v.set_if_neq(vis(poses[*i].postcard));
    }
}

pub fn capture_resident(data: &Content, shot: &str) -> Option<usize> {
    let name = match shot {
        "backpack" => "Eva Holt",
        "tote" => "Finn Holt",
        _ => return None,
    };
    data.people.iter().find(|p| p.name == name).map(|p| p.id)
}

pub fn capture_feed(seed: u64, shot: &str) -> Option<Feed> {
    let mut sim = sim_core::Sim::new(seed, sim_core::ISLAND);
    let data = &sim.state().data;
    let resident = capture_resident(data, shot);
    if resident.is_none() && shot != "shelf" {
        return None;
    }
    let shelf_owners: Vec<_> = homes(data)
        .into_iter()
        .flat_map(|(_, residents, _)| residents)
        .collect();
    let items: Vec<_> = TRINKETS
        .iter()
        .filter_map(|(key, _, _)| data.item_id(key))
        .collect();
    for minute in (0..=14 * 1440).step_by(5) {
        sim.advance(minute);
        if !(8 * 60..17 * 60).contains(&(minute % 1440)) {
            continue;
        }
        let ready = if let Some(i) = resident {
            let room = sim.get(i).room;
            let data = &sim.state().data;
            room != data.people[i].home && data.rooms[room].outdoor
        } else {
            shelf_owners.iter().any(|&i| {
                items
                    .iter()
                    .any(|&item| sim.get(i).inventory[item].count > 0)
            })
        };
        if ready {
            return Some(Feed::from_sim(seed, sim, minute));
        }
    }
    None
}

pub fn capture_home(feed: &Feed) -> Option<usize> {
    let items: Vec<_> = TRINKETS
        .iter()
        .filter_map(|(key, _, _)| feed.data.item_id(key))
        .collect();
    homes(&feed.data)
        .into_iter()
        .find_map(|(room, residents, _)| {
            residents
                .iter()
                .any(|&i| {
                    items
                        .iter()
                        .any(|item| feed.view.poses[i].trinkets.contains(item))
                })
                .then_some(room)
        })
}

#[test]
fn every_keepsake_has_an_item_and_a_shelf() {
    let feed = Feed::at(42, 0);
    let data = &feed.data;
    for (key, _, [x, z]) in TRINKETS {
        let item = data.item_id(key).unwrap_or_else(|| panic!("{key} missing"));
        assert_eq!(data.items[item].category, "trinket");
        // On the 1.6 x 0.22 m shelf board.
        assert!(x.abs() < 0.8 && (-0.15..0.07).contains(&z), "{key}");
    }
    let homes = homes(data);
    assert!(!homes.is_empty());
    // Eva's backpack and Finn's shopping bag both have a model and a home
    // with a peg rail to be set down under.
    for (key, model) in [("Eva Holt", "backpack"), ("Finn Holt", "tote")] {
        let who = data.people.iter().position(|p| p.name == key).unwrap();
        let (path, _) = bag_of(data, who).unwrap_or_else(|| panic!("{key} has no bag"));
        assert!(path.contains(model), "{key}: {path}");
        assert!(
            homes
                .iter()
                .any(|(_, residents, _)| residents.contains(&who))
        );
    }
}
