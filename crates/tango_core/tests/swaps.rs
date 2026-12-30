// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Swaps (`swaps.rs`): what is on a crate, what the slate behind it asks for,
//! and what bringing that does.

use crate::new_game;
use tango_core::cargo::{ItemKind, rack_centre};
use tango_core::chompy::{Task, would_balk};
use tango_core::game::Game;
use tango_core::game::save::{resume, snapshot};
use tango_core::glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use tango_core::island::{self, tagged};
use tango_core::rover::Controls;
use tango_core::rover::parts::in_slot;
use tango_core::swaps::SWAPS;
use tango_core::trailer::Trailer;
use tango_core::world::Look;

fn wait(game: &mut Game, seconds: f32) {
    for _ in 0..(seconds * 20.0) as usize {
        game.tick(&Controls::default(), 0.05);
    }
}

/// Mid morning on a dry day.
fn morning() -> Game {
    let mut game = new_game();
    game.force_sky(Some(tango_core::weather::Sky::FAIR));
    game.clock = (3.0 * 24.0 + 10.0) * 3600.0;
    game.gather();
    game
}

/// The rover stood by a crate, on the road side of it.
fn drive_up(game: &mut Game, n: usize, off: f32) {
    let site = game.swaps.sites[n].clone();
    let out = (site.turn * Vec3::Z).xz();
    game.place_rover(site.top.xz() + out * off, (-out.x).atan2(out.y));
}

/// So many of a kind that nobody has a use for just now, on the rover.
fn load(game: &mut Game, kind: ItemKind, count: usize) -> Vec<usize> {
    let loose: Vec<usize> = (0..game.items.len()).filter(|&i| game.items[i].kind == kind && !game.items[i].carried && !game.swaps.minds(i) && !game.on_trailer(i)).take(count).collect();
    assert_eq!(loose.len(), count, "not enough {kind:?} lying about");
    for (k, &i) in loose.iter().enumerate() {
        let up = Vec3::Y * (game.items[i].half.y * (1.0 + 2.0 * k as f32) + 0.01);
        let turn = if kind == ItemKind::Plank { Quat::from_rotation_y(std::f32::consts::FRAC_PI_2) } else { Quat::IDENTITY };
        let (at, rot) = (rack_centre(&game.rover) + game.rover.rot * up, game.rover.rot * turn);
        game.items[i].stand(at, rot);
    }
    loose
}

#[test]
fn every_crate_stands_off_the_road_where_a_rover_can_get_at_it() {
    let game = new_game();
    assert_eq!(game.swaps.sites.len(), SWAPS.len(), "a house has no room for its crate");
    for site in game.swaps.sites.iter() {
        let (offer, at) = (site.offer(), site.top.xz());
        let road = game.world.roads.iter().flat_map(|r| r.pts.iter().map(move |p| p.xz().distance(at) - r.half_width)).fold(f32::MAX, f32::min);
        assert!((0.3..5.0).contains(&road), "{} is {road} m off the road", offer.house);
        let part = &game.items[tagged(&game.items, offer.tag).unwrap()];
        assert!(part.carried && part.pos.distance(site.top) < 0.3, "the {} is not on its crate", offer.tag);
    }
}

#[test]
fn a_part_can_be_had_off_its_crate_once_the_slate_is_clean_and_changes_the_rover() {
    let mut game = morning();
    let own = game.rover.spec.pull;
    for (n, offer) in SWAPS.iter().enumerate() {
        let part = tagged(&game.items, offer.tag).unwrap();
        drive_up(&mut game, n, 6.5);
        wait(&mut game, 0.5);
        assert!(game.items[part].carried, "{} is anybody's", offer.tag);
        // Whatever it asks for turns up beside the crate, however it got there.
        let mut used = Vec::new();
        for (k, &kind) in offer.wants.iter().enumerate() {
            let mut hours = 0;
            let i = loop {
                let fit = |&i: &usize| !used.contains(&i) && game.items[i].kind == kind && !game.items[i].carried && !game.swaps.minds(i);
                if let Some(i) = (0..game.items.len()).find(fit) {
                    break i;
                }
                // The patch has none to spare just now.
                assert!(hours < 24, "no {kind:?} for {} all day", offer.house);
                hours += 1;
                game.clock += 3600.0;
                wait(&mut game, 30.0);
            };
            used.push(i);
            let site = &game.swaps.sites[n];
            let at = site.top.xz() + (site.turn * Vec3::new(0.6 * k as f32 - 0.6, 0.0, 1.0)).xz();
            let laid = tango_core::cargo::Item::on_ground(kind, &game.world, at.x, at.y, 0.0);
            game.items[i].stand(laid.pos, laid.rot);
        }
        // Nobody comes out for it at night.
        if !(8.0..18.0).contains(&(game.clock / 3600.0 % 24.0)) {
            game.clock = ((game.clock / 3600.0 - 10.0) / 24.0).ceil() * 24.0 * 3600.0 + 10.0 * 3600.0;
        }
        let mut waited = 0.0;
        while game.swaps.all[n].done.is_none() {
            wait(&mut game, 1.0);
            waited += 1.0;
            let lie = || game.items.iter().enumerate().filter(|(_, it)| it.pos.distance(game.swaps.sites[n].top) < 6.0).map(|(i, it)| (i, it.kind, it.pos, it.vel, it.carried)).collect::<Vec<_>>();
            let out = || game.people.iter().filter(|p| p.at().distance(game.swaps.sites[n].top.xz()) < 15.0 && p.outdoors()).map(|p| (p.name, p.doing, p.at(), p.carrying)).collect::<Vec<_>>();
            assert!(waited < 150.0, "{} at {} at hour {:.1} still wants {:?}: {:?} {:?}", offer.house,game.swaps.sites[n].top, game.clock / 3600.0 % 24.0, game.swaps.all[n], lie(), out());
        }
        // Drive up to it and have it off there.
        let near: Vec<_> = [0.8, 0.9, 1.0].into_iter().map(|off| {
            drive_up(&mut game, n, off);
            wait(&mut game, 1.0);
            let balk = would_balk(&game.arm, &game.world, &game.rover, &game.items, part);
            if game.arm.held.is_none() {
                game.arm.chompy.start(Task::Fetch(part));
                wait(&mut game, 2.5);
            }
            (off, balk, game.arm.held.is_some_and(|h| h.item == part))
        }).collect();
        assert!(near.iter().any(|t| t.2), "{} cannot be had: {near:?}, it is at {}", offer.tag, game.items[part].pos);
        // And on it goes, back at the depot.
        game.place_rover(island::START, island::START_HEADING);
        wait(&mut game, 1.0);
        assert!(game.could_fit(part));
        let old = game.fit(part).expect("it goes where another was");
        let aside = tango_core::cargo::Item::on_ground(game.items[old].kind, &game.world, island::START.x - 4.0, island::START.y, 0.0);
        game.items[old].stand(aside.pos, aside.rot);
        wait(&mut game, 1.0);
        assert_eq!(in_slot(&game.items, offer.part.slot().unwrap()), Some(part));
        assert!(game.rover.grounded_wheels() == 4 && !game.rover.tipped());
    }
    assert!(game.rover.spec.pull > own);
    assert_eq!(game.rover.spec.balance.y, tango_core::rover::RoverSpec::runabout().balance.y - 0.03);
}

