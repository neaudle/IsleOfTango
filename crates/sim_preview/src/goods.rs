//! Food on the counter: each eating house's counter shows a row of dishes,
//! one for every twelve meals the kernel holds in that service's stock, up to
//! eight. As stock falls below twelve portions, the counter clears. Each dish
//! is the model for a meal on that house's menu (bowl, loaf, pie, flatbread,
//! skillet and the rest), or a plain cylinder for a meal with no shape yet.
//! In Reach, a served bowl also marks a diner who has reached their chair.
//! At home, a resident eating a meal from the larder (fish porridge, berry
//! flatbread and the rest) has that dish in front of their stool.
use crate::{bridge::*, scene::center};
use bevy::{light::NotShadowCaster, prelude::*};

#[derive(Component)]
pub struct TableServing {
    room: usize,
    seat: usize,
}

const DISHES: usize = 8;
const PER_DISH: usize = 12;
const PLAIN_DISH_HEIGHT: f32 = 0.1;
const PLAIN_DISH_WIDTH: f32 = 0.3;
/// Food and tableware are drawn at the size their models were made, in
/// metres. Residents are true-metre figures (a human stands about 1.83 m with
/// 0.44 m shoulders; beastfolk are drawn 1.24 times larger), and the counter,
/// tables and chairs in `furniture` are already sized to serve both. Earlier
/// passes blew each dish up to a fixed span "to read at play zoom", which made
/// a plate wider than the diner's chest; every place that sets food or small
/// goods on a surface uses this one scale instead, so a plate, a loaf and the
/// hands reaching for them agree. Readability comes from the camera, not from
/// inflating props.
pub(crate) const TABLEWARE_SCALE: f32 = 1.0;

/// One shared dish shape and the meals it stands for. `size` is the model's
/// real bounding box (width, height, depth) in metres, from
/// docs/visual/blender-props/README.md.
pub(crate) struct MealModel {
    pub(crate) path: &'static str,
    pub(crate) size: Vec3,
    meals: &'static [&'static str],
}

impl MealModel {
    pub(crate) fn scale(&self) -> f32 {
        TABLEWARE_SCALE
    }
}

