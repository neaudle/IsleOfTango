// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Firewood by the houses (`woodpiles.rs`): burnt, fetched, brought by rover,
//! and what a household does that has run out.

use crate::new_game;
use tango_core::cargo::{ItemKind, on_rack};
use tango_core::game::Game;
use tango_core::game::save::{resume, snapshot};
use tango_core::glam::{Quat, Vec3, Vec3Swizzles};
use tango_core::people::Doing;
use tango_core::rover::Controls;
use tango_core::woodpiles::Yard;

/// Everybody at home with plenty by the wall, and none of it lying about.
fn at_hour(hour: f64) -> Game {
    let mut game = new_game();
    game.force_sky(Some(tango_core::weather::Sky::FAIR));
    game.clock = (3.0 * 24.0 + hour) * 3600.0;
    game.woodpiles.piles.iter_mut().for_each(|p| p.wood = 4.0);
    game.gather();
    game.look_up();
    game
}

fn home_of(game: &Game, name: &str) -> (usize, Yard) {
    let house = game.people.iter().find(|p| p.name == name).unwrap().house.unwrap();
    let k = game.woodpiles.yards.iter().position(|y| y.house == house).expect("a house with a woodpile");
    (k, game.woodpiles.yards[k].clone())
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

#[test]
fn a_load_brought_to_a_cold_house_lights_its_fire() {
    let mut game = at_hour(18.0);
    let (k, yard) = home_of(&game, "Orla");
    game.woodpiles.piles[k].wood = 0.0;
    // Somebody has to be in for a fire: nobody is out at the evening one tonight.
    let round = game.hearth.site.as_ref().unwrap().rim;
    game.hearth.wood = 0.0;
    for it in game.items.iter_mut().filter(|it| it.kind == ItemKind::Driftwood && it.pos.distance(round) < 15.0) {
        let far = it.pos + Vec3::new(-60.0, 0.0, 0.0);
        it.stand(Vec3::new(far.x, game.world.height(far.x, far.z) + it.half.y, far.z), it.rot);
    }
    game.look_up();
    assert!(!game.lit.contains(&yard.house), "a fire with nothing on it");
    let door = game.people.iter().find(|p| p.name == "Orla").unwrap().door;
    // Pulled up in the street, past the foot of the steps.
    let ob = game.world.obstacles[yard.house];
    let out = (door - ob.centre.xz()).normalize();
    game.place_rover(door + out * 4.0, out.perp().x.atan2(-out.perp().y));
    let i = (0..game.items.len()).find(|&i| game.items[i].kind == ItemKind::Driftwood && !game.items[i].carried).unwrap();
    let (at, rot) = (on_rack(&game.rover, game.items[i].half), game.rover.rot);
    game.items[i].stand(at, rot);
    until(&mut game, 120.0, "lifted off and on the pile", |g| g.woodpiles.piles[k].wood > 0.9);
    until(&mut game, 60.0, "alight", |g| g.lit.contains(&yard.house));
    assert!(game.items[i].pos.y < -20.0, "burnt, and still lying there");
}

#[test]
fn what_a_claw_lets_go_of_over_a_pile_is_on_it_unless_it_is_full() {
    let mut game = at_hour(1.0);
    let (k, yard) = home_of(&game, "Orla");
    let wood: Vec<usize> = (0..game.items.len()).filter(|&i| game.items[i].kind == ItemKind::Driftwood && !game.items[i].carried).collect();
    game.woodpiles.piles[k].wood = 5.2;
    for (n, &i) in wood[..2].iter().enumerate() {
        game.items[i].stand(yard.onto.at + Vec3::Y * 0.15, yard.onto.lie * Quat::from_rotation_y(0.3));
        for _ in 0..40 {
            game.tick(&Controls::default(), 0.05);
        }
        assert_eq!(game.items[i].pos.y < -20.0, n == 0, "length {n} at {}", game.items[i].pos);
    }
}

#[test]
fn a_household_with_little_left_goes_to_the_shore_for_its_own() {
    let mut game = at_hour(9.0);
    let (k, yard) = home_of(&game, "Marit");
    game.woodpiles.piles[k].wood = 0.0;
    let theirs = |g: &Game| g.people.iter().any(|p| p.house == Some(yard.house) && p.doing == Doing::Carrying);
    until(&mut game, 200.0, "carrying one home", theirs);
    until(&mut game, 200.0, "home with it", |g| g.woodpiles.piles[k].wood > 0.8);
}

#[test]
fn nobody_sits_in_the_cold_with_a_warm_neighbour() {
    let mut game = at_hour(17.5);
    let (k, yard) = home_of(&game, "Orla");
    game.woodpiles.piles[k].wood = 0.0;
    // The evening fire is somewhere to go too. Not tonight.
    game.hearth.wood = 0.0;
    let strand = game.hearth.site.clone().unwrap();
    for i in 0..game.items.len() {
        if game.items[i].kind == ItemKind::Driftwood && !game.items[i].carried {
            let (at, rot) = strand.strand[i % strand.strand.len()];
            game.items[i].stand(at, rot);
        }
    }
    let who = game.people.iter().position(|p| p.name == "Orla").unwrap();
    until(&mut game, 200.0, "round at a neighbour's", |g| g.people[who].guest.is_some());
    let host = game.people[who].guest.unwrap();
    assert!(host != yard.house && game.lit.contains(&host));
    assert!(game.people.iter().any(|p| p.guest.is_none() && p.house == Some(host) && !p.outdoors()), "nobody was in");
    // Still there when the game is opened again.
    let mut game = resume(&snapshot(&game).unwrap()).unwrap();
    assert_eq!(game.people[who].guest, Some(host));
    // Something to burn turns up, and home they go to light it.
    game.woodpiles.piles[k].wood = 2.0;
    until(&mut game, 200.0, "home again", |g| g.lit.contains(&yard.house) && g.people[who].guest.is_none() && !g.people[who].outdoors());
    assert!(game.people[who].pos.xz().distance(game.people[who].door) < 12.0);
}

#[test]
fn there_is_somewhere_to_stand_at_every_woodpile() {
    let game = new_game();
    assert!(game.woodpiles.yards.len() > 20, "{}", game.woodpiles.yards.len());
    for yard in game.woodpiles.yards.iter() {
        let p = game.people.iter().find(|p| p.house == Some(yard.house)).unwrap();
        assert!(p.can_stand(&game.world, yard.onto.stand), "nowhere for {} to stand at {}", p.name, yard.onto.stand);
        let up = yard.onto.at.y - game.world.height(yard.onto.stand.x, yard.onto.stand.y);
        assert!((0.3..1.9).contains(&up), "the top of {}'s is {up} m up", p.name);
    }
}
