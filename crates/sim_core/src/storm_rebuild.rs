//! Rebuilding a roof frame the storm snapped, as a project rather than a
//! repair.
//!
//! When a storm remnant strips a roof (`storm_damage.rs`), the house that
//! takes the full force also loses its rafters. Boards and twine can't mend
//! that, so the trades crew works through stages, each one an ordinary crew
//! chore in their free hours:
//!
//! 1. `shore-storm-house`: look at the damage from the street, prop the front
//!    wall and clear the broken rafters. This is where the crew decides it is
//!    a rebuild, and finds out whether the store can spare the timber.
//! 2. `fetch-storm-timber`: one builder walks to the driftwood store and takes
//!    a hand load off the real stock. A store too short to spare it holds the
//!    project here, and the panel says what it waits for.
//! 3. `reframe-storm-house`: the same builder brings the timber back and
//!    raises new rafters.
//! 4. `reroof`: the boards and twine go back on, exactly as for a house whose
//!    rafters held. The household gets its front room back only now.
//!
//! The household keeps its days at the gathering room and its borrowed bed
//! for the whole project, because the front room stays lost until the last
//! stage. Every stage is saved on the house (`Upkeep::rebuild`), so a reload
//! neither repeats a stage nor draws the timber twice.

use super::*;
use crate::storm_damage::REROOF;

pub(crate) const SHORE: &str = "shore-storm-house";
pub(crate) const FETCH: &str = "fetch-storm-timber";
pub(crate) const FRAME: &str = "reframe-storm-house";
/// The resource new rafters are cut from, and how much one roof takes: a
/// single hand load, so one builder carries it.
const TIMBER: &str = "driftwood";
pub const RAFTER_KG: usize = production::HAND_KG;
/// How long a freshly mended roof shows its new boards from the street.
const FRESH_DAYS: u64 = 3;

/// The crew chore a storm-damaged house is waiting for: the next rebuild
/// stage, or the re-roof once the frame is sound.
pub fn storm_chore(work: Option<Rebuild>) -> &'static str {
    match work.map(|w| w.stage) {
        Some(RoofWork::Shore) => SHORE,
        Some(RoofWork::Fetch) => FETCH,
        Some(RoofWork::Frame) => FRAME,
        Some(RoofWork::Board) | None => REROOF,
    }
}

/// Whether a chore kind is part of putting a storm-damaged house right.
pub(crate) fn is_storm_work(kind: &str) -> bool {
    matches!(kind, SHORE | FETCH | FRAME | REROOF)
}

impl Sim {
    /// The rebuild under way at this house, if its frame was wrecked.
    pub fn storm_rebuild(&self, house: Id) -> Option<Rebuild> {
        self.upkeep(house).rebuild
    }

    /// The first damaged house, in room order, whose next step is this crew
    /// chore, whatever the weather.
    pub(crate) fn storm_house(&self, kind: &str) -> Option<Id> {
        self.s
            .upkeep
            .iter()
            .find(|(_, u)| {
                u.storm.broken() && u.storm.report.is_some() && storm_chore(u.rebuild) == kind
            })
            .map(|(&room, _)| room)
    }

    /// The same house, but only while a crew can work outdoors: the storm
    /// must be over and the wind low enough for a ladder.
    pub(crate) fn storm_job(&self, kind: &str) -> Option<Id> {
        let house = self.storm_house(kind)?;
        self.storm_work_weather().then_some(house)
    }

    fn timber(&self) -> Option<Id> {
        self.s.data.resources.iter().position(|r| r.key == TIMBER)
    }

    /// The room the driftwood is stored at.
    fn timber_store(&self) -> Option<Id> {
        self.s.data.resources[self.timber()?].destination_room
    }

    /// Driftwood the store can spare beyond what it uses each day.
    fn timber_spare(&self) -> usize {
        self.timber().map_or(0, |w| {
            self.s.resources[w]
                .stored
                .saturating_sub(self.s.data.resources[w].daily_use)
        })
    }

    /// Where the crew does this stage: the store for the timber, the street
    /// below the roof for everything else.
    pub(crate) fn storm_site(&self, kind: &str) -> Option<Id> {
        let house = self.storm_job(kind)?;
        if kind == FETCH {
            self.timber_store()
        } else {
            Some(self.s.data.rooms[house].parent)
        }
    }

    /// Whether this resident is the one to do this stage now. The builder
    /// who took the timber raises the frame with it; anyone on the crew can
    /// do the rest.
    pub(crate) fn storm_wanted(&self, i: Id, kind: &str) -> bool {
        let Some(house) = self.storm_job(kind) else {
            return false;
        };
        let carrier = self
            .storm_rebuild(house)
            .and_then(|w| w.carrier)
            .filter(|&c| self.active_resident(c).is_some());
        match kind {
            FETCH => self.reroof_crew(i, house) && self.timber_spare() >= RAFTER_KG,
            FRAME => carrier.map_or_else(|| self.reroof_crew(i, house), |c| c == i),
            _ => self.reroof_crew(i, house),
        }
    }

    /// Whether this resident has this stage to do now, and nobody else is
    /// already at it.
    pub(crate) fn care_wanted(&self, i: Id, kind: &str) -> bool {
        self.storm_wanted(i, kind)
            && !self.active_residents().any(|q| {
                q.id != i
                    && self
                        .get(q.id)
                        .chore_run
                        .is_some_and(|k| self.s.data.chores[k].kind == kind)
            })
    }

