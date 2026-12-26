//! Children and the Reach schoolhouse.
//!
//! School on Tango is the ordinary kind: a bell in the morning, slates, a
//! yard to run in at noon and home in the afternoon. The pupils are the
//! island's children. Each lives with grown-ups already on the roster, has a
//! bed in that house, and keeps school hours the way the grown-ups keep a
//! shift: the schoolhouse is their workplace, its lessons are its duties
//! (`content/craft/duties/*reach-school*`), and the teachers are posted
//! there too.
//!
//! Children are appended after every grown-up, so no older resident changes
//! number. They eat, sleep, play and keep company through the same decision
//! pipeline as everyone else, restricted to the providers in [`CHILD_PROVIDERS`];
//! courtship, the beer hall, the range, tools, errands and family planning
//! are not offered to them.
//!
//! What this file tells: the bell, who came late, a hand put up in a
//! lesson, the game at noon, and what was shown at home that evening.

use super::*;
mod homework;

pub const SCHOOLHOUSE: &str = "reach-schoolhouse";
pub const SCHOOL_YARD: &str = "reach-school-yard";
pub const SYSTEM: &str = "school";
pub const BELL: &str = "bell";
pub const LATE: &str = "late";
pub const HAND_UP: &str = "hand up";
pub const RECESS: &str = "recess";
pub const SHOWN: &str = "shown at home";
pub const NOTE_HOME: &str = "note home";
pub(crate) const OFFER: &str = "school yard";
pub(crate) const ROLE: &str = "pupil";
/// How many children the island starts with.
pub const PUPILS: usize = 14;
/// Below this age a resident is a child.
pub const GROWN: u32 = 16;
/// The bell, and how long after it a pupil is late.
const BELL_MINUTE: Minute = 540;
const LATE_AFTER: Minute = 25;
/// The noon break in the yard.
const RECESS_FROM: Minute = 720;
const RECESS_UNTIL: Minute = 770;
pub(crate) const HOME_TIME: Minute = BELL_MINUTE + 360;
/// When an evening at home is looked at for something to show.
const SHOW_FROM: Minute = 1080;
const SHOW_UNTIL: Minute = 1230;

/// The providers a child's choices are drawn from.
pub(crate) const CHILD_PROVIDERS: &[&str] = &[
    "body",
    "work",
    "rest",
    "leisure",
    "company",
    "festival",
    "stormwatch",
    crate::field_game::OFFER,
    crate::exercise::OFFER,
    crate::snow::PLAY,
    OFFER,
];

const CHILD_NAMES: [&str; 28] = [
    "Tibby", "Odo", "Pim", "Nell", "Rafe", "Suki", "Wren", "Bram", "Ansel", "Posy", "Kit",
    "Minna", "Jory", "Fern", "Teo", "Lark", "Hob", "Mirri", "Cass", "Dov", "Esme", "Finch",
    "Greta", "Ike", "Jun", "Lotte", "Noor", "Ravi",
];
const CHILD_HOBBIES: [&str; 8] = [
    "kites", "sketching", "comics", "puzzles", "swimming", "cycling", "singing", "birding",
];
const GAMES: [(&str, &str); 5] = [
    ("tag", "was it for tag and caught everyone but"),
    ("skipping", "turned the long rope; nobody out-skipped"),
    ("marbles", "lost three marbles and won back two from"),
    ("kick the can", "guarded the can and was beaten to it by"),
    ("hopscotch", "chalked the squares and was out-hopped by"),
];

/// One pupil's record: the day it is for, and the running count of late mornings.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PupilDay {
    pub day: u64,
    /// The minute of the first lesson today.
    #[serde(default)]
    pub arrived: Option<Minute>,
    /// The last lesson sat today, as a duty.
    #[serde(default)]
    pub lesson: Option<Id>,
    #[serde(default)]
    pub shown: bool,
    #[serde(default)]
    pub hand_up: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    homework: Option<homework::Homework>,
    /// Late mornings since the last note home.
    #[serde(default)]
    pub late: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct School {
    /// The last day the bell was rung and the noon game told.
    #[serde(default)]
    pub bell_day: Option<u64>,
    #[serde(default)]
    pub recess_day: Option<u64>,
    /// The day and how many hands went up in lessons on it.
    #[serde(default)]
    pub hands: Option<(u64, u32)>,
    #[serde(default)]
    pub pupils: BTreeMap<Id, PupilDay>,
}

