// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Cabbages: off the stall, home in somebody's arms, and away down the hill.

use tango_core::cargo::ItemKind;
use tango_core::game::events::ShoppingEvent::Saved;
use tango_core::game::{Event, Game};
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::people::shopping::{SHOPPERS, Whereabouts};
use tango_core::people::{self, Doing};
use tango_core::rover::Controls;
use tango_core::island;

const IDLE: Controls = Controls { throttle: 0.0, steer: 0.0, handbrake: false };

/// Open grass on the way down from the Bay Road to the Quay.
const HILL: Vec2 = Vec2::new(2604.0, 2432.0);

fn day(hour: f64) -> Game {
    let mut game = crate::new_game();
    game.force_sky(Some(tango_core::weather::Sky::FAIR));
    game.clock = 5.0 * 86_400.0 + hour * 3600.0;
    people::settle(&mut game.people, &game.world, game.clock);
    game
}

fn who(game: &Game, name: &str) -> usize {
    game.people.iter().position(|p| p.name == name).unwrap()
}

/// It is their turn to go for one, and nobody else's.
fn send(game: &mut Game, name: &str) -> usize {
    for p in &mut game.people {
        p.drawn = None;
    }
    let p = who(game, name);
    game.people[p].drawn = island::stall_front(&game.world, 1);
    p
}

/// Go on until something is so. How long it took, s.
fn until(game: &mut Game, most: f32, what: &str, seen: &mut Vec<Event>, so: impl Fn(&Game) -> bool) -> f32 {
    for k in 0..(most * 60.0) as usize {
        if so(game) {
            return k as f32 / 60.0;
        }
        game.tick(&IDLE, 1.0 / 60.0);
        seen.append(&mut game.events);
    }
    panic!("{most} s and still not: {what}");
}

fn at(game: &Game, name: &str) -> Whereabouts {
    game.shopping.all.iter().find(|c| c.name == name).unwrap().at
}

/// Runa on her way home, some way from the stall.
fn on_the_way(name: &str, hour: f64) -> (Game, usize, usize) {
    let mut game = day(hour);
    let p = send(&mut game, name);
    people::settle(&mut game.people, &game.world, game.clock);
    until(&mut game, 20.0, "carrying it", &mut Vec::new(), |g| g.people[p].doing == Doing::Lugging);
    let (from, c) = (game.people[p].at(), game.people[p].carrying.unwrap());
    until(&mut game, 20.0, "on the way", &mut Vec::new(), |g| g.people[p].at().distance(from) > 4.0 || g.people[p].carrying.is_none());
    (game, p, c)
}

#[test]
fn an_empty_stall_brings_nobody_out_and_a_full_one_does() {
    let mut game = day(10.0);
    let site = game.garden.site.clone().unwrap();
    let going = |game: &Game| game.people.iter().filter(|p| p.basket.is_none() && p.drawn.is_some_and(|s| s.act == people::Act::Shop)).count();
    for p in &mut game.people {
        (p.drawn, p.basket) = (None, None);
    }
    people::settle(&mut game.people, &game.world, game.clock);
    game.tick(&IDLE, 1.0 / 60.0);
    game.tick(&IDLE, 1.0 / 60.0);
    assert_eq!(going(&game), 2, "with plenty there are two of them out at once");
    let sold: Vec<usize> = (0..game.items.len()).filter(|&i| site.on_stall(&game.items[i]).is_some()).collect();
    assert_eq!(sold.len(), 4);
    for (k, i) in sold.into_iter().enumerate() {
        assert_eq!(game.items[i].kind, ItemKind::Cabbage);
        let at = Vec2::new(2400.0 + k as f32, 2500.0);
        game.items[i].carried = false;
        game.items[i].stand(Vec3::new(at.x, game.world.height(at.x, at.y) + 0.12, at.y), Default::default());
    }
    game.tick(&IDLE, 1.0 / 60.0);
    assert_eq!(going(&game), 0);
}

