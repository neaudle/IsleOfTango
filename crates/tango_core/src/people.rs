// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The people who live on the island. Each has a home, things that draw them
//! out of it and a body that is really there: they walk the same ground the rover
//! drives, step out of its way, stop it dead if it runs into them, lift a
//! parcel off its rack with their own hands and tip it back onto its wheels.
//!
//! Nothing here knows about the player. A resident with a use for a thing
//! takes it when it comes within reach, however it got there.

use crate::arm::Arm;
use crate::cargo::Item;
use crate::gesture::Gesture;
use crate::rover::Rover;
use crate::world::World;
use glam::{Quat, Vec2, Vec3, Vec3Swizzles};

mod answers;
mod applause;
pub(crate) mod aswing;
pub mod ask;
pub mod balance;
pub mod brolly;
mod build;
mod carry;
pub mod chase;
pub(crate) mod company;
mod feet;
pub mod glee;
mod guest;
mod help;
pub mod kickabout;
pub mod lift;
mod load;
pub mod news;
mod notice;
mod pace;
mod room;
mod row;
mod soak;
pub mod sup;
pub(crate) mod thanks;
pub(crate) mod trailer;
mod way;
pub mod yawn;
use balance::Body;
use way::path;
pub(crate) use balance::undercarriage;
pub use build::{Build, Cut, Extra, Features, Hair, Kind, Marking};
pub use carry::{Chore, Put};
pub use load::{BLOWS, GROUP, HOOP, Hold, READY};
pub use company::Talk;
pub use help::{BOGGED, PUSH, PUSH_RANGE};
pub use pace::Bearing;
pub(crate) use way::{fits as has_room, footway};
pub use row::BRUSH;
pub(crate) use row::{Seat, Thwart};
pub use guest::Guest;

/// What somebody does with their hands at a place.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Act {
    Stand,
    /// On a pitch, for a game: standing about until there is one (see `kickabout`).
    Football,
    /// In among the salmonberries (see `berries`).
    Pick,
    /// To one side of where the rover flies, in case it does (see `leaps`).
    Watch,
    /// Where it left the ground, about to pace it out to where it came down.
    Pace,
    /// There, down on their haunches with a stake.
    Plant,
    /// Sat round the hot bath with their feet in (see `sitting`).
    Soak,
    /// Beside the swing or in front of it, waiting for a go (see `swing`).
    Swing,
    /// At the bottom of an upturned boat with a brush, and about to take one out (see `boats`).
    Paint,
    Crew,
    /// Out in front of the house, waving down a rover that could fetch something (see `ask`).
    Ask,
    /// Sat on a bench a long way from home, for what there is to see (see `outings`).
    View,
    /// Down beside it, putting a stone with the others.
    Stone,
    /// Sat at a table out of doors, for the company (see `sitting`).
    Table,
    /// Sat on a bench they were passing, or beside somebody who was.
    Bench,
}

/// A place to stand, which way to face there and what to do.
#[derive(Clone, Copy, PartialEq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Spot {
    pub at: Vec2,
    pub face: f32,
    pub act: Act,
}

#[derive(Clone, Copy, PartialEq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Doing {
    Indoors,
    Walking,
    At(Act),
    /// Going over to the thing they have been waiting for.
    Fetching,
    /// Down beside it, getting their hands round it.
    Lifting(f32),
    Carrying,
    /// Setting it down where they want it.
    Setting(f32),
    Thanking(f32),
    /// On the way to a rover lying on its side.
    ToRover,
    Righting(f32),
    /// Stopped to look, for this many seconds.
    Pause(f32),
    /// Off balance and stepping to save it: seconds since (see `balance`).
    Reeling(f32),
    /// Off their feet: seconds since they went.
    Sprawled(f32),
    /// Getting their feet back under them.
    Rising(f32),
    /// Turned to the rover to answer it.
    Answering(f32),
    /// Going round behind a rover that is spinning its wheels and getting nowhere.
    ToPush,
    /// Both hands on the end of it, leaning in: seconds since they set them there.
    Pushing(f32),
    /// Playing football: after the ball, or getting into some room for it (see `kickabout`).
    Football,
    /// A boot going at it: seconds since the start of the swing.
    Kicking(f32),
    /// It went in, or the rover flew: seconds of making the most of it.
    Cheering(f32),
    /// Their umbrella has got away from them: seconds of clutching at it (see `chase`).
    Fumbling(f32),
    /// After it, down the hill or wherever it went.
    Chasing,
    /// Down with both hands round it: seconds since.
    Scooping(f32),
    /// Bent over, getting their breath back: seconds of it.
    Puffing(f32),
    /// The wind has their umbrella inside out: seconds of hanging on to it (see `brolly`).
    Wrestling(f32),
    /// On the way over to something to ride on (see `lift`).
    Boarding,
    /// Sat on it.
    Riding,
    /// In a boat, or with their hands on one that is going somewhere (see `row`).
    Boating,
    /// On a swing, or behind it with both hands out (see `aswing`).
    Swinging,
    /// Something of theirs is on the rover: seconds of showing it where that goes.
    Showing(f32),
    /// It has stopped for them: seconds of showing it what they are after (see `ask`).
    Asking(f32),
    /// It went in, and they were the one who should have stopped it (see `glee`).
    Sunk(f32),
}

