// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The main menu, which is also what Escape brings up: a small terminal over
//! the island itself. This is what is on it and what the hands do to it.
//! `glass` draws it, and `shelf` is where the islands are.

pub mod glass;
mod debug;
use debug::{Action, Panel};
use crate::camera::Rig;

use crate::binds::{Act, Binds, Given, Press};
use crate::pad::{Btn, Family, Pad};
use crate::shelf::{Kept, Next, Shelf};
use crate::{CamMode, Play};
use bevy::prelude::*;

pub use glass::plugin;

#[derive(Clone, PartialEq, Default, Debug)]
enum Page {
    #[default]
    Front,
    Islands,
    /// One of the kept ones.
    Island(String),
    /// Before it is thrown away.
    Sure(String),
    Unsaved(Next),
    Controls,
    Debug(Panel),
}

#[derive(Clone, PartialEq, Debug)]
enum Do {
    /// Back to the island, by this camera or as it was.
    Play(Option<CamMode>),
    Go(Page),
    Test(Action),
    CentreRing,
    Scale,
    Shadows,
    Hints,
    /// Listen for what is to do this from now on.
    Bind(Act),
    /// Every key back to what it came as.
    Standard,
    Leave(Next),
    QuitUnsaved,
    Delete(String),
}

#[derive(Clone, PartialEq, Debug)]
struct Row {
    label: String,
    /// At the other end of the line, for looking at.
    aside: String,
    does: Do,
}

impl Row {
    fn new(label: impl Into<String>, does: Do) -> Self {
        Self { label: label.into(), aside: String::new(), does }
    }
}

/// This remains the source for every save while a test is running.
pub(crate) struct Original {
    pub game: crate::Game,
    pub session: crate::save::Session,
    title: bool,
}

#[derive(Default)]
pub struct Menu {
    /// The game has just been started and nobody has begun to play yet.
    pub title: bool,
    pub(crate) original: Option<Box<Original>>,
    catalog: debug::Catalog,
    pub save_failed: bool,
    pub far_shadows: bool,
    pub scale: crate::resolution::Scale,
    pub centre_ring: bool,
    /// The player would rather not be told which button does what (`hints.rs`).
    pub no_hints: bool,
    pub binds: Binds,
    /// Whose letters are on the controller.
    pub family: Family,
    /// The next press is what will do this.
    listening: Option<Act>,
    /// The mouse button went down on the menu, and has not come up yet.
    pressed: bool,
    page: Page,
    /// Which row is lit.
    at: usize,
    top: usize,
    /// Where islands are kept. None for a passing visit or a named file.
    shelf: Option<Shelf>,
    /// The one that is open, by its name on the shelf.
    name: String,
    /// It has never been put on the shelf.
    new: bool,
    has_islands: bool,
    kept: Vec<Kept>,
    note: String,
    /// Asked for, to be done when the frame is over.
    pub leave: Option<Next>,
    quit_unsaved: bool,
    /// The hands were last on a controller.
    by_pad: bool,
    /// The left stick is being held up or down.
    pushed: bool,
    /// Where the panel is in the window and how big a dot of it is.
    place: Option<(Vec2, f32)>,
}

const CHOOSE: &str = "CHOOSE ONE TO CHANGE IT";

fn day(clock: f64) -> String {
    let minute = clock as u64 / 60;
    format!("DAY {} {:02}:{:02}", minute / 1440, minute / 60 % 24, minute % 60)
}

pub struct Hands<'a> {
    /// Escape or Menu.
    pub esc: bool,
    pub keys: &'a ButtonInput<KeyCode>,
    pub mouse: &'a ButtonInput<MouseButton>,
    pub pad: &'a Pad,
    /// The mouse was moved this frame.
    pub moved: bool,
    pub scroll: f32,
    /// In logical pixels from the top left of the window.
    pub cursor: Option<Vec2>,
}

impl Menu {
    /// Put an island from the shelf under it.
    pub fn set_up(&mut self, shelf: Shelf, path: &str, new: bool, title: bool, trouble: Option<String>) {
        self.far_shadows = shelf.far_shadows();
        self.scale = shelf.scale();
        self.centre_ring = shelf.centre_ring();
        self.no_hints = shelf.no_hints();
        self.binds = shelf.controls();
        self.shelf = Some(shelf);
        self.name = std::path::Path::new(path).file_stem().and_then(|n| n.to_str()).unwrap_or_default().into();
        self.new = new;
        self.title = title;
        self.unfold();
        self.note = trouble.unwrap_or_default();
    }

