// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Umbrellas: out in the rain with one, and what the wind does about it.

use tango_core::cargo::ItemKind;
use tango_core::game::Game;
use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::people::brolly::{Keeping, TAGS};
use tango_core::people::{self, Act, Doing, Spot};
use tango_core::rover::Controls;
use tango_core::weather::Sky;
use tango_core::island;

const IDLE: Controls = Controls { throttle: 0.0, steer: 0.0, handbrake: false };

/// Steady rain, with this much wind.
fn rain(wind: f32) -> Sky {
    Sky { cover: 1.0, rain: 0.55, wet: 0.8, wind: Vec2::new(0.9, -0.4).normalize() * wind, ..Sky::FAIR }
}

fn day(hour: f64, sky: Sky) -> Game {
    let mut game = crate::new_game();
    game.force_sky(Some(sky));
    game.clock = 5.0 * 86_400.0 + hour * 3600.0;
    people::settle(&mut game.people, &game.world, game.clock);
    game
}

/// Somebody grown up from the house one of them stands by, and the umbrella.
fn owner(game: &Game, k: usize) -> (usize, usize) {
    let house = game.umbrellas.all[k].house;
    (game.people.iter().position(|p| p.house == Some(house) && !p.young).unwrap(), island::tagged(&game.items, TAGS[k]).unwrap())
}

