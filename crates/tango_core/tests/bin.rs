// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The tool bin on the lid, and the hammer out of it.

use tango_core::cargo::{Item, ItemKind};
use tango_core::chompy::Task;
use tango_core::game::events::{BinEvent, WallEvent};
use tango_core::game::{Event, Game, bin};
use tango_core::glam::{Vec3, Vec3Swizzles};
use tango_core::island;
use tango_core::kit::{Fitting, Mount, Spot, Turn};
use tango_core::ledger::Deed;
use tango_core::people::heading_to;
use tango_core::rover::Controls;
use tango_core::walls::{self, Fix};
use tango_core::world::Look;

const IDLE: Controls = Controls { throttle: 0.0, steer: 0.0, handbrake: true, reach: 0.0, wrist: 0.0 };

fn run(game: &mut Game, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&IDLE, 1.0 / 60.0);
    }
}

fn until(game: &mut Game, limit: f32, done: impl Fn(&Game) -> bool) -> bool {
    (0..(limit * 60.0) as usize).any(|_| {
        game.tick(&IDLE, 1.0 / 60.0);
        done(game)
    })
}

fn of(game: &Game, kind: ItemKind) -> usize {
    game.item_of(kind).unwrap()
}

/// Outside the depot with a bin on the lid.
fn with_bin() -> Game {
    let mut game = crate::new_game();
    game.own_all();
    assert!(game.fit_tagged("kit-bin"));
    game.arm.chompy.on = true;
    run(&mut game, 1.0);
    game
}

/// One of these within Chompy's reach, and then in its beak.
fn fetch(game: &mut Game, i: usize) {
    let r = &game.rover;
    let at = r.pos + r.rot * game.arm.spec.base + r.rot * Vec3::new(0.6, 0.0, 0.0);
    let (tag, kind) = (game.items[i].tag, game.items[i].kind);
    game.items[i] = Item::on_ground(kind, &game.world, at.x, at.z, 0.0).tagged(tag);
    game.arm.chompy.start(Task::Fetch(i));
    assert!(until(game, 4.0, |g| g.arm.held.is_some_and(|h| h.item == i) && g.arm.chompy.task == Task::Carry), "{kind:?} {:?}", game.arm.chompy);
}

fn stow(game: &mut Game) {
    game.work_bin().unwrap();
    assert!(until(game, 4.0, |g| g.arm.held.is_none()), "{:?}", game.arm.chompy);
    run(game, 1.0);
}

fn draw(game: &mut Game, i: usize) {
    while game.bin.next() != Some(i) {
        game.turn_bin(1);
    }
    game.work_bin().unwrap();
    let out = until(game, 4.0, |g| g.arm.held.is_some_and(|h| h.item == i) && g.arm.chompy.task == Task::Carry);
    assert!(out, "{:?} {:?}", game.items[i].kind, game.arm.chompy);
}

#[test]
fn chompy_puts_small_things_in_and_takes_them_out_again() {
    let mut game = with_bin();
    let (hammer, bottle, tub) = (of(&game, ItemKind::Hammer), of(&game, ItemKind::Bottle), of(&game, ItemKind::FlourTub));
    assert_eq!(game.bin.things().collect::<Vec<_>>(), [hammer]);
    fetch(&mut game, bottle);
    stow(&mut game);
    assert_eq!(game.bin.things().collect::<Vec<_>>(), [hammer, bottle]);
    // Standing up, side by side, inside the sides.
    let middle = game.items[of(&game, ItemKind::ToolBin)].pos;
    for i in [hammer, bottle] {
        let local = game.rover.rot.inverse() * (game.items[i].pos - middle);
        assert!(local.x.abs() < bin::LONG * 0.5 && local.z.abs() < 0.01, "{local}");
    }
    assert!(game.items[hammer].pos.distance(game.items[bottle].pos) > 0.05);
    assert!(game.aboard(bottle));
    for i in [hammer, bottle] {
        draw(&mut game, i);
        assert!(!game.binned(i) && !game.items[i].carried);
        run(&mut game, 1.0);
        assert!(game.arm.held.is_some_and(|h| h.item == i) && game.rover.up().y > 0.98);
        stow(&mut game);
        assert!(game.binned(i));
    }
    // A flour tub is too fat for it, and stays in the claw.
    fetch(&mut game, tub);
    assert_eq!(game.work_bin(), Err("TOO BIG FOR THE BIN"));
    run(&mut game, 0.5);
    assert!(game.arm.held.is_some_and(|h| h.item == tub));
}

