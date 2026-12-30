// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What bolts onto the player's rover and comes off again: the lid rack,
//! the lamp bar and a pennant for the aerial.
//!
//! Each fitting is a real loose thing (`cargo/kinds/`). Off the rover it
//! lies wherever it was left and can be carried like anything else.
//! Bolted on, it becomes part of the machine:
//! from then on the rover has what that fitting does, and not before. A
//! rover with no rack has a bare lid a load slides off; with no lamp
//! bar the road ahead stays dark.
//!
//! Some fittings are not the depot's. The drive blower is found out on the
//! island (`island/stock/blower.rs`), and costs what it weighs, what it
//! draws and the rack floor it sits on. The line winch is kept at the same
//! hut (`winch.rs`). It goes on the front or the back bumper, clear of the
//! load but first into every bank and wall, or on the lid like the rest.
//!
//! The second pack came out of the jetty's charger. It holds more, and lets
//! the rover work harder before its electrics sag (`power.rs`), for a good
//! deal of weight wherever it stands. Its charge goes on and off with it.
//!
//! The generator burns petrol to feed either battery (`engine.rs`). The
//! washer is a tank, a pump and a wand on a hose, and Chompy holds the wand
//! (`game/washer.rs`).
//!
//! The tool bin is an open box for small things, which Chompy puts in and
//! takes out again (`game/bin.rs`).
//!
//! The crane, winch, blower, pack, generator, washer and bin stand anywhere on
//! the lid. It is drilled every two centimetres, and a `Mount` is the hole one is bolted
//! over and which way it faces. Everything else follows from that: what it
//! does to the balance, what the arm can reach, which side the line runs
//! out, how much of the fan reaches the drive and how much floor is left
//! for a load (`RoverSpec::rack`). `Fitting::clash` says what is in the way.
//!
//! At a charging post the spanners do all of it by hand (`game/bench.rs`).
//! Anywhere else a loose fitting is only cargo.
//!
//! The trailing axle (`axle`) is the biggest of them: a third pair of
//! driven wheels behind the tail with a deck over it, so the lid is longer
//! and there is more to turn.
//!
//! The haul motor and the second drive are sold at the depot
//! (`game/stores.rs`). The motor pulls harder and takes the current that
//! goes with it, so the drive heats faster when it is made to. The second drive
//! shares the same pull between four wheels and not two: no stronger, but
//! much harder to spin. The diff locks turn up across the water. They hold
//! each driven pair together, good on bad ground and bad in a bend.
//!
//! Under all of that is the frame, and what makes a rover of it (`BASICS`):
//! two axles, a drive and a battery. Without both axles it stands on blocks
//! (`RoverSpec::rolls`). The drive turns whichever pair it is bolted to: the
//! front, which has the crane's weight on it, or the back, which takes the load.
//!
//! The kit is a list of the tags of the things that are on, so a later
//! fitting is one more kind of thing and one more line here.

use crate::cargo::{ItemKind, RAIL_H, RAIL_T};
use crate::frame::{Cut, Frame};
use crate::gearing::{Controller, Gearbox};
use crate::rover::RoverSpec;
use glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use serde::{Deserialize, Serialize};

/// One end of the rover.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum End {
    #[default]
    Nose,
    Tail,
}

impl End {
    /// Which way along the rover it lies: the nose is at negative z.
    pub fn sign(self) -> f32 {
        match self {
            End::Nose => -1.0,
            End::Tail => 1.0,
        }
    }

    pub fn other(self) -> End {
        match self {
            End::Nose => End::Tail,
            End::Tail => End::Nose,
        }
    }
}

/// Which side of the rover a fitting faces.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Turn {
    #[default]
    Nose,
    Right,
    Tail,
    Left,
}

impl Turn {
    pub const ALL: [Turn; 4] = [Turn::Nose, Turn::Right, Turn::Tail, Turn::Left];

    /// Clockwise from the nose, radians.
    pub fn angle(self) -> f32 {
        self as usize as f32 * std::f32::consts::FRAC_PI_2
    }

    pub fn rot(self) -> Quat {
        Quat::from_rotation_y(-self.angle())
    }

    /// Out from that side, in the rover's own frame. Exact, for comparing.
    pub fn out(self) -> Vec3 {
        [Vec3::NEG_Z, Vec3::X, Vec3::Z, Vec3::NEG_X][self as usize]
    }

    /// So many quarter turns clockwise.
    pub fn by(self, quarters: i32) -> Turn {
        Turn::ALL[(self as i32 + quarters).rem_euclid(4) as usize]
    }

    /// Half the size of a box once it is turned to face this side.
    pub fn span(self, half: Vec3) -> Vec3 {
        if matches!(self, Turn::Right | Turn::Left) { Vec3::new(half.z, half.y, half.x) } else { half }
    }

    pub fn name(self) -> &'static str {
        match self {
            Turn::Nose => "ahead",
            Turn::Right => "right",
            Turn::Tail => "astern",
            Turn::Left => "left",
        }
    }
}

/// How far apart the bolt holes in the lid are, m.
pub const HOLE: f32 = 0.02;

/// Where on the lid a fitting is bolted: which hole its middle is over,
/// counted right and back from the middle of the body, and which way it faces.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct Mount {
    pub x: i8,
    pub z: i8,
    #[serde(default)]
    pub turn: Turn,
    /// Not on the lid at all, but on the bumper it faces out from. Only the
    /// winch goes there (`Mount::bumper`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub low: bool,
}

/// How far out from the end of the body the middle of a winch on the bumper
/// is, and how far its foot is below the middle of the body, m.
const BUMPER: Vec2 = Vec2::new(0.12, 0.115);

