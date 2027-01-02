// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Driving, looking about, the map, the time and giving people a lift.
use super::*;

#[test]
fn keys_drive_steer_stop_and_reverse() {
    let mut app = desk();
    let from = play(&app).game.rover.pos;
    hold(&mut app, "W", 1.0);
    assert!(play(&app).game.rover.speed() > 3.0, "{} m/s", play(&app).game.rover.speed());
    let heading = play(&app).game.rover.forward();
    hold(&mut app, "UP RIGHT", 0.4);
    assert!(heading.cross(play(&app).game.rover.forward()).y < -0.1, "D is not right");
    hold(&mut app, "SPACE", 2.5);
    assert!(play(&app).game.rover.vel.length() < 0.2 && play(&app).game.rover.pos.distance(from) > 2.0);
    hold(&mut app, "S", 1.0);
    assert!(play(&app).game.rover.speed() < -1.0);
}

#[test]
fn a_controller_does_the_same() {
    let mut app = desk();
    let mut raw = Raw { rt: 1.0, ..Raw::default() };
    raw.left.x = -1.0;
    app.world_mut().resource_mut::<Pad>().turn(Some(raw));
    frames(&mut app, 1);
    let c = play(&app).controls;
    assert!(c.throttle == 1.0 && c.steer == -1.0 && !c.handbrake);
    raw.set(Btn::B, true);
    raw.set(Btn::Up, true);
    let lit = play(&app).game.lights_asked();
    app.world_mut().resource_mut::<Pad>().turn(Some(raw));
    frames(&mut app, 1);
    assert!(play(&app).controls.handbrake && play(&app).game.lights_asked() != lit);
    app.world_mut().resource_mut::<Pad>().turn(None);
    frames(&mut app, 1);
    assert_eq!(play(&app).controls.throttle, 0.0, "unplugged, it lets go");
    raw.set(Btn::Menu, true);
    app.world_mut().resource_mut::<Pad>().turn(Some(raw));
    frames(&mut app, 1);
    assert!(play(&app).paused);
    raw.set(Btn::Menu, false);
    app.world_mut().resource_mut::<Pad>().turn(Some(raw));
    frames(&mut app, 1);
    raw.set(Btn::Menu, true);
    app.world_mut().resource_mut::<Pad>().turn(Some(raw));
    frames(&mut app, 1);
    assert!(!play(&app).paused && play(&app).controls.handbrake);
}

#[test]
fn the_triggers_lift_and_lower_the_free_camera() {
    let mut app = desk();
    pad_with(&mut app, |raw| raw.set(Btn::Left, true), 1);
    assert_eq!(play(&app).cam, CamMode::Free);
    let height = |app: &App| app.world().resource::<Rig>().free_eye.y;
    let from = height(&app);
    pad_with(&mut app, |raw| raw.rt = 1.0, 30);
    let top = height(&app);
    pad_with(&mut app, |raw| raw.lt = 1.0, 15);
    assert!(top > from + 3.0 && height(&app) < top - 1.5, "{from} {top} {}", height(&app));
    assert!(play(&app).game.rover.vel.length() < 0.1);
}

#[test]
fn the_players_own_keys_drive_and_move_the_map() {
    use crate::binds::Press;
    let mut app = desk();
    {
        let menu = &mut app.world_mut().resource_mut::<Play>().menu;
        for (act, key) in [(Act::Ahead, "I"), (Act::Handbrake, "B"), (Act::Chart, "G")] {
            menu.binds.give(act, Press::Key(binds::key(key).unwrap()));
        }
        menu.binds.give(Act::Ahead, Press::Pad(Btn::A));
    }
    hold(&mut app, "W", 0.5);
    assert_eq!(play(&app).controls.throttle, 0.0);
    hold(&mut app, "I", 1.0);
    assert!(play(&app).game.rover.speed() > 3.0);
    // The arrow still does, and the brake is where it was put.
    app.world_mut().resource_mut::<Fingers>().queue.push_back((vec![Finger::named("UP").unwrap(), Finger::named("B").unwrap()], 2.0));
    frames(&mut app, 3);
    assert!(play(&app).controls.throttle == 1.0 && play(&app).controls.handbrake);
    frames(&mut app, 120);
    pad_with(&mut app, |raw| raw.set(Btn::A, true), 60);
    assert!(play(&app).game.rover.speed() > 3.0, "a button does for a trigger");
    hold(&mut app, "M", 0.1);
    assert!(!play(&app).chart.open);
    hold(&mut app, "G", 0.1);
    assert!(play(&app).chart.open);
    frames(&mut app, 1);
    hold(&mut app, "G", 0.1);
    assert!(!play(&app).chart.open);
}

