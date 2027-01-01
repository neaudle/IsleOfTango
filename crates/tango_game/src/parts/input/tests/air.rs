// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Leaving the ground: spring legs, jets, wings and floats.
use super::*;

#[test]
fn spring_launch_into_a_glide() {
    use tango_core::{island, weather::Sky};
    let mut app = ready_at_the_mantel();
    let game = &mut app.world_mut().resource_mut::<Play>().game;
    for tag in ["leg-a", "leg-b", "jet-a"] {
        let i = island::tagged(&game.items, tag).unwrap();
        assert!(game.fit(i).is_none());
    }
    game.weather.forced = Some(Sky { wind: Vec2::ZERO, ..Sky::FAIR });
    hold(&mut app, "W", 1.8);
    let start = play(&app).game.rover.pos;
    for frame in 0..125 {
        let mut raw = Raw::default();
        raw.rt = if frame < 80 { 1. } else { 0. };
        raw.set(Btn::Rb, frame < 45);
        raw.set(Btn::L3, frame >= 30);
        app.world_mut().resource_mut::<Pad>().turn(Some(raw));
        frames(&mut app, 1);
        let r = &play(&app).game.rover;
        match frame {
            25 => assert!(r.coiled() > 0.5 && r.spread == 0. && r.alight() == 0.),
            43 => assert!(r.coiled() == 1. && r.spread > 0.5 && r.alight() > 0.9),
            55 => assert!(r.coiled() == 0. && r.vel.y > 2. && r.alight() > 0.9),
            100 => assert!(r.pos.y > start.y + 0.9 && r.spread == 1. && r.alight() == 0. && r.coiled() == 0.),
            _ => {}
        }
    }
}

#[test]
fn spring_shortcut_yields_to_crab_steering() {
    use tango_core::{cargo::ItemKind::*, game::Game, world::{Surface, World}};
    for (kit, key) in [(vec![SpringLeg, SpringLeg], "SHIFT"),
                       (vec![SwivelWheel, SpringLeg, SpringLeg], "E")] {
        let mut game = Game::in_world(World::bench(Surface::Grass, 0., 0.).into(), Vec2::splat(1000.), 0.);
        game.outfit(&kit);
        let mut app = desk_with(Play::new(game, true));
        frames(&mut app, 60);
        let start = play(&app).game.rover.pos;
        if key == "E" {
            hold(&mut app, "W D SHIFT", 0.8);
            frames(&mut app, 12);
            let r = &play(&app).game.rover;
            assert!(r.pos.x > start.x + 0.3 && r.heading().abs() < 0.1 && r.pos.y < start.y + 0.1);
        }
        hold(&mut app, key, 0.8);
        frames(&mut app, 12);
        let r = &play(&app).game.rover;
        assert!(r.pos.y > start.y + 0.4, "{key} {:?}", r.pos - start);
    }
}

#[test]
fn twin_jets_under_the_mantel_wings() {
    use tango_core::{island, weather::Sky};
    let mut app = ready_at_the_mantel();
    let game = &mut app.world_mut().resource_mut::<Play>().game;
    for tag in ["jet-a", "jet-b"] {
        let i = island::tagged(&game.items, tag).unwrap();
        assert!(game.fit(i).is_none());
    }
    game.weather.forced = Some(Sky { wind: Vec2::ZERO, ..Sky::FAIR });
    let launch = game.rover.pos.y;
    hold(&mut app, "W", 2.5);
    pad_with(&mut app, |raw| {
        raw.set(Btn::L3, true);
        raw.rt = 1.;
    }, 150);
    let r = &play(&app).game.rover;
    assert!(r.pos.y > launch && r.vel.y > 1. && r.up().y > 0.6, "{:?} {:?}", r.pos, r.vel);
    hold(&mut app, "SHIFT", 0.5);
    let r = &play(&app).game.rover;
    assert!(r.alight() == 0. && r.spread > 0.9);
}

