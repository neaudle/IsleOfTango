// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Where the one camera stands for each way of looking at the island.

use crate::focus::{Focus, Spot};
use crate::{CamMode, MainCam, Play, harness, mount, scene};
use bevy::prelude::*;

#[derive(Resource)]
pub struct Rig {
    pub yaw: f32,
    handoff: Handoff,
    pub focus: Vec3,
    /// Heading confidence falls as the rover tips and returns slowly after landing.
    steady: f32,
    /// How much further back it is for the trailer, m.
    tow: f32,
    pub free_eye: Vec3,
    pub free_yaw: f32,
    pub free_pitch: f32,
}

/// The length of the trailer and its bar, near enough, m.
const TOWING: f32 = 1.2;

impl Rig {
    /// Settled behind a rover that has just been set down.
    pub fn behind(rover: &tango_core::rover::Rover) -> Self {
        Self {
            yaw: rover.heading(),
            handoff: Handoff::default(),
            focus: rover.pos,
            steady: 1.0,
            tow: 0.0,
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
    }
}

// A small, additive adjustment to the driver's view. Keep the side chosen on
// approach even if the visitor walks across the centre line at the rack.
#[derive(Default)]
struct Handoff {
    guest: Option<usize>,
    side: f32,
    linger: f32,
    manual: bool,
    turn: f32,
    weight: f32,
    pan: Vec3,
}

impl Handoff {
    // Start dragging from the angle actually on screen. Otherwise the camera
    // unwinds underneath the mouse as the automatic framing fades.
    fn take_over(&mut self, chase: &mut crate::chase::Chase) {
        if chase.held && self.turn != 0.0 {
            chase.orbit.x = wrap(chase.orbit.x + self.turn);
            self.turn = 0.0;
        }
    }

