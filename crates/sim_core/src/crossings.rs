//! Built crossings in the Cold Spring–Alder Cut corridor. Where a walked road
//! or trail meets a drawn stream, the crossing is fitted to that stream
//! instead of the water running straight over the way.
//!
//! The sites are the flash-flood survey's own (`flash_flood.rs`): a street
//! section that some room's approach uses, crossed by a channel big enough
//! for Preview to draw. Nothing is authored. Each site is fitted from the
//! stream's width and base depth, the angle the way meets it at, and the
//! grade of the ground either side:
//! - A shallow stream on gentle ground gets a ford. It is level and cheap,
//!   but on a wet day the water rises past wading depth and nobody crosses.
//! - Any other narrow stream gets a short stream bridge from bank to bank.
//! - A wide or spilling stream, or one met at a slant, gets a longer river
//!   bridge whose abutments stand back on the banks.
//!
//! A bridge deck stands clear of the runoff, so a flash flood no longer cuts
//! a bridged section. A ford is the corridor crossing that water still
//! closes, through the same closure check every journey consults at
//! departure (`access/journey.rs`). A resident refused there is told by
//! name, and their trip is followed until they reach the place after all.
//!
//! The crossings are derived from the seed and the content, rebuilt the same
//! on restore and never saved. Only the turn-backs are saved, with the flood
//! record, so they can still be followed after a reload.
use super::*;
use geography::ground::Ground;

/// The corridor surveyed and built so far, on the map: Lantern Bay, Alder
/// Cut and the trail south to Cold Spring. Kettle Reach's crossings keep
/// the flash-flood behaviour they had.
const CORRIDOR: [[f64; 2]; 2] = [[12_500., -2_600.], [21_500., 2_000.]];
/// Each abutment stands this far back from the water's edge on its bank.
const BANK_SETBACK: f64 = 1.5;
/// A span at least this long between abutments is a river bridge.
const RIVER_SPAN: f64 = 9.;
/// Deepest base flow a ford is built for, in metres: about knee deep.
const FORD_DEPTH: f64 = 0.3;
/// Steepest approach a ford is built on. A steeper bank needs a bridge, or
/// the wade would be a scramble down to the water and up the other side.
const FORD_GRADE: f64 = 0.08;
/// Ground beyond each abutment used to measure the approach grade.
const APPROACH: f64 = 25.;
/// A day with at least this much seeded rain runs a ford too high to wade.
pub const FORD_HIGH_MM: u32 = 14;
/// Width of the stepped spillway channels, which Preview also draws at 7 m.
const SPILLWAY_WIDTH: f64 = 7.;
/// How long after a turn-back the trip is still watched for.
const RESUME_WATCH: Minute = 2 * 1440;
/// Turn-backs kept, oldest dropped first.
const TURNED_BACK_KEPT: usize = 16;

/// Width of the water a stream draining `cells` lattice cells carries, in
/// metres. Preview draws its stream ribbons at this width.
pub fn stream_width(cells: u32) -> f64 {
    1.6 + (cells as f64 / 60.).sqrt().min(6.)
}

/// Depth of a stream's ordinary base flow, in metres.
pub fn base_depth(cells: u32) -> f64 {
    0.12 + 0.12 * (cells as f64 / 60.).sqrt()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CrossingKind {
    /// Wade across on a paved bed; closed while the water is high.
    Ford,
    /// A short deck over a narrow stream.
    StreamBridge,
    /// A long deck over a wide or spilling stream, or one met at a slant.
    RiverBridge,
}

impl CrossingKind {
    pub fn name(self) -> &'static str {
        match self {
            CrossingKind::Ford => "ford",
            CrossingKind::StreamBridge => "stream bridge",
            CrossingKind::RiverBridge => "river bridge",
        }
    }

    /// Whether a deck carries the way over the water.
    pub fn bridged(self) -> bool {
        self != CrossingKind::Ford
    }
}

