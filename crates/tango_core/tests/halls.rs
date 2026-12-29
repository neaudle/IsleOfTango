// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Buildings to drive into (`world/halls.rs`), and the depot, which is one.

use std::sync::OnceLock;
use tango_core::cargo::{Item, ItemKind};
use tango_core::game::events::BotEvent;
use tango_core::game::{Event, Game};
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::island::{self, MARO};
use tango_core::kit::{Fitting, Spot};
use tango_core::people::{self, Doing};
use tango_core::rover::Controls;
use tango_core::world::halls::{DOOR, SILL};
use tango_core::world::{Look, World};

const IDLE: Controls = Controls { throttle: 0.0, steer: 0.0, handbrake: false, reach: 0.0, wrist: 0.0 };

fn islands() -> &'static [World] {
    static ALL: OnceLock<Vec<World>> = OnceLock::new();
    ALL.get_or_init(|| [42, 7, 1234].map(World::new).into())
}

fn run(game: &mut Game, input: Controls, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
    }
}

/// The rover on the depot's floor, or outside it: across, and towards the
/// door from the middle.
fn at(x: f32, z: f32, nose_in: bool) -> Game {
    let mut game = crate::new_game();
    let hall = game.world.plots.halls[0];
    let way = hall.out(Vec2::new(0.0, if nose_in { -1.0 } else { 1.0 })) - hall.centre;
    game.place_rover(hall.out(Vec2::new(x, z)), people::heading_to(way));
    run(&mut game, IDLE, 1.0);
    game
}

#[test]
fn only_workshops_have_open_interiors() {
    let game = crate::new_game();
    for building in game.world.obstacles.iter().filter(|o| o.look == Look::Depot) {
        assert_eq!(building.hollow(), game.world.hall_at(building.centre.xz()).is_some(), "building at {}", building.centre);
    }
}

#[test]
fn the_floor_is_level_and_flush_with_the_yard() {
    for world in islands() {
        for hall in &world.plots.halls {
            let height = |x: f32, z: f32| {
                let p = hall.out(Vec2::new(x, z));
                world.height(p.x, p.y)
            };
            for k in 0..40 {
                let (x, z) = ((k % 8) as f32 / 3.5 - 1.0, (k / 8) as f32 / 2.0 - 1.0);
                assert_eq!(height(x * hall.half.x * 0.98, z * hall.half.y * 0.98), hall.floor);
            }
            // In over the sill there is nothing to climb.
            for x in [-DOOR.x, 0.0, DOOR.x] {
                let mut last = hall.floor;
                for k in 0..30 {
                    let h = height(x * 0.95, hall.half.y + SILL * k as f32 / 15.0);
                    assert!((h - last).abs() < 0.05, "a step of {} m in the doorway", h - last);
                    last = h;
                }
            }
            // Nothing else has been put up through it.
            for ob in world.obstacles.iter().filter(|o| !matches!(o.look, Look::Wall | Look::Vault | Look::Depot | Look::Workbench | Look::Shelf | Look::Barrel)) {
                assert!(!hall.covers(ob.centre.xz()), "{:?} at {}", ob.look, ob.centre);
            }
        }
    }
}

#[test]
fn it_drives_in_works_at_the_bench_and_backs_out() {
    let mut game = at(0.0, 9.5, true);
    let hall = game.world.plots.halls[0];
    run(&mut game, Controls { throttle: 0.45, ..IDLE }, 4.0);
    run(&mut game, Controls { handbrake: true, ..IDLE }, 1.5);
    let q = hall.local(game.rover.pos.xz());
    assert!(hall.covers(game.rover.pos.xz()), "it stopped at {q}");
    assert!((game.rover.pos.y - hall.floor).abs() < 0.5 && !game.rover.tipped());
    // Everything on the counter is in reach from there, and the lead is live.
    assert!(game.at_post());
    let part = island::tagged(&game.items, "kit-meters").unwrap();
    game.stores.credit = game.owing(part).unwrap();
    game.bench_put(part, Spot::On).unwrap();
    assert!(game.kit.has(Fitting::Meters));
    for _ in 0..600 {
        game.tick(&Controls { throttle: -0.45, ..IDLE }, 1.0 / 60.0);
        if hall.local(game.rover.pos.xz()).y > hall.half.y + 1.5 {
            break;
        }
    }
    assert!(!hall.covers(game.rover.pos.xz()), "it is still at {}", hall.local(game.rover.pos.xz()));
}