#[test]
fn everybody_gets_their_cabbage_home_or_loses_it_trying() {
    // Everybody's trip by itself, side by side, with the clock at the start of it.
    let trips = [("Gorm", 13.95), ("Marit", 15.3), ("Runa", 10.1), ("Torvi", 16.3), ("Alma", 11.2), ("Birger", 12.4), ("Sten", 9.6), ("Vigdis", 14.7)];
    assert_eq!(trips.len(), SHOPPERS.len());
    let ends: Vec<(usize, Whereabouts)> = std::thread::scope(|s| trips.map(|(name, hour)| s.spawn(move || trip(name, hour))).map(|t| t.join().unwrap()).to_vec());
    let home = ends.iter().filter(|(_, end)| *end == Whereabouts::Home).count();
    let away: usize = ends.iter().map(|(drops, _)| drops).sum();
    assert!(home >= SHOPPERS.len() - 3, "only {home} got home");
    // Which ones slip is luck. The next test sees to what happens when one does.
    assert!(away <= 14, "{away} got away");
}

/// One person's trip: how often it got away from them, and where it ended up.
fn trip(name: &str, hour: f64) -> (usize, Whereabouts) {
    let mut game = day(hour);
    let p = send(&mut game, name);
    let mut c = 0;
    let (mut drops, mut farthest, mut was, mut said) = (0, 0.0f32, Doing::Indoors, String::new());
    for k in 0..240 * 60 {
        game.tick(&IDLE, 1.0 / 60.0);
        let doing = game.people[p].doing;
        c = game.people[p].carrying.unwrap_or(c);
        if std::mem::discriminant(&was) != std::mem::discriminant(&doing) {
            drops += matches!(doing, Doing::Fumbling(_)) as usize;
            said += &format!(" {:.0}s {doing:?} {:.0};", k as f32 / 60.0, game.people[p].at());
            was = doing;
        }
        if doing == Doing::Chasing {
            farthest = farthest.max(game.items[c].pos.distance(game.people[p].pos));
        }
        // It is put on the table the step after they are in.
        if !matches!(at(&game, name), Whereabouts::Wanted | Whereabouts::Arms) && doing == Doing::Indoors {
            break;
        }
    }
    println!("{name}: {:?} {:.0}, {farthest:.0} m off at most:{said}", at(&game, name), game.items[c].pos);
    assert!(matches!(at(&game, name), Whereabouts::Home | Whereabouts::Loose), "{name} is not back with it");
    (drops, at(&game, name))
}

#[test]
fn a_dropped_one_rolls_and_is_run_after() {
    let (mut game, p, c) = on_the_way("Runa", 10.2);
    // She is put on the hill below the stall, with it in her arms.
    let hill = HILL;
    game.people[p].pos = Vec3::new(hill.x, game.world.height(hill.x, hill.y), hill.y);
    game.people[p].slip();
    let let_go = until(&mut game, 20.0, "dropped it", &mut Vec::new(), |g| matches!(g.people[p].doing, Doing::Fumbling(_)));
    let from = game.items[c].pos.xz();
    let took = until(&mut game, 90.0, "got it back or gave up", &mut Vec::new(), |g| matches!(g.people[p].doing, Doing::Puffing(_) | Doing::Lugging | Doing::Walking));
    let went = game.items[c].pos.xz().distance(from);
    println!("let go after {let_go:.1} s, {went:.0} m and {took:.0} s later {:?}", game.people[p].doing);
    assert!(went > 6.0, "it only went {went} m");
}

#[test]
fn a_rover_in_the_way_saves_dinner() {
    let (mut game, p, c) = on_the_way("Runa", 10.2);
    let hill = HILL;
    game.people[p].pos = Vec3::new(hill.x, game.world.height(hill.x, hill.y), hill.y);
    game.people[p].slip();
    let mut seen = Vec::new();
    until(&mut game, 20.0, "dropped it", &mut seen, |g| matches!(g.people[p].doing, Doing::Chasing));
    // Side on across the way it is going, a little further down.
    let (pos, vel) = (game.items[c].pos.xz(), game.items[c].vel.xz());
    let on = vel.normalize();
    game.place_rover(pos + on * 1.1, people::heading_to(on.perp()));
    until(&mut game, 25.0, "got it back", &mut seen, |g| g.people[p].carrying == Some(c));
    until(&mut game, 1.0, "said so", &mut seen, |g| g.people[p].wave > 0.0);
    assert!(seen.contains(&Event::Shopping(Saved(p, c))), "nobody noticed");
    until(&mut game, 120.0, "took it in", &mut seen, |g| at(g, "Runa") == Whereabouts::Home);
}