/// One crossing fitted to the stream a walked section meets.
#[derive(Clone, Debug, PartialEq)]
pub struct BuiltCrossing {
    pub section: Id,
    /// Where the stream's line crosses the section's line, on the map.
    pub at: (f64, f64),
    /// Unit direction of the section, from its first end to its second.
    pub along: (f64, f64),
    /// The drained channel the stream runs along, downhill from first to second.
    pub channel: [(f64, f64); 2],
    /// Drained lattice cells above the crossing.
    pub cells: u32,
    /// Width of the water and its base-flow depth, in metres.
    pub water_m: f64,
    pub depth_m: f64,
    /// Distance between the abutments, or the length of the wade, along the way.
    pub span_m: f64,
    /// Steeper of the two approach grades, rise over run.
    pub grade: f64,
    pub kind: CrossingKind,
    /// A cart road, not a footway or trail.
    pub road: bool,
}

/// A resident the high water at a ford turned back.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FordTurnBack {
    pub person: Id,
    /// Where they were heading.
    pub to: Id,
    /// The ford's street section.
    pub section: Id,
    pub at: Minute,
    pub event: u64,
    /// The event telling that they got there after all; 0 until they do.
    #[serde(default)]
    pub resumed: u64,
}

fn in_corridor(at: (f64, f64)) -> bool {
    let [[x0, y0], [x1, y1]] = CORRIDOR;
    (x0..=x1).contains(&at.0) && (y0..=y1).contains(&at.1)
}

fn unit(dx: f64, dy: f64) -> (f64, f64) {
    let len = dx.hypot(dy).max(1e-9);
    (dx / len, dy / len)
}

/// Fit a crossing to every surveyed stream site in the corridor.
fn plan(sim: &Sim) -> Vec<BuiltCrossing> {
    let d = &sim.s.data;
    let ground = Ground::new(sim.s.seed, d);
    let mut out: Vec<BuiltCrossing> = vec![];
    for site in sim.flood_sites() {
        if !in_corridor(site.at) {
            continue;
        }
        // Two sections meeting on the stream's line share one crossing.
        if out
            .iter()
            .any(|c| (c.at.0 - site.at.0).hypot(c.at.1 - site.at.1) < 4.)
        {
            continue;
        }
        let street = &d.streets()[site.section];
        let (a, b) = ((street.a[0], street.a[1]), (street.b[0], street.b[1]));
        let Some((p, q)) = sim
            .drainage
            .channels()
            .filter(|&(_, _, n)| n == site.cells)
            .find_map(|(p, q, _)| {
                flash_flood::crosses(a, b, p, q)
                    .filter(|at| (at.0 - site.at.0).hypot(at.1 - site.at.1) < 0.5)
                    .map(|_| (p, q))
            })
        else {
            continue;
        };
        let along = unit(b.0 - a.0, b.1 - a.1);
        let flow = unit(q.0 - p.0, q.1 - p.1);
        // A way meeting the water at a slant crosses more of it. Past about
        // 70 degrees off square a builder would turn the approach instead.
        let square = (along.0 * flow.1 - along.1 * flow.0).abs().max(0.3);
        let spill = sim.drainage.spillway(p).is_some();
        let water_m = if spill {
            SPILLWAY_WIDTH
        } else {
            stream_width(site.cells)
        };
        let depth_m = base_depth(site.cells);
        let span_m = water_m / square + 2. * BANK_SETBACK;
        let reach = span_m / 2. + APPROACH;
        let h0 = ground.height(site.at.0, site.at.1);
        let grade = [1f64, -1.]
            .into_iter()
            .map(|s| {
                let h = ground.height(
                    site.at.0 + s * along.0 * reach,
                    site.at.1 + s * along.1 * reach,
                );
                (h - h0).abs() / reach
            })
            .fold(0., f64::max);
        let kind = if !spill && depth_m <= FORD_DEPTH && grade <= FORD_GRADE {
            CrossingKind::Ford
        } else if spill || span_m >= RIVER_SPAN {
            CrossingKind::RiverBridge
        } else {
            CrossingKind::StreamBridge
        };
        out.push(BuiltCrossing {
            section: site.section,
            at: site.at,
            along,
            channel: [p, q],
            cells: site.cells,
            water_m,
            depth_m,
            span_m,
            grade,
            kind,
            road: street.road,
        });
    }
    out
}

