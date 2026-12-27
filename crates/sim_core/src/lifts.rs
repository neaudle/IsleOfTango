//! A lift on the long roads.
//!
//! Each of the two big settlements keeps a couple of old pickups at the
//! place its far roads start from. Anyone grown who sets out from beside
//! one along a road longer than a good walk drives it instead, and leaves
//! it at the other end. Nothing is arranged beyond that. The island only
//! works out, from when the truck pulls away and where everyone on that
//! road has got to, whom it will come up behind and when.
//!
//! What happens there belongs to the two of them. The driver pulls up
//! just past anyone they have nothing against while there is room: one
//! seat in the cab for the old and the small, and the bed for as many as
//! will fit, which is more than it looks. The walker climbs over the
//! tailgate, or waves it on because the door is in sight, or because the
//! walk was the point, or because of who is driving. Whoever gets in
//! arrives when the truck does, which on the quarry road is two hours
//! sooner than their feet would have managed.
//!
//! One courtesy shapes the whole thing. At the far end of a road, someone
//! who came out from town does not take the last truck while others who
//! came out are still there: it is left for the last one down, who then
//! collects everybody who started walking.
//!
//! Wet ground gives way now and then, more readily the more there are
//! in the bed. Then the truck sits down to its axles and everyone in the
//! back gets down and pushes while the driver keeps the wheels turning;
//! a driver alone pushes alone, which takes a good deal longer. When it
//! comes out it comes out all at once, and somebody may go down after
//! it. The delivery bot's bumper counts as a shoulder (`rover_frees_truck`).
//!
//! What must stay true:
//! - A truck is parked in one place or driven by one resident on one
//!   stretch; a rider is in at most one truck.
//! - Nobody is moved who is not, at that minute, on foot on that stretch
//!   going that way; a walker who has gone by the time the truck gets
//!   there is simply not there.
//! - A lift changes when someone arrives and nothing else about their
//!   day. The picture (`sim_preview::lifts`) draws the same truck, stops
//!   and seats from what is written here and decides nothing.
use super::*;
use crate::dialogue::Line;
use std::fmt::Write;

mod soft;
pub use soft::*;
mod shed;
pub use shed::*;

pub const SYSTEM: &str = "lift";
/// A stretch shorter than this is walked, metres.
const LONG: f64 = 1200.;
/// What an old pickup makes of a gravel road, metres a minute.
const SPEED: f64 = 300.;
/// Runs the island keeps for the picture.
const KEPT: usize = 24;
/// Minutes to get in and pull away, and to stop and get everyone down.
pub const START: f64 = 0.4;
pub const PARK: f64 = 0.45;
/// How long the truck stands for someone climbing in, and for a word
/// through the window with someone who is not.
const BOARD: f64 = 0.8;
const WORD: f64 = 0.3;
/// The truck pulls up this far past whoever it stops for, metres.
const PAST: f64 = 4.5;
/// Room in the bed, in half places: a child takes one, most people two,
/// and anyone with a real tail three.
const BED: u32 = 17;
/// A walk shorter than this is not worth climbing over a tailgate for.
const NEAR: f64 = 4.;
/// Where the trucks are kept, and how many.
const STANDS: [(&str, usize); 2] = [("reach-market-walk", 2), ("bay-pier-walk", 2)];

/// How long getting down to push takes, and getting back in once it is
/// out, minutes.
pub const BOG_DOWN: f64 = 0.25;
pub const BOG_UP: f64 = 0.4;
/// How far it jumps forward when it comes out, metres.
pub const LURCH: f64 = 3.2;
/// A soft place is never this near either end of a road, metres.
const BOG_CLEAR: f64 = 150.;

/// A place in the road that may give way under a truck: how far along,
/// whether it is snow, and the odds against this drive's roll, which
/// rise with every body in the bed.
#[derive(Clone, Copy)]
struct Soft {
    frac: f64,
    snow: bool,
    roll: u64,
    odds: u64,
    each: u64,
    /// It is the bot that is down in it, and this truck stops for it.
    aid: Option<BotAid>,
}

/// How long a truck sits with this many shoulders against it, minutes.
fn bog_hold(hands: usize) -> f64 {
    1.8 + 7.2 / hands.max(1) as f64
}

/// The truck down to its axles in a soft place in the road. Whoever is
/// in the back gets down and pushes while the driver keeps the wheels
/// turning; a driver with nobody to push gets out and pushes alone.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bog {
    /// The minute it stops going forward, with its fraction.
    pub at: f64,
    /// How far along the stretch that is, and where it stands once out.
    pub frac: f64,
    pub pull: f64,
    /// How long it sits.
    pub hold: f64,
    /// Everyone with a shoulder to it, in the order they got in.
    pub hands: Vec<Id>,
    /// Snow rather than mud.
    #[serde(default)]
    pub snow: bool,
    /// Whoever goes down on their face when it comes out at last.
    #[serde(default)]
    pub sprawl: Option<Id>,
    /// The delivery bot put its bumper in.
    #[serde(default)]
    pub bot: bool,
    /// Not stuck at all: stopped short of the bot, which is.
    #[serde(default)]
    pub aid: Option<BotAid>,
    /// The bot got itself out before they could.
    #[serde(default)]
    pub left: bool,
    #[serde(default)]
    pub told: bool,
    #[serde(default)]
    pub out: bool,
}

impl Bog {
    /// Still in it at `t`, wheels turning or shoulders down.
    pub fn stuck(&self, t: f64) -> bool {
        t >= self.at && t < self.at + self.hold - BOG_UP
    }

    /// The driver is at the wheel unless there is nobody else to push.
    pub fn driven(&self, driver: Id) -> bool {
        !self.hands.contains(&driver)
    }

    /// Where pusher number `n` of `of` plants their feet, in the truck's
    /// frame, a long step behind what their hands are on: one alone at
    /// the middle of the tailgate, otherwise the two back corners first,
    /// then the rails along the sides of the bed, and the middle last.
    pub fn place(n: usize, _of: usize) -> [f64; 3] {
        match n {
            // Even alone at a corner: the middle is left for a bumper.
            0 => [-0.84, -3.5, 0.],
            1 => [0.84, -3.5, 0.],
            n if n >= 6 => [0., -3.55 - 0.7 * (n - 6) as f64, 0.],
            n => {
                let side = if n % 2 == 0 { -1. } else { 1. };
                [side * 1.3, -2.45 + 0.95 * ((n - 2) / 2) as f64, 0.]
            }
        }
    }
}

/// Why a lift did not happen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Why {
    /// Nearly there.
    Near,
    /// Out for the walk.
    Walk,
    /// Something between the two of them.
    Grudge,
    /// No room left in the back.
    Full,
}

/// What came of the truck coming up behind someone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Answer {
    Aboard,
    /// The truck stopped; the walker waved it on.
    WavedOn(Why),
    /// The driver did not stop.
    Passed(Why),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Met {
    /// The truck has not got there yet.
    #[default]
    Ahead,
    Done,
    /// The walker was no longer on the road.
    Gone,
}

/// One walker the truck comes up behind.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stop {
    pub who: Id,
    /// The minute the truck pulls up, with its fraction.
    pub at: f64,
    /// How far along the stretch the walker is then, and the truck.
    pub frac: f64,
    pub pull: f64,
    /// How long the truck stands.
    pub hold: f64,
    pub answer: Answer,
    /// When the walker set out and how long their feet would have taken.
    pub began: Minute,
    pub took: f64,
    /// 1 is the seat beside the driver, 2 and up are places in the bed.
    pub seat: u8,
    #[serde(default)]
    pub met: Met,
}

/// One drive along one stretch.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Run {
    pub serial: u32,
    pub truck: usize,
    pub driver: Id,
    pub from: Id,
    pub to: Id,
    pub start: Minute,
    pub end: Minute,
    /// Minutes the truck needs for the whole stretch with nobody on it.
    pub pace: f64,
    /// Which bay it left and which it will take.
    pub bays: [u8; 2],
    pub stops: Vec<Stop>,
    #[serde(default)]
    pub planned: bool,
    #[serde(default)]
    pub settled: bool,
    #[serde(default)]
    pub event: Option<u64>,
    #[serde(default)]
    pub bog: Option<Bog>,
    /// Part of the load going over the tailgate (`shed`).
    #[serde(default)]
    pub shed: Option<Shed>,
    /// Standing while somebody walks to a thing in the road.
    #[serde(default)]
    pub fetch: Option<Retrieve>,
}

