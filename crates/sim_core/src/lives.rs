//! The pasts of the people nobody wrote by hand.
//!
//! A household added by `population` used to arrive with "Lives in Kettle
//! Reach" for a history and "Make time for carving" for an ambition, which
//! gave a neighbour nothing to ask about and nobody a reason to care. Here
//! each of them gets a short past put together from what the island
//! already holds about them: the authored worker whose trade and hours
//! they took, the house they sleep in and whether it is a wartime hut, the
//! other towns and workplaces that really exist, the people under the same
//! roof and what those people like.
//!
//! Nothing here is only words. A history is phrased so `dialogue::own_past`
//! can tell it in the first person; a memory opens with the friend's name
//! and a verb `dialogue` knows, so it is thanked for or held against them;
//! a dislike is one the island acts on (a housemate's pastime, noise,
//! crowds, gossip) or a plain irritation to grumble about; and someone who
//! learned the trade from an older hand counts that hand as their friend,
//! so the bond, its trust and the favour owed start out across two houses
//! rather than inside one.

use super::*;

/// Pastimes a neighbour can hear through a wall.
const AUDIBLE: [&str; 9] = [
    "drums", "drumming", "jazz", "fiddling", "singing", "tango", "dancing", "theater", "radio",
];
/// What the island already treats as a wish to be left in peace
/// (`home_rooms`), or to be left out of (`field_game`).
const WITHDRAWN: [&str; 4] = ["noise", "crowds", "gossip", "football"];
const IRRITATIONS: [&str; 20] = [
    "wet kindling",
    "late boats",
    "static",
    "smoke",
    "delays",
    "clutter",
    "mud",
    "damp",
    "cold soup",
    "waiting",
    "wet socks",
    "gulls at the bins",
    "mainland prices",
    "tools that come back blunt",
    "fog on washing day",
    "doors left open",
    "lukewarm tea",
    "a boat tied with a granny knot",
    "being told the forecast twice",
    "boots on the table",
];

/// A kindness from someone under the same roof. Each opens with a verb
/// `dialogue::old_memory` reads as one.
const KIND: [&str; 12] = [
    "lent a coat the first winter",
    "kept a plate warm the night the boat was late",
    "carried the stove in alone",
    "shared the last of the berry loaf",
    "found the house key in the kelp",
    "repaired the roof in a gale",
    "taught the knot that holds",
    "covered a shift and never mentioned it",
    "saved a seat at the hall all one winter",
    "brought soup up the hill through the snow",
    "fixed the window that whistled",
    "showed where the mussels are thickest",
];
/// And what is still held against them.
const GRUDGE: [&str; 9] = [
    "ate the last of the berry loaf",
    "burned the good pan",
    "lost the house key in the kelp",
    "broke the blue cup",
    "left the door open all one January night",
    "lost the lamp oil money at dice",
    "dropped the wireless down the stairs",
    "stained the one good shirt",
    "missed the boat with both tickets",
];
/// What is remembered of whoever taught them the work.
const TAUGHT: [&str; 6] = [
    "showed which lever not to touch",
    "taught the trade without once raising a voice",
    "kept the job open through a bad month",
    "praised the first piece of work that held",
    "lent tools and never counted them back",
    "covered the first mistake and kept quiet about the second",
];

/// Whether what this resident remembers of their friend is one of the
/// grudges written here. Their bond starts out sour (`bootstrap`), so it is
/// the two of them who quarrel, and who have something to make up.
pub(crate) fn holds_it_against(p: &Person) -> bool {
    GRUDGE.iter().any(|deed| p.memory.ends_with(deed))
}

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

