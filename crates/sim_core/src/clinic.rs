//! Reach's morning drop-in clinic. A spell of being run down is separate
//! from the contagious illnesses and from emergency response.
use super::*;

const DAY: Minute = 1440;
const OPEN: Minute = 8 * 60;
const CLOSE: Minute = 12 * 60;
const CONSULT: Minute = 45;
const CHECK_IN: Minute = 10;
const LINENS: usize = 2;
pub const CLINIC_WAITING_PLACES: usize = 2;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(super) struct Clinic {
    cases: BTreeMap<Id, Visit>,
    desk_until: Minute,
    linen_day: Minute,
    linens_used: usize,
    latest: Option<String>,
}

impl Clinic {
    pub(super) fn is_empty(&self) -> bool {
        self.cases.is_empty() && self.desk_until == 0 && self.latest.is_none()
    }

    pub(super) fn validate(&self, people: usize, rides: usize) -> Result<(), String> {
        if self.linens_used > LINENS || self.cases.iter().any(|(&i, v)| {
            i >= people
                || v.escort.is_some_and(|j| j >= people || i == j)
                || matches!(v.stage, Stage::Waiting { slot, .. } if slot >= CLINIC_WAITING_PLACES)
                || matches!(v.stage, Stage::Roadside { slot, .. } if slot >= rides)
        }) {
            return Err("invalid clinic state".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Visit {
    until: Minute,
    retry: Minute,
    stage: Stage,
    escort: Option<Id>,
    last_event: Option<u64>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
enum Stage {
    Considering,
    Coming,
    Waiting {
        since: Minute,
        slot: usize,
    },
    Seen {
        until: Minute,
    },
    GoingHome,
    Resting,
    Roadside {
        until: Minute,
        slot: usize,
        met: bool,
    },
}

#[derive(Debug, Clone, Copy)]
pub enum ClinicRole {
    Desk,
    Waiting(usize),
    Seen,
    Coming,
    Escort,
    Roadside,
    Resting,
}

impl ClinicRole {
    pub fn caption(self) -> &'static str {
        match self {
            Self::Desk => "On clinic duty",
            Self::Waiting(_) => "Waiting to be seen",
            Self::Seen => "Being seen",
            Self::Coming => "Heading to the clinic",
            Self::Roadside => "Waiting for help beside the road",
            Self::Escort => "Walking someone to the clinic",
            Self::Resting => "Taking time to rest",
        }
    }
}

pub struct ClinicStatus {
    pub room: Id,
    pub nurse: Id,
    pub available: Result<(), &'static str>,
    pub linens: usize,
    pub waiting: Vec<Id>,
    pub seen: Option<Id>,
    pub staffed: bool,
    pub latest: Option<String>,
}

impl Sim {
    pub(super) fn run_down_after_work(&self, i: Id) -> bool {
        let a = self.get(i);
        let now = self.s.clock.now;
        self.s.data.people[i].machine.is_none()
            && a.act == Work
            && a.strain >= 330
            && a.fatigue >= 650
            && a.ill_until <= now
    }

    pub(super) fn clinic_nurse(data: &Content) -> Option<Id> {
        data.active_residents()
            .find(|p| {
                p.machine.is_none()
                    && p.name == "Uma Bell"
                    && data.rooms[p.job].key == "reach-clinic"
            })
            .map(|p| p.id)
    }

    fn clinic_closed(&self, nurse: Id, room: Id) -> Option<&'static str> {
        let now = self.s.clock.now;
        if !(OPEN..CLOSE).contains(&(now % DAY)) {
            Some("outside the morning shift")
        } else if self.get(nurse).ill_until > now {
            Some("Uma is away sick")
        } else if !self.clinic_staffed(nurse, room) {
            Some("Uma is away from the desk")
        } else {
            None
        }
    }

    fn clinic_staffed(&self, nurse: Id, room: Id) -> bool {
        let a = self.get(nurse);
        a.room == room && a.act == Wait && a.end == self.s.clinic.desk_until
    }

    fn clinic_linens(&self) -> usize {
        if self.s.clinic.linen_day == self.s.clock.now / DAY {
            LINENS - self.s.clinic.linens_used
        } else {
            LINENS
        }
    }

    fn clinic_seen(&self) -> Option<Id> {
        self.s
            .clinic
            .cases
            .iter()
            .find_map(|(&i, v)| matches!(v.stage, Stage::Seen { .. }).then_some(i))
    }

    fn clinic_waiting(&self) -> Vec<Id> {
        let mut line: Vec<_> = self
            .s
            .clinic
            .cases
            .iter()
            .filter_map(|(&i, v)| {
                if let Stage::Waiting { since, .. } = v.stage {
                    Some((since, i))
                } else {
                    None
                }
            })
            .collect();
        line.sort_unstable();
        line.into_iter().map(|(_, i)| i).collect()
    }

    pub fn clinic_status(&self) -> Option<ClinicStatus> {
        let nurse = self.clinic_nurse?;
        let room = self.s.data.people[nurse].job;
        let linens = self.clinic_linens();
        let available = self
            .clinic_closed(nurse, room)
            .or_else(|| {
                (self.s.clock.now % DAY + CONSULT > CLOSE).then_some("too late for another visit")
            })
            .or_else(|| (linens == 0).then_some("fresh linens have run out"))
            .map_or(Ok(()), Err);
        Some(ClinicStatus {
            room,
            nurse,
            staffed: self.clinic_staffed(nurse, room),
            available,
            linens,
            waiting: self.clinic_waiting(),
            seen: self.clinic_seen(),
            latest: self.s.clinic.latest.clone(),
        })
    }

    pub fn clinic_role(&self, i: Id) -> Option<ClinicRole> {
        let nurse = self.clinic_nurse?;
        if i == nurse && self.clinic_staffed(nurse, self.s.data.people[nurse].job) {
            return Some(ClinicRole::Desk);
        }
        if let Some(visit) = self.s.clinic.cases.get(&i) {
            return match visit.stage {
                Stage::Considering => None,
                Stage::Roadside { .. } => Some(ClinicRole::Roadside),
                Stage::Coming => Some(ClinicRole::Coming),
                Stage::Waiting { slot, .. } => Some(ClinicRole::Waiting(slot)),
                Stage::Seen { .. } => Some(ClinicRole::Seen),
                Stage::GoingHome | Stage::Resting => Some(ClinicRole::Resting),
            };
        }
        self.s
            .clinic
            .cases
            .values()
            .any(|v| v.escort == Some(i))
            .then_some(ClinicRole::Escort)
    }

    pub(crate) fn clinic_recovery_pending(&self, i: Id) -> bool {
        self.s
            .clinic
            .cases
            .get(&i)
            .is_some_and(|v| v.until > self.s.clock.now)
    }

    fn clinic_note(&mut self, patient: Id, kind: &str, peer: Option<Id>, detail: String) {
        let name = &self.s.data.people[patient].name;
        let line = format!("{name} {detail}");
        self.s.clinic.latest = Some(line.clone());
        let parent = self.s.clinic.cases[&patient].last_event;
        let event = self.log(
            patient,
            "clinic",
            kind,
            peer,
            line,
            Payload::Clinic,
            parent.into_iter().collect(),
        );
        self.s.clinic.cases.get_mut(&patient).unwrap().last_event = Some(event);
    }

    fn open_clinic_case(&mut self, i: Id, now: Minute) {
        self.s.clinic.cases.insert(
            i,
            Visit {
                until: (now / DAY + 2) * DAY + OPEN,
                retry: now,
                stage: Stage::Considering,
                escort: None,
                last_event: None,
            },
        );
    }

    pub(super) fn clinic_after_swim(&mut self, i: Id, rescue: u64) {
        let now = self.s.clock.now;
        self.open_clinic_case(i, now);
        self.s.clinic.cases.get_mut(&i).unwrap().last_event = Some(rescue);
        self.clinic_note(
            i,
            "shore transfer",
            None,
            "needs a visit to Reach Clinic after getting back ashore.".into(),
        );
        if !(OPEN..=CLOSE - CONSULT).contains(&(now % DAY)) {
            self.defer_clinic_case(i, "the clinic cannot take another patient now");
        }
    }

    /// A shuttle passenger taken clear of the runway accident is checked at
    /// the clinic like a swimmer brought ashore: the same queue, hours and
    /// linens decide whether and when they are seen.
    pub(super) fn clinic_after_air_incident(&mut self, i: Id, cleared: u64) {
        let now = self.s.clock.now;
        self.open_clinic_case(i, now);
        self.s.clinic.cases.get_mut(&i).unwrap().last_event = Some(cleared);
        self.clinic_note(
            i,
            "strip transfer",
            None,
            "needs a check at Reach Clinic after the runway accident.".into(),
        );
        if !(OPEN..=CLOSE - CONSULT).contains(&(now % DAY)) {
            self.defer_clinic_case(i, "the clinic cannot take another patient now");
        }
    }

    pub fn roadside_position(&self, i: Id) -> Option<[f64; 3]> {
        self.s.clinic.cases.iter().find_map(|(&patient, visit)| {
            let Stage::Roadside { slot, .. } = visit.stage else {
                return None;
            };
            let room = self.get(patient).room;
            let offset = if patient == i {
                0.9
            } else if visit.escort == Some(i) && self.get(i).room == room && self.get(i).act == Wait
            {
                -0.9
            } else {
                return None;
            };
            let (mut point, heading) = self.road_rides().get(slot)?.bay(&self.s.data, slot, room);
            point[0] -= heading.sin() * offset;
            point[1] += heading.cos() * offset;
            Some(point)
        })
    }

    pub(super) fn ride_awaiting_pickup(&self, slot: usize) -> bool {
        self.s.clinic.cases.values().any(
            |visit| matches!(visit.stage, Stage::Roadside { slot: stopped, .. } if stopped == slot),
        )
    }

    pub(super) fn notice_rider_accident(&mut self, i: Id, slot: usize) {
        let Some(nurse) = self.clinic_nurse else {
            return;
        };
        let now = self.s.clock.now;
        let room = self.get(i).room;
        let clinic = self.s.data.people[nurse].job;
        if i == nurse
            || self.s.data.people[i].machine.is_some()
            || self.s.clinic.cases.contains_key(&i)
            || self.s.data.district(room) != self.s.data.district(clinic)
            || !self
                .walk_estimate(i, room, clinic)
                .is_some_and(|minutes| minutes <= 60)
            || draw(self.s.seed, i, self.get(i).start + 79061) % 256 != 0
        {
            return;
        }
        self.open_clinic_case(i, now);
        let cause = self.get(i).cause;
        self.s.clinic.cases.get_mut(&i).unwrap().last_event = (cause != 0).then_some(cause);
        let site = &self.s.data.rooms[room].name;
        let kind = self.road_rides()[slot].kind;
        let detail = format!(
            "had a spill at {site}, stopped the {} at the bay and called for help.",
            kind.name()
        );
        self.clinic_note(i, "rider call", None, detail);
        self.s.clinic.cases.get_mut(&i).unwrap().stage = Stage::Roadside {
            until: now + 30,
            slot,
            met: false,
        };
        self.edit(i).plan = None;
        self.start(i, Wait, room, 5);
    }

    pub(super) fn continue_roadside_care(&mut self, i: Id) -> bool {
        let Some(visit) = self.s.clinic.cases.get(&i) else {
            // Hold the responder at the bay until the rider is ready to leave.
            if self.s.clinic.cases.values().any(|visit| {
                visit.escort == Some(i) && matches!(visit.stage, Stage::Roadside { .. })
            }) {
                self.start(i, Wait, self.get(i).room, 5);
                return true;
            }
            return false;
        };
        let Stage::Roadside { until, slot, met } = visit.stage else {
            return false;
        };
        let here = self.get(i).room;
        let now = self.s.clock.now;
        if let Some(helper) = visit.escort {
            if met {
                self.s.clinic.cases.get_mut(&i).unwrap().stage = Stage::Coming;
                if !(OPEN..=CLOSE - CONSULT).contains(&(now % DAY)) {
                    self.defer_clinic_case(i, "the clinic cannot take another patient now");
                    self.s.clinic.cases.get_mut(&i).unwrap().escort = Some(helper);
                }
                return false;
            }
            if self.get(helper).room == here
                && (self.get(helper).act != Travel || self.get(helper).end == now)
            {
                let name = &self.s.data.people[helper].name;
                self.clinic_note(
                    i,
                    "rider transfer",
                    Some(helper),
                    format!("met {name} beside the stopped ride and is leaving the bay with them."),
                );
                self.s.clinic.cases.get_mut(&i).unwrap().stage = Stage::Roadside {
                    until,
                    slot,
                    met: true,
                };
                self.start(i, Wait, here, 5);
                return true;
            }
        } else if now < until {
            let helper = (0..self.agents.len()).find(|&j| {
                let from = self.get(j).room;
                j != i
                    && from != here
                    && self.s.data.adjacent(from, here)
                    && self.s.data.ferry_between(from, here).is_none()
                    && self.available_roadside_helper(j)
                    && self
                        .walk_estimate(j, from, here)
                        .is_some_and(|m| m <= until - now)
            });
            if let Some(helper) = helper {
                self.s.clinic.cases.get_mut(&i).unwrap().escort = Some(helper);
                self.clinic_walk(helper, here, Wait);
                if self.get(helper).act == Travel {
                    let name = &self.s.data.people[helper].name;
                    self.clinic_note(
                        i,
                        "rider response",
                        Some(helper),
                        format!("is waiting at the bay while {name} walks over to help."),
                    );
                } else {
                    self.s.clinic.cases.get_mut(&i).unwrap().escort = None;
                }
            }
        }
        if now >= until {
            self.s.clinic.cases.get_mut(&i).unwrap().escort = None;
            self.clinic_note(
                i,
                "rider waiting ended",
                None,
                "left the bay on their own after waiting for help.".into(),
            );
            self.s.clinic.cases.get_mut(&i).unwrap().stage = Stage::Considering;
            if !(OPEN..=CLOSE - CONSULT).contains(&(now % DAY)) {
                self.defer_clinic_case(i, "the clinic cannot take another patient now");
            }
            return false;
        }
        self.start(i, Wait, here, 5);
        true
    }

    fn clinic_walk(&mut self, i: Id, to: Id, act: Act) {
        self.run_plan(
            i,
            Plan {
                act,
                to,
                score: 0,
                peer: None,
                packed: None,
                visit: None,
                errand: None,
                chore: None,
                why: None,
            },
        );
    }

    fn defer_clinic_case(&mut self, i: Id, reason: &str) {
        let now = self.s.clock.now;
        let visit = self.s.clinic.cases.get_mut(&i).unwrap();
        visit.stage = Stage::GoingHome;
        visit.retry = (now / DAY + 1) * DAY + OPEN;
        visit.escort = None;
        self.clinic_note(
            i,
            "delayed",
            None,
            format!("is heading home to rest and will try again tomorrow. The visit was delayed because {reason}."),
        );
    }

    fn clinic_turn_away(&mut self, i: Id, reason: &str) -> bool {
        self.defer_clinic_case(i, reason);
        self.clinic_rest(i)
    }

    fn clinic_rest(&mut self, i: Id) -> bool {
        let a = self.get(i);
        let home = self.s.data.people[i].home;
        if a.room != home && a.hunger < 430 && a.fatigue < 1050 {
            self.clinic_walk(i, home, Rest);
            return true;
        }
        if a.room == home {
            let visit = self.s.clinic.cases.get_mut(&i).unwrap();
            visit.stage = Stage::Resting;
            self.clinic_note(
                i,
                "resting",
                None,
                "is home to rest and has set the shift aside.".into(),
            );
        }
        false
    }

    pub(super) fn finish_clinic(&mut self, i: Id) {
        let now = self.s.clock.now;
        if !self
            .s
            .clinic
            .cases
            .get(&i)
            .is_some_and(|v| matches!(v.stage, Stage::Seen { until } if until == now))
        {
            return;
        }
        let nurse = self.clinic_nurse.expect("consultations have a nurse");
        let visit = self.s.clinic.cases.get_mut(&i).unwrap();
        visit.stage = Stage::GoingHome;
        let room = self.s.data.people[nurse].job;
        if !self.clinic_staffed(nurse, room) {
            self.defer_clinic_case(i, "Uma had to leave the desk before the visit finished");
            return;
        }
        let visit = self.s.clinic.cases.get_mut(&i).unwrap();
        visit.until = (now / DAY + 1) * DAY + 6 * 60;
        visit.retry = Minute::MAX;
        self.clinic_note(
            i,
            "seen",
            self.clinic_nurse,
            "finished a visit with Uma and is taking the rest of the day off.".into(),
        );
    }

    pub(super) fn continue_clinic(&mut self, i: Id) -> bool {
        let Some(nurse) = self.clinic_nurse else {
            return false;
        };
        let room = self.s.data.people[nurse].job;
        let now = self.s.clock.now;
        let hour = now % DAY;
        let here = self.get(i).room;
        if i == nurse {
            self.s.clinic.desk_until = 0;
            let a = self.get(i);
            let on_shift = (OPEN..CLOSE).contains(&hour)
                && a.ill_until <= now
                && a.hunger < 390
                && a.fatigue < 950;
            if on_shift || self.clinic_seen().is_some() {
                if here == room {
                    let minutes = CHECK_IN.min(CLOSE.saturating_sub(hour).max(1));
                    self.start(i, Wait, room, minutes);
                    self.s.clinic.desk_until = now + minutes;
                } else {
                    self.clinic_walk(i, room, Wait);
                }
                return true;
            }
            return false;
        }

        if let Some(patient) = self
            .s
            .clinic
            .cases
            .iter()
            .find_map(|(&patient, v)| (v.escort == Some(i)).then_some(patient))
        {
            let destination = if matches!(
                self.s.clinic.cases[&patient].stage,
                Stage::GoingHome | Stage::Resting
            ) {
                self.s.data.people[patient].home
            } else {
                room
            };
            if here != destination
                && matches!(
                    self.s.clinic.cases[&patient].stage,
                    Stage::Coming
                        | Stage::Waiting { .. }
                        | Stage::Seen { .. }
                        | Stage::GoingHome
                        | Stage::Resting
                )
            {
                self.clinic_walk(i, destination, Wait);
                if self.get(i).act == Travel {
                    return true;
                }
                self.s.clinic.cases.get_mut(&patient).unwrap().escort = None;
                return true; // The travel action already scheduled its own pause.
            }
            self.s.clinic.cases.get_mut(&patient).unwrap().escort = None;
            if here == room {
                let name = &self.s.data.people[i].name;
                self.clinic_note(
                    patient,
                    "escorted",
                    Some(i),
                    format!("had {name} walk with them to the clinic."),
                );
            }
            return false;
        }

        if !self.s.clinic.cases.contains_key(&i) {
            if !self.run_down_after_work(i)
                || draw(self.s.seed, i, now / DAY + 81731) % 12 != 0
                || self.s.data.district(self.s.data.people[i].home) != self.s.data.district(room)
            {
                return false;
            }
            self.open_clinic_case(i, now);
            self.clinic_note(
                i,
                "run down",
                None,
                "is easing off after a tiring shift.".into(),
            );
        }
        let visit = &self.s.clinic.cases[&i];
        if visit.until <= now {
            if visit.retry == Minute::MAX {
                self.clinic_note(
                    i,
                    "follow-up",
                    None,
                    "has had a night to rest and can take up their usual routine again.".into(),
                );
            }
            self.s.clinic.cases.remove(&i);
            return false;
        }
        let a = self.get(i);
        if matches!(visit.stage, Stage::GoingHome) {
            return self.clinic_rest(i);
        }
        if a.ill_until > now
            || now < visit.retry
            || hour < OPEN
            || hour + CONSULT > CLOSE
            || (a.hunger >= 350 && !matches!(visit.stage, Stage::Waiting { .. }))
            || a.fatigue >= 1030
        {
            if matches!(visit.stage, Stage::Coming | Stage::Waiting { .. }) {
                return self.clinic_turn_away(
                    i,
                    "there is no visit that fits before rest or closing time",
                );
            }
            return false;
        }

        if matches!(visit.stage, Stage::Considering | Stage::Resting) {
            self.s.clinic.cases.get_mut(&i).unwrap().stage = Stage::Coming;
            self.clinic_note(
                i,
                "seeking",
                None,
                "is heading to Reach Clinic for a checkup.".into(),
            );
            let friend = self.s.data.people[i].friend;
            if friend != nurse && friend != i && friend < self.agents.len() {
                let helper = self.get(friend);
                if helper.room == here
                    && (now..=now + CHECK_IN).contains(&helper.end)
                    && matches!(helper.act, Wake | Rest | Personal)
                    && helper.hunger < 320
                    && helper.ill_until <= now
                    && !self.s.clinic.cases.contains_key(&friend)
                    && self.clinic_role(friend).is_none()
                {
                    self.s.clinic.cases.get_mut(&i).unwrap().escort = Some(friend);
                    let name = &self.s.data.people[friend].name;
                    self.clinic_note(
                        i,
                        "escort",
                        Some(friend),
                        format!("has company for the walk from {name}."),
                    );
                }
            }
        }

        if here != room {
            let Some(path) = self.s.data.route_for(i, here, room) else {
                return self.clinic_turn_away(i, "there is no accessible route");
            };
            if self.ferry_blocks_route(here, &path) || self.apron_leg_closed(i, here, path[0]) {
                return self.clinic_turn_away(i, "the route is closed");
            }
            self.clinic_walk(i, room, Wait);
            if self.get(i).act != Travel {
                let detail = self
                    .s
                    .events
                    .back()
                    .map_or("the route is unavailable".into(), |e| e.detail.clone());
                // The travel action already scheduled a pause.
                self.defer_clinic_case(i, &detail);
            }
            return true;
        }

        if self.clinic_linens() == 0 {
            return self.clinic_turn_away(i, "the clinic has run out of fresh linens");
        }
        // A nurse still on the way can open this morning. Let arrivals wait a
        // little, but give them a reason to leave if the desk stays closed.
        if !matches!(self.s.clinic.cases[&i].stage, Stage::Waiting { .. }) {
            if self.get(nurse).ill_until > now {
                return self.clinic_turn_away(i, "Uma is away sick");
            }
            let slot = (0..CLINIC_WAITING_PLACES).find(|&seat| {
                !self
                    .s
                    .clinic
                    .cases
                    .values()
                    .any(|v| matches!(v.stage, Stage::Waiting { slot, .. } if slot == seat))
            });
            let Some(slot) = slot else {
                return self.clinic_turn_away(i, "both waiting places are taken");
            };
            self.s.clinic.cases.get_mut(&i).unwrap().stage = Stage::Waiting { since: now, slot };
            self.clinic_note(
                i,
                "arrived",
                None,
                "has arrived at Reach Clinic and taken a waiting place.".into(),
            );
            self.start(i, Wait, room, CHECK_IN);
            return true;
        }
        let Stage::Waiting { since, .. } = self.s.clinic.cases[&i].stage else {
            unreachable!()
        };
        if let Some(reason) = self.clinic_closed(nurse, room) {
            if now >= since + 60 {
                return self.clinic_turn_away(i, reason);
            }
        } else if self.clinic_seen().is_none() && self.clinic_waiting().first() == Some(&i) {
            if self.s.clinic.linen_day != now / DAY {
                self.s.clinic.linen_day = now / DAY;
                self.s.clinic.linens_used = 0;
            }
            self.s.clinic.linens_used += 1;
            self.s.clinic.cases.get_mut(&i).unwrap().stage = Stage::Seen {
                until: now + CONSULT,
            };
            self.clinic_note(
                i,
                "consulting",
                Some(nurse),
                "is being seen by Uma Bell.".into(),
            );
            self.start(i, Wait, room, CONSULT);
            return true;
        }
        self.start(i, Wait, room, CHECK_IN);
        true
    }

    /// A calm morning with two arrivals. The control takes the nurse off shift.
    pub fn clinic_scene(seed: u64, delayed: bool) -> Self {
        let (mut state, mut agents) = Self::initial_state(seed, VILLAGE);
        state.clock.now = OPEN - 1;
        for a in &mut agents {
            a.start += OPEN - 1;
            a.end += OPEN - 1;
        }
        let residents = ["Uma Bell", "Lio Park", "Bo Vale", "Ari Fox"].map(|name| {
            state
                .data
                .active_residents()
                .find(|p| p.name == name)
                .map(|p| p.id)
                .expect("clinic scene cast")
        });
        for (offset, i) in residents.into_iter().enumerate() {
            agents[i].end = OPEN + offset as Minute;
            agents[i].hunger = 35;
        }
        if delayed {
            agents[residents[0]].ill_until = DAY + 6 * 60;
        }
        let mut sim = Self::restore(state, agents).expect("clinic scene");
        for patient in [residents[1], residents[3]] {
            sim.open_clinic_case(patient, OPEN);
        }
        sim
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rare_rider_call_holds_the_bike_and_enters_clinic_recovery() {
        let mut sim = Sim::new(42, VILLAGE);
        let nurse = sim.clinic_nurse.unwrap();
        let clinic = sim.s.data.people[nurse].job;
        let (i, slot, room) = sim
            .s
            .data
            .active_residents()
            .filter(|p| p.id != nurse && p.machine.is_none())
            .find_map(|p| {
                sim.road_rides()
                    .iter()
                    .enumerate()
                    .find_map(|(slot, ride)| {
                        let room = ride.parked;
                        (sim.s.data.district(room) == sim.s.data.district(clinic)
                            && sim
                                .walk_estimate(p.id, room, clinic)
                                .is_some_and(|m| m <= 60))
                        .then_some((p.id, slot, room))
                    })
            })
            .expect("a ride parks within walking distance of the clinic");
        let old = sim.get(i).room;
        sim.present[old].remove(&i);
        sim.present[room].insert(i);
        sim.edit(i).room = room;
        let salt = sim.get(i).start + 79061;

        sim.s.seed = (0..).find(|&seed| draw(seed, i, salt) % 256 != 0).unwrap();
        sim.notice_rider_accident(i, slot);
        assert!(!sim.clinic_recovery_pending(i));
        assert!(!sim.ride_awaiting_pickup(slot));

        sim.s.seed = (0..).find(|&seed| draw(seed, i, salt) % 256 == 0).unwrap();
        sim.notice_rider_accident(i, slot);
        assert!(sim.clinic_recovery_pending(i));
        assert!(sim.ride_awaiting_pickup(slot));
        assert_eq!(sim.road_rides()[slot].parked, room);
        assert_eq!(sim.get(i).act, Wait);
        assert!(sim.roadside_position(i).is_some());
        assert!(
            sim.s
                .events
                .iter()
                .any(|e| e.actor == i && e.kind == "rider call")
        );
    }

    #[test]
    fn clinic_queue_and_closed_control_change_the_next_morning() {
        let mut open = Sim::clinic_scene(42, false);
        let mut closed = Sim::clinic_scene(42, true);
        let patient = open
            .state()
            .data
            .people
            .iter()
            .position(|p| p.name == "Lio Park")
            .unwrap();
        let mut saw_queue = false;
        let mut saw_escort = false;
        for minute in OPEN..CLOSE {
            open.advance(minute);
            let status = open.clinic_status().unwrap();
            saw_queue |= status.staffed && status.seen.is_some() && !status.waiting.is_empty();
            saw_escort |= open
                .state()
                .events
                .iter()
                .any(|e| e.actor == patient && e.system == "clinic" && e.kind == "escorted");
            if saw_queue && saw_escort {
                break;
            }
        }
        assert!(saw_queue, "one arrival should wait during another visit");
        assert!(saw_escort, "a friend should come along for the walk");
        assert_eq!(open.s.clinic.cases.len(), 2);

        open.advance(CLOSE);
        closed.advance(CLOSE);
        assert_eq!(open.clinic_linens(), 0);
        assert_eq!(closed.clinic_linens(), LINENS);
        assert!(closed.state().events.iter().any(|e| {
            e.actor == patient
                && e.system == "clinic"
                && e.kind == "delayed"
                && e.detail.contains("Uma is away sick")
        }));
        let (state, agents) = open.snapshot();
        let mut open = Sim::restore(state, agents).unwrap();
        for sim in [&mut open, &mut closed] {
            sim.advance(DAY + OPEN - 1);
        }
        assert!(!open.clinic_recovery_pending(patient));
        assert!(closed.clinic_recovery_pending(patient));

        let home = open.s.data.people[patient].home;
        let make_plan = |act, to| Plan {
            act,
            to,
            score: 0,
            peer: None,
            packed: None,
            visit: None,
            errand: None,
            chore: None,
            why: None,
        };
        let mut regular = [
            make_plan(Work, open.s.data.people[patient].job),
            make_plan(Rest, home),
        ];
        let mut delayed = regular.clone();
        open.heed_illness(patient, &mut regular);
        closed.heed_illness(patient, &mut delayed);
        assert_eq!(regular.map(|plan| plan.score), [0, 0]);
        assert_eq!(delayed.map(|plan| plan.score), [-200, 300]);

        let mut worked = (false, false);
        let mut rested_after_delay = false;
        for minute in DAY + OPEN..DAY + 11 * 60 {
            open.advance(minute);
            closed.advance(minute);
            worked.0 |= open.get(patient).act == Work;
            worked.1 |= closed.get(patient).act == Work;
            rested_after_delay |= closed.get(patient).act == Rest;
        }
        assert_eq!(
            worked,
            (true, false),
            "only the patient seen yesterday works this morning"
        );
        assert!(rested_after_delay);
    }
}
