//! The rare storm that takes a roof off.
//!
//! Most storms tear at roads and boats (`storms.rs`). About once a year, in
//! late summer or autumn, the tail of a typhoon arrives as a force-3 gale
//! (`storms::remnant`). At its peak the gusts strip the front-room roof off
//! the one or two houses that stand most open to that wind; houses in the lee
//! of high ground come through untouched and are the control. The damage is
//! saved on the house (`Upkeep::storm`) and is never random per minute.
//!
//! The house that takes the full force, the most exposed one, loses its
//! rafters too. Boards and twine can't mend that: the crew rebuilds the
//! frame in stages first (`storm_rebuild.rs`), while the less exposed house
//! is a one-visit re-roof. Both end with the same `reroof` chore.
//!
//! A stripped house loses its front room: nobody cooks, rests or does chores
//! there, and the household spends its at-home hours at the town's gathering
//! room instead. They sleep under another roof when lodging is available.
//! Once the wind drops, a
//! trades hand climbs up from the street with tarred twine from their own
//! stores and lifts the thrown-down boards back (`reroof`). That ends it.
//!
//! A save made before the re-roof chore existed never takes damage, so an old
//! game cannot be left with a roof nobody can mend.

use super::*;
use crate::storms::{Spell, remnant_near};

/// The chore kind a trades hand does to put a stripped roof back.
pub(crate) const REROOF: &str = "reroof";
/// At most this many houses lose their roof to one storm.
const HOUSES_HIT: usize = 2;
/// Only houses this open to the storm's wind are at risk: higher than flat
/// open ground (1.0), so a house with any shelter upwind is safe.
const EXPOSED: f64 = 1.0;
/// Nobody goes up a ladder in a wind like this.
const LADDER_WIND_KMH: u64 = 45;
/// Workplaces whose hands do roofing work, and what the crew is called.
const TRADES: [&str; 4] = [
    "reach-workshop",
    "bay-forge",
    "kitt-boatshed",
    "alder-grader-shed",
];

/// The minute a storm is at its worst: half-way through.
fn peak(sp: Spell) -> Minute {
    sp.starts + (sp.ends - sp.starts) / 2
}

impl Sim {
    /// This house's front room has no roof over it right now.
    pub fn front_room_lost(&self, home: Id) -> bool {
        self.s.upkeep.get(&home).is_some_and(|u| u.storm.broken())
    }

    /// Where a household with a stripped roof spends its at-home hours: the
    /// gathering room of its own town.
    pub fn storm_refuge(&self, home: Id) -> Option<Id> {
        let d = &self.s.data;
        let town = d.index.towns.get(d.district(home))?;
        Some(town.gather).filter(|&g| g != home && g < d.rooms.len())
    }

    /// Houses whose front room is out of use, in room order.
    pub fn stripped_houses(&self) -> Vec<Id> {
        self.s
            .upkeep
            .iter()
            .filter(|(_, u)| u.storm.broken())
            .map(|(&room, _)| room)
            .collect()
    }

    /// Whole houses a household lives in: a private room with beds that is
    /// its own household room and has no storey above it.
    fn roofed_homes(&self) -> Vec<Id> {
        let d = &self.s.data;
        (0..d.rooms.len())
            .filter(|&j| {
                let r = &d.rooms[j];
                !r.outdoor
                    && d.is_home(j)
                    && !d.rooms.iter().any(|o| o.parent == j && o.z > r.z)
                    && !self.household(j).is_empty()
            })
            .collect()
    }

    /// The houses this storm strips, most exposed first, and the most
    /// sheltered house as the untouched comparison.
    pub fn storm_targets(&self, sp: Spell) -> (Vec<Id>, Option<Id>) {
        let from = self.wind_from_deg_at(sp.starts);
        let d = &self.s.data;
        let mut homes: Vec<(f64, Id)> = self
            .roofed_homes()
            .into_iter()
            .map(|j| (self.wind_exposure_from(d.rooms[j].x, d.rooms[j].y, from), j))
            .collect();
        homes.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let hit: Vec<Id> = homes
            .iter()
            .filter(|(e, _)| *e > EXPOSED)
            .take(HOUSES_HIT)
            .map(|&(_, j)| j)
            .collect();
        let control = homes.last().map(|&(_, j)| j).filter(|j| !hit.contains(j));
        (hit, control)
    }

