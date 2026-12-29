// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The small hours. Some nights somebody bakes, and there is a pie on the
//! kitchen counter from half past five. On those nights somebody else comes
//! down the stair in the dark for some of it. They get away with it, or
//! whoever baked it comes down too. Other nights somebody only cannot sleep.
//!
//! Who, where and when comes out of the household and the date
//! ([`raids`]), so a pie seen in a window of an evening always means a raid.
//! A rover whose lens finds them at it is the only witness. By daylight
//! whoever baked it asks the rover who it was; it can nod, or swing its
//! wheels for no; and whoever it was hears about that.

use super::rooms::{NIGHT, Place};
use super::*;
use crate::game::DAY;
use crate::game::events::PantryEvent;
use crate::roster::Remap;

/// Slices in a whole pie.
pub const WHOLE: u8 = 8;
/// When a pie is out on the counter, and when what is left of it is put
/// away the day after, island minutes from the midnight between.
const BAKED: f32 = -6.5 * 60.0;
const CLEARED: f32 = 11.0 * 60.0;
/// How long being caught stops somebody dead, s, and how much of that goes
/// by before a paw comes up to their muzzle.
const FRIGHT: f32 = 4.4;
const STARE: f32 = 1.5;
/// How near a lens at the window has to be for somebody to feel it, m.
const FELT: f32 = 10.0;
/// How much of a rover there is above the middle of it, with its lamps and mast, m.
const TOP: f32 = 0.9;
/// Seconds one line of what they say to the rover is up.
pub const LINE: f32 = 3.4;
/// They stand there for an answer this long, s.
const PATIENCE: f32 = 26.0;
/// They give up on getting to the rover after this long, s.
const TRYING: f32 = 20.0;
/// Near enough to the rover to have a word, m: it has to have room to nod.
const ELBOW: f32 = 2.7;
/// A secret nobody has asked after for this long is safe, island seconds.
const SAFE: f64 = 2.0 * DAY;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// Down for some of the pie, and away with it.
    Alone,
    /// Whoever baked it comes down in the middle.
    Shared,
    /// Nothing to do with pie. One of them cannot sleep.
    Sleepless,
}

/// One household's night.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Raid {
    pub house: usize,
    pub kind: Kind,
    pub thief: usize,
    /// Whose pie it is, or who comes down to keep them company.
    pub baker: Option<usize>,
    /// Island minutes after midnight.
    pub start: f32,
}

impl Raid {
    /// How long it takes, from bed and back to it, island minutes.
    fn lasts(&self) -> f32 {
        match self.kind {
            Kind::Alone => 28.0,
            Kind::Shared => 42.0,
            Kind::Sleepless => 48.0,
        }
    }

    /// Where the `me`th person is in it at `at` minutes after midnight, if
    /// they are up.
    fn plan(&self, me: usize, at: f32) -> Option<(Place, Act)> {
        let t = at - self.start;
        if !(0.0..self.lasts()).contains(&t) {
            return None;
        }
        let first = me == self.thief;
        match self.kind {
            Kind::Alone => first.then_some((Place::Counter, Act::Nibble)),
            // Caught, and then there is nothing for it but to share.
            Kind::Shared if t < 16.5 && first => Some((Place::Counter, Act::Nibble)),
            Kind::Shared if t < 16.5 => (self.baker == Some(me) && t > 9.0).then_some((Place::Threshold, Act::Stand)),
            Kind::Shared => Some((Place::Table(if first { 0 } else { 1 }), Act::Eat)),
            Kind::Sleepless if first => Some(if t < 12.0 { (Place::Window, Act::Stand) } else { (Place::Settee(0), Act::Sit) }),
            Kind::Sleepless => (self.baker == Some(me) && t > 17.0).then_some((Place::Settee(1), Act::Sit)),
        }
    }
}

/// Which night this is, counting from noon to noon, and the island minutes
/// since the midnight in the middle of it.
fn night(clock: f64) -> (u32, f32) {
    let day = ((clock - 0.5 * DAY) / DAY).floor();
    (day.max(0.0) as u32, ((clock - (day + 1.0) * DAY) / 60.0) as f32)
}

