// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The job boards: what is pinned up on them and where each card hangs.
//!
//! A card is up for every regular load that is out (`runs.rs`) and for every
//! errand with a `sign` that nobody has seen to yet. Once one of those is
//! done, whoever it was for pins their thanks on the same nail. Each job has
//! a nail of its own, so a card is always found where it was last time.

use crate::game::Game;
use crate::inspect::{Card, cap, item_now, metres};
use crate::island::{SLIP_EAST, SLIP_WEST, Town};
use crate::people::Stage;
use crate::world::{Look, Obstacle, World};
use glam::{Vec2, Vec3, Vec3Swizzles};

/// How big a card is, m, and the bare plank left round it.
pub const CARD: Vec2 = Vec2::new(0.886, 0.648);
const GAP: Vec2 = Vec2::new(0.04, 0.13);
const ROWS: usize = 2;
/// Kept clear at the right-hand end for the slate.
pub const SLATE: f32 = 0.27;
/// From the ground to the middle of the top row.
const TOP: f32 = 1.83;

/// Something wanting carrying, by its place in the game's own lists.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Job {
    Run(usize),
    Errand(usize),
    /// Which of the public works, and which load for it.
    Timber(usize, usize),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pinned {
    /// It wants carrying.
    Wanted,
    /// It got there, and this is to say so.
    Thanks,
}

/// What getting a load from one place to another by road involves.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Trip {
    pub metres: f32,
    /// The highest point above where it starts, m.
    pub climb: f32,
    pub ferry: bool,
    /// Some of it lies under the sea for most of the day.
    pub tide: bool,
}

/// A climb worth mentioning, m.
pub const STEEP: f32 = 80.0;

/// Which side of the water a spot is on.
fn east(p: Vec2) -> bool {
    p.x > 4500.0
}

impl Trip {
    pub fn between(world: &World, from: Vec2, to: Vec2) -> Trip {
        let ferry = east(from) != east(to);
        let legs = if ferry {
            let (here, there) = if east(from) { (SLIP_EAST, SLIP_WEST) } else { (SLIP_WEST, SLIP_EAST) };
            vec![(from, here), (there, to)]
        } else {
            vec![(from, to)]
        };
        let start = world.height(from.x, from.y);
        let mut trip = Trip { metres: 0.0, climb: 0.0, ferry, tide: false };
        for (a, b) in legs {
            let mut last = a;
            for p in world.route(a, b) {
                trip.metres += last.distance(p);
                last = p;
                let height = world.height(p.x, p.y);
                // The slips themselves run down into the water.
                let slip = p.distance(SLIP_WEST).min(p.distance(SLIP_EAST)) < 60.0;
                trip.tide |= !slip && height < world.high_water(p.x, p.y) - 0.3;
                trip.climb = trip.climb.max(height - start);
            }
        }
        trip
    }
}

/// Room on a board for this many cards.
pub fn room(town: Town) -> usize {
    town.columns() * ROWS
}

/// Half the width of a board, m.
pub fn half_width(town: Town) -> f32 {
    (town.columns() as f32 * (CARD.x + GAP.x) + GAP.x + SLATE) * 0.5
}

/// Where a nail's card hangs in the board's own frame, x along it, z out.
pub fn hangs(world: &World, ob: &Obstacle, nail: usize) -> Vec3 {
    let floor = world.height(ob.centre.x, ob.centre.z) - ob.centre.y;
    let across = Town::numbered(ob.tint).columns();
    let (col, row) = ((nail % across) as f32, (nail / across) as f32);
    Vec3::new(-ob.half.x + GAP.x + CARD.x * 0.5 + col * (CARD.x + GAP.x), floor + TOP - row * (CARD.y + GAP.y), 0.035)
}

impl Game {
    /// What every nail on a settlement's board is for, whether or not anything
    /// is on it: all that comes from round there or is wanted there.
    pub fn nails(&self, town: Town) -> Vec<Job> {
        let touches = |a: Vec3, b: Vec2| Town::at(a.xz()) == town || Town::at(b) == town;
        let runs = self.runs.all.iter().enumerate().filter(|(_, r)| touches(r.route.out.at, r.route.into.at.xz())).map(|(k, _)| Job::Run(k));
        let errands = self.errands.iter().enumerate().filter(|(_, e)| e.sign.is_some() && touches(self.items[e.item].home.0, e.destination())).map(|(k, _)| Job::Errand(k));
        // Nobody lives at the site to read a board, so it is up where it lies.
        let timber = self.works.posted().filter(|&(w, k)| Town::at(self.works.all[w].site().loads[k].at) == town);
        runs.chain(errands).chain(timber.map(|(w, k)| Job::Timber(w, k))).collect()
    }

    pub fn pinned(&self, job: Job) -> Option<Pinned> {
        match job {
            Job::Run(k) => self.runs.all.get(k)?.packed.then_some(Pinned::Wanted),
            Job::Errand(k) => match self.errands.get(k)? {
                e if e.stage == Stage::Done => Some(Pinned::Thanks),
                e if e.stage == Stage::Waiting && e.delivered.is_none() => Some(Pinned::Wanted),
                _ => None,
            },
            Job::Timber(w, k) => self.works.all.get(w)?.came[k].is_none().then_some(Pinned::Wanted),
        }
    }

