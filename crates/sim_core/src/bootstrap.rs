//! Build the seeded population, personal inventories and initial clock.

use super::*;

impl Sim {
    pub fn new(seed: u64, n: usize) -> Self {
        let mut data = Content::parse(layout::village_toml()).unwrap();
        assert!(n >= 15);
        data.people.truncate(n);
        if n >= VILLAGE {
            for i in 0..data.objects.len() {
                let town = data.district(data.objects[i].room);
                data.objects[i].slots = data.settlements[town].full_slots;
            }
        }
        for id in VILLAGE..n {
            let mut p = data.people[id % 15].clone();
            p.id = id;
            p.name = format!("Resident {id}");
            p.friend = id - 15;
            data.people.push(p)
        }
        if n > VILLAGE {
            for r in &mut data.rooms {
                r.capacity = n
            }
            for o in &mut data.objects {
                o.slots = n
            }
        }
        let mut clock = Clock::default();
        let mut agents = vec![];
        for (i, p) in data.people.iter().enumerate() {
            assert_eq!(p.id, i);
            let end = if p.machine.is_some() {
                1 + draw(seed, i, 0) % 60
            } else {
                360 + draw(seed, i, 0) % 101
            };
            clock.schedule(end, i);
            let mut bonds = BTreeMap::new();
            for q in &data.people {
                if q.id != i
                    && (q.id == p.friend
                        || ((q.job == p.job || q.home == p.home) && q.id / VILLAGE == i / VILLAGE))
                {
                    bonds.insert(
                        q.id,
                        Bond {
                            trust: if q.id == p.friend { p.trust } else { 3 },
                            familiar: 6,
                            cause: 0,
                            owed: if q.id == p.friend && p.trust > 8 {
                                1
                            } else {
                                0
                            },
                        },
                    );
                }
            }
            let mut inventory = vec![0; data.items.len()];
            let carried_capacity = data
                .containers
                .iter()
                .filter(|container| container.owner == Some(i))
                .map(|container| container.capacity)
                .sum::<usize>();
            if carried_capacity > 0 {
                let mut carried = 0;
                if let Some(item) = data.items.iter().position(|item| item.key == "rain-cape") {
                    if draw(seed, i, 11) % 3 == 0 {
                        inventory[item] = 1;
                        carried += 1;
                    }
                }
                if carried < carried_capacity {
                    if let Some(item) = data.items.iter().position(|item| item.key == "field-kit") {
                        if draw(seed, i, 12) % 4 == 0 {
                            inventory[item] = 1;
                        }
                    }
                }
            }
            let item_uses = data.initial_tool_uses(&inventory);
            // A resident arrives knowing something: the trade they were
            // written with is the family they have spent hours at, and the
            // liking they were written with is the hobby they came with.
            let leisure = data.people[i].likes.trim();
            let hobby = if leisure.is_empty() {
                None
            } else {
                data.leisure(leisure)
            };
            let mut practice = [0; SKILLS];
            let mut efficacy = [0; SKILLS];
            let mut interest = [0; SKILLS];
            let trade = data.people[i].skill.trim();
            for (domain, points) in [
                data.domain_of(trade).map(|d| (d.index(), 5000)),
                hobby.map(|k| (data.hobby(k).domain_index, 2000)),
            ]
            .into_iter()
            .flatten()
            {
                practice[domain] += points;
                efficacy[domain] += 260;
                interest[domain] += 500;
            }
            agents.push(Agent {
                practice,
                efficacy,
                interest,
                idle: [0; SKILLS],
                known: {
                    let mut known: Vec<Id> = data.people[i]
                        .specialties
                        .iter()
                        .filter_map(|key| data.specialty_id(key))
                        .collect();
                    known.sort();
                    known.dedup();
                    known
                },
                lessons: BTreeMap::new(),
                hobby,
                retry_meal: BTreeMap::new(),
                inventory,
                item_uses,
                seat: None,
                partner: None,
                room: p.home,
                act: Wake,
                start: 0,
                end,
                target: p.home,
                plan: None,
                hunger: if p.machine.is_some() { 0 } else { 230 },
                fatigue: 0,
                strain: 0,
                cold: 0,
                mood: 0,
                emotion: 0,
                bonds,
                belief: None,
                memories: VecDeque::from([(0, p.history.clone()), (0, p.memory.clone())]),
                observations: Default::default(),
                scores: String::new(),
                cause: 0,
                last_chat: 0,
                counts: Default::default(),
                hungry: 0,
            })
        }
        let inventory = vec![0; data.resources.len()];
        let mut container_inventory = vec![vec![0; data.items.len()]; data.containers.len()];
        // The tool a piece of work is done with hangs in the room that work is
        // done in: content pairs the two, a tool naming the room it is a tool
        // for and a cabinet naming the room it stands in. One tool hangs in one
        // cabinet, the room's tool cabinet where it has one, because a tool
        // wears out when its last use is spent and a room that makes tools
        // makes them one at a time.
        for (item, tool) in data.items.iter().enumerate() {
            if tool.category != "tool" {
                continue;
            }
            let Some(work) = tool.work_room else { continue };
            let in_room = |tool_cabinet: bool| {
                (0..data.containers.len()).find(|&container| {
                    let cabinet = &data.containers[container];
                    cabinet.category == "storage"
                        && cabinet.room == Some(work)
                        && cabinet.name.contains("tool") == tool_cabinet
                })
            };
            if let Some(cabinet) = in_room(true).or_else(|| in_room(false)) {
                container_inventory[cabinet][item] = 1;
            }
        }
        for (container, stock) in container_inventory.iter_mut().enumerate() {
            if data.containers[container].key == "reach-pantry" {
                if let Some(item) = data
                    .items
                    .iter()
                    .position(|item| item.key == "pantry-bread")
                {
                    stock[item] = 6;
                }
            }
            if data.containers[container].key == "bay-pantry" {
                if let Some(item) = data
                    .items
                    .iter()
                    .position(|item| item.key == "pantry-bread")
                {
                    stock[item] = 4;
                }
            }
        }
        let container_uses = container_inventory
            .iter()
            .map(|stock| data.initial_tool_uses(stock))
            .collect();
        Self::restore(
            State {
                surfaces: vec![],
                field: vec![0; data.resources.len()],
                inventory,
                container_inventory,
                container_uses,
                version: 2,
                seed,
                clock,
                stock: data.supplies(n),
                data,
                stats: Stats::default(),
                events: Default::default(),

                day: 0,
            },
            agents,
        )
        .expect("valid scenario")
    }
}
