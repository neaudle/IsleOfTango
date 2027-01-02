// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Leaving the ground: spring legs, jets and floats.
use super::*;

#[test]
fn jets_never_trigger_unbound_springs() {
    use tango_core::{cargo::ItemKind::*, game::Game, world::{Surface, World}};
    for kit in [vec![SpringLeg, SpringLeg], vec![SwivelWheel, SpringLeg, SpringLeg]] {
        let mut game = Game::in_world(World::bench(Surface::Grass, 0., 0.).into(), Vec2::splat(1000.), 0.);
        game.outfit(&kit);
        let mut app = desk_with(Play::new(game, true));
        frames(&mut app, 60);
        let start = play(&app).game.rover.pos;
        if kit.contains(&SwivelWheel) {
            hold(&mut app, "W D SHIFT", 0.8);
            frames(&mut app, 12);
            let r = &play(&app).game.rover;
            assert!(r.pos.x > start.x + 0.3 && r.heading().abs() < 0.1 && r.pos.y < start.y + 0.1);
        }
        hold(&mut app, "SHIFT", 0.8);
        frames(&mut app, 12);
        let r = &play(&app).game.rover;
        assert!(r.pos.y < start.y + 0.1, "{kit:?} {:?}", r.pos - start);
    }
}

#[test]
fn high_jets_over_a_pair_of_floats_on_the_water() {
    use tango_core::{island::tagged, rover::parts::Slot, game::save::{snapshot, reopen_with}};
    let mut app = desk();
    let game = &mut app.world_mut().resource_mut::<Play>().game;
    for tag in ["ladder-frame", "frame-wheel-a", "frame-wheel-b", "float-a", "float-b"] {
        let i = tagged(&game.items, tag).unwrap();
        assert!(game.fit(i).is_none());
    }
    for (tag, slot) in [("jet-a", Slot::HighLeft), ("jet-b", Slot::HighRight)] {
        let i = tagged(&game.items, tag).unwrap();
        assert!(game.fit_at(i, slot).is_none());
    }
    game.place_rover(Vec2::new(2620., 2800.), 0.);
    game.rover.pos.y = game.world.tide() + 0.15;
    game.rover.rot = Quat::IDENTITY;
    frames(&mut app, 120);
    hold(&mut app, "W SHIFT", 3.);
    let game = &play(&app).game;
    let r = &game.rover;
    assert!(r.speed() > 8. && r.up().y > 0.9 && r.heat() > 0.3);
    let (back, exact) = reopen_with(&snapshot(game).unwrap(), |_| crate::test_island::new_world()).unwrap();
    assert!(exact && back.rover.heat() == r.heat());
    hold(&mut app, "W SHIFT D", 0.8);
    let r = &play(&app).game.rover;
    assert!(r.forward().x > 0.1 && r.up().y > 0.8);
}

#[test]
fn spring_landings_with_the_keyboard_and_pad() {
    use tango_core::{cargo::ItemKind, game::Game, world::{Surface, World}};
    let mut game = Game::in_world(World::bench(Surface::Grass, 0., 0.).into(), Vec2::splat(1000.), 0.);
    game.outfit(&[ItemKind::SpringLeg; 2]);
    let mut app = desk_with(Play::new(game, true));
    let binds = &mut app.world_mut().resource_mut::<Play>().menu.binds;
    binds.give(Act::Legs, binds::Press::Key(KeyCode::KeyE));
    binds.give(Act::Legs, binds::Press::Pad(Btn::A));
    frames(&mut app, 90);
    let y = play(&app).game.rover.pos.y;
    hold(&mut app, "E", 0.8);
    frames(&mut app, 10);
    for jump in 0..3 {
        let mut pad = Raw::default();
        pad.set(Btn::A, true);
        app.world_mut().resource_mut::<Pad>().turn(Some(pad));
        let mut peak = 0.0_f32;
        for _ in 0..120 {
            frames(&mut app, 1);
            let g = &play(&app).game;
            peak = peak.max(g.rover.pos.y - y);
            if g.rover.bounce_in_reach(&g.world) { break; }
        }
        let g = &play(&app).game;
        assert!(g.rover.bounce_in_reach(&g.world));
        assert!(peak > 1.0 + jump as f32 * 0.15, "{jump}: {peak}");
        // Give the driver a fifth of a second to see the cue.
        frames(&mut app, 12);
        app.world_mut().resource_mut::<Pad>().turn(Some(Raw::default()));
        frames(&mut app, 17);
        let r = &play(&app).game.rover;
        assert!(r.vel.y > 2.0, "{jump}: {:?}", r.vel);
    }
}

#[test]
fn catch_a_jet_turn_on_the_water() {
    use tango_core::{cargo::ItemKind::*, rover::parts::Slot};
    for pad in [false, true] {
        let mut app = desk();
        let game = &mut app.world_mut().resource_mut::<Play>().game;
        game.outfit(&[LadderFrame, Float, Float]);
        for (tag, slot) in [("jet-a", Slot::HighLeft), ("jet-b", Slot::HighRight)] {
            let i = tango_core::island::tagged(&game.items, tag).unwrap();
            assert!(game.fit_at(i, slot).is_none());
        }
        assert!(game.rover.spec.twin_jets());
        game.place_rover(Vec2::new(2620., 2800.), 0.);
        game.rover.pos.y = game.world.tide() + 0.15;
        game.rover.rot = Quat::IDENTITY;
        frames(&mut app, 120);
        hold(&mut app, "W SHIFT", 1.6);
        for (key, steer, duration) in [("SHIFT SPACE D", 1., 0.65), ("SHIFT SPACE", 0., 0.7)] {
            if pad {
                pad_with(&mut app, |raw| {
                    raw.set(Btn::L3, true);
                    raw.set(Btn::B, true);
                    raw.left.x = -steer;
                }, (duration * 60.) as usize);
            } else {
                hold(&mut app, key, duration);
            }
            let r = &play(&app).game.rover;
            let direction = if pad { -1. } else { 1. };
            assert!(r.up().y > 0.95 && r.afloat > 0.);
            if steer != 0. {
                let left = r.jet(Slot::HighLeft);
                let right = r.jet(Slot::HighRight);
                assert!((left.fire - right.fire) * direction > 0.6);
                assert!(-r.ang.y * direction > 2.);
            } else {
                assert!((1.2..1.7).contains(&(direction * r.heading())));
                assert!(r.ang.y.abs() < 0.5);
            }
        }
    }
}