#[test]
fn giving_out_a_button_does_not_press_it() {
    let mut app = desk();
    hold(&mut app, "ESC", 0.1);
    // A passing visit has Controls just below Continue.
    hold(&mut app, "DOWN", 0.05);
    hold(&mut app, "ENTER", 0.05);
    hold(&mut app, "ENTER", 0.05);
    assert!(play(&app).menu.listening());
    // The map's own button, which goes by coming up again.
    pad_with(&mut app, |raw| raw.set(Btn::Right, true), 4);
    frames(&mut app, 2);
    let now = play(&app);
    assert!(!now.menu.listening() && !now.chart.open && now.paused);
    assert_eq!(now.menu.binds.first(Act::Ahead, true, now.menu.family), "RIGHT");
    hold(&mut app, "ENTER", 0.05);
    hold(&mut app, "M", 0.1);
    assert!(!play(&app).chart.open && play(&app).menu.binds.first(Act::Chart, false, play(&app).menu.family) == "W");
}

#[test]
fn offer_the_picker_a_lift_from_the_drivers_seat() {
    let mut app = desk();
    frames(&mut app, 570);
    {
        let mut state = app.world_mut().resource_mut::<Play>();
        let g = &mut state.game;
        let t = g.berries.trips[0];
        let at = g.people[t.who].at();
        let way = (g.berries.thickets[t.thicket].at - at).normalize();
        g.place_rover(at + way * 5.0 + way.perp() * 1.6, tango_core::people::heading_to(way));
    }
    follow_rover(&mut app);
    frames(&mut app, 60);
    let hints = crate::hints::wanted(play(&app), false);
    assert!(hints.iter().any(|h| h.key == "G" && h.does.contains("salmonberries")), "{hints:?}");
    hold(&mut app, "G", 0.1);
    assert!(play(&app).game.berry_ride().is_some());
    frames(&mut app, 480);
    let hints = crate::hints::wanted(play(&app), false);
    assert!(hints.iter().any(|h| h.does.contains("orange X")), "{hints:?}");
    let start = play(&app).game.rover.pos;
    hold(&mut app, "W", 4.0);
    let g = &play(&app).game;
    assert!(g.rover.pos.distance(start) > 6.0 && g.berry_ride().is_some());
}

