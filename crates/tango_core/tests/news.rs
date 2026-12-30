// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Word gets about: by being there, or by being told, and no other way.

use std::sync::{Arc, OnceLock};
use tango_core::game::Game;
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::island;
use tango_core::people::news::Deed;
use tango_core::people::{Act, Doing, Resident, Spot};
use tango_core::rover::Controls;
use tango_core::world::{Surface, World};

const HERE: Vec2 = Vec2::new(1000.0, 1000.0);
const DT: f32 = 1.0 / 60.0;

fn everybody() -> &'static [Resident] {
    static ALL: OnceLock<Vec<Resident>> = OnceLock::new();
    ALL.get_or_init(|| island::people(&crate::shared_island()))
}

/// Grown-ups stood about at these places on an empty field, the rover out of sight.
fn field(at: &[Vec2]) -> Game {
    let mut game = Game::in_world(Arc::new(World::bench(Surface::Asphalt, 0.0, 0.0)), HERE + Vec2::new(0.0, 90.0), 0.0);
    for (p, &off) in everybody().iter().filter(|p| !p.young).zip(at) {
        let mut p = p.clone();
        (p.door, p.house) = (HERE + Vec2::new(60.0, 0.0), None);
        game.people.push(p);
        stand(&mut game, off);
    }
    game
}

/// Whoever came last, stood here.
fn stand(game: &mut Game, off: Vec2) {
    let i = game.people.len() - 1;
    put(game, i, off);
}

fn put(game: &mut Game, i: usize, off: Vec2) {
    let at = HERE + off;
    let y = game.world.height(at.x, at.y);
    let p = &mut game.people[i];
    p.drawn = Some(Spot { at, face: 0.0, act: Act::Stand });
    (p.pos, p.doing) = (Vec3::new(at.x, y, at.y), Doing::Walking);
}

fn run(game: &mut Game, seconds: f32, mut each: impl FnMut(&Game)) {
    for _ in 0..(seconds / DT) as u32 {
        game.tick(&Controls::default(), DT);
        each(game);
    }
}

fn knows(game: &Game, i: usize, deed: Deed) -> bool {
    game.people[i].news.iter().any(|n| n.deed == deed)
}

/// The rover runs into the first of them.
fn run_down(game: &mut Game) {
    let at = game.people[0].at();
    let heading = game.people[0].heading;
    // From behind, where nobody is looking, and quick.
    let back = -Vec2::new(heading.sin(), -heading.cos());
    game.place_rover(at + back * 2.2, heading);
    game.rover.vel = game.rover.forward() * 7.0;
    for w in &mut game.rover.wheels {
        w.spin = 7.0 / game.rover.spec.wheel_radius;
    }
    run(game, 1.5, |_| {});
}

#[test]
fn with_nothing_to_tell_nobody_makes_conversation() {
    let mut game = field(&[Vec2::ZERO, Vec2::new(1.6, 0.0)]);
    run(&mut game, 60.0, |g| assert!(g.people.iter().all(|p| p.talk.is_none_or(|t| t.passing()))));
}

#[test]
fn the_listener_breaks_first_then_the_teller_joins_in() {
    use tango_core::people::{Talk, news::News};
    let mut game = field(&[Vec2::ZERO, Vec2::new(1.6, 0.0)]);
    let tale = Some(News { who: 0, deed: Deed::Blown, at: game.people[0].pos, when: game.clock });
    for (i, p) in game.people.iter_mut().enumerate() {
        p.talk = Some(Talk { with: 1 - i, t: 0.0, tale, mine: i == 0 });
    }
    let mut alone = 0;
    let mut together = 0;
    let mut replied = false;
    run(&mut game, 14.0, |g| {
        let (Some(a), Some(b)) = (g.people[0].talk, g.people[1].talk) else { return };
        if a.laughing() || b.laughing() {
            assert!(!a.speaking() && !b.speaking());
            assert!(g.people.iter().all(|p| p.nod <= 0.0));
            if a.laughing() {
                assert!(alone > 0 && b.laughing());
                together += 1;
            } else {
                alone += 1;
            }
        } else if together > 0 && b.speaking() {
            replied = true;
        }
    });
    assert!(alone > 10 && together > 60 && replied);
    assert!(knows(&game, 1, Deed::Blown));
}

#[test]
fn a_knock_is_seen_told_and_held_against_the_rover() {
    // One close by, and one too far off to see it.
    let mut game = field(&[Vec2::ZERO, Vec2::new(6.0, 0.0), Vec2::new(45.0, 0.0)]);
    run(&mut game, 2.0, |_| {});
    run_down(&mut game);
    assert!(knows(&game, 0, Deed::Knocked), "it happened to them: {:?}", game.people[0].doing);
    assert!(knows(&game, 1, Deed::Knocked), "they were stood there");
    assert!(!knows(&game, 2, Deed::Knocked), "nobody knows what they have not seen or heard");

    game.place_rover(HERE + Vec2::new(0.0, 90.0), 0.0);
    put(&mut game, 1, Vec2::new(43.4, 0.0));
    let (mut told, mut laughed) = (false, false);
    run(&mut game, 25.0, |g| {
        told |= g.people[2].talk.is_some_and(|t| !t.mine && t.tale.is_some_and(|n| n.deed == Deed::Knocked && n.who == 0));
        laughed |= g.people.iter().any(|p| p.talk.is_some_and(|t| t.laughing()));
    });
    assert!(told && knows(&game, 2, Deed::Knocked), "word gets about");
    assert!(!laughed, "and it is not funny");
    assert_eq!(game.people[2].news.rover(), Some(false));
}

#[test]
fn a_good_turn_gets_about_and_earns_a_wave_from_somebody_who_only_heard_of_it() {
    let mut game = field(&[Vec2::ZERO, Vec2::new(45.0, 0.0)]);
    run(&mut game, 2.0, |_| {});
    // Something it had brought is now in their hands.
    let mut item = tango_core::cargo::Item::at(tango_core::cargo::ItemKind::Plank, game.people[0].hands(), Default::default());
    item.carried = true;
    item.favour = 5.0;
    game.items.push(item);
    game.place_rover(HERE + Vec2::new(0.0, 8.0), 0.0);
    game.people[0].carrying = Some(0);
    run(&mut game, 0.2, |_| {});
    assert!(knows(&game, 0, Deed::Helped) && !knows(&game, 1, Deed::Helped));
    game.people[0].carrying = None;
    game.place_rover(HERE + Vec2::new(0.0, 90.0), 0.0);
    put(&mut game, 0, Vec2::new(43.4, 0.0));
    run(&mut game, 25.0, |_| {});
    assert_eq!(game.people[1].news.rover(), Some(true), "told");
    assert_eq!(game.people[1].wave, 0.0);

    // North, where they are facing.
    game.place_rover(HERE + Vec2::new(45.0, -8.0), 0.0);
    let (mut by_now, mut waves, mut was) = (0.0, 0, 0.0);
    run(&mut game, 40.0, |g| {
        let wave = g.people[1].wave;
        waves += (wave > was) as u32;
        was = wave;
        by_now += DT;
    });
    assert_eq!(waves, 1, "one wave, and that is that, in {by_now} s");
    assert!(game.people[0].at().distance(game.people[1].pos.xz()) < 4.0);
}
