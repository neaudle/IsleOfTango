// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the glass says about whatever is being looked at. All of it is read off
//! the island as it stands and, for people and houses, off what has been written
//! down as it happened (`tango_core::pasts`). A thing has only its use and the state
//! it is in. Nothing here may be made up, or say what the island does not know.
//!
//! A new `Doing` or `Act` reads as being out and about until it has an arm in
//! `about`, and a new kind of thing is only called by its name until it has one
//! in `use_of`.

use super::Seen;
use tango_core::cargo::ItemKind;
use tango_core::game::{DAY, Game};
use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::pasts::{Event, Hand, Past, Whereabouts};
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
    House,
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
    let under = [house, &with].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
    let foot = match p.news.rover() {
        Some(true) => "Thinks well of you.",
        Some(false) => "Keeps an eye on you.",
        None => "",
    };
    Card { title: p.name.into(), under, now: about(game, who), lines: lines(game, game.pasts.of_person(who), "them"), foot: foot.into() }
}

fn thing(game: &Game, i: usize) -> Card {
    let it = &game.items[i];
    let holder = game.people.iter().position(|p| p.carrying == Some(i) || p.brolly.is_some_and(|b| b.item == i));
    let gift = game.gifts.of(i).map(|g| format!("It is for {}. ", game.house_name(g.to))).unwrap_or_default();
    let fence = game.fences.rails.iter().position(|r| r.board == Some(i)).map(|k| (game.fences.bays[k].house, game.fences.rails[k].nails));
    let now = if it.fitted {
        "On the rover, and in use.".into()
    } else if let Some(who) = holder {
        format!("{gift}{} has it.", game.people[who].name)
    } else if let Some((house, nails)) = fence {
        let holds = if nails > 0.6 { "The nails are sound." } else if nails > 0.25 { "The nails are working loose." } else { "It is hanging by a nail." };
        format!("Nailed up at {}. {holds}", or(game.house_name(house), "somebody's garden"))
    } else if game.aboard(i) {
        format!("{gift}You have it.")
    } else if it.carried {
        "In its place.".into()
    } else {
        let mended = game.fences.bays.iter().zip(&game.fences.rails).find(|(b, r)| r.board.is_none() && it.kind == ItemKind::Plank && b.put.at.distance(it.pos) < 12.0);
        let wanted = mended.map(|(b, _)| format!("There is a gap for it in the fence at {}.", game.house_name(b.house)));
        format!("{gift}{}", wanted.unwrap_or_else(|| format!("Lying {}.", at_there(game, it.pos.xz()))))
    };
    // The weight first, where it cannot be cut in two at the end of a line.
    let kg = if it.mass < 10.0 { format!("{:.1} kg.", it.mass) } else { format!("{:.0} kg.", it.mass) };
    let under = [&kg, use_of(it.kind)].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
    let berries = tango_core::berries::inside(it);
    let full = match it.kind {
        ItemKind::Basket if berries < 0.05 => " Empty.".into(),
        ItemKind::Basket => format!(" {berries:.1} kg of berries in it."),
        ItemKind::Peat => match tango_core::peat::wet(it) {
            _ if tango_core::peat::burns(it) => " Dry.",
            w if w < 0.6 => " Drying. It would only smoke.",
            _ => " Sodden, and heavy with it.",
        }
        .into(),
        _ => String::new(),
    };
    Card { title: it.kind.name().into(), under, now: now + &full, ..Card::default() }
}

fn home(game: &Game, house: usize) -> Card {
    let family: Vec<&str> = game.people.iter().filter(|p| p.house == Some(house)).map(|p| p.name).collect();
    let under = if family.is_empty() { "Nobody lives here.".into() } else { list(&family) };
    let mut now = Vec::new();
    match game.woodpiles.left(house) {
        Some(wood) if wood <= 0.0 => now.push(format!("No {} left.", fuel(game, house))),
        Some(wood) if wood < 1.5 => now.push(format!("{} is getting low.", capital(fuel(game, house)))),
        Some(_) => now.push(format!("{} by the wall.", capital(fuel(game, house)))),
        None => {}
    }
    let off = game.fences.bays.iter().zip(&game.fences.rails).filter(|(b, r)| b.house == house && r.board.is_none()).count();
    if off > 0 {
        now.push(format!("{off} {} off the fence.", if off == 1 { "board is" } else { "boards are" }));
    }
    let title = or(game.house_name(house), "A house");
    Card { title: title.into(), under, now: now.join(" "), lines: lines(game, game.pasts.of_house(house), HOME), foot: String::new() }
}

