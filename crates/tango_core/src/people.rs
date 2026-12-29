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

use crate::game::events::BotEvent::{Loaded, SetUp};
use crate::game::events::PeopleEvent::{Answered, Bumped, Charged, Finished, Gifted, Handed, MadeUp, Met, Pushed, Righted};
use crate::arm::Arm;
use crate::cargo::{self, Item};
use crate::face::Sign;
use crate::game::Event;
use crate::gesture::Gesture;
use crate::rover::Rover;
use crate::wear::Keepsake;
use crate::world::World;
use glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use serde::{Deserialize, Serialize};

pub mod balance;
mod company;
pub mod enough;
mod way;
mod lead;
mod pace;
pub mod rooms;
pub mod taproom;
mod passage;
mod young;
pub use company::Talk;
pub use taproom::Tale;
pub use lead::{LOOK, Sight};
pub use pace::Bearing;
pub(crate) use passage::BENCH_OUT;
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
}

/// How high a bench's seat is off the ground, and how far in front of the
/// middle of it somebody plants their feet to sit down, m.
pub const SEAT: f32 = 0.58;
pub const PERCH: f32 = 0.6;

impl Act {
    /// How far down the work takes them: 0 upright, 1 on their haunches.
    pub fn crouch(self) -> f32 {
        match self {
            Act::Stand | Act::Fish | Act::Listen | Act::Sit | Act::Warm | Act::Hang | Act::Cook | Act::Eat | Act::Read | Act::Dance | Act::Drink | Act::Serve | Act::Tell => 0.0,
            Act::Sand | Act::Paint => 0.22,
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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// Long snout, swept horns, heavy tapering tail.
    Dragon,
    /// Pointed ears and a brush of a tail.
    Canine,
    /// Broad, round-eared, next to no tail.
    Bear,
    /// Slight and very long in the ear.
    Hare,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Extra {
    None,
    Cap(u32),
    Beanie(u32),
    Apron(u32),
    Scarf(u32),
}

/// How somebody's clothes are cut.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cut {
    /// Knitted, with the sleeves pushed up.
    Jumper,
    /// The same, two sizes too big, over shorts.
    Baggy,
    /// Buttoned, down to the knee.
    Coat,
    /// Loose, long and seamed in coloured yarn.
    Smock,
    /// A bib and braces over a jersey.
    Overalls,
    /// Fleece, with no sleeves.
    Vest,
}

/// How somebody's face is marked, over a pale jaw and throat.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Marking {
    Plain,
    /// Darker round the eyes and down the bridge of the nose.
    Mask,
    /// Bars across the brow and the backs of the cheeks.
    Stripes,
    /// One broad streak from the crown to the nose.
    Blaze,
    /// Freckles over the bridge and the brow.
    Spots,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hair {
    /// None to speak of: fur, and a tuft or two.
    Bare,
    /// Long and swept over one eye.
    Sweep,
    /// Short, choppy and never combed.
    Shag,
    /// Parted, with a lock down each side of the face and more behind.
    Long,
    /// Standing up in a ridge and running down the back of the neck.
    Crest,
}

/// What makes a face theirs.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Features {
    pub iris: u32,
    pub marking: Marking,
    /// The colour of the marking.
    pub mark: u32,
    pub hair: Hair,
    /// How the corners of the mouth sit when nothing is happening:
    /// -1 turned right down .. 1 a grin.
    pub rest: f32,
    /// One brow higher than the other, 0 level .. 1 openly unconvinced.
    pub wry: f32,
    /// A tooth that shows with the mouth shut.
    pub fang: bool,
}

/// Somebody's body and clothes. The game uses the size; the window draws
/// the rest, so both agree on who is standing there.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Build {
    pub kind: Kind,
    /// Metres to the top of the head.
    pub height: f32,
    /// 1 is average for an islander; they are big people.
    pub bulk: f32,
    /// Tail length as a share of height.
    pub tail: f32,
    /// How heavy-lidded they look, 0 wide awake .. 1 half asleep.
    pub lids: f32,
    pub fur: u32,
    pub pale: u32,
    pub paws: u32,
    pub hair: u32,
    pub top: u32,
    pub legs: u32,
    pub cut: Cut,
    /// The colour their seams, edges and buttons are picked out in.
    pub trim: u32,
    pub extra: Extra,
    pub face: Features,
}

impl Build {
    pub fn with_face(self, face: Features) -> Build {
        Build { face, ..self }
    }

    pub fn wearing(self, cut: Cut, trim: u32) -> Build {
        Build { cut, trim, ..self }
    }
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
}

/// What somebody does about a sign on the rover's screen.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Answer {
    Wave,
    Nod,
    /// An arm out towards wherever the thing belongs.
    Point,
    /// An arm out towards an unvisited place on the map.
    Directions(usize),
    /// No idea.
    Shrug,
    /// Heard it, and turned the other way. They have not got over it.
    Snub,
    /// An arm out at the hole in their wall, and a look back at the rover.
    Blame,
    /// A nod, and over they come with their crank pack.
    Charge,
    /// An arm out towards the nearest working charging post: this place.
    Post(usize),
}

/// A sign the rover has had up long enough to be read.
#[derive(Clone, Copy, Debug)]
pub struct Shown<'a> {
    pub found: &'a [Option<f64>],
    pub heard: &'a [bool],
    pub sign: Sign,
    /// Different for every showing, so each is answered once.
    pub serial: u32,
    /// The thing aboard that a question would be about.
    pub item: Option<usize>,
    /// Where that thing goes, if it is the sort of thing everybody knows.
    pub belongs: Option<Vec3>,
    /// And whose it is to deal with, if everybody knows that too.
    pub whose: Option<usize>,
    /// The nearest charging post that works, for a rover asking after one.
    pub post: Option<usize>,
}

/// How near somebody has to be to read the screen, m.
pub const READ_RANGE: f32 = 9.0;
/// How long an answer keeps them from their work, s.
const ANSWER: f32 = 2.4;
const POINT: f32 = 3.6;
/// How long it stays on their face when a rover has been through their wall, s.
const CROSS: f32 = 9.0;
/// A rover with less than this in its battery is plainly running flat.
pub const LOW: f32 = 0.3;
/// What one winding of a crank pack puts back, Wh, and the seconds at the
/// crank it takes. A fifth of a stock battery: enough to reach a post.
pub const CRANK_WH: f32 = 48.0;
pub const CRANK: f32 = 9.0;
/// How long a rover has to spin its wheels on the spot before somebody
/// nearby takes it for stuck, s, and how near they have to be, m.
pub const BOGGED: f32 = 3.0;
pub const PUSH_RANGE: f32 = 30.0;
/// What an islander of ordinary build puts into a shove without bracing
/// for it, N. They could lift the machine; this is what moves it without
/// throwing it.
pub const PUSH: f32 = 170.0;
/// How near a corner of their way they come before making for the next, m.
const CORNER: f32 = 0.22;
/// How far they will walk it before letting it go, m.
const PUSH_FAR: f32 = 5.0;

/// Where a chore puts a thing.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Put {
    /// Set down on a shelf, standing at `stand` to do it.
    Shelf { at: Vec3, stand: Vec2 },
    /// On the rack of the depot's cooler, wherever that is standing.
    Rack,
}

/// A thing somebody moves as part of their own day whenever it is within
/// their reach: off a rack and onto a shelf, or the other way.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Chore {
    pub who: usize,
    pub item: usize,
    pub to: Put,
    /// It is standing on a shelf rather than lying loose.
    pub shelved: bool,
}

