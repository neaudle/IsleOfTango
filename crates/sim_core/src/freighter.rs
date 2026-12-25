//! The mainland freighter: the island's rice and tinned luncheon meat.
//!
//! Tango grows potatoes, lands fish and cuts kelp, but its rice and its
//! tinned meat come over the water. Both are cooked on the electric ring and
//! the rice cooker, so those dishes burn no stove wood. A freighter calls once a week and the
//! shops of every settlement are filled from it; between calls the shelves
//! only go down, by what households buy and cook. The boat does not come
//! alongside in a gale: it stands off and tries again each morning, and a
//! week that runs long is a week the shops can run out of rice.
//!
//! The call is told once, in the name of a hand at the Lantern Bay depot.
//! Shop to shop cartage is not walked: the goods are on every shop shelf the
//! morning the boat is unloaded.

use super::*;

pub(crate) const RICE: &str = "rice";
pub(crate) const TINNED: &str = "luncheon-meat";
pub const SYSTEM: &str = "imports";
pub const LANDED: &str = "landed";
pub const STOOD_OFF: &str = "stood off";
/// Days between calls, and the day of the first one.
const EVERY: u64 = 7;
const FIRST: u64 = 3;
/// The morning wind the freighter will not come alongside in, km/h.
const WIND_KMH: u64 = 56;
/// What a shop shelf is filled up to at a call, per household it serves, and
/// the most any one shelf is given.
const RICE_PER_HOME: usize = 3;
const TINS_PER_HOME: usize = 2;
const RICE_MOST: usize = 24;
const TINS_MOST: usize = 16;

/// Where the freighter is in its round.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Freighter {
    /// The day it is next expected; zero before the first day is counted.
    #[serde(default)]
    pub due: u64,
    /// Mornings it has stood off since it was due.
    #[serde(default)]
    pub waited: u32,
    /// Calls made so far.
    #[serde(default)]
    pub calls: u32,
}

impl Sim {
    /// The freighter's round, as the inspector and tests read it.
    pub fn freighter(&self) -> &Freighter {
        &self.s.freighter
    }

    /// Someone at the depot to check the boat in: a depot hand, or failing
    /// that anyone who lives in the depot's settlement.
    fn freighter_hand(&self) -> Option<Id> {
        let data = &self.s.data;
        let depot = data.rooms.iter().position(|r| r.key == "bay-ferry")?;
        let town = data.district(depot);
        let mut folk = self
            .active_residents()
            .filter(|p| p.machine.is_none() && data.district(p.home) == town);
        let hand = self
            .active_residents()
            .find(|p| p.machine.is_none() && p.job == depot)
            .map(|p| p.id);
        hand.or_else(|| folk.next().map(|p| p.id))
    }

