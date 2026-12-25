//! A timed out-and-back run on the ridge path, or a short workout at its foot.

use super::*;

const START: &str = "reach-hill-path";
const TURN: &str = "reach-ridge-trail";
pub const OFFER: &str = "exercise";
const RENDEZVOUS: &str = "waiting for a ridge buddy";
const WINDOW: Minute = 6 * 60;
// Allow for the walk as well as the end of a partner's current activity.
const WAIT_FOR_BUDDY: Minute = 45;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RidgeDate {
    pub buddy: Id,
    pub opens: Minute,
    /// A second chance after one runner waited in vain on Saturday.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub missed: Option<MissedRun>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MissedRun {
    waiter: Id,
    event: u64,
}

impl RidgeDate {
    fn due(self, now: Minute) -> bool {
        (self.opens..self.opens.saturating_add(WINDOW)).contains(&now)
    }
}

fn appeal(person: &Person) -> Option<i32> {
    match person.likes.as_str() {
        "hiking" | "cycling" => Some(100),
        "rowing" | "swimming" => Some(82),
        _ => None,
    }
}

fn training(runs: u32) -> u64 {
    u64::from((runs / 2).min(4))
}

fn friendly(a: &Agent, buddy: Id) -> bool {
    a.bonds
        .get(&buddy)
        .is_none_or(|bond| bond.feud.is_none() && bond.rift.is_none())
}

pub const RECOVERY: &str = "recovery after exercise";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exercise {
    Run,
    Workout,
}

impl Exercise {
    fn provider(self) -> &'static str {
        match self {
            Self::Run => "ridge run",
            Self::Workout => "hill path workout",
        }
    }

    pub fn caption(self) -> &'static str {
        match self {
            Self::Run => "Running the ridge path",
            Self::Workout => "Doing squats at Hill path",
        }
    }

    fn extra_fatigue(self, minutes: i32) -> i32 {
        match self {
            Self::Run => 3 * minutes,
            Self::Workout => 2 * minutes,
        }
    }
}

pub fn active(a: &Agent) -> Option<Exercise> {
    let why = a.activity_reason.as_ref()?;
    [Exercise::Run, Exercise::Workout].into_iter().find(|kind| {
        a.act == Personal
            && why.act == a.act
            && why.start == a.start
            && why.reason.provider == kind.provider()
    })
}

pub fn ridge_turn(data: &Content, start: Id) -> Option<Id> {
    data.rooms
        .iter()
        .position(|r| r.key == TURN && r.parent == start && r.outdoor)
}

impl Sim {
    pub(super) fn exercise_offer(&self, i: Id) -> Option<(Id, i32)> {
        let appeal = appeal(&self.s.data.people[i])?;
        let a = self.get(i);
        let room = self
            .s
            .data
            .rooms
            .iter()
            .position(|r| r.key == START && r.outdoor && !r.private)?;
        if self.s.data.district(room) != self.s.data.district(a.room) {
            return None;
        }
        let (kind, minutes) = self.exercise_session(i, room)?;
        let walk = if a.room == room {
            0
        } else {
            self.walk_estimate(i, a.room, room)?
        };
        if self.s.clock.now % 1440 + walk + minutes > 1260 || walk > 35 {
            return None;
        }
        let now = self.s.clock.now;
        // Save the day's exercise for a break in the weather. A promise
        // takes priority over the usual preference for pickup football.
        let preference = if let Some(date) = self.ridge_date(i).filter(|d| d.due(now + walk)) {
            if kind == Exercise::Workout {
                return None;
            }
            let buddy = self.get(date.buddy);
            if self.waiting_for_runner(date.buddy) == Some(i) {
                // Someone is already at the trailhead. Make the most of
                // their remaining wait while meals and care still compete.
                100
            } else {
                // Leave time for a partner to finish what they're doing
                // and walk over. Try again later if it's still early.
                let arrival = now + walk;
                if arrival + WAIT_FOR_BUDDY < date.opens + WINDOW
                    && buddy.end >= arrival + WAIT_FOR_BUDDY
                {
                    return None;
                }
                68
            }
        } else if self.field_offer(i).is_some() {
            -55
        } else {
            0
        };
        let company = a.room == room && self.exercise_buddy(i, room, kind).is_some();
        Some((
            room,
            appeal - a.fatigue / 25 - walk as i32 / 2
                + if company { 28 } else { 0 }
                + preference,
        ))
    }

