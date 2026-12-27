//! Bicycles, and the people on them.
//!
//! About one resident in five has a bicycle, and anyone whose pastime is
//! cycling. It stands by the door of wherever its owner last got off it,
//! or on the rail of an open place. When its owner sets out from there on
//! their own, along a made way long enough to be worth a leg over the
//! saddle, they take it; they ride through a junction without getting off
//! when the errand goes on, and lean it by the door they were making for.
//! It gets them there in about a third of the time, and it is where they
//! left it afterwards: a bike ridden to the pier in the morning is at the
//! pier until somebody rides it home.
//!
//! How a ride goes is weight on two wheels (`ride`): the stretch as the
//! ground has it, what is lying on it, the rider's legs, how fast they
//! like to go and how much of the grip they believe in. Hills too steep
//! for the legs are walked, and a fall is let run as far as the rider's
//! nerve. Nothing chooses a spill. Someone who trusts a wet bend with
//! more than it has arrives with too much speed, and the front wheel
//! wanders (a foot down), or goes from under them (they run out of it),
//! or puts bike and rider on the road. A new rider misjudges more than an
//! old one, a bag swinging on the bars uses up the margin, and now and
//! then anybody's mind is somewhere else.
//!
//! What it leaves: a bruise and a mood, a front wheel out of true that
//! has to be pushed home and trued by the door next day, whoever saw it
//! coming over to pick the bike up, and a corner that remembers. The
//! rider gives that bend room for a fortnight. The third time in three
//! weeks that somebody comes off at one bend, the first of them nails a
//! board to a post there, the bend has their name from then on, and
//! everyone who rides past it slows down.
//!
//! What must stay true:
//! - The island's account is whole when a ride begins: how long it takes,
//!   where the rider is at each second and whether they come off. The
//!   picture (`sim_preview::cycling`) rides the same path with the same
//!   weight and decides nothing.
//! - A bicycle is in exactly one place, and only its owner moves it.
//! - Nobody is hurt beyond a bruise, a mood and a bent wheel.
use super::*;
use crate::dialogue::Line;
use crate::stories::Told;
use std::fmt::Write;

pub mod ride;
pub use ride::{Going, Lost, Path, Rider, Run, Slip, Terms, Why};

pub const SYSTEM: &str = "street";
/// Metres a second on foot, to and from the bike.
pub const WALK: f64 = 1.3;
/// Seconds to get a leg over, and to get it back.
pub const MOUNT: f64 = 2.6;
/// A stretch shorter than this is walked, with the bike alongside.
const WORTH: f64 = 45.;
/// And one longer than this is somebody else's kind of day.
const TOO_FAR: f64 = 2600.;
/// How many spills the island keeps.
const KEPT: usize = 80;
/// How long a rider gives a bend room after coming off at it.
const WARY: Minute = 14 * 1440;
/// A bent wheel is trued this long after it was bent, once it is home.
const TRUED_AFTER: Minute = 18 * 60;
/// This many off at one bend inside this long earns it a board.
const BOARD_AT: usize = 3;
const BOARD_SPAN: Minute = 21 * 1440;
/// Two spills this near each other are at the same bend, metres.
const SAME_BEND: f64 = 16.;
/// A rider gives a bend they know about this much room either side.
const HEED: f64 = 14.;
/// How long someone who has come off rides as if they might again.
const SHAKEN: Minute = 20 * 60;
/// How long a spill is being lived, for whoever is drawing it.
const LASTS: Minute = 4;

/// One bicycle.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bike {
    pub owner: Id,
    /// The room it stands at: by the door of an indoor one, on the rail
    /// of an open one.
    pub at: Id,
    /// Its place in the row there.
    pub slot: u8,
    /// The stretch it is being ridden along, if it is.
    #[serde(default)]
    pub leg: Option<OnLeg>,
    /// Stretches its owner has ridden: what they know of riding.
    pub rides: u32,
    #[serde(default)]
    pub falls: u32,
    /// The front wheel is out of true since this minute.
    #[serde(default)]
    pub buckled: Option<Minute>,
    /// The minute it last came to a stop still under its rider.
    #[serde(default)]
    pub rolled_in: Option<Minute>,
    /// Its owner came off it lately and is riding like it until then.
    #[serde(default)]
    pub shaken: Option<Minute>,
}

/// Why a bicycle is being pushed and not ridden.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Pushed {
    /// Somebody is walking beside them.
    Company,
    /// Arms too full to steer.
    Load,
    Wind,
    /// Snow or ice, and no taste for it.
    Weather,
    /// The front wheel is not round.
    Wheel,
    /// Only a few steps.
    Short,
    /// More of it too steep to ride than not.
    Hill,
}

impl Pushed {
    pub fn words(self) -> &'static str {
        match self {
            Pushed::Company => "walking the bicycle to keep someone company",
            Pushed::Load => "pushing the bicycle with their arms full",
            Pushed::Wind => "pushing the bicycle into the wind",
            Pushed::Weather => "pushing the bicycle through the snow",
            Pushed::Wheel => "pushing the bicycle home on a bent wheel",
            Pushed::Short => "wheeling the bicycle a few steps",
            Pushed::Hill => "pushing the bicycle up the hill",
        }
    }
}

/// One stretch being ridden. Everything the picture needs to ride it the
/// same way.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OnLeg {
    pub who: Id,
    pub from: Id,
    pub to: Id,
    pub start: Minute,
    pub end: Minute,
    /// The slot it left and the one kept for it at the far end.
    pub from_slot: u8,
    pub to_slot: u8,
    pub going: Going,
    pub rider: Rider,
    pub terms: Terms,
    /// Something hung on the bars.
    pub hung: bool,
    /// Why it is pushed the whole way, if it is.
    #[serde(default)]
    pub pushed: Option<Pushed>,
    /// The sections of road on this stretch that were broken up when the
    /// ride began.
    #[serde(default)]
    pub rough: Vec<u32>,
    /// The spill this ride ends in, if the tyres let go badly enough to
    /// be one.
    #[serde(default)]
    pub spill: Option<u32>,
}

/// A bike on the road and whoever was on it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Spill {
    pub serial: u32,
    pub who: Id,
    pub bike: usize,
    pub from: Id,
    pub to: Id,
    /// The minute the tyres let go, and how far into it.
    pub at: Minute,
    pub frac: f32,
    /// Where, and the way they were going (east, north).
    pub place: [f64; 3],
    pub heading: [f64; 2],
    pub lost: Lost,
    pub going: Going,
    pub hung: bool,
    /// The front wheel did not come out of it round.
    pub buckled: bool,
    /// Who was near enough to see.
    #[serde(default)]
    pub saw: Vec<Id>,
    /// Which of them came over.
    #[serde(default)]
    pub helper: Option<Id>,
    /// Whether it was laughed at, rider included.
    #[serde(default)]
    pub laughed: bool,
    /// The bend it happened at (`Cycling::corners`).
    #[serde(default)]
    pub corner: Option<usize>,
    /// The event that wrote it; 0 until the minute comes.
    #[serde(default)]
    pub event: u64,
    pub until: Minute,
    #[serde(default)]
    pub tale: Vec<(u64, String)>,
}

