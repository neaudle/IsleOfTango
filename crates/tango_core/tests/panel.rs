// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The driver's panel: what is wired to it, and what the switches do.

use std::sync::Arc;
use tango_core::cargo::{Item, ItemKind};
use tango_core::game::Game;
use tango_core::glam::{Vec2, Vec3};
use tango_core::kit::Fitting;
use tango_core::panel::{Lead, Panel};
use tango_core::rover::{Controls, DriveMode};
use tango_core::world::{Surface, World};

const IDLE: Controls = Controls { throttle: 0.0, steer: 0.0, handbrake: false, reach: 0.0, wrist: 0.0 };

fn plain() -> Game {
    Game::in_world(Arc::new(World::bench(Surface::Asphalt, 0.0, 0.0)), Vec2::splat(1000.0), 0.0)
}

fn with_blower() -> Game {
    let mut game = plain();
    game.items.push(Item::at(ItemKind::Blower, game.rover.pos + Vec3::X * 3.0, game.rover.rot).tagged("kit-blower"));
    game.fit(Fitting::Blower);
    game
}

fn wait(game: &mut Game, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&IDLE, 1.0 / 60.0);
    }
}

#[test]
fn a_blower_on_a_switch_runs_when_told_and_only_then() {
    let mut game = with_blower();
    game.rover.drive.heat_to(60.0);
    wait(&mut game, 2.0);
    assert!(game.rover.drive.fan() > 0.3, "unwired, it sees to itself");
    game.panel.wire(Lead::Volts, None).unwrap();
    game.panel.wire(Lead::Blower, Some(1)).unwrap();
    wait(&mut game, 4.0);
    assert_eq!(game.rover.drive.fan(), 0.0, "switched off, however hot");
    game.rover.drive.heat_to(20.0);
    assert!(game.flip_switch(1));
    wait(&mut game, 3.0);
    assert!(game.rover.drive.fan() > 0.95, "on, however cold");
    // Off the panel it goes back to its thermostat.
    game.panel.wire(Lead::Blower, None).unwrap();
    wait(&mut game, 4.0);
    assert_eq!(game.rover.drive.fan(), 0.0);
}

#[test]
fn things_on_one_switch_go_together_and_it_never_disagrees_with_them() {
    let mut game = with_blower();
    game.panel.wire(Lead::Volts, None).unwrap();
    for lead in [Lead::Boost, Lead::Blower] {
        game.panel.wire(lead, Some(1)).unwrap();
    }
    assert!(game.flip_switch(1));
    assert!(game.rover.drive.mode == DriveMode::Boost && game.panel.blower && game.switch_on(1) == Some(true));
    // Boost taken off by its own key: the switch is no longer up, and the
    // next throw brings it back.
    game.rover.drive.mode = DriveMode::Normal;
    assert_eq!(game.switch_on(1), Some(false));
    assert!(game.flip_switch(1) && game.rover.drive.mode == DriveMode::Boost && game.panel.blower);
    assert!(game.flip_switch(1) && game.rover.drive.mode == DriveMode::Normal && !game.panel.blower);
    // A wire with nothing on the end of it is no switch.
    let mut bare = plain();
    bare.panel.wire(Lead::Volts, None).unwrap();
    bare.panel.wire(Lead::Blower, Some(1)).unwrap();
    assert!(bare.switch_on(1).is_none() && !bare.flip_switch(1));
}

#[test]
fn a_hole_takes_switches_or_one_meter() {
    let mut panel = Panel::default();
    assert!(panel.wire(Lead::Boost, Some(1)).is_err(), "there is a meter there");
    assert!(panel.wire(Lead::Watts, Some(0)).is_err(), "there is a switch there");
    panel.wire(Lead::Watts, Some(1)).unwrap();
    assert_eq!((panel.meter(1), panel.hole_of(Lead::Volts)), (Some(Lead::Watts), None), "one meter for another");
    panel.wire(Lead::Boost, Some(0)).unwrap();
    assert!(panel.wire(Lead::Crawl, Some(0)).is_err());
    assert_eq!(panel.holes[0], [Lead::Lamps, Lead::Boost]);
    assert!(panel.wire(Lead::Air, Some(9)).is_err());
}

#[test]
fn with_the_dusk_relay_off_the_lamps_wait_to_be_thrown() {
    let mut game = crate::new_game();
    game.clock = 23.0 * 3600.0;
    wait(&mut game, 0.5);
    assert!(game.lights_asked(), "dark, and the relay sees to it");
    game.set_dusk_relay(false);
    wait(&mut game, 0.5);
    assert!(!game.lights_asked() && !game.rover.lamps(game.light()).0);
    game.toggle_lights();
    wait(&mut game, 0.5);
    assert!(game.rover.lamps(game.light()).0, "still there to be thrown by hand");
    let mut later = crate::new_game();
    later.load(&game.save()).unwrap();
    wait(&mut later, 0.5);
    assert!(later.panel.no_dusk && later.lights_asked());
}

#[test]
fn the_wiring_is_done_at_a_post_and_kept() {
    let mut game = crate::new_game();
    wait(&mut game, 1.0);
    game.wire(Lead::Volts, None).unwrap();
    game.wire(Lead::Soft, Some(1)).unwrap();
    game.wire(Lead::Boost, Some(1)).unwrap();
    let mut later = crate::new_game();
    later.load(&game.save()).unwrap();
    assert_eq!(later.panel, game.panel);
    later.place_rover(Vec2::new(2700.0, 2330.0), 0.0);
    assert!(later.wire(Lead::Soft, None).is_err(), "there are no spanners out here");
}
