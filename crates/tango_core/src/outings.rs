// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Going somewhere for the sake of it. There is a bench wherever a road was worth driving
//! for what there is to see, and hardly anybody has been to one: it is too far to walk.
//! Somebody who sees a rover go by with an empty trailer on comes out and waves to it. If
//! it stops they get on (`people::lift`) and point the way.
//!
//! Out there they sit down and look at it. Then they put a stone by the bench, painted at
//! home in their own colour, and go home, with the rover if it has waited. The stones stay.
//!
//! Where anybody wants to go is the bench they have heard about from somebody who has been
//! (`Deed::Viewed`), or else one they have always wondered about. So where the rover takes
//! the first of them has to do with where the next want to go.
//!
//! There is no list of places: any bench with a dry road to it is one (`World::views`).

use crate::errand::idle;
use crate::game::Game;
use crate::island::moor::same_shore;
use crate::island::saltgrass::SEATS;
use crate::people::news::Deed;
use crate::people::{Act, Doing, Spot, heading_to};
use crate::trailer::Trailer;
use crate::world::{Look, Obstacle, World};
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::collections::BTreeMap;

/// Minutes of the day when anybody sets off, so as to be home by dark, and the rain they do it in.
const HOURS: std::ops::Range<f32> = 420.0..1080.0;
const DRY: f32 = 0.05;
/// How far off a rover with a trailer is worth coming out to, m, and how far off it has gone by.
const PASSING: f32 = 24.0;
const GONE: f32 = 36.0;
/// It has stopped for them this near, m, going no faster than this, m/s.
const STOPS: f32 = 20.0;
const STANDS: f32 = 0.5;
/// This near the trailer they can get on it, m.
const GETS_ON: f32 = 7.5;
/// Seconds of waving at one that does not stop, and of trying to get on one that has.
const WAVES: f32 = 26.0;
const TRIES: f32 = 22.0;
/// Put down no further than this from it they walk the rest, m, and take no longer over it than this, s.
const WALKS: f32 = 110.0;
const ASTRAY: f32 = 90.0;
/// No use being taken to what is just up the road, or right round the island, m.
const AWAY: std::ops::Range<f32> = 260.0..2400.0;
/// A bench belongs to a place no further off than this, and to a road, m.
const BELONGS: f32 = 90.0;
const ROADSIDE: f32 = 40.0;
/// Seconds of sitting there, of putting down a stone, and of looking at how that has come out.
const SITS: f32 = 15.0;
const LAYS: f32 = 1.1;
const LAID: f32 = 2.0;
/// Seconds between one of them and the next, and between one look round and the next.
const BREATH: f32 = 40.0;
const LOOK: f32 = 0.5;
/// Before the same one asks again, having been and having missed it, island seconds.
const BEEN: f64 = 20.0 * 3600.0;
const MISSED: f64 = 2.0 * 3600.0;

/// Somewhere to sit and look from.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct View {
    /// What the place is called.
    pub name: &'static str,
    /// The middle of the top of the bench, and which way it looks.
    pub seat: Vec3,
    pub way: Vec2,
    /// Where to stand before sitting down.
    pub stand: Vec2,
    /// Where the stones go, and where to stand to add one.
    pub stones: Vec2,
    pub beside: Vec2,
    /// A sustained climb on loose ground on the way from the village.
    steep: bool,
}

impl View {
    fn of(world: &World, bench: &Obstacle) -> Option<View> {
        let at = bench.centre.xz();
        let place = world.places.iter().min_by(|a, b| a.pos.distance(at).total_cmp(&b.pos.distance(at)))?;
        if place.pos.distance(at) > place.radius + BELONGS {
            return None;
        }
        let way = bench.dir_to_world(Vec3::Z).xz();
        let fits = |p: Vec2| crate::people::has_room(world, p, 0.36);
        let [stand] = crate::sitting::before(world, bench, [0.0])?;
        // Off the end of it. The stones go on the side that looks out, so that nobody has to step
        // over them to get back to the road.
        let mut ends = [0.75, 1.05].into_iter().flat_map(|out| [1.0, -1.0].map(|side| at + way.perp() * side * (bench.half.x + out)));
        let beside = ends.find(|&p| fits(p) && fits(p + way * 0.6))?;
        let seat = Vec3::new(at.x, bench.centre.y + bench.half.y, at.y);
        Some(View { name: place.name, seat, way, stand, steep: false, stones: beside + way * 0.6, beside })
    }

