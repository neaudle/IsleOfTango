//! The arm, worked directly. The claw goes where the pointer is, as far out
//! as the arm is run (R out, F in); the left button shuts the jaws and the
//! right one opens them. Whatever the jaws shut on is held: the cargo, which
//! then swings, falls and lands where it is let go, or the ground itself,
//! which the arm can haul the chassis towards. Stock only changes when a
//! bag leaves its pad or comes to rest on one.
pub(super) mod assist;
pub(super) mod loose;
pub(super) mod clearance;
use super::gestures::Sign;
use super::*;

pub(super) const SHOULDER: Vec3 = Vec3::new(0., 0.64, -0.34);
const REST: Vec3 = Vec3::new(0., 0.98, -0.72);
/// How near the jaws must be to what they shut on.
pub(super) const GRAB: f32 = 0.42;
const SHORT: f32 = 0.35;
/// The arm cannot haul the chassis onto its own claw.
const TOE: f32 = 0.75;
/// A bag that comes to rest this near the middle of a shop's pad is delivered.
pub(super) const PAD: f32 = 0.9;
/// A plate let go this near someone is theirs to take.
pub(super) const HANDS: f32 = 1.1;
/// The cargo hangs this far under the wrist.
pub(super) const HANG: f32 = 0.17;

/// What the player's hand on the mouse did since the last frame.
#[derive(Default)]
pub(super) struct Pointer {
    pub ray: Option<Ray3d>,
    pub close: bool,
    pub open: bool,
    pub look: bool,
    pub delta: Vec2,
}

#[derive(Clone, Copy, PartialEq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub(super) enum Hold {
    Cargo,
    Find { half: f32, turn: Quat, start: f32 },
    /// A board for a shed wall (`mend`).
    Board,
    Ground(Vec3),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Source {
    Pad,
    Tray,
    Ground,
}

/// A person, to the arm: a column this wide and this tall.
pub(super) const TORSO: f32 = 0.3;
pub(super) const TALL: f32 = 1.7;
/// What the arm itself weighs at the claw, kilograms.
const ARM: f32 = 6.;

#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct Hand {
    /// How far the arm is run out from the shoulder.
    pub ext: f32,
    /// Where the claw is asked to be and where it is, in the body's frame.
    aim: Vec3,
    pub(super) trim_motion: Option<Vec2>,
    stroke: f32,
    /// Extra height above the bare tray occupied by stacked cargo.
    stack: f32,
    /// Payload supported by the automatic hoist this frame, in kg.
    pub(super) hoisted: f32,
    tip: Vec3,
    vel: Vec3,
    /// The claw in the world last frame, and how fast it is travelling.
    last: Option<Vec3>,
    pub(super) swing: Vec3,
    pub shut: bool,
    pub hold: Option<Hold>,
    /// Cargo in flight or sliding along the ground.
    pub fall: Option<(Vec3, Vec3)>,
    pub loose_rotation: Quat,
    /// Cargo put where it was wanted, until the island has counted it.
    pub sent: Option<(Vec3, f32)>,
    /// Cargo taken off a pad, until the island has counted it.
    wait: f32,
    #[serde(skip)]
    strokes: super::gestures::Strokes,
    #[serde(skip)]
    pub note: Option<(&'static str, f32)>,
}

impl Default for Hand {
    fn default() -> Self {
        Self {
            ext: 1.3,
            aim: REST,
            trim_motion: None,
            stroke: 0.,
            stack: 0.,
            hoisted: 0.,
            tip: REST,
            vel: Vec3::ZERO,
            last: None,
            swing: Vec3::ZERO,
            shut: false,
            hold: None,
            fall: None,
            loose_rotation: Quat::IDENTITY,
            sent: None,
            wait: 0.,
            strokes: default(),
            note: None,
        }
    }
}

/// The arm run right out, for a rig.
pub(super) const REACH_ARM: f32 = REACH;

impl Hand {
    /// Send the claw somewhere without a pointer, for a rig.
    pub(super) fn stage_aim(&mut self, local: Vec3) {
        self.aim = local;
    }

