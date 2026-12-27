//! Feedback mode: the questions the developers have asked the player, shown
//! one at a time over the island, each with a button that goes to the scene
//! it is about and a place to answer.
//!
//! The questions are the Markdown table of requests (Priority | Date |
//! Description | Feedback) the developers keep. The game fetches it and sends
//! each answer back by itself (`asked_sync`): the ? button at the foot of the
//! rail is all the player needs. The answer goes into the Feedback cell of
//! the same row, so that table stays the one list of requests. Nothing of it
//! is built into the game. `--feedback-requests FILE` (or
//! `ISLE_FEEDBACK_REQUESTS=FILE`) reads and writes a plain file instead.
//!
//! A request says where its scene is in a comment inside its description,
//! which a Markdown reader does not show:
//!
//! ```text
//! <!-- go "A gardener": doing=gardening -->
//! <!-- go "Tanny at night": night; find=Tanny -->
//! ```
//!
//! Steps run in order, separated by `;`:
//! `find=NAME` (a resident, place or object, as Find would), `doing=WORD`
//! (someone at that hobby or activity; the island runs ahead until someone is,
//! up to two days; `doing=hauling` finds someone walking a load from work
//! and looks every two minutes, for about three hours), `day=N` (run ahead to sunrise of island day N; nothing if
//! that day has come), `clock=HH:MM`, `sunrise`, `night` (run ahead to then),
//! `seek=PURSUIT` (fishing, range, cooking, cups, board, football, exercise: as
//! Join in's skip), `open=SCREEN` (chronicle, news, stories, join, map, flight
//! for the free camera, bot for the delivery bot, or one of the rail's menus: skip, speed, view).
//!
//! `story=talk|promise|waiting|trip` starts the corresponding story search.
//! A seed and a `day=` step together name a moment anyone can reach again:
//! the island of a seed always lives the same days until the player acts.
use crate::console::Keys as _;
use super::*;
use sim_core::pursuits::Pursuit;
use std::{collections::VecDeque, path::PathBuf};

pub(crate) const FLAG: &str = "--feedback-requests";
pub(crate) const ENV: &str = "ISLE_FEEDBACK_REQUESTS";
/// How far `doing=` looks ahead, in half-hour looks: two days.
const LOOKS: u32 = 96;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Screen {
    Chronicle,
    Stories,
    Bot,
    Join,
    Map,
    Flight,
    Wiki,
    Menu(RailMenu),
}

/// The menus that open beside a rail button.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum RailMenu {
    Speed,
    Skip,
    View,
}

fn menu_id() -> egui::Id {
    egui::Id::new("rail menu asked for")
}

/// Opens the menu of the rail button `r` if a question asked for it.
pub(super) fn summon(ui: &egui::Ui, r: &egui::Response, menu: RailMenu) {
    if ui.ctx().data(|d| d.get_temp::<RailMenu>(menu_id())) == Some(menu) {
        ui.ctx().data_mut(|d| d.remove::<RailMenu>(menu_id()));
        egui::Popup::open_id(ui.ctx(), egui::Popup::default_response_id(r));
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Step {
    Find(String),
    Doing(String),
    /// Island day as the clock shows it: day 1 is the first.
    Day(u64),
    Clock(u64),
    Sunrise,
    Night,
    Seek(Pursuit),
    Story(Option<bridge::Promise>),
    Open(Screen),
}

#[derive(Clone, Debug, PartialEq)]
struct Jump {
    label: String,
    steps: Vec<Step>,
}

#[derive(Clone, Debug, PartialEq)]
struct Request {
    priority: String,
    date: String,
    /// The description cell exactly as written: it identifies the row.
    cell: String,
    /// The description as shown: no directives, no Markdown marks.
    text: String,
    answer: String,
    jumps: Vec<Jump>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Verdict {
    Resolved,
    Partly,
    Wrong,
    /// Not judged: the developers should decide without waiting.
    Yours,
}

impl Verdict {
    const ALL: [Verdict; 4] = [Verdict::Resolved, Verdict::Partly, Verdict::Wrong, Verdict::Yours];
    fn words(self) -> &'static str {
        match self {
            Verdict::Resolved => "Resolved",
            Verdict::Partly => "Partly resolved",
            Verdict::Wrong => "Still wrong",
            Verdict::Yours => "Use your judgment",
        }
    }
}

/// A journey to a scene that is still under way.
#[derive(Default)]
struct Trip {
    steps: VecDeque<Step>,
    /// The island minute a run ahead is headed for, and whether the run was
    /// seen under way (so that a run the player stopped ends the trip).
    wait: Option<(u64, bool)>,
    looks: u32,
    ran: bool,
}

#[derive(Resource)]
pub(crate) struct Asked {
    /// A plain file named at launch; otherwise the list is kept in step with
    /// the developers' own by `link`.
    path: Option<PathBuf>,
    /// Where the game keeps its checkout of the list, and where to fetch it.
    home: Option<PathBuf>,
    sources: Vec<String>,
    link: Option<asked_sync::Link>,
    /// How the last exchange with the developers' list went.
    status: String,
    /// Set by a journey that ends in the free camera; the panel takes it.
    pub(crate) fly: bool,
    rows: Vec<Request>,
    at: usize,
    pub(crate) open: bool,
    answering: bool,
    verdict: Option<Verdict>,
    note: String,
    message: String,
    trip: Trip,
}

fn cells(line: &str) -> Option<Vec<String>> {
    let line = line.trim();
    let inner = line.strip_prefix('|')?.strip_suffix('|')?;
    let mut out = vec![String::new()];
    let mut chars = inner.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek() == Some(&'|') => {
                out.last_mut()?.push_str("\\|");
                chars.next();
            }
            '|' => out.push(String::new()),
            c => out.last_mut()?.push(c),
        }
    }
    Some(out.into_iter().map(|c| c.trim().to_owned()).collect())
}

