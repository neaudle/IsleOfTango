//! Island stories told from recorded events: favours returned, feuds, storms,
//! visits and the like. Only what has a cause and an outcome is told; routine
//! chores, colds and presents stay in the event record. No report feeds back
//! into planning. The CLI's `--stories` and the Preview's Chronicle read it.
use crate::*;
use std::collections::BTreeMap;
use std::fmt::Write;

mod word;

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
    /// A child's story can outlast the event ring by weeks.
    families: BTreeMap<Id, u64>,
    /// Each spell of hard weather by the minute it breaks, told from the
    /// weather events the kernel wrote for it.
    spells: BTreeMap<Minute, Gust>,
    /// The damage event that opened each spell, so an illness the kernel wrote
    /// as caused by it is joined to that spell.
    broke: BTreeMap<u64, Minute>,
    /// Quarrels and refused talks of the last fortnight, oldest first, so a
    /// feud can be told from the first snub between the two.
    rubs: std::collections::VecDeque<Event>,
    /// The offer immediately preceding a reconciliation, including its dialogue.
    apology: Option<Event>,
    /// Every feud episode, in the order they opened.
    feuds: Vec<Feud>,
    /// The episode still open for each directed pair (holder, target).
    grudges: BTreeMap<(Id, Id), usize>,
    /// The last mend each directed pair wrote, so a later feud's look back
    /// stops there.
    mended: BTreeMap<(Id, Id), u64>,
    /// The last good word heard, to be told if a mend follows it at once.
    good_word: Option<Event>,
    /// Small scenes between two people, told from what was done and said:
    /// each one's events, oldest first, by the event that opened it.
    scenes: BTreeMap<u64, Vec<Event>>,
    /// A courtship can continue with a third person. Index the last
    /// answer or outing by event so unrelated plans never join it.
    aftermath: BTreeMap<u64, u64>,
    /// The island follows one missing object at a time, until it changes hands.
    search: Vec<Event>,
    /// Kitchen mishaps awaiting a diner's verdict, by the event that started the batch.
    pots: BTreeMap<u64, Event>,
    /// The scene still open between two people, by its kind.
    open: BTreeMap<(Scene, Id, Id), u64>,
    /// The evening's football, by the event of the first to bring a ball.
    fixture: Option<u64>,
    /// The bouts at the rope, by the event of whoever stepped in first.
    rope: Option<u64>,
    /// Falling-outs and every passing-on of them (`word.rs`).
    word: word::Word,
}

/// The kinds of small scene that can gain an aftermath.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Scene {
    /// Someone waited for a friend who never came, and what came of it.
    Waiting,
    /// One resident told another how they felt.
    Courting,
}

/// How long after it opened a scene can still gain an aftermath.
const SCENE_OPEN: Minute = 5 * 1440;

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
    shelter_ids: Vec<u64>,
    /// First and most recent visits, including the rooms where help happened.
    aid: Vec<Event>,
    /// The aftermath, written at the first dawn after the spell ended.
    passed: Option<Event>,
    /// Every event of the spell, to find the history moments it left.
    ids: Vec<u64>,
    /// The events the story names: the forecast, the onset, the first two
    /// shelters, the aftermath and the first and last helpers. The sick and the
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
                Payload::FamilyMeal { child, .. } => std::slice::from_ref(child),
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
pub(crate) fn brief(story: &str, names: &[&str]) -> String {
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
    /// Which two of `n` shelters the story names. The pair
    /// turns with the spell, so the same two residents do not stand for
    /// every storm of the year; only the named ones are cited.
    fn named(&self, n: usize) -> impl Iterator<Item = usize> + use<> {
        let from = (self.spell.starts / 7) as usize % n.max(1);
        (0..n.min(2)).map(move |k| (from + k) % n)
    }
}

impl Stories {
    pub fn observe(&mut self, e: &Event) {
        self.word.observe(e);
        if e.system == "social" {
            self.feud_event(e);
        }
        self.scene_event(e);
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
            // The reconciliation already tells the repayment. A gift of
            // time without a debt cannot start a new favor thread.
            Payload::Exchange { intent, aid: Some(_), .. } if intent == "make amends" => return,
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
                // A birthday present belongs to the supper as well as to
                // the object's history if it ever returns to its finder.
                if let Some(supper) = e.parents.first().and_then(|id| self.threads.get_mut(id))
                    && matches!(supper[0].payload, Payload::BirthdayParty { .. })
                {
                    supper.push(e.clone());
                }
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
            // A plan alone is not a birth. Match the exact decision the
            // parents acted on, even if a previous plan lapsed.
            Payload::Romance if e.system == "family" && e.kind == "made plans" => e.id,
            Payload::FamilyBirth { .. } => {
                let opening = e.parents.first().copied()
                    .filter(|id| self.threads.get(id).is_some_and(|chain| {
                        chain[0].system == "family" && chain[0].kind == "made plans"
                    }))
                    .unwrap_or(e.id);
                self.families.insert(e.actor, opening);
                opening
            }
            Payload::FamilyGrowth if e.kind == "first game" => {
                *self.families.entry(e.actor).or_insert(e.id)
            }
            Payload::FamilyGrowth | Payload::FamilyMeal { .. } | Payload::Season { .. } => e.id,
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
            Payload::BirthdayParty { .. } if matches!(e.kind.as_str(), "held" | "called off") => e.id,
            Payload::BirthdayParty { .. } if matches!(e.kind.as_str(), "remembered" | "belated") => {
                let Some(&supper) = e.parents.first().filter(|id| self.threads.contains_key(id)) else {
                    return;
                };
                supper
            }
            // The first to arrive opens the evening's story; the rest are counted.
            Payload::Festival { .. } => {
                let seen = self.feasts.entry((e.time / 1440, e.room)).or_default();
                *seen += 1;
                if *seen > 1 {
                    return;
                }
                e.id
            }
            // News told over a welcome belongs to that visit.
            Payload::Tell { .. } => {
                let Some(visit) = e
                    .parents
                    .get(1)
                    .filter(|id| {
                        self.threads.get(id).is_some_and(|chain| {
                            matches!(chain[0].payload, Payload::Visit { .. })
                        })
                    })
                else {
                    return;
                };
                *visit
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
            // An evening's football is one account, from the first ball
            // brought to Hill path to the handshakes (`field_game.rs`).
            Payload::FieldGame => {
                if e.kind == "gathering" {
                    self.fixture = Some(e.id);
                }
                let Some(root) = self.fixture else { return };
                root
            }
            // One gathering at the rope is one account, from whoever stepped
            // in first to the rope lying empty (`ring.rs`).
            Payload::Ring => {
                if e.kind == "gathering" {
                    self.rope = Some(e.id);
                }
                let Some(root) = self.rope else { return };
                root
            }
            // A town bot pushed out of trouble opens a story; the plate it
            // was carrying and anything its rescuer leaves on it carry it on
            // (`town_bots.rs`).
            Payload::Bot if e.kind == "pushed the bot free" => e.id,
            // The longest jump anyone has seen the delivery bot land is a
            // story by itself (`bot_jump.rs`).
            Payload::Bot if e.kind == "saw the bot jump" => e.id,
            // A hole in a shed is one story, from the crash to whoever
            // boards it up (`bot_shed.rs`).
            Payload::Bot if e.kind == "bot went through a wall" => e.id,
            Payload::Bot
                if matches!(
                    e.kind.as_str(),
                    "found the hole in the shed"
                        | "asked the bot to make it right"
                        | "told the bot who did it"
                        | "bot owned up"
                        | "bot would not mend the wall"
                        | "bot agreed to mend the wall"
                        | "mended the wall together"
                        | "mended the wall alone"
                ) =>
            {
                let Some(&root) = e.parents.iter().find(|id| self.threads.contains_key(id)) else { return };
                root
            }
            Payload::Bot if e.kind == "decorated the bot" => {
                match e.parents.iter().find(|id| self.threads.contains_key(id)) {
                    Some(&rescue) => rescue,
                    None => e.id,
                }
            }
            Payload::Item { .. } if e.kind == "bot brought a bowl" => {
                let Some(&rescue) = e.parents.iter().find(|id| {
                    self.threads.get(id).is_some_and(|chain| matches!(chain[0].payload, Payload::Bot))
                }) else {
                    return;
                };
                rescue
            }
            _ => return,
        };
        self.threads.entry(root).or_default().push(e.clone());
    }