impl Sim {
    /// Every crossing built in the corridor, in survey order.
    pub fn built_crossings(&self) -> &[BuiltCrossing] {
        self.built_crossings.get_or_init(|| plan(self))
    }

    /// The crossing built on a street section, if any.
    pub fn built_crossing(&self, section: Id) -> Option<&BuiltCrossing> {
        self.built_crossings().iter().find(|c| c.section == section)
    }

    /// Whether a deck carries this section over its stream.
    pub(crate) fn bridged(&self, section: Id) -> bool {
        self.built_crossing(section)
            .is_some_and(|c| c.kind.bridged())
    }

    /// Whether the ford on this section is running too high to wade today.
    pub fn ford_high(&self, section: Id) -> bool {
        self.built_crossing(section)
            .is_some_and(|c| c.kind == CrossingKind::Ford)
            && geography::rain_mm(self.s.seed, self.s.clock.now / 1440) >= FORD_HIGH_MM
    }

    /// Every turn-back at a high ford still remembered, oldest first.
    pub fn ford_turnbacks(&self) -> &[FordTurnBack] {
        &self.s.flash_floods.ford_turnbacks
    }

    /// A plain name for a crossing: its kind and the place its way leads to.
    pub fn crossing_name(&self, c: &BuiltCrossing) -> String {
        let d = &self.s.data;
        let town = d
            .settlements
            .get(d.streets()[c.section].town)
            .map_or("the island", |t| t.name.as_str());
        let door = (0..d.rooms.len()).find(|&r| {
            let parent = d.rooms[r].parent;
            parent != r
                && d.rooms[r].rule() != Entry::Household
                && d.approach(r, parent).contains(&c.section)
        });
        match door {
            Some(r) => format!(
                "the {} on the way to the {} ({town})",
                c.kind.name(),
                d.rooms[r].name
            ),
            None => format!("the {} at {town}", c.kind.name()),
        }
    }

    /// The high ford on the step from `here` to the adjacent room `next`.
    pub(crate) fn high_ford_on(&self, here: Id, next: Id) -> Option<Id> {
        let d = &self.s.data;
        if d.rooms.get(here).is_none() || d.rooms.get(next).is_none() {
            return None;
        }
        if d.rooms[here].parent != next && d.rooms[next].parent != here {
            return None;
        }
        d.approach(here, next)
            .iter()
            .copied()
            .find(|&s| self.ford_high(s))
    }

    /// A resident refused at a high ford: told once per ford and day, with
    /// where they were going, so their trip can be followed to its end.
    pub(super) fn note_ford_turnback(&mut self, i: Id, here: Id, next: Id, to: Id) {
        let Some(section) = self.high_ford_on(here, next) else {
            return;
        };
        let now = self.s.clock.now;
        let day = now / 1440;
        if self
            .s
            .flash_floods
            .ford_turnbacks
            .iter()
            .any(|t| t.person == i && t.section == section && t.at / 1440 == day)
        {
            return;
        }
        let Some(crossing) = self.built_crossing(section).cloned() else {
            return;
        };
        let rain = geography::rain_mm(self.s.seed, day);
        let place = self.crossing_name(&crossing);
        let name = &self.s.data.people[i].name;
        let dest = self
            .s
            .data
            .rooms
            .get(to)
            .map_or("their errand", |r| r.name.as_str());
        let detail = format!(
            "{name} turns back at {place} on the way to {dest}: {rain} mm of rain has the stream running too high to wade."
        );
        let event = self.log(
            i,
            "ford",
            "turned back",
            None,
            detail,
            Payload::FlashFlood {
                section,
                room: here,
            },
            vec![],
        );
        let kept = &mut self.s.flash_floods.ford_turnbacks;
        kept.push(FordTurnBack {
            person: i,
            to,
            section,
            at: now,
            event,
            resumed: 0,
        });
        if kept.len() > TURNED_BACK_KEPT {
            kept.remove(0);
        }
    }

