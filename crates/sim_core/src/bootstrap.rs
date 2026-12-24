//! Build the seeded population, personal inventories and initial clock.

use super::*;

impl Sim {
    pub fn new(seed: u64, n: usize) -> Self {
        let (state, agents) = Self::initial_state(seed, n);
        let mut sim = Self::restore(state, agents).expect("valid scenario");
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
            if q.id != i
                && (q.id == p.friend
                    || ((q.job == p.job || q.home == p.home) && q.id / ISLAND == i / ISLAND))
            {
                bonds.insert(
                    q.id,
                    Bond {
                        trust: if q.id == p.friend { p.trust } else { 3 },
                        familiar: 6,
                        owed: if q.id == p.friend && p.trust > 8 {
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
            storm_lodging: None,
            swim: None,
            angling: None,
            creel: Vec::new(),
            creel_at: 0,
            rod: Default::default(),
            last_swim_day: None,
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
            postcard: None,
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
            hunt_attempt_day: None,
            hunt_cargo: None,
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
            corrected_wind_slip: None,
            ill_until: 0,
            storm_ready: 0,
            festival: 0,
            lantern_guest: None,
            whisper: None,
            bowl: None,
            carrying: None,
            meetup: None,
            turned_back: None,
            visit_after: 0,
            counts: Default::default(),
            hungry: 0,
        }
    }

    /// Add an active resident to opening scenario records before calling
    /// [Self::restore]. The caller supplies a profile with an existing home
    /// and workplace. Their ID is allocated here and never recycled.
    pub fn append_opening_resident(
        state: &mut State,
        agents: &mut Vec<Agent>,
        mut person: Person,
    ) -> Result<Id, String> {
        let id = state.data.people.len();
        if state.clock.now != 0 || id != agents.len() || !person.is_active() {
            return Err(
                "arrivals require matching opening scenario records and an active profile".into(),
            );
        }
        person.id = id;
        let inventory = vec![ItemStack::default(); state.data.items.len()];
        let agent = Self::opening_agent(state.seed, &state.data, &person, inventory);
        state.data.people.push(person);
        agents.push(agent);
        Ok(id)
    }

    /// Keep a resident's opening record available to history without putting
    /// them into the active cast. Live departures need their own handoff rules.
    pub fn archive_opening_resident(
        state: &mut State,
        agents: &[Agent],
        id: Id,
    ) -> Result<(), String> {
        let person = state.data.people.get_mut(id).ok_or("unknown resident")?;
        if state.clock.now != 0
            || !agents
                .get(id)
                .is_some_and(|a| a.act == Wake && a.start == 0)
        {
            return Err("archiving requires an opening resident before their first turn".into());
        }
        person.inactive = true;
        Ok(())
    }

    /// Deterministic Preview fixture for following Lio after an opening roster edit.
    pub fn edit_roster_scene(state: &mut State, agents: &mut Vec<Agent>) {
        let mut newcomer = state
            .data
            .people
            .iter()
            .find(|p| p.name == "Kit Snow")
            .expect("Kit's opening profile")
            .clone();
        Self::archive_opening_resident(state, agents, newcomer.id).expect("archive Kit");
        newcomer.name = "Mina Fen".into();
        newcomer.age = 34;
        newcomer.family = Family::default();
        newcomer.history = "Moved to Reach to work in the workshop".into();
        newcomer.memory.clear();
        Self::append_opening_resident(state, agents, newcomer).expect("add Mina");
    }

    /// Scenario authors edit these records before restore builds runtime indices.
    pub fn initial_state(seed: u64, n: usize) -> (State, Vec<Agent>) {
        let mut data = Content::parse(layout::village_toml()).unwrap();
        // Both are pure functions of the seed and the parsed content.
        let (network, ground) = rayon::join(
            || geography::network::RoadNetwork::new(seed, &data.road_sites()),
            || geography::ground::Ground::new(seed, &data),
        );
        data.add_outposts(&network, &ground);
        let airstrip = Content::outpost_key(geography::landmark_forms::OLD_AIRSTRIP);
        if data.rooms.iter().any(|room| room.key == airstrip) {
            data.containers.push(Container {
                key: "reach-air-freight".into(),
                name: "Air freight pickup shelf".into(),
                category: "storage".into(),
                capacity: 3,
                location: Some(airstrip),
                owner: None,
                room: None,
                pocket: None,
            });
        }
        data.add_sea_rooms(&ground);
        data.add_households();
        assert!(n >= 15);
        if n > VILLAGE {
            data.add_civilian_households(seed, &ground);
            // Resolve the complete playable roster before truncating test
            // scenarios; names and friend IDs stay stable across roster sizes.
            data.add_households();
        }
        // Every room and wall is in place: lay the lines across open ground.
        data.survey_crossings(seed, &ground);
        data.resolve().unwrap();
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
        for id in ISLAND..n {
            let mut p = data.people[id % 15].clone();
            p.id = id;
            p.family = Family::default();
            p.name = format!("Resident {id}");
            p.friend = id - 15;
            data.people.push(p)
        }
        if n > ISLAND {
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
                refit: None,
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
                refit: None,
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
                if tool.key == "hand-sledge"
                    && data
                        .people
                        .iter()
                        .filter(|p| p.job == work && p.machine.is_none())
                        .count()
                        >= 2
                {
                    record.left = 0;
                    record.refit = Some(SledgeRefit::Loose);
                }
                // The Reach crew starts the year with a landing net due for mending.
                if tool.key == "landing-net" && data.rooms[work].key == "reach-cooperative" {
                    record.left = record.left / 2 - 1;
                }
                if tool.key == "kelp-knife" && data.rooms[work].key == "bay-kelp-shed" {
                    record.left = (record.left / 2 - 1).max(1);
                }
                // The island crew inherits a net whose mesh needs stitching.
                if tool.key == crate::workshop::ISLAND_NET && has_net_mender {
                    record.left = 20;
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
                    .position(|item| item.key == "pantry-bread")
                {
                    stock[item].count = 6;
                }
            }
            if data.containers[container].key == "bay-pantry" {
                if let Some(item) = data
                    .items
                    .iter()
                    .position(|item| item.key == "pantry-bread")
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
        if let Some(item) = data.item_id(wastewater::PART)
            && let Some(container) = data
                .containers
                .iter()
                .position(|c| c.key == wastewater::SPARES)
        {
            things.push(made(
                &data,
                item,
                Owner::Nobody,
                Place::Stored(container),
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
                refit: None,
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
                air_service: Default::default(),
                air_trips: Default::default(),
                pockets_initialized: false,
                power: Default::default(),
                thermal: Default::default(),
                wastewater: Default::default(),
                flash_floods: Default::default(),
                thanks: Default::default(),
                welcomes: Default::default(),
                whispers: Default::default(),
                kitchen: Default::default(),
                meetups: Default::default(),
                trends: Default::default(),
                ferry_launch,
                table_games: Default::default(),
                cups: Default::default(),
                target_range: Default::default(),
                field_games: Default::default(),
                clinic: Default::default(),
                transport: transport::Transport::stocked(),
                surfaces: vec![],
                road_rides: RoadRide::opening(&data),
                cart_assembly: None,
                construction: None,
                yard_shelter_demand: None,
                cart_batch: None,
                cart_freight: None,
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
                larder_lots: BTreeMap::new(),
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
                store_stack: None,
                freight_truck_unavailable: false,
                history: History::default(),
                ecology: Default::default(),
                potluck: Default::default(),
                birthdays: Default::default(),
                family_planning: Default::default(),
                family_plans: Default::default(),
                visits: Default::default(),
                inn_stays: BTreeMap::new(),
                tourists: Default::default(),
                weather_exchange_planned: false,
                returns: Default::default(),
                visit_pins: Default::default(),
                room_move_decided: Default::default(),
                bed_shortages: Default::default(),
                room_claim: None,
                settling: None,
                surge: None,
                storm_struck: None,
                surge_incidents: Default::default(),
                seasonal: Default::default(),
                lost: Default::default(),
                inquiry: Default::default(),
                boat_assists: Default::default(),
                kittiwake_posted_issue: None,
                wash_house: Default::default(),
                beds: vec![],
                assigned: BTreeMap::new(),
                events: Default::default(),
            }
            .with_initial_pockets(),
            agents,
        )
    }
}
