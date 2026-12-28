//! Build the seeded population, personal inventories and initial clock.

use super::*;
use std::sync::{Arc, Mutex, OnceLock};

/// Built before outposts and homes are placed. Those additions are excluded
/// by town_drains and Ground::survey when rebuilding from a saved world.
#[derive(Clone)]
pub(super) struct Survey {
    pub drainage: Arc<geography::Drainage>,
    pub network: Arc<geography::network::RoadNetwork>,
}

/// Compare the actual inputs to both builders. A saved island can have
/// different foundations or roads even when it has the same seed.
#[derive(PartialEq)]
struct SurveyInputs {
    seed: u64,
    drains: std::collections::BTreeSet<(i32, i32)>,
    sites: Vec<(String, geography::network::Kind, [f64; 2])>,
    ground: geography::ground::Ground,
}

impl SurveyInputs {
    fn new(seed: u64, data: &Content) -> Self {
        Self {
            seed,
            drains: geography::drainage::town_drains(data),
            sites: data.road_sites(),
            ground: geography::ground::Ground::survey(seed, data),
        }
    }
}

impl Survey {
    pub fn new(seed: u64, data: &Content) -> Self {
        // Save verification and subsequent loads usually revisit the live
        // island. Never hold the lock while surveying a different one.
        static LAST: Mutex<Option<(SurveyInputs, Survey)>> = Mutex::new(None);
        let inputs = SurveyInputs::new(seed, data);
        if let Some((previous, survey)) = LAST.lock().unwrap().as_ref()
            && previous == &inputs
        {
            return survey.clone();
        }
        let survey = Self::build(&inputs);
        *LAST.lock().unwrap() = Some((inputs, survey.clone()));
        survey
    }

    fn build(inputs: &SurveyInputs) -> Self {
        let seed = inputs.seed;
        let drainage = geography::Drainage::survey(seed, &inputs.drains);
        let network = geography::network::RoadNetwork::new(
            seed,
            &inputs.sites,
            &drainage,
            &inputs.ground,
        );
        Self {
            drainage: Arc::new(drainage),
            network: Arc::new(network),
        }
    }
}

/// Shared geography and the three possible starting layouts for one seed.
/// Only fresh starts use this template. Restores can have edited terrain inputs.
struct Island {
    seed: u64,
    base: Content,
    village: OnceLock<Content>,
    expanded: OnceLock<Content>,
    school: OnceLock<Content>,
    survey: Survey,
    ground: geography::ground::Ground,
}

impl Island {
    fn build(seed: u64) -> Self {
        let mut data = Content::parse(layout::village_toml()).unwrap();
        let (survey, ground) = rayon::join(
            || Survey::new(seed, &data),
            || geography::ground::Ground::new(seed, &data),
        );
        data.add_outposts(&survey.network, &ground);
        data.add_sea_rooms(&ground);
        Self {
            seed,
            base: data,
            village: OnceLock::new(),
            expanded: OnceLock::new(),
            school: OnceLock::new(),
            survey,
            ground,
        }
    }

    fn layout(&self, n: usize) -> &Content {
        assert!(n >= 15);
        // Crossings depend on walls and commutes. Survey the complete roster
        // before truncation so names, friends and paths stay stable in scenarios.
        let slot = if n == EVERYONE {
            &self.school
        } else if n > VILLAGE {
            &self.expanded
        } else {
            &self.village
        };
        slot.get_or_init(|| {
            let mut data = self.base.clone();
            data.add_households();
            if n > VILLAGE {
                data.add_civilian_households(self.seed, &self.ground, &self.survey.drainage);
                if n == EVERYONE {
                    data.add_pupils(self.seed);
                }
                data.add_households();
            }
            data.survey_crossings(&self.survey.drainage, &self.ground);
            data.resolve().unwrap();
            data
        })
    }

