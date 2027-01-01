// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the glass says about whatever is being looked at. All of it is read off
//! the island as it stands and off what has been written
//! down as it happened (`tango_core::pasts`). Nothing here may be made up, or say what the island does not know.
//!
//! A new `Doing` or `Act` reads as being out and about until it has an arm in
//! `about`, and a new kind of thing is only called by its name until it has one
//! in `use_of`.

use super::Seen;
use tango_core::cargo::ItemKind;
use tango_core::game::{DAY, Game};
use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::pasts::{Event, Hand, Past, Whereabouts};
use tango_core::people::ask::Sense;
use tango_core::people::news::Deed;
use tango_core::people::{Act, Doing};

/// As many things that happened as there is room for.
const TOLD: usize = 5;
/// Whose past it is, in place of a name, when it is a house's.
const HOME: &str = "home";

/// The little picture beside a line.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sign {
    Rover,
    Person,
    Wind,
    Mend,
    Break,
    Fall,
    Good,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Line {
    pub sign: Sign,
    /// The rover had to do with it.
    pub ours: bool,
    pub text: String,
    pub when: String,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Card {
    pub title: String,
    /// Who or what that is.
    pub under: String,
    /// How it is with them now.
    pub now: String,
    /// What has happened, the latest first.
    pub lines: Vec<Line>,
    pub foot: String,
}

/// The card for this, as things stand.
pub fn card(game: &Game, on: Seen) -> Card {
    match on {
        Seen::Person(who) => person(game, who),
        Seen::Thing(item) => thing(game, item),
        Seen::House(house) => home(game, house),
        Seen::Rover => rover(game),
        Seen::Trailer => trailer(game),
    }
}

fn person(game: &Game, who: usize) -> Card {
    let p = &game.people[who];
    let family: Vec<&str> = game.people.iter().filter(|q| q.house == p.house && q.house.is_some() && q.name != p.name).map(|q| q.name).collect();
    let house = p.house.map_or("", |h| game.house_name(h));
    let with = if family.is_empty() { String::new() } else { format!("with {}", list(&family)) };
    let staying = p.guest.map(|_| if game.round(who) { format!("Round at {} for supper", or(house, "a neighbour's")) } else { format!("Staying at {house}") });
    let under = [staying.as_deref().unwrap_or(house), &with].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
    let foot = match p.news.rover() {
        Some(true) => "Thinks well of you.",
        Some(false) => "Keeps an eye on you.",
        None => "",
    };
    let friend = p.news.closest().map(|k| format!("Always has something to tell {}.", game.people[k].name));
    let foot = [foot, friend.as_deref().unwrap_or("")].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
    Card { title: p.name.into(), under, now: about(game, who), lines: lines(game, game.pasts.of_person(who), "them"), foot }
}

fn thing(game: &Game, i: usize) -> Card {
    let it = &game.items[i];
    let holder = game.people.iter().position(|p| p.carrying == Some(i) || p.brolly.is_some_and(|b| b.item == i));
    let now = if it.fitted.is_some() {
        "On the rover, and in use.".into()
    } else if let Some(who) = holder {
        format!("{} has it.", game.people[who].name)
    } else if game.aboard(i) {
        "You have it.".into()
    } else if it.carried {
        "In its place.".into()
    } else {
        format!("Lying {}.", at_there(game, it.pos.xz()))
    };
    // The weight first, where it cannot be cut in two at the end of a line.
    let kg = if it.mass < 10.0 { format!("{:.1} kg.", it.mass) } else { format!("{:.0} kg.", it.mass) };
    // The two sizes of wood trade places on the way down the cut.
    // Once fitted, the history and the work itself tell the rest.
    use tango_core::island::moor;
    let use_here = match it.tag.as_ref() {
        "hagg-end-ball" => "Kit and Nessa's ball. Hagg End green, up Kit's Cut from Creel Yard.",
        "creel-timber" | "creel-spare" if !it.carried && game.makings.all.iter().any(|m| m.plan().at == moor::TABLE && !m.done()) =>
            "A whole bench for the table beside the pitch at Hagg End.",
        "green-board" | "green-spare" if !it.carried && game.boats.all.iter().any(|b| b.strand().0 == moor::BOAT && b.boards.contains(&None)) =>
            "Just long enough to patch the boat at Creel Yard, down Kit's Cut.",
        _ => use_of(it.kind),
    };
    let under = [&kg, use_here].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
    let lines = game.pasts.of_item(i).rev().take(TOLD).map(|p| line(game, p, "it")).collect();
    let now = if it.kind == ItemKind::Basket { format!("{now} {:.1} kg of salmonberries.", tango_core::berries::inside(it)) } else { now };
    Card { title: it.kind.name().into(), under, now, lines, ..Card::default() }
}

fn home(game: &Game, house: usize) -> Card {
    let family: Vec<&str> = game.people.iter().filter(|p| p.lives_at() == Some(house)).map(|p| p.name).collect();
    let mut now: Vec<String> = Vec::new();
    let round: Vec<&str> = game.guests(house).map(|i| game.people[i].name).collect();
    match (round.len(), game.supper.pots.get(&house)) {
        (0, None) => {}
        _ if game.eats_out(house) => now.push("Having supper out at the table.".into()),
        (0, Some(pot)) => now.push(format!("{}, and enough for {}.", if pot.fruit == 0.0 { "Fish for supper" } else if pot.kg > 0.0 { "Fish and salmonberries for supper" } else { "Salmonberries for dessert" }, if pot.seats() == 1 { "one more" } else { "company" })),
        (1, _) => now.push(format!("{} is round for supper.", round[0])),
        _ => now.push(format!("{} are round for supper.", list(&round))),
    }
    match game.siding.state(&game.world, house) {
        (0, 0) => {}
        (0, _) => now.push("Patched with a board off something else.".into()),
        (1, _) => now.push("There is a board off the wall.".into()),
        (n, _) => now.push(format!("There are {n} boards off the walls.")),
    }
    let title = or(game.house_name(house), "A house");
    Card { title: title.into(), under: list(&family), now: now.join(" "), lines: lines(game, game.pasts.of_house(house), HOME), foot: String::new() }
}

/// Wheels that all match are said once.
fn wheels_together(game: &Game, parts: Vec<String>) -> Vec<String> {
    let on: Vec<ItemKind> = tango_core::rover::parts::fitted(&game.items).map(|(_, _, kind)| kind).collect();
    let wheels: Vec<ItemKind> = on.iter().copied().filter(|k| k.is_wheel()).collect();
    if wheels.len() < 2 || wheels.iter().any(|k| *k != wheels[0]) {
        return parts;
    }
    let others = parts.into_iter().zip(on).filter(|(_, kind)| !kind.is_wheel()).map(|(name, _)| name);
    std::iter::once(format!("{} {}s", wheels.len(), wheels[0].name().to_lowercase())).chain(others).collect()
}

/// The rover's own is what everybody else has to tell of it.
fn rover(game: &Game) -> Card {
    let parts: Vec<String> = tango_core::rover::parts::fitted(&game.items).map(|(_, slot, kind)| {
        let name = kind.name().to_lowercase();
        if kind.has_a_choice() { format!("{name} ({})", slot.name().replace('-', " ")) } else { name }
    }).collect();
    let parts = wheels_together(game, parts);
    let mut all: Vec<Line> = Vec::new();
    let mut pasts: Vec<(f64, Line)> = Vec::new();
    for (who, p) in game.people.iter().enumerate() {
        pasts.extend(game.pasts.of_person(who).iter().filter(|q| q.rover()).map(|q| (q.when, line(game, q, p.name))));
    }
    for house in game.supper.kitchens.iter().map(|k| k.house) {
        let brought = |q: &&Past| q.rover() && matches!(q.event, Event::TakenIn { .. });
        pasts.extend(game.pasts.of_house(house).iter().filter(brought).map(|q| {
            let l = line(game, q, HOME);
            (q.when, Line { text: format!("{} to {}", l.text, or(game.house_name(house), "a house")), ..l })
        }));
    }
    pasts.sort_by(|a, b| b.0.total_cmp(&a.0));
    all.extend(pasts.into_iter().take(TOLD).map(|p| p.1));
    let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
    let spec = &game.rover.spec;
    let bare = spec.wheels.iter().filter(|w| w.tyre.is_none()).count();
    let gone: Vec<&str> = [(bare == 1, "a wheel"), (bare > 1, "some wheels"), (spec.pull == 0.0, "a motor"), (!spec.has_bed(), "a bed")]
        .into_iter().filter(|(gone, _)| *gone).map(|(_, what)| what).collect();
    let mut now = if parts.is_empty() { "A bare frame.".into() } else { format!("Fitted with {}.", list(&parts)) };
    if !gone.is_empty() {
        now += &format!(" Wants {}.", list(&gone));
    }
    Card { title: "Your rover".into(), under: format!("{} on the clock", far(game.rover.odometer as f32)), now, lines: all, foot: String::new() }
}

fn trailer(game: &Game) -> Card {
    let Some(t) = &game.trailer else { return Card::default() };
    let load = (0..game.items.len()).filter(|&i| game.on_trailer(i)).count();
    let what = match load {
        0 => "Nothing on it.".into(),
        1 => "One thing on it.".into(),
        n => format!("{n} things on it."),
    };
    let how = if t.hitched { "On behind you.".into() } else { format!("Standing {}.", at_there(game, t.body.pos.xz())) };
    Card { title: "The trailer".into(), under: "Its wheels are driven too.".into(), now: format!("{how} {what}"), ..Card::default() }
}

/// What somebody is at, and what for.
pub fn about(game: &Game, who: usize) -> String {
    let p = &game.people[who];
    match p.doing {
        Doing::Sprawled(_) | Doing::Rising(_) => return "Off their feet.".into(),
        Doing::Reeling(_) => return "Trying to stay upright.".into(),
        Doing::Riding if game.outings.busy(who) => {}
        Doing::Riding => return p.lift().map_or("Getting a lift.".into(), |r| format!("Getting a lift from you, as far as {}.", spot(game, r.to))),
        Doing::Boarding => return "Getting on your trailer.".into(),
        Doing::ToRover | Doing::Righting(_) => return "Coming to put you back on your wheels.".into(),
        Doing::ToPush | Doing::Pushing(_) => return "Giving you a push.".into(),
        Doing::Fumbling(_) | Doing::Chasing | Doing::Scooping(_) => return "After an umbrella that got away.".into(),
        Doing::Puffing(_) => return "Getting their breath back.".into(),
        Doing::Wrestling(_) => return "Arguing with an umbrella.".into(),
        Doing::Football | Doing::Kicking(_) => return "Playing football.".into(),
        Doing::Cheering(_) => return "Cheering.".into(),
        Doing::Sunk(_) => return "Having let one in.".into(),
        Doing::Boating => return boating(game, who).into(),
        Doing::Swinging => return if p.body.is_some() { "On the swing." } else { "Pushing the swing." }.into(),
        _ if p.plea.is_some() => return asking(game, who),
        Doing::Showing(_) => return "Showing you which way it goes.".into(),
        _ => {}
    }
    if let Some(o) = game.outings.of(who) {
        use tango_core::outings::Stage;
        // They would have told you what it is called.
        let place = game.view_at(o.to).map_or("a view", |v| v.name);
        match o.stage {
            Stage::Hailing => return format!("Has never seen {}, and would like to.", mid(place)),
            Stage::Going => return format!("Off to see {}.", mid(place)),
            Stage::Laying { .. } => return "Leaving a stone, to say they were here.".into(),
            Stage::Looking => {}
        }
    }
    if let Some(talk) = p.talk.filter(|t| !t.passing()) {
        return format!("Having a word with {}.", game.people[talk.with].name);
    }
    if let Some(i) = p.carrying.or(p.after()) {
        let (kind, got) = (game.items[i].kind, p.carrying.is_some());
        return match (kind, got) {
            (ItemKind::Basket, _) if game.berries.trips.iter().any(|t| t.who == who && t.leg == tango_core::berries::Leg::Out) => "Off to pick salmonberries. Follow along!".into(),
            (ItemKind::Basket, _) => "Taking the basket back.".into(),
            (ItemKind::Fish, true) => "Taking a fish home.".into(),
            (ItemKind::Fish, false) => "Going to fetch a fish in.".into(),
            (ItemKind::Ball, _) => "Seeing to the ball.".into(),
            (ItemKind::Engine, _) => "Seeing to an engine for the boat.".into(),
            (ItemKind::GlassFloat, true) => "Has just the place for that.".into(),
            (ItemKind::GlassFloat, false) => "Going to see what the gale left.".into(),
            (ItemKind::Plank, _) if game.boats.busy(who) => "Seeing to a board for the boat.".into(),
            (ItemKind::Plank, true) => "Putting a board up where there is one off.".into(),
            (ItemKind::Plank, false) => "Going for a board, to mend the wall.".into(),
            (ItemKind::Timber, got) if game.makings.busy(who) => match (p.nailing().is_some(), got) {
                (true, _) => "Nailing it down.".into(),
                (_, true) => "Knows just where that goes.".into(),
                _ => "Going for a timber, for the table.".into(),
            },
            (ItemKind::Cookpot, true) => match game.supper.feast.as_ref().map(|f| f.stage) {
                Some(tango_core::feast::Stage::Back) => "Taking the pot home.".into(),
                _ => "Bringing supper out to the table.".into(),
            },
            (ItemKind::Cookpot, false) => "Seeing to the pot.".into(),
            (kind, true) => format!("Carrying a {}.", kind.name().to_lowercase()),
            (kind, false) => format!("Going for a {}.", kind.name().to_lowercase()),
        };
    }
    let act = p.act().or(p.bound_for().and_then(|(_, act)| act));
    match act {
        Some(Act::Pick) => format!("{} salmonberries.", if p.act().is_some() { "Picking" } else { "Off to pick" }),
        Some(Act::Paint) => if p.act().is_some() { "Painting the bottom of the boat." } else { "Going down to see to the boat." }.into(),
        Some(Act::Crew) if game.boats.of(who).is_some_and(|b| b.mate.is_some_and(|m| m.who == who)) => "Going along in the boat.".into(),
        Some(Act::Crew) if game.boats.of(who).is_some_and(|b| b.abroad) => "Taking the boat home.".into(),
        Some(Act::Crew) => "Taking the boat out.".into(),
        Some(Act::Football) => "Down at the green for a game.".into(),
        Some(Act::Watch) => "Waiting to see you fly.".into(),
        Some(Act::Soak) if p.act().is_some() => "Warming their feet.".into(),
        Some(Act::Soak) => "Off to put their feet in hot water.".into(),
        Some(Act::Swing) if p.act().is_some() => "Waiting for a go on the swing.".into(),
        Some(Act::Swing) => "Off to the swing.".into(),
        Some(Act::Pace) => "Pacing out how far you flew.".into(),
        Some(Act::Plant) => "Marking where you came down.".into(),
        Some(Act::View) => "Taking it all in.".into(),
        Some(Act::Table) if p.bowl.is_some() => "Having supper at the table.".into(),
        Some(Act::Table) if p.act().is_none() && game.sitting.of(who).is_some_and(|place| game.served(place.at).is_some()) => "There is supper on the table, and room.".into(),
        Some(Act::Table) if p.act().is_some() => match game.sitting.of(who).map_or(0, |place| place.sat().count()) {
            0 | 1 => "Sitting at the table, to see who comes.",
            _ => "Sitting at the table with the neighbours.",
        }
        .into(),
        Some(Act::Table) => "Off to sit at the table.".into(),
        Some(Act::Bench) => {
            let other = game.sitting.of(who).and_then(|place| place.sat().find(|&k| k != who)).map(|k| game.people[k].name);
            match (other, p.act().is_some()) {
                (Some(name), true) => format!("Sitting with {name}."),
                (Some(name), false) => format!("Going over to sit with {name}."),
                (None, true) => "Taking the weight off.".into(),
                (None, false) => "Stopping for a sit down.".into(),
            }
        }
        _ if !p.outdoors() && game.round(who) => "Having supper with the neighbours.".into(),
        _ if !p.outdoors() => "Indoors.".into(),
        _ if p.sheltering && game.weather.gale(game.clock) > 0.0 => "Getting in out of the gale.".into(),
        _ if p.sheltering => "Getting in out of the rain.".into(),
        _ if game.round(who) => format!("Off to supper at {}.", or(p.house.map_or("", |h| game.house_name(h)), "a neighbour's")),
        _ if p.bound_for().is_some_and(|(_, act)| act.is_none()) => "On the way home.".into(),
        _ => "Out and about.".into(),
    }
}

/// A name in the middle of a line.
fn mid(name: &str) -> String {
    name.strip_prefix("The ").map_or(name.to_owned(), |rest| format!("the {rest}"))
}

/// What they want the rover for.
fn asking(game: &Game, who: usize) -> String {
    let Some(plea) = game.people[who].plea else { return String::new() };
    let boat = game.boats.all.iter().any(|b| b.pos.distance(plea.goes) < 1.0);
    if let Some(shown) = plea.shown {
        let bridge = || game.works.iter().any(|w| w.places.iter().any(|p| p.at.distance(plea.goes) < 0.1));
        return match (shown.sense, plea.what) {
            (Sense::Funny, _) => "Cannot keep a straight face.",
            (Sense::NoIdea, _) => "Has no idea what you want done with that.",
            (_, ItemKind::Lamb) => "Knows whose lamb that is.",
            (_, ItemKind::Ball) => "Knows which green that came off.",
            (_, ItemKind::Timber) => "Knows somebody who is making a table.",
            (_, ItemKind::Engine) => "Knows the boat that belongs to.",
            (_, ItemKind::GlassFloat) => "Knows a door that could do with that.",
            (_, ItemKind::Plank) if boat => "Knows a boat that could do with that.",
            (_, ItemKind::Plank) if bridge() => "Knows a bridge that could do with that.",
            (_, ItemKind::Plank) => "Knows a wall that could do with that.",
            (_, ItemKind::Fish) => "Would find room for that indoors.",
            (_, ItemKind::Cookpot) => "That is somebody's supper.",
            (_, ItemKind::Umbrella) if plea.goes.xz().distance(tango_core::island::START) >= 0.1 => "Knows whose door that belongs by.",
            _ => "Has seen that at the depot.",
        }
        .into();
    }
    let (wants, goes) = match plea.what {
        ItemKind::Lamb => ("Wants a lamb fetched home.", "Showing you where the sheep are."),
        ItemKind::Ball => ("Wants their ball back.", "Showing you the way to the green."),
        ItemKind::Timber => ("Wants a timber, for the table on the grass.", "Showing you where the table is going to be."),
        ItemKind::Engine => ("Wants the engine for the boat.", "Showing you where the engine goes."),
        _ if boat => ("Wants a board for the boat.", "Showing you where a board goes on the boat."),
        _ => ("Wants a board for the hole in the wall.", "Showing you where a board goes on the wall."),
    };
    match (plea.brought, plea.seen) {
        (true, _) => goes.into(),
        (_, Some(at)) => format!("{wants} The last they saw was {}.", at_there(game, at.xz())),
        _ => format!("{wants} They have not seen one about."),
    }
}

fn boating(game: &Game, who: usize) -> &'static str {
    use tango_core::boats::Leg;
    let boat = game.boats.of(who);
    match boat.and_then(|b| b.crew).map(|c| c.leg) {
        Some(Leg::Crossing(_) | Leg::Back(_)) if boat.is_some_and(|b| b.over) => "Crossing the sound.",
        Some(Leg::Turning(_)) => "Turning the boat over.",
        Some(Leg::Shoving) => "Getting the boat down to the water.",
        Some(Leg::Fishing(_)) if game.people[who].rod.is_some_and(|r| r.fights()) => "There is something on the line!",
        Some(Leg::Fishing(_)) => "Fishing from the boat.",
        Some(Leg::Back(_)) => "Rowing home.",
        Some(Leg::Landing(_) | Leg::Hauling) => "Getting the boat up the beach.",
        _ => "Rowing out.",
    }
}

