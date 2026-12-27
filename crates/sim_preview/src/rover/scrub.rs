//! What leaves the contact patch when the tread moves relative to the ground.
//! World space, so a turn leaves the thrown grit behind.
use super::*;
use traction::{AXLE, TRACK};

pub(super) const COUNT: usize = 24;

// Flecks in flight are transient, including across a save and reload.
#[derive(Default, serde::Serialize, serde::Deserialize)]
pub(super) struct Scrub {
    #[serde(skip)]
    bits: [Bit; COUNT],
    #[serde(skip)]
    next: usize,
    #[serde(skip)]
    carry: f32,
}

#[derive(Default)]
struct Bit {
    at: Vec3,
    velocity: Vec3,
    floor: f32,
    size: f32,
    kind: usize,
}

impl Scrub {
    pub(super) fn step(&mut self, dt: f32) {
        for b in &mut self.bits {
            if b.size == 0. { continue }
            b.at += b.velocity * dt - Vec3::Y * (4.905 * dt * dt);
            b.velocity.y -= 9.81 * dt;
            if b.at.y <= b.floor {
                b.size = 0.;
            }
        }
    }

    pub(super) fn pose(&self, index: usize) -> Option<(Transform, usize)> {
        let b = &self.bits[index];
        if b.size == 0. { return None }
        let along = b.velocity.try_normalize().unwrap_or(Vec3::Y);
        Some((Transform {
            translation: b.at,
            rotation: Quat::from_rotation_arc(Vec3::Y, along),
            scale: Vec3::new(0.85, 1.25 + b.velocity.length() * 0.2, 0.7) * b.size,
        }, b.kind))
    }

    #[cfg(test)]
    pub(super) fn count(&self) -> usize {
        self.bits.iter().filter(|b| b.size > 0.).count()
    }
}

impl Rover {
    /// Contacts in left/right pairs, front first. Aircraft tyres stand wider.
    pub(crate) fn contacts(&self, feed: &Feed) -> Option<([Vec3; 4], f32)> {
        if !self.exists() || self.flying() { return None }
        let kit = &feed.view.rover_kit;
        let (track, width) = if kit.has(sim_core::Fit::Balloons) {
            (0.5, 0.15)
        } else if kit.has(sim_core::Fit::Knobbly) {
            (TRACK + 0.02, 0.1)
        } else {
            (TRACK, 0.08)
        };
        Some((std::array::from_fn(|i| {
            let x = if i % 2 == 0 { -track } else { track };
            let z = if i < 2 { -AXLE } else { AXLE };
            self.wheel_frame(Vec3::new(x, 0., z)).0
        }), width))
    }

    /// A spinning wheel digs backwards, a locked wheel ploughs forwards.
    /// Sideways drift adds to both. Never throw material for rolling cleanly.
    pub(super) fn scour(&mut self, feed: &Feed, tread: f32, dt: f32) {
        let slip = self.velocity() - self.heading() * tread;
        let strength = (slip.length() - 0.32).clamp(0., 4.);
        if strength == 0. || self.blocked || crate::ramp::steel(feed, self.pos) {
            self.scrub.carry = 0.;
            return;
        }
        self.scrub.carry += strength * 12. * dt;
        if self.scrub.carry < 1. { return }
        let Some((contacts, width)) = self.contacts(feed) else { return };
        let kind = if crate::snow::rover_drag(feed, self.pos) < 1. {
            2
        } else if crate::roadbed::soft(feed, self.pos) {
            1
        } else {
            0
        };
        let right = Quat::from_rotation_y(self.yaw) * Vec3::X;
        let s = &mut self.scrub;
        let emit = (s.carry as usize).min(COUNT);
        s.carry = s.carry.fract();
        for _ in 0..emit {
            let i = s.next;
            s.next = (i + 1) % COUNT;
            let side = if i % 2 == 0 { -1. } else { 1. };
            let out = right * side;
            let patch = contacts[i % 4] + out * width;
            let jitter = ((i * 17) % 23) as f32 / 23.;
            let v = slip * (0.24 + jitter * 0.38)
                + out * (0.5 + jitter)
                + Vec3::Y * (0.65 + strength * (0.19 + 0.32 * jitter));
            s.bits[i] = Bit {
                at: patch + Vec3::Y * 0.035,
                floor: patch.y,
                velocity: v,
                kind,
                size: (0.027 + jitter * 0.035) * [0.72, 1., 1.25][kind],
            };
        }
    }
}