/// The rover's own is what everybody else has to tell of it.
fn rover(game: &Game) -> Card {
    let parts: Vec<String> = tango_core::rover::parts::fitted(&game.items).map(|(_, kind)| kind.name().to_lowercase()).collect();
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
    let now = if parts.is_empty() { String::new() } else { format!("Fitted with {}.", list(&parts)) };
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
    let house = |h: usize| or(game.house_name(h), "a neighbour's");
    let mine = p.house.is_some_and(|h| game.woodpiles.cold(h));
    let hungry = p.house.is_some_and(|h| game.supper.bare(h));
    match p.doing {
        Doing::Sprawled(_) | Doing::Rising(_) => return "Off their feet.".into(),
        Doing::Reeling(_) => return "Trying to stay upright.".into(),
        Doing::Boarding if p.berth().is_some() => return "Heading for the truck.".into(),
        Doing::Riding if p.driving() => return "Driving the truck.".into(),
        Doing::Riding if p.berth().is_some() => return "Getting a lift in the truck.".into(),
        Doing::Riding => return p.lift().map_or("Getting a lift.".into(), |r| format!("Getting a lift from you, as far as {}.", spot(game, r.to))),
        Doing::Boarding => return "Getting on your trailer.".into(),
        Doing::ToRover | Doing::Righting(_) => return "Coming to put you back on your wheels.".into(),
        Doing::ToPush | Doing::Pushing(_) => return "Giving you a push.".into(),
        Doing::Fumbling(_) | Doing::Chasing | Doing::Scooping(_) => return "After an umbrella that got away.".into(),
        Doing::Puffing(_) => return "Getting their breath back.".into(),
        Doing::Wrestling(_) => return "Arguing with an umbrella.".into(),
        Doing::Football | Doing::Kicking(_) => return "Playing football.".into(),
        Doing::Hooked => return "There is something on the line!".into(),
        Doing::Cheering(_) => return "Cheering.".into(),
        Doing::Showing(_) => return "Showing you which way it goes.".into(),
        _ => {}
    }
    if let Some(talk) = p.talk.filter(|t| !t.passing()) {
        return format!("Having a word with {}.", game.people[talk.with].name);
    }
    if let Some(i) = p.carrying.or(p.after()) {
        let (kind, got) = (game.items[i].kind, p.carrying.is_some());
        if let Some(g) = game.gifts.of(i) {
            return format!("Seeing to {} for {}.", if kind == ItemKind::Peat { "some peat".into() } else { format!("a {}", kind.name().to_lowercase()) }, house(g.to));
        }
        return match (kind, got) {
            (ItemKind::Fish, true) => "Taking a fish home.".into(),
            (ItemKind::Fish, false) => "Going to fetch a fish in.".into(),
            (ItemKind::Driftwood, true) => "Taking firewood home.".into(),
            (ItemKind::Driftwood, false) => "Going for some firewood they have seen.".into(),
            (ItemKind::Peat, _) if game.peats.busy(who) => "Putting what they cut out to dry.".into(),
            (ItemKind::Peat, true) => "Taking a dry load of peat home.".into(),
            (ItemKind::Peat, false) => "Going for a load of dry peat.".into(),
            (ItemKind::Plank, _) => "Mending the fence.".into(),
            (ItemKind::Ball, _) => "Seeing to the ball.".into(),
            (kind, true) => format!("Carrying a {}.", kind.name().to_lowercase()),
            (kind, false) => format!("Going for a {}.", kind.name().to_lowercase()),
        };
    }
    let act = p.act().or(p.bound_for().and_then(|(_, act)| act));
    match act {
        Some(Act::Fish) => format!("{}{}", if p.act().is_some() { "Fishing." } else { "Going fishing." }, if hungry { " There is nothing in at home." } else { "" }),
        Some(Act::Look) => format!("Looking for firewood.{}", if mine { " There is none left at home." } else { "" }),
        Some(Act::Cut) => format!("{} peat.{}", if p.act().is_some() { "Cutting" } else { "Off to cut some" }, if mine { " There is none left at home." } else { "" }),
        Some(Act::Pick) => format!("{} salmonberries.", if p.act().is_some() { "Picking" } else { "Off to pick" }),
        Some(Act::Visit) => {
            let to = p.bound_for().map(|(at, _)| at).or(p.drawn.map(|s| s.at));
            let why = if mine { ", as there is no fire at home" } else if hungry { ", as there is no supper at home" } else { "" };
            format!("Calling {}{why}.", to.map_or("on a neighbour".into(), |at| format!("at {}", spot(game, at))))
        }
        Some(Act::Football) => "Down at the green for a game.".into(),
        Some(Act::Watch) => "Waiting to see you fly.".into(),
        Some(Act::Pace) => "Pacing out how far you flew.".into(),
        Some(Act::Plant) => "Marking where you came down.".into(),
        _ if !p.outdoors() => "Indoors.".into(),
        _ if p.sheltering => "Getting in out of the rain.".into(),
        _ if p.bound_for().is_some_and(|(_, act)| act.is_none()) => "On the way home.".into(),
        _ => "Out and about.".into(),
    }
}

