//! Resolve neighbours at the same cadence as balance. A body can catch
//! someone, take a step, and hit a third person within one display frame.
use super::*;

struct Neighbour {
    id: usize,
    body: Body,
    awake: bool,
}

impl Body {
    // The shoulder of a falling person sweeps out beyond their feet.
    // Its horizontal speed per radian/second is also the moment arm of
    // a horizontal impulse about their feet.
    fn shoulder(&self) -> (Vec2, Vec2, f32) {
        if let State::Falling { dir, angle, rate, .. } = self.state {
            let length = self.build.tall * 0.8;
            let arm = length * angle.cos();
            (self.feet + dir * length * angle.sin(), dir * (arm * rate), arm)
        } else {
            (self.com, self.vel, self.build.height)
        }
    }

    fn inertia(&self) -> f32 {
        self.build.mass * self.build.height.powi(2)
    }

    fn inverse_mass(&self, normal: Vec2, arm: f32) -> f32 {
        if let State::Falling { dir, .. } = self.state {
            (arm * dir.dot(normal)).powi(2) / self.inertia()
        } else {
            self.build.mass.recip()
        }
    }

    fn receive(&mut self, impulse: Vec2, arm: f32, from: Vec3) {
        let inertia = self.inertia();
        if let State::Falling { dir, rate, .. } = &mut self.state {
            *rate = (*rate + impulse.dot(*dir) * arm / inertia).max(0.);
            return;
        }
        let dv = impulse / self.build.mass;
        // A sustained light pressure must not restart the recovery
        // clock on each substep. Balance itself decides when we settle.
        if self.state == State::Up && dv.length_squared() < 0.1 * 0.1 {
            self.vel += dv;
        } else {
            self.shove(dv, self.from.is_none().then_some(from));
        }
        // If the push was checked mid-stride, shorten the unfinished
        // part of the step. Keep the planted foot and the current root
        // continuous. A late contact leaves little time to change course.
        if let Some(s) = self.swing && dv.dot(s.to - s.from) < 0. {
            let left = self.build.quick - s.t;
            let root = self.root();
            let reach = s.to - root;
            let w = self.build.omega();
            let dir = reach.normalize_or_zero();
            let edge = self.feet + dir * self.build.foot;
            let landing = edge + (self.capture() - edge) * (w * left).exp() + dir * PAST;
            let shorten = (s.to - landing).dot(dir).clamp(0., reach.length());
            let cut = dir * shorten;
            let phase = smooth(s.t / self.build.quick);
            if phase < 0.95 {
                self.swing = Some(Swing {
                    from: s.from + cut * phase / (1. - phase),
                    to: s.to - cut,
                    ..s
                });
            }
        }
    }
}

fn resolve(a: &mut Neighbour, b: &mut Neighbour) {
    if !a.awake && !b.awake {
        return;
    }
    let (one, two) = (&mut a.body, &mut b.body);
    if (one.y - two.y).abs() > 0.65
        || !matches!(one.state, State::Up | State::Back | State::Falling { .. })
        || !matches!(two.state, State::Up | State::Back | State::Falling { .. })
        || (one.floored() && two.floored())
    {
        return;
    }
    let (p, u, h) = one.shoulder();
    let (q, v, k) = two.shoulder();
    // A falling shoulder has passed below the other's knees.
    if one.y + h < two.y + 0.35 * two.build.height || two.y + k < one.y + 0.35 * one.build.height {
        return;
    }
    let gap = q - p;
    let width = 0.25 * (one.build.height + two.build.height);
    if gap.length_squared() > width * width {
        return;
    }
    let n = gap.normalize_or_zero();
    let closing = (u - v).dot(n);
    // Ignore incidental brushes. Once in contact keep sharing the load.
    if closing < if a.awake && b.awake { 0.01 } else { 0.22 } {
        return;
    }
    let impulse = n * (closing / (one.inverse_mass(n, h) + two.inverse_mass(n, k)));
    one.receive(-impulse, h, Vec3::new(q.x, two.y, q.y));
    two.receive(impulse, k, Vec3::new(p.x, one.y, p.y));
    a.awake = true;
    b.awake = true;
}

