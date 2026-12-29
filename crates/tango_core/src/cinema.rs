// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Cinema Tango: somebody to point a camera at, and where to stand it.
//!
//! Nothing here is staged. `stories` reads the island as it stands and says
//! who is doing something worth a look; the `Director` keeps a camera on one
//! of them, the way a small film crew would: a wide shot to say where, a
//! closer one to say what, both parties in frame when a thing changes hands,
//! and room ahead of anybody who is going somewhere. It only looks. Watching
//! changes nothing on the island.

use crate::bot::{self, Leg};
use crate::cargo::ItemKind;
use crate::flock;
use crate::game::{Game, TIME_RATE, sun_height};
use crate::island;
use crate::people::{Act, Doing, Resident, Stage, rooms, taproom};
use crate::world::{Obstacle, World};
use glam::{Vec2, Vec3};

/// Who or what a story is about.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Subject {
    Person(usize),
    /// The depot's cooler on its round.
    Bot,
    Flock,
    /// The sea otters in the crook of the bay.
    Otters,
    Ferry,
    /// The island truck, meeting the boats.
    Truck,
    /// The player's own rover, seen from outside.
    Rover,
    /// Nobody: a place, for when the island is quiet.
    Place(usize),
}

/// What kind of picture the moment wants.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scene {
    /// At work in one spot.
    Still,
    /// Going somewhere.
    Travel,
    /// Two parties and whatever passes between them.
    Pair,
    /// At home, with the camera in the room or up at the glass.
    Room,
    /// Behind a door, or up in bed: the house stands in for them.
    Home,
    Vista,
}

/// One thing going on, as a viewer would have it described.
#[derive(Clone, Debug)]
pub struct Story {
    pub subject: Subject,
    /// How much it is worth watching, 0 to 1.
    pub pull: f32,
    pub name: String,
    /// What a neighbour would say they do.
    pub role: String,
    /// What they are doing this minute.
    pub line: String,
    pub scene: Scene,
    /// The middle of what should be in frame.
    pub at: Vec3,
    pub vel: Vec3,
    /// Which way they face, flat.
    pub facing: Vec3,
    /// How big the thing to be framed is, m.
    pub size: f32,
    /// The other party, or the thing in question.
    pub with: Option<Vec3>,
}

fn flat(v: Vec3) -> Vec3 {
    Vec3::new(v.x, 0.0, v.z).normalize_or_zero()
}

/// How to speak of a loose thing somebody has to do with.
fn thing(game: &Game, item: usize) -> String {
    if let Some(t) = game.tins.iter().find(|t| t.item == item) {
        return if t.full { "Renn's dinner".into() } else { "the empty dinner tin".into() };
    }
    if let Some(e) = game.errands.iter().find(|e| e.item == item) {
        return e.what.into();
    }
    game.items.get(item).map_or("something".into(), |it| format!("the {}", it.kind.name().to_lowercase()))
}

fn place_near(world: &World, at: Vec2) -> Option<&'static str> {
    world.places.iter().filter(|p| p.pos.distance(at) < p.radius + 30.0).min_by(|a, b| a.pos.distance(at).total_cmp(&b.pos.distance(at))).map(|p| p.name)
}