fn is_request(row: &[String]) -> bool {
    row.len() == 4 && row[0] != "Priority" && !row[0].starts_with('-') && !row[0].starts_with(':')
}

fn step(word: &str) -> Option<Step> {
    let (key, value) = word.split_once('=').map_or((word.trim(), ""), |(k, v)| (k.trim(), v.trim()));
    Some(match (key, value) {
        ("sunrise", "") => Step::Sunrise,
        ("night", "") => Step::Night,
        (_, "") => return None,
        ("find", name) => Step::Find(name.to_owned()),
        ("doing", word) => Step::Doing(word.to_lowercase()),
        ("day", n) => Step::Day(n.parse::<u64>().ok().filter(|&n| n >= 1)?),
        ("clock", at) => {
            let (h, m) = at.split_once(':')?;
            let (h, m) = (h.parse::<u64>().ok()?, m.parse::<u64>().ok()?);
            (h < 24 && m < 60).then_some(Step::Clock(h * 60 + m))?
        }
        ("seek", p) => Step::Seek(match p {
            "fishing" => Pursuit::Fishing,
            "range" => Pursuit::Range,
            "cooking" => Pursuit::Cooking,
            "cups" => Pursuit::Cups,
            "board" => Pursuit::BoardGame,
            "football" => Pursuit::FieldGame,
            "rope" => Pursuit::Ring,
            "exercise" => Pursuit::Exercise,
            _ => return None,
        }),
        ("story", kind) => Step::Story(match kind {
            "talk" => None,
            "promise" => Some(bridge::Promise::Invitation),
            "waiting" => Some(bridge::Promise::LeftWaiting),
            "missed" => Some(bridge::Promise::Missed),
            "trip" => Some(bridge::Promise::Trip(None)),
            _ => return None,
        }),
        ("open", s) => Step::Open(match s {
            "chronicle" => Screen::Chronicle,
            "bot" => Screen::Bot,
            "stories" => Screen::Stories,
            "join" => Screen::Join,
            "map" => Screen::Map,
            "flight" => Screen::Flight,
            "wiki" => Screen::Wiki,
            "skip" => Screen::Menu(RailMenu::Skip),
            "speed" => Screen::Menu(RailMenu::Speed),
            "view" => Screen::Menu(RailMenu::View),
            _ => return None,
        }),
        _ => return None,
    })
}

/// The description without its `<!-- go ... -->` comments, and the jumps they
/// name. A comment with a step that is not understood gives no button.
fn directives(cell: &str) -> (String, Vec<Jump>) {
    let mut text = String::new();
    let mut jumps = Vec::new();
    let mut rest = cell;
    while let Some(start) = rest.find("<!--") {
        text.push_str(&rest[..start]);
        let Some(end) = rest[start..].find("-->") else {
            rest = "";
            break;
        };
        let body = rest[start + 4..start + end].trim();
        rest = &rest[start + end + 3..];
        let Some(body) = body.strip_prefix("go") else { continue };
        let body = body.trim();
        let (label, body) = match body.strip_prefix('"').and_then(|b| b.split_once('"')) {
            Some((label, after)) => (label.to_owned(), after.trim_start_matches(':')),
            None => ("Take me there".to_owned(), body.trim_start_matches(':')),
        };
        let steps: Option<Vec<Step>> =
            body.split(';').map(str::trim).filter(|w| !w.is_empty()).map(step).collect();
        if let Some(steps) = steps.filter(|s| !s.is_empty()) {
            jumps.push(Jump { label, steps });
        }
    }
    text.push_str(rest);
    let text = text.replace("<br>", "\n").replace("**", "").replace("\\|", "|");
    (text.trim().to_owned(), jumps)
}

fn parse(file: &str) -> Vec<Request> {
    file.lines()
        .filter_map(cells)
        .filter(|row| is_request(row))
        .map(|row| {
            let (text, jumps) = directives(&row[2]);
            Request {
                priority: row[0].clone(),
                date: row[1].clone(),
                cell: row[2].clone(),
                text,
                answer: row[3].replace("<br>", "\n").replace("\\|", "|"),
                jumps,
            }
        })
        .collect()
}

/// The file with `answer` in the Feedback cell of the row whose description
/// is `cell`; `None` if that row is no longer there.
pub(super) fn answered(file: &str, cell: &str, answer: &str) -> Option<String> {
    let answer = answer.trim().replace('|', "\\|").replace(['\r', '\n'], " ");
    let mut found = false;
    let mut out: Vec<String> = file
        .lines()
        .map(|line| match cells(line) {
            Some(row) if !found && is_request(&row) && row[2] == cell => {
                found = true;
                format!("| {} | {} | {} | {} |", row[0], row[1], row[2], answer)
            }
            _ => line.to_owned(),
        })
        .collect();
    if file.ends_with('\n') {
        out.push(String::new());
    }
    found.then(|| out.join("\n"))
}