pub(super) fn advance(feed: &Feed, walls: &[Footprint], bodies: &mut HashMap<usize, Body>, n: usize, h: f32) {
    let mut group = Vec::with_capacity(bodies.len());
    if bodies.values().any(|b| match b.state {
        State::Up => b.vel.length_squared() > 0.15 * 0.15,
        State::Falling { .. } => true,
        _ => false,
    }) {
        for id in 0..feed.data.people.len() {
            if !meetable(feed, id) || bodies.contains_key(&id) {
                continue;
            }
            let at = crate::base_pose(feed, id).0;
            if bodies.values().any(|b| b.feet.distance_squared(at.xz()) < 4. * 4.) {
                group.push(Neighbour { id, body: Body::new(build(feed, id), at), awake: false });
            }
        }
    }
    group.extend(bodies.drain().map(|(id, body)| Neighbour { id, body, awake: true }));
    // Keep pair order stable when a bystander joins the moving group.
    group.sort_unstable_by_key(|a| a.id);
    for _ in 0..n {
        for a in group.iter_mut().filter(|a| a.awake) {
            let (y, from) = (a.body.y, a.body.feet);
            a.body.advance(h, &|p| open_from(feed, walls, y, from, p));
        }
        for i in 1..group.len() {
            let (left, right) = group.split_at_mut(i);
            for a in left {
                resolve(a, &mut right[0]);
            }
        }
    }
    for Neighbour { id, mut body, .. } in group.into_iter().filter(|a| a.awake) {
        let root = body.root();
        body.y = crate::ground_walker(feed, Vec3::new(root.x, body.y, root.y)).y;
        bodies.insert(id, body);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person(x: f32, speed: f32) -> Neighbour {
        let mut body = Body::new(Build::adult(), Vec3::X * x);
        body.vel = Vec2::X * speed;
        Neighbour { id: 0, body, awake: speed != 0. }
    }

    #[test]
    fn a_glancing_blow_shares_only_closing_momentum() {
        let mut a = person(0., 3.);
        let mut b = person(0.44, 1.);
        b.body.build = Build::aged(7);
        a.body.vel.y = 1.;
        let momentum = |p: &Neighbour| p.body.vel * p.body.build.mass;
        let before = momentum(&a) + momentum(&b);
        resolve(&mut a, &mut b);
        assert!(before.distance(momentum(&a) + momentum(&b)) < 1e-4);
        assert!(a.body.vel.x > 2. && (a.body.vel.x - b.body.vel.x).abs() < 1e-5);
        assert_eq!((a.body.vel.y, b.body.vel.y), (1., 0.));
        let mut leaving = person(0.5, 4.);
        resolve(&mut a, &mut leaving);
        assert_eq!(leaving.body.vel.x, 4.);
    }

    #[test]
    fn a_neighbour_can_break_a_stumble_or_be_swept_up_in_a_fall() {
        for (distance, falling) in [(0.65, false), (2.8, true)] {
            let mut a = person(0., 3.);
            let mut b = person(distance, 0.);
            let mut c = person(distance + 0.75, 0.);
            let mut first_contact = None;
            for _ in 0..2400 {
                for p in [&mut a, &mut b, &mut c] {
                    if p.awake {
                        p.body.advance(1. / 240., &|_| true);
                    }
                }
                resolve(&mut a, &mut b);
                if b.awake && first_contact.is_none() {
                    first_contact = Some(a.body.floored());
                }
                resolve(&mut b, &mut c);
                resolve(&mut a, &mut c);
            }
            assert_eq!(first_contact, Some(falling));
            assert!(c.body.steps + c.body.falls > 0, "the push reached the third person");
            if !falling {
                assert_eq!(a.body.falls + b.body.falls + c.body.falls, 0);
            }
            for p in [a, b, c] {
                assert!(p.body.calm >= STEADY, "never settled: {:?}", p.body);
            }
        }
    }
}
