//! Simulation entry point and deterministic batch scheduler.
mod access;
mod actions;
mod affairs;
mod availability;
mod birthday;
mod births;
pub const HALL_YARD: &str = "reach-hall-yard";
/// Standing tables, on the two sides of the yard's central approach.
pub const HALL_YARD_TABLES: [[f64; 2]; 5] =
    [[-12., 8.], [12., 8.], [-12., -3.], [12., -3.], [-12., 19.]];
pub const HALL_YARD_OFFSETS: [[f64; 2]; 4] = [[-3.3, 0.], [0., -3.3], [3.3, 0.], [0., 3.3]];
pub const HALL_YARD_PLACES: usize = HALL_YARD_TABLES.len() * HALL_YARD_OFFSETS.len();

pub fn hall_yard_downtime(act: Act) -> bool {
    matches!(act, Act::Personal | Act::Talk | Act::Rest | Act::Eat)
}

pub use births::FamilyPlanning;
mod boat_assist;
mod bootstrap;
mod cart_assembly;
mod construction;
pub mod swimming;
pub mod angling;
pub use construction::{BuildStage, CONSTRUCTION_START, ConstructionView};
pub mod causes;
pub use cart_assembly::{COMMISSION_NAME, CartFreight};
pub use causes::{Causal, Cause, Lookup, Why};
pub use house_water::{BUTT_FULL, PAIL};
pub use supply::ParcelView;
mod chores;
mod clinic;
pub mod community;
mod conditions;
mod content;
mod decide;
pub mod dialogue;
pub use dialogue::Line;
mod duties;
pub mod ecology;
mod economy;
pub use economy::BAY_MARKET_HOURS;
pub mod crossings;
mod errands;
mod events;
mod fabric;
mod family;
pub mod ferry_parts;
pub mod flash_flood;
mod forecast;
mod freshness;
pub use freshness::{LarderFreshness, Lot};
pub mod plate;
pub use plate::{Batch, Cooking, Plate, PlateStory};
pub mod geography;
pub mod greenhouse;
mod harbor_help;
mod harbor_news;
pub mod history;
mod home_rooms;
mod house_water;
mod households;
mod housing_pressure;
pub use home_rooms::{HomeRoom, RoomUse};
pub mod icon_power;
pub mod inquiry;
mod invariants;
mod inventory;
pub mod carried;
pub mod meetup;
pub mod kitchen;
pub mod stove;
pub mod last_bowl;
mod knowledge;
mod layout;
mod lost_found;
pub mod narrative;
mod neighbourly;
mod objects;
mod outposts;
mod pastimes;
mod persistence;
mod pockets;
mod population;
mod potluck;
pub use potluck::{SharedFavorite, YardAftermath};
mod carving;
pub mod power;
mod production;
pub mod pursuits;
mod reservation;
mod romance;
mod room_move;
mod second_trade;
mod sites;
mod skills;
mod sky;
mod social;
mod state;
pub mod stories;
mod storm_damage;
mod storm_rebuild;
pub use storm_rebuild::{RAFTER_KG, storm_chore};
mod storm_lodging;
pub mod storms;
mod supply;
pub use supply::{
    FreightDrop, FreightRoute, FreightTruck, MissedFreight, RoadRecovery, SaltCounter, StoreStack,
};
mod air_service;
mod building_care;
pub mod exercise;
pub mod field_game;
mod gutter;
pub mod inn;
mod surge;
pub mod cups;
pub mod table_game;
pub mod target_range;
pub mod thanks;
mod things;
mod tides;
mod tool_checkout;
mod tool_lesson;
pub mod tourists;
mod transport;
pub mod trends;
mod visits;
pub mod welcome;
pub mod whisper;
pub use air_service::{AirDisruption, AirService, AirTrip, TripStage};
mod road_rides;
mod voyage;
pub use road_rides::{
    FuelStop, REFUEL_MINUTES, RidePhase, RiderPose, RoadRide, RoadRideFill, RoadRideKind, fuel_stop,
};
mod walk;
mod wardrobe;
pub use wardrobe::{
    OUTFITTER, RAIL_OUTERWEAR, RAINCOAT, UMBRELLA, garment_past_mending, garment_worn, misfit,
    shelter,
};
pub mod thermal;
pub mod wash_house;
pub mod wastewater;
mod weather;
mod wind;
mod workshop;


