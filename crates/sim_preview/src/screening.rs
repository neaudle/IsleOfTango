//! A story from the Chronicle shown again as a short film.
//!
//! Each spoken moment a told story stands on was kept whole when it
//! happened (`bridge::takes`). A showing puts those moments back on screen
//! one after another: the island as it stood that minute, the camera where
//! a film would stand for the people in it, their own words in order. The
//! live island waits meanwhile and is given back untouched at the end.
use crate::{
    View,
    bridge::{Cmd, Feed, Take},
    navigation,
    observer::Watch,
};
use bevy::prelude::*;
use sim_core::stories::Told;

/// Seconds the place and the hour stand alone before anyone speaks.
pub(crate) const SLUG: f64 = 2.6;
/// Seconds a scene is held after its last line.
pub(crate) const TAIL: f64 = 2.8;
/// Seconds a cut takes to come up out of the dark.
pub(crate) const FADE: f64 = 0.45;

/// Seconds a line is given: time to say it and to read it.
pub(crate) fn line_seconds(text: &str) -> f64 {
    (1.5 + text.chars().count() as f64 * 0.05).clamp(2.4, 5.2)
}

/// Where a scene is at a moment of its own clock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Beat {
    /// The place and the hour.
    Slug,
    /// This line is being said, for this many seconds so far.
    Line(usize, f64),
    /// The last line has been said and the scene is held.
    Held,
    /// Time for the next scene.
    Over,
}

/// The beat `t` seconds into a scene with these lines.
pub(crate) fn beat(lines: &[sim_core::Line], t: f64) -> Beat {
    if t < SLUG {
        return Beat::Slug;
    }
    let mut from = SLUG;
    for (at, line) in lines.iter().enumerate() {
        let until = from + line_seconds(&line.text);
        if t < until {
            return Beat::Line(at, t - from);
        }
        from = until;
    }
    if t < from + TAIL { Beat::Held } else { Beat::Over }
}

/// When line `at` of a scene begins on its clock.
fn line_start(lines: &[sim_core::Line], at: usize) -> f64 {
    SLUG + lines[..at.min(lines.len())].iter().map(|line| line_seconds(&line.text)).sum::<f64>()
}

pub(crate) struct Showing {
    pub told: Told,
    pub scenes: Vec<Take>,
    /// Moments the story cites that were never kept.
    pub missing: usize,
    pub at: usize,
    /// Real time the scene on screen began, moved along while held.
    since: f64,
    /// The last frame's real time, to hold the clock while paused.
    seen: f64,
    pub held: bool,
    /// The scene has cut away to the other person in it, who was somewhere
    /// else at that minute.
    pub aside: Option<usize>,
    /// The line the camera last cut for; one past the last line is the
    /// listener's reaction.
    framed: Option<usize>,
    /// Every scene has been shown: the story stands on screen in words.
    pub ended: bool,
    /// The island's pace before the showing, to give back.
    resume: u32,
    /// Play stories was running: it goes on afterwards.
    touring: bool,
    /// The Chronicle as it stood when the showing began, to pick the next
    /// story from: a take carries none.
    tales: std::sync::Arc<crate::chronicle::stories::Tales>,
}

impl Showing {
    pub fn scene(&self) -> &Take {
        &self.scenes[self.at]
    }

    /// Everyone the scene on screen is between.
    pub fn cast(&self) -> Vec<usize> {
        let event = &self.scene().event;
        let mut cast = vec![event.actor];
        cast.extend(event.peer);
        cast.extend(event.said.iter().map(|line| line.who));
        cast.sort_unstable();
        cast.dedup();
        cast
    }

    /// Seconds into the scene on screen.
    pub fn clock(&self, now: f64) -> f64 {
        now - self.since
    }

    pub fn beat(&self, now: f64) -> Beat {
        if self.ended {
            Beat::Held
        } else if self.aside.is_some() {
            if self.clock(now) < MEANWHILE { Beat::Held } else { Beat::Over }
        } else {
            beat(&self.scene().event.said, self.clock(now))
        }
    }

