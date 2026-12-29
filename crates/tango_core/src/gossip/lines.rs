// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How a conversation reads: a picture or two from across the street, and
//! the words for anybody who has stopped to listen. Both are worked out from
//! the subject when they are wanted, so they are true when they are said.

use super::{BESIDE, Take, Topic, draw, party, take};
use crate::bot;
use crate::cargo::ItemKind;
use crate::game::Game;
use crate::icon::Icon;
use crate::inspect::{cap, compass, thing, whereabouts};
use crate::island;
use crate::ledger::{Deed, Entry};
use crate::people::pantry::{LINE, Word};
use crate::people::{Doing, Talk};
use crate::runs::SHORT;
use crate::walls;
use glam::Vec3Swizzles;

/// What people here call the player's rover.
const ROVER: &str = "that little cooler";

/// Something said to the rover and nobody else.
pub struct Aside {
    pub words: String,
    pub icons: Vec<Icon>,
    /// Seconds it has been up, and how long it stays.
    pub t: f32,
    pub lasts: f32,
    /// It wants a yes or a no.
    pub asks: bool,
    /// It puts somewhere on the map.
    pub noted: bool,
}

impl Game {
    fn saying(&self, i: usize) -> Option<(Talk, Topic)> {
        let talk = self.people.get(i)?.talk.filter(|t| t.speaking())?;
        Some((talk, talk.topic()?))
    }

    /// What somebody is saying this moment to the rover itself.
    pub fn aside(&self, i: usize) -> Option<Aside> {
        if let Some((pay, t, lasts)) = self.telling(i) {
            return Some(Aside { words: format!("That's {pay} in the stores book for you."), icons: vec![Icon::Depot, Icon::Heart], t, lasts, asks: false, noted: false });
        }
        let p = self.people.get(i)?;
        let (Doing::Asking(t), Some(word)) = (p.doing, p.word) else { return None };
        if t == 0.0 {
            return None;
        }
        let name = |p: usize| self.people.get(p).map_or("somebody", |p| p.name);
        let first = t < LINE;
        let (words, icons) = match word {
            Word::Quiz(_) if first => ("Somebody's been at my pie.".to_string(), vec![Icon::Pie, Icon::Exclaim]),
            Word::Quiz(thief) => (format!("You're about at all hours. Was it {}?", name(thief)), vec![Icon::Pie, Icon::Question]),
            Word::Answered(_, true) => ("No? Mice, then. Big ones.".into(), vec![Icon::Pie, Icon::Question]),
            Word::Answered(_, false) => ("I knew it!".into(), vec![Icon::Pie, Icon::Bang]),
            Word::Thanks(baker) if first => (format!("You never told {}. Good machine.", name(baker)), vec![Icon::Pie, Icon::Heart]),
            Word::Thanks(_) if p.point.is_some() => ("Go and look over there some time. You'll like it.".into(), vec![Icon::Peak]),
            Word::Thanks(_) => return None,
            Word::Sore(baker) => (format!("You told {}!", name(baker)), vec![Icon::Pie, Icon::Bang]),
        };
        // The question stays up until it is answered.
        let asks = matches!(word, Word::Quiz(_)) && !first;
        let (t, lasts) = if asks { (t - LINE, f32::MAX) } else { (t % LINE, LINE) };
        Some(Aside { words, icons, t, lasts, asks, noted: p.point.is_some() })
    }

