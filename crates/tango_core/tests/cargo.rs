// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Loose cargo: riding, shoved, stacked and lost.

use crate::shared_island as island;
use std::sync::Arc;
use super::save::resume;
use tango_core::cargo::{self, Item, ItemKind};
use tango_core::game::Game;
use tango_core::game::save::snapshot;
use tango_core::glam::{Quat, Vec2, Vec3};
use tango_core::island;
use tango_core::rover::Controls;
use tango_core::world::{Surface, World};

fn bench(surface: Surface, grade_x: f32, grade_z: f32) -> Game {
    Game::in_world(Arc::new(World::bench(surface, grade_x, grade_z)), Vec2::new(1000.0, 1000.0), 0.0)
}

fn idle() -> Controls {
    Controls::default()
}

fn run(game: &mut Game, input: Controls, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
    }
}

/// A parcel with ten kilos in it.
fn fill(game: &mut Game, i: usize) -> usize {
    game.items[i].mass = 10.0;
    i
}

fn set_on_rack(game: &mut Game, kind: ItemKind) -> usize {
    let (half, _) = kind.build();
    let pos = cargo::rack_centre(&game.rover) + game.rover.up() * (half.y + 0.01);
    game.items.push(Item::at(kind, pos, game.rover.rot));
    game.items.len() - 1
}

fn beside(game: &mut Game, kind: ItemKind, right: f32, ahead: f32) -> usize {
    let spot = game.rover.pos + game.rover.rot * Vec3::new(right, 0.0, -ahead);
    game.items.push(Item::on_ground(kind, &game.world, spot.x, spot.z, 0.3));
    game.items.len() - 1
}

/// A plain 18 by 12 by 24 cm box in the road, whatever is loose on the island.
fn parcel(game: &mut Game, right: f32, ahead: f32) -> usize {
    let i = beside(game, ItemKind::StockMotor, right, ahead);
    let it = &mut game.items[i];
    it.pos.y += 0.06 - it.half.y;
    it.half = Vec3::new(0.09, 0.06, 0.12);
    it.mass = 1.6;
    i
}

#[test]
fn a_heavy_parcel_on_the_rack_weighs_on_the_wheels_and_rides_through_a_drive() {
    let mut game = bench(Surface::Asphalt, 0.0, 0.0);
    run(&mut game, idle(), 1.0);
    let empty: f32 = game.rover.wheels.iter().map(|w| w.load).sum();
    let height = game.rover.pos.y;
    let pack = set_on_rack(&mut game, ItemKind::StockMotor);
    fill(&mut game, pack);
    run(&mut game, idle(), 2.0);
    let laden: f32 = game.rover.wheels.iter().map(|w| w.load).sum();
    let weight = game.items[pack].mass * 9.81;
    assert!((laden - empty - weight).abs() < 6.0, "wheels carry {empty} N empty and {laden} N laden");
    assert!(game.rover.pos.y < height - 0.005, "the springs did not sink under the load");
    // Away, round a bend and braked to a stop on the motors.
    run(&mut game, Controls { throttle: 1.0, ..idle() }, 3.0);
    run(&mut game, Controls { throttle: 0.6, steer: 0.4, ..idle() }, 4.0);
    run(&mut game, Controls { throttle: -1.0, ..idle() }, 1.0);
    run(&mut game, idle(), 2.0);
    println!("A: aboard {} up {}", game.aboard(pack), game.rover.up().y);
    assert!(game.aboard(pack), "the heavy parcel left the rack: {:?}", game.items[pack].pos - game.rover.pos);
}

