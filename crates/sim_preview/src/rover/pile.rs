//! A pile of bags on the lid. The first bag sits in the tray, strapped;
//! every further one only rests on the bag under it. Each is a block held
//! by friction: it rides along while the bag below neither speeds up,
//! slows, turns nor tilts harder than the sacking can grip, and slides when
//! it does. The higher a bag sits the less it takes. One that slides past
//! the edge of the bag below goes over the side with everything above it,
//! lands in the road as a body of its own, and can be put back on.
use super::hand::loose::{floor_normal, rebound, skid};
use super::*;
use sim_core::PILE;

const SLOTS: usize = PILE as usize;
/// How far apart the bags sit, one above the next.
const GAP: f32 = 0.25;
/// A bag this far off the one below has nothing under its middle.
const EDGE: f32 = 0.24;
const HEIGHT: f32 = 0.16;
const RADIUS: f32 = 0.24;
const BUMPER: f32 = 0.55 + RADIUS;
/// A bag left this far behind is somebody else's to carry back.
const LEFT: f32 = 45.;

#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct Loose {
    p: Vec3,
    v: Vec3,
    rot: Quat,
    rest: bool,
}

#[derive(Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct Pile {
    /// Each bag's slide across the one below it, in the body's frame.
    off: [Vec2; SLOTS],
    vel: [Vec2; SLOTS],
    /// How fast the tray was travelling last frame.
    last: Option<Vec3>,
    pub fallen: Vec<Loose>,
    seen: u8,
    /// A bag on its way from the bay to the top.
    lift: Option<Hoist>,
    /// Seconds a bag has been on top without the island having counted it.
    asked: f32,
    /// A fallen bag on its way back up: from where, and how far along.
    back: Option<(Vec3, Quat, Hoist)>,
    told: f32,
}

impl Rover {
    /// Bags riding on top of the one in the tray.
    pub(super) fn pile_up(&self, feed: &Feed) -> usize {
        usize::from(feed.view.rover_pile)
            .saturating_sub(self.pile.fallen.len() + usize::from(self.pile.back.is_some()))
    }

    /// Bags aboard, the tray's own included.
    pub(super) fn pile_aboard(&self, feed: &Feed) -> usize {
        self.pile_up(feed) + usize::from(feed.view.rover_loaded && self.spill.is_none())
    }

    fn pile_base(&self, feed: &Feed) -> bool {
        feed.view.rover_loaded && self.spill.is_none() && self.hand.idle()
    }

    /// The arm is busy with the pile: the wheels stay where they are.
    pub(super) fn pile_working(&self) -> bool {
        self.pile.lift.is_some() || self.pile.back.is_some()
    }

    fn pile_quiet(&self, feed: &Feed) -> bool {
        feed.view.rover_loaded
            && feed.view.rover_meal.is_none()
            && self.spill.is_none()
            && self.hand.idle()
            && self.lift.is_none()
            && !self.pile_working()
            && self.velocity().length() < 0.5
    }

    /// Whether another bag could go on top here and now.
    pub(super) fn pile_can_take(&self, feed: &Feed) -> bool {
        self.pile_quiet(feed)
            && self.pile.asked <= 0.
            && self.pile.fallen.is_empty()
            && feed.view.rover_pile < PILE
            && feed.view.salt_stops[self.stop].available > 0
            && self.pos.distance(self.depot_pad) <= REACH
    }