impl Person {
    /// A child: not a newborn in a cot, not a machine, and not yet grown.
    pub fn is_child(&self) -> bool {
        self.machine.is_none() && self.born_at.is_none() && self.age < GROWN
    }
}

impl Content {
    /// Append the island's children to the roster. Each joins a Reach home
    /// that has a grown-up of an age to be raising one, takes that
    /// grown-up's family name and body plan, and gets a bed of their own.
    pub(super) fn add_pupils(&mut self, seed: u64) {
        let Some(school) = self.rooms.iter().position(|r| r.key == SCHOOLHOUSE) else {
            return;
        };
        let town = self.district(school);
        let town_key = self.rooms[school].town.clone();
        let hours = ["school", "school", "off"].map(|key| {
            self.hours
                .iter()
                .position(|s| s.key == key)
                .expect("school hours are authored")
        });
        // Homes with someone to raise a child, in a seeded order.
        let mut homes: Vec<(u64, Id, Id)> = vec![];
        for p in self.people.iter().filter(|p| {
            p.is_active()
                && p.machine.is_none()
                && (28..=54).contains(&p.age)
                && self.rooms[p.home].town == town_key
        }) {
            // Prefer a household with three generations round the table.
            if let Some((_, _, parent)) = homes.iter_mut().find(|(_, home, _)| *home == p.home) {
                if p.family.parents.iter().any(|&g| self.people[g].home == p.home) {
                    *parent = p.id;
                }
            } else if self.spare_bed(p.home) || self.cot_place(p.home).is_some() {
                homes.push((draw(seed, p.home, 91), p.home, p.id));
            }
        }
        homes.sort();
        if homes.is_empty() {
            return;
        }
        let first = self.people.len();
        let mut made = 0;
        let mut house = 0;
        while made < PUPILS && house < homes.len() * 2 {
            let (_, home, parent) = homes[house % homes.len()];
            // The second pass gives some houses a younger sibling.
            let sibling = house >= homes.len();
            house += 1;
            if !self.spare_bed(home) {
                let Some((room, at)) = self.cot_place(home) else { continue };
                self.rooms[room].beds.push(at);
                self.rooms[home].capacity += 1;
            }
            let id = first + made;
            let mut p = self.people[parent].clone();
            let surname = p.name.rsplit(' ').next().unwrap_or("").to_string();
            let mut pick = draw(seed, id, 92) as usize % CHILD_NAMES.len();
            // No two children share a name, and none has a housemate's.
            while self.people.iter().any(|q| {
                q.name.split(' ').next() == Some(CHILD_NAMES[pick])
                    && (q.id >= first || q.home == home || q.name.rsplit(' ').next() == Some(surname.as_str()))
            }) {
                pick = (pick + 1) % CHILD_NAMES.len();
            }
            p.id = id;
            p.name = format!("{} {surname}", CHILD_NAMES[pick]);
            let youngest = if sibling { 6 } else { 8 };
            let oldest = (p.age - 20).min(youngest + 6);
            p.age = youngest + (draw(seed, id, 93) % u64::from(oldest - youngest + 1)) as u32;
            p.role = ROLE.into();
            p.job = school;
            p.hours = hours;
            p.skill.clear();
            p.specialties.clear();
            p.needs_step_free_path = false;
            let hobbies: Vec<&str> = CHILD_HOBBIES
                .iter()
                .copied()
                .filter(|key| self.hobbies.contains_key(*key))
                .collect();
            p.likes = hobbies[draw(seed, id, 94) as usize % hobbies.len()].to_string();
            p.dislikes.clear();
            p.favorite_meal = None;
            p.favorite_colour.clear();
            p.favorite_fabric.clear();
            p.favorite_brand.clear();
            p.stature = "short".into();
            p.build = "narrow".into();
            p.social = 40 + (draw(seed, id, 95) % 50) as i32;
            p.duty = 15 + (draw(seed, id, 96) % 60) as i32;
            p.community = 20 + (draw(seed, id, 97) % 50) as i32;
            p.trust = 8;
            let parent_name = self.people[parent].name.clone();
            let given = parent_name.split(' ').next().unwrap_or(&parent_name);
            p.task = "finish the sums before the bell".into();
            p.goal = format!("Be allowed out on the water with {given}");
            p.history = format!("Growing up in {} with {given}", self.settlements[town].name);
            p.memory.clear();
            p.family = Family {
                parents: vec![parent],
                caregivers: self
                    .people
                    .iter()
                    .filter(|q| q.home == home && q.machine.is_none() && q.age >= 20)
                    .map(|q| q.id)
                    .take(2)
                    .collect(),
            };
            // A grandparent under the same roof can hear about the
            // school day even when the parent is away on shift.
            if let Some(&grandparent) = self.people[parent].family.parents.iter()
                .find(|&&g| self.people[g].home == home)
            {
                p.family.caregivers.retain(|&q| q != grandparent);
                p.family.caregivers.insert(0, grandparent);
            }
            // The parent comes first among those who look after them.
            p.family.caregivers.retain(|&q| q != parent);
            p.family.caregivers.insert(0, parent);
            p.friend = parent;
            self.containers.push(Container {
                key: format!("resident-{id}-satchel"),
                name: format!("{}'s satchel", p.name),
                category: "backpack".into(),
                capacity: 4,
                location: None,
                owner: Some(id),
                room: None,
                pocket: None,
            });
            self.people.push(p);
            made += 1;
        }
        // Every child starts with one friend in the class.
        for k in 0..made {
            self.people[first + k].friend = first + (k + 1 + k % 2 * 2) % made;
        }
    }

