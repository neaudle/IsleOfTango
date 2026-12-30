// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the rover's own body says about where it has been: road dirt that
//! builds up under way and comes off in rain or a ford, scrapes where it
//! hit something hard, and the small things people have fixed to it in
//! thanks. All of it is the same machine in every view and in the save.

use crate::island;
use crate::ledger::{Deed, Ledger};
use crate::people::Errand;
use crate::rover::{Rover, RoverSpec};
use crate::world::Surface;
use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

/// A scrape in the paint, where the body met something hard.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Scuff {
    /// Where on the body, in its own frame (metres from the centre of mass).
    pub at: [f32; 3],
    /// How hard the knock was.
    pub kmh: f32,
    /// Island time, seconds, and where on the island.
    pub t: f64,
    pub place: [f32; 2],
}

/// Something somebody fixed to the rover.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Keepsake {
    /// Tove's leftover hull paint, brushed along the back of the tub.
    RedStripe,
    /// One of Ibuki's cork net floats, tied to the rack rail.
    CorkFloat,
    /// A strip of Renn's green aerial ribbon on the whip.
    Ribbon,
    /// A depot stores tag wired to the front of the rack.
    StoresTag,
    /// A tuft of carded wool from Bram's engine, tied to the rack.
    WoolTuft,
    /// Sorrel's red flock mark, dabbed on the rump like one of her ewes.
    Raddle,
    /// A googly eye out of Yrsa's pocket, stuck on the nose beside the lens.
    GooglyEye,
    /// Ribbed rubber off the ferry's old deck, cut by Maro to fit the lid.
    /// The one keepsake that does a job: a load on it slides less.
    DeckMat,
    /// A wooden token good for one bath at Kettle Spring, on a red cord.
    BathToken,
}

pub const KEEPSAKES: [Keepsake; 9] = [Keepsake::BathToken, Keepsake::RedStripe, Keepsake::CorkFloat, Keepsake::Ribbon, Keepsake::StoresTag, Keepsake::WoolTuft, Keepsake::Raddle, Keepsake::GooglyEye, Keepsake::DeckMat];

impl Keepsake {
    /// Whose it is to give.
    pub fn who(self) -> usize {
        match self {
            Keepsake::RedStripe => island::TOVE,
            Keepsake::CorkFloat => island::IBUKI,
            Keepsake::Ribbon => island::RENN,
            Keepsake::StoresTag | Keepsake::DeckMat => island::MARO,
            Keepsake::WoolTuft => island::BRAM,
            Keepsake::Raddle => island::SORREL,
            Keepsake::GooglyEye => island::YRSA,
            Keepsake::BathToken => island::SANNA,
        }
    }

