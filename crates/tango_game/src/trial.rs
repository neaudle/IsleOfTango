// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Trying things out from the menu's Playtest page, without it counting.
//!
//! The first thing tried puts the player's journey aside as the text of a
//! save, held in memory, and goes on with a copy that has no save folder.
//! Whatever is done to the copy, going back is the journey as it was left.
//!
//! What can be tried is a list of the same typed commands a mailbox playtest
//! uses (`harness/commands/`). To put another on the page, add a line to
//! `SHELVES`.

use crate::storage::Slot;
use crate::{Play, harness};
use bevy::math::Vec2;
use tango_core::game::Game;
use tango_core::island::{START, START_HEADING};

/// Things of one sort on the page: what is on the button, and the commands
/// it stands for, one after another between semicolons.
pub struct Shelf {
    pub name: &'static str,
    /// Changes how things are wherever the rover is, so the page stays open
    /// for the next one. The others take the rover somewhere.
    pub stays: bool,
    pub things: &'static [(&'static str, &'static str)],
}

pub const SHELVES: &[Shelf] = &[
    Shelf { name: "WORKSHOPS", stays: false, things: &[
        ("TEST YARD, EVERY PART", "yard"),
        ("DEPOT", "at 2582 2365 276; setup"),
    ] },
    Shelf { name: "HOUR", stays: true, things: &[
        ("06:00", "clock 6"), ("09:00", "clock 9"), ("12:00", "clock 12"), ("15:00", "clock 15"),
        ("18:00", "clock 18"), ("21:00", "clock 21"), ("00:00", "clock 0"),
    ] },
    Shelf { name: "SKY", stays: true, things: &[
        ("FAIR", "weather fair"), ("OVERCAST", "weather overcast"), ("DRIZZLE", "weather drizzle"),
        ("RAIN", "weather rain"), ("FOG", "weather fog"), ("ITS OWN", "weather auto"),
    ] },
    Shelf { name: "ROVER", stays: true, things: &[
        ("BATTERY 12%", "battery 12"), ("BATTERY FULL", "battery 100"), ("GENERATOR, LOW BATTERY", "kit generator; fuel 100; battery 12"), ("DRIVE AT 90 C", "heat 90"),
        ("CAKED IN MUD", "mud 1"), ("WASHED", "mud 0"), ("100 CREDIT", "credit 100"), ("KEEPSAKES", "keepsakes"),
    ] },
    Shelf { name: "MOTOR STRENGTH", stays: true, things: &[
        ("HALF", "motors 0.5"), ("STOCK, 1X", "motors 1"), ("1.5X", "motors 1.5"), ("2X", "motors 2"), ("3X", "motors 3"),
    ] },
    Shelf { name: "BELOW THE STEEPEST PART OF", stays: false, things: &[
        ("SADDLE ROAD", "climb Saddle Road"), ("SPRING TRACK", "climb Spring Track"), ("TARN TRACK", "climb Tarn Track"),
        ("NECK TRACK", "climb Neck Track"), ("GOAT TRACK", "climb Goat Track"),
    ] },
    Shelf { name: "LOADS", stays: false, things: &[
        ("CABBAGE FOR CHOMPY", "at 2596 2372 149; chomp cabbage"), ("PARCEL FOR CHOMPY", "at 2596 2372 149; chomp parcel"), ("RUBBER TRACKS, BY THE SOUND", "at 1080 1985.6 290; kit tracks"), ("WAGON, HITCHED", "wagon; wagon here"), ("WAGON TO BACK UP TO", "wagon"), ("FISH ABOARD", "run fish aboard"),
        ("FISH AT THE DOOR", "run fish aboard; run fish there"), ("JOB BOARD", "board"), ("EAST JOB BOARD", "board east"), ("STAVEWICK JOB BOARD", "board stavewick"), ("FIREWOOD FOR A COLD HOUSE", "wood runa 0; wood aboard"), ("PLANKS FOR THE DEPOT","run planks aboard; run planks there"),
    ] },
    Shelf { name: "PRESSURE WASHER", stays: false, things: &[
        ("A FILTHY HOUSE", "clock 12; wash"), ("THE OLD BUNKER", "clock 12; wash bunker"),
    ] },
    Shelf { name: "TOOL BIN", stays: false, things: &[
        ("THE BIN, AND A BOTTLE FOR IT", "at 2596 2372 149; bin"), ("A HOLE TO NAIL UP", "clock 12; hammer wall"), ("A BENT WHEEL", "at 2596 2372 149; hammer wheel"),
    ] },
    Shelf { name: "POWER WIRING", stays: true, things: &[
        ("WINCH ON THE CONVERTER", "winch front; feed winch converter"), ("CAMERA ON THE BATTERY", "feed camera battery"),
        ("LAMPS ON NOTHING", "feed lamps off"), ("AS THE DEPOT WIRES IT", "feed depot"),
    ] },
    Shelf { name: "PEOPLE", stays: false, things: &[
        ("FOOTBALL", "clock 15.2; football"), ("FULL PUB", "clock 21; pub"),
        ("LOST UMBRELLA", "umbrella Greta gone"), ("RUNAWAY CABBAGE", "cabbage Marit drop"),
        ("HAD ENOUGH OF YOU", "clock 12.5; provoke anybody"), ("BATHERS", "clock 18.6; spring warm"),
        ("TANGO TV, THE PART ABOARD", "telly dish"), ("TANGO TV, JUST BACK ON", "clock 11; telly on"),
        ("ENGINE UNDER A WINDOW", "clock 2; at 5425.8 2426.6 262; kit generator; engine full"),
    ] },
    Shelf { name: "ON THE MOVE", stays: false, things: &[
        ("FERRY DECK", "ferry"), ("FERRY SLIP", "ferry slip"), ("ISLAND TRUCK", "clock 12.2; truck"),
        ("SHEEP", "ewe"), ("WHALE", "whale"), ("DAMMED SPRING", "spring"), ("ROVER ON ITS SIDE", "tip"),
    ] },
];

