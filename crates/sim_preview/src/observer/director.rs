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
use sim_core::{Act, Event, FreightStage, Payload, Place};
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
        let age = frame.minute.checked_sub(event.time);
        if !age.is_some_and(|age| age <= 90) {
            return (
                Cue {
                    event: event.id,
                    priority: 0,
                    live: false,
                },
                Subject::Site(news::place(event)),
            );
        }
        let pose = |who: usize| frame.poses.get(who);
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
                            && age.is_some_and(|age| age < 10)
                            && pose(*occupant).is_some_and(|pose| pose.room == event.room);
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
                if matches!(event.kind.as_str(), "breakdown" | "drive") =>
            {
                let driver = frame.freight.iter().find_map(|truck| {
                    let matches = if event.kind == "breakdown" {
                        truck
                            .recovery
                            .is_some_and(|stop| stop.order == *order && stop.driver == event.actor)
                    } else {
                        truck.order == Some(*order) && truck.stage == Some(FreightStage::Outbound)
                    };
                    matches.then_some(truck.driver).flatten()
                });
                (
                    if event.kind == "breakdown" { 4 } else { 3 },
                    driver.map(Subject::Resident),
                )
            }
            Payload::FeederRepair { workshop, .. } if event.kind == "outage" => {
                let visible = age.is_some_and(|age| age <= 15)
                    && !frame.reach_power.room_powered(sim_core::power::WORKSHOP);
                (4, visible.then_some(Subject::Site(*workshop)))
            }
            Payload::FeederRepair { .. }
                if matches!(event.kind.as_str(), "diagnosed" | "part collected") =>
            {
                let worker = frame.reach_power.repair_activity(event.actor).is_some()
                    && pose(event.actor).is_some_and(|pose| pose.start >= event.time);
                (4, worker.then_some(Subject::Resident(event.actor)))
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
                let eating = pose(*stranded).is_some_and(|pose| {
                    pose.act == Act::Eat && pose.start == event.time && pose.room == event.room
                });
                (3, eating.then_some(Subject::Resident(*stranded)))
            }
            Payload::Wildlife { species, .. } if event.kind == "observed" => {
                let watching = pose(event.actor).is_some_and(|pose| pose.start == event.time)
                    && crate::wildlife::observed(frame, event.actor).is_some_and(|(site, view)| {
                        site.fauna as u8 == *species
                            && site.room == event.room
                            && matches!(view, sim_core::ecology::Visibility::Visible(_))
                    });
                (2, watching.then_some(Subject::Resident(event.actor)))
            }
            Payload::Potluck { venue, .. } if event.kind == "served" => {
                let gathering = frame.potluck_fire == Some(*venue)
                    && frame
                        .poses
                        .iter()
                        .any(|pose| pose.potluck_place == Some(*venue));
                (2, gathering.then_some(Subject::Site(*venue)))
            }
            Payload::Decision(_) if news::favor_origin(&frame.events, event).is_some() => {
                let walking = pose(event.actor)
                    .is_some_and(|pose| crate::why::live_favor_choice(pose, event));
                (2, walking.then_some(Subject::Resident(event.actor)))
            }
            Payload::Exchange { aid: Some(aid), .. } => {
                let shared = pose(aid.recipient).is_some_and(|pose| {
                    pose.act == Act::Assist
                        && pose.start == event.time
                        && pose.partner == Some(aid.helper)
                });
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

fn accessible(feed: &Feed, subject: Subject) -> bool {
    match subject {
        Subject::Site(room) => room < feed.data.rooms.len(),
        Subject::Resident(who) => {
            feed.data.people.get(who).is_some_and(|p| p.is_active())
                && feed
                    .view
                    .poses
                    .get(who)
                    .is_some_and(|pose| pose.room < feed.data.rooms.len())
        }
    }
}

pub(super) fn story_subject(feed: &Feed, event: &Event) -> (Cue, Subject) {
    let (mut cue, subject) = Episode::read(&feed.view, event);
    cue.live &= accessible(feed, subject);
    (cue, subject)
}

pub(super) fn rank(cue: Cue) -> (bool, u8, u64) {
    (cue.live, cue.priority, cue.event)
}

#[derive(Default)]
pub(super) struct Director {
    episode: Option<Episode>,
    shot: Shot,
    aim: Option<Vec3>,
    pending_jump: Option<(f64, Vec3)>,
    frame_note: String,
    scanned: Option<(u64, u64)>,
    aired: std::collections::VecDeque<(f64, Event)>,
    candidates: Vec<Event>,
}

impl Director {
    pub fn frame(&mut self, now: f64, feed: &Feed, view: &mut View) {
        let frame = &feed.view;
        let scan = (frame.total, frame.minute);
        if self.scanned != Some(scan) {
            self.scanned = Some(scan);
            self.candidates = story_candidates(frame)
                .filter(|e| {
                    frame
                        .minute
                        .checked_sub(e.time)
                        .is_some_and(|age| age <= 90)
                })
                .cloned()
                .collect();
        }
        if let Some(episode) = &mut self.episode
            && episode.cue.live
        {
            if let Payload::BoatAssist { incident, .. } = episode.event.payload
                && let Some(latest) = frame
                    .boat_assists
                    .iter()
                    .find(|call| call.incident == incident)
            {
                episode.event = latest.latest.clone();
            }
            let (cue, subject) = story_subject(feed, &episode.event);
            if cue.live {
                episode.subject = subject;
            } else {
                episode.reason = "The action ended. Holding the last view.";
            }
            episode.cue = cue;
        }

        self.aired.retain(|(until, _)| now < *until);
        let current = self.episode.as_ref().map(|episode| episode.cue);
        let cut = self
            .shot
            .permits_cut(now, current.is_some_and(|cue| cue.live));
        let best = self
            .candidates
            .iter()
            .filter(|_| cut)
            .filter_map(|event| {
                let (cue, _) = story_subject(feed, event);
                let fresh_scene = self
                    .episode
                    .as_ref()
                    .is_none_or(|episode| !news::repeat(event, &episode.event));
                let varied = self.episode.as_ref().is_none_or(|episode| {
                    event.system != episode.event.system && event.room != episode.last_room
                });
                (cue.live
                    && fresh_scene
                    && !self.aired.iter().any(|(_, aired)| {
                        news::repeat(event, aired)
                            || (event.system == aired.system && event.room == aired.room)
                    }))
                .then_some((varied, cue, event))
            })
            .max_by_key(|(varied, cue, _)| (*varied, rank(*cue)));

        if best.is_none() && cut && current.is_some_and(|cue| !cue.live) {
            // The ended story has had its aftermath. Keeping it would leave an
            // "Earlier" headline over whatever wanders into the old frame, so
            // drop it: the caption clears and News says the island is quiet
            // until a live story is found.
            self.episode = None;
            self.aim = None;
            self.pending_jump = None;
            self.frame_note.clear();
        }

        if let Some((_, _, event)) = best {
            self.episode = Some(Episode::new(
                frame,
                event,
                "Selected from current island activity.",
            ));
            self.shot.start(now);
            self.aired.push_back((now + 24., event.clone()));
            self.aim = None;
            self.pending_jump = None;
        }

        let Some(episode) = &mut self.episode else {
            return;
        };
        if !episode.cue.live {
            view.story_room = Some(episode.last_room);
            return;
        }
        let (mut target, mut span, mut room, mut note) = match episode.subject {
            Subject::Site(room) => {
                let site = &feed.data.rooms[room];
                (
                    center(site),
                    (site.width.max(site.depth) as f32 * 1.15).clamp(32., 100.),
                    room,
                    "At the story location".into(),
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

    /// The caption's first line. An ended story names when it happened, so
    /// its headline is not read as the activity now on screen.
    pub(super) fn phase(&self) -> Option<String> {
        let episode = self.episode.as_ref()?;
        Some(if episode.cue.live {
            "LIVE".into()
        } else {
            let time = episode.event.time;
            format!("Earlier · day {} {}", time / 1440 + 1, super::clock(time))
        })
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

    pub fn news(&self, ui: &mut bevy_egui::egui::Ui, feed: &Feed, captions: bool) {
        if let Some(episode) = &self.episode {
            let event = &episode.event;
            let phase = if episode.cue.live { "LIVE" } else { "Earlier" };
            ui.strong(format!("{phase} · {}", self.frame_note));
            if captions {
                ui.label(news::sentence(&feed.data, event, &feed.view.vessels));
            }
            ui.weak(format!(
                "Day {} · {} · {}",
                event.time / 1440 + 1,
                super::clock(event.time),
                episode.reason
            ));
            ui.weak(&feed.data.rooms[episode.last_room].name);
        } else {
            ui.weak("Quiet on the island. Holding the current view.");
        }
    }
}