    fn for_seed(seed: u64) -> Arc<Self> {
        // Parallel scenarios often start the same island together. Keep only
        // the last two seeds and release the lock before surveying either.
        type Entry = Arc<OnceLock<Arc<Island>>>;
        static RECENT: Mutex<Vec<(u64, Entry)>> = Mutex::new(Vec::new());
        let entry = {
            let mut recent = RECENT.lock().unwrap();
            let entry = match recent.iter().position(|(key, _)| *key == seed) {
                Some(i) => recent.remove(i).1,
                None => Entry::default(),
            };
            recent.insert(0, (seed, entry.clone()));
            recent.truncate(2);
            entry
        };
        // A worker can be helping the very survey it would wait for.
        if rayon::current_thread_index().is_some() && entry.get().is_none() {
            return Arc::new(Self::build(seed));
        }
        entry.get_or_init(|| Arc::new(Self::build(seed))).clone()
    }
}

impl Sim {
    pub fn new(seed: u64, n: usize) -> Self {
        let (state, agents, survey) = Self::build_island(seed, n);
        let mut sim = Self::restore_with_survey(state, agents, Some(survey)).expect("valid scenario");
        sim.open_coop_greenhouse();
        sim.open_home_gardens();
        sim
    }

    pub(super) fn opening_agent(
        seed: u64,
        data: &Content,
        p: &Person,
        inventory: Vec<ItemStack>,
    ) -> Agent {
        let i = p.id;
        let end = if p.machine.is_some() {
            1 + draw(seed, i, 0) % 60
        } else {
            360 + draw(seed, i, 0) % 101
        };
        let mut bonds = BTreeMap::new();
        for q in data.active_residents() {
            // Pupils have IDs beyond the adult roster even when they
            // share a kitchen with their parents and grandparents.
            let family = p.family.parents.contains(&q.id) || q.family.parents.contains(&i);
            let carer = p.family.caregivers.contains(&q.id) || q.family.caregivers.contains(&i);
            if q.id != i
                && (family || carer || q.id == p.friend
                    || ((q.job == p.job || q.home == p.home) && q.id / ISLAND == i / ISLAND))
            {
                bonds.insert(
                    q.id,
                    Bond {
                        // Something still held against the friend (`lives`)
                        // is where the two of them start from.
                        trust: if q.id == p.friend && lives::holds_it_against(p) {
                            -3
                        } else if q.id == p.friend {
                            p.trust
                        } else if family || carer {
                            12
                        } else {
                            3
                        },
                        familiar: if family || carer { 24 } else { 6 },
                        owed: if q.id == p.friend && p.trust > 8 && !lives::holds_it_against(p) {
                            1
                        } else {
                            0
                        },
                        ..Default::default()
                    },
                );
            }
        }
        // A resident arrives knowing something: the trade they were
        // written with is the family they have spent hours at, and the
        // liking they were written with is the hobby they came with.
        let leisure = p.likes.trim();
        let hobby = if leisure.is_empty() {
            None
        } else {
            data.leisure(leisure)
        };
        let mut practice = [0; SKILLS];
        let mut efficacy = [0; SKILLS];
        let mut interest = [0; SKILLS];
        let trade = p.skill.trim();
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
        let room = data.bed_location(i).map_or(p.home, |(room, _)| room);
        Agent {
            freshness: crate::home_rooms::full_freshness(),
            retry_hygiene: 0,
            woke: 0,
            angling: None,
            creel: Vec::new(),
            creel_at: 0,
            rod: Default::default(),
            open_umbrella: None,
            road_patch: None,
            crowd_wait: None,
            tool_lesson: ToolLesson::default(),
            workshop_task: None,
            repair_ask: None,
            repair_job: None,
            harbor_account: None,
            intention: None,
            interruptions: 0,
            agenda: vec![],
            agenda_since: 0,
            // Wages build the opening purse while households use their initial stores.
            money: 0,
            pay_accrued: 0,
            neighbourly_call: None,
            icon_battery: Default::default(),
            practice,
            efficacy,
            interest,
            idle: [0; SKILLS],
            known: {
                let mut known: Vec<Id> = p
                    .specialties
                    .iter()
                    .filter_map(|key| data.specialty_id(key))
                    .collect();
                known.sort();
                known.dedup();
                known
            },
            lessons: BTreeMap::new(),
            request: None,
            hobby,
            session: None,
            pastime_today: (0, 0),
            duty: None,
            smokehouse_intake: None,
            trial: None,
            reconsider: 0,
            boat: None,
            boat_catch: Vec::new(),
            errand: None,
            errands: BTreeMap::new(),
            chore_run: None,
            task: None,
            lacks: None,
            chores: BTreeMap::new(),
            keepsakes: BTreeMap::new(),
            keepsake_from: BTreeMap::new(),
            tidings: Vec::new(),
            retry_meal: BTreeMap::new(),
            inventory,
            seat: None,
            counter_wait: None,
            packed: None,
            plate: None,
            learned_favorite: None,
            berry_rye_recipe: None,
            meal_appreciation: Default::default(),
            partner: None,
            started_talk: false,
            room,
            act: Wake,
            start: 0,
            end,
            target: room,
            crossing: None,
            activity_reason: None,
            family_care: None,
            last_exercise_day: None,
            ridge_runs: 0,
            ridge_date: None,
            wildwatch_day: None,
            wildlife_tip: None,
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
            weighed: Vec::new(),
            decided: 0,
            gave_way: None,
            cause: 0,
            carried: Default::default(),
            order: None,
            last_chat: 0,
            heard: 0,
            wind_slip: 0,
            bulletin_event: 0,
            ill_until: 0,
            storm_ready: 0,
            storm_call: None,
            festival: 0,
            lantern_guest: None,
            bowl: None,
            carrying: None,
            meetup: None,
            confidence: None,
            turned_back: None,
            visit_after: 0,
            counts: Default::default(),
            hungry: 0,
        }
    }