#[test]
fn it_is_full_when_there_is_no_room_or_it_is_heavy_enough() {
    let mut game = with_bin();
    let of_kind = |game: &Game, kind| (0..game.items.len()).filter(|&i| game.items[i].kind == kind).collect::<Vec<_>>();
    let stones = of_kind(&game, ItemKind::Stone);
    fetch(&mut game, stones[0]);
    stow(&mut game);
    // A second one would fit beside it, and is more than the bin bears.
    let (long, kg) = game.bin.load(&game.items);
    assert!(long < bin::LONG && kg > 5.0);
    assert_eq!(game.no_room_for(stones[1]), Some("TOO HEAVY FOR THE BIN  with what is in it"));
    let parcel = of(&game, ItemKind::Parcel);
    assert_eq!(game.no_room_for(parcel), Some("NO ROOM LEFT IN THE BIN"));
    assert!(game.no_room_for(of(&game, ItemKind::Crane)).is_some());
}

#[test]
fn what_is_in_it_weighs_on_the_rover_and_stays_in_on_a_bad_road() {
    let mut game = with_bin();
    let stone = of(&game, ItemKind::Stone);
    let load = |g: &Game| g.rover.wheels.iter().map(|w| w.load).sum::<f32>();
    run(&mut game, 3.0);
    let before = load(&game);
    fetch(&mut game, stone);
    stow(&mut game);
    run(&mut game, 3.0);
    let more = load(&game) - before;
    assert!((more - game.items[stone].mass * 9.81).abs() < 8.0, "{more:.1} N");
    for k in 0..240 {
        let steer = if k / 40 % 2 == 0 { 1.0 } else { -1.0 };
        game.tick(&Controls { throttle: 1.0, steer, ..Default::default() }, 1.0 / 60.0);
    }
    assert!(game.binned(stone) && game.items[stone].pos.distance(game.rover.pos) < 0.7);
}

#[test]
fn a_save_keeps_what_is_in_it_and_an_old_one_has_the_hammer() {
    let mut game = with_bin();
    let (hammer, bottle) = (of(&game, ItemKind::Hammer), of(&game, ItemKind::Bottle));
    fetch(&mut game, bottle);
    stow(&mut game);
    draw(&mut game, hammer);
    let mut again = crate::new_game();
    again.load(&game.save()).unwrap();
    assert_eq!(again.bin.things().collect::<Vec<_>>(), [bottle]);
    assert!(again.arm.held.is_some_and(|h| h.item == hammer) && again.rover.spec.bin);
    assert!(again.items[bottle].carried && again.items[bottle].pos.distance(game.items[bottle].pos) < 0.02);

    let mut text: serde_json::Value = serde_json::from_str(&crate::new_game().save()).unwrap();
    text.as_object_mut().unwrap().remove("bin").unwrap();
    let mut old = crate::new_game();
    old.load(&text.to_string()).unwrap();
    assert_eq!(old.bin.things().collect::<Vec<_>>(), [hammer]);
}

#[test]
fn it_goes_into_the_stores_with_what_is_in_it() {
    let mut game = crate::new_game();
    let hall = game.world.plots.halls[0];
    game.place_rover(hall.centre, 0.0);
    run(&mut game, 1.0);
    let (it, hammer) = (of(&game, ItemKind::ToolBin), of(&game, ItemKind::Hammer));
    let price = game.owing(it).unwrap();
    let at = Fitting::Bin.nearest(Mount::new(0, 11, Turn::Nose), &game.rover.spec).unwrap();
    assert!(game.bench_put(it, Spot::At(at)).is_err());
    game.stores.credit = price;
    game.bench_put(it, Spot::At(at)).unwrap();
    run(&mut game, 0.2);
    assert_eq!(game.stores.credit, 0);
    assert!(game.items[hammer].pos.distance(game.rover.pos) < 0.7);
    game.bench_put(it, Spot::Ground).unwrap();
    run(&mut game, 0.2);
    assert!(game.in_store(it) && game.binned(hammer) && game.items[hammer].pos.distance(game.rover.pos) > 50.0);
    assert!(game.work_bin().is_err());
}

/// Beside a hole in the end wall of Maro's lean-to, the hammer in hand.
fn at_a_hole() -> (Game, usize) {
    let mut game = with_bin();
    let who = island::MARO;
    let door = game.people[who].door;
    let ob = (0..game.world.obstacles.len())
        .filter(|&k| game.world.obstacles[k].look == Look::Leanto)
        .min_by(|&a, &b| {
            let off = |k: usize| game.world.obstacles[k].centre.xz().distance(door);
            off(a).total_cmp(&off(b))
        })
        .unwrap();
    let h = game.break_wall(ob, 3, 0.0, 20.0).unwrap();
    let o = &game.world.obstacles[ob];
    let (sill, out) = (game.holes[h].sill(o), game.holes[h].facing(o).0);
    game.place_rover((sill + out * 0.95).xz(), heading_to(-out.xz()));
    run(&mut game, 1.0);
    let hammer = of(&game, ItemKind::Hammer);
    draw(&mut game, hammer);
    (game, h)
}