    /// The cut this beat asks for, if it has not been made: the first line
    /// is said in the opening shot of the place, each later one close on
    /// whoever says it, and the scene is held on the one who heard the last.
    fn close_up(&self, beat: Beat) -> Option<(usize, usize)> {
        if self.aside.is_some() {
            return None;
        }
        let take = self.scene();
        let said = &take.event.said;
        let (line, who) = match beat {
            Beat::Line(at, _) if at > 0 => (at, said[at].who),
            Beat::Held if said.len() > 1 => {
                let last = said.last()?.who;
                (said.len(), said.iter().rev().map(|line| line.who).find(|&who| who != last)?)
            }
            _ => return None,
        };
        // Only people who are in the scene: a voice from elsewhere keeps the shot.
        let poses = &take.frame.poses;
        let there = poses.get(who)?.room == poses.get(take.event.actor)?.room;
        (self.framed != Some(line) && there).then_some((line, who))
    }

    /// The other person in the scene, when they were not there: the friend
    /// who forgot, the neighbour the bowl was left for.
    fn elsewhere(&self) -> Option<usize> {
        let take = self.scene();
        let (actor, peer) = (take.event.actor, take.event.peer?);
        let poses = &take.frame.poses;
        let (a, b) = (poses.get(actor)?, poses.get(peer)?);
        let apart = a.room != b.room && take.data.people.get(peer)?.is_active();
        (apart && peer != actor && self.aside.is_none()).then_some(peer)
    }
}

/// Seconds the film stays with the one who was somewhere else.
pub(crate) const MEANWHILE: f64 = 5.;

/// The story being shown again, if one is.
#[derive(Resource, Default)]
pub struct Screening(Option<Showing>, pub(crate) Option<Order>, Option<f64>);

/// What a button or key asks of the showing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Order {
    Leave,
    Again,
    Skip,
    Hold,
    /// On to another story that was kept.
    Another,
}

impl Screening {
    pub(crate) fn showing(&self) -> Option<&Showing> {
        self.0.as_ref()
    }

    /// Whether any moment of `told` can be shown again.
    pub(crate) fn filmed(told: &Told, filmed: &std::collections::BTreeSet<u64>) -> bool {
        told.cited.iter().any(|id| filmed.contains(id))
    }

    /// Begin showing `told`. False when none of it was kept or the
    /// player is at the wheel.
    pub(crate) fn start(&mut self, told: Told, feed: &mut Feed, v: &mut View, watch: &mut Watch, now: f64) -> bool {
        if v.rover.active || v.embodiment.is_some() {
            return false;
        }
        if let Some(old) = &self.0 {
            // Straight from one film into another: the island is already waiting.
            let resume = old.resume;
            return self.begin(told, feed, v, now, resume);
        }
        let people = feed.data.people.len();
        if scenes(&told, feed, people).0.is_empty() {
            return false;
        }
        let resume = feed.view.speed;
        if resume != 0 {
            let _ = feed.input.try_send(Cmd::Rate(0));
        }
        // One stop for Back: the page the player was reading.
        navigation::mark(v, watch);
        let touring = watch.auto;
        watch.stop_tour(v);
        watch.auto = false;
        watch.chronicle.open = false;
        v.finder.open = false;
        v.quiet_ui = false;
        let begun = self.begin(told, feed, v, now, resume);
        if let Some(show) = &mut self.0 {
            show.touring = touring;
        }
        begun
    }

    fn begin(&mut self, told: Told, feed: &mut Feed, v: &mut View, now: f64, resume: u32) -> bool {
        let touring = self.0.as_ref().is_some_and(|old| old.touring);
        let tales = self.0.as_ref().map_or_else(|| feed.view.tales.clone(), |old| old.tales.clone());
        let (scenes, missing) = scenes(&told, feed, feed.data.people.len());
        if scenes.is_empty() {
            return false;
        }
        self.0 = Some(Showing {
            told, scenes, missing, at: 0, since: now, seen: now, held: false, aside: None, framed: None, ended: false, resume, touring, tales,
        });
        self.cut(feed, v, now);
        true
    }

