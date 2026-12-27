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
        if self.carrying() { 1. } else { 0.80 }
    }

    pub(super) fn obstructed(&self, p: Vec3) -> bool {
        above(p) && p.y < self.deck()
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
        let (spring, damping) = if self.carrying() { (60., 7.) } else { (260., 30.) };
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

/// Fold the lower link vertically outside the hull on low reaches.
pub(in crate::rover) fn elbow(grip: Vec3) -> Vec3 {
    let raised = SHOULDER.lerp(grip, 0.5) + Vec3::Y * 0.46;
    let outside = grip.with_y(raised.y.max(0.98));
    raised.lerp(outside, ((0.94 - grip.y) / 0.26).clamp(0., 1.))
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
                let joint = elbow(hand.tip);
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
