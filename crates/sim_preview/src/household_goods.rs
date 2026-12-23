//! A home's household goods set out where they are used: the pot on the
//! stove, split wood beside it, the broom by the door, the basin by the wash
//! stand, soap on the stand, the mending box on the table and the small
//! tools on the top shelf. Each one shows only while the home's larder or
//! cupboard really holds it, so a home that has burned its last wood or lent
//! its pot reads as such from the room view.
//!
//! The models are true size (docs/visual/blender-props/README.md, batch 3):
//! next to the true-size stove and table they read as clutter, not props.
use std::f32::consts::{FRAC_PI_2, PI};

use bevy::prelude::*;
use sim_core::Content;

use crate::{
    Feed,
    activity::Grip,
    furniture,
    interior::FLOOR,
    scene::{Part, center, facing},
};

/// Item key and model for each good. Equipment first, then supplies.
const GOODS: [(&str, &str); 11] = [
    ("cooking-pot", "models/tango/goods/cooking_pot.glb#Scene0"),
    ("straw-broom", "models/tango/goods/straw_broom.glb#Scene0"),
    ("wash-basin", "models/tango/goods/wash_basin.glb#Scene0"),
    ("mending-kit", "models/tango/goods/mending_kit.glb#Scene0"),
    ("whetstone", "models/tango/goods/whetstone.glb#Scene0"),
    ("stove-wood", "models/tango/goods/stove_wood.glb#Scene0"),
    ("lye-soap", "models/tango/goods/lye_soap.glb#Scene0"),
    ("tarred-twine", "models/tango/goods/tarred_twine.glb#Scene0"),
    ("tool-oil", "models/tango/goods/tool_oil.glb#Scene0"),
    ("salad-greens", "models/tango/food/meal_greens.glb#Scene0"),
    ("green-salad", "models/tango/food/meal_greens.glb#Scene0"),
];

/// Top of the home shelf's highest board, which `furniture::Piece::blocks`
/// leaves empty, and of the stove's burner plates and the home table.
const SHELF_TOP: f32 = 2.65;
const BURNER_TOP: f32 = 1.47;
const TABLE_TOP: f32 = 0.95;

/// One good in one home, shown while either store holds it.
#[derive(Component)]
pub struct HouseholdGood {
    stores: [Option<usize>; 2],
    item: usize,
}

/// Where each good sits in a home of this size, in room coordinates on the
/// floor (`interior::FLOOR` is added when spawned). Mirrors the stove, shelf,
/// table, wash stand and door positions of `furniture::layout` and
/// `furniture::home_fixtures`.
fn spots(size: Vec2, door_x: f32, beds: &[[f64; 2]]) -> [Transform; GOODS.len()] {
    let (x, z) = (size.x / 2., size.y / 2.);
    let at = |px: f32, py: f32, pz: f32, yaw: f32| {
        Transform::from_xyz(px, py, pz).with_rotation(Quat::from_rotation_y(yaw))
    };
    // Stove: centre (x - 1.55, -z + 1.38), front +Z, kettle on the right
    // plate, flue at the back left. The pot takes the free left plate.
    let stove = Vec2::new(x - 1.55, -z + 1.38);
    // Split wood stacks on the floor left of the stove, cut ends out, unless
    // a bed stands there in a narrow home; then in front of the stove's
    // right side, by the wall.
    let clear = |p: Vec2| {
        beds.iter().all(|&[bx, bz]| {
            (p.x - bx as f32).abs() > 1.0 + 0.5 || (p.y - bz as f32).abs() > 1.75 + 0.3
        })
    };
    let wood = [Vec2::new(x - 3.2, -z + 0.55), Vec2::new(x - 0.6, -z + 2.85)]
        .into_iter()
        .find(|&p| clear(p))
        .unwrap_or(Vec2::new(x - 0.6, -z + 2.85));
    // The broom leans by the door on the side away from the peg rail.
    let broom_x = (door_x - 2.0).max(-x + 0.5);
    let left_wall = -x + 0.6;
    let table = furniture::home_table(size);
    // The shelf's long side runs along +Z and its front faces -X.
    let shelf = Vec2::new(x - 1.05, 1.5);
    let wash_stand = furniture::home_fixtures(size, door_x)[0].pose;
    [
        at(stove.x - 0.45, BURNER_TOP, stove.y + 0.14, 0.),
        at(broom_x, 0., z - 0.25, PI),
        // A tin basin on the floor between the wash stand and linen line.
        at(left_wall, 0., 0., FRAC_PI_2),
        at(table.x + 0.9, TABLE_TOP, table.y + 0.25, 0.),
        at(shelf.x, SHELF_TOP, shelf.y - 0.9, -FRAC_PI_2),
        at(wood.x, 0., wood.y, 0.),
        // On the wash stand's free left end, beside its jug and basin.
        wash_stand * at(-0.4, 1.0, 0., FRAC_PI_2),
        at(shelf.x, SHELF_TOP, shelf.y, -FRAC_PI_2),
        at(shelf.x, SHELF_TOP, shelf.y + 0.9, -FRAC_PI_2),
        // Salad bowls at true size (`goods::TABLEWARE_SCALE`), matching the
        // plates set in front of each stool.
        at(table.x - 0.65, TABLE_TOP, table.y, 0.)
            .with_scale(Vec3::splat(crate::goods::TABLEWARE_SCALE)),
        at(table.x + 0.2, TABLE_TOP, table.y, 0.)
            .with_scale(Vec3::splat(crate::goods::TABLEWARE_SCALE)),
    ]
}