impl Mount {
    pub const fn new(x: i8, z: i8, turn: Turn) -> Mount {
        Mount { x, z, turn, low: false }
    }

    /// On the middle of the bumper at that end, facing out.
    pub fn bumper(end: End) -> Mount {
        Mount { low: true, ..Mount::new(0, 0, if end == End::Nose { Turn::Nose } else { Turn::Tail }) }
    }

    /// Which bumper it is on, if it is on one.
    pub fn on_bumper(self) -> Option<End> {
        self.low.then_some(if self.turn == Turn::Tail { End::Tail } else { End::Nose })
    }

    /// Which way it faces, or which bumper it is on.
    pub fn name(self) -> &'static str {
        match self.on_bumper() {
            Some(End::Nose) => "front bumper",
            Some(End::Tail) => "rear bumper",
            None => self.turn.name(),
        }
    }

    /// Over the hole nearest to a point measured from the middle of the body.
    pub fn near(p: Vec3, turn: Turn) -> Mount {
        let hole = |v: f32| (v / HOLE).round().clamp(-100.0, 100.0) as i8;
        Mount::new(hole(p.x), hole(p.z), turn)
    }

    /// The hole, on top of the lid, in the rover's own frame, or the foot of
    /// what is on the bumper.
    pub fn at(self, spec: &RoverSpec) -> Vec3 {
        if let Some(end) = self.on_bumper() {
            return spec.body_offset + Vec3::new(0.0, -BUMPER.y, spec.end(end) + end.sign() * BUMPER.x);
        }
        spec.body_offset + Vec3::new(self.x as f32 * HOLE, spec.body_half.y, self.z as f32 * HOLE)
    }
}

/// Where the fittings that can go anywhere on the lid stand. The winch and
/// the blower keep their place here while they are off; the crane is off
/// when it has none.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Layout {
    pub crane: Option<Mount>,
    pub winch: Mount,
    pub blower: Mount,
    pub pack: Mount,
    pub generator: Mount,
    pub washer: Mount,
    pub bin: Mount,
    pub rear_steer: bool,
    /// Which axle the drive turns.
    pub drive: End,
}

/// Where the crane stood when the cooler left the depot.
pub const CRANE_HOME: Mount = Mount::new(0, -13, Turn::Nose);

impl Default for Layout {
    /// The crane as the cooler left the depot, the winch on the front bumper, and the
    /// blower over the drive.
    fn default() -> Self {
        Layout { crane: Some(CRANE_HOME), winch: Mount::bumper(End::Nose), blower: Mount::new(0, 12, Turn::Nose), pack: Mount::new(6, 1, Turn::Nose), generator: Mount::new(-4, 0, Turn::Nose), washer: Mount::new(-7, 8, Turn::Nose), bin: Mount::new(0, 11, Turn::Nose), rear_steer: false, drive: End::Nose }
    }
}

impl Layout {
    /// The same after the frame has been cut to another length: everything
    /// on the lid keeps its distance from the end it is nearer.
    pub fn carried(mut self, from: Frame, to: Frame) -> Layout {
        let holes = ((to.long - from.long) as f32 * Cut::Length.notch() * 0.5 / HOLE).round() as i8;
        for m in self.crane.iter_mut().chain([&mut self.winch, &mut self.blower, &mut self.pack, &mut self.generator, &mut self.washer, &mut self.bin]).filter(|m| !m.low) {
            m.z = m.z.signum() * (m.z.abs() + holes).max(0);
        }
        self
    }

    /// The same with one fitting stood somewhere else.
    pub fn with(mut self, fitting: Fitting, spot: Spot) -> Layout {
        match (fitting, spot) {
            (Fitting::Axle, _) => self.rear_steer = spot == Spot::Steer,
            (Fitting::Drive, Spot::Front) => self.drive = End::Nose,
            (Fitting::Drive, Spot::Back) => self.drive = End::Tail,
            (Fitting::Crane, Spot::At(m)) => self.crane = Some(m),
            (Fitting::Crane, _) => self.crane = None,
            (Fitting::Winch, Spot::At(m)) => self.winch = m,
            (Fitting::Blower, Spot::At(m)) => self.blower = m,
            (Fitting::Pack, Spot::At(m)) => self.pack = m,
            (Fitting::Generator, Spot::At(m)) => self.generator = m,
            (Fitting::Washer, Spot::At(m)) => self.washer = m,
            (Fitting::Bin, Spot::At(m)) => self.bin = m,
            _ => {}
        }
        self
    }

    /// Where a fitting stands, or would go back to. `None` for one that
    /// has only the one place.
    pub fn mount(&self, fitting: Fitting) -> Option<Mount> {
        match fitting {
            Fitting::Crane => Some(self.crane.unwrap_or(CRANE_HOME)),
            Fitting::Winch => Some(self.winch),
            Fitting::Blower => Some(self.blower),
            Fitting::Pack => Some(self.pack),
            Fitting::Generator => Some(self.generator),
            Fitting::Washer => Some(self.washer),
            Fitting::Bin => Some(self.bin),
            _ => None,
        }
    }
}

/// Where the spanners can put a fitting.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Spot {
    /// Lying beside the rover.
    Ground,
    /// In the one place it goes.
    On,
    /// Trailing axle with the steering rack unlocked.
    Steer,
    /// The drive, turning the front axle or the back one.
    Front,
    Back,
    /// Bolted to the lid here.
    At(Mount),
}