    /// One event read for the small scenes it opens or carries on.
    fn scene_event(&mut self, e: &Event) {
        // The original pair may talk again while a third friend's outing
        // is still pending. Keep both branches in chronological order.
        if e.system == "romance" && e.kind == "still friends" {
            if let Some(root) = e.parents.first()
                && let Some(chain) = self.scenes.get_mut(root)
                && chain.iter().any(|answer| answer.kind == "declined")
            {
                chain.push(e.clone());
            }
            return;
        }
        // A confidence changes the pair. Follow the specific answer or
        // date and then the friend's promise, never just the names.
        if (e.system == "romance" && e.kind == "confided"
            || e.system == "meetup" && matches!(e.kind.as_str(), "met" | "stood up" | "said sorry"))
            && let Some(&parent) = e.parents.first()
            && let Some(&root) = self.aftermath.get(&parent)
            && let Some(chain) = self.scenes.get_mut(&root)
            && let Some(last) = chain.iter().rev().find(|prior| prior.kind != "still friends")
            && last.id == parent
            && (e.kind == "confided") == matches!(last.kind.as_str(), "declined" | "first evening")
        {
            chain.push(e.clone());
            self.aftermath.remove(&parent);
            if e.kind != "met" {
                self.aftermath.insert(e.id, root);
            }
            return;
        }
        if matches!(&e.payload, Payload::Exchange { intent, .. } if intent == "make amends") {
            self.apology = Some(e.clone());
            return;
        }
        if let Payload::Amends { quarrel, .. } = e.payload {
            // Only tell a reconciliation with a real setback or a share
            // of the work. Use the recorded causes even if roles reversed.
            if let Some(offer) = self.apology.take()
                && e.parents.first() == Some(&offer.id)
                && let Some(row) = self.rubs.iter().rev().find(|r| r.id == quarrel)
            {
                let refused = self.rubs.iter().find(|r| {
                    r.id > quarrel && r.kind == "declined" && r.detail == "make amends"
                        && r.parents.contains(&quarrel)
                });
                if refused.is_some() || matches!(offer.payload, Payload::Exchange { aid: Some(_), .. }) {
                    let mut chain = vec![row.clone()];
                    chain.extend(refused.cloned());
                    chain.extend([offer, e.clone()]);
                    self.scenes.insert(quarrel, chain);
                }
            }
            return;
        }
        if let Payload::ReturnThanks { origin, thanked: true } = e.payload {
            // A finder and a witness may each hear back, even after the
            // next loss. Only extend a story already worth telling.
            // Only one loss can be open at once, so the last loss
            // started before this return is the only possible match.
            if let Some((_, chain)) = self.scenes.range_mut(..origin).rev()
                .find(|(_, chain)| matches!(chain[0].payload, Payload::LostFound { .. }))
                && chain.iter().any(|step| step.id == origin)
            {
                chain.push(e.clone());
            }
            return;
        }
        if let Payload::LostFound { moment, witness, .. } = e.payload {
            use FindMoment::*;
            // A new loss (even of the same object) or a gap in observation
            // breaks the chain. Custody and conversation are separate parents.
            if moment == LeftBehind {
                self.search = vec![e.clone()];
            } else if let Some(last) = self.search.last() {
                if !e.parents.contains(&last.id) || moment == Recovered {
                    self.search.clear();
                } else {
                    self.search.push(e.clone());
                    if matches!(moment, Returned | Collected | Kept) {
                        let chain = std::mem::take(&mut self.search);
                        // A routine hand-back doesn't make the Chronicle.
                        if moment == Kept || witness.is_some() || chain.iter().any(|step| {
                            matches!(step.payload, Payload::LostFound { moment: Asked | ReadNote, .. })
                        }) {
                            self.scenes.insert(chain[0].id, chain);
                        }
                    }
                }
            }
            return;
        }
        let (scene, opens, joins) = match (e.system.as_str(), e.kind.as_str()) {
            // A cook can burn two dishes before either is served. The stove
            // records the same "pot on" event on the mishap and the tasting,
            // even if nobody was there to witness the mishap.
            ("kitchen", "pot caught" | "pot salty") => {
                self.pots.retain(|_, pot| e.time < pot.time + 1440);
                if let Some(&batch) = e.parents.first() {
                    self.pots.insert(batch, e.clone());
                }
                return;
            }
            ("kitchen", "remarked on the pot") => {
                // The first parent is the meal, the second is its batch.
                let mishap = e.parents.get(1).and_then(|batch| self.pots.remove(batch))
                    .filter(|pot| e.time < pot.time + 1440);
                let mut chain: Vec<_> = mishap.into_iter().collect();
                chain.push(e.clone());
                self.scenes.insert(chain[0].id, chain);
                return;
            }
            // The guest's walk back to the host's door ends the supper's story.
            ("welcome", "checked in" | "nobody in") => {
                if let Some(chain) = e.parents.first().and_then(|s| self.scenes.get_mut(s)) {
                    chain.push(e.clone());
                }
                return;
            }
            ("exercise", "waited in vain") => {
                self.scenes.insert(e.id, vec![e.clone()]);
                return;
            }
            ("exercise", "new partners") => {
                // Each missed date can still have its own Sunday reunion.
                if let [left, right, ..] = e.parents.as_slice()
                    && let Some(a) = self.scenes.get(left)
                    && let Some(b) = self.scenes.get(right)
                    && a[0].kind == "waited in vain" && b[0].kind == "waited in vain"
                {
                    self.scenes.insert(e.id, vec![a[0].clone(), b[0].clone(), e.clone()]);
                }
                return;
            }
            ("exercise", "buddy reunion") => {
                // Only a reunion that cites the actual missed run belongs
                // here. Ordinary training stays out of the Chronicle.
                if let Some(chain) = e.parents.first().and_then(|id| self.scenes.get_mut(id))
                    && chain[0].kind == "waited in vain" && chain.len() == 1
                    && e.time / 1440 == chain[0].time / 1440 + 1
                {
                    chain.push(e.clone());
                }
                return;
            }
            // A missed date and its apology stay with the confession.
            // An unrelated missed plan between the pair gets its own story.
            ("meetup", "stood up" | "said sorry") if e.peer.is_some_and(|peer| {
                let key = (Scene::Courting, e.actor.min(peer), e.actor.max(peer));
                self.open.get(&key).is_some_and(|root| {
                    let chain = &self.scenes[root];
                    e.time < chain[0].time + SCENE_OPEN
                        && e.parents.first() == chain.last().map(|last| &last.id)
                })
            }) => (Scene::Courting, false, true),
            ("meetup", "birthday plans") => (Scene::Waiting, true, false),
            ("meetup", "birthday outing") => (Scene::Waiting, false, true),
            ("meetup", "stood up") => (Scene::Waiting, true, true),
            ("meetup", "said sorry" | "met") => (Scene::Waiting, false, true),
            ("romance", "invited") => (Scene::Courting, true, false),
            ("romance", "mutual interest" | "declined" | "first evening") => {
                (Scene::Courting, false, true)
            }
            ("fishing", "landed a big one")
            | ("kitchen", "praised the pot" | "gave up a bowl" | "offered a bowl")
            | ("dice cups", "caught bluffing" | "called wrong")
            | ("welcome", "supper") => {
                self.scenes.insert(e.id, vec![e.clone()]);
                return;
            }
            _ => return,
        };
        let Some(peer) = e.peer else { return };
        let at = (scene, e.actor.min(peer), e.actor.max(peer));
        let live = self.open.get(&at).copied().filter(|root| {
            let first = &self.scenes[root][0];
            // A birthday invitation that lapsed with neither present must
            // not absorb a later, unrelated meeting of the same pair.
            let pending = first.kind == "birthday plans" && self.scenes[root].len() == 1;
            joins && e.time < first.time + SCENE_OPEN
                && (!pending || e.parents.contains(&first.id))
        });
        match live {
            Some(root) => {
                self.scenes.get_mut(&root).unwrap().push(e.clone());
                let closes = match (at.0, e.kind.as_str()) {
                    (Scene::Waiting, kind) => matches!(kind, "met" | "birthday outing"),
                    (Scene::Courting, kind) => matches!(kind, "declined" | "first evening"),
                };
                if closes {
                    self.open.remove(&at);
                    if at.0 == Scene::Courting {
                        self.aftermath.insert(e.id, root);
                    }
                }
            }
            None if opens => {
                self.scenes.insert(e.id, vec![e.clone()]);
                self.open.insert(at, e.id);
            }
            None => {}
        }
    }

