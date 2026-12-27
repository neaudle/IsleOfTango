//! A gull, and somebody's dinner out of doors.
//!
//! Gulls stand about wherever the island eats in the open, and they are
//! not there for the view. One of them picks a bowl. It comes down a few
//! metres off and walks in while nobody is looking, a step at a time, and
//! stands still looking at the sea whenever the eater's head comes up.
//! What happens is between the bird's nerve and the eater's attention:
//! someone talking looks up less often than someone eating alone, someone
//! robbed last week looks up all the time, nobody sees what is behind
//! them, and a neighbour across the table may say so or may not. Seen in
//! time the bird is waved off and hops back to try again, as often as it
//! has the nerve for. Not seen, it goes in.
//!
//! What it gets depends on the dinner. Out of a bowl it gets a mouthful
//! and is gone, and the bowl may go over. A roll or a flatbread it takes
//! whole, and then it has a load: it flies low and slow with it, the
//! owner can be after it, and every other gull in sight wants it too.
//! They come in on its tail until it lets go; the thing falls; one of
//! them may have it out of the air, or it lands, and then it is whoever
//! gets there first. Someone taken from behind may go over backwards off
//! the bench. Someone who jumps for a low bird on a wet day may sit down.
//!
//! All of that is played by `Raid`, a tick at a time, in the eater's own
//! frame: metres ahead of them and to their left. The island does not
//! know which bench anyone is on, so nothing here depends on it.
//!
//! What must stay true:
//! - Nothing is made or lost but one serving: the one the eater had. It
//!   is theirs until the island closes the raid, and then it is eaten,
//!   or it is gone.
//! - Nobody's day is rewritten. Someone whose dinner went is hungry, and
//!   does about that what they would have done anyway.
//! - The picture (`sim_preview::snatch`) steps the same `Raid` and decides
//!   nothing.
use super::*;
use crate::dialogue::Line;
pub use crate::gust::{Build, V};
use crate::stories::Told;
use std::fmt::Write;

pub const SYSTEM: &str = "gulls";
/// How many the island keeps.
const KEPT: usize = 40;
pub const HZ: f32 = 30.;
const DT: f32 = 1. / HZ;
/// No raid is followed longer than this.
const LONGEST: f32 = 48.;
/// The quiet between two on the whole island.
const APART: Minute = 25;
/// How long someone who has been robbed keeps an eye out.
const WARY: Minute = 10 * 1440;
/// How long a place's gulls remember that it paid.
const LEARNT: Minute = 7 * 1440;
/// How far from the nearest shore birds a table is still theirs.
const RANGE: f64 = 520.;
/// Where the dinner is: this far ahead of the eater, this high.
pub const FOOD: V = V { x: 0.46, y: 0. };
pub const FOOD_H: f32 = 0.92;
/// How far an owner goes after it.
const LEASH: f32 = 9.5;
const G: f32 = 9.8;

/// Somebody else at the table, or near enough to see.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Witness {
    pub who: Id,
    /// The kind to say "behind you".
    pub keen: bool,
    /// The kind to laugh.
    pub merry: bool,
}

/// Everything a raid starts from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Launch {
    pub seed: u64,
    pub owner: Build,
    /// Where the bird comes from, radians round from dead ahead of the
    /// eater, to their left.
    pub bearing: f32,
    /// How far off it comes down to have a look.
    pub stand: f32,
    /// Its nerve, 0 to 1.
    pub bold: f32,
    /// Robbed lately, and looking up.
    pub wary: bool,
    /// In company, and not.
    pub busy: bool,
    /// The dinner goes in one piece (a roll, a flatbread) rather than a
    /// mouthful out of a bowl.
    pub whole: bool,
    /// What the bird has to carry, kilograms.
    pub heavy: f32,
    /// Other gulls about.
    pub mob: u8,
    /// A roof over the place, this high.
    #[serde(default)]
    pub ceiling: Option<f32>,
    pub wet: bool,
    #[serde(default)]
    pub witnesses: Vec<Witness>,
}

/// What a bird is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Coming down to have a look.
    Coming,
    Standing,
    /// A step or two nearer.
    Stepping,
    /// Put up, and coming down again further off.
    Hop,
    /// Going in.
    Dart,
    /// Making off, with it or without.
    Away,
    /// After whoever has it, or after it.
    Chase,
    /// Down on it.
    Ground,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bird {
    pub at: V,
    pub h: f32,
    /// The way it points, radians from ahead toward the left.
    pub yaw: f32,
    pub speed: f32,
    pub mode: Mode,
    /// Seconds in this mode.
    pub t: f32,
    until: f32,
    from: V,
    goal: V,
    cool: f32,
    /// Whether it is in this at all yet.
    pub about: bool,
}

/// Where the piece is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Piece {
    /// Still the eater's.
    Plate,
    /// In this bird's bill.
    Bill(usize),
    Falling,
    Lying,
    /// Back in its owner's hand.
    Hand,
    Gone,
}

/// What the eater is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stance {
    Eating,
    /// An arm at it.
    Shooing,
    /// Round the bowl with both arms.
    Covering,
    Startled,
    /// Getting up.
    Rising,
    Chasing,
    /// A jump and a swipe.
    Lunging,
    Down,
    /// Standing looking after it.
    Shaking,
    /// Picking it up.
    Stooping,
    /// Going back to sit down.
    Back,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Man {
    pub at: V,
    pub facing: V,
    pub stance: Stance,
    /// Seconds in this stance.
    pub t: f32,
    /// Looking up from the bowl until this second.
    pub looking: f32,
    glance: f32,
    alert: f32,
    saw: bool,
    cool: f32,
    pub ran: f32,
    pub lunges: u8,
}

/// Something that happened in it, for whoever tells it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Happening {
    Landed,
    /// A witness (a slot) said so.
    Warned(usize),
    Shooed,
    /// Got both arms round it in time.
    Guarded,
    Grab,
    /// The bowl went over.
    Tipped,
    /// The eater went over backwards.
    Over,
    Up,
    Lunge,
    /// A swipe that connected.
    Swiped,
    Slip,
    /// Another bird (by number) got on its tail.
    Harried(usize),
    Dropped,
    /// Another bird had it out of the air.
    Robbed(usize),
    /// It came down on its owner.
    Bonk,
    /// A bird got to it on the ground.
    Pounced(usize),
    Gulped,
    Recovered,
    GaveUp,
    /// A witness (a slot) laughed.
    Laughed(usize),
    /// The bird gave it up.
    Quit,
}

/// How it came out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum End {
    /// Seen off for good.
    SawOff,
    /// A mouthful gone; the rest eaten.
    Pecked,
    /// The bowl on the ground.
    Tipped,
    /// The dinner went with the gulls.
    Taken,
    /// Got back. Whether it was then eaten is the owner's affair.
    Recovered,
}

/// One raid, a tick at a time.
#[derive(Clone, Debug)]
pub struct Raid {
    pub launch: Launch,
    pub tick: u32,
    /// Bird 0 is the one that started it.
    pub birds: Vec<Bird>,
    pub piece: Piece,
    pub at: V,
    pub h: f32,
    vel: V,
    vh: f32,
    pub man: Man,
    pub seen: Vec<(u32, Happening)>,
    pub end: Option<End>,
    pub over: Option<u32>,
    /// Times the bird has been put up.
    pub shoos: u8,
    /// Times it has changed bills.
    pub changes: u8,
    pub tipped: bool,
    grabbed: Option<u32>,
    held_since: u32,
    warned: bool,
    laugh: Option<(u32, usize)>,
    rolls: u32,
}

