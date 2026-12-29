// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The relay box: one thing on the rover working another.

use std::sync::Arc;
use tango_core::cargo::{Item, ItemKind};
use tango_core::game::Game;
use tango_core::glam::{Vec2, Vec3};
use tango_core::kit::Fitting;
use tango_core::loom::Wire;
use tango_core::panel::{Lead, RELAYS};
use tango_core::rover::{Controls, DriveMode};
use tango_core::world::{Surface, World};

const IDLE: Controls = Controls { throttle: 0.0, steer: 0.0, handbrake: false, reach: 0.0, wrist: 0.0 };
const GO: Controls = Controls { throttle: 1.0, ..IDLE };

fn with(surface: Surface, grade: f32, parts: &[(ItemKind, &'static str)]) -> Game {
    let mut game = Game::in_world(Arc::new(World::bench(surface, 0.0, -grade)), Vec2::splat(1000.0), 0.0);
    for &(kind, tag) in [(ItemKind::RelayBox, "kit-relays")].iter().chain(parts) {
        game.items.push(Item::at(kind, game.rover.pos + Vec3::X * 3.0, game.rover.rot).tagged(tag));
        game.fit(Fitting::of(kind).unwrap());
    }
    run(&mut game, IDLE, 1.0);
    game
}

fn run(game: &mut Game, input: Controls, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
    }
}

/// One relay wired up, its mark as near as the dial has it.
fn string(game: &mut Game, relay: usize, sense: Lead, below: bool, mark: f32, works: Lead) {
    let (low, high) = sense.scale();
    let r = &mut game.panel.relays[relay];
    (r.sense, r.below, r.dial) = (Some(sense), below, ((mark - low) / (high - low) * 20.0).round() as u8);
    game.panel.wire_relay(works, relay).unwrap();
}

#[test]
fn a_blower_on_a_relay_goes_by_the_heat_and_no_longer_by_itself() {
    let mut game = with(Surface::Asphalt, 0.0, &[(ItemKind::Blower, "kit-blower")]);
    string(&mut game, 0, Lead::Heat, false, 73.0, Lead::Blower);
    game.rover.drive.heat_to(60.0);
    run(&mut game, IDLE, 2.0);
    assert_eq!(game.rover.drive.fan(), 0.0, "its own thermostat would have had it running");
    game.rover.drive.heat_to(85.0);
    run(&mut game, IDLE, 1.5);
    assert!(game.panel.relays[0].shut && game.rover.drive.fan() > 0.5);
    game.rover.drive.heat_to(30.0);
    run(&mut game, IDLE, 5.0);
    assert!(!game.panel.relays[0].shut && game.rover.drive.fan() == 0.0);
}

/// Moved to another sender, the same setting of the dial means another thing.
#[test]
fn a_relay_wired_to_the_wrong_sender_does_the_wrong_thing() {
    let mut game = with(Surface::Asphalt, 0.0, &[(ItemKind::Blower, "kit-blower")]);
    string(&mut game, 0, Lead::Heat, false, 73.0, Lead::Blower);
    run(&mut game, IDLE, 2.0);
    assert!(!game.panel.relays[0].shut, "cold");
    game.panel.relays[0].sense = Some(Lead::Volts);
    game.panel.relays[0].dial = 14;
    run(&mut game, IDLE, 2.0);
    assert!(game.panel.relays[0].shut && game.rover.drive.fan() > 0.5, "a cold drive blown on for a full battery");
}

#[test]
fn lamps_on_a_relay_go_out_as_the_battery_sags_and_the_hand_still_has_a_say() {
    let mut game = with(Surface::Asphalt, 0.0, &[]);
    game.clock = 0.0;
    string(&mut game, 0, Lead::Volts, false, 21.0, Lead::Lamps);
    run(&mut game, IDLE, 0.5);
    assert!(game.rover.lamps(game.light()).0);
    // Thrown by hand they stay thrown until the relay next moves.
    game.toggle_lights();
    run(&mut game, IDLE, 2.0);
    assert!(!game.lights_asked());
    game.toggle_lights();
    game.rover.battery_wh = 0.02 * game.rover.spec.battery_wh;
    run(&mut game, IDLE, 2.5);
    assert!(!game.panel.relays[0].shut && !game.lights_asked(), "dark, but there is a battery to save");
}

#[test]
fn wheels_that_slip_put_the_locks_in_and_a_downhill_nose_asks_for_crawl() {
    let mut game = with(Surface::Grass, 0.28, &[(ItemKind::DiffLocks, "kit-locks")]);
    string(&mut game, 0, Lead::Slip, false, 1.5, Lead::Lock);
    string(&mut game, 1, Lead::Tilt, true, -8.0, Lead::Crawl);
    assert!(!game.rover.locked());
    let mut went_in = false;
    for _ in 0..240 {
        game.tick(&GO, 1.0 / 60.0);
        went_in |= game.rover.locked();
    }
    assert!(went_in && game.rover.drive.mode == DriveMode::Normal);
    let mut down = with(Surface::Asphalt, -0.25, &[]);
    string(&mut down, 1, Lead::Tilt, true, -8.0, Lead::Crawl);
    run(&mut down, IDLE, 0.5);
    assert_eq!(down.rover.drive.mode, DriveMode::Crawl);
}

#[test]
fn a_relay_lets_go_without_power_or_when_it_is_taken_out_of_use() {
    let mut game = with(Surface::Asphalt, 0.0, &[]);
    string(&mut game, 0, Lead::Volts, false, 17.0, Lead::Boost);
    run(&mut game, IDLE, 0.5);
    assert_eq!((game.panel.relays[0].shut, game.relay_trouble(0)), (true, None));
    assert_eq!(game.rover.drive.mode, DriveMode::Boost);
    game.kit.loom.wire(Wire::Relays, None).unwrap();
    run(&mut game, IDLE, 0.2);
    assert_eq!(game.rover.drive.mode, DriveMode::Normal);
    assert!(game.relay_trouble(0).is_some_and(|t| t.contains("power")));
    game.kit.loom = Default::default();
    run(&mut game, IDLE, 0.5);
    assert!(game.panel.relays[0].shut);
    game.panel.relays[0].off = true;
    run(&mut game, IDLE, 0.2);
    assert_eq!((game.panel.relays[0].shut, game.rover.drive.mode), (false, DriveMode::Normal));
}

/// Over ruts and over the mark by a hair, it is not to rattle.
#[test]
fn a_reading_that_flickers_does_not_have_it_chatter() {
    let mut game = with(Surface::Asphalt, 0.0, &[(ItemKind::Blower, "kit-blower")]);
    string(&mut game, 0, Lead::Heat, false, 73.0, Lead::Blower);
    let (mut clicks, mut was) = (0, false);
    for k in 0..600 {
        game.rover.drive.heat_to(if k / 12 % 2 == 0 { 70.0 } else { 76.0 });
        game.tick(&IDLE, 1.0 / 60.0);
        clicks += usize::from(std::mem::replace(&mut was, game.panel.relays[0].shut) != was);
    }
    assert_eq!(clicks, 1);
}

#[test]
fn it_is_wired_with_spanners_kept_in_the_save_and_gone_with_the_box() {
    let mut game = crate::new_game();
    game.own_all();
    assert!(game.sense_with(0, Some(Lead::Heat)).is_err() && game.wire_relay(Lead::Lamps, 0).is_err(), "there is no box yet");
    assert!(game.fit_tagged("kit-relays"));
    run(&mut game, IDLE, 1.0);
    assert_eq!(game.panel.relays.len(), RELAYS);
    game.sense_with(1, Some(Lead::Light)).unwrap();
    assert!(game.sense_with(1, Some(Lead::Boost)).is_err() && game.wire_relay(Lead::Heat, 1).is_err());
    game.wire_relay(Lead::Lamps, 1).unwrap();
    assert_eq!(game.panel.hole_of(Lead::Lamps), None, "one wire, one end");
    (game.panel.relays[1].dial, game.panel.relays[1].below) = (9, true);
    run(&mut game, IDLE, 0.5);
    let mut later = crate::new_game();
    later.load(&game.save()).unwrap();
    assert_eq!(later.panel, game.panel);
    // Back on a switch, the lamps mind the dusk again.
    game.wire(Lead::Lamps, Some(0)).unwrap();
    game.clock = 23.0 * 3600.0;
    run(&mut game, IDLE, 0.5);
    assert!(game.lights_asked() && game.panel.relays[1].works.is_empty());
    let i = tango_core::island::tagged(&game.items, "kit-relays").unwrap();
    game.bench_put(i, tango_core::kit::Spot::Ground).unwrap();
    run(&mut game, IDLE, 0.1);
    assert!(game.panel.relays.is_empty());
}
