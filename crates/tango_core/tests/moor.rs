// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Hagg End, over the sound, and the peat it burns.

use crate::new_game;
use tango_core::cargo::{ItemKind, on_rack};
use tango_core::game::Game;
use tango_core::game::save::{resume, snapshot};
use tango_core::glam::Vec3Swizzles;
use tango_core::island::{moor, sound, tagged};
use tango_core::peat::{SODDEN, burns, slot, uncut, wet};
use tango_core::people::{Act, Doing};
use tango_core::rover::Controls;
use tango_core::weather::Sky;

fn at_hour(hour: f64) -> Game {
    let mut game = new_game();
    game.force_sky(Some(Sky::FAIR));
    game.clock = (3.0 * 24.0 + hour) * 3600.0;
    game.woodpiles.piles.iter_mut().for_each(|p| p.wood = 4.0);
    game.supper.larders.iter_mut().for_each(|kg| *kg = 5.0);
    game.gather();
    game.look_up();
    game
}

fn yard(game: &Game, name: &str) -> usize {
    let house = game.people.iter().find(|p| p.name == name).unwrap().house;
    game.woodpiles.yards.iter().position(|y| Some(y.house) == house).expect("a stack by the wall")
}

fn run(game: &mut Game, seconds: f32) {
    for _ in 0..(seconds * 20.0) as usize {
        game.tick(&Controls::default(), 0.05);
    }
}

fn until(game: &mut Game, most: f32, what: &str, so: impl Fn(&Game) -> bool) {
    for _ in 0..(most * 2.0) as usize {
        if so(game) {
            return;
        }
        run(game, 0.5);
    }
    let there: Vec<_> = game.people.iter().filter(|p| p.outdoors() && p.door.y > sound::SHORE).map(|p| (p.name, p.doing, p.at())).collect();
    panic!("not {what} after {most} s: {there:?}");
}

#[test]
fn every_house_has_a_stack_and_somebody_in_it() {
    let game = new_game();
    let there: Vec<_> = game.woodpiles.yards.iter().filter(|y| y.peat).collect();
    assert_eq!(there.len(), 6);
    for y in there {
        assert!(!game.house_name(y.house).is_empty());
    }
    let far = moor::BANK.0;
    assert!(game.world.dry(far.x, far.y));
    for p in game.people.iter().filter(|p| p.door.y > sound::SHORE) {
        assert!(p.house.is_some() && p.door.distance(far) < 200.0, "{} at {}", p.name, p.door);
    }
}

#[test]
fn whoever_runs_low_cuts_a_load_and_takes_a_dry_one_home() {
    let mut game = at_hour(10.0);
    let k = yard(&game, "Haldis");
    game.woodpiles.piles[k].wood = 0.0;
    let lying = |g: &Game| g.items.iter().filter(|it| it.kind == ItemKind::Peat && !it.carried).count();
    let before = lying(&game);
    until(&mut game, 200.0, "at the bank", |g| g.people.iter().any(|p| p.name == "Haldis" && p.doing == Doing::At(Act::Cut)));
    // Half way through one is where it is picked up again.
    let mut game = resume(&snapshot(&game).unwrap()).unwrap();
    until(&mut game, 60.0, "one more cut", |g| lying(g) > before);
    let newest = game.items.iter().filter(|it| it.kind == ItemKind::Peat && !it.carried).max_by(|a, b| a.mass.total_cmp(&b.mass)).unwrap();
    assert!(newest.mass > SODDEN * 0.97 && !burns(newest));
    until(&mut game, 240.0, "home with a dry one", |g| g.woodpiles.piles[k].wood > 0.8);
}

/// All that water is weight, wherever it is lying.
#[test]
fn peat_dries_in_the_wind_and_not_in_the_rain() {
    let mut game = at_hour(1.0);
    let i = game.items.iter().position(uncut).unwrap();
    let at = slot(9);
    let lies = tango_core::cargo::Item::on_ground(ItemKind::Peat, &game.world, at.x, at.y, 0.0);
    let it = &mut game.items[i];
    it.stand(lies.pos, lies.rot);
    (it.carried, it.mass) = (false, SODDEN * 0.8);
    let start = wet(&game.items[i]);
    run(&mut game, 90.0);
    let aired = wet(&game.items[i]);
    assert!(aired < start - 0.01, "{start} {aired}");
    game.force_sky(Some(Sky { rain: 0.8, ..Sky::FAIR }));
    run(&mut game, 90.0);
    assert!(wet(&game.items[i]) > aired, "dried in the rain");
}

