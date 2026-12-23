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

/// The riding view's lens, in radians: wider than the overhead lens, which
/// the same camera borrows for a broadcast of the main view.
const RIDE_FOV: f32 = 0.9;

/// Both views of this camera are perspective, so the lens is told apart by
/// its field of view.
fn lens_is(lens: &Projection, fov: f32) -> bool {
    matches!(lens, Projection::Perspective(p) if p.fov == fov)
}
#[derive(Component)]
pub struct PipCam;

pub fn build(mut commands: Commands, windowless: Res<crate::Windowless>) {
    commands.spawn((
        Camera3d::default(),
        crate::playtest::presentation::camera_target(windowless.0),
        Camera {
            order: 1,
            is_active: false,
            clear_color: ClearColorConfig::Default,
            ..default()
        },
        Projection::Perspective(PerspectiveProjection {
            fov: RIDE_FOV,
            ..default()
        }),
        Transform::default(),
        PipCam,
    ));
}

pub fn follow(
    watch: Res<Watch>,
    time: Res<Time>,
    mut riding: Local<Option<usize>>,
    view: Res<View>,
    window: Option<Single<&Window, With<PrimaryWindow>>>,
    windowless: Res<crate::Windowless>,
    figures: Query<(&Figure, &GlobalTransform)>,
    mut cam: Single<(&mut Camera, &mut Transform, &mut Projection), With<PipCam>>,
) {
    let broadcast = watch.broadcast_view();
    cam.0.is_active =
        !view.quiet_ui && (broadcast.is_some() || (watch.pip && !watch.broadcast_pip));
    if !cam.0.is_active {
        *riding = None;
        return;
    }
    // The inset is sized from whatever the main view draws into.
    let (w, h) = match window {
        Some(window) => (window.physical_width(), window.physical_height()),
        None if windowless.0 => crate::playtest::presentation::physical(),
        None => {
            cam.0.is_active = false;
            return;
        }
    };
    let scene_width = (w as f32 * (1. - view.reading_width)) as u32;
    let size = UVec2::new(
        (w / 3).max(200).min(scene_width.saturating_sub(24)),
        (h / 3).max(150).min(h.saturating_sub(24)),
    );
    if size.x == 0 || size.y == 0 {
        cam.0.is_active = false;
        return;
    }
    cam.0.viewport = Some(Viewport {
        physical_position: UVec2::new(
            if broadcast.is_some() {
                scene_width.saturating_sub(size.x + 12)
            } else {
                12
            },
            h.saturating_sub(size.y + 12),
        ),
        physical_size: size,
        ..default()
    });
    if let Some(broadcast) = broadcast {
        *riding = None;
        if !lens_is(&cam.2, crate::scene::OVERHEAD_FOV) {
            *cam.2 = crate::scene::main_projection();
        }
        let transform = crate::main_camera_transform(broadcast, &mut cam.2);
        *cam.1 = transform;
        return;
    }
    if !lens_is(&cam.2, RIDE_FOV) {
        *cam.2 = Projection::Perspective(PerspectiveProjection {
            fov: RIDE_FOV,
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
    let mut target =
        Transform::from_translation(head + Vec3::new(back.x * 2.8 * s, 1.1 * s, back.z * 2.8 * s));
    target.look_at(head, Vec3::Y);
    if *riding == Some(view.selected) && cam.1.translation.distance(target.translation) < 12. * s {
        let blend = 1. - (-18. * time.delta_secs()).exp();
        cam.1.translation = cam.1.translation.lerp(target.translation, blend);
        cam.1.rotation = cam.1.rotation.slerp(target.rotation, blend);
    } else {
        *cam.1 = target;
    }
    *riding = Some(view.selected);
}
