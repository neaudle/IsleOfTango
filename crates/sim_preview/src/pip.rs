//! Second observation view: a small perspective camera that rides behind the
//! selected resident while the main camera stays wherever the observer put it.
use crate::View;
use crate::observer::Watch;
use crate::scene::Figure;
use bevy::camera::{ClearColorConfig, Viewport};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

#[derive(Component)]
pub struct MainCam;
#[derive(Component)]
pub struct PipCam;

pub fn build(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        Camera {
            order: 1,
            is_active: false,
            clear_color: ClearColorConfig::Default,
            ..default()
        },
        Projection::Perspective(PerspectiveProjection {
            fov: 0.9,
            ..default()
        }),
        Transform::default(),
        PipCam,
    ));
}

pub fn follow(
    watch: Res<Watch>,
    view: Res<View>,
    window: Single<&Window, With<PrimaryWindow>>,
    figures: Query<(&Figure, &GlobalTransform)>,
    mut cam: Single<(&mut Camera, &mut Transform, &mut Projection), With<PipCam>>,
) {
    let broadcast = watch.broadcast_view();
    cam.0.is_active =
        !view.quiet_ui && (broadcast.is_some() || (watch.pip && !watch.broadcast_pip));
    if !cam.0.is_active {
        return;
    }
    let (w, h) = (window.physical_width(), window.physical_height());
    let size = UVec2::new(
        (w / 3).max(200).min(w.saturating_sub(24)),
        (h / 3).max(150).min(h.saturating_sub(24)),
    );
    if size.x == 0 || size.y == 0 {
        cam.0.is_active = false;
        return;
    }
    cam.0.viewport = Some(Viewport {
        physical_position: UVec2::new(
            if broadcast.is_some() {
                w.saturating_sub(size.x + 12)
            } else {
                12
            },
            h.saturating_sub(size.y + 12),
        ),
        physical_size: size,
        ..default()
    });
    if let Some(broadcast) = broadcast {
        if !matches!(*cam.2, Projection::Orthographic(_)) {
            *cam.2 = crate::scene::main_projection();
        }
        let transform = crate::main_camera_transform(broadcast, &mut cam.2);
        *cam.1 = transform;
        return;
    }
    if !matches!(*cam.2, Projection::Perspective(_)) {
        *cam.2 = Projection::Perspective(PerspectiveProjection {
            fov: 0.9,
            ..default()
        });
    }
    let Some((_, at)) = figures.iter().find(|(f, _)| f.0 == view.selected) else {
        cam.0.is_active = false;
        return;
    };
    let s = at.compute_transform().scale.y.max(0.5);
    let head = at.translation() + Vec3::Y * 1.0 * s;
    let back = at.compute_transform().rotation * Vec3::new(0., 0., -1.0);
    cam.1.translation = head + Vec3::new(back.x * 2.8 * s, 1.1 * s, back.z * 2.8 * s);
    cam.1.look_at(head, Vec3::Y);
}
