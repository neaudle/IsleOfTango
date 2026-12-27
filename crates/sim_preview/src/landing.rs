//! A basket of fish got from a boat to the scale, as it is seen.
//!
//! The island settles a basket whole (`sim_core::landing`): whose it is,
//! who was on the pier to haul it, whether a gull got into it and what
//! the scale read. This plays it at the pace of people at Crosswind
//! Harbor, whatever speed the island's clock is running at. Each berth
//! has a pair of sheer legs leaning out over the water with a whip rove
//! through the block at their head. The one in the boat hooks the basket
//! on; whoever hauls goes hand over hand and the basket comes up the pier
//! face swinging, is brought in over the edge and set down. Two carry it
//! between them by its handles, one carries it against their chest. At
//! the scale it goes on the hook, the needle swings and settles, the
//! weight is chalked on the board and the fish are tipped into the box
//! for the café. One basket is weighed at a time: the next waits.
//!
//! The board and the box are the day's real landings.
//!
//! Nothing here decides anything.
use crate::bridge::*;
use crate::labour::{self, Acted};
use bevy::prelude::*;
use sim_core::landing::Basket;
use std::collections::HashMap;
use std::sync::Mutex;

/// Real seconds one island minute lasts while stories play.
const SECONDS_A_MINUTE: f64 = 6.;
/// A basket older than this many island minutes is on the board, seen or not.
const STALE: f64 = 9.;
/// Metres of arm, for putting a rope or a handle where a hand is.
const ARM: f32 = 0.58;
/// Shoulder height in arms (`labour`'s own frame has the ground at -2.4).
const SHOULDER_UP: f32 = 2.4;
/// The basket as drawn: its rim above its base, metres.
const RIM: f32 = 0.46;
/// Along the pier from the shore to the scale, and east of its middle.
const SCALE_ALONG: f32 = 57.;
const SCALE_EAST: f32 = 2.15;
/// The scale's hook above the deck.
const HOOK: f32 = 1.3;
/// Kilograms at the end of the dial.
const DIAL: f32 = 10.;
/// Seconds of each part.
const HOOK_ON: f32 = 1.5;
const CLIMB: f32 = 2.4;
const HAUL: f32 = 3.6;
const SWING_IN: f32 = 1.1;
const BELAY: f32 = 3.4;
const TAKE_UP: f32 = 0.9;
const HANG: f32 = 1.0;
const READ: f32 = 2.6;
const TIP: f32 = 1.8;

