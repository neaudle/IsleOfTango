//! The usual place, empty (`sim_core::habits`): a regular looking round for
//! someone who is not there, on air, and the trail from that look to the one
//! who was missed.
//!
//! The regular knows only the empty place. Stories shows exactly that, and
//! offers the one thing the regular cannot do from where they stand: go and
//! see. Following the trail lands on the missing one, wherever they really
//! are, and only then says what their own decision recorded. After that
//! the open question is whether the regular will ask.
use crate::bridge::Frame;
use sim_core::{Content, Event, Payload, habits::Missed};

/// How long after the look the regular still counts as looking, in island
/// minutes.
const LOOKING: u64 = 50;

/// The trail the viewer is on: which noticing, and who it leads to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Trail {
    pub serial: u32,
    pub who: usize,
    pub by: usize,
}

/// How long the remark is being said, then how long it stays up, in real
/// seconds.
const SAYING: f32 = 4.5;
const SAID: f32 = 10.;
/// How long after the look a viewer arriving still hears it, in island minutes.
const HEARD: u64 = 10;

static HELD: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// For a rehearsal (`rehearse.rs`): hold the remark this many seconds in,
/// however long the still takes to set up.
pub(crate) fn hold(seconds: f32) {
    HELD.store(seconds.to_bits(), std::sync::atomic::Ordering::Relaxed);
}

/// The remark being made to an empty place right now: who is making it,
/// the words, and how many real seconds ago it began for this viewer.
/// Nobody is looking round while deep in talk with someone else.
pub(crate) fn voice(frame: &Frame) -> Option<(usize, &str, f32)> {
    use std::sync::Mutex;
    use std::time::Instant;
    static BEGAN: Mutex<Option<(u32, Instant)>> = Mutex::new(None);
    let m = frame.missed.iter().rev().find(|m| {
        m.asked.is_none()
            && (m.at..=m.at + HEARD).contains(&frame.minute)
            && frame
                .poses
                .get(m.by)
                .is_some_and(|pose| !matches!(pose.act, sim_core::Act::Talk | sim_core::Act::Assist | sim_core::Act::Travel))
    })?;
    let mut began = BEGAN.lock().ok()?;
    let start = match *began {
        Some((serial, start)) if serial == m.serial => start,
        _ => {
            let start = Instant::now();
            *began = Some((m.serial, start));
            start
        }
    };
    let held = f32::from_bits(HELD.load(std::sync::atomic::Ordering::Relaxed));
    let age = if held > 0. { held } else { start.elapsed().as_secs_f32() };
    (age < SAID).then(|| (m.by, m.said.first().map_or("", |line| line.text.as_str()), age))
}

/// The same remark as a cue for the body: a question put to nobody.
pub(crate) fn cue(frame: &Frame) -> Option<(usize, crate::cast::acting::Cue)> {
    use crate::cast::acting::{Cue, Part, Tone};
    let (who, _, age) = voice(frame)?;
    let part = if age < SAYING { Part::Speaking } else { Part::Spoke };
    Some((who, Cue { part, tone: Tone::Ask, age, with: None }))
}

fn first(d: &Content, who: usize) -> &str {
    d.people[who].name.split_whitespace().next().unwrap_or("")
}

/// The noticing this event is, if it is one.
pub(crate) fn of_event<'a>(frame: &'a Frame, event: &Event) -> Option<&'a Missed> {
    let Payload::Habit { serial } = event.payload else {
        return None;
    };
    (event.kind == "missed").then(|| frame.missed.iter().find(|m| m.serial == serial))?
}

/// The regular is still at the place, the look is recent and nobody has
/// asked yet.
pub(super) fn looking(frame: &Frame, event: &Event) -> bool {
    of_event(frame, event).is_some_and(|m| {
        m.asked.is_none()
            && frame.minute <= m.at + LOOKING
            && frame.poses.get(m.by).is_some_and(|pose| {
                pose.room == event.room
                    && !matches!(pose.act, sim_core::Act::Travel | sim_core::Act::Sleep | sim_core::Act::Wake)
            })
    })
}

/// The noticing a search just landed on: by this regular, this minute.
pub(super) fn landed(event: &Event, who: usize, minute: u64) -> bool {
    matches!(event.payload, Payload::Habit { .. })
        && event.kind == "missed"
        && event.actor == who
        && event.time + 2 >= minute
}

/// The question about this resident that today's viewer could follow up:
/// they noticed, or they are the one missed. Newest first.
pub(crate) fn about(frame: &Frame, who: usize) -> Option<&Missed> {
    frame
        .missed
        .iter()
        .rev()
        .find(|m| (m.by == who || m.who == who) && frame.minute < m.at + 1440)
}

/// What the regular knows, for under their name: the words they said, and
/// what the habit was.
pub(super) fn caption(d: &Content, m: &Missed) -> String {
    let said = m.said.first().map_or("", |line| line.text.as_str());
    let place = if m.usual == d.household_room(d.people[m.who].home) {
        "at home".to_string()
    } else {
        "here".to_string()
    };
    format!(
        "“{said}” {} has been {place} at {} for {} days running.",
        first(d, m.who),
        sim_core::habits::hour_words(m.hour),
        m.run
    )
}

/// How far the trail leads, in a few words, for the button.
pub(crate) fn how_far(d: &Content, m: &Missed) -> String {
    if d.district(m.usual) != d.district(m.instead.room) {
        return "across the water".into();
    }
    match m.walk {
        Some(0..=2) => "close by".into(),
        Some(walk) => format!("{walk} minutes' walk"),
        None => "no road there".into(),
    }
}

/// What the trail found: where the missing one is and what their own
/// decision says of it.
pub(crate) fn found(d: &Content, frame: &Frame, m: &Missed) -> String {
    let name = first(d, m.who);
    let usual = d.rooms[m.usual].spoken();
    let home = m.instead.room == d.household_room(d.people[m.who].home);
    let place = if home { "at home".to_string() } else { format!("at {}", d.rooms[m.instead.room].spoken()) };
    // The record is of the moment they were missed. If they have moved on
    // since, say so instead of describing a room they have left.
    let still = frame.poses.get(m.who).is_some_and(|pose| {
        d.household_room(pose.room) == m.instead.room
            || pose.room == m.instead.room
            || (pose.act == sim_core::Act::Travel && pose.dest == m.instead.room)
    });
    let mut text = if still {
        // What they are doing this minute, in the island's usual words.
        let now = super::news::doing(d, frame, m.who);
        format!("Not at {usual} today. {name} {}.", now.trim_end_matches('.'))
    } else {
        format!("Not at {usual} today: {name} was {place}, {}.", m.instead.doing(d))
    };
    if let Some(because) = &m.instead.because {
        text.push(' ');
        text.push_str(because);
    }
    text
}

/// What became of the question, once it is no longer open.
pub(crate) fn outcome(d: &Content, frame: &Frame, m: &Missed) -> Option<String> {
    if m.asked.is_some() {
        let answer = m.answer.iter().rev().nth(1).map_or("", |line| line.text.as_str());
        return Some(format!("{} asked. “{answer}”", first(d, m.by)));
    }
    (frame.minute >= m.at + 3 * 1440).then(|| format!("{} never did ask.", first(d, m.by)))
}
