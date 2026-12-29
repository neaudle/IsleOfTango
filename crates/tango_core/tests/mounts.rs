// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Bolting the crane, the winch and the blower down anywhere on the lid,
//! and what comes of where they stand.

use glam::{Vec3, Vec3Swizzles};
use tango_core::game::Game;
use tango_core::island;
use tango_core::kit::{End, Fitting, HOLE, MOVABLE, Mount, Spot, Turn};
use tango_core::rover::Controls;

fn run(game: &mut Game, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&Controls::default(), 1.0 / 60.0);
    }
}

/// Settled in the depot yard, which has a post.
fn yard() -> Game {
    let mut game = crate::new_game();
    run(&mut game, 1.5);
    assert!(game.at_post());
    game
}

fn tagged(game: &Game, tag: &str) -> usize {
    island::tagged(&game.items, tag).unwrap()
}

fn all_clear(game: &Game) {
    let spec = &game.rover.spec;
    for f in MOVABLE.into_iter().filter(|f| spec.stands(*f)) {
        let m = spec.layout.mount(f).unwrap();
        assert_eq!(f.clash(m, spec), None, "{} at {m:?}", f.name());
    }
}

#[test]
fn a_crane_bolted_down_off_to_one_side_leans_the_rover_that_way() {
    let mut game = yard();
    let crane = tagged(&game, "kit-crane");
    let right = |game: &Game| {
        let load = |i: usize| game.rover.wheels[i].load;
        (load(1) + load(3)) / (0..4).map(load).sum::<f32>()
    };
    let before = right(&game);
    game.bench_put(crane, Spot::At(Mount::new(6, 0, Turn::Right))).unwrap();
    run(&mut game, 2.0);
    assert!(right(&game) > before + 0.02, "{before} -> {}", right(&game));
    // The arm works from there, folded out over the side it faces.
    assert_eq!(game.arm.spec.base.x, 6.0 * HOLE);
    assert!(game.arm.grip_local().x > 0.25);
    // Standing among the load it has the rails round it, not behind it, and
    // a load goes where there is still floor.
    let spec = &game.rover.spec;
    assert_eq!(spec.rack(), (spec.end(End::Nose), spec.end(End::Tail)));
    let (from, to) = spec.floor();
    assert!(to - from > 0.2 && (to <= -0.05 || from >= 0.05), "{from}..{to}");
}

#[test]
fn what_is_on_the_lid_is_in_the_way_of_the_rest() {
    let mut game = yard();
    game.fit(Fitting::Winch);
    let winch = tagged(&game, "kit-winch");
    let was = game.spot_of(winch);
    for (x, z, turn, why) in [
        (0, -13, Turn::Nose, "CRANE IS THERE"),
        (0, 0, Turn::Nose, "WINCH LINE"),
        (6, 0, Turn::Tail, "RAIL"),
        (0, 30, Turn::Tail, "OFF THE LID"),
        (-6, 13, Turn::Tail, "AERIAL"),
    ] {
        let said = game.bench_put(winch, Spot::At(Mount::new(x, z, turn))).unwrap_err();
        assert!(said.contains(why), "{x} {z}: {said}");
        assert_eq!(game.spot_of(winch), was, "it stays where it was");
    }
    // Every place it says is free takes it, and there are plenty.
    let open = Fitting::Winch.holes(Turn::Right, &game.rover.spec);
    assert!(open.len() > 100, "{}", open.len());
    for m in open.into_iter().step_by(17) {
        game.bench_put(winch, Spot::At(m)).unwrap();
        run(&mut game, 0.05);
        let at = game.rover.rot.inverse() * (game.items[winch].pos - game.rover.pos);
        assert!((at.x - m.x as f32 * HOLE).abs() < 1e-3 && (at.z - m.z as f32 * HOLE).abs() < 1e-3);
    }
}

#[test]
fn a_winch_facing_the_side_throws_and_pulls_that_way() {
    let mut game = yard();
    game.fit(Fitting::Winch);
    let winch = tagged(&game, "kit-winch");
    game.bench_put(winch, Spot::At(Mount::new(4, 2, Turn::Right))).unwrap();
    run(&mut game, 0.5);
    let right = (game.rover.rot * Vec3::X).xz();
    let eye = game.fairlead().unwrap() - game.rover.pos;
    assert!(eye.xz().dot(right) > 0.2);
    // Looking the other way, the driver still gets it out of the right side.
    assert!(game.cast_winch(Some(-right)));
    run(&mut game, 1.5);
    let hook = (game.winch.hook_at().unwrap() - game.rover.pos).xz();
    assert!(hook.normalize().dot(right) > 0.95 && hook.length() > 2.0, "{hook}");
}

#[test]
fn a_blower_cools_best_over_the_drive() {
    let mut game = yard();
    game.fit(Fitting::Blower);
    let fan = tagged(&game, "kit-blower");
    let mut cool = |z| {
        game.bench_put(fan, Spot::At(Mount::new(0, z, Turn::Nose))).unwrap();
        game.rover.drive.heat_to(75.0);
        run(&mut game, 12.0);
        game.rover.drive.temperature()
    };
    let (tail, middle, front) = (cool(12), cool(2), cool(-6));
    assert!(tail < middle - 0.5 && middle < front - 0.5, "{tail} {middle} {front}");
}

#[test]
fn the_deck_carries_parts_and_they_move_up_when_it_goes() {
    let mut game = yard();
    for fitting in [Fitting::Axle, Fitting::Winch, Fitting::Blower] {
        game.fit(fitting);
    }
    run(&mut game, 1.0);
    for (tag, fitting) in [("kit-crane", Fitting::Crane), ("kit-winch", Fitting::Winch)] {
        let to = fitting.at_end(End::Tail, &game.rover.spec);
        game.bench_put(tagged(&game, tag), Spot::At(to)).unwrap();
    }
    assert!(game.arm.spec.base.z > 0.5);
    all_clear(&game);
    game.bench_put(tagged(&game, "kit-axle"), Spot::Ground).unwrap();
    run(&mut game, 0.5);
    all_clear(&game);
    assert!(game.arm.spec.base.z < 0.3);
}

#[test]
fn a_save_from_when_the_lid_had_two_ends_opens_with_everything_in_its_place() {
    let mut game = yard();
    game.fit(Fitting::Winch);
    game.fit(Fitting::Blower);
    let mut save: serde_json::Value = serde_json::from_str(&game.save()).unwrap();
    let ends = [(End::Nose, "Nose"), (End::Tail, "Tail")];
    for k in 0..8 {
        let (crane, winch, blower) = (ends[k & 1], ends[k >> 1 & 1], ends[k >> 2]);
        let layout = &mut save["kit"]["layout"];
        assert!(layout.is_object(), "the save has a layout to put back");
        *layout = serde_json::json!({ "crane": crane.1, "winch": winch.1, "blower": blower.1, "rear_steer": false });
        let mut old = crate::new_game();
        old.load(&save.to_string()).unwrap();
        run(&mut old, 0.1);
        all_clear(&old);
        for (f, was) in [(Fitting::Crane, crane), (Fitting::Winch, winch), (Fitting::Blower, blower)] {
            let m = old.kit.layout.mount(f).unwrap();
            assert!(m.z as f32 * was.0.sign() > 0.0,"{} at {m:?}, was on the {}", f.name(), was.1);
        }
    }
}
