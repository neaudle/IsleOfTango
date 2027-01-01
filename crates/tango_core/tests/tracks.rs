// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Ground that remembers: what goes over it leaves a mark, the mark changes
//! how it drives, and time takes it away again.

use std::sync::Arc;
use tango_core::cargo::{Item, ItemKind, rack_centre};
use tango_core::game::Game;
use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::island;
use tango_core::marks::{Maker, chunk_of};
use tango_core::rover::Controls;
use tango_core::weather::Sky;
use tango_core::world::{Surface, World};

const HERE: Vec2 = Vec2::new(1000.0, 1000.0);

fn bench(surface: Surface, grade: f32) -> Game {
    let mut game = Game::in_world(Arc::new(World::bench(surface, 0.0, -grade)), HERE, 0.0);
    drive(&mut game, 0.0, 1.0);
    game
}

fn drive(game: &mut Game, throttle: f32, seconds: f32) {
    let input = Controls { throttle, ..Default::default() };
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
    }
}

/// Metres made up the hill in a few seconds from a standing start.
fn climb(game: &mut Game, seconds: f32) -> f32 {
    game.place_rover(HERE, 0.0);
    drive(game, 0.0, 0.5);
    drive(game, 1.0, seconds);
    HERE.y - game.rover.pos.z
}

fn soaked() -> Sky {
    Sky { wet: 1.0, ..Sky::FAIR }
}

#[test]
fn wheels_leave_two_lines_and_nothing_on_a_hard_road() {
    let mut snow = bench(Surface::Snow, 0.0);
    drive(&mut snow, 0.6, 3.0);
    let marks = &snow.world.marks;
    let behind = snow.rover.pos.z + 1.0;
    assert!(marks.at(999.75, behind) > 0.3 && marks.at(1000.25, behind) > 0.3);
    assert_eq!(marks.at(1000.0, behind), 0.0, "the belly touches nothing");
    let ground = snow.world.ground(1000.25, behind);
    assert!(ground.height < snow.world.ground(1000.0, behind).height - 0.02, "the track lies lower");

    let mut road = bench(Surface::Asphalt, 0.0);
    drive(&mut road, 1.0, 3.0);
    let under = road.rover.pos.z + 1.0;
    assert!(road.world.marks.at(999.75, under) == 0.0 && road.world.marks.at(1000.25, under) == 0.0);
}

fn shod(surface: Surface, bush: bool) -> Game {
    let mut game = bench(surface, 0.0);
    if bush {
        game.outfit(&[ItemKind::BushWheel]);
        drive(&mut game, 0.0, 1.0);
    }
    game
}

#[test]
fn a_heavy_parcel_cuts_the_glide_short_in_sand_and_bush_tyres_give_some_back() {
    let coast = |surface, laden, bush| {
        let mut game = shod(surface, bush);
        if laden {
            let kind = ItemKind::StockMotor;
            let pos = rack_centre(&game.rover) + game.rover.up() * (kind.build().0.y + 0.01);
            let mut parcel = Item::at(kind, pos, game.rover.rot);
            parcel.mass = 10.0;
            game.items.push(parcel);
            drive(&mut game, 0.0, 1.0);
        }
        let go = Controls { throttle: 0.5, ..Default::default() };
        for _ in 0..600 {
            if game.rover.speed() >= 3.0 {
                break;
            }
            game.tick(&go, 1.0 / 60.0);
        }
        let speed = game.rover.speed();
        assert!(speed >= 3.0);
        drive(&mut game, 0.0, 0.8);
        if laden {
            assert!(game.on_rover(game.items.len() - 1));
        }
        speed - game.rover.speed()
    };
    let empty = coast(Surface::Sand, false, false);
    let laden = coast(Surface::Sand, true, false);
    let wide = coast(Surface::Sand, true, true);
    assert!(laden > empty + 0.07 && laden > wide + 0.07, "speed lost: {empty}, {laden}, {wide}");
    let road = coast(Surface::Asphalt, true, false);
    assert!((road - coast(Surface::Asphalt, true, true)).abs() < 0.03);
}

#[test]
fn wider_tyres_leave_a_shallower_track_at_a_crawl() {
    let track = |bush| {
        let mut game = shod(Surface::Mud, bush);
        drive(&mut game, 0.16, 4.0);
        let x = HERE.x + game.rover.spec.wheels[0].attach.x;
        let z = HERE.y - 1.0;
        assert!(game.rover.pos.z < z - 0.5);
        game.world.ground(x, z).height
    };
    let stock = track(false);
    let wide = track(true);

    assert!(wide > stock + 0.004 && wide < 50.0);
}

#[test]
fn a_packed_track_is_the_easy_way_up_a_snowy_hill() {
    let mut game = bench(Surface::Snow, 0.1);
    let fresh = climb(&mut game, 5.0);
    for _ in 0..4 {
        climb(&mut game, 5.0);
    }
    let packed = climb(&mut game, 5.0);
    assert!(packed > fresh * 1.15, "fresh {fresh}, packed {packed}");
}

#[test]
fn a_worn_line_over_turf_is_quick_when_dry_and_grease_in_the_rain() {
    let rolls = |worn: bool, wet: bool| {
        let mut game = bench(Surface::Grass, 0.0);
        if worn {
            game.world.marks.stroke(Vec2::new(999.75, 1002.0), Vec2::new(999.75, 960.0), 0.12, 0.7, 1.0);
            game.world.marks.stroke(Vec2::new(1000.25, 1002.0), Vec2::new(1000.25, 960.0), 0.12, 0.7, 1.0);
        }
        if wet {
            game.force_sky(Some(soaked()));
        }
        climb(&mut game, 4.0)
    };
    assert!(rolls(true, false) > rolls(false, false) * 1.02);
    assert!(rolls(true, true) < rolls(false, true) * 0.97);
}

