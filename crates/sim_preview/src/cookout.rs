//! A shared fire at the same anchor as the supper circle, with the plank
//! table the guests' dishes stand on and a stack of split wood beside it.
//! On a feast evening a short label names the feast where it is kept: over
//! the Hall yard fire, or over the café when the host called the cookout off
//! and moved the feast indoors. The empty yard and the café crowd then tell
//! the two evenings apart before anyone opens News.
use crate::{
    bridge::Feed,
    goods::{MEAL_MODELS, meal_model},
    scene::world,
};
use bevy::{light::NotShadowCaster, prelude::*};
use bevy_egui::{EguiContexts, egui};

#[derive(Component)]
pub struct SupperFire(usize);

/// One place's dish on the supper table; its model follows the meal that
/// guest brought.
#[derive(Component)]
pub struct DishAt {
    place: usize,
    model: Option<usize>,
}

/// The plank table stands outside the ring of diners (who sit 2.5 m out), its
/// long side tangent to the ring, so nobody stands inside it.
const TABLE: Vec3 = Vec3::new(-4.4, 0., 0.);
/// Top of `table.glb` (3.21 x 1.80 x 0.90 m).
const TABLE_TOP: f32 = 0.9;
/// Dishes are scaled until their wider side spans this, readable at play zoom.
const DISH_SPAN: f32 = 0.6;
/// Six places' dishes, two rows of three along the table.
const DISH_SPOTS: [(f32, f32); 6] = [
    (0.4, -1.05),
    (-0.4, -1.05),
    (0.4, 0.),
    (-0.4, 0.),
    (0.4, 1.05),
    (-0.4, 1.05),
];

#[derive(Component)]
pub struct Flame {
    height: f32,
    phase: f32,
}

pub fn build(
    mut commands: Commands,
    feed: Res<Feed>,
    server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Some(room) = feed
        .data
        .rooms
        .iter()
        .position(|r| r.key == "reach-hall-yard")
    else {
        return;
    };
    let log = meshes.add(Cuboid::new(1.45, 0.18, 0.22));
    let ember = meshes.add(Cone::new(0.45, 1.65));
    let wood = materials.add(Color::srgb(0.23, 0.12, 0.08));
    let flames = [
        Color::srgb(1., 0.25, 0.025),
        Color::srgb(1., 0.62, 0.065),
        Color::srgb(1., 0.87, 0.32),
    ]
    .map(|base_color| {
        materials.add(StandardMaterial {
            base_color,
            unlit: true,
            ..default()
        })
    });
    commands
        .spawn((
            SupperFire(room),
            Transform::from_translation(world(feed.data.anchor(room))),
            Visibility::Hidden,
        ))
        .with_children(|fire| {
            for (i, rotation) in [0.2, 1.2, 2.2].into_iter().enumerate() {
                fire.spawn((
                    Mesh3d(log.clone()),
                    MeshMaterial3d(wood.clone()),
                    Transform::from_xyz(0., 0.14 + i as f32 * 0.09, 0.)
                        .with_rotation(Quat::from_rotation_y(rotation)),
                ));
            }
            for (i, (x, z, height)) in [(-0.28, -0.05, 0.85), (0.24, 0.07, 0.72), (0., 0.16, 0.5)]
                .into_iter()
                .enumerate()
            {
                fire.spawn((
                    Flame {
                        height,
                        phase: i as f32 * 2.1,
                    },
                    Mesh3d(ember.clone()),
                    MeshMaterial3d(flames[i].clone()),
                    Transform::from_xyz(x, height, z),
                    NotShadowCaster,
                ));
            }
            fire.spawn((
                SceneRoot(server.load("models/tango/table.glb#Scene0")),
                Transform::from_translation(TABLE)
                    .with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)),
            ));
            for (place, (x, z)) in DISH_SPOTS.into_iter().enumerate() {
                fire.spawn((
                    DishAt { place, model: None },
                    Transform::from_translation(TABLE + Vec3::new(x, TABLE_TOP, z)),
                    Visibility::Hidden,
                ));
            }
            // Split wood for the fire, stacked just outside the ring.
            fire.spawn((
                SceneRoot(server.load("models/tango/goods/stove_wood.glb#Scene0")),
                Transform::from_xyz(1.1, 0., -3.6)
                    .with_rotation(Quat::from_rotation_y(0.3))
                    .with_scale(Vec3::splat(1.5)),
            ));
            fire.spawn((
                PointLight {
                    color: Color::srgb(1., 0.52, 0.22),
                    intensity: 6000.,
                    range: 8.,
                    ..default()
                },
                Transform::from_xyz(0., 1.3, 0.),
            ));
        });
}