/// The player's own game while something is being tried out.
struct Journey {
    text: String,
    saved: Option<f64>,
    pin: Option<Vec2>,
    minimap: bool,
}

pub struct Trial {
    /// None if it was the title screen that was up.
    journey: Option<Journey>,
    /// Where the journey is saved. Kept from the copy.
    pub slot: Option<Slot>,
    /// The copy as it was before the last thing that took the rover anywhere.
    before: String,
    /// That thing: its name and its commands, and whatever was changed since.
    last: Option<(String, String)>,
    since: Vec<String>,
    /// What the last command had to say for itself.
    pub word: String,
}

impl Trial {
    pub fn name(&self) -> Option<&str> {
        self.last.as_ref().map(|(name, _)| name.as_str())
    }

    pub fn from_title(&self) -> bool {
        self.journey.is_none()
    }
}

impl Play {
    /// Do one of the things on the page, in the copy, making that first if
    /// this is the first.
    pub fn try_out(&mut self, name: &str, line: &str, stays: bool) {
        let first = self.trial.is_none();
        if first && let Err(why) = self.put_aside() {
            self.storage_error = Some(format!("COULD NOT START A PLAYTEST: {why}"));
            return;
        }
        if stays {
            let word = run(self, line);
            let Some(trial) = &mut self.trial else { return };
            if word.is_ok() {
                trial.since.push(line.into());
            }
            trial.word = word.unwrap_or_else(|why| why);
            return;
        }
        let before = self.game.save();
        self.clear_view();
        match run(self, line) {
            Ok(word) => {
                let Some(trial) = &mut self.trial else { return };
                trial.before = before;
                trial.last = Some((name.into(), line.into()));
                trial.since.clear();
                trial.word = word;
                self.take_wheel();
                let kept = if first { "\nYour journey is kept as it was. The menu takes you back." } else { "" };
                self.say(format!("PLAYTEST  \u{b7}  {name}{kept}"));
            }
            Err(why) => {
                // Half done is no use to anybody.
                self.wind_back(&before);
                if let Some(trial) = &mut self.trial {
                    trial.word = format!("{name}: {why}");
                }
            }
        }
    }

