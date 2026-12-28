// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Looking closely at somebody or something: what it is, how it stands
//! right now, and what has happened to it. Every line is read off the
//! game as it is and the ledger of what took place; nothing is kept here.

use crate::bot::{self, Leg};
use crate::cargo::ItemKind;
use crate::ferry;
use crate::flock;
use crate::game::Game;
use crate::island;
use crate::ledger::{Deed, Entry};
use crate::people::{Doing, Extra, Kind, Stage};
use crate::walls;
use crate::world::{Look, Obstacle, Surface};
use glam::{Vec2, Vec3, Vec3Swizzles};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Subject {
    /// The player's own rover.
    Rover,
    /// The depot's cooler.
    Bot,
    Person(usize),
    Item(usize),
    Sheep(usize),
    Ferry,
    /// Something standing on the ground: an index into the world's obstacles.
    Fixture(usize),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Card {
    pub title: String,
    /// What sort of thing it is.
    pub kind: String,
    /// How it stands right now.
    pub now: Vec<String>,
    /// What it is for, whose it is, what is known about it.
    pub about: Vec<String>,
    /// What has happened to it, newest first: when, what.
    pub past: Vec<(String, String)>,
    /// Older lines than those.
    pub earlier: usize,
}

/// Lines of the past a card shows.
const SHOWN: usize = 7;

pub fn stamp(t: f64) -> String {
    let minute = (t.rem_euclid(86_400.0) / 60.0) as u32;
    format!("DAY {} {:02}:{:02}", (t / 86_400.0) as u32, minute / 60, minute % 60)
}

pub(crate) fn cap(text: &str) -> String {
    let mut out = text.to_string();
    if let Some(first) = out.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    out
}

fn uncap(text: &str) -> String {
    let mut out = text.to_string();
    if let Some(first) = out.get_mut(..1) {
        first.make_ascii_lowercase();
    }
    out
}

fn metres(d: f32) -> String {
    if d < 950.0 { format!("{:.0} m", (d / 10.0).round().max(1.0) * 10.0) } else { format!("{:.1} km", d / 1000.0) }
}

/// Which way `to` lies from `from`, in words.
pub fn compass(from: Vec2, to: Vec2) -> &'static str {
    const POINTS: [&str; 8] = ["north", "north-east", "east", "south-east", "south", "south-west", "west", "north-west"];
    let d = to - from;
    let turn = d.x.atan2(-d.y).rem_euclid(std::f32::consts::TAU);
    POINTS[((turn / std::f32::consts::FRAC_PI_4).round() as usize) % 8]
}