    /// What somebody is saying this moment, in pictures.
    pub fn pictures(&self, i: usize) -> Vec<Icon> {
        if let Some((_, tale)) = self.voice(i) {
            return self.tale_pictures(tale);
        }
        if let Some(aside) = self.aside(i) {
            return aside.icons;
        }
        let Some((talk, topic)) = self.saying(i) else { return Vec::new() };
        let object = |e: usize| match self.items[self.errands[e].item].kind {
            ItemKind::Lamp => Icon::Lamp,
            ItemKind::Paddle => Icon::Boat,
            _ => Icon::Parcel,
        };
        match (talk.beat(), topic) {
            (0, Topic::News(e)) => self.news_pictures(&e.deed),
            (1, Topic::News(e)) => vec![match take(&e.deed) {
                Some(Take::Funny) => Icon::Laugh,
                Some(Take::Good) => Icon::Heart,
                _ => Icon::Exclaim,
            }],
            (0 | 2, Topic::Place(j)) => vec![self.place_icon(j)],
            (0, Topic::Lost(e, _)) => vec![object(e), Icon::Question],
            (2, Topic::Lost(e, j)) => vec![object(e), self.place_icon(j)],
            (0, Topic::Wrack(..)) => vec![Icon::Water, Icon::Parcel],
            (2, Topic::Wrack(_, j)) => vec![self.place_icon(j)],
            (0, Topic::Load(r)) => self.runs.all[r].route.icons.to_vec(),
            (2, Topic::Load(r)) if self.aboard(self.runs.all[r].item) => vec![Icon::Rover, self.runs.all[r].route.icons[1]],
            (0, Topic::Wants(e)) => vec![object(e), Icon::Question],
            (2, Topic::Wants(e)) if self.aboard(self.errands[e].item) => vec![Icon::Rover, object(e)],
            (0, Topic::Cold(_)) => vec![Icon::Timber, Icon::Question],
            (2, Topic::Cold(_)) => vec![Icon::Timber, Icon::Flame],
            (0 | 2, Topic::Rain(_)) => vec![Icon::Rain],
            (0 | 2, Topic::Fair) => vec![Icon::Sun],
            (1, Topic::Load(_) | Topic::Wants(_) | Topic::Lost(..)) => vec![Icon::Question],
            _ => Vec::new(),
        }
    }

    pub(super) fn news_pictures(&self, deed: &Deed) -> Vec<Icon> {
        match *deed {
            Deed::Tipped => vec![Icon::Over],
            Deed::Knock(_) | Deed::Bumped(_) | Deed::Floored(_) => vec![Icon::Rover, Icon::Bang],
            Deed::Flooded => vec![Icon::Rover, Icon::Water],
            Deed::Fell(..) => vec![Icon::Rover, Icon::Parcel, Icon::Bang],
            Deed::Righted(_) | Deed::Pushed(_) => vec![Icon::Rover, Icon::Heart],
            Deed::Charged(_) => vec![Icon::Rover, Icon::Bolt],
            Deed::SetUp(_) => vec![Icon::Over, Icon::Heart],
            Deed::Finished(_) => vec![Icon::Parcel, Icon::Heart],
            Deed::Launched(_) => vec![Icon::Boat, Icon::Heart],
            Deed::Supplied(_, item) => vec![Icon::Rover, self.runs.of(item).map_or(Icon::Parcel, |r| r.route.icons[1])],
            Deed::Broke(..) | Deed::BotBroke(..) => vec![Icon::Rover, Icon::Hole],
            Deed::Herded(_) => vec![Icon::Rover, Icon::Sheep],
            Deed::StoneFell(_) => vec![Icon::Rock, Icon::Exclaim],
            Deed::StoneCleared(_) => vec![Icon::Rover, Icon::Rock],
            Deed::SpringFreed => vec![Icon::Rover, Icon::Water, Icon::Heart],
            Deed::SpringStopped => vec![Icon::Water, Icon::Exclaim],
            Deed::Dislodged(_) => vec![Icon::Rover, Icon::Bang],
            Deed::BroughtWrack(..) => vec![Icon::Rover, Icon::Heart],
            Deed::BroughtWood(_) => vec![Icon::Rover, Icon::Timber, Icon::Flame],
            Deed::WhaleWhole(_) => vec![Icon::Water, Icon::Heart],
            Deed::ToldOn(..) => vec![Icon::Pie, Icon::Exclaim],
            Deed::Cradle(_) => vec![Icon::Jetty, Icon::Bolt],
            _ => vec![Icon::Exclaim],
        }
    }

    fn place_icon(&self, j: usize) -> Icon {
        use crate::world::PlaceKind::*;
        let place = &self.world.places[j];
        match (place.name, place.kind) {
            (island::JETTY, _) => Icon::Jetty,
            (island::WEST_SLIP | island::EAST_SLIP, _) => Icon::Boat,
            (island::LAMP_ROOMS, _) => Icon::Lamp,
            ("Windy Saddle", _) => Icon::Mast,
            (_, Depot) => Icon::Depot,
            (_, Village) => Icon::Sheep,
            (_, Lookout | Summit | Ruin) => Icon::Peak,
            (_, Shore | Water) => Icon::Water,
            (_, Shelter) => Icon::Hut,
        }
    }

