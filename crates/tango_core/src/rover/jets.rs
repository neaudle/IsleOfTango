// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A pulsejet: a pipe with a fire in it. It pushes on the rover itself and not
//! through the tyres, so it does not care what they stand on, or whether they
//! stand on anything. It pushes from where it is bolted on (`parts`). A pair along
//! the flanks goes straight, and one by itself goes round. One on the tail presses
//! the wheels down as it pushes, and swings with the steering.
//!
//! All there is to know about them is how hot they are, and the pipes show it.
//! The steering linkage meters fuel to each side. Either end dipping under douses just that pipe.
//! They heat for as long as they burn. Too hot, they go out, and will not
//! light again until they have cooled. Air going by cools them, wet ground a
//! little more, and water all at once, but they do not burn under it.
//!
//! What comes out of the back is a gale a few metres long (`Rover::blast`),
//! and `Game::blow_about` has what that does to whatever is in it.

use super::parts::{BOLTS, PYLONS, Slot};
use crate::world::World;
use super::{Controls, Rover};
use crate::cargo::ItemKind;
use crate::game::Game;
use crate::hearing::hidden;
use crate::people::balance;
use glam::{Quat, Vec2, Vec3, Vec3Swizzles};

/// What each pushes with, N, and from its middle to its mouth, m.
const PUSHES: f32 = 92.5;
const MOUTH: f32 = 0.4;
/// Seconds from cold to too hot.
const HEATS: f32 = 4.0;
/// How fast they lose it standing in the dry, for each m/s of air, on soaked
/// ground and under water, a second.
const COOLS: f32 = 0.06;
const AIRED: f32 = 0.006;
const DAMP: f32 = 0.04;
const QUENCHED: f32 = 1.2;
/// Cool enough to light again, once they have gone out.
const RELIGHTS: f32 = 0.35;
/// Past this they cough, and that is the warning.
const COUGHS: f32 = 0.8;
/// Full on and out again, a second.
const CATCHES: f32 = 7.0;
const DIES: f32 = 12.0;
/// How much of the inside pipe the wheel closes, and how far round it swings
/// one on the tail, radians.
const STEERS: f32 = 0.16;
const SWINGS: f32 = 0.3;

/// How far behind the mouths there is anything to feel, m, how wide that is
/// there and at the end, and how fast it comes out, m/s.
const REACH: f32 = 5.0;
const NARROW: f32 = 0.22;
const SPREADS: f32 = 0.3;
const BLOWS: f32 = 26.0;
/// Half the density of air, and a bit for the flat side of things.
const DRAG: f32 = 0.75;
/// Nothing is thrown harder than this, m/s².
const HURLS: f32 = 45.0;
/// Air slower than this only ruffles somebody, m/s, and what a faster one
/// leaves them with.
const RUFFLES: f32 = 8.0;
const BOWLS: f32 = 0.085;

#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Jet {
    pub heat: f32,
    pub fire: f32,
    pub choked: bool,
}

pub(super) fn cold<const N: usize>(engines: &[Jet; N]) -> bool {
    *engines == [Jet::default(); N]
}

impl Jet {
    fn burn(&mut self, asked: f32, under: bool, spray: f32, cooling: f32, dt: f32) {
        let asked = if self.choked { 0. } else { asked };
        self.fire = if under {
            0.0
        } else if asked > self.fire {
            (self.fire + CATCHES * dt).min(asked)
        } else {
            (self.fire - DIES * dt).max(asked)
        };
        let loses = cooling + if under { QUENCHED } else { 0.0 };
        self.heat = (self.heat + (self.fire * (1.0 - spray) / HEATS - loses * (1.0 - self.fire)) * dt).clamp(0.0, 1.0);
        self.choked = if self.choked { self.heat > RELIGHTS } else { self.heat >= 1.0 };
    }