/// Where a spot is, the way somebody would say it.
pub fn whereabouts(game: &Game, at: Vec2) -> String {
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

/// Somebody, as the rover knows them: by name once met, by looks before.
pub fn who(game: &Game, i: usize) -> String {
    let p = &game.people[i];
    if p.met {
        return p.name.to_string();
    }
    let body = match p.build.kind {
        Kind::Dragon => "a horned, long-tailed islander",
        Kind::Canine => "a brush-tailed islander",
        Kind::Bear => "a broad, round-eared islander",
        Kind::Hare => "a slight, long-eared islander",
    };
    let wearing = match p.build.extra {
        Extra::None => "",
        Extra::Cap(_) => " in a cap",
        Extra::Beanie(_) => " in a knitted hat",
        Extra::Apron(_) => " in an apron",
        Extra::Scarf(_) => " in a scarf",
    };
    format!("{body}{wearing}")
}

/// A loose thing, as the logbook would call it.
pub fn thing(game: &Game, i: usize) -> String {
    let errand = game.errands.iter().find(|e| e.item == i);
    match game.items[i].kind {
        ItemKind::Battery => "the jetty battery".into(),
        ItemKind::Parcel => match errand {
            Some(e) if game.people[e.who].met => format!("{}'s parcel", game.people[e.who].name),
            Some(e) => format!("the parcel of {}", e.what.trim_start_matches("a ").trim_start_matches("an ")),
            None => "a parcel".into(),
        },
        ItemKind::Tote => "the fish tote".into(),
        ItemKind::Float => "the glass float".into(),
        ItemKind::Lamp => "the signal lamp".into(),
        ItemKind::Paddle => "the paddle".into(),
        ItemKind::Tin => "a dinner tin".into(),
        ItemKind::Greens => "the crate of greens".into(),
        ItemKind::Boards => "a bundle of boards".into(),
    }
}

/// Whoever's door a building is, if anybody's.
pub fn tenant(game: &Game, ob: &Obstacle) -> Option<usize> {
    let step = ob.centre.xz() + ob.dir_to_world(Vec3::Z).xz() * (ob.half.z + 0.9);
    game.people.iter().position(|p| p.door.distance(step) < 0.6)
}

fn worth_a_look(look: Look) -> bool {
    matches!(
        look,
        Look::House | Look::Depot | Look::Bunker | Look::Charger | Look::JettyCharger | Look::Skiff | Look::Relay | Look::Signpost | Look::Timetable | Look::Engine | Look::Hut | Look::Mast | Look::Leanto | Look::Shed | Look::Gauge
    )
}

/// Where a subject is and roughly how big, if it is out where it can be seen.
pub fn place_of(game: &Game, s: Subject) -> Option<(Vec3, f32)> {
    match s {
        Subject::Rover => Some((game.rover.pos + Vec3::Y * 0.2, 0.45)),
        Subject::Bot => game.bot.as_ref().map(|b| (b.rover.pos + Vec3::Y * 0.2, 0.45)),
        Subject::Person(i) => game.people.get(i).filter(|p| p.outdoors()).map(|p| (p.pos + Vec3::Y * p.build.height * 0.55, p.build.height * 0.5)),
        Subject::Item(i) => game.items.get(i).map(|it| (it.pos, it.half.max_element() + 0.1)),
        Subject::Sheep(i) => game.flock.as_ref().and_then(|f| f.sheep.get(i)).map(|s| (s.pos + Vec3::Y * 0.4 * s.size, 0.55 * s.size)),
        Subject::Ferry => game.world.deck.as_ref().map(|d| {
            let c = d.centre();
            (Vec3::new(c.x, d.height + 1.0, c.y), 9.0)
        }),
        Subject::Fixture(k) => game.world.obstacles.get(k).map(|o| (o.centre, o.half.length().clamp(0.6, 6.0))),
    }
}

/// Everything worth looking closely at from where the eye is, the thing
/// nearest the middle of the view first.
pub fn rank(game: &Game, eye: Vec3, forward: Vec3, range: f32) -> Vec<Subject> {
    let mut all = vec![Subject::Rover, Subject::Bot, Subject::Ferry];
    all.extend((0..game.people.len()).map(Subject::Person));
    all.extend((0..game.items.len()).map(Subject::Item));
    all.extend((0..game.flock.as_ref().map_or(0, |f| f.sheep.len())).map(Subject::Sheep));
    all.extend(game.world.obstacles.iter().enumerate().filter(|(_, o)| worth_a_look(o.look) && o.centre.distance(eye) < range + 8.0).map(|(k, _)| Subject::Fixture(k)));
    let forward = forward.normalize_or_zero();
    let mut scored: Vec<(f32, Subject)> = all
        .into_iter()
        .filter_map(|s| {
            let (centre, radius) = place_of(game, s)?;
            let to = centre - eye;
            let far = to.length();
            if far - radius > range {
                return None;
            }
            let off = if far <= radius { 0.0 } else { (forward.dot(to / far).clamp(-1.0, 1.0).acos() - (radius / far).min(1.0).asin()).max(0.0) };
            if off > 0.42 {
                return None;
            }
            // Not through a hillside.
            let hidden = (1..8).any(|k| {
                let p = eye + to * (k as f32 / 9.0);
                p.y < game.world.height(p.x, p.z) - 0.4
            });
            if hidden {
                return None;
            }
            // Somebody in front of a wall is who was meant, not the wall.
            let backdrop = if matches!(s, Subject::Fixture(_) | Subject::Ferry) { 0.07 } else { 0.0 };
            Some((off + backdrop + far * 0.0008, s))
        })
        .collect();
    scored.sort_by(|a, b| a.0.total_cmp(&b.0));
    scored.into_iter().take(6).map(|(_, s)| s).collect()
}

fn concerns(game: &Game, e: &Entry, s: Subject) -> bool {
    let item_of = |errand: usize| game.errands.get(errand).map(|e| e.item);
    match (s, e.deed) {
        (Subject::Item(i), Deed::Lifted(j) | Deed::Stowed(j) | Deed::SetDown(j) | Deed::Fell(j, _) | Deed::Slipped(j) | Deed::Fished(j)) => i == j,
        (Subject::Item(i), Deed::Handed(_, j) | Deed::Loaded(_, j) | Deed::Pointed(_, j)) => i == j,
        (Subject::Item(i), Deed::Finished(errand)) => item_of(errand) == Some(i),
        (Subject::Item(i), Deed::Cradle(_)) => game.items[i].kind == ItemKind::Battery,
        (Subject::Person(p), Deed::Handed(q, _) | Deed::Loaded(q, _) | Deed::Pointed(q, _) | Deed::Directed(q, _)) => p == q,
        (Subject::Person(p), Deed::Met(q) | Deed::Bumped(q) | Deed::Righted(q) | Deed::SetUp(q) | Deed::Gifted(q)) => p == q,
        (Subject::Person(p), Deed::Finished(errand)) => game.errands.get(errand).is_some_and(|e| e.who == p),
        (Subject::Rover, Deed::Tipped | Deed::Knock(_) | Deed::Flooded | Deed::Recovered | Deed::Crossed(_) | Deed::Righted(_) | Deed::Bumped(_)) => true,
        (Subject::Rover, Deed::Gifted(_) | Deed::Broke(..) | Deed::Tuned(_)) => true,
        (Subject::Bot, Deed::BotBroke(..)) => true,
        (Subject::Person(p), Deed::Noticed(q, _) | Deed::Mended(q, _)) => p == q,
        (Subject::Fixture(k), Deed::Broke(h, _) | Deed::BotBroke(h, _) | Deed::Noticed(_, h) | Deed::Mended(_, h)) => game.holes.get(h).is_some_and(|hole| hole.ob == k),
        (Subject::Rover, Deed::Found(_) | Deed::MetBot | Deed::MetFlock | Deed::Followed | Deed::Herded(_) | Deed::Fell(..) | Deed::Slipped(_)) => true,
        (Subject::Bot, Deed::Loaded(..) | Deed::SetUp(_) | Deed::MetBot) => true,
        (Subject::Sheep(i), Deed::Herded(j)) => i == j,
        (Subject::Sheep(i), Deed::Followed) => game.flock.as_ref().is_some_and(|f| f.sheep[i].bold),
        (Subject::Ferry, Deed::Crossed(_)) => true,
        (Subject::Fixture(k), deed) => {
            let ob = &game.world.obstacles[k];
            // Whatever happened on its doorstep is part of its story.
            let near = ob.centre.xz().distance(Vec2::from(e.at)) < ob.half.x.max(ob.half.z) + 5.0;
            match (ob.look, deed) {
                (Look::JettyCharger, Deed::Cradle(_)) => true,
                (_, Deed::Knock(_) | Deed::Tipped | Deed::Bumped(_) | Deed::Righted(_) | Deed::Met(_)) => near,
                (Look::House | Look::Depot | Look::Bunker | Look::Hut | Look::Skiff | Look::Relay | Look::Engine | Look::Mast, _) => near,
                _ => false,
            }
        }
        _ => false,
    }
}

/// One line of the ledger, in the logbook's voice. `about` is whose card
/// it is being read on, so a thing can be "it" on its own card.
fn tell(game: &Game, e: &Entry, about: Subject) -> String {
    let it = |i: usize| if about == Subject::Item(i) { "it".to_string() } else { thing(game, i) };
    let name = |p: usize| who(game, p);
    let line = match e.deed {
        Deed::Lifted(i) => format!("you picked {} up", it(i)),
        Deed::Stowed(i) => format!("{} went on your rack", it(i)),
        Deed::SetDown(i) => format!("you set {} down", it(i)),
        Deed::Fell(i, v) if v < 2.0 => format!("{} slid off your rack", it(i)),
        Deed::Fell(i, v) => format!("{} fell off your rack at {v:.0} km/h", it(i)),
        Deed::Slipped(i) => format!("{} was pulled out of your claw", it(i)),
        Deed::Fished(i) => format!("{} was fished out of the water and put back", it(i)),
        Deed::Handed(p, i) => format!("{} took {}", name(p), it(i)),
        Deed::Loaded(p, i) => format!("{} set {} on {}'s rack", name(p), it(i), bot::NAME),
        Deed::Cradle(true) => "the battery went into the cradle and the charger came on".into(),
        Deed::Cradle(false) => "the battery left the cradle and the charger went dark".into(),
        Deed::Finished(errand) => {
            let e = &game.errands[errand];
            if e.find || e.work == 0.0 { format!("{} put {} where it belongs", name(e.who), it(e.item)) } else { format!("{} finished the work {} was wanted for", name(e.who), it(e.item)) }
        }
        Deed::Met(p) => format!("you met {}", game.people[p].name),
        Deed::Bumped(p) => format!("you ran into {}", name(p)),
        Deed::Righted(p) => format!("{} set you back on your wheels", name(p)),
        Deed::SetUp(p) => format!("{} set {} back on its wheels", name(p), bot::NAME),
        Deed::Pointed(p, i) => format!("{} pointed out where {} belongs", name(p), it(i)),
        Deed::Directed(p, place) => format!("{} pointed the way to {}", name(p), game.world.places[place].name),
        Deed::Found(place) => return format!("You came to {} for the first time.", game.world.places[place].name),
        Deed::Tipped => "you went over".into(),
        Deed::Knock(v) => format!("a hard knock at {v:.0} km/h"),
        Deed::Flooded => "water got into your electrics".into(),
        Deed::Recovered => return "You were carried back to safe ground.".into(),
        Deed::Crossed(east) => return format!("You crossed the Narrows to {}.", if east { island::EAST_SLIP } else { island::WEST_SLIP }),
        Deed::Tuned(setup) => format!("you drove off {}", setup.line()),
        Deed::MetBot => format!("you met {}", bot::NAME),
        Deed::MetFlock => "you met Sorrel's flock".into(),
        Deed::Followed => "the dark ewe took to following you".into(),
        Deed::Herded(_) => "you walked a strayed sheep back to the others".into(),
        Deed::Broke(h, v) => match about {
            Subject::Fixture(_) => format!("you went through the boards at {v:.0} km/h"),
            _ => format!("you went through the boards of {} at {v:.0} km/h", hole_name(game, h)),
        },
        Deed::BotBroke(h, v) => match about {
            Subject::Fixture(_) => format!("{} went through the boards at {v:.0} km/h", bot::NAME),
            _ => format!("{} went through the boards of {} at {v:.0} km/h", bot::NAME, hole_name(game, h)),
        },
        Deed::Noticed(p, h) => match about {
            Subject::Fixture(_) => format!("{} found the hole", name(p)),
            _ => format!("{} found the hole in {}", name(p), hole_name(game, h)),
        },
        Deed::Mended(p, h) => match about {
            Subject::Fixture(_) => format!("{} boarded the hole over", name(p)),
            _ => format!("{} boarded over the hole in {}", name(p), hole_name(game, h)),
        },
        Deed::Gifted(p) => match crate::wear::Keepsake::of(p) {
            Some(k) => format!("{} {}", name(p), k.deed()),
            None => format!("{} fixed something of theirs to you", name(p)),
        },
    };
    format!("{}, {}.", cap(&line), whereabouts(game, Vec2::from(e.at)))
}

fn hole_name(game: &Game, h: usize) -> String {
    game.holes.get(h).map_or("a wall".into(), |hole| walls::name(game, hole.ob))
}

fn past(game: &Game, s: Subject, card: &mut Card) {
    let mine: Vec<&Entry> = game.ledger.entries.iter().filter(|e| concerns(game, e, s)).collect();
    card.earlier = mine.len().saturating_sub(SHOWN);
    card.past = mine.iter().rev().take(SHOWN).map(|e| (stamp(e.t), tell(game, e, s))).collect();
}

/// Where a loose thing is right now, in a sentence.
fn item_now(game: &Game, i: usize) -> String {
    let it = &game.items[i];
    let at = it.pos.xz();
    let errand = game.errands.iter().find(|e| e.item == i);
    if game.arm.held.is_some_and(|h| h.item == i) {
        return "In your claw.".into();
    }
    if let Some(p) = game.people.iter().position(|p| p.carrying == Some(i)) {
        return format!("In {}'s hands.", who(game, p));
    }
    if let Some(t) = game.tins.iter().position(|t| t.item == i)
        && let Some(mast) = game.tin_shelved(t)
    {
        return if mast { "On the box beside the relay on Windy Saddle.".into() } else { "On the sorting crate in the depot yard.".into() };
    }
    if let Some(e) = errand.filter(|e| e.stage != Stage::Waiting) {
        return format!("Where {} put it, {}.", who(game, e.who), whereabouts(game, at));
    }
    if game.aboard(i) {
        return "On your rack.".into();
    }
    if game.bot.as_ref().is_some_and(|b| b.carries(it)) {
        return format!("On {}'s rack.", bot::NAME);
    }
    if it.kind == ItemKind::Battery && at.distance(island::JETTY_CRADLE) < island::CRADLE_REACH {
        return "In the cradle at Saltgrass Jetty.".into();
    }
    if game.world.water_level(at.x, at.y) > it.pos.y {
        return format!("In the water, {}.", whereabouts(game, at));
    }
    format!("Lying loose {}.", whereabouts(game, at))
}

fn errand_lines(game: &Game, e: &crate::people::Errand, card: &mut Card) {
    let note = e.notes[e.stage as usize];
    if !note.is_empty() {
        card.about.push(note.to_string());
    }
    if e.stage == Stage::Working && e.work > 0.0 {
        card.about.push(format!("About {:.0}% done.", (e.progress * 100.0).clamp(0.0, 99.0)));
    }
    if e.stage == Stage::Waiting
        && e.find
        && let Some((p, at)) = e.told
    {
        card.about.push(format!("{} pointed towards {}.", who(game, p), whereabouts(game, at).trim_start_matches("at ")));
    }
}

fn doing(game: &Game, i: usize) -> String {
    let p = &game.people[i];
    let carried = p.carrying.map(|item| thing(game, item));
    let under_way = game.ferry.berth.is_none();
    match p.doing {
        Doing::Indoors if p.sheltering => "Indoors, out of the rain.".into(),
        Doing::Indoors => "Indoors.".into(),
        Doing::Walking if walls::line(game, i).is_some() => format!("{}.", cap(&walls::line(game, i).unwrap_or_default())),
        Doing::Walking => "On the way somewhere.".into(),
        Doing::At(_) if walls::line(game, i).is_some() => format!("{}.", cap(&walls::line(game, i).unwrap_or_default())),
        Doing::At(act) => island::work_line(i, act, p.at(), under_way).map_or("Standing about.".to_string(), |l| format!("{}.", cap(l))),
        Doing::Fetching | Doing::Lifting(_) => p.after(&game.errands).map_or("Gone to fetch something.".to_string(), |item| format!("Gone to fetch {}.", thing(game, item))),
        Doing::Carrying => carried.map_or("Carrying something.".to_string(), |c| format!("Carrying {c}.")),
        Doing::Setting(_) => carried.map_or("Setting something down.".to_string(), |c| format!("Setting {c} down.")),
        Doing::Thanking(_) => "Pleased with what just arrived.".into(),
        Doing::ToRover | Doing::Righting(_) => "Setting a tipped cooler back on its wheels.".into(),
        Doing::Pause(_) => "Stopped to look.".into(),
        Doing::Startled(_) => "Just been run into.".into(),
        Doing::Answering(_) => "Answering the screen on your nose.".into(),
        Doing::ToGift | Doing::Gifting(_) => "Fixing something of theirs onto your rover.".into(),
    }
}

fn sailing(game: &Game) -> String {
    let f = &game.ferry;
    let slip = |east: bool| if east { island::EAST_SLIP } else { island::WEST_SLIP };
    match f.berth {
        Some(east) => format!("Lying at {} with the ramp down. Sails {}, in {:.0} minutes.", slip(east), ferry::hhmm(f.next.1), f.leaves_in.max(0.0)),
        None if f.across > 0.0 && f.across < 1.0 => format!("Under way for {}, {:.0}% across.", slip(f.eastbound), if f.eastbound { f.across } else { 1.0 - f.across } * 100.0),
        None => format!("Ramp up at {}. Next away {}.", slip(f.across > 0.5), ferry::hhmm(f.next.1)),
    }
}

/// Everything there is to say about a subject, as things stand.
pub fn card(game: &Game, s: Subject) -> Card {
    let mut card = Card::default();
    let ledger = &game.ledger;
    match s {
        Subject::Rover => {
            let r = &game.rover;
            card.title = "Your rover".into();
            card.kind = "A cooler on four wheels with a small arm".into();
            card.now.push(format!("{:.1} km on the clock. Battery {:.0}%{}.", r.odometer / 1000.0, r.charge() * 100.0, if game.charging { ", charging" } else { "" }));
            card.now.push(format!("Tyres {:.0} kPa. Drive {:.0}\u{00b0}C.", r.tyres.pressure(), r.drive.temperature()));
            let belly = (r.spec.ride_height() + r.spec.body_offset.y - r.spec.body_half.y) * 100.0;
            card.now.push(format!("Set up {}: {belly:.0} cm under the belly.", game.setup.line()));
            if r.flooded {
                card.now.push("Water in the electrics.".into());
            } else if r.tipped() {
                card.now.push("On its side.".into());
            }
            let load: Vec<String> = (0..game.items.len()).filter(|&i| game.aboard(i)).map(|i| format!("{} ({:.1} kg)", thing(game, i), game.items[i].mass)).collect();
            card.now.push(if load.is_empty() { "Nothing aboard.".into() } else { format!("Aboard: {}.", load.join(", ")) });
            if !r.glass.spots.is_empty() {
                card.now.push("The lens wants a wipe.".into());
            }
            let wear = &game.wear;
            if let Some(grime) = wear.grime() {
                card.now.push(grime.into());
            }
            // The newest mark in the paint, and how many there are behind it.
            // Marks from before the driver's time have no story to tell here.
            if let Some(last) = wear.scuffs.iter().filter(|s| s.t >= 0.0).max_by(|a, b| a.t.total_cmp(&b.t)) {
                let more = match wear.scuffs.len() - 1 {
                    0 => String::new(),
                    1 => " One older mark besides.".into(),
                    n => format!(" {n} older marks besides."),
                };
                card.now.push(format!("A scrape on {} from {:.0} km/h, {}.{more}", crate::wear::Wear::side(&r.spec, last), last.kmh, whereabouts(game, Vec2::from(last.place))));
            } else if !wear.scuffs.is_empty() {
                card.now.push("A few old scrapes in the paint, from before your time.".into());
            }
            for g in &wear.gifts {
                card.now.push(format!("{}: {}, {}.", cap(g.what.name()), game.people[g.what.who()].name, g.what.why()));
            }
            card.about.push("An old logistics frame under an ice-box lid, with a claw where a handle used to be. It has no voice: the round screen on its nose does the talking.".into());
            let mut tally = Vec::new();
            let mut count = |n: usize, one: &str, many: &str| {
                if n > 0 {
                    tally.push(if n == 1 { one.to_string() } else { format!("{n} {many}") });
                }
            };
            count(ledger.count(|d| matches!(d, Deed::Handed(..))), "one thing handed over", "things handed over");
            count(ledger.count(|d| matches!(d, Deed::Crossed(_))), "one ferry crossing", "ferry crossings");
            count(ledger.count(|d| matches!(d, Deed::Tipped)), "over on its side once", "times over on its side");
            count(ledger.count(|d| matches!(d, Deed::Righted(_))), "set upright by a neighbour once", "times set upright by a neighbour");
            count(ledger.count(|d| matches!(d, Deed::Recovered)), "carried home once", "times carried home");
            count(ledger.count(|d| matches!(d, Deed::Fell(..))), "one load lost off the rack", "loads lost off the rack");
            if !tally.is_empty() {
                card.about.push(format!("So far: {}.", tally.join(", ")));
            }
        }
        Subject::Bot => {
            let Some(b) = &game.bot else { return card };
            card.title = if b.met { bot::NAME.into() } else { "Another cooler".into() };
            card.kind = "The depot's cooler, slate grey with an orange nose bar".into();
            card.now.push(
                match b.leg {
                    _ if b.rover.flooded => "In the water, waiting to be fetched.",
                    _ if b.rover.tipped() => "On its side, waiting for somebody to set it up.",
                    Leg::Depot => "Standing in its bay in the depot yard.",
                    Leg::Up => "On its way up the Saddle Road.",
                    Leg::Mast => "Stopped at the relay on Windy Saddle.",
                    Leg::Down => "On its way home down the Saddle Road.",
                }
                .into(),
            );
            let rack: Vec<String> = (0..game.items.len()).filter(|&i| b.carries(&game.items[i])).map(|i| thing(game, i)).collect();
            card.now.push(if rack.is_empty() { "Nothing on its rack.".into() } else { format!("On its rack: {}.", rack.join(", ")) });
            card.now.push(format!("Battery {:.0}%.", b.rover.charge() * 100.0));
            card.about.push("It keeps a round of its own. After noon Maro sets Renn's dinner on its rack and it takes the tin up to the relay by road, then brings yesterday's empty home.".into());
        }
        Subject::Person(i) => {
            let p = &game.people[i];
            if p.met {
                card.title = p.name.into();
                card.kind = cap(p.role);
            } else {
                card.title = "Somebody you have not met".into();
                card.kind = cap(&who(game, i));
            }
            card.now.push(doing(game, i));
            if !p.met {
                card.about.push("Come up slowly and stop where they can see your screen.".into());
            } else {
                for e in game.errands.iter().filter(|e| e.who == i && (!e.find || e.stage == Stage::Done) && (e.known || e.stage != Stage::Waiting)) {
                    errand_lines(game, e, &mut card);
                }
                if let Some(h) = game.hole_of(i).map(|h| game.holes[h]) {
                    walls::keeper_lines(game, &h, &mut card.about);
                }
                let home = p.door;
                if p.station.is_none() && p.at().distance(home) > 25.0 {
                    card.about.push(format!("Home is {} to the {}, {}.", metres(p.at().distance(home)), compass(p.at(), home), whereabouts(game, home)));
                }
            }
        }
        Subject::Item(i) => {
            let it = &game.items[i];
            let errand = game.errands.iter().find(|e| e.item == i);
            let owner = errand.map(|e| who(game, e.who));
            card.title = match (it.kind, errand) {
                (ItemKind::Battery, _) => "Jetty battery".into(),
                (ItemKind::Parcel, Some(e)) if e.stage == Stage::Waiting => format!("Parcel for {}", owner.clone().unwrap_or_default()),
                (ItemKind::Parcel, Some(e)) => cap(e.what.trim_start_matches("a ").trim_start_matches("an ")),
                (ItemKind::Parcel, None) => "Parcel".into(),
                (ItemKind::Tote, _) => "Fish tote".into(),
                (ItemKind::Float, _) => "Glass net float".into(),
                (ItemKind::Lamp, _) => "Signal lamp".into(),
                (ItemKind::Paddle, _) => "Paddle".into(),
                (ItemKind::Tin, _) => "Dinner tin".into(),
                (ItemKind::Greens, _) => "Crate of greens".into(),
                (ItemKind::Boards, _) => "Bundle of boards".into(),
            };
            let sort = match it.kind {
                ItemKind::Battery => "storage pack",
                ItemKind::Parcel => "brown paper, string and coloured tape",
                ItemKind::Tote => "open plastic tote",
                ItemKind::Float => "green glass in a rope sling",
                ItemKind::Lamp => "brass, glass still whole",
                ItemKind::Paddle => "wood, longer than your rack",
                ItemKind::Tin => "enamel, with a wire handle",
                ItemKind::Greens => "slatted crate, damp moss",
                ItemKind::Boards => "sawn boards tied with twine",
            };
            card.kind = format!("{:.1} kg  \u{00b7}  {sort}", it.mass);
            card.now.push(item_now(game, i));
            if let Some(t) = game.tins.iter().find(|t| t.item == i) {
                card.now.push(if t.full { "Dinner is in it, under the red cloth.".into() } else { "Empty.".into() });
            }
            let ridden = ledger.rides.get(i).copied().unwrap_or(0.0);
            if ridden >= 20.0 {
                card.now.push(format!("It has ridden {} with you.", metres(ridden)));
            }
            match it.kind {
                ItemKind::Battery => {
                    card.about.push("The pack that runs the Saltgrass Jetty charger. Set in the cradle beside the yellow post, it keeps the charger live for as long as it lies there.".into());
                    card.about.push(if game.jetty_powered() { "The charger is live.".into() } else { "The charger is dark without it.".into() });
                }
                ItemKind::Tote => card.about.push("It lives at the end of the jetty with Ibuki's gear.".into()),
                ItemKind::Boards => {
                    card.about.push("Off the timber stack. Three of them close a hole in a board wall.".into());
                    match game.wants_boards().map(|h| game.holes[h]) {
                        Some(h) => card.about.push(format!("{} is short of some for {}.", cap(&who(game, h.keeper.unwrap_or(0))), walls::name(game, h.ob))),
                        None => card.about.push("Nobody is short of any just now.".into()),
                    }
                }
                ItemKind::Tin => {
                    card.about.push("One of a pair. Renn's dinner goes up to the relay in one each afternoon; yesterday's comes down empty to be filled again.".into());
                    if let Some(whose) = game.tin_for(i) {
                        card.about.push(format!("Just now it is {}'s to deal with.", who(game, whose)));
                    }
                }
                _ => {}
            }
            if let Some(e) = errand {
                if e.stage == Stage::Waiting && !e.find {
                    card.about.push(format!("For {}, {}.", owner.unwrap_or_default(), e.place));
                }
                errand_lines(game, e, &mut card);
            }
        }
        Subject::Sheep(i) => {
            let Some(f) = &game.flock else { return card };
            let sheep = &f.sheep[i];
            card.title = if sheep.bold { "The dark ewe".into() } else if sheep.mother.is_some() { "A lamb".into() } else { "A ewe".into() };
            card.kind = if f.met { "One of Sorrel's flock at Ramsfold".into() } else { "A sheep with a smudge of red on its rump".into() };
            card.now.push(
                match sheep.doing {
                    flock::Doing::Grazing => "Grazing.",
                    flock::Doing::Standing => "Head up, watching.",
                    flock::Doing::Lying => "Folded up on the ground.",
                    flock::Doing::Walking => "Going somewhere at a walk.",
                    flock::Doing::Running => "Getting away from something.",
                    flock::Doing::Following => "Trailing after you.",
                }
                .into(),
            );
            if sheep.astray {
                card.now.push("Off on her own, too far from the others. She will stay put until dusk unless somebody walks her back.".into());
            } else if flock::in_pen(sheep.pos.xz()) {
                card.now.push("In the pen.".into());
            }
            if let Some(m) = sheep.mother {
                card.about.push(format!("Keeps by its mother, {} away.", metres(f.sheep[m].pos.distance(sheep.pos))));
            }
            if sheep.bold {
                card.about.push(if f.followed { "She wears the bell. Wheels do not worry her: go at a walk and she comes along behind.".into() } else { "She wears the bell, and does not start at things the way the others do.".into() });
            }
            if f.met {
                card.about.push("Sorrel lets them out a little before seven and calls them in after six.".into());
            }
        }
        Subject::Ferry => {
            card.title = "The Narrows ferry".into();
            card.kind = format!("A deck ferry between {} and {}", island::WEST_SLIP, island::EAST_SLIP);
            card.now.push(sailing(game));
            if game.on_ferry() {
                card.now.push("You are on its deck.".into());
            }
            card.about.push(format!("{} is the skipper and rides every crossing.", cap(&who(game, island::HALLA))));
            card.about.push("Leaves the west side at 06:00, 10:00, 14:00 and 18:00, comes back two hours later each time, and lies at the west slip overnight.".into());
        }
        Subject::Fixture(k) => fixture(game, k, &mut card),
    }
    past(game, s, &mut card);
    card
}

fn errand_at(game: &Game, e: usize, card: &mut Card) {
    if let Some(e) = game.errands.get(e) {
        errand_lines(game, e, card);
    }
}

fn fixture(game: &Game, k: usize, card: &mut Card) {
    let ob = &game.world.obstacles[k];
    let at = ob.centre.xz();
    let east = at.x > 4500.0;
    match ob.look {
        Look::House | Look::Bunker => {
            let lamp_rooms = ob.look == Look::Bunker && east;
            match tenant(game, ob) {
                Some(i) => {
                    let p = &game.people[i];
                    card.title = match (p.met, lamp_rooms) {
                        (_, true) => island::LAMP_ROOMS.into(),
                        (true, _) => format!("{}'s {}", p.name, if ob.look == Look::Bunker { "bunker" } else { "house" }),
                        (false, _) => "Somebody's house".into(),
                    };
                    card.kind = if ob.look == Look::Bunker { "An old bunker, lived in".into() } else { "A board house under a tin roof".into() };
                    let name = cap(&who(game, i));
                    if p.doing == Doing::Indoors {
                        let late = game.minute_of_day() >= 23.5 * 60.0 || game.minute_of_day() < 5.0 * 60.0;
                        card.now.push(if late { format!("{name} is in, and asleep.") } else { format!("{name} is in.") });
                    } else {
                        card.now.push(format!("{name} is out, {} to the {}.", metres(p.at().distance(at)), compass(at, p.at())));
                    }
                    card.about.push("The lamp by the door stays lit all night. The windows are lit only while whoever lives here is in and still up.".into());
                }
                None => {
                    card.title = "An empty house".into();
                    card.kind = "Boards gone grey in the weather".into();
                    card.now.push("Nobody lives here.".into());
                    card.about.push("There are more houses than people on the island.".into());
                }
            }
        }
        Look::Depot if east => {
            card.title = "Ramsfold wool shed".into();
            card.kind = "Where the clip is carded and baled".into();
            errand_at(game, island::BELT_ERRAND, card);
        }
        Look::Depot => {
            card.title = "Saltgrass Depot".into();
            card.kind = "The island's sorting shed".into();
            let waiting = game.errands.iter().filter(|e| !e.find && e.stage == Stage::Waiting && game.items[e.item].pos.xz().distance(at) < 40.0 && !game.aboard(e.item)).count();
            card.now.push(match waiting {
                0 => "Nothing waiting in the yard.".into(),
                1 => "One parcel waiting in the yard.".into(),
                n => format!("{n} parcels waiting in the yard."),
            });
            card.about.push(format!("{} keeps the yard. Parcels wait on the asphalt until somebody is going their way.", cap(&who(game, island::MARO))));
        }
        Look::Charger => {
            card.title = "Charging post".into();
            card.kind = "Mains, from the settlement's own supply".into();
            let here = game.rover.pos.xz().distance(at) < 9.0;
            card.now.push(if game.charging && here { "Charging you now.".into() } else { "Live. Park close and it tops you up.".into() });
            card.about.push("A roll of spanners hangs on the post. Parked beside it, U opens the rover's setup: ride height, springs, wheelbase, gearing.".into());
        }
        Look::JettyCharger => {
            card.title = "Saltgrass Jetty charger".into();
            card.kind = "A yellow post with a battery cradle beside it".into();
            if game.jetty_powered() {
                card.now.push(if game.charging && game.rover.pos.xz().distance(at) < 12.0 { "Live, and charging you now.".into() } else { "Live: its battery is in the cradle.".into() });
            } else {
                card.now.push("Dark. There is no battery in its cradle.".into());
                if let Some(b) = game.item_of(ItemKind::Battery) {
                    card.now.push(format!("The battery: {}", uncap(&item_now(game, b))));
                }
            }
            card.about.push("It has no line to the village. It runs off whatever pack lies in the cradle, for as long as it lies there.".into());
        }
        Look::Skiff => {
            card.title = if game.people[island::TOVE].met { "Tove's skiff".into() } else { "A skiff".into() };
            card.kind = "Hauled out on trestles on the green".into();
            errand_at(game, island::PAINT_ERRAND, card);
            if game.errands.get(island::PADDLE_ERRAND).is_some_and(|e| e.stage == Stage::Done) {
                errand_at(game, island::PADDLE_ERRAND, card);
            }
        }
        Look::Relay => {
            card.title = "Windy Saddle relay".into();
            card.kind = "A radio mast guyed against the wind".into();
            errand_at(game, island::RELAY_ERRAND, card);
        }
        Look::Engine => {
            card.title = "Carding engine".into();
            card.kind = "A small stationary engine with a flywheel".into();
            errand_at(game, island::BELT_ERRAND, card);
        }
        Look::Signpost => {
            card.title = "Signpost".into();
            card.kind = "A painted board for each way on".into();
            if let Some(sign) = game.world.signs.iter().min_by(|a, b| a.pos.distance(at).total_cmp(&b.pos.distance(at))) {
                for f in &sign.fingers {
                    let road = match f.kind {
                        Surface::Asphalt => "made road",
                        Surface::Gravel => "gravel",
                        _ => "rough track",
                    };
                    let been = if game.found[f.place].is_some() { "" } else { "  (not been)" };
                    card.now.push(format!("{}  \u{00b7}  {:.1} km to the {} by {road}{been}", game.world.places[f.place].name, f.metres / 1000.0, compass(at, game.world.places[f.place].pos)));
                }
            }
        }
        Look::Timetable => {
            card.title = "Ferry times".into();
            card.kind = "A board beside the slip".into();
            card.now.push(sailing(game));
            card.about.push("Leaves the west side at 06:00, 10:00, 14:00 and 18:00, and comes back two hours later each time.".into());
        }
        Look::Hut => {
            card.title = island::HUT.into();
            card.kind = "A rescue hut, kept for whoever needs it".into();
            let place = game.world.place_named(island::HUT);
            match place.filter(|&i| game.found[i].is_some()) {
                Some(i) => card.about.push(game.world.places[i].note.into()),
                None => card.now.push("You have not been up to it yet.".into()),
            }
        }
        Look::Leanto | Look::Shed => walls::card(game, k, card),
        Look::Gauge => {
            let burn = &game.world.burns[ob.tint as usize];
            let ford = (0..burn.fords.len()).min_by(|&a, &b| burn.fords[a].0.distance(at).total_cmp(&burn.fords[b].0.distance(at))).unwrap_or(0);
            card.title = format!("{} depth staff", burn.name);
            card.kind = "A painted staff in the water below the ford, a band to every ten centimetres".into();
            // What the hill was shedding twenty minutes ago says which way it is going.
            let was = game.weather.runoff(game.clock - 1200.0, burn.source());
            let trend = match burn.spate() - was {
                d if d > 0.02 => "and rising",
                d if d < -0.02 => "and falling",
                _ => "and steady",
            };
            card.now.push(format!("{:.0} cm at the ford {trend}", burn.ford_depth(ford) * 100.0));
            let belly = game.rover.spec.ride_height() - game.rover.spec.body_half.y + game.rover.spec.body_offset.y;
            card.now.push(format!("Your cooler's belly rides {:.0} cm off the ground", belly * 100.0));
            card.about.push("Water under the belly only wets the wheels. Water over it pushes on the tub, and pushes harder the faster it runs.".into());
        }
        Look::Mast => {
            card.title = "The old signal mast".into();
            card.kind = "Timber, long out of use".into();
            match game.errands.get(island::LAMP_ERRAND) {
                Some(e) if e.stage == Stage::Done => errand_lines(game, e, card),
                Some(e) if e.known => card.now.push(format!("Its lamp: {}", uncap(&item_now(game, e.item)))),
                Some(e) if game.items[e.item].pos.xz().distance(at) < 12.0 => card.now.push("The bracket at the top is empty. Something brass is lying at its foot.".into()),
                _ => card.now.push("The bracket at the top is empty.".into()),
            }
        }
        _ => {}
    }
}