    /// What somebody is saying this moment, in words.
    pub fn words(&self, i: usize) -> Option<String> {
        if let Some((teller, tale)) = self.voice(i) {
            return self.tale_words(teller, tale);
        }
        if let Some(aside) = self.aside(i) {
            return Some(aside.words);
        }
        let (talk, topic) = self.saying(i)?;
        let k = talk.with;
        let name = |p: usize| self.people.get(p).map_or("somebody", |p| p.name);
        let hour = (self.clock / 3600.0) as u32;
        let one_of = |lines: &[&str]| lines[(draw(i, k, 0.0, talk.round() + hour) * lines.len() as f32) as usize].to_string();
        // Over there if an arm is out to say where, and by the compass if not.
        let away = |j: usize| {
            let (here, there) = (self.people[i].at(), self.world.places[j].pos);
            let d = here.distance(there);
            let way = if talk.look.is_some() { "Over that way".to_string() } else { format!("{} of here", cap(compass(here, there))) };
            if d < 950.0 { format!("{way}, {:.0} metres or so.", (d / 100.0).round().max(1.0) * 100.0) } else { format!("{way}, {:.1} km or so.", d / 1000.0) }
        };
        let lying = |item: usize| if self.aboard(item) { format!("{} has it!", cap(ROVER)) } else { format!("It's {}.", whereabouts(self, self.items[item].pos.xz())) };
        Some(match (talk.beat(), topic) {
            (0, Topic::News(e)) => self.headline(i, k, &e.deed)?,
            (1, Topic::News(e)) if party(self, &e.deed) == Some(i) => "Don't I know it.".into(),
            (1, Topic::News(e)) => match take(&e.deed)? {
                Take::Funny => one_of(&["It never!", "Go on, really?", "Oh, no."]),
                Take::Good => one_of(&["Good.", "Well, that's something.", "I'm glad."]),
                Take::Bad => one_of(&["Any harm done?", "That's no good.", "Oh dear."]),
            },
            (2, Topic::News(e)) => self.source(i, &e),
            (_, Topic::News(e)) => match take(&e.deed)? {
                Take::Funny => one_of(&["Wish I'd seen that.", "Poor thing.", "Every time."]),
                Take::Good => one_of(&["I'll tell the others.", "About time."]),
                Take::Bad => one_of(&["I'll keep an eye out.", "Thanks for saying."]),
            },
            (0, Topic::Place(j)) => about_place(self.world.places[j].name),
            (1, Topic::Place(_)) => one_of(&["Not been in ages.", "Far to go, though.", "Which way is best?"]),
            (2, Topic::Place(j)) => away(j),
            (_, Topic::Place(_)) => one_of(&["One of these days.", "We should go."]),
            (0, Topic::Lost(e, j)) => format!("There's {} lying out at {}.", self.errands[e].what, self.world.places[j].name),
            (1, Topic::Lost(..)) => "Whose is it?".into(),
            (2, Topic::Lost(_, j)) => away(j),
            (_, Topic::Lost(..)) => "Somebody ought to fetch it.".into(),
            (0, Topic::Wrack(item, j)) => {
                let what = match self.items[item].kind {
                    ItemKind::Bottle => "a bottle with a note in it",
                    ItemKind::Buoy => "a stray buoy",
                    _ => "a good length of driftwood",
                };
                format!("There's {what} washed up at {}.", self.world.places[j].name)
            }
            (1, Topic::Wrack(..)) if self.drift.who == Some(i) => "I could do with that.".into(),
            (1, Topic::Wrack(..)) => format!("{} would want it for her whale.", crate::drift::EDDA),
            (2, Topic::Wrack(_, j)) => away(j),
            (_, Topic::Wrack(..)) => one_of(&["It's a long way to carry it.", "The sea'll have it back if nobody goes."]),
            (0, Topic::Load(r)) => {
                let run = &self.runs.all[r];
                let (to, load) = (run.route.to, run.route.load);
                match (to, run.store < SHORT) {
                    (to, true) if to == i => format!("I'm nearly out of {load}."),
                    (to, false) if to == i => format!("There's {load} coming to me."),
                    (to, true) if to == k => format!("You must be nearly out of {load}."),
                    (to, false) if to == k => format!("There's {load} waiting to go to you."),
                    (to, true) => format!("{} is nearly out of {load}.", name(to)),
                    (to, false) => format!("There's {load} waiting to go to {}.", name(to)),
                }
            }
            (1, Topic::Load(_)) => "Where's it got to?".into(),
            (2, Topic::Load(r)) => {
                let run = &self.runs.all[r];
                if self.run_taken(run) { lying(run.item) } else { format!("It's {}.", run.route.pick) }
            }
            (0, Topic::Wants(e)) if self.errands[e].who == i => format!("I'm still waiting for {}.", self.errands[e].what),
            (0, Topic::Wants(e)) => format!("{} is still waiting for {}.", name(self.errands[e].who), self.errands[e].what),
            (1, Topic::Wants(_)) => "Did it ever come in?".into(),
            (2, Topic::Wants(e)) => lying(self.errands[e].item),
            (_, Topic::Load(_) | Topic::Wants(_)) => one_of(&["Somebody ought to take it.", "It'll get there."]),
            (0, Topic::Cold(p)) => {
                let (house, out) = (self.hearths.piles[p].house, self.hearths.piles[p].wood <= 0.0);
                let state = if out { "out of firewood" } else { "nearly out of firewood" };
                match self.keeps_fire(p)? {
                    _ if self.people[i].house == Some(house) => format!("We're {state}."),
                    _ if self.people[k].house == Some(house) => format!("I hear you're {state}."),
                    who => format!("{} is {state}.", name(who)),
                }
            }
            (1, Topic::Cold(_)) => one_of(&["It goes fast in the wet.", "Already?"]),
            (2, Topic::Cold(_)) => "There's always the village fire.".into(),
            (_, Topic::Cold(_)) => one_of(&["Somebody'll have a bundle to spare.", "There's split wood at the depot."]),
            (0, Topic::Rain(1)) => "Rain within the hour.".into(),
            (0, Topic::Rain(h)) => format!("Rain in {h} hours, I'd say."),
            (1, Topic::Rain(_)) => one_of(&["Just when it was nice.", "It always does."]),
            (2, Topic::Rain(_)) if talk.look.is_some() => "It'll come from over there.".into(),
            (2, Topic::Rain(_)) => "You can smell it.".into(),
            (_, Topic::Rain(_)) => "Best get on, then.".into(),
            (0, Topic::Fair) => "Staying dry a while, by the look of it.".into(),
            (1, Topic::Fair) => "Don't say it out loud.".into(),
            (2, Topic::Fair) => "No rain on the way that I can see.".into(),
            (_, Topic::Fair) => "We'll see.".into(),
        })
    }