impl Spot {
    pub fn name(self) -> String {
        match self {
            Spot::Ground => "GROUND".into(),
            Spot::On => "ON".into(),
            Spot::Steer => "STEER".into(),
            Spot::Front => "FRONT".into(),
            Spot::Back => "BACK".into(),
            Spot::At(m) if m.low => m.name().to_uppercase(),
            Spot::At(m) => format!("HOLE {} {} FACING {}", m.x, m.z, m.turn.name().to_uppercase()),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fitting {
    Rack,
    Lamps,
    Pennant,
    Blower,
    Winch,
    Crane,
    Axle,
    Pack,
    Motors,
    Rear,
    Locks,
    Gauge,
    SurveyOsd,
    Pump,
    Front,
    Back,
    Drive,
    Battery,
    /// Between the motor and its shafts, and what feeds the motor (`gearing.rs`).
    Gearbox,
    Controller,
    /// A belt round the wheels on each side (`belts.rs`).
    Tracks,
    /// Makes current out of petrol, and a din (`engine.rs`).
    Generator,
    /// Water, a pump and a wand on a hose (`game/washer.rs`).
    Washer,
    /// An open box for small things, with a hammer in it (`game/bin.rs`).
    Bin,
}

/// What a bare frame needs before it is a rover, in the order it goes on,
/// and the tags of those.
pub const BASICS: [Fitting; 4] = [Fitting::Front, Fitting::Back, Fitting::Drive, Fitting::Battery];
pub const RUNNING: [&str; 4] = ["kit-front", "kit-back", "kit-drive", "kit-battery"];

/// What a new driver finds off the cooler. A found fitting is not one of these.
pub const FITTINGS: [Fitting; 3] = [Fitting::Rack, Fitting::Lamps, Fitting::Pennant];

/// The fittings that can stand anywhere on the lid. The winch goes on either
/// bumper as well.
pub const MOVABLE: [Fitting; 7] = [Fitting::Crane, Fitting::Winch, Fitting::Blower, Fitting::Pack, Fitting::Generator, Fitting::Washer, Fitting::Bin];

/// How the cooler left the depot before anybody could take it apart.
pub const STOCK: [&str; 7] = ["kit-front", "kit-back", "kit-drive", "kit-battery", "kit-rack", "kit-lamps", "pennant-orange"];

/// A crane or a winch with less lid than this between it and the end has the
/// whole end: the rack's rail goes across behind it, `BEHIND` off, m.
const CROWDED: f32 = 0.06;
const BEHIND: f32 = 0.015;
/// How far over the side a fitting can hang where there is no rail, m.
const OVERHANG: f32 = 0.025;
/// Half the width of the run a winch's cord needs to the edge of the lid, m.
const CORD: f32 = 0.03;
/// The foot of the aerial, in from the left side and the tail, and half its width, m.
const AERIAL: (Vec2, f32) = (Vec2::new(0.03, 0.04), 0.008);


impl Fitting {
    pub fn of(kind: ItemKind) -> Option<Fitting> {
        match kind {
            ItemKind::LidRack => Some(Fitting::Rack),
            ItemKind::LampBar => Some(Fitting::Lamps),
            ItemKind::Pennant => Some(Fitting::Pennant),
            ItemKind::Blower => Some(Fitting::Blower),
            ItemKind::Winch => Some(Fitting::Winch),
            ItemKind::Crane => Some(Fitting::Crane),
            ItemKind::Axle => Some(Fitting::Axle),
            ItemKind::SparePack => Some(Fitting::Pack),
            ItemKind::HaulMotors => Some(Fitting::Motors),
            ItemKind::RearDrive => Some(Fitting::Rear),
            ItemKind::TyrePump => Some(Fitting::Pump),
            ItemKind::AirGauge => Some(Fitting::Gauge),
            ItemKind::SurveyOsd => Some(Fitting::SurveyOsd),
            ItemKind::DiffLocks => Some(Fitting::Locks),
            ItemKind::FrontAxle => Some(Fitting::Front),
            ItemKind::BackAxle => Some(Fitting::Back),
            ItemKind::MainDrive => Some(Fitting::Drive),
            ItemKind::MainPack => Some(Fitting::Battery),
            ItemKind::ManualBox | ItemKind::AutoBox => Some(Fitting::Gearbox),
            ItemKind::FieldControl | ItemKind::RaceControl => Some(Fitting::Controller),
            ItemKind::Tracks => Some(Fitting::Tracks),
            ItemKind::Generator => Some(Fitting::Generator),
            ItemKind::Washer => Some(Fitting::Washer),
            ItemKind::ToolBin => Some(Fitting::Bin),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Fitting::Rack => "lid rack",
            Fitting::Lamps => "lamp bar",
            Fitting::Pennant => "pennant",
            Fitting::Blower => "drive blower",
            Fitting::Winch => "line winch",
            Fitting::Crane => "crane",
            Fitting::Axle => "trailing axle",
            Fitting::Pack => "second pack",
            Fitting::Motors => "haul motor",
            Fitting::Rear => "second drive",
            Fitting::Pump => "tyre pump",
            Fitting::Gauge => "air gauge",
            Fitting::SurveyOsd => "survey OSD",
            Fitting::Locks => "diff locks",
            Fitting::Front => "front axle",
            Fitting::Back => "back axle",
            Fitting::Drive => "drive",
            Fitting::Battery => "battery",
            Fitting::Gearbox => "gearbox",
            Fitting::Controller => "motor controller",
            Fitting::Tracks => "tracks",
            Fitting::Generator => "generator",
            Fitting::Washer => "pressure washer",
            Fitting::Bin => "tool bin",
        }
    }

    /// What the rover can do with this one on, where things that differ go in
    /// the same place.
    pub fn does_with(kind: ItemKind) -> Option<&'static str> {
        Some(match kind {
            ItemKind::ManualBox => "Three gears you change yourself. LOW climbs hard and cool, HIGH is for the road. Light, and it wastes little. It looks after itself while you work the crane.",
            ItemKind::AutoBox => "Three gears that change by themselves. Heavier than the manual box, slower to change, and it wastes a tenth of the work.",
            ItemKind::FieldControl => "Runs the motor far cooler: it will haul all day, even with a haul motor. Slow to answer the pedal, and less boost.",
            ItemKind::RaceControl => "Answers at once, spins the motor faster and boosts harder. It is hot in no time: a long climb or a haul motor cooks it.",
            _ => return Fitting::of(kind).map(Fitting::does),
        })
    }

    /// What the rover can do with it on.
    pub fn does(self) -> &'static str {
        match self {
            Fitting::Rack => "Rails round the lid that keep a load from sliding off.",
            Fitting::Lamps => "Driving lamps that come on at dusk and in fog.",
            Fitting::Pennant => "Flies from the aerial, so your cooler can be told from the depot's.",
            Fitting::Blower => "A fan that cuts in when the drive runs hot and sheds the heat about twice as fast.",
            Fitting::Winch => "Throws a grapnel on a cord and winds it in: a way up a bank the wheels cannot climb, or out of a bog. On a bumper it leaves the lid clear, but it is the first thing into a steep bank.",
            Fitting::Crane => "An arm and a claw: lifts, loads and hauls the rover along.",
            Fitting::Axle => "Two more driven wheels and a longer lid. FIXED tracks straight. STEER turns tighter but swings the tail out.",
            Fitting::Pack => "Adds 150 Wh. Wire it alongside the starter battery to hold voltage up under boost or when winching.",
            Fitting::Motors => "Half as much pull again, for as long as the tyres can hold it. Worked that hard, it heats the drive over twice as fast and draws far more.",
            Fitting::Rear => "Turns the pair of wheels the drive leaves idle. No more pull, but twice the tyre to put it down with.",
            Fitting::Front => "Two sprung wheels that steer.",
            Fitting::Back => "Two sprung wheels that follow. The handbrake holds these.",
            Fitting::Drive => "The motor, and the wheels it turns. FRONT pulls the nose round a bend. BACK pushes: more grip uphill or with a load on, and a tail that can step out.",
            Fitting::Battery => "The 120 Wh starter battery runs the motor, the lamps and everything else.",
            Fitting::Gearbox => "Three gears in place of the fixed one: low to climb, high for the road.",
            Fitting::Controller => "Auto routes the computer through this ESC. Choose Direct in wiring to bypass it.",
            Fitting::Tracks => "A rubber belt round the wheels on each side. All of it pulls, and it rides over bog, snow and loose ground that swallows a tyre. It steers by dragging itself round, on the spot if need be. Slow on a road, and hungry.",
            Fitting::Generator => "Charges even on the move. A tank of petrol gives up to 450 Wh. It is heavy, high up, and on FULL half a village can hear it.",
            Fitting::Washer => "A tank, a pump and a wand on a hose. Chompy holds the wand and you point it. It takes years of dirt off a wall, or off the rover. Stand in water or at a post to fill it.",
            Fitting::Bin => "An open box for small things, with a hammer in it. Chompy puts away what it is holding and takes out what you ask for. What is in there cannot slide off.",
            Fitting::Pump => "Change pressure on the move. Vent for mud, pump up for roads (65 W). Works without a gauge.",
            Fitting::Gauge => "Reads live tyre pressure, even without a pump. It shows in the display's spare window. Set pressure here in the workshop.",
            Fitting::SurveyOsd => "Adds two windows to the standard five. Compare wheel speed and power draw as you climb. In Signals, try the built-in nose angle sensor on either.",
            Fitting::Locks => "Holds each driven pair of wheels together, so one that spins cannot rob the other. It fights the steering. Goes in with crawl, or when you say so on the rover's menu.",
        }
    }

    /// What the rover is like without it.
    pub fn without(self) -> &'static str {
        match self {
            Fitting::Rack => "The lid is bare: nothing holds a load on it.",
            Fitting::Lamps => "No lamp bar: it throws no light ahead.",
            Fitting::Pennant => "Nothing flies from the aerial.",
            Fitting::Blower => "Nothing but the wind cools the drive.",
            Fitting::Winch => "Nothing to haul on but its own wheels and the claw.",
            Fitting::Crane => "No crane: a longer lid and less to carry, but it cannot lift a thing.",
            Fitting::Axle => "Four wheels, and the lid stops at the tail.",
            Fitting::Pack => "One battery, which sags when it is low and worked hard.",
            Fitting::Motors => "The motor it left the depot with.",
            Fitting::Rear => "Only one pair of wheels pulls, whichever the drive is bolted to.",
            Fitting::Front => "Nothing under the nose but blocks.",
            Fitting::Back => "Nothing under the tail but blocks.",
            Fitting::Drive => "Nothing turns the wheels.",
            Fitting::Battery => "The battery's niche is empty.",
            Fitting::Gearbox => "One fixed gear, for everything.",
            Fitting::Controller => "Auto falls back to the motor's own controller. ESC wiring leaves the motor disconnected.",
            Fitting::Tracks => "Bare wheels: quick on a road, and they steer.",
            Fitting::Generator => "Quiet, and only as far as a charge will take it.",
            Fitting::Washer => "Nothing to wash with but the rain.",
            Fitting::Bin => "Small things ride loose on the lid.",
            Fitting::Pump => "Set pressure at a workshop.",
            Fitting::Gauge => "No tyre reading in the picture.",
            Fitting::SurveyOsd => "Standard display. Both survey windows go dark but their wiring is kept.",
            Fitting::Locks => "Open differentials: they turn freely in a bend, and send the pull to whichever wheel slips.",
        }
    }