    /// The fallen bag the bot is stopped beside.
    pub(super) fn pile_can_pick(&self, feed: &Feed) -> Option<usize> {
        if !self.pile_quiet(feed) {
            return None;
        }
        self.pile
            .fallen
            .iter()
            .enumerate()
            .filter(|(_, b)| b.rest)
            .map(|(i, b)| (b.p.distance(self.pos), i))
            .filter(|(d, _)| *d <= REACH)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, i)| i)
    }

    /// E, when the pile has a use for it. True if it did.
    pub(super) fn pile_key(&mut self, feed: &Feed) -> bool {
        if let Some(i) = self.pile_can_pick(feed) {
            if !self.claw_can_reach(self.pile.fallen[i].p) { return true; }
            let b = self.pile.fallen.remove(i);
            self.pile.back = Some((b.p, b.rot, default()));
            self.set_velocity(Vec3::ZERO);
            true
        } else if self.pile_can_take(feed) {
            if !self.claw_can_reach(self.depot_pad + Vec3::Y * 0.28) { return true; }
            self.pile.lift = Some(default());
            self.set_velocity(Vec3::ZERO);
            true
        } else {
            false
        }
    }

    /// Where the bag `j` places up the pile sits.
    pub(super) fn pile_at(&self, feed: &Feed, j: usize) -> Vec3 {
        let level = j + usize::from(self.pile_base(feed));
        let slid: Vec2 = self.pile.off[..=j.min(SLOTS - 1)].iter().sum();
        self.seat()
            + self.body
                * (Vec3::new(slid.x, 0.8 + GAP * level as f32, 0.18 + slid.y) + self.shift)
    }

    /// How much taller the load stands for what is piled on it.
    pub(super) fn pile_height(&self, feed: &Feed) -> f32 {
        GAP * self.pile_up(feed) as f32
    }

    /// What the driver should know about the pile right now.
    pub(super) fn pile_instruction(&self, feed: &Feed) -> Option<String> {
        let aboard = self.pile_aboard(feed);
        if self.pile.lift.is_some() {
            return Some("Piling another bag on…".into());
        }
        if self.pile.back.is_some() {
            return Some("Putting it back on…".into());
        }
        if self.pile_can_pick(feed).is_some() {
            return Some("E put the fallen bag back on the pile".into());
        }
        if self.pile_can_take(feed) {
            let careful = if aboard > 1 && self.range() == range::Range::High {
                "   ·   low range (X) is kinder to a pile"
            } else {
                ""
            };
            return Some(format!(
                "E pile another bag on top ({aboard} aboard)   ·   nothing holds it but its own weight{careful}"
            ));
        }
        let lying = self.pile.fallen.len();
        if lying > 0 && self.spill.is_none() {
            return Some(if lying == 1 {
                "A bag slid off! Stop beside it and press E, or leave it for someone to carry back".into()
            } else {
                format!("{lying} bags in the road! Stop beside each and press E, or leave them")
            });
        }
        None
    }

    /// What E would do for the pile, for the key caps.
    pub(super) fn pile_cap(&self, feed: &Feed) -> Option<&'static str> {
        if self.pile_can_pick(feed).is_some() {
            Some("Put the bag back on")
        } else if self.pile_can_take(feed) {
            Some("Pile another on")
        } else {
            None
        }
    }

    fn pile_shed(&mut self, feed: &Feed, from: usize, velocity: Vec3, kick: Vec3) {
        let n = self.pile_up(feed);
        if from >= n {
            return;
        }
        let mut slide = Vec2::ZERO;
        for j in 0..n {
            slide += self.pile.vel[j];
            if j < from {
                continue;
            }
            let p = self.pile_at(feed, j);
            let out = self.body * Vec3::new(self.pile.off[j].x, 0., self.pile.off[j].y);
            let v = velocity
                + self.body * Vec3::new(slide.x, 0., slide.y)
                + out.normalize_or_zero() * 0.5
                + kick * (1. + 0.25 * (j - from) as f32)
                + Vec3::Y * 0.3;
            let rot = self.body * Quat::from_rotation_y(0.2 * j as f32);
            self.pile.fallen.push(Loose { p, v: v.clamp_length_max(8.), rot, rest: false });
        }
        for j in from..SLOTS {
            self.pile.off[j] = Vec2::ZERO;
            self.pile.vel[j] = Vec2::ZERO;
        }
        self.turn_heads(self.pos);
        let from_here = self.pos;
        let watcher = self
            .near()
            .iter()
            .filter(|(who, at)| {
                feed.data.people[*who].machine.is_none() && at.distance_squared(from_here) < 100.
            })
            .min_by(|a, b| a.1.distance_squared(from_here).total_cmp(&b.1.distance_squared(from_here)))
            .map(|w| w.0);
        if let Some(who) = watcher.filter(|_| self.pile.told <= 0.) {
            self.pile.told = 5.;
            let _ = feed.input.try_send(Cmd::RoverPileFell(who, from as u8));
        }
    }

    /// A knock that tips the tray's own bag out takes the pile with it.
    pub(super) fn pile_dump(&mut self, feed: &Feed, out: Vec3) {
        let v = self.velocity();
        self.pile_shed(feed, 0, v * 0.5, out * 1.2 + Vec3::Y * 1.2);
    }

    /// Leaving the wheel: what lies in the road is left there.
    pub(super) fn pile_leave(&mut self, feed: &Feed) {
        if let Some((p, rot, _)) = self.pile.back.take() {
            self.pile.fallen.push(Loose { p, v: Vec3::ZERO, rot, rest: true });
        }
        self.pile.lift = None;
        self.pile_left(feed, |_| true);
        self.pile.last = None;
    }

    fn pile_left(&mut self, feed: &Feed, gone: impl Fn(&Loose) -> bool) {
        let lost: Vec<Vec3> = self.pile.fallen.iter().filter(|b| gone(b)).map(|b| b.p).collect();
        let Some(&at) = lost.first() else { return };
        self.pile.fallen.retain(|b| !gone(b));
        let by = (0..feed.view.poses.len())
            .filter(|&who| feed.data.people[who].is_active() && feed.data.people[who].machine.is_none())
            .map(|who| (crate::location(feed, who).distance_squared(at), who))
            .filter(|(d, _)| *d < 30. * 30.)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, who)| who);
        let _ = feed.input.try_send(Cmd::RoverPileLeft(lost.len() as u8, by));
    }

    pub(super) fn pile_step(&mut self, feed: &Feed, dt: f32) {
        let f = &feed.view;
        let pile = f.rover_pile;
        if pile < self.pile.seen {
            // A bag off the pile reached a shelf: the set-down was counted.
            self.hand.sent = None;
        }
        if pile > self.pile.seen {
            self.pile.asked = 0.;
        }
        self.pile.seen = pile;
        self.pile.asked = (self.pile.asked - dt).max(0.);
        self.pile.told = (self.pile.told - dt).max(0.);
        // The tray's bag went onto the shelf with nothing left on top of
        // it: the next one in the bot's charge is one lying in the road.
        while self.pile.fallen.len() > usize::from(pile) {
            let from = self.pos;
            let i = (0..self.pile.fallen.len())
                .min_by(|&a, &b| {
                    let d = |i: usize| self.pile.fallen[i].p.distance_squared(from);
                    d(a).total_cmp(&d(b))
                })
                .unwrap();
            let b = self.pile.fallen.remove(i);
            if f.rover_loaded && self.spill.is_none() && self.hand.idle() {
                self.spill = Some(ground(feed, b.p));
                self.hand.loose_rotation = b.rot;
            }
        }
        if let Some(mut lift) = self.pile.lift {
            let bay = self.depot_pad + Vec3::Y * 0.28;
            let top = self.pile_at(feed, self.pile_up(feed));
            if lift.step(self, bay, top, knock::LOAD, dt) {
                if feed.input.try_send(Cmd::RoverPile(f.salt_stops[self.stop].station)).is_ok() {
                    self.pile.lift = None;
                    self.pile.asked = 2.;
                }
            } else {
                self.pile.lift = Some(lift);
            }
        }
        if let Some((at, rot, mut lift)) = self.pile.back {
            let top = self.pile_at(feed, self.pile_up(feed));
            self.pile.back = (!lift.step(self, at, top, knock::LOAD, dt)).then_some((at, rot, lift));
        }
        self.pile_ride(feed, dt);
        self.pile_fall(feed, dt);
        let from = self.pos;
        self.pile_left(feed, |b| b.rest && b.p.distance_squared(from) > LEFT * LEFT);
    }

    /// The bags aboard, each a block on the one below.
    fn pile_ride(&mut self, feed: &Feed, dt: f32) {
        let now = self.velocity();
        let last = self.pile.last.replace(now).unwrap_or(now);
        let n = self.pile_up(feed);
        if n == 0 || dt <= 0. {
            return;
        }
        let inv = self.body.inverse();
        let turn = |v: Vec3| {
            let l = inv * v;
            Vec2::new(l.x, l.z)
        };
        let support = turn((now - last) / dt).clamp_length_max(400.);
        let slope = turn(Vec3::NEG_Y * 9.81);
        let rails = if feed.view.rover_kit.has(sim_core::Fit::Rails) { 1.5 } else { 0. };
        let steps = (dt * 120.).ceil().max(1.) as usize;
        let h = dt / steps as f32;
        let mut tipped = None;
        'time: for _ in 0..steps {
            let mut s = support;
            for j in 0..n {
                // Rolling to a stop off the throttle (6 m/s²) is just within
                // what the top bag holds on the level; add a turn, a slope
                // or the brake and it is not.
                let grip = 7.6 - 0.35 * (j + 1) as f32 + rails;
                let need = s - slope;
                let v = self.pile.vel[j];
                let moving = v.length() > 1e-3;
                let acc = if !moving && need.length() <= grip {
                    self.pile.vel[j] = Vec2::ZERO;
                    s
                } else {
                    let dir = if moving { -v.normalize() } else { need.normalize_or_zero() };
                    let acc = dir * grip + slope;
                    let next = v + (acc - s) * h;
                    self.pile.vel[j] = if moving && next.dot(v) <= 0. { Vec2::ZERO } else { next };
                    acc
                };
                self.pile.off[j] += self.pile.vel[j] * h;
                s = acc;
                if self.pile.off[j].length() > EDGE {
                    tipped = Some(j);
                    break 'time;
                }
            }
        }
        if let Some(j) = tipped {
            self.pile_shed(feed, j, now, Vec3::ZERO);
        }
    }

    /// Bags in the air, skidding, or shoved along by the bumper.
    fn pile_fall(&mut self, feed: &Feed, dt: f32) {
        if dt <= 0. || self.pile.fallen.is_empty() {
            return;
        }
        let drive = self.velocity();
        let steps = (dt * 120.).ceil().max(1.) as usize;
        let h = dt / steps as f32;
        let mut bags = std::mem::take(&mut self.pile.fallen);
        for b in &mut bags {
            if b.rest {
                if (b.p - self.pos).xz().length() >= BUMPER || drive.length() < 0.2 {
                    continue;
                }
                b.rest = false;
                b.v = Vec3::ZERO;
            }
            for _ in 0..steps {
                b.v.y -= 9.81 * h;
                let mut next = b.p + b.v * h;
                let l = self.to_local(next);
                if l.y < 0.68 && l.y > -HEIGHT {
                    let gap = (next - self.pos).with_y(0.);
                    if gap.length_squared() < BUMPER * BUMPER {
                        let n = gap.normalize_or(self.body * Vec3::X);
                        next += n * (BUMPER - gap.length());
                        rebound(&mut b.v, n, drive, 0.32);
                    }
                }
                for wall in &self.walls {
                    let reach = wall.half.x + wall.half.y + RADIUS;
                    if (next - wall.centre).xz().length_squared() < reach * reach
                        && let Some((n, depth)) = knock::into(wall, next, RADIUS)
                    {
                        next += n * depth;
                        rebound(&mut b.v, n, Vec3::ZERO, 0.4);
                    }
                }
                // A bag that meets someone gives them what it was carrying.
                let met = self.near().iter().copied().find(|&(who, at)| {
                    feed.data.people[who].machine.is_none()
                        && !crate::tumble::floored(feed, who)
                        && (next - at).xz().length() < hand::TORSO + RADIUS * 0.5
                        && next.y < at.y + hand::TALL
                        && next.y > at.y
                });
                if let Some((who, at)) = met {
                    let flat = b.v.with_y(0.);
                    if flat.length() > 0.5 {
                        let dv = flat * 1.3 * knock::LOAD / (knock::LOAD + crate::tumble::mass(feed, who));
                        let hard = crate::tumble::would_fall(feed, who, dv);
                        crate::tumble::push(feed, who, dv, self.pos);
                        if dv.length() > 0.5 {
                            self.struck(feed, who, hard, at);
                        }
                    }
                    let n = (next - at).with_y(0.).normalize_or(Vec3::X);
                    next = (at + n * (hand::TORSO + RADIUS * 0.5)).with_y(next.y);
                    b.v = n * 0.3 + Vec3::Y * b.v.y.min(0.);
                }
                let mut floor = ground(feed, next);
                if floor.y <= water::LEVEL + 0.1 {
                    next = b.p.with_y(next.y);
                    floor = ground(feed, b.p);
                    b.v = b.v.with_y(0.) * -0.35 + Vec3::Y * b.v.y;
                }
                b.p = next;
                let spin = Vec3::Y.cross(b.v) * (h * 1.8);
                b.rot = (Quat::from_scaled_axis(spin) * b.rot).normalize();
                if b.p.y <= floor.y + HEIGHT {
                    b.p.y = floor.y + HEIGHT;
                    let n = floor_normal(feed, floor);
                    b.rest = skid(&mut b.v, n);
                    let up = b.rot * Vec3::Y;
                    let flat = Quat::from_rotation_arc(up, n * up.dot(n).signum());
                    b.rot = Quat::IDENTITY.slerp(flat, if b.rest { 1. } else { 14. * h }) * b.rot;
                    if b.rest {
                        break;
                    }
                }
            }
        }
        self.pile.fallen = bags;
    }

    /// Where one of the pile's bags is drawn. Four places for bags that
    /// have been taken; a fifth for the next one waiting at the bay.
    pub(super) fn pile_shown(&self, feed: &Feed, slot: usize) -> Option<(Vec3, Quat)> {
        let n = self.pile_up(feed);
        let lean = |j: usize| self.body * Quat::from_rotation_y([0.14, -0.2, 0.09, -0.12, 0.][j.min(4)]);
        if slot == SLOTS {
            let top = self.pile_at(feed, n.min(SLOTS - 1));
            let bay = self.depot_pad + Vec3::Y * 0.28;
            return if let Some(t) = self.pile.lift {
                Some((t.cargo(self, bay), Quat::from_rotation_y(self.yaw)))
            } else if self.pile.asked > 0. {
                Some((top, lean(n)))
            } else {
                // The next bag stands in the bay while there is room on top.
                (self.active
                    && feed.view.rover_loaded
                    && feed.view.rover_meal.is_none()
                    && self.spill.is_none()
                    && feed.view.rover_pile < PILE
                    && self.pile.fallen.is_empty()
                    && feed.view.salt_stops[self.stop].available > 0
                    && self.pos.distance(self.depot_pad) < 9.)
                    .then(|| (bay, Quat::from_rotation_y(self.yaw)))
            };
        }
        if slot < n && slot + 1 == n && self.lift.as_ref().is_some_and(|l| l.unload) {
            // The main sack mesh travels with the claw. Fill its old seat.
            return Some((self.tray(), self.body));
        }
        if slot < n {
            return Some((self.pile_at(feed, slot), lean(slot)));
        }
        let mut k = slot - n;
        if let Some((from, rot, t)) = self.pile.back {
            if k == 0 {
                return Some((t.cargo(self, from), rot.slerp(lean(n), t.turn(self, from))));
            }
            k -= 1;
        }
        self.pile.fallen.get(k).map(|b| (b.p, b.rot))
    }
}

