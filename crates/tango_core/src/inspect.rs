// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Looking closely at somebody or something: what it is, how it stands
//! right now, and what has happened to it. Every line is read off the
//! game as it is and the ledger of what took place; nothing is kept here.

use crate::board;
use crate::bot::{self, Leg};
use crate::cargo::ItemKind;
use crate::ferry;
use crate::flock;
use crate::otters;
use crate::game::Game;
use crate::island;
use crate::ledger::{Deed, Entry};
use crate::marks::{self, Maker};
use crate::people::brolly::Keeping;
use crate::people::shopping::Whereabouts;
use crate::people::{Act, Doing, Extra, Kind, Stage, taproom};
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
    Otter(usize),
    Ferry,
    /// The island truck.
    Truck,
    /// Something standing on the ground: an index into the world's obstacles.
    Fixture(usize),
    /// One card on a job board: the board's index as a fixture, and which nail.
    Notice(usize, usize),
    /// Marks on the ground: the cell they are in (`marks.rs`).
    Track(i32, i32),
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

pub(crate) fn metres(d: f32) -> String {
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

/// A loose thing, as a neighbour would call it.
pub fn thing(game: &Game, i: usize) -> String {
    let errand = game.errands.iter().find(|e| e.item == i);
    match game.items[i].kind {
        ItemKind::Parcel => match errand {
            Some(e) if game.people[e.who].met => format!("{}'s parcel", game.people[e.who].name),
            Some(e) => format!("the parcel of {}", e.what.trim_start_matches("a ").trim_start_matches("an ")),
            None => "a parcel".into(),
        },
        kind => kind.facts().called.into(),
    }
}

/// Whoever's door a building is, if anybody's.
pub fn tenant(game: &Game, ob: &Obstacle) -> Option<usize> {
    let step = ob.centre.xz() + ob.dir_to_world(Vec3::Z).xz() * (ob.half.z + 0.9);
    game.people.iter().position(|p| p.door.distance(step) < 0.6)
}

/// Whether somebody is out keeping the fire at `fire` company. It burns
/// while anybody is.
pub fn at_fire(p: &crate::people::Resident, fire: Vec2) -> bool {
    matches!(p.doing, Doing::At(_)) && p.at().distance(fire) < 2.2
}

/// What the driver has put by.
fn rack_line(game: &Game) -> String {
    match game.stores.shelved.len() {
        0 => "Nothing of yours on the parts rack.".into(),
        1 => "One part of yours on the parts rack.".into(),
        n => format!("{n} parts of yours on the parts rack."),
    }
}

fn worth_a_look(look: Look) -> bool {
    matches!(
        look,
        Look::House | Look::Depot | Look::Bunker | Look::Charger | Look::JettyCharger | Look::Skiff | Look::Relay | Look::Sawhorse | Look::Logs | Look::Signpost | Look::Timetable | Look::Shelter | Look::Engine | Look::Hut | Look::Mast | Look::Leanto | Look::Shed | Look::Gauge | Look::JobBoard | Look::Store | Look::Brazier
            | Look::Dish | Look::Telly | Look::Light | Look::TideClock | Look::Stall | Look::Whale | Look::Woodpile | Look::Works
    )
}

/// The middle of the truck, in its own frame.
const TRUCK_MIDDLE: Vec3 = Vec3::new(0.0, 1.05, -1.0);

/// Where a subject is and roughly how big, if it is out where it can be seen.
pub fn place_of(game: &Game, s: Subject) -> Option<(Vec3, f32)> {
    match s {
        Subject::Rover => Some((game.rover.pos + game.rover.rot * game.rover.spec.body_offset, 0.45)),
        Subject::Bot => game.bot.as_ref().map(|b| (b.rover.pos + b.rover.rot * b.rover.spec.body_offset, 0.45)),
        Subject::Person(i) => game.people.get(i).filter(|p| p.outdoors()).map(|p| (p.pos + Vec3::Y * p.build.height * 0.55, p.build.height * 0.5)),
        Subject::Item(i) => game.items.get(i).map(|it| (it.pos, it.half.max_element() + 0.1)),
        Subject::Sheep(i) => game.flock.as_ref().and_then(|f| f.sheep.get(i)).map(|s| (s.pos + Vec3::Y * 0.4 * s.size, 0.55 * s.size)),
        // One that is under is nowhere to be seen.
        Subject::Otter(i) => game.otters.as_ref().filter(|o| o.all.get(i).is_some_and(|a| a.doing != otters::Doing::Diving)).map(|o| (o.at(i) + Vec3::Y * 0.1, 0.6)),
        Subject::Ferry => game.world.deck.as_ref().map(|d| {
            let c = d.centre();
            (Vec3::new(c.x, d.height + 1.0, c.y), 9.0)
        }),
        Subject::Truck => game.truck.as_ref().map(|t| (t.to_world(TRUCK_MIDDLE), 2.4)),
        // The skiff is wherever it floats, once it has left the green.
        Subject::Fixture(k) if game.skiff.afloat() && game.world.obstacles.get(k).is_some_and(|o| o.look == Look::Skiff) => game.skiff_at().map(|at| (at, 2.4)),
        // All of the whale, whichever foot of it was pointed at.
        Subject::Fixture(k) if game.drift.yard.is_some() && game.world.obstacles.get(k).is_some_and(|o| o.look == Look::Whale) => game.drift.yard.map(|yard| (yard.middle(&game.world), 2.6)),
        Subject::Fixture(k) => game.world.obstacles.get(k).map(|o| (o.centre, o.half.length().clamp(0.6, 6.0))),
        Subject::Notice(board, nail) => board::at(game, board, nail).map(|at| (at, board::CARD.y * 0.55)),
        Subject::Track(x, z) => {
            let at = track_at(x, z);
            // Gone once they have mended.
            game.world.marks.near(at, 0.3)?;
            Some((Vec3::new(at.x, game.world.height(at.x, at.y), at.y), 0.4))
        }
    }
}

/// Distance to the first face in the subject's local frame. Ignore a hull
/// around the lens itself (especially the mounted rover camera).
fn entry(origin: Vec3, dir: Vec3, half: Vec3) -> Option<f32> {
    let mut near = 0.0_f32;
    let mut far = f32::INFINITY;
    for axis in 0..3 {
        if dir[axis].abs() < 1e-6 {
            if origin[axis].abs() > half[axis] {
                return None;
            }
            continue;
        }
        let a = (-half[axis] - origin[axis]) / dir[axis];
        let b = (half[axis] - origin[axis]) / dir[axis];
        near = near.max(a.min(b));
        far = far.min(a.max(b));
    }
    (near > 0.01 && near <= far).then_some(near)
}

/// Everything worth looking closely at from where the eye is, the thing
/// nearest the middle of the view first.
pub fn rank(game: &Game, eye: Vec3, forward: Vec3, range: f32) -> Vec<Subject> {
    let mut all = vec![Subject::Rover, Subject::Bot, Subject::Ferry, Subject::Truck];
    all.extend((0..game.people.len()).map(Subject::Person));
    // A fitting on the rover is part of the rover.
    all.extend((0..game.items.len()).filter(|&i| !game.kit.wears(game.items[i].tag)).map(Subject::Item));
    all.extend((0..game.flock.as_ref().map_or(0, |f| f.sheep.len())).map(Subject::Sheep));
    all.extend((0..game.otters.as_ref().map_or(0, |o| o.all.len())).map(Subject::Otter));
    all.extend(game.world.obstacles.iter().enumerate().filter(|(_, o)| worth_a_look(o.look) && if o.look == Look::Skiff { game.skiff_at().unwrap_or(o.centre) } else { o.centre }.distance(eye) < range + 8.0).map(|(k, _)| Subject::Fixture(k)));
    // The cards on a board as well as the board they hang on.
    let cards: Vec<Subject> = all
        .iter()
        .filter_map(|s| match *s {
            Subject::Fixture(k) if game.world.obstacles[k].look == Look::JobBoard => Some(k),
            _ => None,
        })
        .flat_map(|k| (0..board::room(island::Town::numbered(game.world.obstacles[k].tint))).map(move |n| Subject::Notice(k, n)))
        .collect();
    all.extend(cards);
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
            // Broad phase only. A house's bounding sphere includes a lot
            // of sky, and a person's includes the parcel beside them.
            if to.dot(forward) <= 0.0 || to.cross(forward).length() > radius + far * 0.025 {
                return None;
            }
            let (origin, dir, half) = match s {
                Subject::Rover | Subject::Bot => {
                    let rover = if s == Subject::Rover { &game.rover } else { &game.bot.as_ref()?.rover };
                    let local = rover.rot.inverse();
                    // Include wheels and bumpers, leave the rack contents free.
                    let (middle, half) = rover.spec.hull();
                    (local * -to - middle, local * forward, half + Vec3::new(0.07, 0.0, 0.04))
                }
                Subject::Fixture(k) => {
                    let ob = &game.world.obstacles[k];
                    let local = glam::Quat::from_rotation_y(-ob.yaw);
                    (local * -to, local * forward, ob.half)
                }
                Subject::Notice(k, _) => {
                    let local = glam::Quat::from_rotation_y(-game.world.obstacles[k].yaw);
                    (local * -to, local * forward, Vec3::new(board::CARD.x * 0.5, board::CARD.y * 0.5, 0.06))
                }
                Subject::Item(i) => {
                    let it = &game.items[i];
                    let local = it.rot.inverse();
                    (local * -to, local * forward, it.half)
                }
                Subject::Truck => {
                    // Up to the sides of the bed: whoever is sat in it is their own subject.
                    let local = game.truck.as_ref()?.rot.inverse();
                    (local * -to, local * forward, Vec3::new(0.9, 0.95, 2.1))
                }
                Subject::Person(_) => (-to, forward, Vec3::new(0.38, 1.0, 0.38) * radius),
                Subject::Ferry => {
                    let deck = game.world.deck.as_ref()?;
                    let a = deck.local(eye.xz());
                    let b = deck.local((eye + forward).xz()) - a;
                    (Vec3::new(a.x, eye.y - deck.height, a.y), Vec3::new(b.x, forward.y, b.y),
                        Vec3::new(deck.half.x, 0.55, deck.half.y))
                }
                _ => (-to, forward, Vec3::splat(radius * 0.8)),
            };
            // Allow a little pointing error, but a direct hit wins over
            // anything just beside the ray, even in the foreground.
            let (depth, miss) = match entry(origin, dir, half) {
                Some(depth) => (depth, false),
                None => (entry(origin, dir, half + Vec3::splat(far * 0.017))?, true),
            };
            // Not through a hillside.
            let hidden = (1..8).any(|k| {
                let p = eye + forward * depth * (k as f32 / 9.0);
                p.y < game.world.height(p.x, p.z) - 0.4
            });
            if hidden {
                return None;
            }
            Some((depth + if miss { range + 10.0 } else { 0.0 }, s))
        })
        .collect();
    // Whatever is on the ground being looked at. Anything standing in the
    // very middle of the view comes before it.
    let seen = (1..=120).map(|k| eye + forward * (range.min(40.0) * k as f32 / 120.0)).find(|p| p.y < game.world.height(p.x, p.z));
    if let Some(p) = seen
        && let Some((at, press)) = game.world.marks.near(p.xz(), 0.7)
        && press > 0.06
    {
        scored.push((eye.distance(p), Subject::Track((at.x / marks::CELL) as i32, (at.y / marks::CELL) as i32)));
    }
    scored.sort_by(|a, b| a.0.total_cmp(&b.0));
    scored.into_iter().take(6).map(|(_, s)| s).collect()
}

