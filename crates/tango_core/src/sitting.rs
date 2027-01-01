// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Everywhere out of doors that people sit down together: round the hot bath, at a table somebody
//! has made, and on any bench there is. A place is only its seats and a [`Habit`], and who hears
//! of it, who goes, where they sit and when they get up is the same for all of them.
//!
//! Nobody is sent, and nobody goes because of the hour. They go because their legs are tired, or
//! to see what it is like, or because somebody they get on with is sat there already. When they
//! are rested and nobody has anything left to say, they go home.
//!
//! Somebody alone on a bench has the middle of it, and moves along when company comes.

use crate::errand::idle;
use crate::game::Game;
use crate::hearing::hidden;
use crate::island::moor::same_shore;
use crate::island::plans::PLANS;
use crate::island::simmer::{self, BATH, Flume, RIM};
use crate::people::news::Deed;
use crate::people::{Act, Doing, Resident, Spot, company, has_room, heading_to};
use crate::world::{Look, Obstacle, World};
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

/// Seconds out of doors to be worn out by nothing but being there, by walking,
/// and by standing in a downpour with no umbrella.
const OUT: f32 = 700.0;
const WALKS: f32 = 260.0;
const SOAKED: f32 = 45.0;
/// And to get over it at home.
const RESTS: f32 = 1500.0;

/// The rain anybody sits out in.
const DRY: f32 = 0.1;
/// What a metre of the way there takes, and what they like to have of it once they are, island minutes.
const METRE: f32 = 0.42;
const WHILE: f32 = 50.0;
/// Seconds between one person thinking of it and the next.
const ASK: f32 = 5.0;
/// Seconds before anybody who cannot get there gives up.
const ASTRAY: f32 = 420.0;
/// How far off a rover gets a wave for its part in it, m.
const THANKS: f32 = 24.0;

/// How worn out anybody is who thinks of the bath, by day and when there is nothing else on.
const WORTH: f32 = 0.85;
const EVENING_WORTH: f32 = 0.2;
const EVENING: f32 = 1020.0;
/// How worn out anybody is who takes the weight off on a bench, and how near they have to be passing, m.
const TIRED: f32 = 0.4;
const PASSING: f32 = 14.0;
/// How good company has to be to come out to a bench for.
const FRIEND: f32 = 0.7;
/// What happened longer ago than this is not worth going out to tell, island seconds.
const FRESH: f64 = 12.0 * 3600.0;
/// Not a word with a friend for this long and they would like to see them, island seconds.
const MISSES: f64 = 20.0 * 3600.0;

/// How far either side of the middle two people sit on a bench, m.
const ASIDE: f32 = 0.48;
/// Company this near and there is room to be made, m.
const COMING: f32 = 6.0;

/// What sort of place it is.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Kind {
    Bath,
    /// One of `Makings::all`, once it is finished.
    Table(usize),
    #[default]
    Bench,
}

/// What people do about a place of one kind.
struct Habit {
    act: Act,
    /// How far off it is seen from a door or a window, and how far anybody walks to it, m.
    sight: f32,
    afoot: f32,
    /// Minutes of the day between which anybody goes, and when the last of them goes home.
    hours: Range<f32>,
    late: f32,
    /// Seconds to get over being tired there, and how tired they still are when that will do.
    eases: f32,
    rested: f32,
    /// They stay at least so long and at most so long, island seconds.
    least: f64,
    most: f64,
    /// Seconds of nothing being said, in company and alone, before they get up.
    silence: (f32, f32),
    /// Having been, they do not think of it again for this long, island seconds.
    again: f64,
}

static BY_THE_BATH: Habit = Habit { act: Act::Soak, sight: 95.0, afoot: 340.0, hours: 330.0..1335.0, late: 1385.0, eases: 100.0, rested: 0.0, least: 5400.0, most: 3.0 * 3600.0, silence: (0.0, 0.0), again: 6.0 * 3600.0 };
static AT_A_TABLE: Habit = Habit { act: Act::Table, sight: 110.0, afoot: 320.0, hours: 540.0..1350.0, late: 1395.0, eases: 260.0, rested: 1.0, least: 3000.0, most: 3.5 * 3600.0, silence: (25.0, 150.0), again: 7.0 * 3600.0 };
static ON_A_BENCH: Habit = Habit { act: Act::Bench, sight: 60.0, afoot: 70.0, hours: 330.0..1300.0, late: 1380.0, eases: 180.0, rested: 0.12, least: 900.0, most: 2.0 * 3600.0, silence: (10.0, 20.0), again: 3.0 * 3600.0 };