/// Something to get done one day, by pastime. `{F}` is the friend.
fn ambition(likes: &str) -> Option<&'static str> {
    Some(match likes {
        "baking" => "bake a loaf {F} asks for twice",
        "billiards" => "beat {F} at billiards, just once",
        "birding" => "see a whiskered auklet before anyone else does",
        "calligraphy" => "letter a sign that stays up through a winter",
        "carving" => "carve a spoon straight enough to give away",
        "chess" => "beat {F} at chess, just once",
        "comics" => "finish a comic and pin it up where {F} will see it",
        "cooking" => "cook for the whole house without anyone reaching for the salt",
        "crochet" => "finish the blanket started two winters ago",
        "cycling" => "ride to {O} without getting off for the hills",
        "dancing" | "tango" => "dance a whole evening without counting",
        "drumming" | "drums" => "keep time long enough that {F} stops wincing",
        "fiddling" => "learn a tune {F} can't name",
        "fishing" => "land a cod too big for the pan",
        "flying" => "go up once with Jetty and keep breakfast down",
        "gardening" => "grow a tomato that ripens before the frost",
        "hiking" => "walk the island end to end in one go",
        "jazz" => "hear a whole band play, not a record of one",
        "knitting" => "knit a jumper with room for the tail",
        "kites" => "fly a kite in a gale and get it back",
        "mosaics" => "tile the step at home with beach glass",
        "painting" => "paint the bay on a day it holds still",
        "poetry" => "read a poem aloud and not apologise after",
        "pottery" => "throw a pot that holds water",
        "printing" => "print a paper the whole street reads",
        "puzzles" => "finish the big puzzle without a piece turning up in a boot",
        "radio" => "raise the mainland on a set built from spares",
        "rowing" => "row round the point against the tide",
        "sailing" => "sail to {O} with nobody else at the tiller",
        "sculpture" => "make something of driftwood nobody takes for firewood",
        "scrabble" => "beat {F} at scrabble, just once",
        "sewing" => "cut a coat that fits across the shoulders first time",
        "singing" => "sing in front of people without looking at the floor",
        "sketching" => "draw {F} well enough to be forgiven for it",
        "swimming" => "swim the cove in March",
        "theater" => "put on a play with a bigger audience than cast",
        "weaving" => "weave a blanket wide enough for two tails",
        _ => return None,
    })
}

