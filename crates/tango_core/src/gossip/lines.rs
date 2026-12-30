// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How a conversation reads: a picture or two from across the street, and
//! the words for anybody who has stopped to listen. Both are worked out from
//! the subject when they are wanted, so they are true when they are said.

use super::news::{Deed, Take};
use super::{BESIDE, Entry, Topic, draw};
use crate::cargo::ItemKind;
use crate::game::Game;
use crate::icon::Icon;
use crate::island;
use crate::people::Talk;
use crate::walls;
use glam::{Vec2, Vec3Swizzles};

fn cap(text: &str) -> String {
    let mut out = text.to_string();
    if let Some(first) = out.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    out
}

fn metres(d: f32) -> String {
    if d < 950.0 { format!("{:.0} m", (d / 10.0).round().max(1.0) * 10.0) } else { format!("{:.1} km", d / 1000.0) }
}

/// Which way `to` lies from `from`, in words.
fn compass(from: Vec2, to: Vec2) -> &'static str {
    const POINTS: [&str; 8] = ["north", "north-east", "east", "south-east", "south", "south-west", "west", "north-west"];
    let d = to - from;
    let turn = d.x.atan2(-d.y).rem_euclid(std::f32::consts::TAU);
    POINTS[((turn / std::f32::consts::FRAC_PI_4).round() as usize) % 8]
}

/// Where a spot is, the way somebody would say it.
fn whereabouts(game: &Game, at: Vec2) -> String {
    let world = &game.world;
    if let Some(p) = world.places.iter().find(|p| p.pos.distance(at) < p.radius * 2.5) {
        return format!("at {}", p.name);
    }
    let road = world
        .roads
        .iter()
        .filter(|r| r.pts.iter().any(|p| p.xz().distance(at) < r.half_width + 8.0))
        .min_by(|a, b| a.half_width.total_cmp(&b.half_width));
    if let Some(r) = road {
        return format!("on the {}", r.name.trim_start_matches("the "));
    }
    match world.places.iter().min_by(|a, b| a.pos.distance(at).total_cmp(&b.pos.distance(at))) {
        Some(p) => format!("{} {} of {}", metres(p.pos.distance(at)), compass(p.pos, at), p.name),
        None => "out on the open ground".into(),
    }
}

/// What people here call the player's rover.
const ROVER: &str = "that little rover";

impl Game {
    fn saying(&self, i: usize) -> Option<(Talk, Topic)> {
        let talk = self.people.get(i)?.talk.filter(|t| t.speaking())?;
        Some((talk, talk.topic()?))
    }

    /// What somebody is saying this moment, in pictures.
    pub fn pictures(&self, i: usize) -> Vec<Icon> {
        if let Some((_, tale)) = self.voice(i) {
            return self.tale_pictures(tale);
        }
        let Some((talk, topic)) = self.saying(i) else { return Vec::new() };
        match (talk.beat(), topic) {
            (0, Topic::News(e)) => self.news_pictures(&e.deed),
            (1, Topic::News(e)) => vec![match e.deed.take() {
                Take::Funny => Icon::Laugh,
                Take::Good => Icon::Heart,
                Take::Bad => Icon::Exclaim,
            }],
            (0 | 2, Topic::Place(j)) => vec![self.place_icon(j)],
            (0, Topic::Wrack(..)) => vec![Icon::Water, Icon::Parcel],
            (2, Topic::Wrack(_, j)) => vec![self.place_icon(j)],
            (0, Topic::Cold(_)) => vec![Icon::Timber, Icon::Question],
            (2, Topic::Cold(_)) => vec![Icon::Timber, Icon::Flame],
            (0 | 2, Topic::Rain(_)) => vec![Icon::Rain],
            (0 | 2, Topic::Fair) => vec![Icon::Sun],
            _ => Vec::new(),
        }
    }

