// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use tango_core::cargo::ItemKind;
use tango_core::world::Surface;
use tango_core::game::Game;
use tango_core::game::save::{Checkpoint, reopen_with, snapshot};
use tango_core::glam::Vec2;
use tango_core::island::tagged;
use tango_core::pasts::{Event, Hand};
use tango_core::rover::{Controls, RoverSpec};
use tango_core::sitting::Kind;

pub(super) fn reopen(data: &str) -> Result<(Game, bool), String> {
    reopen_with(data, |seed| {
        let world = super::shared_island();
        assert_eq!(seed, world.seed);
        world.apart()
    })
}

pub(super) fn resume(data: &str) -> Result<Game, String> {
    reopen(data).map(|(game, _)| game)
}

#[test]
fn retired_fittings_leave_surviving_equipment_in_place() {
    let mut game = super::new_game();
    for tag in ["float-a", "float-b", "jet-a"] {
        let i = tagged(&game.items, tag).unwrap();
        assert!(game.fit(i).is_none());
    }
    game.clock += 1200.;
    let at = Vec2::new(2585., 2275.);
    game.world.marks.stroke(at, at + Vec2::Y, 0.12, 0.3, 1.);
    game.builds.push(game.current_build());
    let saved = snapshot(&game).unwrap();
    for (slot, kind) in [("WingLeft", "GullWing"), ("Left", "SpringLeg")] {
        let old = body(&saved)
            .replacen("kind:Float", &format!("kind:{kind}"), 1)
            .replacen("fitted:Some(Left)", &format!("fitted:Some({slot})"), 1)
            .replace("(Left,Float)", &format!("({slot},{kind})"));
        assert!(old.contains(&format!("({slot},{kind})")));
        let (back, exact) = reopen(&sealed(&old)).unwrap();
        assert!(!exact);
        assert_eq!(back.clock, game.clock);
        assert!(back.world.marks.at(at.x, at.y + 0.5) > 0.);
        assert_eq!(back.builds, [back.current_build()]);
        assert_eq!(back.rover.spec.bolted, [None, Some(ItemKind::Float), Some(ItemKind::PulseJet)]);
    }
}

#[test]
fn a_delayed_checkpoint_keeps_even_overwritten_tracks() {
    let mut game = super::new_game();
    let drive = Controls { throttle: 1.0, ..Default::default() };
    game.tick(&drive, 0.016);
    let at = Vec2::new(2585.0, 2275.0);
    let roll = |g: &tango_core::game::Game| g.world.marks.stroke(at, at + Vec2::Y, 0.12, 0.3, 1.0);
    roll(&game);
    let expected = snapshot(&game).unwrap();
    let checkpoint = Checkpoint::capture(&game);

    // Delay the worker until the same tile, water and rover have all moved.
    roll(&game);
    game.tick(&drive, 0.016);
    game.world.set_tide(-0.7);
    game.world.set_risen(0.5);
    let saved = checkpoint.encode().unwrap();
    assert!(saved == expected);
    assert!(saved != snapshot(&game).unwrap());
}

#[test]
fn leaving_mid_turn_keeps_the_whole_island_in_step() {
    let mut uninterrupted = super::new_game();
    let drive = Controls { throttle: 0.85, steer: 0.3, ..Default::default() };
    for _ in 0..145 {
        uninterrupted.tick(&drive, 0.016);
    }
    let saved = snapshot(&uninterrupted).unwrap();
    let (mut resumed, exactly) = tango_core::game::save::reopen(&saved).unwrap();
    assert!(exactly);
    for _ in 0..90 {
        uninterrupted.tick(&drive, 0.016);
        resumed.tick(&drive, 0.016);
    }
    let expected = snapshot(&uninterrupted).unwrap();
    let actual = snapshot(&resumed).unwrap();
    if actual != expected {
        let i = expected.bytes().zip(actual.bytes()).position(|(a,b)| a != b).unwrap_or(actual.len().min(expected.len()));
        panic!("diverged at {i}: {:?} vs {:?}", expected.get(i.saturating_sub(60)..i+80), actual.get(i.saturating_sub(60)..i+80));
    }
}