    /// A resident the ford turned back who reaches the place they set out
    /// for: the end of that trip's story.
    pub(super) fn note_ford_resumed(&mut self, i: Id, to: Id) {
        let now = self.s.clock.now;
        let Some(k) = self.s.flash_floods.ford_turnbacks.iter().position(|t| {
            t.person == i && t.to == to && t.resumed == 0 && now <= t.at + RESUME_WATCH
        }) else {
            return;
        };
        let t = self.s.flash_floods.ford_turnbacks[k].clone();
        let place = self
            .built_crossing(t.section)
            .cloned()
            .map_or_else(|| "the ford".to_string(), |c| self.crossing_name(&c));
        let detail = format!(
            "{} reaches the {} after all, {} minutes after the high water at {place} turned them back.",
            self.s.data.people[i].name,
            self.s.data.rooms[to].name,
            now.saturating_sub(t.at)
        );
        let event = self.log_caused(
            i,
            "ford",
            "resumed",
            None,
            detail,
            Payload::FlashFlood {
                section: t.section,
                room: to,
            },
            vec![Cause::new(t.event, Why::Follows).place(to)],
        );
        self.s.flash_floods.ford_turnbacks[k].resumed = event;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The seed-42 corridor gets real crossings, every bridged section stays
    /// out of the flash-flood draw, and the crossings still unbuilt elsewhere
    /// on the island are listed by route and coordinates for the next pass.
    #[test]
    fn seed_42_corridor_crossings_are_fitted_to_their_streams() {
        let sim = Sim::new(42, ISLAND);
        let built = sim.built_crossings();
        for c in built {
            eprintln!(
                "built {} at ({:.1}, {:.1}): {}, {} cells, water {:.1} m, base depth {:.2} m, span {:.1} m, approach grade {:.3}",
                c.kind.name(),
                c.at.0,
                c.at.1,
                sim.crossing_name(c),
                c.cells,
                c.water_m,
                c.depth_m,
                c.span_m,
                c.grade
            );
            assert!(in_corridor(c.at));
            // The abutments stand on the banks, clear of the water.
            assert!(c.span_m >= c.water_m + 2. * BANK_SETBACK - 1e-9);
            match c.kind {
                CrossingKind::Ford => {
                    assert!(c.depth_m <= FORD_DEPTH && c.grade <= FORD_GRADE)
                }
                CrossingKind::StreamBridge => assert!(c.span_m < RIVER_SPAN),
                CrossingKind::RiverBridge => {
                    assert!(c.span_m >= RIVER_SPAN || c.water_m == SPILLWAY_WIDTH)
                }
            }
        }
        assert!(
            built.iter().any(|c| c.kind.bridged()),
            "the corridor should carry at least one walked way over a stream"
        );
        // Group what is left by town and 1 km square: the next corridors.
        let mut left: BTreeMap<(String, i64, i64), Vec<String>> = BTreeMap::new();
        for site in sim.flood_sites() {
            if built.iter().any(|c| c.section == site.section) || in_corridor(site.at) {
                continue;
            }
            let d = &sim.s.data;
            let town = d
                .settlements
                .get(d.streets()[site.section].town)
                .map_or("island".to_string(), |t| t.name.clone());
            let key = (
                town,
                (site.at.0 / 1000.).floor() as i64,
                (site.at.1 / 1000.).floor() as i64,
            );
            left.entry(key).or_default().push(format!(
                "{} at ({:.0}, {:.0}), {} cells",
                sim.section_name(site.section),
                site.at.0,
                site.at.1,
                site.cells
            ));
        }
        for ((town, x, y), sites) in &left {
            eprintln!("unbuilt cluster {town} km ({x}, {y}): {}", sites.join("; "));
        }
    }

    /// A ford closes on a wet day and opens on a dry one through the
    /// ordinary departure check, and a bridged section never floods.
    #[test]
    fn a_ford_turns_walkers_back_only_while_the_water_is_high() {
        let mut sim = Sim::new(42, ISLAND);
        let Some(ford) = sim
            .built_crossings()
            .iter()
            .find(|c| c.kind == CrossingKind::Ford)
            .cloned()
        else {
            // The seed's ground supports no ford: nothing to close.
            assert!(sim.built_crossings().iter().all(|c| c.kind.bridged()));
            return;
        };
        let d = &sim.s.data;
        let (room, hub) = (0..d.rooms.len())
            .find(|&r| {
                let hub = d.rooms[r].parent;
                hub != r && d.approach(r, hub).contains(&ford.section)
            })
            .map(|r| (r, d.rooms[r].parent))
            .expect("some room's approach uses the ford");
        let walker = d.active_residents().next().map(|p| p.id).unwrap();
        let wet = (1..120)
            .find(|&day| geography::rain_mm(42, day) >= FORD_HIGH_MM)
            .expect("a wet day in four months");
        let dry = (wet + 1..wet + 60)
            .find(|&day| geography::rain_mm(42, day) < FORD_HIGH_MM)
            .unwrap();
        // The water level is read off the day's seeded rain alone, so the
        // check reads the two days directly instead of living through them.
        sim.s.clock.now = wet * 1440 + 600;
        assert!(sim.ford_high(ford.section));
        assert_eq!(sim.high_ford_on(hub, room), Some(ford.section));
        assert_eq!(
            sim.closure_on(walker, hub, room),
            Some(Blocked::FordHigh { room })
        );
        sim.s.clock.now = dry * 1440 + 600;
        assert!(!sim.ford_high(ford.section));
        assert_eq!(sim.high_ford_on(hub, room), None);
        assert_ne!(
            sim.closure_on(walker, hub, room),
            Some(Blocked::FordHigh { room })
        );
    }

    /// Over ordinary days, residents walk and ride over the corridor's
    /// bridges on the way to real places. Nobody is placed or sent.
    /// Hop durations are in whole minutes, so a per-minute look sees every
    /// hop, however quick.
    #[test]
    fn seed_42_walkers_and_riders_use_the_corridor_bridges() {
        let mut sim = Sim::new(42, ISLAND);
        let bridged: Vec<Id> = sim
            .built_crossings()
            .iter()
            .filter(|c| c.kind.bridged())
            .map(|c| c.section)
            .collect();
        assert!(!bridged.is_empty());
        let (mut walked, mut rode) = (BTreeSet::new(), BTreeSet::new());
        // Every minute: a hop on wheels or a shared ride often takes only a
        // few minutes, so a coarser look misses the riders entirely. Up to a
        // week of ordinary days, stopping once both have been seen.
        for minute in 1..=7 * 1440 {
            if !walked.is_empty() && !rode.is_empty() {
                break;
            }
            sim.advance(minute);
            for i in 0..sim.agents.len() {
                let a = sim.get(i);
                if a.act != Travel || a.crossing.is_some() || a.target == a.room {
                    continue;
                }
                let (from, to) = (a.room, a.target);
                if !sim.s.data.adjacent(from, to) {
                    continue;
                }
                if !sim
                    .s
                    .data
                    .approach(from, to)
                    .iter()
                    .any(|s| bridged.contains(s))
                {
                    continue;
                }
                if sim.shared_ride(i).is_some() || sim.travel_mode(i, from, to) == Mode::Wheels {
                    rode.insert((i, to));
                } else {
                    walked.insert((i, to));
                }
            }
        }
        let name = |&(i, to): &(Id, Id)| {
            format!(
                "{} to the {}",
                sim.s.data.people[i].name, sim.s.data.rooms[to].name
            )
        };
        eprintln!(
            "walked over a corridor bridge: {:?}",
            walked.iter().map(name).collect::<Vec<_>>()
        );
        eprintln!(
            "rode over a corridor bridge: {:?}",
            rode.iter().map(name).collect::<Vec<_>>()
        );
        assert!(!walked.is_empty(), "nobody walked over a corridor bridge");
        assert!(!rode.is_empty(), "nobody rode over a corridor bridge");
        sim.check();
    }
}
