//! Village stories told from recorded events: gifts, favours, feuds, storms
//! and the rest. Sparse evidence for an observer. No report feeds back into
//! planning. The CLI's `--stories` and the Preview's Chronicle both read it.
use crate::*;
use std::collections::BTreeMap;
use std::fmt::Write;

#[derive(Default)]
pub struct Stories {
    packed: BTreeMap<(Id, Id), Event>,
    disagreements: BTreeMap<(Id, Id), Event>,
    prior: BTreeMap<u64, Event>,
    reports: BTreeMap<u64, Event>,
    taught: BTreeMap<(Id, Id), u64>,
    /// Keepsakes brought home, by the errand that found them.
    finds: BTreeMap<u64, Event>,
    /// Colds by the event that wrote them, so a meal left for the ill can open on them.
    colds: BTreeMap<u64, Event>,
    /// How many went to each feast, by day and room.
    feasts: BTreeMap<(u64, usize), u32>,
    threads: BTreeMap<u64, Vec<Event>>,
    /// A delivery awaiting a later craft using the same material and store: the
    /// delivery, the material it is made of, the room whose store holds it and
    /// the minute it came in.
    loads: BTreeMap<u64, Load>,
    /// A half hour of help at a bench, keyed by the accepted offer or request
    /// of help it grew out of, and waiting for the events the kernel writes as
    /// its effect.
    hands: BTreeMap<u64, Hand>,
    /// The help each resident is party to, newest last, so a half hour spent at
    /// a bench can be joined back to the help it came out of.
    owing: BTreeMap<Id, Vec<u64>>,
    /// Each accepted help the island owes an answer to, kept under its own id,
    /// so a later choice that names that id as its reason can be told beside the
    /// help it was written as the effect of.
    favors: BTreeMap<u64, Event>,
    /// Each spell of hard weather by the minute it breaks, told from the
    /// weather events the kernel wrote for it.
    spells: BTreeMap<Minute, Gust>,
    /// The damage event that opened each spell, so an illness the kernel wrote
    /// as caused by it is joined to that spell.
    broke: BTreeMap<u64, Minute>,
    /// Quarrels and refused talks of the last fortnight, oldest first, so a
    /// feud can be told from the first snub between the two.
    rubs: std::collections::VecDeque<Event>,
    /// Every feud episode, in the order they opened.
    feuds: Vec<Feud>,
    /// The episode still open for each directed pair (holder, target).
    grudges: BTreeMap<(Id, Id), usize>,
    /// The last mend each directed pair wrote, so a later feud's look back
    /// stops there.
    mended: BTreeMap<(Id, Id), u64>,
    /// The last good word heard, to be told if a mend follows it at once.
    good_word: Option<Event>,
}

/// One resident's feud with another, as the kernel wrote it: the quarrels and
/// refused talks between the two before it, the `social/feud` that opened it,
/// anyone else who opened a feud against the same target within five minutes,
/// a good word heard just before the mend, and the holder's own `social/mend`.
struct Feud {
    holder: Id,
    target: Id,
    before: Vec<Event>,
    opened: Event,
    also: Vec<Event>,
    word: Option<Event>,
    mend: Option<Event>,
}

/// How long before a feud its quarrels and refused talks are looked for.
const FEUD_LOOKBACK: Minute = 14 * 1440;
/// How soon after a feud another resident's feud with the same target is named.
const FEUD_ALSO: Minute = 5;

/// One storm or cold snap as the kernel recorded it: the forecast, the
/// minute it broke, who it laid low, who took whom in, the morning it had
/// passed and who helped clear up. Every part is an event carrying the spell's
/// own `Payload::Weather`, or an illness whose cause is the damage event.
struct Gust {
    spell: storms::Spell,
    forecast: Option<Event>,
    /// Households that secured, battened, stocked up or looked in on someone.
    ready: usize,
    broke: Option<Event>,
    sick: usize,
    shelter: Vec<(Id, Id)>,
    /// The first aftermath written once the spell had actually ended; the
    /// kernel can write one at a dawn while it is still blowing.
    passed: Option<Event>,
    aid: Vec<(Id, Id)>,
    /// Every event of the spell, to find the history moments it left.
    ids: Vec<u64>,
    /// The events the story cites.
    cited: Vec<u64>,
}

/// One story as told: the day of its last event, its kind, the sentence,
/// the recorded events it stands on, and the residents and rooms those
/// events name. Nothing in it is inferred beyond what `told` wrote.
#[derive(Clone, Debug, PartialEq)]
pub struct Told {
    /// Stable key within the category as the account gains an aftermath.
    pub opening: u64,
    /// The id of the latest event it tells.
    pub last: u64,
    /// The 0-based day of that event.
    pub day: u64,
    pub category: &'static str,
    pub story: String,
    /// The events it cites, oldest first.
    pub cited: Vec<u64>,
    /// Everyone the cited events name, in first-seen order.
    pub people: Vec<Id>,
    /// Every room the cited events were written at, in first-seen order.
    pub rooms: Vec<Id>,
}

impl Told {
    fn of(
        last: u64,
        day: u64,
        category: &'static str,
        story: String,
        events: &[&Event],
        more: &[Id],
    ) -> Self {
        let mut people = vec![];
        let mut rooms = vec![];
        for e in events {
            let parents = match &e.payload {
                Payload::FamilyBirth { parents } => parents.as_slice(),
                _ => &[],
            };
            for who in [Some(e.actor), e.peer]
                .into_iter()
                .flatten()
                .chain(parents.iter().copied())
            {
                if !people.contains(&who) {
                    people.push(who);
                }
            }
            if !rooms.contains(&e.room) {
                rooms.push(e.room);
            }
        }
        for &who in more {
            if !people.contains(&who) {
                people.push(who);
            }
        }
        Self {
            opening: last,
            last,
            day,
            category,
            story,
            cited: events.iter().map(|e| e.id).collect(),
            people,
            rooms,
        }
    }

    /// The CLI's printed row.
    pub fn line(&self) -> String {
        let ids = self
            .cited
            .iter()
            .map(|id| format!("#{id}"))
            .collect::<Vec<_>>()
            .join(", ");
        format!(
            "**Day {} | {}**  {}  ({ids})",
            self.day + 1,
            self.category,
            self.story
        )
    }

    pub fn involves(&self, who: Id) -> bool {
        self.people.contains(&who)
    }
}

/// A thing's name with "a" or "an" before it ("an acorn", "a shell").
fn with_article(thing: &str) -> String {
    let an = thing.starts_with(['A', 'E', 'I', 'O', 'U', 'a', 'e', 'i', 'o', 'u']);
    format!("{} {thing}", if an { "an" } else { "a" })
}

fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// One resident's half hour of help at a bench, told from the events the kernel
/// writes as its effect: the accepted offer or request of help, the half hour
/// each of the pair then spent at that bench, and the tool that changed hands
/// there. Nothing in it is inferred from two residents standing in one room.
#[derive(Clone)]
struct Hand {
    /// The accepted offer or request of help itself.
    asked: Event,
    /// The half hours at the bench that name that help as their cause, one per
    /// resident of the pair.
    worked: Vec<Event>,
    /// The tool the kernel put into the helped resident's hands at that minute.
    tool: Option<Event>,
}

/// A delivery associated with a later craft by material, room and time.
/// The stock does not record which delivered kilograms a craft consumed.
#[derive(Clone)]
struct Load {
    /// The delivery itself, which carries the choice that asked for the load.
    delivered: Event,
    /// The material that came in.
    material: Id,
    /// The room whose store holds it.
    room: Id,
    /// The minute it came in.
    at: Minute,
}

impl Stories {
    pub fn observe(&mut self, history: &impl Lookup<Item = Event>, e: &Event) {
        if e.system == "social" {
            self.feud_event(e);
        }
        // A change in both people's trust is observable. We cannot infer
        // forgiveness, or that the argument caused a later offer.
        if let Payload::Exchange {
            intent,
            trust_delta,
            aid,
        } = &e.payload
        {
            let peer = e.peer.unwrap();
            let pair = (e.actor.min(peer), e.actor.max(peer));
            if intent == "disagree" && trust_delta.iter().all(|&v| v < 0) {
                self.disagreements.insert(pair, e.clone());
            } else if aid.is_some()
                && let Some(prior) = self.disagreements.remove(&pair)
                && prior.time / 1440 < e.time / 1440
            {
                self.prior.insert(e.id, prior);
            }
            // An accepted offer or request of help is the start of a half hour
            // of work, not a story yet. It becomes one only if the kernel goes
            // on to write that half hour at the room they both work at.
            if let Some(aid) = aid {
                let hand = Hand {
                    asked: e.clone(),
                    worked: vec![],
                    tool: None,
                };
                // The help starts its own chain, so the half hours that come
                // out of it are cited beside it. A help that grows into a
                // repayment keeps joining the exchange it repays, as before.
                self.hands.insert(e.id, hand);
                // An accepted help that leaves one of them owing is the one a
                // later walk can be told as standing on.
                if !aid.repayment {
                    self.favors.insert(e.id, e.clone());
                }
                for &who in &[aid.helper, aid.recipient] {
                    let owed = self.owing.entry(who).or_default();
                    owed.push(e.id);
                    // Only the four most recent are worth looking back for.
                    let keep = owed.len().saturating_sub(4);
                    owed.drain(..keep).for_each(drop);
                }
            }
        }
        if let Payload::Weather {
            spell,
            severity,
            starts,
            ends,
        } = &e.payload
        {
            self.weather(
                e,
                storms::Spell {
                    kind: *spell,
                    starts: *starts,
                    ends: *ends,
                    severity: *severity,
                },
            );
            return;
        }
        // Laid low by the spell: the kernel writes the damage as the cause.
        if matches!(e.payload, Payload::Illness { .. })
            && let Some(g) = e
                .parents
                .first()
                .and_then(|p| self.broke.get(p))
                .and_then(|s| self.spells.get_mut(s))
        {
            g.sick += 1;
            g.ids.push(e.id);
            g.cited.push(e.id);
        }
        let root = match &e.payload {
            Payload::Service { closed: true, .. } if e.kind == "share" => {
                self.reports.insert(e.id, e.clone());
                return;
            }
            // A lone parent can just be the previous action. Require explicit
            // evidence in addition to the resident's ordinary timeline.
            Payload::Decision(p)
                if p.act == Act::Eat && p.packed.is_none() && e.parents.len() > 1 =>
            {
                let Some(report) = self.reports.get(&e.parents[0]) else {
                    return;
                };
                if report.peer != Some(e.actor) {
                    return;
                }
                self.threads.insert(e.id, vec![report.clone()]);
                e.id
            }
            Payload::Pastime { trial, .. } => trial.root,
            Payload::Exchange { aid: Some(a), .. } => a.origin.unwrap_or(e.id),
            Payload::Revisit { origin, .. } => *origin,
            // A walk taken in search of the person who helped stands on that
            // help: the kernel writes the accepted exchange's own id into the
            // choice that sends them off for them. It is that id which joins
            // the two, never the minute the pair of events fell at, nor the two
            // residents being seen in one room.
            Payload::Decision(p) if p.act == Act::Personal && p.peer.is_some() => {
                let Some(helped) = e
                    .parents
                    .first()
                    .and_then(|id| self.favors.get(id))
                    .cloned()
                else {
                    return;
                };
                // The help keeps its own chain, where the arrival and any
                // repayment are told. This is the choice to set out, told by
                // itself, and the help it stands on opens it.
                self.threads.insert(e.id, vec![helped]);
                e.id
            }
            // What an errand brought home opens a story; handed on, the gift
            // is told after it by the cause links the kernel wrote.
            Payload::Find { .. } => {
                if let Some(&errand) = e.parents.first() {
                    self.finds.insert(errand, e.clone());
                }
                e.id
            }
            Payload::Gift {
                found, giver, item, ..
            } => {
                if let Some(find) = found
                    .and_then(|f| self.finds.get(&f))
                    .filter(|f| {
                        f.actor == *giver
                            && matches!(f.payload, Payload::Find { item:k, .. } if k == *item)
                    })
                    .cloned()
                {
                    self.threads.insert(e.id, vec![find]);
                } else if let Some(chain) = found.and_then(|f| self.threads.get(&f))
                    && let Some(last) = chain.last()
                    && matches!(last.payload, Payload::Gift {receiver, item:k, ..} if receiver == *giver && k == *item)
                {
                    // A bounded account even if the keepsake circles the island.
                    let mut history = Vec::new();
                    if let Some(first) = chain
                        .first()
                        .filter(|e| matches!(e.payload, Payload::Find { .. }))
                    {
                        history.push(first.clone());
                    }
                    history.push(last.clone());
                    self.threads.insert(e.id, history);
                }
                e.id
            }
            Payload::Decision(p) if second_thoughts(p) => e.id,
            // An inquiry is told whole, from the case opening to its ruling,
            // under the first report it took up. A report or weak lead no
            // case took up is not a story.
            Payload::Inquiry { case, origin, .. } if *case > 0 => *origin,
            Payload::Recovered { .. }
            | Payload::Birthday { .. }
            | Payload::FamilyGrowth
            | Payload::FamilyMeal { .. }
            | Payload::FamilyBirth { .. }
            | Payload::Season { .. }
            | Payload::Tale { .. } => e.id,
            Payload::Illness { .. } => {
                self.colds.insert(e.id, e.clone());
                e.id
            }
            Payload::Care { .. } => {
                if let Some(cold) = e.parents.iter().find_map(|p| self.colds.get(p)).cloned() {
                    self.threads.insert(e.id, vec![cold]);
                }
                e.id
            }
            Payload::Visit {
                moment:
                    crate::VisitMoment::Welcomed { .. }
                    | crate::VisitMoment::Rescheduled { .. }
                    | crate::VisitMoment::Invited { .. }
                    | crate::VisitMoment::Lapsed { .. },
                ..
            } => e.id,
            Payload::Potluck { .. } if matches!(e.kind.as_str(), "served" | "postponed") => e.id,
            Payload::BirthdayParty { .. } if e.kind == "held" => e.id,
            // The first to arrive opens the evening's story; the rest are counted.
            Payload::Festival { .. } => {
                let seen = self.feasts.entry((e.time / 1440, e.room)).or_default();
                *seen += 1;
                if *seen > 1 {
                    return;
                }
                e.id
            }
            // Two people sent back from the same quay by the same wind.
            Payload::Stranded { .. } => e.id,
            Payload::AirService { .. }
                if matches!(
                    e.kind.as_str(),
                    "incident" | "response" | "helped" | "unaided"
                ) =>
            {
                e.id
            }
            Payload::Learned { specialty } => {
                if let Some(&lesson) = self.taught.get(&(e.peer.unwrap(), *specialty)) {
                    let prior = self.threads[&lesson].last().unwrap().clone();
                    self.threads.insert(e.id, vec![prior]);
                }
                self.taught.insert((e.actor, *specialty), e.id);
                e.id
            }
            // A half hour spent at a bench is the kernel's own record of a help
            // being worked. It joins to the help that caused it - by the cause
            // id the kernel writes into it, across the one event the kernel
            // logged in between - and by the pair of hands that spent it there.
            Payload::Activity {
                act: Act::Assist, ..
            } => match self.helped_at(history, e) {
                Some(root) => root,
                None => return,
            },
            Payload::Object { .. } if e.kind == "handover" => {
                // A tool put into the helped resident's hands at that very
                // minute is part of the same half hour, and is the plainest
                // thing to report about it.
                self.tool_at(history, e);
                e.id
            }
            Payload::Item { item, .. } => {
                let key = (e.actor, *item);
                match e.kind.as_str() {
                    "packed" => {
                        self.packed.insert(key, e.clone());
                        return;
                    }
                    "use" => {
                        let Some(origin) = self.packed.remove(&key) else {
                            return;
                        };
                        self.threads.insert(e.id, vec![origin]);
                        e.id
                    }
                    // A holder change breaks provenance. A serving eaten
                    // straight from a counter does not touch carried stock.
                    "take" | "place" => {
                        self.packed.remove(&key);
                        return;
                    }
                    _ => return,
                }
            }
            // Why a resident is not where their work is. The choice that asked
            // for a material, the load lifted for it and the load put in the
            // store are one walk, joined by the event id of the choice the
            // kernel wrote into the load itself and by the hands that carried
            // it - not by two events that fell at a like minute.
            Payload::Decision(p) if p.act == Act::Fetch => e.id,
            Payload::Fetch { request, .. } => *request,
            Payload::Deliver {
                resource,
                to,
                request,
                ..
            } => {
                self.loads.insert(
                    *request,
                    Load {
                        delivered: e.clone(),
                        material: *resource,
                        room: *to,
                        at: e.time,
                    },
                );
                *request
            }
            // Associate a delivery with a later craft at the same store that
            // consumes the same material; this does not prove lot identity.
            Payload::Craft { inputs, .. } => {
                let asked = self
                    .loads
                    .iter()
                    .find(|(_, load)| {
                        load.room == e.room
                            && load.at <= e.time
                            && inputs.iter().any(|(j, _)| *j == load.material)
                    })
                    .map(|(asked, _)| *asked);
                match asked.and_then(|asked| self.loads.remove(&asked)) {
                    Some(load) => {
                        self.threads.insert(e.id, vec![load.delivered]);
                        e.id
                    }
                    // No store was waiting on this job: an ordinary craft.
                    None => return,
                }
            }
            _ => return,
        };
        self.threads.entry(root).or_default().push(e.clone());
    }

