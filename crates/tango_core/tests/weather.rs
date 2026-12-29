// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The weather, and what it does to the road, the rover's lens and the
//! people who would rather not stand out in it.

use std::sync::{Arc, OnceLock};
use tango_core::cargo::{self, Item, ItemKind};
use tango_core::game::{DUSK, Game};
use tango_core::glam::{Vec2, Vec3};
use tango_core::island;
use tango_core::people::Doing;
use tango_core::rover::Controls;
use tango_core::weather::Sky;
use tango_core::world::{Surface, World};

fn island() -> Arc<World> {
    static WORLD: OnceLock<Arc<World>> = OnceLock::new();
    WORLD.get_or_init(|| Arc::new(World::new(42))).clone()
}

fn bench(surface: Surface, sky: Sky) -> Game {
    let mut game = Game::in_world(Arc::new(World::bench(surface, 0.0, 0.0)), Vec2::new(1000.0, 1000.0), 0.0);
    game.force_sky(Some(sky));
    game
}

fn run(game: &mut Game, input: Controls, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
        game.events.clear();
    }
}

const GO: Controls = Controls { throttle: 1.0, steer: 0.0, handbrake: false, right: false, reach: 0.0, wrist: 0.0 };
const IDLE: Controls = Controls { throttle: 0.0, steer: 0.0, handbrake: false, right: false, reach: 0.0, wrist: 0.0 };
const SHOWER: Sky = Sky { cover: 1.0, rain: 0.8, fog: 0.2, wet: 1.0, wind: Vec2::new(6.0, -2.0) };

#[test]
fn the_same_hour_has_the_same_sky_and_a_week_has_every_kind() {
    let game = Game::in_world(island(), island::START, 0.0);
    let again = Game::in_world(island(), Vec2::new(5390.0, 2390.0), 0.0);
    let depot = island::START;
    let ramsfold = Vec2::new(5390.0, 2390.0);
    let (mut rain, mut fair, mut fog, mut apart) = (0, 0, 0, 0);
    let mut worst_jump = 0.0f32;
    let mut last = game.weather.at(game.clock, depot, 20.0);
    for step in 0..(7 * 24 * 12) {
        let t = game.clock + step as f64 * 300.0;
        let here = game.weather.at(t, depot, 20.0);
        // Whoever asks, and from wherever, gets the same answer.
        assert_eq!(here, again.weather.at(t, depot, 20.0));
        let there = game.weather.at(t, ramsfold, 25.0);
        rain += (here.rain > 0.3) as u32;
        fair += (here.cover < 0.3 && here.fog < 0.1) as u32;
        fog += (here.fog > 0.5) as u32;
        apart += ((here.rain > 0.3) != (there.rain > 0.3)) as u32;
        worst_jump = worst_jump.max((here.cover - last.cover).abs());
        last = here;
        for v in [here.cover, here.rain, here.fog, here.wet] {
            assert!((0.0..=1.0).contains(&v), "{here:?}");
        }
        assert!(here.wet >= here.rain * 0.99, "rain that leaves the road dry: {here:?}");
    }
    let hours = |n: u32| n as f32 / 12.0;
    assert!(hours(rain) > 8.0 && hours(rain) < 60.0, "{} h of rain in a week", hours(rain));
    assert!(hours(fair) > 40.0, "{} h of fair weather in a week", hours(fair));
    assert!(hours(fog) > 3.0, "{} h of fog in a week", hours(fog));
    assert!(hours(apart) > 6.0, "the two islands had the same rain all week");
    assert!(worst_jump < 0.5, "the sky jumped by {worst_jump} in five minutes");
    // A new game opens under a sky you can see the island by.
    let opening = game.sky;
    assert!(opening.rain == 0.0 && opening.fog < 0.2, "{opening:?}");
}