/// Why a truck is standing in the road.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Halt {
    Stop(usize),
    Bog,
    Fetch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Truck {
    pub parked: Id,
    pub bay: u8,
    pub driver: Option<Id>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Lifts {
    #[serde(default)]
    made: bool,
    #[serde(default)]
    pub trucks: Vec<Truck>,
    #[serde(default)]
    pub recent: Vec<Run>,
    #[serde(default)]
    next: u32,
    /// Lifts given since the island began.
    #[serde(default)]
    pub given: u32,
    /// What each soft place has been through (`soft`).
    #[serde(default)]
    pub holes: Vec<SoftHole>,
    /// The delivery bot, down in one.
    #[serde(default)]
    pub mired: Option<Mired>,
    /// What has gone off the back of a truck and not been brought in
    /// (`shed`), and who is roping their loads down until when.
    #[serde(default)]
    pub fallen: Vec<Fallen>,
    #[serde(default)]
    fell: u32,
    #[serde(default)]
    tied: Vec<(Id, Minute)>,
    #[serde(skip)]
    spots: std::sync::OnceLock<Vec<SoftSpot>>,
}

impl Lifts {
    pub fn is_empty(&self) -> bool {
        !self.made
    }
}

/// What a body is doing about the truck.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// On foot, to or from it.
    Walking,
    /// Over the tailgate, or up into the cab.
    Climbing,
    Riding,
    /// Back over the tailgate.
    Down,
    /// Shoulder to a truck that is not going anywhere.
    Pushing,
    /// Face down in what the wheels left when it went.
    Sprawled,
    /// Standing by while others shove, with nothing to get hold of.
    Watching,
    /// Bent over something lying in the road.
    Fetching,
}

/// One instant of someone with a place in a truck.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LiftPose {
    pub person: Waypoint,
    pub facing: f64,
    pub phase: Phase,
    pub phase_t: f64,
    /// 0 the driver, 1 beside the driver, 2 and up in the bed.
    pub seat: u8,
    pub truck: Waypoint,
    pub heading: f64,
}

fn lerp(a: Waypoint, b: Waypoint, t: f64) -> Waypoint {
    let t = t.clamp(0., 1.);
    std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t)
}

fn toward(from: Waypoint, to: Waypoint, otherwise: f64) -> f64 {
    let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
    if dx.hypot(dy) < 1e-6 { otherwise } else { dy.atan2(dx) }
}

fn turn(from: f64, to: f64, t: f64) -> f64 {
    let d = to - from;
    from + d.sin().atan2(d.cos()) * t.clamp(0., 1.)
}

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

/// The first two into the bed stand behind the cab with their hands on
/// the roof rack; everyone after them sits on the boards.
pub fn stands(seat: u8) -> bool {
    seat == 2 || seat == 3
}

/// Where a place is in the truck: metres to the right of its middle,
/// forward of it, and above the ground (the seat for the cab, the boards
/// for whoever stands, the hips of whoever sits on them). The bed's
/// sitting places run back from the cab down both sides, then the middle.
pub fn seat_offset(seat: u8) -> [f64; 3] {
    match seat {
        0 => [-0.42, 0.95, 1.0],
        1 => [0.42, 0.95, 1.0],
        2 => [-0.44, -0.3, 0.74],
        3 => [0.44, -0.3, 0.74],
        n => {
            let k = n - 4;
            let row = f64::from(k / 2);
            let side = if k % 2 == 0 { -1. } else { 1. };
            if n < 10 {
                [side * 0.52, -0.95 - 0.5 * row, 0.78]
            } else {
                [side * 0.12, -1.2 - 0.5 * (row - 3.), 0.78]
            }
        }
    }
}

/// A point given in the truck's own frame, on the ground it stands on.
pub fn from_truck(truck: Waypoint, heading: f64, [right, forward, up]: [f64; 3]) -> Waypoint {
    let (sin, cos) = heading.sin_cos();
    [truck[0] + cos * forward + sin * right, truck[1] + sin * forward - cos * right, truck[2] + up]
}

/// Where a truck stands at a place, and the way it points.
pub fn bay(data: &Content, room: Id, slot: u8) -> (Waypoint, f64) {
    let parent = data.rooms[room].parent;
    let [x, y, z] = data.anchor(room);
    let far = parent != room && data.rooms[parent].outdoor && data.leg(room, parent).length() >= LONG;
    // At the far end of a road it stands beside the last of the road,
    // nose back the way it came; in town it stands in a row off the lane.
    if far {
        let heading = data.leg(room, parent).sample(0.002).1;
        let (sin, cos) = heading.sin_cos();
        let (along, across) = (6. + f64::from(slot) * 6.5, 4.2);
        ([x + cos * along + sin * across, y + sin * along - cos * across, z], heading)
    } else {
        let heading = data.yaw(room);
        let (sin, cos) = heading.sin_cos();
        let (along, across) = (-9. - f64::from(slot) * 3.4, 11.);
        ([x + cos * across - sin * along, y + sin * across + cos * along, z], heading + std::f64::consts::FRAC_PI_2)
    }
}

impl Run {
    /// Every place the truck stands, in the order it comes to them: when,
    /// for how long, where it pulls away from, and which stop it is.
    fn halts(&self) -> Vec<(f64, f64, f64, Halt)> {
        let mut all: Vec<_> = self.stops.iter().enumerate().filter(|(_, s)| s.hold > 0.).map(|(k, s)| (s.at, s.hold, s.pull, Halt::Stop(k))).collect();
        if let Some(b) = &self.bog {
            let k = all.iter().position(|h| h.0 >= b.at).unwrap_or(all.len());
            all.insert(k, (b.at, b.hold, b.pull, Halt::Bog));
        }
        if let Some(f) = &self.fetch {
            let k = all.iter().position(|h| h.0 >= f.at).unwrap_or(all.len());
            all.insert(k, (f.at, f.hold, f.pull, Halt::Fetch));
        }
        all
    }

    /// How far along the stretch the truck is, and which stop it is
    /// standing at if it is standing for somebody.
    pub fn frac_at(&self, t: f64) -> (f64, Option<usize>) {
        let (mut t0, mut f0) = (self.start as f64 + START, 0.);
        if t <= t0 {
            return (0., None);
        }
        for (at, hold, pull, k) in self.halts() {
            if t < at {
                return (f0 + (t - t0) / self.pace, None);
            }
            if t < at + hold {
                return match (k, &self.bog) {
                    (Halt::Stop(k), _) => (pull, Some(k)),
                    // Stuck where it stopped, then out with a jump.
                    (Halt::Bog, Some(b)) => {
                        let u = ((t - (at + hold - BOG_UP)) / 0.07).clamp(0., 1.);
                        (b.frac + (pull - b.frac) * u * (2. - u), None)
                    }
                    _ => (pull, None),
                };
            }
            (t0, f0) = (at + hold, pull);
        }
        ((f0 + (t - t0) / self.pace).min(1.), None)
    }

    /// The minute the truck reaches the far end.
    pub fn arrives(&self) -> f64 {
        let (mut t0, mut f0) = (self.start as f64 + START, 0.);
        for (at, hold, pull, _) in self.halts() {
            (t0, f0) = (at + hold, pull);
        }
        t0 + (1. - f0) * self.pace
    }

    /// The soft place it is in at `t`, if it is in one or just out of it
    /// and waiting for everybody to get back in.
    pub fn bogged(&self, t: f64) -> Option<&Bog> {
        self.bog.as_ref().filter(|b| t >= b.at && t < b.at + b.hold)
    }

    /// Whether it is rolling at `t`.
    pub fn moving(&self, t: f64) -> bool {
        t > self.start as f64 + START && t < self.arrives() && self.frac_at(t).1.is_none() && self.bogged(t).is_none() && self.fetching(t).is_none()
    }

    /// Where the truck is and the way it points.
    pub fn truck(&self, data: &Content, t: f64) -> (Waypoint, f64) {
        let leg = data.leg(self.from, self.to);
        let (f, _) = self.frac_at(t);
        let (mut at, heading) = leg.sample(f);
        let leaving = f < 0.5;
        let (room, slot) = if leaving { (self.from, self.bays[0]) } else { (self.to, self.bays[1]) };
        let (stand, stand_heading) = bay(data, room, slot);
        let anchor = data.anchor(room);
        let merge = (1. - f.min(1. - f) * leg.length() / 30.).max(0.);
        let ease = merge * merge * (3. - 2. * merge);
        for k in 0..3 {
            at[k] += (stand[k] - anchor[k]) * ease;
        }
        (at, turn(heading, stand_heading, ease))
    }