    /// Whether it can stand anywhere on the lid (`Mount`).
    pub fn movable(self) -> bool {
        MOVABLE.contains(&self)
    }

    /// The middle of one that stays a thing in sight once it is on, in the
    /// rover's own frame. `None` for what is drawn as part of the rover.
    pub fn mount(self, spec: &RoverSpec) -> Option<Vec3> {
        matches!(self, Fitting::Blower | Fitting::Winch | Fitting::Pack | Fitting::Generator | Fitting::Washer | Fitting::Bin | Fitting::Gearbox | Fitting::Controller).then(|| self.room(spec).0)
    }

    /// How one of those lies on it, before it is turned to face a side. A
    /// controller stands on edge against the left flank, its back to it.
    pub fn lies(self) -> Quat {
        if self == Fitting::Controller { Quat::from_rotation_z(std::f32::consts::FRAC_PI_2) } else { Quat::IDENTITY }
    }

    /// The places the spanners can put one that is not `movable`.
    pub fn spots(self) -> &'static [Spot] {
        match self {
            Fitting::Axle => &[Spot::Ground, Spot::On, Spot::Steer],
            Fitting::Drive => &[Spot::Ground, Spot::Front, Spot::Back],
            _ => &[Spot::Ground, Spot::On],
        }
    }

    /// Half the size of one that stands on the lid, before it is turned.
    fn body(self) -> Vec3 {
        match self {
            Fitting::Winch => ItemKind::Winch.build().0,
            Fitting::Blower => ItemKind::Blower.build().0,
            Fitting::Pack => ItemKind::SparePack.build().0,
            Fitting::Generator => ItemKind::Generator.build().0,
            Fitting::Washer => ItemKind::Washer.build().0,
            Fitting::Bin => ItemKind::ToolBin.build().0,
            _ => Vec3::new(0.055, 0.08, 0.055),
        }
    }

    /// The box it fills once it is on, in the rover's own frame: middle and
    /// half size.
    pub fn room(self, spec: &RoverSpec) -> (Vec3, Vec3) {
        let (h, o) = (spec.body_half, spec.body_offset);
        let standing = |m: Option<Mount>| {
            let m = m.unwrap_or_default();
            let half = m.turn.span(self.body());
            (m.at(spec) + Vec3::Y * half.y, half)
        };
        match self {
            Fitting::Crane | Fitting::Winch | Fitting::Blower | Fitting::Pack | Fitting::Generator | Fitting::Washer | Fitting::Bin => standing(spec.layout.mount(self)),
            Fitting::Rack => {
                let (front, back) = spec.rack();
                (Vec3::new(o.x, o.y + h.y + RAIL_H * 0.5, (front + back) * 0.5), Vec3::new(h.x, RAIL_H * 0.5, (back - front) * 0.5))
            }
            Fitting::Lamps => (o + Vec3::new(0.0, 0.02 - h.y, -h.z - 0.055), Vec3::new(h.x * 0.7 + 0.045, 0.026, 0.02)),
            Fitting::Pennant => (o + Vec3::new(0.03 - h.x, h.y + 0.46, h.z + 0.015), Vec3::new(0.012, 0.03, 0.055)),
            Fitting::Axle => (o + Vec3::new(0.0, -0.02, spec.trailing()), Vec3::new(h.x + 0.10, 0.13, 0.13)),
            // Low across the tail, on the end of the drive's case.
            Fitting::Motors => (o + Vec3::new(0.05, -0.022, h.z + 0.03), Vec3::new(0.06, 0.05, 0.04)),
            Fitting::Tracks => {
                let (a, b, r) = (spec.wheels[1].attach, spec.wheels[3].attach, spec.wheel_radius);
                (Vec3::new(o.x, a.y - spec.strut + spec.travel * 0.4, (a.z + b.z) * 0.5), Vec3::new(a.x + spec.tyre_half(), r, (b.z - a.z) * 0.5 + r))
            }
            // Between whichever wheels it turns.
            Fitting::Drive => (o + Vec3::new(0.0, 0.05 - h.y, spec.pair(spec.layout.drive)), Vec3::new(0.11, 0.05, 0.075)),
            Fitting::Rear => (o + Vec3::new(0.0, 0.05 - h.y, spec.pair(spec.layout.drive.other())), Vec3::new(h.x, 0.035, 0.05)),
            Fitting::Pump => (o + Vec3::new(-0.066, -0.026, h.z - 0.05), ItemKind::TyrePump.build().0),
            Fitting::Gauge => (o + Vec3::new(0.05, 0.04, h.z - 0.024), ItemKind::AirGauge.build().0),
            Fitting::SurveyOsd => (o + Vec3::new(-0.055, 0.04, h.z - 0.025), ItemKind::SurveyOsd.build().0),
            // On the housing of the driven differential.
            Fitting::Locks => (o + Vec3::new(0.0, 0.05 - h.y, spec.pair(spec.layout.drive)), Vec3::new(0.07, 0.035, 0.05)),
            Fitting::Front | Fitting::Back => {
                let (w, r) = (spec.wheels[if self == Fitting::Front { 0 } else { 2 }].attach, spec.wheel_radius);
                (Vec3::new(o.x, w.y - spec.strut + spec.travel * 0.4, w.z), Vec3::new(w.x.abs() + spec.tyre_half(), r, r))
            }
            // On the shaft, just inboard of the wheels the drive turns.
            Fitting::Gearbox => {
                let end = spec.layout.drive;
                let half = if spec.gearbox == Gearbox::Manual { ItemKind::ManualBox } else { ItemKind::AutoBox }.build().0;
                (o + Vec3::new(0.0, half.y - h.y - 0.02, spec.pair(end) - end.sign() * 0.12), half)
            }
            // On the left flank, clear of the charge socket, out in the wind.
            Fitting::Controller => {
                let half = if spec.controller == Controller::Race { ItemKind::RaceControl } else { ItemKind::FieldControl }.build().0;
                (o + Vec3::new(-h.x - half.y - 0.004, 0.0, 0.066), Vec3::new(half.y, half.x, half.z))
            }
            // In its niche in the right flank.
            Fitting::Battery => (o + Vec3::new(h.x - 0.029, -0.045, 0.015), Vec3::new(0.022, 0.055, 0.075)),
        }
    }

    /// This rover as it would be with the fitting bolted on there.
    pub fn tried(self, at: Mount, spec: &RoverSpec) -> RoverSpec {
        let mut spec = spec.clone();
        spec.layout = spec.layout.with(self, Spot::At(at));
        spec.winch |= self == Fitting::Winch;
        spec.blower |= self == Fitting::Blower;
        spec.pack |= self == Fitting::Pack;
        spec.generator |= self == Fitting::Generator;
        spec.washer |= self == Fitting::Washer;
        spec.bin |= self == Fitting::Bin;
        spec
    }

    /// What stops it being bolted to the lid there, if anything does.
    pub fn clash(self, at: Mount, spec: &RoverSpec) -> Option<&'static str> {
        self.stopped(&self.tried(at, spec))
    }

    /// Every hole it could be bolted over, facing that way.
    pub fn holes(self, turn: Turn, spec: &RoverSpec) -> Vec<Mount> {
        let mut tried = self.tried(Mount::default(), spec);
        let across = (spec.body_half.x / HOLE) as i8;
        let (first, last) = ((spec.end(End::Nose) / HOLE) as i8, (spec.end(End::Tail) / HOLE) as i8);
        let mut open = Vec::new();
        for z in first..=last {
            for x in -across..=across {
                let m = Mount::new(x, z, turn);
                tried.layout = tried.layout.with(self, Spot::At(m));
                if self.stopped(&tried).is_none() {
                    open.push(m);
                }
            }
        }
        open
    }

    /// The nearest place to this one that will have it, facing the same way.
    pub fn nearest(self, want: Mount, spec: &RoverSpec) -> Option<Mount> {
        if self.clash(want, spec).is_none() {
            return Some(want);
        }
        let off = |m: &Mount| (m.x as i32 - want.x as i32).pow(2) + (m.z as i32 - want.z as i32).pow(2);
        self.holes(want.turn, spec).into_iter().min_by_key(off)
    }

    /// Right at one end of the lid and facing out, clear of whatever else
    /// the depot would have put there.
    pub fn at_end(self, end: End, spec: &RoverSpec) -> Mount {
        let s = end.sign();
        let turn = if end == End::Nose { Turn::Nose } else { Turn::Tail };
        let edge = spec.end(end) - s * 0.06;
        match self {
            // Beside the crane, and on the tail the far side from the aerial.
            Fitting::Winch => Mount::near(Vec3::new(s * 0.14, 0.0, edge), turn),
            // Just inside the rack's rail.
            Fitting::Blower => {
                let (front, back) = spec.rack();
                let rail = if end == End::Nose { front } else { back };
                let holes = (rail * s - RAIL_T - self.body().z) / HOLE + 0.05;
                Mount::new(0, (holes.floor() * s) as i8, Turn::Nose)
            }
            _ => Mount::near(Vec3::new(0.0, 0.0, edge), turn),
        }
    }

    /// What is in the way of this fitting on a lid laid out like that.
    fn stopped(self, spec: &RoverSpec) -> Option<&'static str> {
        const TOUCH: f32 = 0.0005;
        // Seen from above, from the middle of the body.
        let plan = |f: Fitting| {
            let (c, half) = f.room(spec);
            ((c - spec.body_offset).xz(), half.xz())
        };
        let over = |(a, ha): (Vec2, Vec2), (b, hb): (Vec2, Vec2)| (a - b).abs().cmplt(ha + hb - TOUCH).all();
        let me = plan(self);
        let wide = spec.body_half.x;
        // Nothing on the lid reaches the bumpers.
        if spec.low(self) {
            return (self != Fitting::Winch).then_some("IT DOES NOT GO THERE");
        }
        if me.0.x.abs() + me.1.x > wide + OVERHANG || me.0.y - me.1.y < spec.end(End::Nose) - TOUCH || me.0.y + me.1.y > spec.end(End::Tail) + TOUCH {
            return Some("IT WOULD HANG OFF THE LID");
        }
        let on = || MOVABLE.into_iter().filter(|f| spec.stands(*f) && !spec.low(*f));
        for other in on().filter(|f| *f != self) {
            if over(me, plan(other)) {
                return Some(match other {
                    Fitting::Crane => "THE CRANE IS THERE",
                    Fitting::Winch => "THE WINCH IS THERE",
                    Fitting::Pack => "THE PACK IS THERE",
                    Fitting::Generator => "THE GENERATOR IS THERE",
                    Fitting::Washer => "THE WASHER IS THERE",
                    Fitting::Bin => "THE TOOL BIN IS THERE",
                    _ => "THE BLOWER IS THERE",
                });
            }
        }
        let aerial = Vec2::new(AERIAL.0.x - wide, spec.body_half.z - AERIAL.0.y);
        if over(me, (aerial, Vec2::splat(AERIAL.1))) {
            return Some("THE AERIAL IS THERE");
        }
        // The rails keep their place whether or not the rack is on, so it
        // can always go back. Moving this may have moved them onto another.
        let (front, back) = spec.rack();
        for f in on() {
            let (at, half) = plan(f);
            let across = |z: f32| over((at, half), (Vec2::new(0.0, z), Vec2::new(wide, RAIL_T * 0.5)));
            let between = at.y + half.y > front + TOUCH && at.y - half.y < back - TOUCH;
            if across(front + RAIL_T * 0.5) || across(back - RAIL_T * 0.5) || (between && at.x.abs() + half.x > wide - RAIL_T + TOUCH) {
                return Some("THE RACK'S RAIL IS IN THE WAY");
            }
        }
        // The cord runs straight out over the side the winch faces.
        if spec.stands(Fitting::Winch) && !spec.low(Fitting::Winch) {
            let out = spec.layout.winch.turn.out().xz();
            let (at, half) = plan(Fitting::Winch);
            let run = (at + out * (half + 0.5), (out.abs() * 0.5).max(Vec2::splat(CORD)));
            if on().any(|f| f != Fitting::Winch && over(run, plan(f))) {
                return Some("NO CLEAR RUN FOR THE WINCH LINE");
            }
        }
        None
    }
}

