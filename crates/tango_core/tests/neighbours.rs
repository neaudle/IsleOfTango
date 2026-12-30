// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The people of the settlements among themselves, with no rover about.

use tango_core::game::Game;
use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::island::Town;
use tango_core::people::{self, Act, Doing, Plan};
use tango_core::world::Look;

const DT: f32 = 1.0 / 20.0;

/// An island at this hour with everybody where their day has them.
fn island(hour: f64) -> Game {
    let mut game = crate::new_game();
    game.place_rover(Vec2::new(2300.0, 2500.0), 0.0);
    game.clock = hour * 3600.0;
    game.sail();
    people::settle(&mut game.people, &game.world, game.clock);
    game
}

fn step(game: &mut Game) {
    game.clock += DT as f64 * 30.0;
    game.sail();
    let around = people::Around { world: &game.world, rover: &mut game.rover, arm: &mut game.arm, items: &mut game.items, clock: game.clock, over: 0.0, plight: None, gesture: None, chores: &[], tasks: &[], bogged: 0.0 };
    people::step(&mut game.people, around, DT, &mut Vec::new());
}

/// A whole day: nobody is left pushing at a wall, no two of them stand in
/// the same place, the fires have company of an evening, and all are in by
/// midnight.
#[test]
fn a_day_among_the_neighbours_goes_smoothly() {
    let mut game = island(5.0);
    let fires: Vec<Vec2> = game.world.obstacles.iter().filter(|o| o.look == Look::Brazier).map(|o| o.centre.xz()).collect();
    assert_eq!(fires.len(), Town::ALL.len());
    let mut still = vec![(Vec2::ZERO, 0.0f32); game.people.len()];
    let (mut company, mut talks, mut n) = (vec![0; Town::ALL.len()], 0, 0u32);
    while game.clock < 24.0 * 3600.0 {
        step(&mut game);
        let hour = game.clock / 3600.0;
        talks += game.people.iter().filter(|p| p.talk.is_some_and(|t| !t.passing && t.t <= DT)).count();
        for (p, s) in game.people.iter().zip(&mut still) {
            if p.doing != Doing::Walking || p.talk.is_some() || p.at().distance(s.0) > 1.5 {
                *s = (p.at(), 0.0);
            } else {
                s.1 += DT;
                assert!(s.1 < 15.0, "{} is stuck at {} at {hour:.2}", p.name, p.at());
            }
        }
        n += 1;
        if n % 100 == 0 {
            let out: Vec<_> = game.people.iter().filter(|p| matches!(p.doing, Doing::At(_))).collect();
            for (i, a) in out.iter().enumerate() {
                for b in &out[i + 1..] {
                    assert!(a.at().distance(b.at()) > 0.4, "{} and {} share a spot at {hour:.2}", a.name, b.name);
                }
            }
            for (most, f) in company.iter_mut().zip(&fires) {
                if (18.5..20.5).contains(&hour) {
                    *most = game.people.iter().filter(|p| p.at_fire(*f)).count().max(*most);
                }
            }
        }
    }
    assert!(company.iter().all(|&c| c >= 4), "round the fires of an evening: {company:?}");
    assert!(talks > 20, "only {talks} had a talk all day");
    let late: Vec<_> = game.people.iter().filter(|p| p.outdoors()).map(|p| p.name).collect();
    assert!(late.is_empty(), "still out at midnight: {late:?}");
}

/// A talk is between two, who face each other, and it ends.
#[test]
fn a_talk_takes_two_and_comes_to_an_end() {
    let mut game = island(18.0);
    let mut talk = vec![(usize::MAX, 0.0f32); game.people.len()];
    let mut met = false;
    for _ in 0..(180.0 / DT) as u32 {
        step(&mut game);
        for (i, p) in game.people.iter().enumerate() {
            let Some(t) = p.talk else {
                talk[i].0 = usize::MAX;
                continue;
            };
            met = true;
            // Round a fire they may turn straight from one to the next.
            talk[i] = if talk[i].0 == t.with { (t.with, talk[i].1 + DT) } else { (t.with, 0.0) };
            assert!(talk[i].1 < 45.0, "{} never lets {} go", p.name, game.people[t.with].name);
            assert_eq!(game.people[t.with].talk.map(|o| o.with), Some(i), "{} is talking to nobody", p.name);
        }
    }
    assert!(met, "nobody had a word for anybody");
}

/// What somebody is at has to show. Standing about is for company, so nobody
/// spends the day on it, and each thing to be seen doing is seen on more
/// than one doorstep.
#[test]
fn a_day_is_made_of_things_that_can_be_seen() {
    let game = crate::new_game();
    let acts = |p: &people::Resident| -> Vec<Act> { p.day.iter().filter_map(|(_, plan)| if let Plan::Round { spots, .. } = plan { Some(spots) } else { None }).flatten().map(|s| s.act).collect() };
    let days: Vec<_> = game.people.iter().map(|p| (p.name, acts(p))).collect();
    // Halla has the wheel of the ferry.
    let idlers: Vec<_> = days.iter().filter(|(name, day)| *name != "Halla" && day.iter().filter(|a| **a == Act::Stand).count() * 2 > day.len()).collect();
    assert!(idlers.is_empty(), "these mostly stand about: {idlers:?}");
    for act in [Act::Sweep, Act::Splice, Act::Write, Act::Post, Act::Sip, Act::Watch] {
        let who: Vec<_> = days.iter().filter(|(_, day)| day.contains(&act)).map(|(name, _)| *name).collect();
        assert!(who.len() > 1, "only {who:?} ever {act:?}");
    }
}