fn ss(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn flat(v: Vec3) -> Vec3 {
    v.with_y(0.)
}

/// One berth and the way from it to the scale.
#[derive(Clone, Copy, Debug)]
struct Berth {
    /// The pier's edge at the ladder, at deck height.
    edge: Vec3,
    /// Along the edge to the sheer legs.
    whip: f32,
    /// The water, as it stands.
    sole: f32,
    /// The pier's middle line.
    mid: f32,
    /// The shore end of the deck.
    shore: f32,
}

impl Berth {
    fn deck(self) -> f32 {
        self.edge.y
    }
    /// The block at the head of the sheer legs.
    fn block(self) -> Vec3 {
        self.edge + Vec3::new(-0.95, 2.55, self.whip)
    }
    /// Where the basket lies in the boat.
    fn boat(self) -> Vec3 {
        Vec3::new(self.edge.x - 1.75, self.sole, self.edge.z + self.whip)
    }
    /// Where the one in the boat stands to hook it on.
    fn hooker(self) -> Vec3 {
        self.boat() + Vec3::new(-0.5, 0., -0.15)
    }
    fn ladder_foot(self) -> Vec3 {
        Vec3::new(self.edge.x - 0.32, self.sole, self.edge.z)
    }
    fn ladder_head(self) -> Vec3 {
        Vec3::new(self.edge.x - 0.32, self.deck(), self.edge.z)
    }
    /// Where whoever hauls stands, and where the basket is set down.
    fn hauler(self) -> Vec3 {
        self.edge + Vec3::new(1.55, 0., self.whip + 0.3)
    }
    fn set(self) -> Vec3 {
        self.edge + Vec3::new(0.7, 0., self.whip)
    }
    /// The cleat the fall is made fast to.
    fn cleat(self) -> Vec3 {
        self.edge + Vec3::new(0.35, 0., self.whip + 0.95)
    }
    fn scale(self) -> Vec3 {
        Vec3::new(self.mid + SCALE_EAST, self.deck(), self.shore + SCALE_ALONG)
    }
    /// Where the basket's carrier stands to hang it on.
    fn at_scale(self) -> Vec3 {
        self.scale() - Vec3::X * 0.75
    }
    /// Where the `n`th in the queue waits.
    fn queue(self, n: usize) -> Vec3 {
        let toward = if self.edge.z + self.whip >= self.scale().z { 1. } else { -1. };
        self.at_scale() + Vec3::new(-0.9, 0., toward * 1.7 * (n as f32 + 1.))
    }
    fn hook(self) -> Vec3 {
        self.scale() + Vec3::Y * HOOK
    }
    /// The open box the fish go into.
    fn fish_box(self) -> Vec3 {
        self.scale() + Vec3::new(-0.2, 0.32, -1.55)
    }
}

fn pier_frame(feed: &Feed, room: usize) -> Option<(f32, f32, f32)> {
    let pier = feed.fleet.piers.crosswind.filter(|p| p.room == room)?;
    Some((pier.shore.x, pier.shore.z, crate::scene::deck_top()))
}

fn slots(feed: &Feed, room: usize) -> Vec<Vec3> {
    feed.fleet.piers.crosswind_slots(room).collect()
}

fn berth(feed: &Feed, b: &Basket) -> Option<Berth> {
    let (mid, shore, deck) = pier_frame(feed, b.pier)?;
    let slots = slots(feed, b.pier);
    let slot = b.boat.and_then(|s| crate::boat::work_berth(feed, b.pier, s)).or_else(|| slots.get(b.who % slots.len().max(1)).copied())?;
    Some(Berth {
        edge: Vec3::new(mid - crate::boat::crosswind::DECK_HALF, deck, slot.z),
        whip: 1.7,
        sole: crate::water::surface_height(feed.view.minute) + 0.1,
        mid,
        shore,
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Arms {
    Loose,
    /// Bent to the basket in the boat.
    Hooking,
    /// One hand up to steady it as it goes.
    Steady,
    /// Up the ladder: how far.
    Climb(f32),
    /// Hand over hand on the fall: how far through.
    Haul(f32),
    /// A handle in the hand on this side (-1 left, 1 right).
    Handle(f32),
    /// The basket against the chest.
    Hug,
    /// Both hands up with it to the hook: how far.
    Lift(f32),
    /// Chalk on the board.
    Chalk,
    Fist,
    /// Bent over the cleat.
    Belay,
    Tip(f32),
}

#[derive(Clone, Copy, Debug)]
struct Actor {
    who: usize,
    at: Vec3,
    face: Vec3,
    walking: bool,
    arms: Arms,
    /// Feet somewhere the ground is not: the boat, the ladder.
    off_ground: bool,
}

impl Actor {
    fn go(&mut self, to: Vec3, pace: f32, h: f32) -> bool {
        let gap = to - self.at;
        let far = gap.length();
        if far <= 0.04 {
            self.walking = false;
            self.at = to;
            return true;
        }
        self.face = flat(gap).normalize_or(self.face);
        self.at += gap / far * (pace * h).min(far);
        self.walking = true;
        false
    }
    fn turn(&mut self, to: Vec3, h: f32) {
        let want = flat(to - self.at).normalize_or(self.face);
        self.face = self.face.lerp(want, (7. * h).min(1.)).normalize_or(want);
    }
    /// Where a hand held `y` arms above the shoulder line and `z` ahead is.
    fn hand(&self, side: f32, y: f32, z: f32) -> Vec3 {
        let right = Vec3::new(-self.face.z, 0., self.face.x);
        self.at + Vec3::Y * (SHOULDER_UP + y) * ARM + self.face * z * ARM + right * side * 0.3
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    /// Another basket off the same boat goes first.
    Turn,
    Hook,
    /// Nobody on the pier: up the ladder and round to the fall.
    Climb,
    ToFall,
    Haul,
    SwingIn,
    /// Making the fall fast, back to the basket.
    Belay,
    TakeUp,
    Carry,
    Queue,
    Hang,
    Read,
    Tip,
    Back,
    Released,
}

#[derive(Clone, Copy, Debug)]
struct Bird {
    at: Vec3,
    yaw: f32,
    beat: f32,
    peck: f32,
    fish: bool,
    standing: bool,
}

#[derive(Clone)]
struct Run {
    b: Basket,
    seen: f64,
    behind: f32,
    phase: Phase,
    /// Seconds into this phase, and into the whole of it.
    t: f32,
    clock: f32,
    fisher: Actor,
    hand: Option<Actor>,
    /// The fisher's own way up while somebody else hauls: seconds.
    up: f32,
    /// Come upon with the boat already gone from the berth: the fisher is
    /// on the pier and the basket hangs on the whip where it was left.
    ashore: bool,
    /// The basket's base, how far it is tipped, and whether it is shown.
    basket: Vec3,
    tip: f32,
    spin: f32,
    /// Sideways swing on the fall, metres and metres a second.
    swing: [f32; 2],
    /// The fall: the hands on it, the block, the basket's bail.
    rope: Option<[Vec3; 3]>,
    bird: Option<Bird>,
    bird_clock: f32,
    /// What the needle shows and how fast it is moving, kilograms.
    needle: [f32; 2],
    on_hook: bool,
    chalked: bool,
    tipped: bool,
    done: bool,
}

static RUNS: Mutex<Option<HashMap<u32, Run>>> = Mutex::new(None);

fn runs<T>(f: impl FnOnce(&HashMap<u32, Run>) -> Option<T>) -> Option<T> {
    let runs = RUNS.lock().ok()?;
    f(runs.as_ref()?)
}

impl Run {
    fn new(feed: &Feed, b: &Basket) -> Option<Self> {
        let n = feed.view.poses.len();
        if b.who >= n || b.hand.is_some_and(|j| j >= n) {
            return None;
        }
        let berth = berth(feed, b)?;
        let ashore = !b.boat.is_some_and(|boat| crate::boat::lying(feed, b.pier, boat));
        let fisher = Actor {
            who: b.who,
            at: if ashore { berth.ladder_head() + Vec3::X * 0.9 } else { berth.hooker() },
            face: Vec3::X,
            walking: false,
            arms: Arms::Loose,
            off_ground: true,
        };
        let hand = b.hand.map(|j| {
            let (p, heading, _) = crate::island_base(feed, j);
            // Whoever hauls is on the pier near that berth, wherever the
            // island's own walk has them by now.
            let post = berth.hauler();
            let p = flat(p - post).clamp_length_max(7.);
            let p = Vec3::new((post.x + p.x).clamp(berth.mid - 2.2, berth.mid + 2.2), berth.deck(), (post.z + p.z).max(berth.shore + 4.));
            let face = heading.map_or(-Vec3::X, |h| Vec3::new(h.cos() as f32, 0., h.sin() as f32));
            Actor { who: j, at: p, face, walking: false, arms: Arms::Loose, off_ground: true }
        });
        Some(Self {
            b: b.clone(),
            seen: 0.,
            behind: 0.,
            phase: Phase::Turn,
            t: 0.,
            clock: 0.,
            fisher,
            hand,
            up: if ashore { 100. } else { 0. },
            ashore,
            basket: berth.boat(),
            tip: 0.,
            spin: 0.,
            swing: [0., 0.],
            rope: None,
            bird: None,
            bird_clock: 0.,
            needle: [0., 0.],
            on_hook: false,
            chalked: false,
            tipped: false,
            done: false,
        })
    }

    fn next(&mut self, phase: Phase) {
        self.phase = phase;
        self.t = 0.;
    }

    /// The basket on the fall, `u` of the way up, swinging under the block.
    fn hoist(&mut self, berth: Berth, u: f32, h: f32) {
        let block = berth.block();
        let low = berth.boat();
        let top = block.y - 0.75;
        let y = low.y + (top - low.y) * u;
        let long = (block.y - (y + RIM)).max(0.4);
        // Lifted from out in the boat, it swings in under the block and
        // on past it; the wind keeps it going.
        let wind = (self.b.wind.min(50) as f32 / 50.) * 0.5 * (self.clock * 1.3).sin();
        let acc = -9.8 / long * self.swing[0] - 0.9 * self.swing[1] + wind;
        self.swing[1] += acc * h;
        self.swing[0] += self.swing[1] * h;
        self.spin += (0.9 + 0.6 * self.swing[1].abs()) * h;
        let x = block.x + self.swing[0];
        self.basket = Vec3::new(x.min(berth.edge.x - 0.3 + 0.6 * ss(0.92, 1., u)), y, block.z + 0.12 * (self.clock * 2.1).sin() * u);
    }

    fn advance(&mut self, feed: &Feed, queue: Option<usize>, h: f32) {
        let Some(berth) = berth(feed, &self.b) else {
            self.done = true;
            return;
        };
        self.t += h;
        self.clock += h;
        let t = self.t;
        let alone = self.hand.is_none();
        let deck = berth.deck();
        self.rope = None;
        // The gull keeps its own time once it has come.
        if self.bird_clock > 0. {
            self.bird_clock += h;
        }
        match self.phase {
            Phase::Turn => {
                if !self.ashore {
                    self.fisher.at = berth.hooker() + Vec3::Z * -0.7;
                }
                self.fisher.arms = Arms::Loose;
                if t >= f32::from(self.b.turn) * 5.5 {
                    self.next(Phase::Hook);
                }
            }
            Phase::Hook => {
                if !self.ashore {
                    self.fisher.go(berth.hooker(), 1., h);
                    self.fisher.turn(berth.boat(), h);
                    self.fisher.arms = Arms::Hooking;
                }
                self.basket = berth.boat();
                self.swing = [berth.boat().x - berth.block().x, 0.];
                if let Some(hand) = &mut self.hand {
                    if hand.go(berth.hauler(), 2.2, h) {
                        hand.turn(berth.block(), h);
                    }
                }
                let ready = self.hand.is_none_or(|hand| flat(hand.at - berth.hauler()).length() < 0.1);
                if t >= HOOK_ON && (ready || t > 9.) {
                    if let Some(hand) = &mut self.hand {
                        hand.at = berth.hauler();
                    }
                    self.next(match (alone, self.ashore) {
                        (true, true) => Phase::ToFall,
                        (true, false) => Phase::Climb,
                        _ => Phase::Haul,
                    });
                }
            }
            Phase::Climb => {
                self.climb(berth, t, h);
                if t >= CLIMB + 0.9 {
                    self.fisher.off_ground = true;
                    self.next(Phase::ToFall);
                }
            }
            Phase::ToFall => {
                self.fisher.arms = Arms::Loose;
                if self.fisher.go(berth.hauler(), 1.6, h) {
                    self.fisher.face = -Vec3::X;
                    self.next(Phase::Haul);
                }
            }
            Phase::Haul => {
                let u = (t / HAUL).min(1.);
                self.hoist(berth, ss(0., 1., u), h);
                let hauler = if alone { &mut self.fisher } else { self.hand.as_mut().unwrap() };
                hauler.walking = false;
                hauler.turn(berth.block(), h);
                hauler.arms = Arms::Haul(u * 5.);
                let hands = hauler.hand(0., 0.1, 0.5);
                self.rope = Some([hands, berth.block(), self.basket + Vec3::Y * (RIM + 0.22)]);
                if !alone {
                    self.up += h;
                    let up = self.up;
                    if self.ashore {
                        self.fisher.turn(self.basket, h);
                    } else if up < 1.0 {
                        self.fisher.arms = Arms::Steady;
                        self.fisher.turn(self.basket, h);
                    } else {
                        self.climb(berth, up - 1.0, h);
                    }
                }
                if u >= 1. {
                    self.next(Phase::SwingIn);
                }
            }
            Phase::SwingIn => {
                let u = ss(0., 1., t / SWING_IN);
                let from = Vec3::new(berth.block().x + self.swing[0] * (1. - u), berth.block().y - 0.75, berth.block().z);
                let to = berth.set();
                self.basket = from.lerp(to, u) + Vec3::Y * 0.25 * (std::f32::consts::PI * u).sin();
                self.spin += h * (1. - u);
                let hauler = if alone { &mut self.fisher } else { self.hand.as_mut().unwrap() };
                hauler.arms = Arms::Haul(5. - 0.6 * u);
                let hands = hauler.hand(0., -0.2, 0.5);
                self.rope = Some([hands, berth.block(), self.basket + Vec3::Y * (RIM + 0.22)]);
                if !alone && !self.ashore {
                    self.up += h;
                    self.climb(berth, self.up - 1.0, h);
                }
                if t >= SWING_IN {
                    self.basket = to;
                    self.next(if alone { Phase::Belay } else { Phase::TakeUp });
                }
            }
            Phase::Belay => {
                // Back to the basket, bent over the cleat. This is when a
                // gull comes, if one is coming.
                let robbed = self.b.lost > 0;
                let turned = robbed && t > 2.2;
                if !turned {
                    if self.fisher.go(berth.cleat() + Vec3::X * 0.45, 1.3, h) {
                        self.fisher.face = (-Vec3::X + Vec3::Z * 0.5).normalize();
                        self.fisher.arms = Arms::Belay;
                    }
                } else {
                    let bird = self.bird.map_or(berth.set(), |b| b.at);
                    self.fisher.turn(bird, h);
                    self.fisher.arms = Arms::Fist;
                }
                if robbed && self.bird_clock == 0. && t > 0.25 {
                    self.bird_clock = h;
                }
                if t >= if robbed { BELAY + 0.9 } else { 1.7 } {
                    self.next(Phase::TakeUp);
                }
            }
            Phase::TakeUp => {
                let set = berth.set();
                if !alone {
                    self.up += h;
                }
                // Each to their side of it. The fisher may still be on
                // the ladder: the hand waits by the basket.
                let climbed = alone || self.up >= 1.0 + CLIMB + 0.5;
                if !climbed {
                    self.climb(berth, self.up - 1.0, h);
                    self.t = 0.;
                }
                let mut there = climbed;
                if climbed {
                    self.fisher.off_ground = true;
                    let spot = if alone { set + Vec3::X * 0.5 } else { set + Vec3::Z * -0.48 };
                    there &= self.fisher.go(spot.with_y(deck), 1.5, h);
                    if there {
                        self.fisher.turn(set, h);
                        self.fisher.arms = if alone { Arms::Tip(0.6) } else { Arms::Hooking };
                    } else {
                        self.t = 0.;
                    }
                }
                if let Some(hand) = &mut self.hand {
                    if hand.go((set + Vec3::Z * 0.48).with_y(deck), 1.4, h) {
                        hand.turn(set, h);
                        hand.arms = if there { Arms::Hooking } else { Arms::Loose };
                    }
                }
                if there && self.t >= TAKE_UP {
                    self.next(Phase::Carry);
                }
            }
            Phase::Carry | Phase::Queue => {
                let goal = match queue {
                    Some(n) => berth.queue(n),
                    None => berth.at_scale(),
                };
                let arrived = self.bear(goal, h, t);
                if arrived {
                    self.fisher.walking = false;
                    if let Some(hand) = &mut self.hand {
                        hand.walking = false;
                    }
                    if queue.is_none() {
                        self.fisher.face = Vec3::X;
                        self.next(Phase::Hang);
                    } else {
                        self.phase = Phase::Queue;
                        self.fisher.turn(berth.scale(), h);
                    }
                } else if self.phase == Phase::Queue {
                    self.phase = Phase::Carry;
                }
            }
            Phase::Hang => {
                let u = ss(0., 1., t / HANG);
                self.fisher.at = berth.at_scale();
                self.fisher.face = Vec3::X;
                self.fisher.arms = Arms::Lift(u);
                let from = self.fisher.at + Vec3::X * 0.42 + Vec3::Y * 0.5;
                let hung = berth.hook() - Vec3::Y * (RIM + 0.3);
                self.basket = from.lerp(hung, u);
                self.tip = 0.;
                if let Some(hand) = &mut self.hand {
                    // Their part is done: a step back to see what it reads.
                    hand.arms = Arms::Loose;
                    hand.go(berth.at_scale() + Vec3::new(-0.7, 0., 1.0), 1.1, h);
                    hand.turn(berth.scale() + Vec3::Y, h);
                }
                if t >= HANG {
                    self.on_hook = true;
                    self.needle = [0., 0.];
                    self.next(Phase::Read);
                }
            }
            Phase::Read => {
                // The needle is a weight on a spring: over, back and still.
                let want = self.b.kg as f32;
                let acc = 55. * (want - self.needle[0]) - 5.5 * self.needle[1];
                self.needle[1] += acc * h;
                self.needle[0] = (self.needle[0] + self.needle[1] * h).max(0.);
                let bob = 0.05 * (self.needle[0] - want) / want.max(1.);
                self.basket = berth.hook() - Vec3::Y * (RIM + 0.3 + bob.clamp(-0.08, 0.08));
                self.spin += 0.3 * h;
                self.fisher.arms = if t > 1.3 { Arms::Chalk } else { Arms::Loose };
                if t > 1.3 {
                    self.fisher.go(berth.scale() + Vec3::new(-0.7, 0., 1.25), 1.2, h);
                    self.fisher.walking = false;
                    self.fisher.face = (Vec3::X + Vec3::Z * 0.15).normalize();
                }
                if t > 1.9 {
                    self.chalked = true;
                }
                if let Some(hand) = &mut self.hand {
                    hand.turn(berth.scale() + Vec3::Y, h);
                    if self.b.best && t > 1.6 {
                        hand.arms = Arms::Loose;
                    }
                }
                if t >= READ {
                    self.next(Phase::Tip);
                }
            }
            Phase::Tip => {
                let u = t / TIP;
                self.on_hook = false;
                let over = berth.fish_box() + Vec3::new(-0.05, 0.3, 0.42);
                self.fisher.go(berth.fish_box().with_y(deck) + Vec3::new(-0.75, 0., 0.3), 1.6, h);
                self.fisher.face = (Vec3::X - Vec3::Z * 0.4).normalize();
                self.fisher.walking = u < 0.3;
                let off = berth.hook() - Vec3::Y * (RIM + 0.3);
                self.basket = off.lerp(over, ss(0., 0.4, u));
                self.tip = 1.9 * ss(0.4, 0.65, u) * (1. - ss(0.85, 1., u));
                self.fisher.arms = if self.b.best && u > 0.9 { Arms::Fist } else { Arms::Tip(ss(0.4, 0.65, u)) };
                if u > 0.62 {
                    self.tipped = true;
                }
                if t >= TIP + if self.b.best { 1.3 } else { 0.2 } {
                    self.basket = berth.fish_box().with_y(deck) + Vec3::new(0.75, 0., 0.5);
                    self.tip = 0.;
                    self.next(Phase::Back);
                } else if u >= 1. {
                    self.basket = berth.fish_box().with_y(deck) + Vec3::new(0.75, 0., 0.5);
                    self.tip = 0.;
                    self.fisher.arms = Arms::Fist;
                }
            }
            Phase::Back | Phase::Released => {
                self.chalked = true;
                self.tipped = true;
                self.back(feed, h);
            }
        }
        if self.phase >= Phase::Tip && self.hand.is_some() && self.phase != Phase::Released {
            // The one who lent a hand is let go as soon as it is weighed.
            self.back_hand(feed, h);
        }
        self.bird = self.fly(berth);
        self.done = self.phase == Phase::Released;
    }

    /// The fisher up the ladder: `t` seconds since setting off for it.
    fn climb(&mut self, berth: Berth, t: f32, h: f32) {
        let f = &mut self.fisher;
        if t < 0.9 {
            // Along the boat to the ladder's foot.
            f.arms = Arms::Loose;
            let to = berth.ladder_foot();
            let u = ss(0., 0.9, t);
            f.at = berth.hooker().lerp(to, u);
            f.face = flat(to - berth.hooker()).normalize_or(Vec3::X);
            f.walking = u < 0.95;
        } else if t < 0.9 + CLIMB {
            let u = (t - 0.9) / CLIMB;
            f.at = berth.ladder_foot().lerp(berth.ladder_head(), u);
            f.face = Vec3::X;
            f.walking = false;
            f.arms = Arms::Climb(u * 6.);
        } else {
            f.arms = Arms::Loose;
            f.go(berth.ladder_head() + Vec3::X * 0.9, 1.3, h);
        }
    }

    /// Carry the basket toward `goal`; whether it has got there.
    fn bear(&mut self, goal: Vec3, h: f32, t: f32) -> bool {
        let step = (t * 5.4).sin();
        match &mut self.hand {
            Some(hand) => {
                // Side by side with it between them. The middle walks;
                // each keeps their side of it.
                let mid = self.fisher.at.midpoint(hand.at);
                let gap = flat(goal - mid);
                let far = gap.length();
                let arrived = far < 0.06;
                let dir = if arrived { self.fisher.face } else { gap / far };
                let mid = if arrived { mid } else { mid + dir * (1.25 * h).min(far) };
                let right = Vec3::new(-dir.z, 0., dir.x);
                let want = [mid - right * 0.46, mid + right * 0.46];
                for (actor, want, side) in [(&mut self.fisher, want[0], 1.), (&mut *hand, want[1], -1.)] {
                    actor.at = actor.at.lerp(want.with_y(actor.at.y), (9. * h).min(1.));
                    actor.face = actor.face.lerp(dir, (6. * h).min(1.)).normalize_or(dir);
                    actor.walking = !arrived;
                    actor.arms = Arms::Handle(side);
                }
                let low = self.b.kg.min(8) as f32 * 0.006;
                self.basket = mid.with_y(mid.y + (SHOULDER_UP - 0.97) * ARM - RIM - low + 0.012 * step.abs());
                self.spin = (-right.z).atan2(right.x);
                self.tip = 0.05 * step;
                arrived
            }
            None => {
                let arrived = self.fisher.go(goal, 1.2, h);
                self.fisher.arms = Arms::Hug;
                self.basket = self.fisher.at + self.fisher.face * 0.42 + Vec3::Y * (0.58 + 0.012 * step.abs());
                self.spin = (-self.fisher.face.x).atan2(-self.fisher.face.z);
                self.tip = 0.04 * step;
                arrived
            }
        }
    }

    /// A gull down onto the basket's rim, a fish out of it, and away.
    fn fly(&self, berth: Berth) -> Option<Bird> {
        let t = self.bird_clock;
        if t <= 0. || t > 9. {
            return None;
        }
        let rim = berth.set() + Vec3::new(-0.2, RIM + 0.02, 0.05);
        let from = rim + Vec3::new(-7., 5., 5.5);
        let away = rim + Vec3::new(-14., 8., -9.);
        Some(if t < 1.3 {
            let u = ss(0., 1.3, t);
            let at = from.lerp(rim, u) + Vec3::Y * 0.9 * (1. - u) * u * 4. * -0.3;
            Bird { at, yaw: yaw_of(rim - from), beat: 1. - 0.6 * u, peck: 0., fish: false, standing: false }
        } else if t < 2.2 {
            let peck = ((t - 1.3) * 9.).sin().max(0.);
            Bird { at: rim, yaw: yaw_of(Vec3::X), beat: 0., peck, fish: t > 1.9, standing: true }
        } else {
            let u = ((t - 2.2) / 4.).min(1.);
            let at = rim.lerp(away, u * (0.4 + 0.6 * u)) + Vec3::Y * 0.5 * ss(0., 0.2, u);
            Bird { at, yaw: yaw_of(away - rim), beat: 1., peck: 0., fish: true, standing: false }
        })
    }

    fn rate(feed: &Feed) -> f32 {
        match feed.view.speed {
            0 | u32::MAX => 1.,
            speed => speed.min(20) as f32,
        }
    }

    fn back_hand(&mut self, feed: &Feed, h: f32) -> bool {
        let Some(hand) = &mut self.hand else { return true };
        hand.arms = Arms::Loose;
        let home = crate::island_base(feed, hand.who).0;
        let far = flat(home - hand.at).length();
        if far > 60. || far < 0.25 {
            self.hand = None;
            return true;
        }
        hand.go(home.with_y(hand.at.y), if far > 8. { 2.6 } else { 1.4 } * Self::rate(feed), h);
        false
    }

    /// Walked after where the island has them by now.
    fn back(&mut self, feed: &Feed, h: f32) {
        if self.phase == Phase::Released {
            return;
        }
        self.fisher.arms = Arms::Loose;
        let home = crate::island_base(feed, self.fisher.who).0;
        let far = flat(home - self.fisher.at).length();
        let mine = far > 60. || self.fisher.go(home.with_y(self.fisher.at.y), if far > 8. { 2.6 } else { 1.4 } * Self::rate(feed), h);
        let theirs = self.back_hand(feed, h);
        if mine && theirs {
            self.phase = Phase::Released;
        }
    }
}

impl PartialOrd for Phase {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        (*self as u8).partial_cmp(&(*other as u8))
    }
}

fn yaw_of(v: Vec3) -> f32 {
    v.x.atan2(v.z)
}

fn play(feed: &Feed) {
    let speed = feed.view.speed;
    let now = crate::tempo::seconds();
    let clock = feed.view.visual_time();
    let Ok(mut guard) = RUNS.lock() else { return };
    let runs = guard.get_or_insert_with(HashMap::new);
    if speed != u32::MAX && speed > 20 {
        runs.clear();
        return;
    }
    let baskets = &feed.view.baskets;
    runs.retain(|serial, _| baskets.iter().any(|b| b.serial == *serial));
    let mut order: Vec<u32> = vec![];
    for b in baskets.iter() {
        let age = clock - b.at as f64;
        if age < 0. {
            // A scene being shown again from before it happened.
            runs.remove(&b.serial);
            continue;
        }
        if !runs.contains_key(&b.serial) {
            if age > STALE {
                continue;
            }
            let Some(mut run) = Run::new(feed, b) else { continue };
            // Come upon late, it is as far along as it would be.
            run.behind = ((age * SECONDS_A_MINUTE) as f32).min(48.);
            run.seen = now;
            runs.insert(b.serial, run);
        }
        order.push(b.serial);
    }
    order.sort_unstable();
    for serial in order {
        // One basket on the scale at a time: the rest wait in a line.
        let ahead = runs
            .values()
            .filter(|r| r.b.pier == runs[&serial].b.pier && r.b.serial != serial)
            .filter(|r| matches!(r.phase, Phase::Hang | Phase::Read | Phase::Tip) || r.phase == Phase::Queue && r.b.serial < serial)
            .count();
        let queue = (ahead > 0).then(|| ahead - 1);
        let run = runs.get_mut(&serial).unwrap();
        let dt = if run.behind > 0. {
            std::mem::take(&mut run.behind)
        } else if !run.done && speed != u32::MAX && speed != 0 {
            ((now - run.seen) as f32).clamp(0., 0.1)
        } else {
            0.
        };
        run.seen = now;
        let n = (dt * 120.).ceil() as usize;
        for _ in 0..n {
            run.advance(feed, queue, dt / n as f32);
        }
    }
}

/// Play every basket the island has on its way to the scale. Runs before
/// anything asks where anybody is.
pub fn run(feed: Res<Feed>) {
    play(&feed);
}

fn role(i: usize) -> Option<(Run, Actor)> {
    runs(|r| {
        r.values().filter(|r| !r.done).find_map(|r| {
            if r.fisher.who == i {
                Some((r.clone(), r.fisher))
            } else {
                r.hand.filter(|h| h.who == i).map(|h| (r.clone(), h))
            }
        })
    })
}

/// Whether this resident's feet are put exactly where this says: in the
/// boat, on the ladder, on the deck.
pub(crate) fn playing(i: usize) -> bool {
    role(i).is_some_and(|(_, a)| a.off_ground)
}

/// Where someone with a basket on its way is, the way they face (the
/// island's convention) and whether they are walking.
pub fn pose(_feed: &Feed, i: usize) -> Option<(Vec3, Option<f64>, bool)> {
    let (_, a) = role(i)?;
    Some((a.at, Some(f64::from(a.face.z.atan2(a.face.x))), a.walking))
}

/// What the arms are doing with it.
pub fn body(feed: &Feed, i: usize) -> Option<Acted> {
    let (r, a) = role(i)?;
    let person = &feed.data.people[i];
    if person.machine.is_some() || crate::figure::resident_kind(&feed.data, person) == crate::figure::FigureKind::Dragon {
        return None;
    }
    let beat = crate::tempo::beat();
    let hang = |side: f32| Vec3::new(side * 0.36, -0.92, 0.04);
    Some(match a.arms {
        Arms::Loose => return None,
        Arms::Hooking => labour::posed(0.85, 0., Vec3::new(-0.16, -0.7, 0.5), Vec3::new(0.16, -0.7, 0.5)),
        Arms::Steady => labour::posed(-0.12, 0., hang(-1.), Vec3::new(0.2, 0.45, 0.42)),
        Arms::Climb(u) => {
            let s = (u * std::f32::consts::TAU).sin();
            labour::posed(0.1, 0., Vec3::new(-0.2, 0.25 + 0.3 * s, 0.5), Vec3::new(0.2, 0.25 - 0.3 * s, 0.5))
        }
        Arms::Haul(u) => {
            // One hand reaches up the fall as the other brings it down.
            let heave = u.fract();
            let pull = ss(0.1, 0.9, heave);
            let high = Vec3::new(0.1, 0.5 - 1.05 * pull, 0.5 - 0.12 * pull);
            let low = Vec3::new(0.1, -0.55 + 1.05 * pull, 0.38 + 0.12 * pull);
            let (left, right) = if (u as usize).is_multiple_of(2) { (low, high) } else { (high, low) };
            labour::posed(-0.08 + 0.26 * pull, 0., Vec3::new(-left.x, left.y, left.z), right)
        }
        Arms::Handle(side) => {
            let step = (r.t * 5.4).sin();
            let held = Vec3::new(side * 0.42, -0.97, 0.02 + 0.03 * step);
            let free = Vec3::new(-side * 0.62, -0.62 + 0.05 * step, 0.08);
            let (left, right) = if side < 0. { (held, free) } else { (free, held) };
            labour::posed(0., side * 0.12, left, right)
        }
        Arms::Hug => labour::posed(-0.14, 0., Vec3::new(-0.2, -0.62, 0.5), Vec3::new(0.2, -0.62, 0.5)),
        Arms::Lift(u) => {
            let y = -0.6 + 0.75 * u;
            labour::posed(-0.1 * u, 0., Vec3::new(-0.2, y, 0.6), Vec3::new(0.2, y, 0.6))
        }
        Arms::Chalk => {
            let w = (beat * 13.).sin();
            labour::posed(0., 0., hang(-1.), Vec3::new(0.3 + 0.05 * w, 0.22 + 0.04 * (beat * 9.).cos(), 0.62))
        }
        Arms::Fist => {
            let w = (beat * 15.).sin();
            labour::posed(-0.1, 0., hang(-1.), Vec3::new(0.36 + 0.05 * w, 0.62 + 0.09 * w, 0.2))
        }
        Arms::Belay => {
            let w = beat * 5.;
            labour::posed(0.8, 0., Vec3::new(-0.12 + 0.1 * w.cos(), -0.85, 0.42 + 0.1 * w.sin()), Vec3::new(0.12 - 0.1 * w.cos(), -0.8, 0.42 - 0.1 * w.sin()))
        }
        Arms::Tip(u) => labour::posed(0.3 + 0.25 * u, 0., Vec3::new(-0.24, -0.5 - 0.15 * u, 0.55), Vec3::new(0.24, -0.3 + 0.2 * u, 0.6)),
    })
}

/// What is going on, in a line for under the picture.
pub fn caption(feed: &Feed, i: usize) -> Option<String> {
    let (r, _) = role(i)?;
    let first = |who: usize| feed.data.people[who].name.split_whitespace().next().unwrap_or("").to_owned();
    let who = first(r.b.who);
    let hand = r.b.hand.map(first);
    Some(match (r.phase, hand) {
        (Phase::Turn, _) => format!("{who} waits a turn at the whip."),
        (Phase::Hook, Some(h)) => format!("{who} hooks the basket on. {h} has the fall."),
        (Phase::Hook, None) => format!("{who} hooks the basket on, with nobody on the pier."),
        (Phase::Climb | Phase::ToFall, _) => format!("{who} goes up for it alone."),
        (Phase::Haul, Some(h)) => format!("{h} hauls it up hand over hand."),
        (Phase::Haul, None) => format!("{who} hauls it up alone."),
        (Phase::SwingIn, _) => "In over the edge with it.".to_string(),
        (Phase::Belay, _) if r.bird_clock > 2.2 => format!("A gull has the top fish out of {who}'s basket."),
        (Phase::Belay, _) if r.bird_clock > 0. => format!("{who} makes the fall fast. A gull is coming in."),
        (Phase::Belay, _) => format!("{who} makes the fall fast."),
        (Phase::TakeUp | Phase::Carry, Some(h)) => format!("{who} and {h} take a handle each."),
        (Phase::TakeUp | Phase::Carry, None) => format!("{who} carries it to the scale."),
        (Phase::Queue, _) => format!("{who} waits for the scale."),
        (Phase::Hang, _) => "On the hook.".to_string(),
        (Phase::Read, _) if r.chalked && r.b.best => format!("{} kg. Top of the board.", r.b.kg),
        (Phase::Read, _) if r.chalked => format!("{} kg, chalked up.", r.b.kg),
        (Phase::Read, _) => "The needle swings.".to_string(),
        (Phase::Tip, _) => "Into the box for the café.".to_string(),
        _ => return None,
    })
}

/// Whom a story about this basket should stay with while it plays.
pub(crate) fn story_subject(frame: &Frame, serial: u32) -> Option<usize> {
    let b = frame.baskets.iter().find(|b| b.serial == serial)?;
    let live = runs(|r| r.get(&serial).map(|r| r.phase < Phase::Back)).unwrap_or(frame.minute <= b.at + 1);
    live.then_some(b.who)
}

/// A line for a log: where each run has got to.
#[allow(dead_code)]
pub fn report() -> String {
    runs(|r| Some(r.values().map(|r| format!("basket {}: {:?} {:.1}s, {} kg, hand {:?}", r.b.serial, r.phase, r.t, r.b.kg, r.b.hand)).collect::<Vec<_>>().join("; ")))
        .unwrap_or_else(|| "no basket is being played".into())
}

// ---------------------------------------------------------------- picture

#[derive(Component)]
pub struct Whip;
#[derive(Component)]
pub struct Needle;
#[derive(Component)]
pub struct Chalk;
#[derive(Component)]
pub struct BoxFish;
#[derive(Component)]
pub struct Prop {
    serial: u32,
    part: Part,
}
#[derive(Clone, Copy, PartialEq)]
pub enum Part {
    Basket,
    Fall(u8),
    Bird,
    Wing(f32),
    Fish,
}

#[derive(Resource)]
pub struct Art {
    cube: Handle<Mesh>,
    ball: Handle<Mesh>,
    disc: Handle<Mesh>,
    basket: Handle<Scene>,
    timber: Handle<StandardMaterial>,
    dark: Handle<StandardMaterial>,
    rope: Handle<StandardMaterial>,
    iron: Handle<StandardMaterial>,
    dial: Handle<StandardMaterial>,
    red: Handle<StandardMaterial>,
    slate: Handle<StandardMaterial>,
    chalk: Handle<StandardMaterial>,
    gold: Handle<StandardMaterial>,
    silver: Handle<StandardMaterial>,
    white: Handle<StandardMaterial>,
    grey: Handle<StandardMaterial>,
    bill: Handle<StandardMaterial>,
    boxes: [Handle<StandardMaterial>; 3],
    /// The scale, once it stands: its foot on the deck.
    scale: Option<Vec3>,
}

fn rough(c: u32) -> StandardMaterial {
    StandardMaterial { base_color: crate::scene::color(c), perceptual_roughness: 0.92, ..default() }
}

/// A box-section spar from `a` to `b`.
fn spar(a: Vec3, b: Vec3, thick: f32) -> Transform {
    Transform::from_translation(a.midpoint(b))
        .with_rotation(Quat::from_rotation_arc(Vec3::Z, (b - a).normalize_or(Vec3::Z)))
        .with_scale(Vec3::new(thick, thick, a.distance(b).max(0.001)))
}

/// The sheer legs at each berth, and the scale, its board and the box.
pub fn build(mut commands: Commands, feed: Res<Feed>, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>, server: Res<AssetServer>) {
    let mut art = Art {
        cube: meshes.add(Cuboid::new(1., 1., 1.)),
        ball: meshes.add(Sphere::new(0.5)),
        disc: meshes.add(Cylinder::new(0.5, 1.)),
        basket: server.load("models/tango/tools/fish_basket.glb#Scene0"),
        timber: mats.add(rough(0x8b8a82)),
        dark: mats.add(rough(0x4a4038)),
        rope: mats.add(rough(0xa08c66)),
        iron: mats.add(StandardMaterial { base_color: crate::scene::color(0x3b3f42), perceptual_roughness: 0.6, metallic: 0.5, ..default() }),
        dial: mats.add(rough(0xe6dfc8)),
        red: mats.add(rough(0xb5412f)),
        slate: mats.add(rough(0x2c3331)),
        chalk: mats.add(StandardMaterial { base_color: crate::scene::color(0xeeeee4), unlit: true, ..default() }),
        gold: mats.add(StandardMaterial { base_color: crate::scene::color(0xe8c04a), unlit: true, ..default() }),
        silver: mats.add(StandardMaterial { base_color: crate::scene::color(0xb9c4c8), perceptual_roughness: 0.35, metallic: 0.3, ..default() }),
        white: mats.add(rough(0xf2f0ea)),
        grey: mats.add(rough(0x8e969c)),
        bill: mats.add(rough(0xe0a030)),
        boxes: [mats.add(rough(0x6d8590)), mats.add(rough(0x8f5f52)), mats.add(rough(0x74806c))],
        scale: None,
    };
    let Some(pier) = feed.fleet.piers.crosswind else {
        commands.insert_resource(art);
        return;
    };
    let Some((mid, shore, deck)) = pier_frame(&feed, pier.room) else {
        commands.insert_resource(art);
        return;
    };
    let piece = |commands: &mut Commands, mat: &Handle<StandardMaterial>, t: Transform| {
        commands.spawn((Whip, Mesh3d(art.cube.clone()), MeshMaterial3d(mat.clone()), t));
    };
    let mut scale_at = None;
    for slot in slots(&feed, pier.room) {
        let b = Berth { edge: Vec3::new(mid - crate::boat::crosswind::DECK_HALF, deck, slot.z), whip: 1.7, sole: 0., mid, shore };
        scale_at = Some(b.scale());
        let head = b.block();
        // Two legs leaning out over the water, lashed at the head, with
        // a back stay to a ring in the deck.
        for side in [-1., 1.] {
            let foot = b.edge + Vec3::new(0.12, 0., b.whip + side * 0.8);
            piece(&mut commands, &art.timber, spar(foot, head + Vec3::Y * 0.18, 0.11));
            piece(&mut commands, &art.dark, Transform::from_translation(foot + Vec3::Y * 0.04).with_scale(Vec3::new(0.26, 0.08, 0.26)));
        }
        piece(&mut commands, &art.rope, Transform::from_translation(head + Vec3::Y * 0.02).with_scale(Vec3::new(0.2, 0.16, 0.2)));
        piece(&mut commands, &art.iron, Transform::from_translation(head - Vec3::Y * 0.16).with_scale(Vec3::new(0.09, 0.2, 0.16)));
        let ring = b.edge + Vec3::new(2.3, 0.02, b.whip - 0.9);
        piece(&mut commands, &art.rope, spar(head, ring, 0.03));
        piece(&mut commands, &art.iron, Transform::from_translation(ring).with_scale(Vec3::new(0.14, 0.05, 0.14)));
        // The cleat the fall is made fast to, with the fall coiled by it.
        let cleat = b.cleat();
        piece(&mut commands, &art.iron, Transform::from_translation(cleat + Vec3::Y * 0.07).with_scale(Vec3::new(0.08, 0.14, 0.34)));
        commands.spawn((
            Whip,
            Mesh3d(art.disc.clone()),
            MeshMaterial3d(art.rope.clone()),
            Transform::from_translation(cleat + Vec3::new(0.35, 0.035, 0.1)).with_scale(Vec3::new(0.42, 0.07, 0.42)),
        ));
    }
    if let Some(at) = scale_at {
        // A gallows of silvered timber: two posts, a beam, two braces.
        let (n, s) = (at + Vec3::Z * 0.85, at - Vec3::Z * 0.85);
        let top = Vec3::Y * 2.45;
        for foot in [n, s] {
            piece(&mut commands, &art.timber, spar(foot, foot + top, 0.14));
            piece(&mut commands, &art.dark, Transform::from_translation(foot + Vec3::Y * 0.05).with_scale(Vec3::new(0.34, 0.1, 0.34)));
        }
        piece(&mut commands, &art.timber, spar(n + top + Vec3::Z * 0.25, s + top - Vec3::Z * 0.25, 0.14));
        piece(&mut commands, &art.timber, spar(n + Vec3::Y * 1.85, n + top - Vec3::Z * 0.5, 0.08));
        piece(&mut commands, &art.timber, spar(s + Vec3::Y * 1.85, s + top + Vec3::Z * 0.5, 0.08));
        // The dial hangs from the beam on a shackle, face to the deck.
        let face = at + Vec3::Y * 1.95;
        piece(&mut commands, &art.iron, spar(at + top, face + Vec3::Y * 0.2, 0.035));
        commands.spawn((
            Whip,
            Mesh3d(art.disc.clone()),
            MeshMaterial3d(art.iron.clone()),
            Transform::from_translation(face).with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)).with_scale(Vec3::new(0.56, 0.12, 0.56)),
        ));
        commands.spawn((
            Whip,
            Mesh3d(art.disc.clone()),
            MeshMaterial3d(art.dial.clone()),
            Transform::from_translation(face - Vec3::X * 0.055).with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)).with_scale(Vec3::new(0.5, 0.03, 0.5)),
        ));
        // Ticks at each two kilograms, round three quarters of the face.
        for k in 0..=5 {
            let a = needle_angle(k as f32 * 2.);
            let out = Vec3::new(0., a.cos(), a.sin());
            piece(
                &mut commands,
                &art.dark,
                Transform::from_translation(face - Vec3::X * 0.075 + out * 0.2).with_rotation(Quat::from_rotation_x(a)).with_scale(Vec3::new(0.01, 0.07, 0.018)),
            );
        }
        commands.spawn((
            Needle,
            Mesh3d(art.cube.clone()),
            MeshMaterial3d(art.red.clone()),
            Transform::from_translation(face - Vec3::X * 0.09).with_scale(Vec3::new(0.012, 0.2, 0.022)),
        ));
        // The hook under it.
        piece(&mut commands, &art.iron, spar(face - Vec3::Y * 0.28, at + Vec3::Y * (HOOK + 0.05), 0.03));
        piece(&mut commands, &art.iron, Transform::from_translation(at + Vec3::Y * HOOK).with_scale(Vec3::new(0.05, 0.1, 0.12)));
        // The board, on the seaward post, face to the deck.
        let board = board_at(at);
        piece(&mut commands, &art.timber, Transform::from_translation(board + Vec3::X * 0.03).with_scale(Vec3::new(0.05, 1.06, 1.26)));
        piece(&mut commands, &art.slate, Transform::from_translation(board).with_scale(Vec3::new(0.03, 0.96, 1.16)));
        piece(&mut commands, &art.timber, Transform::from_translation(board + Vec3::new(-0.05, -0.5, 0.)).with_scale(Vec3::new(0.1, 0.03, 1.2)));
        // The open box on its barrow, the full ones behind and the empties.
        let fish = Berth { edge: Vec3::new(mid - crate::boat::crosswind::DECK_HALF, deck, 0.), whip: 0., sole: 0., mid, shore }.fish_box();
        let floor = fish.with_y(deck);
        piece(&mut commands, &art.timber, Transform::from_translation(floor + Vec3::Y * 0.14).with_scale(Vec3::new(0.8, 0.05, 1.3)));
        for x in [-0.3, 0.3] {
            piece(&mut commands, &art.timber, spar(floor + Vec3::new(x, 0.14, -0.65), floor + Vec3::new(x, 0.34, -1.25), 0.05));
            commands.spawn((
                Whip,
                Mesh3d(art.disc.clone()),
                MeshMaterial3d(art.dark.clone()),
                Transform::from_translation(floor + Vec3::new(x * 1.45, 0.11, 0.3)).with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)).with_scale(Vec3::new(0.22, 0.05, 0.22)),
            ));
        }
        open_box(&mut commands, &art, floor + Vec3::Y * 0.165, 0);
        commands.spawn((
            BoxFish,
            Mesh3d(art.cube.clone()),
            MeshMaterial3d(art.silver.clone()),
            Transform::from_translation(floor + Vec3::Y * 0.2).with_scale(Vec3::new(0.58, 0.02, 0.84)),
            Visibility::Hidden,
        ));
        // Empties, stacked a little out of true.
        for k in 0..4 {
            let at = floor + Vec3::new(0.75 + 0.03 * (k % 2) as f32, 0.16 * k as f32, -0.6);
            commands.spawn((
                Whip,
                Mesh3d(art.cube.clone()),
                MeshMaterial3d(art.boxes[(k + 1) % 3].clone()),
                Transform::from_translation(at + Vec3::Y * 0.08).with_rotation(Quat::from_rotation_y(0.08 * k as f32 - 0.1)).with_scale(Vec3::new(0.62, 0.15, 0.9)),
            ));
        }
    }
    art.scale = scale_at;
    commands.insert_resource(art);
}