/// What a house keeps its stove in with.
fn fuel(game: &Game, house: usize) -> &'static str {
    if game.woodpiles.yards.iter().any(|y| y.house == house && y.peat) { "peat" } else { "firewood" }
}

/// What a thing does, for whoever has never had one.
fn use_of(kind: ItemKind) -> &'static str {
    match kind {
        ItemKind::Driftwood => "Burns in any stove.",
        ItemKind::Peat => "Burns in any stove, once it is dry.",
        ItemKind::Fish => "Supper, by any door.",
        ItemKind::Plank => "Mends a fence or a bridge.",
        ItemKind::Basket => "For berries. Go gently.",
        ItemKind::Umbrella => "Belongs to whoever is holding it.",
        ItemKind::Ball => "Wanted on the green.",
        ItemKind::BushTyres => "Bite in mud, turf and scree. They squirm on paving.",
        ItemKind::RoadTyres => "Sure on paving, lost in mud.",
        ItemKind::RallyMotor => "Pulls like mad, and mostly at the back.",
        ItemKind::StockMotor => "Mild, and easy to live with.",
        ItemKind::LongSprings => "Clear what would catch the belly, and lean on bends.",
        ItemKind::StockSprings => "Low and steady.",
        ItemKind::Floats => "Keep the deck dry on water. Wide and heavy ashore.",
        ItemKind::StepBoards => "Go down either side.",
        kind if kind.slot() == Some(tango_core::rover::parts::Slot::Hat) => "Fits Chompy.",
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
    let house = |h: usize| or(game.house_name(h), "a house");
    let there = || at_there(game, p.at);
    let one = |kind: ItemKind| match kind {
        ItemKind::Driftwood => "firewood".into(),
        ItemKind::Peat => "a load of peat".into(),
        _ => format!("a {}", kind.name().to_lowercase()),
    };
    // Of somebody by name it wants saying who did it, and of them it does not.
    let they = if whom == "them" { String::new() } else { format!("{whom} ") };
    let (sign, text) = match p.event {
        Event::Mended => (Some(Sign::Mend), format!("{} mended the fence", by("Somebody"))),
        Event::Broken => (Some(Sign::Break), format!("{} had a board off the fence", by("Something"))),
        Event::Sent { kind, to } => (Some(Sign::House), format!("{}sent {} to {}", if at_home { by("Somebody").to_owned() + " " } else { they }, one(kind), house(to))),
        Event::TakenIn { kind, sender } => {
            let from = sender.map_or(String::new(), |h| format!(" from {}", house(h)));
            // Whoever lives there only fetched it in off the step, or off the rack.
            let how = if p.rover() { "brought" } else { "took in" };
            (None, format!("{} {how} {}{from}", by("Somebody"), one(kind)))
        }
        Event::Rode { from, metres } => (Some(Sign::Rover), format!("{they}rode {} with you, {}", far(metres), from_there(game, from))),
        Event::Visited { house: h } => (Some(Sign::House), format!("{they}called at {}", house(h))),
        Event::Did(deed) => {
            let (sign, what) = match deed {
                Deed::Fell => (Sign::Fall, format!("{they}fell over")),
                Deed::Knocked => (Sign::Fall, format!("You knocked {whom} over")),
                Deed::Broken => (Sign::Break, if whom == "them" { "You broke their fence".into() } else { format!("You broke the fence of {whom}") }),
                Deed::Blown => (Sign::Wind, format!("{they}lost a fight with an umbrella")),
                Deed::Chased => (Sign::Wind, format!("{they}ran after an umbrella")),
                Deed::Celebrated => (Sign::Good, format!("{they}celebrated a goal")),
                Deed::Caught => (Sign::Person, format!("{they}landed a fish")),
                Deed::Lost => (Sign::Person, format!("{they}lost a fish. It was enormous")),
                Deed::Rescued => (Sign::Good, format!("{they}got you out of trouble")),
                Deed::Helped => (Sign::Good, format!("You did {whom} a good turn")),
                Deed::Flew => (Sign::Good, format!("{they}saw you fly")),
                Deed::Flopped => (Sign::Fall, format!("{they}saw you come down badly")),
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
