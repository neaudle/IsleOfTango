//! The island's living things: seabirds, seals, fish shoals and shellfish.
//!
//! Numbers move once a day, deterministically, with the time of year, hard
//! weather and how much the residents took. A notable day (a big arrival, a
//! thin shore) is logged as the island's own news, harvests read the
//! abundance, and the `Wildwatch` provider sends people out to look.

use super::*;


pub const SPECIES: [&str; 4] = ["seabirds", "seals", "fish shoals", "shellfish"];

/// The sea and shore harvests that live on a wild stock, by resource key and
/// the `SPECIES` index they draw on. Everything else (gardens, berries, grain,
/// the bakery) grows or is made regardless of how the shoals are doing.
pub const SEAFOOD: [(&str, usize); 2] = [("cod", 2), ("shellfish", 3)];

/// Which of `SPECIES` a resource is harvested from, if it is sea or shore food.
pub fn stock_of(key: &str) -> Option<usize> {
    // Both grounds draw from the island's cod population.
    let key = if key == "halibut" {
        "cod"
    } else {
        key
    };
    SEAFOOD.iter().find(|(k, _)| *k == key).map(|&(_, s)| s)
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ecology {
    /// Head counts by `SPECIES`; all zero until the first day settles them.
    #[serde(default)]
    pub counts: [u32; 4],
    /// Kilograms residents harvested from the sea and shore since the last day.
    #[serde(default)]
    pub taken: u32,
    /// The species worth going out to see, and the day it was noted.
    #[serde(default)]
    pub notable: Option<(u8, u64)>,
}

/// What the island can carry of each species on a day of the year.
fn capacity(k: usize, doy: u64) -> u32 {
    let (low, high, peak): (u32, u32, u64) = match k {
        0 => (120, 900, 150), // seabirds nest in early summer
        1 => (30, 140, 300),  // seals haul out to pup in autumn
        2 => (300, 1000, 210),
        _ => (400, 800, 120),
    };
    let off = (doy + 365 - peak) % 365;
    let dist = off.min(365 - off) as u32; // 0 at the peak, 182 opposite
    high - (high - low) * dist.min(120) / 120
}

pub const WILDWATCH: &str = "wildwatch";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Fauna {
    Seabirds,
    Seals,
    Shoals,
}

impl Fauna {
    pub fn name(self) -> &'static str {
        SPECIES[self as usize]
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Seabirds => "Seabirds",
            Self::Seals => "Seals",
            Self::Shoals => "Fish shoals",
        }
    }

    pub fn members(self) -> u8 {
        match self {
            Self::Seabirds => 9,
            Self::Seals => 5,
            Self::Shoals => 8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Habitat {
    pub fauna: Fauna,
    /// The room a resident can reach to observe this group.
    pub room: Id,
    /// Geographic coordinates in metres, with height last.
    pub center: [f64; 3],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Visibility {
    Visible(u8),
    OutOfSeason,
    Scarce,
    Obscured,
}

impl Visibility {
    pub fn caption(self) -> &'static str {
        match self {
            Self::Visible(_) => "In view",
            Self::OutOfSeason => "Away for the season",
            Self::Scarce => "Too few to see a group",
            Self::Obscured => "Out of view in these conditions",
        }
    }
}

impl Habitat {
    pub fn visibility(
        self,
        counts: &[u32; 4],
        doy: u64,
        light: Light,
        weather: Weather,
    ) -> Visibility {
        let k = self.fauna as usize;
        let threshold = match self.fauna {
            Fauna::Seabirds => 420,
            // Harbour seals keep to their beach all year: a few in spring,
            // the whole sand in autumn when they come ashore to pup.
            Fauna::Seals => 30,
            Fauna::Shoals => 500,
        };
        if capacity(k, doy) < threshold {
            return Visibility::OutOfSeason;
        }
        let stock = counts[k];
        if stock < threshold / 2 {
            return Visibility::Scarce;
        }
        // Seals can stay ashore in a gale. Breaking water hides surface shoals
        // and the birds stop circling the nesting cliff in hard wind.
        let wind_limit = match self.fauna {
            Fauna::Seabirds => 50,
            Fauna::Seals => u64::MAX,
            Fauna::Shoals => 34,
        };
        if light != Light::Day || weather.fog || weather.wind_kmh >= wind_limit {
            return Visibility::Obscured;
        }
        let limit = u32::from(self.fauna.members());
        // Seals are counted against the autumn beach, so a spring one is thin.
        let full = if self.fauna == Fauna::Seals {
            capacity(k, 300)
        } else {
            capacity(k, doy)
        };
        let mut members = stock.saturating_mul(limit).div_ceil(full).clamp(2, limit);
        if self.fauna == Fauna::Seabirds && weather.precip {
            members = members.div_ceil(2);
        }
        Visibility::Visible(members as u8)
    }
}

fn habitats(seed: u64, data: &Content) -> Vec<Habitat> {
    let ground = geography::ground::Ground::new(seed, data);
    let room = |key: &str| data.rooms.iter().position(|room| room.key == key);
    let mut sites = Vec::new();
    if let Some(id) = room("outpost-west-stack") {
        let r = &data.rooms[id];
        sites.push(Habitat {
            fauna: Fauna::Seabirds,
            room: id,
            center: [r.x, r.y, ground.height(r.x, r.y).max(r.z) + 8.],
        });
    }
    let seal_site = [
        "light-rocks",
        "kitt-strand",
        "bay-strand",
        "reach-north-point",
    ]
    .into_iter()
    .filter_map(room)
    .filter_map(|id| {
        let r = &data.rooms[id];
        haul_out(&ground, r.x, r.y).map(|center| Habitat {
            fauna: Fauna::Seals,
            room: id,
            center,
        })
    })
    .min_by(|a, b| {
        let distance = |site: &Habitat| {
            let r = &data.rooms[site.room];
            (site.center[0] - r.x).hypot(site.center[1] - r.y)
        };
        distance(a).total_cmp(&distance(b))
    });
    sites.extend(seal_site);
    for key in [
        "sea-south-shoals",
        "sea-ribbon-beds",
        "sea-kittiwake-outer-water",
    ] {
        if let Some(id) = room(key) {
            let r = &data.rooms[id];
            sites.push(Habitat {
                fauna: Fauna::Shoals,
                room: id,
                center: [r.x + 9., r.y, 0.],
            });
        }
    }
    sites
}

/// Height above the water where seals lie out: dry sand, but only a short
/// shuffle from the sea.
const HAUL_OUT_RISE: f64 = 1.5;

/// Find gently sloping natural ground immediately beside the sea. Trace
/// shore crossings so a narrow shelf cannot fall between coarse samples.
/// Heights are measured from the rendered sea level, not from zero: the sea
/// sits below zero, so a fixed "2 m" line lands on inland grass.
/// The search starts at the room itself so the nearest shore wins and a
/// resident watching from the room stands within sight of the animals.
fn haul_out(ground: &geography::ground::Ground, x: f64, y: f64) -> Option<[f64; 3]> {
    let sea = geography::ground::SEA_LEVEL;
    let shore = sea + HAUL_OUT_RISE;
    (0..96)
        .filter_map(|bearing| {
            let angle = bearing as f64 * std::f64::consts::TAU / 96.;
            let (dx, dy) = angle.sin_cos();
            let sample = |r| ground.height(x + r * dx, y + r * dy);
            let mut near = 0.;
            let mut h = sample(near);
            for step in 1..=44 {
                let far = f64::from(step) * 15.;
                let next = sample(far);
                if (h > shore) != (next > shore) {
                    let (mut lo, mut hi) = (near, far);
                    for _ in 0..8 {
                        let mid = (lo + hi) / 2.;
                        if (sample(mid) > shore) == (h > shore) {
                            lo = mid;
                        } else {
                            hi = mid;
                        }
                    }
                    let r = (lo + hi) / 2.;
                    let (px, py) = (x + r * dx, y + r * dy);
                    let seaward = if next < h { r + 40. } else { r - 40. };
                    let edges = [(4., 0.), (-4., 0.), (0., 4.), (0., -4.)];
                    if ground.gap(px, py) > 5.
                        && sample(seaward) < sea - 0.5
                        && edges.into_iter().all(|(a, b)| {
                            (sea + 0.3..=sea + 4.).contains(&ground.height(px + a, py + b))
                        })
                    {
                        return Some((r, [px, py, sample(r)]));
                    }
                }
                near = far;
                h = next;
            }
            None
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, center)| center)
}

pub const SIGHTING_TIP: &str = "Word from ";

pub fn follows_sighting(reason: &Reason) -> bool {
    reason.provider == WILDWATCH
        && reason
            .factors
            .iter()
            .any(|(label, _)| label.starts_with(SIGHTING_TIP))
}

#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct WildlifeTip {
    pub room: Id,
    pub witness: Id,
    pub seen: Minute,
    pub event: u64,
}

impl Sim {
    pub(super) fn share_wildlife_tip(&mut self, witness: Id, listener: Id) {
        let now = self.s.clock.now;
        if self.get(witness).wildwatch_day != Some(now / 1440)
            || self.get(listener).wildwatch_day == Some(now / 1440)
            || self.s.data.people[listener].machine.is_some()
            || !self.get(listener).bonds.get(&witness).is_some_and(|bond| {
                bond.rift.is_none() && (bond.friends.is_some() || bond.trust >= 8)
            })
        {
            return;
        }
        if let Some(sighting) = self
            .s
            .events
            .iter()
            .rev()
            .take_while(|e| now.saturating_sub(e.time) <= 180)
            .find(|e| e.actor == witness && e.system == "nature" && e.kind == "observed")
        {
            let tip = WildlifeTip {
                room: sighting.room,
                witness,
                seen: sighting.time,
                event: sighting.id,
            };
            if self
                .get(listener)
                .wildlife_tip
                .is_none_or(|old| old.seen < tip.seen)
            {
                self.edit(listener).wildlife_tip = Some(tip);
            }
        }
    }

    /// The delivery bot drove onto the sand and put the seals in the water
    /// while `who` was out there watching them. They say so, and the island
    /// has it on record. Nothing else is taken from the bot: the seals come
    /// back when the beach is quiet.
    pub fn rover_scared_seals(&mut self, who: Id) -> bool {
        let watching = self.active_resident(who).is_some()
            && self.get(who).act == Personal
            && self
                .wildlife_habitats()
                .iter()
                .any(|site| site.fauna == Fauna::Seals && site.room == self.get(who).room);
        if !watching || self.s.data.people[who].machine.is_some() {
            return false;
        }
        let now = self.s.clock.now;
        let serial = self.s.rover_word.serial + 1;
        let text = [
            "Oh, there they all go. I walked out here for those, little one.",
            "Shh! …Too late. That was the whole beach.",
            "And into the water with the lot of them. Thank you very much.",
            "They were just getting used to me. Go round next time!",
        ][(draw(self.s.seed, who * 173 + 29, now + serial * 41) % 4) as usize];
        let detail = format!(
            "The delivery bot drove onto the sand at {} and sent the seals into the water while {} was watching them.",
            self.s.data.rooms[self.get(who).room].spoken(),
            self.name(who),
        );
        let event = self.log(who, "street", "bot scared the seals", None, detail, Payload::Bot, vec![]);
        if let Some(e) = self.s.event_mut(event) {
            e.said = vec![Line { who, text: text.into() }];
        }
        self.s.rover_word = RoverWord { serial, who, text: text.into(), took: false };
        true
    }

    pub fn wildlife_habitats(&self) -> &[Habitat] {
        self.wildlife_habitats
            .get_or_init(|| habitats(self.s.seed, &self.s.data))
    }

    pub fn wildlife_visibility(&self, habitat: Habitat) -> Visibility {
        habitat.visibility(
            &self.s.ecology.counts,
            self.ecology_doy(),
            self.light(),
            self.weather(),
        )
    }


    pub(crate) fn observe_wildlife(&mut self, i: Id, plan: Plan) {
        let visible = self
            .wildlife_habitats()
            .iter()
            .find(|&&site| {
                site.room == plan.to
                    && matches!(self.wildlife_visibility(site), Visibility::Visible(_))
            })
            .copied();
        let tip = self.get(i).wildlife_tip.filter(|tip| {
            tip.room == plan.to && plan.why.as_ref().is_some_and(|why| follows_sighting(why))
        });
        let minutes = if visible.is_some() { 24 } else { 8 };
        self.start(i, Personal, plan.to, minutes);
        let day = self.s.clock.now / 1440;
        let agent = self.edit(i);
        agent.wildwatch_day = Some(day);
        agent.wildlife_tip = None;
        agent.session = None;
        agent.activity_reason = plan.why.map(|reason| ActivityReason {
            hall_chair: None,
            act: Personal,
            start: agent.start,
            reason,
        });
        if let Some(site) = visible {
            let species = site.fauna as u8;
            self.log(
                i,
                "nature",
                "observed",
                tip.map(|tip| tip.witness),
                if let Some(tip) = tip {
                    format!(
                        "{} took {}’s tip and spotted {} at {}.",
                        self.s.data.people[i].name,
                        self.s.data.people[tip.witness].name,
                        site.fauna.name(),
                        self.s.data.rooms[site.room].spoken(),
                    )
                } else {
                    format!(
                        "{} spotted {} at {}.",
                        self.s.data.people[i].name,
                        site.fauna.name(),
                        self.s.data.rooms[site.room].spoken(),
                    )
                },
                Payload::Wildlife {
                    species,
                    count: self.s.ecology.counts[species as usize],
                },
                tip.iter().map(|tip| tip.event).collect(),
            );
        } else if let Some(tip) = tip
            && let Some(site) = self
                .wildlife_habitats()
                .iter()
                .find(|site| site.room == plan.to)
        {
            let species = site.fauna as u8;
            self.log(
                i,
                "nature",
                "missed sighting",
                Some(tip.witness),
                format!(
                    "{} took {}’s tip to {}, but couldn’t see {}.",
                    self.s.data.people[i].name,
                    self.s.data.people[tip.witness].name,
                    self.s.data.rooms[plan.to].spoken(),
                    site.fauna.name()
                ),
                Payload::Wildlife {
                    species,
                    count: self.s.ecology.counts[species as usize],
                },
                vec![tip.event],
            );
        }
    }
}

impl Ecology {
    /// One stock's abundance in percent of what the season carries on `doy`
    /// (day of the year, `day % 365`), clamped to 40..=120.
    pub fn stock_abundance(&self, species: usize, doy: u64) -> u32 {
        if self.counts == [0; 4] {
            return 100;
        }
        (self.counts[species] * 100 / capacity(species, doy % 365).max(1)).clamp(40, 120)
    }
    /// A harvest of `kg` of the resource `key`: sea and shore food follows its
    /// own stock and counts toward what the residents took; any other harvest
    /// is returned untouched.
    pub fn harvest(&mut self, key: &str, kg: usize, doy: u64) -> usize {
        let Some(species) = stock_of(key) else {
            return kg;
        };
        if kg == 0 {
            return 0;
        }
        let kg = (kg * self.stock_abundance(species, doy) as usize / 100).max(1);
        self.taken += kg as u32;
        kg
    }
}

impl Sim {
    /// The day of the year (`day % 365`) on the simulation clock, as `ecology_day` reckons it.
    pub(crate) fn ecology_doy(&self) -> u64 {
        self.s.clock.now / 1440 % 365
    }

    /// One day of the island's wildlife.
    pub(crate) fn ecology_day(&mut self, day: u64) {
        let seed = self.s.seed;
        let doy = day % 365;
        let noon = day * 1440 + 720;
        let gale = storms::spell_at(seed, noon).filter(|s| s.kind == storms::SpellKind::Gale);
        let cold = storms::spell_at(seed, noon).filter(|s| s.kind == storms::SpellKind::ColdSnap);
        let taken = std::mem::take(&mut self.s.ecology.taken);
        let fresh = self.s.ecology.counts == [0; 4];
        let mut news: Option<(u8, &'static str, String)> = None;
        for k in 0..4 {
            let cap = capacity(k, doy);
            let was = if fresh {
                cap * 3 / 4
            } else {
                self.s.ecology.counts[k]
            };
            // Drift a tenth of the way to what the season carries, with a little chance.
            let jitter = (draw(seed, 9300 + k, day) % 7) as i64 - 3;
            let mut n = was as i64 + (cap as i64 - was as i64) / 10 + jitter * (cap as i64) / 200;
            if let Some(g) = gale {
                // A gale scatters birds and shoals; seals ride it out ashore.
                let pct = match k {
                    0 => 6,
                    2 => 5,
                    3 => 2,
                    _ => 1,
                } * g.severity as i64;
                n -= n * pct / 100;
            }
            if let Some(c) = cold {
                if k == 0 || k == 3 {
                    n -= n * 3 * c.severity as i64 / 100;
                }
            }
            if k >= 2 {
                n -= taken as i64 / 2;
            }
            let n = n.clamp(10, cap as i64 * 5 / 4) as u32;
            self.s.ecology.counts[k] = n;
            if fresh || news.is_some() {
                continue;
            }
            let name = SPECIES[k];
            if n * 100 >= cap * 95 && was * 100 < cap * 95 && cap >= capacity(k, (doy + 364) % 365)
            {
                news = Some((
                    k as u8,
                    "sighting",
                    match k {
                        0 => format!("The island’s seabird count has reached {n}"),
                        1 => format!("The island’s seal count has reached {n}"),
                        2 => "Fish stocks are near their seasonal high".to_string(),
                        _ => "The low-tide rocks are thick with shellfish".to_string(),
                    },
                ));
            } else if n * 100 < was * 88 {
                news = Some((
                    k as u8,
                    "scarce",
                    format!(
                        "The {name} have thinned: {n} where there were {was}{}",
                        if gale.is_some() {
                            " before the storm"
                        } else if k >= 2 && taken > 0 {
                            " before the hauls"
                        } else {
                            ""
                        }
                    ),
                ));
            }
        }
        let Some((k, kind, what)) = news else { return };
        let Some(keeper) = self
            .active_residents()
            .find(|p| p.machine.is_none())
            .map(|p| p.id)
        else {
            return;
        };
        if kind == "sighting" {
            self.s.ecology.notable = Some((k, day));
        }
        let count = self.s.ecology.counts[k as usize];
        self.log(
            keeper,
            "nature",
            kind,
            None,
            what,
            Payload::Wildlife { species: k, count },
            vec![],
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seals_keep_their_beach_all_year_and_fill_it_in_autumn() {
        let site = Habitat {
            fauna: Fauna::Seals,
            room: 0,
            center: [0.; 3],
        };
        let calm = Weather {
            celsius: 8,
            wind_kmh: 10,
            fog: false,
            precip: false,
        };
        let mut least = u8::MAX;
        let mut most = 0;
        for doy in 0..365 {
            // A stock that follows what the season carries.
            let counts = [0, capacity(1, doy), 0, 0];
            let Visibility::Visible(groups) = site.visibility(&counts, doy, Light::Day, calm.clone())
            else {
                panic!("no seals on day {doy}");
            };
            least = least.min(groups);
            most = most.max(groups);
        }
        assert_eq!((least, most), (2, Fauna::Seals.members()));
    }

    #[test]
    fn a_watcher_has_a_word_for_the_bot_that_empties_the_beach() {
        let mut sim = Sim::new(42, crate::EVERYONE);
        let beach = sim
            .wildlife_habitats()
            .iter()
            .find(|site| site.fauna == Fauna::Seals)
            .expect("a haul-out")
            .room;
        let watcher = (0..14 * 144).find_map(|step| {
            sim.advance(step * 10);
            sim.active_residents().map(|p| p.id).find(|&who| {
                let a = sim.get(who);
                a.act == Personal && a.room == beach && sim.s.data.people[who].machine.is_none()
            })
        });
        let who = watcher.expect("someone goes to watch the seals within a fortnight");
        assert!(sim.rover_scared_seals(who));
        let said = &sim
            .s
            .events
            .iter()
            .rev()
            .find(|e| e.kind == "bot scared the seals")
            .expect("on record")
            .said;
        assert_eq!(said.len(), 1);
        assert_eq!(sim.s.rover_word.who, who);
        // Nobody who is not out there watching has anything to say about it.
        let elsewhere = sim
            .active_residents()
            .map(|p| p.id)
            .find(|&j| sim.get(j).room != beach)
            .unwrap();
        assert!(!sim.rover_scared_seals(elsewhere));
    }
}
