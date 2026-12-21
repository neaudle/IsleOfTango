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
/// Scaled like the counter dishes in `goods.rs` so they read at play zoom.
const GROCERY_SCALE: f32 = 2.0;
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
        [-0.45, 0.75],
    ),
    (
        "coarse-salt",
        Scene("models/tango/food/coarse_salt.glb#Scene0"),
        [0.3, 0.65],
    ),
    (
        "berry-preserve",
        Scene("models/tango/food/berry_preserve.glb#Scene0"),
        [0.72, 0.55],
    ),
    (
        "smoked-fish",
        Scene("models/tango/food/smoked_fish.glb#Scene0"),
        [-0.52, 1.38],
    ),
    (
        "dried-kelp",
        Scene("models/tango/food/dried_kelp.glb#Scene0"),
        [0.52, 1.38],
    ),
    // The hydroponic bed's greens, heaped on a plate against the wall
    // beside the cupboard, clear of the front row and the market's tool oil.
    (
        "salad-greens",
        Scene("models/tango/food/meal_greens.glb#Scene0"),
        [1.2, 0.62],
    ),
    (
        "fresh-basil",
        Scene("models/tango/food/meal_greens.glb#Scene0"),
        [-1.18, 0.62],
    ),
    ("ripe-tomatoes", Tomatoes, [0.0, 1.48]),
];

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
    let data = &feed.data;
    stage_wood(&mut commands, &server, data);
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
                [1.0, 1.26],
            ),
            (
                "cooking-pot",
                Scene("models/tango/goods/cooking_pot.glb#Scene0"),
                [-1.2, 1.3],
            ),
        ];
        let extras = market_goods
            .iter()
            .filter(|_| data.containers[container].key == "bay-pantry");
        for &(key, model, [x, z]) in GROCERIES.iter().chain(extras) {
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
