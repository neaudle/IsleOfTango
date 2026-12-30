// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Cutting the rover's frame to another size in the workshop, and what the
//! same physics makes of one that is.

use std::sync::Arc;
use tango_core::cargo::{Item, ItemKind, rack_centre};
use tango_core::frame::{Cut, Frame};
use tango_core::game::Game;
use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::kit::{CRANE_HOME, End, Fitting};
use tango_core::rover::{Controls, RoverSpec};
use tango_core::setup::Setup;
use tango_core::world::{Surface, World};

const GO: Controls = Controls { throttle: 1.0, steer: 0.0, handbrake: false, reach: 0.0, wrist: 0.0 };
const LIMO: Frame = Frame { long: 5, wide: 0 };
const BARGE: Frame = Frame { long: 5, wide: 5 };
const STUB: Frame = Frame { long: -1, wide: -1 };

fn run(game: &mut Game, input: Controls, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
    }
}

/// Parked in the depot workshop (0) or the works (1), facing the door.
fn shop(which: usize) -> Game {
    let mut game = crate::new_game();
    let hall = game.world.plots.halls[which];
    game.place_rover(hall.centre, tango_core::people::heading_to(hall.door() - hall.centre));
    run(&mut game, Controls::default(), 1.5);
    assert!(game.at_welder());
    game
}

/// On open ground with the frame already this size.
fn field(frame: Frame) -> Game {
    let mut game = crate::all_wheels(Game::in_world(Arc::new(World::bench(Surface::Asphalt, 0.0, 0.0)), Vec2::splat(1000.0), 0.0));
    game.setup.frame = frame;
    game.rover.spec = game.setup.spec();
    game.place_rover(Vec2::splat(1000.0), 0.0);
    run(&mut game, Controls::default(), 1.5);
    game
}

#[test]
fn a_workshop_cuts_the_frame_for_what_the_work_comes_to() {
    let mut game = shop(0);
    let to = Frame { long: 3, wide: 1 };
    let price = game.weld_price(to);
    // More steel is more work, and cutting it out again is less.
    assert!(Frame::STOCK.work(LIMO) > Frame::STOCK.work(Frame { long: 1, wide: 0 }));
    assert!(LIMO.work(Frame::STOCK) < Frame::STOCK.work(LIMO));
    game.stores.credit = price - 1;
    assert!(game.weld(to).unwrap_err().contains("STORES BOOK"));
    assert_eq!((game.setup.frame, game.rover.spec.frame), (Frame::STOCK, Frame::STOCK));

    game.stores.credit = price + 1;
    let stood = game.rover.pos;
    game.weld(to).unwrap();
    assert_eq!(game.stores.credit, 1);
    // The crane is still up in the nose, not left behind in the middle.
    let nose = |m: tango_core::kit::Mount, s: &RoverSpec| m.at(s).z - s.end(End::Nose);
    let foot = game.kit.layout.crane.unwrap();
    assert!((nose(foot, &game.rover.spec) - nose(CRANE_HOME, &RoverSpec::cooler())).abs() < 1e-4);
    run(&mut game, Controls::default(), 2.0);
    assert!(game.rover.pos.distance(stood) < 0.05 && game.parked() && game.rover.up().y > 0.995);

    let mut later = crate::new_game();
    later.load(&game.save()).unwrap();
    assert_eq!((later.setup.frame, later.rover.spec.body_half, later.kit.layout), (to, game.rover.spec.body_half, game.kit.layout));
    assert!((later.rover.spec.mass - game.rover.spec.mass).abs() < 1e-3);

    // It still goes out of the door.
    let hall = game.world.plots.halls[0];
    run(&mut game, GO, 4.0);
    assert!(hall.local(game.rover.pos.xz()).y > hall.half.y, "stuck at {}", hall.local(game.rover.pos.xz()));
}

#[test]
fn a_charging_post_has_no_welder_and_a_load_has_to_come_off_first() {
    let mut yard = crate::new_game();
    run(&mut yard, Controls::default(), 1.5);
    yard.stores.credit = 99;
    assert!(yard.at_post() && yard.weld(LIMO).unwrap_err().contains("NO WELDER"));

    let mut game = shop(0);
    game.stores.credit = 99;
    let mut box_ = Item::on_ground(ItemKind::Parcel, &game.world, 1000.0, 1000.0, 0.0);
    box_.pos = rack_centre(&game.rover) + tango_core::glam::Vec3::Y * (box_.half.y + 0.005);
    game.items.push(box_);
    run(&mut game, Controls::default(), 1.0);
    assert!(game.weld(LIMO).unwrap_err().contains("LOAD"));
    assert_eq!(game.stores.credit, 99);
}

#[test]
fn it_is_not_welded_up_through_a_wall_and_nothing_is_lost_trying() {
    let mut game = shop(1);
    game.stores.credit = 99;
    let hall = game.world.plots.halls[1];
    // Nose up to the back wall.
    let at = hall.out(Vec2::new(0.0, -hall.half.y + 0.3 + 0.48));
    game.place_rover(at, tango_core::people::heading_to(hall.centre - hall.door()));
    run(&mut game, Controls::default(), 1.0);
    let (mass, layout) = (game.rover.spec.mass, game.kit.layout);
    assert!(game.weld(BARGE).unwrap_err().contains("ROOM"));
    assert_eq!((game.stores.credit, game.setup.frame, game.kit.layout), (99, Frame::STOCK, layout));
    assert!((game.rover.spec.mass - mass).abs() < 1e-4);
}

