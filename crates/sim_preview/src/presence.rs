//! Tanny on the line.
//!
//! The visitor reaches the island through Tanny, the old raven Icon up at the
//! Lookout, and Tanny is a person, not a menu: now and then a line of theirs
//! comes down the link. It says who you are looking at and what lies between
//! the people in the shot, points at something worth seeing elsewhere, and
//! remarks on what your delivery bot has just done. Follow another Icon and
//! that Icon speaks to you instead. **Ask Tanny** (Y) gets the next thing
//! Tanny knows about whoever you are watching.
//!
//! Every line is read from the island as it stands (`voice.rs`): bonds,
//! quarrels, the Chronicle's stories, the day's weather, what Tanny is doing
//! with their own afternoon. Nothing here changes the simulation.
use crate::{Feed, View, navigation, observer, theme};
use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};
use std::collections::{HashMap, HashSet, VecDeque};

mod voice;
pub(crate) use voice::{Fact, Go};

/// Seconds a subject is held before Tanny says who it is.
const SETTLE: f64 = 4.;
/// Seconds of quiet after a line, when you are steering and when the film is.
const GAP: f64 = 16.;
const FILM_GAP: f64 = 34.;
/// Seconds with nobody followed before Tanny suggests somewhere to look.
const IDLE: f64 = 22.;
/// How many things Tanny volunteers about one person before waiting to be asked.
const VOLUNTEERED: usize = 2;
/// Letters a second, as the line comes down the link.
const TYPING: f64 = 70.;

struct Said {
    speaker: usize,
    text: String,
    go: Option<Go>,
    born: f64,
    hold: f64,
}

#[derive(Resource)]
pub(crate) struct Presence {
    /// Whether Tanny speaks unasked. Asking always works, and the first
    /// time the visitor asks is what starts Tanny talking.
    pub on: bool,
    /// No lines at all: exact captures are pictures of the island alone.
    pub silent: bool,
    line: Option<Said>,
    quiet_until: f64,
    told: HashSet<u64>,
    subject: Option<(usize, f64)>,
    /// How far through what Tanny knows of each person the asking has got.
    asked: HashMap<usize, usize>,
    idle_since: f64,
    greeted: bool,
    seen_event: Option<u64>,
    deliveries: Option<u64>,
    /// The minute a skip began, until the island stops running flat out.
    away: Option<u64>,
    /// What was said, newest last, for the hover card.
    log: VecDeque<String>,
}

impl Default for Presence {
    fn default() -> Self {
        Self {
            on: false,
            silent: false,
            line: None,
            quiet_until: 0.,
            told: default(),
            subject: None,
            asked: default(),
            idle_since: 0.,
            greeted: false,
            seen_event: None,
            deliveries: None,
            away: None,
            log: default(),
        }
    }
}

impl Presence {
    pub(crate) fn new(silent: bool) -> Self {
        Self { silent, ..default() }
    }

    fn say(&mut self, now: f64, speaker: usize, fact: Fact, film: bool) {
        self.told.insert(fact.key);
        // Long enough to read at a glance, longer when it offers the way.
        let offer = if fact.go.is_some() { 6. } else { 0. };
        let hold = (4.5 + fact.text.chars().count() as f64 * 0.055).clamp(6., 15.) + offer;
        self.quiet_until = now + hold + if film { FILM_GAP } else { GAP };
        self.idle_since = now + hold;
        self.log.push_back(fact.text.clone());
        while self.log.len() > 6 {
            self.log.pop_front();
        }
        self.line = Some(Said { speaker, text: fact.text, go: fact.go, born: now, hold });
    }

    /// Who is speaking down the link: the speaker, seconds since the line
    /// began, whether its letters are still arriving, and the words.
    pub(crate) fn voice(&self, now: f64) -> Option<(usize, f32, bool, &str)> {
        let said = self.line.as_ref()?;
        let age = now - said.born;
        let typing = age * TYPING < said.text.chars().count() as f64;
        (age <= said.hold).then_some((said.speaker, age as f32, typing, said.text.as_str()))
    }

    /// The line on screen, for tests and the playtest state.
    #[cfg(test)]
    pub(crate) fn current(&self) -> Option<&str> {
        self.line.as_ref().map(|s| s.text.as_str())
    }

