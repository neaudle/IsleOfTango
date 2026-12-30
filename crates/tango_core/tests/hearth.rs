// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The evening fire (`hearth.rs`): wood brought, stacked, burnt and washed in
//! again, and what the village makes of there being plenty or none.

use crate::new_game;
use tango_core::cargo::{ItemKind, on_rack};
use tango_core::game::Game;
use tango_core::game::save::{resume, snapshot};
use tango_core::glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use tango_core::hearth::Site;
use tango_core::people::Doing;
use tango_core::rover::Controls;
use tango_core::tide;

fn at_hour(hour: f64) -> Game {
    let mut game = new_game();
    game.force_sky(Some(tango_core::weather::Sky::FAIR));
    game.clock = (3.0 * 24.0 + hour) * 3600.0;
    game.gather();
    game
}

fn site(game: &Game) -> std::sync::Arc<Site> {
    game.hearth.site.clone().unwrap()
}

fn wood(game: &Game) -> Vec<usize> {
    (0..game.items.len()).filter(|&i| game.items[i].kind == ItemKind::Driftwood).collect()
}

fn wait(game: &mut Game, seconds: f32) {
    for _ in 0..(seconds * 20.0) as usize {
        game.tick(&Controls::default(), 0.05);
    }
}

/// Go on until this is so.
fn until(game: &mut Game, most: f32, what: &str, so: impl Fn(&Game) -> bool) {
    for _ in 0..(most * 2.0) as usize {
        if so(game) {
            return;
        }
        wait(game, 0.5);
    }
    let busy: Vec<_> = game.people.iter().filter(|p| p.after().is_some()).map(|p| (p.name, p.doing, p.at())).collect();
    panic!("not {what} after {most} s: {busy:?}, store {}", game.hearth.store(&game.items));
}

/// Nothing by the fire and nothing on it.
fn bare(game: &mut Game) {
    game.hearth.wood = 0.0;
    let far = Vec2::new(2908.0, 2560.0);
    for (k, i) in wood(game).into_iter().enumerate() {
        let at = far + Vec2::X * k as f32;
        let up = game.world.height(at.x, at.y) + 0.1;
        game.items[i].stand(Vec3::new(at.x, up, at.y), Quat::IDENTITY);
    }
}

fn round_it(game: &Game) -> usize {
    let fire = site(game).rim.xz();
    game.people.iter().filter(|p| p.at_fire(fire)).count()
}

#[test]
fn a_load_off_the_rover_is_stacked_and_then_burnt() {
    let mut game = at_hour(17.0);
    bare(&mut game);
    let site = site(&game);
    game.place_rover(site.rim.xz() + Vec2::new(-7.0, 2.0), 0.0);
    wait(&mut game, 0.5);
    let load: Vec<usize> = wood(&game).into_iter().take(3).collect();
    for (n, &i) in load.iter().enumerate() {
        let at = on_rack(&game.rover, game.items[i].half) + game.rover.rot * Vec3::X * (0.135 * (n as f32 - 1.0));
        let rot = game.rover.rot;
        game.items[i].stand(at, rot);
    }
    wait(&mut game, 0.5);
    assert!(load.iter().all(|&i| game.aboard(i)), "three abreast on the bed");
    until(&mut game, 150.0, "unloaded", |g| load.iter().all(|&i| !g.aboard(i) && g.people.iter().all(|p| p.carrying != Some(i))));
    until(&mut game, 150.0, "alight", |g| g.hearth.lit && g.hearth.wood > 0.5);
}

#[test]
fn somebody_goes_down_to_the_shore_for_more() {
    let mut game = at_hour(9.0);
    let before = wood(&game);
    let near = |g: &Game| before.iter().filter(|&&i| g.items[i].pos.xz().distance(site(g).rim.xz()) < 5.0 && !g.items[i].carried).count();
    let had = near(&game);
    until(&mut game, 60.0, "out for it", |g| g.people.iter().any(|p| p.doing == Doing::Fetching && p.at().distance(site(g).rim.xz()) > 30.0));
    // They are not put off it by a game being saved half way.
    let mut game = resume(&snapshot(&game).unwrap()).unwrap();
    until(&mut game, 420.0, "brought", |g| near(g) > had);
}

#[test]
fn a_blaze_keeps_company_late_and_a_cold_barrel_has_none() {
    let company = |lengths: f32| {
        let mut game = at_hour(19.5);
        bare(&mut game);
        game.hearth.wood = lengths;
        // Two hours of the evening: they come out for it one by one, or do not.
        wait(&mut game, 240.0);
        round_it(&game)
    };
    let (none, plenty) = std::thread::scope(|s| {
        let (a, b) = (s.spawn(|| company(0.0)), s.spawn(|| company(3.0)));
        (a.join().unwrap(), b.join().unwrap())
    });
    assert_eq!(none, 0, "sat in the dark round nothing");
    assert!(plenty >= 3, "only {plenty} out for a blaze");
}

#[test]
fn what_is_burnt_comes_in_again_on_the_tide() {
    let mut game = at_hour(20.0);
    let site = site(&game);
    let i = wood(&game)[0];
    // Put on by somebody who has let go of it.
    game.items[i].stand(site.onto.at, site.onto.lie);
    game.items[i].carried = true;
    let was = game.hearth.wood;
    wait(&mut game, 0.3);
    assert!(game.hearth.wood > was + 0.9 && game.items[i].carried && game.items[i].pos.y < -10.0);
    game.clock = (0..9).map(tide::high).find(|&t| t > game.clock).unwrap() - 30.0;
    let out = |g: &Game| wood(g).into_iter().filter(|&i| g.items[i].pos.y < -20.0).collect::<Vec<_>>();
    let were = out(&game);
    wait(&mut game, 3.0);
    let came: Vec<usize> = were.iter().copied().filter(|i| !out(&game).contains(i)).collect();
    assert!(were.contains(&i) && came.len() >= 2, "only {came:?} of {were:?}");
    for it in came.iter().map(|&i| &game.items[i]) {
        assert!(!it.carried && (0.0..0.6).contains(&it.pos.y), "at {}", it.pos);
        assert!(site.strand.iter().any(|s| s.0.distance(it.pos) < 0.5));
    }
}

#[test]
fn everywhere_wood_goes_can_be_got_to() {
    let game = new_game();
    let site = site(&game);
    let p = &game.people[0];
    for put in site.stack.iter().chain([&site.onto]) {
        assert!(p.can_stand(&game.world, put.stand), "nowhere to stand at {}", put.stand);
    }
    for (at, _) in &site.strand {
        assert!((0.05..0.6).contains(&at.y), "in the sea or up the beach at {at}");
    }
    // It stays where the sea left it.
    let mut game = game;
    let wood = wood(&game);
    let mut rolled = Vec::new();
    for lot in site.strand.chunks(wood.len()) {
        for (&i, &(at, lie)) in wood.iter().zip(lot) {
            game.items[i].carried = false;
            game.items[i].stand(at, lie);
        }
        wait(&mut game, 8.0);
        rolled.extend(wood.iter().zip(lot).map(|(&i, s)| (s.0, game.items[i].pos)).filter(|(was, is)| is.y > -20.0 && was.distance(*is) > 0.6));
    }
    assert!(rolled.is_empty(), "rolled off: {rolled:?}");
}
