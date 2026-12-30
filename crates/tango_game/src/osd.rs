// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The operating menu on the rover's display. The D-pad or the arrows open
//! it over the road, and the rover goes on being driven underneath: the
//! menu only ever takes the D-pad and the four face buttons, or the arrows
//! and the few keys beside them.
//!
//! It shows what is on this rover now. Each [`Tool`] can be worked from its
//! cell, looked into, and put on a button or key of the player's own. `hud`
//! draws it (`hud/osd/menu.rs`), `settings` keeps the buttons.
//!
//! For another tool: name it, put it in `ALL`, say when it is there
//! (`fitted`), how it stands (`state`) and what working it does (`work`,
//! `step`). If it has a setting to change on the move, that is `setting`.

use crate::input::keys;
use crate::pad::{Act, Btn};
use tango_core::game::accessory::{Switch, detent};
use crate::{CamMode, Panel, Play};
use bevy::prelude::{ButtonInput, KeyCode, MouseButton};
use tango_core::engine::Lever as Notch;
use tango_core::kit::Fitting;
use tango_core::loom::Wire;
use tango_core::rover::DriveMode;
use tango_core::winch::{Hook, Lever};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Tool {
    #[default]
    Drive,
    Speed,
    Gears,
    Lamps,
    Crane,
    Winch,
    Tyres,
    Blower,
    Locks,
    Generator,
    Hitch,
    View,
    ClawView,
    Lens,
    Zoom,
    Inspect,
    Map,
    MiniMap,
    Spanners,
    Time,
    Cinema,
    Fly,
    Tow,
    Washer,
    Bin,
}

/// Three sockets per row. Settings store names so regrouping the rows
/// preserves shortcuts. The two camera-specific tools share one socket.
pub const ALL: [Tool; 25] = {
    use Tool::*;
    [
        Drive, Speed, Lamps,
        Crane, Tow, Bin,
        Gears, Locks, Tyres,
        Generator, Blower, Hitch,
        View, Zoom, ClawView,
        Map, MiniMap, Inspect,
        Cinema, Fly, Time,
        Spanners, Washer, Winch,
        Lens, // Alternate for ClawView, always last.
    ]
};

/// What the menu is open at.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Leaf {
    #[default]
    Grid,
    /// One tool, and what there is to set on it.
    About,
    /// Waiting to be shown a button for the tool. One that already does
    /// something is only taken when it is pressed a second time.
    Bind(Option<Slot>),
}

/// Somewhere a tool can be put.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Slot {
    Pad(Btn),
    /// As it is printed on the desk, whatever control has been moved to it.
    Key(KeyCode),
}

#[derive(Default)]
pub struct Osd {
    pub open: bool,
    pub at: Tool,
    pub leaf: Leaf,
    pub setting: usize,
    /// Why the last button shown was no good.
    pub refused: Option<&'static str>,
    /// Notches of zoom asked for since the view last moved.
    pub scroll: f32,
    /// Time was passing when this frame began. Any button stops it, and the
    /// one that did must not start it again.
    pub passing: bool,
    /// The arrow that is down, and how long until it counts again.
    arrow: Option<(KeyCode, f32)>,
    /// The key at work in the menu that must come up before it means
    /// anything else, or that has hold of something until it does.
    down: Option<(KeyCode, Option<KeyCode>)>,
}

/// The buttons a tool can go on. The claw, the brakes, the pause and the
/// D-pad stay where they are.
pub const BUTTONS: [Btn; 7] = [Btn::X, Btn::Y, Btn::Lb, Btn::Rb, Btn::View, Btn::L3, Btn::R3];

/// What the player has put on buttons and keys, at the place of each tool in `ALL`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Binds {
    pad: [Option<Btn>; ALL.len()],
    keys: [Option<KeyCode>; ALL.len()],
}

impl Default for Binds {
    fn default() -> Self {
        Binds { pad: [None; ALL.len()], keys: [None; ALL.len()] }
    }
}

impl Binds {
    /// The tool the player has put there.
    pub fn on(&self, slot: Slot) -> Option<Tool> {
        ALL.into_iter().enumerate().find(|(k, _)| match slot {
            Slot::Pad(b) => self.pad[*k] == Some(b),
            Slot::Key(key) => self.keys[*k] == Some(key),
        }).map(|(_, tool)| tool)
    }

    /// Where a tool is, on the controller or the keyboard.
    pub fn slot(&self, tool: Tool, pad: bool) -> Option<Slot> {
        let k = tool.place();
        if pad { self.pad[k].map(Slot::Pad) } else { self.keys[k].map(Slot::Key) }
    }

    pub fn free(&mut self, slot: Slot) {
        match slot {
            Slot::Pad(b) => self.pad.iter_mut().filter(|at| **at == Some(b)).for_each(|at| *at = None),
            Slot::Key(key) => self.keys.iter_mut().filter(|at| **at == Some(key)).for_each(|at| *at = None),
        }
    }

    /// One tool to a button, and one button of each kind to a tool.
    pub fn put(&mut self, tool: Tool, slot: Slot) {
        self.free(slot);
        match slot {
            Slot::Pad(b) => self.pad[tool.place()] = Some(b),
            Slot::Key(key) => self.keys[tool.place()] = Some(key),
        }
    }

