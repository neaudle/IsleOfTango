// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Running water: burns that fall to the sea, rise after rain, and lie
//! across the roads at fords. What a ford does to a rover is not written
//! down anywhere; it is measured here on the physics the player drives.

use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use tango_core::game::{Driver, Game};
use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::setup::Setup;
use tango_core::weather::{Sky, Weather};
use tango_core::world::{BURN_LOW, BURN_RISE, Surface, World};

/// The burns' water level belongs to the world, so tests that set the
/// weather over it take turns.
fn island() -> (Arc<World>, MutexGuard<'static, ()>) {
    static WORLD: OnceLock<Arc<World>> = OnceLock::new();
    static TURN: Mutex<()> = Mutex::new(());
    let turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    (WORLD.get_or_init(|| Arc::new(World::new(42))).clone(), turn)
}

const STOCK: Setup = Setup { ride: 0, springs: 0, wheelbase: 0, gearing: 0 };
const TALL: Setup = Setup { ride: 2, ..STOCK };
const DOWNPOUR: Sky = Sky { cover: 1.0, rain: 1.0, fog: 0.2, wet: 1.0, ..Sky::FAIR };

fn ford(world: &World, name: &str) -> (usize, Vec2, Vec2, Vec2) {
    let b = world.burns.iter().position(|b| b.name == name).unwrap();
    let (at, road) = world.burns[b].fords[0];
    // Which way the road goes through, and which way the water goes.
    let pts = &world.roads[road].pts;
    let i = (0..pts.len() - 1).min_by(|&a, &c| pts[a].xz().distance_squared(at).total_cmp(&pts[c].xz().distance_squared(at))).unwrap();
    let along = (pts[i + 1].xz() - pts[i].xz()).normalize();
    let down = world.ground(at.x, at.y).flow.normalize();
    (b, at, along, down)
}

/// Drive through a ford from 9 m short of it to 9 m beyond. Says whether
/// the rover got there, and how far downstream the water carried it.
fn cross(world: &Arc<World>, name: &str, setup: Setup, sky: Sky) -> (bool, f32) {
    cross_from(world, name, setup, sky, false)
}

/// The same, coming back the other way if `back`.
fn cross_from(world: &Arc<World>, name: &str, setup: Setup, sky: Sky, back: bool) -> (bool, f32) {
    let (_, at, along, down) = ford(world, name);
    let along = if back { -along } else { along };
    let from = at - along * 9.0;
    let mut game = Game::in_world(world.clone(), from, along.x.atan2(-along.y));
    game.force_sky(Some(sky));
    game.setup = setup;
    game.rover.spec = setup.spec();
    game.place_rover(from, along.x.atan2(-along.y));
    let mut driver = Driver::along(vec![at - along * 4.0, at, at + along * 4.0, at + along * 9.0], 1.6);
    // Off the line of the road, on the side the water is going.
    let side = (down - along * down.dot(along)).normalize();
    let mut carried = 0.0f32;
    let (mut deepest, mut fastest, mut wet_for) = (0.0f32, 0.0f32, 0.0f32);
    for _ in 0..60 * 40 {
        let input = driver.controls(&game.rover);
        game.tick(&input, 1.0 / 60.0);
        carried = carried.max((game.rover.pos.xz() - at).dot(side));
        let g = world.ground(game.rover.pos.x, game.rover.pos.z);
        if let Some(w) = g.water {
            deepest = deepest.max(w - g.height);
            fastest = fastest.max(g.flow.length());
            wet_for += 1.0 / 60.0;
        }
        if driver.arrived() {
            break;
        }
    }
    let over = (game.rover.pos.xz() - at).dot(along) > 6.0 && !game.rover.tipped() && !game.rover.flooded;
    // Shown with `--nocapture`, for tuning a ford.
    println!(
        "{name}{}, ride {}, rain {}: over {over}, carried {carried:.2} m, ends {:.1} m along, tipped {}, flooded {}; water up to {deepest:.2} m deep and {fastest:.1} m/s, in it {wet_for:.1} s",
        if back { " coming back" } else { "" },
        setup.ride,
        sky.rain,
        (game.rover.pos.xz() - at).dot(along),
        game.rover.tipped(),
        game.rover.flooded
    );
    (over && carried < 3.0, carried)
}