#[test]
fn workshop_keeps_both_floats_and_launches_with_high_jets() {
    use tango_core::{island::tagged, rover::parts::Slot, game::save::{snapshot, reopen_with}};
    let mut app = desk();
    let game = &mut app.world_mut().resource_mut::<Play>().game;
    for tag in ["ladder-frame", "frame-wheel-a", "frame-wheel-b", "float-a", "float-b"] {
        let i = tagged(&game.items, tag).unwrap();
        assert!(game.fit(i).is_none());
    }
    let jets = game.items[tagged(&game.items, "jet-a").unwrap()].pos.xz();
    game.place_rover(jets + Vec2::new(1.9, -1.4), 0.);
    frames(&mut app, 120);
    assert!(play(&app).game.at_workshop());
    for key in ["H", "ENTER"] { hold(&mut app, key, 0.1); }
    let p = play(&app);
    let bench = p.workshop.as_ref().unwrap();
    let view = bench.view(&p.game);
    assert_eq!(view.spec.pylons, [true; 2]);
    assert_ne!(view.point(Slot::HighLeft), view.point(Slot::Left));
    bench.draw(p);
    pad_with(&mut app, |raw| raw.set(Btn::A, true), 2);
    assert_eq!(play(&app).game.rover.spec.pylons, [true; 2]);
    let built = play(&app).game.current_build();
    for key in ["F", "ENTER", "ESC"] { hold(&mut app, key, 0.1); }
    // Remove the extension as a unit, then recall the saved build.
    fit_selected(&mut app);
    assert_eq!(play(&app).game.stored_parts().count(), 5);
    assert_eq!(play(&app).game.rover.spec.links, 0);
    for key in ["F", "ENTER"] { hold(&mut app, key, 0.1); }
    assert_eq!(play(&app).game.current_build(), built);
    hold(&mut app, "ESC", 0.1);

    let game = &mut app.world_mut().resource_mut::<Play>().game;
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
fn take_off_from_the_sound_and_splash_down() {
    use tango_core::{island, weather::Sky};
    let mut app = ready_at_the_mantel();
    let game = &mut app.world_mut().resource_mut::<Play>().game;
    for tag in ["float-a", "float-b", "jet-a"] {
        let i = island::tagged(&game.items, tag).unwrap();
        assert!(game.fit(i).is_none());
    }
    // Aim southwest to leave room to land clear of the first skerry.
    let heading = -2.6;
    game.place_rover(island::sound::FROM[2], heading);
    game.rover.pos.y = game.world.tide() + 0.15;
    game.rover.rot = Quat::from_rotation_y(-heading);
    game.weather.forced = Some(Sky { wind: Vec2::ZERO, ..Sky::FAIR });
    hold(&mut app, "W", 2.5);
    assert!(play(&app).game.rover.afloat > 0.1);
    hold(&mut app, "W SHIFT", 8.);
    let game = &play(&app).game;
    let r = &game.rover;
    assert!(r.pos.y > game.world.tide() + 0.5 && r.vel.y > 0.,
        "pos {:?} speed {:?} heat {}", r.pos, r.vel, r.heat());
    let heat = r.heat();
    pad_with(&mut app, |raw| raw.set(Btn::L3, true), 180);
    frames(&mut app, 240);
    let r = &play(&app).game.rover;
    assert!(r.afloat > 0.1 && r.up().y > 0.95 && r.alight() == 0. && r.heat() < heat,
        "pos {:?} speed {:?} wet {} up {}", r.pos, r.vel, r.afloat, r.up().y);
}

#[test]
fn a_tail_jet_over_the_falls() {
    use tango_core::{cargo::ItemKind, rover::parts::Slot, weather::Sky};
    let mut app = ready_at_the_mantel();
    let game = &mut app.world_mut().resource_mut::<Play>().game;
    let jet = game.item_of(ItemKind::PulseJet).unwrap();
    game.fit_at(jet, Slot::Tail);
    game.weather.forced = Some(Sky { wind: Vec2::ZERO, ..Sky::FAIR });
    let launch = game.rover.pos.y;
    hold(&mut app, "W", 3.5);
    hold(&mut app, "W SHIFT", 2.);
    let r = &play(&app).game.rover;
    assert!(r.vel.y > 2. && r.heat() > 0.4);
    let heat = r.heat();
    hold(&mut app, "SHIFT", 1.);
    let r = &play(&app).game.rover;
    assert!(r.pos.y > launch && r.spread > 0.9 && r.alight() == 0. && r.heat() < heat);
    assert!(crate::hints::wanted(play(&app), false).is_empty(), "leave room for the instruments");

    hold(&mut app, "SHIFT D", 1.);
    let r = &play(&app).game.rover;
    assert!(r.forward().x < -0.3 && r.vel.y < 0.);
    pad_with(&mut app, |raw| {
        raw.set(Btn::L3, true);
        raw.rt = 1.;
    }, 90);
    let r = &play(&app).game.rover;
    assert!(r.vel.y > 0. && r.alight() > 0.5);
    pad_with(&mut app, |raw| raw.set(Btn::L3, true), 30);
    let r = &play(&app).game.rover;
    assert!(r.spread > 0.9 && r.alight() == 0.);
}

#[test]
fn a_headwind_over_the_falls_carries_the_rover_above_the_launch() {
    use tango_core::weather::Sky;
    let mut app = ready_at_the_mantel();
    let game = &mut app.world_mut().resource_mut::<Play>().game;
    let launch = game.rover.pos.y;
    game.weather.forced = Some(Sky { wind: Vec2::new(0., -9.), ..Sky::FAIR });
    hold(&mut app, "W", 3.5);
    hold(&mut app, "W SHIFT", 3.5);
    let play = play(&app);
    let r = &play.game.rover;
    assert!(r.pos.y > launch + 3. && r.vel.y > 0., "{launch} {:?} {:?}", r.pos, r.vel);
    assert!(tango_core::rover::wings::airflow(&play.game.world, r.pos, play.game.sky.wind).y > 0.);
}

#[test]
fn spread_the_mantel_wings_and_bank_over_the_natter() {
    let mut app = ready_at_the_mantel();
    hold(&mut app, "W", 3.5);
    hold(&mut app, "W SHIFT", 3.1);
    let game = &play(&app).game;
    let r = &game.rover;
    let before = r.forward().x;
    let clearance = r.pos.y - game.world.height(r.pos.x, r.pos.z);
    assert!(clearance > 7. && r.spread > 0.9, "{clearance} {:?}", r.pos);
    hold(&mut app, "SHIFT D", 1.25);
    let r = &play(&app).game.rover;
    assert!(r.forward().x < before - 0.2 && r.up().y > 0.75);
    frames(&mut app, 20);
    assert_eq!(play(&app).game.rover.spread, 0.);
}


#[test]
fn spring_landings_at_the_mantel() {
    use tango_core::island;
    let mut app = ready_at_the_mantel();
    let game = &mut app.world_mut().resource_mut::<Play>().game;
    for tag in ["leg-a", "leg-b"] {
        let i = island::tagged(&game.items, tag).unwrap();
        assert!(game.fit(i).is_none());
    }
    frames(&mut app, 90);
    let y = play(&app).game.rover.pos.y;
    hold(&mut app, "E", 0.8);
    frames(&mut app, 10);
    for jump in 0..3 {
        let mut pad = Raw::default();
        pad.set(Btn::Rb, true);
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
                    raw.set(Btn::A, true);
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