    /// As lines for the settings.
    pub fn write(&self) -> String {
        ALL.into_iter().enumerate().map(|(k, tool)| {
            let pad = self.pad[k].map(|b| format!("button {b:?} {}\n", tool.key()));
            let key = self.keys[k].and_then(keys::name).map(|name| format!("shortcut {name} {}\n", tool.key()));
            pad.unwrap_or_default() + &key.unwrap_or_default()
        }).collect()
    }

    /// One of those lines. Anything it cannot make out is left off.
    pub fn read(&mut self, kind: &str, value: &str) {
        let Some((at, tool)) = value.split_once(' ') else { return };
        let Some(tool) = ALL.into_iter().find(|t| t.key() == tool) else { return };
        let slot = match kind {
            "button" => Btn::named(at).filter(|b| BUTTONS.contains(b)).map(Slot::Pad),
            _ => keys::named(at).map(Slot::Key),
        };
        if let Some(slot) = slot {
            self.put(tool, slot);
        }
    }
}

impl Tool {
    fn place(self) -> usize {
        ALL.into_iter().position(|t| t == self).unwrap_or(0)
    }

    /// What it goes by in the settings. Never changes.
    pub fn key(self) -> &'static str {
        match self {
            Tool::Drive => "drive",
            Tool::Speed => "speed",
            Tool::Gears => "gears",
            Tool::Lamps => "lamps",
            Tool::Crane => "crane",
            Tool::Winch => "winch",
            Tool::Tyres => "tyres",
            Tool::Blower => "blower",
            Tool::Locks => "locks",
            Tool::Generator => "generator",
            Tool::Hitch => "hitch",
            Tool::View => "view",
            Tool::ClawView => "clawview",
            Tool::Lens => "lens",
            Tool::Zoom => "zoom",
            Tool::Inspect => "inspect",
            Tool::Map => "map",
            Tool::MiniMap => "minimap",
            Tool::Spanners => "spanners",
            Tool::Time => "time",
            Tool::Cinema => "cinema",
            Tool::Fly => "fly",
            Tool::Tow => "tow",
            Tool::Washer => "washer",
            Tool::Bin => "bin",
        }
    }

    /// What it is lettered with.
    pub fn name(self) -> &'static str {
        match self {
            Tool::Drive => "DRIVE",
            Tool::Speed => "CRUISE",
            Tool::Gears => "GEARS",
            Tool::Lamps => "LAMPS",
            Tool::Crane => "CRANE",
            Tool::Winch => "WINCH",
            Tool::Tyres => "TYRES",
            Tool::Blower => "BLOWER",
            Tool::Locks => "DIFF LOCKS",
            Tool::Generator => "GENERATOR",
            Tool::Hitch => "HITCH",
            Tool::View => "CAMERA",
            Tool::ClawView => "CLAW VIEW",
            Tool::Lens => "LENS",
            Tool::Zoom => "ZOOM",
            Tool::Inspect => "INSPECT",
            Tool::Map => "MAP",
            Tool::MiniMap => "MINI MAP",
            Tool::Spanners => "SPANNERS",
            Tool::Time => "WAIT",
            Tool::Cinema => "CINEMA TANGO",
            Tool::Fly => "FREE CAMERA",
            Tool::Tow => "TOW",
            Tool::Washer => "WASHER",
            Tool::Bin => "TOOL BIN",
        }
    }

    pub fn does(self) -> &'static str {
        match self {
            Tool::Drive => "Crawl is slow and steady. Boost pulls harder, and heats the drive and empties the battery for it.",
            Tool::Speed => "Holds throttle. Minus sets speed, plus resumes a higher setting. Then adjust speed. Brake to cancel.",
            Tool::Gears => "Low pulls, high runs. It minds itself while the crane is in hand.",
            Tool::Lamps => "Lights the road ahead.",
            Tool::Crane => "Chompy fetches what you look at. Or work it by hand.",
            Tool::Winch => "Throws the hook the way you are looking, then winds on it.",
            Tool::Tyres => "Soft floats on mud and sand. Hard rolls easily on the road.",
            Tool::Blower => "Cools the drive. On auto it cuts in by itself when the drive is hot.",
            Tool::Locks => "Hold each driven pair together once neither is spinning wildly. On auto they go in with crawl.",
            Tool::Generator => "Burns petrol to charge the battery, standing or driving. Low is quiet. Full gives more than twice as much, and half a village hears it.",
            Tool::Hitch => "The pin of the tail hook.",
            Tool::View => "From behind the rover, or from the camera on its nose.",
            Tool::ClawView => "Behind the rover, but close in on the claw.",
            Tool::Lens => "Wipes the nose camera's glass.",
            Tool::Zoom => "How close the view stands.",
            Tool::Inspect => "What is in the middle of the view, and what has happened to it.",
            Tool::Map => "The whole island, to plan by.",
            Tool::MiniMap => "A corner of the map over the road.",
            Tool::Spanners => "Takes the spanners down to work on the rover.",
            Tool::Time => "Lets the time go by while you are parked. Any control stops it.",
            Tool::Cinema => "Watch what the islanders are up to.",
            Tool::Fly => "Leaves the rover standing and flies off.",
            Tool::Tow => "Hold it down to be fetched back to safe ground. It costs half an hour.",
            Tool::Washer => "Chompy takes the wand and holds it on the middle of the view. The claw's button sprays. Stop in water or at a post to fill the tank.",
            Tool::Bin => "Chompy puts away what it is holding, or takes out the thing picked. Left and right pick. With the hammer out, look at the job and hold the claw's button.",
        }
    }

    /// The wire that feeds it, for something that uses power.
    fn wire(self) -> Option<Wire> {
        match self {
            Tool::Lamps => Some(Wire::Lamps),
            Tool::Winch => Some(Wire::Winch),
            Tool::Tyres => Some(Wire::Pump),
            Tool::Blower => Some(Wire::Blower),
            Tool::Lens => Some(Wire::Camera),
            Tool::Washer => Some(Wire::Washer),
            _ => None,
        }
    }

    pub fn fitted(self, play: &Play) -> bool {
        let game = &play.game;
        match self {
            Tool::Gears => game.rover.spec.gearbox == tango_core::gearing::Gearbox::Manual,
            Tool::Lamps => game.kit.has(Fitting::Lamps),
            Tool::Crane => game.arm.foot.is_some(),
            Tool::Winch => game.kit.has(Fitting::Winch),
            Tool::Tyres => game.rover.spec.pump,
            Tool::Blower => game.kit.has(Fitting::Blower),
            Tool::Locks => game.kit.has(Fitting::Locks),
            Tool::Generator => game.kit.has(Fitting::Generator),
            Tool::Hitch => game.towing().is_some() || tango_core::wagon::Hitch::in_reach(&game.rover, &game.items).is_some(),
            Tool::ClawView => play.cam == CamMode::Chase && game.arm.foot.is_some(),
            Tool::Lens => play.cam == CamMode::Mount,
            Tool::Spanners => game.at_post(),
            Tool::Time => game.parked(),
            Tool::Washer => game.kit.has(Fitting::Washer),
            Tool::Bin => game.kit.has(Fitting::Bin),
            _ => true,
        }
    }

    /// How it stands now, and whether that is not as it should be.
    pub fn state(self, play: &Play) -> (String, bool) {
        let (game, rover) = (&play.game, &play.game.rover);
        let on = |on: bool| if on { "ON" } else { "OFF" }.to_owned();
        let dead = self.wire().is_some_and(|w| rover.fed(w) <= 0.0);
        let word = match self {
            Tool::Drive if rover.drive.limited() => return ("LIMIT".into(), true),
            Tool::Drive => match rover.drive.mode {
                DriveMode::Crawl => "CRAWL",
                DriveMode::Normal => "DRIVE",
                DriveMode::Boost => "BOOST",
            }.into(),
            Tool::Speed => play.cruise.as_ref().map_or("OFF".into(), |c| match c.kmh() {
                Some(_) => format!("{} km/h", c.display()),
                None => format!("THR {}", c.display()),
            }),
            Tool::Gears => format!("{}", rover.gears.gear + 1),
            Tool::Lamps if dead && game.lights_asked() => return ("NO POWER".into(), true),
            Tool::Lamps => on(game.lights_asked()),
            Tool::Crane => if play.mouse_arm { "BY HAND" } else { "CHOMPY" }.into(),
            Tool::Winch if dead => return ("NO POWER".into(), true),
            Tool::Winch => match (game.winch.hook, game.winch.lever) {
                (Hook::Stowed, _) => "ON THE DRUM",
                (_, Lever::In) => "WINDING IN",
                (_, Lever::Out) => "PAYING OUT",
                (Hook::Set { .. }, _) => "HOOKED",
                _ => "HOOK OUT",
            }.into(),
            Tool::Tyres if dead && rover.tyres.pressure() <rover.tyres.target() - 2.0 => return ("NO POWER".into(), true),
            Tool::Tyres => if rover.tyres.soft { "SOFT" } else { "ROAD" }.into(),
            Tool::Blower | Tool::Locks => {
                let (told, going) = if self == Tool::Blower { (game.panel.fan, rover.drive.fan() > 0.05) } else { (game.panel.locks, rover.locked()) };
                match told {
                    None => format!("AUTO {}", on(going)),
                    Some(true) if dead => return ("NO POWER".into(), true),
                    Some(told) => on(told),
                }
            }
            Tool::Generator => {
                let engine = &rover.engine;
                match engine.fault() {
                    Some(fault) if engine.on => return (fault.name().into(), true),
                    _ if engine.on && !engine.running() => "STARTING",
                    _ if game.filling() => "FILLING UP",
                    _ => engine.lever().name(),
                }.into()
            }
            Tool::Hitch => if game.towing().is_some() { "WAGON ON" } else { "IN REACH" }.into(),
            Tool::View => if play.cam == CamMode::Mount { "NOSE" } else { "CHASE" }.into(),
            Tool::ClawView => on(play.chase.close),
            Tool::MiniMap => on(play.minimap),
            Tool::Time if play.wait.going.is_some() => on(true),
            Tool::Time => format!("TO {}", crate::waiting::hhmm(crate::waiting::target(play))),
            Tool::Lens if dead => return ("NO POWER".into(), true),
            Tool::Tow => "HOLD".into(),
            Tool::Washer if dead => return ("NO POWER".into(), true),
            Tool::Washer => {
                let water = game.washer.water / tango_core::game::washer::TANK;
                match (game.washer.filling, game.washer.out) {
                    (true, _) => "FILLING".into(),
                    _ if water < 0.01 => return ("EMPTY".into(), true),
                    (_, out) => format!("{}{:.0}%", if out { "OUT " } else { "" }, water * 100.0),
                }
            }
            // What working it would do now.
            Tool::Bin => match (game.arm.held, game.bin.next()) {
                (Some(held), _) if game.no_room_for(held.item).is_some() => return ("NO ROOM".into(), true),
                (Some(_), _) => "PUT AWAY".into(),
                (None, None) => "EMPTY".into(),
                (None, Some(i)) => {
                    let (name, n) = (game.items[i].kind.name(), game.bin.things().len());
                    if n > 1 { format!("{name} {}/{n}", game.bin.pick + 1) } else { name.into() }
                }
            },
            _ => String::new(),
        };
        let disconnected = self.switch().is_some_and(|part| {
            part.input(game).is_none_or(|s| !s.fitted(game))
                || !Switch::ALL.into_iter().any(|target| part.reaches(game, target))
        });
        (word, disconnected)
    }

    /// Whether left and right do something to it on the list.
    pub fn steps(self, play: &Play) -> bool {
        match self {
            Tool::Speed => play.cruise.is_some(),
            Tool::Winch => !play.game.winch.stowed(),
            Tool::Bin => play.game.arm.held.is_none() && play.game.bin.things().len() > 1,
            _ => matches!(self, Tool::Drive | Tool::Gears | Tool::Lamps | Tool::Tyres | Tool::Blower | Tool::Locks | Tool::Generator | Tool::Zoom | Tool::MiniMap | Tool::Time),
        }
    }

    /// What there is to set on it, away from any workshop: its name and how it is.
    pub fn setting(self, play: &Play) -> Option<(&'static str, String)> {
        match self {
            Tool::Lamps => Some(("DUSK RELAY", if play.game.panel.no_dusk { "OFF" } else { "ON" }.into())),
            Tool::Lens => Some(("DAMPING", play.mount.label().into())),
            Tool::Time => Some(("UNTIL", crate::waiting::named(play, crate::waiting::target(play)).unwrap_or("A SET TIME").into())),
            _ => None,
        }
    }

    fn set(self, play: &mut Play, way: i32) {
        match self {
            Tool::Lamps => play.game.panel.no_dusk = !play.game.panel.no_dusk,
            Tool::Lens => _ = play.mount.cycle(),
            Tool::Time => crate::waiting::turn_moment(play, way),
            _ => {}
        }
    }

    pub fn switch(self) -> Option<Switch> {
        match self {
            Tool::Lamps => Some(Switch::Lamps),
            Tool::Tyres => Some(Switch::Tyres),
            Tool::Blower => Some(Switch::Blower),
            _ => None,
        }
    }

    /// What else there is to know about it, and whether that is trouble.
    pub fn about(self, play: &Play) -> Vec<(String, bool)> {
        let game = &play.game;
        let mut lines = Vec::new();
        if let Some(source) = self.switch() {
            let outputs: Vec<_> = Switch::ALL.into_iter().filter(|s| source.reaches(game, *s)).map(Switch::name).collect();
            if outputs.is_empty() {
                lines.push(("Switch has no outputs".into(), true));
            } else if outputs != [source.name()] {
                lines.push((format!("Switch runs {}", outputs.join(" + ")), false));
            }
        }
        if let Some(wire) = self.wire() {
            let from = game.kit.loom.feed(wire).map_or("nothing", |f| f.key());
            let fed = game.rover.fed(wire);
            lines.push((format!("Fed from {from}, {:.0}%", fed * 100.0), fed < 0.8));
            lines.extend(game.wire_trouble(wire).map(|why| (why, true)));
            if fed <= 0.0 && game.rover.tripped() {
                lines.push(("The converter's breaker is out.".into(), true));
            }
        }
        match self {
            Tool::Generator => {
                let (engine, tank) = (&game.rover.engine, game.kit.fuel_ml / tango_core::engine::TANK_ML);
                lines.push((format!("Tank {:.0}% full", tank * 100.0), tank < 0.1));
                if engine.running() {
                    let far = tango_core::hearing::drones(&game.world, &game.rover);
                    let to = game.kit.loom.feed(Wire::Generator).map_or("nothing", |f| f.key());
                    lines.push((format!("Giving {:.0} W to the {to}. Heard {far:.0} m off.", engine.gives_w), false));
                }
                lines.extend(game.wire_trouble(Wire::Generator).map(|why| (why, true)));
            }
            Tool::Washer => lines.push((format!("{:.0} of {:.0} litres in the tank", game.washer.water, tango_core::game::washer::TANK), game.washer.water < 1.0)),
            Tool::Bin => {
                use tango_core::game::bin;
                let (long, kg) = game.bin.load(&game.items);
                lines.push((bin::contents(game), false));
                lines.push((format!("{:.0}% of its room taken. It bears {:.0} kg.", (long / bin::LONG).min(1.0) * 100.0, bin::BEARS), kg > bin::BEARS * 0.9));
            }
            Tool::Drive => lines.push((format!("Drive {:.0}\u{b0}C, drawing {:.0} W", game.rover.drive.temperature(), game.rover.power_w), game.rover.drive.limited())),
            Tool::Winch if !game.winch.stowed() => lines.push((format!("{:.0} m out, pulling {:.0} N", game.winch.out, game.winch.tension), false)),
            Tool::Time => {
                let left = crate::waiting::target(play) - game.clock;
                lines.push((format!("In {}", crate::waiting::span(left)), false));
            }
            Tool::Tyres if game.rover.spec.gauge => lines.push((format!("{:.0} kPa, set to {:.0}", game.rover.tyres.pressure(), game.rover.tyres.target()), false)),
            _ => {}
        }
        lines
    }

    /// Work it, as the A button does. Something that is held, not tapped,
    /// gives the control to be kept down for as long as the hand is on it.
    fn work(self, play: &mut Play) -> Option<KeyCode> {
        if !self.fitted(play) {
            let why = match self {
                Tool::Spanners => "NO SPANNERS HERE  find a charging post".to_owned(),
                Tool::Hitch => "NOTHING TO HITCH".to_owned(),
                Tool::Time => "PARK FIRST".to_owned(),
                Tool::ClawView | Tool::Lens | Tool::Zoom => format!("{}  not in this view", self.name()),
                _ => format!("{}  not on the rover", self.name()),
            };
            play.say(why);
            return None;
        }
        match self {
            Tool::Drive => play.game.rover.drive.cycle(),
            Tool::Speed if play.cruise.is_none() && !crate::input::Cruise::available(&play.game.rover) => play.say("ROLL FORWARD FIRST"),
            Tool::Speed => play.pad.tap(KeyCode::ShiftLeft),
            Tool::Gears => self.step(play, 1),
            Tool::Crane => play.pad.tap(KeyCode::KeyQ),
            Tool::Winch => play.pad.tap(KeyCode::Digit2),
            Tool::Lamps | Tool::Tyres | Tool::Blower => play.press_switch(self.switch().unwrap(), None),
            Tool::Locks => play.game.panel.locks = detent(play.game.panel.locks, None),
            // Round from one to the next, and off again after the last.
            Tool::Generator => {
                let engine = &mut play.game.rover.engine;
                engine.set(if engine.lever() == Notch::Full { Notch::Off } else { engine.lever().notch(1) });
            }
            Tool::Hitch => play.pad.tap(KeyCode::Enter),
            Tool::View => play.pad.tap(KeyCode::KeyV),
            Tool::ClawView => play.pad.click(MouseButton::Middle),
            Tool::Lens => play.pad.tap(KeyCode::KeyK),
            Tool::Zoom => self.step(play, 1),
            Tool::Inspect => play.pad.tap(KeyCode::KeyI),
            Tool::Map => play.pad.tap(KeyCode::KeyM),
            Tool::MiniMap => play.toggle_minimap(),
            Tool::Spanners => play.pad.tap(KeyCode::KeyU),
            // The press that stopped one does not start another.
            Tool::Time if play.osd.passing => {}
            Tool::Time => crate::waiting::work(play),
            Tool::Cinema => play.pad.tap(KeyCode::KeyN),
            Tool::Fly => play.pad.tap(KeyCode::KeyC),
            Tool::Tow => return Some(KeyCode::Backspace),
            Tool::Washer => play.pad.tap(KeyCode::Digit4),
            Tool::Bin => play.pad.tap(KeyCode::Digit5),
        }
        None
    }

    /// One place along, for what has more than one. What has two stays where
    /// it is when it is pushed the way it already stands.
    fn step(self, play: &mut Play, way: i32) {
        if !self.steps(play) || !self.fitted(play) {
            return;
        }
        let up = way > 0;
        match self {
            Tool::Drive => {
                let mode = &mut play.game.rover.drive.mode;
                *mode = match (*mode, up) {
                    (DriveMode::Normal, true) | (DriveMode::Boost, true) => DriveMode::Boost,
                    (DriveMode::Normal, false) | (DriveMode::Crawl, false) => DriveMode::Crawl,
                    _ => DriveMode::Normal,
                };
            }
            Tool::Speed => play.pad.tap(if up { KeyCode::Equal } else { KeyCode::Minus }),
            // With the crane in hand these are the claw's.
            Tool::Gears if !play.shifts() => play.say("THE GEARBOX MINDS ITSELF WHILE YOU WORK THE CRANE"),
            Tool::Gears => play.pad.tap(if up { KeyCode::KeyX } else { KeyCode::KeyZ }),
            Tool::Winch => play.pad.tap(if up { KeyCode::Digit3 } else { KeyCode::Digit2 }),
            // Off, auto and on, in that order.
            Tool::Lamps | Tool::Tyres | Tool::Blower => play.press_switch(self.switch().unwrap(), Some(up)),
            Tool::Locks => play.game.panel.locks = detent(play.game.panel.locks, Some(up)),
            Tool::Generator => {
                let engine = &mut play.game.rover.engine;
                engine.set(engine.lever().notch(way));
            }
            Tool::Zoom => play.osd.scroll += way as f32,
            Tool::MiniMap if play.minimap != up => play.toggle_minimap(),
            Tool::Time => crate::waiting::turn_dial(play, way),
            Tool::Bin => play.game.turn_bin(way),
            _ => {}
        }
    }

    /// The control it goes by on the keyboard to begin with.
    fn usual_key(self) -> Option<KeyCode> {
        use KeyCode::*;
        Some(match self {
            Tool::Drive => KeyY,
            Tool::Speed => ShiftLeft,
            Tool::Lamps => KeyH,
            Tool::Crane => KeyQ,
            Tool::Winch => Digit2,
            Tool::Tyres => KeyB,
            Tool::Hitch => return None,
            Tool::View => KeyV,
            Tool::Lens => KeyK,
            Tool::Inspect => KeyI,
            Tool::Map => KeyM,
            Tool::Spanners => KeyU,
            Tool::Time => Tab,
            Tool::Cinema => KeyN,
            Tool::Fly => KeyC,
            Tool::Washer => Digit4,
            Tool::Bin => Digit5,
            _ => return None,
        })
    }

    /// What to press for it without the menu, if anything: the player's own
    /// choice, or the button it is on to begin with if that is still its.
    pub fn cap(self, play: &Play) -> Option<String> {
        let (binds, pad) = (&play.settings.binds, play.pad.active);
        if let Some(slot) = binds.slot(self, pad) {
            // Not while the crane has it.
            return (!matches!(slot, Slot::Pad(b) if cranes(play, b))).then(|| slot.cap(play));
        }
        if pad {
            let b = BUTTONS.into_iter().find(|b| usual(play, *b).0 == Some(self))?;
            return (binds.on(Slot::Pad(b)).is_none() && !cranes(play, b)).then(|| Slot::Pad(b).cap(play));
        }
        let control = self.usual_key()?;
        if control == KeyCode::ShiftLeft {
            return Some("SHIFT".into());
        }
        let cap = play.settings.keys.cap(control);
        keys::named(cap).filter(|at| binds.on(Slot::Key(*at)).is_none()).map(|_| cap.to_owned())
    }
}