#[test]
fn the_handbrake_stops_a_laden_rover_without_putting_it_on_its_nose() {
    for (surface, grade) in [(Surface::Asphalt, 0.0), (Surface::Gravel, 0.12)] {
        // Heading north with the ground falling away ahead.
        let mut game = bench(surface, 0.0, grade);
        run(&mut game, idle(), 1.0);
        let pack = set_on_rack(&mut game, ItemKind::StockMotor);
    fill(&mut game, pack);
        run(&mut game, Controls { throttle: 1.0, ..idle() }, 3.0);
        let fast = game.rover.speed();
        let mut pitch = 1.0f32;
        for _ in 0..60 * 6 {
            game.tick(&Controls { handbrake: true, ..idle() }, 1.0 / 60.0);
            pitch = pitch.min(game.rover.up().y);
        }
        assert!(fast > 4.0 && game.rover.vel.length() < 0.2, "{surface:?}: from {fast} m/s to {} m/s", game.rover.vel.length());
        assert!(pitch > 0.9 && game.aboard(pack), "{surface:?}: pitched to {pitch}, heavy parcel aboard: {}", game.aboard(pack));
    }
}

#[test]
fn full_lock_at_full_speed_is_survivable_empty_and_with_a_heavy_parcel_up_top() {
    let mut upright = Vec::new();
    for laden in [false, true] {
        let mut game = bench(Surface::Asphalt, 0.0, 0.0);
        run(&mut game, idle(), 1.0);
        let pack = laden.then(|| set_on_rack(&mut game, ItemKind::StockMotor)).map(|i| fill(&mut game, i));
        run(&mut game, Controls { throttle: 1.0, ..idle() }, 3.0);
        run(&mut game, Controls { throttle: 1.0, steer: 1.0, ..idle() }, 1.5);
        let spilled = pack.is_some_and(|i| !game.aboard(i));
        println!("A2: laden {laden} up {} spilled {spilled}", game.rover.up().y);
        upright.push(game.rover.up().y > 0.8 && !spilled);
    }
    assert!(upright[0], "the empty rover went over");
    assert!(upright[1], "it stands wide enough to keep hold of a heavy parcel on the deck");
}

#[test]
fn the_bumper_shoves_a_parcel_along_the_ground() {
    let mut game = bench(Surface::Asphalt, 0.0, 0.0);
    run(&mut game, idle(), 1.0);
    let parcel = parcel(&mut game, 0.0, 1.2);
    let start = game.items[parcel].pos;
    run(&mut game, Controls { throttle: 0.5, ..idle() }, 2.5);
    let moved = start.z - game.items[parcel].pos.z;
    let gap = game.rover.pos.z - game.items[parcel].pos.z;
    println!("C: moved {moved} gap {gap} speed {}", game.rover.speed());
    assert!(moved > 1.0, "the parcel only moved {moved} m");
    assert!(gap > 0.3, "the rover drove through the parcel: {gap}");
}

#[test]
fn at_road_speed_the_bumper_catches_a_parcel_even_across_a_corner() {
    // Not covered yet: a motor or a set of road tyres lying square across the
    // road at this speed still ends up under the rover or over its nose.
    for yaw in [0.3, std::f32::consts::FRAC_PI_2] {
        let mut game = bench(Surface::Asphalt, 0.0, 0.0);
        let i = parcel(&mut game, 0.0, 8.0);
        game.items[i].rot = Quat::from_rotation_y(yaw);
        run(&mut game, idle(), 0.8);
        let start = game.items[i].pos;
        let mut rise = 0.0f32;
        for _ in 0..175 {
            game.tick(&Controls { throttle: 1.0, ..idle() }, 1.0 / 60.0);
            let parcel = &game.items[i];
            rise = rise.max(parcel.pos.y - start.y);
            let gap = game.rover.pos - parcel.pos;
            // The nose is 35 cm out, and at this speed it is up on its springs
            // and gets over the parcel a little before that is moving as fast
            // as it is. It never gets back between the wheels.
            assert!(gap.z > 0.15 || gap.x.abs() > 0.2, "parcel went under bumper at {yaw}: {gap}");
        }
        let ahead = start.z - game.items[i].pos.z;
        assert!(ahead > 0.8 && rise < 0.12, "at {yaw}: {ahead} m forward, {rise} m up");
    }
}

