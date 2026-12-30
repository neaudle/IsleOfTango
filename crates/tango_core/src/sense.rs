// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the rover knows about itself, and what it does with it. Each sensor
//! ([`Sense`]) puts a level on its output, and each reader ([`Input`]) takes
//! that level for a quantity of its own: 0 is none of it, 1 the most its
//! scale goes to. Nothing on the wire says which quantity it was, so the
//! heat window put on the battery's voltage shows volts as degrees, and a
//! thermostat on it cools a drive that is cold.
//!
//! The leads belong to the `Loom` with the power wires. Left on `Lead::Auto`
//! one finds its own sensor among those that are fitted. To add a sensor,
//! give it a scale here and a value in `Rover::sensed`.

use crate::kit::End;
use crate::rover::{Rover, RoverSpec};

/// The kind of thing measured, and how much of it a full level is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Measure {
    Kmh,
    Percent,
    Volts,
    Celsius,
    Watts,
    Kpa,
    Degrees,
}

impl Measure {
    pub fn full(self) -> f32 {
        match self {
            Measure::Kmh | Measure::Percent => 100.0,
            Measure::Volts => 30.0,
            Measure::Celsius => 120.0,
            Measure::Watts => 1000.0,
            Measure::Kpa => 200.0,
            Measure::Degrees => 90.0,
        }
    }

    pub fn show(self, value: f32) -> String {
        match self {
            Measure::Kmh => format!("{value:.0} km/h"),
            Measure::Percent => format!("{value:.0}%"),
            Measure::Volts => format!("{value:.1}V"),
            Measure::Celsius => format!("{value:.0}\u{b0}C"),
            Measure::Watts => format!("{value:.0}W"),
            Measure::Kpa => format!("{value:.0}kPa"),
            Measure::Degrees => format!("{:+}°", value.round() as i32),
        }
    }
}

/// A sensor's output.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sense {
    /// How fast a pair of wheels turns, which is how fast the rover goes
    /// only while they neither spin nor slide.
    FrontWheels,
    RearWheels,
    Charge,
    Volts,
    Heat,
    Load,
    Tyres,
    /// The second pack's own voltage, while it is wired apart.
    Pack,
    Fuel,
    Pitch,
}

impl Sense {
    pub const ALL: [Sense; 10] = [Sense::FrontWheels, Sense::RearWheels, Sense::Charge, Sense::Volts, Sense::Heat, Sense::Load, Sense::Tyres, Sense::Pack, Sense::Fuel, Sense::Pitch];

    /// What it goes by in a save and in typed commands. Never changes.
    pub fn key(self) -> &'static str {
        match self {
            Sense::FrontWheels => "front",
            Sense::RearWheels => "rear",
            Sense::Charge => "charge",
            Sense::Volts => "volts",
            Sense::Heat => "heat",
            Sense::Load => "load",
            Sense::Tyres => "tyres",
            Sense::Pack => "pack",
            Sense::Fuel => "fuel",
            Sense::Pitch => "pitch",
        }
    }

    pub fn of(key: &str) -> Option<Sense> {
        Sense::ALL.into_iter().find(|s| s.key() == key)
    }

    pub fn name(self) -> &'static str {
        match self {
            Sense::FrontWheels => "front wheels",
            Sense::RearWheels => "rear wheels",
            Sense::Charge => "battery charge",
            Sense::Volts => "battery volts",
            Sense::Heat => "drive heat",
            Sense::Load => "power drawn",
            Sense::Tyres => "tyre gauge",
            Sense::Pack => "second pack",
            Sense::Fuel => "fuel tank",
            Sense::Pitch => "nose angle",
        }
    }

    pub fn does(self) -> &'static str {
        match self {
            Sense::FrontWheels | Sense::RearWheels => "Counts how fast this pair of wheels turns. A spinning wheel counts too, and one held by the brake counts nothing.",
            Sense::Charge => "How much is left in the battery.",
            Sense::Volts => "What the battery stands at now. It dips when the motors pull.",
            Sense::Heat => "How hot the drive is.",
            Sense::Load => "All that is being drawn from the batteries.",
            Sense::Tyres => "The air gauge's own output.",
            Sense::Pack => "What the second pack stands at while it is wired apart.",
            Sense::Fuel => "The float in the generator's tank.",
            Sense::Pitch => "Survey OSD inclinometer. Positive uphill. Measures the chassis, including suspension movement.",
        }
    }

    pub fn measure(self) -> Measure {
        match self {
            Sense::FrontWheels | Sense::RearWheels => Measure::Kmh,
            Sense::Charge | Sense::Fuel => Measure::Percent,
            Sense::Volts | Sense::Pack => Measure::Volts,
            Sense::Heat => Measure::Celsius,
            Sense::Load => Measure::Watts,
            Sense::Tyres => Measure::Kpa,
            Sense::Pitch => Measure::Degrees,
        }
    }

    /// Whether what it sits in is on the rover.
    pub fn fitted(self, spec: &RoverSpec) -> bool {
        match self {
            Sense::FrontWheels => spec.axles[0],
            Sense::RearWheels => spec.axles[1],
            Sense::Charge | Sense::Volts => spec.battery_wh > 0.0,
            Sense::Heat => spec.motor_on,
            Sense::Load => true,
            Sense::Tyres => spec.gauge,
            Sense::Pack => spec.pack_apart(),
            Sense::Fuel => spec.generator,
            Sense::Pitch => spec.survey_osd,
        }
    }
}

