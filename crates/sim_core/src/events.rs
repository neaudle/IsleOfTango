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
    /// The other end of such a load taken by a second pair of hands: the answer
    /// an ACCEPTED request for help is answered with when the hands that asked
    /// are standing with a full hand-load in them. The helper is the one that
    /// very request named, by id, and the load is named by its own ids - the
    /// material, the room it was lifted at, the room whose work waits on it and
    /// the job it unblocks. `kg` is the share that went into the helper's hands.
    CoCarried {
        resource: Id,
        kg: usize,
        /// The room the whole load was lifted at.
        from: Id,
        /// The room whose work is waiting on it.
        to: Id,
        /// The deferred job it is meant to unblock.
        recipe: Id,
        /// The hands that lifted the whole of it.
        carrier: Id,
        /// The hands the accepted request named, now under the other end.
        helper: Id,
    },
    /// One step of a station's order for a part or consumable the depot has and
    /// the station has not: asked, reserved, carried, delivered, or deferred.
    /// `order` is the line in the order book, `stage` which step this is.
    Supply {
        /// One-based position in `State::orders`: the order's own id.
        order: u64,
        part: Id,
        /// The depot room the part is asked at.
        from: Id,
        /// The station room whose store is short of it.
        to: Id,
        stage: Supply,
    },
    /// A shift spent at a place with nothing to do the job with: the work was
    /// done, the thing it was for was not kept.
    Dark {
        duty: Id,
        part: Id,
        room: Id,
    },
    /// The condition a station's own part was found in by the shift spent on the
    /// duty that is named for it: `uses` of the `made` it was made with, read off
    /// the container it lies on. An observation, not a verdict: nothing is asked,
    /// mended or replaced by it.
    Seen {
        /// The shift the part was looked at on.
        duty: Id,
        part: Id,
        /// The room the shift was spent at.
        room: Id,
        /// The container the part was lying on.
        container: Id,
        /// Uses left of the uses the part was made with.
        uses: usize,
        made: usize,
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
    /// One packed serving two residents ate off one pair of hands at the place
    /// they both came out to for the same coast outing: `item` is the serving
    /// that was spent, `peer` the hands it was shared with, `errand` the outing
    /// that put them both there, and `relief` the minutes of hunger the serving
    /// takes off EACH of the pair - half of what it is worth, since it is one
    /// serving between two. One serving, two pairs of hands, on the minute they
    /// come together at the water; nothing is cooked, fetched or bought by it.
    Shared {
        item: Id,
        peer: Id,
        errand: Id,
        relief: i32,
    },
    /// A shift spent on one of the workplace's duties.
    Duty {
        duty: Id,
        minutes: u64,
    },
    /// A shift spent on a duty that belongs to other hands: `owner` is the pair
    /// of hands the duty names, who stand in another settlement than the place
    /// the duty is done at and so cannot come to it, and `room` is that place.
    /// The one peer those very roles qualify - posted to the same place,
    /// working a shift there on that minute - works it in their place. Nobody is
    /// asked, nothing is scheduled, and the duty is worked once, not twice: the
    /// owner works nothing on the minutes they are away.
    Cover {
        duty: Id,
        owner: Id,
        room: Id,
    },
    Decision(Plan),
    Service {
        closed: bool,
        confidence: i32,
    },
    /// A counter that stood shut for the day was kept open by the hands working
    /// the settlement's own workshop on that very minute, for ONE late visitor:
    /// `counter` is the service that was kept open, `worker` the pair of hands
    /// at the workshop that kept it, and the actor of this telling is the one
    /// body it was kept open for. One visitor a day at one counter, and only
    /// while those hands stand at their own bench: nothing is opened on a
    /// schedule, nothing is closed later, and nobody else is served by it.
    Kept {
        counter: Id,
        worker: Id,
    },
    Exchange {
        intent: String,
        trust_delta: [i32; 2],
        #[serde(default)]
        aid: Option<Aid>,
    },
    /// One half of a recorded disagreement spoken to the other half: `breach`
    /// is the `social/accepted` telling that disagreement was, `peer` the pair
    /// of hands it was with, and `room` the place they spoke in. It is the
    /// island's own `apologize` intent, told as its own event so the attempt is
    /// readable: an OFFERED apology, and nothing more. Nothing here accepts it,
    /// forgives anything, or closes the disagreement; the answer is the same
    /// reaction any conversation gets, and the peer keeps their own memory of
    /// the disagreement whatever comes of it.
    Apology {
        breach: u64,
        peer: Id,
        room: Id,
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
    /// A resident learned the bulletin: `channel` 0 radio, 1 quay notice,
    /// 2 a neighbour, 3 the notice at a station reached on foot, 4 a word
    /// carried by hand from the settlement that had it.
    Heard {
        channel: u8,
    },
    /// One word given into a pair of hands in one settlement and told, by the
    /// resident it is named for, in the one they walked to: `from` spoke it, `to`
    /// is named for it, `room` is where it was spoken, and `issued` is the
    /// bulletin it carries. It is the word's own life, not a mail system: there is
    /// no box it is delivered to and no route it is put on, and a word whose
    /// addressee is not where the carrier arrives is a word not told.
    Word {
        from: Id,
        to: Id,
        room: Id,
        issued: Minute,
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
    Failure,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum Supply {
    /// The station's store was found short and the order was written down.
    Asked,
    /// The depot's own stock was set aside for the walk, and the order has a
    /// carrier.
    Reserved,
    /// The part is in the carrier's hands at the depot.
    Lifted,
    /// The part is on the station's own shelf and the order is filled.
    Delivered,
    /// The station's worked-down part is handed into the depot's own spent-parts
    /// bin, carried back by the hands that brought the fresh one.
    Returned,
    /// A worked-out part carried into a workshop was swapped there and then for
    /// the whole spare that shop keeps on its own cabinet: one part for one part,
    /// on the minute the hands carrying the worked-out one walked in.
    Swapped,
    /// The order stands over: the depot has none, no route runs to it, the
    /// weather gives no window, or the carrier turned back.
    Deferred,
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
