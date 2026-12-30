// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The voltage under load, what it does to the rover, and the second pack.

use std::sync::Arc;
use tango_core::cargo::{Item, ItemKind};
use tango_core::game::Game;
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::island;
use tango_core::kit::{End, Fitting, Mount, Spot, Turn};
use tango_core::power::{FOUND_WH, OWN_WH, PACK_WH, WEAK};
use tango_core::rover::{Controls, DriveMode};
use tango_core::world::{Surface, World};

const GO: Controls = Controls { throttle: 1.0, steer: 0.0, handbrake: false, reach: 0.0, wrist: 0.0 };
const IDLE: Controls = Controls { throttle: 0.0, ..GO };

fn run(game: &mut Game, input: Controls, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
    }
}

/// At the foot of a steep grass bank, nose uphill.
fn hill(charge: f32, mode: DriveMode) -> Game {
    let mut game = crate::all_wheels(Game::in_world(Arc::new(World::bench(Surface::Grass, 0.0, -0.25)), Vec2::splat(1000.0), 0.0));
    game.rover.drive.mode = mode;
    game.rover.battery_wh = charge * game.rover.spec.battery_wh;
    game
}

fn climbed(game: &mut Game) -> f32 {
    let start = game.rover.pos.y;
    run(game, GO, 10.0);
    game.rover.pos.y - start
}

fn pack(game: &Game) -> usize {
    island::tagged(&game.items, "kit-pack").unwrap()
}

#[test]
fn an_ordinary_drive_on_a_fair_charge_never_notices_the_voltage() {
    let mut full = hill(1.0, DriveMode::Normal);
    let mut half = hill(0.5, DriveMode::Normal);
    let (a, b) = (climbed(&mut full), climbed(&mut half));
    assert!((a - b).abs() < 0.02 * a, "{a} m up on a full battery, {b} on half");
    assert_eq!(half.rover.rail, 1.0);
}

#[test]
fn boost_on_a_low_battery_sags_and_a_second_pack_holds_it_up() {
    let mut fresh = hill(1.0, DriveMode::Boost);
    let mut low = hill(0.15, DriveMode::Boost);
    let mut helped = hill(0.15, DriveMode::Boost);
    helped.items.push(Item::at(ItemKind::SparePack, helped.rover.pos + Vec3::X * 3.0, helped.rover.rot).tagged("kit-pack"));
    helped.fit(Fitting::Pack);
    helped.rover.battery_wh = 0.15 * helped.rover.spec.battery_wh;
    let [best, worst, better] = [&mut fresh, &mut low, &mut helped].map(climbed);
    assert!(low.rover.volts < WEAK && helped.rover.volts > WEAK, "{} V alone, {} V with the pack", low.rover.volts, helped.rover.volts);
    assert!(low.rover.power_w > low.rover.budget() && helped.rover.power_w < helped.rover.budget());
    // It pulls better for all that it weighs.
    assert!(worst < 0.8 * best && better > worst * 1.1, "{best} m fresh, {worst} low, {better} low with the pack");
    // Easing off is enough to bring it back.
    run(&mut low, IDLE, 1.0);
    assert!(low.rover.volts > WEAK + 1.0 && low.rover.rail > 0.99);
}

#[test]
fn switching_the_lamps_off_clears_the_picture_while_the_wheels_keep_pulling() {
    let mut game = hill(0.1, DriveMode::Boost);
    // Well before dawn, with the blower turning as well.
    game.clock = 0.0;
    game.items.push(Item::at(ItemKind::Blower, game.rover.pos + Vec3::X * 3.0, game.rover.rot).tagged("kit-blower"));
    game.fit(Fitting::Blower);
    game.rover.drive.heat_to(60.0);
    run(&mut game, GO, 4.0);
    assert!(game.rover.lamps(game.light()).0);
    let (lit, turning) = (game.rover.rail, game.rover.speed());
    game.toggle_lights();
    run(&mut game, GO, 2.0);
    assert!(!game.rover.lamps(game.light()).0);
    assert!(lit < 0.95 && game.rover.rail > lit + 0.1, "fed {lit} with the lamps on, {} off", game.rover.rail);
    assert!(turning > 0.5 && game.rover.speed() > 0.5);
}

#[test]
fn boost_by_lamplight_on_a_low_battery_dims_the_lamps_with_nothing_else_running() {
    let fed = |mode| {
        let mut game = hill(0.12, mode);
        game.clock = 0.0;
        run(&mut game, GO, 3.0);
        assert!(game.rover.lamps(game.light()).0);
        let lit = game.rover.rail;
        game.toggle_lights();
        run(&mut game, GO, 1.0);
        (lit, game.rover.rail)
    };
    let (lit, dark) = fed(DriveMode::Boost);
    assert!(lit < 0.85 && dark > 0.97, "fed {lit} with the lamps on, {dark} off");
    // Crawl leaves enough for both.
    assert_eq!(fed(DriveMode::Crawl), (1.0, 1.0));
}

