//! Inland flash floods: a gale that brings a day of heavy rain sends runoff
//! down a stream until it spills over the road or trail where that stream
//! crosses it.
//!
//! This is not a second storm engine. The trigger is the existing gale spell
//! (`storms.rs`) on a day whose seeded rainfall (`geography::rain_mm`) is
//! heavy, so it stays rare: about one or two a year on most seeds, and none
//! on a gale with ordinary rain. The place is not authored either. A flood
//! site is a street section whose line crosses a drained channel big enough
//! for Preview to draw as a stream (`Drainage::channels`), so the water can
//! only rise where a stream already runs under the road.
//!
//! The story then runs through systems the island already has:
//! - While the water is up, the leg over that section is closed to everyone,
//!   through the same `closure_on` check as the surge apron. A walker meets
//!   it at departure, turns back, and waits to choose again; higher ground
//!   and every other leg stay open.
//! - When the water goes down, walkers may cross again. A scoured road
//!   section is left worn past `ROAD_WORN`, with the receding as its report,
//!   so the town's road crew patches it through its ordinary shift
//!   (`walk/roads.rs`). Wheels stay off the section until that patch lands.
//! - The reopening names the patch that made it possible, and anyone turned
//!   back is noted again when they finally reach the place they set out for.
//!
//! Every incident is kept in the save after the water and the rolling event
//! log have moved on, so the flood can still be found later.
use super::*;
use crate::storms::{Spell, SpellKind};
use crate::walk::ROAD_WORN;

/// A gale day needs at least this much seeded rain to flood a stream.
const HEAVY_MM: u32 = 18;
/// Smallest drained channel, in lattice cells, that can flood a crossing.
/// It matches the size Preview draws as a stream, so a flood is always at a
/// stream an observer can see.
const STREAM_CELLS: u32 = 28;
/// Runoff takes this long after the gale breaks to reach the crossing.
const RUNOFF_LAG: Minute = 60;
/// The water takes this long to drain off after the gale passes.
const RECESSION: Minute = 180;
/// Wear a scoured road section is left at: one ordinary patch brings it back.
const SCOUR_WEAR: u8 = 85;
/// A scour nobody has patched in this long reopens to wheels anyway.
const UNPATCHED_LIMIT: Minute = 3 * 1440;
/// How long after reopening a turned-back trip is still watched for.
const RESUME_WATCH: Minute = 2 * 1440;
/// Past floods the island keeps told whole.
const KEPT: usize = 8;
/// Turned-back residents remembered per flood.
const TURNED_BACK_KEPT: usize = 16;

/// A place where a stream crosses a street section.
#[derive(Clone, Debug, PartialEq)]
pub struct FloodSite {
    pub section: Id,
    /// Where the stream crosses the section's line, on the map.
    pub at: (f64, f64),
    /// Drained lattice cells above the crossing: the stream's size.
    pub cells: u32,
    /// Whether a road crew in the section's town can patch it.
    pub crew: bool,
}

/// How far a flood has come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FloodStage {
    /// The water is over the crossing; nobody passes.
    Flooded,
    /// The water is down; walkers pass, wheels wait for the patch.
    Scoured,
    /// Open again to everyone.
    Reopened,
}

/// One resident who met the water and turned back.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FloodTurnBack {
    pub person: Id,
    /// Where they were heading.
    pub to: Id,
    pub at: Minute,
    pub event: u64,
    /// The event when they reached `to` after the crossing reopened, if they have.
    #[serde(default)]
    pub resumed: u64,
}

/// One flash flood as the island remembers it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FloodIncident {
    /// The flood event, which also keys the incident.
    pub id: u64,
    /// The gale that brought it; one flood per gale.
    pub spell: Spell,
    pub rain_mm: u32,
    pub section: Id,
    pub at: (f64, f64),
    pub cells: u32,
    /// The water is on the crossing from the flood event until this minute.
    pub recedes: Minute,
    /// The receding event; 0 while the water is up.
    #[serde(default)]
    pub receded: u64,
    /// The road patch that made the section fit for wheels, if any.
    #[serde(default)]
    pub repair: u64,
    /// Who laid that patch.
    #[serde(default)]
    pub repaired_by: Option<Id>,
    /// The reopening event; 0 until wheels may cross again.
    #[serde(default)]
    pub reopened: u64,
    #[serde(default)]
    pub reopened_at: Minute,
    #[serde(default)]
    pub turned_back: Vec<FloodTurnBack>,
}