    pub fn say(&mut self, note: &str) {
        self.note = note.into();
    }

    /// Up it comes, on its first page.
    pub fn unfold(&mut self) {
        self.go(Page::Front);
    }

    /// The island is not to be saved as it stands: nobody has played on it
    /// since it opened, or it is being thrown away.
    pub fn untouched(&self) -> bool {
        self.original.as_deref().map_or(self.title, |original| original.title) || self.leave == Some(Next::Discard) || self.quit_unsaved
    }

    pub fn failed_to_leave(&mut self) {
        self.save_failed = true;
        if let Some(next) = self.leave.take() {
            self.pressed = false;
            self.go(Page::Unsaved(next));
        }
    }

    pub fn saved(&mut self) {
        if matches!(self.page, Page::Unsaved(_)) && self.leave.is_none() {
            self.unfold();
            self.say("ISLAND SAVED");
        }
    }

    /// It is waiting for a key or a button to give out.
    pub fn listening(&self) -> bool {
        self.listening.is_some()
    }

    fn set_binds(&mut self, binds: Binds, note: &str) {
        self.binds = binds;
        self.say(note);
        if let Some(shelf) = &self.shelf
            && let Err(why) = shelf.set_controls(&binds)
        {
            eprintln!("Cannot remember controls: {why}");
            self.say("SETTING NOT SAVED");
        }
    }

    fn bind(&mut self, act: Act, press: Press) {
        self.by_pad = matches!(press, Press::Pad(_));
        let mut binds = self.binds;
        let note = match binds.give(act, press) {
            Given::Done => CHOOSE.into(),
            Given::Swapped(other) => format!("SWAPPED WITH {}", other.what()),
            Given::Without(other) => format!("{} HAS NONE NOW", other.what()),
            Given::Fixed => return self.say("THAT ONE IS SPOKEN FOR"),
        };
        self.set_binds(binds, &note);
    }

    fn go(&mut self, page: Page) {
        self.listening = None;
        self.note = if page == Page::Controls { CHOOSE.into() } else { String::new() };
        // Checking every checkpoint is only necessary on the island list.
        match page {
            Page::Front => self.has_islands = self.shelf.as_ref().is_some_and(Shelf::has_islands),
            Page::Islands => self.kept = self.shelf.as_ref().map(Shelf::kept).unwrap_or_default(),
            _ => {}
        }
        let back = self.up().as_ref() == Some(&page);
        let from = std::mem::replace(&mut self.page, page);
        // Back up a page, the row that led down is lit.
        self.top = 0;
        self.at = self.rows().iter().position(|r| back && r.does == Do::Go(from.clone())).unwrap_or(0);
    }

    fn up(&self) -> Option<Page> {
        match &self.page {
            Page::Front => None,
            Page::Debug(Panel::Home) => Some(Page::Front),
            Page::Debug(Panel::Upgrade(_)) => Some(Page::Debug(Panel::Upgrades)),
            Page::Debug(_) => Some(Page::Debug(Panel::Home)),
            Page::Islands | Page::Controls | Page::Unsaved(_) => Some(Page::Front),
            Page::Island(_) => Some(Page::Islands),
            Page::Sure(name) => Some(Page::Island(name.clone())),
        }
    }