/// What a button is for at the wheel before the player puts anything on it.
pub fn usual(play: &Play, b: Btn) -> (Option<Tool>, &'static str) {
    let gears = play.game.rover.spec.gearbox == tango_core::gearing::Gearbox::Manual;
    match b {
        Btn::X => (Some(Tool::Inspect), "INSPECT"),
        Btn::Y => (Some(Tool::Crane), "CRANE"),
        Btn::Lb if gears => (None, "GEAR DOWN"),
        Btn::Lb => (None, "SLOWER"),
        Btn::Rb if gears => (Some(Tool::Gears), "GEAR UP"),
        Btn::Rb => (Some(Tool::Speed), "CRUISE"),
        Btn::View => (Some(Tool::Map), "MAP"),
        Btn::L3 => (Some(Tool::View), "CAMERA"),
        _ => (Some(Tool::ClawView), "CLAW VIEW"),
    }
}

impl Slot {
    /// What is printed on it.
    pub fn cap(self, play: &Play) -> String {
        match self {
            Slot::Pad(b) => play.pad.print(match b {
                Btn::X => "{X}",
                Btn::Y => "{Y}",
                Btn::Lb => "{LB}",
                Btn::Rb => "{RB}",
                Btn::View => "{VIEW}",
                Btn::L3 => "L3",
                _ => "R3",
            }),
            Slot::Key(key) => keys::name(key).unwrap_or("?").to_owned(),
        }
    }