    /// Everyone with a place in it, the driver first.
    pub fn aboard(&self) -> impl Iterator<Item = (Id, u8)> + '_ {
        std::iter::once((self.driver, 0))
            .chain(self.stops.iter().filter(|s| s.answer == Answer::Aboard && s.met != Met::Gone).map(|s| (s.who, s.seat)))
    }

    /// How many are in it at `t`, the driver not counted.
    pub fn riders_at(&self, t: f64) -> usize {
        self.stops.iter().filter(|s| s.answer == Answer::Aboard && s.met != Met::Gone && s.at <= t).count()
    }

    /// One of them at one instant, or `None` for anyone else.
    pub fn person(&self, data: &Content, who: Id, t: f64) -> Option<LiftPose> {
        let (truck, heading) = self.truck(data, t);
        let arrives = self.arrives();
        let pose = |person, facing, phase, phase_t, seat| LiftPose { person, facing, phase, phase_t, seat, truck, heading };
        // Beside the door for the cab, behind the tailgate for the bed.
        let ground = |seat: u8| {
            let [right, forward, _] = seat_offset(seat);
            if seat < 2 { [right * 2.6, forward, 0.] } else { [right * 0.6, -2.75, 0.] }
        };
        // Getting down at the far end and walking in.
        let down = |seat: u8| {
            let u = ((t - arrives) / (self.end as f64 - arrives).max(0.05)).clamp(0., 1.);
            let off = from_truck(truck, heading, ground(seat));
            let anchor = data.anchor(self.to);
            if u < 0.45 {
                let c = u / 0.45;
                pose(lerp(from_truck(truck, heading, seat_offset(seat)), off, c), heading, Phase::Down, c, seat)
            } else {
                let c = (u - 0.45) / 0.55;
                pose(lerp(off, anchor, c), toward(off, anchor, heading), Phase::Walking, c, seat)
            }
        };
        if let Some(p) = self.pushing(data, who, t, truck, heading) {
            return Some(p);
        }
        if let Some(p) = self.fetcher(data, who, t, truck, heading) {
            return Some(p);
        }
        if who == self.driver {
            let u = (t - self.start as f64) / START;
            if u < 1. {
                let door = from_truck(truck, heading, ground(0));
                let anchor = data.anchor(self.from);
                return Some(if u < 0.6 {
                    pose(lerp(anchor, door, u / 0.6), toward(anchor, door, heading), Phase::Walking, u / 0.6, 0)
                } else {
                    let c = (u - 0.6) / 0.4;
                    pose(lerp(door, from_truck(truck, heading, seat_offset(0)), c), heading, Phase::Climbing, c, 0)
                });
            }
            if t >= arrives {
                return Some(down(0));
            }
            return Some(pose(from_truck(truck, heading, seat_offset(0)), heading, Phase::Riding, 0., 0));
        }
        let s = self.stops.iter().find(|s| s.who == who && s.answer == Answer::Aboard && s.met != Met::Gone)?;
        let leg = data.leg(self.from, self.to);
        if t < s.at {
            let (p, h) = leg.sample(((t - s.began as f64) / s.took).clamp(0., 1.));
            return Some(pose(p, h, Phase::Walking, 0., s.seat));
        }
        if t < s.at + s.hold {
            let u = (t - s.at) / s.hold;
            let (was, _) = leg.sample(s.frac);
            let foot = from_truck(truck, heading, ground(s.seat));
            return Some(if u < 0.55 {
                pose(lerp(was, foot, u / 0.55), toward(was, foot, heading), Phase::Walking, u / 0.55, s.seat)
            } else {
                let c = (u - 0.55) / 0.45;
                pose(lerp(foot, from_truck(truck, heading, seat_offset(s.seat)), c), heading, Phase::Climbing, c, s.seat)
            });
        }
        if t >= arrives {
            return Some(down(s.seat));
        }
        // The cab faces the road; the bed sits with its back to the side.
        let facing = match s.seat {
            1 => heading,
            n if stands(n) => heading,
            n if n >= 10 => heading + std::f64::consts::PI,
            n if n % 2 == 0 => heading - std::f64::consts::FRAC_PI_2,
            _ => heading + std::f64::consts::FRAC_PI_2,
        };
        Some(pose(from_truck(truck, heading, seat_offset(s.seat)), facing, Phase::Riding, 0., s.seat))
    }
}

impl Run {
    /// Someone down in the road with a shoulder to the truck, from the
    /// moment they leave their place in it until they are back in it.
    fn pushing(&self, data: &Content, who: Id, t: f64, truck: Waypoint, heading: f64) -> Option<LiftPose> {
        let b = self.bogged(t)?;
        let n = b.hands.iter().position(|&h| h == who)?;
        let seat = if who == self.driver { 0 } else { self.stops.iter().find(|s| s.who == who && s.answer == Answer::Aboard && s.met != Met::Gone)?.seat };
        let pose = |person, facing, phase, phase_t| Some(LiftPose { person, facing, phase, phase_t, seat, truck, heading });
        // Where the truck sat, which is not where it is once it is out.
        let (sat, sat_heading) = data.leg(self.from, self.to).sample(b.frac);
        let [right, forward, _] = Bog::place(n, b.hands.len());
        let mut spot = from_truck(sat, sat_heading, [right, forward, 0.]);
        let mut sat_heading = sat_heading;
        let mut shoving = true;
        if let Some(aid) = &b.aid {
            // Round the bot, not the tailgate.
            spot = from_truck(aid.at, aid.heading, BotAid::place(n));
            shoving = BotAid::pushes(n);
            sat_heading = if shoving { aid.heading } else { (aid.at[1] - spot[1]).atan2(aid.at[0] - spot[0]) };
        }
        let place = from_truck(truck, heading, seat_offset(seat));
        let [seat_right, seat_forward, _] = seat_offset(seat);
        let foot = from_truck(truck, heading, if seat < 2 { [seat_right * 2.6, seat_forward, 0.] } else { [seat_right * 0.6, -2.75, 0.] });
        let u = t - b.at;
        let left = b.at + b.hold - t;
        if u < BOG_DOWN {
            let c = u / BOG_DOWN;
            return if c < 0.45 {
                pose(lerp(place, foot, c / 0.45), heading, Phase::Down, c / 0.45)
            } else {
                let k = (c - 0.45) / 0.55;
                pose(lerp(foot, spot, k), toward(foot, spot, heading), Phase::Walking, k)
            };
        }
        if left > BOG_UP {
            let phase = if shoving { Phase::Pushing } else { Phase::Watching };
            return pose(spot, sat_heading, phase, (u - BOG_DOWN) / (b.hold - BOG_DOWN - BOG_UP).max(0.01));
        }
        // It has gone. One of them goes after it on their face first.
        let c = 1. - left / BOG_UP;
        let from = if b.sprawl == Some(who) { from_truck(sat, sat_heading, [right, forward + 1.2, 0.]) } else { spot };
        let c = if b.sprawl == Some(who) {
            if c < 0.55 {
                return pose(lerp(spot, from, c / 0.08), sat_heading, Phase::Sprawled, c / 0.55);
            }
            (c - 0.55) / 0.45
        } else if c < 0.15 {
            // A moment looking at where it went.
            return pose(spot, sat_heading, Phase::Walking, 0.);
        } else {
            (c - 0.15) / 0.85
        };
        if c < 0.6 {
            pose(lerp(from, foot, c / 0.6), toward(from, foot, heading), Phase::Walking, c / 0.6)
        } else {
            let k = (c - 0.6) / 0.4;
            pose(lerp(foot, place, k), heading, Phase::Climbing, k)
        }
    }
}

/// The run that has a place for `who` at `t`, and their pose in it.
pub fn pose_in<'a>(runs: &'a [Run], data: &Content, who: Id, t: f64) -> Option<(&'a Run, LiftPose)> {
    runs.iter()
        .rev()
        .filter(|r| r.planned && t >= r.start as f64 && t <= r.end as f64 + 0.01)
        .find_map(|r| r.person(data, who, t).map(|p| (r, p)))
}

impl Sim {
    pub fn trucks(&self) -> &[Truck] {
        &self.s.lifts.trucks
    }

    /// The drives the island still remembers, oldest first.
    pub fn lift_runs(&self) -> &[Run] {
        &self.s.lifts.recent
    }

    pub fn lifts_given(&self) -> u32 {
        self.s.lifts.given
    }

    fn truck_of(&self, i: Id) -> Option<usize> {
        self.s.lifts.trucks.iter().position(|t| t.driver == Some(i))
    }

    /// Driving a truck, or in one: not somebody walking the road.
    pub fn in_truck(&self, i: Id) -> bool {
        if self.s.lifts.recent.is_empty() {
            return false;
        }
        let a = self.get(i);
        if a.act != Travel {
            return false;
        }
        self.truck_of(i).is_some()
            || self.s.lifts.recent.iter().any(|r| {
                !r.settled
                    && r.from == a.room
                    && r.to == a.target
                    && r.stops.iter().any(|s| s.who == i && s.answer == Answer::Aboard && s.met == Met::Done && s.began == a.start)
            })
    }

    /// Where someone with a place in a truck is this minute.
    pub(crate) fn lift_position(&self, i: Id) -> Option<(Waypoint, f64)> {
        let a = self.get(i);
        if a.act != Travel || self.s.lifts.recent.is_empty() {
            return None;
        }
        let t = self.s.clock.now as f64;
        self.s
            .lifts
            .recent
            .iter()
            .rev()
            .filter(|r| !r.settled && r.planned && r.from == a.room && r.to == a.target)
            .find_map(|r| {
                let mine = r.driver == i && r.start == a.start
                    || r.stops.iter().any(|s| s.who == i && s.began == a.start && s.answer == Answer::Aboard && s.met != Met::Gone);
                mine.then(|| r.person(&self.s.data, i, t)).flatten()
            })
            .map(|p| (p.person, p.facing))
    }

    fn truck_road(&self, here: Id, next: Id) -> Option<f64> {
        truck_road(&self.s.data, here, next)
    }

    fn under(&self, mut room: Id, top: Id) -> bool {
        let d = &self.s.data;
        loop {
            if room == top {
                return true;
            }
            let parent = d.rooms[room].parent;
            if parent == room {
                return false;
            }
            room = parent;
        }
    }

