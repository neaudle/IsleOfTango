pub const VILLAGE: usize = 74;
mod access;
mod layout;
mod walk;
pub use access::Entry;
use layout::Index;
pub use walk::{Leg, Waypoint};
pub type Minute = u64;
pub type Id = usize;
pub fn draw(seed: u64, id: Id, t: Minute) -> u64 {
    let mut x = seed ^ (id as u64).wrapping_mul(0x9e3779b97f4a7c15) ^ t.rotate_left(23);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    x ^ (x >> 31)
}
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
#[derive(Default, Clone, Serialize, Deserialize, Debug)]
pub struct Clock {
    pub now: Minute,
    pub queue: BTreeSet<(Minute, Id)>,
}
impl Clock {
    pub fn schedule(&mut self, time: Minute, id: Id) {
        assert!(time > self.now && self.queue.insert((time, id)))
    }
    pub fn next_batch(&mut self, end: Minute) -> Vec<Id> {
        assert!(end >= self.now);
        let mut due = vec![];
        if let Some(&(t, _)) = self.queue.first().filter(|x| x.0 <= end) {
            self.now = t;
            while self.queue.first().is_some_and(|x| x.0 == t) {
                due.push(self.queue.pop_first().unwrap().1)
            }
        } else {
            self.now = end
        }
        due
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Payload {
    Item {
        item: Id,
        container: Option<Id>,
        quantity: usize,
        used: bool,
    },
    Harvest {
        site: Id,
        kg: usize,
        #[serde(default)]
        destination: Option<Id>,
        #[serde(default)]
        tool: Option<Id>,
        #[serde(default)]
        uses_remaining: Option<usize>,
        #[serde(default)]
        tool_container: Option<Id>,
    },
    Craft {
        recipe: Id,
        inputs: Vec<(Id, usize)>,
        item: Id,
        container: Id,
    },
    Activity {
        act: Act,
        object: Option<Id>,
    },
    Decision(Plan),
    Service {
        closed: bool,
        confidence: i32,
    },
    Exchange {
        intent: String,
        trust_delta: [i32; 2],
    },
    Failure,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Event {
    pub payload: Payload,
    pub id: u64,
    pub time: Minute,
    pub actor: Id,
    pub room: Id,
    pub peer: Option<Id>,
    pub kind: String,
    pub detail: String,
    pub parents: Vec<u64>,
    pub system: String,
}
#[test]
fn order() {
    let mut c = Clock::default();
    c.schedule(5, 3);
    c.schedule(5, 1);
    assert_eq!(c.next_batch(10), [1, 3]);
    assert_eq!(draw(1, 2, 3), draw(1, 2, 3));
}
use bevy_ecs::prelude::*;
use rayon::prelude::*;
macro_rules! record {($name:ident {$($(#[$attr:meta])* $field:ident:$ty:ty),*})=>{
#[derive(Clone,Debug,Serialize,Deserialize)]
pub struct $name {$($(#[$attr])* pub $field:$ty),*}
}}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Portal {
    #[serde(rename = "ferry")]
    Ferry,
    #[serde(rename = "stairs")]
    Stairs,
    #[serde(rename = "door")]
    Door,
    #[serde(rename = "path")]
    Path,
}
record!(FerryService {
    capacity: usize,
    max_wind_kmh: u64,
    fog_delay_minutes: u64
});
record!(Room {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    beds: Vec<[f64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ferry: Option<FerryService>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    entry: Option<Entry>,
    #[serde(default)]
    door_x: f64,
    key: String,
    town: String,
    outdoor: bool,
    width: f64,
    depth: f64,
    building: String,
    private: bool,
    portal: Portal,
    name: String,
    x: f64,
    y: f64,
    z: f64,
    parent: Id,
    capacity: usize,
    temperature: i32,
    restricted: Option<bool>
});
record!(Body {
    name: String,
    ideal: i32,
    sleep: u64
});
// Room-local table centers used by saves predating explicit furniture.
fn legacy_tables() -> Vec<[f64; 2]> {
    vec![[-6., -4.], [6., -4.], [-6., 6.]]
}
record!(Object {
    #[serde(default="legacy_tables")]
    tables:Vec<[f64;2]>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    meals:Vec<String>,
    #[serde(skip)]
    resolved_meals:Vec<Id>,
    key: String,
    location: String,
    supply: usize,
    #[serde(skip)]
    room: Id,
    name: String,
    slots: usize,
    minutes: u64
});
impl Object {
    /// Six chairs per table. Synthetic benchmark seats can exceed the physical layout.
    pub fn chair(&self, slot: usize) -> Option<[f64; 2]> {
        if slot >= self.slots {
            return None;
        }
        let [x, y] = *self.tables.get(slot / 6)?;
        Some([
            x + ((slot % 3) as f64 - 1.) * 1.7,
            y + if slot % 6 < 3 { -1.35 } else { 1.35 },
        ])
    }
}
// Optional machine embodiment is separate from personal identity and social state.
record!(Machine {platform:String,onboard_compute:u64,interfaces:Vec<String>});
record!(Person {
    machine:Option<Machine>,
    id: Id,
    name: String,
    age: u32,
    home: Id,
    job: Id,
    role: String,
    skill: String,
    likes: String,
    dislikes: String,
    task: String,
    goal: String,
    history: String,
    memory: String,
    body: Id,
    social: i32,
    duty: i32,
    community: i32,
    friend: Id,
    trust: i32
});
record!(Landmark {
    name: String,
    x: f64,
    y: f64,
    z: f64
});
record!(Item {
    key: String,
    name: String,
    category: String,
    stack: usize,
    hunger: i32,
    #[serde(default)]
    workplace: Option<String>,
    #[serde(default)]
    uses: usize,
    #[serde(default)]
    harvest_bonus: usize,
    #[serde(skip)]
    work_room: Option<Id>
});
record!(Container {
    key: String,
    name: String,
    category: String,
    capacity: usize,
    #[serde(default)]
    location: Option<String>,
    #[serde(default)]
    owner: Option<Id>,
    #[serde(skip)]
    room: Option<Id>
});
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResourceOrigin {
    #[default]
    Natural,
    Manufactured,
}
record!(Resource {
    #[serde(default)]
    origin: ResourceOrigin,
    #[serde(default)]
    key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    destination: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    storage_capacity: Option<usize>,
    #[serde(default)]
    daily_use: usize,
    #[serde(skip)]
    destination_room: Option<Id>,
    #[serde(skip)]
    service: Option<Id>,
    name: String,
    site: Id,
    work: Id,
    kg: usize,
    limit: usize,
    renew: usize,
    take: usize,
    edible: bool
});
record!(RecipeInput {
    resource: String,
    kg: usize,
    #[serde(skip)]
    resource_id: Id
});
record!(Recipe {
    key: String,
    workplace: String,
    inputs: Vec<RecipeInput>,
    output: String,
    container: String,
    #[serde(skip)]
    work_room: Id,
    #[serde(skip)]
    output_item: Id,
    #[serde(skip)]
    output_container: Id
});
record!(Climate {
    winter_c: i32,
    summer_c: i32,
    wind_min: u64,
    wind_max: u64
});
record!(Weather {
    celsius: i32,
    wind_kmh: u64,
    fog: bool
});
record!(Settlement {
    key: String,
    name: String,
    origin_x: f64,
    center: String,
    gather: String,
    visit: String,
    primary: String,
    backup: String,
    full_slots: usize
});
record!(Content{#[serde(default)] items:Vec<Item>,#[serde(default)] containers:Vec<Container>,#[serde(default)] recipes:Vec<Recipe>,settlements:Vec<Settlement>,#[serde(skip)] index:Index,climate:Climate,population:u32,port:String,shore_x:f64,span_m:f64,landmarks:Vec<Landmark>,resources:Vec<Resource>,year:i32,latitude:f64,longitude:f64,region:String,version:u32,island:String,rooms:Vec<Room>,people:Vec<Person>,bodies:Vec<Body>,objects:Vec<Object>});
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum Act {
    Service,
    Wake,
    Travel,
    Sleep,
    Eat,
    Work,
    Rest,
    Personal,
    Talk,
    Assist,
    Wait,
}
use Act::*;
record!(Plan{act:Act,to:Id,peer:Option<Id>,score:i32});
record!(Belief {
    district: usize,
    day: u64,
    closed: bool,
    source: Id,
    confidence: i32,
    evidence: u64,
    time: u64
});
record!(Bond {
    trust: i32,
    familiar: u32,
    cause: u64,
    owed: i32
});
#[derive(Clone, Debug, Component, Serialize, Deserialize)]
pub struct Agent {
    #[serde(default)]
    pub inventory: Vec<usize>,
    #[serde(default)]
    pub item_uses: Vec<usize>,
    pub seat: Option<usize>,
    pub partner: Option<Id>,
    pub room: Id,
    pub act: Act,
    pub start: u64,
    pub end: u64,
    pub target: Id,
    pub plan: Option<Plan>,
    pub hunger: i32,
    pub fatigue: i32,
    pub strain: i32,
    pub cold: i32,
    pub mood: i32,
    pub emotion: i32,
    pub bonds: BTreeMap<Id, Bond>,
    pub belief: Option<Belief>,
    pub memories: VecDeque<(u64, String)>,
    pub observations: VecDeque<u64>,
    pub scores: String,
    pub cause: u64,
    pub last_chat: u64,
    pub counts: BTreeMap<Act, u64>,
    pub hungry: u64,
}
#[derive(Clone, Default, Debug, Serialize, Deserialize)]
pub struct Stats {
    #[serde(default)]
    pub item_taken: u64,
    #[serde(default)]
    pub item_used: u64,
    pub crossings: u64,
    #[serde(default)]
    pub harvested: Vec<usize>,
    #[serde(default)]
    pub crafted: u64,
    pub events: u64,
    pub decisions: u64,
    pub completed: u64,
    pub failed: u64,
    pub social: u64,
    pub changes: u64,
    pub transfers: u64,
    pub reroutes: u64,
    pub interrupted: u64,
    pub declined: u64,
    #[serde(default)]
    pub help_outcomes: u64,
    #[serde(default)]
    pub help_declined: u64,
    pub example: Option<String>,
}
record!(State{#[serde(default)] inventory:Vec<usize>,#[serde(default)] container_inventory:Vec<Vec<usize>>,#[serde(default)] container_uses:Vec<Vec<usize>>,version:u32,seed:u64,clock:Clock,data:Content,stats:Stats,events:VecDeque<Event>,stock:Vec<usize>,day:u64});
pub struct Sim {
    pub s: State,
    world: World,
    ids: Vec<Entity>,
    pub present: Vec<BTreeSet<Id>>,
    pub reserved: Vec<usize>,
    ferry_reserved: Vec<usize>,
    pub seats: Vec<usize>,
    pub parallel: bool,
    pub eval_ns: u128,
    pub commit_ns: u128,
}
impl Sim {
    pub fn new(seed: u64, n: usize) -> Self {
        let mut data: Content =
            Content::parse(include_str!("../../../content/village.toml")).unwrap();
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
            let item_uses = data
                .items
                .iter()
                .enumerate()
                .map(|(item, definition)| {
                    if inventory[item] > 0 && definition.category == "tool" {
                        definition.uses
                    } else {
                        0
                    }
                })
                .collect();
            agents.push(Agent {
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
            .map(|stock| {
                stock
                    .iter()
                    .enumerate()
                    .map(|(item, &count)| {
                        if count > 0 && data.items[item].category == "tool" {
                            data.items[item].uses
                        } else {
                            0
                        }
                    })
                    .collect()
            })
            .collect();
        Self::restore(
            State {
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
    pub fn restore(mut s: State, mut agents: Vec<Agent>) -> Result<Self, String> {
        s.data.resolve()?;
        if s.stats.harvested.is_empty() {
            s.stats.harvested = vec![0; s.data.resources.len()];
        } else if s.stats.harvested.len() != s.data.resources.len() {
            return Err("incompatible resource harvest statistics".into());
        }
        for agent in &mut agents {
            if agent.inventory.is_empty() {
                agent.inventory = vec![0; s.data.items.len()];
            } else if agent.inventory.len() != s.data.items.len() {
                return Err("incompatible carried inventory".into());
            }
            if agent.item_uses.is_empty() {
                agent.item_uses = agent
                    .inventory
                    .iter()
                    .enumerate()
                    .map(|(item, &count)| {
                        if count > 0 && s.data.items[item].category == "tool" {
                            s.data.items[item].uses
                        } else {
                            0
                        }
                    })
                    .collect();
            } else if agent.item_uses.len() != s.data.items.len() {
                return Err("incompatible carried tool condition".into());
            }
        }
        if s.inventory.is_empty() {
            s.inventory = vec![0; s.data.resources.len()];
        }
        if s.container_inventory.is_empty() {
            s.container_inventory = vec![vec![0; s.data.items.len()]; s.data.containers.len()];
        }
        if s.container_inventory.len() != s.data.containers.len()
            || s.container_inventory
                .iter()
                .any(|stock| stock.len() != s.data.items.len())
        {
            return Err("incompatible container inventory".into());
        }
        if s.container_uses.is_empty() {
            s.container_uses = s
                .container_inventory
                .iter()
                .map(|stock| {
                    stock
                        .iter()
                        .enumerate()
                        .map(|(item, &count)| {
                            if count > 0 && s.data.items[item].category == "tool" {
                                s.data.items[item].uses
                            } else {
                                0
                            }
                        })
                        .collect()
                })
                .collect();
        }
        if s.container_uses.len() != s.data.containers.len()
            || s.container_uses
                .iter()
                .any(|uses| uses.len() != s.data.items.len())
        {
            return Err("incompatible container tool condition".into());
        }
        if s.version != 2
            || s.stock.len() != s.data.objects.len()
            || s.inventory.len() != s.data.resources.len()
            || agents.len() != s.data.people.len()
        {
            return Err("incompatible state".into());
        }
        for (container, stock) in s.container_inventory.iter().enumerate() {
            let uses = &s.container_uses[container];
            if stock.iter().sum::<usize>() > s.data.containers[container].capacity {
                return Err("container capacity exceeded".into());
            }
            if stock.iter().enumerate().any(|(item, &count)| {
                (s.data.items[item].category == "tool" && count > 1)
                    || (s.data.items[item].category != "tool" && uses[item] != 0)
                    || uses[item] > s.data.items[item].uses
                    || (count == 0 && uses[item] != 0)
            }) {
                return Err("invalid container inventory or tool condition".into());
            }
        }
        for (_i, agent) in agents.iter().enumerate() {
            if agent.item_uses.len() != s.data.items.len()
                || agent.item_uses.iter().enumerate().any(|(item, &uses)| {
                    (s.data.items[item].category != "tool" && uses != 0)
                        || uses > s.data.items[item].uses
                        || (agent.inventory[item] == 0 && uses != 0)
                })
            {
                return Err("invalid carried tool condition".into());
            }
            if agent.inventory.iter().enumerate().any(|(item, &count)| {
                (s.data.items[item].category == "tool" && count > 1)
                    || (s.data.items[item].category != "tool" && count > s.data.items[item].stack)
            }) {
                return Err("carried inventory exceeds capacity or item limit".into());
            }
        }
        let valid = |id: Id, room: Id, act: Act| {
            room < s.data.rooms.len()
                && (act != Eat
                    || s.data.index.counters[room].is_some()
                    || room == s.data.people[id].home)
        };
        for (id, a) in agents.iter().enumerate() {
            if !valid(id, a.room, a.act)
                || a.target >= s.data.rooms.len()
                || !s.data.can_enter(id, a.room)
                || !s.data.can_enter(id, a.target)
                || (a.act == Travel && !s.data.adjacent(a.room, a.target))
                || a.plan
                    .as_ref()
                    .is_some_and(|p| s.data.route_for(id, a.room, p.to).is_none())
                || a.plan.as_ref().is_some_and(|p| !valid(id, p.to, p.act))
                || a.belief
                    .as_ref()
                    .is_some_and(|b| b.district >= s.data.settlements.len())
            {
                return Err("invalid activity or belief reference".into());
            }
        }
        let mut world = World::new();
        let mut ids = vec![];
        let mut present = vec![BTreeSet::new(); s.data.rooms.len()];
        let mut reserved = vec![0; present.len()];
        let mut ferry_reserved = vec![0; present.len()];
        let mut seats = vec![0; s.data.objects.len()];
        let mut occupied = BTreeSet::new();
        for (i, mut a) in agents.into_iter().enumerate() {
            present[a.room].insert(i);
            if a.act == Travel {
                reserved[a.target] += 1;
                if let Some(ferry) = s.data.ferry_between(a.room, a.target) {
                    ferry_reserved[ferry] += 1;
                    if ferry_reserved[ferry] > s.data.ferry_capacity(ferry) {
                        return Err("ferry capacity exceeded".into());
                    }
                }
            }
            if a.act == Eat && s.data.index.counters[a.room].is_some() {
                let k = s.data.counter(a.room);
                // Legacy saves displayed diners by resident order.
                let slot = *a.seat.get_or_insert(seats[k]);
                if slot >= s.data.objects[k].slots || !occupied.insert((k, slot)) {
                    return Err("duplicate or invalid meal seat".into());
                }
                seats[k] += 1
            } else if a.seat.is_some() {
                return Err("seat outside meal".into());
            }
            ids.push(world.spawn(a).id())
        }
        let sim = Self {
            s,
            world,
            ids,
            present,
            reserved,
            ferry_reserved,
            seats,
            parallel: false,
            eval_ns: 0,
            commit_ns: 0,
        };
        sim.check();
        Ok(sim)
    }
    pub fn get(&self, i: Id) -> &Agent {
        self.world.get(self.ids[i]).unwrap()
    }
    pub fn container_item_count(&self, container: Id, item: Id) -> Option<usize> {
        self.s
            .container_inventory
            .get(container)?
            .get(item)
            .copied()
    }
    pub fn carried_capacity(&self, i: Id) -> usize {
        self.s
            .data
            .containers
            .iter()
            .filter(|container| {
                container.owner == Some(i)
                    && matches!(container.category.as_str(), "backpack" | "bag")
            })
            .map(|container| container.capacity)
            .sum()
    }
    fn personal_item_count(&self, i: Id) -> usize {
        self.get(i)
            .inventory
            .iter()
            .enumerate()
            .filter(|(item, _)| self.s.data.items[*item].category != "tool")
            .map(|(_, count)| count)
            .sum()
    }
    pub fn take_item_from_container(&mut self, i: Id, item: Id, container: Id) -> bool {
        if item >= self.s.data.items.len() || container >= self.s.data.containers.len() {
            return false;
        }
        let container_data = match self.s.data.containers.get(container) {
            Some(container) => container,
            None => return false,
        };
        let accessible = match container_data.category.as_str() {
            "storage" => {
                container_data.room == Some(self.get(i).room)
                    && self.s.data.can_enter(i, self.get(i).room)
            }
            "backpack" | "bag" => container_data.owner == Some(i),
            _ => false,
        };
        let is_tool = self.s.data.items[item].category == "tool";
        if !accessible
            || (!is_tool && self.personal_item_count(i) >= self.carried_capacity(i))
            || self.get(i).inventory[item] >= self.s.data.items[item].stack
            || self.s.container_inventory[container][item] == 0
        {
            return false;
        }
        let uses = if is_tool {
            self.s.container_uses[container][item]
        } else {
            0
        };
        self.s.container_inventory[container][item] -= 1;
        self.edit(i).inventory[item] += 1;
        if is_tool {
            self.s.container_uses[container][item] = 0;
            self.edit(i).item_uses[item] = uses;
        }
        self.s.stats.item_taken += 1;
        self.log(
            i,
            "items",
            "take",
            None,
            format!(
                "{}: taken {}",
                self.s.data.containers[container].name, self.s.data.items[item].name
            ),
            vec![],
        );
        self.s.events.back_mut().unwrap().payload = Payload::Item {
            item,
            container: Some(container),
            quantity: 1,
            used: false,
        };
        true
    }
    pub fn place_item(&mut self, i: Id, item: Id, container: Id) -> bool {
        if item >= self.s.data.items.len() || container >= self.s.data.containers.len() {
            return false;
        }
        let container_data = match self.s.data.containers.get(container) {
            Some(container) => container,
            None => return false,
        };
        let stored = match container_data.category.as_str() {
            "storage" => container_data.room == Some(self.get(i).room),
            "backpack" | "bag" => container_data.owner == Some(i),
            _ => false,
        };
        if !stored || self.get(i).inventory.get(item).copied().unwrap_or_default() == 0 {
            return false;
        }
        let container_capacity = container_data.capacity;
        let container_name = container_data.name.clone();
        let item_name = self.s.data.items[item].name.clone();
        let is_tool = self.s.data.items[item].category == "tool";
        let total: usize = self.s.container_inventory[container].iter().sum();
        if total >= container_capacity
            || (is_tool && self.s.container_inventory[container][item] > 0)
        {
            return false;
        }
        let uses = if is_tool {
            self.get(i).item_uses[item]
        } else {
            0
        };
        self.s.container_inventory[container][item] += 1;
        self.edit(i).inventory[item] -= 1;
        if is_tool {
            self.edit(i).item_uses[item] = 0;
            self.s.container_uses[container][item] = uses;
        }
        self.s.stats.item_taken += 1;
        self.log(
            i,
            "items",
            "place",
            None,
            format!("{container_name}: placed {item_name}"),
            vec![],
        );
        self.s.events.back_mut().unwrap().payload = Payload::Item {
            item,
            container: Some(container),
            quantity: 1,
            used: false,
        };
        true
    }
    pub fn use_item(&mut self, i: Id, item: Id) -> bool {
        if i >= self.ids.len() {
            return false;
        }
        let Some(definition) = self.s.data.items.get(item) else {
            return false;
        };
        if definition.category != "meal" || self.get(i).inventory[item] == 0 {
            return false;
        }
        let name = definition.name.clone();
        let hunger = definition.hunger;
        {
            let mut agent = self.edit(i);
            agent.inventory[item] -= 1;
            agent.hunger = agent.hunger.saturating_sub(hunger).max(0);
        }
        self.s.stats.item_used += 1;
        self.log(i, "items", "use", None, format!("consumed {name}"), vec![]);
        self.s.events.back_mut().unwrap().payload = Payload::Item {
            item,
            container: None,
            quantity: 1,
            used: true,
        };
        true
    }
    fn edit(&mut self, i: Id) -> Mut<'_, Agent> {
        self.world.get_mut(self.ids[i]).unwrap()
    }
    pub fn snapshot(&self) -> (State, Vec<Agent>) {
        (
            self.s.clone(),
            (0..self.ids.len()).map(|i| self.get(i).clone()).collect(),
        )
    }
    pub fn check(&self) {
        assert_eq!(self.ids.len(), self.s.data.people.len());
        assert_eq!(self.s.inventory.len(), self.s.data.resources.len());
        assert_eq!(self.s.stats.harvested.len(), self.s.data.resources.len());
        assert!(
            (-90.0..=90.0).contains(&self.s.data.latitude)
                && (-180.0..=180.0).contains(&self.s.data.longitude)
        );
        let mut occupied = BTreeSet::new();
        let mut seats = vec![0; self.s.data.objects.len()];
        let mut reserved = vec![0; self.present.len()];
        let mut ferry_reserved = vec![0; self.present.len()];
        for i in 0..self.ids.len() {
            let a = self.get(i);
            let p = &self.s.data.people[i];
            assert_eq!(a.inventory.len(), self.s.data.items.len());
            assert_eq!(a.item_uses.len(), self.s.data.items.len());
            for (item, &count) in a.inventory.iter().enumerate() {
                let definition = &self.s.data.items[item];
                assert!(count <= definition.stack);
                assert!(a.item_uses[item] <= definition.uses);
                assert!(definition.category == "tool" || a.item_uses[item] == 0);
                assert!(count > 0 || a.item_uses[item] == 0);
            }
            assert!(self.s.data.can_enter(i, a.room) && self.s.data.can_enter(i, a.target));
            if a.act == Travel {
                reserved[a.target] += 1;
                if let Some(ferry) = self.s.data.ferry_between(a.room, a.target) {
                    ferry_reserved[ferry] += 1;
                    assert!(ferry_reserved[ferry] <= self.s.data.ferry_capacity(ferry));
                }
                assert!(
                    self.s.data.rooms[a.room].parent == a.target
                        || self.s.data.rooms[a.target].parent == a.room
                )
            }
            if a.act == Eat && self.s.data.index.counters[a.room].is_some() {
                let k = self.s.data.counter(a.room);
                let slot = a.seat.unwrap();
                assert!(slot < self.s.data.objects[k].slots && occupied.insert((k, slot)));
                seats[k] += 1
            }
            if p.machine.is_some() {
                assert!(a.hunger == 0 && !matches!(a.act, Eat | Sleep))
            }
            if a.act == Work {
                assert_eq!(a.room, p.job)
            }
            if a.act == Sleep {
                assert_eq!(a.room, p.home)
            }
        }
        assert_eq!(reserved, self.reserved);
        assert_eq!(ferry_reserved, self.ferry_reserved);
        assert_eq!(seats, self.seats);
        assert_eq!(self.s.clock.queue.len(), self.ids.len());
        assert_eq!(
            self.present.iter().map(|x| x.len()).sum::<usize>(),
            self.ids.len()
        );
        for (j, r) in self.s.data.rooms.iter().enumerate() {
            assert!(r.width > 0.0 && r.depth > 0.0);
            assert!(r.x.is_finite() && r.y.is_finite() && r.z.is_finite());
            assert!(self.present[j].len() + self.reserved[j] <= r.capacity)
        }
        for (j, o) in self.s.data.objects.iter().enumerate() {
            assert!(self.seats[j] <= o.slots)
        }
        assert_eq!(
            self.s.container_inventory.len(),
            self.s.data.containers.len()
        );
        for (container, stock) in self.s.container_inventory.iter().enumerate() {
            assert_eq!(stock.len(), self.s.data.items.len());
            assert!(stock.iter().sum::<usize>() <= self.s.data.containers[container].capacity);
            assert_eq!(
                self.s.container_uses[container].len(),
                self.s.data.items.len()
            );
            for (item, &count) in stock.iter().enumerate() {
                let definition = &self.s.data.items[item];
                let uses = self.s.container_uses[container][item];
                assert!(definition.category != "tool" || count <= 1);
                assert!(uses <= definition.uses);
                assert!(definition.category == "tool" || uses == 0);
                assert!(count > 0 || uses == 0);
            }
        }
        for (j, r) in self.s.data.resources.iter().enumerate() {
            assert!(
                r.storage_capacity
                    .is_none_or(|capacity| self.s.inventory[j] <= capacity)
            );
        }
        for i in 0..self.ids.len() {
            let a = self.get(i);
            assert!(
                self.present[a.room].contains(&i)
                    && a.start <= self.s.clock.now
                    && a.end > self.s.clock.now
                    && self.s.clock.queue.contains(&(a.end, i))
            );
            assert!(
                a.hunger >= 0 && a.fatigue >= 0 && a.strain >= 0 && a.memories.len() <= 32,
                "invalid state for resident {i}: hunger {}, fatigue {}, strain {}, memories {}",
                a.hunger,
                a.fatigue,
                a.strain,
                a.memories.len()
            );

            if a.act == Eat {
                assert!(
                    self.s.data.index.counters[a.room].is_some()
                        || a.room == self.s.data.people[i].home
                )
            } else {
                assert!(a.seat.is_none())
            }
        }
    }
    fn log(
        &mut self,
        i: Id,
        system: &str,
        kind: &str,
        peer: Option<Id>,
        detail: String,
        mut parents: Vec<u64>,
    ) -> u64 {
        let room = self.get(i).room;
        let cause = self.get(i).cause;
        let act = self.get(i).act;
        let payload = if kind == "complete" {
            Payload::Activity {
                act,
                object: (act == Eat)
                    .then(|| self.s.data.index.counters[room])
                    .flatten(),
            }
        } else {
            Payload::Failure
        };
        if cause > 0 && !parents.contains(&cause) {
            parents.push(cause)
        }
        let s = &mut self.s;
        s.stats.events += 1;
        let id = s.stats.events;
        s.events.push_back(Event {
            payload,
            id,
            time: s.clock.now,
            actor: i,
            room,
            peer,
            kind: kind.into(),
            system: system.into(),
            detail,
            parents,
        });
        if s.events.len() > 4096 {
            s.events.pop_front();
        }
        self.edit(i).cause = id;
        id
    }
    fn start(&mut self, i: Id, act: Act, target: Id, d: u64) {
        let now = self.s.clock.now;
        self.s.clock.schedule(now + d, i);
        let mut a = self.edit(i);
        a.partner = None;
        a.start = now;
        a.end = now + d;
        a.act = act;
        a.target = target;
    }
    fn finish(&mut self, i: Id) {
        let a = self.get(i);
        let (act, old, to, d) = (a.act, a.room, a.target, (a.end - a.start) as i32);
        assert_eq!(a.end, self.s.clock.now);
        if act == Travel {
            self.reserved[to] -= 1;
            if let Some(ferry) = self.s.data.ferry_between(old, to) {
                self.ferry_reserved[ferry] -= 1;
            }
            assert!(self.present[old].remove(&i) && self.present[to].insert(i))
        }
        if act == Eat && self.s.data.index.counters[old].is_some() {
            self.seats[self.s.data.counter(old)] -= 1;
            self.edit(i).seat = None;
        }
        let p = &self.s.data.people[i];
        let machine = p.machine.is_some();
        let temp = self.temperature(to);
        let ideal = self.s.data.bodies[p.body].ideal;
        if act != Wake {
            self.s.stats.completed += 1;
        }
        let eat_update = if act == Eat {
            if let Some(counter) = self.s.data.index.counters[old] {
                let object = &self.s.data.objects[counter];
                if let Some(&item) = (!object.resolved_meals.is_empty()).then(|| {
                    let choice = draw(self.s.seed, i, self.s.clock.now) as usize
                        % object.resolved_meals.len();
                    &object.resolved_meals[choice]
                }) {
                    let hunger = self.s.data.items[item].hunger;
                    let stack = self.s.data.items[item].stack;
                    let add = self.get(i).inventory[item] < stack;
                    Some((Some(item), hunger, add))
                } else {
                    Some((None, i32::MAX, false))
                }
            } else {
                let item = self
                    .get(i)
                    .inventory
                    .iter()
                    .enumerate()
                    .find(|(_, count)| **count > 0)
                    .filter(|(item, _)| self.s.data.items[*item].category == "meal")
                    .map(|(item, _)| item);
                item.map(|item| (Some(item), self.s.data.items[item].hunger, false))
                    .or(Some((None, i32::MAX, false)))
            }
        } else {
            None
        };
        if let Some((item, _, add)) = eat_update {
            if let Some(_) = item {
                if add {
                    self.s.stats.item_taken += 1;
                } else {
                    self.s.stats.item_used += 1;
                }
            }
        }
        {
            let mut a = self.edit(i);
            a.room = to;
            *a.counts.entry(act).or_default() += 1;
            if act != Wake {
                if !machine {
                    a.hunger += if act == Sleep { d / 3 } else { d };
                }
                a.fatigue += d;
                a.cold = (temp - ideal).abs();
                a.strain = (a.strain
                    + match act {
                        Work | Travel | Assist => d,
                        Rest | Service | Sleep => -3 * d,
                        _ => -d / 2,
                    })
                .max(0);
                if let Some((item, hunger, add)) = eat_update {
                    if let Some(item) = item {
                        a.hunger = if add {
                            a.hunger.saturating_sub(hunger).max(0)
                        } else {
                            a.inventory[item] -= 1;
                            a.hunger.saturating_sub(hunger).max(0)
                        };
                        if add {
                            a.inventory[item] += 1;
                        }
                    } else {
                        a.hunger = 0;
                    }
                }
                if matches!(act, Sleep | Service) {
                    a.fatigue = 0
                }
                if a.hunger > 430 {
                    a.hungry += 1
                }
                a.mood = (a.mood * 9 + a.emotion * 3) / 10;
                a.emotion /= 2;
            }
        }
        self.log(i, "activity", "complete", None, format!("{act:?}"), vec![]);
        if self.s.data.district(old) != self.s.data.district(to) {
            self.s.stats.crossings += 1;
        }
        if act == Work {
            if !self.craft_at(i, to) {
                self.harvest(i, to)
            }
        }
        if self.s.data.primary(to) && act == Travel {
            self.observe(i)
        }
    }
    fn choose(&self, i: Id) -> (Plan, String) {
        let a = self.get(i);
        let p = &self.s.data.people[i];
        let now = self.s.clock.now;
        let hour = now % 1440 / 60;
        let noise = (draw(self.s.seed, i, now) % 45) as i32;
        let local = self.s.data.district(a.room);
        let towns = &self.s.data.index.towns;
        let town = &towns[local];
        let home = self.s.data.district(p.home);
        let avoid = a.belief.as_ref().is_some_and(|b| {
            b.district == local && b.day == now / 1440 && b.closed && b.confidence >= 40
        });
        let preferred = if avoid || noise < 12 {
            town.backup
        } else {
            town.primary
        };
        let local_population = self.s.data.index.diners[local];
        let meal_reserve = local_population / 2;
        let service = if preferred == town.primary
            && self.s.stock[town.primary] <= meal_reserve
            && self.s.stock[town.backup] > self.s.stock[town.primary]
        {
            town.backup
        } else if preferred == town.backup
            && self.s.stock[town.backup] <= meal_reserve
            && self.s.stock[town.primary] > self.s.stock[town.backup]
        {
            town.primary
        } else {
            preferred
        };
        let mut options = vec![];
        let mut add = |act, to, score, peer| {
            options.push(Plan {
                act,
                to,
                score: score - if a.room == to { 0 } else { 6 },
                peer,
            })
        };
        if p.machine.is_none() {
            add(
                Sleep,
                p.home,
                if a.fatigue > 1030 || !(6..22).contains(&hour) && a.fatigue > 650 {
                    350
                } else {
                    a.fatigue / 12
                },
                None,
            );
            if a.hunger > 250
                && a.inventory
                    .iter()
                    .enumerate()
                    .any(|(item, &count)| count > 0 && self.s.data.items[item].category == "meal")
            {
                add(Eat, p.home, a.hunger / 2 + 220, None);
            }
            add(
                Eat,
                self.s.data.objects[service].room,
                a.hunger / 2 + if a.hunger > 360 { 250 } else { 0 },
                None,
            );
        } else {
            add(
                Service,
                p.home,
                if a.fatigue >= 1100 || a.strain > 500 {
                    400
                } else {
                    a.fatigue / 15
                },
                None,
            );
        }
        let work = (if (p.machine.is_some() && (hour + i as u64) % 8 < 4)
            || (8..17).contains(&hour) && now / 1440 % 7 < 5
        {
            90 + p.duty / 3
        } else {
            -30
        }) + self.work_supply_adjustment(p.job);
        add(Work, p.job, work, None);
        add(Rest, p.home, a.strain / 4 + a.cold + a.fatigue / 23, None);
        add(
            Personal,
            if self.ids.len() >= VILLAGE
                && p.machine.is_none()
                && local == home
                && now / 1440 % 7 >= 5
                && (9..16).contains(&hour)
                && noise >= 39
                && a.hunger < 175
            {
                towns[town.visit].gather
            } else if noise + p.social > 62 {
                town.gather
            } else {
                p.home
            },
            45 + noise + a.mood,
            None,
        );
        if let Some((j, score)) = self.contact(i) {
            add(Talk, a.room, score, Some(j))
        }
        let best = options.iter().max_by_key(|o| o.score).unwrap().clone();
        let trace = format!(
            "hunger {} fatigue {} strain {} duty {} mood {} noise {} avoid cafe {} supplies {}/{} | {:?}",
            a.hunger,
            a.fatigue,
            a.strain,
            p.duty,
            a.mood,
            noise,
            avoid,
            self.s.stock[town.primary],
            self.s.stock[town.backup],
            options
        );
        (best, trace)
    }
    fn recipe_ready(&self, recipe: &Recipe) -> bool {
        let output = recipe.output_item;
        let container = recipe.output_container;
        let has_room = self.s.container_inventory[container].iter().sum::<usize>()
            < self.s.data.containers[container].capacity;
        let output_available = self.s.container_inventory[container][output] == 0;
        has_room
            && output_available
            && recipe.inputs.iter().all(|input| {
                let resource = &self.s.data.resources[input.resource_id];
                self.s.inventory[input.resource_id] >= input.kg.saturating_add(resource.daily_use)
            })
    }
    fn craft_at(&mut self, i: Id, work: Id) -> bool {
        let Some(recipe_id) = self
            .s
            .data
            .recipes
            .iter()
            .position(|recipe| recipe.work_room == work && self.recipe_ready(recipe))
        else {
            return false;
        };
        let recipe = &self.s.data.recipes[recipe_id];
        let inputs: Vec<_> = recipe
            .inputs
            .iter()
            .map(|input| (input.resource_id, input.kg))
            .collect();
        let item = recipe.output_item;
        let container = recipe.output_container;
        let detail = format!(
            "{}: made {} using {}",
            recipe.key,
            self.s.data.items[item].name,
            inputs
                .iter()
                .map(|(resource, kg)| format!(
                    "{} {} kg",
                    kg, self.s.data.resources[*resource].name
                ))
                .collect::<Vec<_>>()
                .join(", ")
        );
        for &(resource, kg) in &inputs {
            self.s.inventory[resource] -= kg;
        }
        self.s.container_inventory[container][item] = 1;
        self.s.container_uses[container][item] = self.s.data.items[item].uses;
        self.s.stats.crafted += 1;
        self.log(i, "production", "crafted", None, detail, vec![]);
        self.s.events.back_mut().unwrap().payload = Payload::Craft {
            recipe: recipe_id,
            inputs,
            item,
            container,
        };
        true
    }
    fn work_supply_adjustment(&self, work: Id) -> i32 {
        let craft_bonus = if self
            .s
            .data
            .recipes
            .iter()
            .any(|recipe| recipe.work_room == work && self.recipe_ready(recipe))
        {
            45
        } else {
            0
        };
        let Some((id, resource)) = self
            .s
            .data
            .resources
            .iter()
            .enumerate()
            .find(|(_, resource)| resource.work == work)
        else {
            return craft_bonus;
        };
        let reserve = if resource.edible {
            resource.limit / 4
        } else {
            0
        };
        if resource.kg <= reserve
            || resource
                .storage_capacity
                .is_some_and(|capacity| self.s.inventory[id] >= capacity)
        {
            return if craft_bonus > 0 { craft_bonus } else { -200 };
        }
        if let Some(service) = resource.service {
            if self.s.stock[service] < self.s.data.people.len() {
                40 + craft_bonus
            } else {
                craft_bonus
            }
        } else if resource
            .storage_capacity
            .is_some_and(|capacity| self.s.inventory[id] < capacity / 4)
        {
            25 + craft_bonus
        } else {
            craft_bonus
        }
    }
    fn run_plan(&mut self, i: Id, plan: Plan) {
        let current_end = self.get(i).end;
        self.s.clock.queue.remove(&(current_end, i));
        let here = self.get(i).room;
        let p = &self.s.data.people[i];
        let to = plan.to;
        if here != to {
            let Some(path) = self.s.data.route_for(i, here, to) else {
                return self.fail(i, "no permitted route");
            };
            let next = path[0];
            let r = &self.s.data.rooms[next];
            let src = &self.s.data.rooms[here];
            let ferry = self.s.data.ferry_between(here, next);
            let weather = self.weather();
            if let Some(ferry) = ferry {
                if weather.wind_kmh > self.s.data.ferry_max_wind(ferry) {
                    let delay = 180 - self.s.clock.now % 180;
                    return self.fail_after(i, "ferry suspended by wind", delay);
                }
                if self.ferry_reserved[ferry] >= self.s.data.ferry_capacity(ferry) {
                    return self.fail(i, "ferry at capacity");
                }
            }
            if self.present[next].len() + self.reserved[next] >= r.capacity {
                return self.fail(i, "full room");
            }
            let d = if self.s.data.district(next) != self.s.data.district(here) {
                36 + ferry.map_or(0, |ferry| {
                    if weather.fog {
                        self.s.data.ferry_fog_delay(ferry)
                    } else {
                        0
                    }
                })
            } else {
                (((r.x - src.x).abs() + (r.y - src.y).abs() + 30.0 * (r.z - src.z).abs()) / 70.0
                    + 1.0) as u64
            };
            self.reserved[next] += 1;
            if let Some(ferry) = ferry {
                self.ferry_reserved[ferry] += 1;
            }
            self.edit(i).plan = Some(plan);
            self.start(i, Travel, next, d);
            return;
        }
        let d = match plan.act {
            Service => {
                assert!(p.machine.is_some() && here == p.home);
                90
            }
            Sleep => self.s.data.bodies[p.body].sleep,
            Work => {
                assert_eq!(here, p.job);
                100
            }
            Rest => 50,
            Personal => 65,
            Eat => {
                if self.s.data.index.counters[here].is_none() {
                    assert_eq!(here, p.home);
                    if !self
                        .get(i)
                        .inventory
                        .iter()
                        .enumerate()
                        .any(|(item, &count)| {
                            count > 0 && self.s.data.items[item].category == "meal"
                        })
                    {
                        return self.fail(i, "no carried meal");
                    }
                    25
                } else {
                    let k = self.s.data.counter(here);
                    let obj = &self.s.data.objects[k];
                    assert_eq!(obj.room, here);
                    if self.s.data.primary(here) && self.closed(self.s.data.district(here)) {
                        self.observe(i);
                        return self.fail(i, "counter closed");
                    }
                    if self.seats[k] >= obj.slots || self.s.stock[k] == 0 {
                        return self.fail(i, "no seat or meal");
                    }
                    let minutes = obj.minutes;
                    let taken: BTreeSet<_> = self.present[here]
                        .iter()
                        .filter_map(|&j| self.get(j).seat)
                        .collect();
                    let slot = (0..obj.slots).find(|s| !taken.contains(s)).unwrap();
                    self.edit(i).seat = Some(slot);
                    self.s.stock[k] -= 1;
                    self.seats[k] += 1;
                    minutes
                }
            }
            Talk => return self.talk(i, plan.peer.unwrap()),
            _ => unreachable!(),
        };
        self.start(i, plan.act, to, d)
    }
    fn fail(&mut self, i: Id, reason: &str) {
        self.fail_after(i, reason, 8)
    }
    fn fail_after(&mut self, i: Id, reason: &str, delay: u64) {
        self.s.stats.failed += 1;
        self.log(i, "activity", "failed", None, reason.into(), vec![]);
        self.start(i, Wait, self.get(i).room, delay)
    }
    pub fn advance(&mut self, end: u64) {
        while self.s.clock.now < end {
            let batch = self.s.clock.next_batch(end);
            let now = self.s.clock.now;
            if self.s.day != now / 1440 {
                let crossed = (now / 1440).saturating_sub(self.s.day);
                self.s.day = now / 1440;
                let n = self.ids.len();
                self.s.stock = self.s.data.supplies(n);
                for r in &mut self.s.data.resources {
                    for _ in 0..crossed {
                        r.kg = (r.kg + r.renew).min(r.limit);
                    }
                }
                for (j, r) in self.s.data.resources.iter().enumerate() {
                    if !r.edible {
                        let crossed = usize::try_from(crossed).unwrap_or(usize::MAX);
                        let used = r.daily_use.saturating_mul(crossed).min(self.s.inventory[j]);
                        self.s.inventory[j] -= used;
                    }
                }
            }
            if batch.is_empty() {
                break;
            }
            for &i in &batch {
                self.finish(i)
            }
            let t = std::time::Instant::now();
            let evaluate = |&i: &Id| {
                if let Some(p) = &self.get(i).plan {
                    (p.clone(), String::new())
                } else {
                    self.choose(i)
                }
            };
            let plans: Vec<_> = if self.parallel && batch.len() > 1 {
                batch.par_iter().map(evaluate).collect()
            } else {
                batch.iter().map(evaluate).collect()
            };
            self.eval_ns += t.elapsed().as_nanos();
            let t = std::time::Instant::now();
            for (i, (plan, trace)) in batch.into_iter().zip(plans) {
                self.edit(i).plan = None;
                if !trace.is_empty() {
                    self.s.stats.decisions += 1;
                    self.edit(i).scores = trace;
                    let parents = self.reason(i, &plan);
                    self.log(
                        i,
                        "utility",
                        "choose",
                        plan.peer,
                        format!("{:?} -> {} | {}", plan.act, plan.to, self.get(i).scores),
                        parents,
                    );
                    self.s.events.back_mut().unwrap().payload = Payload::Decision(plan.clone());
                }
                self.run_plan(i, plan)
            }
            self.commit_ns += t.elapsed().as_nanos();
        }
    }
}
mod knowledge;
mod social;

#[derive(Debug)]
pub struct Position<'a> {
    pub settlement: &'a str,
    pub surface: Id,
    pub xyz: [f64; 3],
    pub heading: f64,
}
impl Sim {
    pub fn position(&self, i: Id) -> Position<'_> {
        let a = self.get(i);
        let data = &self.s.data;

        let t = (self.s.clock.now - a.start) as f64 / (a.end - a.start) as f64;
        let (xyz, heading) =
            if let Some((xyz, h, _)) = data.bed_pose(i, a.act, t, (a.end - a.start) as f64) {
                (xyz, h)
            } else if a.act == Travel {
                data.leg(a.room, a.target).sample(t)
            } else if let Some(seat) = a.seat {
                data.dining_pose(a.room, seat, t)
                    .map(|(xyz, h, _)| (xyz, h))
                    .unwrap_or((data.anchor(a.room), 0.))
            } else {
                (data.anchor(a.room), 0.)
            };
        Position {
            settlement: &data.settlements[data.district(a.room)].name,
            surface: a.room,
            xyz,
            heading,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn relocate(sim: &mut Sim, person: Id, room: Id) {
        let old = sim.get(person).room;
        let now = sim.s.clock.now;
        let end = sim.get(person).end;
        assert!(sim.s.clock.queue.remove(&(end, person)));
        sim.s.clock.queue.insert((end, person));
        if sim.get(person).seat.is_some() {
            sim.seats[sim.s.data.counter(old)] -= 1;
        }
        assert!(sim.present[old].remove(&person));
        assert!(sim.present[room].insert(person));
        let mut agent = sim.edit(person);
        agent.room = room;
        agent.act = Rest;
        agent.start = now;
        agent.target = room;
        agent.plan = None;
        agent.seat = None;
    }

    fn room(data: &Content, key: &str) -> Id {
        data.rooms.iter().position(|r| r.key == key).unwrap()
    }

    fn clear_stored_tools(sim: &mut Sim) {
        for container in 0..sim.s.data.containers.len() {
            if sim.s.data.containers[container].category != "storage" {
                continue;
            }
            for item in 0..sim.s.data.items.len() {
                if sim.s.data.items[item].category == "tool" {
                    sim.s.container_inventory[container][item] = 0;
                    sim.s.container_uses[container][item] = 0;
                }
            }
        }
    }

    #[test]
    fn vertical_and_locked() {
        let mut sim = Sim::new(42, 15);
        let d = &sim.s.data;
        assert_eq!(d.route(12, 0, 12).unwrap(), [8, 0]);
        assert!(d.route(0, 10, 12).is_none());
        assert!(d.route(0, 13, 12).is_none());
        for m in 360..1440 {
            sim.advance(m);
            let pos = sim.position(14);
            if pos.xyz[2] > 0. && pos.xyz[2] < 4. {
                assert_eq!(pos.xyz[0], 260.125);
                return;
            }
        }
        panic!("no stair use")
    }
    #[test]
    fn diners_keep_their_seats_after_departure_and_restore() {
        let mut sim = Sim::new(42, VILLAGE);
        for minute in 1..2880 {
            let prior: Vec<_> = (0..VILLAGE)
                .filter_map(|i| {
                    let a = sim.get(i);
                    a.seat.map(|slot| (i, a.room, slot, a.end))
                })
                .collect();
            sim.advance(minute);
            for &(i, room, slot, end) in &prior {
                if end > minute
                    && prior
                        .iter()
                        .any(|&(_, r, s, t)| r == room && s < slot && t == minute)
                {
                    assert_eq!(sim.get(i).seat, Some(slot));
                    let (state, agents) = sim.snapshot();
                    let copy = Sim::restore(state.clone(), agents.clone()).unwrap();
                    assert_eq!(copy.get(i).seat, Some(slot));
                    let mut invalid = agents;
                    invalid[i].seat = Some(usize::MAX);
                    assert!(Sim::restore(state, invalid).is_err());
                    return;
                }
            }
        }
        panic!("no overlapping meals")
    }
    #[test]
    fn compete_for_last_meal() {
        let mut s = Sim::new(42, 15);
        s.s.stock[0] = 1;
        for i in 0..2 {
            let end = s.get(i).end;
            s.s.clock.queue.remove(&(end, i));
            let home = s.get(i).room;
            s.present[home].remove(&i);
            s.present[1].insert(i);
            s.edit(i).room = 1;
            s.run_plan(
                i,
                Plan {
                    act: Eat,
                    to: 1,
                    peer: None,
                    score: 1,
                },
            );
        }
        s.check();
        assert_eq!(s.seats[0], 1);
        assert_eq!(s.s.stock[0], 0);
        assert_eq!(s.get(1).act, Wait)
    }
    #[test]
    fn authored_meals_and_carried_items_persist_and_restore() {
        let mut sim = Sim::new(42, VILLAGE);
        for key in [
            "groundfish-chowder",
            "kelp-bowl",
            "pantry-bread",
            "shellfish-stew",
            "berry-bake",
        ] {
            assert!(
                sim.s.data.items.iter().any(|item| item.key == key && item.category == "meal"),
                "{key} must be an authored meal"
            );
        }
        assert!(sim.s.data.objects.iter().all(|object| {
            object.resolved_meals.len() >= 2
                && object
                    .resolved_meals
                    .iter()
                    .all(|&item| sim.s.data.items[item].category == "meal")
        }));
        let bread = sim
            .s
            .data
            .items
            .iter()
            .position(|item| item.key == "pantry-bread")
            .unwrap();
        let pantry = sim
            .s
            .data
            .containers
            .iter()
            .position(|container| container.key == "reach-pantry")
            .unwrap();
        let shop = room(&sim.s.data, "reach-co-op-shop");
        relocate(&mut sim, 0, shop);
        assert!(sim.take_item_from_container(0, bread, pantry));
        assert_eq!(sim.get(0).inventory[bread], 1);
        sim.edit(0).hunger = 300;
        assert!(sim.use_item(0, bread));
        assert_eq!(sim.get(0).inventory[bread], 0);
        assert_eq!(sim.get(0).hunger, 120);
        assert_eq!(sim.s.stats.item_taken, 1);
        assert_eq!(sim.s.stats.item_used, 1);

        let (state, mut agents) = sim.snapshot();
        let restored = Sim::restore(state, agents.clone()).unwrap();
        assert_eq!(restored.get(0).inventory, sim.get(0).inventory);
        agents[1].inventory.clear();
        agents[1].item_uses.clear();
        let (state, _) = sim.snapshot();
        let restored = Sim::restore(state, agents).unwrap();
        assert_eq!(
            restored.get(1).inventory,
            vec![0; restored.s.data.items.len()]
        );
    }

    #[test]
    fn harvest_is_routed_to_service_or_material_inventory() {
        let mut sim = Sim::new(42, VILLAGE);
        clear_stored_tools(&mut sim);
        for item in 0..sim.s.data.items.len() {
            if sim.s.data.items[item].category == "tool" {
                sim.edit(0).inventory[item] = 0;
                sim.edit(0).item_uses[item] = 0;
            }
        }
        for container in 0..sim.s.data.containers.len() {
            for item in 0..sim.s.data.items.len() {
                if sim.s.data.items[item].category == "tool" {
                    sim.s.container_inventory[container][item] = 0;
                    sim.s.container_uses[container][item] = 0;
                }
            }
        }
        let fish = sim
            .s
            .data
            .resources
            .iter()
            .position(|r| r.name == "groundfish")
            .unwrap();
        let fish_work = sim.s.data.resources[fish].work;
        let fish_service = sim.s.data.resources[fish].service.unwrap();
        let fish_room = sim.s.data.resources[fish].destination_room.unwrap();
        let before = sim.s.stock[fish_service];
        sim.harvest(0, fish_work);
        assert_eq!(
            sim.s.stock[fish_service],
            before + sim.s.data.resources[fish].take
        );
        assert!(matches!(
            &sim.s.events.back().unwrap().payload,
            Payload::Harvest {
                destination: Some(destination),
                ..
            } if *destination == fish_room
        ));
        assert!(sim.s.events.back().unwrap().detail.contains("reach-cafe"));

        let water = sim
            .s
            .data
            .resources
            .iter()
            .position(|r| r.name == "spring water")
            .unwrap();
        let water_work = sim.s.data.resources[water].work;
        let water_room = sim.s.data.resources[water].destination_room.unwrap();
        sim.harvest(0, water_work);
        assert_eq!(sim.s.inventory[water], 20);
        assert!(matches!(
            &sim.s.events.back().unwrap().payload,
            Payload::Harvest {
                destination: Some(destination),
                ..
            } if *destination == water_room
        ));
        assert!(sim.s.events.back().unwrap().detail.contains("bay-market"));

        sim.s.inventory[water] = sim.s.data.resources[water].storage_capacity.unwrap() - 5;
        sim.harvest(0, water_work);
        assert_eq!(
            sim.s.inventory[water],
            sim.s.data.resources[water].storage_capacity.unwrap()
        );
        let full_store = sim.s.inventory[water];
        let remaining_source = sim.s.data.resources[water].kg;
        let event_count = sim.s.events.len();
        sim.harvest(0, water_work);
        assert_eq!(sim.s.inventory[water], full_store);
        assert_eq!(sim.s.data.resources[water].kg, remaining_source);
        assert_eq!(sim.s.events.len(), event_count);
        let (state, agents) = sim.snapshot();
        let restored = Sim::restore(state, agents).unwrap();
        assert_eq!(restored.s.inventory[water], full_store);
    }

    #[test]
    fn workplace_tools_boost_harvest_wear_and_restore() {
        let mut sim = Sim::new(42, VILLAGE);
        let fish = sim
            .s
            .data
            .resources
            .iter()
            .position(|resource| resource.name == "groundfish")
            .unwrap();
        let work = sim.s.data.resources[fish].work;
        let worker = sim
            .s
            .data
            .people
            .iter()
            .find(|person| person.job == work)
            .unwrap()
            .id;
        let net = sim
            .s
            .data
            .items
            .iter()
            .position(|item| item.key == "groundfish-net")
            .unwrap();
        let cabinet = sim
            .s
            .data
            .recipes
            .iter()
            .find(|recipe| recipe.output_item == net)
            .unwrap()
            .output_container;
        assert_eq!(sim.get(worker).inventory[net], 0);
        assert_eq!(sim.container_item_count(cabinet, net), Some(0));
        let recipe = sim
            .s
            .data
            .recipes
            .iter()
            .find(|recipe| recipe.output_item == net)
            .unwrap()
            .clone();
        for input in &recipe.inputs {
            sim.s.inventory[input.resource_id] = input
                .kg
                .saturating_add(sim.s.data.resources[input.resource_id].daily_use);
        }
        assert!(sim.craft_at(worker, work));
        let tool_uses = sim.s.data.items[net].uses;
        let bonus = sim.s.data.items[net].harvest_bonus;
        let base = sim.s.data.resources[fish].take;
        sim.s.container_uses[cabinet][net] = 1;
        if let Some(field_kit) = sim
            .s
            .data
            .items
            .iter()
            .position(|item| item.key == "field-kit")
        {
            sim.edit(worker).inventory[field_kit] = 0;
            sim.edit(worker).item_uses[field_kit] = 0;
        }

        let service = sim.s.data.resources[fish].service.unwrap();
        let before = sim.s.stock[service];
        sim.harvest(worker, work);
        assert_eq!(sim.s.stock[service], before + base + bonus);
        assert_eq!(sim.container_item_count(cabinet, net), Some(0));
        assert_eq!(sim.s.container_uses[cabinet][net], 0);
        assert_eq!(sim.s.stats.item_used, 1);
        assert!(
            sim.s
                .events
                .back()
                .unwrap()
                .detail
                .contains("groundfish net")
        );
        assert!(matches!(
            &sim.s.events.back().unwrap().payload,
            Payload::Harvest {
                tool: Some(item),
                uses_remaining: Some(0),
                tool_container: Some(source),
                ..
            } if *item == net && *source == cabinet
        ));

        let (state, agents) = sim.snapshot();
        let restored = Sim::restore(state, agents).unwrap();
        assert_eq!(restored.container_item_count(cabinet, net), Some(0));
        assert_eq!(restored.s.container_uses[cabinet][net], 0);
        let before = sim.s.stock[service];
        sim.harvest(worker, work);
        assert_eq!(sim.s.stock[service], before + base);
        assert!(matches!(
            &sim.s.events.back().unwrap().payload,
            Payload::Harvest { tool: None, .. }
        ));
        assert_eq!(sim.s.data.items[net].uses, tool_uses);

        for input in &recipe.inputs {
            sim.s.inventory[input.resource_id] = input
                .kg
                .saturating_add(sim.s.data.resources[input.resource_id].daily_use);
        }
        assert!(sim.craft_at(worker, work));
        assert_eq!(sim.container_item_count(cabinet, net), Some(1));
        assert_eq!(sim.s.container_uses[cabinet][net], tool_uses);
        let before = sim.s.stock[service];
        sim.harvest(worker, work);
        assert_eq!(sim.s.stock[service], before + base + bonus);
        assert_eq!(sim.s.container_uses[cabinet][net], tool_uses - 1);
        assert_eq!(sim.container_item_count(cabinet, net), Some(1));
    }

    #[test]
    fn additional_resource_harvest_and_totals_persist() {
        let mut sim = Sim::new(42, VILLAGE);
        assert_eq!(sim.s.stats.harvested.len(), sim.s.data.resources.len());
        for (key, origin, edible) in [
            ("shellfish", ResourceOrigin::Natural, true),
            ("wild-berries", ResourceOrigin::Natural, true),
            ("radio-spares", ResourceOrigin::Manufactured, false),
            ("salvaged-cable", ResourceOrigin::Manufactured, false),
            ("reclaimed-steel", ResourceOrigin::Manufactured, false),
        ] {
            let resource = sim
                .s
                .data
                .resources
                .iter()
                .position(|resource| resource.key == key)
                .unwrap();
            let (work, service, resource_origin, resource_edible) = {
                let resource = &sim.s.data.resources[resource];
                (
                    resource.work,
                    resource.service,
                    resource.origin,
                    resource.edible,
                )
            };
            assert_eq!(resource_origin, origin);
            assert_eq!(resource_edible, edible);
            let stock_before = service.map(|service| sim.s.stock[service]);
            sim.harvest(0, work);
            if let Some(service) = service {
                assert!(sim.s.stock[service] > stock_before.unwrap());
            } else {
                assert!(sim.s.inventory[resource] > 0);
            }
            assert!(sim.s.stats.harvested[resource] > 0);
        }
        let (state, agents) = sim.snapshot();
        let restored = Sim::restore(state, agents).unwrap();
        assert_eq!(restored.s.inventory, sim.s.inventory);
        assert_eq!(restored.s.stats.harvested, sim.s.stats.harvested);
        assert_eq!(
            restored
                .s
                .data
                .resources
                .iter()
                .map(|resource| resource.origin)
                .collect::<Vec<_>>(),
            sim.s
                .data
                .resources
                .iter()
                .map(|resource| resource.origin)
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn workplace_recipe_consumes_materials_and_stores_a_durable_tool() {
        let mut sim = Sim::new(42, VILLAGE);
        let recipe_id = sim
            .s
            .data
            .recipes
            .iter()
            .position(|recipe| recipe.key == "groundfish-net")
            .unwrap();
        let recipe = sim.s.data.recipes[recipe_id].clone();
        let workplace = recipe.work_room;
        let worker = sim
            .s
            .data
            .people
            .iter()
            .find(|person| person.job == workplace)
            .unwrap()
            .id;
        let container = recipe.output_container;
        let item = recipe.output_item;
        assert_eq!(sim.container_item_count(container, item), Some(0));
        for input in &recipe.inputs {
            let resource = &sim.s.data.resources[input.resource_id];
            sim.s.inventory[input.resource_id] = input
                .kg
                .saturating_add(resource.daily_use)
                .saturating_add(5);
        }

        let inputs_before = sim.s.inventory.clone();
        let input = &recipe.inputs[0];
        sim.s.inventory[input.resource_id] = input
            .kg
            .saturating_add(sim.s.data.resources[input.resource_id].daily_use)
            .saturating_sub(1);
        let insufficient = sim.s.inventory.clone();
        assert!(!sim.recipe_ready(&recipe));
        assert!(!sim.craft_at(worker, workplace));
        assert_eq!(sim.s.inventory, insufficient);
        sim.s.inventory = inputs_before.clone();

        sim.s.data.containers[container].capacity = 0;
        assert!(!sim.recipe_ready(&recipe));
        assert!(!sim.craft_at(worker, workplace));
        assert_eq!(sim.s.inventory, inputs_before);
        sim.s.data.containers[container].capacity = 12;

        relocate(&mut sim, worker, workplace);
        sim.run_plan(
            worker,
            Plan {
                act: Work,
                to: workplace,
                peer: None,
                score: 1,
            },
        );
        let work_end = sim.get(worker).end;
        sim.advance(work_end);
        assert_eq!(sim.s.stats.crafted, 1);
        assert_eq!(sim.container_item_count(container, item), Some(1));
        for input in &recipe.inputs {
            assert_eq!(
                sim.s.inventory[input.resource_id],
                inputs_before[input.resource_id] - input.kg
            );
        }
        assert_eq!(
            sim.s.container_uses[container][item],
            sim.s.data.items[item].uses
        );
        assert!(matches!(
            &sim
                .s
                .events
                .iter()
                .find(|event| event.kind == "crafted")
                .unwrap()
                .payload,
            Payload::Craft {
                recipe: crafted_recipe,
                item: crafted_item,
                container: crafted_container,
                ..
            } if *crafted_recipe == recipe_id
                && *crafted_item == item
                && *crafted_container == container
        ));

        let inventory_after_crafting = sim.s.inventory.clone();
        assert!(!sim.craft_at(worker, workplace));
        assert_eq!(sim.s.inventory, inventory_after_crafting);
        assert_eq!(sim.s.stats.crafted, 1);

        let fish = sim
            .s
            .data
            .resources
            .iter()
            .position(|resource| resource.work == workplace)
            .unwrap();
        sim.s.container_uses[container][item] = 1;
        let service = sim.s.data.resources[fish].service.unwrap();
        let stock_before_harvest = sim.s.stock[service];
        let expected_harvest = sim.s.data.resources[fish]
            .take
            .saturating_add(sim.s.data.items[item].harvest_bonus);
        sim.harvest(worker, workplace);
        assert_eq!(
            sim.s.stock[service],
            stock_before_harvest + expected_harvest
        );
        assert_eq!(sim.s.container_inventory[container][item], 0);
        assert_eq!(sim.s.container_uses[container][item], 0);
        assert!(matches!(
            &sim.s.events.back().unwrap().payload,
            Payload::Harvest {
                tool: Some(used_item),
                uses_remaining: Some(0),
                ..
            } if *used_item == item
        ));
        assert!(sim.recipe_ready(&recipe));
        assert!(sim.craft_at(worker, workplace));
        assert_eq!(sim.s.stats.crafted, 2);
        assert_eq!(sim.container_item_count(container, item), Some(1));

        let (state, agents) = sim.snapshot();
        let restored = Sim::restore(state, agents).unwrap();
        assert_eq!(restored.s.stats.crafted, 2);
        assert_eq!(restored.container_item_count(container, item), Some(1));
        assert_eq!(
            restored.s.container_uses[container][item],
            sim.s.container_uses[container][item]
        );
    }

    #[test]
    fn conflicting_service_accounts_are_remembered_without_overwrite() {
        let mut sim = Sim::new(42, VILLAGE);
        sim.s.clock.now = 200;
        let room = sim.s.data.people[0].home;
        sim.edit(0).room = room;
        sim.edit(1).room = room;
        for i in [0, 1] {
            let old_end = sim.get(i).end;
            sim.s.clock.queue.remove(&(old_end, i));
            let mut agent = sim.edit(i);
            agent.act = Rest;
            agent.start = 100;
            agent.end = 300;
            agent.last_chat = 0;
            sim.s.clock.queue.insert((300, i));
        }
        sim.edit(0).belief = Some(Belief {
            district: sim.s.data.district(room),
            day: 0,
            closed: false,
            source: 0,
            confidence: 100,
            evidence: 1,
            time: 100,
        });
        sim.edit(1).belief = Some(Belief {
            district: sim.s.data.district(room),
            day: 0,
            closed: true,
            source: 1,
            confidence: 100,
            evidence: 2,
            time: 100,
        });
        sim.edit(0).bonds.get_mut(&1).unwrap().trust = 100;
        sim.edit(0).bonds.get_mut(&1).unwrap().owed = 1;
        sim.edit(1).bonds.get_mut(&0).unwrap().trust = 100;

        sim.talk(0, 1);

        let belief = sim.get(1).belief.clone().unwrap();
        assert!(belief.closed);
        assert_eq!(belief.source, 1);
        assert!(
            sim.get(1)
                .memories
                .iter()
                .any(|(_, note)| note.contains("Competing account"))
        );
        assert_eq!(sim.s.stats.help_outcomes, 1);
    }

    #[test]
    fn meal_and_work_plans_respond_to_local_supply() {
        let mut sim = Sim::new(42, VILLAGE);
        let town = &sim.s.data.index.towns[0];
        let primary = town.primary;
        let backup = town.backup;
        sim.s.stock[primary] = 0;
        sim.s.stock[backup] = 1;
        sim.edit(0).hunger = 430;
        let (meal, _) = sim.choose(0);
        assert_eq!(meal.act, Eat);
        assert_eq!(meal.to, sim.s.data.objects[backup].room);
        sim.s.stock[primary] = 20;
        sim.s.stock[backup] = 100;
        let (meal, _) = sim.choose(0);
        assert_eq!(meal.act, Eat);
        assert_eq!(meal.to, sim.s.data.objects[backup].room);

        let fish = sim
            .s
            .data
            .resources
            .iter()
            .position(|r| r.name == "groundfish")
            .unwrap();
        let work = sim.s.data.resources[fish].work;
        sim.s.data.people[0].job = work;
        sim.s.data.resolve().unwrap();
        sim.s.clock.now = 600;
        sim.s.stock[primary] = 0;
        {
            let mut agent = sim.edit(0);
            agent.hunger = 0;
            agent.fatigue = 0;
            agent.strain = 0;
            agent.cold = 0;
            agent.mood = 0;
        }
        assert_eq!(sim.choose(0).0.act, Work);
        sim.s.data.resources[fish].kg = sim.s.data.resources[fish].limit / 4;
        assert_ne!(sim.choose(0).0.act, Work);

        let water = sim
            .s
            .data
            .resources
            .iter()
            .position(|r| r.name == "spring water")
            .unwrap();
        let water_work = sim.s.data.resources[water].work;
        sim.s.data.people[0].job = water_work;
        sim.s.data.resolve().unwrap();
        sim.s.inventory[water] = sim.s.data.resources[water].storage_capacity.unwrap();
        assert_ne!(sim.choose(0).0.act, Work);
    }

    #[test]
    fn nonedible_inventory_consumes_at_each_day_boundary() {
        let mut sim = Sim::new(42, VILLAGE);
        let water = sim
            .s
            .data
            .resources
            .iter()
            .position(|r| r.name == "spring water")
            .unwrap();
        sim.s.inventory[water] = 100;
        sim.s.data.resources[water].kg = 0;
        sim.s.data.resources[water].renew = 0;
        sim.s.data.resources[water].daily_use = 20;
        sim.s.clock.now = 1439;
        sim.s.day = 0;
        sim.s.clock.queue.clear();
        sim.advance(4319);
        assert_eq!(sim.s.inventory[water], 60);
    }

    #[test]
    fn legacy_state_without_material_inventory_restores_empty_stores() {
        let (state, agents) = Sim::new(42, VILLAGE).snapshot();
        let mut legacy: toml::Value = toml::from_str(&toml::to_string(&state).unwrap()).unwrap();
        legacy.as_table_mut().unwrap().remove("inventory");
        let state: State = legacy.try_into().unwrap();
        let restored = Sim::restore(state.clone(), agents.clone()).unwrap();
        assert_eq!(
            restored.s.inventory,
            vec![0; restored.s.data.resources.len()]
        );
        let mut malformed = state;
        malformed.inventory = vec![0];
        assert!(
            Sim::restore(malformed, agents)
                .err()
                .unwrap()
                .contains("incompatible state")
        );
    }

    #[test]
    fn storage_and_personal_containers_take_place_use_and_restore() {
        let mut sim = Sim::new(42, VILLAGE);
        let pantry = sim
            .s
            .data
            .containers
            .iter()
            .position(|container| container.key == "reach-pantry")
            .unwrap();
        let backpack = sim
            .s
            .data
            .containers
            .iter()
            .position(|container| container.key == "eva-backpack")
            .unwrap();
        let bread = sim
            .s
            .data
            .items
            .iter()
            .position(|item| item.key == "pantry-bread")
            .unwrap();
        let shop = room(&sim.s.data, "reach-co-op-shop");
        relocate(&mut sim, 0, shop);

        assert_eq!(sim.container_item_count(pantry, bread), Some(6));
        assert_eq!(sim.carried_capacity(0), 6);
        assert!(sim.take_item_from_container(0, bread, pantry));
        assert_eq!(sim.container_item_count(pantry, bread), Some(5));
        assert_eq!(sim.get(0).inventory[bread], 1);
        assert!(sim.place_item(0, bread, backpack));
        assert_eq!(sim.get(0).inventory[bread], 0);
        assert_eq!(sim.container_item_count(backpack, bread), Some(1));
        assert!(sim.take_item_from_container(0, bread, backpack));
        assert_eq!(sim.container_item_count(backpack, bread), Some(0));
        assert_eq!(sim.get(0).inventory[bread], 1);

        let field_kit = sim
            .s
            .data
            .items
            .iter()
            .position(|item| item.key == "field-kit")
            .unwrap();
        sim.edit(0).inventory[field_kit] = 0;
        sim.edit(0).item_uses[field_kit] = 0;
        sim.edit(0).inventory[field_kit] = 1;
        sim.edit(0).item_uses[field_kit] = 17;
        assert!(sim.place_item(0, field_kit, backpack));
        assert_eq!(sim.s.container_uses[backpack][field_kit], 17);
        assert!(sim.take_item_from_container(0, field_kit, backpack));
        assert_eq!(sim.get(0).item_uses[field_kit], 17);

        sim.edit(0).hunger = 300;
        assert!(sim.use_item(0, bread));
        assert!(sim.get(0).hunger < 300);
        let (state, agents) = sim.snapshot();
        let restored = Sim::restore(state, agents).unwrap();
        assert_eq!(restored.container_item_count(pantry, bread), Some(5));
    }

    #[test]
    fn invalid_container_placement_is_rejected() {
        let mut sim = Sim::new(42, VILLAGE);
        let mut data = sim.s.data.clone();
        data.containers.push(Container {
            key: "invalid-bag".into(),
            name: "Invalid bag".into(),
            category: "bag".into(),
            capacity: 2,
            location: Some("reach-cafe".into()),
            owner: Some(0),
            room: None,
        });
        assert!(data.resolve().is_err());

        let mut data = Sim::new(42, VILLAGE).s.data;
        data.containers.push(Container {
            key: "invalid-storage".into(),
            name: "Invalid storage".into(),
            category: "storage".into(),
            capacity: 2,
            location: None,
            owner: None,
            room: None,
        });
        assert!(data.resolve().is_err());
    }

    #[test]
    fn ferry_capacity_is_shared_restored_and_released() {
        let mut sim = Sim::new(42, VILLAGE);
        let ferry = room(&sim.s.data, "bay-ferry");
        let harbor = room(&sim.s.data, "reach-harbor");
        let pier = room(&sim.s.data, "bay-pier-walk");
        sim.s.data.rooms[ferry].ferry.as_mut().unwrap().capacity = 1;
        sim.s.data.rooms[ferry].ferry.as_mut().unwrap().max_wind_kmh = 62;
        relocate(&mut sim, 0, harbor);
        relocate(&mut sim, 1, ferry);
        sim.run_plan(
            0,
            Plan {
                act: Personal,
                to: pier,
                peer: None,
                score: 1,
            },
        );
        let arrival = sim.get(0).end;
        assert_eq!(sim.get(0).act, Travel);
        assert_eq!(sim.get(0).target, ferry);
        assert_eq!(sim.ferry_reserved[ferry], 1);
        sim.run_plan(
            1,
            Plan {
                act: Personal,
                to: harbor,
                peer: None,
                score: 1,
            },
        );
        assert_eq!(sim.get(1).act, Wait);
        assert_eq!(sim.s.events.back().unwrap().detail, "ferry at capacity");

        let (state, mut agents) = sim.snapshot();
        let restored = Sim::restore(state.clone(), agents.clone()).unwrap();
        assert_eq!(restored.ferry_reserved[ferry], 1);
        agents[1].act = Travel;
        agents[1].target = harbor;
        assert!(
            Sim::restore(state, agents)
                .err()
                .unwrap()
                .contains("ferry capacity")
        );

        let end = sim.get(1).end;
        assert!(sim.s.clock.queue.remove(&(end, 1)));
        sim.s.clock.schedule(arrival + 1, 1);
        {
            let mut agent = sim.edit(1);
            agent.start = 0;
            agent.end = arrival + 1;
            agent.target = ferry;
        }
        sim.advance(arrival);
        assert_eq!(sim.ferry_reserved[ferry], 0);
        sim.check();
    }

    #[test]
    fn wind_suspends_departure_until_next_weather_sample() {
        let mut sim = Sim::new(42, VILLAGE);
        let ferry = room(&sim.s.data, "bay-ferry");
        let harbor = room(&sim.s.data, "reach-harbor");
        let pier = room(&sim.s.data, "bay-pier-walk");
        sim.s.data.rooms[ferry].ferry.as_mut().unwrap().max_wind_kmh = 0;
        relocate(&mut sim, 0, harbor);
        sim.run_plan(
            0,
            Plan {
                act: Personal,
                to: pier,
                peer: None,
                score: 1,
            },
        );
        assert_eq!(sim.get(0).act, Wait);
        assert_eq!(sim.get(0).end, 180);
        assert_eq!(sim.ferry_reserved[ferry], 0);
        assert_eq!(
            sim.s.events.back().unwrap().detail,
            "ferry suspended by wind"
        );
    }

    #[test]
    fn fog_delay_is_fixed_when_a_ferry_trip_starts() {
        let seed = (0..100)
            .find(|&seed| Sim::new(seed, VILLAGE).weather().fog)
            .expect("a seeded sample with fog");
        let mut sim = Sim::new(seed, VILLAGE);
        let ferry = room(&sim.s.data, "bay-ferry");
        let harbor = room(&sim.s.data, "reach-harbor");
        let pier = room(&sim.s.data, "bay-pier-walk");
        let service = sim.s.data.rooms[ferry].ferry.as_mut().unwrap();
        service.max_wind_kmh = 62;
        service.fog_delay_minutes = 17;
        assert!(sim.weather().fog);
        relocate(&mut sim, 0, harbor);
        sim.run_plan(
            0,
            Plan {
                act: Personal,
                to: pier,
                peer: None,
                score: 1,
            },
        );
        assert_eq!(sim.get(0).act, Travel);
        assert_eq!(sim.get(0).end - sim.get(0).start, 53);
        let (state, agents) = sim.snapshot();
        let restored = Sim::restore(state, agents).unwrap();
        assert_eq!(restored.get(0).end - restored.get(0).start, 53);
    }
    #[test]
    fn isolation_and_direction() {
        let mut s = Sim::new(42, 15);
        assert_ne!(s.get(0).bonds[&1].trust, s.get(1).bonds[&0].trust);
        for t in 360..1440 {
            s.advance(t);
            if (0..15).any(|i| s.get(i).belief.is_some()) {
                assert!((0..15).any(|i| s.get(i).belief.is_none()));
                return;
            }
        }
        panic!("nobody observed")
    }
    #[test]
    fn month() {
        let mut s = Sim::new(42, 15);
        for day in 1..=30 {
            s.advance(1440 * day);
            s.check()
        }
        assert!(
            s.s.stats.transfers > 0
                && s.s.stats.reroutes > 0
                && s.s.stats.interrupted > 0
                && s.s.stats.changes > 0
        );
        assert_eq!(s.s.events.len(), 4096);
        for i in 0..15 {
            let a = s.get(i);
            for k in [Travel, Sleep, Work, Eat, Personal, Talk] {
                assert!(a.counts[&k] > 0)
            }
            assert!(a.hungry < 100);
            assert_eq!(a.memories.len(), 32)
        }
    }
    #[test]
    #[should_panic]
    fn no_backdating() {
        let mut c = Clock::default();
        c.next_batch(10);
        c.schedule(5, 0)
    }
    #[test]
    #[should_panic]
    fn finite() {
        let mut s = Sim::new(42, 15);
        s.s.data.rooms[0].x = f64::NAN;
        s.check()
    }
}

#[test]
fn island_roster() {
    let mut s = Sim::new(42, VILLAGE);
    assert_eq!(
        s.s.data
            .people
            .iter()
            .filter(|p| p.machine.is_some())
            .count(),
        4
    );
    for day in 1..=30 {
        s.advance(day * 1440);
        s.check();
    }
    for p in &s.s.data.people {
        let a = s.get(p.id);
        assert!(a.counts[&Work] > 0 && a.counts[&Talk] > 0);
        if p.machine.is_some() {
            assert!(
                a.counts[&Service] > 0
                    && !a.counts.contains_key(&Eat)
                    && !a.counts.contains_key(&Sleep)
            );
            assert!(a.bonds.keys().any(|&i| i < 50))
        } else {
            assert!(a.counts[&Eat] > 60 && a.counts[&Sleep] > 20)
        }
    }
    assert!(s.s.stats.reroutes > 0);
    assert!(s.s.stats.crossings > 0);
    assert!(s.s.stats.crafted > 0);
    assert!(s.s.stats.harvested.iter().all(|v| *v > 0));
    assert_eq!(
        s.s.data
            .people
            .iter()
            .filter(|p| s.s.data.district(p.home) == 1)
            .count(),
        28
    );
    for r in &s.s.data.resources {
        assert!(r.kg <= r.limit);
        if r.edible {
            assert!(r.kg >= r.limit / 4)
        }
    }
}

impl Sim {
    pub fn weather(&self) -> Weather {
        let now = self.s.clock.now;
        let day = (now / 1440 % 365) as i32;
        let warm = 182 - (day - 182).abs();
        let c = &self.s.data.climate;
        let base = c.winter_c + (c.summer_c - c.winter_c) * warm / 182;
        let wind = draw(self.s.seed, 8801, now / 180);
        let wave = draw(self.s.seed, 8802, now / 360);
        Weather {
            celsius: base + (wave % 5) as i32 - 2
                + if (600..1080).contains(&(now % 1440)) {
                    1
                } else {
                    -1
                },
            wind_kmh: c.wind_min + wind % (1 + c.wind_max - c.wind_min),
            fog: draw(self.s.seed, 8803, now / 180) % 5 == 0,
        }
    }
    pub fn temperature(&self, j: Id) -> i32 {
        let r = &self.s.data.rooms[j];
        if r.outdoor {
            self.weather().celsius
        } else {
            r.temperature
        }
    }
    fn harvest(&mut self, i: Id, work: Id) {
        let Some(j) = self.s.data.resources.iter().position(|r| r.work == work) else {
            return;
        };
        let inventory = self.s.inventory[j];
        let tool =
            self.s
                .data
                .items
                .iter()
                .enumerate()
                .filter(|(_, item)| {
                    item.category == "tool" && item.work_room.is_none_or(|room| room == work)
                })
                .filter_map(|(item, _)| {
                    if self.get(i).inventory[item] > 0 && self.get(i).item_uses[item] > 0 {
                        Some((item, None))
                    } else {
                        self.s.data.containers.iter().enumerate().find_map(
                            |(container, definition)| {
                                (definition.category == "storage"
                                    && definition.room == Some(work)
                                    && self.s.container_inventory[container][item] > 0
                                    && self.s.container_uses[container][item] > 0)
                                    .then_some((item, Some(container)))
                            },
                        )
                    }
                })
                .max_by_key(|(item, _)| self.s.data.items[*item].harvest_bonus);
        let (kg, site, name, remaining, destination, service, tool) = {
            let resource = &mut self.s.data.resources[j];
            let reserve = if resource.edible {
                resource.limit / 4
            } else {
                0
            };
            let storage = resource
                .storage_capacity
                .map_or(usize::MAX, |capacity| capacity.saturating_sub(inventory));
            let available = resource.kg.saturating_sub(reserve);
            let base_kg = available.min(resource.take).min(storage);
            let bonus = tool.map_or(0, |(item, _)| self.s.data.items[item].harvest_bonus);
            let kg = available
                .min(resource.take.saturating_add(bonus))
                .min(storage);
            if kg == 0 {
                return;
            }
            let tool = tool.filter(|_| kg > base_kg);
            resource.kg -= kg;
            (
                kg,
                resource.site,
                resource.name.clone(),
                resource.kg,
                resource
                    .destination_room
                    .expect("resolved resource destination"),
                resource.service,
                tool,
            )
        };
        let (tool_name, uses_remaining, tool_item, tool_container) =
            if let Some((item, container)) = tool {
                let uses_remaining = if let Some(container) = container {
                    let uses = &mut self.s.container_uses[container][item];
                    *uses -= 1;
                    let remaining = *uses;
                    if remaining == 0 {
                        self.s.container_inventory[container][item] = 0;
                    }
                    remaining
                } else {
                    let uses = &mut self.edit(i).item_uses[item];
                    *uses -= 1;
                    *uses
                };
                self.s.stats.item_used += 1;
                (
                    Some(if let Some(container) = container {
                        format!(
                            "{} from {}",
                            self.s.data.items[item].name, self.s.data.containers[container].name
                        )
                    } else {
                        self.s.data.items[item].name.clone()
                    }),
                    Some(uses_remaining),
                    Some(item),
                    container,
                )
            } else {
                (None, None, None, None)
            };
        if let Some(service) = service {
            self.s.stock[service] += kg;
        } else {
            self.s.inventory[j] += kg;
        }
        self.s.stats.harvested[j] += kg;
        self.log(
            i,
            "resources",
            "harvest",
            None,
            match (&tool_name, uses_remaining) {
                (Some(tool), Some(uses)) => format!(
                    "{name}: {kg} kg using {tool} ({uses} uses remaining) to {}, {remaining} kg remaining",
                    self.s.data.rooms[destination].key
                ),
                _ => format!(
                    "{name}: {kg} kg to {}, {remaining} kg remaining",
                    self.s.data.rooms[destination].key
                ),
            },
            vec![],
        );
        self.s.events.back_mut().unwrap().payload = Payload::Harvest {
            site,
            kg,
            destination: Some(destination),
            tool: tool_item,
            uses_remaining,
            tool_container,
        };
    }
}

#[test]
fn temperate_seasons() {
    let mut sim = Sim::new(42, 15);
    let winter = sim.weather().celsius;
    let inside = sim.temperature(1);
    sim.advance(182 * 1440);
    assert!(sim.weather().celsius > winter);
    assert_eq!(sim.temperature(1), inside);
    assert_eq!(sim.temperature(3), sim.weather().celsius);
}
