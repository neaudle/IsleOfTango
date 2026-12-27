//! E drives the wrist. Advance on arrival, so starting far away, reaching
//! over a tall pile and lifting off the road all take different times.
use super::*;

#[derive(Default, Debug, Clone, Copy, PartialEq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub(in crate::rover) enum Hoist {
    #[default]
    Rise,
    Reach,
    Lower,
    Clamp(f32),
    Raise,
    Swing,
    Set,
    Open(f32),
}

impl Rover {
    /// Keep the cargo where the jaws opened until the island reports
    /// a change of stock. Recovery of our own spilled bag is purely local.
    pub(in crate::rover) fn set_down(&mut self, feed: &Feed, unload: bool, at: Vec3) {
        if self.spill.is_none() {
            if unload {
                self.hand.sent = Some((at, 1.5));
                self.hand.loose_rotation = Quat::from_rotation_y(self.yaw);
            } else {
                self.hand.wait = 4.;
            }
        }
        self.finish(feed, unload);
    }

    /// The bumper can be in range with the claw still short, especially
    /// when backing up. Leave a way to reposition before taking the load.
    pub(in crate::rover) fn reach_issue(&self, cargo: Vec3) -> Option<&'static str> {
        let wrist = self.to_local(cargo + Vec3::Y * HANG);
        if wrist.distance(SHOULDER) > REACH {
            Some("Turn the nose toward the load or pull closer")
        } else if self.hand.obstructed(wrist) {
            Some("No room for the claw · back away a little")
        } else {
            None
        }
    }

    pub(in crate::rover) fn claw_can_reach(&mut self, cargo: Vec3) -> bool {
        self.hand.note = self.reach_issue(cargo).map(|text| (text, 2.5));
        self.hand.note.is_none()
    }
}

impl Hoist {
    pub(in crate::rover) fn cargo(self, r: &Rover, from: Vec3) -> Vec3 {
        if matches!(self, Self::Raise | Self::Swing | Self::Set | Self::Open(_)) {
            r.claw() - Vec3::Y * HANG
        } else {
            from
        }
    }

    pub(in crate::rover) fn turn(self, r: &Rover, from: Vec3) -> f32 {
        match self {
            Self::Raise => ((r.claw().y - HANG - from.y) / 0.55).clamp(0., 1.),
            Self::Swing | Self::Set | Self::Open(_) => 1.,
            _ => 0.,
        }
    }

    pub(in crate::rover) fn step(&mut self, r: &mut Rover, from: Vec3, to: Vec3, kg: f32, dt: f32) -> bool {
        use Hoist::*;
        let start = r.to_local(from + Vec3::Y * HANG);
        let end = r.to_local(to + Vec3::Y * HANG);
        let high = start.y.max(end.y).max(1.) + 0.24;
        // At full extension the wrist has to draw inward as it rises.
        // Stay inside the shoulder sphere even on the way over a tall stack.
        let above = |point: Vec3| {
            let y = high.max(point.y);
            let span = (REACH * REACH - (y - SHOULDER.y).powi(2)).max(0.).sqrt();
            SHOULDER + (point - SHOULDER).with_y(0.).clamp_length_max(span)
                + Vec3::Y * (y - SHOULDER.y)
        };
        let h = &mut r.hand;
        h.hoisted = if matches!(self, Raise | Swing | Set) { kg } else { 0. };
        h.swing = Vec3::ZERO;
        h.last = None;
        h.trim_motion = None;
        h.shut = matches!(self, Clamp(_) | Raise | Swing | Set);
        let (goal, rate, next): (_, f32, _) = match *self {
            Rise => (above(h.tip), 4.5, Reach),
            Reach => (above(start), 5., Lower),
            Lower => (start, 3.5, Clamp(0.)),
            Clamp(t) if t < 0.11 => (start, 3.5, Clamp(t + dt)),
            Clamp(_) => (start, 3.5, Raise),
            Raise => (above(start), 2.1, Swing),
            Swing => (above(end), 3.5, Set),
            Set => (end, 2., Open(0.)),
            Open(t) if t < 0.10 => (end, 2., Open(t + dt)),
            Open(_) => {
                h.aim = REST;
                return true;
            }
        };
        // Ease off as the gripper reaches the cargo or its support.
        let goal = SHOULDER + (goal - SHOULDER).clamp_length_max(REACH);
        let delta = goal - h.tip;
        // The motor has a fixed pull. Take up the weight from rest,
        // braking early enough to stop at the next bend or support.
        let inertia = ARM / (ARM + h.hoisted);
        let acceleration = 42. * inertia;
        let direction = delta.normalize_or_zero();
        let speed = (h.vel.dot(direction).max(0.) + acceleration * dt)
            .min(rate * (3. * inertia).sqrt().min(1.35))
            .min((2. * acceleration * delta.length()).sqrt().max(0.25));
        let stride = speed * dt;
        if delta.length() <= stride {
            h.vel = Vec3::ZERO;
            h.tip = goal;
            *self = next;
        } else {
            h.vel = direction * speed;
            h.tip += direction * stride;
        }
        h.aim = h.tip;
        h.ext = h.tip.distance(SHOULDER).clamp(SHORT, REACH);
        false
    }
}