    /// The truck `i` would drive from `here` to `next`, and the minutes
    /// it is expected to take.
    pub(super) fn choose_truck(&self, i: Id, here: Id, next: Id, plan: &Plan, access: &Access) -> Option<(usize, Minute)> {
        if self.s.lifts.trucks.iter().all(|t| t.parked != here || t.driver.is_some()) {
            return None;
        }
        let d = &self.s.data;
        let me = &d.people[i];
        if access.mode != Mode::Foot
            || me.age < 18
            || me.machine.is_some()
            || me.born_at.is_some()
            || self.clinic_recovery_pending(i)
            || matches!(self.clinic_role(i), Some(ClinicRole::Escort))
            || self.driving_freight(i, here, next)
            || self.trek_of(i).is_some()
            || plan.why.as_ref().is_some_and(|w| w.provider == exercise::OFFER || w.provider == exercise::RECOVERY)
        {
            return None;
        }
        let metres = self.truck_road(here, next)?;
        let free: Vec<usize> = self
            .s
            .lifts
            .trucks
            .iter()
            .enumerate()
            .filter(|(_, t)| t.parked == here && t.driver.is_none())
            .map(|(k, _)| k)
            .collect();
        let &slot = free.first()?;
        // Out at the far end, the last truck waits for the last one down.
        if d.rooms[here].parent == next && free.len() == 1 && !self.under(me.home, here) {
            let others = (0..self.agents.len()).any(|j| {
                let (p, a) = (&d.people[j], self.get(j));
                j != i
                    && p.is_active()
                    && p.machine.is_none()
                    && p.age >= 6
                    && self.under(a.room, here)
                    && !self.under(p.home, here)
                    && !(a.act == Travel && a.room == here && a.target == next)
            });
            if others {
                return None;
            }
        }
        let minutes = (metres / SPEED + START + PARK).ceil() as Minute;
        let foot = self.paced_minutes(i, self.leg_minutes(here, next));
        (minutes < foot).then_some((slot, minutes))
    }

    /// `i` has just set out from `here` in truck `slot`.
    pub(super) fn take_truck(&mut self, slot: usize, i: Id, here: Id, next: Id) {
        let a = self.get(i);
        let (start, end) = (a.start, a.end);
        let lifts = &self.s.lifts;
        let taken: Vec<u8> = lifts
            .trucks
            .iter()
            .enumerate()
            .filter(|(k, t)| *k != slot && t.parked == next && t.driver.is_none())
            .map(|(_, t)| t.bay)
            .chain(lifts.recent.iter().filter(|r| !r.settled && r.to == next).map(|r| r.bays[1]))
            .collect();
        let to_bay = (0..u8::MAX).find(|b| !taken.contains(b)).unwrap_or(0);
        let serial = lifts.next;
        let run = Run {
            serial,
            truck: slot,
            driver: i,
            from: here,
            to: next,
            start,
            end,
            pace: self.s.data.leg(here, next).length() / SPEED,
            bays: [lifts.trucks[slot].bay, to_bay],
            stops: vec![],
            planned: false,
            settled: false,
            event: None,
            bog: None,
            shed: None,
            fetch: None,
        };
        let lifts = &mut self.s.lifts;
        lifts.next += 1;
        lifts.trucks[slot].driver = Some(i);
        lifts.recent.push(run);
    }

    /// The driver has arrived, or has been taken off the road.
    pub(super) fn release_truck(&mut self, i: Id, arrival: Option<Id>) {
        let Some(slot) = self.truck_of(i) else { return };
        let lifts = &mut self.s.lifts;
        lifts.trucks[slot].driver = None;
        let Some(run) = lifts.recent.iter_mut().rev().find(|r| r.truck == slot && r.driver == i) else { return };
        match arrival {
            Some(to) if to == run.to => {
                lifts.trucks[slot].parked = to;
                lifts.trucks[slot].bay = run.bays[1];
            }
            _ if run.settled => {}
            _ => {
                // It never left, as far as the island is concerned.
                run.settled = true;
                for s in &mut run.stops {
                    if s.met == Met::Ahead {
                        s.met = Met::Gone;
                    }
                }
            }
        }
    }

    /// Someone the truck could come up behind on this stretch.
    fn on_the_road(&self, j: Id, from: Id, to: Id) -> bool {
        let a = self.get(j);
        a.act == Travel
            && a.room == from
            && a.target == to
            && a.crossing.is_none()
            && a.end > a.start
            && self.active_resident(j).is_some_and(|p| p.machine.is_none() && p.born_at.is_none() && p.age >= 6)
            && self.shared_ride(j).is_none()
            && !self.on_bike(j)
            && self.truck_of(j).is_none()
            && self.spill_of(j).is_none()
            && self.trek_of(j).is_none()
            && self.roadside_position(j).is_none()
            && !self.driving_freight(j, from, to)
            && !self.riding_service(j)
    }

    fn places(&self, j: Id) -> u32 {
        let p = &self.s.data.people[j];
        let body = self.s.data.bodies[p.body].key.as_str();
        if p.age < 14 {
            1
        } else if body.contains("dragon") || body.contains("wolf") {
            3
        } else {
            2
        }
    }

    fn lift_grudge(&self, x: Id, y: Id) -> bool {
        self.get(x).bonds.get(&y).is_some_and(|b| b.feud.is_some() || b.rift.is_some())
    }

    /// After this minute's plans are under way: a truck that has just
    /// pulled away finds out whom it will come up behind, and what each
    /// of them and the driver will make of it.
    pub(crate) fn plan_lifts(&mut self) {
        let now = self.s.clock.now;
        for k in 0..self.s.lifts.recent.len() {
            let run = &self.s.lifts.recent[k];
            if run.planned || run.settled {
                continue;
            }
            let (driver, start) = (run.driver, run.start);
            let soft = self.soft_place(k);
            let (stops, bog) = self.plan_stops(k, vec![], start as f64 + START, 0., soft);
            let run = &mut self.s.lifts.recent[k];
            run.stops = stops;
            run.bog = bog;
            run.planned = true;
            let shed = self.plan_shed(k);
            let run = &mut self.s.lifts.recent[k];
            run.shed = shed;
            let end = ((run.arrives() + PARK).ceil() as Minute).max(now + 1);
            let was = run.end;
            if end != was && self.get(driver).end == was && self.s.clock.queue.remove(&(was, driver)) {
                self.s.clock.schedule(end, driver);
                self.edit(driver).end = end;
            }
            self.s.lifts.recent[k].end = self.get(driver).end;
        }
    }

    /// Whether this drive finds the soft place in its road, where along
    /// it, and whether it is snow. Wet ground is what does it: rain now
    /// or lately, or snow lying. A dry road very seldom gives way.
    fn soft_place(&self, k: usize) -> Option<Soft> {
        let run = &self.s.lifts.recent[k];
        let d = &self.s.data;
        let metres = d.leg(run.from, run.to).length();
        if metres < BOG_CLEAR * 3. {
            return None;
        }
        let spot = self.soft_spots().iter().find(|s| s.along(d, run.from, run.to).is_some())?;
        let frac = spot.along(d, run.from, run.to)?;
        let clear = BOG_CLEAR / metres;
        if !(clear * 0.5..=1. - clear * 0.5).contains(&frac) {
            return None;
        }
        let wet = self.soft_wet(spot.at[2]);
        // Every body in the bed is more weight on the back axle, and
        // every board somebody left in the ruts is something to stand on.
        let (odds, each) = match wet {
            Wet::Snow => (26, 20),
            Wet::Mud => (20, 22),
            Wet::Dry => (1, 2),
        };
        let boards = self.s.lifts.holes.iter().find(|h| (h.from, h.to) == (spot.from, spot.to)).map_or(0, SoftHole::boards) as u64;
        let (odds, each) = (odds * (6 - boards) / 6, each * (6 - boards) / 6);
        let salt = run.driver * 67 + run.truck;
        let roll = draw(self.s.seed, salt + 9_301, run.start) % 100;
        Some(Soft { frac, snow: wet == Wet::Snow, roll, odds, each, aid: None })
    }

