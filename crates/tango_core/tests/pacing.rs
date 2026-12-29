// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Even motion on any display. The physics takes 240 steps a second and a
//! screen shows 60, 75, 144 or whatever it likes, with a little jitter, so
//! a frame holds a different number of steps from the one before. What is
//! drawn has to cover the same ground every frame all the same.

use std::f32::consts::FRAC_PI_2;
use std::sync::Arc;
use tango_core::cargo::{self, Item, ItemKind};
use tango_core::game::Game;
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::island;
use tango_core::rover::Controls;
use tango_core::world::{Surface, World};

const GO: Controls = Controls { throttle: 1.0, steer: 0.0, handbrake: false, right: false, reach: 0.0, wrist: 0.0 };

fn bench() -> Game {
    Game::in_world(Arc::new(World::bench(Surface::Asphalt, 0.0, 0.0)), Vec2::new(1000.0, 1000.0), 0.0)
}

/// Frame times of a display at `hz`, each a little early or late.
fn frames(hz: f32, seconds: f32) -> impl Iterator<Item = f32> {
    (0..(seconds * hz) as usize).map(move |i| (1.0 + 0.08 * ((i * 37 % 11) as f32 / 5.0 - 1.0)) / hz)
}

/// The largest share by which one frame's travel differs from what the
/// speed and the frame time call for, for the steps and for what is drawn.
fn unevenness(game: &mut Game, hz: f32) -> (f32, f32) {
    let (mut raw, mut shown): (f32, f32) = (0.0, 0.0);
    for dt in frames(hz, 1.5) {
        let before = (game.rover.pos, game.shown_rover().0);
        game.tick(&GO, dt);
        let due = game.rover.vel.length() * dt;
        raw = raw.max((game.rover.pos.distance(before.0) - due).abs() / due);
        shown = shown.max((game.shown_rover().0.distance(before.1) - due).abs() / due);
    }
    (raw, shown)
}

#[test]
fn waiting_in_slices_keeps_the_same_island_and_fractional_frame() {
    use tango_core::{game::TIME_RATE, rover::STEP};

    let hands = Controls::default();
    let settle = || {
        let mut game = crate::new_game();
        for _ in 0..240 {
            game.tick(&hands, STEP);
        }
        // A binary fraction that survives adding and subtracting STEP exactly.
        game.tick(&hands, 1.0 / 1024.0);
        assert!(game.parked());
        game
    };
    let mut ordinary = settle();
    let mut waiting = settle();
    let end = waiting.clock + 59.97;
    let lead = waiting.lead();
    while ordinary.clock < end {
        ordinary.tick(&hands, STEP);
    }
    let mut steps = 0;
    while waiting.wait_parked(&hands, end, |_| {
        steps += 1;
        steps % 71 == 0
    }).is_some() {}
    assert!((0.0..STEP as f64 * TIME_RATE).contains(&(waiting.clock - end)));
    assert_eq!(waiting.lead(), lead);
    assert_eq!(waiting.clock, ordinary.clock);
    // The entire saved state includes residents, cargo, the ferry and log.
    assert!(waiting.save() == ordinary.save());
}

#[test]
fn a_cruising_rover_is_drawn_covering_even_ground_at_any_frame_rate() {
    for hz in [50.0, 60.0, 75.0, 144.0, 165.0] {
        let mut game = bench();
        for _ in 0..360 {
            game.tick(&GO, 1.0 / 60.0);
        }
        let (raw, shown) = unevenness(&mut game, hz);
        assert!(raw > 0.15, "{hz} Hz: the steps themselves land unevenly ({raw})");
        assert!(shown < 0.02, "{hz} Hz: drawn travel is uneven by {shown}");
    }
}

#[test]
fn cargo_on_the_rack_is_drawn_riding_with_the_rover() {
    let mut game = bench();
    let (half, _) = ItemKind::Parcel.build();
    let pos = cargo::rack_centre(&game.rover) + game.rover.up() * (half.y + 0.01);
    game.items.push(Item::at(ItemKind::Parcel, pos, game.rover.rot));
    let parcel = game.items.len() - 1;
    for _ in 0..360 {
        game.tick(&GO, 1.0 / 60.0);
    }
    assert!(game.aboard(parcel), "the parcel is still on the rack");
    let mut worst: f32 = 0.0;
    let mut last: Option<Vec3> = None;
    for dt in frames(144.0, 1.5) {
        game.tick(&GO, dt);
        let (rover, rot) = game.shown_rover();
        let it = &game.items[parcel];
        let seat = rot.inverse() * (game.shown(it.pos, it.vel) - rover);
        if let Some(last) = last {
            worst = worst.max(seat.distance(last));
        }
        last = Some(seat);
    }
    assert!(worst < 0.0015, "the parcel shifts {worst} m against the lid between frames");
}

#[test]
fn the_ferry_and_its_riders_are_drawn_crossing_evenly() {
    let mut game = Game::in_world(crate::shared_island(), island::START, 0.0);
    game.bot = None;
    let world = game.world.clone();
    let deck = world.deck.as_ref().unwrap();
    // Mid-channel on the first sailing of day 5.
    game.clock = 5.0 * 86_400.0 + 6.0 * 3600.0 + 30.0 * 60.0;
    game.sail();
    game.place_rover(deck.centre(), FRAC_PI_2);
    for _ in 0..120 {
        game.tick(&Controls::default(), 1.0 / 60.0);
    }
    assert!(game.on_ferry() && game.ferry.way > 0.99);
    let speed = game.ferry.velocity(deck).length();
    assert!(speed > 2.0, "the ferry is under way at {speed} m/s");
    let hull = |g: &Game| {
        let c = deck.centre();
        g.shown(Vec3::new(c.x, deck.height, c.y), Vec3::ZERO)
    };
    let (mut uneven, mut slid): (f32, f32) = (0.0, 0.0);
    let mut last: Option<(Vec3, Vec3)> = None;
    for dt in frames(144.0, 1.5) {
        game.tick(&Controls::default(), dt);
        let (deck_at, rover) = (hull(&game), game.shown_rover().0);
        if let Some((deck_was, rover_was)) = last {
            uneven = uneven.max((deck_at.distance(deck_was) - speed * dt).abs() / (speed * dt));
            slid = slid.max(((rover - deck_at) - (rover_was - deck_was)).xz().length());
        }
        last = Some((deck_at, rover));
    }
    assert!(uneven < 0.02, "the hull is drawn moving unevenly by {uneven}");
    assert!(slid < 0.001, "the rover slides {slid} m about the deck between frames");
}
