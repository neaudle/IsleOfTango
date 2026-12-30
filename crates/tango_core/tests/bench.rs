// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Taking the rover apart and putting it together at a charging post.

use glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::cargo;
use tango_core::game::Game;
use tango_core::island;
use tango_core::kit::{CRANE_HOME, End, Fitting, Mount, Spot, Turn};
use tango_core::rover::Controls;

fn run(game: &mut Game, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&Controls::default(), 1.0 / 60.0);
    }
}

/// Settled in the depot yard, which has a post.
fn yard() -> Game {
    let mut game = Game::new(42);
    run(&mut game, 1.5);
    assert!(game.at_post());
    game
}

fn tagged(game: &Game, tag: &str) -> usize {
    island::tagged(&game.items, tag).unwrap()
}

fn end(game: &Game, fitting: Fitting, end: End) -> Spot {
    Spot::At(fitting.at_end(end, &game.rover.spec))
}

/// How much of the weight on the wheels the front pair carry.
fn on_the_nose(game: &Game) -> f32 {
    let load = |i: usize| game.rover.wheels[i].load;
    (load(0) + load(1)) / (0..4).map(load).sum::<f32>()
}

#[test]
fn a_new_driver_builds_the_cooler_without_touching_the_crane() {
    let mut game = opening();
    assert!(game.kit.fitted.is_empty() && game.kit.layout.crane.is_none());
    for i in game.bench_parts() {
        // With nothing in the stores book, the parts for sale stay where they are.
        if game.spot_of(i) == Spot::Ground && !game.items[i].tag.starts_with("pennant-") && game.owing(i).is_none() {
            let fitting = Fitting::of(game.items[i].kind).unwrap();
            let spot = match fitting {
                Fitting::Crane => Spot::At(CRANE_HOME),
                _ => fitting.spots()[1],
            };
            game.bench_put(i, spot).unwrap();
            run(&mut game, 0.2);
        }
    }
    game.bench_put(tagged(&game, "pennant-blue"), Spot::On).unwrap();
    run(&mut game, 1.0);
    assert!(game.kit.complete() && game.kit.pennant() == Some("blue"));
    assert!(game.rover.spec.rails && game.rover.spec.headlamps);
    // It weighs and carries itself as one off the shelf does.
    let stock = tango_core::rover::RoverSpec::cooler();
    assert!((game.rover.spec.mass - stock.mass).abs() < 0.01 && game.rover.spec.balance.distance(stock.balance) < 0.001);
}

/// As a new game begins: a bare frame in the workshop.
fn opening() -> Game {
    let mut game = Game::new(42);
    game.begin_in_workshop();
    run(&mut game, 1.0);
    game
}

/// The four it cannot be driven without, with the drive on one axle.
fn make_it_run(game: &mut Game, drive: Spot) {
    for (tag, spot) in [("kit-battery", Spot::On), ("kit-back", Spot::On), ("kit-drive", drive), ("kit-front", Spot::On)] {
        let i = tagged(game, tag);
        game.bench_put(i, spot).unwrap();
        run(game, 0.3);
    }
}

#[test]
fn a_bare_frame_stays_on_its_blocks_until_it_has_all_it_runs_on() {
    let mut game = opening();
    let hall = game.world.plots.halls[0];
    assert!(game.at_post() && hall.covers(game.rover.pos.xz()));
    let from = game.rover.pos;
    let go = Controls { throttle: 1.0, steer: 0.6, ..Default::default() };
    // In any order, and it goes nowhere until the last is on.
    for tag in ["kit-battery", "kit-back", "kit-drive", "kit-front"] {
        let fitting = Fitting::of(game.items[tagged(&game, tag)].kind).unwrap();
        assert!(game.kit.wanting().contains(&fitting), "{tag} is asked for");
        for _ in 0..60 {
            game.tick(&go, 1.0 / 60.0);
        }
        assert!(game.rover.pos.distance(from) < 0.05, "it left its blocks without {tag}");
        assert!(!game.rover.tipped() && game.at_post());
        let i = tagged(&game, tag);
        assert!(hall.covers(game.items[i].pos.xz()), "{tag} is to hand");
        game.bench_put(i, if tag == "kit-drive" { Spot::Front } else { Spot::On }).unwrap();
        run(&mut game, 0.5);
    }
    assert!(game.kit.wanting().is_empty());
}