    /// A small scene as told: its heading, rank, ending, headline and story.
    /// None when what happened is not worth a story by itself.
    fn scene_story(
        &self,
        sim: &Sim,
        chain: &[Event],
    ) -> Option<(&'static str, u64, u64, String, String)> {
        let d = &sim.state().data;
        let name = |i: Id| d.people[i].name.as_str();
        let first = &chain[0];
        let (a, b) = (name(first.actor), first.peer.map_or("", name));
        let room = &d.rooms[first.room].name;
        // What was said, at most `n` lines, each given to its speaker.
        let quote = |e: &Event, n: usize| {
            let mut out = String::new();
            let mut before = None;
            for (k, line) in e.said.iter().take(n).enumerate() {
                let verb = match before {
                    Some(who) if who == line.who => "added",
                    _ if k % 2 == 1 => "answered",
                    _ => "said",
                };
                write!(out, " {} {verb}, “{}”", name(line.who), line.text).unwrap();
                before = Some(line.who);
            }
            out
        };
        // Each later part says how long after the one before it came.
        let after = |before: &Event, e: &Event| match e.time / 1440 - before.time / 1440 {
            0 if e.time < before.time + 30 => "",
            0 => "Later, ",
            1 => "The next day, ",
            2 => "Two days later, ",
            3 => "Three days later, ",
            _ => "Some days later, ",
        };
        if let Payload::LostFound { thing, owner, .. } = first.payload {
            let split = chain.partition_point(|step| matches!(step.payload, Payload::LostFound { .. }));
            let (search, thanks) = chain.split_at(split);
            let end = search.last()?;
            let Payload::LostFound { finder: Some(finder), moment, .. } = end.payload else {
                return None;
            };
            let asked = chain.iter().filter(|e| matches!(
                e.payload, Payload::LostFound { moment: FindMoment::Asked, .. }
            )).count();
            let kept = moment == FindMoment::Kept;
            let what = sim.thing(thing)?.name;
            let object = if what.ends_with("spectacles") { "them" } else { "it" };
            let who = name(finder);
            let headline = if kept {
                format!("{who} kept {a}’s {what}")
            } else {
                format!("How {a} got their {what} back")
            };
            let venue = d.rooms[first.room].spoken();
            let mut story = format!("{a} left their {what} at {venue}. {who} picked {object} up");
            if asked > 0 {
                let n = count(asked, "person", "people");
                write!(story, " and asked {n} about the owner. No luck").unwrap();
            }
            story.push('.');
            let mut previous = first;
            if let Some(read) = search.iter().find(|e| matches!(
                e.payload, Payload::LostFound { moment: FindMoment::ReadNote, .. }
            )) {
                write!(story, " Then {who} spotted {a}’s note at the counter. The description matched.").unwrap();
                previous = read;
            }
            if let Some(named) = chain.iter().find(|e| matches!(
                e.payload, Payload::LostFound { moment: FindMoment::Named, .. }
            )) {
                let when = after(first, named);
                previous = named;
                if named.actor == owner {
                    write!(story, " {when}{a} recognized {object} in {who}’s hands.").unwrap();
                } else {
                    write!(story, " {when}{} told {who} they’d seen {a} set {object} down.", name(named.actor)).unwrap();
                }
            }
            if moment == FindMoment::Returned {
                write!(story, " {}{who} handed {object} back to {a}.", after(previous, end)).unwrap();
            } else if moment == FindMoment::Collected && matches!(
                previous.payload, Payload::LostFound { moment: FindMoment::ReadNote, .. }
            ) {
                let counter = d.rooms[end.room].spoken();
                write!(story, " {a} picked {object} up at {counter}, where {who} had left {object} for safekeeping.").unwrap();
            } else {
                write!(story, " {}{}.", after(previous, end), end.detail).unwrap();
            }
            previous = end;
            for visit in thanks {
                write!(story, " {}{}.", after(previous, visit), visit.detail).unwrap();
                previous = visit;
            }
            return Some(("Lost and found", (asked + thanks.len()) as u64 + 1, u64::from(kept), headline, story));
        }
        if b.is_empty() && !matches!(first.kind.as_str(), "landed a big one" | "pot caught" | "pot salty") {
            return None;
        }
        let tell = |n: usize| {
            let mut out = String::new();
            for (k, e) in chain.iter().enumerate() {
                if k > 0 {
                    out.push(' ');
                    out.push_str(after(&chain[k - 1], e));
                }
                out.push_str(&e.detail);
                out.push_str(&quote(e, n));
            }
            out
        };
        let has = |kind: &str| chain.iter().any(|e| e.kind == kind);
        Some(match (first.system.as_str(), first.kind.as_str()) {
            ("exercise", "waited in vain") => {
                if let [_, other, met] = chain {
                    let c = name(other.actor);
                    let headline = format!("{a} and {c} both got stood up at Hill path");
                    let story = format!(
                        "{a} came to run with {b}. {c} was waiting for {}. Neither partner came.{} {}",
                        name(other.peer?), quote(met, 3), met.detail
                    );
                    ("Ridge partners", 3, 2, headline, story)
                } else {
                    let met = chain.get(1)?;
                    let headline = format!("After a lonely Saturday, {a} and {b} ran together");
                    let story = format!("{} {}{}", first.detail, met.detail, quote(met, 2));
                    ("Ridge partners", 3, 1, headline, story)
                }
            }
            ("social", "quarrel") => {
                let end = chain.last()?;
                let Payload::Amends { days, .. } = end.payload else { return None };
                let offer = &chain[chain.len() - 2];
                let Payload::Exchange { aid, .. } = &offer.payload else { return None };
                let (who, other) = (name(offer.actor), name(offer.peer?));
                let cause = match first.payload {
                    Payload::Quarrel { over: Over::Unpaid, .. } => "a favor left unpaid",
                    _ => "sharp words",
                };
                let mut story = format!("{a} and {b} fell out over {cause}.");
                if let Some(no) = chain.iter().find(|r| r.kind == "declined") {
                    if no.said.len() >= 2 {
                        story.push_str(&quote(no, 2));
                    } else {
                        write!(story, " {} tried to make peace and was turned away.", name(no.actor)).unwrap();
                    }
                }
                let when = match days {
                    0 => "That same day".into(),
                    1 => "A day after the quarrel".into(),
                    _ => format!("After {days} days"),
                };
                // A whispered suggestion can give the speaker a second line.
                let reply = offer.said.iter().position(|line| line.who != offer.actor);
                let words = quote(offer, reply.map_or(2, |at| at + 1));
                let place = d.rooms[offer.room].spoken();
                write!(story, " {when}, {who} found {other} at {place}.{words}").unwrap();
                let headline = if let Some(help) = aid {
                    let terms = if help.repayment { "returning the favor" } else { "asking nothing in return" };
                    write!(story, " {who} stayed to share the work for half an hour, {terms}.").unwrap();
                    format!("{who} and {other} made peace over half an hour’s work")
                } else {
                    format!("{who} and {other} made up after a false start")
                };
                ("Making peace", chain.len() as u64 + u64::from(aid.is_some()), 0, headline, story)
            }
            ("meetup", "birthday plans") => {
                // A plan alone isn't a story. The birthday guest is the
                // invitee even when they were the first to start talking.
                let outcome = chain.get(1)?;
                let (rank, headline) = if outcome.kind == "birthday outing" {
                    (2, format!("{a} made time for {b}'s birthday"))
                } else if has("met") {
                    (5, format!("A second chance after {b}'s missed birthday outing"))
                } else if Some(outcome.actor) == first.peer {
                    (4, format!("{b} spent a birthday outing waiting for {a}"))
                } else {
                    (4, format!("{a} went alone to celebrate {b}'s birthday"))
                };
                let mut story = quote(first, first.said.len()).trim_start().to_owned();
                if story.is_empty() {
                    story = first.detail.clone();
                }
                for (before, e) in chain.iter().zip(&chain[1..]) {
                    write!(story, " {}{}{}", after(before, e), e.detail, quote(e, 8)).unwrap();
                }
                ("Birthday outings", rank, rank, headline, story)
            }
            ("meetup", _) => {
                // The one who waited wrote the first event; the other stayed away.
                let twice = chain.iter().filter(|e| e.kind == "stood up").count() > 1;
                let (ending, headline) = if twice {
                    (4, format!("{b} left {a} waiting twice"))
                } else if has("met") {
                    (3, format!("{b} made it up to {a} after leaving them waiting"))
                } else if has("said sorry") {
                    (2, format!("{b} said sorry for leaving {a} waiting"))
                } else {
                    (1, format!("{a} waited at {room} for {b}, who never came"))
                };
                // The apology was logged on its own day ("this afternoon",
                // "tomorrow evening"); told afterwards, the day is a past one.
                let mut story = String::new();
                for (k, e) in chain.iter().enumerate() {
                    if k > 0 {
                        story.push(' ');
                        story.push_str(after(&chain[k - 1], e));
                    }
                    let mut detail = e.detail.clone();
                    for part in ["morning", "afternoon", "evening"] {
                        detail = detail
                            .replace(&format!(" this {part}"), &format!(" that {part}"))
                            .replace(&format!(" tomorrow {part}"), &format!(" the next {part}"));
                    }
                    story.push_str(&detail);
                    story.push_str(&quote(e, 2));
                }
                ("Kept waiting", ending, ending, headline, story)
            }
            ("romance", _) => {
                if sim.close_family(first.actor, first.peer?) {
                    return None;
                }
                let (ending, headline) = if chain.last()?.kind == "still friends" {
                    (9, format!("{b} said no. Could {a} and {b} still be friends?"))
                } else if has("declined") && has("confided") {
                    let friend = name(chain.iter().find(|e| e.kind == "confided")?.peer?);
                    match chain.last()?.kind.as_str() {
                        "met" => (8, format!("{friend} made time for {a} after {b} said no")),
                        "stood up" => (7, format!("After {b} said no, {} was left waiting", name(chain.last()?.actor))),
                        "said sorry" => (7, format!("{} apologized for missing a chance to sit together", name(chain.last()?.actor))),
                        _ => (6, format!("{a} turned to {friend} after {b} said no")),
                    }
                } else if has("stood up") && has("first evening") {
                    (5, format!("{a} and {b} got a second chance at a first date"))
                } else if has("stood up") {
                    let wait = chain.iter().rev().find(|e| e.kind == "stood up")?;
                    let left = name(wait.actor);
                    let absent = name(wait.peer?);
                    if chain.last()?.kind == "said sorry" {
                        (4, format!("{absent} apologized for leaving {left} waiting on their first date"))
                    } else {
                        (3, format!("{left} waited for a first date with {absent}"))
                    }
                } else if has("first evening") {
                    (3, format!("{a} and {b} spent their first evening together"))
                } else if has("mutual interest") {
                    (2, format!("{a} spoke up, and {b} felt the same"))
                } else if has("declined") {
                    (1, format!("{a} spoke up, and {b} would rather stay friends"))
                } else {
                    return None;
                };
                // The answer carries the question and the reply as they were
                // spoken, so its own sentence would only say them twice.
                let mut story = first.detail.clone();
                for (k, e) in chain.iter().enumerate().skip(1) {
                    if k == 1 && !e.said.is_empty() {
                        story.push_str(&quote(e, 6));
                        continue;
                    }
                    story.push(' ');
                    story.push_str(after(&chain[k - 1], e));
                    story.push_str(&e.detail);
                    story.push_str(&quote(e, 6));
                }
                ("Courting", ending + 1, ending, headline, story)
            }
            ("kitchen", "praised the pot") => (
                "From the kitchen",
                2,
                9,
                format!("{a} could not say enough about {b}'s cooking"),
                tell(2),
            ),
            ("kitchen", "gave up a bowl") => (
                "The last helping",
                2,
                1,
                format!("{a} let {b} have the last helping"),
                tell(3),
            ),
            ("kitchen", "offered a bowl") => (
                "The last helping",
                1,
                2,
                format!("{b} would not take the last helping from {a}"),
                tell(3),
            ),
            ("kitchen", _) => {
                let remark = chain.last()?;
                let (critic, cook) = (name(remark.actor), name(remark.peer?));
                let headline = if remark.detail.contains("salty") {
                    format!("{critic} found {cook}'s cooking too salty, and said so")
                } else {
                    format!("{critic} could taste the burning in {cook}'s cooking")
                };
                let n = chain.len() as u64;
                ("From the kitchen", n + 1, n, headline, tell(2))
            }
            ("dice cups", kind) => {
                // A bid of more than a single die is the bolder tale.
                let bold = first.said.first().is_some_and(|l| !l.text.starts_with("One "));
                let rank = 1 + u64::from(bold);
                if kind == "called wrong" {
                    (
                        "At the dice cups",
                        rank,
                        2,
                        format!("{a} called {b} a liar at the dice cups, and was wrong"),
                        tell(4),
                    )
                } else {
                    (
                        "At the dice cups",
                        rank,
                        1,
                        format!("{a} caught {b} bluffing at the dice cups"),
                        tell(3),
                    )
                }
            }
            ("fishing", _) => {
                let maiden = first.detail.contains("first fish");
                (
                    "Down at the shore",
                    1 + u64::from(maiden),
                    1 + u64::from(maiden),
                    match (maiden, b.is_empty()) {
                        (true, true) => format!("{a} landed a first fish"),
                        (true, false) => format!("{a} landed a first fish, with {b} looking on"),
                        (false, true) => format!("{a} landed a big one"),
                        (false, false) => format!("{a} landed a big one, with {b} looking on"),
                    },
                    tell(2),
                )
            }
            ("welcome", _) => {
                // The host is asked because the guest eats alone.
                let guest = first.peer?;
                let alone = d
                    .people
                    .iter()
                    .filter(|p| p.home == d.people[guest].home)
                    .count()
                    == 1;
                let mut story = String::new();
                if alone {
                    write!(story, "{b} lives alone and mostly eats alone. ").unwrap();
                }
                story.push_str(&first.detail);
                let back = chain.iter().rfind(|e| e.kind == "checked in");
                let tries = chain.iter().filter(|e| e.kind == "nobody in").count();
                let (ending, headline) = match (back, tries) {
                    (Some(e), _) => {
                        write!(story, " {}", after(first, e)).unwrap();
                        // The record's own sentence, without its day number.
                        let came = e.detail.split(", who shared").next().unwrap_or(&e.detail);
                        if tries > 0 {
                            write!(
                                story,
                                "{came}. It was the second try: the first time nobody had been in. {a} was the happier for it."
                            )
                            .unwrap();
                        } else {
                            write!(story, "{came}. {a} was the happier for it.").unwrap();
                        }
                        (3, format!("{b} came back to look in on {a} after the supper"))
                    }
                    (None, 0) => (1, format!("{a} had {b} round for supper")),
                    (None, _) => {
                        let e = chain.last()?;
                        write!(
                            story,
                            " {}{b} walked over to return the kindness, and nobody was in.",
                            after(first, e)
                        )
                        .unwrap();
                        (2, format!("{b} came back to thank {a} for supper and found nobody in"))
                    }
                };
                ("Asked round for supper", ending, ending, headline, story)
            }
            _ => return None,
        })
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
            "mutual_aid" | "aid_declined" if g.passed.as_ref().is_some_and(|p| e.parents.contains(&p.id)) => {
                if e.peer.is_some() {
                    g.aid.truncate(1);
                    g.aid.push(e.clone());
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

    /// A feud told as one account: the quarrel behind it if there was one,
    /// how often the holder was turned away and what was said the last
    /// time, who took sides, and how it ended (a friend's good word, or the
    /// talk at which the grudge was put down) or that it still stands.
    /// Returns the latest event told, the story and the events it cites.
    fn feud_story<'a>(&self, sim: &Sim, f: &'a Feud) -> (&'a Event, String, Vec<u64>) {
        let d = &sim.state().data;
        let name = |i: Id| d.people[i].name.as_str();
        let (holder, target) = (name(f.holder), name(f.target));
        let times = |n: usize| match n {
            1 => "once".to_string(),
            2 => "twice".to_string(),
            3..=11 => format!(
                "{} times",
                ["three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven"][n - 3]
            ),
            _ => "a dozen times or more".to_string(),
        };
        let span = |from: Minute, to: Minute| match to / 1440 - from / 1440 {
            0 => "in a single day".to_string(),
            1 => "in two days".to_string(),
            n @ 2..=5 => format!(
                "in {} days",
                ["three", "four", "five", "six"][n as usize - 2]
            ),
            6..=9 => "in a week".to_string(),
            _ => "in a fortnight".to_string(),
        };
        let quote = |e: &Event| {
            let mut out = String::new();
            for (k, line) in e.said.iter().take(2).enumerate() {
                let verb = if k == 0 { "said" } else { "answered" };
                write!(out, " {} {verb}, “{}”", name(line.who), line.text).unwrap();
            }
            out
        };
        let mut cited: Vec<&Event> = vec![];
        let mut s = String::new();
        let quarrel = f
            .before
            .iter()
            .rfind(|e| matches!(e.payload, Payload::Quarrel { .. }));
        let over = quarrel.map(|q| match q.payload {
            Payload::Quarrel { over: Over::Unpaid, .. } => "a favor never returned",
            _ => "sharp words",
        });
        let first_snub = f
            .before
            .iter()
            .find(|e| e.kind == "declined" && e.actor == f.holder);
        // A quarrel that came before any refusal opens the account; one in
        // the middle of them is told after the count.
        let opens = quarrel.filter(|q| first_snub.is_none_or(|n| q.id < n.id));
        if let (Some(q), Some(over)) = (opens, over) {
            write!(s, "It began with {over} between {holder} and {target}. ").unwrap();
            cited.push(q);
        }
        // The holder is the one who kept being turned away.
        let snubs: Vec<&Event> = f
            .before
            .iter()
            .filter(|e| e.kind == "declined" && e.actor == f.holder)
            .collect();
        let back = f
            .before
            .iter()
            .filter(|e| e.kind == "declined" && e.actor == f.target)
            .count();
        if let (Some(first), Some(last)) = (snubs.first(), snubs.last()) {
            let after = if opens.is_some() { "After that " } else { "" };
            if snubs.len() == 1 {
                write!(
                    s,
                    "{after}{holder} went to talk to {target} at {} and was turned away.",
                    d.rooms[last.room].name
                )
                .unwrap();
            } else {
                write!(
                    s,
                    "{after}{holder} went to talk to {target} {} {} and was turned away every time.",
                    times(snubs.len()),
                    span(first.time, f.opened.time)
                )
                .unwrap();
                cited.push(first);
            }
            if !last.said.is_empty() {
                if snubs.len() > 1 {
                    write!(s, " The last time, at {}:", d.rooms[last.room].name).unwrap();
                }
                s.push_str(&quote(last));
            }
            if !cited.iter().any(|e| e.id == last.id) {
                cited.push(last);
            }
            s.push(' ');
            if let (Some(q), Some(over), None) = (quarrel, over, opens) {
                write!(s, "There had been {over} between them along the way. ").unwrap();
                cited.push(q);
            }
        }
        if back > 0 && snubs.is_empty() {
            let after = if opens.is_some() { "After that " } else { "" };
            write!(
                s,
                "{after}{target} came to talk {} and {holder} sent them away. ",
                times(back)
            )
            .unwrap();
        } else if back > 0 {
            write!(
                s,
                "{holder} had sent {target} away {} in turn. ",
                times(back)
            )
            .unwrap();
        }
        let enough = if snubs.len() > 1 {
            "That was once too often: "
        } else {
            ""
        };
        write!(
            s,
            "{enough}{holder} will not sit in the same room as {target} now."
        )
        .unwrap();
        cited.push(&f.opened);
        // Friends of the holder who cooled toward the target with them.
        if !f.also.is_empty() {
            let who: Vec<&str> = f.also.iter().map(|e| name(e.actor)).collect();
            let list = match who.as_slice() {
                [one] => one.to_string(),
                [one, two] => format!("{one} and {two}"),
                [one, two, ..] => format!("{one}, {two} and others"),
                [] => String::new(),
            };
            write!(s, " {list} took {holder}'s side.").unwrap();
            cited.extend(f.also.iter().take(2));
        }
        match &f.mend {
            Some(m) => {
                let days = m.time / 1440 - f.opened.time / 1440;
                let lasted = match days {
                    0 => "It did not last the day.".to_string(),
                    1 => "It lasted a day.".to_string(),
                    2..=6 => format!(
                        "It lasted {} days.",
                        ["two", "three", "four", "five", "six"][days as usize - 2]
                    ),
                    7..=10 => "It lasted better than a week.".to_string(),
                    11..=17 => "It lasted a fortnight.".to_string(),
                    _ => "It lasted weeks.".to_string(),
                };
                write!(s, " {lasted}").unwrap();
                if let Some(Payload::Standing { teller, .. }) = f.word.as_ref().map(|w| &w.payload) {
                    write!(
                        s,
                        " Then {} put in a good word for {target}, and {holder} let the grudge go.",
                        name(*teller)
                    )
                    .unwrap();
                    cited.extend(f.word.iter());
                } else if !m.said.is_empty() {
                    write!(
                        s,
                        " Then the two found themselves talking at {}.{} With that, {holder} let the grudge go.",
                        d.rooms[m.room].name,
                        quote(m)
                    )
                    .unwrap();
                } else {
                    write!(s, " Then {holder} let the grudge go.").unwrap();
                }
                cited.push(m);
            }
            None => write!(s, " The grudge still stands.").unwrap(),
        }
        cited.sort_by_key(|e| (e.time, e.id));
        cited.dedup_by_key(|e| e.id);
        let last = *cited.last().unwrap();
        (last, s, cited.iter().map(|e| e.id).collect())
    }

    /// A spell of hard weather told from onset to end, with the history the
    /// island kept of it. Returns the latest event told and the story; None
    /// when neither the forecast nor the onset was seen.
    fn storm_story<'a>(&self, sim: &Sim, g: &'a Gust) -> Option<(&'a Event, String)> {
        let d = &sim.state().data;
        let name = |i: Id| d.people[i].name.as_str();
        let what = g.spell.name();
        let gale = g.spell.kind == crate::storms::SpellKind::Gale;
        // A head count in words, as a neighbour would say it.
        let some = |n: usize| match n {
            1 => "one",
            2 => "two",
            3..=5 => "a few",
            6..=11 => "several",
            12..=23 => "a dozen or more",
            _ => "dozens",
        };
        let hour = |t: Minute| match t / 60 % 24 {
            0..=4 => "in the small hours",
            5..=7 => "at first light",
            8..=11 => "in the morning",
            12..=16 => "in the afternoon",
            17..=20 => "in the evening",
            _ => "late at night",
        };
        let pairs = |list: &[(Id, Id)], verb: &str, tail: &str| {
            let mut out = String::new();
            let picked: Vec<(Id, Id)> = g.named(list.len()).map(|i| list[i]).collect();
            // One neighbour doing both turns is named once.
            if let [(x, y), (again, z)] = picked[..]
                && x == again
            {
                return format!(" {} {verb} {} and {}{tail}.", name(x), name(y), name(z));
            }
            for (k, (x, y)) in picked.into_iter().enumerate() {
                if k == 0 {
                    write!(out, " {} {verb} {}{tail}", name(x), name(y)).unwrap();
                } else {
                    write!(out, ", and {} {verb} {}", name(x), name(y)).unwrap();
                }
            }
            if !out.is_empty() {
                out.push('.');
            }
            out
        };
        let mut s = String::new();
        let mut last = None;
        if let Some(f) = &g.forecast {
            write!(
                s,
                "{} brought word of a {what} a day ahead, and {} made ready.",
                name(f.actor),
                // A whole island shuttering its windows is not a head count.
                match g.ready {
                    0 => "nobody much".to_string(),
                    1..=12 => format!("{} households", some(g.ready)),
                    _ => "the island".to_string(),
                }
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
                "{} {} the island {}",
                if g.forecast.is_some() { "It" } else if gale { "A storm" } else { "A cold snap" },
                if gale { "broke over" } else { "settled on" },
                hour(g.spell.starts),
            )
            .unwrap();
            if g.sick > 0 {
                write!(
                    s,
                    " and sent {} to bed {}",
                    some(g.sick),
                    if gale { "soaked and shivering" } else { "chilled through" }
                )
                .unwrap();
            }
            s.push('.');
            s.push_str(&pairs(&g.shelter, "took", " in"));
            if g.shelter.len() > 2 {
                let more = some(g.shelter.len() - 2);
                let mut more = more.to_string();
                more[..1].make_ascii_uppercase();
                write!(s, " {more} more found room under a neighbour's roof.").unwrap();
            }
            last = Some(b);
            match &g.passed {
                Some(p) => {
                    let hours = g.spell.ends.saturating_sub(g.spell.starts) / 60;
                    let long = match hours {
                        0..=8 => "a few hours".to_string(),
                        9..=15 => "half a day".to_string(),
                        16..=30 => "a day and a night".to_string(),
                        _ => format!("{} days", ["two", "three", "four", "five", "six"]
                            [((hours + 12) / 24).clamp(2, 6) as usize - 2]),
                    };
                    write!(
                        s,
                        " It {} for {long} before it passed.",
                        if gale { "blew" } else { "held" },
                    )
                    .unwrap();
                    for visit in &g.aid {
                        write!(s, " {}.", visit.detail).unwrap();
                    }
                    last = Some(g.aid.last().unwrap_or(p));
                }
                None => s.push_str(" It has not passed yet."),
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
            let subject = if matches!(
                first.payload,
                Payload::BirthdayParty { .. } | Payload::Visit { .. }
            ) {
                first
            } else {
                e
            };
            let mut outcome = 0;
            let (category, rank, headline, story) = match &subject.payload {
                // A match that had something to it: won on the next goal,
                // turned by a latecomer, or one person's evening.
                _ if matches!(first.payload, Payload::FieldGame) => {
                    let Some(end) = chain.iter().find(|e| matches!(e.kind.as_str(), "won" | "draw"))
                    else {
                        continue;
                    };
                    let short = |i: Id| name(i).split(' ').next().unwrap_or_default();
                    let goals: Vec<&Event> = chain
                        .iter()
                        .filter(|e| e.kind == "goal" && !e.detail.contains("own net"))
                        .collect();
                    let mut tally = BTreeMap::<Id, usize>::new();
                    for g in &goals {
                        *tally.entry(g.actor).or_default() += 1;
                    }
                    let star = tally.iter().max_by_key(|&(&i, &n)| (n, std::cmp::Reverse(i)));
                    let level = chain.iter().any(|e| e.kind == "level");
                    let late = chain
                        .iter()
                        .filter(|e| e.kind == "joined")
                        .find(|j| goals.iter().any(|g| g.actor == j.actor && g.id > j.id));
                    // What they did with one another after the whistle
                    // (`field_game/customs.rs`), when it was a first, a
                    // change, or went wrong.
                    let rite = chain.iter().rev().find(|e| {
                        matches!(e.kind.as_str(), "rite born" | "rite changed" | "rite dropped" | "rite away")
                    });
                    let (headline, kind) = match (late, star) {
                        _ if let Some(r) = rite => {
                            let who = short(r.actor);
                            match r.kind.as_str() {
                                "rite born" => (format!("{who} started something at Hill path"), 5),
                                "rite changed" => (format!("{who} changed how Hill path does it"), 6),
                                "rite dropped" => (format!("{who} was thrown in the air and dropped"), 7),
                                _ => (format!("Nobody at Hill path could catch {who}"), 8),
                            }
                        }
                        (Some(j), _) => (format!("{} turned up late and scored", short(j.actor)), 1),
                        _ if level && end.kind == "won" => {
                            (format!("{} settled it on the next goal", short(end.actor)), 2)
                        }
                        _ if level => ("Nobody could find the next goal".to_string(), 3),
                        (_, Some((&i, &n))) if n >= 3 => {
                            (format!("{} scored {n} at Hill path", short(i)), 4)
                        }
                        _ => continue,
                    };
                    // The sides, each arrival, the goals that mattered and the result.
                    let told_goals = goals.len().saturating_sub(4);
                    let mut story = String::new();
                    for e in chain.iter().filter(|e| {
                        matches!(e.kind.as_str(), "kickoff" | "joined" | "knock" | "level" | "won" | "draw")
                            || e.kind.starts_with("rite")
                            || e.kind == "goal"
                                && goals.iter().position(|g| g.id == e.id).is_none_or(|k| k >= told_goals)
                    }) {
                        write!(story, "{}{}", if story.is_empty() { "" } else { " " }, e.detail).unwrap();
                    }
                    outcome = kind;
                    // A first or a mishap after the whistle is the week's story.
                    let after = match kind {
                        5 | 7 => 5,
                        6 | 8 => 3,
                        _ => 0,
                    };
                    ("Soccer", 3 + goals.len().min(4) as u64 + after, headline, story)
                }
                // Bouts at the rope that had something to them: nobody could
                // put one of them out, the one staying in was seen off, or
                // the lighter of two won.
                _ if matches!(first.payload, Payload::Ring) => {
                    let Some(end) = chain.iter().find(|e| e.kind == "closed") else { continue };
                    let short = |i: Id| name(i).split(' ').next().unwrap_or_default();
                    let bouts: Vec<&Event> = chain.iter().filter(|e| e.kind == "bout").collect();
                    let told = |mark: &str| bouts.iter().rev().find(|e| e.detail.contains(mark)).copied();
                    let other = |e: &Event| e.peer.map_or("somebody", short);
                    let running = |e: &Event| {
                        e.detail
                            .split("That is ")
                            .nth(1)
                            .and_then(|rest| rest.split(' ').next())
                            .unwrap_or("three")
                            .to_string()
                    };
                    let (headline, kind, rank) = if let Some(e) = told("Nobody has stayed in for") {
                        (format!("Nobody could put {} out of the rope: {} running", short(e.actor), running(e)), 1, 8)
                    } else if let Some(e) = told("had seen off") {
                        (format!("{} put {} out of the rope at last", short(e.actor), other(e)), 2, 6)
                    } else if let Some(e) = told("kilos on") {
                        (format!("{} was the lighter, and stayed in the rope", short(e.actor)), 3, 5)
                    } else if let Some(e) = told("running.") {
                        (format!("{} saw off {} running at the rope", short(e.actor), running(e)), 4, 4)
                    } else {
                        continue;
                    };
                    // Who came, the bouts with something to say, and how it was left.
                    let mut story = String::new();
                    for e in chain.iter().filter(|e| {
                        matches!(e.kind.as_str(), "gathering" | "taken up")
                            || e.id == end.id
                            || e.kind == "bout"
                                && ["running", "seen off", "kilos on"].iter().any(|m| e.detail.contains(m))
                    }) {
                        write!(story, "{}{}", if story.is_empty() { "" } else { " " }, e.detail).unwrap();
                    }
                    outcome = kind;
                    ("The rope", rank, headline, story)
                }
                // Somebody watched the delivery bot leave the ground and
                // land it, further than anyone had seen before.
                _ if matches!(first.payload, Payload::Bot) && first.kind == "saw the bot jump" => {
                    let witness = name(first.actor).split(' ').next().unwrap_or_default();
                    let far = first
                        .detail
                        .split(" jumped ")
                        .nth(1)
                        .and_then(|rest| rest.split(" m ").next())
                        .unwrap_or("a long way");
                    let headline = if first.detail.contains("loading ramp") {
                        format!("The delivery bot went off the old loading ramp: {far} m, and {witness} saw it")
                    } else {
                        format!("The delivery bot flew {far} m, and {witness} saw it")
                    };
                    outcome = 5;
                    ("The bots", 5, headline, first.detail.clone())
                }
                // The delivery bot went through somebody's shed.
                _ if matches!(first.payload, Payload::Bot) && first.kind == "bot went through a wall" => {
                    let has = |kind: &str| chain.iter().find(|e| e.kind == kind);
                    let owner = chain
                        .iter()
                        .find(|e| e.kind == "found the hole in the shed")
                        .map(|e| name(e.actor).split(' ').next().unwrap_or_default().to_string());
                    let whose = owner.clone().map_or_else(|| "a shed".to_string(), |o| format!("{o}’s shed"));
                    let (rank, headline) = if has("mended the wall together").is_some() {
                        (7, format!("The delivery bot went through {whose}, then held the boards to mend it"))
                    } else if has("bot would not mend the wall").is_some() {
                        (5, format!("The delivery bot went through {whose} and would not make it right"))
                    } else if has("bot owned up").is_some() {
                        (6, format!("The delivery bot owned up to the hole in {whose}"))
                    } else if let Some(alone) = has("mended the wall alone") {
                        let o = owner.clone().unwrap_or_default();
                        if alone.detail.contains("never been up that lane") || alone.detail.contains("the wind") {
                            (5, format!("{o} boarded up the shed and blamed the wrong one"))
                        } else {
                            (4, format!("{o} boarded up the hole the delivery bot left"))
                        }
                    } else if has("bot agreed to mend the wall").is_some() {
                        (4, format!("The delivery bot has promised to mend {whose}"))
                    } else if owner.is_some() {
                        (3, format!("There is a hole in {whose} the size of a delivery bot"))
                    } else {
                        (2, "There is a hole in a shed wall, and nobody has seen it yet".to_string())
                    };
                    let mut story = String::new();
                    for (k, e) in chain.iter().enumerate() {
                        write!(story, "{}{}", if k > 0 { " " } else { "" }, e.detail).unwrap();
                        if let Some(l) = e.said.first() {
                            let who = name(l.who).split(' ').next().unwrap_or_default();
                            write!(story, " {who} said, “{}”", l.text).unwrap();
                        }
                    }
                    outcome = rank;
                    ("The bots", rank, headline, story)
                }
                // One of the island's own bots, stuck and helped on its way.
                _ if matches!(first.payload, Payload::Bot) => {
                    let bot = sim
                        .town_bots()
                        .iter()
                        .find(|b| first.detail.contains(&b.name))
                        .map_or("the bot", |b| b.name.as_str());
                    let helper = name(first.actor).split(' ').next().unwrap_or_default();
                    let plate = chain.iter().find(|e| e.kind == "bot brought a bowl");
                    let trim = chain.iter().find(|e| e.kind == "decorated the bot");
                    let rank = 1 + 2 * u64::from(plate.is_some()) + 4 * u64::from(trim.is_some());
                    let headline = match (trim, plate) {
                        (Some(t), _) if t.id == first.id => format!("{helper} left {bot} something to wear"),
                        (Some(_), _) => format!("{helper} is tired of rescuing {bot}, and fond of it"),
                        (_, Some(p)) => format!(
                            "{bot} got {}’s plate there in the end",
                            name(p.actor).split(' ').next().unwrap_or_default()
                        ),
                        _ => format!("{helper} got {bot} going again"),
                    };
                    let mut story = String::new();
                    for (k, e) in chain.iter().enumerate() {
                        // Told once already: who it belongs to, and the wait.
                        let mut detail = e.detail.as_str();
                        if let Some(cut) = detail.find(" On the way it had sat stuck") {
                            detail = &detail[..cut];
                        }
                        let named = "delivery bot, ";
                        match detail.find(named).filter(|_| k > 0 && detail.starts_with(bot)) {
                            Some(at) => write!(story, " {bot} {}", &detail[at + named.len()..]).unwrap(),
                            None => write!(story, "{}{detail}", if k > 0 { " " } else { "" }).unwrap(),
                        }
                        if let Some(l) = e.said.first() {
                            let who = name(l.who).split(' ').next().unwrap_or_default();
                            write!(story, " {who} said, “{}”", l.text).unwrap();
                        }
                    }
                    outcome = rank;
                    ("The bots", rank, headline, story)
                }
                Payload::Pastime {
                    trial: t, hobby, lift, ..
                } if matches!(e.kind.as_str(), "adopted" | "resumed") => {
                    let old = d.hobby(t.previous);
                    let new = &d.hobby(*hobby).name;
                    let source = name(t.source);
                    let kept = e.kind == "adopted";
                    // Compare the verdict with the same three days of
                    // enjoyment alone (record_visit). Only then can we say
                    // that trust in the person suggesting it made the difference.
                    let on_its_own = t.enjoyment >= old.mood * 2;
                    let headline = if kept {
                        format!("{who} traded {} for {new}", old.name)
                    } else {
                        format!("{who} tried {new} and went back to {}", old.name)
                    };
                    let (rank, verdict) = if kept && !on_its_own {
                        (4, format!(
                            "{who} gave it three goes and, left alone with it, would have gone back to {old}. But the idea was {source}'s, and {who} trusts {source}: that tipped the balance. It is {new} now.", old = old.name
                        ))
                    } else if !kept && on_its_own {
                        (5, format!(
                            "{who} liked {new} well enough to keep it up. But {who} had stopped trusting {source} by then, and went back to {} rather than owe them the idea.", old.name
                        ))
                    } else if kept && *lift < 0 {
                        (3, format!(
                            "The third go went badly and sent {who} home low. {who} is keeping at it all the same."
                        ))
                    } else {
                        // A straightforward verdict, or a pastime tried and
                        // dropped with nothing changed, stays in the diary.
                        continue;
                    };
                    outcome = rank;
                    (
                        "After hours",
                        rank,
                        headline,
                        format!("{source} kept telling {who} to try {new}. {verdict}"),
                    )
                }
                // A favor and its repayment belong to a single story.
                Payload::Exchange {
                    aid: Some(a),
                    trust_delta,
                    ..
                } if a.repayment && a.origin == Some(first.id) => {
                    let giver = name(a.helper);
                    let taker = name(a.recipient);
                    let peer = name(e.peer.unwrap());
                    let split = match trust_delta.map(i32::signum) {
                        [1, -1] => Some((who, peer)),
                        [-1, 1] => Some((peer, who)),
                        _ => None,
                    };
                    let argument = self.prior.get(&first.id);
                    // A second walk that actually found the helper has
                    // its own ending, even if both came away happy.
                    let missed = chain.iter().any(|v| matches!(
                        v.payload, Payload::Revisit { available: false, .. }
                    ));
                    let found = missed && chain.iter().any(|v| {
                        v.time == e.time && v.actor == a.helper && v.room == e.room
                            && matches!(v.payload, Payload::Revisit { available: true, .. })
                    });
                    if argument.is_none() && !found && (split.is_none() || a.relief == 0) {
                        continue;
                    }
                    let mut story = String::new();
                    // The chore they were called away from is an aside
                    // (`dialogue.rs`), not part of what was said.
                    let trimmed = |text: &'_ str| -> String {
                        match text.rfind(" I was ") {
                            Some(at) if text.ends_with("it'll keep.")
                                || text[at..].starts_with(" I was only ") =>
                            {
                                text[..at].to_string()
                            }
                            _ => text.to_string(),
                        }
                    };
                    if let Some(row) = argument {
                        if let [open, reply, ..] = row.said.as_slice() {
                            let answer = trimmed(&reply.text);
                            write!(
                                story,
                                "{} said, “{}” {} answered, “{}” ",
                                name(open.who), open.text, name(reply.who), answer
                            )
                            .unwrap();
                        } else {
                            write!(story, "{giver} and {taker} had fallen out. ").unwrap();
                        }
                    }
                    let asked = matches!(&first.payload, Payload::Exchange { intent, .. }
                        if intent == "request help");
                    // The row and the favor are told as one turn of events:
                    // the help came in spite of what had been said.
                    if argument.is_some() {
                        if asked {
                            write!(story, "For all that, when {giver} next needed a hand it was {taker} they asked, and {taker} came.").unwrap();
                        } else {
                            write!(story, "For all that, {taker} was the one who stepped in, unasked, when {giver} next needed a hand.").unwrap();
                        }
                    } else if asked {
                        write!(story, "{giver} asked for help and {taker} pitched in.").unwrap();
                    } else {
                        write!(story, "{taker} volunteered to help {giver}.").unwrap();
                    }
                    // What was said over the first favor shows what it was.
                    if argument.is_some()
                        && let [open, reply, ..] = first.said.as_slice()
                    {
                        write!(
                            story,
                            " {} said, “{}” {} answered, “{}”",
                            name(open.who), open.text, name(reply.who), trimmed(&reply.text)
                        )
                        .unwrap();
                    }
                    let delay = day - first.time / 1440;
                    let when = match delay {
                        0 => "that same day".to_string(),
                        1 => "the next day".to_string(),
                        2 => "two days later".to_string(),
                        3 => "three days later".to_string(),
                        4..=6 => "some days later".to_string(),
                        _ => "more than a week later".to_string(),
                    };
                    if found {
                        let place = d.rooms[e.room].spoken();
                        write!(story, " It took {giver} two trips to return the favor. They caught up at {place} {when}.").unwrap();
                        for line in e.said.iter().take(4) {
                            write!(story, " {} said, “{}”", name(line.who), line.text).unwrap();
                        }
                    } else if missed {
                        write!(story, " {giver} missed {taker} at first but returned the favor {when}.").unwrap();
                    } else {
                        write!(story, " {giver} returned the favor {when}.").unwrap();
                    }
                    if !found && let Some(line) = e.said.iter().find(|l| l.who == a.helper) {
                        write!(story, " {giver} said, “{}”", line.text).unwrap();
                    }
                    if a.relief > 0 {
                        write!(story, " {taker} had been worn thin and was glad of the hand.").unwrap();
                    }
                    let both = trust_delta.iter().all(|&v| v > 0);
                    if let Some((warmer, cooler)) = split {
                        write!(story, " {warmer} thinks the better of {cooler} for it. {cooler} has not come round so easily.").unwrap();
                    } else if both && argument.is_some() {
                        story.push_str(" Whatever was said before, the two are easier with each other now.");
                    } else if trust_delta.iter().all(|&v| v < 0) {
                        story.push_str(" It did not help: the two like each other less than before.");
                    } else if argument.is_some() {
                        story.push_str(" They are square on favors now, if not yet on the row.");
                    }
                    let headline = if found && argument.is_none() {
                        format!("{giver} went looking for {taker} twice")
                    } else if argument.is_none() {
                        format!("{giver} and {taker} settled up with mixed feelings")
                    } else if both {
                        format!("{giver} and {taker} regained trust after a row")
                    } else {
                        format!("{giver} and {taker} traded favors after a falling-out")
                    };
                    outcome = match (argument.is_some(), both, split) {
                        (false, _, _) if found => 5,
                        (false, _, _) => 1,
                        (_, true, _) => 2,
                        (_, _, Some(_)) => 3,
                        _ => 4,
                    };
                    let score = 8 * u64::from(argument.is_some())
                        + 4 * u64::from(both || split.is_some())
                        + 2 * u64::from(a.relief > 0)
                        + u64::from(missed);
                    ("Favors", score, headline, story)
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
                Payload::FamilyBirth { .. } | Payload::FamilyGrowth => {
                    // Two births in a week belong to different families.
                    outcome = root;
                    let headline = if e.kind == "first game" {
                        let adult = name(e.peer.unwrap());
                        if chain.iter().filter(|g| g.kind == "first game").count() > 1 {
                            format!("{adult} learned {who}’s game")
                        } else {
                            format!("{who}’s first game with {adult}")
                        }
                    } else if matches!(e.payload, Payload::FamilyBirth { .. }) {
                        format!("{who} was born at {}", d.rooms[e.room].name)
                    } else {
                        format!("{who} is ready for floor play")
                    };
                    let mut story = first.detail.clone();
                    for pair in chain.windows(2) {
                        let days = pair[1].time / 1440 - pair[0].time / 1440;
                        match days {
                            0 => story.push(' '),
                            1 => story.push_str(" The next day, "),
                            _ => write!(story, " {days} days later, ").unwrap(),
                        }
                        story.push_str(&pair[1].detail);
                    }
                    ("New residents", 10, headline, story)
                }
                Payload::FamilyMeal { child, .. } => (
                    "Household life", 8,
                    format!("{who} saved supper for {} while {} needed looking after", name(e.peer.unwrap()), name(*child)),
                    e.detail.clone(),
                ),
                Payload::BirthdayParty { celebrant, .. } => {
                    let guest = name(*celebrant);
                    let late = chain.iter().find(|e| e.kind == "belated");
                    if first.kind == "called off" && late.is_none() {
                        continue;
                    }
                    // A supper is a story for what happened at it: a present,
                    // a friend's doing, an empty chair. Otherwise it is a meal.
                    if chain.len() == 1
                        && first.actor == *celebrant
                        && !first.detail.contains("could not come")
                    {
                        continue;
                    }
                    let mut story = first.detail.clone();
                    // The friend who asked the others, when it was not the
                    // celebrant's own doing.
                    if first.kind == "held" && first.actor != *celebrant {
                        write!(story, " It was {} who had asked everyone.", name(first.actor))
                            .unwrap();
                    }
                    let headline = if let Some(Payload::Gift { giver, item, .. }) =
                        chain.get(1).map(|event| &event.payload)
                    {
                        let thing = d.items[*item].name.to_lowercase();
                        if let Some(housemate) = chain.iter().find(|e| e.kind == "remembered").and_then(|e| e.peer) {
                            write!(
                                story,
                                " Back home, {guest} showed {} the {thing} that {} had brought to the table.",
                                name(housemate), name(*giver)
                            )
                            .unwrap();
                            format!("{guest} brought a piece of the party home")
                        } else {
                            let gift = crate::errands::with_article(&thing);
                            write!(story, " {} gave {guest} {gift}.", name(*giver)).unwrap();
                            format!("{guest} got {gift} for their birthday")
                        }
                    } else if first.actor != *celebrant {
                        format!("{} put on a birthday supper for {guest}", name(first.actor))
                    } else {
                        format!("{guest}'s birthday supper")
                    };
                    if let Some(late) = late {
                        write!(story, " {}", late.detail).unwrap();
                        let friend = name(late.actor);
                        let title = if first.kind == "called off" {
                            format!("{friend} gave {guest} a second birthday")
                        } else {
                            format!("{friend} missed the party but remembered {guest}")
                        };
                        ("Birthday suppers", 5, title, story)
                    } else {
                        ("Birthday suppers", chain.len() as u64, headline, story)
                    }
                }
                Payload::Visit { moment, .. } => {
                    let (host, guest) = (name(first.actor), name(first.peer.unwrap()));
                    // The weightiest thing either told the other; a good
                    // turn done is pleasant talk, not news worth a story.
                    let carried = chain
                        .iter()
                        .skip(1)
                        .filter_map(|t| match &t.payload {
                            Payload::Tell { tale, believed, .. }
                                if !matches!(tale, Tale::Helped | Tale::Repaid) =>
                            {
                                Some((*tale, t.actor, *believed))
                            }
                            _ => None,
                        })
                        .max_by_key(|&(tale, teller, _)| (tale, Some(teller) == first.peer));
                    let returned = first.detail.contains("returned the welcome");
                    let (rank, headline) = match (moment, carried) {
                        (crate::VisitMoment::Lapsed { .. }, _) => {
                            outcome = 8;
                            (2, format!("{host} asked {guest} over, and the visit never came off"))
                        }
                        (_, Some((tale, teller, believed))) => {
                            outcome = 1 + tale as u64;
                            let what = match tale {
                                Tale::Quarrel => "a falling-out",
                                Tale::Amends => "a quarrel mended",
                                Tale::Friends => "a new friendship",
                                _ => "a keepsake given",
                            };
                            (
                                4 + tale as u64 + u64::from(!believed),
                                match (teller == first.actor, believed) {
                                    (false, true) => format!(
                                        "{guest} carried word of {what} across the water to {host}"
                                    ),
                                    (false, false) => format!(
                                        "{guest} carried word of {what} across the water, and {host} did not believe it"
                                    ),
                                    (true, true) => format!(
                                        "{guest} crossed the water and came home with word of {what}"
                                    ),
                                    (true, false) => format!(
                                        "{guest} crossed the water and would not believe {host}'s word of {what}"
                                    ),
                                },
                            )
                        }
                        // A welcome returned is told for what was said over it.
                        (_, None) if returned && !first.said.is_empty() => {
                            outcome = 7;
                            (3, format!("{host} returned {guest}'s welcome across the water"))
                        }
                        // A quarter hour's catching up is a visit, not a story.
                        _ => continue,
                    };
                    // The welcome itself, then the news as it was spoken.
                    let mut story = match first.detail.split_once(". ") {
                        Some((welcome, _)) if !first.said.is_empty() => format!("{welcome}."),
                        _ => first.detail.clone(),
                    };
                    // Each pair of lines is one telling, in the order told.
                    let tales: Vec<Tale> = chain
                        .iter()
                        .skip(1)
                        .filter_map(|t| match &t.payload {
                            Payload::Tell { tale, .. } => Some(*tale),
                            _ => None,
                        })
                        .collect();
                    let mut k = 0;
                    for (n, pair) in first.said.chunks(2).enumerate() {
                        let [line, reply] = pair else { break };
                        // With real news to tell, the small talk is left out.
                        if carried.is_some()
                            && matches!(tales.get(n), Some(Tale::Helped | Tale::Repaid))
                        {
                            continue;
                        }
                        k += 1;
                        let k = k - 1;
                        let town = &d.settlements[d.district(d.people[line.who].home)].name;
                        let teller = name(line.who);
                        if k == 0 {
                            write!(story, " {teller} had news from {town}.").unwrap();
                        } else {
                            write!(story, " {teller} had {town}'s news to give back.").unwrap();
                        }
                        write!(
                            story,
                            " {teller} said, “{}” {} answered, “{}”",
                            line.text,
                            name(reply.who),
                            reply.text
                        )
                        .unwrap();
                    }
                    ("Visits between settlements", rank, headline, story)
                }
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
                Payload::Care { item, ill } => {
                    let sick = name(*ill);
                    let dish = format!("a helping of {}", d.items[*item].name.to_lowercase());
                    // The cold this answers, when it was seen, says who it
                    // came from: sometimes the very neighbour at the door.
                    let from = match first.payload {
                        Payload::Illness { from, .. } => from,
                        _ => None,
                    };
                    let guilty = from == Some(e.actor);
                    let mut story = match from {
                        Some(_) if guilty => format!(
                            "{sick} woke with a cold, and it was {who} who had given it to them."
                        ),
                        Some(f) => format!("{sick} woke with the cold {} had been carrying.", name(f)),
                        None => format!("{sick} woke with a cold and stayed in."),
                    };
                    let housemate = d.people[*ill].home == d.people[e.actor].home;
                    let whose = if housemate { "outside their room" } else { "on the step" };
                    if guilty {
                        write!(story, " {who} left {dish} {whose} to make up for it.").unwrap();
                    } else if housemate {
                        write!(story, " {who}, who shares the house, left {dish} {whose} so {sick} need not get up to cook.").unwrap();
                    } else {
                        write!(story, " {who} came by with {dish} and left it {whose}, so {sick} need not go out for supper.").unwrap();
                    }
                    (
                        "A meal at the door",
                        6 + u64::from(guilty),
                        if guilty {
                            format!("{who} gave {sick} a cold, and then supper")
                        } else {
                            format!("{who} left a meal at {sick}'s door")
                        },
                        story,
                    )
                }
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
                    // A keepsake only handed on again is a present like any other.
                    if *receiver != finder {
                        continue;
                    }
                    let ago = |then: Minute| match day - then / 1440 {
                        0 => "that morning".to_string(),
                        1 => "the day before".to_string(),
                        n @ 2..=6 => format!(
                            "{} days before",
                            ["two", "three", "four", "five", "six"][n as usize - 2]
                        ),
                        7..=10 => "a week before".to_string(),
                        11..=17 => "a fortnight before".to_string(),
                        _ => "weeks before".to_string(),
                    };
                    let (finder_name, last_giver) = (name(finder), name(*giver));
                    let passed = if *earlier == finder {
                        format!("and made a present of it to {last_giver}")
                    } else {
                        format!(
                            "and gave it away. It went from hand to hand until {} gave it to {last_giver}",
                            name(*earlier)
                        )
                    };
                    let spot = &d.rooms[find.room].name;
                    (
                        "Keepsakes",
                        6,
                        format!("The {thing} came back to {finder_name}"),
                        format!(
                            "{finder_name} picked the {thing} up at {spot} {} {passed}. Then at {}, {last_giver} chose it as a present for {finder_name}, of all people: the one who had found it in the first place.",
                            ago(find.time),
                            d.rooms[e.room].name
                        ),
                    )
                }
                Payload::Stranded {
                    trust,
                    heeded,
                    ..
                } => (
                    "Stranded together",
                    3,
                    format!(
                        "The wind turned {who} and {} back at the quay",
                        name(e.peer.unwrap())
                    ),
                    {
                        let other = name(e.peer.unwrap());
                        let mut story = format!(
                            "{who} and {other} each came down to cross at {at}, and found the wind too strong for any boat. {}",
                            match heeded {
                                0 => "Nobody had warned either of them.",
                                1 => "Only one of them had heard the warning.",
                                _ => "Both had heard the warning and come down anyway.",
                            }
                        );
                        for (k, l) in e.said.iter().enumerate() {
                            write!(
                                story,
                                " {} {}, “{}”",
                                name(l.who),
                                if k == 0 { "said" } else { "answered" },
                                l.text
                            )
                            .unwrap();
                        }
                        write!(
                            story,
                            " They walked back up from the water together, {} better friends for it.",
                            if *trust >= 3 { "a good deal" } else { "a little" }
                        )
                        .unwrap();
                        story
                    },
                ),
                _ => continue,
            };
            let context = self.prior.get(&first.id);
            if !story.to_lowercase().contains(&needle)
                && !headline.to_lowercase().contains(&needle)
                && !context.into_iter().chain(chain.iter())
                    .any(|e| place(e).to_lowercase().contains(&needle))
            {
                continue;
            }
            let key = (day / 7, category, if follow.is_some() { root } else { outcome });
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
        // Small scenes: the fullest of each ending in its week.
        for (&root, chain) in &self.scenes {
            let Some((category, rank, outcome, headline, story)) = self.scene_story(sim, chain)
            else {
                continue;
            };
            if !story.to_lowercase().contains(&needle)
                && !headline.to_lowercase().contains(&needle)
                && !chain.iter().any(|e| place(e).to_lowercase().contains(&needle))
            {
                continue;
            }
            let e = chain.last().unwrap();
            let day = e.time / 1440;
            let key = (day / 7, category, if follow.is_some() { root } else { outcome });
            let entry = selected.entry(key).or_insert((0, 0, None));
            if (rank, e.id) > (entry.0, entry.1) {
                let events: Vec<&Event> = chain.iter().collect();
                let mut told = Told::of(d, e.id, day, category, headline, story, &events, &[]);
                told.opening = root;
                *entry = (rank, e.id, Some(told));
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
            // A grudge put down is the fuller story; then the longer build-up.
            let rank = 100 * u64::from(f.mend.is_some()) + f.before.len() as u64;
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
        // Keep the best candidate for each ending until we know what ran
        // the previous week. A search still returns every matching thread.
        let mut rows = Vec::new();
        let mut previous = BTreeMap::new();
        let mut candidates = selected.into_iter().peekable();
        while let Some(((week, category, ending), (rank, id, row))) = candidates.next() {
            let mut best = (ending, rank, id, row);
            if follow.is_none() && ending != 0 {
                let last = previous.get(&category);
                let score = |ending, rank, id| {
                    (last != Some(&(week, ending)), rank, id)
                };
                while let Some(((_, _, other), (r, i, candidate))) = candidates.next_if(
                    |((w, c, _), _)| (*w, *c) == (week, category)
                ) {
                    if score(other, r, i) > score(best.0, best.1, best.2) {
                        best = (other, r, i, candidate);
                    }
                }
                previous.insert(category, (week + 1, best.0));
            }
            rows.extend(best.3);
        }
        rows.sort_by_key(|r| r.last);
        rows.drain(..rows.len().saturating_sub(limit));
        // Hard weather is rare and island-wide: every spell is told, outside
        // the page limit, so it is not crowded out by a busy week.
        for g in self.spells.values() {
            let Some((last, story)) = self.storm_story(sim, g) else {
                continue;
            };
            let events: Vec<&Event> = [&g.forecast, &g.broke, &g.passed]
                .into_iter()
                .flatten()
                .chain(&g.aid)
                .collect();
            let near = events.iter().any(|e| place(e).to_lowercase().contains(&needle));
            if !near && !story.to_lowercase().contains(&needle) {
                continue;
            }
            let pairs: Vec<Id> = g.shelter.iter().flat_map(|&(a, b)| [a, b]).collect();
            let what = g.spell.name();
            let headline = match (&g.broke, &g.passed) {
                (None, _) => format!("A {what} is on its way"),
                (_, None) => format!("A {what} is over the island"),
                _ => match g.aid.last().and_then(|e| Some((e, e.peer?))) {
                    Some((e, j)) if e.kind == "aid_declined" => {
                        format!("After the {what}, {} turned down {}’s help", name(j), name(e.actor))
                    }
                    Some((e, j)) => format!("After the {what}, {} came to help {}", name(e.actor), name(j)),
                    None => format!("The island came through a {what}"),
                },
            };
            let day = last.time / 1440;
            let mut told = Told::of(d, last.id, day, "Storms", headline, story, &events, &pairs);
            told.opening = g.spell.starts;
            told.cited = g.cited.clone();
            told.cited
                .extend(g.named(g.shelter.len()).map(|i| g.shelter_ids[i]));
            for visit in &g.aid {
                told.cited.push(visit.id);
                told.cited.extend(visit.links.iter()
                    .filter(|c| c.why == Why::Talk)
                    .map(|c| c.event));
            }
            told.cited.sort_unstable();
            rows.push(told);
        }
        // A trip to a far place is told whole, like a storm: there are only
        // a few in a week, and each is its own account (`trek.rs`).
        rows.extend(sim.trek_told(&needle));
        // So is a corner somebody made over for somebody else (`nook.rs`).
        rows.extend(sim.nook_told(&needle));
        // And an armful of shopping that went down in the lane (`spill.rs`).
        rows.extend(sim.spill_told(&needle));
        // And a tail that came round into somebody (`sweep.rs`).
        rows.extend(sim.sweep_told(&needle));
        // And a launch that left somebody standing over the water (`gangway.rs`).
        rows.extend(sim.gangway_told(&needle));
        // And a basket of fish a gull got into, or that took the board (`landing.rs`).
        rows.extend(sim.basket_told(&needle));
        // And a slide on the lane in a frost (`ice.rs`).
        rows.extend(sim.ice_told(&needle));
        // And a blanket the wind would not leave alone (`picnic.rs`).
        rows.extend(sim.picnic_told(&needle));
        // And a bicycle that went from under somebody (`cycling.rs`).
        rows.extend(sim.cycling_told(&needle));
        // And what has changed between two who keep passing there (`passing.rs`).
        rows.extend(sim.pass_told(&needle));
        // So is a wish that came true (`wishes.rs`).
        rows.extend(sim.wish_told(&needle));
        // And what the tide came for on a strand (`tideline.rs`).
        rows.extend(sim.tideline_told(&needle));
        // And umbrellas the wind had a go at (`gust.rs`).
        rows.extend(sim.gust_told(&needle));
        // And loads that got away on a hill (`runaway.rs`).
        rows.extend(sim.runaway_told(&needle));
        // And gulls that went for somebody's dinner (`snatch.rs`).
        rows.extend(sim.snatch_told(&needle));
        // And a trouble the visitor pointed out to somebody (`pointing.rs`).
        rows.extend(sim.pointing_told(&needle));
        // And what was said of a thing with a name (`legends.rs`).
        rows.extend(sim.legend_told(&needle));
        // And a house breaker that went, with what was on it (`cords.rs`).
        rows.extend(sim.cord_told(&needle));
        // And each time somebody kept the old custom (`custom.rs`).
        rows.extend(sim.custom_told(&needle));
        // And somebody missed from the place they always are (`habits.rs`).
        rows.extend(sim.habit_told(&needle));
        // And a falling-out as it went from mouth to mouth (`word.rs`).
        rows.extend(self.word.told(sim, &needle, follow.is_some()));
        rows.sort_by_key(|r| r.last);
        rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(id: u64, kind: &str, payload: Payload) -> Event {
        Event {
            id,
            time: id * 1440,
            actor: 0,
            peer: Some(1),
            room: 0,
            kind: kind.into(),
            system: "social".into(),
            payload,
            detail: String::new(),
            parents: vec![],
            outcome: Outcome::Fine,
            links: vec![],
            said: vec![],
        }
    }

    #[test]
    fn a_refused_apology_belongs_only_to_its_own_quarrel() {
        let sim = Sim::new(4, VILLAGE);
        let mut stories = Stories::default();
        let row = event(1, "quarrel", Payload::Quarrel {
            over: Over::Words, blame: [0, 0], trust: 5,
        });
        let mut no = event(2, "declined", Payload::Failure);
        no.detail = "make amends".into();
        no.parents.push(row.id);
        let mut apology = event(3, "accepted", Payload::Exchange {
            intent: "make amends".into(), aid: None, trust_delta: [1, 1],
        });
        apology.actor = 1;
        apology.peer = Some(0);
        let mut peace = event(4, "amends", Payload::Amends {
            quarrel: row.id, days: 3, mediator: None,
        });
        peace.actor = 1;
        peace.peer = Some(0);
        peace.parents = vec![apology.id, row.id];
        for step in [&row, &no, &apology] {
            stories.observe(step);
        }
        assert!(stories.told(&sim, None, 10).is_empty());
        stories.observe(&peace);
        let told = stories.told(&sim, None, 10);
        assert_eq!(told.len(), 1);
        assert_eq!(told[0].cited, [1, 2, 3, 4]);
        assert!(told[0].headline.contains("false start"));

        let mut unrelated = Stories::default();
        no.parents = vec![99];
        for step in [&row, &no, &apology, &peace] {
            unrelated.observe(step);
        }
        assert!(unrelated.told(&sim, None, 10).is_empty());
    }

    #[test]
    fn a_birthday_story_needs_the_actual_outcome_of_that_invitation() {
        let sim = Sim::new(4, VILLAGE);
        let mut stories = Stories::default();
        let mut plan = event(1, "birthday plans", Payload::Meetup);
        plan.system = "meetup".into();
        stories.observe(&plan);
        let mut later = event(2, "met", Payload::Meetup);
        later.system = "meetup".into();
        stories.observe(&later);
        assert!(stories.told(&sim, None, 10).is_empty());
        let mut wait = event(3, "stood up", Payload::Meetup);
        wait.system = "meetup".into();
        wait.parents.push(plan.id);
        (wait.actor, wait.peer) = (1, Some(0));
        stories.observe(&wait);
        let missed = stories.told(&sim, None, 10);
        assert!(missed[0].headline.contains("spent a birthday outing waiting"));
        let mut second = event(4, "met", Payload::Meetup);
        second.system = "meetup".into();
        stories.observe(&second);
        let told = stories.told(&sim, None, 10);
        assert_eq!(told.len(), 1);
        assert_eq!(told[0].cited, [1, 3, 4]);
        assert!(told[0].headline.contains("second chance"));
    }

    #[test]
    fn a_second_chance_belongs_to_the_date_that_was_missed() {
        let sim = Sim::new(4, VILLAGE);
        let mut stories = Stories::default();
        for (id, kind, parent) in [
            (1, "invited", 0),
            (2, "mutual interest", 1),
            (3, "stood up", 2),
            (4, "said sorry", 3),
            (5, "first evening", 4),
        ] {
            let meeting = matches!(id, 3 | 4);
            let mut e = event(id, kind, if meeting { Payload::Meetup } else { Payload::Romance });
            e.system = if meeting { "meetup" } else { "romance" }.into();
            e.peer = Some(3);
            e.parents.push(parent);
            if id == 3 {
                (e.actor, e.peer) = (3, Some(0));
            }
            stories.observe(&e);
        }
        let rows = stories.told(&sim, None, 10);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].cited, [1, 2, 3, 4, 5]);
        assert!(rows[0].headline.contains("second chance"));
    }

    #[test]
    fn a_friend_can_pick_up_the_story_after_a_refusal() {
        let sim = Sim::new(4, VILLAGE);
        let mut stories = Stories::default();
        for (id, kind, actor, peer, parent) in [
            (1, "invited", 0, 3, 0),
            (2, "declined", 0, 3, 1),
            (3, "confided", 0, 2, 2),
            (4, "met", 2, 0, 1), // unrelated outing
            (5, "still friends", 3, 0, 1),
            (6, "stood up", 0, 2, 3),
            (7, "said sorry", 2, 0, 6),
            (8, "met", 2, 0, 7),
        ] {
            let romance = id < 4 || kind == "still friends";
            let mut e = event(id, kind, if romance { Payload::Romance } else { Payload::Meetup });
            e.system = if romance { "romance" } else { "meetup" }.into();
            (e.actor, e.peer) = (actor, Some(peer));
            e.parents.push(parent);
            stories.observe(&e);
        }
        let rows = stories.told(&sim, None, 10);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].cited, [1, 2, 3, 5, 6, 7, 8]);
        assert!(rows[0].involves(2));
        assert!(rows[0].headline.contains("made time"));
    }

    #[test]
    fn a_missed_meeting_grows_into_one_story() {
        let sim = Sim::new(4, VILLAGE);
        let scene = |id: u64, system: &str, kind: &str, actor: Id, peer: Id| {
            let mut e = event(id, kind, Payload::Meetup);
            e.system = system.into();
            (e.actor, e.peer) = (actor, Some(peer));
            e.detail = format!("{kind} #{id}.");
            e
        };
        let mut stories = Stories::default();
        let told = |s: &Stories| s.told(&sim, None, 10);
        // A meeting kept with nobody left waiting is no story.
        stories.observe(&scene(1, "meetup", "met", 0, 1));
        assert!(told(&stories).is_empty());
        // Resident 0 waits; resident 1 never comes.
        let mut wait = scene(2, "meetup", "stood up", 0, 1);
        wait.said.push(crate::dialogue::Line { who: 0, text: "I was here.".into() });
        stories.observe(&wait);
        let rows = told(&stories);
        assert_eq!(rows.len(), 1);
        assert!(rows[0].headline.contains("never came"), "{}", rows[0].headline);
        assert!(rows[0].story.contains("said, “I was here.”"), "{}", rows[0].story);
        // The apology and the meeting kept join it; an unrelated pair does not.
        stories.observe(&scene(3, "meetup", "said sorry", 1, 0));
        stories.observe(&scene(4, "meetup", "met", 2, 3));
        stories.observe(&scene(5, "meetup", "met", 1, 0));
        let rows = told(&stories);
        assert_eq!(rows.len(), 1);
        assert_eq!((rows[0].opening, rows[0].last), (2, 5));
        assert_eq!(rows[0].cited, [2, 3, 5]);
        assert!(rows[0].headline.contains("made it up"), "{}", rows[0].headline);
        assert!(rows[0].story.contains("The next day, said sorry #3."), "{}", rows[0].story);
    }

    #[test]
    fn a_feud_is_told_as_one_account_not_a_list() {
        let sim = Sim::new(4, VILLAGE);
        let mut stories = Stories::default();
        let line = |who: Id, text: &str| crate::dialogue::Line { who, text: text.into() };
        let standing = |shift| Payload::Standing { teller: 0, hearer: 0, about: 1, shift };
        for id in 1..=3 {
            let mut snub = event(id, "declined", Payload::Failure);
            snub.said = vec![line(0, "Can we talk?"), line(1, "Not now.")];
            stories.observe(&snub);
        }
        stories.observe(&event(4, "feud", standing(-20)));
        let rows = stories.told(&sim, None, 10);
        assert_eq!(rows.len(), 1);
        let story = &rows[0].story;
        assert!(story.contains("three times in four days"), "{story}");
        assert!(story.contains("The last time, at"), "{story}");
        assert!(story.contains("answered, “Not now.”"), "{story}");
        assert!(story.ends_with("The grudge still stands."), "{story}");
        assert!(!story.contains("On day"), "{story}");
        assert_eq!(rows[0].cited, [1, 3, 4]);
        let mut mend = event(9, "mend", standing(8));
        mend.said = vec![line(1, "Filthy weather."), line(0, "It is.")];
        stories.observe(&mend);
        let rows = stories.told(&sim, None, 10);
        assert_eq!(rows.len(), 1);
        let story = &rows[0].story;
        assert!(story.contains("It lasted five days."), "{story}");
        assert!(story.contains("said, “Filthy weather.”"), "{story}");
        assert!(story.ends_with("let the grudge go."), "{story}");
        assert_eq!(rows[0].cited, [1, 3, 4, 9]);
    }

    #[test]
    fn a_visit_is_a_story_only_for_the_news_it_carried() {
        let sim = Sim::new(4, VILLAGE);
        let mut stories = Stories::default();
        let line = |who: Id, text: &str| crate::dialogue::Line { who, text: text.into() };
        let mut welcome = event(3, "welcomed", Payload::Visit {
            venue: 0,
            moment: crate::VisitMoment::Welcomed { trust_delta: [1, 1] },
        });
        welcome.system = "visit".into();
        welcome.detail = "Host welcomed Guest at the Hall. They spent a quarter hour catching up.".into();
        stories.observe(&welcome);
        // Catching up is a visit, not a story.
        assert!(stories.told(&sim, None, 10).is_empty());
        let tell = |id: u64, tale: Tale, actor: Id, believed: bool| {
            let mut e = event(id, "told", Payload::Tell {
                tale,
                who: 2,
                other: 3,
                blame: None,
                origin: 1,
                hops: 1,
                confidence: 50,
                believed,
                garbled: false,
                moved: vec![],
            });
            e.time = welcome.time;
            (e.actor, e.peer) = (actor, Some(1 - actor));
            e.parents = vec![1, 3];
            e
        };
        // Nor is a good turn passed on.
        stories.observe(&tell(4, Tale::Helped, 0, true));
        assert!(stories.told(&sim, None, 10).is_empty());

        // The same welcome with a falling-out told and doubted.
        let mut stories = Stories::default();
        welcome.detail = "Host welcomed Guest at the Hall. Guest brought news.".into();
        welcome.said = vec![line(1, "Two and Three have fallen out."), line(0, "Have they.")];
        stories.observe(&welcome);
        stories.observe(&tell(4, Tale::Quarrel, 1, false));
        // Gossip in an ordinary chat names another exchange and stays out.
        let mut chat = tell(5, Tale::Quarrel, 1, true);
        chat.parents = vec![1, 2];
        stories.observe(&chat);
        let rows = stories.told(&sim, None, 10);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].cited, [3, 4]);
        assert!(rows[0].headline.contains("word of a falling-out"), "{}", rows[0].headline);
        assert!(rows[0].headline.contains("did not believe it"), "{}", rows[0].headline);
        assert!(!rows[0].story.contains("brought news."), "{}", rows[0].story);
        assert!(
            rows[0].story.contains("said, “Two and Three have fallen out.”")
                && rows[0].story.contains("answered, “Have they.”"),
            "{}",
            rows[0].story
        );
    }

    #[test]
    fn the_walk_back_ends_the_supper_story() {
        let sim = Sim::new(4, VILLAGE);
        let mut stories = Stories::default();
        let welcome = |id: u64, kind: &str, actor: Id| {
            let mut e = event(id, kind, Payload::Welcome { host: 0, guest: 1, venue: 0 });
            e.system = "welcome".into();
            (e.actor, e.peer) = (actor, Some(1 - actor));
            e.detail = format!("{kind} #{id}, who shared supper with them on day 1.");
            if id > 1 {
                e.parents = vec![1];
            }
            e
        };
        stories.observe(&welcome(1, "supper", 0));
        let rows = stories.told(&sim, None, 10);
        assert!(rows[0].headline.contains("round for supper"), "{}", rows[0].headline);
        stories.observe(&welcome(2, "nobody in", 1));
        let rows = stories.told(&sim, None, 10);
        assert!(rows[0].headline.contains("found nobody in"), "{}", rows[0].headline);
        stories.observe(&welcome(3, "checked in", 1));
        let rows = stories.told(&sim, None, 10);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].cited, [1, 2, 3]);
        assert!(rows[0].headline.contains("came back to look in"), "{}", rows[0].headline);
        assert!(
            rows[0].story.contains("checked in #3. It was the second try: the first time nobody had been in."),
            "{}",
            rows[0].story
        );
    }

    #[test]
    fn a_remark_follows_the_batch_even_when_the_cook_burns_another_dish() {
        let sim = Sim::new(4, VILLAGE);
        let mut stories = Stories::default();
        let item = Payload::Item { item: 0, container: None, quantity: 1, used: false };
        let mut burn = event(6, "pot caught", item.clone());
        burn.system = "kitchen".into();
        burn.actor = 2;
        burn.peer = None;
        burn.parents = vec![1];
        stories.observe(&burn);
        burn.id = 7;
        burn.peer = Some(3);
        burn.parents = vec![5];
        stories.observe(&burn);
        assert!(stories.told(&sim, None, 10).is_empty());

        let mut remark = event(9, "remarked on the pot", item);
        remark.system = "kitchen".into();
        remark.time = burn.time + 90;
        remark.actor = 4;
        remark.peer = Some(2);
        remark.parents = vec![8, 1];
        stories.observe(&remark);
        let rows = stories.told(&sim, None, 10);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].cited, [6, 9]);
        assert_eq!(rows[0].category, "From the kitchen");
    }

    #[test]
    fn a_supper_follows_the_present_home() {
        let sim = Sim::new(4, VILLAGE);
        let mut stories = Stories::default();
        let supper = Payload::BirthdayParty { celebrant: 1, venue: 0 };
        stories.observe(&event(1, "held", supper.clone()));
        let mut gift = event(2, "gift", Payload::Gift {
            giver: 0,
            receiver: 1,
            item: 0,
            found: None,
        });
        gift.parents.push(1);
        stories.observe(&gift);
        let mut home = event(3, "remembered", supper);
        home.actor = 1;
        home.peer = Some(2);
        home.parents.push(1);
        stories.observe(&home);
        let rows = stories.told(&sim, None, 10);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].opening, 1);
        assert_eq!(rows[0].cited, [1, 2, 3]);
        assert_eq!(rows[0].people, [0, 1, 2]);
        assert!(rows[0].headline.contains(&sim.state().data.people[1].name));
        assert!(rows[0].story.contains(&sim.state().data.people[2].name));
    }

    #[test]
    fn credit_a_recommendation_only_when_it_swung_the_decision() {
        let sim = Sim::new(4, VILLAGE);
        let bar = sim.state().data.hobby(0).mood * 2;
        let mut stories = Stories::default();
        // A clear win, two close calls decided by trust, and a new
        // pastime that stuck despite a bad last day.
        for (id, enjoyment, lift) in [(3, bar, 1), (4, bar - 1, 1), (8, bar - 1, 1), (9, bar, -1)] {
            let trial = Trial {
                source: 1,
                previous: 0,
                started: 0,
                last_day: Some(id),
                visits: 3,
                enjoyment,
                root: id,
                last: id - 1,
            };
            stories.observe(&event(id, "adopted", Payload::Pastime {
                trial,
                hobby: 1,
                trust: 4,
                lift,
            }));
        }
        let ids = |query| stories.told(&sim, query, 10).into_iter()
            .map(|row| row.last).collect::<Vec<_>>();
        assert_eq!(ids(None), [4, 9]);
        assert_eq!(ids(Some("")), [4, 8, 9]);
        assert_eq!(ids(Some("tipped the balance")), [4, 8]);
    }

    #[test]
    fn the_same_help_reads_differently_after_a_row() {
        let sim = Sim::new(4, VILLAGE);
        let mut row = event(1, "accepted", Payload::Exchange {
            intent: "disagree".into(),
            trust_delta: [-2, -2],
            aid: None,
        });
        for (who, text) in [(0, "Again?"), (1, "Every day.")] {
            row.said.push(dialogue::Line { who, text: text.into() });
        }
        for prior in [false, true] {
            let mut stories = Stories::default();
            if prior {
                stories.observe(&row);
            }
            for (id, helper) in [(2, 0), (3, 1)] {
                let mut offer = event(id, "accepted", Payload::Exchange {
                    intent: "offer help".into(),
                    trust_delta: [2, 2],
                    aid: Some(Aid {
                        helper,
                        recipient: 1 - helper,
                        repayment: id == 3,
                        origin: (id == 3).then_some(2),
                        strain_before: 0,
                        relief: 0,
                    }),
                });
                offer.actor = helper;
                offer.peer = Some(1 - helper);
                stories.observe(&offer);
            }
            let rows = stories.told(&sim, None, 10);
            assert_eq!(rows.len(), usize::from(prior));
            if prior {
                assert_eq!(rows[0].cited, [1, 2, 3]);
                assert!(rows[0].story.contains("“Every day.”"));
            }
        }
    }
}
