//! Lit windows: a room's panes glow after dusk while someone is inside it.
//! Occupancy comes from the kernel's poses and the hour from the clock, so
//! an observer can read from outside which houses are awake.
use crate::{
    bridge::*,
    interior::Wall,
    scene::{Part, center, solar_elevation},
};
use bevy::{light::NotShadowCaster, prelude::*};
use sim_core::Act;

#[derive(Component)]
pub struct Glow(usize);

pub fn build(
    mut commands: Commands,
    feed: Res<Feed>,
    walls: Query<(Entity, &Wall, &Part)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let d = &feed.data;
    let cube = meshes.add(Cuboid::default());
    let disc = meshes.add(Sphere::new(0.5).mesh().ico(2).unwrap());
    let lamp = materials.add(StandardMaterial {
        base_color: crate::style::raw(crate::style::LAMP),
        unlit: true,
        ..default()
    });
    let spill = materials.add(StandardMaterial {
        base_color: crate::style::raw(crate::style::LAMP)
            .with_alpha(crate::style::LAMP_SPILL_ALPHA),
        unlit: true,
        // Added to the ground like the street lamp pools, so it brightens
        // what is there instead of laying an opaque pad over it.
        alpha_mode: AlphaMode::Add,
        ..default()
    });
    for (j, r) in d.rooms.iter().enumerate() {
        if r.outdoor || r.building == "outside" || r.z != 0. || d.yaw(j).is_nan() {
            continue;
        }
        let q = Quat::from_rotation_y(d.yaw(j) as f32);
        let (w, l) = (r.width as f32, r.depth as f32);
        // Window light falling on the ground on both long sides, so a lit
        // house still reads from far away.
        for z in [-1., 1.] {
            let (across, out) = spill_size(w);
            let at = center(r) + q * Vec3::new(0., 0.06, z * (l / 2. + out / 2. + 1.));
            commands.spawn((
                Glow(j),
                Mesh3d(disc.clone()),
                MeshMaterial3d(spill.clone()),
                Transform::from_translation(at)
                    .with_rotation(q)
                    .with_scale(Vec3::new(across, 0.3, out)),
                Visibility::Hidden,
                NotShadowCaster,
            ));
        }
    }
    // A pane inherits the visibility of its wall, including in cutaways.
    for (entity, wall, part) in &walls {
        for (x, width) in wall.windows() {
            commands.spawn((
                ChildOf(entity),
                Glow(part.room),
                Mesh3d(cube.clone()),
                MeshMaterial3d(lamp.clone()),
                Transform::from_xyz(x, 2.06, 0.31).with_scale(Vec3::new(width - 0.32, 1.5, 0.015)),
                Visibility::Hidden,
                NotShadowCaster,
            ));
        }
    }
}

/// The window spill's footprint beside a wall `w` metres long: (along the
/// wall, out from it). Half the earlier `w * 0.9` by 14 m.
fn spill_size(w: f32) -> (f32, f32) {
    (w * 0.45, 7.)
}

#[test]
fn window_spill_is_half_size_and_alpha() {
    for w in [4., 8., 16.] {
        let (across, out) = spill_size(w);
        assert!(across <= w * 0.9 / 2. && out <= 14. / 2.);
    }
    assert!(crate::style::LAMP_SPILL_ALPHA <= 0.16 / 2.);
}

pub fn shine(feed: Res<Feed>, mut panes: Query<(&Glow, &mut Visibility)>) {
    let f = &feed.view;
    let dark = solar_elevation(f.minute) < 0.14 || f.weather.fog;
    let mut awake = vec![false; feed.data.rooms.len()];
    if dark {
        for a in &f.poses {
            if a.act != Act::Travel && a.act != Act::Sleep {
                awake[a.room] = true;
            }
        }
    }
    for (Glow(j), mut vis) in &mut panes {
        vis.set_if_neq(if awake[*j] {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}