impl Kind {
    fn habit(self) -> &'static Habit {
        match self {
            Kind::Bath => &BY_THE_BATH,
            Kind::Table(_) => &AT_A_TABLE,
            Kind::Bench => &ON_A_BENCH,
        }
    }
}

/// Where to stand before sitting down, the top of what they sit on, and which way they look.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Seat {
    pub stand: Vec2,
    pub top: Vec3,
    pub face: f32,
}

/// Somebody sitting there, or on the way.
#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Sitter {
    pub who: usize,
    pub seat: usize,
    /// When they sat down.
    pub since: Option<f64>,
    /// Seconds of walking, and of nobody saying anything.
    walked: f32,
    quiet: f32,
}

#[derive(Clone, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Place {
    /// Where it is, which is also what a save knows it by.
    pub at: Vec2,
    pub sitters: Vec<Sitter>,
    pub mind: Mind,
    #[serde(skip)]
    pub kind: Kind,
    /// On a bench the middle, and then one to either side of it if there is room.
    #[serde(skip)]
    pub seats: Vec<Seat>,
}

/// Who knows of a place, who has sat there, and when they last got up.
#[derive(Clone, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Mind {
    pub knows: BTreeSet<usize>,
    pub been: BTreeSet<usize>,
    left: BTreeMap<usize, f64>,
}

impl Mind {
    /// To the people there are since the game changed.
    fn follow(self, to: &crate::game::save::since::Moves) -> Mind {
        let still = |who: BTreeSet<usize>| who.into_iter().filter_map(|p| to.person(p)).collect();
        Mind { knows: still(self.knows), been: still(self.been), left: self.left.into_iter().filter_map(|(p, when)| Some((to.person(p)?, when))).collect() }
    }
}

impl Place {
    fn new(kind: Kind, at: Vec2, seats: Vec<Seat>) -> Place {
        Place { at, sitters: Vec::new(), mind: Mind::default(), kind, seats }
    }

    /// Whether somebody has sat down there.
    pub fn in_use(&self) -> bool {
        self.sat().next().is_some()
    }

    /// Whoever has.
    pub fn sat(&self) -> impl Iterator<Item = usize> {
        self.sitters.iter().filter(|s| s.since.is_some()).map(|s| s.who)
    }

    /// The seat that somebody coming from here would take, if there is one.
    fn free(&self, from: Vec2) -> Option<usize> {
        let taken = |k: usize| self.sitters.iter().any(|s| s.seat == k);
        let open = (0..self.seats.len()).filter(|&k| !taken(k));
        let least = |by: &dyn Fn(usize) -> f32| open.clone().min_by(|&a, &b| by(a).total_cmp(&by(b)));
        match self.kind {
            // In the order anybody would take them.
            Kind::Table(_) => open.clone().next(),
            Kind::Bench if self.sitters.is_empty() => open.clone().next(),
            // The first of them faces the bay, and the rest sit by whoever is there.
            Kind::Bath if self.sitters.is_empty() => least(&|k| self.seats[k].stand.y),
            Kind::Bath => least(&|k| self.sitters.iter().map(|s| self.seats[s.seat].stand.distance_squared(self.seats[k].stand)).sum()),
            Kind::Bench if self.sitters.len() > 1 => None,
            Kind::Bench => least(&|k| if k == 0 { f32::MAX } else { self.seats[k].stand.distance(from) }).filter(|&k| k > 0),
        }
    }
}

/// Where to stand to sit down on a bench, at each of these places along it.
pub(crate) fn before<const N: usize>(world: &World, bench: &Obstacle, along: [f32; N]) -> Option<[Vec2; N]> {
    let way = bench.dir_to_world(Vec3::Z).xz();
    let row = |out: f32| along.map(|k| bench.centre.xz() + way * out + way.perp() * k);
    [0.68, 0.8, 0.95].into_iter().map(row).find(|row| row.iter().all(|&p| has_room(world, p, 0.36)))
}