/// A bend somebody has come off at.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Corner {
    pub place: [f64; 3],
    /// The nearer end of the stretch it is on.
    pub room: Id,
    /// Who, and when.
    pub falls: Vec<(Id, Minute)>,
    /// The board: who put it up, when, and the event.
    #[serde(default)]
    pub board: Option<(Id, Minute, u64)>,
    /// What it is called since.
    #[serde(default)]
    pub name: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Cycling {
    #[serde(default)]
    pub bikes: Vec<Bike>,
    #[serde(default)]
    pub spills: Vec<Spill>,
    #[serde(default)]
    pub corners: Vec<Corner>,
    #[serde(default)]
    made: bool,
    #[serde(default)]
    next: u32,
}

impl Cycling {
    pub fn is_empty(&self) -> bool {
        !self.made
    }
}

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

/// What a rider's body is doing on a stretch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// On foot from where they were to the bike.
    WalkOut,
    Mount,
    Ride,
    /// Off and pushing it up something steep, or home with a bent wheel.
    Push,
    /// On the road, or getting up off it.
    Fallen,
    Dismount,
    /// On foot from the bike to where they are going.
    WalkIn,
}

/// One instant of a stretch: the bike and the rider's body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub bike: Waypoint,
    /// The way the bike points, radians from east toward north.
    pub heading: f64,
    pub person: Waypoint,
    pub facing: f64,
    /// 0 standing, 1 on the saddle.
    pub seated: f32,
    pub phase: Phase,
    /// How far through the phase, 0 to 1.
    pub t: f32,
    /// Metres a second, metres along the path and seconds into the ride.
    pub speed: f32,
    pub metres: f32,
    pub seconds: f32,
    pub braking: bool,
    /// Radians of turn per metre where the bike is; left is positive.
    pub bend: f32,
    /// Rise per metre where the bike is.
    pub grade: f32,
}

/// A stretch laid out for one ride: the walk to the bike, the path the
/// wheels take, the ride down it and the walk in.
#[derive(Clone, Debug)]
pub struct Lay {
    pub out: Vec<Waypoint>,
    pub path: Path,
    pub run: Run,
    pub back: Vec<Waypoint>,
    /// Seconds: on foot out, in the saddle or beside it, on foot in.
    pub t_out: f64,
    pub t_ride: f64,
    pub t_in: f64,
}

fn length(line: &[Waypoint]) -> f64 {
    line.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum()
}

fn along(line: &[Waypoint], metres: f64) -> (Waypoint, f64) {
    let mut left = metres.max(0.);
    let mut heading = 0.;
    for w in line.windows(2) {
        let (a, b) = (w[0], w[1]);
        let span = (b[0] - a[0]).hypot(b[1] - a[1]);
        if span < 1e-6 {
            continue;
        }
        heading = (b[1] - a[1]).atan2(b[0] - a[0]);
        if left <= span {
            let u = left / span;
            return (std::array::from_fn(|k| a[k] + (b[k] - a[k]) * u), heading);
        }
        left -= span;
    }
    (line.last().copied().unwrap_or_default(), heading)
}

impl Content {
    /// Whether a bicycle can be leant here: an open place, or a room with
    /// a door of its own onto one.
    pub fn bike_stands_at(&self, room: Id) -> bool {
        let r = &self.rooms[room];
        if r.outdoor {
            return !matches!(r.portal, Portal::Sea | Portal::Ferry);
        }
        matches!(r.portal, Portal::Door) && self.door(room).is_some() && self.rooms[r.parent].outdoor && !crate::inn::is_guest_room(r)
    }

    /// Where a bicycle in `slot` stands at `room`, and the way it points.
    /// By a door it leans along the wall beside it; in an open place it
    /// stands in a row a few steps off the middle.
    pub fn bike_stand(&self, room: Id, slot: u8) -> (Waypoint, f64) {
        let r = &self.rooms[room];
        let n = f64::from(slot);
        if !r.outdoor && self.door(room).is_some() {
            let yaw = self.yaw(room);
            let (s, c) = yaw.sin_cos();
            let local = |x: f64, y: f64| [r.x + x * c + y * s, r.y - x * s + y * c, r.z];
            let gap = if self.people.iter().any(|p| p.machine.is_some() && p.home == room) { 3.6 } else { 2.1 };
            let reach = gap + 0.62 * n;
            let side = if r.door_x + reach + 1. <= r.width / 2. || r.door_x - reach - 1. < -r.width / 2. { 1. } else { -1. };
            return (local(r.door_x + side * reach, r.depth / 2. + 0.42), -yaw);
        }
        let [x, y, z] = self.anchor(room);
        let heading = if r.parent != room && self.rooms[r.parent].outdoor { self.leg(room, r.parent).sample(0.02).1 } else { 0. };
        let (s, c) = heading.sin_cos();
        let (back, across) = (-1.2 - 0.62 * n, -3.1);
        ([x + c * back - s * across, y + s * back + c * across, z], heading + std::f64::consts::FRAC_PI_2)
    }

    /// Whether the stretch between two rooms can be ridden at all.
    pub fn bike_way(&self, from: Id, to: Id) -> bool {
        if from == to || !self.adjacent(from, to) || self.ferry_between(from, to).is_some() || self.ferry_bypass_leg(from, to).is_some() {
            return false;
        }
        let (a, b) = (&self.rooms[from], &self.rooms[to]);
        let child = if a.parent == to { a } else { b };
        if matches!(child.portal, Portal::Stairs | Portal::Sea | Portal::Ferry) || !(a.outdoor || b.outdoor) {
            return false;
        }
        let metres = self.leg(from, to).length();
        self.bike_stands_at(from) && self.bike_stands_at(to) && metres < TOO_FAR
    }

