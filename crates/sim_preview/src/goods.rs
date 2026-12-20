//! Food on the counter: each eating house's counter shows a row of dishes,
//! one for every twelve meals the kernel holds in that service's stock, up to
//! eight. A bare counter means the shelf really is empty, so shortages can be
//! read from across the room.
use crate::{bridge::*, scene::center};
use bevy::{light::NotShadowCaster, prelude::*};

const DISHES: usize = 8;
const PER_DISH: usize = 12;
const COUNTER_TOP: f32 = 1.25;
const DISH_SCALE: f32 = 2.0;

// Counter stock is counted in portions. The models represent the house's menu.
const MEAL_MODELS: &[(&str, &[&str])] = &[
    (
        "models/tango/food/meal_noodles.glb#Scene0",
        &["kelp-noodles"],
    ),
    (
        "models/tango/food/meal_pancakes.glb#Scene0",
        &["sweet-kelp-pancakes"],
    ),
    (
        "models/tango/food/meal_platter.glb#Scene0",
        &["surf-and-turf-platter", "steamed-shellfish"],
    ),
    (
        "models/tango/food/meal_strips.glb#Scene0",
        &[
            "berry-compote-toast",
            "crisped-kelp",
            "smoked-kelp-ribbons",
            "berry-glazed-kelp",
            "kelp-berry-leather",
        ],
    ),
    (
        "models/tango/food/meal_bake.glb#Scene0",
        &["berry-bake", "shellfish-kelp-bake"],
    ),
    (
        "models/tango/food/meal_cakes.glb#Scene0",
        &[
            "groundfish-cakes",
            "shellfish-fritters",
            "tidepool-fritters",
        ],
    ),
    (
        "models/tango/food/meal_greens.glb#Scene0",
        &["wilted-beet-greens", "kelp-berry-salad"],
    ),
    (
        "models/tango/food/meal_roll.glb#Scene0",
        &["smoked-groundfish-roll", "urchin-kelp-roll"],
    ),
    (
        "models/tango/food/meal_bowl.glb#Scene0",
        &[
            "groundfish-chowder",
            "kelp-bowl",
            "shellfish-stew",
            "shellfish-beet-broth",
            "kelp-broth",
            "berry-porridge",
            "mussel-congee",
            "spiced-seaweed-broth",
            "harbor-hotpot",
            "fish-porridge",
            "kelp-pottage",
        ],
    ),
    (
        "models/tango/food/meal_loaf.glb#Scene0",
        &["pantry-bread", "berry-kelp-loaf"],
    ),
    (
        "models/tango/food/meal_pie.glb#Scene0",
        &["groundfish-beet-pie", "aurora-fish-pie"],
    ),
    (
        "models/tango/food/meal_flatbread.glb#Scene0",
        &["berry-flatbread", "beet-flatbread", "sunfall-flatbread"],
    ),
    (
        "models/tango/food/meal_skillet.glb#Scene0",
        &[
            "fisherman-skillet",
            "pan-fried-groundfish",
            "groundfish-beet-hash",
        ],
    ),
    (
        "models/tango/food/meal_frittata.glb#Scene0",
        &["beet-green-frittata"],
    ),
    (
        "models/tango/food/meal_pickles.glb#Scene0",
        &["brine-pickled-roots"],
    ),
    (
        "models/tango/food/meal_pilaf.glb#Scene0",
        &["beet-shellfish-pilaf"],
    ),
];

#[derive(Component)]
pub struct Dish {
    service: usize,
    slot: usize,
}

pub fn build(
    mut commands: Commands,
    feed: Res<Feed>,
    server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let d = &feed.data;
    let bowl = meshes.add(Cylinder::new(0.5, 0.5));
    let shades: Vec<_> = [0xd9cfb5, 0xc89a5a, 0xb95740, 0x66849b]
        .into_iter()
        .map(|c| {
            materials.add(StandardMaterial {
                base_color: crate::scene::color(c),
                perceptual_roughness: 0.9,
                ..default()
            })
        })
        .collect();
    for (k, o) in d.objects.iter().enumerate() {
        let r = &d.rooms[o.room];
        let q = Quat::from_rotation_y(d.yaw(o.room) as f32);
        let menu_models: Vec<Handle<Scene>> = MEAL_MODELS
            .iter()
            .filter(|(_, keys)| o.meals.iter().any(|key| keys.contains(&key.as_str())))
            .map(|(path, _)| server.load(*path))
            .collect();
        for slot in 0..DISHES {
            let counter = crate::furniture::COUNTER;
            let local = Vec3::new(counter.x - 3.85 + slot as f32 * 1.1, COUNTER_TOP, counter.y);
            let transform = Transform::from_translation(center(r) + q * local).with_rotation(q);
            let mut dish = commands.spawn((Dish { service: k, slot }, Visibility::Hidden));
            if menu_models.is_empty() {
                dish.insert((
                    Mesh3d(bowl.clone()),
                    MeshMaterial3d(shades[(k + slot) % shades.len()].clone()),
                    transform
                        .with_translation(transform.translation + Vec3::Y * 0.275)
                        .with_scale(Vec3::new(0.7, 0.34, 0.7)),
                    NotShadowCaster,
                ));
            } else {
                dish.insert((
                    SceneRoot(menu_models[slot % menu_models.len()].clone()),
                    transform.with_scale(Vec3::splat(DISH_SCALE)),
                ));
            }
        }
    }
}

pub fn stock(feed: Res<Feed>, mut dishes: Query<(&Dish, &mut Visibility)>) {
    for (dish, mut vis) in &mut dishes {
        let n = feed.view.stock.get(dish.service).copied().unwrap_or(0);
        let shown = (n / PER_DISH).min(DISHES);
        vis.set_if_neq(if dish.slot < shown {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

#[test]
fn every_meal_has_a_counter_model() {
    let feed = Feed::at(42, 0);
    let unshaped: Vec<_> = feed
        .data
        .items
        .iter()
        .filter(|item| item.category == "meal")
        .map(|item| item.key.as_str())
        .filter(|key| !MEAL_MODELS.iter().any(|(_, keys)| keys.contains(key)))
        .collect();
    assert!(
        unshaped.is_empty(),
        "meals without a dish model: {unshaped:?}"
    );
}