    /// The damage report a stage answers, to link the work to its cause.
    pub(crate) fn care_report(&self, kind: &str) -> Option<u64> {
        self.upkeep(self.storm_house(kind)?).storm.report
    }

    /// Settle a finished stage and say what it changed.
    pub(crate) fn settle_storm_work(&mut self, i: Id, kind: &str) -> String {
        if kind == REROOF {
            return self.settle_reroof();
        }
        let Some(house) = self.storm_house(kind) else {
            return String::new();
        };
        let Some(mut work) = self.storm_rebuild(house) else {
            return String::new();
        };
        let place = self.s.data.rooms[house].name.clone();
        let store = self
            .timber_store()
            .map_or_else(|| "the store".into(), |r| self.s.data.rooms[r].name.clone());
        let text = match work.stage {
            RoofWork::Shore => {
                work.stage = RoofWork::Fetch;
                let spare = self.timber_spare();
                if spare < RAFTER_KG {
                    let name = self.s.data.people[i].name.clone();
                    let report = self.upkeep(house).storm.report;
                    work.waiting = Some(self.log(
                        i,
                        "maintenance",
                        "rebuild waiting",
                        None,
                        format!(
                            "{name} found only {spare} kg of driftwood to spare at {store}; the new rafters for {place} wait for the next haul."
                        ),
                        Payload::FixtureReport,
                        report.into_iter().collect(),
                    ));
                }
                format!(
                    "found the rafters at {place} snapped by the storm, more than a re-roof can mend: propped the front wall, cleared the broken rafters and set aside {RAFTER_KG} kg of driftwood at {store} for new ones"
                )
            }
            RoofWork::Fetch => {
                let Some(wood) = self.timber() else {
                    return String::new();
                };
                if self.timber_spare() < RAFTER_KG {
                    return format!(
                        "found too little driftwood at {store} for the rafters at {place}"
                    );
                }
                self.s.resources[wood].stored -= RAFTER_KG;
                work.timber_kg = RAFTER_KG as u16;
                work.carrier = Some(i);
                work.stage = RoofWork::Frame;
                work.waiting = None;
                format!(
                    "collected {RAFTER_KG} kg of driftwood at {store} to cut new rafters for {place}"
                )
            }
            RoofWork::Frame => {
                let kg = work.timber_kg;
                work.timber_kg = 0;
                work.carrier = None;
                work.stage = RoofWork::Board;
                format!(
                    "raised new rafters at {place} from {kg} kg of driftwood, ready for the boards to go back on"
                )
            }
            RoofWork::Board => return String::new(),
        };
        self.s.upkeep.entry(house).or_default().rebuild = Some(work);
        text
    }

    /// The house panel's line while a rebuild is under way.
    pub(crate) fn rebuild_line(&self, work: Rebuild, refuge: &str) -> String {
        let d = &self.s.data;
        let store = self
            .timber_store()
            .map_or_else(|| "the store".into(), |r| d.rooms[r].name.clone());
        match work.stage {
            RoofWork::Shore => format!(
                "Front room: the storm snapped the rafters as well as stripping the roof; it needs rebuilding, not just re-roofing. The household spends its days at {refuge}"
            ),
            RoofWork::Fetch if self.timber_spare() < RAFTER_KG => format!(
                "Front room: frame propped, waiting on driftwood: {store} can spare {} of the {RAFTER_KG} kg the new rafters need",
                self.timber_spare()
            ),
            RoofWork::Fetch => format!(
                "Front room: frame propped; a builder is to bring {RAFTER_KG} kg of driftwood from {store}"
            ),
            RoofWork::Frame => {
                let who = work
                    .carrier
                    .map_or_else(|| "A builder".into(), |c| d.people[c].name.clone());
                format!(
                    "Front room: {who} has {} kg of driftwood from {store} to raise new rafters",
                    work.timber_kg
                )
            }
            RoofWork::Board => format!(
                "Front room: new rafters up; the boards and twine go back on next, then the household returns from {refuge}"
            ),
        }
    }

    /// The house's storm history once its front room is back in use.
    pub fn storm_history_line(&self, house: Id) -> Option<String> {
        let up = self.upkeep(house);
        let f = up.storm;
        if f.broken() || f.failures == 0 {
            return None;
        }
        let day = f.tended? / 1440 + 1;
        Some(if up.rebuilds > 0 {
            format!(
                "Front room: back in use since day {day}. Storms have wrecked this roof {} time(s); the frame was rebuilt {} time(s)",
                f.failures, up.rebuilds
            )
        } else {
            format!(
                "Front room: back in use since day {day}, re-roofed after the storm stripped it {} time(s)",
                f.failures
            )
        })
    }

    /// The new boards on a storm-mended roof still look fresh.
    pub fn storm_mended_recently(&self, house: Id) -> bool {
        let f = self.upkeep(house).storm;
        !f.broken()
            && f.failures > 0
            && f.tended
                .is_some_and(|t| self.s.clock.now < t + FRESH_DAYS * 1440)
    }

    /// Houses whose storm damage has been put right, in room order.
    pub fn storm_mended_houses(&self) -> Vec<Id> {
        self.s
            .upkeep
            .iter()
            .filter(|(_, u)| !u.storm.broken() && u.storm.failures > 0)
            .map(|(&room, _)| room)
            .collect()
    }
}
