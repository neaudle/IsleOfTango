//! Add ordinary households to the curated roster without multiplying the Icons
//! or inflating existing buildings as the synthetic benchmark does.

use super::*;
use geography::ground::Ground;

const PER_HOME: usize = 4;
/// Four sharing a house, with a fifth bed spare: the longest cottage.
const WIDTH: f64 = 16.5;
const DEPTH: f64 = 9.;
/// In a house this long the table stands clear of a door in the middle
/// of the front (`sim_preview::furniture::home_table`).
const DOOR: f64 = 0.;
/// Open ground kept between a new house and anything standing.
const GAP: f64 = 5.;
/// How far from a town's centre a house may be built, and the grid the
/// lots are looked for on.
const SEARCH: f64 = 420.;
const STEP: f64 = 8.;
/// Natural height above the sea, in metres, that a house is happiest at:
/// just above the beach.
const SHORE: f64 = 3.;

pub(super) const GIVEN_NAMES: [&str; 24] = [
    "Alba", "Amir", "Anya", "Bex", "Cato", "Cora", "Dina", "Eli", "Etta", "Hana", "Ivo", "Juno",
    "Kira", "Lena", "Mako", "Mara", "Mika", "Niko", "Oona", "Pavel", "Remy", "Sora", "Tali",
    "Yuri",
];
pub(super) const FAMILY_NAMES: [&str; 49] = [
    "Aalto", "Arlen", "Ash", "Baird", "Barrow", "Beck", "Brant", "Brynn", "Chen", "Cole", "Cove",
    "Dane", "Dean", "Dover", "Ellis", "Fenn", "Firth", "Foss", "Gray", "Hale", "Hara", "Holt",
    "Ikeda", "Ives", "Jin", "Keene", "Kim", "Kwon", "Lane", "Lark", "Lin", "Maki", "Marsh", "Moss",
    "Nash", "Neri", "Oda", "Park", "Pike", "Quill", "Reed", "Rook", "Sato", "Shore", "Song",
    "Tern", "Venn", "Wren", "Vale",
];
/// Houses built after the first forty-nine take their names from here, so a
/// new settlement renames nobody who was already on the island.
const LATER_NAMES: [&str; 6] = ["Skerry", "Holm", "Wick", "Garth", "Ness", "Voe"];

fn house_name(house: usize, member: usize) -> &'static str {
    let n = FAMILY_NAMES.len();
    if house < n {
        FAMILY_NAMES[(house + member * (n / PER_HOME)) % n]
    } else {
        LATER_NAMES[(house - n + member) % LATER_NAMES.len()]
    }
}

