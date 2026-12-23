//! A timed out-and-back run on the ridge path, or a short workout at its foot.

use super::*;

const START: &str = "reach-hill-path";
const TURN: &str = "reach-ridge-trail";
pub const OFFER: &str = "exercise";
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
        let p = &self.s.data.people[i];
        let appeal = match p.likes.as_str() {
            "hiking" | "cycling" => 100,
            "rowing" | "swimming" => 82,
            _ => return None,
        };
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
        let company = a.room == room && self.exercise_buddy(i, room, kind).is_some();
        Some((
            room,
            appeal - a.fatigue / 25 - walk as i32 / 2 + if company { 28 } else { 0 },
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
        // Keep the actual trail geometry and time a run at roughly 1.5 times
        // this resident's walking pace, up and back to the same trailhead.
        let walk = self.leg_minutes(room, turn) + self.leg_minutes(turn, room);
        Some((
            Exercise::Run,
            (2 * self.paced_minutes(i, walk)).div_ceil(3).max(10),
        ))
    }

    fn exercise_buddy(&self, i: Id, room: Id, kind: Exercise) -> Option<Id> {
        let now = self.s.clock.now;
        self.present[room].iter().copied().find(|&j| {
            let b = self.get(j);
            j != i
                && self
                    .get(i)
                    .bonds
                    .get(&j)
                    .is_none_or(|bond| bond.feud.is_none() && bond.rift.is_none())
                && b.bonds
                    .get(&i)
                    .is_none_or(|bond| bond.feud.is_none() && bond.rift.is_none())
                && b.partner.is_none()
                && b.end >= now + 6
                && active(b) == Some(kind)
                && (kind == Exercise::Workout || b.start == now)
        })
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
        let buddy = self.exercise_buddy(i, room, kind);
        let duration = buddy.map_or(duration, |j| self.get(j).end - now);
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
        self.start(i, Personal, room, duration);
        let a = self.edit(i);
        a.session = None;
        a.last_exercise_day = Some(now / 1440);
        a.partner = buddy;
        a.activity_reason = plan.why.map(|mut reason| {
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
            format!("{name} chose {activity}{company} over {displaced}.{adjustment}"),
            Payload::Exercise,
            vec![],
        );
    }

    pub(super) fn finish_exercise(&mut self, i: Id, kind: Exercise, minutes: i32) {
        let extra = kind.extra_fatigue(minutes);
        let a = self.edit(i);
        a.fatigue += extra;
        a.strain += 2 * minutes;
        a.emotion = (a.emotion + 12).min(1000);
        let name = &self.s.data.people[i].name;
        self.log(
            i,
            OFFER,
            "finished",
            None,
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
    }

    pub(super) fn exercise_recovery(&self, i: Id) -> bool {
        let a = self.get(i);
        a.end == self.s.clock.now && active(a).is_some() && a.fatigue >= 730 && a.hunger < 240
    }

    pub(super) fn begin_exercise_recovery(&mut self, i: Id) {
        let room = self.get(i).room;
        self.start(i, Rest, room, 25);
        self.log(i, OFFER, "recovery", None,
            format!("{} took 25 minutes to catch their breath after exercise before making another plan.", self.s.data.people[i].name),
            Payload::Exercise, vec![]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