/// What each house is in for on the night round `clock`.
pub fn raids(people: &[Resident], clock: f64) -> Vec<Raid> {
    let (date, _) = night(clock);
    let mut homes: std::collections::BTreeMap<usize, Vec<usize>> = Default::default();
    for (i, p) in people.iter().enumerate() {
        if let Some(house) = p.house {
            homes.entry(house).or_default().push(i);
        }
    }
    // The pub is used to people being up.
    homes.retain(|_, who| !who.iter().any(|&i| people[i].keeps_bar));
    homes.into_iter().filter_map(|(house, who)| raid(people, house, &who, date)).collect()
}

fn raid(people: &[Resident], house: usize, who: &[usize], date: u32) -> Option<Raid> {
    let draw = |salt: u32| rooms::hash(house, date, salt);
    let start = 5.0 + 235.0 * draw(701);
    let baker = who.iter().copied().find(|&i| !people[i].young);
    let others: Vec<usize> = who.iter().copied().filter(|&i| Some(i) != baker).collect();
    let thief = others.get((draw(702) * others.len() as f32) as usize).copied().filter(|_| baker.is_some());
    let kind = match (thief, draw(703)) {
        (Some(_), d) if d < 0.26 => Kind::Alone,
        (Some(_), d) if d < 0.45 => Kind::Shared,
        (_, d) if d > 0.86 => Kind::Sleepless,
        _ => return None,
    };
    let (thief, baker) = match thief {
        Some(thief) => (thief, baker),
        None => (baker?, None),
    };
    Some(Raid { house, kind, thief, baker, start })
}

/// Get whoever is up in the night out of bed. `plans` is what everybody at
/// home means to be doing.
pub(super) fn rouse(people: &[Resident], clock: f64, plans: &mut [Option<(Place, Act)>]) {
    let (_, at) = night(clock);
    if !(NIGHT.0 - 1440.0..NIGHT.1).contains(&at) {
        return;
    }
    for r in raids(people, clock) {
        let in_bed = |i: usize| plans[i].is_some_and(|(place, _)| place == Place::Stair);
        // Both of them have to be at home, or it is another story.
        if !in_bed(r.thief) || r.baker.is_some_and(|b| !in_bed(b)) {
            continue;
        }
        for i in [Some(r.thief), r.baker].into_iter().flatten() {
            if let Some(plan) = r.plan(i, at) {
                plans[i] = Some(plan);
            }
        }
    }
}

/// How many slices are left of the pie on this house's counter. `None` if
/// nobody baked.
pub fn pie(raids: &[Raid], house: usize, clock: f64) -> Option<u8> {
    let r = raids.iter().find(|r| r.house == house && r.kind != Kind::Sleepless)?;
    let (_, at) = night(clock);
    if !(BAKED..CLEARED).contains(&at) {
        return None;
    }
    let eaten = if r.kind == Kind::Alone { 3.0 } else { 5.0 };
    let gone = ((at - r.start - 5.0) / (r.lasts() - 12.0)).clamp(0.0, 1.0) * eaten;
    Some(WHOLE - gone.ceil() as u8)
}

/// Caught: stock still, with a slice in one paw.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Fright {
    /// Seconds since.
    pub t: f32,
    /// Whoever, or whatever, is looking at them.
    pub at: Vec3,
    /// It is a rover at the window, and not the one who baked the pie.
    pub lens: bool,
}

impl Resident {
    /// Being caught at it, just now.
    pub fn fright(&self) -> Option<Fright> {
        self.fright.filter(|f| f.t < FRIGHT)
    }

    /// Too startled to have thought of anything yet.
    pub fn startled(&self) -> bool {
        self.fright().is_some_and(|f| f.t < STARE)
    }

    /// How far a paw is up to their muzzle, 0 to 1: not a word.
    pub fn hushing(&self) -> f32 {
        self.fright().filter(|f| f.lens).map_or(0.0, |f| ((f.t - STARE) / 0.3).min((FRIGHT - f.t) / 0.3).clamp(0.0, 1.0))
    }

    /// Up in the night after the pie, there or on the way.
    pub fn after_pie(&self) -> bool {
        self.sneaking
    }
}