#[test]
fn every_burn_falls_all_the_way_to_the_sea_and_keeps_to_its_bed() {
    let (world, _turn) = island();
    assert_eq!(world.burns.len(), 3);
    for burn in &world.burns {
        burn.set_spate(1.0);
        for pair in burn.pts.windows(2) {
            assert!(pair[1].y < pair[0].y, "{} runs uphill at {}", burn.name, pair[1]);
        }
        let mouth = burn.pts.last().unwrap();
        assert!(mouth.y < -0.5 && world.ground(mouth.x, mouth.z).surface == Surface::Water, "{} never reaches the sea", burn.name);
        // In full spate the water is in the bed and nowhere else: beyond
        // the widest ford's banks is dry land, all the way down to the shore.
        let n = burn.pts.len();
        let mut wet = 0;
        for i in 1..n - 1 {
            let p = burn.pts[i];
            if p.y < 0.6 {
                break;
            }
            let dir = (burn.pts[i + 1] - burn.pts[i - 1]).xz().normalize();
            let side = Vec2::new(-dir.y, dir.x);
            for d in [-6.5, 6.5] {
                let q = p.xz() + side * d;
                assert!(world.ground(q.x, q.y).water.is_none(), "{} is over its bank at {q}", burn.name);
            }
            let g = world.ground(p.x, p.z);
            wet += g.water.is_some() as usize;
            assert!(g.flow.length() < 3.0 && g.water.is_none_or(|w| w - g.height < 0.5), "{} is {:?} deep at {}", burn.name, g.water.map(|w| w - g.height), p);
        }
        assert!(wet > n / 2, "{} is mostly dry in a cloudburst: {wet} of {n}", burn.name);
        // Where a road goes through it, it is gravel or dirt: nobody
        // fords asphalt. The burn out of the tarn meets no road at all.
        assert_eq!(burn.fords.len(), (burn.name != "Tarn Burn") as usize, "{} and its roads", burn.name);
        for (k, (at, road)) in burn.fords.iter().enumerate() {
            assert_ne!(world.roads[*road].kind, Surface::Asphalt);
            // The road comes down to the water a step, not into a pit: a
            // ford belongs where the road is on the ground, not on a bank.
            let line = world.roads[*road].pts.iter().min_by(|a, b| a.xz().distance_squared(*at).total_cmp(&b.xz().distance_squared(*at))).unwrap().y;
            let dip = line - world.height(at.x, at.y);
            assert!((0.2..1.5).contains(&dip), "the ford in {} lies {dip} m under the line of {}", burn.name, world.roads[*road].name);
            let g = world.ground(at.x, at.y);
            assert!(g.water.is_some() && g.flow.length() > 0.8, "the ford in {} is dry in spate", burn.name);
            assert!(world.place_at(*at).is_some(), "the ford in {} has no name", burn.name);
            // It gathers as it goes: a burn is half as deep at its head.
            assert!(burn.depth(0.0) < burn.ford_depth(k) && burn.ford_depth(k) <= burn.depth(1.0));
        }
        burn.set_spate(0.0);
        for (at, _) in &burn.fords {
            let g = world.ground(at.x, at.y);
            let deep = g.water.map_or(0.0, |w| w - g.height);
            assert!(deep < BURN_LOW + 0.02, "{} is {deep} m deep at the ford in a dry spell", burn.name);
        }
    }
    // The tarn spills into its burn: the notch is under the lake's surface.
    let tarn = &world.burns[0];
    assert!(tarn.pts[0].y < world.lakes[0].level && world.lakes[0].centre.distance(tarn.source()) < world.lakes[0].radius);
}