    /// Scenario authors edit these records before restore builds runtime indices.
    pub fn initial_state(seed: u64, n: usize) -> (State, Vec<Agent>) {
        let (state, agents, _) = Self::build_island(seed, n);
        (state, agents)
    }

    fn build_island(seed: u64, n: usize) -> (State, Vec<Agent>, Survey) {
        let island = Island::for_seed(seed);
        let mut data = island.layout(n).clone();
        let survey = island.survey.clone();
        data.people.truncate(n);
        let container_count = data.containers.len();
        // Reduced rosters must omit bags whose owners were left out.
        data.containers
            .retain(|container| container.owner.is_none_or(|owner| owner < n));
        for p in &mut data.people {
            // Reduced test rosters can omit relatives from the playable cast.
            if p.family.parents.iter().any(|&parent| parent >= n) {
                p.family.parents.clear();
            }
            p.family.caregivers.retain(|&caregiver| caregiver < n);
        }
        let partial_expansion = (VILLAGE + 1..ISLAND).contains(&n);
        if partial_expansion {
            let (original, added) = data.people.split_at_mut(VILLAGE);
            for p in added {
                if p.friend >= n {
                    p.friend = original
                        .iter()
                        .find(|known| known.machine.is_none() && known.job == p.job)
                        .expect("each added trade has an authored resident")
                        .id;
                }
            }
        }
        if partial_expansion || data.containers.len() != container_count {
            data.resolve().unwrap();
        }
        if n >= VILLAGE {
            for i in 0..data.objects.len() {
                if data.objects[i].key == BEER_HALL {
                    continue;
                }
                let town = data.district(data.objects[i].room);
                data.objects[i].slots = data.settlements[town].full_slots;
            }
        }
        let synthetic = if n == EVERYONE { ISLAND..ISLAND } else { ISLAND..n };
        for id in synthetic {
            let mut p = data.people[id % 15].clone();
            p.id = id;
            p.family = Family::default();
            p.name = format!("Resident {id}");
            p.friend = id - 15;
            data.people.push(p)
        }
        if n > ISLAND && n != EVERYONE {
            for r in &mut data.rooms {
                r.capacity = n
            }
            for o in &mut data.objects {
                if o.key != BEER_HALL {
                    o.slots = n;
                }
            }
        }
        let mut agents = vec![];
        let mut personal_tools: Vec<(Id, Id)> = vec![];
        for (i, p) in data.people.iter().enumerate() {
            assert_eq!(p.id, i);
            let inventory = vec![ItemStack::default(); data.items.len()];
            let carried_capacity = data
                .containers
                .iter()
                .filter(|container| container.owner == Some(i))
                .map(|container| container.capacity)
                .sum::<usize>();
            if carried_capacity > 0 {
                if let Some(item) = data.items.iter().position(|item| item.key == "field-kit") {
                    if draw(seed, i, 12) % 4 == 0 {
                        personal_tools.push((item, i));
                    }
                }
            }
            agents.push(Self::opening_agent(seed, &data, p, inventory));
        }
        let mut container_inventory =
            vec![vec![ItemStack::default(); data.items.len()]; data.containers.len()];
        // The boats lie at their moorings.
        let mut things: Vec<ThingRecord> = data
            .things
            .iter()
            .enumerate()
            .map(|(n, p)| ThingRecord {
                serial: n as u32,
                kind: p.kind,
                name: p.name.clone(),
                left: data.thing_kinds[p.kind].durability,
                defects: vec![],
                place: Place::Room(p.at),
                user: None,
                item: None,
                owner: Owner::Nobody,
                loan: None,
                handler: None,
                garment_mended: false,
            })
            .collect();
        let implement = data.implement_kind();
        let made =
            |data: &Content, item: Id, owner: Owner, place: Place, serial: usize| ThingRecord {
                serial: serial as u32,
                kind: implement,
                name: data.items[item].name.clone(),
                left: data.items[item].uses as i32,
                defects: vec![],
                place,
                user: None,
                item: Some(item),
                owner,
                loan: None,
                handler: None,
                garment_mended: false,
            };
        // The tool a piece of work is done with hangs in the room that work is
        // done in: content pairs the two, a tool naming the room it is a tool
        // for and a cabinet naming the room it stands in. One tool hangs in one
        // cabinet, the room's tool cabinet where it has one, because a tool
        // wears out when its last use is spent and a room that makes tools
        // makes them one at a time.
        let has_net_mender = data
            .people
            .iter()
            .any(|p| data.rooms[p.job].key == crate::workshop::NET_SHED && p.machine.is_none());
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
                let mut record = made(
                    &data,
                    item,
                    Owner::Workplace(work),
                    Place::Stored(cabinet),
                    things.len(),
                );
                if tool.key == "kelp-knife" && data.rooms[work].key == "bay-kelp-shed" {
                    record.left = (record.left / 2 - 1).max(1);
                }
                // Both crews inherit a torn net. The landing net stays usable
                // while the Reach crew arranges a patch for the cod net.
                if ((tool.key == crate::workshop::ISLAND_NET && has_net_mender)
                    || (tool.key == "cod-net" && data.rooms[work].key == "reach-cooperative"))
                    && let Some(at) = crate::workshop::torn_at(tool)
                {
                    record.left = at;
                }
                things.push(record);
            }
        }
        if let Some(item) = data.item_id(power::PART)
            && let Some(container) = data.containers.iter().position(|c| c.key == power::SPARES)
        {
            things.push(made(
                &data,
                item,
                Owner::Nobody,
                Place::Stored(container),
                things.len(),
            ));
        }
        for (item, i) in personal_tools {
            let record = made(
                &data,
                item,
                Owner::Person(i),
                Place::Carried(i),
                things.len(),
            );
            things.push(record);
        }
        if let Some(item) = data.item_id("windbreak-poncho") {
            for p in data
                .people
                .iter()
                .filter(|p| matches!(p.name.as_str(), "Ada Cho" | "Joy Lim"))
            {
                things.push(made(
                    &data,
                    item,
                    Owner::Person(p.id),
                    Place::Room(p.home),
                    things.len(),
                ));
            }
        }
        if let Some(item) = data.item_id(RAINCOAT) {
            for p in data
                .people
                .iter()
                .filter(|p| matches!(p.name.as_str(), "Ada Cho" | "Joy Lim"))
            {
                things.push(made(
                    &data,
                    item,
                    Owner::Person(p.id),
                    Place::Room(p.home),
                    things.len(),
                ));
            }
        }
        if let Some(item) = data.item_id(UMBRELLA) {
            for (bag, container) in data.containers.iter().enumerate() {
                if let Some(owner) = container.owner
                    && container.room.is_none()
                    && matches!(container.category.as_str(), "bag" | "backpack")
                    && container.capacity > 0
                    && data.people[owner].machine.is_none()
                {
                    things.push(made(
                        &data,
                        item,
                        Owner::Person(owner),
                        Place::Stored(bag),
                        things.len(),
                    ));
                }
            }
        }
        Self::stock_households(&data, seed, &mut container_inventory, &mut things);
        // Older residents keep reading spectacles of their own in a pocket:
        // the ordinary personal thing that can be left on a cafe table.
        if let Some(item) = data.item_id("reading-spectacles") {
            for (i, p) in data.people.iter().enumerate() {
                if p.machine.is_none() && (50..100).contains(&p.age) {
                    let record = made(
                        &data,
                        item,
                        Owner::Person(i),
                        Place::Carried(i),
                        things.len(),
                    );
                    things.push(record);
                }
            }
        }
        for (container, stock) in container_inventory.iter_mut().enumerate() {
            if data.containers[container].key == "bay-needle-cove-twine"
                && let Some(twine) = data.item_id("tarred-twine")
            {
                stock[twine].count = 4;
            }
            if data.containers[container].key == "reach-pantry" {
                if let Some(item) = data
                    .items
                    .iter()
                    .position(|item| item.key == "pantry-fried-rice")
                {
                    stock[item].count = 6;
                }
            }
            if data.containers[container].key == "bay-pantry" {
                if let Some(item) = data
                    .items
                    .iter()
                    .position(|item| item.key == "pantry-fried-rice")
                {
                    stock[item].count = 4;
                }
            }
            // The market's starting reserve is held at the on-island depot.
            if data.containers[container].key == "bay-ferry-stores" {
                if let Some(item) = data.item_id("coarse-salt") {
                    stock[item].count = 12;
                }
            }
            // The kelp shed starts with the salt it cures with, at its reorder level.
            if data.containers[container].key == "bay-kelp-salt-bin" {
                if let Some(item) = data.item_id("coarse-salt") {
                    stock[item].count = 2;
                }
            }
        }
        if let Some((p, item)) = data
            .people
            .iter()
            .find(|p| p.name == "Joy Lim")
            .zip(data.item_id("mending-kit"))
        {
            things.push(made(
                &data,
                item,
                Owner::Person(p.id),
                Place::Room(p.home),
                things.len(),
            ));
        }
        // The ferry vessel joins the roster after every older thing, so their
        // serials stay as they were. One spare per serviceable part waits in
        // the Pier Walk locker.
        let mut ferry_launch = ferry_parts::Launch::default();
        if let Some(kind) = data
            .thing_kinds
            .iter()
            .position(|k| k.key == ferry_parts::KIND)
            && let Some(service) = data
                .rooms
                .iter()
                .position(|r| r.key == ferry_parts::SERVICE)
        {
            let serial = things.len() as u32;
            things.push(ThingRecord {
                serial,
                kind,
                name: "the Lantern Bay ferry".into(),
                left: data.thing_kinds[kind].durability,
                defects: vec![],
                place: Place::Room(service),
                user: None,
                item: None,
                owner: Owner::Workplace(service),
                loan: None,
                handler: None,
                garment_mended: false,
            });
            ferry_launch =
                ferry_parts::Launch::opening(serial, service, data.thing_kinds[kind].faults.len());
            if let Some(locker) = data
                .containers
                .iter()
                .position(|c| c.key == ferry_parts::SPARES)
            {
                for fault in &data.thing_kinds[kind].faults {
                    if let Some(item) = data.item_id(&format!("ferry-spare-{}", fault.key)) {
                        things.push(made(
                            &data,
                            item,
                            Owner::Workplace(service),
                            Place::Stored(locker),
                            things.len(),
                        ));
                    }
                }
            }
        }
        // Households where someone loves comics keep one copy at home. It joins
        // the roster after the ferry so older serials stay as they were.
        if let Some(item) = data.item_id("comic-book") {
            let homes: BTreeSet<_> = data
                .people
                .iter()
                .filter(|p| p.machine.is_none() && p.likes.trim() == "comics")
                .map(|p| p.home)
                .collect();
            for home in homes {
                things.push(made(
                    &data,
                    item,
                    Owner::Household(home),
                    Place::Room(home),
                    things.len(),
                ));
            }
        }
        // Friendships the island starts with: both sides already trust each other.
        let pairs: Vec<(Id, Id)> = agents
            .iter()
            .enumerate()
            .flat_map(|(i, a)| {
                a.bonds
                    .iter()
                    .filter(move |(j, b)| i < **j && b.trust >= 10)
                    .map(move |(&j, _)| (i, j))
            })
            .filter(|&(i, j)| agents[j].bonds.get(&i).is_some_and(|b| b.trust >= 10))
            .collect();
        for (i, j) in pairs {
            // Event 0 marks a friendship that was there before the record began.
            agents[i].bonds.get_mut(&j).unwrap().friends = Some(0);
            agents[j].bonds.get_mut(&i).unwrap().friends = Some(0);
        }
        (
            State {
                pockets_initialized: false,
                health_news: vec![],
                power: Default::default(),
                thermal: Default::default(),
                welcomes: Default::default(),
                kitchen: Default::default(),
                meetups: Default::default(),
                ferry_launch,
                table_games: Default::default(),
                cups: Default::default(),
                target_range: Default::default(),
                field_games: Default::default(),
                tugs: Default::default(),
                rings: Default::default(),
                clinic: Default::default(),
                transport: transport::Transport::stocked(),
                surfaces: vec![],
                road_rides: RoadRide::opening(&data),
                cycling: Default::default(),
                resources: data
                    .resources
                    .iter()
                    .map(|r| ResourceStock {
                        source: r.initial_kg,
                        gathered: 0,
                        stored: 0,
                    })
                    .collect(),
                container_inventory,
                version: SAVE_VERSION,
                seed,
                clock: Clock::default(),
                stock: data.supplies(n),
                reach_aged: 0,
                rover_loaded: false,
                rover_pile: 0,
                rover_pile_praised: 0,
                rover_jump: None,
                rover_deliveries: 0,
                rover_favors: Vec::new(),
                rover_meal: None,
                rover_meals: Vec::new(),
                rover_word: Default::default(),
                rover_knocks: Vec::new(),
                rover_bell: None,
                rover_dents: 0,
                rover_holes: Vec::new(),
                rover_mends: 0,
                rover_bench: None,
                rover_grounded: None,
                rover_kit: Default::default(),
                rover_finds: Default::default(),
                wiki: Default::default(),
                rover_looks: Default::default(),
                town_bots: vec![],
                rover_shift: None,
                larder_lots: BTreeMap::new(),
                snow_figures: vec![],
                cords: Default::default(),
                data,
                stats: Stats::default(),
                thing_next: things.len() as u32,
                things,
                upkeep: BTreeMap::new(),
                orders: vec![],
                freight_trips: Vec::new(),
                truck_wear: None,
                road_recovery: None,
                roadside_outcome: None,
                missed_freight: None,
                freighter: Default::default(),
                school: Default::default(),
                store_stack: None,
                freight_truck_unavailable: false,
                history: History::default(),
                ecology: Default::default(),
                birthdays: Default::default(),
                family_planning: Default::default(),
                family_plans: Default::default(),
                visits: Default::default(),
                inn_stays: BTreeMap::new(),
                treks: Default::default(),
                tidelines: Default::default(),
                wishes: Default::default(),
                legends: Default::default(),
                custom: Default::default(),
                nooks: Default::default(),
                spills: Default::default(),
                gusts: Default::default(),
                runaways: Default::default(),
                snatches: Default::default(),
                sweeps: Default::default(),
                gangways: Default::default(),
                baskets: Default::default(),
                ice: Default::default(),
                picnics: Default::default(),
                habits: Default::default(),
                passings: Default::default(),
                lifts: Default::default(),
                weather_exchange_planned: false,
                returns: Default::default(),
                visit_pins: Default::default(),
                lost: Default::default(),
                kittiwake_posted_issue: None,
                wash_house: Default::default(),
                beds: vec![],
                assigned: BTreeMap::new(),
                events: Default::default(),
            }
            .with_initial_pockets(),
            agents,
            survey,
        )
    }
}