    fn sit(&self) -> Spot {
        Spot { at: self.stand, face: heading_to(self.way), act: Act::View }
    }

    fn lay(&self) -> Spot {
        Spot { at: self.beside, face: heading_to(self.stones - self.beside), act: Act::Stone }
    }
}

/// Every bench there is a dry road to from the village. Those in it are for stopping at on the way by.
pub(crate) fn survey(world: &World) -> Vec<View> {
    let from = crate::island::START;
    let reached = |mut v: View| {
        let way = if same_shore(from, v.stand) { world.route(from, v.stand) } else { Vec::new() };
        let close = way.last().is_some_and(|end| end.distance(v.stand) < ROADSIDE);
        if !close || !way.iter().step_by(3).all(|p| world.dry(p.x, p.y)) {
            return None;
        }
        // Look across several wheelbases so a pothole or a kerb doesn't count.
        v.steep = way.iter().enumerate().step_by(3).any(|(i, a)| {
            let Some(b) = way[i..].iter().find(|p| a.distance(**p) >= 12.0) else { return false };
            let ground = world.ground(a.x, a.y);
            ground.surface.grip() < 0.8 && world.height(b.x, b.y) - ground.height > 0.23 * a.distance(*b)
        });
        Some(v)
    };
    let benches = world.obstacles.iter().filter(|o| o.look == Look::Bench && !SEATS.iter().any(|s| s.0 == o.centre.xz()));
    benches.filter_map(|b| View::of(world, b)).filter_map(reached).collect()
}

#[derive(Clone, Copy, PartialEq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Stage {
    /// Out by the road, waving.
    Hailing,
    /// On the trailer, or on their feet for the ends of it.
    Going,
    /// On the bench.
    Looking,
    /// Down beside it with a stone.
    Laying { laid: bool },
}

/// Somebody out to see a view.
#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Outing {
    pub who: usize,
    /// The bench they are after.
    pub to: Vec2,
    pub stage: Stage,
    /// Seconds of that, and of nothing coming of it.
    t: f32,
    lost: f32,
}

impl Outing {
    fn on_to(&mut self, stage: Stage) {
        (self.stage, self.t, self.lost) = (stage, 0.0, 0.0);
    }
}

/// The stones by one bench, in the order they were put there, and whose each is.
#[derive(Clone, Debug, Default, PartialEq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Cairn {
    pub by: Vec2,
    pub stones: Vec<usize>,
}

#[derive(Clone, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Outings {
    pub now: Option<Outing>,
    pub cairns: Vec<Cairn>,
    /// Who is staying at home for now, and until when.
    home: BTreeMap<usize, f64>,
    look: f32,
}

impl Outings {
    pub fn of(&self, who: usize) -> Option<&Outing> {
        self.now.as_ref().filter(|o| o.who == who)
    }

    pub fn busy(&self, who: usize) -> bool {
        self.of(who).is_some()
    }

    /// Whether there is a stone of theirs by this bench.
    pub fn been(&self, who: usize, bench: Vec2) -> bool {
        self.cairns.iter().any(|c| c.by.distance(bench) < 1.0 && c.stones.contains(&who))
    }

    /// The stones there were before the game changed.
    pub(crate) fn follow(&mut self, was: Outings, to: &crate::game::save::since::Moves) {
        let kept = was.cairns.into_iter().map(|c| Cairn { by: c.by, stones: c.stones.into_iter().filter_map(|p| to.person(p)).collect() });
        self.cairns = kept.filter(|c| !c.stones.is_empty()).collect();
    }
}

/// A trailer with nobody and nothing on it, behind a rover on its wheels.
fn room(game: &Game) -> Option<&Trailer> {
    let t = game.trailer.as_ref().filter(|t| t.hitched && !t.body.tipped())?;
    let free = !game.people.iter().any(|p| p.lift().is_some()) && !(0..game.items.len()).any(|i| game.on_trailer(i));
    (free && !game.rover.tipped() && !game.rover.swimming()).then_some(t)
}

impl Game {
    /// The bench that stands here.
    pub fn view_at(&self, bench: Vec2) -> Option<View> {
        self.world.views().iter().find(|v| v.seat.xz().distance(bench) < 1.0).copied()
    }