    /// The thing that wants carrying.
    pub fn job_item(&self, job: Job) -> usize {
        match job {
            Job::Run(k) => self.runs.all[k].item,
            Job::Errand(k) => self.errands[k].item,
            Job::Timber(w, k) => crate::island::tagged(&self.items, self.works.all[w].site().loads[k].tag).unwrap_or(0),
        }
    }

    pub fn trip(&self, job: Job) -> Trip {
        let (cell, from, to) = match job {
            Job::Run(k) => {
                let r = &self.runs.all[k];
                (&r.trip, r.route.out.at, r.route.into.at.xz())
            }
            Job::Errand(k) => {
                let e = &self.errands[k];
                (&e.trip, self.items[e.item].home.0, e.destination())
            }
            Job::Timber(w, k) => return self.works.trip(&self.world, w, k),
        };
        *cell.get_or_init(|| Trip::between(&self.world, from.xz(), to))
    }

    /// How a board reads from end to end, a line to a card.
    pub fn board_lines(&self, town: Town) -> Vec<String> {
        self.nails(town)
            .into_iter()
            .filter(|&job| self.pinned(job) == Some(Pinned::Wanted))
            .map(|job| {
                let (what, to) = match job {
                    Job::Run(k) => (self.runs.all[k].route.load, self.runs.all[k].route.to),
                    Job::Errand(k) => (bare(self.errands[k].what), self.errands[k].who),
                    Job::Timber(..) => ("bridge timber", self.road_mender().unwrap_or(0)),
                };
                let yours = if self.aboard(self.job_item(job)) { ", aboard" } else { "" };
                format!("{} for {}, {}{yours}", cap(what), self.people[to].name, metres(self.trip(job).metres))
            })
            .collect()
    }
}

/// What something is called without its article.
pub fn bare(what: &str) -> &str {
    what.trim_start_matches("an ").trim_start_matches("a ")
}

/// The job a nail on this board is for.
pub fn job(game: &Game, board: usize, nail: usize) -> Option<Job> {
    let ob = game.world.obstacles.get(board).filter(|o| o.look == Look::JobBoard)?;
    game.nails(Town::numbered(ob.tint)).get(nail).copied()
}

/// The middle of a card that is up, for whoever is looking at it.
pub(crate) fn at(game: &Game, board: usize, nail: usize) -> Option<Vec3> {
    game.pinned(job(game, board, nail)?)?;
    let ob = &game.world.obstacles[board];
    Some(ob.centre + ob.dir_to_world(hangs(&game.world, ob, nail)))
}

/// How far, how heavy and what is in the way, in as few lines as it takes.
fn trip_lines(game: &Game, job: Job) -> Vec<String> {
    let trip = game.trip(job);
    let climb = if trip.climb > STEEP { format!(", with {:.0} m of climb", trip.climb) } else { String::new() };
    let mut lines = vec![
        format!("{} by road{climb}. It weighs {:.1} kg.", metres(trip.metres), game.items[game.job_item(job)].mass),
        format!("It pays {} into the stores book at the depot.", game.pay(job)),
    ];
    if trip.ferry {
        lines.push(format!("Over on the ferry. Next away {}.", crate::ferry::hhmm(game.ferry.next.1)));
    }
    if trip.tide {
        lines.push(format!("Over the sands. {}", game.strand_line()));
    }
    lines
}

pub(crate) fn card(game: &Game, board: usize, nail: usize, card: &mut Card) {
    let Some(job) = job(game, board, nail) else { return };
    match (job, game.pinned(job)) {
        (_, None) => {
            card.title = "A bare nail".into();
            card.kind = "The card that hung here has come down".into();
        }
        (Job::Errand(k), Some(Pinned::Thanks)) => {
            let e = &game.errands[k];
            card.title = "A thank-you".into();
            card.kind = format!("From {}, for the {}", game.people[e.who].name, bare(e.what));
            card.now.push(e.notes[Stage::Done as usize].into());
        }
        (Job::Errand(k), _) => {
            let e = &game.errands[k];
            card.title = cap(bare(e.what));
            card.kind = format!("For {}, {}", game.people[e.who].name, e.place);
            card.now.push(item_now(game, e.item));
            card.now.extend(trip_lines(game, job));
            card.about.push(e.notes[Stage::Waiting as usize].into());
        }
        (Job::Timber(w, k), _) => {
            crate::works::job_card(game, w, k, card);
            card.now.extend(trip_lines(game, job));
        }
        (Job::Run(k), _) => {
            let r = &game.runs.all[k];
            card.title = cap(r.route.load);
            card.kind = format!("For {}, {}", game.people[r.route.to].name, r.route.drop);
            card.now.push(if game.run_taken(r) { item_now(game, r.item) } else { format!("It is {}.", r.route.pick) });
            card.now.extend(trip_lines(game, job));
            card.now.push(if r.store > 0.05 { "They are nearly out of it." } else { "They have none left." }.into());
            card.about.push(r.route.use_line.into());
        }
    }
}