/// Somebody at the pie, whoever has just found them there, and the look
/// that passes between the two.
pub(super) fn surprise(people: &mut [Resident]) {
    for i in 0..people.len() {
        let p = &people[i];
        if p.doing != Doing::Indoors || p.act() != Some(Act::Nibble) || p.fright.is_some_and(|f| !f.lens) {
            continue;
        }
        let at_the_foot = |q: &Resident| q.house == p.house && q.room.as_ref().is_some_and(|r| r.place == Place::Threshold && r.act.is_some());
        let Some(k) = people.iter().position(at_the_foot) else { continue };
        let faces = [company::face(&people[i]), company::face(&people[k])];
        people[i].fright = Some(Fright { t: 0.0, at: faces[1], lens: false });
        people[k].fright = Some(Fright { t: 0.0, at: faces[0], lens: false });
    }
}

/// A lens at the window, and them with their mouth full. True the first
/// time it finds them tonight.
pub(super) fn felt(p: &mut Resident, rover: &Rover, world: &World, clock: f64) -> bool {
    let Some(room) = p.room.as_ref().filter(|r| r.act == Some(Act::Nibble)) else { return false };
    // The top of it shows over a sill before its nose does.
    let lens = rover.pos + Vec3::Y * TOP;
    let face = company::face(p);
    if !p.sneaking || p.fright.is_some() || face.distance(lens) > FELT || rover.vel.length() > 3.0 || !rooms::sees_in(&world.obstacles[room.house], lens, face) {
        return false;
    }
    p.fright = Some(Fright { t: 0.0, at: lens, lens: true });
    // That was hello. There is no cheery wave on the way back up.
    p.greeted = clock;
    true
}

/// Somewhere a rover could stand and have somebody at this house's counter
/// in its lens, if the lie of the land allows it, and the way to face.
pub fn vantage(world: &World, house: usize) -> Option<(Vec2, f32)> {
    let ob = &world.obstacles[house];
    let pie = rooms::out(ob, rooms::Layout::of(ob).counter + Vec2::new(0.0, 0.72), 1.0);
    let spots = [2.2, 3.0, 1.6].into_iter().flat_map(|back| [0.0, -0.6, 0.6, -1.2, 1.2].map(|side| (back, side)));
    let mut all = spots.flat_map(|(back, side)| {
        rooms::panes(ob).map(|p| {
            let q = p.centre(ob.half) + p.out * back + Vec3::Y.cross(p.out) * side;
            rooms::out(ob, q.xz(), 0.0).xz()
        })
    });
    let good = |at: &Vec2| {
        let lens = Vec3::new(at.x, world.height(at.x, at.y) + 0.2 + TOP, at.y);
        let solid = world.obstacles_near(at.x, at.y).any(|o| {
            let q = o.to_local(lens).abs();
            q.x < o.half.x + 0.7 && q.z < o.half.z + 0.7
        });
        // Level enough to stay put on.
        let level = [Vec2::X, Vec2::Y].into_iter().all(|d| {
            let [a, b] = [*at - d * 0.5, *at + d * 0.5].map(|q| world.height(q.x, q.y));
            (a - b).abs() < 0.25
        });
        !solid && level && lens.distance(pie) < FELT - 0.5 && rooms::sees_in(ob, lens, pie)
    };
    all.find(good).map(|at| (at, heading_to(pie.xz() - at)))
}

/// Get over it. Once in a night is enough, so what is left of it stays
/// until they are back in bed.
pub(super) fn calm(p: &mut Resident, plan: Option<(Place, Act)>, dt: f32) {
    p.sneaking = plan.is_some_and(|(_, act)| act == Act::Nibble);
    if let Some(f) = &mut p.fright {
        f.t += dt;
        if f.t > FRIGHT && plan.is_none_or(|(place, _)| place == Place::Stair) {
            p.fright = None;
        }
    }
}

/// Something somebody has to say to the rover about a pie.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Word {
    /// It was theirs. Was it this one?
    Quiz(usize),
    /// Now they know, or do not: whom they asked about, and whether it kept quiet.
    Answered(usize, bool),
    /// They had some of it, and nobody was told: whose it was.
    Thanks(usize),
    /// And somebody was: whom.
    Sore(usize),
}

/// What a rover saw through a window, and what became of it.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Secret {
    pub thief: usize,
    pub baker: usize,
    /// When, island seconds.
    pub t: f64,
    /// Whether it kept it, once somebody has asked.
    #[serde(default)]
    pub kept: Option<bool>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Pantry {
    #[serde(default)]
    pub secrets: Vec<Secret>,
}

