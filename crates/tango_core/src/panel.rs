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
//!
//! A relay box (`kit.rs`) adds two [`Relay`]s. Each has a wire from something
//! that can be measured and pulls in when that passes the mark on its dial,
//! throwing whatever is wired to its far side as a hand on a switch would.
//! The dial is only a share of the scale it is reading: move the wire to
//! another sender and the same setting means something else.

/// How many holes the cooler's own panel has.
pub const HOLES: usize = 4;
/// How many more a meter box adds (`kit.rs`). They take no switch.
pub const EXTRA: usize = 3;
/// How many relays are in a relay box, and how many clicks their dials have.
pub const RELAYS: usize = 2;
pub const CLICKS: u8 = 20;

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
    Generator,
    Volts,
    Watts,
    Heat,
    Air,
    Line,
    Fuel,
    Speed,
    Slip,
    Tilt,
    Light,
}

impl Lead {
    pub const ALL: [Lead; 17] = [
        Lead::Lamps, Lead::Blower, Lead::Soft, Lead::Boost, Lead::Crawl, Lead::Lock, Lead::Generator,
        Lead::Volts, Lead::Watts, Lead::Heat, Lead::Air, Lead::Line, Lead::Fuel,
        Lead::Speed, Lead::Slip, Lead::Tilt, Lead::Light,
    ];