fn turn(yaw: f32, want: f32, most: f32) -> f32 {
    let d = (want - yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    yaw + d.clamp(-most, most)
}

fn dir(a: f32) -> V {
    V::new(a.cos(), a.sin())
}

impl Raid {
    pub fn new(launch: Launch) -> Self {
        let out = dir(launch.bearing);
        let stand = out * launch.stand + FOOD;
        let first = Bird {
            at: out * (launch.stand + 11.) + FOOD,
            h: launch.ceiling.map_or(5., |c| c - 0.9),
            yaw: launch.bearing + std::f32::consts::PI,
            speed: 8.,
            mode: Mode::Coming,
            t: 0.,
            until: 0.,
            from: stand,
            goal: stand,
            cool: 0.,
            about: true,
        };
        let mut birds = vec![first];
        for k in 0..launch.mob as usize {
            let side = if k % 2 == 0 { 1. } else { -1. };
            let a = launch.bearing + side * (0.5 + 0.45 * k as f32);
            birds.push(Bird { at: dir(a) * (10. + 3. * k as f32), h: launch.ceiling.map_or(3. + k as f32, |c| c - 1.), yaw: a + std::f32::consts::PI, speed: 0., mode: Mode::Chase, about: false, ..first });
        }
        let mut raid = Raid {
            tick: 0,
            birds,
            piece: Piece::Plate,
            at: FOOD,
            h: FOOD_H,
            vel: V::ZERO,
            vh: 0.,
            man: Man { at: V::ZERO, facing: V::new(1., 0.), stance: Stance::Eating, t: 0., looking: 0., glance: 0., alert: 0., saw: false, cool: 0., ran: 0., lunges: 0 },
            seen: vec![],
            end: None,
            over: None,
            shoos: 0,
            changes: 0,
            tipped: false,
            grabbed: None,
            held_since: 0,
            warned: false,
            laugh: None,
            rolls: 0,
            launch,
        };
        raid.man.glance = raid.interval() * raid.roll();
        raid
    }

    pub fn seconds(&self) -> f32 {
        self.tick as f32 * DT
    }

    /// The next number between 0 and 1.
    fn roll(&mut self) -> f32 {
        self.rolls += 1;
        (draw(self.launch.seed, self.rolls as Id, 0x6a11) % 10_000) as f32 / 10_000.
    }

    fn note(&mut self, h: Happening) {
        self.seen.push((self.tick, h));
    }

    pub fn happened(&self, want: fn(&Happening) -> bool) -> bool {
        self.seen.iter().any(|(_, h)| want(h))
    }

    /// How many times the bird may be put up before it gives the place up.
    fn tries(&self) -> u8 {
        1 + (self.launch.bold * 2.6) as u8
    }

    /// From how far it goes in.
    fn strike(&self) -> f32 {
        1.2 + 0.3 * (draw(self.launch.seed, 7, 0x57) % 100) as f32 / 100.
    }

    /// Seconds between one look up from the bowl and the next.
    fn interval(&self) -> f32 {
        let base = if self.launch.wary {
            1.3
        } else if self.launch.busy {
            4.6
        } else {
            2.9
        };
        if self.man.alert > 0. { base * 0.45 } else { base }
    }

    /// Whether the eater could see something there if they looked.
    fn in_view(&self, p: V) -> bool {
        let to = (p - self.man.at).unit();
        to.dot(self.man.facing) > -0.32
    }

    /// Whether the eater has their eyes on the first bird this tick.
    pub fn watched(&self) -> bool {
        self.seconds() < self.man.looking && self.in_view(self.birds[0].at)
    }

    fn top(&self, at: V) -> f32 {
        match self.launch.ceiling {
            Some(c) if at.len() < 19. => c - 0.7,
            _ => 7.,
        }
    }

    /// A bird on the wing for one tick toward a place and a height.
    fn wing(&mut self, k: usize, to: V, height: f32, want: f32, rate: f32, climb: f32) {
        let top = self.top(self.birds[k].at);
        let b = &mut self.birds[k];
        let d = to - b.at;
        if d.len() > 0.05 {
            b.yaw = turn(b.yaw, d.y.atan2(d.x), rate * DT);
        }
        b.speed += (want - b.speed) * (1. - (-DT * 2.6).exp());
        b.at = b.at + dir(b.yaw) * (b.speed * DT);
        b.h = (b.h + ((height - b.h) * 2.2).clamp(-3.6, climb) * DT).clamp(0., top.max(b.h - 3.6 * DT));
    }

    fn set(&mut self, k: usize, mode: Mode) {
        let b = &mut self.birds[k];
        b.mode = mode;
        b.t = 0.;
    }

    /// The first bird is put up: back off and try again, or give it up.
    fn put_up(&mut self) {
        self.shoos += 1;
        if self.shoos > self.tries() {
            self.note(Happening::Quit);
            self.quit(0);
            self.end = Some(End::SawOff);
            return;
        }
        let r = self.roll();
        let out = dir(self.launch.bearing + (r - 0.5) * 0.9);
        let b = &mut self.birds[0];
        b.from = b.at;
        b.goal = out * (3.3 + 1.2 * r) + FOOD;
        self.set(0, Mode::Hop);
    }

    /// A bird goes off with nothing.
    fn quit(&mut self, k: usize) {
        let away = (self.birds[k].at - self.man.at).unit();
        let b = &mut self.birds[k];
        b.goal = b.at + if away == V::ZERO { dir(b.yaw) } else { away } * 60.;
        b.speed = b.speed.max(3.);
        self.set(k, Mode::Away);
    }

    /// A bird has it and makes off.
    fn take(&mut self, k: usize) {
        let r = self.roll();
        // On along its own line, and round whoever is in the way.
        let b = self.birds[k];
        let line = if b.speed > 1. { b.yaw } else { self.launch.bearing + std::f32::consts::PI };
        let veer = (0.5 + 0.6 * r) * if self.rolls % 2 == 0 { 1. } else { -1. };
        let b = &mut self.birds[k];
        b.goal = b.at + dir(line + veer) * 70.;
        b.cool = 0.9;
        b.speed = b.speed.max(2.5);
        self.piece = Piece::Bill(k);
        self.held_since = self.tick;
        self.set(k, Mode::Away);
    }

    fn let_fall(&mut self, k: usize) {
        let b = self.birds[k];
        self.piece = Piece::Falling;
        self.at = b.at;
        self.h = b.h;
        self.vel = dir(b.yaw) * (b.speed * 0.7);
        self.vh = 0.;
        self.note(Happening::Dropped);
        self.set(k, Mode::Chase);
    }

    fn laugh_soon(&mut self) {
        if self.laugh.is_some() {
            return;
        }
        let merry: Vec<usize> = self.launch.witnesses.iter().enumerate().filter(|(_, w)| w.merry).map(|(k, _)| k).collect();
        if !merry.is_empty() && self.roll() < 0.7 {
            let k = merry[(self.roll() * merry.len() as f32) as usize % merry.len()];
            self.laugh = Some((self.tick + 24, k));
        }
    }

    /// The first bird gets to the bowl.
    fn arrive(&mut self) {
        if self.man.stance == Stance::Covering {
            self.note(Happening::Guarded);
            self.man.alert = 8.;
            self.put_up();
            return;
        }
        self.note(Happening::Grab);
        self.grabbed = Some(self.tick);
        self.take(0);
        let unseen = !self.man.saw;
        if !self.launch.whole {
            let tip = if self.man.stance == Stance::Shooing { 0.5 } else { 0.2 };
            if self.roll() < tip {
                self.tipped = true;
                self.note(Happening::Tipped);
            }
        }
        // The start it gives them.
        let light = (70. / self.launch.owner.mass).clamp(0.7, 1.6);
        let odds = if unseen { 0.2 } else { 0.07 } * light * if self.launch.owner.rash { 1.25 } else { 1. };
        self.man.t = 0.;
        if self.roll() < odds {
            self.man.stance = Stance::Down;
            self.man.cool = 3.4;
            self.note(Happening::Over);
        } else {
            self.man.stance = Stance::Startled;
        }
        self.laugh_soon();
        // Everything else with wings has seen it.
        if self.launch.whole {
            for b in self.birds.iter_mut().skip(1) {
                b.about = true;
                b.speed = 6.;
            }
        }
    }

    fn step_first(&mut self) {
        let now = self.seconds();
        let b = self.birds[0];
        let watched = self.watched();
        // Nothing doing for this long, and there are other dinners.
        let idle = self.seen.last().map_or(0., |&(tick, _)| (self.tick - tick) as f32 / HZ);
        if matches!(b.mode, Mode::Standing | Mode::Stepping) && idle > 15. && self.end.is_none() {
            self.note(Happening::Quit);
            self.quit(0);
            self.end = Some(End::SawOff);
            return;
        }
        match b.mode {
            Mode::Coming => {
                let d = (b.goal - b.at).len();
                self.wing(0, b.goal, (d * 0.45).min(5.), (d * 1.5).clamp(1.3, 8.), 4., 2.);
                if d < 0.35 {
                    let face = FOOD - b.goal;
                    let wait = 0.9 + 1.2 * self.roll();
                    let b = &mut self.birds[0];
                    b.at = b.goal;
                    b.h = 0.;
                    b.speed = 0.;
                    b.yaw = face.y.atan2(face.x);
                    b.until = wait;
                    self.set(0, Mode::Standing);
                    self.note(Happening::Landed);
                }
            }
            Mode::Standing => {
                let face = FOOD - b.at;
                // Looked at, it finds something out at sea to look at.
                let want = if watched { face.y.atan2(face.x) + 1.5 } else { face.y.atan2(face.x) };
                self.birds[0].yaw = turn(b.yaw, want, 5. * DT);
                if watched && b.t > 7. {
                    // Stared at that long, it remembers somewhere else to be.
                    self.note(Happening::Quit);
                    self.quit(0);
                    self.end = Some(End::SawOff);
                } else if watched {
                    // And it goes the moment the head goes down again.
                    self.birds[0].until = b.t + 0.12;
                } else if b.t >= b.until {
                    if face.len() <= self.strike() {
                        self.birds[0].speed = 6.5;
                        self.set(0, Mode::Dart);
                    } else {
                        let stride = (0.4 + 0.35 * self.roll()).min(face.len() - self.strike() + 0.1);
                        self.birds[0].goal = b.at + face.unit() * stride;
                        self.set(0, Mode::Stepping);
                    }
                }
            }
            Mode::Stepping => {
                let d = b.goal - b.at;
                if watched || d.len() < 0.03 {
                    // Close in, it does not hang about.
                    let close = (b.at - self.man.at).len() < 2.7 && !watched;
                    let wait = if close { 0.05 } else { 0.45 + (1.1 - 0.5 * self.launch.bold) * self.roll() };
                    self.birds[0].until = wait;
                    self.set(0, Mode::Standing);
                } else {
                    let b = &mut self.birds[0];
                    b.at = b.at + d.unit() * (0.62 * DT).min(d.len());
                    b.yaw = d.y.atan2(d.x);
                }
            }
            Mode::Hop => {
                let u = (b.t / 0.95).min(1.);
                let d = b.goal - b.from;
                let wait = 1.5 + 3.2 * (1. - self.launch.bold) * self.roll();
                let b = &mut self.birds[0];
                b.at = b.from + d * u;
                b.h = 1.1 * (u * std::f32::consts::PI).sin();
                b.yaw = if u < 1. { d.y.atan2(d.x) } else { (FOOD - b.at).y.atan2((FOOD - b.at).x) };
                b.speed = 0.;
                if u >= 1. {
                    b.h = 0.;
                    b.until = wait;
                    self.set(0, Mode::Standing);
                }
            }
            Mode::Dart => {
                let d = FOOD - b.at;
                if d.len() < 0.22 {
                    self.arrive();
                } else {
                    let b = &mut self.birds[0];
                    b.yaw = d.y.atan2(d.x);
                    b.at = b.at + d.unit() * (b.speed * DT).min(d.len());
                    b.h += (FOOD_H + 0.12 - b.h) * (b.speed * DT / d.len()).min(1.);
                }
            }
            _ => self.step_flier(0),
        }
        let _ = now;
    }

    /// A bird in the air after the grab.
    fn step_flier(&mut self, k: usize) {
        let b = self.birds[k];
        if !b.about {
            return;
        }
        let load = self.launch.heavy;
        match b.mode {
            Mode::Away if self.piece == Piece::Bill(k) => {
                // Getting a load off the ground is slow work.
                let held = (self.tick - self.held_since) as f32 * DT;
                let want = (7.4 - 13. * load).max(3.6) * (0.55 + 0.45 * (held / 2.5).min(1.));
                let climb = (1.8 - 4.6 * load).max(0.4);
                self.wing(k, b.goal, 6., want, 2.2, climb);
                // A mouthful is down before anyone can do anything about it.
                if (!self.launch.whole && held > 1.2) || (self.launch.whole && self.changes >= 2 && held > 2.4) {
                    self.piece = Piece::Gone;
                    self.note(Happening::Gulped);
                    self.end = Some(if !self.launch.whole && !self.tipped {
                        End::Pecked
                    } else if !self.launch.whole {
                        End::Tipped
                    } else {
                        End::Taken
                    });
                } else if self.birds[k].at.len() > 36. || held > 9. {
                    // Off to wherever it eats such things.
                    self.piece = Piece::Gone;
                    self.end = Some(End::Taken);
                }
            }
            Mode::Away => self.wing(k, b.goal, 7., 8.5, 1.6, 2.4),
            Mode::Chase => {
                let (to, height) = match self.piece {
                    Piece::Bill(j) if j != k => (self.birds[j].at, self.birds[j].h + 0.15),
                    Piece::Falling => (self.at, self.h),
                    // Not while someone is standing over it.
                    Piece::Lying if (self.man.at - self.at).len() < 1.7 && self.man.stance != Stance::Down => (self.at, 2.4),
                    Piece::Lying => (self.at, 0.),
                    _ => {
                        self.quit(k);
                        return;
                    }
                };
                let near = (to - b.at).len();
                let want = if self.piece == Piece::Lying && height == 0. { (near * 2.).clamp(1.5, 9.) } else { 10.5 };
                self.wing(k, to, height, want, 3.4, 3.);
                let b = self.birds[k];
                let gap = (to - b.at).len().hypot(height - b.h);
                match self.piece {
                    Piece::Bill(j) if gap < 0.9 && self.birds[j].cool <= 0. => {
                        self.birds[j].cool = 0.9;
                        self.note(Happening::Harried(k));
                        // It jinks, and may let go.
                        let side = if self.roll() < 0.5 { 0.7 } else { -0.7 };
                        let j_at = self.birds[j].at;
                        self.birds[j].yaw += side;
                        self.birds[j].goal = j_at + dir(self.birds[j].yaw) * 70.;
                        if self.roll() < 0.24 + 1.1 * load {
                            self.let_fall(j);
                        }
                    }
                    Piece::Falling if gap < 0.75 && self.h > 0.5 && self.changes < 2 && b.cool <= 0. => {
                        self.birds[k].cool = 0.5;
                        if self.roll() < 0.5 {
                            self.changes += 1;
                            self.note(Happening::Robbed(k));
                            self.take(k);
                        }
                    }
                    Piece::Lying if height == 0. && gap < 0.4 => {
                        let b = &mut self.birds[k];
                        b.at = self.at;
                        b.h = 0.;
                        b.speed = 0.;
                        self.set(k, Mode::Ground);
                        self.piece = Piece::Gone;
                        self.note(Happening::Pounced(k));
                        self.end = Some(End::Taken);
                    }
                    _ => {}
                }
            }
            Mode::Ground | Mode::Coming | Mode::Standing | Mode::Stepping | Mode::Hop | Mode::Dart => {}
        }
        if self.piece == Piece::Bill(k) {
            self.at = self.birds[k].at;
            self.h = self.birds[k].h;
        }
    }

    fn step_piece(&mut self) {
        if self.piece != Piece::Falling {
            return;
        }
        self.vh -= G * DT;
        self.vel = self.vel * (1. - 0.6 * DT);
        self.at = self.at + self.vel * DT;
        self.h += self.vh * DT;
        // On the way down it may find its owner.
        let under = (self.man.at - self.at).len() < 0.5 && self.man.stance != Stance::Down;
        if under && self.h < 1.7 && self.vh < -2. && !self.happened(|h| matches!(h, Happening::Bonk)) {
            self.note(Happening::Bonk);
            self.vh = 1.2;
            self.vel = self.man.facing * 0.9;
            if matches!(self.man.stance, Stance::Chasing | Stance::Shaking) {
                self.man.stance = Stance::Startled;
                self.man.t = 0.;
            }
            self.laugh_soon();
        }
        if self.h <= 0. {
            self.h = 0.;
            self.piece = Piece::Lying;
        }
    }

    fn step_man(&mut self) {
        let now = self.seconds();
        let load = self.launch.heavy;
        let pace = self.launch.owner.pace * if self.launch.wet { 0.85 } else { 1. };
        let first = self.birds[0];
        self.man.t += DT;
        self.man.alert = (self.man.alert - DT).max(0.);
        self.man.cool = (self.man.cool - DT).max(0.);
        let on_ground = matches!(first.mode, Mode::Standing | Mode::Stepping | Mode::Dart);
        match self.man.stance {
            Stance::Eating if self.piece == Piece::Plate && self.end.is_none() => {
                // Somebody across the table may say so.
                let near = (first.at - self.man.at).len();
                if !self.warned && on_ground && near < 3.3 && !self.man.saw {
                    let keen: Vec<usize> = self.launch.witnesses.iter().enumerate().filter(|(_, w)| w.keen).map(|(k, _)| k).collect();
                    if !keen.is_empty() && self.roll() < 0.06 * DT * keen.len() as f32 {
                        self.warned = true;
                        let k = keen[self.rolls as usize % keen.len()];
                        self.note(Happening::Warned(k));
                        self.man.facing = (first.at - self.man.at).unit();
                        self.man.looking = now + 0.8;
                    }
                }
                if now >= self.man.glance {
                    self.man.looking = self.man.looking.max(now + 0.55);
                    let gap = self.interval() * (0.6 + 0.8 * self.roll());
                    self.man.glance = now + gap;
                }
                if now < self.man.looking && on_ground && self.in_view(first.at) && near < 3.8 {
                    self.man.saw = true;
                    if first.mode == Mode::Dart {
                        let left = (FOOD - first.at).len() / first.speed.max(1.);
                        let reflex = if self.launch.owner.pace > 4. { 0.13 } else { 0.22 };
                        if left > reflex {
                            self.man.stance = Stance::Covering;
                            self.man.t = 0.;
                        }
                    } else if near < 2.05 {
                        self.man.stance = Stance::Shooing;
                        self.man.t = 0.;
                        self.man.alert = 7.;
                        self.note(Happening::Shooed);
                        self.put_up();
                    } else {
                        // Seen further off, it is only kept an eye on.
                        self.man.alert = self.man.alert.max(4.);
                    }
                }
            }
            Stance::Eating => {}
            Stance::Shooing if self.man.t > 0.9 => self.man.stance = Stance::Eating,
            Stance::Covering if self.man.t > 1.3 => self.man.stance = Stance::Eating,
            Stance::Startled if self.man.t > 0.5 => {
                let after = self.launch.whole || self.launch.owner.rash;
                let about = matches!(self.piece, Piece::Bill(_) | Piece::Falling | Piece::Lying);
                self.man.t = 0.;
                if after && about {
                    self.man.stance = Stance::Rising;
                    self.note(Happening::Up);
                } else {
                    self.man.stance = if self.man.at.len() > 0.2 { Stance::Shaking } else { Stance::Eating };
                }
            }
            Stance::Rising if self.man.t > 0.45 => {
                self.man.stance = Stance::Chasing;
                self.man.t = 0.;
            }
            Stance::Chasing => {
                let to = match self.piece {
                    Piece::Bill(k) => Some(self.birds[k].at),
                    Piece::Falling | Piece::Lying => Some(self.at),
                    _ => None,
                };
                let held = matches!(self.piece, Piece::Bill(_));
                let far = self.man.at.len() > if held { LEASH } else { LEASH + 9. } || (self.man.t > 5.5 && held);
                match to {
                    Some(to) if !far => {
                        let d = to - self.man.at;
                        let reach = if self.piece == Piece::Lying { 0.6 } else { 0.25 };
                        if d.len() > reach {
                            let step = d.unit() * (pace * DT).min(d.len());
                            self.man.at = self.man.at + step;
                            self.man.ran += step.len();
                            self.man.facing = d.unit();
                        }
                        match self.piece {
                            Piece::Lying if d.len() <= 0.7 => {
                                self.man.stance = Stance::Stooping;
                                self.man.t = 0.;
                            }
                            Piece::Bill(k) if d.len() < 1.05 && self.birds[k].h < 2.5 && self.man.cool <= 0. => {
                                self.man.stance = Stance::Lunging;
                                self.man.t = 0.;
                                self.man.cool = 1.3;
                                self.man.lunges += 1;
                                self.note(Happening::Lunge);
                                let odds = 0.3 + 0.9 * load - 0.12 * (self.birds[k].h - 1.5);
                                if self.roll() < odds {
                                    self.note(Happening::Swiped);
                                    self.let_fall(k);
                                } else if self.roll() < if self.launch.wet { 0.38 } else if self.launch.owner.rash { 0.14 } else { 0.05 } {
                                    self.man.stance = Stance::Down;
                                    self.man.cool = 3.2;
                                    self.note(Happening::Slip);
                                    self.laugh_soon();
                                }
                            }
                            _ => {}
                        }
                    }
                    _ => {
                        if to.is_some() {
                            self.note(Happening::GaveUp);
                        }
                        self.man.stance = Stance::Shaking;
                        self.man.t = 0.;
                    }
                }
            }
            Stance::Lunging if self.man.t > 0.5 => {
                self.man.stance = Stance::Chasing;
                self.man.t = 0.;
            }
            Stance::Down if self.man.cool <= 0. => {
                let about = matches!(self.piece, Piece::Bill(_) | Piece::Falling | Piece::Lying);
                self.man.t = 0.;
                self.man.stance = if about && self.launch.whole && self.at.len() < LEASH + 3. { Stance::Chasing } else { Stance::Shaking };
            }
            Stance::Stooping if self.man.t > 0.7 => {
                if self.piece == Piece::Lying {
                    self.piece = Piece::Hand;
                    self.note(Happening::Recovered);
                    self.end = Some(End::Recovered);
                }
                self.man.stance = Stance::Back;
                self.man.t = 0.;
            }
            Stance::Shaking if self.man.t > 1.6 => {
                self.man.stance = Stance::Back;
                self.man.t = 0.;
            }
            Stance::Back => {
                let d = V::ZERO - self.man.at;
                if d.len() < 0.08 {
                    self.man.at = V::ZERO;
                    self.man.facing = V::new(1., 0.);
                    self.man.stance = Stance::Eating;
                    self.man.t = 0.;
                } else {
                    self.man.at = self.man.at + d.unit() * (1.5 * DT).min(d.len());
                    self.man.facing = d.unit();
                }
            }
            _ => {}
        }
    }

    pub fn step(&mut self) {
        if self.over.is_some() {
            return;
        }
        self.tick += 1;
        for b in &mut self.birds {
            b.t += DT;
            b.cool = (b.cool - DT).max(0.);
        }
        self.step_first();
        for k in 1..self.birds.len() {
            self.step_flier(k);
        }
        self.step_piece();
        self.step_man();
        if let Some((at, k)) = self.laugh
            && self.tick == at
        {
            self.note(Happening::Laughed(k));
        }
        if self.end.is_none() && self.seconds() > LONGEST {
            self.end = Some(match self.piece {
                Piece::Plate => End::SawOff,
                Piece::Hand => End::Recovered,
                _ => End::Taken,
            });
            self.man.stance = if self.man.at.len() > 0.1 { Stance::Back } else { Stance::Eating };
        }
        let settled = self.man.stance == Stance::Eating && self.man.at == V::ZERO;
        if self.end.is_some() && settled && self.laugh.is_none_or(|(at, _)| self.tick > at + 30) {
            self.over = Some(self.tick);
        }
        if self.seconds() > LONGEST + 20. {
            self.over = Some(self.tick);
        }
    }

    pub fn play(&mut self) {
        while self.over.is_none() {
            self.step();
        }
    }
}

/// One go a gull had at somebody's dinner.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Snatch {
    pub serial: u32,
    pub who: Id,
    pub room: Id,
    /// The dish.
    pub item: Id,
    pub at: Minute,
    /// When it was over at the table.
    pub until: Minute,
    pub launch: Launch,
    pub end: End,
    pub ticks: u32,
    /// Times the bird was waved off, and whether the eater went over.
    pub shoos: u8,
    pub over: bool,
    pub lunges: u8,
    pub ran: f32,
    /// Bills it went through.
    pub changes: u8,
    pub bonk: bool,
    /// Who said "behind you", and who laughed.
    #[serde(default)]
    pub warned: Option<Id>,
    #[serde(default)]
    pub laughed: Option<Id>,
    pub event: u64,
    #[serde(default)]
    pub closed: Option<u64>,
    /// Whether what was got back was eaten.
    #[serde(default)]
    pub eaten: bool,
}

