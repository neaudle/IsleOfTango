//! One registry of the island's places and how much of each the world resolves.
//!
//! A settlement and a landmark are the same kind of thing here, a `Site`; they
//! differ only in `Detail`, which is read from what content authored at the
//! place (rooms, residents, harvests), never from where an observer looks.
//! Nothing here is saved or feeds back into a decision, so it cannot move an
//! outcome: it is the one place presentation and tools ask "how much is there?".

use super::*;

/// How much of a place the world resolves, from least to most.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Detail {
    /// A named position and nothing the world does there.
    Point,
    /// Work is done there (a resource is harvested) but no room is built.
    Outpost,
    /// Rooms, residents, roads and activities.
    Full,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SiteKind {
    Settlement,
    Landmark,
}

#[derive(Clone, Debug)]
pub struct Site {
    pub name: String,
    pub kind: SiteKind,
    /// Index into `Content::settlements` or `Content::landmarks` by `kind`.
    pub index: Id,
    /// Metres east and south of the island origin.
    pub at: [f64; 2],
    pub detail: Detail,
    pub rooms: usize,
    pub residents: usize,
    /// Resources harvested here.
    pub resources: usize,
    /// For a landmark inside a settlement's reach, the settlement's site.
    pub part_of: Option<Id>,
}

/// Landmarks nearer than this to a settlement centre are its annexes.
pub const ANNEX_M: f64 = 1500.;

impl Sim {
    /// Every settlement, then every landmark, with the detail the world gives it.
    pub fn sites(&self) -> Vec<Site> {
        let d = &self.s.data;
        let mut sites: Vec<Site> = vec![];
        for (k, town) in d.settlements.iter().enumerate() {
            let center = &d.rooms[d.index.towns[k].center];
            sites.push(Site {
                name: town.name.clone(),
                kind: SiteKind::Settlement,
                index: k,
                at: [center.x, center.y],
                detail: Detail::Full,
                rooms: d.rooms.iter().filter(|r| r.town == town.key).count(),
                residents: d
                    .people
                    .iter()
                    .filter(|p| d.rooms[p.home].town == town.key)
                    .count(),
                resources: 0,
                part_of: None,
            });
        }
        let towns = sites.len();
        for (j, m) in d.landmarks.iter().enumerate() {
            let resources = d.resources.iter().filter(|r| r.site == j).count();
            let part_of = (0..towns).find(|&k| {
                let t = &sites[k];
                (t.at[0] - m.x).hypot(t.at[1] - m.y) < ANNEX_M
            });
            sites.push(Site {
                name: m.name.clone(),
                kind: SiteKind::Landmark,
                index: j,
                at: [m.x, m.y],
                detail: if resources > 0 {
                    Detail::Outpost
                } else {
                    Detail::Point
                },
                rooms: 0,
                residents: 0,
                resources,
                part_of,
            });
        }
        sites
    }

