//! In the sprung body's frame. Keep room for the open jaws on either
//! side of the wrist, and for the bottom of a suspended bag over the lid.
use super::*;

const SIDE: f32 = 0.74;
const END: f32 = 0.66;

fn above(p: Vec3) -> bool {
    p.x.abs() < SIDE && p.z.abs() < END
}

impl Hand {
    fn deck(&self) -> f32 {
        if let Some(Hold::Find { half, .. }) = self.hold {
            return 0.72 + half + HANG;
        }
        if self.carrying() || self.stack > 0. { 1. + self.stack } else { 0.80 }
    }

    pub(super) fn obstructed(&self, p: Vec3) -> bool {
        above(p) && p.y < self.deck()
    }

    /// The body can roll into a planted wrist, or the stack grow
    /// underneath it. Slide out through the nearest face.
    pub(super) fn keep_outside(&mut self) {
        if !self.obstructed(self.tip) {
            return;
        }
        let side = SIDE - self.tip.x.abs();
        let end = END - self.tip.z.abs();
        if self.deck() - self.tip.y <= side.min(end) {
            self.tip.y = self.deck();
        } else if side < end {
            self.tip.x = SIDE.copysign(self.tip.x);
        } else {
            self.tip.z = END.copysign(self.tip.z);
        }
        self.vel = Vec3::ZERO;
    }

    /// Trim from the present wrist, not the far end of a pointer ray.
    /// Ease into a long stroke so a tap moves just a few millimetres.
    pub(super) fn trim(&mut self, direction: f32, dt: f32) {
        if self.trim_motion.is_none() {
            self.aim = self.tip;
        }
        self.trim_motion = Some(Vec2::ZERO);
        if self.stroke * direction < 0. {
            self.stroke = 0.;
        }
        self.stroke += direction * dt;
        let rate = 0.22 + 0.86 * ((self.stroke.abs() - 0.12) * 3.).clamp(0., 1.);
        let span = (REACH * REACH - (self.aim - SHOULDER).xz().length_squared()).max(0.).sqrt();
        self.aim.y = (self.aim.y + direction * rate * dt).clamp(SHOULDER.y - span, SHOULDER.y + span);
        if above(self.aim) {
            self.aim.y = self.aim.y.max(self.deck());
        }
        self.ext = self.ext.max(self.aim.distance(SHOULDER)).min(REACH);
    }

    /// When crossing the deck, lift before swinging across, then lower
    /// once clear. Check each spring step too, including loaded overshoot.
    pub(super) fn swing_to_aim(&mut self, dt: f32) {
        self.keep_outside();
        let (spring, damping) = if self.weighted() { (60., 7.) } else { (260., 30.) };
        let deck = self.deck();
        let steps = (dt * 120.).ceil().max(1.) as usize;
        let h = dt / steps as f32;
        for _ in 0..steps {
            let mut target = self.aim;
            let old = self.tip;
            let delta = target - old;
            // Intersect the horizontal path with both slabs of the box.
            let mut enter = 0.0_f32;
            let mut exit = 1.0_f32;
            for (start, change, bound) in [(old.x, delta.x, SIDE), (old.z, delta.z, END)] {
                if change.abs() < 1e-6 {
                    if start.abs() >= bound { exit = -1.; }
                } else {
                    let a = (-bound - start) / change;
                    let b = (bound - start) / change;
                    enter = enter.max(a.min(b));
                    exit = exit.min(a.max(b));
                }
            }
            if enter < exit {
                target.y = target.y.max(if above(target) && old.y >= deck { deck } else { deck + 0.08 });
                if old.y < deck {
                    target = old.with_y(target.y);
                }
            }
            self.vel += ((target - old) * spring - self.vel * damping) * h;
            let mut next = SHOULDER + (old + self.vel * h - SHOULDER).clamp_length_max(REACH);
            if self.obstructed(next) {
                if old.y >= deck || above(old) {
                    next.y = deck;
                    self.vel.y = self.vel.y.max(0.);
                } else if old.x.abs() >= SIDE {
                    next.x = SIDE.copysign(old.x);
                    self.vel.x = 0.;
                } else {
                    next.z = END.copysign(old.z);
                    self.vel.z = 0.;
                }
            }
            self.tip = next;
        }
    }
}

/// A telescoping pedestal lifts the boom over the bags. Keep the
/// downstroke vertical at low reaches, including along the back and
/// sides of the tray. Both ends of the boom must clear the same load.
pub(in crate::rover) fn joints(grip: Vec3, load_top: f32) -> (Vec3, Vec3) {
    let head = grip.y + 0.27;
    let clearance = (load_top + 0.12).max(0.87);
    let pivot = SHOULDER.with_y(clearance.max(head - 0.42));
    let elbow = grip.with_y(head.max(pivot.y + 0.12));
    (pivot, elbow)
}

