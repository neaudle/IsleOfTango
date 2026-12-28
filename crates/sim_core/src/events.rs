//! Publish a complete record and link it to the actor's previous cause.
use super::*;

/// How an event came out for its actor. The kernel settles this once, where
/// the event is logged, so an observer never has to read the wording.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Outcome {
    #[default]
    Fine,
    /// The thing attempted did not happen.
    Failed,
    /// Another resident said no, or it ended in a falling-out.
    Refused,
    /// Weather, dark, sea or sickness stood in the way.
    Hindered,
}
impl Outcome {
    fn is_fine(&self) -> bool {
        *self == Outcome::Fine
    }
    pub fn went_wrong(&self) -> bool {
        !self.is_fine()
    }
    /// The outcome a logged event carries, by the system and kind it is logged under.
    pub fn of(system: &str, kind: &str) -> Self {
        match (system, kind) {
            ("activity" | "chore", "failed")
            | ("chore", "broken")
            | ("vessel", "fault")
            | ("errand", "thin") => Outcome::Failed,
            ("workshop", "gave-up") => Outcome::Failed,
            ("social", "declined" | "quarrel" | "feud") => Outcome::Refused,
            ("workshop" | "lost" | "harbor-help", "refused") => Outcome::Refused,
            ("visit", "rescheduled")
            | ("social", "stranded")
            | ("resources", "rough_seas")
            | ("freight", "delayed" | "shift" | "spoiled")
            | ("work", "dark")
            | ("power", "outage" | "waiting for part")
            | ("ferry", "out of service" | "waiting for part" | "changed plans" | "turned back")
            | ("weather", "heed" | "damage" | "battered" | "spoiled")
            | ("health", "ill")
            | ("nature", "scarce")
            | ("wash house", "soak postponed")
            | ("birthday", "missed" | "called off")
            | ("roads", "worn") => Outcome::Hindered,
            _ => Outcome::Fine,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Aid {
    pub helper: Id,
    pub recipient: Id,
    /// Older exchanges can refer to a favor that was paid back.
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
    /// A step of an outing with a rod (`angling.rs`).
    Fishing,
    GridPower {
        site: Id,
        serving: bool,
    },
    /// A step in a stop of the ferry vessel (`ferry_parts.rs`): its
    /// landing and the spare part involved, if any.
    FerryService {
        ferry: Id,
        part: Option<u32>,
    },
    FeederRepair {
        site: Id,
        workshop: Id,
        part: Option<u32>,
    },
    /// A step in an older resident's supper for a neighbour (`welcome.rs`):
    /// who asked, who was asked, and where it happened.
    Welcome {
        host: Id,
        guest: Id,
        venue: Id,
    },
    RepairAppreciated {
        regard_delta: i32,
    },
    Freight {
        order: u64,
        to: Id,
    },
    /// A resident at their hall door found the inner room they wanted taken
    /// and went to another room of the home (`home_rooms.rs`).
    HomeRoom {
        wanted: Id,
        chose: Id,
    },
    /// A stage in the story of one lost thing (`lost_found.rs`): whose it is,
    /// where it was left, who found it, who saw it set down and named the
    /// owner, and the counter shelf it waits on, as far as each is known.
    LostFound {
        thing: u32,
        owner: Id,
        venue: Id,
        moment: crate::lost_found::FindMoment,
        finder: Option<Id>,
        witness: Option<Id>,
        shelf: Option<Id>,
    },
    Visit {
        venue: Id,
        moment: VisitMoment,
    },
    /// A wildlife count worth telling: which of `ecology::SPECIES`, and how many.
    MeadowHarvest {
        before: u32,
        after: u32,
    },
    Wildlife {
        species: u8,
        count: u32,
    },
    /// One resident's private standing of another moved: by hearsay
    /// (`teller` to `hearer`), or on their own account when the two are the same.
    Standing {
        teller: Id,
        hearer: Id,
        about: Id,
        shift: i32,
    },
    /// A workplace tool signed out, used at the far site, or returned.
    /// `cut` is the kilograms cut on this shift or, on return, on the whole
    /// trip. `carried` is the kilograms brought back for the store.
    ToolCheckout {
        thing: u32,
        resource: Id,
        field: Id,
        uses_left: i32,
        cut: u32,
        carried: usize,
    },
    Workshop {
        thing: u32,
        stage: WorkshopStage,
        peer: Option<Id>,
    },
    Barter {
        first: Id,
        second: Id,
        first_item: Id,
        second_item: Id,
    },
    /// An Icon at a household's door offering to put `member` in touch with
    /// `neighbour`, who has `take` spare and could use `give`
    /// (`neighbourly.rs`). No neighbour when nobody was in or the need had
    /// passed; `accepted` is false when the member declined.
    NeighbourlyCall {
        member: Id,
        neighbour: Option<Id>,
        give: Option<Id>,
        take: Option<Id>,
        accepted: bool,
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
        /// The harvested resource. Several resources can share one site.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        resource: Option<Id>,
        kg: usize,
        #[serde(default)]
        destination: Option<Id>,
        #[serde(default)]
        tool: Option<Id>,
        #[serde(default)]
        uses_remaining: Option<usize>,
        #[serde(default)]
        tool_container: Option<Id>,
        /// The vessel that made this offshore haul.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        boat: Option<u32>,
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
    /// A birthday: how many friends were glad of it.
    Birthday {
        friends: u8,
    },
    /// A step in a birthday supper a friend put on for `celebrant` at the
    /// café table in `venue` (`birthday.rs`): the invitation, each guest who
    /// came or missed it, the supper itself, and a gift remembered later.
    BirthdayParty {
        celebrant: usize,
        venue: usize,
    },
    /// A resident went to a feast (index into `community::FESTIVALS`).
    Festival {
        which: u8,
    },
    /// `teller` mentioned a keepsake from an errand to the one they talked to.
    Tale {
        item: usize,
        teller: usize,
    },
    /// A cold keeps a resident in until `until`.
    Illness {
        until: u64,
        /// Who they caught it from, if it went round a home or a workplace.
        #[serde(default)]
        from: Option<usize>,
    },
    /// A cold has passed after `days` days indoors.
    Recovered {
        days: u64,
    },
    /// A neighbour left a meal with the ill.
    Care {
        item: usize,
        ill: usize,
    },
    /// The year's first autumn gale (0) or first summer fog (1).
    Season {
        kind: u8,
    },
    Dark {
        duty: Id,
        part: Id,
        room: Id,
    },
    /// The condition a station's own part was found in by a kept shift, read off
    /// the registry thing before the shift wears it. An observation only.
    Seen {
        duty: Id,
        part: Id,
        room: Id,
        container: Id,
        /// Uses left of the `made` the part was made with.
        uses: i32,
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
    /// Cloud over Needle Peak sent an outing home.
    CappedOuting {
        destination: Id,
        home: Id,
    },
    /// A good errand brought something home.
    Find {
        errand: Id,
        item: Id,
    },
    /// A keepsake given from one resident to another; `found` is the event
    /// that first brought it home.
    Gift {
        giver: Id,
        receiver: Id,
        item: Id,
        found: Option<u64>,
    },
    /// A shift spent on one of the workplace's duties.
    Duty {
        duty: Id,
        minutes: u64,
    },
    Decision(Plan),
    /// A storm or cold snap: forecast, preparation, damage or the help after.
    Weather {
        spell: storms::SpellKind,
        severity: i32,
        starts: Minute,
        ends: Minute,
    },
    Service {
        closed: bool,
        confidence: i32,
        /// Why the counter was shut ("the cook is ill"), when it was.
        #[serde(default)]
        cause: Option<String>,
    },
    Exchange {
        intent: String,
        trust_delta: [i32; 2],
        #[serde(default)]
        aid: Option<Aid>,
    },
    BenchLesson {
        recipe: Id,
        resource: Id,
        kg: usize,
        practice: bool,
        minutes: Minute,
    },
    Learned {
        specialty: Id,
    },
    AskedSpecialty {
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
    /// Thanks for a returned item. Older saves also recorded missed visits.
    ReturnThanks {
        origin: u64,
        thanked: bool,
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
        /// km/h the resident's belief of the wind is off by (retold news drifts).
        #[serde(default)]
        slip: i16,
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
    /// Two residents fell out. `blame` is each side's own version: whom the
    /// actor holds in the wrong, then whom the peer does.
    Quarrel {
        over: Over,
        blame: [Id; 2],
        trust: i32,
    },
    /// A quarrel was put down: the event that opened it, the days it lasted,
    /// and the friend who urged it, if one did.
    Amends {
        quarrel: u64,
        days: u64,
        mediator: Option<Id>,
    },
    /// A friend of both urged the listener to make it up with `with`.
    Urged {
        with: Id,
        quarrel: u64,
    },
    /// Two residents came to count each other friends.
    Friends {
        trust: [i32; 2],
    },
    /// One resident passed news to another. `believed` is the listener's own
    /// judgement; `garbled` says the retelling turned the blame round.
    Tell {
        tale: Tale,
        who: Id,
        other: Id,
        blame: Option<Id>,
        origin: u64,
        hops: u8,
        confidence: i32,
        believed: bool,
        garbled: bool,
        /// How the listener's trust moved toward each person in it.
        #[serde(default)]
        moved: Vec<(Id, i32)>,
    },
    Failure,
    /// The delivery bot drove into someone, or what came of it (`bot_knocks.rs`).
    Bot,
    /// A moment of the school day (`school.rs`).
    School,
    /// A step in a plan two residents made to meet (`meetup.rs`).
    Meetup,
    /// One packed serving two residents ate off one pair of hands at the place
    /// they both came out to for the same coast outing: `item` is the serving
    /// spent, `peer` the hands it was shared with, `errand` the outing, and
    /// `relief` the minutes of hunger it takes off EACH of the pair. Appended
    /// after `Failure` so older variants keep their positions.
    Shared {
        item: Id,
        peer: Id,
        errand: Id,
        relief: i32,
    },
    /// A road section first wore past the worn line: its street index, the
    /// passes it has carried and its wear in percent. Appended last.
    Worn {
        section: Id,
        passes: u64,
        wear: u8,
    },
    /// A trail section's tread reached its maximum for the first time (or
    /// faded back to nothing after having been trodden: `faded`). Appended last.
    Trail {
        section: Id,
        passes: u64,
        faded: bool,
    },
    /// One step of asking a named resident to repair a broken personal tool:
    /// who asks, who is asked, which tool (serial and item), and which step
    /// this is. Appended last.
    HarborAccount {
        boat: u32,
        fault: usize,
        harbor: Id,
        incident: u64,
        conversation: u64,
    },
    RepairAsk {
        asker: Id,
        repairer: Id,
        thing: u32,
        item: Id,
        stage: RepairStage,
    },
    Clinic,
    Transport,
    CartAssembly {
        parts: Vec<u32>,
        cart: Option<u32>,
    },
    /// A walker weighed open ground against the route at departure: `taken`
    /// when they struck out across it, else they kept to the route.
    /// Minutes are paced.
    Crossing {
        crossing: Id,
        from: Id,
        to: Id,
        minutes: Minute,
        road_minutes: Minute,
        taken: bool,
    },
    FerryOutlookPosted,
    /// The wash house: the copper lit, a soak, a wait or a cold copper,
    /// with the tubs in use at the time.
    WashHouse {
        tubs: u8,
    },
    TableGame,
    FieldGame,
    /// A bout, or an hour of them, in the rope by the Hall yard (`ring.rs`).
    Ring,
    /// Retained for events in older saves.
    Wish,
    /// An Icon stood down for want of company, or somebody came and sat
    /// with it (`custom.rs`). `last_word` is its last conversation before.
    IconCompany {
        icon: Id,
        last_word: Minute,
    },
    /// Retained for events in older saves.
    Exercise,
    /// A departure the access answer refused (`access/journey.rs`): where
    /// they stood, where they meant to go, and the typed reason. The event's
    /// detail is the same failure text as ever. Appended last.
    Access {
        from: Id,
        to: Id,
        blocked: crate::Blocked,
    },
    CrowdYield {
        next: Id,
        retry: Minute,
    },
    /// Historical event retained for saved Chronicles.
    TargetRange,
    Romance,
    InnStay,
    /// A beat of a trip to a far place (`trek.rs`).
    Journey {
        serial: u32,
    },
    FamilyCare,
    FamilyBirth {
        parents: [Id; 2],
    },
    FamilyGrowth,
    FamilyMeal {
        child: Id,
        item: Id,
    },
    RoadRefuel {
        vehicle: usize,
        grams: u32,
    },
    IconCharge {
        dock: Id,
    },
    /// Something said of, or done with, a thing that has a name (`legends.rs`).
    Legend {
        thing: u32,
    },
    /// Something set down on a strand that the tide came for, and what
    /// came of it (`tideline.rs`).
    Tideline {
        serial: u32,
    },
    /// A turn of work on a corner made over for someone, or what came of
    /// it (`nook.rs`).
    Nook {
        serial: u32,
    },
    /// An armful of shopping that went down in the lane, and what came
    /// of it (`spill.rs`).
    Spill {
        serial: u32,
    },
    /// An umbrella the wind had a go at, and what came of it (`gust.rs`).
    Gust {
        serial: u32,
    },
    /// A hauled load that got away on a hill, and what came of it
    /// (`runaway.rs`).
    Runaway {
        serial: u32,
    },
    /// A gull that went for somebody's dinner out of doors, and what came
    /// of it (`snatch.rs`).
    Snatch {
        serial: u32,
    },
    /// A tail that came round into somebody as its owner turned to go,
    /// and what came of it (`sweep.rs`); `u32::MAX` for a rag coming off.
    Sweep {
        serial: u32,
    },
    /// A launch that eased off the pier under somebody stepping ashore,
    /// and what came of it (`gangway.rs`); `u32::MAX` for a line parting.
    Gangway {
        serial: u32,
    },
    /// A basket of fish hauled up a pier and put on the scale
    /// (`landing.rs`).
    Basket {
        serial: u32,
    },
    /// A slide made on a lane in a frost, and what happened on it
    /// (`ice.rs`).
    Slide {
        serial: u32,
    },
    /// A blanket taken out of doors, and what the wind did with it
    /// (`picnic.rs`).
    Picnic {
        serial: u32,
    },
    /// Somebody was not where they always are and a regular noticed, or
    /// the two talked and the question was asked (`habits.rs`).
    Habit {
        serial: u32,
    },
    /// A bicycle that went from under its rider, and what came of it
    /// (`cycling.rs`); `u32::MAX` for a wheel trued with no spill kept.
    Cycling {
        serial: u32,
    },
    /// Something that changed between two people as they passed on the
    /// lane (`passing.rs`); `u32::MAX` for a friendship that only lapsed.
    Pass {
        serial: u32,
    },
    /// A drive along one of the long roads and whom the truck stopped
    /// for (`lifts.rs`).
    Lift {
        serial: u32,
    },
    /// Half a packed serving each while waiting for the same launch.
    FerryLunch { item: Id, relief: i32 },
}

/// Where a request to repair a broken personal tool stands.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum RepairStage {
    /// The owner settled on whom to ask.
    Chosen,
    /// The request was made and agreed to: the repairer has the tool and a
    /// job for it.
    Accepted,
    /// The request was made and turned down.
    Refused,
    /// The request was made, and the repairer could not take it on yet.
    Busy,
    /// The owner gave up and threw the tool away.
    GivenUp,
    /// The owner has the mended tool back.
    Collected,
}
/// What a falling-out was about.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum Over {
    /// Sharp words in a conversation.
    Words,
    /// A favor left unreturned for too long.
    Unpaid,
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
    #[serde(default, skip_serializing_if = "Outcome::is_fine")]
    pub outcome: Outcome,
    /// What kind of evidence some of `parents` are, with the people, place,
    /// thing and minute they carry (`causes.rs`). Every link's event is also
    /// in `parents`; a parent without a link is [`Why::Recorded`]. Older saves
    /// have none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<Cause>,
    /// The words spoken, when the event is a conversation (`dialogue.rs`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub said: Vec<crate::dialogue::Line>,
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
        parents: Vec<u64>,
    ) -> u64 {
        self.log_linked(i, system, kind, peer, detail, payload, parents, vec![])
    }
    /// Log an event whose causes are typed evidence. Each link's event joins
    /// `parents` (so every reader of parents still sees it), and a link
    /// without a minute takes its cause's own time from the ring.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn log_caused(
        &mut self,
        i: Id,
        system: &str,
        kind: &str,
        peer: Option<Id>,
        detail: String,
        payload: Payload,
        causes: Vec<Cause>,
    ) -> u64 {
        let mut parents = Vec::new();
        let mut links = Vec::new();
        for mut c in causes.into_iter().filter(|c| c.event > 0) {
            if parents.contains(&c.event) {
                continue;
            }
            parents.push(c.event);
            if c.at.is_none() {
                c.at = self.s.event(c.event).map(|e| e.time);
            }
            links.push(c);
        }
        self.log_linked(i, system, kind, peer, detail, payload, parents, links)
    }
    #[allow(clippy::too_many_arguments)]
    fn log_linked(
        &mut self,
        i: Id,
        system: &str,
        kind: &str,
        peer: Option<Id>,
        detail: String,
        payload: Payload,
        mut parents: Vec<u64>,
        links: Vec<Cause>,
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
            outcome: Outcome::of(system, kind),
            kind: kind.into(),
            system: system.into(),
            detail,
            parents,
            links,
            said: vec![],
        });
        if let Some(e) = s.events.back() {
            s.history.note(e);
        }
        self.remember_chain(id);
        let s = &mut self.s;
        if s.events.len() > causes::RING {
            s.events.pop_front();
        }
        self.edit(i).cause = id;
        id
    }
}