    /// Nothing in the jaws, in the air or being counted.
    pub fn idle(&self) -> bool {
        self.hold.is_none() && self.fall.is_none() && self.sent.is_none()
    }

    pub fn carrying(&self) -> bool {
        self.hold == Some(Hold::Cargo)
    }

    pub fn weighted(&self) -> bool {
        matches!(self.hold, Some(Hold::Find { .. } | Hold::Cargo))
    }

    pub fn planted(&self) -> bool {
        matches!(self.hold, Some(Hold::Ground(_)))
    }
}

impl Rover {
    pub fn point(&mut self, ray: Option<Ray3d>, close: bool, open: bool, look: bool, delta: Vec2) {
        let p = &mut self.pointer;
        p.ray = ray;
        p.close |= close;
        p.open |= open;
        p.look = look;
        p.delta += delta;
    }

    pub(super) fn to_world(&self, local: Vec3) -> Vec3 {
        self.seat() + self.body * local
    }

    pub(super) fn to_local(&self, world: Vec3) -> Vec3 {
        self.body.inverse() * (world - self.seat())
    }

    /// The wrist, in the world.
    pub(super) fn claw(&self) -> Vec3 {
        // The suspension can settle again after the arm has hauled us.
        // A planted jaw stays on the ground through that last body roll.
        match self.hand.hold {
            Some(Hold::Ground(anchor)) => anchor,
            _ => self.to_world(self.hand.tip),
        }
    }

    /// Where held, falling or just-delivered cargo is.
    pub(super) fn cargo_shown(&self) -> Option<Vec3> {
        let h = &self.hand;
        h.fall
            .map(|(p, _)| p)
            .or(h.sent.map(|(p, _)| p))
            .or(h.carrying().then(|| self.claw() - Vec3::Y * HANG))
            .or_else(|| (h.wait > 0. && self.spill.is_none()).then(|| self.tray()))
    }

    /// The pointer sees the body itself. The wider berth the moving
    /// jaws need belongs in swing_to_aim. Treating it as opaque hides
    /// a bag just beside the wheels and the pad in front of the nose.
    fn solid(&self, feed: &Feed, p: Vec3) -> bool {
        let l = self.to_local(p);
        // A shed wall stops the claw; a board held across a gap stops at
        // the gap as well.
        let board = self.hand.hold == Some(Hold::Board);
        p.y < ground(feed, p).y + self.clearance()
            || (l.x.abs() < 0.39 && l.z.abs() < 0.54 && l.y < 0.67)
            || (self.hand.stack > 0. && l.x.abs() < 0.24 && (l.z - 0.18).abs() < 0.28
                && l.y < 0.96 + self.hand.stack)
            || crate::shed::hit(feed, p, if board { 0.12 } else { 0.04 }, board).is_some()
    }

    fn lifted(&self, feed: &Feed, p: Vec3) -> Vec3 {
        p.with_y(p.y.max(ground(feed, p).y + self.clearance()))
    }

    /// The wrist stays this far off the ground: a held load hangs under it.
    fn clearance(&self) -> f32 {
        match self.hand.hold {
            Some(Hold::Cargo) => 0.4,
            Some(Hold::Find { half, .. }) => half + HANG,
            Some(Hold::Board) => 0.22,
            _ => 0.06,
        }
    }