    /// One weather event, filed under the spell its payload names.
    fn weather(&mut self, e: &Event, spell: storms::Spell) {
        let g = self.spells.entry(spell.starts).or_insert_with(|| Gust {
            spell,
            forecast: None,
            ready: 0,
            broke: None,
            sick: 0,
            shelter: vec![],
            passed: None,
            aid: vec![],
            ids: vec![],
            cited: vec![],
        });
        g.ids.push(e.id);
        match e.kind.as_str() {
            "forecast" if g.forecast.is_none() => {
                g.forecast = Some(e.clone());
                g.cited.push(e.id);
            }
            "secure" | "check_on" | "stock_up" | "batten" => g.ready += 1,
            "damage" if g.broke.is_none() => {
                g.broke = Some(e.clone());
                g.cited.push(e.id);
                self.broke.insert(e.id, spell.starts);
            }
            "shelter" if g.broke.is_some() => {
                if let Some(guest) = e.peer {
                    g.shelter.push((e.actor, guest));
                    g.cited.push(e.id);
                }
            }
            "aftermath" if g.passed.is_none() && e.time >= spell.ends => {
                g.passed = Some(e.clone());
                g.cited.push(e.id);
            }
            "mutual_aid" if g.passed.as_ref().is_some_and(|p| e.parents.contains(&p.id)) => {
                if let Some(helped) = e.peer {
                    g.aid.push((e.actor, helped));
                    g.cited.push(e.id);
                }
            }
            _ => {}
        }
    }

    /// One social event, read for the feuds it opens, closes or leads up to.
    /// A feud is kept per directed pair: the resident holding the grudge and
    /// its target. Only that holder's own mend closes it.
    fn feud_event(&mut self, e: &Event) {
        let Some(peer) = e.peer else {
            return;
        };
        match (e.kind.as_str(), &e.payload) {
            ("quarrel", Payload::Quarrel { .. }) | ("declined", _) => {
                while self
                    .rubs
                    .front()
                    .is_some_and(|r| r.time + FEUD_LOOKBACK < e.time)
                {
                    self.rubs.pop_front();
                }
                self.rubs.push_back(e.clone());
            }
            ("gossip", Payload::Standing { shift, .. }) if *shift > 0 => {
                self.good_word = Some(e.clone());
            }
            ("feud", Payload::Standing { .. }) => {
                let (holder, target) = (e.actor, peer);
                // Someone else who opened a feud against the same target in
                // the five minutes after an opening is named in that story.
                // Only the timing is told: the kernel records no link.
                for f in self.feuds.iter_mut().rev() {
                    if f.opened.time + FEUD_ALSO < e.time {
                        break;
                    }
                    if f.target == target && f.holder != holder && f.opened.time <= e.time {
                        f.also.push(e.clone());
                    }
                }
                // The quarrels and refused talks between the two, either way
                // round, in the fortnight before, and since the holder's last
                // mend with this target.
                let since = self.mended.get(&(holder, target)).copied().unwrap_or(0);
                let before = self
                    .rubs
                    .iter()
                    .filter(|r| {
                        let with = r.peer.unwrap_or(r.actor);
                        r.id > since
                            && r.id < e.id
                            && r.time + FEUD_LOOKBACK >= e.time
                            && ((r.actor, with) == (holder, target)
                                || (r.actor, with) == (target, holder))
                    })
                    .cloned()
                    .collect();
                self.grudges.insert((holder, target), self.feuds.len());
                self.feuds.push(Feud {
                    holder,
                    target,
                    before,
                    opened: e.clone(),
                    also: vec![],
                    word: None,
                    mend: None,
                });
            }
            ("mend", Payload::Standing { .. }) => {
                let (holder, target) = (e.actor, peer);
                self.mended.insert((holder, target), e.id);
                let word = self.good_word.take().filter(|g| {
                    g.id + 1 == e.id
                        && matches!(g.payload, Payload::Standing { hearer, about, .. }
                            if hearer == holder && about == target)
                });
                if let Some(k) = self.grudges.remove(&(holder, target)) {
                    let f = &mut self.feuds[k];
                    f.word = word;
                    f.mend = Some(e.clone());
                }
            }
            _ => {}
        }
    }