fn person(game: &Game, i: usize, p: &Resident) -> Story {
    let minute = game.minute_of_day();
    let item = p.busy_with(&game.errands);
    let what = item.map_or("something".into(), |(it, _)| thing(game, it));
    let item_at = item.and_then(|(it, _)| game.items.get(it)).map(|it| it.pos);
    let bot_at = game.bot.as_ref().map(|b| b.rover.pos);
    let near_bot = bot_at.is_some_and(|b| b.distance(p.pos) < 6.0);
    let machine = if near_bot { bot_at } else { Some(game.rover.pos) };
    let whose = if near_bot { bot::NAME } else { "the rover" };
    let working = game.errands.iter().any(|e| e.who == i && e.stage == Stage::Working);
    let mut with = None;
    let mut scene = Scene::Still;
    // Whichever sort of thing it is that has got away from them.
    let umbrella = p.brolly.is_some() || p.basket.and_then(|b| game.items.get(b.item)).is_some_and(|it| it.kind == ItemKind::Umbrella);
    let after = if umbrella { "an umbrella" } else { "a cabbage" };
    let (pull, line): (f32, String) = match p.doing {
        Doing::Indoors if p.in_sight() => {
            scene = Scene::Room;
            let pull: f32 = match p.act() {
                // The look on both their faces is the whole of it.
                _ if p.fright().is_some() => {
                    with = p.fright().filter(|f| !f.lens).map(|f| f.at);
                    0.9
                }
                Some(Act::Nibble) => 0.76,
                _ if p.after_pie() => 0.66,
                Some(Act::Tell) => {
                    // Whoever is telling it and the middle of the room they are telling.
                    let room: Vec<Vec3> = game.people.iter().enumerate().filter(|(k, q)| *k != i && q.under() == p.under() && q.act().is_some()).map(|(_, q)| q.now(0.0).pos + Vec3::Y * q.build.height * 0.55).collect();
                    with = (!room.is_empty()).then(|| room.iter().sum::<Vec3>() / room.len() as f32);
                    0.85
                }
                // An evening out is better company than an evening in.
                _ if p.out_for_the_evening() => 0.45,
                Some(Act::Dance) => {
                    with = game.people.iter().enumerate().find(|(k, q)| *k != i && q.under() == p.under() && q.act() == Some(Act::Dance)).map(|(_, q)| q.now(0.0).pos + Vec3::Y * q.build.height * 0.62);
                    if with.is_some() { 0.72 } else { 0.4 }
                }
                Some(Act::Cook | Act::Play) => 0.42,
                Some(Act::Eat) => 0.38,
                Some(_) => 0.3,
                None => 0.34,
            };
            // Round a lamp of an evening is the time to look in.
            let evening = if sun_height(minute) < 0.05 { 0.08 } else { -0.1 };
            // And anybody up when nobody is, whatever it is they are up to.
            let least = if (rooms::NIGHT.1..rooms::NIGHT.0).contains(&minute) { 0.0 } else { 0.55 };
            ((pull + evening).max(least), p.home_line().unwrap_or("at home").into())
        }
        Doing::Indoors => {
            scene = Scene::Home;
            if p.sheltering {
                (0.04, "indoors, out of the rain".into())
            } else if !(5.0 * 60.0..23.5 * 60.0).contains(&minute) {
                (0.02, "asleep".into())
            } else {
                (0.03, "at home".into())
            }
        }
        Doing::Walking => {
            scene = Scene::Travel;
            let line = match p.bound_for() {
                Some((_, None)) => "walking home".into(),
                Some((_, Some(Act::Drink))) => format!("off to {}", taproom::NAME),
                Some((to, Some(act))) => match place_near(&game.world, to) {
                    // A real journey is named for where it ends.
                    Some(name) if p.at().distance(to) > 60.0 && place_near(&game.world, p.at()) != Some(name) => format!("walking to {name}"),
                    // A few steps between jobs is named for the next job.
                    _ => p.work_line(i, act, to, false).map_or("walking over to the next job".into(), |next| format!("walking over: {next} next")),
                },
                None => "out walking".into(),
            };
            let line = crate::walls::line(game, i).or(p.passage_line()).unwrap_or(line);
            (if p.travelling() { 0.6 } else { 0.5 }, line)
        }
        Doing::At(act) => {
            let line = p.work_line(i, act, p.at(), game.ferry.way > 0.0).unwrap_or(match act {
                Act::Stand => "standing a while",
                Act::Sort => "sorting things out",
                Act::Sand => "rubbing down a hull",
                Act::Paint => "painting",
                Act::Fish => "fishing",
                Act::Tinker => "mending something",
                Act::Listen => "listening to it run",
                Act::Mend => "nailing boards up",
                Act::Sit => "having a sit down",
                Act::Warm => "warming their hands",
                Act::Hang => "pegging things out",
                Act::Cook => "cooking",
                Act::Eat => "having something to eat",
                Act::Read => "reading",
                Act::Dance => "dancing",
                Act::Play => "playing",
                Act::Drink => "having something to drink",
                Act::Serve => "looking after the bar",
                Act::Tell => "telling a story",
                Act::Football => "waiting for a game",
                Act::Shop => "choosing a cabbage",
                Act::Soak => "getting into the bath",
                Act::Nibble => "having some pie",
            });
            let line = crate::walls::line(game, i).or(crate::spring::line(game, i)).or(p.passage_line()).unwrap_or(line.into());
            let pull = match act {
                Act::Stand | Act::Sit | Act::Warm | Act::Eat | Act::Read | Act::Drink | Act::Soak | Act::Nibble => 0.22,
                Act::Sort | Act::Fish | Act::Hang | Act::Cook | Act::Dance | Act::Play | Act::Serve | Act::Tell | Act::Football | Act::Shop => 0.3,
                Act::Sand | Act::Tinker | Act::Listen => 0.35,
                Act::Paint => 0.4,
                Act::Mend => 0.7,
            };
            // Work the rover's delivery made possible is the thing to come back and see.
            (if working { pull + 0.25 } else { pull }, line)
        }
        Doing::Fetching => {
            scene = Scene::Pair;
            with = item_at;
            (0.75, format!("going over for {what}"))
        }
        Doing::Lifting(_) => {
            scene = Scene::Pair;
            with = item_at;
            (0.8, format!("picking up {what}"))
        }
        Doing::Carrying => {
            scene = Scene::Travel;
            let to = if item.is_some_and(|(_, rack)| rack) { format!(" out to {}", bot::NAME) } else { String::new() };
            (0.8, format!("carrying {what}{to}"))
        }
        Doing::Setting(_) => {
            scene = Scene::Pair;
            with = if item.is_some_and(|(_, rack)| rack) { bot_at } else { item_at };
            (0.85, format!("setting {what} down"))
        }
        Doing::Asking(_) => {
            scene = Scene::Pair;
            with = Some(game.rover.pos);
            (0.9, "having a word with the rover about a pie".into())
        }
        Doing::Thanking(_) => {
            scene = Scene::Pair;
            with = machine;
            (0.7, format!("thanking {whose}"))
        }
        Doing::ToRover => {
            scene = Scene::Travel;
            (0.9, "going to help a cooler that has gone over".into())
        }
        Doing::Righting(_) => {
            scene = Scene::Pair;
            with = machine;
            (0.92, "setting a cooler back on its wheels".into())
        }
        Doing::Pause(_) => (0.45, "stopped to look".into()),
        Doing::Rowing => {
            scene = Scene::Travel;
            (0.8, if game.skiff.speed > 0.2 { "out on the bay in the skiff, paddling".into() } else { "getting the skiff under way".into() })
        }
        Doing::Reeling(_) => (0.97, "trying to keep their feet".into()),
        Doing::Sprawled(_) => (0.99, "on the ground, thinking about it".into()),
        Doing::Rising(_) => (0.97, "getting up again".into()),
        Doing::Answering(_) => {
            scene = Scene::Pair;
            with = Some(game.rover.pos);
            if p.snub > 0.0 { (0.85, "having nothing to say to the rover".into()) } else { (0.7, "answering the rover".into()) }
        }
        Doing::ToGift => {
            scene = Scene::Pair;
            with = Some(game.rover.pos);
            (0.85, "bringing the rover something".into())
        }
        Doing::Boarding(_) | Doing::Aboard | Doing::Alighting(_) => {
            scene = Scene::Travel;
            (if p.climbing() { 0.55 } else { 0.4 }, p.lift_line().unwrap_or("on the truck".into()))
        }
        Doing::ToRope | Doing::Roping(_) => {
            scene = Scene::Pair;
            with = Some(game.rover.pos);
            (0.9, "seeing the rover onto a rope".into())
        }
        Doing::Gifting(_) => {
            scene = Scene::Pair;
            with = Some(game.rover.pos);
            (0.93, "fixing a keepsake onto the rover".into())
        }
        Doing::ToCharge => {
            scene = Scene::Pair;
            with = Some(game.rover.pos);
            (0.85, "bringing a crank pack to the rover".into())
        }
        Doing::Charging(_) => {
            scene = Scene::Pair;
            with = Some(game.rover.pos);
            (0.93, "winding charge into the rover".into())
        }
        Doing::ToPush => {
            scene = Scene::Pair;
            with = Some(game.rover.pos);
            (0.88, "going to push a stuck rover".into())
        }
        Doing::Pushing(_) => {
            scene = Scene::Pair;
            with = Some(game.rover.pos);
            (0.96, "pushing the rover out".into())
        }
        Doing::ToPeer => {
            scene = Scene::Pair;
            with = Some(game.rover.pos);
            (0.86, "running over to a parked rover".into())
        }
        Doing::Peering(_) => {
            scene = Scene::Pair;
            with = Some(game.rover.pos);
            (0.94, "pulling faces at the rover's camera".into())
        }
        Doing::Scattering(_) => {
            scene = Scene::Pair;
            with = Some(game.rover.pos);
            (0.95, "getting clear of the rover".into())
        }
        Doing::Racing(_) => {
            scene = Scene::Travel;
            (0.9, "racing the rover".into())
        }
        Doing::ToSled => {
            scene = Scene::Pair;
            with = Some(game.rover.pos);
            (0.9, "running for the rover's sled".into())
        }
        Doing::Sledding(_) => {
            scene = Scene::Travel;
            (0.96, if p.ride().is_some_and(|r| r.pace > 0.4) { "riding a sled behind the rover".into() } else { "sat in the rover's sled, waiting to go".into() })
        }
        Doing::ToInvite | Doing::Inviting(_) => {
            scene = Scene::Pair;
            with = Some(game.rover.pos);
            (0.88, "asking the rover along to see something".into())
        }
        Doing::Leading(_) => {
            scene = Scene::Travel;
            (0.9, "leading the rover somewhere".into())
        }
        Doing::Showing(_) => (0.86, "showing the rover something".into()),
        Doing::Soaking(_) => (0.62, if p.soaking() { "in the hot spring, up to the shoulders".into() } else { "minding the step at the hot spring".into() }),
        Doing::Football | Doing::Kicking(_) => {
            scene = Scene::Pair;
            // A ball hoofed down the hill is somebody else's shot: stay with the player.
            with = game.kickabouts.round(p.at()).and_then(|m| m.ball(&game.items)).filter(|b| b.distance(p.pos) < 11.0);
            (0.9, "playing football".into())
        }
        Doing::Cheering(_) => {
            scene = Scene::Pair;
            with = if p.wave > 0.0 { Some(game.rover.pos) } else { None };
            (0.95, "celebrating a goal".into())
        }
        Doing::Wrestling(_) => (0.97, "hanging on to an umbrella".into()),
        Doing::Shielding(_) => {
            scene = Scene::Pair;
            with = Some(game.rover.pos);
            (0.95, "holding an umbrella over the rover".into())
        }
        Doing::Choosing(_) => (0.5, "choosing a cabbage".into()),
        Doing::Lugging => {
            scene = Scene::Travel;
            (0.62, "taking a cabbage home".into())
        }
        Doing::Fumbling(_) | Doing::Chasing => {
            scene = Scene::Pair;
            // Once it is a long way down the hill the one to watch is whoever is after it.
            with = p.basket.and_then(|b| game.items.get(b.item)).map(|it| it.pos).filter(|c| c.distance(p.pos) < 13.0);
            (0.98, format!("running after {after}"))
        }
        Doing::Scooping(_) => (0.96, format!("getting {after} back")),
        Doing::Puffing(_) if p.wave > 0.0 => {
            scene = Scene::Pair;
            with = Some(game.rover.pos);
            (0.95, format!("thanking the rover for {after}"))
        }
        Doing::Puffing(_) if p.brolly.is_some() => (0.9, "out of breath, with an umbrella".into()),
        Doing::Puffing(_) => (0.9, if p.basket.is_some() { "out of breath, with a cabbage".into() } else { "out of breath, with nothing to show for it".into() }),
        Doing::Confronting | Doing::Bracing(_) => {
            scene = Scene::Pair;
            with = Some(game.rover.pos);
            (0.96, "having it out with the rover".into())
        }
        Doing::Hoisting(_) | Doing::Dumping(_) => {
            scene = Scene::Pair;
            with = Some(game.rover.pos);
            (0.99, "dealing with the rover".into())
        }
        Doing::SeeingOff(_) => {
            scene = Scene::Pair;
            with = Some(game.rover.pos).filter(|r| r.distance(p.pos) < 13.0);
            (0.99, "seeing the rover off".into())
        }
        Doing::Hauling(_) => {
            scene = Scene::Travel;
            (0.99, "carrying the rover off".into())
        }
    };
    // Company is better than either of them alone.
    let friend = p.talk.filter(|t| !t.passing).and_then(|t| game.people.get(t.with));
    // Better still when one of them has a story to tell.
    let story = matches!(p.talk.and_then(|t| t.topic()), Some(crate::gossip::Topic::News(_)));
    let (pull, line, scene, with) = match friend {
        Some(q) if scene == Scene::Room => (pull.max(if story { 0.8 } else { 0.66 }), format!("at home, talking with {}", q.name), scene, Some(q.pos + Vec3::Y * q.build.height * (0.62 - 0.2 * q.seat))),
        Some(q) => (pull.max(if story { 0.8 } else { 0.68 }),format!("talking with {}", q.name), Scene::Pair, Some(q.pos + Vec3::Y * q.build.height * 0.62)),
        None => (pull, line, scene, with),
    };
    // A wave is for somebody: keep them both in the picture.
    let (pull, line, scene, with) = if p.wave > 0.0 && scene == Scene::Still {
        (pull.max(0.55), format!("waving to {whose}"), Scene::Pair, machine)
    } else {
        (pull, line, scene, with)
    };
    let h = p.build.height;
    let low = if scene == Scene::Room { 0.2 * p.seat } else { 0.0 };
    let at = if scene == Scene::Home { Vec3::new(p.door.x, game.world.height(p.door.x, p.door.y) + 1.4, p.door.y) } else { p.now(0.0).pos + Vec3::Y * (h * (0.62 - 0.3 * p.crouch - low)) };
    Story {
        subject: Subject::Person(i),
        pull,
        name: p.name.into(),
        role: p.role.into(),
        line,
        scene,
        at,
        vel: if scene == Scene::Travel { p.forward() * p.speed } else { Vec3::ZERO },
        facing: p.forward(),
        size: match p.doing {
            _ if scene == Scene::Home => 5.0,
            // Room for the others, and to run about in.
            Doing::Football | Doing::Kicking(_) | Doing::Cheering(_) | Doing::Fumbling(_) | Doing::Chasing => h * 1.9,
            _ => h,
        },
        with,
    }
}