fn plan(steps: &[Step]) -> String {
    let words: Vec<String> = steps
        .iter()
        .map(|s| match s {
            Step::Find(name) => format!("finds {name}"),
            Step::Doing(word) => format!("finds someone {word}, running the island ahead until someone is"),
            Step::Day(n) => format!("runs the island ahead to day {n}"),
            Step::Clock(c) => format!("runs the island ahead to {}", time_of_day(*c)),
            Step::Sunrise => "runs the island ahead to sunrise".to_owned(),
            Step::Night => "runs the island ahead to nightfall".to_owned(),
            Step::Open(Screen::Bot) => "takes the wheel of the delivery bot".into(),
            Step::Story(_) => "opens Tango TV and searches for this scene".into(),
            Step::Seek(p) => format!("finds {}, running ahead until it starts", p.name().to_lowercase()),
            Step::Open(Screen::Chronicle) => "opens the Chronicle".to_owned(),
            Step::Open(Screen::Stories) => "opens Tango TV".to_owned(),
            Step::Open(Screen::Join) => "opens Join in".to_owned(),
            Step::Open(Screen::Map) => "opens the map".to_owned(),
            Step::Open(Screen::Flight) => "starts the free camera".to_owned(),
            Step::Open(Screen::Wiki) => "opens the island wiki".to_owned(),
            Step::Open(Screen::Menu(RailMenu::Skip)) => "opens the Skip ahead menu".to_owned(),
            Step::Open(Screen::Menu(RailMenu::Speed)) => "opens the Speed menu".to_owned(),
            Step::Open(Screen::Menu(RailMenu::View)) => "opens the View menu".to_owned(),
        })
        .collect();
    let mut text = words.join(", then ");
    if let Some(first) = text.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    text
}

fn dark(minute: u64) -> bool {
    crate::scene::solar_elevation(minute) < -0.15
}

impl Asked {
    /// Feedback mode as the game starts. With a file named at launch it reads
    /// and writes that file. Otherwise the list is the developers' own: it is
    /// fetched at once on a computer that has fetched it before or has a
    /// checkout of it beside the game, and at the first click of the ? button
    /// anywhere else.
    pub(crate) fn from_launch(args: &[String]) -> Self {
        let named = args
            .iter()
            .position(|a| a == FLAG)
            .and_then(|i| args.get(i + 1))
            .map(PathBuf::from)
            .or_else(|| std::env::var_os(ENV).filter(|p| !p.is_empty()).map(PathBuf::from));
        if let Some(path) = named {
            match std::fs::read_to_string(&path) {
                Ok(file) => return Self::new(path, &file),
                Err(_) => eprintln!("Cannot read the specified feedback file."),
            }
        }
        let mut asked = Self::new(PathBuf::new(), "");
        asked.path = None;
        asked.open = false;
        asked.home = asked_sync::home();
        let at_home = asked_sync::nearby() || std::env::var_os(asked_sync::REPO_ENV).is_some();
        asked.sources = asked_sync::sources();
        if at_home || asked.home.as_deref().is_some_and(asked_sync::known) {
            asked.connect();
        }
        asked
    }

    fn new(path: PathBuf, file: &str) -> Self {
        let mut asked = Self {
            path: Some(path),
            home: None,
            sources: Vec::new(),
            link: None,
            status: String::new(),
            fly: false,
            rows: Vec::new(),
            at: 0,
            open: true,
            answering: false,
            verdict: None,
            note: String::new(),
            message: String::new(),
            trip: Trip::default(),
        };
        asked.read(file);
        asked
    }

    /// Takes the list as it now stands, most pressing question first, and
    /// stays on the question being read if it is still there.
    fn read(&mut self, file: &str) {
        let reading = self.rows.get(self.at).map(|r| r.cell.clone());
        self.rows = parse(file);
        self.rows.sort_by_key(|r| r.priority.parse::<u32>().unwrap_or(u32::MAX));
        match reading.and_then(|cell| self.rows.iter().position(|r| r.cell == cell)) {
            Some(same) => self.at = same,
            None => self.turn(self.rows.iter().position(|r| r.answer.is_empty()).unwrap_or(0)),
        }
    }

    /// Starts fetching the developers' list, or fetches it again.
    fn connect(&mut self) {
        if self.path.is_some() {
            return;
        }
        match (&mut self.link, &self.home) {
            (Some(link), _) if link.busy == 0 => link.refresh(),
            (Some(_), _) => {}
            (None, Some(home)) => {
                let mut link = asked_sync::Link::open(home.clone(), self.sources.clone(), answered);
                link.refresh();
                self.link = Some(link);
            }
            (None, None) => self.status = "This computer has no folder to keep the questions in.".to_owned(),
        }
    }

    fn fetching(&self) -> bool {
        self.link.as_ref().is_some_and(|l| l.busy > 0)
    }

    /// Takes in what the last exchange with the developers' list brought.
    fn hear(&mut self) {
        while let Some(synced) = self.link.as_mut().and_then(asked_sync::Link::poll) {
            // An earlier fetch may predate the answer just saved on this card.
            if self.fetching() {
                continue;
            }
            let had = synced.file.is_some();
            if let Some(file) = &synced.file {
                self.read(file);
            }
            self.status = match (synced.trouble, synced.kept, synced.sent) {
                (None, _, 0) => String::new(),
                (None, _, _) => "Sent to the developers.".to_owned(),
                (Some(why), 0, _) if !had => format!("The questions could not be fetched: {why}."),
                (Some(_), 0, _) => "Offline: these are the questions as last fetched.".to_owned(),
                (Some(_), 1, _) => "Offline: your answer is kept here and will be sent later.".to_owned(),
                (Some(_), n, _) => format!("Offline: {n} answers are kept here and will be sent later."),
            };
        }
    }

    fn waiting(&self) -> usize {
        self.rows.iter().filter(|r| r.answer.is_empty()).count()
    }

    fn turn(&mut self, to: usize) {
        self.at = to;
        self.verdict = None;
        self.note.clear();
        self.message.clear();
    }

