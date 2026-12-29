// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The driver's panel and what is wired to it. It has a few holes, and each
//! takes either a switch or a meter. A wire decides which: run one from
//! something that can be turned on and there is a switch at the end of it,
//! from something that can be measured and there is a meter. Several things
//! can hang on one switch and go on and off together.
//!
//! The rover never needs any of it. What is not wired looks after itself or
//! has its own control, and tells its own story by how it behaves.
//!
//! A switch has no memory: it stands wherever the things on it are, so the
//! panel cannot disagree with the machine. To add something to wire, give it
//! a `Lead` and answer for it in `game/panel.rs`.

/// How many holes the cooler's own panel has.
pub const HOLES: usize = 4;
/// How many more a meter box adds (`kit.rs`). They take no switch.
pub const EXTRA: usize = 3;

/// The end of a wire on the rover.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Lead {
    #[default]
    Lamps,
    Blower,
    Soft,
    Boost,
    Crawl,
    Lock,
    Volts,
    Watts,
    Heat,
    Air,
    Line,
}

impl Lead {
    pub const ALL: [Lead; 11] = [
        Lead::Lamps, Lead::Blower, Lead::Soft, Lead::Boost, Lead::Crawl, Lead::Lock,
        Lead::Volts, Lead::Watts, Lead::Heat, Lead::Air, Lead::Line,
    ];

    /// Goes on a switch. The others go on a meter.
    pub fn switched(self) -> bool {
        matches!(self, Lead::Lamps | Lead::Blower | Lead::Soft | Lead::Boost | Lead::Crawl | Lead::Lock)
    }

    /// What it goes by in a save and in typed commands. Never changes.
    pub fn key(self) -> &'static str {
        match self {
            Lead::Lamps => "lamps",
            Lead::Blower => "blower",
            Lead::Soft => "soft",
            Lead::Boost => "boost",
            Lead::Crawl => "crawl",
            Lead::Lock => "lock",
            Lead::Volts => "volts",
            Lead::Watts => "watts",
            Lead::Heat => "heat",
            Lead::Air => "air",
            Lead::Line => "line",
        }
    }

    pub fn of(key: &str) -> Option<Lead> {
        Lead::ALL.into_iter().find(|l| l.key() == key)
    }

    pub fn name(self) -> &'static str {
        match self {
            Lead::Lamps => "lamp bar",
            Lead::Blower => "drive blower",
            Lead::Soft => "tyre valve",
            Lead::Boost => "drive, boost",
            Lead::Crawl => "drive, crawl",
            Lead::Lock => "diff locks",
            Lead::Volts => "battery volts",
            Lead::Watts => "power drawn",
            Lead::Heat => "drive heat",
            Lead::Air => "tyre pressure",
            Lead::Line => "winch pull",
        }
    }

    /// Lettered beside its switch, or after the figure on its meter.
    pub fn short(self) -> &'static str {
        match self {
            Lead::Lamps => "LAMPS",
            Lead::Blower => "FAN",
            Lead::Soft => "SOFT",
            Lead::Boost => "BOOST",
            Lead::Crawl => "CRAWL",
            Lead::Lock => "LOCK",
            Lead::Volts => "V",
            Lead::Watts => "W",
            Lead::Heat => "\u{b0}C",
            Lead::Air => "kPa",
            Lead::Line => "N",
        }
    }

    pub fn does(self) -> &'static str {
        match self {
            Lead::Lamps => "Lights the road. With the dusk relay on they also come on by themselves.",
            Lead::Blower => "On a switch it runs when you say, and only then. Unwired, it cuts in by itself when the drive is hot.",
            Lead::Soft => "On lets the tyres down for soft ground. Off pumps them up again.",
            Lead::Boost => "On is boost: more pull, more heat, more draw.",
            Lead::Crawl => "On is crawl: slow and steady.",
            Lead::Lock => "On holds each driven pair together once neither is spinning wildly. Unwired, it goes in with crawl.",
            Lead::Volts => "Falls under load. Low, the motors weaken and the lamps dim.",
            Lead::Watts => "What is being drawn from the battery that turns the wheels.",
            Lead::Heat => "In the red, the drive is close to cutting itself back.",
            Lead::Air => "Low floats on mud and sand. High rolls easily on the road.",
            Lead::Line => "How hard the winch line is pulling.",
        }
    }
}

