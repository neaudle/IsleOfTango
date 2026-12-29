// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Sorrel's sheep, met the way a rover meets them: their day between the
//! pen and the walk, what they do about wheels, and how one that has
//! wandered gets home.

use tango_core::game::events::FlockEvent::{Followed, Herded, MetFlock};
use std::sync::Arc;
use tango_core::flock::{self, Doing, FOLD, WALK, WALK_REACH};
use tango_core::game::{Event, Game};
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::island::{self, FOLD_SOUTH, PEN, SORREL};
use tango_core::people;
use tango_core::rover::Controls;
use tango_core::world::World;

/// A world of its own for each test: the ferry's deck is part of the
/// ground, and these tests run at different hours of the day.
fn island() -> Arc<World> {
    Arc::new(World::new(42))
}

fn game_at(at: Vec2, heading: f32, hour: f64) -> Game {
    let mut game = Game::in_world(island(), at, heading);
    game.bot = None;
    game.clock = 3.0 * 86_400.0 + hour * 3600.0;
    people::settle(&mut game.people, &game.errands, &game.world, game.clock);
    let minute = game.minute_of_day();
    game.flock.as_mut().unwrap().settle(&game.world, minute);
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

/// Only the people and the sheep are stepped, the rover parked an island away.
fn pass(game: &mut Game, until_hour: f64, mut each: impl FnMut(&Game)) -> Vec<Event> {
    let dt = 1.0 / 20.0;
    let mut events = Vec::new();
    let end = (game.clock / 86_400.0).floor() * 86_400.0 + until_hour * 3600.0;
    while game.clock < end {
        game.clock += dt as f64 * 30.0;
        let around = people::Around { words: &[], world: &game.world, rover: &mut game.rover, arm: &mut game.arm, items: &mut game.items, clock: game.clock, over: 0.0, shown: None, gesture: None, bot: None, bot_over: 0.0, chores: &[], owed: &[], tasks: &[], sore: &[], bogged: 0.0, sights: &[], towing: None, found: &[] };
        people::step(&mut game.people, &mut game.errands, around, dt, &mut events);
        let minute = game.minute_of_day();
        let mut flock = game.flock.take().unwrap();
        flock.step(&game.world, &mut [&mut game.rover], &game.people, minute, dt, &mut events);
        game.flock = Some(flock);
        each(game);
    }
    events
}

fn on_the_walk(game: &Game) -> usize {
    game.flock.as_ref().unwrap().sheep.iter().filter(|s| s.at().distance(WALK) < WALK_REACH + 4.0).count()
}

#[test]
fn the_flock_keeps_its_own_day_between_the_pen_and_the_walk() {
    let mut game = game_at(Vec2::new(2300.0, 2500.0), 0.0, 4.5);
    let count = game.flock.as_ref().unwrap().sheep.len();
    assert_eq!(game.flock.as_ref().unwrap().penned(), count, "they sleep in the pen");
    assert!(game.flock.as_ref().unwrap().sheep.iter().all(|s| s.doing == Doing::Lying || s.doing == Doing::Grazing));
    let world = game.world.clone();
    let sound = |game: &Game| {
        for s in &game.flock.as_ref().unwrap().sheep {
            assert!(world.ground(s.pos.x, s.pos.z).water.is_none(), "a sheep is in the water at {}", s.at());
            for ob in world.obstacles_near(s.pos.x, s.pos.z) {
                let q = ob.to_local(Vec3::new(s.pos.x, ob.centre.y, s.pos.z)).abs();
                assert!(q.x > ob.half.x + 0.05 || q.z > ob.half.z + 0.05, "a sheep is inside a {:?} at {}", ob.look, s.at());
            }
        }
    };
    // Sorrel comes to the gate and they go up the hill behind her.
    let mut with_her = 0;
    pass(&mut game, 7.4, |g| {
        sound(g);
        let sorrel = g.people[SORREL].at();
        with_her = with_her.max(g.flock.as_ref().unwrap().sheep.iter().filter(|s| !flock::in_pen(s.at()) && s.at().distance(sorrel) < 9.0).count());
    });
    assert!(with_her >= count - 2, "only {with_her} of them went out after her");
    pass(&mut game, 12.0, sound);
    assert_eq!(on_the_walk(&game), count, "they spend the day on the walk");
    assert_eq!(game.flock.as_ref().unwrap().astray(), 0);
    pass(&mut game, 13.5, sound);
    assert!(game.flock.as_ref().unwrap().sheep.iter().any(|s| s.doing == Doing::Lying), "some lie down after noon");
    // She fetches them down again, and they are in for the night.
    pass(&mut game, 18.5, sound);
    assert!(game.people[SORREL].at().distance(WALK) < WALK_REACH, "she comes up for them: {}", game.people[SORREL].at());
    pass(&mut game, 20.0, sound);
    assert_eq!(game.flock.as_ref().unwrap().penned(), count, "all of them are in by eight");
    let seen = pass(&mut game, 23.0, sound);
    assert!(seen.is_empty(), "nothing involved the rover: {seen:?}");
    assert!(game.flock.as_ref().unwrap().sheep.iter().all(|s| s.doing == Doing::Lying), "and lying down by eleven");
}

#[test]
fn a_rover_driven_at_them_parts_the_flock_and_they_gather_again() {
    // From below the walk, straight up through the middle of them.
    let start = WALK + FOLD_SOUTH * 42.0;
    let mut game = game_at(start, people::heading_to(-FOLD_SOUTH), 11.0);
    let before: Vec<Vec2> = game.flock.as_ref().unwrap().sheep.iter().map(|s| s.at()).collect();
    let mut nearest = f32::MAX;
    let mut ran = false;
    let mut seen = Vec::new();
    for _ in 0..(16.0 * 60.0) as usize {
        game.tick(&Controls { throttle: 1.0, ..Controls::default() }, 1.0 / 60.0);
        seen.append(&mut game.events);
        for s in &game.flock.as_ref().unwrap().sheep {
            nearest = nearest.min(s.at().distance(game.rover.pos.xz()));
            ran |= s.doing == Doing::Running;
        }
    }
    assert!(game.rover.pos.xz().distance(start) > 45.0, "the rover never got up the hill: {}", game.rover.pos.xz());
    assert!(seen.contains(&Event::Flock(MetFlock)));
    assert!(ran, "nobody ran");
    assert!(nearest > 0.75, "one of them stood there and was run into: {nearest}");
    let moved = game.flock.as_ref().unwrap().sheep.iter().zip(&before).filter(|(s, b)| s.at().distance(**b) > 3.0).count();
    assert!(moved >= 3, "only {moved} of them moved for it");
    // Park well off, and they go back to their grass.
    game.place_rover(WALK + FOLD_SOUTH * 120.0, 0.0);
    run(&mut game, Controls::default(), 90.0);
    let flock = game.flock.as_ref().unwrap();
    assert_eq!(on_the_walk(&game), flock.sheep.len(), "they did not gather again");
    assert!(flock.sheep.iter().all(|s| !s.frightened() && s.speed < 0.6));
}

#[test]
fn the_dark_ewe_trails_after_a_slow_rover_and_goes_home_at_dusk() {
    let mut game = game_at(island::START, 0.0, 15.0);
    let (ewe, at) = game.flock.as_ref().unwrap().sheep.iter().enumerate().find(|(_, s)| s.bold).map(|(i, s)| (i, s.at())).unwrap();
    // Set down beside her, nose to the west along the hill, and creep away.
    game.place_rover(at - island::FOLD_ALONG * 3.0, people::heading_to(-island::FOLD_ALONG));
    let mut seen = Vec::new();
    for _ in 0..(110.0 * 60.0) as usize {
        let throttle = if game.rover.vel.length() < 1.2 { 0.5 } else { 0.0 };
        // Keep heading the way it was pointed.
        let off = people::heading_to(-island::FOLD_ALONG) - game.rover.heading();
        game.tick(&Controls { throttle, steer: off.clamp(-0.4, 0.4), ..Controls::default() }, 1.0 / 60.0);
        seen.append(&mut game.events);
    }
    let flock = game.flock.as_ref().unwrap();
    let s = &flock.sheep[ewe];
    assert!(seen.contains(&Event::Flock(Followed)) && flock.followed, "she took no notice");
    assert!(game.rover.pos.xz().distance(at) > 70.0, "the rover did not get far: {}", game.rover.pos.xz().distance(at));
    assert!(s.at().distance(game.rover.pos.xz()) < 9.0, "she is {} m behind", s.at().distance(game.rover.pos.xz()));
    assert!(s.astray, "she is a long way from the others now");
    let others = flock.sheep.iter().filter(|o| !o.bold && o.at().distance(WALK) < WALK_REACH + 4.0).count();
    assert!(others >= flock.sheep.len() - 2, "the rest stayed on the walk: {others}");
    // Left alone, she stays where she was led until the light goes, then takes herself home.
    game.place_rover(island::START, 0.0);
    pass(&mut game, FOLD as f64 / 60.0 - 0.5, |_| {});
    assert!(game.flock.as_ref().unwrap().sheep[ewe].at().distance(PEN) > 30.0, "she went back before dusk");
    pass(&mut game, 21.0, |_| {});
    let flock = game.flock.as_ref().unwrap();
    assert!(flock::in_pen(flock.sheep[ewe].at()), "she never came home: {}", flock.sheep[ewe].at());
    assert_eq!(flock.astray(), 0);
}

#[test]
fn a_stray_driven_back_to_the_others_is_noticed() {
    let mut game = game_at(island::START, 0.0, 10.0);
    // One ewe is a long way down the hill to the west.
    let lost = WALK + island::FOLD_ALONG * 95.0;
    {
        let flock = game.flock.as_mut().unwrap();
        let mut save = flock.save();
        save.sheep[0].pos = lost.to_array();
        flock.restore(&game.world, &save);
    }
    // Come at her from the far side and push her home.
    let towards = (WALK - lost).normalize();
    game.place_rover(lost - towards * 9.0, people::heading_to(towards));
    let mut seen = Vec::new();
    let mut strayed = false;
    for _ in 0..(120.0 * 60.0) as usize {
        let s = &game.flock.as_ref().unwrap().sheep[0];
        strayed |= s.astray;
        if seen.iter().any(|e| matches!(e, Event::Flock(Herded(0)))) {
            break;
        }
        // Get round behind her, on the far side from the flock, and then drive at her.
        let home = (WALK - s.at()).normalize();
        let here = game.rover.pos.xz();
        let lined_up = (s.at() - here).normalize().dot(home) > 0.8;
        let to = if lined_up { s.at() } else { s.at() - home * 5.0 } - here;
        let fwd = game.rover.forward().xz().normalize();
        let steer = (fwd.perp_dot(to.normalize()) * 2.5).clamp(-1.0, 1.0);
        let throttle = if game.rover.vel.length() < 2.4 { 1.0 } else { 0.0 };
        game.tick(&Controls { throttle, steer, ..Controls::default() }, 1.0 / 60.0);
        seen.append(&mut game.events);
    }
    assert!(strayed, "she was never counted as astray");
    assert!(seen.contains(&Event::Flock(Herded(0))), "she never got back: {} m off", game.flock.as_ref().unwrap().sheep[0].at().distance(WALK));
    assert_eq!(game.flock.as_ref().unwrap().astray(), 0);
}

#[test]
fn a_sheep_stops_a_rover_and_a_save_keeps_where_they_stood() {
    let mut game = game_at(island::START, 0.0, 23.0);
    // In the pen at night they lie still: drive in at the gate and lean on one.
    let gate = PEN + FOLD_SOUTH * 9.0;
    game.place_rover(gate, people::heading_to(-FOLD_SOUTH));
    run(&mut game, Controls { throttle: 1.0, ..Controls::default() }, 8.0);
    let flock = game.flock.as_ref().unwrap();
    for s in &flock.sheep {
        let gap = s.at().distance(game.rover.pos.xz());
        assert!(gap > 0.25, "the rover is standing in a sheep: {gap}");
        assert!(flock::in_pen(s.at()), "one was pushed out through the rails");
    }
    assert!(game.rover.up().y > 0.9);
    let text = game.save();
    let mut later = game_at(island::START, 0.0, 12.0);
    later.load(&text).unwrap();
    for (a, b) in game.flock.as_ref().unwrap().sheep.iter().zip(&later.flock.as_ref().unwrap().sheep) {
        assert!(a.at().distance(b.at()) < 0.01, "a sheep moved in the save");
    }
    assert!(later.flock.as_ref().unwrap().met);
    // An old save without a flock in it stands them where the hour has them.
    let old: String = {
        let mut v: serde_json::Value = serde_json::from_str(&text).unwrap();
        v.as_object_mut().unwrap().remove("flock");
        v.to_string()
    };
    later.load(&old).unwrap();
    assert!(!later.flock.as_ref().unwrap().met, "the earlier island inherited a later meeting");
    assert_eq!(later.flock.as_ref().unwrap().penned(), later.flock.as_ref().unwrap().sheep.len());
}
