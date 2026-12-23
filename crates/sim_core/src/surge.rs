//! The ferry crew's response to a severe gale at Lantern Bay.

use super::*;
use crate::storms::Spell;

mod meeting;
pub use meeting::{RepairChoice, RepairMeetingView};

const NOTICE: Minute = 1440;
const BRACE_MINUTES: Minute = 15;
const REPAIR_MINUTES: Minute = 45;
const SURVEYED_REPAIR_MINUTES: Minute = 15;
const JACK_MINUTES: Minute = 8;
const LIFT_TRIP_MINUTES: Minute = 18;
const SURVEY_MINUTES: Minute = 18;
const SURVEY_MAX_WIND: u64 = 45;
/// Past surges the island keeps told whole.
const INCIDENTS_KEPT: usize = 16;

/// One Lantern Bay surge as the island remembers it: the warning, each named
/// crate carried to the dry yard or back, what the water caught, the
/// inspection and who reopened the apron. Built from the surge's own events as
/// they are logged and kept after those events leave the rolling log.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SurgeIncident {
    /// The warning event, which also keys the incident.
    pub id: u64,
    pub starts: Minute,
    pub ends: Minute,
    pub apron: Id,
    /// The dry yard the crew clears cargo to.
    pub yard: Id,
    /// The ferry crew answerable for the apron.
    pub crew: Vec<Id>,
    pub steps: Vec<SurgeStep>,
}

/// One logged part of a surge incident.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SurgeStep {
    pub event: u64,
    pub time: Minute,
    /// The event kind: `surge_warning`, `cargo_secured`, `apron_flooded`,
    /// `cargo_wet`, `apron_inspection`, `cargo_recovered`, `apron_reopened`
    /// or `cargo_returned`.
    pub kind: String,
    pub actor: Id,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cargo: Option<(u32, String)>,
    pub detail: String,
}

impl SurgeIncident {
    fn of_kind<'a>(&'a self, kind: &'a str) -> impl Iterator<Item = &'a SurgeStep> + 'a {
        self.steps.iter().filter(move |s| s.kind == kind)
    }
    pub fn warning(&self) -> Option<&SurgeStep> {
        self.of_kind("surge_warning").next()
    }
    /// Crates carried off the apron before the water: (carrier, crate).
    pub fn secured(&self) -> impl Iterator<Item = &SurgeStep> {
        self.of_kind("cargo_secured")
    }
    /// Crates set back on the apron once it reopened.
    pub fn returned(&self) -> impl Iterator<Item = &SurgeStep> {
        self.of_kind("cargo_returned")
    }
    pub fn flooded(&self) -> Option<&SurgeStep> {
        self.of_kind("apron_flooded").next()
    }
    /// Crates the water caught on the apron.
    pub fn wet(&self) -> impl Iterator<Item = &SurgeStep> {
        self.of_kind("cargo_wet")
    }
    pub fn inspection(&self) -> Option<&SurgeStep> {
        self.of_kind("apron_inspection").next()
    }
    pub fn recovered(&self) -> impl Iterator<Item = &SurgeStep> {
        self.of_kind("cargo_recovered")
    }
    /// Who returned the apron to service, and when.
    pub fn reopened(&self) -> Option<&SurgeStep> {
        self.of_kind("apron_reopened").next()
    }
    pub fn gangway_steps(&self) -> impl DoubleEndedIterator<Item = &SurgeStep> {
        self.steps
            .iter()
            .filter(|step| step.kind.starts_with("gangway_"))
    }
    /// Everyone who did something in it, in order of first part played.
    pub fn hands(&self) -> Vec<Id> {
        let mut hands = Vec::new();
        for s in &self.steps {
            if s.kind != "surge_warning"
                && s.kind != "apron_flooded"
                && s.kind != "cargo_wet"
                && s.kind != "gangway_broken"
                && s.kind != "gangway_held"
                && !hands.contains(&s.actor)
            {
                hands.push(s.actor);
            }
        }
        hands
    }
    /// A one-line plain heading: "Lantern Bay surge, day 2 · 3 crates kept dry".
    pub fn headline(&self) -> String {
        let day = self.starts / 1440 + 1;
        let (dry, wet) = (self.secured().count(), self.wet().count());
        let fate = match (dry, wet) {
            (0, 0) if self.flooded().is_none() => "clearance pending".to_string(),
            (0, 0) => "no crates caught".to_string(),
            (d, 0) => format!("{d} crate{} kept dry", plural(d)),
            (0, w) => format!("{w} crate{} caught wet", plural(w)),
            (d, w) => format!("{d} kept dry, {w} caught wet"),
        };
        let state = if self.reopened().is_some() {
            ""
        } else if self.flooded().is_some() {
            " · apron still closed"
        } else {
            " · warning out"
        };
        let crossing = if self.of_kind("gangway_reopened").next().is_some() {
            " · ferry gangway repaired"
        } else if self.of_kind("gangway_broken").next().is_some() {
            " · ferry suspended"
        } else {
            ""
        };
        format!("Lantern Bay surge, day {day} · {fate}{state}{crossing}")
    }
    /// Whether a search finds it: every word of the query in its places, its
    /// people, its crates or its steps' wording (case does not matter).
    pub fn matches(&self, data: &Content, query: &str) -> bool {
        let mut text = self.headline();
        for &room in [self.apron, self.yard].iter() {
            if let Some(r) = data.rooms.get(room) {
                text.push(' ');
                text.push_str(&r.name);
            }
        }
        for &who in self.crew.iter().chain(self.steps.iter().map(|s| &s.actor)) {
            if let Some(p) = data.people.get(who) {
                text.push(' ');
                text.push_str(&p.name);
            }
        }
        for s in &self.steps {
            text.push(' ');
            text.push_str(&s.detail);
            if let Some((_, name)) = &s.cargo {
                text.push(' ');
                text.push_str(name);
            }
        }
        let text = text.to_lowercase();
        query
            .split_whitespace()
            .all(|word| text.contains(&word.to_lowercase()))
    }
}

fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ApronStatus {
    Open,
    Warned,
    Flooded,
    AwaitingInspection,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Surge {
    spell: Spell,
    status: ApronStatus,
    warning: u64,
    flooded: Option<u64>,
    wet: BTreeSet<u32>,
    inspection: Option<(Id, Minute)>,
    #[serde(default)]
    bracing: Option<(Id, Minute)>,
    #[serde(default)]
    braced: Option<u64>,
    #[serde(default)]
    gangway_damage: Option<GangwayDamage>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct GangwayDamage {
    spell: Spell,
    event: u64,
    repair: Option<(Id, Minute, u64)>,
    turned_back: BTreeSet<Id>,
    #[serde(default)]
    request: Option<GangwayRequest>,
    #[serde(default)]
    survey: Option<GangwaySurvey>,
    #[serde(default)]
    lift: Option<GangwayLift>,
    #[serde(default)]
    rush: Option<u64>,
    /// The repair meeting held when the ridge line is down too.
    #[serde(default)]
    meeting: Option<meeting::RepairMeeting>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
enum GangwayLift {
    Underway { worker: Id, due: Minute, start: u64 },
    OnBlocks(u64),
    Aborted,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
enum GangwaySurvey {
    Flying { pilot: Id, due: Minute, launch: u64 },
    Mapped(u64),
    Aborted,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct GangwayRequest {
    reporter: Id,
    event: u64,
    delivery: Option<(Id, u64)>,
    shortage_reported: bool,
}

pub(super) struct SurgeSite {
    apron: Id,
    yard: Id,
    ferry: Id,
    crate_kind: Id,
    gangway: Option<u32>,
    spare: Option<u32>,
    crew: Vec<Id>,
    survey_pilot: Option<Id>,
    salvage_worker: Option<Id>,
}

impl SurgeSite {
    pub(super) fn new(data: &Content) -> Option<Self> {
        let room = |key| data.rooms.iter().position(|r| r.key == key);
        let ferry = room("bay-ferry")?;
        let crew: Vec<_> = data
            .active_residents()
            .filter(|p| p.job == ferry && p.machine.is_none())
            .map(|p| p.id)
            .collect();
        if crew.is_empty() {
            return None;
        }
        Some(Self {
            apron: room("bay-working-apron")?,
            yard: room("bay-pier-walk")?,
            ferry,
            gangway: data
                .things
                .iter()
                .position(|p| p.key == "bay-ferry-gangway")
                .map(|slot| slot as u32),
            spare: data
                .things
                .iter()
                .position(|p| p.key == "bay-gangway-spare")
                .map(|slot| slot as u32),
            crate_kind: data
                .thing_kinds
                .iter()
                .position(|k| k.key == "dock-crate")?,
            crew,
            salvage_worker: data
                .active_residents()
                .find(|p| {
                    p.name == "Spindle"
                        && data.rooms[p.job].key == "reach-harbor"
                        && p.machine
                            .as_ref()
                            .is_some_and(|m| m.platform == "amphibious salvage frame")
                })
                .map(|p| p.id),
            survey_pilot: data
                .active_residents()
                .find(|p| {
                    p.name == "Jetty"
                        && data.bodies[p.body].name == "Icon"
                        && data.rooms[p.job].key == "reach-airstrip"
                        && p.machine
                            .as_ref()
                            .is_some_and(|m| m.platform == "doglike interceptor")
                })
                .map(|p| p.id),
        })
    }
}

/// Current offer for the gangway incident on the observer's card.
pub struct GangwayDispatch {
    pub incident: u64,
    pub pilot: Id,
    pub offer: Result<GangwayDispatchOffer, &'static str>,
}

pub struct GangwayDispatchOffer {
    pub route: Vec<Id>,
    pub arrival: Minute,
    pub survey_ready: Minute,
    pub margin: u64,
    pub routine: Option<String>,
}

impl Sim {
    /// Lantern Bay surges kept told whole, oldest first.
    pub fn surge_incidents(&self) -> impl DoubleEndedIterator<Item = &SurgeIncident> {
        self.s.surge_incidents.iter()
    }

    pub fn surge_incident(&self, id: u64) -> Option<&SurgeIncident> {
        self.s.surge_incidents.iter().find(|i| i.id == id)
    }

    pub fn bay_apron_status(&self) -> ApronStatus {
        self.s
            .surge
            .as_ref()
            .map_or(ApronStatus::Open, |s| s.status)
    }

    pub fn bay_gangway_closed(&self) -> bool {
        self.bay_gangway_condition() == Some(false)
    }

    /// Whether the installed gangway is sound. Older saves have no fixture.
    pub fn bay_gangway_condition(&self) -> Option<bool> {
        self.bay_gangway().map(|(_, durability)| durability > 0)
    }

    /// The resident currently working at the shoreside end of the gangway.
    pub fn bay_gangway_worker(&self) -> Option<Id> {
        let surge = self.s.surge.as_ref()?;
        surge
            .bracing
            .or_else(|| {
                surge
                    .gangway_damage
                    .as_ref()?
                    .repair
                    .map(|(worker, due, _)| (worker, due))
            })
            .map(|(worker, _)| worker)
    }

    /// Minutes left in the fitter's shift and whether Spindle set the ramp on blocks.
    fn gangway_fitting(&self) -> Option<(Id, Minute, bool)> {
        let damage = self.s.surge.as_ref()?.gangway_damage.as_ref()?;
        let (worker, due, _) = damage.repair?;
        Some((
            worker,
            due.saturating_sub(self.s.clock.now),
            self.bay_gangway_on_blocks(),
        ))
    }

    pub fn bay_gangway_measuring(&self) -> Option<Id> {
        let (worker, left, lifted) = self.gangway_fitting()?;
        let shore_minutes = SURVEYED_REPAIR_MINUTES - if lifted { JACK_MINUTES } else { 0 };
        (left > shore_minutes).then_some(worker)
    }

    /// The shore-jack operator and the minutes left in that phase.
    pub fn bay_gangway_jacking(&self) -> Option<(Id, Minute)> {
        let (worker, left, lifted) = self.gangway_fitting()?;
        let fitting = SURVEYED_REPAIR_MINUTES - JACK_MINUTES;
        (!lifted && (fitting + 1..=SURVEYED_REPAIR_MINUTES).contains(&left))
            .then(|| (worker, left - fitting))
    }

    pub fn bay_gangway_on_blocks(&self) -> bool {
        self.s
            .surge
            .as_ref()
            .and_then(|surge| surge.gangway_damage.as_ref())
            .is_some_and(|damage| matches!(damage.lift, Some(GangwayLift::OnBlocks(_))))
    }

    /// The amphibious worker and the Bay landing on the current salvage trip.
    pub fn bay_gangway_lift(&self) -> Option<(Id, Id)> {
        let site = self.surge_site.as_ref()?;
        let GangwayLift::Underway { worker, due, .. } =
            self.s.surge.as_ref()?.gangway_damage.as_ref()?.lift?
        else {
            return None;
        };
        if site.salvage_worker != Some(worker) {
            return None;
        }
        let a = self.get(worker);
        (a.act == Wait && a.room == self.s.data.people[worker].job && a.end == due)
            .then_some((worker, site.ferry))
    }

    /// The airborne pilot and the landing being surveyed.
    pub fn bay_gangway_survey(&self) -> Option<(Id, Id)> {
        let site = self.surge_site.as_ref()?;
        let survey = self.s.surge.as_ref()?.gangway_damage.as_ref()?.survey?;
        let GangwaySurvey::Flying { pilot, due, .. } = survey else {
            return None;
        };
        if site.survey_pilot != Some(pilot) {
            return None;
        }
        let a = self.get(pilot);
        (a.act == Wait && a.room == self.s.data.people[pilot].job && a.end == due)
            .then_some((pilot, site.ferry))
    }

    fn bay_gangway(&self) -> Option<(u32, i32)> {
        let site = self.surge_site.as_ref()?;
        let serial = site.gangway?;
        let entity = *self.things.index.get(&serial)?;
        let world = &self.things.world;
        // Saves created before the fixture was authored keep their own content and objects.
        if world.get::<things::Whereabouts>(entity)?.0 != Place::Room(site.ferry)
            || self.kind_of(serial).key != "ferry-gangway"
        {
            return None;
        }
        Some((serial, world.get::<things::Durability>(entity)?.0))
    }

    pub(super) fn gangway_blocks_leg(&self, from: Id, to: Id) -> bool {
        self.surge_site
            .as_ref()
            .is_some_and(|site| self.s.data.ferry_between(from, to) == Some(site.ferry))
            && self.bay_gangway_closed()
    }

    pub(super) fn gangway_blocks_route(&self, here: Id, path: &[Id]) -> bool {
        self.bay_gangway_closed()
            && std::iter::once(here)
                .chain(path.iter().copied())
                .zip(path.iter().copied())
                .any(|(from, to)| self.gangway_blocks_leg(from, to))
    }

    pub(super) fn note_gangway_detour(&mut self, i: Id, detail: String) {
        let Some(damage) = self
            .s
            .surge
            .as_mut()
            .and_then(|s| s.gangway_damage.as_mut())
        else {
            return;
        };
        if damage.turned_back.insert(i) {
            let (spell, parent) = (damage.spell, damage.event);
            self.surge_log(i, "gangway_detour", None, spell, detail, vec![parent]);
        }
    }

    pub(super) fn gangway_blocks_shift(&self, i: Id, to: Id) -> bool {
        self.surge_site
            .as_ref()
            .is_some_and(|site| site.ferry == to && site.crew.contains(&i))
            && self.bay_gangway_closed()
    }

    pub(super) fn note_delayed_ferry_work(&mut self, i: Id, alternate: Id) {
        let Some(damage) = self
            .s
            .surge
            .as_ref()
            .and_then(|s| s.gangway_damage.as_ref())
        else {
            return;
        };
        let (spell, broken) = (damage.spell, damage.event);
        if self.s.surge_incidents.iter().any(|incident| {
            incident.starts == spell.starts
                && incident
                    .of_kind("gangway_shift_delayed")
                    .any(|s| s.actor == i)
        }) {
            return;
        }
        let name = &self.s.data.people[i].name;
        let destination = &self.s.data.rooms[alternate].name;
        self.surge_log(i, "gangway_shift_delayed", None, spell,
            format!("{name} heads for {destination} instead of the ferry shift while the gangway is broken."),
            vec![broken]);
    }

    pub(super) fn note_restored_ferry_use(&mut self, i: Id, ferry: Id, to: Id, shift: bool) {
        if self
            .surge_site
            .as_ref()
            .is_none_or(|site| ferry != site.ferry)
            || self.bay_gangway_closed()
        {
            return;
        }
        let (delayed_kind, resumed_kind) = if shift {
            ("gangway_shift_delayed", "gangway_shift_resumed")
        } else {
            ("gangway_detour", "gangway_crossing_resumed")
        };
        let Some((incident, reopened, delayed)) =
            self.s.surge_incidents.iter().rev().find_map(|incident| {
                let reopened = incident.of_kind("gangway_reopened").next()?;
                let delayed = incident.of_kind(delayed_kind).find(|s| s.actor == i)?;
                Some((incident, reopened.event, delayed.event))
            })
        else {
            return;
        };
        if incident.of_kind(resumed_kind).any(|s| s.actor == i) {
            return;
        }
        let Some(spell) = storms::nearby_gales(self.s.seed, incident.starts)
            .find(|spell| spell.starts == incident.starts)
        else {
            return;
        };
        let name = &self.s.data.people[i].name;
        let detail = if shift {
            format!(
                "{name} is back on shift at the Lantern Bay ferry now that the crossing has reopened."
            )
        } else {
            let destination = &self.s.data.rooms[to].name;
            format!(
                "{name} takes the reopened ferry across to {destination} after having to change plans."
            )
        };
        self.surge_log(
            i,
            resumed_kind,
            None,
            spell,
            detail,
            vec![delayed, reopened],
        );
    }

    pub fn cargo_is_wet(&self, serial: u32) -> bool {
        self.s
            .surge
            .as_ref()
            .is_some_and(|s| s.wet.contains(&serial))
    }

    pub(super) fn flood_blocks_entry(&self, room: Id, arrival: Minute) -> bool {
        self.surge_site
            .as_ref()
            .is_some_and(|site| site.apron == room)
            && self.s.surge.as_ref().is_some_and(|s| {
                s.status != ApronStatus::Open && (s.spell.starts..s.spell.ends).contains(&arrival)
            })
    }

    pub(super) fn apron_leg_closed(&self, i: Id, here: Id, next: Id) -> bool {
        let Some(site) = self.surge_site.as_ref().filter(|site| site.apron == next) else {
            return false;
        };
        if self.bay_apron_status() == ApronStatus::AwaitingInspection {
            return !site.crew.contains(&i);
        }
        let arrival = self.s.clock.now + self.paced_minutes(i, self.leg_minutes(here, next));
        self.flood_blocks_entry(next, arrival)
    }

    pub(super) fn next_surge_tick(&self) -> Minute {
        if self.surge_site.is_none() {
            return Minute::MAX;
        }
        let now = self.s.clock.now;
        storms::nearby_gales(self.s.seed, now)
            .flat_map(|s| [s.starts.saturating_sub(NOTICE), s.starts, s.ends])
            .filter(|&t| t > now)
            .min()
            .unwrap_or(Minute::MAX)
    }

    pub(super) fn update_surge(&mut self) {
        let Some(site) = &self.surge_site else { return };
        let (apron, kind, witness) = (site.apron, site.crate_kind, site.crew[0]);
        let now = self.s.clock.now;
        let active = storms::nearby_gales(self.s.seed, now).find(|s| s.active(now));
        let upcoming = || {
            if self.bay_apron_status() == ApronStatus::AwaitingInspection
                || self.bay_apron_status() == ApronStatus::Flooded
            {
                return None;
            }
            storms::nearby_gales(self.s.seed, now)
                .find(|s| s.starts.saturating_sub(NOTICE) <= now && now < s.starts)
        };
        if let Some(spell) = active
            .or_else(upcoming)
            .filter(|spell| self.s.surge.as_ref().is_none_or(|s| s.spell != *spell))
        {
            let detail = if spell.active(now) {
                "A severe gale reaches Lantern Bay. The ferry crew closes the working apron."
            } else {
                "Lantern Bay expects a surge. The ferry crew flags the working apron for clearance."
            };
            let warning =
                self.surge_log(witness, "surge_warning", None, spell, detail.into(), vec![]);
            let previous = self.s.surge.take();
            let (wet, gangway_damage) =
                previous.map_or_else(Default::default, |s| (s.wet, s.gangway_damage));
            self.s.surge = Some(Surge {
                spell,
                status: ApronStatus::Warned,
                warning,
                flooded: None,
                wet,
                inspection: None,
                bracing: None,
                braced: None,
                gangway_damage,
            });
        }
        let Some(s) = &self.s.surge else { return };
        let (spell, warning) = (s.spell, s.warning);
        if s.status == ApronStatus::Warned && spell.active(now) {
            let wet: Vec<_> = self
                .things_at(Place::Room(apron))
                .into_iter()
                .filter(|&serial| self.thing(serial).is_some_and(|r| r.kind == kind))
                .collect();
            let flooded = self.surge_log(
                witness,
                "apron_flooded",
                None,
                spell,
                format!(
                    "Water closes Lantern Bay's working apron. {} crates are still on the apron.",
                    wet.len()
                ),
                vec![warning],
            );
            let s = self.s.surge.as_mut().unwrap();
            s.status = ApronStatus::Flooded;
            s.flooded = Some(flooded);
            s.wet.extend(wet.iter().copied());
            self.surge_hits_gangway(witness, spell, flooded);
            self.storm_hits_ridge(spell, flooded);
            for serial in wet {
                let name = self.thing(serial).unwrap().name;
                self.surge_log(
                    witness,
                    "cargo_wet",
                    Some(serial),
                    spell,
                    format!("{name} is waterlogged and out of service."),
                    vec![flooded],
                );
            }
        } else if s.status == ApronStatus::Flooded && now >= spell.ends {
            self.s.surge.as_mut().unwrap().status = ApronStatus::AwaitingInspection;
        }
    }

    fn surge_hits_gangway(&mut self, witness: Id, spell: Spell, flooded: u64) {
        let Some((serial, _)) = self.bay_gangway().filter(|&(_, durability)| durability > 0) else {
            return;
        };
        if let Some(braced) = self.s.surge.as_ref().unwrap().braced {
            self.surge_log(
                witness,
                "gangway_held",
                None,
                spell,
                "The lashings hold Lantern Bay’s ferry gangway in place.".into(),
                vec![flooded, braced],
            );
            return;
        }
        self.things.set::<things::Durability>(serial, |d| d.0 = 0);
        let event = self.surge_log(
            witness,
            "gangway_broken",
            None,
            spell,
            "The surge tears the ferry gangway off its hinge. Lantern Bay’s crossing is suspended."
                .into(),
            vec![flooded],
        );
        self.s.surge.as_mut().unwrap().gangway_damage = Some(GangwayDamage {
            spell,
            event,
            repair: None,
            turned_back: BTreeSet::new(),
            request: None,
            survey: None,
            lift: None,
            rush: None,
            meeting: None,
        });
    }

    pub(super) fn finish_gangway_task(&mut self, i: Id) {
        let Some(surge) = &self.s.surge else { return };
        let now = self.s.clock.now;
        let at_gangway =
            self.get(i).room == self.surge_site.as_ref().unwrap().ferry && self.get(i).act == Wait;
        if let Some((worker, due)) = surge.bracing
            && worker == i
            && now >= due
        {
            let (spell, warning) = (surge.spell, surge.warning);
            self.s.surge.as_mut().unwrap().bracing = None;
            if at_gangway && now == due && now < spell.starts {
                let name = &self.s.data.people[i].name;
                let event = self.surge_log(
                    i,
                    "gangway_braced",
                    None,
                    spell,
                    format!("{name} lashes the ferry gangway to the pier ahead of the surge."),
                    vec![warning],
                );
                self.s.surge.as_mut().unwrap().braced = Some(event);
            }
        } else if let Some(damage) = &surge.gangway_damage
            && let Some(GangwaySurvey::Flying { pilot, due, launch }) = damage.survey
            && pilot == i
            && now >= due
        {
            let spell = damage.spell;
            let success = now == due
                && self.bay_gangway_survey().is_some()
                && self.get(i).ill_until <= now
                && self.gangway_survey_safe();
            self.gangway_damage_mut().survey = Some(GangwaySurvey::Aborted);
            if success {
                let event = self.surge_log(
                    i,
                    "gangway_survey_mapped",
                    None,
                    spell,
                    "Jetty radios the hinge alignment from above. The crew can skip measuring it from shore.".into(),
                    vec![launch],
                );
                self.gangway_damage_mut().survey = Some(GangwaySurvey::Mapped(event));
            } else {
                self.surge_log(
                    i,
                    "gangway_survey_aborted",
                    None,
                    spell,
                    "Jetty lands without a usable survey. The crew will measure from shore.".into(),
                    vec![launch],
                );
            }
        } else if let Some(damage) = &surge.gangway_damage
            && let Some(GangwayLift::Underway { worker, due, start }) = damage.lift
            && worker == i
            && now >= due
        {
            let spell = damage.spell;
            let success = now == due
                && self.bay_gangway_lift().is_some()
                && damage.repair.is_none()
                && self.get(i).ill_until <= now
                && self.gangway_work_safe();
            let (kind, detail) = if success {
                (
                    "gangway_lift_blocked_up",
                    "Spindle sets the ramp on blocks from the water. The fitter can skip the shore jack.",
                )
            } else {
                (
                    "gangway_lift_aborted",
                    "Spindle leaves the ramp in the water. The crew will use the shore jack.",
                )
            };
            let event = self.surge_log(i, kind, None, spell, detail.into(), vec![start]);
            self.gangway_damage_mut().lift = Some(if success {
                GangwayLift::OnBlocks(event)
            } else {
                GangwayLift::Aborted
            });
        } else if let Some(damage) = &surge.gangway_damage
            && let Some((worker, due, start)) = damage.repair
            && worker == i
            && now >= due
        {
            let spell = damage.spell;
            self.gangway_damage_mut().repair = None;
            if at_gangway
                && now == due
                && self.gangway_work_safe()
                && let Some((serial, 0)) = self.bay_gangway()
                && let Some(part) = self.gangway_spare()
                && part.place == Place::Room(self.get(i).room)
                && let Some((courier, _)) = self
                    .gangway_damage()
                    .request
                    .as_ref()
                    .and_then(|r| r.delivery)
                && courier != i
            {
                let full = self.kind_of(serial).durability;
                self.things.remove(part.serial);
                self.things
                    .set::<things::Durability>(serial, |d| d.0 = full);
                self.s.surge.as_mut().unwrap().gangway_damage = None;
                let name = &self.s.data.people[i].name;
                self.surge_log(i, "gangway_reopened", None, spell,
                    format!("{name} fits the salvaged hinge pin and reopens Lantern Bay’s ferry crossing."),
                    vec![start]);
            }
        }
    }

    fn work_gangway(&mut self, i: Id) -> bool {
        let (Some(site), Some(surge)) = (&self.surge_site, &self.s.surge) else {
            return false;
        };
        let (ferry, spell) = (site.ferry, surge.spell);
        let crew = site.crew.contains(&i);
        let now = self.s.clock.now;
        let a = self.get(i);
        let here = a.room;
        if surge.inspection.is_some_and(|(worker, _)| worker == i)
            || a.plan.is_some()
            || a.workshop_task.is_some()
            || a.ill_until > now
            || !(360..1140).contains(&(now % 1440))
        {
            return false;
        }

        if surge.status == ApronStatus::Warned
            && crew
            && self.bay_gangway_condition() == Some(true)
            && surge.braced.is_none()
            && surge.bracing.is_none()
            && self.s.data.district(here) == self.s.data.district(ferry)
            && now + self.travel_minutes(i, here, ferry) + BRACE_MINUTES < spell.starts
        {
            if here != ferry {
                self.walk_surge(i, ferry);
                return true;
            }
            self.s.surge.as_mut().unwrap().bracing = Some((i, now + BRACE_MINUTES));
            self.start(i, Wait, ferry, BRACE_MINUTES);
            return true;
        }

        let Some(damage) = &surge.gangway_damage else {
            return false;
        };
        if site.survey_pilot == Some(i) {
            return self.consider_gangway_survey(i);
        }
        if site.salvage_worker == Some(i) {
            return self.consider_gangway_lift(i);
        }
        let person = &self.s.data.people[i];
        if person.machine.is_some()
            || person.age < 16
            || damage.repair.is_some()
            || !self.gangway_work_safe()
            || self.s.data.district(here) != self.s.data.district(ferry)
        {
            return false;
        }
        let smith = self.s.data.rooms[person.job].key == "bay-forge";
        let fitter = crew || smith && (here == site.yard || here == ferry);
        let (spell, broken) = (damage.spell, damage.event);
        let name = person.name.clone();

        let Some(request) = &damage.request else {
            if !fitter {
                return false;
            }
            if here != ferry {
                self.walk_surge(i, ferry);
                return true;
            }
            let report = self.surge_log(
                i,
                "gangway_reported",
                None,
                spell,
                format!("{name} checks the broken hinge and reports it to Pier Walk stores."),
                vec![broken],
            );
            let event = self.surge_log(
                i, "gangway_part_requested", None, spell,
                "Pier Walk stores call for the salvaged hinge pin and a neighbor to bring it to the ferry.".into(),
                vec![report],
            );
            self.gangway_damage_mut().request = Some(GangwayRequest {
                reporter: i,
                event,
                delivery: None,
                shortage_reported: false,
            });
            self.start(i, Wait, ferry, 5);
            return true;
        };

        let order = request.event;
        let Some(part) = self.gangway_spare() else {
            if !request.shortage_reported {
                let reporter = request.reporter;
                self.gangway_damage_mut()
                    .request
                    .as_mut()
                    .unwrap()
                    .shortage_reported = true;
                self.surge_log(
                    reporter, "gangway_part_missing", None, spell,
                    "Pier Walk stores have no spare pin. The ferry stays closed and trips must stay ashore.".into(),
                    vec![order],
                );
            }
            return false;
        };

        match part.place {
            Place::Carried(who) if who == i => {
                if here != ferry {
                    self.walk_surge(i, ferry);
                    return true;
                }
                if self.set_down(i, part.serial) {
                    self.log_gangway_delivery(i, part.serial, spell, order, &name);
                }
                false
            }
            Place::Room(room) if room == ferry => {
                let Some((courier, delivered)) = request.delivery else {
                    return false;
                };
                if !fitter || courier == i {
                    return false;
                }
                // The yard's one toolbox may have gone with the works van, or
                // the repair meeting is still deciding where it goes.
                if self.meeting_holds_gangway() {
                    if here == ferry {
                        self.note_gangway_waits(i);
                    }
                    return false;
                }
                if here != ferry {
                    self.walk_surge(i, ferry);
                    return true;
                }
                if let Some(GangwaySurvey::Flying { due, .. }) = damage.survey
                    && due > now
                    && self.bay_gangway_survey().is_some()
                {
                    self.start(i, Wait, ferry, due - now);
                    return true;
                }
                if let Some(GangwayLift::Underway { due, .. }) = damage.lift
                    && due > now
                    && self.bay_gangway_lift().is_some()
                {
                    self.start(i, Wait, ferry, due - now);
                    return true;
                }
                let lift = damage.lift;
                let (mut minutes, measurement, mut parents) = match damage.survey {
                    Some(GangwaySurvey::Mapped(survey)) => (
                        SURVEYED_REPAIR_MINUTES,
                        "uses Jetty’s measurements",
                        vec![delivered, survey],
                    ),
                    _ => (
                        REPAIR_MINUTES,
                        "measures the hinge from shore",
                        vec![delivered],
                    ),
                };
                let lifting = if let Some(GangwayLift::OnBlocks(lift)) = lift {
                    minutes -= JACK_MINUTES;
                    parents.push(lift);
                    "fits the pin on the blocks Spindle set"
                } else {
                    "raises the ramp with the shore jack before fitting the pin"
                };
                let detail = if lift.is_none() && site.salvage_worker.is_some() {
                    format!("Spindle is unavailable, so {name} {measurement}, then {lifting}.")
                } else {
                    format!("{name} {measurement}, then {lifting}.")
                };
                let start = self.surge_log(
                    i,
                    "gangway_repair",
                    Some(part.serial),
                    spell,
                    detail,
                    parents,
                );
                self.gangway_damage_mut().repair = Some((i, now + minutes, start));
                self.start(i, Wait, ferry, minutes);
                true
            }
            Place::Room(room)
                if i != request.reporter
                    && (crew || smith || here == room)
                    && self.can_hold(i, part.serial) =>
            {
                if here != room {
                    self.walk_surge(i, room);
                    return true;
                }
                if !self.pick_up(i, part.serial) {
                    return false;
                }
                self.surge_log(
                    i,
                    "gangway_part_fetched",
                    Some(part.serial),
                    spell,
                    format!("{name} takes the spare pin from Pier Walk stores."),
                    vec![order],
                );
                self.walk_surge(i, ferry);
                true
            }
            _ => false,
        }
    }

    /// Test fixture: the working apron shut after a surge, awaiting the
    /// crew's inspection. Returns the apron and its crew, who may still enter.
    #[cfg(test)]
    pub(crate) fn close_apron_for_inspection(&mut self) -> (Id, Vec<Id>) {
        let site = self.surge_site.as_ref().expect("Lantern Bay ferry");
        let (apron, crew) = (site.apron, site.crew.clone());
        let spell = Spell {
            kind: storms::SpellKind::Gale,
            starts: self.s.clock.now.saturating_sub(120),
            ends: self.s.clock.now.saturating_sub(60),
            severity: 2,
        };
        self.s.surge = Some(Surge {
            spell,
            status: ApronStatus::AwaitingInspection,
            warning: 0,
            flooded: None,
            wet: BTreeSet::new(),
            inspection: None,
            bracing: None,
            braced: None,
            gangway_damage: None,
        });
        (apron, crew)
    }

    /// Paired preview fixture. A real surge breaks the gangway, the crew
    /// requests a pin, and Jetty is due at the airstrip when the call comes in.
    pub fn gangway_survey_scene(available: bool) -> Self {
        Self::gangway_icons_scene(available, false)
    }

    pub fn gangway_icons_scene(pilot_available: bool, salvage_available: bool) -> Self {
        let (state, mut agents) = Self::initial_state(988, VILLAGE);
        let site = SurgeSite::new(&state.data).expect("Lantern Bay ferry");
        for i in site.crew {
            agents[i].ill_until = 2080;
        }
        let pilot = site.survey_pilot.expect("Jetty");
        let runway = state.data.people[pilot].job;
        let a = &mut agents[pilot];
        a.room = runway;
        a.target = runway;
        a.act = Wait;
        a.end = 3600;
        let salvage = site.salvage_worker.expect("Spindle");
        let a = &mut agents[salvage];
        let staging = if salvage_available {
            state.data.people[salvage].job
        } else {
            state.data.people[salvage].home
        };
        a.room = staging;
        a.target = staging;
        a.act = Wait;
        a.end = 3600;
        let mut sim = Self::restore(state, agents).expect("survey scene");
        // The seeded gale ebbs at 3159. Stop before the next weather interval.
        for minute in 3159..3420 {
            sim.advance(minute);
            if sim
                .s
                .surge
                .as_ref()
                .and_then(|s| s.gangway_damage.as_ref())
                .is_some_and(|d| d.request.is_some())
            {
                let parked_until = sim.get(pilot).end;
                sim.s.clock.queue.remove(&(parked_until, pilot));
                if !pilot_available {
                    sim.edit(pilot).ill_until = 3600;
                }
                sim.start(pilot, Wait, runway, 1);
                if salvage_available {
                    sim.s.clock.queue.remove(&(3600, salvage));
                    sim.start(salvage, Wait, staging, 1);
                }
                return sim;
            }
        }
        panic!("the ferry crew did not request the spare pin");
    }

    fn consider_gangway_lift(&mut self, i: Id) -> bool {
        let damage = self.gangway_damage();
        let Some(request) = &damage.request else {
            return false;
        };
        let harbor = self.s.data.people[i].job;
        let a = self.get(i);
        let now = self.s.clock.now;
        if damage.repair.is_some()
            || damage.lift.is_some()
            || self.gangway_spare().is_none()
            || a.room != harbor
            || a.fatigue >= 850
            || a.strain >= 350
            || now % 1440 + LIFT_TRIP_MINUTES >= 1140
            || !self.gangway_work_safe()
        {
            return false;
        }
        let start = self.surge_log(
            i,
            "gangway_lift_departure",
            None,
            damage.spell,
            "Spindle leaves Reach by water to lift the fallen ramp with both salvage arms.".into(),
            vec![request.event],
        );
        self.gangway_damage_mut().lift = Some(GangwayLift::Underway {
            worker: i,
            due: now + LIFT_TRIP_MINUTES,
            start,
        });
        self.start(i, Wait, harbor, LIFT_TRIP_MINUTES);
        self.edit(i).strain += 90;
        true
    }

    pub fn gangway_dispatch(&self) -> Option<GangwayDispatch> {
        let pilot = self.surge_site.as_ref()?.survey_pilot?;
        let damage = self.s.surge.as_ref()?.gangway_damage.as_ref()?;
        let incident = self
            .surge_incidents()
            .rev()
            .find(|i| i.starts == damage.spell.starts && i.ends == damage.spell.ends)?
            .id;
        Some(GangwayDispatch {
            incident,
            pilot,
            offer: if damage.rush.is_some() {
                Err("Rush survey assigned")
            } else {
                self.gangway_dispatch_offer(pilot, false)
            },
        })
    }

    fn gangway_dispatch_offer(
        &self,
        i: Id,
        en_route: bool,
    ) -> Result<GangwayDispatchOffer, &'static str> {
        let damage = self.gangway_damage();
        let a = self.get(i);
        let p = &self.s.data.people[i];
        let now = self.s.clock.now;
        if damage.repair.is_some() || damage.survey.is_some() {
            return Err("The repair or survey has already started");
        }
        if damage.request.is_none() || self.gangway_spare().is_none() {
            return Err("The crew needs a confirmed repair and a spare pin");
        }
        if !self.gangway_survey_safe() {
            return Err("Conditions are unsafe for a survey flight");
        }
        let elapsed = if !en_route && a.end > now {
            (now - a.start) as i32
        } else {
            0
        };
        if !p.is_active()
            || p.machine.is_none()
            || a.ill_until > now
            || Self::fatigue_after(a.fatigue, a.act, elapsed) >= 850
            || a.strain + if a.act == Work { elapsed } else { 0 } >= 350
        {
            return Err("Jetty is unfit to fly");
        }
        if a.icon_battery.returning || icon_power::docked(a, p.home) {
            return Err("Jetty is on a charging turn");
        }
        if self.air_trip(i).is_some()
            || self.air_service().is_some_and(|(flight, _)| {
                flight.disruption() == crate::air_service::AirDisruption::Incident
            })
            || self.on_service_run(i)
            || a.workshop_task.is_some()
            || a.partner.is_some()
            || a.seat.is_some()
            || a.chore_run.is_some()
            || a.errand.is_some()
            || !en_route
                && (a.plan.is_some()
                    || !matches!(a.act, Work | Wait | Rest)
                    || a.act == Work && a.room != p.job)
        {
            return Err("Jetty is occupied with another activity or assignment");
        }
        let route = self.gangway_dispatch_route(i, a.room, p.job)?;
        self.gangway_dispatch_route(i, p.job, p.home)?;
        let walk = self.travel_minutes(i, a.room, p.job);
        let back = self
            .walk_estimate(i, p.job, p.home)
            .ok_or("No open route back to the dock")?;
        if !(360..1140).contains(&(now % 1440)) || now % 1440 + walk + SURVEY_MINUTES >= 1140 {
            return Err("The survey would miss the operating window");
        }
        let cost = icon_power::RESERVE
            + (walk + back) * icon_power::draw(Travel, false)
            + SURVEY_MINUTES * icon_power::draw(Work, false);
        let margin = a
            .icon_battery
            .charge
            .checked_sub(cost)
            .ok_or("Jetty needs more charge for the survey and return reserve")?;
        Ok(GangwayDispatchOffer {
            route,
            // Preview shows the outbound leg in the first 30% of the sortie.
            arrival: now + walk + (SURVEY_MINUTES * 3).div_ceil(10),
            survey_ready: now + walk + SURVEY_MINUTES,
            margin,
            routine: (a.act == Work && a.end > now).then(|| p.task.clone()),
        })
    }

    fn gangway_dispatch_route(&self, i: Id, from: Id, to: Id) -> Result<Vec<Id>, &'static str> {
        let path = self
            .resident_route(i, from, to, None)
            .map_err(|blocked| blocked.detail())?;
        for (here, next) in std::iter::once(from)
            .chain(path.iter().copied())
            .zip(path.iter().copied())
        {
            if let Some(blocked) = self.closure_on(i, here, next) {
                return Err(blocked.detail());
            }
            if self.s.data.ferry_between(here, next).is_some() {
                return Err("Jetty cannot rush to the strip via a ferry transfer");
            }
        }
        self.planned_route(i, from, to)
            .ok_or("No permitted ground route")
    }

    pub fn dispatch_gangway_survey(&mut self, incident: u64) -> Result<u64, &'static str> {
        let dispatch = self
            .gangway_dispatch()
            .filter(|d| d.incident == incident)
            .ok_or("This gangway incident is no longer open")?;
        let offer = dispatch.offer?;
        let i = dispatch.pilot;
        let damage = self.gangway_damage();
        let (spell, order) = (damage.spell, damage.request.as_ref().unwrap().event);
        let detail = offer.routine.map_or_else(
            || "Observer sends Jetty to survey the broken gangway.".into(),
            |task| format!("Observer sends Jetty to survey the broken gangway, pausing {task}."),
        );
        let event = self.surge_log(i, "gangway_rush_dispatch", None, spell, detail, vec![order]);
        self.gangway_damage_mut().rush = Some(event);
        if self.get(i).end > self.s.clock.now {
            self.account_for_interrupted_chat(i, self.s.clock.now);
        }
        self.continue_gangway_dispatch(i);
        Ok(event)
    }

    pub(super) fn continue_gangway_dispatch(&mut self, i: Id) -> bool {
        let Some(site) = &self.surge_site else {
            return false;
        };
        if site.survey_pilot != Some(i) {
            return false;
        }
        let Some(damage) = self
            .s
            .surge
            .as_ref()
            .and_then(|s| s.gangway_damage.as_ref())
        else {
            return false;
        };
        let Some(order) = damage.rush else {
            return false;
        };
        let spell = damage.spell;
        let result = self.gangway_dispatch_offer(i, true);
        let reason = match result {
            Err(reason) => reason,
            Ok(_) if self.get(i).room == self.s.data.people[i].job => {
                self.gangway_damage_mut().rush = None;
                self.edit(i).plan = None;
                self.launch_gangway_survey(i, order);
                return true;
            }
            Ok(_) => {
                self.walk_surge(i, self.s.data.people[i].job);
                if self.get(i).end > self.s.clock.now {
                    return true;
                }
                "Jetty could not start the next leg"
            }
        };
        self.gangway_damage_mut().rush = None;
        self.surge_log(
            i,
            "gangway_rush_cancelled",
            None,
            spell,
            format!("Rush survey cancelled. {reason}."),
            vec![order],
        );
        false
    }

    fn consider_gangway_survey(&mut self, i: Id) -> bool {
        let damage = self.gangway_damage();
        let Some(request) = &damage.request else {
            return false;
        };
        let a = self.get(i);
        let runway = self.s.data.people[i].job;
        let now = self.s.clock.now;
        if damage.repair.is_some()
            || damage.survey.is_some()
            || damage.rush.is_some()
            || self.gangway_spare().is_none()
            || a.room != runway
            || a.fatigue >= 850
            || a.strain >= 350
            || now % 1440 + SURVEY_MINUTES >= 1140
            || !self.gangway_survey_safe()
        {
            return false;
        }
        let back = self.walk_estimate(i, runway, self.s.data.people[i].home);
        let flight_cost = SURVEY_MINUTES * icon_power::draw(Work, false);
        if a.icon_battery.returning
            || !back.is_some_and(|minutes| {
                a.icon_battery.charge
                    >= icon_power::RESERVE + flight_cost + minutes * icon_power::draw(Travel, false)
            })
        {
            return false;
        }
        self.launch_gangway_survey(i, request.event);
        true
    }

    fn launch_gangway_survey(&mut self, i: Id, order: u64) {
        let spell = self.gangway_damage().spell;
        let runway = self.s.data.people[i].job;
        let now = self.s.clock.now;
        let launch = self.surge_log(
            i,
            "gangway_survey_launch",
            None,
            spell,
            "Jetty takes off from Reach to circle the broken gangway and sight the hinge from above.".into(),
            vec![order],
        );
        self.gangway_damage_mut().survey = Some(GangwaySurvey::Flying {
            pilot: i,
            due: now + SURVEY_MINUTES,
            launch,
        });
        self.start(i, Wait, runway, SURVEY_MINUTES);
        self.edit(i).icon_battery.charge -= SURVEY_MINUTES * icon_power::draw(Work, false);
        self.edit(i).strain += 90;
    }

    fn gangway_survey_safe(&self) -> bool {
        let weather = self.weather();
        self.gangway_work_safe() && weather.wind_kmh <= SURVEY_MAX_WIND && !weather.fog
    }

    fn gangway_damage(&self) -> &GangwayDamage {
        self.s
            .surge
            .as_ref()
            .unwrap()
            .gangway_damage
            .as_ref()
            .unwrap()
    }

    fn gangway_damage_mut(&mut self) -> &mut GangwayDamage {
        self.s
            .surge
            .as_mut()
            .unwrap()
            .gangway_damage
            .as_mut()
            .unwrap()
    }

    fn gangway_spare(&self) -> Option<ThingRecord> {
        let part = self.thing(self.surge_site.as_ref()?.spare?)?;
        (part.left > 0 && self.kind_of(part.serial).key == "gangway-spare").then_some(part)
    }

    fn gangway_work_safe(&self) -> bool {
        let surge = self.s.surge.as_ref().unwrap();
        self.s.clock.now >= self.gangway_damage().spell.ends
            && surge.status != ApronStatus::Flooded
            && self.weather().wind_kmh
                <= self
                    .s
                    .data
                    .ferry_max_wind(self.surge_site.as_ref().unwrap().ferry)
    }

    fn log_gangway_delivery(&mut self, i: Id, part: u32, spell: Spell, order: u64, name: &str) {
        let event = self.surge_log(
            i,
            "gangway_part_delivered",
            Some(part),
            spell,
            format!("{name} sets the crate with the spare pin beside the broken gangway."),
            vec![order],
        );
        self.gangway_damage_mut().request.as_mut().unwrap().delivery = Some((i, event));
    }

    fn surge_log(
        &mut self,
        who: Id,
        kind: &str,
        cargo: Option<u32>,
        spell: Spell,
        detail: String,
        parents: Vec<u64>,
    ) -> u64 {
        let site = self.surge_site.as_ref().unwrap();
        let apron = site.apron;
        let event = self.log(
            who,
            if kind.starts_with("gangway_rush_") {
                "operator"
            } else {
                "weather"
            },
            kind,
            None,
            detail.clone(),
            Payload::Surge {
                apron,
                starts: spell.starts,
                ends: spell.ends,
                cargo,
            },
            parents,
        );
        let step = SurgeStep {
            event,
            time: self.s.clock.now,
            kind: kind.to_string(),
            actor: who,
            cargo: cargo.and_then(|serial| Some((serial, self.thing(serial)?.name))),
            detail,
        };
        let incidents = &mut self.s.surge_incidents;
        if kind == "surge_warning" {
            let site = self.surge_site.as_ref().unwrap();
            incidents.push_back(SurgeIncident {
                id: event,
                starts: spell.starts,
                ends: spell.ends,
                apron,
                yard: site.yard,
                crew: site.crew.clone(),
                steps: vec![step],
            });
            if incidents.len() > INCIDENTS_KEPT {
                incidents.pop_front();
            }
        } else if let Some(incident) = incidents
            .iter_mut()
            .rev()
            .find(|i| i.starts == spell.starts && i.ends == spell.ends)
        {
            incident.steps.push(step);
        }
        event
    }

    /// Called for due residents in commit order, so two hands never claim the same crate.
    pub(super) fn work_surge(&mut self, i: Id) -> bool {
        if self.attend_repair_meeting(i) {
            return true;
        }
        if self.work_gangway(i) {
            return true;
        }
        let (Some(site), Some(s)) = (&self.surge_site, &self.s.surge) else {
            return false;
        };
        let (apron, yard, ferry, kind) = (site.apron, site.yard, site.ferry, site.crate_kind);
        let here = self.get(i).room;
        let now = self.s.clock.now;
        let (status, spell, warning, flooded) = (s.status, s.spell, s.warning, s.flooded);

        if here == apron && status == ApronStatus::Flooded {
            self.walk_surge(i, ferry);
            return true;
        }
        if !site.crew.contains(&i) || self.s.data.district(here) != self.s.data.district(ferry) {
            return false;
        }
        let carried = self.crates_at(kind, Place::Carried(i)).next();
        if let Some(serial) = carried {
            let returning = status == ApronStatus::Open;
            let destination = if returning { apron } else { yard };
            if here != destination {
                self.walk_surge(i, destination);
            } else if self.set_down(i, serial) {
                let (event, location) = if returning {
                    ("cargo_returned", "back on the working apron")
                } else {
                    ("cargo_secured", "in the dry yard at Pier Walk")
                };
                let worker = &self.s.data.people[i].name;
                let name = self.thing(serial).unwrap().name;
                self.surge_log(
                    i,
                    event,
                    Some(serial),
                    spell,
                    format!("{worker} sets the {name} {location}."),
                    vec![warning],
                );
                return false;
            }
            return true;
        }
        let a = self.get(i);
        let finishing_inspection = s.inspection == Some((i, now));
        if !finishing_inspection
            && (a.plan.is_some()
                || a.workshop_task.is_some()
                || a.ill_until > now
                || !(360..1140).contains(&(now % 1440)))
        {
            return false;
        }
        if status == ApronStatus::AwaitingInspection {
            let inspection = self.s.surge.as_ref().unwrap().inspection;
            if inspection.is_some_and(|(worker, _)| worker != i) {
                return false;
            }
            if here != apron {
                self.walk_surge(i, apron);
                return true;
            }
            let worker = self.s.data.people[i].name.clone();
            if inspection.is_none() {
                const INSPECTION: Minute = 15;
                self.s.surge.as_mut().unwrap().inspection = Some((i, now + INSPECTION));
                self.surge_log(
                    i,
                    "apron_inspection",
                    None,
                    spell,
                    if self.s.surge.as_ref().unwrap().wet.is_empty() {
                        format!("{worker} checks the apron for damage.")
                    } else {
                        format!("{worker} checks the apron and opens the wet crates to drain.")
                    },
                    flooded.into_iter().collect(),
                );
                self.start(i, Wait, apron, INSPECTION);
                return true;
            }
            let wet = std::mem::take(&mut self.s.surge.as_mut().unwrap().wet);
            for serial in wet {
                if let Some(crate_) = self.thing(serial) {
                    self.surge_log(
                        i,
                        "cargo_recovered",
                        Some(serial),
                        spell,
                        format!(
                            "{worker} drains and checks the {} for use again.",
                            crate_.name
                        ),
                        flooded.into_iter().collect(),
                    );
                }
            }
            let surge = self.s.surge.as_mut().unwrap();
            surge.status = ApronStatus::Open;
            surge.inspection = None;
            self.surge_log(
                i,
                "apron_reopened",
                None,
                spell,
                format!("{worker} checks the footing and reopens Lantern Bay's working apron."),
                flooded.into_iter().collect(),
            );
            self.update_surge();
            return false;
        }

        let source = match status {
            ApronStatus::Warned => {
                // Allow time to reach the apron and walk out before the water arrives.
                let trip =
                    self.travel_minutes(i, here, apron) + self.travel_minutes(i, apron, ferry);
                if now + trip >= spell.starts {
                    return false;
                }
                apron
            }
            ApronStatus::Open => yard,
            _ => return false,
        };
        let Some(serial) = self
            .crates_at(kind, Place::Room(source))
            .find(|&t| self.can_hold(i, t))
        else {
            return false;
        };
        if here == source {
            if !self.pick_up(i, serial) {
                return false;
            }
            self.walk_surge(i, if source == apron { yard } else { apron });
        } else {
            self.walk_surge(i, source);
        }
        true
    }

    fn crates_at(&self, kind: Id, place: Place) -> impl Iterator<Item = u32> + '_ {
        self.things_at(place)
            .into_iter()
            .filter(move |&serial| self.thing(serial).is_some_and(|r| r.kind == kind))
    }

    fn walk_surge(&mut self, i: Id, to: Id) {
        self.run_activity_plan(
            i,
            Plan {
                act: Wait,
                to,
                peer: None,
                score: 0,
                why: None,
                packed: None,
                errand: None,
                chore: None,
                visit: None,
            },
        );
        // Recheck the apron and the cargo at every stop.
        self.end_walk_leg(i);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn rush_survey_interrupts_work_and_links_to_the_ferry_reopening() {
        let mut reopenings = Vec::new();
        for (rush, low_charge) in [(false, false), (true, false), (true, true)] {
            let mut sim = Sim::gangway_survey_scene(true);
            let offer = sim.gangway_dispatch().unwrap();
            let (pilot, incident) = (offer.pilot, offer.incident);
            let runway = sim.s.data.people[pilot].job;
            sim.start(pilot, Work, runway, 90);
            if low_charge {
                sim.edit(pilot).icon_battery.charge = icon_power::RESERVE;
            }
            let routine_end = sim.get(pilot).end;
            let intervention = if rush && !low_charge {
                let offer = sim.gangway_dispatch().unwrap().offer.unwrap();
                assert_eq!(offer.routine.as_deref(), Some("inspect landing approaches"));
                let event = sim.dispatch_gangway_survey(incident).unwrap();
                assert!(sim.dispatch_gangway_survey(incident).is_err());
                assert_eq!(sim.get(pilot).end, offer.survey_ready);
                assert_eq!(sim.bay_gangway_survey().map(|(i, _)| i), Some(pilot));
                Some(event)
            } else {
                if low_charge {
                    assert_eq!(
                        sim.dispatch_gangway_survey(incident),
                        Err("Jetty needs more charge for the survey and return reserve")
                    );
                }
                assert_eq!(sim.get(pilot).end, routine_end);
                None
            };
            sim.advance(3430);
            let story = sim
                .surge_incidents()
                .find(|row| row.id == incident)
                .unwrap();
            let launch = story.of_kind("gangway_survey_launch").collect::<Vec<_>>();
            assert!(launch.len() <= 1);
            assert_eq!(
                story.of_kind("gangway_rush_dispatch").count(),
                usize::from(intervention.is_some())
            );
            let repair = story.of_kind("gangway_repair").next().unwrap();
            let reopened = story.of_kind("gangway_reopened").next().unwrap();
            assert_ne!(reopened.actor, pilot);
            if let Some(event) = intervention {
                let launch = sim
                    .s
                    .events
                    .iter()
                    .find(|row| row.id == launch[0].event)
                    .unwrap();
                assert!(launch.parents.contains(&event));
                let mapped = story.of_kind("gangway_survey_mapped").next().unwrap();
                let repair = sim
                    .s
                    .events
                    .iter()
                    .find(|row| row.id == repair.event)
                    .unwrap();
                assert!(repair.parents.contains(&mapped.event));
            }
            reopenings.push(reopened.time);
        }
        assert!(reopenings[1] < reopenings[0], "{reopenings:?}");

        let mut sim = Sim::gangway_survey_scene(true);
        let dispatch = sim.gangway_dispatch().unwrap();
        let pilot = dispatch.pilot;
        let home = sim.s.data.people[pilot].home;
        let runway = sim.s.data.people[pilot].job;
        sim.edit(pilot).room = home;
        sim.start(pilot, Rest, home, 60);
        let offer = sim.gangway_dispatch().unwrap().offer.unwrap();
        assert_eq!(offer.route.last(), Some(&runway));
        sim.dispatch_gangway_survey(dispatch.incident).unwrap();
        assert_eq!(sim.get(pilot).room, home);
        assert_eq!(sim.get(pilot).act, Travel);
        assert!(sim.bay_gangway_survey().is_none());
        let (state, agents) = sim.snapshot();
        let sim = Sim::restore(state, agents).unwrap();
        assert!(sim.gangway_damage().rush.is_some());
    }

    #[test]
    pub(crate) fn jetty_surveys_the_hinge_and_the_crew_reopens_the_crossing_sooner() {
        let mut reopenings = Vec::new();
        for available in [true, false] {
            let mut sim = Sim::gangway_survey_scene(available);
            let pilot = sim.surge_site.as_ref().unwrap().survey_pilot.unwrap();
            if available {
                sim.advance(sim.s.clock.now + 1);
                assert_eq!(sim.bay_gangway_survey().map(|(i, _)| i), Some(pilot));
                assert!(sim.bay_gangway_closed());
                let (state, agents) = sim.snapshot();
                sim = Sim::restore(state, agents).unwrap();
                assert_eq!(sim.bay_gangway_survey().map(|(i, _)| i), Some(pilot));
            }
            sim.advance(3430);
            assert!(!sim.bay_gangway_closed());
            let incident = sim.surge_incidents().next().unwrap();
            let delivered = incident.of_kind("gangway_part_delivered").next().unwrap();
            let repair = incident.of_kind("gangway_repair").next().unwrap();
            let reopened = incident.of_kind("gangway_reopened").next().unwrap();
            let mapped = incident.of_kind("gangway_survey_mapped").next();
            assert_eq!(mapped.map(|step| step.actor), available.then_some(pilot));
            assert_ne!(delivered.actor, pilot);
            assert_ne!(repair.actor, delivered.actor);
            assert_ne!(repair.actor, pilot);
            assert_eq!(reopened.actor, repair.actor);
            assert_eq!(
                reopened.time - repair.time,
                if available {
                    SURVEYED_REPAIR_MINUTES
                } else {
                    REPAIR_MINUTES
                }
            );
            let event = sim.s.events.iter().find(|e| e.id == repair.event).unwrap();
            assert!(event.parents.contains(&delivered.event));
            if let Some(mapped) = mapped {
                assert!(event.parents.contains(&mapped.event));
            }
            reopenings.push(reopened.time);
        }
        assert!(reopenings[0] < reopenings[1], "{reopenings:?}");
    }

    #[test]
    pub(crate) fn spindle_lifts_the_ramp_or_the_fitter_uses_the_shore_jack() {
        let mut reopenings = Vec::new();
        for available in [true, false] {
            let mut sim = Sim::gangway_icons_scene(true, available);
            let spindle = sim.surge_site.as_ref().unwrap().salvage_worker.unwrap();
            sim.advance(sim.s.clock.now + 1);
            assert_eq!(
                sim.bay_gangway_lift().map(|(i, _)| i),
                available.then_some(spindle)
            );
            let (state, agents) = sim.snapshot();
            let mut sim = Sim::restore(state, agents).unwrap();
            assert_eq!(
                sim.bay_gangway_lift().map(|(i, _)| i),
                available.then_some(spindle)
            );
            let mut jacking = false;
            for minute in sim.s.clock.now + 1..3430 {
                sim.advance(minute);
                jacking |= sim.bay_gangway_jacking().is_some();
                if !sim.bay_gangway_closed() {
                    break;
                }
            }
            assert_eq!(jacking, !available);
            assert!(!sim.bay_gangway_closed());
            let incident = sim.surge_incidents().next().unwrap();
            let mapped = incident.of_kind("gangway_survey_mapped").next().unwrap();
            let lifted = incident.of_kind("gangway_lift_blocked_up").next();
            let fitting = incident.of_kind("gangway_repair").next().unwrap();
            let reopened = incident.of_kind("gangway_reopened").next().unwrap();
            reopenings.push(reopened.time);
            assert_eq!(lifted.map(|lift| lift.actor), available.then_some(spindle));
            assert_ne!(fitting.actor, spindle);
            assert_ne!(mapped.actor, spindle);
            assert_eq!(
                reopened.time - fitting.time,
                SURVEYED_REPAIR_MINUTES - if available { JACK_MINUTES } else { 0 }
            );
            let event = sim
                .s
                .events
                .iter()
                .find(|event| event.id == fitting.event)
                .unwrap();
            assert!(event.parents.contains(&mapped.event));
            if let Some(lift) = lifted {
                assert!(event.parents.contains(&lift.event));
            }
        }
        assert!(reopenings[0] < reopenings[1], "{reopenings:?}");
    }

    #[test]
    fn a_braced_gangway_keeps_the_seeded_crossing_in_service() {
        const SEED: u64 = 988;
        const WARNING: Minute = 639;
        const SURGE: Minute = 2079;
        const EBB: Minute = 3159;
        let (state, mut agents) = Sim::initial_state(SEED, VILLAGE);
        let site = SurgeSite::new(&state.data).unwrap();
        for i in site.crew {
            agents[i].ill_until = SURGE + 1;
        }
        let mut live = Sim::restore(state, agents).unwrap();
        live.advance(3300);
        assert!(live.bay_gangway_closed());
        // Save during fitting, with the original reopening deadline still in force.
        while live.bay_gangway_worker().is_none() && live.s.clock.now < 3430 - REPAIR_MINUTES {
            live.advance(live.s.clock.now + 1);
        }
        assert!(live.bay_gangway_worker().is_some());
        assert!(live.bay_gangway_closed());
        assert_eq!(
            live.thing(site.spare.unwrap()).unwrap().place,
            Place::Room(site.ferry)
        );
        let (state, agents) = live.snapshot();
        let mut live = Sim::restore(state, agents).unwrap();
        live.advance(3430);
        let incident = live.surge_incidents().next().unwrap();
        let resumed = incident.of_kind("gangway_shift_resumed").next().unwrap();
        assert!(
            incident
                .of_kind("gangway_shift_delayed")
                .any(|step| step.actor == resumed.actor)
        );
        assert!(incident.of_kind("gangway_reopened").next().unwrap().time < resumed.time);
        assert!(!live.bay_gangway_closed());
        assert!(live.thing(site.spare.unwrap()).is_none());

        for (prepared, missing_part) in [(true, false), (false, false), (false, true)] {
            let (mut state, mut agents) = Sim::initial_state(SEED, VILLAGE);
            let site = SurgeSite::new(&state.data).unwrap();
            let part = site.spare.unwrap();
            if missing_part {
                state.things.retain(|thing| thing.serial != part);
            }
            let ferry = site.ferry;
            let landing = state.data.rooms[ferry].parent;
            // Isolate the gangway gate from the ferry's independent wind gate.
            state.data.rooms[ferry].ferry.as_mut().unwrap().max_wind_kmh = 200;
            if !prepared {
                for &i in &site.crew {
                    agents[i].ill_until = SURGE + 1;
                }
            }
            let mut sim = Sim::restore(state, agents).unwrap();
            sim.advance(WARNING);
            assert_eq!(
                sim.surge_incidents()
                    .next()
                    .unwrap()
                    .warning()
                    .unwrap()
                    .time,
                WARNING
            );
            sim.advance(SURGE);
            assert_eq!(sim.bay_gangway_closed(), !prepared);

            let incident = sim.surge_incidents().next().unwrap();
            let outcome = incident
                .steps
                .iter()
                .find(|step| {
                    step.kind
                        == if prepared {
                            "gangway_held"
                        } else {
                            "gangway_broken"
                        }
                })
                .unwrap();
            let outcome_id = outcome.event;
            assert_eq!(outcome.time, SURGE);
            assert_eq!(
                incident.of_kind("gangway_braced").count(),
                usize::from(prepared)
            );
            assert!(
                sim.s
                    .events
                    .iter()
                    .find(|e| e.id == outcome_id)
                    .is_some_and(|e| e.parents.contains(&incident.flooded().unwrap().event))
            );

            let (state, agents) = sim.snapshot();
            let mut sim = Sim::restore(state, agents).unwrap();
            sim.advance(EBB);
            assert_eq!(sim.bay_gangway_closed(), !prepared);
            let rider = (0..sim.s.data.people.len())
                .find(|&i| {
                    let a = sim.get(i);
                    a.act != Travel
                        && a.boat.is_none()
                        && a.end > EBB
                        && !site.crew.contains(&i)
                        && sim
                            .surge_incidents()
                            .next()
                            .unwrap()
                            .of_kind("gangway_detour")
                            .all(|step| step.actor != i)
                        && sim.s.data.route_for(i, landing, ferry).as_deref() == Some(&[ferry])
                })
                .unwrap();
            crate::tests::relocate(&mut sim, rider, landing);
            let trip = |to| Plan {
                act: Wait,
                to,
                peer: None,
                score: 0,
                why: None,
                packed: None,
                errand: None,
                chore: None,
                visit: None,
            };
            sim.run_activity_plan(rider, trip(ferry));
            assert_eq!(sim.get(rider).act == Travel, prepared);
            if !prepared {
                let event = sim
                    .s
                    .events
                    .iter()
                    .rev()
                    .find(|e| e.kind == "gangway_detour" && e.actor == rider)
                    .unwrap();
                assert!(event.parents.contains(&outcome_id));
                let pier_walk = sim.s.data.rooms[landing].parent;
                assert!(!sim.gangway_blocks_leg(landing, pier_walk));
                sim.run_activity_plan(rider, trip(pier_walk));
                assert_eq!(sim.get(rider).act, Travel);
                assert_eq!(sim.get(rider).target, pier_walk);
            }
            sim.advance(EBB + 1440);
            assert_eq!(sim.bay_gangway_closed(), missing_part);
            assert_eq!(sim.thing(part).is_some(), prepared);
            assert_eq!(sim.surge_incidents().count(), 1);
            let incident = sim.surge_incidents().next().unwrap();
            assert_eq!(
                incident.of_kind("gangway_broken").count(),
                usize::from(!prepared)
            );
            assert_eq!(
                incident.of_kind("gangway_reopened").count(),
                usize::from(!prepared && !missing_part)
            );
            if missing_part {
                assert_eq!(incident.of_kind("gangway_part_missing").count(), 1);
                assert_eq!(incident.of_kind("gangway_repair").count(), 0);
            } else if !prepared {
                let delivered = incident.of_kind("gangway_part_delivered").next().unwrap();
                let repair = incident.of_kind("gangway_repair").next().unwrap();
                let reopened = incident.of_kind("gangway_reopened").next().unwrap();
                assert_eq!(incident.of_kind("gangway_part_delivered").count(), 1);
                assert_eq!(delivered.cargo.as_ref().unwrap().0, part);
                assert_eq!(repair.cargo, delivered.cargo);
                assert_ne!(delivered.actor, repair.actor);
                assert!(delivered.event < repair.event && repair.time < reopened.time);

                assert!(!sim.gangway_blocks_leg(landing, ferry));
            }
        }
    }
}
