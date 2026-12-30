// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Painting the cards on the job boards. From the driving seat a card has to
//! say what it is, who it is for and what the trip takes, so those are in
//! words and figures, with one big picture to find it again by.
//!
//! A regular load has a tin card with a coloured heading. Something wanted
//! once is a sheet of ruled paper, and so is the thank-you that follows it.

use crate::pictures::{ground, picture};
use crate::roadside::glyph;
use bevy::image::ImageAddressMode;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use tango_core::board::{Job, Pinned, STEEP, Trip, bare};
use tango_core::cargo::ItemKind;
use tango_core::game::Game;
use tango_core::icon::Icon;

const WIDE: usize = 82;
const TALL: usize = 60;
/// Pixels along each side of the finished picture.
const SIDE: usize = 256;

const CREAM: u32 = 0xeee8d5;
const PAPER: u32 = 0xf7f3e8;
const RULE: u32 = 0xcfdbe2;
const INK: u32 = 0x23262b;
const FAINT: u32 = 0x7b776c;
const RED: u32 = 0xb8372b;

struct Sheet(Vec<u32>);

impl Sheet {
    fn new(ground: u32) -> Sheet {
        let mut sheet = Sheet(vec![ground; WIDE * TALL]);
        let rim = dim(ground);
        sheet.fill(0, 0, WIDE, 1, rim);
        sheet.fill(0, TALL - 1, WIDE, 1, rim);
        sheet.fill(0, 0, 1, TALL, rim);
        sheet.fill(WIDE - 1, 0, 1, TALL, rim);
        sheet
    }

    fn dot(&mut self, x: usize, y: usize, c: u32) {
        if x < WIDE && y < TALL {
            self.0[y * WIDE + x] = c;
        }
    }

    fn fill(&mut self, x: usize, y: usize, w: usize, h: usize, c: u32) {
        for y in y..y + h {
            for x in x..x + w {
                self.dot(x, y, c);
            }
        }
    }

    /// Letters from `x` on. Gives back where the next one would start.
    fn write(&mut self, x: usize, y: usize, text: &str, c: u32) -> usize {
        let mut x = x;
        for letter in text.chars() {
            // A point takes up less room than a letter.
            let (skip, step) = if letter == '.' { (2, 3) } else { (0, 6) };
            for (row, bits) in glyph(letter).into_iter().enumerate() {
                for k in (0..5).filter(|k| bits >> (4 - k) & 1 == 1) {
                    self.dot(x + k - skip.min(k), y + row, c);
                }
            }
            x += step;
        }
        x
    }

    fn draw(&mut self, x: usize, y: usize, icon: Icon, size: usize, c: u32) {
        for (row, line) in picture(icon).iter().enumerate() {
            for (k, _) in line.bytes().enumerate().filter(|(_, b)| *b == b'#') {
                self.fill(x + k * size, y + row * size, size, size, c);
            }
        }
    }

    /// Somebody's name, on a patch of the colour they go about in.
    fn name(&mut self, x: usize, y: usize, name: &str, colour: u32) {
        let name = name.to_uppercase();
        self.fill(x, y, name.chars().count() * 6 + 3, 9, colour);
        self.write(x + 2, y + 1, &name, if light(colour) { INK } else { CREAM });
    }

    fn finish(self) -> Image {
        // Four looks to a pixel each way, so the letters keep soft edges.
        const TAPS: usize = 4;
        let mut data = Vec::with_capacity(SIDE * SIDE * 4);
        for y in 0..SIDE {
            for x in 0..SIDE {
                let mut sum = [0usize; 3];
                for tap in 0..TAPS * TAPS {
                    let u = (x * TAPS + tap % TAPS) * WIDE / (SIDE * TAPS);
                    let v = (y * TAPS + tap / TAPS) * TALL / (SIDE * TAPS);
                    let c = rgb(self.0[v * WIDE + u]);
                    for (s, c) in sum.iter_mut().zip(c) {
                        *s += c as usize;
                    }
                }
                data.extend(sum.map(|s| (s / (TAPS * TAPS)) as u8));
                data.push(255);
            }
        }
        crate::grain::picture(data, SIDE, TextureFormat::Rgba8UnormSrgb, ImageAddressMode::ClampToEdge)
    }
}

fn rgb(c: u32) -> [u8; 3] {
    [(c >> 16) as u8, (c >> 8) as u8, c as u8]
}

fn dim(c: u32) -> u32 {
    rgb(c).into_iter().fold(0, |all, c| all << 8 | c as u32 * 3 / 4)
}

fn light(c: u32) -> bool {
    let [r, g, b] = rgb(c).map(|c| c as u32);
    r * 3 + g * 6 + b > 1500
}

fn far(metres: f32) -> String {
    match metres {
        m if m < 950.0 => format!("{:.0}M", (m / 50.0).round() * 50.0),
        m if m < 9_950.0 => format!("{:.1}KM", m / 1000.0),
        m => format!("{:.0}KM", m / 1000.0),
    }
}

