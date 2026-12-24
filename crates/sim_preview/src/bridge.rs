//! The simulation thread owns the island. Preview sends requests and reads
//! snapshots; it never changes resident decisions or reserves seats itself.

pub(crate) mod crossings;
pub(crate) mod island_life;

use bevy::prelude::Resource;
use sim_core::{Act, Agent, Content, Event, Id, Sim, VILLAGE};
use std::{
    collections::BTreeSet,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, SyncSender},
    },
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActivityGoal {
    ChangeFrom(Act),
    LeaveThenReturn(Act),
    Start(Act),
}

impl ActivityGoal {
    pub fn next(current: Act, target: Act) -> Self {
        if current == target {
            Self::LeaveThenReturn(target)
        } else {
            Self::Start(target)
        }
    }

    fn observe(&mut self, current: Act) -> bool {
        match *self {
            Self::ChangeFrom(from) => current != from,
            Self::Start(target) => current == target,
            Self::LeaveThenReturn(target) => {
                if current != target {
                    *self = Self::Start(target);
                }
                false
            }
        }
    }
}

/// A fish or a turn waits on the observer's hand.
fn hand_waiting(sim: &Sim) -> bool {
    sim.rod_waiting().is_some()
        || sim.range_waiting().is_some()
        || sim.stove_waiting().is_some()
        || sim.cups_waiting().is_some()
}

/// Keep the resident fixed even if the camera moves.
/// A completed watch stays on the paused frame until playback resumes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActivityWatch {
    pub resident: Id,
    pub goal: ActivityGoal,
    pub deadline: u64,
}

impl ActivityWatch {
    fn finished(&mut self, sim: &Sim) -> bool {
        sim.state().data.people.get(self.resident).is_none_or(|p| !p.is_active())
            || self.goal.observe(sim.get(self.resident).act)
            || sim.state().clock.now >= self.deadline
    }
}

/// A suggestion can sit for hours before a resident is free. Once the
/// actual errand begins, let the player see the approach. Each new entry
/// holds the scene, even if it is just a refusal or a missed connection.
#[derive(Clone, Copy)]
struct WhisperWatch {
    serial: u32,
    seen: usize,
    skip_walk: bool,
}

impl WhisperWatch {
    fn speed(self, sim: &Sim) -> u32 {
        let Self { serial, seen, skip_walk } = self;
        let Some(t) = sim.whispers().iter().find(|t| t.serial == serial) else {
            return 0;
        };
        if !t.open || t.steps.len() != seen {
            0
        } else if !skip_walk && sim.get(t.who).plan.as_ref().is_some_and(|p| p.is_whisper()) {
            100
        } else {
            3000
        }
    }
}

pub enum Cmd {
    Rate(u32),
    /// Run at Max up to an absolute island minute, then pause.
    RunUntil(u64),
    WatchActivity(ActivityWatch),
    Step,
    DispatchGangway(u64),
    /// Whisper to a resident a thought of another (`sim_core::whisper`).
    Whisper(Id, sim_core::whisper::Nudge, Id, bool),
    /// Only run past steps the player has actually seen.
    NextWhisper(u32, usize),
    EndWhisper(u32),
    SkipWalk(u32),
    /// Something the observer does with a rod (`sim_core::angling`).
    Rod(RodCmd),
    /// Something the observer does at the target range
    /// (`sim_core::target_range`).
    Range(RangeCmd),
    /// Something the observer does at a stove (`sim_core::stove`).
    Stove(StoveCmd),
    /// Something the observer does at the dice cups (`sim_core::cups`).
    Cups(CupsCmd),
    JoinTable([u64; 2]),
    Square(sim_core::table_game::TableGame, usize),
    LeaveTable,
    /// Lend every resident a steadier hand, or stop
    /// (`Sim::set_steady_hand`).
    Steady(bool),
    /// Find someone at this pursuit: at once if anyone is at it, otherwise
    /// by running the island flat out until someone starts.
    Seek(sim_core::pursuits::Pursuit),
    Select(Id),
    /// Publish this resident's own days in `Frame::tales`.
    Life(Id),
}
/// The observer's dealings with someone's fishing rod.
#[derive(Clone, Copy, Debug)]
pub enum RodCmd {
    /// Put the thought of fishing in a resident's head.
    Suggest(Id),
    /// Take the rod of a resident who is fishing.
    Take(Id),
    /// Hand it back.
    Drop(Id),
    /// What the observer's hand did at a bite or with a fish on.
    Play(Id, sim_core::angling::Play),
    Recast(Id, sim_core::angling::Bait),
    /// Run the island flat out until the float goes under.
    Skip,
}

/// The observer's dealings with a round at the target range.
#[derive(Clone, Copy, Debug)]
pub enum RangeCmd {
    /// Take this player's throws.
    Take(Id),
    /// Step back.
    Drop,
    /// Where the observer's three throws landed.
    Play(Id, [sim_core::target_range::Mark; 3]),
    /// Run the island flat out until it is their turn.
    Skip,
}

/// The observer's dealings with a game of dice cups.
#[derive(Clone, Copy, Debug)]
pub enum CupsCmd {
    /// Take this player's cup.
    Take(Id),
    /// Step back.
    Drop,
    /// The observer's bid or call.
    Play(Id, sim_core::cups::Move),
    /// Run the island flat out until it is their turn.
    Skip,
}

/// The dice cups as the selected resident and the observer see them.
#[derive(Default)]
pub struct CupsView {
    /// Whose cup the observer has taken.
    pub(crate) hand: Option<Id>,
    /// Their turn waits on the observer.
    pub(crate) waiting: bool,
    /// The game on the table, if there is one.
    pub(crate) game: Option<sim_core::cups::CupsGame>,
    /// What the selected resident makes of the bid in front of them.
    pub(crate) read: Option<sim_core::cups::Read>,
    pub(crate) nerve: u32,
    pub(crate) log: sim_core::cups::CupsLog,
    /// Why the last command was refused, and for whom.
    pub(crate) note: Option<(Id, String)>,
    /// The island is running flat out to their turn.
    pub(crate) skipping: bool,
}

/// The observer's dealings with a pot on a stove.
#[derive(Clone, Copy, Debug)]
pub enum StoveCmd {
    /// Take this cook's spoon.
    Take(Id),
    /// Step back.
    Drop,
    /// How the observer's seasoning or minding went, 0 to 3.
    Play(Id, u8),
    /// What the observer would have the cook make: another dish off the
    /// menu, or `None` to stay with the one that is on.
    Choose(Id, Option<Id>),
    /// Run the island flat out until the next step comes.
    Skip,
}

/// The pot the selected resident is standing over.
#[derive(Clone, Debug)]
pub struct StovePot {
    pub(crate) serial: u32,
    pub(crate) dish: String,
    pub(crate) place: String,
    pub(crate) fire: sim_core::stove::Fire,
    pub(crate) on: u64,
    pub(crate) bowls: usize,
    pub(crate) marks: Vec<u8>,
}

/// A stove as the selected resident and the observer see it.
#[derive(Default)]
pub struct StoveView {
    /// Whose spoon the observer has taken.
    pub(crate) hand: Option<Id>,
    /// The step that waits on the observer.
    pub(crate) waiting: Option<usize>,
    pub(crate) pot: Option<StovePot>,
    /// What else the cook could make, while that is still open.
    pub(crate) menu: Vec<sim_core::stove::Choice>,
    /// The selected resident's newest dish and how it came out.
    pub(crate) last: Option<(String, sim_core::stove::Taste)>,
    pub(crate) skill: u32,
    pub(crate) log: sim_core::stove::CookLog,
    /// Why the last stove command was refused, and for whom.
    pub(crate) note: Option<(Id, String)>,
    /// The island is running flat out to the next step.
    pub(crate) skipping: bool,
}

/// The target range as the selected resident and the observer see it.
#[derive(Default)]
pub struct RangeView {
    /// Whose throws the observer has taken.
    pub(crate) hand: Option<Id>,
    /// Their turn waits on the observer.
    pub(crate) waiting: bool,
    /// Who throws next.
    pub(crate) turn: Option<Id>,
    /// How widely the selected resident's throws scatter today, in cm.
    pub(crate) spread: f32,
    pub(crate) log: sim_core::target_range::RangeLog,
    pub(crate) wind_kmh: u64,
    /// Why the last range command was refused, and for whom.
    pub(crate) note: Option<(Id, String)>,
    /// The island is running flat out to their turn.
    pub(crate) skipping: bool,
}

/// The search for someone at a pursuit, while the island runs to find one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seek {
    pub pursuit: sim_core::pursuits::Pursuit,
    pub since: u64,
    pub deadline: u64,
}

/// How long a search runs before it gives up.
pub const SEEK_DAYS: u64 = 3;

/// Rod fishing as the selected resident and the observer see it.
#[derive(Default)]
pub struct FishingView {
    /// How long a float usually sits, and why.
    pub(crate) water: sim_core::angling::Water,
    /// Whose rod the observer holds.
    pub(crate) hand: Option<Id>,
    /// Why the selected resident could not go fishing now.
    pub(crate) bar: Option<String>,
    /// The thought of fishing is in the selected resident's head.
    pub(crate) urged: bool,
    pub(crate) log: sim_core::angling::RodLog,
    pub(crate) creel: Vec<sim_core::angling::Fish>,
    /// Why the last rod command was refused, and for whom.
    pub(crate) note: Option<(Id, String)>,
    /// Dark enough that the bank fishes by lantern.
    pub(crate) lantern: bool,
    /// The island is running flat out to the next bite.
    pub(crate) skipping: bool,
}

pub struct Pose {
    pub angling: Option<sim_core::angling::Angling>,
    pub icon_charge_caption: Option<&'static str>,
    pub swim: Option<sim_core::swimming::Swim>,
    pub road_patch: Option<sim_core::RoadPatchView>,
    pub clinic: Option<sim_core::ClinicRole>,
    /// Where this resident is on a shuttle trip. Away means off the island.
    pub air_trip: Option<sim_core::TripStage>,
    pub roadside_position: Option<[f64; 3]>,
    pub wildwatch: Option<usize>,
    pub follows_sighting: bool,
    pub exercise: Option<sim_core::exercise::Exercise>,
    pub hunt: Option<sim_core::ecology::HuntStage>,
    pub seat: Option<usize>,
    pub warming_up: bool,
    pub springs_soak: bool,
    pub hall_chair: Option<usize>,
    pub hall_warming: bool,
    pub stove_rest: bool,
    pub storm_lodging: Option<sim_core::StormLodging>,
    pub counter_joined: Option<sim_core::Minute>,
    pub ferry_lookout_waiting: bool,
    /// Where Preview draws this standing resident. Actual seats and room
    /// capacity still belong to the simulation.
    pub spot: Option<(usize, bevy::prelude::Vec3)>,
    pub activity_spot: Option<crate::occupancy::ActivitySpot>,
    pub potluck_place: Option<usize>,
    pub visitor_story: Option<(Id, Id, usize)>,
    pub visitor_story_walk: Option<Id>,
    pub potluck_portions: usize,
    /// The first of the goods this guest is carrying to a cook's door to
    /// repay a cookout supper, and whether they are taking them home again.
    pub favor_basket: Option<(Id, bool)>,
    /// Who this resident is taking a bowl to (`sim_core::carried`), and
    /// whether the bowl is in their hands yet or still to be fetched.
    pub carrying_for: Option<(Id, bool)>,
    /// Whom this resident has agreed to meet (`sim_core::meetup`) and is
    /// now waiting for at the place (true) or walking to (false).
    pub meeting: Option<(Id, bool)>,
    /// The boat outing, read once from the kernel. Hull, labels and News
    /// all take "afloat" from here.
    pub voyage: Option<sim_core::Voyage>,
    pub room: Id,
    pub target: Id,
    pub dest: Id,
    pub decided: u64,
    pub act: Act,
    pub partner: Option<Id>,
    pub family_care: Option<Id>,
    pub visit_peer: Option<Id>,
    pub hobby: Option<Id>,
    pub chore: Option<Id>,
    /// The meal item the resident is eating right now, from the kernel's
    /// reserved serving (`packed`). Set for home and carried meals, not for a
    /// counter meal served at a dining-room seat.
    pub eating: Option<Id>,
    /// The portion being eaten and the pot it came from, while `eating`
    /// (`sim_core::plate`). Untraced portions say so.
    pub plate: Option<sim_core::Plate>,
    /// The duty the current shift is spent on, while the resident is at work.
    pub duty: Option<Id>,
    pub smokehouse_progress: Option<f32>,
    pub chisel_lesson: Option<ChiselLesson>,
    pub hand_object: Option<u32>,
    /// The drawn workplace tool in the resident's hands (`work_tools`), as an
    /// item position: the duty's own tool when they hold it.
    pub work_tool: Option<usize>,
    pub duty_tool_out: Option<(Id, Id)>,
    pub order: Option<sim_core::CarriedPart>,
    /// The work station this resident is working at (`workbenches`).
    pub bench: Option<crate::workbenches::Trade>,
    /// Material lifted into both arms, as a resource ordinal.
    pub load: Option<Id>,
    /// Staging rooms at either end of a drum delivery.
    pub cable_haul: Option<(Id, Id)>,
    /// Tools and packed meals in the resident's bag, from the kernel's own inventory.
    pub tools: usize,
    pub meals: usize,
    pub clothing: usize,
    pub umbrella_open: bool,
    /// Trinkets the resident holds (item ids with a count above zero), and
    /// how many postcards sent to them they keep.
    pub trinkets: Vec<usize>,
    pub cards: usize,
    /// Carrying someone else's postcard to its addressee.
    pub postcard: bool,
    pub start: u64,
    pub end: u64,
    pub path: Vec<Id>,
    /// The open-ground line the current walk takes instead of the route.
    pub crossing: Option<Id>,
}
#[derive(Clone, Copy)]
pub struct ChiselLesson {
    pub peer: Id,
    pub practice: bool,
    pub mentor: bool,
}
impl ChiselLesson {
    pub fn working(self) -> bool {
        self.mentor != self.practice
    }

    pub fn caption(self, data: &Content) -> String {
        let name = &data.people[self.peer].name;
        match (self.mentor, self.practice) {
            (true, false) => format!("Showing {name} how to shape basalt"),
            (false, false) => format!("Watching {name} shape basalt"),
            (true, true) => format!("Watching {name} shape the blank"),
            (false, true) => format!("Shaping a chisel blank with {name}"),
        }
    }
}