#[test]
fn spinning_in_a_bog_digs_a_hole_but_not_a_grave() {
    let mut game = bench(Surface::Mud, 0.35);
    drive(&mut game, 1.0, 8.0);
    let (_, worst) = game.world.marks.near(game.rover.pos.xz(), 0.5).unwrap();
    assert!(worst > 0.7, "dug {worst}");
    // It can still back down out of it.
    let stuck = game.rover.pos.z;
    drive(&mut game, -1.0, 5.0);
    assert!(game.rover.pos.z > stuck + 2.0);
}

#[test]
fn a_single_pass_is_gone_in_days_and_a_worn_path_stays_for_weeks() {
    let world = World::bench(Surface::Grass, 0.0, 0.0);
    let marks = &world.marks;
    let (once, often) = (Vec2::new(1000.0, 1000.0), Vec2::new(1003.0, 1000.0));
    marks.dab(once, Vec2::Y, Vec2::splat(0.2), 0.15, 1.0);
    marks.dab(often, Vec2::Y, Vec2::splat(0.2), 0.7, 1.0);
    let days = |from: i32, to: i32| (from * 48..to * 48).for_each(|half_hour| marks.tend(&world, half_hour as f64 * 1800.0, |_| 0.0));
    days(0, 2);
    assert_eq!(marks.at(once.x, once.y), 0.0);
    assert!(marks.at(often.x, often.y) > 0.5);
    days(2, 30);
    assert_eq!(marks.at(often.x, often.y), 0.0, "even that grows over");
}

#[test]
fn an_ordinary_day_on_the_island_writes_itself_on_the_ground() {
    let mut game = Game::in_world(crate::shared_island(), island::START, island::START_HEADING);
    // Two island hours: people about.
    for _ in 0..240 * 30 {
        game.tick(&Controls::default(), 1.0 / 30.0);
    }
    let marks = &game.world.marks;
    let marked = |at: Vec2, by: fn(Maker) -> bool| {
        let (x, z) = chunk_of(at);
        marks.passes(x, z).iter().any(|p| by(p.who))
    };
    let walked = game.people.iter().filter(|p| marked(p.at(), |m| matches!(m, Maker::Person(_)))).count();
    assert!(walked > 3, "footprints under {walked} of them");
}

#[test]
fn backing_up_packs_snow_under_the_last_axle_before_the_middle_one_gets_there() {
    let mut game = bench(Surface::Snow, 0.0);
    game.outfit(&[ItemKind::LadderFrame]);
    drive(&mut game, 0.0, 1.0);
    drive(&mut game, -0.4, 2.0);
    assert!(game.rover.pos.z > HERE.y + 0.5);
    for i in [4, 5] {
        let p = game.rover.foot(i).lerp(game.rover.foot(i - 2), 0.5);
        assert!(game.world.marks.at(p.x, p.z) > 0.05, "no track behind wheel {i}");
    }
}

#[test]
fn a_load_settles_into_snow_and_wide_tyres_carry_it_higher() {
    let depth = |surface, bush| {
        let mut game = shod(surface, bush);
        let rear = |g: &Game| {
            let p = g.rover.foot(2);
            g.world.ground(p.x, p.z).height - p.y
        };
        let empty = rear(&game);
        let bag = ItemKind::Sandbag;
        for layer in [1.02, 3.04] {
            let at = rack_centre(&game.rover) + game.rover.up() * (layer * bag.facts().half.y);
            game.items.push(Item::at(bag, at, game.rover.rot));
        }
        drive(&mut game, 0.0, 2.0);
        assert!(game.on_rover(game.items.len() - 1));
        (empty, rear(&game))
    };
    let (empty, laden) = depth(Surface::Snow, false);
    let (wide, _) = depth(Surface::Snow, true);
    assert!(wide + 0.006 < empty && empty + 0.005 < laden, "{wide} {empty} {laden}");
    let (empty, laden) = depth(Surface::Asphalt, false);
    assert!(empty.abs() < 0.001 && laden.abs() < 0.001);
}

#[test]
fn paired_rears_carry_the_load_higher_and_leave_a_wider_trail() {
    use tango_core::rover::parts::Slot;
    let haul = |twins| {
        let mut game = bench(Surface::Snow, 0.0);
        if twins {
            for hub in [2, 3] {
                let i = game.items.len();
                game.items.push(Item::at(ItemKind::RoadWheel, game.rover.pos, game.rover.rot));
                assert!(game.slots_for(i).any(|slot| slot == Slot::Twin(hub)));
                game.fit_at(i, Slot::Twin(hub));
            }
        }
        let kind = ItemKind::StockMotor;
        let pos = rack_centre(&game.rover) + game.rover.up() * (kind.build().0.y + 0.01);
        let mut parcel = Item::at(kind, pos, game.rover.rot);
        parcel.mass = 10.0;
        game.items.push(parcel);
        drive(&mut game, 0.0, 1.0);
        let height = game.rover.foot(2).y;
        drive(&mut game, 0.45, 3.0);
        let trail = game.world.marks.at(HERE.x + 0.42, HERE.y - 1.);
        (height, trail, HERE.y - game.rover.pos.z)
    };
    let single = haul(false);
    let pair = haul(true);
    println!("single {single:?} double {pair:?}");
    assert!(pair.0 > single.0 + 0.01);
    assert!(pair.1 > single.1 + 0.05);
}