#[derive(Clone, Copy, PartialEq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
enum Target {
    Home,
    Spot(Spot),
}

#[derive(Clone, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Resident {
    #[serde(skip_deserializing)]
    pub name: &'static str,
    // The same field on the wire. Only occupied until `game::save`
    // finds the matching static name on this island.
    #[serde(skip_serializing, rename = "name")]
    pub(crate) saved_name: Box<str>,
    pub build: Build,
    /// Just outside their front door.
    pub door: Vec2,
    /// Feet on the ground here.
    pub pos: Vec3,
    /// Radians clockwise from north, like the rover.
    pub heading: f32,
    pub speed: f32,
    /// Metres walked: the window times their steps by it.
    pub stride: f32,
    pub doing: Doing,
    /// 0 upright .. 1 on their haunches.
    pub crouch: f32,
    /// Where both hands are going, if they are reaching for something.
    pub reach: Option<Vec3>,
    /// What they are looking at.
    pub gaze: Option<Vec3>,
    /// Seconds of waving left.
    pub wave: f32,
    /// Seconds of nodding and of shrugging left.
    pub nod: f32,
    pub shrug: f32,
    /// And of laughing at something they saw (see `applause`).
    #[serde(default)]
    laugh: f32,
    #[serde(default)]
    sleepy: yawn::Sleepy,
    pub carrying: Option<usize>,
    /// Whether they know it is there now (see `notice`).
    noticed: notice::Noticed,
    /// What they know has been going on (see `news`).
    pub news: news::Known,
    path: Vec<Vec2>,
    target: Option<Target>,
    /// The last gesture of the rover's they answered.
    gestured: u32,
    /// Seconds to keep looking at the rover while answering from a seat.
    #[serde(default)]
    seated_reply: f32,
    beckon: f32,
    /// Seconds spent pushing against something on the way.
    stuck: f32,
    /// The thing they have gone to fetch or have in their hands, and why.
    job: Option<Chore>,
    /// It is raining hard where they are: they keep indoors until it eases,
    /// unless something of theirs turns up at the door.
    pub sheltering: bool,
    called_out: bool,
    /// Something is going on out there that they would sooner be at than at
    /// home, and where they mean to be for it. Whatever draws them sets it and
    /// clears it: `berries`, `kickabout`. With nothing, home it is.
    pub drawn: Option<Spot>,
    /// Seconds before they try again to reach a rover they could not get round.
    put_off: f32,
    /// Seconds spent on the way to the rover.
    on_way: f32,
    /// The rover they have put their weight behind (see `help`).
    pub push: help::Push,
    /// A child: small, quick, and out for a game when there is a ball.
    pub young: bool,
    /// How much faster than a walk their feet are going: 1 is a walk.
    hurry: f32,
    /// Close behind somebody going the same way: the pace that lets them get ahead, m/s.
    behind: Option<f32>,
    /// The pace to one side that takes them past whoever is in the way, m/s (see `room`).
    #[serde(skip)]
    gives: Vec2,
    /// What is standing about to be walked round: the middle, and how far out it
    /// reaches, m. Looked up afresh every step.
    #[serde(skip)]
    parked: [Option<(Vec2, f32)>; 2],
    #[serde(skip)]
    passing: [Option<notice::Pass>; 2],
    /// Their part in a game of football, while they are in one.
    pub game: Option<kickabout::Go>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chase: Option<chase::Chase>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brolly: Option<brolly::Brolly>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) keeps_brolly: bool,
    /// How hard it is raining where they are.
    pub(crate) rain: f32,
    /// The rod they have out in a boat (see `fishing`).
    #[serde(default)]
    pub rod: Option<crate::fishing::Rod>,
    /// Their place on the trailer, from when they go over to it, and until when
    /// they would sooner walk, on the island clock (see `lift`).
    #[serde(default)]
    ride: Option<lift::Ride>,
    #[serde(default)]
    walks_until: f64,
    /// Where all of them has got to, while they are not in charge of it.
    pub body: Option<balance::Body>,
    /// Where that is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    show: Option<Vec3>,
    /// What they would like the rover to fetch, while they are out asking it.
    #[serde(default)]
    pub plea: Option<ask::Plea>,
    /// The top of what they mean to sit on (see `sitting`).
    #[serde(default)]
    pub(crate) perch: Option<Vec3>,
    /// What they are eating (see `sup`).
    #[serde(default)]
    pub bowl: Option<sup::Bowl>,
    /// What they go on with if they keep their feet.
    after: Option<Doing>,
    /// Who they are having a word with, if anybody (see `company`).
    pub talk: Option<Talk>,
    /// Who they have lately spoken to, and when that wears off.
    spoke: Vec<(usize, f64)>,
    /// Somebody has already held them up on their way: until then a nod will do.
    held_up: f64,
    /// The house they live in, if it is one (see `homes`).
    pub house: Option<usize>,
    /// Whose door and house those are, if they are only staying there (see `guest`).
    #[serde(default)]
    pub guest: Option<Guest>,
    /// When they next get to do anything (see `pace`).
    turn: pace::Turn,
}