#[test]
fn neighbours_unload_the_trailer_and_the_first_swap_is_done_with_what_is_on_it() {
    let mut game = morning();
    // Left standing by the crate with its six lengths still on.
    let site = game.swaps.sites[0].clone();
    let (out, along) = ((site.turn * Vec3::Z).xz(), (site.turn * Vec3::X).xz());
    let old = game.trailer.as_ref().unwrap().body.clone();
    let on: Vec<usize> = (0..game.items.len()).filter(|&i| game.on_trailer(i)).collect();
    let mut trailer = Trailer::parked(&game.world, site.top.xz() + out * 2.6, along.x.atan2(-along.y));
    trailer.taken = true;
    let turn = trailer.body.rot * old.rot.inverse();
    for &i in &on {
        let it = &game.items[i];
        let (at, rot) = (trailer.body.pos + turn * (it.pos - old.pos), turn * it.rot);
        game.items[i].stand(at, rot);
    }
    game.trailer = Some(trailer);
    wait(&mut game, 90.0);
    assert!(game.swaps.all[0].done.is_some(), "{:?}", game.swaps.all[0]);
    assert_eq!(on.iter().filter(|&&i| game.swaps.minds(i)).count(), 2, "it took more than it asked for");
}

#[test]
fn half_a_load_is_remembered_and_driving_off_with_it_is_nobodys_loss() {
    let mut game = morning();
    let (n, _) = SWAPS.iter().enumerate().find(|s| s.1.tag == "torque-motor").unwrap();
    drive_up(&mut game, n, 2.4);
    let wood = load(&mut game, ItemKind::Driftwood, 1)[0];
    let mut waited = 0;
    while !game.swaps.minds(wood) {
        wait(&mut game, 0.5);
        waited += 1;
        assert!(waited < 60, "nobody came out");
    }
    // Away before anybody has their hands on it.
    game.place_rover(game.rover.pos.xz() + Vec2::new(30.0, 0.0), 0.0);
    let at = rack_centre(&game.rover) + Vec3::Y * 0.1;
    if !game.items[wood].carried {
        game.items[wood].stand(at, game.rover.rot);
        game.rover.vel = game.rover.forward();
        game.items[wood].vel = game.rover.vel;
        wait(&mut game, 0.3);
    }
    drive_up(&mut game, n, 2.4);
    let at = rack_centre(&game.rover) + Vec3::Y * 0.1;
    game.items[wood].stand(at, game.rover.rot);
    wait(&mut game, 60.0);
    assert_eq!(game.swaps.all[n].left(), 1);
    let again = resume(&snapshot(&game).unwrap()).unwrap();
    assert_eq!(again.swaps.all[n].left(), 1);
    assert!(again.swaps.minds(wood) && again.items[wood].carried, "it is not on the stack");
}

#[test]
fn a_slate_goes_on_the_map_once_it_has_been_near_enough_to_read() {
    let mut game = new_game();
    let far = SWAPS.len() - 1;
    assert!(!game.atlas.read(far));
    drive_up(&mut game, far, 5.0);
    game.atlas.look(&game.world, &game.rover);
    assert!(game.atlas.read(far));
    assert_eq!(game.world.obstacles.iter().filter(|o| o.look == Look::Swap).count(), SWAPS.len());
}