    fn exercise_session(&self, i: Id, room: Id) -> Option<(Exercise, Minute)> {
        let a = self.get(i);
        let now = self.s.clock.now;
        let minute = now % 1440;
        let weather = self.weather();
        let free_from = if self.free_day() {
            600
        } else {
            self.leisure_hour(i)?
        };
        if !(free_from..1260).contains(&minute)
            || self.on_shift(i)
            || a.last_exercise_day == Some(now / 1440)
            || a.hunger >= 215
            || a.fatigue >= 880
            || a.strain >= 350
            || a.ill_until > now
            || weather.wind_kmh >= 40
            || weather.celsius <= 1
        {
            return None;
        }
        if self.s.data.people[i].machine.is_some() || self.clinic_recovery_pending(i) {
            return None;
        }
        let turn = ridge_turn(&self.s.data, room)?;
        if !self.s.data.can_enter(i, turn) {
            return None;
        }
        if weather.precip || weather.fog || a.fatigue >= 740 {
            return Some((Exercise::Workout, 8));
        }
        Some((
            Exercise::Run,
            self.untrained_ridge_minutes(i, room, turn)
                .saturating_sub(training(a.ridge_runs))
                .max(10),
        ))
    }

    fn untrained_ridge_minutes(&self, i: Id, room: Id, turn: Id) -> Minute {
        // Cover both legs at roughly 1.5 times this resident's walking pace.
        let walk = self.leg_minutes(room, turn) + self.leg_minutes(turn, room);
        (2 * self.paced_minutes(i, walk)).div_ceil(3).max(10)
    }

    fn exercise_buddy(&self, i: Id, room: Id, kind: Exercise) -> Option<Id> {
        let now = self.s.clock.now;
        self.present[room].iter().copied().find(|&j| {
            let b = self.get(j);
            j != i
                && friendly(self.get(i), j)
                && friendly(b, i)
                && b.partner.is_none()
                && b.end >= now + 6
                && active(b) == Some(kind)
                && (kind == Exercise::Workout || b.start == now)
        })
    }

    fn ridge_date(&self, i: Id) -> Option<RidgeDate> {
        let date = self.get(i).ridge_date?;
        self.active_resident(date.buddy)?;
        (date.buddy != i
            && self.get(date.buddy).ridge_date
                == Some(RidgeDate {
                    buddy: i,
                    ..date
                }))
        .then_some(date)
    }

    fn arrange_ridge_run(&mut self, i: Id, previous: Option<Id>) {
        if self.ridge_date(i).is_some() {
            return;
        }
        // Meet on the next day off. After a shift one or both are often
        // already too tired for the ridge by the time the later shift ends.
        let tomorrow = self.s.clock.now / 1440 + 1;
        let day = tomorrow + 5_u64.saturating_sub(tomorrow % 7);
        let opens = day * 1440 + 600;
        let room = self.get(i).room;
        let Some(j) = self
            .active_residents()
            .filter(|p| p.id != i && p.machine.is_none() && appeal(p).is_some())
            .filter(|p| self.s.data.district(p.home) == self.s.data.district(room))
            .filter(|p| {
                self.ridge_date(p.id).is_none()
                    && friendly(self.get(i), p.id)
                    && friendly(self.get(p.id), i)
            })
            .map(|p| p.id)
            .max_by_key(|&j| {
                let bond = self.get(i).bonds.get(&j);
                (
                    previous == Some(j),
                    bond.map_or(0, |b| b.trust),
                    std::cmp::Reverse(j),
                )
            })
        else {
            return;
        };
        self.set_ridge_date(i, j, opens, None);
        self.log(
            i,
            OFFER,
            "standing plan",
            Some(j),
            format!(
                "{} and {} will try to run together on Day {} if the ridge clears between 10:00 and 16:00.",
                self.s.data.people[i].name,
                self.s.data.people[j].name,
                day + 1
            ),
            Payload::Exercise,
            vec![],
        );
    }