    /// A feud told in order from the first quarrel or refused talk between the
    /// two, through the opening, to the holder's mend or a grudge still open.
    /// Returns the latest event told, the story and the events it cites.
    fn feud_story<'a>(&self, sim: &Sim, f: &'a Feud) -> (&'a Event, String, Vec<u64>) {
        let d = &sim.state().data;
        let name = |i: Id| d.people[i].name.as_str();
        let mut told: Vec<&Event> = f.before.iter().collect();
        told.push(&f.opened);
        told.extend(f.also.iter());
        told.extend(f.word.iter());
        told.extend(f.mend.iter());
        told.sort_by_key(|e| (e.time, e.id));
        let (holder, target) = (name(f.holder), name(f.target));
        let mut s = String::new();
        let mut day = None;
        for e in &told {
            let when = if day == Some(e.time / 1440) {
                format!("At {:02}:{:02}", e.time / 60 % 24, e.time % 60)
            } else {
                format!(
                    "On day {} at {:02}:{:02}",
                    e.time / 1440 + 1,
                    e.time / 60 % 24,
                    e.time % 60
                )
            };
            day = Some(e.time / 1440);
            let (who, other) = (name(e.actor), e.peer.map_or("", name));
            let what = match (&e.payload, e.kind.as_str()) {
                (Payload::Quarrel { over, .. }, _) => format!(
                    "{who} and {other} fell out over {}",
                    match over {
                        Over::Words => "sharp words",
                        Over::Unpaid => "an unreturned favor",
                    }
                ),
                (_, "declined") => format!("{who} wanted to talk and {other} turned them away"),
                (_, "feud") if e.id == f.opened.id => {
                    format!("{holder} would no longer sit with {target}, and a feud began")
                }
                (_, "feud") => format!("{who} also fell out with {target}"),
                (Payload::Standing { teller, .. }, "gossip") => {
                    format!("{} spoke well of {target} to {holder}", name(*teller))
                }
                _ => format!("{holder} let the grudge against {target} go"),
            };
            if !s.is_empty() {
                s.push(' ');
            }
            write!(s, "{when}, {what}.").unwrap();
        }
        if f.mend.is_none() {
            write!(s, " {holder}'s grudge against {target} is still open.").unwrap();
        }
        let last = *told.last().unwrap();
        (last, s, told.iter().map(|e| e.id).collect())
    }

    /// A spell of hard weather told from onset to end, with the history the
    /// island kept of it. Returns the latest event told and the story; None
    /// when neither the forecast nor the onset was seen.
    fn storm_story<'a>(&self, sim: &Sim, g: &'a Gust) -> Option<(&'a Event, String)> {
        let d = &sim.state().data;
        let name = |i: Id| d.people[i].name.as_str();
        let clock = |t: Minute| format!("{:02}:{:02}", t / 60 % 24, t % 60);
        let what = g.spell.name();
        let mut s = String::new();
        let mut last = None;
        if let Some(f) = &g.forecast {
            write!(
                s,
                "On day {}, {} brought word of a {what} due the next day, and {} made ready.",
                f.time / 1440 + 1,
                name(f.actor),
                count(g.ready, "resident", "residents")
            )
            .unwrap();
            last = Some(f);
        }
        if let Some(b) = &g.broke {
            if !s.is_empty() {
                s.push(' ');
            }
            write!(
                s,
                "On day {} at {} the {what} broke over the island (force {})",
                g.spell.starts / 1440 + 1,
                clock(g.spell.starts),
                g.spell.severity
            )
            .unwrap();
            if g.sick > 0 {
                write!(
                    s,
                    ", and {} {} laid low by it",
                    count(g.sick, "resident", "residents"),
                    if g.sick == 1 { "was" } else { "were" }
                )
                .unwrap();
            }
            s.push('.');
            for &(host, guest) in g.shelter.iter().take(2) {
                write!(s, " {} took {} in.", name(host), name(guest)).unwrap();
            }
            if g.shelter.len() > 2 {
                write!(s, " {} more were taken in.", g.shelter.len() - 2).unwrap();
            }
            last = Some(b);
            match &g.passed {
                Some(p) => {
                    write!(
                        s,
                        " By day {} it had passed, having blown until {} on day {}.",
                        p.time / 1440 + 1,
                        clock(g.spell.ends),
                        g.spell.ends / 1440 + 1
                    )
                    .unwrap();
                    for &(helper, helped) in g.aid.iter().take(2) {
                        write!(
                            s,
                            " {} helped {} clear up after it.",
                            name(helper),
                            name(helped)
                        )
                        .unwrap();
                    }
                    last = Some(p);
                }
                None => s.push_str(" It had not yet passed."),
            }
        }
        let last = last?;
        // What the island's own history kept of it: the moments written
        // against the spell's events.
        let mut kept = sim
            .history()
            .chronicle
            .iter()
            .filter(|m| g.ids.contains(&m.event));
        if let Some(first) = kept.next() {
            write!(
                s,
                " The island's history keeps {} of it, the first: {}.",
                count(1 + kept.count(), "moment", "moments"),
                sim.tell(first)
            )
            .unwrap();
        }
        Some((last, s))
    }

    /// The help this half hour at a bench was caused by, if the kernel wrote
    /// it so: the help event names its own id as this event's cause, with at
    /// most one event of the same resident's logged in between. Nothing here
    /// reads a shared room as a shared task: an Assist that no help caused, and
    /// a help nobody worked out at the bench, are both left untold.
    fn helped_at(&mut self, history: &impl Lookup<Item = Event>, e: &Event) -> Option<u64> {
        let root = self.hand_of(history, e)?;
        let asked = self.hands.get(&root)?.asked.clone();
        // The help opens the chain its half hours are told in. A help that
        // repays an older exchange keeps joining the chain of that exchange.
        self.threads
            .entry(root)
            .or_insert_with(|| vec![asked.clone()]);
        let hand = self.hands.get_mut(&root)?;
        if !hand.worked.iter().any(|hour| hour.actor == e.actor) {
            hand.worked.push(e.clone());
        }
        Some(root)
    }

    /// The help a tool handed over at a bench belongs to.
    fn tool_at(&mut self, history: &impl Lookup<Item = Event>, e: &Event) {
        let Some(root) = self.hand_of(history, e) else {
            return;
        };
        if let Some(hand) = self.hands.get_mut(&root) {
            hand.tool = Some(e.clone());
        }
    }

    /// Which help an event was written as the effect of, by the kernel's own
    /// cause links and the two residents named in the help.
    fn hand_of(&self, history: &impl Lookup<Item = Event>, e: &Event) -> Option<u64> {
        let owed = self.owing.get(&e.actor)?;
        for root in owed.iter().rev() {
            let hand = self.hands.get(root)?;
            let Payload::Exchange { aid: Some(aid), .. } = &hand.asked.payload else {
                continue;
            };
            let pair = [aid.helper, aid.recipient];
            let with = e.peer.unwrap_or(e.actor);
            let same = pair.contains(&e.actor) && pair.contains(&with);
            if same
                && hand.asked.room == e.room
                && e.time >= hand.asked.time
                && e.time - hand.asked.time <= 30
                && self.caused_by(history, e, *root)
            {
                return Some(*root);
            }
        }
        None
    }

    /// Whether the kernel wrote this event as standing on that one, in the same
    /// resident's own chain of causes.
    fn caused_by(&self, history: &impl Lookup<Item = Event>, e: &Event, cause: u64) -> bool {
        if e.parents.contains(&cause) {
            return true;
        }
        e.causes().iter().any(|link| {
            history
                .find(link.event)
                .is_some_and(|parent| parent.actor == e.actor && parent.parents.contains(&cause))
        })
    }

    /// The help at a bench both of them are written to work at, told from what
    /// the helper's hands did there. None is returned for a help that is not
    /// one: the chain only ever holds the help and the events the kernel wrote
    /// as its effect, so two residents who only stood in the same room, and any
    /// talk they had there, cannot make a help of it.
    fn bench_help(&self, d: &Content, hand: &Hand) -> Option<(&'static str, u64, String)> {
        let Payload::Exchange {
            aid: Some(aid),
            intent,
            ..
        } = &hand.asked.payload
        else {
            return None;
        };
        let (helper, recipient) = (aid.helper, aid.recipient);
        let bench = hand.asked.room;
        // A shared task: the room is a bench, and the island writes both of
        // them into it as the place they work.
        if d.people[helper].job != bench
            || d.people[recipient].job != bench
            || !d.recipes.iter().any(|job| job.work_room == bench)
        {
            return None;
        }
        // What to credit the helper with is the half hour they spent at the
        // bench themselves. Without it there is no act to report, only a
        // conversation the kernel counted as help.
        let worked = hand.worked.iter().find(|hour| hour.actor == helper)?;
        let minutes = worked.time - hand.asked.time;
        let (giver, taker) = (
            d.people[helper].name.as_str(),
            d.people[recipient].name.as_str(),
        );
        let at = format!(
            "{}, {}",
            d.rooms[bench].name,
            d.settlements[d.district(bench)].name
        );
        let job = &d.people[recipient].task;
        let mut story = if intent == "request help" {
            format!("At {at}, {taker} asked {giver} for help with {job}.")
        } else {
            format!("At {at}, {giver} offered {taker} a hand with {job}.")
        };
        let bench_name = &d.rooms[bench].name;
        write!(
            story,
            " {giver} stayed at the {bench_name} beside {taker} for {minutes} minutes. The work eased {taker}'s strain by {}.",
            aid.relief
        )
        .unwrap();
        if let Some(tool) = &hand.tool
            && let Payload::Object {
                item: Some(item), ..
            } = tool.payload
        {
            write!(story, " The {} changed hands there.", d.items[item].name).unwrap();
        }
        // The help that took the most off, and that the reader can follow
        // furthest, is the one told.
        let rank = aid.relief.max(0) as u64
            + 100 * (hand.worked.len() == 2) as u64
            + u64::from(hand.tool.is_some());
        Some(("A hand at the bench", rank, story))
    }

    /// The stories as the CLI prints them, one row each, oldest first.
    pub fn render(&self, sim: &Sim, follow: Option<&str>, limit: usize) -> String {
        let mut out = String::new();
        for t in self.told(sim, follow, limit) {
            writeln!(out, "\n{}", t.line()).unwrap();
        }
        if out.is_empty() {
            out.push_str("No matching stories in this interval.\n");
        }
        out
    }

    /// The stories worth telling, oldest last event first: the fullest of
    /// each kind in its week (or, when `follow` is given, every one whose
    /// text or places match it), at most `limit` of them, and every storm.
    pub fn told(&self, sim: &Sim, follow: Option<&str>, limit: usize) -> Vec<Told> {
        let d = &sim.state().data;
        let name = |i: Id| d.people[i].name.as_str();
        let place = |e: &Event| {
            format!(
                "{}, {}",
                d.rooms[e.room].name,
                d.settlements[d.district(e.room)].name
            )
        };
        let needle = follow.unwrap_or("").to_lowercase();
        let mut selected = BTreeMap::new();
        for (&root, chain) in &self.threads {
            let first = &chain[0];
            let e = chain.last().unwrap();
            let day = e.time / 1440;
            let day_number = day + 1;
            let who = name(e.actor);
            let at = place(e);
            let (mut category, mut rank, mut story) = match &e.payload {
                // A half hour of help at a bench both of them work at, told
                // from what the helper's hands did there and only then credited
                // to them. Proximity is kept out of it: the chain is the help
                // and the half hours the kernel wrote as its effect, so two
                // residents who only stood in one room, and any talk they had
                // there, make no help of it. A help the helper did not work out
                // at the bench is not told at all.
                Payload::Activity {
                    act: Act::Assist, ..
                } if first.id == root && self.hands.contains_key(&root) => {
                    let hand = &self.hands[&root];
                    match self.bench_help(d, hand) {
                        Some(told) => told,
                        None => continue,
                    }
                }
                // A favor that sent somebody walking: the help accepted at one
                // room, and the later choice, written at another room, that the
                // kernel wrote as standing on that very help. Both rooms are
                // the kernel's own record - of where the help was done and of
                // where the choice to go back for the helper was made.
                // A need gone unmet long enough to pull a resident off what
                // they had set themselves to: told from the kernel's own
                // reason on the choice, which names what was dropped.
                Payload::Decision(p) if second_thoughts(p) => {
                    let w = p.why.as_ref().unwrap();
                    let dropped = match w.interrupted {
                        Some(crate::Need::Purpose) => "their work",
                        Some(crate::Need::Company) => "the company they were keeping",
                        Some(crate::Need::Order) => "the housework",
                        Some(crate::Need::Ease) => "their rest",
                        _ => "what they were about",
                    };
                    let sought = match w.need {
                        crate::Need::Company => "went looking for company",
                        crate::Need::Order => "turned to the house instead",
                        crate::Need::Ease => "went to put their feet up",
                        _ => "took the hour for themselves",
                    };
                    (
                        "Second thoughts",
                        w.urgency.max(0) as u64,
                        format!(
                            "At {at}, {who} left {dropped} and {sought} at {}.{}",
                            d.rooms[p.to].name,
                            reckoning(p)
                        ),
                    )
                }
                Payload::Decision(p)
                    if p.act == Act::Personal
                        && p.peer.is_some()
                        && e.parents.contains(&first.id) =>
                {
                    let Payload::Exchange {
                        aid: Some(aid),
                        intent,
                        ..
                    } = &first.payload
                    else {
                        continue;
                    };
                    // The room they chose is the room the help was done in, and
                    // the choice is written at the room they were standing in.
                    if p.to != first.room
                        || e.room == first.room
                        || e.actor != aid.recipient
                        || p.peer != Some(aid.helper)
                    {
                        continue;
                    }
                    let (giver, taker) = (name(aid.helper), name(aid.recipient));
                    let venue = format!(
                        "{}, {}",
                        d.rooms[p.to].name,
                        d.settlements[d.district(p.to)].name
                    );
                    let help = if intent == "request help" {
                        format!("{taker} asked {giver} for help")
                    } else {
                        format!("{giver} offered {taker} a hand")
                    };
                    let where_helped = place(first);
                    (
                        "A favor that sent them walking",
                        (day - first.time / 1440).min(364),
                        format!(
                            "On day {} at {where_helped}, {help}. Later, {taker} set out from {at} to look for {giver} in {venue}, where {giver} had helped them.{}",
                            first.time / 1440 + 1,
                            reckoning(p)
                        ),
                    )
                }
                Payload::Decision(p) if p.act != Act::Fetch => {
                    let source = name(first.actor);
                    let destination = &d.rooms[p.to].name;
                    (
                        "Word of mouth",
                        e.time - first.time,
                        format!(
                            "At {}, {source} told {who} the cafe was closed. Later, {who} chose {destination} for a meal, taking that report into account.{}",
                            place(first),
                            reckoning(p)
                        ),
                    )
                }
                Payload::Pastime {
                    trial: t, hobby, ..
                } => {
                    let old = &d.hobby(t.previous).name;
                    let new = &d.hobby(*hobby).name;
                    let source = name(t.source);
                    let start = t.started / 1440 + 1;
                    let mut story = format!("On day {start}, {source} suggested {new} to {who}");
                    if first.kind == "suggested" {
                        write!(story, " at {}", place(first)).unwrap();
                    }
                    story.push('.');
                    let visit = chain
                        .iter()
                        .find(|x| matches!(x.kind.as_str(), "practised" | "adopted" | "resumed"));
                    if let Some(v) = visit {
                        if v.room == first.room
                            && first.kind == "suggested"
                            && v.time / 1440 + 1 == start
                        {
                            story.push_str(" The first practice was there that same day.");
                        } else {
                            write!(
                                story,
                                " {who} tried it at {} on day {}.",
                                place(v),
                                v.time / 1440 + 1
                            )
                            .unwrap();
                        }
                    }
                    let ending = match e.kind.as_str() {
                        "adopted" => {
                            format!("After three days of practice, {who} chose {new} over {old}.")
                        }
                        "resumed" => format!(
                            "Three days of {new} were enough for {who}, who went back to {old}."
                        ),
                        "lapsed" => format!(
                            "Ten days passed without three practice days. {who} returned to {old}."
                        ),
                        _ => format!(
                            "The choice between {old} and {new} is still open ({} of 3 days).",
                            t.visits
                        ),
                    };
                    let open = matches!(e.kind.as_str(), "suggested" | "practised");
                    (
                        if open { "Open plans" } else { "After hours" },
                        if e.kind == "adopted" && day / 7 % 3 == 0 {
                            6
                        } else if e.kind == "resumed" {
                            5
                        } else if e.kind == "lapsed" {
                            4
                        } else {
                            t.visits as u64
                        },
                        format!("{story} {ending}"),
                    )
                }
                Payload::Exchange {
                    aid: Some(a),
                    intent,
                    trust_delta,
                } => {
                    let giver = name(a.helper);
                    let taker = name(a.recipient);
                    if a.repayment && a.origin.is_some() && first.id == a.origin.unwrap() {
                        let then = first.time / 1440;
                        let then_number = then + 1;
                        let task = &d.people[a.helper].task;
                        let next = &d.people[a.recipient].task;
                        let asked = matches!(&first.payload,Payload::Exchange{intent,..} if intent=="request help");
                        let start = if asked {
                            format!("{giver} asked {taker} for help")
                        } else {
                            format!("{taker} offered {giver} a hand")
                        };
                        let mut detour = String::new();
                        let mut found = false;
                        for v in chain {
                            if let Payload::Revisit { available, .. } = v.payload {
                                let when = v.time / 1440 + 1;
                                if available {
                                    found = true;
                                    write!(detour," On day {when}, {giver} went back and found {taker} available.").unwrap();
                                } else {
                                    write!(detour," On day {when}, {giver} went back looking for {taker}, without success.").unwrap();
                                }
                            }
                        }
                        let immediate = found
                            && chain
                                .iter()
                                .any(|v| v.kind == "revisit" && v.time == e.time);
                        let end = if immediate {
                            format!("{giver} returned the favor there")
                        } else if intent == "request help" {
                            format!(
                                "When {taker} asked for help at {at}, {giver} returned the favor"
                            )
                        } else {
                            format!("At {at}, {giver} returned the favor")
                        };
                        let reactions = match trust_delta.map(i32::signum) {
                            [1, -1] => format!(
                                " {} came away more trusting, {} less so.",
                                who,
                                name(e.peer.unwrap())
                            ),
                            [-1, 1] => format!(
                                " {} came away more trusting, {} less so.",
                                name(e.peer.unwrap()),
                                who
                            ),
                            [-1, -1] => " Both came away with less trust in each other.".to_owned(),
                            _ => String::new(),
                        };
                        let timing = if immediate {
                            String::new()
                        } else {
                            format!(" on day {day_number}")
                        };
                        (
                            "Favors",
                            (day - then).min(364)
                                + if found {
                                    730
                                } else if detour.is_empty() {
                                    0
                                } else {
                                    365
                                },
                            format!(
                                "On day {then_number} at {}, {start}. {giver} had to {task}.{detour} {end}{timing}. This time the job was to {next}.{reactions}",
                                place(first)
                            ),
                        )
                    } else if a.repayment && follow.is_some() {
                        (
                            "Earlier debts",
                            0,
                            format!("{giver} returned a favor to {taker} at {at}."),
                        )
                    } else if intent == "request help"
                        && sim.get(a.recipient).bonds[&a.helper].favor_event == Some(e.id)
                    {
                        (
                            "Still owed",
                            a.strain_before as u64,
                            format!(
                                "Under strain at {at}, {taker} asked {giver} for help. {giver} agreed. {taker} still owes a favor."
                            ),
                        )
                    } else {
                        continue;
                    }
                }
                Payload::Revisit { available, .. } => {
                    let other = name(e.peer.unwrap());
                    let result = if *available {
                        "was available, but the favor went unpaid"
                    } else {
                        "was unavailable"
                    };
                    let context = if first.id != e.id {
                        format!("On day {}, {other} helped {who}. ", first.time / 1440 + 1)
                    } else {
                        String::new()
                    };
                    (
                        "Unfinished business",
                        day - first.time / 1440,
                        format!(
                            "{context}{who} went back to {at} to repay {other}. {other} {result}."
                        ),
                    )
                }
                Payload::Learned { specialty } if first.id != e.id => {
                    let teacher = name(first.actor);
                    (
                        "Apprentices",
                        2,
                        format!(
                            "On day {}, {teacher} learned {} from {} at {}. By day {day_number}, {teacher} had passed it on to {who} at {at}.",
                            first.time / 1440 + 1,
                            d.specialties[*specialty].name,
                            name(first.peer.unwrap()),
                            place(first)
                        ),
                    )
                }
                Payload::Learned { specialty } => (
                    "Apprentices",
                    1,
                    format!(
                        "{who} learned {} from {} at {at}.",
                        d.specialties[*specialty].name,
                        name(e.peer.unwrap())
                    ),
                ),
                // Why a resident walked out of their own work: the load in
                // their hands, the job that could not be worked without it,
                // and a later job using the same material from the store.
                Payload::Craft {
                    recipe,
                    inputs,
                    item,
                    container,
                    ..
                } if first.id != e.id => {
                    let Payload::Deliver {
                        resource,
                        kg,
                        from,
                        to,
                        recipe: job,
                        ..
                    } = &first.payload
                    else {
                        continue;
                    };
                    // The room the load arrived in is read out of the load, and
                    // the room it was lifted from out of the lift. The room an
                    // arrival is recorded in is the room the carrier left, not
                    // the room they reached: the kernel puts the load in the
                    // store before it writes the carrier into their new room.
                    let carrier = name(first.actor);
                    let material = &d.resources[*resource].name;
                    let source = &d.rooms[*from].name;
                    let bench = &d.rooms[*to].name;
                    let wanted = &d.recipes[*job].key;
                    let worked = &d.recipes[*recipe].key;
                    let made = &d.items[*item].name;
                    let shelf = &d.containers[*container].name;
                    let spent = inputs
                        .iter()
                        .find(|(j, _)| *j == *resource)
                        .map_or(0, |(_, kg)| *kg);
                    let clock = format!("{:02}:{:02}", e.time / 60 % 24, e.time % 60);
                    (
                        "On errand",
                        (e.time - first.time) / 60,
                        format!(
                            "{carrier} brought {kg} kg of {material} from {source} to {bench} for the {wanted}. At {clock}, {who} worked the {worked} there, drawing {spent} kg of that material from the store. The {made} went to the {shelf}."
                        ),
                    )
                }
                Payload::Item { item, .. } if e.kind == "use" => {
                    let crossed = d.district(first.room) != d.district(e.room);
                    if follow.is_none() && !crossed {
                        continue;
                    }
                    let meal = &d.items[*item].name;
                    let clock = |t: Minute| format!("{:02}:{:02}", t / 60 % 24, t % 60);
                    let when = if day != first.time / 1440 {
                        format!(" on day {}", first.time / 1440 + 1)
                    } else {
                        String::new()
                    };
                    (
                        "Packed lunch",
                        u64::from(crossed),
                        format!(
                            "At {}{when}, {who} packed {meal} at {}. At {}, {who} ate it at {at}.",
                            clock(first.time),
                            place(first),
                            clock(e.time)
                        ),
                    )
                }
                // Each step in its own words, claims and conclusions as the
                // kernel labelled them, so a weak case reads as one.
                Payload::Inquiry { .. } => {
                    let mut told = String::new();
                    for step in chain {
                        let Payload::Inquiry { step: kind, .. } = &step.payload else {
                            continue;
                        };
                        let _ = write!(
                            told,
                            "{}On day {} ({}): {}.",
                            if told.is_empty() { "" } else { " " },
                            step.time / 1440 + 1,
                            kind.evidence().label().to_lowercase(),
                            step.detail
                        );
                    }
                    ("Inquiries", 20 + chain.len() as u64, told)
                }
                Payload::FamilyGrowth | Payload::FamilyMeal { .. } => {
                    ("Household life", 8, e.detail.clone())
                }
                Payload::FamilyBirth { .. } => ("New residents", 10, e.detail.clone()),
                Payload::BirthdayParty { .. } => ("Birthday suppers", 7, e.detail.clone()),
                Payload::Birthday { friends } => (
                    "Birthdays",
                    if *friends > 0 { 3 } else { 1 },
                    match friends {
                        0 => format!("No close friend was glad of {who}'s birthday."),
                        1 => format!("One close friend was glad of {who}'s birthday."),
                        n => format!("{n} close friends were glad of {who}'s birthday."),
                    },
                ),
                Payload::Visit {
                    moment:
                        crate::VisitMoment::Welcomed { .. }
                        | crate::VisitMoment::Rescheduled { .. }
                        | crate::VisitMoment::Invited { .. }
                        | crate::VisitMoment::Lapsed { .. },
                    ..
                } => ("Visits between settlements", 9, e.detail.clone()),
                Payload::Potluck { .. } if matches!(e.kind.as_str(), "served" | "postponed") => {
                    ("Hall yard potluck", 9, e.detail.clone())
                }
                Payload::Festival { which }
                    if usize::from(*which) == crate::community::LANTERN_NIGHT =>
                {
                    ("Midwinter lantern night", 9, format!("{who} {}.", e.detail))
                }
                Payload::Festival { which } => {
                    let n = self
                        .feasts
                        .get(&(e.time / 1440, e.room))
                        .copied()
                        .unwrap_or(1);
                    let others = n.saturating_sub(1);
                    let gathering = if others == 0 {
                        "No one else came.".to_string()
                    } else {
                        format!(
                            "{} joined them; by the end, each knew {who} a little better.",
                            count(others as usize, "other resident", "other residents")
                        )
                    };
                    (
                        "Feasts",
                        9,
                        format!(
                            "The evening began with {who}, first to arrive for the {} at {at}. {gathering}",
                            crate::community::FESTIVALS[*which as usize].1
                        ),
                    )
                }
                Payload::Recovered { .. } => (
                    "Colds",
                    1,
                    format!("{who} was well again and back on their feet."),
                ),
                Payload::Illness { from, .. } => (
                    "Colds",
                    2,
                    match from {
                        Some(j) => format!("{who} caught a cold from {} and stayed in.", name(*j)),
                        None => format!("{who} came down with a cold and stayed in."),
                    },
                ),
                Payload::Care { item, ill } => (
                    "Colds",
                    6,
                    format!(
                        "With {} staying in, {who} left {} at their door.",
                        name(*ill),
                        d.items[*item].name,
                    ),
                ),
                Payload::Season { kind } => (
                    "The island's weather",
                    4,
                    format!(
                        "{}.",
                        [
                            "the first gale of the autumn blew in",
                            "the first fog of the summer rolled in"
                        ][*kind as usize]
                    ),
                ),
                Payload::Tale { item, .. } => (
                    "Tales",
                    2,
                    format!(
                        "{who} told {} about the {} they had brought home.",
                        name(e.peer.unwrap()),
                        d.items[*item].name
                    ),
                ),
                Payload::Find { item, .. } => ("Finds", 1, {
                    format!(
                        "{who} came home from {} with {}.",
                        place(e),
                        with_article(&d.items[*item].name)
                    )
                }),
                Payload::Gift {
                    giver,
                    receiver,
                    item,
                    ..
                } => {
                    let thing = &d.items[*item].name;
                    let found = matches!(&first.payload, Payload::Find { .. });
                    let origin = if found {
                        format!(
                            "{} found the {thing} on day {}, at {}. ",
                            name(first.actor),
                            first.time / 1440 + 1,
                            place(first)
                        )
                    } else {
                        String::new()
                    };
                    let previous = chain
                        .iter()
                        .rev()
                        .nth(1)
                        .and_then(|e| match e.payload {
                            Payload::Gift {
                                giver, receiver, ..
                            } => Some(format!(
                                "{} gave the {thing} to {} on day {}. ",
                                name(giver),
                                name(receiver),
                                e.time / 1440 + 1
                            )),
                            _ => None,
                        })
                        .unwrap_or_default();
                    // With no find told first, "it" would point at nothing.
                    let gave = if found {
                        format!("gave it to {}", name(*receiver))
                    } else {
                        format!("gave {} {}", name(*receiver), with_article(thing))
                    };
                    (
                        "Keepsakes",
                        5,
                        format!(
                            "{origin}{previous}At {at}, {} {gave}. Both trusted the other a little more for it.",
                            name(*giver)
                        ),
                    )
                }
                Payload::Stranded {
                    wind_kmh,
                    trust,
                    heeded,
                } => (
                    "Stranded together",
                    3,
                    format!(
                        "{who} and {} were turned back at {at} by a {wind_kmh} km/h wind, {}. The setback left them a little more trusting of one another (+{trust}).",
                        name(e.peer.unwrap()),
                        match heeded {
                            0 => "neither having heard a warning",
                            1 => "one of them having had the warning",
                            _ => "both having had the warning",
                        }
                    ),
                ),
                Payload::Item { item, .. } => (
                    "Changing hands",
                    1,
                    format!(
                        "At {at}, {} passed the {} to {who}.",
                        name(e.peer.unwrap()),
                        d.items[*item].name
                    ),
                ),
                _ => continue,
            };
            let context = self.prior.get(&first.id);
            if let Some(argument) = context {
                let x = name(argument.actor);
                let y = name(argument.peer.unwrap());
                story = format!(
                    "On day {} at {}, {x} and {y} disagreed. Each lost some trust in the other. {story}",
                    argument.time / 1440 + 1,
                    place(argument)
                );
                category = "After a disagreement";
                rank = chain.len() as u64;
            }
            if !story.to_lowercase().contains(&needle)
                && !chain
                    .iter()
                    .any(|e| place(e).to_lowercase().contains(&needle))
            {
                continue;
            }
            let key = (day / 7, category, if follow.is_some() { root } else { 0 });
            let entry = selected.entry(key).or_insert((0, 0, None));
            if (rank, e.id) > (entry.0, entry.1) {
                let events: Vec<&Event> = context.into_iter().chain(chain.iter()).collect();
                *entry = (
                    rank,
                    e.id,
                    Some({
                        let mut told = Told::of(e.id, day, category, story, &events, &[]);
                        told.opening = root;
                        told
                    }),
                )
            }
        }
        // Feuds: one episode per directed pair, from the first snub to the
        // mend, the fullest told in its week.
        for f in &self.feuds {
            let (last, story, cited) = self.feud_story(sim, f);
            let near = f
                .before
                .iter()
                .chain([&f.opened])
                .chain(f.mend.iter())
                .any(|e| place(e).to_lowercase().contains(&needle));
            if !near && !story.to_lowercase().contains(&needle) {
                continue;
            }
            let day = last.time / 1440;
            let category = "Feuds";
            let key = (
                day / 7,
                category,
                if follow.is_some() { f.opened.id } else { 0 },
            );
            let rank = cited.len() as u64;
            let entry = selected.entry(key).or_insert((0, 0, None));
            if (rank, last.id) > (entry.0, entry.1) {
                let events: Vec<&Event> = f
                    .before
                    .iter()
                    .chain([&f.opened])
                    .chain(f.also.iter())
                    .chain(f.word.iter())
                    .chain(f.mend.iter())
                    .filter(|e| cited.contains(&e.id))
                    .collect();
                let mut told = Told::of(last.id, day, category, story, &events, &[]);
                told.opening = f.opened.id;
                told.cited = cited;
                *entry = (rank, last.id, Some(told));
            }
        }
        let mut rows: Vec<(u64, u64, &str, Told)> = selected
            .into_iter()
            .filter_map(|((week, category, _), (_, id, row))| Some((id, week, category, row?)))
            .collect();
        rows.sort_by_key(|r| r.0);
        let mut kept = rows.split_off(rows.len().saturating_sub(limit));
        // A feud outweighs a tale or a second thought in its week: one the
        // page limit dropped takes the place of the oldest such row kept.
        for feud in rows.into_iter().rev().filter(|r| r.2 == "Feuds") {
            if let Some(k) = kept
                .iter()
                .position(|r| r.1 == feud.1 && matches!(r.2, "Tales" | "Second thoughts"))
            {
                kept[k] = feud;
            }
        }
        let mut rows: Vec<Told> = kept.into_iter().map(|r| r.3).collect();
        // Hard weather is rare and island-wide: every spell is told, outside
        // the page limit, so it is not crowded out by a busy week.
        for g in self.spells.values() {
            let Some((last, story)) = self.storm_story(sim, g) else {
                continue;
            };
            let near = [&g.forecast, &g.broke, &g.passed]
                .into_iter()
                .flatten()
                .any(|e| place(e).to_lowercase().contains(&needle));
            if !near && !story.to_lowercase().contains(&needle) {
                continue;
            }
            let events: Vec<&Event> = [&g.forecast, &g.broke, &g.passed]
                .into_iter()
                .flatten()
                .collect();
            let pairs: Vec<Id> = g
                .shelter
                .iter()
                .chain(&g.aid)
                .flat_map(|&(a, b)| [a, b])
                .collect();
            let mut told = Told::of(last.id, last.time / 1440, "Storms", story, &events, &pairs);
            told.opening = g.spell.starts;
            told.cited = g.cited.clone();
            rows.push(told);
        }
        rows.sort_by_key(|r| r.last);
        rows
    }
}

