//! Publish a complete record and link it to the actor's previous cause.
use super::*;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Aid {
    pub helper: Id,
    pub recipient: Id,
    pub repayment: bool,
    pub origin: Option<u64>,
    pub strain_before: i32,
    pub relief: i32,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChoreStage {
    Begun,
    Resumed,
    Broken,
    Done,
    Abandoned,
    Failed,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Payload {
    Barter {
        first: Id,
        second: Id,
        first_item: Id,
        second_item: Id,
    },
    Wage {
        amount: u64,
    },
    Trade {
        seller: Id,
        buyer: Id,
        item: Id,
        quantity: usize,
        price: u64,
    },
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
    Haul {
        resource: Id,
        kg: usize,
        trips: usize,
        destination: Id,
        #[serde(default)]
        vehicle: Option<Id>,
    },
    /// A material lifted into someone's hands at the room that has it, for a
    /// job at another room that cannot be worked without it.
    Fetch {
        resource: Id,
        kg: usize,
        /// The room it was lifted from.
        from: Id,
        /// The room whose work is waiting on it.
        to: Id,
        /// The deferred job it is meant to unblock.
        recipe: Id,
        /// The choice that asked for it.
        request: u64,
    },
    /// The same material put into the store of the room that asked for it.
    Deliver {
        resource: Id,
        kg: usize,
        /// The room it was carried from.
        from: Id,
        /// The room whose store holds it now.
        to: Id,
        recipe: Id,
        request: u64,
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
        /// The leisure activity the resident was at, when this was leisure.
        #[serde(default)]
        hobby: Option<Id>,
        /// Whether it was raining or snowing on them while they were at it.
        #[serde(default)]
        precip: bool,
    },
    /// A small adventure or off-work task, and whether anything came of it.
    Errand {
        errand: Id,
        minutes: u64,
        good: bool,
    },
    /// A shift spent on one of the workplace's duties.
    Duty {
        duty: Id,
        minutes: u64,
    },
    Decision(Plan),
    Service {
        closed: bool,
        confidence: i32,
    },
    Exchange {
        intent: String,
        trust_delta: [i32; 2],
        #[serde(default)]
        aid: Option<Aid>,
    },
    Learned {
        specialty: Id,
    },
    Pastime {
        trial: Trial,
        hobby: Id,
        trust: i32,
        lift: i32,
    },
    Revisit {
        origin: u64,
        available: bool,
    },
    /// A choice the bulletin changed: what the resident gave up for it.
    Heed {
        instead: Act,
        wind_kmh: u64,
        limit: u64,
    },
    /// Two residents turned back at the same quay by the same wind: `heeded` is how many of them
    /// had the bulletin that warned of it.
    Stranded {
        wind_kmh: u64,
        trust: i32,
        heeded: u8,
    },
    /// A resident learned the bulletin: `channel` 0 radio, 1 quay notice,
    /// 2 a neighbour, 3 the notice at a station reached on foot.
    Heard {
        channel: u8,
    },
    /// A boat put out: which, from where, to where, and the minutes it will take.
    Voyage {
        thing: u32,
        from: Id,
        to: Id,
        minutes: u64,
    },
    /// A made thing developed a fault while in use.
    Fault {
        thing: u32,
        fault: usize,
        left: i32,
    },
    /// A shift spent putting a made thing right.
    Mend {
        thing: u32,
        fault: Option<usize>,
        left: i32,
    },
    /// An everyday chore: begun, taken up again, broken off, finished, given
    /// up, or not possible. `with` is a household member who shared it.
    Chore {
        chore: Id,
        stage: ChoreStage,
        minutes: u64,
        with: Option<Id>,
    },
    /// An individual object moved, changed hands, was lent, returned or lost.
    Object {
        thing: u32,
        item: Option<Id>,
        from: Place,
        to: Place,
        owner: Owner,
        act: ObjectAct,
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
impl Sim {
    pub(super) fn log(
        &mut self,
        i: Id,
        system: &str,
        kind: &str,
        peer: Option<Id>,
        detail: String,
        payload: Payload,
        mut parents: Vec<u64>,
    ) -> u64 {
        let room = self.get(i).room;
        let cause = self.get(i).cause;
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
}