#[test]
fn a_close_pass_clears_the_heavy_parcel_or_brushes_it_aside() {
    // The tyre reaches 34.5 cm across and the parcel is 18 cm wide.
    for right in [0.445, 0.425] {
        let mut game = bench(Surface::Asphalt, 0.0, 0.0);
        let i = parcel(&mut game, right, 4.0);
        fill(&mut game, i);
        game.items[i].rot = Quat::IDENTITY;
        run(&mut game, idle(), 1.0);
        let start = game.items[i].pos;
        let mut rise = 0.0f32;
        for _ in 0..150 {
            game.tick(&Controls { throttle: 1.0, ..idle() }, 1.0 / 60.0);
            rise = rise.max(game.items[i].pos.y - start.y);
        }
        assert!(game.rover.pos.z < start.z - 1.0);
        let moved = game.items[i].pos - start;
        if right > 0.435 {
            assert!(moved.length() < 0.002, "a centimetre to spare: {moved:?}");
        } else {
            assert!(moved.x > 0.005 && moved.x > moved.z.abs(), "grazed: {moved:?}");
            assert!(rise < 0.03, "rose {rise} m");
        }
    }
}

#[test]
fn sunken_cargo_stays_underwater_across_reload_and_high_tide() {
    let mut game = Game::in_world(island(), island::START, island::START_HEADING);
    let hat = game.item_of(ItemKind::HardHat).unwrap();
    // Heavy enough to sink.
    fill(&mut game, hat);
    // Off the end of the jetty.
    let sea = Vec3::new(2644.0, 1.0, 2600.0);
    game.items[hat].pos = sea;
    game.items[hat].wake();
    run(&mut game, idle(), 14.0);
    assert!(!game.items[hat].carried && game.items[hat].pos.y < -0.3);
    // It is still out there when the game is opened again.
    let mut game = resume(&snapshot(&game).unwrap()).unwrap();
    assert!(!game.items[hat].carried && game.items[hat].pos.y < -0.3);
    game.clock = (0..9).map(tango_core::tide::high).find(|&t| t > game.clock).unwrap() - 5.0;
    run(&mut game, idle(), 10.0);
    let at = game.items[hat].pos;
    assert!(!game.items[hat].carried && at.y < -0.3 && at.distance(sea) < 20.0, "it is at {at}");
}

#[test]
fn a_parcel_set_down_across_another_stays_where_it_was_put() {
    // Crossways and well off the middle, but with its weight over the one
    // underneath: a stack a careful driver would trust. It holds whichever
    // of the two the island happens to count first.
    let stack = |top_first: bool| {
        let mut game = bench(Surface::Asphalt, 0.0, 0.0);
        let (half, _) = ItemKind::StockMotor.build();
        let spot = game.rover.pos + game.rover.rot * Vec3::new(1.5, 0.0, 0.0);
        let under = Item::on_ground(ItemKind::StockMotor, &game.world, spot.x, spot.z, 0.0);
        let lift = Vec3::new(0.04, half.y * 2.0 + 0.02, -0.04);
        let top = Item::at(ItemKind::StockMotor, under.pos + lift, under.rot * tango_core::glam::Quat::from_rotation_y(std::f32::consts::FRAC_PI_2));
        game.items.splice(0..0, if top_first { [top, under] } else { [under, top] });
        let (t, u) = if top_first { (0, 1) } else { (1, 0) };
        run(&mut game, idle(), 5.0);
        let off = game.items[t].pos - game.items[u].pos;
        assert!((off.y - half.y * 2.0).abs() < 0.01, "it rests flat on the other: {off:?} (top first: {top_first})");
        assert!(off.x.hypot(off.z) < 0.065, "it has not walked off: {off:?} (top first: {top_first})");
        assert!((game.items[t].rot * Vec3::Y).y > 0.999, "it is not rocking on an edge (top first: {top_first})");
    };
    stack(false);
    stack(true);
}

