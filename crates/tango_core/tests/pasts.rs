// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What there is to find out about somebody or a house (`pasts.rs`).

use crate::new_game;
use super::save::resume;
use tango_core::cargo::ItemKind;
use tango_core::game::Game;
use tango_core::game::save::snapshot;
use tango_core::glam::{Quat, Vec3, Vec3Swizzles};
use tango_core::pasts::{Event, Hand, Whereabouts};
use tango_core::people::news::Deed;
use tango_core::rover::Controls;

fn wait(game: &mut Game, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&Controls::default(), 1.0 / 60.0);
    }
}

/// Mid morning on a dry day, with nobody off picking.
fn morning() -> Game {
    let mut game = new_game();
    game.force_sky(Some(tango_core::weather::Sky::FAIR));
    game.clock = 5.0 * 86_400.0 + 10.0 * 3600.0;
    game.berries.baskets.clear();
    game.gather();
    game
}

#[test]
fn nobody_is_told_the_name_of_a_place_they_have_not_found() {
    let mut game = morning();
    let here = game.rover.pos.xz();
    let far = game.world.places.iter().max_by(|a, b| a.pos.distance(here).total_cmp(&b.pos.distance(here))).unwrap();
    let (at, name) = (far.pos, far.name);
    assert!(!game.atlas.knows(name), "{name} is known from the start");
    let named = |w| matches!(w, Whereabouts::Place(n) if n == name);
    assert!(!named(game.whereabouts(at)));
    game.place_rover(at, 0.0);
    let (world, rover) = (game.world.clone(), game.rover.clone());
    game.atlas.look(&world, &rover);
    assert!(named(game.whereabouts(at)) || matches!(game.whereabouts(at), Whereabouts::House(_)));
}

#[test]
fn a_house_remembers_the_fish_the_rover_brought_it() {
    let mut game = morning();
    let kitchen = game.supper.kitchens[0].clone();
    let plot = *game.world.plots.all.iter().find(|p| p.centre.distance(game.world.obstacles[kitchen.house].centre.xz()) < 0.5).unwrap();
    // Nobody thanks a rover they cannot see.
    game.place_rover(plot.gate() + (plot.gate() - plot.centre).normalize() * 2.5, 0.0);
    let at = kitchen.door + (plot.gate() - kitchen.door).normalize() * 2.0;
    let high = game.world.height(at.x, at.y);
    let i = game.items.iter().position(|it| it.kind == ItemKind::Fish).unwrap();
    let it = &mut game.items[i];
    (it.half, it.mass, it.carried, it.favour) = (tango_core::fishing::sized(2.0), 2.0, false, f32::MAX);
    it.stand(Vec3::new(at.x, high + it.half.y, at.y), Quat::IDENTITY);

    let theirs = |g: &Game, by: Hand| matches!(by, Hand::Person(who) if g.people[who].house == Some(kitchen.house));
    let taken = |g: &Game| g.pasts.of_house(kitchen.house).iter().any(|p| p.event == Event::TakenIn { kind: ItemKind::Fish } && theirs(g, p.by));
    let helped = |g: &Game| g.pasts.of_house(kitchen.house).iter().any(|p| p.event == Event::Did(Deed::Helped));
    for _ in 0..120 {
        wait(&mut game, 1.0);
        if taken(&game) && helped(&game) {
            break;
        }
    }
    assert!(taken(&game) && helped(&game), "{:?}", game.pasts.of_house(kitchen.house));

    // And it is all still there on another day.
    let again = resume(&snapshot(&game).unwrap()).unwrap();
    assert!(taken(&again) && helped(&again));

    // A street edit turns this house around. The delivery remains in its history.
    let house = kitchen.house;
    assert!(!game.house_name(house).is_empty());
    std::sync::Arc::make_mut(&mut game.world).obstacles[house].yaw += 1.0;
    let (moved, exact) = super::save::reopen(&snapshot(&game).unwrap()).unwrap();
    assert!(!exact);
    assert_eq!(moved.pasts.of_house(house), game.pasts.of_house(house));
    assert!(taken(&moved) && helped(&moved));
}