/// What a needle shows: where it stands, the ends of its scale, and where on
/// it the trouble is.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Reading {
    pub value: f32,
    pub scale: (f32, f32),
    pub red: Option<(f32, f32)>,
}

impl Reading {
    /// How far up the scale a value is, 0..1.
    pub fn along(&self, value: f32) -> f32 {
        ((value - self.scale.0) / (self.scale.1 - self.scale.0)).clamp(0.0, 1.0)
    }

    pub fn bad(&self) -> bool {
        self.red.is_some_and(|(from, to)| (from..=to).contains(&self.value))
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Panel {
    /// What is wired to each hole: any number of switched leads, or one meter's.
    pub holes: Vec<Vec<Lead>>,
    /// The blower was last switched on. It means nothing until it is wired.
    pub blower: bool,
    /// The same for the differential locks.
    pub lock: bool,
    /// The dusk relay is off: the lamps light when they are thrown and not before.
    pub no_dusk: bool,
}

impl Default for Panel {
    /// As the depot wired it: the lamps, and the readings worth having.
    fn default() -> Self {
        let holes: [Lead; HOLES] = [Lead::Lamps, Lead::Volts, Lead::Heat, Lead::Air];
        Panel { holes: holes.map(|l| vec![l]).to_vec(), blower: false, lock: false, no_dusk: false }
    }
}

impl Panel {
    pub fn hole_of(&self, lead: Lead) -> Option<usize> {
        self.holes.iter().position(|h| h.contains(&lead))
    }

    /// The meter in a hole, if that is what it has.
    pub fn meter(&self, hole: usize) -> Option<Lead> {
        self.holes.get(hole)?.first().copied().filter(|l| !l.switched())
    }

    /// What stops a wire being run from this lead to this hole. A meter
    /// takes the place of another meter, and a switch takes one more wire.
    pub fn clash(&self, lead: Lead, hole: usize) -> Option<&'static str> {
        let Some(there) = self.holes.get(hole) else { return Some("THERE IS NO SUCH HOLE") };
        if hole >= HOLES && lead.switched() {
            return Some("THE METER BOX TAKES NO SWITCHES");
        }
        if there.iter().any(|l| l.switched() != lead.switched()) {
            return Some(if lead.switched() { "THERE IS A METER IN THAT HOLE" } else { "THERE IS A SWITCH IN THAT HOLE" });
        }
        let against = match lead {
            Lead::Boost => Lead::Crawl,
            Lead::Crawl => Lead::Boost,
            _ => return None,
        };
        there.contains(&against).then_some("ONE SWITCH CANNOT ASK FOR BOOST AND CRAWL")
    }

    /// The holes there are with a meter box on, or without. Whatever was
    /// wired to one that goes comes off the panel.
    pub fn fit(&mut self, box_on: bool) {
        self.holes.resize(HOLES + if box_on { EXTRA } else { 0 }, Vec::new());
    }

    /// Run a lead's wire to a hole, or take it off the panel.
    pub fn wire(&mut self, lead: Lead, hole: Option<usize>) -> Result<(), &'static str> {
        if let Some(why) = hole.and_then(|h| self.clash(lead, h)) {
            return Err(why);
        }
        if self.hole_of(lead) == hole {
            return Ok(());
        }
        for h in &mut self.holes {
            h.retain(|l| *l != lead);
        }
        if let Some(h) = hole {
            if !lead.switched() {
                self.holes[h].clear();
            }
            self.holes[h].push(lead);
        }
        Ok(())
    }
}
