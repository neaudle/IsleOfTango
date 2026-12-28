//! A story from the Chronicle shown again as a short film.
//!
//! Each moment a told story stands on was kept whole when it happened
//! (`bridge::takes`). A showing puts those moments back on screen one after
//! another: the island as it stood that minute, the camera where a film
//! would stand for the people in it, their own words in order. The told
//! story itself is laid over the picture a sentence at a time (`Script`):
//! what led to a scene while the lens closes on the place, how it came out
//! while it draws back. The viewer can follow a participant into the present. The live
//! island waits meanwhile and is given back untouched at the end.
use crate::{
    View,
    bridge::{Cmd, Feed, Take},
    navigation,
    observer::Watch,
};
use bevy::prelude::*;
use sim_core::stories::Told;

/// Seconds the place and the hour stand alone before anyone speaks: long
/// enough for whoever came up to the other to walk the last steps.
pub(crate) const SLUG: f64 = 3.2;
/// Seconds of those the walk in takes.
const ARRIVE: f64 = 2.9;
/// Seconds the film stays on how the two parted.
pub(crate) const PARTING: f64 = 5.5;

/// Someone walking into a scene being shown again: where the film has
/// them this instant, instead of where they stood when they spoke.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Entrance {
    pub at: Vec3,
    pub heading: Option<f64>,
    pub walking: bool,
}
pub type Entrances = std::sync::Mutex<std::collections::HashMap<usize, Entrance>>;

/// Whether `who` is walking into the scene on screen.
pub(crate) fn entering(feed: &Feed, who: usize) -> Option<Entrance> {
    feed.entrances.try_lock().ok()?.get(&who).copied()
}

/// The last steps of whoever came up to speak: from a little way off,
/// along the line between the two, to where they stood.
#[derive(Clone, Copy, Debug)]
struct Arrival {
    who: usize,
    from: Vec3,
    to: Vec3,
    outdoor: bool,
}

impl Arrival {
    /// The one who spoke first walked up to the other (`sim_core::dialogue`
    /// has it so). Only for two people standing a few steps apart in one
    /// place: nobody is walked through a wall, out of a chair or off a boat.
    fn of(feed: &Feed, take: &Take) -> Option<Self> {
        let (who, peer) = (take.event.actor, take.event.peer?);
        let poses = &take.frame.poses;
        let (a, b) = (poses.get(who)?, poses.get(peer)?);
        let standing = a.act == sim_core::Act::Talk
            && a.seat.is_none()
            && a.hall_chair.is_none()
            && a.voyage.is_none()
            && feed.fleet.passenger(who).is_none();
        if who == peer || a.room != b.room || !standing || take.data.people.get(who)?.machine.is_some() {
            return None;
        }
        let (to, other) = (crate::location(feed, who), crate::location(feed, peer));
        let gap = Vec3::new(to.x - other.x, 0., to.z - other.z);
        let apart = gap.length();
        if !(0.5..9.).contains(&apart) {
            return None;
        }
        let outdoor = take.data.rooms.get(a.room)?.outdoor;
        let back = if outdoor { 4. } else { 1.4 };
        let from = to + gap / apart * back;
        // Whoever walks up to someone to speak stops beside them, not
        // three paces off.
        let mut to = to;
        if apart > NEAR + 0.6
            && let Some(mut near) = beside(&take.data, a.room, other, to)
        {
            near.y = to.y;
            if outdoor {
                near = crate::ground_walker(feed, near);
            }
            to = near;
        }
        floor_free(&take.data, a.room, from).then_some(Self { who, from, to, outdoor })
    }

    /// Where they are `t` seconds into the scene, while still on the way.
    fn at(&self, feed: &Feed, t: f64) -> Option<Entrance> {
        if t >= ARRIVE {
            return None;
        }
        // A steady walk that eases over the last step.
        let k = (t / ARRIVE).clamp(0., 1.) as f32;
        let k = 1. - (1. - k).powf(1.6);
        let mut at = self.from.lerp(self.to, k);
        if self.outdoor {
            at = crate::ground_walker(feed, at);
        }
        let step = self.to - self.from;
        Some(Entrance { at, heading: Some(f64::from(step.z.atan2(step.x))), walking: true })
    }

    /// Where they stand once they have come up, turned the way they came.
    fn stood(&self) -> Entrance {
        let step = self.to - self.from;
        Entrance { at: self.to, heading: Some(f64::from(step.z.atan2(step.x))), walking: false }
    }
}

/// How far from the listener someone held for their lines stands.
const NEAR: f32 = 1.5;