/// Whoever is out with one, and the umbrella.
fn holders(game: &Game) -> Vec<(usize, usize)> {
    let held = |u: &tango_core::people::brolly::Umbrella| Some((u.who?, u.item?)).filter(|_| u.at == Keeping::Hand);
    game.umbrellas.all.iter().filter_map(held).collect()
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

fn keeping(game: &Game, item: usize) -> Keeping {
    game.umbrellas.of(item).unwrap().at
}

/// Somebody from every house with an umbrella has somewhere to be, down on the green.
fn send(game: &mut Game) {
    let green = island::pitches(&game.world)[0].centre;
    for k in 0..TAGS.len() {
        let at = green + Vec2::new(-22.0 - 3.0 * k as f32, -4.0);
        let p = owner(game, k).0;
        game.people[p].drawn =Some(Spot { at, face: 0.0, act: Act::Stand });
    }
}

/// Somebody walking along with theirs up.
fn out_with_one(sky: Sky) -> (Game, usize, usize) {
    for hour in [9.0, 10.5, 12.0, 14.0, 15.5, 17.0] {
        let mut game = day(hour, sky);
        send(&mut game);
        for _ in 0..40 * 60 {
            game.tick(&IDLE, 1.0 / 60.0);
            let found = holders(&game).into_iter().find(|&(p, c)| {
                let q = &game.people[p];
                q.doing == Doing::Walking && game.umbrellas.of(c).unwrap().up == 1.0 && keeping(&game, c) == Keeping::Hand && q.at().distance(q.door) > 6.0
            });
            if let Some((p, c)) = found {
                return (game, p, c);
            }
        }
    }
    panic!("nobody went out with one");
}

#[test]
fn they_stand_by_the_door_when_it_is_dry() {
    let mut game = day(11.0, Sky::FAIR);
    game.tick(&IDLE, 1.0 / 60.0);
    for k in 0..TAGS.len() {
        let (p, c) = owner(&game, k);
        assert_eq!(game.items[c].kind, ItemKind::Umbrella);
        assert_eq!(keeping(&game, c), Keeping::Door);
        let (at, door) = (game.items[c].pos, game.people[p].door);
        assert!(at.xz().distance(door) < 2.5, "{} is {:.1} m from the door", TAGS[k], at.xz().distance(door));
        let up = at.y - game.world.height(at.x, at.z);
        assert!((-0.3..1.6).contains(&up), "{} is {up:.2} m up", TAGS[k]);
    }
}

#[test]
fn rain_has_them_out_and_everybody_else_in() {
    let mut game = day(12.0, rain(3.0));
    send(&mut game);
    let mut out = std::collections::BTreeSet::new();
    for _ in 0..4 {
        for _ in 0..60 * 60 {
            game.tick(&IDLE, 1.0 / 60.0);
        }
        for (p, c) in holders(&game) {
            let (p, u) = (&game.people[p], game.umbrellas.of(c).unwrap());
            if p.outdoors() && u.up == 1.0 {
                out.insert(p.name);
                assert_eq!(u.at, Keeping::Hand);
                assert!(game.items[c].pos.distance(p.pos) < 2.6, "{}'s is not with them", p.name);
            }
        }
        game.clock += 1.5 * 3600.0;
        people::settle(&mut game.people, &game.world, game.clock);
    }
    println!("out with one: {out:?}");
    assert!(out.len() >= 4, "only {out:?}");
}

#[test]
fn a_light_wind_never_has_one_and_a_gale_does() {
    let run = |wind: f32| {
        let (mut game, ..) = out_with_one(rain(wind));
        let (mut turned, mut lost, mut was) = (0, 0, vec![Doing::Indoors; game.people.len()]);
        for _ in 0..180 * 60 {
            game.tick(&IDLE, 1.0 / 60.0);
            for p in 0..game.people.len() {
                let now = game.people[p].doing;
                let new = std::mem::discriminant(&now) != std::mem::discriminant(&was[p]);
                turned += (new && matches!(now, Doing::Wrestling(_))) as usize;
                lost += (new && matches!(now, Doing::Fumbling(_))) as usize;
                was[p] = now;
            }
        }
        println!("{wind} m/s: {turned} turned, {lost} lost in three minutes");
        (turned, lost)
    };
    assert_eq!(run(4.0), (0, 0));
    let (turned, lost) = run(10.0);
    assert!(turned >= 2 && lost >= 1);
}

#[test]
fn one_that_gets_away_is_run_after() {
    let (mut back, mut furthest) = (0, 0.0f32);
    for wind in [6.0, 7.5, 9.0] {
        let (mut game, p, c) = out_with_one(rain(wind));
        let mut us = std::mem::take(&mut game.umbrellas);
        us.catch_out(&mut game.people[p], c, true);
        game.umbrellas = us;
        until(&mut game, 5.0, "running after it", |g| g.people[p].doing == Doing::Chasing);
        let from = game.items[c].pos.xz();
        let (mut far, mut took) = (0.0f32, 0.0);
        for k in 0..90 * 60 {
            game.tick(&IDLE, 1.0 / 60.0);
            if k % 120 == 0 && k < 1500 {
                let it = &game.items[c];
                println!("   {:>4.0}s item {:.1} m on at {:.1} m/s, up {:.2}, {:.1} m from them", k as f32 / 60.0, it.pos.xz().distance(from), it.vel.length(), it.pos.y - game.world.height(it.pos.x, it.pos.z), it.pos.distance(game.people[p].pos));
            }
            far = far.max(game.items[c].pos.xz().distance(from));
            took = k as f32 / 60.0;
            if !matches!(game.people[p].doing, Doing::Chasing | Doing::Scooping(_)) {
                break;
            }
        }
        let got = keeping(&game, c) == Keeping::Hand;
        println!("{wind} m/s: {} {far:.0} m, {took:.0} s, got it {got}, {:?}", game.people[p].name, game.people[p].doing);
        furthest = furthest.max(far);
        back += got as usize;
    }
    // Where there is something for it to catch on, it does.
    assert!(furthest > 4.0, "none went over {furthest:.1} m");
    assert!(back >= 1, "nobody ever catches one");
}

#[test]
fn a_rover_in_the_way_is_thanked() {
    let (mut game, p, c) = out_with_one(rain(7.0));
    // Nobody else about to see to the rover first.
    for (_, q) in game.people.iter_mut().enumerate().filter(|(q, _)| *q != p) {
        q.drawn = None;
        q.doing = Doing::Indoors;
    }
    let mut us = std::mem::take(&mut game.umbrellas);
    us.catch_out(&mut game.people[p], c, true);
    game.umbrellas = us;
    until(&mut game, 8.0, "running after it", |g| g.people[p].doing == Doing::Chasing);
    until(&mut game, 10.0, "down out of the air", |g| {
        let it = &g.items[c];
        it.pos.y - g.world.height(it.pos.x, it.pos.z) < 0.5
    });
    let (pos, on) = (game.items[c].pos.xz(), game.items[c].vel.xz().normalize());
    game.place_rover(pos + on * 1.8, people::heading_to(on.perp()));
    let took = until(&mut game, 40.0, "got it back", |g| g.people[p].brolly.is_some());
    assert!(game.items[c].pos.distance(game.rover.pos) < 3.0, "it went by");
    until(&mut game, 1.0, "said so", |g| g.people[p].wave > 0.0);
    println!("{} had it back in {took:.1} s", game.people[p].name);
}

#[test]
fn a_stray_left_on_a_step_is_taken_in_and_stays_there() {
    let mut game = day(11.0, Sky::FAIR);
    game.tick(&IDLE, 1.0 / 60.0);
    // A house that never had one, with somebody in.
    let has = |g: &Game, h: usize| g.umbrellas.all.iter().any(|u| u.house == h && u.at == Keeping::Door);
    let p = (0..game.people.len()).find(|&i| game.people[i].doing == Doing::Indoors && game.people[i].house.is_some_and(|h| !has(&game, h))).unwrap();
    let house = game.people[p].house.unwrap();
    let step = game.people[p].door;
    let c = game.umbrellas.all[0].item.unwrap();
    game.umbrellas.all[0].at = Keeping::Loose;
    game.items[c].stand(tango_core::glam::Vec3::new(step.x, game.world.height(step.x, step.y) + 0.25, step.y), Default::default());
    game.items[c].carried = false;
    until(&mut game, 60.0, "fetched in", |g| keeping(g, c) == Keeping::Door && g.umbrellas.of(c).unwrap().house == house);
}

#[test]
fn one_left_at_a_neighbours_is_theirs_to_go_out_with() {
    let mut game = day(18.0, rain(2.0));
    // One whose own stove is out, and a fire to sit by in a house without one.
    let heats = |k: &usize| game.woodpiles.left(game.umbrellas.all[*k].house).is_some();
    let (p, c) = owner(&game, (0..TAGS.len()).find(heats).unwrap());
    let house = game.people[p].house.unwrap();
    let yard = game.woodpiles.yards.iter().position(|y| y.house == house).unwrap();
    game.woodpiles.piles[yard].wood = 0.0;
    game.tick(&IDLE, 1.0 / 60.0);
    game.look_up();
    let bare = game.lit.iter().copied().find(|h| game.umbrellas.all.iter().all(|u| u.house != *h)).unwrap();
    let there = people::rooms::doorstep(&game.world.obstacles[bare]);
    game.people[p].drawn = Some(Spot { at: there, face: 0.0, act: Act::Visit });
    until(&mut game, 20.0, "out with it", |g| keeping(g, c) == Keeping::Hand);
    // Most of the way there.
    let y = game.world.height(there.x, there.y);
    game.people[p].pos = tango_core::glam::Vec3::new(there.x, y, there.y);
    until(&mut game, 30.0, "in at the neighbour's", |g| g.people[p].guest == Some(bare));
    game.tick(&IDLE, 1.0 / 60.0);
    assert_eq!((keeping(&game, c), game.umbrellas.of(c).unwrap().house), (Keeping::Door, bare));
    assert!(game.items[c].pos.xz().distance(there) < 2.5);
}