#[test]
fn a_new_rover_drives_out_of_the_workshop_on_either_axle() {
    for (drive, driven) in [(Spot::Front, [true, false]), (Spot::Back, [false, true])] {
        let mut game = opening();
        make_it_run(&mut game, drive);
        let wheels = &game.rover.spec.wheels;
        assert_eq!([wheels[0].driven, wheels[2].driven], driven);
        assert!(!game.rover.spec.all_driven() && game.rover.charge() > 0.5);
        let hall = game.world.plots.halls[0];
        for _ in 0..60 * 8 {
            game.tick(&Controls { throttle: 0.5, ..Default::default() }, 1.0 / 60.0);
            if !hall.covers(game.rover.pos.xz()) {
                break;
            }
        }
        assert!(!hall.covers(game.rover.pos.xz()), "{drive:?}: it got to {:?}", game.rover.pos.xz() - hall.centre);
        assert!(!game.rover.tipped());
    }
}

#[test]
fn the_drive_turns_round_and_a_second_one_still_gives_all_four() {
    let mut game = opening();
    make_it_run(&mut game, Spot::Front);
    let drive = tagged(&game, "kit-drive");
    let driven = |game: &Game| [0, 2].map(|i| game.rover.spec.wheels[i].driven);
    assert_eq!((driven(&game), game.spot_of(drive)), ([true, false], Spot::Front));
    let nose = game.rover.spec.balance.z;
    game.bench_put(drive, Spot::Back).unwrap();
    assert_eq!((driven(&game), game.spot_of(drive)), ([false, true], Spot::Back));
    assert!(game.rover.spec.balance.z > nose, "its weight goes with it");
    // It is remembered.
    let text = game.save();
    let mut later = Game::new(42);
    later.load(&text).unwrap();
    assert_eq!((driven(&later), later.spot_of(drive)), ([false, true], Spot::Back));
    // The one the depot sells takes the other axle.
    game.stores.credit = 10_000;
    let second = tagged(&game, "kit-rear");
    game.bench_put(second, Spot::On).unwrap();
    assert_eq!(driven(&game), [true, true]);
    assert!(game.rover.spec.all_driven());
    // Without the motor neither is any use.
    game.bench_put(drive, Spot::Ground).unwrap();
    assert_eq!(driven(&game), [false, false]);
}

#[test]
fn a_rover_half_built_is_half_built_after_a_save() {
    let mut game = opening();
    for tag in ["kit-back", "kit-battery"] {
        let i = tagged(&game, tag);
        game.bench_put(i, Spot::On).unwrap();
    }
    run(&mut game, 0.5);
    let text = game.save();
    let mut later = Game::new(42);
    later.load(&text).unwrap();
    run(&mut later, 0.5);
    assert_eq!(later.kit.fitted, game.kit.fitted);
    assert_eq!(later.kit.wanting(), game.kit.wanting());
    assert!(later.kit.layout.crane.is_none() && !later.rover.spec.rolls());
    assert!((later.rover.battery_wh - game.rover.battery_wh).abs() < 0.5);
    assert!(later.rover.pos.distance(game.rover.pos) < 0.05);
    let front = tagged(&later, "kit-front");
    assert!(!later.items[front].carried && later.items[front].pos.distance(game.items[front].pos) < 0.05);
}

#[test]
fn the_battery_keeps_its_charge_on_the_floor() {
    let mut game = yard();
    game.rover.battery_wh = game.rover.spec.battery_wh * 0.4;
    // The post charges what is on it, so measure from just before.
    let battery = tagged(&game, "kit-battery");
    let had = game.rover.battery_wh;
    game.bench_put(battery, Spot::Ground).unwrap();
    assert!(game.rover.battery_wh == 0.0 && game.rover.charge() == 0.0);
    run(&mut game, 5.0);
    let text = game.save();
    let mut later = Game::new(42);
    later.load(&text).unwrap();
    later.bench_put(battery, Spot::On).unwrap();
    assert!((later.rover.battery_wh - had).abs() < 0.5, "{} of {had}", later.rover.battery_wh);
}