/// Two residents helping each other at the bench they both work at, told from
/// what the helper's hands did there: the kernel's own cause link joins the
/// half hour at the bench to the help it was written as the effect of, and the
/// chronicle reports that half hour before it credits anyone with a help. Two
/// residents standing in one room, and any talk they had there, make no story.
#[test]
fn a_half_hour_at_a_shared_bench_is_told_before_the_help_is_credited() {
    let mut sim = Sim::new(42, VILLAGE);
    let mut stories = Stories::default();
    let mut shared = 0;
    let mut prior = 0;
    while sim.state().clock.now < 1440 * 12 {
        sim.advance((sim.state().clock.now + 60).min(1440 * 12));
        for e in sim.state().events.iter().filter(|e| e.id > prior) {
            if let Payload::Exchange { aid: Some(aid), .. } = &e.payload {
                let d = &sim.state().data;
                if d.people[aid.helper].job == e.room
                    && d.people[aid.recipient].job == e.room
                    && d.recipes.iter().any(|job| job.work_room == e.room)
                {
                    shared += 1;
                }
            }
            stories.observe(&sim, e);
        }
        prior = sim.state().stats.events;
    }
    assert!(shared > 0, "the island works beside itself");
    let d = &sim.state().data;
    // Every help the reader can tell is a half hour the kernel wrote at that
    // bench, in the helper's own hands, and caused by the help itself.
    let mut told = 0;
    let mut venues = Vec::new();
    for hand in stories.hands.values() {
        let Some(told_at_bench) = stories.bench_help(d, hand) else {
            continue;
        };
        told += 1;
        venues.push((hand.asked.id, &d.rooms[hand.asked.room].name));
        let Payload::Exchange { aid: Some(aid), .. } = &hand.asked.payload else {
            continue;
        };
        let helper = hand
            .worked
            .iter()
            .find(|hour| hour.actor == aid.helper)
            .expect("the helper's own half hour");
        assert_eq!(helper.time - hand.asked.time, 30, "a stated half hour");
        assert_eq!(helper.room, hand.asked.room, "worked at that bench");
        // The chain the reader joined is the help and the half hours written as
        // its effect. A conversation in the same room is kept out of it, and
        // the half hours the story cites are the ones in it.
        let chain = &stories.threads[&hand.asked.id];
        assert_eq!(chain[0].id, hand.asked.id, "the help opens it");
        assert!(
            chain.iter().all(|e| !matches!(
                e.payload,
                Payload::Exchange { aid: None, .. } | Payload::Activity { act: Act::Talk, .. }
            )),
            "a shared room is not a shared task"
        );
        for hour in &hand.worked {
            assert!(
                chain.iter().any(|e| e.id == hour.id),
                "the half hour is cited: #{}",
                hour.id
            );
        }
        // The act comes first, then its recorded consequence.
        let story = told_at_bench.2;
        let minutes = story.find("30 minutes").expect("the minutes told");
        let off = story.find("The work eased").expect("the strain told");
        assert!(
            minutes < off,
            "the recorded work comes before its consequence: {story}"
        );
    }
    assert!(told > 0, "one of them is told: {told} of {shared}");
    let week = stories.render(&sim, None, 60);
    let lines = week
        .lines()
        .filter(|line| line.contains("A hand at the bench"))
        .collect::<Vec<_>>();
    assert!(!lines.is_empty(), "the chronicle tells it: {week}");
    assert!(lines.len() <= shared);
    for line in &lines {
        assert!(
            line.contains("30 minutes") && line.contains("The work eased"),
            "{line}"
        );
    }
    // A standalone story that appeared in the edition also appears when
    // following the room where the original exchange took place.
    let (exchange, venue) = venues
        .iter()
        .find(|(id, _)| lines.iter().any(|line| line.contains(&format!("(#{id},"))))
        .expect("a printed bench story cites its exchange");
    let at_venue = stories.render(&sim, Some(venue), usize::MAX);
    assert!(
        at_venue
            .lines()
            .any(|line| line.contains("A hand at the bench")
                && line.contains(&format!("(#{exchange},"))),
        "the same exchange is told where it happened: {at_venue}"
    );
}