    /// The next thing to say about `who`, asked for: walks what is known,
    /// then says so and starts again.
    fn answer(&mut self, feed: &Feed, tanny: usize, who: Option<usize>) -> (usize, Fact) {
        let Some(who) = who else {
            let around = voice::around(feed, tanny);
            let fact = around
                .into_iter()
                .find(|f| !self.told.contains(&f.key))
                .unwrap_or_else(|| voice::own_day(feed, tanny, true));
            return (tanny, fact);
        };
        let (speaker, facts) = voice::about(feed, tanny, who);
        let at = self.asked.entry(who).or_default();
        // Skip what was already volunteered.
        while facts.get(*at).is_some_and(|f| self.told.contains(&f.key)) {
            *at += 1;
        }
        let fact = match facts.into_iter().nth(*at) {
            Some(fact) => {
                *at += 1;
                fact
            }
            None => {
                *at = 0;
                self.told.retain(|k| !voice::belongs(*k, who));
                voice::no_more(feed, speaker, who)
            }
        };
        (speaker, fact)
    }

    /// One frame of Tanny's attention. `now` is real seconds; `subject` is
    /// whoever the viewer is following or the film is on.
    pub(crate) fn attend(
        &mut self,
        feed: &Feed,
        now: f64,
        subject: Option<usize>,
        film: bool,
        driving: bool,
        ask: bool,
    ) {
        let Some(tanny) = voice::tanny(&feed.data) else {
            return;
        };
        if self.silent {
            return;
        }
        if self.line.as_ref().is_some_and(|s| now - s.born > s.hold) {
            self.line = None;
        }
        if self.subject.map(|s| s.0) != subject {
            self.subject = subject.map(|who| (who, now));
            self.idle_since = self.idle_since.max(now);
            // Someone the viewer chose to look at is introduced promptly;
            // the film's own cuts wait out the quiet.
            if !film {
                let clear = self.line.as_ref().map_or(now, |s| s.born + s.hold + 1.5);
                self.quiet_until = self.quiet_until.min(clear);
            }
        }
        // What the bot did is noticed even while nothing is said.
        let newest = feed.view.events.iter().map(|e| e.id).max().unwrap_or(0);
        let since = self.seen_event.replace(newest).unwrap_or(newest);
        let deed = feed
            .view
            .events
            .iter()
            .filter(|e| e.id > since && e.time + 30 >= feed.view.minute)
            .filter_map(|e| voice::deed(feed, e))
            .last();
        let runs = feed.view.rover_deliveries;
        let delivered = self.deliveries.replace(runs).is_some_and(|before| runs > before);
        // A long skip: say what the island did meanwhile, once it stops.
        let skipping = feed.view.stop_at.is_some() || feed.view.speed == u32::MAX;
        let back = match (self.away, skipping) {
            (None, true) => {
                self.away = Some(feed.view.minute);
                None
            }
            (Some(from), false) => {
                self.away = None;
                Some(from)
            }
            _ => None,
        };
        if ask {
            if !self.greeted {
                // The first word is the visitor's. Tanny says hello, and
                // from here on speaks up now and then.
                self.greeted = true;
                self.on = true;
                self.say(now, tanny, voice::greeting(feed, tanny), false);
                self.quiet_until = now + 12.;
                return;
            }
            let (speaker, fact) = self.answer(feed, tanny, subject);
            self.say(now, speaker, fact, false);
            return;
        }
        if !self.on {
            return;
        }
        let fresh = self.line.as_ref().is_some_and(|s| now - s.born < 2.5);
        if !fresh {
            if let Some(fact) = deed {
                return self.say(now, tanny, fact, false);
            }
            if delivered {
                return self.say(now, tanny, voice::delivered(feed, runs), false);
            }
            if let Some(fact) = back.and_then(|from| voice::returned(feed, tanny, from)) {
                return self.say(now, tanny, fact, false);
            }
        }
        if self.line.is_some() || skipping {
            return;
        }
        if !self.greeted {
            return;
        }
        if now < self.quiet_until || driving {
            return;
        }
        match self.subject {
            Some((who, since)) if now - since >= SETTLE => {
                let (speaker, facts) = voice::about(feed, tanny, who);
                if let Some(fact) = facts
                    .into_iter()
                    .take(VOLUNTEERED)
                    .find(|f| !self.told.contains(&f.key))
                {
                    self.say(now, speaker, fact, film);
                }
            }
            None if now - self.idle_since >= IDLE => {
                if let Some(fact) = voice::around(feed, tanny)
                    .into_iter()
                    .find(|f| !self.told.contains(&f.key))
                {
                    self.say(now, tanny, fact, film);
                } else {
                    self.idle_since = now + 60.;
                }
            }
            _ => {}
        }
    }
}