#[test]
fn paint_from_before_cells_were_kept_in_runs_is_still_there() {
    let game = super::new_game();
    game.world.marks.clear();
    let at = Vec2::splat(16.0);
    game.world.marks.daub(at, 0.0, 3, |_| 1.0);
    let saved = snapshot(&game).unwrap();
    let (prefix, tail) = body(&saved).split_once(",cells:").unwrap();
    let (_, suffix) = tail.split_once(')').unwrap();
    let old = sealed(&format!("{prefix},cells:[],paint:[(0,127)]){suffix}"));
    let (same, _) = reopen(&old).unwrap();
    assert_eq!(same.world.marks.paint_at(at), Some((3, 1.0)));
}

#[test]
fn damaged_save_is_rejected_before_loading() {
    let mut data = snapshot(&super::new_game()).unwrap();
    data.pop();
    assert_eq!(resume(&data).err().as_deref(), Some("damaged island save"));
}

#[test]
fn old_door_only_saves_keep_momentum_and_can_still_migrate() {
    let mut game = super::new_game();
    for _ in 0..60 {
        game.tick(&Controls { throttle: 1.0, ..Default::default() }, 0.016);
    }
    let home = game.supper.kitchens[0].house;
    game.at_house(home, Hand::Rover, Event::Mended);
    let saved = snapshot(&game).unwrap();
    let (doors, rest) = body(&saved).split_once(",names:{").unwrap();
    let (_, rest) = rest.split_once('}').unwrap();
    let old = format!("{doors}{rest}");
    let (same, exact) = reopen(&sealed(&old)).unwrap();
    assert!(exact && game.rover.vel.length() > 0.1);
    assert!(snapshot(&same).unwrap() == saved);
    let (migrated, exact) = reopen(&sealed(&old.replace(",works_timer:", ",obsolete:true,works_timer:"))).unwrap();
    assert!(!exact);
    assert_eq!(migrated.pasts.of_house(home), game.pasts.of_house(home));
    assert_eq!(migrated.pasts.of_house(home).len(), 1);
}

#[test]
fn a_house_keeps_its_history_when_another_takes_its_spot() {
    use std::sync::Arc;

    let mut game = super::new_game();
    let first = game.supper.kitchens[0].house;
    let second = game.supper.kitchens[1].house;
    let (a, b) = (game.house_name(first), game.house_name(second));
    assert!(!a.is_empty() && !b.is_empty());
    game.at_house(first, Hand::Rover, Event::Mended);
    game.at_house(second, Hand::Wind, Event::Broken);
    let of_a = game.pasts.of_house(first).to_vec();

    // In the old layout B stood on A's site. The house on B's site is gone.
    let world = Arc::make_mut(&mut game.world);
    for plot in &mut Arc::make_mut(&mut world.plots).all {
        if plot.name == a {
            plot.name = b;
        } else if plot.name == b {
            plot.name = "Former House";
        }
    }
    let (migrated, exact) = reopen(&snapshot(&game).unwrap()).unwrap();
    assert!(!exact);
    assert_eq!(migrated.pasts.of_house(second), of_a);
    assert!(migrated.pasts.of_house(first).is_empty());
}

/// This body under a header of its own, as some other build would have left it.
pub(super) fn sealed(body: &str) -> String {
    format!("Tango island 12\n{:08x}\n{body}", crc32fast::hash(body.as_bytes()))
}

pub(super) fn body(saved: &str) -> &str {
    saved.splitn(3, '\n').nth(2).unwrap()
}