/// Every home with a larder or cupboard, and the pose of each good in it.
fn placements(data: &Content) -> Vec<(usize, [Option<usize>; 2], [Transform; GOODS.len()])> {
    let store = |key: String| data.containers.iter().position(|c| c.key == key);
    data.rooms
        .iter()
        .enumerate()
        .filter_map(|(j, room)| {
            if room.outdoor || room.building == "outside" {
                return None;
            }
            let furniture::Kind::Home(beds) = furniture::kind(data, j) else {
                return None;
            };
            let stores = [
                store(format!("{}-larder", room.key)),
                store(format!("{}-cupboard", room.key)),
            ];
            if stores.iter().all(Option::is_none) {
                return None;
            }
            let size = Vec2::new(room.width as f32, room.depth as f32);
            Some((j, stores, spots(size, room.door_x as f32, beds)))
        })
        .collect()
}

pub fn build(mut commands: Commands, server: Res<AssetServer>, feed: Res<Feed>) {
    let data = &feed.data;
    let models: Vec<_> = GOODS
        .iter()
        .map(|&(key, path)| (data.item_id(key), server.load::<Scene>(path)))
        .collect();
    for (j, stores, poses) in placements(data) {
        let room = &data.rooms[j];
        let q = facing(data, j);
        for ((item, scene), local) in models.iter().zip(poses) {
            let Some(item) = *item else {
                continue;
            };
            // The room's cutaway drives the parent's visibility; stock drives
            // the model's own, so neither system overwrites the other.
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
                .with_child((
                    SceneRoot(scene.clone()),
                    Visibility::Hidden,
                    HouseholdGood { stores, item },
                ));
        }
    }
}

// The first five cupboard models are individually tracked equipment.
const EQUIPMENT_COUNT: usize = 5;
pub(crate) const SMOKEHOUSE_SALT_BAG: usize = GOODS.len();
pub(crate) const SMOKEHOUSE_FISH_BASKET: usize = GOODS.len() + 1;
pub(crate) const SMOKEHOUSE_FINISHED_FISH: usize = GOODS.len() + 2;
/// The pail a resident carries to the water point and home again
/// (`sim_core::house_water`).
pub(crate) const WATER_PAIL: usize = GOODS.len() + 3;
const WATER_PAIL_MODEL: &str = "models/tango/tools/shell_bucket.glb#Scene0";
pub(crate) const SMOKED_FISH_MODEL: &str = "models/tango/food/smoked_fish.glb#Scene0";

pub(crate) fn equipment_slot(key: &str) -> Option<usize> {
    GOODS[..EQUIPMENT_COUNT]
        .iter()
        .position(|&(good, _)| good == key)
}

#[derive(Component)]
pub struct LeftHouseholdGrip(pub usize);