    fn set_ridge_date(&mut self, i: Id, j: Id, opens: Minute, missed: Option<MissedRun>) {
        self.edit(i).ridge_date = Some(RidgeDate { buddy: j, opens, missed });
        self.edit(j).ridge_date = Some(RidgeDate { buddy: i, opens, missed });
    }

    fn clear_ridge_date(&mut self, i: Id, date: RidgeDate) {
        self.edit(i).ridge_date = None;
        self.edit(date.buddy).ridge_date = None;
    }

    fn ridge_closed_through_window(&self, opens: Minute) -> bool {
        (opens..opens + WINDOW).step_by(60).all(|t| {
            let w = self.weather_at(t);
            w.precip || w.fog || w.wind_kmh >= 40 || w.celsius <= 1
        })
    }

    pub(super) fn expire_ridge_date(&mut self, i: Id) {
        let Some(date) = self.ridge_date(i) else {
            return;
        };
        let a = self.get(i);
        let now = self.s.clock.now;
        // Settle a real wait before choosing the next activity. A hungry
        // runner can go for lunch without erasing the missed connection.
        let finished_wait = |runner: &Agent| {
            runner.act == Wait && runner.end == now && date.due(runner.start)
                && runner.activity_reason.as_ref().is_some_and(|why| {
                    why.start == runner.start && why.reason.provider == RENDEZVOUS
                })
        };
        if finished_wait(a) {
            let j = date.buddy;
            let retry = date.opens / 1440 % 7 == 5
                && friendly(a, j) && friendly(self.get(j), i);
            let elapsed = now - a.start;
            let unit = if elapsed == 1 { "minute" } else { "minutes" };
            let mut detail = format!(
                "{} waited {elapsed} {unit} at Hill path for {} and gave up.",
                self.name(i), self.name(j)
            );
            if retry {
                detail.push_str(" They still had Sunday to try again.");
            }
            let event = self.log(i, OFFER, "waited in vain", Some(j), detail.clone(),
                Payload::Exercise, vec![]);
            self.remember(i, event, detail);
            if retry {
                self.set_ridge_date(i, j, date.opens + 1440, Some(MissedRun { waiter: i, event }));
            } else {
                self.clear_ridge_date(i, date);
            }
            return;
        }
        // At closing time both may wake in the same batch. Let the one
        // at the trailhead tell what happened, regardless of roster order.
        if now < date.opens.saturating_add(WINDOW) || finished_wait(self.get(date.buddy)) {
            return;
        }
        // A washed-out Saturday still leaves one day off. Keep the same
        // promise for Sunday, even if a solo runner finishes this evening.
        let closed = self.ridge_closed_through_window(date.opens);
        if closed
            && date.opens / 1440 % 7 == 5
            && self.s.clock.now / 1440 == date.opens / 1440
            && friendly(self.get(i), date.buddy)
            && friendly(self.get(date.buddy), i)
        {
            let j = date.buddy;
            self.set_ridge_date(i, j, date.opens + 1440, None);
            self.log(
                i,
                OFFER,
                "postponed",
                Some(j),
                format!(
                    "The ridge never cleared. {} and {} will try again tomorrow at Hill path.",
                    self.s.data.people[i].name, self.s.data.people[j].name
                ),
                Payload::Exercise,
                vec![],
            );
            return;
        }
        let reason = if closed {
            "the weather kept them off the ridge"
        } else {
            "they couldn't get to Hill path at the same time"
        };
        self.skip_ridge_date(i, date, reason);
    }

    pub(super) fn football_over_ridge(&mut self, i: Id) {
        if let Some(date) = self.ridge_date(i)
            && date.opens / 1440 == self.s.clock.now / 1440
        {
            let reason = format!("{} chose football at Hill path", self.s.data.people[i].name);
            self.skip_ridge_date(i, date, &reason);
        } else if self.exercise_offer(i).is_some() {
            self.log(
                i,
                OFFER,
                "football instead",
                None,
                format!(
                    "{} chose football at Hill path over exercise.",
                    self.s.data.people[i].name
                ),
                Payload::Exercise,
                vec![],
            );
        }
    }