    fn start(&mut self, steps: &[Step]) {
        self.open = false;
        self.answering = true;
        self.trip = Trip { steps: steps.iter().cloned().collect(), ..Trip::default() };
        self.message.clear();
    }

    fn run_to(&mut self, feed: &Feed, minute: u64) {
        let _ = feed.input.try_send(Cmd::RunUntil(minute));
        self.trip.wait = Some((minute, false));
        self.trip.ran = true;
    }

    /// Carries the journey on: one call a frame.
    fn travel(&mut self, ctx: &egui::Context, v: &mut View, feed: &Feed, watch: &mut observer::Watch) {
        let now = feed.view.minute;
        if let Some((target, seen)) = self.trip.wait {
            if now >= target {
                self.trip.wait = None;
            } else if feed.view.stop_at == Some(target) {
                self.trip.wait = Some((target, true));
                return;
            } else if seen {
                // The player paused or chose a speed: the island is theirs again.
                self.trip = Trip::default();
                self.open = true;
                self.message = "Stopped on the way.".to_owned();
                return;
            } else {
                return;
            }
        }
        while let Some(step) = self.trip.steps.pop_front() {
            match step {
                Step::Day(n) if now / crate::chronicle::DAY + 1 >= n => {}
                Step::Day(n) => return self.run_to(feed, run_until::next_sunrise((n - 1) * crate::chronicle::DAY)),
                Step::Clock(c) => return self.run_to(feed, run_until::next_clock(now, c)),
                Step::Sunrise => return self.run_to(feed, run_until::next_sunrise(now)),
                Step::Night if dark(now) => {}
                Step::Night => {
                    let target = (now + 1..now + 2 * crate::chronicle::DAY).find(|&m| dark(m)).unwrap_or(now + 60);
                    return self.run_to(feed, target);
                }
                Step::Find(name) => match finder::first_match(feed, &name) {
                    Some(target) => finder::apply(v, feed, watch, target, finder::Action::Follow),
                    None if let Some(to) = finder::object_destination(feed, &name) => {
                        navigation::go(v, feed, watch, to, navigation::Source::Find)
                    }
                    None => {
                        self.trip = Trip::default();
                        self.open = true;
                        self.message = format!("Nobody, nowhere and nothing called {name} on this island.");
                        return;
                    }
                },
                Step::Doing(word) => {
                    let people = feed.data.people.len().min(feed.view.poses.len());
                    let who = (0..people).find(|&i| {
                        let pose = &feed.view.poses[i];
                        // A load walked from work is over in minutes.
                        if word == "hauling" {
                            return feed.data.people[i].is_active() && pose.portage.is_some() && pose.act == sim_core::Act::Travel;
                        }
                        feed.data.people[i].is_active()
                            && match pose.hobby {
                                Some(h) => {
                                    let hobby = feed.data.hobby(h);
                                    hobby.key == word || hobby.name.to_lowercase().contains(&word)
                                }
                                None => why::act_word(pose.act).to_lowercase() == word,
                            }
                    });
                    match who {
                        Some(i) => navigation::go(v, feed, watch, navigation::Destination::Follow(i, None), navigation::Source::Find),
                        None if self.trip.looks < LOOKS => {
                            self.trip.looks += 1;
                            let ahead = if word == "hauling" { 2 } else { 30 };
                            self.trip.steps.push_front(Step::Doing(word));
                            return self.run_to(feed, now + ahead);
                        }
                        None => {
                            self.trip = Trip::default();
                            self.open = true;
                            self.message = format!("Nobody was {word} in two days. Try again later.");
                            return;
                        }
                    }
                }
                Step::Seek(p) => {
                    let _ = feed.input.try_send(Cmd::Seek(p));
                    self.trip = Trip::default();
                    return;
                }
                Step::Open(Screen::Bot) => {
                    if !v.rover.active {
                        v.rover.requested = true;
                    }
                }
                Step::Story(action) => {
                    watch.play_stories(v, feed);
                    watch.cinema = false;
                    v.join = false;
                    v.conversation_cues = true;
                    let command = action.map_or(Cmd::Seek(Pursuit::Conversation), Cmd::Promise);
                    if feed.input.try_send(command).is_err() {
                        self.open = true;
                        self.message = "Couldn’t start the search. Try again.".into();
                    }
                    self.trip = Trip::default();
                    return;
                }
                Step::Open(Screen::Chronicle) => {
                    watch.chronicle.open = true;
                    v.quiet_ui = false;
                }
                Step::Open(Screen::Stories) if !watch.auto => watch.play_stories(v, feed),
                Step::Open(Screen::Join) => v.join = true,
                Step::Open(Screen::Map) if !v.atlas => toggle_overview(v, feed, watch),
                Step::Open(Screen::Flight) => self.fly = true,
                Step::Open(Screen::Wiki) => v.wiki.open = true,
                Step::Open(Screen::Menu(menu)) => {
                    // A run ahead holds the Skip ahead menu shut, and a menu
                    // closes at a click elsewhere: open it once all is still.
                    if std::mem::take(&mut self.trip.ran) {
                        let _ = feed.input.try_send(Cmd::Rate(1));
                    }
                    ctx.data_mut(|d| d.insert_temp(menu_id(), menu));
                }
                Step::Open(_) => {}
            }
        }
        if std::mem::take(&mut self.trip.ran) {
            // A run ahead ends paused; the scene should play.
            let _ = feed.input.try_send(Cmd::Rate(1));
        }
    }