/// One accepted help at a bench, written the way the kernel writes it and
/// nothing beside it: the exchange the two of them agreed, the tool the kernel
/// put into the helped resident's hands in that same minute there when `tool`
/// names one, and the half hour each of them then spent at that bench, every
/// event standing on the help itself. It returns the id the reader joins them
/// under and the handover it wrote, of which there is none when `tool` is None.
#[cfg(test)]
fn help_written_as_the_kernel_writes_it(
    sim: &Sim,
    stories: &mut Stories,
    next: &mut u64,
    bench: Id,
    before: u64,
    at: Minute,
    helper: Id,
    recipient: Id,
    tool: Option<Id>,
) -> (u64, Option<Event>) {
    let prior = (before > 0).then_some(before);
    let mut write = |actor: Id,
                     peer: Option<Id>,
                     kind: &str,
                     system: &str,
                     time: Minute,
                     parents: Vec<u64>,
                     payload: Payload| {
        *next += 1;
        let e = Event {
            outcome: Default::default(),
            payload,
            id: *next,
            time,
            actor,
            room: bench,
            peer,
            kind: kind.into(),
            detail: String::new(),
            parents,
            links: Vec::new(),
            system: system.into(),
        };
        stories.observe(sim, &e);
        e
    };
    let asked = write(
        helper,
        Some(recipient),
        "accepted",
        "social",
        at,
        prior.into_iter().collect(),
        Payload::Exchange {
            intent: "offer help".into(),
            trust_delta: [2, 2],
            aid: Some(Aid {
                helper,
                recipient,
                repayment: false,
                origin: None,
                strain_before: 214,
                relief: 60,
            }),
        },
    );
    // The kernel hands the tool over in the minute the help is agreed, before
    // it writes either of them into the half hour they spend there.
    let handed = tool.map(|item| {
        write(
            recipient,
            Some(helper),
            "handover",
            "objects",
            at,
            vec![asked.id],
            Payload::Object {
                thing: 0,
                item: Some(item),
                from: Place::Room(bench),
                to: Place::Carried(recipient),
                owner: Owner::Workplace(bench),
                act: ObjectAct::Lent,
            },
        )
    });
    for who in [helper, recipient] {
        write(
            who,
            None,
            "complete",
            "activity",
            at + 30,
            vec![asked.id],
            Payload::Activity {
                act: Act::Assist,
                object: None,
                hobby: None,
                precip: false,
            },
        );
    }
    (asked.id, handed)
}