#[test]
fn the_crane_changes_ends_and_works_from_there() {
    let mut game = yard();
    let crane = tagged(&game, "kit-crane");
    let before = on_the_nose(&game);
    let rack = cargo::rack_centre(&game.rover);
    game.bench_put(crane, end(&game, Fitting::Crane, End::Tail)).unwrap();
    run(&mut game, 2.0);
    assert_eq!(game.arm.foot, Some(Mount::new(0, 13, Turn::Tail)));
    assert!(on_the_nose(&game) < before - 0.05, "its weight went with it: {before} -> {}", on_the_nose(&game));
    // The rack has moved up to where the crane was.
    assert!((cargo::rack_centre(&game.rover) - rack).dot(game.rover.forward()) > 0.1);
    // It picks up something behind the tail and sets it on the lid.
    let tote = tagged(&game, "jetty-tote");
    let at = game.rover.pos + game.rover.rot * Vec3::new(0.0, 0.0, 0.8);
    game.items[tote].pos = Vec3::new(at.x, game.world.height(at.x, at.z) + game.items[tote].half.y, at.z);
    game.items[tote].rot = game.rover.rot;
    game.items[tote].wake();
    run(&mut game, 0.5);
    let work = |game: &mut Game, target: Vec3| {
        for _ in 0..60 * 20 {
            let boom = game.arm.steer_to(&game.rover, target).expect("within reach of the tail");
            game.tick(&Controls { reach: boom, ..Default::default() }, 1.0 / 60.0);
            if game.arm.at(&game.rover, target, 0.02) {
                return;
            }
        }
        panic!("the claw never got to {target}");
    };
    let target = game.items[tote].pos;
    work(&mut game, target);
    assert_eq!(game.claw_close(), Some(tote));
    let over = cargo::rack_centre(&game.rover) + game.rover.up() * (game.items[tote].half.y + 0.06);
    work(&mut game, over);
    game.claw_open();
    run(&mut game, 2.0);
    assert!(game.aboard(tote));
}

#[test]
fn a_rover_with_its_crane_off_is_lighter_and_cannot_lift() {
    let mut game = yard();
    let weight = |game: &Game| (0..4).map(|i| game.rover.wheels[i].load).sum::<f32>();
    let before = weight(&game);
    let long = |game: &Game| game.rover.spec.rack().1 - game.rover.spec.rack().0;
    let lid = long(&game);
    let crane = tagged(&game, "kit-crane");
    game.bench_put(crane, Spot::Ground).unwrap();
    run(&mut game, 2.0);
    assert!((before - weight(&game) - 3.0 * 9.81).abs() < 4.0, "{before} -> {}", weight(&game));
    assert!(long(&game) > lid + 0.1, "the rack has the whole lid");
    assert_eq!(game.arm.solve(&game.rover, game.rover.pos + game.rover.forward() * 0.6), None);
    assert_eq!(game.claw_close(), None);
    // It lies on the ground beside the rover, clear of it.
    let it = &game.items[crane];
    let away = it.pos.xz().distance(game.rover.pos.xz());
    assert!(!it.carried && (0.4..1.8).contains(&away) && !game.aboard(crane));
    assert!(it.pos.y - game.world.height(it.pos.x, it.pos.z) < 0.1);
    game.bench_put(crane, end(&game, Fitting::Crane, End::Nose)).unwrap();
    assert!(game.arm.solve(&game.rover, game.rover.pos + game.rover.forward() * 0.7).is_some());
}

#[test]
fn a_winch_on_the_tail_throws_backwards() {
    let mut game = yard();
    game.fit(Fitting::Winch);
    let winch = tagged(&game, "kit-winch");
    game.bench_put(winch, end(&game, Fitting::Winch, End::Tail)).unwrap();
    let mount = Fitting::Winch.mount(&game.rover.spec).unwrap();
    let at = game.rover.pos + game.rover.rot * mount;
    assert_eq!(game.items[winch].pos, at);
    assert_eq!(cargo::rover_solids(&game.rover)[7].centre, at);
    assert!(game.rover.spec.balance.x > 0.0);
    // Crane one end, winch the other: the rack is squeezed between them.
    let (front, back) = game.rover.spec.rack();
    assert!(back - front < 0.4);
    let ahead = game.rover.forward().xz();
    assert!(game.cast_winch(Some(ahead)));
    assert_eq!(game.bench_put(winch, end(&game, Fitting::Winch, End::Nose)).unwrap_err().split("  ").next(), Some("THE HOOK IS OUT"));
    run(&mut game, 1.5);
    let hook = game.winch.hook_at().unwrap() - game.rover.pos;
    assert!(hook.xz().dot(ahead) < -2.0, "the hook lies behind: {hook}");
}

