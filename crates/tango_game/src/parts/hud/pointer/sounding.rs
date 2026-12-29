// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! In opaque water the driver still knows the crane angles and can probe
//! the bed. Project the machine and a ring of possible reaches into Q view.

use super::*;
use crate::assist::{Assist, FOV};
use tango_core::game::Game;

const LEVEL_TOLERANCE: f32 = 0.015;
const SHALLOW_RADIUS: f32 = 4.0;

fn depth(g: tango_core::world::Ground) -> f32 {
    g.water.map_or(0.0, |level| (level - g.height).max(0.0))
}

pub(super) fn reading(game: &Game, point: Vec3) -> String {
    let water = depth(game.world.ground(point.x, point.z));
    let change = water - depth(game.world.ground(game.rover.pos.x, game.rover.pos.z));
    let way = if change < -LEVEL_TOLERANCE { "  shallower" } else if change > LEVEL_TOLERANCE { "  deeper" } else { "" };
    format!("DEPTH  {:.0} cm{way}", water * 100.0)
}

pub(super) fn draw(paint: &egui::Painter, rect: Rect, game: &Game, a: &Assist) {
    let r = &game.rover;
    let arm = &game.arm;
    let camera = a.camera(game);
    let focal = rect.height() / (2.0 * (FOV * 0.5).tan());
    let project = |p: Vec3| {
        let v = camera.rotation.inverse() * (p - camera.translation);
        rect.center() + V2::new(v.x, -v.y) * (focal / -v.z)
    };
    let base = r.pos + r.rot * arm.spec.base;
    let grip = arm.grip(r);
    let h = r.spec.body_half;
    let lid = [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)].map(|(x, z)| {
        project(r.pos + r.rot * (r.spec.body_offset + h * Vec3::new(x, 1., z)))
    });
    for (width, ink) in [(3.5_f32, CASE), (1.5, PAPER)] {
        paint.add(egui::Shape::closed_line(lid.to_vec(), Stroke::new(width, ink)));
        paint.add(egui::Shape::line(vec![project(base), project(grip + r.up() * arm.spec.drop), project(grip)], Stroke::new(width + 1., ink)));
        paint.circle_stroke(project(grip), 6., Stroke::new(width, ink));
    }
    if arm.bite.is_some() || arm.held.is_some() { return; }
    let here = depth(game.world.ground(r.pos.x, r.pos.z));
    // Aim just inside full extension. Check the same picking ray the
    // player uses so the lid, parcels and shore obstacles mask the dots.
    for i in 0..24 {
        let dir = Vec2::from_angle(i as f32 * std::f32::consts::TAU / 24.);
        let at = base.xz() + dir * (arm.spec.max_len * 0.78);
        let bed = Vec3::new(at.x, game.world.height(at.x, at.y), at.y);
        let mark = project(bed);
        if !rect.contains(mark) { continue; }
        let offset = (mark - rect.center()) / rect.height();
        let probe = Assist { cursor: Vec2::new(offset.x, offset.y), orbit: a.orbit, ..default() };
        let Some(aim) = probe.pick(game) else { continue };
        if aim.name != "GROUND" || arm.solve(r, aim.point).is_none() { continue; }
        let g = game.world.ground(aim.point.x, aim.point.z);
        if tango_core::arm::purchase(g.surface).is_none() { continue; }
        let change = depth(g) - here;
        let (radius, ink) = if change < -LEVEL_TOLERANCE { (SHALLOW_RADIUS, GLOW) } else if change > LEVEL_TOLERANCE { (2., AMBER) } else { (2.5, PAPER) };
        paint.circle_filled(mark, radius + 1.5, CASE);
        paint.circle_filled(mark, radius, ink);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::tests::{driving_desk, hold, play, readouts, tap};
    use bevy::input::mouse::AccumulatedMouseMotion;

    #[test]
    fn follow_the_shallow_marks_up_the_beach() {
        let mut app = driving_desk();
        let world = play(&app).game.world.clone();
        let shore = (0..4000).map(|i| Vec2::new(2760., 2496. + i as f32 * 0.1)).find(|p| {
            let g = world.ground(p.x, p.y);
            g.water.is_some_and(|w| w - g.height > 0.75)
        }).unwrap();
        let game = &mut app.world_mut().resource_mut::<Play>().game;
        game.force_sky(Some(tango_core::weather::Sky::FAIR));
        game.place_rover(shore, 0.);
        let window = Window::default();
        let height = window.physical_height() as f32;
        app.world_mut().spawn((window, bevy::window::PrimaryWindow));
        for _ in 0..360 { app.update(); }
        let frame = readouts();
        frame(&app);
        assert!(frame(&app).iter().any(|(s, ..)| s.contains("[Q] claw view")));
        tap(&mut app, &[KeyCode::KeyQ]);
        let ctx = egui::Context::default();
        let rect = Rect::from_min_size(Pos2::ZERO, V2::new(1280., 720.));
        for _ in 0..20 {
            let output = ctx.run(egui::RawInput { screen_rect: Some(rect), ..default() },
                |ctx| crate::hud::driving_readouts(ctx, play(&app)));
            // Follow the bright dot straight ahead, using only the screen.
            let mark = output.shapes.iter().filter_map(|shape| match &shape.shape {
                egui::Shape::Circle(c) if c.fill == GLOW && c.radius == SHALLOW_RADIUS => Some(c.center),
                _ => None,
            }).min_by(|a,b| a.y.total_cmp(&b.y)).unwrap();
            let offset = (mark - rect.center()) / rect.height();
            let cursor = play(&app).assist.as_ref().unwrap().cursor;
            app.world_mut().resource_mut::<AccumulatedMouseMotion>().delta =
                (Vec2::new(offset.x, offset.y) - cursor) * height;
            app.update();
            app.world_mut().resource_mut::<AccumulatedMouseMotion>().delta = Vec2::ZERO;
            for _ in 0..20 {
                for _ in 0..24 { app.update(); }
                if frame(&app).iter().any(|(s, ..)| s.contains("Click to bite")) { break; }
            }
            let labels = frame(&app);
            assert!(labels.iter().any(|(s, ..)| s.contains("shallower") && s.contains("Click to bite")));
            let click = |app: &mut App, button| {
                app.world_mut().resource_mut::<ButtonInput<MouseButton>>().press(button);
                app.update();
                app.world_mut().resource_mut::<ButtonInput<MouseButton>>().reset_all();
            };
            click(&mut app, MouseButton::Left);
            assert!(frame(&app).iter().any(|(s, ..)| s.contains("F haul")));
            for _ in 0..160 { hold(&mut app, &[KeyCode::KeyF]); }
            tap(&mut app, &[]);
            click(&mut app, MouseButton::Right);
            for _ in 0..45 { app.update(); }
            if frame(&app).iter().any(|(s, ..)| s == "DRIVE DRAINING") { break; }
        }
        assert!(play(&app).game.rover.pos.z < shore.y - 1.0);
        for _ in 0..840 { app.update(); }
        assert!(!play(&app).game.rover.flooded);
        assert!(frame(&app).iter().any(|(s, ..)| s == "Move to aim"));
    }
}
