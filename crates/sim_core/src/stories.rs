//! Island stories told from recorded events: favours returned, feuds, storms,
//! visits and the like. Only what has a cause and an outcome is told; routine
//! chores, colds and presents stay in the event record. No report feeds back
//! into planning. The CLI's `--stories` and the Preview's Chronicle read it.
use crate::*;
use std::collections::BTreeMap;
use std::fmt::Write;

#[derive(Default)]
pub struct Stories {
    disagreements: BTreeMap<(Id, Id), Event>,
    prior: BTreeMap<u64, Event>,
    taught: BTreeMap<(Id, Id), u64>,
    /// Keepsakes brought home, by the errand that found them.
    finds: BTreeMap<u64, Event>,
    /// Colds by the event that wrote them, so a meal left for the ill can open on them.
    colds: BTreeMap<u64, Event>,
    /// How many went to each feast, by day and room.
    feasts: BTreeMap<(u64, usize), u32>,
    /// Each story's events, oldest first, by the event that opened it.
    threads: BTreeMap<u64, Vec<Event>>,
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
    /// The hook: who it is about and how it came out, in a few words.
    pub headline: String,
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
        d: &Content,
        last: u64,
        day: u64,
        category: &'static str,
        headline: String,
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
        let names: Vec<&str> = people.iter().map(|&i| d.people[i].name.as_str()).collect();
        Self {
            opening: last,
            last,
            day,
            category,
            headline,
            story: brief(&story, &names),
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
            self.headline,
            self.story
        )
    }

    pub fn involves(&self, who: Id) -> bool {
        self.people.contains(&who)
    }
}

/// A full name is given once; after that the first name will do, unless two
/// of the people in the story share it.
fn brief(story: &str, names: &[&str]) -> String {
    let first = |n: &str| n.split(' ').next().unwrap_or(n).to_string();
    let mut out = story.to_string();
    for &full in names {
        let short = first(full);
        if short == full
            || names
                .iter()
                .any(|&o| o != full && (first(o) == short || o.starts_with(full)))
        {
            continue;
        }
        if let Some(at) = out.find(full) {
            let (head, tail) = out.split_at(at + full.len());
            out = format!("{head}{}", tail.replace(full, &short));
        }
    }
    out
}

fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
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
    pub fn observe(&mut self, e: &Event) {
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
            Payload::Pastime { trial, .. } => trial.root,
            Payload::Exchange { aid: Some(a), .. } => a.origin.unwrap_or(e.id),
            Payload::Revisit { origin, .. } => *origin,
            // What an errand brought home is a story once it is handed on:
            // the gift is told after it by the cause links the kernel wrote.
            Payload::Find { .. } => {
                if let Some(&errand) = e.parents.first() {
                    self.finds.insert(errand, e.clone());
                }
                return;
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
            Payload::FamilyGrowth
            | Payload::FamilyMeal { .. }
            | Payload::FamilyBirth { .. }
            | Payload::Season { .. } => e.id,
            Payload::Illness { .. } => {
                self.colds.insert(e.id, e.clone());
                return;
            }
            Payload::Care { .. } => {
                if let Some(cold) = e.parents.iter().find_map(|p| self.colds.get(p)).cloned() {
                    self.threads.insert(e.id, vec![cold]);
                }
                e.id
            }
            Payload::Visit {
                moment: crate::VisitMoment::Welcomed { .. } | crate::VisitMoment::Lapsed { .. },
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
            Payload::Learned { specialty } => {
                if let Some(&lesson) = self.taught.get(&(e.peer.unwrap(), *specialty)) {
                    let prior = self.threads[&lesson].last().unwrap().clone();
                    self.threads.insert(e.id, vec![prior]);
                }
                self.taught.insert((e.actor, *specialty), e.id);
                e.id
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
        Some((last, s))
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
        let plain = |s: &str| s.to_string();
        let needle = follow.unwrap_or("").to_lowercase();
        let mut selected = BTreeMap::new();
        for (&root, chain) in &self.threads {
            let first = &chain[0];
            let e = chain.last().unwrap();
            let day = e.time / 1440;
            let day_number = day + 1;
            let who = name(e.actor);
            let at = place(e);
            let (mut category, mut rank, mut headline, mut story) = match &e.payload {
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
                    let (headline, ending) = match e.kind.as_str() {
                        "adopted" => (
                            format!("{who} gave up {old} for {new}"),
                            format!("After three days of practice, {who} chose {new} over {old}."),
                        ),
                        "resumed" => (
                            format!("{who} tried {new} and went back to {old}"),
                            format!(
                                "Three days of {new} were enough for {who}, who went back to {old}."
                            ),
                        ),
                        "lapsed" => (
                            format!("{who} let {new} drop"),
                            format!(
                                "Ten days passed without three practice days. {who} returned to {old}."
                            ),
                        ),
                        // A pastime still being tried is told once it is decided.
                        _ => continue,
                    };
                    (
                        "After hours",
                        if e.kind == "adopted" && day / 7 % 3 == 0 {
                            6
                        } else if e.kind == "resumed" {
                            5
                        } else {
                            4
                        },
                        headline,
                        format!("{story} {ending}"),
                    )
                }
                // One favor, told once: the help, any walk back that found
                // nobody, and the day it was returned.
                Payload::Exchange {
                    aid: Some(a),
                    trust_delta,
                    ..
                } if a.repayment && a.origin == Some(first.id) => {
                    let giver = name(a.helper);
                    let taker = name(a.recipient);
                    let then = first.time / 1440;
                    let task = &d.people[a.helper].task;
                    let next = &d.people[a.recipient].task;
                    let asked = matches!(&first.payload, Payload::Exchange { intent, .. } if intent == "request help");
                    let start = if asked {
                        format!("{giver} asked {taker} for a hand to {task}")
                    } else {
                        format!("{taker} offered {giver} a hand to {task}")
                    };
                    let (mut found, mut missed) = (false, 0);
                    for v in chain {
                        if let Payload::Revisit { available, .. } = v.payload {
                            found |= available;
                            missed += u64::from(!available);
                        }
                    }
                    // A favor returned the day it was done, with no walk
                    // back for it, is an ordinary day.
                    if day == then && !found && missed == 0 {
                        continue;
                    }
                    let detour = match missed {
                        0 => String::new(),
                        1 => format!(" {giver} went back looking for {taker} once and found nobody."),
                        n => format!(
                            " {giver} went back looking for {taker} {n} times and found nobody."
                        ),
                    };
                    let venue = if place(first) == at {
                        "there".to_string()
                    } else {
                        format!("at {at}")
                    };
                    let end = if found {
                        format!(
                            "On day {day_number} {giver} went back, found {taker} {venue} and returned the favor, helping to {next}."
                        )
                    } else {
                        format!(
                            "On day {day_number} {giver} returned the favor {venue}, helping {taker} to {next}."
                        )
                    };
                    let reactions = match trust_delta.map(i32::signum) {
                        [1, -1] => format!(
                            " {who} came away more trusting, {} less so.",
                            name(e.peer.unwrap())
                        ),
                        [-1, 1] => format!(
                            " {} came away more trusting, {who} less so.",
                            name(e.peer.unwrap())
                        ),
                        [-1, -1] => " Even so, both came away trusting each other less.".to_owned(),
                        _ => String::new(),
                    };
                    (
                        "Favors",
                        (day - then).min(364) + 365 * missed.min(2) + 365 * u64::from(found),
                        match day - then {
                            0 => format!("{giver} went looking for {taker} to repay a favor"),
                            1 => format!("{giver} repaid {taker} the next day"),
                            n => format!("{giver} repaid {taker} after {n} days"),
                        },
                        format!(
                            "On day {} at {}, {start}.{detour} {end}{reactions}",
                            then + 1,
                            place(first)
                        ),
                    )
                }
                Payload::Learned { specialty } if first.id != e.id => {
                    let teacher = name(first.actor);
                    (
                        "Apprentices",
                        2,
                        format!(
                            "{teacher} passed {} on to {who}",
                            d.specialties[*specialty].name
                        ),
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
                    format!("{who} learned {}", d.specialties[*specialty].name),
                    format!(
                        "{who} learned {} from {} at {at}.",
                        d.specialties[*specialty].name,
                        name(e.peer.unwrap())
                    ),
                ),
                Payload::FamilyGrowth | Payload::FamilyMeal { .. } => {
                    ("Household life", 8, plain("Household life"), e.detail.clone())
                }
                Payload::FamilyBirth { .. } => (
                    "New residents",
                    10,
                    format!("A child was born at {}", d.rooms[e.room].name),
                    e.detail.clone(),
                ),
                Payload::BirthdayParty { .. } => (
                    "Birthday suppers",
                    7,
                    format!("A birthday supper at the {}", d.rooms[e.room].name),
                    e.detail.clone(),
                ),
                Payload::Visit { moment, .. } => (
                    "Visits between settlements",
                    9,
                    match (moment, e.peer) {
                        (crate::VisitMoment::Welcomed { .. }, Some(guest)) => {
                            format!("{who} welcomed {} from across the water", name(guest))
                        }
                        _ => plain("A visit never returned"),
                    },
                    e.detail.clone(),
                ),
                Payload::Potluck { .. } => (
                    "Hall yard potluck",
                    9,
                    plain(if e.kind == "served" {
                        "The Hall yard potluck was served"
                    } else {
                        "The Hall yard potluck was put off"
                    }),
                    e.detail.clone(),
                ),
                Payload::Festival { which }
                    if usize::from(*which) == crate::community::LANTERN_NIGHT =>
                {
                    (
                        "Midwinter lantern night",
                        9,
                        plain("Midwinter lantern night"),
                        format!("{who} {}.", e.detail),
                    )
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
                            "{} at the {}",
                            if others == 0 { "One guest" } else { "A full table" },
                            crate::community::FESTIVALS[*which as usize].1
                        ),
                        format!(
                            "The evening began with {who}, first to arrive for the {} at {at}. {gathering}",
                            crate::community::FESTIVALS[*which as usize].1
                        ),
                    )
                }
                Payload::Care { item, ill } => (
                    "A meal at the door",
                    6,
                    format!("{who} left a meal at {}'s door", name(*ill)),
                    format!(
                        "With {} staying in, {who} left {} at their door.",
                        name(*ill),
                        d.items[*item].name,
                    ),
                ),
                Payload::Season { kind } => (
                    "The island's weather",
                    4,
                    plain("The season turned"),
                    [
                        "The first gale of the autumn blew in.",
                        "The first fog of the summer rolled in.",
                    ][*kind as usize]
                        .to_string(),
                ),
                Payload::Gift {
                    giver,
                    receiver,
                    item,
                    ..
                } => {
                    // The chain holds the find, the gift before this one and
                    // this one. A present with no such history behind it is
                    // an ordinary kindness.
                    let [find, before, _] = chain.as_slice() else {
                        continue;
                    };
                    let (Payload::Find { .. }, Payload::Gift { giver: earlier, .. }) =
                        (&find.payload, &before.payload)
                    else {
                        continue;
                    };
                    let finder = find.actor;
                    let thing = &d.items[*item].name;
                    // When the earlier giver is not the finder, the gifts in
                    // between are owned up to, so it does not jump.
                    let passed = if *earlier == finder {
                        format!("gave it to {} on day {}", name(*giver), before.time / 1440 + 1)
                    } else if *giver == finder {
                        format!(
                            "gave it away. It came back to them from {} on day {}",
                            name(*earlier),
                            before.time / 1440 + 1
                        )
                    } else {
                        format!(
                            "gave it away. It had passed through other hands by the time {} gave it to {} on day {}",
                            name(*earlier),
                            name(*giver),
                            before.time / 1440 + 1
                        )
                    };
                    // A keepsake only handed on again is a present like any other.
                    if *receiver != finder {
                        continue;
                    }
                    let when = if before.time / 1440 == day {
                        "The same day".to_string()
                    } else {
                        format!("On day {day_number}")
                    };
                    let ending = format!(
                        "{when} at {at}, {} gave it back to {}, who had found it in the first place.",
                        name(*giver),
                        name(finder)
                    );
                    (
                        "Keepsakes",
                        6,
                        format!("The {thing} came back to {}", name(finder)),
                        format!(
                            "{} found the {thing} at {} on day {} and {passed}. {ending}",
                            name(finder),
                            place(find),
                            find.time / 1440 + 1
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
                        "The wind turned {who} and {} back at the quay",
                        name(e.peer.unwrap())
                    ),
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
                _ => continue,
            };
            let context = self.prior.get(&first.id);
            if let Some(argument) = context {
                let x = name(argument.actor);
                let y = name(argument.peer.unwrap());
                let scene = if argument.room == first.room {
                    String::new()
                } else {
                    format!(" at {}", place(argument))
                };
                story = format!(
                    "On day {}, {x} and {y} fell out{scene}, and each lost some trust in the other. {story}",
                    argument.time / 1440 + 1,
                );
                category = "After a disagreement";
                headline = format!("{x} and {y} fell out, then traded favors");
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
                        let mut told =
                            Told::of(d, e.id, day, category, headline, story, &events, &[]);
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
                let (holder, target) = (name(f.holder), name(f.target));
                let headline = if f.mend.is_some() {
                    format!("{holder} let a grudge against {target} go")
                } else {
                    format!("{holder} will not sit with {target}")
                };
                let mut told = Told::of(d, last.id, day, category, headline, story, &events, &[]);
                told.opening = f.opened.id;
                told.cited = cited;
                *entry = (rank, last.id, Some(told));
            }
        }
        let mut rows: Vec<Told> = selected.into_values().filter_map(|(_, _, row)| row).collect();
        rows.sort_by_key(|r| r.last);
        rows.drain(..rows.len().saturating_sub(limit));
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
            let what = g.spell.name();
            let headline = match (&g.broke, &g.passed) {
                (None, _) => format!("A {what} is on its way"),
                (_, None) => format!("A {what} is over the island"),
                _ => format!("The island came through a {what}"),
            };
            let day = last.time / 1440;
            let mut told = Told::of(d, last.id, day, "Storms", headline, story, &events, &pairs);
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