fn cooler(game: &Game) -> Option<Story> {
    let b = game.bot.as_ref()?;
    let (minute, day) = (game.minute_of_day(), game.day());
    let renn = game.people.get(island::RENN);
    let maro = game.people.get(island::MARO);
    let upright = b.rover.rot * Vec3::Y;
    let moving = b.rover.vel.length() > 0.25;
    let mut with = None;
    let (pull, line): (f32, String) = if upright.y < 0.5 {
        (0.9, "on its side, waiting for somebody".into())
    } else {
        match b.leg {
            Leg::Depot if b.loading(minute, day) => {
                with = maro.filter(|m| m.outdoors() && m.pos.distance(b.rover.pos) < 12.0).map(|m| m.pos + Vec3::Y * m.build.height * 0.6);
                (0.6, "waiting in the yard for Renn's dinner".into())
            }
            Leg::Depot => (0.1, "parked in its bay in the depot yard".into()),
            Leg::Up => (0.55, "taking Renn's dinner up the Saddle Road".into()),
            Leg::Mast => {
                with = renn.filter(|r| r.outdoors() && r.pos.distance(b.rover.pos) < 12.0).map(|r| r.pos + Vec3::Y * r.build.height * 0.6);
                (0.75, "at the relay while the tins change over".into())
            }
            Leg::Down => (0.5, "coming home down the Saddle Road with the empty tin".into()),
        }
    };
    let scene = if with.is_some() {
        Scene::Pair
    } else if moving {
        Scene::Travel
    } else {
        Scene::Still
    };
    Some(Story {
        subject: Subject::Bot,
        pull,
        name: bot::NAME.into(),
        role: "the depot's cooler, with a round of its own".into(),
        line,
        scene,
        at: b.rover.pos + Vec3::Y * 0.2,
        vel: if moving { b.rover.vel } else { Vec3::ZERO },
        facing: flat(b.rover.forward()),
        size: 0.9,
        with,
    })
}

fn sheep(game: &Game) -> Option<Story> {
    let f = game.flock.as_ref()?;
    let n = f.sheep.len().max(1);
    let count = |d: flock::Doing| f.sheep.iter().filter(|s| s.doing == d).count();
    let (running, walking, following, lying) = (count(flock::Doing::Running), count(flock::Doing::Walking), count(flock::Doing::Following), count(flock::Doing::Lying));
    let centre = f.centre();
    let spread = f.sheep.iter().map(|s| s.pos.distance(centre)).fold(0.0, f32::max);
    let minute = game.minute_of_day();
    let (pull, line): (f32, &str) = if running > 0 {
        (0.85, "bunching and running from something")
    } else if following > 0 {
        (0.7, "the dark ewe is trailing after a rover")
    } else if walking * 2 >= n {
        if minute < 12.0 * 60.0 { (0.65, "filing out of the pen for the day") } else { (0.65, "coming home to the pen") }
    } else if f.penned() * 2 >= n {
        (if lying * 2 >= n { 0.1 } else { 0.2 }, "in the pen for the night")
    } else {
        (0.3, "grazing the brow above the sea")
    };
    let vel = if walking * 2 >= n || running > 0 {
        let v: Vec3 = f.sheep.iter().map(|s| Vec3::new(s.heading.sin(), 0.0, -s.heading.cos()) * s.speed).sum::<Vec3>() / n as f32;
        v
    } else {
        Vec3::ZERO
    };
    Some(Story {
        subject: Subject::Flock,
        pull,
        name: "Sorrel's flock".into(),
        role: "eight ewes and two lambs".into(),
        line: line.into(),
        // Gathering round her is not a journey: only a flock in file is travelling.
        scene: if vel.length() > 0.55 { Scene::Travel } else { Scene::Still },
        at: centre + Vec3::Y * 0.5,
        vel,
        facing: flat(vel),
        size: (spread * 0.8).clamp(4.0, 14.0),
        with: None,
    })
}

