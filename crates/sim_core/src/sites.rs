//! Spatial resolution follows authored activity. Camera distance never changes simulation.
use super::*;
use geography::network::Kind;

/// Content ordinals have meaning only within their own catalog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SiteId {
    Settlement(Id),
    Landmark(Id),
}

#[derive(Clone, Debug)]
pub struct Site {
    pub id: SiteId,
    pub name: String,
    pub at: [f64; 2],
    pub rooms: usize,
    pub residents: usize,
    pub resources: usize,
    pub part_of: Option<Id>,
}

impl Site {
    fn distance(&self, x: f64, y: f64) -> f64 {
        (self.at[0] - x).hypot(self.at[1] - y)
    }
}

pub(super) const ANNEX_M: f64 = 1500.;

impl Content {
    pub(super) fn resolve_sites(&self) -> Vec<Site> {
        let mut sites = Vec::with_capacity(self.settlements.len() + self.landmarks.len());
        for (k, town) in self.settlements.iter().enumerate() {
            let center = &self.rooms[self.center(k)];
            sites.push(Site {
                id: SiteId::Settlement(k),
                name: town.name.clone(),
                at: [center.x, center.y],
                rooms: 0,
                residents: 0,
                resources: 0,
                part_of: None,
            });
        }
        for room in 0..self.rooms.len() {
            sites[self.district(room)].rooms += 1;
        }
        for p in self.active_residents().filter(|p| !p.is_tourist()) {
            sites[self.district(p.home)].residents += 1;
        }
        let towns = sites.len();
        for (j, m) in self.landmarks.iter().enumerate() {
            let part_of = sites[..towns]
                .iter()
                .enumerate()
                .map(|(k, t)| (k, t.distance(m.x, m.y)))
                .filter(|&(_, distance)| distance < ANNEX_M)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(k, _)| k);
            sites.push(Site {
                id: SiteId::Landmark(j),
                name: m.name.clone(),
                at: [m.x, m.y],
                rooms: 0,
                residents: 0,
                resources: 0,
                part_of,
            });
        }
        for r in &self.resources {
            sites[towns + r.site].resources += 1;
        }
        sites
    }

    pub fn sites(&self) -> &[Site] {
        &self.index.sites
    }
    pub fn landmark_sites(&self) -> &[Site] {
        &self.sites()[self.settlements.len()..]
    }
    pub fn town_sites(&self) -> &[Site] {
        &self.sites()[..self.settlements.len()]
    }


    pub(super) fn road_name(&self, site: &Site) -> String {
        match site.id {
            SiteId::Landmark(j) if self.landmarks[j].z < 0. => format!("{} landing", site.name),
            _ => site.name.clone(),
        }
    }

    pub(super) fn road_sites(&self) -> Vec<(String, Kind, [f64; 2])> {
        self.sites()
            .iter()
            .filter(|s| s.part_of.is_none())
            .map(|s| {
                let kind = match s.id {
                    SiteId::Settlement(_) => Kind::Settlement,
                    SiteId::Landmark(_) => Kind::Landmark,
                };
                (self.road_name(s), kind, s.at)
            })
            .collect()
    }

    pub fn background_population(&self) -> u32 {
        self.population
            .saturating_sub(self.people.iter().filter(|p| !p.is_tourist()).count() as u32)
    }

    /// Everyone on the island's own roster, archived included; visitors are not.
    pub fn resident_count(&self) -> usize {
        self.people.iter().filter(|p| !p.is_tourist()).count()
    }
}

/// Regional foot travel assumes 5 km/h plus a minute per ten metres of climb.
pub fn regional_minutes(metres: f64, climb: f64) -> Minute {
    (metres / 5000. * 60. + climb / 10.).ceil() as Minute
}

impl Sim {
    /// Annexes use local streets. From another town route to their parent.
    pub fn foot_minutes(&self, settlement: Id, landmark: Id) -> Option<Minute> {
        let d = &self.s.data;
        let town = d.town_sites().get(settlement)?;
        let site = d.landmark_sites().get(landmark)?;
        let destination = match site.part_of {
            Some(k) if k == settlement => return Some(0),
            Some(k) => &d.town_sites()[k],
            None => site,
        };
        let (metres, climb) = self
            .network
            .distance(&town.name, &d.road_name(destination))?;
        Some(regional_minutes(metres, climb))
    }

}
