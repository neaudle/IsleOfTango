// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the rover has managed in the try-out yard (`world/trials.rs`), for
//! the slate at its gate. A thing has been done once the rover has gone in
//! at one end of it and come out at the other without leaving it; a hill,
//! once it is stood on top. How it is done, and with what bolted on, is
//! nobody's business but the driver's.

use crate::game::events::TriesEvent::Cleared;
use crate::game::{Event, Game};
use crate::inspect::{Card, Subject};
use crate::world::World;
use crate::world::trials::{BEAM, HILL, LOGS, Shape, Trial};
use glam::{Vec2, Vec3, Vec3Swizzles};

/// Everything there has ever been to try, by its tag. The ledger counts
/// along this: add to the end of it and take nothing out.
pub const TAGS: [&str; 8] = ["logs", "humps", "lean", "beams", "goat", "table", "saddle", "back"];
/// What the depot's own cooler was ticked off for, long before this one came.
pub const AUKLET: [&str; 7] = ["logs", "humps", "lean", "beams", "goat", "table", "saddle"];
/// How far off the line it can stray and still be on it, m.
const STRAY: f32 = 0.3;
/// Nobody drives this far between two looks: it was picked up and put down, m.
const JUMP: f32 = 0.5;
/// How near somebody has to be to put a hand up for it, m.
const WATCHING: f32 = 30.0;

/// A go at something, not over yet.
#[derive(Clone, Copy, Debug)]
struct Go {
    trial: usize,
    /// Started from the far end.
    back: bool,
}

#[derive(Clone, Default, Debug)]
pub struct Tries {
    /// For each trial of this world: when it was first done, and how many
    /// goes have been had at it.
    pub book: Vec<(Option<f64>, u32)>,
    /// What each of them is called in a save.
    pub(crate) tags: Vec<&'static str>,
    going: Option<Go>,
    was: Vec2,
}

impl Tries {
    pub fn new(world: &World) -> Tries {
        let tags: Vec<_> = world.trials.all.iter().map(|t| t.tag).collect();
        Tries { book: vec![(None, 0); tags.len()], tags, ..Tries::default() }
    }

    pub fn done(&self, trial: usize) -> bool {
        self.book.get(trial).is_some_and(|(first, _)| first.is_some())
    }

    /// Where a go is counted from and to, along the thing itself.
    fn ends(t: &Trial) -> (f32, f32) {
        // Up a hill it is over when all four wheels are on the flat.
        (0.0, if t.climb() { t.long + 0.35 } else { t.long })
    }

    /// Follow the rover's middle. Which trial it has just finished, if any.
    fn follow(&mut self, world: &World, at: Vec2, fit: bool) -> Option<usize> {
        let was = std::mem::replace(&mut self.was, at);
        if !fit || was.distance(at) > JUMP || !world.trials.near(at) {
            self.going = None;
            return None;
        }
        let all = &world.trials.all;
        if let Some(go) = self.going {
            let t = &all[go.trial];
            let p = t.local(at);
            let (from, to) = Self::ends(t);
            let along = if go.back { to - p.y } else { p.y };
            if p.x.abs() > t.half + STRAY || along < from - STRAY {
                self.going = None;
            } else if along >= to - from {
                self.going = None;
                return Some(go.trial);
            }
            return None;
        }
        // Rolling in over one end of something, and pointed along it.
        for (k, t) in all.iter().enumerate() {
            let (p, before) = (t.local(at), t.local(was));
            let (from, to) = Self::ends(t);
            if p.x.abs() > t.half {
                continue;
            }
            let out = before.y < from && p.y >= from;
            let back = !t.climb() && before.y > to && p.y <= to;
            if out || back {
                self.going = Some(Go { trial: k, back });
                self.book[k].1 += 1;
                break;
            }
        }
        None
    }
}

impl Game {
    pub(crate) fn step_tries(&mut self) {
        let fit = !self.rover.tipped() && !self.rover.flooded;
        let Some(k) = self.tries.follow(&self.world, self.rover.pos.xz(), fit) else { return };
        if self.tries.done(k) {
            return;
        }
        self.tries.book[k].0 = Some(self.clock);
        self.events.push(Event::Tries(Cleared(k)));
        // Whoever was watching puts a hand up for it, unless they have
        // something against this machine.
        let at = self.rover.pos;
        for (p, sore) in self.people.iter_mut().zip(&self.sore) {
            if sore.is_none() && p.outdoors() && p.pos.distance(at) < WATCHING {
                p.wave = 2.2;
                p.gaze = Some(at + Vec3::Y * 0.15);
            }
        }
    }
}