    /// How much of what they can do they are doing, 0..1. They miss a beat now
    /// and then once they are nearly too hot.
    pub fn roars(&self) -> f32 {
        let beat = ((self.heat * 90.0).sin() * 0.5 + 0.5) * ((self.heat - COUGHS) / (1.0 - COUGHS)).clamp(0.0, 1.0);
        self.fire * (1.0 - 0.55 * beat)
    }

}

impl Rover {
    fn fires(&self) -> impl Iterator<Item = &Jet> {
        self.engines.iter().chain(&self.high_engines)
    }

    pub fn jet(&self, slot: Slot) -> Jet {
        if let Some(i) = PYLONS.iter().position(|&s| s == slot) {
            return self.high_engines[i];
        }
        BOLTS.iter().position(|&s| s == slot).map_or(Jet::default(), |i| self.engines[i])
    }

    pub fn heat(&self) -> f32 {
        self.fires().map(|j| j.heat).fold(0.0, f32::max)
    }

    pub fn alight(&self) -> f32 {
        self.fires().map(|j| j.fire).fold(0.0, f32::max)
    }

    pub fn choked(&self) -> bool {
        self.fires().any(|j| j.choked)
    }

    pub fn roars(&self) -> f32 {
        self.fires().map(Jet::roars).fold(0.0, f32::max)
    }

    /// How far round the one on the tail is swung, radians, as `Quat::from_rotation_y` has it.
    pub fn swung(&self) -> f32 {
        (self.steer / self.full_lock(self.steer)).clamp(-1.0, 1.0) * SWINGS
    }

    /// Centre and thrust direction in the rover frame.
    fn pipe(&self, slot: Slot) -> (Vec3, Vec3) {
        let (at, lies) = self.spec.place(slot, ItemKind::PulseJet);
        let way = lies * Vec3::NEG_Z;
        (at, if slot == Slot::Tail { Quat::from_rotation_y(self.swung()) * way } else { way })
    }

    /// Positive closes the right valve. On the brake the driver asks for
    /// a yaw rate instead of a small trim. Centring the stick feeds the
    /// inside jet to arrest the spin, only as far as its thrust allows.
    fn split(&self, input: &Controls) -> f32 {
        if input.handbrake && self.spec.twin_jets() {
            let yaw = -self.ang.dot(self.up());
            ((3.6 * input.steer.clamp(-1., 1.) - yaw) * 0.85).clamp(-1., 1.)
        } else {
            STEERS * self.swung() / SWINGS
        }
    }

    pub(super) fn burn(&mut self, world: &World, input: &Controls, wet: f32, dt: f32) {
        let light = input.jets && (!self.paired_wings() || input.throttle > 0.1);
        let split = if light { self.split(input) } else { 0. };
        let cooling = COOLS + AIRED * self.vel.length() + DAMP * wet;
        let low = BOLTS.into_iter().zip(self.spec.bolted.map(|k| k == Some(ItemKind::PulseJet)));
        let high = PYLONS.into_iter().zip(self.spec.pylons);
        // Work on copies so each shove can borrow the whole rover.
        let (mut engines, mut raised) = (self.engines, self.high_engines);
        for ((slot, fitted), jet) in low.chain(high).zip(engines.iter_mut().chain(&mut raised)) {
            if !fitted {
                *jet = Jet::default();
                continue;
            }
            let (at, way) = self.pipe(slot);
            let centre = self.pos + self.rot * at;
            let axis = self.rot * way;
            let under = [-MOUTH, MOUTH].into_iter().any(|end| {
                let p = centre + axis * end;
                world.ground(p.x, p.z).water.is_some_and(|level| p.y < level)
            });
            // The wake sprays a low pipe even under power. Lose that cooling
            // as soon as the hull lifts clear of the water.
            let spray = if !slot.on_extension() && !under && (light || jet.fire > 0.) {
                let p = self.pos;
                world.ground(p.x, p.z).water.map_or(0., |water| {
                    let wet = ((water + 0.18 - p.y) / 0.06).clamp(0., 1.);
                    let speed = (self.vel - world.current(p.x, p.z)).xz().length();
                    0.82 * wet * (speed / 4.).min(1.)
                })
            } else { 0. };
            let opening = if slot == Slot::Tail { 1. } else { 1. - (split * at.x.signum()).max(0.) };
            jet.burn(if light { opening } else { 0. }, under, spray, cooling, dt);
            let push = PUSHES * jet.roars();
            if push > 0.0 {
                self.shove(centre, axis * push);
            }
        }
        (self.engines, self.high_engines) = (engines, raised);
    }

