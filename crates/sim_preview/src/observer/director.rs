use super::{
    news,
    shot::{Cue, Shot},
};
use crate::{
    View,
    bridge::{Feed, Frame},
    location,
    scene::center,
};
use bevy::prelude::*;
use sim_core::{Act, Event, Payload, Place};
use sim_preview::incidents::salt_pickup;

#[derive(Clone, Copy)]
pub(super) enum Subject {
    Resident(usize),
    Site(usize),
}

struct Episode {
    event: Event,
    subject: Subject,
    cue: Cue,
    reason: &'static str,
    last_room: usize,
}

impl Episode {
    fn new(frame: &Frame, event: &Event, reason: &'static str) -> Self {
        let (cue, subject) = Self::read(frame, event);
        Self {
            event: event.clone(),
            cue,
            subject,
            reason,
            last_room: news::place(event),
        }
    }

    fn read(frame: &Frame, event: &Event) -> (Cue, Subject) {
        let (priority, live_subject) = match &event.payload {
            Payload::BoatAssist {
                occupant, incident, ..
            } => {
                let live = frame
                    .boat_assists
                    .iter()
                    .find(|call| call.incident == *incident);
                (
                    4,
                    live.map(|call| {
                        let subject = if call.latest.kind == "launched" {
                            call.responder.map_or(*occupant, |(helper, _)| helper)
                        } else {
                            *occupant
                        };
                        Subject::Resident(subject)
                    })
                    .or_else(|| {
                        let just_docked = event.kind == "home"
                            && frame.minute.saturating_sub(event.time) < 10
                            && frame.poses[*occupant].room == event.room;
                        just_docked.then_some(Subject::Resident(*occupant))
                    }),
                )
            }
            Payload::Supply {
                stage: sim_core::Supply::Lifted,
                ..
            } if frame
                .missed_freight
                .as_ref()
                .and_then(|miss| miss.pickup.as_ref())
                .is_some_and(|pickup| pickup.id == event.id) =>
            {
                let carrier = frame
                    .missed_freight
                    .as_ref()
                    .and_then(|miss| salt_pickup(miss, |who| frame.poses.get(who)?.order));
                (3, carrier.map(|pickup| Subject::Resident(pickup.actor)))
            }
            Payload::Freight { .. } if event.system == "parcel" && event.kind == "round" => {
                let live = frame.minute / 1440 == event.time / 1440
                    && frame
                        .parcels
                        .iter()
                        .any(|p| p.carrier == Some(event.actor) && !p.returning);
                (3, live.then_some(Subject::Resident(event.actor)))
            }
            Payload::Freight { order, .. } | Payload::Supply { order, .. }
                if event.system == "freight" || event.kind == "drive" =>
            {
                let driver = frame
                    .freight
                    .iter()
                    .find(|truck| {
                        truck.order == Some(*order)
                            || truck.then.is_some_and(|aboard| aboard.order == *order)
                    })
                    .and_then(|truck| truck.driver);
                (3, driver.map(Subject::Resident))
            }
            Payload::Fault { thing, fault, .. } if event.system == "vessel" => {
                let mooring = frame.vessels.iter().find_map(|boat| {
                    if boat.serial == *thing
                        && boat.user.is_none()
                        && boat.defects.contains(&(*fault, event.time))
                        && let Place::Room(room) = boat.place
                    {
                        Some(Subject::Site(room))
                    } else {
                        None
                    }
                });
                (3, mooring)
            }
            Payload::HarborHelp { stranded, .. } if event.kind == "handoff" => {
                let pose = &frame.poses[*stranded];
                let eating =
                    pose.act == Act::Eat && pose.start == event.time && pose.room == event.room;
                (3, eating.then_some(Subject::Resident(*stranded)))
            }
            Payload::Wildlife { species, .. } if event.kind == "observed" => {
                let watching = frame.poses[event.actor].start == event.time
                    && crate::wildlife::observed(frame, event.actor).is_some_and(|(site, view)| {
                        site.fauna as u8 == *species
                            && site.room == event.room
                            && matches!(view, sim_core::ecology::Visibility::Visible(_))
                    });
                (2, watching.then_some(Subject::Resident(event.actor)))
            }
            Payload::Potluck { venue, .. } if event.kind == "served" => {
                let gathering =
                    frame.potluck_fire == Some(*venue) && frame.minute / 1440 == event.time / 1440;
                (2, gathering.then_some(Subject::Site(*venue)))
            }
            Payload::Exchange { aid: Some(aid), .. } => {
                let pose = &frame.poses[aid.recipient];
                let shared = pose.act == Act::Assist
                    && pose.start == event.time
                    && pose.partner == Some(aid.helper);
                (2, shared.then_some(Subject::Resident(aid.recipient)))
            }
            _ => (1, None),
        };
        (
            Cue {
                event: event.id,
                priority,
                live: live_subject.is_some(),
            },
            live_subject.unwrap_or(Subject::Site(news::place(event))),
        )
    }
}

