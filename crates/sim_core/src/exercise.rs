//! A timed out-and-back run on the ridge path, or a short workout at its foot.

use super::*;

const START: &str = "reach-hill-path";
const TURN: &str = "reach-ridge-trail";
pub const OFFER: &str = "exercise";
const RENDEZVOUS: &str = "waiting for a ridge buddy";
const WINDOW: Minute = 75;
const WAIT_FOR_BUDDY: Minute = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RidgeDate {
    pub buddy: Id,
    pub opens: Minute,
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
        let football = self.field_offer(i).is_some();
        let standing = kind == Exercise::Run
            && self
                .ridge_date(i)
                .is_some_and(|date| date.due(self.s.clock.now + walk) && !football);
        let company = a.room == room && self.exercise_buddy(i, room, kind).is_some();
        Some((
            room,
            appeal - a.fatigue / 25 - walk as i32 / 2
                + if company { 28 } else { 0 }
                + if standing { 68 } else { 0 }
                - if football { 55 } else { 0 }
                + self.fresh_morning(i),
        ))
    }

    /// The pull of a free morning on legs that slept well. A free day opens
    /// the resident's own pastime at ten as well (`free_daytime`), and its
    /// capped appeal would otherwise outrank the run every time, so someone
    /// who likes the ridge only got out once the pastime's minutes were spent.
    /// Before noon a rested body wants the run first and keeps the pastime for
    /// later in the day; the pull fades as the morning's fatigue builds, so a
    /// short night or a busy early start still leaves the pastime ahead.
    fn fresh_morning(&self, i: Id) -> i32 {
        if !self.free_day() || self.s.clock.now % 1440 >= 12 * 60 {
            return 0;
        }
        ((480 - self.get(i).fatigue) / 4).clamp(0, 60)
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
            || self.second_shift_open(i).is_some()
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
                    opens: date.opens,
                }))
        .then_some(date)
    }

    fn arrange_ridge_run(&mut self, i: Id, previous: Option<Id>) {
        if self.ridge_date(i).is_some() {
            return;
        }
        let tomorrow = self.s.clock.now / 1440 + 1;
        let room = self.get(i).room;
        let slot = |j| {
            if tomorrow % 7 >= 5 {
                Some(600)
            } else {
                self.leisure_hour(j).filter(|hour| *hour + WINDOW <= 1260)
            }
        };
        let Some(my_slot) = slot(i) else { return };
        let Some((j, opens)) = self
            .active_residents()
            .filter(|p| p.id != i && p.machine.is_none() && appeal(p).is_some())
            .filter(|p| self.s.data.district(p.home) == self.s.data.district(room))
            .filter(|p| {
                self.ridge_date(p.id).is_none()
                    && friendly(self.get(i), p.id)
                    && friendly(self.get(p.id), i)
            })
            .filter_map(|p| Some((p.id, tomorrow * 1440 + my_slot.max(slot(p.id)?))))
            .max_by_key(|&(j, _)| {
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
        self.edit(i).ridge_date = Some(RidgeDate { buddy: j, opens });
        self.edit(j).ridge_date = Some(RidgeDate { buddy: i, opens });
        let minute = opens % 1440;
        self.log(
            i,
            OFFER,
            "standing plan",
            Some(j),
            format!(
                "{} and {} penciled in a ridge run for Day {} at {:02}:{:02} if they're both free.",
                self.s.data.people[i].name,
                self.s.data.people[j].name,
                tomorrow + 1,
                minute / 60,
                minute % 60
            ),
            Payload::Exercise,
            vec![],
        );
    }

    fn clear_ridge_date(&mut self, i: Id, date: RidgeDate) {
        self.edit(i).ridge_date = None;
        self.edit(date.buddy).ridge_date = None;
    }

    pub(super) fn expire_ridge_date(&mut self, i: Id) {
        let Some(date) = self.ridge_date(i) else {
            return;
        };
        if self.s.clock.now < date.opens.saturating_add(WINDOW) {
            return;
        }
        let j = date.buddy;
        let weather = self.weather_at(date.opens);
        let reason =
            if weather.precip || weather.fog || weather.wind_kmh >= 40 || weather.celsius <= 1 {
                "the weather at the planned hour wasn't right for the ridge".to_owned()
            } else if let Some(tired) = [i, j].into_iter().find(|&who| self.get(who).fatigue >= 740)
            {
                format!("{} was too tired", self.s.data.people[tired].name)
            } else if let Some(busy) = [i, j].into_iter().find(|&who| {
                let a = self.get(who);
                a.start <= date.opens && a.end >= date.opens + WINDOW
            }) {
                format!(
                    "{} was tied up through the meeting window",
                    self.s.data.people[busy].name
                )
            } else {
                "their schedules didn't bring them to Hill path together".to_owned()
            };
        self.skip_ridge_date(i, date, &reason);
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
                && buddy.act == Wait
                && buddy.end > now
                && let Some(why) = buddy.activity_reason.as_ref()
                && why.reason.provider == RENDEZVOUS
                && why.start == buddy.start
                && let Some((Exercise::Run, other_duration)) = self.exercise_session(j, room)
                && now % 1440 + duration.max(other_duration) <= 1260
            {
                let reason = why.reason.clone();
                self.clear_ridge_date(i, date);
                self.log(
                    i,
                    OFFER,
                    "buddy met",
                    Some(j),
                    format!(
                        "{} and {} met at Hill path for their planned ridge run.",
                        self.s.data.people[i].name, self.s.data.people[j].name
                    ),
                    Payload::Exercise,
                    vec![],
                );
                let shared = duration.max(other_duration);
                self.start_exercise(j, kind, shared, Some(i), Some(reason));
                self.start_exercise(i, kind, shared, Some(j), plan.why);
                return;
            }
            if self
                .get(i)
                .activity_reason
                .as_ref()
                .is_none_or(|why| why.reason.provider != RENDEZVOUS)
                && now + WAIT_FOR_BUDDY < date.opens + WINDOW
                && let Some(mut reason) = plan.why.clone()
            {
                self.start(i, Wait, room, WAIT_FOR_BUDDY);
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
        let buddy = self.exercise_buddy(i, room, kind);
        let duration = buddy.map_or(duration, |j| self.get(j).end - now);
        self.start_exercise(i, kind, duration, buddy, plan.why);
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
        let displaced = self
            .get(i)
            .weighed
            .iter()
            .find(|option| {
                option.why.as_ref().is_none_or(|why| why.provider != OFFER)
                    && self.s.data.route_for(i, room, option.to).is_some()
            })
            .map(|option| {
                let place = &self.s.data.rooms[option.to].name;
                match option.act {
                    Personal if let Some(errand) = option.errand => {
                        format!("{} at {place}", self.s.data.errands[errand].name)
                    }
                    Personal if option.to == self.s.data.people[i].home => "time at home".into(),
                    Personal => format!("leisure at {place}"),
                    Talk => format!("a chat at {place}"),
                    Eat => format!("a meal at {place}"),
                    Rest => format!("rest at {place}"),
                    _ => format!("the planned stop at {place}"),
                }
            })
            .unwrap_or_else(|| "part of their free hour".into());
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
            format!("{name} chose {activity}{company} over {displaced}.{adjustment}{improvement}"),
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
        self.log(
            i,
            OFFER,
            "finished",
            buddy,
            format!(
                "{name} finished {} after {minutes} minutes and came away tired.",
                match kind {
                    Exercise::Run => "the ridge run",
                    Exercise::Workout => "the workout",
                }
            ),
            Payload::Exercise,
            vec![],
        );
        if kind == Exercise::Run {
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

    #[test]
    fn ordinary_fortnight_shows_ridge_practice_and_missed_company() {
        let mut sim = Sim::new(42, ISLAND);
        let mut seen = None;
        let mut practiced = None;
        let mut missed = None;
        for end in (15..=14 * 1440).step_by(15) {
            sim.advance(end);
            for event in sim
                .s
                .events
                .iter()
                .rev()
                .take_while(|event| seen.is_none_or(|id| event.id > id))
            {
                if event.system != OFFER {
                    continue;
                }
                if event.detail.contains("Practice saved") || event.detail.contains("habit cut") {
                    practiced = Some(event.detail.clone());
                }
                if event.kind == "buddy skipped"
                    && event.peer.is_some()
                    && event.detail.contains("because")
                {
                    missed = Some(event.detail.clone());
                }
            }
            seen = sim.s.events.back().map(|event| event.id);
        }
        assert!(
            practiced.is_some() && missed.is_some(),
            "practice {practiced:?}, missed plan {missed:?}"
        );
        eprintln!("{} {}", practiced.unwrap(), missed.unwrap());
    }

    #[test]
    fn residents_choose_runs_and_workouts_in_an_ordinary_week() {
        let mut sim = Sim::new(42, ISLAND);
        let mut run = false;
        let mut workout = false;
        for end in (4..=8 * 1440).step_by(4) {
            sim.advance(end);
            if !(600..=1170).contains(&(end % 1440)) {
                continue;
            }
            for p in sim.active_residents() {
                let a = sim.get(p.id);
                if end <= a.start || end >= a.end {
                    continue;
                }
                match active(a) {
                    Some(Exercise::Run) => run = true,
                    Some(Exercise::Workout) => workout = true,
                    None => {}
                }
            }
            if run && workout {
                break;
            }
        }
        assert!(run && workout, "ridge run {run}, outdoor workout {workout}");
    }

    #[test]
    fn a_rested_hiker_runs_the_ridge_on_a_free_morning() {
        let mut sim = Sim::new(42, VILLAGE);
        let mut seen = None;
        'week: for end in (4..=7 * 1440).step_by(4) {
            sim.advance(end);
            if !sim.free_day() || !(600..720).contains(&(end % 1440)) {
                continue;
            }
            for p in sim.active_residents() {
                let a = sim.get(p.id);
                if p.likes == "hiking"
                    && end > a.start
                    && end < a.end
                    && active(a) == Some(Exercise::Run)
                {
                    seen = Some(p.id);
                    break 'week;
                }
            }
        }
        assert!(seen.is_some(), "no hiker ran the ridge on a free morning");
    }

    #[test]
    fn ridge_run_costs_recovery_time_and_conditions_shorten_or_cancel_it() {
        let mut sim = Sim::new(42, VILLAGE);
        let lou = sim
            .s
            .data
            .people
            .iter()
            .position(|p| p.name == "Lou Day")
            .unwrap();
        let room = sim
            .s
            .data
            .rooms
            .iter()
            .position(|r| r.key == START)
            .unwrap();
        let neve = sim
            .s
            .data
            .people
            .iter()
            .position(|p| p.name == "Neve Rice")
            .unwrap();
        super::super::tests::relocate(&mut sim, lou, room);
        super::super::tests::relocate(&mut sim, neve, room);
        let now = (5 * 1440 + 600..6 * 1440 + 1100)
            .find(|&now| {
                let w = sim.weather_at(now);
                (600..1150).contains(&(now % 1440))
                    && w.celsius > 1
                    && w.wind_kmh < 40
                    && !w.fog
                    && !w.precip
            })
            .unwrap();
        // Keep the rest of the village out of the decision fixture.
        sim.s.clock.queue.clear();
        sim.s.clock.now = now;
        // The fixture is a free day, whose daytime also opens each resident's
        // own pastime (`free_daytime`). Both have already had today's share,
        // so the run competes with the rest of the day, not the pastime.
        for who in [lou, neve] {
            sim.edit(who).pastime_today = (now / 1440, crate::skills::FREE_PASTIME_MINUTES);
        }
        let a = sim.edit(lou);
        a.hunger = 0;
        a.fatigue = 890;
        assert!(sim.exercise_offer(lou).is_none());
        sim.edit(lou).fatigue = 760;
        assert_eq!(
            sim.exercise_session(lou, room),
            Some((Exercise::Workout, 8))
        );
        sim.edit(lou).fatigue = 729;
        let wet = (5 * 1440 + 600..6 * 1440 + 1100)
            .find(|&minute| {
                let w = sim.weather_at(minute);
                (600..1150).contains(&(minute % 1440))
                    && w.celsius > 1
                    && w.wind_kmh < 40
                    && w.precip
            })
            .unwrap();
        sim.s.clock.now = wet;
        assert_eq!(
            sim.exercise_session(lou, room),
            Some((Exercise::Workout, 8))
        );
        sim.s.clock.now = now;
        let (plan, trace, weighed, _) = sim.choose(lou);
        assert_eq!(plan.why.as_ref().unwrap().provider, OFFER, "{trace}");
        sim.edit(lou).weighed = weighed;
        sim.run_plan(lou, plan);
        assert_eq!(active(sim.get(lou)), Some(Exercise::Run));
        assert!(sim.s.events.iter().any(|e| e.actor == lou
            && e.system == OFFER
            && e.kind == "started"
            && e.detail.contains(" over ")));
        let a = sim.edit(neve);
        a.hunger = 0;
        a.fatigue = 900;
        assert!(sim.exercise_offer(neve).is_none());
        assert_eq!(sim.get(lou).partner, None);
        sim.edit(neve).fatigue = 600;
        let other = sim.choose(neve).0;
        let errand = other
            .errand
            .expect("Neve can choose another outing over a run");
        // With that outing already done today, Neve can choose the open slot.
        sim.edit(neve).errands.insert(errand, (1, now));
        let (plan, trace, weighed, _) = sim.choose(neve);
        assert_eq!(plan.why.as_ref().unwrap().provider, OFFER, "{trace}");
        sim.edit(neve).weighed = weighed;
        sim.run_plan(neve, plan);
        assert_eq!(sim.get(lou).partner, Some(neve));
        assert_eq!(sim.get(neve).partner, Some(lou));
        let end = sim.get(lou).end;
        assert_eq!(sim.get(neve).end, end);
        sim.advance(end);
        assert!(sim.get(lou).fatigue > 729 + (end - now) as i32);
        assert_eq!(sim.get(lou).act, Rest);
        assert!(
            sim.s
                .events
                .iter()
                .any(|e| e.actor == lou && e.system == OFFER && e.kind == "recovery")
        );
        assert!(sim.exercise_offer(lou).is_none());
    }
}