impl Content {
    pub(super) fn add_civilian_households(&mut self, seed: u64, ground: &Ground) {
        assert_eq!(
            self.people.len(),
            VILLAGE,
            "The loaded roster must match the embedded resident files."
        );
        // Draw from the same authored catalog the leisure scheduler resolves.
        // The old shorthand list included names with no matching activity, so
        // some generated residents had a hobby in their profile but no pastime.
        let hobbies: Vec<String> = self.hobbies.keys().cloned().collect();
        assert!(
            !hobbies.is_empty(),
            "civilian households need authored hobbies"
        );
        // Sample the island's mix independently of the local job list.
        // Otherwise a village with one trade can be full of lookalikes.
        let lines: Vec<_> = self.people.iter()
            .filter(|p| p.machine.is_none())
            .map(|p| p.body)
            .collect();
        let mut house = 0;
        for town in 0..self.settlements.len() {
            let center = self.center(town);
            let templates: Vec<_> = self.people[..VILLAGE]
                .iter()
                .filter(|p| self.district(p.home) == town)
                .collect();
            let count = templates.len() * 2;
            let jobs: Vec<_> = templates
                .iter()
                .filter(|p| p.machine.is_none() && self.district(p.job) == town)
                .map(|p| (*p).clone())
                .collect();
            let mut recruits = 0;
            let lots = self.housing_lots(center, ground);
            for remaining in (0..count).step_by(PER_HOME) {
                let occupancy = (count - remaining).min(PER_HOME);
                let room_id = self.rooms.len();
                self.rooms
                    .push(self.civilian_home(town, center, house_name(house, 0), ground, &lots));

                let first = self.people.len();
                for member in 0..occupancy {
                    // Preserve the local mix of trades and shift schedules. Every
                    // newcomer has a real home and workplace, not a copied story.
                    let mut p = jobs[recruits % jobs.len()].clone();
                    recruits += 1;
                    p.id = first + member;
                    p.family = Family::default();
                    p.body = lines[draw(seed, p.id, 39) as usize % lines.len()];
                    // Everyone keeps their own name. Only the first tenant
                    // gives the house a name. Stagger the other three across
                    // the list so adjacent houses don't repeat the same cast.
                    let surname = house_name(house, member);
                    let given = GIVEN_NAMES[p.id % GIVEN_NAMES.len()];
                    p.name = format!("{given} {surname}");
                    p.age = 20 + (draw(seed, p.id, 37) % 58) as u32;
                    p.home = room_id;
                    p.likes = hobbies[draw(seed, p.id, 38) as usize % hobbies.len()].clone();
                    // A job template carries its trade and hours, not the
                    // authored worker's personal tastes. Meal preferences can
                    // be learned later from real meals; clothing taste remains
                    // unknown until it is authored rather than copied by accident.
                    p.dislikes.clear();
                    p.favorite_meal = None;
                    p.favorite_colour.clear();
                    p.favorite_fabric.clear();
                    p.favorite_brand.clear();
                    p.goal = format!("Make time for {}", p.likes);
                    p.history = format!("Lives in {}", self.settlements[town].name);
                    p.memory.clear();
                    p.friend = if occupancy > 1 {
                        first + (member + 1) % occupancy
                    } else {
                        jobs[recruits % jobs.len()].id
                    };
                    p.specialties.clear();
                    self.containers.push(Container {
                        key: format!("resident-{}-backpack", p.id),
                        name: format!("{}'s backpack", p.name),
                        category: "backpack".into(),
                        capacity: 8,
                        location: None,
                        owner: Some(p.id),
                        room: None,
                        pocket: None,
                    });
                    self.people.push(p);
                }
                self.settle_family(seed, first);
                house += 1;
            }
        }
        assert_eq!(self.people.len(), ISLAND);
    }

    /// Some of the adults sharing a cottage are two generations under
    /// one roof. Keep their separate work, friends and interests. A pupil
    /// joining later can grow up alongside a grandparent.
    fn settle_family(&mut self, seed: u64, first: Id) {
        let tenants = &self.people[first..];
        let mut pairs = Vec::new();
        for parent in tenants {
            for child in tenants {
                if (21..=39).contains(&parent.age.saturating_sub(child.age)) {
                    pairs.push((parent.id, child.id));
                }
            }
        }
        if pairs.is_empty() {
            return;
        }
        let (parent, child) = pairs[draw(seed, first, 40) as usize % pairs.len()];
        self.people[child].family.parents.push(parent);
        let older = self.people[parent].name.clone();
        let younger = self.people[child].name.clone();
        self.people[child].history = format!("Shares a house with their parent, {older}");
        self.people[parent].history = format!("Shares a kitchen with their grown child, {younger}");
    }

