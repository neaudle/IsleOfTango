// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The driver's own parts on the rack, the same at either workshop.

use tango_core::cargo::Item;
use tango_core::frame::Frame;
use tango_core::game::{Game, shelves};
use tango_core::glam::{Quat, Vec3, Vec3Swizzles};
use tango_core::island;
use tango_core::kit::{Fitting, Spot};
use tango_core::people::heading_to;
use tango_core::rover::Controls;
use tango_core::world::halls::RACK_LONG;

fn run(game: &mut Game, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&Controls::default(), 1.0 / 60.0);
    }
}

fn go_to(game: &mut Game, hall: usize) {
    let hall = game.world.plots.halls[hall];
    game.place_rover(hall.centre, heading_to(hall.door() - hall.centre));
    run(game, 1.5);
    assert!(game.at_post() && game.at_welder());
}

fn tagged(game: &Game, tag: &str) -> usize {
    island::tagged(&game.items, tag).unwrap()
}

/// Standing still on the rack in that hall.
fn racked(game: &Game, i: usize, hall: usize) -> bool {
    let hall = &game.world.plots.halls[hall];
    let it = &game.items[i];
    let on = hall.rack().iter().any(|(at, half)| {
        let q = hall.local(it.pos.xz());
        let foot = it.pos.y - it.half.y - hall.floor - at.y - half.y;
        (q.x - at.x).abs() < half.x && (q.y - at.z).abs() < half.z && foot.abs() < 0.02
    });
    on && game.on_shelf(i) && (it.rot * Vec3::Y).y > 0.99
}

#[test]
fn every_part_has_room_on_the_rack_and_none_shares_it() {
    let game = crate::new_game();
    let all = shelves::places(&game.items);
    assert!(all.len() > 20);
    let deep = game.world.plots.halls[0].rack().map(|(_, half)| half.x);
    for (n, &(i, step, along)) in all.iter().enumerate() {
        let it = &game.items[i];
        assert!(along.abs() + it.half.x < RACK_LONG, "{} hangs off the end, at {along}", it.tag);
        assert!(it.half.z < deep[step], "{} is too deep for its step", it.tag);
        for &(k, other, there) in &all[..n] {
            assert!(step != other || (along - there).abs() > it.half.x + game.items[k].half.x, "{} and {}", it.tag, game.items[k].tag);
        }
    }
}

#[test]
fn what_comes_off_at_one_workshop_goes_back_on_at_the_other() {
    let mut game = crate::new_game();
    go_to(&mut game, 0);
    let parts = ["kit-lamps", "kit-rack", "kit-crane"].map(|t| tagged(&game, t));
    for i in parts {
        game.bench_put(i, Spot::Ground).unwrap();
    }
    run(&mut game, 3.0);
    for i in parts {
        assert!(racked(&game, i, 0), "{} is at {}", game.items[i].tag, game.items[i].pos);
    }
    // Across a save, and across the water.
    let mut game = {
        let mut later = crate::new_game();
        later.load(&game.save()).unwrap();
        later
    };
    go_to(&mut game, 1);
    run(&mut game, 2.0);
    for i in parts {
        assert!(racked(&game, i, 1) && game.bench_parts().contains(&i), "{} is at {}", game.items[i].tag, game.items[i].pos);
        let f = Fitting::of(game.items[i].kind).unwrap();
        let spot = if f.movable() { Spot::At(game.kit.layout.mount(f).unwrap()) } else { Spot::On };
        game.bench_put(i, spot).unwrap();
        assert!(!game.on_shelf(i));
    }
    assert!(game.kit.has(Fitting::Lamps) && game.kit.has(Fitting::Crane));
}

#[test]
fn a_part_taken_off_the_rack_stays_where_it_is_put() {
    let mut game = crate::new_game();
    go_to(&mut game, 0);
    let i = tagged(&game, "kit-lamps");
    game.bench_put(i, Spot::Ground).unwrap();
    // Somebody lifts it down and leaves it by the door.
    let hall = game.world.plots.halls[0];
    let at = hall.out(tango_core::glam::Vec2::new(-1.0, 4.0));
    let half = game.items[i].half;
    game.items[i].stand(Vec3::new(at.x, hall.floor + half.y + 0.01, at.y), Quat::IDENTITY);
    run(&mut game, 1.5);
    assert!(!game.on_shelf(i));
    go_to(&mut game, 1);
    run(&mut game, 1.5);
    assert!(hall.covers(game.items[i].pos.xz()) && !game.bench_parts().contains(&i));
    // Back there, asking for it off when it is off puts it by.
    go_to(&mut game, 0);
    game.bench_put(i, Spot::Ground).unwrap();
    run(&mut game, 1.0);
    assert!(racked(&game, i, 0));
}

#[test]
fn a_post_has_no_rack_and_an_unpaid_part_goes_back_on_the_counter() {
    let mut game = crate::new_game();
    run(&mut game, 1.5);
    let lamps = tagged(&game, "kit-lamps");
    game.bench_put(lamps, Spot::Ground).unwrap();
    assert!(!game.on_shelf(lamps) && game.items[lamps].pos.distance(game.rover.pos) < 2.0);

    go_to(&mut game, 0);
    let meters = tagged(&game, "kit-meters");
    let home = game.items[meters].home.0;
    let away = game.rover.pos + game.rover.rot * Vec3::X * 0.8;
    game.items[meters] = Item::on_ground(game.items[meters].kind, &game.world, away.x, away.z, 0.0).tagged("kit-meters");
    game.items[meters].home.0 = home;
    game.bench_put(meters, Spot::Ground).unwrap();
    assert!(!game.on_shelf(meters) && game.items[meters].pos.distance(home) < 0.01);
}

#[test]
fn the_works_sells_the_heavy_parts_and_welds_what_the_depot_cannot() {
    let mut game = crate::new_game();
    let big = Frame { long: 5, wide: 1 };
    go_to(&mut game, 0);
    game.stores.credit = 200;
    let motor = tagged(&game, "kit-motors");
    assert!(!game.bench_parts().contains(&motor));
    assert!(game.weld(big).unwrap_err().contains("Ramsfold Works") && game.stores.credit == 200);
    go_to(&mut game, 1);
    game.bench_put(motor, Spot::On).unwrap();
    game.weld(big).unwrap();
    run(&mut game, 1.0);
    // Cutting it down again is work the depot can do.
    go_to(&mut game, 0);
    game.weld(Frame { long: 4, wide: 1 }).unwrap();
}

#[test]
fn it_drives_out_of_the_works_and_up_to_the_road() {
    let mut game = crate::new_game();
    go_to(&mut game, 1);
    let hall = game.world.plots.halls[1];
    for _ in 0..60 * 12 {
        game.tick(&Controls { throttle: 0.5, ..Default::default() }, 1.0 / 60.0);
        if hall.local(game.rover.pos.xz()).y > hall.half.y + 9.0 {
            break;
        }
    }
    let q = hall.local(game.rover.pos.xz());
    assert!(q.y > hall.half.y + 9.0 && !game.rover.tipped(), "stuck at {q}");
}
