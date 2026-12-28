// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Where the one camera stands for each way of looking at the island.

use crate::{CamMode, MainCam, Play, assist, harness, mount, scene, terrain};
use bevy::prelude::*;

#[derive(Resource)]
pub struct Rig {
    pub yaw: f32,
    /// How far the view has turned to take in an islander at the rover.
    pub company: f32,
    pub turn: f32,
    pub guest: usize,
    pub linger: f32,
    pub focus: Vec3,
    pub free_eye: Vec3,
    pub free_yaw: f32,
    pub free_pitch: f32,
}

impl Rig {
    /// Settled behind a rover that has just been set down.
    pub fn behind(rover: &tango_core::rover::Rover) -> Self {
        Self {
            yaw: rover.heading(),
            company: 0.0,
            turn: 0.0,
            guest: 0,
            linger: 0.0,
            focus: rover.pos,
            free_eye: rover.pos + Vec3::new(0.0, 3.0, 6.0),
            free_yaw: 0.0,
            free_pitch: -0.3,
        }
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, (place, look_fades).chain().in_set(crate::Stage::Camera));
}

fn setup(mut commands: Commands, target: Res<harness::Target>) {
    commands.spawn((
        Camera3d::default(),
        harness::camera_target(target.windowless),
        MainCam,
        bevy_egui::PrimaryEguiContext,
        Projection::Perspective(PerspectiveProjection { fov: 1.05, near: 0.05, far: 30000.0, ..default() }),
        Transform::from_xyz(0.0, 100.0, 0.0),
        scene::fog(),
    ));
}