    /// Where they would like to be taken: where they have heard of first, and then wherever they
    /// have always wondered about.
    pub fn would_see(&self, who: usize) -> Option<View> {
        let p = &self.people[who];
        let new = |v: &&View| AWAY.contains(&v.stand.distance(p.door)) && same_shore(v.stand, p.door) && !self.outings.been(who, v.seat.xz()) && !self.sitting.taken(v.seat.xz());
        let mut heard: Vec<_> = p.news.iter().filter(|n| n.deed == Deed::Viewed && n.who != who).collect();
        heard.sort_by(|a, b| b.when.total_cmp(&a.when));
        let told = heard.into_iter().find_map(|n| self.world.views().iter().filter(new).find(|v| v.stand.distance(n.at.xz()) < 6.0));
        // A passenger with no particular recommendation prefers a gentler
        // trip if the rover pulling the trailer is still on road tyres.
        let bush = self.rover.spec.wheels.iter().all(|w| w.tyre.is_some_and(|t| t.loose > 1.0));
        let wonders = |v: &View| {
            // Nearer ones come up more often.
            let own = self.world.scatter((v.seat.x + p.door.x * 3.0) as i32, (v.seat.z + p.build.height * 500.0) as i32, 5101);
            own + v.stand.distance(p.door) / 1400.0 + if v.steep && !bush { 1.0 } else { 0.0 }
        };
        told.or_else(|| self.world.views().iter().filter(new).min_by(|a, b| wonders(a).total_cmp(&wonders(b)))).copied()
    }

    /// Ten times a second, with the rest of what there is to do (`works.rs`).
    pub(crate) fn step_outings(&mut self, minute: f32, dt: f32) {
        if let Some(mut o) = self.outings.now {
            let on = self.carry_on_outing(&mut o, dt);
            self.outings.now = on.then_some(o);
            if !on {
                self.outings.look = BREATH;
                let p = &mut self.people[o.who];
                p.drawn = p.drawn.filter(|s| !matches!(s.act, Act::Ask | Act::View | Act::Stone));
                // They may have a long way home, and would be glad of the trailer.
                p.would_ride();
            }
            return;
        }
        self.outings.look -= dt;
        if self.outings.look > 0.0 {
            return;
        }
        self.outings.look = LOOK;
        if HOURS.contains(&minute) && room(self).is_some() && self.open_to_invitation() {
            self.somebody_sets_off();
        }
    }

    /// Whoever has noticed it go by, and has nothing better to do.
    fn somebody_sets_off(&mut self) {
        let clock = self.clock;
        self.outings.home.retain(|_, until| *until > clock);
        let far = |who: usize| self.people[who].pos.distance(self.rover.pos);
        let could = |&who: &usize| {
            let p = &self.people[who];
            let loose = !p.outdoors() || p.doing == Doing::Walking && p.drawn.is_none();
            !p.young && loose && idle(p) && far(who) < PASSING && p.rain <= DRY && !self.outings.home.contains_key(&who) && !self.has_a_piece_coming(who) && self.minds_the_rover(who, far(who))
        };
        let Some(who) = (0..self.people.len()).filter(could).min_by(|&a, &b| far(a).total_cmp(&far(b))) else { return };
        match self.would_see(who) {
            Some(view) => self.send_out(who, view),
            // They have seen all there is.
            None => _ = self.outings.home.insert(who, clock + BEEN),
        }
    }

    /// Out they come to wave to it.
    pub fn send_out(&mut self, who: usize, view: View) {
        let p = &self.people[who];
        let at = match p.house.filter(|_| !p.outdoors()) {
            Some(house) => self.waits_at(house),
            None => p.at(),
        };
        self.people[who].drawn = Some(Spot { at, face: heading_to(self.rover.pos.xz() - at), act: Act::Ask });
        self.outings.now = Some(Outing { who, to: view.seat.xz(), stage: Stage::Hailing, t: 0.0, lost: 0.0 });
    }

