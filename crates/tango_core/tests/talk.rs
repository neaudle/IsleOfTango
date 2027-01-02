// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What people say to the rover (`talk.rs`), and what ends up in its driver's notebook.

use crate::{new_game, wait};
use crate::asking::{call_by, short, until};
use glam::Vec3Swizzles;
use tango_core::cargo::on_rack;
use tango_core::game::save::snapshot;
use tango_core::people::heading_to;
use tango_core::talk::About;

#[test]
fn a_new_driver_can_watch_without_being_asked_for_help() {
    let mut game = new_game();
    game.talk.attended = true;
    assert!(!until(&mut game, 90.0, |g| g.asking.now.is_some()));
    assert_eq!(game.siding.open().count(), 1);
    assert!(game.talk.notes.is_empty());
}

#[test]
fn a_mended_wall_is_worth_thanks_and_something_to_go_and_find() {
    let (mut game, who, board, hole) = short("Greta");
    call_by(&mut game, who);
    crate::asking::ask(&mut game, who);
    assert!(until(&mut game, 30.0, |g| !g.talk.notes.is_empty()), "nothing written down");
    assert!(matches!(&game.talk.notes[0].about, About::Want { goes, .. } if goes.distance(hole) < 0.1));
    until(&mut game, 16.0, |g| g.asking.now.is_none());
    let (at, rot) = (on_rack(&game.rover, game.items[board].half), game.rover.rot);
    game.items[board].stand(at, rot);
    let mut said: Vec<String> = Vec::new();
    let found = until(&mut game, 150.0, |g| g.talk.notes.iter().any(|n| matches!(n.about, About::Part(_))));
    assert!(found, "no lead: {:?}", game.notebook());
    assert!(game.talk.notes[0].done.is_some(), "the wall is not crossed off");
    wait(&mut game, 3.0);
    let p = &game.people[who];
    let off = heading_to(game.rover.pos.xz() - p.pos.xz()) - p.heading;
    assert!(off.cos() > 0.9, "says it with their back to the rover: {off}");
    for _ in 0..250 {
        wait(&mut game, 0.1);
        if let Some(s) = &game.talk.now
            && said.last() != Some(&s.text)
        {
            said.push(s.text.clone());
        }
    }
    assert!(said.iter().any(|s| s.contains("bush wheels")), "{said:?}");
    assert!(game.atlas.knows("The Shoulder"));

    // It is all still written down tomorrow, and after the game has changed.
    let saved = snapshot(&game).unwrap();
    let (again, exact) = crate::save::reopen(&saved).unwrap();
    assert!(exact && again.notebook() == game.notebook());
}

#[test]
fn pulling_away_does_not_restart_the_directions_mid_sentence() {
    use tango_core::people::ask::Beat;
    use tango_core::rover::Controls;

    let (mut game, who, ..) = short("Greta");
    game.talk.attended = true;
    // Use the open road at the depot so the rover can actually pull away.
    let beside = game.rover.pos.xz() + game.rover.forward().xz().perp() * 4.0;
    game.people[who].stand_at(&game.world, beside);
    game.ask_to_help(who);
    assert!(until(&mut game, 60.0, |g| g.asking.now.is_some_and(|a| {
        matches!(g.people[a.who].beat(), Some(Beat::Shape(progress)) if progress > 0.58)
    })));
    let who = game.asking.now.unwrap().who;
    let drive = Controls { throttle: 0.65, ..Default::default() };
    let request = game.talk.now.as_ref().unwrap().text.clone();
    let mut directions = None;
    let start = game.rover.pos;
    for _ in 0..300 {
        game.tick(&drive, 1.0 / 60.0);
        if let Some(line) = &game.talk.now
            && line.text != request
        {
            assert_eq!(line.who, who);
            assert_eq!(&line.text, directions.get_or_insert_with(|| line.text.clone()));
        }
    }
    assert!(directions.is_some(), "no directions");
    assert!(start.distance(game.rover.pos) > 15.0, "only {} m", start.distance(game.rover.pos));
}
