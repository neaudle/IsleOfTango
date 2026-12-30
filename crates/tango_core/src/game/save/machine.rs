// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The player's rover: where it stands, how it is set up and what its
//! body shows of where it has been.

use crate::game::Game;
use crate::island;
use crate::rover::RoverSave;
use crate::setup::Setup;
use crate::wear::Wear;
use crate::world::{Look, STRAND};
use glam::{Quat, Vec2, Vec3};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub(super) struct Saved {
    /// Where it last stood safely on its wheels: position, heading.
    safe: ([f32; 2], f32),
    #[serde(default, skip_serializing_if = "Option::is_none")]
    landing: Option<[f32; 2]>,
    pub(super) rover: RoverSave,
    #[serde(default)]
    wear: Wear,
    #[serde(default)]
    setup: Setup,
}

impl Game {
    pub(super) fn save_machine(&self) -> Saved {
        Saved {
            safe: (self.safe.0.to_array(), self.safe.1),
            landing: self.landing.map(|p| p.to_array()),
            rover: self.rover.save(),
            wear: self.wear.clone(),
            setup: self.setup,
        }
    }

    pub(super) fn load_machine(&mut self, saved: Saved) {
        self.safe = (Vec2::from(saved.safe.0), saved.safe.1);
        self.landing = saved.landing.map(Vec2::from);
        self.setup = saved.setup.fitted();
        self.rover.spec = self.setup.spec();
        self.fitting = false;
        self.bench_from = None;
        self.rover.restore(&saved.rover);
        self.wear = saved.wear;
        self.wear.mud = if self.wear.mud.is_finite() { self.wear.mud.clamp(0.0, 1.0) } else { 0.0 };
        self.wear.scuffs.retain(|s| Vec3::from(s.at).is_finite());
        self.leave_lost_land();
    }

    /// The islands have been cut back since some journeys were saved. Where
    /// the last safe ground is open sea now, the nearest road is, and a rover
    /// that stood out there is on it too.
    fn leave_lost_land(&mut self) {
        let sea = |p: Vec2| self.world.height(p.x, p.y) < -4.0;
        let lost = self.safe.0;
        if !sea(lost) {
            return;
        }
        let roads = self.world.roads.iter().filter(|r| r.name != STRAND).flat_map(|r| &r.pts).map(|p| Vec2::new(p.x, p.z));
        let Some(road) = roads.min_by(|a, b| a.distance(lost).total_cmp(&b.distance(lost))) else { return };
        let r = &mut self.rover;
        let aboard = self.world.deck.as_ref().is_some_and(|d| d.covers(Vec2::new(r.pos.x, r.pos.z)));
        if sea(Vec2::new(r.pos.x, r.pos.z)) && !aboard {
            let heading = r.heading();
            r.pos = Vec3::new(road.x, self.world.height(road.x, road.y) + r.spec.ride_height(), road.y);
            r.rot = Quat::from_rotation_y(-heading);
            r.vel = Vec3::ZERO;
        }
        self.safe.0 = road;
        self.landing = None;
    }

    /// The first jetty ran downhill to the water. Lift a rover saved on it
    /// (version 1) onto the deck that stands there now, and move one saved
    /// where the charging post now stands back onto the gravel.
    pub(super) fn lift_off_the_old_jetty(&mut self, version: u32) {
        if version != 1 {
            return;
        }
        let r = &mut self.rover;
        let at = Vec2::new(r.pos.x, r.pos.z);
        if let Some(jetty) = self.world.places.iter().find(|p| p.name == island::JETTY)
            && at.distance(jetty.pos) < 40.0
        {
            if self.world.obstacles.iter().any(|o| o.look == Look::JettyCharger && at.distance(Vec2::new(o.centre.x, o.centre.z)) < 0.85) {
                r.pos.x = jetty.pos.x;
                r.pos.z = jetty.pos.y;
                self.safe = (jetty.pos, r.heading());
            }
            let floor = self.world.height(r.pos.x, r.pos.z);
            r.pos.y = r.pos.y.max(floor + r.spec.ride_height());
        }
    }
}
