//! The Reach freight shuttle exchanges stock with a mainland depot.
use super::*;

const DAY: u64 = 1440;
const DISPATCH: u64 = 10 * 60;
const RETRY: u64 = 14 * 60 + 59;
const APPROACH: u64 = 2;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum AirDisruption {
    #[default]
    None,
    Delayed,
    Diverted,
    Incident,
}

#[derive(Clone, Copy, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct AirService {
    pub dispatched: Option<u64>,
    pub held: bool,
    #[serde(default)]
    pub disruption: AirDisruption,
    #[serde(default)]
    response: Option<u64>,
    #[serde(default)]
    event: Option<u64>,
    /// When the strip crew set off to answer the accident. A stranded
    /// passenger who knows help is on the road waits for it instead of giving
    /// up at the usual turnaround.
    #[serde(default)]
    crew_set_off: Option<u64>,
    pub unloaded: usize,
    pub returned: usize,
}

impl AirService {
    pub const LOAD: usize = 4;
    pub const RETRY_MINUTE: u64 = RETRY;

    pub fn responding(self) -> bool {
        self.response.is_some()
    }

    pub fn disruption(self) -> AirDisruption {
        if self.held && self.disruption == AirDisruption::None {
            AirDisruption::Delayed
        } else {
            self.disruption
        }
    }
}

/// Where one shuttle traveler is on a round trip to the mainland.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TripStage {
    /// Holds a seat on the shuttle that leaves Reach on `AirTrip::day`, and
    /// goes about the day until it is time to walk to the strip.
    Booked,
    /// At Old Airstrip, waiting for the plane to land.
    Waiting,
    /// Flown out. Off the island until the shuttle of `AirTrip::day` lands.
    Away,
    /// Was aboard the return flight when the accident closed the runway, and
    /// is waiting by the aircraft for the strip crew.
    Stranded,
}