/// What a thing does, for whoever has never had one.
fn use_of(kind: ItemKind) -> &'static str {
    match kind {
        ItemKind::Fish => "Supper, by any door. The bigger it is, the more come round for it.",
        ItemKind::Basket => "Park by a front door to share the berries. Take corners gently.",
        ItemKind::Cookpot => "For a whole table. It has to stay the right way up.",
        ItemKind::Plank => "Mends a bridge, a wall or a boat.",
        ItemKind::Timber => "Thick enough to sit on, or to eat off. Heavy.",
        ItemKind::PaintPot => "The lid is long gone. Mind how you go.",
        ItemKind::Umbrella => "Catches the wind, and takes whoever holds it along.",
        ItemKind::Ball => "Wanted on the green.",
        ItemKind::Lamb => "Biscuit. Belongs with the sheep at Woolgather, and thinks otherwise.",
        ItemKind::Sandbag => "A good weight for throwing. Mind the roofs.",
        ItemKind::GlassFloat => "Came in with a gale. Looks well by a door.",
        ItemKind::Engine => "Goes on the back of a boat, and takes it further.",
        ItemKind::BushWheel => "Bites in mud, turf and scree. Squirms on paving. There are four.",
        ItemKind::PaddleWheel => "The scoops need air on the way back up. Fit floats, then steer with both pedals up to spin on the spot.",
        ItemKind::SwivelWheel => "Fit a pair for tight turns. On a short rover without jets or wings, try a diagonal crab walk.",
        ItemKind::RoadWheel => "Sure on paving, lost in mud. Any hub will take it.",
        ItemKind::RallyMotor => "Pulls like mad, and mostly at the back.",
        ItemKind::Clockwork => "Rolling backwards winds it up. The pedal lets it go.",
        ItemKind::StockMotor => "Mild, and easy to live with.",
        ItemKind::Float => "Holds up the end or side it's on. With a pair, follow the skerries south from the Nab to Selkie Landing.",
        ItemKind::LadderFrame => "Links on behind. More bed, two more hubs, and wide on bends.",
        ItemKind::Flatbed => "Lies over the frame, and keeps what is on it there.",
        ItemKind::PulseJet => "Pushes from wherever it is bolted. Dull red is fine. White is not.",
        ItemKind::GullWing => "Ride the wind along a cliff. Try floats under the wings and a jet on the tail.",
        ItemKind::SpringLeg => "Kicks the ground from wherever it is bolted. A pair leaps. One is anybody's guess.",
        kind if kind.is_hat() => "Fits Chompy.",
        _ => "",
    }
}