pub fn burn(
    mut commands: Commands,
    feed: Res<Feed>,
    time: Res<Time>,
    server: Res<AssetServer>,
    mut fires: Query<(&SupperFire, &mut Visibility)>,
    mut flames: Query<(&Flame, &mut Transform), Without<DishAt>>,
    mut dishes: Query<(Entity, &mut DishAt, &mut Transform, &mut Visibility), Without<SupperFire>>,
) {
    for (fire, mut visibility) in &mut fires {
        let lit = feed.view.potluck_fire == Some(fire.0);
        visibility.set_if_neq(if lit {
            Visibility::Visible
        } else {
            Visibility::Hidden
        });
        if lit {
            // A place's dish shows while its guest sits at the fire with
            // portions of the meal they brought.
            let mut brought = [None; 6];
            for pose in &feed.view.poses {
                if let Some(place) = pose.potluck_place.filter(|&p| p < brought.len())
                    && pose.potluck_portions > 0
                {
                    brought[place] = feed.view.potluck_dishes[place]
                        .and_then(|item| meal_model(&feed.data.items[item].key));
                }
            }
            for (entity, mut dish, mut transform, mut visibility) in &mut dishes {
                let Some(model) = brought[dish.place] else {
                    visibility.set_if_neq(Visibility::Hidden);
                    continue;
                };
                if dish.model != Some(model) {
                    dish.model = Some(model);
                    let m = &MEAL_MODELS[model];
                    commands
                        .entity(entity)
                        .insert(SceneRoot(server.load(m.path)));
                    transform.scale = Vec3::splat(DISH_SPAN / m.size.x.max(m.size.z));
                }
                visibility.set_if_neq(Visibility::Inherited);
            }
            for (flame, mut transform) in &mut flames {
                let wave = (time.elapsed_secs() * 11. + flame.phase).sin() * 0.14;
                transform.scale.y = flame.height + wave;
                transform.translation.y = 0.3 + 0.825 * transform.scale.y;
                transform.rotation = Quat::from_rotation_z(wave);
            }
        }
    }
}

/// Names tonight's feast where the Reach keeps it, so a viewer can tell the
/// fire-lit cookout from a feast moved into the café without opening News.
pub fn label(
    mut contexts: EguiContexts,
    feed: Res<Feed>,
    camera: Single<(&Camera, &GlobalTransform), With<crate::pip::MainCam>>,
) -> Result {
    let Some(feast) = feed.view.feast else {
        return Ok(());
    };
    let (text, room, height) = if feast.venue != feast.yard {
        (
            format!("{} · moved indoors from the Hall yard", feast.name),
            feast.venue,
            5.,
        )
    } else if feed.view.potluck_fire == Some(feast.yard) {
        (format!("{} cookout", feast.name), feast.yard, 3.2)
    } else {
        return Ok(());
    };
    let at = world(feed.data.anchor(room)) + Vec3::Y * height;
    let (cam, transform) = *camera;
    let Ok(point) = cam.world_to_viewport(transform, at) else {
        return Ok(());
    };
    let ctx = contexts.ctx_mut()?;
    let point = egui::pos2(point.x, point.y);
    if !ctx.content_rect().contains(point) {
        return Ok(());
    }
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Background,
        egui::Id::new("feast-venue"),
    ));
    let color = egui::Color32::from_rgb(255, 196, 120);
    let galley = painter.layout_no_wrap(text, egui::FontId::proportional(15.), color);
    let text_at = point - egui::vec2(galley.size().x / 2., galley.size().y);
    painter.rect_filled(
        egui::Rect::from_min_size(text_at, galley.size()).expand(5.),
        4.,
        egui::Color32::from_black_alpha(210),
    );
    painter.galley(text_at, galley, color);
    Ok(())
}