impl FloodIncident {
    pub fn stage(&self) -> FloodStage {
        if self.reopened > 0 {
            FloodStage::Reopened
        } else if self.receded > 0 {
            FloodStage::Scoured
        } else {
            FloodStage::Flooded
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Floods {
    pub incidents: Vec<FloodIncident>,
    /// Control arm for a matched run: no new flood begins.
    disabled: bool,
    /// Residents a high ford turned back (`crossings.rs`), oldest first.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ford_turnbacks: Vec<crate::crossings::FordTurnBack>,
}

pub(crate) fn crosses(
    a: (f64, f64),
    b: (f64, f64),
    p: (f64, f64),
    q: (f64, f64),
) -> Option<(f64, f64)> {
    let r = (b.0 - a.0, b.1 - a.1);
    let s = (q.0 - p.0, q.1 - p.1);
    let denom = r.0 * s.1 - r.1 * s.0;
    if denom.abs() < 1e-9 {
        return None;
    }
    let t = ((p.0 - a.0) * s.1 - (p.1 - a.1) * s.0) / denom;
    let u = ((p.0 - a.0) * r.1 - (p.1 - a.1) * r.0) / denom;
    ((0. ..=1.).contains(&t) && (0. ..=1.).contains(&u)).then(|| (a.0 + r.0 * t, a.1 + r.1 * t))
}

/// Every street section that a drawn stream crosses, on this seed's ground.
fn survey(sim: &Sim) -> Vec<FloodSite> {
    let d = &sim.s.data;
    let streams: Vec<_> = sim
        .drainage
        .channels()
        .filter(|&(_, _, n)| n >= STREAM_CELLS)
        .collect();
    let crews: Vec<Id> = d
        .resources
        .iter()
        .filter(|r| r.key == "basalt")
        .filter(|r| {
            d.active_residents()
                .any(|p| p.job == r.work && p.machine.is_none())
        })
        .map(|r| d.district(r.work))
        .collect();
    // Only a section some room's approach uses is a crossing anyone walks.
    let mut used = vec![false; d.streets().len()];
    for door in 0..d.rooms.len() {
        let hub = d.rooms[door].parent;
        if hub == door {
            continue;
        }
        for &id in d.approach(door, hub) {
            if let Some(u) = used.get_mut(id) {
                *u = true;
            }
        }
    }
    let mut sites = vec![];
    for (id, street) in d.streets().iter().enumerate() {
        if !used[id] {
            continue;
        }
        let (a, b) = ((street.a[0], street.a[1]), (street.b[0], street.b[1]));
        let best = streams
            .iter()
            .filter_map(|&(p, q, n)| crosses(a, b, p, q).map(|at| (n, at)))
            .max_by_key(|&(n, _)| n);
        if let Some((cells, at)) = best {
            sites.push(FloodSite {
                section: id,
                at,
                cells,
                crew: street.road && crews.contains(&street.town),
            });
        }
    }
    sites
}

impl Sim {
    /// The street sections a stream crosses, where a flash flood can rise.
    pub fn flood_sites(&self) -> &[FloodSite] {
        self.flood_sites.get_or_init(|| survey(self))
    }

    /// Every flash flood still remembered, oldest first.
    pub fn flash_floods(&self) -> &[FloodIncident] {
        &self.s.flash_floods.incidents
    }

    /// The flood still keeping someone off its crossing, if any.
    pub fn open_flash_flood(&self) -> Option<&FloodIncident> {
        self.s
            .flash_floods
            .incidents
            .last()
            .filter(|f| f.reopened == 0)
    }

    /// Control arm for a matched run. A flood already begun still runs its course.
    pub fn suppress_flash_floods(&mut self) {
        self.s.flash_floods.disabled = true;
    }

    /// The gale due to flood a crossing: one with heavy rain on the day it breaks.
    fn flooding_gales(&self, now: Minute) -> impl Iterator<Item = Spell> + '_ {
        let seed = self.s.seed;
        let w = now / 1440 / 4;
        [w.checked_sub(1), Some(w), Some(w + 1)]
            .into_iter()
            .flatten()
            .filter_map(move |w| storms::spell_in(seed, w))
            .filter(move |s| {
                s.kind == SpellKind::Gale && geography::rain_mm(seed, s.starts / 1440) >= HEAVY_MM
            })
    }

    /// Whether the step from `here` to `next` crosses floodwater or, for
    /// wheels, the scour it left. The room named is the step's far end.
    pub(crate) fn flood_closes_leg(&self, i: Id, here: Id, next: Id) -> bool {
        let Some(flood) = self.open_flash_flood() else {
            return false;
        };
        let d = &self.s.data;
        if d.rooms.get(here).is_none() || d.rooms.get(next).is_none() {
            return false;
        }
        let adjacent = d.rooms[here].parent == next || d.rooms[next].parent == here;
        if !adjacent || !d.approach(here, next).contains(&flood.section) {
            return false;
        }
        match flood.stage() {
            FloodStage::Flooded => true,
            FloodStage::Scoured => self.travel_mode(i, here, next) == Mode::Wheels,
            FloodStage::Reopened => false,
        }
    }

    pub(super) fn flash_flood_deadline(&self) -> Minute {
        let now = self.s.clock.now;
        if let Some(f) = self.open_flash_flood()
            && f.receded == 0
        {
            return f.recedes.max(now + 1);
        }
        if self.s.flash_floods.disabled || self.flood_sites().is_empty() {
            return Minute::MAX;
        }
        self.flooding_gales(now)
            .map(|s| s.starts + RUNOFF_LAG)
            .filter(|&t| t > now)
            .min()
            .unwrap_or(Minute::MAX)
    }

    /// Advance any flood: let the water rise, recede, reopen the crossing,
    /// and notice turned-back trips that finally arrive.
    pub(super) fn update_flash_flood(&mut self) {
        if self.agents.is_empty() {
            return;
        }
        let now = self.s.clock.now;
        // Find the spell in its own statement so the gale iterator's borrow
        // of `self` ends before the flood mutates the world.
        let rising = if !self.s.flash_floods.disabled && self.open_flash_flood().is_none() {
            self.flooding_gales(now).find(|s| {
                (s.starts + RUNOFF_LAG..s.ends + RECESSION).contains(&now)
                    && !self.s.flash_floods.incidents.iter().any(|f| f.spell == *s)
            })
        } else {
            None
        };
        if let Some(spell) = rising {
            self.flood_rises(spell);
        }
        let Some(k) = self.s.flash_floods.incidents.len().checked_sub(1) else {
            return;
        };
        let flood = self.s.flash_floods.incidents[k].clone();
        if flood.receded == 0 && now >= flood.recedes {
            self.flood_recedes(k);
        } else if flood.receded > 0 && flood.reopened == 0 {
            self.try_reopen(k);
        }
        self.notice_resumed_trips(k);
    }

    /// The resident who sees the water first: someone who lives or works at a
    /// room the flooded section leads to, else anyone in that town.
    fn flood_witness(&self, section: Id) -> Id {
        let d = &self.s.data;
        let town = d.streets()[section].town;
        let rooms: Vec<Id> = (0..d.rooms.len())
            .filter(|&r| {
                d.rooms[r].parent != r && d.approach(r, d.rooms[r].parent).contains(&section)
            })
            .collect();
        let active = |p: &&Person| p.id < self.agents.len() && p.machine.is_none();
        d.active_residents()
            .filter(active)
            .find(|p| rooms.contains(&p.home) || rooms.contains(&p.job))
            .or_else(|| {
                d.active_residents()
                    .filter(active)
                    .find(|p| d.district(p.home) == town)
            })
            .or_else(|| d.active_residents().find(active))
            .map_or(0, |p| p.id)
    }

    fn flood_rises(&mut self, spell: Spell) {
        let seed = self.s.seed;
        let day = spell.starts / 1440;
        let rain = geography::rain_mm(seed, day);
        // A bridge deck stands clear of the runoff (`crossings.rs`), so only
        // a section still crossed at the water's own level can flood.
        let sites: Vec<&FloodSite> = self
            .flood_sites()
            .iter()
            .filter(|s| !self.bridged(s.section))
            .collect();
        // A crossing a crew can mend comes first; among those, the stream
        // that takes the storm is the seed's, not a fixed favourite.
        let pool: Vec<&FloodSite> = if sites.iter().any(|s| s.crew) {
            sites.iter().copied().filter(|s| s.crew).collect()
        } else {
            sites
        };
        let Some(site) = pool
            .get((draw(seed, 8930, day) % pool.len().max(1) as u64) as usize)
            .map(|s| (*s).clone())
        else {
            return;
        };
        let witness = self.flood_witness(site.section);
        let hub = self.flood_hub(site.section);
        let place = self.section_name(site.section);
        let detail = format!(
            "{} sees a stream burst its banks after {rain} mm of rain in the gale: floodwater is running over {place}, and nobody can cross until it goes down.",
            self.s.data.people[witness].name
        );
        let id = self.log(
            witness,
            "flood",
            "flooded",
            None,
            detail,
            Payload::FlashFlood {
                section: site.section,
                room: hub,
            },
            vec![],
        );
        let floods = &mut self.s.flash_floods.incidents;
        floods.push(FloodIncident {
            id,
            spell,
            rain_mm: rain,
            section: site.section,
            at: site.at,
            cells: site.cells,
            recedes: spell.ends + RECESSION,
            receded: 0,
            repair: 0,
            repaired_by: None,
            reopened: 0,
            reopened_at: 0,
            turned_back: vec![],
        });
        if floods.len() > KEPT {
            floods.remove(0);
        }
    }

    /// The outdoor room a section's approach leaves from: where an observer
    /// stands to see the crossing.
    fn flood_hub(&self, section: Id) -> Id {
        let d = &self.s.data;
        (0..d.rooms.len())
            .find(|&r| {
                let hub = d.rooms[r].parent;
                hub != r && d.approach(r, hub).contains(&section)
            })
            .map_or(0, |r| d.rooms[r].parent)
    }

    fn flood_recedes(&mut self, k: usize) {
        let flood = self.s.flash_floods.incidents[k].clone();
        let section = flood.section;
        let road = self.s.data.streets()[section].road;
        let witness = self.flood_witness(section);
        let place = self.section_name(section);
        let detail = if road {
            format!(
                "The water has gone down off {place}. Walkers can pick their way across again, but the road is scoured and carts must wait for it to be patched."
            )
        } else {
            format!(
                "The water has gone down off {place}. The trail is scoured bare but open again."
            )
        };
        let hub = self.flood_hub(section);
        let event = self.log_caused(
            witness,
            "flood",
            "receded",
            None,
            detail,
            Payload::FlashFlood { section, room: hub },
            vec![Cause::new(flood.id, Why::Follows).place(hub)],
        );
        let s = &mut self.s.surfaces[section];
        if road {
            // The receding is the section's worn report: the ordinary road
            // crew claims it and its patch names the flood as its cause.
            s.wear = s.wear.max(SCOUR_WEAR);
            s.worn = event;
        } else {
            s.tread = 0;
        }
        let f = &mut self.s.flash_floods.incidents[k];
        f.receded = event;
        if !road {
            f.reopened = event;
            f.reopened_at = self.s.clock.now;
        }
    }

    fn try_reopen(&mut self, k: usize) {
        let flood = self.s.flash_floods.incidents[k].clone();
        let section = flood.section;
        let now = self.s.clock.now;
        let sound = self.s.surfaces[section].wear < ROAD_WORN;
        let since = self
            .s
            .events
            .iter()
            .find(|e| e.id == flood.receded)
            .map_or(flood.recedes, |e| e.time);
        if !sound && now < since + UNPATCHED_LIMIT {
            return;
        }
        let patch = self
            .s
            .events
            .iter()
            .rev()
            .take_while(|e| e.id > flood.receded)
            .find(|e| {
                e.system == "roads"
                    && e.kind == "repair"
                    && matches!(e.payload, Payload::Repair { section: s, .. } if s == section)
            })
            .map(|e| (e.id, e.actor));
        let place = self.section_name(section);
        let hub = self.flood_hub(section);
        let (actor, detail, causes) = match patch.filter(|_| sound) {
            Some((repair, patcher)) => (
                patcher,
                format!(
                    "{place} is open to carts again: {} patched the scour the flood left.",
                    self.s.data.people[patcher].name
                ),
                vec![
                    Cause::new(repair, Why::Follows).who(patcher).place(hub),
                    Cause::new(flood.id, Why::Recorded),
                ],
            ),
            None => (
                self.flood_witness(section),
                format!(
                    "{place} is open to carts again, still rough: nobody has patched the scour the flood left."
                ),
                vec![Cause::new(flood.receded, Why::Follows).place(hub)],
            ),
        };
        let event = self.log_caused(
            actor,
            "flood",
            "reopened",
            None,
            detail,
            Payload::FlashFlood { section, room: hub },
            causes,
        );
        let f = &mut self.s.flash_floods.incidents[k];
        f.reopened = event;
        f.reopened_at = now;
        if let Some((repair, patcher)) = patch.filter(|_| sound) {
            f.repair = repair;
            f.repaired_by = Some(patcher);
        }
    }

    /// A resident refused at the water: noted once per flood, with where
    /// they were going, so their trip can be followed to its end.
    pub(super) fn note_flood_turnback(&mut self, i: Id, to: Id) {
        let Some(flood) = self.open_flash_flood().cloned() else {
            return;
        };
        if flood.turned_back.iter().any(|t| t.person == i)
            || flood.turned_back.len() >= TURNED_BACK_KEPT
        {
            return;
        }
        let hub = self.flood_hub(flood.section);
        let name = &self.s.data.people[i].name;
        let dest = self
            .s
            .data
            .rooms
            .get(to)
            .map_or("their errand", |r| r.name.as_str());
        let why = match flood.stage() {
            FloodStage::Flooded => "floodwater is over the road",
            _ => "the flood-scoured road is not fit for wheels yet",
        };
        let detail = format!(
            "{name} turns back on the way to {dest}: {why} at {}.",
            self.section_name(flood.section)
        );
        let event = self.log_caused(
            i,
            "flood",
            "turned back",
            None,
            detail,
            Payload::FlashFlood {
                section: flood.section,
                room: hub,
            },
            vec![Cause::new(flood.id, Why::Disrupted).place(hub)],
        );
        let now = self.s.clock.now;
        if let Some(f) = self.s.flash_floods.incidents.last_mut() {
            f.turned_back.push(FloodTurnBack {
                person: i,
                to,
                at: now,
                event,
                resumed: 0,
            });
        }
    }

    /// A turned-back resident who reaches the place they set out for once
    /// the way is open again: the end of that trip's story.
    fn notice_resumed_trips(&mut self, k: usize) {
        let flood = &self.s.flash_floods.incidents[k];
        let open_since = match flood.stage() {
            FloodStage::Flooded => return,
            // Walkers may pass once the water is down.
            FloodStage::Scoured | FloodStage::Reopened => self
                .s
                .events
                .iter()
                .find(|e| e.id == flood.receded)
                .map_or(flood.recedes, |e| e.time),
        };
        let now = self.s.clock.now;
        if now > open_since + RESUME_WATCH && flood.reopened > 0 {
            return;
        }
        let arrived: Vec<(usize, FloodTurnBack)> = flood
            .turned_back
            .iter()
            .enumerate()
            .filter(|(_, t)| {
                t.resumed == 0
                    && self.agents.get(t.person).is_some_and(|a| a.room == t.to)
                    && self.s.data.people[t.person].is_active()
            })
            .map(|(n, t)| (n, t.clone()))
            .collect();
        let (section, id) = (flood.section, flood.id);
        let hub = self.flood_hub(section);
        for (n, t) in arrived {
            let detail = format!(
                "{} reaches {} after all, {} minutes after the floodwater turned them back.",
                self.s.data.people[t.person].name,
                self.s.data.rooms[t.to].name,
                now.saturating_sub(t.at)
            );
            let event = self.log_caused(
                t.person,
                "flood",
                "resumed",
                None,
                detail,
                Payload::FlashFlood { section, room: hub },
                vec![
                    Cause::new(t.event, Why::Follows).place(t.to),
                    Cause::new(id, Why::Recorded),
                ],
            );
            self.s.flash_floods.incidents[k].turned_back[n].resumed = event;
        }
    }
}

#[cfg(test)]
mod tests;