/// The game before this one, more or less: the scenery, the people and the things in
/// another order, somebody it did not have, something it did, and words this one does not know.
#[test]
fn what_was_done_to_an_island_outlasts_a_change_to_the_game() {
    let mut game = super::new_game();
    let at = |tag| tagged(&game.items, tag).unwrap();
    let (motor, hat, board, duck) = (at("rally-motor"), at("hard-hat"), at("board-a"), at("duck"));
    game.place_rover(Vec2::new(2700.0, 2420.0), 1.0);
    game.outfit(&[ItemKind::BushWheel]);
    game.items[hat].pos.x += 10.0;
    // A board is up on the bridge, and somebody has the motor in their arms.
    let up = game.works[0].places[0];
    game.items[board].stand(up.at, up.lie);
    game.items[board].carried = true;
    game.items[motor].carried = true;
    game.clock += 30_000.0;
    let (from, to) = (Vec2::new(2585.0, 2275.0), Vec2::new(2585.0, 2276.0));
    game.world.marks.stroke(from, to, 0.12, 0.3, 1.0);
    let home = game.supper.kitchens[0].house;
    let (rover, hat_at) = (game.rover.pos, game.items[hat].pos);
    let holes: Vec<usize> = game.siding.gaps.iter().map(|g| g.bay).collect();
    assert!(!holes.is_empty());

    // From here on it is only a list to be written down.
    let (first, last) = (game.people[0].name, game.people.last().unwrap().name);
    game.people.reverse();
    let newcomer = game.people.remove(1).name;
    use tango_core::marks::{Maker, Pass, chunk_of};
    for who in [Maker::Person(0), Maker::Rover, Maker::Person(game.people.len())] {
        game.world.marks.sign(from, Pass { who, t: game.clock, way: 0.0 });
    }
    game.items[duck].tag = "swan".into();
    game.items.reverse();
    let world = std::sync::Arc::make_mut(&mut game.world);
    world.obstacles.reverse();
    let moved = world.obstacles.len() - 1 - home;
    game.at_house(moved, Hand::Rover, Event::Mended);
    let mended = game.pasts.of_house(moved).to_vec();

    // Nobody can dance any more, and nobody was called by these numbers before.
    let saved = snapshot(&game).unwrap();
    let told = "news:(all:[(who:0,deed:Danced,at:(1.0,2.0,3.0),when:1.0),(who:0,deed:Helped,at:(1.0,2.0,3.0),when:2.0)";
    assert!(body(&saved).contains("news:(all:[],"), "how is it written now?");
    let old = body(&saved)
        .replacen("news:(all:[", told, 1)
        .replace("now:None", "now:Some(Danced)")
        .replace("doing:Indoors", "doing:Dancing(0.5)")
        .replace(",works_timer:", ",dances:[1,2],works_timer:");
    let (mut open, exactly) = reopen(&sealed(&old)).unwrap();
    assert!(!exactly);

    assert_eq!((open.clock, open.rover.pos), (game.clock, rover));
    assert!(open.rover.spec.holds(Surface::Grass) > 1.2 * RoverSpec::runabout().holds(Surface::Grass), "the bush tyres are still on");
    let thing = |tag| &open.items[tagged(&open.items, tag).unwrap()];
    assert_eq!(thing("hard-hat").pos, hat_at);
    assert_eq!(open.works[0].up(&open.items), 1);
    assert!(!thing("rally-motor").carried, "whoever had it has put it down");
    assert!(tagged(&open.items, "swan").is_none() && !thing("duck").carried);
    assert_eq!(open.pasts.of_house(home), mended);
    assert_eq!(open.siding.gaps.iter().map(|g| g.bay).collect::<Vec<_>>(), holes);
    assert!(open.world.marks.at(2585.0, 2275.5) > 0.0, "the tracks are still there");

    let (x, z) = chunk_of(from);
    let visitors: Vec<_> = open.world.marks.passes(x, z).into_iter().map(|p| p.who).collect();
    assert_eq!(visitors, [Maker::Person(open.people.len() - 1), Maker::Rover]);

    // Everybody is there under their own name, and knows what they can still know.
    assert!(open.people.iter().any(|p| p.name == newcomer));
    assert_eq!((open.people[0].name, open.people.last().unwrap().name), (first, last));
    let knows: Vec<_> = open.people.last().unwrap().news.iter().map(|n| (open.people[n.who].name, format!("{:?}", n.deed))).collect();
    assert_eq!(knows, [(last, "Helped".to_string())]);

    // And it goes on as an island like any other.
    for _ in 0..120 {
        open.tick(&Controls::default(), 0.1);
    }
    assert!(open.rover.pos.distance(rover) < 0.5 && !open.rover.tipped());
    let saved = snapshot(&open).unwrap();
    let (again, exactly) = reopen(&saved).unwrap();
    assert!(exactly && snapshot(&again).unwrap() == saved);
}

