// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Putting an island away and getting it out again.
//!
//! Only what has happened is kept. The land, the houses and everybody's day
//! are made afresh by whatever version opens it, and then things and people
//! are looked up by tag and by name. So an old island takes in new places
//! and new neighbours, and whatever is no longer in the game is left out.
//! What follows from the clock (weather, tide, who has a fire in) is not
//! kept at all, nor is anything over in a few seconds: somebody saved in
//! the middle of falling over is on their feet when it is opened.
//!
//! Anything else worth keeping goes in the `Kept` of the file it lives in,
//! with `#[serde(default)]` so that islands from before it still open.

use crate::game::Game;
use crate::island;
use crate::marks::Marks;
use crate::people::{self, brolly, kickabout, shopping};
use crate::rover::parts;
use crate::rover::{Rover, RoverSpec};
use crate::world::World;
use crate::{arm, skiff};
use glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Goes up when an older game could no longer make sense of what is written.
const VERSION: u32 = 1;
const MAGIC: &str = "Isle of Tango 2 island";
/// Further under the ground than this, the ground has changed since, m.
const SHIFTED: f32 = 0.35;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Saved {
    pub version: u32,
    pub seed: u32,
    pub clock: f64,
    rover: Machine,
    things: Vec<Thing>,
    people: Vec<people::Kept>,
    #[serde(default)]
    shopping: Vec<shopping::Kept>,
    #[serde(default)]
    umbrellas: Vec<brolly::Kept>,
    #[serde(default)]
    kickabouts: Vec<kickabout::Kept>,
    #[serde(default)]
    skiff: skiff::Kept,
    /// How the player had it in front of them.
    #[serde(default)]
    pub desk: Desk,
    /// How many bytes of tracks and footprints come after this.
    #[serde(default)]
    ground: usize,
    #[serde(skip)]
    marks: Vec<u8>,
}

/// What belongs to the player and not to the island.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Desk {
    /// Which view they were in, by a name the window gives it.
    pub view: String,
    /// The flags in the map, and whether it was folded in the corner.
    pub flags: Vec<Vec2>,
    pub folded: bool,
    pub finds_rover: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Machine {
    pos: Vec3,
    rot: Quat,
    odometer: f32,
    lamps: Option<bool>,
    arm: arm::Kept,
    /// The tag of what is in the claw.
    holds: Option<String>,
}

/// One loose thing, or a part of the rover.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Thing {
    tag: String,
    pos: Vec3,
    rot: Quat,
    #[serde(default)]
    carried: bool,
    #[serde(default)]
    fitted: bool,
}

fn sound(pos: Vec3, rot: Quat) -> bool {
    pos.is_finite() && rot.is_finite() && rot.length_squared() > 0.5
}

impl Saved {
    /// Everything but what is pressed into the ground, which `bytes` adds.
    /// Quick enough to do between two frames.
    pub fn of(game: &Game) -> Saved {
        let r = &game.rover;
        let holds = game.arm.held.and_then(|h| game.items.get(h.item)).map(|it| it.tag.to_owned());
        let rover = Machine { pos: r.pos, rot: r.rot, odometer: r.odometer, lamps: r.head_override, arm: game.arm.keep(), holds };
        let tagged = game.items.iter().filter(|it| !it.tag.is_empty());
        Saved {
            version: VERSION,
            seed: game.world.seed,
            clock: game.clock,
            rover,
            things: tagged.map(|it| Thing { tag: it.tag.into(), pos: it.pos, rot: it.rot, carried: it.carried, fitted: it.fitted }).collect(),
            people: game.people.iter().map(people::Kept::of).collect(),
            shopping: game.shopping.keep(),
            umbrellas: game.umbrellas.keep(&game.people),
            kickabouts: game.kickabouts.keep(),
            skiff: game.skiff.keep(),
            desk: Desk::default(),
            ground: 0,
            marks: Vec::new(),
        }
    }

    /// The whole of it as a file. Going over the ground takes a while, so
    /// the window does this on another thread.
    pub fn bytes(mut self, marks: &Marks) -> Vec<u8> {
        self.marks = marks.pack();
        self.ground = self.marks.len();
        let mut out = format!("{MAGIC}\n").into_bytes();
        serde_json::to_writer(&mut out, &self).expect("plain numbers and names");
        out.push(b'\n');
        out.append(&mut self.marks);
        out
    }