fn bench(world: &World, o: &Obstacle) -> Option<Place> {
    let way = o.dir_to_world(Vec3::Z).xz();
    let seat = |stand: Vec2, along: f32| Seat { stand, top: o.centre + Vec3::Y * o.half.y + way.perp().extend(0.0).xzy() * along, face: heading_to(way) };
    let sides = [0.0, ASIDE, -ASIDE];
    let seats = match before(world, o, sides) {
        Some(row) => row.into_iter().zip(sides).map(|(at, along)| seat(at, along)).collect(),
        None => vec![seat(before(world, o, [0.0])?[0], 0.0)],
    };
    Some(Place::new(Kind::Bench, o.centre.xz(), seats))
}

/// Everywhere there is on this island.
fn survey(world: &World) -> Vec<Place> {
    let bath = Flume::of(world).map(|_| {
        let top = world.height(BATH.x, BATH.y) + RIM;
        let seats = (0..simmer::SEATS).map(simmer::seat).map(|(stand, rim)| Seat { stand, top: rim.extend(top).xzy(), face: heading_to(BATH - stand) });
        Place::new(Kind::Bath, BATH, seats.collect())
    });
    let tables = PLANS.iter().filter(|p| p.home(world).is_some()).enumerate().filter(|(_, p)| !p.seats.is_empty()).map(|(n, p)| {
        let seats = p.seats.iter().map(|s| {
            let (stand, top) = (p.spot(s.from), p.place(world, s.top));
            Seat { stand, top, face: heading_to(top.xz() - stand) }
        });
        Place::new(Kind::Table(n), p.at, seats.collect())
    });
    let benches = world.obstacles.iter().filter(|o| o.look == Look::Bench).filter_map(|o| bench(world, o));
    bath.into_iter().chain(tables).chain(benches).collect()
}

#[derive(Clone, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Sitting {
    pub places: Vec<Place>,
    /// How footsore and cold everybody is, 0..1.
    pub weary: Vec<f32>,
    ask: f32,
}

impl Sitting {
    pub fn new(world: &World) -> Sitting {
        Sitting { places: survey(world), ..Default::default() }
    }

    /// What follows from the island. Nothing if these are not the places there are on it.
    pub(crate) fn bind(&mut self, world: &World) -> Option<()> {
        let all = survey(world);
        if !all.iter().map(|p| p.at).eq(self.places.iter().map(|p| p.at)) {
            return None;
        }
        for (place, fresh) in self.places.iter_mut().zip(all) {
            (place.kind, place.seats) = (fresh.kind, fresh.seats);
        }
        Some(())
    }

    /// What lasts of it since the game changed. Nobody is sitting there.
    pub(crate) fn follow(&mut self, was: Sitting, to: &crate::game::save::since::Moves) {
        for old in was.places {
            if let Some(place) = self.near(old.at).map(|n| &mut self.places[n]) {
                place.mind = old.mind.follow(to);
            }
        }
    }

    /// The same, of a place that used to keep account of itself.
    pub(crate) fn recall(&mut self, kind: Kind, was: Mind, to: &crate::game::save::since::Moves) {
        if let Some(place) = self.find(kind).map(|n| &mut self.places[n]) {
            place.mind = was.follow(to);
        }
    }

    pub fn find(&self, kind: Kind) -> Option<usize> {
        self.places.iter().position(|p| p.kind == kind)
    }

    /// The place that is here.
    pub fn near(&self, at: Vec2) -> Option<usize> {
        self.places.iter().position(|p| p.at.distance(at) < 1.0)
    }

    /// Whether somebody has a seat here, or is on the way to one.
    pub fn taken(&self, at: Vec2) -> bool {
        self.near(at).is_some_and(|n| !self.places[n].sitters.is_empty())
    }

    /// Where this one has a seat, or is on the way to one.
    pub fn of(&self, who: usize) -> Option<&Place> {
        self.places.iter().find(|p| p.sitters.iter().any(|s| s.who == who))
    }

