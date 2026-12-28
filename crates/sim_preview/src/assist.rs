// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A hand camera and a pointer measured in screen heights from its centre.
//! The camera and the picking ray share one lens, including during orbit.
use bevy::prelude::*;
use tango_core::{cargo, game::Game, island};

pub const FOV: f32 = 0.94;

#[derive(Default)]
pub struct Assist {
    pub cursor: Vec2,
    pub orbit: Vec2,
    pub active: bool,
}

pub struct Aim {
    pub point: Vec3,
    pub name: &'static str,
    pub item: Option<usize>,
}

impl Assist {
    pub fn camera(&self, game: &Game) -> Transform {
        let r = &game.rover;
        let focus = r.pos + r.rot * game.arm.spec.base - Vec3::Y * 0.12;
        let turn = Quat::from_rotation_y(-r.heading() - self.orbit.x)
            * Quat::from_rotation_x(-(1.18 + self.orbit.y).clamp(0.65, 1.54));
        Transform::from_translation(focus + turn * Vec3::Z * 2.25).with_rotation(turn)
    }

    pub fn control(&self, game: &mut Game) -> f32 {
        if self.active && let Some(aim) = self.pick(game) {
            return game.arm.steer_to(&game.rover, aim.point).unwrap_or(0.0);
        }
        0.0
    }

    /// The line of sight through the pointer: where from, which way.
    pub fn ray(&self, game: &Game) -> (Vec3, Vec3) {
        let camera = self.camera(game);
        let xy = self.cursor * (2.0 * (FOV * 0.5).tan());
        (camera.translation, camera.rotation * Vec3::new(xy.x, -xy.y, -1.0))
    }