    /// Cottages built for four adults already have a spare fifth bed.
    fn spare_bed(&self, home: Id) -> bool {
        let beds: usize = self.home_bed_rooms(home).map(|r| self.rooms[r].beds.len()).sum();
        let residents = self.people.iter().filter(|p| p.home == home).count();
        residents < beds.min(self.rooms[home].capacity)
    }

    /// Where one more bed fits in a home: the room and the bed's place.
    fn cot_place(&self, home: Id) -> Option<(Id, [f64; 2])> {
        let room = self.home_bed_rooms(home).last()?;
        let r = &self.rooms[room];
        let y = r.beds.first().map_or(-4., |b| b[1]);
        let reach = r.width / 2. - 1.5;
        if r.is_hut() {
            // The next place in the hut's own rows, if one is left.
            return Room::hut_beds(r.depth, 5)
                .into_iter()
                .find(|at| r.beds.iter().all(|b| b != at))
                .map(|at| (room, at));
        }
        if r.is_cottage() {
            // Beds stand in a row along the back wall from the left; one
            // more goes on the end while it stays clear of the stove's chairs.
            let x = r.beds.iter().map(|b| b[0]).fold(-r.width / 2. + 0.7, f64::max) + 2.2;
            return (x <= r.width / 2. - 4.5).then_some((room, [x, y]));
        }
        [0_f64, -2.5, 2.5, -7.5, 7.5, -5., 5.]
            .into_iter()
            .find(|&x| x.abs() <= reach && r.beds.iter().all(|b| (b[0] - x).abs() >= 2.2))
            .filter(|_| r.beds.len() < 6)
            .map(|x| (room, [x, y]))
    }

    pub fn is_child(&self, i: Id) -> bool {
        self.people.get(i).is_some_and(Person::is_child)
    }
}

impl Sim {
    pub fn school(&self) -> &School {
        &self.s.school
    }

    pub fn is_child(&self, i: Id) -> bool {
        self.s.data.is_child(i)
    }

    fn school_rooms(&self) -> Option<(Id, Id)> {
        let rooms = &self.s.data.rooms;
        Some((
            rooms.iter().position(|r| r.key == SCHOOLHOUSE)?,
            rooms.iter().position(|r| r.key == SCHOOL_YARD)?,
        ))
    }

