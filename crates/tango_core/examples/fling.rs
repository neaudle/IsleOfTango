// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How far the Fling throws the rover and one of everything loose, by the notch, and where that is.
//! `fling [YAW]` turns it that many degrees from the way it is left first.

use std::collections::BTreeSet;
use std::sync::Arc;
use tango_core::fling::Stage;
use tango_core::game::Game;
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::island::fling::{FACES, MIDDLE};
use tango_core::rover::Controls;
use tango_core::weather::Sky;
use tango_core::world::World;

fn wait(game: &mut Game, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&Controls::default(), 1.0 / 60.0);
    }
}

fn main() {
    let yaw = std::env::args().nth(1).and_then(|a| a.parse::<f32>().ok()).unwrap_or(0.0).to_radians();
    let world = Arc::new(World::new(42));
    let fresh = || {
        let mut game = Game::in_world(world.clone(), MIDDLE, FACES);
        game.force_sky(Some(Sky::FAIR));
        for it in game.items.iter_mut().filter(|it| it.pos.xz().distance(MIDDLE) < 5.0) {
            it.pos += Vec3::new(-30.0, 2.0, 0.0);
        }
        game
    };
    println!("what           kg  notch   off at     long   air   came down at    height  lies");
    for notches in [1, 2, 4, 6, 8] {
        let mut game = fresh();
        wait(&mut game, 0.5);
        wind(&mut game, yaw, notches);
        let (mut t, mut pace) = (0.0, 0.0_f32);
        while game.leaps.last.is_none() && t < 15.0 {
            wait(&mut game, 1.0 / 60.0);
            (t, pace) = (t + 1.0 / 60.0, pace.max(if game.fling.stage == Stage::Up { game.rover.vel.length() } else { 0.0 }));
        }
        wait(&mut game, 4.0);
        let r = &game.rover;
        let how = if r.swimming() { "in the water" } else if r.tipped() { "over" } else { "on its wheels" };
        let (long, air) = game.leaps.last.map_or((0.0, 0.0), |l| (l.long, l.air));
        println!("rover       {:5.1}  {notches:3}   {pace:5.1} m/s  {long:5.0} m {air:4.1}  {:5.0},{:5.0}  {:6.1}  {how}", r.spec.mass, r.pos.x, r.pos.z, r.pos.y);
    }
    let mut had = BTreeSet::new();
    let kinds: Vec<usize> = (0..fresh().items.len()).filter(|&i| { let it = &fresh_item(&world, i); !it.1 && had.insert(it.0.clone()) }).collect();
    for i in kinds {
        for notches in [4, 8] {
            let mut game = fresh();
            // The driver at the lever, and the thing on the platform.
            let post = game.fling.rig.unwrap().post().xz();
            game.place_rover(post + (post - MIDDLE).normalize() * 0.62, 0.0);
            let floor = game.fling.rig.unwrap().floor;
            let up = game.items[i].half.min_element();
            game.items[i].stand(floor + Vec3::Y * (up + 0.02), Default::default());
            wait(&mut game, 0.6);
            wind(&mut game, yaw, notches);
            let (mut t, mut pace) = (0.0, 0.0_f32);
            while t < 14.0 && (t < 1.0 || !game.items[i].carried && game.items[i].vel.length() > 0.3) {
                wait(&mut game, 1.0 / 60.0);
                (t, pace) = (t + 1.0 / 60.0, pace.max(if game.fling.stage == Stage::Up { game.items[i].vel.length() } else { 0.0 }));
            }
            let it = &game.items[i];
            println!("{:10}  {:5.1}  {notches:3}   {pace:5.1} m/s  {:5.0} m {t:4.1}  {:5.0},{:5.0}  {:6.1}", it.kind.name(), it.mass, it.pos.xz().distance(MIDDLE), it.pos.x, it.pos.z, it.pos.y);
        }
    }
}

fn fresh_item(world: &Arc<World>, i: usize) -> (String, bool) {
    thread_local!(static ALL: std::cell::OnceCell<Vec<(String, bool)>> = const { std::cell::OnceCell::new() });
    ALL.with(|all| {
        all.get_or_init(|| tango_core::island::stock(world).iter().map(|it| (it.kind.name().to_owned(), it.carried)).collect())[i].clone()
    })
}

/// Chompy at the lever for so many strokes, with the driver looking that way.
fn wind(game: &mut Game, yaw: f32, notches: u32) {
    let mut t = 0.0;
    while (game.fling.notches < notches || (game.fling.yaw - yaw).abs() > 0.02) && t < 12.0 {
        game.work_the_fling(FACES + yaw);
        wait(game, 1.0 / 60.0);
        t += 1.0 / 60.0;
        if game.fling.notches >= notches && notches < 8 {
            break;
        }
    }
    assert!(game.let_fly(), "not wound: {:?} {:?}", game.arm.chompy, Vec2::new(game.rover.pos.x, game.rover.pos.z));
}