#[test]
fn cross_the_lid_with_a_swinging_bag() {
    for fps in [20., 60., 144.] {
        let mut hand = Hand::default();
        hand.hold = Some(Hold::Cargo);
        hand.tip = Vec3::new(-1.3, 0.39, 0.);
        for aim in [
            Vec3::new(1.3, 0.39, 0.),
            Vec3::new(0., 0.39, -1.35),
            Vec3::new(0., 1.1, 0.18),
            Vec3::new(0., 0.39, 1.2),
        ] {
            hand.aim = aim;
            for _ in 0..(fps * 2.) as usize {
                hand.swing_to_aim(1. / fps);
                assert!(!hand.obstructed(hand.tip));
                let (_, joint) = joints(hand.tip, 0.96);
                for k in 0..10 {
                    let link = hand.tip.lerp(joint, k as f32 / 10.);
                    assert!(link.y >= 0.67 || link.x.abs() >= 0.39 || link.z.abs() >= 0.54);
                }
            }
            assert!(hand.tip.distance(aim) < 0.04, "{:?} wanted {aim:?}", hand.tip);
        }
    }
}

#[test]
fn a_tap_trims_a_hold_lifts() {
    let mut hand = Hand::default();
    let start = hand.tip;
    for tick in 0..60 {
        hand.trim(1., 1. / 60.);
        hand.swing_to_aim(1. / 60.);
        if tick == 0 {
            assert!((0.002..0.006).contains(&(hand.aim.y - start.y)));
        }
    }
    assert!(hand.tip.y > start.y + 0.6);
    assert_eq!(hand.tip.xz(), start.xz());
}

#[test]
#[ignore = "full island"]
fn pick_and_replace_the_top_bag_by_pointer() {
    let (feed, mut r) = super::super::pile::piled(sim_core::PILE);
    let mut keys = ButtonInput::default();
    keys.press(KeyCode::KeyR);
    for _ in 0..60 {
        r.frame(&feed, &keys, 1. / 60.);
    }
    keys.reset_all();
    let top = r.stack_top(&feed);
    let aim = |r: &mut Rover, target, close, open| {
        r.point_at(target, close, open);
        r.frame(&feed, &keys, 1. / 60.);
        assert!(!r.hand.obstructed(r.hand.tip), "tip {:?}, target {target:?}", r.hand.tip);
    };
    for _ in 0..60 {
        aim(&mut r, top, false, false);
    }
    assert!(r.claw().distance(top + Vec3::Y * HANG) < 0.06, "{:?} vs {top:?}", r.claw());
    aim(&mut r, top, true, false);
    assert!(r.hand.carrying());
    assert!(r.cargo_shown().unwrap().distance(top) < 0.06);
    let side = r.to_world(Vec3::new(1.4, 0.45, -0.6));
    for _ in 0..100 {
        aim(&mut r, side, false, false);
    }
    assert!(r.hand.tip.x > 1.);
    assert!(r.hand.tip.y < 0.8);
    let support = r.stack_top(&feed);
    for _ in 0..120 {
        aim(&mut r, support, false, false);
    }
    assert_eq!(r.drop_spot(&feed), Some("put it back on top"));
    aim(&mut r, support, false, true);
    for _ in 0..30 {
        r.frame(&feed, &keys, 1. / 60.);
    }
    assert!(r.hand.idle() && r.spill.is_none());
    assert!(r.stack_top(&feed).distance(top) < 0.06);

    // Miss the support with the centre but catch the rim with the belly.
    // The same bag should be within reach on the road afterwards.
    aim(&mut r, top, true, false);
    assert!(r.hand.carrying());
    let off = r.to_local(top) + Vec3::new(0.34, HANG, 0.);
    for _ in 0..90 {
        r.hand.aim = off;
        r.frame(&feed, &keys, 1. / 60.);
    }
    assert_eq!(r.drop_spot(&feed), None);
    r.point(None, false, true, false, Vec2::ZERO);
    for _ in 0..180 {
        r.frame(&feed, &keys, 1. / 60.);
    }
    let (bag, source) = r.cargo_free(&feed).expect("bag came to rest");
    assert_eq!(source, Source::Ground);
    assert!(r.to_local(bag).x > 0.6, "{bag:?}");
    for _ in 0..90 {
        aim(&mut r, bag, false, false);
    }
    aim(&mut r, bag, true, false);
    assert!(r.hand.carrying(), "bag {:?}, claw {:?}, aim {:?}", r.to_local(bag), r.hand.tip, r.hand.aim);
}

#[test]
fn boom_clears_every_layer_on_a_low_reach_behind_the_bot() {
    for bags in 0..=sim_core::PILE {
        let top = 0.96 + 0.25 * bags as f32;
        for side in [-1., 0., 1.] {
            let wrist = Vec3::new(side, 0.34, 1.1);
            let (pivot, elbow) = joints(wrist, top);
            assert_eq!(pivot.xz(), SHOULDER.xz());
            assert!(pivot.y.min(elbow.y) > top + 0.08);
            assert_eq!(elbow.xz(), wrist.xz());
        }
    }
}
