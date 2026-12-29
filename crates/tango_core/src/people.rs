// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The people who live on the island. Each has a home, a day of their own
//! and a body that is really there: they walk the same ground the rover
//! drives, step out of its way, stop it dead if it runs into them, lift a
//! parcel off its rack with their own hands and tip it back onto its wheels.
//!
//! Nothing here knows about the player. A resident wants a particular thing
//! and takes it when it comes within reach, however it got there.

use crate::game::events::PantryEvent::Caught;
use crate::game::events::PeopleEvent::{Bumped, Finished, Met};
use crate::arm::Arm;
use crate::cargo::Item;
use crate::game::Event;
use crate::gesture::Gesture;
use crate::rover::Rover;
use crate::wear::Keepsake;
use crate::world::World;
use glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use serde::{Deserialize, Serialize};

mod answers;
pub mod balance;
pub mod brolly;
mod build;
mod carry;
mod company;
pub mod crowd;
pub mod enough;
mod feet;
mod help;
pub mod kickabout;
mod lead;
pub mod lift;
mod notice;
mod pace;
mod racket;
pub mod pantry;
mod passage;
pub mod rooms;
pub mod shopping;
mod soak;
pub mod toss;
pub mod taproom;
mod way;
mod young;
use answers::POINT;
use carry::Job;
use way::{open, path};
pub use answers::{Answer, LOW, READ_RANGE, Shown};
pub use build::{Build, Cut, Extra, Features, Hair, Kind, Marking};
pub use carry::{Chore, Put};
pub use company::Talk;
pub use help::{BOGGED, CRANK, CRANK_WH, PUSH, PUSH_RANGE, socket};
pub use lead::{LOOK, Sight};pub use pace::Bearing;
pub(crate) use passage::BENCH_OUT;
pub use taproom::Tale;
pub(crate) use way::footway;
pub use young::{BLOCK, lens};

/// What somebody does with their hands at a place.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
    Stand,
    /// Bent over a crate or a tote, sorting through it.
    Sort,
    /// Rubbing a hull down.
    Sand,
    Paint,
    Fish,
    /// Down on their haunches at the foot of some equipment.
    Tinker,
    /// Head cocked, listening to something working.
    Listen,
    /// Nailing boards over a hole in a wall.
    Mend,
    /// Sat on a bench, whose seat is behind them.
    Sit,
    /// At one end of a two-handed saw. It only goes with somebody at the other.
    Saw,
    /// Hands out to a fire.
    Warm,
    /// Both arms up, pegging something out on a line or a rack.
    Hang,
    /// On their feet at a counter, with something in a pan.
    Cook,
    /// Sat at a table with a mug.
    Eat,
    /// Sat with a book.
    Read,
    /// With somebody, round and round.
    Dance,
    /// Down on a rug with something small.
    Play,
    /// On their feet with a mug. As a stop in somebody's day it is on a
    /// doorstep, and they go in there and stay a while (see `taproom`).
    Drink,
    /// Behind a bar with a cloth, going over the top of it.
    Serve,
    /// Up in front of a room, telling it something with both hands.
    Tell,
    /// On their feet in the dark with a slice of somebody else's pie (see `pantry`).
    Nibble,
    /// At the edge of the hot spring, to get in (see `soak`).
    Soak,
    /// On a pitch, for a game: standing about until there is one (see `kickabout`).
    Football,
    /// At a stall, for something to take home (see `shopping`).
    Shop,
    /// Splitting logs on a block with an axe (see `hearth`).
    Split,
}

/// How high a bench's seat is off the ground, and how far in front of the
/// middle of it somebody plants their feet to sit down, m.
pub const SEAT: f32 = 0.58;
pub const PERCH: f32 = 0.6;

impl Act {
    /// How far down the work takes them: 0 upright, 1 on their haunches.
    pub fn crouch(self) -> f32 {
        match self {
            Act::Stand | Act::Fish | Act::Listen | Act::Sit | Act::Warm | Act::Hang | Act::Cook | Act::Eat | Act::Read | Act::Dance | Act::Drink | Act::Serve | Act::Tell | Act::Nibble | Act::Soak | Act::Football | Act::Shop => 0.0,
            Act::Split => 0.1,
            Act::Sand | Act::Paint | Act::Saw => 0.22,
            Act::Mend => 0.3,
            Act::Sort => 0.6,
            Act::Tinker => 0.9,
            Act::Play => 0.95,
        }
    }

    /// Whether they do it sat down.
    pub fn seated(self) -> bool {
        matches!(self, Act::Sit | Act::Eat | Act::Read)
    }
}

/// A place to stand, which way to face there and what to do.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Spot {
    pub at: Vec2,
    pub face: f32,
    pub act: Act,
}

#[derive(Clone, Debug)]
pub enum Plan {
    Home,
    /// Move round these spots in turn, `dwell` island minutes at each.
    Round { spots: Vec<Spot>, dwell: f32 },
}

