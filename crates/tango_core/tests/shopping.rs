// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Cabbages: out of the ground, home in somebody's arms, and away down the hill.

use tango_core::game::Game;
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::garden::RIPE;
use tango_core::people::shopping::Whereabouts;
use tango_core::people::{self, Doing};
use tango_core::rover::Controls;

const IDLE: Controls = Controls { throttle: 0.0, steer: 0.0, handbrake: false, surge: false };

/// Open grass on the way down from the Bay Road to the Quay.
const HILL: Vec2 = Vec2::new(2604.0, 2432.0);

fn day(hour: f64) -> Game {
    let mut game = crate::new_game();
    game.force_sky(Some(tango_core::weather::Sky::FAIR));
    game.clock = 5.0 * 86_400.0 + hour * 3600.0;
    // Four are ready, all but a moment.
    for plant in &mut game.garden.plants[..4] {
        plant.size = RIPE - 5e-7;
    }
    game.tick(&IDLE, 0.2);
    people::settle(&mut game.people, &game.world);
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
    game.people[p].drawn = Some(game.garden.site.as_ref().unwrap().beside[0]);
    p
}

/// Go on until something is so. How long it took, s.
fn until(game: &mut Game, most: f32, what: &str, so: impl Fn(&Game) -> bool) -> f32 {
    for k in 0..(most * 60.0) as usize {
        if so(game) {
            return k as f32 / 60.0;
        }
        game.tick(&IDLE, 1.0 / 60.0);
    }
    panic!("{most} s and still not: {what}");
}

fn at(game: &Game, name: &str) -> Whereabouts {
    let house = game.people[who(game, name)].house.unwrap();
    game.shopping.all.iter().find(|c| c.house == house).unwrap().at
}

/// Runa on her way home, some way from the patch.
fn on_the_way(name: &str, hour: f64) -> (Game, usize, usize) {
    let mut game = day(hour);
    let p = send(&mut game, name);
    people::settle(&mut game.people, &game.world);
    until(&mut game, 20.0, "carrying it", |g| g.people[p].doing == Doing::Lugging);
    let (from, c) = (game.people[p].at(), game.people[p].carrying.unwrap());
    until(&mut game, 20.0, "on the way", |g| g.people[p].at().distance(from) > 9.0 || g.people[p].carrying.is_none());
    (game, p, c)
}

/// A rover comes down the hill into the back of somebody.
fn knock(game: &mut Game, p: usize) {
    let at = game.people[p].at();
    let down = game.world.normal(at.x, at.y).xz().normalize_or(Vec2::Y);
    game.place_rover(at - down * 1.8, people::heading_to(down));
    game.rover.vel = game.rover.forward() * 4.0;
}

#[test]
fn a_patch_with_nothing_ripe_brings_nobody_out_and_a_full_one_does() {
    let mut game = day(10.0);
    let going = |game: &Game| game.people.iter().filter(|p| p.basket.is_none() && p.drawn.is_some_and(|s| s.act == people::Act::Shop)).count();
    for p in &mut game.people {
        (p.drawn, p.basket) = (None, None);
    }
    people::settle(&mut game.people, &game.world);
    game.tick(&IDLE, 1.0 / 60.0);
    game.tick(&IDLE, 1.0 / 60.0);
    assert_eq!(going(&game), 2, "with plenty there are two of them out at once");
    for plant in &mut game.garden.plants {
        plant.size = plant.size.min(RIPE * 0.8);
        let it = &mut game.items[plant.item.unwrap()];
        it.half = Vec3::splat(plant.size);
    }
    game.tick(&IDLE, 0.2);
    assert_eq!(going(&game), 0);
}

#[test]
fn a_claw_can_be_quicker_than_whoever_is_choosing() {
    let mut game = day(10.0);
    let p = send(&mut game, "Runa");
    people::settle(&mut game.people, &game.world);
    until(&mut game, 5.0, "choosing", |g| matches!(g.people[p].doing, Doing::Choosing(_)));
    let c = game.people[p].basket.unwrap().item;
    let far = Vec2::new(2400.0, 2500.0);
    game.items[c].stand(Vec3::new(far.x, game.world.height(far.x, far.y) + 0.12, far.y), Default::default());
    until(&mut game, 1.0, "given up on it", |g| g.people[p].basket.is_none());
    assert!(game.people[p].carrying.is_none() && !game.shopping.minds(c));
}