    fn rows(&self) -> Vec<Row> {
        let mut rows = Vec::new();
        match &self.page {
            Page::Front => {
                if self.title && (self.new || self.shelf.is_none()) {
                    rows.push(Row::new("TAKE THE WHEEL", Do::Play(Some(CamMode::Chase))));
                    rows.push(Row::new("WATCH THE ISLAND", Do::Play(Some(CamMode::Cinema))));
                } else {
                    rows.push(Row::new("CONTINUE", Do::Play(None)));
                }
                if self.shelf.is_some() {
                    if self.has_islands {
                        rows.push(Row::new("ISLANDS", Do::Go(Page::Islands)));
                    }
                    if !(self.title && self.new) {
                        rows.push(Row::new("NEW ISLAND", Do::Leave(Next::New)));
                    }
                }
                rows.push(Row::new("CONTROLS", Do::Go(Page::Controls)));
                let mut ring = Row::new("CENTER RING", Do::CentreRing);
                ring.aside = if self.centre_ring { "ON" } else { "OFF" }.into();
                rows.push(ring);
                let mut hints = Row::new("HINTS", Do::Hints);
                hints.aside = if self.no_hints { "OFF" } else { "ON" }.into();
                rows.push(hints);
                let mut scale = Row::new("RENDER SCALE", Do::Scale);
                scale.aside = self.scale.label().into();
                rows.push(scale);
                let mut shadows = Row::new("SUN SHADOWS", Do::Shadows);
                shadows.aside = if self.far_shadows { "FAR" } else { "NEAR" }.into();
                rows.push(shadows);
                let mut debug = Row::new("DEBUG MENU", Do::Go(Page::Debug(Panel::Home)));
                let key = self.binds.first(Act::DebugMenu, self.by_pad, self.family);
                if key != "NOTHING" { debug.aside = key; }
                rows.push(debug);
                rows.push(Row::new("QUIT", Do::Leave(Next::Quit)));
            }
            Page::Debug(panel) => rows = self.tools(*panel),
            Page::Islands => {
                for k in &self.kept {
                    let mut row = Row::new(k.name.to_uppercase(), Do::Go(Page::Island(k.name.clone())));
                    row.aside = match k.clock {
                        _ if k.name == self.name => "YOU ARE HERE".into(),
                        Some(clock) => day(clock),
                        None => "WILL NOT OPEN".into(),
                    };
                    rows.push(row);
                }
            }
            Page::Island(name) => {
                let here = *name == self.name;
                if here {
                    rows.push(Row::new("CONTINUE", Do::Play(None)));
                } else if self.kept.iter().any(|k| k.name == *name && k.clock.is_some()) {
                    rows.push(Row::new("GO THERE", Do::Leave(Next::Open(name.clone()))));
                }
                rows.push(Row::new("DELETE", Do::Go(Page::Sure(name.clone()))));
            }
            Page::Unsaved(next) => {
                let retry = match next {
                    Next::Quit => "SAVE AND QUIT",
                    Next::New => "SAVE AND START NEW ISLAND",
                    Next::Open(_) => "SAVE AND SWITCH ISLANDS",
                    Next::Discard => unreachable!(),
                };
                rows.push(Row::new(retry, Do::Leave(next.clone())));
                rows.push(Row::new("QUIT WITHOUT SAVING", Do::QuitUnsaved));
            }
            Page::Sure(name) => {
                rows.push(Row::new("KEEP IT", Do::Go(Page::Island(name.clone()))));
                rows.push(Row::new("DELETE IT", Do::Delete(name.clone())));
            }
            Page::Controls => {
                for act in Act::ALL {
                    let mut row = Row::new(act.what(), Do::Bind(*act));
                    let both = self.binds.both(*act, self.by_pad, self.family);
                    row.aside = if self.listening == Some(*act) {
                        "PRESS IT NOW".into()
                    } else if row.label.len() + both.len() < glass::LETTERS {
                        both
                    } else {
                        self.binds.first(*act, self.by_pad, self.family)
                    };
                    rows.push(row);
                }
                if self.binds != Binds::default() {
                    rows.push(Row::new("STANDARD CONTROLS", Do::Standard));
                }
            }
        }
        if let Some(up) = self.up().filter(|_| !matches!(self.page, Page::Sure(_))) {
            rows.push(Row::new("BACK", Do::Go(up)));
        }
        rows
    }

    /// What is under the title on this page.
    fn heading(&self, clock: f64) -> String {
        match &self.page {
            Page::Debug(Panel::Home) => format!("DEBUG MENU   {}", day(clock)),
            Page::Debug(panel) => panel.heading(),
            Page::Front if self.original.is_some() => "TEST COPY - NOT SAVED".into(),
            Page::Front if self.name.is_empty() => day(clock),
            Page::Front => format!("{}  {}", self.name.to_uppercase(), day(clock)),
            Page::Islands => "ISLANDS".into(),
            Page::Island(name) => name.to_uppercase(),
            Page::Unsaved(_) => "UNSAVED PROGRESS".into(),
            Page::Sure(name) => format!("{} WILL BE GONE FOR GOOD", name.to_uppercase()),
            Page::Controls => format!("CONTROLS. {} FOR THIS MENU", self.way_out()),
        }
    }