/// What somebody has gone to fetch or has in their hands.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Job {
    Errand(usize),
    Chore(Chore),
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
    /// Which way they are pushing a stuck rover: 1 from behind, -1 from the nose.
    pub push_way: f32,
    /// Where it stood when they put their hands on it.
    pushed_from: Vec2,
    /// Seconds the driver has left them leaning on a machine that is not trying.
    slack: f32,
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
    /// Who sent it, if somebody did: they know where it is going.
    pub sender: Option<usize>,
    /// The rover has had it aboard, so it is in the logbook.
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
            push_way: 1.0,
            pushed_from: Vec2::ZERO,
            slack: 0.0,
            young: false,
            hurry: 1.0,
            keen: 0.0,
            parked: 0.0,
            raced: 0.0,
            lane: 0,
            behind: None,
            lead: None,
            body: None,
            after: None,
            talk: None,
            spoke: Vec::new(),
            held_up: 0.0,
            seat: 0.0,
            house: None,
            room: None,
            keeps_bar: false,
            visiting: None,
            place: None,
            tale: None,
            heed: None,
            merry: false,
            lines: Vec::new(),
            outings: &[],
            trip: None,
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

    /// A nod can travel with a job. Only stop and face the rover when free.
    fn answer(&mut self, me: usize, answer: Answer, clock: f64, events: &mut Vec<Event>) {
        match answer {
            Answer::Wave => self.wave = 1.8,
            Answer::Nod | Answer::Charge => self.nod = 1.4,
            Answer::Shrug => self.shrug = 1.9,
            Answer::Blame => self.cross = CROSS,
            Answer::Snub => {
                self.snub = ANSWER;
                self.cross = self.cross.max(ANSWER);
            }
            Answer::Point | Answer::Directions(_) | Answer::Post(_) => {}
        }
        if !self.met {
            self.met = true;
            self.greeted = clock;
            events.push(Event::People(Met(me)));
        }
        if self.free() {
            self.doing = if answer == Answer::Charge { Doing::ToCharge } else { Doing::Answering(0.0) };
            self.on_way = 0.0;
        }
        events.push(Event::People(Answered(me, answer)));
    }

    fn free(&self) -> bool {
        matches!(self.doing, Doing::Walking | Doing::At(_))
    }

    /// Somebody knows where a lost thing belongs if it is theirs, or if
    /// their own day takes them past the place it is missing from.
    fn knows(&self, me: usize, errand: &Errand) -> bool {
        let passes = |spots: &[Spot]| spots.iter().any(|s| s.at.distance(errand.bench.xz()) < 120.0);
        !errand.find || errand.who == me || errand.sender == Some(me) || self.day.iter().any(|(_, plan)| matches!(plan, Plan::Round { spots, .. } if passes(spots)))
    }

    /// Seconds they have been down in front of a rover's lens, if they are.
    pub fn peering(&self) -> Option<f32> {
        if let Doing::Peering(t) = self.doing { Some(t) } else { None }
    }

    /// How far the pointing arm is up while they answer, 0 to 1.
    pub fn arm_out(&self) -> f32 {
        let answering = if let Doing::Answering(t) = self.doing { Some(t) } else { None };
        let telling = self.talk.filter(|t| t.speaking() && t.look.is_some()).map(|t| t.into_turn());
        let since = lead::pointing(self.doing).or(answering).or(telling);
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

    /// The walking pace of somebody this size, m/s.
    fn pace(&self) -> f32 {
        0.66 * self.build.height * self.hurry
    }

    fn radius(&self) -> f32 {
        0.25 * self.build.bulk
    }

    /// Where they mean to be: at their day's work, unless a wall of
    /// theirs has them elsewhere. That keeps to their working hours and
    /// out of the rain unless it will not wait.
    fn wanted(&self, minute: f32, stage: Option<Stage>, task: Option<(Spot, bool)>) -> Target {
        if let Some(trip) = self.trip {
            return Target::Spot(trip.spot);
        }
        let usual = match self.usual(minute, stage) {
            // Over the water, and no boat to it that is worth taking.
            Target::Spot(s) if self.station.is_none() && passage::east(s.at) != passage::east(self.at()) => Target::Home,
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
        let plan = self.day.iter().rev().find(|(start, _)| *start <= minute).or(self.day.last()).map(|(start, plan)| (*start, plan));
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
                Target::Spot(Spot { act: act_for(spot.act, stage), ..spot })
            }
            _ => Target::Home,
        }
    }

    fn turn(&mut self, to: f32, dt: f32) -> f32 {
        let off = wrap(to - self.heading);
        self.heading = wrap(self.heading + off.clamp(-4.5 * dt, 4.5 * dt));
        off
    }

    /// How near they need come to the next turn in their way before taking
    /// it: right up to it, if there is a rail across the corner.
    fn corner(&self, world: &World) -> f32 {
        match self.path.get(1) {
            Some(&then) if !over_rail(world, self.at(), then) => CORNER,
            _ => 0.12,
        }
    }

    /// One step towards a point. True once they are standing on it.
    fn walk(&mut self, world: &World, to: Vec2, close: f32, dt: f32) -> bool {
        let gap = to - self.at();
        let d = gap.length();
        if d < close {
            self.speed = (self.speed - 6.0 * dt).max(0.0);
            return true;
        }
        let off = self.turn(heading_to(gap), dt);
        // Slow for a sharp turn and for the last step.
        let want = self.pace() * (1.0 - 0.85 * (off.abs() / 1.1).min(1.0)) * (d / 0.6 + 0.2).min(1.0);
        let want = self.behind.map_or(want, |pace| want.min(pace.max(0.3)));
        self.speed += (want - self.speed).clamp(-5.0 * dt, 2.5 * self.hurry * dt);
        let against = self.shift(world, dir(self.heading) * self.speed * dt);
        // Something solid is in the way: work round it by the nearer end, and
        // if that is no good by the other.
        let made = d - (to - self.at()).length();
        if off.abs() < 0.5 && made < 0.3 * self.speed * dt {
            self.stuck += dt;
            let side = if (self.stuck / 4.0) as u32 % 2 == 0 { 1.0 } else { -1.0 };
            let across = Vec2::new(-gap.y, gap.x) / d;
            let nearer = against.map_or(1.0, |ob| if (self.at() - ob).dot(across) < 0.0 { -1.0 } else { 1.0 });
            let across = across * side * nearer;
            self.shift(world, across * self.pace() * 0.8 * dt);
        } else {
            self.stuck = (self.stuck - dt).max(0.0);
        }
        false
    }

    /// Move across the ground, kept out of walls. The middle of whatever
    /// they came up against, if they did.
    fn shift(&mut self, world: &World, by: Vec2) -> Option<Vec2> {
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
        at = passage::rail(world, self.pos, at);
        self.stride += (at - self.at()).length();
        self.pos = Vec3::new(at.x, world.height(at.x, at.y), at.y);
        against
    }

    pub fn save(&self) -> PersonSave {
        // Home is home, whichever chair they are in.
        let (at, heading) = if self.outdoors() { (self.at(), self.heading) } else { (self.door, 0.0) };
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
        }
    }
}

/// Whether the straight way there goes over the rail of a porch.
fn over_rail(world: &World, from: Vec2, to: Vec2) -> bool {
    let strides = (from.distance(to) / 0.4).ceil();
    let at = |k: f32| from.lerp(to, k / strides);
    (0..strides as usize).any(|k| world.plots.rail_between(at(k as f32), at(k as f32 + 1.0)))
}

/// Nothing to walk into and nothing to wade through, straight across.
/// Either end may be close in against whatever somebody is working on.
fn open(world: &World, from: Vec2, to: Vec2) -> bool {
    let steps = from.distance(to).ceil() as usize;
    !over_rail(world, from, to) && (0..=steps).all(|k| {
        let p = from.lerp(to, k as f32 / steps.max(1) as f32);
        let room = if p.distance(from).min(p.distance(to)) < 1.2 { 0.3 } else { 0.7 };
        world.ground(p.x, p.y).water.is_none()
            && !world.plots.railing(p, room)
            && world.obstacles_near(p.x, p.y).filter(|ob| ob.look != crate::world::Look::Porch).all(|ob| {
                let q = ob.to_local(Vec3::new(p.x, ob.centre.y, p.y)).abs();
                ob.look == crate::world::Look::Fence || q.x > ob.half.x + room || q.z > ob.half.z + room
            })
    })
}