#[test]
fn the_pack_stands_by_the_jetty_and_brings_and_takes_its_own_charge() {
    let mut game = crate::new_game();
    let i = pack(&game);
    let it = &game.items[i];
    assert!(!it.carried && it.pos.xz().distance(island::JETTY_CRADLE) < 2.0);
    assert!((it.pos.y - it.half.y - game.world.height(it.pos.x, it.pos.z)).abs() < 0.05);
    assert!(game.world.obstacles.iter().all(|o| o.to_local(it.pos).abs().cmpgt(o.half + it.half).any()));

    // Hauled to the yard and bolted on, it is wired in with the rover's own.
    run(&mut game, IDLE, 1.5);
    game.rover.battery_wh = 100.0;
    game.items[i].pos = game.rover.pos + Vec3::X * 1.5;
    let before = game.rover.battery_wh;
    game.bench_put(i, Spot::At(Mount::new(0, 0, Turn::Nose))).unwrap();
    run(&mut game, IDLE, 1.5);
    assert!(game.kit.has(Fitting::Pack));
    assert_eq!(game.rover.spec.battery_wh, OWN_WH + PACK_WH);
    // The yard's post puts a little in meanwhile.
    let brought = game.rover.battery_wh - before;
    assert!((FOUND_WH..FOUND_WH + 3.0).contains(&brought), "{brought}");

    // A save neither loses that nor counts it twice.
    let mut later = crate::new_game();
    later.load(&game.save()).unwrap();
    assert_eq!((later.rover.battery_wh, later.rover.volts), (game.rover.battery_wh, game.rover.volts));
    assert!(later.kit.has(Fitting::Pack) && later.kit.pack_wh == 0.0);

    // Off again, each keeps its share, and that is saved as well.
    let both = game.rover.battery_wh;
    game.bench_put(i, Spot::Ground).unwrap();
    assert!((game.rover.battery_wh + game.kit.pack_wh - both).abs() < 0.01);
    assert!((game.kit.pack_wh / PACK_WH - game.rover.charge()).abs() < 0.01);
    later.load(&game.save()).unwrap();
    assert_eq!((later.rover.battery_wh, later.kit.pack_wh), (game.rover.battery_wh, game.kit.pack_wh));
}

#[test]
fn earlier_batteries_keep_their_charge_fraction_in_storage_and_in_parallel() {
    let mut game = crate::new_game();
    run(&mut game, IDLE, 1.5);
    let battery = island::tagged(&game.items, "kit-battery").unwrap();
    let spare = pack(&game);
    game.items[spare].pos = game.rover.pos + Vec3::X * 1.5;
    game.bench_put(spare, Spot::At(Mount::new(0, 0, Turn::Nose))).unwrap();

    let mut old: serde_json::Value = serde_json::from_str(&game.save()).unwrap();
    old.as_object_mut().unwrap().remove("starter_capacity_wh");
    old["rover"]["battery_wh"] = (0.75 * (240.0 + PACK_WH)).into();
    game.load(&old.to_string()).unwrap();
    assert_eq!(game.rover.charge(), 0.75);
    game.bench_put(battery, Spot::Ground).unwrap();
    assert_eq!(game.kit.own_wh, 0.75 * OWN_WH);
    assert_eq!(game.rover.battery_wh, 0.75 * PACK_WH);

    let mut stored: serde_json::Value = serde_json::from_str(&game.save()).unwrap();
    stored.as_object_mut().unwrap().remove("starter_capacity_wh");
    stored["kit"]["own_wh"] = 180.0.into();
    game.load(&stored.to_string()).unwrap();
    assert_eq!(game.kit.own_wh, 0.75 * OWN_WH);
    assert_eq!(game.rover.battery_wh, 0.75 * PACK_WH);
}

#[test]
fn a_flat_rover_wakes_when_the_pack_goes_on() {
    let mut game = hill(0.0, DriveMode::Normal);
    let limp = climbed(&mut game);
    game.items.push(Item::at(ItemKind::SparePack, game.rover.pos + Vec3::X * 3.0, game.rover.rot).tagged("kit-pack"));
    game.fit(Fitting::Pack);
    let woken = climbed(&mut game);
    // It was rolling back, and still has that to stop.
    assert!(limp < 0.5 && woken > 1.0, "{limp} m flat, {woken} m with the pack");
}

#[test]
fn where_the_pack_stands_shifts_the_weight() {
    let mut game = crate::new_game();
    run(&mut game, IDLE, 1.5);
    let bare = game.rover.spec.balance.z;
    game.fit(Fitting::Pack);
    let i = pack(&game);
    let mut nose = |z| {
        game.bench_put(i, Spot::At(Mount::new(0, z, Turn::Right))).unwrap();
        run(&mut game, IDLE, 1.5);
        let load = |k: usize| game.rover.wheels[k].load;
        (load(0) + load(1)) / (0..4).map(load).sum::<f32>()
    };
    let last = (nose(-3), nose(12));
    assert!(last.0 > last.1 + 0.05, "{last:?}");
    assert!(game.rover.spec.balance.z > bare + 0.01 && game.rover.spec.end(End::Tail) > 0.0);
}