impl Snatch {
    /// The raid as it began: step it to see it again.
    pub fn raid(&self) -> Raid {
        Raid::new(self.launch.clone())
    }
    /// Whether the bird got anything.
    pub fn paid(&self) -> bool {
        self.end != End::SawOff
    }
    /// Whether the serving is gone.
    pub fn lost(&self) -> bool {
        matches!(self.end, End::Tipped | End::Taken) || (self.end == End::Recovered && !self.eaten)
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Snatches {
    #[serde(default)]
    pub all: Vec<Snatch>,
    #[serde(default)]
    next: u32,
    #[serde(default)]
    last: Minute,
    /// Who is keeping an eye out, and until when.
    #[serde(default)]
    wary: BTreeMap<Id, Minute>,
    /// When a place last paid, by room.
    #[serde(default)]
    paid: BTreeMap<Id, Vec<Minute>>,
}

impl Snatches {
    pub fn is_empty(&self) -> bool {
        self.all.is_empty() && self.next == 0
    }
}

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

/// Whether a dish goes in one piece.
fn whole(key: &str) -> bool {
    ["roll", "flatbread", "fritter", "cake", "loaf", "toast", "leather", "crisped", "pancake", "pie"].iter().any(|w| key.contains(w))
}

/// What a gull gets out of a bowl of it.
fn mouthful(name: &str) -> &'static str {
    let has = |w: &str| name.contains(w);
    if has("dumpling") {
        "a dumpling"
    } else if has("fish ball") {
        "a fish ball"
    } else if has("luncheon meat") {
        "a slice of luncheon meat"
    } else if has("cod") || has("fish") {
        "a piece of fish"
    } else if has("mussel") || has("shellfish") || has("urchin") || has("tidepool") {
        "a mussel"
    } else if has("potato") {
        "a lump of potato"
    } else if has("rice") {
        "a clump of rice"
    } else if has("berry") {
        "a beakful of berries"
    } else {
        "a beakful"
    }
}

impl Sim {
    /// Every go a gull has had at somebody's dinner that the island remembers.
    pub fn snatches(&self) -> &[Snatch] {
        &self.s.snatches.all
    }