    /// News, the way `i` would put it to `k`.
    pub(super) fn headline(&self, i: usize, k: usize, deed: &Deed) -> Option<String> {
        let name = |p: usize| self.people.get(p).map_or("somebody", |p| p.name);
        // Somebody as the one doing a thing, and as the one it is done to.
        let does = |p: usize| if p == i { "I" } else if p == k { "You" } else { name(p) };
        let done = |p: usize| if p == i { "me" } else if p == k { "you" } else { name(p) };
        let load = |item: usize| self.runs.of(item).map_or("a load", |r| r.route.load);
        let wall = |h: usize| self.holes.get(h).map_or("a wall".to_string(), |h| walls::name(self, h.ob));
        let line = match *deed {
            Deed::Tipped => format!("{ROVER} went right over."),
            Deed::Knock(_) => format!("{ROVER} hit something, hard."),
            Deed::Bumped(p) => format!("{ROVER} ran into {}.", done(p)),
            Deed::Floored(p) => format!("{ROVER} knocked {} flat.", done(p)),
            Deed::Flooded => format!("{ROVER} drove into the water."),
            Deed::Fell(item, _) => format!("{ROVER} dropped {}.", thing(self, item)),
            Deed::Righted(p) => format!("{} stood {ROVER} back up.", does(p)),
            Deed::Pushed(p) => format!("{} had to push {ROVER} out.", does(p)),
            Deed::Charged(p) => format!("{} wound some charge into {ROVER}.", does(p)),
            Deed::SetUp(p) => format!("{} picked {} up off its side.", does(p), bot::NAME),
            Deed::Finished(e) => {
                let e = self.errands.get(e)?;
                format!("{} got {} at last.", does(e.who), e.what)
            }
            Deed::Launched(p) => format!("{} put the skiff back in the water.", does(p)),
            Deed::Supplied(p, item) => format!("{ROVER} brought {} {}.", done(p), load(item)),
            Deed::BroughtWrack(p, _) => format!("{ROVER} brought {} a piece for the whale.", done(p)),
            Deed::BroughtWood(p) => format!("{ROVER} brought {} some firewood.", done(p)),
            Deed::WhaleWhole(p) => format!("{} got the whale finished.", does(p)),
            Deed::Dislodged(_) => format!("{ROVER} knocked a bit off the whale."),
            Deed::Broke(h, _) => format!("{ROVER} went clean through {}.", wall(h)),
            Deed::BotBroke(h, _) => format!("{} went clean through {}.", bot::NAME, wall(h)),
            Deed::Herded(_) => format!("{ROVER} walked a stray sheep home."),
            Deed::StoneFell(_) => "There's a rock down on the road.".into(),
            Deed::StoneCleared(_) => format!("{ROVER} got a rock off the road."),
            Deed::SpringFreed => format!("{ROVER} got the hot water running up at Kettle Spring."),
            Deed::SpringStopped => "The hot water's stopped, up at Kettle Spring.".into(),
            Deed::ToldOn(p, q) => {
                let whose = if q == i { "my".into() } else if q == k { "your".into() } else { format!("{}'s", name(q)) };
                format!("{} got up in the night and ate {whose} pie.", does(p))
            }
            Deed::Cradle(_) => "The charger on the jetty is working again.".into(),
            _ => return None,
        };
        Some(cap(&line))
    }