#[test]
fn pick_salmonberries_from_the_drivers_seat() {
    use tango_core::berries::inside;
    use tango_core::game::save::{reopen_with, snapshot};
    let mut state = Play::fresh();
    let g = &mut state.game;
    let t = &g.berries.thickets[0];
    // Approach the near edge. Starting behind an arbitrary bush can
    // put the claw in reach of another one before we even drive.
    let bush = t.bushes.iter().map(|&i| g.world.obstacles[i].centre.xz())
        .max_by(|a, b| a.y.total_cmp(&b.y)).unwrap();
    let from = bush + Vec2::new(0.38, 2.8);
    g.place_rover(from, 0.0);
    let ripe = g.berries.ripe[0];
    let mut app = desk_with(state);
    follow_rover(&mut app);
    frames(&mut app, 90);
    let hints = crate::hints::wanted(play(&app), false);
    assert!(hints.iter().any(|h| h.does.contains("nose up")), "{hints:?}");
    hold(&mut app, "W", 1.9);
    hold(&mut app, "SPACE", 0.7);
    // Look up into the leaves, clear of the bed on the slope.
    hold(&mut app, "LOOK0x-180", 0.3);
    let hints = crate::hints::wanted(play(&app), false);
    let g = &play(&app).game;
    assert!(hints.iter().any(|h| h.does.contains("pick salmonberries")), "{hints:?} {bush} {}", g.rover.pos);
    let basket = g.picking_basket().unwrap();
    hold(&mut app, "CLICK", 0.1);
    // Pause while the berries are in the jaws. They must land exactly once.
    for _ in 0..60 {
        if matches!(play(&app).game.arm.chompy.task, tango_core::chompy::Task::Pour { .. }) { break; }
        frames(&mut app, 1);
    }
    let g = &play(&app).game;
    assert!(g.berries.ripe[0] < ripe && inside(&g.items[basket]) == 0.0);
    let (restored, exact) = reopen_with(&snapshot(g).unwrap(), |_| crate::test_island::new_world()).unwrap();
    assert!(exact);
    let mut app = desk_with(Play::new(restored, true));
    follow_rover(&mut app);
    frames(&mut app, 90);
    let g = &play(&app).game;
    assert!(g.on_rover(basket) && g.berries.ripe[0] < ripe);
    assert!((0.4..0.46).contains(&inside(&g.items[basket])));
    pad_with(&mut app, |raw| raw.set(Btn::Rb, true), 900);
    // Releasing the button stops repeats. Let the last reach and pour
    // finish before weighing the basket, even on a longer reach uphill.
    for _ in 0..180 {
        if !matches!(play(&app).game.arm.chompy.task,
            tango_core::chompy::Task::Pluck { .. } | tango_core::chompy::Task::Pour { .. }) { break; }
        frames(&mut app, 1);
    }
    let g = &play(&app).game;
    assert!(inside(&g.items[basket]) > 3.5, "{} kg {:?}", inside(&g.items[basket]), g.arm.chompy.task);
    let hints = crate::hints::wanted(play(&app), false);
    assert!(hints.iter().any(|h| h.does.contains("door")), "{hints:?} {:?}", g.arm.chompy.task);
    hold(&mut app, "S", 0.7);
    assert!(play(&app).game.on_rover(basket));
}

#[test]
fn crab_walk_sidestep() {
    use tango_core::{cargo::ItemKind, game::Game, world::{Surface, World}};
    let mut game = Game::in_world(World::bench(Surface::Asphalt, 0., 0.).into(), Vec2::splat(1000.), 0.);
    game.outfit(&[ItemKind::SwivelWheel]);
    let mut app = desk_with(Play::new(game, true));
    frames(&mut app, 90);
    let start = play(&app).game.rover.pos;
    hold(&mut app, "W D SHIFT", 0.65);
    let r = &play(&app).game.rover;
    assert!(r.pos.x > start.x + 0.3 && r.heading().abs() < 0.02);
    pad_with(&mut app, |raw| {
        raw.set(Btn::L3, true);
        raw.left.x = -1.;
        raw.lt = 1.;
    }, 39);
    let r = &play(&app).game.rover;
    let lift = r.pos;
    pad_with(&mut app, |raw| raw.set(Btn::L3, true), 30);
    let r = &play(&app).game.rover;
    let step = r.pos - start;
    println!("sidestep {step} heading {} runout {}", r.heading(), r.pos.distance(lift));
    assert!(r.vel.length() < 0.05 && r.pos.distance(lift) < 0.25);
    assert!(step.x > 0.55 && step.z.abs() < 0.3 && r.heading().abs() < 0.05);
}

#[test]
fn looking_about_does_not_steer_and_comes_back_to_the_road() {
    let mut app = desk();
    hold(&mut app, "LOOK300x0", 1.0);
    let orbit = play(&app).chase.orbit.x;
    assert!(orbit > 1.0 && play(&app).game.rover.vel.length() < 0.1);
    frames(&mut app, 200);
    assert_eq!(play(&app).chase.orbit.x, orbit, "parked, it stays");
    hold(&mut app, "W", 1.0);
    assert!(play(&app).chase.held && play(&app).controls.steer == 0.0);
    hold(&mut app, "W", 1.0);
    assert!(!play(&app).chase.held, "on the move it is let go of after a moment");
}

#[test]
fn chase_zoom_does_not_start_or_extend_a_glance() {
    let mut play = Play::fresh();
    play.game.rover.vel = Vec3::X * 4.0;
    let distance = play.chase.distance;
    glance(&mut play, Vec2::ZERO, 1.0, 0.1);
    assert!(play.chase.distance < distance && !play.chase.held);
    glance(&mut play, Vec2::X, 0.0, 0.1);
    glance(&mut play, Vec2::ZERO, 0.0, 1.3);
    assert!(play.chase.held);
    glance(&mut play, Vec2::ZERO, -1.0, 0.2);
    assert!(!play.chase.held);
}