    /// How it is going. False when it is over.
    fn carry_on_outing(&mut self, o: &mut Outing, dt: f32) -> bool {
        let Some(view) = self.view_at(o.to) else { return false };
        let p = &self.people[o.who];
        let rides = p.lift().is_some();
        if p.body.is_some() && !rides {
            // First things first.
            return true;
        }
        if !rides && (p.sheltering || p.news.rover() == Some(false)) {
            return false;
        }
        let act = p.act();
        match o.stage {
            Stage::Hailing => return self.hail(o, &view, dt),
            Stage::Going => {
                let left = p.at().distance(view.stand);
                if rides {
                    o.lost = 0.0;
                } else if act == Some(Act::View) {
                    o.on_to(Stage::Looking);
                } else {
                    o.lost += dt;
                    // Got down because it had stood for a while: they will have another go.
                    if left > WALKS {
                        self.people[o.who].would_ride();
                    }
                    if o.lost > if left < WALKS { ASTRAY } else { TRIES } {
                        return self.gives_up_outing(o.who);
                    }
                }
            }
            Stage::Looking => {
                if act != Some(Act::View) || p.crouch < 0.9 {
                    o.lost += dt;
                    return o.lost < ASTRAY;
                }
                o.t += dt;
                if o.t > SITS && p.talk.is_none_or(|t| t.passing()) {
                    self.people[o.who].drawn = Some(view.lay());
                    o.on_to(Stage::Laying { laid: false });
                }
            }
            Stage::Laying { laid } => {
                if act != Some(Act::Stone) || p.crouch < 0.5 {
                    o.lost += dt;
                    return o.lost < ASTRAY && !laid;
                }
                o.t += dt;
                if !laid && o.t > LAYS {
                    self.lay_stone(o.who, o.to);
                    o.on_to(Stage::Laying { laid: true });
                } else if laid && o.t > LAID {
                    self.outings.home.insert(o.who, self.clock + BEEN);
                    if p.pos.distance(self.rover.pos) < PASSING {
                        self.people[o.who].grateful();
                    }
                    return false;
                }
            }
        }
        true
    }

    fn hail(&mut self, o: &mut Outing, view: &View, dt: f32) -> bool {
        let Some(t) = room(self) else { return false };
        let p = &self.people[o.who];
        let gap = t.body.pos.distance(p.pos);
        if gap > GONE || o.lost > WAVES {
            return self.gives_up_outing(o.who);
        }
        let stopped = self.rover.vel.length() < STANDS && t.body.vel.length() < STANDS && gap < STOPS;
        // Stopped, it has all the time they take over the steps and the garden path.
        o.lost += if stopped { dt * 0.4 } else { dt };
        if !p.outdoors() {
            return true;
        }
        // Even at the doorstep give the driver time to hear the destination
        // and drive on before the passenger starts climbing aboard.
        o.t += dt;
        if stopped && gap < GETS_ON {
            if o.t < 2.5 {
                return true;
            }
            // It has a name on the map now, if it had none.
            self.atlas.learn(view.name);
            let p = &mut self.people[o.who];
            (p.drawn, p.perch) = (Some(view.sit()), Some(view.seat));
            p.would_ride();
            o.on_to(Stage::Going);
            return true;
        }
        if !stopped {
            let face = heading_to(self.rover.pos.xz() - p.at());
            if let Some(s) = self.people[o.who].drawn.as_mut() {
                s.face = face;
            }
            return true;
        }
        // Down to the tail of it, or to one side.
        let (at, back) = (t.body.pos.xz(), -t.body.forward().xz().normalize_or_zero());
        let spots = [(2.4, 0.0), (2.4, 1.2), (2.4, -1.2), (0.0, 2.2), (0.0, -2.2)].map(|(along, aside)| at + back * along + back.perp() * aside);
        if p.drawn.is_none_or(|s| s.at.distance(at) > 4.0) {
            let near = spots.into_iter().filter(|&s| p.can_stand(&self.world, s)).min_by(|a, b| a.distance(p.at()).total_cmp(&b.distance(p.at())));
            if let Some(at) = near {
                self.people[o.who].drawn = Some(Spot { at, face: heading_to(-back), act: Act::Ask });
            }
        }
        true
    }

    fn gives_up_outing(&mut self, who: usize) -> bool {
        self.outings.home.insert(who, self.clock + MISSED);
        self.people[who].shrug = 1.9;
        false
    }

    /// Another stone by a bench, unless there is one of theirs there.
    pub fn lay_stone(&mut self, who: usize, bench: Vec2) {
        if self.outings.been(who, bench) {
            return;
        }
        match self.outings.cairns.iter_mut().find(|c| c.by.distance(bench) < 1.0) {
            Some(cairn) => cairn.stones.push(who),
            None => self.outings.cairns.push(Cairn { by: bench, stones: vec![who] }),
        }
    }
}
