//! Lit windows: a room's panes glow after dusk while someone is inside it.
//! Occupancy comes from the kernel's poses and the hour from the clock, so
//! an observer can read from outside which houses are awake.
use crate::{
    bridge::*,
    scene::{center, solar_elevation},
};
use bevy::{light::NotShadowCaster, prelude::*};
use sim_core::Act;

#[derive(Component)]
pub struct Glow(usize);

pub fn build(
    mut commands: Commands,
    feed: Res<Feed>,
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
        alpha_mode: AlphaMode::Blend,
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
            let at = center(r) + q * Vec3::new(0., 0.06, z * (l / 2. + 4.5));
            commands.spawn((
                Glow(j),
                Mesh3d(disc.clone()),
                MeshMaterial3d(spill.clone()),
                Transform::from_translation(at)
                    .with_rotation(q)
                    .with_scale(Vec3::new(w * 0.9, 0.3, 14.)),
                Visibility::Hidden,
                NotShadowCaster,
            ));
        }
        for side in [-1., 1.] {
            for z in [-1., 1.] {
                let at = center(r) + q * Vec3::new(side * w * 0.32, 2., z * (l / 2. + 0.36));
                commands.spawn((
                    Glow(j),
                    Mesh3d(cube.clone()),
                    MeshMaterial3d(lamp.clone()),
                    Transform::from_translation(at)
                        .with_rotation(q)
                        .with_scale(Vec3::new(2.9, 1.35, 0.05)),
                    Visibility::Hidden,
                    NotShadowCaster,
                ));
            }
        }
    }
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
