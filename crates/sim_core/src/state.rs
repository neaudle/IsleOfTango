//! Persistent runtime records. Field order also defines snapshot serialization.

use super::*;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Payload {
    Repair {
        section: Id,
        resource: Id,
        kg: usize,
    },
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

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Plan {
    pub act: Act,
    pub to: Id,
    pub peer: Option<Id>,
    pub score: i32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Belief {
    pub district: usize,
    pub day: u64,
    pub closed: bool,
    pub source: Id,
    pub confidence: i32,
    pub evidence: u64,
    pub time: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Bond {
    pub trust: i32,
    pub familiar: u32,
    pub cause: u64,
    pub owed: i32,
}

#[derive(Clone, Debug, Component, Serialize, Deserialize)]
pub struct Agent {
    /// Personal observations of empty meal counters, keyed by service ID.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub retry_meal: BTreeMap<Id, Minute>,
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
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    #[serde(default)]
    pub surfaces: Vec<Surface>,
    #[serde(default)]
    pub inventory: Vec<usize>,
    #[serde(default)]
    pub container_inventory: Vec<Vec<usize>>,
    #[serde(default)]
    pub container_uses: Vec<Vec<usize>>,
    pub version: u32,
    pub seed: u64,
    pub clock: Clock,
    pub data: Content,
    pub stats: Stats,
    pub events: VecDeque<Event>,
    pub stock: Vec<usize>,
    pub day: u64,
}