pub use access::{Access, Blocked, Entry, Mode, RouteStats};
pub use availability::{Availability, BEER_HALL, ServiceReason};
pub use birthday::BirthdayTable;
pub use carving::PIECES as CARVING_PIECES;
pub use clinic::{CLINIC_WAITING_PLACES, ClinicRole, ClinicStatus};
pub use conditions::{
    AIR_HEIGHTS, AirConditions, Precip, SNOW_SAMPLE_MINUTES, Visibility, cloud_base,
};
pub use content::*;
pub use events::{Aid, ChoreStage, Event, Outcome, Over, Payload, RepairStage, Supply};
pub use forecast::Forecast;
pub use history::{DayRecord, History, Mark, Moment, PlaceMemory};
pub use invariants::{Invariant, Violation};
pub use inventory::ItemStack;
use layout::Index;
pub use lost_found::{FindEnd, FindMoment, FindStage, LostFind};
pub use neighbourly::NEIGHBOURLY_CALL;
pub use objects::{HANDS, ObjectAct, WORK_KIT};
pub use pastimes::PastimeShadow;
pub use pockets::{PackSize, PocketMount};
pub use second_trade::{SecondTrade, WornGear};
pub use sites::{Site, SiteId, regional_minutes};
pub use skills::*;
pub use sky::{Daylight, Light, MoonPhase};
pub use state::*;
pub use surge::{
    ApronStatus, GangwayDispatch, GangwayDispatchOffer, RepairChoice, RepairMeetingView,
    SurgeIncident, SurgeStep,
};
pub use things::{
    FaultKind, FieldTrip, Loan, Owner, Place, Placed, SledgeRefit, ThingKind, ThingRecord,
};
pub use tides::{SeaState, TideState, tide_height};
pub use tool_lesson::{ToolLesson, ToolLessonSession};
pub use transport::{Closure, Gear, SHUTTLE_TIMES, ServiceRole, ServiceVehicle, TransportNote};
pub use visits::VisitMoment;
pub use voyage::{Catch, Stage as VoyageStage, Voyage};
pub use walk::RoadPatchView;
pub use walk::{
    Crossing, CrossingLine, HOME_ISLAND, Leg, OpenGroundMiss, OpenGroundTally, Position, Street,
    Surface, TrailSummary, Waypoint, WorldPos,
};

