//! The simulation thread owns the island. Preview sends requests and reads
//! snapshots; it never changes resident decisions or reserves seats itself.

pub(crate) mod crossings;
pub(crate) mod takes;
pub(crate) use takes::{Take, Takes};

use bevy::prelude::Resource;
use sim_core::{Act, Agent, Content, Event, Id, Sim};
#[cfg(test)]
use sim_core::VILLAGE;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{
        Arc, Mutex,
        mpsc::{self, SyncSender},
    },
    thread,
    time::{Duration, Instant},
};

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
    pub from: Act,
    pub deadline: u64,
}

impl ActivityWatch {
    fn finished(&self, sim: &Sim) -> bool {
        sim.state().data.people.get(self.resident).is_none_or(|p| !p.is_active())
            || sim.get(self.resident).act != self.from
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
    Save(crate::saves::WriteIsland),
    Rover { station: Id, unload: bool, request: Option<sim_core::RoverRequest> },
    /// One more bag off the depot onto the bot's pile (`sim_core::bot_pile`).
    RoverPile(Id),
    /// This many of the pile's bags were left in the road, near this resident.
    RoverPileLeft(u8, Option<Id>),
    /// This resident saw a bag slide off; how many are still on top.
    RoverPileFell(Id, u8),
    /// The bot lifts a serving off this pot (`sim_core::hot_plate`).
    RoverPlate(u32),
    /// The bot holds its plate out to this resident.
    RoverServe(Id),
    /// How much of the open plate is on the road by now, in hundredths.
    RoverSlop(u8),
    /// The bot drove into this resident, hard or not (`sim_core::bot_knocks`).
    RoverKnock(Id, bool),
    /// The bot put the seals in the water in front of this watcher.
    RoverScaredSeals(Id),
    /// The bot drove up against this stuck town bot (`sim_core::town_bots`).
    TownBotShunt(usize, u64),
    /// Something really knocked this town bot onto its side.
    TownBotUpset(usize, sim_core::Struck),
    /// This town bot really ran into this resident; whether it floored them.
    TownBotBump(usize, Id, bool),
    /// The bot hit something solid hard enough to dent.
    RoverCrash,
    /// The bot pushed this bogged pickup's drive free at this minute
    /// (`sim_core::lifts`).
    RoverFreeTruck(u32, f64),
    /// The bot is down in this soft place, here (island coordinates),
    /// pointing so; and it is out again at this minute.
    RoverMire(usize, [f64; 3], f64),
    RoverUnmire(f64),
    /// The bot went through a shed wall: the home, the wall, centimetres
    /// along it, and whoever saw.
    RoverBreach(Id, u8, i16, Option<Id>),
    RoverShedMeet(u32),
    RoverShedAnswer(u32, bool),
    RoverShedBoard(u32, sim_core::Plank),
    /// The bot flew this many tenths of a metre and came down here; whether
    /// it left the old ramp, how it landed and who was near enough to see.
    RoverJump(u32, [f64; 2], bool, sim_core::Landing, Option<Id>),
    /// A crash tipped the plate out of the tray.
    RoverSpill,
    /// The driver took the wheel: depot talk about parts lying out
    /// on the island (`sim_core::bot_finds`).
    RoverHearsay,
    /// The visitor heard of a place, saw it or went there, and whether
    /// the bot stood there (`sim_core::wiki`).
    WikiLearn(String, sim_core::wiki::Known, sim_core::wiki::Lead, bool),
    /// The visitor found the tin under the cairn at this place.
    WikiTin(String),
    /// The visitor opened this page.
    WikiRead(String),
    /// The bot is beside this part in its wreck.
    RoverFindSeen(sim_core::Fit),
    /// The bot got this part onto its tray.
    RoverFindLift(sim_core::Fit),
    /// The part came off the tray and lies here.
    RoverFindDrop([f64; 2]),
    /// The bot handed the part on its tray in at the depot.
    RoverFindHome,
    /// A blast from the start-cart bottle.
    RoverHop,
    /// The bot asks the depot to beat its dents out.
    RoverMend,
    /// The wheels turned this many metres (`sim_core::bot_kit`).
    RoverRolled(u32),
    /// On or off the depot charging lead.
    RoverPlug(bool),
    /// Have a part fitted (true) or taken off at the depot.
    RoverFit(sim_core::Fit, bool),
    /// A new set of tyres at the depot.
    RoverTyres,
    /// Ask the depot to hose the bot down (`sim_core::bot_looks`).
    RoverWash,
    /// Leave the bot working by itself where it stands (`sim_core::bot_shift`),
    /// or with `None` take it back.
    RoverShift(Option<(sim_core::Waypoint, f64)>),
    /// Send the working bot to a room to wait, or tell it to carry on.
    RoverSend(Option<Id>),
    /// The driver has read what happened while they were away.
    RoverShiftRead,
    Rate(u32),
    /// Run at Max up to an absolute island minute, then pause.
    RunUntil(u64),
    WatchActivity(ActivityWatch),
    Step,
    /// Draw a resident's eye to a trouble (`sim_core::pointing`).
    PointOut(sim_core::pointing::Fix, Id),
    /// Whisper to a resident a thought of another (`sim_core::whisper`).
    Whisper(Id, sim_core::whisper::Nudge, Id, bool),
    /// Only run past steps the player has actually seen.
    NextWhisper(u32, usize),
    EndWhisper(u32),
    SkipWalk(u32),
    /// Something the observer does with a rod (`sim_core::angling`).
    Rod(RodCmd),
    RodPosition(Id, u64, Box<sim_core::angling::fight::Reel>),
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
    /// Throw this home's breaker lever, whichever way it stands
    /// (`sim_core::cords`).
    ThrowBreaker(Id),
    /// The bot drove through the cord run out from this home's reel.
    RoverSnagCord(Id),
    /// Find someone at this pursuit: at once if anyone is at it, otherwise
    /// by running the island flat out until someone starts.
    Seek(sim_core::pursuits::Pursuit),
    Promise(Promise),
    AdviseTrip(u32, sim_core::trek::Advice),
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
    Recast(Id, sim_core::angling::Bait, i8),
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
    Stretch(Id, u32),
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
    pub(crate) extra: Option<(usize, String)>,
    pub(crate) stretch: Option<(usize, u8)>,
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
    pub(crate) table: Option<String>,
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
    pub promise: Option<Promise>,
}

/// Stop on the conversation that makes a plan, or on that exact plan's
/// outcome. A missed meeting need not have a conversation at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Promise {
    /// Find a live trip, or wait for the next journal entry on a particular one.
    Trip(Option<(u32, usize)>),
    Invitation,
    Outcome(u32),
    LeftWaiting,
    Apology(u32),
    /// Someone looking round for a regular who is not there (`habits.rs`).
    Missed,
    /// That question, asked: the two talk, or it is let go.
    Asked(u32),
}

impl Promise {
    fn find(self, sim: &Sim) -> Option<(Id, u32)> {
        let now = sim.state().clock.now;
        let outcome = |m: &sim_core::meetup::Met| {
            let waited = m.absent.is_some_and(|(absent, _)| absent == m.who);
            (if waited { m.with } else { m.who }, m.serial)
        };
        match self {
            Self::Trip(after) => {
                let t = match after {
                    None => sim.treks().iter().find(|t| t.end.is_none())?,
                    Some((id, seen)) => sim.trek(id).filter(|t| t.steps.len() > seen || t.end.is_some())?,
                };
                Some((trip_actor(sim, t), t.serial))
            }
            Self::Invitation => sim.meetups().iter().rev()
                .take_while(|m| m.made == now)
                .find(|m| {
                    let (a, b) = (sim.get(m.who), sim.get(m.with));
                    !m.said.is_empty() && a.start == now && b.start == now
                        && a.partner == Some(m.with) && b.partner == Some(m.who)
                        && a.room == b.room && matches!(a.act, Act::Talk | Act::Assist)
                        && a.act == b.act
                })
                .map(|m| (m.who, m.serial)),
            Self::LeftWaiting => sim.meetups().iter().rev()
                .find(|m| m.end == Some((now, sim_core::meetup::End::StoodUp)))
                .map(outcome),
            Self::Apology(serial) => {
                let missed = sim.meetups().iter().find(|m| m.serial == serial)?;
                let (absent, _) = missed.absent?;
                if missed.mended {
                    // Carry the new appointment forward only if it was made
                    // to repair this particular broken promise.
                    let retry = sim.meetups().iter().find(|m| m.after == Some(serial));
                    Some((absent, retry.map_or(serial, |m| m.serial)))
                } else {
                    (now >= missed.end?.0 + 2 * 1440).then_some((absent, serial))
                }
            }
            Self::Outcome(serial) => sim.meetups().iter()
                .find(|m| m.serial == serial && m.end.is_some())
                .map(outcome),
            Self::Missed => sim.missed().filter(|m| m.at == now).last().map(|m| (m.by, m.serial)),
            Self::Asked(serial) => {
                let m = sim.missed().find(|m| m.serial == serial)?;
                // Asked this minute, or no longer carried.
                match m.asked {
                    Some((at, _)) => (at == now).then_some((m.by, serial)),
                    None => sim.wondering(m.by, m.who).is_none().then_some((m.by, serial)),
                }
            }
        }
    }
}

