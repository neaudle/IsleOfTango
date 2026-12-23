//! The island's living things: seabirds, seals, fish shoals and shellfish.
//!
//! Numbers move once a day, deterministically, with the time of year, hard
//! weather and how much the residents took. A notable day (a big arrival, a
//! thin shore) is logged as the island's own news, harvests read the
//! abundance, and the `Wildwatch` provider sends people out to look.

use super::*;

pub(crate) mod hunting;
pub use hunting::{HUNT, HuntStage, MeadowHares, RETURN};

pub const SPECIES: [&str; 4] = ["seabirds", "seals", "fish shoals", "shellfish"];

/// The sea and shore harvests that live on a wild stock, by resource key and
/// the `SPECIES` index they draw on. Everything else (gardens, berries, grain,
/// the bakery) grows or is made regardless of how the shoals are doing.
pub const SEAFOOD: [(&str, usize); 2] = [("groundfish", 2), ("shellfish", 3)];

/// Which of `SPECIES` a resource is harvested from, if it is sea or shore food.
pub fn stock_of(key: &str) -> Option<usize> {
    // Both grounds draw from the island's groundfish population.
    let key = if key == "kitt-groundfish" {
        "groundfish"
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
    #[serde(default)]
    pub meadow_hares: MeadowHares,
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
            Fauna::Seals => 77,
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
        let mut members = (stock.saturating_mul(limit) / capacity(k, doy)).clamp(2, limit);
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

    /// A short preview fixture for a season's habitat. Stage a local resident
    /// who has free time at the lookout approach and let the ordinary chooser
    /// and movement schedule run the outing from there.
    pub fn wildlife_scene(seed: u64, fauna: Fauna, in_season: bool) -> Self {
        let (mut state, mut agents) = Self::initial_state(seed, VILLAGE);
        let sites = habitats(seed, &state.data);
        let site = sites.iter().find(|site| site.fauna == fauna).copied();
        let day = if in_season {
            [153, 300, 209][fauna as usize]
        } else {
            75
        };
        let start = day * 1440 + 10 * 60;
        state.clock.now = start;
        for agent in &mut agents {
            agent.start += start;
            agent.end += start;
        }
        let mut candidates = Vec::new();
        if in_season
            && fauna == Fauna::Seals
            && let Some(site) = site
        {
            let data = &state.data;
            let approach = data.rooms[site.room].parent;
            for person in data.active_residents() {
                if person.machine.is_some()
                    || !(18..65).contains(&person.age)
                    || data.district(person.home) != data.district(site.room)
                    || data.route_for(person.id, approach, site.room).is_none()
                {
                    continue;
                }
                let agent = &mut agents[person.id];
                agent.room = approach;
                agent.target = approach;
                agent.mood = -100;
                agent.hunger = 0;
                agent.fatigue = 0;
                candidates.push(person.id);
            }
        }
        let mut sim = Self::restore(state, agents).expect("valid wildlife scene");
        sim.wildlife_habitats
            .set(sites)
            .expect("new wildlife scene");
        sim.ecology_day(day);
        sim.s.ecology.notable = in_season.then_some((fauna as u8, day));
        // Capture only chooses a start time with a clear view and calm weather
        // when this seed has such a period. Weather remains the kernel's own.
        if let Some(site) = site {
            for minute in (start..start + 5 * 60).step_by(15) {
                sim.s.clock.now = minute;
                if !in_season
                    || (storms::spell_at(seed, minute).is_none()
                        && matches!(sim.wildlife_visibility(site), Visibility::Visible(_)))
                {
                    break;
                }
            }
        }
        let delta = sim.s.clock.now - start;
        sim.s.clock.queue.clear();
        for i in 0..sim.agents.len() {
            let a = sim.edit(i);
            a.start += delta;
            a.end += delta;
            let end = a.end;
            sim.s.clock.schedule(end, i);
        }
        if let Some(i) = candidates.into_iter().find(|&i| {
            sim.choose(i)
                .0
                .why
                .is_some_and(|why| why.provider == WILDWATCH)
        }) {
            let end = sim.get(i).end;
            sim.s.clock.queue.remove(&(end, i));
            let ready = sim.s.clock.now + 1;
            sim.edit(i).end = ready;
            sim.s.clock.schedule(ready, i);
        }
        sim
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
                        self.s.data.rooms[site.room].name,
                    )
                } else {
                    format!(
                        "{} spotted {} at {}.",
                        self.s.data.people[i].name,
                        site.fauna.name(),
                        self.s.data.rooms[site.room].name,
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
                    self.s.data.rooms[plan.to].name,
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
    /// Sea and shore abundance in percent of what the season carries on `doy`
    /// (day of the year, `day % 365`), clamped to 40..=120.
    pub fn abundance(&self, doy: u64) -> u32 {
        if self.counts == [0; 4] {
            return 100;
        }
        let cap = (capacity(2, doy) + capacity(3, doy)).max(1);
        ((self.counts[2] + self.counts[3]) * 100 / cap).clamp(40, 120)
    }
    /// A harvest of `kg` as the living stock allows it.
    pub fn yield_of(&self, kg: usize, doy: u64) -> usize {
        if kg == 0 {
            return 0;
        }
        (kg * self.abundance(doy) as usize / 100).max(1)
    }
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
        self.s.ecology.meadow_hares.renew(doy);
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
    fn a_trusted_sighting_survives_a_save_and_links_the_following_visit() {
        let mut sim = Sim::wildlife_scene(42, Fauna::Seals, true);
        let site = *sim
            .wildlife_habitats()
            .iter()
            .find(|site| site.fauna == Fauna::Seals)
            .unwrap();
        let mut locals = sim
            .active_residents()
            .filter(|p| {
                p.machine.is_none() && sim.s.data.district(p.home) == sim.s.data.district(site.room)
            })
            .map(|p| p.id);
        let witness = locals.next().unwrap();
        let listener = locals.next().unwrap();
        drop(locals);
        let mut plan = Plan {
            to: site.room,
            act: Personal,
            why: Some(Reason {
                provider: WILDWATCH.into(),
                ..Reason::default()
            }),
            packed: None,
            peer: None,
            score: 0,
            errand: None,
            chore: None,
            visit: None,
        };
        sim.edit(witness).room = site.room;
        sim.observe_wildlife(witness, plan.clone());
        let source = sim.s.events.back().unwrap().clone();
        assert_eq!(source.kind, "observed");

        sim.edit(listener).bonds.remove(&witness);
        sim.share_wildlife_tip(witness, listener);
        assert!(sim.get(listener).wildlife_tip.is_none());

        sim.edit(listener).bonds.entry(witness).or_default().trust = 12;
        sim.share_wildlife_tip(witness, listener);
        let (state, agents) = sim.snapshot();
        let mut restored = Sim::restore(state, agents).unwrap();
        assert_eq!(
            restored.get(listener).wildlife_tip.unwrap().event,
            source.id
        );

        restored.edit(listener).room = site.room;
        plan.why
            .as_mut()
            .unwrap()
            .factors
            .push((format!("{SIGHTING_TIP}test witness"), 26));
        restored.observe_wildlife(listener, plan);
        let outcome = restored.s.events.back().unwrap();
        assert_eq!(outcome.room, site.room);
        assert_eq!(outcome.peer, Some(witness));
        assert!(outcome.parents.contains(&source.id));
        assert!(restored.get(listener).wildlife_tip.is_none());
    }

    /// The seals must lie on the sand Preview draws at the water's edge, near
    /// enough to their room that a resident watching from it can see them.
    #[test]
    fn seal_haul_out_sits_on_the_rendered_shore_beside_its_room() {
        let sim = Sim::new(42, VILLAGE);
        let site = *sim
            .wildlife_habitats()
            .iter()
            .find(|site| site.fauna == Fauna::Seals)
            .expect("a seal haul-out");
        let sea = geography::ground::SEA_LEVEL;
        let [x, y, z] = site.center;
        assert!(
            (sea..=sea + 3.).contains(&z),
            "haul-out at {z:.1} m, sea at {sea:.1} m"
        );
        let ground = geography::ground::Ground::new(42, &sim.s.data);
        let wet = (0..24).any(|i| {
            let (dy, dx) = (f64::from(i) * std::f64::consts::TAU / 24.).sin_cos();
            ground.height(x + 12. * dx, y + 12. * dy) < sea
        });
        assert!(wet, "no water within 12 m of the haul-out");
        let room = &sim.s.data.rooms[site.room];
        let away = (x - room.x).hypot(y - room.y);
        assert!(away < 60., "{} is {away:.0} m from its seals", room.name);
    }

    #[test]
    fn seasonal_habitats_survive_restore_without_changing_stocks() {
        let mut sim = Sim::new(42, VILLAGE);
        let habitats = sim.wildlife_habitats().to_vec();
        for fauna in [Fauna::Seabirds, Fauna::Seals, Fauna::Shoals] {
            let site = *habitats
                .iter()
                .find(|site| site.fauna == fauna)
                .expect(fauna.name());
            let day = [150, 300, 210][fauna as usize];
            sim.s.ecology = Ecology::default();
            sim.ecology_day(day);
            let counts = sim.s.ecology.counts;
            let clear = Weather {
                celsius: 12,
                wind_kmh: 10,
                fog: false,
                precip: false,
            };
            assert!(matches!(
                site.visibility(&counts, day, Light::Day, clear.clone()),
                Visibility::Visible(_)
            ));
            assert_eq!(
                site.visibility(&counts, 75, Light::Day, clear.clone()),
                Visibility::OutOfSeason
            );
            assert_eq!(
                site.visibility(
                    &counts,
                    day,
                    Light::Day,
                    Weather {
                        fog: true,
                        ..clear.clone()
                    }
                ),
                Visibility::Obscured
            );
            assert_eq!(
                site.visibility(&[0; 4], day, Light::Day, clear),
                Visibility::Scarce
            );
        }
        let (state, agents) = sim.snapshot();
        let restored = Sim::restore(state, agents).unwrap();
        assert_eq!(restored.wildlife_habitats(), habitats);
        assert_eq!(restored.s.ecology, sim.s.ecology);

        let mut outing = Sim::wildlife_scene(42, Fauna::Seals, true);
        let start = outing.s.clock.now;
        outing.advance(start + 1);
        let watcher = outing
            .active_residents()
            .find(|p| {
                let a = outing.get(p.id);
                a.act == Travel
                    && a.plan
                        .as_ref()
                        .and_then(|p| p.why.as_ref())
                        .is_some_and(|why| why.provider == WILDWATCH)
            })
            .expect("a resident chose to walk to a haul-out")
            .id;
        assert!(
            !outing
                .s
                .events
                .iter()
                .any(|e| e.system == "nature" && e.kind == "observed")
        );
        let arrive = outing.get(watcher).end;
        let (state, agents) = outing.snapshot();
        let mut replay = Sim::restore(state, agents).unwrap();
        for run in [&mut outing, &mut replay] {
            run.advance(arrive);
            assert_eq!(run.get(watcher).act, Personal);
            let event = run
                .s
                .events
                .iter()
                .find(|e| e.system == "nature" && e.kind == "observed")
                .expect("sighting on arrival");
            assert_eq!(event.room, run.get(watcher).room);
            assert_eq!(event.actor, watcher);
            assert_eq!(run.wildlife_habitats(), habitats);
        }
        assert_eq!(outing.s.ecology, replay.s.ecology);
    }

    fn edible(sim: &Sim, key: &str) -> bool {
        sim.s
            .data
            .resources
            .iter()
            .any(|r| r.key == key && r.edible)
    }

    #[test]
    fn land_crop_ignores_collapsed_shellfish() {
        let sim = Sim::new(42, VILLAGE);
        let mut eco = sim.s.ecology.clone();
        eco.counts = [400, 80, 700, 10]; // shellfish all but gone
        for crop in ["wild-berries", "sea-beet"] {
            assert!(
                edible(&sim, crop),
                "{crop} should be an edible land harvest"
            );
            assert_eq!(stock_of(crop), None);
            assert_eq!(
                eco.harvest(crop, 4, 0),
                4,
                "{crop} must not follow the shellfish"
            );
        }
        assert_eq!(eco.taken, 0, "land harvests do not thin the sea stocks");
        // The shellfish themselves do feel it.
        assert!(eco.harvest("shellfish", 10, 0) < 10);
    }

    #[test]
    fn seasonal_abundance_reads_seeded_winter_stocks_as_healthy() {
        let mut sim = Sim::new(42, VILLAGE);
        sim.ecology_day(0);
        for k in [2, 3] {
            let pct = sim.s.ecology.stock_abundance(k, 0);
            assert!(
                pct >= 70,
                "{} read {pct}% on a seeded winter day",
                SPECIES[k]
            );
        }
        assert!(sim.s.ecology.abundance(0) >= 70);
    }

    #[test]
    fn seasonal_abundance_is_100_at_capacity_and_about_half_at_half() {
        let mut eco = Ecology::default();
        // Winter (doy 0) and each species' peak day.
        for (k, doy) in [(2, 0), (3, 0), (2, 210), (3, 120)] {
            eco.counts = [1; 4];
            eco.counts[k] = capacity(k, doy);
            assert_eq!(eco.stock_abundance(k, doy), 100, "species {k} on day {doy}");
        }
        // Half of a peak-day capacity is 50, above the 40 clamp.
        eco.counts[2] = capacity(2, 210) / 2;
        assert_eq!(eco.stock_abundance(2, 210), 50);
        // Fish and shellfish both at capacity read 100 together.
        eco.counts = [1, 1, capacity(2, 0), capacity(3, 0)];
        assert_eq!(eco.abundance(0), 100);
        assert_eq!(eco.yield_of(10, 0), 10);
    }

    #[test]
    fn fish_harvest_drops_when_shoals_are_scarce() {
        let sim = Sim::new(42, VILLAGE);
        assert!(edible(&sim, "groundfish"));
        let mut good = sim.s.ecology.clone();
        good.counts = [400, 80, capacity(2, 0), 400]; // shoals at winter capacity
        let mut thin = good.clone();
        thin.counts[2] = 50;
        let full = good.harvest("groundfish", 10, 0);
        let scarce = thin.harvest("groundfish", 10, 0);
        assert_eq!(full, 10);
        assert!(
            scarce < full,
            "scarce shoals give {scarce} kg, good shoals {full} kg"
        );
        assert_eq!(
            thin.taken, scarce as u32,
            "the catch feeds back into the stocks"
        );
        // Deterministic: the same stock gives the same catch.
        let mut again = sim.s.ecology.clone();
        again.counts = thin.counts;
        assert_eq!(again.harvest("groundfish", 10, 0), scarce);
    }
}