    /// The one that always comes back here.
    fn way_out(&self) -> &'static str {
        if self.by_pad { Btn::Menu.name(self.family) } else { "ESC" }
    }

    fn leave(&mut self, next: Next) {
        if let (Next::Open(name), Some(shelf)) = (&next, &self.shelf)
            && shelf.in_use(name)
        {
            self.note = "OPEN IN ANOTHER WINDOW".into();
            return;
        }
        self.leave = Some(next);
    }

    fn delete(&mut self, name: &str) {
        if name == self.name {
            return self.leave(Next::Discard);
        }
        let gone = self.shelf.as_ref().map(|s| s.delete(name));
        self.go(Page::Islands);
        if let Some(Err(why)) = gone {
            eprintln!("Cannot delete island {name}: {why}");
            self.note = "IT COULD NOT BE DELETED".into();
        }
        if self.kept.is_empty() {
            self.go(Page::Front);
        }
    }
}

/// A frame of the menu. True if Escape has put it away, and the island has
/// the rest of the frame.
pub fn hands(play: &mut Play, rig: &mut Rig, h: Hands) -> bool {
    use KeyCode::*;
    let m = &mut play.menu;
    if m.leave.is_some() {
        return false;
    }
    if let Some(act) = m.listening {
        let press = Press::just(h.keys, h.mouse, h.pad);
        if h.esc || press.is_some() {
            m.listening = None;
            match press.filter(|_| !h.esc) {
                Some(press) => m.bind(act, press),
                None => m.say(CHOOSE),
            }
        }
        return false;
    }
    if m.page == Page::Front && h.keys.just_pressed(F2)
        && m.binds.first(Act::DebugMenu, false, m.family) == "F2"
    {
        m.debug(&play.game);
        return false;
    }
    let stick = h.pad.walk().y;
    let push = if stick.abs() > 0.5 && !m.pushed { stick.signum() as i32 } else { 0 };
    m.pushed = stick.abs() > 0.3;
    let with_pad = push != 0 || h.esc &&!h.keys.just_pressed(Escape) || [Btn::Up, Btn::Down, Btn::A, Btn::B].iter().any(|b| h.pad.tapped(*b));
    let with_keys = h.moved || h.keys.get_just_pressed().next().is_some();
    m.by_pad = with_pad || m.by_pad && !with_keys;

    let rows = m.rows();
    let down = i32::from(h.keys.any_just_pressed([ArrowDown, KeyS]) || h.pad.tapped(Btn::Down) || h.scroll < 0.0);
    let up = i32::from(h.keys.any_just_pressed([ArrowUp, KeyW]) || h.pad.tapped(Btn::Up) || h.scroll > 0.0);
    m.at = (m.at as i32 + down - up + push).rem_euclid(rows.len() as i32) as usize;
    let debug = matches!(m.page, Page::Debug(_));
    if debug {
        let count = m.grid().1;
        let end = rows.len() - 1;
        if h.keys.just_pressed(PageUp) { m.at = m.at.saturating_sub(count); }
        if h.keys.just_pressed(PageDown) { m.at = (m.at + count).min(end); }
        if h.keys.just_pressed(Home) { m.at = 0; }
        if h.keys.just_pressed(End) { m.at = end; }
        // Hover must never scroll the row away before the click lands.
        if rows.len() > count && h.scroll != 0. {
            m.top = m.top.saturating_add_signed(if h.scroll > 0. { -1 } else { 1 }).min(rows.len() - count);
            m.at = m.at.clamp(m.top, m.top + count - 1);
        } else {
            m.top = m.top.min(m.at).max((m.at + 1).saturating_sub(count));
        }
    }
    let under = h.cursor.zip(m.place).and_then(|(at, (corner, dot))| m.row_at((at - corner) / dot));
    if (h.moved || debug && h.scroll != 0.) && let Some(row) = under {
        m.at = row;
    }

    if h.esc || h.pad.tapped(Btn::B) || debug && h.mouse.just_pressed(MouseButton::Right) {
        match m.up() {
            Some(page) => m.go(page),
            // B does something else at the wheel, so it never leaves here.
            None if h.esc => {
                begin(play, None);
                return true;
            }
            None => {}
        }
        return false;
    }
    // As the button comes up, or the same click would set Chompy to work.
    // One that has just been given out went down before this, and is no choice.
    m.pressed |= h.mouse.just_pressed(MouseButton::Left);
    let up = h.mouse.just_released(MouseButton::Left) && std::mem::take(&mut m.pressed);
    let clicked = under.filter(|_| up);
    let chosen = clicked.or((h.keys.any_just_pressed([Enter, NumpadEnter, Space]) || h.pad.tapped(Btn::A)).then_some(m.at));
    match chosen.and_then(|k| rows.into_iter().nth(k)).map(|r| r.does) {
        Some(Do::Play(cam)) => begin(play, cam),
        Some(Do::CentreRing) => {
            m.centre_ring = !m.centre_ring;
            if let Some(shelf) = &m.shelf
                && let Err(why) = shelf.set_centre_ring(m.centre_ring)
            {
                eprintln!("Cannot remember center ring: {why}");
                m.say("SETTING NOT SAVED");
            }
        }
        Some(Do::Shadows) => {
            m.far_shadows = !m.far_shadows;
            if let Some(shelf) = &m.shelf
                && let Err(why) = shelf.set_far_shadows(m.far_shadows)
            {
                eprintln!("Cannot remember shadow range: {why}");
                m.say("SETTING NOT SAVED");
            }
        }
        Some(Do::Scale) => {
            m.scale = m.scale.next();
            if let Some(shelf) = &m.shelf
                && let Err(why) = shelf.set_scale(m.scale)
            {
                eprintln!("Cannot remember render scale: {why}");
                m.say("SETTING NOT SAVED");
            }
        }
        Some(Do::Hints) => {
            m.no_hints = !m.no_hints;
            if let Some(shelf) = &m.shelf
                && let Err(why) = shelf.set_no_hints(m.no_hints)
            {
                eprintln!("Cannot remember hints: {why}");
                m.say("SETTING NOT SAVED");
            }
        }
        Some(Do::Bind(act)) => {
            m.listening = Some(act);
            let note = format!("{} LEAVES IT AS IT IS", m.way_out());
            m.say(&note);
        }
        Some(Do::Standard) => m.set_binds(Binds::default(), "ALL AS THEY CAME"),
        Some(Do::Go(Page::Debug(Panel::Home))) if m.page == Page::Front => m.debug(&play.game),
        Some(Do::Test(action)) => debug::run(play, rig, action),
        Some(Do::Go(page)) => m.go(page),
        Some(Do::Leave(next)) => m.leave(next),
        Some(Do::QuitUnsaved) => {
            m.quit_unsaved = true;
            m.leave(Next::Quit);
        }
        Some(Do::Delete(name)) => m.delete(&name),
        None => {}
    }
    false
}

