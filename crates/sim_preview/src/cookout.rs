//! A shared fire at the same anchor as the supper circle, with the plank
//! table the guests' dishes stand on and a stack of split wood beside it.
//! On a feast evening a short label names the feast where it is kept: over
//! the Hall yard fire, or over the café when the host called the cookout off
//! and moved the feast indoors. The empty yard and the café crowd then tell
//! the two evenings apart before anyone opens News.
//!
//! After a served feast cookout the yard keeps its mess overnight: an ash
//! heap, charred ends, two bowls left on the plank table and the woodpile
//! pulled apart. It clears piece by piece while a resident rakes it out the
//! next morning (`Sim::yard_aftermath`), so the morning after a clear feast
//! looks different from the morning after one moved indoors by rain.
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
/// Six places' dishes, two rows of three along the table.
const DISH_SPOTS: [(f32, f32); 6] = [
    (0.4, -1.05),
    (-0.4, -1.05),
    (0.4, 0.),
    (-0.4, 0.),
    (0.4, 1.05),
    (-0.4, 1.05),
];

/// Last night's cookout mess in the Hall yard.
#[derive(Component)]
pub struct YardMess(usize);

/// One piece of the mess. It goes once the morning clearing is `gone_at` of
/// the way through; a `restacked` piece is the tidy woodpile, which appears
/// at that point instead.
#[derive(Component)]
pub struct MessPart {
    gone_at: f32,
    restacked: bool,
}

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
    let ash = meshes.add(Cylinder::new(0.75, 0.12));
    let ash_grey = materials.add(Color::srgb(0.32, 0.3, 0.29));
    let charred = materials.add(Color::srgb(0.07, 0.06, 0.05));
    commands
        .spawn((
            YardMess(room),
            Transform::from_translation(world(feed.data.anchor(room))),
            Visibility::Hidden,
        ))
        .with_children(|mess| {
            let part = |gone_at, restacked| MessPart { gone_at, restacked };
            mess.spawn((
                part(1., false),
                Mesh3d(ash.clone()),
                MeshMaterial3d(ash_grey.clone()),
                Transform::from_xyz(0., 0.06, 0.),
            ));
            for (x, z, turn) in [(-0.3, 0.2, 0.4), (0.35, -0.15, 1.9), (0.1, 0.45, 2.8)] {
                mess.spawn((
                    part(0.85, false),
                    Mesh3d(log.clone()),
                    MeshMaterial3d(charred.clone()),
                    Transform::from_xyz(x, 0.15, z).with_rotation(Quat::from_rotation_y(turn)),
                ));
            }
            mess.spawn((
                SceneRoot(server.load("models/tango/table.glb#Scene0")),
                Transform::from_translation(TABLE)
                    .with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)),
            ));
            if let Some(bowl) = meal_model("fish-porridge") {
                let m = &MEAL_MODELS[bowl];
                for (x, z) in [DISH_SPOTS[0], DISH_SPOTS[3]] {
                    mess.spawn((
                        part(0.35, false),
                        SceneRoot(server.load(m.path)),
                        Transform::from_translation(TABLE + Vec3::new(x, TABLE_TOP, z))
                            .with_scale(Vec3::splat(m.scale())),
                    ));
                }
            }
            // The woodpile pulled apart to feed the fire, lying on its side.
            for (x, z, turn) in [(1.5, -3.1, 0.9), (0.4, -3.9, -0.6)] {
                mess.spawn((
                    part(0.65, false),
                    SceneRoot(server.load("models/tango/goods/stove_wood.glb#Scene0")),
                    Transform::from_xyz(x, 0., z)
                        .with_rotation(Quat::from_rotation_y(turn) * Quat::from_rotation_z(1.2))
                        .with_scale(Vec3::splat(1.3)),
                ));
            }
            // Restacked where the fire's own pile stands.
            mess.spawn((
                part(0.65, true),
                SceneRoot(server.load("models/tango/goods/stove_wood.glb#Scene0")),
                Transform::from_xyz(1.1, 0., -3.6)
                    .with_rotation(Quat::from_rotation_y(0.3))
                    .with_scale(Vec3::splat(1.5)),
            ));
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
                    transform.scale = Vec3::splat(m.scale());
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

/// Shows last night's cookout mess while it lies in the yard, and takes it
/// away piece by piece as the resident clearing it works through.
pub fn aftermath(
    feed: Res<Feed>,
    mut messes: Query<(&YardMess, &mut Visibility)>,
    mut parts: Query<(&MessPart, &mut Visibility), Without<YardMess>>,
) {
    let after = feed.view.yard_after;
    for (mess, mut visibility) in &mut messes {
        let shown =
            after.is_some_and(|y| y.venue == mess.0) && feed.view.potluck_fire != Some(mess.0);
        visibility.set_if_neq(if shown {
            Visibility::Visible
        } else {
            Visibility::Hidden
        });
    }
    let progress = after
        .and_then(|y| y.clearing)
        .map_or(0., |(_, start, until)| {
            let span = until.saturating_sub(start).max(1) as f64;
            ((feed.view.visual_time() - start as f64) / span).clamp(0., 1.) as f32
        });
    for (part, mut visibility) in &mut parts {
        let gone = progress >= part.gone_at;
        visibility.set_if_neq(if gone == part.restacked {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

/// Names tonight's feast where the Reach keeps it, so a viewer can tell the
/// fire-lit cookout from a feast moved into the café without opening News.
pub fn label(
    mut contexts: EguiContexts,
    feed: Res<Feed>,
    camera: Single<(&Camera, &GlobalTransform), With<crate::pip::MainCam>>,
) -> Result {
    let (text, room, height) = if let Some(feast) = feed.view.feast
        && feast.lantern_night
        && let Some(who) = feast.attendee
    {
        (
            format!(
                "{} · {} at the Lantern Beer Hall",
                feast.name, feed.data.people[who].name
            ),
            feast.venue,
            5.,
        )
    } else if let Some(feast) = feed.view.feast
        && !feast.lantern_night
        && feast.venue != feast.yard
    {
        (
            format!("{} · moved indoors from the Hall yard", feast.name),
            feast.venue,
            5.,
        )
    } else if let Some(feast) = feed.view.feast
        && feed.view.potluck_fire == Some(feast.yard)
    {
        (format!("{} cookout", feast.name), feast.yard, 3.2)
    } else if let Some(after) = feed.view.yard_after {
        // The morning after: whose work the clearing is, or that it waits.
        let text = match after.clearing {
            Some((who, ..)) => format!(
                "{} clearing up after the {} cookout",
                feed.data.people[who].name, after.feast
            ),
            None => format!(
                "After the {} cookout · ashes still in the yard",
                after.feast
            ),
        };
        (text, after.venue, 3.2)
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