use Act::*;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// The curated village: every authored resident, including the only four
/// Icons in the starting roster. Tests and fixtures pin behaviour to this
/// roster; their resident indices, minutes and run times were written for it.
pub const VILLAGE: usize = layout::AUTHORED_RESIDENT_COUNT;
/// The default playable roster: the curated village plus two seeded civilians
/// per curated resident. The CLI, doctor, inspector and preview app start here.
pub const ISLAND: usize = VILLAGE * 3;
/// Smallest batch of due residents whose scoring `Sim::advance` fans out to
/// rayon when `Sim::parallel` is set; smaller batches are scored on the
/// calling thread, because tiny batches often cost more to dispatch than to
/// score (see `docs/decisions/0001-kernel.md`). Commit order is the same on
/// both paths. Tunable: 16 is a starting guess and has not been measured on
/// target hardware.
pub const MIN_PARALLEL_BATCH: usize = 16;
pub type Minute = u64;
pub type Id = usize;
pub fn draw(seed: u64, id: Id, t: Minute) -> u64 {
    let mut x = seed ^ (id as u64).wrapping_mul(0x9e3779b97f4a7c15) ^ t.rotate_left(23);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    x ^ (x >> 31)
}
#[derive(Default, Clone, Serialize, Deserialize, Debug)]
pub struct Clock {
    pub now: Minute,
    #[serde(skip)]
    pub queue: BTreeSet<(Minute, Id)>,
}
impl Clock {
    pub fn schedule(&mut self, time: Minute, id: Id) {
        assert!(time > self.now && self.queue.insert((time, id)))
    }
    /// Take the residents due together, in ID order. If none are due before
    /// `end`, move the clock there and return an empty batch.
    pub fn next_batch(&mut self, end: Minute) -> Vec<Id> {
        assert!(end >= self.now);
        let mut due = vec![];
        if let Some(&(t, _)) = self.queue.first().filter(|x| x.0 <= end) {
            self.now = t;
            while self.queue.first().is_some_and(|x| x.0 == t) {
                due.push(self.queue.pop_first().unwrap().1)
            }
        } else {
            self.now = end
        }
        due
    }
}
pub struct Sim {
    s: State,
    thermal: thermal::Zones,
    drainage: std::sync::Arc<geography::Drainage>,
    /// Regional roads derived from relief; rebuilt on restore, never saved.
    network: std::sync::Arc<geography::network::RoadNetwork>,
    clinic_nurse: Option<Id>,
    swim_venue: Option<(Id, swimming::SwimSpot)>,
    angle_venue: Option<(Id, Vec<angling::Spot>)>,
    /// Whose rod the observer holds (`angling.rs`). Never saved.
    rod_hand: Option<Id>,
    /// Whose throws at the target range the observer has taken. Never saved.
    range_hand: Option<Id>,
    /// Whose dice cup the observer has taken (`cups.rs`). Never saved.
    cup_hand: Option<Id>,
    cups_venue: Option<Id>,
    /// The observer lends every resident a steadier hand (`pursuits.rs`).
    /// A choice of the one watching, never saved.
    steady: bool,
    /// Whose spoon at a stove the observer has taken (`stove.rs`), and the
    /// step of their pot that is waiting on the observer. Never saved.
    stove_hand: Option<Id>,
    stove_wait: Option<stove::Wait>,
    service_line: Option<transport::Line>,
    surge_site: Option<surge::SurgeSite>,
    table_venue: Option<Id>,
    field_venue: Option<Id>,
    range_venue: Option<Id>,
    trade_sites: Vec<second_trade::TradeSite>,
    wildlife_habitats: std::sync::OnceLock<Vec<ecology::Habitat>>,
    /// Street sections a drawn stream crosses; derived from the ground, never saved.
    flood_sites: std::sync::OnceLock<Vec<flash_flood::FloodSite>>,
    /// Crossings fitted to the corridor's streams; derived, never saved.
    built_crossings: std::sync::OnceLock<Vec<crossings::BuiltCrossing>>,
    fetch: Vec<Option<[u32; 8]>>,
    agents: Vec<Agent>,
    present: Vec<BTreeSet<Id>>,
    reserved: Vec<usize>,
    ferry_reserved: Vec<usize>,
    seats: Vec<usize>,
    /// The made objects, one entity each; `State::things` is their save form,
    /// brought up to date at the end of every `advance`.
    things: things::Things,
    /// What the daily audit found; see `invariants.rs`.
    violations: Vec<Violation>,
    pub parallel: bool,
    /// Whether a decision passes over a place the resident has no permitted
    /// route to (see `Sim::choose`). Always on; not saved. Only the test that
    /// measures what it saves turns it off, to count the failures without it.
    skip_unroutable: bool,
    pub eval_ns: u128,
    pub commit_ns: u128,
    /// Time spent processing completions (`finish`), not saved.
    pub finish_ns: u128,
    /// Time spent in the midnight daily systems, not saved.
    pub daily_ns: u128,
    /// Shape of the scoring batches, not saved: how much work could fan out.
    pub batches: BatchShape,
    /// What open ground meant to walking departures this run; not saved.
    open_ground_tally: OpenGroundTally,
}
/// How the due residents fell into scoring batches over a run. Benchmarks read
/// it to see whether parallel scoring has any headroom: only batches of at
/// least `MIN_PARALLEL_BATCH` can leave the calling thread.
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct BatchShape {
    /// Non-empty scoring batches.
    pub scored: u64,
    /// Residents scored across those batches.
    pub residents: u64,
    /// Batches at or above `MIN_PARALLEL_BATCH`, whatever `parallel` says.
    pub wide: u64,
    /// Residents in those wide batches.
    pub wide_residents: u64,
    /// The largest batch scored.
    pub largest: usize,
}
impl BatchShape {
    fn record(&mut self, len: usize) {
        if len == 0 {
            return;
        }
        self.scored += 1;
        self.residents += len as u64;
        if len >= MIN_PARALLEL_BATCH {
            self.wide += 1;
            self.wide_residents += len as u64;
        }
        self.largest = self.largest.max(len);
    }
}
impl Sim {
    pub fn state(&self) -> &State {
        &self.s
    }