fn raft(game: &Game) -> Option<Story> {
    use crate::otters::Doing;
    let o = game.otters.as_ref()?;
    // Whoever is up to the most.
    let score = |d: Doing| match d {
        Doing::Watching => 5,
        Doing::Eating => 4,
        Doing::Rolling => 3,
        Doing::Swimming => 2,
        Doing::Resting => 1,
        Doing::Diving => 0,
    };
    let i = (0..o.all.len()).max_by_key(|&i| (score(o.all[i].doing), std::cmp::Reverse(i)))?;
    let (pull, line): (f32, &str) = match o.all[i].doing {
        Doing::Watching => (0.6, "one of them is looking at something on the beach"),
        Doing::Eating => (0.42, "one is eating a sea urchin off its own chest"),
        Doing::Rolling => (0.34, "washing, over and over"),
        Doing::Swimming => (0.34, "one is on its way back to the others"),
        Doing::Resting => (0.24, "asleep in the kelp"),
        Doing::Diving => (0.2, "all of them under"),
    };
    let night = sun_height(game.minute_of_day()) < 0.0;
    Some(Story {
        subject: Subject::Otters,
        pull: if night { 0.12 } else { pull },
        name: "The otters".into(),
        role: "wild, and nobody's".into(),
        line: line.into(),
        scene: Scene::Still,
        at: o.at(i) + Vec3::Y * 0.12,
        vel: Vec3::ZERO,
        // Towards the beach: that is where there is to stand.
        facing: Vec3::NEG_Z,
        size: 1.3,
        with: None,
    })
}

fn boat(game: &Game) -> Option<Story> {
    let deck = game.world.deck.as_ref()?;
    let f = &game.ferry;
    let (c, axis) = (deck.centre(), deck.axis());
    let slip = |east: bool| if east { island::EAST_SLIP } else { island::WEST_SLIP };
    let ramping = f.ramps.iter().any(|r| (0.02..0.98).contains(r));
    let (pull, line): (f32, String) = if f.warning() {
        (0.65, format!("about to leave {}", slip(!f.eastbound)))
    } else if f.way > 0.0 {
        (if ramping { 0.6 } else { 0.4 }, format!("crossing to {}", slip(f.eastbound)))
    } else if ramping {
        (0.6, format!("ramp coming down at {}", slip(f.eastbound)))
    } else {
        let night = sun_height(game.minute_of_day()) < 0.0;
        (if night { 0.1 } else { 0.15 }, format!("lying at {} until {}", slip(f.berth.unwrap_or(f.eastbound)), crate::ferry::hhmm(f.next.1)))
    };
    // Metres a real second: the timetable runs on the island's clock.
    let speed = deck.run() / (crate::ferry::CROSSING * 60.0 / TIME_RATE as f32) * f.way;
    let dir = Vec3::new(axis.x, 0.0, axis.y) * if f.eastbound { 1.0 } else { -1.0 };
    Some(Story {
        subject: Subject::Ferry,
        pull,
        name: "The Narrows ferry".into(),
        role: "Halla's boat, four crossings a day".into(),
        line,
        scene: if f.way > 0.02 { Scene::Travel } else { Scene::Still },
        at: Vec3::new(c.x, deck.height + 1.0, c.y),
        vel: dir * speed,
        facing: dir,
        size: 9.0,
        with: None,
    })
}

fn truck(game: &Game) -> Option<Story> {
    let t = game.truck.as_ref()?;
    let riders = t.seats.iter().skip(1).flatten().count();
    let moving = t.speed > 0.3;
    let (pull, line) = if t.rope.is_some() {
        (0.7, "giving your rover a tow".into())
    } else if t.pause.is_some() {
        (0.6, "stopped for a rover".into())
    } else if moving {
        (0.4 + 0.05 * riders as f32, crate::truck::line(game))
    } else {
        (0.12, crate::truck::line(game))
    };
    Some(Story {
        subject: Subject::Truck,
        pull,
        name: "The island truck".into(),
        role: "meets every boat".into(),
        line,
        scene: if moving { Scene::Travel } else { Scene::Still },
        at: t.to_world(Vec3::new(0.0, 1.2, -1.0)),
        vel: if moving { Vec3::new(t.vel.x, 0.0, t.vel.z) } else { Vec3::ZERO },
        facing: flat(t.rot * Vec3::NEG_Z),
        size: 3.4,
        with: None,
    })
}

fn rover(game: &Game) -> Story {
    let r = &game.rover;
    let moving = r.vel.length() > 0.3;
    let over = (r.rot * Vec3::Y).y < 0.5;
    let (pull, line) = if over {
        (0.6, "on its side")
    } else if moving {
        (0.45, "on the move")
    } else if game.charging {
        (0.12, "on charge")
    } else {
        (0.1, "parked where you left it")
    };
    Story {
        subject: Subject::Rover,
        pull,
        name: "Your rover".into(),
        role: "a scuffed cooler on wheels".into(),
        line: line.into(),
        scene: if moving { Scene::Travel } else { Scene::Still },
        at: r.pos + Vec3::Y * 0.2,
        vel: if moving { r.vel } else { Vec3::ZERO },
        facing: flat(r.forward()),
        size: 0.9,
        with: None,
    }
}

fn place(game: &Game, i: usize) -> Option<Story> {
    let p = game.world.places.get(i)?;
    // Low sun is worth a look for its own sake.
    let sun = sun_height(game.minute_of_day());
    let golden = (1.0 - (sun - 0.08).abs() / 0.16).clamp(0.0, 1.0);
    let minute = game.minute_of_day();
    let sky = game.sky_at(p.pos);
    let line = if sky.rain > 0.3 {
        "rain coming over"
    } else if sky.fog > 0.5 {
        "fog on the low ground"
    } else if sun < -0.04 {
        "the night going by"
    } else if golden > 0.3 {
        if minute < 12.0 * 60.0 { "first light" } else { "the light going" }
    } else {
        "a quiet hour"
    };
    Some(Story {
        subject: Subject::Place(i),
        pull: 0.16 + 0.2 * golden,
        name: p.name.into(),
        role: String::new(),
        line: line.into(),
        scene: Scene::Vista,
        at: Vec3::new(p.pos.x, game.world.height(p.pos.x, p.pos.y).max(game.world.water_level(p.pos.x, p.pos.y)) + 2.0, p.pos.y),
        vel: Vec3::ZERO,
        facing: Vec3::NEG_Z,
        size: p.radius.clamp(12.0, 40.0),
        with: None,
    })
}

/// What the island would say of one subject right now.
pub fn story(game: &Game, subject: Subject) -> Option<Story> {
    match subject {
        Subject::Person(i) => game.people.get(i).map(|p| person(game, i, p)),
        Subject::Bot => cooler(game),
        Subject::Flock => sheep(game),
        Subject::Otters => raft(game),
        Subject::Ferry => boat(game),
        Subject::Truck => truck(game),
        Subject::Rover => Some(rover(game)),
        Subject::Place(i) => place(game, i),
    }
}