    pub fn busy(&self, who: usize) -> bool {
        self.of(who).is_some()
    }
}

/// Sat down, and settled.
pub fn seated(p: &Resident) -> bool {
    p.perched() && p.crouch > 0.9
}

impl Game {
    /// Ten times a second, with the rest of what there is to do (`works.rs`).
    pub(crate) fn step_sitting(&mut self, minute: f32, dt: f32) {
        self.wear(dt);
        self.sitting.ask -= dt;
        let ask = self.sitting.ask <= 0.0;
        if ask {
            self.sitting.ask = ASK;
        }
        for n in 0..self.sitting.places.len() {
            if !self.sitting.places[n].sitters.is_empty() {
                self.see_to_sitters(n, minute, dt);
                self.move_along(n);
            }
            if ask && self.is_there(n) {
                self.hear_of_place(n);
                self.somebody_sits(n, minute);
            }
        }
    }

    /// What the day does to their feet.
    fn wear(&mut self, dt: f32) {
        let mut weary = std::mem::take(&mut self.sitting.weary);
        weary.resize(self.people.len(), 0.0);
        for (i, (w, p)) in weary.iter_mut().zip(&self.people).enumerate() {
            let by = if seated(p) {
                -1.0 / self.sitting.of(i).map_or(ON_A_BENCH.eases, |place| place.kind.habit().eases)
            } else if !p.outdoors() {
                -1.0 / RESTS
            } else {
                let wet = if p.brolly.is_none() { p.rain / SOAKED } else { 0.0 };
                let walks = if p.speed > 0.2 { 1.0 / WALKS } else { 0.0 };
                1.0 / OUT + walks + wet
            };
            *w = (*w + by * dt).clamp(0.0, 1.0);
        }
        self.sitting.weary = weary;
    }

    /// Whether it is anything to sit at yet, and nobody has been brought a long way to have it to themselves.
    fn is_there(&self, n: usize) -> bool {
        let place = &self.sitting.places[n];
        match place.kind {
            Kind::Bath => true,
            Kind::Table(k) => self.makings.all[k].done(),
            Kind::Bench => self.outings.now.is_none_or(|o| o.to.distance(place.at) > 1.0),
        }
    }

    /// From a window or going by, or from somebody who has sat there.
    fn hear_of_place(&mut self, n: usize) {
        let Place { at, kind, mind, .. } = &mut self.sitting.places[n];
        for (i, p) in self.people.iter().enumerate() {
            if mind.knows.contains(&i) {
                continue;
            }
            let sees = p.at().distance(*at) < kind.habit().sight && same_shore(p.at(), *at);
            let told = || {
                p.news.iter().any(|w| match kind {
                    Kind::Bath => w.deed == Deed::Soaked,
                    Kind::Table(_) => matches!(w.deed, Deed::Finished | Deed::Sat) && w.at.xz().distance(*at) < 6.0,
                    Kind::Bench => false,
                })
            };
            if sees || told() {
                mind.knows.insert(i);
            }
        }
    }