#[derive(Component)]
pub struct HeldEquipment(usize);

pub fn show_equipment(
    mut commands: Commands,
    feed: Res<Feed>,
    server: Res<AssetServer>,
    right: Query<(Entity, &Grip, &ChildOf)>,
    left: Query<(Entity, &LeftHouseholdGrip, &ChildOf)>,
    mut props: Query<(Entity, &HeldEquipment, &ChildOf, &mut Transform)>,
    arms: Query<&Transform, (With<crate::activity::Arm>, Without<HeldEquipment>)>,
) {
    let held: std::collections::HashMap<_, _> = props
        .iter()
        .map(|(entity, prop, parent, _)| (parent.parent(), (entity, prop.0)))
        .collect();
    for (socket, resident, hand, parent) in right
        .iter()
        .map(|(entity, grip, parent)| (entity, grip.0, 0, parent))
        .chain(
            left.iter()
                .map(|(entity, grip, parent)| (entity, grip.0, 1, parent)),
        )
    {
        let wanted = feed.view.household_hands[resident][hand];
        let current = held.get(&socket).copied();
        if let Some((entity, slot)) = current
            && Some(slot) != wanted
        {
            commands.entity(entity).despawn();
        }
        let (Some(slot), Ok(arm)) = (wanted, arms.get(parent.parent())) else {
            continue;
        };
        // The models stand on their bases. Place the handle at the fist
        // and counter the shoulder rotation so the load hangs upright.
        let offset = match slot {
            0 => Vec3::new(0., -0.30, 0.20),
            1 => Vec3::new(0., -0.75, 0.),
            2 => Vec3::new(0., -0.14, 0.24),
            WATER_PAIL => Vec3::new(0., -0.38, 0.08),
            _ => Vec3::new(0., -0.09, 0.12),
        };
        let upright = arm.rotation.inverse();
        let pose = Transform::from_translation(upright * offset).with_rotation(upright);
        if let Some((entity, current_slot)) = current
            && current_slot == slot
        {
            if let Ok((_, _, _, mut transform)) = props.get_mut(entity) {
                transform.set_if_neq(pose);
            }
        } else {
            commands.spawn((
                ChildOf(socket),
                SceneRoot(server.load(match slot {
                    SMOKEHOUSE_SALT_BAG => crate::storage_scenes::SALT_MODEL,
                    SMOKEHOUSE_FISH_BASKET => "models/tango/tools/fish_basket.glb#Scene0",
                    SMOKEHOUSE_FINISHED_FISH => SMOKED_FISH_MODEL,
                    WATER_PAIL => WATER_PAIL_MODEL,
                    _ => GOODS[slot].1,
                })),
                HeldEquipment(slot),
                pose,
                Visibility::Inherited,
            ));
        }
    }
}