#[test]
fn a_reused_cargo_tag_cannot_put_a_duck_in_the_wall() {
    let mut game = super::new_game();
    let duck = tagged(&game.items, "duck").unwrap();
    let a = tagged(&game.items, "board-a").unwrap();
    let b = tagged(&game.items, "board-b").unwrap();
    // In this older stock list the duck's tag belonged to a plank.
    game.items[duck].tag = "old-duck".into();
    game.items[a].tag = "duck".into();
    for (gap, i) in game.siding.gaps.iter_mut().zip([a, b]) {
        let put = &game.siding.bays[gap.bay].put;
        game.items[i].stand(put.at, put.lie);
        game.items[i].carried = true;
        gap.board = Some(i);
    }
    let (mut open, exact) = reopen(&snapshot(&game).unwrap()).unwrap();
    assert!(!exact);
    assert!(!open.siding.has(duck));
    assert!(open.siding.has(b));
    let bay = open.siding.gaps[0].bay;
    assert_eq!(open.board_off(bay, Default::default()), None);
}

#[test]
fn unreadable_spare_does_not_displace_the_wheel_in_use() {
    use tango_core::rover::parts::{Slot, fitted, in_slot};

    let mut game = super::new_game();
    let bush = tagged(&game.items, "bush-wheel-a").unwrap();
    game.fit(bush);
    let saved = snapshot(&game).unwrap();
    let old = body(&saved).replace("kind:RoadWheel,tag:\"road-wheel-a\"", "kind:RetiredWheel,tag:\"road-wheel-a\"");
    let (mut open, exactly) = reopen(&sealed(&old)).unwrap();
    assert!(!exactly);
    assert_eq!(in_slot(&open.items, Slot::Wheel(0)), Some(bush));
    assert_eq!(fitted(&open.items).filter(|(_, slot, _)| *slot == Slot::Wheel(0)).count(), 1);
    let spare = &open.items[tagged(&open.items, "road-wheel-a").unwrap()];
    assert!(!spare.carried && spare.fitted.is_none());

    let start = open.rover.pos;
    for _ in 0..120 {
        open.tick(&Controls { throttle: 0.8, ..Default::default() }, 1.0 / 60.0);
    }
    assert!(open.rover.pos.distance(start) > 2.0 && !open.rover.tipped());
    assert_eq!(in_slot(&open.items, Slot::Wheel(0)), Some(bush));
}

/// Floats and pulsejets used to be one thing to a pair, with one place for either.
#[test]
fn a_pair_that_was_one_thing_is_two_and_still_on_both_sides() {
    use tango_core::glam::{Vec3, Vec3Swizzles};
    use tango_core::rover::parts::{Slot, fitted};

    let mut game = super::new_game();
    let [a, b] = ["float-a", "float-b"].map(|tag| tagged(&game.items, tag).unwrap());
    game.fit(a);
    let jet = tagged(&game.items, "jet-a").unwrap();
    let lies = game.items[jet].pos + Vec3::new(9.0, 0.0, 0.0);
    game.items[jet].pos = lies;
    // One of each is as it was written then, and there was no other.
    let saved = snapshot(&game).unwrap();
    let old = body(&saved)
        .replace("fitted:Some(Left)", "fitted:true").replace("fitted:Some(Motor)", "fitted:true")
        .replace("fitted:None", "fitted:false")
        .replace("kind:Float,tag:\"float-a\"", "kind:Floats,tag:\"floats\"").replace("tag:\"float-b\"", "tag:\"gone-a\"")
        .replace("kind:PulseJet,tag:\"jet-a\"", "kind:PulseJets,tag:\"pulse-jets\"").replace("tag:\"jet-b\"", "tag:\"gone-b\"");
    assert!(old.contains("kind:Floats") && old.contains("kind:PulseJets") && old.contains("fitted:true"));
    let (open, exactly) = reopen(&sealed(&old)).unwrap();
    assert!(!exactly);
    assert_eq!((open.items[a].fitted, open.items[b].fitted), (Some(Slot::Left), Some(Slot::Right)));
    assert_eq!(fitted(&open.items).count(), 8);
    assert_eq!(open.rover.spec.bolts().map(|(_, kind)| kind).collect::<Vec<_>>(), [ItemKind::Float; 2]);
    for tag in ["jet-a", "jet-b"] {
        let it = &open.items[tagged(&open.items, tag).unwrap()];
        assert!(it.fitted.is_none() && it.pos.xz().distance(lies.xz()) < 0.3, "{tag} at {}", it.pos);
    }
}