#[test]
fn a_box_dropped_askew_on_another_lies_still() {
    // Dropped three centimetres, well off the middle and not quite square:
    // it knocks, settles and rests. It does not jitter its way off.
    let height = ItemKind::StockMotor.build().0.y * 2.;
    for off in [-0.035, -0.03, 0.035] {
        let mut game = bench(Surface::Asphalt, 0.0, 0.0);
        run(&mut game, idle(), 1.0);
        let at = cargo::rack_centre(&game.rover) + Vec3::new(0.0, height * 0.5 + 0.001, 0.0);
        let low = game.items.len();
        game.items.push(Item::at(ItemKind::StockMotor, at, Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)));
        run(&mut game, idle(), 1.0);
        let at = game.items[low].pos + Vec3::new(0.0, height + 0.031, off);
        game.items.push(Item::at(ItemKind::StockMotor, at, Quat::from_rotation_y(-1.67)));
        run(&mut game, idle(), 1.0);
        let mut fastest = 0.0f32;
        for _ in 0..60 {
            run(&mut game, idle(), 1.0 / 60.0);
            fastest = fastest.max(game.items[low + 1].vel.y.abs());
        }
        let apart = game.items[low + 1].pos - game.items[low].pos;
        assert!((apart.y - height).abs() < 0.01, "{off}: it lies {apart} from the one under it");
        assert!(fastest < 0.05, "{off}: it still hops at {fastest} m/s");
    }
}

/// A pile of these on the rack, one on another, and where each lies on the rover.
fn pile(game: &mut Game, kind: ItemKind, n: usize, yaw: f32) -> std::ops::Range<usize> {
    let half = kind.build().0;
    let first = game.items.len();
    let floor = if half.z > 0.3 { cargo::on_rack(&game.rover, half) } else { cargo::rack_centre(&game.rover) + game.rover.up() * (half.y + 0.002) };
    for k in 0..n {
        let at = floor + game.rover.up() * ((half.y * 2.0 + 0.002) * k as f32);
        game.items.push(Item::at(kind, at, game.rover.rot * Quat::from_rotation_y(yaw)));
    }
    first..game.items.len()
}

fn on_the_rover(game: &Game, i: usize) -> Vec3 {
    game.rover.rot.inverse() * (game.items[i].pos - game.rover.pos)
}

const PILES: [(ItemKind, usize, f32); 2] = [(ItemKind::StockMotor, 2, 0.0), (ItemKind::Plank, 4, std::f32::consts::FRAC_PI_2)];

#[test]
fn a_pile_stays_as_it_was_stacked_while_the_rover_stands_on_a_hill() {
    let still = Controls { handbrake: true, ..idle() };
    for (kind, n, yaw) in PILES {
        for (side, down) in [(0.0, 0.0), (0.3, 0.0), (0.0, -0.3)] {
            let mut game = bench(Surface::Asphalt, side, down);
            run(&mut game, still, 1.5);
            let pile = pile(&mut game, kind, n, yaw);
            run(&mut game, still, 1.0);
            let was: Vec<_> = pile.clone().map(|i| on_the_rover(&game, i)).collect();
            run(&mut game, still, 15.0);
            for (i, was) in pile.zip(was) {
                let crept = on_the_rover(&game, i).distance(was);
                assert!(crept < 0.01, "{kind:?} {i} crept {crept} m on a slope of {side}, {down}");
            }
        }
    }
}

#[test]
fn hard_driving_has_the_top_of_a_pile_of_boxes_off_and_easy_driving_does_not() {
    let weave = |kind, n, yaw, throttle: f32, lock: f32| {
        let mut game = bench(Surface::Asphalt, 0.0, 0.0);
        run(&mut game, idle(), 1.0);
        let pile = pile(&mut game, kind, n, yaw);
        run(&mut game, idle(), 0.5);
        for k in 0..12 * 60 {
            let steer = lock * (k as f32 / 60.0 * 1.3).sin();
            game.tick(&Controls { throttle, steer, ..idle() }, 1.0 / 60.0);
        }
        pile.map(|i| game.aboard(i)).collect::<Vec<_>>()
    };
    for (kind, n, yaw) in PILES {
        let easy = weave(kind, n, yaw, 0.35, 0.18);
        assert!(easy.iter().all(|&on| on), "{kind:?}: shed on an easy drive: {easy:?}");
        let hard = weave(kind, n, yaw, 0.6, 0.35);
        // Sawn wood bites, and boards lie low.
        let stays = kind == ItemKind::Plank;
        assert!(hard[0] && hard[n - 1] == stays, "{kind:?}: the bottom one rides, and the top one of a pile of boxes goes: {hard:?}");
    }
}