/// A raven's head in a few strokes: hooked beak to the left, three feathers
/// swept back, one eye. `open` drops the lower beak (0 to 1) and lifts the
/// crest; `lit` is the visor display's eye, dark when the display is off.
fn raven(p: &egui::Painter, at: egui::Pos2, size: f32, colour: egui::Color32, open: f32, lit: Option<egui::Color32>) {
    let q = |x: f32, y: f32| at + egui::vec2(x, y) * size;
    // Skull, then the heavy beak with its hook turned down.
    p.circle_filled(q(0.50, 0.52), size * 0.27, colour);
    p.add(egui::Shape::convex_polygon(
        vec![q(0.34, 0.30), q(0.08, 0.50), q(0.0, 0.70), q(0.12, 0.62), q(0.36, 0.62)],
        colour,
        egui::Stroke::NONE,
    ));
    // The lower beak, hinged under the eye.
    let drop = 0.03 + 0.15 * open;
    p.add(egui::Shape::convex_polygon(
        vec![q(0.40, 0.64), q(0.13, 0.66 + drop), q(0.40, 0.78)],
        colour,
        egui::Stroke::NONE,
    ));
    // Feathers: tapered blades swept up and back from the crown.
    for (base, tip) in [((0.56, 0.30), (1.0, 0.0)), ((0.68, 0.40), (1.08, 0.26)), ((0.72, 0.56), (1.02, 0.54))] {
        let (b, t) = (q(base.0, base.1), q(tip.0 - 0.1 * open, tip.1 - 0.12 * open));
        let across = (t - b).normalized().rot90() * size * 0.075;
        p.add(egui::Shape::convex_polygon(vec![b - across, b + across, t], colour, egui::Stroke::NONE));
    }
    match lit {
        Some(glow) => {
            p.circle_filled(q(0.42, 0.46), (size * 0.1).max(1.8), theme::NIGHT);
            p.circle_stroke(q(0.42, 0.46), (size * 0.075).max(1.4), egui::Stroke::new((size * 0.035).max(1.), glow));
        }
        None => {
            p.circle_filled(q(0.40, 0.46), (size * 0.065).max(1.2), theme::NIGHT);
        }
    }
}