/// Four wheels used to be one thing, a frame had two more built in, and the bed was the rover's own.
#[test]
fn wheels_that_were_one_thing_are_each_on_their_own_hub() {
    use tango_core::rover::parts::{Slot, fitted, in_slot};

    let mut game = super::new_game();
    let frame = tagged(&game.items, "ladder-frame").unwrap();
    game.fit(frame);
    let (road, bush) = (tagged(&game.items, "road-wheel-a").unwrap(), tagged(&game.items, "bush-wheel-a").unwrap());
    let lies = game.items[bush].pos;
    game.items[road].pos = lies;
    let mut old = body(&snapshot(&game).unwrap()).to_string();
    // The first of each is the whole of them, as it was written then, and there was nothing else.
    for (now, then) in [("RoadWheel,tag:\"road-wheel-a", "RoadTyres,tag:\"road-tyres"), ("BushWheel,tag:\"bush-wheel-a", "BushTyres,tag:\"bush-tyres")] {
        assert!(old.contains(now));
        old = old.replace(now, then);
    }
    let (at_road, at_bush) = (old.find("kind:RoadTyres").unwrap(), old.find("kind:BushTyres").unwrap());
    let (a, b) = (old[at_road..].find("fitted:").unwrap() + at_road, old[at_bush..].find("fitted:").unwrap() + at_bush);
    // The bush ones were on, and the others lay about.
    assert!(b < a && old[a..].starts_with("fitted:Some(Wheel(0))") && old[b..].starts_with("fitted:None"));
    old.replace_range(a..a + "fitted:Some(Wheel(0))".len(), "fitted:None");
    old.replace_range(b..b + "fitted:None".len(), "fitted:Some(Tyres)");
    for tag in ["road-wheel-b", "road-wheel-c", "road-wheel-d", "bush-wheel-b", "bush-wheel-c", "bush-wheel-d", "frame-wheel-a", "frame-wheel-b", "flatbed"] {
        old = old.replace(&format!("tag:\"{tag}\""), "tag:\"not yet\"");
    }
    let (mut open, exactly) = reopen(&sealed(&old)).unwrap();
    assert!(!exactly);
    let on: Vec<_> = (0..6).map(|k| open.items[in_slot(&open.items, Slot::Wheel(k)).unwrap()].kind).collect();
    assert_eq!(on, [[ItemKind::BushWheel; 4].as_slice(), &[ItemKind::RoadWheel; 2]].concat());
    assert!(in_slot(&open.items, Slot::Bed).is_some() && fitted(&open.items).count() == 9);
    for tag in ["road-wheel-a", "road-wheel-d"] {
        let it = &open.items[tagged(&open.items, tag).unwrap()];
        assert!(it.fitted.is_none() && !it.carried && it.pos.distance(lies) < 0.8, "{tag} at {}", it.pos);
    }
    for _ in 0..60 {
        open.tick(&Controls::default(), 1.0 / 60.0);
    }
    assert_eq!(open.rover.grounded_wheels(), 6);
}

#[test]
fn a_retired_spare_leaves_the_motor_in_chompys_grip() {
    use tango_core::chompy::Task;
    use tango_core::rover::parts::{Slot, in_slot};

    let mut game = super::new_game();
    let motor = tagged(&game.items, "stock-motor").unwrap();
    let wait = |game: &mut Game| {
        for _ in 0..120 {
            game.tick(&Controls::default(), 1.0 / 60.0);
        }
    };
    wait(&mut game);
    game.arm.chompy.start(Task::Strip(motor));
    wait(&mut game);
    assert_eq!(game.arm.held.unwrap().item, motor);

    let saved = snapshot(&game).unwrap();
    let old = body(&saved).replacen("kind:BushWheel", "kind:RetiredWheel", 1);
    let (mut open, exact) = reopen(&sealed(&old)).unwrap();
    assert!(!exact);
    assert_eq!(in_slot(&open.items, Slot::Motor), None);
    assert_eq!(open.rover.spec.pull, 0.0);
    wait(&mut open);
    assert_eq!(open.arm.held.unwrap().item, motor);
    open.arm.chompy.start(Task::Fit(Slot::Motor));
    wait(&mut open);
    assert_eq!(in_slot(&open.items, Slot::Motor), Some(motor));
    assert!(open.arm.held.is_none() && open.rover.spec.pull > 0.0);
}