    /// Where a town could put a house, best first. People here build along
    /// the water: a lot is good for lying near the natural shoreline and
    /// for being near the centre, so houses string out round the cove in a
    /// row or two rather than ringing the market square.
    fn housing_lots(&self, parent: Id, ground: &Ground) -> Vec<[f64; 2]> {
        let hub = &self.rooms[parent];
        let mut lots = Vec::new();
        let reach = (SEARCH / STEP) as i32;
        for i in -reach..=reach {
            for j in -reach..=reach {
                // Off the grid by a few metres, so a row is not a ruled line.
                let nudge = |k: i32| f64::from((i * 7 + j * 13 + k * 5).rem_euclid(9) - 4) * 0.45;
                let x = hub.x + f64::from(i) * STEP + nudge(0);
                let y = hub.y + f64::from(j) * STEP + nudge(1);
                let away = (x - hub.x).hypot(y - hub.y);
                if !(24. ..=SEARCH).contains(&away) {
                    continue;
                }
                let natural = ground.natural(x, y);
                if natural < -1. {
                    continue;
                }
                // A walk matters more than a view: a house a hundred metres
                // further out has to be twelve metres nearer the beach's
                // level, and nobody goes much over that for the shore.
                let cost = 0.55 * away + 4.5 * (natural - SHORE).abs().min(14.);
                lots.push((cost, [x, y]));
            }
        }
        lots.sort_by(|a, b| a.0.total_cmp(&b.0));
        lots.into_iter().map(|(_, at)| at).collect()
    }

    /// The way the natural ground falls at a point, or towards `hub` on a
    /// flat.
    fn fall(ground: &Ground, [x, y]: [f64; 2], hub: [f64; 2]) -> [f64; 2] {
        let slope = [
            ground.natural(x - 20., y) - ground.natural(x + 20., y),
            ground.natural(x, y - 20.) - ground.natural(x, y + 20.),
        ];
        let steep = slope[0].hypot(slope[1]);
        if steep > 0.8 {
            [slope[0] / steep, slope[1] / steep]
        } else {
            let away = (hub[0] - x).hypot(hub[1] - y).max(1.);
            [(hub[0] - x) / away, (hub[1] - y) / away]
        }
    }