    /// Where along the pointer's line the claw can be: the first thing the
    /// line meets inside the arm's reach, or the far side of that reach.
    pub(super) fn reach_point(&self, feed: &Feed, ray: Ray3d) -> Vec3 {
        let s = self.to_world(SHOULDER);
        let ext = self.hand.ext;
        let (o, d) = (ray.origin, *ray.direction);
        // In chase view the tray can lie directly across the sightline
        // to the pad. Compare the cursor with both visible supports, then
        // allow for the height of the load above the chosen one.
        let miss = |at: Vec3| {
            let offset = at - o;
            (offset - d * offset.dot(d).max(0.)).length()
        };
        let target = if let Some(Hold::Find { half, .. }) = self.hand.hold {
            let tray = self.tray();
            let pad = self.depot_pad + Vec3::Y * 0.12;
            if self.at_bay() && miss(pad) < miss(tray) {
                (miss(pad) < 0.35).then_some(pad + Vec3::Y * half)
            } else {
                (miss(tray) < 0.25).then_some(tray + self.body * Vec3::Y * (half - 0.08))
            }
        } else if self.hand.stack > 0. {
            // Aim through the visible top bag rather than its near edge.
            Some(self.stack_top(feed)).filter(|&top| miss(top) < 0.24)
        } else {
            self.find_aim(feed).filter(|&center| miss(center) < 0.25)
        };
        if let Some(center) = target {
            let wrist = center + Vec3::Y * HANG;
            if wrist.distance(s) <= ext {
                return wrist;
            }
        }
        let b = d.dot(o - s);
        let disc = b * b - (o - s).length_squared() + ext * ext;
        if disc <= 0. || disc.sqrt() - b <= 0. {
            // Pointing past the arm's reach: as far that way as it goes.
            let nearest = o + d * (-b).max(0.);
            let way = (nearest - s).try_normalize().unwrap_or(self.body * Vec3::NEG_Z);
            return self.lifted(feed, s + way * ext);
        }
        let (t0, t1) = ((-b - disc.sqrt()).max(0.), disc.sqrt() - b);
        let n = ((t1 - t0) / 0.05).ceil().max(1.) as usize;
        let mut free = t0;
        for i in 0..=n {
            let t = t0 + (t1 - t0) * i as f32 / n as f32;
            if self.solid(feed, o + d * t) {
                return self.lifted(feed, o + d * free);
            }
            free = t;
        }
        o + d * t1
    }

    /// The tray slot in the inventory represents the next bag off the
    /// stack. Aim at its physical position, including any sideways slide.
    fn stack_top(&self, feed: &Feed) -> Vec3 {
        self.pile_up(feed).checked_sub(1)
            .and_then(|i| self.pile_shown(feed, i))
            .map_or_else(|| self.tray(), |(p, _)| p)
    }

    /// The cargo the jaws could shut on, and where it lies.
    pub(super) fn cargo_free(&self, feed: &Feed) -> Option<(Vec3, Source)> {
        if !self.hand.idle() {
            return None;
        }
        if let Some(p) = self.spill {
            return Some((p + Vec3::Y * 0.16, Source::Ground));
        }
        let f = &feed.view;
        if f.rover_meal.is_some() || f.rover_loaded || self.hand.wait > 0. {
            return Some((self.stack_top(feed), Source::Tray));
        }
        (self.ready(feed) && self.pos.distance(self.target(feed)) <= REACH + 1.2)
            .then(|| (self.pad_bag(feed), Source::Pad))
    }