#[cfg(test)]
pub(super) fn piled(bags: u8) -> (Feed, Rover) {
    let mut sim = sim_core::Sim::new(42, sim_core::VILLAGE);
    let station = sim.salt_stops()[0].station;
    assert!(sim.rover_transfer(station, false));
    for _ in 0..bags {
        assert!(sim.rover_pile_take(station), "the depot has bags to pile");
    }
    let feed = Feed::from_sim(42, sim, 740);
    let mut r = Rover::default();
    r.start(&feed);
    assert_eq!(r.pile_up(&feed), usize::from(bags));
    (feed, r)
}

#[cfg(test)]
fn drive(r: &mut Rover, feed: &Feed, key: Option<KeyCode>, seconds: f32) {
    let mut held = ButtonInput::default();
    if let Some(k) = key {
        held.press(k);
        held.clear_just_pressed(k);
    }
    for _ in 0..(seconds * 60.) as usize {
        r.frame(feed, &held, 1. / 60.);
    }
}

#[test]
fn a_pile_rides_a_gentle_start_and_sheds_under_the_brake() {
    use KeyCode::*;
    let (feed, mut r) = piled(3);
    // Pulling away is within what sacking grips.
    drive(&mut r, &feed, Some(KeyW), 0.6);
    assert!(r.speed > 1.5 && r.pile.fallen.is_empty(), "{} m/s", r.speed);
    assert_eq!(r.pile_up(&feed), 3);
    // Standing on the brake at speed is not: the top goes first.
    drive(&mut r, &feed, Some(KeyW), 1.2);
    let fast = r.speed;
    drive(&mut r, &feed, Some(Space), 0.5);
    assert!(fast > 3. && !r.pile.fallen.is_empty(), "{fast} m/s and nothing fell");
    // They land ahead of the bot, since that is the way they were going.
    drive(&mut r, &feed, Some(Space), 2.5);
    let ahead = Quat::from_rotation_y(r.yaw) * Vec3::NEG_Z;
    assert!(r.pile.fallen.iter().all(|b| b.rest), "every bag comes to rest");
    assert!(r.pile.fallen.iter().any(|b| (b.p - r.pos).dot(ahead) > 0.));
    assert_eq!(r.pile_up(&feed) + r.pile.fallen.len(), 3, "no bag is made or lost");
}