    pub(super) fn news_pictures(&self, deed: &Deed) -> Vec<Icon> {
        match *deed {
            Deed::Tipped => vec![Icon::Over],
            Deed::Knock(_) | Deed::Bumped(_) | Deed::Floored(_) => vec![Icon::Rover, Icon::Bang],
            Deed::Fell(..) => vec![Icon::Rover, Icon::Parcel, Icon::Bang],
            Deed::Righted(_) | Deed::Pushed(_) => vec![Icon::Rover, Icon::Heart],
            Deed::Broke(_) => vec![Icon::Rover, Icon::Hole],
            Deed::Herded => vec![Icon::Rover, Icon::Sheep],
            Deed::Fed => vec![Icon::Rover, Icon::Sheep, Icon::Heart],
            Deed::StoneFell(_) => vec![Icon::Rock, Icon::Exclaim],
            Deed::LidLanded => vec![Icon::Rover, Icon::Peak, Icon::Exclaim],
            Deed::StoneCleared(_) => vec![Icon::Rover, Icon::Rock],
            Deed::SpringFreed => vec![Icon::Rover, Icon::Water, Icon::Heart],
            Deed::SpringStopped => vec![Icon::Water, Icon::Exclaim],
            Deed::Dislodged => vec![Icon::Rover, Icon::Bang],
            Deed::BroughtWrack(_) => vec![Icon::Rover, Icon::Heart],
            Deed::BroughtWood(_) => vec![Icon::Rover, Icon::Timber, Icon::Flame],
            Deed::BroughtTimber(_) => vec![Icon::Rover, Icon::Timber],
            Deed::BuiltBridge(..) => vec![Icon::Timber, Icon::Water, Icon::Heart],
            Deed::WhaleWhole(_) => vec![Icon::Water, Icon::Heart],
            Deed::Cradle => vec![Icon::Jetty, Icon::Bolt],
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
        Some(match (talk.beat(), topic) {
            (0, Topic::News(e)) => self.headline(i, k, &e.deed)?,
            (1, Topic::News(e)) if e.deed.party() == Some(i) => "Don't I know it.".into(),
            (1, Topic::News(e)) => match e.deed.take() {
                Take::Funny => one_of(&["It never!", "Go on, really?", "Oh, no."]),
                Take::Good => one_of(&["Good.", "Well, that's something.", "I'm glad."]),
                Take::Bad => one_of(&["Any harm done?", "That's no good.", "Oh dear."]),
            },
            (2, Topic::News(e)) => self.source(i, &e),
            (_, Topic::News(e)) => match e.deed.take() {
                Take::Funny => one_of(&["Wish I'd seen that.", "Poor thing.", "Every time."]),
                Take::Good => one_of(&["I'll tell the others.", "About time."]),
                Take::Bad => one_of(&["I'll keep an eye out.", "Thanks for saying."]),
            },
            (0, Topic::Place(j)) => about_place(self.world.places[j].name),
            (1, Topic::Place(_)) => one_of(&["Not been in ages.", "Far to go, though.", "Which way is best?"]),
            (2, Topic::Place(j)) => away(j),
            (_, Topic::Place(_)) => one_of(&["One of these days.", "We should go."]),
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
        let wall = |h: usize| self.holes.get(h).map_or("a wall".to_string(), |h| walls::name(self, h.ob));
        let line = match *deed {
            Deed::Tipped => format!("{ROVER} went right over."),
            Deed::Knock(_) => format!("{ROVER} hit something, hard."),
            Deed::Bumped(p) => format!("{ROVER} ran into {}.", done(p)),
            Deed::Floored(p) => format!("{ROVER} knocked {} flat.", done(p)),
            Deed::Fell(item, _) => format!("{ROVER} dropped {}.", self.items[item].kind.facts().called),
            Deed::Righted(p) => format!("{} stood {ROVER} back up.", does(p)),
            Deed::Pushed(p) => format!("{} had to push {ROVER} out.", does(p)),
            Deed::BroughtWrack(p) => format!("{ROVER} brought {} a piece for the whale.", done(p)),
            Deed::BroughtWood(p) => format!("{ROVER} brought {} some firewood.", done(p)),
            Deed::BroughtTimber(p) => format!("{ROVER} brought {} timber for the bridge.", done(p)),
            Deed::BuiltBridge(p, w) => format!("{} finished {}. You can walk right over.", does(p), crate::works::SITES.get(w)?.name),
            Deed::WhaleWhole(p) => format!("{} got the whale finished.", does(p)),
            Deed::Dislodged => format!("{ROVER} knocked a bit off the whale."),
            Deed::Broke(h) => format!("{ROVER} went clean through {}.", wall(h)),
            Deed::Herded => format!("{ROVER} walked a stray sheep home."),
            Deed::Fed => format!("{ROVER} brought the sheep their dinner."),
            Deed::LidLanded => format!("{ROVER} took the Lid off the Kettle."),
            Deed::StoneFell(_) => "There's a rock down on the road.".into(),
            Deed::StoneCleared(_) => format!("{ROVER} got a rock off the road."),
            Deed::SpringFreed => format!("{ROVER} got the hot water running up at Kettle Spring."),
            Deed::SpringStopped => "The hot water's stopped, up at Kettle Spring.".into(),
            Deed::Cradle => "The charger on the jetty is working again.".into(),
        };
        Some(cap(&line))
    }

    /// Where it was, and how they come to know.
    pub(super) fn source(&self, i: usize, e: &Entry) -> String {
        // Stood where it happened, nobody names the place.
        let near = self.people[i].at().distance(e.at.into()) < BESIDE;
        let place = if near { "just here".to_string() } else { whereabouts(self, e.at.into()) };
        let from = self.gossip.news.iter().find(|n| n.entry == *e).and_then(|n| n.knows.iter().find(|(w, _)| *w == i)).and_then(|(_, from)| *from);
        match from.and_then(|f| self.people.get(f)) {
            _ if e.deed.party() == Some(i) => format!("It was {place}."),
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
        island::kettle::KETTLE => "There's a lake up inside the Kettle. You'd never know from down here.",
        island::kettle::HANDLE => "Go up to the Handle by the road. Come down by the Spout, if you're in a hurry.",
        "Ramsfold" => "You smell Ramsfold before you see it.",
        island::WORKS => "You could park a boat in Ramsfold Works and still walk round it.",
        island::LAMP_ROOMS => "Kaede has salad under pink lamps, up at the Lamp Rooms.",
        island::WEST_SLIP | island::EAST_SLIP => return format!("I like watching the boat come in at {name}."),
        name => return format!("I keep meaning to go out to {name}."),
    }
    .into()
}
