// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Tango TV. The set by the depot yard shows snow until Renn has the part for
//! the dish on the shoulder (`island/errands/relay.rs`), and after that a
//! round of bulletins. Everything on them is so: the weather is the weather
//! to come, the boat is the next one, and what is lost is lying there.
//! The neighbours come out to look when the picture first comes back, and
//! again for the evening bulletin.

use crate::game::Game;
use crate::inspect::Card;
use crate::island::{self, Town};
use crate::people::{Act, Spot, Stage, heading_to};
use crate::tide;
use crate::world::{Look, World};
use glam::{Vec2, Vec3, Vec3Swizzles};

/// How long each bulletin stays up, island seconds.
const SLOT: f64 = 360.0;
/// How long the picture coming back is worth standing out in the street for, s.
const NOVELTY: f64 = 3.0 * 3600.0;
/// The bulletin people come out for, island minutes, and the hours anybody
/// would come out at all.
const EVENING: std::ops::Range<f32> = 1050.0..1140.0;
const WAKING: std::ops::Range<f32> = 420.0..1290.0;
/// How far somebody lives who would walk over for it, m.
const NEAR: f32 = 130.0;
/// Where they stand, across and out from the screen, m: to either side, with
/// a way left down the middle for something low to see it from, or drive up.
const PLACES: [Vec2; 6] = [Vec2::new(-1.4, 1.8), Vec2::new(1.4, 1.8), Vec2::new(-1.5, 3.1), Vec2::new(1.5, 3.1), Vec2::new(-2.5, 2.5), Vec2::new(2.5, 2.5)];

/// What is on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Showing {
    /// Nothing is coming in.
    Snow,
    /// The station's own card, with the time on it.
    Card,
    Weather,
    Tides,
    Boat,
    /// Something nobody has brought in yet: which errand's.
    Lost(usize),
}

/// The set, where the island has one.
pub fn find(world: &World) -> Option<usize> {
    world.obstacles.iter().position(|o| o.look == Look::Telly)
}

/// The places to stand and watch it from.
fn places(world: &World, set: usize) -> [Spot; PLACES.len()] {
    let ob = &world.obstacles[set];
    PLACES.map(|p| {
        let out = ob.dir_to_world(Vec3::new(p.x, 0.0, p.y)).xz();
        Spot { at: ob.centre.xz() + out, face: heading_to(-out), act: Act::Stand }
    })
}

/// Is this one of the places people watch it from?
pub(crate) fn before(at: Vec2) -> bool {
    at.distance(island::TELLY) < 4.0
}

fn hour(clock: f64) -> String {
    crate::ferry::hhmm((clock.rem_euclid(86_400.0) / 60.0) as f32)
}

impl Game {
    /// Since when there has been a picture, if there is one.
    pub fn on_air(&self) -> Option<f64> {
        let e = self.errands.get(island::RELAY_ERRAND)?;
        (e.stage == Stage::Done).then(|| e.finished.unwrap_or(0.0))
    }

    pub fn showing(&self) -> Showing {
        let Some(since) = self.on_air() else { return Showing::Snow };
        let lost: Vec<usize> = (0..self.errands.len()).filter(|&e| self.errands[e].find && !self.errands[e].known && self.errands[e].stage == Stage::Waiting).collect();
        let turn = ((self.clock - since).max(0.0) / SLOT) as usize;
        match turn % 5 {
            0 => Showing::Card,
            1 => Showing::Weather,
            2 if !lost.is_empty() => Showing::Lost(lost[turn / 5 % lost.len()]),
            3 => Showing::Tides,
            _ => Showing::Boat,
        }
    }