/// Everybody a viewer can turn to, in a fixed order.
pub fn channels(game: &Game) -> Vec<Subject> {
    let mut all: Vec<Subject> = (0..game.people.len()).map(Subject::Person).collect();
    if game.bot.is_some() {
        all.push(Subject::Bot);
    }
    if game.flock.is_some() {
        all.push(Subject::Flock);
    }
    if game.otters.is_some() {
        all.push(Subject::Otters);
    }
    if game.world.deck.is_some() {
        all.push(Subject::Ferry);
    }
    if game.truck.is_some() {
        all.push(Subject::Truck);
    }
    all.push(Subject::Rover);
    all
}

/// Everything going on, the most watchable first.
pub fn stories(game: &Game) -> Vec<Story> {
    let mut all: Vec<Story> = channels(game).into_iter().chain((0..game.world.places.len()).map(Subject::Place)).filter_map(|s| story(game, s)).collect();
    all.sort_by(|a, b| b.pull.total_cmp(&a.pull));
    all
}

/// How a shot holds its subject.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Framing {
    /// Far enough back to say where this is.
    Wide,
    Medium,
    Close,
    /// Side on to two parties, both in frame.
    TwoShot,
    /// Standing ahead of somebody on the move, letting them come.
    Lead,
    /// Moving along beside them.
    Track,
    Vista,
}

/// Where the camera is and what it is pointed at.
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub eye: Vec3,
    pub look: Vec3,
    /// Vertical field of view, radians.
    pub fov: f32,
}

#[derive(Clone, Copy, Debug)]
struct Cut {
    framing: Framing,
    /// Where the tripod stands, or how far off the subject a tracking camera rides.
    eye: Vec3,
    riding: bool,
    fov: f32,
    /// Seconds this shot has run, and how long it is meant to.
    age: f32,
    hold: f32,
    /// How far off the subject was when it began.
    range: f32,
    /// Seconds something has been in the way.
    blocked: f32,
    /// Seconds one of a pair has been out of the picture.
    out: f32,
}

impl View {
    /// Is `p` in the picture?
    pub fn frames(&self, p: Vec3) -> bool {
        let ahead = (self.look - self.eye).normalize_or(Vec3::NEG_Z);
        let right = ahead.cross(Vec3::Y).normalize_or(Vec3::X);
        let to = p - self.eye;
        let deep = to.dot(ahead);
        let tall = (self.fov * 0.5).tan() * deep;
        deep > 0.0 && to.dot(right).abs() < tall * ASPECT && to.dot(right.cross(ahead)).abs() < tall
    }
}

/// Is there a clear line from `a` to `b` over the ground and past whatever is built on it?
pub fn sees(world: &World, a: Vec3, b: Vec3) -> bool {
    let d = b - a;
    let n = (d.length() / 0.35).ceil().max(1.0) as usize;
    // The last stretch belongs to the subject itself: a hull somebody is bent over does not hide them.
    for k in 1..n {
        let p = a + d * (k as f32 / n as f32);
        if p.distance(b) < 0.9 {
            break;
        }
        if p.y < world.height(p.x, p.z).max(world.water_level(p.x, p.z)) + 0.05 {
            return false;
        }
        for o in world.obstacles_near(p.x, p.z) {
            let l = o.to_local(p).abs();
            if l.x < o.half.x && l.y < o.half.y && l.z < o.half.z {
                return false;
            }
        }
    }
    true
}

fn inside(world: &World, p: Vec3, margin: f32) -> bool {
    world.obstacles_near(p.x, p.z).any(|o| {
        let l = o.to_local(p).abs();
        l.x < o.half.x + margin && l.y < o.half.y + margin && l.z < o.half.z + margin
    })
}

fn turned(v: Vec3, degrees: f32) -> Vec3 {
    let (s, c) = degrees.to_radians().sin_cos();
    Vec3::new(c * v.x - s * v.z, 0.0, s * v.x + c * v.z)
}

/// Keeps one camera on one story at a time.
#[derive(Clone, Debug)]
pub struct Director {
    pub subject: Subject,
    /// The viewer picked this subject: stay with them until told otherwise.
    pub pinned: bool,
    cut: Option<Cut>,
    scene: Scene,
    /// Shots taken of this subject in this scene.
    takes: u32,
    aim: Vec3,
    last_at: Vec3,
    /// Seconds with this subject.
    pub with_for: f32,
    /// Real seconds the set has been on.
    on_for: f32,
    /// When each subject was last on screen.
    shown: Vec<(Subject, f32)>,
    /// What the lower third says just now.
    pub now: Option<Story>,
    view: View,
}

const ASPECT: f32 = 1.6;

impl Director {
    /// Switch on: start with whatever is most worth a look, with a leaning
    /// towards what is going on around the rover.
    pub fn new(game: &Game) -> Director {
        // Only for somebody who is up to something: a parked machine is no reason to stay.
        let near = |s: &Story| if s.pull > 0.25 && s.at.distance(game.rover.pos) < 40.0 && !matches!(s.subject, Subject::Rover | Subject::Place(_)) { 0.2 } else { 0.0 };
        let best = stories(game).into_iter().max_by(|a, b| (a.pull + near(a)).total_cmp(&(b.pull + near(b))));
        let subject = best.map_or(Subject::Rover, |s| s.subject);
        Director {
            subject,
            pinned: false,
            cut: None,
            scene: Scene::Still,
            takes: 0,
            aim: Vec3::ZERO,
            last_at: Vec3::ZERO,
            with_for: 0.0,
            on_for: 0.0,
            shown: Vec::new(),
            now: None,
            view: View { eye: game.rover.pos + Vec3::new(0.0, 2.0, 4.0), look: game.rover.pos, fov: 0.8 },
        }
    }

    pub fn framing(&self) -> Option<Framing> {
        self.cut.map(|c| c.framing)
    }

    fn turn_to(&mut self, subject: Subject) {
        if subject != self.subject {
            self.shown.retain(|(s, _)| *s != self.subject);
            self.shown.push((self.subject, self.on_for));
            self.subject = subject;
            self.cut = None;
            self.takes = 0;
            self.with_for = 0.0;
        }
    }

    /// The viewer asks for a subject and gets to keep them.
    pub fn follow(&mut self, subject: Subject) {
        self.turn_to(subject);
        self.pinned = true;
    }

    /// The viewer steps to the next or the previous channel.
    pub fn step_channel(&mut self, game: &Game, by: i32) {
        let all = channels(game);
        let here = all.iter().position(|s| *s == self.subject);
        let next = match here {
            Some(i) => (i as i32 + by).rem_euclid(all.len() as i32) as usize,
            None => 0,
        };
        self.follow(all[next]);
    }

    /// Hand the choice back to the director.
    pub fn release(&mut self) {
        self.pinned = false;
        self.with_for = 0.0;
    }

