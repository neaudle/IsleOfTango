// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Umbrellas: out in the rain with one, and what the wind does about it.

use tango_core::cargo::ItemKind;
use tango_core::game::events::UmbrellaEvent::{Saved, Sheltered};
use tango_core::game::{Event, Game};
use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::people::brolly::{Keeping, OWNERS};
use tango_core::people::{self, Doing};
use tango_core::rover::Controls;
use tango_core::weather::Sky;
use tango_core::island;

const IDLE: Controls = Controls { throttle: 0.0, steer: 0.0, handbrake: false, reach: 0.0, wrist: 0.0 };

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

fn owner(game: &Game, k: usize) -> (usize, usize) {
    let (name, tag) = OWNERS[k];
    (game.people.iter().position(|p| p.name == name).unwrap(), island::tagged(&game.items, tag).unwrap())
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

fn keeping(game: &Game, item: usize) -> Keeping {
    game.umbrellas.of(item).unwrap().at
}

/// Somebody walking along with theirs up.
fn out_with_one(sky: Sky) -> (Game, usize, usize) {
    for hour in [9.0, 10.5, 12.0, 14.0, 15.5, 17.0] {
        let mut game = day(hour, sky);
        for _ in 0..40 * 60 {
            game.tick(&IDLE, 1.0 / 60.0);
            let found = (0..OWNERS.len()).map(|k| owner(&game, k)).find(|&(p, c)| {
                let q = &game.people[p];
                q.doing == Doing::Walking && !q.travelling() && game.umbrellas.of(c).unwrap().up == 1.0 && keeping(&game, c) == Keeping::Hand && q.at().distance(q.door) > 6.0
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
    for k in 0..OWNERS.len() {
        let (p, c) = owner(&game, k);
        assert_eq!(game.items[c].kind, ItemKind::Umbrella);
        assert_eq!(keeping(&game, c), Keeping::Door);
        let (at, door) = (game.items[c].pos, game.people[p].door);
        assert!(at.xz().distance(door) < 2.5, "{} is {:.1} m from the door", OWNERS[k].1, at.xz().distance(door));
        let up = at.y - game.world.height(at.x, at.z);
        assert!((-0.3..1.6).contains(&up), "{} is {up:.2} m up", OWNERS[k].1);
    }
}

#[test]
fn rain_has_them_out_and_everybody_else_in() {
    let mut game = day(9.0, rain(3.0));
    let mut out = std::collections::BTreeSet::new();
    for _ in 0..4 {
        for _ in 0..60 * 60 {
            game.tick(&IDLE, 1.0 / 60.0);
        }
        for k in 0..OWNERS.len() {
            let (p, c) = owner(&game, k);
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
            for k in 0..OWNERS.len() {
                let (p, _) = owner(&game, k);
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
    let mut back = 0;
    for wind in [6.0, 7.5, 9.0] {
        let (mut game, p, c) = out_with_one(rain(wind));
        let mut us = std::mem::take(&mut game.umbrellas);
        us.catch_out(&mut game.people[p], c, true);
        game.umbrellas = us;
        let mut seen = Vec::new();
        until(&mut game, 5.0, "running after it", &mut seen, |g| g.people[p].doing == Doing::Chasing);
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
        assert!(far > 4.0, "it only went {far:.1} m");
        back += got as usize;
    }
    assert!(back >= 1, "nobody ever catches one");
}

#[test]
fn a_rover_in_the_way_is_thanked_and_kept_dry() {
    let (mut game, p, c) = out_with_one(rain(7.0));
    let mut us = std::mem::take(&mut game.umbrellas);
    us.catch_out(&mut game.people[p], c, true);
    game.umbrellas = us;
    let mut seen = Vec::new();
    until(&mut game, 8.0, "running after it", &mut seen, |g| g.people[p].doing == Doing::Chasing);
    until(&mut game, 10.0, "down out of the air", &mut seen, |g| {
        let it = &g.items[c];
        it.pos.y - g.world.height(it.pos.x, it.pos.z) < 0.5
    });
    let (pos, on) = (game.items[c].pos.xz(), game.items[c].vel.xz().normalize());
    game.place_rover(pos + on * 1.8, people::heading_to(on.perp()));
    let took = until(&mut game, 40.0, "got it back", &mut seen, |g| g.people[p].brolly.is_some());
    assert!(game.items[c].pos.distance(game.rover.pos) < 3.0, "it went by");
    until(&mut game, 1.0, "said so", &mut seen, |g| g.people[p].wave > 0.0);
    assert!(seen.contains(&Event::Umbrella(Saved(p, c))), "nobody noticed");
    println!("{} had it back in {took:.1} s", game.people[p].name);
    let over = until(&mut game, 40.0, "over the lens", &mut seen, |g| g.umbrellas.over_lens && matches!(g.people[p].doing, Doing::Shielding(t) if t > 0.0));
    println!("and over the lens {over:.1} s later");
    assert!(seen.contains(&Event::Umbrella(Sheltered(p))));
    // It is put away in the end, and the rover left to it.
    let kept = until(&mut game, 60.0, "off again", &mut seen, |g| !matches!(g.people[p].doing, Doing::Shielding(_)));
    assert!(kept > 10.0, "only {kept:.1} s of it");
}

#[test]
fn a_dry_lens_under_one_and_a_wet_one_without() {
    let wet = |held: bool| {
        let (mut game, p, c) = out_with_one(rain(3.0));
        let q = &game.people[p];
        game.place_rover(q.at() + q.forward().xz() * 2.5, 0.0);
        let mut us = std::mem::take(&mut game.umbrellas);
        us.hand(&mut game.people[p], c, held);
        game.umbrellas = us;
        if held {
            // (Held there, that is, and not only carried past.)
            until(&mut game, 40.0, "over the lens", &mut Vec::new(), |g| g.umbrellas.over_lens && matches!(g.people[p].doing, Doing::Shielding(t) if t > 0.0));
        } else {
            // Out where nobody is walking by to take pity on it.
            game.place_rover(Vec2::new(2300.0, 2500.0), 0.0);
        }
        game.rover.glass = Default::default();
        for _ in 0..8 * 60 {
            game.tick(&IDLE, 1.0 / 60.0);
        }
        game.rover.glass.spots.len()
    };
    let (under, out) = (wet(true), wet(false));
    println!("under {under:?}, out {out:?}");
    assert!(under == 0 && out > 0);
}

#[test]
fn they_are_left_outside_the_pub() {
    let mut game = day(17.0, rain(3.0));
    let mut row = std::collections::BTreeSet::new();
    // An evening of it, at thirty island seconds to the second.
    for _ in 0..8 * 60 {
        for _ in 0..60 {
            game.tick(&IDLE, 1.0 / 60.0);
        }
        for k in 0..OWNERS.len() {
            let (p, c) = owner(&game, k);
            let q = &game.people[p];
            if q.out_for_the_evening() && !q.outdoors() && keeping(&game, c) == Keeping::Hand {
                let at = game.items[c].pos;
                assert_eq!(game.umbrellas.of(c).unwrap().up, 0.0);
                assert!(at.xz().distance(q.at()) < 14.0, "{} left it at {at}, and is at {}", q.name, q.pos);
                row.insert(q.name);
            }
        }
    }
    println!("in the row: {row:?}");
    assert!(!row.is_empty(), "nobody took one to the pub");
}

#[test]
fn a_save_knows_whose_is_where() {
    let (mut game, p, c) = out_with_one(rain(7.0));
    let same = |game: &Game| {
        let mut back = crate::new_game();
        back.load(&game.save()).unwrap();
        back.force_sky(Some(rain(7.0)));
        back.tick(&IDLE, 1.0 / 60.0);
        back
    };
    let mut held = same(&game);
    for _ in 0..30 {
        held.tick(&IDLE, 1.0 / 60.0);
    }
    assert!(keeping(&held, c) != Keeping::Loose, "it was in their hand");
    let mut us = std::mem::take(&mut game.umbrellas);
    us.catch_out(&mut game.people[p], c, true);
    game.umbrellas = us;
    until(&mut game, 8.0, "running after it", &mut Vec::new(), |g| g.people[p].doing == Doing::Chasing);
    let mut loose = same(&game);
    assert_eq!(keeping(&loose, c), Keeping::Loose);
    assert!(loose.items[c].pos.distance(game.items[c].pos) < 0.5);
    until(&mut loose, 200.0, "somebody has it again, or it lies there", &mut Vec::new(), |g| keeping(g, c) == Keeping::Hand || g.items[c].asleep);
}