    /// The children enrolled at the schoolhouse.
    pub fn pupils(&self) -> Vec<Id> {
        self.active_residents()
            .filter(|p| p.is_child() && p.role == ROLE)
            .map(|p| p.id)
            .collect()
    }

    /// A teacher at work in the schoolhouse right now.
    fn teacher_in(&self, school: Id) -> Option<Id> {
        self.present[school].iter().copied().find(|&j| {
            let p = &self.s.data.people[j];
            !p.is_child() && p.job == school && self.get(j).act == Work
        })
    }

    fn given(&self, i: Id) -> String {
        let name = &self.s.data.people[i].name;
        name.split(' ').next().unwrap_or(name).to_string()
    }

    /// The yard, offered to a pupil at the noon break and for a while after
    /// the last lesson.
    pub(crate) fn school_yard_offer(&self, i: Id) -> Option<(Id, i32)> {
        let p = &self.s.data.people[i];
        if !p.is_child() || p.role != ROLE || self.free_day() {
            return None;
        }
        let (_, yard) = self.school_rooms()?;
        let a = self.get(i);
        let minute = self.s.clock.now % 1440;
        if a.hunger >= 300 || self.snowed_in(i) {
            return None;
        }
        if (BELL_MINUTE - 50..BELL_MINUTE - 8).contains(&minute) && a.room != yard {
            // The yard fills before the bell.
            Some((yard, 150))
        } else if (RECESS_FROM..RECESS_UNTIL).contains(&minute) {
            // Worth more than the lesson: nobody stays in at noon.
            Some((yard, 190))
        } else if (HOME_TIME..HOME_TIME + 75).contains(&minute)
            && draw(self.s.seed, i, self.s.clock.now / 1440 + 77) % 3 != 0
        {
            Some((yard, 95 + p.social / 2))
        } else {
            None
        }
    }

    /// How long a child stays in the yard: until the bell in the morning,
    /// to the end of the break at noon, a while after the last lesson.
    pub(super) fn school_yard_minutes(&self, i: Id, to: Id) -> Option<Minute> {
        let (_, yard) = self.school_rooms()?;
        if to != yard || !self.is_child(i) || self.free_day() {
            return None;
        }
        let minute = self.s.clock.now % 1440;
        if minute < BELL_MINUTE {
            Some((BELL_MINUTE - minute).max(3))
        } else if minute < RECESS_UNTIL + 10 {
            Some((RECESS_UNTIL + 10 - minute).clamp(15, 50))
        } else {
            Some(45)
        }
    }