/// What a trial is called when somebody talks about it.
pub fn called(tag: &str) -> &'static str {
    match tag {
        "logs" => "the logs",
        "humps" => "the twist",
        "lean" => "the lean",
        "beams" => "the beams",
        "goat" => "the Goat Track bank",
        "table" => "the Table Track bank",
        "saddle" => "the Saddle Road bank",
        "back" => "the back of the hill",
        _ => "something in the try-out yard",
    }
}

/// How a deed's number reads.
pub fn numbered(n: u32) -> &'static str {
    called(TAGS.get(n as usize).copied().unwrap_or_default())
}

/// The number a deed knows a trial by.
pub fn number(t: &Trial) -> Option<u32> {
    TAGS.iter().position(|tag| *tag == t.tag).map(|n| n as u32)
}

fn degrees(grade: f32) -> f32 {
    grade.atan().to_degrees()
}

/// The post at the foot of one of them.
pub(crate) fn post(game: &Game, k: usize, card: &mut Card) {
    let Some(t) = game.world.trials.all.get(k) else { return };
    let spec = &game.rover.spec;
    let belly = spec.ride_height() - spec.body_half.y + spec.body_offset.y;
    card.title = crate::inspect::cap(called(t.tag));
    match t.shape {
        Shape::Logs => {
            card.kind = format!("Six logs, the first {:.0} cm proud and the last {:.1}", LOGS[0] * 100.0, LOGS[LOGS.len() - 1] * 100.0);
            card.about.push(format!("Your belly rides {:.0} cm off the ground.", belly * 100.0));
        }
        Shape::Humps => {
            card.kind = "Humps left and right by turns, a wheelbase apart".into();
            card.about.push("Slowly, and each spring takes its turn. Fast, and they take turns with you.".into());
        }
        Shape::Beams => {
            card.kind = format!("Two beams {:.0} cm up, laid by eye", BEAM * 100.0);
            card.about.push("Nothing in the middle. They wander a little to one side on the way over.".into());
        }
        Shape::Lean => {
            card.kind = "A bank that leans harder the further along you get".into();
            card.about.push("A tall load, or a tall rover, leans further than a low one.".into());
        }
        Shape::Climb(grade) => match t.road {
            Some(road) => {
                card.kind = format!("{:.0} degrees, {} all the way", degrees(grade), if t.surface == crate::world::Surface::Gravel { "gravel" } else { "dirt" });
                card.about.push(format!("As steep as the {road} is at its worst, and made of the same stuff. A run at it will do here. The road goes on for longer than a run does."));
            }
            None => {
                card.kind = format!("{:.0} degrees of dirt. No road on either island is as steep", degrees(grade));
                card.about.push(format!("{:.1} metres up. Tyres alone will not hold on it. The post on top is there to be hooked.", HILL));
            }
        },
    }
    let (first, goes) = game.tries.book.get(k).copied().unwrap_or_default();
    card.now.push(match (first, goes) {
        (Some(t), _) => format!("You did it, {}.", crate::inspect::stamp(t)),
        (None, 0) => "You have not tried it.".into(),
        (None, 1) => "One go at it so far.".into(),
        (None, n) => format!("{n} goes at it so far."),
    });
}

/// The slate by the way in.
pub(crate) fn slate(game: &Game, card: &mut Card) {
    let all = &game.world.trials.all;
    card.title = "The try-out slate".into();
    card.kind = "What has been over what in the yard behind the depot".into();
    let done = (0..all.len()).filter(|&k| game.tries.done(k)).count();
    card.now.push(match done {
        0 => "Nothing chalked up for you yet.".into(),
        n if n == all.len() => "Every line of it chalked up for you.".into(),
        n => format!("{n} of {} chalked up for you.", all.len()),
    });
    let left: Vec<&str> = (0..all.len()).filter(|&k| !game.tries.done(k)).map(|k| called(all[k].tag)).collect();
    if !left.is_empty() && done > 0 {
        card.now.push(format!("Still to do: {}.", left.join(", ")));
    }
    card.about.push(format!("Blue chalk is {}'s, from years back. Yours is orange. Nobody ever put a tick against the back of the hill.", crate::bot::NAME));
}

/// The nearest post to look at, for a test or a tool.
pub fn post_of(world: &World, tag: &str) -> Option<Subject> {
    let k = world.trials.all.iter().position(|t| t.tag == tag)?;
    world.obstacles.iter().position(|o| o.look == crate::world::Look::TrialPost && o.tint as usize == k).map(Subject::Fixture)
}