/// Whether someone could stand at `at` in `room`: inside its walls and
/// clear of everything on its floor. Open ground is always free.
fn floor_free(d: &sim_core::Content, room: usize, at: Vec3) -> bool {
    clear_floor(d, room)(at)
}

/// The same test for many places in one room: its furniture is laid out
/// once.
pub(crate) fn clear_floor(d: &sim_core::Content, room: usize) -> impl Fn(Vec3) -> bool + use<> {
    let r = &d.rooms[room];
    let open = r.outdoor || r.building == "outside";
    let solids = if open { Vec::new() } else { crate::furniture::solids(d, room) };
    let turn = crate::scene::facing(d, room).inverse();
    let middle = crate::scene::center(r);
    let half = Vec2::new(r.width as f32, r.depth as f32) / 2. - Vec2::splat(0.45);
    move |at: Vec3| {
        if open {
            return true;
        }
        let local = turn * (at - middle);
        let p = Vec2::new(local.x, local.z);
        if p.x.abs() > half.x || p.y.abs() > half.y {
            return false;
        }
        solids.iter().all(|(foot, _)| {
            let reach = foot.half_size() + Vec2::splat(0.32);
            let off = (p - foot.center()).abs();
            off.x > reach.x || off.y > reach.y
        })
    }
}

/// Clear floor a couple of steps from `other`, as near as can be to the
/// side `from` lies on.
fn beside(d: &sim_core::Content, room: usize, other: Vec3, from: Vec3) -> Option<Vec3> {
    let gap = Vec3::new(from.x - other.x, 0., from.z - other.z);
    let ahead = gap.z.atan2(gap.x);
    // Fan out from the straight line, a little either way at a time.
    (0..9)
        .flat_map(|k| [k as f32, -(k as f32)])
        .flat_map(|k| [(k, NEAR), (k, NEAR - 0.35), (k, NEAR + 0.4)])
        .map(|(k, reach)| {
            let angle = ahead + k * 0.38;
            other + Vec3::new(angle.cos(), 0., angle.sin()) * reach
        })
        .find(|&at| floor_free(d, room, at))
}

/// The people of a scene who had already set off by the minute it was
/// kept: the island moves on within the minute, so whoever spoke and left
/// is filmed leaving. Each is held where the walk began, turned to the
/// other, until the last line has been heard; then the walk is let go and
/// is the scene's parting.
fn stays(feed: &Feed, take: &Take) -> Vec<(usize, Entrance)> {
    let poses = &take.frame.poses;
    let mut cast = vec![take.event.actor];
    cast.extend(take.event.peer.filter(|&peer| peer != take.event.actor));
    cast.retain(|&who| who < poses.len() && who < take.data.people.len());
    let spots: Vec<Vec3> = cast.iter().map(|&who| crate::location(feed, who)).collect();
    let mut held = vec![];
    for (n, &who) in cast.iter().enumerate() {
        let pose = &poses[who];
        let afoot = pose.act == sim_core::Act::Travel
            && pose.voyage.is_none()
            && feed.fleet.passenger(who).is_none()
            && take.data.people[who].machine.is_none();
        // Someone only standing and waiting turns to whoever they are with,
        // where they stand.
        let waiting = pose.act == sim_core::Act::Wait
            && pose.seat.is_none()
            && pose.hall_chair.is_none()
            && pose.voyage.is_none()
            && feed.fleet.passenger(who).is_none()
            && take.data.people[who].machine.is_none();
        if !afoot && !waiting {
            continue;
        }
        // The other one, when they were in the same place to be spoken to.
        let other = cast
            .iter()
            .enumerate()
            .find(|&(m, &them)| m != n && poses[them].room == pose.room)
            .map(|(m, _)| spots[m]);
        let mut at = spots[n];
        let mut heading = None;
        if let Some(other) = other {
            let gap = Vec3::new(at.x - other.x, 0., at.z - other.z);
            let apart = gap.length();
            if apart > 0.3 {
                // Words are said beside the one they are for, not from the
                // door: a couple of steps off, on the side they left by,
                // where there is floor to stand on.
                if (afoot || (waiting && n == 0))
                    && apart > NEAR + 0.6
                    && let Some(mut near) = beside(&take.data, pose.room, other, at)
                {
                    near.y = at.y;
                    if take.data.rooms[pose.room].outdoor {
                        near = crate::ground_walker(feed, near);
                    }
                    at = near;
                }
                heading = Some(f64::from((other.z - at.z).atan2(other.x - at.x)));
            }
        }
        held.push((who, Entrance { at, heading, walking: false }));
    }
    held
}
/// Seconds the place stands alone before the story begins to be told.
pub(crate) const LEAD_IN: f64 = 2.2;

