//! Lantern Bay's three service vehicles, and why each one runs differently.
//!
//! - The ridge shuttle carries commuters. It leaves the Pier walk stand on a
//!   timetable, full or empty, and climbs the ridge road to the Radio. A
//!   commuter who is not at the stand when it leaves walks.
//! - The works van carries a crew of two and the gear for one repair. It is
//!   sent when something breaks and stays at the site until the job is done.
//! - The care van carries one run-down resident and a companion door to door.
//!   It waits through the visit, so a second booking waits for it to return.
//!
//! A line down across the ridge road closes the Ridge to Radio stretch to
//! vehicles until the works crew puts up a new pole. Riders, crew and gear
//! each belong to exactly one place at a time: a run, the depot store or the
//! repaired line.
use super::*;

const DAY: Minute = 1440;
/// Departures from the Pier walk stand, minutes after midnight.
pub const SHUTTLE_TIMES: [Minute; 4] = [7 * 60 + 20, 9 * 60 + 20, 12 * 60 + 50, 16 * 60 + 50];
/// How long before a departure the driver comes to the stand.
const MUSTER: Minute = 40;
/// How long before a muster the driver stays by the stand rather than going
/// about their own day.
const ON_CALL: Minute = 120;
/// How long before a departure a commuter will wait for it rather than walk.
const BOARD_WINDOW: Minute = 20;
/// How long a run waits for a missing driver or crew before it is called off.
const LATE_LIMIT: Minute = 20;
const REPAIR_MINUTES: Minute = 50;
const VISIT_MINUTES: Minute = 40;
/// How long the care van waits at the curb for its patient.
const CURB_WAIT: Minute = 25;
const NOTES_KEPT: usize = 12;
const SERVICE_OPEN: Minute = 8 * 60;
const SERVICE_CLOSE: Minute = 16 * 60;
/// Care bookings one van will hold before a resident gives up for the day.
const CARE_QUEUE: usize = 2;
/// Fatigue above which a run-down resident will not walk to a visit alone.
const TOO_TIRED_TO_WALK: i32 = 700;

const PIER: &str = "bay-pier-walk";
const RIDGE: &str = "bay-ridge";
const RADIO: &str = "bay-radio";
const YARD: &str = "bay-ferry";
const INFIRMARY: &str = "bay-infirmary";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ServiceRole {
    Shuttle,
    Works,
    Care,
}

impl ServiceRole {
    pub const ALL: [ServiceRole; 3] = [Self::Shuttle, Self::Works, Self::Care];

    pub fn name(self) -> &'static str {
        match self {
            Self::Shuttle => "ridge shuttle",
            Self::Works => "works van",
            Self::Care => "care van",
        }
    }

    /// Road speed in metres per minute. The works van is heavy with gear and
    /// the care van drives gently.
    pub fn speed(self) -> f64 {
        match self {
            Self::Shuttle => 150.,
            Self::Works => 105.,
            Self::Care => 85.,
        }
    }

    /// Passenger seats besides the driver and crew.
    pub fn seats(self) -> usize {
        match self {
            Self::Shuttle => 6,
            Self::Works => 0,
            Self::Care => 2,
        }
    }

    /// One plain line on how this vehicle is dispatched.
    pub fn dispatch(self) -> &'static str {
        match self {
            Self::Shuttle => "leaves on the timetable, full or empty",
            Self::Works => "sent with crew and gear when something breaks",
            Self::Care => "booked door to door; waits through the visit",
        }
    }

    fn driver_name(self) -> &'static str {
        match self {
            Self::Shuttle => "Mal Ware",
            Self::Works => "Sue Ware",
            Self::Care => "Lee Kwon",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Gear {
    SparePole,
    Toolbox,
}

impl Gear {
    pub fn name(self) -> &'static str {
        match self {
            Self::SparePole => "spare line pole",
            Self::Toolbox => "toolbox",
        }
    }
}

/// The rooms and people the service line uses, resolved once per session.
#[derive(Clone, Copy, Debug)]
pub(super) struct Line {
    pier: Id,
    ridge: Id,
    radio: Id,
    yard: Id,
    infirmary: Id,
    reach_harbor: Option<Id>,
    drivers: [Id; 3],
    fitter: Id,
}

impl Line {
    pub(super) fn new(data: &Content) -> Option<Self> {
        let room = |key: &str| data.rooms.iter().position(|r| r.key == key);
        let person = |name: &str| {
            data.active_residents()
                .find(|p| p.machine.is_none() && p.name == name)
                .map(|p| p.id)
        };
        let line = Self {
            pier: room(PIER)?,
            ridge: room(RIDGE)?,
            radio: room(RADIO)?,
            yard: room(YARD)?,
            infirmary: room(INFIRMARY)?,
            reach_harbor: room("reach-harbor"),
            drivers: [
                person(ServiceRole::Shuttle.driver_name())?,
                person(ServiceRole::Works.driver_name())?,
                person(ServiceRole::Care.driver_name())?,
            ],
            fitter: person("Pete Kwon")?,
        };
        let legs = [
            (line.pier, line.ridge),
            (line.ridge, line.radio),
            (line.yard, line.pier),
            (line.pier, line.infirmary),
        ];
        legs.iter()
            .all(|&(a, b)| data.adjacent(a, b))
            .then_some(line)
    }

    fn driver(&self, role: ServiceRole) -> Id {
        self.drivers[role as usize]
    }