    /// Whom truck `k` comes up behind from `(t0, f0)` on, after the stops
    /// already `kept`, and where it bogs if `soft` says the road gives.
    fn plan_stops(&self, k: usize, kept: Vec<Stop>, mut t0: f64, mut f0: f64, mut soft: Option<Soft>) -> (Vec<Stop>, Option<Bog>) {
        let run = &self.s.lifts.recent[k];
        let mut bog = None;
        {
            let (driver, from, to, pace) = (run.driver, run.from, run.to, run.pace);
            let d = &self.s.data;
            let metres = d.leg(from, to).length();
            let past = PAST / metres;
            let spoken: Vec<Id> = self
                .s
                .lifts
                .recent
                .iter()
                .enumerate()
                .filter(|(n, r)| !r.settled && *n != k)
                .flat_map(|(_, r)| r.stops.iter())
                .chain(kept.iter())
                .filter(|s| s.met != Met::Gone && s.answer == Answer::Aboard)
                .map(|s| s.who)
                .collect();
            let mut ahead: Vec<Id> = (0..self.agents.len()).filter(|&j| j != driver && !spoken.contains(&j) && self.on_the_road(j, from, to)).collect();
            let riders = |stops: &[Stop]| stops.iter().filter(|s| s.answer == Answer::Aboard && s.met != Met::Gone).map(|s| (s.who, s.seat)).collect::<Vec<_>>();
            let (mut bed, mut cab, mut seat) = (0u32, false, 2u8);
            for (j, place) in riders(&kept) {
                if place == 1 {
                    cab = true;
                } else {
                    bed += self.places(j);
                    seat = seat.max(place + 1);
                }
            }
            let mut stops = kept;
            loop {
                // Whoever the truck reaches next.
                let meet = |j: Id| {
                    let a = self.get(j);
                    let (s, took) = (a.start as f64, (a.end - a.start) as f64);
                    if took <= pace * 1.2 {
                        return None;
                    }
                    let t = (past - f0 + t0 / pace - s / took) / (1. / pace - 1. / took);
                    let f = (t - s) / took;
                    (t >= t0 - 1e-9 && f <= 0.93 && f + past < 0.985 && t + 1.5 < a.end as f64).then_some((t.max(t0), f))
                };
                let next = ahead.iter().filter_map(|&j| meet(j).map(|(t, f)| (j, t, f))).min_by(|a, b| a.1.total_cmp(&b.1));
                // The soft place comes before whoever is past it.
                if let Some(Soft { frac: fb, snow, roll, odds, each, aid }) = soft.filter(|s| s.frac > f0 + 30. / metres && next.is_none_or(|(_, _, f)| f + past + 20. / metres > s.frac)) {
                    soft = None;
                    let aboard = riders(&stops);
                    if roll >= odds + each * aboard.iter().filter(|(_, place)| *place >= 2).count() as u64 {
                        continue;
                    }
                    // The old and the small stay in the cab; so does
                    // the driver while there is anyone else to push.
                    let mut hands: Vec<Id> = aboard.iter().filter(|(j, place)| *place >= 2 && d.people[*j].age >= 12).map(|(j, _)| *j).collect();
                    let driven = !hands.is_empty();
                    if !driven {
                        hands.push(driver);
                    }
                    let at = t0 + (fb - f0) * pace;
                    // Turning wheels are worth a shoulder.
                    let mut hold = bog_hold(hands.len() + usize::from(driven));
                    let mut pull = fb + LURCH / metres;
                    let roll = draw(self.s.seed, driver * 67 + 9_303, run.start);
                    let mut sprawl = (hands.len() >= 2 && roll % 3 != 0 || roll % 5 == 0).then(|| hands[(roll / 7) as usize % hands.len().min(2)]);
                    if aid.is_some() {
                        // Nothing is stuck but the bot: the driver gets
                        // down with the rest, and nobody falls over.
                        if driven {
                            hands.push(driver);
                        }
                        (hold, pull, sprawl) = (BotAid::hold(), fb, None);
                    }
                    bog = Some(Bog { at, frac: fb, pull, hold, hands, snow, sprawl, bot: false, aid, left: false, told: false, out: false });
                    (t0, f0) = (at + hold, pull);
                    continue;
                }
                soft = soft.filter(|_| next.is_some());
                let Some((j, t, f)) = next else { break };
                ahead.retain(|&x| x != j);
                let a = self.get(j);
                let took = (a.end - a.start) as f64;
                let left = (1. - f) * took;
                let me = &d.people[j];
                let wants_cab = (me.age >= 62 || me.age < 10) && !cab;
                let room = wants_cab || (bed + self.places(j) <= BED && seat < 14);
                let strolling = a.plan.as_ref().and_then(|p| p.why.as_ref()).is_some_and(|w| w.provider == exercise::OFFER || w.provider == exercise::RECOVERY)
                    || a.session.is_some_and(|h| matches!(d.hobby(h).key.as_str(), "hiking" | "walking" | "running"));
                let answer = if self.lift_grudge(driver, j) {
                    Answer::Passed(Why::Grudge)
                } else if !room {
                    Answer::Passed(Why::Full)
                } else if self.lift_grudge(j, driver) {
                    Answer::WavedOn(Why::Grudge)
                } else if left < NEAR {
                    Answer::WavedOn(Why::Near)
                } else if strolling {
                    Answer::WavedOn(Why::Walk)
                } else {
                    Answer::Aboard
                };
                let hold = match answer {
                    Answer::Aboard => BOARD,
                    Answer::WavedOn(_) => WORD,
                    Answer::Passed(_) => 0.,
                };
                let place = if answer != Answer::Aboard {
                    0
                } else if wants_cab {
                    cab = true;
                    1
                } else {
                    bed += self.places(j);
                    seat += 1;
                    seat - 1
                };
                stops.push(Stop { who: j, at: t, frac: f, pull: f + past, hold, answer, began: a.start, took, seat: place, met: Met::Ahead });
                if hold > 0. {
                    (t0, f0) = (t + hold, f + past);
                }
            }
            (stops, bog)
        }
    }

    /// The delivery bot has had its bumper against the tailgate long
    /// enough: the truck comes out now instead of when it would have.
    /// `t` is the minute, with its fraction, at which it lets go.
    pub fn rover_frees_truck(&mut self, serial: u32, t: f64) -> bool {
        let now = self.s.clock.now;
        let Some(k) = self.s.lifts.recent.iter().position(|r| r.serial == serial && r.planned && !r.settled) else { return false };
        let run = &self.s.lifts.recent[k];
        let Some(b) = run.bog.clone() else { return false };
        let t = t.max(now as f64);
        if b.bot || b.out || b.aid.is_some() || !b.stuck(t) || t < b.at + BOG_DOWN {
            return false;
        }
        let hold = t - b.at + BOG_UP;
        if hold >= b.hold {
            return false;
        }
        // Everyone it had not reached yet is met from the new minute.
        let kept: Vec<Stop> = run.stops.iter().filter(|s| s.at < b.at).cloned().collect();
        let (stops, _) = self.plan_stops(k, kept, b.at + hold, b.pull, None);
        let run = &mut self.s.lifts.recent[k];
        run.stops = stops;
        run.bog = Some(Bog { hold, bot: true, ..b });
        let was = run.end;
        let end = ((run.arrives() + PARK).ceil() as Minute).max(now + 1).min(was);
        run.end = end;
        let (driver, start) = (run.driver, run.start);
        let riders: Vec<(Id, Minute)> = run.stops.iter().filter(|s| s.answer == Answer::Aboard && s.met == Met::Done).map(|s| (s.who, s.began)).collect();
        for (j, began) in riders.into_iter().chain([(driver, start)]) {
            let a = self.get(j);
            if a.act == Travel && a.start == began && a.end == was && end != was && self.s.clock.queue.remove(&(was, j)) {
                self.s.clock.schedule(end, j);
                self.edit(j).end = end;
            }
        }
        true
    }

    /// The next minute a truck has something to settle.
    pub(crate) fn lift_deadline(&self) -> Minute {
        let now = self.s.clock.now;
        self.s
            .lifts
            .recent
            .iter()
            .filter(|r| !r.settled)
            .flat_map(|r| {
                let bog = r.bog.iter().filter(|b| !b.out).map(|b| if b.told { (b.at + b.hold - BOG_UP).ceil() } else { b.at.floor() } as Minute);
                let shed = r.shed.iter().filter(|s| !s.told).map(|s| s.at.floor() as Minute);
                let fetch = r.fetch.iter().filter(|f| !f.done).map(|f| (f.at + f.hold * 0.6).ceil() as Minute);
                // A truck looks at the road ahead of it every minute
                // while something lies in one.
                let look = (!self.s.lifts.fallen.is_empty() && r.planned).then_some(now + 1);
                r.stops.iter().filter(|s| s.met == Met::Ahead).map(|s| s.at.floor() as Minute).chain([r.end]).chain(bog).chain(shed).chain(fetch).chain(look)
            })
            .map(|t| t.max(now + 1))
            .min()
            .unwrap_or(Minute::MAX)
    }

    fn make_trucks(&mut self) {
        self.s.lifts.made = true;
        let d = &self.s.data;
        let mut trucks = vec![];
        for (key, n) in STANDS {
            let Some(room) = d.rooms.iter().position(|r| r.key == key && r.outdoor) else { continue };
            for bay in 0..n {
                trucks.push(Truck { parked: room, bay: bay as u8, driver: None });
            }
        }
        self.s.lifts.trucks = trucks;
    }

    /// Each minute: whoever a truck has come up behind gets in or does
    /// not, and a truck that has arrived is written up.
    pub(crate) fn update_lifts(&mut self) {
        if !self.s.lifts.made {
            self.make_trucks();
        }
        let now = self.s.clock.now;
        for k in 0..self.s.lifts.recent.len() {
            if self.s.lifts.recent[k].settled || !self.s.lifts.recent[k].planned {
                continue;
            }
            let (from, to, end, driver, start, truck) = {
                let r = &self.s.lifts.recent[k];
                (r.from, r.to, r.end, r.driver, r.start, r.truck)
            };
            for n in 0..self.s.lifts.recent[k].stops.len() {
                let s = self.s.lifts.recent[k].stops[n].clone();
                if s.met != Met::Ahead || s.at.floor() as Minute > now {
                    continue;
                }
                let j = s.who;
                let there = self.on_the_road(j, from, to) && self.get(j).start == s.began && self.get(j).end > now && end > now;
                let driving = self.s.lifts.trucks.get(truck).is_some_and(|t| t.driver == Some(driver)) && self.get(driver).start == start;
                if !there || !driving {
                    self.s.lifts.recent[k].stops[n].met = Met::Gone;
                    continue;
                }
                self.s.lifts.recent[k].stops[n].met = Met::Done;
                match s.answer {
                    Answer::Aboard => {
                        let was = self.get(j).end;
                        if was != end && self.s.clock.queue.remove(&(was, j)) {
                            self.s.clock.schedule(end, j);
                            self.edit(j).end = end;
                        }
                        self.s.lifts.given += 1;
                        self.lift_boarded(k, n);
                    }
                    Answer::Passed(why) | Answer::WavedOn(why) => self.lift_refused(k, n, why),
                }
            }
            self.aid_minute(k);
            self.bog_minute(k);
            self.shed_minute(k);
            self.found_minute(k);
            self.fetch_minute(k);
            if now >= self.s.lifts.recent[k].end {
                self.settle_run(k);
            }
        }
        self.bring_in_found();
        let all = &mut self.s.lifts.recent;
        while all.len() > KEPT && all[0].settled {
            all.remove(0);
        }
    }