    /// What it is, as it would be described on the rover.
    pub fn name(self) -> &'static str {
        match self {
            Keepsake::RedStripe => "a stripe of red hull paint across the back of the tub",
            Keepsake::CorkFloat => "a cork net float tied to the rack rail",
            Keepsake::Ribbon => "a green aerial ribbon on the whip",
            Keepsake::StoresTag => "a yellow depot stores tag wired to the rack",
            Keepsake::WoolTuft => "a tuft of carded wool tied to the rack",
            Keepsake::Raddle => "a dab of red flock mark on the rump",
            Keepsake::GooglyEye => "a googly eye stuck on the nose beside the lens",
            Keepsake::DeckMat => "ribbed matting on the lid, where a load slides less",
            Keepsake::BathToken => "a wooden bath token on a red cord, hung from the rack",
        }
    }

    /// What they did to put it there, said to the rover.
    pub fn deed(self) -> &'static str {
        match self {
            Keepsake::RedStripe => "brushed a stripe of red hull paint across the back of your tub",
            Keepsake::CorkFloat => "tied a cork net float to your rack rail",
            Keepsake::Ribbon => "tied a green aerial ribbon to your whip",
            Keepsake::StoresTag => "wired a yellow depot stores tag to your rack",
            Keepsake::WoolTuft => "tied a tuft of carded wool to your rack",
            Keepsake::Raddle => "dabbed her red flock mark on your rump",
            Keepsake::GooglyEye => "stuck a googly eye on your nose, beside the lens",
            Keepsake::DeckMat => "laid ribbed matting on your lid, so loads slide less",
            Keepsake::BathToken => "hung a wooden bath token from your rack, on a red cord",
        }
    }

    /// Why they gave it.
    pub fn why(self) -> &'static str {
        match self {
            Keepsake::RedStripe => "what was left on the brush when the skiff was done",
            Keepsake::CorkFloat => "for bringing the glass one home",
            Keepsake::Ribbon => "the same as the relay's own guy wires wear",
            Keepsake::StoresTag => "so the stores book has the rover in it too",
            Keepsake::WoolTuft => "the first off the engine once it ran again",
            Keepsake::Raddle => "the same mark her ewes carry",
            Keepsake::GooglyEye => "so the lens has another eye to go with it",
            Keepsake::DeckMat => "cut from the ferry's old deck for a rover that keeps turning up with what people are short of",
            Keepsake::BathToken => "good for one bath, at the spring you set running",
        }
    }

    /// Where on the body it goes, in the rover's own frame: the spot a
    /// hand reaches for to put it there.
    pub fn mount(self, spec: &RoverSpec) -> Vec3 {
        let h = spec.body_half;
        spec.body_offset
            + match self {
                Keepsake::RedStripe => Vec3::new(0.0, h.y - 0.066, h.z),
                Keepsake::CorkFloat => Vec3::new(h.x, h.y + 0.03, h.z - 0.03),
                Keepsake::Ribbon => Vec3::new(-h.x + 0.03, h.y + 0.3, h.z - 0.04),
                Keepsake::StoresTag => Vec3::new(-0.08, h.y + 0.04, -h.z + 0.13),
                Keepsake::WoolTuft => Vec3::new(-h.x, h.y + 0.05, 0.02),
                Keepsake::Raddle => Vec3::new(h.x * 0.68, h.y - 0.0225, h.z + 0.01),
                Keepsake::GooglyEye => Vec3::new(-h.x + 0.055, h.y - 0.045, -h.z),
                Keepsake::DeckMat => Vec3::new(-h.x, h.y + 0.02, 0.07),
                Keepsake::BathToken => Vec3::new(h.x, h.y + 0.03, -0.05),
            }
    }

    /// Have they reason to give it yet?
    pub fn earned(self, errands: &[Errand], ledger: &Ledger) -> bool {
        let done = |e: usize| errands.get(e).is_some_and(|e| e.finished.is_some());
        match self {
            Keepsake::RedStripe => done(island::PAINT_ERRAND),
            Keepsake::CorkFloat => done(island::FLOAT_ERRAND),
            Keepsake::Ribbon => ledger.count(|d| matches!(d, Deed::Supplied(island::RENN, _))) > 0,
            Keepsake::StoresTag => done(island::LAMP_ERRAND) || done(island::GREENS_ERRAND),
            Keepsake::WoolTuft => done(island::BELT_ERRAND),
            Keepsake::Raddle => ledger.count(|d| matches!(d, Deed::Herded(_))) > 0,
            // Once they have had a proper look at it, it plainly needs one.
            Keepsake::GooglyEye => ledger.count(|d| matches!(d, Deed::Peered(_))) > 0,
            Keepsake::BathToken => ledger.count(|d| matches!(d, Deed::SpringFreed)) > 0,
            Keepsake::DeckMat => ledger.count(|d| matches!(d, Deed::Supplied(..))) >= crate::runs::REGULAR,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Gift {
    pub what: Keepsake,
    /// Island time it was put on, seconds.
    pub t: f64,
}

/// The most scrapes the paint keeps; after that the faintest goes.
const ROOM: usize = 36;
/// Knocks softer than this (m/s) leave no mark.
pub const MARKING: f32 = 2.5;

#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct Wear {
    /// Road dirt on the tub and wheels, 0 clean .. 1 caked.
    pub mud: f32,
    pub scuffs: Vec<Scuff>,
    pub gifts: Vec<Gift>,
}

/// How much of itself a surface leaves on whatever drives over it.
fn dirt(surface: Surface, wet: f32) -> f32 {
    match surface {
        Surface::Mud => 1.0,
        Surface::Dirt => 0.22 + 0.6 * wet,
        Surface::Grass => 0.03 + 0.2 * wet,
        Surface::Sand => 0.1,
        Surface::Gravel => 0.05 + 0.08 * wet,
        Surface::Asphalt | Surface::Rock | Surface::Deck | Surface::Snow | Surface::Water => 0.0,
    }
}

impl Wear {
    /// The rover as it is handed over: scuffed but serviceable. These marks
    /// are from before the driver's time (`t` below zero says so).
    pub fn worn(spec: &RoverSpec) -> Self {
        let h = spec.body_half;
        let o = spec.body_offset;
        let old = |x: f32, y: f32, z: f32, kmh: f32| Scuff { at: (o + Vec3::new(x, y, z)).to_array(), kmh, t: -1.0, place: [0.0; 2] };
        Self {
            mud: 0.0,
            scuffs: vec![
                old(h.x, -h.y * 0.35, h.z * 0.55, 14.0),
                old(-h.x * 0.7, -h.y * 0.5, h.z, 11.0),
                old(-h.x, h.y * 0.1, -h.z * 0.3, 10.0),
            ],
            gifts: Vec::new(),
        }
    }

    pub fn has(&self, what: Keepsake) -> bool {
        self.gifts.iter().any(|g| g.what == what)
    }

    /// The last thing somebody gave.
    pub fn latest_from(&self, who: usize) -> Option<Keepsake> {
        self.gifts.iter().rev().map(|g| g.what).find(|k| k.who() == who)
    }

    /// Dirt comes up off the wheels and goes again in the wet.
    pub fn step(&mut self, rover: &Rover, rain: f32, wet: f32, dt: f32) {
        let r = rover.spec.wheel_radius;
        let mut gain = 0.0;
        let mut rinse = rain * 0.004;
        for w in &rover.wheels {
            if !w.grounded {
                continue;
            }
            if w.surface == Surface::Water {
                // Rolling through standing water takes it off fast.
                rinse += 0.05 + 0.03 * (w.spin * r).abs().min(4.0);
                continue;
            }
            let d = dirt(w.surface, wet);
            // Thrown up by every metre rolled, and far more by a spinning tyre.
            gain += d * ((w.spin * r).abs() * 0.0028 + w.slip.clamp(0.0, 6.0) * 0.006);
        }
        self.mud = (self.mud + gain * (1.0 - self.mud) * dt - rinse * dt).clamp(0.0, 1.0);
    }

    /// The body met something at `at` (in its own frame) at `speed` m/s.
    /// True if it left a new mark or deepened an old one.
    pub fn knock(&mut self, spec: &RoverSpec, at: Vec3, speed: f32, t: f64, place: Vec2) -> bool {
        if speed < MARKING {
            return false;
        }
        // Onto the skin of the tub: the mark is where the paint is.
        let h = spec.body_half;
        let q = (at - spec.body_offset).clamp(-h, h);
        let room = h - q.abs();
        let q = if room.x <= room.y && room.x <= room.z {
            Vec3::new(h.x * q.x.signum(), q.y, q.z)
        } else if room.z <= room.y {
            Vec3::new(q.x, q.y, h.z * q.z.signum())
        } else {
            Vec3::new(q.x, h.y * q.y.signum(), q.z)
        };
        let at = q + spec.body_offset;
        let kmh = speed * 3.6;
        if let Some(old) = self.scuffs.iter_mut().find(|s| Vec3::from(s.at).distance(at) < 0.06) {
            if kmh <= old.kmh {
                return false;
            }
            old.kmh = kmh;
            old.t = t;
            old.place = place.to_array();
            return true;
        }
        if self.scuffs.len() >= ROOM {
            let faintest = (0..self.scuffs.len()).min_by(|&a, &b| self.scuffs[a].kmh.total_cmp(&self.scuffs[b].kmh)).unwrap();
            if self.scuffs[faintest].kmh >= kmh {
                return false;
            }
            self.scuffs.remove(faintest);
        }
        self.scuffs.push(Scuff { at: at.to_array(), kmh, t, place: place.to_array() });
        true
    }

    /// Which part of the body a mark is on, as somebody looking would say.
    pub fn side(spec: &RoverSpec, s: &Scuff) -> &'static str {
        let h = spec.body_half;
        let q = Vec3::from(s.at) - spec.body_offset;
        let corner = (h.x - q.x.abs() < 0.06) as u8 + (h.z - q.z.abs() < 0.06) as u8;
        if h.y - q.y < 0.03 {
            if corner > 0 { "a corner of the lid" } else { "the lid" }
        } else if corner == 2 {
            match (q.x > 0.0, q.z > 0.0) {
                (false, false) => "the front left corner",
                (true, false) => "the front right corner",
                (false, true) => "the back left corner",
                (true, true) => "the back right corner",
            }
        } else if h.z - q.z.abs() < 0.03 {
            if q.z < 0.0 { "the nose" } else { "the back" }
        } else if q.y + h.y < 0.03 {
            "the belly"
        } else if q.x < 0.0 {
            "the left side"
        } else {
            "the right side"
        }
    }

    /// How the dirt would be described, if there is enough to mention.
    pub fn grime(&self) -> Option<&'static str> {
        match self.mud {
            m if m > 0.75 => Some("Caked in mud to the lid."),
            m if m > 0.45 => Some("Mud up both sides."),
            m if m > 0.18 => Some("Road dirt round the wheels."),
            _ => None,
        }
    }
}