/// How the lid is shared out between equipment and load.
impl RoverSpec {
    /// Where the crane goes on a bare lid: up in the nose.
    pub fn crane_home(&self) -> Mount {
        Layout::default().carried(Frame::STOCK, self.frame).crane.unwrap_or(CRANE_HOME)
    }

    /// Whether one of the fittings that stand on the lid is on.
    pub fn stands(&self, fitting: Fitting) -> bool {
        match fitting {
            Fitting::Crane => self.layout.crane.is_some(),
            Fitting::Winch => self.winch,
            Fitting::Blower => self.blower,
            Fitting::Pack => self.pack,
            Fitting::Generator => self.generator,
            Fitting::Washer => self.washer,
            Fitting::Bin => self.bin,
            _ => false,
        }
    }

    /// Whether its place is on a bumper and not on the lid.
    fn low(&self, fitting: Fitting) -> bool {
        self.layout.mount(fitting).is_some_and(|m| m.low)
    }

    /// Which bumper the winch is on, if it is on one.
    pub fn bumper_winch(&self) -> Option<End> {
        self.layout.winch.on_bumper().filter(|_| self.winch)
    }

    /// How much of the length of the rover a fitting on the lid takes up,
    /// from the middle of the body.
    fn along(&self, fitting: Fitting) -> (f32, f32) {
        let (at, half) = fitting.room(self);
        (at.z - self.body_offset.z - half.z, at.z - self.body_offset.z + half.z)
    }