    /// Whether this resident has been robbed lately and is looking up.
    pub fn gull_wary(&self, i: Id) -> bool {
        self.s.snatches.wary.get(&i).is_some_and(|&until| self.s.clock.now < until)
    }

    /// How many times this place has paid the gulls lately.
    pub fn gulls_paid(&self, room: Id) -> usize {
        let now = self.s.clock.now;
        self.s.snatches.paid.get(&room).map_or(0, |all| all.iter().filter(|&&t| now < t + LEARNT).count())
    }

    /// Whether shore birds have this place in their round.
    fn gulls_reach(&self, room: Id) -> bool {
        let d = &self.s.data;
        let r = &d.rooms[room];
        if !r.outdoor || r.private || r.key.contains("offshore") || r.key.contains("ferry") || r.building == "boat" {
            return false;
        }
        let here = d.anchor(room);
        d.rooms.iter().enumerate().any(|(j, o)| {
            (o.key.contains("pier") || o.key.contains("strand") || o.key.contains("harbor") || o.key.contains("landing")) && {
                let there = d.anchor(j);
                (there[0] - here[0]).hypot(there[1] - here[1]) < RANGE
            }
        })
    }

    /// Each minute: what is over at the table is closed, and somebody
    /// eating in the open may be picked.
    pub(crate) fn update_snatches(&mut self) {
        let now = self.s.clock.now;
        for k in 0..self.s.snatches.all.len() {
            let s = &self.s.snatches.all[k];
            if s.closed.is_none() && now >= s.until {
                self.close_snatch(k);
            }
        }
        if now < self.s.snatches.last + APART && self.s.snatches.last > 0 {
            return;
        }
        let weather = self.weather();
        let light = self.daylight();
        let minute = (now % 1440) as u32;
        let day = light.sunrise.zip(light.sunset).is_none_or(|(up, down)| minute > up + 20 && minute + 20 < down);
        if !day || weather.fog || weather.wind_kmh >= 55 {
            return;
        }
        let seed = self.s.seed;
        for i in 0..self.agents.len() {
            let a = self.get(i);
            if a.act != Eat || a.packed.is_none() || now < a.start + 2 || a.end < now + 7 {
                continue;
            }
            let room = a.room;
            let paid = self.gulls_paid(room).min(3) as u64;
            // In ten thousand, each minute of each dinner.
            let odds = 70 * (2 + paid) / 2 / if weather.precip { 2 } else { 1 };
            if draw(seed, i, now ^ 0x6a11_5eed) % 10_000 >= odds {
                continue;
            }
            if self.active_resident(i).is_none_or(|p| p.machine.is_some() || p.age < 4) || !self.gulls_reach(room) {
                continue;
            }
            if self.s.snatches.all.iter().any(|s| s.who == i && now < s.at + 1440) {
                continue;
            }
            self.gull_picks(i);
            break;
        }
    }

