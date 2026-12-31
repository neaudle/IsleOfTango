// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Fish, and who takes them in (`supper.rs`). Catching them is with the boat (`boats.rs`).

use crate::new_game;
use tango_core::cargo::{Item, ItemKind, on_rack};
use tango_core::fishing::sized;
use tango_core::game::Game;
use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::pasts::Event;
use tango_core::people::news::Deed;
use tango_core::rover::Controls;

/// Everybody at home, and the weather holding.
fn at_hour(hour: f64) -> Game {
    let mut game = new_game();
    game.place_rover(Vec2::new(2300.0, 2300.0), 0.0);
    game.force_sky(Some(tango_core::weather::Sky::FAIR));
    game.clock = (3.0 * 24.0 + hour) * 3600.0;
    game.gather();
    game.look_up();
    game
}

fn kitchen_of(game: &Game, name: &str) -> usize {
    let house = game.people.iter().find(|p| p.name == name).unwrap().house;
    game.supper.kitchens.iter().position(|k| Some(k.house) == house).unwrap()
}

/// Whether a fish has gone in at this house.
fn took_in(game: &Game, house: usize) -> bool {
    game.pasts.of_house(house).iter().any(|p| p.event == Event::TakenIn { kind: ItemKind::Fish })
}

fn until(game: &mut Game, most: f32, what: &str, so: impl Fn(&Game) -> bool) {
    for _ in 0..(most * 2.0) as usize {
        if so(game) {
            return;
        }
        for _ in 0..10 {
            game.tick(&Controls::default(), 0.05);
        }
    }
    let busy: Vec<_> = game.people.iter().filter(|p| p.outdoors()).map(|p| (p.name, p.doing, p.at())).collect();
    panic!("not {what} after {most} s: {busy:?}");
}

/// A fish that nobody has caught, on the rover's rack.
fn load(game: &mut Game, kg: f32) -> usize {
    let i = game.items.iter().position(|it| it.kind == ItemKind::Fish).unwrap();
    let it = &mut game.items[i];
    (it.half, it.mass, it.carried) = (sized(kg), kg, false);
    let (at, rot) = (on_rack(&game.rover, game.items[i].half), game.rover.rot);
    game.items[i].stand(at, rot);
    i
}

#[test]
fn a_fish_brought_to_any_door_is_taken_in_and_the_rover_is_thanked() {
    let mut game = at_hour(15.0);
    let k = kitchen_of(&game, "Orla");
    let kitchen = game.supper.kitchens[k].clone();
    let ob = &game.world.obstacles[kitchen.house];
    let out = (kitchen.door - ob.centre.xz()).normalize();
    game.place_rover(kitchen.door + out * 4.0, out.perp().x.atan2(-out.perp().y));
    let i = load(&mut game, 5.0);
    until(&mut game, 120.0, "taken in", |g| took_in(g, kitchen.house));
    assert!(game.items[i].pos.y < -20.0, "eaten, and still lying there");
    assert_eq!(game.supper.pots[&kitchen.house].seats(), 4, "supper, and enough for company");
    let thanked = |g: &Game| g.people.iter().any(|p| p.house == Some(kitchen.house) && p.news.iter().any(|n| n.deed == Deed::Helped));
    assert!(thanked(&game));
}

#[test]
fn a_fish_dropped_in_the_sea_is_another_to_catch() {
    let mut game = at_hour(12.0);
    let i = load(&mut game, 3.0);
    game.items[i].stand(tango_core::glam::Vec3::new(2700.0, -4.0, 2600.0), Default::default());
    until(&mut game, 20.0, "gone", |g| g.items[i].pos.y < -20.0);
    assert!(game.items[i].carried);
}

/// The size of one follows from its weight, and Chompy can manage a middling one.
#[test]
fn a_middling_fish_is_no_trouble_to_a_claw() {
    let mut game = at_hour(12.0);
    game.place_rover(Vec2::new(2585.0, 2275.0), 0.0);
    let at = game.rover.pos + game.rover.forward() * 0.75;
    let i = game.items.iter().position(|it| it.kind == ItemKind::Fish).unwrap();
    let mut fish = Item::on_ground(ItemKind::Fish, &game.world, at.x, at.z, 1.2);
    fish.tag = game.items[i].tag.clone();
    game.items[i] = fish;
    for _ in 0..40 {
        game.tick(&Controls::default(), 0.05);
    }
    assert_eq!(tango_core::chompy::would_balk(&game.arm, &game.world, &game.rover, &game.items, i), None);
    assert!(sized(8.0).z < 0.5 && sized(1.4).z > 0.2);
}