    fn base(&self, role: ServiceRole) -> Id {
        match role {
            ServiceRole::Shuttle => self.pier,
            _ => self.yard,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Rider {
    who: Id,
    /// The stop where they get off.
    alight: Id,
    /// Riding now, rather than on the way to the stand or the curb.
    aboard: bool,
    /// What they were doing when they chose the ride, resumed on alighting.
    plan: Option<Plan>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Hold {
    Curb,
    Repair,
    Visit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Stage {
    Mustering,
    Moving { to: Id },
    Holding { until: Minute, why: Hold },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct CareBooking {
    patient: Id,
    escort: Option<Id>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Run {
    role: ServiceRole,
    stage: Stage,
    depart: Minute,
    at: Id,
    from: Id,
    /// Stops still to drive to, next first.
    stops: Vec<Id>,
    /// Rooms reached since leaving the base, for the way back.
    came: Vec<Id>,
    driver: Id,
    crew: Vec<Id>,
    riders: Vec<Rider>,
    gear: Vec<Gear>,
    /// Where the run is for: the Radio, the downed line, the Infirmary.
    goal: Id,
    booking: Option<CareBooking>,
    stepped: Option<Minute>,
    last_event: Option<u64>,
}

impl Run {
    fn members(&self) -> impl Iterator<Item = Id> + '_ {
        std::iter::once(self.driver)
            .chain(self.crew.iter().copied())
            .chain(self.riders.iter().map(|r| r.who))
    }
    fn aboard(&self) -> impl Iterator<Item = Id> + '_ {
        std::iter::once(self.driver)
            .chain(self.crew.iter().copied())
            .chain(self.riders.iter().filter(|r| r.aboard).map(|r| r.who))
    }
}

/// A stretch of road closed to vehicles. People on foot still pass.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Closure {
    pub from: Id,
    pub to: Id,
    pub since: Minute,
    pub reason: String,
}

/// A trip that did not happen as planned, and what it cost someone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransportNote {
    pub time: Minute,
    pub who: Id,
    pub role: ServiceRole,
    /// Where the missed or cut-short trip was going.
    pub destination: Id,
    pub kind: String,
    pub detail: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct PoleOrder {
    ready: Minute,
    collected: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct CareNeed {
    retry: Minute,
    until: Minute,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct Transport {
    runs: Vec<Run>,
    care_queue: Vec<CareBooking>,
    closure: Option<Closure>,
    depot_gear: Vec<Gear>,
    installed: Vec<Gear>,
    /// Shuttle departures (absolute minutes) already run or called off.
    shuttle_done: Vec<Minute>,
    last_departure: Option<Minute>,
    notes: VecDeque<TransportNote>,
    #[serde(default)]
    repair_after: Minute,
    #[serde(default)]
    damage_event: Option<u64>,
    #[serde(default)]
    pole_order: Option<PoleOrder>,
    #[serde(default)]
    care_needs: BTreeMap<Id, CareNeed>,
}

impl Transport {
    pub(super) fn is_empty(&self) -> bool {
        self.runs.is_empty()
            && self.care_queue.is_empty()
            && self.closure.is_none()
            && self.depot_gear.is_empty()
            && self.installed.is_empty()
            && self.shuttle_done.is_empty()
            && self.notes.is_empty()
            && self.pole_order.is_none()
            && self.care_needs.is_empty()
    }

    pub(super) fn stocked() -> Self {
        Self {
            depot_gear: vec![Gear::SparePole, Gear::Toolbox],
            ..Default::default()
        }
    }

    /// Nobody is on two runs or twice on one, no run is over its seats, and
    /// each piece of gear is in one place.
    pub(super) fn validate(&self, people: usize) -> Result<(), String> {
        let invalid = || Err("invalid service vehicle state".to_string());
        let mut seen = BTreeSet::new();
        for (n, run) in self.runs.iter().enumerate() {
            if self.runs[..n].iter().any(|r| r.role == run.role)
                || run.riders.len() > run.role.seats()
            {
                return invalid();
            }
            for who in run.members() {
                if who >= people || !seen.insert(who) {
                    return invalid();
                }
            }
        }
        for b in &self.care_queue {
            if b.patient >= people || !seen.insert(b.patient) {
                return invalid();
            }
        }
        if self.care_needs.keys().any(|&i| i >= people) {
            return invalid();
        }
        for gear in [Gear::SparePole, Gear::Toolbox] {
            let count = self
                .depot_gear
                .iter()
                .chain(&self.installed)
                .chain(self.runs.iter().flat_map(|r| &r.gear))
                .filter(|&&g| g == gear)
                .count();
            if count > 1 {
                return invalid();
            }
        }
        Ok(())
    }
}

/// One service vehicle as the observer sees it.
#[derive(Clone, Debug)]
pub struct ServiceVehicle {
    pub role: ServiceRole,
    /// The room it stands in, or the one it is leaving.
    pub at: Id,
    /// The room it came from, for where it parks.
    pub from: Id,
    pub moving_to: Option<Id>,
    pub driver: Option<Id>,
    pub crew: Vec<Id>,
    /// Riders: who, where they get off, and whether they are aboard yet.
    pub riders: Vec<(Id, Id, bool)>,
    pub gear: Vec<Gear>,
    /// Where this run is for.
    pub goal: Option<Id>,
    pub depart: Option<Minute>,
    pub status: String,
}

impl ServiceVehicle {
    pub fn on_board(&self) -> impl Iterator<Item = Id> + '_ {
        self.driver
            .into_iter()
            .chain(self.crew.iter().copied())
            .chain(self.riders.iter().filter(|r| r.2).map(|r| r.0))
    }
}

fn clock(t: Minute) -> String {
    format!("{:02}:{:02}", t % DAY / 60, t % 60)
}

impl Sim {
    fn line(&self) -> Option<Line> {
        self.service_line
    }

    pub(super) fn riding_service(&self, i: Id) -> bool {
        self.s
            .transport
            .runs
            .iter()
            .any(|r| matches!(r.stage, Stage::Moving { .. }) && r.aboard().any(|j| j == i))
    }

    /// Whether this resident is crewing or riding a service vehicle's run.
    pub(crate) fn on_service_run(&self, i: Id) -> bool {
        self.run_of(i).is_some()
    }

    fn run_of(&self, i: Id) -> Option<usize> {
        self.s
            .transport
            .runs
            .iter()
            .position(|r| r.members().any(|j| j == i))
    }

    fn run_index(&self, role: ServiceRole) -> Option<usize> {
        self.s.transport.runs.iter().position(|r| r.role == role)
    }

    /// Whether vehicles may drive this stretch now.
    fn service_road_open(&self, from: Id, to: Id) -> bool {
        !self
            .s
            .transport
            .closure
            .as_ref()
            .is_some_and(|c| (c.from, c.to) == (from, to) || (c.from, c.to) == (to, from))
    }

    fn transport_log(&mut self, i: Id, k: Option<usize>, kind: &str, detail: String) -> u64 {
        let mut parents: Vec<_> = k
            .and_then(|k| self.s.transport.runs[k].last_event)
            .into_iter()
            .collect();
        if matches!(
            kind,
            "works_stood_down" | "pole_collected" | "pole_delivered" | "turned_back"
        ) && let Some(event) = self.s.transport.damage_event
            && !parents.contains(&event)
        {
            parents.push(event);
        }
        let event = self.log(
            i,
            "transport",
            kind,
            None,
            detail,
            Payload::Transport,
            parents,
        );
        if let Some(k) = k {
            self.s.transport.runs[k].last_event = Some(event);
        }
        event
    }

    fn transport_note(
        &mut self,
        who: Id,
        role: ServiceRole,
        to: Id,
        kind: &str,
        detail: String,
    ) -> u64 {
        let note = TransportNote {
            time: self.s.clock.now,
            who,
            role,
            destination: to,
            kind: kind.into(),
            detail: detail.clone(),
        };
        let notes = &mut self.s.transport.notes;
        notes.push_back(note);
        while notes.len() > NOTES_KEPT {
            notes.pop_front();
        }
        let k = self.run_index(role);
        self.transport_log(who, k, kind, detail)
    }

    fn plan_to(act: Act, to: Id) -> Plan {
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
        }
    }

    /// Set someone to `act` in the room they stand in, cutting short whatever
    /// they were doing.
    fn reassign(&mut self, j: Id, act: Act, minutes: Minute) {
        if self.walking(j) {
            return;
        }
        let a = self.get(j);
        let (end, room) = (a.end, a.room);
        if end > self.s.clock.now {
            self.s.clock.queue.remove(&(end, j));
        }
        self.start(j, act, room, minutes.max(1));
    }

    /// Send someone on foot to `to` to wait there, or wait if already there.
    fn come_to(&mut self, j: Id, to: Id, minutes: Minute) {
        if self.walking(j) {
            return;
        }
        if self.get(j).room == to {
            self.reassign(j, Wait, minutes);
        } else {
            self.run_plan(j, Self::plan_to(Wait, to));
        }
    }

    /// Resume a rider's own plan once they are off the vehicle.
    fn resume(&mut self, j: Id, plan: Option<Plan>) {
        if self.walking(j) {
            return;
        }
        match plan {
            Some(plan) => self.run_plan(j, plan),
            None => self.reassign(j, Wait, 1),
        }
    }

    /// Mid-walk or mid-ride: the leg is finished before anything else starts.
    fn walking(&self, j: Id) -> bool {
        let a = self.get(j);
        a.act == Travel && a.end > self.s.clock.now
    }

    fn free_driver(&self, j: Id) -> bool {
        let a = self.get(j);
        let line = self.service_line.expect("service line");
        let now = self.s.clock.now;
        a.ill_until <= now
            && a.hunger < 350
            && self.s.data.district(a.room) == self.s.data.district(line.pier)
            && self.run_of(j).is_none()
    }

    fn new_run(&self, role: ServiceRole, depart: Minute, goal: Id, stops: Vec<Id>) -> Run {
        let line = self.service_line.expect("service line");
        let base = line.base(role);
        Run {
            role,
            stage: Stage::Mustering,
            depart,
            at: base,
            from: base,
            stops,
            came: vec![],
            driver: line.driver(role),
            crew: vec![],
            riders: vec![],
            gear: vec![],
            goal,
            booking: None,
            stepped: None,
            last_event: None,
        }
    }

    /// The shuttle driver's next departure after `now`, if any is left today.
    fn next_departure(&self) -> Option<Minute> {
        let now = self.s.clock.now;
        let day = now / DAY * DAY;
        SHUTTLE_TIMES
            .iter()
            .map(|t| day + t)
            .find(|t| *t > now && !self.s.transport.shuttle_done.contains(t))
    }

    /// The shuttle driver's turn: call the next run when it is due, and keep
    /// near the stand between runs.
    fn shuttle_driver_turn(&mut self, i: Id) -> bool {
        let Some(line) = self.line() else {
            return false;
        };
        if i != line.driver(ServiceRole::Shuttle) || !self.free_driver(i) {
            return false;
        }
        let now = self.s.clock.now;
        let Some(t) = self.next_departure() else {
            return false;
        };
        if t - now > MUSTER {
            // Between runs the driver waits by the stand if the next one is
            // close, and otherwise lives their own day.
            if t - now <= MUSTER + ON_CALL && self.get(i).fatigue < 900 {
                self.come_to(i, line.pier, (t - now - MUSTER).clamp(1, 30));
                return true;
            }
            return false;
        }
        if !self.service_road_open(line.pier, line.ridge) {
            return false;
        }
        let run = self.new_run(
            ServiceRole::Shuttle,
            t,
            line.radio,
            vec![line.ridge, line.radio],
        );
        self.s.transport.shuttle_done.push(t);
        let done = &mut self.s.transport.shuttle_done;
        if done.len() > 8 {
            done.remove(0);
        }
        self.s.transport.runs.push(run);
        let k = self.s.transport.runs.len() - 1;
        self.transport_log(
            i,
            Some(k),
            "shuttle_called",
            format!(
                "{} is taking the {} ridge shuttle from the Pier walk stand.",
                self.s.data.people[i].name,
                clock(t)
            ),
        );
        true
    }

    /// A commuter about to walk up the ridge road can wait for the shuttle
    /// instead, if it leaves soon and has a seat. Returns whether they now
    /// wait for it.
    pub(super) fn offer_ride(&mut self, i: Id, plan: &Plan, here: Id, next: Id) -> bool {
        if plan.act != Work
            || self.s.transport.runs.is_empty() && self.s.transport.last_departure.is_none()
        {
            return false;
        }
        let Some(line) = self.line() else {
            return false;
        };
        if (here, next) != (line.pier, line.ridge)
            || line.drivers.contains(&i)
            || i == line.fitter
            || self.run_of(i).is_some()
        {
            return false;
        }
        let now = self.s.clock.now;
        let Some(k) = self.run_index(ServiceRole::Shuttle) else {
            if let Some(left) = self.s.transport.last_departure
                && now - left <= 10
                && !self.noted_today(i, "missed_shuttle")
            {
                self.transport_note(
                    i,
                    ServiceRole::Shuttle,
                    plan.to,
                    "missed_shuttle",
                    format!(
                        "{} just missed the {} ridge shuttle and walks up the ridge road to the {}.",
                        self.s.data.people[i].name,
                        clock(left),
                        self.s.data.rooms[plan.to].name
                    ),
                );
            }
            return false;
        };
        let run = &self.s.transport.runs[k];
        if run.stage != Stage::Mustering || run.at != here || run.depart < now {
            return false;
        }
        if run.depart - now > BOARD_WINDOW {
            return false;
        }
        let depart = run.depart;
        if run.riders.len() >= ServiceRole::Shuttle.seats() {
            if !self.noted_today(i, "shuttle_full") {
                self.transport_note(
                    i,
                    ServiceRole::Shuttle,
                    plan.to,
                    "shuttle_full",
                    format!(
                        "{} finds the {} ridge shuttle full and walks up to the {} instead.",
                        self.s.data.people[i].name,
                        clock(depart),
                        self.s.data.rooms[plan.to].name
                    ),
                );
            }
            return false;
        }
        let path = self.s.data.route_for(i, here, plan.to).unwrap_or_default();
        let alight = if path.contains(&line.radio) {
            line.radio
        } else {
            line.ridge
        };
        self.board_shuttle(i, plan.clone(), alight);
        true
    }

    fn noted_today(&self, i: Id, kind: &str) -> bool {
        let day = self.s.clock.now / DAY;
        self.s
            .transport
            .notes
            .iter()
            .any(|n| n.who == i && n.kind == kind && n.time / DAY == day)
    }

    /// Take a seat on the mustering shuttle and wait at the stand for it.
    fn board_shuttle(&mut self, i: Id, plan: Plan, alight: Id) {
        let k = self.run_index(ServiceRole::Shuttle).expect("shuttle run");
        let now = self.s.clock.now;
        let run = &mut self.s.transport.runs[k];
        let depart = run.depart;
        let at = run.at;
        run.riders.push(Rider {
            who: i,
            alight,
            aboard: false,
            plan: Some(plan),
        });
        let name = &self.s.data.people[i].name;
        let stop = &self.s.data.rooms[alight].name;
        self.transport_log(
            i,
            Some(k),
            "shuttle_waiting",
            format!(
                "{name} waits at the Pier walk stand for the {} ridge shuttle to the {stop}.",
                clock(depart)
            ),
        );
        if self.get(i).room == at {
            self.reassign(i, Wait, depart.saturating_sub(now));
        }
    }

    pub(super) fn storm_hits_ridge(&mut self, spell: storms::Spell, flooded: u64) {
        let Some(line) = self.line() else { return };
        // A second gale over a line already down keeps the works crew in until
        // it has blown through too: nobody puts up a pole in a force-three
        // wind. Without this the van went out mid-gale, and the line was up
        // again before the gangway that gale broke could be argued over.
        if self.s.transport.closure.is_some() {
            let t = &mut self.s.transport;
            t.repair_after = t.repair_after.max(spell.ends);
            return;
        }
        let d = &self.s.data;
        if !d.approach(line.ridge, line.radio).iter().any(|&street| {
            d.streets()[street].road && storms::storm_hits_street(self.s.seed, spell, street)
        }) {
            return;
        }
        self.s
            .transport
            .installed
            .retain(|&gear| gear != Gear::SparePole);
        self.s.transport.closure = Some(Closure {
            from: line.ridge,
            to: line.radio,
            since: self.s.clock.now,
            reason: "the storm brought a power line down across the road".into(),
        });
        self.s.transport.repair_after = spell.ends;
        let driver = line.driver(ServiceRole::Works);
        let event = self.log(
            driver,
            "transport",
            "line_down",
            None,
            "The storm brings a line down between the Ridge and the Radio. Vehicles have to turn back at the Ridge until the works crew can put up a new pole.".into(),
            Payload::Transport,
            vec![flooded],
        );
        self.s.transport.damage_event = Some(event);
    }

    fn works_turn(&mut self, i: Id, line: Line) -> bool {
        let now = self.s.clock.now;
        if let Some(order) = &self.s.transport.pole_order
            && i == line.fitter
            && now >= order.ready
            && let Some(reach) = line.reach_harbor
            && !self.bay_gangway_closed()
            && self.get(i).ill_until <= now
            && self.get(i).hunger < 350
            && self.get(i).fatigue < 950
        {
            let here = self.get(i).room;
            let to = if order.collected { line.yard } else { reach };
            if here != to {
                // The normal travel action waits for wind, the gangway and ferry capacity.
                self.run_plan(i, Self::plan_to(Wait, to));
                return true;
            }
            let name = &self.s.data.people[i].name;
            if order.collected {
                self.s
                    .transport
                    .installed
                    .retain(|&gear| gear != Gear::SparePole);
                self.s.transport.depot_gear.push(Gear::SparePole);
                self.s.transport.pole_order = None;
                self.s.transport.damage_event = Some(self.transport_note(
                    i, ServiceRole::Works, line.yard, "pole_delivered",
                    format!("{name} brings the spare pole back from Reach on the ferry and leaves it in the works yard."),
                ));
            } else {
                self.s.transport.damage_event = Some(self.transport_note(
                    i,
                    ServiceRole::Works,
                    reach,
                    "pole_collected",
                    format!("{name} picks up the ordered line pole at Reach Harbor."),
                ));
                self.s.transport.pole_order.as_mut().unwrap().collected = true;
            }
        }
        if i != line.driver(ServiceRole::Works)
            || self.s.transport.closure.is_none()
            || self.s.transport.pole_order.is_some()
            || now < self.s.transport.repair_after
            || !(SERVICE_OPEN..SERVICE_CLOSE).contains(&(now % DAY))
            || !self.free_driver(i)
            || !self.free_driver(line.fitter)
        {
            return false;
        }
        // A repair meeting that kept the toolbox for the ferry gangway, or is
        // still talking, keeps the van in the yard.
        if self.meeting_holds_works(i) {
            return false;
        }
        if !self.dispatch_works(now + 15) {
            return false;
        }
        self.step_run(ServiceRole::Works);
        self.get(i).end > now
    }

    /// The works crew: the van's driver and the fitter who rides with them.
    pub(super) fn works_crew(&self) -> Option<[Id; 2]> {
        let line = self.line()?;
        Some([line.driver(ServiceRole::Works), line.fitter])
    }

    /// The Radio, the stop a downed ridge line cuts off from vehicles.
    pub(super) fn ridge_radio(&self) -> Option<Id> {
        self.line().map(|line| line.radio)
    }

    /// Whether the works van could go to the downed line as soon as its crew
    /// is free: the line is down, the pole and the toolbox are in the depot,
    /// and no van is out and no pole on order.
    pub(super) fn line_repair_ready(&self) -> bool {
        let t = &self.s.transport;
        t.closure.is_some()
            && t.pole_order.is_none()
            && self.run_index(ServiceRole::Works).is_none()
            && t.depot_gear.contains(&Gear::SparePole)
            && t.depot_gear.contains(&Gear::Toolbox)
            && self.s.clock.now >= t.repair_after
    }

    /// Whether the yard's one toolbox is back in the depot.
    pub(super) fn yard_toolbox_home(&self) -> bool {
        self.s.transport.depot_gear.contains(&Gear::Toolbox)
    }

    /// The event that brought the ridge line down, while it is still down.
    pub(super) fn line_damage_event(&self) -> Option<u64> {
        self.s
            .transport
            .closure
            .as_ref()
            .and(self.s.transport.damage_event)
    }

    /// Scenario fixture: the gale also brought the ridge line down, as
    /// `storm_hits_ridge` does when the storm crosses that stretch.
    pub fn bring_ridge_line_down(&mut self) {
        let Some(line) = self.line() else { return };
        if self.s.transport.closure.is_some() {
            return;
        }
        self.s.transport.closure = Some(Closure {
            from: line.ridge,
            to: line.radio,
            since: self.s.clock.now,
            reason: "the storm brought a power line down across the road".into(),
        });
        self.s.transport.repair_after = self.s.clock.now;
        let driver = line.driver(ServiceRole::Works);
        let event = self.log(
            driver,
            "transport",
            "line_down",
            None,
            "The storm brings a line down between the Ridge and the Radio. Vehicles have to turn back at the Ridge until the works crew can put up a new pole.".into(),
            Payload::Transport,
            vec![],
        );
        self.s.transport.damage_event = Some(event);
    }

    /// Send the works van with its crew and gear to the downed line. Without
    /// the spare pole it stays in, and the crew say what happens instead.
    pub(super) fn dispatch_works(&mut self, depart: Minute) -> bool {
        let Some(line) = self.line() else {
            return false;
        };
        let Some(closure) = self.s.transport.closure.clone() else {
            return false;
        };
        if self.run_index(ServiceRole::Works).is_some() || self.s.transport.pole_order.is_some() {
            return false;
        }
        let driver = line.driver(ServiceRole::Works);
        if !self.s.transport.depot_gear.contains(&Gear::SparePole) {
            let event = self.transport_note(
                driver,
                ServiceRole::Works,
                closure.from,
                "works_stood_down",
                format!(
                    "The works van stays in the yard: there is no spare line pole at the depot. {} orders one from Reach. The ridge road stays closed while the crew waits for it.",
                    self.s.data.people[driver].name
                ),
            );
            self.s.transport.damage_event = Some(event);
            self.s.transport.pole_order = Some(PoleOrder {
                ready: (self.s.clock.now / DAY + 1) * DAY + SERVICE_OPEN,
                collected: false,
            });
            return false;
        }
        let mut run = self.new_run(
            ServiceRole::Works,
            depart,
            closure.from,
            vec![line.pier, closure.from],
        );
        run.crew = vec![line.fitter];
        run.last_event = self.s.transport.damage_event;
        let store = &mut self.s.transport.depot_gear;
        for gear in [Gear::SparePole, Gear::Toolbox] {
            if let Some(n) = store.iter().position(|&g| g == gear) {
                run.gear.push(store.remove(n));
            }
        }
        self.s.transport.runs.push(run);
        let k = self.s.transport.runs.len() - 1;
        let d = &self.s.data;
        self.transport_log(
            driver,
            Some(k),
            "works_dispatched",
            format!(
                "{} and {} load the spare line pole and the toolbox into the works van for the line down at the {}.",
                d.people[driver].name, d.people[line.fitter].name, d.rooms[closure.from].name
            ),
        );
        true
    }

    fn consider_care(&mut self, i: Id, line: Line) -> bool {
        let now = self.s.clock.now;
        if self
            .s
            .transport
            .care_needs
            .get(&i)
            .is_some_and(|need| need.until <= now)
        {
            self.s.transport.care_needs.remove(&i);
        }
        let person = &self.s.data.people[i];
        if line.drivers.contains(&i)
            || i == line.fitter
            || self.s.data.district(person.home) != self.s.data.district(line.pier)
        {
            return false;
        }
        let morning = now / DAY * DAY + SERVICE_OPEN;
        if !self.s.transport.care_needs.contains_key(&i) && self.run_down_after_work(i) {
            self.s.transport.care_needs.insert(
                i,
                CareNeed {
                    retry: now,
                    until: morning + 2 * DAY,
                },
            );
        }
        let Some(need) = self.s.transport.care_needs.get(&i) else {
            return false;
        };
        let a = self.get(i);
        if now < need.retry
            || !(morning..=morning + 195).contains(&now)
            || a.hunger >= 350
            || a.ill_until > now
            || a.fatigue >= 1030
        {
            return false;
        }
        let booked = self.request_care(i);
        self.s.transport.care_needs.get_mut(&i).unwrap().retry =
            if booked { Minute::MAX } else { morning + DAY };
        self.wait_for_care(i);
        true
    }

    fn wait_for_care(&mut self, i: Id) {
        let home = self.s.data.people[i].home;
        if self.get(i).room == home {
            self.reassign(i, Rest, 15);
        } else {
            self.run_plan(i, Self::plan_to(Rest, home));
        }
    }

    /// A run-down resident asks for the care van to the Infirmary. A busy van
    /// means waiting; a long queue means resting at home and trying tomorrow.
    pub(super) fn request_care(&mut self, patient: Id) -> bool {
        let Some(line) = self.line() else {
            return false;
        };
        if self.run_of(patient).is_some()
            || self
                .s
                .transport
                .care_queue
                .iter()
                .any(|b| b.patient == patient)
        {
            return false;
        }
        let now = self.s.clock.now;
        let booking = CareBooking {
            patient,
            escort: None,
        };
        let name = self.s.data.people[patient].name.clone();
        let Some(k) = self.run_index(ServiceRole::Care) else {
            self.start_care_run(booking, now + 5);
            return true;
        };
        let busy = self.s.transport.runs[k].booking.map(|b| b.patient);
        let with = busy.map_or(String::from("another trip"), |p| {
            self.s.data.people[p].name.clone()
        });
        if self.s.transport.care_queue.len() >= CARE_QUEUE {
            self.transport_note(
                patient,
                ServiceRole::Care,
                line.infirmary,
                "care_given_up",
                format!(
                    "{name} cannot get the care van today, it is out with {with} and others are waiting, so they rest at home and will book again tomorrow."
                ),
            );
            return false;
        }
        let tired = self.get(patient).fatigue >= TOO_TIRED_TO_WALK;
        let detail = if tired {
            format!(
                "{name} would rather wait for the care van than walk to the Infirmary worn out. The van is out with {with}, so the visit waits until it is back."
            )
        } else {
            format!(
                "{name} waits at home for the care van, which is out with {with}; the visit starts later than booked."
            )
        };
        self.s.transport.care_queue.push(booking);
        self.transport_note(
            patient,
            ServiceRole::Care,
            line.infirmary,
            "care_waiting",
            detail,
        );
        true
    }

    fn start_care_run(&mut self, booking: CareBooking, depart: Minute) {
        let line = self.line().expect("service line");
        let mut run = self.new_run(ServiceRole::Care, depart, line.infirmary, vec![line.pier]);
        run.booking = Some(booking);
        self.s.transport.runs.push(run);
        let k = self.s.transport.runs.len() - 1;
        let d = &self.s.data;
        let detail = format!(
            "The care van is booked for {} to the Infirmary, leaving the yard at {}.",
            d.people[booking.patient].name,
            clock(depart)
        );
        self.transport_log(booking.patient, Some(k), "care_booked", detail);
    }

    /// One resident's turn: drive the service runs they are part of.
    pub(super) fn continue_transport(&mut self, i: Id) -> bool {
        if self.service_line.is_none() {
            return false;
        }
        if self.shuttle_driver_turn(i) && self.run_of(i).is_none() {
            return true;
        }
        let booked = self.s.transport.care_queue.iter().any(|b| b.patient == i)
            || self.s.transport.runs.iter().any(|r| {
                r.booking.is_some_and(|b| b.patient == i) && !r.riders.iter().any(|x| x.who == i)
            });
        if booked {
            self.wait_for_care(i);
            return true;
        }
        let Some(k) = self.run_of(i) else {
            let line = self.line().expect("service line");
            return self.works_turn(i, line) || self.consider_care(i, line);
        };
        let role = self.s.transport.runs[k].role;
        self.step_run(role);
        // The run may already have been stepped this minute by someone else
        // on it, which skips keeping this member busy. Without this they would
        // choose freely, walk off, and be carried from the wrong place later.
        if self.get(i).end <= self.s.clock.now
            && let Some(k) = self.run_of(i)
        {
            self.keep_busy(k);
        }
        self.get(i).end > self.s.clock.now
    }

    /// Advance one run as far as it goes this minute.
    fn step_run(&mut self, role: ServiceRole) {
        let now = self.s.clock.now;
        for _ in 0..6 {
            let Some(k) = self.run_index(role) else {
                return;
            };
            if self.s.transport.runs[k].stepped == Some(now) {
                return;
            }
            if !self.step_once(k) {
                if let Some(k) = self.run_index(role) {
                    self.s.transport.runs[k].stepped = Some(now);
                    self.keep_busy(k);
                }
                return;
            }
        }
    }

    /// Anyone on the run with nothing to do this minute waits or walks to
    /// where the vehicle is.
    fn keep_busy(&mut self, k: usize) {
        let now = self.s.clock.now;
        let run = self.s.transport.runs[k].clone();
        let wait = match run.stage {
            Stage::Mustering => run.depart.saturating_sub(now).clamp(1, 10),
            Stage::Holding { until, .. } => until.saturating_sub(now).clamp(1, 10),
            Stage::Moving { .. } => return,
        };
        for j in run.members() {
            if self.get(j).end > now {
                continue;
            }
            self.come_to(j, run.at, wait);
        }
    }

    /// Do the next thing for run `k`. Returns whether there may be more to do
    /// this minute.
    fn step_once(&mut self, k: usize) -> bool {
        let now = self.s.clock.now;
        let run = self.s.transport.runs[k].clone();
        match run.stage {
            Stage::Mustering => {
                if now < run.depart {
                    return false;
                }
                let crew_here = std::iter::once(run.driver)
                    .chain(run.crew.iter().copied())
                    .all(|j| self.get(j).room == run.at && !self.walking(j));
                if crew_here {
                    self.depart(k);
                    return true;
                }
                if now >= run.depart + LATE_LIMIT {
                    self.call_off(k, "the driver did not reach the vehicle in time");
                    return false;
                }
                false
            }
            Stage::Moving { to } => {
                if self.get(run.driver).room != to || self.get(run.driver).end > now {
                    return false;
                }
                self.arrive(k, to);
                true
            }
            Stage::Holding { until, why } => self.hold(k, until, why),
        }
    }

    /// Everyone aboard sets off on the next leg together.
    fn depart(&mut self, k: usize) {
        let now = self.s.clock.now;
        let run = self.s.transport.runs[k].clone();
        let Some(&next) = run.stops.first() else {
            self.end_run(k);
            return;
        };
        if !self.service_road_open(run.at, next) {
            self.blocked(k, next);
            return;
        }
        if run.stage == Stage::Mustering && run.role == ServiceRole::Shuttle {
            self.s.transport.last_departure = Some(now);
            // Commuters not at the stand are left behind.
            for r in run.riders.iter().filter(|r| !r.aboard) {
                let a = self.get(r.who);
                if a.room != run.at || a.act != Wait {
                    self.leave_behind(k, r.who);
                }
            }
            let run = &mut self.s.transport.runs[k];
            for r in &mut run.riders {
                r.aboard = true;
            }
        }
        // Crew and riders who are not standing at the vehicle (they walked
        // off, or something else took them over) stay behind rather than
        // being carried from somewhere else.
        let stray: Vec<Id> = {
            let run = &self.s.transport.runs[k];
            run.aboard()
                .filter(|&j| j != run.driver)
                .filter(|&j| self.get(j).room != run.at || self.walking(j))
                .collect()
        };
        if !stray.is_empty() {
            let run = &mut self.s.transport.runs[k];
            run.crew.retain(|c| !stray.contains(c));
            run.riders.retain(|r| !stray.contains(&r.who));
        }
        let run = self.s.transport.runs[k].clone();
        let d = (self.s.data.leg(run.at, next).length() / run.role.speed())
            .ceil()
            .max(1.) as Minute;
        self.s.transport.runs[k].stage = Stage::Moving { to: next };
        let aboard: Vec<Id> = run.aboard().collect();
        for j in aboard {
            let a = self.get(j);
            let (act, end, room, target) = (a.act, a.end, a.room, a.target);
            if end > now {
                self.s.clock.queue.remove(&(end, j));
                // A leg already under way gives back the place it held.
                if act == Travel {
                    self.reserved[target] -= 1;
                    if let Some(ferry) = self.s.data.ferry_between(room, target) {
                        self.ferry_reserved[ferry] -= 1;
                    }
                }
            }
            self.reserved[next] += 1;
            self.start(j, Travel, next, d);
        }
        if run.came.is_empty() {
            let d = &self.s.data;
            let who: Vec<_> = run
                .riders
                .iter()
                .map(|r| d.people[r.who].name.as_str())
                .collect();
            let load = match run.role {
                ServiceRole::Shuttle if who.is_empty() => "with no one aboard".to_string(),
                ServiceRole::Shuttle => format!("with {}", who.join(" and ")),
                ServiceRole::Works => format!(
                    "with {} and the {}",
                    run.crew
                        .iter()
                        .map(|&c| d.people[c].name.as_str())
                        .collect::<Vec<_>>()
                        .join(", "),
                    run.gear
                        .iter()
                        .map(|g| g.name())
                        .collect::<Vec<_>>()
                        .join(" and ")
                ),
                ServiceRole::Care => "to collect its patient".to_string(),
            };
            let detail = format!(
                "The {} leaves the {} at {} {load}, bound for the {}.",
                run.role.name(),
                d.rooms[run.at].name,
                clock(now),
                d.rooms[run.goal].name
            );
            self.transport_log(run.driver, Some(k), "departed", detail);
        }
    }

    fn leave_behind(&mut self, k: usize, j: Id) {
        let run = &mut self.s.transport.runs[k];
        let Some(n) = run.riders.iter().position(|r| r.who == j) else {
            return;
        };
        let rider = run.riders.remove(n);
        let (role, depart) = (run.role, run.depart);
        let to = rider.plan.as_ref().map_or(rider.alight, |p| p.to);
        let here = self.get(j).room;
        let walk = self.walk_estimate(j, here, to).unwrap_or(0);
        let detail = format!(
            "{} missed the {} {} to the {} and has to walk, about {walk} minutes on foot.",
            self.s.data.people[j].name,
            clock(depart),
            role.name(),
            self.s.data.rooms[to].name
        );
        self.transport_note(j, role, to, "missed_shuttle", detail);
        self.resume(j, rider.plan);
    }

    /// The next stretch is closed to vehicles: turn back here.
    fn blocked(&mut self, k: usize, next: Id) {
        let run = self.s.transport.runs[k].clone();
        let reason = self
            .s
            .transport
            .closure
            .as_ref()
            .map_or(String::from("the road is closed"), |c| c.reason.clone());
        let d = &self.s.data;
        let (here, ahead) = (d.rooms[run.at].name.clone(), d.rooms[next].name.clone());
        for r in run.riders.iter().filter(|r| r.aboard) {
            let detail = format!(
                "{} gets off the {} at the {here} and walks on to the {ahead}: {reason}.",
                self.s.data.people[r.who].name,
                run.role.name(),
            );
            self.transport_note(r.who, run.role, r.alight, "short_turn", detail);
        }
        let riders = std::mem::take(&mut self.s.transport.runs[k].riders);
        for r in riders {
            self.resume(r.who, r.plan);
        }
        let detail = format!(
            "The {} turns back at the {here}; the road on to the {ahead} is closed to vehicles.",
            run.role.name()
        );
        self.transport_log(run.driver, Some(k), "turned_back", detail);
        self.head_back(k);
        self.depart(k);
    }

    fn head_back(&mut self, k: usize) {
        let line = self.line().expect("service line");
        let run = &mut self.s.transport.runs[k];
        let base = line.base(run.role);
        let mut back: Vec<Id> = run.came.iter().rev().skip(1).copied().collect();
        back.retain(|&r| r != run.at);
        if run.at != base {
            back.push(base);
        }
        back.dedup();
        run.stops = back;
    }

    fn arrive(&mut self, k: usize, to: Id) {
        let run = &mut self.s.transport.runs[k];
        run.from = run.at;
        run.at = to;
        run.came.push(to);
        run.stops.retain(|&s| s != to);
        // Anyone whose travel was taken over by something else is no longer aboard.
        let lost: Vec<Id> = run
            .riders
            .iter()
            .filter(|r| r.aboard && self.agents[r.who].room != to)
            .map(|r| r.who)
            .collect();
        run.riders.retain(|r| !lost.contains(&r.who));
        let run = self.s.transport.runs[k].clone();
        let line = self.line().expect("service line");
        // Riders for this stop get off and carry on with their own plans.
        for r in run.riders.iter().filter(|r| r.aboard && r.alight == to) {
            let d = &self.s.data;
            let care = run.role == ServiceRole::Care && to == line.pier;
            let detail = if care {
                format!(
                    "{} is dropped back at the {} by the care van after the Infirmary.",
                    d.people[r.who].name, d.rooms[to].name
                )
            } else {
                format!(
                    "{} rode the {} to the {}.",
                    d.people[r.who].name,
                    run.role.name(),
                    d.rooms[to].name
                )
            };
            let kind = if care { "care_home" } else { "rode" };
            let who = r.who;
            self.transport_log(who, Some(k), kind, detail);
        }
        let off: Vec<Rider> = {
            let run = &mut self.s.transport.runs[k];
            let (off, stay) = run
                .riders
                .drain(..)
                .partition(|r| r.aboard && r.alight == to);
            run.riders = stay;
            off
        };
        for r in off {
            self.resume(r.who, r.plan);
        }
        let run = self.s.transport.runs[k].clone();
        match run.role {
            ServiceRole::Shuttle if to == line.radio => {
                let detail = format!(
                    "The {} ridge shuttle reached the Radio; the ridge road is open to vehicles.",
                    clock(run.depart)
                );
                self.transport_log(run.driver, Some(k), "shuttle_through", detail);
                self.head_back(k);
            }
            ServiceRole::Works if to == run.goal && run.gear.contains(&Gear::SparePole) => {
                self.s.transport.runs[k].stage = Stage::Holding {
                    until: self.s.clock.now + REPAIR_MINUTES,
                    why: Hold::Repair,
                };
                let d = &self.s.data;
                let detail = format!(
                    "{} and {} unload the spare line pole at the {} and start on the downed line.",
                    d.people[run.driver].name,
                    run.crew
                        .first()
                        .map_or("the crew", |&c| d.people[c].name.as_str()),
                    d.rooms[to].name
                );
                self.transport_note(run.driver, ServiceRole::Works, to, "repair_started", detail);
            }
            ServiceRole::Care
                if to == line.pier && run.riders.is_empty() && run.came.len() == 1 =>
            {
                self.s.transport.runs[k].stage = Stage::Holding {
                    until: self.s.clock.now + CURB_WAIT,
                    why: Hold::Curb,
                };
                if let Some(mut b) = run.booking {
                    let friend = self.s.data.people[b.patient].friend;
                    b.escort = (friend != b.patient
                        && friend < self.agents.len()
                        && !line.drivers.contains(&friend)
                        && friend != line.fitter
                        && self.run_of(friend).is_none()
                        && !self
                            .s
                            .transport
                            .care_queue
                            .iter()
                            .any(|b| b.patient == friend)
                        && self.get(friend).ill_until <= self.s.clock.now
                        && self.s.data.district(self.get(friend).room)
                            == self.s.data.district(line.pier))
                    .then_some(friend);
                    let home = self.s.data.people[b.patient].home;
                    let run = &mut self.s.transport.runs[k];
                    for who in std::iter::once(b.patient).chain(b.escort) {
                        run.riders.push(Rider {
                            who,
                            alight: line.pier,
                            aboard: false,
                            plan: (who == b.patient).then(|| Self::plan_to(Rest, home)),
                        });
                    }
                    for who in std::iter::once(b.patient).chain(b.escort) {
                        self.come_to(who, to, CURB_WAIT);
                    }
                }
            }
            ServiceRole::Care if to == run.goal => {
                self.s.transport.runs[k].stage = Stage::Holding {
                    until: self.s.clock.now + VISIT_MINUTES,
                    why: Hold::Visit,
                };
            }
            _ => {}
        }
        let run = &self.s.transport.runs[k];
        if matches!(run.stage, Stage::Moving { .. }) {
            if run.stops.is_empty() {
                self.end_run(k);
            } else {
                self.depart(k);
            }
        }
    }

    fn hold(&mut self, k: usize, until: Minute, why: Hold) -> bool {
        let now = self.s.clock.now;
        let run = self.s.transport.runs[k].clone();
        let line = self.line().expect("service line");
        match why {
            Hold::Curb => {
                let here = |j: Id| self.get(j).room == run.at && !self.walking(j);
                let patient = run.booking.map(|b| b.patient);
                let all = run.riders.iter().all(|r| here(r.who));
                if patient.is_some_and(here) && (all || now + CURB_WAIT / 2 >= until) {
                    let late: Vec<Id> = run
                        .riders
                        .iter()
                        .filter(|r| !here(r.who))
                        .map(|r| r.who)
                        .collect();
                    let run = &mut self.s.transport.runs[k];
                    run.riders.retain(|r| !late.contains(&r.who));
                    for r in &mut run.riders {
                        r.aboard = true;
                        r.alight = line.pier;
                    }
                    run.stops = vec![run.goal];
                    run.stage = Stage::Moving { to: run.at };
                    let run = run.clone();
                    let d = &self.s.data;
                    let names: Vec<_> = run
                        .riders
                        .iter()
                        .map(|r| d.people[r.who].name.as_str())
                        .collect();
                    let detail = format!(
                        "{} board the care van at the {} for the Infirmary.",
                        names.join(" and "),
                        d.rooms[run.at].name
                    );
                    let patient = run.booking.map_or(run.driver, |b| b.patient);
                    self.transport_log(patient, Some(k), "care_aboard", detail);
                    self.depart(k);
                    return true;
                }
                if now >= until {
                    let patient = run.booking.map_or(run.driver, |b| b.patient);
                    let detail = format!(
                        "The care van leaves the curb without {}, who did not come out in time; the visit is missed today.",
                        self.s.data.people[patient].name
                    );
                    self.transport_note(
                        patient,
                        ServiceRole::Care,
                        run.goal,
                        "care_missed",
                        detail,
                    );
                    let riders = std::mem::take(&mut self.s.transport.runs[k].riders);
                    for r in riders {
                        self.resume(r.who, None);
                    }
                    self.s.transport.runs[k].stage = Stage::Moving { to: run.at };
                    self.head_back(k);
                    self.depart(k);
                    return true;
                }
                false
            }
            Hold::Repair => {
                if now < until {
                    return false;
                }
                self.s.transport.runs[k]
                    .gear
                    .retain(|&g| g != Gear::SparePole);
                self.s.transport.installed.push(Gear::SparePole);
                let closure = self.s.transport.closure.take();
                self.s.transport.damage_event = None;
                let d = &self.s.data;
                let detail = format!(
                    "{} and {} have the new pole up; the ridge road is open to vehicles again{}.",
                    d.people[run.driver].name,
                    run.crew
                        .first()
                        .map_or("the crew", |&c| d.people[c].name.as_str()),
                    closure.map_or(String::new(), |c| format!(
                        " after {} minutes closed",
                        now - c.since
                    ))
                );
                self.transport_note(
                    run.driver,
                    ServiceRole::Works,
                    run.goal,
                    "line_restored",
                    detail,
                );
                self.s.transport.runs[k].stage = Stage::Moving { to: run.at };
                self.head_back(k);
                self.depart(k);
                true
            }
            Hold::Visit => {
                if now < until {
                    return false;
                }
                if let Some(b) = run.booking {
                    let a = self.edit(b.patient);
                    a.fatigue = (a.fatigue - 250).max(0);
                    a.strain = (a.strain - 150).max(0);
                    let detail = format!(
                        "{} has been seen at the Infirmary and the care van is taking them home.",
                        self.s.data.people[b.patient].name
                    );
                    self.transport_note(
                        b.patient,
                        ServiceRole::Care,
                        run.goal,
                        "care_seen",
                        detail,
                    );
                }
                let run = &mut self.s.transport.runs[k];
                run.stage = Stage::Moving { to: run.at };
                run.stops = vec![line.pier, line.yard];
                self.depart(k);
                true
            }
        }
    }

    fn call_off(&mut self, k: usize, why: &str) {
        let run = self.s.transport.runs[k].clone();
        for r in &run.riders {
            let detail = format!(
                "The {} {} did not run because {why}; {} goes on foot.",
                clock(run.depart),
                run.role.name(),
                self.s.data.people[r.who].name
            );
            self.transport_note(r.who, run.role, r.alight, "run_called_off", detail);
        }
        let riders = std::mem::take(&mut self.s.transport.runs[k].riders);
        for r in riders {
            self.resume(r.who, r.plan);
        }
        self.end_run(k);
    }

    /// Back at the base: unload, release everyone, and take the next booking.
    fn end_run(&mut self, k: usize) {
        let run = self.s.transport.runs.remove(k);
        if run.role == ServiceRole::Works && self.s.transport.closure.is_some() {
            self.s.transport.repair_after = self.s.clock.now + 60;
        }
        self.s.transport.depot_gear.extend(run.gear.iter().copied());
        let riders = run.riders.clone();
        for r in riders {
            if self.get(r.who).end <= self.s.clock.now {
                self.resume(r.who, r.plan);
            }
        }
        if run.role == ServiceRole::Care && !self.s.transport.care_queue.is_empty() {
            let next = self.s.transport.care_queue.remove(0);
            self.start_care_run(next, self.s.clock.now);
            self.step_run(ServiceRole::Care);
        }
    }

    /// Every service vehicle: on a run, or parked at its base.
    pub fn service_vehicles(&self) -> Vec<ServiceVehicle> {
        let Some(line) = self.line() else {
            return vec![];
        };
        let d = &self.s.data;
        ServiceRole::ALL
            .iter()
            .map(|&role| {
                let Some(run) = self.s.transport.runs.iter().find(|r| r.role == role) else {
                    let base = line.base(role);
                    let gear = if role == ServiceRole::Works {
                        self.s.transport.depot_gear.clone()
                    } else {
                        vec![]
                    };
                    let status = match role {
                        ServiceRole::Shuttle => self.next_departure().map_or(
                            "Parked at the stand · no more runs today".to_string(),
                            |t| format!("Parked at the stand · next run {}", clock(t)),
                        ),
                        ServiceRole::Works if self.s.transport.pole_order.is_some() => {
                            "In the yard · waiting for a spare pole from Reach".to_string()
                        }
                        ServiceRole::Works if self.s.transport.closure.is_some() => {
                            "In the yard · waiting to go out to the downed line".to_string()
                        }
                        _ => "In the yard · free".to_string(),
                    };
                    return ServiceVehicle {
                        role,
                        at: base,
                        from: base,
                        moving_to: None,
                        driver: None,
                        crew: vec![],
                        riders: vec![],
                        gear,
                        goal: None,
                        depart: None,
                        status,
                    };
                };
                let goal = &d.rooms[run.goal].name;
                let status = match run.stage {
                    Stage::Mustering => format!("Leaves {} for the {goal}", clock(run.depart)),
                    Stage::Moving { to } => format!("Driving to the {}", d.rooms[to].name),
                    Stage::Holding {
                        why: Hold::Curb, ..
                    } => "Waiting at the curb for its patient".to_string(),
                    Stage::Holding {
                        why: Hold::Repair,
                        until,
                    } => format!("Crew repairing the line until {}", clock(until)),
                    Stage::Holding {
                        why: Hold::Visit,
                        until,
                    } => format!("Waiting through the visit until {}", clock(until)),
                };
                ServiceVehicle {
                    role,
                    at: run.at,
                    from: run.from,
                    moving_to: match run.stage {
                        Stage::Moving { to } if to != run.at => Some(to),
                        _ => None,
                    },
                    driver: Some(run.driver),
                    crew: run.crew.clone(),
                    riders: run
                        .riders
                        .iter()
                        .map(|r| (r.who, r.alight, r.aboard))
                        .collect(),
                    gear: run.gear.clone(),
                    goal: Some(run.goal),
                    depart: Some(run.depart),
                    status,
                }
            })
            .collect()
    }

    /// Recent missed, cut-short or delayed trips, oldest first.
    pub fn transport_notes(&self) -> impl DoubleEndedIterator<Item = &TransportNote> {
        self.s.transport.notes.iter()
    }

    pub fn transport_closure(&self) -> Option<&Closure> {
        self.s.transport.closure.as_ref()
    }

    /// The gear: in the depot store, on a vehicle, or put up on the line.
    pub fn service_gear(&self) -> (Vec<Gear>, Vec<Gear>, Vec<Gear>) {
        let t = &self.s.transport;
        (
            t.depot_gear.clone(),
            t.runs.iter().flat_map(|r| r.gear.iter().copied()).collect(),
            t.installed.clone(),
        )
    }

    /// One morning on Lantern Bay's service roads. A line came down across
    /// the ridge road overnight. The works van goes out at 06:55, the 07:20
    /// shuttle has two commuters at the stand and one who is late, and two
    /// run-down residents book the one care van. The control has no spare
    /// pole in the depot, so the works van cannot go.
    pub fn transport_scene(seed: u64, prepared: bool) -> Self {
        const START: Minute = 6 * 60 + 40;
        let (mut state, mut agents) = Self::initial_state(seed, VILLAGE);
        state.clock.now = START;
        for a in &mut agents {
            a.start += START;
            a.end += START;
        }
        let find = |name: &str| {
            state
                .data
                .active_residents()
                .find(|p| p.name == name)
                .map(|p| p.id)
                .expect("transport scene cast")
        };
        let room = |key: &str| {
            state
                .data
                .rooms
                .iter()
                .position(|r| r.key == key)
                .expect("transport scene room")
        };
        let (pier, ridge, radio) = (room(PIER), room(RIDGE), room(RADIO));
        let cast = [
            "Mal Ware",
            "Sue Ware",
            "Pete Kwon",
            "Lee Kwon",
            "Cal Hill",
            "Milo Oka",
            "El Hsu",
            "Ada Cho",
            "Nora Tan",
        ]
        .map(find);
        for (n, &i) in cast.iter().enumerate() {
            agents[i].end = START + 1 + n as Minute % 3;
            agents[i].hunger = 40;
            agents[i].fatigue = 200;
            agents[i].ill_until = 0;
        }
        // The two on time stand at the Pier walk; El Hsu is still at home.
        for &i in &cast[4..6] {
            let a = &mut agents[i];
            a.room = pier;
            a.target = pier;
            a.act = Wait;
            a.start = START;
            a.end = START + 1;
        }
        let late = cast[6];
        agents[late].end = 7 * 60 + 24;
        agents[late].act = Rest;
        for &i in &cast[7..9] {
            agents[i].fatigue = 900;
            agents[i].strain = 400;
        }
        state.transport = Transport::stocked();
        if !prepared {
            state.transport.depot_gear.retain(|&g| g != Gear::SparePole);
        }
        state.transport.closure = Some(Closure {
            from: ridge,
            to: radio,
            since: START - 6 * 60,
            reason: "a line is down across the ridge road".into(),
        });
        let mut sim = Self::restore(state, agents).expect("transport scene");
        sim.dispatch_works(6 * 60 + 55);
        // The 07:20 shuttle is called; two commuters are at the stand and
        // El Hsu has said he will be there.
        let shuttle_driver = cast[0];
        sim.shuttle_driver_turn(shuttle_driver);
        for &i in &cast[4..7] {
            sim.board_shuttle(i, Self::plan_to(Work, radio), radio);
        }
        sim.request_care(cast[7]);
        sim.request_care(cast[8]);
        sim
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(sim: &Sim, name: &str) -> Id {
        sim.state()
            .data
            .people
            .iter()
            .position(|p| p.name == name)
            .unwrap()
    }

    fn first(sim: &Sim, kind: &str, who: Option<Id>) -> Option<Minute> {
        sim.state()
            .events
            .iter()
            .find(|e| e.system == "transport" && e.kind == kind && who.is_none_or(|w| e.actor == w))
            .map(|e| e.time)
    }

    #[test]
    fn natural_gale_interrupts_the_shuttle_and_bay_care_has_a_queue() {
        // Seed 988 forecasts a force-three gale on day one. Seed 42's first
        // gale is force one. Neither run sets the weather or alters a resident.
        let mut storm = Sim::new(988, VILLAGE);
        let mut control = Sim::new(42, VILLAGE);
        let mut observed = BTreeMap::new();
        let mut last_event = 0;
        let mut reopened_shuttle = false;
        for minute in (60..=28 * DAY).step_by(60) {
            storm.advance(minute);
            for event in storm
                .s
                .events
                .iter()
                .rev()
                .take_while(|e| e.id > last_event)
            {
                if event.system == "transport" {
                    observed
                        .entry(event.kind.clone())
                        .and_modify(|first: &mut Minute| *first = (*first).min(event.time))
                        .or_insert(event.time);
                }
            }
            if let Some(&restored) = observed.get("line_restored") {
                reopened_shuttle |= storm
                    .s
                    .events
                    .iter()
                    .rev()
                    .take_while(|e| e.id > last_event)
                    .any(|e| {
                        e.system == "transport" && e.kind == "shuttle_through" && e.time > restored
                    });
            }
            last_event = storm.s.stats.events;
            if reopened_shuttle
                && (observed.contains_key("care_waiting") || observed.contains_key("care_given_up"))
            {
                break;
            }
        }
        control.advance(4 * DAY);
        assert!(control.transport_closure().is_none());
        assert_eq!(
            control.service_gear().0,
            vec![Gear::SparePole, Gear::Toolbox]
        );
        for kind in [
            "line_down",
            "turned_back",
            "works_dispatched",
            "line_restored",
        ] {
            assert!(observed.contains_key(kind), "missing {kind}: {observed:?}");
        }
        assert!(observed["line_down"] <= observed["turned_back"]);
        assert!(observed["turned_back"] < observed["line_restored"]);
        assert!(
            reopened_shuttle,
            "the shuttle did not resume its full route"
        );
        assert!(
            observed.contains_key("care_waiting") || observed.contains_key("care_given_up"),
            "no one had to wait for care: {observed:?}"
        );
    }

    #[test]
    fn shuttle_works_and_care_vans_change_different_people_s_mornings() {
        let mut prepared = Sim::transport_scene(42, true);
        let mut control = Sim::transport_scene(42, false);
        let (ada, nora, el, cal) = (
            named(&prepared, "Ada Cho"),
            named(&prepared, "Nora Tan"),
            named(&prepared, "El Hsu"),
            named(&prepared, "Cal Hill"),
        );
        let start = prepared.state().clock.now;
        let mut restored_once = false;
        for minute in start + 1..=10 * 60 {
            prepared.advance(minute);
            control.advance(minute);
            for sim in [&prepared, &control] {
                sim.s.transport.validate(sim.agents.len()).unwrap();
                let mut seen = BTreeSet::new();
                for v in sim.service_vehicles() {
                    for who in v
                        .driver
                        .into_iter()
                        .chain(v.crew)
                        .chain(v.riders.iter().map(|r| r.0))
                    {
                        assert!(seen.insert(who), "someone is on two vehicles at {minute}");
                    }
                }
            }
            // Save and resume mid-ride: nothing is lost or doubled.
            if !restored_once && prepared.riding_service(cal) {
                restored_once = true;
                let (state, agents) = prepared.snapshot();
                prepared = Sim::restore(state, agents).unwrap();
            }
        }
        assert!(restored_once, "the shuttle should carry Cal Hill");

        // The shuttle left on the timetable without El Hsu, and turned back at
        // the Ridge while the line was down.
        assert!(first(&prepared, "missed_shuttle", Some(el)).is_some());
        assert!(first(&prepared, "short_turn", Some(cal)).is_some());
        // The works van restored the line before the 09:20 shuttle, which then
        // reached the Radio; without a spare pole it never went.
        let restored = first(&prepared, "line_restored", None).expect("line restored");
        assert!(restored < 9 * 60 + 20);
        assert!(first(&prepared, "shuttle_through", None).is_some_and(|t| t > restored));
        assert!(first(&control, "works_stood_down", None).is_some());
        assert!(first(&control, "line_restored", None).is_none());
        assert!(first(&control, "shuttle_through", None).is_none());
        assert!(control.transport_closure().is_some());
        // The care van held for Ada's visit, so Nora waited for it.
        assert!(first(&prepared, "care_waiting", Some(nora)).is_some());
        let ada_seen = first(&prepared, "care_seen", Some(ada)).expect("Ada seen");
        let nora_aboard = first(&prepared, "care_aboard", Some(nora)).expect("Nora collected");
        assert!(nora_aboard > ada_seen);
        // Gear ends where it was used: the pole on the line, the toolbox home.
        let (depot, carried, installed) = prepared.service_gear();
        assert!(carried.is_empty());
        assert_eq!(depot, vec![Gear::Toolbox]);
        assert_eq!(installed, vec![Gear::SparePole]);
        let (depot, carried, installed) = control.service_gear();
        assert_eq!(
            (depot, carried, installed),
            (vec![Gear::Toolbox], vec![], vec![])
        );
    }
}
