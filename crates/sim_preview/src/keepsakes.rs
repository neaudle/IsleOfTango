//! Keepsakes and personal bags (docs/visual/blender-props/README.md, batch 5)
//! drawn where the kernel says they are.
//!
//! * The shelf on top of each home's peg rail, by the door, holds the
//!   trinkets its residents own and a postcard someone sent them. A
//!   beachcombing find appears there when it comes home, and leaves the
//!   shelf for another home when it is given away.
//! * The home table shows a real carving project at its current stage: a
//!   roughed blank, the two pieces of a split prototype, or a later shallow
//!   relief. Each visible stage follows the item the resident actually owns.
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
    Card,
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
    arms: Query<&Transform, Without<Hang>>,
    mut bags: Query<(&Hang, &ChildOf, &mut Transform)>,
) {
    for (bag, parent, mut tr) in &mut bags {
        let Ok(arm) = arms.get(parent.parent()) else {
            continue;
        };
        let undo = arm.rotation.inverse();
        tr.rotation = undo * Quat::from_rotation_y(-FRAC_PI_2);
        tr.translation = bag.fist + undo * (-Vec3::Y * HANDLE_GRIP);
    }
}

/// A postcard held upright in the hand, address side out, to spawn under
/// the resident's grip.
pub fn held_card(server: &AssetServer, person: usize, figure_scale: f32) -> impl Bundle {
    (
        SceneRoot(server.load(POSTCARD)),
        // Stood on its long edge, its lower outer corner pinched in the
        // fist and the address side facing forward: the card rises just
        // in front of the knuckles, so the fist still shows below it.
        Transform::from_xyz(0.06, 0.1, 0.035)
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
        // Stood up against the wall behind the urchin, stamp top right.
        put(
            rail * Transform::from_xyz(0.42, SHELF + 0.05, -0.14)
                .with_rotation(Quat::from_rotation_x(FRAC_PI_2)),
            card.clone(),
            (
                Some(HomeKeepsake {
                    residents: residents.clone(),
                    shown: Shown::Card,
                    room: None,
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
    mut shelf: Query<(&HomeKeepsake, &mut Visibility), (Without<Bag>, Without<HeldCard>)>,
    mut bags: Query<
        (&Bag, &mut Visibility, &mut Transform),
        (Without<HomeKeepsake>, Without<HeldCard>),
    >,
    mut cards: Query<(&HeldCard, &mut Visibility), (Without<HomeKeepsake>, Without<Bag>)>,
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
            Shown::Card => poses[i].cards > 0,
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
        v.set_if_neq(vis(at_home != bag.worn));
        if let Some((bare, over)) = bag.over_coat {
            let at = if coated.contains(&bag.owner) {
                over
            } else {
                bare
            };
            if tr.translation != at {
                tr.translation = at;
            }
        }
    }
    for (HeldCard(i), mut v) in &mut cards {
        v.set_if_neq(vis(poses[*i].postcard));
    }
}

/// Who `--capture-keepsakes` follows: the backpack and tote owners by name,
/// and for `postcard` whoever is carrying someone's postcard at the feed's
/// minute.
pub fn capture_resident(feed: &Feed, shot: &str) -> Option<usize> {
    let name = match shot {
        "backpack" => "Eva Holt",
        "tote" => "Finn Holt",
        "postcard" => return feed.view.poses.iter().position(|a| a.postcard),
        _ => return None,
    };
    feed.data
        .people
        .iter()
        .find(|p| p.name == name)
        .map(|p| p.id)
}

pub fn capture_feed(seed: u64, shot: &str) -> Option<Feed> {
    let mut sim = sim_core::Sim::new(seed, sim_core::ISLAND);
    let data = &sim.state().data;
    let resident = match shot {
        "backpack" => data.people.iter().position(|p| p.name == "Eva Holt"),
        "tote" => data.people.iter().position(|p| p.name == "Finn Holt"),
        _ => None,
    };
    if resident.is_none() && !matches!(shot, "shelf" | "postcard") {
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
        let outdoors = |i: usize| {
            let room = sim.get(i).room;
            let data = &sim.state().data;
            room != data.people[i].home && data.rooms[room].outdoor
        };
        let ready = if shot == "postcard" {
            // A carrier out on the path with the card in hand, so it shows
            // against open ground rather than inside a cutaway.
            let carrier = (0..sim.state().data.people.len())
                .find(|&i| sim.get(i).postcard.is_some() && outdoors(i));
            if let Some(i) = carrier {
                let card = sim.get(i).postcard.expect("carrier has a card");
                let people = &sim.state().data.people;
                println!(
                    "Postcard capture: resident {i} {} carries postcard thing {} from {} to {} at minute {minute}",
                    people[i].name,
                    card.thing,
                    people[card.sender].name,
                    people[card.recipient].name,
                );
            }
            carrier.is_some()
        } else if let Some(i) = resident {
            outdoors(i)
        } else {
            shelf_owners.iter().any(|&i| {
                items
                    .iter()
                    .any(|&item| sim.get(i).inventory[item].count > 0)
            })
        };
        if ready {
            if let Some(i) = resident {
                let name = &sim.state().data.people[i].name;
                println!(
                    "Keepsakes capture: resident {i} {name} wears the {shot} at minute {minute}"
                );
            }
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

#[test]
fn carving_displays_match_the_three_real_project_stages() {
    let keys = CARVINGS.map(|(key, _, _, _)| key);
    let models = CARVINGS.map(|(_, path, _, _)| path);
    assert_eq!(keys, sim_core::CARVING_PIECES);
    assert_ne!(models[0], models[1]);
    assert_ne!(models[1], models[2]);
    assert_ne!(models[0], models[2]);
    for (key, path) in keys.into_iter().zip(models) {
        assert!(path.starts_with("models/tango/fungus/"), "{key}: {path}");
        let asset = path
            .strip_prefix("models/tango/")
            .and_then(|path| path.strip_suffix("#Scene0"))
            .unwrap_or_else(|| panic!("{key}: invalid scene path {path}"));
        let glb = crate::tango_models::read(asset);
        assert!(glb.triangles > 0, "{key}: {asset} has no geometry");
        let size = std::array::from_fn::<_, 3, _>(|axis| glb.max[axis] - glb.min[axis]);
        assert!(
            size.iter().all(|&dimension| dimension > 0.01),
            "{key}: {asset} has an implausibly flat/empty extent {size:?}"
        );
    }
}

#[test]
fn simultaneous_carving_projects_fit_in_distinct_home_table_lanes() {
    // Typical home table surface, 2.92 m wide and 1.38 m deep.
    let table = Vec2::ZERO;
    let half_width = 2.92 / 2.;
    let half_depth = 1.38 / 2.;
    for owners in 1..=8 {
        let mut spots = Vec::new();
        for owner in 0..owners {
            for &(_, _, x, angle) in &CARVINGS {
                let spot = carving_spot(table, owner, owners, x, angle);
                // GLBs are at most ~16 cm long / 6 cm deep; leave a small
                // edge margin rather than clipping a prop through the table.
                assert!(spot.translation.x.abs() + 0.09 < half_width);
                assert!(spot.translation.z.abs() + 0.04 < half_depth);
                spots.push(spot.translation);
            }
        }
        for (index, a) in spots.iter().enumerate() {
            for b in &spots[index + 1..] {
                assert!(
                    (a.x - b.x).abs() > 0.18 || (a.z - b.z).abs() > 0.08,
                    "two project objects overlap on a {owners}-resident table: {a:?} / {b:?}"
                );
            }
        }
    }
}