/// A way on foot from one spot to another: straight there if it is close,
/// otherwise along the right-hand verge of the roads.
fn path(world: &World, from: Vec2, to: Vec2, girth: f32) -> Vec<Vec2> {
    let mut out: Vec<Vec2> = Vec::new();
    let route = if from.distance(to) < 16.0 || world.roads.is_empty() { Vec::new() } else { world.route(from, to) };
    // Nobody goes down to the road and back to cross a field.
    let by_road: f32 = route.first().map_or(0.0, |first| from.distance(*first)) + route.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>();
    let far_round = by_road > from.distance(to) * 1.2 + 5.0;
    let across = far_round && open(world, from, to);
    if let Some(corners) = (far_round && !across).then(|| way::round(world, from, to, girth)).flatten() {
        return past_pen(from, corners);
    }
    if !across {
        let n = route.len().saturating_sub(1);
        for k in 0..n {
            let along = (route[(k + 1).min(n.saturating_sub(1))] - route[k.saturating_sub(1)]).normalize_or_zero();
            let p = route[k] + Vec2::new(-along.y, along.x) * 1.5;
            if out.last().is_none_or(|last| last.distance(p) > 2.5) {
                out.push(p);
            }
        }
        // No doubling back to a road when the way there is already behind us.
        while out.len() > 1 && out[1].distance(from) < out[0].distance(out[1]) {
            out.remove(0);
        }
        // Nobody wades to save a few steps: leave the road, and join it,
        // where the ground between is dry.
        let wet = |a: Vec2, b: Vec2| {
            let steps = a.distance(b).ceil() as usize;
            (1..steps).any(|k| {
                let p = a.lerp(b, k as f32 / steps as f32);
                world.ground(p.x, p.y).water.is_some()
            })
        };
        while out.len() > 1 && wet(out[out.len() - 1], to) {
            out.pop();
        }
        while out.len() > 1 && wet(from, out[0]) {
            out.remove(0);
        }
    }
    out.push(to);
    // Off the road and through a yard, there may be things in the way.
    let mut at = from;
    let mut clear = Vec::new();
    for p in out {
        match (!way::clear(world, at, p, girth)).then(|| way::round(world, at, p, girth)).flatten() {
            Some(corners) => clear.extend(corners),
            None => clear.push(p),
        }
        at = p;
    }
    past_pen(from, clear)
}

/// The way people would wear between two spots that are not far apart.
pub(crate) fn footway(world: &World, from: Vec2, to: Vec2) -> Option<Vec<Vec2>> {
    way::round(world, from, to, 0.6)
}

/// The same way, but round the sheep pen and never through its rails.
fn past_pen(from: Vec2, corners: Vec<Vec2>) -> Vec<Vec2> {
    let mut at = from;
    let mut clear = Vec::new();
    for p in corners {
        clear.extend(crate::flock::round_pen(at, p));
        at = p;
    }
    clear
}

/// Stand everybody where their day has them at this hour.
pub fn settle(people: &mut [Resident], errands: &[Errand], world: &World, clock: f64) {
    let minute = (clock.rem_euclid(86_400.0) / 60.0) as f32;
    passage::settle(people, world, minute);
    for (i, p) in people.iter_mut().enumerate() {
        let stage = errands.iter().find(|e| e.who == i && !e.find).map(|e| e.stage);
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
        p.talk = None;
        p.seat = if doing == Doing::At(Act::Sit) { 1.0 } else { 0.0 };
        p.point = None;
        p.crouch = if let Doing::At(act) = doing { act.crouch() } else { 0.0 };
        p.take_leave();
        if doing == Doing::At(Act::Drink) {
            p.go_in(world, at);
        }
    }
    rooms::settle(people, world, clock);
}

/// Put somebody back where a save left them. They pick their day up from there.
pub fn restore(people: &mut [Resident], world: &World, ferry: &crate::ferry::Ferry, saved: &[PersonSave]) {
    let population = people.len();
    for s in saved {
        let Some(p) = people.iter_mut().find(|p| p.name == s.name) else {
            continue;
        };
        p.met = s.met;
        p.cranked = s.cranked;
        let sane = |v: f32| if v.is_finite() { v.clamp(0.0, 10.0) } else { 0.0 };
        (p.temper, p.grudge, p.excused) = (sane(s.temper), sane(s.grudge), sane(s.excused));
        let at = Vec2::from(s.pos);
        // Somebody left on the far side of the water is out there still.
        let over = p.station.is_none() && (passage::east(at) != passage::east(p.door) || world.deck.as_ref().is_some_and(|deck| deck.covers(at)));
        if (s.outdoors || p.outdoors() || over) && at.is_finite() && s.heading.is_finite() {
            p.pos = Vec3::new(at.x, world.height(at.x, at.y), at.y);
            p.heading = s.heading;
            // Somebody with a station on the ferry is already standing at
            // it: the ferry is wherever this hour has it. Walking after a
            // moving deck, they would never catch it up.
            if p.station.is_none() {
                p.doing = Doing::Walking;
                p.target = None;
                // The timetable may have put a late passenger in a chair at home.
                p.room = None;
                p.take_leave();
                p.seat = 0.0;
                p.crouch = 0.0;
                // The order in which people took their places need not match
                // the order in which they get their first turn after loading.
                p.trip = s.reservation.and_then(|r| r.resume(world, ferry, p.pos, population));
                if let Some(t) = p.trip.filter(|t| at.distance(t.spot.at) < 0.15) {
                    p.target = Some(Target::Spot(t.spot));
                    p.doing = Doing::At(t.spot.act);
                    p.seat = if t.spot.act == Act::Sit { 1.0 } else { 0.0 };
                }
            }
        }
    }
}

/// Where a crank pack's lead plugs in, in the rover's own frame: low on
/// the left flank, between the wheels.
pub fn socket(spec: &crate::rover::RoverSpec) -> Vec3 {
    let h = spec.body_half;
    spec.body_offset + Vec3::new(-h.x, -0.3 * h.y, 0.0)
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
}

/// The middle of whichever end of the rover a push from `way` lands on,
/// and the level direction the push goes.
pub fn push_panel(rover: &Rover, way: f32) -> (Vec3, Vec2) {
    let spec = &rover.spec;
    let panel = rover.pos + rover.rot * (spec.body_offset + Vec3::new(0.0, 0.2 * spec.body_half.y, spec.body_half.z * way));
    (panel, (rover.forward().xz() * way).normalize_or_zero())
}

fn riding(item: usize, a: &Around) -> bool {
    a.arm.held.is_some_and(|h| h.item == item) || a.items[item].pos.distance(a.rover.pos) < 0.9
}

/// Would they go and pick this up right now?
fn within_reach(p: &Resident, item: usize, a: &Around, range: f32, shelved: bool) -> bool {
    let it = &a.items[item];
    (shelved || !it.carried)
        && it.vel.length() < 0.35
        && it.pos.xz().distance(p.at()) < range
        && (it.pos.y - p.pos.y).abs() < 2.5
        && a.world.water_level(it.pos.x, it.pos.z) < it.pos.y
        && (!riding(item, a) || a.rover.vel.length() < 0.35)
}

/// Step out of the way of a rover coming straight at them, and lean on one
/// that creeps up against them. Anything quicker is for `balance`.
fn meet(p: &mut Resident, world: &World, rover: &mut Rover, dt: f32) {
    let rover_at = rover.pos.xz();
    let v = rover.vel.xz();
    if v.length() > 0.8 && (p.free() || young::afoot(p) || lead::afoot(p)) {
        let rel = p.at() - rover_at;
        let t = (rel.dot(v) / v.length_squared()).clamp(0.0, 1.2);
        let miss = rel - v * t;
        if rel.dot(v) > 0.0 && miss.length() < 0.5 + p.radius() {
            let side = if miss.length() > 0.02 { miss.normalize() } else { Vec2::new(-v.y, v.x).normalize() };
            p.shift(world, side * 1.5 * dt);
        }
    }
    // And the two of them are solid.
    let (fwd, side, half) = balance::footprint(rover);
    let off = p.at() - rover_at;
    let near = Vec2::new(off.dot(side), off.dot(fwd)).clamp(-half, half);
    let near = side * near.x + fwd * near.y;
    let gap = off - near;
    let depth = p.radius() - gap.length();
    if depth > 0.0 && rover.pos.y - p.pos.y < p.build.height {
        let n = if gap.length() > 1e-4 { gap.normalize() } else { fwd };
        let n = Vec3::new(n.x, 0.0, n.y);
        let contact = rover.pos + Vec3::new(near.x, 0.0, near.y);
        let closing = rover.point_vel(contact).dot(n);
        rover.shove(contact, -n * (12_000.0 * depth + 300.0 * closing.max(0.0)).min(5000.0));
        p.shift(world, Vec2::new(n.x, n.z) * depth.min(0.8 * dt));
    }
}

