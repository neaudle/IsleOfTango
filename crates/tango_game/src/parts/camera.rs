// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Where the one camera stands for each way of looking at the island.

use crate::focus::{Focus, Spot};
use crate::{CamMode, MainCam, Play, harness, mount, scene};
use bevy::prelude::*;

/// Where the free camera was left. The driving view is `Play::chase`.
#[derive(Resource, Clone, serde::Serialize, serde::Deserialize)]
pub struct Rig {
    pub free_eye: Vec3,
    pub free_yaw: f32,
    pub free_pitch: f32,
}

impl Rig {
    /// Over a rover that has just been set down.
    pub fn behind(rover: &tango_core::rover::Rover) -> Self {
        Self { free_eye: rover.pos + Vec3::new(0.0, 3.0, 6.0), free_yaw: 0.0, free_pitch: -0.3 }
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, place.in_set(crate::Stage::Camera));
}

fn setup(mut commands: Commands, target: Res<harness::Target>) {
    commands.spawn((
        Camera3d::default(),
        Camera { order: -1, ..default() },
        harness::camera_target(target.windowless),
        MainCam,
        Projection::Perspective(PerspectiveProjection { fov: 1.05, near: 0.05, far: 30000.0, ..default() }),
        Transform::from_xyz(0.0, 100.0, 0.0),
        scene::fog(),
    ));
}

/// After something that has been thrown, from behind it, as long as there is anything to see.
/// `from` is where the camera was.
fn after_it(game: &tango_core::game::Game, from: Vec3, dt: f32) -> Option<(Vec3, Vec3)> {
    let (at, vel, since) = game.in_flight()?;
    let back = -vel.with_y(0.0).normalize_or((at - from).with_y(0.0).normalize_or_zero());
    // Slow to leave, so that it is seen to go. Come down, it is only looked at.
    let speed = vel.length();
    let want = if speed > 3.0 { at + back * 6.5 + Vec3::Y * 2.6 } else { from };
    let keen = 7.0 * ((since - 0.25) / 1.2).clamp(0.0, 1.0);
    let mut eye = from.lerp(want, 1.0 - (-keen * dt).exp());
    let ground = game.world.height(eye.x, eye.z).max(game.world.water_level(eye.x, eye.z));
    eye.y = eye.y.max(ground + 1.4);
    Some((eye, at))
}