impl Content {
    /// Write a past for every grown resident from `first` on. `trainers`
    /// holds, for each of them in order, the authored worker whose trade
    /// they took up.
    pub(super) fn write_lives(&mut self, seed: u64, town: Id, first_new: Id, trainers: &[Id]) {
        let towns: Vec<String> = self.settlements.iter().map(|s| s.name.clone()).collect();
        // Where people are known to work, by town.
        let mut works: Vec<Vec<Id>> = vec![vec![]; towns.len()];
        for p in &self.people[..first_new] {
            let town = self.district(p.job);
            if p.machine.is_none() && !self.rooms[p.job].private && !works[town].contains(&p.job) {
                works[town].push(p.job);
            }
        }
        let mut heard = BTreeMap::new();
        for (k, &trainer) in trainers.iter().enumerate() {
            let id = first_new + k;
            let p = &self.people[id];
            let roll = |salt: u64, n: usize| (draw(seed, id, 700 + salt) % n.max(1) as u64) as usize;
            let here = &towns[town];
            let in_here = place(here);
            let job = self.rooms[p.job].spoken();
            let house = &self.rooms[p.home];
            let surname = p.name.split(' ').nth(1).unwrap_or("");
            let heads = house.name.strip_suffix(" House") == Some(surname);
            let hut = house.is_hut();
            let teacher = &self.people[trainer];
            let t = first(&teacher.name).to_string();
            let elsewhere = &towns[(town + 1 + roll(1, towns.len() - 1)) % towns.len()];
            let other_work = works[town]
                .iter()
                .copied()
                .filter(|&w| w != p.job)
                .nth(roll(2, works[town].len().max(2) - 1))
                .map(|w| self.rooms[w].spoken());
            let role = if p.role.is_empty() { String::new() } else { format!(", now {}", article(&p.role)) };
            let age = p.age;

            let child = p.family.parents.iter().copied().find(|&q| self.people[q].home == p.home);
            let grown = self.people[first_new..]
                .iter()
                .find(|q| q.home == p.home && q.family.parents.contains(&id))
                .map(|q| q.id);
            let housemates: Vec<&str> = self.people[first_new..id]
                .iter()
                .filter(|q| q.home == p.home)
                .map(|q| q.history.as_str())
                .collect();

            // Every way this person's past could truthfully be put, with
            // how readily each comes to mind. The first three places are
            // always the trade's.
            let mut told: Vec<(u32, String)> = Vec::new();
            let learned = teacher.age >= age + 8;
            if learned {
                told.push((4, format!("Apprenticed under {t} at {job}")));
                told.push((3, format!("Learned the trade from {t}, who has not stopped correcting it")));
                told.push((3, format!("Came to {job} to help {t} for a week, some years ago")));
            } else if age >= teacher.age + 8 && age >= 50 {
                told.push((4, format!("Has worked at {job} since before {t} could see over the bench")));
                told.push((3, format!("Taught {t} the trade and has been corrected on it since")));
                told.push((0, String::new()));
            } else {
                told.push((3, format!("Started at {job} the same winter as {t}")));
                told.push((3, format!("Started at {job} the week {t} did, and has kept score since")));
                told.push((0, String::new()));
            }
            if let Some(parent) = child {
                let m = first(&self.people[parent].name);
                told.push((3, format!("Learned to walk in {m}'s boots")));
                told.push((3, format!("Left {m}'s house at eighteen and was back by the first frost")));
                told.push((2, format!("Grew up {in_here} with {m} one room away, then and now")));
            }
            if let Some(young) = grown {
                let c = first(&self.people[young].name);
                told.push((3, format!("Brought {c} up {in_here} and still sets the place")));
                told.push((3, format!("Taught {c} to swim off the slip {in_here}")));
                told.push((2, format!("Has shared a kitchen with {c} since {c} could reach the kettle")));
                told.push((2, format!("Carried {c} home from {job} on one shoulder, once")));
            }
            if heads && hut {
                told.push((6, format!("Born in the wartime hut the {surname} family never gave back")));
            } else if heads {
                told.push((3, format!("Inherited {surname} House and the leak over its door")));
                told.push((3, format!("Inherited {surname} House, a boat with no engine and an opinion about both")));
            } else if hut {
                told.push((3, "Raised in a hut built for a garrison and kept for its stove".into()));
            }
            told.push((2, format!("Moved from {elsewhere} for the work at {job}{role}")));
            told.push((2, format!("Came over from {elsewhere} on a week's trial and stayed")));
            told.push((2, format!("Left {elsewhere} after one winter too many{role}")));
            told.push((2, format!("Moved from {elsewhere} with a handcart, in two trips")));
            if age >= 27 {
                told.push((2, "Returned from three years on the mainland with one suitcase".into()));
                told.push((2, "Tried the mainland for two winters and kept hitting the doorframes".into()));
                told.push((2, "Came back from the mainland with a certificate nobody here has asked to see".into()));
                told.push((2, "Spent four years on the mainland being asked to stoop".into()));
            }
            told.push((1, "Came north on the freighter for one season and missed the boat back".into()));
            told.push((1, "Came from the mainland with a trade and no coat".into()));
            if let Some(w) = &other_work {
                told.push((3, format!("Worked at {w} until {job} was short a hand{role}")));
                told.push((2, format!("Worked nights at {w} before the days at {job}")));
            }
            told.push((2, format!("Raised {in_here} on cod and other people's advice")));
            told.push((2, format!("Grew up {in_here}, three to a bed in winter")));
            told.push((2, format!("Raised {in_here}, mostly out of doors")));
            told.push((2, format!("Born {in_here} in a winter people still measure the others against")));
            // The telling least heard on the island so far, for how readily
            // it comes; never the one a housemate already tells.
            let mut names: Vec<&str> = vec![&role, &job];
            names.extend(other_work.as_deref());
            names.extend([here.as_str(), elsewhere.as_str(), surname, t.as_str()]);
            names.extend(child.iter().chain(&grown).map(|&q| first(&self.people[q].name)));
            let chosen = pick(seed, id, 703, &mut heard, &told, &names, |n| {
                !housemates.contains(&told[n].1.as_str())
            });
            let history = told.swap_remove(chosen).1;

            // Most of those whose story is the trade count the hand they
            // share it with as their friend: a tie between two houses.
            let mut friend = p.friend;
            let workmate = chosen < 3 && roll(4, 3) != 0;
            if workmate {
                friend = trainer;
            }
            let apprentice = workmate && learned;
            let f = first(&self.people[friend].name).to_string();
            let memory = if roll(5, 20) < 3 {
                String::new()
            } else {
                let deeds: &[&str] = if apprentice {
                    &TAUGHT
                } else if roll(7, 10) < 7 {
                    &KIND
                } else {
                    &GRUDGE
                };
                let bare: Vec<(u32, String)> = deeds.iter().map(|x| (1, x.to_string())).collect();
                let n = pick(seed, id, 706, &mut heard, &bare, &[], |_| true);
                format!("{f} {}", deeds[n])
            };

            // What they cannot stand. First choice: a pastime somebody they
            // live or work with really has.
            let near: Vec<&str> = self.people
                .iter()
                .filter(|q| q.id != id && (q.home == p.home || q.id == trainer))
                .map(|q| q.likes.as_str())
                .filter(|l| AUDIBLE.contains(l) && *l != p.likes)
                .collect();
            let dislikes = match roll(8, 10) {
                0 => String::new(),
                1..=3 if !near.is_empty() => near[roll(9, near.len())].to_string(),
                1 | 2 => {
                    let heard: Vec<&str> = AUDIBLE
                        .iter()
                        .copied()
                        .filter(|l| self.hobbies.contains_key(*l) && *l != p.likes)
                        .collect();
                    heard[roll(9, heard.len())].to_string()
                }
                1..=5 => WITHDRAWN[roll(9, WITHDRAWN.len())].to_string(),
                _ => IRRITATIONS[roll(9, IRRITATIONS.len())].to_string(),
            };

            // What they mean to get done.
            let senior = teacher.age >= age + 10 && trainer != id;
            let mut wants: Vec<(u32, String)> = Vec::new();
            if let Some(hobby) = ambition(&p.likes).filter(|_| roll(10, 5) < 3) {
                // Three in five want something of their pastime.
                wants.push((1000, hobby.to_string()));
            }
            if senior {
                wants.push((3, format!("be left to run {job} the day {t} finally sits down")));
            }
            wants.push((2, "spend a whole summer {IN_O}".into()));
            wants.push((1, "see {O} once without it raining".into()));
            for plain in [
                "buy a pair of mainland boots off the freighter",
                "own a radio with all its knobs",
                "have a window that doesn't whistle",
                "get through a winter without borrowing lamp oil",
                "eat an orange that came by air",
                "replace the borrowed kettle before {F} asks for it back",
                "sleep through one whole gale",
                "get a letter from the mainland that isn't a bill",
            ] {
                wants.push((1, plain.into()));
            }
            let n = pick(seed, id, 710, &mut heard, &wants, &[job.as_str(), t.as_str()], |_| true);
            let goal = wants[n].1.replace("{F}", &f).replace("{IN_O}", &place(elsewhere)).replace("{O}", elsewhere);

            let p = &mut self.people[id];
            p.history = history;
            p.friend = friend;
            p.memory = memory;
            p.dislikes = dislikes;
            p.goal = goal;
        }
    }
}