    /// What it does now, if it does anything.
    pub fn does(self, play: &Play) -> Option<String> {
        if let Some(tool) = play.settings.binds.on(self) {
            return Some(tool.name().to_owned());
        }
        match self {
            Slot::Pad(b) => Some(usual(play, b).1.to_owned()),
            Slot::Key(key) => {
                let control = play.settings.keys.does(key)?;
                let tool = ALL.into_iter().find(|t| t.usual_key() == Some(control));
                tool.map(|t| t.name().to_owned()).or_else(|| crate::hud::what_key_does(control).map(str::to_uppercase))
            }
        }
    }
}

/// Keep gaps within a row so a new fitting never shifts its neighbours.
/// The display and navigation both use this layout.
pub fn rows(play: &Play) -> impl Iterator<Item = [Option<Tool>; 3]> + '_ {
    let [grid @ .., mounted] = &ALL;
    grid.chunks(3).map(|row| {
        std::array::from_fn(|col| {
            let tool = match *row.get(col)? {
                Tool::ClawView if play.cam == CamMode::Mount => *mounted,
                other => other,
            };
            tool.fitted(play).then_some(tool)
        })
    }).filter(|row| row.iter().any(Option::is_some))
}

pub fn list(play: &Play) -> Vec<Tool> {
    rows(play).flatten().flatten().collect()
}