    pub fn pick(&self, game: &Game) -> Option<Aim> {
        let (eye, dir) = self.ray(game);
        let r = &game.rover;
        let held = game.arm.held;
        // Intersect the three pairs of faces in each object's local frame.
        let hit = |centre: Vec3, rot: Quat, half: Vec3| {
            let origin = rot.inverse() * (eye - centre);
            let ray = rot.inverse() * dir;
            let a = (-half - origin) / ray;
            let b = (half - origin) / ray;
            let near = a.min(b).max_element().max(0.0);
            (near <= a.max(b).min_element()).then_some(near)
        };
        let mut best = 5.0;
        let mut aim = None;
        // Ignore the arm and its load so one can see through to the landing spot.
        let body = cargo::rover_solids(r)[0];
        if let Some(t) = hit(body.centre, body.rot, body.half) {
            best = t;
            let local = body.rot.inverse() * (eye + dir * t - body.centre);
            if local.y >= body.half.y - 0.002 && local.z >= cargo::RACK_FRONT - body.half.z {
                aim = Some(Aim { point: cargo::rack_centre(r) + r.up() * 0.13, name: "RACK", item: None });
            }
        }
        for (i, item) in game.items.iter().enumerate() {
            if held.is_some_and(|h| h.item == i) { continue; }
            if let Some(t) = hit(item.pos, item.rot, item.half) && t < best {
                best = t;
                aim = held.is_none().then_some(Aim { point: item.pos, name: item.kind.name(), item: Some(i) });
            }
        }
        for ob in game.world.obstacles_near(r.pos.x, r.pos.z) {
            if let Some(t) = hit(ob.centre, Quat::from_rotation_y(ob.yaw), ob.half) && t < best {
                best = t;
                aim = None;
            }
        }
        // The view points steeply down. Bisect to the ground only if it
        // comes before the nearest solid.
        let above = |t| {
            let p: Vec3 = eye + dir * t;
            p.y > game.world.height(p.x, p.z)
        };
        if above(best) { return aim; }
        let mut lo = 0.0;
        for _ in 0..14 {
            let mid = (lo + best) * 0.5;
            if above(mid) { lo = mid; } else { best = mid; }
        }
        let mut point = eye + dir * best;
        let c = island::JETTY_CRADLE;
        let cradle = point.xz().distance(c) < island::CRADLE_REACH;
        if cradle {
            point = Vec3::new(c.x, game.world.height(c.x, c.y), c.y);
        }
        point.y += held.map_or(0.04, |h| game.items[h.item].half.y + 0.035);
        Some(Aim { point, name: if cradle { "CRADLE" } else { "GROUND" }, item: None })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use tango_core::{cargo::{Item, ItemKind}, rover::Controls, world::World};

    #[test]
    fn point_at_the_rack_then_unload_at_the_jetty() {
        let at = island::JETTY_CRADLE - Vec2::new(0.46, 0.34);
        let mut game = Game::in_world(Arc::new(World::new(42)), at, std::f32::consts::PI);
        let pack = game.item_of(ItemKind::Battery).unwrap();
        let on_lid = cargo::rack_centre(&game.rover) + Vec3::Y * 0.09;
        game.items[pack] = Item::at(ItemKind::Battery, on_lid, game.rover.rot);
        let run = |game: &mut Game, a: &Assist, seconds| {
            for _ in 0..60 * seconds {
                let reach = a.control(game);
                game.tick(&Controls { reach, ..default() }, 1.0 / 60.0);
            }
        };
        run(&mut game, &Assist::default(), 1);
        let mut a = Assist { cursor: Vec2::new(0.0, 0.13), active: true, ..default() };
        assert_eq!(a.pick(&game).unwrap().item, Some(pack));
        run(&mut game, &a, 4);
        assert_eq!(game.claw_close(), Some(pack));
        a.cursor = Vec2::new(-0.18, 0.02);
        assert_eq!(a.pick(&game).unwrap().name, "CRADLE");
        run(&mut game, &a, 7);
        assert!(!game.jetty_powered());
        assert_eq!(game.claw_open(), Some(pack));
        run(&mut game, &Assist::default(), 2);
        assert!(game.jetty_powered());
    }

    #[test]
    fn turn_paddle_at_mirror_tarn() {
        let at = island::PADDLE_AT + Vec2::new(0.0, 0.76);
        let mut game = Game::in_world(Arc::new(World::new(42)), at, 0.0);
        let i = game.item_of(ItemKind::Paddle).unwrap();
        let run = |game: &mut Game, a: &Assist, wrist, frames| {
            for _ in 0..frames {
                let reach = a.control(game);
                game.tick(&Controls { reach, wrist, ..default() }, 1.0 / 60.0);
            }
        };
        let idle = Assist::default();
        run(&mut game, &idle, 0.0, 60);
        let mut a = Assist { cursor: Vec2::new(0.037, -0.167), active: true, ..default() };
        assert_eq!(a.pick(&game).unwrap().item, Some(i));
        run(&mut game, &a, 0.0, 240);
        assert!(game.arm.at(&game.rover, game.items[i].pos, 0.025));
        assert_eq!(game.claw_close(), None);
        game.claw_open();
        run(&mut game, &a, 1.0, 26);
        assert_eq!(game.claw_close(), Some(i));
        a.cursor = Vec2::new(0.0, 0.13);
        assert_eq!(a.pick(&game).unwrap().name, "RACK");
        run(&mut game, &a, 0.0, 300);
        let axis = |g: &Game| g.rover.rot.inverse() * (g.items[i].rot * Vec3::Z);
        let before = axis(&game);
        let gap = game.arm.gap;
        game.load(&game.save()).unwrap();
        assert!((game.arm.gap - gap).abs() < 0.001);
        run(&mut game, &idle, 0.0, 60);
        assert!(before.dot(axis(&game)) > 0.99);
        run(&mut game, &a, -1.0, 32);
        run(&mut game, &idle, 0.0, 60);
        assert!(game.items[i].ang.length() < 0.2, "paddle still spinning");
        assert!(axis(&game).z.abs() > 0.95);
        assert!(before.dot(axis(&game)) < 0.8);
        assert_eq!(game.claw_open(), Some(i));
        run(&mut game, &idle, 0.0, 150);
        assert!(game.aboard(i));
    }
}
