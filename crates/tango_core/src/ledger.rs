// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What has happened on the island, written down as it happens: who lifted
//! what and where, what fell off on which hill, who set the rover back on
//! its wheels. Nothing is written for the player's benefit and nothing is
//! made up afterwards; looking closely at a person or a thing reads back
//! the lines that concern it.

use crate::roster::Remap;
use serde::{Deserialize, Serialize};

mod rules;
pub use rules::Deed;

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Entry {
    /// Island time, seconds.
    pub t: f64,
    /// Where it happened.
    pub at: [f32; 2],
    pub deed: Deed,
}

impl Entry {
    /// The line as the rover's own driver would read it back.
    pub fn told(&self, game: &crate::game::Game) -> String {
        self.tell(game, crate::inspect::Subject::Rover)
    }
}

/// Where a loose thing was when it was last looked at.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Whereabouts {
    #[default]
    Loose,
    /// In the rover's claw.
    Held,
    /// On the rover's rack.
    Rack,
    /// In somebody's hands, or set down where they wanted it.
    Kept,
}

/// The most the book holds; the oldest lines go first.
const ROOM: usize = 1200;

#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct Ledger {
    #[serde(deserialize_with = "read_entries")]
    pub entries: Vec<Entry>,
    /// Metres each thing has ridden on the rover.
    #[serde(default)]
    pub rides: Vec<f32>,
    #[serde(default)]
    pub(crate) last: Vec<Whereabouts>,
    /// The rover's odometer when the rides were last brought up to date.
    #[serde(default)]
    pub(crate) odometer: f32,
}

impl Ledger {
    pub fn write(&mut self, t: f64, at: glam::Vec2, deed: Deed) {
        if self.entries.len() >= ROOM {
            self.entries.remove(0);
        }
        self.entries.push(Entry { t, at: at.to_array(), deed });
    }

    /// How many lines of one sort there are.
    pub fn count(&self, which: impl Fn(&Deed) -> bool) -> usize {
        self.entries.iter().filter(|e| which(&e.deed)).count()
    }

    /// After a load: everything the book names, found again where it is
    /// today. A line about somebody or something this island no longer has
    /// is dropped.
    pub(crate) fn fit(&mut self, now: &Remap) {
        self.entries = self.entries.iter().filter_map(|e| Some(Entry { deed: e.deed.moved(now)?, ..*e })).collect();
        self.rides = now.items.carry(&self.rides, 0.0);
        self.last = now.items.carry(&self.last, Whereabouts::Loose);
    }
}

// A retired deed may refer to a roster we no longer have. Discard just
// that line, as fit does for a missing person. Never hide a bad payload
// for a known tag, or a damaged timestamp or position.
fn read_entries<'de, D: serde::Deserializer<'de>>(input: D) -> Result<Vec<Entry>, D::Error> {
    use serde_json::Value;
    #[derive(Deserialize)]
    struct Saved {
        t: f64,
        at: [f32; 2],
        deed: Value,
    }

    let lines = Vec::<Saved>::deserialize(input)?;
    let mut entries = Vec::with_capacity(lines.len());
    for Saved { t, at, deed } in lines {
        let tag = match &deed {
            Value::String(tag) => Some(tag),
            Value::Object(fields) if fields.len() == 1 => fields.keys().next(),
            _ => None,
        };
        if tag.is_some_and(|name| !Deed::known(name)) {
            continue;
        }
        let deed = serde_json::from_value(deed).map_err(serde::de::Error::custom)?;
        entries.push(Entry { t, at, deed });
    }
    Ok(entries)
}