#[test]
fn fresh_starts_keep_households_and_history_separate() {
    let mut full = Sim::new(42, EVERYONE);
    let name = full.s.data.people[0].name.clone();
    full.advance(5);
    full.s.data.people[0].name.clear();
    full.s.rover_dents = 1;

    let village = Sim::new(42, VILLAGE);
    assert_eq!(village.s.data.people.len(), VILLAGE);
    assert_eq!(village.s.data.people[0].name, name);
    assert_eq!(village.s.clock.now, 0);
    assert_eq!(village.s.rover_dents, 0);
    assert!(village.s.data.rooms.len() < full.s.data.rooms.len());
    assert_eq!(full.s.clock.now, 5);
    let again = Sim::new(42, EVERYONE);
    assert_eq!(again.s.data.people[0].name, name);
    assert_eq!(again.s.data.rooms.len(), full.s.data.rooms.len());
    assert_eq!(again.s.rover_dents, 0);
}

#[test]
fn fresh_survey_matches_reopened_island() {
    let fresh = Sim::new(42, EVERYONE);
    let (state, agents) = fresh.snapshot();
    // Build independently so this still tests the original survey against
    // one made after the extra houses and outposts have been placed.
    let inputs = SurveyInputs::new(state.seed, &state.data);
    let survey = Survey::build(&inputs);
    let reopened = Sim::restore_with_survey(state, agents, Some(survey)).unwrap();
    let a = fresh.roads();
    let b = reopened.roads();
    assert_eq!(a.routes.len(), b.routes.len());
    for (left, right) in a.routes.iter().zip(&b.routes) {
        assert_eq!(left.points, right.points, "{} to {}", left.from, left.to);
        assert_eq!(left.bridges, right.bridges);
    }
    assert!(fresh.drainage().channels().eq(reopened.drainage().channels()));
    assert!(fresh
        .drainage()
        .pools()
        .flat_map(|p| p.wet_vertices())
        .eq(reopened.drainage().pools().flat_map(|p| p.wet_vertices())));
}

#[test]
fn survey_inputs_track_the_ground_and_sites_but_ignore_resident_history() {
    let (mut state, _) = Sim::initial_state(42, VILLAGE);
    let data = &mut state.data;
    let original = SurveyInputs::new(42, data);
    data.people[0].name.clear();
    assert!(original == SurveyInputs::new(42, data));
    assert!(original != SurveyInputs::new(7, data));

    let centre = data.center(0);
    data.rooms[centre].width += 2.;
    assert!(original.ground != SurveyInputs::new(42, data).ground);
    data.rooms[centre].x += 500.;
    data.resolve().unwrap();
    let moved = SurveyInputs::new(42, data);
    assert_ne!(original.sites, moved.sites);
    assert_ne!(original.drains, moved.drains);
}