    /// When the next storm peak falls, if a remnant has yet to strike.
    pub(super) fn storm_strike_deadline(&self) -> Minute {
        let now = self.s.clock.now;
        remnant_near(self.s.seed, now)
            .map(peak)
            .filter(|&p| p > now && self.s.storm_struck != Some(p))
            .unwrap_or(Minute::MAX)
    }

    /// At the storm's peak, strip the exposed houses. Runs once per storm.
    pub(super) fn storm_strike(&mut self) {
        let (seed, now) = (self.s.seed, self.s.clock.now);
        let Some(sp) = remnant_near(seed, now) else {
            return;
        };
        let at = peak(sp);
        if now < at || now >= sp.ends || self.s.storm_struck == Some(at) {
            return;
        }
        self.s.storm_struck = Some(at);
        if !self.s.data.chores.iter().any(|c| c.kind == REROOF) {
            return;
        }
        let (hit, control) = self.storm_targets(sp);
        let what = Payload::Weather {
            spell: sp.kind,
            severity: sp.severity,
            starts: sp.starts,
            ends: sp.ends,
        };
        for (n, house) in hit.into_iter().enumerate() {
            if self.front_room_lost(house) {
                continue;
            }
            // The most exposed house takes the full force of the gusts: they
            // snap its rafters as well as lifting the boards.
            let frame = n == 0;
            let folk = self.household(house);
            let Some(&witness) = folk.first() else {
                continue;
            };
            let d = &self.s.data;
            let place = d.rooms[house].name.clone();
            let names: Vec<_> = folk.iter().map(|&i| d.people[i].name.clone()).collect();
            let refuge = self
                .storm_refuge(house)
                .map(|g| d.rooms[g].name.clone())
                .unwrap_or_else(|| "the neighbours".into());
            let spared = control
                .filter(|_| n == 0)
                .map(|c| format!(" {} in the lee came through untouched.", d.rooms[c].name))
                .unwrap_or_default();
            let (snapped, mend) = if frame {
                (
                    " and snapped the rafters under them",
                    "a crew rebuilds the frame and re-roofs it",
                )
            } else {
                ("", "a crew re-roofs it")
            };
            let event = self.log(
                witness,
                "weather",
                "roof_stripped",
                None,
                format!(
                    "The storm's gusts tore the boards off the front-room roof at {place}{snapped} and threw them into the yard. {} will spend their days at {refuge} and look for a place to sleep until {mend}.{spared}",
                    names.join(" and ")
                ),
                what.clone(),
                vec![],
            );
            let up = self.s.upkeep.entry(house).or_default();
            if frame {
                up.rebuild = Some(Rebuild::default());
            }
            let f = &mut up.storm;
            f.failed = Some(now);
            f.report = Some(event);
            f.failures = f.failures.saturating_add(1);
            // Rain through the open roof soaks the front room.
            self.soil(house, 40, 0);
            for i in folk {
                self.remember(
                    i,
                    event,
                    format!("The storm took the roof off our front room at {place}"),
                );
            }
        }
    }

    /// The storm is over and the wind is low enough for a ladder.
    pub(crate) fn storm_work_weather(&self) -> bool {
        self.spell().is_none() && self.weather().wind_kmh < LADDER_WIND_KMH
    }

    /// The next stripped house with a sound frame that a crew can re-roof
    /// now, in room order. A house whose rafters snapped waits here until
    /// its new frame is up. Live crews pick their house through the rebuild
    /// stages in `storm_rebuild`; the tests use this to read the same queue.
    #[cfg(test)]
    pub(crate) fn reroof_house(&self) -> Option<Id> {
        self.storm_job(REROOF)
    }