/// Goods come and go with the home's real stores.
pub fn stock(feed: Res<Feed>, mut shown: Query<(&HouseholdGood, &mut Visibility)>) {
    for (good, mut vis) in &mut shown {
        let held = feed
            .view
            .stores
            .iter()
            .any(|&(c, i, n)| i == good.item && n > 0 && good.stores.contains(&Some(c)));
        vis.set_if_neq(if held {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

/// Unwashed bowls stacked at one end of the home table, one more for every
/// three dishes waiting, so a household that cannot wash up shows it.
const DISH_STACK: usize = 6;
/// Patches of tracked-in muck from the door toward the table, one more for
/// every 17 points of floor dirt (`sim_core::Upkeep::dirt`).
const MUCK_PATCHES: usize = 5;

/// One piece of a home's mess, shown while its upkeep is at least `from`.
#[derive(Component)]
pub struct HomeMess {
    home: usize,
    dishes: bool,
    from: i32,
}

/// Bowls of a dish stack: the rank-th bowl shows from this many dishes.
fn dish_threshold(rank: usize) -> i32 {
    3 + 3 * rank as i32
}

/// Muck patches: the rank-th patch shows from this much floor dirt.
fn muck_threshold(rank: usize) -> i32 {
    15 + 17 * rank as i32
}

/// Where the mess lies in a home of this size, in room coordinates on the
/// floor: bowl stacks on the table's near end beside the salad bowls, and
/// muck from the door along the way people walk in.
fn mess_spots(size: Vec2, door_x: f32) -> ([Transform; DISH_STACK], [Transform; MUCK_PATCHES]) {
    let table = furniture::home_table(size);
    let bowl = |rank: usize| {
        // Two stacks of three, the second begun once the first is full.
        let (stack, level) = (rank / 3, rank % 3);
        Transform::from_xyz(
            table.x - 0.35 + 0.32 * stack as f32,
            TABLE_TOP + 0.075 * level as f32,
            table.y - 0.3,
        )
        .with_rotation(Quat::from_rotation_y(0.4 * rank as f32))
        .with_scale(Vec3::splat(crate::goods::TABLEWARE_SCALE))
    };
    let z = size.y / 2.;
    let muck = |rank: usize| {
        // The first patch is on the doormat; later ones walk in toward the
        // table, a little to either side of the line.
        let t = rank as f32 / (MUCK_PATCHES - 1) as f32;
        let side = if rank % 2 == 0 { 0.35 } else { -0.35 };
        let p = Vec2::new(door_x, z - 0.8).lerp(table + Vec2::new(0.6, 1.3), t);
        Transform::from_xyz(p.x + side, 0.012, p.y)
            .with_rotation(Quat::from_rotation_y(0.7 + 1.1 * rank as f32))
    };
    (std::array::from_fn(bowl), std::array::from_fn(muck))
}

/// Dish stacks and muck patches in every home, hidden until the home's
/// upkeep says the mess is there.
pub fn build_mess(
    mut commands: Commands,
    server: Res<AssetServer>,
    feed: Res<Feed>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let data = &feed.data;
    let bowl: Handle<Scene> = server.load("models/tango/food/meal_bowl.glb#Scene0");
    // A flat, irregular smear of wet earth: a stand-in until a muck decal
    // model exists (see the presentation follow-up).
    let patch = meshes.add(Ellipse::new(0.42, 0.26).mesh().resolution(10));
    let mud = materials.add(StandardMaterial {
        base_color: Color::srgba(0.24, 0.17, 0.11, 0.78),
        perceptual_roughness: 0.95,
        alpha_mode: AlphaMode::Blend,
        ..default()
    });
    // The ellipse lies in XY; turn it flat onto the floor.
    let flat = Quat::from_rotation_x(-FRAC_PI_2);
    for (j, _, _) in placements(data) {
        let room = &data.rooms[j];
        let q = facing(data, j);
        let size = Vec2::new(room.width as f32, room.depth as f32);
        let (bowls, muck) = mess_spots(size, room.door_x as f32);
        let part = || Part {
            room: j,
            roof: false,
            wall: false,
        };
        let place = |local: Transform| {
            Transform::from_translation(center(room) + q * (local.translation + FLOOR * Vec3::Y))
                .with_rotation(q * local.rotation)
                .with_scale(local.scale)
        };
        for (rank, local) in bowls.into_iter().enumerate() {
            commands
                .spawn((place(local), Visibility::Inherited, part()))
                .with_child((
                    SceneRoot(bowl.clone()),
                    Visibility::Hidden,
                    HomeMess {
                        home: j,
                        dishes: true,
                        from: dish_threshold(rank),
                    },
                ));
        }
        for (rank, local) in muck.into_iter().enumerate() {
            commands
                .spawn((place(local), Visibility::Inherited, part()))
                .with_child((
                    Mesh3d(patch.clone()),
                    MeshMaterial3d(mud.clone()),
                    Transform::from_rotation(flat),
                    Visibility::Hidden,
                    HomeMess {
                        home: j,
                        dishes: false,
                        from: muck_threshold(rank),
                    },
                ));
        }
    }
}

/// The mess comes and goes with the home's real floor and dishes: it
/// builds up while nobody sweeps or washes, and is gone the moment they do.
pub fn show_mess(feed: Res<Feed>, mut shown: Query<(&HomeMess, &mut Visibility)>) {
    for (mess, mut vis) in &mut shown {
        let up = feed
            .view
            .upkeep
            .iter()
            .find(|(room, _)| *room == mess.home)
            .map(|(_, up)| *up)
            .unwrap_or_default();
        let level = if mess.dishes { up.dishes } else { up.dirt };
        vis.set_if_neq(if level >= mess.from {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

#[test]
fn a_home_shows_its_mess_by_degrees() {
    let size = Vec2::new(30., 16.);
    let (bowls, muck) = mess_spots(size, 4.);
    for pose in bowls.iter().chain(&muck) {
        let p = pose.translation;
        assert!(p.x.abs() < size.x / 2. && p.z.abs() < size.y / 2., "{p}");
    }
    // A home just eaten in shows nothing; the dishes and floor build up one
    // piece at a time, and the full stack and the muddiest floor still fit
    // inside what the sim allows (30 dishes, 100 dirt).
    assert!(dish_threshold(0) > 2 && muck_threshold(0) > 10);
    assert!(dish_threshold(DISH_STACK - 1) <= 30);
    assert!(muck_threshold(MUCK_PATCHES - 1) <= 100);
}

#[test]
fn every_household_good_has_an_item_and_a_home() {
    let feed = Feed::at(42, 0);
    let data = &feed.data;
    const GROWN: [&str; 2] = ["salad-greens", "green-salad"];
    for key in GROWN {
        assert!(
            GOODS.iter().any(|(good, _)| *good == key),
            "{key} not a good"
        );
    }
    for (key, _) in GOODS {
        assert!(data.item_id(key).is_some(), "{key} missing");
    }
    let homes = placements(data);
    assert!(!homes.is_empty());
    for (j, _, poses) in &homes {
        let room = &data.rooms[*j];
        let (x, z) = (room.width as f32 / 2., room.depth as f32 / 2.);
        for pose in poses {
            let p = pose.translation;
            assert!(
                p.x.abs() < x && p.z.abs() < z,
                "{}: good at {p} outside the room",
                room.key
            );
        }
    }
    // Seed 42 starts with some of every stocked good on hand somewhere in a
    // home. Greens and salad are only ever grown: the default world has no
    // grow bed (`sim_core::greenhouse`), so no home can hold them at the start.
    let held: Vec<_> = homes.iter().flat_map(|(_, stores, _)| stores).collect();
    for (key, _) in GOODS.iter().filter(|(key, _)| !GROWN.contains(key)) {
        let item = data.item_id(key).unwrap();
        assert!(
            feed.view
                .stores
                .iter()
                .any(|&(c, i, n)| i == item && n > 0 && held.contains(&&Some(c))),
            "no home holds {key} at the start"
        );
    }
}

#[test]
fn a_cupboard_pot_follows_its_holder_until_returned() {
    use crate::bridge::Frame;
    use sim_core::{Owner, Place, Sim, VILLAGE};

    let (state, mut residents) = Sim::initial_state(42, VILLAGE);
    let pot = state.data.item_id("cooking-pot").unwrap();
    let (serial, cupboard, home) = state
        .things
        .iter()
        .find_map(|record| match (record.item, record.place, record.owner) {
            (Some(item), Place::Stored(cupboard), Owner::Household(home))
                if item == pot
                    && state
                        .data
                        .people
                        .iter()
                        .any(|p| p.home == home && p.is_active()) =>
            {
                Some((record.serial, cupboard, home))
            }
            _ => None,
        })
        .unwrap();
    let holder = state
        .data
        .people
        .iter()
        .find(|p| p.home == home && p.is_active())
        .unwrap()
        .id;
    residents[holder].room = home;
    residents[holder].target = home;
    let mut sim = Sim::restore(state, residents).unwrap();

    for (step, in_hand) in [false, true, false].into_iter().enumerate() {
        match step {
            1 => assert!(sim.take_thing(holder, serial, cupboard)),
            2 => assert!(sim.put_thing(holder, serial, cupboard)),
            _ => {}
        }
        let (state, residents) = sim.snapshot();
        let frame = Frame::read(&Sim::restore(state, residents).unwrap(), holder);
        assert_eq!(frame.stores.contains(&(cupboard, pot, 1)), !in_hand);
        assert_eq!(
            frame.household_hands[holder],
            [
                None,
                in_hand.then(|| equipment_slot("cooking-pot").unwrap())
            ]
        );
    }
}