    fn update(&mut self, play: &Play, heading: f32, moving: bool, dt: f32) {
        use tango_core::people::Doing::*;
        let game = &play.game;
        let rover = &game.rover;
        self.manual = play.chase.held || (self.manual && !moving);
        self.linger = (self.linger - dt).max(0.0);
        let forward = Vec3::new(heading.sin(), 0.0, -heading.cos());
        let right = forward.cross(Vec3::Y);
        if moving || self.manual {
            self.guest = None;
        } else {
            let active = game.people.iter().enumerate().filter(|(_, p)| {
                p.pos.distance_squared(rover.pos) < 25.0 && match p.doing {
                    Fetching | Lifting(_) => p.after().is_some_and(|i|
                        game.aboard(i) || game.items[i].pos.distance_squared(rover.pos) < 2.25),
                    ToRover | Righting(_) | Answering(_) | Pushing(_) => true,
                    _ => false,
                }
            }).min_by_key(|(i, _)| Some(*i) != self.guest);
            if let Some((i, p)) = active {
                if self.guest != Some(i) {
                    self.guest = Some(i);
                    self.side = (p.pos - rover.pos).dot(right).signum();
                }
                self.linger = 1.6;
            } else if self.linger == 0.0 {
                self.guest = None;
            }
        }

        let mut turn = 0.0;
        let mut pan = Vec3::ZERO;
        let mut weight = 0.0;
        if let Some(p) = self.guest.and_then(|i| game.people.get(i)) {
            let to = p.pos - rover.pos;
            weight = ((5.0 - to.length()) / 2.5).clamp(0.0, 1.0);
            // Separate overlapping silhouettes. A side-on view needs no orbit.
            let dir = (to * Vec3::new(1.0, 0.0, 1.0)).normalize_or_zero();
            let overlap = (1.0 - dir.dot(right).abs() / 0.65).max(0.0);
            turn = -self.side * dir.dot(forward) * overlap * 0.48 * weight;
            let across = right * (to.dot(right) * 0.42).clamp(-0.55, 0.55);
            let lift = (to.y + p.build.height * 0.55 - 0.38).clamp(0.0, 0.45);
            pan = (across + Vec3::Y * lift - forward * 0.48) * weight;
        }
        // Ease the actual offsets, including on departure and manual takeover.
        let ease = 1.0 - (-2.4 * dt).exp();
        self.turn += (turn - self.turn) * ease;
        self.pan = self.pan.lerp(pan, ease);
        self.weight += (weight - self.weight) * ease;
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
    // Settle the first view of a loaded island immediately. During a
    // pause lens and orbit stop, but scenery can still finish loading.
    let dt = if play.paused && !play.still {
        if focus.now().fov == 0.0 { 1.0 } else { 0.0 }
    } else {
        frame_dt
    };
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
                rig.handoff.take_over(&mut play.chase);
                let orbit = play.chase.orbit;
                let heading = rig.yaw + orbit.x;
                rig.handoff.update(play, heading, moving, dt);
                let yaw = heading + rig.handoff.turn;
                let pitch = (0.3 + orbit.y).clamp(0.05, 1.45);
                let back = Vec3::new(-yaw.sin(), 0.0, yaw.cos());
                // Back far enough to have what is in tow in front of it too.
                let tow = if play.game.trailer.as_ref().is_some_and(|t| t.hitched) { TOWING } else { 0.0 };
                rig.tow += (tow - rig.tow) * (1.0 - (-2.0 * dt).exp());
                let dist = play.chase.distance * (1.0 + 0.16 * rig.handoff.weight) + rig.tow;
                let pivot = rig.focus;
                let mut eye = play.chase.eye(world, pivot, back, pitch, dist, dt);
                // Never inside somebody: look over their head instead.
                for p in &play.game.people {
                    if p.pos.xz().distance(eye.xz()) < 0.9 && !matches!(p.doing, tango_core::people::Doing::Indoors) {
                        eye.y = eye.y.max(p.pos.y + p.build.height + 0.45);
                    }
                }
                // Never under the ground.
                eye.y = eye.y.max(world.height(eye.x, eye.z).max(world.water_level(eye.x, eye.z)) + 0.25);
                // Look a little past the rover so the way ahead is in frame.
                let room = ((eye.xz().distance(pivot.xz()) - 0.8) / 1.4).clamp(0.0, 1.0);
                let road = pivot + (-back * 0.9 + Vec3::Y * 0.1) * room;
                let look = road + rig.handoff.pan * room;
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
    use tango_core::people::Doing;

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
        let after = Quat::from_rotation_y(-yaw - 1.2);
        let mut quickest: f32 = 0.0;
        for _ in 0..300 {
            let was = rig.yaw;
            rig.follow(last, after, dt);
            quickest = quickest.max(wrap(rig.yaw - was).abs() / dt);
        }
        assert!(wrap(rig.yaw - yaw - 1.2).abs() < 0.05 && quickest < 1.6, "round again gently: {quickest}");
    }

    #[test]
    fn handoff_respects_a_parked_orbit_and_fades_on_departure() {
        let mut play = Play::fresh(42);
        let mut view = Handoff::default();
        let at = play.game.rover.pos;
        play.game.people[0].doing = Doing::Carrying;
        play.game.people[0].pos = at + Vec3::Z;
        let dt = 1.0 / 60.0;
        view.update(&play, 0.0, false, dt);
        assert_eq!(view.guest, None, "unrelated passers-by leave the view alone");
        play.game.people[0].doing = Doing::Answering(0.0);
        for _ in 0..120 {
            view.update(&play, 0.0, false, dt);
        }
        assert!((0.3..0.49).contains(&view.turn.abs()));
        let pan = view.pan;
        view.update(&play, 0.0, true, dt);
        assert!(view.pan.distance(pan) < 0.04);
        play.chase.adjust(true, Vec2::X * 300.0, 0.0);
        let expected = view.turn + 1.5;
        view.take_over(&mut play.chase);
        view.update(&play, play.chase.orbit.x, false, dt);
        assert!((play.chase.orbit.x + view.turn - expected).abs() < 0.001);
        play.chase.held = false;
        for _ in 0..150 {
            view.update(&play, 1.5, false, dt);
        }
        assert!(view.pan.length() < 0.01 && view.turn.abs() < 0.01);
        view.update(&play, 1.5, true, dt);
        view.update(&play, 1.5, false, dt);
        assert_eq!(view.guest, Some(0));
        assert!(view.turn.abs() < 0.01, "side view already separates the pair");
    }
}