fn board_at(scale: Vec3) -> Vec3 {
    scale + Vec3::new(-0.1, 1.5, 0.85 + 0.72)
}

/// An open fish box with its floor at `at`.
fn open_box(commands: &mut Commands, art: &Art, at: Vec3, colour: usize) {
    let mat = &art.boxes[colour % 3];
    for (offset, size) in [
        (Vec3::new(0., 0.01, 0.), Vec3::new(0.64, 0.02, 0.9)),
        (Vec3::new(-0.31, 0.11, 0.), Vec3::new(0.025, 0.22, 0.9)),
        (Vec3::new(0.31, 0.11, 0.), Vec3::new(0.025, 0.22, 0.9)),
        (Vec3::new(0., 0.11, -0.44), Vec3::new(0.64, 0.22, 0.025)),
        (Vec3::new(0., 0.11, 0.44), Vec3::new(0.64, 0.22, 0.025)),
    ] {
        commands.spawn((Whip, Mesh3d(art.cube.clone()), MeshMaterial3d(mat.clone()), Transform::from_translation(at + offset).with_scale(size)));
    }
}

/// Where the needle points for this many kilograms: round from lower
/// left, over the top, to lower right as seen from the deck.
fn needle_angle(kg: f32) -> f32 {
    let u = (kg / DIAL).clamp(0., 1.08);
    (-0.75 + 1.5 * u) * std::f32::consts::PI
}