impl TripStage {
    /// What the viewer reads beside the traveler. Nobody is drawn while away.
    pub fn caption(self) -> Option<&'static str> {
        match self {
            Self::Booked => None,
            Self::Waiting => Some("Waiting for the mainland shuttle"),
            Self::Away => Some("Away on the mainland"),
            Self::Stranded => Some("Waiting for help after the runway accident"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AirTrip {
    pub stage: TripStage,
    /// The day number of the flight this leg is booked on.
    pub day: u64,
    /// The latest event of this trip, so the whole journey reads as one thread.
    pub event: Option<u64>,
    /// The flight disruption already told to this traveler, so a delay is
    /// written once rather than at every check.
    #[serde(default)]
    noted: Option<(u64, AirDisruption)>,
    /// The landing the traveler last set off to meet, so the walk out is
    /// announced once.
    #[serde(default)]
    set_off: Option<u64>,
}

/// How far a traveler will walk to the strip for a day on the mainland.
const TRIP_WALK: u64 = 240;
/// How early a traveler aims to set off: they leave between duties, so
/// they allow for a duty that runs on.
const LEAD: u64 = 90;
/// How long before the landing a traveler at the strip stays to wait.
const WAIT_AHEAD: u64 = 120;
/// The longest stretch an away traveler is left alone between checks. Short
/// enough that hunger capped at each check never reaches "hungry".
const AWAY_CHECK: u64 = 240;
/// How long after the accident a stranded passenger waits by the aircraft
/// for the strip crew. The crew answers at the end of whatever they were
/// doing, which can run past an hour, so a passenger who gave up at the
/// flight's usual turnaround almost never met them.
const STRANDED_WAIT: u64 = 180;
/// How long after the departure a stranded passenger waits once the strip
/// crew is on the road. Old Airstrip is an outpost walk from Reach, often by
/// way of the ferry, which takes longer than `STRANDED_WAIT`; a crew already
/// coming is worth waiting for into the afternoon, and one that still has
/// not come by then is not.
const CREW_WAIT: u64 = 6 * 60;

fn clock(t: u64) -> String {
    format!("{:02}:{:02}", t % DAY / 60, t % 60)
}

impl Sim {
    fn air_freight_shelf(&self) -> Option<(Id, Id)> {
        let data = &self.s.data;
        Some((
            data.containers
                .iter()
                .position(|c| c.key == "reach-air-freight")?,
            data.items.iter().position(|i| i.key == "rye-flour")?,
        ))
    }

    /// Current flight and the freight still waiting for pickup at the strip.
    pub fn air_service(&self) -> Option<(AirService, usize)> {
        let (shelf, item) = self.air_freight_shelf()?;
        Some((
            self.s.air_service,
            self.s.container_inventory[shelf][item].count,
        ))
    }

    /// Residents with a shuttle trip, and where each is on it.
    pub fn air_trips(&self) -> impl Iterator<Item = (Id, AirTrip)> + '_ {
        self.s.air_trips.iter().map(|(&i, &trip)| (i, trip))
    }

    pub fn air_trip(&self, i: Id) -> Option<AirTrip> {
        self.s.air_trips.get(&i).copied()
    }

    /// When a booked traveler lying down at `here` must be up to set off and
    /// still meet the shuttle they hold a seat on. A traveler wakes for the
    /// flight, rather than sleeping through it and calling the trip off.
    pub(super) fn air_trip_alarm(&self, i: Id, here: Id) -> Option<u64> {
        let trip = self.s.air_trips.get(&i)?;
        if !matches!(trip.stage, TripStage::Booked | TripStage::Waiting) {
            return None;
        }
        let strip = self.air_strip()?;
        let base = trip.day * DAY;
        let landing = match self.flight_on(trip.day) {
            Some((_, flight)) if flight.disruption() == AirDisruption::Delayed => base + RETRY + 12,
            _ => base + DISPATCH + APPROACH + 10,
        };
        let walk = self.walk_estimate(i, here, strip)?;
        Some(landing.saturating_sub(walk + LEAD))
    }

    /// Old Airstrip, where the shuttle lands and travelers board.
    pub(super) fn air_strip(&self) -> Option<Id> {
        let (shelf, _) = self.air_freight_shelf()?;
        self.s.data.containers[shelf].room
    }

    /// Today's flight, if it is the flight of `day`.
    fn flight_on(&self, day: u64) -> Option<(u64, AirService)> {
        let flight = self.s.air_service;
        flight
            .dispatched
            .filter(|&start| start / DAY == day)
            .map(|start| (start, flight))
    }

    pub(super) fn air_service_deadline(&self) -> u64 {
        let now = self.s.clock.now;
        let dispatch = now / DAY * DAY + DISPATCH;
        if now < dispatch {
            return dispatch;
        }
        let flight = self.s.air_service;
        let retry = dispatch + RETRY - DISPATCH;
        if now < retry
            && flight.dispatched == Some(dispatch)
            && flight.disruption() == AirDisruption::Delayed
        {
            return retry;
        }
        if let Some(start) = flight.dispatched
            && start >= dispatch
            && flight.disruption() == AirDisruption::None
        {
            return [APPROACH, 12, 50]
                .into_iter()
                .map(|offset| start + offset)
                .find(|&time| time > now)
                .unwrap_or(dispatch + DAY);
        }
        if flight.disruption() == AirDisruption::Diverted
            && let Some(start) = flight.dispatched
            && start >= dispatch
            && now < start + 50
        {
            return start + 50;
        }
        dispatch + DAY
    }

    fn air_weather_hazard(&self) -> bool {
        let weather = self.weather();
        weather.fog || weather.wind_kmh >= 45
    }

    fn airstrip_staff(&self) -> Option<(Id, Id)> {
        let (shelf, _) = self.air_freight_shelf()?;
        let room = self.s.data.containers[shelf].room?;
        self.active_residents()
            .find(|p| self.s.data.rooms[p.job].key == "reach-airstrip")
            .map(|p| (p.id, room))
    }

    fn air_note(&mut self, kind: &str, detail: String) {
        if let Some((staff, room)) = self.airstrip_staff() {
            let event = self.log(
                staff,
                "air service",
                kind,
                None,
                detail,
                Payload::AirService { room },
                self.s.air_service.event.into_iter().collect(),
            );
            self.s.air_service.event = Some(event);
        }
    }

    /// The call after an accident reaches the strip crew at once. Someone
    /// working, resting or busy with their own things breaks off and is free
    /// for the response on the next minute; someone asleep, ill, walking,
    /// seated at a meal, at the workshop bench or crewing a run answers when
    /// that ends, as before.
    fn call_strip_crew(&mut self) {
        let Some((staff, _)) = self.airstrip_staff() else {
            return;
        };
        let now = self.s.clock.now;
        let a = self.get(staff);
        // An emergency call can interrupt a routine even during the social cooldown.
        if !self.can_interrupt_routine(staff)
            || a.ill_until > now
            || a.seat.is_some()
            || a.workshop_task.is_some()
            || self.on_service_run(staff)
        {
            return;
        }
        // Needs for the minutes already spent, as any interruption counts them.
        self.account_for_interrupted_chat(staff, now);
        let here = self.get(staff).room;
        self.edit(staff).plan = None;
        self.start(staff, Wait, here, 1);
    }

    pub(super) fn continue_air_response(&mut self, person: Id) -> bool {
        let flight = self.s.air_service;
        if flight.disruption() != AirDisruption::Incident
            || flight.response.is_some()
            || !flight
                .dispatched
                .is_some_and(|start| self.s.clock.now < start / DAY * DAY + DAY + DISPATCH)
        {
            return false;
        }
        let Some((staff, room)) = self.airstrip_staff() else {
            return false;
        };
        if person != staff {
            return false;
        }
        let here = self.get(person).room;
        if here != room {
            let now = self.s.clock.now;
            self.s.air_service.crew_set_off.get_or_insert(now);
            self.run_plan(
                person,
                Plan {
                    act: Wait,
                    to: room,
                    score: 0,
                    peer: None,
                    packed: None,
                    visit: None,
                    errand: None,
                    chore: None,
                    why: None,
                },
            );
            return self.get(person).end > self.s.clock.now;
        }
        self.start(person, Wait, room, 25);
        self.s.air_service.response = Some(self.s.clock.now);
        let day = self.s.clock.now / DAY;
        let aboard: Vec<&str> = self
            .s
            .air_trips
            .iter()
            .filter(|(_, trip)| {
                trip.stage == TripStage::Stranded
                    || (trip.stage == TripStage::Away && trip.day == day)
            })
            .map(|(&i, _)| self.s.data.people[i].name.as_str())
            .collect();
        let passengers = if aboard.is_empty() {
            " No passengers were aboard.".to_string()
        } else {
            format!(" Aboard and in need of help: {}.", aboard.join(", "))
        };
        self.air_note(
            "response",
            format!(
                "{} reached the strip and is keeping it clear for the response.{passengers}",
                self.s.data.people[person].name
            ),
        );
        true
    }

    pub(super) fn run_air_service(&mut self) {
        let Some((shelf, item)) = self.air_freight_shelf() else {
            return;
        };
        let now = self.s.clock.now;
        let minute = now % DAY;
        if minute == DISPATCH || minute == RETRY {
            if minute == DISPATCH {
                self.s.air_service = AirService::default();
                self.book_air_trip(now / DAY + 1);
            }
            if self.air_weather_hazard() {
                if minute == DISPATCH {
                    self.s.air_service.dispatched = Some(now);
                }
                self.s.air_service.held = true;
                self.s.air_service.disruption = AirDisruption::Delayed;
                self.air_note("delayed", if minute == DISPATCH {
                    "Fog or wind held the freight shuttle at the mainland depot. The flour will miss its morning delivery."
                } else {
                    "The weather held through the second departure window. The flour stayed at the mainland depot."
                }.into());
            } else {
                self.s.air_service.dispatched = Some(now);
                self.s.air_service.held = false;
                self.s.air_service.disruption = AirDisruption::None;
            }
            return;
        }
        let Some(start) = self.s.air_service.dispatched else {
            return;
        };
        match now - start {
            APPROACH => {
                if self.air_weather_hazard() {
                    self.s.air_service.disruption = AirDisruption::Diverted;
                    self.air_note("diverted", "The freight shuttle turned back from Reach. Its flour will go back to the mainland depot.".into());
                } else if draw(self.s.seed, 87139, start) % 4096 == 0 {
                    // A fictional accident is an independent, rare outcome of a clear approach.
                    self.s.air_service.disruption = AirDisruption::Incident;
                    self.air_note("incident", "An accident closed the Reach runway. The freight did not arrive and the strip crew was called.".into());
                    self.call_strip_crew();
                }
            }
            12 => {
                let occupied: usize = self.s.container_inventory[shelf]
                    .iter()
                    .map(|s| s.count)
                    .sum();
                let space = self.s.data.containers[shelf]
                    .capacity
                    .saturating_sub(occupied);
                let unloaded = AirService::LOAD.min(space);
                self.s.container_inventory[shelf][item].count += unloaded;
                self.s.air_service.unloaded = unloaded;
                if self.s.air_service.event.is_some() {
                    self.air_note("landed", format!("The delayed freight shuttle reached Reach and unloaded {unloaded} sacks of rye flour."));
                }
            }
            50 => {
                self.s.air_service.returned = AirService::LOAD - self.s.air_service.unloaded;
            }
            _ => {}
        }
    }
}

/// Passengers. A resident within walking distance books a seat for a day on the
/// mainland, walks out to Old Airstrip, waits, boards, and comes home on the
/// next day's shuttle. Weather and the rare accident act on them exactly as
/// on the freight, so a delay, a turn-back or a closed runway changes their
/// trip and nothing here changes how often those happen.
impl Sim {
    /// Hand out tomorrow's seat. Run once a day at the scheduled departure.
    fn book_air_trip(&mut self, day: u64) {
        let Some(strip) = self.air_strip() else {
            return;
        };
        // Some days nobody needs to go.
        if draw(self.s.seed, 52817, day) % 3 == 0 {
            return;
        }
        let now = self.s.clock.now;
        let d = &self.s.data;
        let staff = self.airstrip_staff().map(|(staff, _)| staff);
        // A traveler takes the day off, so only someone whose workplace has
        // another pair of hands to cover the shift goes.
        let covered = |p: &Person| {
            d.active_residents()
                .any(|q| q.id != p.id && q.job == p.job && q.machine.is_none())
        };
        let eligible: Vec<Id> = self
            .active_residents()
            .filter(|p| {
                p.machine.is_none()
                    && p.age >= 18
                    && Some(p.id) != self.clinic_nurse
                    && Some(p.id) != staff
                    && !self.s.air_trips.contains_key(&p.id)
                    && self.clinic_role(p.id).is_none()
                    && !self.clinic_recovery_pending(p.id)
                    && self.get(p.id).ill_until <= now
                    && covered(*p)
            })
            .map(|p| p.id)
            // The trail is assigned to one district for routing. Residents
            // across that boundary can still live within walking distance.
            .filter(|&i| {
                self.walk_estimate(i, d.people[i].home, strip)
                    .is_some_and(|m| m <= TRIP_WALK)
            })
            .collect();
        if eligible.is_empty() {
            return;
        }
        let i = eligible[draw(self.s.seed, 52819, day) as usize % eligible.len()];
        self.s.air_trips.insert(
            i,
            AirTrip {
                stage: TripStage::Booked,
                day,
                event: None,
                noted: None,
                set_off: None,
            },
        );
        self.air_trip_note(
            i,
            strip,
            "booked",
            None,
            format!(
                "booked a seat on tomorrow's {} shuttle from Old Airstrip for a day on the mainland.",
                clock(DISPATCH)
            ),
        );
    }

    fn air_trip_note(
        &mut self,
        i: Id,
        strip: Id,
        kind: &str,
        peer: Option<Id>,
        detail: String,
    ) -> u64 {
        let mut parents: Vec<u64> = self
            .s
            .air_trips
            .get(&i)
            .and_then(|trip| trip.event)
            .into_iter()
            .collect();
        // The accident is a cause of everything that follows for a passenger.
        if matches!(kind, "stranded" | "helped" | "unaided")
            && let Some(incident) = self.s.air_service.event
        {
            parents.push(incident);
        }
        let line = format!("{} {detail}", self.s.data.people[i].name);
        let event = self.log(
            i,
            "air service",
            kind,
            peer,
            line,
            Payload::AirService { room: strip },
            parents,
        );
        if let Some(trip) = self.s.air_trips.get_mut(&i) {
            trip.event = Some(event);
        }
        event
    }

    /// Note a disruption once per flight, then let the caller decide.
    fn air_disruption_new(&mut self, i: Id, start: u64, disruption: AirDisruption) -> bool {
        let trip = self.s.air_trips.get_mut(&i).unwrap();
        if trip.noted == Some((start, disruption)) {
            return false;
        }
        trip.noted = Some((start, disruption));
        true
    }

    fn rebook_air_trip(&mut self, i: Id, strip: Id, kind: &str, detail: String) {
        let trip = self.s.air_trips.get_mut(&i).unwrap();
        trip.day += 1;
        trip.noted = None;
        if trip.stage == TripStage::Waiting {
            trip.stage = TripStage::Booked;
        }
        self.air_trip_note(i, strip, kind, None, detail);
    }

    fn end_air_trip(&mut self, i: Id, strip: Id, kind: &str, detail: String) -> u64 {
        let event = self.air_trip_note(i, strip, kind, None, detail);
        self.s.air_trips.remove(&i);
        event
    }

    /// Food and sleep on the mainland are not simulated; an away traveler
    /// comes back neither starved nor exhausted.
    fn rested_after_flight(&mut self, i: Id) {
        let a = self.edit(i);
        a.hunger = a.hunger.min(150);
        a.fatigue = a.fatigue.min(300);
    }

    /// The traveler's own turn. Returns true while the trip holds them.
    pub(super) fn continue_air_trip(&mut self, i: Id) -> bool {
        let Some(trip) = self.s.air_trips.get(&i).copied() else {
            return false;
        };
        let Some(strip) = self.air_strip() else {
            self.s.air_trips.remove(&i);
            return false;
        };
        match trip.stage {
            TripStage::Booked | TripStage::Waiting => self.air_outbound_turn(i, trip, strip),
            TripStage::Away => self.air_away_turn(i, trip, strip),
            TripStage::Stranded => self.air_stranded_turn(i, trip, strip),
        }
    }

    fn air_outbound_turn(&mut self, i: Id, trip: AirTrip, strip: Id) -> bool {
        let now = self.s.clock.now;
        let base = trip.day * DAY;
        if now >= base + DAY {
            self.end_air_trip(
                i,
                strip,
                "missed",
                "missed the shuttle and called the trip off.".into(),
            );
            return false;
        }
        let at_strip = self.get(i).room == strip;
        // When the plane can be met: the scheduled landing, or the second
        // window while the morning flight is held.
        let landing = match self.flight_on(trip.day) {
            None => base + DISPATCH + APPROACH + 10,
            Some((start, flight)) => match flight.disruption() {
                AirDisruption::None if now >= start + 50 => {
                    self.end_air_trip(
                        i,
                        strip,
                        "missed",
                        "missed the shuttle and called the trip off.".into(),
                    );
                    return false;
                }
                AirDisruption::None if now >= start + 12 && at_strip => {
                    let trip = self.s.air_trips.get_mut(&i).unwrap();
                    trip.stage = TripStage::Away;
                    trip.day += 1;
                    trip.noted = None;
                    self.air_trip_note(
                        i,
                        strip,
                        "boarded",
                        None,
                        format!(
                            "boarded the shuttle at Old Airstrip and flew to the mainland. They are due back on tomorrow's {} flight.",
                            clock(DISPATCH)
                        ),
                    );
                    let trip = self.s.air_trips[&i];
                    return self.air_away_turn(i, trip, strip);
                }
                AirDisruption::None => start + 12,
                AirDisruption::Delayed if now < base + RETRY => {
                    if self.air_disruption_new(i, start, AirDisruption::Delayed) {
                        if trip.stage == TripStage::Waiting {
                            self.s.air_trips.get_mut(&i).unwrap().stage = TripStage::Booked;
                        }
                        self.air_trip_note(
                            i,
                            strip,
                            "held",
                            None,
                            format!(
                                "heard that fog or wind is holding the shuttle at the mainland depot, and will try the {} window instead.",
                                clock(RETRY)
                            ),
                        );
                    }
                    base + RETRY + 12
                }
                AirDisruption::Delayed => {
                    self.rebook_air_trip(
                        i,
                        strip,
                        "rebooked",
                        "still has no flight: the weather held the shuttle through both windows. The seat moved to tomorrow.".into(),
                    );
                    return false;
                }
                AirDisruption::Diverted => {
                    self.rebook_air_trip(
                        i,
                        strip,
                        "rebooked",
                        "watched the shuttle turn back before landing. The seat moved to tomorrow's flight.".into(),
                    );
                    return false;
                }
                AirDisruption::Incident => {
                    self.rebook_air_trip(
                        i,
                        strip,
                        "rebooked",
                        "will not fly today: an accident closed the runway. The seat moved to tomorrow's flight.".into(),
                    );
                    return false;
                }
            },
        };
        // A long hold sends the traveler about their day until nearer the time.
        if at_strip && now + WAIT_AHEAD >= landing {
            if trip.stage == TripStage::Booked {
                self.s.air_trips.get_mut(&i).unwrap().stage = TripStage::Waiting;
                self.air_trip_note(
                    i,
                    strip,
                    "waiting",
                    None,
                    format!(
                        "is waiting at Old Airstrip for the shuttle due at {}.",
                        clock(landing)
                    ),
                );
            }
            self.start(i, Wait, strip, landing.saturating_sub(now).clamp(1, 15));
            return true;
        }
        if at_strip {
            return false;
        }
        let here = self.get(i).room;
        let Some(walk) = self.walk_estimate(i, here, strip) else {
            if now + LEAD >= landing {
                self.end_air_trip(
                    i,
                    strip,
                    "missed",
                    "could not find a way out to Old Airstrip and called the trip off.".into(),
                );
            }
            return false;
        };
        if now + walk > landing + 30 {
            self.end_air_trip(
                i,
                strip,
                "missed",
                "could not reach Old Airstrip in time and called the trip off.".into(),
            );
            return false;
        }
        if now + walk + LEAD < landing {
            return false;
        }
        if trip.set_off != Some(landing) {
            self.s.air_trips.get_mut(&i).unwrap().set_off = Some(landing);
            self.air_trip_note(
                i,
                strip,
                "set off",
                None,
                format!(
                    "set off for Old Airstrip to meet the shuttle due at {}.",
                    clock(landing)
                ),
            );
        }
        self.run_plan(
            i,
            Plan {
                act: Wait,
                to: strip,
                score: 0,
                peer: None,
                packed: None,
                visit: None,
                errand: None,
                chore: None,
                why: None,
            },
        );
        self.get(i).end > now
    }

    fn air_away_turn(&mut self, i: Id, trip: AirTrip, strip: Id) -> bool {
        let now = self.s.clock.now;
        let base = trip.day * DAY;
        self.rested_after_flight(i);
        if let Some((start, flight)) = self.flight_on(trip.day) {
            match flight.disruption() {
                AirDisruption::None if now >= start + 12 => {
                    let held = trip.noted.is_some();
                    self.end_air_trip(
                        i,
                        strip,
                        "arrived",
                        if held {
                            "stepped off the late shuttle at Old Airstrip, home from the mainland at last."
                        } else {
                            "stepped off the shuttle at Old Airstrip, home from the mainland."
                        }
                        .into(),
                    );
                    return false;
                }
                AirDisruption::None => {}
                AirDisruption::Delayed if now < base + RETRY => {
                    if self.air_disruption_new(i, start, AirDisruption::Delayed) {
                        self.air_trip_note(
                            i,
                            strip,
                            "held",
                            None,
                            format!(
                                "is waiting at the mainland depot: weather is holding the flight home until the {} window.",
                                clock(RETRY)
                            ),
                        );
                    }
                }
                AirDisruption::Delayed => {
                    self.rebook_air_trip(
                        i,
                        strip,
                        "rerouted",
                        "is staying another night on the mainland: the weather held the flight home through both windows.".into(),
                    );
                }
                AirDisruption::Diverted => {
                    self.rebook_air_trip(
                        i,
                        strip,
                        "rerouted",
                        "was carried back to the mainland when the shuttle turned away from Reach, and will try again tomorrow.".into(),
                    );
                }
                AirDisruption::Incident => {
                    self.s.air_trips.get_mut(&i).unwrap().stage = TripStage::Stranded;
                    self.air_trip_note(
                        i,
                        strip,
                        "stranded",
                        None,
                        "was aboard when the accident closed the runway, and is waiting by the aircraft for the strip crew.".into(),
                    );
                    self.start(i, Wait, strip, 5);
                    return true;
                }
            }
        }
        // Wake exactly when a flight home could land, or after a while to
        // keep needs in check.
        let day = self.s.air_trips[&i].day * DAY;
        let wake = [
            day + DISPATCH + APPROACH + 10,
            day + RETRY + APPROACH + 10,
            day + DAY + DISPATCH + APPROACH + 10,
        ]
        .into_iter()
        .find(|&t| t > now)
        .unwrap_or(now + AWAY_CHECK)
        .min(now + AWAY_CHECK);
        self.start(i, Wait, strip, wake - now);
        true
    }

    fn air_stranded_turn(&mut self, i: Id, trip: AirTrip, strip: Id) -> bool {
        let now = self.s.clock.now;
        let flight = self.flight_on(trip.day);
        let helper = self
            .airstrip_staff()
            .map(|(staff, _)| staff)
            .filter(|_| flight.is_some_and(|(_, f)| f.responding()));
        let cleared = if let Some(staff) = helper {
            let name = self.s.data.people[staff].name.clone();
            let event = self.air_trip_note(
                i,
                strip,
                "helped",
                Some(staff),
                format!("was helped clear of the aircraft by {name}."),
            );
            self.s.air_trips.remove(&i);
            event
        } else if flight.is_none_or(|(start, f)| {
            now >= start
                + if f.crew_set_off.is_some() {
                    CREW_WAIT
                } else {
                    STRANDED_WAIT
                }
        }) {
            self.end_air_trip(
                i,
                strip,
                "unaided",
                "climbed clear of the aircraft without help: no one from the strip crew reached them."
                    .into(),
            )
        } else {
            self.start(i, Wait, strip, 5);
            return true;
        };
        self.clinic_after_air_incident(i, cleared);
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Keep every flight and clinic event, even past the history ring.
    fn capture(sim: &mut Sim) {
        sim.event_capture = Some(crate::events::EventCapture {
            filter: |e| matches!(e.payload, Payload::AirService { .. } | Payload::Clinic),
            captured: Vec::new(),
            last: sim.s.stats.events,
        });
    }

    fn trip_kinds(events: &[Event], i: Id) -> Vec<&str> {
        events
            .iter()
            .filter(|e| e.actor == i && e.system == "air service")
            .map(|e| e.kind.as_str())
            .collect()
    }

    #[test]
    fn a_booked_traveler_boards_and_comes_home_or_is_rerouted() {
        let mut sim = Sim::new(42, VILLAGE);
        capture(&mut sim);
        sim.advance(3 * DAY + DISPATCH + 60);
        let events = &sim.event_capture.as_ref().unwrap().captured;
        let travelers: BTreeSet<Id> = events
            .iter()
            .filter(|e| e.kind == "booked")
            .map(|e| e.actor)
            .collect();
        assert!(!travelers.is_empty(), "nobody booked a seat");
        let flown = travelers
            .iter()
            .copied()
            .find(|&i| trip_kinds(events, i).contains(&"boarded"))
            .unwrap_or_else(|| {
                let tales: Vec<_> = travelers.iter().map(|&i| trip_kinds(events, i)).collect();
                panic!("nobody boarded: {tales:?}")
            });
        let kinds = trip_kinds(events, flown);
        let after: Vec<_> = kinds.iter().skip_while(|k| **k != "boarded").collect();
        assert!(
            after
                .iter()
                .any(|k| matches!(**k, "arrived" | "rerouted" | "held" | "stranded")),
            "{kinds:?}"
        );
        assert!(kinds[0] == "booked", "{kinds:?}");
    }

    /// Nothing is planted: each seed's own draws give a clear flight on the
    /// day before `day` (preceded by a booking) and the rare accident on the
    /// approach of `day`'s flight home. They were found by replaying those
    /// draws alone, so whether anyone is aboard still depends on the run:
    /// who booked, whether they reached the strip, and whether they boarded.
    /// The first seed that strands someone is the one to open in Preview.
    const NATURAL_ACCIDENTS: [(u64, u64); 6] = [
        (29508, 2),
        (57949, 2),
        (68426, 2),
        (14637, 3),
        (16111, 3),
        (28530, 3),
    ];

    #[test]
    fn a_natural_accident_hands_its_passengers_to_the_strip_crew_and_clinic() {
        let mut tried = Vec::new();
        for (seed, day) in NATURAL_ACCIDENTS {
            let mut sim = Sim::new(seed, VILLAGE);
            capture(&mut sim);
            sim.event_capture.as_mut().unwrap().filter = |_| true;
            sim.advance(day * DAY + 16 * 60);
            let (flight, _) = sim.air_service().unwrap();
            assert_eq!(flight.disruption(), AirDisruption::Incident, "seed {seed}");
            let events = &sim.event_capture.as_ref().unwrap().captured;
            let Some(passenger) = events
                .iter()
                .find(|e| e.kind == "stranded" && e.system == "air service")
                .map(|e| e.actor)
            else {
                let booked: Vec<_> = events
                    .iter()
                    .filter(|e| e.kind == "booked")
                    .map(|e| format!("{:?}", trip_kinds(events, e.actor)))
                    .collect();
                tried.push((seed, booked));
                continue;
            };
            let name = &sim.s.data.people[passenger].name;
            println!("natural accident: seed {seed}, day {day}, passenger {name}");
            let kinds = trip_kinds(events, passenger);
            assert!(kinds.contains(&"boarded"), "seed {seed}: {kinds:?}");
            let (staff, _) = sim.airstrip_staff().expect("the strip crew");
            let helped = events
                .iter()
                .find(|e| e.actor == passenger && e.kind == "helped")
                .unwrap_or_else(|| {
                    let incident = events
                        .iter()
                        .find(|e| e.actor == staff && e.kind == "incident" && e.time / DAY == day)
                        .expect("the incident called the strip crew");
                    let crew: Vec<_> = events
                        .iter()
                        .filter(|e| e.actor == staff && e.time + 60 >= incident.time)
                        .map(|e| (e.time, &sim.s.data.rooms[e.room].key, &e.system, &e.kind))
                        .collect();
                    panic!("seed {seed}: {name} was not helped: {kinds:?}. Strip crew: {crew:?}");
                });
            assert_eq!(helped.peer, Some(staff), "seed {seed}");
            let clinic: Vec<_> = events
                .iter()
                .filter(|e| e.actor == passenger && e.system == "clinic")
                .map(|e| e.kind.as_str())
                .collect();
            assert_eq!(clinic.first(), Some(&"strip transfer"), "seed {seed}");
            assert!(clinic.len() > 1, "seed {seed}: {clinic:?}");
            return;
        }
        panic!("no natural accident had a passenger aboard: {tried:?}");
    }

    /// A traveler restored away by air must stand at the strip: the trip's
    /// waits there would otherwise move them without updating occupancy.
    #[test]
    fn restore_rejects_an_air_traveler_away_from_the_strip() {
        let sim = Sim::new(206, VILLAGE);
        let strip = sim.air_strip().expect("the flight's arrival room");
        let (mut state, mut agents) = sim.snapshot();
        let passenger = state
            .data
            .people
            .iter()
            .position(|p| p.name == "Lio Park")
            .unwrap();
        // Jetty's authored workplace: the room the original accident test
        // staged its passenger in, distinct from the flight's own strip.
        let elsewhere = state
            .data
            .rooms
            .iter()
            .position(|r| r.key == "reach-airstrip")
            .unwrap();
        assert_ne!(elsewhere, strip);
        state.air_trips.insert(
            passenger,
            AirTrip {
                stage: TripStage::Away,
                day: 0,
                event: None,
                noted: None,
                set_off: None,
            },
        );
        agents[passenger].room = elsewhere;
        agents[passenger].target = elsewhere;
        agents[passenger].act = Wait;
        let err = Sim::restore(state, agents)
            .err()
            .expect("restore must refuse");
        assert!(err.contains("air trip"), "{err}");
    }

    #[test]
    fn scheduled_weather_and_rare_incident_keep_distinct_outcomes() {
        for (seed, until, expected, cargo) in [
            (42, DISPATCH + 50, AirDisruption::None, (3, 1)),
            (16, RETRY + 50, AirDisruption::None, (3, 1)),
            (0, RETRY + 50, AirDisruption::Delayed, (0, 0)),
            (2, RETRY + 50, AirDisruption::Diverted, (0, 4)),
            // This approach has the rare draw but is diverted by weather first.
            (36105, RETRY + 50, AirDisruption::Diverted, (0, 4)),
            (206, DISPATCH + 50, AirDisruption::Incident, (0, 0)),
        ] {
            let mut sim = Sim::new(seed, VILLAGE);
            sim.advance(until);
            let (flight, _) = sim.air_service().unwrap();
            assert_eq!(flight.disruption(), expected, "seed {seed}");
            assert_eq!((flight.unloaded, flight.returned), cargo, "seed {seed}");
        }
    }

    #[test]
    fn scheduled_freight_reaches_the_shelf_and_returns_the_excess() {
        let mut sim = Sim::new(42, VILLAGE);
        sim.advance(DISPATCH + 11);
        let (flight, stock) = sim.air_service().unwrap();
        assert_eq!(flight.dispatched, Some(DISPATCH));
        assert!(!flight.held);
        assert_eq!(stock, 0);
        sim.advance(DISPATCH + 12);
        let (flight, stock) = sim.air_service().unwrap();
        assert_eq!(stock, 3);
        assert_eq!(flight.unloaded, stock);
        assert_eq!(flight.returned, 0);
        sim.advance(DISPATCH + 50);
        assert_eq!(
            sim.air_service().unwrap().0.returned,
            AirService::LOAD - stock
        );
        sim.advance(2 * DAY + DISPATCH + 50);
        let (flight, stock_after_hold) = sim.air_service().unwrap();
        assert!(flight.held);
        assert_eq!(flight.dispatched, Some(2 * DAY + DISPATCH));
        assert_eq!((flight.unloaded, flight.returned), (0, 0));
        assert_eq!(stock_after_hold, stock);
    }
}