    fn see_to_sitters(&mut self, n: usize, minute: f32, dt: f32) {
        let place = &mut self.sitting.places[n];
        let mut sitters = std::mem::take(&mut place.sitters);
        let (kind, at, habit) = (place.kind, place.at, place.kind.habit());
        let there: Vec<usize> = sitters.iter().filter(|s| s.since.is_some()).map(|s| s.who).collect();
        let company = there.len() > 1;
        let helped = matches!(kind, Kind::Table(k) if self.makings.all[k].helped) && self.rover.pos.xz().distance(at) < THANKS;
        sitters.retain_mut(|s| {
            let p = &self.people[s.who];
            if p.body.is_some() {
                // First things first.
                return true;
            }
            let still = p.drawn.is_some_and(|d| d.act == habit.act);
            let mut thanks = false;
            if seated(p) {
                if s.since.is_none() {
                    s.since = Some(self.clock);
                    thanks = self.sitting.places[n].mind.been.insert(s.who) && helped;
                }
                let more = there.iter().any(|&k| k != s.who && company::more(&self.people, s.who, k, self.clock));
                s.quiet = if p.talk.is_some() || more { 0.0 } else { s.quiet + dt };
            } else if p.doing == Doing::Walking {
                s.walked += dt;
            }
            let lost = s.since.is_none() && s.walked > ASTRAY;
            let done = s.since.is_some_and(|t| {
                let long = self.clock - t;
                let said = s.quiet > if company { habit.silence.0 } else { habit.silence.1 };
                let rested = self.sitting.weary[s.who] <= habit.rested;
                p.bowl.is_none() && p.talk.is_none_or(|t| t.passing()) && (long > habit.least && said && rested || long > habit.most)
            });
            let on = still && !lost && !done && !p.sheltering && (habit.hours.start..habit.late).contains(&minute);
            let p = &mut self.people[s.who];
            if thanks {
                p.grateful();
            }
            if !on {
                self.sitting.places[n].mind.left.insert(s.who, self.clock);
                if still {
                    p.drawn = None;
                    if s.since.is_some() && company {
                        // To whoever is staying on.
                        p.wave = 1.6;
                    }
                }
            }
            on
        });
        self.sitting.places[n].sitters = sitters;
    }

    /// Whoever has the middle of a bench makes room when somebody is nearly there.
    fn move_along(&mut self, n: usize) {
        let place = &self.sitting.places[n];
        let [a, b] = place.sitters[..] else { return };
        if place.kind != Kind::Bench || a.seat != 0 && b.seat != 0 {
            return;
        }
        let (k, other) = if a.seat == 0 { (0, b) } else { (1, a) };
        if self.people[other.who].at().distance(place.at) > COMING {
            return;
        }
        let who = place.sitters[k].who;
        self.sitting.places[n].sitters[k].seat = 3 - other.seat;
        self.show_to_seat(n, who);
        self.people[who].nod = 1.4;
    }

    /// How good a reason who is sitting there is for this one to go and join them: somebody they
    /// know well, or have something to tell. They can only tell from where they are if they can see them.
    fn good_company(&self, place: &Place, who: usize) -> f32 {
        let p = &self.people[who];
        if !place.in_use() || p.at().distance(place.at) > place.kind.habit().sight {
            return 0.0;
        }
        let eye = p.at().extend(self.world.height(p.at().x, p.at().y) + p.build.height * 0.9).xzy();
        let there = place.at.extend(self.world.height(place.at.x, place.at.y) + 1.4).xzy();
        if hidden(&self.world, eye, there) {
            return 0.0;
        }
        let much = |k: usize| {
            let told = p.news.last_word(k).unwrap_or(f64::MIN);
            0.4 + 0.15 * p.news.words(k).min(6) as f32 + if self.last_tale(who).is_some_and(|when| when > told) { 0.5 } else { 0.0 }
        };
        place.sat().map(much).fold(0.0, f32::max)
    }

    /// When the last thing happened that they would like to tell somebody.
    fn last_tale(&self, who: usize) -> Option<f64> {
        let worth = |deed: Deed, of: usize| if of == who { !deed.small() } else { deed.big() };
        let tales = self.people[who].news.iter().filter(|w| self.clock - w.when < FRESH && worth(w.deed, w.who));
        tales.map(|w| w.when).max_by(f64::total_cmp)
    }