pub(crate) fn speak(
    mut contexts: EguiContexts,
    feed: Res<Feed>,
    mut view: ResMut<View>,
    mut watch: ResMut<observer::Watch>,
    mut presence: ResMut<Presence>,
    flight: Res<crate::free_camera::Flight>,
    time: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    screening: Res<crate::screening::Screening>,
) -> Result {
    let ctx = contexts.ctx_mut()?;
    if presence.silent {
        return Ok(());
    }
    let v = &mut *view;
    let now = time.elapsed_secs_f64();
    let driving = v.rover.active;
    let film = watch.cinema && watch.auto;
    let people = feed.data.people.len().min(feed.view.poses.len());
    let subject = watch
        .story_person()
        .or_else(|| (v.follow && v.ferry.is_none()).then_some(v.selected))
        // The inspector's own subject, when that is a person.
        .or_else(|| {
            let open = v.inspect && v.room.is_none() && v.ferry.is_none() && v.peek_ferry.is_none();
            match v.peek {
                Some(crate::finder::Target::Resident(who)) if open => Some(who),
                None if open => Some(v.selected),
                _ => None,
            }
        })
        .filter(|&who| !driving && who < people && feed.data.people[who].is_active());
    let busy = v.menu.is_some() || v.atlas || watch.chronicle.open || screening.showing().is_some();
    let mut ask = !busy && !driving && !ctx.wants_keyboard_input() && keys.just_pressed(KeyCode::KeyY);
    let mut go = None;

    let bounds = ctx.available_rect();
    let shown = presence.line.as_ref().map(|s| {
        let age = now - s.born;
        let fade = (age / 0.25).min((s.hold - age) / 0.6).clamp(0., 1.) as f32;
        let letters = (age * TYPING) as usize;
        (s.speaker, s.text.chars().take(letters).collect::<String>(), s.text.clone(), s.go, fade)
    });
    let top = if driving { 52. } else { 12. };
    if !busy && bounds.width() > 420. {
        let anchor = bounds.right_top() + egui::vec2(-12., top);
        egui::Area::new(egui::Id::new("tanny on the line"))
            .order(egui::Order::Middle)
            .pivot(egui::Align2::RIGHT_TOP)
            .fixed_pos(anchor)
            .show(ctx, |ui| match shown {
                Some((speaker, typed, whole, target, fade)) => {
                    ui.set_opacity(fade);
                    let width = (bounds.width() * 0.42).clamp(260., 430.);
                    let frame = egui::Frame::new()
                        .fill(theme::NIGHT.gamma_multiply(0.92))
                        .corner_radius(10.)
                        .inner_margin(egui::Margin { left: 12, right: 14, top: 9, bottom: 10 });
                    let card = frame.show(ui, |ui| {
                        ui.set_width(width);
                        ui.horizontal(|ui| {
                            let (mark, _) = ui.allocate_exact_size(egui::vec2(28., 24.), egui::Sense::hover());
                            // The mark speaks with the line: beak working while
                            // the letters arrive, the display's eye lit.
                            let arriving = typed.chars().count() < whole.chars().count();
                            let open = if arriving { (now * 13.).sin().abs() as f32 } else { 0. };
                            raven(ui.painter(), mark.min, 24., theme::GLASS, open, Some(theme::LAMP));
                            let name = feed.data.people[speaker].name.as_str();
                            ui.label(egui::RichText::new(name).size(15.).color(theme::GLASS).strong());
                            ui.label(egui::RichText::new("on the line").size(13.).color(theme::FADED));
                        });
                        // Lay out the whole line so the card never changes
                        // size while the letters arrive.
                        let font = egui::FontId::proportional(17.);
                        let full = ui.painter().layout(whole, font.clone(), theme::BRIGHT, width);
                        let (rect, _) = ui.allocate_exact_size(full.size(), egui::Sense::hover());
                        let part = ui.painter().layout(typed, font, theme::BRIGHT, width);
                        ui.painter().galley(rect.min, part, theme::BRIGHT);
                        if let Some(target) = target {
                            ui.add_space(4.);
                            let label = voice::go_label(&feed, target);
                            if ui.add(theme::primary(label)).clicked() {
                                go = Some(target);
                            }
                        }
                    });
                    if card.response.interact(egui::Sense::click()).secondary_clicked() {
                        presence.line = None;
                    }
                }
                None if !driving && !flight.active() => {
                    let chip = egui::Frame::new()
                        .fill(theme::NIGHT.gamma_multiply(0.85))
                        .corner_radius(9.)
                        .inner_margin(egui::Margin::symmetric(9, 5));
                    let response = chip
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let (mark, _) = ui.allocate_exact_size(egui::vec2(24., 20.), egui::Sense::hover());
                                raven(ui.painter(), mark.min, 20., theme::GLASS, 0., None);
                                ui.label(egui::RichText::new("Ask Tanny").size(14.).color(theme::PARCHMENT));
                                ui.label(egui::RichText::new("Y").size(12.).color(theme::FADED));
                            });
                        })
                        .response
                        .interact(egui::Sense::click());
                    if response.clicked() {
                        ask = true;
                    }
                    if response.secondary_clicked() {
                        presence.on = !presence.on;
                    }
                    response.on_hover_ui(|ui| {
                        ui.set_max_width(360.);
                        ui.label("Tanny is the Icon at the other end of your connection. Ask about whoever you are watching, or what is worth seeing.");
                        if !presence.greeted {
                            ui.weak("Tanny keeps quiet until you say something first.");
                        }
                        ui.weak(if presence.on {
                            "Right-click: speak only when asked."
                        } else {
                            "Speaking only when asked. Right-click to let Tanny speak up."
                        });
                        for line in presence.log.iter().rev().take(4) {
                            ui.add_space(4.);
                            ui.label(egui::RichText::new(line).color(theme::FADED).size(13.));
                        }
                    });
                }
                None => {}
            });
    }
    if let Some(target) = go {
        presence.line = None;
        match target {
            Go::Person(who) if who < people => navigation::go(
                v,
                &feed,
                &mut watch,
                navigation::Destination::Follow(who, None),
                navigation::Source::WatchActivity,
            ),
            Go::Room(room) if room < feed.data.rooms.len() => navigation::go(
                v,
                &feed,
                &mut watch,
                navigation::Destination::Room(room, 26.),
                navigation::Source::WatchActivity,
            ),
            _ => {}
        }
    }
    presence.attend(&feed, now, subject, film, driving, ask);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feed() -> Feed {
        Feed::at(42, 2 * 1440 + 12 * 60 + 20)
    }

    #[test]
    fn tanny_waits_to_be_spoken_to_then_says_who_you_are_watching_and_answers_when_asked() {
        let feed = feed();
        let tanny = voice::tanny(&feed.data).expect("Tanny lives on the island");
        let mut p = Presence::default();
        // Left alone, Tanny says nothing at all, however long you watch.
        for t in [0.5, 2., 30., 120.] {
            p.attend(&feed, t, None, false, false, false);
            assert!(p.current().is_none(), "unasked at {t}");
            assert!(p.voice(t).is_none());
        }
        // The first word is yours; the answer is a greeting.
        p.attend(&feed, 121., None, false, false, true);
        let hello = p.current().expect("a greeting").to_owned();
        assert!(hello.contains("Tanny"), "{hello}");
        let (speaker, _, typing, words) = p.voice(121.2).expect("Tanny is speaking");
        assert_eq!((speaker, typing, words), (tanny, true, hello.as_str()));
        assert!(!p.voice(121. + 10.).is_some_and(|said| said.2), "the letters have all arrived");
        let mut p = Presence { on: true, greeted: true, ..default() };

        // Someone ordinary, followed for a while after the greeting clears.
        let who = (0..feed.data.people.len())
            .find(|&i| feed.data.people[i].machine.is_none() && feed.data.people[i].is_active() && feed.data.people[i].age > 20)
            .unwrap();
        let mut t = 40.;
        p.attend(&feed, t, Some(who), false, false, false);
        assert!(p.current().is_none(), "a subject is held a moment first");
        t += SETTLE + 0.1;
        p.attend(&feed, t, Some(who), false, false, false);
        let intro = p.current().expect("who this is").to_owned();
        let name = &feed.data.people[who].name;
        assert!(intro.contains(name.as_str()), "{intro}");

        // Asking walks on through what is known and never repeats itself
        // until it has said there is no more.
        let mut heard = vec![intro];
        for _ in 0..40 {
            t += 1.;
            p.attend(&feed, t, Some(who), false, false, true);
            let line = p.current().unwrap().to_owned();
            if line == voice::no_more(&feed, tanny, who).text {
                break;
            }
            assert!(!heard.contains(&line), "said twice: {line}");
            heard.push(line);
        }
        assert!(heard.len() >= 3, "{heard:?}");
        for line in &heard {
            assert!(!line.contains("  ") && !line.contains(" ."), "{line}");
            assert!(line.len() < 260, "too long for a glance: {line}");
        }
    }

    /// The whole island, most of it generated people with little written
    /// about them: nothing said of anyone may trail off or run long.
    #[test]
    fn every_line_about_everyone_on_the_island_is_a_whole_sentence() {
        let sim = sim_core::Sim::new(42, sim_core::ISLAND);
        let feed = Feed::from_sim(42, sim, 1440 + 13 * 60);
        let tanny = voice::tanny(&feed.data).unwrap();
        let mut lines = 0;
        for who in 0..feed.data.people.len() {
            if !feed.data.people[who].is_active() {
                continue;
            }
            let (_, facts) = voice::about(&feed, tanny, who);
            assert!(facts.len() >= 2, "{}", feed.data.people[who].name);
            for f in facts {
                let t = &f.text;
                assert!(
                    !t.contains("  ") && !t.contains(" .") && !t.contains(" ,") && !t.contains("..")
                        && !t.contains(": .") && !t.contains("for .") && t.len() < 260
                        && t.ends_with(['.', '!', '?']),
                    "{t}"
                );
                lines += 1;
            }
        }
        assert!(lines > 800, "{lines}");
        for f in voice::around(&feed, tanny) {
            assert!(!f.text.contains("  ") && f.text.ends_with(['.', '!', '?']), "{}", f.text);
        }
    }

    /// A reading aid: what Tanny has to say of a dozen people nobody wrote.
    /// `cargo test -p sim_preview presence::tests::roll_call -- --ignored --nocapture`
    #[test]
    #[ignore = "a reading aid, not a check"]
    fn roll_call() {
        let sim = sim_core::Sim::new(42, sim_core::ISLAND);
        let feed = Feed::from_sim(42, sim, 1440 + 13 * 60);
        let tanny = voice::tanny(&feed.data).unwrap();
        for who in (sim_core::VILLAGE..sim_core::ISLAND).step_by(19) {
            println!("== {}", feed.data.people[who].name);
            for f in voice::about(&feed, tanny, who).1 {
                println!("   {}", f.text);
            }
        }
    }

    #[test]
    fn an_icon_you_follow_speaks_for_itself_and_tanny_knows_itself() {
        let feed = feed();
        let tanny = voice::tanny(&feed.data).unwrap();
        let (speaker, facts) = voice::about(&feed, tanny, tanny);
        assert_eq!(speaker, tanny);
        assert!(facts[0].text.contains("me"), "{}", facts[0].text);
        let jetty = feed.data.people.iter().position(|p| p.name == "Jetty").unwrap();
        let (speaker, facts) = voice::about(&feed, tanny, jetty);
        assert_eq!(speaker, jetty);
        assert!(facts.len() >= 3);
    }

    #[test]
    fn tanny_remarks_on_what_the_bot_did_and_on_coming_back() {
        let feed = feed();
        let tanny = voice::tanny(&feed.data).unwrap();
        let mut p = Presence::default();
        p.attend(&feed, 2., None, false, false, false);
        // A delivery lands while the greeting is still young: it waits its
        // turn rather than cutting Tanny off mid-sentence.
        assert!(voice::delivered(&feed, 1).text.contains("First delivery"));
        assert_ne!(voice::delivered(&feed, 2).key, voice::delivered(&feed, 3).key);
        let back = voice::returned(&feed, tanny, 0).expect("two days away is worth a word");
        assert!(back.text.starts_with("There you are. You were gone two days."), "{}", back.text);
        assert!(voice::returned(&feed, tanny, feed.view.minute - 30).is_none());
        // Something the bot did, as the sim writes it.
        let mut e = feed.view.events.last().expect("the village has had a morning").clone();
        e.payload = sim_core::Payload::Bot;
        e.kind = "bot scared the seals".into();
        // Whatever the borrowed event said, this one is about the visitor's bot.
        e.detail = "The visiting delivery bot sent the seals into the water.".into();
        let line = voice::deed(&feed, &e).expect("Tanny saw").text;
        assert!(line.contains("seals"), "{line}");
        e.kind = "bot round".into();
        assert!(voice::deed(&feed, &e).is_none(), "the town's own bots are not the visitor's doing");
        // A kitchen's bot pushed out of a rut is logged under the same name
        // as the visitor's own rescue. Only the visitor's is theirs to hear.
        e.kind = "pushed the bot free".into();
        e.detail = "Someone found the visiting delivery bot in a rut, and pushed it free.".into();
        assert!(voice::deed(&feed, &e).expect("the visitor's own rescue").text.contains("pushed you free"));
        let town = feed.view.town_bots.first().expect("the kitchens keep bots");
        e.detail = format!("Someone found {} in a rut, and pushed it free.", town.name);
        assert!(voice::deed(&feed, &e).is_none(), "a kitchen bot's rescue is not the visitor's");
        e.kind = "decorated the bot".into();
        assert!(voice::deed(&feed, &e).is_none(), "nor is a ribbon on a kitchen bot");
    }

    #[test]
    fn quiet_when_switched_off_but_still_answers() {
        let feed = feed();
        let mut p = Presence { on: false, ..default() };
        for t in 0..200 {
            p.attend(&feed, t as f64, Some(3), false, false, false);
            assert!(p.current().is_none());
        }
        p.attend(&feed, 201., Some(3), false, false, true);
        assert!(p.current().is_some());
    }

    #[test]
    fn suggestions_lead_somewhere_real() {
        for minute in [2 * 1440 + 740, 3 * 1440 + 17 * 60, 4 * 1440 + 9 * 60] {
            let feed = Feed::at(42, minute);
            let tanny = voice::tanny(&feed.data).unwrap();
            for fact in voice::around(&feed, tanny) {
                match fact.go {
                    Some(Go::Person(who)) => assert!(feed.data.people[who].is_active()),
                    Some(Go::Room(room)) => assert!(room < feed.data.rooms.len()),
                    None => {}
                }
                assert!(!fact.text.is_empty());
            }
        }
    }
}