#[test]
fn each_camera_has_its_own_use_for_the_keys() {
    let mut app = desk();
    hold(&mut app, "C", 0.1);
    assert_eq!(play(&app).cam, CamMode::Mount);
    hold(&mut app, "V", 0.1);
    assert_eq!(play(&app).cam, CamMode::Free);
    let (rover, eye) = (play(&app).game.rover.pos, app.world().resource::<Rig>().free_eye);
    hold(&mut app, "W SPACE", 0.5);
    assert!(app.world().resource::<Rig>().free_eye.distance(eye) > 3.0);
    assert!(play(&app).game.rover.pos.distance(rover) < 0.05, "the rover stays put");
    hold(&mut app, "V", 0.1);
    hold(&mut app, "N", 0.1);
    assert_eq!(play(&app).cam, CamMode::Cinema);
    hold(&mut app, "W D", 0.3);
    assert_eq!(play(&app).controls.throttle, 0.0);
    hold(&mut app, "N", 0.1);
    assert_eq!(play(&app).cam, CamMode::Chase);
    hold(&mut app, "ESC", 0.1);
    hold(&mut app, "W", 0.3);
    assert!(play(&app).paused && play(&app).controls.throttle == 0.0);
}

#[test]
fn the_island_waits_while_the_map_is_read() {
    let mut app = desk();
    hold(&mut app, "W", 1.5);
    hold(&mut app, "M", 0.1);
    let (clock, vel) = (play(&app).game.clock, play(&app).game.rover.vel);
    assert!(play(&app).chart.open && !play(&app).paused && vel.length() > 3.0);
    hold(&mut app, "D", 0.5);
    hold(&mut app, "SPACE", 0.1);
    hold(&mut app, "W", 0.3);
    // It counts when the button comes up.
    hold(&mut app, "CLICK", 0.1);
    frames(&mut app, 1);
    assert_eq!(play(&app).game.atlas.stops.len(), 2);
    hold(&mut app, "X", 0.1);
    assert_eq!(play(&app).game.atlas.stops.len(), 1);
    assert!(play(&app).game.clock == clock && play(&app).game.rover.vel == vel);
    hold(&mut app, "ESC W", 0.4);
    assert!(!play(&app).chart.open && !play(&app).paused, "Escape only puts the map away");
    assert!(play(&app).game.clock > clock && play(&app).game.rover.speed() > 3.0, "and the drive goes on");
    hold(&mut app, "M", 0.1);
    hold(&mut app, "TAB", 0.1);
    assert!(play(&app).chart.folded && !play(&app).chart.open);
    // The key has to come up in between.
    frames(&mut app, 1);
    hold(&mut app, "TAB", 0.1);
    assert!(!play(&app).chart.folded);
}

#[test]
fn a_controller_reads_the_map_too() {
    let mut app = desk();
    let press = |app: &mut App, raw: Raw, n: usize| {
        for k in 0..n + 1 {
            app.world_mut().resource_mut::<Pad>().turn(Some(if k < n { raw } else { Raw::default() }));
            frames(app, 1);
        }
    };
    let button = |b| {
        let mut raw = Raw::default();
        raw.set(b, true);
        raw
    };
    press(&mut app, button(Btn::Right), 40);
    assert!(play(&app).chart.folded && !play(&app).chart.open, "held, it is the little one");
    press(&mut app, button(Btn::Right), 4);
    assert!(play(&app).chart.open);
    let mut across = Raw::default();
    across.left.x = 1.0;
    press(&mut app, across, 20);
    let eye = play(&app).chart.now().eye();
    press(&mut app, button(Btn::A), 1);
    let at = play(&app).game.atlas.stops[0];
    let point = chart::on_the_map(&play(&app).game.world, at);
    let error = (eye.rotation.inverse() * (point - eye.translation)).truncate().length();
    assert!(error < 1.0, "stop missed the line of sight by {error} m");
    assert!(play(&app).chart.by_pad && play(&app).game.atlas.stops.len() == 1);
    press(&mut app, button(Btn::B), 1);
    frames(&mut app, 3);
    assert!(!play(&app).chart.open);
}