    /// Called when a shift at a workplace begins on `duty`.
    pub(super) fn school_lesson_begins(&mut self, i: Id, room: Id, duty: Option<Id>) {
        let Some((school, _)) = self.school_rooms() else {
            return;
        };
        if room != school || !self.is_child(i) {
            return;
        }
        let now = self.s.clock.now;
        let (day, minute) = (now / 1440, now % 1440);
        let teacher = self.teacher_in(school);
        let record = self.s.school.pupils.entry(i).or_default();
        if record.day != day || record.arrived.is_none() && record.lesson.is_none() {
            let late = record.late;
            *record = PupilDay {
                day,
                late,
                homework: record.homework.filter(|w| day <= w.day + 7),
                ..Default::default()
            };
        }
        let first = record.arrived.is_none();
        let tidying = duty.is_none_or(|k| self.s.data.duties[k].key.ends_with("tidy"));
        if !tidying {
            record.lesson = duty;
        }
        if first {
            record.arrived = Some(now);
        }
        let homework = record.homework;
        let recall = homework.filter(|work| Some(work.duty) == duty).zip(teacher);
        let name = self.given(i);
        if first && self.s.school.bell_day != Some(day) && minute < BELL_MINUTE + LATE_AFTER {
            self.s.school.bell_day = Some(day);
            if let Some(teacher) = teacher {
                let who = self.s.data.people[teacher].name.clone();
                self.log(
                    teacher,
                    SYSTEM,
                    BELL,
                    Some(i),
                    format!(
                        "{who} rang the school bell at the Schoolhouse. {name} was first through the door."
                    ),
                    Payload::School,
                    vec![],
                );
            }
        } else if first && minute >= BELL_MINUTE + LATE_AFTER && minute < RECESS_FROM {
            let by = minute - BELL_MINUTE;
            let record = self.s.school.pupils.get_mut(&i).unwrap();
            record.late += 1;
            let count = record.late;
            let full = self.s.data.people[i].name.clone();
            let lesson = duty
                .map(|k| self.s.data.duties[k].name.to_lowercase())
                .unwrap_or_else(|| "the lesson".into());
            let seen = teacher.map_or(String::new(), |t| {
                format!(" {} had already begun {lesson}.", self.given(t))
            });
            let event = self.log(
                i,
                SYSTEM,
                LATE,
                teacher,
                format!("{full} slipped into the Schoolhouse {by} minutes after the bell.{seen}"),
                Payload::School,
                vec![],
            );
            self.edit(i).mood -= 4;
            // The third late morning goes home in writing.
            if count >= 3
                && let Some(teacher) = teacher
                && let Some(&parent) = self.s.data.people[i].family.caregivers.first()
            {
                self.s.school.pupils.get_mut(&i).unwrap().late = 0;
                let who = self.s.data.people[teacher].name.clone();
                let to = self.s.data.people[parent].name.clone();
                self.log(
                    teacher,
                    SYSTEM,
                    NOTE_HOME,
                    Some(parent),
                    format!(
                        "{who} wrote a note for {name} to carry home to {to}: three late mornings."
                    ),
                    Payload::School,
                    vec![event],
                );
                self.warm(teacher, parent, 1);
            }
        }
        if (!first || recall.is_some())
            && let Some(duty) = duty
            && !self.s.data.duties[duty].key.ends_with("tidy")
            && !self.s.school.pupils[&i].hand_up
            && self.s.school.hands != Some((day, 2))
            // Leave room for a story from home. Otherwise both hands
            // usually go up before the afternoon lessons even start.
            && (recall.is_some()
                || (homework.is_none()
                    && (minute >= RECESS_UNTIL || self.s.school.hands != Some((day, 1)))
                    && draw(self.s.seed, i, now + 5) % 4 == 0))
            && let Some(&parent) = self.s.data.people[i].family.caregivers.first()
        {
            self.s.school.pupils.get_mut(&i).unwrap().hand_up = true;
            self.s.school.hands = Some(match self.s.school.hands {
                Some((d, n)) if d == day => (d, n + 1),
                _ => (day, 1),
            });
            if let Some((work, teacher)) = recall {
                self.recall_lesson(i, teacher, work);
                self.edit(i).mood += 5;
                return;
            }
            // A lesson touches what the house at home does for a living.
            let full = self.s.data.people[i].name.clone();
            let grown = self.given(parent);
            let place = self.s.data.rooms[self.s.data.people[parent].job].spoken();
            let trade = self.s.data.people[parent].role.to_lowercase();
            let a = if trade.starts_with(['a', 'e', 'i', 'o', 'u']) { "an" } else { "a" };
            let lesson = self.s.data.duties[duty].name.to_lowercase();
            let key = self.s.data.duties[duty].key.clone();
            let said = if key.ends_with("knots") {
                format!("tied the bowline one-handed, the way {grown} does it at {place}")
            } else if key.ends_with("history") {
                format!("put a hand up to say {grown} is {a} {trade} at {place}, and was asked what {a} {trade} does all day")
            } else if key.ends_with("chart") {
                format!("marked {place} on the chart first, because {grown} works there")
            } else if key.ends_with("sums") {
                format!("was set a sum about {place}, where {grown} works, and got it right")
            } else {
                format!("read the page about {a} {trade} and said it was nothing like {grown}'s day at {place}")
            };
            self.log(
                i,
                SYSTEM,
                HAND_UP,
                teacher,
                format!("During {lesson}, {full} {said}."),
                Payload::School,
                vec![],
            );
            self.edit(i).mood += 5;
        }
    }

    /// Both sides of a pair grow a little more used to each other.
    fn warm(&mut self, i: Id, j: Id, trust: i32) {
        for (a, b) in [(i, j), (j, i)] {
            let bond = self.edit(a).bonds.entry(b).or_default();
            bond.familiar += 2;
            bond.trust = (bond.trust + trust).min(40);
        }
    }