fn dir(heading: f32) -> Vec2 {
    Vec2::new(heading.sin(), -heading.cos())
}

pub fn heading_to(d: Vec2) -> f32 {
    d.x.atan2(-d.y)
}

fn wrap(a: f32) -> f32 {
    (a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

impl Resident {
    pub fn new(name: &'static str, build: Build, door: Vec2) -> Resident {
        Resident {
            name,
            saved_name: Default::default(),
            build,
            door,
            pos: Vec3::new(door.x, 0.0, door.y),
            heading: 0.0,
            speed: 0.0,
            stride: 0.0,
            doing: Doing::Indoors,
            crouch: 0.0,
            reach: None,
            gaze: None,
            wave: 0.0,
            nod: 0.0,
            shrug: 0.0,
            laugh: 0.0,
            sleepy: Default::default(),
            gestured: 0,
            seated_reply: 0.0,
            carrying: None,
            noticed: Default::default(),
            news: Default::default(),
            path: Vec::new(),
            target: None,
            beckon: 0.0,
            stuck: 0.0,
            job: None,
            sheltering: false,
            called_out: false,
            drawn: None,
            put_off: 0.0,
            on_way: 0.0,
            push: Default::default(),
            young: false,
            hurry: 1.0,
            behind: None,
            gives: Vec2::ZERO,
            parked: [None; 2],
            passing: [None; 2],
            game: None,
            chase: None,
            brolly: None,
            keeps_brolly: false,
            rain: 0.0,
            rod: None,
            ride: None,
            walks_until: 0.0,
            body: None,
            show: None,
            plea: None,
            perch: None,
            bowl: None,
            after: None,
            talk: None,
            spoke: Vec::new(),
            held_up: 0.0,
            house: None,
            guest: None,
            turn: Default::default(),
        }
    }

    /// A child, out of lessons and looking for something to do.
    pub fn young(mut self) -> Resident {
        self.young = true;
        self
    }

    pub fn at(&self) -> Vec2 {
        self.pos.xz()
    }

    /// The corners still ahead of them on the way they are walking.
    pub fn way(&self) -> &[Vec2] {
        &self.path
    }

    pub fn forward(&self) -> Vec3 {
        let d = dir(self.heading);
        Vec3::new(d.x, 0.0, d.y)
    }

    /// Where their feet are taking them, and what they mean to do there.
    /// Nothing to do means home.
    pub fn bound_for(&self) -> Option<(Vec2, Option<Act>)> {
        match self.target? {
            Target::Home => Some((self.door, None)),
            Target::Spot(s) => Some((s.at, Some(s.act))),
        }
    }

    /// In at their own door. In a house that can be gone into, that is to one of
    /// the places in it, the `nth` of them.
    fn go_in(&mut self, world: &World, nth: usize) {
        // Whatever they sat on to look at a view is not in here.
        self.perch = None;
        let Some(home) = self.house.and_then(|h| crate::homes::at_home(&world.obstacles[h], nth)) else { return };
        self.pos = home.at;
        self.heading = heading_to(home.face);
        self.path.clear();
        // Sat down, the way they would be on a bench out of doors.
        self.perch = home.seat.map(|h| home.at + Vec3::Y * h);
        self.crouch = if home.seat.is_some() { 1.0 } else { 0.0 };
    }

    /// Sat down at home, in a house that can be seen into.
    pub fn sat_in(&self) -> bool {
        self.doing == Doing::Indoors && self.perch.is_some()
    }

    /// Out of the house, onto the step.
    fn come_out(&mut self, world: &World) {
        self.crouch = 0.0;
        let step = self.door;
        self.pos = Vec3::new(step.x, world.height(step.x, step.y), step.y);
        self.doing = Doing::Walking;
        self.target = None;
    }

    /// Out at the door with this in their hands. Where to is up to their errand.
    pub(crate) fn bring_out(&mut self, world: &World, item: usize) {
        self.come_out(world);
        self.path.clear();
        self.carrying = Some(item);
        self.doing = Doing::Carrying;
    }

    /// What they have in their hands goes there.
    pub(crate) fn see_to(&mut self, chore: Chore) {
        self.job = Some(chore);
        self.path.clear();
    }

    /// Stop and point it out to the rover.
    pub(crate) fn show_way(&mut self, to: Vec3) {
        self.path.clear();
        (self.target, self.job, self.show) = (None, None, Some(to));
        self.doing = Doing::Showing(0.0);
    }

    /// Out on their feet here, with all the way home still to walk (tools and tests, not play).
    pub fn stand_at(&mut self, world: &World, at: Vec2) {
        self.come_out(world);
        self.path.clear();
        self.pos = Vec3::new(at.x, world.height(at.x, at.y), at.y);
    }

    pub fn outdoors(&self) -> bool {
        self.doing != Doing::Indoors
    }

    /// The thing they have gone to fetch or have in their hands, if any.
    pub fn after(&self) -> Option<usize> {
        self.job.map(|c| c.item)
    }

    /// What they are at, if they are where they meant to be for it.
    pub fn act(&self) -> Option<Act> {
        if let Doing::At(act) = self.doing { Some(act) } else { None }
    }

    fn free(&self) -> bool {
        matches!(self.doing, Doing::Walking | Doing::At(_))
    }

    /// Where their eyes are, near enough.
    pub fn face_at(&self) -> Vec3 {
        company::face(self)
    }

    /// Where a thing is that they have in both arms, at the chest.
    pub fn hands(&self) -> Vec3 {
        self.pos + Vec3::Y * (self.build.height * 0.55) + self.forward() * (0.17 * self.build.height)
    }

    /// Where they mean to be: out at whatever draws them, unless it is too wet for that.
    fn wanted(&self) -> Target {
        match self.drawn {
            Some(s) if !self.sheltering || self.called_out => Target::Spot(s),
            _ => Target::Home,
        }
    }
}

/// How many who live in the same house come before each of them: a place each at home.
fn housemates(people: &[Resident]) -> Vec<usize> {
    (0..people.len()).map(|i| people[..i].iter().filter(|q| q.house.is_some() && q.house == people[i].house).count()).collect()
}

/// Stand everybody where they mean to be, with no walk there.
pub fn settle(people: &mut [Resident], world: &World) {
    let ranks = housemates(people);
    for (i, p) in people.iter_mut().enumerate() {
        let want = p.wanted();
        let (at, heading, doing) = match want {
            Target::Home => (p.door, 0.0, Doing::Indoors),
            Target::Spot(s) => (s.at, s.face, Doing::At(s.act)),
        };
        p.pos = Vec3::new(at.x, world.height(at.x, at.y), at.y);
        p.heading = heading;
        p.doing = doing;
        p.target = Some(want);
        p.path.clear();
        p.speed = 0.0;
        p.carrying = None;
        p.job = None;
        p.body = None;
        p.ride = None;
        p.after = None;
        p.game = None;
        p.chase = None;
        p.brolly = None;
        p.talk = None;
        p.plea = None;
        p.bowl = None;
        p.crouch = 0.0;
        p.rod = None;
        if doing == Doing::Indoors {
            p.go_in(world, ranks[i]);
        }
    }
}

/// Everything a resident can see and touch this instant.
pub struct Around<'a> {
    pub world: &'a World,
    pub rover: &'a mut Rover,
    pub trailer: Option<&'a mut crate::trailer::Trailer>,
    pub arm: &'a mut Arm,
    pub items: &'a mut [Item],
    pub clock: f64,
    /// Seconds the rover has been lying over.
    pub over: f32,
    /// What it is saying with its body or its lamps, and which time this is.
    pub gesture: Option<(Gesture, u32)>,
    /// What there is to carry about today.
    pub chores: &'a [Chore],
    /// Seconds the rover has spent spinning its wheels and getting nowhere.
    pub bogged: f32,
}

/// One step of everybody's life. Whatever has hold of somebody this instant
/// has a file of its own beside this one; here is only who gets asked first.
pub fn step(people: &mut [Resident], mut a: Around, dt: f32) {
    help::call(people, &a);
    pace::share(people, &a, dt);
    // Somebody on the ground is worth looking up for.
    let spills: Vec<Vec3> = people.iter().filter(|p| matches!(p.doing, Doing::Sprawled(_) | Doing::Rising(_))).filter_map(|p| p.body.map(|b| b.head())).collect();
    // So is a game of football.
    let played: Vec<Vec3> = people.iter().filter(|p| kickabout::on_it(p)).filter_map(|p| p.gaze).collect();
    // A runaway umbrella draws eyes too.
    let runaways = chase::runaways(people, a.items);
    room::step(people, a.world);
    company::step(people, a.world, a.clock);
    yawn::step(people, &mut a, dt);
    // Somebody has worked out a way to somewhere this step. It is the one
    // slow thing anybody does, so the next of them waits a step to do it.
    let mut planned = false;
    let reach = notice::reach(a.rover);
    let mut came_in = Vec::new();
    let mut seats = lift::taken(people);
    let parked = notice::parked(&a);
    let passing = [notice::Pass::new(a.rover), a.trailer.as_ref().and_then(|t| notice::Pass::new(&t.body))];
    let flying = a.items.iter().any(|it| !it.carried && !it.asleep);
    for i in 0..people.len() {
        let dt = people[i].turn.lives;
        if dt == 0.0 {
            continue;
        }
        // Whoever they are having a word with.
        let other = people[i].talk.and_then(|t| people.get(t.with)).map(company::face);
        let p = &mut people[i];
        carry::follow(p, i, a.chores);
        p.seated_reply = (p.seated_reply - dt).max(0.0);
        p.wave = (p.wave - dt).max(0.0);
        p.nod = (p.nod - dt).max(0.0);
        p.shrug = (p.shrug - dt).max(0.0);
        p.laugh = (p.laugh - dt).max(0.0);
        let near = a.rover.pos.xz().distance(p.at());
        let level = p.level_with(a.rover);
        // Nobody keeps clear of what they are getting on, or unloading, or shoving.
        let at_it = p.ride.is_some() || matches!(p.doing, Doing::Fetching | Doing::Lifting(_)) && p.after().is_some_and(|item| {
            let on = a.items[item].pos.xz();
            parked.iter().flatten().any(|(middle, far)| on.distance(*middle) < *far)
                || carry::riding(item, &a)
        });
        let at_it = at_it || help::hands_on(p) || matches!(p.doing, Doing::ToRover | Doing::ToPush);
        p.parked = if near < 24.0 && level && !at_it { parked } else { [None; 2] };
        // Something of theirs is coming down the road on the rover.
        let coming = near < 24.0 && level && carry::aboard(i, &a);
        // That, or a job that will not wait, is worth getting wet for.
        p.called_out = coming || p.job.is_some() || a.chores.iter().any(|c| c.who == i);
        if p.doing == Doing::Indoors {
            // Out of sight, and nobody's business but theirs.
            (p.gaze, p.talk) = (None, None);
            let leaving = p.wanted() != Target::Home || a.chores.iter().any(|c| c.who == i);
            if leaving {
                p.come_out(a.world);
            }
            continue;
        }
        if p.doing == Doing::Boating {
            // Where they are is up to the boat.
            continue;
        }
        if p.doing == Doing::Swinging {
            // And here to the swing, unless something has the feet from under whoever is pushing.
            if p.body.is_none() {
                balance::strike(p, a.world, a.rover, balance::Culprit::Player);
            }
            continue;
        }
        if balance::loose(p) && p.ride.is_some() {
            // Run into on the way over to it. It goes without them.
            (p.ride, p.target, p.stuck) = (None, None, 0.0);
            p.walks_until = a.clock + lift::LATER;
            p.path.clear();
        }
        if p.ride.is_some() {
            lift::step(p, &mut a, dt);
            continue;
        }
        if balance::loose(p) {
            p.reach = None;
            // A long turn is too coarse to fall over in.
            let fine = (dt / crate::rover::STEP).round().max(1.0);
            for _ in 0..fine as u32 {
                if balance::loose(p) {
                    balance::step(p, a.world, &mut [&mut *a.rover], a.items, dt / fine);
                }
            }
            continue;
        }
        notice::listen(p, &a, dt);
        p.passing = if near < 24.0 && level && !at_it && notice::ready(p) { passing } else { [None; 2] };
        p.skip_covered(a.world);
        // A look, and then back to their own affairs, unless it has something for them.
        // Fire is another matter, for as long as there is any.
        let blazing = near < 40.0 && a.rover.alight() > 0.0 && p.noticed();
        let watching = blazing || near < 12.0 && level && (notice::fresh(p) || coming && p.noticed());
        let face = a.rover.pos + Vec3::Y * 0.15;
        p.gaze = watching.then_some(face);
        // Somebody on the ground is worth a turn of the head.
        let spill = spills.iter().copied().find(|s| s.distance(p.pos) < 16.0);
        let ball = played.iter().copied().find(|b| spill.is_none() && p.job.is_none() && b.distance(p.pos) < 18.0);
        let runaway = runaways.iter().copied().find(|c| c.distance(p.pos) < 22.0);
        for at in [ball, spill, runaway].into_iter().flatten().filter(|_| p.free()).collect::<Vec<_>>() {
            p.gaze = Some(at);
            if p.doing == Doing::At(Act::Stand) {
                p.turn(heading_to(at.xz() - p.at()), dt * 1.2);
            }
        }
        company::attend(p, other, watching.then_some(face));
        yawn::attend(p);
        answers::attend(p, &a);
        if p.seated_reply > 0.0 && p.perched() {
            p.gaze = Some(face);
        }
        // Word of a good turn gets about, and it is owed a wave.
        if watching && p.free() && p.news.greets() {
            thanks::wave(p);
        }
        // Flag it down.
        let hails = p.plea.is_some() || p.drawn.is_some_and(|s| s.act == Act::Ask);
        if (coming || hails) && p.noticed() && p.free() {
            p.gaze = Some(face);
            p.beckon -= dt;
            if p.beckon <= 0.0 {
                p.beckon = 4.0;
                p.wave = 1.6;
            }
        }
        if lift::look_out(p, &mut seats, &a, dt) {
            continue;
        }
        p.put_off = (p.put_off - dt).max(0.0);
        p.reach = None;
        // A child's ordinary way of getting about is half a skip.
        p.hurry = if p.young { 1.4 } else { 1.0 };
        let crouch = match p.doing {
            Doing::Indoors | Doing::Boating | Doing::Swinging | Doing::Reeling(_) | Doing::Sprawled(_) | Doing::Rising(_) => 0.0,
            Doing::Cheering(t) if p.game.is_none() => {
                applause::step(p, face, t, dt);
                0.0
            }
            Doing::Football | Doing::Kicking(_) | Doing::Cheering(_) | Doing::Sunk(_) => {
                let stays = matches!(p.wanted(), Target::Spot(s) if s.act == Act::Football);
                kickabout::step(p, &mut a, stays, dt);
                0.0
            }
            Doing::Fetching | Doing::Lifting(_) | Doing::Carrying | Doing::Setting(_) => {
                carry::step(p, &mut a, dt)
            }
            Doing::ToRover | Doing::Righting(_) | Doing::ToPush | Doing::Pushing(_) => {
                help::step(p, &mut a, dt)
            }
            Doing::Fumbling(_) | Doing::Chasing | Doing::Scooping(_) | Doing::Puffing(_) => chase::step(p, &mut a, dt),
            Doing::Wrestling(_) => brolly::step(p, &mut a, dt),
            // Whoever has a place on something had their turn above.
            Doing::Boarding | Doing::Riding => {
                p.doing = Doing::Walking;
                0.0
            }
            Doing::Walking | Doing::At(_) => {
                if p.perched() {
                    soak::step(p, dt)
                } else if p.chase.is_some() {
                    chase::resume(p);
                    0.0
                } else if let Some(job) = carry::in_reach(i, &a) {
                    // Up from the work, if they were at any.
                    if let Doing::At(_) = p.doing {
                        p.speed = 0.0;
                    }
                    p.job = Some(job);
                    p.path.clear();
                    p.doing = Doing::Fetching;
                    0.0
                } else if matches!(p.doing, Doing::At(_)) && notice::make_room(p, a.world, dt) {
                    0.0
                } else if p.doing == Doing::Walking {
                    go(p, a.world, p.wanted(), other, &mut planned, dt);
                    0.0
                } else {
                    let passing = (watching && coming).then_some(face);
                    work(p, a.rover, p.wanted(), other, passing, dt);
                    if p.act() == Some(Act::Paint) && p.plea.is_none() && p.talk.is_none_or(|t| t.passing()) {
                        row::paint(p, a.clock)
                    } else {
                        applause::attend(p, face)
                    }
                }
            }
            Doing::Answering(t) => {
                answers::step(p, a.rover, t, dt);
                0.0
            }
            Doing::Thanking(t) => {
                p.gaze = Some(face);
                p.turn(heading_to(face.xz() - p.at()), dt);
                if t < 0.4 && t + dt >= 0.4 {
                    p.wave = 1.8;
                }
                p.doing = if t > 2.6 { Doing::Walking } else { Doing::Thanking(t + dt) };
                p.target = None;
                0.0
            }
            Doing::Asking(t) => {
                ask::step(p, face, t, dt);
                0.0
            }
            Doing::Showing(t) => {
                // To it, over there, and back to see whether it has got that.
                p.speed = 0.0;
                let there = p.show.filter(|_| (SHOWS.0 - 0.3..SHOWS.1).contains(&t));
                p.gaze = Some(there.unwrap_or(face));
                p.turn(heading_to(there.unwrap_or(face).xz() - p.at()), dt * 0.7);
                if t < SHOWS.1 && t + dt >= SHOWS.1 {
                    p.nod = 1.4;
                }
                if t > SHOWS.1 + 1.6 {
                    p.wave = 1.6;
                    (p.doing, p.show, p.target) = (Doing::Walking, None, None);
                } else {
                    p.doing = Doing::Showing(t + dt);
                }
                0.0
            }
            Doing::Pause(t) => {
                p.speed = 0.0;
                p.gaze = Some(face);
                // Stopping for as long as that is for saying something to it.
                if t < -1.0 {
                    p.turn(heading_to(face.xz() - p.at()), dt);
                }
                p.doing = if t > 1.4 { Doing::Walking } else { Doing::Pause(t + dt) };
                p.target = None;
                0.0
            }
        };
        if balance::loose(p) {
            continue;
        }
        thanks::receive(p, a.items, a.rover);
        if p.doing == Doing::Indoors {
            came_in.push(i);
        }
        p.crouch += (crouch - p.crouch).clamp(-1.6 * dt, 1.6 * dt);
        if let (Doing::Carrying, Some(item)) = (p.doing, p.carrying) {
            load::along(p, &mut a.items[item], dt);
        }
        // Inside a ring of stones there is nothing to get out of the way of.
        if help::hands_on(p) || matches!(p.doing, Doing::Lifting(_)) || p.perched() && p.crouch > 0.5 {
            continue;
        }
        if level && near < reach + p.speed && !balance::strike(p, a.world, a.rover, balance::Culprit::Player) {
            notice::mind(p, a.world, a.rover, notice::ready(p), dt);
        }
        if flying {
            balance::pelted(p, a.world, a.items);
        }
    }
    let ranks = housemates(people);
    for i in came_in {
        people[i].go_in(a.world, ranks[i]);
        news::at_home(people, i, a.clock);
    }
    if let Some(t) = &mut a.trailer {
        lift::weigh(people, t);
    }
    news::spread(people, a.world, a.clock);
    pace::note(people);
}

/// When somebody showing the way has an arm out, seconds from the start.
const SHOWS: (f32, f32) = (0.9, 3.6);

/// How near their place on a pitch somebody has to be to be there, m.
const ON_THE_GREEN: f32 = 2.5;
/// And how near their own door to be home, m.
const ON_THE_MAT: f32 = 0.3;

/// On their way to wherever they mean to be next.
fn go(p: &mut Resident, world: &World, want: Target, other: Option<Vec3>, planned: &mut bool, dt: f32) {
    let to = match want {
        Target::Home => p.door,
        Target::Spot(s) => s.at,
    };
    let unsure = p.target != Some(want) && *planned;
    if p.target != Some(want) && !unsure {
        *planned = true;
        p.target = Some(want);
        p.path = path(world, p.at(), to, p.radius());
    }
    if unsure || company::hold(p, other, dt) || yawn::hold(p, dt) {
        // Yet to think of a way, or stopped for a word.
        return;
    }
    if let Target::Spot(s) = want
        && s.act == Act::Football
        && p.path.len() < 2
        && p.at().distance(s.at) < ON_THE_GREEN
    {
        // Near enough for a game, whatever is parked on the spot itself.
        p.path.clear();
        p.doing = Doing::At(s.act);
        return;
    }
    // Two of a household at the door together do not dance round the mat for it.
    if want == Target::Home && p.path.len() == 1 && p.at().distance(p.door) < ON_THE_MAT {
        p.path.clear();
    }
    if let Some(&next) = p.path.first() {
        if p.walk(world, next, p.corner(world), dt) {
            p.path.remove(0);
        }
        // Getting nowhere: think again from here, and round it.
        if p.stuck > 6.0 {
            p.stuck = 0.0;
            p.path = path(world, p.at(), to, p.radius());
        }
        return;
    }
    p.speed = 0.0;
    match want {
        Target::Home => p.doing = Doing::Indoors,
        Target::Spot(s) => {
            if p.turn(s.face, dt).abs() < 0.1 {
                p.doing = Doing::At(s.act);
            }
        }
    }
}

/// At their work. `passing` is a rover coming by with something of theirs, if
/// they have an eye on one.
fn work(p: &mut Resident, rover: &Rover, want: Target, other: Option<Vec3>, passing: Option<Vec3>, dt: f32) {
    p.speed = 0.0;
    // Still their spot, though the work there may have moved on.
    let stays = |s: Spot| p.target.is_some_and(|t| matches!(t, Target::Spot(old) if old.at == s.at));
    let Target::Spot(s) = want else {
        p.doing = Doing::Walking;
        return;
    };
    if !stays(s) {
        p.doing = Doing::Walking;
        return;
    }
    p.target = Some(want);
    p.doing = Doing::At(s.act);
    let slack = if s.act == Act::Football { ON_THE_GREEN + 0.5 } else { 0.4 };
    if p.at().distance(s.at) > slack && rover.pos.xz().distance(p.at()) > 1.8 {
        // Shoved or stepped off their spot: go back to it, by the door if
        // there is a wall between.
        p.target = None;
        p.doing = Doing::Walking;
    } else if company::hold(p, other, dt) {
        // Up from the work, and turned to them.
    } else if let Some(face) = passing {
        p.turn(heading_to(face.xz() - p.at()), dt * 0.6);
    } else {
        p.turn(s.face, dt * 0.6);
    }
}