#[cfg(test)]
fn until(feed: &mut Feed, done: impl Fn(&Feed) -> bool) {
    for _ in 0..500 {
        feed.refresh();
        if done(feed) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("the island never answered");
}

#[test]
fn e_piles_a_bag_on_puts_a_fallen_one_back_and_leaves_the_rest_to_the_island() {
    use KeyCode::*;
    let mut feed = Feed::from_sim(42, sim_core::Sim::new(42, sim_core::VILLAGE), 740);
    let mut r = Rover::default();
    r.start(&feed);
    let stock = feed.view.salt_stops[r.stop].available;
    assert!(stock >= 3, "the depot opens with salt to carry");
    let press = |r: &mut Rover, feed: &Feed, k: KeyCode| {
        let mut keys = ButtonInput::default();
        keys.press(k);
        r.frame(feed, &keys, 1. / 60.);
    };
    // The first E loads the tray; with a bag aboard the next two pile on.
    press(&mut r, &feed, KeyE);
    r.complete_lift(&feed);
    until(&mut feed, |f| f.view.rover_loaded);
    for bags in 1..=2 {
        assert!(r.pile_can_take(&feed), "bag {bags}: {:?}", r.pile_instruction(&feed));
        assert!(r.keys(&feed).iter().any(|(key, does, lit)| *key == "E" && *lit && does.contains("Pile")));
        press(&mut r, &feed, KeyE);
        assert!(r.pile_working());
        r.complete_lift(&feed);
        until(&mut feed, |f| f.view.rover_pile == bags);
        drive(&mut r, &feed, None, 0.1);
    }
    assert_eq!(feed.view.salt_stops[r.stop].available + 3, stock);
    assert_eq!(r.pile_aboard(&feed), 3);
    // Flat out and onto the brake: both come off.
    drive(&mut r, &feed, Some(KeyW), 1.6);
    drive(&mut r, &feed, Some(Space), 3.);
    assert_eq!(r.pile.fallen.len(), 2, "{:?}", r.pile.off);
    assert!(r.pile_instruction(&feed).unwrap().contains("in the road"));
    // Roll up to the nearer one and put it back.
    let near = r.pile.fallen.iter().map(|b| b.p).min_by(|a, b| a.distance(r.pos).total_cmp(&b.distance(r.pos))).unwrap();
    r.pos = ground(&feed, near - (near - r.pos).normalize() * 1.2);
    drive(&mut r, &feed, None, 0.1);
    assert!(r.pile_can_pick(&feed).is_some());
    press(&mut r, &feed, KeyE);
    r.complete_lift(&feed);
    assert_eq!((r.pile_up(&feed), r.pile.fallen.len()), (1, 1));
    // Leaving the wheel leaves the other where it lies: it goes back on
    // the depot shelf, and the bot keeps what is on it.
    r.pile_leave(&feed);
    until(&mut feed, |f| f.view.rover_pile == 1);
    assert_eq!(feed.view.salt_stops[r.stop].available + 2, stock);
    assert!(r.pile.fallen.is_empty() && r.pile_aboard(&feed) == 2);
}

#[test]
fn low_range_carries_a_full_pile_with_the_throttle_held() {
    let (feed, mut r) = piled(PILE);
    // The same hand that sheds a pile in high: throttle held, then the
    // brake. From a crawl the stop is over before a bag has slid off.
    assert!(r.throw_lever(&feed));
    drive(&mut r, &feed, None, 0.6);
    drive(&mut r, &feed, Some(KeyCode::KeyW), 4.);
    drive(&mut r, &feed, Some(KeyCode::Space), 2.);
    assert!(r.velocity().length() < 0.1);
    assert!(r.pile.fallen.is_empty() && r.pile_up(&feed) == SLOTS, "{:?}", r.pile.off);
    // In high the same hand loses bags.
    let (feed, mut r) = piled(PILE);
    drive(&mut r, &feed, Some(KeyCode::KeyW), 4.);
    drive(&mut r, &feed, Some(KeyCode::Space), 2.);
    assert!(!r.pile.fallen.is_empty(), "high onto the brake sheds: {:?}", r.pile.off);
}

#[test]
fn a_slow_pile_gets_there_whole() {
    let (feed, mut r) = piled(PILE);
    // Feather the throttle: a moment on, a moment off, never fast.
    for _ in 0..6 {
        drive(&mut r, &feed, Some(KeyCode::KeyW), 0.45);
        drive(&mut r, &feed, None, 0.4);
    }
    assert!(r.pile.fallen.is_empty() && r.pile_up(&feed) == SLOTS, "{:?}", r.pile.off);
}