/// One of `options`: whichever has been used least in this town so far
/// for its weight, the seed settling ties. Names are left out of the tally
/// so "Apprenticed under Finn" and "Apprenticed under Mona" count as one.
fn pick(
    seed: u64,
    id: Id,
    salt: u64,
    heard: &mut BTreeMap<String, u32>,
    options: &[(u32, String)],
    names: &[&str],
    allowed: impl Fn(usize) -> bool,
) -> usize {
    let shape = |text: &str| -> String {
        names.iter().filter(|n| !n.is_empty()).fold(text.to_string(), |s, n| s.replace(n, "_"))
    };
    let n = (0..options.len())
        .filter(|&n| options[n].0 > 0 && allowed(n))
        .min_by_key(|&n| {
            let used = heard.get(&shape(&options[n].1)).copied().unwrap_or(0);
            ((used * 1200 + 600) / options[n].0, draw(seed, id, salt + n as u64 * 7919))
        })
        .expect("something to tell");
    *heard.entry(shape(&options[n].1)).or_default() += 1;
    n
}

/// "in Kettle Reach", but "on Kittiwake Island" and "at Storm Cape Light".
fn place(town: &str) -> String {
    let word = if town.ends_with("Island") {
        "on"
    } else if town.ends_with("Light") {
        "at"
    } else {
        "in"
    };
    format!("{word} {town}")
}

