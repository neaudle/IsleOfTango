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
    pub free_eye: Vec3,
    pub free_yaw: f32,
    pub free_pitch: f32,
}

impl Rig {
    /// Settled behind a rover that has just been set down.
    pub fn behind(rover: &tango_core::rover::Rover) -> Self {
        Self {
            yaw: rover.heading(),
            handoff: Handoff::default(),
            focus: rover.pos,
            free_eye: rover.pos + Vec3::new(0.0, 3.0, 6.0),
            free_yaw: 0.0,
            free_pitch: -0.3,
        }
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
    /// How far the view has drawn back to keep a wagon on the hook, or
    /// whoever has picked the rover up, in frame, 0..1.
    trail: f32,
}

impl Handoff {
    // Start dragging from the angle actually on screen. Otherwise the camera
    // unwinds underneath the mouse as the automatic framing fades.
    fn take_over(&mut self, chase: &mut crate::chase::Chase) {
        if chase.held && !chase.close && self.turn != 0.0 {
            chase.orbit.x = wrap(chase.orbit.x + self.turn);
            self.turn = 0.0;
        }
    }

    fn update(&mut self, play: &Play, heading: f32, moving: bool, dt: f32) {
        use tango_core::people::Doing::*;
        let game = &play.game;
        let rover = &game.rover;
        self.manual = play.chase.close || play.bench.is_some() || play.chase.held || (self.manual && !moving);
        self.linger = (self.linger - dt).max(0.0);
        let forward = Vec3::new(heading.sin(), 0.0, -heading.cos());
        let right = forward.cross(Vec3::Y);
        if moving || self.manual {
            self.guest = None;
        } else {
            let active = game.people.iter().enumerate().filter(|(_, p)| {
                p.pos.distance_squared(rover.pos) < 25.0 && match p.doing {
                    Fetching | Lifting(_) => p.after(&game.errands).is_some_and(|i|
                        game.aboard(i) || game.items[i].pos.distance_squared(rover.pos) < 2.25),
                    ToRover | Righting(_) => !p.helping_bot(),
                    Answering(_) | ToGift | Gifting(_) | ToCharge | Charging(_) | Pushing(_) | ToInvite | Inviting(_) => true,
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
        let carried = game.people.iter().any(|p| p.holding_rover() || matches!(p.doing, SeeingOff(_)));
        // The same when backing up to one: its nose is behind the tail,
        // where a driver looking ahead cannot see it.
        let backing = rover.speed() < -0.05
            && game.hitch.gear.iter().any(|g| {
                let to = game.items[g.item].pos - rover.pos;
                to.length() < 3.2 && to.dot(rover.forward()) < 0.0
            });
        // Going backwards the wagon is what is being driven.
        let trail: f32 = if game.towing().is_some() && rover.speed() < -0.05 { 1.5 } else if game.towing().is_some() || backing || carried { 1.0 } else { 0.0 };
        self.trail += (trail - self.trail) * (1.0 - (-1.6 * dt).exp());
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
/// One that goes further than it could travel waits for `Focus` to say so.
fn place(
    mut play: ResMut<Play>,
    mut rig: ResMut<Rig>,
    mut focus: ResMut<Focus>,
    window: Option<Single<&Window, With<bevy::window::PrimaryWindow>>>,
    target: Res<harness::Target>,
    mut cam: Single<(&mut Transform, &mut Projection), With<MainCam>>,
) {
    let play = &mut *play;
    let dt = play.fixed_dt.unwrap_or(play.frame_dt).min(0.1);
    let rover = &play.game.rover;
    // The rover as drawn this frame: the camera follows what the player sees.
    let (at, facing) = play.game.shown_rover();
    let nose = facing * Vec3::NEG_Z;
    let world = &play.game.world;
    let (mut fov, mut near) = (1.05, 0.05);
    // Keep the rig following even when another view is showing.
    let moving = rover.vel.length() > 0.8;
    let ease = 1.0 - (-3.2 * dt).exp();
    // In somebody's hands, or out of them and turning over in the air, the
    // nose is no guide to anything: hold still and watch it go.
    use tango_core::people::Doing;
    let flung = play.game.people.iter().any(|p| matches!(p.doing, Doing::Dumping(_)) || matches!(p.doing, Doing::SeeingOff(t) if t < 3.0));
    if !flung {
        rig.yaw += wrap(nose.x.atan2(-nose.z) - rig.yaw) * ease;
    }
    if play.cam != CamMode::Chase {
        play.chase.held = false;
    }
    play.chase.follow(moving, dt);
    let want = at + Vec3::Y * 0.28;
    let snap = 1.0 - (-14.0 * dt).exp();
    // Set down somewhere else: be behind it already.
    if rig.focus.distance(want) > 5.0 {
        rig.focus = want;
        rig.yaw = nose.x.atan2(-nose.z);
    }
    rig.focus = rig.focus.lerp(want, snap);

    let toward = |eye: Vec3, look: Vec3| Transform::from_translation(eye).looking_at(look, Vec3::Y);
    let (mut to, look) = if let Some(shot) = play.shot {
        fov = shot.fov;
        (toward(shot.eye, shot.target), shot.target)
    } else if play.bench.is_some() {
        fov = crate::workbench::FOV;
        near = 0.015;
        let wiring = play.wiring();
        let loose = play.bench_loose();
        // Face the rack from the aisle regardless of which way the rover parked.
        let rack = loose.filter(|_| play.bench_part().is_some_and(|i| play.game.on_shelf(i)))
            .and_then(|p| world.hall_at(p.xz()));
        let camera = &mut play.hand.camera;
        let yaw = rack.map_or_else(|| nose.x.atan2(-nose.z), |hall| std::f32::consts::PI - hall.yaw) + camera.orbit.x;
        let back = Vec3::new(-yaw.sin(), 0.0, yaw.cos());
        // Leave the right side for the setup card, even when looking straight down.
        let centre = at + facing * rover.spec.body_offset + Vec3::Y * 0.08;
        let right = Vec3::Y.cross(back);
        let size = window.map_or_else(|| UVec2::from(target.size).as_vec2(), |w| w.size());
        let height = size.y.max(1.0);
        let card = if wiring { height * (crate::workbench::CARD.x + 0.04) } else { 420.0 };
        let card = card.min(size.x * 0.66);
        let distance = camera.distance * (0.92 * height / (size.x - card).max(1.0)).clamp(1.0, 2.5);
        let pivot = centre + right * distance * (fov * 0.5).tan() * card / height;
        // Go over to a part that lies out of the picture.
        let sight = back * camera.orbit.y.cos() + Vec3::Y * camera.orbit.y.sin();
        let edge = Vec2::new(size.x / height * 0.5, 0.5) - 0.08;
        let away = loose.filter(|p| {
            crate::workbench::project((pivot + sight * distance, -sight), *p).is_none_or(|(q, _)| q.abs().cmpgt(edge).any())
        });
        let lean = &mut play.hand.lean;
        *lean = lean.lerp(away.map_or(Vec3::ZERO, |p| p - centre), 1.0 - (-9.0 * dt).exp());
        let pivot = pivot + *lean;
        let mut eye = camera.eye(world, pivot, back, camera.orbit.y, distance, dt);
        eye.y = eye.y.max(world.height(eye.x, eye.z) + 0.12);
        (toward(eye, pivot), pivot)
    } else {
        match play.cam {
            CamMode::Chase => {
                rig.handoff.take_over(&mut play.chase);
                let (orbit, distance, close) = play.chase.framing();
                let heading = rig.yaw + orbit.x;
                rig.handoff.update(play, heading, moving, dt);
                let yaw = heading + rig.handoff.turn;
                // Stand back and a little higher from a wagon, whose load is part
                // of what is being driven, or to see whose hands the rover is in.
                let trail = rig.handoff.trail * (1.0 - close);
                let pitch = (0.3 + 0.1 * trail + orbit.y).clamp(0.05, 1.45);
                let back = Vec3::new(-yaw.sin(), 0.0, yaw.cos());
                let dist = distance * (1.0 + 0.16 * rig.handoff.weight + 0.5 * trail);
                // Keep the work area still while the jaws move between ground and lid.
                let work = facing * play.game.arm.foot.unwrap_or_default().turn.out();
                let pivot = rig.focus + (work * 0.32 - Vec3::Y * 0.16) * close;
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
                let road = pivot + (-back * 0.9 + Vec3::Y * 0.1) * room * (1.0 - close);
                let look = road + rig.handoff.pan * room * (1.0 - close);
                // Past the lowest it goes, it tips up from where it is.
                let ahead = look - eye;
                let look = eye + Quat::from_axis_angle(ahead.cross(Vec3::Y).normalize_or(Vec3::X), crate::chase::Chase::tip(orbit)) * ahead;
                (toward(eye, look), look)
            }
            CamMode::Mount => {
                let aim;
                (aim, fov) = play.mount.view(facing, dt);
                near = 0.009;
                let eye = at + facing * mount::lens(&rover.spec);
                (Transform::from_translation(eye).with_rotation(aim), eye + aim * Vec3::NEG_Z)
            }
            CamMode::Drone => {
                let d = &play.game.drone;
                let f = &play.flight;
                let at = play.game.shown(d.pos, d.vel);
                let back = Vec3::new(-f.yaw.sin(), 0.0, f.yaw.cos());
                // Level, it looks from a little over the rotors; from straight
                // above, right down past them at the claw.
                let pivot = at + Vec3::Y * 0.12 * f.pitch.cos();
                let mut eye = play.chase.eye(world, pivot, back, f.pitch, f.distance, dt);
                eye.y = eye.y.max(world.height(eye.x, eye.z).max(world.water_level(eye.x, eye.z)) + 0.15);
                (toward(eye, pivot), pivot)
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
    if play.title {
        // The menu has the left of the picture, so they take the right.
        to.rotate_local_y(((fov * 0.5).tan() * 0.45).atan());
    }
    if focus.show(Spot::of(world, to.translation, look, fov), dt) {
        *cam.0 = to;
        set_lens(&mut cam.1, fov, near);
    }
}

/// Remember where the camera is for the next look, and put the card away
/// once whatever it is about has been left well behind.
fn look_fades(mut play: ResMut<Play>, cam: Single<(&Transform, &Projection), With<MainCam>>) {
    let (cam, lens) = *cam;
    play.view = (cam.translation, cam.forward().as_vec3());
    if let Some(cursor) = play.aim && let Projection::Perspective(lens) = lens {
        let xy = cursor * (2.0 * (lens.fov * 0.5).tan());
        let ray = cam.rotation * Vec3::new(xy.x, -xy.y, -1.0);
        play.preview = play.pick(cam.translation, ray);
    }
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


#[cfg(test)]
mod tests {
    use super::*;
    use tango_core::people::Doing;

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