/// One told help read out of a short typed sequence written the way the kernel
/// writes it, and nothing beside it: the help both of them accepted at a bench,
/// the tool the kernel put into the helped resident's hands in that same minute
/// there, and the half hour each of them then spent at that bench. A tool is
/// named only where such a handover was recorded: the same help between two
/// other residents, with no handover between them, is told with no tool in it.
#[test]
fn a_told_help_names_a_tool_only_where_the_kernel_wrote_a_handover() {
    let mut sim = Sim::new(7, VILLAGE);
    let mut stories = Stories::default();
    // The kernel's own record of what stood on what, kept whole here so the
    // cause link is checked against the events and not against the reader.
    let mut written: BTreeMap<u64, (Id, Vec<u64>)> = BTreeMap::new();
    let mut prior = 0;
    while sim.state().clock.now < 1440 * 120 {
        sim.advance((sim.state().clock.now + 60).min(1440 * 120));
        for e in sim.state().events.iter().filter(|e| e.id > prior) {
            written.insert(e.id, (e.actor, e.parents.clone()));
            stories.observe(&sim, e);
        }
        prior = sim.state().stats.events;
    }
    // Whether the kernel wrote this event as standing on that one, in the hands
    // of the same resident, across the one event it logs in between.
    let caused = |event: &Event, help: u64| {
        let mut frontier = event.parents.clone();
        for _ in 0..2 {
            let mut next = vec![];
            for id in frontier {
                if id == help {
                    return true;
                }
                if let Some((actor, parents)) = written.get(&id)
                    && *actor == event.actor
                {
                    next.extend(parents.iter().copied());
                }
            }
            frontier = next;
        }
        false
    };
    let d = &sim.state().data;
    // The one case told in full at the end: the first help the kernel wrote a
    // tool into and that the chronicle prints as joint work at that bench, so
    // the tool sentence is checked against a real handover, in print.
    let mut focus: Option<(String, &Hand)> = None;
    let (mut handed_over, mut no_tool) = (0, 0);
    for hand in stories.hands.values() {
        let Some((_, _, story)) = stories.bench_help(d, hand) else {
            continue;
        };
        let Payload::Exchange {
            aid: Some(aid),
            intent,
            ..
        } = &hand.asked.payload
        else {
            continue;
        };
        let (helper, recipient, bench) = (aid.helper, aid.recipient, hand.asked.room);
        // Accepted: one exchange a pair, written by the social system at the
        // minute they agreed, and only the agreed one carries the load lifted.
        assert_eq!(hand.asked.kind, "accepted", "the help was accepted");
        assert_eq!(hand.asked.system, "social", "by the social system");
        assert!(
            matches!(intent.as_str(), "offer help" | "request help"),
            "a help, not a chat: {intent}"
        );
        let mut pair = [hand.asked.actor, hand.asked.peer.unwrap()];
        let mut named = [helper, recipient];
        pair.sort_unstable();
        named.sort_unstable();
        assert_eq!(pair, named, "both of them named: {:?}", hand.asked);
        assert!(
            d.recipes.iter().any(|job| job.work_room == bench),
            "a bench has work to be helped at"
        );
        // Worked: the helper's own half hour at that bench, which the kernel
        // wrote as standing on the help itself - a cause id in the event, not two
        // residents standing in one room at one minute.
        let worked = hand
            .worked
            .iter()
            .find(|hour| hour.actor == helper)
            .expect("the helper's own half hour");
        assert!(
            matches!(
                worked.payload,
                Payload::Activity {
                    act: Act::Assist,
                    ..
                }
            ),
            "the minutes at the bench are the work: {:?}",
            worked
        );
        assert_eq!(worked.room, bench, "worked at that bench");
        assert_eq!(worked.time, hand.asked.time + 30, "the half hour after");
        assert!(
            caused(worked, hand.asked.id),
            "the help is written as the cause: {:?}",
            worked.parents
        );
        // A tool is told only where the kernel wrote a handover of it.
        assert_eq!(
            story.contains("changed hands"),
            hand.tool.is_some(),
            "a tool is named only when it changed hands: {story}"
        );
        match &hand.tool {
            None => no_tool += 1,
            Some(tool) => {
                handed_over += 1;
                assert_eq!(
                    (tool.kind.as_str(), tool.system.as_str()),
                    ("handover", "objects"),
                    "a typed handover: {tool:?}"
                );
                assert_eq!(
                    (tool.actor, tool.peer),
                    (recipient, Some(helper)),
                    "into the helped resident's hands"
                );
                assert_eq!((tool.room, tool.time), (bench, hand.asked.time));
                let Payload::Object {
                    item: Some(item), ..
                } = tool.payload
                else {
                    panic!("a tool by name: {tool:?}");
                };
                assert!(
                    story.contains(&d.items[item].name),
                    "the tool named: {story}"
                );
                // The case told in full at the end: a help the chronicle prints
                // as joint work at that bench - not as the favor it grew into a
                // week on, and not as the tail of an old disagreement.
                let worked_out = matches!(
                    stories.threads[&hand.asked.id].last().unwrap().payload,
                    Payload::Activity {
                        act: Act::Assist,
                        ..
                    }
                ) && !stories.prior.contains_key(&hand.asked.id);
                if worked_out {
                    focus.get_or_insert_with(|| (story.clone(), hand));
                }
            }
        }
    }
    assert!(
        handed_over > 0 && no_tool > 0,
        "one told help with a tool and one without: {handed_over} handed over, \
         {no_tool} worked without"
    );
    // The focused case, end to end, in the words the chronicle prints.
    let (story, hand) = focus.expect("a help at a bench a tool was handed over at");
    let Payload::Exchange {
        aid: Some(aid),
        intent,
        ..
    } = &hand.asked.payload
    else {
        unreachable!("the focus case is a told help");
    };
    let Some(tool) = &hand.tool else {
        unreachable!("the focus case is a handover");
    };
    let Payload::Object {
        item: Some(item), ..
    } = tool.payload
    else {
        unreachable!("a handover names a tool");
    };
    let (bench, tool_name) = (
        d.rooms[hand.asked.room].name.clone(),
        d.items[item].name.clone(),
    );
    for part in [
        &bench,
        &d.people[aid.helper].name,
        &d.people[aid.recipient].name,
        &tool_name,
        "30 minutes",
        "changed hands",
    ] {
        assert!(story.contains(part), "{part} is told: {story}");
    }
    assert!(
        story.find("30 minutes") < story.find("changed hands"),
        "the work is told before the tool: {story}"
    );
    let asked = if intent == "request help" {
        "asked"
    } else {
        "offered"
    };
    assert!(
        story.contains(asked)
            && story.contains("The work eased")
            && story.contains(&format!("beside {}", d.people[aid.recipient].name)),
        "asked, worked alongside them, then named the recorded effect: {story}"
    );
    // Every story the reader can tell about that bench, so the focus case is
    // among the printed lines and not dropped by the page limit.
    let told = stories.render(&sim, Some(&bench), usize::MAX);
    let line = told
        .lines()
        .find(|line| line.contains("A hand at the bench") && line.contains(&tool_name))
        .unwrap_or_default()
        .to_owned();
    assert!(
        line.contains("changed hands") && line.contains("A hand at the bench"),
        "the chronicle prints it as it is joined: {line}\nfrom {told}"
    );
}

/// A tool named in the chronicle only where the kernel wrote a handover of it:
/// one accepted help at a bench, written event by event the way the kernel
/// writes it with a tool put into the helped resident's hands, and the same
/// help between two other residents of that bench with no handover written
/// between them. Both are told; only the first names a tool.
#[test]
fn a_typed_handover_names_the_tool_and_the_help_without_one_names_none() {
    let sim = Sim::new(42, VILLAGE);
    let d = &sim.state().data;
    // A real bench, named by its content key: a room with work to be helped at
    // and a tool of its own, worked by more than one pair of residents.
    let bench = d
        .rooms
        .iter()
        .position(|r| r.key == "reach-workshop")
        .expect("the workshop is a room");
    assert!(
        d.recipes.iter().any(|job| job.work_room == bench),
        "the workshop has work to be helped at"
    );
    let tool = d
        .items
        .iter()
        .position(|t| t.key == "stone-chisel" && t.category == "tool")
        .expect("the workshop has a stone chisel");
    let tool_name = d.items[tool].name.clone();
    let workers: Vec<Id> = (0..d.people.len())
        .filter(|p| d.people[*p].job == bench)
        .collect();
    assert!(
        workers.len() > 3,
        "the workshop is worked by more than one pair: {workers:?}"
    );
    let (helper, recipient, other_helper, other_recipient) =
        (workers[0], workers[1], workers[2], workers[3]);
    let mut stories = Stories::default();
    let mut next = 0;
    // One help, written the way the kernel writes it, with the tool handed over
    // in the minute the two of them agreed the help.
    let at = 10 * 60;
    let (with_tool, handed) = help_written_as_the_kernel_writes_it(
        &sim,
        &mut stories,
        &mut next,
        bench,
        0,
        at,
        helper,
        recipient,
        Some(tool),
    );
    // The same help between two other residents of that bench, with nothing
    // handed over between them.
    let (no_tool, no_handed) = help_written_as_the_kernel_writes_it(
        &sim,
        &mut stories,
        &mut next,
        bench,
        0,
        at,
        other_helper,
        other_recipient,
        None,
    );
    // The handover the first help wrote is the kernel's own event: typed, at
    // that bench, in that minute, into the helped resident's own hands, and
    // standing on the help itself. The second help wrote no such event.
    let handed = handed.expect("the first help was written with a handover");
    assert!(no_handed.is_none(), "the second help wrote none");
    assert_eq!(
        (handed.kind.as_str(), handed.system.as_str()),
        ("handover", "objects"),
        "a typed handover: {handed:?}"
    );
    assert_eq!(
        (handed.actor, handed.peer),
        (recipient, Some(helper)),
        "into the helped resident's hands"
    );
    assert_eq!((handed.room, handed.time), (bench, at), "at that bench");
    assert_eq!(
        handed.parents,
        vec![with_tool],
        "the handover stands on the help itself"
    );
    assert!(
        matches!(
            handed.payload,
            Payload::Object { item: Some(item), act: ObjectAct::Lent, .. }
            if item == tool
        ),
        "and names the tool: {handed:?}"
    );

    // Each chain the reader joined is the help and the two half hours the
    // kernel wrote as its effect - the tool is joined beside it, not chained
    // into it, so the pair who worked it out is told by the work and not by the
    // tool, and a help with no handover is joined just as well.
    for (root, pair) in [
        (with_tool, [helper, recipient]),
        (no_tool, [other_helper, other_recipient]),
    ] {
        let chain = &stories.threads[&root];
        assert_eq!(chain.len(), 3, "the help and two half hours: {chain:?}");
        assert_eq!(chain[0].id, root, "the help opens it");
        let mut worked = chain[1..].iter().map(|hour| hour.actor).collect::<Vec<_>>();
        let mut named = pair.to_vec();
        worked.sort_unstable();
        named.sort_unstable();
        assert_eq!(worked, named, "the pair worked it out there: {chain:?}");
        assert!(
            chain[1..].iter().all(|hour| hour.room == bench
                && hour.time == at + 30
                && hour.parents.contains(&root)
                && matches!(
                    hour.payload,
                    Payload::Activity {
                        act: Act::Assist,
                        ..
                    }
                )),
            "the half hours are the kernel's own record: {chain:?}"
        );
        assert!(
            !chain
                .iter()
                .any(|e| matches!(e.payload, Payload::Item { .. })),
            "the tool is joined, not chained: {chain:?}"
        );
    }
    // Both helps are told, because neither join reads a tool. Only the one the
    // kernel wrote a handover for names one.
    let told_of = |root: u64| {
        stories
            .hands
            .get(&root)
            .and_then(|hand| stories.bench_help(d, hand))
            .map(|(_, _, story)| story)
            .expect("a help at a bench both of them work at is told")
    };
    let (told, told_without) = (told_of(with_tool), told_of(no_tool));
    assert!(
        told.contains(&tool_name) && told.contains("changed hands"),
        "the tool of the handover is named: {told}"
    );
    assert!(
        told.find("30 minutes") < told.find("changed hands"),
        "the work is told before the tool: {told}"
    );
    assert!(
        told_without.contains("30 minutes") && told_without.contains("The work eased"),
        "a help with no handover is still told: {told_without}"
    );
    assert!(
        !told_without.contains("changed hands") && !told_without.contains(tool_name.as_str()),
        "no handover, no tool named: {told_without}"
    );
    // And the chronicle prints both at that bench: the tool sentence in one
    // line, and no tool at all in the other.
    let bench_name = d.rooms[bench].name.clone();
    let printed = stories.render(&sim, Some(&bench_name), usize::MAX);
    let lines = printed
        .lines()
        .filter(|line| line.contains("A hand at the bench"))
        .collect::<Vec<_>>();
    assert_eq!(lines.len(), 2, "both helps are printed:\n{printed}");
    let said = lines
        .iter()
        .filter(|line| line.contains("changed hands"))
        .collect::<Vec<_>>();
    assert_eq!(said.len(), 1, "one of the two named a tool:\n{printed}");
    assert!(
        said[0].contains(tool_name.as_str()),
        "and it is the tool that changed hands: {}",
        said[0]
    );
}

#[test]
fn stories_survive_ring_eviction_and_ignore_sampling_frequency() {
    fn read(chunk: Minute) -> (String, String) {
        // Needs a pastime trial to reach a verdict in the first week, which
        // any one seed does or does not by chance: seed 42 stopped doing so
        // once errands took some evenings (513 verdicts in 90 days over six
        // seeds with errands, 529 without), so the test reads seed 7.
        let mut sim = Sim::new(7, VILLAGE);
        let mut stories = Stories::default();
        while sim.state().clock.now < 1440 * 7 {
            let prior = sim.state().stats.events;
            sim.advance((sim.state().clock.now + chunk).min(1440 * 7));
            assert!(sim.state().stats.events - prior <= sim.state().events.len() as u64);
            for e in sim.state().events.iter().filter(|e| e.id > prior) {
                stories.observe(&sim, e);
            }
        }
        let mut visits = 0;
        for (&root, chain) in &stories.threads {
            for v in chain
                .iter()
                .filter(|e| matches!(e.payload, Payload::Revisit { .. }))
            {
                visits += 1;
                assert_eq!(root, chain[0].id);
                assert_eq!(v.room, chain[0].room);
                assert!(v.parents.contains(&root));
                assert!(v.time >= chain[0].time + 1440);
            }
        }
        assert!(visits > 0);
        let text = stories.render(&sim, None, 30);
        assert!(text.contains("Favors"));
        assert!(
            stories
                .render(&sim, Some("unmatched-place"), 30)
                .starts_with("No matching")
        );
        (text, stories.render(&sim, Some("kettle reach"), 30))
    }
    let pair = read(360);
    assert!(pair.1.contains("Kettle Reach"));
    assert_eq!(pair, read(60));
}