    /// A gull picks this eater's dinner.
    fn gull_picks(&mut self, i: Id) {
        let now = self.s.clock.now;
        let seed = self.s.seed;
        let d = &self.s.data;
        let a = self.get(i);
        let Some(item) = a.packed else { return };
        let room = a.room;
        let p = &d.people[i];
        let dish = &d.items[item];
        let roll = |salt: u64| draw(seed, i, now ^ salt.wrapping_mul(0x51ed_6a11));
        let unit = |salt: u64| (roll(salt) % 1000) as f32 / 1000.;
        let bond = |x: Id, y: Id| self.get(x).bonds.get(&y).map_or(0, |b| b.trust - 2 * b.rivalry);
        let sitting = |j: Id| {
            let b = self.get(j);
            j != i && b.room == room && matches!(b.act, Eat | Talk | Personal | Rest | Wait) && self.active_resident(j).is_some_and(|q| q.machine.is_none() && q.age >= 5)
        };
        let mut near: Vec<Id> = (0..self.agents.len()).filter(|&j| sitting(j)).collect();
        // Whoever they would be sitting with comes first.
        near.sort_by_key(|&j| (-(bond(i, j) + bond(j, i)), draw(seed, j, now ^ 0x77) % 97));
        let busy = near.iter().any(|&j| bond(i, j) >= 8);
        let witnesses: Vec<Witness> = near
            .iter()
            .take(3)
            .map(|&j| {
                let q = &d.people[j];
                Witness { who: j, keen: q.community + 2 * bond(j, i) >= 56 && roll(j as u64 + 40) % 100 < 70, merry: q.social >= 52 && bond(j, i) > -6 }
            })
            .collect();
        let whole = whole(&dish.key);
        let roofed = d.rooms[room].key == HALL_YARD;
        let bearing = (unit(1) * 2. - 1.) * std::f32::consts::PI;
        let paid = self.gulls_paid(room).min(4) as f32;
        let launch = Launch {
            seed: roll(3),
            owner: Build::of(p),
            bearing,
            stand: 2.7 + 1.5 * unit(4),
            bold: (0.15 + 0.6 * unit(5) + 0.1 * paid).min(1.),
            wary: self.gull_wary(i),
            busy,
            whole,
            heavy: if whole { 0.13 + 0.14 * unit(6) } else { 0.03 + 0.03 * unit(6) },
            mob: if whole { 1 + (roll(7) % 3) as u8 } else { 0 },
            ceiling: roofed.then_some(3.7),
            wet: self.weather().precip,
            witnesses,
        };
        let mut raid = Raid::new(launch.clone());
        raid.play();
        let end = raid.end.unwrap_or(End::SawOff);
        let who_is = |k: usize| launch.witnesses[k].who;
        let warned = raid.seen.iter().find_map(|&(_, h)| match h {
            Happening::Warned(k) => Some(who_is(k)),
            _ => None,
        });
        let laughed = raid.seen.iter().find_map(|&(_, h)| match h {
            Happening::Laughed(k) => Some(who_is(k)),
            _ => None,
        });
        let name = first(&p.name).to_string();
        let place = d.rooms[room].spoken();
        let food = dish.name.clone();
        let detail = match (end, raid.shoos) {
            (End::SawOff, _) => format!("A gull came down by {name} at {place} and walked in on the {food} a step at a time."),
            (_, 0) if !raid.happened(|h| matches!(h, Happening::Warned(_))) && launch.bearing.abs() > 1.9 => {
                format!("A gull came in from behind {name} at {place} and went for the {food}.")
            }
            _ => format!("A gull came down by {name} at {place}, walked in on the {food} a step at a time, and went for it."),
        };
        // Fussy people do not eat off the ground. Children do.
        let eaten = end == End::Recovered && (p.age < 14 || p.duty < 58);
        let serial = self.s.snatches.next;
        let event = self.log(i, SYSTEM, "a gull went for the dinner", warned.or(laughed), detail, Payload::Snatch { serial }, vec![]);
        self.s.snatches.next += 1;
        self.s.snatches.last = now;
        self.s.snatches.all.push(Snatch {
            serial,
            who: i,
            room,
            item,
            at: now,
            // Stories run ten island minutes to the real one, and the
            // picture plays this at the pace of people.
            until: now + 1 + (raid.seconds() / 6.).ceil() as Minute,
            launch,
            end,
            ticks: raid.tick,
            shoos: raid.shoos,
            over: raid.happened(|h| matches!(h, Happening::Over)),
            lunges: raid.man.lunges,
            ran: raid.man.ran,
            changes: raid.changes,
            bonk: raid.happened(|h| matches!(h, Happening::Bonk)),
            warned,
            laughed,
            event,
            closed: None,
            eaten,
        });
        if self.s.snatches.all.len() > KEPT {
            self.s.snatches.all.remove(0);
        }
    }