    fn civilian_home(
        &self,
        town: Id,
        parent: Id,
        surname: &str,
        ground: &Ground,
        lots: &[[f64; 2]],
    ) -> Room {
        let hub = &self.rooms[parent];
        // A circumscribed radius avoids overlaps regardless of the angle of
        // nearby buildings.
        let lot_radius = WIDTH.hypot(DEPTH) / 2.;
        let &[x, y] = lots
            .iter()
            .find(|&&[x, y]| {
                !self.rooms.iter().any(|r| {
                    r.town == hub.town
                        && (!r.outdoor || r.key == crate::school::SCHOOL_YARD)
                        && r.z == hub.z
                        && (r.x - x).hypot(r.y - y) < r.width.hypot(r.depth) / 2. + lot_radius + GAP
                }) && !self
                    .streets()
                    .iter()
                    .filter(|s| s.town == town && s.road && !s.trail)
                    .any(|s| {
                        let [ax, ay, _] = s.a;
                        let [bx, by, _] = s.b;
                        let (dx, dy) = (bx - ax, by - ay);
                        let t = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy).max(1.))
                            .clamp(0., 1.);
                        (x - ax - t * dx).hypot(y - ay - t * dy) < lot_radius + 5.
                    })
                    && (ground.gap(x, y) <= 12.
                        || [-lot_radius, 0., lot_radius].into_iter().all(|dx| {
                            [-lot_radius, 0., lot_radius]
                                .into_iter()
                                .all(|dy| ground.height(x + dx, y + dy) >= 0.)
                        }))
            })
            .unwrap_or_else(|| panic!("no housing lot near {} for {surname}", hub.name));
        let fall = Self::fall(ground, [x, y], [hub.x, hub.y]);
        let key = format!("{}-home-{}", hub.town, surname.to_ascii_lowercase());
        Room {
            // A row along the back wall from the left, as in every cottage
            // (`school::cot_place`, `sim_preview::furniture`).
            beds: (0..=PER_HOME)
                .map(|k| [-WIDTH / 2. + 2.9 + 2.2 * k as f64, -(DEPTH / 2. - 2.1)])
                .collect(),
            ferry: None,
            entry: None,
            door_x: DOOR,
            // The door and the long front look down the fall of the land,
            // towards the water.
            face: Some([x + fall[0] * 30., y + fall[1] * 30.]),
            key: key.clone(),
            town: hub.town.clone(),
            outdoor: false,
            width: WIDTH,
            depth: DEPTH,
            building: key,
            private: true,
            portal: Portal::Door,
            name: format!("{surname} House"),
            x,
            y,
            z: hub.z,
            parent,
            capacity: PER_HOME + 2,
            temperature: 20,
            restricted: None,
            domain: None,
            street: vec![],
            street_road: false,
            trail: vec![],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn growing_up_with_family_keeps_the_line_but_not_the_job() {
        let sim = Sim::new(42, EVERYONE);
        let data = &sim.s.data;
        let mut homes = BTreeSet::new();
        let mut trades = BTreeMap::<_, BTreeSet<_>>::new();
        let mut humans = 0;
        for p in &data.people {
            if data.bodies[p.body].key == "human" {
                humans += 1;
            }
            if (VILLAGE..ISLAND).contains(&p.id) {
                trades.entry(p.job).or_default().insert(p.body);
                if let Some(parent) = p.body_parent() {
                    let older = &data.people[parent];
                    assert!(homes.insert(p.home));
                    assert_eq!(p.home, older.home);
                    assert!((21..=39).contains(&(older.age - p.age)));
                    assert!(sim.close_family(p.id, parent));
                    assert_eq!(p.body_tone_source(), parent);
                    assert_eq!(sim.get(parent).bonds[&p.id].familiar, 24);
                }
            }
        }
        assert!(!homes.is_empty());
        assert!(humans > 0 && humans < EVERYONE / 5, "{humans} humans");
        assert!(trades.values().any(|bodies| bodies.len() >= 3));
    }

    /// Kettle Reach is built along its cove, not round its market: most
    /// houses stand just above the natural shoreline with the sea close
    /// by, they are cottages, and none stands in another.
    #[test]
    fn a_town_is_strung_along_its_shore() {
        let sim = Sim::new(42, ISLAND);
        let d = &sim.s.data;
        let ground = Ground::new(42, d);
        let homes: Vec<&Room> = d
            .rooms
            .iter()
            .filter(|r| r.town == "reach" && r.private && !r.beds.is_empty() && r.z == 0.)
            .collect();
        assert!(homes.len() > 35, "{} homes", homes.len());
        assert!(homes.iter().all(|r| r.is_cottage() && r.width * r.depth < 150.));
        // Open water within `reach` metres of a house, on some bearing.
        let sea_within = |r: &Room, reach: u32| {
            (0..16).any(|k| {
                let (s, c) = (f64::from(k) * std::f64::consts::TAU / 16.).sin_cos();
                (2..=reach / 10).any(|step| {
                    let away = f64::from(step) * 10.;
                    ground.height(r.x + c * away, r.y + s * away) < geography::ground::SEA_LEVEL
                })
            })
        };
        // A waterfront row at the beach's own level, and the rest of the
        // town in sight of the cove behind it.
        let front = homes
            .iter()
            .filter(|r| (-1. ..12.).contains(&ground.natural(r.x, r.y)) && sea_within(r, 100))
            .count();
        let near = homes.iter().filter(|r| sea_within(r, 220)).count();
        assert!(front * 3 >= homes.len(), "{front} of {} on the waterfront", homes.len());
        assert!(near * 4 >= homes.len() * 3, "{near} of {} near the water", homes.len());
        for (k, a) in homes.iter().enumerate() {
            for b in &homes[..k] {
                let apart = (a.x - b.x).hypot(a.y - b.y);
                assert!(apart > 11., "{} and {} are {apart:.1} m apart", a.key, b.key);
            }
        }
    }

    #[test]
    fn housemates_have_distinct_names() {
        let sim = Sim::new(4, ISLAND);
        let mut names = BTreeSet::new();
        let mut households = BTreeSet::new();
        for p in &sim.s.data.people {
            assert!(names.insert(&p.name), "duplicate resident {}", p.name);
            if p.id >= VILLAGE {
                let (_, surname) = p.name.split_once(' ').unwrap();
                assert!(households.insert((p.home, surname)), "duplicate {surname} at home");
            }
        }
    }
}
