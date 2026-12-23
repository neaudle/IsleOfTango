//! The Workshop feeder outage at Relay Yard, told as one cause chain.
//!
//! Every stage the kernel writes (outage, diagnosis, part collected, part
//! installed, restored, work resumed) names the stage before it with a typed
//! `Follows` link, and every shift the outage moved names the outage with a
//! `Disrupted` link. This producer walks those links only: nothing is matched
//! by time, place or wording, so the chain News shows is the one the Log's
//! "What led to this" traces.
//!
//! The chain is history. Whether the Workshop has power *now* comes from the
//! live grid and is passed in separately, so a view can set the two apart.
use super::{Status, Story, Target};
use sim_core::{Causal, Event, Payload, Why};

/// How long a finished outage stays on the News front page.
pub const RESOLVED_FOR: u64 = 2 * 1440;

pub struct PowerStory<'a> {
    pub story: Story,
    /// The outage, then each later stage in the order the links give.
    pub steps: Vec<&'a Event>,
    /// Shifts the outage moved, oldest first.
    pub shifts: Vec<&'a Event>,
    /// Where the feeder failed and was mended.
    pub site: usize,
    /// The room that lost power.
    pub workshop: usize,
    /// The live answer: whether the Workshop has power at this minute.
    pub powered_now: bool,
}

impl PowerStory<'_> {
    pub fn outage(&self) -> &Event {
        self.steps[0]
    }
    pub fn latest(&self) -> &Event {
        self.steps[self.steps.len() - 1]
    }
    /// Whether this event is told by the card, so a plain News row would
    /// repeat it.
    pub fn owns(&self, event: &Event) -> bool {
        self.steps
            .iter()
            .chain(&self.shifts)
            .any(|e| e.id == event.id)
    }
}

fn feeder(e: &Event) -> Option<(usize, usize)> {
    match e.payload {
        Payload::FeederRepair { site, workshop, .. } if e.system == "power" => {
            Some((site, workshop))
        }
        _ => None,
    }
}

fn stage(e: &Event) -> bool {
    feeder(e).is_some() && e.kind != "changed shift"
}

/// The latest feeder outage in `events` and what the record links to it.
/// `powered_now` is the grid's present answer for the Workshop; `worker` is
/// the resident doing repair work at this minute, if any; `now` is the frame
/// minute. A finished outage is dropped once it is [`RESOLVED_FOR`] old.
pub fn power_story(
    events: &[Event],
    powered_now: bool,
    worker: Option<usize>,
    now: u64,
) -> Option<PowerStory<'_>> {
    let outage = events
        .iter()
        .filter(|e| stage(e) && e.kind == "outage")
        .max_by_key(|e| e.id)?;
    let (site, workshop) = feeder(outage)?;
    let mut steps = vec![outage];
    loop {
        let last = steps[steps.len() - 1].id;
        let next = events
            .iter()
            .filter(|e| e.id > last && stage(e) && e.cause(last).why == Why::Follows)
            .min_by_key(|e| e.id);
        match next {
            Some(e) => steps.push(e),
            None => break,
        }
    }
    let mut shifts: Vec<&Event> = events
        .iter()
        .filter(|e| feeder(e).is_some() && e.cause(outage.id).why == Why::Disrupted)
        .collect();
    shifts.sort_by_key(|e| e.id);
    shifts.dedup_by_key(|e| e.id);

    let latest = steps[steps.len() - 1];
    let (status, target) = if powered_now {
        if now.saturating_sub(latest.time) > RESOLVED_FOR {
            return None;
        }
        (Status::Resolved, Target::Place(workshop))
    } else if let Some(who) = worker {
        (Status::Live, Target::Resident(who))
    } else {
        (Status::Waiting, Target::Place(site))
    };
    Some(PowerStory {
        story: Story {
            id: outage.id,
            status,
            target: Some(target),
        },
        steps,
        shifts,
        site,
        workshop,
        powered_now,
    })
}