    /// It is over at the table: what it cost, and what was said.
    fn close_snatch(&mut self, k: usize) {
        let s = self.s.snatches.all[k].clone();
        let now = self.s.clock.now;
        let d = &self.s.data;
        let name = |i: Id| first(&d.people[i].name).to_string();
        let who = name(s.who);
        let dish = d.items[s.item].name.clone();
        let bit = mouthful(&dish);
        let pick = (draw(self.s.seed, s.who, s.at ^ 0x6a1) % 3) as usize;
        let mut said: Vec<Line> = vec![];
        let mut say = |who: Id, text: &str| said.push(Line { who, text: text.to_string() });
        let times = |n: u8| ["once", "twice", "three times", "four times"][(n.max(1) as usize - 1).min(3)];
        let mut detail = String::new();
        if let Some(j) = s.warned {
            say(j, ["Behind you.", "Mind your bowl.", "You've got company."][pick]);
            write!(detail, "{} saw it and said so. ", name(j)).unwrap();
        }
        match s.end {
            End::SawOff => {
                say(s.who, ["Go on. Off.", "Not today.", "I can see you."][pick]);
                write!(detail, "{who} waved it off {} and it gave the place up.", times(s.shoos)).unwrap();
            }
            End::Pecked => {
                if s.shoos > 0 {
                    write!(detail, "Waved off {}, it came back, ", times(s.shoos)).unwrap();
                } else {
                    detail.push_str("It ");
                }
                write!(detail, "had {bit} out of the bowl and was gone. {who} looked at what was left and ate it.").unwrap();
                say(s.who, ["That was the good bit.", "It had its feet in it.", "Every time I look down."][pick]);
            }
            End::Tipped => {
                write!(detail, "It had {bit} out of the bowl and put the bowl over going. The {dish} went on the ground and {who} went without.").unwrap();
                say(s.who, ["All of it. Look at that. All of it.", "I had two spoonfuls of that.", "Well, you may as well come back for the rest."][pick]);
            }
            End::Taken => {
                write!(detail, "It took the {dish} whole").unwrap();
                if s.over {
                    write!(detail, " and {who} went over backwards").unwrap();
                }
                if s.ran > 3. {
                    write!(detail, ". {who} was after it for {} metres", (s.ran.round() as i32).max(4)).unwrap();
                    if s.lunges > 0 {
                        write!(detail, " and jumped for it {}", times(s.lunges)).unwrap();
                    }
                }
                detail.push_str(match s.changes {
                    0 => ". It did not let go.",
                    1 => ". Another gull had it off the first in the air, and that was the last of it.",
                    _ => ". Three gulls had it in turn and none of them gave it back.",
                });
                if s.bonk {
                    write!(detail, " It came down on {who}'s head on the way.").unwrap();
                }
                say(s.who, ["That was my dinner.", "I hope it chokes you.", "Come back with that!"][pick]);
            }
            End::Recovered => {
                write!(detail, "It took the {dish} whole. {who} went after it").unwrap();
                if s.lunges > 0 {
                    detail.push_str(", jumped, and knocked it out of the bird's bill");
                } else {
                    detail.push_str(", the other gulls made it let go");
                }
                if s.bonk {
                    write!(detail, ", and it came down on {who}'s head").unwrap();
                }
                if s.eaten {
                    write!(detail, ". {who} picked it up, blew on it and ate it.").unwrap();
                    say(s.who, ["It's fine. It's fine.", "Mine.", "A bit of grit never hurt anybody."][pick]);
                } else {
                    write!(detail, ". {who} picked it up, looked at it, and threw it to them.").unwrap();
                    say(s.who, ["Have it, then.", "Not after that.", "It's been in a gull."][pick]);
                }
            }
        }
        if let Some(j) = s.laughed {
            write!(detail, " {} laughed.", name(j)).unwrap();
        }
        let peer = s.warned.or(s.laughed);
        let event = self.log(s.who, SYSTEM, "after the gull", peer, detail, Payload::Snatch { serial: s.serial }, vec![s.event]);
        if let Some(e) = self.s.event_mut(event) {
            e.said = said;
        }
        self.s.snatches.all[k].closed = Some(event);
        self.s.snatches.wary.insert(s.who, now + WARY);
        if s.paid() {
            let paid = self.s.snatches.paid.entry(s.room).or_default();
            paid.retain(|&t| now < t + LEARNT);
            paid.push(now);
        }
        // The serving, if the eater still has it in front of them.
        let a = self.get(s.who);
        if s.lost() && a.inventory[s.item].count > 0 {
            let eating = a.act == Eat && a.packed == Some(s.item);
            let agent = self.edit(s.who);
            agent.inventory[s.item].count -= 1;
            if eating {
                agent.packed = None;
                agent.plate = None;
            }
        }
        let place = self.s.data.rooms[s.room].spoken();
        let b = self.edit(s.who);
        b.mood = (b.mood
            - match s.end {
                End::SawOff => 0,
                End::Pecked | End::Recovered => 2,
                End::Tipped | End::Taken => 5,
            })
        .max(-100);
        self.remember(
            s.who,
            event,
            match s.end {
                End::SawOff => format!("I saw a gull off my {dish} at {place}."),
                End::Pecked => format!("A gull had {bit} out of my bowl at {place}."),
                End::Tipped => format!("A gull put my {dish} on the ground at {place}."),
                End::Taken => format!("A gull took my {dish} at {place}."),
                End::Recovered => format!("I got my {dish} back off a gull at {place}."),
            },
        );
        let mine = name_of(&self.s.data, s.who);
        if let Some(j) = s.warned {
            for (x, y) in [(s.who, j), (j, s.who)] {
                let b = self.edit(x).bonds.entry(y).or_default();
                b.trust = (b.trust + 1).min(40);
                b.familiar += 1;
            }
            self.remember(j, event, format!("I told {mine} there was a gull at their bowl."));
        }
        if let Some(j) = s.laughed {
            // Laughed with, or laughed at: it depends who is being laughed at.
            let sour = self.s.data.people[s.who].social < 45 || s.over;
            let b = self.edit(s.who).bonds.entry(j).or_default();
            if sour {
                b.rivalry = (b.rivalry + 1).min(40);
            } else {
                b.trust = (b.trust + 1).min(40);
            }
            b.familiar += 1;
            self.remember(j, event, format!("A gull got {mine}'s dinner at {place}. I should not have laughed."));
        }
    }