fn neighbour(play: &Play, b: Btn) -> Tool {
    let at = play.osd.at;
    let grid: Vec<_> = rows(play).collect();
    let Some((y, x)) = grid.iter().enumerate().find_map(|(y, row)| {
        row.iter().position(|t| *t == Some(at)).map(|x| (y, x))
    }) else { return Tool::Drive };
    let next = match b {
        Btn::Left => grid[y][..x].iter().rev().flatten().next(),
        Btn::Right => grid[y][x + 1..].iter().flatten().next(),
        _ => {
            let y = if b == Btn::Up { y.wrapping_sub(1) } else { y + 1 };
            grid.get(y).and_then(|row| row.iter().enumerate()
                .filter_map(|(i, t)| Some((i.abs_diff(x), t.as_ref()?)))
                .min_by_key(|(distance, _)| *distance).map(|(_, t)| t))
        }
    };
    next.copied().unwrap_or(at)
}

/// Driving, with nothing over the road.
pub fn at_the_wheel(play: &Play) -> bool {
    play.panel == Panel::None && !play.paused && !play.title && play.bench.is_none() && matches!(play.cam, CamMode::Chase | CamMode::Mount)
}

/// The crane has this button while it is in hand, whatever the player has put there.
fn cranes(play: &Play, b: Btn) -> bool {
    let arm = &play.game.arm;
    matches!(b, Btn::Lb | Btn::Rb) && (arm.bite.is_some() || play.mouse_arm || (play.chomping() && arm.held.is_some()))
}