/// The board as the pier has it now: each of today's baskets already
/// chalked up, oldest first, with whether it was top of the day.
fn board(feed: &Feed, room: usize) -> Vec<(u32, u32, bool)> {
    let today = feed.view.minute / 1440;
    let waiting = |serial: u32| runs(|r| r.get(&serial).map(|r| !r.chalked)).unwrap_or(false);
    let mut rows: Vec<(u32, u32, bool)> = feed
        .view
        .baskets
        .iter()
        .filter(|b| b.pier == room && b.at / 1440 == today && b.at <= feed.view.minute && !waiting(b.serial))
        .map(|b| (b.serial, b.kg, false))
        .collect();
    if let Some(top) = rows.iter().map(|r| r.1).max() {
        // The first to reach the day's best keeps the mark.
        if let Some(row) = rows.iter_mut().find(|r| r.1 == top) {
            row.2 = true;
        }
    }
    rows
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn draw(
    mut commands: Commands,
    feed: Res<Feed>,
    art: Option<Res<Art>>,
    mut shown: Local<Vec<(u32, u32, bool)>>,
    mut still: Local<f32>,
    chalks: Query<Entity, With<Chalk>>,
    mut needles: Query<&mut Transform, (With<Needle>, Without<Prop>, Without<BoxFish>)>,
    mut fish: Query<(&mut Transform, &mut Visibility), (With<BoxFish>, Without<Prop>, Without<Needle>)>,
    mut props: Query<(Entity, &Prop, &mut Transform, &mut Visibility), (Without<Needle>, Without<BoxFish>)>,
) {
    let Some(art) = art else { return };
    let Some(scale) = art.scale else { return };
    let Some(pier) = feed.fleet.piers.crosswind else { return };

    // The board: one row a basket, a stroke a kilogram, a gate at five.
    let mut rows = board(&feed, pier.room);
    if rows.len() > 9 {
        rows.drain(..rows.len() - 9);
    }
    if *shown != rows {
        for e in &chalks {
            commands.entity(e).despawn();
        }
        let origin = board_at(scale) + Vec3::new(-0.022, 0.4, -0.5);
        for (row, &(_, kg, top)) in rows.iter().enumerate() {
            let y = origin.y - row as f32 * 0.1;
            let mat = if top { &art.gold } else { &art.chalk };
            // Whose row: a short dash to start it.
            commands.spawn((Chalk, Mesh3d(art.cube.clone()), MeshMaterial3d(mat.clone()), Transform::from_translation(Vec3::new(origin.x, y, origin.z)).with_scale(Vec3::new(0.006, 0.012, 0.07))));
            for k in 0..kg.min(18) {
                let z = origin.z + 0.14 + k as f32 * 0.045 + (k / 5) as f32 * 0.03;
                let gate = k % 5 == 4;
                let t = if gate {
                    Transform::from_translation(Vec3::new(origin.x - 0.002, y, z - 0.09)).with_rotation(Quat::from_rotation_x(1.05)).with_scale(Vec3::new(0.006, 0.2, 0.012))
                } else {
                    Transform::from_translation(Vec3::new(origin.x, y, z)).with_rotation(Quat::from_rotation_x(0.12 * ((k + row as u32) % 3) as f32 - 0.1)).with_scale(Vec3::new(0.006, 0.07, 0.012))
                };
                commands.spawn((Chalk, Mesh3d(art.cube.clone()), MeshMaterial3d(mat.clone()), t));
            }
        }
        *shown = rows.clone();
    }

    // The box fills with what has been tipped into it today.
    let today = feed.view.minute / 1440;
    let tipped: u32 = feed
        .view
        .baskets
        .iter()
        .filter(|b| b.pier == pier.room && b.at / 1440 == today && b.at <= feed.view.minute)
        .filter(|b| runs(|r| r.get(&b.serial).map(|r| r.tipped)).unwrap_or(true))
        .map(|b| b.kg)
        .sum();
    for (mut tr, mut vis) in &mut fish {
        let deep = (tipped as f32 / 45.).min(1.) * 0.17;
        *vis = if tipped > 0 { Visibility::Inherited } else { Visibility::Hidden };
        tr.scale.y = 0.02 + deep;
        tr.translation.y = scale.y + 0.185 + (0.02 + deep) / 2.;
    }

    // The needle: whatever is on the hook.
    let reading = runs(|r| r.values().find(|r| r.on_hook).map(|r| r.needle[0]));
    *still = match reading {
        Some(kg) => kg,
        None => *still * 0.8,
    };
    for mut tr in &mut needles {
        let a = needle_angle(*still);
        let face = scale + Vec3::Y * 1.95 - Vec3::X * 0.09;
        tr.rotation = Quat::from_rotation_x(a);
        tr.translation = face + Vec3::new(0., a.cos(), a.sin()) * 0.08;
    }

    // Baskets, falls and gulls for each run under way.
    #[derive(Clone)]
    struct Look {
        basket: Option<Transform>,
        rope: Option<[Vec3; 3]>,
        bird: Option<Bird>,
    }
    let looks: HashMap<u32, Look> = runs(|r| {
        Some(
            r.values()
                .filter(|r| r.phase != Phase::Released)
                .map(|r| {
                    let basket = Transform::from_translation(r.basket).with_rotation(Quat::from_rotation_y(r.spin) * Quat::from_rotation_z(r.tip)).with_scale(Vec3::splat(1.15));
                    (r.b.serial, Look { basket: Some(basket), rope: r.rope, bird: r.bird })
                })
                .collect(),
        )
    })
    .unwrap_or_default();
    let mut have: Vec<u32> = vec![];
    for (entity, prop, mut tr, mut vis) in &mut props {
        let Some(look) = looks.get(&prop.serial) else {
            if matches!(prop.part, Part::Basket | Part::Fall(_) | Part::Bird) {
                commands.entity(entity).despawn();
            }
            continue;
        };
        if prop.part == Part::Basket {
            have.push(prop.serial);
        }
        let show = |vis: &mut Visibility, on: bool| *vis = if on { Visibility::Inherited } else { Visibility::Hidden };
        match prop.part {
            Part::Basket => {
                if let Some(t) = look.basket {
                    *tr = t;
                }
                show(&mut vis, look.basket.is_some());
            }
            Part::Fall(k) => {
                if let Some(rope) = look.rope {
                    *tr = spar(rope[k as usize], rope[k as usize + 1], 0.028);
                }
                show(&mut vis, look.rope.is_some());
            }
            Part::Bird => {
                if let Some(b) = look.bird {
                    *tr = Transform::from_translation(b.at + Vec3::Y * if b.standing { 0.1 } else { 0. })
                        .with_rotation(Quat::from_rotation_y(b.yaw) * Quat::from_rotation_x(0.9 * b.peck));
                }
                show(&mut vis, look.bird.is_some());
            }
            Part::Wing(side) => {
                if let Some(b) = look.bird {
                    let flap = if b.beat > 0. { (crate::tempo::beat() * 17.).sin() * 0.85 * b.beat + 0.1 } else { -1.35 };
                    tr.rotation = Quat::from_rotation_z(side * flap);
                    tr.translation = Vec3::new(side * if b.beat > 0. { 0.2 } else { 0.07 }, 0.03, 0.);
                }
            }
            Part::Fish => show(&mut vis, look.bird.is_some_and(|b| b.fish)),
        }
    }
    for (&serial, look) in &looks {
        if have.contains(&serial) {
            continue;
        }
        commands.spawn((Prop { serial, part: Part::Basket }, SceneRoot(art.basket.clone()), look.basket.unwrap_or_default(), Visibility::Hidden));
        for k in 0..2 {
            commands.spawn((Prop { serial, part: Part::Fall(k) }, Mesh3d(art.cube.clone()), MeshMaterial3d(art.rope.clone()), Transform::default(), Visibility::Hidden));
        }
        commands
            .spawn((Prop { serial, part: Part::Bird }, Transform::default(), Visibility::Hidden))
            .with_children(|c| {
                // The body is the parent's own ball, pulled long below.
                c.spawn((Mesh3d(art.ball.clone()), MeshMaterial3d(art.white.clone()), Transform::from_translation(Vec3::new(0., -0.01, -0.06)).with_scale(Vec3::new(0.2, 0.17, 0.44))));
                c.spawn((Mesh3d(art.ball.clone()), MeshMaterial3d(art.white.clone()), Transform::from_translation(Vec3::new(0., 0.08, 0.17)).with_scale(Vec3::splat(0.13))));
                c.spawn((Mesh3d(art.cube.clone()), MeshMaterial3d(art.bill.clone()), Transform::from_translation(Vec3::new(0., 0.07, 0.27)).with_scale(Vec3::new(0.03, 0.03, 0.1))));
                c.spawn((Mesh3d(art.cube.clone()), MeshMaterial3d(art.grey.clone()), Transform::from_translation(Vec3::new(0., 0.0, -0.3)).with_scale(Vec3::new(0.12, 0.02, 0.16))));
                for side in [-1., 1.] {
                    c.spawn((Prop { serial, part: Part::Wing(side) }, Transform::default(), Visibility::Inherited)).with_children(|w| {
                        w.spawn((Mesh3d(art.cube.clone()), MeshMaterial3d(art.grey.clone()), Transform::from_translation(Vec3::new(side * 0.26, 0., -0.03)).with_scale(Vec3::new(0.52, 0.02, 0.2))));
                    });
                }
                c.spawn((
                    Prop { serial, part: Part::Fish },
                    Mesh3d(art.ball.clone()),
                    MeshMaterial3d(art.silver.clone()),
                    Transform::from_translation(Vec3::new(0., 0.03, 0.32)).with_scale(Vec3::new(0.3, 0.07, 0.05)),
                    Visibility::Hidden,
                ));
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_needle_goes_round_with_the_weight() {
        assert!(needle_angle(0.) < needle_angle(3.) && needle_angle(3.) < needle_angle(8.));
        // An empty hook points down to the left; ten kilograms down to the right.
        assert!((needle_angle(0.) + 0.75 * std::f32::consts::PI).abs() < 1e-5);
        assert!((needle_angle(DIAL) - 0.75 * std::f32::consts::PI).abs() < 1e-5);
    }

    fn berth() -> Berth {
        Berth { edge: Vec3::new(-2.9, 0.14, 60.), whip: 1.7, sole: -1.4, mid: 0., shore: 0. }
    }

    /// Lifted from out in the boat, the basket swings in under the block,
    /// never through the pier, and is at the block's height at the top.
    #[test]
    fn a_basket_comes_up_swinging_and_clear_of_the_pier() {
        let b = berth();
        let basket = Basket {
            serial: 0,
            event: 0,
            who: 0,
            hand: None,
            pier: 0,
            boat: None,
            resource: 0,
            at: 0,
            until: 0,
            kg: 4,
            lost: 0,
            turn: 0,
            first: false,
            best: false,
            beat: None,
            cold: None,
            wind: 20,
            tale: String::new(),
        };
        let actor = Actor { who: 0, at: b.hooker(), face: Vec3::X, walking: false, arms: Arms::Loose, off_ground: true };
        let mut run = Run {
            b: basket,
            seen: 0.,
            behind: 0.,
            phase: Phase::Haul,
            t: 0.,
            clock: 0.,
            fisher: actor,
            hand: None,
            up: 0.,
            ashore: false,
            basket: b.boat(),
            tip: 0.,
            spin: 0.,
            swing: [b.boat().x - b.block().x, 0.],
            rope: None,
            bird: None,
            bird_clock: 0.,
            needle: [0., 0.],
            on_hook: false,
            chalked: false,
            tipped: false,
            done: false,
        };
        let (mut least, mut most) = (f32::MAX, f32::MIN);
        for k in 0..=360 {
            let u = k as f32 / 360.;
            run.clock += 0.01;
            run.hoist(b, u, 0.01);
            least = least.min(run.basket.x);
            most = most.max(run.basket.x);
            if run.basket.y < b.deck() {
                assert!(run.basket.x <= b.edge.x - 0.3 + 1e-4, "through the pier at {u}: {:?}", run.basket);
            }
        }
        assert!(most - least > 0.4, "it never swung: {least} to {most}");
        assert!(run.basket.y > b.deck() + 1.2);
    }

    /// The scale stands on the deck clear of every berth's sheer legs.
    #[test]
    fn the_scale_stands_inboard_of_the_whips() {
        let b = berth();
        assert!(b.scale().x > b.set().x + 2.);
        assert!(b.at_scale().x < b.scale().x);
        assert!((b.queue(0) - b.queue(1)).length() > 1.5);
    }
}