#[test]
fn a_burn_comes_up_with_the_rain_and_takes_hours_to_run_off() {
    let weather = Weather::new(42);
    let at = Vec2::new(2750.0, 1050.0);
    let (mut low, mut high, mut jump) = (1.0f32, 0.0f32, 0.0f32);
    let mut last = weather.runoff(0.0, at);
    let mut peak_at = 0.0;
    for k in 1..(8 * 24 * 6) {
        let clock = k as f64 * 600.0;
        let r = weather.runoff(clock, at);
        jump = jump.max((r - last).abs());
        last = r;
        low = low.min(r);
        if r > high {
            (high, peak_at) = (r, clock);
        }
    }
    assert!(low < 0.02, "eight days and the burn never ran low: {low}");
    assert!(high > 0.5, "eight days and never a spate: {high}");
    assert!(jump < 0.25, "the water jumped {jump} in ten minutes");
    // An hour on from its fullest it is still well up; the rain has not
    // necessarily stopped, but the hill is still draining either way.
    assert!(weather.runoff(peak_at + 3600.0, at) > 0.15 * high, "a spate gone in an hour");
    // Under one sky put there by hand, the burn follows it.
    let mut forced = weather;
    forced.forced = Some(DOWNPOUR);
    assert_eq!(forced.runoff(0.0, at), 1.0);
    forced.forced = Some(Sky::FAIR);
    assert_eq!(forced.runoff(0.0, at), 0.0);
    assert!(BURN_LOW + BURN_RISE < 0.4, "a ford's banks stand 40 cm over its bed");
}

#[test]
fn a_cooler_left_standing_in_a_spate_goes_with_it_and_one_in_low_water_stays() {
    let (world, _turn) = island();
    let (_, at, along, down) = ford(&world, "Kelp Burn");
    let parked = |sky: Sky| {
        let mut game = Game::in_world(world.clone(), at, along.x.atan2(-along.y));
        game.force_sky(Some(sky));
        game.place_rover(at, along.x.atan2(-along.y));
        for _ in 0..60 * 6 {
            game.tick(&Default::default(), 1.0 / 60.0);
        }
        ((game.rover.pos.xz() - at).dot(down), game.rover.flooded)
    };
    let (dry, _) = parked(Sky::FAIR);
    assert!(dry.abs() < 0.1, "low water moved a parked cooler {dry} m");
    let (wet, flooded) = parked(DOWNPOUR);
    assert!(wet > 4.0 && !flooded, "six seconds in a spate carried it {wet} m, flooded {flooded}");
}

#[test]
fn a_dry_spell_ford_is_a_splash_for_the_stock_cooler() {
    let (world, _turn) = island();
    for name in ["Kelp Burn", "Fold Water"] {
        for back in [false, true] {
            let (over, carried) = cross_from(&world, name, STOCK, Sky::FAIR, back);
            assert!(over, "{name} in a dry spell: carried {carried} m");
        }
    }
}

#[test]
fn a_spate_carries_a_stock_cooler_off_the_ford_and_a_tall_one_gets_through_the_lesser_water() {
    let (world, _turn) = island();
    // The big one, full: it takes anybody's cooler off the road and down
    // towards the bay, whichever way it was going.
    for (setup, back) in [(STOCK, false), (STOCK, true), (TALL, true)] {
        let (over, carried) = cross_from(&world, "Kelp Burn", setup, DOWNPOUR, back);
        assert!(!over && carried > 3.0, "Kelp Burn in spate let a cooler by, ride {}: over {over}, carried {carried} m", setup.ride);
    }
    // The lesser water on the Fold Road is where the ride height earns its keep.
    let (stock, stock_carried) = cross(&world, "Fold Water", STOCK, DOWNPOUR);
    let (tall, tall_carried) = cross(&world, "Fold Water", TALL, DOWNPOUR);
    println!("Fold Water in spate: stock over {stock} carried {stock_carried:.2} m, tall over {tall} carried {tall_carried:.2} m");
    assert!(tall, "jacked right up, it should get through: carried {tall_carried} m");
    assert!(stock_carried > tall_carried + 0.5, "stock {stock_carried} m, tall {tall_carried} m");
    // Half full, the big one lets a stock cooler through, a little sideways.
    let showers = Sky { cover: 0.9, rain: 0.5, wet: 0.8, ..Sky::FAIR };
    let (over, carried) = cross(&world, "Kelp Burn", STOCK, showers);
    assert!(over, "Kelp Burn half full: carried {carried} m");
}