/// Keep the button down, looking at a point, until something is so.
fn hammer(game: &mut Game, limit: f32, at: impl Fn(&Game) -> Vec3, done: impl Fn(&Game) -> bool) -> bool {
    let eye = game.rover.pos + game.rover.rot * Vec3::new(0.0, 1.3, 1.6);
    (0..(limit * 60.0) as usize).any(|_| {
        let mark = game.hammer_mark(eye, (at(game) - eye).normalize());
        game.hammer_at(mark);
        game.tick(&IDLE, 1.0 / 60.0);
        done(game)
    })
}

fn gap(game: &Game, h: usize) -> Vec3 {
    game.holes[h].sill(&game.world.obstacles[game.holes[h].ob]) + Vec3::Y * walls::GAP.y * 0.5
}

#[test]
fn a_hole_can_be_boarded_over_with_the_hammer() {
    let (mut game, h) = at_a_hole();
    assert!(game.holes[h].known.is_some(), "he heard it go");
    // Nothing to nail up yet.
    let eye = game.rover.pos + Vec3::Y * 1.5;
    let mark = game.hammer_mark(eye, (gap(&game, h) - eye).normalize()).unwrap();
    assert!(mark.reach && mark.wants.is_some(), "{mark:?}");
    hammer(&mut game, 3.0, |g| gap(g, h), |_| false);
    assert_eq!((game.holes[h].fix, game.holes[h].progress), (Fix::Open, 0.0));

    let boards = of(&game, ItemKind::Boards);
    let (at, lie) = game.holes[h].lay(&game.world);
    game.items[boards].stand(at + Vec3::Y * 0.02, lie);
    game.events.clear();
    let done = hammer(&mut game, 60.0, |g| gap(g, h), |g| !g.holes[h].open());
    let hole = game.holes[h];
    let blows = game.events.iter().filter(|e| matches!(e, Event::Bin(BinEvent::Blow(_)))).count();
    assert!(done, "{:.2} after {blows} blows, {:?}", hole.progress, game.arm.chompy);
    assert!(hole.yours() && (30..40).contains(&blows), "{blows} blows");
    assert!(game.events.contains(&Event::Wall(WallEvent::Mended(h))));
    assert!(game.ledger.entries.iter().any(|e| e.deed == Deed::Nailed(h)));
    assert!(!game.items[boards].carried);
    // Let go, and the hammer goes back where it lives.
    game.hammer_at(None);
    run(&mut game, 1.5);
    stow(&mut game);
    assert_eq!(game.bin.things().len(), 1);
    assert!(game.rover.up().y > 0.95);
}

#[test]
fn a_bent_wheel_is_knocked_true_anywhere() {
    for wheel in 0..4 {
        let mut game = with_bin();
        assert!(!game.at_post() || game.rover.worst_wheel().is_none());
        let it = of(&game, ItemKind::Hammer);
        draw(&mut game, it);
        game.rover.wheels[wheel].bent = 0.08;
        let mark = game.hammer_mark(game.rover.hub(wheel) + Vec3::Y * 2.0, Vec3::NEG_Y).unwrap();
        assert!(mark.reach, "wheel {wheel}: {mark:?}");
        // From the driver's usual view, which is over the rover and ahead.
        let eye = game.rover.pos + game.rover.rot * Vec3::new(0.0, 1.0, 2.4);
        let ahead = game.rover.rot * Vec3::new(0.0, -0.19, -0.98);
        assert_eq!(game.hammer_mark(eye, ahead).unwrap().on, tango_core::game::hammer::Work::Wheel(wheel));
        let done = (0..900).any(|_| {
            let mark = game.hammer_mark(game.rover.hub(wheel) + Vec3::Y * 2.0, Vec3::NEG_Y);
            game.hammer_at(mark);
            game.tick(&IDLE, 1.0 / 60.0);
            game.rover.wheels[wheel].bent == 0.0
        });
        assert!(done, "wheel {wheel} still {:.3} out, {:?}", game.rover.wheels[wheel].bent, game.arm.chompy);
        assert!(game.events.contains(&Event::Bin(BinEvent::Trued(wheel))) && game.rover.up().y > 0.95);
    }
}

#[test]
fn a_loose_thing_is_knocked_along() {
    let mut game = with_bin();
    let hammer_it = of(&game, ItemKind::Hammer);
    draw(&mut game, hammer_it);
    let r = &game.rover;
    let at = r.pos + r.rot * Vec3::new(0.0, 0.0, -0.95);
    let i = of(&game, ItemKind::OilDrum);
    game.items[i] = Item::on_ground(ItemKind::OilDrum, &game.world, at.x, at.z, 0.0).tagged(game.items[i].tag);
    run(&mut game, 0.3);
    let from = game.items[i].pos;
    hammer(&mut game, 4.0, |g| g.items[i].pos, |g| g.items[i].pos.distance(from) > 0.2);
    assert!(game.items[i].pos.distance(from) > 0.2,"{:?} {:?}", game.bin.mark, game.arm.chompy);
}