    /// The heading and the lines of whatever is on, short enough for a
    /// screen `LETTERS` across.
    pub fn bulletin(&self) -> (&'static str, Vec<String>) {
        match self.showing() {
            Showing::Snow => ("No signal", Vec::new()),
            Showing::Card => ("Tango TV", vec![hour(self.clock), "Good to see you".into()]),
            Showing::Weather => {
                let word = |clock: f64, at: Vec2| {
                    let sky = self.weather.at(clock, at, self.world.height(at.x, at.y).max(0.0));
                    match sky.word() {
                        Some("HEAVY RAIN") => "Pouring",
                        Some("RAIN") => "Rain",
                        Some(_) => "Fog",
                        None if sky.cover > 0.6 => "Cloud",
                        None => "Fair",
                    }
                };
                let later = self.clock + 3.0 * 3600.0;
                let mut lines = vec![format!("     Now     {}", hour(later))];
                for (name, at) in [("Bay", island::START), ("Hill", island::RELAY), ("East", island::RAMSFOLD)] {
                    lines.push(format!("{name:<5}{:<8}{}", word(self.clock, at), word(later, at)));
                }
                ("Weather", lines)
            }
            Showing::Tides => {
                let (from, to) = tide::bare(self.clock, crate::world::STRAND_CROWN);
                ("Tern Holm road", vec!["Sands bare".into(), format!("{} to {}", hour(from), hour(to))])
            }
            Showing::Boat => {
                let minute = self.minute_of_day();
                let at = |east| crate::ferry::hhmm(crate::ferry::next_from(east, minute));
                ("Next boat", vec![format!("Narrows   {}", at(false)), format!("Ramsfold  {}", at(true))])
            }
            Showing::Lost(e) => {
                let e = &self.errands[e];
                let at = self.items[e.item].pos.xz();
                let near = self.world.places.iter().min_by(|a, b| a.pos.distance(at).total_cmp(&b.pos.distance(at)));
                let mut lines = vec![crate::board::bare(e.what).to_string()];
                lines.extend(near.map(|p| format!("By {}", p.name)));
                ("Lost and found", lines)
            }
        }
    }

    /// Who comes out to stand in front of it, and where.
    pub(crate) fn plan_telly(&mut self) {
        let Some(since) = self.on_air() else { return };
        let minute = self.minute_of_day();
        let fresh = self.clock - since < NOVELTY;
        if !(EVENING.contains(&minute) || fresh && WAKING.contains(&minute)) {
            return;
        }
        let world = self.world.clone();
        let Some(set) = find(&world) else { return };
        let at = world.obstacles[set].centre.xz();
        if self.sky_at(at).rain > crate::weather::SHELTER {
            return;
        }
        // Nearest neighbours first, by where they live, which does not
        // change while they walk over.
        let mut keen: Vec<(f32, usize)> = Vec::new();
        for (i, q) in self.people.iter().enumerate() {
            let home = q.door.distance(at);
            let free = self.tasks.get(i).is_some_and(|t| t.is_none()) && self.sore.get(i).is_none_or(|s| s.is_none());
            let about = home < NEAR && Town::at(q.at()) == Town::Saltgrass && q.spare() && !q.sheltering && !q.shopping_now(minute);
            if free && about && !self.errands.iter().any(|e| e.who == i && e.stage == Stage::Working) {
                keen.push((home, i));
            }
        }
        keen.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        keen.truncate(PLACES.len());
        let mut left = places(&world, set).to_vec();
        // Whoever has a place keeps it.
        keen.retain(|&(_, i)| {
            let theirs = self.people[i].bound_for().and_then(|(to, _)| left.iter().position(|s| s.at.distance(to) < 0.05));
            if let Some(k) = theirs {
                self.tasks[i] = Some((left.remove(k), true));
            }
            theirs.is_none()
        });
        for ((_, i), spot) in keen.into_iter().zip(left) {
            self.tasks[i] = Some((spot, true));
        }
    }
}

/// How many letters go across the screen.
pub const LETTERS: usize = 22;

/// What somebody who has come out to it is about.
pub fn line(game: &Game, who: usize) -> Option<&'static str> {
    game.on_air()?;
    let set = find(&game.world)?;
    let (at, _) = game.people[who].bound_for()?;
    places(&game.world, set).iter().any(|s| s.at.distance(at) < 0.05).then_some(())?;
    Some(if game.people[who].at().distance(at) < 1.0 { "watching Tango TV" } else { "off to see what is on Tango TV" })
}

pub(crate) fn set_card(game: &Game, card: &mut Card) {
    card.title = "The village set".into();
    card.kind = "A television on a crate, for whoever is passing".into();
    if game.on_air().is_none() {
        card.now.push("Snow. The dish on the shoulder has lost the picture.".into());
        if let Some(e) = game.errands.get(island::RELAY_ERRAND).filter(|e| e.stage == Stage::Waiting) {
            card.now.push(format!("{} is up there with the back off it, waiting for a part.", game.people[e.who].name));
        }
        return;
    }
    let (title, lines) = game.bulletin();
    card.now.push(format!("On now: {title}."));
    card.now.extend(lines.iter().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")));
}

pub(crate) fn dish_card(game: &Game, card: &mut Card) {
    card.title = "The Tango TV dish".into();
    card.kind = "It looks up at the mast on Windy Saddle".into();
    card.now.push(if game.on_air().is_some() { "The picture is going down to every set in Saltgrass.".into() } else { "Its lamp is out, and every set in Saltgrass shows snow.".into() });
}