    /// The last of them again, from the same start and with the same changes.
    pub fn try_again(&mut self) {
        let Some(trial) = &self.trial else { return };
        let Some((name, line)) = trial.last.clone() else {
            return self.say("NOTHING TRIED YET TO GO BACK TO");
        };
        let (before, since) = (trial.before.clone(), trial.since.clone());
        self.wind_back(&before);
        self.try_out(&name, &line, false);
        for line in since {
            self.try_out("", &line, true);
        }
    }

    /// Back to the player's own journey, or to the title screen.
    pub fn end_trial(&mut self) {
        let Some(trial) = self.trial.take() else { return };
        let Some(journey) = trial.journey else {
            self.slot = trial.slot;
            return self.open_title();
        };
        match self.read_back(&journey.text) {
            Ok(game) => {
                self.replace(game, trial.slot);
                (self.saved, self.pin, self.minimap) = (journey.saved, journey.pin, journey.minimap);
                self.say("BACK ON YOUR JOURNEY");
            }
            Err(why) => {
                self.storage_error = Some(format!("COULD NOT GO BACK: {why}"));
                self.trial = Some(Trial { journey: Some(journey), ..trial });
            }
        }
    }

    fn put_aside(&mut self) -> Result<(), String> {
        self.finish_save(true);
        let text = self.game.save();
        let mut copy = if self.title { Game::in_world(self.game.world.clone(), START, START_HEADING) } else { self.read_back(&text)? };
        // A bare frame cannot be driven round anything.
        if !copy.kit.wanting().is_empty() {
            copy.strip_kit();
        }
        let journey = (!self.title).then_some(Journey { text, saved: self.saved, pin: self.pin, minimap: self.minimap });
        let slot = self.slot.take();
        let before = copy.save();
        self.replace(copy, None);
        self.trial = Some(Trial { journey, slot, before, last: None, since: Vec::new(), word: String::new() });
        self.show_page();
        Ok(())
    }

    /// The copy as it was at some moment, still a copy.
    fn wind_back(&mut self, text: &str) {
        let trial = self.trial.take();
        // A sky somebody asked for is not in a save.
        let sky = self.game.weather.forced;
        match self.read_back(text) {
            Ok(mut game) => {
                game.force_sky(sky);
                self.replace(game, None);
            }
            Err(why) => self.storage_error = Some(format!("COULD NOT GO BACK: {why}")),
        }
        self.trial = trial;
        self.show_page();
    }

    fn read_back(&self, text: &str) -> Result<Game, String> {
        let mut game = Game::in_world(self.game.world.clone(), START, START_HEADING);
        game.load(text)?;
        Ok(game)
    }

    fn show_page(&mut self) {
        self.panel = crate::Panel::Menu;
        self.page = crate::Page::Playtest;
        self.paused = true;
    }

    /// Nothing open or held over from whatever was being done before.
    fn clear_view(&mut self) {
        self.hang_up();
        self.cam = crate::CamMode::Chase;
        self.last_speed = None;
        (self.look, self.shot, self.cruise, self.driver, self.acting) = (None, None, None, None, None);
        self.pin = None;
        self.mouse_arm = false;
        self.held = Default::default();
    }

    fn take_wheel(&mut self) {
        self.panel = crate::Panel::None;
        self.page = crate::Page::Top;
        self.paused = false;
    }
}