/// What somebody took off stays off when the game changes.
#[test]
fn a_rover_in_pieces_opens_in_pieces() {
    use tango_core::rover::parts::fitted;

    let mut game = super::new_game();
    for tag in ["road-wheel-b", "stock-motor", "flatbed"] {
        let i = tagged(&game.items, tag).unwrap();
        (game.items[i].fitted, game.items[i].carried) = (None, false);
        game.items[i].pos.x += 3.0;
    }
    let old = body(&snapshot(&game).unwrap()).replace(",works_timer:", ",dances:[1,2],works_timer:");
    let (open, exactly) = reopen(&sealed(&old)).unwrap();
    assert!(!exactly);
    assert_eq!(fitted(&open.items).count(), 3);
    assert_eq!((open.rover.spec.tyres().count(), open.rover.spec.pull), (3, 0.0));
}

/// With most of it past reading it is still that island, at that hour.
#[test]
fn an_island_with_hardly_anything_left_of_it_opens() {
    let game = super::new_game();
    let old = r#"((doors:{}),((world:(42,0.0,0.0,Nothing),clock:777600.0,rover:Gone(3),items:[(tag:"hard-hat",kind:Bonnet),"?"],people:[(name:"Nobody")])))"#;
    let (open, exactly) = reopen(&sealed(old)).unwrap();
    assert!(!exactly);
    assert_eq!((open.day(), open.people.len(), open.items.len()), (9, game.people.len(), game.items.len()));
    assert!(reopen(&sealed("((doors:{}),((clock:1.0)))")).is_err(), "nobody can tell which island");
}

/// Where the ground has been raised, what stood on it comes up too.
#[test]
fn nothing_is_left_under_the_ground() {
    let mut game = super::new_game();
    let board = tagged(&game.items, "board-a").unwrap();
    let (rover, lay) = (game.rover.pos.y, game.items[board].pos.y);
    game.rover.pos.y -= 5.0;
    game.items[board].pos.y -= 5.0;
    let saved = snapshot(&game).unwrap();
    let old = body(&saved).replace(",works_timer:", ",dances:0,works_timer:");
    let (open, exact) = reopen(&sealed(&old)).unwrap();
    assert!(!exact);
    // The whole record parsed, but did not match. Keep the same land
    // through migration without sharing any live tracks.
    assert!(std::sync::Arc::ptr_eq(&game.world.plots, &open.world.plots));
    assert!(!std::sync::Arc::ptr_eq(&game.world.marks, &open.world.marks));
    assert!((open.rover.pos.y - rover).abs() < 0.2);
    let lies = open.items[tagged(&open.items, "board-a").unwrap()].pos.y;
    assert!((lies - lay).abs() < 0.3, "{lies} not {lay}");
}

#[test]
fn borrowed_and_stray_umbrellas_follow_their_tags_across_builds() {
    use tango_core::people::brolly::Keeping;
    let mut game = super::new_game();
    game.tick(&Controls::default(), 0.05);
    let other = game.umbrellas.all[3].house;
    let who = game.people.iter().position(|p| p.house == Some(other)).unwrap();
    let stray = game.umbrellas.all[0].item.unwrap();
    let at = game.rover.pos + tango_core::glam::Vec3::Y;
    game.items[stray].pos = at;
    game.items[stray].carried = false;
    let all = &mut game.umbrellas.all;
    let tags = [all[0].tag, all[1].tag, all[2].tag];
    all[0].at = Keeping::Loose;
    all[0].up = 1.0;
    all[1].at = Keeping::Hand;
    // The third was already left at the neighbour's door.
    all[2].house = other;
    game.people.reverse();
    for u in &mut all[..2] {
        u.who = Some(game.people.len() - 1 - who);
    }
    all.reverse();
    game.items.reverse();

    let (mut open, exact) = reopen(&snapshot(&game).unwrap()).unwrap();
    assert!(!exact);
    let [loose, borrowed, left] = tags.map(|tag| tagged(&open.items, tag).unwrap());
    let u = open.umbrellas.of(loose).unwrap();
    assert_eq!((u.at, u.up, u.who), (Keeping::Loose, 1.0, Some(who)));
    assert_eq!(open.items[loose].pos, at);
    for k in [borrowed, left] {
        let u = open.umbrellas.of(k).unwrap();
        assert_eq!((u.at, u.house), (Keeping::Door, other));
        assert!(open.items[k].carried);
    }
    assert!(open.items[borrowed].pos.distance(open.items[left].pos) > 0.15);
    open.tick(&Controls::default(), 0.05);
    assert!(!open.items[loose].carried && open.items[loose].pos.distance(at) < 0.3);
    assert!(reopen(&snapshot(&open).unwrap()).unwrap().1);
}