    /// A truck in a soft place: what is said when it stops going
    /// forward, and what everyone has to show for it when it comes out.
    fn bog_minute(&mut self, k: usize) {
        let now = self.s.clock.now;
        let run = self.s.lifts.recent[k].clone();
        let Some(mut b) = run.bog.clone() else { return };
        if b.out || (b.at.floor() as Minute) > now {
            return;
        }
        let driver = run.driver;
        let nd = first(&self.name(driver)).to_string();
        let road = self.road_name(run.from, run.to);
        let stuff = if b.snow { "a drift" } else { "the mud" };
        let pick = (draw(self.s.seed, driver * 71 + 9_304, run.start) % 3) as usize;
        let names = |sim: &Sim, who: &[Id]| {
            let mut names: Vec<String> = who.iter().map(|&j| first(&sim.name(j)).to_string()).collect();
            let last = names.pop().unwrap_or_default();
            if names.is_empty() { last } else { format!("{} and {last}", names.join(", ")) }
        };
        if !b.told {
            // Only whoever really got in is there to get down.
            b.hands.retain(|&j| j == driver || run.stops.iter().any(|s| s.who == j && s.answer == Answer::Aboard && s.met == Met::Done));
            if b.hands.is_empty() {
                b.hands.push(driver);
            }
            if b.sprawl.is_some_and(|j| !b.hands.contains(&j)) {
                b.sprawl = None;
            }
            b.told = true;
            let alone = !b.driven(driver);
            let place = if b.snow { "a drift" } else { "a soft place" };
            if b.aid.is_none() && let Some(h) = self.hole_mut(run.from, run.to) {
                h.bogs += 1;
                h.last = now;
            }
            let (text, said) = if b.aid.is_some() {
                let with = if b.hands.len() > 1 { format!("{} got down.", names(self, &b.hands)) } else { format!("{nd} got down.") };
                (
                    format!("{nd} stopped the truck short of {place} on {road}, where the delivery bot was down to its axles. {with}"),
                    vec![Line { who: driver, text: ["Look at that. It's found the hole.", "Somebody's cooler is in our hole.", "Well. Better it than us."][pick].into() }],
                )
            } else if alone {
                (
                    format!("{nd}'s truck went down to its axles in {place} on {road} with nobody in the back. {nd} got out and put a shoulder to it."),
                    vec![Line { who: driver, text: ["Of course. Of course it's here.", "Not today. Come on. Not today.", "Every year. The same hole."][pick].into() }],
                )
            } else {
                (
                    format!("{nd}'s truck went down to its axles in {place} on {road}. {} got down to push.", names(self, &b.hands)),
                    vec![
                        Line { who: driver, text: ["Everybody out. It wants a shove.", "Out, out. And push like you mean it.", "That's us stuck. Shoulders, please."][pick].into() },
                        Line { who: b.hands[0], text: ["You drive, we push. As usual.", "I only got in to rest my feet.", "On three. Whose three?"][pick].into() },
                    ],
                )
            };
            let event = self.log(driver, SYSTEM, "bogged", b.hands.iter().copied().find(|&j| j != driver), text, Payload::Lift { serial: run.serial }, run.event.into_iter().collect());
            if let Some(e) = self.s.event_mut(event) {
                e.said = said;
            }
            self.s.lifts.recent[k].bog = Some(b);
            return;
        }
        if ((b.at + b.hold - BOG_UP).ceil() as Minute) > now {
            return;
        }
        b.out = true;
        let alone = !b.driven(driver);
        let took = span((b.hold - BOG_UP).round().max(1.) as u64);
        let fell = b.sprawl.map(|j| first(&self.name(j)).to_string());
        let mut said = vec![];
        if b.aid.is_some() {
            // Whoever had their hands on it did the work.
            let mired = self.s.lifts.mired.filter(|m| m.help == Some(run.serial));
            if b.left || mired.is_none() {
                let event = self.log(driver, SYSTEM, "stopped for the bot", None, format!("The delivery bot got itself out of {stuff} on {road} while {nd} was still getting down to shove it."), Payload::Lift { serial: run.serial }, run.event.into_iter().collect());
                if let Some(e) = self.s.event_mut(event) {
                    e.said = vec![Line { who: driver, text: ["Oh, now it can.", "Fine. Don't mind us.", "Would you look at that."][pick].into() }];
                }
            } else {
                self.s.lifts.mired = None;
                let shovers: Vec<Id> = b.hands.iter().copied().take(2).collect();
                let text = format!("{} shoved the delivery bot out of {stuff} on {road}.", names(self, &shovers));
                let event = self.log(driver, SYSTEM, "shoved the bot out", shovers.iter().copied().find(|&j| j != driver), text, Payload::Lift { serial: run.serial }, run.event.into_iter().collect());
                if let Some(e) = self.s.event_mut(event) {
                    e.said = vec![Line { who: shovers[0], text: ["Go on, then. Mind the hole next time.", "There. Keep to the boards.", "Off you go. We'll tell nobody."][pick].into() }];
                }
                for j in shovers {
                    self.rover_pushed_free(j, event);
                    self.remember(j, event, format!("I got down and shoved the delivery bot out of {stuff} on {road}."));
                }
            }
            self.s.lifts.recent[k].bog = Some(b);
            return;
        }
        // Every second truck out of it leaves a board for the next.
        let board = self.hole_mut(run.from, run.to).is_some_and(|h| h.bogs % 2 == 0 && h.bogs / 2 <= HOLE_BOARDS);
        let (kind, mut text) = if b.bot {
            said.push(Line { who: driver, text: ["That's the bot! Good little machine.", "Did you see that? The cooler did that.", "I owe that thing a wash."][pick].into() });
            let with = if alone { nd.clone() } else { names(self, &b.hands) };
            ("pushed out by the bot", format!("The delivery bot put its bumper to the tailgate of {nd}'s truck in {stuff} on {road} and pushed alongside {with}. The truck came out."))
        } else if alone {
            said.push(Line { who: driver, text: ["Right. Nobody saw that.", "Out. And I'm not stopping again.", "There. I did not need anybody."][pick].into() });
            ("came out", format!("{nd} pushed the truck out of {stuff} on {road} alone. It took {took}."))
        } else {
            ("came out", format!("It took {} {took} to push {nd}'s truck out of {stuff} on {road}.", names(self, &b.hands)))
        };
        if let (Some(name), Some(j)) = (&fell, b.sprawl) {
            write!(text, " When it went, {name} went after it as far as the ground.").unwrap();
            said.push(Line { who: j, text: ["I'm fine. Nobody look.", "It's only mud. It's mostly mud.", "Who let go? It let go."][pick].into() });
        }
        if board {
            write!(text, " {nd} left a board in the ruts for the next one.").unwrap();
        }
        let event = self.log(driver, SYSTEM, kind, b.sprawl.filter(|&j| j != driver), text, Payload::Lift { serial: run.serial }, run.event.into_iter().collect());
        if let Some(e) = self.s.event_mut(event) {
            e.said = said;
        }
        for &j in b.hands.iter().filter(|&&j| j != driver) {
            for (x, y) in [(driver, j), (j, driver)] {
                let bond = self.edit(x).bonds.entry(y).or_default();
                if bond.familiar < 6 {
                    bond.familiar += 1;
                }
                if x == driver {
                    bond.trust = (bond.trust + 1).min(40);
                }
                if bond.cause == 0 {
                    bond.cause = event;
                }
            }
            let note = if b.sprawl == Some(j) {
                format!("I pushed {nd}'s truck out of {stuff} on {road} and went down in it when it came out.")
            } else {
                format!("I got down and pushed {nd}'s truck out of {stuff} on {road}.")
            };
            self.remember(j, event, note);
        }
        if b.bot {
            self.rover_tip(driver, 2, Thanks::Shove);
            self.rover_helped(driver, Some(event), Earned::Shove);
            // Behind a spinning wheel is no place to stay clean.
            self.rover_bogged();
            self.remember(driver, event, format!("The delivery bot pushed my truck out of {stuff} on {road}."));
        } else if alone {
            self.remember(driver, event, format!("I pushed the truck out of {stuff} on {road} alone. {} of it.", capital(&took)));
        }
        self.s.lifts.recent[k].bog = Some(b);
    }