/// Seconds a sentence of the story stays up: time to read it.
pub(crate) fn read_seconds(text: &str) -> f64 {
    (1.6 + text.chars().count() as f64 * 0.055).clamp(3.2, 9.)
}

/// Seconds a run of told sentences takes.
pub(crate) fn told_seconds(lines: &[String]) -> f64 {
    lines.iter().map(|line| read_seconds(line)).sum()
}

/// The sentence being told `t` seconds into a run of them, and how far
/// through its own time it is (0 to 1).
pub(crate) fn telling(lines: &[String], t: f64) -> Option<(&str, f64)> {
    let mut from = 0.;
    for line in lines {
        let long = read_seconds(line);
        if t >= from && t < from + long {
            return Some((line, (t - from) / long));
        }
        from += long;
    }
    None
}

/// The told story cut for the film: what is told over the picture before
/// each scene, and what is told after the last. Sentences that only quote
/// what a kept scene says aloud are left to the people in it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Script {
    pub leads: Vec<Vec<String>>,
    pub tail: Vec<String>,
}

/// `story` in sentences. Words being quoted are never split.
fn sentences(story: &str) -> Vec<String> {
    let chars: Vec<char> = story.chars().collect();
    let (mut out, mut from, mut quoted) = (vec![], 0, false);
    for (at, &c) in chars.iter().enumerate() {
        match c {
            '“' => quoted = true,
            '”' => quoted = false,
            _ => {}
        }
        let stop = matches!(c, '.' | '!' | '?') && !quoted
            || c == '”' && at > 0 && matches!(chars[at - 1], '.' | '!' | '?');
        let last = at + 1 == chars.len();
        if last || stop && chars[at + 1].is_whitespace() {
            let sentence: String = chars[from..=at].iter().collect();
            let sentence = sentence.trim();
            if !sentence.is_empty() {
                out.push(sentence.to_string());
            }
            from = at + 1;
        }
    }
    out
}

impl Script {
    /// Cut `story` round scenes that say these lines.
    pub(crate) fn of(story: &str, scenes: &[&[sim_core::Line]]) -> Self {
        let mut script = Self { leads: vec![vec![]; scenes.len()], tail: vec![] };
        let quotes = |k: usize, sentence: &str| {
            scenes[k].iter().any(|line| line.text.chars().count() > 3 && sentence.contains(line.text.as_str()))
        };
        // Told sentences wait here for the next scene one of them quotes.
        let mut waiting: Vec<String> = vec![];
        let mut next = 0;
        for sentence in sentences(story) {
            // The same words passed on again lead into the next scene.
            let passed_on = sentence.contains(": “") && next < scenes.len() && quotes(next, &sentence);
            if next > 0 && quotes(next - 1, &sentence) && !passed_on {
                // Said aloud in the scene just shown.
                continue;
            }
            match (next..scenes.len()).find(|&k| quotes(k, &sentence)) {
                Some(k) => {
                    script.leads[k].append(&mut waiting);
                    // “Tali told Jen Hsu: …” leads into the scene with who
                    // told whom, and leaves the words to Tali.
                    if let Some((head, _)) = sentence.split_once(": “") {
                        script.leads[k].push(format!("{head}."));
                    }
                    next = k + 1;
                }
                None => waiting.push(sentence),
            }
        }
        script.tail = waiting;
        // A story that quotes nobody is still told round its scenes: all
        // but its last sentence before them, the last one after.
        if next == 0 && !scenes.is_empty() {
            let keep = usize::from(script.tail.len() > 1);
            let cut = script.tail.len() - keep;
            script.leads[0] = script.tail.drain(..cut).collect();
        }
        script
    }
}

/// Out of doors a shot across two people can stand on either side of them.
/// Take the side that looks out over falling ground: the water beyond a
/// quay, the town below a hill, rather than the bank behind.
fn outlook(feed: &Feed, v: &mut View, cast: &[usize]) {
    let ground = crate::free_camera::floor(feed);
    let beyond = |yaw: f32| {
        let along = -(Quat::from_rotation_y(yaw) * Vec3::Z);
        [20f32, 45., 80., 130., 200.]
            .iter()
            .map(|far| {
                let at = v.aim + along * *far;
                ground(at.x, at.z)
            })
            .sum::<f32>()
            / 5.
    };
    let round = v.yaw + std::f32::consts::PI;
    let room = feed.view.poses[v.selected].room;
    let eye = crate::observer::sight::eye(v.aim, v.zoom, round, v.tilt);
    if beyond(round) + 1.5 < beyond(v.yaw) && crate::observer::sight::lost(feed, room, cast, eye) == 0 {
        v.yaw = round;
    }
}

