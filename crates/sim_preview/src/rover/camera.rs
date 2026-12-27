//! Keep a steady distance through gates and under awnings. The scenery
//! between the eye and the cooler gives way while the driver steers.
use super::*;
use std::f32::consts::{PI, TAU};

/// How far back and how high the eye rides with nothing in the way.
const BACK: f32 = 2.7;
const UP: f32 = 1.65;
/// A speaker this near is worth turning to.
const HEARD: f32 = 16.;
/// How long the view stays on someone who spoke before it comes back.
const LOOK: f32 = 4.5;

#[derive(Default)]
pub(super) struct Chase {
    yaw: f32,
    back: f32,
    /// How far the view has turned to a speaker, 0 to 1.
    glance: f32,
    /// Ease out beside the stack for an assisted lift.
    crane: f32,
    linger: f32,
    live: bool,
    speaker: Option<Vec3>,
    lift: f32,
    looking: bool,
    /// Seconds since the player last steered, whom the view last turned
    /// to and for how long it has been on them.
    idle: f32,
    heard: Option<Vec3>,
    looked: f32,
    /// Alt held: how far the player has turned and tipped the view.
    pub(super) look: Vec2,
}

fn wrap(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

impl Rover {
    /// Alt and the mouse look round without moving the arm. Letting go
    /// swings the view back behind the bot.
    pub(super) fn cam_look(&mut self, by: Option<Vec2>, dt: f32) {
        self.cam.looking = by.is_some();
        let look = &mut self.cam.look;
        match by {
            Some(by) => {
                look.x = wrap(look.x - by.x * 0.006);
                look.y = (look.y + by.y * 0.006).clamp(-0.6, 1.4);
            }
            None => *look *= (-7. * dt).exp(),
        }
    }

    /// How far behind the bot the eye is riding.
    pub(super) fn chase_back(&self) -> f32 {
        self.cam.back
    }

    /// Start again from straight behind, as on taking the wheel.
    pub(super) fn chase_reset(&mut self) {
        self.cam = Chase::default();
    }

    /// Someone speaking to the bot from close enough to turn to.
    fn speaker(&self, feed: &Feed) -> Option<Vec3> {
        let (who, _) = self.caption(feed)?;
        let at = crate::location(feed, who);
        let gap = at - self.pos;
        (gap.xz().length() < HEARD && gap.xz().length() > 0.3 && gap.y.abs() < 4.).then_some(at)
    }

    /// Where a voice is, for someone who cannot be seen: how far, which way.
    pub fn whereabouts(&self, feed: &Feed, who: usize) -> String {
        let gap = Quat::from_rotation_y(-self.yaw) * (crate::location(feed, who) - self.pos);
        let metres = gap.xz().length();
        let side = if gap.z.abs() >= gap.x.abs() {
            if gap.z < 0. { "ahead" } else { "behind you" }
        } else if gap.x < 0. {
            "to your left"
        } else {
            "to your right"
        };
        if metres < 1.5 {
            "right beside you".into()
        } else {
            format!("{metres:.0} m {side}")
        }
    }

    /// Someone is standing between the bot and the eye `back` metres
    /// behind it along `dir`. A person is not a wall: the eye looks over
    /// their head instead of diving in on top of the lid.
    fn someone_behind(&self, dir: Vec3, back: f32) -> bool {
        self.near().iter().any(|&(_, at)| {
            let gap = (at - self.pos).with_y(0.);
            let along = gap.dot(dir);
            along > 0.5 && along < back + 0.4 && (gap - dir * along).length() < 0.55
        })
    }

    /// `driven` is set while the player is steering or the bot is under
    /// way: the view then stays behind the bot, whoever is talking.
    pub(super) fn chase_view(&mut self, feed: &Feed, driven: bool, dt: f32) -> Transform {
        // Turn to a speaker only once the bot has stood a moment, and only
        // for one look: a long caption does not keep the view sideways.
        let c = &mut self.cam;
        c.idle = if driven { 0. } else if c.live { c.idle + dt } else { 1. };
        let lifting = self.assisting();
        let speaker = self.speaker(feed);
        let c = &mut self.cam;
        match speaker {
            Some(at) if c.heard.is_some_and(|was| was.distance(at) < 3.) => c.looked += dt,
            Some(at) => (c.heard, c.looked) = (Some(at), 0.),
            None => c.heard = None,
        }
        // Looking around takes priority, even with the mouse held still.
        if c.looking {
            c.looked = LOOK;
        }
        // Leave the view there briefly between successive bags. Steering
        // and looking around always give the driver the view back.
        if driven || c.looking {
            c.linger = 0.;
        } else if lifting {
            c.linger = 0.45;
        } else {
            c.linger = (c.linger - dt).max(0.);
        }
        let crane = c.linger > 0.;
        c.crane += (f32::from(crane) - c.crane).clamp(-dt * 1.8, dt * 1.8);
        let speaker = speaker.filter(|_| !crane && c.idle > 0.7 && c.looked < LOOK && c.look.length() < 0.02);
        let ease = |rate: f32| 1. - (-rate * dt).exp();
        let mut want_yaw = self.yaw;
        // Allow more road in the frame at speed, without changing seats
        // when crossing a building footprint or braking at the door.
        let mut want_back = BACK + 0.85 * (self.speed.abs() / 9.).min(1.);
        if let Some(at) = speaker {
            let to = (at - self.pos).with_y(0.);
            // Off to one side, so the bot does not hide who it is facing.
            let side = if wrap((-to.x).atan2(-to.z) - self.cam.yaw) < 0. { 0.32 } else { -0.32 };
            want_yaw = (-to.x).atan2(-to.z) + side;
            want_back = (to.length() * 0.45 + 2.6).clamp(BACK, 7.5);
        }
        let c = &mut self.cam;
        if !c.live {
            // Taking the wheel always opens straight behind, on the pad.
            c.yaw = self.yaw;
        }
        let goal = f32::from(speaker.is_some());
        c.glance += (goal - c.glance).clamp(-dt * 2.2, dt * 2.2);
        c.yaw += wrap(want_yaw - c.yaw) * ease(if speaker.is_some() { 3. } else { 4.5 });
        let yaw = c.yaw + c.look.x;
        let behind = Quat::from_rotation_y(yaw) * Vec3::Z;
        let over = if self.someone_behind(behind, want_back) { 0.9 } else { 0. };
        let c = &mut self.cam;
        // Keep the last face as an aim point through the return swing.
        // Dropping it on the first steering frame snaps the optical axis.
        if speaker.is_some() || c.glance == 0. {
            c.speaker = speaker;
        }
        if !c.live {
            c.back = BACK;
        }
        c.back += ((want_back - c.back) * ease(4.)).clamp(-dt * 3., dt * 3.);
        c.lift += (over - c.lift) * ease(if over > c.lift { 6. } else { 3. });
        c.live = true;
        self.chase_pose(feed, self.cam.back, self.cam.lift)
    }

    /// The eye `back` metres behind the bot, on the bearing already chosen.
    fn chase_pose(&self, feed: &Feed, back: f32, lift: f32) -> Transform {
        let c = &self.cam;
        let behind = Quat::from_rotation_y(c.yaw + c.look.x) * Vec3::Z;
        let glance = c.glance * c.glance * (3. - 2. * c.glance);
        let rise = UP + lift + c.look.y * 2.2 + (back - BACK) * 0.55;
        let crane = c.crane * c.crane * (3. - 2. * c.crane);
        // From directly astern the mast hides the grip and the salt
        // disappears behind the previous bag before it leaves the pad.
        let side = Vec3::Y.cross(behind);
        let eye = self.pos + behind * (back - 0.65 * crane)
            + side * (2.15 * crane) + Vec3::Y * (rise + 0.48 * crane);
        let eye = eye.with_y(eye.y.max(ground(feed, eye).y + 0.5));
        let mut look = self.pos - behind * 1.7 + Vec3::Y * 0.5;
        look = look.lerp(self.pos - behind * 0.65 + Vec3::Y * 1.05, crane);
        if let Some(at) = c.speaker {
            let both = (self.pos + Vec3::Y * 0.6).lerp(at + Vec3::Y * 1.25, 0.6);
            look = look.lerp(both, glance);
        }
        Transform::from_translation(eye).looking_at(look, Vec3::Y)
    }
}

mod sight;
pub use sight::sight;

#[test]
#[ignore = "full island"]
fn first_view() {
    // Day 4, 12:32 on seed 42: a van stood beside the bay and filled the
    // old view from the bot's own lens.
    let mut callers = 0;
    for minute in [5072, 3580, 5060] {
        let feed = Feed::from_sim(42, sim_core::Sim::new(42, sim_core::EVERYONE), minute);
        let mut r = Rover::default();
        r.start(&feed);
        r.chase_reset();
        let parked = knock::cars(&feed);
        assert!(knock::off_cars(&parked, r.pos, 1.6) && knock::off_cars(&parked, r.depot_pad, 1.6));
        let seen = |camera: Transform, p: Vec3| {
            let local = camera.rotation.inverse() * (p - camera.translation);
            local.z < -0.5 && local.x.abs() < -local.z * 0.9 && local.y.abs() < -local.z * 0.55
        };
        // Taking the wheel opens from behind, with the bot and its bag both in view.
        let first = r.frame(&feed, &ButtonInput::default(), 0.016);
        let ahead = Quat::from_rotation_y(r.yaw) * Vec3::NEG_Z;
        assert!((first.translation - r.pos).dot(ahead) < -1.);
        assert!(seen(first, r.pos + Vec3::Y * 0.5) && seen(first, r.pad_bag(&feed)));
        // Someone calls out: the view comes round to them without losing the bot.
        // (Whether anyone is on the quay to call is the island's business.)
        if let Some((who, _)) = r.caption(&feed) {
            callers += 1;
            let caller = crate::location(&feed, who) + Vec3::Y * 1.2;
            let mut camera = first;
            for _ in 0..120 {
                camera = r.frame(&feed, &ButtonInput::default(), 0.016);
            }
            assert!(seen(camera, caller), "caller {:?} from {:?}", caller - r.pos, camera.translation - r.pos);
            assert!(seen(camera, r.pos + Vec3::Y * 0.5));
            assert!(r.whereabouts(&feed, who).contains(" m "));
        }
        // Reverse off the pad, brake, look sideways while parked, then
        // steer out again. No furniture can shorten the boom mid-turn.
        let start = r.pos;
        let mut furthest = 0_f32;
        for (key, frames) in [
            (Some(KeyCode::KeyS), 60),
            (Some(KeyCode::Space), 36),
            (None, 60),
            (Some(KeyCode::KeyW), 90),
        ] {
            let mut input = ButtonInput::default();
            if let Some(key) = key {
                input.press(key);
            }
            for frame in 0..frames {
                if key.is_none() {
                    r.point(None, false, false, true, if frame < 20 { Vec2::X * 12. } else { Vec2::ZERO });
                }
                let before = r.cam.back;
                let camera = r.frame(&feed, &input, 1. / 60.);
                furthest = furthest.max(start.distance(r.pos));
                assert!((r.cam.back - before).abs() < 0.051);
                assert!(seen(camera, r.pos + Vec3::Y * 0.6));
            }
            if key.is_none() {
                assert!(r.cam.look.x.abs() > 1.3 && r.cam.speaker.is_none());
            }
        }
        assert!(furthest > 0.2, "bot never moved off the pad");
        assert!(wrap(r.cam.yaw - r.yaw).abs() < 0.1 && r.cam.look.length() < 0.01);
        // The bot's own lens is one key away, and so is the way back.
        let mut keys = ButtonInput::default();
        keys.press(KeyCode::KeyV);
        let lens = r.frame(&feed, &keys, 0.016);
        assert!(r.cockpit && lens.translation.distance(r.pos) < 1.2);
    }
    assert!(callers > 0, "nobody called out at any of the three moments");
}

#[test]
fn see_the_grip_and_the_bot_take_the_weight() {
    let feed = Feed::from_sim(42, sim_core::Sim::new(42, sim_core::VILLAGE), 740);
    let mut r = Rover::default();
    r.start(&feed);
    let idle = ButtonInput::default();
    let first = r.frame(&feed, &idle, 1. / 60.);
    let mut press = ButtonInput::default();
    press.press(KeyCode::KeyE);
    r.frame(&feed, &press, 1. / 60.);
    let mut dip = 0_f32;
    let mut saw = false;
    for tick in 0..300 {
        let eye = r.frame(&feed, &idle, 1. / 60.);
        let Some(lift) = &r.lift else { break };
        let bag = lift.motion.cargo(&r, r.pad_bag(&feed));
        let project = |at| {
            let p: Vec3 = eye.rotation.inverse() * (at - eye.translation);
            assert!(p.z < -0.5 && p.y.abs() < -p.z * 0.60 && p.x.abs() < -p.z * 0.95);
            p.xy() / -p.z
        };
        let load = project(bag);
        let tray = project(r.tray());
        if matches!(lift.motion, Hoist::Clamp(_)) {
            assert!(load.distance(tray) > 0.19);
            assert!((project(r.claw()).x - project(r.to_world(hand::SHOULDER)).x).abs() > 0.14);
            if !saw {
                println!("contact at frame {tick}, projected bag {load}, tray {tray}");
            }
            saw = true;
        }
        dip = dip.min(r.sprung().x);
    }
    println!("peak dip {dip} rad");
    assert!(saw && (-0.11..-0.04).contains(&dip) && !r.assisting());
    let mut after = first;
    for _ in 0..120 {
        after = r.frame(&feed, &idle, 1. / 60.);
    }
    // A caller or a passer-by can still turn or raise the chase view.
    // Only the sideways displacement from the crane should be gone.
    assert_eq!(r.cam.crane, 0.);
    let behind = Quat::from_rotation_y(r.cam.yaw) * Vec3::Z;
    assert!((after.translation - r.pos - behind * r.cam.back).xz().length() < 0.01);
}