/// The chronicle says why a resident walked out of their own work: the load in
/// their hands, the bench that wanted it, and a later job using the same material,
/// joined by the event id the kernel wrote into the load - not by two events at
/// a like minute.
#[test]
fn a_walk_for_a_material_is_told_as_the_reason_a_resident_was_away() {
    let mut sim = Sim::new(42, VILLAGE);
    let mut stories = Stories::default();
    // Every load the island put in a store, with the room its arrival is
    // recorded in and the room the load itself names.
    let mut loads: Vec<(String, String)> = vec![];
    let mut prior = 0;
    while sim.state().clock.now < 1440 * 3 {
        sim.advance((sim.state().clock.now + 60).min(1440 * 3));
        assert!(sim.state().stats.events - prior <= sim.state().events.len() as u64);
        for e in sim.state().events.iter().filter(|e| e.id > prior) {
            if let Payload::Deliver { to, .. } = &e.payload {
                let d = &sim.state().data;
                loads.push((d.rooms[e.room].name.clone(), d.rooms[*to].name.clone()));
            }
            stories.observe(&sim, e);
        }
        prior = sim.state().stats.events;
    }
    assert!(!loads.is_empty(), "the island sends somebody walking");
    // The kernel writes a delivery before it writes the carrier into the room
    // they reached, so a story that named the event's own room would send the
    // load to the room the carrier left.
    let left_behind = loads
        .iter()
        .filter(|(recorded, arrived)| recorded == arrived)
        .count();
    assert_eq!(
        left_behind, 0,
        "an arrival is recorded in the room the carrier left: {loads:?}"
    );
    // The reader joins a walk to its job only where the job spent the very
    // material that was carried for it, at the room it arrived in.
    let mut bench = String::new();
    for chain in stories.threads.values() {
        let (Payload::Deliver { to, .. }, last) =
            (&chain.first().unwrap().payload, chain.last().unwrap())
        else {
            continue;
        };
        if matches!(&last.payload, Payload::Craft { .. }) {
            bench = sim.state().data.rooms[*to].name.clone();
            break;
        }
    }
    assert!(
        !bench.is_empty(),
        "a delivery is associated with a later same-material job"
    );
    let text = stories.render(&sim, None, 40);
    assert!(
        text.contains("On errand") && text.contains("brought") && text.contains("from the store"),
        "{text}"
    );
    assert!(!text.contains("kg of it"), "{text}");
    let told = stories.render(&sim, Some(&bench), 40);
    assert!(told.contains("On errand"), "{told}");
    assert!(told.contains(&bench), "the store the load came to: {told}");
}

#[test]
fn resolved_hobby_trial_is_told_after_practice() {
    let mut sim = Sim::new(1, VILLAGE);
    let mut stories = Stories::default();
    while sim.state().clock.now < 1440 * 7 {
        let prior = sim.state().stats.events;
        sim.advance((sim.state().clock.now + 60).min(1440 * 7));
        assert!(sim.state().stats.events - prior <= sim.state().events.len() as u64);
        for event in sim.state().events.iter().filter(|e| e.id > prior) {
            stories.observe(&sim, event);
        }
    }
    let text = stories.render(&sim, None, 500);
    assert!(text.contains("After hours"), "{text}");
    assert!(text.contains("chose ") && text.contains(" over "), "{text}");
}

/// One accepted help and the choice to walk back for the person who gave it,
/// written event by event the way the kernel writes them: the exchange the two
/// of them agreed at one room, the resident standing at a second room the next
/// day, and the choice made there that names the exchange's own id as its
/// reason. `linked` is whether the kernel wrote that id into the choice; with
/// it left out the two events share nothing but a pair of names.
#[cfg(test)]
fn help_and_the_walk_it_sends(
    sim: &Sim,
    stories: &mut Stories,
    next: &mut u64,
    venue: Id,
    from: Id,
    at: Minute,
    giver: Id,
    taker: Id,
    linked: bool,
) -> (u64, u64) {
    let mut write = |actor: Id,
                     peer: Option<Id>,
                     kind: &str,
                     system: &str,
                     room: Id,
                     time: Minute,
                     parents: Vec<u64>,
                     payload: Payload| {
        *next += 1;
        let e = Event {
            outcome: Default::default(),
            payload,
            id: *next,
            time,
            actor,
            room,
            peer,
            kind: kind.into(),
            detail: String::new(),
            parents,
            links: Vec::new(),
            system: system.into(),
        };
        stories.observe(sim, &e);
        e
    };
    let helped = write(
        giver,
        Some(taker),
        "accepted",
        "social",
        venue,
        at,
        vec![],
        Payload::Exchange {
            intent: "offer help".into(),
            trust_delta: [2, 2],
            aid: Some(Aid {
                helper: giver,
                recipient: taker,
                repayment: false,
                origin: None,
                strain_before: 180,
                relief: 60,
            }),
        },
    );
    // The next evening the owed resident is standing somewhere else, and the
    // kernel writes the minute they spent there as their own cause.
    let standing = write(
        taker,
        None,
        "complete",
        "activity",
        from,
        at + 1440,
        vec![],
        Payload::Activity {
            act: Act::Rest,
            object: None,
            hobby: None,
            precip: false,
        },
    );
    // The choice to walk back to the room the help was done in, written at the
    // room they are standing in.
    let parents = if linked {
        vec![helped.id, standing.id]
    } else {
        vec![standing.id]
    };
    let chose = write(
        taker,
        Some(giver),
        "choose",
        "utility",
        from,
        at + 1440 + 12,
        parents,
        Payload::Decision(Plan {
            why: None,
            packed: None,
            act: Act::Personal,
            to: venue,
            peer: Some(giver),
            score: 62,
            errand: None,
            chore: None,
            visit: None,
        }),
    );
    (helped.id, chose.id)
}

/// The chronicle tells a walk taken in search of the person who helped, and
/// tells it as that help's doing, only where the kernel wrote the help's own id
/// into the choice to set out for them. The same two events between two other
/// residents, with the cause id left out of the choice, name the same two rooms
/// and are told as no help's doing at all.
#[test]
fn a_walk_sent_by_a_favor_is_told_only_where_the_favor_is_named() {
    let sim = Sim::new(42, VILLAGE);
    let d = &sim.state().data;
    // Two real rooms of one village: the yard anyone may walk into, where a
    // help is done in front of people, and a shop across the square a resident
    // can be standing in when they choose to walk back.
    let venue = d
        .rooms
        .iter()
        .position(|r| r.key == "reach-hall-yard")
        .expect("the hall yard is a room");
    let from = d
        .rooms
        .iter()
        .position(|r| r.key == "reach-co-op-shop")
        .expect("the co-op shop is a room");
    assert_ne!(venue, from, "the help and the choice are two rooms apart");
    let mut stories = Stories::default();
    let mut next = 0;
    let at = 18 * 60;
    // One help, and the choice the kernel wrote as standing on it.
    let (helped, chose) =
        help_and_the_walk_it_sends(&sim, &mut stories, &mut next, venue, from, at, 0, 1, true);
    // The same two events, the same two rooms, the same minutes, between two
    // other residents - and no cause id written into the choice.
    let (same_help, same_choice) =
        help_and_the_walk_it_sends(&sim, &mut stories, &mut next, venue, from, at, 2, 3, false);
    // The chain the reader joined is the help and the choice that names it, and
    // the two are written at two different rooms.
    let chain = &stories.threads[&chose];
    assert_eq!(chain.len(), 2, "the help and the choice: {chain:?}");
    assert_eq!(chain[0].id, helped, "the help opens it");
    assert_eq!(chain[1].id, chose, "the choice closes it");
    assert!(
        chain[1].parents.contains(&helped),
        "the choice names the help: {:?}",
        chain[1].parents
    );
    assert_eq!(chain[0].room, venue, "helped in the first room");
    assert_eq!(chain[1].room, from, "and chosen in the second");
    assert_ne!(chain[0].room, chain[1].room, "a choice at another place");
    assert_eq!(
        chain[1].time / 1440 - chain[0].time / 1440,
        1,
        "and a day at least after it"
    );
    // The help nobody was sent for stays the one event it is: no chain grown,
    // and no walk told from two residents standing in the same rooms.
    assert!(
        !stories.threads.contains_key(&same_choice),
        "no cause written, no walk joined"
    );
    assert_eq!(
        stories.threads.get(&same_help).map_or(0, Vec::len),
        1,
        "the unjoined help tells no walk"
    );
    let (venue_name, from_name) = (d.rooms[venue].name.clone(), d.rooms[from].name.clone());
    let printed = stories.render(&sim, None, usize::MAX);
    let lines = printed
        .lines()
        .filter(|line| line.contains("A favor that sent them walking"))
        .collect::<Vec<_>>();
    assert_eq!(lines.len(), 1, "only the joined pair is told:\n{printed}");
    let line = lines[0];
    assert!(
        line.contains(&venue_name) && line.contains(&from_name),
        "both rooms are named: {line}"
    );
    assert!(
        line.contains("set out from") && line.contains("had helped them"),
        "the second walk points back to the place where help happened: {line}"
    );
    assert!(
        line.contains(&format!("#{helped}")) && line.contains(&format!("#{chose}")),
        "the pair is cited by its own ids: {line}"
    );
    assert!(
        !printed.contains(&format!("#{same_help}"))
            && !printed.contains(&format!("#{same_choice}")),
        "the unjoined pair tells no walk:\n{printed}"
    );
}

#[test]
fn the_chronicle_tells_a_find_a_gift_and_a_shared_turning_back() {
    let mut sim = Sim::new(42, VILLAGE);
    let mut stories = Stories::default();
    let mut prior = 0;
    let end = 1440 * 120;
    while sim.state().clock.now < end {
        sim.advance((sim.state().clock.now + 60).min(end));
        for e in sim.state().events.iter().filter(|e| e.id > prior) {
            stories.observe(&sim, e);
        }
        prior = sim.state().stats.events;
    }
    let all = stories.render(&sim, None, 100_000);
    // A gift can win the weekly slot over every standalone find. Use the
    // follow view to check that the original find still has its own story.
    let finds = stories.render(&sim, Some("came home from"), usize::MAX);
    assert!(finds.contains("came home from"), "no find told");
    assert!(all.contains("Keepsakes"), "no gift told");
    assert!(all.contains("were turned back at"), "no stranding told");
    // A told gift either names the walk that found it, or names the thing.
    let gift = all.lines().find(|l| l.contains(" gave ")).unwrap();
    println!("{gift}");
    assert!(
        (gift.contains(" found the ") && gift.contains(" gave it to "))
            || (!gift.contains(" gave it to ") && gift.contains(" gave ")),
        "{gift}"
    );
}

/// A gift whose chain has no find tells what was given, with the right article.
#[test]
fn a_gift_with_no_find_names_the_thing_with_its_article() {
    let sim = Sim::new(42, VILLAGE);
    let d = &sim.state().data;
    let vowel = |s: &str| s.starts_with(['A', 'E', 'I', 'O', 'U', 'a', 'e', 'i', 'o', 'u']);
    let an_item = d.items.iter().position(|i| vowel(&i.name));
    let a_item = d.items.iter().position(|i| !vowel(&i.name));
    let mut stories = Stories::default();
    let mut next = 0;
    for (item, article) in [(an_item, "an"), (a_item, "a")] {
        let Some(item) = item else { continue };
        next += 1;
        let e = Event {
            outcome: Default::default(),
            payload: Payload::Gift {
                giver: 0,
                receiver: 1,
                item,
                found: None,
            },
            id: next,
            time: 1440 * 3 + 600,
            actor: 0,
            room: 0,
            peer: Some(1),
            kind: "gift".into(),
            detail: String::new(),
            parents: vec![],
            links: Vec::new(),
            system: "social".into(),
        };
        stories.observe(&sim, &e);
        let text = stories.render(&sim, None, usize::MAX);
        let thing = &d.items[item].name;
        let line = text
            .lines()
            .find(|l| l.contains("Keepsakes"))
            .unwrap_or_else(|| panic!("no gift told:\n{text}"));
        let (giver, receiver) = (&d.people[0].name, &d.people[1].name);
        assert!(
            line.contains(&format!("{giver} gave {receiver} {article} {thing}")),
            "{line}"
        );
        assert!(!line.contains(" gave it to "), "{line}");
        // Start the next case from a clean chronicle.
        stories = Stories::default();
    }
    assert!(
        an_item.is_some() || a_item.is_some(),
        "the village has items"
    );
}

