use super::{
    home_routine::{self, Routine},
    news,
    shot::{AFTERMATH_SECONDS, Cue, MAX_AFTERMATH_SECONDS, Shot},
    watch_now,
};
use crate::{
    View,
    bridge::{Feed, Frame},
    location,
    scene::center,
};
use bevy::prelude::*;
use preview_story::incidents::salt_pickup;
use sim_core::{Act, Event, FreightStage, Payload, Place};

/// How long, in island minutes, any story counts as just happened.
const FRESH_MINUTES: u64 = 90;
/// The longest a story can stay live because its stint is still going on.
/// At Max a shift outlasts the 90 fresh minutes, so this keeps a resident
/// still at work, at supper or on the way on air while it is true.
const LIVE_HORIZON_MINUTES: u64 = 1440;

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
        // A story is "fresh" for 90 island minutes. Past that it can only stay
        // live while the resident is still in the very stint it reported (the
        // shift, lesson, evening or walk), and never past a day.
        let fresh = age.is_some_and(|age| age <= FRESH_MINUTES);
        if !age.is_some_and(|age| age <= LIVE_HORIZON_MINUTES) {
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
        // Still at the activity the event began or reported: settled in `room`
        // since no later than the event's own minute, not walking or asleep.
        // A later act, even in the same room, starts after the event and fails.
        let stint = |who: usize, room: usize| {
            pose(who).is_some_and(|pose| {
                pose.room == room
                    && pose.start <= event.time
                    && !matches!(pose.act, Act::Travel | Act::Sleep | Act::Wake)
            })
        };
        // Later events reuse the serial. Only the opening event can follow
        // the incident, and only until the participants have settled it.
        let ongoing = |serial: u32, actual: u32, opening: u64, closed: Option<u64>| {
            serial == actual && opening == event.id && closed.is_none()
        };
        let (priority, live_subject) = match &event.payload {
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
            // A moored fault is a standing condition, not an action: only news
            // while fresh.
            Payload::Fault { thing, fault, .. } if fresh && event.system == "vessel" => {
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
            Payload::Spill { serial } => {
                let open = frame.spills.iter().any(|s| ongoing(*serial, s.serial, s.event, s.closed));
                (4, open.then_some(Subject::Resident(event.actor)))
            }
            Payload::Gust { serial } => {
                let open = frame.gusts.iter().any(|g| ongoing(*serial, g.serial, g.event, g.closed));
                (4, open.then_some(Subject::Resident(event.actor)))
            }
            Payload::Runaway { serial } => {
                let open = frame.runaways.iter().any(|r| ongoing(*serial, r.serial, r.event, r.closed));
                (4, open.then_some(Subject::Resident(event.actor)))
            }
            Payload::Snatch { serial } => {
                (4, crate::snatch::story_subject(frame, event, *serial).map(Subject::Resident))
            }
            // Somebody on a slide, while the go is still being played.
            Payload::Slide { serial }
                if matches!(event.kind.as_str(), "pile-up" | "went down" | "off the end" | "had a go" | "furthest yet" | "slide ashed" | "found the slide") =>
            {
                let open = frame.slides.iter().any(|s| s.serial == *serial)
                    && (frame.slide_goes.iter().any(|g| g.event == Some(event.id))
                        || frame.slide_slips.iter().any(|s| s.event == event.id)
                        || event.kind == "slide ashed");
                (4, open.then_some(Subject::Resident(event.actor)))
            }
            // A blanket with a corner in the air, while it is still down.
            Payload::Picnic { serial } if event.kind != "packed up" => {
                let quiet = event.kind == "blanket down";
                (if quiet { 2 } else { 4 }, crate::picnic::story_subject(frame, event, *serial).map(Subject::Resident))
            }
            Payload::Sweep { serial } if event.kind == "tail caught" => {
                let open = frame.sweeps.iter().any(|s| ongoing(*serial, s.serial, s.event, s.closed));
                (4, open.then_some(Subject::Resident(event.peer.unwrap_or(event.actor))))
            }
            // Somebody standing over the water at a landing, until both
            // feet are on the pier.
            Payload::Gangway { serial } if event.kind == "astride the gap" => {
                (4, crate::gangway::story_subject(frame, *serial).map(Subject::Resident))
            }
            // A basket a gull is into, or one going top of the board,
            // until it is tipped.
            Payload::Basket { serial } => {
                (if event.kind == "basket on the scale" { 2 } else { 4 }, crate::landing::story_subject(frame, *serial).map(Subject::Resident))
            }
            Payload::Cycling { serial } if event.kind == "came off the bike" => {
                (4, crate::cycling::story_subject(frame, event, *serial).map(Subject::Resident))
            }
            // A regular looking round for someone who is not there, while
            // they are still at the place and nobody has asked.
            Payload::Habit { .. } if event.kind == "missed" => {
                (4, super::habit::looking(frame, event).then_some(Subject::Resident(event.actor)))
            }
            Payload::Tideline { serial } => {
                (4, crate::tideline::story_subject(frame, event, *serial).map(Subject::Resident))
            }
            Payload::Pass { serial } => {
                (3, crate::passing::story_subject(frame, event, *serial).map(Subject::Resident))
            }
            // A truck down to its axles with everybody out behind it.
            Payload::Lift { .. } if event.kind == "bogged" => {
                (5, crate::lifts::story_subject(frame, event).map(Subject::Resident))
            }
            // A truck on the road with somebody just picked up.
            Payload::Lift { .. } if event.kind == "stopped for" => {
                (4, crate::lifts::story_subject(frame, event).map(Subject::Resident))
            }
            // The rope, for as long as anyone is being put out of it:
            // whoever is in it now, or stayed in last.
            Payload::Ring if event.kind == "taken up" => {
                let live = frame
                    .ring
                    .filter(|ring| ring.phase == sim_core::ring::RingPhase::Bouts && ring.opened <= event.time)
                    .and_then(|ring| crate::ring::subject(&ring));
                (4, live.map(Subject::Resident))
            }
            // Someone on their way to a stuck bot, or with their hands on it.
            Payload::Bot if event.kind == "pushed the bot free" => {
                let at_it = frame.town_bots.iter().any(|b| {
                    b.trip
                        .as_ref()
                        .and_then(|t| t.stuck(frame.minute))
                        .is_some_and(|s| s.helper.is_some_and(|(who, _)| who == event.actor))
                });
                (3, at_it.then_some(Subject::Resident(event.actor)))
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
            Payload::Decision(_) if news::favor_origin(&frame.events, event).is_some() => {
                let walking = pose(event.actor)
                    .is_some_and(|pose| crate::why::live_favor_choice(pose, event));
                (2, walking.then_some(Subject::Resident(event.actor)))
            }
            _ if news::turning_point(event)
                || (event.system == "romance"
                    && matches!(event.kind.as_str(), "mutual interest" | "declined" | "first evening" | "confided" | "still friends")) => {
                let together = event.peer.is_some_and(|peer| {
                    [(event.actor, peer), (peer, event.actor)]
                        .into_iter()
                        .all(|(i, j)| {
                            pose(i).is_some_and(|p| {
                                p.partner == Some(j)
                                    && p.start == event.time
                                    && p.room == event.room
                                    && matches!(p.act, Act::Talk | Act::Assist)
                            })
                        })
                });
                (4, together.then_some(Subject::Resident(event.actor)))
            }
            Payload::Exchange { aid: Some(aid), .. } => {
                let shared = pose(aid.recipient).is_some_and(|pose| {
                    pose.act == Act::Assist
                        && pose.start == event.time
                        && pose.partner == Some(aid.helper)
                });
                (2, shared.then_some(Subject::Resident(aid.recipient)))
            }
            // A shift worked with no part on the shelf, while that shift goes on.
            Payload::Dark { duty, room, .. } if event.kind == "dark" => {
                let working = stint(event.actor, *room)
                    && pose(event.actor)
                        .is_some_and(|pose| pose.act == Act::Work && pose.duty == Some(*duty));
                (2, working.then_some(Subject::Resident(event.actor)))
            }
            // A chisel lesson at the bench, while the same pair is still at it.
            _ if event.system == "skills"
                && matches!(event.kind.as_str(), "practiced" | "demonstrated") =>
            {
                let lesson = stint(event.actor, event.room)
                    && pose(event.actor).is_some_and(|pose| {
                        pose.chisel_lesson
                            .is_some_and(|lesson| Some(lesson.peer) == event.peer)
                    });
                (2, lesson.then_some(Subject::Resident(event.actor)))
            }
            Payload::BirthdayParty { celebrant, .. } if event.kind == "belated" => {
                let together = pose(event.actor).is_some_and(|p| {
                    p.act == Act::Talk && p.partner == Some(*celebrant) && p.start == event.time
                });
                (3, together.then_some(Subject::Resident(*celebrant)))
            }
            Payload::BirthdayParty { celebrant, venue } if event.kind == "held" => {
                // Taking a seat changes the stint from waiting to eating.
                // Keep following the toast across that change.
                let supper = if event.said.is_empty() {
                    stint(event.actor, *venue) && stint(*celebrant, *venue)
                } else {
                    frame.birthday.as_ref().is_some_and(|t| t.held && t.celebrant == *celebrant)
                        && event.said.iter().all(|line| pose(line.who).is_some_and(|p| {
                            p.room == *venue && matches!(p.act, Act::Wait | Act::Eat)
                        }))
                };
                (2, supper.then_some(Subject::Resident(*celebrant)))
            }
            Payload::Visit { venue, .. } if event.kind == "welcomed" => {
                let together = event
                    .peer
                    .is_some_and(|visitor| stint(event.actor, *venue) && stint(visitor, *venue));
                (
                    2,
                    together
                        .then_some(event.peer.map(Subject::Resident))
                        .flatten(),
                )
            }
            // Travel: a visitor who set out, still on the way to the venue.
            Payload::Visit { venue, .. } if matches!(event.kind.as_str(), "departed" | "ferry") => {
                let walking = pose(event.actor).is_some_and(|pose| {
                    pose.act == Act::Travel && pose.dest == *venue && pose.decided <= event.time
                });
                (2, walking.then_some(Subject::Resident(event.actor)))
            }
            _ => (1, None),
        };
        let live = live_subject.is_some();
        (
            Cue {
                event: event.id,
                // Older stories that are no longer under way rank as before.
                priority: if fresh || live { priority } else { 0 },
                live,
            },
            live_subject.unwrap_or(Subject::Site(news::place(event))),
        )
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
        preview_story::incidents::salt_owns_event(frame.missed_freight.as_ref(), event)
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

/// A promise can end in an empty place, or in one last line spoken alone.
struct Missed {
    plan: sim_core::meetup::Met,
    goodbye: Option<Event>,
    last: f64,
    elapsed: f64,
    /// The second shot has begun: the one who did not come, where they are.
    elsewhere: bool,
}

/// Real seconds with the one who waited before the cut to the one who did
/// not come, and how long that second shot lasts.
const WAITER_SECONDS: f64 = 6.;
const ELSEWHERE_SECONDS: f64 = 8.;

impl Missed {
    fn target(&self) -> crate::finder::Target {
        use crate::finder::Target;
        if let Some(absent) = self.elsewhere() {
            return Target::Resident(absent);
        }
        self.goodbye.as_ref().map_or(Target::Place(self.plan.room), |e| Target::Resident(e.actor))
    }

    /// Who the second shot is of, once it is on screen.
    fn elsewhere(&self) -> Option<usize> {
        self.elsewhere.then(|| self.plan.absent.map(|(who, _)| who)).flatten()
    }

    fn frame(&mut self, feed: &Feed, view: &mut View, now: f64, opening: bool) -> bool {
        if feed.view.speed != 0 {
            self.elapsed += (now - self.last).max(0.);
        }
        self.last = now;
        let room = self.plan.room;
        if feed.view.speed > 40 {
            return false;
        }
        // Then show why: the other one, wherever they are instead.
        if self.elapsed >= WAITER_SECONDS
            && !self.plan.why.is_empty()
            // Only while it is true: a later look back stays at the place.
            && self.plan.end.is_some_and(|(at, _)| feed.view.minute < at + 30)
            && let Some((absent, _)) = self.plan.absent
            && let Some(pose) = feed.view.poses.get(absent)
        {
            if self.elapsed >= WAITER_SECONDS + ELSEWHERE_SECONDS {
                return false;
            }
            view.story_room = Some(pose.room);
            view.aim = location(feed, absent) + Vec3::Y;
            if !self.elsewhere {
                self.elsewhere = true;
                view.focus = view.aim;
                view.zoom = 5.;
                view.span = view.zoom;
                view.tilt = 0.4;
                view.clearance = default();
            }
            return true;
        }
        if self.elapsed >= 12. {
            return false;
        }
        view.story_room = Some(room);
        view.aim = if let Some(e) = &self.goodbye {
            if feed.view.poses[e.actor].room != room {
                return false;
            }
            location(feed, e.actor) + Vec3::Y
        } else {
            center(&feed.data.rooms[room])
        };
        if opening {
            view.focus = view.aim;
            view.zoom = if self.goodbye.is_some() { 4. } else { 18. };
            view.span = view.zoom;
            view.tilt = if self.goodbye.is_some() { 0.31 } else { WIDE_TILT };
            view.clearance = default();
        }
        true
    }
}

#[derive(Default)]
pub(super) struct Director {
    episode: Option<Episode>,
    missed: Option<Missed>,
    pub(super) exchange: Option<super::exchange::Exchange>,
    screened: Vec<u64>,
    restore_angle: Option<((f32, f32), (f32, f32))>,
    pub(super) trip: Option<usize>,
    /// The camp scene the lens last cut to, so it turns once and then
    /// leaves the angle to the player.
    camp_cut: Option<(u32, sim_core::trek::Scene)>,
    shot: Shot,
    aim: Option<Vec3>,
    /// The person the film lens is on, where the aim sits relative to them,
    /// and whether they were walking when the shot was chosen.
    film: Option<(usize, Vec3, bool)>,
    /// Which shot of this subject is up, and when it began (wall seconds).
    beat: (u8, f64),
    pending_jump: Option<(f64, Vec3)>,
    frame_note: String,
    scanned: Option<(u64, u64)>,
    aired: std::collections::VecDeque<(f64, Event)>,
    candidates: Vec<Event>,
    /// An ordinary home meal or bedtime shown while no live story wants the
    /// camera, with whether it was still under way at the last frame.
    routine: Option<(Routine, bool)>,
    activity: Option<watch_now::Activity>,
    recent: std::collections::VecDeque<watch_now::Activity>,
    previous: Option<String>,
    /// Households shown recently (wall-clock expiry), so the camera visits
    /// different homes instead of returning to the same table.
    homes_aired: std::collections::VecDeque<(f64, usize)>,
}

/// The angle of a shot of a whole place, after the low close shots of people.
const WIDE_TILT: f32 = 0.58;

/// How long one angle on a resident is held before the lens comes round
/// to another. Half a shot, so each subject gets the action and the face.
const BEAT_SECONDS: f64 = 4.;

/// How long, in wall seconds, a household rests before it can be shown again.
const HOME_REST_SECONDS: f64 = 40.;

fn resident_span(feed: &Feed, who: usize) -> f32 {
    let pose = &feed.view.poses[who];
    if pose.voyage.is_some() || feed.fleet.passenger(who).is_some() {
        42.
    } else if pose.act == Act::Travel || feed.data.rooms[pose.room].outdoor {
        21.
    } else {
        12.
    }
}

impl Director {
    /// The resident a film shot is on, and which shot of them is up.
    pub(super) fn filmed(&self) -> Option<(usize, u8)> {
        self.film.filter(|_| self.aim.is_some() && !self.shot.manual_zoom).map(|(who, ..)| (who, self.beat.0))
    }

    pub(super) fn keep_zoom(&mut self) {
        self.shot.manual_zoom = true;
    }

    pub(super) fn next(&mut self) {
        self.trip = None;
        self.exchange = None;
        self.missed = None;
        // A long pause may have expired the wall-clock exclusion.
        if let Some(e) = &self.episode {
            self.aired.push_back((f64::INFINITY, e.event.clone()));
        }
        if let Some((r, _)) = self.routine {
            self.homes_aired.push_back((f64::INFINITY, r.home));
        }
        self.episode = None;
        self.routine = None;
        self.activity = None;
        self.previous = None;
        self.shot = Shot::default();
        self.aim = None;
        self.pending_jump = None;
    }

    pub(super) fn target(&self) -> Option<crate::finder::Target> {
        use crate::finder::Target;
        if let Some(who) = self.trip {
            return Some(Target::Resident(who));
        }
        if let Some(missed) = &self.missed {
            return Some(missed.target());
        }
        if let Some(scene) = &self.exchange {
            return Some(Target::Resident(scene.event.actor));
        }
        if let Some(e) = &self.episode {
            return Some(match e.subject {
                Subject::Resident(who) if e.cue.live => Target::Resident(who),
                _ => Target::Place(e.last_room),
            });
        }
        self.routine
            .map(|(r, _)| Target::Resident(r.who))
            .or_else(|| self.activity.map(|a| Target::Resident(a.who)))
    }

    /// The noticing on air (`habit.rs`), if that is the story being shown.
    pub(super) fn noticing<'a>(&self, frame: &'a Frame) -> Option<&'a sim_core::habits::Missed> {
        super::habit::of_event(frame, &self.episode.as_ref()?.event)
    }

    pub(super) fn previous(&self) -> Option<&str> {
        self.previous.as_deref()
    }

    pub fn frame(&mut self, now: f64, feed: &Feed, view: &mut View) {
        let frame = &feed.view;
        let requested = frame.found.and_then(|(serial, pursuit, who)| {
            (view.quiet_ui && !view.join && serial != view.found_seen
                && pursuit == sim_core::pursuits::Pursuit::Conversation).then_some((serial, who))
        });
        if let Some(missed) = &mut self.missed {
            if requested.is_none() && missed.frame(feed, view, now, false) {
                return;
            }
            self.next();
        }
        let film = view.quiet_ui && view.conversation_cues && frame.seek.is_none();
        if let Some(scene) = &mut self.exchange {
            if film && requested.is_none() && scene.advance(feed, now) {
                scene.frame(feed, view, false);
                return;
            }
            if self.trip.is_some() {
                self.exchange = None;
            } else {
                self.next();
            }
        }
        if let Some((old, staged)) = self.restore_angle.take()
            && (view.yaw, view.tilt) == staged
        {
            (view.yaw, view.tilt) = old;
        }
        if requested.is_some() {
            self.next();
        }
        if (requested.is_some() || self.trip.is_some()) && film
            && let Some(j) = &frame.journey
        {
            if let Some((serial, _)) = requested {
                view.found_seen = serial;
            }
            self.trip = Some(j.actor);
            if let Some(e) = &j.line_event
                && !self.screened.contains(&e.id)
                && let Some(scene) = super::exchange::Exchange::trip(e, now)
                && [e.actor, scene.other].iter().all(|&i| frame.poses[i].room == e.room)
            {
                self.screened.push(e.id);
                if self.screened.len() > 32 { self.screened.remove(0); }
                let old = (view.yaw, view.tilt);
                scene.frame(feed, view, true);
                self.restore_angle = Some((old, (view.yaw, view.tilt)));
                self.exchange = Some(scene);
                return;
            }
            let room = frame.poses[j.actor].room;
            if let Some((aim, yaw, span, scene)) = crate::camp::shot(feed, j.trip.serial, j.actor) {
                // The whole camp from its open side, not one camper's back.
                view.story_room = Some(room);
                let cut = self.camp_cut != Some((j.trip.serial, scene));
                if cut {
                    self.camp_cut = Some((j.trip.serial, scene));
                    self.shot.manual_zoom = false;
                    (view.yaw, view.tilt) = (yaw, 0.5);
                }
                if cut || self.aim.is_none_or(|old| old.distance(aim) > span) {
                    view.focus = aim;
                }
                self.aim = Some(aim);
                view.aim = aim;
                if !self.shot.manual_zoom {
                    view.zoom = span;
                }
                return;
            }
            self.camp_cut = None;
            self.frame_resident(feed, view, j.actor, room, now);
            return;
        }
        self.trip = None;
        self.camp_cut = None;
        if let Some((serial, _)) = requested
            && let Some(plan) = &frame.filmed_plan
            && let Some((_, end)) = plan.end
            && !plan.mended && end != sim_core::meetup::End::Kept
        {
            let goodbye = frame.events.iter()
                .find(|e| e.id == plan.event && e.kind == "stood up" && !e.said.is_empty())
                .cloned();
            let mut missed = Missed { plan: plan.clone(), goodbye, last: now, elapsed: 0., elsewhere: false };
            view.found_seen = serial;
            if missed.frame(feed, view, now, true) {
                self.missed = Some(missed);
                return;
            }
        }
        let scan = (frame.total, frame.minute);
        if self.scanned != Some(scan) {
            self.scanned = Some(scan);
            self.candidates = story_candidates(frame)
                .filter(|e| {
                    frame
                        .minute
                        .checked_sub(e.time)
                        .is_some_and(|age| age <= LIVE_HORIZON_MINUTES)
                })
                .cloned()
                .collect();
        }
        if let Some(episode) = &mut self.episode
            && episode.cue.live
        {
            let (cue, subject) = story_subject(feed, &episode.event);
            if cue.live {
                episode.subject = subject;
            } else {
                episode.reason = "The action ended. Holding the last view.";
            }
            episode.cue = cue;
        }

        for (until, _) in &mut self.aired {
            if until.is_infinite() {
                *until = now + 24.;
            }
        }
        for (until, _) in &mut self.homes_aired {
            if until.is_infinite() {
                *until = now + HOME_REST_SECONDS;
            }
        }
        self.aired.retain(|(until, _)| now < *until);
        self.homes_aired.retain(|(until, _)| now < *until);
        if let Some((routine, live)) = &mut self.routine {
            *live = routine.live(&feed.data, frame);
        }
        if let Some(activity) = self.activity
            && (!view.quiet_ui || watch_now::Activity::read(feed, activity.who) != Some(activity))
        {
            self.activity = None;
            self.shot = Shot::default();
        }
        let current = self.episode.as_ref().map(|episode| episode.cue);
        let routine_live = self.routine.is_some_and(|(_, live)| live);
        // At Max an island hour passes in a fraction of a second, so an ended
        // story gets a one-second look before a live one may take over.
        let max = frame.speed == u32::MAX;
        // Pause also holds the story. An explicit Next clears the current subject.
        let cut = !(view.quiet_ui && frame.speed == 0 && self.showing())
            && self.shot.permits_cut(
                now,
                current.is_some_and(|cue| cue.live) || routine_live || self.activity.is_some(),
                if max {
                    MAX_AFTERMATH_SECONDS
                } else {
                    AFTERMATH_SECONDS
                },
            );
        // Stay with an exchange through the reply. A deliberate Next skips
        // both speakers, even if the island clock has been paused.
        if cut && film && let Some(scene) = super::exchange::Exchange::pick(
            feed, now, &self.screened, requested.map(|(_, who)| who),
        ) {
            if let Some((serial, _)) = requested {
                view.found_seen = serial;
            }
            self.next();
            self.screened.push(scene.event.id);
            if self.screened.len() > 32 {
                self.screened.remove(0);
            }
            let old = (view.yaw, view.tilt);
            scene.frame(feed, view, true);
            self.restore_angle = Some((old, (view.yaw, view.tilt)));
            self.exchange = Some(scene);
            return;
        }
        let best = self
            .candidates
            .iter()
            .filter(|e| cut && !self.screened.contains(&e.id))
            .filter_map(|event| {
                let (cue, subject) = story_subject(feed, event);
                let fresh_scene = self
                    .episode
                    .as_ref()
                    .is_none_or(|episode| !news::repeat(event, &episode.event));
                let varied = self.episode.as_ref().is_none_or(|episode| {
                    event.system != episode.event.system && event.room != episode.last_room
                });
                // At Max, among equally ranked live stories, prefer the one
                // whose resident's current act runs longest, so the shot is
                // still live when a viewer looks.
                let lasts = match subject {
                    Subject::Resident(who) if max => frame
                        .poses
                        .get(who)
                        .map_or(0, |pose| pose.end.saturating_sub(frame.minute)),
                    _ => 0,
                };
                let follows = self.episode.as_ref().is_some_and(|old| {
                    event.id > old.event.id && event.parents.contains(&old.event.id)
                });
                // A real consequence can unfold in the same room. A duplicate cannot.
                (cue.live
                    && fresh_scene
                    && !self.aired.iter().any(|(_, aired)| {
                        news::repeat(event, aired)
                            || (!follows
                                && event.system == aired.system
                                && event.room == aired.room)
                    }))
                .then_some((follows, varied, cue, lasts, event))
            })
            .max_by_key(|(follows, varied, cue, lasts, event)| {
                let (live, priority, id) = rank(*cue);
                // The noticing a search was sent to find comes first.
                let sought = requested.is_some_and(|(_, who)| super::habit::landed(event, who, frame.minute));
                (sought, *follows, *varied, live, priority, *lasts, id)
            });
        if let Some((serial, who)) = requested
            && best.is_some_and(|(.., event)| super::habit::landed(event, who, frame.minute))
        {
            view.found_seen = serial;
        }

        if best.is_none() && cut && current.is_some_and(|cue| !cue.live) {
            // The ended story has had its aftermath. Keeping it would leave an
            // "Earlier" headline over whatever wanders into the old frame, so
            // drop it: the caption clears and News says the island is quiet
            // until a live story is found.
            self.episode = None;
            self.previous = None;
            self.aim = None;
            self.pending_jump = None;
            self.frame_note.clear();
        }

        if best.is_none() && cut && self.routine.is_some_and(|(_, live)| !live) {
            self.routine = None;
        }

        if let Some((follows, _, _, _, event)) = best {
            self.previous = self
                .episode
                .as_ref()
                .filter(|_| follows)
                .map(|old| &old.event)
                .or_else(|| news::lead_in(&frame.events, event))
                .map(|old| news::sentence(&feed.data, old, &frame.vessels));
            // A live story outranks a quiet home routine.
            self.routine = None;
            self.activity = None;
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

        // A compact tour can leave a still-live scene. Rank real interactions
        // above generic shifts, and exhaust other places before doubling back.
        if cut && view.quiet_ui && self.episode.is_none() {
            let last = self.recent.back();
            let choice = watch_now::activities(feed)
                .enumerate()
                .max_by_key(|(index, a)| {
                    let age = self
                        .recent
                        .iter()
                        .rev()
                        .position(|r| r.room == a.room || r.who == a.who)
                        .unwrap_or(usize::MAX);
                    (
                        age,
                        last.is_none_or(|r| r.kind != a.kind),
                        a.kind.priority(),
                        std::cmp::Reverse(*index),
                    )
                })
                .map(|(_, a)| a);
            if let Some(activity) = choice {
                self.routine = None;
                self.activity = Some(activity);
                self.recent.push_back(activity);
                if self.recent.len() > 8 {
                    self.recent.pop_front();
                }
                self.shot.start(now);
                self.aim = None;
            }
        }

        if self.episode.is_none()
            && self.activity.is_none()
            && cut
            && (self.routine.is_none() || view.quiet_ui)
        {
            let recent: Vec<_> = self.homes_aired.iter().map(|(_, home)| *home).collect();
            if let Some(routine) = home_routine::pick(&feed.data, frame, &recent) {
                self.routine = Some((routine, true));
                self.homes_aired
                    .push_back((now + HOME_REST_SECONDS, routine.home));
                self.shot.start(now);
                self.aim = None;
                self.pending_jump = None;
            }
        }

        let Some(episode) = &mut self.episode else {
            if let Some((routine, live)) = self.routine {
                self.frame_routine(feed, view, routine, live, now);
            } else if let Some(activity) = self.activity {
                self.frame_resident(feed, view, activity.who, activity.room, now);
            }
            return;
        };
        if !episode.cue.live {
            view.story_room = Some(episode.last_room);
            return;
        }
        // A load away down a hill is watched whole: whoever lost it, the
        // load, and what it is about to meet.
        let whole_path = match episode.subject {
            Subject::Resident(i) => crate::runaway::framing(feed, i),
            Subject::Site(_) => None,
        };
        if whole_path.is_none()
            && view.quiet_ui
            && let Subject::Resident(i) = episode.subject
            && frame.poses[i].voyage.is_none()
            && feed.fleet.passenger(i).is_none()
        {
            let room = frame.poses[i].room;
            episode.last_room = room;
            view.story_room = Some(room);
            self.pending_jump = None;
            self.frame_note = "With the residents".into();
            self.film(feed, view, i, now);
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
                    } else if view.quiet_ui {
                        (
                            at + Vec3::Y,
                            resident_span(feed, i),
                            pose.room,
                            "With the residents".into(),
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
        if let Some((middle, wide)) = whole_path {
            target = middle;
            span = wide;
            note = "Watching the whole path".into();
        }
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
        if self.aim.is_none() {
            // A wide shot after a close one: stand back up, and cut there.
            view.tilt = WIDE_TILT;
            view.clearance = default();
            view.focus = target;
            view.span = span;
            self.film = None;
        }
        self.aim = Some(target);
        self.frame_note = note;
        view.aim = target;
        if !self.shot.manual_zoom {
            view.zoom = span;
        }
    }

    fn frame_routine(&mut self, feed: &Feed, view: &mut View, routine: Routine, live: bool, now: f64) {
        view.story_room = Some(routine.room);
        if !live {
            self.frame_note = "At home · the action ended".into();
            return;
        }
        self.frame_note = "At home".into();
        self.frame_resident(feed, view, routine.who, routine.room, now);
    }

    fn frame_resident(&mut self, feed: &Feed, view: &mut View, who: usize, room: usize, now: f64) {
        view.story_room = Some(room);
        let at = location(feed, who);
        let pose = &feed.view.poses[who];
        if view.quiet_ui && pose.voyage.is_none() && feed.fleet.passenger(who).is_none() {
            self.film(feed, view, who, now);
            return;
        }
        let (target, span) = if view.quiet_ui {
            (at + Vec3::Y, resident_span(feed, who))
        } else if at.y > 1. {
            (center(&feed.data.rooms[room]), 38.)
        } else {
            (at + Vec3::Y, 30.)
        };
        if self.aim.is_none() {
            view.tilt = WIDE_TILT;
            view.clearance = default();
            self.film = None;
        }
        if self.aim.is_none_or(|aim| aim.distance(target) > span) {
            view.focus = target;
        }
        self.aim = Some(target);
        view.aim = target;
        if !self.shot.manual_zoom {
            view.zoom = span;
        }
    }

    /// Hold a film shot on one resident (`lens`). The angle is chosen once,
    /// at the cut, and again when they set off or arrive, the way an editor
    /// cuts on a change of action; between cuts the lens only travels with
    /// them, and the angle and distance stay in the player's hands.
    fn film(&mut self, feed: &Feed, view: &mut View, who: usize, now: f64) {
        let (at, _, walking) = crate::sample_pose(feed, who);
        // The rope is filmed as a place: the lens does not chase feet round it.
        let rope = crate::ring::at_rope(&feed.view, who).map(|(ring, _)| crate::ring::middle(&feed.data, ring.room));
        let at = rope.unwrap_or(at);
        let moving = rope.is_none() && (walking || feed.view.poses[who].act == Act::Travel);
        let same = self.film.is_some_and(|(subject, ..)| subject == who) && self.aim.is_some();
        if !same {
            self.beat = (0, now);
        } else if self.beat.0 == 0
            && now - self.beat.1 >= BEAT_SECONDS
            && feed.view.speed != 0
            && !self.shot.manual_zoom
            && !moving
        {
            // Second half of the shot: come round to the face.
            self.beat = (self.beat.0.saturating_add(1), now);
            self.film = None;
        }
        let held = self
            .film
            .filter(|&(subject, _, was)| subject == who && was == moving && self.aim.is_some());
        let offset = match held {
            Some((_, offset, _)) => offset,
            None => {
                let shot = super::lens::person(feed, who, self.beat.0);
                let keep = self.shot.manual_zoom.then_some(view.zoom);
                shot.cut(view, self.beat.0 == 0);
                if let Some(zoom) = keep {
                    view.zoom = zoom;
                    view.span = zoom;
                }
                let offset = shot.aim - at;
                self.film = Some((who, offset, moving));
                offset
            }
        };
        let target = at + offset;
        // A subject who jumps (a ferry landing, a door) is cut to, not chased.
        if self.aim.is_some_and(|aim| aim.distance(target) > view.zoom.max(4.)) {
            view.focus = target;
        }
        self.aim = Some(target);
        view.aim = target;
    }

    /// Whether the broadcast has anything on screen: a story or a home routine.
    pub fn showing(&self) -> bool {
        self.missed.is_some() || self.exchange.is_some() || self.episode.is_some() || self.routine.is_some() || self.activity.is_some()
    }


    pub fn status(&self) -> Option<(u64, bool)> {
        self.exchange.as_ref().map(|s| (s.event.id, true)).or_else(|| {
            self.episode.as_ref().map(|episode| (episode.event.id, episode.cue.live))
        })
    }

    /// The caption's first line. An ended story names when it happened, so
    /// its headline is not read as the activity now on screen.
    pub(super) fn phase(&self) -> Option<String> {
        if self.trip.is_some() {
            use sim_core::trek::Scene;
            return Some(
                match self.camp_cut.map(|(_, scene)| scene) {
                    Some(Scene::Arrived) => "THERE AT LAST",
                    Some(Scene::Exploring) => "LOOKING ROUND",
                    Some(Scene::Pitching) => "MAKING CAMP",
                    Some(Scene::Settled) => "IN CAMP",
                    Some(Scene::Supper) => "SUPPER IN CAMP",
                    Some(Scene::Evening) => "ROUND THE FIRE",
                    Some(Scene::Asleep) => "THE NIGHT",
                    Some(Scene::Dawn) => "MORNING IN CAMP",
                    Some(Scene::Held) => "HELD UP",
                    Some(Scene::Left) | None => "ON THE TRAIL",
                }
                .into(),
            );
        }
        if self.missed.is_some() {
            return Some("MISSED CONNECTION".into());
        }
        if let Some(scene) = &self.exchange {
            if scene.working() {
                return Some("LIVE".into());
            }
            return Some(format!("LIVE · {} of {}", scene.line + 1, scene.event.said.len()));
        }
        if self.activity.is_some() {
            return Some("LIVE".into());
        }
        let Some(episode) = self.episode.as_ref() else {
            return self.routine.map(|(_, live)| {
                if live {
                    "AT HOME"
                } else {
                    "At home · just now"
                }
                .into()
            });
        };
        Some(if episode.cue.live {
            "LIVE".into()
        } else {
            let time = episode.event.time;
            format!("Earlier · day {} {}", time / 1440 + 1, super::clock(time))
        })
    }

    // Reserve the scene through the pause after the farewell and the cut
    // to the absent person, whose explanation isn't a spoken subtitle.
    pub(super) fn has_dialogue_scene(&self) -> bool {
        self.exchange.is_some() || self.missed.is_some()
    }

    pub(super) fn farewell(&self) -> Option<&Event> {
        let m = self.missed.as_ref()?;
        (m.elapsed < crate::panel::LINE_SECONDS).then_some(m.goodbye.as_ref()?)
    }

    /// Who a missed meeting's shot is of and what the scene says of them:
    /// the one left waiting, then the one who did not come and why.
    pub(super) fn missed_note(&self, feed: &Feed) -> Option<(usize, String, Option<String>)> {
        let m = self.missed.as_ref()?;
        let (absent, _) = m.plan.absent?;
        let d = &feed.data;
        let first = |who: usize| d.people[who].name.split_whitespace().next().unwrap_or("").to_owned();
        if m.elsewhere() == Some(absent) {
            return Some((
                absent,
                format!("Meanwhile · {}", d.people[absent].name),
                Some(format!("{} {}.", first(absent), m.plan.why)),
            ));
        }
        let waiter = if m.plan.who == absent { m.plan.with } else { m.plan.who };
        Some((waiter, format!("{} · waited for {}, who never came", d.people[waiter].name, first(absent)), None))
    }

    pub(super) fn compact(&self, feed: &Feed) -> Option<(String, String)> {
        if self.trip.is_some() && let Some(j) = &feed.view.journey {
            return Some((j.trip.steps.last()?.1.clone(), j.title.clone()));
        }
        if let Some(missed) = &self.missed {
            let m = &missed.plan;
            let d = &feed.data;
            let reason = if let Some((absent, _)) = m.absent
                && m.end.is_some_and(|(at, _)| feed.view.minute >= at + 2 * 1440)
            {
                format!("Two days later, {} still hasn't said sorry.", d.people[absent].name)
            } else if matches!(m.end, Some((_, sim_core::meetup::End::Off))) {
                "The meeting was called off.".into()
            } else {
                m.steps.last()?.1.clone()
            };
            return Some((reason, format!("{} and {} · {} · planned for {}",
                d.people[m.who].name, d.people[m.with].name, d.rooms[m.room].name, super::clock(m.at))));
        }
        if let Some(scene) = &self.exchange {
            let e = &scene.event;
            let d = &feed.data;
            let line = &e.said[scene.line];
            let mut subject = format!("{} and {} · {}",
                d.people[e.actor].name, d.people[scene.other].name, d.rooms[e.room].name);
            if e.kind == "said sorry" {
                subject.push_str(&format!(" · Day {} at {}", e.time / 1440 + 1, super::clock(e.time)));
            } else if let Some(m) = &feed.view.filmed_plan
                && m.event == e.id && m.end.is_some()
            {
                let day = if m.made / 1440 == e.time / 1440 { "Later" } else { "Next day" };
                subject.push_str(&format!(" · {day} at {} · planned for {}",
                    super::clock(e.time), super::clock(m.at)));
            }
            if scene.working()
                && let Some(doing) = crate::haul::caption(feed, e.actor)
                    .or_else(|| crate::fold::caption(feed, e.actor))
                    .or_else(|| crate::plank::caption(feed, e.actor))
            {
                return Some((doing, subject));
            }
            return Some((format!("{} · {}", d.people[line.who].name, line.text), subject));
        }
        if let Some(activity) = self.activity {
            return Some((
                activity.caption(feed),
                feed.data.people[activity.who].name.clone(),
            ));
        }
        let Some(episode) = self.episode.as_ref() else {
            let (routine, live) = self.routine?;
            let d = &feed.data;
            return Some((routine.caption(d, live), d.people[routine.who].name.clone()));
        };
        let subject = match episode.subject {
            Subject::Resident(i) => feed.data.people.get(i).map(|p| p.name.as_str()),
            Subject::Site(i) => feed.data.rooms.get(i).map(|r| r.name.as_str()),
        }
        .unwrap_or("Island");
        if let Some(m) = super::habit::of_event(&feed.view, &episode.event) {
            let place = feed.data.rooms.get(episode.event.room).map_or("", |r| r.name.as_str());
            return Some((super::habit::caption(&feed.data, m), format!("{subject} · {place}")));
        }
        if let Some(doing) = crate::dropped::caption(feed, episode.event.actor) {
            return Some((doing, subject.to_owned()));
        }
        if matches!(episode.subject, Subject::Resident(i) if i == episode.event.actor)
            && let Some(doing) = crate::portage::caption(feed, episode.event.actor)
        {
            return Some((doing, subject.to_owned()));
        }
        if matches!(episode.event.payload, Payload::Spill { .. })
            && let Some(doing) = crate::spill::caption(feed, episode.event.actor)
        {
            return Some((doing, subject.to_owned()));
        }
        if matches!(episode.event.payload, Payload::Gust { .. })
            && let Some(doing) = crate::gust::caption(feed, episode.event.actor)
        {
            return Some((doing, subject.to_owned()));
        }
        if matches!(episode.event.payload, Payload::Runaway { .. })
            && let Some(doing) = crate::runaway::caption(feed, episode.event.actor)
        {
            return Some((doing, subject.to_owned()));
        }
        if matches!(episode.event.payload, Payload::Snatch { .. })
            && let Some(doing) = crate::snatch::caption(feed, episode.event.actor)
        {
            return Some((doing, subject.to_owned()));
        }
        if matches!(episode.event.payload, Payload::Slide { .. })
            && let Some(doing) = crate::ice::caption(feed, episode.event.actor)
        {
            return Some((doing, subject.to_owned()));
        }
        if matches!(episode.event.payload, Payload::Picnic { .. })
            && let Some(doing) = crate::picnic::caption(feed, episode.event.actor)
        {
            return Some((doing, subject.to_owned()));
        }
        if matches!(episode.event.payload, Payload::Gangway { .. })
            && let Some(doing) = crate::gangway::caption(feed, episode.event.actor)
        {
            return Some((doing, subject.to_owned()));
        }
        if matches!(episode.event.payload, Payload::Basket { .. })
            && let Some(doing) = crate::landing::caption(feed, episode.event.actor)
        {
            return Some((doing, subject.to_owned()));
        }
        if matches!(episode.event.payload, Payload::Sweep { .. })
            && let Some(doing) = crate::sweep::caption(feed, episode.event.actor)
        {
            return Some((doing, subject.to_owned()));
        }
        if matches!(episode.event.payload, Payload::Cycling { .. })
            && let Some(doing) = crate::cycling::caption(feed, episode.event.actor)
        {
            return Some((doing, subject.to_owned()));
        }
        if matches!(episode.event.payload, Payload::Tideline { .. })
            && let Some(doing) = crate::tideline::caption(feed, episode.event.actor)
        {
            return Some((doing, subject.to_owned()));
        }
        if matches!(episode.event.payload, Payload::Pass { .. })
            && let Some(doing) = crate::passing::caption(feed, episode.event.actor)
        {
            return Some((doing, subject.to_owned()));
        }
        Some((
            news::headline(&feed.data, &feed.view.events, &episode.event, &feed.view.vessels),
            subject.to_owned(),
        ))
    }
}

/// A search for someone missed puts the regular who noticed on air, with
/// what they said and no word of where the other is; the trail's far end
/// says where, in the island's own words.
#[test]
fn a_noticed_absence_goes_on_air_with_the_regular() {
    let mut sim = sim_core::Sim::new(42, sim_core::EVERYONE);
    // Whenever seed 42's island next has a regular look round after its
    // first week: the minute moves with everything else that happens there.
    let mut minute = 10_080;
    sim.advance(minute);
    while sim.missed().last().is_none_or(|m| m.at != minute) {
        minute += 1;
        assert!(minute < 20 * 1440, "nobody was missed in a fortnight");
        sim.advance(minute);
    }
    let feed = Feed::from_sim(42, sim, minute);
    let m = feed.view.missed.last().cloned().expect("someone was just missed");
    assert_eq!(m.at, minute);
    let (by, who) = (feed.data.people[m.by].name.clone(), feed.data.people[m.who].name.clone());
    let first = |name: &str| name.split_whitespace().next().unwrap().to_owned();
    // The look is a live story about the regular, and leads the island's.
    let event = feed.view.events.iter().find(|e| e.id == m.event).unwrap();
    assert!(story_candidates(&feed.view).any(|e| e.id == m.event));
    let episode = Episode::new(&feed.view, event, "test");
    assert!(episode.cue.live && episode.cue.priority == 4);
    assert!(matches!(episode.subject, Subject::Resident(i) if i == m.by));
    assert!(super::habit::landed(event, m.by, feed.view.minute));
    let director = Director { episode: Some(episode), ..Default::default() };
    assert_eq!(director.noticing(&feed.view).map(|m| m.serial), Some(m.serial));
    assert_eq!(director.target(), Some(crate::finder::Target::Resident(m.by)));
    let (headline, subject) = director.compact(&feed).unwrap();
    assert!(subject.starts_with(&by), "{subject}");
    assert!(headline.contains(&m.said[0].text) && headline.contains(&first(&who)), "{headline}");
    // The regular does not know where they are, and the caption does not say.
    let there = feed.data.rooms[m.instead.room].name.clone();
    assert!(!headline.contains(&there), "{headline}");
    let found = super::habit::found(&feed.data, &feed.view, &m);
    assert!(found.starts_with("Not at ") && found.contains(&first(&who)), "{found}");
    // How far says a walk only where the island found a way.
    let far = super::habit::how_far(&feed.data, &m);
    assert_eq!(far.contains("walk") || far == "close by", m.walk.is_some() && far != "across the water", "{far}");
}

#[test]
fn a_missed_meeting_cuts_to_the_one_who_did_not_come() {
    let feed = Feed::from_sim(42, sim_core::Sim::new(42, sim_core::VILLAGE), 600);
    let minute = feed.view.minute;
    let room = feed.view.poses[0].room;
    let b = feed.view.poses.iter().position(|p| p.room != room).unwrap();
    let plan: sim_core::meetup::Met = serde_json::from_value(serde_json::json!({
        "serial": 1, "made": minute - 60, "who": 0, "with": b, "room": room, "at": minute - 20,
        "end": [minute, "StoodUp"], "absent": [b, "Forgot"],
        "why": "was at the wharf and had forgotten the hour",
    })).unwrap();
    let mut director = Director {
        missed: Some(Missed { plan, goodbye: None, last: 0., elapsed: 0., elsewhere: false }),
        ..Default::default()
    };
    let mut view = View::default();
    let names = &feed.data.people;
    let first = |who: usize| names[who].name.split_whitespace().next().unwrap();
    let missed = director.missed.as_mut().unwrap();
    assert!(missed.frame(&feed, &mut view, 1., true));
    assert_eq!(view.story_room, Some(room));
    let (who, title, text) = director.missed_note(&feed).unwrap();
    assert_eq!((who, text), (0, None));
    assert_eq!(title, format!("{} · waited for {}, who never came", names[0].name, first(b)));
    // The second shot goes to the absent one and says what kept them.
    // (The test island is paused, which holds a shot: move its clock by hand.)
    let missed = director.missed.as_mut().unwrap();
    missed.elapsed = WAITER_SECONDS + 0.5;
    assert!(missed.frame(&feed, &mut view, 2., false));
    assert_eq!(view.story_room, Some(feed.view.poses[b].room));
    assert_eq!(view.focus, view.aim);
    assert!(view.aim.distance(location(&feed, b)) < 1.5);
    assert_eq!(director.target(), Some(crate::finder::Target::Resident(b)));
    let (who, title, text) = director.missed_note(&feed).unwrap();
    assert_eq!(who, b);
    assert!(director.farewell().is_none());
    assert!(director.has_dialogue_scene());
    assert_eq!(title, format!("Meanwhile · {}", names[b].name));
    assert_eq!(text, Some(format!("{} was at the wharf and had forgotten the hour.", first(b))));
    let missed = director.missed.as_mut().unwrap();
    missed.elapsed = WAITER_SECONDS + ELSEWHERE_SECONDS + 1.;
    assert!(!missed.frame(&feed, &mut view, 3., false));
}