    pub fn occupants(&self, room: Id) -> &BTreeSet<Id> {
        &self.present[room]
    }

    pub fn inbound(&self) -> &[usize] {
        &self.reserved
    }

    pub fn occupied_seats(&self) -> &[usize] {
        &self.seats
    }

    pub fn roads(&self) -> &std::sync::Arc<geography::network::RoadNetwork> {
        &self.network
    }

    pub fn drainage(&self) -> &std::sync::Arc<geography::Drainage> {
        &self.drainage
    }

    /// Residents eligible for new activity, in stable ID order.
    pub fn active_residents(&self) -> impl Iterator<Item = &Person> {
        self.s.data.active_residents()
    }

    /// Resolve a resident for new activity. History can look up the ID in
    /// the full content roster independently of this query.
    pub fn active_resident(&self, i: Id) -> Option<&Person> {
        self.s.data.people.get(i).filter(|p| p.is_active())
    }

    pub fn get(&self, i: Id) -> &Agent {
        &self.agents[i]
    }
    fn edit(&mut self, i: Id) -> &mut Agent {
        &mut self.agents[i]
    }
    pub fn advance(&mut self, end: u64) {
        let first_day = self.s.clock.now / 1440;
        if self.s.clock.now == 0 && end > 0 {
            self.update_surge();
            self.refresh_thermal();
        }
        while self.s.clock.now < end {
            let previous = self.s.clock.now;
            let previous_day = previous / 1440;
            // Stop at midnight even when no resident is due. Daily loans,
            // supplies, and events must agree whether the caller advances a
            // minute at a time or asks for a whole day.
            let midnight = (previous_day + 1) * 1440;
            let surge_tick = self.next_surge_tick();
            let stall = self.next_truck_stall();
            let crop_tick = self.crop_deadline();
            let air_tick = self.air_service_deadline();
            let larder_tick = (previous / 60 + 1) * 60;
            let deadline = end
                .min(self.thermal_deadline())
                .min(larder_tick)
                .min(self.laundry_deadline())
                .min(midnight)
                .min(surge_tick)
                .min(stall)
                .min(self.power_deadline())
                .min(self.wastewater_deadline())
                .min(self.storm_strike_deadline())
                .min(self.flash_flood_deadline())
                .min(crop_tick)
                .min(air_tick)
                .min(self.tourist_deadline());
            let batch = self.s.clock.next_batch(
                deadline
                    .min(self.table_deadline())
                    .min(self.field_deadline())
                    .min(self.range_deadline())
                    .min(self.cups_deadline())
                    .min(self.stove_deadline()),
            );
            self.settle_laundry(previous);
            let dock_load = self.settle_icons(previous);
            self.settle_refrigeration(previous);
            if self.s.clock.now == air_tick {
                self.run_air_service();
            }
            if self
                .s
                .tourists
                .due
                .is_some_and(|due| self.s.clock.now >= due.at)
            {
                self.land_tourists();
            }
            if self.s.clock.now == crop_tick {
                self.update_crops();
            }
            self.storm_strike();
            self.update_flash_flood();
            self.update_table_game();
            self.update_field_game();
            self.update_range();
            self.update_cups();
            self.update_stove();
            self.expire_lost_thanks();
            self.inquiry_deadline();
            for day in previous_day..self.s.clock.now / 1440 {
                let t = std::time::Instant::now();
                self.weather_streets(day);
                self.weather_fixtures(day);
                self.weather_gutter(day);
                self.collect_wash_rain(day);
                self.rain_into_butts(day);
                self.storm_day(day + 1);
                self.refresh_supplies(day + 1);
                self.settle_cookout_draw(day + 1);
                self.settle_skills();
                self.chase_loans();
                self.write_orders();
                self.community_day(day + 1);
                self.ecology_day(day + 1);
                self.second_trade_day(day + 1);
                let book = true;
                if book {
                    self.plan_tourists(day + 1);
                }
                self.daily_ns += t.elapsed().as_nanos();
            }
            if self.s.clock.now == larder_tick {
                self.age_larders();
            }
            if self.s.clock.now == surge_tick {
                self.update_surge();
            }
            if self.s.clock.now == stall {
                self.stall_truck();
            }
            if batch.is_empty() {
                self.settle_power(previous, dock_load);
                self.settle_wastewater();
                // Nobody was due: the clock reached a deadline between resident turns.
                continue;
            }
            let mut batch = batch;
            batch.retain(|&i| !self.continue_dependent_child(i));
            let t = std::time::Instant::now();
            // This minute's completed work and released seats need to be
            // visible before anyone chooses a new plan.
            for &i in &batch {
                self.expire_ridge_date(i);
                self.finish(i);
                self.finish_clinic(i);
                self.notice_gutter(i);
                self.notice_leak(i);
            }
            self.settle_power(previous, dock_load);
            self.settle_wastewater();
            batch.retain(|&i| self.get(i).end == self.s.clock.now && !self.continue_swim(i));
            batch.retain(|&i| self.get(i).end == self.s.clock.now && !self.continue_angling(i));
            batch.retain(|&i| self.get(i).end == self.s.clock.now && !self.continue_road_patch(i));
            // A traveler away on the mainland is held here before any other
            // system can hand them work or company on the island.
            batch.retain(|&i| self.get(i).end == self.s.clock.now && !self.continue_air_trip(i));
            batch.retain(|&i| !self.continue_gangway_dispatch(i));
            for &i in &batch {
                if self.get(i).started_talk {
                    self.invite_on_errand(i);
                }
            }
            self.update_visits();
            self.update_welcomes();
            self.update_whispers();
            self.update_carries();
            self.update_creels();
            self.update_meetups();
            self.update_trends();
            self.update_potluck();
            self.update_birthday();
            // A shared activity can start another resident's next action.
            // Their old wake-up must not replace that action or its reservation.
            batch.retain(|&i| self.get(i).end == self.s.clock.now && !self.continue_transport(i));
            batch.retain(|&i| self.get(i).end == self.s.clock.now);
            batch.retain(|&i| {
                self.get(i).end == self.s.clock.now && !self.continue_roadside_care(i)
            });
            batch.retain(|&i| {
                self.get(i).end == self.s.clock.now && !self.continue_road_responder(i)
            });
            batch.retain(|&i| self.get(i).end == self.s.clock.now && !self.continue_freight(i));
            batch.retain(|&i| self.get(i).end == self.s.clock.now);
            // Let the strip crew respond once travel and service commitments
            // have settled, before routine work can claim their next turn.
            batch.retain(|&i| !self.continue_air_response(i));
            batch.retain(|&i| !self.work_parcel_round(i));
            batch.retain(|&i| !self.continue_boat_assist(i));
            if self.s.potluck.gathering.is_some() {
                batch.retain(|&i| !self.keep_potluck(i));
            }
            batch.retain(|&i| !self.keep_birthday(i));
            if !self.s.potluck.favors.is_empty() {
                batch.retain(|&i| !self.return_potluck_favor(i));
            }
            if self.s.potluck.follow_up_due() {
                batch.retain(|&i| !self.follow_cookout(i));
            }
            batch.retain(|&i| !self.work_surge(i));
            batch.retain(|&i| !self.continue_clinic(i));
            batch.retain(|&i| !self.continue_power_repair(i));
            batch
                .retain(|&i| self.get(i).end == self.s.clock.now && !self.continue_range_repair(i));
            batch.retain(|&i| !self.continue_wastewater_repair(i));
            batch.retain(|&i| !self.continue_ferry_repair(i));
            batch.retain(|&i| !self.consider_room_move(i));
            batch.retain(|&i| !self.continue_crowd_wait(i));
            batch.retain(|&i| !self.continue_counter_wait(i));
            batch.retain(|&i| !self.continue_tourist(i));
            batch.retain(|&i| !self.continue_exile(i));
            batch.retain(|&i| !self.staff_inn(i));
            batch.retain(|&i| !self.continue_inn(i));
            batch.retain(|&i| !self.continue_family_care(i));
            self.finish_ns += t.elapsed().as_nanos();
            let t = std::time::Instant::now();
            batch.retain(|&i| !self.continue_icon_charge(i));
            self.batches.record(batch.len());
            // Choices all read the same world here. Searching for options can
            // run in parallel because no choice has reserved anything yet.
            let evaluate = |&i: &Id| {
                let mut changed_trip = None;
                let choice = self.choose_with_bulletin_comparison(i, &mut changed_trip);
                (choice, changed_trip)
            };
            let plans: Vec<_> = if self.parallel && batch.len() >= MIN_PARALLEL_BATCH {
                batch.par_iter().map(evaluate).collect()
            } else {
                batch.iter().map(evaluate).collect()
            };
            self.eval_ns += t.elapsed().as_nanos();
            let t = std::time::Instant::now();
            // Start plans in the same resident order with any worker count.
            // If two people chose the last seat, the first can take it and
            // the second must recheck. See the parallel_batch parity tests.
            for (i, ((plan, trace, weighed, gave_way), changed_trip)) in
                batch.into_iter().zip(plans)
            {
                self.edit(i).plan = None;
                // A scenario's assignment stands in for the resident's own
                // choice; the default world never makes one.
                if let Some(plan) = self.take_assignment(i) {
                    self.run_plan(i, plan);
                    continue;
                }
                if let Some(skipped) = plan.why.as_ref().and_then(|why| why.passed_over_route)
                    && self.s.ferry_launch.stopped()
                    && !self.bay_gangway_closed()
                {
                    let here = self.get(i).room;
                    if self
                        .s
                        .data
                        .route_for(i, here, skipped)
                        .is_some_and(|path| self.launch_blocks_route(here, &path))
                    {
                        self.note_ferry_detour(i, skipped, plan.to);
                    }
                }
                if let Some(skipped) = plan.why.as_ref().and_then(|why| why.passed_over_route)
                    && self.bay_gangway_closed()
                {
                    let here = self.get(i).room;
                    if self.gangway_blocks_shift(i, skipped) {
                        self.note_delayed_ferry_work(i, plan.to);
                    } else if self
                        .s
                        .data
                        .route_for(i, here, skipped)
                        .is_some_and(|path| self.gangway_blocks_route(here, &path))
                    {
                        let d = &self.s.data;
                        self.note_gangway_detour(i, format!(
                            "{} leaves the trip to {} for later and heads for {} because the ferry gangway is broken.",
                            d.people[i].name, d.rooms[skipped].name, d.rooms[plan.to].name,
                        ));
                    }
                }
                if !trace.is_empty() {
                    self.s.stats.decisions += 1;
                    let now = self.s.clock.now;
                    let a = self.edit(i);
                    a.scores = trace;
                    a.weighed = weighed;
                    a.decided = now;
                    a.gave_way = gave_way;
                    self.intend(i, &plan);
                    let causes = self.reason(i, &plan);
                    let decision = self.log_caused(
                        i,
                        "utility",
                        "choose",
                        plan.peer,
                        format!("{:?} -> {} | {}", plan.act, plan.to, self.get(i).scores),
                        Payload::Decision(plan.clone()),
                        causes,
                    );
                    if let Some(earlier) = changed_trip {
                        let evidence = self.get(i).bulletin_event;
                        self.edit(i).corrected_wind_slip = None;
                        self.log(
                            i,
                            "weather",
                            "bulletin changed trip",
                            None,
                            "The published bulletin changed the destination.".into(),
                            Payload::BulletinChangedTrip {
                                earlier,
                                destination: plan.to,
                            },
                            vec![evidence, decision],
                        );
                    }
                    if let Some(GaveWay {
                        act: instead,
                        to: room,
                        wind_kmh,
                        limit,
                    }) = gave_way
                    {
                        let d = &self.s.data;
                        let detail = format!(
                            "bulletin gives {wind_kmh} km/h against the ferry's {limit}: {:?} at {} gives way to {:?} at {}",
                            instead, d.rooms[room].name, plan.act, d.rooms[plan.to].name
                        );
                        self.s.stats.heeded += 1;
                        self.log(
                            i,
                            "weather",
                            "heed",
                            None,
                            detail,
                            Payload::Heed {
                                instead,
                                wind_kmh,
                                limit,
                            },
                            vec![],
                        );
                    }
                }
                self.run_plan(i, plan)
            }
            self.commit_ns += t.elapsed().as_nanos();
        }
        self.sync_things();
        // Once per simulated day, in debug builds, the world audits itself.
        if cfg!(debug_assertions) && self.s.clock.now / 1440 > first_day {
            self.audit_day();
        }
    }
}