    /// How much this one would like to go and sit there now, if at all.
    fn would_sit(&self, place: &Place, who: usize, minute: f32, rain: f32) -> Option<f32> {
        let (p, habit) = (&self.people[who], place.kind.habit());
        let far = p.at().distance(place.at);
        if far > habit.afoot || !same_shore(p.at(), place.at) || minute + METRE * far + WHILE > habit.late {
            return None;
        }
        let loose = p.doing == Doing::Indoors || p.doing == Doing::Walking && p.bound_for().is_none_or(|b| b.1.is_none());
        let left = place.mind.left.get(&who).copied();
        let supper = self.served(place.at).filter(|f| !f.had.contains_key(&who));
        // A shower is a good time to have a familiar view to yourself.
        // Only set out if there is cover for the walk there and back.
        let covered = p.brolly.is_some() || !p.outdoors() && p.keeps_brolly && p.rain > DRY;
        if !covered && rain.max(p.rain) > DRY {
            return None;
        }
        if !loose || !idle(p) || self.engaged(who) || supper.is_none() && left.is_some_and(|t| self.clock - t < habit.again) {
            return None;
        }
        // Children go with somebody.
        if p.young && !place.sitters.iter().any(|s| self.people[s.who].house == p.house) {
            return None;
        }
        let new = !place.mind.been.contains(&who);
        let weary = self.sitting.weary.get(who).copied().unwrap_or(0.0);
        let much = match place.kind {
            Kind::Bath => {
                // Of an evening, that somebody is up there already is reason enough.
                let worth = if minute > EVENING { EVENING_WORTH - 0.06 * place.sitters.len().min(3) as f32 } else { WORTH };
                (new || weary > worth).then_some(weary + if new { 0.5 } else { 0.0 })?
            }
            // There is a pot on it. Whose it is goes first, and then whoever knows them best.
            Kind::Table(_) if let Some(f) = supper => 2.0 + if who == f.cook { 3.0 } else if p.house == Some(f.house) { 2.0 } else { 0.1 * p.news.words(f.cook).min(10) as f32 },
            Kind::Table(k) => {
                let friend = p.news.closest();
                let told = |k: usize| p.news.last_word(k).unwrap_or(f64::MIN);
                let bursting = self.last_tale(who).is_some_and(|when| when > left.unwrap_or(f64::MIN) && friend.is_none_or(|k| when > told(k)));
                // Or it is a while since they saw whoever they get on with best, who may well see them there.
                let misses = friend.is_some_and(|k| self.clock - told(k) > MISSES);
                let reasons = [(new, 0.7), (bursting, 0.5), (misses, 0.3)];
                let much = self.good_company(place, who) + reasons.into_iter().filter(|r| r.0).map(|r| r.1).sum::<f32>();
                (much > 0.0).then_some(much + if self.makings.all[k].is_of(p.house) { 0.2 } else { 0.0 })?
            }
            Kind::Bench => {
                let tired = p.outdoors() && far < PASSING && weary > TIRED;
                let friend = self.good_company(place, who);
                (tired || friend > FRIEND || covered && rain > DRY && place.sitters.is_empty()).then_some(weary + friend)?
            }
        };
        Some(much - far * 0.001)
    }

    /// Whoever would most like to, and has nothing else on.
    fn somebody_sits(&mut self, n: usize, minute: f32) {
        let place = &self.sitting.places[n];
        let rain = self.sky_at(place.at).rain;
        if !place.kind.habit().hours.contains(&minute) || rain > crate::people::brolly::DOWNPOUR {
            return;
        }
        let keen = place.mind.knows.iter().filter_map(|&i| Some((self.would_sit(place, i, minute, rain)?, i)));
        if let Some((_, who)) = keen.max_by(|a, b| a.0.total_cmp(&b.0)) {
            // Nobody has the last seat off whoever made the supper.
            let last = place.seats.len() <= place.sitters.len() + 1;
            if last && self.keeps_seat(place.at).is_some_and(|cook| cook != who) {
                return;
            }
            self.go_and_sit(n, who);
        }
    }

    /// Off they go. False if there is no room.
    pub fn go_and_sit(&mut self, n: usize, who: usize) -> bool {
        let Some(seat) = self.sitting.places[n].free(self.people[who].at()) else { return false };
        self.sitting.weary.resize(self.people.len(), 0.0);
        self.sitting.places[n].sitters.push(Sitter { who, seat, since: None, walked: 0.0, quiet: 0.0 });
        self.show_to_seat(n, who);
        true
    }

    fn show_to_seat(&mut self, n: usize, who: usize) {
        let place = &self.sitting.places[n];
        let Some(seat) = place.sitters.iter().find(|s| s.who == who).map(|s| place.seats[s.seat]) else { return };
        let p = &mut self.people[who];
        p.drawn = Some(Spot { at: seat.stand, face: seat.face, act: place.kind.habit().act });
        // Sat there already, they shift along to it (`people/soak.rs`).
        if !p.perched() {
            p.perch = Some(seat.top);
        }
    }
}