/// A slow move of the lens: in on a place while its story begins, back
/// from the people as it ends.
#[derive(Clone, Copy, Debug)]
struct Dolly {
    from: f32,
    to: f32,
    start: f64,
    seconds: f64,
}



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
    /// The scene has gone on to how the two parted, a few minutes later,
    /// and the camera is with this one of them.
    pub parting: Option<usize>,
    /// Whoever is walking into the scene on screen.
    arrival: Option<Arrival>,
    /// Whoever had already set off, held where they spoke (`stays`).
    stays: Vec<(usize, Entrance)>,
    /// The line the camera last cut for; one past the last line is the
    /// listener's reaction.
    framed: Option<usize>,
    /// Every scene has been shown: the film stands on its last picture.
    pub ended: bool,
    /// The told story, cut round the scenes.
    pub script: Script,
    /// The place stands on screen while the story is told up to this scene.
    pub opening: bool,
    /// The last of the story is being told over the last picture.
    pub closing: bool,
    /// This part of the film went on from the last without a cut.
    pub seamless: bool,
    /// How much the settled shot of this scene takes in.
    lens: f32,
    dolly: Option<Dolly>,
    /// The island's pace before the showing, to give back.
    resume: u32,
    /// Play stories was running: it goes on afterwards.
    touring: bool,
    cinema: bool,
    pub channel: usize,
    pub next: Option<Told>,
    /// The Chronicle as it stood when the showing began, to pick the next
    /// story from: a take carries none.
    tales: std::sync::Arc<crate::chronicle::stories::Tales>,
}

/// Newest first. Multiple accounts of the same incident can cite the
/// same footage. Offer it once, even across the island and personal lists.
pub(crate) fn films<'a>(
    tales: &'a crate::chronicle::stories::Tales, feed: &Feed, who: Option<usize>,
) -> Vec<&'a Told> {
    programme(tales, feed, who).0
}

/// Also return the playable event IDs, including those from alternate
/// accounts of the same footage in a resident's history.
pub(crate) fn programme<'a>(
    tales: &'a crate::chronicle::stories::Tales, feed: &Feed, who: Option<usize>,
) -> (Vec<&'a Told>, std::collections::BTreeSet<u64>) {
    let mut playable = std::collections::BTreeSet::new();
    let mut candidates: Vec<_> = tales.published()
        .filter(|t| who.is_none_or(|id| t.involves(id))).collect();
    candidates.sort_by_key(|t| std::cmp::Reverse((t.last, t.opening)));
    let Ok(store) = feed.takes.lock() else { return (vec![], playable) };
    let filmed = store.filmed();
    let mut seen = std::collections::HashSet::new();
    let mut footage = std::collections::HashSet::new();
    candidates.retain(|t| {
        if !Screening::filmed(t, &filmed) {
            return false;
        }
        let shots: Vec<_> = t.cited.iter().filter_map(|&id| store.get(id))
            .filter_map(|take| playable_take(feed, take))
            .map(|take| {
                playable.insert(take.event.id);
                (take.event.time, take.event.room)
            }).collect();
        !shots.is_empty() && seen.insert((t.category, t.opening)) && footage.insert((t.category, shots))
    });
    (candidates, playable)
}

