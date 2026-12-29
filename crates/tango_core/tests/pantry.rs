// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Somebody comes down for a slice of somebody else's pie in the night, a
//! rover sees them at it, and in the morning it gets asked.

use std::sync::{Arc, OnceLock};
use tango_core::game::events::PantryEvent::{Caught, Kept, Settled, Told};
use tango_core::game::{DAY, Event, Game};
use tango_core::gesture::Gesture;
use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::island;
use tango_core::people::pantry::{self, Kind, Raid, Secret};
use tango_core::people::{self, Act, Doing};
use tango_core::rover::Controls;
use tango_core::world::{Look, World};

fn island() -> Game {
    static WORLD: OnceLock<Arc<World>> = OnceLock::new();
    let world = WORLD.get_or_init(|| Arc::new(World::new(42))).clone();
    let mut game = Game::in_world(world, island::START, 0.0);
    game.bot = None;
    game.force_sky(Some(tango_core::weather::Sky::FAIR));
    game
}

fn run(game: &mut Game, input: Controls, seconds: f32) -> Vec<Event> {
    let mut seen = Vec::new();
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
        seen.append(&mut game.events);
    }
    seen
}

fn make(game: &mut Game, gesture: Gesture) -> Vec<Event> {
    let (mut seen, mut t) = (Vec::new(), 0.0);
    while let Some(input) = gesture.hands(t) {
        game.tick(&input, 1.0 / 60.0);
        seen.append(&mut game.events);
        t += 1.0 / 60.0;
    }
    seen.extend(run(game, Controls::default(), 2.0));
    seen
}

fn set(game: &mut Game, clock: f64) {
    game.clock = clock;
    people::settle(&mut game.people, &game.errands, &game.world, clock);
}

/// The first night there is one of these, in a house a rover can see into,
/// a few minutes before anybody stirs.
fn night_of(kind: Kind) -> (Game, Raid, Vec2, f32) {
    let mut game = island();
    for night in 3..60 {
        let midnight = night as f64 * DAY;
        for r in pantry::raids(&game.people, midnight) {
            if r.kind == kind && let Some((at, heading)) = pantry::vantage(&game.world, r.house) {
                set(&mut game, midnight + (r.start as f64 - 2.0) * 60.0);
                return (game, r, at, heading);
            }
        }
    }
    panic!("no {kind:?} anywhere in two months");
}

#[test]
fn a_rover_at_the_window_stops_them_dead_and_keeps_them_company_in_it() {
    let (mut game, r, at, heading) = night_of(Kind::Alone);
    game.place_rover(at, heading);
    let (mut crept, mut hushed, mut still, mut caught) = (false, false, true, 0);
    for _ in 0..(60 * 62) {
        game.tick(&Controls::default(), 1.0 / 60.0);
        let p = &game.people[r.thief];
        crept |= p.after_pie() && p.in_sight() && p.speed > 0.1;
        hushed |= p.hushing() > 0.9;
        still &= p.fright().is_none() || p.speed == 0.0;
        assert_eq!(p.wave, 0.0, "nobody waves with a mouthful of it");
        caught += game.events.drain(..).filter(|e| *e == Event::Pantry(Caught(r.thief))).count();
    }
    assert!(crept && hushed && still, "crept {crept}, a paw to the muzzle {hushed}, stock still {still}");
    assert_eq!(caught, 1, "once is enough");
    assert_eq!(game.pantry.secrets.iter().map(|s| (s.thief, Some(s.baker), s.kept)).collect::<Vec<_>>(), [(r.thief, r.baker, None)]);
    assert!(game.people.iter().all(|p| p.word.is_none()), "nobody asks in the middle of the night");
    // It is still there after a save.
    let mut other = island();
    other.load(&game.save()).unwrap();
    assert_eq!(other.pantry.secrets, game.pantry.secrets);
}

#[test]
fn everybody_who_can_be_seen_at_it_knows_they_have_been() {
    let mut game = island();
    let mut tried = std::collections::BTreeSet::new();
    let mut missed = Vec::new();
    for night in 3..60 {
        let midnight = night as f64 * DAY;
        for r in pantry::raids(&game.people, midnight).into_iter().filter(|r| r.kind == Kind::Alone) {
            let Some((at, heading)) = pantry::vantage(&game.world, r.house).filter(|_| tried.insert(r.thief)) else { continue };
            set(&mut game, midnight + (r.start as f64 - 0.5) * 60.0);
            game.place_rover(at, heading);
            // Down the stair, across the floor and into the pie.
            if !(0..80).any(|_| run(&mut game, Controls::default(), 0.5).contains(&Event::Pantry(Caught(r.thief)))) {
                let (p, ob) = (&game.people[r.thief], &game.world.obstacles[r.house]);
                let [face, rover] = [p.face_at(), game.rover.pos].map(|v| people::rooms::within(ob, v));
                missed.push(format!("{} {:?} face {face:.2} rover {rover:.2} half {:.2}", p.name, p.act(), ob.half));
            }
        }
    }
    assert!(tried.len() > 5 && missed.is_empty(), "{} of {} never noticed: {missed:#?}", missed.len(), tried.len());
}