#[derive(Clone, Copy, PartialEq, Debug)]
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
    /// Having a word with the rover about a pie: seconds since they got to it (see `pantry`).
    Asking(f32),
    /// Stopped to look, for this many seconds.
    Pause(f32),
    /// Off balance and stepping to save it: seconds since (see `balance`).
    Reeling(f32),
    /// Off their feet: seconds since they went.
    Sprawled(f32),
    /// Getting their feet back under them.
    Rising(f32),
    /// Turned to the rover to answer what its screen is showing.
    Answering(f32),
    /// Out on the water in a boat, which takes them where it goes (see `skiff`).
    Rowing,
    /// Climbing up on the truck: how far through it, 0 to 1 (see `lift`).
    Boarding(f32),
    /// Sat in it, going where it goes.
    Aboard,
    /// Getting down again.
    Alighting(f32),
    /// Down from the wheel and over to a rover, about a rope.
    ToRope,
    /// Down at the end of it with the knot: seconds since.
    Roping(f32),
    /// Going over to a parked rover with something for it.
    ToGift,
    /// Down beside it, fixing the thing on.
    Gifting(f32),
    /// Going over to a rover that says it is running flat, crank pack in hand.
    ToCharge,
    /// Down beside it, winding charge into it: seconds at the crank.
    Charging(f32),
    /// Going round behind a rover that is spinning its wheels and getting nowhere.
    ToPush,
    /// Both hands on the end of it, leaning in: seconds since they set them there.
    Pushing(f32),
    /// A child running over to a parked rover to see what it is looking at.
    ToPeer,
    /// Down in front of its lens, pulling faces at it: seconds there.
    Peering(f32),
    /// It moved. Away, fast: seconds since it did.
    Scattering(f32),
    /// Running along beside a rover that is going somewhere: seconds at it.
    Racing(f32),
    /// Going over to a rover that has done right by them (see `lead`).
    ToInvite,
    /// Waving it along, then an arm out the way they mean: seconds at it.
    Inviting(f32),
    /// Walking there with the rover behind: seconds under way.
    Leading(f32),
    /// There: pointing, then getting down to look too. Seconds since.
    Showing(f32),
    /// In the hot spring, or on the way in or out: how far from the edge, m (see `soak`).
    Soaking(f32),
    /// Playing football: after the ball, or getting into some room for it (see `kickabout`).
    Football,
    /// A boot going at it: seconds since the start of the swing.
    Kicking(f32),
    /// It went in: seconds of making the most of it.
    Cheering(f32),
    /// Looking the cabbages over: seconds so far (see `shopping`).
    Choosing(f32),
    /// On the way home with one in both arms.
    Lugging,
    /// It has got out of them: seconds of clutching at it.
    Fumbling(f32),
    /// After it, down the hill or wherever it went.
    Chasing,
    /// Down with both hands round it: seconds since.
    Scooping(f32),
    /// Bent over, getting their breath back: seconds of it.
    Puffing(f32),
    /// The wind has their umbrella inside out: seconds of hanging on to it (see `brolly`).
    Wrestling(f32),
    /// Holding it over a rover's lens: seconds since they got it there.
    Shielding(f32),
    /// Had enough: going over to have it out with the rover (see `enough`).
    Confronting,
    /// Feet set and hands out for a rover coming at them again: seconds since.
    Bracing(f32),
    /// Down with both hands under it, and up it comes: seconds since.
    Hoisting(f32),
    /// Walking off with it: seconds so far.
    Hauling(f32),
    /// Getting rid of it, in their own way: seconds since they stopped.
    Dumping(f32),
    /// It has left their hands: watching it go, seconds since (see `toss`).
    SeeingOff(f32),
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Target {
    Home,
    Spot(Spot),
}

