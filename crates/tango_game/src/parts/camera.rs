// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Where the one camera stands for each way of looking at the island.

use crate::focus::{Focus, Spot};
use crate::{CamMode, MainCam, Play, harness, mount, scene};
use bevy::prelude::*;
use tango_core::people::Doing;

#[derive(Resource, Clone, serde::Serialize, serde::Deserialize)]
pub struct Rig {
    pub yaw: f32,
    pub focus: Vec3,
    /// Heading confidence falls as the rover tips and returns slowly after landing.
    steady: f32,
    /// How much further back it is for the trailer, m.
    tow: f32,
    /// How much of the view somebody sat on the trailer takes up: 1 for a
    /// grown-up two metres tall, 0 with nobody there.
    #[serde(default)]
    rider: f32,
    pub free_eye: Vec3,
    pub free_yaw: f32,
    pub free_pitch: f32,
}

/// The length of the trailer and its bar, near enough, m.
const TOWING: f32 = 1.2;
/// The furthest the view trails behind the rover, m.
const TRAILS: f32 = 0.9;
/// To see past a passenger: this much further back, to one side and up, m,
/// m and radians, and this far round, radians.
const PAST: (f32, f32, f32, f32) = (1.5, 0.6, 0.08, 0.2);

impl Rig {
    /// Settled behind a rover that has just been set down.
    pub fn behind(rover: &tango_core::rover::Rover) -> Self {
        Self {
            yaw: rover.heading(),
            focus: rover.pos,
            steady: 1.0,
            tow: 0.0,
            rider: 0.0,
            free_eye: rover.pos + Vec3::new(0.0, 3.0, 6.0),
            free_yaw: 0.0,
            free_pitch: -0.3,
        }
    }

    /// Keep behind the rover as drawn. One that is tumbling throws its nose
    /// right round several times a second, so the view keeps the heading it
    /// had, lets the bounces go by, and comes round again once it has landed.
    fn follow(&mut self, at: Vec3, facing: Quat, dt: f32) {
        let nose = facing * Vec3::NEG_Z;
        let heading = nose.x.atan2(-nose.z);
        let level = (((facing * Vec3::Y).y - 0.45) / 0.3).clamp(0.0, 1.0);
        // Off at once, and back only when it has stayed on its wheels.
        let rate = if level < self.steady { 14.0 } else { 1.6 };
        self.steady += (level - self.steady) * (1.0 - (-rate * dt).exp());
        let want = at + Vec3::Y * 0.28;
        // Set down somewhere else: be behind it already.
        if self.focus.distance(want) > 5.0 {
            (self.focus, self.yaw, self.steady) = (want, heading, 1.0);
            return;
        }
        // A moment the right way up on the way over is not a landing.
        let landed = (2.0 * self.steady - 1.0).max(0.0);
        self.yaw += wrap(heading - self.yaw) * (1.0 - (-3.2 * landed * level * dt).exp());
        let ease = |rate: f32| 1.0 - (-rate * dt).exp();
        let (along, up) = (ease(6.0 + 8.0 * landed), ease(3.0 + 11.0 * landed));
        self.focus += (want - self.focus) * Vec3::new(along, up, along);
        // However fast it falls, it stays in the picture.
        self.focus = want - (want - self.focus).clamp_length_max(TRAILS);
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, place.in_set(crate::Stage::Camera));
}

fn setup(mut commands: Commands, target: Res<harness::Target>) {
    commands.spawn((
        Camera3d::default(),
        harness::camera_target(target.windowless),
        MainCam,
        Projection::Perspective(PerspectiveProjection { fov: 1.05, near: 0.05, far: 30000.0, ..default() }),
        Transform::from_xyz(0.0, 100.0, 0.0),
        scene::fog(),
    ));
}

