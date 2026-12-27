//! One loose load, simulated only while driving. A sack has a broad belly
//! and a soft landing. Ground friction spends the tangential speed that
//! survives a bounce. A moving bumper can put it back into play.
use super::*;

const HEIGHT: f32 = 0.16;
const RADIUS: f32 = 0.24;
const BUMPER: f32 = 0.55 + RADIUS;

pub(in crate::rover) fn rebound(v: &mut Vec3, normal: Vec3, surface: Vec3, restitution: f32) {
    let closing = (surface - *v).dot(normal);
    if closing > 0. {
        *v += normal * ((1. + restitution) * closing);
    }
}

pub(in crate::rover) fn floor_normal(feed: &Feed, at: Vec3) -> Vec3 {
    let rise = |axis| ground(feed, at + axis * RADIUS).y - ground(feed, at - axis * RADIUS).y;
    Vec3::new(-rise(Vec3::X), 2. * RADIUS, -rise(Vec3::Z)).normalize()
}

pub(in crate::rover) fn skid(v: &mut Vec3, n: Vec3) -> bool {
    let speed_in = -v.dot(n);
    if speed_in < 0. {
        return false;
    }
    let bounce = if speed_in > 1.2 { 0.23 } else { 0. };
    let tangent = *v + speed_in * n;
    // A glancing blow loses less speed than a steep one.
    let speed = (tangent.length() - speed_in * 0.48).max(0.);
    *v = tangent.normalize_or_zero() * speed + n * (speed_in * bounce);
    bounce == 0. && speed < 0.035 && n.y > 0.9
}

/// A bag balanced over the flat part stays put. Farther out it
/// rolls down the rounded edge. Resolve in the sprung body's frame.
fn stack_contact(p: &mut Vec3, v: &mut Vec3, top: Vec3, body: Quat, drive: Vec3) -> bool {
    let gap = body.inverse() * (*p - top);
    let flat = gap.with_y(0.);
    if flat.length_squared() < RADIUS * RADIUS && (0.12..=0.27).contains(&gap.y) {
        return (*v - drive).dot(body * Vec3::Y) <= 0.;
    }
    let rim = gap - flat.clamp_length_max(RADIUS);
    let depth = RADIUS - rim.length();
    if depth > 0. && gap.y > -0.15 {
        let normal = body * rim.normalize_or(Vec3::X);
        *p += normal * depth;
        rebound(v, normal, drive, 0.12);
    }
    false
}

impl Rover {
    pub(super) fn launch(&mut self, at: Vec3, velocity: Vec3) {
        self.hand.loose_rotation = Quat::from_rotation_y(self.yaw);
        self.hand.fall = Some((at, velocity.clamp_length_max(7.)));
    }

    pub(in crate::rover) fn drop_load(&mut self, feed: &Feed, away: Vec3) {
        if self.find_shed(feed, away.with_y(0.).normalize_or_zero(), 1.8) {
            // The found part went over the side instead.
        } else if self.hand.carrying() {
            self.hand.hold = None;
            self.launch(self.claw() - Vec3::Y * HANG, self.hand.swing + away * 1.5 + Vec3::Y);
        } else if self.spill.is_none() && self.hand.idle()
            && (feed.view.rover_loaded || feed.view.rover_meal.is_some())
        {
            // The lip redirects the load up and out. Preserve the sideways
            // drift from a turn and the direction of the impact.
            let out = away.with_y(0.).normalize_or_zero();
            let drift = (self.body * self.drift).with_y(0.);
            let across = (drift - out * drift.dot(out)).clamp_length_max(2.);
            let kick = 1.65 + self.velocity().length().min(8.) * 0.12;
            self.pile_dump(feed, out);
            self.launch(self.tray(), out * kick + across + Vec3::Y * 1.65);
        }
    }

