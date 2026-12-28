// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rover's face: a small round screen on its nose, a grid of lamps
//! behind dark glass. Left alone it shows a pair of eyes that say how the
//! machine is getting on. A dial clicks it round to a few plain signs, and
//! anybody standing where they can see the glass may answer one.
//!
//! The rover has no voice. This and the way it moves are all it can say.

use serde::{Deserialize, Serialize};

/// What the dial is turned to.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Sign {
    /// Nothing asked: the eyes.
    #[default]
    Eyes,
    /// An open hand.
    Hello,
    /// A heart.
    Thanks,
    /// A question mark: whose is this thing I am carrying?
    Ask,
    /// A battery with one bar left: I am running flat.
    Low,
}

pub const DIAL: [Sign; 5] = [Sign::Eyes, Sign::Hello, Sign::Thanks, Sign::Low, Sign::Ask];

/// How the machine is getting on, as its eyes show it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mood {
    Calm,
    Blink,
    /// Something went well.
    Glad,
    /// A knock, or the arm at its limit.
    Wince,
    /// Lying on its side.
    Dizzy,
    /// Water in the electrics.
    Out,
    /// Battery flat, or resting on a charger.
    Drowsy,
}

/// Seconds a sign has to stay up before anybody takes it as meant.
pub const READ: f32 = 0.5;
/// Seconds a sign stays up before the eyes come back.
pub const LINGER: f32 = 7.0;

/// Rows of lamps, top to bottom. Bit 10 is the left-hand column as somebody
/// facing the rover sees it.
pub type Glyph = [u16; 11];
pub const GRID: usize = 11;

#[derive(Clone, Copy, Debug, Default)]
pub struct Face {
    pub sign: Sign,
    /// Seconds the dial has rested on this sign.
    pub held: f32,
    /// Counts each time a sign has stayed up long enough to be read.
    pub serial: u32,
    /// Seconds of gladness and of wincing left.
    pub glad: f32,
    pub wince: f32,
}

impl Face {
    /// One click of the dial, forward or back.
    pub fn turn(&mut self, by: i32) {
        let at = DIAL.iter().position(|s| *s == self.sign).unwrap_or(0) as i32;
        self.set(DIAL[(at + by).rem_euclid(DIAL.len() as i32) as usize]);
    }

    pub fn set(&mut self, sign: Sign) {
        if sign != self.sign {
            self.sign = sign;
            self.held = 0.0;
        }
    }

    /// The sign, once it has been up long enough to be read.
    pub fn showing(&self) -> Option<Sign> {
        (self.sign != Sign::Eyes && self.held >= READ).then_some(self.sign)
    }

    pub fn step(&mut self, dt: f32) {
        let before = self.held;
        self.held += dt;
        self.glad = (self.glad - dt).max(0.0);
        self.wince = (self.wince - dt).max(0.0);
        if self.sign == Sign::Eyes {
            return;
        }
        if before < READ && self.held >= READ {
            self.serial = self.serial.wrapping_add(1);
        }
        if self.held > LINGER {
            self.set(Sign::Eyes);
        }
    }
}

fn rows(art: [&str; GRID]) -> Glyph {
    art.map(|row| row.bytes().fold(0u16, |bits, b| (bits << 1) | (b == b'#') as u16))
}

/// The lamps lit for a sign.
pub fn sign_glyph(sign: Sign) -> Glyph {
    rows(match sign {
        Sign::Eyes => return eyes(Mood::Calm, 0),
        Sign::Hello => [
            "....#.#....",
            "..#.#.#.#..",
            "..#.#.#.#..",
            "..#.#.#.#..",
            "#.#######..",
            "#.#######..",
            ".########..",
            "..#######..",
            "...#####...",
            "...#####...",
            "...........",
        ],
        Sign::Thanks => [
            "...........",
            "..##...##..",
            ".####.####.",
            ".#########.",
            ".#########.",
            "..#######..",
            "...#####...",
            "....###....",
            ".....#.....",
            "...........",
            "...........",
        ],
        Sign::Ask => [
            "...........",
            "...#####...",
            "..##...##..",
            ".......##..",
            "......##...",
            ".....##....",
            ".....##....",
            "...........",
            ".....##....",
            ".....##....",
            "...........",
        ],
        Sign::Low => [
            "...........",
            "...........",
            ".#########.",
            ".#.......##",
            ".#.##....##",
            ".#.##....##",
            ".#.##....##",
            ".#.......##",
            ".#########.",
            "...........",
            "...........",
        ],
    })
}

/// The eyes for a mood. `look` slides them a lamp left (-1) or right (1), as
/// somebody facing the rover sees it.
pub fn eyes(mood: Mood, look: i32) -> Glyph {
    let glyph = rows(match mood {
        Mood::Calm => [
            "...........",
            "...........",
            "...........",
            ".###...###.",
            ".###...###.",
            ".###...###.",
            ".###...###.",
            "...........",
            "...........",
            "...........",
            "...........",
        ],
        Mood::Blink => [
            "...........",
            "...........",
            "...........",
            "...........",
            "...........",
            ".###...###.",
            "...........",
            "...........",
            "...........",
            "...........",
            "...........",
        ],
        Mood::Glad => [
            "...........",
            "...........",
            "...........",
            "..#.....#..",
            ".#.#...#.#.",
            "#...#.#...#",
            "...........",
            "...........",
            "...........",
            "...........",
            "...........",
        ],
        Mood::Wince => [
            "...........",
            "...........",
            ".#.......#.",
            "..#.....#..",
            "...#...#...",
            "..#.....#..",
            ".#.......#.",
            "...........",
            "...........",
            "...........",
            "...........",
        ],
        Mood::Dizzy => [
            "...........",
            "...........",
            ".###...###.",
            ".#.....#...",
            ".#.#...#.#.",
            ".###...###.",
            "...........",
            "...........",
            "...........",
            "...........",
            "...........",
        ],
        Mood::Out => [
            "...........",
            "...........",
            "...........",
            "#.#.....#.#",
            ".#.......#.",
            "#.#.....#.#",
            "...........",
            "...........",
            "...........",
            "...........",
            "...........",
        ],
        Mood::Drowsy => [
            "...........",
            "...........",
            "...........",
            "...........",
            "...........",
            ".###...###.",
            "..#.....#..",
            "...........",
            "...........",
            "...........",
            "...........",
        ],
    });
    // Only eyes with a lamp to spare at each edge can slide.
    let room = glyph.iter().all(|row| row & 0b100_0000_0001 == 0);
    match look {
        l if l < 0 && room => glyph.map(|row| row << 1),
        l if l > 0 && room => glyph.map(|row| row >> 1),
        _ => glyph,
    }
}