pub struct BayCargo {
    pub serial: u32,
    pub place: sim_core::Place,
    pub wet: bool,
    pub spare: bool,
    /// A visual variant only when this is still the exact authored placed
    /// object at the serial bootstrap assigned it. Replenished cargo that
    /// shares the generic `dock-crate` kind stays generic.
    pub model: BayCrateModel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BayCrateModel {
    Generic,
    Rope,
    Floats,
    Fittings,
}

fn bay_crate_model(data: &Content, serial: u32, kind: Id, name: &str) -> BayCrateModel {
    let Some(placed) = data
        .things
        .get(serial as usize)
        .filter(|placed| placed.kind == kind && placed.name == name)
    else {
        return BayCrateModel::Generic;
    };
    match placed.key.as_str() {
        "bay-rope-crate" => BayCrateModel::Rope,
        "bay-floats-crate" => BayCrateModel::Floats,
        "bay-fittings-crate" => BayCrateModel::Fittings,
        _ => BayCrateModel::Generic,
    }
}

#[derive(Default)]
pub struct ColdStore {
    pub stock: Vec<String>,
    /// Only batches whose counts agree with the live inventory.
    pub lots: Vec<(sim_core::Lot, u64)>,
}

impl ColdStore {
    pub(crate) fn read(s: &Sim, room: Id) -> Option<Self> {
        if !s.has_cold_store(room) {
            return None;
        }
        let state = s.state();
        let mut store = Self::default();
        if state.data.rooms[room].key == sim_core::power::CAFE {
            let counter = state.data.objects.iter().position(|o| o.key == "reach-main")?;
            store.stock.push(format!("{} café portions left", state.stock[counter]));
            return Some(store);
        }
        let larder = s.larder(room)?;
        for (item, good) in state.data.items.iter().enumerate() {
            let Some(life) = s.shelf_life(item) else { continue };
            let count = state.container_inventory[larder][item].count;
            if count == 0 {
                continue;
            }
            let spoiled = s.spoiled_in(larder, item);
            let fresh = count - spoiled;
            store.stock.push(format!("{} · {fresh} usable, {spoiled} spoiled", good.name));
            // Stock can change between reconciliations. Don't credit an
            // unidentified portion to a cook until the counts line up.
            let lots = state.larder_lots.get(&larder).into_iter().flatten()
                .filter(|lot| lot.item == item && lot.count > 0);
            if lots.clone().map(|lot| lot.count).sum::<usize>() == count {
                store.lots.extend(lots.map(|lot| (*lot, life.saturating_sub(lot.age_at(state.clock.now)))));
            }
        }
        store.lots.sort_by_key(|(lot, left)| (*left == 0, *left, lot.made));
        Some(store)
    }
}

/// What the observer may whisper to the selected resident, and what came
/// of every whisper the island still remembers.
#[derive(Default)]
pub struct WhisperView {
    pub(crate) watching: Option<u32>,
    pub(crate) choices: Vec<sim_core::whisper::Choice>,
    /// Why the selected resident cannot be whispered to just now.
    pub(crate) block: Option<String>,
    pub(crate) told: Vec<sim_core::whisper::Told>,
    /// Why the last whisper could not be made, and to whom.
    pub(crate) note: Option<(Id, String)>,
}

/// Plans residents have made to meet (`sim_core::meetup`).
#[derive(Default)]
pub struct PlansView {
    /// Where the selected resident's own plan stands, in one sentence, and
    /// who it is with.
    pub(crate) ahead: Option<(String, Id)>,
    /// The selected resident's latest plans, newest first.
    pub(crate) mine: Vec<sim_core::meetup::Met>,
    /// Every plan on the island still to be kept, soonest first: the hour,
    /// the place, the two and a sentence.
    pub(crate) soon: Vec<(u64, Id, Id, Id, String)>,
}

/// The pots on the communal tables (`sim_core::kitchen`), and what food has
/// to do with the selected resident.
#[derive(Default)]
pub struct KitchenView {
    /// By room: what is cooking or being eaten there, and the last pot
    /// finished today.
    pub(crate) tables: Vec<(Id, Vec<sim_core::kitchen::Card>)>,
    /// A sentence and the person it leads to.
    pub(crate) mine: Vec<(String, Option<Id>)>,
    /// Bowls the selected resident carried to someone, or was brought,
    /// newest first (`sim_core::carried`).
    pub(crate) runs: Vec<sim_core::carried::Run>,
}

pub struct Frame {
    pub(crate) whisper: WhisperView,
    pub(crate) fishing: FishingView,
    pub(crate) range: RangeView,
    pub(crate) stove: StoveView,
    pub(crate) cups: CupsView,
    /// Who is at each pursuit this minute.
    pub pursuits: Vec<(sim_core::pursuits::Pursuit, Vec<Id>)>,
    /// A search in progress.
    pub seek: Option<Seek>,
    /// The latest search that found someone: a serial, what, and who.
    pub found: Option<(u64, sim_core::pursuits::Pursuit, Id)>,
    /// The latest search gave up without finding anyone.
    pub seek_failed: Option<sim_core::pursuits::Pursuit>,
    /// The observer is lending every resident a steadier hand.
    pub steady: bool,
    pub(crate) kitchen: KitchenView,
    pub(crate) plans: PlansView,
    pub(crate) gangway_dispatch: Option<sim_core::GangwayDispatch>,
    pub(crate) dispatch_feedback: Option<(u64, &'static str)>,
    pub(crate) inn_beds: Vec<Option<(Id, Id)>>,
    /// One line per visitor on the island, for the inspector.
    pub(crate) tourists: std::collections::BTreeMap<Id, String>,
    pub(crate) construction: Option<sim_core::ConstructionView>,
    pub(crate) beds: Vec<crate::hydroponics::BedFrame>,
    pub(crate) island_life: island_life::IslandLife,
    /// Each open-ground line's walkers so far, by `Content::crossings` index.
    pub(crate) crossing_choices: Vec<crossings::Choices>,
    pub cold_stores: Vec<Option<ColdStore>>,
    /// Rooms in Reach homes, whose lamps hang off the Workshop feeder.
    pub home_circuit: Vec<bool>,
    pub room_heat: Vec<Option<sim_core::thermal::RoomHeat>>,
    /// Each Reach home hall's appliances as the sim reads them now.
    pub home_appliances: Vec<Option<Vec<sim_core::power::Reading>>>,
    pub ferry_launch: sim_core::ferry_parts::Launch,
    /// Suppers older residents shared with neighbours, and who came back.
    pub welcomes: Vec<sim_core::welcome::Welcome>,
    /// Who took up an island fashion, from whom, who passed and who folded
    /// theirs away (`sim_core::trends`).
    pub trends: Vec<sim_core::trends::Take>,
    pub reach_power: sim_core::power::Grid,
    pub wastewater: sim_core::wastewater::Branch,
    pub field_game: Option<sim_core::field_game::FieldGame>,
    pub range_visit: Option<sim_core::target_range::RangeVisit>,
    pub table_hand: Option<Id>,
    pub table_game: Option<sim_core::table_game::TableGame>,
    pub clinic: Option<sim_core::ClinicStatus>,
    pub meal_availability: Vec<(Id, sim_core::Availability)>,
    pub ferry_availability: Vec<(Id, sim_core::Availability)>,
    pub drainage: Arc<sim_core::geography::Drainage>,
    /// The corridor's crossings as the sim fitted them, and the fords
    /// (by street section) running too high to wade today.
    pub built_crossings: Vec<sim_core::crossings::BuiltCrossing>,
    pub high_fords: Vec<Id>,
    pub surfaces: Vec<sim_core::Surface>,
    pub seas: Vec<Option<sim_core::geography::Sea>>,
    pub weather: sim_core::Weather,
    pub(crate) snow: [f32; SNOW_LEVELS],
    pub(crate) air: [sim_core::AirConditions; sim_core::AIR_HEIGHTS.len()],
    pub gutter: Option<(usize, sim_core::Gutter)>,
    /// The followed house's door and roof in words, for its room panel.
    pub care: Option<(usize, Vec<(bool, String)>)>,
    /// Houses whose front-room roof a storm remnant stripped, with the
    /// house panel's line and the rebuild under way if the rafters snapped
    /// too, until a crew re-roofs them.
    pub stripped: Vec<(usize, String, Option<sim_core::Rebuild>)>,
    /// Houses a crew has put right after storm damage: the panel's history
    /// line, and whether the new boards still look fresh from the street.
    pub storm_mended: Vec<(usize, String, bool)>,
    pub meadow_hunt: Option<(Id, u32, &'static str)>,
    pub wildlife: Vec<(sim_core::ecology::Habitat, sim_core::ecology::Visibility)>,
    /// The depot's shared vehicles, parked or out on a shop's road.
    pub freight: Vec<sim_core::FreightTruck>,
    pub air_service: Option<(sim_core::AirService, usize)>,
    /// Shuttle travelers and where each is on their trip.
    pub air_trips: Vec<(Id, sim_core::AirTrip)>,
    pub parcels: Vec<sim_core::ParcelView>,
    pub road_beats: preview_story::incidents::RoadBeats,
    /// Each shop's road from the depot and who is serving it.
    pub road_rides: Vec<sim_core::RoadRide>,
    pub freight_routes: Vec<sim_core::FreightRoute>,
    pub salt_counter: Option<sim_core::SaltCounter>,
    pub missed_freight: Option<sim_core::MissedFreight>,
    /// Lantern Bay's shuttle, works van and care van, parked or on a run.
    pub services: Vec<sim_core::ServiceVehicle>,
    /// Recent missed, cut-short or delayed service trips, oldest first.
    pub transport_notes: Vec<sim_core::TransportNote>,
    pub transport_closure: Option<sim_core::Closure>,
    /// Whether Storm Cape Light's own shelf holds a signal lamp, so the tower
    /// is kept lit and ferries lose half the fog delay.
    pub light_lit: bool,
    /// The station room whose shelf keeps that lamp, if content has one.
    pub light_station: Option<Id>,
    /// Every cross-water ferry terminal with what fog adds to a crossing it
    /// starts now and what it would add with the light dark, in minutes:
    /// `(room, applied, unlit)`, read from the sim's own crossing rule.
    pub ferry_fog: Vec<(Id, u64, u64)>,
    pub temp: Vec<i32>,
    pub minute: u64,
    pub fraction: f64,
    pub created: Instant,
    pub speed: u32,
    pub resume_speed: u32,
    pub stop_at: Option<u64>,
    pub activity_watch: Option<ActivityWatch>,
    pub achieved: f64,
    pub cost: f64,
    pub decisions: u64,
    pub total: u64,
    pub poses: Vec<Pose>,
    pub potluck_fire: Option<Id>,
    /// The meal each place round the cookout brought, while portions remain.
    pub potluck_dishes: [Option<Id>; 6],
    /// The Reach holiday currently underway and its actual venue.
    pub feast: Option<FeastEvening>,
    /// The Hall yard the morning after a feast cookout: ashes, left bowls and
    /// the pulled-apart woodpile until a resident clears it.
    pub yard_after: Option<sim_core::YardAftermath>,
    /// Today's birthday supper: whose it is, its table, who came and who missed it.
    pub birthday: Option<sim_core::BirthdayTable>,
    pub household_hands: Vec<[Option<usize>; 2]>,
    /// Each home's floor, dishes and water butt (`sim_core::Upkeep`), for
    /// the muck, the dish stack and the butt drawn in the room.
    pub upkeep: Vec<(Id, sim_core::Upkeep)>,
    pub workshop_drills: Vec<sim_core::ThingRecord>,
    pub field_tools: Vec<sim_core::ThingRecord>,
    pub cart_workpieces: Vec<sim_core::ThingRecord>,
    pub cart_freight: Option<sim_core::CartFreight>,
    pub cart_shortage: Option<&'static str>,
    /// Item, place and remaining uses of each workplace-owned tool that `work_tools` draws.
    pub work_tools: Vec<(usize, sim_core::Place, i32)>,
    /// The relay yard's cable stand and the cooperative's net loft.
    pub workbenches: Vec<crate::workbenches::Bench>,
    pub events: Vec<Event>,
    pub lost_story_events: Vec<Event>,
    lost_story_id: Option<u64>,
    pub exercise_history: Vec<Event>,
    pub boat_assists: Vec<sim_core::BoatAssist>,
    pub workshop_news: Option<sim_core::Moment>,
    pub workshop_followup: Option<sim_core::Moment>,
    pub focus: (Id, Agent),
    pub focus_gutter_waiting_for_thaw: bool,
    pub why: Option<String>,
    pub needs: [(&'static str, i32); 7],
    pub storm: Option<String>,
    /// The wind the current bulletin gives for now, in km/h.
    pub bulletin_kmh: Option<u64>,
    /// The wind outlook Marit has posted for the current ferry forecast window.
    pub kittiwake_outlook_kmh: Option<u64>,
    /// Who posted that outlook and when: the observer's logged reading the
    /// hut's inspector names.
    pub kittiwake_outlook_post: Option<(Id, sim_core::Minute)>,
    pub kittiwake_crossing: sim_core::Availability,
    /// Kittiwake's wash house: the copper, the tubs and the bench.
    pub laundry: Vec<sim_core::wash_house::Laundry>,
    pub garment_soil: std::collections::BTreeMap<u32, sim_core::wash_house::Soil>,
    pub wash_house: Option<sim_core::wash_house::WashHouseView>,
    pub feuds: Vec<Id>,
    /// The island chronicle, grouped by season, week and day. Shared, and
    /// rebuilt on the sim thread only when the history moves (see `BookCache`).
    pub chronicle: Arc<crate::chronicle::Book>,
    /// The island's stories and the asked-for resident's days, folded from
    /// every event as it is written (see `TaleCache`).
    pub tales: Arc<crate::chronicle::stories::Tales>,
    pub place: String,
    pub circle: Vec<Id>,
    pub reserved: Vec<usize>,
    pub seats: Vec<usize>,
    pub stock: Vec<usize>,
    pub specialty_shops: Vec<(Id, bool)>,
    pub staffed_retail: Vec<(Id, Id)>,
    pub resources: Vec<sim_core::ResourceStock>,
    /// Actual named boats, not decorative hulls placed by the renderer.
    pub vessels: Vec<sim_core::ThingRecord>,
    /// Current whereabouts of portable objects and other objects with histories.
    pub(crate) storied_objects: Vec<sim_core::ThingRecord>,
    pub(crate) reserved_objects: BTreeSet<u32>,
    pub bay_apron: sim_core::ApronStatus,
    pub bay_gangway_sound: Option<bool>,
    pub bay_gangway_worker: Option<Id>,
    pub bay_gangway_measuring: Option<Id>,
    pub bay_gangway_survey: Option<(Id, Id)>,
    pub bay_gangway_lift: Option<(Id, Id)>,
    pub bay_gangway_on_blocks: bool,
    pub bay_gangway_jacking: Option<(Id, u64)>,
    /// Lantern Bay's repair meeting, while the gangway it was about is down.
    pub bay_repair_meeting: Option<sim_core::RepairMeetingView>,
    /// The people called who are standing in it while it is still talking.
    pub bay_repair_meeting_present: Vec<Id>,
    pub bay_cargo: Vec<BayCargo>,
    /// Groceries, household supplies and equipment on hand in each
    /// container: (container, item, count), only the stacks that are not
    /// empty, plus one entry per stored item thing.
    pub stores: Vec<(usize, usize, usize)>,
    /// A ferry consignment set down in the Island store and being stacked:
    /// its bags stand on the stockroom pallet until the last of them goes on
    /// the shelf.
    pub store_stack: Option<sim_core::StoreStack>,
    pub second_trades: Vec<TradeFrame>,
    /// The lost thing being followed (or the last one returned), its name and
    /// where it is now.
    pub lost: Option<(sim_core::LostFind, String, sim_core::Place)>,
    /// The inquiry under way, or the last one closed.
    pub inquiry: Option<sim_core::inquiry::Case>,
    /// Residents a hearing ordered off the island, waiting or gone.
    pub exiles: Vec<sim_core::inquiry::Exile>,
}
pub struct TradeFrame {
    pub trade: sim_core::SecondTrade,
    pub mended_tools: Vec<String>,
    /// The host tool worn past half now (name, uses left, uses new).
    pub gear: Option<(String, i32, i32)>,
}

fn held(d: &Content, bag: &[sim_core::ItemStack], category: &str) -> usize {
    bag.iter()
        .enumerate()
        .filter(|(k, _)| d.items.get(*k).is_some_and(|i| i.category == category))
        .map(|(_, n)| n.count)
        .sum()
}
pub(crate) const SNOW_LEVELS: usize = 16;
pub(crate) const SNOW_HEIGHT_STEP: f32 = 100.;

/// A Reach feast evening as Preview shows it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FeastEvening {
    pub name: &'static str,
    pub lantern_night: bool,
    pub attendee: Option<Id>,
    pub yard: Id,
    pub venue: Id,
}

fn feast_evening(s: &sim_core::Sim) -> Option<FeastEvening> {
    let now = s.state().clock.now;
    let which = s.festival_on(now / 1440)?;
    if !sim_core::community::festival_hours(which).contains(&(now % 1440 / 60)) {
        return None;
    }
    let d = &s.state().data;
    let yard = d.rooms.iter().position(|r| r.key == "reach-hall-yard")?;
    let venue = s.festival_venue(which, d.district(yard))?;
    let attendee = s
        .occupants(venue)
        .iter()
        .copied()
        .find(|&i| s.get(i).festival == now / 1440 + 1);
    Some(FeastEvening {
        name: sim_core::community::FESTIVALS[which].1,
        lantern_night: which == sim_core::community::LANTERN_NIGHT,
        yard,
        venue,
        attendee,
    })
}

/// Slow-changing values reused across published frames.
#[derive(Default)]
pub(crate) struct FrameCache {
    key: Option<(u64, Id)>,
    circle: Vec<Id>,
    pub(crate) computed: usize,
    snow_slot: Option<u64>,
    snow: [f32; SNOW_LEVELS],
    crossings: crossings::Tally,
}
impl FrameCache {
    fn snow(&mut self, s: &Sim) -> [f32; SNOW_LEVELS] {
        let slot = s.state().clock.now / sim_core::SNOW_SAMPLE_MINUTES;
        if self.snow_slot != Some(slot) {
            self.snow =
                std::array::from_fn(|i| s.snow_cm(f64::from(i as f32 * SNOW_HEIGHT_STEP)) as f32);
            self.snow_slot = Some(slot);
        }
        self.snow
    }

    pub(crate) fn get(&mut self, s: &Sim, selected: Id) -> Vec<Id> {
        let key = (s.state().clock.now / 1440, selected);
        if self.key != Some(key) {
            self.circle = s
                .circles()
                .into_iter()
                .find(|c| c.contains(&selected))
                .unwrap_or_default();
            self.key = Some(key);
            self.computed += 1;
        }
        self.circle.clone()
    }
}
impl Pose {
    pub(crate) fn tool_caption(&self, data: &sim_core::Content) -> String {
        let mut caption = self.work_tool.map_or_else(String::new, |item| {
            format!(" with the {}", data.items[item].name)
        });
        if let Some((item, holder)) = self.duty_tool_out {
            let tool = &data.items[item].name;
            let holder = &data.people[holder].name;
            caption.push_str(&format!(" · {tool} out with {holder}"));
        }
        caption
    }
}

impl Frame {
    pub(crate) fn gangway_activity(&self, who: Id) -> Option<&'static str> {
        if self
            .bay_gangway_survey
            .is_some_and(|(pilot, _)| pilot == who)
        {
            Some("flying a hinge survey over Lantern Bay’s gangway")
        } else if self
            .bay_gangway_lift
            .is_some_and(|(worker, _)| worker == who)
        {
            Some("recovering Lantern Bay’s fallen ramp from the water with both salvage arms")
        } else if self
            .bay_gangway_jacking
            .is_some_and(|(worker, _)| worker == who)
        {
            Some("raising the ramp with the shore jack before fitting the pin")
        } else if self.bay_gangway_measuring == Some(who) {
            Some("measuring the broken hinge from shore before fitting the pin")
        } else if self.bay_repair_meeting_present.contains(&who) {
            let m = self.bay_repair_meeting.as_ref()?;
            Some(if who == m.ferry_voice {
                "arguing at the Pier walk meeting for the ferry gangway to be fixed first"
            } else if who == m.line_voice {
                "arguing at the Pier walk meeting for the ridge line to be fixed first"
            } else if who == m.chair {
                "chairing the Pier walk meeting on which repair the toolbox goes to first"
            } else {
                "at the Pier walk meeting, waiting to hear which repair the crew does first"
            })
        } else {
            None
        }
    }

    pub(crate) fn salt_server(&self, data: &Content, counter: sim_core::SaltCounter) -> Option<Id> {
        if counter.bags == 0 {
            return None;
        }
        self.poses.iter().position(|pose| {
            pose.room == counter.room
                && pose.act == Act::Work
                && pose
                    .duty
                    .is_some_and(|duty| data.duties[duty].key == "bay-market-stall")
        })
    }

    pub(crate) fn logbook(&self) -> &crate::chronicle::logbook::Logbook {
        &self.tales.logbook
    }

    pub(crate) fn story_object(&self, serial: u32) -> Option<&sim_core::ThingRecord> {
        self.vessels
            .iter()
            .chain(&self.storied_objects)
            .find(|thing| thing.serial == serial)
    }

    /// A voyage takes precedence over the vessel's last recorded room.
    pub(crate) fn vessel_voyage(&self, serial: u32) -> Option<sim_core::Voyage> {
        self.poses
            .iter()
            .filter_map(|pose| pose.voyage)
            .find(|v| v.boat == serial)
    }

    /// A boat outing in words, naming the real boat from this frame's fleet.
    /// The inspector, captions and News all describe a voyage through here.
    pub(crate) fn voyage_caption(&self, d: &Content, voyage: &sim_core::Voyage) -> String {
        let name = self
            .vessels
            .iter()
            .find(|boat| boat.serial == voyage.boat)
            .map(|boat| boat.name.as_str());
        voyage.caption(d, name)
    }
    pub(crate) fn read(s: &Sim, selected: Id) -> Self {
        let mut f = Self::read_cached(s, selected, &mut FrameCache::default());
        crate::occupancy::Claims::default().assign(&s.state().data, &mut f.poses);
        f.chronicle = Arc::new(crate::chronicle::Book::read(s));
        let mut tales = crate::chronicle::stories::TaleCache::new(s);
        tales.life_of = Some(selected);
        f.tales = tales.get(s, false);
        f
    }
    pub(crate) fn read_cached(s: &Sim, selected: Id, cache: &mut FrameCache) -> Self {
        const EVENT_LIMIT: usize = 384;
        // Room for the day's lasting headlines beside the raw tail.
        const HEADLINES: usize = 64;
        const BUDGET: usize = EVENT_LIMIT + HEADLINES;
        let mut events: Vec<_> = s
            .state()
            .events
            .iter()
            .rev()
            .take(EVENT_LIMIT)
            .cloned()
            .collect();
        let tail_len = events.len();
        let recent = s.state().clock.now.saturating_sub(180);
        // On a busy island the tail spans under an hour. Keep what News would
        // still be talking about at the end of the day: a quarrel, a rescue,
        // a birthday, the boats kept ashore.
        let today = s.state().clock.now.saturating_sub(600);
        events.extend(
            s.state()
                .events
                .iter()
                .rev()
                .skip(EVENT_LIMIT)
                .take_while(|e| e.time >= today)
                .filter(|e| crate::observer::news::lasting(e))
                .take(HEADLINES)
                .cloned(),
        );
        events.extend(
            s.state()
                .events
                .iter()
                .rev()
                .skip(EVENT_LIMIT)
                .take_while(|e| e.time >= recent)
                .filter(|e| {
                    crate::observer::news::cooked_with_favor(e)
                        || e.system == "potluck"
                            && matches!(
                                e.kind.as_str(),
                                "invited"
                                    | "served"
                                    | "postponed"
                                    | "interrupted"
                                    | "returned favor"
                                    | "cleared yard"
                                    | "called on"
                                    | "asked to co-host"
                                    | "counter short"
                            )
                })
                .take(8)
                .cloned(),
        );
        events.extend(
            s.state()
                .events
                .iter()
                .rev()
                .skip(EVENT_LIMIT)
                .take_while(|e| e.time >= recent)
                .filter(|e| e.system == "nature" && e.kind == "observed")
                .take(8)
                .cloned(),
        );
        // A sailing and its outcome should remain visible while the observer
        // follows the passenger off the boat and through the settlement.
        events.extend(
            s.state()
                .events
                .iter()
                .rev()
                .skip(EVENT_LIMIT)
                .take_while(|e| e.time >= recent)
                .filter(|e| e.system == "visit")
                .take(12)
                .cloned(),
        );
        // Keep the exact arrivals behind recent visit welcomes. At busy
        // population sizes the first arrival can fall out of the 384-row tail.
        // A returned welcome also keeps the invitation it answers and the
        // first welcome behind that, which can be days older.
        if let Some(round) = s
            .state()
            .events
            .iter()
            .rev()
            .take_while(|e| e.time >= recent)
            .find(|e| e.system == "parcel" && e.kind == "round")
            && !events.iter().any(|e| e.id == round.id)
        {
            events.push(round.clone());
        }
        let mut visit_parents = Vec::new();
        for event in events
            .iter()
            .filter(|e| e.system == "visit" && matches!(e.kind.as_str(), "welcomed" | "invited"))
            .take(4)
        {
            visit_parents.extend(event.parents.iter().copied());
        }
        // Keep the fault and conversation behind a recent harbor account, so
        // the story view can open the original fault from the report.
        for event in events
            .iter()
            .filter(|e| matches!(e.payload, sim_core::Payload::HarborAccount { .. }))
            .take(2)
        {
            visit_parents.extend(event.parents.iter().copied());
        }
        visit_parents.retain(|id| !events.iter().any(|event| event.id == *id));
        if !visit_parents.is_empty() {
            for event in s.state().events.iter().rev().skip(EVENT_LIMIT) {
                if let Some(index) = visit_parents.iter().position(|id| *id == event.id) {
                    visit_parents.swap_remove(index);
                    if event.system == "visit"
                        && matches!(event.kind.as_str(), "arrived" | "welcomed" | "invited")
                    {
                        if event.kind == "invited" {
                            // Older still: the welcome it returns.
                            visit_parents.extend(event.parents.iter().copied());
                        }
                        events.push(event.clone());
                    } else if matches!(
                        event.payload,
                        sim_core::Payload::Fault { .. } | sim_core::Payload::Exchange { .. }
                    ) {
                        events.push(event.clone());
                    }
                    if visit_parents.is_empty() {
                        break;
                    }
                }
            }
        }
        // Carry both records into the same snapshot so News and the Inspector
        // can open the original exchange through Chronicle.
        let mut shown_favors = BTreeSet::new();
        let mut favor_records = Vec::new();
        for choice in s
            .state()
            .events
            .iter()
            .rev()
            .take_while(|e| e.time >= recent)
        {
            let sim_core::Payload::Decision(plan) = &choice.payload else {
                continue;
            };
            if plan.act != Act::Personal {
                continue;
            }
            let bond = plan
                .peer
                .and_then(|peer| s.get(choice.actor).bonds.get(&peer));
            let origin = crate::why::favor_origin(choice, |id| {
                s.state().event(id).or_else(|| {
                    bond?
                        .last_revisitable_favor
                        .as_deref()
                        .filter(|event| event.id == id)
                })
            });
            if let Some(origin) = origin {
                for event in [choice, origin] {
                    if shown_favors.insert(event.id) {
                        favor_records.push(event.clone());
                    }
                }
            }
            if favor_records.len() >= 8 {
                break;
            }
        }
        crate::harbor_story::keep_recent_mend(&mut events, &s.state().events);
        // An invitation and the first welcome behind it are usually days
        // older than the return visit, beyond the whole event log; the sim
        // pins them while the exchange is open or recent.
        let mut shown: std::collections::HashSet<u64> = events.iter().map(|e| e.id).collect();
        let mut pending: Vec<u64> = events
            .iter()
            .filter(|e| e.system == "visit" && matches!(e.kind.as_str(), "welcomed" | "invited"))
            .flat_map(|e| e.parents.iter().copied())
            .collect();
        while let Some(id) = pending.pop() {
            if shown.contains(&id) {
                continue;
            }
            if let Some(pinned) = s.pinned_visit_event(id) {
                shown.insert(id);
                pending.extend(pinned.parents.iter().copied());
                events.push(pinned.clone());
            }
        }
        for call in s.state().boat_assists.values() {
            // Keep the cause and recent response with the active call even
            // after ordinary activity has pushed them out of the frame tail.
            let mut step = Some(&call.latest);
            for _ in 0..8 {
                let Some(event) = step else { break };
                if !events.iter().any(|shown| shown.id == event.id) {
                    events.push(event.clone());
                }
                if event.id == call.incident {
                    break;
                }
                step = event.parents.first().and_then(|&id| s.state().event(id));
            }
            if let Some(cause) = s.state().event(call.incident)
                && !events.iter().any(|event| event.id == cause.id)
            {
                events.push(cause.clone());
            }
        }
        if let Some(miss) = &s.state().missed_freight {
            for event in std::iter::once(&miss.delay)
                .chain(&miss.shift)
                .chain(&miss.pickup)
                .chain(&miss.delivery)
                .chain(&miss.serving)
            {
                if !events.iter().any(|shown| shown.id == event.id) {
                    events.push(event.clone());
                }
            }
        }
        for event in s.cart_freight_events() {
            if !events.iter().any(|shown| shown.id == event.id) {
                events.push(event.clone());
            }
        }
        // The feeder outage and every power event after it, for as long as
        // the kernel's ring keeps them: the recent window loses the outage
        // within hours, but News tells the chain from it. The News producer
        // keeps only what the typed links connect.
        let feeder = |e: &Event| matches!(e.payload, sim_core::Payload::FeederRepair { .. });
        if let Some(outage) = s
            .state()
            .events
            .iter()
            .rev()
            .find(|e| feeder(e) && e.kind == "outage")
        {
            for event in s
                .state()
                .events
                .iter()
                .filter(|e| e.id >= outage.id && feeder(e))
            {
                if !events.iter().any(|shown| shown.id == event.id) {
                    events.push(event.clone());
                }
            }
        }
        for event in s.state().ferry_launch.service_news() {
            if !events.iter().any(|shown| shown.id == event.id) {
                events.push(event.clone());
            }
        }
        let island_life = island_life::IslandLife::read(s);
        for id in island_life.accounts().collect::<BTreeSet<_>>() {
            if !events.iter().any(|event| event.id == id)
                && let Some(event) = s.state().event(id)
            {
                events.push(event.clone());
            }
        }
        // In a crowd the raw tail can vanish while a conversation is
        // still on screen. Carry recent turning points and their causes,
        // plus the handovers behind possessions the player is inspecting.
        let mut roots: Vec<_> = s
            .state()
            .events
            .iter()
            .rev()
            .take_while(|e| e.time >= recent)
            .filter(|e| crate::observer::news::turning_point(e))
            .take(12)
            .map(|e| e.id)
            .collect();
        roots.extend(s.get(selected).keepsakes.values().copied().take(6));
        for id in roots {
            let Some(e) = s.state().event(id) else {
                continue;
            };
            for record in std::iter::once(e).chain(
                e.parents
                    .iter()
                    .filter_map(|&parent| s.state().event(parent))
                    .filter(|p| {
                        crate::observer::news::turning_point(p)
                            || matches!(p.payload, sim_core::Payload::Exchange { aid: Some(_), .. })
                    })
                    .take(2),
            ) {
                if !events.iter().any(|seen| seen.id == record.id) {
                    events.push(record.clone());
                }
            }
        }
        // Keep the story context within the same frame budget as the recent tail.
        // The oldest ordinary rows give up their slots first.
        let excess = (events.len() + favor_records.len()).saturating_sub(BUDGET);
        if excess > 0 {
            let from_tail = excess.min(tail_len);
            events.drain(tail_len - from_tail..tail_len);
        }
        events.sort_unstable_by_key(|event| std::cmp::Reverse(event.id));
        events.truncate(BUDGET - favor_records.len());
        events.extend(favor_records);
        events.sort_unstable_by_key(|event| std::cmp::Reverse(event.id));
        // Preserve the evidence for live pairs even if a busy minute fills the log tail.
        let live_pairs: BTreeSet<_> = (0..s.state().data.people.len())
            .filter_map(|i| {
                let a = s.get(i);
                let j = a.partner.filter(|&j| i < j)?;
                let b = s.get(j);
                (matches!(a.act, Act::Talk | Act::Assist)
                    && a.act == b.act
                    && b.partner == Some(i)
                    && a.room == b.room
                    && a.start == b.start
                    && a.start <= s.state().clock.now
                    && s.state().clock.now < a.end.min(b.end))
                .then_some((a.start, a.room, i, j))
            })
            .collect();
        if let Some(&(earliest, ..)) = live_pairs.first() {
            events.extend(
                s.state()
                    .events
                    .iter()
                    .rev()
                    .take_while(|e| e.time >= earliest)
                    .filter(|e| crate::panel::conversation_evidence(e).is_some())
                    .filter(|e| {
                        e.peer.is_some_and(|peer| {
                            live_pairs.contains(&(
                                e.time,
                                e.room,
                                e.actor.min(peer),
                                e.actor.max(peer),
                            ))
                        })
                    })
                    .cloned(),
            );
            events.sort_unstable_by_key(|event| std::cmp::Reverse(event.id));
        }
        events.dedup_by_key(|event| event.id);
        let d = &s.state().data;
        let mut poses: Vec<Pose> = d
            .people
            .iter()
            .map(|p| {
                let a = s.get(p.id);
                let dest = a.plan.as_ref().map_or(a.target, |q| q.to);
                // A saved assignment can outlive the physical pickup. Check
                // the order's own serial before presenting it as in hand.
                let order = a.order.filter(|trip| {
                    trip.lifted == u64::MAX
                        || s.state().orders.iter().any(|line| {
                            line.carrier == Some(p.id)
                                && line.filled.is_none()
                                && line.part == trip.part
                                && line.station == trip.to
                                && line
                                    .reserved
                                    .and_then(|serial| s.thing(serial))
                                    .is_some_and(|thing| {
                                        thing.place == sim_core::Place::Carried(p.id)
                                    })
                        })
                });
                let potluck_portions = s.potluck_portions(p.id);
                let road_patch = s.road_patch_view(p.id);
                Pose {
                    icon_charge_caption: if p.machine.is_some()
                        && sim_core::icon_power::feeder(&d.rooms[p.home].key).is_some()
                    {
                        if sim_core::icon_power::charging(
                            a,
                            p.home,
                            &d.rooms[p.home].key,
                            &s.state().power,
                        ) {
                            Some("Charging")
                        } else if sim_core::icon_power::docked(a, p.home) {
                            let powered = sim_core::icon_power::feeder(&d.rooms[p.home].key)
                                .is_some_and(|key| s.state().power.dock_powered(key));
                            if powered {
                                Some("Docked")
                            } else {
                                Some("Docked · waiting for power")
                            }
                        } else if a.icon_battery.returning {
                            Some("Returning to charge")
                        } else {
                            None
                        }
                    } else {
                        None
                    },
                    swim: a.swim,
                    angling: a.angling,
                    road_patch,
                    clinic: s.clinic_role(p.id),
                    air_trip: s.air_trip(p.id).map(|trip| trip.stage),
                    roadside_position: s.roadside_position(p.id),
                    hunt: s.hunt_stage(p.id),
                    exercise: sim_core::exercise::active(a),
                    follows_sighting: match a.act {
                        Act::Travel => a.plan.as_ref().and_then(|plan| plan.why.as_ref()),
                        Act::Personal => a.activity_reason.as_ref().map(|active| &active.reason),
                        _ => None,
                    }
                    .is_some_and(sim_core::ecology::follows_sighting),
                    wildwatch: match a.act {
                        Act::Travel => a
                            .plan
                            .as_ref()
                            .and_then(|p| p.why.as_ref())
                            .map(|why| (why, dest)),
                        Act::Personal => a
                            .activity_reason
                            .as_ref()
                            .map(|active| (&active.reason, a.room)),
                        _ => None,
                    }
                    .filter(|(why, _)| why.provider == sim_core::ecology::WILDWATCH)
                    .map(|(_, room)| room),
                    potluck_portions,
                    room: a.room,
                    seat: a.seat,
                    hall_chair: a.hall_chair(),
                    hall_warming: a.hall_chair().is_some()
                        && a.activity_reason.as_ref().is_some_and(|active| {
                            active.reason.room_choice.as_deref() == Some(sim_core::HALL_WARMTH)
                        }),
                    springs_soak: a.act == Act::Rest
                        && a.activity_reason.as_ref().is_some_and(|active| {
                            active.reason.room_choice.as_deref()
                                == Some(sim_core::thermal::SPRINGS_SOAK)
                        }),
                    warming_up: match a.act {
                        Act::Travel => a.plan.as_ref().and_then(|plan| plan.why.as_ref()),
                        Act::Rest => a.activity_reason.as_ref().map(|active| &active.reason),
                        _ => None,
                    }
                    .is_some_and(|reason| {
                        reason.room_choice.as_deref() == Some(sim_core::thermal::WARMING_UP)
                    }),
                    stove_rest: a.act == Act::Rest
                        && a.activity_reason.as_ref().is_some_and(|active| {
                            active.reason.room_choice.as_deref()
                                == Some(sim_core::thermal::STOVE_REST)
                        }),
                    storm_lodging: a.storm_lodging,
                    counter_joined: a.counter_wait.as_ref().map(|wait| wait.joined),
                    ferry_lookout_waiting: d.rooms[a.room].key == "kitt-ferry"
                        && a.crowd_wait
                            .is_some_and(|wait| d.ferry_between(a.room, wait.next).is_some()),
                    spot: None,
                    activity_spot: None,
                    potluck_place: s.potluck_place(p.id),
                    visitor_story: s.visitor_story_place(p.id),
                    visitor_story_walk: a
                        .plan
                        .as_ref()
                        .filter(|plan| {
                            a.act == Act::Travel
                                && plan
                                    .why
                                    .as_ref()
                                    .is_some_and(|why| why.provider == sim_core::tourists::STORY)
                        })
                        .and_then(|plan| plan.peer),
                    favor_basket: s.favor_basket(p.id),
                    carrying_for: a.carrying.map(|c| (c.to, c.took.is_some())),
                    meeting: s.meeting_whom(p.id),
                    voyage: s.voyage(p.id),
                    target: a.target,
                    dest,
                    decided: a.decided,
                    act: a.act,
                    partner: a.partner,
                    family_care: s.family_care(p.id),
                    visit_peer: a
                        .plan
                        .as_ref()
                        .filter(|p| p.visit.is_some())
                        .and_then(|p| p.peer),
                    hobby: a.session.filter(|&h| {
                        s.state().data.hobby(h).key != "comics" || s.reading_book(p.id).is_some()
                    }),
                    chore: a.chore_run,
                    eating: a.packed.filter(|_| a.act == Act::Eat),
                    plate: a
                        .plate
                        .filter(|p| a.act == Act::Eat && a.packed == Some(p.item)),
                    // A neighbour helping stack a consignment works on the
                    // store's freight duty beside the hand who carried it.
                    duty: a.duty.filter(|_| a.act == Act::Work).or_else(|| {
                        s.store_stack()
                            .filter(|stack| {
                                a.act == Act::Assist
                                    && a.room == stack.store
                                    && (stack.keeper == p.id || stack.helper == Some(p.id))
                            })
                            .map(|stack| stack.duty)
                    }),
                    smokehouse_progress: s.smokehouse_progress(p.id),
                    chisel_lesson: None,
                    hand_object: None,
                    work_tool: None,
                    duty_tool_out: a
                        .duty
                        .filter(|_| a.act == Act::Work)
                        .and_then(|duty| s.duty_tool_custody(p.id, duty))
                        .filter(|&(_, holder)| holder != p.id),
                    order,
                    bench: None,
                    load: a
                        .carried
                        .as_ref()
                        .filter(|c| c.lifted != u64::MAX)
                        .map(|c| c.resource)
                        .or_else(|| road_patch.and_then(|patch| patch.load())),
                    cable_haul: a
                        .carried
                        .filter(|c| {
                            c.recipe.is_none()
                                && s.state().data.resources[c.resource].key == "salvaged-cable"
                        })
                        .map(|c| (c.from, c.to)),
                    tools: held(&s.state().data, &a.inventory, "tool"),
                    meals: held(&s.state().data, &a.inventory, "meal") + potluck_portions,
                    umbrella_open: s.open_umbrella(p.id).is_some(),
                    clothing: held(&s.state().data, &a.inventory, "clothing"),
                    trinkets: a
                        .inventory
                        .iter()
                        .enumerate()
                        .filter(|(k, n)| {
                            n.count > 0
                                && s.state()
                                    .data
                                    .items
                                    .get(*k)
                                    .is_some_and(|i| i.category == "trinket")
                        })
                        .map(|(k, _)| k)
                        .chain(s.things().iter().filter_map(|thing| {
                            let item = thing.item?;
                            (thing.owner == sim_core::Owner::Person(p.id)
                                && thing.place == sim_core::Place::Room(p.home)
                                && sim_core::CARVING_PIECES
                                    .contains(&s.state().data.items[item].key.as_str()))
                            .then_some(item)
                        }))
                        .collect(),
                    cards: s
                        .things()
                        .iter()
                        .filter(|t| {
                            t.owner == sim_core::Owner::Person(p.id)
                                && t.place == sim_core::Place::Carried(p.id)
                                && s.state().data.thing_kinds[t.kind].key == "postcard"
                        })
                        .count(),
                    postcard: a.postcard.is_some(),
                    start: a.start,
                    end: a.end,
                    // The step under way, then the steps the walker would
                    // take from there, open ground included.
                    path: if a.act == Act::Travel {
                        let mut path = vec![a.target];
                        if a.target != dest {
                            path.extend(s.planned_route(p.id, a.target, dest).unwrap_or_default());
                        }
                        path
                    } else {
                        vec![]
                    },
                    crossing: s.crossing_walked(p.id),
                }
            })
            .collect();
        for pupil in 0..poses.len() {
            if let Some(lesson) = s.active_tool_lesson(pupil) {
                poses[pupil].chisel_lesson = Some(ChiselLesson {
                    peer: lesson.teacher,
                    practice: lesson.practice,
                    mentor: false,
                });
                poses[lesson.teacher].chisel_lesson = Some(ChiselLesson {
                    peer: pupil,
                    practice: lesson.practice,
                    mentor: true,
                });
            }
        }
        let workshop_drills: Vec<_> = s
            .things()
            .iter()
            .filter(|thing| {
                thing
                    .item
                    .is_some_and(|item| s.state().data.items[item].key == "basalt-drill")
                    && matches!(thing.owner, sim_core::Owner::Workplace(_))
            })
            .filter_map(|thing| s.thing(thing.serial))
            .collect();
        let cart_freight = s.cart_freight();
        let cart_workpieces: Vec<_> = s
            .things()
            .iter()
            .filter(|thing| {
                if let Some(active) = s.cart_batch_workpiece(thing.serial) {
                    return active;
                }
                cart_freight
                    .as_ref()
                    .is_some_and(|c| c.finished_cart == Some(thing.serial))
                    || s.state().cart_assembly.is_some()
                        && thing.item.is_some_and(|item| {
                            matches!(
                                s.state().data.items[item].key.as_str(),
                                "cart-deck" | "cart-wheelset" | "hand-cart"
                            )
                        })
            })
            .cloned()
            .collect();
        for piece in &cart_workpieces {
            if let sim_core::Place::Carried(i) = piece.place {
                poses[i].hand_object = Some(piece.serial);
            }
        }
        let work_tools: Vec<_> = s
            .things()
            .iter()
            .filter(|thing| matches!(thing.owner, sim_core::Owner::Workplace(_)))
            .filter_map(|thing| {
                let item = thing.item?;
                crate::work_tools::drawn(&s.state().data.items[item].key).then_some((
                    item,
                    thing.place,
                    thing.left,
                ))
            })
            .collect();
        for &(item, place, left) in &work_tools {
            if left <= 0 {
                continue;
            }
            let sim_core::Place::Carried(i) = place else {
                continue;
            };
            let key = &s.state().data.items[item].key;
            if !crate::work_tools::held_in_hand(key) {
                continue;
            }
            let pose = &mut poses[i];
            let duty_tool = pose.duty.and_then(|k| s.state().data.duties[k].tool);
            if pose.work_tool.is_none() || duty_tool == Some(item) {
                pose.work_tool = Some(item);
            }
        }
        let workbenches = crate::workbenches::read(s);
        crate::workbenches::dress(&s.state().data, &workbenches, &mut poses);
        for (i, pose) in poses.iter_mut().enumerate() {
            if s.mending_island_net(i) {
                pose.bench = Some(crate::workbenches::Trade::ShedNet);
            }
        }
        for thing in &workshop_drills {
            if let (sim_core::Place::Carried(i), sim_core::Owner::Workplace(workshop)) =
                (thing.place, thing.owner)
            {
                let pose = &mut poses[i];
                let at_work = pose.room == workshop && matches!(pose.act, Act::Work | Act::Assist);
                let on_leg =
                    pose.act == Act::Travel && (pose.room == workshop || pose.dest == workshop);
                if at_work || on_leg {
                    pose.hand_object.get_or_insert(thing.serial);
                }
            }
        }
        let field_tools: Vec<_> = s
            .things()
            .iter()
            .filter(|thing| {
                matches!(thing.place, sim_core::Place::Carried(_))
                    && thing.item.is_some_and(|item| {
                        match s.state().data.items[item].key.as_str() {
                            "hand-sledge" => true,
                            "stone-chisel" => thing.loan.is_some_and(|loan| loan.trip.is_some()),
                            _ => false,
                        }
                    })
            })
            .cloned()
            .collect();
        for tool in &field_tools {
            if let sim_core::Place::Carried(person) = tool.place {
                if tool.item == s.state().data.item_id("hand-sledge") {
                    poses[person].hand_object = Some(tool.serial);
                } else {
                    poses[person].hand_object.get_or_insert(tool.serial);
                }
            }
        }
        let mut household_hands = vec![[None; 2]; poses.len()];
        for thing in s.things() {
            let (sim_core::Place::Carried(resident), Some(item)) = (thing.place, thing.item) else {
                continue;
            };
            let Some(model) =
                crate::household_goods::equipment_slot(&s.state().data.items[item].key)
            else {
                continue;
            };
            let hands = &mut household_hands[resident];
            let pose = &mut poses[resident];
            if hands[1].is_none() {
                hands[1] = Some(model);
            } else if pose.hand_object.is_none() && !pose.umbrella_open && pose.work_tool.is_none()
            {
                hands[0] = Some(model);
                pose.hand_object = Some(thing.serial);
            }
        }
        for (resident, pose) in poses.iter().enumerate() {
            if let Some(progress) = pose.smokehouse_progress {
                household_hands[resident][1] = if progress < crate::furniture::SMOKE_LOADED {
                    Some(crate::household_goods::SMOKEHOUSE_FISH_BASKET)
                } else if (crate::furniture::SMOKE_UNLOAD..crate::furniture::SMOKE_SHELVED)
                    .contains(&progress)
                {
                    Some(crate::household_goods::SMOKEHOUSE_FINISHED_FISH)
                } else {
                    None
                };
            }
        }
        if let Some(salt) = d.item_id("coarse-salt") {
            for line in &s.state().orders {
                if line.part == salt
                    && line.filled.is_none()
                    && line.batch > 0
                    && d.rooms[line.station].key == "kitt-smokehouse"
                    && let Some(carrier) = line.carrier
                    && s.get(carrier)
                        .order
                        .is_some_and(|trip| trip.lifted < u64::MAX)
                {
                    household_hands[carrier][1] = Some(crate::household_goods::SMOKEHOUSE_SALT_BAG);
                }
            }
        }
        // A pail swings from the hand on the way to the water point, while
        // filling, and on the walk home until it is poured into the butt.
        for up in s.state().upkeep.values() {
            if let Some(carrier) = up.pail
                && carrier < household_hands.len()
            {
                household_hands[carrier][1] = Some(crate::household_goods::WATER_PAIL);
            }
        }
        for (resident, pose) in poses.iter().enumerate() {
            let fetching = pose
                .chore
                .is_some_and(|k| d.chores[k].kind == "fetch-water")
                || s.get(resident).plan.as_ref().is_some_and(|plan| {
                    plan.chore
                        .is_some_and(|k| d.chores[k].kind == "fetch-water")
                });
            if fetching {
                household_hands[resident][1] = Some(crate::household_goods::WATER_PAIL);
            }
        }
        let meal_availability = s
            .state()
            .data
            .objects
            .iter()
            .map(|counter| (counter.room, s.meal_counter_availability(counter.room)))
            .collect();
        let mut ferry_availability = Vec::new();
        for (id, room) in s.state().data.rooms.iter().enumerate() {
            if matches!(room.portal, sim_core::Portal::Ferry) {
                let answer = s.ferry_availability(room.parent, id);
                ferry_availability.extend([(id, answer), (room.parent, answer)]);
            }
        }
        let mut potluck_dishes = [None; 6];
        for (i, pose) in poses.iter().enumerate() {
            if let Some(place) = pose.potluck_place.filter(|&p| p < potluck_dishes.len()) {
                potluck_dishes[place] = s.potluck_dish(i);
            }
        }
        let freight = s.freight_fleet();
        let road_beats = preview_story::incidents::RoadBeats::read(
            &freight,
            &s.state().events,
            s.state().roadside_outcome.as_ref(),
        );
        // Keep a completed refit in Highlights through the delivery window,
        // even if the sledge has since come back from another shift.
        let sledge_item = d.item_id("hand-sledge");
        let mut workshop_delivery = None;
        let mut latest_workshop_update = None;
        let delivery_is_recent = |moment: &sim_core::Moment| {
            moment.what == "sledge-refit/deliver" && s.state().clock.now < moment.time + 3 * 1440
        };
        for (&serial, moments) in &s.state().history.objects {
            for moment in moments {
                let workshop_update = match moment.what.as_str() {
                    "sledge-refit/deliver"
                    | "sledge-refit/handoff"
                    | "sledge-refit/resume"
                    | "sledge-refit/fit" => true,
                    "tool-checkout/return" => {
                        sledge_item.is_some()
                            && s.thing(serial)
                                .is_some_and(|thing| thing.item == sledge_item)
                    }
                    _ => false,
                };
                if workshop_update
                    && latest_workshop_update
                        .is_none_or(|previous: &sim_core::Moment| moment.event > previous.event)
                {
                    latest_workshop_update = Some(moment);
                }
                if delivery_is_recent(moment)
                    && workshop_delivery
                        .is_none_or(|previous: &sim_core::Moment| moment.event > previous.event)
                {
                    workshop_delivery = Some(moment);
                }
            }
        }
        let latest_workshop_update = latest_workshop_update
            .filter(|moment| moment.what != "sledge-refit/deliver" || delivery_is_recent(moment));
        Self {
            inn_beds: (0..s.state().data.people.len())
                .map(|i| s.inn_bed(i))
                .collect(),
            tourists: s
                .tourists()
                .map(|(i, trip)| (i, tourist_line(&s.state().data, trip)))
                .collect(),
            construction: s.construction_view(),
            beds: crate::hydroponics::BedFrame::read(s),
            island_life,
            crossing_choices: cache.crossings.read(s),
            meal_availability,
            ferry_availability,
            cold_stores: (0..s.state().data.rooms.len())
                .map(|room| ColdStore::read(s, room))
                .collect(),
            home_circuit: (0..s.state().data.rooms.len())
                .map(|room| s.on_home_circuit(room))
                .collect(),
            room_heat: s.room_heat_readings(),
            home_appliances: (0..s.state().data.rooms.len())
                .map(|room| {
                    (s.state().data.household_room(room) == room)
                        .then(|| s.home_appliances(room))
                        .flatten()
                })
                .collect(),
            ferry_launch: s.state().ferry_launch.clone(),
            welcomes: s.welcomes().to_vec(),
            trends: s.trend_takes().to_vec(),
            reach_power: s.state().power.clone(),
            wastewater: s.state().wastewater.clone(),
            field_game: s.field_game(),
            table_hand: None,
            table_game: s.table_game(),
            range_visit: s.range_visit(),
            clinic: s.clinic_status(),
            drainage: s.drainage().clone(),
            built_crossings: s.built_crossings().to_vec(),
            high_fords: s
                .built_crossings()
                .iter()
                .filter(|c| s.ford_high(c.section))
                .map(|c| c.section)
                .collect(),
            surfaces: s.state().surfaces.clone(),
            seas: (0..s.state().data.landmarks.len())
                .map(|j| s.sea(j))
                .collect(),
            weather: s.weather(),
            air: s.air_column(),
            snow: cache.snow(s),
            gutter: s.gutter_room().map(|room| (room, s.upkeep(room).gutter)),
            care: s.care_room().map(|room| (room, s.care_lines(room))),
            stripped: s
                .stripped_houses()
                .into_iter()
                .filter_map(|room| Some((room, s.storm_line(room)?, s.storm_rebuild(room))))
                .collect(),
            storm_mended: s
                .storm_mended_houses()
                .into_iter()
                .filter_map(|room| {
                    Some((
                        room,
                        s.storm_history_line(room)?,
                        s.storm_mended_recently(room),
                    ))
                })
                .collect(),
            freight,
            air_service: s.air_service(),
            air_trips: s.air_trips().collect(),
            parcels: s.parcels().collect(),
            road_beats,
            road_rides: s.road_rides().to_vec(),
            freight_routes: s.freight_routes(),
            salt_counter: s.salt_counter(),
            missed_freight: s.state().missed_freight.clone(),
            services: s.service_vehicles(),
            transport_notes: s.transport_notes().cloned().collect(),
            transport_closure: s.transport_closure().cloned(),
            light_lit: s.lighthouse_lit(),
            light_station: s.light_station(),
            ferry_fog: {
                let d = &s.state().data;
                (0..d.rooms.len())
                    .filter(|&r| {
                        matches!(d.rooms[r].portal, sim_core::Portal::Ferry)
                            && d.district(d.rooms[r].parent) != d.district(r)
                    })
                    .map(|r| {
                        let (applied, unlit) = s.ferry_fog_minutes(r);
                        (r, applied, unlit)
                    })
                    .collect()
            },
            meadow_hunt: s.meadow_hunt_status(),
            wildlife: s
                .wildlife_habitats()
                .iter()
                .map(|&site| (site, s.wildlife_visibility(site)))
                .collect(),
            temp: (0..s.state().data.rooms.len())
                .map(|j| s.temperature(j))
                .collect(),
            minute: s.state().clock.now,
            fraction: 0.,
            created: Instant::now(),
            speed: 0,
            resume_speed: 10,
            stop_at: None,
            activity_watch: None,
            achieved: 0.,
            cost: 0.,
            decisions: s.state().stats.decisions,
            total: s.state().stats.events,
            poses,
            potluck_fire: s.potluck_fire(),
            potluck_dishes,
            feast: feast_evening(s),
            yard_after: s.yard_aftermath(),
            birthday: s.birthday_table(),
            household_hands,
            upkeep: s
                .state()
                .upkeep
                .iter()
                .map(|(&room, &up)| (room, up))
                .collect(),
            workshop_drills,
            field_tools,
            cart_workpieces,
            cart_freight,
            cart_shortage: s.cart_assembly_shortage(),
            work_tools,
            workbenches,
            events,
            boat_assists: s.state().boat_assists.values().cloned().collect(),
            // The newest ordinary events can churn between frames at Max. Recover stages by exact ID
            // from the kernel's own retained event log, without copying or scanning its full history.
            lost_story_id: s
                .lost_find()
                .and_then(|story| story.events.first().copied()),
            lost_story_events: s.lost_find().map_or_else(Vec::new, |story| {
                let events = &s.state().events;
                let mut beats: Vec<_> = story
                    .events
                    .iter()
                    .rev()
                    .take(24)
                    .filter_map(|id| {
                        events
                            .binary_search_by_key(id, |event| event.id)
                            .ok()
                            .map(|index| events[index].clone())
                    })
                    .collect();
                // The landed follow-up logs its choice and outcome separately from LostFind.
                let start = events.partition_point(|event| event.id <= story.last);
                beats.extend(
                    events
                        .iter()
                        .skip(start)
                        .filter(|event| match &event.payload {
                            sim_core::Payload::Decision(plan)
                                if plan
                                    .why
                                    .as_ref()
                                    .is_some_and(|why| why.provider == "thank a finder") =>
                            {
                                event.parents.contains(&story.last)
                            }
                            sim_core::Payload::ReturnThanks { origin, .. } => *origin == story.last,
                            _ => false,
                        })
                        .cloned(),
                );
                beats.sort_unstable_by_key(|event| std::cmp::Reverse(event.id));
                beats.truncate(24);
                beats
            }),
            workshop_news: workshop_delivery.or(latest_workshop_update).cloned(),
            workshop_followup: latest_workshop_update
                .filter(|update| {
                    workshop_delivery.is_some_and(|delivery| update.event > delivery.event)
                })
                .cloned(),
            exercise_history: {
                let events = || {
                    s.state().events.iter().rev().filter(|e| {
                        e.system == sim_core::exercise::OFFER
                            && (e.actor == selected || e.peer == Some(selected))
                    })
                };
                let mut recent: Vec<_> = events().take(4).cloned().collect();
                for kind in ["buddy skipped", "standing plan", "finished"] {
                    if let Some(event) = events().find(|e| e.kind == kind)
                        && !recent.iter().any(|e| e.id == event.id)
                    {
                        recent.push(event.clone());
                    }
                }
                recent.sort_unstable_by_key(|e| std::cmp::Reverse(e.id));
                recent
            },
            focus: (selected, s.get(selected).clone()),
            focus_gutter_waiting_for_thaw: s.gutter_waiting_for_thaw(selected),
            why: s.why(selected),
            needs: {
                let n = s.needs(selected);
                [
                    ("Food", n.food),
                    ("Sleep", n.sleep),
                    ("Ease", n.ease),
                    ("Purpose", n.purpose),
                    ("Company", n.company),
                    ("Play", n.play),
                    ("Order", n.order),
                ]
            },
            bulletin_kmh: Some(s.wind_outlook(s.state().clock.now)),
            kittiwake_outlook_kmh: s
                .kittiwake_outlook_current()
                .then(|| s.wind_outlook(s.state().clock.now)),
            kittiwake_outlook_post: s
                .kittiwake_outlook_current()
                .then(|| {
                    s.state()
                        .events
                        .iter()
                        .rev()
                        .take_while(|event| event.time >= s.bulletin_issued())
                        .find(|event| {
                            matches!(event.payload, sim_core::Payload::FerryOutlookPosted)
                        })
                        .map(|event| (event.actor, event.time))
                })
                .flatten(),
            kittiwake_crossing: s
                .state()
                .data
                .rooms
                .iter()
                .enumerate()
                .find(|(_, room)| room.key == "kitt-ferry")
                .map_or(sim_core::Availability::Unknown, |(id, room)| {
                    s.ferry_availability(id, room.parent)
                }),
            laundry: s.laundry().collect(),
            garment_soil: s
                .things()
                .iter()
                .filter_map(|thing| {
                    let soil = s.garment_soil(thing.serial);
                    (soil.dirt > 0 || soil.odour > 0).then_some((thing.serial, soil))
                })
                .collect(),
            wash_house: s.wash_house_view(),
            storm: {
                let now = s.state().clock.now;
                s.spell()
                    .map(|x| {
                        format!(
                            "{:?} (severity {}) - {} h left",
                            x.kind,
                            x.severity,
                            x.ends.saturating_sub(now) / 60
                        )
                    })
                    .or_else(|| {
                        s.spell_forecast().map(|x| {
                            format!(
                                "{:?} forecast (severity {}) in {} h",
                                x.kind,
                                x.severity,
                                x.starts.saturating_sub(now) / 60
                            )
                        })
                    })
            },
            feuds: s.feuds(selected),
            chronicle: Default::default(),
            tales: Default::default(),
            place: {
                let room = s.get(selected).room;
                let name = s.storied_name(room);
                match s.history().places.get(&room) {
                    Some(m) => format!("{name} - {}", m.reputation(s.state().clock.now)),
                    None => name,
                }
            },
            circle: cache.get(s, selected),
            reserved: s.inbound().to_vec(),
            seats: s.occupied_seats().to_vec(),
            stock: s.state().stock.clone(),
            specialty_shops: (0..s.state().data.rooms.len())
                .filter_map(|room| s.retail_open(room).map(|open| (room, open)))
                .collect(),
            staffed_retail: (0..s.state().data.rooms.len())
                .filter(|&room| s.retail_open(room) == Some(true))
                .filter_map(|room| s.shop_worker(room).map(|worker| (room, worker)))
                .collect(),
            resources: s.state().resources.clone(),
            bay_apron: s.bay_apron_status(),
            bay_gangway_sound: s.bay_gangway_condition(),
            bay_gangway_worker: s.bay_gangway_worker(),
            bay_gangway_measuring: s.bay_gangway_measuring(),
            bay_gangway_survey: s.bay_gangway_survey(),
            gangway_dispatch: s.gangway_dispatch(),
            dispatch_feedback: None,
            kitchen: KitchenView {
                tables: d
                    .objects
                    .iter()
                    .enumerate()
                    .map(|(k, o)| (o.room, s.table_cards(k)))
                    .filter(|(_, cards)| !cards.is_empty())
                    .collect(),
                mine: s.food_lines(selected),
                runs: s
                    .bowl_runs()
                    .iter()
                    .rev()
                    .filter(|r| r.who == selected || r.to == selected)
                    .take(2)
                    .cloned()
                    .collect(),
            },
            plans: PlansView {
                ahead: s
                    .meetup_ahead(selected)
                    .zip(s.meetup_with(selected)),
                mine: s
                    .meetups()
                    .iter()
                    .rev()
                    .filter(|m| m.who == selected || m.with == selected)
                    .take(3)
                    .cloned()
                    .collect(),
                // A table with fewer bowls than people waiting is happening
                // now, so it leads the plans still to come.
                soon: s
                    .bowls_short()
                    .into_iter()
                    .chain(s.fishing_now())
                    .chain(s.plans_ahead())
                    .collect(),
            },
            range: RangeView {
                hand: s.range_hand(),
                waiting: s.range_waiting().is_some(),
                turn: s.range_turn(),
                spread: s.range_spread(selected),
                log: s.throwing_log(selected),
                wind_kmh: s.weather_at(s.state().clock.now).wind_kmh,
                note: None,
                skipping: false,
            },
            stove: {
                let d = &s.state().data;
                let dish = |p: &sim_core::kitchen::Pot| sim_core::kitchen::dish_name(d, p.dish);
                StoveView {
                    hand: s.stove_hand(),
                    waiting: s.stove_waiting().map(|w| w.1),
                    pot: s.stove_pot(selected).and_then(|p| {
                        Some(StovePot {
                            serial: p.serial,
                            dish: dish(p),
                            place: d.rooms[d.objects[p.counter].room].name.clone(),
                            fire: p.fire(d)?,
                            on: p.on,
                            bowls: p.bowls,
                            marks: p.marks.clone(),
                        })
                    }),
                    menu: if s.stove_waiting() == Some((selected, sim_core::stove::DISH)) {
                        s.stove_menu(selected)
                    } else {
                        vec![]
                    },
                    last: s.last_pot(selected).map(|p| (dish(p), p.taste)),
                    skill: s.cook_skill(selected),
                    log: s.cook_log(selected),
                    note: None,
                    skipping: false,
                }
            },
            cups: CupsView {
                hand: s.cup_hand(),
                waiting: s.cups_waiting().is_some(),
                game: s.cups_game().cloned(),
                read: s.cups_read(selected),
                nerve: s.cups_nerve(selected),
                log: s.cups_log(selected),
                note: None,
                skipping: false,
            },
            pursuits: sim_core::pursuits::Pursuit::ALL
                .into_iter()
                .map(|p| (p, s.pursuing(p)))
                .collect(),
            seek: None,
            steady: s.steady_hand(),
            found: None,
            seek_failed: None,
            fishing: {
                let a = s.get(selected);
                FishingView {
                    water: s.fishing_water(),
                    hand: s.rod_hand(),
                    bar: s.angle_bar(selected),
                    urged: s.fishing_urged(selected),
                    log: a.rod,
                    creel: a.creel.clone(),
                    note: None,
                    lantern: s.lantern_hour(),
                    skipping: false,
                }
            },
            whisper: WhisperView {
                watching: None,
                choices: s.whisper_choices(selected),
                block: s.whisper_block(selected),
                told: s.whispers().iter().cloned().collect(),
                note: None,
            },
            bay_gangway_lift: s.bay_gangway_lift(),
            bay_gangway_on_blocks: s.bay_gangway_on_blocks(),
            bay_gangway_jacking: s.bay_gangway_jacking(),
            bay_repair_meeting: s.bay_repair_meeting(),
            bay_repair_meeting_present: s.bay_repair_meeting_present(),
            bay_cargo: s
                .things()
                .iter()
                .filter_map(|r| {
                    let spare = match s.state().data.thing_kinds[r.kind].key.as_str() {
                        "dock-crate" => false,
                        "gangway-spare" => true,
                        _ => return None,
                    };
                    Some(BayCargo {
                        serial: r.serial,
                        place: r.place,
                        wet: s.cargo_is_wet(r.serial),
                        spare,
                        model: bay_crate_model(&s.state().data, r.serial, r.kind, &r.name),
                    })
                })
                .collect(),
            store_stack: s.store_stack(),
            stores: s
                .state()
                .container_inventory
                .iter()
                .enumerate()
                .flat_map(|(container, stock)| {
                    let items = &s.state().data.items;
                    stock
                        .iter()
                        .enumerate()
                        .filter(move |&(item, stack)| {
                            stack.count > 0
                                && items.get(item).is_some_and(|i| {
                                    matches!(
                                        i.category.as_str(),
                                        "grocery" | "supply" | "equipment"
                                    )
                                })
                        })
                        .map(move |(item, stack)| (container, item, stack.count))
                })
                // Equipment is kept as single things, each in one container.
                .chain(s.things().iter().filter_map(|r| match (r.place, r.item) {
                    (sim_core::Place::Stored(container), Some(item)) => Some((container, item, 1)),
                    _ => None,
                }))
                .collect(),
            storied_objects: s
                .things()
                .iter()
                .filter(|thing| {
                    s.state().data.thing_kinds[thing.kind].class != "vessel"
                        && (thing.item.is_some()
                            || s.history().of_object(thing.serial).next().is_some())
                })
                .cloned()
                .collect(),
            reserved_objects: s
                .things()
                .iter()
                .filter(|thing| s.spoken_for(thing.serial))
                .map(|thing| thing.serial)
                .collect(),
            vessels: s
                .things()
                .iter()
                .filter(|thing| s.state().data.thing_kinds[thing.kind].class == "vessel")
                .cloned()
                .collect(),
            second_trades: s
                .second_trades()
                .map(|t| TradeFrame {
                    mended_tools: t
                        .mended
                        .iter()
                        .map(|serial| {
                            t.mended_names
                                .get(serial)
                                .cloned()
                                .or_else(|| s.thing(*serial).map(|tool| tool.name))
                                .unwrap_or_else(|| "Unnamed tool".into())
                        })
                        .collect(),
                    trade: t.clone(),
                    gear: s
                        .worn_gear(t.host)
                        .and_then(|g| Some((s.thing(g.serial)?.name, g.left, g.uses))),
                })
                .collect(),
            inquiry: s.inquiry().cloned(),
            exiles: s.exiles().cloned().collect(),
            lost: s.lost_find().and_then(|l| {
                let thing = s.thing(l.thing)?;
                Some((l.clone(), thing.name, thing.place))
            }),
        }
    }
    fn retain_lost_story(&mut self, prior: &Self) {
        if self.lost_story_id.is_none() || self.lost_story_id != prior.lost_story_id {
            return;
        }
        for event in &prior.lost_story_events {
            if !self.lost_story_events.iter().any(|e| e.id == event.id) {
                self.lost_story_events.push(event.clone());
            }
        }
        self.lost_story_events
            .sort_unstable_by_key(|e| std::cmp::Reverse(e.id));
        self.lost_story_events.truncate(24);
    }

    pub fn pause_or_resume(&self) -> Cmd {
        Cmd::Rate(if self.speed == 0 { self.resume_speed } else { 0 })
    }

    pub fn visual_time(&self) -> f64 {
        let dt = if self.speed == u32::MAX {
            0.
        } else {
            self.created.elapsed().as_secs_f64() * self.speed as f64 / 60.
        };
        self.minute as f64 + (self.fraction + dt).min(1.)
    }
}
type PublishedFrame = (Arc<Frame>, Arc<Content>);

/// Timings the simulation thread records while `--frame-bench` asks for them.
/// Kept apart from `Frame` so ordinary play pays one relaxed load per loop.
#[derive(Default)]
pub struct BridgeTimes {
    /// Each `Sim::advance` call: wall milliseconds and whole minutes advanced.
    pub advance: Vec<(f32, u32)>,
    /// Building one snapshot (frame read, seat claims, chronicle, stories),
    /// in milliseconds, whether or not it was then handed over.
    pub build: Vec<f32>,
    /// Snapshots built but not handed over because Preview held the lock.
    pub missed: u32,
    /// Milliseconds the thread spent sleeping between loops (zero at Max).
    pub slept: f32,
}

#[derive(Default)]
pub struct BridgeProbe {
    pub on: AtomicBool,
    pub times: Mutex<BridgeTimes>,
}
impl BridgeProbe {
    /// Takes everything recorded since the last call.
    pub fn take(&self) -> BridgeTimes {
        std::mem::take(&mut *self.times.lock().unwrap_or_else(|e| e.into_inner()))
    }
    fn record(&self, f: impl FnOnce(&mut BridgeTimes)) {
        if self.on.load(Ordering::Relaxed) {
            f(&mut self.times.lock().unwrap_or_else(|e| e.into_inner()))
        }
    }
}

#[derive(Resource)]
pub struct Feed {
    pub seed: u64,
    pub data: Arc<Content>,
    pub network: Arc<sim_core::geography::network::RoadNetwork>,
    /// The one ground every thing in the scene stands on.
    pub ground: crate::terrain::Surface,
    pub view: Arc<Frame>,
    pub fleet: crate::ferry::Fleet,
    pub observations: crate::panel::observations::History,
    pub service_arrivals: std::collections::HashMap<Id, crate::services::Arrival>,
    pub input: SyncSender<Cmd>,
    latest: Arc<Mutex<PublishedFrame>>,
    pub probe: Arc<BridgeProbe>,
    /// Main-thread cost of the last `refresh`, and whether it took a new
    /// snapshot. Dropping the replaced snapshot happens here too.
    pub refresh_cost: (Duration, bool),
}
impl Feed {
    pub fn refresh(&mut self) {
        let start = Instant::now();
        let mut took = false;
        // Don't stop drawing if the simulation is publishing right now.
        // Keep the old frame and try again on the next draw.
        if let Ok(published) = self.latest.try_lock() {
            took = !Arc::ptr_eq(&self.view, &published.0);
            let (view, data) = published.clone();
            drop(published);
            if took {
                let mut arrivals = std::mem::take(&mut self.service_arrivals);
                crate::services::arrivals(self, &view, &mut arrivals);
                self.service_arrivals = arrivals;
            }
            (self.view, self.data) = (view, data);
        }
        self.fleet.refresh(&self.data, &self.view);
        self.observations
            .observe(&self.data, &self.view, &self.fleet);
        self.refresh_cost = (start.elapsed(), took);
    }
    /// The curated village at `minute`: the fixture preview tests pin to.
    /// The app itself opens on the full `sim_core::ISLAND` roster.
    pub fn at(seed: u64, minute: u64) -> Self {
        Self::from_sim(seed, Sim::new(seed, VILLAGE), minute)
    }

    pub fn from_sim(seed: u64, mut sim: Sim, minute: u64) -> Self {
        let mut tales = crate::chronicle::stories::TaleCache::new(&sim);
        // Read along with a pre-advanced Preview so early social exchanges do
        // not fall out of the event ring before the observer can record them.
        while sim.state().clock.now < minute {
            sim.advance(minute.min(sim.state().clock.now + 60));
            tales.absorb(&sim);
        }
        Self::from_ready(seed, sim, tales)
    }

    /// Starts Preview on a world already advanced to its opening minute, with a
    /// story cache that read every step of the way there.
    pub(crate) fn from_ready(
        seed: u64,
        mut sim: Sim,
        mut tales: crate::chronicle::stories::TaleCache,
    ) -> Self {
        let data = Arc::new(sim.state().data.clone());
        crate::terrain::detail_ports(&data);
        let network = sim.roads().clone();
        let mut cache = FrameCache::default();
        let mut books = crate::chronicle::BookCache::default();
        let mut claims = crate::occupancy::Claims::default();
        let mut first = Frame::read_cached(&sim, 0, &mut cache);
        claims.assign(&sim.state().data, &mut first.poses);
        first.chronicle = books.get(&sim, false);
        first.tales = tales.get(&sim, false);
        let view = Arc::new(first);
        // Publish the frame with its matching content; a newer frame can
        // replace it before Preview reads it without skipping any sim actions.
        let latest = Arc::new(Mutex::new((view.clone(), data.clone())));
        let mut live_data = data.clone();
        let output = latest.clone();
        let probe = Arc::new(BridgeProbe::default());
        let recorder = probe.clone();
        let (input, rx) = mpsc::sync_channel(32);
        let initial_speed = view.resume_speed;
        thread::spawn(move || {
            let mut selected = 0;
            let mut dispatch_feedback = None;
            let mut whisper_note: Option<(Id, String)> = None;
            let mut rod_note: Option<(Id, String)> = None;
            // The speed to go back to once a fish the observer is playing
            // is landed or lost, and whether a bite was already waiting.
            let mut rod_prev: Option<u32> = None;
            let mut rod_waiting = false;
            let mut range_note: Option<(Id, String)> = None;
            let mut stove_note: Option<(Id, String)> = None;
            let mut table_hand = None;
            let mut cups_note: Option<(Id, String)> = None;
            let mut seek: Option<Seek> = None;
            let mut found: Option<(u64, sim_core::pursuits::Pursuit, Id)> = None;
            let mut seek_failed = None;
            let mut speed = 0;
            let mut resume_speed = initial_speed;
            let mut stop_at = None;
            let mut activity_watch = None;
            let mut story: Option<WhisperWatch> = None;
            let mut fraction = 0.;
            let mut last = Instant::now();
            let mut published = last;
            let mut sample = last;
            let mut base = sim.state().clock.now as f64;
            let mut achieved = 0.;
            let mut retry = false;
            let mut cost = 0.;
            loop {
                let mut dirty = false;
                let mut steps = 0;
                loop {
                    match rx.try_recv() {
                        Ok(c) => {
                            dirty = true;
                            if matches!(c, Cmd::Rate(_) | Cmd::RunUntil(_) | Cmd::WatchActivity(_)) {
                                sample = Instant::now();
                                base = sim.state().clock.now as f64 + fraction;
                                achieved = 0.;
                                last = sample;
                            }
                            if matches!(c, Cmd::Rate(_) | Cmd::RunUntil(_) | Cmd::Step) {
                                activity_watch = None;
                            }
                            if matches!(
                                c,
                                Cmd::Rate(_) | Cmd::RunUntil(_) | Cmd::Step | Cmd::WatchActivity(_)
                            ) {
                                seek = None;
                            }
                            if story.is_some() && !matches!(c, Cmd::NextWhisper(..)
                                | Cmd::EndWhisper(_) | Cmd::SkipWalk(_)
                                | Cmd::Life(_) | Cmd::Steady(_) | Cmd::DispatchGangway(_))
                                && !matches!(c, Cmd::Select(i) if i == selected)
                            {
                                story = None;
                                speed = 0;
                            }
                            // A café turn holds the clock, including the final board.
                            // Leaving returns both seats to ordinary island time.
                            if table_hand.is_some() && matches!(c,
                                Cmd::LeaveTable | Cmd::Seek(_) | Cmd::Rate(1..) | Cmd::Step
                                | Cmd::WatchActivity(_) | Cmd::RunUntil(_))
                                || table_hand.is_some_and(|i| matches!(c, Cmd::Select(j) if j != i))
                            {
                                table_hand = None;
                                speed = resume_speed.min(60);
                            }
                            match c {
                                Cmd::LeaveTable => {}
                                Cmd::Square(shown, cell) => {
                                    if let Some(i) = table_hand
                                        && sim.table_play(shown, i, cell)
                                    {
                                        tales.absorb(&sim);
                                        // Advance the whole island through one real reply.
                                        if let Some(g) = sim.table_game().filter(|g| g.status.live()) {
                                            sim.advance(g.deadline);
                                            tales.absorb(&sim);
                                        }
                                    }
                                }
                                Cmd::WatchActivity(watch) => {
                                    activity_watch = Some(watch);
                                    stop_at = None;
                                    speed = u32::MAX;
                                }
                                Cmd::RunUntil(target) => {
                                    stop_at = Some(target);
                                    speed = u32::MAX;
                                }
                                Cmd::Rate(v) => {
                                    stop_at = None;
                                    speed = v;
                                    if v != 0 {
                                        resume_speed = v;
                                    }
                                }
                                Cmd::Step => {
                                    stop_at = None;
                                    speed = 0;
                                    steps += 1;
                                    fraction = 0.
                                }
                                Cmd::DispatchGangway(incident) => {
                                    dispatch_feedback = sim
                                        .dispatch_gangway_survey(incident)
                                        .err()
                                        .map(|reason| (incident, reason));
                                }
                                Cmd::SkipWalk(id) => {
                                    if let Some(w) = &mut story
                                        && w.serial == id && speed != 0
                                    {
                                        w.skip_walk = true;
                                        speed = w.speed(&sim);
                                    }
                                }
                                Cmd::EndWhisper(id) => {
                                    if story.is_some_and(|w| w.serial == id) {
                                        story = None;
                                        speed = 0;
                                    }
                                }
                                Cmd::Whisper(..) | Cmd::NextWhisper(..) => {
                                    let free = table_hand.is_none() && sim.rod_hand().is_none()
                                        && sim.range_hand().is_none() && sim.stove_hand().is_none()
                                        && sim.cup_hand().is_none();
                                    let (serial, seen) = match c {
                                        Cmd::Whisper(who, nudge, peer, watch) => {
                                            whisper_note = sim.whisper(who, nudge, peer)
                                                .err().map(|why| (who, why));
                                            if !watch || whisper_note.is_some() { continue; }
                                            (sim.whispers().back().unwrap().serial, 0)
                                        }
                                        Cmd::NextWhisper(id, seen) => (id, seen),
                                        _ => unreachable!(),
                                    };
                                    if free && let Some(t) = sim.whispers().iter()
                                        .find(|t| t.serial == serial)
                                    {
                                        selected = t.who;
                                        seek = None;
                                        activity_watch = None;
                                        stop_at = None;
                                        let w = WhisperWatch { serial, seen, skip_walk: false };
                                        story = Some(w);
                                        steps = 0;
                                        fraction = 0.;
                                        last = Instant::now();
                                        speed = w.speed(&sim);
                                    }
                                }
                                Cmd::Rod(rod) => {
                                    rod_note = None;
                                    match rod {
                                        RodCmd::Suggest(i) => {
                                            rod_note =
                                                sim.suggest_fishing(i).err().map(|why| (i, why));
                                        }
                                        RodCmd::Take(i) => {
                                            rod_note = sim.take_rod(i).err().map(|why| (i, why));
                                        }
                                        RodCmd::Drop(i) => {
                                            sim.drop_rod(i);
                                            if let Some(v) = rod_prev.take() {
                                                speed = v;
                                            }
                                        }
                                        RodCmd::Play(i, play) => {
                                            rod_note =
                                                sim.rod_play(i, play).err().map(|why| (i, why));
                                            // Keep the result on the bank until the next
                                            // cast, a manual resume or handing the rod back.
                                        }
                                        RodCmd::Recast(..) | RodCmd::Skip => {
                                            if let RodCmd::Recast(i, bait) = rod {
                                                rod_note = sim.recast(i, bait).err().map(|why| (i, why));
                                            }
                                            if rod_note.is_none()
                                                && sim.rod_hand().is_some()
                                                && sim.rod_waiting().is_none()
                                            {
                                                rod_prev.get_or_insert(if speed == 0 {
                                                    resume_speed
                                                } else {
                                                    speed
                                                });
                                                stop_at = None;
                                                activity_watch = None;
                                                speed = u32::MAX;
                                            }
                                        }
                                    }
                                }
                                Cmd::Range(range) => {
                                    range_note = None;
                                    match range {
                                        RangeCmd::Take(i) => {
                                            range_note =
                                                sim.take_throws(i).err().map(|why| (i, why));
                                        }
                                        RangeCmd::Drop => {
                                            sim.drop_throws();
                                            if let Some(v) = rod_prev.take() {
                                                speed = v;
                                            }
                                        }
                                        RangeCmd::Play(i, marks) => {
                                            range_note =
                                                sim.range_play(i, marks).err().map(|why| (i, why));
                                            if !hand_waiting(&sim) {
                                                rod_waiting = false;
                                                speed = rod_prev
                                                    .take()
                                                    .filter(|&v| v != 0 && v != u32::MAX)
                                                    .unwrap_or(if resume_speed == u32::MAX {
                                                        1
                                                    } else {
                                                        resume_speed
                                                    });
                                                sample = Instant::now();
                                                base = sim.state().clock.now as f64;
                                                fraction = 0.;
                                                last = sample;
                                            }
                                        }
                                        RangeCmd::Skip => {
                                            if sim.range_hand().is_some() {
                                                rod_prev.get_or_insert(if speed == 0 {
                                                    resume_speed
                                                } else {
                                                    speed
                                                });
                                                stop_at = None;
                                                activity_watch = None;
                                                seek = None;
                                                speed = u32::MAX;
                                            }
                                        }
                                    }
                                }
                                Cmd::Stove(stove) => {
                                    stove_note = None;
                                    match stove {
                                        StoveCmd::Take(i) => {
                                            stove_note =
                                                sim.take_spoon(i).err().map(|why| (i, why));
                                        }
                                        StoveCmd::Drop => {
                                            sim.drop_spoon();
                                            if let Some(v) = rod_prev.take() {
                                                speed = v;
                                            }
                                        }
                                        StoveCmd::Play(i, mark) => {
                                            stove_note =
                                                sim.stove_play(i, mark).err().map(|why| (i, why));
                                            if !hand_waiting(&sim) {
                                                rod_waiting = false;
                                                speed = rod_prev
                                                    .take()
                                                    .filter(|&v| v != 0 && v != u32::MAX)
                                                    .unwrap_or(if resume_speed == u32::MAX {
                                                        1
                                                    } else {
                                                        resume_speed
                                                    });
                                                sample = Instant::now();
                                                base = sim.state().clock.now as f64;
                                                fraction = 0.;
                                                last = sample;
                                            }
                                        }
                                        StoveCmd::Choose(i, dish) => {
                                            stove_note =
                                                sim.stove_choose(i, dish).err().map(|why| (i, why));
                                            if !hand_waiting(&sim) {
                                                rod_waiting = false;
                                                speed = rod_prev
                                                    .take()
                                                    .filter(|&v| v != 0 && v != u32::MAX)
                                                    .unwrap_or(if resume_speed == u32::MAX {
                                                        1
                                                    } else {
                                                        resume_speed
                                                    });
                                                sample = Instant::now();
                                                base = sim.state().clock.now as f64;
                                                fraction = 0.;
                                                last = sample;
                                            }
                                        }
                                        StoveCmd::Skip => {
                                            if sim.stove_hand().is_some() {
                                                rod_prev.get_or_insert(if speed == 0 {
                                                    resume_speed
                                                } else {
                                                    speed
                                                });
                                                stop_at = None;
                                                activity_watch = None;
                                                seek = None;
                                                speed = u32::MAX;
                                            }
                                        }
                                    }
                                }
                                Cmd::Steady(on) => sim.set_steady_hand(on),
                                Cmd::Cups(cups) => {
                                    cups_note = None;
                                    match cups {
                                        CupsCmd::Take(i) => {
                                            cups_note = sim.take_cup(i).err().map(|why| (i, why));
                                        }
                                        CupsCmd::Drop => {
                                            sim.drop_cup();
                                            if let Some(v) = rod_prev.take() {
                                                speed = v;
                                            }
                                        }
                                        CupsCmd::Play(i, mv) => {
                                            cups_note =
                                                sim.cups_play(i, mv).err().map(|why| (i, why));
                                            if !hand_waiting(&sim) {
                                                rod_waiting = false;
                                                speed = rod_prev
                                                    .take()
                                                    .filter(|&v| v != 0 && v != u32::MAX)
                                                    .unwrap_or(if resume_speed == u32::MAX {
                                                        1
                                                    } else {
                                                        resume_speed
                                                    });
                                                sample = Instant::now();
                                                base = sim.state().clock.now as f64;
                                                fraction = 0.;
                                                last = sample;
                                            }
                                        }
                                        CupsCmd::Skip => {
                                            if sim.cup_hand().is_some() {
                                                rod_prev.get_or_insert(if speed == 0 {
                                                    resume_speed
                                                } else {
                                                    speed
                                                });
                                                stop_at = None;
                                                activity_watch = None;
                                                seek = None;
                                                speed = u32::MAX;
                                            }
                                        }
                                    }
                                }
                                Cmd::JoinTable(_) | Cmd::Seek(_) => {
                                    let pursuit = match c {
                                        Cmd::Seek(p) => p,
                                        Cmd::JoinTable(started) => {
                                            // A live invitation never authorizes a time skip.
                                            if !sim.table_game().is_some_and(|g| g.started == started
                                                && g.status == sim_core::table_game::TableStatus::Playing)
                                            {
                                                continue;
                                            }
                                            sim_core::pursuits::Pursuit::BoardGame
                                        }
                                        _ => unreachable!(),
                                    };
                                    let now = sim.state().clock.now;
                                    seek_failed = None;
                                    sim.drop_spoon();
                                    sim.drop_cup();
                                    // One thing at a time: a search lets go
                                    // of whatever the observer was holding.
                                    sim.drop_throws();
                                    if let Some(old) = sim.rod_hand() {
                                        sim.drop_rod(old);
                                    }
                                    seek = Some(Seek {
                                        pursuit,
                                        since: now,
                                        deadline: now + SEEK_DAYS * 1440,
                                    });
                                    stop_at = None;
                                    activity_watch = None;
                                    if pursuit == sim_core::pursuits::Pursuit::BoardGame {
                                        rod_prev = None;
                                        speed = 0;
                                        steps = 0;
                                    }
                                    if sim.pursuing(pursuit).is_empty() {
                                        rod_prev = None;
                                        speed = u32::MAX;
                                    }
                                }
                                Cmd::Select(i) => {
                                    if sim.cup_hand().is_some_and(|h| h != i) {
                                        sim.drop_cup();
                                        if let Some(v) = rod_prev.take() {
                                            speed = v;
                                        }
                                    }
                                    if sim.range_hand().is_some_and(|h| h != i) {
                                        sim.drop_throws();
                                        if let Some(v) = rod_prev.take() {
                                            speed = v;
                                        }
                                    }
                                    if sim.stove_hand().is_some_and(|h| h != i) {
                                        sim.drop_spoon();
                                        if let Some(v) = rod_prev.take() {
                                            speed = v;
                                        }
                                    }
                                    selected = i;
                                    // Looking at someone else lets go of the
                                    // rod: its card, and the game on it, are
                                    // no longer on screen.
                                    if let Some(held) = sim.rod_hand().filter(|&h| h != i) {
                                        sim.drop_rod(held);
                                        if let Some(v) = rod_prev.take() {
                                            speed = v;
                                        }
                                    }
                                }
                                Cmd::Life(i) => tales.life_of = Some(i),
                            }
                        }
                        Err(mpsc::TryRecvError::Disconnected) => return,
                        Err(_) => break,
                    }
                }
                let now = Instant::now();
                if speed == u32::MAX {
                    // The worker may already have left the displayed activity.
                    // Check before advancing, then after each simulated minute.
                    if let Some(watch) = &mut activity_watch {
                        steps = u64::from(!watch.finished(&sim));
                    } else if seek.is_some() {
                        // Someone may start and finish within a few minutes.
                        steps = 2;
                    } else if sim.rod_hand().is_some()
                        || sim.range_hand().is_some()
                        || sim.stove_hand().is_some()
                        || sim.cup_hand().is_some()
                    {
                        // A bite or a turn must not be run past while the
                        // observer holds the rod or the throws.
                        steps = u64::from(!hand_waiting(&sim));
                    } else {
                        steps += 60;
                        if let Some(target) = stop_at {
                            steps = steps.min(target.saturating_sub(sim.state().clock.now));
                        }
                    }
                    fraction = 0.
                } else {
                    fraction += (now - last).as_secs_f64() * speed as f64 / 60.;
                    steps += fraction.floor() as u64;
                    fraction = fraction.fract()
                }
                last = now;
                // A slow render or a stalled worker must never skip an arrival.
                if story.is_some() { steps = steps.min(1); }
                if steps > 0 {
                    let start = Instant::now();
                    sim.advance(sim.state().clock.now + steps);
                    let took = start.elapsed();
                    cost = took.as_secs_f64() * 1e6 / steps as f64;
                    recorder.record(|t| t.advance.push((took.as_secs_f32() * 1e3, steps as u32)));
                    tales.absorb(&sim);
                    if let Some(w) = story {
                        let pace = w.speed(&sim);
                        if pace != speed {
                            dirty = true;
                            fraction = 0.;
                            speed = pace;
                        }
                    }
                }
                // A fish on the observer's rod stops the clock once, so the
                // strike and the reeling are played in the observer's own
                // time. Running on regardless hands the rod back.
                // A search ends with the first resident found at it, who is
                // selected, and whose rod or throws the observer takes.
                if let Some(k) = seek {
                    use sim_core::pursuits::Pursuit;
                    let now = sim.state().clock.now;
                    if let Some(&who) = sim.pursuing(k.pursuit).first() {
                        seek = None;
                        selected = who;
                        sim.drop_throws();
                        sim.drop_spoon();
                        sim.drop_cup();
                        if let Some(old) = sim.rod_hand().filter(|&old| old != who) {
                            sim.drop_rod(old);
                        }
                        match k.pursuit {
                            Pursuit::Fishing => {
                                let _ = sim.take_rod(who);
                            }
                            Pursuit::Range => {
                                let _ = sim.take_throws(who);
                            }
                            Pursuit::Cooking => {
                                let _ = sim.take_spoon(who);
                            }
                            Pursuit::BoardGame => {
                                table_hand = Some(who);
                                speed = 0;
                                fraction = 0.;
                            }
                            Pursuit::Cups => {
                                let _ = sim.take_cup(who);
                            }
                            _ => {}
                        }
                        found = Some((found.map_or(1, |f| f.0 + 1), k.pursuit, who));
                        if speed == u32::MAX {
                            speed = if resume_speed == u32::MAX { 1 } else { resume_speed.min(10) };
                            sample = Instant::now();
                            base = now as f64;
                            fraction = 0.;
                            last = sample;
                        }
                        if (k.pursuit == Pursuit::Fishing && sim.rod_hand() == Some(who)
                            && sim.rod_waiting().is_none())
                            || (k.pursuit == Pursuit::Range && sim.range_hand() == Some(who)
                                && sim.range_waiting().is_none())
                        {
                            rod_prev.get_or_insert(if speed == 0 { resume_speed } else { speed });
                            speed = u32::MAX;
                        }
                        dirty = true;
                    } else if now >= k.deadline {
                        seek = None;
                        seek_failed = Some(k.pursuit);
                        speed = 0;
                        dirty = true;
                    }
                }
                let waiting = hand_waiting(&sim);
                if waiting && !rod_waiting {
                    if speed != 0 {
                        rod_prev.get_or_insert(speed);
                    }
                    speed = 0;
                    stop_at = None;
                    activity_watch = None;
                    dirty = true;
                }
                rod_waiting = waiting;
                // The rod went back to its owner while the island was racing
                // to a bite: back to the pace it had.
                if sim.rod_hand().is_none()
                    && sim.range_hand().is_none()
                    && sim.stove_hand().is_none()
                    && sim.cup_hand().is_none()
                    && let Some(v) = rod_prev.take()
                    && speed == u32::MAX
                {
                    speed = v;
                    dirty = true;
                }
                if speed == u32::MAX
                    && (stop_at.is_some_and(|target| sim.state().clock.now >= target)
                        || activity_watch.as_mut().is_some_and(|watch| watch.finished(&sim)))
                {
                    speed = 0;
                    stop_at = None;
                    dirty = true;
                }
                if sample.elapsed().as_secs_f64() >= 1. {
                    achieved = (sim.state().clock.now as f64 + fraction - base) * 60.
                        / sample.elapsed().as_secs_f64();
                    base = sim.state().clock.now as f64 + fraction;
                    sample = Instant::now()
                }
                if retry || dirty || speed != 0 && published.elapsed() >= Duration::from_millis(65)
                {
                    let built = Instant::now();
                    let mut f = Frame::read_cached(&sim, selected, &mut cache);
                    claims.assign(&sim.state().data, &mut f.poses);
                    f.chronicle = books.get(&sim, speed != 0);
                    f.tales = tales.get(&sim, speed != 0);
                    f.dispatch_feedback = dispatch_feedback;
                    f.whisper.note = whisper_note.clone();
                    f.fishing.note = rod_note.clone();
                    f.fishing.skipping = rod_prev.is_some() && speed == u32::MAX;
                    f.range.note = range_note.clone();
                    f.range.skipping = rod_prev.is_some() && speed == u32::MAX;
                    f.stove.note = stove_note.clone();
                    f.cups.note = cups_note.clone();
                    f.cups.skipping = rod_prev.is_some() && speed == u32::MAX;
                    f.stove.skipping = rod_prev.is_some() && speed == u32::MAX;
                    f.whisper.watching = story.map(|w| w.serial);
                    f.table_hand = table_hand;
                    f.seek = seek;
                    f.found = found;
                    f.seek_failed = seek_failed;
                    f.speed = speed;
                    f.resume_speed = resume_speed;
                    f.stop_at = stop_at;
                    f.activity_watch = activity_watch;
                    f.fraction = fraction;
                    f.achieved = if speed == 0 { 0. } else { achieved };
                    f.cost = cost;
                    let built = built.elapsed().as_secs_f32() * 1e3;
                    recorder.record(|t| t.build.push(built));
                    if let Ok(mut out) = output.try_lock() {
                        f.retain_lost_story(&out.0);
                        retry = false;
                        let current = &sim.state().data;
                        if live_data.people.len() != current.people.len()
                            || live_data
                                .people
                                .iter()
                                .zip(&current.people)
                                .any(|(old, new)| {
                                    old.home != new.home
                                        || old.age != new.age
                                        || old.is_active() != new.is_active()
                                })
                        {
                            live_data = Arc::new(current.clone());
                        }
                        *out = (Arc::new(f), live_data.clone());
                        published = Instant::now()
                    } else {
                        retry = true;
                        recorder.record(|t| t.missed += 1);
                    }
                }
                // Max deliberately never sleeps: the worker runs flat out and
                // publishes every 65 ms, so it keeps one core busy.
                if speed != u32::MAX {
                    let nap = Instant::now();
                    thread::sleep(Duration::from_millis(5));
                    recorder.record(|t| t.slept += nap.elapsed().as_secs_f32() * 1e3);
                }
            }
        });
        let mut ground = crate::terrain::Surface::new(seed, &data, &view.drainage);
        if let Some((site, _)) = view
            .wildlife
            .iter()
            .find(|(site, _)| site.fauna == sim_core::ecology::Fauna::Seals)
        {
            ground.detail_haul_out([site.center[0], site.center[1]]);
        }
        let mut fleet = crate::ferry::Fleet::new(crate::ports::Piers::new(&data, &ground.kernel));
        fleet.refresh(&data, &view);
        let mut observations = crate::panel::observations::History::default();
        observations.observe(&data, &view, &fleet);
        Self {
            observations,
            fleet,
            seed,
            data,
            network,
            ground,
            view,
            input,
            latest,
            probe,
            service_arrivals: Default::default(),
            refresh_cost: (Duration::ZERO, false),
        }
    }
}

/// Where a visitor is in their stay, in the words the inspector shows.
fn tourist_line(d: &Content, trip: &sim_core::tourists::Trip) -> String {
    use sim_core::tourists::Stage;
    let stage = match trip.stage {
        Stage::Arriving => "on the way to the Bakery Inn",
        Stage::Staying => "staying at the Bakery Inn",
        Stage::Leaving => "heading back to the ferry",
    };
    let seen: Vec<&str> = trip
        .seen
        .iter()
        .map(|&room| d.rooms[room].name.as_str())
        .collect();
    let mut line = format!(
        "Visitor from the mainland · {stage} · bed {} in {} · leaves day {}, {:02}:{:02}",
        trip.slot + 1,
        d.rooms[trip.room].name,
        trip.leave_at / 1440 + 1,
        trip.leave_at % 1440 / 60,
        trip.leave_at % 60
    );
    if !seen.is_empty() {
        line += &format!(" · has seen {}", seen.join(", "));
    }
    line
}

#[cfg(test)]
mod playback_tests {
    use super::*;

    fn wait_for(feed: &Feed, ready: impl Fn(&Frame) -> bool) -> Arc<Frame> {
        let start = Instant::now();
        loop {
            let frame = feed.latest.lock().unwrap().0.clone();
            if ready(&frame) {
                return frame;
            }
            assert!(start.elapsed() < Duration::from_secs(10),
                "stuck at minute {} at speed {}", frame.minute, frame.speed);
            thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn a_whisper_walk_can_be_skipped_without_skipping_the_arrival() {
        let mut sim = Sim::new(42, VILLAGE);
        sim.advance(600);
        let who = 23;
        let c = sim.whisper_choices(who).remove(0);
        assert!(sim.whisper(who, c.nudge, c.peer).unwrap());
        let t = &sim.whispers()[0];
        let watch = WhisperWatch { serial: t.serial, seen: t.steps.len(), skip_walk: false };
        let fast = WhisperWatch { skip_walk: true, ..watch };
        let mut walked = false;
        while watch.speed(&sim) != 0 {
            assert!(sim.state().clock.now < 1000);
            walked |= watch.speed(&sim) == 100;
            assert_eq!(fast.speed(&sim), 3000);
            sim.advance(sim.state().clock.now + 1);
        }
        assert!(walked);
        assert_eq!(fast.speed(&sim), 0);
        assert_eq!(sim.whispers()[0].steps[watch.seen].0, sim.state().clock.now);
    }

    #[test]
    fn a_refused_whisper_holds_even_on_a_stale_continue() {
        let feed = Feed::at(42, 600);
        feed.input.send(Cmd::Whisper(3, sim_core::whisper::Nudge::Visit, 2, true)).unwrap();
        let paused = wait_for(&feed, |f| f.whisper.watching.is_some());
        let t = &paused.whisper.told[0];
        assert!(!t.heeded && !t.open);
        feed.input.send(Cmd::NextWhisper(t.serial, t.steps.len())).unwrap();
        let held = wait_for(&feed, |f| f.created > paused.created);
        assert_eq!((held.minute, held.speed), (600, 0));
        feed.input.send(Cmd::Rate(50)).unwrap();
        feed.input.send(Cmd::EndWhisper(t.serial)).unwrap();
        let resumed = wait_for(&feed, |f| f.whisper.watching.is_none());
        assert_eq!(resumed.speed, 50);
    }

    #[test]
    fn activity_watch_stops_on_first_change_and_keeps_its_subject() {
        let mut reference = Sim::new(1, VILLAGE);
        reference.advance(1);
        let from = reference.get(0).act;
        let watch = ActivityWatch { resident: 0, goal: ActivityGoal::ChangeFrom(from), deadline: 1440 };
        for minute in 2..=watch.deadline {
            reference.advance(minute);
            if reference.get(0).act != from {
                break;
            }
        }
        assert_ne!(reference.get(0).act, from);
        assert!(reference.state().clock.now > 2);
        let feed = Feed::at(1, 1);
        feed.input.send(Cmd::WatchActivity(watch)).unwrap();
        feed.input.send(Cmd::Select(1)).unwrap();
        let paused = wait_for(&feed, |f| f.activity_watch.is_some() && f.speed == 0);
        assert_eq!(paused.minute, reference.state().clock.now);
        assert_eq!(paused.poses[0].act, reference.get(0).act);
        assert_eq!(paused.activity_watch, Some(watch));
        feed.input.send(Cmd::Step).unwrap();
        let stepped = wait_for(&feed, |f| f.minute > paused.minute);
        assert_eq!(stepped.minute, paused.minute + 1);
        assert_eq!(stepped.activity_watch, None);
    }

    #[test]
    fn next_occurrence_requires_leaving_the_current_activity() {
        let mut goal = ActivityGoal::next(Act::Eat, Act::Eat);
        assert!(!goal.observe(Act::Eat));
        assert!(!goal.observe(Act::Travel));
        assert!(!goal.observe(Act::Work));
        assert!(goal.observe(Act::Eat));
    }

    #[test]
    fn specific_watch_skips_intermediate_changes_and_stops_at_first_match() {
        let mut reference = Sim::new(1, VILLAGE);
        reference.advance(1);
        let from = reference.get(0).act;
        let mut intermediate = None;
        let (minute, target) = (2..=1441).find_map(|minute| {
            reference.advance(minute);
            let act = reference.get(0).act;
            if act != from && act != *intermediate.get_or_insert(act) {
                Some((minute, act))
            } else {
                None
            }
        }).expect("three distinct activities in a day");
        let feed = Feed::at(1, 1);
        let watch = ActivityWatch {
            resident: 0,
            goal: ActivityGoal::next(from, target),
            deadline: 1441,
        };
        feed.input.send(Cmd::WatchActivity(watch)).unwrap();
        let paused = wait_for(&feed, |f| f.activity_watch == Some(watch) && f.speed == 0);
        assert_eq!((paused.minute, paused.poses[0].act), (minute, target));
    }

    #[test]
    fn activity_watch_handles_stale_frames_and_deadlines() {
        let feed = Feed::at(1, 1);
        let from = feed.view.poses[0].act;
        let stale = ActivityWatch {
            resident: 0,
            goal: ActivityGoal::ChangeFrom(if from == Act::Eat { Act::Rest } else { Act::Eat }),
            deadline: 1440,
        };
        feed.input.send(Cmd::WatchActivity(stale)).unwrap();
        let paused = wait_for(&feed, |f| f.activity_watch == Some(stale));
        assert_eq!((paused.minute, paused.speed), (1, 0));
        let short = ActivityWatch { goal: ActivityGoal::ChangeFrom(from), deadline: 2, ..stale };
        feed.input.send(Cmd::WatchActivity(short)).unwrap();
        let paused = wait_for(&feed, |f| f.activity_watch == Some(short));
        assert_eq!((paused.minute, paused.speed), (2, 0));
        assert_eq!(paused.poses[0].act, from);
    }

    /// Taking a rod and skipping to the bite stops the clock at the bite;
    /// the strike and the landing are answered in the observer's own time,
    /// the fish goes into the resident's creel, and the island moves on at
    /// the pace it had.
    #[test]
    fn a_bite_on_the_observers_rod_stops_the_clock() {
        use sim_core::angling::{Phase, Play};
        let mut sim = Sim::new(42, VILLAGE);
        let who = loop {
            sim.advance(sim.state().clock.now + 1);
            let now = sim.state().clock.now;
            assert!(now < 8 * 1440, "nobody went fishing");
            if let Some(&i) = sim.anglers().first()
                && sim
                    .get(i)
                    .angling
                    .is_some_and(|g| g.phase == Phase::Wait && g.landed == 0 && now + 45 < g.until)
            {
                break i;
            }
        };
        let now = sim.state().clock.now;
        let feed = Feed::from_sim(42, sim, now);
        feed.input.send(Cmd::Select(who)).unwrap();
        feed.input.send(Cmd::Rate(10)).unwrap();
        feed.input.send(Cmd::Rod(RodCmd::Take(who))).unwrap();
        feed.input.send(Cmd::Rod(RodCmd::Skip)).unwrap();
        let bite = wait_for(&feed, |f| {
            f.speed == 0
                && f.poses[who]
                    .angling
                    .is_some_and(|g| g.phase == Phase::Bite && g.held)
        });
        assert_eq!(bite.fishing.hand, Some(who));
        assert!(bite.fishing.creel.is_empty());
        feed.input.send(Cmd::Rod(RodCmd::Play(who, Play::Missed(sim_core::angling::Slip::Early)))).unwrap();
        let missed = wait_for(&feed, |f| f.poses[who].angling.is_some_and(|g| g.phase == Phase::Lost));
        assert_eq!((missed.speed, missed.minute), (0, bite.minute));
        feed.input.send(Cmd::Rod(RodCmd::Recast(who, sim_core::angling::Bait::Scrap))).unwrap();
        let bite = wait_for(&feed, |f| f.speed == 0 && f.poses[who].angling.is_some_and(|g| g.phase == Phase::Bite && g.casts == 2));
        assert!((3..=7).contains(&(bite.minute - missed.minute)));
        feed.input.send(Cmd::Rod(RodCmd::Play(who, Play::Hooked))).unwrap();
        let on = wait_for(&feed, |f| {
            f.poses[who].angling.is_some_and(|g| g.phase == Phase::Reel)
        });
        assert_eq!((on.speed, on.minute), (0, bite.minute));
        feed.input.send(Cmd::Rod(RodCmd::Play(who, Play::Landed))).unwrap();
        let landed = wait_for(&feed, |f| {
            f.poses[who].angling.is_some_and(|g| g.phase == Phase::Landed) && f.speed == 0
        });
        assert_eq!(landed.speed, 0);
        assert_eq!(landed.fishing.creel.len(), 1);
        assert_eq!(landed.fishing.note, None);
        // Handing the rod back leaves the resident fishing on their own.
        feed.input.send(Cmd::Rod(RodCmd::Drop(who))).unwrap();
        let free = wait_for(&feed, |f| f.fishing.hand.is_none());
        assert_eq!(free.speed, 10);
        assert!(free.poses[who].angling.is_some_and(|g| !g.held));
    }

    /// Asking for a round at the range finds the player about to throw and
    /// takes their throws; skipping stops the clock at their turn, and the
    /// three throws sent are the ones scored.
    #[test]
    fn a_search_joins_the_round_and_the_turn_waits() {
        use sim_core::pursuits::Pursuit;
        let mut sim = Sim::new(42, VILLAGE);
        while sim.range_turn().is_none() {
            sim.advance(sim.state().clock.now + 1);
            assert!(sim.state().clock.now < 8 * 1440, "nobody played a round");
        }
        let who = sim.range_turn().unwrap();
        let now = sim.state().clock.now;
        let feed = Feed::from_sim(42, sim, now);
        feed.input.send(Cmd::Rate(10)).unwrap();
        feed.input.send(Cmd::Seek(Pursuit::Range)).unwrap();
        let found = wait_for(&feed, |f| f.found.is_some());
        assert_eq!(found.found, Some((1, Pursuit::Range, who)));
        assert_eq!(found.range.hand, Some(who));
        assert_eq!(found.seek, None);
        feed.input.send(Cmd::Range(RangeCmd::Skip)).unwrap();
        let turn = wait_for(&feed, |f| f.range.waiting && f.speed == 0);
        let game = turn.range_visit.unwrap();
        let slot = game.players.iter().position(|&p| p == Some(who)).unwrap();
        feed.input
            .send(Cmd::Range(RangeCmd::Play(who, [(0, 0), (30, 0), (100, 0)])))
            .unwrap();
        let thrown = wait_for(&feed, |f| !f.range.waiting && f.speed != 0);
        let after = thrown.range_visit.unwrap();
        assert_eq!(after.scores[slot], game.scores[slot] + 5);
        assert_eq!(thrown.speed, 10);
        assert_eq!(thrown.range.note, None);
        feed.input.send(Cmd::Range(RangeCmd::Drop)).unwrap();
        wait_for(&feed, |f| f.range.hand.is_none());
    }

    #[test]
    fn a_steady_hand_is_switched_from_the_window() {
        let feed = Feed::at(42, 0);
        assert!(!feed.view.steady);
        feed.input.send(Cmd::Steady(true)).unwrap();
        wait_for(&feed, |f| f.steady);
        feed.input.send(Cmd::Steady(false)).unwrap();
        wait_for(&feed, |f| !f.steady);
    }

    #[test]
    fn cafe_search_plays_through_replies_and_hands_back() {
        use sim_core::{pursuits::Pursuit, table_game::TableStatus};
        let feed = Feed::at(42, 0);
        feed.input.send(Cmd::Seek(Pursuit::BoardGame)).unwrap();
        let mut frame = wait_for(&feed, |f| f.table_hand.is_some() || f.seek_failed.is_some());
        let mut game = frame.table_game.unwrap();
        assert_eq!(game.status, TableStatus::Playing);
        assert!(game.players.iter().all(Option::is_some));
        let who = frame.table_hand.unwrap();
        assert_eq!(game.players[game.turn], Some(who));
        assert_eq!(frame.speed, 0);
        feed.input.send(Cmd::LeaveTable).unwrap();
        wait_for(&feed, |f| f.table_hand.is_none() && f.speed != 0);
        feed.input.send(Cmd::JoinTable(game.started)).unwrap();
        frame = wait_for(&feed, |f| f.table_hand == Some(who));
        while game.status == TableStatus::Playing {
            assert_eq!(frame.speed, 0);
            assert_eq!(game.players[game.turn], Some(who));
            let cell = game.board.iter().position(Option::is_none).unwrap();
            let before = game.board.iter().flatten().count();
            feed.input.send(Cmd::Square(game, cell)).unwrap();
            frame = wait_for(&feed, |f| f.table_game != Some(game));
            let after = frame.table_game.unwrap();
            assert_eq!(after.board[cell], Some(game.turn));
            if after.status == TableStatus::Playing {
                assert_eq!(after.board.iter().flatten().count(), before + 2);
                assert_ne!(after.last_move, Some(cell));
            }
            game = after;
        }
        assert!(matches!(game.status, TableStatus::Won { .. } | TableStatus::Draw));
        assert_eq!(frame.speed, 0);
        feed.input.send(Cmd::LeaveTable).unwrap();
        wait_for(&feed, |f| f.table_hand.is_none() && f.speed != 0);
    }

    /// A search for the dice cups sits the observer at a real game: the
    /// table waits at that player's turn, and the bid sent is the one made.
    #[test]
    fn a_search_takes_a_cup_and_the_table_waits() {
        use sim_core::cups::Move;
        use sim_core::pursuits::Pursuit;
        let feed = Feed::at(42, 0);
        feed.input.send(Cmd::Seek(Pursuit::Cups)).unwrap();
        let found = wait_for(&feed, |f| f.found.is_some());
        let (_, pursuit, who) = found.found.unwrap();
        assert_eq!(pursuit, Pursuit::Cups);
        assert_eq!(found.cups.hand, Some(who));
        feed.input.send(Cmd::Cups(CupsCmd::Skip)).unwrap();
        let turn = wait_for(&feed, |f| f.cups.waiting && f.speed == 0);
        let game = turn.cups.game.clone().unwrap();
        assert_eq!(game.seats[game.turn].who, who);
        let mine = &game.seats[game.turn].dice;
        let mv = match game.bid() {
            Some(b) => Move::Bid(b.count + 1, mine[0]),
            None => Move::Bid(1, mine[0]),
        };
        feed.input.send(Cmd::Cups(CupsCmd::Play(who, mv))).unwrap();
        let after = wait_for(&feed, |f| !f.cups.waiting && f.speed != 0);
        assert_eq!(after.cups.note, None);
        assert!(after.speed != u32::MAX);
        feed.input.send(Cmd::Cups(CupsCmd::Drop)).unwrap();
        wait_for(&feed, |f| f.cups.hand.is_none());
    }

    /// A search for something nobody is doing runs the island until someone
    /// starts, then slows to watch them.
    #[test]
    fn a_search_runs_the_island_until_someone_starts() {
        use sim_core::pursuits::Pursuit;
        let feed = Feed::at(42, 0);
        assert!(feed.view.pursuits.iter().all(|(_, who)| who.is_empty()));
        feed.input.send(Cmd::Seek(Pursuit::Cooking)).unwrap();
        let found = wait_for(&feed, |f| f.found.is_some());
        let (_, pursuit, who) = found.found.unwrap();
        assert_eq!(pursuit, Pursuit::Cooking);
        assert!(found.minute > 0 && found.speed != u32::MAX);
        let mut pace = found.speed;
        assert!(found.pursuits.iter().any(|(p, v)| *p == Pursuit::Cooking && v.contains(&who)));
        // The cook's spoon is in the observer's hand: the clock stops at the
        // seasoning and at the heat, and what is sent is how the pot comes out.
        assert_eq!(found.stove.hand, Some(who));
        let pot = found.stove.pot.clone().expect("the cook's pot");
        assert!(pot.marks.is_empty());
        // Nothing is seasoned yet, so the first thing asked is what to make.
        if found.stove.waiting == Some(sim_core::stove::DISH) {
            assert!(found.stove.menu.len() > 1 && found.stove.menu[0].on);
            let other = found.stove.menu[1].clone();
            feed.input.send(Cmd::Stove(StoveCmd::Choose(who, Some(other.dish)))).unwrap();
            assert_eq!(found.speed, 0, "the clock stops for the choice");
            let chosen = wait_for(&feed, |f| f.stove.waiting.is_none() && f.speed != 0);
            pace = chosen.speed;
            assert_eq!(chosen.stove.pot.as_ref().map(|p| p.dish.clone()), Some(other.name));
        }
        for step in 0..2 {
            feed.input.send(Cmd::Stove(StoveCmd::Skip)).unwrap();
            let wait = wait_for(&feed, |f| f.stove.waiting == Some(step) && f.speed == 0);
            assert_eq!(wait.minute, pot.on + sim_core::stove::STEPS[step]);
            feed.input.send(Cmd::Stove(StoveCmd::Play(who, 3))).unwrap();
            let on = wait_for(&feed, |f| f.stove.waiting.is_none() && f.speed != 0);
            assert_eq!(on.stove.note, None);
            assert_eq!(on.speed, pace);
        }
        assert!(pace != 0 && pace != u32::MAX);
        let done = wait_for(&feed, |f| f.stove.hand.is_none());
        assert_eq!(done.stove.last.as_ref().map(|l| l.1), Some(sim_core::stove::Taste::Fine));
        assert_eq!(done.stove.log.fine, 1);
        // Any speed command cancels a search.
        feed.input.send(Cmd::Seek(Pursuit::FieldGame)).unwrap();
        wait_for(&feed, |f| f.seek.is_some());
        feed.input.send(Cmd::Rate(0)).unwrap();
        let stopped = wait_for(&feed, |f| f.seek.is_none() && f.speed == 0);
        assert_eq!(stopped.seek_failed, None);
    }

    #[test]
    fn timed_run_publishes_exact_stop_and_preserves_resume_rate() {
        let feed = Feed::at(1, 0);
        assert!(matches!(feed.view.pause_or_resume(), Cmd::Rate(10)));
        feed.input.send(Cmd::Rate(5)).unwrap();
        feed.input.send(Cmd::RunUntil(77)).unwrap();
        let stopped = wait_for(&feed, |f| f.minute >= 77);
        assert_eq!(stopped.visual_time(), 77.);
        assert_eq!(stopped.stop_at, None);
        assert_eq!(stopped.speed, 0);
        feed.input.send(stopped.pause_or_resume()).unwrap();
        let resumed = wait_for(&feed, |f| f.speed == 5);
        // A stale request must stop immediately without reversing the island.
        feed.input.send(Cmd::RunUntil(60)).unwrap();
        let paused = wait_for(&feed, |f| f.speed == 0);
        assert_eq!(paused.minute, resumed.minute);
        assert_eq!(paused.stop_at, None);
        assert_eq!(paused.resume_speed, 5);
    }
}