#[test]
fn left_alone_everybody_gets_their_cabbage_home() {
    // Everybody's trip by itself, side by side, with the clock at the start of it.
    let trips = [("Gorm", 13.95), ("Marit", 15.3), ("Runa", 10.1), ("Torvi", 16.3), ("Alma", 11.2), ("Birger", 12.4), ("Sten", 9.6), ("Vigdis", 14.7)];
    let ends: Vec<(usize, Whereabouts)> = std::thread::scope(|s| trips.map(|(name, hour)| s.spawn(move || trip(name, hour))).map(|t| t.join().unwrap()).to_vec());
    // Nothing knocked into anybody, so nobody dropped one.
    assert!(ends.iter().all(|end| *end == (0, Whereabouts::Home)), "{ends:?}");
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
fn one_knocked_loose_rolls_and_is_run_after() {
    let (mut game, p, c) = on_the_way("Runa", 10.2);
    // She is put on the hill below the patch, with it in her arms.
    let hill = HILL;
    game.people[p].pos = Vec3::new(hill.x, game.world.height(hill.x, hill.y), hill.y);
    knock(&mut game, p);
    let let_go = until(&mut game, 20.0, "dropped it", |g| !g.items[c].carried);
    let from = game.items[c].pos.xz();
    until(&mut game, 20.0, "after it", |g| g.people[p].doing == Doing::Chasing);
    let took = until(&mut game, 90.0, "got it back or gave up", |g| matches!(g.people[p].doing, Doing::Puffing(_) | Doing::Lugging | Doing::Walking));
    let went = game.items[c].pos.xz().distance(from);
    println!("let go after {let_go:.1} s, {went:.0} m and {took:.0} s later {:?}", game.people[p].doing);
    assert!(went > 6.0, "it only went {went} m");
}

#[test]
fn a_rover_in_the_way_saves_dinner() {
    let (mut game, p, c) = on_the_way("Runa", 10.2);
    let hill = HILL;
    game.people[p].pos = Vec3::new(hill.x, game.world.height(hill.x, hill.y), hill.y);
    knock(&mut game, p);
    until(&mut game, 20.0, "after it", |g| g.people[p].doing == Doing::Chasing);
    // Side on across the way it is going, a little further down.
    let (pos, vel) = (game.items[c].pos.xz(), game.items[c].vel.xz());
    let on = vel.normalize();
    game.place_rover(pos + on * 1.1, people::heading_to(on.perp()));
    until(&mut game, 25.0, "got it back", |g| g.people[p].carrying == Some(c));
    until(&mut game, 1.0, "said so", |g| g.people[p].wave > 0.0);
    until(&mut game, 120.0, "took it in", |g| at(g, "Runa") == Whereabouts::Home);
}

#[test]
fn one_brought_back_to_the_door_is_fetched_in() {
    let (mut game, p, c) = on_the_way("Gorm", 14.1);
    // Lost, and he has gone home without it.
    let door = game.people[p].door;
    knock(&mut game, p);
    until(&mut game, 20.0, "dropped it", |g| !g.items[c].carried);
    let lost = Vec2::new(2400.0, 2500.0);
    game.items[c].pos = Vec3::new(lost.x, game.world.height(lost.x, lost.y) + 0.12, lost.y);
    game.items[c].kick(Vec3::ZERO);
    until(&mut game, 200.0, "gone home", |g| g.people[p].doing == Doing::Indoors);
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
    // Whoever of them is in will do.
    until(&mut game, 60.0, "took it", |g| g.people.iter().any(|q| q.house == g.people[p].house && q.carrying == Some(c)));
    until(&mut game, 1.0, "told", |g| g.people.iter().any(|q| q.carrying == Some(c) && q.wave > 0.0));
}

#[test]
fn a_cabbage_from_anywhere_is_welcome_at_any_door_with_none_in() {
    std::thread::scope(|s| {
        for name in ["Sten", "Hedda", "Bram", "Corin"] {
            s.spawn(move || bring_one(name));
        }
    });
}

fn bring_one(name: &str) {
    let mut game = day(7.0);
    let p = who(&game, name);
    let door = game.people[p].door;
    let c = game.garden.plants[0].item.unwrap();
    let open = |s: &Vec2| (-2..=2).all(|x| (-2..=2).all(|z| game.people[p].can_stand(&game.world, *s + Vec2::new(x as f32, z as f32) * 0.35)));
    let spot = (0..64).map(|k| door + Vec2::from_angle(k as f32 * 0.2) * (2.8 + (k / 32) as f32 * 1.5)).filter(open).min_by(|a, b| game.world.slope_at(a.x, a.y).total_cmp(&game.world.slope_at(b.x, b.y))).unwrap();
    game.place_rover(spot, 0.0);
    game.items[c].stand(tango_core::cargo::rack_centre(&game.rover) + Vec3::Y * 0.12, Default::default());
    until(&mut game, 90.0, "taken it in", |g| at(g, name) == Whereabouts::Home);
}

#[test]
fn dinner_goes_round_the_whole_village() {
    // Whoever had one yesterday lets somebody else go first.
    let mut game = day(10.0);
    let today = game.day();
    let (lucky, rest) = game.shopping.all.split_at_mut(20);
    lucky.iter_mut().for_each(|c| c.day = today - 1);
    let waiting: Vec<usize> = rest.iter().map(|c| c.house).collect();
    for p in &mut game.people {
        (p.drawn, p.basket) = (None, None);
    }
    people::settle(&mut game.people, &game.world);
    game.tick(&IDLE, 1.0 / 30.0);
    let going: Vec<usize> = game.people.iter().filter(|p| p.drawn.is_some_and(|s| s.act == people::Act::Shop)).filter_map(|p| p.house).collect();
    assert!(going.len() == 2 && going.iter().all(|h| waiting.contains(h)), "{going:?}");
}