#[test]
fn everything_that_bolts_on_goes_on_the_biggest_and_comes_down_to_the_smallest() {
    let mut game = shop(0);
    game.own_all();
    game.weld(BARGE).unwrap();
    for f in [Fitting::Axle, Fitting::Winch, Fitting::Blower, Fitting::Rear, Fitting::Locks, Fitting::Motors] {
        game.fit(f);
    }
    run(&mut game, Controls::default(), 1.0);
    let s = &game.rover.spec;
    assert!(s.wheels.len() == 6 && s.wheels[4].attach.z > s.body_half.z && s.wheels[4].attach.z < s.end(End::Tail));
    let floor = |s: &RoverSpec| (s.floor().1 - s.floor().0) * s.body_half.x * 2.0;
    assert!(floor(s) > 2.0 * floor(&RoverSpec::cooler()), "a great deal more lid");
    game.weld(STUB).unwrap();
    let s = game.rover.spec.clone();
    for f in [Fitting::Crane, Fitting::Blower] {
        assert_eq!(f.clash(s.layout.mount(f).unwrap(), &s), None, "{f:?}");
    }
    run(&mut game, Controls::default(), 1.0);
    assert!(game.rover.up().y > 0.99 && game.rover.wheels.iter().all(|w| w.grounded));
}

#[test]
fn every_size_stands_level_and_the_physics_makes_the_difference() {
    let circle = |frame: Frame| {
        let mut game = field(frame);
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        for _ in 0..24 * 60 {
            game.tick(&Controls { throttle: 0.35, steer: 1.0, ..GO }, 1.0 / 60.0);
            lo = lo.min(game.rover.pos.x);
            hi = hi.max(game.rover.pos.x);
        }
        assert!(hi - lo > 1.0, "{frame:?} never got going");
        hi - lo
    };
    for frame in [STUB, Frame::STOCK, LIMO, BARGE, Frame { long: -1, wide: 5 }, Frame { long: 5, wide: -1 }] {
        let game = field(frame);
        let r = &game.rover;
        assert!(r.up().y > 0.998 && r.vel.length() < 0.02, "{frame:?} does not stand still");
        let inertia = r.spec.inertia();
        assert!(inertia.min_element() > 0.1 && inertia.is_finite(), "{frame:?} {inertia}");
        println!("{frame:?}: {:.1} kg, inertia {inertia:.2}, balance {:.3}, circle {:.2} m", r.spec.mass, r.spec.balance, circle(frame));
    }
    assert!(circle(LIMO) > circle(Frame::STOCK) * 1.3);
    assert!(circle(STUB) < circle(Frame::STOCK));
}

#[test]
fn a_wide_one_jacked_right_up_keeps_its_wheels_down_where_a_stock_one_goes_over() {
    let swerve = |frame: Frame| {
        let mut game = field(Frame::STOCK);
        game.setup = Setup { ride: 2, frame, ..Setup::default() };
        game.rover.spec = game.setup.spec();
        game.place_rover(Vec2::splat(1000.0), 0.0);
        run(&mut game, Controls::default(), 1.0);
        run(&mut game, GO, 4.0);
        (0..120).any(|_| {
            game.tick(&Controls { steer: 1.0, ..GO }, 1.0 / 60.0);
            game.rover.tipped()
        })
    };
    assert!(swerve(Frame::STOCK) && swerve(Frame { long: 0, wide: -1 }));
    assert!(!swerve(Frame { long: 0, wide: 4 }));
}

/// To Windy Saddle by the made road, at the wheel of one this size.
fn takes_the_mountain_road(frame: Frame) {
    use tango_core::{game::Driver, island};
    let mut game = Game::in_world(crate::shared_island(), island::START, island::START_HEADING);
    // Somebody has been up and cleared the stones (`scree`), which the
    // stand-in at the wheel would not steer round: this is about the climb
    // and the corners.
    for (k, it) in game.items.iter_mut().filter(|it| matches!(it.kind, ItemKind::Stone | ItemKind::Rock)).enumerate() {
        let to = Vec2::new(2300.0 + k as f32 * 2.0, 2500.0);
        *it = Item::on_ground(it.kind, &game.world, to.x, to.y, 0.0).tagged(it.tag);
    }
    game.setup.frame = frame;
    game.rover.spec = game.setup.spec();
    game.place_rover(island::START, island::START_HEADING);
    let saddle = game.world.place_named("Windy Saddle").unwrap();
    let mut driver = Driver::to(&game.world, &game.rover, game.world.places[saddle].pos, 4.0);
    let full = game.rover.battery_wh;
    let mut seconds = 0.0;
    while !driver.arrived() && seconds < 600.0 {
        let input = driver.controls(&game.rover);
        game.tick(&input, 1.0 / 60.0);
        seconds += 1.0 / 60.0;
    }
    println!("{frame:?}: {seconds:.0} s, {:.1} Wh", full - game.rover.battery_wh);
    assert_eq!(game.rover.spec.frame, frame);
    assert!(driver.arrived() && !game.rover.tipped(), "{frame:?} stopped at {:?} after {seconds:.0} s", game.rover.pos);
}

#[test]
fn the_longest_still_takes_the_mountain_road() {
    takes_the_mountain_road(LIMO);
}

#[test]
fn the_largest_still_takes_the_mountain_road() {
    takes_the_mountain_road(BARGE);
}

#[test]
fn a_cut_stops_at_what_can_be_welded() {
    assert_eq!(Frame::STOCK.by(Cut::Length, 100), Frame { long: Cut::MOST, wide: 0 });
    assert_eq!(Frame { long: -90, wide: 90 }.sound(), Frame { long: Cut::LEAST, wide: Cut::MOST });
    assert_eq!(Frame { long: 2, wide: -1 }.line().unwrap(), "a frame stretched 16 cm and narrowed 4 cm");
}