    /// Put the scene `at` on screen from its beginning.
    fn cut(&mut self, feed: &mut Feed, v: &mut View, now: f64) {
        let Some(show) = &mut self.0 else { return };
        show.since = if show.held { now - 2. * FADE } else { now };
        show.seen = now;
        show.ended = false;
        show.aside = None;
        show.framed = None;
        let take = show.scene().clone();
        if let Some(clock) = &take.frame.take_clock
            && let Ok(mut clock) = clock.lock()
        {
            *clock = std::time::Instant::now();
        }
        let (who, with) = (take.event.actor, take.event.peer);
        feed.screened = Some(take);
        feed.refresh();
        navigation::film_pair(v, feed, who, with);
    }

    /// Move the showing along. Call once a frame with real time.
    pub(crate) fn run(&mut self, feed: &mut Feed, v: &mut View, now: f64) {
        if self.0.is_some()
            && let Some(t) = self.2.take()
        {
            self.freeze(t);
        }
        let Some(show) = &mut self.0 else { return };
        if show.held || show.ended {
            // A held scene does not lose its place.
            show.since += now - show.seen;
        }
        show.seen = now;
        if show.ended {
            return;
        }
        let beat = show.beat(now);
        if beat == Beat::Over {
            self.next(feed, v, now);
        } else if let Some((line, who)) = show.close_up(beat) {
            show.framed = Some(line);
            navigation::film_beat(v, feed, who, 1);
        }
    }

    /// On to the next line, or the next scene after the last.
    pub(crate) fn skip(&mut self, feed: &mut Feed, v: &mut View, now: f64) {
        let Some(show) = &mut self.0 else { return };
        if show.ended {
            return;
        }
        let lines = &show.scene().event.said;
        let upcoming = match show.beat(now) {
            _ if show.aside.is_some() => None,
            Beat::Slug => Some(0),
            Beat::Line(at, _) => Some(at + 1),
            Beat::Held | Beat::Over => None,
        };
        match upcoming.filter(|&at| at < lines.len()) {
            Some(at) => show.since = now - line_start(lines, at),
            None => self.next(feed, v, now),
        }
    }

    fn next(&mut self, feed: &mut Feed, v: &mut View, now: f64) {
        let Some(show) = &mut self.0 else { return };
        if let Some(other) = show.elsewhere() {
            // Meanwhile: the same minute, where the other one was.
            show.aside = Some(other);
            // A held showing is not left standing in the dark of the cut.
            show.since = if show.held { now - 2. * FADE } else { now };
            navigation::film(v, feed, other);
        } else if show.at + 1 < show.scenes.len() {
            show.at += 1;
            self.cut(feed, v, now);
        } else {
            show.ended = true;
        }
    }

    /// The story to show after this one: the next older one that was kept,
    /// and round to the newest again.
    pub(crate) fn another(&self, feed: &Feed) -> Option<Told> {
        let show = self.0.as_ref()?;
        let filmed = feed.takes.lock().ok()?.filmed();
        // Two stories told from the same kept moments are one film: the
        // crowd turned back at the quay is told once per pair.
        let shots = |t: &Told| -> Vec<u64> {
            t.cited.iter().copied().filter(|id| filmed.contains(id)).collect()
        };
        let mine = shots(&show.told);
        let mut kept: Vec<(&Told, Vec<u64>)> = vec![];
        for told in show.tales.published().filter(|t| Self::filmed(t, &filmed)) {
            let its = shots(told);
            let same = told.category == show.told.category && told.opening == show.told.opening;
            if !same && its == mine {
                continue;
            }
            if !kept.iter().any(|(_, k)| *k == its) {
                kept.push((told, its));
            }
        }
        let kept: Vec<&Told> = kept.into_iter().map(|(told, _)| told).collect();
        let here = kept
            .iter()
            .position(|k| k.category == show.told.category && k.opening == show.told.opening);
        let next = here.map_or(0, |at| (at + 1) % kept.len().max(1));
        kept.get(next).filter(|_| Some(next) != here).map(|told| (*told).clone())
    }