/// A storm written event by event the way `storms.rs` writes it: forecast,
/// two households readying, the damage, an illness caused by it, a shelter, an
/// aftermath logged at a dawn while it was still blowing (not its end), the
/// real aftermath, and the help after it. The printed line is fixed exactly.
#[test]
fn a_storm_is_told_from_forecast_to_aftermath_in_a_fixed_format() {
    let sim = Sim::new(42, VILLAGE);
    let d = &sim.state().data;
    let (a, b, c) = (
        d.people[0].name.clone(),
        d.people[1].name.clone(),
        d.people[2].name.clone(),
    );
    let starts = 3 * 1440 + 5 * 60;
    let ends = starts + 10 * 60;
    let what = Payload::Weather {
        spell: storms::SpellKind::Gale,
        severity: 2,
        starts,
        ends,
    };
    let mut stories = Stories::default();
    // Far above any id the fresh island has written, so no history moment
    // of its own is mistaken for one of these.
    let mut next = 10_000_000u64;
    let mut write = |actor: Id,
                     peer: Option<Id>,
                     system: &str,
                     kind: &str,
                     time: Minute,
                     parents: Vec<u64>,
                     payload: Payload| {
        next += 1;
        let e = Event {
            outcome: Default::default(),
            payload,
            id: next,
            time,
            actor,
            room: 0,
            peer,
            kind: kind.into(),
            detail: String::new(),
            parents,
            links: Vec::new(),
            system: system.into(),
        };
        stories.observe(&sim, &e);
        e.id
    };
    let w = || what.clone();
    let forecast = write(0, None, "weather", "forecast", 2 * 1440 + 360, vec![], w());
    write(
        1,
        None,
        "weather",
        "batten",
        2 * 1440 + 360,
        vec![forecast],
        w(),
    );
    write(
        2,
        Some(0),
        "weather",
        "check_on",
        2 * 1440 + 360,
        vec![forecast],
        w(),
    );
    let damage = write(1, None, "weather", "damage", 3 * 1440 + 360, vec![], w());
    let ill = write(
        2,
        None,
        "health",
        "ill",
        3 * 1440 + 360,
        vec![damage],
        Payload::Illness {
            until: 6 * 1440,
            from: None,
        },
    );
    let shelter = write(
        1,
        Some(0),
        "weather",
        "shelter",
        3 * 1440 + 360,
        vec![damage],
        w(),
    );
    // Written at a dawn while the gale still blew: not its end.
    let early = write(0, None, "weather", "aftermath", 3 * 1440 + 400, vec![], w());
    write(
        2,
        Some(0),
        "weather",
        "mutual_aid",
        3 * 1440 + 400,
        vec![early],
        w(),
    );
    let passed = write(0, None, "weather", "aftermath", 4 * 1440 + 360, vec![], w());
    let aid = write(
        2,
        Some(1),
        "weather",
        "mutual_aid",
        4 * 1440 + 360,
        vec![passed],
        w(),
    );
    let printed = stories.render(&sim, None, 30);
    let lines: Vec<_> = printed
        .lines()
        .filter(|l| l.contains("| Storms**"))
        .collect();
    assert_eq!(
        lines,
        vec![format!(
            "**Day 5 | Storms**  On day 3, {a} brought word of a storm due the next day, \
             and 2 residents made ready. On day 4 at 05:00 the storm broke over the island \
             (force 2), and 1 resident was laid low by it. {b} took {a} in. By day 5 it had \
             passed, having blown until 15:00 on day 4. {c} helped {b} clear up after it.  \
             (#{forecast}, #{damage}, #{ill}, #{shelter}, #{passed}, #{aid})"
        )],
        "{printed}"
    );
}

/// Over a fortnight seed 42 has hard weather, and `--stories` (limit 30)
/// prints it as a storm story in the format above.
#[test]
fn a_fortnight_on_seed_42_tells_a_storm() {
    let mut sim = Sim::new(42, VILLAGE);
    let mut stories = Stories::default();
    let mut prior = 0;
    let end = 1440 * 14;
    while sim.state().clock.now < end {
        sim.advance((sim.state().clock.now + 60).min(end));
        for e in sim.state().events.iter().filter(|e| e.id > prior) {
            stories.observe(&sim, e);
        }
        prior = sim.state().stats.events;
    }
    let printed = stories.render(&sim, None, 30);
    let lines: Vec<_> = printed
        .lines()
        .filter(|l| l.contains("| Storms**"))
        .collect();
    assert!(!lines.is_empty(), "no storm told:\n{printed}");
    for line in &lines {
        println!("{line}");
        assert!(line.starts_with("**Day ") && line.ends_with(')'), "{line}");
        assert!(
            line.contains("brought word of a") || line.contains(" broke over the island (force "),
            "{line}"
        );
        assert!(line.contains("  (#"), "cites its events: {line}");
    }
}

/// A social event written the way `social.rs`, `affairs.rs` and `fabric.rs`
/// write it, fed straight to the reader.
#[cfg(test)]
fn social(
    sim: &Sim,
    stories: &mut Stories,
    id: u64,
    time: Minute,
    actor: Id,
    peer: Id,
    kind: &str,
    payload: Payload,
) -> u64 {
    stories.observe(
        sim,
        &Event {
            outcome: Outcome::of("social", kind),
            payload,
            id,
            time,
            actor,
            room: 0,
            peer: Some(peer),
            kind: kind.into(),
            detail: String::new(),
            parents: vec![],
            links: Vec::new(),
            system: "social".into(),
        },
    );
    id
}

#[cfg(test)]
fn standing(x: Id, y: Id, shift: i32) -> Payload {
    Payload::Standing {
        teller: x,
        hearer: x,
        about: y,
        shift,
    }
}

/// A quarrel, two refused talks either way round, the feud, a third resident
/// opening a feud against the same target three minutes later, and the
/// holder's own mend: told in that order, naming all three, citing all six.
#[test]
fn feud_arc() {
    let sim = Sim::new(42, VILLAGE);
    let d = &sim.state().data;
    let (a, b, c) = (
        d.people[0].name.clone(),
        d.people[1].name.clone(),
        d.people[2].name.clone(),
    );
    let mut s = Stories::default();
    let quarrel = Payload::Quarrel {
        over: Over::Words,
        blame: [1, 0],
        trust: 6,
    };
    let day = 1440;
    let q = social(&sim, &mut s, 101, 2 * day + 600, 0, 1, "quarrel", quarrel);
    let r1 = social(
        &sim,
        &mut s,
        102,
        3 * day + 540,
        1,
        0,
        "declined",
        Payload::Failure,
    );
    let r2 = social(
        &sim,
        &mut s,
        103,
        4 * day + 720,
        0,
        1,
        "declined",
        Payload::Failure,
    );
    let f = social(
        &sim,
        &mut s,
        104,
        5 * day + 900,
        0,
        1,
        "feud",
        standing(0, 1, -20),
    );
    let o = social(
        &sim,
        &mut s,
        105,
        5 * day + 903,
        2,
        1,
        "feud",
        standing(2, 1, -20),
    );
    let m = social(
        &sim,
        &mut s,
        106,
        6 * day + 800,
        0,
        1,
        "mend",
        standing(0, 1, 8),
    );
    // The third resident's feud is its own episode, still open.
    assert_eq!(s.feuds.len(), 2);
    assert_eq!((s.feuds[1].holder, s.feuds[1].target), (2, 1));
    assert!(s.feuds[1].mend.is_none() && s.feuds[1].also.is_empty());
    let printed = s.render(&sim, None, usize::MAX);
    let line = printed
        .lines()
        .find(|l| l.contains("| Feuds**"))
        .unwrap_or_else(|| panic!("no feud told:\n{printed}"));
    assert!(
        line.ends_with(&format!("(#{q}, #{r1}, #{r2}, #{f}, #{o}, #{m})")),
        "{line}"
    );
    for who in [&a, &b, &c] {
        assert!(line.contains(who.as_str()), "{who} named: {line}");
    }
    let at = |part: &str| {
        line.find(part)
            .unwrap_or_else(|| panic!("{part} told: {line}"))
    };
    let order = [
        at(&format!("{a} and {b} fell out over sharp words")),
        at(&format!("{b} wanted to talk and {a} turned them away")),
        at(&format!("{a} wanted to talk and {b} turned them away")),
        at(&format!("{a} would no longer sit with {b}")),
        at(&format!("{c} also fell out with {b}")),
        at(&format!("{a} let the grudge against {b} go")),
    ];
    assert!(order.windows(2).all(|w| w[0] < w[1]), "in order: {line}");
    assert!(
        !line.contains("still open") && !line.contains("friend"),
        "{line}"
    );
}

/// An opening with no mend of its own is told as open, and the target's mend
/// of their own grudge the other way round does not close it.
#[test]
fn feud_still_open() {
    let sim = Sim::new(42, VILLAGE);
    let d = &sim.state().data;
    let (a, b) = (d.people[0].name.clone(), d.people[1].name.clone());
    let mut s = Stories::default();
    let f = social(
        &sim,
        &mut s,
        201,
        3 * 1440 + 600,
        0,
        1,
        "feud",
        standing(0, 1, -21),
    );
    let back = social(
        &sim,
        &mut s,
        202,
        4 * 1440 + 600,
        1,
        0,
        "mend",
        standing(1, 0, 8),
    );
    assert!(s.feuds[0].mend.is_none());
    let printed = s.render(&sim, None, usize::MAX);
    let line = printed
        .lines()
        .find(|l| l.contains("| Feuds**"))
        .unwrap_or_else(|| panic!("no feud told:\n{printed}"));
    assert!(
        line.contains(&format!("{a}'s grudge against {b} is still open.")),
        "{line}"
    );
    assert!(line.ends_with(&format!("(#{f})")), "{line}");
    assert!(!line.contains(&format!("#{back}")), "{line}");
}

/// A quarrel with no feud after it is no feud story.
#[test]
fn feud_requires_opening() {
    let sim = Sim::new(42, VILLAGE);
    let mut s = Stories::default();
    let quarrel = Payload::Quarrel {
        over: Over::Unpaid,
        blame: [1, 1],
        trust: 6,
    };
    social(&sim, &mut s, 301, 2 * 1440, 0, 1, "quarrel", quarrel);
    social(
        &sim,
        &mut s,
        302,
        2 * 1440 + 60,
        0,
        1,
        "declined",
        Payload::Failure,
    );
    let printed = s.render(&sim, None, usize::MAX);
    assert!(!printed.contains("Feuds"), "{printed}");
}

#[test]
fn story_days_are_numbered_for_people_not_arrays() {
    let sim = Sim::new(42, VILLAGE);
    let mut stories = Stories::default();
    social(
        &sim,
        &mut stories,
        401,
        0,
        0,
        1,
        "stranded",
        Payload::Stranded {
            wind_kmh: 42,
            trust: 3,
            heeded: 1,
        },
    );
    let row = stories
        .told(&sim, None, usize::MAX)
        .into_iter()
        .next()
        .expect("the shared setback is a story");
    assert_eq!(row.day, 0, "stored day remains zero-based");
    assert!(row.line().starts_with("**Day 1 | "), "{}", row.line());
    assert!(row.story.contains("wind"), "{}", row.story);
    assert!(
        row.story
            .contains("a little more trusting of one another (+3)"),
        "the recorded consequence is named: {}",
        row.story
    );
    assert!(!row.story.contains("bonded over it"), "{}", row.story);
}

#[test]
fn feast_story_tells_who_arrived_and_who_joined() {
    let sim = Sim::new(42, VILLAGE);
    let mut stories = Stories::default();
    social(
        &sim,
        &mut stories,
        501,
        3 * 1440 + 17 * 60,
        0,
        1,
        "festival",
        Payload::Festival { which: 0 },
    );
    social(
        &sim,
        &mut stories,
        502,
        3 * 1440 + 17 * 60 + 1,
        1,
        0,
        "festival",
        Payload::Festival { which: 0 },
    );
    let row = stories
        .told(&sim, None, usize::MAX)
        .into_iter()
        .next()
        .expect("a gathering is a story");
    assert!(
        row.story.contains("The evening began with"),
        "{}",
        row.story
    );
    assert!(row.story.contains("first to arrive"), "{}", row.story);
    assert!(
        row.story.contains("1 other resident joined them"),
        "the attendance count is explicit: {}",
        row.story
    );
    assert!(
        row.story.contains("each knew") && row.story.contains("a little better"),
        "the recorded familiarity change is explicit: {}",
        row.story
    );
}

#[test]
fn birthday_story_does_not_invent_a_quiet_day() {
    let sim = Sim::new(42, VILLAGE);
    let celebrant = sim.state().data.people[0].name.clone();
    let mut stories = Stories::default();
    social(
        &sim,
        &mut stories,
        601,
        0,
        0,
        1,
        "birthday",
        Payload::Birthday { friends: 0 },
    );
    let row = stories
        .told(&sim, None, usize::MAX)
        .into_iter()
        .next()
        .expect("birthday is told");
    assert_eq!(
        row.story,
        format!("No close friend was glad of {celebrant}'s birthday.")
    );
}

/// The decision's own structured reason, told after the sentence it explains.
/// Nothing is added for a choice the kernel wrote no reason on.
fn reckoning(p: &crate::Plan) -> String {
    p.why
        .as_ref()
        .map(|w| format!(" As they weighed it: {}.", w.explain()))
        .unwrap_or_default()
}

/// A choice where an unmet need, grown pressing, pulled the resident off an
/// intention they held: the kernel's reason names both.
fn second_thoughts(p: &crate::Plan) -> bool {
    use crate::Need::*;
    p.peer.is_none()
        && p.why.as_ref().is_some_and(|w| {
            matches!(w.need, Company | Play | Order | Ease)
                && matches!(w.interrupted, Some(n) if n != w.need)
                && w.factors.iter().any(|(n, d)| n == "urgency" && *d >= 12)
        })
}