#[test]
fn the_ground_stays_wet_after_the_shower_and_then_dries() {
    let game = Game::in_world(island(), island::START, 0.0);
    // Find a real shower over the depot and follow the road through it.
    let mut t = game.clock;
    while game.weather.at(t, island::START, 20.0).rain < 0.4 {
        t += 300.0;
        assert!(t < game.clock + 7.0 * 86_400.0, "no rain in a week");
    }
    while game.weather.at(t, island::START, 20.0).rain > 0.0 {
        t += 300.0;
    }
    let just_after = game.weather.at(t + 600.0, island::START, 20.0);
    assert!(just_after.rain == 0.0 && just_after.wet > 0.5, "{just_after:?}");
    let mut dry = None;
    for k in 1..60 {
        let sky = game.weather.at(t + k as f64 * 600.0, island::START, 20.0);
        if sky.rain > 0.0 {
            break;
        }
        if sky.wet < 0.05 && sky.fog < 0.1 {
            dry = Some(k * 10);
            break;
        }
    }
    if let Some(minutes) = dry {
        assert!(minutes > 40, "dry {minutes} minutes after the rain");
    }
}

#[test]
fn a_wet_road_takes_longer_to_stop_on_and_wet_sand_carries_better() {
    let stop = |surface, sky| {
        let mut game = bench(surface, sky);
        run(&mut game, IDLE, 1.0);
        run(&mut game, GO, 4.0);
        let from = game.rover.pos;
        let brake = Controls { throttle: -1.0, handbrake: true, ..IDLE };
        let mut seconds = 0.0;
        while game.rover.vel.length() > 0.3 && seconds < 10.0 {
            run(&mut game, brake, 0.1);
            seconds += 0.1;
        }
        game.rover.pos.distance(from)
    };
    let (dry, wet) = (stop(Surface::Asphalt, Sky::FAIR), stop(Surface::Asphalt, SHOWER));
    assert!(wet > dry * 1.06, "asphalt: {dry} m dry, {wet} m wet");
    let reach = |surface, sky| {
        let mut game = bench(surface, sky);
        run(&mut game, IDLE, 1.0);
        let from = game.rover.pos;
        run(&mut game, GO, 4.0);
        game.rover.pos.distance(from)
    };
    let (dry, wet) = (reach(Surface::Dirt, Sky::FAIR), reach(Surface::Dirt, SHOWER));
    assert!(wet < dry * 0.95, "a dirt track: {dry} m dry, {wet} m wet");
    let (dry, wet) = (reach(Surface::Sand, Sky::FAIR), reach(Surface::Sand, SHOWER));
    assert!(wet > dry * 1.03, "sand: {dry} m dry, {wet} m wet");
}

#[test]
fn rain_beads_on_the_lens_until_the_blade_or_the_sun_clears_it() {
    let mut game = bench(Surface::Asphalt, SHOWER);
    run(&mut game, IDLE, 8.0);
    let parked = game.rover.glass.spots.len();
    assert!(parked > 3, "{parked} beads after eight seconds parked in a downpour");
    assert!(game.rover.glass.spots.iter().all(|s| s.rain));
    game.rover.glass.wipe();
    run(&mut game, IDLE, 0.9);
    assert!(game.rover.glass.spots.len() < parked / 2 + 2, "the blade left {}", game.rover.glass.spots.len());
    // Driving into it wets the glass faster than standing in it.
    let mut driving = bench(Surface::Asphalt, SHOWER);
    run(&mut driving, GO, 8.0);
    assert!(driving.rover.glass.spots.len() > parked, "{} driving, {parked} parked", driving.rover.glass.spots.len());
    // And it dries by itself when the shower has gone.
    driving.force_sky(Some(Sky::FAIR));
    run(&mut driving, IDLE, 16.0);
    assert!(driving.rover.glass.spots.is_empty(), "{} beads never dried", driving.rover.glass.spots.len());
}

#[test]
fn fog_at_noon_lights_the_lamps() {
    let mut game = bench(Surface::Asphalt, Sky::FAIR);
    run(&mut game, IDLE, 1.5);
    assert!(game.light() > DUSK && !game.rover.lamps(game.light()).0);
    game.force_sky(Some(Sky { fog: 1.0, cover: 1.0, rain: 0.7, ..Sky::FAIR }));
    run(&mut game, IDLE, 1.5);
    assert!(game.rover.lamps(game.light()).0, "light {}", game.light());
    assert!(game.sky.visibility() < 200.0);
}