/// The commands one after another, stopping at the first that will not do.
fn run(play: &mut Play, line: &str) -> Result<String, String> {
    let mut word = String::new();
    for command in line.split(';') {
        word = harness::command(play, command.trim())?.0;
    }
    Ok(word)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::{Exit, Page};
    use crate::{CamMode, Panel};
    use tango_core::kit::Fitting;

    #[test]
    fn everything_on_the_page_can_be_tried_and_none_of_it_reaches_the_journey() {
        let mut play = Play::fresh(42);
        play.game.stores.credit = 7;
        play.saved = Some(play.game.clock);
        let (at, before) = (play.game.rover.pos, play.game.save());
        for shelf in SHELVES {
            for (name, line) in shelf.things {
                play.try_out(name, line, shelf.stays);
                let trial = play.trial.as_ref().unwrap();
                assert!(play.storage_error.is_none(), "{name}");
                if shelf.stays {
                    assert_eq!(trial.since.last().map(String::as_str), Some(*line), "{name}: {}", trial.word);
                } else {
                    assert_eq!(trial.name(), Some(*name), "{}", trial.word);
                    assert!(play.panel == Panel::None && !play.paused && play.cam == CamMode::Chase);
                }
            }
        }
        assert!(play.slot.is_none() && !play.save());
        play.end_trial();
        assert!(play.trial.is_none() && !play.unsaved());
        assert_eq!((play.game.rover.pos, play.game.stores.credit), (at, 7));
        // As it would have come back from its own save.
        let mut same = Play::fresh(42);
        same.game.load(&before).unwrap();
        assert!(play.game.save() == same.game.save(), "the journey came back changed");
    }

    #[test]
    fn a_situation_starts_over_with_the_build_the_hour_and_the_sky_it_had() {
        let mut play = Play::fresh(42);
        play.try_out("YARD", "yard", false);
        assert!(play.bench.is_some());
        play.game.fit(Fitting::Axle);
        play.try_out("FOG", "weather fog", true);
        play.try_out("NECK TRACK", "climb Neck Track", false);
        let start = play.game.rover.pos;
        play.try_out("21:00", "clock 21", true);
        play.try_out("BATTERY", "battery 12", true);
        play.game.place_rover(START, 0.0);
        play.game.clock += 3600.0;
        play.game.rover.battery_wh = 0.0;
        // The key that loads a save, on a journey.
        play.load();
        assert!(play.game.rover.pos.distance(start) < 0.05);
        assert_eq!((play.game.minute_of_day() / 60.0).round(), 21.0);
        assert!(play.game.kit.has(Fitting::Axle) && play.game.weather.forced.is_some());
        assert!(play.game.rover.battery_wh > 1.0);
        assert_eq!(play.trial.as_ref().unwrap().name(), Some("NECK TRACK"));
        assert!(play.panel == Panel::None && !play.paused);
    }

    #[test]
    fn what_will_not_go_says_so_and_changes_nothing() {
        let mut play = Play::fresh(42);
        let charge = play.game.rover.battery_wh;
        play.try_out("NONSENSE", "battery 40; frobnicate", false);
        let trial = play.trial.as_ref().unwrap();
        assert!(trial.word.contains("frobnicate") && trial.name().is_none());
        assert!(matches!(play.page, Page::Playtest) && play.panel == Panel::Menu);
        assert!((play.game.rover.battery_wh - charge).abs() < 0.1);
    }

    #[test]
    fn leaving_a_playtest_asks_about_the_journey_and_saves_that() {
        let dir = std::env::temp_dir().join(format!("tango-trial-{}", std::process::id()));
        let mut play = Play::fresh(42);
        play.slot = Some(Slot::new(dir.clone()));
        assert!(play.save());
        let saved = std::fs::read(dir.join("save.json")).unwrap();
        play.game.clock += 60.0;
        let clock = play.game.clock;
        play.try_out("RAIN", "weather rain", true);
        play.try_out("WHALE", "whale", false);
        play.quicksave();
        play.finish_save(true);
        assert!(std::fs::read(dir.join("save.json")).unwrap() == saved);
        // Settings are the player's, wherever they are changed.
        play.set(crate::settings::Settings { playtest: true, ..play.settings });
        assert!(crate::settings::Settings::read(&Slot::new(dir.clone())).playtest);
        play.depart(Exit::Quit);
        assert!(play.trial.is_none() && !play.quit && matches!(play.page, Page::Leaving(Exit::Quit)));
        assert_eq!(play.game.clock, clock);
        assert!(play.save());
        // From the title there is no journey to go back to, only the title.
        play.open_title();
        play.try_out("WHALE", "whale", false);
        assert!(!play.title && play.trial.as_ref().unwrap().from_title());
        play.end_trial();
        assert!(play.title && play.saved == Some(clock) && play.slot.is_some());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
