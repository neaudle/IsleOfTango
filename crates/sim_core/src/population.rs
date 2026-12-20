//! Add ordinary households to the curated roster without multiplying the Icons
//! or inflating existing buildings as the synthetic benchmark does.

use super::*;
use geography::ground::Ground;

const PER_HOME: usize = 4;
const WIDTH: f64 = 16.;
const DEPTH: f64 = 12.;

const GIVEN_NAMES: [&str; 24] = [
    "Alba", "Amir", "Anya", "Bex", "Cato", "Cora", "Dina", "Eli", "Etta", "Hana", "Ivo", "Juno",
    "Kira", "Lena", "Mako", "Mara", "Mika", "Niko", "Oona", "Pavel", "Remy", "Sora", "Tali",
    "Yuri",
];
const FAMILY_NAMES: [&str; 48] = [
    "Aalto", "Arlen", "Ash", "Baird", "Barrow", "Beck", "Brant", "Brynn", "Chen", "Cole", "Cove",
    "Dane", "Dean", "Dover", "Ellis", "Fenn", "Firth", "Foss", "Gray", "Hale", "Hara", "Holt",
    "Ikeda", "Ives", "Jin", "Keene", "Kim", "Kwon", "Lane", "Lark", "Lin", "Maki", "Marsh", "Moss",
    "Nash", "Neri", "Oda", "Park", "Pike", "Quill", "Reed", "Rook", "Sato", "Shore", "Song",
    "Tern", "Venn", "Wren",
];
const LIKES: [&str; 9] = [
    "reading",
    "gardening",
    "fishing",
    "walks",
    "music",
    "tea",
    "cooking",
    "stories",
    "drawing",
];

impl Content {
    pub(super) fn add_civilian_households(&mut self, seed: u64, ground: &Ground) {
        assert_eq!(self.people.len(), VILLAGE);
        let mut family = 0;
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
            for remaining in (0..count).step_by(PER_HOME) {
                let occupancy = (count - remaining).min(PER_HOME);
                let surname = FAMILY_NAMES[family];
                family += 1;
                let room_id = self.rooms.len();
                self.rooms
                    .push(self.civilian_home(town, center, surname, occupancy, ground));

                let first = self.people.len();
                for member in 0..occupancy {
                    // Preserve the local mix of trades and shift schedules. Every
                    // newcomer has a real home and workplace, not a copied story.
                    let mut p = jobs[recruits % jobs.len()].clone();
                    recruits += 1;
                    p.id = first + member;
                    p.family = Family::default();
                    p.name = format!(
                        "{} {surname}",
                        GIVEN_NAMES[(first + member) % GIVEN_NAMES.len()]
                    );
                    p.age = 20 + (draw(seed, p.id, 37) % 58) as u32;
                    p.home = room_id;
                    p.likes = LIKES[draw(seed, p.id, 38) as usize % LIKES.len()].into();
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
                    });
                    self.people.push(p);
                }
            }
        }
        assert_eq!(self.people.len(), ISLAND);
    }

    fn civilian_home(
        &self,
        town: Id,
        parent: Id,
        surname: &str,
        occupancy: usize,
        ground: &Ground,
    ) -> Room {
        let hub = &self.rooms[parent];
        // Pin small infill lots to the established town centre. A circumscribed
        // radius avoids overlaps regardless of the angle of nearby buildings.
        let lot_radius = WIDTH.hypot(DEPTH) / 2.;
        let [x, y] = (1_i32..=40)
            .flat_map(|ring| {
                (-ring..=ring).flat_map(move |x| (-ring..=ring).map(move |y| (ring, x, y)))
            })
            .filter(|&(ring, x, y)| x.abs().max(y.abs()) == ring)
            .map(|(_, x, y)| [hub.x + f64::from(x) * 20., hub.y + f64::from(y) * 20.])
            .find(|&[x, y]| {
                !self.rooms.iter().any(|r| {
                    r.town == hub.town
                        && !r.outdoor
                        && r.z == hub.z
                        && (r.x - x).hypot(r.y - y) < r.width.hypot(r.depth) / 2. + lot_radius + 6.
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
        let key = format!("{}-home-{}", hub.town, surname.to_ascii_lowercase());
        Room {
            beds: [-5., -2., 2., 5.]
                .into_iter()
                .take(occupancy)
                .map(|bx| [bx, -3.5])
                .collect(),
            ferry: None,
            entry: None,
            door_x: 0.,
            face: Some([hub.x, hub.y]),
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
            trail: vec![],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_roster_triples_population_without_more_icons() {
        let mut sim = Sim::new(42, ISLAND);
        let original = Sim::new(42, VILLAGE);
        let data = &sim.s.data;
        assert_eq!(data.people.len(), ISLAND);
        assert_eq!(
            data.people
                .iter()
                .filter_map(|p| p.machine.as_ref().map(|_| p.id))
                .collect::<Vec<_>>(),
            vec![50, 51, 52, 53]
        );
        for (a, b) in data.people.iter().zip(&original.s.data.people) {
            assert_eq!(
                (a.id, &a.name, a.home, a.job),
                (b.id, &b.name, b.home, b.job)
            );
        }
        let mut names = BTreeSet::new();
        let mut beds = BTreeSet::new();
        for p in &data.people {
            assert!(names.insert(&p.name), "duplicate name: {}", p.name);
            if p.id >= VILLAGE {
                assert_eq!(data.district(p.home), data.district(p.job));
                assert!(
                    data.rooms[p.job].capacity
                        >= data
                            .people
                            .iter()
                            .filter(|q| q.job == p.job && q.hours == p.hours)
                            .count()
                );
                assert!(beds.insert((p.home, data.bed(p.id).expect("civilian bed"))));
                assert!(sim.larder(p.home).is_some());
                assert!(sim.household(p.home).len() <= PER_HOME);
            }
        }
        assert_eq!(beds.len(), 2 * VILLAGE);
        assert_eq!(
            data.objects.iter().map(|o| o.slots).collect::<Vec<_>>(),
            original
                .s
                .data
                .objects
                .iter()
                .map(|o| o.slots)
                .collect::<Vec<_>>()
        );
        sim.advance(1440);
        assert!(sim.audit().is_empty(), "{:?}", sim.audit());
    }

    #[test]
    fn civilian_expansion_allows_a_partial_household() {
        let sim = Sim::new(42, VILLAGE + 1);
        assert_eq!(sim.s.data.people.len(), VILLAGE + 1);
        assert!(sim.s.data.people[VILLAGE].friend <= VILLAGE);
    }
}