#[test]
fn one_brought_back_to_the_door_is_fetched_in() {
    let (mut game, p, c) = on_the_way("Gorm", 14.1);
    // Lost, and he has gone home without it.
    let door = game.people[p].door;
    game.people[p].slip();
    let mut seen = Vec::new();
    until(&mut game, 60.0, "dropped it", &mut seen, |g| matches!(g.people[p].doing, Doing::Fumbling(_)));
    let lost = Vec2::new(2400.0, 2500.0);
    game.items[c].pos = Vec3::new(lost.x, game.world.height(lost.x, lost.y) + 0.12, lost.y);
    game.items[c].kick(Vec3::ZERO);
    until(&mut game, 200.0, "gone home", &mut seen, |g| g.people[p].doing == Doing::Indoors);
    assert_eq!(at(&game, "Gorm"), Whereabouts::Loose);
    // Up to his door on the rack.
    let open = |s: Vec2| (-2..=2).all(|x| (-2..=2).all(|z| game.people[p].can_stand(&game.world, s + Vec2::new(x as f32, z as f32) * 0.4)));
    let level = |s: &Vec2| game.world.slope_at(s.x, s.y);
    let spot = (0..64).map(|k| door + Vec2::from_angle(k as f32 * 0.2) * (3.0 + (k / 32) as f32 * 2.0)).filter(|&s| open(s)).min_by(|a, b| level(a).total_cmp(&level(b))).unwrap();
    game.place_rover(spot, 0.0);
    for _ in 0..60 {
        game.tick(&IDLE, 1.0 / 60.0);
    }
    game.items[c].pos = tango_core::cargo::rack_centre(&game.rover) + Vec3::Y * 0.12;
    game.items[c].kick(Vec3::ZERO);
    until(&mut game, 60.0, "took it", &mut seen, |g| g.people[p].carrying == Some(c));
    until(&mut game, 1.0, "told", &mut seen, |g| g.people[p].wave > 0.0);
    assert!(seen.contains(&Event::Shopping(Saved(p, c))));
}

#[test]
fn a_cabbage_from_anywhere_is_welcome_where_there_is_none() {
    let mut game = day(7.0);
    let p = who(&game, "Sten");
    let door = game.people[p].door;
    let c = game.garden.plants[0].item.unwrap();
    let open = |s: &Vec2| (-2..=2).all(|x| (-2..=2).all(|z| game.people[p].can_stand(&game.world, *s + Vec2::new(x as f32, z as f32) * 0.35)));
    let spot = (0..64).map(|k| door + Vec2::from_angle(k as f32 * 0.2) * (2.8 + (k / 32) as f32 * 1.5)).filter(open).min_by(|a, b| game.world.slope_at(a.x, a.y).total_cmp(&game.world.slope_at(b.x, b.y))).unwrap();
    game.place_rover(spot, 0.0);
    game.items[c].stand(tango_core::cargo::rack_centre(&game.rover) + Vec3::Y * 0.12, Default::default());
    let mut seen = Vec::new();
    until(&mut game, 90.0, "taken it in", &mut seen, |g| at(g, "Sten") == Whereabouts::Home);
    assert!(seen.contains(&Event::Shopping(Saved(p, c))));
}

#[test]
fn knocking_it_out_of_their_arms_is_no_favour() {
    let (mut game, p, c) = on_the_way("Marit", 15.4);
    let (pos, on) = (game.people[p].at(), game.people[p].forward().xz());
    game.place_rover(pos - on * 0.85, people::heading_to(on));
    game.rover.vel = Vec3::new(on.x, 0.0, on.y) * 2.6;
    let mut seen = Vec::new();
    until(&mut game, 5.0, "shaken loose", &mut seen, |g| g.people[p].carrying.is_none());
    until(&mut game, 60.0, "home with it, or not", &mut seen, |g| g.people[p].carrying == Some(c) || at(g, "Marit") == Whereabouts::Home);
    assert!(!seen.iter().any(|e| matches!(e, Event::Shopping(_))), "thanked for that");
}