    /// Where the lid rack starts and stops along the rover: all of the lid
    /// but an end the crane or the winch is crowded into. One standing
    /// further in stands inside the rails.
    pub fn rack(&self) -> (f32, f32) {
        let (nose, tail) = (self.end(End::Nose), self.end(End::Tail));
        let (mut front, mut back) = (nose, tail);
        for f in [Fitting::Crane, Fitting::Winch].into_iter().filter(|f| self.stands(*f) && !self.low(*f)) {
            let (near, far) = self.along(f);
            if near - nose < CROWDED {
                front = front.max(far + BEHIND);
            } else if tail - far < CROWDED {
                back = back.min(near - BEHIND);
            }
        }
        (front, back)
    }

    /// The longest stretch of rack floor with no equipment standing on it,
    /// along the rover: where to put a load.
    pub fn floor(&self) -> (f32, f32) {
        let (front, back) = self.rack();
        let mut taken: Vec<_> = MOVABLE.into_iter().filter(|f| self.stands(*f)).map(|f| self.along(f)).filter(|(a, b)| *b > front && *a < back).collect();
        taken.sort_by(|a, b| a.0.total_cmp(&b.0));
        taken.push((back, back));
        let (mut best, mut from) = ((front, front), front);
        for (a, b) in taken {
            if a - from > best.1 - best.0 {
                best = (from, a);
            }
            from = from.max(b);
        }
        best
    }
}