// Counter stock is counted in portions. The models represent the house's menu.
pub(crate) const MEAL_MODELS: &[MealModel] = &[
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
        meals: &[
            "surf-and-turf-platter",
            "steamed-shellfish",
            "meadow-hare-supper",
        ],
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
        meals: &["wilted-beet-greens", "kelp-berry-salad", "green-salad"],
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
            "berry-rye-porridge",
            "mussel-congee",
            "spiced-seaweed-broth",
            "harbor-hotpot",
            "fish-porridge",
            "kelp-pottage",
            "beer-hall-stew",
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
        meals: &[
            "berry-flatbread",
            "beet-flatbread",
            "sunfall-flatbread",
            "beer-hall-supper",
        ],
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

/// What one counter slot shows: a meal's dish model at its uniform scale, or
/// the plain cylinder for a meal with no shape yet.
#[derive(Clone, PartialEq)]
enum DishShape {
    Model(usize),
    Plain,
}

// Display specialties first so they are visible on partially stocked counters.
const COUNTER_SPECIALTIES: &[&str] = &[
    "beet-green-frittata",
    "beet-shellfish-pilaf",
    "brine-pickled-roots",
];

/// The unique dish shapes for a menu, with specialties ahead of other dishes. Meals that
/// share a model show it once; a meal with no model, or a menu with no meals
/// at all, falls back to the plain cylinder so stock still shows.
fn menu_shapes(meals: &[String]) -> Vec<DishShape> {
    let mut shapes = Vec::new();
    let specialties = COUNTER_SPECIALTIES
        .iter()
        .filter(|key| meals.iter().any(|meal| meal == **key))
        .copied();
    for key in specialties.chain(meals.iter().map(String::as_str)) {
        let shape = MEAL_MODELS
            .iter()
            .position(|m| m.meals.contains(&key))
            .map_or(DishShape::Plain, DishShape::Model);
        if !shapes.contains(&shape) {
            shapes.push(shape);
        }
    }
    if shapes.is_empty() {
        shapes.push(DishShape::Plain);
    }
    shapes
}

pub fn build(
    mut commands: Commands,
    feed: Res<Feed>,
    server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let d = &feed.data;
    let models: Vec<Handle<Scene>> = MEAL_MODELS.iter().map(|m| server.load(m.path)).collect();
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
    // A tankard: about 10 cm across and 15 cm tall, beside the bowl.
    let mug = meshes.add(Cylinder::new(0.05, 0.15));
    for (k, o) in d.objects.iter().enumerate() {
        let r = &d.rooms[o.room];
        let q = Quat::from_rotation_y(d.yaw(o.room) as f32);
        let shapes = menu_shapes(&o.meals);
        if matches!(
            r.key.as_str(),
            sim_core::table_game::VENUE | sim_core::BEER_HALL
        ) {
            let serving = if r.key == sim_core::BEER_HALL {
                "beer-hall-supper"
            } else {
                "groundfish-chowder"
            };
            let bowl = MEAL_MODELS
                .iter()
                .find(|m| m.meals.contains(&serving))
                .unwrap();
            let scene = server.load(bowl.path);
            for seat in 0..o.slots {
                let Some([x, z]) = o.chair(seat) else {
                    continue;
                };
                let toward_table = if seat % 6 < 3 { 1. } else { -1. };
                let local = Vec3::new(
                    x as f32,
                    crate::furniture::DINING_TOP,
                    z as f32 + toward_table * 0.85,
                );
                commands.spawn((
                    TableServing { room: o.room, seat },
                    SceneRoot(scene.clone()),
                    Transform::from_translation(center(r) + q * local)
                        .with_rotation(q)
                        .with_scale(Vec3::splat(bowl.scale())),
                    Visibility::Hidden,
                ));
                if r.key == sim_core::BEER_HALL {
                    commands.spawn((
                        TableServing { room: o.room, seat },
                        Mesh3d(mug.clone()),
                        MeshMaterial3d(shades[1].clone()),
                        Transform::from_translation(
                            center(r) + q * (local + Vec3::new(0.3, 0.075, 0.0)),
                        ),
                        Visibility::Hidden,
                    ));
                }
            }
        }
        for (slot, shape) in shapes.iter().cycle().take(DISHES).enumerate() {
            let counter = crate::furniture::counter_at(Vec2::new(r.width as f32, r.depth as f32));
            let local = Vec3::new(
                counter.x - 3.85 + slot as f32 * 1.1,
                crate::interior::FLOOR + crate::furniture::COUNTER_TOP,
                counter.y,
            );
            let transform = Transform::from_translation(center(r) + q * local).with_rotation(q);
            let mut dish = commands.spawn((Dish { service: k, slot }, Visibility::Hidden));
            match *shape {
                DishShape::Model(i) => {
                    dish.insert((
                        SceneRoot(models[i].clone()),
                        transform.with_scale(Vec3::splat(MEAL_MODELS[i].scale())),
                    ));
                }
                DishShape::Plain => {
                    dish.insert((
                        Mesh3d(bowl.clone()),
                        MeshMaterial3d(shades[(k + slot) % shades.len()].clone()),
                        transform
                            .with_translation(
                                transform.translation + Vec3::Y * (PLAIN_DISH_HEIGHT / 2.),
                            )
                            .with_scale(Vec3::new(
                                PLAIN_DISH_WIDTH,
                                PLAIN_DISH_HEIGHT / 0.5,
                                PLAIN_DISH_WIDTH,
                            )),
                        NotShadowCaster,
                    ));
                }
            }
        }
    }
}

/// The dish a resident is eating at home, set on the household table in
/// front of their stool for as long as the meal lasts. Each resident owns one
/// entity; its model is swapped in when the meal changes.
#[derive(Component)]
pub struct HomePlate {
    resident: usize,
    model: Option<usize>,
}

/// Where a home dish sits on the household table for each of the four stools
/// in `activity::STOOLS`, in the table's frame: pulled in from the stool to
/// the table's near edge. The side places stay clear of the mending kit and
/// salad bowls `household_goods` keeps in the middle; the long-side places
/// sit on the cloth runner, which is a little higher than the bare top.
const HOME_PLATES: [(f32, f32, f32); 4] = [
    (-1.2, 0.95, 0.),
    (1.3, 0.95, 0.),
    (0., 0.98, -0.46),
    (0., 0.98, 0.46),
];
/// The dish model for a meal item key, if it has one.
pub(crate) fn meal_model(key: &str) -> Option<usize> {
    MEAL_MODELS.iter().position(|m| m.meals.contains(&key))
}

/// The dish model and table spot for a resident eating at their own table.
/// The inspector clicks against the same spot the plate is drawn at.
pub(crate) fn home_plate(feed: &Feed, resident: usize) -> Option<(usize, Transform)> {
    let d = &feed.data;
    let a = feed.view.poses.get(resident)?;
    let item = a.eating?;
    let stool = crate::activity::home_stool(feed, resident)?;
    let model = meal_model(&d.items[item].key)?;
    let r = &d.rooms[a.room];
    let size = Vec2::new(r.width as f32, r.depth as f32);
    let table = crate::furniture::home_table(size);
    let (x, y, z) = HOME_PLATES[stool];
    let local = Vec3::new(table.x + x, crate::interior::FLOOR + y, table.y + z);
    let q = crate::scene::facing(d, a.room);
    Some((
        model,
        Transform::from_translation(center(r) + q * local)
            .with_rotation(q)
            .with_scale(Vec3::splat(MEAL_MODELS[model].scale())),
    ))
}

/// Draw the guest's actual portion between the two sets of hands.
fn shared_plate(feed: &Feed, guest: usize) -> Option<(usize, Transform)> {
    let (event, host, elapsed) = crate::activity::kindness(&feed.view, guest)?;
    if event.kind != "supper" || event.actor != host {
        return None;
    }
    let model = meal_model(&feed.data.items[feed.view.poses[guest].eating?].key)?;
    let from = crate::activity::supper_spot(&feed.view, host, guest)?;
    let to = crate::activity::supper_spot(&feed.view, guest, host)?;
    let t = 0.22 + 0.56 * ((elapsed - 1.) / 4.).clamp(0., 1.);
    let height = 0.92 + 0.18 * (std::f32::consts::PI * elapsed / 8.).sin();
    Some((
        model,
        Transform::from_translation(from.lerp(to, t) + Vec3::Y * height)
            .with_scale(Vec3::splat(MEAL_MODELS[model].scale())),
    ))
}

/// A resident eating a home-cooked (or carried) meal at their own table gets
/// the matching dish in front of their stool; it clears when the meal ends.
/// Plates are spawned as residents appear, so arrivals and births get one too.
pub fn home_plates(
    mut commands: Commands,
    feed: Res<Feed>,
    server: Res<AssetServer>,
    mut spawned: Local<usize>,
    mut plates: Query<(Entity, &mut HomePlate, &mut Transform, &mut Visibility)>,
) {
    for resident in *spawned..feed.view.poses.len() {
        commands.spawn((
            HomePlate {
                resident,
                model: None,
            },
            Transform::default(),
            Visibility::Hidden,
        ));
    }
    *spawned = (*spawned).max(feed.view.poses.len());
    for (entity, mut plate, mut transform, mut vis) in &mut plates {
        let Some((model, next)) =
            home_plate(&feed, plate.resident).or_else(|| shared_plate(&feed, plate.resident))
        else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        if plate.model != Some(model) {
            plate.model = Some(model);
            commands
                .entity(entity)
                .insert(SceneRoot(server.load(MEAL_MODELS[model].path)));
        }
        if *transform != next {
            *transform = next;
        }
        vis.set_if_neq(Visibility::Inherited);
    }
}

pub fn stock(
    feed: Res<Feed>,
    mut dishes: Query<(&Dish, &mut Visibility), Without<TableServing>>,
    mut servings: Query<(&TableServing, &mut Visibility), Without<Dish>>,
) {
    for (serving, mut vis) in &mut servings {
        let seated = feed.view.poses.iter().any(|a| {
            a.room == serving.room
                && a.act == sim_core::Act::Eat
                && a.seat == Some(serving.seat)
                && crate::dining_settle(&feed, a).is_some_and(|settle| settle > 0.)
        });
        vis.set_if_neq(if seated {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    for (dish, mut vis) in &mut dishes {
        let n = feed.view.stock.get(dish.service).copied().unwrap_or(0);
        let service = &feed.data.objects[dish.service];
        let cafe = feed.data.rooms[service.room].key == sim_core::table_game::VENUE;
        let low_stock_display = usize::from(
            n > 0 && (cafe || matches!(service.key.as_str(), "bay-main" | sim_core::BEER_HALL)),
        );
        let shown = (n / PER_DISH).clamp(low_stock_display, DISHES);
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
fn counter_dishes_match_the_hands_that_serve_them() {
    // A human's shoulders (`figure::model`, 440 mm). A served dish may be as
    // wide as a skillet with its handle, but never wider than the chest of the
    // person carrying it, and counter neighbours (1.1 m apart) never touch.
    const SHOULDERS: f32 = 0.44;
    for m in MEAL_MODELS {
        let s = m.scale() * m.size;
        let wide = s.x.max(s.z);
        assert!(
            wide <= SHOULDERS * 1.2 && wide < 1.1 - 0.2 && s.y <= 0.3,
            "{} is drawn {s:?}",
            m.path
        );
    }
    assert!(PLAIN_DISH_WIDTH <= SHOULDERS);
}

#[test]
fn counter_shapes_follow_the_menu_and_fall_back_to_plain() {
    let menu = |keys: &[&str]| keys.iter().map(|k| k.to_string()).collect::<Vec<_>>();
    let at = |path: &str| {
        DishShape::Model(
            MEAL_MODELS
                .iter()
                .position(|m| m.path.contains(path))
                .unwrap(),
        )
    };
    assert!(
        menu_shapes(&menu(&[
            "pantry-bread",
            "groundfish-chowder",
            "berry-kelp-loaf"
        ])) == vec![at("meal_loaf"), at("meal_bowl")]
    );
    assert!(
        menu_shapes(&menu(&["aurora-fish-pie", "no-such-meal"]))
            == vec![at("meal_pie"), DishShape::Plain]
    );
    assert!(menu_shapes(&[]) == vec![DishShape::Plain]);
}

#[test]
fn counter_specialties_are_visible_before_the_counter_fills() {
    let feed = Feed::at(42, 0);
    for (service, expected) in [
        ("reach-main", &["meal_frittata.glb", "meal_pilaf.glb"][..]),
        ("light-main", &["meal_pickles.glb"][..]),
    ] {
        let menu = &feed
            .data
            .objects
            .iter()
            .find(|o| o.key == service)
            .unwrap()
            .meals;
        let shapes = menu_shapes(menu);
        for (shape, file) in shapes.iter().zip(expected) {
            let DishShape::Model(index) = shape else {
                panic!("{service} should display {file}");
            };
            assert!(
                MEAL_MODELS[*index]
                    .path
                    .ends_with(&format!("{file}#Scene0"))
            );
        }
        assert!(shapes.len() >= expected.len());
    }
}

#[test]
fn home_cooked_meals_have_a_plate_that_fits_the_table() {
    let feed = Feed::at(42, 0);
    let d = &feed.data;
    for chore in d.chores.iter().filter(|c| c.kind == "cook") {
        for made in &chore.produces {
            let key = &d.items[made.item_id].key;
            assert!(meal_model(key).is_some(), "{key} has no home plate");
        }
    }
    let bowl = meal_model("fish-porridge").unwrap();
    assert!(MEAL_MODELS[bowl].path.contains("meal_bowl"));
    let flat = meal_model("berry-flatbread").unwrap();
    assert!(MEAL_MODELS[flat].path.contains("meal_flatbread"));
    // The household table is 3.2 m by 1.44 m (`furniture`, Table(3.2)).
    for m in MEAL_MODELS {
        let half = m.scale() * m.size.x.max(m.size.z) / 2.;
        for (x, _, z) in HOME_PLATES {
            assert!(
                x.abs() + half <= 1.6 && z.abs() + half <= 0.72,
                "{}",
                m.path
            );
        }
    }
    assert_eq!(HOME_PLATES.len(), crate::activity::STOOLS.len());
}
