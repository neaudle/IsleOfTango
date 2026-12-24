//! Village stories told from recorded events: gifts, favours, feuds, storms
//! and the rest. Sparse evidence for an observer. No report feeds back into
//! planning. The CLI's `--stories` and the Preview's Chronicle both read it.
use crate::*;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

#[derive(Default)]
pub struct Stories {
    packed: BTreeMap<(Id, Id), Event>,
    disagreements: BTreeMap<(Id, Id), Event>,
    prior: BTreeMap<u64, Event>,
    reports: BTreeMap<u64, Event>,
    /// Each shut counter as somebody read its sign: the counter's room and
    /// the reason on the sign, by the event that wrote the reading.
    signs: BTreeMap<u64, (Id, Option<String>)>,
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
    /// The events that wrote each shelter and each clearing-up, in step with
    /// `shelter` and `aid`, so the ones the story names can be cited.
    shelter_ids: Vec<u64>,
    aid_ids: Vec<u64>,
    /// The aftermath, written at the first dawn after the spell ended.
    passed: Option<Event>,
    aid: Vec<(Id, Id)>,
    /// Every event of the spell, to find the history moments it left.
    ids: Vec<u64>,
    /// The events the story names: the forecast, the onset, the first two
    /// shelters, the aftermath and the first two helpers. The sick and the
    /// rest of the sheltered are only counted.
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

impl Gust {
    /// Which two of `n` shelters or clearings-up the story names. The pair
    /// turns with the spell, so the same two residents do not stand for
    /// every storm of the year; only the named ones are cited.
    fn named(&self, n: usize) -> impl Iterator<Item = usize> + use<> {
        let from = (self.spell.starts / 7) as usize % n.max(1);
        (0..n.min(2)).map(move |k| (from + k) % n)
    }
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
        }
        let root = match &e.payload {
            Payload::Service {
                closed: true,
                cause,
                ..
            } if e.kind == "read sign" => {
                self.signs.insert(e.id, (e.room, cause.clone()));
                return;
            }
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
            shelter_ids: vec![],
            aid_ids: vec![],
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
                    g.shelter_ids.push(e.id);
                    g.shelter.push((e.actor, guest));
                }
            }
            "aftermath" if g.passed.is_none() && e.time >= spell.ends => {
                g.passed = Some(e.clone());
                g.cited.push(e.id);
            }
            "mutual_aid" if g.passed.as_ref().is_some_and(|p| e.parents.contains(&p.id)) => {
                if let Some(helped) = e.peer {
                    g.aid_ids.push(e.id);
                    g.aid.push((e.actor, helped));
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
        let gale = g.spell.kind == crate::storms::SpellKind::Gale;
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
                "On day {} at {} the {what} {} the island (force {})",
                g.spell.starts / 1440 + 1,
                clock(g.spell.starts),
                if gale { "broke over" } else { "settled on" },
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
            for i in g.named(g.shelter.len()) {
                let (host, guest) = g.shelter[i];
                write!(s, " {} took {} in.", name(host), name(guest)).unwrap();
            }
            if g.shelter.len() > 2 {
                let more = g.shelter.len() - 2;
                let verb = if more == 1 { "was" } else { "were" };
                write!(s, " {more} more {verb} taken in.").unwrap();
            }
            last = Some(b);
            match &g.passed {
                Some(p) => {
                    write!(
                        s,
                        " By day {} it had passed, having {} until {} on day {}.",
                        p.time / 1440 + 1,
                        if gale { "blown" } else { "held" },
                        clock(g.spell.ends),
                        g.spell.ends / 1440 + 1
                    )
                    .unwrap();
                    for i in g.named(g.aid.len()) {
                        let (helper, helped) = g.aid[i];
                        write!(
                            s,
                            " {} helped {} {} after it.",
                            name(helper),
                            name(helped),
                            if gale { "clear up" } else { "set things right" }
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
                " The island remembers {} of it, the first: {}.",
                count(1 + kept.count(), "moment", "moments"),
                sim.sentence(first)
            )
            .unwrap();
        }
        Some((last, s))
    }

    /// The revisit a walk to repay a help led to: the first one the walker
    /// made under that help, on the day they set out or the next. Returns the
    /// revisit, whether the helper was there and whether the favor was repaid
    /// at that very minute.
    fn revisit_after(&self, help: u64, walk: &Event) -> Option<(&Event, bool, bool)> {
        let chain = self.threads.get(&help)?;
        let v = chain.iter().find(|v| {
            v.actor == walk.actor
                && v.time >= walk.time
                && v.time - walk.time < 1440
                && matches!(v.payload, Payload::Revisit { .. })
        })?;
        let Payload::Revisit { available, .. } = v.payload else {
            unreachable!()
        };
        let repaid = chain.iter().any(|x| {
            x.time == v.time
                && matches!(&x.payload, Payload::Exchange { aid: Some(a), .. } if a.repayment)
        });
        Some((v, available, repaid))
    }

    /// How a walk to repay a help ended: whether the helper was there and
    /// whether the favor was repaid.
    fn walk_ended(&self, help: u64, walk: &Event) -> Option<(bool, bool)> {
        self.revisit_after(help, walk)
            .map(|(_, available, repaid)| (available, repaid))
    }

    /// The revisits already told at the end of a walk story, so they are not
    /// told again on their own.
    fn walked_revisits(&self) -> BTreeSet<u64> {
        let mut told = BTreeSet::new();
        for (&root, chain) in &self.threads {
            let [help, walk] = chain.as_slice() else {
                continue;
            };
            if walk.id != root || !self.favors.contains_key(&help.id) {
                continue;
            }
            if let Some((v, _, _)) = self.revisit_after(help.id, walk) {
                told.insert(v.id);
            }
        }
        told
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
            format!("At {at}, {taker} asked {giver} to help {job}.")
        } else {
            format!("At {at}, {giver} offered to help {taker} {job}.")
        };
        let bench_name = &d.rooms[bench].name;
        let eased = if aid.relief >= 50 {
            "a good deal of"
        } else {
            "some of"
        };
        write!(
            story,
            " {giver} stayed at the {bench_name} beside {taker} for {minutes} minutes, and it took {eased} the strain off {taker}.",
        )
        .unwrap();
        if let Some(tool) = &hand.tool
            && let Payload::Object {
                item: Some(item), ..
            } = tool.payload
        {
            // A handover is written by the one who takes the tool, naming
            // the one who gave it.
            match tool.peer {
                Some(from) if tool.kind == "handover" => write!(
                    story,
                    " {} let {} have the {} for the job.",
                    d.people[from].name,
                    d.people[tool.actor].name,
                    d.items[item].name
                ),
                _ => write!(story, " The {} changed hands there.", d.items[item].name),
            }
            .unwrap();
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
        // What each word-of-mouth story comes down to (which counter, why it
        // was shut, where they ate instead), by the event it ends on.
        let mut echoes: BTreeMap<u64, String> = BTreeMap::new();
        let walked = self.walked_revisits();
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
                    let stay = p.to == e.room;
                    let sought = match (w.need, stay) {
                        (crate::Need::Company, _) => "looked for company",
                        (crate::Need::Order, true) => "saw to the chores there instead",
                        (crate::Need::Order, false) => "went to see to the chores",
                        (crate::Need::Ease, true) => "put their feet up there",
                        (crate::Need::Ease, false) => "went to put their feet up",
                        _ => "took the hour for themselves",
                    };
                    let whither = if stay {
                        String::new()
                    } else {
                        format!(" at {}", d.rooms[p.to].name)
                    };
                    (
                        "Second thoughts",
                        w.urgency.max(0) as u64,
                        format!(
                            "At {at}, {who} left {dropped} and {sought}{whither}.{}",
                            reckoning_kept(p)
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
                    // How the walk ended, when the kernel wrote the arrival:
                    // the revisit this walk led to, told here rather than as
                    // a second, separate story.
                    let outcome = match self.walk_ended(first.id, e) {
                        Some((true, true)) => {
                            format!(" {giver} was there, and {taker} repaid the favor.")
                        }
                        Some((true, false)) => {
                            format!(" {giver} was there, but the favor went unpaid.")
                        }
                        Some((false, _)) => format!(" {giver} was not there."),
                        None => String::new(),
                    };
                    (
                        "A favor that sent them walking",
                        (day - first.time / 1440).min(364),
                        format!(
                            "On day {} at {where_helped}, {help}. Later, {taker} set out from {at} to look for {giver} in {venue}, where {giver} had helped them.{}{outcome}",
                            first.time / 1440 + 1,
                            reckoning(p)
                        ),
                    )
                }
                Payload::Decision(p) if p.act != Act::Fetch => {
                    let source = name(first.actor);
                    let destination = &d.rooms[p.to].name;
                    // The sign the report goes back to, through however many
                    // mouths: which counter it was, and why it was shut.
                    let mut seen = first;
                    let mut sign = None;
                    for _ in 0..8 {
                        let Some(&back) = seen.parents.first() else {
                            break;
                        };
                        if let Some(s) = self.signs.get(&back) {
                            sign = Some(s);
                            break;
                        }
                        match self.reports.get(&back) {
                            Some(r) => seen = r,
                            None => break,
                        }
                    }
                    let counter = sign.map_or_else(
                        || "the counter".to_owned(),
                        |(room, _)| format!("the {}", d.rooms[*room].name),
                    );
                    let because = match sign.and_then(|(_, cause)| cause.as_deref()) {
                        Some("no stock") => " for want of stock",
                        Some("a storm is on") => " for the storm",
                        Some("the baker is away") => " with nobody to serve",
                        Some(c) if c.starts_with("the cook is ill") => " with the cook ill",
                        Some("the counter staff are ill") => " with the staff ill",
                        _ => "",
                    };
                    let secondhand = if std::ptr::eq(seen, first) {
                        ""
                    } else {
                        ", as they had heard it,"
                    };
                    echoes.insert(e.id, format!("{counter}{because}>{destination}"));
                    (
                        "Word of mouth",
                        e.time - first.time,
                        format!(
                            "At {}, {source} told {who}{secondhand} that {counter} was shut{because}. Later, {who} chose {destination} for a meal, taking that report into account.{}",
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
                            "{who} has practised on {} of the three days it takes to choose between {old} and {new}.",
                            match t.visits {
                                0 => "none".to_string(),
                                1 => "one".to_string(),
                                2 => "two".to_string(),
                                n => n.to_string(),
                            }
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
                    if walked.contains(&e.id) {
                        continue;
                    }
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
                    let wanted = common(&d.items[d.recipes[*job].output_item].name);
                    let made = common(&d.items[*item].name);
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
                            "{carrier} brought {kg} kg of {material} from {source} to {bench} for the {wanted}. At {clock}, {who} drew {spent} kg of {material} from the store there, and the {made} they made went to the {shelf}."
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
                Payload::Tale { item, .. } => {
                    // The keepsake's source is the errand that found it, or
                    // the gift that handed it on.
                    let found = e
                        .parents
                        .first()
                        .and_then(|errand| self.finds.get(errand))
                        .is_some_and(|f| f.actor == e.actor);
                    let how = if found {
                        "they had brought home"
                    } else {
                        "they had been given"
                    };
                    (
                        "Tales",
                        2,
                        format!(
                            "{who} told {} about the {} {how}.",
                            name(e.peer.unwrap()),
                            common(&d.items[*item].name)
                        ),
                    )
                }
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
                    // The chain holds the find, the gift before this one and
                    // this one. When the earlier giver is not the finder, the
                    // gifts in between are owned up to, so it does not jump.
                    let previous = chain
                        .iter()
                        .rev()
                        .nth(1)
                        .and_then(|e| match e.payload {
                            Payload::Gift {
                                giver, receiver, ..
                            } if found && giver != first.actor => Some(format!(
                                "It had passed through other hands by the time {} gave it to {} on day {}. ",
                                name(giver),
                                name(receiver),
                                e.time / 1440 + 1
                            )),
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
                        "{who} and {} were turned back at {at} by a {wind_kmh} km/h wind, {}. The setback left them {} more trusting of one another.",
                        name(e.peer.unwrap()),
                        match heeded {
                            0 => "neither having heard a warning",
                            1 => "one of them having had the warning",
                            _ => "both having had the warning",
                        },
                        if *trust >= 3 { "rather" } else { "a little" }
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
        // The same shut counter sending people to the same other table is
        // news once a season, not every week. Someone followed is still told
        // all of theirs.
        if follow.is_none() {
            let mut heard: BTreeMap<&str, u64> = BTreeMap::new();
            rows.retain(|r| {
                let Some(echo) = echoes.get(&r.0) else {
                    return true;
                };
                match heard.get(echo.as_str()) {
                    Some(&week) if r.1 < week + 4 => false,
                    _ => {
                        heard.insert(echo, r.1);
                        true
                    }
                }
            });
        }
        let mut kept =rows.split_off(rows.len().saturating_sub(limit));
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
            told.cited
                .extend(g.named(g.shelter.len()).map(|i| g.shelter_ids[i]));
            if g.passed.is_some() {
                told.cited
                    .extend(g.named(g.aid.len()).map(|i| g.aid_ids[i]));
            }
            told.cited.sort_unstable();
            rows.push(told);
        }
        rows.sort_by_key(|r| r.last);
        rows
    }
}

/// An item's name as it reads mid-sentence. Content names its goods in
/// sentence case ("Split stove wood"), so the capital is dropped unless the
/// first word is a proper adjective ("Japanese glass fishing float") or an
/// initialism.
fn common(name: &str) -> String {
    const PROPER: [&str; 2] = ["Japanese", "Harbour"];
    let first = name.split_whitespace().next().unwrap_or("");
    let initialism = first.chars().filter(|c| c.is_uppercase()).count() > 1;
    if PROPER.contains(&first) || initialism {
        return name.to_string();
    }
    let mut c = name.chars();
    c.next()
        .map_or(String::new(), |f| f.to_lowercase().chain(c).collect())
}

/// The decision's own structured reason, told after the sentence it explains.
/// Nothing is added for a choice the kernel wrote no reason on.
fn reckoning(p: &crate::Plan) -> String {
    p.why
        .as_ref()
        .map(|w| format!(" {}", w.tell()))
        .unwrap_or_default()
}

/// The reason for a story whose own sentence already says what was dropped.
fn reckoning_kept(p: &crate::Plan) -> String {
    p.why
        .as_ref()
        .map(|w| {
            let mut w = w.clone();
            w.interrupted = None;
            format!(" {}", w.tell())
        })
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