    /// Whether a place on the stretch between two rooms is made road in
    /// good repair; `worn` says which sections are broken up.
    fn bike_paved(&self, from: Id, to: Id, x: f64, y: f64, worn: &dyn Fn(usize) -> bool) -> bool {
        let streets = self.streets();
        self.approach(from, to)
            .iter()
            .map(|&s| {
                let (a, b) = (streets[s].a, streets[s].b);
                let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                let len2 = (dx * dx + dy * dy).max(1e-9);
                let u = (((x - a[0]) * dx + (y - a[1]) * dy) / len2).clamp(0., 1.);
                ((x - a[0] - dx * u).hypot(y - a[1] - dy * u), streets[s].road && !worn(s))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .is_some_and(|(_, road)| road)
    }

    /// The line the wheels take along a stretch, and the walks at either
    /// end of it. `height` is the ground's own.
    fn bike_lines(&self, leg: &OnLeg) -> (Vec<Waypoint>, Vec<[f64; 2]>, Vec<Waypoint>) {
        let points = self.leg(leg.from, leg.to).points();
        let (from, to) = (&self.rooms[leg.from], &self.rooms[leg.to]);
        let flank = |(at, heading): (Waypoint, f64)| -> Waypoint {
            let (s, c) = heading.sin_cos();
            [at[0] - s * 0.5, at[1] + c * 0.5, at[2]]
        };
        // An indoor end's first four points are the room, the inside of
        // the door, the door and a step outside it.
        let skip_from = if from.outdoor { 1 } else { 4.min(points.len().saturating_sub(1)) };
        let skip_to = if to.outdoor { 1 } else { 4.min(points.len().saturating_sub(1)) };
        let mid = &points[skip_from.min(points.len())..points.len().saturating_sub(skip_to).max(skip_from.min(points.len()))];
        let mut wheels: Vec<[f64; 2]> = Vec::with_capacity(mid.len() + 2);
        let mut out = vec![];
        let mut back = vec![];
        if leg.terms.rolling {
            wheels.push([points[0][0], points[0][1]]);
        } else {
            let stand = self.bike_stand(leg.from, leg.from_slot);
            out.extend_from_slice(&points[..if from.outdoor { 1 } else { skip_from }]);
            out.push(flank(stand));
            wheels.push([stand.0[0], stand.0[1]]);
            if !from.outdoor {
                // Out from the wall to the step before turning along the way.
                wheels.push([points[skip_from - 1][0], points[skip_from - 1][1]]);
            }
        }
        wheels.extend(mid.iter().map(|p| [p[0], p[1]]));
        let last = points[points.len() - 1];
        if leg.terms.through {
            wheels.push([last[0], last[1]]);
        } else {
            let stand = self.bike_stand(leg.to, leg.to_slot);
            if !to.outdoor {
                let step = points[points.len() - skip_to];
                wheels.push([step[0], step[1]]);
            }
            wheels.push([stand.0[0], stand.0[1]]);
            back.push(flank(stand));
            back.extend_from_slice(&points[points.len() - if to.outdoor { 1 } else { skip_to }..]);
        }
        (out, wheels, back)
    }

    /// The ground a ride goes over: the same for every rider who leaves
    /// the same place for the same place on the same terms.
    pub fn bike_course(&self, height: &dyn Fn(f64, f64) -> f64, leg: &OnLeg) -> Course {
        let (out, wheels, back) = self.bike_lines(leg);
        let worn = |s: usize| leg.rough.contains(&(s as u32));
        let path = Path::new(&wheels, height, &|x, y| self.bike_paved(leg.from, leg.to, x, y, &worn));
        Course { out, path, back }
    }
}

/// The walk to the bike, the line the wheels take and the walk in.
#[derive(Clone, Debug, Default)]
pub struct Course {
    pub out: Vec<Waypoint>,
    pub path: Path,
    pub back: Vec<Waypoint>,
}

/// What makes two rides go over the same ground.
pub type CourseKey = (Id, Id, bool, bool, u8, u8, Vec<u32>);

impl OnLeg {
    pub fn course_key(&self) -> CourseKey {
        (self.from, self.to, self.terms.rolling, self.terms.through, self.from_slot, self.to_slot, self.rough.clone())
    }
}

impl Course {
    /// This ground, ridden as `leg` describes.
    pub fn lay(&self, leg: &OnLeg) -> Lay {
        let run = ride::run(&self.path, leg.rider, leg.going, &leg.terms);
        let t_out = if self.out.is_empty() { 0. } else { length(&self.out) / WALK + MOUNT };
        let t_in = if self.back.is_empty() { 0. } else { length(&self.back) / WALK + MOUNT };
        let t_ride = f64::from(run.total);
        Lay { out: self.out.clone(), path: self.path.clone(), run, back: self.back.clone(), t_out, t_ride, t_in }
    }
}

impl Lay {
    /// Seconds the whole stretch takes, door to door.
    pub fn total(&self) -> f64 {
        self.t_out + self.t_ride + self.t_in
    }

    /// Whole minutes it is given on the island's clock.
    pub fn minutes(&self) -> Minute {
        (self.total() / 60.).ceil().max(1.) as Minute
    }

    /// How much slower than its own seconds the stretch is lived, so that
    /// it ends on the minute.
    pub fn stretch(&self, leg: &OnLeg) -> f64 {
        ((leg.end.saturating_sub(leg.start)) as f64 * 60. / self.total().max(1.)).max(0.2)
    }

    /// Island seconds after the stretch began at which the tyres let go.
    pub fn lost_at(&self, leg: &OnLeg) -> Option<f64> {
        self.run.lost.map(|l| (self.t_out + f64::from(l.seconds)) * self.stretch(leg))
    }

    /// The bike and the rider `seconds` of island time into the stretch.
    pub fn pose(&self, leg: &OnLeg, seconds: f64) -> Pose {
        let s = (seconds / self.stretch(leg)).clamp(0., self.total());
        let bike_at = |m: f64| {
            let (at, dir) = self.path.place(m);
            (at, dir[1].atan2(dir[0]))
        };
        let blank = |bike: Waypoint, heading: f64| Pose {
            bike,
            heading,
            person: bike,
            facing: heading,
            seated: 0.,
            phase: Phase::Ride,
            t: 0.,
            speed: 0.,
            metres: 0.,
            seconds: 0.,
            braking: false,
            bend: 0.,
            grade: 0.,
        };
        let side = |bike: Waypoint, heading: f64| -> Waypoint {
            let (sn, c) = heading.sin_cos();
            [bike[0] - sn * 0.5, bike[1] + c * 0.5, bike[2]]
        };
        let smooth = |t: f64| {
            let t = t.clamp(0., 1.);
            t * t * (3. - 2. * t)
        };
        if s < self.t_out {
            let (bike, heading) = bike_at(0.);
            let walk = self.t_out - MOUNT;
            if s < walk {
                let (person, facing) = along(&self.out, s * WALK);
                return Pose { person, facing, phase: Phase::WalkOut, t: (s / walk.max(0.01)) as f32, ..blank(bike, heading) };
            }
            let u = (s - walk) / MOUNT;
            let from = side(bike, heading);
            let person = std::array::from_fn(|k| from[k] + (bike[k] - from[k]) * smooth(u));
            return Pose { person, seated: smooth(u) as f32, phase: Phase::Mount, t: u as f32, ..blank(bike, heading) };
        }
        let r = s - self.t_out;
        if r < self.t_ride || self.back.is_empty() {
            let r = r.min(self.t_ride);
            let (metres, speed, k) = self.run.at(&self.path, r as f32);
            let (bike, heading) = bike_at(metres);
            let lost = self.run.lost.filter(|l| l.slip != Slip::Dab && r as f32 >= l.seconds && (r as f32) < l.seconds + ride::cost(l.slip) as f32);
            let pushed = self.run.pushed.get(k).copied().unwrap_or(false);
            let mut pose = Pose {
                speed,
                metres: metres as f32,
                seconds: r as f32,
                braking: self.run.braked.get(k).copied().unwrap_or(false),
                bend: self.path.bend.get(k).copied().unwrap_or(0.) as f32,
                grade: self.path.grade.get(k).copied().unwrap_or(0.) as f32,
                seated: 1.,
                t: (r / self.t_ride.max(0.01)) as f32,
                ..blank(bike, heading)
            };
            if let Some(l) = lost {
                pose.phase = Phase::Fallen;
                pose.seated = 0.;
                pose.speed = 0.;
                pose.person = side(bike, heading);
                pose.t = ((r as f32 - l.seconds) / ride::cost(l.slip) as f32).clamp(0., 1.);
            } else if pushed {
                pose.phase = Phase::Push;
                pose.seated = 0.;
                pose.person = side(bike, heading);
            }
            return pose;
        }
        let e = r - self.t_ride;
        let (bike, heading) = bike_at(f64::MAX);
        if e < MOUNT {
            let u = e / MOUNT;
            let to = side(bike, heading);
            let person = std::array::from_fn(|k| bike[k] + (to[k] - bike[k]) * smooth(u));
            return Pose { person, seated: 1. - smooth(u) as f32, phase: Phase::Dismount, t: u as f32, ..blank(bike, heading) };
        }
        let (person, facing) = along(&self.back, (e - MOUNT) * WALK);
        Pose { person, facing, phase: Phase::WalkIn, t: ((e - MOUNT) / (self.t_in - MOUNT).max(0.01)) as f32, ..blank(bike, heading) }
    }
}

/// How much of a grown body someone of this age is.
fn grown(age: u32) -> f64 {
    match age {
        0..=12 => 0.55 + 0.035 * f64::from(age),
        13..=17 => 0.9 + 0.02 * f64::from(age - 13),
        _ => 1.,
    }
}

impl Sim {
    pub fn bikes(&self) -> &[Bike] {
        &self.s.cycling.bikes
    }

    /// Every spill the island still remembers, oldest first.
    pub fn bike_spills(&self) -> &[Spill] {
        &self.s.cycling.spills
    }

    pub fn bike_corners(&self) -> &[Corner] {
        &self.s.cycling.corners
    }

    /// The bicycle this resident is on a stretch with, and the stretch.
    pub fn bike_under(&self, i: Id) -> Option<(usize, &OnLeg)> {
        self.s.cycling.bikes.iter().enumerate().find_map(|(k, b)| b.leg.as_ref().filter(|l| l.who == i).map(|l| (k, l)))
    }

    /// The bicycle this resident owns.
    pub fn bike_of(&self, i: Id) -> Option<usize> {
        self.s.cycling.bikes.iter().position(|b| b.owner == i)
    }

    pub(crate) fn bike_ground(&self) -> &geography::ground::Ground {
        self.bike_ground.get_or_init(|| geography::ground::Ground::new(self.s.seed, &self.s.data))
    }

    /// A stretch laid out for a ride, on the island's own ground.
    pub fn bike_lay(&self, leg: &OnLeg) -> Lay {
        let key = leg.course_key();
        let mut courses = self.bike_courses.lock().unwrap_or_else(|e| e.into_inner());
        if !courses.contains_key(&key) {
            if courses.len() > 4000 {
                courses.clear();
            }
            let ground = self.bike_ground();
            courses.insert(key.clone(), std::sync::Arc::new(self.s.data.bike_course(&|x, y| ground.height(x, y), leg)));
        }
        let course = courses[&key].clone();
        drop(courses);
        course.lay(leg)
    }

    /// What is under the tyres now.
    pub fn bike_going(&self) -> Going {
        let now = self.s.clock.now;
        let w = self.weather();
        let snow = self.town_snow_cm();
        let lately = (1..=3).any(|h| self.weather_at(now.saturating_sub(h * 60)).precip);
        if w.celsius <= -1 && (snow >= 0.5 || w.precip || lately) {
            Going::Ice
        } else if snow >= 2. {
            Going::Snow
        } else if w.precip || lately {
            Going::Wet
        } else {
            Going::Dry
        }
    }

    /// The first slot free at a room, counting bikes on their way to it.
    fn bike_slot(&self, room: Id, but: usize) -> u8 {
        let taken: BTreeSet<u8> = self
            .s
            .cycling
            .bikes
            .iter()
            .enumerate()
            .filter(|(k, _)| *k != but)
            .filter_map(|(_, b)| match &b.leg {
                Some(l) if l.to == room && !l.terms.through => Some(l.to_slot),
                Some(_) => None,
                None => (b.at == room).then_some(b.slot),
            })
            .collect();
        (0..=u8::MAX).find(|s| !taken.contains(s)).unwrap_or(0)
    }

    /// Who has a bicycle when the island begins: everyone whose pastime
    /// it is, and about one in five of the rest, more of the young.
    fn make_bikes(&mut self) {
        let seed = self.s.seed;
        let d = &self.s.data;
        let mut bikes: Vec<Bike> = vec![];
        for p in d.active_residents() {
            if p.machine.is_some() || p.needs_step_free_path || p.born_at.is_some() || p.age < 8 || !d.bike_stands_at(p.home) {
                continue;
            }
            let roll = draw(seed, p.id * 53 + 11, 77) % 100;
            let share = match p.age {
                8..=17 => 42,
                18..=64 => 20,
                _ => 7,
            };
            let keen = p.likes == "cycling";
            if !keen && roll >= share {
                continue;
            }
            // Years in the saddle, as stretches ridden.
            let years = draw(seed, p.id * 53 + 12, 77) % 100;
            let rides = match p.age {
                8..=12 => years / 3,
                13..=17 => 30 + years,
                _ => 60 + years * 5,
            } as u32
                + if keen { 500 } else { 0 };
            let slot = bikes.iter().filter(|b| b.at == p.home).count() as u8;
            bikes.push(Bike { owner: p.id, at: p.home, slot, leg: None, rides, falls: 0, buckled: None, rolled_in: None, shaken: None });
        }
        self.s.cycling.bikes = bikes;
        self.s.cycling.made = true;
    }

    /// Kilograms of a resident (`sweep.rs` weighs them the same way).
    fn bike_weight(&self, i: Id) -> f64 {
        let d = &self.s.data;
        let p = &d.people[i];
        let frame = match d.bodies[p.body].key.as_str() {
            "engineered-seal" => 92.,
            "engineered-dragon" => 88.,
            "engineered-wolf" => 80.,
            "engineered-lynx" => 66.,
            "engineered-otter" => 62.,
            "engineered-fox" => 60.,
            _ => 70.,
        };
        let broad = match p.build.as_str() {
            "broad" => 1.1,
            "narrow" => 0.92,
            _ => 1.,
        };
        let g = grown(p.age);
        frame * broad * g * g * g
    }

    /// How much someone lets a bicycle run: 0 rides the brakes, 1 does not
    /// know where they are.
    pub fn bike_dash(&self, i: Id) -> f64 {
        let p = &self.s.data.people[i];
        let own = (draw(self.s.seed, i * 59 + 7, 3) % 1000) as f64 / 1000.;
        let age = match p.age {
            0..=12 => 0.1,
            13..=19 => 0.22,
            20..=64 => 0.,
            _ => -0.3,
        };
        (own * 0.85 + age).clamp(0., 1.)
    }

    /// Whoever is on the saddle, as the bike feels them on this ride.
    fn bike_rider(&self, i: Id, rides: u32, hung: bool, going: Going) -> Rider {
        let now = self.s.clock.now;
        let d = &self.s.data;
        let p = &d.people[i];
        let body = self.bike_weight(i);
        let skill = 1. - (-f64::from(rides) / 140.).exp();
        let dash = self.bike_dash(i);
        let frail = match p.age {
            0..=11 => 0.78,
            12..=64 => 1.,
            _ => 0.82,
        };
        let w = self.weather();
        let blown = match w.wind_kmh {
            50.. => 0.8,
            35.. => 0.4,
            _ => 0.,
        };
        let cruise = ((3.8 + 0.9 * skill + 0.7 * dash) * frail - if hung { 0.4 } else { 0. } - blown).max(2.6);
        // Now and then anybody's mind is somewhere else; more often on a
        // bad day.
        let u = (draw(self.s.seed, i * 61 + 3, now) % 10_000) as f64 / 10_000.;
        let low = self.get(i).emotion < -250;
        let lapse = 0.7 * u.powi(if low { 5 } else { 8 });
        let trust = 1.
            + lapse
            + match going {
                Going::Dry => 0.1 * (1. - skill),
                Going::Wet => 0.34 * (1. - skill) + 0.14 * dash,
                Going::Snow | Going::Ice => 0.7 * (1. - skill) + 0.3 * dash,
            };
        let dark = self.sun_altitude() < -4.;
        let heavy_tail = matches!(d.bodies[p.body].key.as_str(), "engineered-dragon" | "engineered-otter" | "engineered-seal");
        Rider {
            kg: body + if hung { 6. } else { 0. },
            watts: body * 2.1 * frail,
            cruise,
            nerve: cruise + 0.6 + 2.6 * dash,
            trust,
            margin: 0.6 + 0.36 * dash,
            sight: (4.6 - 1.4 * (1. - skill) - if dark { 1. } else { 0. } - if w.fog { 1.4 } else { 0. }).max(1.6),
            wobble: if hung { 0.2 } else { 0. } + if heavy_tail { 0.05 } else { 0. } + 0.08 * (1. - skill),
        }
    }

    /// Whether `i` takes their bicycle for the step from `here` to `next`,
    /// and if so on what terms and how many minutes it will take.
    pub(crate) fn choose_bike(&self, i: Id, here: Id, next: Id, plan: &Plan, access: &Access) -> Option<(usize, OnLeg, Option<Minute>)> {
        let d = &self.s.data;
        let now = self.s.clock.now;
        let k = self.bike_of(i)?;
        let bike = &self.s.cycling.bikes[k];
        let w = self.weather();
        if bike.at != here
            || bike.leg.is_some()
            || access.mode != Mode::Foot
            || plan.act == Supply
            || self.get(i).order.is_some()
            || self.clinic_recovery_pending(i)
            || self.clinic_role(i).is_some()
            || self.driving_freight(i, here, next)
            || self.get(i).carried.is_some_and(|c| c.lifted != u64::MAX)
            || !d.bike_way(here, next)
        {
            return None;
        }
        let going = self.bike_going();
        let dash = self.bike_dash(i);
        let armful = self.armful(i);
        let hung = armful > 0 || !self.carried_stores(i).is_empty();
        // With somebody walking beside them, with their arms full, in a
        // gale, over a broken road, or on snow and ice (for all but the
        // ones who like it), the bicycle comes too but is pushed.
        let beside = if bike.buckled.is_some() {
            Some(Pushed::Wheel)
        } else if plan.peer.is_some() {
            Some(Pushed::Company)
        } else if armful >= 3 {
            Some(Pushed::Load)
        } else if w.wind_kmh >= 62 {
            Some(Pushed::Wind)
        } else if matches!(going, Going::Snow | Going::Ice) && (dash < 0.62 || bike.shaken.is_some_and(|until| now < until)) {
            Some(Pushed::Weather)
        } else {
            None
        };
        let rolling = bike.rolled_in == Some(now) && beside.is_none();
        let metres = d.leg(here, next).length();
        // Riding on past the far end, if the errand goes further and the
        // next stretch is one a bike can take.
        let through = plan.to != next
            && d.rooms[next].outdoor
            && access.path.iter().position(|&r| r == next).and_then(|at| access.path.get(at + 1)).is_some_and(|&after| d.bike_way(next, after));
        let foot = self.paced_minutes(i, self.leg_minutes(here, next));
        let mut terms = Terms { rolling, through, ..Terms::default() };
        let mut rider = self.bike_rider(i, bike.rides, hung, going);
        if bike.shaken.is_some_and(|until| now < until) {
            // Lately off it: nothing is taken on trust and nothing is let run.
            rider.trust = 1.;
            rider.margin = rider.margin.min(0.58);
            rider.nerve = rider.cruise;
        }
        let mut leg = OnLeg {
            who: i,
            from: here,
            to: next,
            start: now,
            end: now + 1,
            from_slot: bike.slot,
            to_slot: self.bike_slot(next, k),
            going,
            rider,
            terms: terms.clone(),
            hung,
            pushed: None,
            rough: d.approach(here, next).iter().filter(|&&s| self.s.surfaces[s].worn != 0).map(|&s| s as u32).collect(),
            spill: None,
        };
        // A few steps are not worth a leg over the saddle, unless they are
        // the first or the last of a longer way.
        let short = metres < WORTH && !through && !rolling;
        if let Some(why) = beside.or(short.then_some(Pushed::Short)) {
            leg.pushed = Some(why);
            terms.walked = true;
            terms.rolling = false;
            terms.through = false;
            leg.terms = terms;
            return Some((k, leg, None));
        }
        // The bends this rider knows to give room: any with a board up,
        // and any they have come off at lately.
        let knows: Vec<[f64; 3]> = self
            .s
            .cycling
            .corners
            .iter()
            .filter(|c| c.board.is_some() || c.falls.iter().any(|&(who, at)| who == i && now < at + WARY))
            .map(|c| c.place)
            .collect();
        let mut lay = self.bike_lay(&leg);
        if !knows.is_empty() {
            for (s, at) in lay.path.at.iter().enumerate() {
                if knows.iter().any(|c| (c[0] - at[0]).hypot(c[1] - at[1]) < HEED) {
                    terms.heed.push(s as u16);
                }
            }
            if !terms.heed.is_empty() {
                leg.terms = terms.clone();
                lay = self.bike_lay(&leg);
            }
        }
        // A wheel that hits the road hard enough does not stay round, and
        // the rest of the way is on foot.
        if let Some(l) = lay.run.lost
            && l.slip == Slip::Down
            && l.speed > 4.6
            && draw(self.s.seed, i * 67 + 9, now) % 100 < 45
        {
            terms.walk_after = true;
            leg.terms = terms;
            leg.end = now + 1;
            lay = self.bike_lay(&leg);
        }
        let minutes = lay.minutes();
        // Pushed up more of it than is ridden, it is no quicker than walking.
        if minutes > foot {
            leg.terms = Terms { walked: true, ..Terms::default() };
            leg.pushed = Some(Pushed::Hill);
            return Some((k, leg, None));
        }
        leg.end = now + minutes;
        Some((k, leg, Some(minutes)))
    }

    /// The saddle is taken: the bike leaves its place, and if the ride
    /// ends on the road, that is written down for when the minute comes.
    pub(crate) fn mount_bike(&mut self, k: usize, leg: OnLeg) {
        let lay = self.bike_lay(&leg);
        let mut leg = leg;
        if let (Some(lost), Some(at)) = (lay.run.lost.filter(|l| l.slip != Slip::Dab), lay.lost_at(&leg)) {
            let serial = self.s.cycling.next;
            self.s.cycling.next += 1;
            let (place, dir) = lay.path.place(f64::from(lost.metres));
            let minute = leg.start + (at / 60.) as Minute;
            self.s.cycling.spills.push(Spill {
                serial,
                who: leg.who,
                bike: k,
                from: leg.from,
                to: leg.to,
                at: minute.min(leg.end.saturating_sub(1)).max(leg.start),
                frac: ((at / 60.).fract()) as f32,
                place,
                heading: dir,
                lost,
                going: leg.going,
                hung: leg.hung,
                buckled: leg.terms.walk_after,
                saw: vec![],
                helper: None,
                laughed: false,
                corner: None,
                event: 0,
                until: minute + LASTS,
                tale: vec![],
            });
            let extra = self.s.cycling.spills.len().saturating_sub(KEPT);
            self.s.cycling.spills.drain(..extra);
            leg.spill = Some(serial);
        }
        let bike = &mut self.s.cycling.bikes[k];
        bike.rolled_in = None;
        bike.leg = Some(leg);
    }

    /// The stretch is over, or was given up. Arrived, the bike is at the
    /// far end; given up, it is back where it started.
    pub(crate) fn release_bike(&mut self, i: Id, arrival: Option<Id>) {
        let now = self.s.clock.now;
        let Some(k) = self.s.cycling.bikes.iter().position(|b| b.leg.as_ref().is_some_and(|l| l.who == i)) else { return };
        let Some(leg) = self.s.cycling.bikes[k].leg.take() else { return };
        match arrival {
            Some(to) if to == leg.to => {
                let slot = if leg.terms.through { self.bike_slot(to, k) } else { leg.to_slot };
                let bike = &mut self.s.cycling.bikes[k];
                bike.at = to;
                bike.slot = slot;
                bike.rides += 1;
                bike.rolled_in = leg.terms.through.then_some(now);
            }
            _ => {
                // A spill that had not happened yet does not.
                if let Some(serial) = leg.spill {
                    self.s.cycling.spills.retain(|s| s.serial != serial || s.event != 0);
                }
            }
        }
    }

    /// Whether this resident is on or beside their bicycle on a stretch.
    pub fn on_bike(&self, i: Id) -> bool {
        self.bike_under(i).is_some()
    }

    /// Each minute: the island's bicycles are made the first time, spills
    /// whose minute has come are written, and bent wheels are trued.
    pub(crate) fn update_cycling(&mut self) {
        if !self.s.cycling.made {
            self.make_bikes();
        }
        let now = self.s.clock.now;
        let due: Vec<u32> = self.s.cycling.spills.iter().filter(|s| s.event == 0 && s.at <= now).map(|s| s.serial).collect();
        for serial in due {
            self.write_spill(serial);
        }
        if now % 30 == 0 {
            for k in 0..self.s.cycling.bikes.len() {
                let b = &self.s.cycling.bikes[k];
                let Some(since) = b.buckled else { continue };
                let owner = b.owner;
                let home = self.s.data.people[owner].home;
                let a = self.get(owner);
                if b.leg.is_some() || b.at != home || a.room != home || now < since + TRUED_AFTER || matches!(a.act, Sleep | Travel) || !(8 * 60..20 * 60).contains(&(now % 1440)) {
                    continue;
                }
                self.s.cycling.bikes[k].buckled = None;
                let name = self.s.data.people[owner].name.clone();
                let detail = format!("{name} had the bicycle upside down on its saddle by the door and trued the front wheel with a spoke key, a boot and one eye shut.");
                let parent = self.s.cycling.spills.iter().rev().find(|s| s.who == owner && s.buckled).map(|s| s.serial);
                let cause: Vec<u64> = parent.and_then(|p| self.s.cycling.spills.iter().find(|s| s.serial == p)).map(|s| s.event).filter(|&e| e > 0).into_iter().collect();
                let event = self.log(owner, SYSTEM, "trued the wheel", None, detail.clone(), Payload::Cycling { serial: parent.unwrap_or(u32::MAX) }, cause);
                if let Some(p) = parent
                    && let Some(s) = self.s.cycling.spills.iter_mut().find(|s| s.serial == p)
                {
                    s.tale.push((event, detail));
                }
            }
        }
    }

    /// The minute a spill happens: who saw, who came over, what was said,
    /// and what the bend makes of it.
    fn write_spill(&mut self, serial: u32) {
        let Some(at) = self.s.cycling.spills.iter().position(|s| s.serial == serial) else { return };
        let s = self.s.cycling.spills[at].clone();
        let seed = self.s.seed;
        let now = self.s.clock.now;
        let i = s.who;
        let roll = |salt: usize, n: u64| draw(seed, i * 71 + salt, s.at + u64::from(serial) * 17) % n;
        let d = &self.s.data;
        let me = &d.people[i];
        let name = first(&me.name).to_string();
        // Anyone on the same stretch within a shout, and anyone standing
        // about at the nearer end if that is close.
        let near = |p: Waypoint| (p[0] - s.place[0]).hypot(p[1] - s.place[1]);
        let mut saw: Vec<Id> = vec![];
        for j in 0..self.agents.len() {
            if j == i || !self.on_foot(j) {
                continue;
            }
            let a = self.get(j);
            if d.rooms[a.room].town != d.rooms[s.from].town {
                continue;
            }
            if a.act == Travel && a.room != a.target && a.end > a.start && d.travel_step(a.room, a.target, a.crossing) {
                let t = (now - a.start) as f64 / (a.end - a.start) as f64;
                let (p, _) = d.travel_leg(a.room, a.target, a.crossing).sample(t.clamp(0., 1.));
                if near(p) < 45. {
                    saw.push(j);
                }
            } else if matches!(a.act, Wait | Talk | Work | Service | Personal) && a.seat.is_none() && d.rooms[a.room].outdoor && near(d.anchor(a.room)) < 40. {
                saw.push(j);
            }
        }
        saw.truncate(4);
        let bond = |x: Id, y: Id| self.get(x).bonds.get(&y).map_or(0, |b| b.trust);
        let helper = saw.iter().copied().find(|&j| d.people[j].community >= 55 || bond(j, i) >= 3);
        let down = s.lost.slip == Slip::Down;
        let laughed = !down && saw.iter().any(|&j| bond(j, i) + bond(i, j) >= 4) || (!down && saw.is_empty() && roll(1, 100) < 30);

        // Which bend it was.
        let corner = self.s.cycling.corners.iter().position(|c| (c.place[0] - s.place[0]).hypot(c.place[1] - s.place[1]) < SAME_BEND);
        let nearer = if near(d.anchor(s.from)) <= near(d.anchor(s.to)) { s.from } else { s.to };
        let known = corner.and_then(|c| self.s.cycling.corners[c].name.clone());
        let place = match &known {
            Some(n) => n.clone(),
            None => format!("the bend by {}", d.rooms[nearer].spoken()),
        };

        // The account.
        let kmh = (s.lost.speed * 3.6).round() as u32;
        let under = match s.going {
            Going::Dry => "dry gravel",
            Going::Wet => "wet gravel",
            Going::Snow => "packed snow",
            Going::Ice => "ice",
        };
        let mut detail = match (s.lost.why, s.lost.slip) {
            (Why::Brake, _) => format!("{} came down the hill toward {place} with both brakes on and the back wheel locked on {under}; it came round past the front.", me.name),
            (Why::Bend, Slip::Down) => format!("{} came into {place} at {kmh} km/h on {under}. The front wheel let go and the bicycle went one way along the road and {name} the other.", me.name),
            _ => format!("{} leaned into {place} on {under} and the bicycle went out from underneath; {name} ran four steps out of it and stayed up.", me.name),
        };
        if s.hung {
            write!(detail, " What was hanging on the handlebars had swung the wheel.").unwrap();
        }
        if s.lost.grade < -0.05 && s.lost.why == Why::Bend {
            write!(detail, " The hill had given more speed than the brakes took back.").unwrap();
        }
        if s.buckled {
            write!(detail, " The front wheel is not round any more.").unwrap();
        }
        let before = corner.map_or(0, |c| self.s.cycling.corners[c].falls.iter().filter(|&&(who, _)| who == i).count());
        if before >= 1 {
            write!(detail, " It is not the first time for {name} at that bend.").unwrap();
        }
        match (helper, saw.len()) {
            (Some(h), _) => write!(detail, " {} came over and stood the bicycle up.", d.people[h].name).unwrap(),
            (None, 0) => write!(detail, " Nobody saw.").unwrap(),
            (None, _) => write!(detail, " {} saw the whole of it.", d.people[saw[0]].name).unwrap(),
        }
        let pick = roll(2, 4) as usize;
        let mut said: Vec<Line> = vec![];
        let cry: &str = match (s.lost.slip, s.going) {
            (Slip::Down, Going::Ice | Going::Snow) => ["Whoa, whoa, wh—", "Ice! That's ice!", "No no no no—", "Agh! Where did the road go?"][pick],
            (Slip::Down, _) => ["Ow! My elbow. And my pride.", "Oof. That bend moved.", "Agh! Is the bike all right?", "Ow, ow, ow. Nobody look."][pick],
            _ => ["Hup! Still on my feet!", "Whoa! Saved it. Sort of.", "Ha! Did anyone see that?", "Nope, nope, nope. Fine. I'm fine."][pick],
        };
        said.push(Line { who: i, text: cry.into() });
        if let Some(h) = helper {
            let text = match (down, s.buckled) {
                (true, true) => ["That wheel's a potato crisp. You all right?", "Up you come. The bike's had the worst of it.", "Sit a minute. That wheel's going nowhere.", "You're in one piece. The wheel's in a different shape."][pick],
                (true, false) => ["Up you come. Anything broken?", "I heard that from over there. You all right?", "Here, I've got the bike. Take your time.", "That bend gets somebody every wet day."][pick],
                _ => ["Nicely run. Here's your bike.", "Four steps! I counted.", "You left this behind.", "Very graceful. Bike's over here."][pick],
            };
            said.push(Line { who: h, text: text.into() });
        } else if laughed && let Some(&j) = saw.first() {
            said.push(Line { who: j, text: ["Ha! Do that again!", "I saw nothing. Nothing at all.", "Ten out of ten for the landing.", "The bike went that way, if you want it."][pick].into() });
        }
        let event = self.log(i, SYSTEM, "came off the bike", helper, detail.clone(), Payload::Cycling { serial }, vec![]);
        if let Some(e) = self.s.event_mut(event) {
            e.said = said;
        }

        // What it costs, and what it mends.
        let hard = if down { 14 } else { 4 } - if laughed { 8 } else { 0 };
        let a = self.edit(i);
        a.emotion = (a.emotion - hard).clamp(-1000, 1000);
        if let Some(h) = helper {
            let b = self.edit(i).bonds.entry(h).or_default();
            b.trust = (b.trust + 1).min(40);
            let b = self.edit(h).bonds.entry(i).or_default();
            b.respect = (b.respect + 1).min(40);
            let a = self.edit(h);
            a.emotion = (a.emotion + 4).min(1000);
        }
        let k = s.bike;
        if let Some(b) = self.s.cycling.bikes.get_mut(k) {
            b.falls += 1;
            b.shaken = Some(now + SHAKEN);
            if s.buckled {
                b.buckled = Some(now);
            }
        }
        let c = match corner {
            Some(c) => c,
            None => {
                self.s.cycling.corners.push(Corner { place: s.place, room: nearer, falls: vec![], board: None, name: None });
                self.s.cycling.corners.len() - 1
            }
        };
        self.s.cycling.corners[c].falls.push((i, now));
        let mut tale = vec![(event, detail)];

        // The third off at one bend in three weeks: a board goes up, and
        // the bend is called after whoever was first.
        let recent: Vec<(Id, Minute)> = self.s.cycling.corners[c].falls.iter().copied().filter(|&(_, at)| now < at + BOARD_SPAN).collect();
        if self.s.cycling.corners[c].board.is_none() && recent.len() >= BOARD_AT {
            let by = recent[0].0;
            let d = &self.s.data;
            let whose_name = first(&d.people[by].name);
            let already = self.s.cycling.corners.iter().filter(|c| c.name.as_ref().is_some_and(|n| n.starts_with(&format!("{whose_name}'s ")))).count();
            let title = match already {
                0 => format!("{whose_name}'s Corner"),
                1 => format!("{whose_name}'s Other Corner"),
                n => format!("{whose_name}'s {} Corner", ["Third", "Fourth", "Fifth"].get(n - 2).copied().unwrap_or("Next")),
            };
            let mine = recent.iter().filter(|&&(who, _)| who == by).count();
            let count = ["none", "one", "two", "three", "four", "five"].get(recent.len()).copied().unwrap_or("too many");
            let whose = match mine {
                1 => format!("the first of them was {}", first(&d.people[by].name)),
                n if n == recent.len() => format!("every one of them was {}", first(&d.people[by].name)),
                n => format!("{} of them were {}", ["none", "one", "two", "three", "four"].get(n).copied().unwrap_or("most"), first(&d.people[by].name)),
            };
            let board = format!(
                "{} has nailed a board to a post at the bend by {}: SLOW. That makes {count} off there in three weeks, and {whose}. It is {title} now.",
                d.people[by].name,
                d.rooms[nearer].spoken(),
            );
            let e = self.log(by, SYSTEM, "put up a board", None, board.clone(), Payload::Cycling { serial }, vec![event]);
            let corner = &mut self.s.cycling.corners[c];
            corner.board = Some((by, now, e));
            corner.name = Some(title);
            tale.push((e, board));
        }
        let spill = &mut self.s.cycling.spills[at];
        spill.saw = saw;
        spill.helper = helper;
        spill.laughed = laughed;
        spill.corner = Some(c);
        spill.event = event;
        spill.tale = tale;
    }

    /// The Chronicle's account of each spill that came to something.
    pub fn cycling_told(&self, needle: &str) -> Vec<Told> {
        let d = &self.s.data;
        self.s
            .cycling
            .spills
            .iter()
            .filter(|s| s.event != 0 && (s.lost.slip == Slip::Down || s.helper.is_some() || s.tale.len() > 1))
            .filter_map(|s| {
                let who = first(&d.people[s.who].name).to_string();
                let corner = s.corner.and_then(|c| self.s.cycling.corners.get(c));
                let place = corner.and_then(|c| c.name.clone()).unwrap_or_else(|| format!("the bend by {}", d.rooms[corner.map_or(s.from, |c| c.room)].spoken()));
                let cited: Vec<u64> = s.tale.iter().map(|(event, _)| *event).collect();
                let story = s.tale.iter().map(|(_, text)| text.as_str()).collect::<Vec<_>>().join(" ");
                let &last = cited.last()?;
                let boarded = corner.is_some_and(|c| c.board.is_some_and(|(_, _, e)| cited.contains(&e)));
                let headline = if boarded {
                    format!("{place} has a board up")
                } else if s.buckled {
                    format!("{who} bent a wheel at {place}")
                } else if let Some(h) = s.helper {
                    format!("{} picked {who}'s bicycle up off the road", first(&d.people[h].name))
                } else if s.lost.slip == Slip::Down {
                    format!("{who} came off at {place}")
                } else {
                    format!("{who} ran out of a bicycle at {place}")
                };
                if !story.to_lowercase().contains(needle) && !headline.to_lowercase().contains(needle) {
                    return None;
                }
                let mut people = vec![s.who];
                people.extend(s.helper);
                let names: Vec<&str> = people.iter().map(|&i| d.people[i].name.as_str()).collect();
                Some(Told {
                    opening: s.event,
                    last,
                    day: self.s.event(last).map_or(s.at, |e| e.time) / 1440,
                    category: "Bicycles",
                    headline,
                    story: crate::stories::brief(&story, &names),
                    cited,
                    people,
                    rooms: vec![corner.map_or(s.from, |c| c.room)],
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `BIKE_MINUTE=541 cargo test -p sim_core --release cycling::tests::at_a_minute -- --ignored --nocapture`
    /// says where every bicycle is at that minute and, for those on a
    /// stretch, where they are every ten seconds of it.
    #[test]
    #[ignore]
    fn at_a_minute() {
        let at: Minute = std::env::var("BIKE_MINUTE").ok().and_then(|s| s.parse().ok()).unwrap_or(541);
        let mut sim = Sim::new(42, EVERYONE);
        for minute in 0..=at {
            sim.advance(minute);
        }
        let d = &sim.state().data;
        for (k, b) in sim.bikes().iter().enumerate() {
            match &b.leg {
                None => {
                    let (p, h) = d.bike_stand(b.at, b.slot);
                    println!("bike {k} of {} stands at {} slot {}: x {:.1} z {:.1} heading {:.2}", d.people[b.owner].name, d.rooms[b.at].key, b.slot, p[0], p[1], h);
                }
                Some(l) => {
                    let lay = sim.bike_lay(l);
                    println!("bike {k}: {} {} -> {} from {} to {} pushed {:?} lost {:?}", d.people[l.who].name, d.rooms[l.from].key, d.rooms[l.to].key, l.start, l.end, l.pushed, lay.run.lost);
                    for t in (0..=((l.end - l.start) * 60) as u32).step_by(10) {
                        let p = lay.pose(l, f64::from(t));
                        println!("    {t:3}s {:?} x {:.1} z {:.1} {:.1} m/s seated {:.1}", p.phase, p.bike[0], p.bike[1], p.speed, p.seated);
                    }
                }
            }
        }
    }

    /// `cargo test -p sim_core --release cycling::tests::where_to_look -- --ignored --nocapture`
    /// says how much riding there is, how it goes wrong and where to
    /// point a capture.
    #[test]
    #[ignore]
    fn where_to_look() {
        for seed in [42] {
            let mut sim = Sim::new(seed, EVERYONE);
            let (mut rides, mut dabs, mut seen) = (0u32, 0u32, BTreeSet::new());
            let mut by_going: BTreeMap<&str, [u32; 2]> = BTreeMap::new();
            let mut pushes: BTreeMap<String, u32> = BTreeMap::new();
            let mut away = 0u32;
            for minute in 0..16 * 1440 {
                sim.advance(minute);
                for b in sim.bikes() {
                    if let Some(l) = &b.leg
                        && l.start == minute
                    {
                        if let Some(why) = l.pushed {
                            *pushes.entry(format!("{why:?}")).or_default() += 1;
                            continue;
                        }
                        rides += 1;
                        by_going.entry(l.going.words()).or_default()[0] += 1;
                        let lay = sim.bike_lay(l);
                        if lay.run.lost.is_some_and(|x| x.slip == Slip::Dab) {
                            dabs += 1;
                        }
                        if rides % 400 == 1 {
                            let d = &sim.state().data;
                            println!(
                                "ride: {} {} -> {} {}m in {} min (ride {:.0}s, top {:.1} m/s, pushed {}), {:?} rolling {} through {}",
                                d.people[l.who].name,
                                d.rooms[l.from].key,
                                d.rooms[l.to].key,
                                lay.path.length() as u32,
                                l.end - l.start,
                                lay.t_ride,
                                lay.run.fastest,
                                lay.run.pushed.iter().filter(|p| **p).count(),
                                l.going,
                                l.terms.rolling,
                                l.terms.through
                            );
                        }
                    }
                }
                for s in sim.bike_spills().iter().filter(|s| s.event != 0) {
                    if !seen.insert(s.serial) {
                        continue;
                    }
                    by_going.entry(s.going.words()).or_default()[1] += 1;
                    let d = &sim.state().data;
                    println!(
                        "seed {seed} day {} {:02}:{:02} (+{:.2}) x {:.1} z {:.1}: {} {:?}/{:?} {:.1} m/s over {:.2} {:?} buckled {} saw {} helper {:?}",
                        s.at / 1440,
                        s.at % 1440 / 60,
                        s.at % 60,
                        s.frac,
                        s.place[0],
                        s.place[1],
                        d.people[s.who].name,
                        s.lost.slip,
                        s.lost.why,
                        s.lost.speed,
                        s.lost.over,
                        s.going,
                        s.buckled,
                        s.saw.len(),
                        s.helper.map(|h| d.people[h].name.clone())
                    );
                    for (_, text) in &s.tale {
                        println!("    {text}");
                    }
                }
                if minute % 1440 == 180 {
                    let d = &sim.state().data;
                    away += sim.bikes().iter().filter(|b| b.at != d.people[b.owner].home).count() as u32;
                }
            }
            println!("pushed: {pushes:?}");
            println!("seed {seed}: {} bikes, {rides} stretches ridden, {dabs} feet put down, {} spills; by going {by_going:?}; bikes away from home at 3am, summed over days: {away}", sim.bikes().len(), seen.len());
            for c in sim.bike_corners() {
                println!("corner at {:.0},{:.0}: {} falls, board {:?}, name {:?}", c.place[0], c.place[1], c.falls.len(), c.board.is_some(), c.name);
            }
            for t in sim.cycling_told("") {
                println!("TOLD [{}] {}: {}", t.category, t.headline, t.story);
            }
        }
    }
}