    fn skip_ridge_date(&mut self, i: Id, date: RidgeDate, reason: &str) {
        self.clear_ridge_date(i, date);
        self.log(
            i,
            OFFER,
            "buddy skipped",
            Some(date.buddy),
            format!(
                "{} and {} skipped their ridge run because {reason}.",
                self.s.data.people[i].name, self.s.data.people[date.buddy].name
            ),
            Payload::Exercise,
            vec![],
        );
    }

    /// A real wait at the trailhead, not just a plan for a later day.
    pub(super) fn waiting_for_runner(&self, i: Id) -> Option<Id> {
        let a = self.get(i);
        let now = self.s.clock.now;
        if a.act != Wait || a.end <= now {
            return None;
        }
        let why = a.activity_reason.as_ref()?;
        let date = self.ridge_date(i)?;
        (why.reason.provider == RENDEZVOUS && why.start == a.start && date.due(now))
            .then_some(date.buddy)
    }

    pub(super) fn begin_exercise(&mut self, i: Id, plan: Plan) {
        let room = self.get(i).room;
        let now = self.s.clock.now;
        let Some((kind, duration)) = self
            .exercise_session(i, room)
            .filter(|(_, minutes)| now % 1440 + minutes <= 1260)
        else {
            self.log(
                i,
                OFFER,
                "skipped",
                None,
                format!(
                    "{} put off exercise as conditions changed on the way to Hill path.",
                    self.s.data.people[i].name
                ),
                Payload::Exercise,
                vec![],
            );
            // Reconsider ordinary needs on the next minute.
            self.start(i, Wait, room, 1);
            return;
        };
        if kind == Exercise::Run
            && let Some(date) = self.ridge_date(i).filter(|date| date.due(now))
            && friendly(self.get(i), date.buddy)
            && friendly(self.get(date.buddy), i)
        {
            let j = date.buddy;
            let buddy = self.get(j);
            if buddy.room == room
                && self.waiting_for_runner(j) == Some(i)
                && let Some(why) = buddy.activity_reason.as_ref()
                && let Some((Exercise::Run, other_duration)) = self.exercise_session(j, room)
                && now % 1440 + duration.max(other_duration) <= 1260
            {
                let reason = why.reason.clone();
                let waited = now - buddy.start;
                let first = &self.s.data.people[j].name;
                let second = &self.s.data.people[i].name;
                let mut detail = match waited {
                    0 => format!("{first} and {second} reached Hill path together."),
                    1 => format!("{first} waited just a minute at Hill path for {second}."),
                    _ => format!("{first} waited {waited} minutes at Hill path for {second}."),
                };
                if duration == other_duration {
                    detail.push_str(" They set off up the ridge side by side.");
                } else {
                    let (fast, slow) = if duration < other_duration {
                        (second, first)
                    } else {
                        (first, second)
                    };
                    detail.push_str(&format!(" {fast} slowed down to take the ridge at {slow}’s pace."));
                }
                let lines = if let Some(miss) = date.missed {
                    if waited == 0 {
                        [(i, "Look at that. Both of us this time."), (j, "Quick, before the fog gets here too.")]
                    } else if miss.waiter == i {
                        [(j, "I owed you a wait."), (i, "You did. I nearly turned back.")]
                    } else {
                        [(i, "Sorry about yesterday. I thought you'd go without me."),
                         (j, "I know what the top looks like. I came for the company.")]
                    }
                } else if duration != other_duration {
                    let (fast, slow) = if duration < other_duration { (i, j) } else { (j, i) };
                    if self.get(slow).ridge_runs == 0 {
                        [(slow, "How far up do we go?"), (fast, "You tell me when to turn round.")]
                    } else {
                        [(slow, "Go on ahead. I'll catch you on the way down."),
                         (fast, "And miss all the gossip? You set the pace.")]
                    }
                } else if waited >= 15 {
                    [(i, "How long have you been here?"), (j, "Long enough to warm up twice.")]
                } else {
                    [(j, "Race you to the top?"), (i, "Ask me again on the way down.")]
                };
                self.clear_ridge_date(i, date);
                let meeting = if date.missed.is_some() { "buddy reunion" } else { "buddy met" };
                let event = self.log(i, OFFER, meeting, Some(j), detail, Payload::Exercise,
                    date.missed.map(|m| m.event).into_iter().collect());
                if let Some(e) = self.s.event_mut(event) {
                    e.said = lines.into_iter().map(|(who, text)| Line { who, text: text.into() }).collect();
                }
                let shared = duration.max(other_duration);
                self.start_exercise(j, kind, shared, Some(i), Some(reason));
                self.start_exercise(i, kind, shared, Some(j), plan.why);
                return;
            }
            let wait = WAIT_FOR_BUDDY.min(date.opens + WINDOW - now);
            // Once here, honour the wait even if the other runner started
            // something new during our walk.
            if let Some(mut reason) = plan.why.clone() {
                self.start(i, Wait, room, wait);
                reason.provider = RENDEZVOUS.into();
                self.edit(i).activity_reason = Some(ActivityReason {
                    hall_chair: None,
                    act: Wait,
                    start: now,
                    reason,
                });
                return;
            }
        }
        if let Some(date) = self.ridge_date(i).filter(|date| date.due(now)) {
            let name = &self.s.data.people[i].name;
            let reason = match kind {
                Exercise::Run => format!("{name} went ahead without {}", self.s.data.people[date.buddy].name),
                Exercise::Workout => format!("{name} switched to a shorter workout"),
            };
            self.skip_ridge_date(i, date, &reason);
        }
        let buddy = self.exercise_buddy(i, room, kind);
        if kind == Exercise::Run && let Some(j) = buddy {
            // Two solo runners can set off in the very same minute. They
            // take the slower pace, just like a pair who planned to meet.
            let end = self.get(j).end;
            if end < now + duration {
                self.s.clock.queue.remove(&(end, j));
                self.s.clock.schedule(now + duration, j);
                self.edit(j).end = now + duration;
            }
            self.pair_stranded_runners(i, j);
        }
        let duration = buddy.map_or(duration, |j| self.get(j).end - now);
        self.start_exercise(i, kind, duration, buddy, plan.why);
    }