    fn road_name(&self, from: Id, to: Id) -> String {
        let d = &self.s.data;
        let far = if d.rooms[from].parent == to { from } else { to };
        format!("the {} road", d.rooms[far].name.trim_start_matches("The "))
    }

    /// Someone has a foot on the bumper: what was said over the engine.
    fn lift_boarded(&mut self, k: usize, n: usize) {
        let run = self.s.lifts.recent[k].clone();
        let s = &run.stops[n];
        let (driver, j) = (run.driver, s.who);
        let d = &self.s.data;
        let (nd, nj) = (first(&d.people[driver].name).to_string(), first(&d.people[j].name).to_string());
        let road = self.road_name(run.from, run.to);
        let already = run.stops[..n].iter().filter(|x| x.answer == Answer::Aboard && x.met == Met::Done).count();
        let left = span(((1. - s.frac) * s.took).round() as u64);
        let roll = |salt: usize, of: u64| (draw(self.s.seed, j * 59 + driver * 7 + salt, run.start + n as u64) % of) as usize;
        let age = d.people[j].age;
        let (ask, answer): (String, String) = if s.seat == 1 && age >= 62 {
            (
                [format!("Front seat, {nj}. Don't argue."), "In the front with you. The back's for the young.".to_string(), format!("{nj}! You'll want the seat with springs.")][roll(1, 3)].clone(),
                ["I can climb. I just don't care to.", "It has one spring. I can feel which.", "I was walking perfectly well."][roll(2, 3)].to_string(),
            )
        } else if s.seat == 1 {
            ("Up in the front, small one.".to_string(), ["Can I do the horn?", "Is it fast?", "I wasn't tired."][roll(2, 3)].to_string())
        } else if already >= 4 {
            (
                ["Shove up back there. One more.", "There's always room for one more.", "Breathe in, the lot of you."][roll(1, 3)].to_string(),
                ["There is not room. Move your tail.", "Whose elbow is that?", "Is that the spare wheel or somebody's knee?"][roll(2, 3)].to_string(),
            )
        } else if already >= 1 {
            (
                ["You as well? Get in.", "Hop up. Mind the others.", "Anybody else behind you?"][roll(1, 3)].to_string(),
                ["Budge over.", "Evening, all.", "Is this the fast one or the other one?"][roll(2, 3)].to_string(),
            )
        } else {
            (
                ["Get in. It's a long way to be stubborn.", "Going my way? You are now.", "Mind the spare wheel.", "I've room. I've nothing but room."][roll(1, 4)].to_string(),
                ["I'd have got there.", "You're a saint with a bad clutch.", "I heard you coming a mile off.", "My feet thank you. The rest of me will see."][roll(2, 4)].to_string(),
            )
        };
        let text = if already == 0 {
            format!("{nd} came up behind {nj} on {road} and stopped the truck. {nj} had {left} still to walk, and climbed in.")
        } else {
            format!("{nd} stopped the truck on {road} again, for {nj}, who made {} in it.", count(already + 2))
        };
        let event = self.log(driver, SYSTEM, "stopped for", Some(j), text, Payload::Lift { serial: run.serial }, vec![]);
        if let Some(e) = self.s.event_mut(event) {
            e.said = vec![Line { who: driver, text: ask }, Line { who: j, text: answer }];
        }
        if self.s.lifts.recent[k].event.is_none() {
            self.s.lifts.recent[k].event = Some(event);
        }
    }

    /// A lift that was not taken, or not offered, where that says
    /// something about the two of them.
    fn lift_refused(&mut self, k: usize, n: usize, why: Why) {
        let run = self.s.lifts.recent[k].clone();
        let s = &run.stops[n];
        let (driver, j) = (run.driver, s.who);
        let (nd, nj) = (first(&self.name(driver)).to_string(), first(&self.name(j)).to_string());
        let road = self.road_name(run.from, run.to);
        let aboard = run.riders_at(s.at);
        let left = ((1. - s.frac) * s.took).round() as u64;
        let pick = (draw(self.s.seed, j * 59 + driver, run.start) % 3) as usize;
        let mut said: Vec<Line> = vec![];
        let (kind, text) = match (s.answer, why) {
            (Answer::Passed(_), Why::Full) => {
                said.push(Line { who: j, text: ["I'll walk, then. I was walking anyway.", "Wave harder, why don't you.", "Save me some supper!"][pick].into() });
                (
                    "no room",
                    format!("{nd}'s truck came up behind {nj} on {road} with {} already in the back and nowhere to put another. {nd} lifted a hand off the wheel. {nj} had {} still to walk.", count(aboard), span(left)),
                )
            }
            (Answer::Passed(_), _) => (
                "drove past",
                format!("{nd} drove past {nj} on {road} without slowing. There was room in the back. {nj} had {} still to walk.", span(left)),
            ),
            (Answer::WavedOn(_), Why::Grudge) => {
                said.push(Line { who: driver, text: ["Get in. It's a long way.", "I'm stopping, aren't I?", "Suit yourself."][pick].into() });
                (
                    "would not get in",
                    format!("{nd} stopped the truck on {road} for {nj}. {nj} kept walking and did not look round, with {} still to go.", span(left)),
                )
            }
            (Answer::WavedOn(_), Why::Walk) => {
                said.push(Line { who: driver, text: "Lift?".into() });
                said.push(Line { who: j, text: ["I'm out for the walk. Go on.", "And waste the evening? No.", "My legs asked for this. Go on."][pick].into() });
                ("waved it on", format!("{nd} stopped the truck on {road} for {nj}, who was out for the walk and said so."))
            }
            // Nearly at the door: nothing worth writing down.
            _ => return,
        };
        let event = self.log(driver, SYSTEM, kind, Some(j), text, Payload::Lift { serial: run.serial }, vec![]);
        if let Some(e) = self.s.event_mut(event) {
            e.said = said;
        }
        if matches!(why, Why::Full) {
            self.remember(j, event, format!("{nd}'s truck went past me full on {road}. I walked the rest."));
        }
    }