fn stop_repeat(play: &mut Play) {
    play.osd.arrow = None;
    play.pad.stop_osd_repeat();
}

pub fn focus(play: &mut Play, tool: Tool) {
    stop_repeat(play);
    (play.osd.at, play.osd.leaf, play.osd.refused) = (tool, Leaf::Grid, None);
}

/// Open the menu at one tool, looked into.
pub fn show(play: &mut Play, tool: Tool) {
    open(play);
    focus(play, tool);
    (play.osd.leaf, play.osd.setting) = (Leaf::About, usize::from(tool.setting(play).is_some()));
}

pub fn shut(play: &mut Play) {
    close(play);
}

fn close(play: &mut Play) {
    focus(play, play.osd.at);
    play.osd.open = false;
}

/// Before anything is read: shut away from the wheel, and never resting on
/// something that has gone.
pub fn tidy(play: &mut Play) {
    if !at_the_wheel(play) {
        close(play);
        play.osd.down = None;
    }
    if !play.osd.at.fitted(play) {
        focus(play, Tool::Drive);
    }
}

/// Up, down, left or right with the menu open. True if holding it goes on.
fn go(play: &mut Play, b: Btn) -> bool {
    let tool = play.osd.at;
    match (play.osd.leaf, b) {
        (Leaf::Bind(_), _) => false,
        (Leaf::Grid, _) => {
            play.osd.at = neighbour(play, b);
            true
        }
        (Leaf::About, Btn::Up | Btn::Down) => {
            stop_repeat(play);
            let count = usize::from(tool.setting(play).is_some()) + usize::from(tool.switch().is_some());
            play.osd.setting = if b == Btn::Down { (play.osd.setting + 1).min(count) } else { play.osd.setting.saturating_sub(1) };
            false
        }
        (Leaf::About, _) if play.osd.setting > 0 => {
            if play.osd.setting == 1 && tool.setting(play).is_some() {
                tool.set(play, if b == Btn::Right { 1 } else { -1 });
            } else if let Some(part) = tool.switch() {
                part.patch(&mut play.game, b == Btn::Right);
            }
            false
        }
        _ => {
            tool.step(play, if b == Btn::Right { 1 } else { -1 });
            matches!(tool, Tool::Speed | Tool::Zoom | Tool::Time)
        }
    }
}