    fn pair_stranded_runners(&mut self, i: Id, j: Id) {
        let wait = |who| self.s.events.iter().rev()
            .take_while(|e| e.time == self.s.clock.now)
            .find(|e| e.actor == who && e.system == OFFER && e.kind == "waited in vain")
            .map(|e| e.id);
        let (Some(left), Some(right)) = (wait(i), wait(j)) else { return };
        let detail = format!("{} and {} set off up the ridge together instead.", self.name(i), self.name(j));
        let event = self.log(i, OFFER, "new partners", Some(j), detail, Payload::Exercise,
            vec![left.min(right), left.max(right)]);
        if let Some(e) = self.s.event_mut(event) {
            e.said = vec![
                Line { who: i, text: "Yours didn't show either?".into() },
                Line { who: j, text: "No. How fast do you run?".into() },
                Line { who: i, text: "Today? Same as you.".into() },
            ];
        }
    }

    fn start_exercise(
        &mut self,
        i: Id,
        kind: Exercise,
        duration: Minute,
        buddy: Option<Id>,
        reason: Option<Reason>,
    ) {
        let room = self.get(i).room;
        let now = self.s.clock.now;
        let saved = if kind == Exercise::Run && buddy.is_none() {
            ridge_turn(&self.s.data, room).map_or(0, |turn| {
                self.untrained_ridge_minutes(i, room, turn)
                    .saturating_sub(duration)
            })
        } else {
            0
        };
        let improvement = if saved > 0 {
            format!(" Practice saved {saved} minutes on this route.")
        } else {
            String::new()
        };
        self.start(i, Personal, room, duration);
        let a = self.edit(i);
        a.session = None;
        a.last_exercise_day = Some(now / 1440);
        a.partner = buddy;
        a.activity_reason = reason.map(|mut reason| {
            reason.provider = kind.provider().into();
            ActivityReason {
                hall_chair: None,
                act: Personal,
                start: now,
                reason,
            }
        });
        if let Some(j) = buddy {
            self.edit(j).partner = Some(i);
        }
        let name = &self.s.data.people[i].name;
        let company = buddy.map_or_else(String::new, |j| {
            format!(" with {}", self.s.data.people[j].name)
        });
        let activity = match kind {
            Exercise::Run => "a run up the ridge and back",
            Exercise::Workout => "a short set of squats at Hill path",
        };
        let adjustment = if kind == Exercise::Workout {
            let weather = self.weather();
            if weather.precip {
                " Rain kept the session short."
            } else if weather.fog {
                " Fog kept them off the ridge."
            } else {
                " They were already tired."
            }
        } else {
            ""
        };
        self.log(
            i,
            OFFER,
            "started",
            buddy,
            format!("{name} started {activity}{company}.{adjustment}{improvement}"),
            Payload::Exercise,
            vec![],
        );
    }