#[test]
fn old_seat_and_flume_boards_do_not_overlap_their_replacements() {
    let mut game = super::new_game();
    let seat = tagged(&game.items, "board-a").unwrap();
    let floor = tagged(&game.items, "board-b").unwrap();
    let stock = [seat, floor].map(|i| game.items[i].pos);
    let f = tango_core::island::simmer::Flume::of(&game.world).unwrap();
    game.items[seat].pos = game.swing.hung.unwrap().seat(0.4);
    game.items[floor].pos = f.at(f.board(3), 0.0, -game.items[floor].half.y);
    for i in [seat, floor] {
        game.items[i].carried = true;
    }
    // The bath and the table each kept their own account of who had been, too.
    let saved = snapshot(&game).unwrap();
    let old = body(&saved)
        .replacen("sitting:(", "simmer:(fill:1.0,run:8.0,weary:[],knows:[1,2],been:[2],bathers:[],left:{2:4000.0},ask:0.0),unheard_of:(", 1)
        .replacen("pieces:[", "sitters:[],knows:[3,4],been:[4],left:{},pieces:[", 1);
    let (open, exact) = reopen(&sealed(&old)).unwrap();
    assert!(!exact);
    assert_eq!([seat, floor].map(|i| open.items[i].pos), stock);
    let been = |kind| {
        let mind = &open.sitting.places[open.sitting.find(kind).unwrap()].mind;
        (mind.knows.iter().copied().collect::<Vec<_>>(), mind.been.iter().copied().collect::<Vec<_>>())
    };
    assert_eq!(been(Kind::Bath), (vec![1, 2], vec![2]));
    assert_eq!(been(Kind::Table(0)), (vec![3, 4], vec![4]));
}

#[test]
fn new_stock_joins_a_moving_island_once_without_renumbering_it() {
    let mut game = super::new_game();
    // A build before the duck and the rally motor. Take them out before
    // anyone gets moving, so every later reference uses the old numbering.
    let new = ["duck", "rally-motor"];
    game.items.retain(|it| !new.contains(&it.tag.as_ref()));
    let drive = Controls { throttle: 0.9, steer: 0.2, ..Default::default() };
    for _ in 0..90 {
        game.tick(&drive, 0.016);
    }
    let before = game.items.len();
    let (mut open, exact) = reopen(&Checkpoint::capture(&game).encode().unwrap()).unwrap();
    assert!(exact && open.rover.vel.length() > 0.1);
    assert_eq!(open.items.len(), before + new.len());
    for tag in new {
        assert!(tagged(&open.items, tag).unwrap() >= before);
    }
    game.items.extend(open.items[before..].iter().cloned());
    for _ in 0..60 {
        game.tick(&drive, 0.016);
        open.tick(&drive, 0.016);
    }
    let saved = snapshot(&open).unwrap();
    assert!(saved == snapshot(&game).unwrap());
    let (again, exact) = reopen(&saved).unwrap();
    assert!(exact && snapshot(&again).unwrap() == saved);
}

#[test]
fn extra_wheels_survive_both_resume_and_migration() {
    use tango_core::rover::parts::{Slot, in_slot};
    let mut game = super::new_game();
    game.outfit(&[ItemKind::LadderFrame, ItemKind::BushWheel]);
    let wheels = |g: &Game| (0..6).map(|n| g.items[in_slot(&g.items, Slot::Wheel(n)).unwrap()].kind).collect::<Vec<_>>();
    assert!(game.items.iter().any(|it| it.tag.is_empty()));
    let saved = snapshot(&game).unwrap();
    let (same, exact) = reopen(&saved).unwrap();
    assert!(exact && snapshot(&same).unwrap() == saved);
    let old = body(&saved).replace(",works_timer:", ",obsolete:true,works_timer:");
    let (updated, exact) = reopen(&sealed(&old)).unwrap();
    assert!(!exact);
    assert_eq!(wheels(&updated), vec![ItemKind::BushWheel; 6]);
    assert_eq!(updated.items.len(), game.items.len());
}

