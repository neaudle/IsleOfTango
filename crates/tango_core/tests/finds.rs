// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Nobody knows where there is wood but by seeing it or being told
//! (`people/finds.rs`), and going to look for some (`gleaning.rs`).

use crate::new_game;
use tango_core::cargo::ItemKind;
use tango_core::game::Game;
use tango_core::game::save::{resume, snapshot};
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::people::finds::{Sighting, Want};
use tango_core::people::news::Deed;
use tango_core::people::{Act, Doing, Spot};
use tango_core::rover::Controls;
use tango_core::tide;

/// The morning of a dry day, with the tide just gone out and nothing more to
/// come in on it. The one household with nothing to burn is
/// Marit's, and there is not a length of wood anywhere on the shore. Everybody
/// goes on foot.
fn bare_shore() -> (Game, usize) {
    let mut game = new_game();
    game.drays.clear();
    game.force_sky(Some(tango_core::weather::Sky::FAIR));
    game.woodpiles.piles.iter_mut().for_each(|p| p.wood = 5.0);
    let morning = |t: &f64| (8.0..10.5).contains(&(t.rem_euclid(86_400.0) / 3600.0));
    game.clock = (4..60).map(tide::high).find(morning).unwrap() + 60.0;
    // What the tide brought, it has brought.
    game.tick(&Controls::default(), 0.05);
    for i in wood(&game) {
        // Up on the moor, where nobody goes.
        let at = Vec2::new(2300.0 + i as f32 * 0.8, 1900.0);
        lay(&mut game, i, at);
    }
    game.gather();
    game.look_up();
    let who = game.people.iter().position(|p| p.name == "Marit").unwrap();
    let k = game.woodpiles.yards.iter().position(|y| Some(y.house) == game.people[who].house).unwrap();
    game.woodpiles.piles[k].wood = 0.0;
    (game, k)
}

fn wood(game: &Game) -> Vec<usize> {
    (0..game.items.len()).filter(|&i| game.items[i].kind == ItemKind::Driftwood && !game.items[i].carried).collect()
}

fn lay(game: &mut Game, i: usize, at: Vec2) -> Vec3 {
    let up = game.world.height(at.x, at.y) + game.items[i].half.y;
    let rot = game.items[i].rot;
    game.items[i].stand(Vec3::new(at.x, up, at.y), rot);
    game.items[i].asleep = true;
    game.items[i].pos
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
    let out: Vec<_> = game.people.iter().filter(|p| p.outdoors()).map(|p| (p.name, p.doing, p.at())).collect();
    panic!("not {what} after {most} s: {out:?}");
}

/// Whichever of the household is out looking.
fn looker(game: &Game) -> Option<usize> {
    game.gleaning.out.first().map(|s| s.who)
}

#[test]
fn with_none_to_be_had_they_look_and_come_home_and_do_not_go_again_before_the_tide() {
    let (mut game, k) = bare_shore();
    until(&mut game, 30.0, "out to look", |g| looker(g).is_some());
    let who = looker(&game).unwrap();
    until(&mut game, 300.0, "stood looking along a beach", |g| g.people[who].doing == Doing::At(Act::Look));
    assert!(game.people[who].pos.y < 3.0, "that is no beach: {}", game.people[who].pos);
    // Nor does a saved game forget what they are about.
    let mut game = resume(&snapshot(&game).unwrap()).unwrap();
    assert_eq!(looker(&game), Some(who));
    until(&mut game, 500.0, "given up", |g| looker(g).is_none());
    assert!(game.people[who].shrug > 0.0 && game.people[who].after().is_none());
    until(&mut game, 400.0, "home", |g| !g.people[who].outdoors());
    assert_eq!(game.woodpiles.piles[k].wood, 0.0);
}

#[test]
fn what_they_remember_can_be_gone_and_then_they_look_elsewhere() {
    let (mut game, k) = bare_shore();
    let strand = game.flotsam.strand.clone();
    let door = game.woodpiles.yards[k].onto.stand;
    let gap = |at: Vec3| at.xz().distance(door);
    let near = strand.iter().map(|s| s.0).min_by(|a, b| gap(*a).total_cmp(&gap(*b))).unwrap();
    // Everybody in the house has seen some there. It has gone since, and there is one further along.
    let next = strand.iter().map(|s| s.0).filter(|s| (35.0..90.0).contains(&s.distance(near))).min_by(|a, b| a.distance(near).total_cmp(&b.distance(near))).unwrap();
    let i = wood(&game)[0];
    let clock = game.clock;
    for p in &mut game.people {
        p.finds.learn(Sighting { item: i, at: near, when: clock - 3600.0, there: true });
    }
    until(&mut game, 30.0, "out", |g| looker(g).is_some());
    assert_eq!(game.gleaning.out[0].beach, None, "they know where they are going");
    let who = looker(&game).unwrap();
    let to = game.people[who].drawn.unwrap().at;
    assert!(to.distance(near.xz()) < 2.0, "to {to}, not {near}");
    until(&mut game, 300.0, "there, and none the wiser", |g| g.people[who].finds.there().next().is_none());
    lay(&mut game, i, next.xz());
    until(&mut game, 400.0, "carrying the other one", |g| g.people[who].carrying == Some(i));
    until(&mut game, 500.0, "home with it", |g| g.woodpiles.piles[k].wood > 0.8);
}

#[test]
fn a_neighbour_who_has_seen_some_says_where() {
    let (mut game, _) = bare_shore();
    until(&mut game, 30.0, "out", |g| looker(g).is_some());
    let who = looker(&game).unwrap();
    until(&mut game, 60.0, "on the road", |g| g.people[who].at().distance(g.people[who].door) > 12.0);
    // Somebody with plenty at home, who has been along the far beach.
    let friend = game.people.iter().position(|p| !p.young && !p.outdoors() && p.house != game.people[who].house).unwrap();
    let i = wood(&game)[0];
    let far = lay(&mut game, i, Vec2::new(2813.0, 2524.0));
    let clock = game.clock;
    game.people[friend].finds.learn(Sighting { item: i, at: far, when: clock - 3600.0, there: true });
    let at = game.people[who].way().first().copied().unwrap_or(game.people[who].at());
    let ahead = game.people[who].at().move_towards(at, 2.0);
    let y = game.world.height(ahead.x, ahead.y);
    let f = &mut game.people[friend];
    (f.pos, f.doing, f.drawn) = (Vec3::new(ahead.x, y, ahead.y), Doing::Walking, Some(Spot { at: ahead, face: 0.0, act: Act::Stand }));
    assert_eq!(game.people[friend].finds.want, Want::None);
    until(&mut game, 20.0, "told", |g| g.people[who].talk.is_some_and(|t| !t.mine && t.tale.is_some_and(|n| n.deed == Deed::Spotted && n.at == far)));
    until(&mut game, 20.0, "in the know", |g| g.people[who].finds.there().any(|s| s.item == i));
    assert!(game.people[who].news.iter().all(|n| n.deed != Deed::Spotted), "it is not gossip");
}
