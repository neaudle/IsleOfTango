//! Food on the counter: each eating house's counter shows a row of dishes,
//! one for every twelve meals the kernel holds in that service's stock, up to
//! eight. A bare counter means the shelf really is empty, so shortages can be
//! read from across the room.
use crate::{bridge::*, scene::center};
use bevy::{light::NotShadowCaster, prelude::*};

const DISHES: usize = 8;
const PER_DISH: usize = 12;

#[derive(Component)]
pub struct Dish {
    service: usize,
    slot: usize,
}

pub fn build(
    mut commands: Commands,
    feed: Res<Feed>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let d = &feed.data;
    let cube = meshes.add(Cuboid::default());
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
    let _ = cube;
    for (k, o) in d.objects.iter().enumerate() {
        let r = &d.rooms[o.room];
        let q = Quat::from_rotation_y(d.yaw(o.room) as f32);
        for slot in 0..DISHES {
            // The counter block in the scene runs 9 m along local x from x = 8.
            let local = Vec3::new(4.2 + slot as f32 * 1.1, 1.6, 6.);
            commands.spawn((
                Dish { service: k, slot },
                Mesh3d(bowl.clone()),
                MeshMaterial3d(shades[(k + slot) % shades.len()].clone()),
                Transform::from_translation(center(r) + q * local)
                    .with_scale(Vec3::new(0.7, 0.34, 0.7)),
                Visibility::Hidden,
                NotShadowCaster,
            ));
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