#[test]
fn inspecting_a_neighbour_uses_a_fresh_press_and_leaves_chompy_alone() {
    for pad in [false, true] {
        let mut app = desk();
        let p = &mut *app.world_mut().resource_mut::<Play>();
        let game = &mut p.game;
        let who = game.people.iter().position(|p| p.name == "Toma").unwrap();
        let eye = game.rover.pos + Vec3::Y;
        let at = eye + game.rover.forward() * 4.0;
        game.people[who].stand_at(&game.world, at.xz());
        p.view = (eye, (game.people[who].pos + Vec3::Y - eye).normalize());
        let mut raw = Raw::default();
        for press in [false, true] {
            if pad {
                raw.set(Btn::Lb, true);
                raw.set(Btn::X, press);
                app.world_mut().resource_mut::<Pad>().turn(Some(raw));
            } else {
                app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::KeyF);
                if press {
                    app.world_mut().resource_mut::<ButtonInput<MouseButton>>().press(MouseButton::Left);
                }
            }
            frames(&mut app, 1);
            let p = play(&app);
            assert_eq!(p.look.on, Some(look::Seen::Person(who)));
            assert_eq!(p.game.talk.now.as_ref().map(|s| s.who), press.then_some(who));
            assert!(p.workshop.is_none());
            assert_eq!(p.game.arm.chompy.task, tango_core::chompy::Task::Rest);
        }
    }
}

#[test]
fn inspection_captures_only_fresh_presses_until_release() {
    let mut app = desk();
    let mut raw = Raw::default();
    let mut step = |lb, b| {
        raw.set(Btn::Lb, lb);
        raw.set(Btn::B, b);
        app.world_mut().resource_mut::<Pad>().turn(Some(raw));
        frames(&mut app, 1);
        play(&app).controls.handbrake
    };
    assert!(step(false, true));
    assert!(step(true, true), "holding the brake into inspection keeps braking");
    assert!(!step(true, false));
    assert!(!step(true, true), "a fresh press belongs to inspection");
    assert!(!step(false, true), "releasing inspect first does not apply the brake");
    assert!(!step(false, false));
    assert!(step(false, true));
}

#[test]
fn the_trailer_is_backed_up_to_and_let_go_of_by_hand() {
    let mut app = desk();
    {
        let game = &mut app.world_mut().resource_mut::<Play>().game;
        let (at, heading) = tango_core::island::TRAILER;
        game.place_rover(at + Vec2::new(heading.sin(), -heading.cos()) * 2.6, heading);
    }
    let trailer = |app: &App| play(app).game.trailer.clone().unwrap();
    hold(&mut app, "S", 1.2);
    hold(&mut app, "SPACE", 0.8);
    assert!(trailer(&app).hitched, "S does not get it on the ball");
    app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(1.0 / 60.0));
    follow_rover(&mut app);
    frames(&mut app, 60);
    hold(&mut app, "F", 0.3);
    assert_eq!(play(&app).look.on, Some(look::Seen::Trailer));
    pad_with(&mut app, |raw| {
        raw.set(Btn::Lb, true);
        raw.set(Btn::B, true);
    }, 6);
    assert!(!trailer(&app).hitched);
    frames(&mut app, 2);
    hold(&mut app, "F SPACE", 0.1);
    assert!(trailer(&app).hitched, "and on again, where it stands");
    let from = trailer(&app).body.pos;
    hold(&mut app, "W", 1.5);
    assert!(trailer(&app).body.pos.distance(from) > 2.0);
    hold(&mut app, "SPACE", 1.5);
}

#[test]
fn a_tow_has_to_be_meant() {
    let mut app = desk();
    hold(&mut app, "W", 2.0);
    let out = play(&app).game.rover.pos;
    hold(&mut app, "J", 0.3);
    assert!(play(&app).game.rover.pos.distance(out) < 8.0);
    let clock = play(&app).game.clock;
    hold(&mut app, "J", 1.0);
    assert!(play(&app).game.clock > clock + 1500.0);
}