fn past(game: &Game, s: Subject, card: &mut Card) {
    let mine: Vec<&Entry> = game.ledger.entries.iter().filter(|e| e.concerns(game, s)).collect();
    card.earlier = mine.len().saturating_sub(SHOWN);
    card.past = mine.iter().rev().take(SHOWN).map(|e| (stamp(e.t), e.tell(game, s))).collect();
}

/// Where a loose thing is right now, in a sentence.
pub(crate) fn item_now(game: &Game, i: usize) -> String {
    let it = &game.items[i];
    if it.planted {
        return format!("Built into the whale on {}.", crate::drift::SANDS);
    }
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
    if let Some((at, p)) = game.umbrellas.of(i).and_then(|u| Some((u.at, u.who?))) {
        match at {
            Keeping::Door => return format!("Beside {}'s front door.", who(game, p)),
            Keeping::Hand => return format!("With {}.", who(game, p)),
            Keeping::Loose => {}
        }
    }
    if let Some(c) = game.shopping.of(i) {
        match (c.at, c.who) {
            (Whereabouts::Stall, _) => return format!("On the vegetable stall, {}.", whereabouts(game, at)),
            (Whereabouts::Home, Some(p)) => return format!("On {}'s kitchen table.", who(game, p)),
            _ => {}
        }
    }
    if let Some(e) = errand.filter(|e| e.stage != Stage::Waiting) {
        return format!("Where {} put it, {}.", who(game, e.who), whereabouts(game, at));
    }
    if game.in_tow(i) {
        return "In the wagon behind you.".into();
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
    if e.delivered.is_some() && e.stage == Stage::Waiting && game.people[e.who].carrying == Some(e.item) {
        card.about.push(format!("{} is carrying the {} back to work.", who(game, e.who), crate::board::bare(e.what)));
        return;
    }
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
    if let Some(q) = p.talk.filter(|t| !t.passing).and_then(|t| game.people.get(t.with)) {
        let who = if q.met { q.name } else { "a neighbour" };
        let says = game.words(i).map_or(String::new(), |w| format!(" \u{201c}{w}\u{201d}"));
        return format!("{} with {who}.{says}", if p.seat > 0.5 { "Sat talking" } else { "Stopped to talk" });
    }
    if p.telling() {
        return format!("Telling the whole pub a story.{}", game.words(i).map_or(String::new(), |w| format!(" \u{201c}{w}\u{201d}")));
    }
    match p.doing {
        Doing::Indoors if p.out_for_the_evening() => format!("{}.", cap(p.home_line().unwrap_or("at the Slack Tide"))),
        Doing::Walking if matches!(p.bound_for(), Some((_, Some(Act::Drink)))) => format!("Off to {}.", taproom::NAME),
        Doing::Indoors if p.sheltering => "Indoors, out of the rain.".into(),
        Doing::Indoors => "Indoors.".into(),
        Doing::Walking if walls::line(game, i).is_some() => format!("{}.", cap(&walls::line(game, i).unwrap_or_default())),
        Doing::Walking | Doing::At(_) if crate::telly::line(game, i).is_some() => format!("{}.", cap(crate::telly::line(game, i).unwrap_or_default())),
        Doing::Walking | Doing::At(_) if crate::works::line(game, i).is_some() => format!("{}.", cap(&crate::works::line(game, i).unwrap_or_default())),
        Doing::Walking | Doing::At(_) if crate::hearth::line(game, i).is_some() => format!("{}.", cap(&crate::hearth::line(game, i).unwrap_or_default())),
        Doing::Walking | Doing::At(_) if p.passage_line().is_some() => format!("{}.", cap(&p.passage_line().unwrap_or_default())),
        Doing::Walking => "On the way somewhere.".into(),
        Doing::At(_) if walls::line(game, i).is_some() => format!("{}.", cap(&walls::line(game, i).unwrap_or_default())),
        Doing::At(_) if crate::spring::line(game, i).is_some() => format!("{}.", cap(&crate::spring::line(game, i).unwrap_or_default())),
        Doing::Soaking(_) if p.soaking() => "Up to the shoulders in hot water, and in no hurry.".into(),
        Doing::Soaking(_) => "Minding the step at the edge of the hot spring.".into(),
        Doing::At(Act::Football) if game.kickabouts.round(p.at()).is_some_and(|m| m.lost()) => "Here for a game of football, and no football.".into(),
        Doing::At(act) => p.work_line(i, act, p.at(), under_way).map_or("Standing about.".to_string(), |l| format!("{}.", cap(l))),
        Doing::Fetching | Doing::Lifting(_) => p.after(&game.errands).map_or("Gone to fetch something.".to_string(), |item| format!("Gone to fetch {}.", thing(game, item))),
        Doing::Carrying => carried.map_or("Carrying something.".to_string(), |c| format!("Carrying {c}.")),
        Doing::Setting(_) => carried.map_or("Setting something down.".to_string(), |c| format!("Setting {c} down.")),
        Doing::Thanking(_) => "Pleased with what just arrived.".into(),
        Doing::ToRover | Doing::Righting(_) => "Setting a tipped cooler back on its wheels.".into(),
        Doing::Pause(_) => "Stopped to look.".into(),
        Doing::Rowing => "Out on the bay in the skiff, with the paddle that came back from the tarn.".into(),
        Doing::Boarding(_) | Doing::Aboard | Doing::Alighting(_) | Doing::ToRope | Doing::Roping(_) => format!("{}.", cap(&p.lift_line().unwrap_or("on the truck".into()))),
        Doing::Reeling(_) => "Trying to keep their feet.".into(),
        Doing::Sprawled(_) => "On the ground, thinking about it.".into(),
        Doing::Rising(_) => "Getting up.".into(),
        Doing::Answering(_) if p.snub > 0.0 => "Turning their back on you.".into(),
        Doing::Answering(_) => "Answering your rover.".into(),
        Doing::ToGift | Doing::Gifting(_) => "Fixing something of theirs onto your rover.".into(),
        Doing::ToCharge => "Bringing a crank pack over to your rover.".into(),
        Doing::Charging(_) => "Winding a crank pack down into your battery.".into(),
        Doing::ToPush => "Coming round to give your rover a push.".into(),
        Doing::Pushing(_) => "Both hands on your rover, pushing.".into(),
        Doing::ToPeer => "Running over to see what your rover is looking at.".into(),
        Doing::Peering(_) => "Down in front of your lens, pulling faces at it.".into(),
        Doing::Scattering(_) => "Getting out of the way, fast.".into(),
        Doing::Racing(_) => "Racing your rover.".into(),
        Doing::ToInvite | Doing::Inviting(_) => "Has something to show you. Follow along.".into(),
        Doing::Leading(_) => "Showing you the way somewhere, and looking back to see that you are coming.".into(),
        Doing::Football | Doing::Kicking(_) => "Playing football.".into(),
        Doing::Cheering(_) => "It went in!".into(),
        Doing::Wrestling(_) => "Hanging on to an umbrella that would rather be elsewhere.".into(),
        Doing::Shielding(_) => "Keeping the rain off your lens.".into(),
        Doing::Choosing(_) => "Choosing a cabbage.".into(),
        Doing::Lugging => "Taking a cabbage home.".into(),
        Doing::Fumbling(_) => "No, no, no.".into(),
        Doing::Chasing if p.basket.and_then(|b| game.items.get(b.item)).is_some_and(|it| it.kind == ItemKind::Umbrella) => "Running after an umbrella.".into(),
        Doing::Chasing => "Running after a cabbage.".into(),
        Doing::Scooping(_) => "Got it.".into(),
        Doing::Puffing(_) if p.brolly.is_some() => "Out of breath, but has the umbrella.".into(),
        Doing::Puffing(_) if p.basket.is_some() => "Out of breath, but still has the cabbage.".into(),
        Doing::Puffing(_) => "Out of breath, with nothing to show for it.".into(),
        Doing::Confronting => "Had enough of your rover, and coming over about it.".into(),
        Doing::Bracing(_) => "Feet set. Not again.".into(),
        Doing::Hoisting(_) | Doing::Hauling(_) | Doing::Dumping(_) => "Has your rover, and is putting it somewhere else.".into(),
        Doing::SeeingOff(_) => "Seeing your rover off.".into(),
        Doing::Showing(_) => "Down on their haunches, looking at what they brought you to see.".into(),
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

const BOLTS_ON: &str = "Haul it to a charging post, and the spanners there bolt it anywhere on the lid, facing any side.";

/// Everything there is to say about a subject, as things stand.
pub fn card(game: &Game, s: Subject) -> Card {
    let mut card = Card::default();
    let ledger = &game.ledger;
    match s {
        Subject::Rover => {
            let r = &game.rover;
            card.title = "Your rover".into();
            card.kind = match game.kit.layout.crane.map(|m| m.z) {
                Some(..=-8) => "A cooler on four wheels with a small arm",
                Some(..=7) => "A cooler on four wheels with a small arm in the middle of its back",
                Some(_) => "A cooler on four wheels with a small arm on its tail",
                None => "A cooler on four wheels, its arm left off",
            }
            .replace("four", if r.spec.axle { "six" } else { "four" });
            card.now.push(format!("{:.1} km on the clock. Battery {:.0}%{}.", r.odometer / 1000.0, r.charge() * 100.0, if game.charging { ", charging" } else { "" }));
            if r.spec.gauge {
                card.now.push(format!("Tyres {:.0} kPa.", r.tyres.pressure()));
            }
            card.now.push(format!("Drive {:.0}\u{00b0}C. {:.1} V.", r.drive.temperature(), r.volts));
            if r.volts < crate::power::WEAK {
                card.now.push("It is asking more of the battery than there is: the voltage has fallen and the motors are weak. Ease off, or switch something off.".into());
            }
            card.now.extend(crate::loom::Wire::ALL.into_iter().filter_map(|w| game.wire_trouble(w)));
            if r.drive.limited() {
                card.now.push(format!("Boost is off until the drive cools below {}°C. Ease off or park.", crate::rover::Drive::RESET));
                if !r.spec.blower {
                    card.now.push("A blower from Halfway Hut helps on long climbs.".into());
                }
                // What it is made of may be the whole of the trouble.
                if r.spec.controller == crate::gearing::Controller::Race {
                    card.now.push(if r.spec.motors { "The racing controller is far too small for a haul motor. One of them has to go." } else { "The racing controller has no fins to speak of. It wants short bursts." }.into());
                } else if r.spec.gearbox == crate::gearing::Gearbox::Manual && r.gears.gear > 0 && r.gears.revs < 0.3 {
                    card.now.push("It is labouring in too high a gear. Shift down.".into());
                }
            } else if r.drive.temperature() > crate::rover::Drive::HAZE {
                card.now.push("The air over the vent on the tail is wavering: the drive is working hard.".into());
            }
            let belly = (r.spec.ride_height() + r.spec.body_offset.y - r.spec.body_half.y) * 100.0;
            card.now.push(format!("Set up {}: {belly:.0} cm under the belly.", game.setup.line()));
            if r.flooded && r.damp < 1.0 {
                card.now.push("Water is running out of the vent on the tail: the drive will wake when it has drained.".into());
            } else if r.flooded {
                let arm = if game.kit.layout.crane.is_some() { "; the arm still works" } else { "" };
                card.now.push(format!("Water in the drive. The wheels are dead until it stands clear and drains{arm}."));
            } else if r.drying() {
                card.now.push("The drive is damp and missing beats. It runs clean again once it has dried.".into());
            }
            if r.tipped() {
                card.now.push("On its side.".into());
            }
            if let Some(i) = r.worst_wheel() {
                let at = r.spec.wheels[i].attach;
                let end = if at.z < -0.1 { "front" } else if i >= 4 { "back" } else { "rear" };
                let side = if at.x < 0.0 { "left" } else { "right" };
                let pulls = if r.wheels[i].bent > 0.0 { "right" } else { "left" };
                card.now.push(format!("The {end} {side} wheel is bent and pulls to the {pulls}. Spanners at a charging post will true it."));
            }
            let load: Vec<String> = (0..game.items.len()).filter(|&i| game.aboard(i)).map(|i| format!("{} ({:.1} kg)", thing(game, i), game.items[i].mass)).collect();
            card.now.push(if load.is_empty() { "Nothing aboard.".into() } else { format!("Aboard: {}.", load.join(", ")) });
            if !r.glass.spots.is_empty() {
                card.now.push("The lens wants a wipe.".into());
            }
            let wanting: Vec<&str> = game.kit.wanting().into_iter().map(|f| f.name()).collect();
            if !wanting.is_empty() {
                card.now.push(format!("It cannot be driven without its {}.", wanting.join(", ")));
            }
            let missing: Vec<&str> = crate::kit::FITTINGS.iter().filter(|f| !game.kit.has(**f)).map(|f| f.name()).collect();
            if !missing.is_empty() {
                card.now.push(format!("Not fitted: {}.", missing.join(", ")));
            }
            if let Some(colour) = game.kit.pennant() {
                card.now.push(format!("It flies the {colour} pennant."));
            }
            if game.kit.has(crate::kit::Fitting::Blower) {
                card.now.push(if r.drive.fan() > 0.05 { "The blower on the lid is running to cool the drive.".into() } else if r.blower_switch == Some(false) { "A drive blower on the lid, switched off.".into() } else { format!("A drive blower on the lid, still until the drive passes {:.0}\u{00b0}C.", crate::kit::blower::ON) });
            }
            if r.spec.generator {
                let (e, tank) = (&r.engine, r.engine.fuel() * 100.0);
                card.now.push(match e.fault() {
                    Some(fault) => fault.why().into(),
                    None if e.running() => format!("The generator on the lid is giving {:.0} W, with {tank:.0}% of a tank left. It can be heard {:.0} m off.", e.gives_w, crate::hearing::drones(&game.world, r)),
                    None => format!("A generator on the lid, with {tank:.0}% of a tank."),
                });
            }
            if r.spec.washer {
                card.now.push(format!("A pressure washer on the lid, with {:.0} of its {:.0} litres.", game.washer.water, crate::game::washer::TANK));
            }
            if game.stores.credit > 0 {
                card.now.push(format!("{} to its name in the depot's stores book.", game.stores.credit));
            }
            if r.spec.pack_apart() {
                card.now.push(format!("The old jetty pack on the lid is wired apart, at {:.0}%.", game.kit.pack_wh / crate::power::PACK_WH * 100.0));
            } else if r.spec.pack {
                card.now.push("The old jetty pack on the lid shares the load.".into());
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
            card.about.push("An old logistics frame under an ice-box lid, with a claw where a handle used to be. It has no voice: the wheels, the lamps and the claw do the talking.".into());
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
            card.about.push("It keeps a round of its own. After noon its drone hoists Renn's dinner off the crate and onto its rack, and it takes the tin up to the relay by road, then brings yesterday's empty home.".into());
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
                card.about.push("Come up slowly and stop where they can see you.".into());
            } else {
                if p.sour() {
                    card.now.push(if p.lost_sleep() { "Has not forgiven you for that engine in the night." } else { "Has not forgiven your driving." }.into());
                    card.about.push(if p.open_to_a_word() { "They might still take a sorry." } else { "Saying sorry has worn thin. They would think better of you for bringing something they need, or for a good turn to somebody they talk to." }.into());
                }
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
                (ItemKind::Parcel, Some(e)) if e.stage == Stage::Waiting => format!("Parcel for {}", owner.clone().unwrap_or_default()),
                (ItemKind::Parcel, Some(e)) => cap(e.what.trim_start_matches("a ").trim_start_matches("an ")),
                (kind, _) => kind.facts().title.into(),
            };
            let sort = it.kind.facts().sort;
            card.kind = format!("{:.1} kg  \u{00b7}  {sort}", it.mass);
            card.now.push(item_now(game, i));
            if let Some(t) = game.tins.iter().find(|t| t.item == i) {
                card.now.push(if t.full { "Dinner is in it, under the red cloth.".into() } else { "Empty.".into() });
            }
            let ridden = ledger.rides.get(i).copied().unwrap_or(0.0);
            if ridden >= 20.0 {
                card.now.push(format!("It has ridden {} with you.", metres(ridden)));
            }
            card.about.extend(crate::scree::about(game, i));
            crate::drift::about(game, i, &mut card);
            crate::works::about(game, i, &mut card);
            if let Some(r) = game.runs.of(i) {
                let to = who(game, r.route.to);
                card.now.push(if r.packed {
                    format!("{} for {to}, {}.", cap(r.route.load), r.route.drop)
                } else {
                    format!("Empty. {} fills it again when {to} runs short.", cap(&who(game, r.route.from)))
                });
                card.about.push(r.route.use_line.into());
                match r.trips {
                    0 => {}
                    1 => card.about.push("You have brought one load of it.".into()),
                    n => card.about.push(format!("You have brought {n} loads of it.")),
                }
            }
            match it.kind {
                ItemKind::Battery => {
                    card.about.push("The pack that runs the Saltgrass Jetty charger. Set in the cradle beside the yellow post, it keeps the charger live for as long as it lies there.".into());
                    card.about.push(if game.jetty_powered() { "The charger is live.".into() } else { "The charger is dark without it.".into() });
                }
                ItemKind::Ball => {
                    if let Some(m) = game.kickabouts.with(&game.items, i) {
                        let side = |s: usize| m.captain(s).map_or("one side".to_string(), |p| format!("{}'s side", who(game, p)));
                        if m.score != [0, 0] {
                            card.now.push(format!("Today: {} {}, {} {}.", cap(&side(0)), m.score[0], side(1), m.score[1]));
                        }
                        match m.rover_goals {
                            0 => {}
                            1 => card.now.push("One of those went in off you.".into()),
                            n => card.now.push(format!("{n} of those went in off you.")),
                        }
                        card.about.push(if m.pitch.centre.x > 4500.0 { "It lives between the goalposts by the wool shed in Ramsfold.".into() } else { "It lives between the goalposts on the green, just off the jetty road.".into() });
                        if m.lost() {
                            card.about.push("There is no game without it.".into());
                        }
                    }
                }
                ItemKind::Cabbage => {
                    let owner = game.shopping.of(i).filter(|c| c.at != Whereabouts::Stall).and_then(|c| Some((c.at, c.who?)));
                    card.about.push(match owner {
                        Some((Whereabouts::Loose, p)) => format!("It got away from {}, who would be glad of it. Home is {}.", who(game, p), whereabouts(game, game.people[p].door)),
                        Some((_, p)) => format!("{} chose this one.", cap(&who(game, p))),
                        None => "Somebody will be along for it.".into(),
                    });
                    card.about.push("It is as round as a football and nobody has a bag. Mind the hill.".into());
                }
                ItemKind::Umbrella => {
                    if let Some(p) = game.umbrellas.of(i).filter(|u| u.at == Keeping::Loose).and_then(|u| u.who) {
                        card.about.push(format!("The wind had it off {}. Home is {}.", who(game, p), whereabouts(game, game.people[p].door)));
                    }
                    card.about.push("Keeps the rain off whatever is under it. In a gust it has ideas of its own.".into());
                }
                ItemKind::Tote => card.about.push("It lives at the end of the jetty with Ibuki's gear.".into()),
                ItemKind::Firewood => {
                    card.about.push("Set it down by a woodpile that has run low and somebody from the house puts it on.".into());
                    let short: Vec<String> = island::Town::ALL.into_iter().filter_map(|t| Some(format!("{}, {}", t.name(), uncap(&game.wood_line(t)?)))).collect();
                    if short.is_empty() {
                        card.about.push("Nobody is short of any just now.".into());
                    }
                    card.about.extend(short);
                }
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
                ItemKind::Wagon => {
                    let load = game.wagon_load(i);
                    let kg: f32 = load.iter().map(|&k| game.items[k].mass).sum();
                    card.now.push(match load.len() {
                        0 => "Empty.".into(),
                        1 => format!("{} is in it.", cap(&thing(game, load[0]))),
                        n => format!("{n} things in it, {kg:.1} kg."),
                    });
                    card.about.push("The depot's own, for more than a rack will take. Anybody may borrow it.".into());
                    card.about.push(if game.towing() == Some(i) {
                        "Its bar is on your hook. The bar is stiff, so it pushes as well as pulls. Back up slowly.".into()
                    } else {
                        "Back your tail up to its nose and the bar drops on the hook. With the bar up, its brakes are on.".into()
                    });
                }
                kind => {
                    if let Some(fitting) = crate::kit::Fitting::of(kind) {
                        if kind == ItemKind::Pennant {
                            card.title = format!("{} pennant", cap(crate::kit::pennant_colour(it.tag)));
                        }
                        if fitting == crate::kit::Fitting::Blower {
                            card.about.push(format!("Pulled off a dead generator and left at the Halfway Hut for whoever the climb is cooking. {}", fitting.does()));
                            card.about.push(format!("It is {:.1} kg on the lid, takes up rack floor and draws up to {:.0} W while it turns. The drive is in the tail: the nearer it stands to that, the better it cools.", it.mass, crate::kit::blower::DRAW_W));
                            card.about.push(BOLTS_ON.into());
                        } else if fitting == crate::kit::Fitting::Winch {
                            card.about.push(format!("Rescue gear, kept at the Halfway Hut for whoever needs it. {}", fitting.does()));
                            card.about.push(format!("It is {:.1} kg with {:.0} m of cord, which runs out the way it faces from a bumper or the lid. The hook holds fast round a fixed boulder, a post or a fence. Dug into turf it holds about what a cooler weighs, and a steady pull beds it deeper. It holds less in gravel, little in sand or bog, and it skates on bare rock and tar.", it.mass, crate::winch::LINE));
                            card.about.push(BOLTS_ON.into());
                        } else if fitting == crate::kit::Fitting::Pack {
                            card.now.push(if game.kit.has(fitting) && game.kit.loom.joined() { "It is wired in with the rover's own.".into() } else { format!("{:.0} Wh in it.", game.kit.pack_wh) });
                            card.about.push(format!("It ran the jetty charger until it was too tired for the job. It will still do for a rover. {}", fitting.does()));
                            card.about.push(format!("It is {:.1} kg, more than anything else that goes on the lid, so mind where it stands. A post fills it while it is on, and it keeps what it has when it comes off.", it.mass));
                            card.about.push(BOLTS_ON.into());
                        } else if fitting == crate::kit::Fitting::Axle {
                            card.about.push(format!("Off somebody's six-wheeled cooler that did not make it down the Goat Track. {}", fitting.does()));
                            card.about.push(format!("It is {:.1} kg with its motors, and they draw on the same battery. Get it to a charging post, on the lid or in a wagon, and take the spanners down.", it.mass));
                        } else if matches!(fitting, crate::kit::Fitting::Motors | crate::kit::Fitting::Generator | crate::kit::Fitting::Washer | crate::kit::Fitting::Rear | crate::kit::Fitting::Gearbox | crate::kit::Fitting::Controller | crate::kit::Fitting::Drone) {
                            if let Some(price) = game.owing(i) {
                                card.now.push(format!("For sale: {price} from the stores book. You have {}.", game.stores.credit));
                            }
                            card.about.push(format!("Off the mainland freighter. {}", crate::kit::Fitting::does_with(kind).unwrap_or_default()));
                            card.about.push("The spanners put it on, and that is when it is paid for. Jobs off the boards pay into the book.".into());
                        } else if fitting == crate::kit::Fitting::Tracks {
                            card.about.push(format!("Off the snow tractor that looked after the old telephone line over Gannet Neck. The tractor went for scrap. Nobody could think what to do with its shoes. {}", fitting.does()));
                            card.about.push(format!("They are {:.1} kg with the gear that steers them. The nearest spanners are on the charging post at the Long Sound.", it.mass));
                        } else if fitting == crate::kit::Fitting::Locks {
                            card.about.push(format!("Off the field buggy Ramsfold ran until the sheep could outpace it. Nobody there minds who has them. {}", fitting.does()));
                            card.about.push(BOLTS_ON.into());
                        } else if fitting == crate::kit::Fitting::Crane {
                            card.about.push(format!("Off your rover. {}", fitting.does()));
                            card.about.push("It cannot lift itself. Park beside it at a charging post and take the spanners down: it bolts down anywhere on the lid.".into());
                        } else {
                            card.about.push(format!("Off your rover. {}", fitting.does()));
                            card.about.push(if fitting == crate::kit::Fitting::Pennant && game.kit.has(fitting) {
                                "The spanners on a charging post put it up in place of the one flying now.".into()
                            } else {
                                "The spanners on a charging post put it on.".into()
                            });
                        }
                    }
                }
            }
            if let Some(e) = errand {
                if e.stage == Stage::Waiting && e.delivered.is_none() && !e.find {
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
        Subject::Otter(i) => {
            let Some(raft) = &game.otters else { return card };
            let otter = &raft.all[i];
            card.title = if otter.bold { "A young sea otter".into() } else if otter.pup { "A sea otter and her pup".into() } else { "A sea otter".into() };
            card.kind = "One of the raft in the kelp".into();
            card.now.push(
                match otter.doing {
                    otters::Doing::Resting => "On its back in the weed, paws up out of the cold.",
                    otters::Doing::Rolling => "Rolling over and over, seeing to its fur.",
                    otters::Doing::Diving => "Under.",
                    otters::Doing::Eating => "Eating a sea urchin off its own chest.",
                    otters::Doing::Swimming => "On its way somewhere.",
                    otters::Doing::Watching => "Head up, looking straight at you.",
                }
                .into(),
            );
            if otter.pup {
                card.about.push("The pup rides on her chest. It floats like a cork and cannot dive yet.".into());
            }
            card.about.push(if raft.came { "They mind hurry, splashing and lamps in the face. They do not mind a machine that stands still, and one of them likes it best when it wiggles its wheels.".into() } else { "They mind hurry, splashing and lamps in the face.".into() });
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
        Subject::Truck => {
            let Some(t) = &game.truck else { return card };
            card.title = "The island truck".into();
            card.kind = "A small pickup, older than it looks and not much better".into();
            card.now.push(format!("{}.", cap(&crate::truck::line(game))));
            let bed: Vec<String> = t.seats.iter().skip(1).flatten().map(|&i| who(game, i)).collect();
            if !bed.is_empty() {
                card.now.push(format!("Along for the ride: {}.", bed.join(", ")));
            }
            if t.rope.is_some() {
                card.now.push("You are on its rope. Hold the brake and the knot lets go.".into());
            }
            card.about.push(crate::truck::hours());
            card.about.push("Blink your lamps or wiggle your wheels at the roadside and it stops.".into());
        }
        Subject::Fixture(k) => fixture(game, k, &mut card),
        Subject::Notice(k, nail) => board::card(game, k, nail, &mut card),
        Subject::Track(x, z) => {
            track(game, track_at(x, z), &mut card);
            return card;
        }
    }
    // A card is about the load it asks for, so it has that load's past.
    let s = match s {
        Subject::Notice(k, nail) => board::job(game, k, nail).map_or(s, |job| Subject::Item(game.job_item(job))),
        s => s,
    };
    past(game, s, &mut card);
    card
}

fn track_at(x: i32, z: i32) -> Vec2 {
    Vec2::new(x as f32 + 0.5, z as f32 + 0.5) * marks::CELL
}

/// What the ground says about who has been over it.
fn track(game: &Game, at: Vec2, card: &mut Card) {
    let world = &game.world;
    let press = world.marks.near(at, 0.3).map_or(0.0, |m| m.1);
    let ground = world.land(at.x, at.y).surface;
    let (cx, cz) = marks::chunk_of(at);
    let passes = world.marks.passes(cx, cz);
    let sort = |who: Maker| match who {
        Maker::Rover | Maker::Bot | Maker::Wagon => "Wheel tracks",
        Maker::Person(_) => "Footprints",
        Maker::Sheep => "Hoofprints",
    };
    let sorts: Vec<&str> = passes.iter().map(|p| sort(p.who)).collect();
    let worn = ground == Surface::Grass && press > 0.4;
    card.title = match sorts.first() {
        _ if worn => "A worn path",
        Some(one) if sorts.iter().all(|s| s == one) => one,
        Some(_) => "Tracks",
        None => "Old tracks",
    }
    .into();
    card.kind = match ground {
        Surface::Grass if worn => "Turf rubbed down to the earth",
        Surface::Grass => "Pressed into the turf",
        Surface::Mud => "Pressed into the bog",
        Surface::Sand => "Pressed into the sand",
        Surface::Snow => "Pressed into the snow",
        _ => "Marks on loose ground",
    }
    .into();
    let wet = game.sky_at(at).wet > 0.45;
    if press > 0.8 {
        card.now.push("Dug out by wheels going round and not along.".into());
    }
    card.now.push(
        match ground {
            Surface::Grass if worn && wet => "Bare earth, and the wet has made grease of it. The grass beside it holds better.",
            Surface::Grass if worn => "Bare earth, dry and quick to roll on.",
            Surface::Grass => "The grass is only bent. Left alone it stands up again in a day or so.",
            Surface::Snow => "Packed firm: easier going than the snow beside it.",
            Surface::Sand if wet => "Wet and packed firm.",
            Surface::Sand => "Loose and dry.",
            Surface::Mud => "Churned up. There is better ground to either side.",
            _ => "Rain will take them out.",
        }
        .into(),
    );
    card.past = passes
        .iter()
        .rev()
        .map(|p| {
            let who = match p.who {
                Maker::Rover => "you".into(),
                Maker::Bot if game.bot.as_ref().is_some_and(|b| b.met) => bot::NAME.into(),
                Maker::Bot => "another cooler".into(),
                Maker::Wagon => "the wagon".into(),
                Maker::Person(i) if i < game.people.len() => who(game, i),
                Maker::Person(_) => "somebody".into(),
                Maker::Sheep => "a sheep".into(),
            };
            let mut who = who.chars();
            let who: String = who.next().into_iter().flat_map(char::to_uppercase).chain(who).collect();
            (stamp(p.t), format!("{who} came by, heading {}.", compass(Vec2::ZERO, Vec2::new(p.way.sin(), -p.way.cos()))))
        })
        .collect();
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
        Look::House if taproom::is(ob) => {
            card.title = cap(taproom::NAME);
            card.kind = "The village pub".into();
            let inside = game.people.iter().filter(|p| p.out_for_the_evening() && p.under() == Some(k)).count();
            card.now.push(match inside {
                0 => "Nobody in yet. It fills up once the fire has burned down, about eight.".into(),
                1 => "One in.".into(),
                n => format!("{n} in."),
            });
            if let Some(i) = tenant(game, ob) {
                let p = &game.people[i];
                card.now.push(format!("{} keeps it, and is {}.", cap(&who(game, i)), if p.doing == Doing::Indoors { p.home_line().unwrap_or("in") } else { "out in front" }));
            }
            card.about.push("Pull up at a window of an evening and listen. Whatever gets told to the room goes home with everybody in it.".into());
        }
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
                    card.kind = if ob.look == Look::Bunker { "An old bunker, lived in".into() } else { crate::homes::Home::of(&game.world, ob).called().into() };
                    let name = cap(&who(game, i));
                    if p.doing == Doing::Indoors {
                        let late = game.minute_of_day() >= 23.5 * 60.0 || game.minute_of_day() < 5.0 * 60.0;
                        card.now.push(match p.home_line().filter(|_| !late || p.in_sight()) {
                            Some(line) => format!("{name} is in, {line}."),
                            None if late => format!("{name} is in, and asleep."),
                            None => format!("{name} is in."),
                        });
                    } else {
                        card.now.push(format!("{name} is out, {} to the {}.", metres(p.at().distance(at)), compass(at, p.at())));
                    }
                    if ob.look == Look::House {
                        card.now.push(game.stove_line(k).into());
                    }
                    card.about.push("The lamp by the door stays lit all night. The windows are lit only while somebody who lives here is in and still up.".into());
                }
                None => {
                    card.title = "An empty house".into();
                    card.kind = crate::homes::Home::of(&game.world, ob).called().into();
                    card.now.push("Nobody lives here.".into());
                    card.about.push("There are more houses than people on the island.".into());
                }
            }
        }
        Look::Depot if ob.tint == island::STAVEWICK_MILL => {
            card.title = "Stavewick mill".into();
            card.kind = "Where the logs out of the valley are sawn and stacked to dry".into();
            let left = &game.runs.all[island::PLANKS_RUN];
            card.now.push(if left.packed { "A load of planks is tied up and waiting to go over the pass.".into() } else { "The next load is still drying.".into() });
        }
        Look::Sawhorse => {
            card.title = "The long saw".into();
            card.kind = "A log on trestles, and a saw with a handle at each end".into();
            let sawing = game.people.iter().filter(|p| p.doing == Doing::At(Act::Saw)).count();
            card.now.push(match sawing {
                0 => "Nobody is at it.".into(),
                1 => "It wants two, and there is one.".into(),
                _ => "Two of them have it going.".into(),
            });
            card.about.push("Each of them only ever pulls. Push, and it buckles, and you hear about it.".into());
        }
        Look::Logs => {
            card.title = "The log deck".into();
            card.kind = "Spruce off the valley sides, barked and stacked".into();
            card.about.push("Whatever comes down in the winter storms is dragged here before anybody fells a tree.".into());
        }
        Look::Depot if ob.tint == 2 => {
            card.title = island::WORKS.into();
            card.kind = "A tractor shed, and the bigger of the two workshops".into();
            card.now.push(rack_line(game));
            card.about.push("The welding bed takes a frame of any size, and the haul motor and the controller that goes with it are for sale on the counter. Anything put by at the depot is on the rack here too: the workshops send it over ahead of you.".into());
        }
        Look::Depot if east => {
            card.title = "Ramsfold wool shed".into();
            card.kind = "Where the clip is carded and baled".into();
            errand_at(game, island::BELT_ERRAND, card);
        }
        Look::Depot => {
            card.title = "Saltgrass Depot".into();
            card.kind = "The island's sorting shed and workshop".into();
            let waiting = game.errands.iter().filter(|e| !e.find && e.stage == Stage::Waiting && game.items[e.item].pos.xz().distance(at) < 40.0 && !game.aboard(e.item)).count();
            card.now.push(match waiting {
                0 => "Nothing waiting in the yard.".into(),
                1 => "One parcel waiting in the yard.".into(),
                n => format!("{n} parcels waiting in the yard."),
            });
            card.now.push(rack_line(game));
            card.about.push(format!("{} keeps the yard. Parcels wait on the asphalt until somebody is going their way. The hut came off the old airfield; drive in and the spanners, the charging lead and the parts for sale are all in reach.", cap(&who(game, island::MARO))));
        }
        Look::Charger => {
            card.title = "Charging post".into();
            card.kind = "Mains, from the settlement's own supply".into();
            card.now.push(if game.charging_from(at) { "Charging you now.".into() } else { "Live. Park close and it tops you up.".into() });
            card.about.push("A roll of spanners hangs on the post. Parked beside it, take them down to change the rover's setup: ride height, springs, wheelbase, gearing.".into());
        }
        Look::JettyCharger => {
            card.title = "Saltgrass Jetty charger".into();
            card.kind = "A yellow post with a battery cradle beside it".into();
            if game.jetty_powered() {
                card.now.push(if game.charging_from(at) { "Live, and charging you now.".into() } else { "Live: its battery is in the cradle.".into() });
            } else {
                card.now.push("Dark. There is no battery in its cradle.".into());
                if let Some(b) = game.item_of(ItemKind::Battery) {
                    card.now.push(format!("The battery: {}", uncap(&item_now(game, b))));
                }
            }
            if game.items.iter().any(|it| it.kind == ItemKind::SparePack && !it.carried && it.pos.xz().distance(at) < 3.0) {
                card.about.push("The worn-out pack it used to run on still stands beside it.".into());
            }
            card.about.push("It has no line to the village. It runs off whatever pack lies in the cradle, for as long as it lies there.".into());
        }
        Look::Skiff => {
            card.title = if game.people[island::TOVE].met { "Tove's skiff".into() } else { "A skiff".into() };
            let done = |e: usize| game.errands.get(e).is_some_and(|e| e.stage == Stage::Done);
            let (painted, paddle) = (done(island::PAINT_ERRAND), done(island::PADDLE_ERRAND));
            if game.skiff.afloat() {
                card.kind = "Red from bow to stern, and in the water".into();
                card.now.push(if game.skiff.crewed { "Out round the bay, Tove paddling.".into() } else { format!("Lying in the shallows west of the jetty. She takes it out about {} and again about {}.", ferry::hhmm(crate::skiff::OUTINGS[0].0 + 45.0), ferry::hhmm(crate::skiff::OUTINGS[1].0 + 45.0)) });
                card.about.push("It stood on trestles on the green, rubbed down to bare wood, until the paint came. The paddle it goes by lay on the shore of Mirror Tarn until somebody brought it down.".into());
            } else {
                card.kind = "Hauled out on trestles on the green".into();
                errand_at(game, island::PAINT_ERRAND, card);
                if paddle {
                    errand_at(game, island::PADDLE_ERRAND, card);
                }
                // What it is still waiting on, for anybody wondering what comes next.
                match (painted, paddle, game.skiff_drying()) {
                    (true, true, Some(hours)) if hours > 0.75 => card.now.push(format!("The paint wants another {} or so to dry. Then it goes in the water.", if hours < 1.5 { "hour".to_string() } else { format!("{:.0} hours", hours) })),
                    (true, true, _) => card.now.push("Dry, and nothing left to wait for. It goes down to the beach as soon as she has a quiet daylight hour for it.".into()),
                    (true, false, _) => card.now.push("Fit for the water, and nothing to put it through the water with. There is no paddle in it.".into()),
                    (false, true, _) => card.now.push("There is a paddle for it now. It wants only its paint.".into()),
                    (false, false, _) => {}
                }
            }
        }
        Look::Relay => {
            card.title = "Windy Saddle relay".into();
            card.kind = "A radio mast guyed against the wind".into();
            card.now.push("Its lamp is blinking: it is running.".into());
            card.about.push("Everything the islands say to each other goes by here. Tango TV comes off it by a dish on the shoulder above Saltgrass.".into());
        }
        Look::Dish => {
            crate::telly::dish_card(game, card);
            errand_at(game, island::RELAY_ERRAND, card);
        }
        Look::Telly => crate::telly::set_card(game, card),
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
        Look::Shelter => {
            card.title = "Ferry shelter".into();
            card.kind = "Three walls, a roof and a bench, for whoever is waiting".into();
            let waiting: Vec<String> = (0..game.people.len()).filter(|&i| game.people[i].waiting_at(east)).map(|i| who(game, i)).collect();
            card.now.push(sailing(game));
            card.now.push(match waiting.len() {
                0 => "Nobody waiting just now.".into(),
                _ => format!("Waiting here: {}.", waiting.join(", ")),
            });
            card.about.push("People go over to see friends, fetch the letters and hear the news, and come home on a later boat.".into());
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
        Look::Light => crate::light::tower_card(game, card),
        Look::TideClock => crate::light::clock_card(game, card),
        Look::Whale => crate::drift::whale_card(game, card),
        Look::Works => crate::works::notice(game, ob.tint as usize, card),
        Look::Leanto | Look::Shed => walls::card(game, k, card),
        Look::Woodpile => {
            card.kind = "Split spruce, stacked against the wall to stay dry".into();
            let pile = game.hearths.piles.iter().position(|p| p.ob == k);
            let Some((p, keeper)) = pile.and_then(|p| Some((p, game.keeps_fire(p)?))) else {
                card.title = "A woodpile".into();
                card.now.push("Nobody lives here to burn it.".into());
                return;
            };
            card.title = if game.people[keeper].met { format!("{}'s woodpile", game.people[keeper].name) } else { "Somebody's woodpile".into() };
            card.now = game.pile_lines(p);
            card.now.push(game.stove_line(game.hearths.piles[p].house).into());
            card.about.push("The stove burns a little of it morning and evening, and more in the wet. There are bundles at the depot and outside Stavewick mill for anybody who runs short.".into());
        }
        Look::Brazier => {
            card.title = "The fire barrel".into();
            card.kind = "Half an oil drum with holes punched in it, and benches with no backs".into();
            let round: Vec<&str> = game.people.iter().filter(|p| at_fire(p, at)).map(|p| if p.met { p.name } else { "a neighbour" }).collect();
            card.now.push(match round.as_slice() {
                [] => "Cold. Nobody is round it.".into(),
                [one] => format!("Lit. {} has it to themselves.", cap(one)),
                all => format!("Lit, with {} people round it.", all.len()),
            });
            card.about.push("Whoever is out first in the evening lights it. A back on a bench is no use to anybody with a tail.".into());
        }
        Look::Stall => {
            card.title = "Vegetable stall".into();
            card.kind = "A table, a bit of roof and a tin for the money".into();
            let left = game.items.iter().filter(|it| it.kind == ItemKind::Cabbage && it.carried && it.pos.xz().distance(at) < 1.0).count();
            card.now.push(match left {
                0 => "Sold out.".into(),
                1 => "One cabbage left.".into(),
                n => format!("{n} cabbages."),
            });
            card.about.push("Nobody minds it. You take one, put something in the tin and carry it home down the hill as best you can. It is filled again in the night.".into());
        }
        Look::JobBoard => {
            let town = island::Town::numbered(ob.tint);
            card.title = format!("{} job board", town.name());
            card.kind = "A card for everything that wants carrying".into();
            card.now = game.board_lines(town);
            if card.now.is_empty() {
                card.now.push("Nothing pinned up. Nobody is waiting on a load today.".into());
            }
            card.now.extend(game.wood_line(town));
            card.about.push("For whoever is going that way. Point at a card to read it. If nobody takes a regular load, a neighbour sees to it after a couple of nights.".into());
            if game.runs.trips() > 0 {
                card.about.push(format!("The chalk marks count the loads you have brought: {}.", game.runs.trips()));
            }
        }
        Look::Store => {
            let Some(r) = game.runs.all.get(ob.tint as usize) else { return };
            let (title, kind) = match r.route.icons[1] {
                crate::runs::Icon::Fish => ("Drying rack", "Three rails in the wind, for split fish"),
                crate::runs::Icon::Wool => ("Wool bin", "A slatted bin for carded wool"),
                crate::runs::Icon::Timber => ("Timber rack", "Planks laid flat on bearers, for whoever is mending something"),
                crate::runs::Icon::Loaf => ("Flour bin", "A lidded chest by the bakehouse door"),
                _ => ("Feed trough", "Tarred planks along the pen fence"),
            };
            card.title = title.into();
            card.kind = kind.into();
            card.now.push(game.store_line(ob.tint as usize).into());
            card.about.push(r.route.use_line.into());
            if r.packed {
                card.about.push(format!("More {} is waiting to be brought, {}.", r.route.load, r.route.pick));
            }
        }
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