#[test]
fn its_walls_stop_a_rover_from_either_side() {
    let mut game = at(0.0, -2.5, true);
    let hall = game.world.plots.halls[0];
    run(&mut game, Controls { throttle: 0.6, ..IDLE }, 5.0);
    let q = hall.local(game.rover.pos.xz());
    assert!(q.y > -hall.half.y && q.y < -hall.half.y + 1.4, "through the back wall, at {q}");
    // Beside the doorway, from the yard.
    let mut game = at(3.1, 8.0, true);
    run(&mut game, Controls { throttle: 0.4, ..IDLE }, 4.0);
    assert!(!hall.covers(game.rover.pos.xz()));
}

#[test]
fn what_lands_on_the_roof_stays_out_and_what_is_thrown_up_inside_comes_down() {
    let mut game = at(0.0, 9.0, true);
    let hall = game.world.plots.halls[0];
    let i = game.items.iter().position(|it| it.kind == ItemKind::Parcel).unwrap();
    let drop = |game: &mut Game, up: f32, vel: f32| {
        let (p, it) = (hall.out(Vec2::new(0.5, 0.5)), &mut game.items[i]);
        *it = Item::at(ItemKind::Parcel, Vec3::new(p.x, hall.floor + up, p.y), it.rot).tagged(it.tag);
        it.vel = Vec3::Y * vel;
        it.wake();
    };
    drop(&mut game, hall.half.x + 1.0, 0.0);
    let mut low = f32::MAX;
    for _ in 0..90 {
        game.tick(&IDLE, 1.0 / 60.0);
        low = low.min(game.items[i].pos.y - hall.floor);
    }
    assert!(low > hall.half.x - 0.3, "it came through the roof, to {low} m");
    drop(&mut game, 2.0, 9.0);
    let mut high = 0.0f32;
    for _ in 0..150 {
        game.tick(&IDLE, 1.0 / 60.0);
        high = high.max(game.items[i].pos.y - hall.floor);
    }
    assert!(high < hall.half.x && game.items[i].pos.y - hall.floor < 0.6, "up to {high} m, and it lies at {}", game.items[i].pos.y - hall.floor);
}

#[test]
fn whoever_works_in_it_finds_the_door() {
    let mut game = crate::new_game();
    let hall = game.world.plots.halls[0];
    let inside = |g: &Game| hall.covers(g.people[MARO].at());
    // Some time in the morning he is at the bench.
    let found = (0..200).any(|k| {
        game.clock = 3.0 * 86_400.0 + 7.0 * 3600.0 + k as f64 * 120.0;
        people::settle(&mut game.people, &game.errands, &game.world, game.clock);
        inside(&game)
    });
    assert!(found && matches!(game.people[MARO].doing, Doing::At(_)), "he is never in there");
    // His next stop is out in the yard. It is a walk of some fifteen metres.
    let mut out = None;
    for k in 0..(90 * 60) {
        game.tick(&IDLE, 1.0 / 60.0);
        if out.is_none() && !inside(&game) {
            out = Some(k / 60);
        }
    }
    assert!(out.is_some(), "he never came out: {:?} at {}", game.people[MARO].doing, hall.local(game.people[MARO].at()));
}

#[test]
fn a_job_outside_calls_him_from_the_bench_by_way_of_the_door() {
    // Dinner is on the shelf round the side of the building, and the cooler
    // stands waiting for it: near by, with a wall between. Its drone has
    // been up for the tin once today and come back without.
    let mut game = crate::new_game();
    let today = game.day();
    game.bot.as_mut().unwrap().gave_up = Some(today);
    let hall = game.world.plots.halls[0];
    let day = 3.0 * 86_400.0;
    let found = (0..200).any(|k| {
        game.clock = day + 7.0 * 3600.0 + k as f64 * 90.0;
        people::settle(&mut game.people, &game.errands, &game.world, game.clock);
        hall.covers(game.people[MARO].at())
    });
    assert!(found);
    game.clock = day + 12.1 * 3600.0;
    let mut loaded = None;
    for k in 0..(60 * 60) {
        game.tick(&IDLE, 1.0 / 60.0);
        if game.events.drain(..).any(|e| matches!(e, Event::Bot(BotEvent::Loaded(MARO, _)))) {
            loaded = Some(k / 60);
            break;
        }
    }
    let maro = &game.people[MARO];
    assert!(loaded.is_some_and(|s| s < 45), "loaded after {loaded:?} s: {:?} at {}", maro.doing, hall.local(maro.at()));
}

#[test]
fn it_does_not_rain_in_there() {
    let mut game = at(0.0, 0.0, true);
    game.weather.forced = Some(tango_core::weather::Sky { rain: 1.0, cover: 1.0, ..game.sky });
    run(&mut game, IDLE, 6.0);
    assert!(game.sky.rain > 0.5);
    assert_eq!(game.rover.glass.spots.iter().filter(|s| s.rain).count(), 0);
}