    /// The site nearest a point, with its distance in metres.
    pub fn nearest_site(&self, x: f64, y: f64) -> Option<(Site, f64)> {
        self.sites()
            .into_iter()
            .map(|s| {
                let m = (s.at[0] - x).hypot(s.at[1] - y);
                (s, m)
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// Minutes on foot from a settlement's centre to a landmark along the
    /// regional roads, by Naismith's rule (5 km/h and 10 m of climb a minute).
    /// A landmark inside the settlement's reach costs nothing here: it is
    /// reached by the town's own streets. `None` when no road gets there.
    pub fn foot_minutes(&self, settlement: Id, landmark: Id) -> Option<u64> {
        let d = &self.s.data;
        let town = &d.settlements[settlement];
        let m = &d.landmarks[landmark];
        let centre = &d.rooms[d.index.towns[settlement].center];
        if (centre.x - m.x).hypot(centre.y - m.y) < ANNEX_M {
            return Some(0);
        }
        let name = if m.z < 0. {
            format!("{} landing", m.name)
        } else {
            m.name.clone()
        };
        let (metres, climb) = self.network.distance(&town.name, &name)?;
        Some((metres / 5000. * 60. + climb / 10.).ceil() as u64)
    }

    /// Minutes a resident walks out and back to reach the outpost their work
    /// room draws on, at their body's pace. Zero when the work is done in town
    /// or the landmark is an annex; the shift is that much longer by it.
    pub(crate) fn outpost_round_trip(&self, i: Id, work: Id) -> u64 {
        let d = &self.s.data;
        let Some(r) = d.resources.iter().find(|r| r.work == work) else {
            return 0;
        };
        let out = self.foot_minutes(d.district(work), r.site).unwrap_or(0);
        2 * out * 100 / d.bodies[d.people[i].body].pace.max(25) as u64
    }

    /// The minutes a shift at the resident's work room is spent working on
    /// site, and the minutes it is spent walking out and back. A town shift is
    /// 100 on site and none walking. A far outpost is worth the walk only if
    /// the party stays: on-site time is twice the walk, within a six-hour day, the longest a body goes without eating.
    pub(crate) fn shift_split(&self, i: Id, work: Id) -> (u64, u64) {
        let walk = self.outpost_round_trip(i, work);
        if walk == 0 {
            return (100, 0);
        }
        (
            (2 * walk).clamp(100, 360u64.saturating_sub(walk).max(100)),
            walk,
        )
    }

    /// Islanders the island counts but the kernel does not resolve one by one.
    /// They have no place, schedule or memory here; this is a headcount only.
    pub fn background_population(&self) -> u32 {
        self.s
            .data
            .population
            .saturating_sub(self.s.data.people.len() as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_place_has_one_tier_and_towns_are_full() {
        let sim = Sim::new(42, VILLAGE);
        let sites = sim.sites();
        let d = &sim.s.data;
        assert_eq!(sites.len(), d.settlements.len() + d.landmarks.len());
        for s in &sites {
            match s.kind {
                SiteKind::Settlement => {
                    assert_eq!(s.detail, Detail::Full);
                    assert!(s.rooms > 0 && s.residents > 0, "{}", s.name)
                }
                SiteKind::Landmark => {
                    assert_eq!(s.rooms, 0);
                    assert_eq!(s.detail == Detail::Outpost, s.resources > 0, "{}", s.name)
                }
            }
        }
        assert_eq!(
            sites.iter().map(|s| s.residents).sum::<usize>(),
            d.people.len()
        );
    }

    #[test]
    fn landmarks_beside_a_town_are_its_annexes() {
        let sim = Sim::new(42, VILLAGE);
        let sites = sim.sites();
        let annex = sites.iter().find(|s| s.name == "Bay Radio Bench").unwrap();
        assert_eq!(
            annex.part_of.map(|k| sites[k].name.as_str()),
            Some("Lantern Bay")
        );
        let far = sites.iter().find(|s| s.name == "Needle Peak").unwrap();
        assert!(far.part_of.is_none());
    }

    #[test]
    fn outposts_are_a_walk_away_by_the_regional_roads() {
        let sim = Sim::new(42, VILLAGE);
        let d = &sim.s.data;
        let at = |n: &str| d.landmarks.iter().position(|m| m.name == n).unwrap();
        assert_eq!(sim.foot_minutes(1, at("Bay Radio Bench")), Some(0));
        let peak = sim
            .foot_minutes(0, at("Needle Peak"))
            .expect("road to the peak");
        let basalt = sim
            .foot_minutes(0, at("Basalt Cut"))
            .expect("road to the cut");
        // Nearer by road is nearer by foot, and a mountain is hours, not minutes.
        assert!(basalt < peak && peak > 60, "{basalt} {peak}");
    }

    #[test]
    fn a_far_outpost_is_a_longer_shift_that_brings_back_more() {
        let sim = Sim::new(42, VILLAGE);
        let d = &sim.s.data;
        let work = |key: &str| d.resources.iter().find(|r| r.key == key).unwrap().work;
        let who = |w: Id| d.people.iter().position(|p| p.job == w).unwrap();
        // Salvage lies inside the town: the plain hundred-minute shift.
        let (w, _) = (work("salvaged-cable"), 0);
        assert_eq!(sim.shift_split(who(w), w), (100, 0));
        // Basalt is a walk of hours: on-site time grows, never past a six-hour day by much.
        let b = work("basalt");
        let (onsite, walk) = sim.shift_split(who(b), b);
        assert!(
            walk > 100 && onsite >= 100 && onsite + walk <= 400,
            "{onsite} {walk}"
        );
    }
    #[test]
    fn background_is_what_the_roster_leaves_over() {
        let sim = Sim::new(42, VILLAGE);
        assert_eq!(
            sim.background_population() + sim.s.data.people.len() as u32,
            sim.s.data.population
        );
    }
}