/// Places the camera for whichever way the player is looking at the world.
/// One that goes further than it could travel waits for `Focus` to say so.
pub(crate) fn place(
    mut play: ResMut<Play>,
    mut rig: ResMut<Rig>,
    mut focus: ResMut<Focus>,
    mut travel: Local<Option<(bool, Transform, f32)>>,
    mut cam: Single<(&mut Transform, &mut Projection), With<MainCam>>,
    window: Option<Single<&Window, With<bevy::window::PrimaryWindow>>>,
    output: Option<Res<harness::Target>>,
) {
    let play = &mut *play;
    let frame_dt = play.fixed_dt.unwrap_or(play.frame_dt).min(0.1);
    // A restored rig is already in position. Keep even its first frame
    // frozen while the surrounding scenery loads.
    let dt = if play.paused && play.still != Some(crate::play::Still::Fresh) { 0.0 } else { frame_dt };
    let rover = &play.game.rover;
    // The rover as drawn this frame: the camera follows what the player sees.
    let (at, facing) = play.game.shown_rover();
    // Ease the camera around the rover, keeping it in sight even when
    // the driving camera started on the opposite side of the chassis.
    let entering = play.workshop.is_some();
    let t = if entering { play.lift } else { 1. - play.lift };
    let pivot = at + play.hoist();
    let mut transition = |to: Transform, fov: f32, near: f32| {
        if t >= 1. {
            *travel = None;
            return (to, fov, near);
        }
        if travel.as_ref().is_none_or(|(direction,..)| *direction != entering) {
            let start = match &*cam.1 { Projection::Perspective(p) => p.fov, _ => fov };
            *travel = Some((entering, *cam.0, start));
        }
        let (_, from, start) = travel.unwrap();
        let u = t*t*(3.-2.*t);
        let rotation = from.rotation.slerp(to.rotation,u);
        let a = from.rotation.inverse() * (pivot-from.translation);
        let b = to.rotation.inverse() * (pivot-to.translation);
        let eye = pivot - rotation * a.lerp(b,u);
        (Transform::from_translation(eye).with_rotation(rotation), start.lerp(fov,u), 0.035)
    };
    if let Some(bench) = &play.workshop {
        let screen = window.map(|w| w.physical_size()).or_else(|| output.map(|t| t.size.into())).unwrap_or(UVec2::new(960,600)).as_vec2();
        let (eye, fov, near) = bench.view(&play.game).camera(screen.y / crate::hints::bench_scale(screen));
        let (to, fov, near) = transition(Transform::from_translation(pivot).with_rotation(facing) * eye, fov, near);
        *cam.0 = to;
        set_lens(&mut cam.1, fov, near);
        play.view = (cam.0.translation, cam.0.forward().as_vec3());
        return;
    }
    let world = &play.game.world;
    let (mut fov, mut near) = (1.05, 0.05);
    // Keep it following even when another view is showing.
    if play.cam != CamMode::Chase {
        play.chase.held = false;
        play.after = None;
    }
    play.chase.follow(&play.game, dt);

    let toward = |eye: Vec3, look: Vec3| Transform::from_translation(eye).looking_at(look, Vec3::Y);
    let (to, look) = if let Some(shot) = play.shot {
        fov = shot.fov;
        (toward(shot.eye, shot.target), shot.target)
    } else {
        match play.cam {
            CamMode::Chase => {
                let (eye, look) = play.chase.view(&play.game, dt);
                let from = play.after.unwrap_or(eye);
                let thrown = after_it(&play.game, from, dt);
                play.after = thrown.map(|(eye, _)| eye);
                let (eye, look) = thrown.unwrap_or((eye, look));
                (toward(eye, look), look)
            }
            CamMode::Mount => {
                let aim;
                (aim, fov) = play.mount.view(facing, dt);
                near = 0.009;
                let eye = at + facing * mount::lens(&rover.spec);
                (Transform::from_translation(eye).with_rotation(aim), eye + aim * Vec3::NEG_Z)
            }
            // On a tripod: whoever it was on has been and gone a dozen times.
            CamMode::Cinema if play.hurry.on() => {
                fov = focus.now().fov;
                let (eye, to) = play.view;
                (toward(eye, eye + to), eye + to)
            }
            CamMode::Cinema => {
                // The director's clock stops with the island's, and until
                // the next place is ready to be seen.
                let held = play.paused || play.waiting || play.still.is_some() || focus.waiting();
                let cinema = play.cinema.get_or_insert_with(|| tango_core::cinema::Director::new(&play.game));
                let view = cinema.step(&play.game, if held { 0.0 } else { dt });
                fov = view.fov;
                // Leaving the set, free flight starts from where it was looking.
                rig.free_eye = view.eye;
                let to = view.look - view.eye;
                rig.free_yaw = to.x.atan2(-to.z);
                rig.free_pitch = to.y.atan2(to.xz().length());
                (toward(view.eye, view.look), view.look)
            }
            CamMode::Free => {
                let mut eye = rig.free_eye;
                eye.y = eye.y.max(world.height(eye.x, eye.z) + 0.2);
                rig.free_eye = eye;
                let turn = Quat::from_rotation_y(-rig.free_yaw) * Quat::from_rotation_x(rig.free_pitch);
                (toward(eye, eye + turn * Vec3::NEG_Z), eye + turn * Vec3::NEG_Z)
            }
        }
    };
    // The director has framed whoever it is already, and so has a test camera.
    if play.shot.is_none() && play.cam != CamMode::Cinema {
        fov *= play.look.closer();
    }
    if focus.show(Spot::of(world, to.translation, look, fov), frame_dt) {
        let (to, fov, near) = transition(to, fov, near);
        *cam.0 = to;
        set_lens(&mut cam.1, fov, near);
        play.view = (cam.0.translation, cam.0.forward().as_vec3());
    }
}

fn set_lens(projection: &mut Projection, fov: f32, near: f32) {
    if let Projection::Perspective(lens) = projection
        && (lens.fov != fov || lens.near != near)
    {
        lens.fov = fov;
        lens.near = near;
    }
}