    /// The noon game and the evening at home; run with the other updates.
    pub(super) fn update_school(&mut self) {
        let now = self.s.clock.now;
        let (day, minute) = (now / 1440, now % 1440);
        if !(RECESS_FROM + 12..RECESS_UNTIL + 50).contains(&minute)
            && !(SHOW_FROM..SHOW_UNTIL).contains(&minute)
        {
            return;
        }
        let Some((_, yard)) = self.school_rooms() else {
            return;
        };
        if minute < SHOW_FROM {
            if self.s.school.recess_day == Some(day) {
                return;
            }
            let out: Vec<Id> = self.present[yard]
                .iter()
                .copied()
                .filter(|&j| self.is_child(j) && self.get(j).act == Personal)
                .collect();
            // Wait for the yard to fill; settle for three once the break is old.
            let enough = if minute < RECESS_UNTIL { 5 } else { 3 };
            if out.len() < enough {
                return;
            }
            self.s.school.recess_day = Some(day);
            let lead = out[draw(self.s.seed, day as usize, 61) as usize % out.len()];
            let rest: Vec<Id> = out.iter().copied().filter(|&j| j != lead).collect();
            let other = rest[draw(self.s.seed, day as usize, 62) as usize % rest.len()];
            let (game, told) = GAMES[draw(self.s.seed, day as usize, 63) as usize % GAMES.len()];
            let (who, whom) = (
                self.s.data.people[lead].name.clone(),
                self.s.data.people[other].name.clone(),
            );
            self.log(
                lead,
                SYSTEM,
                RECESS,
                Some(other),
                format!(
                    "At the noon break {} children had the School yard for {game}. {who} {told} {whom}.",
                    out.len()
                ),
                Payload::School,
                vec![],
            );
            for &j in &out {
                self.edit(j).mood += 6;
                self.edit(j).last_chat = now;
            }
            for (k, &a) in out.iter().enumerate() {
                for &b in &out[k + 1..] {
                    self.warm(a, b, if (a == lead && b == other) || (b == lead && a == other) { 2 } else { 0 });
                }
            }
            return;
        }
        let waiting: Vec<Id> = self
            .s
            .school
            .pupils
            .iter()
            .filter(|(_, r)| r.day == day && !r.shown && r.lesson.is_some())
            .map(|(&i, _)| i)
            .collect();
        for i in waiting {
            let p = &self.s.data.people[i];
            let a = self.get(i);
            let home = p.home;
            if self.s.data.household_room(a.room) != home || matches!(a.act, Sleep | Travel | Talk) {
                continue;
            }
            let Some(grown) = p.family.caregivers.iter().copied().find(|&g| {
                let b = self.get(g);
                b.room == a.room && !matches!(b.act, Sleep | Travel | Talk)
            }) else {
                continue;
            };
            // Not every evening: a slate comes home when there is something on it.
            let record = self.s.school.pupils.get_mut(&i).unwrap();
            record.shown = true;
            if draw(self.s.seed, i, day + 404) % 3 == 0 {
                continue;
            }
            let duty = record.lesson.unwrap();
            // Give a pupil time to tell the class. Avoid sending the same
            // story home to several families on a single evening.
            if record.homework.is_some_and(|w| day < w.day + 4)
                || self.s.school.pupils.values().any(|r| {
                    r.homework.is_some_and(|w| w.day == day && w.duty == duty)
                })
            {
                continue;
            }
            self.show_lesson(i, grown, duty);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_island_has_children_with_beds_and_grown_ups() {
        let sim = Sim::new(42, EVERYONE);
        let pupils = sim.pupils();
        assert_eq!(pupils.len(), PUPILS);
        for &i in &pupils {
            let p = &sim.s.data.people[i];
            assert!(i >= ISLAND && (6..GROWN).contains(&p.age), "{}", p.name);
            assert!(sim.s.data.bed(i).is_some(), "{} has no bed", p.name);
            let grown = p.family.caregivers[0];
            let g = &sim.s.data.people[grown];
            assert_eq!(g.home, p.home);
            assert_eq!(p.body_parent(), Some(grown));
            assert_eq!(sim.get(i).bonds[&grown].familiar, 24);
            assert_eq!(sim.get(grown).bonds[&i].familiar, 24);
            assert_eq!(p.body, g.body);
            assert_eq!(p.body_tone_source(), g.body_tone_source());
            assert!(g.age >= p.age + 20);
            for &grandparent in &g.family.parents {
                if sim.s.data.people[grandparent].home == p.home {
                    assert_eq!(p.family.caregivers[1], grandparent);
                }
            }
            assert_eq!(g.name.rsplit(' ').next(), p.name.rsplit(' ').next());
            assert!(sim.is_child(p.friend));
        }
        // The grown-up roster is the one every older fixture was written for.
        let adults = Sim::new(42, ISLAND);
        assert!(adults.pupils().is_empty());
        assert_eq!(adults.s.data.people[ISLAND - 1].name, sim.s.data.people[ISLAND - 1].name);
    }

    /// Reading aid: `cargo test -p sim_core school_week -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn school_week() {
        let mut sim = Sim::new(42, EVERYONE);
        let pupils = sim.pupils();
        let mut seen = 0;
        let mut mix = BTreeMap::new();
        for p in &sim.s.data.people {
            *mix.entry(&sim.s.data.bodies[p.body].key).or_insert(0) += 1;
        }
        println!("Roster {mix:?}");
        for &i in &pupils {
            let child = &sim.s.data.people[i];
            println!("{} parent {} line {}", child.name, sim.name(child.body_parent().unwrap()), sim.name(child.body_tone_source()));
        }
        for step in 0..(8 * 1440 / 15) {
            sim.advance(step * 15);
            for e in sim.s.events.iter().filter(|e| e.id > seen) {
                if e.system == SYSTEM || pupils.contains(&e.actor) && !matches!(e.system.as_str(), "decision" | "utility" | "activity") {
                    println!("d{} {:02}:{:02} [{}/{}] {}", e.time / 1440, e.time % 1440 / 60, e.time % 60, e.system, e.kind, e.detail);
                    for line in &e.said { println!("  {}: {}", sim.given(line.who), line.text); }
                }
            }
            seen = sim.s.events.back().map_or(seen, |e| e.id);
        }
    }

    #[test]
    fn a_school_day_has_lessons_a_noon_game_and_no_grown_up_business() {
        let mut sim = Sim::new(42, EVERYONE);
        let pupils = sim.pupils();
        let (school, yard) = sim.school_rooms().unwrap();
        let (mut in_class, mut in_yard) = (0, 0);
        let mut kinds: BTreeSet<String> = BTreeSet::new();
        let grown_up = ["romance", "family", "tool checkout", "range", "cups", "economy"];
        for minute in (0..3 * 1440).step_by(5) {
            sim.advance(minute);
            for e in sim.s.events.iter().rev().take(400) {
                if e.system == SYSTEM {
                    kinds.insert(e.kind.clone());
                }
                if pupils.contains(&e.actor) {
                    assert!(!grown_up.contains(&e.system.as_str()), "{}", e.detail);
                }
            }
            for &i in &pupils {
                let a = sim.get(i);
                if a.room == school && a.act == Work {
                    in_class += 1;
                }
                if a.room == yard && a.act == Personal {
                    in_yard += 1;
                }
                assert!(
                    !matches!(a.act, Fetch | Supply | MendBoat),
                    "{} is doing {:?}",
                    sim.s.data.people[i].name,
                    a.act
                );
            }
        }
        let found = sim.audit();
        assert!(found.is_empty(), "{:?}", found.iter().take(3).collect::<Vec<_>>());
        // A saved school day opens again with the same children in it.
        let (state, agents) = sim.snapshot();
        let mut again = Sim::restore(state, agents).expect("a school day reloads");
        assert_eq!(again.pupils(), pupils);
        again.advance(3 * 1440 + 600);
        assert!(in_class > PUPILS * 60, "pupils sat {in_class} lesson samples");
        assert!(in_yard > PUPILS, "pupils had {in_yard} yard samples");
        assert!(kinds.contains(BELL) && kinds.contains(RECESS), "{kinds:?}");
    }
}