    /// Whether this resident is the kind of hand who re-roofs this house: a
    /// trades worker from the same town, or from anywhere when that town has
    /// none.
    pub(crate) fn reroof_crew(&self, i: Id, house: Id) -> bool {
        let d = &self.s.data;
        let trade = |p: &Person| TRADES.contains(&d.rooms[p.job].key.as_str());
        let town = &d.rooms[house].town;
        let p = &d.people[i];
        if !trade(p) || p.machine.is_some() {
            return false;
        }
        d.rooms[p.job].town == *town
            || !self
                .active_residents()
                .any(|q| trade(q) && d.rooms[q.job].town == *town)
    }

    /// Put the roof back on the house the crew was working on.
    pub(crate) fn settle_reroof(&mut self) -> String {
        // Whatever the wind has done since the crew started, the work they
        // finished stands.
        let Some(house) = self.storm_house(REROOF) else {
            return String::new();
        };
        let now = self.s.clock.now;
        let up = self.s.upkeep.entry(house).or_default();
        let rebuilt = up.rebuild.take().is_some();
        if rebuilt {
            up.rebuilds = up.rebuilds.saturating_add(1);
        }
        let f = &mut up.storm;
        *f = Fixture {
            tended: Some(now),
            saves: f.saves,
            failures: f.failures,
            ..Fixture::default()
        };
        let place = self.s.data.rooms[house].name.clone();
        if rebuilt {
            format!(
                "boarded over the new rafters at {place} and lashed them with tarred twine: the rebuilt front room is open and the household can come home"
            )
        } else {
            format!(
                "re-roofed the front room at {place}: lifted the thrown-down boards back and lashed them with tarred twine, so the household can use the room again"
            )
        }
    }