#[cfg(test)]
impl Rover {
    pub(in crate::rover) fn complete_lift(&mut self, feed: &Feed) {
        assert!(self.assisting(), "lift refused: {:?}", self.hand.note);
        for _ in 0..300 {
            self.frame(feed, &ButtonInput::default(), 1. / 60.);
            if !self.assisting() {
                return;
            }
        }
        panic!("lift did not finish at {:?}", self.claw());
    }
}

#[test]
fn claw_makes_contact_before_the_load_moves() {
    for fps in [20, 60, 144] {
        let mut r = Rover::default();
        assert!(!r.claw_can_reach(r.to_world(Vec3::new(0., 0.16, 0.))));
        assert!(!r.claw_can_reach(r.to_world(Vec3::new(0., 0.16, 2.1))));
        let road = r.to_world(Vec3::new(0.7, 0.16, -2.));
        assert!(r.claw_can_reach(road));
        let top = r.tray() + Vec3::Y * 0.75;
        for (from, to) in [(road, top), (top, road)] {
            let mut lift = Hoist::default();
            let mut contact = false;
            let mut over = false;
            let mut last = from;
            for tick in 1..=5 * fps {
                let done = lift.step(&mut r, from, to, knock::LOAD, 1. / fps as f32);
                let at = lift.cargo(&r, from);
                assert!(r.hand.tip.distance(SHOULDER) <= REACH + 0.001);
                assert!(last.distance(at) <= 3.51 / fps as f32);
                if !contact {
                    assert!(at.distance(from) < 0.001);
                    contact = r.hand.shut && (r.claw() - Vec3::Y * HANG).distance(from) < 0.001;
                }
                if matches!(lift, Hoist::Swing) {
                    assert!(r.hand.shut && at.y > top.y + 0.15);
                    over = true;
                }
                last = at;
                if done {
                    println!("{fps} fps: {:?} to {:?} in {:.2}s", from, to, tick as f32 / fps as f32);
                    assert!(contact && over && !r.hand.shut && at.distance(to) < 0.001);
                    break;
                }
                assert!(tick < 5 * fps, "stuck at {lift:?}");
            }
        }
    }
}

#[test]
fn same_pickup_different_weight() {
    for fps in [20, 60, 144] {
        let time = |kg| {
            let mut r = Rover::default();
            let from = r.to_world(Vec3::new(1.45, 0.16, -0.45));
            let to = r.tray();
            let mut lift = Hoist::default();
            let mut contact = 0;
            for tick in 1..=5 * fps {
                let done = lift.step(&mut r, from, to, kg, 1. / fps as f32);
                if contact == 0 && r.hand.shut {
                    contact = tick;
                }
                if done {
                    return (contact, tick);
                }
            }
            panic!("stalled with {kg} kg");
        };
        let light = time(1.);
        let heavy = time(knock::LOAD);
        assert_eq!(light.0, heavy.0);
        assert!(heavy.1 - light.1 > fps / 5, "{light:?} {heavy:?}");
    }
}