    /// The Chronicle's account of each.
    pub fn snatch_told(&self, needle: &str) -> Vec<Told> {
        let d = &self.s.data;
        self.s
            .snatches
            .all
            .iter()
            .filter_map(|s| {
                let closed = s.closed?;
                // A bird waved off once is a bad minute, not a story.
                if s.end == End::SawOff && s.shoos < 4 && s.warned.is_none() {
                    return None;
                }
                let name = |i: Id| first(&d.people[i].name).to_string();
                let who = name(s.who);
                let place = d.rooms[s.room].spoken();
                let dish = &d.items[s.item].name;
                let cited = vec![s.event, closed];
                let mut story = String::new();
                for &event in &cited {
                    let Some(e) = self.s.event(event) else { continue };
                    if !story.is_empty() {
                        story.push(' ');
                    }
                    story.push_str(&e.detail);
                    for line in &e.said {
                        write!(story, " “{}”", line.text).unwrap();
                    }
                }
                let headline = match s.end {
                    End::SawOff => format!("{who} and a gull, {} round{}", s.shoos, if s.shoos == 1 { "" } else { "s" }),
                    End::Pecked => format!("A gull had its beak in {who}'s bowl"),
                    End::Tipped => format!("A gull put {who}'s dinner on the ground"),
                    End::Taken if s.over => format!("A gull took {who}'s dinner and {who} went over the bench"),
                    End::Taken if s.changes >= 2 => format!("Three gulls and {who}'s {dish}"),
                    End::Taken => format!("A gull made off with {who}'s {dish}"),
                    End::Recovered if s.eaten => format!("{who} got the {dish} back off a gull, and ate it"),
                    End::Recovered => format!("{who} got the {dish} back off a gull, and did not want it"),
                };
                if !story.to_lowercase().contains(needle) && !headline.to_lowercase().contains(needle) && !place.to_lowercase().contains(needle) {
                    return None;
                }
                let mut people = vec![s.who];
                people.extend(s.warned);
                people.extend(s.laughed.filter(|j| !people.contains(j)));
                let names: Vec<&str> = people.iter().map(|&i| d.people[i].name.as_str()).collect();
                let day = self.s.event(closed).map_or(s.at, |e| e.time) / 1440;
                Some(Told { opening: s.event, last: closed, day, category: "Gulls", headline, story: crate::stories::brief(&story, &names), cited, people, rooms: vec![s.room] })
            })
            .collect()
    }
}

fn name_of(d: &Content, i: Id) -> String {
    first(&d.people[i].name).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn launch(seed: u64) -> Launch {
        Launch {
            seed,
            owner: Build { mass: 70., grip: 104., pace: 4.6, rash: false },
            bearing: 0.9,
            stand: 3.2,
            bold: 0.5,
            wary: false,
            busy: false,
            whole: false,
            heavy: 0.04,
            mob: 0,
            ceiling: None,
            wet: false,
            witnesses: vec![],
        }
    }

    fn tally(make: impl Fn(u64) -> Launch, n: u64) -> std::collections::BTreeMap<String, usize> {
        let mut ends = std::collections::BTreeMap::new();
        for seed in 0..n {
            let mut r = Raid::new(make(seed));
            r.play();
            assert!(r.seconds() < LONGEST + 21., "seed {seed} never ended");
            assert_eq!(r.man.at, V::ZERO, "seed {seed}: the eater is back where they sat");
            *ends.entry(format!("{:?}", r.end.unwrap())).or_default() += 1;
        }
        ends
    }

    #[test]
    fn attention_is_what_keeps_a_dinner() {
        let paid = |ends: &std::collections::BTreeMap<String, usize>| ends.iter().filter(|(k, _)| k.as_str() != "SawOff").map(|(_, n)| n).sum::<usize>();
        let plain = tally(launch, 200);
        let wary = tally(|s| Launch { wary: true, ..launch(s) }, 200);
        let busy = tally(|s| Launch { busy: true, ..launch(s) }, 200);
        let behind = tally(|s| Launch { bearing: 2.9, ..launch(s) }, 200);
        let told = tally(|s| Launch { bearing: 2.9, witnesses: vec![Witness { who: 3, keen: true, merry: false }], ..launch(s) }, 200);
        // Someone looking up keeps it more often than someone talking,
        // nobody sees what is behind them, and a neighbour helps.
        assert!(paid(&wary) < paid(&plain), "{wary:?} {plain:?}");
        assert!(paid(&plain) < paid(&busy), "{plain:?} {busy:?}");
        assert!(paid(&behind) > 190, "{behind:?}");
        assert!(paid(&told) < paid(&behind), "{told:?} {behind:?}");
        // And each of them goes both ways.
        assert!(plain.len() >= 2 && paid(&plain) > 20 && paid(&plain) < 180, "{plain:?}");
    }

    #[test]
    fn a_roll_is_a_load_and_every_gull_wants_it() {
        let roll = |s: u64| Launch { whole: true, heavy: 0.22, mob: 2, bearing: 2.6, owner: Build { mass: 70., grip: 104., pace: 4.6, rash: true }, ..launch(s) };
        let mut dropped = 0;
        let mut robbed = 0;
        let mut back = 0;
        let mut over = 0;
        let mut ran = 0;
        for seed in 0..300 {
            let mut r = Raid::new(roll(seed));
            r.play();
            dropped += r.happened(|h| matches!(h, Happening::Dropped)) as usize;
            robbed += r.happened(|h| matches!(h, Happening::Robbed(_))) as usize;
            back += (r.end == Some(End::Recovered)) as usize;
            over += r.happened(|h| matches!(h, Happening::Over)) as usize;
            ran += (r.man.ran > 3.) as usize;
            // The piece is somewhere all the time, and never in two places.
            assert!(matches!(r.piece, Piece::Gone | Piece::Hand), "seed {seed}: {:?}", r.piece);
            assert!(r.man.ran < 60., "seed {seed}: ran {}", r.man.ran);
        }
        assert!(dropped > 60, "dropped {dropped}");
        assert!(robbed > 10, "robbed {robbed}");
        assert!(back > 10 && back < 200, "back {back}");
        assert!(over > 15 && over < 120, "over {over}");
        assert!(ran > 100, "ran {ran}");
        // A mouthful is not worth anybody's chase.
        let mut r = Raid::new(Launch { bearing: 2.9, ..launch(4) });
        r.play();
        assert!(matches!(r.end, Some(End::Pecked | End::Tipped)), "{:?}", r.end);
    }

    #[test]
    #[ignore]
    fn trace_a_raid() {
        for seed in 0..6 {
            let mut r = Raid::new(Launch { whole: true, heavy: 0.2, mob: 2, bearing: 2.6, owner: Build { mass: 70., grip: 104., pace: 4.6, rash: true }, ..launch(seed) });
            while r.over.is_none() {
                r.step();
                if r.tick % 10 == 0 && r.piece != Piece::Plate {
                    let b = r.birds[0];
                    println!(
                        "t {:>4.1} bird {:?} ({:>5.1},{:>5.1}) h {:.1} | piece {:?} ({:>5.1},{:>5.1}) h {:.1} | man {:?} ({:>4.1},{:>4.1}) look {}",
                        r.seconds(), b.mode, b.at.x, b.at.y, b.h, r.piece, r.at.x, r.at.y, r.h, r.man.stance, r.man.at.x, r.man.at.y, r.watched()
                    );
                }
            }
            println!("{:?} {:?}\n", r.end, r.seen);
        }
    }

    /// What a month does with the island's dinners:
    /// cargo test -p sim_core --lib a_month_of_gulls -- --ignored --nocapture
    #[test]
    #[ignore]
    fn a_month_of_gulls() {
        let mut sim = Sim::new(42, crate::EVERYONE);
        let mut seen = 0;
        for minute in 1..=30 * 1440 {
            sim.advance(minute);
            let fresh: Vec<_> = sim
                .s
                .events
                .iter()
                .filter(|e| e.id >= seen && matches!(e.payload, Payload::Snatch { .. }))
                .map(|e| (e.id, e.time, e.kind.clone(), e.detail.clone(), e.said.iter().map(|l| l.text.clone()).collect::<Vec<_>>()))
                .collect();
            for (id, t, kind, detail, said) in fresh {
                seen = id + 1;
                if let Some(s) = sim.snatches().last().filter(|s| s.at == minute) {
                    let p = sim.position(s.who).xyz;
                    let mut raid = s.raid();
                    raid.play();
                    let seen: Vec<String> = raid.seen.iter().map(|&(tick, h)| format!("{:.1} {h:?}", tick as f32 / HZ)).collect();
                    println!("    look: seed 42 minute {minute} x {:.0} z {:.0} ({:.0} s, {:?}) bearing {:.1} whole {} {}", p[0], p[1], s.ticks as f32 / HZ, s.end, s.launch.bearing, s.launch.whole, seen.join(", "));
                }
                println!("day {} {:02}:{:02} minute {t} {kind}: {detail} {said:?}", t / 1440, t % 1440 / 60, t % 60);
            }
        }
        let mut ends = std::collections::BTreeMap::<String, usize>::new();
        for s in sim.snatches() {
            *ends.entry(format!("{:?}", s.end)).or_default() += 1;
            let p = sim.position(s.who).xyz;
            println!("#{} minute {} {} at {} (x {:.0} z {:.0}) bearing {:.1} bold {:.2} whole {} mob {} secs {:.0} {:?}", s.serial, s.at, sim.s.data.people[s.who].name, sim.s.data.rooms[s.room].name, p[0], p[1], s.launch.bearing, s.launch.bold, s.launch.whole, s.launch.mob, s.ticks as f32 / HZ, s.end);
        }
        println!("{} in all, kept {}: {ends:?}", sim.s.snatches.next, sim.snatches().len());
        for t in sim.snatch_told("") {
            println!("{}: {}", t.headline, t.story);
        }
    }

    #[test]
    fn the_island_remembers_a_gull_at_somebodys_dinner() {
        let mut sim = Sim::new(42, crate::EVERYONE);
        let mut minute = 0;
        let mut had = None;
        while minute < 30 * 1440 && !sim.snatches().iter().any(|s| s.lost() && s.closed.is_some()) {
            minute += 1;
            sim.advance(minute);
            if let Some(s) = sim.snatches().iter().find(|s| s.lost() && s.closed.is_none()) {
                // Until it is over at the table the serving is still theirs.
                had = Some((s.serial, sim.get(s.who).inventory[s.item].count));
                assert!(sim.get(s.who).inventory[s.item].count > 0 || sim.get(s.who).act != Eat);
            }
        }
        let s = sim.snatches().iter().find(|s| s.lost() && s.closed.is_some()).expect("a month of dinners in the open costs somebody one").clone();
        if let Some((serial, count)) = had.filter(|&(serial, count)| serial == s.serial && count > 0) {
            let _ = serial;
            assert_eq!(sim.get(s.who).inventory[s.item].count, count - 1, "one serving went, and only one");
        }
        // The record plays again to the same end.
        let mut again = s.raid();
        again.play();
        assert_eq!(again.tick, s.ticks);
        assert_eq!(again.end, Some(s.end));
        assert!(sim.gull_wary(s.who));
        assert!(sim.gulls_paid(s.room) > 0);
        assert!(sim.snatch_told("").iter().any(|t| t.opening == s.event));
        // It survives a save.
        let saved = toml::to_string(&sim.s.snatches).unwrap();
        let back: Snatches = toml::from_str(&saved).unwrap();
        assert_eq!(back.all, sim.s.snatches.all);
    }
}