#[test]
fn time_goes_by_while_the_button_is_held() {
    let mut app = desk();
    frames(&mut app, 240);
    let (clock, at) = (play(&app).game.clock, play(&app).game.rover.pos);
    let hours = |app: &App| (play(app).game.clock - clock) / 3600.0;
    hold(&mut app, "T", 0.2);
    assert!(play(&app).hurry.shows > 0.0 && hours(&app) < 0.01, "a tap is only a look at the time");
    frames(&mut app, 2);
    let queue = &mut app.world_mut().resource_mut::<Fingers>().queue;
    queue.push_back((vec![Finger::Key(KeyCode::KeyT)], 0.5));
    queue.push_back((vec![Finger::Key(KeyCode::KeyT), Finger::Key(KeyCode::KeyW)], 3.0));
    frames(&mut app, 210);
    assert!(hours(&app) > 1.0, "{} h", hours(&app));
    assert!(play(&app).game.rover.pos.distance(at) < 0.02, "it drove off in its sleep");
    frames(&mut app, 40);
    let up = hours(&app);
    frames(&mut app, 60);
    assert!(!play(&app).hurry.on() && hours(&app) - up < 0.01);
    hold(&mut app, "W", 0.6);
    assert!(play(&app).game.rover.speed() > 1.0);
}

#[test]
fn tap_through_the_forecast_then_hold_until_the_sand_is_out() {
    use tango_core::game::wait::Event::*;
    let mut app = desk();
    frames(&mut app, 240);
    let tap = |app: &mut App| pad_with(app, |raw| raw.set(Btn::View, true), 4);
    tap(&mut app);
    assert!(play(&app).hurry.stop.is_none());
    tap(&mut app);
    let stop = play(&app).hurry.stop.unwrap();
    assert_eq!(stop.event, StrandDry);
    app.world_mut().resource_mut::<Fingers>().queue.push_back((vec![Finger::Key(KeyCode::KeyT)], 3.0));
    for _ in 0..150 {
        frames(&mut app, 1);
        if play(&app).hurry.woken {
            break;
        }
    }
    let p = play(&app);
    assert!(matches!(p.hurry.wake, Some(crate::hurry::Wake::Reached(StrandDry))));
    assert!((0.0..0.51).contains(&(p.game.clock - stop.clock)));
    assert!(p.game.ahead(p.game.clock).strand);
    frames(&mut app, 185);
    assert!(!play(&app).hurry.on() && play(&app).game.clock < stop.clock + 100.0);
    hold(&mut app, "T", 0.1);
    frames(&mut app, 2);
    hold(&mut app, "T", 0.1);
    frames(&mut app, 2);
    assert_eq!(play(&app).hurry.stop.unwrap().event, LowWater);
    tap(&mut app);
    assert_eq!(play(&app).hurry.stop.unwrap().event, Sunset);
    frames(&mut app, 400);
    assert!(play(&app).hurry.stop.is_none());
}

#[test]
fn water_at_the_wheels_wakes_the_driver() {
    let mut app = desk();
    {
        let game = &mut app.world_mut().resource_mut::<Play>().game;
        let road = game.world.roads.iter().find(|r| r.name == tango_core::island::lamp::STRAND).unwrap();
        let low = road.pts.iter().min_by(|a, b| a.y.total_cmp(&b.y)).map(|p| Vec2::new(p.x, p.z)).unwrap();
        game.clock = tango_core::tide::high(0) - 0.4 * tango_core::tide::TURN;
        game.place_rover(low, 0.0);
    }
    frames(&mut app, 60);
    for _ in 0..2 {
        hold(&mut app, "T", 0.1);
        frames(&mut app, 2);
    }
    let planned = play(&app).hurry.stop.unwrap();
    app.world_mut().resource_mut::<Fingers>().queue.push_back((vec![Finger::Key(KeyCode::KeyT)], 9.0));
    frames(&mut app, 480);
    let play = play(&app);
    assert!(play.hurry.woken && !play.hurry.on(), "still asleep");
    assert!(play.game.clock < planned.clock && play.hurry.stop.is_none());
    assert!(matches!(play.hurry.wake, Some(crate::hurry::Wake::Call(tango_core::game::wait::Call::Water))));
    assert!(play.game.call().is_some() && !play.game.rover.swimming());
}
