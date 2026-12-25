//! Add ordinary households to the curated roster without multiplying the Icons
//! or inflating existing buildings as the synthetic benchmark does.

use super::*;
use geography::ground::Ground;

const PER_HOME: usize = 4;
const WIDTH: f64 = 16.;
const DEPTH: f64 = 12.;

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
            for remaining in (0..count).step_by(PER_HOME) {
                let occupancy = (count - remaining).min(PER_HOME);
                let room_id = self.rooms.len();
                self.rooms
                    .push(self.civilian_home(town, center, FAMILY_NAMES[house], ground));

                let first = self.people.len();
                for member in 0..occupancy {
                    // Preserve the local mix of trades and shift schedules. Every
                    // newcomer has a real home and workplace, not a copied story.
                    let mut p = jobs[recruits % jobs.len()].clone();
                    recruits += 1;
                    p.id = first + member;
                    p.family = Family::default();
                    // These are friends sharing a house. Only its first tenant
                    // gives the house a name. Stagger the other three across
                    // the list so adjacent houses don't repeat the same cast.
                    let stride = FAMILY_NAMES.len() / PER_HOME;
                    let surname = FAMILY_NAMES[(house + member * stride) % FAMILY_NAMES.len()];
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
                house += 1;
            }
        }
        assert_eq!(self.people.len(), ISLAND);
    }

    fn civilian_home(&self, town: Id, parent: Id, surname: &str, ground: &Ground) -> Room {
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
                        && (!r.outdoor || r.key == crate::school::SCHOOL_YARD)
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
            beds: [-5., -2., 2., 5., 0.]
                .into_iter()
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