    pub(super) fn finish_exercise(&mut self, i: Id, kind: Exercise, minutes: i32) {
        let buddy = self
            .get(i)
            .partner
            .filter(|&j| active(self.get(j)) == Some(kind));
        let practice = if kind == Exercise::Run {
            training(self.get(i).ridge_runs)
        } else {
            0
        };
        let extra = kind.extra_fatigue(minutes) - 3 * practice as i32;
        let a = self.edit(i);
        a.fatigue += extra;
        a.strain += 2 * minutes - 2 * practice as i32;
        a.emotion = (a.emotion + 12).min(1000);
        if kind == Exercise::Run {
            a.ridge_runs = a.ridge_runs.saturating_add(1);
        }
        let name = &self.s.data.people[i].name;
        let detail = match (kind, buddy) {
            (Exercise::Run, Some(j)) => format!(
                "{name} came back down the ridge with {} after {minutes} minutes.",
                self.s.data.people[j].name
            ),
            (Exercise::Run, None) => format!("{name} ran the ridge in {minutes} minutes."),
            (Exercise::Workout, _) => format!("{name} finished {minutes} minutes of squats."),
        };
        self.log(
            i,
            OFFER,
            "finished",
            buddy,
            detail,
            Payload::Exercise,
            vec![],
        );
        if kind == Exercise::Run {
            // Both finishes are settled before the next round of choices.
            // Count the shared run once, and only if both made it back.
            if let Some(j) = buddy
                && i < j
                && self.get(j).partner == Some(i)
                && self.get(j).end == self.s.clock.now
            {
                self.bond_over(i, j, 2);
            }
            self.arrange_ridge_run(i, buddy);
        }
    }

    pub(super) fn exercise_recovery(&self, i: Id) -> bool {
        let a = self.get(i);
        a.end == self.s.clock.now && active(a).is_some() && a.fatigue >= 730 && a.hunger < 240
    }

