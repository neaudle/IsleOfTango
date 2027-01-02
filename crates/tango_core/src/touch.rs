// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How the rover meets what stands on the ground: rocks, crates, posts and
//! walls. A rock is as round as it is drawn, and a wheel is as round as a
//! wheel, so what happens where they meet comes out of their shapes: a low
//! stone lifts the wheel on its spring, a taller one turns it aside, and
//! something it could never get on top of stops it.

use crate::world::{Look, Obstacle};
use glam::Vec3;

/// How far a rock's rounded outside is from its middle, in half sizes.
/// `wild.rs` in the game draws it lumpy about the same shape.
const ROUND: f32 = 1.08;

/// How far a point is from the outside of something, below nothing inside
/// it, and the way straight out, in the world. Whatever it is goes on down
/// into the ground: there is no way out underneath.
pub fn outside(ob: &Obstacle, p: Vec3) -> (f32, Vec3) {
    let q = ob.to_local(p);
    let (far, way) = match ob.look {
        Look::Rock => stone(ob.half * ROUND, q),
        Look::Vault | Look::Span | Look::Trestle | Look::Flume => hung(ob.half, q),
        _ => block(ob.half, q),
    };
    (far, ob.dir_to_world(way))
}

fn stone(r: Vec3, q: Vec3) -> (f32, Vec3) {
    // Below its waist it goes straight down.
    let q = Vec3::new(q.x, q.y.max(0.0), q.z);
    let (k, slope) = ((q / r).length(), q / (r * r));
    if k < 1e-3 {
        return (-r.min_element(), Vec3::Y);
    }
    (k * (k - 1.0) / slope.length(), slope.normalize())
}

fn block(half: Vec3, q: Vec3) -> (f32, Vec3) {
    // Below its top only the sides are any way out.
    let d = Vec3::new(q.x.abs() - half.x, q.y - half.y, q.z.abs() - half.z);
    let sign = Vec3::new(q.x.signum(), 1.0, q.z.signum());
    let out = d.max(Vec3::ZERO);
    let far = out.length();
    if far > 0.0 {
        return (far, out * sign / far);
    }
    if d.y > d.x && d.y > d.z {
        (d.y, Vec3::Y)
    } else if d.x > d.z {
        (d.x, Vec3::X * sign.x)
    } else {
        (d.z, Vec3::Z * sign.z)
    }
}

/// A roof has an underneath, and that is a way out like any other.
fn hung(half: Vec3, q: Vec3) -> (f32, Vec3) {
    let (d, sign) = (q.abs() - half, Vec3::ONE.copysign(q));
    let out = d.max(Vec3::ZERO);
    let far = out.length();
    if far > 0.0 {
        return (far, out * sign / far);
    }
    let way = if d.y >= d.x && d.y >= d.z { Vec3::Y } else if d.x > d.z { Vec3::X } else { Vec3::Z };
    (d.max_element(), way * sign)
}

/// A wheel as something else meets it: round about its axle, and a good
/// deal narrower than it is tall.
#[derive(Clone, Copy)]
pub struct Tread {
    pub radius: f32,
    /// Half its width, m.
    pub half: f32,
    /// Unit vector along the axle.
    pub axle: Vec3,
}

impl Tread {
    /// How far its outside is from the hub, going towards `way`.
    pub fn reach(&self, way: Vec3) -> f32 {
        let side = way.dot(self.axle);
        (self.radius * self.radius * (1.0 - side * side) + self.half * self.half * side * side).sqrt()
    }

    /// How far it is from touching something with its hub here, and the way
    /// that thing faces it.
    pub fn gap(&self, ob: &Obstacle, hub: Vec3) -> (f32, Vec3) {
        let (far, n) = outside(ob, hub);
        (far - self.reach(n), n)
    }

    /// The hub going down from `high` to `low`: where, 0..1 between them, the
    /// wheel comes to rest on something, and the way that faces. `None` if it
    /// never touches, or cannot get above it to start with.
    pub fn rests(&self, ob: &Obstacle, high: Vec3, low: Vec3) -> Option<(f32, Vec3)> {
        if self.gap(ob, low).0 >= 0.0 || self.gap(ob, high).0 <= 0.0 {
            return None;
        }
        let (mut a, mut b) = (0.0, 1.0);
        for _ in 0..11 {
            let t = (a + b) * 0.5;
            if self.gap(ob, high.lerp(low, t)).0 > 0.0 { a = t } else { b = t }
        }
        Some((a, self.gap(ob, high.lerp(low, a)).1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn thing(look: Look) -> Obstacle {
        Obstacle { building: None, look, centre: Vec3::new(10.0, 2.0, 20.0), half: Vec3::new(0.4, 0.2, 0.3), yaw: 0.7, tint: 0 }
    }

    #[test]
    fn the_way_out_leads_to_the_outside() {
        for look in [Look::Rock, Look::Workbench] {
            let ob = thing(look);
            for k in 0..200 {
                let a = k as f32 * 2.4;
                let p = ob.centre + Vec3::new(a.sin() * 0.5, 0.3 * (k as f32 / 200.0), a.cos() * 0.5);
                let (far, n) = outside(&ob, p);
                assert!((n.length() - 1.0).abs() < 1e-3 && n.y >= 0.0);
                assert!(outside(&ob, p - n * far).0.abs() < 0.03, "{look:?}: {far} m along {n} is not its skin");
            }
        }
    }

    #[test]
    fn a_wheel_rests_on_a_step_and_not_on_a_wall() {
        let ob = thing(Look::Workbench);
        let tread = Tread { radius: 0.11, half: 0.05, axle: ob.dir_to_world(Vec3::X) };
        let top = ob.centre + Vec3::Y * 0.2;
        let (t, n) = tread.rests(&ob, top + Vec3::Y * 0.2, top).unwrap();
        assert!(n.y > 0.99 && (0.2 - 0.2 * t - 0.11).abs() < 0.001);
        // Off the edge it sits lower, and is pushed away from it.
        let off = ob.dir_to_world(Vec3::Z) * (0.3 + 0.06);
        let (over, n) = tread.rests(&ob, top + off + Vec3::Y * 0.2, top + off).unwrap();
        assert!(over > t && n.dot(off) > 0.0 && n.y > 0.5);
        // Too low to get on top of it: that is a wall.
        assert!(tread.rests(&ob, top + off - Vec3::Y * 0.1, top + off - Vec3::Y * 0.2).is_none());
    }
}