    pub(super) fn loose_step(&mut self, feed: &Feed, dt: f32) {
        if self.lift.is_some() || dt <= 0. || (self.spill.is_none() && self.hand.fall.is_none()) {
            return;
        }
        let cars = knock::cars(feed);
        let (mut p, mut v) = if let Some(flight) = self.hand.fall {
            flight
        } else if let Some(at) = self.spill {
            if (at - self.pos).xz().length() >= BUMPER && knock::off_cars(&cars, at, RADIUS) {
                return;
            }
            self.spill = None;
            (at + Vec3::Y * HEIGHT, Vec3::ZERO)
        } else {
            return;
        };
        let steps = (dt * 120.).ceil() as usize;
        let h = dt / steps as f32;
        let drive = self.velocity();
        let stacked = self.pile_up(feed) > 0;
        let support = self.stack_top(feed);
        for _ in 0..steps {
            v.y -= 9.81 * h;
            let mut next = p + v * h;
            let l = self.to_local(next);
            let caught = if stacked {
                stack_contact(&mut next, &mut v, support, self.body, drive)
            } else {
                v.y <= 0. && l.x.abs() < 0.4 && (l.z - 0.18).abs() < 0.52 && l.y <= 0.82 && l.y > 0.3
            };
            if caught {
                self.hand.fall = None;
                return;
            }
            if l.y < 0.68 && l.y > -HEIGHT {
                let gap = (next - self.pos).with_y(0.);
                if gap.length_squared() < BUMPER * BUMPER {
                    let n = gap.normalize_or(self.body * Vec3::X);
                    next += n * (BUMPER - gap.length());
                    rebound(&mut v, n, drive, 0.32);
                }
            }
            for (i, car) in cars.iter().enumerate() {
                if next.y < car.centre.y + 2. && next.y > car.centre.y - 0.4
                    && let Some((n, depth)) = knock::into(car, next, RADIUS)
                {
                    next += n * depth;
                    let velocity = self.bumps.cars.get(i).map_or(Vec3::ZERO, |last| {
                        ((car.centre - *last) / dt).with_y(0.).clamp_length_max(6.)
                    });
                    rebound(&mut v, n, velocity, 0.38);
                }
            }
            for wall in &self.walls {
                // Reject distant buildings before rotating into local space.
                let reach = wall.half.x + wall.half.y + RADIUS;
                if (next - wall.centre).xz().length_squared() < reach * reach
                    && let Some((n, depth)) = knock::into(wall, next, RADIUS)
                {
                    next += n * depth;
                    rebound(&mut v, n, Vec3::ZERO, 0.4);
                }
            }
            // A bag that meets someone gives them what it was carrying and
            // drops at their feet.
            let met = self.near().iter().copied().find(|&(who, at)| {
                feed.data.people[who].machine.is_none()
                    && !crate::tumble::floored(feed, who)
                    && (next - at).xz().length() < TORSO + RADIUS * 0.5
                    && next.y < at.y + TALL
                    && next.y > at.y
            });
            if let Some((who, at)) = met {
                let flat = v.with_y(0.);
                if flat.length() > 0.5 {
                    let weight = if feed.view.rover_meal.is_some() { 1. } else { knock::LOAD };
                    let dv = flat * 1.3 * weight / (weight + crate::tumble::mass(feed, who));
                    let hard = crate::tumble::would_fall(feed, who, dv);
                    crate::tumble::push(feed, who, dv, self.pos);
                    if dv.length() > 0.5 {
                        self.struck(feed, who, hard, at);
                    }
                }
                let n = (next - at).with_y(0.).normalize_or(Vec3::X);
                next = (at + n * (TORSO + RADIUS * 0.5)).with_y(next.y);
                v = n * 0.3 + Vec3::Y * v.y.min(0.);
            }
            let mut floor = ground(feed, next);
            // As for the wheels, the waterline is a barrier.
            if floor.y <= water::LEVEL + 0.1 {
                next = p.with_y(next.y);
                floor = ground(feed, p);
                v = v.with_y(0.) * -0.35 + Vec3::Y * v.y;
            }
            p = next;
            let spin = Vec3::Y.cross(v) * (h * 1.8);
            self.hand.loose_rotation = (Quat::from_scaled_axis(spin) * self.hand.loose_rotation).normalize();
            if p.y <= floor.y + HEIGHT {
                p.y = floor.y + HEIGHT;
                if feed.view.rover_meal.is_some() {
                    self.hand.fall = None;
                    self.plate_lost(feed);
                    return;
                }
                let n = floor_normal(feed, floor);
                let rest = skid(&mut v, n);
                let up = self.hand.loose_rotation * Vec3::Y;
                let flat = Quat::from_rotation_arc(up, n * up.dot(n).signum());
                self.hand.loose_rotation = Quat::IDENTITY.slerp(flat, if rest { 1. } else { 14. * h })
                    * self.hand.loose_rotation;
                if rest {
                    self.hand.fall = None;
                    self.landed(feed, floor);
                    return;
                }
            }
        }
        self.hand.fall = Some((p, v));
    }
}