/// Something that reads a sensor.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Input {
    /// The windows of the driving display.
    #[default]
    Speed,
    Charge,
    Volts,
    Heat,
    /// The starter window that letters whatever it is given in its own units.
    Spare,
    /// What the cruise control takes for the rover's speed.
    Cruise,
    /// What the blower's thermostat takes for the drive's heat.
    Thermostat,
    SurveyA,
    SurveyB,
}

impl Input {
    pub const ALL: [Input; 9] = [Input::Speed, Input::Charge, Input::Volts, Input::Heat, Input::Spare, Input::Cruise, Input::Thermostat, Input::SurveyA, Input::SurveyB];

    /// What it goes by in a save and in typed commands. Never changes, and
    /// is never the name of a `Wire`.
    pub fn key(self) -> &'static str {
        match self {
            Input::Speed => "show-speed",
            Input::Charge => "show-charge",
            Input::Volts => "show-volts",
            Input::Heat => "show-heat",
            Input::Spare => "show-spare",
            Input::Cruise => "cruise",
            Input::Thermostat => "thermostat",
            Input::SurveyA => "survey-a",
            Input::SurveyB => "survey-b",
        }
    }

    pub fn of(key: &str) -> Option<Input> {
        Input::ALL.into_iter().find(|i| i.key() == key)
    }

    pub fn name(self) -> &'static str {
        match self {
            Input::Speed => "speed window",
            Input::Charge => "charge window",
            Input::Volts => "volts window",
            Input::Heat => "heat window",
            Input::Spare => "spare window",
            Input::Cruise => "cruise control",
            Input::Thermostat => "thermostat",
            Input::SurveyA => "survey A",
            Input::SurveyB => "survey B",
        }
    }

    pub fn does(self) -> &'static str {
        match self {
            Input::Speed => "The large figures on the driving display.",
            Input::Charge => "How far there is to go. Amber under a fifth.",
            Input::Volts => "How hard the battery is being worked. Amber when it sags.",
            Input::Heat => "Amber shortly before the drive has to ease off.",
            Input::Spare => "Shows any one sensor, in that sensor's own units.",
            Input::Cruise => "Works the pedal until the speed it reads is the speed you set.",
            Input::Thermostat => "Left on auto, the blower cuts in above 45\u{b0}C and out below 32\u{b0}C.",
            Input::SurveyA | Input::SurveyB => "Survey OSD only. Reads any sensor in its own units.",
        }
    }

    /// What it takes the level for. The spare window goes by what it is on.
    pub fn measure(self) -> Option<Measure> {
        match self {
            Input::Speed | Input::Cruise => Some(Measure::Kmh),
            Input::Charge => Some(Measure::Percent),
            Input::Volts => Some(Measure::Volts),
            Input::Heat | Input::Thermostat => Some(Measure::Celsius),
            Input::Spare | Input::SurveyA | Input::SurveyB => None,
        }
    }

    pub fn fitted(self, spec: &RoverSpec) -> bool {
        match self {
            Input::Thermostat => spec.blower,
            Input::SurveyA | Input::SurveyB => spec.survey_osd,
            _ => true,
        }
    }

    /// The sensor the depot would put it on, of those there are.
    fn usual(self, spec: &RoverSpec) -> Option<Sense> {
        let sense = match self {
            // A pair that is only pushed along does not spin.
            Input::Speed | Input::Cruise if !spec.belts && !spec.all_driven() && spec.layout.drive == End::Tail => Sense::FrontWheels,
            Input::Speed | Input::Cruise => Sense::RearWheels,
            Input::Charge => Sense::Charge,
            Input::Volts => Sense::Volts,
            Input::Heat | Input::Thermostat => Sense::Heat,
            Input::SurveyA => Sense::Load,
            Input::SurveyB => match spec.source(Input::Speed) {
                Some(Sense::RearWheels) => Sense::FrontWheels,
                _ => Sense::RearWheels,
            },
            Input::Spare => return [Sense::Tyres, Sense::Pack, Sense::Fuel].into_iter().find(|s| s.fitted(spec)),
        };
        Some(sense)
    }
}