/// `whom` is what they are called where it was done to them.
fn lines(game: &Game, log: &[Past], whom: &str) -> Vec<Line> {
    log.iter().rev().take(TOLD).map(|p| line(game, p, whom)).collect()
}

fn line(game: &Game, p: &Past, whom: &str) -> Line {
    // Of a house, it is somebody who lives there.
    let at_home = whom == HOME;
    let whom = match p.by {
        Hand::Person(who) if at_home => game.people.get(who).map_or("somebody", |p| p.name),
        _ => whom,
    };
    let by = |nobody: &'static str| match p.by {
        Hand::Rover => "You",
        Hand::Person(who) => game.people.get(who).map_or(nobody, |p| p.name),
        Hand::Wind => "The wind",
        Hand::Nobody => nobody,
    };
    let there = || at_there(game, p.at);
    // Of somebody by name it wants saying who did it, and of them it does not.
    let they = if whom == "them" { String::new() } else { format!("{whom} ") };
    let (sign, text) = match p.event {
        Event::WashedUp => (Some(Sign::Wind), format!("Washed ashore {}", there())),
        Event::Caught => (None, format!("{} caught it {}", by("Somebody"), there())),
        Event::Carried { from, metres } => {
            let distance = far(metres);
            (None, format!("{} carried it {distance} {}", by("Somebody"), from_there(game, from)))
        }
        Event::Mended => (Some(Sign::Mend), format!("{} nailed a board up", by("Somebody"))),
        Event::Planked => (Some(Sign::Mend), format!("{} nailed a board on the boat", by("Somebody"))),
        Event::Engine => (Some(Sign::Mend), format!("{} hung an engine on the boat", by("Somebody"))),
        Event::Made => (Some(Sign::Mend), format!("{} nailed a timber on the table", by("Somebody"))),
        Event::Found => (Some(Sign::Good), "Biscuit the lamb came home".into()),
        Event::Folded => (Some(Sign::Good), "The whole flock went into the fold".into()),
        Event::Shorn => (Some(Sign::Good), format!("{} sheared the sheep", by("Somebody"))),
        Event::Broken => (Some(Sign::Break), format!("{} had a board off", by("Something"))),
        Event::TakenIn { kind } => {
            // Whoever lives there only fetched it in off the step, or off the rack.
            let how = if p.rover() { "brought" } else { "took in" };
            (None, format!("{} {how} a {}", by("Somebody"), kind.name().to_lowercase()))
        }
        Event::CameRound { more: 0 } => (Some(Sign::Good), format!("{} came round for supper", by("Somebody"))),
        Event::CameRound { more } => (Some(Sign::Good), format!("{} and {more} more came round for supper", by("Somebody"))),
        Event::Rode { from, metres } => (Some(Sign::Rover), format!("{they}rode {} with you, {}", far(metres), from_there(game, from))),
        Event::Did(deed) => {
            let (sign, what) = match deed {
                Deed::Fell => (Sign::Fall, format!("{they}fell over")),
                Deed::Knocked => (Sign::Fall, format!("You knocked {whom} over")),
                Deed::Broken => (Sign::Break, if whom == "them" { "You had a board off their house".into() } else { format!("You had a board off the house of {whom}") }),
                Deed::Blown => (Sign::Wind, format!("{they}lost a fight with an umbrella")),
                Deed::Chased => (Sign::Wind, format!("{they}ran after an umbrella")),
                Deed::Celebrated => (Sign::Good, format!("{they}celebrated a goal")),
                Deed::Caught => (Sign::Person, format!("{they}landed a fish")),
                Deed::Lost => (Sign::Person, format!("{they}lost a fish. It was enormous")),
                Deed::Rescued => (Sign::Good, format!("{they}got you out of trouble")),
                Deed::Helped => (Sign::Good, format!("You did {whom} a good turn")),
                Deed::Flew => (Sign::Good, format!("{they}saw you fly")),
                Deed::Flopped => (Sign::Fall, format!("{they}saw you come down badly")),
                Deed::Launched => (Sign::Good, format!("{they}put the boat back in the water")),
                Deed::Crossed => (Sign::Good, format!("{they}came over the water")),
                Deed::Swung => (Sign::Good, format!("{they}had a go on the swing")),
                Deed::Soaked => (Sign::Good, format!("{they}had a soak")),
                Deed::Finished => (Sign::Mend, format!("{they}finished the table")),
                Deed::Sat => (Sign::Good, format!("{they}sat at the table")),
                Deed::Viewed => (Sign::Good, format!("{they}saw the view")),
                _ => (Sign::Person, format!("{they}was busy")),
            };
            // Of a house, there is no need to say where.
            (Some(sign), if at_home { what } else { format!("{what} {}", there()) })
        }
    };
    let hand = match p.by {
        Hand::Rover => Sign::Rover,
        Hand::Wind => Sign::Wind,
        _ => Sign::Person,
    };
    Line { sign: sign.unwrap_or(hand), ours: p.rover(), text: capital(&text), when: when(game.clock, p.when) }
}