    fn save(&mut self, feed: &Feed) {
        let Some(row) = self.rows.get(self.at) else { return };
        let mut answer = self.verdict.map(|v| v.words().to_owned()).unwrap_or_default();
        let note = self.note.trim();
        if !note.is_empty() {
            if !answer.is_empty() {
                answer.push_str(". ");
            }
            answer.push_str(note);
        }
        let now = feed.view.minute;
        answer.push_str(&format!(
            " (in game: seed {}, day {} {})",
            feed.seed,
            crate::chronicle::day_number(now / crate::chronicle::DAY),
            time_of_day(now)
        ));
        let written = match &self.path {
            // Read again first: the file may have changed since the game started.
            Some(path) => std::fs::read_to_string(path)
                .ok()
                .and_then(|file| answered(&file, &row.cell, &answer))
                .ok_or("This question is no longer in the file.")
                .and_then(|file| {
                    let temp = path.with_extension("md.saving");
                    std::fs::write(&temp, file)
                        .and_then(|()| std::fs::rename(&temp, path))
                        .map_err(|_| "Could not write the answer to the file.")
                }),
            None => match &mut self.link {
                Some(link) => link.answer(&row.cell, &answer),
                None => Err("The questions have not been fetched yet."),
            },
        };
        match written {
            Ok(()) => {
                self.rows[self.at].answer = answer;
                let next = (1..self.rows.len())
                    .map(|k| (self.at + k) % self.rows.len())
                    .find(|&k| self.rows[k].answer.is_empty());
                if self.path.is_none() {
                    self.status = "Sending your answer...".to_owned();
                }
                match next {
                    Some(next) => self.turn(next),
                    None => {
                        self.verdict = None;
                        self.note.clear();
                        self.message = "Saved. That was the last question. Thank you.".to_owned();
                    }
                }
            }
            Err(why) => self.message = why.to_owned(),
        }
    }
}

/// The rail button: how many questions wait for an answer.
pub(super) fn rail(ui: &mut egui::Ui, asked: &mut Asked) {
    let waiting = asked.waiting();
    let caption = if asked.rows.is_empty() { "?".to_owned() } else { format!("? {waiting}") };
    let hint = "Questions from the developers: go to the scene each is about and answer it";
    if icons::rail_button(ui, None, Some(&caption), "Feedback questions", hint, asked.open, true, (waiting > 0 && !asked.open).then_some(theme::GLASS)).clicked() {
        asked.open = !asked.open;
        if asked.open {
            // Opening the card looks for new questions.
            asked.connect();
        }
    }
}

const QUESTION: &str = "Feedback questions";

pub(super) fn question_rect(ctx: &egui::Context, asked: &Asked) -> Option<egui::Rect> {
    if !asked.open {
        return None;
    }
    ctx.memory(|m| m.area_rect(egui::Id::new(QUESTION)))
}

