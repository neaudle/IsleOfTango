//! Show existing inventory containers where residents go to use them.
use bevy::prelude::*;
use sim_core::Content;

use crate::{
    Feed,
    scene::{Part, center, facing},
};

const PANTRY: &str = "models/tango/home/pantry_cupboard.glb#Scene0";
const CABINET: &str = "models/tango/home/storage_cabinet.glb#Scene0";

/// Groceries set out in front of a shop pantry, one model per kind, shown
/// only while the pantry really holds some. Pantry-local positions: the
/// cupboard is 1.6 m wide and its front is at z = 0.35. The tall sack, crock
/// and jar stand against it; the flat fish and kelp bundles lie in front.
/// Drawn at true size, like every dish in `goods.rs` (`TABLEWARE_SCALE`), so
/// a flour sack stands at a resident's knee rather than their chest.
const GROCERY_SCALE: f32 = crate::goods::TABLEWARE_SCALE;
#[derive(Clone, Copy)]
enum GroceryModel {
    Scene(&'static str),
    Tomatoes,
}

use GroceryModel::{Scene, Tomatoes};

const GROCERIES: &[(&str, GroceryModel, [f32; 2])] = &[
    (
        "rye-flour",
        Scene("models/tango/food/rye_flour.glb#Scene0"),
        [-0.45, 0.55],
    ),
    (
        "coarse-salt",
        Scene("models/tango/food/coarse_salt.glb#Scene0"),
        [0.3, 0.5],
    ),
    (
        "berry-preserve",
        Scene("models/tango/food/berry_preserve.glb#Scene0"),
        [0.72, 0.45],
    ),
    (
        "smoked-fish",
        Scene("models/tango/food/smoked_fish.glb#Scene0"),
        [-0.52, 0.87],
    ),
    (
        "dried-kelp",
        Scene("models/tango/food/dried_kelp.glb#Scene0"),
        [0.52, 0.87],
    ),
    // The hydroponic bed's greens, heaped on a plate against the wall
    // beside the cupboard, clear of the front row and the market's tool oil.
    (
        "salad-greens",
        Scene("models/tango/food/meal_greens.glb#Scene0"),
        [1.2, 0.49],
    ),
    (
        "fresh-basil",
        Scene("models/tango/food/meal_greens.glb#Scene0"),
        [-1.18, 0.49],
    ),
    ("ripe-tomatoes", Tomatoes, [0.0, 0.92]),
];

/// Open wooden bins beside the Market pantry for the two goods the depot's
/// vehicles bring it: coarse salt and iced smoked fish. Each bin holds one
/// model per unit really on the pantry shelf, so a delivery fills it in front
/// of the trolley that brought it and each purchase takes one out. The counts
/// come only from `Frame::stores`, the same container stock shoppers buy from;
/// nothing here guesses at an arrival. These goods are left out of the single
/// grocery row at this pantry so the shelf is not shown twice.
struct StockBin {
    pantry: &'static str,
    item: &'static str,
    model: &'static str,
    /// Bin centre in pantry-local space, beside the cupboard along the wall.
    at: [f32; 2],
    /// Inside length along the wall and depth out from it, in metres.
    inside: [f32; 2],
    /// Where unit `n` sits inside the bin, filling the floor first.
    slot: fn(usize) -> Vec3,
}

/// Model scale for bin goods: a size between the real sack and the larger
/// play-zoom groceries, so twelve fit in a bin beside the cupboard.
const BIN_SCALE: f32 = 1.4;
/// The most units a bin shows: one full depot lot (`TRUCK_BATCH` in the sim).
/// A shelf holding more still reads as a full bin.
pub const BIN_UNITS: usize = 12;
const BIN_WALL: f32 = 0.05;
const BIN_HEIGHT: f32 = 0.5;
const BIN_FLOOR: f32 = 0.06;

/// Two sacks deep, three along the wall, two layers high.
fn salt_slot(n: usize) -> Vec3 {
    let (layer, cell) = (n / 6, n % 6);
    let (col, row) = ((cell % 3) as f32, (cell / 3) as f32);
    Vec3::new(
        (col - 1.) * 0.36,
        BIN_FLOOR + layer as f32 * 0.42,
        (row - 0.5) * 0.36,
    )
}

/// Fish laid along the wall three deep, four layers high.
fn fish_slot(n: usize) -> Vec3 {
    let (layer, row) = (n / 3, (n % 3) as f32);
    Vec3::new(0., BIN_FLOOR + layer as f32 * 0.15, (row - 1.) * 0.3)
}

const STOCK_BINS: &[StockBin] = &[
    StockBin {
        pantry: "bay-pantry",
        item: "coarse-salt",
        model: "models/tango/food/coarse_salt.glb#Scene0",
        at: [2.2, 0.1],
        inside: [1.1, 0.74],
        slot: salt_slot,
    },
    StockBin {
        pantry: "bay-pantry",
        item: "smoked-fish",
        model: "models/tango/food/smoked_fish.glb#Scene0",
        at: [-2.05, 0.2],
        inside: [0.76, 0.92],
        slot: fish_slot,
    },
];

/// One labelled row of a store bay (`furniture::store_plan`): which bay and
/// board, the good it holds, and the model shown once per unit really on the
/// store's shelf, up to five a board. `first` is the unit the row starts at,
/// so a good on two boards fills the lower one first.
struct StoreFacing {
    bay: usize,
    row: usize,
    item: &'static str,
    model: &'static str,
    scale: f32,
    first: usize,
}

/// The bay the ferry's salt is stacked onto. It faces the stockroom door, so
/// a consignment goes straight from the pallet to its place.
pub const STORE_SALT_BAY: usize = 1;
const STORE_ROW_UNITS: usize = 5;
const STORE_PITCH: f32 = 0.74;
pub(crate) const SALT_MODEL: &str = "models/tango/food/coarse_salt.glb#Scene0";

/// Every good a household keeps a reserve of (`KEPT_STORES` in the sim) has
/// a labelled place, so a good the store has run out of shows as a bare
/// board behind its label rather than vanishing from the room. Scales fit
/// each model inside one board's 0.7 m and one 0.74 m place.
const STORE_FACINGS: &[StoreFacing] = &[
    // The bay on the walk in from the door: what a kitchen runs short of.
    StoreFacing {
        bay: 0,
        row: 0,
        item: "rye-flour",
        model: "models/tango/food/rye_flour.glb#Scene0",
        scale: 1.0,
        first: 0,
    },
    StoreFacing {
        bay: 0,
        row: 1,
        item: "smoked-fish",
        model: "models/tango/food/smoked_fish.glb#Scene0",
        scale: 1.3,
        first: 0,
    },
    StoreFacing {
        bay: 0,
        row: 2,
        item: "dried-kelp",
        model: "models/tango/food/dried_kelp.glb#Scene0",
        scale: 1.3,
        first: 0,
    },
    StoreFacing {
        bay: STORE_SALT_BAY,
        row: 0,
        item: "coarse-salt",
        model: SALT_MODEL,
        scale: 1.6,
        first: 0,
    },
    StoreFacing {
        bay: STORE_SALT_BAY,
        row: 1,
        item: "coarse-salt",
        model: SALT_MODEL,
        scale: 1.6,
        first: STORE_ROW_UNITS,
    },
    StoreFacing {
        bay: STORE_SALT_BAY,
        row: 2,
        item: "berry-preserve",
        model: "models/tango/food/berry_preserve.glb#Scene0",
        scale: 2.2,
        first: 0,
    },
    StoreFacing {
        bay: 2,
        row: 0,
        item: "stove-wood",
        model: "models/tango/goods/stove_wood.glb#Scene0",
        scale: 0.75,
        first: 0,
    },
    StoreFacing {
        bay: 2,
        row: 1,
        item: "tool-oil",
        model: "models/tango/goods/tool_oil.glb#Scene0",
        scale: 1.8,
        first: 0,
    },
    StoreFacing {
        bay: 3,
        row: 1,
        item: "lye-soap",
        model: "models/tango/goods/lye_soap.glb#Scene0",
        scale: 2.2,
        first: 0,
    },
    StoreFacing {
        bay: 3,
        row: 2,
        item: "tarred-twine",
        model: "models/tango/goods/tarred_twine.glb#Scene0",
        scale: 1.8,
        first: 0,
    },
];

/// The bags of a consignment standing on the store's stockroom pallet while
/// they are counted and stacked; shown only while the sim says they are.
#[derive(Component)]
pub struct PalletBag {
    store: usize,
    item: usize,
    index: usize,
}

/// Room-local place and turn of unit `slot` of a store row.
fn store_slot(size: Vec2, facing: &StoreFacing, slot: usize) -> (Vec3, Quat) {
    let (at, front) = crate::furniture::store_plan(size).bays[facing.bay];
    let right = Vec2::new(front.y, -front.x);
    let p = at + right * ((slot as f32 - 2.) * STORE_PITCH) + front * 0.05;
    (
        Vec3::new(p.x, crate::furniture::STORE_BOARDS[facing.row], p.y),
        Quat::from_rotation_y(front.x.atan2(front.y)),
    )
}

/// The store bays' goods, labels and pallet, under one `Part` per store so
/// the cutaway treats them as the room's furniture.
fn stage_stores(
    commands: &mut Commands,
    server: &AssetServer,
    cube: &Handle<Mesh>,
    label: &Handle<StandardMaterial>,
    data: &Content,
) {
    for (room, r) in data.rooms.iter().enumerate() {
        if !matches!(
            crate::furniture::kind(data, room),
            crate::furniture::Kind::Store { .. }
        ) {
            continue;
        }
        // The shop's own shelf, the container shoppers buy from and
        // deliveries fill (`Content::add_households` names it).
        let Some(shelf) = data.containers.iter().position(|c| {
            c.category == "storage"
                && c.room == Some(room)
                && (c.key.ends_with("-pantry") || c.key.ends_with("-stand"))
        }) else {
            continue;
        };
        let size = Vec2::new(r.width as f32, r.depth as f32);
        let q = facing(data, room);
        let parent = commands
            .spawn((
                Transform::from_translation(center(r) + q * Vec3::Y * crate::interior::FLOOR)
                    .with_rotation(q),
                Visibility::Inherited,
                Part {
                    room,
                    roof: false,
                    wall: false,
                },
            ))
            .id();
        for shelf_row in STORE_FACINGS {
            let Some(item) = data.item_id(shelf_row.item) else {
                continue;
            };
            if shelf_row.first == 0 {
                // A shelf label on the board's front edge, under the middle place.
                let (at, turn) = store_slot(size, shelf_row, 2);
                let edge = at + turn * Vec3::new(0., -0.05, 0.42);
                commands.spawn((
                    Mesh3d(cube.clone()),
                    MeshMaterial3d(label.clone()),
                    Transform::from_translation(edge)
                        .with_rotation(turn)
                        .with_scale(Vec3::new(0.62, 0.08, 0.03)),
                    ChildOf(parent),
                ));
            }
            for slot in 0..STORE_ROW_UNITS {
                let (at, turn) = store_slot(size, shelf_row, slot);
                commands.spawn((
                    SceneRoot(server.load(shelf_row.model)),
                    Transform::from_translation(at)
                        .with_rotation(turn)
                        .with_scale(Vec3::splat(shelf_row.scale)),
                    Visibility::Hidden,
                    StockUnit {
                        container: shelf,
                        item,
                        index: shelf_row.first + slot,
                    },
                    ChildOf(parent),
                ));
            }
        }
        let Some(salt) = data.item_id("coarse-salt") else {
            continue;
        };
        let pallet = crate::furniture::store_plan(size).pallet;
        for index in 0..BIN_UNITS {
            let slot = salt_slot(index) * Vec3::new(1.2, 1.15, 1.2);
            commands.spawn((
                SceneRoot(server.load(SALT_MODEL)),
                Transform::from_translation(Vec3::new(pallet.x, 0.16, pallet.y) + slot)
                    .with_scale(Vec3::splat(1.6)),
                Visibility::Hidden,
                PalletBag {
                    store: room,
                    item: salt,
                    index,
                },
                ChildOf(parent),
            ));
        }
    }
}

/// A consignment's bags stand on the pallet from the minute the store hand
/// sets them down until the stack is finished and they are on the shelf.
pub fn pallet_bags(feed: Res<Feed>, mut bags: Query<(&PalletBag, &mut Visibility)>) {
    let stack = feed.view.store_stack;
    for (bag, mut vis) in &mut bags {
        let on = stack.is_some_and(|stack| {
            stack.store == bag.store && stack.part == bag.item && bag.index < stack.units
        });
        vis.set_if_neq(if on {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

fn binned(container: &str, item: &str) -> bool {
    STOCK_BINS
        .iter()
        .any(|bin| bin.pantry == container && bin.item == item)
}

/// One unit place in a stock bin: shown while the container holds more than
/// `index` of the item.
#[derive(Component)]
pub struct StockUnit {
    container: usize,
    item: usize,
    index: usize,
}

/// Units of an item the frame says a container holds.
fn stock_count(stores: &[(usize, usize, usize)], container: usize, item: usize) -> usize {
    stores
        .iter()
        .filter(|&&(c, i, _)| c == container && i == item)
        .map(|&(_, _, n)| n)
        .sum()
}

/// How many unit places a bin shows for a container's real count.
pub fn bin_fill(stores: &[(usize, usize, usize)], container: usize, item: usize) -> usize {
    stock_count(stores, container, item).min(BIN_UNITS)
}

#[derive(Component)]
pub struct Grocery {
    container: usize,
    item: usize,
}

#[derive(Clone, Copy)]
enum WoodStock {
    Driftwood(usize),
    Fuel { container: usize, item: usize },
}

#[derive(Component)]
pub struct WoodBundle {
    stock: WoodStock,
    slot: usize,
}

fn stage_wood(commands: &mut Commands, server: &AssetServer, data: &Content) {
    let driftwood = data
        .resources
        .iter()
        .position(|resource| resource.key == "sorted-driftwood");
    let fuel = data
        .containers
        .iter()
        .enumerate()
        .find(|(_, container)| container.key == "switch-fuel-stand")
        .zip(data.item_id("stove-wood"))
        .map(|((container, _), item)| WoodStock::Fuel { container, item });
    for (key, stock, slots) in [
        ("drift-sorting-shed", driftwood.map(WoodStock::Driftwood), 3),
        ("switch-fuel-shed", fuel, 4),
    ] {
        let Some((stock, room)) = stock.zip(data.rooms.iter().position(|room| room.key == key))
        else {
            continue;
        };
        let r = &data.rooms[room];
        let q = facing(data, room);
        // Leave the centre of the porch clear for the handoff.
        let x = r.width as f32 * 0.5 - 3.;
        for slot in 0..slots {
            let offset = Vec3::new(x - slot as f32 * 1.6, 0.08, r.depth as f32 * 0.5 + 4.5);
            commands.spawn((
                SceneRoot(server.load("models/tango/goods/stove_wood.glb#Scene0")),
                Transform::from_translation(center(r) + q * offset)
                    .with_rotation(q)
                    .with_scale(Vec3::splat(2.6)),
                Visibility::Hidden,
                WoodBundle { stock, slot },
            ));
        }
    }
}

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

pub fn build(
    mut commands: Commands,
    server: Res<AssetServer>,
    feed: Res<Feed>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let tomato = meshes.add(Sphere::new(0.10));
    let tomato_skin = materials.add(Color::srgb(0.75, 0.10, 0.06));
    let cube = meshes.add(Cuboid::default());
    let bin_wood = materials.add(StandardMaterial {
        base_color: crate::scene::color(0x8a6a48),
        perceptual_roughness: 0.9,
        ..default()
    });
    let label = materials.add(StandardMaterial {
        base_color: crate::scene::color(crate::style::CREAM),
        perceptual_roughness: 0.8,
        ..default()
    });
    let data = &feed.data;
    stage_wood(&mut commands, &server, data);
    stage_stores(&mut commands, &server, &cube, &label, data);
    if let Some((container, room)) = data.containers.iter().enumerate().find_map(|(id, c)| {
        (c.key == "kitt-smokehouse-salt-bin")
            .then_some(c.room)
            .flatten()
            .map(|room| (id, room))
    }) && let Some(item) = data.item_id("coarse-salt")
    {
        let r = &data.rooms[room];
        let q = facing(data, room);
        let at = Vec3::new(
            crate::activity::bench_x(2) + 1.25,
            crate::interior::FLOOR,
            -r.depth as f32 * 0.38,
        );
        commands
            .spawn((
                Transform::from_translation(center(r) + q * at).with_rotation(q),
                Visibility::Inherited,
                Part {
                    room,
                    roof: false,
                    wall: false,
                },
            ))
            .with_child((
                SceneRoot(server.load(SALT_MODEL)),
                Transform::from_scale(Vec3::splat(1.8)),
                Visibility::Hidden,
                StockUnit {
                    container,
                    item,
                    index: 0,
                },
            ));
    }
    for (container, room, path, transform) in placements(data) {
        let part = || Part {
            room,
            roof: false,
            wall: false,
        };
        let parent = commands
            .spawn((
                SceneRoot(server.load(path)),
                transform,
                Visibility::Inherited,
                part(),
            ))
            .id();
        if path != PANTRY {
            continue;
        }
        let market_goods = [
            (
                "tool-oil",
                Scene("models/tango/goods/tool_oil.glb#Scene0"),
                [1.0, 0.8],
            ),
            (
                "cooking-pot",
                Scene("models/tango/goods/cooking_pot.glb#Scene0"),
                [-1.2, 0.83],
            ),
        ];
        let pantry_key = data.containers[container].key.as_str();
        let extras = market_goods.iter().filter(|_| pantry_key == "bay-pantry");
        for bin in STOCK_BINS.iter().filter(|bin| bin.pantry == pantry_key) {
            let Some(item) = data.item_id(bin.item) else {
                continue;
            };
            spawn_bin(
                &mut commands,
                &server,
                &cube,
                &bin_wood,
                parent,
                container,
                item,
                bin,
            );
        }
        for &(key, model, [x, z]) in GROCERIES.iter().chain(extras) {
            if binned(pantry_key, key) {
                continue;
            }
            let Some(item) = data.items.iter().position(|i| i.key == key) else {
                continue;
            };
            let local = Transform::from_xyz(x, 0., z).with_scale(Vec3::splat(GROCERY_SCALE));
            // The cutaway rewrites the Visibility of every `Part`, so stock
            // drives a child of the Part rather than the Part itself.
            let mut display = commands.spawn((
                local,
                Visibility::Hidden,
                Grocery { container, item },
                ChildOf(parent),
            ));
            match model {
                Scene(path) => {
                    display.insert(SceneRoot(server.load(path)));
                }
                Tomatoes => {
                    display.with_children(|pile| {
                        for (x, z) in [(-0.10, 0.0), (0.10, 0.02), (0.0, -0.16)] {
                            pile.spawn((
                                Mesh3d(tomato.clone()),
                                MeshMaterial3d(tomato_skin.clone()),
                                Transform::from_xyz(x, 0.085, z)
                                    .with_scale(Vec3::new(1.0, 0.85, 1.0)),
                            ));
                        }
                    });
                }
            }
        }
    }
}

/// An open bin of four plank walls on a floor, with one hidden model per unit
/// place. The bin itself always shows, so an empty one reads as sold through.
#[allow(clippy::too_many_arguments)]
fn spawn_bin(
    commands: &mut Commands,
    server: &AssetServer,
    cube: &Handle<Mesh>,
    wood: &Handle<StandardMaterial>,
    pantry: Entity,
    container: usize,
    item: usize,
    bin: &StockBin,
) {
    let [length, depth] = bin.inside;
    let (outer_x, outer_z) = (length + 2. * BIN_WALL, depth + 2. * BIN_WALL);
    let boards = [
        (
            Vec3::new(0., BIN_FLOOR / 2., 0.),
            Vec3::new(outer_x, BIN_FLOOR, outer_z),
        ),
        (
            Vec3::new(0., BIN_HEIGHT / 2., -(depth + BIN_WALL) / 2.),
            Vec3::new(outer_x, BIN_HEIGHT, BIN_WALL),
        ),
        // The front board is lower so the goods read from the room.
        (
            Vec3::new(0., BIN_HEIGHT * 0.35, (depth + BIN_WALL) / 2.),
            Vec3::new(outer_x, BIN_HEIGHT * 0.7, BIN_WALL),
        ),
        (
            Vec3::new(-(length + BIN_WALL) / 2., BIN_HEIGHT / 2., 0.),
            Vec3::new(BIN_WALL, BIN_HEIGHT, outer_z),
        ),
        (
            Vec3::new((length + BIN_WALL) / 2., BIN_HEIGHT / 2., 0.),
            Vec3::new(BIN_WALL, BIN_HEIGHT, outer_z),
        ),
    ];
    let [x, z] = bin.at;
    commands
        .spawn((
            Transform::from_xyz(x, 0., z),
            Visibility::Inherited,
            ChildOf(pantry),
        ))
        .with_children(|inside| {
            for (at, size) in boards {
                inside.spawn((
                    Mesh3d(cube.clone()),
                    MeshMaterial3d(wood.clone()),
                    Transform::from_translation(at).with_scale(size),
                ));
            }
            for index in 0..BIN_UNITS {
                inside.spawn((
                    SceneRoot(server.load(bin.model)),
                    Transform::from_translation((bin.slot)(index))
                        .with_scale(Vec3::splat(BIN_SCALE)),
                    Visibility::Hidden,
                    StockUnit {
                        container,
                        item,
                        index,
                    },
                ));
            }
        });
}

/// Each bin shows exactly as many units as its container holds, up to a full
/// lot: a delivery raises the count and fills places, a purchase lowers it.
pub fn stock_bins(feed: Res<Feed>, mut units: Query<(&StockUnit, &mut Visibility)>) {
    for (unit, mut vis) in &mut units {
        let on = unit.index < bin_fill(&feed.view.stores, unit.container, unit.item);
        vis.set_if_neq(if on {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

/// A pantry's groceries come and go with its real stock, so an empty shelf
/// reads from across the room.
pub fn groceries(feed: Res<Feed>, mut shown: Query<(&Grocery, &mut Visibility)>) {
    for (grocery, mut vis) in &mut shown {
        let stocked = feed
            .view
            .stores
            .iter()
            .any(|&(c, i, n)| c == grocery.container && i == grocery.item && n > 0);
        vis.set_if_neq(if stocked {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

pub fn wood_bundles(feed: Res<Feed>, mut bundles: Query<(&WoodBundle, &mut Visibility)>) {
    for (bundle, mut visibility) in &mut bundles {
        let count = match bundle.stock {
            WoodStock::Driftwood(resource) => feed.view.resources[resource].gathered.div_ceil(2),
            WoodStock::Fuel { container, item } => feed
                .view
                .stores
                .iter()
                .find(|&&(c, i, _)| c == container && i == item)
                .map_or(0, |&(_, _, count)| count),
        };
        visibility.set_if_neq(if bundle.slot < count {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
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

#[test]
fn every_shop_pantry_grocery_has_a_model() {
    let feed = Feed::at(42, 0);
    let data = &feed.data;
    for (key, _, _) in GROCERIES {
        assert!(data.items.iter().any(|i| i.key == *key), "{key} missing");
    }
    for item in data.items.iter().filter(|i| i.category == "grocery") {
        assert!(
            GROCERIES.iter().any(|(key, _, _)| *key == item.key),
            "{} has no pantry model",
            item.key
        );
    }
}

#[test]
fn empty_pantry_groceries_stay_hidden_with_room_framed_or_not() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<bevy::scene::Scene>()
        .init_asset::<Mesh>()
        .init_asset::<StandardMaterial>()
        .insert_resource(Feed::at(42, 0))
        .insert_resource(crate::activity::Walking::default())
        .insert_resource(crate::View::default())
        .add_systems(Startup, build)
        .add_systems(Update, (crate::animate, groceries).chain());
    app.update();
    for inspect in [false, true, false] {
        app.world_mut().resource_mut::<crate::View>().inspect = inspect;
        app.update();
        app.update();
        let mut query = app.world_mut().query::<(&Grocery, &Visibility)>();
        let feed = app.world().resource::<Feed>();
        let mut hidden = 0;
        for (grocery, vis) in query.iter(app.world()) {
            let stocked = feed
                .view
                .stores
                .iter()
                .any(|&(c, i, n)| c == grocery.container && i == grocery.item && n > 0);
            assert_eq!(
                *vis,
                if stocked {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                },
                "inspect {inspect}"
            );
            hidden += usize::from(!stocked);
        }
        assert!(hidden > 0, "seed 42 should have an empty grocery");
    }
}

#[test]
fn market_stock_bins_stand_inside_the_room_beside_the_pantry() {
    let feed = Feed::at(42, 0);
    let data = &feed.data;
    let mut seen = 0;
    for (container, room, _, transform) in placements(data) {
        let key = data.containers[container].key.as_str();
        let r = &data.rooms[room];
        for bin in STOCK_BINS.iter().filter(|bin| bin.pantry == key) {
            assert!(data.item_id(bin.item).is_some(), "{} missing", bin.item);
            let [length, depth] = bin.inside;
            let [x, z] = bin.at;
            // Clear of the 1.6 m cupboard and the wall behind it.
            assert!(
                x.abs() - length / 2. - BIN_WALL > 0.8,
                "{} overlaps",
                bin.item
            );
            assert!(z - depth / 2. - BIN_WALL > -0.8, "{} in the wall", bin.item);
            for n in 0..BIN_UNITS {
                let at = (bin.slot)(n);
                assert!(at.x.abs() <= length / 2. && at.z.abs() <= depth / 2.);
            }
            for corner in [[-1., -1.], [-1., 1.], [1., -1.], [1., 1.]] {
                let local = Vec3::new(x + corner[0] * length / 2., 0., z + corner[1] * depth / 2.);
                let world = transform.transform_point(local);
                let inside = facing(data, room).inverse() * (world - center(r));
                assert!(
                    inside.x.abs() < r.width as f32 / 2. && inside.z.abs() < r.depth as f32 / 2.,
                    "{} bin leaves the {}",
                    bin.item,
                    r.key
                );
            }
            seen += 1;
        }
    }
    assert_eq!(seen, STOCK_BINS.len());
}

/// With the Market and the kelp shed both out of salt, the Market's salt bin
/// stays empty until a resident's freight delivery lands on its pantry shelf,
/// and every minute it fills is a minute a delivery to the Market was logged.
/// The bin reads the same frame stock shoppers buy from.
#[test]
fn market_salt_bin_fills_only_with_a_real_delivery() {
    use sim_core::{Payload, Supply};
    let mut sim = sim_core::Sim::freight_routes_scene(42);
    let data = sim.state().data.clone();
    let market = data
        .rooms
        .iter()
        .position(|r| r.key == "bay-market")
        .unwrap();
    let pantry = data
        .containers
        .iter()
        .position(|c| c.key == "bay-pantry")
        .unwrap();
    let salt = data.item_id("coarse-salt").unwrap();
    let shelf = |sim: &sim_core::Sim| sim.state().container_inventory[pantry][salt].count;
    let frame = crate::bridge::Frame::read(&sim, 0);
    assert_eq!(bin_fill(&frame.stores, pantry, salt), 0, "starts empty");
    let mut before = shelf(&sim);
    let mut fills = 0;
    for minute in 1..=2 * 1440 {
        sim.advance(minute);
        let now = shelf(&sim);
        if now == before {
            continue;
        }
        let frame = crate::bridge::Frame::read(&sim, 0);
        assert_eq!(bin_fill(&frame.stores, pantry, salt), now.min(BIN_UNITS));
        if now > before {
            let delivered = sim.state().events.iter().any(|e| {
                e.time + 1 >= minute
                    && matches!(
                        e.payload,
                        Payload::Supply { stage: Supply::Delivered, to, part, .. }
                            if to == market && part == salt
                    )
            });
            assert!(delivered, "salt bin rose at {minute} without a delivery");
            fills += 1;
        }
        before = now;
        if fills > 0 {
            break;
        }
    }
    assert!(fills > 0, "no salt reached the Market's bin in two days");
}

/// Every good a Kittiwake kitchen keeps a reserve of has a labelled place on
/// the Island store's bays, each place stands on its board inside the bay,
/// and the store opens with all of them bare: its shelf starts empty and is
/// filled only by ferry freight, so no place may show stock it lacks.
#[test]
fn island_store_rows_label_every_kept_good_and_open_bare() {
    let feed = Feed::at(42, 0);
    let data = &feed.data;
    let room = data
        .rooms
        .iter()
        .position(|r| r.key == "kitt-store")
        .unwrap();
    let r = &data.rooms[room];
    let size = Vec2::new(r.width as f32, r.depth as f32);
    for key in [
        "smoked-fish",
        "dried-kelp",
        "berry-preserve",
        "rye-flour",
        "stove-wood",
        "lye-soap",
        "tarred-twine",
        "tool-oil",
        "coarse-salt",
    ] {
        assert!(data.item_id(key).is_some(), "{key}");
        assert!(
            STORE_FACINGS.iter().any(|f| f.item == key),
            "{key} unshelved"
        );
    }
    let plan = crate::furniture::store_plan(size);
    for f in STORE_FACINGS {
        for slot in 0..STORE_ROW_UNITS {
            let (at, _) = store_slot(size, f, slot);
            let (bay, _) = plan.bays[f.bay];
            let along = Vec2::new(at.x, at.z) - bay;
            assert!(along.length() < 1.6, "{} place {slot} off its bay", f.item);
        }
    }
    let shelf = data
        .containers
        .iter()
        .position(|c| c.key == "kitt-store-pantry")
        .unwrap();
    for f in STORE_FACINGS {
        let item = data.item_id(f.item).unwrap();
        assert_eq!(bin_fill(&feed.view.stores, shelf, item), 0, "{}", f.item);
    }
}