    pub(super) fn begin_exercise_recovery(&mut self, i: Id) {
        let room = self.get(i).room;
        let saved = if active(self.get(i)) == Some(Exercise::Run) {
            2 * training(self.get(i).ridge_runs.saturating_sub(1))
        } else {
            0
        };
        let minutes = 25 - saved;
        self.start(i, Rest, room, minutes);
        let improvement = if saved > 0 {
            format!(" Their ridge habit cut {saved} minutes from the breather.")
        } else {
            String::new()
        };
        self.log(
            i,
            OFFER,
            "recovery",
            None,
            format!(
                "{} took {minutes} minutes to catch their breath after exercise.{improvement}",
                self.s.data.people[i].name
            ),
            Payload::Exercise,
            vec![],
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_plan(room: Id) -> Plan {
        Plan {
            visit: None,
            packed: None,
            act: Personal,
            to: room,
            peer: None,
            score: 0,
            errand: None,
            chore: None,
            why: Some(Reason::default()),
        }
    }

    fn clear_weekend() -> (Sim, Id, Id, Id) {
        let mut sim = Sim::new(42, ISLAND);
        let room = sim.s.data.rooms.iter().position(|r| r.key == START).unwrap();
        let (i, j) = {
            let mut runners = sim.active_residents().filter(|p| {
                appeal(p).is_some() && sim.s.data.district(p.home) == sim.s.data.district(room)
            });
            (runners.next().unwrap().id, runners.next().unwrap().id)
        };
        let saturday = (0..52)
            .map(|week| (week * 7 + 5) * 1440 + 600)
            .find(|&t| [t, t + 1440].iter().all(|&time| {
                let w = sim.weather_at(time);
                !w.precip && !w.fog && w.wind_kmh < 40 && w.celsius > 1
            }))
            .unwrap();
        sim.s.clock.now = saturday;
        for who in [i, j] {
            let old = sim.get(who).room;
            sim.present[old].remove(&who);
            sim.present[room].insert(who);
            let a = sim.edit(who);
            a.room = room;
            a.fatigue = 0;
            a.hunger = 0;
        }
        (sim, room, i, j)
    }

    #[test]
    fn two_stranded_runners_can_find_each_other() {
        let (mut sim, room, i, j) = clear_weekend();
        let opens = sim.s.clock.now;
        let mut others = (0..).filter(|&id| id != i && id != j);
        for runner in [i, j] {
            sim.set_ridge_date(runner, others.next().unwrap(), opens, None);
            sim.begin_exercise(runner, run_plan(room));
        }
        sim.s.clock.now += WAIT_FOR_BUDDY;
        for runner in [i, j] {
            sim.expire_ridge_date(runner);
        }
        sim.edit(i).ridge_runs = 10;
        for runner in [i, j] {
            sim.begin_exercise(runner, run_plan(room));
        }
        assert_eq!(sim.get(i).partner, Some(j));
        assert_eq!(sim.get(i).end, sim.get(j).end);
        assert!(sim.s.clock.queue.contains(&(sim.get(i).end, i)));
        let mut stories = crate::stories::Stories::default();
        for e in &sim.s.events {
            stories.observe(e);
        }
        let told = stories.told(&sim, None, 10);
        let story = told.iter().find(|t| t.category == "Ridge partners").unwrap();
        assert_eq!(story.cited.len(), 3);
        assert!(story.story.contains("Same as you."));
    }

    #[test]
    fn a_missed_saturday_can_be_made_up_on_sunday() {
        let (mut sim, room, i, j) = clear_weekend();
        let saturday = sim.s.clock.now;
        sim.set_ridge_date(i, j, saturday, None);
        sim.edit(j).end = saturday + 80;
        sim.begin_exercise(i, run_plan(room));
        assert_eq!(sim.waiting_for_runner(i), Some(j));
        sim.s.clock.now += WAIT_FOR_BUDDY;
        sim.expire_ridge_date(i);
        let retry = sim.ridge_date(j).unwrap();
        assert_eq!(retry.opens, saturday + 1440);
        assert_eq!(retry.missed.unwrap().waiter, i);
        let mut stories = crate::stories::Stories::default();
        stories.observe(sim.s.events.back().unwrap());
        assert!(stories.told(&sim, None, 10).is_empty());

        sim.s.clock.now = retry.opens;
        sim.begin_exercise(j, run_plan(room));
        sim.s.clock.now += 3;
        sim.begin_exercise(i, run_plan(room));
        let met = sim.s.events.iter().find(|e| e.kind == "buddy reunion").unwrap();
        assert_eq!(met.said[0].who, j);
        assert_eq!(met.said[1].who, i);
        let mut unrelated = met.clone();
        unrelated.parents.clear();
        stories.observe(&unrelated);
        assert!(stories.told(&sim, None, 10).is_empty());
        stories.observe(met);
        let told = stories.told(&sim, None, 10);
        assert_eq!(told.len(), 1);
        assert_eq!(told[0].cited, [retry.missed.unwrap().event, met.id]);
        assert!(told[0].story.contains("I owed you a wait"));
        assert!(sim.ridge_date(j).is_none());
    }

    #[test]
    fn two_days_of_bad_weather_only_postpone_a_run_once() {
        let mut sim = Sim::new(42, ISLAND);
        let (i, j) = {
            let mut runners = sim.active_residents().filter(|p| appeal(p).is_some());
            (runners.next().unwrap().id, runners.next().unwrap().id)
        };
        let saturday = (0..52)
            .map(|week| (week * 7 + 5) * 1440 + 600)
            .find(|&start| {
                sim.ridge_closed_through_window(start)
                    && sim.ridge_closed_through_window(start + 1440)
            })
            .unwrap();
        sim.set_ridge_date(i, j, saturday, None);
        sim.s.clock.now = saturday + WINDOW;
        sim.expire_ridge_date(i);
        sim.expire_ridge_date(j);
        assert_eq!(sim.ridge_date(i).unwrap().opens, saturday + 1440);
        assert_eq!(sim.ridge_date(j).unwrap().buddy, i);
        sim.s.clock.now += 1440;
        sim.expire_ridge_date(j);
        assert!(sim.get(i).ridge_date.is_none() && sim.get(j).ridge_date.is_none());
        assert_eq!(sim.s.events.iter().filter(|e| e.kind == "postponed").count(), 1);
    }

    #[test]
    fn partners_wait_run_at_the_slower_pace_and_build_trust_once() {
        let mut sim = Sim::new(42, ISLAND);
        let room = sim.s.data.rooms.iter().position(|r| r.key == START).unwrap();
        let i = sim
            .active_residents()
            .find(|p| {
                appeal(p).is_some() && sim.s.data.district(p.home) == sim.s.data.district(room)
            })
            .unwrap()
            .id;
        sim.edit(i).room = room;
        // Arrange on a weekday before a clear Saturday.
        let day = (0..52)
            .map(|week| week * 7 + 5)
            .find(|day| {
                let w = sim.weather_at(day * 1440 + 600);
                !w.precip && !w.fog && w.wind_kmh < 40 && w.celsius > 1
            })
            .unwrap();
        sim.s.clock.now = (day - 3) * 1440 + 1100;
        sim.arrange_ridge_run(i, None);
        let date = sim.ridge_date(i).unwrap();
        assert_eq!(date.opens, day * 1440 + 600);
        let j = date.buddy;
        sim.s.clock.now = date.opens;
        for (who, other) in [(i, j), (j, i)] {
            let a = sim.edit(who);
            a.room = room;
            a.fatigue = 0;
            a.hunger = 0;
            a.bonds.remove(&other);
        }
        // A partner can't join before the wait ends. Save the outing.
        sim.edit(j).end = date.opens + WAIT_FOR_BUDDY;
        assert!(sim.exercise_offer(i).is_none());
        sim.edit(j).end = date.opens + 18;
        sim.edit(i).ridge_runs = 8;
        assert!(sim.exercise_offer(i).is_some());
        sim.edit(i).fatigue = 750;
        assert!(sim.exercise_offer(i).is_none());
        sim.edit(i).fatigue = 0;
        let plan = run_plan(room);
        let duration = sim.exercise_session(i, room).unwrap().1
            .max(sim.exercise_session(j, room).unwrap().1);
        sim.begin_exercise(i, plan.clone());
        let plans = sim.plans_ahead();
        assert_eq!(plans.len(), 1);
        assert_eq!((plans[0].1, plans[0].2, plans[0].3), (room, i, j));
        sim.s.clock.now += 18;
        sim.begin_exercise(j, plan);
        for (who, other) in [(i, j), (j, i)] {
            assert_eq!(active(sim.get(who)), Some(Exercise::Run));
            assert_eq!(sim.get(who).partner, Some(other));
            assert_eq!(sim.get(who).end, sim.s.clock.now + duration);
            assert!(sim.ridge_date(who).is_none());
        }
        assert!(sim.plans_ahead().is_empty());
        // A solo runner with an earlier place in the roster shouldn't
        // displace a pair from the first Watch choice.
        let solo = (0..).find(|&k| k != i && k != j).unwrap();
        sim.edit(solo).room = room;
        sim.start_exercise(solo, Exercise::Run, 20, None, Some(Reason::default()));
        let watch = sim.pursuing(crate::pursuits::Pursuit::Exercise);
        assert_eq!(watch, vec![i.min(j), i.max(j), solo]);
        let meeting = sim.s.events.iter().find(|e| e.kind == "buddy met").unwrap();
        assert!(meeting.detail.contains("waited 18 minutes"));
        sim.s.clock.now += duration;
        for who in [i, j] {
            sim.finish_exercise(who, Exercise::Run, duration as i32);
        }
        assert_eq!(sim.get(i).bonds[&j].trust, 2);
        assert_eq!(sim.get(j).bonds[&i].trust, 2);
        assert_eq!(sim.ridge_date(i).unwrap().buddy, j);
    }
}