/// The question card, low beside the rail so the scene stays in view.
pub(super) fn show(ctx: &egui::Context, asked: &mut Asked, v: &mut View, feed: &Feed, watch: &mut observer::Watch) {
    // Let the driving system restore the lens before following another scene.
    if v.rover.active && !asked.trip.steps.is_empty() && asked.trip.steps.front() != Some(&Step::Open(Screen::Bot)) {
        v.rover.park = true;
        return;
    }
    asked.travel(ctx, v, feed, watch);
    asked.hear();
    if asked.fetching() {
        // The answer from the server arrives between frames.
        ctx.request_repaint_after(std::time::Duration::from_millis(250));
    }
    if !asked.open && asked.answering {
        egui::Area::new(egui::Id::new("return to question"))
            .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-12., 12.))
            .show(ctx, |ui| {
                if ui.key(format!("Answer question {}", asked.at + 1)).clicked() {
                    asked.open = true;
                }
            });
    }
    if !asked.open {
        return;
    }
    let mut go: Option<Vec<Step>> = None;
    let mut save = false;
    let mut turn = None;
    let mut retry = false;
    egui::Window::new(QUESTION)
        .title_bar(false)
        .resizable(false)
        .anchor(egui::Align2::LEFT_BOTTOM, egui::vec2(icons::RAIL + 24., -10.))
        .min_width(440.)
        .max_width(440.)
        .frame(egui::Frame::window(&ctx.style()).fill(theme::PANEL).inner_margin(12))
        .show(ctx, |ui| {
            let count = asked.rows.len();
            ui.horizontal(|ui| {
                ui.label(RichText::new("Feedback").color(theme::LAMP).strong());
                if count > 0 {
                    ui.label(RichText::new(format!("question {} of {count}", asked.at + 1)).color(theme::FADED));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.key("Hide").on_hover_text("The ? button on the rail brings it back").clicked() {
                        asked.open = false;
                        asked.answering = false;
                    }
                    if count > 1 {
                        if ui.key("Next ›").clicked() {
                            turn = Some((asked.at + 1) % count);
                        }
                        if ui.key("‹").on_hover_text("Previous question").clicked() {
                            turn = Some((asked.at + count - 1) % count);
                        }
                    }
                });
            });
            let Some(row) = asked.rows.get(asked.at) else {
                if asked.fetching() {
                    ui.label("Fetching the questions...");
                } else if !asked.status.is_empty() {
                    ui.label(RichText::new(&asked.status).color(theme::BRIGHT));
                    ui.label(RichText::new("The questions are the developers' list for playtesters, read with the Git access this computer already has.").small().color(theme::FADED));
                    retry = asked.path.is_none() && ui.key("Try again").clicked();
                } else {
                    ui.label("No questions are waiting.");
                }
                return;
            };
            ui.add_space(4.);
            egui::ScrollArea::vertical().max_height(150.).min_scrolled_height(150.).show(ui, |ui| {
                ui.label(RichText::new(&row.text).color(theme::BRIGHT));
            });
            ui.label(RichText::new(format!("Asked {} · priority {}", row.date, row.priority)).small().color(theme::FADED));
            if !row.jumps.is_empty() {
                ui.add_space(6.);
                let busy = asked.trip.wait.is_some();
                ui.horizontal_wrapped(|ui| {
                    for jump in &row.jumps {
                        let button = egui::Button::new(RichText::new(format!("Go: {}", jump.label)).color(theme::NIGHT).strong()).fill(theme::LAMP);
                        if ui.add_enabled(!busy, button).on_hover_text(plan(&jump.steps)).clicked() {
                            go = Some(jump.steps.clone());
                        }
                    }
                    if busy {
                        ui.label(RichText::new("On the way. Pause to stop.").color(theme::GLASS));
                    }
                });
            }
            ui.add_space(6.);
            if !row.answer.is_empty() {
                ui.label(RichText::new(format!("Your answer: {}", row.answer)).color(theme::GLASS));
            }
            ui.add(
                egui::TextEdit::multiline(&mut asked.note)
                    .hint_text("Optional note · choosing a verdict saves it too")
                    .desired_rows(2)
                    .desired_width(f32::INFINITY),
            );
            ui.horizontal_wrapped(|ui| {
                if !asked.note.trim().is_empty() && ui.key("Save note only").clicked() {
                    asked.verdict = None;
                    save = true;
                }
                for said in [&asked.message, &asked.status] {
                    if !said.is_empty() {
                        ui.label(RichText::new(said).color(theme::FADED));
                    }
                }
            });
            ui.label(if row.answer.is_empty() { "Choose to save" } else { "Choose to replace your answer" });
            ui.horizontal_wrapped(|ui| {
                for verdict in Verdict::ALL {
                    if ui.key(verdict.words()).clicked() {
                        asked.verdict = Some(verdict);
                        save = true;
                    }
                }
            });
        });
    if retry {
        asked.connect();
    }
    if let Some(to) = turn {
        asked.turn(to);
    }
    if let Some(steps) = go {
        asked.start(&steps);
    }
    if save {
        asked.save(feed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "# Ask\n\n| Priority | Date | Description | Feedback |\n| ---: | --- | --- | --- |\n\
| 1 | 2026-01-02 | Is the **rail** right? a \\| b<br>Second line. <!-- go: open=chronicle --> | |\n\
| 2 | 2026-01-03 | Gardening. <!-- go \"A gardener\": clock=19:30; doing=Gardening --><!-- go \"Night\": night; find=Uma Bell --> <!-- go: fly=moon --> | Partly resolved. Old. |\n";

    #[test]
    fn a_question_can_name_a_day_a_menu_and_a_thing() {
        let (_, jumps) = directives("Skip. <!-- go \"The menu\": day=3; clock=19:30; open=skip --> <!-- go: day=0 -->");
        assert_eq!(jumps.len(), 1);
        assert_eq!(jumps[0].steps, [Step::Day(3), Step::Clock(19 * 60 + 30), Step::Open(Screen::Menu(RailMenu::Skip))]);
        assert_eq!(plan(&jumps[0].steps), "Runs the island ahead to day 3, then runs the island ahead to 19:30, then opens the Skip ahead menu");

        let ctx = egui::Context::default();
        let feed = Feed::at(1, 600);
        let mut v = View::default();
        let mut watch = observer::Watch::new(false);
        let mut asked = Asked::new(PathBuf::new(), FILE);
        // Day 1 has come: no run. The menu is left for the rail to open.
        asked.start(&[Step::Day(1), Step::Open(Screen::Menu(RailMenu::View))]);
        asked.travel(&ctx, &mut v, &feed, &mut watch);
        assert!(asked.trip.wait.is_none());
        assert_eq!(ctx.data(|d| d.get_temp::<RailMenu>(menu_id())), Some(RailMenu::View));
        // The rail opens that menu when it is next drawn, and it stays open.
        let mut flight = crate::free_camera::Flight::default();
        for frame in 0..3 {
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                egui::SidePanel::left("control rail").show(ctx, |ui| {
                    toolbar::bar(ui, &mut v, &feed, &mut watch, None, &mut flight);
                });
            });
            assert!(egui::Popup::is_any_open(&ctx), "frame {frame}");
        }
        assert_eq!(ctx.data(|d| d.get_temp::<RailMenu>(menu_id())), None);
        // Day 3 is ahead: the run ends at its sunrise.
        asked.start(&[Step::Day(3)]);
        asked.travel(&ctx, &mut v, &feed, &mut watch);
        let (target, _) = asked.trip.wait.unwrap();
        assert_eq!(target / crate::chronicle::DAY, 2);
        assert!(crate::scene::solar_elevation(target) >= 0.);

        // An object with a story is found where it lies, or on its own page.
        if let Some(thing) = feed.view.storied_objects.first() {
            let name = thing.name.clone();
            asked.start(&[Step::Find(name)]);
            asked.travel(&ctx, &mut v, &feed, &mut watch);
            assert!(asked.message.is_empty(), "{}", asked.message);
        }
    }

    #[test]
    fn subtitles_clear_the_open_question() {
        let feed = Feed::at(1, 600);
        let mut v = View::default();
        let mut watch = observer::Watch::new(false);
        let mut asked = Asked::new(PathBuf::new(), FILE);
        asked.open = true;
        let line = "Are you coming down to the harbour after dinner?";
        for width in [720., 960., 1280.] {
            let ctx = egui::Context::default();
            let screen = egui::Rect::from_min_size(Pos2::ZERO, egui::vec2(width, 640.));
            let mut draw = || ctx.run(egui::RawInput { screen_rect: Some(screen), ..default() }, |ctx| {
                show(ctx, &mut asked, &mut v, &feed, &mut watch);
                let bounds = subtitle_bounds(ctx, question_rect(ctx, &asked));
                let painter = ctx.layer_painter(egui::LayerId::background()).with_clip_rect(bounds);
                let said = [voices::Voice { who: 0, name: "Ari", text: line }];
                voices::stack(ctx, &painter, 1_u64, &said, &[], voices::FILM, 1., None);
            });
            draw();
            let output = draw();
            let card = question_rect(&ctx, &asked).unwrap();
            for text in ["Ari", line] {
                let words = output.shapes.iter().find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.text() == text => Some(t.visual_bounding_rect()),
                    _ => None,
                }).unwrap();
                assert!(screen.contains_rect(words) && !card.intersects(words), "{card:?} {words:?}");
            }
        }
    }

    #[test]
    fn requests_are_read_with_their_jumps() {
        let rows = parse(FILE);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].text, "Is the rail right? a | b\nSecond line.");
        assert_eq!(rows[0].jumps, [Jump { label: "Take me there".into(), steps: vec![Step::Open(Screen::Chronicle)] }]);
        assert!(rows[0].answer.is_empty());
        // A step that is not understood gives no button rather than half a journey.
        assert_eq!(rows[1].jumps.len(), 2);
        assert_eq!(rows[1].jumps[0].label, "A gardener");
        assert_eq!(rows[1].jumps[0].steps, [Step::Clock(19 * 60 + 30), Step::Doing("gardening".into())]);
        assert_eq!(rows[1].jumps[1].steps, [Step::Night, Step::Find("Uma Bell".into())]);
        assert_eq!(rows[1].answer, "Partly resolved. Old.");
        assert_eq!(plan(&rows[1].jumps[1].steps), "Runs the island ahead to nightfall, then finds Uma Bell");
        let mut asked = Asked::new(PathBuf::new(), FILE);
        assert_eq!((asked.at, asked.waiting()), (0, 1));
        assert_eq!(directives("<!-- go: open=flight -->").1[0].steps, [Step::Open(Screen::Flight)]);

        // A newer list puts the most pressing question first, keeps the
        // place of the one being read, and a note half written stays.
        asked.note = "half".to_owned();
        let newer = FILE.replace("| 2 | 2026-01-03 |", "| 0 | 2026-01-03 |");
        asked.read(&newer);
        assert_eq!((asked.rows[0].priority.as_str(), asked.at, asked.note.as_str()), ("0", 1, "half"));
        // When it is gone, the first unanswered question is shown afresh.
        asked.read("| 1 | d | Other? | old |\n| 1 | d | New? | |\n");
        assert_eq!((asked.at, asked.note.as_str()), (1, ""));
    }

    #[test]
    fn an_answer_goes_into_its_own_row_and_nothing_else_changes() {
        let rows = parse(FILE);
        let after = answered(FILE, &rows[0].cell, "Still wrong. Too | dim\nat night").unwrap();
        assert_eq!(after.lines().count(), FILE.lines().count());
        assert!(after.ends_with('\n'));
        for (i, (a, b)) in FILE.lines().zip(after.lines()).enumerate() {
            assert_eq!(a == b, i != 4, "line {i}");
        }
        let again = parse(&after);
        assert_eq!(again[0].answer, "Still wrong. Too | dim at night");
        assert_eq!(again[0].cell, rows[0].cell);
        assert_eq!(again[1], rows[1]);
        assert_eq!(answered(FILE, "gone", "x"), None);
    }

    /// Waits for the background worker as the game does, a frame at a time.
    fn settle(asked: &mut Asked) {
        for _ in 0..600 {
            asked.hear();
            if !asked.fetching() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        panic!("the list never came");
    }

    #[test]
    fn the_game_fetches_the_questions_and_sends_the_answer_itself() {
        use asked_sync::tests::{LIST, run, server};
        let (root, address, dev) = server("card");
        let feed = Feed::at(1, 600);
        let mut asked = Asked::new(PathBuf::new(), "");
        asked.path = None;
        asked.home = Some(root.join("player"));
        asked.sources = vec![address];
        assert_eq!(asked.waiting(), 0);
        asked.connect();
        assert!(asked.fetching());
        settle(&mut asked);
        assert_eq!((asked.rows.len(), asked.waiting(), asked.status.as_str()), (2, 2, ""));

        // A failed local write must leave the draft and the question in place.
        let temp = root.join("player/answers-not-sent.saving");
        std::fs::create_dir(&temp).unwrap();
        asked.verdict = Some(Verdict::Yours);
        asked.note = "Draft".to_owned();
        asked.save(&feed);
        assert_eq!((asked.at, asked.waiting(), asked.note.as_str()), (0, 2, "Draft"));
        assert!(asked.message.contains("Could not save") && !asked.fetching());
        std::fs::remove_dir(temp).unwrap();
        asked.note.clear();
        asked.save(&feed);
        // The card moves on at once; the sending happens behind it.
        assert_eq!((asked.at, asked.waiting()), (1, 1));
        settle(&mut asked);
        assert_eq!(asked.status, "Sent to the developers.");
        assert!(asked.rows[0].answer.starts_with("Use your judgment (in game: seed 1, day "));
        run(&dev, &["pull", "--quiet", "--rebase"]);
        let theirs = std::fs::read_to_string(dev.join("FEEDBACK-REQUESTS.md")).unwrap();
        assert!(theirs.contains("| Rail? | Use your judgment (in game: seed 1, day "), "{theirs}");
        assert_eq!(theirs.lines().count(), LIST.lines().count());

        // Without the server an answer is kept and the card says so.
        std::fs::rename(root.join("server.git"), root.join("away.git")).unwrap();
        asked.note = "Too dark".to_owned();
        asked.save(&feed);
        settle(&mut asked);
        assert_eq!(asked.status, "Offline: your answer is kept here and will be sent later.");
        assert!(asked.rows[1].answer.starts_with("Too dark (in game"));
        assert_eq!(asked.waiting(), 0);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn answer_from_the_bot_then_follow_a_story() {
        use egui::{Event, PointerButton, Shape};
        let mut asked = Asked::new(PathBuf::new(), FILE);
        let feed = Feed::at(1, 600);
        let mut v = View::default();
        let mut watch = observer::Watch::new(false);
        let ctx = egui::Context::default();
        asked.note = "Draft".into();
        asked.start(&[step("open=bot").unwrap()]);
        asked.travel(&ctx, &mut v, &feed, &mut watch);
        assert!(v.rover.requested && !asked.open);
        v.rover.requested = false;
        v.rover.active = true;
        let mut draw = |events| ctx.run(egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800., 600.))),
            events, ..Default::default()
        }, |ctx| show(ctx, &mut asked, &mut v, &feed, &mut watch));
        draw(vec![]);
        draw(vec![]);
        let pos = draw(vec![]).shapes.into_iter().find_map(|s| match s.shape {
            Shape::Text(t) if t.galley.text().starts_with("Answer question") => Some(t.visual_bounding_rect().center()),
            _ => None,
        }).unwrap();
        for pressed in [true, false] {
            draw(vec![Event::PointerMoved(pos), Event::PointerButton {
                pos, button: PointerButton::Primary, pressed, modifiers: Default::default(),
            }]);
        }
        assert!(asked.open && asked.note == "Draft");
        asked.start(&[step("story=waiting").unwrap()]);
        show(&ctx, &mut asked, &mut v, &feed, &mut watch);
        assert!(v.rover.park && !asked.trip.steps.is_empty());
        v.rover.active = false;
        asked.travel(&ctx, &mut v, &feed, &mut watch);
        assert!(watch.auto && v.conversation_cues && asked.trip.steps.is_empty());
        assert_eq!(step("story=talk"), Some(Step::Story(None)));
        assert_eq!(step("story=trip"), Some(Step::Story(Some(bridge::Promise::Trip(None)))));
        assert_eq!(step("story=promise"), Some(Step::Story(Some(bridge::Promise::Invitation))));
    }

    #[test]
    fn clicking_a_verdict_saves_the_note_and_advances() {
        use egui::{Event, PointerButton, Shape};
        let path = std::env::temp_dir().join(format!("verdict-{}.md", std::process::id()));
        std::fs::write(&path, asked_sync::tests::LIST).unwrap();
        let mut asked = Asked::new(path.clone(), asked_sync::tests::LIST);
        asked.note = "Clear now".to_owned();
        let ctx = egui::Context::default();
        let feed = Feed::at(1, 600);
        let mut v = View::default();
        let mut watch = observer::Watch::new(false);
        let mut draw = |events| ctx.run(egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800., 600.))),
            events, ..Default::default()
        }, |ctx| show(ctx, &mut asked, &mut v, &feed, &mut watch));
        draw(vec![]);
        draw(vec![]);
        let pos = draw(vec![]).shapes.into_iter().find_map(|s| match s.shape {
            Shape::Text(t) if t.galley.text() == "Resolved" => Some(t.visual_bounding_rect().center()),
            _ => None,
        }).unwrap();
        for pressed in [true, false] {
            draw(vec![Event::PointerMoved(pos), Event::PointerButton {
                pos, button: PointerButton::Primary, pressed, modifiers: Default::default(),
            }]);
        }
        assert_eq!((asked.at, asked.waiting()), (1, 1));
        assert!(std::fs::read_to_string(&path).unwrap().contains("| Rail? | Resolved. Clear now (in game"));
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_journey_runs_ahead_then_finds_its_subject() {
        let feed = Feed::at(1, 600);
        let mut v = View::default();
        let mut watch = observer::Watch::new(false);
        let mut asked = Asked::new(PathBuf::new(), FILE);
        let ctx = egui::Context::default();
        asked.start(&[Step::Clock(11 * 60), Step::Open(Screen::Chronicle)]);
        asked.travel(&ctx, &mut v, &feed, &mut watch);
        assert!(!asked.open);
        // The run was asked for and the rest waits for it.
        assert_eq!(asked.trip.wait, Some((660, false)));
        assert!(!watch.chronicle.open);
        asked.travel(&ctx, &mut v, &feed, &mut watch);
        assert!(!watch.chronicle.open);
        // On arrival the remaining steps happen.
        let feed = Feed::at(1, 660);
        asked.travel(&ctx, &mut v, &feed, &mut watch);
        assert!(watch.chronicle.open && asked.trip.wait.is_none() && asked.trip.steps.is_empty());

        let name = feed.data.people[3].name.clone();
        asked.start(&[Step::Find(name)]);
        asked.travel(&ctx, &mut v, &feed, &mut watch);
        assert_eq!((v.selected, v.follow), (3, true));
        watch.chronicle.open = false;
        asked.start(&[Step::Find("Nobody Atall Zzz".into()), Step::Open(Screen::Chronicle)]);
        asked.travel(&ctx, &mut v, &feed, &mut watch);
        assert!(asked.open && asked.message.contains("Nobody Atall Zzz") && !watch.chronicle.open);
    }
}