#[test]
fn an_island_without_household_umbrellas_keeps_its_live_references() {
    use tango_core::people::brolly::TAGS;
    let mut game = super::new_game();
    game.items.retain(|it| !TAGS.contains(&it.tag.as_ref()));
    game.umbrellas.all.clear();
    let drive = Controls { throttle: 0.9, ..Default::default() };
    for _ in 0..60 {
        game.tick(&drive, 0.016);
    }
    let (mut open, exact) = reopen(&snapshot(&game).unwrap()).unwrap();
    assert!(exact);
    assert_eq!(open.rover.vel, game.rover.vel);
    assert_eq!(open.items.len(), game.items.len() + TAGS.len());
    open.tick(&drive, 0.016);
    for tag in TAGS {
        let item = tagged(&open.items, tag).unwrap();
        assert!(item >= game.items.len());
        assert_eq!(open.umbrellas.of(item).unwrap().tag, tag);
    }
}

#[test]
fn kolikko_is_collected_once_and_stays_spent_across_updates() {
    use tango_core::chompy::Task;
    let mut game = super::new_game();
    let i = tagged(&game.items, "kolikko-a").unwrap();
    let settle = |game: &mut Game| {
        for _ in 0..120 { game.tick(&Controls::default(), 1.0 / 60.0); }
    };
    settle(&mut game);
    assert_eq!(game.wallet.balance(), 0);
    game.arm.chompy.start(Task::Fetch(i));
    settle(&mut game);
    assert_eq!(game.wallet.balance(), 1, "{:?} {:?}", game.arm.chompy, game.items[i].pos - game.rover.pos);
    assert!(game.arm.held.is_none() && game.items[i].carried);
    assert!(game.wallet.credit(4));
    assert!(game.wallet.try_spend(1));
    let data = Checkpoint::capture(&game).encode().unwrap();
    let old = body(&data).replace(",works_timer:", ",obsolete:true,works_timer:");
    let current = reopen(&data).unwrap();
    let migrated = reopen(&sealed(&old)).unwrap();
    assert!(current.1 && !migrated.1);
    for (mut back, exact) in [current, migrated] {
        let i = tagged(&back.items, "kolikko-a").unwrap();
        assert!(back.items[i].carried, "exact {exact}");
        assert_eq!(back.wallet.balance(), 4);
        settle(&mut back);
        assert_eq!(back.wallet.balance(), 4);
        assert_eq!(back.pickup_seconds, 0.0);
    }
    let legacy = body(&data).replace("wallet:4,", "");
    assert_eq!(resume(&sealed(&legacy)).unwrap().wallet.balance(), 0);
}

#[test]
fn rear_deck_migrates_once_with_its_frame() {
    use tango_core::rover::parts::Slot;
    use tango_core::cargo::ADRIFT;
    for state in ["loose", "stored", "fitted"] {
        let mut game = super::new_game();
        let frame = tagged(&game.items, "ladder-frame").unwrap();
        game.fit(frame);
        game.builds.push(game.current_build());
        if state != "fitted" { game.remove(frame); }
        if state == "stored" {
            game.items[frame].carried = true;
            game.items[frame].pos = ADRIFT;
        }
        let now = snapshot(&game).unwrap();
        let old = body(&now).replace("rear-deck", "retired-part").replace("rear_bed:None,", "");
        let migrated = resume(&sealed(&old)).unwrap();
        let again = resume(&snapshot(&migrated).unwrap()).unwrap();
        let deck = tagged(&again.items, "rear-deck").unwrap();
        assert_eq!(again.items.iter().filter(|i| i.kind == ItemKind::RearDeck).count(), 1);
        assert_eq!(again.items[deck].fitted, (state == "fitted").then_some(Slot::RearBed));
        assert_eq!(again.stored_parts().any(|j| j == deck), state == "stored");
        assert_eq!(again.builds[0].at(Slot::RearBed), Some(ItemKind::RearDeck));
        let bare = resume(&now).unwrap();
        assert_eq!(bare.builds[0].at(Slot::RearBed), None);
        assert_eq!(bare.rover.spec.rear_bed, None);
    }
}