/// It is as good as driftwood on the far side of the water, and wood is as good as peat on this one.
#[test]
fn a_stove_takes_either() {
    let mut game = at_hour(18.0);
    for (name, tag) in [("Orla", "peat-a"), ("Tormod", "drift-c")] {
        let k = yard(&game, name);
        game.woodpiles.piles[k].wood = 0.0;
        let stand = game.woodpiles.yards[k].onto.stand;
        let door = game.people.iter().find(|p| p.name == name).unwrap().door;
        game.place_rover(door + (door - stand).normalize() * 2.0 + (door - game.world.obstacles[game.woodpiles.yards[k].house].centre.xz()).normalize() * 3.0, 0.0);
        let i = tagged(&game.items, tag).unwrap();
        let (at, rot) = (on_rack(&game.rover, game.items[i].half), game.rover.rot);
        game.items[i].stand(at, rot);
        until(&mut game, 150.0, "on the pile", |g| g.woodpiles.piles[k].wood > 0.8);
    }
}

/// A rover at the door that could swim over reminds them of who lives there.
#[test]
fn floats_make_neighbours_of_both_islands() {
    let send = |floats: bool| {
        let mut game = at_hour(11.0);
        if floats {
            let it = tagged(&game.items, "floats").unwrap();
            game.fit(it);
        }
        // Only one house anywhere has nothing in, and it is over the sound.
        let bare = game.people.iter().find(|p| p.name == "Stellan").unwrap().house.unwrap();
        let k = game.supper.kitchens.iter().position(|q| q.house == bare).unwrap();
        // None of the neighbours there has any to spare.
        for (q, kitchen) in game.supper.kitchens.clone().iter().enumerate().filter(|(_, q)| q.door.y > sound::SHORE) {
            game.supper.larders[q] = kitchen.eats;
        }
        game.supper.larders[k] = 0.0;
        game.gifts.bare.push((bare, ItemKind::Fish, game.clock - 9.0 * 3600.0));
        let from = game.people.iter().find(|p| p.name == "Toma").unwrap().house.unwrap();
        let step = game.world.obstacles[from];
        let plot = *game.world.plot_of(&step).unwrap();
        let out = (plot.gate() - plot.centre).normalize();
        game.place_rover(plot.gate() + out * 1.8, tango_core::people::heading_to(out.perp()));
        let q = game.supper.kitchens.iter().position(|q| q.house == from).unwrap();
        game.supper.larders[q] = 9.0;
        run(&mut game, 40.0);
        game.gifts.all.iter().any(|g| g.to == bare && game.world.obstacles[g.from].centre.z < sound::SHORE)
    };
    assert!(send(true), "nobody thought of them");
    assert!(!send(false), "sent over the sea with nothing to take it");
}

/// Two days on their own, with weather: they keep warm, and nobody tries to walk to Tango.
#[test]
fn they_keep_themselves_and_keep_to_themselves() {
    let mut game = new_game();
    let theirs = |g: &Game| g.woodpiles.yards.iter().zip(&g.woodpiles.piles).filter(|(y, _)| y.peat).map(|(_, p)| p.wood).collect::<Vec<_>>();
    let mut cut = false;
    for _ in 0..36 {
        run(&mut game, 60.0);
        cut |= !game.peats.out.is_empty();
        for p in game.people.iter() {
            assert!(moor::same_shore(p.at(), p.door), "{} has got to {}", p.name, p.at());
            let bound = p.drawn.is_none_or(|d| moor::same_shore(d.at, p.door));
            assert!(bound, "{} is off to {:?}", p.name, p.drawn);
        }
    }
    assert!(cut, "nobody went near the moss");
    let left = theirs(&game);
    println!("{left:?}, {} standing out", game.items.iter().filter(|it| it.kind == ItemKind::Peat && !it.carried).count());
    assert!(left.iter().filter(|w| **w > 0.0).count() >= 3, "{left:?}");
}
