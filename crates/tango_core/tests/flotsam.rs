// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the sea takes and gives back (`flotsam.rs`).

use crate::new_game;
use tango_core::cargo::ItemKind;
use tango_core::game::Game;
use tango_core::rover::Controls;
use tango_core::tide;

fn wood(game: &Game) -> Vec<usize> {
    (0..game.items.len()).filter(|&i| game.items[i].kind == ItemKind::Driftwood).collect()
}

fn wait(game: &mut Game, seconds: f32) {
    for _ in 0..(seconds * 20.0) as usize {
        game.tick(&Controls::default(), 0.05);
    }
}

#[test]
fn what_is_burnt_comes_in_again_on_the_tide() {
    let mut game = new_game();
    game.clock = (3.0 * 24.0 + 20.0) * 3600.0;
    game.gather();
    let i = wood(&game)[0];
    game.cast_adrift(i, None);
    assert!(game.items[i].carried && game.items[i].pos.y < -10.0);
    game.clock = (0..9).map(tide::high).find(|&t| t > game.clock).unwrap() - 30.0;
    let out = |g: &Game| wood(g).into_iter().filter(|&i| g.items[i].pos.y < -20.0).collect::<Vec<_>>();
    let were = out(&game);
    wait(&mut game, 3.0);
    let came: Vec<usize> = were.iter().copied().filter(|i| !out(&game).contains(i)).collect();
    assert!(were.contains(&i) && came.len() >= 2, "only {came:?} of {were:?}");
    for it in came.iter().map(|&i| &game.items[i]) {
        assert!(!it.carried && (0.0..0.6).contains(&it.pos.y), "at {}", it.pos);
        assert!(game.flotsam.strand.iter().any(|s| s.0.distance(it.pos) < 0.5));
    }
}

#[test]
fn wood_stays_where_the_sea_left_it() {
    let mut game = new_game();
    let strand = game.flotsam.strand.clone();
    for (at, _) in strand.iter() {
        assert!((0.05..0.6).contains(&at.y), "in the sea or up the beach at {at}");
    }
    let wood = wood(&game);
    let mut rolled = Vec::new();
    for lot in strand.chunks(wood.len()) {
        for (&i, &(at, lie)) in wood.iter().zip(lot) {
            game.items[i].carried = false;
            game.items[i].stand(at, lie);
        }
        wait(&mut game, 8.0);
        rolled.extend(wood.iter().zip(lot).map(|(&i, s)| (s.0, game.items[i].pos)).filter(|(was, is)| is.y > -20.0 && was.distance(*is) > 0.6));
    }
    assert!(rolled.is_empty(), "rolled off: {rolled:?}");
}
