// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Getting about on two feet: turning, walking, and not walking through
//! things.

use super::way::over_rail;
use super::*;

/// How near a corner of their way they come before making for the next, m.
pub(super) const CORNER: f32 = 0.22;
/// How far ahead they start round something parked in the way, m.
const AHEAD: f32 = 5.0;

impl Resident {
    /// How far down they have to be to get both hands to something `up` there.
    pub(super) fn stoop(&self, up: f32) -> f32 {
        ((0.6 * self.build.height - (up - self.pos.y)) / (0.42 * self.build.height)).clamp(0.0, 1.0)
    }

    /// The walking pace of somebody this size, m/s.
    pub(super) fn pace(&self) -> f32 {
        0.66 * self.build.height * self.hurry
    }

    pub(crate) fn radius(&self) -> f32 {
        0.25 * self.build.bulk
    }

    pub(super) fn turn(&mut self, to: f32, dt: f32) -> f32 {
        let off = wrap(to - self.heading);
        self.heading = wrap(self.heading + off.clamp(-4.5 * dt, 4.5 * dt));
        off
    }

    /// How near they need come to the next turn in their way before taking
    /// it: right up to it, if there is a rail across the corner.
    pub(super) fn corner(&self, world: &World) -> f32 {
        match self.path.get(1) {
            Some(&then) if !over_rail(world, self.at(), then) => CORNER,
            // Clear the end of the rail before turning off the steps.
            Some(_) => 0.04,
            _ => 0.12,
        }
    }

    /// One step towards a point. True once they are standing on it.
    pub(super) fn walk(&mut self, world: &World, to: Vec2, close: f32, dt: f32) -> bool {
        let gap = to - self.at();
        let d = gap.length();
        if d < close {
            self.speed = (self.speed - 6.0 * dt).max(0.0);
            return true;
        }
        let walk = gap.normalize_or_zero() * self.pace();
        for it in self.passing.into_iter().flatten() {
            if let Some(next) = it.avoid(self, world, walk) {
                self.step_toward(world, next, dt);
                return false;
            }
        }
        let to = self.skirt(world, to);
        self.step_toward(world, to, dt);
        false
    }

    pub(super) fn step_toward(&mut self, world: &World, to: Vec2, dt: f32) {
        let gap = to - self.at();
        let d = gap.length();
        if d < 0.03 {
            self.speed = (self.speed - 6.0 * dt).max(0.0);
            return;
        }
        // And past whoever is coming the other way.
        let aside = self.gives.clamp_length_max(0.6 * self.pace()) * (d / 0.8).min(1.0);
        let gap = (gap.normalize_or_zero() * self.pace() + aside).normalize_or(gap) * gap.length();
        let off = self.turn(heading_to(gap), dt);
        // Slow for a sharp turn and for the last step.
        let want = self.pace() * (1.0 - 0.85 * (off.abs() / 1.1).min(1.0)) * (d / 0.6 + 0.2).min(1.0);
        let want = self.behind.map_or(want, |pace| want.min(pace.max(0.3)));
        self.speed += (want - self.speed).clamp(-5.0 * dt, 2.5 * self.hurry * dt);
        let against = self.shift(world, dir(self.heading) * self.speed * dt);
        // Something solid is in the way: work round it by the nearer end, and
        // if that is no good by the other.
        let made = gap.length() - (to - self.at()).length();
        if off.abs() < 0.5 && made < 0.3 * self.speed * dt {
            self.stuck += dt;
            let side = if (self.stuck / 4.0) as u32 % 2 == 0 { 1.0 } else { -1.0 };
            let across = Vec2::new(-gap.y, gap.x).normalize_or_zero();
            let nearer = against.map_or(1.0, |ob| if (self.at() - ob).dot(across) < 0.0 { -1.0 } else { 1.0 });
            let across = across * side * nearer;
            self.shift(world, across * self.pace() * 0.8 * dt);
        } else {
            self.stuck = (self.stuck - dt).max(0.0);
        }
    }

    /// Where to head for to get to `to`: past the side of anything parked
    /// across the way that they are already more on, or the other side of it
    /// if that one is against a wall.
    fn skirt(&self, world: &World, to: Vec2) -> Vec2 {
        let at = self.at();
        let way = (to - at).normalize_or_zero();
        for (middle, far) in self.parked.into_iter().flatten() {
            let (rel, clear) = (middle - at, far + self.radius());
            let (along, off) = (rel.dot(way), rel.dot(way.perp()));
            // Behind them, past where they are going, or what they are going to.
            if along <= 0.0 || along >= to.distance(at) || along > AHEAD || off.abs() >= clear || to.distance(middle) < clear {
                continue;
            }
            let near = if off > 0.0 { -1.0 } else { 1.0 };
            let past = |side: f32| middle + way.perp() * side * (clear + 0.05);
            let open = |side: &f32| self.can_stand(world, past(*side)) && !over_rail(world, at, past(*side));
            let Some(side) = [near, -near].into_iter().find(open) else { continue };
            // Along the edge of the room it takes up, or out to that edge.
            let gone = rel.length();
            let edge = if gone > clear {
                let (sin, cos) = (clear / gone, (1.0 - (clear / gone).powi(2)).sqrt());
                (rel * cos + rel.perp() * side * sin) / gone
            } else {
                (rel.perp() * side - rel * 0.5).normalize_or_zero()
            };
            return at + edge * gone.max(1.0);
        }
        to
    }

    /// With something parked on the next corner of their way, that is corner enough.
    pub(super) fn skip_covered(&mut self, world: &World) {
        let [Some(&next), Some(&then)] = [self.path.first(), self.path.get(1)] else { return };
        let on_it = |&(middle, far): &(Vec2, f32)| {
            let clear = far + self.radius();
            next.distance(middle) < clear && self.at().distance(middle) < clear + 0.6
        };
        if self.parked.iter().flatten().any(on_it) && !over_rail(world, self.at(), then) {
            self.path.remove(0);
        }
    }

    /// Move across the ground, kept out of walls. The middle of whatever
    /// they came up against, if they did.
    pub(super) fn shift(&mut self, world: &World, by: Vec2) -> Option<Vec2> {
        let mut at = self.at() + by;
        let mut against = None;
        let margin = self.radius();
        for ob in world.obstacles_near(at.x, at.y) {
            if ob.look == crate::world::Look::Porch || ob.centre.y + ob.half.y < self.pos.y + 0.2 {
                continue;
            }
            let q = ob.to_local(Vec3::new(at.x, ob.centre.y, at.y));
            let room = Vec2::new(ob.half.x + margin - q.x.abs(), ob.half.z + margin - q.z.abs());
            if room.x <= 0.0 || room.y <= 0.0 {
                continue;
            }
            let out = if room.x < room.y { Vec3::X * q.x.signum() * room.x } else { Vec3::Z * q.z.signum() * room.y };
            let out = ob.dir_to_world(out);
            at += Vec2::new(out.x, out.z);
            against = Some(Vec2::new(ob.centre.x, ob.centre.z));
        }
        if let Some(out) = world.plots.aside(at, margin) {
            against = Some(at - out);
            at += out;
        }
        self.stride += (at - self.at()).length();
        self.pos = Vec3::new(at.x, world.height(at.x, at.y), at.y);
        against
    }
}