    /// The truck is in: who it brought, and what that leaves.
    fn settle_run(&mut self, k: usize) {
        self.s.lifts.recent[k].settled = true;
        self.settle_shed(k);
        let run = self.s.lifts.recent[k].clone();
        let riders: Vec<&Stop> = run.stops.iter().filter(|s| s.answer == Answer::Aboard && s.met == Met::Done).collect();
        if riders.is_empty() {
            return;
        }
        let driver = run.driver;
        let d = &self.s.data;
        let nd = first(&d.people[driver].name).to_string();
        let name = |j: Id| first(&d.people[j].name).to_string();
        let road = self.road_name(run.from, run.to);
        let place = d.rooms[run.to].spoken();
        let saved = |s: &Stop| (s.began as f64 + s.took - run.end as f64).max(0.).round() as u64;
        let most = riders.iter().map(|s| saved(s)).max().unwrap_or(0);
        let pick = (draw(self.s.seed, driver * 61 + riders[0].who, run.start) % 3) as usize;
        let first_in = riders[0].who;
        let carried = riders.len();
        let spared: Vec<(Id, u64)> = riders.iter().map(|s| (s.who, saved(s))).collect();
        // One in the truck was said at the roadside; a truckful is news.
        let event = if carried >= 2 {
            let mut names: Vec<String> = riders.iter().map(|s| name(s.who)).collect();
            let last = names.pop().unwrap_or_default();
            let list = format!("{} and {last}", names.join(", "));
            let back = riders.iter().filter(|s| s.seat >= 2).count();
            let mut text = format!("{nd} drove {road} and stopped for everyone on it: {list}.");
            if back >= 4 {
                write!(text, " The truck came into {place} with {} in the back, tails over the sides.", count(back)).unwrap();
            } else {
                write!(text, " {} of them rode into {place} together.", capital(&count(carried + 1))).unwrap();
            }
            write!(text, " It saved the longest walk {}.", span(most)).unwrap();
            let last_in = riders[carried - 1].who;
            let said = vec![
                Line { who: driver, text: ["Everybody out. Mind the tailgate, it bites.", "That's as far as it goes. Out.", "Count your tails before you get down."][pick].into() },
                Line { who: last_in, text: ["I can't feel my leg. Is this my leg?", "Same time tomorrow?", "I was on the spare wheel the whole way."][pick].into() },
            ];
            let event = self.log(driver, SYSTEM, "gave a lift", Some(first_in), text, Payload::Lift { serial: run.serial }, run.event.into_iter().collect());
            if let Some(e) = self.s.event_mut(event) {
                e.said = said;
            }
            event
        } else {
            run.event.unwrap_or(0)
        };
        self.s.lifts.recent[k].event = Some(event);
        for (j, spared) in spared {
            for (a, b) in [(driver, j), (j, driver)] {
                let bond = self.edit(a).bonds.entry(b).or_default();
                if bond.familiar < 6 {
                    bond.familiar += 1;
                }
                if a == j && spared >= 20 {
                    bond.trust = (bond.trust + 1).min(40);
                }
                if bond.cause == 0 {
                    bond.cause = event;
                }
            }
            if spared >= 30 {
                self.remember(j, event, format!("{nd} stopped the truck for me on {road}. I was in {} early.", span(spared)));
            }
        }
        if carried >= 3 {
            self.remember(driver, event, format!("I brought {} down {road} in the back of the truck.", count(carried)));
        }
    }
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

fn count(n: usize) -> String {
    match n {
        0..=12 => ["nobody", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve"][n].into(),
        _ => n.to_string(),
    }
}

fn span(minutes: u64) -> String {
    match minutes {
        0..=1 => "a minute".into(),
        2..=49 => format!("{minutes} minutes"),
        50..=70 => "an hour".into(),
        71..=100 => "an hour and a half".into(),
        101..=135 => "two hours".into(),
        _ => format!("{} hours", (minutes + 30) / 60),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(stops: Vec<Stop>) -> Run {
        Run { serial: 0, truck: 0, driver: 0, from: 0, to: 1, start: 100, end: 130, pace: 20., bays: [0, 0], stops, planned: true, settled: false, event: None, bog: None, shed: None, fetch: None }
    }

    fn stop(at: f64, frac: f64, hold: f64, answer: Answer) -> Stop {
        Stop { who: 5, at, frac, pull: frac + 0.01, hold, answer, began: 60, took: 150., seat: 2, met: Met::Ahead }
    }

    #[test]
    fn a_truck_stands_while_someone_climbs_in_and_arrives_later_for_it() {
        let empty = run(vec![]);
        let one = run(vec![stop(110.4, 0.49, BOARD, Answer::Aboard)]);
        assert!((empty.arrives() - 120.4).abs() < 1e-9);
        assert_eq!(one.frac_at(110.5), (0.5, Some(0)));
        assert!(!one.moving(110.5) && one.moving(112.));
        assert!((one.arrives() - (empty.arrives() + BOARD)).abs() < 1e-6);
        // Rolling again from where it stood, not from where it would have been.
        let (f, held) = one.frac_at(110.4 + BOARD + 1.);
        assert!(held.is_none() && (f - 0.55).abs() < 1e-9);
    }

    #[test]
    fn driving_past_costs_the_truck_nothing() {
        let past = run(vec![stop(110.4, 0.49, 0., Answer::Passed(Why::Full))]);
        assert!((past.arrives() - run(vec![]).arrives()).abs() < 1e-9);
        assert!(past.frac_at(110.5).1.is_none());
    }

    #[test]
    fn a_bogged_truck_sits_then_jumps_and_is_late_by_the_wait() {
        let mut r = run(vec![]);
        r.bog = Some(Bog { at: 105.4, frac: 0.25, pull: 0.26, hold: 4., hands: vec![0], snow: false, sprawl: None, bot: false, aid: None, left: false, told: false, out: false });
        assert!((r.arrives() - (run(vec![]).arrives() + 4. - 0.01 * 20.)).abs() < 1e-6);
        assert_eq!(r.frac_at(107.), (0.25, None));
        assert!(!r.moving(107.) && r.bogged(107.).is_some_and(|b| b.stuck(107.)));
        // Out, and standing for whoever pushed to get back in.
        assert_eq!(r.frac_at(109.3), (0.26, None));
        assert!(!r.moving(109.3) && !r.bog.as_ref().unwrap().stuck(109.3));
        assert!(r.moving(109.5));
        for n in 0..8 {
            for m in n + 1..8 {
                let (a, b) = (Bog::place(n, 8), Bog::place(m, 8));
                assert!((a[0] - b[0]).hypot(a[1] - b[1]) > 0.55, "pushers {n} and {m} share a spot");
            }
        }
    }

    /// Three wet weeks: trucks bog, whoever is aboard pushes, and when
    /// the bot shoves one the truck and everyone in it arrive sooner.
    #[test]
    fn trucks_bog_in_the_wet_and_the_bot_can_shove_one_out() {
        let mut sim = Sim::new(42, EVERYONE);
        let mut seen = BTreeSet::new();
        let (mut freed, mut crews, mut last) = (0, 0, 0);
        let mut kinds = BTreeMap::<String, u32>::new();
        for minute in 1..=21 * 1440u64 {
            sim.advance(minute);
            for e in sim.s.events.iter().filter(|e| e.id > last && e.system == SYSTEM && matches!(e.kind.as_str(), "bogged" | "came out" | "pushed out by the bot")) {
                *kinds.entry(e.kind.clone()).or_default() += 1;
                println!("{:>2}d {:02}:{:02} {}", e.time / 1440, e.time % 1440 / 60, e.time % 60, e.detail);
                for l in &e.said {
                    println!("          {}: {}", sim.name(l.who), l.text);
                }
            }
            last = sim.s.events.iter().map(|e| e.id).max().unwrap_or(last).max(last);
            let live: Vec<(u32, Bog, Minute)> = sim.lift_runs().iter().filter(|r| !r.settled).filter_map(|r| r.bog.clone().map(|b| (r.serial, b, r.end))).collect();
            for (serial, b, end) in live {
                if !b.told || b.out || b.bot || !seen.insert(serial) {
                    continue;
                }
                crews += usize::from(b.hands.len() >= 2);
                if seen.len() % 2 == 0 {
                    let t = (minute as f64).max(b.at + BOG_DOWN) + 0.3;
                    if sim.rover_frees_truck(serial, t) {
                        freed += 1;
                        let r = sim.lift_runs().iter().find(|r| r.serial == serial).unwrap();
                        assert!(r.end <= end && r.arrives() + PARK <= r.end as f64 + 1e-6);
                        assert!(!sim.rover_frees_truck(serial, t), "freed twice");
                    }
                }
            }
            for r in sim.lift_runs().iter().filter(|r| !r.settled) {
                assert_eq!(sim.get(r.driver).end, r.end, "the driver arrives with the truck");
                for s in r.stops.iter().filter(|s| s.answer == Answer::Aboard && s.met == Met::Done) {
                    let a = sim.get(s.who);
                    if a.act == Travel && a.start == s.began {
                        assert_eq!(a.end, r.end, "{} arrives with the truck", sim.name(s.who));
                    }
                }
            }
        }
        println!("bogs {}, with a crew {crews}, freed by the bot {freed}, {kinds:?}, tips {}", seen.len(), sim.s.rover_kit.tips);
        assert!(seen.len() >= 6, "only {} bogs in three weeks", seen.len());
        assert!(crews >= 1, "nobody ever had help");
        assert!(freed >= 2 && kinds.get("pushed out by the bot").copied().unwrap_or(0) >= 2);
    }

    #[test]
    fn bed_places_do_not_share_a_spot() {
        let seats: Vec<[f64; 3]> = (0..14).map(seat_offset).collect();
        for a in 0..seats.len() {
            for b in a + 1..seats.len() {
                let gap = (seats[a][0] - seats[b][0]).hypot(seats[a][1] - seats[b][1]);
                assert!(gap > 0.2, "seats {a} and {b} are {gap} m apart");
            }
        }
    }

    /// Ten days of the whole island: trucks are driven, people are picked
    /// up, and everyone who was arrives when the truck does.
    #[test]
    fn the_last_one_down_brings_the_others() {
        let mut sim = Sim::new(42, EVERYONE);
        let (mut most, mut drives, mut kinds) = (0, 0, BTreeMap::<String, u32>::new());
        let mut seen = BTreeSet::new();
        for minute in 1..=10 * 1440u64 {
            sim.advance(minute);
            for r in sim.lift_runs() {
                let riders: Vec<&Stop> = r.stops.iter().filter(|s| s.answer == Answer::Aboard && s.met == Met::Done).collect();
                if !r.settled {
                    for s in &riders {
                        let a = sim.get(s.who);
                        if a.act == Travel && a.start == s.began {
                            assert_eq!(a.end, r.end, "{} is in the truck and arrives with it", sim.name(s.who));
                            assert!(sim.in_truck(s.who));
                        }
                    }
                    let mut places: Vec<u8> = r.aboard().map(|(_, seat)| seat).collect();
                    places.sort();
                    places.dedup();
                    assert_eq!(places.len(), r.aboard().count(), "two in one seat");
                }
                if r.settled && seen.insert(r.serial) {
                    drives += 1;
                    most = most.max(riders.len());
                    if let Some(e) = r.event.and_then(|e| sim.s.events.iter().find(|x| x.id == e)) {
                        println!("{:>2}d {:02}:{:02} {}", e.time / 1440, e.time % 1440 / 60, e.time % 60, e.detail);
                        for l in &e.said {
                            println!("          {}: {}", sim.name(l.who), l.text);
                        }
                    }
                }
            }
            for t in sim.trucks() {
                assert!(sim.s.data.rooms[t.parked].outdoor);
            }
        }
        for e in sim.s.events.iter().filter(|e| e.system == SYSTEM) {
            *kinds.entry(e.kind.clone()).or_default() += 1;
            if e.kind != "gave a lift" {
                println!("   {} | {}", e.kind, e.detail);
            }
        }
        println!("drives {drives}, lifts {}, most in one truck {most}, events kept {kinds:?}", sim.lifts_given());
        for t in sim.trucks() {
            println!("truck at {}", sim.s.data.rooms[t.parked].key);
        }
        assert!(drives >= 20, "only {drives} drives in ten days");
        assert!(sim.lifts_given() >= 10, "only {} lifts in ten days", sim.lifts_given());
        assert!(most >= 3, "never more than {most} in the truck");
    }
}