#[derive(Clone, Debug)]
pub struct Resident {
    pub name: &'static str,
    /// What a neighbour would say they do.
    pub role: &'static str,
    pub build: Build,
    /// Just outside their front door.
    pub door: Vec2,
    /// Their day: island minute each plan starts at, in order.
    pub day: Vec<(f32, Plan)>,
    /// Their work is aboard the ferry: where on its deck they stand (in the
    /// deck's own frame) and which way they face, off its eastward course.
    pub station: Option<(Vec2, f32)>,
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
    /// Seconds of being cross with the rover left.
    pub cross: f32,
    /// How much knocking about by the rover they have not got over yet (see `enough`).
    pub temper: f32,
    /// What is left of it once the heat has gone out of them: it wears off
    /// over a day, or is made up for (see `enough`).
    pub grudge: f32,
    /// How much of that they have lately let go for nothing but a word.
    pub excused: f32,
    /// How many times lately they have had to get rid of it (see `toss`).
    pub strikes: f32,
    /// What the rover's engine has done for their sleep (see `racket`).
    racket: racket::Racket,
    /// Seconds more of seeing the funny side of somebody else doing so.
    amused: f32,
    /// Seconds more of looking anywhere but at the rover.
    pub snub: f32,
    /// Seconds until they would take a nod or a wiggle for an apology.
    pub stung: f32,
    /// The rover, while they have their hands on it over that.
    pub hold: enough::Hold,
    /// Seconds of nodding and of shrugging left.
    pub nod: f32,
    pub shrug: f32,
    /// Where they are pointing, while they answer a question.
    pub point: Option<Vec3>,
    pub carrying: Option<usize>,
    /// The rover has been close enough to be greeted.
    pub met: bool,
    /// Whether they know it is there now (see `notice`).
    noticed: notice::Noticed,
    path: Vec<Vec2>,
    target: Option<Target>,
    greeted: f64,
    /// The last showing of the rover's screen they answered.
    answered: u32,
    /// The last gesture of the rover's they answered.
    gestured: u32,
    beckon: f32,
    /// Seconds spent pushing against something on the way.
    stuck: f32,
    /// The thing they have gone to fetch or have in their hands, and why.
    job: Option<Job>,
    /// The rover they have gone to set upright is the depot's, not the player's.
    helps_bot: bool,
    /// Rain does not send them in.
    pub hardy: bool,
    /// It is raining hard where they are: they keep indoors until it eases,
    /// unless something of theirs turns up at the door.
    pub sheltering: bool,
    called_out: bool,
    /// Seconds before they try again to reach a rover they could not get round.
    put_off: f32,
    /// Seconds spent on the way to the rover with a keepsake.
    on_way: f32,
    /// The day they last wound their crank pack down into a rover. It is
    /// wound up again by the next morning.
    pub cranked: Option<u32>,
    /// The rover they have put their weight behind (see `help`).
    pub push: help::Push,
    /// A child: small, quick, and not able to leave a rover alone (see `young`).
    pub young: bool,
    /// How much faster than a walk their feet are going: 1 is a walk.
    hurry: f32,
    /// Seconds before a rover is interesting again.
    keen: f32,
    /// Seconds a rover has stood parked where they can see it.
    parked: f32,
    /// Which of them they are, of those round the same rover: 0 is square in
    /// front of it, -1 and 1 to either side.
    lane: i8,
    /// Close behind somebody going the same way: the pace that lets them get ahead, m/s.
    behind: Option<f32>,
    /// Metres run beside it this time.
    raced: f32,
    /// What they are taking the rover to see.
    lead: Option<Sight>,
    /// What they have to say to it about a pie; being caught at one; and
    /// that they are up in the night after it (see `pantry`).
    pub word: Option<pantry::Word>,
    fright: Option<pantry::Fright>,
    sneaking: bool,
    /// Where they got into the spring, whether they are on the way out of
    /// it, and whether it is too cold to get into (see `soak`).
    dip: Vec2,
    leaving: bool,
    chill: bool,
    /// Their part in a game of football, while they are in one.
    pub game: Option<kickabout::Go>,
    /// Something they bought and have to get home, whether they have been to
    /// the stall already today, and that a rover shook it out of their arms.
    pub basket: Option<shopping::Basket>,
    pub(crate) shopped: bool,
    /// The umbrella they have with them, whether there is one by their door,
    /// and how hard it is raining where they are (see `brolly`).
    pub brolly: Option<brolly::Brolly>,
    pub(crate) keeps_brolly: bool,
    pub(crate) rain: f32,
    pub(crate) jolted: bool,
    /// Where all of them has got to, while they are not in charge of it.
    pub body: Option<balance::Body>,
    /// What they go on with if they keep their feet.
    after: Option<Doing>,
    /// Who they are having a word with, if anybody (see `company`).
    pub talk: Option<Talk>,
    /// Who they have lately spoken to, and when that wears off.
    spoke: Vec<(usize, f64)>,
    /// Somebody has already held them up on their way: until then a nod will do.
    held_up: f64,
    /// How far down onto a seat they are: 0 on their feet .. 1 sat.
    pub seat: f32,
    /// The house they live in, if it is one with a room to be seen in, and
    /// where in it they are while they are home (see `rooms`).
    pub house: Option<usize>,
    pub room: Option<rooms::Room>,
    /// There is nothing to burn in the house they are in (see `hearth`).
    pub(crate) cold_stove: bool,
    /// Theirs is the house everybody goes to of an evening.
    pub keeps_bar: bool,
    /// Somebody else's house they are in for the evening and the step
    /// outside it, and their place in there (see `taproom`).
    visiting: Option<(usize, Vec2)>,
    place: Option<rooms::Place>,
    /// What they are up to tell everybody in there; whom they are looking
    /// at while somebody tells one; and that it was a good one.
    pub(crate) tale: Option<Tale>,
    heed: Option<Vec3>,
    merry: bool,
    /// What a neighbour would say they are doing at each of their spots.
    pub lines: Vec<(Vec2, &'static str)>,
    /// Places they like to walk out to, favourite first.
    pub outings: &'static [&'static str],
    /// Their way over to the other island, or back (see `passage`).
    trip: Option<passage::Trip>,
    /// Their ride on the truck or their wait for it, and that they are the
    /// one who drives it (see `lift`).
    pub lift: Option<lift::Lift>,
    pub drives: bool,
    /// Who they are waving to across the water, as the boat comes or goes.
    hail: Option<Vec3>,
    /// When they next get to do anything (see `pace`).
    turn: pace::Turn,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Stage {
    /// The thing has not reached them yet.
    Waiting,
    /// They have it and are getting on with the job.
    Working,
    Done,
}

/// Something one resident is waiting for, and the work it unblocks.
#[derive(Clone, Debug)]
pub struct Errand {
    pub who: usize,
    pub item: usize,
    /// What is in the parcel.
    pub what: &'static str,
    /// Where to find them, as the depot would describe it.
    pub place: &'static str,
    /// How things stand while waiting, while working and when done.
    pub notes: [&'static str; 3],
    /// Where they put it down, and where they stand to do so.
    pub bench: Vec3,
    pub stand: Vec2,
    /// Which way the thing lies once it is set down, radians clockwise from north.
    pub bench_yaw: f32,
    /// Seconds of actual work the job takes once they have it. Nothing, for
    /// a thing that only had to come home.
    pub work: f32,
    /// A thing somebody lost, lying wherever it ended up. Nobody sent for it.
    pub find: bool,
    /// Where from and where to, as lettered on a card for the job boards.
    /// Without it nobody thought to pin one up.
    pub sign: Option<[&'static str; 2]>,
    /// The way it goes, once somebody has asked.
    pub trip: std::sync::OnceLock<crate::board::Trip>,
    /// Who sent it, if somebody did: they know where it is going.
    pub sender: Option<usize>,
    /// The rover has had it aboard, so the driver knows of it.
    pub known: bool,
    pub stage: Stage,
    pub progress: f32,
    pub delivered: Option<f64>,
    pub finished: Option<f64>,
    /// Who pointed the rover towards its owner, and whereabouts they pointed.
    pub told: Option<(usize, Vec2)>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct PersonSave {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reservation: Option<passage::Reservation>,
    #[serde(default)]
    outdoors: bool,
    pub name: String,
    pub pos: [f32; 2],
    pub heading: f32,
    pub met: bool,
    #[serde(default)]
    pub cranked: Option<u32>,
    #[serde(default)]
    pub temper: f32,
    #[serde(default)]
    pub grudge: f32,
    #[serde(default)]
    pub excused: f32,
    #[serde(default)]
    pub strikes: f32,
    /// And that it is over a night's sleep.
    #[serde(default)]
    woken: bool,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct ErrandSave {
    /// The tag of the thing it is about.
    #[serde(default)]
    pub key: String,
    pub stage: Stage,
    pub progress: f32,
    pub delivered: Option<f64>,
    pub finished: Option<f64>,
    #[serde(default)]
    pub known: bool,
    #[serde(default)]
    pub told: Option<(String, [f32; 2])>,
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

/// The work a spot's act has become, given how their errand stands.
fn act_for(act: Act, stage: Option<Stage>) -> Act {
    match (act, stage) {
        (Act::Sand, Some(Stage::Working)) => Act::Paint,
        (Act::Sand | Act::Paint, Some(Stage::Done)) => Act::Stand,
        (Act::Tinker, Some(Stage::Done)) => Act::Listen,
        (act, _) => act,
    }
}

impl Resident {
    pub fn new(name: &'static str, role: &'static str, build: Build, door: Vec2, day: Vec<(f32, Plan)>) -> Resident {
        Resident {
            name,
            role,
            build,
            door,
            day,
            station: None,
            pos: Vec3::new(door.x, 0.0, door.y),
            heading: 0.0,
            speed: 0.0,
            stride: 0.0,
            doing: Doing::Indoors,
            crouch: 0.0,
            reach: None,
            gaze: None,
            wave: 0.0,
            cross: 0.0,
            temper: 0.0,
            grudge: 0.0,
            excused: 0.0,
            strikes: 0.0,
            racket: Default::default(),
            amused: 0.0,
            snub: 0.0,
            stung: 0.0,
            hold: Default::default(),
            nod: 0.0,
            shrug: 0.0,
            point: None,
            answered: 0,
            gestured: 0,
            carrying: None,
            met: false,
            noticed: Default::default(),
            path: Vec::new(),
            target: None,
            greeted: f64::MIN,
            beckon: 0.0,
            stuck: 0.0,
            job: None,
            helps_bot: false,
            hardy: false,
            sheltering: false,
            called_out: false,
            put_off: 0.0,
            on_way: 0.0,
            cranked: None,
            push: Default::default(),
            young: false,
            hurry: 1.0,
            keen: 0.0,
            parked: 0.0,
            raced: 0.0,
            lane: 0,
            behind: None,
            lead: None,
            word: None,
            fright: None,
            sneaking: false,
            dip: Vec2::ZERO,
            leaving: false,
            chill: true,
            game: None,
            basket: None,
            shopped: false,
            brolly: None,
            keeps_brolly: false,
            rain: 0.0,
            jolted: false,
            body: None,
            after: None,
            talk: None,
            spoke: Vec::new(),
            held_up: 0.0,
            seat: 0.0,
            house: None,
            room: None,
            cold_stove: false,
            keeps_bar: false,
            visiting: None,
            place: None,
            tale: None,
            heed: None,
            merry: false,
            lines: Vec::new(),
            outings: &[],
            trip: None,
            lift: None,
            drives: false,
            hail: None,
            turn: Default::default(),
        }
    }

    /// Somebody who stays at their work whatever the sky does.
    pub fn hardy(mut self) -> Resident {
        self.hardy = true;
        self
    }

    /// A child, out of lessons and looking for something to do.
    pub fn young(mut self) -> Resident {
        self.young = true;
        self
    }

    pub fn at(&self) -> Vec2 {
        self.pos.xz()
    }

    /// What a neighbour would say they are doing at `at`, if they are the
    /// `me`th person on the island.
    pub fn work_line(&self, me: usize, act: Act, at: Vec2, under_way: bool) -> Option<&'static str> {
        let own = self.lines.iter().find(|(spot, _)| spot.distance(at) < 0.8).map(|(_, line)| *line);
        own.or_else(|| crate::island::work_line(me, act, at, under_way))
    }

    /// The corners still ahead of them on the way they are walking.
    pub fn way(&self) -> &[Vec2] {
        &self.path
    }

    /// Give them a place on the ferry's deck to work from.
    pub fn stationed(mut self, at: Vec2) -> Resident {
        self.station = Some((at, 0.0));
        self
    }

    /// Somebody who works the ferry stands at their place on its deck,
    /// wherever the deck has got to.
    pub fn man_station(&mut self, world: &World) {
        let (Some((at, face)), Some(deck)) = (self.station, &world.deck) else {
            return;
        };
        let (here, facing) = (deck.to_world(at), heading_to(deck.axis()) + face);
        for (_, plan) in &mut self.day {
            if let Plan::Round { spots, .. } = plan {
                for s in spots {
                    s.at = here;
                    s.face = facing;
                }
            }
        }
    }

    pub fn forward(&self) -> Vec3 {
        let d = dir(self.heading);
        Vec3::new(d.x, 0.0, d.y)
    }

    /// The thing they have gone to fetch or have in their hands, for
    /// anybody watching: which item, and whether it is going onto the rack
    /// of the depot's cooler.
    pub fn busy_with(&self, errands: &[Errand]) -> Option<(usize, bool)> {
        match self.job? {
            Job::Errand(e) => Some((errands.get(e)?.item, false)),
            Job::Chore(c) => Some((c.item, c.to == Put::Rack)),
        }
    }

    /// Where their feet are taking them, and what they mean to do there.
    /// Nothing to do means home.
    pub fn bound_for(&self) -> Option<(Vec2, Option<Act>)> {
        match self.target? {
            Target::Home => Some((self.door, None)),
            Target::Spot(s) => Some((s.at, Some(s.act))),
        }
    }

    /// Step into a boat. Whoever keeps the boat moves them from here on.
    pub fn board(&mut self) {
        self.doing = Doing::Rowing;
        self.path.clear();
        self.target = None;
        self.speed = 0.0;
        self.job = None;
        self.reach = None;
        self.point = None;
    }

    /// Step out of it again onto the shore, and get on with the day.
    pub fn land(&mut self, at: Vec3, heading: f32) {
        self.pos = at;
        self.heading = heading;
        self.doing = Doing::Walking;
        self.target = None;
        self.path.clear();
        self.crouch = 0.0;
    }

    /// Out of whichever house they are in, onto the step.
    fn come_out(&mut self, world: &World) {
        self.room = None;
        (self.fright, self.sneaking) = (None, false);
        self.seat = 0.0;
        self.crouch = 0.0;
        let step = self.threshold();
        self.take_leave();
        self.pos = Vec3::new(step.x, world.height(step.x, step.y), step.y);
        self.doing = Doing::Walking;
        self.target = None;
    }

    /// Nothing they have on would be let down by their doing something else.
    pub(crate) fn spare(&self) -> bool {
        self.station.is_none() && !self.drives && !self.keeps_bar && !self.travelling() && self.lift.is_none() && self.carrying.is_none() && self.job.is_none()
    }

    /// It is their time for the stall, and they have not been yet.
    pub(crate) fn shopping_now(&self, minute: f32) -> bool {
        !self.shopped && matches!(self.usual(minute, None), Target::Spot(Spot { act: Act::Shop, .. }))
    }

    pub fn outdoors(&self) -> bool {
        self.doing != Doing::Indoors
    }

    /// The thing they have gone to fetch or have in their hands, if any.
    pub fn after(&self, errands: &[Errand]) -> Option<usize> {
        match self.job? {
            Job::Errand(e) => errands.get(e).map(|e| e.item),
            Job::Chore(c) => Some(c.item),
        }
    }

    /// Is this rescue for the depot rover?
    pub fn helping_bot(&self) -> bool {
        self.helps_bot
    }

    fn free(&self) -> bool {
        matches!(self.doing, Doing::Walking | Doing::At(_))
    }

    /// Seconds they have been down in front of a rover's lens, if they are.
    pub fn peering(&self) -> Option<f32> {
        if let Doing::Peering(t) = self.doing { Some(t) } else { None }
    }

    /// How far the pointing arm is up while they answer, 0 to 1.
    pub fn arm_out(&self) -> f32 {
        let answering = if let Doing::Answering(t) = self.doing { Some(t) } else { None };
        let telling = self.talk.filter(|t| t.speaking() && t.look.is_some()).map(|t| t.into_turn());
        let since = lead::pointing(self.doing).or(pantry::pointing(self)).or(answering).or(telling);
        match (since, self.pointing_at()) {
            (Some(t), Some(_)) => ((t - 0.5) / 0.3).min((POINT - 0.5 - t) / 0.3).clamp(0.0, 1.0),
            _ => 0.0,
        }
    }

    /// What their arm would go out to, answering a question or telling somebody something.
    pub fn pointing_at(&self) -> Option<Vec3> {
        match self.talk {
            Some(talk) if talk.speaking() && talk.look.is_some() => talk.look,
            _ => self.point,
        }
    }

    /// Where their eyes are, near enough.
    pub fn face_at(&self) -> Vec3 {
        company::face(self)
    }

    /// Where a thing rides when they carry it: in both hands, at the chest.
    pub fn hands(&self) -> Vec3 {
        self.pos + Vec3::Y * (self.build.height * 0.5) + self.forward() * (0.17 * self.build.height)
    }

    /// Where they mean to be: at their day's work, unless a wall of
    /// theirs has them elsewhere. That keeps to their working hours and
    /// out of the rain unless it will not wait.
    fn wanted(&self, minute: f32, stage: Option<Stage>, task: Option<(Spot, bool)>) -> Target {
        match self.lift {
            Some(lift) => Target::Spot(lift.spot),
            None => self.bound(minute, stage, task),
        }
    }

    /// The same, wherever they mean to catch the truck on the way.
    fn bound(&self, minute: f32, stage: Option<Stage>, task: Option<(Spot, bool)>) -> Target {
        if let Some(trip) = self.trip {
            return Target::Spot(trip.spot);
        }
        let usual = match self.usual(minute, stage) {
            // Over the water, and no boat to it that is worth taking.
            Target::Spot(s) if self.station.is_none() && passage::east(s.at) != passage::east(self.at()) => Target::Home,
            // They have been, and one is enough.
            Target::Spot(Spot { act: Act::Shop, .. }) if self.shopped => Target::Home,
            usual => usual,
        };
        // An evening out is as much their own time as one at home.
        let off = matches!(usual, Target::Home | Target::Spot(Spot { act: Act::Drink, .. }));
        match task.filter(|_| !self.travelling()) {
            Some((spot, urgent)) if urgent || !off => Target::Spot(spot),
            _ => usual,
        }
    }

    fn usual(&self, minute: f32, stage: Option<Stage>) -> Target {
        // Nobody walks up a hill to a cold bath: they stay with what they were at.
        let bath = |plan: &Plan| matches!(plan, Plan::Round { spots, .. } if matches!(spots[..], [Spot { act: Act::Soak, .. }]));
        let day = || self.day.iter().rev().filter(|(_, plan)| !self.chill || !bath(plan));
        // And nobody leaves a hot one for anything less than their own bed.
        let evening = || day().skip_while(|(start, _)| *start > minute).take_while(|(_, plan)| !matches!(plan, Plan::Home));
        let plan = evening().find(|(_, plan)| bath(plan)).or_else(|| day().find(|(start, _)| *start <= minute)).or_else(|| day().next()).map(|(start, plan)| (*start, plan));
        match plan {
            _ if self.sheltering && self.visiting.is_none() && !self.called_out && !self.travelling() => Target::Home,
            Some((start, Plan::Round { spots, dwell })) if !spots.is_empty() => {
                let since = (minute - start).rem_euclid(1440.0);
                let turn = (since / dwell) as usize;
                let working = |s: &&Spot| matches!(act_for(s.act, stage), Act::Paint | Act::Tinker);
                // With the job waiting on them, they keep to the spots where it gets done.
                let job = spots.iter().filter(working).count();
                let spot = match stage {
                    Some(Stage::Working) if job > 0 => **spots.iter().filter(working).collect::<Vec<_>>().get(turn % job).unwrap(),
                    _ => spots[turn % spots.len()],
                };
                // Whoever keeps the pool can only look at a cold one.
                let act = if spot.act == Act::Soak && self.chill { Act::Stand } else { act_for(spot.act, stage) };
                Target::Spot(Spot { act, ..spot })
            }
            _ => Target::Home,
        }
    }
    pub fn save(&self) -> PersonSave {
        // Home is home, whichever chair they are in.
        let (at, heading) = match self.doing {
            // Back at the edge of the bath, to get in again.
            Doing::Soaking(_) => (self.dip, self.heading),
            Doing::Indoors => (self.door, 0.0),
            _ => (self.at(), self.heading),
        };
        PersonSave {
            reservation: self.trip.map(passage::Trip::reservation),
            outdoors: self.outdoors(),
            name: self.name.to_string(),
            pos: at.to_array(),
            heading,
            met: self.met,
            cranked: self.cranked,
            temper: self.temper,
            grudge: self.grudge,
            excused: self.excused,
            strikes: self.strikes,
            woken: self.racket.minds,
        }
    }
}
/// Stand everybody where their day has them at this hour.
pub fn settle(people: &mut [Resident], errands: &[Errand], world: &World, clock: f64) {
    let minute = (clock.rem_euclid(86_400.0) / 60.0) as f32;
    passage::settle(people, world, minute);
    for (i, p) in people.iter_mut().enumerate() {
        let stage = errands.iter().find(|e| e.who == i && !e.find).map(|e| e.stage);
        p.chill = !world.spring.as_ref().is_some_and(|s| s.warm());
        let want = p.wanted(minute, stage, None);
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
        p.after = None;
        // The truck seats whoever ought to be on it.
        if p.lift.is_some_and(|l| l.seat.is_some()) {
            p.doing = Doing::Walking;
        }
        (p.word, p.fright, p.sneaking) = (None, None, false);
        p.game = None;
        p.basket = None;
        p.brolly = None;
        p.talk = None;
        p.seat = if doing == Doing::At(Act::Sit) { 1.0 } else { 0.0 };
        p.point = None;
        p.crouch = if let Doing::At(act) = doing { act.crouch() } else { 0.0 };
        p.take_leave();
        if doing == Doing::At(Act::Drink) {
            p.go_in(world, at);
        }
        if doing == Doing::At(Act::Soak) {
            soak::settle(p, world);
        }
    }
    rooms::settle(people, world, clock);
}

impl Resident {
    /// Pick up the day where the save left this resident.
    pub fn restore(&mut self, world: &World, ferry: &crate::ferry::Ferry, population: usize, s: &PersonSave) {
        self.met = s.met;
        self.cranked = s.cranked;
        let sane = |v: f32| if v.is_finite() { v.clamp(0.0, 10.0) } else { 0.0 };
        (self.temper, self.grudge, self.excused, self.strikes) = (sane(s.temper), sane(s.grudge), sane(s.excused), sane(s.strikes));
        self.racket.minds = s.woken;
        let at = Vec2::from(s.pos);
        // Somebody left on the far side of the water is out there still.
        let over = self.station.is_none() && (passage::east(at) != passage::east(self.door) || world.deck.as_ref().is_some_and(|deck| deck.covers(at)));
        if (s.outdoors || self.outdoors() || over) && at.is_finite() && s.heading.is_finite() {
            self.pos = Vec3::new(at.x, world.height(at.x, at.y), at.y);
            self.heading = s.heading;
            // Somebody with a station on the ferry is already standing at
            // it: the ferry is wherever this hour has it. Walking after a
            // moving deck, they would never catch it up.
            if self.station.is_none() {
                self.doing = Doing::Walking;
                self.target = None;
                self.lift = None;
                // The timetable may have put a late passenger in a chair at home.
                self.room = None;
                self.take_leave();
                self.seat = 0.0;
                self.crouch = 0.0;
                // The order in which people took their places need not match
                // the order in which they get their first turn after loading.
                self.trip = s.reservation.and_then(|r| r.resume(world, ferry, self.pos, population));
                if let Some(t) = self.trip.filter(|t| at.distance(t.spot.at) < 0.15) {
                    self.target = Some(Target::Spot(t.spot));
                    self.doing = Doing::At(t.spot.act);
                    self.seat = if t.spot.act == Act::Sit { 1.0 } else { 0.0 };
                }
            }
        }
    }
}

/// Everything a resident can see and touch this instant.
pub struct Around<'a> {
    pub world: &'a World,
    pub rover: &'a mut Rover,
    pub arm: &'a mut Arm,
    pub items: &'a mut [Item],
    pub clock: f64,
    /// Seconds the rover has been lying over.
    pub over: f32,
    /// What the rover's screen is saying, if anything.
    pub shown: Option<Shown<'a>>,
    /// What it is saying with its body or its lamps, and which time this is.
    pub gesture: Option<(Gesture, u32)>,
    /// The depot's cooler, and how long it has been lying over.
    pub bot: Option<&'a mut Rover>,
    pub bot_over: f32,
    /// What there is to carry about today, beyond the errands.
    pub chores: &'a [Chore],
    /// Who has a keepsake for the rover that it does not wear yet.
    pub owed: &'a [(usize, Keepsake)],
    /// Where a wall of theirs has each of them going, and whether it will
    /// not wait for the weather or the hour.
    pub tasks: &'a [Option<(Spot, bool)>],
    /// Who is sore at the rover over a hole in their wall, and where it is.
    pub sore: &'a [Option<Vec3>],
    /// Seconds the rover has spent spinning its wheels and getting nowhere.
    pub bogged: f32,
    /// What there is to show it, by somebody with reason to, at this hour.
    pub sights: &'a [Sight],
    /// Who has something to say to it about a pie.
    pub words: &'a [(usize, pantry::Word)],
    /// When the rover first came to each place.
    pub found: &'a [Option<f64>],
}


impl Around<'_> {
    /// The rover is stood on its wheels with nothing the matter.
    fn standing(&self) -> bool {
        self.rover.vel.length() < 0.3 && !self.rover.tipped() && !self.rover.flooded && self.over == 0.0
    }

    /// Which day of the island's it is.
    fn today(&self) -> u32 {
        (self.clock / 86_400.0) as u32
    }
}

/// One step of everybody's life. Whatever has hold of somebody this instant
/// has a file of its own beside this one; here is only who gets asked first.
pub fn step(people: &mut [Resident], errands: &mut [Errand], mut a: Around, dt: f32, events: &mut Vec<Event>) {
    let minute = (a.clock.rem_euclid(86_400.0) / 60.0) as f32;
    help::call(people, &a);
    pace::share(people, &a, dt);
    let mut asked = answers::Asked::new(people, &a);
    // Somebody on the ground is worth looking up for.
    let spills: Vec<Vec3> = people.iter().filter(|p| matches!(p.doing, Doing::Sprawled(_) | Doing::Rising(_))).filter_map(|p| p.body.map(|b| b.head())).collect();
    // So is a game of football.
    let played: Vec<Vec3> = people.iter().filter(|p| kickabout::on_it(p)).filter_map(|p| p.gaze).collect();
    // And there is nothing like somebody else's cabbage.
    let runaways = shopping::runaways(people, a.items);
    racket::listen(people, &a, dt, events);
    taproom::seat(people);
    let at_home = rooms::plans(people, a.clock);
    passage::step(people, a.world, a.clock);
    taproom::hush(people);
    pantry::surprise(people);
    // They leave the pub one at a time, as there is one door.
    let mut going = people.iter().any(Resident::seeing_themself_out);
    company::step(people, a.world, a.clock);
    enough::witness(people);
    let mut handled = people.iter().any(enough::roused);
    // Nobody throws a rover at a neighbour.
    let crowd: Vec<Vec2> = if handled { people.iter().filter(|p| p.outdoors()).map(Resident::at).collect() } else { Vec::new() };
    // One going over is not to be missed.
    let flown = people.iter().any(|p| matches!(p.doing, Doing::SeeingOff(t) if t < 2.4)).then_some(a.rover.pos);
    let start = events.len();
    // Where the children already round the rover have put themselves.
    let mut taken: Vec<i8> = people.iter().filter(|p| young::after_rover(p)).map(|p| p.lane).collect();
    // Somebody has worked out a way to somewhere this step. It is the one
    // slow thing anybody does, so the next of them waits a step to do it.
    let mut planned = false;
    let chill = !a.world.spring.as_ref().is_some_and(|s| s.warm());
    for i in 0..people.len() {
        let dt = people[i].turn.lives;
        if dt == 0.0 {
            continue;
        }
        people[i].chill = chill;
        // Whoever they are having a word with.
        let other = people[i].talk.and_then(|t| people.get(t.with)).map(company::face);
        let p = &mut people[i];
        let stage = errands.iter().find(|e| e.who == i && !e.find).map(|e| e.stage);
        carry::follow(p, i, a.chores);
        let task = a.tasks.get(i).copied().flatten();
        let sore = a.sore.get(i).copied().flatten();
        p.wave = (p.wave - dt).max(0.0);
        p.cross = (p.cross - dt).max(0.0);
        p.snub = (p.snub - dt).max(0.0);
        p.nod = (p.nod - dt).max(0.0);
        p.shrug = (p.shrug - dt).max(0.0);
        enough::cool(p, dt);
        let near = a.rover.pos.xz().distance(p.at());
        let level = p.level_with(a.rover);
        // Their parcel is coming down the road on the rover.
        let coming = near < 24.0 && level && carry::aboard(i, errands, &a);
        // That, or a job that will not wait, is worth getting wet for.
        p.called_out = coming || task.is_some_and(|t| t.1) || p.job.is_some() || a.chores.iter().any(|c| c.who == i) || (p.sheltering && carry::in_reach(p, i, errands, &a).is_some());
        if p.doing == Doing::Indoors {
            p.gaze = None;
            company::attend(p, other, None);
            pantry::calm(p, at_home[i], dt);
            if pantry::felt(p, a.rover, a.world, a.clock) {
                events.push(Event::Pantry(Caught(i)));
            }
            if rooms::notice(p, a.rover, a.world, a.clock) {
                events.push(Event::People(Met(i)));
            }
            if p.kept_up() && p.room.as_ref().is_some_and(|r| r.act.is_some()) {
                p.gaze = Some(a.rover.pos);
            }
            if p.heed.is_some() {
                p.gaze = p.heed;
            }
            if let Some(f) = p.fright() {
                p.gaze = Some(f.at);
            }
            p.tell(dt);
            let want = p.wanted(minute, stage, task);
            let leaving = match p.visiting {
                Some((_, step)) => {
                    let done = !matches!(want, Target::Spot(s) if s.act == Act::Drink && s.at == step);
                    let out = done && (!going || p.seeing_themself_out());
                    going |= out;
                    out
                }
                None => want != Target::Home,
            };
            if rooms::live(p, at_home[i], leaving, a.world, a.clock, dt) {
                p.come_out(a.world);
            }
            continue;
        }
        // Out in a boat: the boat has them, and nothing ashore can call them
        // in. The truck looks after its own as well.
        if p.doing == Doing::Rowing || p.with_truck() {
            continue;
        }
        if balance::loose(p) {
            p.reach = None;
            match a.bot.as_deref_mut() {
                Some(bot) => balance::step(p, i, a.world, &mut [&mut *a.rover, bot], a.items, dt, events),
                None => balance::step(p, i, a.world, &mut [&mut *a.rover], a.items, dt, events),
            }
            continue;
        }
        notice::listen(p, &a, dt);
        let watching = near < 12.0 && level && p.noticed();
        let face = a.rover.pos + Vec3::Y * 0.15;
        // Shoulder to shoulder with it for a whole crossing, nobody stares at a
        // rover all the way: a look now and then, and the rest is for the sea.
        let looking = !p.riding() || ((a.clock / crate::game::TIME_RATE) as usize / 7 + i).is_multiple_of(3);
        p.gaze = (watching && looking).then_some(face);
        // Somebody across the water, or somebody on the ground, is worth a turn of the head.
        let spill = spills.iter().copied().find(|s| s.distance(p.pos) < 16.0);
        let ball = played.iter().copied().find(|b| spill.is_none() && p.job.is_none() && b.distance(p.pos) < 18.0);
        let runaway = runaways.iter().copied().find(|c| c.distance(p.pos) < 22.0);
        let flown = flown.filter(|at| at.distance(p.pos) < 45.0);
        // An engine starting up turns every head that can hear it.
        let bark = (a.rover.engine.barks() && level && crate::hearing::outside(a.world, a.rover, p.face_at())).then_some(face);
        for at in [p.hail, ball, spill, runaway, bark, flown].into_iter().flatten().filter(|_| p.free()).collect::<Vec<_>>() {
            p.gaze = Some(at);
            if p.doing == Doing::At(Act::Stand) {
                p.turn(heading_to(at.xz() - p.at()), dt * 1.2);
            }
        }
        company::attend(p, other, watching.then_some(face));
        // On or off a bench: nobody drops onto one, or is off it at once.
        let sat = if p.doing == Doing::At(Act::Sit) && p.speed < 0.05 || soak::sits(p) { 1.0 } else { 0.0 };
        p.seat += (sat - p.seat).clamp(-1.7 * dt, 1.3 * dt);
        if watching && near < 8.5 && (p.free() || p.soaking() && sore.is_none()) {
            answers::greet(p, i, sore, a.clock, events);
        }
        answers::attend(p, i, errands, &a, sore, &mut asked, events);
        // Flag it down, unless they are not on waving terms just now.
        if coming && p.cross == 0.0 && p.noticed() && p.free() {
            p.gaze = Some(face);
            p.beckon -= dt;
            if p.beckon <= 0.0 {
                p.beckon = 4.0;
                p.wave = 1.6;
            }
        }
        p.put_off = (p.put_off - dt).max(0.0);
        // Something of theirs for a rover that helped, once it is standing
        // still beside them with nothing else going on. Or, with nothing to
        // give it, somewhere to take it.
        let gift = a.owed.iter().find(|(who, _)| *who == i).map(|(_, k)| *k);
        if near < lead::ASK && level && a.standing() && !coming && sore.is_none() && !p.sour() && p.free() && p.job.is_none() && !p.sheltering && p.put_off == 0.0 && carry::in_reach(p, i, errands, &a).is_none() {
            if gift.is_some() {
                if near < 9.0 {
                    p.doing = Doing::ToGift;
                    p.on_way = 0.0;
                }
            } else if let Some((_, word)) = a.words.iter().find(|(who, _)| *who == i) {
                if near < 9.0 && p.noticed() && !p.travelling() {
                    pantry::start(p, *word, a.gesture);
                }
            } else if let Some(sight) = a.sights.iter().find(|s| s.who == i)
                && task.is_none() && !a.arm.busy() && !p.travelling()
            {
                p.lead = Some(*sight);
                p.doing = Doing::ToInvite;
                p.on_way = 0.0;
            }
        }
        enough::notice(p, a.rover, handled);
        handled |= enough::roused(p);
        p.reach = None;
        // A child's ordinary way of getting about is half a skip.
        p.hurry = if p.young { 1.4 } else { 1.0 };
        if p.young {
            let busy = sore.is_some() || p.sour() || coming || gift.is_some();
            young::notice(p, &a, busy, &mut taken, dt);
        }
        let crouch = match p.doing {
            Doing::Indoors | Doing::Rowing | Doing::Reeling(_) | Doing::Sprawled(_) | Doing::Rising(_) => 0.0,
            Doing::Boarding(_) | Doing::Aboard | Doing::Alighting(_) | Doing::ToRope | Doing::Roping(_) => 0.0,
            Doing::ToPeer | Doing::Peering(_) | Doing::Scattering(_) | Doing::Racing(_) => young::step(p, i, &mut a, dt, events),
            Doing::Soaking(t) => {
                let stays = matches!(p.wanted(minute, stage, task), Target::Spot(s) if s.act == Act::Soak && s.at.distance(p.dip) < 1.0);
                soak::step(p, a.world, stays, t, dt);
                0.0
            }
            Doing::Football | Doing::Kicking(_) | Doing::Cheering(_) => {
                let stays = matches!(p.wanted(minute, stage, task), Target::Spot(s) if s.act == Act::Football);
                kickabout::step(p, &mut a, stays, dt);
                0.0
            }
            Doing::Confronting | Doing::Bracing(_) | Doing::Hoisting(_) | Doing::Hauling(_) | Doing::Dumping(_) => enough::step(p, i, &mut a, &crowd, dt, events),
            Doing::SeeingOff(t) => {
                toss::see_off(p, a.rover, t, dt);
                0.0
            }
            Doing::ToInvite | Doing::Inviting(_) | Doing::Leading(_) | Doing::Showing(_) => lead::step(p, i, &mut a, dt, events),
            Doing::Fetching | Doing::Lifting(_) | Doing::Carrying | Doing::Setting(_) => carry::step(p, i, errands, &mut a, dt, events),
            Doing::ToRover | Doing::Righting(_) | Doing::ToGift | Doing::Gifting(_) | Doing::ToCharge | Doing::Charging(_) | Doing::ToPush | Doing::Pushing(_) => {
                help::step(p, i, &mut a, gift, dt, events)
            }
            Doing::Choosing(_) | Doing::Lugging | Doing::Fumbling(_) | Doing::Chasing | Doing::Scooping(_) | Doing::Puffing(_) => shopping::step(p, &mut a, dt),
            Doing::Wrestling(_) | Doing::Shielding(_) => brolly::step(p, i, &mut a, dt, events),
            Doing::Walking | Doing::At(_) => {
                if p.basket.is_some() {
                    shopping::resume(p);
                    0.0
                } else if let Some(job) = carry::in_reach(p, i, errands, &a) {
                    // Up from the work, if they were at any.
                    let crouch = if let Doing::At(act) = p.doing { p.speed = 0.0; act.crouch() } else { 0.0 };
                    p.job = Some(job);
                    p.path.clear();
                    p.doing = Doing::Fetching;
                    crouch
                } else if p.doing == Doing::Walking {
                    go(p, a.world, p.wanted(minute, stage, task), other, &mut planned, dt);
                    0.0
                } else {
                    let passing = (watching && looking && near < 8.0).then_some((face, coming));
                    work(p, a.rover, p.wanted(minute, stage, task), other, passing, dt)
                }
            }
            Doing::Answering(t) => {
                answers::step(p, a.rover, t, dt);
                0.0
            }
            Doing::Asking(t) => {
                pantry::step(p, i, &mut a, t, dt, events);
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
            Doing::Pause(t) => {
                p.speed = 0.0;
                p.gaze = Some(face);
                p.doing = if t > 1.4 { Doing::Walking } else { Doing::Pause(t + dt) };
                p.target = None;
                0.0
            }
        };
        if balance::loose(p) {
            continue;
        }
        p.crouch += (crouch - p.crouch).clamp(-1.6 * dt, 1.6 * dt);
        if let (Doing::Carrying | Doing::Lugging | Doing::Puffing(_), Some(item)) = (p.doing, p.carrying) {
            let it = &mut a.items[item];
            it.pos = it.pos.lerp(p.hands(), 1.0 - (-10.0 * dt).exp());
            it.rot = it.rot.slerp(Quat::from_rotation_y(-p.heading), 1.0 - (-10.0 * dt).exp());
        }
        if p.bathing() || p.holding_rover() || help::hands_on(p) || matches!(p.doing, Doing::Lifting(_)) || matches!(p.doing, Doing::SeeingOff(t) if t < 1.0) {
            continue;
        }
        if level && !balance::strike(p, i, a.world, a.rover, balance::Culprit::Player, events) {
            notice::mind(p, a.world, a.rover, notice::ready(p), dt);
        }
        if let Some(bot) = a.bot.as_deref_mut()
            && p.level_with(bot)
            && !balance::strike(p, i, a.world, bot, balance::Culprit::Bot, events)
        {
            notice::mind(p, a.world, bot, notice::senses(p, a.world, bot), dt);
        }
        balance::pelted(p, a.world, a.items);
        if !balance::loose(p) {
            notice::skirt(p, a.world, a.items);
        }
    }
    let thrower = events[start..].iter().find_map(|e| match e {
        Event::People(crate::game::events::PeopleEvent::PutOut(who, enough::Manner::Throw)) => Some(*who),
        _ => None,
    });
    if let Some(who) = thrower {
        toss::applaud(people, who);
    }
    pace::note(people);
    asked.note(errands);
    // The work gets done only while somebody is actually doing it.
    for (e, errand) in errands.iter_mut().enumerate() {
        if errand.stage == Stage::Working && matches!(people[errand.who].doing, Doing::At(Act::Paint | Act::Tinker)) {
            errand.progress = (errand.progress + dt / errand.work).min(1.0);
            if errand.progress >= 1.0 {
                errand.stage = Stage::Done;
                errand.finished = Some(a.clock);
                events.push(Event::People(Finished(e)));
            }
        }
    }
}

/// How near their place on a pitch somebody has to be to be there, m.
const ON_THE_GREEN: f32 = 2.5;

/// On their way to wherever their day has them next.
fn go(p: &mut Resident, world: &World, want: Target, other: Option<Vec3>, planned: &mut bool, dt: f32) {
    let to = match want {
        Target::Home => p.door,
        Target::Spot(s) => s.at,
    };
    let unsure = p.target != Some(want) && *planned;
    if p.target != Some(want) && !unsure {
        *planned = p.station.is_none() && !p.riding();
        p.target = Some(want);
        p.path = passage::way(p, world, to);
    }
    if unsure || p.seat > 0.1 || company::hold(p, other, dt) {
        // Getting up, or stopped for a word.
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
    if let Some(&next) = p.path.first() {
        if p.walk(world, next, p.corner(world), dt) {
            p.path.remove(0);
        }
        // Getting nowhere: think again from here, and round it.
        if p.stuck > 6.0 {
            p.stuck = 0.0;
            p.path = passage::way(p, world, to);
        }
        return;
    }
    p.speed = 0.0;
    match want {
        Target::Home => p.doing = Doing::Indoors,
        Target::Spot(s) if s.act == Act::Drink && p.go_in(world, s.at) => {}
        Target::Spot(s) => {
            if p.turn(s.face, dt).abs() < 0.1 {
                p.doing = Doing::At(s.act);
            }
        }
    }
}

/// At their work. `passing` is a rover going by, if they have an eye on one,
/// and whether it has something of theirs. Returns how far down they are.
fn work(p: &mut Resident, rover: &Rover, want: Target, other: Option<Vec3>, passing: Option<(Vec3, bool)>, dt: f32) -> f32 {
    let Doing::At(act) = p.doing else { return 0.0 };
    p.speed = 0.0;
    // Still their spot, though the work there may have moved on.
    let stays = |s: Spot| p.station.is_some() || p.riding() || p.target.is_some_and(|t| matches!(t, Target::Spot(old) if old.at == s.at));
    let Target::Spot(s) = want else {
        p.doing = Doing::Walking;
        return act.crouch();
    };
    if !stays(s) {
        p.doing = Doing::Walking;
        return act.crouch();
    }
    p.target = Some(want);
    p.doing = Doing::At(s.act);
    if s.act == Act::Soak {
        soak::start(p);
        return 0.0;
    }
    let slack = if s.act == Act::Football { ON_THE_GREEN + 0.5 } else { 0.4 };
    if p.at().distance(s.at) > slack && rover.pos.xz().distance(p.at()) > 1.8 {
        // Shoved or stepped off their spot: go back to it, by the door if
        // there is a wall between.
        p.target = None;
        p.doing = Doing::Walking;
    } else if s.act != Act::Sit && company::hold(p, other, dt) {
        // Up from the work, and turned to them.
        return 0.0;
    } else if let Some((face, coming)) = passing
        && (coming || s.act == Act::Stand)
    {
        // Nothing in their hands: turn and watch it go by.
        p.turn(heading_to(face.xz() - p.at()), dt * 0.6);
    } else {
        p.turn(s.face, dt * 0.6);
    }
    act.crouch()
}