    /// Left to itself, the director moves on when something clearly better
    /// starts, or when it has been with one quiet subject long enough.
    fn wander(&mut self, game: &Game, mine: &Story) {
        let since = |s: Subject| self.shown.iter().find(|(x, _)| *x == s).map_or(f32::MAX, |(_, t)| self.on_for - t);
        // Somebody just seen can wait their turn, and between two as good as
        // each other there is no call to cross the water for the further one.
        let fresh = |s: &Story| s.pull - 0.3 * (-since(s.subject) / 90.0).exp() + if s.at.distance(mine.at) < 250.0 { 0.06 } else { 0.0 };
        let all = stories(game);
        let Some(best) = all.iter().filter(|s| s.subject != self.subject).max_by(|a, b| fresh(a).total_cmp(&fresh(b))) else {
            return;
        };
        let busy = mine.pull >= 0.6;
        let stay = if mine.scene == Scene::Vista { 16.0 } else if busy { 60.0 } else { 26.0 };
        let better = fresh(best) > mine.pull + 0.22 && self.with_for > 5.0;
        let stale = self.with_for > stay && fresh(best) > mine.pull - 0.2;
        if better || stale {
            self.turn_to(best.subject);
        }
    }

    /// Somewhere to look at a room from: up at the glass to begin with, as
    /// anybody passing might, then in with them, from whichever wall shows
    /// a face.
    fn look_in(&mut self, world: &World, ob: &Obstacle, s: &Story, crowd: &[(Vec3, f32)]) -> Cut {
        let take = self.takes;
        self.takes += 1;
        // How many people stand between the lens and the subject, or right in front of it.
        let hidden = |eye: Vec3| {
            let to = s.at - eye;
            let flat = Vec2::new(to.x, to.z);
            crowd
                .iter()
                .filter(|(feet, top)| {
                    let off = Vec2::new(feet.x - eye.x, feet.z - eye.z);
                    let along = (off.dot(flat) / flat.length_squared().max(0.01)).clamp(0.0, 0.92);
                    off.distance(flat * along) < 0.5 && eye.y + to.y * along < *top || off.length() < 0.75
                })
                .count()
        };
        let middle = s.with.map_or(s.at, |w| (s.at + w) * 0.5);
        let across = s.with.map_or(0.0, |w| w.distance(s.at));
        // How much of a face shows from there: best a little off to one side.
        let shows = |eye: Vec3| {
            let to = flat(eye - s.at);
            match s.with {
                Some(w) => 1.0 - flat(w - s.at).dot(to).abs(),
                None => 1.0 - (s.facing.dot(to) - 0.6).abs(),
            }
        };
        let lens = |eye: Vec3, spare: f32| {
            let away = eye.distance(middle).max(0.5);
            (2.0 * ((s.size * spare).max(across / ASPECT * 0.5 + 0.5) / away).atan()).clamp(0.42, 1.15)
        };
        let up_at_the_glass = || {
            let spots = [1.5, 2.4, 3.4].into_iter().flat_map(|back| [-0.9, -0.3, 0.3, 0.9].map(|side| (back, side)));
            let eyes = rooms::panes(ob).into_iter().flat_map(|p| spots.clone().map(move |(back, side)| p.centre(ob.half) + p.out * back + Vec3::Y.cross(p.out) * side)).map(|q| rooms::out(ob, Vec2::new(q.x, q.z), 1.62));
            // Between the bars, not with one down the middle of a face, nor
            // half behind the curtain.
            let barred = |at: Vec3, eye: &Vec3| rooms::through(ob, *eye, at).is_some_and(|hit| !(0.14..0.36).contains(&hit.x.abs()));
            let clear = |eye: &Vec3| {
                !inside(world, *eye, 0.6)
                    && hidden(*eye) == 0
                    && !barred(s.at, eye)
                    && eye.y > world.height(eye.x, eye.z) + 0.4
                    && rooms::sees_in(ob, *eye, s.at)
                    && s.with.is_none_or(|w| rooms::sees_in(ob, *eye, w) && !barred(w, eye))
            };
            // From further back the bars are thinner against them.
            let worth = |eye: Vec3| shows(eye) + 0.12 * eye.distance(s.at);
            eyes.filter(clear).max_by(|a, b| worth(*a).total_cmp(&worth(*b)))
        };
        let (framing, eye, fov, hold) = match (take % 4 == 0).then(up_at_the_glass).flatten() {
            Some(eye) => (Framing::Wide, eye, lens(eye, 0.62), 8.0),
            None => {
                let (x, z) = (ob.half.x - 0.4, ob.half.z - 0.4);
                let walls = [(-1.0, -1.0), (0.0, -1.0), (1.0, -1.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0), (-1.0, 1.0), (-1.0, 0.0)];
                let mut eyes: Vec<Vec3> = walls.iter().map(|(a, b)| rooms::out(ob, Vec2::new(a * x, b * z), if crowd.len() > 3 { 2.3 } else { 1.85 })).filter(|e| e.distance(s.at) > 1.5 && s.with.is_none_or(|w| e.distance(w) > 1.2)).collect();
                eyes.sort_by(|a, b| hidden(*a).cmp(&hidden(*b)).then(shows(*b).total_cmp(&shows(*a))));
                // Round the clear ones by turns, and only those if there are any.
                let least = eyes.first().map_or(0, |e| hidden(*e));
                eyes.retain(|e| hidden(*e) == least);
                let near = take % 4 == 2;
                let eye = eyes.get((take as usize / 2) % eyes.len().clamp(1, 3)).copied().unwrap_or(rooms::out(ob, Vec2::new(0.0, z), 2.2));
                (if s.with.is_some() { Framing::TwoShot } else if near { Framing::Close } else { Framing::Medium }, eye, lens(eye, if near { 0.3 } else { 0.55 }), 11.0)
            }
        };
        Cut { framing, eye, riding: false, fov, age: 0.0, hold, range: eye.distance(s.at), blocked: 0.0, out: 0.0 }
    }