    /// Where a held load would be wanted if let go here.
    pub(super) fn drop_spot(&self, feed: &Feed) -> Option<&'static str> {
        if matches!(self.hand.hold, Some(Hold::Find { .. })) {
            return self.find_drop_spot();
        }
        if !self.hand.carrying() {
            return None;
        }
        let at = self.claw() - Vec3::Y * HANG;
        let f = &feed.view;
        if f.rover_meal.is_some() {
            if (at - self.target(feed)).xz().length() < HANDS {
                return Some("hand it over");
            }
        } else if self.hands_out(feed).is_some_and(|(_, hands)| (at - hands).xz().length() < HANDS) {
            return Some("hand it over");
        } else if (at - dock(feed, f.salt_stops[self.stop].station)).xz().length() < PAD {
            return Some("drop it on the pad");
        }
        if self.pile_up(feed) > 0 {
            return ((at - self.stack_top(feed)).xz().length() < 0.24).then_some("put it back on top");
        }
        let l = self.to_local(at);
        (l.x.abs() < 0.4 && (l.z - 0.18).abs() < 0.52).then_some("set it in the tray")
    }

    fn release(&mut self, feed: &Feed, throw: Vec3) {
        let at = self.claw() - Vec3::Y * HANG;
        self.hand.hold = None;
        self.hand.strokes = default();
        if feed.view.rover_meal.is_some() && (at - self.target(feed)).xz().length() < HANDS {
            // Held up to them: whether they take it is theirs to say.
            self.plate_finish(feed);
            self.hand.sent = Some((at, 1.5));
        } else if self.hands_out(feed).is_some_and(|(_, hands)| (at - hands).xz().length() < HANDS) {
            // Held out to whoever came out for it: straight into their arms.
            self.finish(feed, true);
            self.handed_over();
            self.hand.sent = Some((at, 1.5));
        } else {
            self.launch(at, throw);
        }
    }

    /// Stop work, as on parking or being carried off: a held load goes
    /// back in the tray. Finish a throw even if the driver leaves midair.
    pub(super) fn let_go(&mut self, feed: &Feed) {
        self.hand.hold = None;
        self.hand.shut = false;
        if self.hand.fall.is_some() {
            self.loose_step(feed, 2.);
        }
        // Bound the work on long slopes.
        if let Some((at, _)) = self.hand.fall.take() {
            self.landed(feed, ground(feed, at));
        }
    }

    fn landed(&mut self, feed: &Feed, at: Vec3) {
        let f = &feed.view;
        if f.rover_meal.is_some() {
            self.plate_lost(feed);
            return;
        }
        if !f.rover_loaded && self.hand.wait <= 0. {
            return;
        }
        let stop = f.salt_stops[self.stop];
        if f.rover_loaded && stop.space && at.distance(dock(feed, stop.station)) < PAD {
            self.finish(feed, true);
            self.hand.sent = Some((at + Vec3::Y * 0.16, 1.5));
        } else {
            self.spill = Some(at);
        }
    }

    /// What the island has made of the last pick-up and the last set-down.
    fn counted(&mut self, feed: &Feed, dt: f32) {
        let f = &feed.view;
        let aboard = f.rover_loaded || f.rover_meal.is_some();
        let h = &mut self.hand;
        if h.wait > 0. {
            h.wait = if aboard { 0. } else { h.wait - dt };
            if h.wait < 0. {
                // The crew had the last bag first: nothing was ever lifted.
                h.wait = 0.;
                h.fall = None;
                if h.carrying() {
                    h.hold = None;
                }
                self.spill = None;
            }
        }
        if let Some((at, left)) = &mut self.hand.sent {
            *left -= dt;
            if !aboard {
                self.hand.sent = None;
            } else if *left <= 0. {
                // The shelf filled on the way down: the bag is still ours.
                let at = *at;
                self.hand.sent = None;
                if f.rover_loaded {
                    self.spill = Some(ground(feed, at));
                }
            }
        }
        if let Some((_, left)) = &mut self.hand.note {
            *left -= dt;
            if *left <= 0. {
                self.hand.note = None;
            }
        }
    }

    /// One frame of the arm. Returns a sign the arm has just made.
    pub(super) fn hand_step(&mut self, feed: &Feed, keys: &ButtonInput<KeyCode>, dt: f32) -> Option<Sign> {
        let p = std::mem::take(&mut self.pointer);
        self.cam_look(p.look.then_some(p.delta), dt);
        self.counted(feed, dt);
        self.loose_step(feed, dt);
        self.hand.hoisted = 0.;
        if self.assisting() {
            return None;
        }
        let free = feed.view.rover_grounded.is_none()
            && feed.view.rover_bench.is_none()
            && feed.view.rover_kit.fitting.is_none();
        self.hand.stack = self.pile_height(feed);
        let held = |k| u8::from(keys.pressed(k)) as f32;
        let run = if free { held(KeyCode::KeyR) - held(KeyCode::KeyF) } else { 0. };
        if let Some(Hold::Ground(anchor)) = self.hand.hold {
            self.haul(feed, anchor, run, dt);
            if p.open || !free {
                self.hand.hold = None;
                self.hand.shut = false;
            }
            return None;
        }
        self.hand.ext = (self.hand.ext + run * 1.1 * dt).clamp(SHORT, REACH);
        let height = if free { held(KeyCode::KeyT) - held(KeyCode::KeyG) } else { 0. };
        if height != 0. {
            self.hand.trim(height, dt);
            self.hand.aim = self.to_local(self.lifted(feed, self.to_world(self.hand.aim)));
        } else {
            self.hand.stroke = 0.;
            // A stationary pointer still supplies a ray every frame, even
            // while the camera moves. Wait for deliberate mouse motion.
            if let Some(motion) = &mut self.hand.trim_motion {
                if !p.look && p.ray.is_some() {
                    *motion += p.delta;
                }
                if motion.length() > 4. || run != 0. || !free {
                    self.hand.trim_motion = None;
                }
            }
            if let Some(ray) = p.ray.filter(|_| !p.look && free && self.hand.trim_motion.is_none()) {
                self.hand.aim = self.to_local(self.reach_point(feed, ray));
            } else if run != 0. {
                let way = (self.hand.aim - SHOULDER).try_normalize().unwrap_or(Vec3::NEG_Z);
                self.hand.aim = self.to_local(self.lifted(feed, self.to_world(SHOULDER + way * self.hand.ext)));
            }
        }
        self.hand.swing_to_aim(dt);
        // Preserve the exact deck/side constraint in body coordinates.
        // A round trip through world space loses precision at the boundary.
        let tip = self.claw();
        let lifted = self.lifted(feed, tip);
        if lifted.y > tip.y {
            self.hand.tip = self.to_local(lifted);
            self.hand.keep_outside();
        }
        let world = self.claw();
        if let Some(last) = self.hand.last
            && dt > 0.
        {
            // Set down somewhere else entirely, the claw did not fly there.
            let moved = (world - last) / dt;
            self.hand.swing = if moved.length() > 25. { Vec3::ZERO } else { self.hand.swing.lerp(moved, 0.5) };
        }
        self.hand.last = Some(world);
        let world = self.prod(feed, world);
        if !free {
            return None;
        }
        if p.close {
            self.hand.shut = true;
            if self.hand.hold.is_none() {
                self.grip(feed, world);
            }
        }
        if p.open {
            self.hand.shut = false;
            if self.hand.carrying() {
                self.release(feed, self.hand.swing);
            } else if matches!(self.hand.hold, Some(Hold::Find { .. })) {
                self.release_find(feed);
            } else if self.hand.hold == Some(Hold::Board) {
                // Back on the stack.
                self.hand.hold = None;
                self.board_drop();
            }
        }
        if self.hand.hold.is_some() || p.ray.is_none() {
            return None;
        }
        self.hand.strokes.read(self.hand.tip, dt)
    }

    /// People are solid to the arm. The claw stops at them, and they feel
    /// it by how fast it came and what it was carrying: a touch makes them
    /// look round, a swung bag makes them step.
    fn prod(&mut self, feed: &Feed, mut world: Vec3) -> Vec3 {
        for (who, at) in self.near().to_vec() {
            if feed.data.people[who].machine.is_some() || crate::tumble::floored(feed, who) {
                continue;
            }
            let gap = (world - at).with_y(0.);
            let dist = gap.length();
            if dist >= TORSO || world.y > at.y + TALL || world.y < at.y {
                continue;
            }
            let n = if dist > 1e-3 { gap / dist } else { self.body * Vec3::Z };
            let closing = -self.hand.swing.dot(n);
            // A plate held out is offered, not swung.
            let offering = self.hand.carrying() && feed.view.rover_meal.is_some();
            if closing > 0.3 && !offering {
                let weight = ARM + if self.hand.weighted() { knock::LOAD } else { 0. };
                let dv = -n * 1.3 * closing * weight / (weight + crate::tumble::mass(feed, who));
                let hard = crate::tumble::would_fall(feed, who, dv);
                crate::tumble::push(feed, who, dv, self.pos);
                if dv.length() > 0.6 {
                    self.struck(feed, who, hard, at);
                }
            }
            world = (at + n * TORSO).with_y(world.y);
            // A person can press the jaws back against the hull.
            let local = self.to_local(world);
            if self.hand.obstructed(local) {
                world = self.to_world(self.hand.tip);
            } else {
                self.hand.tip = local;
            }
            self.hand.vel = Vec3::ZERO;
        }
        world
    }

    fn grip(&mut self, feed: &Feed, world: Vec3) {
        if self.find_grip(feed) || self.board_grip(feed, world) {
            self.hand.vel = Vec3::ZERO;
            return;
        }
        if let Some((at, source)) = self.cargo_free(feed)
            && at.distance(world) < GRAB
        {
            match source {
                Source::Ground => self.spill = None,
                Source::Tray => {}
                Source::Pad => {
                    // Ours from the moment it leaves the pad.
                    self.finish(feed, false);
                    self.hand.wait = 4.;
                }
            }
            self.hand.hold = Some(Hold::Cargo);
            self.hand.vel = Vec3::ZERO;
            return;
        }
        let floor = ground(feed, world);
        if world.y <= floor.y + 0.14 && self.velocity().length() < 1.5 && self.clear(floor) {
            self.hand.hold = Some(Hold::Ground(floor + Vec3::Y * 0.06));
        }
    }

    /// The claw has the ground: running the arm in or out moves the chassis.
    fn haul(&mut self, feed: &Feed, anchor: Vec3, run: f32, dt: f32) {
        let gap = (anchor - self.pos).with_y(0.);
        let dist = gap.length();
        let way = gap.normalize_or_zero();
        if run != 0. && self.lift.is_none() {
            let step = way * (-run * 0.8 * dt);
            let next = ground(feed, self.pos + step);
            let then = (anchor - next).with_y(0.).length();
            let fits = if run < 0. { then >= TOE } else { then <= REACH - 0.1 };
            if fits && !self.hand.obstructed(self.to_local(anchor - (next - self.pos)))
                && self.clear(next) && (next.y - self.pos.y).abs() <= step.length() * 1.15 + 0.01 {
                let forward = Quat::from_rotation_y(self.yaw) * Vec3::NEG_Z;
                self.wheel -= step.dot(forward) / 0.19;
                self.pos = next;
                self.set_velocity(Vec3::ZERO);
                self.slipping = false;
                self.blocked = false;
            }
        }
        let _ = dist;
        self.hand.vel = Vec3::ZERO;
        self.hand.tip = self.to_local(anchor);
        self.hand.aim = self.hand.tip;
        self.hand.last = Some(anchor);
        self.hand.ext = (anchor - self.to_world(SHOULDER)).length().clamp(SHORT, REACH);
        if self.hand.obstructed(self.hand.tip) || anchor.distance(self.to_world(SHOULDER)) > REACH + 0.25 {
            self.hand.keep_outside();
            // Driven off against it: the jaws drag free.
            self.hand.hold = None;
            self.hand.shut = false;
            self.hand.note = Some(("The claw tore loose.", 3.));
        }
    }

    /// The line under the task card while the arm has something to say.
    pub(super) fn hand_instruction(&self, feed: &Feed) -> Option<String> {
        if self.lift.is_some() {
            return None;
        }
        if self.hand.planted() {
            return Some("Claw planted · hold F to haul in, R to push off · right-click lets go".into());
        }
        if self.hand.carrying() {
            let plate = feed.view.rover_meal.is_some() || self.plating(feed);
            return Some(match self.drop_spot(feed) {
                Some(does) => format!("Right-click to {does}"),
                None if plate => "Carrying the plate · keep it level · right-click lets go".into(),
                None => "Carrying the bag · right-click lets go, even mid-swing".into(),
            });
        }
        self.hand.note.map(|(note, _)| note.into())
    }
}

