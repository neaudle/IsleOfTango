// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Where the picture crawls as the camera goes along. The view glides forward
//! a couple of centimetres at a time, or as far as asked, over an island that stands still. What
//! is drawn well slides or fades from one picture to the next. What is finer
//! than a pixel jumps there and back, and shows up bright on the page.

use super::camera_target;
use crate::{Play, Shot};
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

const COUNT: u32 = 9;
/// Frames of the same glide before the first picture: what is drawn may
/// depend on how fast the camera is going.
const LEAD: u32 = 30;
/// Bands from the top of the picture to the bottom, in the report.
const BANDS: usize = 18;

struct Seen {
    size: (usize, usize),
    /// How light each pixel is, 0..255.
    light: Vec<f32>,
}

pub struct Shimmer {
    eye: Vec3,
    to: Vec3,
    fov: f32,
    step: f32,
    gone: u32,
    seen: Arc<Mutex<BTreeMap<u32, Seen>>>,
}

impl Shimmer {
    /// `[METRES]` from each picture to the next, from wherever the view is now.
    pub fn new(play: &Play, fov: f32, text: &str) -> Result<Shimmer, String> {
        let step = match text.trim() {
            "" => 0.02,
            n => n.parse::<f32>().ok().filter(|n| (0.001..=1.0).contains(n)).ok_or("shimmer takes metres from one picture to the next")?,
        };
        let (eye, to) = play.view;
        Ok(Shimmer { eye, to, fov, step, gone: 0, seen: Arc::default() })
    }

    pub fn seconds(&self) -> f32 {
        (LEAD + COUNT) as f32 / 60.0
    }

    /// The next place to look from, with the island held where it is.
    pub fn aim(&self, play: &mut Play) {
        let eye = self.eye + self.to.with_y(0.0).normalize_or_zero() * self.step * (self.gone as f32 - LEAD as f32);
        play.shot = Some(Shot { eye, target: eye + self.to, fov: self.fov });
        play.waiting = true;
    }

    pub fn step(&mut self, commands: &mut Commands, windowless: bool) {
        if let Some(n) = self.gone.checked_sub(LEAD).filter(|n| *n < COUNT) {
            let seen = self.seen.clone();
            commands.spawn(Screenshot(camera_target(windowless))).observe(move |event: On<ScreenshotCaptured>| {
                if let (Ok(image), Ok(mut seen)) = (event.image.clone().try_into_dynamic(), seen.lock()) {
                    let image = image.to_rgb8();
                    let size = (image.width() as usize, image.height() as usize);
                    let light = image.as_raw().chunks_exact(3).map(|c| 0.3 * c[0] as f32 + 0.59 * c[1] as f32 + 0.11 * c[2] as f32).collect();
                    seen.insert(n, Seen { size, light });
                }
            });
        }
        self.gone += 1;
    }

    /// Once they are all back: the page, saved, and how much each band of the
    /// middle third of the picture jumps, of 255, top to bottom. That third is
    /// mostly road from the driving view.
    pub fn page(&self, path: &Path) -> Option<(Result<[u32; 2], String>, String)> {
        let seen = self.seen.lock().ok()?;
        if seen.len() < COUNT as usize {
            return None;
        }
        let (w, h) = seen[&0].size;
        let all: Vec<&[f32]> = seen.values().map(|s| &s.light[..]).collect();
        let jumps = jumps(&all);
        let bands: Vec<String> = (0..BANDS)
            .map(|b| {
                let rows = b * h / BANDS..(b + 1) * h / BANDS;
                let all = (rows.len() * (w / 3)) as f32;
                format!("{:.2}", rows.flat_map(|y| &jumps[y * w + w / 3..][..w / 3]).sum::<f32>() / all)
            })
            .collect();
        let shown = |x: u32, y: u32| (jumps[y as usize * w + x as usize] * 10.0).min(255.0) as u8;
        let page = image::GrayImage::from_fn(w as u32, h as u32, |x, y| image::Luma([shown(x, y)]));
        let temp = path.with_extension("pending.png");
        let saved = page.save(&temp).is_ok() && std::fs::rename(&temp, path).is_ok();
        let size = if saved { Ok([w as u32, h as u32]) } else { Err("could not save the page".into()) };
        Some((size, format!("Jumps down the picture: {}.", bands.join(" "))))
    }
}

/// How far each pixel is, on average, from half way between what it was and
/// what it will be.
fn jumps(all: &[&[f32]]) -> Vec<f32> {
    let threes = all.len().saturating_sub(2).max(1) as f32;
    (0..all[0].len()).map(|i| all.windows(3).map(|t| (t[1][i] - 0.5 * (t[0][i] + t[2][i])).abs()).sum::<f32>() / threes).collect()
}

#[cfg(test)]
mod tests {
    use super::jumps;

    #[test]
    fn flicker_counts_and_a_slow_change_does_not() {
        let seen: Vec<[f32; 2]> = (0..9).map(|k| [k as f32 * 9.0, if k % 2 == 0 { 40.0 } else { 60.0 }]).collect();
        let all: Vec<&[f32]> = seen.iter().map(|f| &f[..]).collect();
        assert_eq!(jumps(&all), [0.0, 20.0]);
    }
}