/// The resident still carrying out this story's own action in the frame, if
/// any: the same test the auto camera uses to call a story live.
pub(super) fn live_resident(frame: &Frame, event: &Event) -> Option<usize> {
    match Episode::read(frame, event) {
        (Cue { live: true, .. }, Subject::Resident(i)) => Some(i),
        _ => None,
    }
}

pub(super) fn story_candidates(frame: &Frame) -> impl Iterator<Item = &Event> {
    let salt = frame.missed_freight.as_ref().map(|miss| {
        miss.serving
            .as_ref()
            .or(miss.delivery.as_ref())
            .or(miss.pickup.as_ref())
            .or(miss.shift.as_ref())
            .unwrap_or(&miss.delay)
    });
    news::filter_stories(&frame.events, Some(news::Section::Highlights), |event| {
        sim_preview::incidents::salt_owns_event(frame.missed_freight.as_ref(), event)
    })
    .map(|(_, event)| event)
    .chain(salt)
}

pub(super) fn story_subject(frame: &Frame, event: &Event) -> (Cue, Subject) {
    Episode::read(frame, event)
}

#[derive(Default)]
pub(super) struct Director {
    episode: Option<Episode>,
    shot: Shot,
    aim: Option<Vec3>,
    pending_jump: Option<(f64, Vec3)>,
    frame_note: String,
    scanned: Option<u64>,
    shot_started_after: u64,
    candidates: Vec<Event>,
}