    pub fn read(bytes: &[u8]) -> Result<Saved, String> {
        // Asked first: a later one may not read as this one does.
        #[derive(Deserialize)]
        struct Age {
            version: u32,
        }
        let rest = bytes.strip_prefix(MAGIC.as_bytes()).and_then(|b| b.strip_prefix(b"\n")).ok_or("it is not an island")?;
        let end = rest.iter().position(|b| *b == b'\n').ok_or("it is cut short")?;
        let (head, ground) = (&rest[..end], &rest[end + 1..]);
        let age: Age = serde_json::from_slice(head).map_err(|e| e.to_string())?;
        if age.version > VERSION {
            return Err("it is from a newer version of the game".into());
        }
        let mut saved: Saved = serde_json::from_slice(head).map_err(|e| e.to_string())?;
        if saved.ground != ground.len() {
            return Err("it is cut short".into());
        }
        if !(saved.clock.is_finite() && saved.clock >= 0.0) {
            return Err("its clock has no time on it".into());
        }
        saved.marks = ground.to_vec();
        Ok(saved)
    }
}

impl Game {
    /// Carry on with an island on this land, which has to have been made from
    /// the same seed. Whatever else was going on there is over.
    pub fn resume(world: Arc<World>, saved: &Saved) -> Result<Game, String> {
        if world.seed != saved.seed {
            return Err(format!("it is island {} and not {}", saved.seed, world.seed));
        }
        world.marks.unpack(&saved.marks)?;
        let mut game = Game::on(world, island::START, island::START_HEADING, saved.clock);
        let world = game.world.clone();
        people::resume(&mut game.people, &world, saved.clock, &saved.people);
        game.put_out(&saved.things);
        game.stand_rover(&saved.rover);
        game.shopping.resume(&saved.shopping);
        game.umbrellas.resume(&saved.umbrellas, &game.items, &mut game.people);
        game.kickabouts.resume(&saved.kickabouts);
        game.skiff.resume(&saved.skiff);
        game.look_up();
        game.body.settle(game.rover.lamps(game.light()).0);
        Ok(game)
    }

    fn put_out(&mut self, things: &[Thing]) {
        // A part the rover has come with since then is only on it if there
        // was nothing in that place already.
        let taken: Vec<_> = things.iter().filter(|t| t.fitted).filter_map(|t| self.items[island::tagged(&self.items, &t.tag)?].kind.slot()).collect();
        for it in self.items.iter_mut().filter(|it| it.fitted) {
            if it.kind.slot().is_some_and(|s| taken.contains(&s)) {
                (it.fitted, it.carried) = (false, false);
            }
        }
        for t in things {
            let Some(i) = island::tagged(&self.items, &t.tag) else { continue };
            let it = &mut self.items[i];
            if sound(t.pos, t.rot) {
                it.stand(t.pos, t.rot.normalize());
            }
            it.fitted = t.fitted && it.kind.slot().is_some();
            it.carried = t.carried;
            // The hill it lay on may not be as high as it was.
            let ground = self.world.height(it.pos.x, it.pos.z);
            if !it.carried && it.pos.y < ground - SHIFTED {
                it.pos.y = ground + it.half.max_element();
            }
        }
    }

    fn stand_rover(&mut self, kept: &Machine) {
        let spec = RoverSpec::with(parts::fitted(&self.items).map(|(_, kind)| kind));
        let known = sound(kept.pos, kept.rot);
        let nose = kept.rot * Vec3::NEG_Z;
        let (at, heading) = if known { (kept.pos.xz(), nose.x.atan2(-nose.z)) } else { (island::START, island::START_HEADING) };
        self.rover = Rover::parked(spec, &self.world, at, heading);
        // Just as it stood, on its roof if need be, unless the ground there
        // is not what it was.
        if known && kept.pos.y > self.world.height(at.x, at.y) - SHIFTED {
            (self.rover.pos, self.rover.rot) = (kept.pos, kept.rot.normalize());
        }
        (self.rover.odometer, self.rover.head_override) = (kept.odometer, kept.lamps);
        self.arm = arm::Arm::stock(&self.rover);
        self.arm.resume(&kept.arm);
        let held = kept.holds.as_deref().and_then(|tag| island::tagged(&self.items, tag));
        if let Some(i) = held.filter(|&i| !self.items[i].carried) {
            self.arm.take(&self.items[i], i, &self.rover);
            self.arm.chompy.start(crate::chompy::Task::Draw);
            self.arm.chompy.took_off = kept.arm.took_off;
        }
    }
}
