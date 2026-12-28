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

/// Ninety-six, so a given name turns up two or three times on the island
/// rather than a dozen, and never twice in a house.
pub(super) const GIVEN_NAMES: [&str; 96] = [
    "Alba", "Sven", "Hoshi", "Petra", "Amir", "Lumi", "Goro", "Tamsin",
    "Anya", "Olek", "Kaede", "Bram", "Bex", "Idun", "Jiro", "Vesna",
    "Cora", "Arvo", "Umi", "Galen", "Etta", "Kolya", "Rika", "Wim",
    "Hana", "Esko", "Zora", "Daichi", "Ivo", "Signe", "Taro", "Nadia",
    "Juno", "Ilya", "Chiyo", "Sten", "Kira", "Quin", "Asta", "Haru",
    "Mako", "Greta", "Vanya", "Emi", "Mika", "Osk", "Fenya", "Kenji",
    "Niko", "Halla", "Pim", "Yara", "Oona", "Anton", "Fumi", "Vigo",
    "Pavel", "Inga", "Jun", "Brisa", "Remy", "Ulla", "Shura", "Thea",
    "Sora", "Eero", "Masha", "Kell", "Tali", "Isak", "Yuki", "Odile",
    "Aki", "Hilde", "Mirek", "Runa", "Bodil", "Zenya", "Nori", "Liv",
    "Edda", "Ove", "Sanna", "Rasa", "Aino", "Darya", "Lotte", "Nika",
    "Maren", "Orla", "Saga", "Yana", "Beryl", "Ilse", "Fennel", "Torsten",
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
    pub(super) fn add_civilian_households(
        &mut self, seed: u64, ground: &Ground, drainage: &geography::Drainage,
    ) {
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
            let mut trainers = Vec::new();
            let town_first = self.people.len();
            let mut lots = self.housing_lots(center, ground, drainage);
            for remaining in (0..count).step_by(PER_HOME) {
                let occupancy = (count - remaining).min(PER_HOME);
                let room_id = self.rooms.len();
                self.rooms
                    .push(self.civilian_home(town, center, house_name(house, 0), ground, &mut lots));

                let first = self.people.len();
                for member in 0..occupancy {
                    // Preserve the local mix of trades and shift schedules. Every
                    // newcomer has a real home and workplace, not a copied story.
                    let mut p = jobs[recruits % jobs.len()].clone();
                    trainers.push(p.id);
                    recruits += 1;
                    p.id = first + member;
                    p.family = Family::default();
                    p.body = lines[draw(seed, p.id, 39) as usize % lines.len()];
                    // Everyone keeps their own name. Only the first tenant
                    // gives the house a name. Stagger the other three across
                    // the list so adjacent houses don't repeat the same cast.
                    let surname = house_name(house, member);
                    // Stepped through the list so four housemates never
                    // share a name, and shifted each time round it so the
                    // same four do not turn up together in another town.
                    let n = GIVEN_NAMES.len();
                    let given = GIVEN_NAMES[(p.id * 37 + p.id / n * 11) % n];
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
            self.write_lives(seed, town, town_first, &trainers);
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
        // What each makes of it is theirs to tell (`lives`).
        self.people[child].family.parents.push(parent);
    }

    /// Where a town could put a house, best first. People here build along
    /// the water: a lot is good for lying near the natural shoreline and
    /// for being near the centre, so houses string out round the cove in a
    /// row or two rather than ringing the market square.
    fn housing_lots<'a>(
        &self, parent: Id, ground: &'a Ground, drainage: &'a geography::Drainage,
    ) -> impl Iterator<Item = [f64; 2]> + use<'a> {
        use std::{cmp::Reverse, collections::BinaryHeap};

        let hub = &self.rooms[parent];
        let mut lots = Vec::new();
        let mut costs = Vec::new();
        // Include the step outside a hut and the two metres it can be set back.
        let wet = drainage.water_near((hub.x, hub.y), SEARCH, 15.);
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
                // Walking cost is a lower bound. All costs are positive, so
                // their bits sort numerically. Break ties in grid order.
                costs.push(Reverse(((0.55 * away).to_bits(), lots.len(), false)));
                lots.push([x, y]);
            }
        }
        // Survey only sites that could still win. A surveyed site reaching
        // the front beats every remaining site even at ideal shore height.
        let mut queue = BinaryHeap::from(costs);
        std::iter::from_fn(move || {
            while let Some(Reverse((cost, id, surveyed))) = queue.pop() {
                let [x, y] = lots[id];
                if surveyed {
                    return Some([x, y]);
                }
                if wet(x, y) {
                    continue;
                }
                let natural = ground.natural(x, y);
                if natural >= -1. {
                    let total = f64::from_bits(cost) + 4.5 * (natural - SHORE).abs().min(14.);
                    queue.push(Reverse((total.to_bits(), id, true)));
                }
            }
            None
        })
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
        lots: &mut impl Iterator<Item = [f64; 2]>,
    ) -> Room {
        let hub = &self.rooms[parent];
        // A circumscribed radius avoids overlaps regardless of the angle of
        // nearby buildings.
        let lot_radius = WIDTH.hypot(DEPTH) / 2.;
        // Each new house can only rule out more lots. Streets and
        // ground stay fixed, so rejected sites never need another look.
        let [x, y] = lots
            .find(|&[x, y]| {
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
        // One house in three is a wartime hut the family never left: narrow
        // and deep, its door in the end wall (`Room::hut`).
        let roll = key.bytes().fold(17_u32, |hash, byte| {
            hash.wrapping_mul(37).wrapping_add(u32::from(byte))
        });
        let hut = roll % 3 == 0;
        let (width, depth, door_x) = if hut {
            (Room::HUT_WIDTH, Room::LONG_HUT_DEPTH, Room::HUT_DOOR)
        } else {
            (WIDTH, DEPTH, DOOR)
        };
        // A hut's door is in its end, which reaches further down the lot
        // than a cottage's front: it stands a little back, so the step
        // still has the lot's open ground in front of it.
        let (x, y) = if hut { (x - fall[0] * 2., y - fall[1] * 2.) } else { (x, y) };
        Room {
            // A row along the back wall from the left, as in every cottage
            // (`school::cot_place`, `sim_preview::furniture`); a hut's two
            // rows across its far end.
            beds: if hut {
                Room::hut_beds(depth, PER_HOME + 1)
            } else {
                (0..=PER_HOME)
                    .map(|k| [-WIDTH / 2. + 2.9 + 2.2 * k as f64, -(DEPTH / 2. - 2.1)])
                    .collect()
            },
            ferry: None,
            entry: None,
            door_x,
            // The door and the long front look down the fall of the land,
            // towards the water.
            face: Some([x + fall[0] * 30., y + fall[1] * 30.]),
            key: key.clone(),
            town: hub.town.clone(),
            outdoor: false,
            width,
            depth,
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

    /// Houses are not all one house. Some are wartime huts: narrow, deep,
    /// the door in the end wall right of its middle, the beds in rows behind
    /// a partition at the far end with the way between them, and the stove
    /// in the long room in front. Every sleeper has a bed they can walk to.
    #[test]
    fn some_houses_are_huts_with_the_beds_at_the_far_end() {
        let sim = Sim::new(42, ISLAND);
        let d = &sim.s.data;
        let homes: Vec<&Room> = d
            .rooms
            .iter()
            .filter(|r| r.private && !r.beds.is_empty() && r.z == 0. && r.is_cottage())
            .collect();
        let huts: Vec<&Room> = homes.iter().copied().filter(|r| r.is_hut()).collect();
        assert!(huts.len() >= 20 && huts.len() * 2 < homes.len(), "{} huts", huts.len());
        assert!(huts.iter().any(|r| r.beds.len() <= 2) && huts.iter().any(|r| r.beds.len() == 5));
        let towns: BTreeSet<&str> = huts.iter().map(|r| r.town.as_str()).collect();
        assert!(towns.len() >= 4, "{towns:?}");
        for r in &huts {
            let screen = Room::hut_partition(r.depth);
            let [stove_x, stove_z] = Room::stove_anchor(r.width, r.depth);
            assert!(r.door_x > 1.5 && r.door_x + 1.5 < r.width / 2., "{}", r.key);
            assert!(stove_z > screen && stove_x > 1.5, "{}", r.key);
            for &[x, y] in &r.beds {
                assert!(y + 1.75 < screen, "{}: a bed in the front room", r.key);
                assert!(x == 0. || x.abs() > 1.45, "{}: a bed in the way through", r.key);
            }
        }
        for p in d.active_residents().filter(|p| p.machine.is_none()) {
            if d.rooms[p.home].is_hut() {
                assert!(d.bed_location(p.id).is_some(), "{} has no bed", p.name);
            }
        }
    }

    /// Kettle Reach is built along its cove, not round its market: most
    /// houses stand just above the natural shoreline with the sea close
    /// by, they are cottages or huts, and none stands in another.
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