fn article(noun: &str) -> String {
    let vowel = noun.chars().next().is_some_and(|c| "aeiouAEIOU".contains(c));
    format!("{} {noun}", if vowel { "an" } else { "a" })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    /// Everyone the island added has a past of their own, one they can
    /// tell in the first person, and it is not their housemate's.
    #[test]
    fn nobody_just_lives_here() {
        let sim = Sim::new(42, ISLAND);
        let d = &sim.s.data;
        let mut pasts = BTreeSet::new();
        let mut across = 0;
        let mut clash = 0;
        let mut disliking = 0;
        for p in &d.people[VILLAGE..ISLAND] {
            assert!(!p.history.starts_with("Lives in"), "{}: {}", p.name, p.history);
            let told = dialogue::own_past(&p.history);
            assert!(told.is_some(), "{} cannot tell: {}", p.name, p.history);
            assert!(!p.goal.starts_with("Make time") && !p.goal.contains('{'), "{}: {}", p.name, p.goal);
            assert!(p.goal.starts_with(|c: char| c.is_lowercase()), "{}", p.goal);
            assert!(p.dislikes != p.likes);
            pasts.insert(p.history.clone());
            let friend = &d.people[p.friend];
            assert!(friend.id != p.id && friend.machine.is_none());
            if !p.memory.is_empty() {
                let rest = p.memory.strip_prefix(first(&friend.name)).expect("a memory of the friend");
                assert!(rest.starts_with(' ') && !rest.contains("{"), "{}", p.memory);
            }
            if friend.home != p.home {
                across += 1;
                assert_eq!(friend.job, p.job, "{} and {}", p.name, friend.name);
            }
            if !p.dislikes.is_empty() {
                disliking += 1;
            }
            if d.people.iter().any(|q| q.home == p.home && q.likes == p.dislikes) {
                clash += 1;
            }
            for q in d.people[VILLAGE..ISLAND].iter().filter(|q| q.home == p.home && q.id < p.id) {
                assert!(q.history != p.history, "{} and {} tell one story", q.name, p.name);
            }
        }
        let made = ISLAND - VILLAGE;
        assert!(pasts.len() * 3 > made * 2, "{} pasts among {made}", pasts.len());
        assert!(across * 12 > made && across * 3 < made, "{across} friends in another house");
        let wishes: BTreeSet<&str> = d.people[VILLAGE..ISLAND].iter().map(|p| p.goal.as_str()).collect();
        assert!(wishes.len() > 60, "{} wishes", wishes.len());
        assert!(disliking * 10 > made * 7, "{disliking} with a dislike");
        assert!(clash * 20 > made, "{clash} cannot stand a housemate's pastime");
    }

    /// A different island has different lives.
    #[test]
    fn another_seed_tells_other_stories() {
        let (a, b) = (Sim::new(42, ISLAND), Sim::new(7, ISLAND));
        let differ = (VILLAGE..ISLAND)
            .filter(|&i| a.s.data.people[i].history != b.s.data.people[i].history)
            .count();
        assert!(differ * 2 > ISLAND - VILLAGE, "{differ} differ");
    }

    /// A reading aid: `cargo test -p sim_core lives::tests::roll_call -- --ignored --nocapture`.
    #[test]
    #[ignore = "a reading aid, not a check"]
    fn roll_call() {
        let sim = Sim::new(42, ISLAND);
        let d = &sim.s.data;
        for p in d.people[VILLAGE..ISLAND].iter().step_by(3) {
            println!(
                "{} ({}, {}) | {} | wants to {} | can't stand {} | {} | friend {}",
                p.name, p.age, p.role, p.history, p.goal, p.dislikes, p.memory, d.people[p.friend].name
            );
        }
    }
}