/// The trailing axle: where it goes behind the tail.
pub mod axle {
    use crate::rover::WheelSpec;
    use glam::Vec3;

    /// How far behind the middle of a standard body its wheels are, m
    /// (`RoverSpec::trailing` for one that has been cut). They keep
    /// clear of the pair in front with the wheelbase let right out.
    pub const Z: f32 = 0.51;
    /// How far back past the tail its deck carries the lid, m.
    pub const DECK: f32 = 0.30;

    /// Its two wheels, driven like the others. The rack can be pinned straight.
    pub fn wheels(z: f32, steers: bool) -> [WheelSpec; 2] {
        [-0.25, 0.25].map(|x| WheelSpec { attach: Vec3::new(x, -0.02, z), steers, driven: true })
    }
}

/// The haul motor (`rover.rs`).
pub mod motors {
    /// How many times the torque of the one it replaces. The current goes
    /// up with it, and the heat with the square of that.
    pub const PULL: f32 = 1.5;
}

/// The drive blower's thermostat and what running it costs (`rover.rs`).
pub mod blower {
    /// It cuts in above this, and runs on until the drive is back below `OFF`, deg C.
    pub const ON: f32 = 45.0;
    pub const OFF: f32 = 32.0;
    /// Flat out, W.
    pub const DRAW_W: f32 = 16.0;
    /// Added to the drive's own shedding of heat, flat out, 1/s.
    pub const COOLING: f32 = 0.036;
    /// Where along a standard rover its air does most good, from the middle of the
    /// body, m: over the drive, in the tail.
    const DRIVE: f32 = 0.24;
    /// What share is lost for each metre it stands away from there.
    const LOST: f32 = 0.92;