pub fn step(people: &mut [Resident], errands: &mut [Errand], mut a: Around, dt: f32, events: &mut Vec<Event>) {
    let minute = (a.clock.rem_euclid(86_400.0) / 60.0) as f32;
    let rover_at = a.rover.pos.xz();
    // One neighbour goes to a rover lying on its side.
    let helping = people.iter().any(|p| matches!(p.doing, Doing::ToRover | Doing::Righting(_)));
    let downed = if a.over > 1.5 && !a.rover.flooded {
        Some((a.rover.pos, false))
    } else {
        a.bot.as_deref().filter(|b| a.bot_over > 2.5 && !b.flooded).map(|b| (b.pos, true))
    };
    if let Some((at, bot)) = downed.filter(|_| !helping) {
        let near = |p: &Resident| p.at().distance(at.xz());
        let helper = people
            .iter()
            .enumerate()
            .filter(|(_, p)| p.free() && p.cross == 0.0 && (bot || !p.sour()) && near(p) < 30.0 && (p.pos.y - at.y).abs() < 6.0)
            .min_by(|x, y| near(x.1).total_cmp(&near(y.1)))
            .map(|(i, _)| i);
        if let Some(i) = helper {
            people[i].doing = Doing::ToRover;
            people[i].helps_bot = bot;
        }
    }
    // And one puts both hands to a rover that is spinning its wheels on the
    // spot. Nobody who is sore at it over a wall, and not through the rain.
    let pushing = people.iter().any(|p| matches!(p.doing, Doing::ToPush | Doing::Pushing(_)));
    if a.bogged > BOGGED && !pushing && !a.rover.tipped() && !a.rover.flooded && a.arm.bite.is_none() && a.rover.throttle.abs() > 0.3 {
        let at = a.rover.pos;
        let near = |p: &Resident| p.at().distance(at.xz());
        let sore = a.sore;
        let helper = people
            .iter()
            .enumerate()
            .filter(|(i, p)| p.free() && p.cross == 0.0 && !p.sour() && !p.sheltering && p.put_off == 0.0 && near(p) < PUSH_RANGE && (p.pos.y - at.y).abs() < 4.0 && sore.get(*i).copied().flatten().is_none())
            .min_by(|x, y| near(x.1).total_cmp(&near(y.1)))
            .map(|(i, _)| i);
        if let Some(i) = helper {
            let p = &mut people[i];
            p.doing = Doing::ToPush;
            p.push_way = a.rover.throttle.signum();
            p.on_way = 0.0;
        }
    }
    pace::share(people, &a, dt);
    // Where each of them is to be found right now, for anybody pointing the way.
    let whereabouts: Vec<Vec3> = people
        .iter()
        .filter(|_| a.shown.is_some())
        .map(|p| {
            let step = p.threshold();
            let at = if p.outdoors() { p.pos } else { Vec3::new(step.x, a.world.height(step.x, step.y), step.y) };
            at + Vec3::Y * p.build.height * 0.6
        })
        .collect();
    let mut told: Vec<(usize, usize, Vec2)> = Vec::new();
    let today = (a.clock / 86_400.0) as u32;
    // One crank pack at a time is plenty.
    let mut charging = people.iter().any(|p| matches!(p.doing, Doing::ToCharge | Doing::Charging(_)));
    // Somebody on the ground is worth looking up for.
    let spills: Vec<Vec3> = people.iter().filter(|p| matches!(p.doing, Doing::Sprawled(_) | Doing::Rising(_))).filter_map(|p| p.body.map(|b| b.head())).collect();
    taproom::seat(people);
    let at_home = rooms::plans(people, a.clock);
    passage::step(people, a.world, a.clock);
    taproom::hush(people);
    // They leave the pub one at a time, as there is one door.
    let mut going = people.iter().any(Resident::seeing_themself_out);
    company::step(people, a.world, a.clock);
    enough::witness(people);
    let mut handled = people.iter().any(enough::roused);
    // Where the children already round the rover have put themselves.
    let mut taken: Vec<i8> = people.iter().filter(|p| young::after_rover(p)).map(|p| p.lane).collect();
    // Somebody has worked out a way to somewhere this step. It is the one
    // slow thing anybody does, so the next of them waits a step to do it.
    let mut planned = false;
    for i in 0..people.len() {
        let dt = people[i].turn.lives;
        if dt == 0.0 {
            continue;
        }
        // Whoever they are having a word with.
        let other = people[i].talk.and_then(|t| people.get(t.with)).map(company::face);
        let p = &mut people[i];
        let errand = errands.iter().position(|e| e.who == i && !e.find);
        let stage = errand.map(|e| errands[e].stage);
        // Everything of theirs that is still out in the world somewhere.
        let wants = |e: &Errand| e.who == i && e.stage == Stage::Waiting;
        let chore = |item: usize| a.chores.iter().copied().find(|c| c.who == i && c.item == item);
        let in_reach = |p: &Resident, range: f32| {
            let errand = errands.iter().position(|e| wants(e) && within_reach(p, e.item, &a, range, false)).map(Job::Errand);
            errand.or_else(|| a.chores.iter().copied().find(|c| c.who == i && within_reach(p, c.item, &a, range, c.shelved)).map(Job::Chore))
        };
        // A chore follows the thing: where it goes can change under them.
        if let Some(Job::Chore(old)) = p.job {
            p.job = chore(old.item).map(Job::Chore);
            if p.job.is_some_and(|j| matches!(j, Job::Chore(new) if new.to != old.to)) {
                p.path.clear();
            }
        }
        let task = a.tasks.get(i).copied().flatten();
        let sore = a.sore.get(i).copied().flatten();
        // The thing they are after, and whether it stands on a shelf.
        let waiting_for = match p.job {
            Some(Job::Errand(e)) if wants(&errands[e]) => Some((errands[e].item, false)),
            Some(Job::Chore(c)) => Some((c.item, c.shelved)),
            _ => None,
        };
        p.wave = (p.wave - dt).max(0.0);
        p.cross = (p.cross - dt).max(0.0);
        p.snub = (p.snub - dt).max(0.0);
        enough::cool(p, dt);
        p.nod = (p.nod - dt).max(0.0);
        p.shrug = (p.shrug - dt).max(0.0);
        let to_rover = rover_at - p.at();
        let near = to_rover.length();
        let same_level = (a.rover.pos.y - p.pos.y).abs() < 4.0;
        // Their parcel is coming down the road on the rover.
        let coming = near < 24.0 && same_level && (errands.iter().any(|e| wants(e) && riding(e.item, &a)) || a.chores.iter().any(|c| c.who == i && !c.shelved && riding(c.item, &a)));
        // That, or a job that will not wait, is worth getting wet for.
        p.called_out = coming || task.is_some_and(|t| t.1) || p.job.is_some() || a.chores.iter().any(|c| c.who == i) || (p.sheltering && in_reach(p, 14.0).is_some());
        if p.doing == Doing::Indoors {
            p.gaze = None;
            company::attend(p, other, None);
            if rooms::notice(p, a.rover, a.world, a.clock) {
                events.push(Event::People(Met(i)));
            }
            if p.heed.is_some() {
                p.gaze = p.heed;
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
                p.room = None;
                p.seat = 0.0;
                p.crouch = 0.0;
                let step = p.threshold();
                p.take_leave();
                p.pos = Vec3::new(step.x, a.world.height(step.x, step.y), step.y);
                p.doing = Doing::Walking;
                p.target = None;
            }
            continue;
        }
        // Out in a boat: the boat has them, and nothing ashore can call them in.
        if p.doing == Doing::Rowing {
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
        // Shoulder to shoulder with it for a whole crossing, nobody stares at a
        // rover all the way: a look now and then, and the rest is for the sea.
        let looking = !p.riding() || ((a.clock / crate::game::TIME_RATE) as usize / 7 + i).is_multiple_of(3);
        p.gaze = (near < 12.0 && same_level && looking).then(|| a.rover.pos + Vec3::Y * 0.15);
        if let Some(at) = p.hail.filter(|_| p.free()) {
            p.gaze = Some(at);
            if p.doing == Doing::At(Act::Stand) {
                p.turn(heading_to(at.xz() - p.at()), dt * 1.2);
            }
        }
        if let Some(&spill) = spills.iter().find(|s| s.distance(p.pos) < 16.0).filter(|_| p.free()) {
            p.gaze = Some(spill);
            if p.doing == Doing::At(Act::Stand) {
                p.turn(heading_to(spill.xz() - p.at()), dt * 1.2);
            }
        }
        company::attend(p, other, (near < 12.0 && same_level).then(|| a.rover.pos + Vec3::Y * 0.15));
        // On or off a bench: nobody drops onto one, or is off it at once.
        let sat = if p.doing == Doing::At(Act::Sit) && p.speed < 0.05 { 1.0 } else { 0.0 };
        p.seat += (sat - p.seat).clamp(-1.7 * dt, 1.3 * dt);
        // A wave for a rover that comes by, once every few hours.
        if near < 8.5 && same_level && p.free() && a.clock - p.greeted > 3.0 * 3600.0 {
            p.greeted = a.clock;
            if !p.met {
                p.met = true;
                events.push(Event::People(Met(i)));
            }
            match sore {
                // No wave for the machine that went through their wall.
                Some(hole) => {
                    p.point = Some(hole);
                    p.cross = CROSS;
                    p.doing = Doing::Answering(0.0);
                    events.push(Event::People(Answered(i, Answer::Blame)));
                }
                // Nor for one that has been running into them.
                None if p.sour() => {}
                None => p.wave = 2.0,
            }
        }
        // The screen on its nose is saying something, and they can see the glass.
        let nose = a.rover.forward().xz().normalize_or_zero();
        // Held up in front of them there is no missing it, whichever way it faces.
        let legible = p.holding_rover() || near < READ_RANGE && same_level && !a.rover.tipped() && a.rover.vel.length() < 3.0 && nose.dot(-to_rover) > 0.3 * near;
        // Acknowledge a greeting on the way to or from a handoff. Leave
        // the hands and the route alone, and concentrate during the lift.
        let on_job = sore.is_none() && matches!(p.doing,
            Doing::Fetching | Doing::Carrying | Doing::ToGift | Doing::ToRover | Doing::Confronting | Doing::Hoisting(_) | Doing::Hauling(_));
        if let Some(s) = a.shown.filter(|s| s.serial != p.answered && legible &&
            (p.free() || (on_job && matches!(s.sign, Sign::Hello | Sign::Thanks)))) {
            p.answered = s.serial;
            let about = s.item.and_then(|item| errands.iter().position(|e| e.item == item && e.stage == Stage::Waiting));
            let theirs = about.is_some_and(|e| errands[e].who == i) || s.whose == Some(i);
            let answer = match (s.sign, about) {
                (Sign::Eyes, _) => None,
                // Sore about the wall: whatever it is saying, that comes first.
                _ if sore.is_some() && !theirs => {
                    p.point = sore;
                    Some(Answer::Blame)
                }
                (Sign::Hello, _) if on_job => p.hear(Answer::Nod),
                (Sign::Hello, _) => p.hear(Answer::Wave),
                (Sign::Thanks, _) => p.hear(Answer::Nod),
                // It can ask somebody else.
                _ if p.sour() && !theirs => Some(Answer::Snub),
                // Their own: a nod, and they will have it off the rack as soon as it stops.
                (Sign::Ask, Some(e)) if errands[e].who == i => Some(Answer::Nod),
                (Sign::Ask, Some(e)) if p.knows(i, &errands[e]) => {
                    p.point = Some(whereabouts[errands[e].who]);
                    told.push((e, i, whereabouts[errands[e].who].xz()));
                    Some(Answer::Point)
                }
                (Sign::Ask, None) if s.whose == Some(i) => Some(Answer::Nod),
                (Sign::Ask, None) if s.belongs.is_some() => {
                    p.point = s.belongs;
                    Some(Answer::Point)
                }
                (Sign::Ask, None) if s.item.is_none() => {
                    // Offer a fresh lead first. If the driver already has
                    // the names, still give a bearing until they've been.
                    let destination = crate::island::outings(i).iter().chain(p.outings)
                        .filter_map(|name| a.world.place_named(name))
                        .filter(|&j| s.found[j].is_none())
                        .min_by_key(|&j| s.heard[j]);
                    Some(if let Some(j) = destination {
                        let at = a.world.places[j].pos;
                        p.point = Some(Vec3::new(at.x, a.world.height(at.x, at.y), at.y));
                        Answer::Directions(j)
                    } else {
                        Answer::Shrug
                    })
                }
                (Sign::Ask, _) => Some(Answer::Shrug),
                // Running flat, and it shows. Whoever has a wound pack
                // brings it over; anybody else knows where the nearest post is.
                (Sign::Low, _) if a.rover.flooded => Some(Answer::Shrug),
                (Sign::Low, _) if a.rover.charge() < LOW && p.free() && !p.young && p.cranked != Some(today) && !charging => {
                    charging = true;
                    Some(Answer::Charge)
                }
                (Sign::Low, _) => match s.post {
                    Some(j) => {
                        let at = a.world.places[j].pos;
                        p.point = Some(Vec3::new(at.x, a.world.height(at.x, at.y) + 1.0, at.y));
                        Some(Answer::Post(j))
                    }
                    None => Some(Answer::Shrug),
                },
            };
            if let Some(answer) = answer {
                p.answer(i, answer, a.clock, events);
            }
        }
        // Or it is saying something with its body or its lamps, where they can see it.
        if let Some((gesture, serial)) = a.gesture.filter(|&(g, serial)| serial != p.gestured && g.seen(a.rover, p.pos)
            && (p.free() || (on_job && near < crate::gesture::BODY_RANGE))) {
            p.gestured = serial;
            let answer = match gesture {
                _ if p.stung > 0.0 => None,
                _ if sore.is_some() => {
                    p.point = sore;
                    Some(Answer::Blame)
                }
                // Lamps blinked from down the road are no way to say sorry.
                Gesture::Flash if p.sour() && near > crate::gesture::BODY_RANGE => None,
                Gesture::Wiggle | Gesture::Flash if on_job => p.hear(Answer::Nod),
                Gesture::Wiggle | Gesture::Flash => p.hear(Answer::Wave),
                // A nod back is for a machine they know. A stranger only watches it rock.
                Gesture::Nod if p.met => p.hear(Answer::Nod),
                Gesture::Nod => None,
            };
            match answer {
                // Lamps blinked from down the road: a wave, and back to work.
                Some(Answer::Wave) if near > crate::gesture::BODY_RANGE => {
                    p.wave = 1.8;
                    p.gaze = Some(a.rover.pos + Vec3::Y * 0.15);
                    events.push(Event::People(Answered(i, Answer::Wave)));
                }
                Some(answer) => p.answer(i, answer, a.clock, events),
                None => {}
            }
        }
        // Flag it down.
        if coming && p.free() {
            p.gaze = Some(a.rover.pos + Vec3::Y * 0.15);
            p.beckon -= dt;
            if p.beckon <= 0.0 {
                p.beckon = 4.0;
                p.wave = 1.6;
            }
        }
        // Something of theirs for a rover that helped, once it is standing
        // still beside them with nothing else going on.
        let gift = a.owed.iter().find(|(who, _)| *who == i).map(|(_, k)| *k);
        let standing = a.rover.vel.length() < 0.3 && !a.rover.tipped() && !a.rover.flooded && a.over == 0.0;
        p.put_off = (p.put_off - dt).max(0.0);
        if gift.is_some() && sore.is_none() && !p.sour() && p.free() && p.job.is_none() && !coming && standing && near < 9.0 && same_level && !p.sheltering && p.put_off == 0.0 && in_reach(p, 14.0).is_none() {
            p.doing = Doing::ToGift;
            p.on_way = 0.0;
        }
        // Or, with nothing to give it, somewhere to take it.
        if let Some(sight) = a.sights.iter().find(|s| s.who == i)
            && gift.is_none() && sore.is_none() && !p.sour() && task.is_none() && p.free() && p.job.is_none() && !coming && standing && !a.arm.busy()
            && near < lead::ASK && same_level && !p.travelling() && !p.sheltering && p.put_off == 0.0 && in_reach(p, 14.0).is_none()
        {
            p.lead = Some(*sight);
            p.doing = Doing::ToInvite;
            p.on_way = 0.0;
        }
        enough::notice(p, a.rover, handled);
        handled |= enough::roused(p);
        let mut crouch = 0.0;
        p.reach = None;
        // A child's ordinary way of getting about is half a skip.
        p.hurry = if p.young { 1.4 } else { 1.0 };
        if p.young {
            let busy = sore.is_some() || p.sour() || coming || gift.is_some();
            young::notice(p, &a, busy, &mut taken, dt);
        }
        match p.doing {
            Doing::Indoors | Doing::Rowing | Doing::Reeling(_) | Doing::Sprawled(_) | Doing::Rising(_) => {}
            Doing::ToPeer | Doing::Peering(_) | Doing::Scattering(_) | Doing::Racing(_) => {
                crouch = young::step(p, i, &mut a, dt, events);
            }
            Doing::Confronting | Doing::Bracing(_) | Doing::Hoisting(_) | Doing::Hauling(_) | Doing::Dumping(_) => {
                crouch = enough::step(p, i, &mut a, dt, events);
            }
            Doing::ToInvite | Doing::Inviting(_) | Doing::Leading(_) | Doing::Showing(_) => {
                crouch = lead::step(p, i, &mut a, dt, events);
            }
            Doing::Walking => {
                let want = p.wanted(minute, stage, task);
                let unsure = p.target != Some(want) && planned;
                if p.target != Some(want) && !unsure {
                    planned = p.station.is_none() && !p.riding();
                    p.target = Some(want);
                    let to = match want {
                        Target::Home => p.door,
                        Target::Spot(s) => s.at,
                    };
                    p.path = passage::way(p, a.world, to);
                }
                if let Some(job) = in_reach(p, 14.0) {
                    p.job = Some(job);
                    p.doing = Doing::Fetching;
                } else if unsure || p.seat > 0.1 || company::hold(p, other, dt) {
                    // Getting up, or stopped for a word.
                } else if let Some(&next) = p.path.first() {
                    if p.walk(a.world, next, p.corner(a.world), dt) {
                        p.path.remove(0);
                    }
                    // Getting nowhere: think again from here, and round it.
                    if p.stuck > 6.0 {
                        p.stuck = 0.0;
                        let to = if let Target::Spot(s) = want { s.at } else { p.door };
                        p.path = passage::way(p, a.world, to);
                    }
                } else {
                    p.speed = 0.0;
                    match want {
                        Target::Home => p.doing = Doing::Indoors,
                        Target::Spot(s) if s.act == Act::Drink && p.go_in(a.world, s.at) => {}
                        Target::Spot(s) => {
                            if p.turn(s.face, dt).abs() < 0.1 {
                                p.doing = Doing::At(s.act);
                            }
                        }
                    }
                }
            }
            Doing::At(act) => {
                let want = p.wanted(minute, stage, task);
                p.speed = 0.0;
                crouch = act.crouch();
                let fetch = in_reach(p, 14.0);
                match want {
                    _ if fetch.is_some() => {
                        p.job = fetch;
                        p.doing = Doing::Fetching;
                    }
                    // Still their spot, though the work there may have moved on.
                    Target::Spot(s) if p.station.is_some() || p.riding() || p.target.is_some_and(|t| matches!(t, Target::Spot(old) if old.at == s.at)) => {
                        p.target = Some(want);
                        p.doing = Doing::At(s.act);
                        if p.at().distance(s.at) > 0.4 && near > 1.8 {
                            // Shoved or stepped off their spot: go back to it.
                            p.path = vec![s.at];
                            p.doing = Doing::Walking;
                        } else if s.act != Act::Sit && company::hold(p, other, dt) {
                            // Up from the work, and turned to them.
                            crouch = 0.0;
                        } else if (coming || s.act == Act::Stand) && near < 8.0 && same_level && looking {
                            // Nothing in their hands: turn and watch it go by.
                            p.turn(heading_to(to_rover), dt * 0.6);
                        } else {
                            p.turn(s.face, dt * 0.6);
                        }
                    }
                    _ => p.doing = Doing::Walking,
                }
            }
            Doing::Fetching => match waiting_for {
                Some((item, shelved)) if within_reach(p, item, &a, 18.0, shelved) => {
                    let at = a.items[item].pos.xz();
                    if p.walk(a.world, at, if shelved { 1.0 } else { 0.8 }, dt) && p.turn(heading_to(at - p.at()), dt).abs() < 0.25 {
                        p.doing = Doing::Lifting(0.0);
                    }
                }
                // It drove off, or somebody else has it.
                _ => p.doing = Doing::Pause(0.0),
            },
            Doing::Lifting(t) => match waiting_for {
                Some((item, shelved)) if (shelved || !a.items[item].carried) && a.items[item].pos.xz().distance(p.at()) < if shelved { 1.3 } else { 1.05 } => {
                    // Off the player's rack, or their own errand: worth telling.
                    let told = matches!(p.job, Some(Job::Errand(_))) || riding(item, &a);
                    let it = &mut a.items[item];
                    p.speed = 0.0;
                    p.turn(heading_to(it.pos.xz() - p.at()), dt);
                    p.reach = Some(it.pos);
                    crouch = ((0.6 * p.build.height - (it.pos.y - p.pos.y)) / (0.42 * p.build.height)).clamp(0.0, 1.0);
                    let ready = (p.crouch - crouch).abs() < 0.12;
                    p.doing = Doing::Lifting(t + if ready { dt } else { 0.0 });
                    if t > 0.7 {
                        if a.arm.held.is_some_and(|h| h.item == item) {
                            a.arm.open();
                        }
                        it.carried = true;
                        it.vel = Vec3::ZERO;
                        it.ang = Vec3::ZERO;
                        p.carrying = Some(item);
                        p.doing = Doing::Carrying;
                        p.path.clear();
                        if told {
                            events.push(Event::People(Handed(i, item)));
                            if p.make_up() {
                                events.push(Event::People(MadeUp(i)));
                            }
                        }
                    }
                }
                _ => p.doing = Doing::Pause(0.0),
            },
            Doing::Carrying => {
                // Where to stand, and what to face, to set it down.
                let (stand, towards) = match (p.job, a.bot.as_deref()) {
                    (Some(Job::Errand(e)), _) => (errands[e].stand, errands[e].bench.xz()),
                    (Some(Job::Chore(Chore { to: Put::Shelf { at, stand }, .. })), _) => (stand, at.xz()),
                    (Some(Job::Chore(Chore { to: Put::Rack, .. })), Some(bot)) => {
                        // Beside the cooler, whichever side they are already on.
                        let rack = cargo::rack_centre(bot).xz();
                        let right = (bot.rot * Vec3::X).xz().normalize_or_zero();
                        let side = if (p.at() - rack).dot(right) < 0.0 { -1.0 } else { 1.0 };
                        (rack + right * side * 0.8, rack)
                    }
                    _ => {
                        p.doing = Doing::Walking;
                        continue;
                    }
                };
                if p.path.last().is_none_or(|end| end.distance(stand) > 0.3) {
                    p.path = path(a.world, p.at(), stand, p.radius());
                }
                let next = p.path[0];
                let last = p.path.len() == 1;
                if p.walk(a.world, next, p.corner(a.world), dt) {
                    if !last {
                        p.path.remove(0);
                    } else if p.turn(heading_to(towards - p.at()), dt).abs() < 0.15 {
                        p.doing = Doing::Setting(0.0);
                    }
                }
            }
            Doing::Setting(t) => {
                let Some(item) = p.carrying else {
                    p.doing = Doing::Walking;
                    continue;
                };
                // Where it ends up and which way it lies there.
                let (bench, lie) = match (p.job, a.bot.as_deref()) {
                    (Some(Job::Errand(e)), _) => (errands[e].bench, Quat::from_rotation_y(-errands[e].bench_yaw)),
                    (Some(Job::Chore(Chore { to: Put::Shelf { at, .. }, .. })), _) => (at, Quat::IDENTITY),
                    (Some(Job::Chore(Chore { to: Put::Rack, .. })), Some(bot)) if bot.vel.length() < 0.5 && cargo::rack_centre(bot).xz().distance(p.at()) < 1.3 => {
                        (cargo::rack_centre(bot) + bot.up() * (a.items[item].half.y + 0.012), bot.rot)
                    }
                    // It drove off from under their hands.
                    _ => {
                        p.doing = Doing::Carrying;
                        p.path.clear();
                        continue;
                    }
                };
                crouch = ((0.6 * p.build.height - (bench.y - p.pos.y)) / (0.42 * p.build.height)).clamp(0.0, 1.0);
                p.doing = Doing::Setting(t + dt);
                let it = &mut a.items[item];
                it.pos = p.hands().lerp(bench, (t / 0.8).clamp(0.0, 1.0));
                it.rot = Quat::from_rotation_y(-p.heading).slerp(lie, (t / 0.8).clamp(0.0, 1.0));
                if t > 1.0 {
                    it.pos = bench;
                    it.rot = lie;
                    p.carrying = None;
                    match p.job.take() {
                        Some(Job::Errand(e)) => {
                            errands[e].delivered = Some(a.clock);
                            errands[e].known = true;
                            if errands[e].work > 0.0 {
                                errands[e].stage = Stage::Working;
                            } else {
                                // It only had to come home.
                                errands[e].stage = Stage::Done;
                                errands[e].finished = Some(a.clock);
                                events.push(Event::People(Finished(e)));
                            }
                            p.doing = Doing::Thanking(0.0);
                        }
                        Some(Job::Chore(Chore { to: Put::Rack, .. })) => {
                            // Let go: from here it rides like anything else.
                            it.carried = false;
                            it.vel = Vec3::ZERO;
                            it.ang = Vec3::ZERO;
                            it.wake();
                            events.push(Event::Bot(Loaded(i, item)));
                            p.doing = Doing::Pause(0.6);
                        }
                        _ => p.doing = Doing::Pause(0.9),
                    }
                }
            }
            Doing::Thanking(t) => {
                p.gaze = Some(a.rover.pos + Vec3::Y * 0.15);
                p.turn(heading_to(to_rover), dt);
                if t < 0.4 && t + dt >= 0.4 {
                    p.wave = 1.8;
                }
                p.doing = if t > 2.6 { Doing::Walking } else { Doing::Thanking(t + dt) };
                p.target = None;
            }
            Doing::ToRover => {
                let r: &Rover = match (p.helps_bot, a.bot.as_deref()) {
                    (true, Some(bot)) => bot,
                    _ => a.rover,
                };
                p.gaze = Some(r.pos);
                if !r.tipped() || r.pos.xz().distance(p.at()) > 45.0 || r.flooded {
                    p.doing = Doing::Pause(0.0);
                } else if p.walk(a.world, r.pos.xz(), 0.75, dt) {
                    p.doing = Doing::Righting(0.0);
                }
            }
            Doing::Righting(t) => {
                let r: &mut Rover = match (p.helps_bot, a.bot.as_deref_mut()) {
                    (true, Some(bot)) => bot,
                    _ => a.rover,
                };
                p.speed = 0.0;
                p.gaze = Some(r.pos);
                p.turn(heading_to(r.pos.xz() - p.at()), dt);
                crouch = 0.85;
                p.reach = Some(r.pos);
                p.doing = Doing::Righting(t + dt);
                let up = r.up();
                if up.y > 0.9 {
                    events.push(if p.helps_bot { Event::Bot(SetUp(i)) } else { Event::People(Righted(i)) });
                    p.doing = Doing::Pause(-1.0);
                } else if t > 7.0 || r.pos.xz().distance(p.at()) > 1.6 {
                    p.doing = Doing::Pause(0.0);
                } else if t > 0.6 {
                    // Both hands under the low side, and up it comes.
                    let axis = up.cross(Vec3::Y).normalize_or_zero();
                    r.twist += axis * 95.0 - r.ang * 9.0;
                    r.push += Vec3::Y * 80.0;
                }
            }
            Doing::Pause(t) => {
                p.speed = 0.0;
                p.gaze = Some(a.rover.pos + Vec3::Y * 0.15);
                p.doing = if t > 1.4 { Doing::Walking } else { Doing::Pause(t + dt) };
                p.target = None;
            }
            Doing::Answering(t) => {
                p.speed = 0.0;
                p.target = None;
                p.gaze = Some(a.rover.pos + Vec3::Y * 0.15);
                match p.point {
                    // A look at it, and then a shoulder.
                    _ if p.snub > 0.0 => {
                        if t > 0.35 {
                            let side = if to_rover.dot(dir(p.heading).perp()) > 0.0 { -1.0 } else { 1.0 };
                            let off = p.at() - to_rover.normalize_or_zero() * 3.0 + to_rover.perp().normalize_or_zero() * side * 3.0;
                            p.gaze = Some(Vec3::new(off.x, p.pos.y + 1.05 * p.build.height, off.y));
                            p.turn(heading_to(off - p.at()), dt);
                        }
                    }
                    // Turn to it, look where the arm goes, then back to see it was understood.
                    Some(at) if t > 0.4 => {
                        p.turn(heading_to(at.xz() - p.at()), dt);
                        if t < 1.9 {
                            p.gaze = Some(at);
                        }
                    }
                    _ => {
                        p.turn(heading_to(to_rover), dt);
                    }
                }
                if t > if p.point.is_some() { POINT } else { ANSWER } {
                    p.point = None;
                    p.doing = Doing::Walking;
                } else {
                    p.doing = Doing::Answering(t + dt);
                }
            }
            Doing::ToGift => {
                p.gaze = Some(a.rover.pos + Vec3::Y * 0.15);
                p.target = None;
                p.on_way += dt;
                match gift {
                    // Something is in the way that they cannot get round. Later, then.
                    Some(_) if p.on_way > 14.0 => {
                        p.put_off = 25.0;
                        p.doing = Doing::Pause(0.0);
                    }
                    Some(k) if standing && near < 14.0 => {
                        // Round to whichever side of it the thing goes on.
                        let spot = a.rover.pos + a.rover.rot * k.mount(&a.rover.spec);
                        let out = (spot - a.rover.pos).xz().normalize_or_zero();
                        let stand = spot.xz() + out * (p.radius() + 0.3);
                        // From the far side, go round the end of it and not through it.
                        let me = p.at() - rover_at;
                        let across = Vec2::new(-out.y, out.x);
                        let side = if me.dot(across) < 0.0 { -1.0 } else { 1.0 };
                        let round = rover_at + across * side * (p.radius() + 0.75) + out * 0.35;
                        if me.dot(out) < 0.2 {
                            p.walk(a.world, round, 0.1, dt);
                        } else if p.walk(a.world, stand, 0.15, dt) && p.turn(heading_to(spot.xz() - p.at()), dt).abs() < 0.25 {
                            p.doing = Doing::Gifting(0.0);
                        }
                    }
                    // It drove off before they got there. Another time.
                    _ => p.doing = Doing::Pause(0.0),
                }
            }
            Doing::Gifting(t) => {
                p.speed = 0.0;
                p.target = None;
                match gift {
                    Some(k) if a.rover.vel.length() < 0.6 && near < 2.2 => {
                        let spot = a.rover.pos + a.rover.rot * k.mount(&a.rover.spec);
                        p.gaze = Some(spot);
                        p.turn(heading_to(spot.xz() - p.at()), dt);
                        p.reach = Some(spot);
                        crouch = ((0.6 * p.build.height - (spot.y - p.pos.y)) / (0.42 * p.build.height)).clamp(0.0, 1.0);
                        let ready = (p.crouch - crouch).abs() < 0.12;
                        p.doing = Doing::Gifting(t + if ready { dt } else { 0.0 });
                        if t > 2.2 {
                            events.push(Event::People(Gifted(i)));
                            // Stand back and look at it.
                            p.doing = Doing::Thanking(0.0);
                        }
                    }
                    _ => p.doing = Doing::Pause(0.0),
                }
            }
            Doing::ToCharge => {
                p.gaze = Some(a.rover.pos + Vec3::Y * 0.15);
                p.target = None;
                p.on_way += dt;
                let still = a.rover.vel.length() < 0.6 && !a.rover.tipped() && !a.rover.flooded;
                if !still || near > 20.0 || p.on_way > 20.0 {
                    // It drove off, or there is no getting to it.
                    p.doing = Doing::Pause(0.0);
                } else {
                    // Round to the flank the socket is on, and not through the machine.
                    let spot = a.rover.pos + a.rover.rot * socket(&a.rover.spec);
                    let out = (a.rover.rot * Vec3::NEG_X).xz().normalize_or_zero();
                    let stand = spot.xz() + out * (p.radius() + 0.3);
                    let me = p.at() - rover_at;
                    let across = Vec2::new(-out.y, out.x);
                    let side = if me.dot(across) < 0.0 { -1.0 } else { 1.0 };
                    let round = rover_at + across * side * (p.radius() + 0.75) + out * 0.35;
                    if me.dot(out) < 0.2 {
                        p.walk(a.world, round, 0.1, dt);
                    } else if p.walk(a.world, stand, 0.15, dt) && p.turn(heading_to(spot.xz() - p.at()), dt).abs() < 0.25 {
                        p.doing = Doing::Charging(0.0);
                    }
                }
            }
            Doing::Charging(t) => {
                p.speed = 0.0;
                p.target = None;
                let spot = a.rover.pos + a.rover.rot * socket(&a.rover.spec);
                if a.rover.vel.length() < 0.6 && near < 2.2 && !a.rover.flooded && t < CRANK {
                    p.gaze = Some(spot);
                    p.turn(heading_to(spot.xz() - p.at()), dt);
                    p.reach = Some(spot);
                    crouch = ((0.6 * p.build.height - (spot.y - p.pos.y)) / (0.42 * p.build.height)).clamp(0.0, 1.0);
                    if (p.crouch - crouch).abs() < 0.12 {
                        // What the pack holds goes in at the rate the crank turns.
                        a.rover.battery_wh = (a.rover.battery_wh + CRANK_WH * dt / CRANK).min(a.rover.spec.battery_wh);
                        p.cranked = Some(today);
                        p.doing = Doing::Charging(t + dt);
                    }
                } else {
                    if t > 0.0 {
                        events.push(Event::People(Charged(i)));
                    }
                    // Stand back and see whether it perks up.
                    p.doing = if t >= CRANK { Doing::Thanking(0.0) } else { Doing::Pause(0.0) };
                }
            }
            Doing::ToPush => {
                p.gaze = Some(a.rover.pos + Vec3::Y * 0.15);
                p.target = None;
                p.on_way += dt;
                let (panel, fwd) = push_panel(a.rover, p.push_way);
                if a.rover.tipped() || a.rover.flooded || near > PUSH_RANGE + 8.0 || a.bogged == 0.0 {
                    // It got itself out, or went over: nothing to push.
                    p.doing = Doing::Pause(0.0);
                } else if p.on_way > 18.0 {
                    // No getting round to it. Leave it a while.
                    p.put_off = 25.0;
                    p.doing = Doing::Pause(0.0);
                } else {
                    // Round to the end it is trying to get away from, and not through the machine.
                    let stand = panel.xz() - fwd * (p.radius() + 0.2);
                    let me = p.at() - rover_at;
                    let across = Vec2::new(-fwd.y, fwd.x);
                    let side = if me.dot(across) < 0.0 { -1.0 } else { 1.0 };
                    let round = rover_at + across * side * (p.radius() + 0.75) - fwd * 0.35;
                    if me.dot(-fwd) < 0.2 {
                        p.walk(a.world, round, 0.1, dt);
                    } else if p.walk(a.world, stand, 0.15, dt) && p.turn(heading_to(fwd), dt).abs() < 0.3 {
                        p.doing = Doing::Pushing(0.0);
                        p.pushed_from = rover_at;
                        p.slack = 0.0;
                    }
                }
            }
            Doing::Pushing(t) => {
                p.target = None;
                let way = p.push_way;
                let (panel, fwd) = push_panel(a.rover, way);
                let stand = panel.xz() - fwd * (p.radius() + 0.2);
                let trying = a.rover.throttle * way > 0.3;
                p.slack = if trying { 0.0 } else { p.slack + dt };
                let moved = rover_at.distance(p.pushed_from);
                let off = p.at().distance(stand);
                let along = a.rover.vel.dot(a.rover.forward()) * way;
                if a.rover.tipped() || a.rover.flooded || off > 0.9 || p.slack > 2.5 || a.rover.throttle * way < -0.3 {
                    // It went over, got away from them or stopped trying: hands off.
                    if moved > 1.0 {
                        events.push(Event::People(Pushed(i)));
                    }
                    p.doing = Doing::Pause(0.0);
                } else if (a.bogged == 0.0 && moved > 0.6) || moved > PUSH_FAR {
                    // Away it goes. Stand and watch it.
                    events.push(Event::People(Pushed(i)));
                    p.put_off = 6.0;
                    p.doing = Doing::Thanking(0.0);
                    // All their weight was on it, and it is not there any more.
                    if along > 0.5 {
                        balance::unbalance(p, a.world, fwd * 0.07 * p.build.height, fwd * along, balance::Culprit::Nobody);
                        p.after = Some(Doing::Thanking(0.0));
                        continue;
                    }
                } else if t > 14.0 {
                    // It is not coming out this way. Enough.
                    if moved > 1.0 {
                        events.push(Event::People(Pushed(i)));
                    } else {
                        p.shrug = 1.9;
                    }
                    p.put_off = 40.0;
                    p.doing = Doing::Pause(0.0);
                } else {
                    // Keep up with it a step at a time, hands on the panel.
                    if off > 0.05 {
                        p.walk(a.world, stand, 0.05, dt);
                    } else {
                        p.speed = (p.speed - 6.0 * dt).max(0.0);
                    }
                    p.turn(heading_to(fwd), dt);
                    p.gaze = Some(panel + Vec3::new(fwd.x, 0.0, fwd.y) * 2.0);
                    p.reach = Some(panel);
                    crouch = 0.45;
                    if trying && off < 0.45 && (p.crouch - crouch).abs() < 0.12 {
                        // As hard as it takes to bring it up to a walk, and no harder.
                        let ease = (1.0 - along / (0.8 * p.pace())).clamp(0.0, 1.0);
                        let f = a.rover.forward() * way * PUSH * p.build.bulk * ease;
                        a.rover.shove(panel, f);
                    }
                    p.doing = Doing::Pushing(t + dt);
                }
            }
        }
        p.crouch += (crouch - p.crouch).clamp(-1.6 * dt, 1.6 * dt);
        if let (Doing::Carrying, Some(item)) = (p.doing, p.carrying) {
            let it = &mut a.items[item];
            it.pos = it.pos.lerp(p.hands(), 1.0 - (-10.0 * dt).exp());
            it.rot = it.rot.slerp(Quat::from_rotation_y(-p.heading), 1.0 - (-10.0 * dt).exp());
        }
        if p.holding_rover() || matches!(p.doing, Doing::Lifting(_) | Doing::Righting(_) | Doing::ToRover | Doing::Gifting(_) | Doing::Charging(_) | Doing::Pushing(_)) {
            continue;
        }
        if same_level && !balance::strike(p, i, a.world, a.rover, balance::Culprit::Player, events) {
            meet(p, a.world, a.rover, dt);
        }
        if let Some(bot) = a.bot.as_deref_mut()
            && (bot.pos.y - p.pos.y).abs() < 4.0
            && !balance::strike(p, i, a.world, bot, balance::Culprit::Bot, events)
        {
            meet(p, a.world, bot, dt);
        }
        balance::pelted(p, a.world, a.items);
    }
    pace::note(people);
    for (e, by, at) in told {
        errands[e].told = Some((by, at));
    }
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