pub fn wrap(a: f32) -> f32 {
    (a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

/// Places the camera for whichever way the player is looking at the world.
fn place(
    time: Res<Time>,
    mut play: ResMut<Play>,
    mut rig: ResMut<Rig>,
    mut focus: ResMut<terrain::Focus>,
    mut cam: Single<(&mut Transform, &mut Projection), With<MainCam>>,
) {
    let play = &mut *play;
    let dt = play.fixed_dt.unwrap_or(time.delta_secs()).min(0.1);
    let rover = &play.game.rover;
    let world = &play.game.world;
    let mut fov = 1.05;
    // Keep the rig following even when another view is showing.
    let moving = rover.vel.length() > 0.8;
    let ease = 1.0 - (-3.2 * dt).exp();
    rig.yaw += wrap(rover.heading() - rig.yaw) * ease;
    if play.cam != CamMode::Chase || play.assist.is_some() {
        play.chase.held = false;
    }
    play.chase.follow(moving, dt);
    let want = rover.pos + Vec3::Y * 0.28;
    let snap = 1.0 - (-14.0 * dt).exp();
    rig.focus = if rig.focus.distance(want) > 5.0 { want } else { rig.focus.lerp(want, snap) };

    let (eye, look) = if let Some(shot) = play.shot {
        fov = shot.fov;
        focus.0 = Vec2::new(shot.target.x, shot.target.z);
        (shot.eye, shot.target)
    } else if let Some(a) = &play.assist {
        focus.0 = rover.pos.xz();
        *cam.0 = a.camera(&play.game);
        set_lens(&mut cam.1, assist::FOV, 0.05);
        return;
    } else {
        match play.cam {
            CamMode::Chase => {
                // Someone handling the rover or its load is worth turning to see.
                let busy = play.game.people.iter().position(|p| {
                    use tango_core::people::Doing::*;
                    matches!(p.doing, Fetching | Lifting(_) | Carrying | Setting(_) | Thanking(_) | ToRover | Righting(_) | Answering(_))
                });
                // Stay with them a moment after they are done.
                rig.linger = (rig.linger - dt).max(0.0);
                if let Some(i) = busy {
                    rig.guest = i;
                    rig.linger = 2.5;
                }
                let caller = play.game.people.get(rig.guest).filter(|p| rig.linger > 0.0 && !play.chase.held && !moving && p.pos.distance(rover.pos) < 9.0);
                let slow = 1.0 - (-2.2 * dt).exp();
                rig.company += (if caller.is_some() { 1.0 } else { 0.0 } - rig.company) * slow;
                let mut toward = rig.focus;
                if let Some(p) = caller {
                    let to = p.pos - rover.pos;
                    // Stand off to one side so the rover does not hide them.
                    let want = wrap(to.x.atan2(-to.z) - 0.35 - rig.yaw);
                    rig.turn += wrap(want - rig.turn) * slow;
                    toward = rover.pos.lerp(p.pos + Vec3::Y * (p.build.height * 0.55), 0.6);
                }
                let k = rig.company;
                let yaw = rig.yaw + play.chase.orbit.x * (1.0 - k) + rig.turn * k;
                let pitch = (0.3 + play.chase.orbit.y).clamp(0.05, 1.45);
                let back = Vec3::new(-yaw.sin(), 0.0, yaw.cos());
                let dist = play.chase.distance * (1.0 + 0.5 * k);
                let mut eye = play.chase.eye(world, rig.focus, back, pitch, dist, dt);
                // Never inside somebody: look over their head instead.
                for p in &play.game.people {
                    if p.pos.xz().distance(eye.xz()) < 0.9 && !matches!(p.doing, tango_core::people::Doing::Indoors) {
                        eye.y = eye.y.max(p.pos.y + p.build.height + 0.45);
                    }
                }
                // Never under the ground.
                eye.y = eye.y.max(world.height(eye.x, eye.z).max(world.water_level(eye.x, eye.z)) + 0.25);
                focus.0 = Vec2::new(rover.pos.x, rover.pos.z);
                // Look a little past the rover so the way ahead is in frame.
                let room = ((eye.xz().distance(rig.focus.xz()) - 0.8) / 1.4).clamp(0.0, 1.0);
                let road = rig.focus + (-back * 0.9 + Vec3::Y * 0.1) * room;
                (eye, road.lerp(toward, k * room))
            }
            CamMode::Mount => {
                let (aim, fov) = play.mount.view(rover.rot, dt);
                let eye = rover.pos + rover.rot * mount::lens(&rover.spec);
                focus.0 = Vec2::new(rover.pos.x, rover.pos.z);
                cam.0.translation = eye;
                cam.0.rotation = aim;
                set_lens(&mut cam.1, fov, 0.009);
                return;
            }
            CamMode::Tv => {
                // The director's clock stops with the island's.
                let held = play.paused || play.waiting || play.still;
                let tv = play.tv.get_or_insert_with(|| tango_core::tv::Director::new(&play.game));
                let view = tv.step(&play.game, if held { 0.0 } else { dt });
                fov = view.fov;
                focus.0 = view.look.xz();
                // Leaving the set, free flight starts from where it was looking.
                rig.free_eye = view.eye;
                let to = view.look - view.eye;
                rig.free_yaw = to.x.atan2(-to.z);
                rig.free_pitch = to.y.atan2(to.xz().length());
                (view.eye, view.look)
            }
            CamMode::Free => {
                let mut eye = rig.free_eye;
                eye.y = eye.y.max(world.height(eye.x, eye.z) + 0.2);
                rig.free_eye = eye;
                focus.0 = Vec2::new(eye.x, eye.z);
                let turn = Quat::from_rotation_y(-rig.free_yaw) * Quat::from_rotation_x(rig.free_pitch);
                (eye, eye + turn * Vec3::NEG_Z)
            }
        }
    };
    *cam.0 = Transform::from_translation(eye).looking_at(look, Vec3::Y);
    set_lens(&mut cam.1, fov, 0.05);
}

/// Remember where the camera is for the next look, and put the card away
/// once whatever it is about has been left well behind.
fn look_fades(mut play: ResMut<Play>, cam: Single<&Transform, With<MainCam>>) {
    play.view = (cam.translation, cam.forward().as_vec3());
    if let Some(s) = play.look
        && let Some((at, size)) = tango_core::inspect::place_of(&play.game, s)
        && at.distance(cam.translation) - size > play.look_range() * 1.6
    {
        play.look = None;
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