impl Pantry {
    pub(crate) fn moved(self, now: &Remap) -> Pantry {
        let moved = |s: Secret| Some(Secret { thief: now.people.get(s.thief)?, baker: now.people.get(s.baker)?, ..s });
        Pantry { secrets: self.secrets.into_iter().filter_map(moved).collect() }
    }

    /// Who has something to say to the rover, now that it is light.
    pub fn words(&self, clock: f64) -> Vec<(usize, Word)> {
        let light = |t: f64| night(t).0 != night(clock).0 || night(clock).1 > NIGHT.1;
        self.secrets
            .iter()
            .filter(|s| light(s.t))
            .map(|s| match s.kept {
                None => (s.baker, Word::Quiz(s.thief)),
                Some(true) => (s.thief, Word::Thanks(s.baker)),
                Some(false) => (s.thief, Word::Sore(s.baker)),
            })
            .collect()
    }

    /// Take in what has just happened.
    pub(crate) fn note(&mut self, event: PantryEvent, people: &[Resident], clock: f64) {
        match event {
            PantryEvent::Caught(thief) => {
                let mine = raids(people, clock).into_iter().find(|r| r.thief == thief && r.kind == Kind::Alone);
                if let Some(baker) = mine.and_then(|r| r.baker) {
                    // One at a time between the same two.
                    self.secrets.retain(|s| s.thief != thief);
                    self.secrets.push(Secret { thief, baker, t: clock, kept: None });
                }
            }
            PantryEvent::Kept(thief, _) | PantryEvent::Told(thief, _) => {
                for s in self.secrets.iter_mut().filter(|s| s.thief == thief) {
                    s.kept = Some(matches!(event, PantryEvent::Kept(..)));
                }
            }
            PantryEvent::Settled(thief) => self.secrets.retain(|s| s.thief != thief),
        }
    }

    /// Nobody asked, and by now nobody will.
    pub(crate) fn forget(&mut self, clock: f64) {
        for s in &mut self.secrets {
            if clock - s.t > SAFE {
                s.kept.get_or_insert(true);
            }
        }
    }
}

/// How far into pointing at something they are, s.
pub(super) fn pointing(p: &Resident) -> Option<f32> {
    match (p.doing, p.word) {
        (Doing::Asking(t), Some(Word::Thanks(_))) => Some(t - LINE),
        _ => None,
    }
}

/// Over to the rover with it.
pub(super) fn start(p: &mut Resident, word: Word, gesture: Option<(Gesture, u32)>) {
    p.word = Some(word);
    p.doing = Doing::Asking(0.0);
    p.on_way = 0.0;
    // Whatever it did before they asked was no answer.
    if let Some((_, serial)) = gesture {
        p.gestured = serial;
    }
}

fn done(p: &mut Resident) {
    p.word = None;
    p.point = None;
    p.path.clear();
    p.doing = Doing::Walking;
    p.target = None;
}