fn when(now: f64, then: f64) -> String {
    let (days, hours) = ((now / DAY).floor() - (then / DAY).floor(), (now - then) / 3600.0);
    match () {
        _ if hours < 0.7 => "just now".into(),
        _ if hours < 1.5 => "an hour ago".into(),
        _ if hours < 12.0 => format!("{hours:.0} hours ago"),
        _ if days < 1.0 => "today".into(),
        _ if days < 2.0 => "yesterday".into(),
        _ => format!("{days:.0} days ago"),
    }
}

fn far(metres: f32) -> String {
    if metres < 950.0 { format!("{:.0} m", metres.max(1.0)) } else { format!("{:.1} km", metres / 1000.0) }
}

/// Which way that is, on a map with north at the top.
fn bearing(d: Vec2) -> &'static str {
    let eighth = (d.x.atan2(-d.y) / std::f32::consts::FRAC_PI_4).round().rem_euclid(8.0) as usize;
    ["north", "north-east", "east", "south-east", "south", "south-west", "west", "north-west"][eighth.min(7)]
}

fn called(game: &Game, at: Vec2) -> Result<(&'static str, String), &'static str> {
    match game.whereabouts(at) {
        Whereabouts::House(name) => Ok(("by", name.into())),
        Whereabouts::Place(name) => Ok(("at", name.into())),
        Whereabouts::Beyond(name, off) => Ok(("", format!("{} of {name}", bearing(off)))),
        Whereabouts::Unknown => Err("somewhere you have not been"),
    }
}

fn at_there(game: &Game, at: Vec2) -> String {
    called(game, at).map_or_else(str::to_owned, |(how, name)| format!("{how} {name}").trim().to_owned())
}

fn from_there(game: &Game, at: Vec2) -> String {
    format!("from {}", spot(game, at))
}

fn spot(game: &Game, at: Vec2) -> String {
    called(game, at).map_or_else(str::to_owned, |(_, name)| name)
}

fn or<'a>(name: &'a str, otherwise: &'a str) -> &'a str {
    if name.is_empty() { otherwise } else { name }
}

fn list(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [one] => (*one).into(),
        [most @ .., last] => format!("{} and {last}", most.join(", ")),
    }
}

fn capital(text: &str) -> String {
    let mut all = text.chars();
    all.next().map_or(String::new(), |c| c.to_uppercase().chain(all).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directions_and_times_read_as_anybody_would_say_them() {
        assert_eq!([Vec2::NEG_Y, Vec2::X, Vec2::Y, Vec2::NEG_X].map(bearing), ["north", "east", "south", "west"]);
        assert_eq!(bearing(Vec2::new(-1.0, -1.0)), "north-west");
        let noon = 5.0 * DAY + 12.0 * 3600.0;
        assert_eq!(when(noon, noon - 600.0), "just now");
        assert_eq!(when(noon, noon - 3.0 * 3600.0), "3 hours ago");
        assert_eq!(when(noon, noon - 20.0 * 3600.0), "yesterday");
        assert_eq!(when(noon, noon - 4.0 * DAY), "4 days ago");
        assert_eq!(list(&["Tove", "Pell", "Joss"]), "Tove, Pell and Joss");
    }
}