    /// Exhaust position, direction and strength, including unlit pipes.
    pub fn exhausts(&self) -> impl Iterator<Item = (Vec3, Vec3, f32)> {
        self.spec.bolts().filter(|(_, kind)| *kind == ItemKind::PulseJet).map(|(slot, _)| {
            let (at, way) = self.pipe(slot);
            (self.pos + self.rot * (at - way * MOUTH), self.rot * -way, self.jet(slot).roars())
        })
    }

    pub fn mouths(&self) -> impl Iterator<Item = (Vec3, Vec3)> {
        self.exhausts().map(|(at, way, _)| (at, way))
    }

    /// How fast the air goes at `p` for what comes out of the pipes, m/s.
    pub fn blast(&self, p: Vec3) -> Vec3 {
        if self.alight() == 0.0 {
            return Vec3::ZERO;
        }
        let from = |(mouth, way, strength): (Vec3, Vec3, f32)| {
            let along = (p - mouth).dot(way);
            if !(0.0..REACH).contains(&along) {
                return Vec3::ZERO;
            }
            let aside = (p - mouth - way * along).length() / (NARROW + SPREADS * along);
            way * (BLOWS * strength * (1.0 - along / REACH) * (1.0 - aside * aside).max(0.0))
        };
        // They run into one another, so there is nowhere to stand between them.
        self.exhausts().map(from).sum::<Vec3>().clamp_length_max(BLOWS)
    }
}

impl Game {
    /// Before the rover moves: loose things and people behind lit pipes.
    pub(crate) fn blow_about(&mut self) {
        if self.rover.alight() == 0.0 {
            return;
        }
        let near = REACH + 2.0;
        let from = self.rover.pos;
        for i in 0..self.items.len() {
            let it = &self.items[i];
            if it.carried || it.pos.distance_squared(from) > near * near || self.aboard(i) {
                continue;
            }
            let blows = self.rover.blast(it.pos);
            if blows.length() < 2.0 || hidden(&self.world, it.pos + Vec3::Y * 0.05, from) {
                continue;
            }
            let it = &mut self.items[i];
            let rel = blows - it.vel;
            // About as much of it as faces the wind, whichever way it lies.
            let h = it.half;
            let area = 4.0 * (h.x * h.y + h.y * h.z + h.z * h.x) / 3.0;
            let push = (rel * rel.length() * DRAG * area).clamp_length_max(it.mass * HURLS);
            let above = it.pos + Vec3::Y * it.half.min_element() * 0.4;
            // What it lies on holds it until there is enough of this.
            if !it.asleep || push.length() > it.mass * 1.5 {
                it.shove(above, push);
            }
        }
        for p in &mut self.people {
            if !p.outdoors() || p.pos.distance_squared(from) > near * near {
                continue;
            }
            // Wherever on them it catches them hardest.
            let felt = [0.15, 0.45, 0.8].map(|high| self.rover.blast(p.pos + Vec3::Y * high * p.build.height));
            let blows = felt.into_iter().fold(Vec3::ZERO, |most, v| if v.length_squared() > most.length_squared() { v } else { most });
            let push: Vec2 = blows.xz() * BOWLS;
            if blows.length() > RUFFLES && !hidden(&self.world, p.pos + Vec3::Y * 0.4, from) {
                balance::blown(p, &self.world, push);
            }
        }
    }
}