fn trip_actor(sim: &Sim, t: &sim_core::trek::Trek) -> Id {
    t.events.last().and_then(|&id| sim.state().event(id)).map_or(t.leader, |e| e.actor)
}

pub struct TripView {
    pub trip: sim_core::trek::Trek,
    pub others: Vec<(u32, String)>,
    pub line_event: Option<sim_core::Event>,
    pub actor: Id,
    pub title: String,
    pub gear: Vec<(sim_core::trek::Gear, bool)>,
    pub refusal: Option<String>,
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

/// The fatigue at which a resident's eyelids grow heavy (bed calls at about
/// a thousand).
pub(crate) const DROWSY: i32 = 700;

/// Emotion changes immediately, while mood absorbs it over several actions.
/// Keep the longer trend from drowning out a setback in an otherwise good day.
fn spirits(mood: i32, emotion: i32) -> f32 {
    let background = (mood as f32 / 24.).clamp(-1., 1.);
    let reaction = (emotion as f32 / 8.).clamp(-1., 1.);
    reaction + background * (1. - reaction.abs())
}

pub struct Pose {
    pub angling: Option<sim_core::angling::Angling>,
    pub icon_charge_caption: Option<&'static str>,
    pub road_patch: Option<sim_core::RoadPatchView>,
    pub clinic: Option<sim_core::ClinicRole>,
    pub roadside_position: Option<[f64; 3]>,
    pub wildwatch: Option<usize>,
    pub follows_sighting: bool,
    pub exercise: Option<sim_core::exercise::Exercise>,
    pub seat: Option<usize>,
    pub warming_up: bool,
    pub springs_soak: bool,
    pub hall_chair: Option<usize>,
    pub hall_warming: bool,
    pub stove_rest: bool,
    pub counter_joined: Option<sim_core::Minute>,
    pub ferry_lookout_waiting: bool,
    /// Waiting at a landing for the launch to `.0`, which casts off at `.1`.
    pub ferry_wait: Option<(Id, u64)>,
    /// Where Preview draws this standing resident. Actual seats and room
    /// capacity still belong to the simulation.
    /// At the rope beside the Hall yard, so on no bench.
    pub roped: bool,
    pub spot: Option<(usize, bevy::prelude::Vec3)>,
    pub activity_spot: Option<crate::occupancy::ActivitySpot>,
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
    /// Worn out enough for it to show in the face.
    pub drowsy: bool,
    /// Current feeling from downcast (-1) to elated (+1).
    pub spirits: f32,
    /// In good spirits over a talk or a meal: the eyes smile now and then.
    pub pleased: bool,
    pub partner: Option<Id>,
    pub family_care: Option<Id>,
    pub visit_peer: Option<Id>,
    pub hobby: Option<Id>,
    pub chore: Option<Id>,
    /// What the resident has taken out of doors at home
    /// (`sim_core::Doorstep`): the yard, not the room, is where they are.
    pub yard: Option<sim_core::Doorstep>,
    /// The corner they are working on, looking at or sitting out at
    /// (`sim_core::nook`), by its serial.
    pub nook: Option<(u32, sim_core::nook::Part)>,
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
    /// A workplace's material being walked to its store (`portage`).
    pub portage: Option<sim_core::WalkedHaul>,
    /// Staging rooms at either end of a drum delivery.
    pub cable_haul: Option<(Id, Id)>,
    /// Tools and packed meals in the resident's bag, from the kernel's own inventory.
    pub tools: usize,
    pub meals: usize,
    pub umbrella_open: bool,
    /// Trinkets the resident holds (item ids with a count above zero).
    pub trinkets: Vec<usize>,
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
}

#[derive(Default)]
pub(crate) struct Table {
    pub pots: Vec<sim_core::kitchen::Pot>,
    pub shortage: Option<String>,
}

fn tables(sim: &Sim) -> BTreeMap<Id, Table> {
    let mut tables = BTreeMap::<Id, Table>::new();
    let now = sim.state().clock.now;
    let mut finished = BTreeMap::new();
    for pot in &sim.kitchens().pots {
        if let Some(at) = pot.done {
            if at / 1440 == now / 1440 {
                finished.insert(pot.counter, pot);
            }
        } else {
            tables.entry(pot.counter).or_default().pots.push(pot.clone());
        }
    }
    for (&counter, table) in &mut tables {
        table.shortage = sim.table_short_line(counter);
    }
    // Keep the most recent finished dish available for inspection after the live ones.
    for (counter, pot) in finished {
        tables.entry(counter).or_default().pots.push(pot.clone());
    }
    tables
}

#[derive(Default)]
pub struct KitchenView {
    pub(crate) tables: BTreeMap<Id, Table>,
    /// A sentence and the person it leads to.
    pub(crate) mine: Vec<(String, Option<Id>)>,
    /// Bowls the selected resident carried to someone, or was brought,
    /// newest first (`sim_core::carried`).
    pub(crate) runs: Vec<sim_core::carried::Run>,
}

pub struct Frame {
    pub salt_stops: Vec<sim_core::SaltStop>,
    pub rover_loaded: bool,
    pub rover_pile: u8,
    /// The longest jump anybody has watched the bot land.
    pub rover_jump: Option<sim_core::Jump>,
    pub rover_deliveries: u64,
    pub rover_favors: Vec<sim_core::RoverFavor>,
    pub open_pots: Vec<sim_core::OpenPot>,
    pub meal_calls: Vec<sim_core::MealCall>,
    pub rover_meal: Option<sim_core::RoverMeal>,
    pub rover_meals: Vec<sim_core::MealFavor>,
    pub rover_word: sim_core::RoverWord,
    pub rover_dents: u8,
    /// Holes the bot has left in sheds (`sim_core::bot_shed`).
    pub rover_holes: Vec<sim_core::Hole>,
    pub rover_mends: u32,
    pub rover_bell: Option<sim_core::Bell>,
    pub rover_bench: Option<sim_core::Bench>,
    pub rover_grounded: Option<sim_core::Grounded>,
    pub rover_kit: sim_core::Kit,
    /// Old parts lying out on the island and what became of them.
    pub rover_finds: sim_core::Finds,
    /// What the visitor has found out about the island's places.
    pub wiki: Arc<sim_core::wiki::Wiki>,
    /// What people have left on the bot and who last cleaned it.
    pub rover_looks: sim_core::Looks,
    /// One line for each thing it wears: what, who and why.
    pub rover_wear: Vec<String>,
    /// The island's own delivery bots (`sim_core::town_bots`).
    pub town_bots: Vec<sim_core::TownBot>,
    /// The driver's bot left working by itself (`sim_core::bot_shift`).
    pub rover_shift: Option<sim_core::Shift>,
    /// Whoever is working at the depot and could fit a part.
    pub rover_mechanic: Option<Id>,
    pub(crate) whisper: WhisperView,
    /// What is going wrong now that one more person could put right, with
    /// who is near enough to be told, and the newest askings
    /// (`sim_core::pointing`).
    pub(crate) troubles: Vec<(sim_core::pointing::Trouble, Vec<sim_core::pointing::Near>)>,
    pub(crate) pointed: Vec<sim_core::pointing::Asked>,
    pub(crate) fishing: FishingView,
    pub(crate) range: RangeView,
    pub(crate) stove: StoveView,
    pub(crate) cups: CupsView,
    /// Who is at each pursuit this minute.
    pub pursuits: Vec<(sim_core::pursuits::Pursuit, Vec<Id>)>,
    /// What each resident is after this month (`sim_core::wishes`).
    pub wishes: Vec<Option<sim_core::wishes::Wish>>,
    /// The wishes the island remembers coming true, oldest first.
    pub granted: Vec<sim_core::wishes::Granted>,
    /// What is said of particular things (`sim_core::legends`), and the mug's serial.
    pub legends: Vec<sim_core::legends::Legend>,
    pub mug: Option<u32>,
    /// Icons that have stood down for want of company, with when
    /// (`sim_core::custom`), and the latest time somebody went and sat.
    pub quiet: Vec<(Id, sim_core::Minute)>,
    pub sat: Option<sim_core::custom::Sat>,
    /// A search in progress.
    pub seek: Option<Seek>,
    /// The plan picked by the last story search, through its closing shot.
    pub journey: Option<TripView>,
    pub filmed_plan: Option<sim_core::meetup::Met>,
    /// The latest search that found someone: a serial, what, and who.
    pub found: Option<(u64, sim_core::pursuits::Pursuit, Id)>,
    /// The latest search gave up without finding anyone.
    pub seek_failed: Option<sim_core::pursuits::Pursuit>,
    /// The observer is lending every resident a steadier hand.
    pub steady: bool,
    pub(crate) kitchen: KitchenView,
    pub(crate) plans: PlansView,
    pub(crate) inn_beds: Vec<Option<(Id, Id)>>,
    pub(crate) beds: Vec<crate::hydroponics::BedFrame>,
    pub cold_stores: Vec<Option<ColdStore>>,
    /// Rooms in Reach homes, whose lamps hang off the Workshop feeder.
    pub home_circuit: Vec<bool>,
    pub room_heat: Vec<Option<sim_core::thermal::RoomHeat>>,
    /// Each Reach home hall's appliances as the sim reads them now.
    pub home_appliances: Vec<Option<Vec<sim_core::power::Reading>>>,
    pub ferry_launch: sim_core::ferry_parts::Launch,
    /// Suppers older residents shared with neighbours, and who came back.
    pub welcomes: Vec<sim_core::welcome::Welcome>,
    pub charging_docks: u64,
    pub reach_power: sim_core::power::Grid,
    pub chase: Option<crate::school::Chase>,
    pub last_match: Option<Arc<sim_core::field_game::tape::Tape>>,
    pub field_game: Option<sim_core::field_game::FieldGame>,
    pub tug: Option<sim_core::tug::TugOfWar>,
    pub ring: Option<sim_core::ring::Ring>,
    /// Camps of trips out on the island, and the cold rings of old ones.
    pub camps: Vec<sim_core::trek::Camp>,
    /// Who was not where they always are, and who noticed
    /// (`sim_core::habits`): the ones let go or asked, then the open ones.
    pub missed: Vec<sim_core::habits::Missed>,
    /// What was set down on a strand and the tide came for (`tideline`).
    pub tidelines: Vec<sim_core::tideline::SetDown>,
    /// Corners made over for someone, as far as each has got.
    pub nooks: Vec<sim_core::nook::Nook>,
    /// Armfuls of shopping that went down in the lane (`spill`), and
    /// everyone out with an armful now, with the units in it.
    pub spills: Vec<sim_core::spill::Spill>,
    /// Umbrellas the wind had a go at (`gust`).
    pub gusts: Vec<sim_core::gust::Gust>,
    /// Hauled loads that got away on a hill (`runaway`), while they are
    /// still worth playing.
    pub runaways: Vec<sim_core::runaway::Runaway>,
    /// Gulls that went for somebody's dinner out of doors (`snatch`).
    pub snatches: Vec<sim_core::snatch::Snatch>,
    /// Tails that came round into somebody (`sweep`), and whose tails
    /// have a red rag tied on.
    pub sweeps: Vec<sim_core::sweep::Sweep>,
    /// Launches that eased off under somebody stepping ashore (`gangway`).
    pub gangways: Vec<sim_core::gangway::Gap>,
    /// Baskets of fish hauled up a pier (`landing`): the ones still being
    /// played, and the rest of today's for the board by the scale.
    pub baskets: Vec<sim_core::landing::Basket>,
    /// Slides on the lanes that the thaw has not had (`ice`), the runs
    /// at them still worth playing, and passers-by who found one.
    pub slides: Vec<sim_core::ice::Slide>,
    pub slide_goes: Vec<sim_core::ice::Go>,
    pub slide_slips: Vec<sim_core::ice::Slip>,
    /// Blankets that are down (`picnic`), the corners the wind has had
    /// lately, and the stones left where one lay, by place.
    pub picnics: Vec<sim_core::picnic::Picnic>,
    pub picnic_flaps: Vec<sim_core::picnic::Flap>,
    pub picnic_stones: Vec<(usize, u8)>,
    /// Millimetres of ice on still water at sea level, 100, 250 and 500 m.
    pub ice_mm: [f32; 4],
    /// Who has a red rag tied to their tail. Not drawn yet.
    #[allow(dead_code)]
    pub tail_rags: Vec<Id>,
    /// Who is coming level with whom on the lane, and what each does
    /// about it (`passing`).
    pub passes: Vec<sim_core::passing::Pass>,
    /// The stand's pickups, and the drives the island still remembers
    /// with whom each stopped for (`lifts`).
    pub trucks: Vec<sim_core::lifts::Truck>,
    pub lift_runs: Vec<sim_core::lifts::Run>,
    /// Every soft place in the long roads as it is now, and the bot if
    /// it is down in one (`sim_core::lifts::soft`).
    pub mires: Vec<sim_core::lifts::Mire>,
    pub rover_mired: Option<sim_core::lifts::Mired>,
    /// The island's bicycles, the stretch each ridden one is on laid out
    /// as the island rides it, the spills still worth playing and the
    /// bends somebody has come off at (`cycling`).
    pub bikes: Vec<sim_core::cycling::Bike>,
    pub bike_lays: Vec<Option<Arc<sim_core::cycling::Lay>>>,
    pub bike_spills: Vec<sim_core::cycling::Spill>,
    pub bike_corners: Vec<sim_core::cycling::Corner>,
    pub armfuls: Vec<(Id, Vec<Id>)>,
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
    /// Doors dug or buried and the figures standing in the snow (`snow.rs`).
    pub snow_scene: sim_core::SnowScene,
    /// House breakers and the long cords run out from them (`cords.rs`).
    pub cord_scene: sim_core::CordScene,
    /// Rooms of a home whose own breaker is off.
    pub breaker_dark: Vec<bool>,
    pub(crate) air: [sim_core::AirConditions; sim_core::AIR_HEIGHTS.len()],
    pub wildlife: Vec<(sim_core::ecology::Habitat, sim_core::ecology::Visibility)>,
    /// The depot's shared vehicles, parked or out on a shop's road.
    pub freight: Vec<sim_core::FreightTruck>,
    pub parcels: Vec<sim_core::ParcelView>,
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
    pub minute: u64,
    pub fraction: f64,
    pub created: Instant,
    /// Set on a take (`takes`): when its showing began, so the minute it
    /// holds plays out in real time each time it is shown.
    pub take_clock: Option<Mutex<Instant>>,
    pub speed: u32,
    pub resume_speed: u32,
    pub stop_at: Option<u64>,
    pub activity_watch: Option<ActivityWatch>,
    pub achieved: f64,
    pub cost: f64,
    pub total: u64,
    pub poses: Vec<Pose>,
    /// Today's birthday supper: whose it is, its table, who came and who missed it.
    pub birthday: Option<sim_core::BirthdayTable>,
    pub household_hands: Vec<[Option<usize>; 2]>,
    /// Each home's floor, dishes and water butt (`sim_core::Upkeep`), for
    /// the muck, the dish stack and the butt drawn in the room.
    pub upkeep: Vec<(Id, sim_core::Upkeep)>,
    pub workshop_drills: Vec<sim_core::ThingRecord>,
    pub field_tools: Vec<sim_core::ThingRecord>,
    /// Item, place and remaining uses of each workplace-owned tool that `work_tools` draws.
    pub work_tools: Vec<(usize, sim_core::Place, i32)>,
    /// The relay yard's cable stand and the cooperative's net loft.
    pub workbenches: Vec<crate::workbenches::Bench>,
    pub events: Vec<Event>,
    pub lost_story_events: Vec<Event>,
    lost_story_id: Option<u64>,
    pub focus: (Id, Agent),
    pub needs: [(&'static str, i32); 7],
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
    pub garment_soil: BTreeMap<u32, sim_core::wash_house::Soil>,
    pub wash_house: Option<sim_core::wash_house::WashHouseView>,
    pub feuds: Vec<Id>,
    /// The island chronicle, grouped by season, week and day. Shared, and
    /// rebuilt on the sim thread only when the history moves (see `BookCache`).
    pub chronicle: Arc<crate::chronicle::Book>,
    /// The island's stories and the asked-for resident's days, folded from
    /// every event as it is written (see `TaleCache`).
    pub tales: Arc<crate::chronicle::stories::Tales>,
    pub stock: Vec<usize>,
    pub specialty_shops: Vec<(Id, bool)>,
    pub staffed_retail: Vec<(Id, Id)>,
    pub resources: Vec<sim_core::ResourceStock>,
    /// Actual named boats, not decorative hulls placed by the renderer.
    pub vessels: Vec<sim_core::ThingRecord>,
    /// Current whereabouts of portable objects and other objects with histories.
    pub(crate) storied_objects: Vec<sim_core::ThingRecord>,
    pub(crate) reserved_objects: BTreeSet<u32>,
    pub bay_cargo: Vec<BayCargo>,
    /// Groceries, household supplies and equipment on hand in each
    /// container: (container, item, count), only the stacks that are not
    /// empty, plus one entry per stored item thing.
    pub stores: Vec<(usize, usize, usize)>,
    /// A ferry consignment set down in the Island store and being stacked:
    /// its bags stand on the stockroom pallet until the last of them goes on
    /// the shelf.
    pub store_stack: Option<sim_core::StoreStack>,
    /// The lost thing being followed (or the last one returned), its name and
    /// where it is now.
    pub lost: Option<(sim_core::LostFind, String, sim_core::Place)>,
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
/// Slow-changing values reused across published frames.
#[derive(Default)]
pub(crate) struct FrameCache {
    snow_slot: Option<u64>,
    snow: [f32; SNOW_LEVELS],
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
        let yards = s.doorsteps();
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
                let road_patch = s.road_patch_view(p.id);
                let spirits = spirits(a.mood, a.emotion);
                Pose {
                    icon_charge_caption: if p.machine.is_some() && s.icon_quiet(p.id).is_some() {
                        // Stood down for want of company (`sim_core::custom`).
                        Some("Gone quiet")
                    } else if p.machine.is_some()
                        && sim_core::icon_power::feeder(&d.rooms[p.home].key).is_some()
                    {
                        if sim_core::icon_power::charging(d, p, a, &s.state().power) {
                            Some("Charging")
                        } else if let Some(key) = sim_core::icon_power::docked(d, p, a) {
                            if s.state().power.dock_powered(key) {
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
                    angling: a.angling,
                    road_patch,
                    clinic: s.clinic_role(p.id),
                    roadside_position: s.roadside_position(p.id),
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
                    counter_joined: a.counter_wait.as_ref().map(|wait| wait.joined),
                    ferry_lookout_waiting: d.rooms[a.room].key == "kitt-ferry"
                        && a.crowd_wait
                            .is_some_and(|wait| d.ferry_between(a.room, wait.next).is_some()),
                    ferry_wait: a.crowd_wait.filter(|_| a.act == Act::Wait).and_then(|wait| {
                        Some((wait.next, s.ferry_sailing_at(a.room, wait.next)?))
                    }),
                    roped: s.at_ring(p.id),
                    spot: None,
                    activity_spot: None,
                    carrying_for: a.carrying.map(|c| (c.to, c.took.is_some())),
                    meeting: s.meeting_whom(p.id),
                    voyage: s.voyage(p.id),
                    target: a.target,
                    dest,
                    decided: a.decided,
                    act: a.act,
                    drowsy: a.fatigue >= DROWSY,
                    spirits,
                    pleased: spirits >= 0.5 && a.emotion >= 0 && matches!(a.act, Act::Talk | Act::Eat),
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
                    yard: yards.get(p.id).copied().flatten(),
                    nook: s.nook_part(p.id).map(|(n, part)| (n.serial, part)),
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
                    portage: s.walked_haul(p.id).filter(|h| {
                        s.state().data.resources[h.resource].key != "salvaged-cable"
                    }),
                    cable_haul: a
                        .carried
                        .filter(|c| {
                            c.recipe.is_none()
                                && s.state().data.resources[c.resource].key == "salvaged-cable"
                        })
                        .map(|c| (c.from, c.to)),
                    tools: held(&s.state().data, &a.inventory, "tool"),
                    meals: held(&s.state().data, &a.inventory, "meal"),
                    // Nobody drives, rides in the back or pushes under one.
                    umbrella_open: s.open_umbrella(p.id).is_some() && !s.in_truck(p.id),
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
        let freight = s.freight_fleet();
        Self {
            inn_beds: (0..s.state().data.people.len())
                .map(|i| s.inn_bed(i))
                .collect(),
            beds: crate::hydroponics::BedFrame::read(s),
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
            charging_docks: s.icon_dock_load(),
            reach_power: s.state().power.clone(),
            chase: s.school().tag.clone().map(crate::school::Chase::new),
            last_match: s.last_match(),
            field_game: s.field_game(),
            tug: s.tug(),
            ring: s.ring(),
            camps: s.camps(),
            missed: s.missed().cloned().collect(),
            tidelines: s.tidelines().to_vec(),
            nooks: s.nooks().to_vec(),
            spills: s.spills().to_vec(),
            gusts: s.gusts().to_vec(),
            runaways: {
                let now = s.state().clock.now;
                s.runaways().iter().filter(|x| now <= x.until + 4).cloned().collect()
            },
            snatches: {
                // Only the ones still worth playing: the rest is history.
                let now = s.state().clock.now;
                s.snatches().iter().filter(|x| now <= x.at + 60).cloned().collect()
            },
            sweeps: {
                // Only the ones still worth playing: the rest is history.
                let now = s.state().clock.now;
                s.sweeps().iter().filter(|x| now <= x.at + 12).cloned().collect()
            },
            gangways: {
                let now = s.state().clock.now;
                s.gangway_gaps().iter().filter(|x| now <= x.at + 10).cloned().collect()
            },
            baskets: {
                let now = s.state().clock.now;
                s.baskets().iter().filter(|x| now <= x.at + 12 || x.at / 1440 == now / 1440).cloned().collect()
            },
            slides: s.slides().iter().filter(|x| x.gone.is_none()).cloned().collect(),
            slide_goes: {
                let now = s.state().clock.now;
                s.slide_goes().iter().filter(|x| now <= x.at + 3).cloned().collect()
            },
            slide_slips: {
                let now = s.state().clock.now;
                s.slide_slips().iter().filter(|x| now <= x.at + 3).cloned().collect()
            },
            picnics: s.picnics().iter().filter(|x| x.open()).cloned().collect(),
            picnic_flaps: {
                let now = s.state().clock.now;
                s.picnic_flaps().iter().filter(|x| x.down.is_none_or(|d| now <= d + 1)).cloned().collect()
            },
            picnic_stones: s.picnic_stones().iter().map(|(&room, &n)| (room, n)).collect(),
            ice_mm: s.ice_mm(),
            tail_rags: s.tail_rags().iter().map(|r| r.who).collect(),
            passes: s.passes().to_vec(),
            trucks: s.trucks().to_vec(),
            lift_runs: s.lift_runs().to_vec(),
            mires: s.mires(),
            rover_mired: s.rover_mired().copied(),
            bikes: s.bikes().to_vec(),
            bike_lays: s.bikes().iter().map(|b| b.leg.as_ref().map(|leg| Arc::new(s.bike_lay(leg)))).collect(),
            bike_spills: {
                let now = s.state().clock.now;
                s.bike_spills().iter().filter(|x| now <= x.at + 12).cloned().collect()
            },
            bike_corners: s.bike_corners().to_vec(),
            armfuls: s.armfuls(),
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
            snow_scene: s.snow_scene(),
            cord_scene: s.cord_scene(),
            breaker_dark: (0..s.state().data.rooms.len())
                .map(|room| s.breaker_off(room))
                .collect(),
            freight,
            parcels: s.parcels().collect(),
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
            wildlife: s
                .wildlife_habitats()
                .iter()
                .map(|&site| (site, s.wildlife_visibility(site)))
                .collect(),
            minute: s.state().clock.now,
            fraction: 0.,
            created: Instant::now(),
            take_clock: None,
            speed: 0,
            resume_speed: 10,
            stop_at: None,
            activity_watch: None,
            achieved: 0.,
            cost: 0.,
            total: s.state().stats.events,
            poses,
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
            work_tools,
            workbenches,
            events,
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
            focus: (selected, s.get(selected).clone()),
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
            feuds: s.feuds(selected),
            chronicle: Default::default(),
            tales: Default::default(),
            salt_stops: s.salt_stops(),
            rover_loaded: s.state().rover_loaded,
            rover_pile: s.state().rover_pile,
            rover_jump: s.state().rover_jump.clone(),
            rover_deliveries: s.state().rover_deliveries,
            rover_favors: s.state().rover_favors.clone(),
            open_pots: s.open_pots(),
            meal_calls: s.meal_calls(),
            rover_meal: s.state().rover_meal,
            rover_meals: s.state().rover_meals.clone(),
            rover_word: s.state().rover_word.clone(),
            rover_dents: s.state().rover_dents,
            rover_holes: s.state().rover_holes.clone(),
            rover_mends: s.state().rover_mends,
            rover_bell: s.state().rover_bell,
            rover_bench: s.state().rover_bench,
            rover_grounded: s.state().rover_grounded,
            rover_kit: s.state().rover_kit.clone(),
            rover_finds: s.state().rover_finds.clone(),
            wiki: Arc::new(s.state().wiki.clone()),
            rover_looks: s.state().rover_looks.clone(),
            rover_wear: s.state().rover_looks.worn.iter().map(|k| s.keepsake_line(k)).collect(),
            town_bots: s.town_bots().to_vec(),
            rover_shift: s.rover_shift().cloned(),
            rover_mechanic: s.rover_mechanic(),
            stock: s.state().stock.clone(),
            specialty_shops: (0..s.state().data.rooms.len())
                .filter_map(|room| s.retail_open(room).map(|open| (room, open)))
                .collect(),
            staffed_retail: (0..s.state().data.rooms.len())
                .filter(|&room| s.retail_open(room) == Some(true))
                .filter_map(|room| s.shop_worker(room).map(|worker| (room, worker)))
                .collect(),
            resources: s.state().resources.clone(),
            kitchen: KitchenView {
                tables: tables(s),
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
                            extra: s.stove_extra(p.serial),
                            stretch: p.stretch,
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
                    table: s.last_pot(selected).filter(|p| p.marks.len() == 2).map(|p| {
                        let outcome = match p.stretch {
                            Some((extra, 0)) => format!("Balanced the salt with {extra} more servings. "),
                            Some((extra, _)) => format!("Made {extra} extra servings. "),
                            None => String::new(),
                        };
                        let mut report = outcome + &p.table_report(d, s.state().clock.now).unwrap_or_default();
                        if let Some(i) = p.last_served {
                            report.push_str(&format!(" {} took the last serving.", d.people[i].name));
                        }
                        report
                    }),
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
                // The listening row uses live pairs, including talks already under way.
                .filter(|p| *p != sim_core::pursuits::Pursuit::Conversation)
                .map(|p| (p, s.pursuing(p)))
                .collect(),
            wishes: s.wishes().to_vec(),
            granted: s.wishes_granted().cloned().collect(),
            legends: s.legends().iter().filter(|l| l.name.is_some()).cloned().collect(),
            mug: s.world_mug(),
            quiet: s.quiet_icons().map(|(i, q)| (i, q.noticed)).collect(),
            sat: s.sittings().last().cloned(),
            seek: None,
            steady: s.steady_hand(),
            filmed_plan: None,
            journey: None,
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
            troubles: s
                .troubles()
                .into_iter()
                .map(|t| {
                    let near = s.within_call(t.fix);
                    (t, near)
                })
                .collect(),
            pointed: s.pointed().iter().rev().take(4).rev().cloned().collect(),
            whisper: WhisperView {
                watching: None,
                choices: s.whisper_choices(selected),
                block: s.whisper_block(selected),
                told: s.whispers().iter().cloned().collect(),
                note: None,
            },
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
            let since = self.take_clock.as_ref().map_or(self.created, |clock| *clock.lock().unwrap());
            since.elapsed().as_secs_f64() * self.speed as f64 / 60.
        };
        self.minute as f64 + (self.fraction + dt).min(1.)
    }
}
type PublishedFrame = (Arc<Frame>, Arc<Content>);

#[derive(Resource)]
pub struct Feed {
    pub seed: u64,
    pub data: Arc<Content>,
    pub network: Arc<sim_core::geography::network::RoadNetwork>,
    /// The one ground every thing in the scene stands on.
    pub ground: crate::terrain::Surface,
    pub view: Arc<Frame>,
    pub fleet: crate::ferry::Fleet,
    pub service_arrivals: std::collections::HashMap<Id, crate::services::Arrival>,
    /// People standing still for the delivery bot, by resident.
    pub halts: crate::rover::Halts,
    /// People out at a shop's pad for what the bot is bringing, by resident.
    pub takers: crate::rover::Takers,
    /// People walking into a scene being shown again (`screening`).
    pub entrances: crate::screening::Entrances,
    /// People pushed off their balance, by resident.
    pub tumbles: crate::tumble::Tumbles,
    /// What they let go of when they went over, and where it lies.
    pub dropped: crate::dropped::Dropped,
    /// The island's own delivery bots as bodies in the street.
    pub bots: crate::town_bots::Bodies,
    /// The built roads, once laid: what wheels and feet stand on there.
    pub roads: Arc<std::sync::OnceLock<Arc<crate::roadbed::RoadBed>>>,
    pub input: SyncSender<Cmd>,
    /// Spoken moments kept whole, to be shown again (`takes`).
    pub takes: Arc<Mutex<Takes>>,
    /// The take on screen instead of the live island, while a story is
    /// being shown again (`screening`).
    pub screened: Option<Take>,
    latest: Arc<Mutex<PublishedFrame>>,
}
impl Feed {
    pub fn refresh(&mut self) {
        // Don't stop drawing if the simulation is publishing right now.
        // Keep the old frame and try again on the next draw.
        let shown = match &self.screened {
            Some(take) => Some((take.frame.clone(), take.data.clone())),
            None => self.latest.try_lock().ok().map(|published| published.clone()),
        };
        if let Some((view, data)) = shown {
            let took = !Arc::ptr_eq(&self.view, &view);
            if took {
                let mut arrivals = std::mem::take(&mut self.service_arrivals);
                crate::services::arrivals(self, &view, &mut arrivals);
                self.service_arrivals = arrivals;
            }
            (self.view, self.data) = (view, data);
        }
        self.fleet.refresh(&self.data, &self.view);
    }
    /// The curated village at `minute`: the fixture preview tests pin to.
    /// The app itself opens on the full `sim_core::ISLAND` roster.
    #[cfg(test)]
    pub fn at(seed: u64, minute: u64) -> Self {
        Self::from_sim(seed, Sim::new(seed, VILLAGE), minute)
    }

    pub fn from_sim(seed: u64, sim: Sim, minute: u64) -> Self {
        Self::opened(seed, sim, minute, false)
    }

    /// The same, keeping takes of the last day before `minute`, so the
    /// stories already in the Chronicle when the game opens can be shown.
    pub fn from_sim_filmed(seed: u64, sim: Sim, minute: u64) -> Self {
        Self::opened(seed, sim, minute, true)
    }

    fn opened(seed: u64, mut sim: Sim, minute: u64, film: bool) -> Self {
        let mut tales = crate::chronicle::stories::TaleCache::new(&sim);
        let takes = Mutex::new(Takes::default());
        let (mut cache, mut claims) = (FrameCache::default(), crate::occupancy::Claims::default());
        let mut data = Arc::new(sim.state().data.clone());
        let mut filming = takes::Filming::default();
        // Read along with a pre-advanced Preview so early social exchanges do
        // not fall out of the event ring before the observer can record them.
        while sim.state().clock.now < minute {
            let end = minute.min(sim.state().clock.now + 60);
            if film {
                if filming.seen == 0 {
                    filming = takes::Filming::from(&sim);
                }
                // Before the last day only word going round is kept.
                let near = end + takes::OPENING_REACH > minute;
                let gap = Some(if near { takes::OPENING_GAP } else { takes::WORD_ONLY });
                filming.advance(&mut sim, end, gap, 0, &mut cache, &mut claims, &mut data, &takes);
            } else {
                sim.advance(end);
            }
            tales.absorb(&sim);
        }
        Self::from_ready(seed, sim, tales, takes.into_inner().unwrap_or_default())
    }

    /// Starts Preview on a world already advanced to its opening minute, with a
    /// story cache that read every step of the way there.
    pub(crate) fn from_ready(
        seed: u64,
        mut sim: Sim,
        mut tales: crate::chronicle::stories::TaleCache,
        mut kept: Takes,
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
        kept.keep(&first.tales.published().flat_map(|t| t.cited.iter().copied()).collect());
        let view = Arc::new(first);
        // Publish the frame with its matching content; a newer frame can
        // replace it before Preview reads it without skipping any sim actions.
        let latest = Arc::new(Mutex::new((view.clone(), data.clone())));
        let mut live_data = data.clone();
        let output = latest.clone();
        let takes = Arc::new(Mutex::new(kept));
        let filmed = takes.clone();
        let (input, rx) = mpsc::sync_channel(32);
        let initial_speed = view.resume_speed;
        thread::spawn(move || {
            let mut selected = 0;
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
            let mut filmed_plan = None;
            let mut journey = None;
            let mut refusal = None;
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
            // What has been looked at for takes, and the stories whose takes
            // were last held on to.
            let mut filming = takes::Filming::from(&sim);
            let mut film_told: Option<Arc<crate::chronicle::stories::Tales>> = None;
            loop {
                let mut dirty = false;
                let mut steps = 0;
                loop {
                    match rx.try_recv() {
                        Ok(Cmd::Save(request)) => request.finish(&sim),
                        Ok(c) => {
                            // The player already sees the live rod. Publishing the whole
                            // village for each movement of the reel would waste a frame.
                            dirty |= !matches!(c, Cmd::RodPosition(..));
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
                                | Cmd::Life(_) | Cmd::Steady(_))
                                && !matches!(c, Cmd::Select(i) if i == selected)
                            {
                                story = None;
                                speed = 0;
                            }
                            // A café turn holds the clock, including the final board.
                            // Leaving returns both seats to ordinary island time.
                            if table_hand.is_some() && matches!(c,
                                Cmd::LeaveTable | Cmd::Promise(_) | Cmd::Seek(_) | Cmd::Rate(1..) | Cmd::Step
                                | Cmd::WatchActivity(_) | Cmd::RunUntil(_))
                                || table_hand.is_some_and(|i| matches!(c, Cmd::Select(j) if j != i))
                            {
                                table_hand = None;
                                speed = resume_speed.min(60);
                            }
                            match c {
                                Cmd::Save(_) => unreachable!(),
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
                                Cmd::SkipWalk(id) => {
                                    if let Some(w) = &mut story
                                        && w.serial == id && speed != 0
                                    {
                                        w.skip_walk = true;
                                        speed = w.speed(&sim);
                                    }
                                }
                                Cmd::PointOut(fix, who) => {
                                    let _ = sim.point_out(fix, who);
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
                                Cmd::RodPosition(i, seed, reel) => {
                                    sim.rod_position(i, seed, *reel);
                                    continue;
                                }
                                Cmd::Rod(rod) => {
                                    rod_note = None;
                                    match rod {
                                        RodCmd::Suggest(i) => {
                                            rod_note =
                                                sim.suggest_fishing(i).err().map(|why| (i, why));
                                        }
                                        RodCmd::Take(i) => {
                                            rod_note = sim.take_rod_at(i, fraction as f32).err().map(|why| (i, why));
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
                                            if let RodCmd::Recast(i, bait, aim) = rod {
                                                rod_note = sim.cast_at(i, bait, aim).err().map(|why| (i, why));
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
                                        StoveCmd::Stretch(i, serial) => {
                                            stove_note = sim.stove_stretch(i, serial).err().map(|why| (i, why));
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
                                Cmd::ThrowBreaker(home) => {
                                    sim.throw_breaker(home);
                                }
                                Cmd::RoverSnagCord(reel) => {
                                    sim.rover_pulls_cord(reel);
                                }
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
                                Cmd::Rover { station, unload, request } => {
                                    sim.rover_run(station, unload, request);
                                }
                                Cmd::RoverPile(station) => {
                                    sim.rover_pile_take(station);
                                }
                                Cmd::RoverPileLeft(bags, by) => {
                                    sim.rover_pile_left(bags, by);
                                }
                                Cmd::RoverPileFell(who, aboard) => {
                                    sim.rover_pile_fell(who, aboard);
                                }
                                Cmd::RoverPlate(pot) => {
                                    sim.rover_meal_take(pot);
                                }
                                Cmd::RoverServe(who) => {
                                    sim.rover_meal_give(who);
                                }
                                Cmd::RoverSlop(spilt) => {
                                    sim.rover_meal_slop(spilt);
                                }
                                Cmd::RoverKnock(who, hard) => {
                                    sim.rover_knock(who, hard);
                                }
                                Cmd::RoverScaredSeals(who) => {
                                    sim.rover_scared_seals(who);
                                }
                                Cmd::TownBotShunt(k, at) => {
                                    if sim.town_bots().get(k).and_then(|b| b.trip.as_ref())
                                        .and_then(|t| t.snag).is_some_and(|s| s.at == at)
                                    {
                                        sim.town_bot_shunt(k);
                                    }
                                }
                                Cmd::TownBotUpset(k, by) => {
                                    sim.town_bot_upset(k, by);
                                }
                                Cmd::TownBotBump(k, who, hard) => {
                                    sim.town_bot_bump(k, who, hard);
                                }
                                Cmd::RoverJump(far, landed, ramp, how, seen_by) => {
                                    sim.rover_jump(far, landed, ramp, how, seen_by);
                                }
                                Cmd::RoverCrash => {
                                    sim.rover_crash();
                                }
                                Cmd::RoverFreeTruck(serial, at) => {
                                    sim.rover_frees_truck(serial, at);
                                }
                                Cmd::RoverMire(spot, at, heading) => {
                                    sim.rover_mires(spot, at, heading);
                                }
                                Cmd::RoverUnmire(at) => {
                                    sim.rover_unmires(at);
                                }
                                Cmd::RoverBreach(home, wall, along, saw) => {
                                    sim.rover_breach(home, wall, along, saw);
                                }
                                Cmd::RoverShedMeet(id) => {
                                    sim.rover_shed_meet(id);
                                }
                                Cmd::RoverShedAnswer(id, yes) => {
                                    sim.rover_shed_answer(id, yes);
                                }
                                Cmd::RoverShedBoard(id, plank) => {
                                    sim.rover_shed_board(id, plank);
                                }
                                Cmd::RoverSpill => {
                                    sim.rover_spill();
                                }
                                Cmd::RoverHearsay => {
                                    sim.rover_hearsay(None);
                                }
                                Cmd::RoverFindSeen(fit) => {
                                    sim.rover_find_seen(fit);
                                }
                                Cmd::WikiLearn(page, known, lead, driven) => {
                                    sim.wiki_learn(&page, known, lead, driven);
                                }
                                Cmd::WikiTin(page) => {
                                    sim.wiki_tin(&page);
                                }
                                Cmd::WikiRead(page) => {
                                    sim.wiki_read(&page);
                                }
                                Cmd::RoverFindLift(fit) => {
                                    sim.rover_find_lift(fit);
                                }
                                Cmd::RoverFindDrop(at) => {
                                    sim.rover_find_drop(at);
                                }
                                Cmd::RoverFindHome => {
                                    sim.rover_find_home();
                                }
                                Cmd::RoverHop => {
                                    sim.rover_hop();
                                }
                                Cmd::RoverMend => {
                                    sim.rover_mend();
                                }
                                Cmd::RoverRolled(metres) => {
                                    sim.rover_rolled(metres);
                                }
                                Cmd::RoverPlug(on) => {
                                    sim.rover_plug(on);
                                }
                                Cmd::RoverFit(fit, on) => {
                                    if on {
                                        sim.rover_fit(fit);
                                    } else {
                                        sim.rover_unfit(fit);
                                    }
                                }
                                Cmd::RoverTyres => {
                                    sim.rover_tyres();
                                }
                                Cmd::RoverWash => {
                                    sim.rover_wash();
                                }
                                Cmd::RoverShift(Some((at, heading))) => {
                                    sim.rover_shift_start(at, heading);
                                }
                                Cmd::RoverShift(None) => {
                                    sim.rover_shift_end();
                                }
                                Cmd::RoverSend(room) => {
                                    sim.rover_shift_send(room);
                                }
                                Cmd::RoverShiftRead => {
                                    sim.rover_shift_clear();
                                }
                                Cmd::AdviseTrip(id, advice) => {
                                    if journey == Some(id) {
                                        refusal = sim.trek_advise(id, advice).err();
                                        tales.absorb(&sim);
                                    }
                                }
                                Cmd::JoinTable(_) | Cmd::Promise(_) | Cmd::Seek(_) => {
                                    let promise = if let Cmd::Promise(p) = c { Some(p) } else { None };
                                    if let Some(Promise::Outcome(id)) = promise
                                        && !sim.meetups().iter().any(|m| m.serial == id && m.end.is_none())
                                    {
                                        continue;
                                    }
                                    if let Some(Promise::Apology(id)) = promise
                                        && !sim.meetups().iter().any(|m| m.serial == id && m.absent.is_some() && !m.mended)
                                    {
                                        continue;
                                    }
                                    if let Some(Promise::Asked(id)) = promise
                                        && !sim.missed().any(|m| m.serial == id && m.asked.is_none())
                                    {
                                        continue;
                                    }
                                    let pursuit = match c {
                                        Cmd::Seek(p) => p,
                                        Cmd::Promise(_) => sim_core::pursuits::Pursuit::Conversation,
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
                                        promise,
                                        since: now,
                                        deadline: now + match promise {
                                            Some(Promise::Trip(None)) => 14,
                                            Some(Promise::Trip(Some(_))) => 5,
                                            // Habits take a week to form.
                                            Some(Promise::Missed) => 7,
                                            _ => SEEK_DAYS,
                                        } * 1440,
                                    });
                                    stop_at = None;
                                    activity_watch = None;
                                    if pursuit == sim_core::pursuits::Pursuit::BoardGame {
                                        rod_prev = None;
                                        speed = 0;
                                        steps = 0;
                                    }
                                    if pursuit == sim_core::pursuits::Pursuit::Conversation
                                        || sim.pursuing(pursuit).is_empty()
                                    {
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
                    if let Some(watch) = activity_watch {
                        steps = u64::from(!watch.finished(&sim));
                    } else if let Some(search) = seek {
                        // Land on the first pass, even for an odd-minute kickoff.
                        use sim_core::pursuits::Pursuit;
                        steps = match search.pursuit {
                            Pursuit::FieldGame | Pursuit::Ring | Pursuit::Conversation => 1,
                            _ => 2,
                        };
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
                    let end = sim.state().clock.now + steps;
                    let fast = speed == u32::MAX;
                    // A long skip is lived through, not filmed, until its last days.
                    let far = fast && stop_at.is_some_and(|target| target > end + takes::FAST_REACH);
                    // A long skip is lived through, not filmed, until its last
                    // days; in its last week word going round is kept.
                    if far && stop_at.is_some_and(|target| target > end + takes::WORD_REACH) {
                        sim.advance(end);
                        filming.skipped(&sim);
                    } else {
                        let gap = if far { Some(takes::WORD_ONLY) } else { fast.then_some(takes::FAST_GAP) };
                        filming.advance(
                            &mut sim, end, gap, selected, &mut cache, &mut claims, &mut live_data, &filmed,
                        );
                    }
                    cost = start.elapsed().as_secs_f64() * 1e6 / steps as f64;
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
                    let hit = match k.promise {
                        Some(p) => p.find(&sim).map(|(who, id)| (who, Some(id))),
                        None => sim.pursuing(k.pursuit).first().map(|&who| (who, None)),
                    };
                    if let Some((who, plan)) = hit {
                        refusal = None;
                        if matches!(k.promise, Some(Promise::Trip(_))) {
                            journey = plan;
                            filmed_plan = None;
                        } else if matches!(k.promise, Some(Promise::Missed | Promise::Asked(_))) {
                            // A habit's serial is not a meeting's.
                            journey = None;
                            filmed_plan = None;
                        } else {
                            journey = None;
                            filmed_plan = plan.map(|id| (id, now));
                        }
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
                            Pursuit::FieldGame | Pursuit::Ring => {
                                // Football and the rope are watched as they are played.
                                speed = 1;
                                resume_speed = speed;
                                fraction = 0.;
                                last = Instant::now();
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
                        || activity_watch.is_some_and(|watch| watch.finished(&sim)))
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
                    let mut f = Frame::read_cached(&sim, selected, &mut cache);
                    claims.assign(&sim.state().data, &mut f.poses);
                    f.chronicle = books.get(&sim, speed != 0);
                    f.tales = tales.get(&sim, speed != 0);
                    if film_told.as_ref().is_none_or(|told| !Arc::ptr_eq(told, &f.tales)) {
                        let cited = f.tales.published().flat_map(|t| t.cited.iter().copied()).collect();
                        if let Ok(mut store) = filmed.lock() {
                            store.keep(&cited);
                        }
                        film_told = Some(f.tales.clone());
                    }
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
                    f.filmed_plan = filmed_plan.and_then(|(id, found_at)| sim.meetups().iter()
                        .find(|m| m.serial == id && m.end.is_none_or(|(at, _)| at.max(found_at) + 10 >= f.minute))
                        .cloned());
                    f.journey = journey.and_then(|id| sim.trek(id)).map(|t| TripView {
                        actor: trip_actor(&sim, t),
                        line_event: t.events.last().and_then(|&id| sim.state().event(id))
                            .filter(|e| !e.said.is_empty() && f.minute <= e.time + 3).cloned(),
                        title: t.summary(&sim),
                        gear: sim.trek_packing(t.serial),
                        trip: t.clone(),
                        others: sim.treks().iter().filter(|other| other.serial != t.serial && other.end.is_none())
                            .map(|other| (other.serial, other.summary(&sim))).collect(),
                        refusal: refusal.clone(),
                    });
                    f.found = found;
                    f.seek_failed = seek_failed;
                    f.speed = speed;
                    f.resume_speed = resume_speed;
                    f.stop_at = stop_at;
                    f.activity_watch = activity_watch;
                    f.fraction = fraction;
                    f.achieved = if speed == 0 { 0. } else { achieved };
                    f.cost = cost;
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
                    }
                }
                // Max deliberately never sleeps: the worker runs flat out and
                // publishes every 65 ms, so it keeps one core busy.
                if speed != u32::MAX {
                    thread::sleep(Duration::from_millis(5));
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
        Self {
            fleet,
            seed,
            data,
            network,
            ground,
            view,
            input,
            takes,
            screened: None,
            latest,
            service_arrivals: Default::default(),
            halts: Default::default(),
            takers: Default::default(),
            entrances: Default::default(),
            tumbles: Default::default(),
            dropped: Default::default(),
            bots: Default::default(),
            roads: Default::default(),
        }
    }
}

#[cfg(test)]
mod playback_tests {
    use super::*;

    #[test]
    fn feelings_can_turn_around_before_mood_catches_up() {
        assert_eq!(spirits(0, 0), 0.);
        assert!(spirits(0, 4) >= 0.5);
        assert!(spirits(12, -7) < 0.);
        assert!(spirits(-12, 7) > 0.);
        assert!(spirits(12, 0) > spirits(3, 0));
        assert_eq!(spirits(100, -1000), -1.);
        assert_eq!(spirits(-100, 1000), 1.);
    }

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

    /// "Someone missed" runs the island to the minute a regular looks
    /// round, and stops on that regular.
    #[test]
    fn seeking_someone_missed_lands_on_the_regular_who_noticed() {
        let mut sim = Sim::new(42, sim_core::EVERYONE);
        sim.advance(13_560);
        assert!(sim.missed().all(|m| m.at <= 13_560));
        let feed = Feed::from_sim(42, sim, 13_560);
        feed.input.send(Cmd::Promise(Promise::Missed)).unwrap();
        let start = Instant::now();
        let f = loop {
            let frame = feed.latest.lock().unwrap().0.clone();
            if frame.found.is_some() {
                break frame;
            }
            assert!(start.elapsed() < Duration::from_secs(60), "stuck at minute {}", frame.minute);
            thread::sleep(Duration::from_millis(5));
        };
        let (_, _, who) = f.found.unwrap();
        let m = f.missed.last().unwrap();
        assert_eq!((m.at, m.by), (f.minute, who));
        assert!(f.seek.is_none() && f.filmed_plan.is_none());
        assert!((1..=10).contains(&f.speed));
        assert!(f.events.iter().any(|e| e.id == m.event && e.kind == "missed" && e.said.len() == 1));
    }

    #[test]
    fn seeking_conversations_lands_on_distinct_opening_minutes() {
        use sim_core::pursuits::Pursuit;
        let feed = Feed::from_sim(42, Sim::new(42, VILLAGE), 0);
        let mut previous = 0;
        for serial in 1..=3 {
            feed.input.send(Cmd::Seek(Pursuit::Conversation)).unwrap();
            let f = wait_for(&feed, |f| f.found.is_some_and(|x| x.0 == serial));
            let (_, pursuit, who) = f.found.unwrap();
            assert_eq!(pursuit, Pursuit::Conversation);
            assert!(f.minute > previous);
            previous = f.minute;
            assert_eq!(f.poses[who].start, f.minute);
            assert!((1..=10).contains(&f.speed));
            assert!(f.seek.is_none());
            let event = f.events.iter().find(|e| e.actor == who && e.time == f.minute
                && e.peer == f.poses[who].partner && e.said.len() >= 2).unwrap();
            println!("{}: {:?}", f.minute, event.said);
        }
    }

    #[test]
    fn a_whisper_walk_can_be_skipped_without_skipping_the_arrival() {
        // Whoever heeds a thought that takes them somewhere on foot: who that
        // is depends on where everyone happens to be at ten in the morning.
        let people = Sim::new(42, VILLAGE).state().data.people.len();
        let mut tried = 0;
        for who in 0..people {
            let mut sim = Sim::new(42, VILLAGE);
            sim.advance(600);
            let Some(c) = sim.whisper_choices(who).into_iter().next() else { continue };
            if sim.whisper(who, c.nudge, c.peer) != Ok(true) {
                continue;
            }
            tried += 1;
            let t = &sim.whispers()[0];
            let watch = WhisperWatch { serial: t.serial, seen: t.steps.len(), skip_walk: false };
            let fast = WhisperWatch { skip_walk: true, ..watch };
            let mut walked = false;
            while watch.speed(&sim) != 0 && sim.state().clock.now < 1000 {
                walked |= watch.speed(&sim) == 100;
                assert_eq!(fast.speed(&sim), 3000);
                sim.advance(sim.state().clock.now + 1);
            }
            if !walked || watch.speed(&sim) != 0 {
                continue;
            }
            assert_eq!(fast.speed(&sim), 0);
            assert_eq!(sim.whispers()[0].steps[watch.seen].0, sim.state().clock.now);
            return;
        }
        panic!("none of {tried} heeded whispers led to a walk");
    }

    #[test]
    fn a_refused_whisper_holds_even_on_a_stale_continue() {
        // Someone who will not hear of a visit just now: found on a second
        // island run to the same minute, asking nobody twice.
        let mut reference = Sim::new(42, VILLAGE);
        reference.advance(600);
        let mut asked = std::collections::BTreeSet::new();
        let mut refused = None;
        'find: for who in 0..reference.state().data.people.len() {
            for c in reference.whisper_choices(who) {
                if c.nudge != sim_core::whisper::Nudge::Visit
                    || asked.contains(&who)
                    || asked.contains(&c.peer)
                {
                    continue;
                }
                asked.extend([who, c.peer]);
                if reference.whisper(who, c.nudge, c.peer) == Ok(false) {
                    refused = Some((who, c.peer));
                    break 'find;
                }
            }
        }
        let (who, peer) = refused.expect("somebody refuses a visit");
        let feed = Feed::at(42, 600);
        feed.input.send(Cmd::Whisper(who, sim_core::whisper::Nudge::Visit, peer, true)).unwrap();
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
        let watch = ActivityWatch { resident: 0, from, deadline: 1440 };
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
    fn activity_watch_handles_stale_frames_and_deadlines() {
        let feed = Feed::at(1, 1);
        let from = feed.view.poses[0].act;
        let stale = ActivityWatch {
            resident: 0,
            from: if from == Act::Eat { Act::Rest } else { Act::Eat },
            deadline: 1440,
        };
        feed.input.send(Cmd::WatchActivity(stale)).unwrap();
        let paused = wait_for(&feed, |f| f.activity_watch == Some(stale));
        assert_eq!((paused.minute, paused.speed), (1, 0));
        let short = ActivityWatch { from, deadline: 2, ..stale };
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
        feed.input.send(Cmd::Rod(RodCmd::Recast(who, sim_core::angling::Bait::Scrap, 0))).unwrap();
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
    fn football_search_stops_at_kickoff() {
        use sim_core::pursuits::Pursuit;
        // Find an evening with one player waiting on the pitch, rather than
        // a fixed minute that any change to island life would move.
        let lone = |g: Option<sim_core::field_game::FieldGame>| {
            g.is_some_and(|g| g.players.iter().flatten().count() == 1)
        };
        let mut reference = Sim::new(5, VILLAGE);
        let first = (600..7 * 1440)
            .find(|&m| {
                reference.advance(m);
                lone(reference.field_game())
            })
            .expect("someone waits for a game within a week");
        let feed = (first..first + 20)
            .map(|m| Feed::at(5, m))
            .find(|f| lone(f.view.field_game))
            .expect("a lone player on the pitch");
        feed.input.send(Cmd::Seek(Pursuit::FieldGame)).unwrap();
        let found = wait_for(&feed, |f| f.found.is_some());
        let game = found.field_game.unwrap();
        assert_eq!(game.match_clock().unwrap().start, found.minute);
        assert_eq!((found.speed, found.resume_speed), (1, 1));
    }

    /// Measures a jump of several days on the full island, as the Skip ahead
    /// menu asks for it: cargo test -p sim_preview --release a_long_jump -- --ignored --nocapture
    #[test]
    #[ignore]
    fn a_long_jump_is_timed() {
        let days = 5;
        let feed = Feed::from_sim(42, Sim::new(42, sim_core::ISLAND), 0);
        let start = Instant::now();
        feed.input.send(Cmd::RunUntil(days * 1440)).unwrap();
        loop {
            let frame = feed.latest.lock().unwrap().0.clone();
            if frame.minute >= days * 1440 {
                assert_eq!((frame.minute, frame.speed), (days * 1440, 0));
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        let seconds = start.elapsed().as_secs_f64();
        println!("{days} island days in {seconds:.1} s: {:.1} s a day", seconds / days as f64);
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