/// The three things to do about a tool besides working it.
fn turn(play: &mut Play, b: Btn) {
    stop_repeat(play);
    play.osd.refused = None;
    play.osd.setting = usize::from(play.osd.at.setting(play).is_some());
    play.osd.leaf = match (b, play.osd.leaf) {
        (Btn::X, Leaf::About) => Leaf::Grid,
        (Btn::X, _) => Leaf::About,
        (Btn::Y, _) => Leaf::Bind(None),
        (_, Leaf::Grid) => return close(play),
        _ => Leaf::Grid,
    };
}

/// Shown a button for the tool: take it, or say first what it would cost.
fn show_slot(play: &mut Play, slot: Slot) {
    let tool = play.osd.at;
    let mut binds = play.settings.binds;
    let own = binds.on(slot) == Some(tool);
    if !own && slot.does(play).is_some() && play.osd.leaf != Leaf::Bind(Some(slot)) {
        (play.osd.leaf, play.osd.refused) = (Leaf::Bind(Some(slot)), None);
        return;
    }
    // Shown where it already is, it comes off.
    if own { binds.free(slot) } else { binds.put(tool, slot) }
    play.set(crate::settings::Settings { binds, ..play.settings });
    (play.osd.leaf, play.osd.refused) = (Leaf::Grid, None);
}