/// One step of having a word with the rover.
pub(super) fn step(p: &mut Resident, me: usize, a: &mut Around, t: f32, dt: f32, events: &mut Vec<Event>) {
    let Some(word) = p.word else { return done(p) };
    let r = &*a.rover;
    let to = r.pos.xz() - p.at();
    p.target = None;
    p.gaze = Some(r.pos + Vec3::Y * 0.15);
    // It has places to be. They will ask another time.
    if to.length() > 11.0 || r.flooded || r.tipped() || p.on_way > TRYING {
        p.put_off = 20.0;
        return done(p);
    }
    if t == 0.0 {
        // Round the washing, and not through it.
        if p.on_way % 1.0 < dt {
            let blocked = !way::clear(a.world, p.at(), r.pos.xz(), p.radius());
            p.path = if blocked { path(a.world, p.at(), r.pos.xz(), p.radius()) } else { Vec::new() };
        }
        p.on_way += dt;
        if p.path.len() > 1 {
            if p.walk(a.world, p.path[0], p.corner(a.world), dt) {
                p.path.remove(0);
            }
            return;
        }
        if !p.walk(a.world, r.pos.xz(), ELBOW, dt) {
            return;
        }
    }
    p.speed = 0.0;
    if p.point.is_none() {
        p.turn(heading_to(to), dt);
    }
    p.doing = Doing::Asking(t + dt);
    match word {
        Word::Quiz(thief) => {
            if t < 0.8 {
                return;
            }
            let said = a.gesture.filter(|&(_, serial)| serial != p.gestured);
            let kept = match said {
                Some((Gesture::Nod, _)) => false,
                Some((Gesture::Wiggle, _)) => true,
                _ if t > PATIENCE => {
                    p.shrug = 1.9;
                    p.put_off = 90.0;
                    return done(p);
                }
                _ => return,
            };
            if let Some((_, serial)) = said {
                p.gestured = serial;
            }
            if kept {
                p.shrug = 1.9;
            } else {
                p.nod = 1.4;
            }
            p.word = Some(Word::Answered(thief, kept));
            p.doing = Doing::Asking(0.01);
            events.push(Event::Pantry(if kept { PantryEvent::Kept(thief, me) } else { PantryEvent::Told(thief, me) }));
        }
        Word::Answered(..) => {
            if t > LINE {
                done(p);
            }
        }
        Word::Thanks(_) => {
            // And something in return: somewhere it has not been.
            if t < LINE && t + dt >= LINE {
                let next = p.outings.iter().filter_map(|name| a.world.place_named(name)).find(|&j| a.found[j].is_none());
                if let Some(j) = next {
                    let at = a.world.places[j].pos;
                    p.point = Some(Vec3::new(at.x, a.world.height(at.x, at.y), at.y));
                    events.push(Event::People(crate::game::events::PeopleEvent::Answered(me, Answer::Directions(j))));
                }
            }
            if let Some(at) = p.point {
                p.turn(heading_to(at.xz() - p.at()), dt);
            }
            if t > if p.point.is_some() { 2.0 * LINE } else { LINE } {
                p.wave = 1.6;
                events.push(Event::Pantry(PantryEvent::Settled(me)));
                done(p);
            }
        }
        Word::Sore(_) => {
            p.cross = p.cross.max(0.5);
            // No hello for a telltale.
            p.wave = 0.0;
            p.nod = 0.0;
            if t > LINE {
                // And a shoulder.
                p.snub = 2.4;
                p.cross = 2.4;
                events.push(Event::Pantry(PantryEvent::Settled(me)));
                done(p);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Game;

    #[test]
    fn every_night_has_something_going_on_and_most_houses_asleep() {
        let game = Game::new(42);
        let homes: std::collections::BTreeSet<_> = game.people.iter().filter_map(|p| p.house).collect();
        for day in 2..16 {
            let clock = (day as f64 + 0.95) * DAY;
            let all = raids(&game.people, clock);
            assert_eq!(all, raids(&game.people, clock + 0.4 * DAY), "the same night on either side of midnight");
            assert!(!all.is_empty() && all.len() * 3 < homes.len() * 2, "night {day}: {} of {}", all.len(), homes.len());
            for r in &all {
                assert_ne!(Some(r.thief), r.baker);
                assert!(r.start + r.lasts() < NIGHT.1, "all in bed again before anybody gets up");
            }
        }
        let kinds = |k: Kind| (2..16).flat_map(|d| raids(&game.people, (d as f64 + 0.95) * DAY)).filter(|r| r.kind == k).count();
        assert!([Kind::Alone, Kind::Shared, Kind::Sleepless].into_iter().all(|k| kinds(k) >= 3));
    }

    #[test]
    fn a_pie_goes_down_while_somebody_is_at_it() {
        let game = Game::new(42);
        let (day, all) = (2..16)
            .map(|d| (d as f64 * DAY, raids(&game.people, (d as f64 + 0.9) * DAY)))
            .find(|(_, all)| all.iter().any(|r| r.kind == Kind::Alone))
            .unwrap();
        let r = *all.iter().find(|r| r.kind == Kind::Alone).unwrap();
        let left = |minute: f32| pie(&all, r.house, day + DAY + minute as f64 * 60.0);
        assert_eq!(left(BAKED - 5.0), None);
        assert_eq!(left(-60.0), Some(WHOLE), "whole at bedtime");
        assert_eq!(left(r.start + r.lasts()), Some(WHOLE - 3));
        assert_eq!(left(8.0 * 60.0), Some(WHOLE - 3), "and so it is found");
    }
}