    /// A plain line for the house's panel while its front room is lost.
    pub fn storm_line(&self, room: Id) -> Option<String> {
        let f = self.s.upkeep.get(&room)?.storm;
        f.broken().then(|| {
            let refuge = self
                .storm_refuge(room)
                .map(|g| self.s.data.rooms[g].name.clone())
                .unwrap_or_else(|| "the neighbours".into());
            if let Some(work) = self.storm_rebuild(room) {
                return self.rebuild_line(work, &refuge);
            }
            format!(
                "Front room: roof stripped by the storm; the household spends its days at {refuge} until a crew re-roofs it"
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storm_rebuild::{FETCH, FRAME, SHORE};
    use crate::storms::{remnant, spell_in};

    /// The first storm remnant dealt to a seed in its first two years.
    fn first_remnant(seed: u64) -> Option<Spell> {
        (0..183)
            .filter_map(|w| spell_in(seed, w))
            .find(|&s| remnant(seed, s))
    }

    /// Remnants are rare: a few force-3 gales a year, but at most a couple
    /// of remnants, and some seeds see none at all.
    #[test]
    fn storm_remnants_are_rare_and_seasonal() {
        let mut total = 0;
        let mut quiet = 0;
        for seed in 0..40u64 {
            let n = (0..92)
                .filter_map(|w| spell_in(seed, w))
                .filter(|&s| remnant(seed, s))
                .inspect(|s| {
                    let day = s.starts / 1440 % 365;
                    assert!((213..305).contains(&day), "remnant on day {day}");
                })
                .count();
            assert!(n <= 3, "seed {seed} has {n} remnants in a year");
            total += n;
            quiet += usize::from(n == 0);
        }
        assert!((10..=60).contains(&total), "{total} remnants in 40 years");
        assert!(quiet > 5, "only {quiet} quiet years in 40");
        assert!(first_remnant(42).is_some());
    }

    /// The storm strips the most exposed houses and spares the sheltered
    /// one. The household then gives up its front room for the hall. Once
    /// the wind drops, a house whose rafters held is re-roofed in one visit,
    /// while the one whose rafters snapped is shored, waits on driftwood
    /// the store can't spare, gets one load of it, is reframed and is then
    /// re-roofed. Save round-trips keep the damage and the stage.
    #[test]
    fn a_storm_remnant_strips_exposed_roofs_until_a_crew_reroofs_them() {
        let mut sim = Sim::new(42, ISLAND);
        // Every store opens empty, and this test jumps the clock straight to
        // a late-summer remnant without the months of ferry hauls that fill
        // the driftwood store first. Put two rafter loads above the day's
        // own use there, as those hauls would have, so the rebuild can draw
        // its one load and still leave the store above its daily use.
        let wood = (0..sim.s.data.resources.len())
            .find(|&r| sim.s.data.resources[r].key == "driftwood")
            .expect("driftwood");
        sim.s.resources[wood].stored = 2 * RAFTER_KG + sim.s.data.resources[wood].daily_use;
        let sp = first_remnant(42).expect("seed 42 has a remnant");
        let (hit, control) = sim.storm_targets(sp);
        assert!(!hit.is_empty() && hit.len() <= HOUSES_HIT, "{hit:?}");
        let control = control.expect("a sheltered house");
        assert!(!hit.contains(&control));
        // Before the peak nothing has happened; at the peak it strikes once.
        sim.s.clock.now = peak(sp) - 1;
        sim.storm_strike();
        assert!(sim.stripped_houses().is_empty());
        assert_eq!(sim.storm_strike_deadline(), peak(sp));
        sim.s.clock.now = peak(sp);
        // Keep the opening activities valid for the save round-trip after the clock jump.
        sim.s.clock.queue.clear();
        for person in sim.s.data.active_residents() {
            let agent = &mut sim.agents[person.id];
            agent.start += sim.s.clock.now;
            agent.end += sim.s.clock.now;
            sim.s.clock.schedule(agent.end, person.id);
        }
        sim.storm_strike();
        assert_eq!(sim.stripped_houses(), {
            let mut h = hit.clone();
            h.sort();
            h
        });
        assert!(!sim.front_room_lost(control));
        let house = hit[0];
        assert!(sim.storm_line(house).is_some());
        assert!(sim.storm_line(control).is_none());
        let report = sim.upkeep(house).storm.report.expect("logged");
        assert!(sim.s.events.iter().any(|e| e.id == report));
        let failures = sim.upkeep(house).storm.failures;
        sim.storm_strike();
        assert_eq!(sim.upkeep(house).storm.failures, failures, "strikes once");
        assert!(sim.storm_refuge(house).is_some());
        // Survives a save and reload.
        let bytes = serde_json::to_vec(&sim.save_view()).unwrap();
        let (state, agents) = serde_json::from_slice(&bytes).unwrap();
        let mut sim = Sim::restore(state, agents).unwrap();
        assert!(sim.front_room_lost(house));
        // No crew climbs up while the storm is still blowing.
        assert_eq!(sim.reroof_house(), None);
        let crew = (0..sim.s.data.people.len())
            .find(|&p| sim.s.data.people[p].is_active() && sim.reroof_crew(p, house))
            .expect("a trades hand");
        // The most exposed house lost its rafters too: a rebuild. Any second
        // house kept its frame and is a one-visit re-roof.
        assert_eq!(sim.storm_rebuild(house), Some(Rebuild::default()));
        if let Some(&other) = hit.get(1) {
            assert!(sim.storm_rebuild(other).is_none());
        }
        let calm = (sp.ends..sp.ends + 4 * 1440)
            .step_by(60)
            .find(|&t| {
                sim.s.clock.now = t;
                sim.storm_work_weather()
            })
            .expect("a calm hour after the storm");
        sim.s.clock.now = calm;
        let street = sim.s.data.rooms[house].parent;
        // The wrecked house is not simply re-roofed: the crew shores it first.
        assert_ne!(sim.reroof_house(), Some(house));
        assert!(sim.care_wanted(crew, SHORE));
        assert_eq!(sim.care_site(SHORE), Some(street));
        // Meanwhile the house whose rafters held is mended in one visit.
        if let Some(&other) = hit.get(1) {
            assert_eq!(sim.reroof_house(), Some(other));
            let hand = (0..sim.s.data.people.len())
                .find(|&p| sim.s.data.people[p].is_active() && sim.reroof_crew(p, other))
                .expect("a trades hand for the second house");
            assert!(sim.care_wanted(hand, REROOF));
            assert!(!sim.settle_care(hand, REROOF).is_empty());
            assert!(!sim.front_room_lost(other));
            assert_eq!(sim.upkeep(other).rebuilds, 0);
        }
        // With the driftwood store empty, shoring finds the project held.
        let stock = sim.s.resources[wood].stored;
        assert!(stock >= RAFTER_KG + sim.s.data.resources[wood].daily_use);
        sim.s.resources[wood].stored = 0;
        assert!(!sim.settle_care(crew, SHORE).is_empty());
        let work = sim.storm_rebuild(house).unwrap();
        assert_eq!(work.stage, RoofWork::Fetch);
        let waiting = work.waiting.expect("the shortage is logged");
        let report = sim.upkeep(house).storm.report;
        assert!(
            sim.s
                .events
                .iter()
                .any(|e| e.id == waiting && e.parents.iter().copied().eq(report))
        );
        assert!(!sim.care_wanted(crew, FETCH));
        assert!(
            sim.storm_line(house)
                .unwrap()
                .contains("waiting on driftwood")
        );
        assert!(sim.front_room_lost(house), "the household stays out");
        // The haul comes in, and one builder collects one load from the store.
        sim.s.resources[wood].stored = stock;
        assert!(sim.care_wanted(crew, FETCH));
        assert_eq!(
            sim.care_site(FETCH),
            sim.s.data.resources[wood].destination_room
        );
        assert!(!sim.settle_care(crew, FETCH).is_empty());
        assert_eq!(sim.s.resources[wood].stored, stock - RAFTER_KG);
        // The house record survives a save: the stage and timber, once.
        let saved = serde_json::to_string(&sim.s.upkeep).unwrap();
        sim.s.upkeep = serde_json::from_str(&saved).unwrap();
        let work = sim.storm_rebuild(house).unwrap();
        assert_eq!(
            (work.stage, work.carrier, usize::from(work.timber_kg)),
            (RoofWork::Frame, Some(crew), RAFTER_KG)
        );
        assert!(!sim.care_wanted(crew, FETCH), "no second draw");
        assert!(sim.care_wanted(crew, FRAME));
        assert_eq!(sim.care_site(FRAME), Some(street));
        if let Some(other) = (0..sim.s.data.people.len())
            .find(|&p| p != crew && sim.s.data.people[p].is_active() && sim.reroof_crew(p, house))
        {
            assert!(!sim.care_wanted(other, FRAME), "the timber is with {crew}");
        }
        assert!(!sim.settle_care(crew, FRAME).is_empty());
        assert_eq!(sim.storm_rebuild(house).unwrap().stage, RoofWork::Board);
        assert!(sim.front_room_lost(house));
        // The boards go back on with the ordinary re-roof, and the room opens.
        assert_eq!(sim.reroof_house(), Some(house));
        assert!(sim.care_wanted(crew, REROOF));
        assert!(sim.settle_care(crew, REROOF).contains("rebuilt"));
        assert!(!sim.front_room_lost(house));
        assert!(sim.storm_rebuild(house).is_none());
        assert_eq!(sim.upkeep(house).rebuilds, 1);
        assert_eq!(sim.upkeep(house).storm.failures, 1);
        assert_eq!(sim.s.resources[wood].stored, stock - RAFTER_KG);
        assert!(sim.storm_mended_recently(house));
        assert!(sim.storm_history_line(house).unwrap().contains("rebuilt 1"));
        assert!(sim.storm_history_line(control).is_none());
        // A save from before rebuilds existed reads as a plain house.
        let old: Upkeep = serde_json::from_str(r#"{"dirt":0,"dishes":0}"#).unwrap();
        assert!(old.rebuild.is_none() && old.rebuilds == 0);
    }
}