/// Away with it, and on with the island.
fn begin(play: &mut Play, cam: Option<CamMode>) {
    play.menu.title = false;
    play.menu.unfold();
    play.paused = false;
    if let Some(cam) = cam
        && (cam == CamMode::Cinema) != (play.cam == CamMode::Cinema)
    {
        play.toggle_cinema();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tap(play: &mut Play, key: KeyCode) -> bool {
        let mut keys = ButtonInput::default();
        keys.press(key);
        hands(play, &mut Rig::behind(&play.game.rover), Hands { esc: key == KeyCode::Escape, keys: &keys, mouse: &default(), pad: &default(), moved: false, scroll: 0.0, cursor: None })
    }

    fn lit(play: &Play) -> String {
        play.menu.rows()[play.menu.at].label.clone()
    }

    fn choose(play: &mut Play, label: &str) {
        for _ in 0..play.menu.rows().len() {
            if lit(play) == label {
                tap(play, KeyCode::Enter);
                return;
            }
            tap(play, KeyCode::ArrowDown);
        }
        panic!("no {label} in {:?}", play.menu.rows());
    }

    #[test]
    fn a_whole_visit_by_keyboard() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../target/menu-{}", std::process::id()));
        let shelf = Shelf::at(folder.clone()).unwrap();
        let mut play = Play::fresh();
        play.toggle_cinema();
        let opened = shelf.open(None, false).unwrap();
        play.menu.set_up(shelf.clone(), &opened.slot.path, true, true, None);
        assert!(play.menu_up() && !play.paused && play.menu.untouched(), "a new island goes on behind the title");
        assert!(!play.menu.centre_ring);
        choose(&mut play, "CENTER RING");
        assert!(play.menu.centre_ring && shelf.centre_ring() && play.menu.untouched());
        choose(&mut play, "HINTS");
        assert!(play.menu.no_hints && shelf.no_hints());
        choose(&mut play, "HINTS");
        assert!(!play.menu.no_hints && !shelf.no_hints());
        choose(&mut play, "SUN SHADOWS");
        assert!(play.menu.far_shadows && shelf.far_shadows());
        choose(&mut play, "SUN SHADOWS");
        assert!(!play.menu.far_shadows && !shelf.far_shadows());
        for label in ["NATIVE", "75%", "50%", "AUTO"] {
            choose(&mut play, "RENDER SCALE");
            assert_eq!(play.menu.scale.label(), label);
            assert_eq!(play.menu.scale, shelf.scale());
        }
        choose(&mut play, "TAKE THE WHEEL");
        assert!(!play.menu_up() && play.cam == CamMode::Chase && !play.menu.untouched());

        // Two on the shelf. This one is open, the other can be gone to or thrown away.
        let rig = crate::camera::Rig::behind(&play.game.rover);
        crate::save::now(&play, &rig, &opened.slot.path).unwrap();
        let other = shelf.open(None, true).unwrap();
        crate::save::now(&play, &rig, &other.slot.path).unwrap();
        // A day later the new checkpoint loses its last byte, but the camera time survives.
        let path = std::path::Path::new(&other.slot.path);
        std::fs::rename(path, crate::save::previous(path)).unwrap();
        let earlier = day(play.game.clock);
        play.game.clock += 86_400.0;
        crate::save::now(&play, &rig, &other.slot.path).unwrap();
        let file = std::fs::File::options().write(true).open(path).unwrap();
        file.set_len(file.metadata().unwrap().len() - 1).unwrap();
        drop(file);
        let name = path.file_stem().unwrap().to_str().unwrap().to_owned();
        play.paused = true;
        play.menu.unfold();
        assert!(play.menu.centre_ring);
        choose(&mut play, "CENTER RING");
        assert!(!play.menu.centre_ring && !shelf.centre_ring());
        choose(&mut play, "ISLANDS");
        assert_eq!(play.menu.at, 0, "a new page starts at the top");
        let row = play.menu.rows().into_iter().find(|r| r.label == name.to_uppercase()).unwrap();
        assert_eq!(row.aside, earlier);
        choose(&mut play, &name.to_uppercase());
        choose(&mut play, "GO THERE");
        assert!(play.menu.leave.is_none() && !play.menu.note.is_empty(), "somebody else has it open");
        drop(other);
        choose(&mut play, "DELETE");
        assert_eq!(lit(&play), "KEEP IT", "a second press by accident is harmless");
        choose(&mut play, "KEEP IT");
        choose(&mut play, "GO THERE");
        assert_eq!(play.menu.leave.take(), Some(Next::Open(name.clone())));
        choose(&mut play, "DELETE");
        choose(&mut play, "DELETE IT");
        assert_eq!(shelf.kept().len(), 1);

        // Escape goes up a page, then back to the island.
        assert!(!tap(&mut play, KeyCode::Escape) && play.paused);
        assert!(tap(&mut play, KeyCode::Escape) && !play.paused);

        // The one that is open is only thrown away once the game has let go.
        play.paused = true;
        for label in ["ISLANDS", &play.menu.name.to_uppercase(), "DELETE", "DELETE IT"] {
            choose(&mut play, label);
        }
        assert!(play.menu.leave == Some(Next::Discard) && play.menu.untouched() && shelf.kept().len() == 1);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_key_is_given_out_and_remembered() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../target/binds-{}", std::process::id()));
        let shelf = Shelf::at(folder.clone()).unwrap();
        let mut play = Play::fresh();
        play.menu.set_up(shelf.clone(), "Eider.save", false, false, None);
        play.paused = true;
        choose(&mut play, "CONTROLS");
        let shown = |play: &Play, act: Act| play.menu.rows().into_iter().find(|r| r.does == Do::Bind(act)).unwrap().aside;
        choose(&mut play, "HANDBRAKE");
        assert!(play.menu.listening() && shown(&play, Act::Handbrake) == "PRESS IT NOW");
        // Escape is a change of mind, and leaves the page up.
        assert!(!tap(&mut play, KeyCode::Escape) && !play.menu.listening());
        assert_eq!((shown(&play, Act::Handbrake).as_str(), &play.menu.page), ("SPACE", &Page::Controls));

        // Even a key the menu itself goes by is only written down.
        choose(&mut play, "HANDBRAKE");
        let at = play.menu.at;
        tap(&mut play, KeyCode::KeyH);
        assert_eq!([Act::Handbrake, Act::Lamps].map(|act| shown(&play, act)), ["H", "SPACE"]);
        assert!(play.menu.at == at && play.menu.note.contains("HEADLAMPS"), "{}", play.menu.note);
        assert_eq!(shelf.controls(), play.menu.binds);

        // The button that is given out comes up again over the row, which is not a choice.
        choose(&mut play, "HEADLAMPS");
        play.menu.place = Some((Vec2::ZERO, 1.0));
        let cursor = Some(play.menu.middle(play.menu.at));
        let mut mouse = ButtonInput::default();
        mouse.press(MouseButton::Left);
        for _ in 0..2 {
            let mut rig = Rig::behind(&play.game.rover);
            hands(&mut play, &mut rig, Hands { esc: false, keys: &default(), mouse: &mouse, pad: &default(), moved: false, scroll: 0.0, cursor });
            mouse.clear();
            mouse.release(MouseButton::Left);
        }
        assert!(shown(&play, Act::Lamps) == "CLICK" && !play.menu.listening());

        choose(&mut play, "STANDARD CONTROLS");
        assert!(shelf.controls() == Binds::default() && lit(&play) == "BACK");
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn debug_follow_by_mouse() {
        let mut play = Play::fresh();
        play.paused = true;
        let mut rig = Rig::behind(&play.game.rover);
        let corner = Vec2::new(16., 32.);
        play.menu.place = Some((corner, 2.));
        for label in ["DEBUG MENU", "FOLLOW A RESIDENT", "GRETA"] {
            let k = play.menu.rows().iter().position(|row| row.label == label).unwrap();
            let cursor = Some(corner + play.menu.middle(k) * 2.);
            let mut mouse = ButtonInput::default();
            for down in [true, false] {
                if down { mouse.press(MouseButton::Left); } else { mouse.release(MouseButton::Left); }
                hands(&mut play, &mut rig, Hands {
                    esc: false, keys: &default(), mouse: &mouse, pad: &default(), moved: down, scroll: 0., cursor,
                });
                mouse.clear();
            }
        }
        assert!(!play.menu_up() && play.cam == CamMode::Cinema);
        assert!(play.cinema.unwrap().pinned);
    }

    #[test]
    fn a_click_chooses_what_it_is_on() {
        let mut play = Play::fresh();
        play.paused = true;
        play.menu.place = Some((Vec2::new(30.0, 40.0), 3.0));
        let rows = play.menu.rows();
        let k = rows.iter().position(|r| r.does == Do::Leave(Next::Quit)).unwrap();
        let mut mouse = ButtonInput::default();
        mouse.press(MouseButton::Left);
        let at = |play: &Play, k| Vec2::new(30.0, 40.0) + play.menu.middle(k) * 3.0;
        let cursor = Some(at(&play, k));
        let mut click = |mouse: &ButtonInput<MouseButton>| {
            let mut rig = Rig::behind(&play.game.rover);
            hands(&mut play, &mut rig, Hands { esc: false, keys: &default(), mouse, pad: &default(), moved: true, scroll: 0.0, cursor });
            (play.menu.at, play.menu.leave.clone())
        };
        assert_eq!(click(&mouse), (k, None), "not until it comes up");
        mouse.release(MouseButton::Left);
        assert_eq!(click(&mouse), (k, Some(Next::Quit)));
    }

    #[test]
    fn debug_scroll_and_park() {
        let mut play = Play::fresh();
        play.paused = true;
        tap(&mut play, KeyCode::F2);
        choose(&mut play, "MOVE ROVER TO A PLACE");
        let mut rig = Rig::behind(&play.game.rover);
        play.menu.place = Some((Vec2::ZERO, 1.));
        let bottom = play.menu.middle(play.menu.grid().1 - 1);
        for scroll in [-1., 0.] {
            hands(&mut play, &mut rig, Hands {
                esc: false, keys: &default(), mouse: &default(), pad: &default(), moved: true, scroll, cursor: Some(bottom),
            });
            assert_eq!(play.menu.top, 1);
            assert_eq!(play.menu.row_at(bottom), Some(play.menu.at));
        }
        let Do::Test(Action::Park(i)) = play.menu.rows()[play.menu.at].does else { panic!() };
        tap(&mut play, KeyCode::Enter);
        let world = &play.game.world;
        let at = play.game.rover.pos;
        let distance = |p: tango_core::glam::Vec3| tango_core::glam::Vec2::new(p.x, p.z).distance(world.places[i].pos);
        assert!(!play.menu_up() && !world.off_road(at.x, at.z, 0.));
        assert!(world.roads.iter().filter(|r| r.takes_wheels()).flat_map(|r| r.pts.windows(2))
            .all(|pair| distance(pair[0]) + 0.1 >= distance(at)));
    }

    #[test]
    fn kolikko_debug_actions_leave_the_island_untouched() {
        let mut play = Play::fresh();
        for (action, expected) in [("ADD 100 KOLIKKO", 100), ("SPEND 1 KOLIKKO", 99), ("EMPTY WALLET", 0)] {
            play.paused = true;
            choose(&mut play, "DEBUG MENU");
            choose(&mut play, "KOLIKKO");
            choose(&mut play, action);
            assert_eq!(play.game.wallet.balance(), expected);
        }
        play.paused = true;
        choose(&mut play, "DEBUG MENU");
        choose(&mut play, "KOLIKKO");
        choose(&mut play, "SPEND 1 KOLIKKO");
        assert_eq!(play.menu.note, "NOT ENOUGH KOLIKKO");
        choose(&mut play, "ADD 100 KOLIKKO");
        play.paused = true;
        choose(&mut play, "DEBUG MENU");
        choose(&mut play, "END TEST AND RESTORE ISLAND");
        assert_eq!(play.game.wallet.balance(), 0);
    }

    #[test]
    fn debug_upgrade_arrivals_and_restore() {
        use tango_core::{island::upgrade_sites::SITES, people::heading_to, rover::Rover};

        let mut play = Play::fresh();
        let original = play.game.rover.pos;
        for site in SITES {
            for on_road in [false, true] {
                play.paused = true;
                choose(&mut play, "DEBUG MENU");
                choose(&mut play, "UPGRADE POIS");
                choose(&mut play, &site.name.to_uppercase());
                let (at, toward) = if on_road {
                    let world = &play.game.world;
                    let (at, toward) = site.on_road(world).unwrap();
                    if site.name == "The Mantel" {
                        let mantel = &world.places[world.place_named(site.name).unwrap()];
                        assert!(at.distance(mantel.pos) <= mantel.radius);
                    }
                    (at, toward)
                } else {
                    let (at, pickup) = site.at_pickup();
                    assert!(at.distance(pickup) >= 2.0, "{}", site.name);
                    (at, pickup)
                };
                choose(&mut play, if on_road { "ON THE APPROACH ROAD" } else { "AT THE POI" });
                assert!(!play.menu_up() && play.cam == CamMode::Chase, "{}", site.name);
                let rover = &play.game.rover;
                let expected = Rover::parked(rover.spec.clone(), &play.game.world, at, heading_to(toward - at));
                assert!(rover.pos.distance(expected.pos) < 0.01, "{}", site.name);
                assert!(rover.rot.dot(expected.rot).abs() > 0.999, "{}", site.name);
                if on_road {
                    assert!(!play.game.world.off_road(at.x, at.y, 0.), "{}", site.name);
                }
            }
        }
        play.paused = true;
        choose(&mut play, "DEBUG MENU");
        choose(&mut play, "END TEST AND RESTORE ISLAND");
        assert_eq!(play.game.rover.pos, original);
    }

    #[test]
    fn debug_setups_open_on_a_new_island() {
        for list in ["PLAY A SCENE", "ROVER AND TRAILER", "TIME AND WEATHER"] {
            let mut play = Play::fresh();
            play.paused = true;
            choose(&mut play, "DEBUG MENU");
            choose(&mut play, list);
            let rows = play.menu.rows();
            for row in rows.iter().filter(|r| matches!(r.does, Do::Test(_))) {
                let mut play = Play::fresh();
                play.paused = true;
                choose(&mut play, "DEBUG MENU");
                choose(&mut play, list);
                choose(&mut play, &row.label);
                assert!(!play.menu_up(), "{}: {}", row.label, play.menu.note);
            }
        }
    }
}