    /// Stand a camera somewhere sensible for this story.
    fn compose(&mut self, world: &World, s: &Story) -> Cut {
        let take = self.takes;
        self.takes += 1;
        let side = if take % 2 == 0 { 1.0 } else { -1.0 };
        let facing = if s.facing.length() > 0.1 { s.facing } else { Vec3::NEG_Z };
        // Distance that fits `span` metres top to bottom with air round it.
        let fit = |span: f32, fov: f32| span * 0.85 / (fov * 0.5).tan();
        // (framing, direction from the subject to the camera, distance, lift, fov, seconds, riding)
        let mut tries: Vec<(Framing, Vec3, f32, f32, f32, f32, bool)> = Vec::new();
        let mut centre = s.at;
        match s.scene {
            Scene::Still | Scene::Home | Scene::Room => {
                let (framing, fov, dist, lift, hold) = match (s.scene, take % 4) {
                    (Scene::Home, _) => (Framing::Wide, 0.75, fit(s.size, 0.75) + 4.0, 0.12, 14.0),
                    (_, 0) => (Framing::Wide, 0.8, fit(s.size, 0.8) * 1.9 + 2.0, 0.2, 5.5),
                    (_, 2) => (Framing::Close, 0.42, fit(s.size, 0.42) * 0.62, 0.02, 7.0),
                    _ => (Framing::Medium, 0.6, fit(s.size, 0.6), 0.06, 10.0),
                };
                // Side on first, so the face and the work are both in the picture.
                for a in [65.0, 100.0, 35.0, 140.0, 0.0, 180.0] {
                    for sg in [side, -side] {
                        tries.push((framing, turned(facing, a * sg), dist, lift, fov, hold, false));
                    }
                }
            }
            Scene::Pair => {
                let other = s.with.unwrap_or(s.at + facing * 2.0);
                centre = (s.at + other) * 0.5;
                let between = flat(other - s.at);
                let between = if between.length() > 0.1 { between } else { facing };
                let span = s.at.distance(other) + s.size;
                let hfov = 2.0 * ((0.62f32 * 0.5).tan() * ASPECT).atan();
                let dist = (span * 0.62 / (hfov * 0.5).tan()).max(fit(s.size, 0.62));
                let across = turned(between, 90.0);
                for sg in [side, -side] {
                    for a in [0.0, 25.0, -25.0, 50.0, -50.0] {
                        tries.push((Framing::TwoShot, turned(across * sg, a), dist, 0.08, 0.62, 12.0, false));
                    }
                }
            }
            Scene::Travel => {
                let along = flat(s.vel);
                let along = if along.length() > 0.1 { along } else { facing };
                let speed = s.vel.length();
                let fast = speed > 3.0;
                if fast || take % 3 == 2 {
                    // Ride along off the beam, a little ahead.
                    let dist = fit(s.size, 0.7) * if fast { 1.5 } else { 1.0 };
                    for sg in [side, -side] {
                        for a in [60.0, 95.0, 35.0] {
                            tries.push((Framing::Track, turned(along, a * sg), dist, if fast { 0.22 } else { 0.05 }, 0.7, 11.0, true));
                        }
                    }
                } else {
                    // Stand ahead and off to one side and let them come: low for a small machine.
                    let ahead = (speed * 5.0).clamp(5.0, 16.0) + s.size;
                    let off = 1.6 + s.size * 0.9;
                    for sg in [side, -side] {
                        for k in [1.0, 0.6, 1.5] {
                            let to = along * ahead * k + turned(along, 90.0) * off * sg;
                            tries.push((Framing::Lead, flat(to), to.length(), if s.size < 1.2 { -0.02 } else { 0.0 }, 0.6, 14.0, false));
                        }
                    }
                }
            }
            Scene::Vista => {
                let dist = s.size * 2.2 + 30.0;
                for k in 0..8 {
                    let a = (take as f32 * 135.0 + k as f32 * 45.0) % 360.0;
                    tries.push((Framing::Vista, turned(Vec3::Z, a), dist, 0.22, 0.9, 16.0, false));
                }
            }
        }
        let stand = |dir: Vec3, dist: f32, lift: f32, extra: f32| {
            let mut eye = centre + dir * dist + Vec3::Y * (lift * dist + extra);
            let ground = world.height(eye.x, eye.z).max(world.water_level(eye.x, eye.z));
            eye.y = eye.y.max(ground + if s.size < 1.2 { 0.3 } else { 0.9 });
            eye
        };
        // A traveller has to stay in sight for the next few steps as well.
        let soon = (s.scene == Scene::Travel).then(|| s.at + flat(s.vel) * (s.vel.length() * 2.5).min(6.0));
        let clear = |eye: Vec3| !inside(world, eye, 0.5) && sees(world, eye, s.at) && s.with.is_none_or(|w| sees(world, eye, w)) && soon.is_none_or(|p| sees(world, eye, p));
        let mut chosen = None;
        // Eye level first; if every angle is walled off, try from higher up.
        'find: for extra in [0.0, 2.5, 6.0] {
            for &(framing, dir, dist, lift, fov, hold, riding) in &tries {
                let eye = stand(dir, dist, lift, extra);
                if clear(eye) {
                    chosen = Some((framing, eye, fov, hold, riding));
                    break 'find;
                }
            }
        }
        let (framing, eye, fov, hold, riding) = chosen.unwrap_or_else(|| {
            let (framing, dir, dist, lift, fov, hold, riding) = tries[0];
            (framing, stand(dir, dist, lift, 8.0), fov, hold, riding)
        });
        Cut { framing, eye: if riding { eye - s.at } else { eye }, riding, fov, age: 0.0, hold, range: eye.distance(s.at), blocked: 0.0, out: 0.0 }
    }

    /// One frame of real time: who is on, and where the camera is.
    pub fn step(&mut self, game: &Game, dt: f32) -> View {
        self.on_for += dt;
        self.with_for += dt;
        let Some(mut s) = story(game, self.subject) else {
            self.turn_to(Subject::Rover);
            return self.view;
        };
        if !self.pinned && dt > 0.0 {
            self.wander(game, &s);
            if s.subject != self.subject {
                match story(game, self.subject) {
                    Some(next) => s = next,
                    None => return self.view,
                }
            }
        }
        let world = &game.world;
        // The four walls round them, if they are at home.
        let room = match s.subject {
            Subject::Person(i) if s.scene == Scene::Room => game.people[i].under().map(|h| &world.obstacles[h]),
            _ => None,
        };
        // Where the lens points: between the two of a pair, a little ahead of a traveller.
        let want = match (s.scene, s.with) {
            (Scene::Pair | Scene::Room, Some(w)) => (s.at + w) * 0.5,
            (Scene::Travel, _) => s.at + flat(s.vel) * (s.size * 0.6).min(1.2 + 0.5 * s.vel.length()),
            _ => s.at,
        };
        let jumped = self.last_at.distance(s.at) > 12.0 + s.vel.length();
        self.last_at = s.at;
        let recut = match &mut self.cut {
            None => true,
            Some(c) => {
                c.age += dt;
                let eye = if c.riding { s.at + c.eye } else { c.eye };
                let d = eye.distance(s.at);
                let hidden = match room {
                    Some(ob) => !rooms::sees_in(ob, eye, s.at),
                    None => !sees(world, eye, s.at),
                };
                c.blocked = if hidden { c.blocked + dt } else { 0.0 };
                // Gone by, or turned off the line the camera was set up for.
                let passed = c.framing == Framing::Lead && ((s.at - eye).dot(flat(s.vel)) > s.size * 1.5 + 2.0 || (c.age > 1.5 && flat(eye - s.at).dot(flat(s.vel)) < 0.2));
                let lost = !c.riding && (d > c.range * 2.2 + 4.0 || d < s.size * 0.45);
                let changed = s.scene != self.scene && c.age > 1.2;
                let stale = c.age > c.hold && s.scene != Scene::Pair;
                // A tripod set for two is no use once they have run off to either side of it.
                let view = View { eye, look: self.aim, fov: c.fov };
                let split = s.scene == Scene::Pair && !(view.frames(s.at) && s.with.is_none_or(|w| view.frames(w)));
                c.out = if split { c.out + dt } else { 0.0 };
                jumped || changed || ((passed || lost || stale || c.out > 0.6) && c.age > 2.5) || (c.blocked > 0.4 && c.age > 0.8)
            }
        };
        if recut {
            if s.scene != self.scene {
                self.scene = s.scene;
                self.takes = 0;
            }
            self.cut = Some(match room {
                Some(ob) => {
                    // Everybody else in there, from the feet up to the tips of the horns.
                    let me = if let Subject::Person(i) = s.subject { i } else { usize::MAX };
                    let house = game.people.get(me).and_then(|p| p.under());
                    let others = game.people.iter().enumerate().filter(|(k, q)| *k != me && q.under() == house && q.in_sight() && !q.outdoors());
                    let crowd: Vec<(Vec3, f32)> = others.map(|(_, q)| (q.pos, q.face_at().y + 0.45)).collect();
                    self.look_in(world, ob, &s, &crowd)
                }
                None => self.compose(world, &s),
            });
            self.aim = want;
        }
        let c = self.cut.expect("a shot was just composed");
        let ease = 1.0 - (-5.0 * dt).exp();
        self.aim = self.aim.lerp(want, ease);
        let mut eye = if c.riding { s.at + c.eye } else { c.eye };
        if c.framing == Framing::Vista {
            // A slow drift, so a still landscape breathes.
            eye += turned(flat(eye - s.at), 90.0) * (c.age * 0.6);
        }
        let ground = world.height(eye.x, eye.z).max(world.water_level(eye.x, eye.z));
        eye.y = eye.y.max(ground + 0.25);
        self.view = View { eye, look: self.aim, fov: c.fov };
        self.now = Some(s);
        self.view
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rover::Controls;

    fn island_at(hour: f32, minute: f32) -> Game {
        let mut game = Game::new(42);
        game.clock = 2.0 * crate::game::DAY + ((hour * 60.0 + minute) * 60.0) as f64;
        crate::people::settle(&mut game.people, &game.errands, &game.world, game.clock);
        // Out of everybody's sight, so nobody is waving at it.
        game.place_rover(Vec2::new(2300.0, 2500.0), 0.0);
        game
    }

    fn run(game: &mut Game, cinema: &mut Director, seconds: f32, mut each: impl FnMut(&Game, &Director, View)) {
        for _ in 0..(seconds * 60.0) as usize {
            game.tick(&Controls::default(), 1.0 / 60.0);
            let view = cinema.step(game, 1.0 / 60.0);
            each(game, cinema, view);
        }
    }

    #[test]
    fn the_dinner_round_outranks_a_quiet_afternoon() {
        // Half past twelve: Auklet is on the hill with Renn's dinner while everybody else is at their usual work.
        let mut game = island_at(12.0, 0.0);
        for _ in 0..(60 * 70) {
            game.tick(&Controls::default(), 1.0 / 60.0);
        }
        let all = stories(&game);
        let top = &all[0];
        assert!(top.pull >= 0.5, "something is worth watching at lunchtime: {top:?}");
        let quiet = all.iter().find(|s| s.subject == Subject::Person(island::TOVE)).unwrap();
        assert!(quiet.line.contains("skiff"), "Tove's line says what she is at: {}", quiet.line);
        assert!(top.pull > quiet.pull, "the round or a handoff outranks sanding: {} vs {}", top.line, quiet.line);
    }

    #[test]
    fn a_followed_islander_stays_in_clear_view_all_the_way_home() {
        // Maro knocks off at half past six and walks home: the camera has to keep up through the village.
        let mut game = island_at(18.0, 24.0);
        let mut cinema = Director::new(&game);
        cinema.follow(Subject::Person(island::MARO));
        let (mut frames, mut seen, mut walked, mut cuts, mut last) = (0, 0, false, 0, None);
        run(&mut game, &mut cinema, 75.0, |game, cinema, view| {
            let p = &game.people[island::MARO];
            assert_eq!(cinema.subject, Subject::Person(island::MARO), "a pinned subject is kept");
            assert!(view.eye.y > game.world.height(view.eye.x, view.eye.z) + 0.2, "camera above ground");
            walked |= p.doing == Doing::Walking;
            if p.outdoors() {
                frames += 1;
                let chest = p.pos + Vec3::Y * p.build.height * 0.62;
                let to = (chest - view.eye).normalize();
                let on = to.dot((view.look - view.eye).normalize()) > (view.fov * 0.5).cos();
                if on && sees(&game.world, view.eye, chest) {
                    seen += 1;
                }
            }
            if cinema.framing() != last {
                cuts += 1;
                last = cinema.framing();
            }
        });
        assert!(walked, "Maro set off for home");
        assert!(seen as f32 > frames as f32 * 0.93, "in clear view {seen} of {frames} frames");
        assert!(cuts >= 2, "more than one kind of shot along the way");
        assert_eq!(cinema.now.as_ref().map(|s| s.scene), Some(Scene::Room), "it goes in with him once the door shuts");
    }

    #[test]
    fn of_an_evening_it_looks_in_on_people_at_home() {
        let mut game = island_at(21.0, 50.0);
        let mut cinema = Director::new(&game);
        let (mut inside, mut hidden, mut frames, mut from) = (0, 0, 0, Vec::new());
        run(&mut game, &mut cinema, 120.0, |game, cinema, view| {
            frames += 1;
            let Some(s) = cinema.now.as_ref().filter(|s| s.scene == Scene::Room) else { return };
            let Subject::Person(i) = s.subject else { return };
            let ob = &game.world.obstacles[game.people[i].under().unwrap()];
            inside += 1;
            hidden += !rooms::sees_in(ob, view.eye, s.at) as i32;
            if from.last() != cinema.framing().as_ref() {
                from.extend(cinema.framing());
            }
        });
        assert!(inside * 3 > frames, "most of the evening is spent with people at home: {inside} of {frames}");
        assert!(hidden * 20 < inside, "and they can be seen: hidden for {hidden} of {inside}");
        assert!(from.contains(&Framing::Wide) && from.len() > 3, "from outside and in: {from:?}");
    }

    #[test]
    fn left_alone_the_director_moves_round_the_island_and_never_shows_a_shut_door_by_choice() {
        let mut game = island_at(9.0, 0.0);
        let mut cinema = Director::new(&game);
        let mut subjects = Vec::new();
        run(&mut game, &mut cinema, 150.0, |_, cinema, _| {
            if subjects.last() != Some(&cinema.subject) {
                subjects.push(cinema.subject);
            }
            if let Some(s) = &cinema.now {
                assert_ne!(s.scene, Scene::Home, "nobody chose to watch a door: {}", s.name);
            }
        });
        subjects.sort_by_key(|s| format!("{s:?}"));
        subjects.dedup();
        assert!(subjects.len() >= 3, "it found several things to show in a few minutes: {subjects:?}");
    }

    #[test]
    fn at_night_it_finds_whoever_is_up_and_falls_back_on_the_landscape() {
        let (mut asleep, mut up) = (0, 0);
        let mut game = island_at(0.0, 0.0);
        for minute in (0..300).step_by(10) {
            game.clock = 2.0 * crate::game::DAY + minute as f64 * 60.0;
            crate::people::settle(&mut game.people, &game.errands, &game.world, game.clock);
            let top = &stories(&game)[0];
            if game.people.iter().any(|p| !p.outdoors() && p.in_sight()) {
                up += 1;
                assert_eq!(top.scene, Scene::Room, "somebody is up, and that is the picture: {top:?}");
            } else {
                asleep += 1;
                assert!(matches!(top.subject, Subject::Place(_) | Subject::Ferry | Subject::Flock), "with everybody asleep the island itself is the picture: {top:?}");
            }
        }
        assert!(asleep > 0 && up > 0, "a night has both in it: {asleep} asleep, {up} up");
    }

    #[test]
    fn watching_changes_nothing() {
        let (mut a, mut b) = (island_at(12.0, 20.0), island_at(12.0, 20.0));
        let mut cinema = Director::new(&b);
        for k in 0..(60 * 20) {
            a.tick(&Controls::default(), 1.0 / 60.0);
            b.tick(&Controls::default(), 1.0 / 60.0);
            cinema.step(&b, 1.0 / 60.0);
            if k % 300 == 0 {
                cinema.step_channel(&b, 1);
            }
        }
        assert_eq!(a.save(), b.save(), "the island is the same watched or not");
    }
}
