//! Food on the counter: each eating house's counter shows a row of dishes,
//! one for every twelve meals the kernel holds in that service's stock, up to
//! eight. A bare counter means the shelf really is empty, so shortages can be
//! read from across the room.
use crate::{bridge::*, scene::center};
use bevy::{light::NotShadowCaster, prelude::*};

const DISHES: usize = 8;
const PER_DISH: usize = 12;
const COUNTER_TOP: f32 = 1.25;
// Each dish is scaled up uniformly until its wider side spans DISH_SPAN, so a
// plate of strips reads as clearly as a skillet at play zoom and neighbours
// (1.1 m apart) never touch. Tall pieces stop at DISH_HEIGHT instead.
const DISH_SPAN: f32 = 0.85;
const DISH_HEIGHT: f32 = 0.45;

/// One shared dish shape and the meals it stands for. `size` is the model's
/// real bounding box (width, height, depth) in metres, from
/// docs/visual/blender-props/README.md.
struct MealModel {
    path: &'static str,
    size: Vec3,
    meals: &'static [&'static str],
}

impl MealModel {
    fn scale(&self) -> f32 {
        (DISH_SPAN / self.size.x.max(self.size.z)).min(DISH_HEIGHT / self.size.y)
    }
}

// Counter stock is counted in portions. The models represent the house's menu.
const MEAL_MODELS: &[MealModel] = &[
    MealModel {
        path: "models/tango/food/meal_noodles.glb#Scene0",
        size: Vec3::new(0.34, 0.13, 0.24),
        meals: &["kelp-noodles"],
    },
    MealModel {
        path: "models/tango/food/meal_pancakes.glb#Scene0",
        size: Vec3::new(0.28, 0.1, 0.28),
        meals: &["sweet-kelp-pancakes"],
    },
    MealModel {
        path: "models/tango/food/meal_platter.glb#Scene0",
        size: Vec3::new(0.42, 0.06, 0.26),
        meals: &["surf-and-turf-platter", "steamed-shellfish"],
    },
    MealModel {
        path: "models/tango/food/meal_strips.glb#Scene0",
        size: Vec3::new(0.24, 0.05, 0.24),
        meals: &[
            "berry-compote-toast",
            "crisped-kelp",
            "smoked-kelp-ribbons",
            "berry-glazed-kelp",
            "kelp-berry-leather",
        ],
    },
    MealModel {
        path: "models/tango/food/meal_bake.glb#Scene0",
        size: Vec3::new(0.43, 0.08, 0.23),
        meals: &["berry-bake", "shellfish-kelp-bake"],
    },
    MealModel {
        path: "models/tango/food/meal_cakes.glb#Scene0",
        size: Vec3::new(0.3, 0.08, 0.3),
        meals: &[
            "groundfish-cakes",
            "shellfish-fritters",
            "tidepool-fritters",
        ],
    },
    MealModel {
        path: "models/tango/food/meal_greens.glb#Scene0",
        size: Vec3::new(0.3, 0.09, 0.3),
        meals: &["wilted-beet-greens", "kelp-berry-salad"],
    },
    MealModel {
        path: "models/tango/food/meal_roll.glb#Scene0",
        size: Vec3::new(0.36, 0.1, 0.16),
        meals: &["smoked-groundfish-roll", "urchin-kelp-roll"],
    },
    MealModel {
        path: "models/tango/food/meal_bowl.glb#Scene0",
        size: Vec3::new(0.3, 0.12, 0.3),
        meals: &[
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
    },
    MealModel {
        path: "models/tango/food/meal_loaf.glb#Scene0",
        size: Vec3::new(0.35, 0.18, 0.2),
        meals: &["pantry-bread", "berry-kelp-loaf"],
    },
    MealModel {
        path: "models/tango/food/meal_pie.glb#Scene0",
        size: Vec3::new(0.35, 0.08, 0.35),
        meals: &["groundfish-beet-pie", "aurora-fish-pie"],
    },
    MealModel {
        path: "models/tango/food/meal_flatbread.glb#Scene0",
        size: Vec3::new(0.45, 0.06, 0.3),
        meals: &["berry-flatbread", "beet-flatbread", "sunfall-flatbread"],
    },
    MealModel {
        path: "models/tango/food/meal_skillet.glb#Scene0",
        size: Vec3::new(0.5, 0.1, 0.3),
        meals: &[
            "fisherman-skillet",
            "pan-fried-groundfish",
            "groundfish-beet-hash",
        ],
    },
    MealModel {
        path: "models/tango/food/meal_frittata.glb#Scene0",
        size: Vec3::new(0.41, 0.08, 0.22),
        meals: &["beet-green-frittata"],
    },
    MealModel {
        path: "models/tango/food/meal_pickles.glb#Scene0",
        size: Vec3::new(0.31, 0.24, 0.19),
        meals: &["brine-pickled-roots"],
    },
    MealModel {
        path: "models/tango/food/meal_pilaf.glb#Scene0",
        size: Vec3::new(0.28, 0.13, 0.28),
        meals: &["beet-shellfish-pilaf"],
    },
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
        let menu_models: Vec<(Handle<Scene>, f32)> = MEAL_MODELS
            .iter()
            .filter(|m| o.meals.iter().any(|key| m.meals.contains(&key.as_str())))
            .map(|m| (server.load(m.path), m.scale()))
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
                let (model, scale) = &menu_models[slot % menu_models.len()];
                dish.insert((
                    SceneRoot(model.clone()),
                    transform.with_scale(Vec3::splat(*scale)),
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
        .filter(|key| !MEAL_MODELS.iter().any(|m| m.meals.contains(key)))
        .collect();
    assert!(
        unshaped.is_empty(),
        "meals without a dish model: {unshaped:?}"
    );
}

#[test]
fn counter_dishes_read_without_touching() {
    for m in MEAL_MODELS {
        let s = m.scale() * m.size;
        let wide = s.x.max(s.z);
        assert!(
            (0.5..=1.0).contains(&wide) && s.y <= DISH_HEIGHT + 1e-4,
            "{} scales to {s:?}",
            m.path
        );
    }
}