    /// Where it was, and how they come to know.
    pub(super) fn source(&self, i: usize, e: &Entry) -> String {
        if let Deed::ToldOn(..) = e.deed {
            return format!("{} saw it all through the window.", cap(ROVER));
        }
        // Stood where it happened, nobody names the place.
        let near = self.people[i].at().distance(e.at.into()) < BESIDE;
        let place = if near { "just here".to_string() } else { whereabouts(self, e.at.into()) };
        let from = self.gossip.news.iter().find(|n| n.entry == *e).and_then(|n| n.knows.iter().find(|(w, _)| *w == i)).and_then(|(_, from)| *from);
        match from.and_then(|f| self.people.get(f)) {
            _ if party(self, &e.deed) == Some(i) => format!("It was {place}."),
            Some(f) => format!("{} told me. It was {place}.", f.name),
            None => format!("I saw it, {place}."),
        }
    }
}

fn about_place(name: &str) -> String {
    match name {
        island::JETTY => "You can see the whole village from the jetty end.",
        island::HUT => "Somebody keeps the stove laid at Halfway Hut.",
        "Windy Saddle" => "You can see both coasts from Windy Saddle.",
        "Cinder Strand" => "The sea leaves all sorts on Cinder Strand.",
        crate::drift::SANDS => "There's most of a whale on Wrack Sands. It's all driftwood.",
        "Lantern Point" => "The old signal mast still stands at Lantern Point.",
        "Mirror Tarn" => "Mirror Tarn's like glass when the wind drops.",
        island::KETTLE_SPRING => "Sanna has a towel for everybody, up at Kettle Spring.",
        "The Kettle" => "No road ever went up the Kettle.",
        "Ramsfold" => "You smell Ramsfold before you see it.",
        island::WORKS => "They've a welding bed at Ramsfold Works you could lay a boat on.",
        island::LAMP_ROOMS => "Kaede has salad under pink lamps, up at the Lamp Rooms.",
        island::WEST_SLIP | island::EAST_SLIP => return format!("I like watching the boat come in at {name}."),
        name => return format!("I keep meaning to go out to {name}."),
    }
    .into()
}