    /// Hold the scene where it is, or let it go on.
    pub(crate) fn hold(&mut self) {
        if let Some(show) = &mut self.0 {
            show.held = !show.held;
        }
    }

    /// Rig only: stand still `t` seconds into the scene on screen.
    fn freeze(&mut self, t: f64) {
        if let Some(show) = &mut self.0 {
            show.since = show.seen - t;
            show.held = true;
        }
    }

    /// From the first scene again.
    pub(crate) fn again(&mut self, feed: &mut Feed, v: &mut View, now: f64) {
        if let Some(show) = &mut self.0 {
            show.at = 0;
            show.held = false;
            self.cut(feed, v, now);
        }
    }

    /// Give the live island back, at the view and pace it was left at.
    pub(crate) fn leave(&mut self, feed: &mut Feed, v: &mut View, watch: &mut Watch) {
        let Some(show) = self.0.take() else { return };
        feed.screened = None;
        feed.refresh();
        navigation::back(v, feed, watch);
        // Back never restarts the tour by itself; a showing only borrowed it.
        watch.auto = show.touring;
        if show.resume != 0 {
            let _ = feed.input.try_send(Cmd::Rate(show.resume));
        }
    }
}

/// A development rig for looking at a showing in the windowless playtest,
/// which cannot click. While `screening.txt` exists in the working
/// directory (git ignores it), each change of its one line is an order:
/// `show N` shows the Nth newest story that was kept (0 is the newest),
/// `skip`, `hold`, `again`, `another` and `leave` do what the buttons do,
/// and `at 4.5` (alone, or after `show N`) holds the scene that many
/// seconds in. Add any
/// other word after the order to give it again. Nothing reads the file
/// outside a playtest session.
pub(crate) fn rig(
    link: Option<Res<crate::playtest::Link>>,
    mut screening: ResMut<Screening>,
    feed: Res<Feed>,
    mut view: ResMut<View>,
    mut last: Local<String>,
) {
    if link.is_none() {
        return;
    }
    let Ok(order) = std::fs::read_to_string("screening.txt") else { return };
    if order == *last {
        return;
    }
    *last = order.clone();
    let mut words = order.split_whitespace();
    match words.next() {
        Some("show") => {
            let nth = words.next().and_then(|n| n.parse::<usize>().ok()).unwrap_or(0);
            let filmed = feed.takes.lock().map(|takes| takes.filmed()).unwrap_or_default();
            let mut kept: Vec<Told> =
                feed.view.tales.published().filter(|t| Screening::filmed(t, &filmed)).cloned().collect();
            kept.dedup_by(|a, b| a.opening == b.opening && a.category == b.category);
            println!("screening: {} of {} stories can be shown ({} takes)", kept.len(),
                feed.view.tales.published().count(), filmed.len());
            match kept.into_iter().nth(nth) {
                Some(told) => {
                    println!("screening: {} ({:?})", told.headline, told.cited);
                    view.screen = Some(told);
                }
                None => println!("screening: no such story"),
            }
        }
        Some("skip") => screening.1 = Some(Order::Skip),
        Some("hold") => screening.1 = Some(Order::Hold),
        Some("again") => screening.1 = Some(Order::Again),
        Some("leave") => screening.1 = Some(Order::Leave),
        Some("another") => screening.1 = Some(Order::Another),
        Some("at") => screening.2 = Some(words.next().and_then(|t| t.parse().ok()).unwrap_or(0.)),
        _ => {}
    }
    // `show 2 at 7.5` in one order: the playtest is slow between looks.
    if words.next() == Some("at") {
        screening.2 = words.next().and_then(|t| t.parse().ok());
    }
}

