// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Setting a load down where it is wanted, with somebody there and without.

use tango_core::board::Job;
use tango_core::cargo::on_rack;
use tango_core::drops::{Drop, Want};
use tango_core::game::events::RunsEvent::{Covered, Supplied};
use tango_core::game::{DAY, Event, Game};
use tango_core::glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use tango_core::island::{self, FEED_RUN, FISH_RUN, PAINT_ERRAND};
use tango_core::rover::Controls;
use tango_core::weather::Sky;

fn game() -> Game {
    let mut game = crate::new_game();
    game.force_sky(Some(Sky::FAIR));
    game
}

fn run(game: &mut Game, seconds: f32) -> Vec<Event> {
    let mut seen = Vec::new();
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&Controls::default(), 1.0 / 60.0);
        seen.append(&mut game.events);
    }
    seen
}

fn drop_of(game: &Game, job: Job) -> Drop {
    game.drops().into_iter().find(|d| d.job == job).unwrap()
}

fn put(game: &mut Game, item: usize, at: Vec3, rot: Quat) {
    let it = &mut game.items[item];
    (it.pos, it.rot, it.vel, it.ang, it.carried) = (at, rot, Vec3::ZERO, Vec3::ZERO, false);
    it.wake();
}

fn put_aboard(game: &mut Game, d: &Drop) {
    let (rack, rot) = (on_rack(&game.rover, d.half), game.rover.rot);
    put(game, d.item, rack, rot);
}

#[test]
fn every_flag_stands_in_the_open_beside_its_mat() {
    let game = game();
    let drops = game.drops();
    assert!(drops.len() >= 10, "{}", drops.len());
    for (k, d) in drops.iter().enumerate() {
        let cane = d.cane(&game);
        assert!(game.world.ground(cane.x, cane.z).water.is_none(), "{} is in the water", d.what);
        assert!((0.3..2.0).contains(&cane.xz().distance(d.at.xz())), "{}: {cane} for {}", d.what, d.at);
        let hit = game.world.obstacles_near(cane.x, cane.z).find(|o| {
            let q = o.to_local(Vec3::new(cane.x, o.centre.y, cane.z)).abs();
            q.x < o.half.x + 0.04 && q.z < o.half.z + 0.04
        });
        assert!(hit.is_none(), "{} is in {:?}", d.what, hit.map(|o| o.look));
        assert!(drops[..k].iter().all(|o| o.cane(&game).distance(cane) > 0.5), "{} is on top of another", d.what);
        assert!(drops.iter().filter(|o| o.job != d.job).all(|o| o.at.xz().distance(cane.xz()) > o.half.x.max(o.half.z) + 0.2), "{} is on somebody else's mat", d.what);
    }
}

#[test]
fn a_flag_is_up_until_the_load_is_on_the_mat_and_then_they_unpack_it() {
    let mut game = game();
    let d = drop_of(&game, Job::Run(FISH_RUN));
    assert_eq!(game.want(&d), Want::Out);
    assert_eq!(game.wanted_at(d.item).map(|w| w.0), Some(island::MARO));
    put_aboard(&mut game, &d);
    run(&mut game, 1.2);
    assert_eq!(game.want(&d), Want::Coming);
    // To the millimetre, which used to count as already put away.
    put(&mut game, d.item, d.at + Vec3::Y * d.half.y, Quat::IDENTITY);
    run(&mut game, 0.1);
    assert_eq!(game.want(&d), Want::There);
    let mut seen = Vec::new();
    for _ in 0..60 {
        seen.extend(run(&mut game, 1.0));
        if !game.runs.all[FISH_RUN].packed {
            break;
        }
    }
    assert!(seen.contains(&Event::Runs(Supplied(FISH_RUN))), "{:?} at {}", game.people[island::MARO].doing, game.people[island::MARO].at());
    assert_eq!((game.want(&d), game.runs.all[FISH_RUN].trips), (Want::Nothing, 1));
}

#[test]
fn a_load_left_for_somebody_who_is_out_is_still_from_the_rover() {
    let mut game = game();
    // Nobody is up, and the rover is across the water when they are.
    game.clock = 4.0 * DAY + 0.5 * 3600.0;
    tango_core::people::settle(&mut game.people, &game.errands, &game.world, game.clock);
    let d = drop_of(&game, Job::Run(FEED_RUN));
    put_aboard(&mut game, &d);
    run(&mut game, 1.5);
    assert!(game.runs.all[FEED_RUN].rode);
    put(&mut game, d.item, d.at + Vec3::Y * (d.half.y + 0.02), Quat::IDENTITY);
    let mut seen = run(&mut game, 2.5);
    assert_eq!(game.want(&d), Want::There);
    // It is remembered over a save, and found the same.
    let text = game.save();
    game.load(&text).unwrap();
    assert!(game.runs.all[FEED_RUN].left.is_some());
    let credit = game.stores.credit;
    game.clock += 3700.0;
    seen.extend(run(&mut game, 2.5));
    assert!(seen.contains(&Event::Runs(Supplied(FEED_RUN))) && !seen.contains(&Event::Runs(Covered(FEED_RUN))));
    assert_eq!((game.want(&d), game.runs.all[FEED_RUN].trips), (Want::Nothing, 1));
    assert!(game.stores.credit > credit, "and it is paid for");
}

#[test]
fn a_parcel_goes_on_the_crate_and_not_beside_it() {
    let mut game = game();
    let d = drop_of(&game, Job::Errand(PAINT_ERRAND));
    assert!(d.table(&game.world).is_some());
    assert_eq!(game.want(&d), Want::Out);
    let beside = d.at.xz() + Vec2::new(1.4, 0.0);
    let ground = game.world.height(beside.x, beside.y);
    put(&mut game, d.item, Vec3::new(beside.x, ground + d.half.y, beside.y), Quat::IDENTITY);
    assert_eq!(game.want(&d), Want::Out);
    put(&mut game, d.item, d.at + Vec3::Y * d.half.y, Quat::IDENTITY);
    assert_eq!(game.want(&d), Want::There);
}