    /// How much of its air reaches the drive from here, 0..1.
    pub fn reaches(z: f32) -> f32 {
        (1.0 - LOST * (z - DRIVE).abs()).max(0.2)
    }
}

/// The colour a pennant is known by, from its tag.
pub fn pennant_colour(tag: &str) -> &'static str {
    match tag {
        "pennant-blue" => "blue",
        "pennant-yellow" => "yellow",
        _ => "orange",
    }
}

/// Which place on the rover the thing with this tag fills.
pub fn tag_fitting(tag: &str) -> Option<Fitting> {
    match tag {
        "kit-rack" => Some(Fitting::Rack),
        "kit-lamps" => Some(Fitting::Lamps),
        "kit-blower" => Some(Fitting::Blower),
        "kit-winch" => Some(Fitting::Winch),
        "kit-crane" => Some(Fitting::Crane),
        "kit-axle" => Some(Fitting::Axle),
        "kit-pack" => Some(Fitting::Pack),
        "kit-motors" => Some(Fitting::Motors),
        "kit-rear" => Some(Fitting::Rear),
        "kit-pump" => Some(Fitting::Pump),
        "kit-gauge" => Some(Fitting::Gauge),
        "kit-survey" => Some(Fitting::SurveyOsd),
        "kit-locks" => Some(Fitting::Locks),
        "kit-front" => Some(Fitting::Front),
        "kit-back" => Some(Fitting::Back),
        "kit-drive" => Some(Fitting::Drive),
        "kit-battery" => Some(Fitting::Battery),
        "kit-manual" | "kit-auto" => Some(Fitting::Gearbox),
        "kit-field" | "kit-race" => Some(Fitting::Controller),
        "kit-tracks" => Some(Fitting::Tracks),
        "kit-generator" => Some(Fitting::Generator),
        "kit-washer" => Some(Fitting::Washer),
        "kit-bin" => Some(Fitting::Bin),
        t if t.starts_with("pennant-") => Some(Fitting::Pennant),
        _ => None,
    }
}

#[derive(Clone, Debug)]
pub struct Kit {
    /// Tags of the things that are on the rover, all but the crane.
    pub fitted: Vec<String>,
    /// Where each movable fitting stands, and whether the crane is on.
    pub layout: Layout,
    /// What is in the second pack while it is off the rover, or on it and
    /// wired apart, Wh. Joined, the two are one battery and this is nothing.
    pub pack_wh: f32,
    /// What is in the rover's own battery while that is off, Wh.
    pub own_wh: f32,
    /// What is in the generator's tank, ml, on the rover or off it.
    pub fuel_ml: f32,
    /// What feeds what.
    pub loom: crate::loom::Loom,
}

impl Kit {
    /// Everything on, as the cooler left the depot.
    pub fn stock() -> Kit {
        Kit { fitted: STOCK.iter().map(|t| t.to_string()).collect(), layout: Layout::default(), pack_wh: crate::power::FOUND_WH, own_wh: 0.0, fuel_ml: crate::engine::TANK_ML, loom: Default::default() }
    }

    pub fn wears(&self, tag: &str) -> bool {
        match tag_fitting(tag) {
            Some(Fitting::Crane) => self.layout.crane.is_some(),
            Some(_) => self.fitted.iter().any(|t| t == tag),
            None => false,
        }
    }

    /// The tag of the thing filling this place on the rover.
    pub fn tag(&self, fitting: Fitting) -> Option<&str> {
        self.fitted.iter().map(String::as_str).find(|t| tag_fitting(t) == Some(fitting))
    }

    pub fn has(&self, fitting: Fitting) -> bool {
        if fitting == Fitting::Crane { self.layout.crane.is_some() } else { self.tag(fitting).is_some() }
    }

    /// Which pennant flies, by colour.
    pub fn pennant(&self) -> Option<&'static str> {
        self.tag(Fitting::Pennant).map(pennant_colour)
    }

    /// What it still needs before it can be driven anywhere.
    pub fn wanting(&self) -> Vec<Fitting> {
        BASICS.into_iter().filter(|f| !self.has(*f)).collect()
    }

    pub fn complete(&self) -> bool {
        FITTINGS.iter().all(|f| self.has(*f))
    }
}

/// Where things stood in a save from when the lid had one place for them at
/// each end.
#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Ends {
    crane: Option<End>,
    winch: End,
    blower: End,
    rear_steer: bool,
}

impl Default for Ends {
    fn default() -> Self {
        Ends { crane: Some(End::Nose), winch: End::Nose, blower: End::Tail, rear_steer: false }
    }
}

impl Ends {
    pub fn holes(&self, fitted: &[String]) -> Layout {
        let on = |f: Fitting| fitted.iter().any(|t| tag_fitting(t) == Some(f));
        let mut spec = RoverSpec::cooler();
        spec.axle = on(Fitting::Axle);
        spec.winch = on(Fitting::Winch);
        spec.layout.crane = self.crane.map(|end| Fitting::Crane.at_end(end, &spec));
        spec.layout.winch = Fitting::Winch.at_end(self.winch, &spec);
        // The blower went in against whichever rail those two left it.
        spec.layout.blower = Fitting::Blower.at_end(self.blower, &spec);
        Layout { rear_steer: self.rear_steer, ..spec.layout }
    }
}