#[test]
fn whoever_baked_it_comes_down_and_the_two_of_them_sit_over_it() {
    let (mut game, r, ..) = night_of(Kind::Shared);
    let baker = r.baker.unwrap();
    let (mut looked, mut sat) = (false, false);
    for _ in 0..(60 * 110) {
        game.tick(&Controls::default(), 1.0 / 60.0);
        let [a, b] = [r.thief, baker].map(|i| &game.people[i]);
        looked |= a.startled() && b.startled() && a.fright().is_some_and(|f| !f.lens && f.at.distance(b.face_at()) < 0.5);
        sat |= [a, b].iter().all(|p| p.act() == Some(Act::Eat) && p.seat > 0.9);
    }
    assert!(looked && sat, "a look {looked}, and then the table {sat}");
    assert!([r.thief, baker].iter().all(|&i| !game.people[i].in_sight()), "and up to bed");
    assert!(game.pantry.secrets.is_empty(), "nothing to keep from anybody");
}

/// A morning with a secret to keep, and the rover parked by whoever wants to know.
fn morning() -> (Game, usize, usize) {
    let mut game = island();
    for half in 19..30 {
        set(&mut game, 5.0 * DAY + half as f64 * 1800.0);
        for baker in 0..game.people.len() {
            let p = &game.people[baker];
            let thief = (0..game.people.len()).find(|&i| i != baker && p.house.is_some() && game.people[i].house == p.house);
            let Some(thief) = thief.filter(|_| matches!(p.doing, Doing::At(_)) && !p.young) else { continue };
            // Somebody with an eye free for a rover, and no other business with it.
            set(&mut game, 5.0 * DAY + half as f64 * 1800.0);
            game.pantry.secrets = vec![Secret { thief, baker, t: 5.0 * DAY + 2.0 * 3600.0, kept: None }];
            beside(&mut game, baker);
            run(&mut game, Controls::default(), 3.0);
            if game.people[baker].word.is_some() {
                return (game, baker, thief);
            }
        }
    }
    panic!("nobody wants to know");
}

fn beside(game: &mut Game, who: usize) {
    let p = &game.people[who];
    let clear = |at: &Vec2| {
        !game.world.obstacles_near(at.x, at.y).any(|o| {
            let q = o.to_local(tango_core::glam::Vec3::new(at.x, o.centre.y, at.y)).abs();
            q.x < o.half.x + 1.4 && q.z < o.half.z + 1.4
        })
    };
    // Where they are looking, or as near to it as there is room.
    let ahead = p.forward().xz();
    let at = (0..24).map(|k| p.at() + Vec2::from_angle(k as f32 * 0.13 * if k % 2 == 0 { 1.0 } else { -1.0 }).rotate(ahead) * 3.6).find(clear).unwrap();
    let heading = people::heading_to(p.at() - at);
    game.place_rover(at, heading);
}

/// Wait until they have asked, then answer.
fn answer(game: &mut Game, baker: usize, gesture: Gesture) -> Vec<Event> {
    for _ in 0..60 {
        run(game, Controls::default(), 0.5);
        if game.aside(baker).is_some_and(|a| a.asks) {
            return make(game, gesture);
        }
    }
    let p = &game.people[baker];
    panic!("{} never asked: {:?} at {:.1} m, knows it is there: {}, talking: {}, sour: {}", p.name, p.doing, p.at().distance(game.rover.pos.xz()), p.noticed(), p.talk.is_some(), p.sour());
}

/// The rover beside whoever it was, out of doors, until they have had their say.
fn hear_it_out(game: &mut Game, thief: usize) -> (bool, f32, String) {
    // Off to somewhere it can be found.
    for hour in 11..19 {
        set(game, 5.0 * DAY + hour as f64 * 3600.0);
        if game.people[thief].outdoors() && matches!(game.people[thief].doing, Doing::At(_)) {
            break;
        }
    }
    beside(game, thief);
    let (mut settled, mut cross, mut said) = (false, 0.0f32, String::new());
    for _ in 0..(60 * 40) {
        game.tick(&Controls::default(), 1.0 / 60.0);
        cross = cross.max(game.people[thief].cross);
        if game.aside(thief).is_some_and(|a| a.words.starts_with("You told")) {
            assert_eq!(game.people[thief].wave, 0.0, "nobody waves at a telltale");
        }
        if let Some(a) = game.aside(thief).filter(|_| said.is_empty()) {
            said = a.words;
        }
        settled |= game.events.drain(..).any(|e| e == Event::Pantry(Settled(thief)));
    }
    (settled, cross, said)
}

