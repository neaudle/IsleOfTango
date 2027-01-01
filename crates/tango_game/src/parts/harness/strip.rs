// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Somebody moving, as a page of small pictures taken moments apart, left
//! to right and down: a single still says nothing about how they move.

use super::camera_target;
use crate::{Play, Shot};
use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

/// Across and down.
const PAGE: (usize, usize) = (4, 2);
const COUNT: u32 = (PAGE.0 * PAGE.1) as u32;

struct Tile {
    size: (usize, usize),
    rgb: Vec<u8>,
}

pub struct Strip {
    /// Nobody, for the rover.
    who: Option<usize>,
    /// From them to the camera, which goes along with them but does not turn.
    out: Vec3,
    /// Frames from one picture to the next.
    every: u32,
    gone: u32,
    waited: u32,
    tiles: Arc<Mutex<BTreeMap<u32, Tile>>>,
}

impl Strip {
    /// `NAME [FRAMES] [DISTANCE] [DEGREES]`, and what it is going to do.
    pub fn new(play: &Play, text: &str) -> Result<(Strip, String), String> {
        const HOW: &str = "strip takes a resident's name or rover, frames between pictures, metres and degrees";
        let mut words = text.split_whitespace();
        let name = words.next().ok_or(HOW)?;
        let numbers = words.map(|w| w.parse::<f32>().ok().filter(|n| n.is_finite())).collect::<Option<Vec<_>>>().ok_or(HOW)?;
        let who = play.game.people.iter().position(|p| p.name.eq_ignore_ascii_case(name));
        let (name, ahead) = match who {
            Some(i) => (play.game.people[i].name, play.game.people[i].forward()),
            None if name == "rover" => (name, play.game.rover.forward().with_y(0.0).normalize_or(Vec3::NEG_Z)),
            None => return Err(HOW.into()),
        };
        let of = |i: usize, usual: f32| numbers.get(i).copied().unwrap_or(usual);
        let every = of(0, 5.0).clamp(1.0, 30.0) as u32;
        let round = of(2, 80.0).to_radians();
        let out = Quat::from_rotation_y(-round) * ahead * of(1, 3.0).max(0.5);
        Ok((Strip { who, out, every, gone: 0, waited: 0, tiles: Arc::default() }, format!("{name}, every {every} frames.")))
    }

    pub fn seconds(&self) -> f32 {
        (self.every * COUNT) as f32 / 60.0
    }

    pub fn aim(&self, play: &mut Play) {
        let target = match self.who {
            Some(i) => play.game.people.get(i).map(|p| {
                // Match the close range of "watch" while following a walk.
                let height = if self.out.length() < 2.5 { 0.96 } else { 0.55 };
                p.now(0.0).pos + Vec3::Y * p.build.height * height
            }),
            // On Chompy, more than on the wheels.
            None => Some(play.game.rover.pos + play.game.rover.forward() * 0.6 + Vec3::Y * 0.2),
        };
        if let Some(target) = target {
            play.shot = Some(Shot { eye: target + self.out + Vec3::Y * 0.25, target, fov: 0.8 });
        }
    }

    /// The camera is not on them yet, and has not kept us too long.
    pub fn waits(&mut self, play: &Play, eye: Vec3) -> bool {
        self.waited += 1;
        self.gone == 0 && self.waited < 300 && play.shot.is_some_and(|s| s.eye.distance(eye) > 0.5)
    }

    /// Once every frame while the game runs.
    pub fn step(&mut self, commands: &mut Commands, windowless: bool) {
        let n = self.gone / self.every;
        if self.gone.is_multiple_of(self.every) && n < COUNT {
            let tiles = self.tiles.clone();
            commands.spawn(Screenshot(camera_target(windowless))).observe(move |event: On<ScreenshotCaptured>| {
                if let (Ok(image), Ok(mut tiles)) = (event.image.clone().try_into_dynamic(), tiles.lock()) {
                    let image = image.to_rgb8();
                    let size = (image.width() as usize, image.height() as usize);
                    tiles.insert(n, small(&image.into_raw(), size));
                }
            });
        }
        self.gone += 1;
    }

    /// Once they have all come back: the page, saved. Its size.
    pub fn page(&self, path: &Path) -> Option<Result<[u32; 2], String>> {
        let tiles = self.tiles.lock().ok()?;
        if tiles.len() < COUNT as usize {
            return None;
        }
        let (w, h) = tiles[&0].size;
        let size = (w * PAGE.0, h * PAGE.1);
        let mut all = vec![255u8; size.0 * size.1 * 4];
        for (n, tile) in tiles.values().enumerate() {
            let (x, y) = (n % PAGE.0 * w, n / PAGE.0 * h);
            for (i, rgb) in tile.rgb.chunks_exact(3).enumerate() {
                let at = ((y + i / w) * size.0 + x + i % w) * 4;
                all[at..at + 3].copy_from_slice(rgb);
            }
        }
        let extent = Extent3d { width: size.0 as u32, height: size.1 as u32, depth_or_array_layers: 1 };
        let image = Image::new(extent, TextureDimension::D2, all, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::MAIN_WORLD);
        let temp = path.with_extension("pending.png");
        let saved = image.try_into_dynamic().is_ok_and(|i| i.to_rgb8().save(&temp).is_ok()) && std::fs::rename(&temp, path).is_ok();
        Some(if saved { Ok([extent.width, extent.height]) } else { Err("could not save the strip".into()) })
    }
}

/// The middle half of a picture, at half its size.
fn small(rgb: &[u8], (w, h): (usize, usize)) -> Tile {
    let size = (w / 4, h / 2);
    let left = w / 4;
    let mut out = Vec::with_capacity(size.0 * size.1 * 3);
    for y in 0..size.1 {
        for x in 0..size.0 {
            for c in 0..3 {
                let at = |dx: usize, dy: usize| rgb[((y * 2 + dy) * w + left + x * 2 + dx) * 3 + c] as u32;
                out.push(((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1)) / 4) as u8);
            }
        }
    }
    Tile { size, rgb: out }
}