impl Showing {
    fn find_next(&mut self, feed: &Feed) {
        // Move forward in this person's history. Never wrap or change
        // residents when their last recorded story ends.
        self.next = films(&self.tales, feed, Some(self.channel)).into_iter().rev()
            .find(|t| t.last > self.told.last && !t.cited.iter().any(|id| self.told.cited.contains(id)))
            .cloned();
    }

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
        let told = |lines: &[String], lead: f64| {
            if self.clock(now) < lead + told_seconds(lines) { Beat::Held } else { Beat::Over }
        };
        if self.ended {
            Beat::Held
        } else if self.opening {
            told(&self.script.leads[self.at], LEAD_IN)
        } else if self.closing {
            told(&self.script.tail, 0.)
        } else if self.parting.is_some() {
            if self.clock(now) < PARTING { Beat::Held } else { Beat::Over }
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
        if self.aside.is_some() || self.parting.is_some() || self.opening || self.closing {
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
        // Only someone who was spoken of or to: a silent moment stays
        // with the one it is filmed on.
        if take.event.said.is_empty() {
            return None;
        }
        let poses = &take.frame.poses;
        let (a, b) = (poses.get(actor)?, poses.get(peer)?);
        let apart = a.room != b.room && take.data.people.get(peer)?.is_active();
        (apart && peer != actor && self.aside.is_none()).then_some(peer)
    }

    /// Whoever was held mid-walk for their lines, as against only turned.
    fn afoot(&self) -> Option<&(usize, Entrance)> {
        let poses = &self.scene().frame.poses;
        self.stays.iter().find(|(who, _)| poses[*who].act == sim_core::Act::Travel)
    }

    /// Whom to stay with for the parting, if it was filmed: whoever set off
    /// first, else whoever had turned to something else.
    fn leaver(&self) -> Option<usize> {
        if let Some((who, _)) = self.afoot() {
            return Some(*who);
        }
        let take = self.scene();
        let after = take.after.as_ref()?;
        let mut cast = vec![take.event.actor];
        cast.extend(take.event.peer.filter(|&peer| peer != take.event.actor));
        cast.retain(|&who| who < after.poses.len() && who < take.frame.poses.len());
        let walking = |who: &usize| after.poses[*who].act == sim_core::Act::Travel;
        let turned = |who: &usize| after.poses[*who].act != take.frame.poses[*who].act;
        cast.iter().copied().find(walking).or_else(|| cast.iter().copied().find(turned))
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
    Live(usize),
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
        let requested = v.screen_subject.take();
        if v.rover.active || v.embodiment.is_some() {
            return false;
        }
        if let Some(old) = &self.0 {
            // Straight from one film into another: the island is already waiting.
            let resume = old.resume;
            return self.begin(told, feed, v, now, resume);
        }
        if scenes(&told, feed).0.is_empty() {
            return false;
        }
        let resume = feed.view.speed;
        if resume != 0 {
            let _ = feed.input.try_send(Cmd::Rate(0));
        }
        // One stop for Back: the page the player was reading.
        navigation::mark(v, watch);
        let touring = watch.auto;
        let cinema = watch.cinema;
        let subject = requested.or_else(|| watch.story_person()).or_else(|| v.follow.then_some(v.selected));
        watch.stop_tour(v);
        watch.auto = false;
        watch.chronicle.open = false;
        v.finder.open = false;
        v.quiet_ui = false;
        let begun = self.begin(told, feed, v, now, resume);
        if let Some(show) = &mut self.0 {
            show.touring = touring;
            show.cinema = cinema;
            if let Some(who) = subject.filter(|&who| show.told.involves(who)) {
                show.channel = who;
            }
            show.find_next(feed);
        }
        begun
    }

    fn begin(&mut self, told: Told, feed: &mut Feed, v: &mut View, now: f64, resume: u32) -> bool {
        let touring = self.0.as_ref().is_some_and(|old| old.touring);
        let tales = self.0.as_ref().map_or_else(|| feed.view.tales.clone(), |old| old.tales.clone());
        let (scenes, missing) = scenes(&told, feed);
        if scenes.is_empty() {
            return false;
        }
        let said: Vec<&[sim_core::Line]> = scenes.iter().map(|take| take.event.said.as_slice()).collect();
        let script = Script::of(&told.story, &said);
        let channel = self.0.as_ref().map(|old| old.channel)
            .filter(|&who| told.involves(who)).unwrap_or(scenes[0].event.actor);
        let cinema = self.0.as_ref().is_some_and(|old| old.cinema);
        let continuing = self.0.is_some();
        self.0 = Some(Showing {
            channel, cinema, next: None,
            told, scenes, missing, at: 0, since: now, seen: now, held: false, aside: None, parting: None, arrival: None,
            stays: vec![], framed: None, ended: false, script, opening: false, closing: false, seamless: false,
            lens: 0., dolly: None, resume, touring, tales,
        });
        if continuing && let Some(show) = &mut self.0 {
            show.find_next(feed);
        }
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
        show.parting = None;
        show.arrival = None;
        show.stays.clear();
        show.framed = None;
        show.opening = false;
        show.closing = false;
        show.seamless = false;
        show.dolly = None;
        let take = show.scene().clone();
        if let Some(clock) = &take.frame.take_clock
            && let Ok(mut clock) = clock.lock()
        {
            *clock = std::time::Instant::now();
        }
        let (who, with) = (take.event.actor, take.event.peer);
        // The shot is set for where they stood to speak; the one who came
        // up to the other then walks into it.
        if let Ok(mut entering) = feed.entrances.lock() {
            entering.clear();
        }
        feed.screened = Some(take.clone());
        feed.refresh();
        show.stays = stays(feed, &take);
        Self::walk_in(show, feed, now);
        // The shot is set for where they end up standing.
        let arrival = Arrival::of(feed, &take);
        if let Some(arrival) = &arrival {
            show.stays.push((arrival.who, arrival.stood()));
            Self::walk_in(show, feed, now);
        }
        navigation::film_pair(v, feed, who, with);
        if take.data.rooms.get(take.event.room).is_some_and(|r| r.outdoor) {
            outlook(feed, v, &show.cast());
        }
        show.arrival = arrival;
        show.lens = v.zoom;
        // The story so far is told over the place, from further off.
        let told = told_seconds(&show.script.leads[show.at]);
        if told > 0. {
            show.opening = true;
            let wide = if take.data.rooms.get(take.event.room).is_some_and(|r| r.outdoor) { 3.4 } else { 1.7 };
            let seconds = LEAD_IN + told;
            show.dolly = Some(Dolly { from: show.lens * wide, to: show.lens * 1.5, start: show.since, seconds });
            v.zoom = show.lens * wide;
            v.span = v.zoom;
        }
        Self::walk_in(show, feed, now);
    }

    /// Put whoever is arriving where the scene's clock has them.
    fn walk_in(show: &Showing, feed: &Feed, now: f64) {
        let Ok(mut entering) = feed.entrances.lock() else { return };
        entering.clear();
        // Once the scene has gone on to the parting, everyone is let go.
        if show.parting.is_some() {
            return;
        }
        entering.extend(show.stays.iter().copied());
        if show.ended || show.aside.is_some() || show.closing {
            return;
        }
        // Nobody sets off until the story has been told up to here.
        let clock = if show.opening { 0. } else { show.clock(now) };
        if let Some(arrival) = &show.arrival
            && let Some(step) = arrival.at(feed, clock)
        {
            entering.insert(arrival.who, step);
        }
    }

    /// Move the showing along. Call once a frame with real time.
    pub(crate) fn run(&mut self, feed: &mut Feed, v: &mut View, now: f64) {
        if self.0.is_some()
            && let Some(t) = self.2.take()
        {
            self.freeze(t);
        }
        let Some(show) = &mut self.0 else { return };
        if show.held {
            // A held scene does not lose its place.
            show.since += now - show.seen;
            if let Some(dolly) = &mut show.dolly {
                dolly.start += now - show.seen;
            }
        }
        show.seen = now;
        Self::walk_in(show, feed, now);
        if let Some(dolly) = show.dolly {
            let k = ((now - dolly.start) / dolly.seconds).clamp(0., 1.) as f32;
            // Steady, easing to rest.
            let eased = 1. - (1. - k) * (1. - k);
            v.zoom = dolly.from * (dolly.to / dolly.from).powf(eased);
            v.span = v.zoom;
            if k >= 1. {
                show.dolly = None;
            }
        }
        if show.ended {
            return;
        }
        let beat = show.beat(now);
        if beat == Beat::Over {
            self.next(feed, v, now);
        } else if let Some((line, who)) = show.close_up(beat) {
            show.framed = Some(line);
            let event = &show.scene().event;
            let other = if who == event.actor { event.peer } else { Some(event.actor) };
            navigation::film_face(v, feed, who, other);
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
            _ if show.aside.is_some() || show.parting.is_some() || show.opening || show.closing => None,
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
        if show.opening {
            // The story has been told up to here: now it happens. The lens
            // closes the rest of the way while whoever comes up walks in.
            show.opening = false;
            show.seamless = true;
            show.since = now;
            show.dolly = Some(Dolly { from: v.zoom, to: show.lens, start: now, seconds: 1.6 });
            return;
        }
        if show.closing {
            show.ended = true;
            show.since = now;
            return;
        }
        if show.parting.is_none()
            && let Some(other) = show.elsewhere()
        {
            // Meanwhile: the same minute, where the other one was.
            show.aside = Some(other);
            show.seamless = false;
            show.dolly = None;
            // A held showing is not left standing in the dark of the cut.
            show.since = if show.held { now - 2. * FADE } else { now };
            navigation::film(v, feed, other);
        } else if show.parting.is_none()
            && let Some(who) = show.leaver()
        {
            // Afterwards: how the two parted. Whoever had set off within
            // the minute is let go from where they spoke; otherwise the
            // island is shown a few minutes on, when one of them turned
            // away. Either runs on in its own time, so a walker walks.
            show.parting = Some(who);
            show.aside = None;
            show.seamless = false;
            show.dolly = None;
            show.since = if show.held { now - 2. * FADE } else { now };
            let mut take = show.scene().clone();
            if show.afoot().is_none()
                && let Some(after) = take.after.clone()
            {
                take.frame = after;
            }
            if let Some(clock) = &take.frame.take_clock
                && let Ok(mut clock) = clock.lock()
            {
                *clock = std::time::Instant::now();
            }
            if let Ok(mut entering) = feed.entrances.lock() {
                entering.clear();
            }
            feed.screened = Some(take);
            feed.refresh();
            navigation::film(v, feed, who);
        } else if show.at + 1 < show.scenes.len() {
            show.at += 1;
            self.cut(feed, v, now);
        } else if !show.script.tail.is_empty() {
            // How it came out, told while the lens draws back: from whoever
            // is walking away if the parting was filmed, else from the two
            // of them where they stood.
            show.closing = true;
            show.seamless = show.parting.is_some();
            if show.parting.is_none() {
                let (who, with) = (show.scene().event.actor, show.scene().event.peer);
                show.aside = None;
                show.since = if show.held { now - 2. * FADE } else { now };
                navigation::film_pair(v, feed, who, with);
            } else {
                show.since = now;
            }
            let outdoor = show.scene().data.rooms.get(show.scene().event.room).is_some_and(|r| r.outdoor);
            if outdoor && show.parting.is_none() {
                outlook(feed, v, &show.cast());
            }
            let seconds = told_seconds(&show.script.tail) + 1.;
            let from = v.zoom;
            show.dolly = Some(Dolly { from, to: from * if outdoor { 2.6 } else { 1.5 }, start: now, seconds });
            v.span = from;
        } else {
            show.ended = true;
            show.since = now;
        }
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
        if let Ok(mut entering) = feed.entrances.lock() {
            entering.clear();
        }
        feed.screened = None;
        feed.refresh();
        navigation::back(v, feed, watch);
        // Back never restarts the tour by itself; a showing only borrowed it.
        watch.auto = show.touring;
        watch.cinema = show.cinema;
        if show.resume != 0 {
            let _ = feed.input.try_send(Cmd::Rate(show.resume));
        }
    }
}

/// A development rig for looking at a showing in the windowless playtest,
/// which cannot click. While `screening.txt` exists in the working
/// directory (git ignores it), each change of its one line is an order:
/// `show N` shows the Nth newest story that was kept (0 is the newest),
/// `find WORD` the newest whose headline has that word in it, `list`
/// writes every story and the lines of its kept scenes to
/// `target/screening-list.txt`,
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
    // The Chronicle as it stands now: while a film is on, the frame on
    // screen is an old one.
    let tales = screening.showing().map_or_else(|| feed.view.tales.clone(), |show| show.tales.clone());
    let filmed = feed.takes.lock().map(|takes| takes.filmed()).unwrap_or_default();
    match words.next() {
        Some("show") => {
            let nth = words.next().and_then(|n| n.parse::<usize>().ok()).unwrap_or(0);
            let mut kept: Vec<Told> = tales.published().filter(|t| Screening::filmed(t, &filmed)).cloned().collect();
            kept.dedup_by(|a, b| a.opening == b.opening && a.category == b.category);
            view.screen = kept.into_iter().nth(nth);
        }
        Some("find") => {
            let word = words.next().unwrap_or_default().to_lowercase();
            view.screen = tales
                .published()
                .find(|t| Screening::filmed(t, &filmed) && t.headline.to_lowercase().contains(&word))
                .cloned();
        }
        Some("list") => {
            let mut out = String::new();
            if let Ok(store) = feed.takes.lock() {
                for t in tales.published() {
                    let said: Vec<usize> =
                        t.cited.iter().filter_map(|&id| store.get(id)).map(|take| take.event.said.len()).collect();
                    out += &format!("{:?} of {} day {} [{}] {}\n", said, t.cited.len(), t.day + 1, t.category, t.headline);
                }
            }
            let _ = std::fs::write("target/screening-list.txt", out);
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
    if words.find(|word| *word == "at").is_some() {
        screening.2 = words.next().and_then(|t| t.parse().ok());
    }
}

/// A moment nobody spoke in is written down wherever its doer happened to
/// be, and a meal left at a door may be logged while the giver is out at
/// the nets. Film whoever of the two is on land; open sea is no picture.
fn playable_take(feed: &Feed, mut take: Take) -> Option<Take> {
    let people = feed.data.people.len();
    if take.frame.poses.len() < people || take.data.people.len() < people {
        return None;
    }
    if !take.event.said.is_empty() {
        return Some(take);
    }
    let afloat = |who: usize| {
        take.frame.poses.get(who).is_none_or(|pose| {
            let at = crate::scene::center(&take.data.rooms[pose.room]);
            pose.voyage.is_some()
                || (crate::terrain::surface(&feed.ground, f64::from(at.x), f64::from(at.z)) as f32) < crate::water::LEVEL
        })
    };
    if !afloat(take.event.actor) {
        return Some(take);
    }
    let other = take.event.peer.filter(|&peer| peer != take.event.actor && !afloat(peer))?;
    take.event.peer = Some(take.event.actor);
    take.event.actor = other;
    take.event.room = take.frame.poses[other].room;
    Some(take)
}

/// The kept moments of `told`, oldest first, and how many it cites that
/// cannot be shown: never kept, or kept when fewer people lived here.
fn scenes(told: &Told, feed: &Feed) -> (Vec<Take>, usize) {
    let Ok(store) = feed.takes.lock() else { return (vec![], told.cited.len()) };
    let scenes: Vec<Take> = told
        .cited
        .iter()
        .filter_map(|&id| store.get(id))
        .filter_map(|take| playable_take(feed, take))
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
    fn the_story_is_told_round_what_its_people_say_aloud() {
        let said = lines(&["They said it would blow. I thought I'd beat it.", "I heard it too."]);
        let story = "Rika and Len each came down to cross, and found the wind too strong. Both had heard \
            the warning. Rika said, “They said it would blow. I thought I'd beat it.” Len answered, \
            “I heard it too.” They walked back up together, a little better friends for it.";
        let script = Script::of(story, &[&said]);
        assert_eq!(script.leads[0].len(), 2);
        assert!(script.leads[0][1].starts_with("Both had heard"));
        assert_eq!(script.tail, ["They walked back up together, a little better friends for it."]);
        // A second scene takes what is told between the two.
        let later = lines(&["Sorry about the quay."]);
        let story = format!("{story} Next morning Len came round. Len said, “Sorry about the quay.” That was that.");
        let script = Script::of(&story, &[&said, &later]);
        assert_eq!(script.leads[1].len(), 2);
        assert_eq!(script.tail, ["That was that."]);
        // Nobody quoted: told before the scene, the last sentence after.
        let script = Script::of("Ivo waited an hour. Nobody came. He went home.", &[&said]);
        assert_eq!((script.leads[0].len(), script.tail.len()), (2, 1));
        let script = Script::of("Ivo waited an hour.", &[&said]);
        assert_eq!((script.leads[0].len(), script.tail.len()), (1, 0));
        // Each sentence has its time, one after another.
        let told = &script.leads[0];
        assert_eq!(telling(told, 0.5).map(|(text, _)| text), Some("Ivo waited an hour."));
        assert_eq!(telling(told, told_seconds(told) + 0.1), None);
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
        // A refresh keeps the old frame while the island is publishing, as
        // a draw would, and takes the live one on the next.
        for _ in 0..200 {
            if feed.view.minute == minute {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
            feed.refresh();
        }
        assert_eq!(feed.view.minute, minute);
        assert_eq!((v.aim, v.span, v.follow, v.selected), before);
    }

    /// The game opens with a falling-out that has been going round for
    /// days, and it can be watched: the row, then each telling of it where
    /// it was said, with the account told between them.
    #[test]
    fn word_going_round_is_a_film_of_its_tellings() {
        // Which day word first gets round moves with everything else the
        // island does, so look for the day rather than name it.
        let (mut feed, told) = (3..=9)
            .find_map(|day| {
                let minute = day * 1440 + 740;
                let feed = Feed::from_sim_filmed(42, sim_core::Sim::new(42, sim_core::EVERYONE), minute);
                let told = feed
                    .view
                    .tales
                    .published()
                    .find(|t| t.category == "Word going round" && t.cited.len() >= 2)
                    .cloned()?;
                Some((feed, told))
            })
            .expect("word of a quarrel has got round within ten days");
        let filmed = feed.takes.lock().unwrap().filmed();
        assert!(told.cited.len() >= 2 && told.cited.iter().all(|id| filmed.contains(id)), "{told:?}");
        let (mut v, mut watch, mut screening) = (View::default(), Watch::default(), Screening::default());
        assert!(screening.start(told.clone(), &mut feed, &mut v, &mut watch, 0.));
        let show = screening.showing().unwrap();
        assert_eq!(show.scenes.len(), told.cited.len());
        // Every scene after the row has the news said aloud in it, and the
        // account leads into each and closes on how things stand.
        for take in &show.scenes[1..] {
            assert!(take.event.said.iter().any(|l| l.text.contains("fallen out")), "{:?}", take.event.said);
        }
        assert!(show.script.leads.iter().all(|lead| !lead.is_empty()), "{:?}", show.script);
        assert!(!show.script.tail.is_empty());
    }
}