#[cfg(test)]
impl Rover {
    /// The pointer over a place in the world, seen from behind and above.
    pub(super) fn point_at(&mut self, at: Vec3, close: bool, open: bool) {
        let eye = self.pos + Quat::from_rotation_y(self.yaw) * Vec3::new(0., 3.2, 3.4);
        let ray = Ray3d::new(eye, Dir3::new(at - eye).unwrap());
        self.point(Some(ray), close, open, false, Vec2::ZERO);
    }
}

#[test]
#[ignore = "full island"]
fn claw_carries_throws_and_hauls() {
    let mut feed = Feed::from_sim(42, sim_core::Sim::new(42, sim_core::EVERYONE), 5060);
    let mut r = Rover::default();
    r.start(&feed);
    let idle = ButtonInput::<KeyCode>::default();
    let key = |k| {
        let mut keys = ButtonInput::default();
        keys.press(k);
        keys
    };
    let wait = |f: &mut Feed, done: &dyn std::ops::Fn(&Feed) -> bool| {
        for _ in 0..500 {
            f.refresh();
            if done(f) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("the island never answered");
    };
    let initial = feed.view.salt_stops[r.stop];
    // Run the arm right out and put the pointer on the bag at the depot.
    for _ in 0..30 {
        r.frame(&feed, &key(KeyCode::KeyR), 0.05);
    }
    assert_eq!(r.hand.ext, REACH);
    let bag = r.pad_bag(&feed);
    for _ in 0..20 {
        r.point_at(bag, false, false);
        r.frame(&feed, &idle, 0.05);
    }
    assert!(r.claw().distance(bag) < GRAB, "{} m off the bag", r.claw().distance(bag));
    assert!(r.keys(&feed).iter().any(|(key, _, lit)| *key == "Left click" && *lit));
    // Shutting the jaws beside nothing holds nothing; on the bag, the bag.
    r.point_at(bag, true, false);
    r.frame(&feed, &idle, 0.05);
    assert!(r.hand.carrying());
    wait(&mut feed, &|f| f.view.rover_loaded);
    assert_eq!(feed.view.salt_stops[r.stop].available + 1, initial.available);
    // Over the tray it is set down; let go anywhere else and it lies there.
    for _ in 0..40 {
        r.point_at(r.tray(), false, false);
        r.frame(&feed, &idle, 0.05);
    }
    assert_eq!(r.drop_spot(&feed), Some("set it in the tray"));
    r.point_at(r.tray(), false, true);
    for _ in 0..20 {
        r.frame(&feed, &idle, 0.05);
    }
    assert!(r.hand.idle() && r.spill.is_none() && feed.view.rover_loaded);
    assert_eq!(r.cargo_free(&feed).unwrap().1, Source::Tray);
    r.point_at(r.tray(), true, false);
    r.frame(&feed, &idle, 0.05);
    assert!(r.hand.carrying());
    let ahead = Quat::from_rotation_y(r.yaw) * Vec3::NEG_Z;
    let side = ground(&feed, r.pos + ahead * 1.2 + ahead.cross(Vec3::Y) * 1.3);
    for _ in 0..40 {
        r.point_at(side + Vec3::Y * 0.5, false, false);
        r.frame(&feed, &idle, 0.05);
    }
    r.point_at(side + Vec3::Y * 0.5, false, true);
    for _ in 0..20 {
        r.frame(&feed, &idle, 0.05);
    }
    let lying = r.spill.expect("a bag let go over the road lies in the road");
    assert!(lying.distance(side) < 0.9 && feed.view.rover_loaded);
    assert_eq!(feed.view.rover_deliveries, 0);
    // Pick it up off the road again.
    for _ in 0..20 {
        r.point_at(lying + Vec3::Y * 0.16, false, false);
        r.frame(&feed, &idle, 0.05);
    }
    r.point_at(lying + Vec3::Y * 0.16, true, false);
    r.frame(&feed, &idle, 0.05);
    assert!(r.hand.carrying() && r.spill.is_none());
    // Beside the shop, swing it out over the pad and let go: delivered.
    let pad = dock(&feed, feed.view.salt_stops[r.stop].station);
    r.pos = (0..16)
        .map(|i| ground(&feed, pad + Quat::from_rotation_y(i as f32 * 0.4) * Vec3::X * 1.5))
        .find(|p| r.clear(*p))
        .unwrap();
    let to = pad - r.pos;
    r.yaw = (-to.x).atan2(-to.z);
    r.frame(&feed, &idle, 0.05);
    for _ in 0..50 {
        r.point_at(pad + Vec3::Y * 0.4, false, false);
        r.frame(&feed, &idle, 0.05);
    }
    assert_eq!(r.drop_spot(&feed), Some("drop it on the pad"));
    r.point_at(pad + Vec3::Y * 0.4, false, true);
    for _ in 0..20 {
        r.frame(&feed, &idle, 0.05);
    }
    wait(&mut feed, &|f| !f.view.rover_loaded);
    r.frame(&feed, &idle, 0.05);
    assert!(r.hand.idle() && r.spill.is_none());
    assert_eq!(feed.view.salt_stops[r.stop].bags, initial.bags + 1);
    assert_eq!(feed.view.rover_deliveries, 1);
    // Bite the ground ahead and haul the chassis up to the claw.
    let from = r.pos;
    let ahead = Quat::from_rotation_y(r.yaw) * Vec3::NEG_Z;
    let bite = ground(&feed, r.pos - ahead * 0.2 + ahead.cross(Vec3::Y) * 1.7);
    for _ in 0..20 {
        r.point_at(bite, false, false);
        r.frame(&feed, &idle, 0.05);
    }
    r.point_at(bite, true, false);
    r.frame(&feed, &idle, 0.05);
    let Some(Hold::Ground(anchor)) = r.hand.hold else { panic!("no purchase at {bite:?}, claw {:?}", r.claw()) };
    for _ in 0..30 {
        r.frame(&feed, &key(KeyCode::KeyF), 0.05);
    }
    assert!(r.pos.distance(from) > 0.5, "hauled {} m", r.pos.distance(from));
    assert!(r.pos.distance(anchor) < from.distance(anchor));
    assert!((r.claw() - anchor).length() < 0.01);
    r.point(None, false, true, false, Vec2::ZERO);
    r.frame(&feed, &idle, 0.05);
    assert!(r.hand.hold.is_none() && !r.hand.shut);
}

#[test]
fn trim_a_depot_pickup_without_chasing_the_camera() {
    let feed = Feed::at(42, 740);
    let mut r = Rover::default();
    r.start(&feed);
    let idle = ButtonInput::default();
    let mut keys = ButtonInput::default();
    keys.press(KeyCode::KeyR);
    for _ in 0..24 {
        r.frame(&feed, &keys, 0.05);
    }
    let bag = r.pad_bag(&feed);
    for _ in 0..20 {
        r.point_at(bag, false, false);
        r.frame(&feed, &idle, 0.05);
    }
    let low = r.hand.tip;
    assert!(r.claw().distance(bag) < GRAB);
    keys.release(KeyCode::KeyR);
    keys.press(KeyCode::KeyT);
    for _ in 0..18 {
        r.point_at(bag, false, false);
        r.frame(&feed, &keys, 0.05);
    }
    for _ in 0..15 {
        r.point_at(bag, false, false);
        r.frame(&feed, &idle, 0.05);
    }
    assert!(r.hand.tip.y > low.y + 0.45, "{low:?} to {:?}", r.hand.tip);
    assert!(r.hand.tip.xz().distance(low.xz()) < 0.03);
    keys.release(KeyCode::KeyT);
    let raised = r.hand.tip.y;
    keys.press(KeyCode::KeyG);
    for _ in 0..20 {
        r.point_at(bag, false, false);
        r.frame(&feed, &keys, 0.05);
    }
    assert!(r.hand.tip.y < raised - 0.45);
    r.point_at(bag, true, false);
    r.frame(&feed, &idle, 0.05);
    assert!(r.hand.carrying(), "bag {bag:?}, wrist {:?}", r.claw());
    for _ in 0..40 {
        r.point_at(r.tray(), false, false);
        r.pointer.delta = Vec2::new(8., 0.);
        r.frame(&feed, &idle, 0.05);
    }
    assert_eq!(r.drop_spot(&feed), Some("set it in the tray"));
}