impl Director {
    pub fn frame(&mut self, now: f64, feed: &Feed, view: &mut View) {
        let frame = &feed.view;
        let newest = frame.events.first().map(|e| e.id);
        if self.scanned != newest {
            self.scanned = newest;
            self.candidates = story_candidates(frame).cloned().collect();
        }
        if let Some(episode) = &mut self.episode {
            let (cue, subject) = Episode::read(frame, &episode.event);
            if cue.live {
                if let Payload::BoatAssist { incident, .. } = episode.event.payload
                    && let Some(call) = frame
                        .boat_assists
                        .iter()
                        .find(|call| call.incident == incident)
                {
                    episode.event = call.latest.clone();
                }
                episode.subject = subject;
            } else if episode.cue.live {
                if let Payload::BoatAssist { incident, .. } = episode.event.payload
                    && let Some(home) = frame.events.iter().find(|event| {
                        event.kind == "home" && matches!(event.payload, Payload::BoatAssist { incident: id, .. } if id == incident)
                    })
                {
                    episode.event = home.clone();
                    episode.last_room = home.room;
                }
                // Keep the place the viewer was watching as the action ends.
                episode.subject = Subject::Site(episode.last_room);
                episode.reason = if episode.event.system == "vessel" {
                    "The boat is no longer at this mooring with that fault."
                } else {
                    "The action ended. Holding the scene."
                };
            }
            episode.cue = cue;
        }

        let current = self.episode.as_ref().map(|episode| episode.cue);
        let best = self
            .candidates
            .iter()
            .filter_map(|event| {
                let (cue, _) = Episode::read(frame, event);
                let recent = frame.minute.saturating_sub(event.time) <= 90;
                let eligible = self.episode.as_ref().is_none_or(|episode| {
                    cue.event > self.shot_started_after
                        && !news::repeat(event, &episode.event)
                        && (!episode.cue.live || (cue.live && cue.priority > episode.cue.priority))
                });
                (eligible && (cue.live || recent || current.is_none())).then_some((cue, event))
            })
            .max_by_key(|(cue, _)| (cue.live, cue.priority, cue.event));

        // Observe resolution even during a period with no new headlines.
        let next = best.map(|(cue, _)| cue);
        let cut = current.is_none_or(|cue| self.shot.permits_cut(now, cue, next.unwrap_or(cue)));
        if cut && let Some((cue, event)) = best {
            let reason = match current {
                Some(old) if old.live => "A higher-priority story is unfolding.",
                Some(_) => "The previous shot is over.",
                None => "First story in view.",
            };
            self.episode = Some(Episode::new(frame, event, reason));
            self.shot.start(now, cue);
            self.shot_started_after = newest.unwrap_or(cue.event);
            self.aim = None;
            self.pending_jump = None;
        }

        let Some(episode) = &mut self.episode else {
            return;
        };
        let (mut target, mut span, mut room, mut note) = match episode.subject {
            Subject::Site(room) => {
                let site = &feed.data.rooms[room];
                (
                    center(site),
                    (site.width.max(site.depth) as f32 * 1.15).clamp(32., 100.),
                    room,
                    if episode.cue.live {
                        "Fault still present at the mooring"
                    } else {
                        "At the story location"
                    }
                    .into(),
                )
            }
            Subject::Resident(i) => {
                let pose = &frame.poses[i];
                if let Some((sailing, _)) = feed.fleet.passenger(i) {
                    (
                        sailing.deck() + Vec3::Y,
                        58.,
                        pose.room,
                        "Aboard the ferry".into(),
                    )
                } else {
                    let at = location(feed, i);
                    if let Some(voyage) = pose.voyage {
                        (
                            at + Vec3::Y,
                            58.,
                            pose.room,
                            frame.voyage_caption(&feed.data, &voyage),
                        )
                    } else if at.y > 1. {
                        (
                            center(&feed.data.rooms[pose.room]),
                            38.,
                            pose.room,
                            "Framing the upper floor".into(),
                        )
                    } else {
                        (at + Vec3::Y, 34., pose.room, "With the residents".into())
                    }
                }
            }
        };
        let mut floor = usize::from(feed.data.rooms[room].z > 0.);
        // Ignore a one-frame position jump. A persistent jump eventually cuts
        // to a new frame of the same subject instead of panning across the sea.
        if let Some(aim) = self.aim
            && target.distance(aim) > span * 0.65
        {
            let (since, pending) = *self.pending_jump.get_or_insert((now, target));
            if target.distance(pending) > span {
                self.pending_jump = Some((now, target));
            }
            if now - since < 0.35 || target.distance(pending) > span {
                target = aim;
                floor = view.floor;
                span = view.zoom;
                room = episode.last_room;
                note = "Holding the last clear view".into();
            } else {
                self.pending_jump = None;
                if target.distance(aim) > span * 3. {
                    view.focus = target;
                }
            }
        } else {
            self.pending_jump = None;
            if self.aim.is_none() && target.distance(view.focus) > span * 3. {
                view.focus = target;
            }
        }
        episode.last_room = room;
        view.story_room = Some(room);
        self.aim = Some(target);
        self.frame_note = note;
        view.aim = target;
        view.zoom = span;
        view.floor = floor;
    }

    pub fn status(&self) -> Option<(u64, bool)> {
        self.episode
            .as_ref()
            .map(|episode| (episode.event.id, episode.cue.live))
    }

    pub(super) fn compact(&self, feed: &Feed) -> Option<(String, String)> {
        let episode = self.episode.as_ref()?;
        let subject = match episode.subject {
            Subject::Resident(i) => feed.data.people.get(i).map(|p| p.name.as_str()),
            Subject::Site(i) => feed.data.rooms.get(i).map(|r| r.name.as_str()),
        }
        .unwrap_or("Island");
        Some((
            news::sentence(&feed.data, &episode.event, &feed.view.vessels),
            subject.to_owned(),
        ))
    }

    pub fn news(&self, ui: &mut bevy_egui::egui::Ui, feed: &Feed) {
        if let Some(episode) = &self.episode {
            let event = &episode.event;
            let phase = if episode.cue.live { "Live" } else { "Earlier" };
            ui.strong(format!("{phase} · {}", self.frame_note));
            ui.label(news::sentence(&feed.data, event, &feed.view.vessels));
            ui.weak(format!(
                "Day {} · {} · {}",
                event.time / 1440 + 1,
                super::clock(event.time),
                episode.reason
            ));
            ui.weak(&feed.data.rooms[episode.last_room].name);
        } else {
            ui.weak("Auto camera is waiting for a story.");
        }
    }
}