/// Where the lead of an input goes.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Lead {
    /// Wherever the depot would put it on the rover as it is now.
    #[default]
    Auto,
    /// Here, whatever is taken off or put on.
    On(Sense),
    Off,
}

impl Lead {
    pub fn key(self) -> Option<&'static str> {
        match self {
            Lead::Auto => Some("auto"),
            Lead::On(sense) => Some(sense.key()),
            Lead::Off => None,
        }
    }
}

impl RoverSpec {
    /// The sensor this input is wired to, whether or not that is there.
    pub fn source(&self, input: Input) -> Option<Sense> {
        if !input.fitted(self) {
            return None;
        }
        match self.loom.lead(input) {
            Lead::Auto => input.usual(self),
            Lead::On(sense) => Some(sense),
            Lead::Off => None,
        }
    }
}

impl Rover {
    /// What a sensor measures now, in its own units.
    pub fn sensed(&self, sense: Sense) -> Option<f32> {
        let pair = |k: usize| (self.wheels[k].spin + self.wheels[k + 1].spin) * 0.5 * self.spec.wheel_radius * 3.6;
        sense.fitted(&self.spec).then(|| match sense {
            Sense::FrontWheels => pair(0),
            Sense::RearWheels => pair(2),
            Sense::Charge => self.charge() * 100.0,
            Sense::Volts => self.volts,
            Sense::Heat => self.drive.temperature(),
            Sense::Load => self.power_w,
            Sense::Tyres => self.tyres.pressure(),
            Sense::Pack => self.apart_volts,
            Sense::Fuel => self.engine.fuel() * 100.0,
            Sense::Pitch => self.forward().y.clamp(-1.0, 1.0).asin().to_degrees(),
        })
    }

    /// What an input makes of the level on its lead, in the units it takes
    /// it for. `None` for one with nothing at the other end.
    pub fn reads(&self, input: Input) -> Option<f32> {
        let sense = self.spec.source(input)?;
        let value = self.sensed(sense)?;
        let (from, to) = (sense.measure(), input.measure().unwrap_or(sense.measure()));
        Some(if from == to { value } else { value / from.full() * to.full() })
    }

    /// The same, lettered.
    pub fn reading(&self, input: Input) -> Option<String> {
        let measure = input.measure().or_else(|| Some(self.spec.source(input)?.measure()))?;
        self.reads(input).map(|value| measure.show(value))
    }
}