pub fn wrap(a: f32) -> f32 {
    (a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

/// Places the camera for whichever way the player is looking at the world.
/// One that goes further than it could travel waits for `Focus` to say so.
pub(crate) fn place(
    mut play: ResMut<Play>,
    mut rig: ResMut<Rig>,
    mut focus: ResMut<Focus>,
    mut cam: Single<(&mut Transform, &mut Projection), With<MainCam>>,
) {
    let play = &mut *play;
    let frame_dt = play.fixed_dt.unwrap_or(play.frame_dt).min(0.1);
    // A restored rig is already in position. Keep even its first frame
    // frozen while the surrounding scenery loads.
    let dt = if play.paused && !play.still { 0.0 } else { frame_dt };
    let rover = &play.game.rover;
    // The rover as drawn this frame: the camera follows what the player sees.
    let (at, facing) = play.game.shown_rover();
    let world = &play.game.world;
    let (mut fov, mut near) = (1.05, 0.05);
    // Keep the rig following even when another view is showing.
    let moving = rover.vel.length() > 0.8;
    if play.cam != CamMode::Chase {
        play.chase.held = false;
    }
    play.chase.follow(moving, dt);
    rig.follow(at, facing, dt);

    let toward = |eye: Vec3, look: Vec3| Transform::from_translation(eye).looking_at(look, Vec3::Y);
    let (to, look) = if let Some(shot) = play.shot {
        fov = shot.fov;
        (toward(shot.eye, shot.target), shot.target)
    } else {
        match play.cam {
            CamMode::Chase => {
                let orbit = play.chase.orbit;
                // Over the shoulder of whoever is sat up behind it.
                let tall = play.game.people.iter().filter(|p| p.doing == Doing::Riding).map(|p| p.build.height).fold(0.0, f32::max);
                rig.rider += ((tall / 2.0).min(1.1) - rig.rider) * (1.0 - (-1.6 * dt).exp());
                let (further, aside, up, round) = PAST;
                // Looked at from anywhere but behind, they are not in the way.
                let hides = rig.rider * orbit.x.cos().max(0.0);
                let yaw = rig.yaw + orbit.x - round * hides;
                let pitch = (0.3 + up * hides + orbit.y).clamp(0.05, 1.45);
                let back = Vec3::new(-yaw.sin(), 0.0, yaw.cos());
                // Back far enough to have what is in tow in front of it too.
                let tow = if play.game.trailer.as_ref().is_some_and(|t| t.hitched) { TOWING } else { 0.0 };
                rig.tow += (tow - rig.tow) * (1.0 - (-2.0 * dt).exp());
                let dist = play.chase.distance + rig.tow + further * rig.rider;
                let pivot = rig.focus + Vec3::new(yaw.cos(), 0.0, yaw.sin()) * (aside * hides);
                let mut eye = play.chase.eye(world, pivot, back, pitch, dist, dt);
                // Never under the ground.
                eye.y = eye.y.max(world.height(eye.x, eye.z).max(world.water_level(eye.x, eye.z)) + 0.25);
                // Look a little past the rover so the way ahead is in frame.
                let room = ((eye.xz().distance(pivot.xz()) - 0.8) / 1.4).clamp(0.0, 1.0);
                let look = pivot + (-back * 0.9 + Vec3::Y * 0.1) * room;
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
                let held = play.paused || play.waiting || play.still || focus.waiting();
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
    if focus.show(Spot::of(world, to.translation, look, fov), frame_dt) {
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


#[cfg(test)]
mod tests {
    use super::*;

    /// End over end down a hill, bouncing: the view neither swings round with
    /// the nose nor jumps with every knock, and is behind it again afterwards.
    #[test]
    fn a_tumble_does_not_shake_the_view() {
        let play = Play::fresh(42);
        let mut rig = Rig::behind(&play.game.rover);
        let (start, yaw, dt) = (play.game.rover.pos, rig.yaw, 1.0 / 60.0);
        let upright = Quat::from_rotation_y(-yaw);
        let (mut swung, mut last) = (0.0, rig.focus);
        let mut jolt: f32 = 0.0;
        for n in 0..180 {
            let t = n as f32 * dt;
            let facing = upright * Quat::from_rotation_x(-7.0 * t) * Quat::from_rotation_z(2.0 * t);
            let at = start + upright * Vec3::NEG_Z * 4.0 * t + Vec3::Y * (0.5 * (t * 9.0).sin().abs() - t);
            let was = rig.yaw;
            rig.follow(at, facing, dt);
            swung += wrap(rig.yaw - was).abs();
            if n > 30 {
                jolt = jolt.max((rig.focus.y - last.y).abs() / dt);
            }
            last = rig.focus;
            assert!(rig.focus.distance(at) < 1.6, "still in the picture");
        }
        assert!(swung < 0.25, "swung {swung} rad");
        assert!(jolt < 2.6, "{jolt} m/s up and down");
        // Off the edge of something high, still going over.
        let from = last;
        for n in 0..180 {
            let t = n as f32 * dt;
            let facing = upright * Quat::from_rotation_x(-7.0 * t);
            let was = rig.yaw;
            rig.follow(from - Vec3::Y * 4.9 * t * t, facing, dt);
            assert!(wrap(rig.yaw - was).abs() < 0.02, "swung round on the way down");
            last = rig.focus;
        }
        assert!(from.y - last.y > 40.0, "left behind at {last}");
        let after = Quat::from_rotation_y(-yaw - 1.2);
        let mut quickest: f32 = 0.0;
        for _ in 0..300 {
            let was = rig.yaw;
            rig.follow(last, after, dt);
            quickest = quickest.max(wrap(rig.yaw - was).abs() / dt);
        }
        assert!(wrap(rig.yaw - yaw - 1.2).abs() < 0.05 && quickest < 1.6, "round again gently: {quickest}");
    }
}