#[test]
fn a_load_on_the_lid_or_no_post_stops_the_work() {
    let mut game = yard();
    let rack = tagged(&game, "kit-rack");
    let tote = tagged(&game, "jetty-tote");
    game.items[tote].pos = cargo::rack_centre(&game.rover) + game.rover.up() * 0.09;
    game.items[tote].rot = game.rover.rot;
    game.items[tote].wake();
    run(&mut game, 1.0);
    assert!(game.bench_put(rack, Spot::Ground).is_err());
    assert!(game.bench_put(tagged(&game, "kit-crane"), end(&game, Fitting::Crane, End::Tail)).is_err());
    assert!(game.bench_put(tagged(&game, "kit-lamps"), Spot::Ground).is_ok(), "the lamps are not in its way");
    let mut game = yard();
    game.place_rover(Vec2::new(2400.0, 2200.0), 0.0);
    run(&mut game, 1.0);
    assert!(game.bench_put(tagged(&game, "kit-lamps"), Spot::Ground).is_err());
    assert!(game.kit.has(Fitting::Lamps));
}

#[test]
fn the_layout_is_kept_in_the_save() {
    let mut game = yard();
    game.fit(Fitting::Blower);
    game.bench_put(tagged(&game, "kit-blower"), end(&game, Fitting::Blower, End::Nose)).unwrap();
    game.bench_put(tagged(&game, "kit-crane"), end(&game, Fitting::Crane, End::Tail)).unwrap();
    game.arm.nudge(0.5, 0.0);
    run(&mut game, 1.5);
    let swing = game.arm.swing;
    let text = game.save();
    let mut again = Game::new(42);
    again.load(&text).unwrap();
    assert_eq!(again.kit.layout, game.kit.layout);
    assert_eq!(again.rover.spec.balance, game.rover.spec.balance);
    assert_eq!(again.rover.spec.mass, game.rover.spec.mass);
    assert_eq!(again.arm.foot, game.arm.foot);
    assert!((again.arm.swing - swing).abs() < 0.01 && again.arm.spec.base.z > 0.0);
    game.bench_put(tagged(&game, "kit-crane"), Spot::Ground).unwrap();
    again.load(&game.save()).unwrap();
    assert!(!again.kit.has(Fitting::Crane) && again.arm.foot.is_none());
}

#[test]
fn leaving_the_crane_at_the_depot_changes_the_getaway() {
    let mut game = crate::all_wheels(yard());
    let start = game.save();
    let crane = tagged(&game, "kit-crane");
    let mut drive = |spot| {
        game.load(&start).unwrap();
        run(&mut game, 0.5);
        game.bench_put(crane, spot).unwrap();
        run(&mut game, 1.0);
        let front = on_the_nose(&game);
        let gas = Controls { throttle: 1.0, ..Default::default() };
        for _ in 0..48 {
            game.tick(&gas, 1.0 / 60.0);
        }
        let speed = game.rover.speed();
        let brake = Controls { handbrake: true, ..Default::default() };
        for _ in 0..120 {
            game.tick(&brake, 1.0 / 60.0);
        }
        assert!(game.rover.speed().abs() < 0.05);
        (speed, front)
    };
    let nose = drive(Spot::At(Mount::new(0, -13, Turn::Nose)));
    let tail = drive(Spot::At(Mount::new(0, 13, Turn::Tail)));
    let bare = drive(Spot::Ground);
    assert!(bare.0 > nose.0 * 1.04, "{bare:?} vs {nose:?}");
    assert!(tail.1 < bare.1 && bare.1 < nose.1);
}
