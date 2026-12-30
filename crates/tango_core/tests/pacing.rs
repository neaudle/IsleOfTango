// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Even motion on any display. The physics takes 240 steps a second and a
//! screen shows 60, 75, 144 or whatever it likes, with a little jitter, so
//! a frame holds a different number of steps from the one before. What is
//! drawn has to cover the same ground every frame all the same.

use std::sync::Arc;
use tango_core::cargo::{self, Item, ItemKind};
use tango_core::game::Game;
use tango_core::glam::{Vec2, Vec3};
use tango_core::rover::Controls;
use tango_core::world::{Surface, World};

const GO: Controls = Controls { throttle: 1.0, steer: 0.0, handbrake: false, surge: false };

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
    let (half, _) = ItemKind::StockSprings.build();
    let pos = cargo::rack_centre(&game.rover) + game.rover.up() * (half.y + 0.01);
    game.items.push(Item::at(ItemKind::StockSprings, pos, game.rover.rot));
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
