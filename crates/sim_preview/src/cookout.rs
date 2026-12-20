//! A shared fire at the same anchor as the supper circle.
use crate::{bridge::Feed, scene::world};
use bevy::{light::NotShadowCaster, prelude::*};

#[derive(Component)]
pub struct SupperFire(usize);

#[derive(Component)]
pub struct DishAt(usize);

#[derive(Component)]
pub struct Flame {
    height: f32,
    phase: f32,
}

pub fn build(
    mut commands: Commands,
    feed: Res<Feed>,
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
    let bowl = meshes.add(Cylinder::new(0.43, 0.18));
    let supper = meshes.add(Sphere::new(0.34));
    let pottery = materials.add(Color::srgb(0.85, 0.73, 0.52));
    let food = materials.add(Color::srgb(0.54, 0.30, 0.11));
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
            for seat in 0..6 {
                let angle = seat as f32 * std::f32::consts::TAU / 6.;
                fire.spawn((
                    DishAt(seat),
                    Mesh3d(bowl.clone()),
                    MeshMaterial3d(pottery.clone()),
                    Transform::from_xyz(1.72 * angle.cos(), 0.12, 1.72 * angle.sin()),
                    Visibility::Hidden,
                ))
                .with_children(|dish| {
                    dish.spawn((
                        Mesh3d(supper.clone()),
                        MeshMaterial3d(food.clone()),
                        Transform::from_xyz(0., 0.09, 0.).with_scale(Vec3::new(1., 0.36, 1.)),
                    ));
                });
            }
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
    feed: Res<Feed>,
    time: Res<Time>,
    mut fires: Query<(&SupperFire, &mut Visibility)>,
    mut flames: Query<(&Flame, &mut Transform)>,
    mut dishes: Query<(&DishAt, &mut Visibility), Without<SupperFire>>,
) {
    for (fire, mut visibility) in &mut fires {
        let lit = feed.view.potluck_fire == Some(fire.0);
        visibility.set_if_neq(if lit {
            Visibility::Visible
        } else {
            Visibility::Hidden
        });
        if lit {
            let mut portions = [false; 6];
            for pose in &feed.view.poses {
                if let Some(seat) = pose.potluck_place {
                    portions[seat] = pose.potluck_portions > 0;
                }
            }
            for (dish, mut visibility) in &mut dishes {
                visibility.set_if_neq(if portions[dish.0] {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                });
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
