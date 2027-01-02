// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Chompy's button: parts in and out of his mouth, throws and hauls.
use super::*;

fn pick_up_part(kind: tango_core::cargo::ItemKind) -> (App, usize) {
    use tango_core::cargo::Item;
    let mut app = desk();
    follow_rover(&mut app);
    frames(&mut app, 60);
    let game = &mut app.world_mut().resource_mut::<Play>().game;
    let i = game.items.iter().position(|it| it.kind == kind && !it.carried).unwrap();
    let at = game.rover.pos + game.rover.forward() * 0.9;
    let it = Item::on_ground(kind, &game.world, at.x, at.z, 0.0);
    game.items[i].stand(it.pos, it.rot);
    frames(&mut app, 20);
    hold(&mut app, "CLICK", 0.1);
    frames(&mut app, 150);
    assert_eq!(play(&app).game.arm.held.unwrap().item, i);
    (app, i)
}

#[test]
fn chompy_pairs_a_spare_with_one_wheel_and_leaves_the_other_side_free() {
    use tango_core::{cargo::ItemKind, rover::parts::{Slot, in_slot}};
    let (mut app, spare) = pick_up_part(ItemKind::RoadWheel);
    assert_eq!(play(&app).chomp.slot, Some(Slot::Twin(2)));
    hold(&mut app, "SPACE", 0.1);
    assert_eq!(play(&app).chomp.slot, Some(Slot::Twin(3)));
    hold(&mut app, "CLICK", 0.1);
    frames(&mut app, 150);
    let game = &play(&app).game;
    assert_eq!(game.items[spare].fitted, Some(Slot::Twin(3)));
    let inner = in_slot(&game.items, Slot::Wheel(3)).unwrap();
    assert!(!game.could_strip().any(|(i, _)| i == inner));
    assert!(game.could_strip().any(|(i, _)| i == spare));
    let jet = game.item_of(ItemKind::PulseJet).unwrap();
    assert_eq!(game.slots_for(jet).collect::<Vec<_>>(), [Slot::Left, Slot::Tail]);
}

#[test]
fn swap_the_motor_back_or_look_away_to_keep_it_loose() {
    use tango_core::{cargo::ItemKind, rover::parts::Slot};
    let (mut app, i) = pick_up_part(ItemKind::RallyMotor);
    hold(&mut app, "CLICK", 0.1);
    frames(&mut app, 120);
    assert_eq!(play(&app).game.items[i].fitted, Some(Slot::Motor));
    assert!(crate::hints::wanted(play(&app), false).iter().any(|h| h.does == "swap back"));
    hold(&mut app, "SPACE", 0.1);
    assert_eq!(play(&app).chomp.slot, Some(Slot::Motor));
    hold(&mut app, "LOOK400x0", 0.3);
    frames(&mut app, 25);
    assert!(play(&app).chomp.slot.is_none());
    hold(&mut app, "SPACE", 0.1);
    hold(&mut app, "CLICK", 0.1);
    frames(&mut app, 120);
    assert_eq!(play(&app).game.arm.held.unwrap().item, i);
}

#[test]
fn choose_a_hub_and_swap_again_without_putting_the_wheel_down() {
    use tango_core::{cargo::ItemKind, rover::parts::Slot};
    let (mut app, i) = pick_up_part(ItemKind::BushWheel);
    let check = |app: &App, hub| {
        let p = play(app);
        let hints = crate::hints::wanted(p, false);
        assert_eq!(hints[1].key, if p.by_pad { "B" } else { "SPACE" });
        assert_eq!(hints[1].does, "next mount");
        assert_eq!(p.chomp.slot, Some(Slot::Wheel(hub)));
    };
    check(&app, 0);
    hold(&mut app, "SPACE", 0.1);
    check(&app, 1);
    pad_with(&mut app, |raw| raw.set(Btn::B, true), 6);
    frames(&mut app, 20);
    check(&app, 2);
    pad_with(&mut app, |raw| raw.set(Btn::Rb, true), 6);
    frames(&mut app, 150);
    assert_eq!(play(&app).game.items[i].fitted, Some(Slot::Wheel(2)));
    assert!(play(&app).chomp.slot.is_none());
    hold(&mut app, "SPACE", 0.1);
    check(&app, 2);
    hold(&mut app, "CLICK", 0.1);
    frames(&mut app, 150);
    assert_eq!(play(&app).game.arm.held.unwrap().item, i);
    assert!(play(&app).game.items[i].fitted.is_none());
}

#[test]
fn finish_fitting_after_the_stock_list_changes() {
    use tango_core::{cargo::Item, game::save::{snapshot, reopen}, island::tagged};
    let mut app = desk();
    // A save from before another part arrived on the island.
    app.world_mut().resource_mut::<Play>().game.items.retain(|it| it.tag != "rally-motor");
    follow_rover(&mut app);
    frames(&mut app, 60);
    let game = &mut app.world_mut().resource_mut::<Play>().game;
    let hat = tagged(&game.items, "hard-hat").unwrap();
    let at = game.rover.pos + game.rover.forward() * 0.9;
    let it = Item::on_ground(game.items[hat].kind, &game.world, at.x, at.z, 0.0);
    game.items[hat].stand(it.pos, it.rot);
    frames(&mut app, 20);
    hold(&mut app, "CLICK", 0.1);
    // Reload while Chompy is reaching. No second click.
    let game = &play(&app).game;
    assert!(game.arm.held.is_none());
    let (game, exact) = reopen(&snapshot(game).unwrap()).unwrap();
    assert!(exact && tagged(&game.items, "rally-motor").is_some());
    let mut app = desk_with(Play::new(game, true));
    follow_rover(&mut app);
    frames(&mut app, 120);
    let game = &mut app.world_mut().resource_mut::<Play>().game;
    assert_eq!(game.arm.held.map(|h| h.item), Some(hat));

    // A later build replaces an object and the hat changes number.
    let other = tagged(&game.items, "duck").unwrap();
    game.items.swap(hat, other);
    game.items[hat].tag = "retired-duck".into();
    game.arm.held.as_mut().unwrap().item = other;
    let (game, exact) = reopen(&snapshot(game).unwrap()).unwrap();
    assert!(!exact);
    let mut next = desk_with(Play::new(game, true));
    follow_rover(&mut next);
    hold(&mut next, "W", 0.45);
    hold(&mut next, "SPACE", 1.5);
    assert!(play(&next).game.parked());
    assert!(play(&next).game.arm.chompy.eager);
    assert_eq!(play(&next).game.arm.held.map(|h| h.item), Some(hat));
    hold(&mut next, "CLICK", 0.1);
    frames(&mut next, 120);
    assert!(play(&next).game.items[hat].fitted.is_some());
}

