//! The ferry crew's response to a severe gale at Lantern Bay.

use super::*;
use crate::storms::Spell;

const NOTICE: Minute = 1440;
const BRACE_MINUTES: Minute = 15;
const REPAIR_MINUTES: Minute = 45;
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
    pub fn gangway_steps(&self) -> impl Iterator<Item = &SurgeStep> {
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
}

pub(super) struct SurgeSite {
    apron: Id,
    yard: Id,
    ferry: Id,
    crate_kind: Id,
    gangway: Option<u32>,
    crew: Vec<Id>,
}

impl SurgeSite {
    pub(super) fn new(data: &Content) -> Option<Self> {
        let room = |key| data.rooms.iter().position(|r| r.key == key);
        let ferry = room("bay-ferry")?;
        let crew: Vec<_> = data
            .people
            .iter()
            .enumerate()
            .filter_map(|(i, p)| (p.job == ferry && p.machine.is_none()).then_some(i))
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
            crate_kind: data
                .thing_kinds
                .iter()
                .position(|k| k.key == "dock-crate")?,
            crew,
        })
    }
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
            && let Some((worker, due, start)) = damage.repair
            && worker == i
            && now >= due
        {
            let spell = damage.spell;
            self.s
                .surge
                .as_mut()
                .unwrap()
                .gangway_damage
                .as_mut()
                .unwrap()
                .repair = None;
            if at_gangway && now == due && !matches!(self.bay_apron_status(), ApronStatus::Flooded)
            {
                let Some((serial, _)) = self.bay_gangway() else {
                    return;
                };
                let full = self.kind_of(serial).durability;
                self.things
                    .set::<things::Durability>(serial, |d| d.0 = full);
                self.s.surge.as_mut().unwrap().gangway_damage = None;
                let name = &self.s.data.people[i].name;
                self.surge_log(i, "gangway_reopened", None, spell,
                    format!("{name} seats the salvaged hinge pin and reopens Lantern Bay’s ferry crossing."),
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
        let person = &self.s.data.people[i];
        // The ferry crew own the job. A rested smith already on the quay can
        // take it on too, if they have time before their own next commitment.
        let smith = self.s.data.rooms[person.job].key == "bay-forge";
        if damage.repair.is_some()
            || now < damage.spell.ends
            || surge.status == ApronStatus::Flooded
            || self.s.data.district(here) != self.s.data.district(ferry)
            || !(crew
                || smith
                    && (here == site.yard || here == ferry)
                    && a.fatigue < 450
                    && a.hunger < 450)
        {
            return false;
        }
        if here != ferry {
            self.walk_surge(i, ferry);
            return true;
        }

        let (spell, parent) = (damage.spell, damage.event);
        let name = &self.s.data.people[i].name;
        let start = self.surge_log(
            i,
            "gangway_repair",
            None,
            spell,
            format!("{name} takes the gangway repair and works the hinge back onto its pin."),
            vec![parent],
        );
        self.s
            .surge
            .as_mut()
            .unwrap()
            .gangway_damage
            .as_mut()
            .unwrap()
            .repair = Some((i, now + REPAIR_MINUTES, start));
        self.start(i, Wait, ferry, REPAIR_MINUTES);
        true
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
            "weather",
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
        self.edit(i).plan = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_braced_gangway_keeps_the_seeded_crossing_in_service() {
        const SEED: u64 = 988;
        const WARNING: Minute = 639;
        const SURGE: Minute = 2079;
        const EBB: Minute = 3159;
        for prepared in [true, false] {
            let (mut state, mut agents) = Sim::initial_state(SEED, VILLAGE);
            let site = SurgeSite::new(&state.data).unwrap();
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
            assert!(!sim.bay_gangway_closed());
            assert_eq!(sim.surge_incidents().count(), 1);
            let incident = sim.surge_incidents().next().unwrap();
            assert_eq!(
                incident.of_kind("gangway_broken").count(),
                usize::from(!prepared)
            );
            assert_eq!(
                incident.of_kind("gangway_reopened").count(),
                usize::from(!prepared)
            );
        }
    }
}