/// The kept moments of `told`, oldest first, and how many it cites that
/// cannot be shown: never kept, or kept when fewer people lived here.
fn scenes(told: &Told, feed: &Feed, people: usize) -> (Vec<Take>, usize) {
    let Ok(store) = feed.takes.lock() else { return (vec![], told.cited.len()) };
    let scenes: Vec<Take> = told
        .cited
        .iter()
        .filter_map(|&id| store.get(id))
        .filter(|take| take.frame.poses.len() >= people && take.data.people.len() >= people)
        .collect();
    let missing = told.cited.len() - scenes.len();
    (scenes, missing)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim_core::Line;

    fn lines(texts: &[&str]) -> Vec<Line> {
        texts.iter().enumerate().map(|(i, text)| Line { who: i % 2, text: (*text).into() }).collect()
    }

    #[test]
    fn a_scene_opens_on_the_place_then_gives_each_line_its_time() {
        let said = lines(&["Coming down to the boats?", "After supper. I have the nets to see to first, and the lamp."]);
        assert_eq!(beat(&said, 0.), Beat::Slug);
        assert_eq!(beat(&said, SLUG + 0.5), Beat::Line(0, 0.5));
        // A long line is held longer than a short one, within bounds.
        let (short, long) = (line_seconds(&said[0].text), line_seconds(&said[1].text));
        assert!(short >= 2.4 && long > short && long <= 5.2);
        assert!(matches!(beat(&said, SLUG + short + 0.1), Beat::Line(1, _)));
        assert_eq!(beat(&said, SLUG + short + long + 0.1), Beat::Held);
        assert_eq!(beat(&said, SLUG + short + long + TAIL + 0.1), Beat::Over);
        assert_eq!(line_start(&said, 1), SLUG + short);
        // Nothing said: the place, a breath, and on.
        assert_eq!(beat(&[], SLUG + 0.1), Beat::Held);
    }

    #[test]
    fn a_told_story_is_shown_where_it_happened_and_the_island_given_back() {
        let minute = 3 * 1440;
        let mut feed = Feed::from_sim_filmed(42, sim_core::Sim::new(42, sim_core::VILLAGE), minute);
        let filmed = feed.takes.lock().unwrap().filmed();
        let told = feed
            .view
            .tales
            .published()
            .find(|t| Screening::filmed(t, &filmed))
            .cloned()
            .expect("a story of the last day was kept");
        let (mut v, mut watch, mut screening) = (View::default(), Watch::default(), Screening::default());
        let before = (v.aim, v.span, v.follow, v.selected);
        assert!(screening.start(told.clone(), &mut feed, &mut v, &mut watch, 0.));

        // The island on screen is the minute of the first kept moment, and
        // the camera is with whoever it happened to.
        let take = screening.showing().unwrap().scene().clone();
        assert!(told.cited.contains(&take.event.id));
        assert!(std::sync::Arc::ptr_eq(&feed.view, &take.frame));
        assert!(feed.view.minute >= take.event.time && feed.view.minute <= take.event.time + 1);
        assert!(feed.view.minute < minute && feed.view.speed == 1);
        assert!(v.follow && v.selected == take.event.actor);
        // The live island cannot take the screen back meanwhile.
        feed.refresh();
        assert!(std::sync::Arc::ptr_eq(&feed.view, &take.frame));

        // It plays through every kept scene by itself and ends on the story.
        let (mut now, mut seen) = (0., vec![]);
        while !screening.showing().unwrap().ended {
            now += 0.25;
            screening.run(&mut feed, &mut v, now);
            let at = screening.showing().unwrap().scene().event.id;
            if seen.last() != Some(&at) {
                seen.push(at);
            }
            assert!(now < 600., "the showing never ended");
        }
        let scenes: Vec<u64> = screening.showing().unwrap().scenes.iter().map(|take| take.event.id).collect();
        assert_eq!(seen, scenes);
        assert!(scenes.windows(2).all(|pair| pair[0] < pair[1]), "oldest first");

        screening.leave(&mut feed, &mut v, &mut watch);
        assert!(screening.showing().is_none() && feed.screened.is_none());
        assert_eq!(feed.view.minute, minute);
        assert_eq!((v.aim, v.span, v.follow, v.selected), before);
    }
}