#[test]
fn a_wiggle_keeps_it_and_they_are_grateful() {
    let (mut game, baker, thief) = morning();
    let seen = answer(&mut game, baker, Gesture::Wiggle);
    assert!(seen.contains(&Event::Pantry(Kept(thief, baker))), "{seen:?}");
    let (settled, cross, said) = hear_it_out(&mut game, thief);
    assert!(settled && cross == 0.0 && said.starts_with("You never told"), "{settled} {cross} {said}");
    assert!(game.pantry.secrets.is_empty());
}

#[test]
fn a_nod_gives_them_away_and_it_gets_round() {
    let (mut game, baker, thief) = morning();
    let seen = answer(&mut game, baker, Gesture::Nod);
    assert!(seen.contains(&Event::Pantry(Told(thief, baker))), "{seen:?}");
    assert!(game.gossip.news.iter().any(|n| n.entry.deed == tango_core::ledger::Deed::ToldOn(thief, baker) && n.known_to(baker)), "a story worth repeating");
    let (settled, cross, said) = hear_it_out(&mut game, thief);
    assert!(settled && cross > 1.0 && said.starts_with("You told"), "{settled} {cross} {said}");
}

#[test]
fn somebody_behind_the_washing_comes_round_it_to_ask() {
    let mut game = island();
    let (mut tried, mut missed) = (std::collections::BTreeSet::new(), Vec::new());
    for half in 17..36 {
        let clock = 5.0 * DAY + half as f64 * 1800.0;
        set(&mut game, clock);
        for baker in 0..game.people.len() {
            let p = &game.people[baker];
            if p.doing != Doing::At(Act::Hang) || p.young || tried.contains(&baker) {
                continue;
            }
            let Some(thief) = (0..game.people.len()).find(|&i| i != baker && p.house.is_some() && game.people[i].house == p.house) else { continue };
            let Some(line) = game.world.obstacles.iter().find(|o| o.look == Look::Line && o.centre.xz().distance(p.at()) < 3.0).cloned() else { continue };
            // On the far side of it from them.
            let at = p.at() + (line.centre.xz() - p.at()).normalize() * 3.9;
            let heading = people::heading_to(p.at() - at);
            game.pantry.secrets = vec![Secret { thief, baker, t: 5.0 * DAY + 2.0 * 3600.0, kept: None }];
            game.place_rover(at, heading);
            let (mut meant_to, mut asked) = (false, false);
            for _ in 0..(60 * 30) {
                game.tick(&Controls::default(), 1.0 / 60.0);
                meant_to |= game.people[baker].word.is_some();
                asked = game.aside(baker).is_some_and(|a| a.asks);
                if asked {
                    break;
                }
            }
            let (p, rover) = (&game.people[baker], game.rover.pos.xz());
            let through = (0..=40).any(|k| {
                let q = p.at().lerp(rover, k as f32 / 40.0);
                let q = line.to_local(tango_core::glam::Vec3::new(q.x, line.centre.y, q.y)).abs();
                q.x < line.half.x && q.z < line.half.z
            });
            if meant_to {
                tried.insert(baker);
                if !asked || through {
                    missed.push(format!("{} asked {asked}, through the washing {through}, {:?} at {:.1} m", p.name, p.doing, p.at().distance(rover)));
                }
            }
            set(&mut game, clock);
        }
    }
    assert!(tried.len() > 2 && missed.is_empty(), "{} of {}: {missed:#?}", missed.len(), tried.len());
}

#[test]
fn a_rover_that_drives_off_is_asked_another_time_and_nobody_asks_for_ever() {
    let (mut game, baker, _) = morning();
    for _ in 0..40 {
        run(&mut game, Controls::default(), 0.5);
        if game.people[baker].word.is_some() {
            break;
        }
    }
    assert!(game.people[baker].word.is_some());
    game.place_rover(island::START, 0.0);
    run(&mut game, Controls::default(), 1.0);
    assert!(game.people[baker].word.is_none() && game.pantry.secrets[0].kept.is_none());
    game.clock += 2.1 * DAY;
    run(&mut game, Controls::default(), 2.0);
    assert_eq!(game.pantry.secrets[0].kept, Some(true), "by then it is safe");
}