#[test]
fn aim_mid_swing() {
    use tango_core::{cargo::{Item, ItemKind}, chompy::Task, game::Game, world::{Surface, World}};

    let world = World::bench(Surface::Asphalt, 0.0, 0.0);
    let mut app = desk_with(Play::new(Game::in_world(world.into(), Vec2::splat(1000.0), 0.0), true));
    follow_rover(&mut app);
    frames(&mut app, 60);
    let (ball, at) = {
        let game = &mut app.world_mut().resource_mut::<Play>().game;
        let at = game.rover.pos + game.rover.rot * game.arm.spec.base;
        game.items.push(Item::on_ground(ItemKind::Ball, &game.world, at.x, at.z - 0.65, 0.0));
        (game.items.len() - 1, at)
    };
    hold(&mut app, "CLICK", 0.1);
    frames(&mut app, 180);
    assert_eq!(play(&app).game.arm.chompy.task, Task::Carry);

    // Start straight ahead, pan right a quarter turn and let go on the outward stroke.
    app.world_mut().resource_mut::<Fingers>().queue.extend([
        (vec![Finger::Click], 0.35),
        (vec![Finger::Click, Finger::Move(Vec2::new(628.0, 0.0))], 0.5),
        (vec![Finger::Click], 2.0),
    ]);
    frames(&mut app, 52);
    for _ in 0..100 {
        if play(&app).game.arm.len > 0.55 {
            break;
        }
        frames(&mut app, 1);
    }
    app.world_mut().resource_mut::<Fingers>().queue.clear();
    frames(&mut app, 60);
    let game = &play(&app).game;
    assert!(game.arm.held.is_none());
    let travel = game.items[ball].pos - at;
    assert!(travel.x > 1.4 && travel.z.abs() < 0.6, "{travel}");
}

/// The rover on a bank of this or that, or in the pond, and the button.
#[test]
fn holding_the_button_hauls_and_letting_go_stops() {
    use tango_core::{chompy::Task, game::Game, world::{Surface, World}};

    let desk_on = |world: World, at: Vec2, heading: f32| {
        let mut app = desk_with(Play::new(Game::in_world(world.into(), at, heading), true));
        app.add_systems(PostUpdate, |mut state: ResMut<Play>| {
            let state = &mut *state;
            state.chase.follow(&state.game, state.frame_dt);
            let (eye, target) = state.chase.view(&state.game, state.frame_dt);
            state.view = (eye, (target - eye).normalize());
        });
        frames(&mut app, 60);
        app
    };
    let bank = || desk_on(World::bench(Surface::Mud, 0.0, -0.3), Vec2::splat(1000.0), 0.0);
    let up = |app: &App| 1000.0 - play(app).game.rover.pos.z;

    // A tap with nothing the matter is only a snap at the air.
    let mut app = bank();
    let from = up(&app);
    hold(&mut app, "CLICK", 0.1);
    assert!(matches!(play(&app).game.arm.chompy.task, Task::Miss(_)));
    frames(&mut app, 90);
    assert!((up(&app) - from).abs() < 0.1);

    // Held, he hauls until it is let go of.
    hold(&mut app, "W CLICK", 5.0);
    let there = up(&app);
    assert!(there - from > 2.0, "{}", there - from);
    frames(&mut app, 240);
    assert!(play(&app).game.arm.chompy.task == Task::Rest && up(&app) - there < 1.0);

    // With the wheels digging he says so, and then a tap will do for one bite.
    let mut app = bank();
    let from = up(&app);
    hold(&mut app, "W", 2.0);
    assert!(play(&app).game.arm.chompy.itches.is_some() && up(&app) - from < 0.3);
    hold(&mut app, "W CLICK", 0.1);
    hold(&mut app, "W", 2.0);
    assert!(up(&app) - from > 0.4, "{}", up(&app) - from);

    // Out of the pond without touching a pedal.
    let world = crate::test_island::new_world();
    let middle = Vec2::new(3293.0, 2522.0);
    let deep = |far: f32| world.water_level(middle.x + far, middle.y) - world.height(middle.x + far, middle.y);
    let far = (0..400).map(|k| k as f32 * 0.1).find(|&far| deep(far) < 0.6).unwrap();
    let mut app = desk_on(world, middle + Vec2::X * far, 90f32.to_radians());
    assert!(play(&app).game.rover.swimming());
    hold(&mut app, "CLICK", 6.0);
    let r = &play(&app).game.rover;
    assert!(!r.swimming() && r.pos.x > middle.x + far + 0.8, "{} m out, {} under", r.pos.x - middle.x - far, r.afloat);
}