/// A button of the controller at the wheel. None if it is not the menu's,
/// and nothing of the player's own is on it.
pub fn press(play: &mut Play, b: Btn) -> Option<Act> {
    // It stopped a wait, and that was all it was pressed for.
    if play.osd.passing && matches!(b, Btn::A | Btn::X | Btn::Y) {
        return Some(Act::None);
    }
    let arrow = matches!(b, Btn::Up | Btn::Down | Btn::Left | Btn::Right);
    if play.osd.open {
        if let Leaf::Bind(_) = play.osd.leaf {
            match b {
                Btn::B => turn(play, b),
                _ if BUTTONS.contains(&b) => show_slot(play, Slot::Pad(b)),
                Btn::Lt | Btn::Rt => return None,
                _ => play.osd.refused = Some("That one stays as it is."),
            }
            return Some(Act::None);
        }
        match b {
            _ if arrow => return Some(if go(play, b) { Act::RepeatOsd } else { Act::None }),
            Btn::A => {
                let tool = play.osd.at;
                return Some(tool.work(play).map_or(Act::None, Act::Key));
            }
            Btn::B | Btn::X | Btn::Y => {
                turn(play, b);
                return Some(Act::None);
            }
            _ => {}
        }
    } else if arrow {
        // By hand, the crane turns its claw with these two.
        if matches!(b, Btn::Left | Btn::Right) && play.mouse_arm {
            return None;
        }
        open(play);
        return Some(Act::None);
    }
    if cranes(play, b) {
        return None;
    }
    let tool = play.settings.binds.on(Slot::Pad(b))?;
    Some(tool.work(play).map_or(Act::None, Act::Key))
}

fn open(play: &mut Play) {
    play.osd.open = true;
    play.game.hints.menu[usize::from(play.pad.active)] = true;
}

/// The keyboard at the wheel. `desk` is as it stands on the table and
/// `keys` what those keys are for. Whatever the menu takes is taken out of
/// `keys`, so nothing else hears of it.
pub fn keyboard(play: &mut Play, desk: &ButtonInput<KeyCode>, keys: &mut ButtonInput<KeyCode>, dt: f32) {
    use KeyCode::*;
    if !at_the_wheel(play) {
        return;
    }
    if play.osd.passing && keys.just_pressed(Enter) {
        keys.reset(Enter);
    }
    // A key that did something in here is the menu's until it comes up.
    if let Some((key, holds)) = play.osd.down {
        // Release and a fresh press can both arrive between two frames.
        if desk.pressed(key) && !desk.just_pressed(key) {
            if let Some(control) = play.settings.keys.does(key) {
                keys.reset(control);
            }
            if let Some(control) = holds {
                keys.press(control);
                keys.clear_just_pressed(control);
            }
        } else {
            play.osd.down = None;
        }
    }
    let was_open = play.osd.open;
    let shown = matches!(play.osd.leaf, Leaf::Bind(_)) && was_open;
    let mut holds = None;
    for (control, b) in [(ArrowUp, Btn::Up), (ArrowDown, Btn::Down), (ArrowLeft, Btn::Left), (ArrowRight, Btn::Right)] {
        if keys.just_pressed(control) {
            let again = if play.osd.open { go(play, b) } else { open(play); false };
            play.osd.arrow = again.then_some((control, 0.38));
        } else if let Some((held, left)) = play.osd.arrow && held == control {
            play.osd.arrow = if !keys.pressed(control) {
                None
            } else if left > dt {
                Some((control, left - dt))
            } else {
                go(play, b).then_some((control, 0.13))
            };
        }
        keys.reset(control);
    }
    if was_open {
        for (control, b) in [(Enter, Btn::A), (Backslash, Btn::X), (Slash, Btn::Y), (Backspace, Btn::B)] {
            if keys.just_pressed(control) {
                if b == Btn::B || (!shown && b != Btn::A) {
                    turn(play, b);
                } else if !shown {
                    holds = play.osd.at.work(play);
                }
                play.osd.down = desk.get_just_pressed().copied().find(|k| play.settings.keys.does(*k) == Some(control)).map(|k| (k, holds));
            }
            // Something that is held is not the menu's own key.
            if holds != Some(control) && play.osd.down.is_none_or(|(_, held)| held != Some(control)) {
                keys.reset(control);
            }
        }
    }
    if let Some(control) = holds {
        keys.press(control);
    }
    // Being shown a key for the tool. Driving goes on, and so do the keys
    // that are the menu's own.
    if shown && matches!(play.osd.leaf, Leaf::Bind(_)) {
        for key in desk.get_just_pressed().copied() {
            let control = play.settings.keys.does(key);
            if matches!(control, Some(KeyW | KeyA | KeyS | KeyD | Space | Enter | Backspace | Backslash | Slash | ArrowUp | ArrowDown | ArrowLeft | ArrowRight)) {
                continue;
            }
            if keys::name(key).is_none() {
                continue;
            }
            if let Some(control) = control {
                keys.reset(control);
            }
            // Not let go yet, it must not work what was just put on it.
            play.osd.down = Some((key, None));
            show_slot(play, Slot::Key(key));
            break;
        }
        return;
    }
    for key in desk.get_pressed().copied().collect::<Vec<_>>() {
        let Some(tool) = play.settings.binds.on(Slot::Key(key)) else { continue };
        if play.osd.down.is_some_and(|(k, _)| k == key) {
            continue;
        }
        if let Some(control) = play.settings.keys.does(key) {
            keys.reset(control);
        }
        if desk.just_pressed(key) {
            let holds = tool.work(play);
            play.osd.down = Some((key, holds));
            if let Some(control) = holds {
                keys.press(control);
            }
        }
    }
}