#[test]
fn bank_a_bag_then_push_it_with_the_bumper() {
    let feed = Feed::at(42, 740);
    let mut r = Rover::default();
    r.start(&feed);
    let dir = Quat::from_rotation_y(r.yaw) * Vec3::NEG_Z;
    let at = r.depot_pad;
    // A low toss at a wall comes back, hits the ground, bounces
    // and comes to rest. Run it at two different display rates.
    r.walls.push(scene::Footprint {
        centre: at + dir * 1.1,
        yaw: r.yaw,
        half: Vec2::new(1., 0.2),
    });
    let mut results = Vec::new();
    for hz in [20, 60] {
        r.hand.wait = 4.;
        r.spill = None;
        r.launch(at + Vec3::Y * 0.9, dir * 3.);
        let mut came_back = false;
        let mut bounced = false;
        for _ in 0..hz * 2 {
            r.loose_step(&feed, 1. / hz as f32);
            if let Some((_, v)) = r.hand.fall {
                came_back |= v.dot(dir) < -0.5;
                bounced |= v.y > 0.4;
            }
        }
        assert!(came_back && bounced);
        results.push(r.spill.expect("settled after bouncing"));
    }
    assert!(results[0].distance(results[1]) < 0.02);
    // Parking mid-throw must not turn it into a straight drop.
    r.spill = None;
    r.launch(at + Vec3::Y * 0.9, dir * 3.);
    r.let_go(&feed);
    assert!(r.spill.unwrap().distance(results[0]) < 0.02);
    r.walls.pop();
    let start = results[0];
    r.pos = ground(&feed, start - dir * 0.76);
    r.speed = 2.;
    r.loose_step(&feed, 0.05);
    assert!(r.hand.fall.unwrap().1.dot(dir) > 1.);
    r.speed = 0.;
    for _ in 0..30 {
        r.loose_step(&feed, 0.05);
    }
    let end = r.spill.expect("can be lifted again");
    assert!((end - start).dot(dir) > 0.35);
    r.yaw += 1.;
    let orientation = r.hand.loose_rotation;
    r.loose_step(&feed, 0.05);
    assert_eq!(r.hand.loose_rotation, orientation);
    assert_eq!(r.cargo_free(&feed).unwrap().1, Source::Ground);
}

#[test]
fn a_second_shot_with_the_bumper_delivers_one_bag() {
    let mut feed = Feed::at(42, 740);
    let mut r = Rover::default();
    r.start(&feed);
    let stop = feed.view.salt_stops[r.stop];
    let wait = |feed: &mut Feed, loaded: bool| {
        for _ in 0..500 {
            feed.refresh();
            if feed.view.rover_loaded == loaded {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("no change of cargo");
    };
    r.finish(&feed, false);
    wait(&mut feed, true);
    let pad = dock(&feed, stop.station);
    let dir = (0..16)
        .map(|i| Quat::from_rotation_y(i as f32 * 0.4) * Vec3::X)
        .find(|d| r.clear(ground(&feed, pad - *d * 2.)))
        .unwrap();
    r.pos = ground(&feed, pad - dir * 2.);
    r.yaw = (-dir.x).atan2(-dir.z);
    r.settle(&feed);
    let short = ground(&feed, pad - dir * 1.1);
    r.launch(short + Vec3::Y * 0.4, Vec3::ZERO);
    let idle = ButtonInput::default();
    for _ in 0..20 {
        r.frame(&feed, &idle, 0.05);
    }
    assert!(r.spill.is_some() && r.hand.sent.is_none());
    let mut forward = ButtonInput::default();
    forward.press(KeyCode::KeyW);
    for _ in 0..10 {
        r.frame(&feed, &forward, 0.05);
        if r.hand.fall.is_some() {
            break;
        }
    }
    assert!(r.hand.fall.is_some());
    let mut brake = ButtonInput::default();
    brake.press(KeyCode::Space);
    for _ in 0..20 {
        r.frame(&feed, &brake, 0.05);
    }
    assert!(r.hand.sent.is_some(), "missed at {:?}", r.spill.map(|p| p.distance(pad)));
    wait(&mut feed, false);
    r.frame(&feed, &idle, 0.05);
    assert_eq!(feed.view.salt_stops[r.stop].bags, stop.bags + 1);
    assert_eq!(feed.view.rover_deliveries, 1);
    assert!(r.hand.idle() && r.spill.is_none());
}