#[test]
fn the_depot_cooler_still_makes_the_climb_in_a_downpour() {
    use tango_core::bot::{self, Leg};
    use tango_core::people;
    use tango_core::rover::Rover;
    let mut game = Game::in_world(island(), Vec2::new(2300.0, 2500.0), 0.0);
    game.force_sky(Some(SHOWER));
    // On the wet Saddle Road, 160 m short of the mast and on its way up.
    let world = game.world.clone();
    let route = world.route(bot::BAY, bot::MAST_STOP);
    let (mut left, mut i) = (0.0, route.len() - 1);
    while i > 1 && left < 160.0 {
        left += route[i].distance(route[i - 1]);
        i -= 1;
    }
    let b = game.bot.as_mut().unwrap();
    b.rover = Rover::parked(b.rover.spec.clone(), &world, route[i], people::heading_to(route[i + 1] - route[i]));
    b.set_out(&world, Leg::Up);
    let mut seconds = 0.0;
    while game.bot.as_ref().unwrap().leg != Leg::Mast && seconds < 150.0 {
        run(&mut game, IDLE, 1.0);
        seconds += 1.0;
    }
    let b = game.bot.as_ref().unwrap();
    assert_eq!(b.leg, Leg::Mast, "stuck on the wet hill at {:?} after {seconds} s", b.at());
    assert!(b.rover.up().y > 0.9, "it went over on the wet road");
}

#[test]
fn a_shower_sends_people_in_but_not_the_fisherman_and_a_parcel_brings_them_out() {
    let mut game = Game::in_world(island(), Vec2::new(2300.0, 2500.0), 0.0);
    game.bot = None;
    game.force_sky(Some(Sky::FAIR));
    let who = |game: &Game, name: &str| game.people.iter().position(|p| p.name == name).unwrap();
    let (tove, ibuki) = (who(&game, "Tove"), who(&game, "Ibuki"));
    run(&mut game, IDLE, 2.0);
    assert!(game.people[tove].outdoors() && game.people[ibuki].outdoors());
    let bench_spot = game.people[tove].at();
    // It comes on to rain.
    game.force_sky(Some(SHOWER));
    let mut seconds = 0.0;
    while game.people[tove].outdoors() && seconds < 90.0 {
        run(&mut game, IDLE, 1.0);
        seconds += 1.0;
    }
    assert_eq!(game.people[tove].doing, Doing::Indoors, "Tove is still out after {seconds} s of rain");
    assert!(seconds > 3.0, "she was indoors at once: nobody saw her go");
    assert!(game.people[ibuki].outdoors(), "Ibuki packed up for a shower");
    // Her paint turns up outside in the wet: she comes out for it.
    let errand = game.errands.iter().position(|e| e.who == tove).unwrap();
    let item = game.errands[errand].item;
    let door = game.people[tove].door;
    // On the path, clear of the yard wall.
    game.place_rover(door + Vec2::new(2.4, -1.2), 0.0);
    let pos = cargo::rack_centre(&game.rover) + Vec3::Y * 0.08;
    game.items[item] = Item::at(ItemKind::Parcel, pos, game.rover.rot);
    let held = Controls { handbrake: true, ..IDLE };
    let mut seconds = 0.0;
    while game.people[tove].carrying.is_none() && seconds < 40.0 {
        run(&mut game, held, 0.5);
        seconds += 0.5;
    }
    assert!(
        game.people[tove].carrying.is_some(),
        "she left her parcel on the rack in the rain: {:?}, she is at {:?}, the rover at {:?}, the parcel at {:?}, stage {:?}",
        game.people[tove].doing,
        game.people[tove].pos,
        game.rover.pos,
        game.items[item].pos,
        game.errands[errand].stage
    );
    // The sky clears and she is back at the hull.
    game.force_sky(Some(Sky::FAIR));
    let mut seconds = 0.0;
    while game.people[tove].at().distance(bench_spot) > 6.0 && seconds < 120.0 {
        run(&mut game, held, 1.0);
        seconds += 1.0;
    }
    assert!(game.people[tove].outdoors() && game.people[tove].at().distance(bench_spot) <= 6.0, "Tove never went back to the skiff: {:?}", game.people[tove].doing);
}