    /// Goes on a switch. The others go on a meter.
    pub fn switched(self) -> bool {
        matches!(self, Lead::Lamps | Lead::Blower | Lead::Soft | Lead::Boost | Lead::Crawl | Lead::Lock | Lead::Generator)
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
            Lead::Generator => "generator",
            Lead::Fuel => "fuel",
            Lead::Volts => "volts",
            Lead::Watts => "watts",
            Lead::Heat => "heat",
            Lead::Air => "air",
            Lead::Line => "line",
            Lead::Speed => "speed",
            Lead::Slip => "slip",
            Lead::Tilt => "tilt",
            Lead::Light => "light",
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
            Lead::Generator => "generator",
            Lead::Fuel => "generator fuel",
            Lead::Volts => "battery volts",
            Lead::Watts => "power drawn",
            Lead::Heat => "drive heat",
            Lead::Air => "tyre pressure",
            Lead::Line => "winch pull",
            Lead::Speed => "road speed",
            Lead::Slip => "wheel slip",
            Lead::Tilt => "nose up / down",
            Lead::Light => "daylight",
        }
    }

    /// Lettered beside its switch.
    pub fn short(self) -> &'static str {
        match self {
            Lead::Lamps => "LAMPS",
            Lead::Blower => "FAN",
            Lead::Soft => "SOFT",
            Lead::Boost => "BOOST",
            Lead::Crawl => "CRAWL",
            Lead::Lock => "LOCK",
            Lead::Generator => "GEN",
            Lead::Fuel => "FUEL",
            Lead::Volts => "VOLTS",
            Lead::Watts => "WATTS",
            Lead::Heat => "HEAT",
            Lead::Air => "AIR",
            Lead::Line => "PULL",
            Lead::Speed => "SPEED",
            Lead::Slip => "SLIP",
            Lead::Tilt => "TILT",
            Lead::Light => "LIGHT",
        }
    }

    /// A reading as its meter letters it.
    pub fn figure(self, value: f32) -> String {
        match self {
            Lead::Volts => format!("{value:.1}V"),
            Lead::Watts => format!("{value:.0}W"),
            Lead::Heat => format!("{value:.0}\u{b0}C"),
            Lead::Air => format!("{value:.0}kPa"),
            Lead::Line => format!("{value:.0}N"),
            Lead::Speed => format!("{value:.0}km/h"),
            Lead::Fuel => format!("{value:.0}% FUEL"),
            Lead::Slip => format!("{value:.1} SLIP"),
            Lead::Tilt if value.round() == 0.0 => "LEVEL".into(),
            Lead::Tilt => format!("{:.0}\u{b0}{}", value.abs(), if value > 0.0 { "UP" } else { "DOWN" }),
            Lead::Light => format!("{value:.0}% SUN"),
            _ => String::new(),
        }
    }

    /// The ends of the scale it is read on.
    pub fn scale(self) -> (f32, f32) {
        match self {
            Lead::Volts => (16.0, 26.0),
            Lead::Watts => (0.0, 1000.0),
            Lead::Heat => (10.0, 100.0),
            Lead::Air => (0.0, 110.0),
            Lead::Line => (0.0, 400.0),
            Lead::Speed => (0.0, 60.0),
            Lead::Slip => (0.0, 10.0),
            Lead::Tilt => (-40.0, 40.0),
            _ => (0.0, 100.0),
        }
    }

    pub fn does(self) -> &'static str {
        match self {
            Lead::Lamps => "Lights the road. The dusk relay brings them on at night, unless a relay box works them.",
            Lead::Blower => "On a switch it runs when you say, and only then. Unwired, it cuts in by itself when the drive is hot.",
            Lead::Soft => "On lets the tyres down for soft ground. Off pumps them up again.",
            Lead::Boost => "On is boost: more pull, more heat, more draw.",
            Lead::Crawl => "On is crawl: slow and steady.",
            Lead::Lock => "On holds each driven pair together once neither is spinning wildly. Unwired, it goes in with crawl.",
            Lead::Generator => "Starts it, as hard as it was last run, and stops it. On a relay it can mind the battery by itself.",
            Lead::Fuel => "What is left in the generator's tank.",
            Lead::Volts => "Falls under load. Low, the motors weaken and the lamps dim.",
            Lead::Watts => "What is being drawn from the battery that turns the wheels.",
            Lead::Heat => "In the red, the drive is close to cutting itself back.",
            Lead::Air => "Low floats on mud and sand. High rolls easily on the road.",
            Lead::Line => "How hard the winch line is pulling.",
            Lead::Speed => "Over the ground, either way.",
            Lead::Slip => "How fast the worst of the driven tyres is scrubbing over the ground, km/h.",
            Lead::Tilt => "How steeply the nose points up or down.",
            Lead::Light => "How bright the day is. The dusk relay lights the lamps at 32%.",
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

/// One relay of the relay box: a switch thrown by a reading.
#[derive(Clone, PartialEq, Debug)]
pub struct Relay {
    /// What it goes by.
    pub sense: Option<Lead>,
    /// What it throws.
    pub works: Vec<Lead>,
    /// Where on the scale of what it senses it pulls in, in `CLICKS`.
    pub dial: u8,
    /// It pulls in under the mark, and not over it.
    pub below: bool,
    /// Its driver has taken it out of use for now.
    pub off: bool,
    /// It has pulled in.
    pub shut: bool,
    /// How long what it senses has been telling it otherwise, s.
    pub lag: f32,
}

impl Default for Relay {
    fn default() -> Self {
        Relay { sense: None, works: Vec::new(), dial: CLICKS / 2, below: false, off: false, shut: false, lag: 0.0 }
    }
}

impl Relay {
    /// The mark, in whatever it senses.
    pub fn mark(&self) -> Option<f32> {
        let (low, high) = self.sense?.scale();
        Some(low + (high - low) * self.dial as f32 / CLICKS as f32)
    }

    /// The dial round some clicks, to a stop at either end.
    pub fn turn(&mut self, by: i32) {
        self.dial = (self.dial as i32 + by).clamp(0, CLICKS as i32) as u8;
    }

    /// Whether a reading has it pulled in. One that has lets go only once
    /// it is well back past the mark.
    pub fn asks(&self, reading: &Reading) -> bool {
        const SLACK: f32 = 0.02;
        let mark = self.dial as f32 / CLICKS as f32;
        let slack = if self.shut { SLACK } else { 0.0 };
        let (low, high) = reading.scale;
        let at = (reading.value - low) / (high - low);
        if self.below { at < mark + slack } else { at > mark - slack }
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
    /// None without a relay box.
    pub relays: Vec<Relay>,
}

impl Default for Panel {
    /// As the depot wired it: the lamps, and the readings worth having.
    fn default() -> Self {
        let holes: [Lead; HOLES] = [Lead::Lamps, Lead::Volts, Lead::Heat, Lead::Air];
        Panel { holes: holes.map(|l| vec![l]).to_vec(), blower: false, lock: false, no_dusk: false, relays: Vec::new() }
    }
}

impl Panel {
    pub fn hole_of(&self, lead: Lead) -> Option<usize> {
        self.holes.iter().position(|h| h.contains(&lead))
    }

    /// The relay a lead is thrown by.
    pub fn relay_of(&self, lead: Lead) -> Option<usize> {
        self.relays.iter().position(|r| r.works.contains(&lead))
    }

    /// It is on a switch or a relay, and does only as that says.
    pub fn wired(&self, lead: Lead) -> bool {
        self.hole_of(lead).is_some() || self.relay_of(lead).is_some()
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
        against(lead, there)
    }

    /// The same for the far side of a relay.
    pub fn relay_clash(&self, lead: Lead, relay: usize) -> Option<&'static str> {
        let Some(there) = self.relays.get(relay) else { return Some("THERE IS NO RELAY BOX ON THE ROVER") };
        if !lead.switched() {
            return Some("THAT IS SOMETHING TO SENSE  it cannot be switched");
        }
        against(lead, &there.works)
    }

    /// The holes there are with a meter box on, or without. Whatever was
    /// wired to one that goes comes off the panel.
    pub fn fit(&mut self, box_on: bool) {
        self.holes.resize(HOLES + if box_on { EXTRA } else { 0 }, Vec::new());
    }

    /// The relays there are with a relay box on, or without.
    pub fn fit_relays(&mut self, box_on: bool) {
        self.relays.resize(if box_on { RELAYS } else { 0 }, Relay::default());
    }

    /// Run something that can be switched to the far side of a relay. It
    /// comes off whatever it was on.
    pub fn wire_relay(&mut self, lead: Lead, relay: usize) -> Result<(), &'static str> {
        if let Some(why) = self.relay_clash(lead, relay) {
            return Err(why);
        }
        if self.relay_of(lead) != Some(relay) {
            self.loose(lead);
            self.relays[relay].works.push(lead);
        }
        Ok(())
    }

    /// Off every switch, meter and relay it works or is worked by. What a
    /// relay senses is a wire of the relay's own, and stays.
    fn loose(&mut self, lead: Lead) {
        self.holes.iter_mut().chain(self.relays.iter_mut().map(|r| &mut r.works)).for_each(|w| w.retain(|l| *l != lead));
    }

    /// Run a lead's wire to a hole, or take it off the panel.
    pub fn wire(&mut self, lead: Lead, hole: Option<usize>) -> Result<(), &'static str> {
        if let Some(why) = hole.and_then(|h| self.clash(lead, h)) {
            return Err(why);
        }
        if hole.is_some() && self.hole_of(lead) == hole {
            return Ok(());
        }
        self.loose(lead);
        if let Some(h) = hole {
            if !lead.switched() {
                self.holes[h].clear();
            }
            self.holes[h].push(lead);
        }
        Ok(())
    }
}

/// What it will not go on one switch or relay with.
fn against(lead: Lead, there: &[Lead]) -> Option<&'static str> {
    let other = match lead {
        Lead::Boost => Lead::Crawl,
        Lead::Crawl => Lead::Boost,
        _ => return None,
    };
    there.contains(&other).then_some("ONE SWITCH CANNOT ASK FOR BOOST AND CRAWL")
}