/// The one thing about the way there that most wants planning for.
fn snag(trip: Trip) -> Option<Icon> {
    match trip {
        Trip { ferry: true, .. } => Some(Icon::Boat),
        Trip { tide: true, .. } => Some(Icon::Water),
        Trip { climb, .. } if climb > STEEP => Some(Icon::Peak),
        _ => None,
    }
}

/// A job's card as it looks with it wanted, or with it done. Nobody pins up
/// thanks for a regular load: the chalk marks do for those.
pub fn card(game: &Game, job: Job, state: Pinned) -> Option<Image> {
    let sheet = match (job, state) {
        (Job::Run(k), Pinned::Wanted) => {
            let run = &game.runs.all[k];
            let icon = run.route.icons[1];
            let mut sheet = Sheet::new(CREAM);
            sheet.fill(1, 1, WIDE - 2, 10, ground(icon));
            sheet.write(4, 3, &run.route.load.to_uppercase(), if light(ground(icon)) { INK } else { CREAM });
            wanted(&mut sheet, game, job, run.route.to, icon, ground(icon), run.route.kind.build().1, run.route.sign);
            sheet
        }
        (Job::Errand(k), Pinned::Wanted) => {
            let errand = &game.errands[k];
            let mut sheet = ruled();
            sheet.write(4, 3, &bare(errand.what).to_uppercase(), RED);
            sheet.fill(3, 11, WIDE - 6, 1, RED);
            wanted(&mut sheet, game, job, errand.who, Icon::Parcel, 0x9a6b3c, game.items[errand.item].mass, errand.sign?);
            sheet
        }
        (Job::Timber(w, k), Pinned::Wanted) => {
            let load = &game.works.all[w].site().loads[k];
            let mut sheet = ruled();
            sheet.write(4, 3, "TIMBER", RED);
            sheet.fill(3, 11, WIDE - 6, 1, RED);
            wanted(&mut sheet, game, job, game.road_mender()?, Icon::Timber, ground(Icon::Timber), ItemKind::Baulk.build().1, load.sign?);
            sheet
        }
        (Job::Errand(k), Pinned::Thanks) => {
            let errand = &game.errands[k];
            let who = &game.people[errand.who];
            let mut sheet = ruled();
            sheet.write(14, 4, "THANK YOU", RED);
            sheet.draw(4, 14, Icon::Heart, 2, RED);
            sheet.write(4, 41, "FOR THE", FAINT);
            sheet.write(4, 51, &bare(errand.what).to_uppercase(), INK);
            sheet.name(WIDE - 6 - who.name.len() * 6, 24, who.name, who.build.top);
            sheet
        }
        (Job::Run(_) | Job::Timber(..), Pinned::Thanks) => return None,
    };
    Some(sheet.finish())
}

fn ruled() -> Sheet {
    let mut sheet = Sheet::new(PAPER);
    for y in (21..TALL - 1).step_by(9) {
        sheet.fill(1, y, WIDE - 2, 1, RULE);
    }
    sheet
}

/// Everything below the heading.
#[allow(clippy::too_many_arguments)]
fn wanted(sheet: &mut Sheet, game: &Game, job: Job, who: usize, icon: Icon, colour: u32, kg: f32, [from, to]: [&str; 2]) {
    let trip = game.trip(job);
    let who = &game.people[who];
    sheet.draw(4, 13, icon, 2, colour);
    sheet.name(37, 13, who.name, who.build.top);
    sheet.write(38, 24, &far(trip.metres), INK);
    sheet.write(38, 32, &format!("{:.0}KG", kg.max(1.0)), INK);
    if let Some(snag) = snag(trip) {
        sheet.draw(66, 25, snag, 1, RED);
    }
    sheet.write(4, 42, from, INK);
    // What it pays, on a brass tag.
    let pay = game.pay(job).to_string();
    let wide = pay.len() * 6 + 3;
    sheet.fill(WIDE - 3 - wide, 41, wide, 9, 0xe0b040);
    sheet.write(WIDE - 1 - wide, 42, &pay, INK);
    let x = sheet.write(4, 51, "TO", FAINT);
    sheet.write(x + 2, 51, to, INK);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_lettered_on_a_card_fits_on_it() {
        let game = Game::new(42);
        for job in tango_core::island::Town::ALL.into_iter().flat_map(|t| game.nails(t)) {
            let (what, sign, who) = match job {
                Job::Run(k) => (game.runs.all[k].route.load, game.runs.all[k].route.sign, game.runs.all[k].route.to),
                Job::Errand(k) => (bare(game.errands[k].what), game.errands[k].sign.unwrap(), game.errands[k].who),
                Job::Timber(w, k) => ("timber", game.works.all[w].site().loads[k].sign.unwrap(), game.road_mender().unwrap()),
            };
            let room = |text: &str, from: usize| from + text.len() * 6 <= WIDE;
            assert!(room(what, 4), "{what}");
            assert!(sign[0].len() <= 9 && game.pay(job) < 100 && room(sign[1], 18), "{sign:?}");
            assert!(room(game.people[who].name, 39), "{}", game.people[who].name);
            assert!(card(&game, job, Pinned::Wanted).is_some());
        }
    }
}