    /// Run at each dawn rollover with the day that is starting.
    pub(super) fn freighter_day(&mut self, day: u64) {
        let (Some(rice), Some(tinned)) = (
            self.s.data.item_id(RICE),
            self.s.data.item_id(TINNED),
        ) else {
            return;
        };
        if self.s.freighter.due == 0 {
            self.s.freighter.due = FIRST;
        }
        if day < self.s.freighter.due {
            return;
        }
        let Some(hand) = self.freighter_hand() else {
            return;
        };
        let wind = self.weather_at(day * 1440 + 9 * 60).wind_kmh;
        if wind >= WIND_KMH {
            let first = self.s.freighter.waited == 0;
            self.s.freighter.waited += 1;
            if first {
                let name = self.s.data.people[hand].name.clone();
                self.log(
                    hand,
                    SYSTEM,
                    STOOD_OFF,
                    None,
                    format!(
                        "{name} watched the mainland freighter stand off Lantern Bay in a {wind} km/h wind. The shops will wait for their rice and tinned meat."
                    ),
                    Payload::Item {
                        item: rice,
                        container: None,
                        quantity: 0,
                        used: false,
                    },
                    vec![],
                );
            }
            return;
        }
        // One shelf per settlement: the shop its households buy from.
        let shops: Vec<(Id, Id)> = (0..self.s.data.index.towns.len())
            .filter_map(|town| {
                let room = self.s.data.objects[self.s.data.index.towns[town].backup].room;
                Some((town, self.shelf(room)?))
            })
            .collect();
        let (mut sacks, mut tins) = (0, 0);
        for (town, shelf) in shops {
            let mut homes: Vec<Id> = self
                .active_residents()
                .filter(|p| p.machine.is_none() && self.s.data.district(p.home) == town)
                .map(|p| p.home)
                .collect();
            homes.sort_unstable();
            homes.dedup();
            for (item, per, most, landed) in [
                (rice, RICE_PER_HOME, RICE_MOST, &mut sacks),
                (tinned, TINS_PER_HOME, TINS_MOST, &mut tins),
            ] {
                let want = (homes.len() * per).clamp(2, most);
                let have = self.s.container_inventory[shelf][item].count;
                let put = want
                    .saturating_sub(have)
                    .min(self.container_room_for(shelf, Some(item)));
                self.s.container_inventory[shelf][item].count += put;
                *landed += put;
            }
        }
        let late = self.s.freighter.waited;
        self.s.freighter.waited = 0;
        self.s.freighter.calls += 1;
        self.s.freighter.due = day + EVERY;
        let name = self.s.data.people[hand].name.clone();
        let when = match late {
            0 => String::new(),
            1 => ", a day late".to_string(),
            n => format!(", {n} days late"),
        };
        self.log(
            hand,
            SYSTEM,
            LANDED,
            None,
            format!(
                "{name} checked the mainland freighter in at Lantern Bay{when}: {sacks} sacks of rice and {tins} cases of tinned luncheon meat went out to the island's shops."
            ),
            Payload::Item {
                item: rice,
                container: None,
                quantity: sacks,
                used: false,
            },
            vec![],
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reading aid: three weeks of calls, shop shelves, what homes can cook
    /// and what was cooked, bought and eaten.
    #[test]
    #[ignore = "reading aid, two minutes: three weeks of freighter calls and kitchens"]
    fn larders() {
        let mut sim = Sim::new(42, crate::ISLAND);
        let mut seen = 0;
        let mut cooks: BTreeMap<String, usize> = BTreeMap::new();
        let mut ate: BTreeMap<String, usize> = BTreeMap::new();
        let mut pots: BTreeMap<String, usize> = BTreeMap::new();
        let mut bought: BTreeMap<String, usize> = BTreeMap::new();
        let mut samples = vec![];
        for hour in 1..=21 * 24 {
            sim.advance(hour * 60);
            for e in sim.s.events.iter().filter(|e| e.id > seen) {
                if e.system == SYSTEM {
                    println!("day {} {}", e.time / 1440, e.detail);
                }
                if e.system == "chore" {
                    if let Some(c) = sim.s.data.chores.iter().find(|c| c.kind == "cook" && e.detail.contains(&c.line)) {
                        *cooks.entry(c.key.clone()).or_default() += 1;
                        if samples.len() < 6 && (c.key.contains("rice") || c.key.contains("stew")) {
                            samples.push(format!("[{} {}] {}", e.system, e.kind, e.detail));
                        }
                    }
                }
                if let Payload::Item { item, quantity, .. } = e.payload {
                    let name = sim.s.data.items[item].name.clone();
                    match (e.system.as_str(), e.kind.as_str()) {
                        ("items", "ate") => *ate.entry(name).or_default() += 1,
                        ("kitchen", "pot on") => *pots.entry(name).or_default() += 1,
                        ("items", "bought") => *bought.entry(name).or_default() += quantity.max(1),
                        _ => {}
                    }
                }
            }
            seen = sim.s.events.iter().map(|e| e.id).max().unwrap_or(seen);
            if hour % 24 == 0 && (hour / 24) % 3 == 0 {
                let d = &sim.s.data;
                let line: Vec<String> = (0..d.index.towns.len())
                    .filter_map(|t| {
                        let room = d.objects[d.index.towns[t].backup].room;
                        let s = sim.shelf(room)?;
                        Some(format!(
                            "{} r{} t{}",
                            d.rooms[room].key,
                            sim.s.container_inventory[s][d.item_id(RICE).unwrap()].count,
                            sim.s.container_inventory[s][d.item_id(TINNED).unwrap()].count
                        ))
                    })
                    .collect();
                println!("day {} shelves: {}", hour / 24, line.join(" | "));
                let mut homes: Vec<Id> = sim.active_residents().map(|p| p.home).collect();
                homes.sort_unstable();
                homes.dedup();
                let can: Vec<String> = d
                    .chores
                    .iter()
                    .filter(|c| c.kind == "cook")
                    .map(|c| {
                        format!(
                            "{} {}",
                            c.key,
                            homes.iter().filter(|&&h| sim.can_supply(h, c)).count()
                        )
                    })
                    .collect();
                let have: Vec<String> = ["smoked-fish", "dried-kelp", "berry-preserve", "potato-flour", "coarse-salt", RICE, TINNED, "stove-wood"]
                    .iter()
                    .map(|key| {
                        let k = d.item_id(key).unwrap();
                        format!("{key} {}", homes.iter().map(|&h| sim.stores_of(h, k)).sum::<usize>())
                    })
                    .collect();
                println!("  homes {} can: {} | larders: {}", homes.len(), can.join(", "), have.join(", "));
            }
        }
        println!("cooks {cooks:?}");
        println!("pots {pots:?}");
        println!("ate {ate:?}");
        println!("bought {bought:?}");
        for s in samples {
            println!("{s}");
        }
    }

    /// The boat calls within its first fortnight, fills shop shelves that
    /// households then buy down, and somebody cooks with what it brought.
    #[test]
    fn the_freighter_fills_the_shops_and_homes_cook_from_it() {
        let mut sim = Sim::new(42, crate::ISLAND);
        let rice = sim.s.data.item_id(RICE).unwrap();
        let (mut seen, mut landed, mut cooked) = (0, 0, 0);
        for hour in 1..=12 * 24 {
            sim.advance(hour * 60);
            for e in sim.s.events.iter().filter(|e| e.id > seen) {
                if e.system == SYSTEM && e.kind == LANDED {
                    println!("{}", e.detail);
                    landed += 1;
                }
                if e.detail.contains("fried the rice")
                    || e.detail.contains("rice cooker")
                    || e.detail.contains("let the stew bubble")
                {
                    cooked += 1;
                }
            }
            seen = sim.s.events.iter().map(|e| e.id).max().unwrap_or(seen);
        }
        assert!(sim.freighter().calls >= 1, "no call in twelve days");
        assert_eq!(landed, sim.freighter().calls);
        assert!(cooked > 0, "nobody cooked with rice or tinned meat");
        let on_shelves: usize = (0..sim.s.data.rooms.len())
            .filter_map(|room| sim.shelf(room))
            .map(|shelf| sim.s.container_inventory[shelf][rice].count)
            .sum();
        println!("calls {landed}, rice and tinned dishes cooked {cooked}, rice on shelves {on_shelves}");
        assert!(on_shelves > 0);
    }
}
