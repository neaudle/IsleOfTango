//! What conversations leave behind between people: quarrels that are not
//! forgotten, apologies that are or are not accepted, friendships, and news
//! that travels by word of mouth.
//!
//! Nothing here scripts an outcome. Every step is a seeded roll weighed by the
//! two residents' own temperaments (`social`, `duty`, `community`, `trust`) and
//! by what is already between them. News is private: each resident keeps what
//! they saw or were told, a retelling can turn the blame round, and a listener
//! who does not trust the teller may not believe it. Reputations are made of
//! those private beliefs, and they steer who talks to whom.
use super::*;

const DAY: Minute = 1440;
/// Tidings a resident keeps; news older than three weeks is let go.
const KEEP: usize = 10;
const STALE: Minute = 21 * DAY;
/// News is only worth passing on while it is fresh.
const HOT: Minute = 6 * DAY;
/// Trust lost by each side when they fall out, and gained when they make it up.
const FALL: i32 = 5;
const MEND: i32 = 8;
/// Trust each side needs, and acquaintances made, before they count as friends.
const FRIEND_TRUST: i32 = 10;
const FRIEND_MET: u32 = 8;
/// A favor unreturned this long starts to rankle.
const PATIENCE: Minute = 7 * DAY;
/// A second sharp exchange this soon after the first opens a rift.
const SHARP_WINDOW: Minute = 7 * DAY;
/// Quarrels can be retold second-hand, with a finite chain of retellings.
const QUARREL_HOPS: u8 = 2;

fn weight(t: Tale) -> u8 {
    match t {
        Tale::Quarrel => 6,
        Tale::Amends => 5,
        Tale::Friends => 4,
        Tale::Gift => 3,
        Tale::Repaid => 2,
        Tale::Helped => 1,
    }
}

fn pair(t: &Tiding) -> (Id, Id) {
    (t.who.min(t.other), t.who.max(t.other))
}

impl Sim {
    fn person(&self, i: Id) -> &Person {
        &self.s.data.people[i]
    }
    pub(super) fn name(&self, i: Id) -> String {
        self.person(i).name.clone()
    }

    /// Days a resident needs before they will make it up: a forgiving,
    /// community-minded person needs fewer, and anyone who feels wronged
    /// starts with two extra days. Without a mediator, the wait is at least
    /// two days.
    fn cooling(&self, x: Id, r: &Rift) -> Minute {
        let p = self.person(x);
        let reluctance = (75 - p.community).clamp(0, 75) as Minute;
        let base = 1 + if p.trust < 0 { 2 } else { 0 };
        let pride = if r.blame == x { 0 } else { 2 };
        let wait = (base + pride) * DAY + reluctance * DAY / 10;
        if r.mediator.is_some() {
            wait.saturating_sub(2 * DAY)
        } else {
            wait.max(2 * DAY)
        }
    }

    /// Whether `x` is now willing to make it up with `y`.
    pub(super) fn ready(&self, x: Id, y: Id) -> bool {
        self.get(x)
            .bonds
            .get(&y)
            .and_then(|b| b.rift)
            .is_some_and(|r| self.s.clock.now >= r.since + self.cooling(x, &r))
    }

    /// Whether the two count each other friends.
    pub(super) fn friends(&self, x: Id, y: Id) -> bool {
        self.get(x)
            .bonds
            .get(&y)
            .is_some_and(|b| b.friends.is_some())
    }

    /// Learn something, if it is news to the holder. Returns whether it was.
    fn learn(&mut self, x: Id, t: Tiding) -> bool {
        let now = self.s.clock.now;
        let a = self.edit(x);
        a.tidings.retain(|k| now < k.at + STALE);
        if a.tidings
            .iter()
            .any(|k| k.origin == t.origin && k.blame == t.blame)
        {
            return false;
        }
        if t.tale == Tale::Amends {
            // The quarrel is over; nobody keeps retelling it as open.
            a.tidings
                .retain(|k| !(k.tale == Tale::Quarrel && pair(k) == pair(&t)));
        }
        a.tidings.push(t);
        if a.tidings.len() > KEEP {
            let worst = (0..a.tidings.len())
                .min_by_key(|&k| (weight(a.tidings[k].tale), a.tidings[k].at))
                .unwrap();
            a.tidings.remove(worst);
        }
        true
    }

    /// The two it happened to know it, and a few who were in the room do.
    fn witnessed(&mut self, ps: [Id; 2], room: Id, t: Tiding, blames: [Option<Id>; 2]) {
        let now = self.s.clock.now;
        for (k, &x) in ps.iter().enumerate() {
            self.learn(
                x,
                Tiding {
                    from: x,
                    hops: 0,
                    confidence: 100,
                    told: 0,
                    blame: blames[k],
                    ..t
                },
            );
        }
        let seen: Vec<Id> = self.present[room]
            .iter()
            .copied()
            .filter(|w| !ps.contains(w) && draw(self.s.seed, *w, now + 71) % 100 < 35)
            .take(4)
            .collect();
        for w in seen {
            self.learn(
                w,
                Tiding {
                    from: w,
                    hops: 0,
                    confidence: 75,
                    told: 0,
                    blame: None,
                    ..t
                },
            );
        }
    }

    fn tiding(&self, tale: Tale, who: Id, other: Id, origin: u64) -> Tiding {
        Tiding {
            tale,
            who,
            other,
            blame: None,
            origin,
            at: self.s.clock.now,
            from: who,
            hops: 0,
            confidence: 100,
            told: 0,
        }
    }

    /// A gift or other warm act the two just shared is news.
    pub(super) fn spread_gift(&mut self, giver: Id, receiver: Id, gift: u64) {
        let room = self.get(giver).room;
        let t = self.tiding(Tale::Gift, giver, receiver, gift);
        self.witnessed([giver, receiver], room, t, [None, None]);
        self.befriend(giver, receiver, gift);
    }

    /// Everything a conversation leaves behind, after the exchange itself.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn affairs(
        &mut self,
        i: Id,
        j: Id,
        event: u64,
        intent: &str,
        helping: Option<(Id, Id, bool)>,
        feelings: [i32; 2],
        rifts: [Option<Rift>; 2],
    ) {
        let now = self.s.clock.now;
        let room = self.get(i).room;
        if let Some((helper, recipient, repaid)) = helping {
            let tale = if repaid { Tale::Repaid } else { Tale::Helped };
            let t = self.tiding(tale, helper, recipient, event);
            self.witnessed([helper, recipient], room, t, [None, None]);
        }
        let mut occasion = event;
        if intent == "make amends"
            && let [Some(ri), Some(rj)] = rifts
        {
            let days = (now - ri.since.min(rj.since)) / DAY;
            let mediator = ri.mediator.or(rj.mediator);
            let made = self.log(
                i,
                "social",
                "amends",
                Some(j),
                format!(
                    "{} and {} made it up after {days} days",
                    self.name(i),
                    self.name(j)
                ),
                Payload::Amends {
                    quarrel: ri.event,
                    days,
                    mediator,
                },
                vec![event, ri.event],
            );
            occasion = made;
            self.s.stats.amends += 1;
            for (x, y) in [(i, j), (j, i)] {
                let b = self.edit(x).bonds.get_mut(&y).unwrap();
                b.rift = None;
                b.amends_before_help = Some(made);
                b.trust = (b.trust + MEND).min(40);
                b.cause = made;
                let note = format!(
                    "made it up with {}, trust now {}",
                    self.name(y),
                    self.get(x).bonds[&y].trust
                );
                self.edit(x).emotion = 10;
                self.remember(x, made, note);
            }
            let t = self.tiding(Tale::Amends, i, j, made);
            self.witnessed([i, j], room, t, [None, None]);
        } else if let Some(over) = self.falling_out(i, j, intent, feelings, helping.is_some()) {
            self.quarrel(i, j, event, over);
        }
        // Resolve the argument before a gift can turn the pair into friends.
        if helping.is_none()
            && self.get(i).bonds[&j].rift.is_none()
            && (occasion != event || feelings.iter().any(|&f| f > 0))
        {
            self.maybe_gift(i, j, occasion);
        }
        self.befriend(i, j, occasion);
        self.gossip(i, j, event);
    }

    /// Whether this conversation ends in a falling-out, and over what.
    fn falling_out(
        &mut self,
        i: Id,
        j: Id,
        intent: &str,
        feelings: [i32; 2],
        helped: bool,
    ) -> Option<Over> {
        let now = self.s.clock.now;
        let (pi, pj) = (self.person(i), self.person(j));
        if helped || self.get(i).bonds[&j].rift.is_some() {
            return None;
        }
        let roll = (draw(self.s.seed, i, now + 41) % 100) as i32;
        let bond = &self.get(i).bonds[&j];
        let owed = &self.get(j).bonds[&i];
        // A favor left standing for a week makes the creditor sour. A patient,
        // community-minded creditor lets it lie much longer.
        if owed.owed > 0
            && owed.favor_event.is_some()
            && now >= owed.owed_at + PATIENCE
            && roll < 4 + (100 - pi.community).max(0) / 10
        {
            return Some(Over::Unpaid);
        }
        if matches!(intent, "disagree" | "complain") {
            let clash = pi.dislikes == pj.likes || pj.dislikes == pi.likes;
            let sour = bond.trust < 0 || owed.trust < 0;
            let angry = feelings[0] < 0 && feelings[1] < 0;
            let mild = (100 - (pi.community + pj.community) / 2).max(0) / 14;
            let heat = 1
                + mild / 2
                + if clash { 8 } else { 0 }
                + if sour { 5 } else { 0 }
                + if angry { 3 } else { 0 }
                - if bond.friends.is_some() { 6 } else { 0 };
            // A sharp word is easier to provoke than a rift. The pair must
            // trade two sharp words within a week, whoever starts the talk.
            if roll < (heat * 5).clamp(1, 75) {
                let prev = bond.sharp_at.max(owed.sharp_at);
                if prev.is_some_and(|p| now >= p && now - p <= SHARP_WINDOW) {
                    self.edit(i).bonds.get_mut(&j).unwrap().sharp_at = None;
                    self.edit(j).bonds.get_mut(&i).unwrap().sharp_at = None;
                    return Some(Over::Words);
                }
                self.edit(i).bonds.get_mut(&j).unwrap().sharp_at = Some(now);
            }
        }
        None
    }

    fn quarrel(&mut self, i: Id, j: Id, event: u64, over: Over) {
        let now = self.s.clock.now;
        let room = self.get(i).room;
        // Each side holds the other in the wrong unless they are conscientious
        // enough to see their own part. A creditor blames the debtor, who owns
        // the debt only if duty is strong.
        let blame_of = |sim: &Sim, x: Id, y: Id, at_fault: bool| {
            if sim.person(x).duty >= if at_fault { 45 } else { 65 } {
                x
            } else {
                y
            }
        };
        let (bi, bj) = match over {
            // i spoke sharply: j blames i; i blames j unless duty says otherwise.
            Over::Words => (blame_of(self, i, j, true), blame_of(self, j, i, false)),
            // i is the creditor, j the debtor.
            Over::Unpaid => (j, blame_of(self, j, i, true)),
        };
        let mut parents = vec![event];
        if over == Over::Unpaid {
            parents.extend(self.get(j).bonds[&i].favor_event);
        }
        let fell = self.log(
            i,
            "social",
            "quarrel",
            Some(j),
            format!(
                "{} and {} fell out ({})",
                self.name(i),
                self.name(j),
                if over == Over::Unpaid {
                    "an unreturned favor"
                } else {
                    "sharp words"
                }
            ),
            Payload::Quarrel {
                over,
                blame: [bi, bj],
                trust: FALL,
            },
            parents,
        );
        self.s.stats.quarrels += 1;
        for (x, y, blame) in [(i, j, bi), (j, i, bj)] {
            let b = self.edit(x).bonds.get_mut(&y).unwrap();
            b.amends_before_help = None;
            b.rift = Some(Rift {
                event: fell,
                since: now,
                blame,
                mediator: None,
            });
            b.trust = (b.trust - FALL).max(-40);
            b.cause = fell;
            // A friendship does not survive a quarrel it has not mended.
            b.friends = None;
            let note = format!(
                "fell out with {}, who I hold in the wrong: {}",
                self.name(y),
                self.name(blame)
            );
            self.edit(x).emotion = -6;
            self.remember(x, fell, note);
            self.s.stats.changes += 1;
        }
        let t = self.tiding(Tale::Quarrel, i, j, fell);
        self.witnessed([i, j], room, t, [Some(bi), Some(bj)]);
    }

    /// Two who trust each other and have often met come to count as friends.
    fn befriend(&mut self, i: Id, j: Id, cause: u64) {
        let ok = |sim: &Sim, x: Id, y: Id| {
            sim.get(x).bonds.get(&y).is_some_and(|b| {
                b.trust >= FRIEND_TRUST
                    && b.familiar >= FRIEND_MET
                    && b.rift.is_none()
                    && b.friends.is_none()
            })
        };
        if !(ok(self, i, j) && ok(self, j, i)) {
            return;
        }
        let trust = [self.get(i).bonds[&j].trust, self.get(j).bonds[&i].trust];
        let made = self.log(
            i,
            "social",
            "friends",
            Some(j),
            format!("{} and {} became friends", self.name(i), self.name(j)),
            Payload::Friends { trust },
            vec![cause],
        );
        self.s.stats.friendships += 1;
        for (x, y) in [(i, j), (j, i)] {
            self.edit(x).bonds.get_mut(&y).unwrap().friends = Some(made);
            let note = format!("{} is a friend now", self.name(y));
            self.remember(x, made, note);
        }
        let room = self.get(i).room;
        let t = self.tiding(Tale::Friends, i, j, made);
        self.witnessed([i, j], room, t, [None, None]);
    }

    /// In an accepted conversation each may pass on one piece of news the
    /// other has not heard, and a friend of both may urge a quarrel mended.
    fn gossip(&mut self, i: Id, j: Id, exchange: u64) {
        let now = self.s.clock.now;
        for (t, l) in [(i, j), (j, i)] {
            let chance = 3 + (self.person(t).social * 3 / 10).max(0) as u64;
            if draw(self.s.seed, t, now + 53) % 100 >= chance {
                continue;
            }
            if self.urge(t, l, exchange) {
                continue;
            }
            let known = |sim: &Sim, k: &Tiding| {
                sim.get(l)
                    .tidings
                    .iter()
                    .any(|m| m.origin == k.origin && m.blame == k.blame)
            };
            let Some(k) = self
                .get(t)
                .tidings
                .iter()
                .copied()
                .filter(|k| {
                    // Everyday help is hardly worth repeating.
                    let dull = matches!(k.tale, Tale::Helped | Tale::Repaid)
                        && draw(self.s.seed, t, now + 67) % 100 >= 40;
                    k.told < if k.hops == 0 { 3 } else { 1 }
                        // Only news of someone the listener knows is worth the telling.
                        && (self.get(l).bonds.contains_key(&k.who) || self.get(l).bonds.contains_key(&k.other))
                        && (k.tale != Tale::Quarrel || k.hops < QUARREL_HOPS)
                        && now < k.at + HOT
                        && k.who != l
                        && k.other != l
                        && !known(self, k)
                        && !dull
                })
                .max_by_key(|k| (weight(k.tale), k.at))
            else {
                continue;
            };
            // A retelling of a quarrel can turn the blame round.
            let garbled = k.tale == Tale::Quarrel
                && k.hops >= 1
                && k.blame.is_some()
                && draw(self.s.seed, t, now + 61) % 100 < 25;
            let blame = match (garbled, k.blame) {
                (true, Some(b)) => Some(if b == k.who { k.other } else { k.who }),
                (_, b) => b,
            };
            let trust = self.get(l).bonds.get(&t).map_or(0, |b| b.trust);
            let confidence = (k.confidence - 8 - 6 * k.hops as i32 + trust / 2).clamp(5, 95);
            // Somebody who trusts easily believes more of what they hear.
            let believed = confidence >= 35 - self.person(l).trust;
            let moved = if believed {
                self.sway(
                    l,
                    &Tiding {
                        blame,
                        confidence,
                        ..k
                    },
                )
            } else {
                vec![]
            };
            let told = self.log(
                t,
                "social",
                "told",
                Some(l),
                format!(
                    "{} told {} how {}",
                    self.name(t),
                    self.name(l),
                    self.say(&Tiding { blame, ..k })
                ),
                Payload::Tell {
                    tale: k.tale,
                    who: k.who,
                    other: k.other,
                    blame,
                    origin: k.origin,
                    hops: k.hops + 1,
                    confidence,
                    believed,
                    garbled,
                    moved: moved.clone(),
                },
                vec![k.origin, exchange],
            );
            self.s.stats.told += 1;
            for m in &mut self.edit(t).tidings {
                if m.origin == k.origin && m.blame == k.blame {
                    m.told += 1;
                }
            }
            let heard = Tiding {
                told: 0,
                from: t,
                hops: k.hops + 1,
                confidence,
                blame,
                ..k
            };
            let note = format!(
                "{} told me how {}{}",
                self.name(t),
                self.say(&heard),
                if believed {
                    ""
                } else {
                    "; I did not believe it"
                }
            );
            self.edit(l).cause = told;
            self.remember(l, told, note);
            if believed && self.learn(l, heard) {
                self.hear(l, &moved, told);
            }
        }
    }

    /// The sentence a tiding is, from the one it is about.
    pub fn say(&self, k: &Tiding) -> String {
        let (w, o) = (self.name(k.who), self.name(k.other));
        match k.tale {
            Tale::Helped => format!("{w} helped {o}"),
            Tale::Repaid => format!("{w} returned a favor to {o}"),
            Tale::Gift => format!("{w} gave {o} a keepsake"),
            Tale::Friends => format!("{w} and {o} became friends"),
            Tale::Amends => format!("{w} and {o} made it up"),
            Tale::Quarrel => match k.blame {
                Some(b) => format!(
                    "{w} and {o} fell out, and {} was in the wrong",
                    self.name(b)
                ),
                None => format!("{w} and {o} fell out"),
            },
        }
    }

    /// How far a believed tiding moves the listener's trust in the people in it.
    fn sway(&self, l: Id, k: &Tiding) -> Vec<(Id, i32)> {
        let strong = k.confidence >= 60;
        let mut shifts: Vec<(Id, i32)> = vec![];
        match k.tale {
            Tale::Quarrel => {
                if let Some(b) = k.blame {
                    let other = if b == k.who { k.other } else { k.who };
                    // Whoever counts the wronged party a friend takes their side.
                    let side = if self.friends(l, other) { 1 } else { 0 };
                    shifts.push((b, -(if strong { 3 } else { 2 }) - side));
                } else {
                    shifts.push((k.who, -1));
                    shifts.push((k.other, -1));
                }
            }
            Tale::Friends | Tale::Amends => {
                shifts.push((k.who, 1));
                shifts.push((k.other, 1));
            }
            _ => shifts.push((k.who, if strong { 2 } else { 1 })),
        }
        shifts.retain(|&(x, _)| x != l);
        shifts
    }

    fn hear(&mut self, l: Id, shifts: &[(Id, i32)], cause: u64) {
        for &(x, d) in shifts {
            let b = self.edit(l).bonds.entry(x).or_default();
            b.trust = (b.trust + d).clamp(-40, 40);
            b.cause = cause;
            self.s.stats.changes += 1;
        }
    }

    /// A friend of both, hearing one of a quarrel's two out, can urge them to
    /// put it down. It shortens how long they will hold out; nothing more.
    fn urge(&mut self, t: Id, l: Id, exchange: u64) -> bool {
        let Some(ours) = self.get(l).bonds.iter().find_map(|(&x, b)| {
            let r = b.rift?;
            (r.mediator.is_none() && x != t).then_some((x, r))
        }) else {
            return false;
        };
        let (x, r) = ours;
        let warm = |sim: &Sim, y: Id| sim.get(t).bonds.get(&y).is_some_and(|b| b.trust >= 8);
        if !(warm(self, l) && warm(self, x) && self.person(t).community >= 35) {
            return false;
        }
        // The peacemaker has to have heard of it, not merely be a friend.
        if !self
            .get(t)
            .tidings
            .iter()
            .any(|k| k.tale == Tale::Quarrel && pair(k) == (l.min(x), l.max(x)))
        {
            return false;
        }
        self.edit(l)
            .bonds
            .get_mut(&x)
            .unwrap()
            .rift
            .as_mut()
            .unwrap()
            .mediator = Some(t);
        let urged = self.log(
            t,
            "social",
            "urged",
            Some(l),
            format!(
                "{} urged {} to make it up with {}",
                self.name(t),
                self.name(l),
                self.name(x)
            ),
            Payload::Urged {
                with: x,
                quarrel: r.event,
            },
            vec![r.event, exchange],
        );
        let note = format!(
            "{} urged me to make it up with {}",
            self.name(t),
            self.name(x)
        );
        self.edit(l).cause = urged;
        self.remember(l, urged, note);
        true
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::controls::Arm;
    use std::sync::OnceLock;

    /// One ordinary month of the island, kept as the kernel wrote it.
    struct Month {
        events: Vec<Event>,
        /// For each quarrel, the most residents who ever held news of it.
        reach: BTreeMap<u64, usize>,
        agents: Vec<Agent>,
    }

    /// The month ends at the last step the kernel is read.
    const END: Minute = 240 * 180;
    /// Longer than the slowest unmediated cooling-off any resident can need.
    const OBSERVE: Minute = 11 * DAY;

    fn month() -> &'static Month {
        static BASELINE: OnceLock<Month> = OnceLock::new();
        static OLI_CAFE: OnceLock<Month> = OnceLock::new();
        static HOME_SLEEP: OnceLock<Month> = OnceLock::new();
        static NO_TOURISTS: OnceLock<Month> = OnceLock::new();
        // An original test and its controls can run in the same process.
        let month = match Arm::current() {
            Arm::Baseline => &BASELINE,
            Arm::OliCafe => &OLI_CAFE,
            Arm::HomeSleep => &HOME_SLEEP,
            Arm::NoTourists => &NO_TOURISTS,
        };
        month.get_or_init(|| {
            let mut sim = Sim::new(42, VILLAGE);
            let (mut events, mut reach, mut last) = (vec![], BTreeMap::<u64, usize>::new(), 0);
            // Read often enough that the bounded event ring never drops a minute
            // of the month: housework and object events make the stream larger.
            for step in 1..=240 {
                sim.advance(step * 180);
                events.extend(sim.s.events.iter().filter(|e| e.id > last).cloned());
                last = sim.s.stats.events;
                let mut holders: BTreeMap<u64, usize> = BTreeMap::new();
                for a in &sim.agents {
                    for t in a.tidings.iter().filter(|t| t.tale == Tale::Quarrel) {
                        *holders.entry(t.origin).or_default() += 1;
                    }
                }
                for (q, n) in holders {
                    let best = reach.entry(q).or_default();
                    *best = (*best).max(n);
                }
            }
            Month {
                events,
                reach,
                agents: sim.agents.clone(),
            }
        })
    }

    fn quarrels(m: &Month) -> Vec<&Event> {
        m.events
            .iter()
            .filter(|e| matches!(e.payload, Payload::Quarrel { .. }))
            .collect()
    }

    /// Criterion 1: temperament changes what people do. The chattiest quarter
    /// of the island passes on news far more often than the quietest, and
    /// those who hold out longest (low community) take longer to make it up.
    #[test]
    pub(crate) fn temperament_shapes_who_tells_and_who_forgives() {
        let m = month();
        let people = &Sim::new(42, VILLAGE).s.data.people.clone();
        let mut order: Vec<Id> = (0..VILLAGE).collect();
        order.sort_by_key(|&i| (people[i].social, i));
        let quarter = VILLAGE / 4;
        let told = |ids: &[Id]| {
            m.events
                .iter()
                .filter(|e| matches!(e.payload, Payload::Tell { .. }) && ids.contains(&e.actor))
                .count()
        };
        let (quiet, chatty) = (told(&order[..quarter]), told(&order[VILLAGE - quarter..]));
        eprintln!("quietest quarter told {quiet}, chattiest {chatty}");
        assert!(chatty * 2 > quiet * 3, "{chatty} vs {quiet}");

        // Count every quarrel the pair had to settle themselves. One that was
        // never made up held out at least until the month ended, so it counts
        // at that length instead of silently leaving the slower group: only
        // counting finished amends hid the pairs that held out longest. Only
        // quarrels with time left for even the slowest cooling-off are used.
        let mut calm = vec![];
        let mut stubborn = vec![];
        let (mut calm_open, mut stubborn_open) = (0, 0);
        for q in quarrels(m).into_iter().filter(|q| q.time + OBSERVE <= END) {
            let amends = m.events.iter().find_map(|e| match e.payload {
                Payload::Amends {
                    quarrel,
                    days,
                    mediator,
                } if quarrel == q.id => Some((days, mediator)),
                _ => None,
            });
            let days = match amends {
                Some((_, Some(_))) => continue,
                Some((days, None)) => days,
                None => (END - q.time) / DAY,
            };
            let c = (people[q.actor].community + people[q.peer.unwrap()].community) / 2;
            if c >= 65 {
                calm.push(days);
                calm_open += usize::from(amends.is_none());
            } else if c < 55 {
                stubborn.push(days);
                stubborn_open += usize::from(amends.is_none());
            }
        }
        let mean = |v: &[u64]| v.iter().sum::<u64>() as f64 / v.len().max(1) as f64;
        eprintln!(
            "days held out: community-minded {:.1} (n={}, {calm_open} still open), \
             others {:.1} (n={}, {stubborn_open} still open)",
            mean(&calm),
            calm.len(),
            mean(&stubborn),
            stubborn.len()
        );
        assert!(
            calm.len() >= 3 && stubborn.len() >= 3,
            "{calm:?} vs {stubborn:?}"
        );
        assert!(mean(&calm) < mean(&stubborn), "{calm:?} vs {stubborn:?}");
    }

    /// Criteria 2 and 4: a quarrel is remembered. Until one of the two is
    /// ready to make it up, nothing passes between them that the exchange
    /// would normally carry, and when it is made up the trust is higher than
    /// the quarrel left it.
    #[test]
    pub(crate) fn a_quarrel_keeps_two_apart_until_it_is_made_up() {
        let m = month();
        let mut checked = 0;
        for q in quarrels(m) {
            let (a, b) = (q.actor, q.peer.unwrap());
            let amends = m
                .events
                .iter()
                .find(|e| matches!(e.payload, Payload::Amends { quarrel, .. } if quarrel == q.id));
            let end = amends.map_or(Minute::MAX, |e| e.time);
            for e in m.events.iter().filter(|e| e.time > q.time && e.time < end) {
                if let Payload::Exchange { .. } = e.payload {
                    let pair =
                        (e.actor == a && e.peer == Some(b)) || (e.actor == b && e.peer == Some(a));
                    assert!(!pair, "{a} and {b} spoke again before making it up: {e:?}");
                }
            }
            if let Some(e) = amends {
                let Payload::Amends { days, mediator, .. } = e.payload else {
                    unreachable!()
                };
                assert!(days >= if mediator.is_some() { 0 } else { 2 });
                assert_eq!(days, (e.time - q.time) / DAY);
                assert!(e.parents.contains(&q.id), "amends cite their quarrel");
                checked += 1;
            }
        }
        assert!(checked >= 10, "{checked} quarrels were made up");
    }

    #[test]
    fn ordinary_amends_lead_to_later_help() {
        let m = month();
        let sim = Sim::new(42, VILLAGE);
        let mut repaired = std::collections::BTreeSet::new();
        let mut unresolved = None;
        for q in quarrels(m) {
            let a = q.actor;
            let b = q.peer.unwrap();
            let same_pair = |e: &Event| {
                (e.actor == a && e.peer == Some(b)) || (e.actor == b && e.peer == Some(a))
            };
            let mut later = m.events.iter().filter(|e| e.id > q.id && same_pair(e));
            let Some(amends) = later
                .find(|e| matches!(e.payload, Payload::Amends { quarrel, .. } if quarrel == q.id))
            else {
                if m.agents[a]
                    .bonds
                    .get(&b)
                    .and_then(|bond| bond.rift)
                    .is_some_and(|rift| rift.event == q.id)
                {
                    assert!(!m.events.iter().any(|e| e.time > q.time
                        && same_pair(e)
                        && matches!(e.payload, Payload::Exchange { .. })));
                    unresolved = Some((a, b));
                }
                continue;
            };
            if let Some(help) = later.find(|e| {
                e.time > amends.time
                    && e.parents.contains(&amends.id)
                    && matches!(e.payload, Payload::Exchange { aid: Some(_), .. })
            }) {
                let before = m.events.iter().rev().find(|e| {
                    e.id < q.id && same_pair(e) && matches!(e.payload, Payload::Exchange { .. })
                });
                eprintln!(
                    "{} and {}: prior exchange {:?}, quarrel {}, amends {}, later help {} at {}",
                    sim.name(a),
                    sim.name(b),
                    before.map(|e| e.id),
                    q.id,
                    amends.id,
                    help.id,
                    sim.s.data.rooms[help.room].name
                );
                repaired.insert((a.min(b), a.max(b)));
            }
        }
        assert!(
            repaired.len() >= 2,
            "found {} repaired pairs",
            repaired.len()
        );
        let (a, b) = unresolved.expect("an unresolved comparison pair");
        eprintln!(
            "{} and {} still have an open rift",
            sim.name(a),
            sim.name(b)
        );
    }

    /// Criterion 3: news spreads by word of mouth, reaches some people
    /// second-hand, and does not reach everybody.
    #[test]
    fn news_spreads_by_mouth_without_everyone_knowing() {
        let m = month();
        let qs = quarrels(m);
        let told: Vec<&Event> = m
            .events
            .iter()
            .filter(|e| matches!(e.payload, Payload::Tell { .. }))
            .collect();
        let second_hand = told
            .iter()
            .filter(|e| matches!(e.payload, Payload::Tell { hops, .. } if hops >= 2))
            .count();
        let garbled = told
            .iter()
            .filter(|e| matches!(e.payload, Payload::Tell { garbled: true, .. }))
            .count();
        let doubted = told
            .iter()
            .filter(|e| {
                matches!(
                    e.payload,
                    Payload::Tell {
                        believed: false,
                        ..
                    }
                )
            })
            .count();
        let mut reached: Vec<usize> = qs
            .iter()
            .map(|q| m.reach.get(&q.id).copied().unwrap_or(0))
            .collect();
        reached.sort();
        let median = reached[reached.len() / 2];
        eprintln!(
            "{} quarrels; holders median {median}, max {}; {} tellings, {second_hand} second-hand or later, {garbled} turned round, {doubted} doubted",
            qs.len(),
            reached.last().unwrap(),
            told.len()
        );
        assert!(second_hand > 0 && garbled > 0 && doubted > 0);
        assert!(
            *reached.last().unwrap() >= 8,
            "some quarrel became talk of the place"
        );
        assert!(
            *reached.last().unwrap() < VILLAGE * 3 / 5,
            "but nobody's quarrel is known to nearly all"
        );
        assert!(median < VILLAGE / 5, "most stay with a few");
        // Every telling cites the event the news began as, and is told to someone it is news to.
        for e in told {
            let Payload::Tell {
                origin, who, other, ..
            } = e.payload
            else {
                unreachable!()
            };
            assert!(e.parents.contains(&origin));
            assert!(e.peer != Some(who) && e.peer != Some(other));
        }
    }

    /// Criterion 5: friendships form across the weeks, between people who
    /// have met often, and a quarrel unmakes one until it is mended.
    #[test]
    fn friendships_form_across_the_month() {
        let m = month();
        let thirds: Vec<usize> = (0..3)
            .map(|k| {
                m.events
                    .iter()
                    .filter(|e| {
                        matches!(e.payload, Payload::Friends { .. }) && e.time / 1440 / 10 == k
                    })
                    .count()
            })
            .collect();
        eprintln!("friendships formed per ten days: {thirds:?}");
        assert!(thirds.iter().all(|&n| n > 0));
        let mut mutual = 0;
        for (i, a) in m.agents.iter().enumerate() {
            for (&j, b) in &a.bonds {
                if b.friends.is_some() {
                    assert!(
                        m.agents[j].bonds[&i].friends == b.friends,
                        "friendship is mutual"
                    );
                    assert!(b.rift.is_none(), "a quarrel unmakes the friendship");
                    assert!(b.friends == Some(0) || b.familiar >= FRIEND_MET);
                    mutual += 1;
                }
            }
        }
        assert!(mutual >= 20);
    }

    /// Criterion 6: in an ordinary month several developments are connected by
    /// cause: a quarrel, the telling of it, someone urging peace, and its end.
    #[test]
    fn a_month_has_connected_social_developments() {
        let m = month();
        let (mut full, mut urged) = (0, 0);
        for q in quarrels(m) {
            let told = m
                .events
                .iter()
                .any(|e| matches!(e.payload, Payload::Tell { origin, .. } if origin == q.id));
            let mended = m
                .events
                .iter()
                .any(|e| matches!(e.payload, Payload::Amends { quarrel, .. } if quarrel == q.id));
            let urge = m
                .events
                .iter()
                .any(|e| matches!(e.payload, Payload::Urged { quarrel, .. } if quarrel == q.id));
            full += (told && mended) as usize;
            urged += urge as usize;
        }
        eprintln!("{full} quarrels were talked about and then made up, {urged} had a peacemaker");
        assert!(full >= 5);
        assert!(urged >= 1);
    }

    /// Criterion 2: what happened between two people changes who one of them
    /// seeks out. With two equal acquaintances in the room, a quarrel not yet
    /// put down removes one from the choice, readiness to make it up brings
    /// them back first, and a friend is picked over a stranger.
    #[test]
    fn past_dealings_decide_who_is_sought_out() {
        let mut sim = Sim::new(42, VILLAGE);
        let room = sim.s.data.people[0].home;
        for i in [0, 1, 2] {
            let old = sim.get(i).room;
            sim.present[old].remove(&i);
            sim.present[room].insert(i);
            let end = sim.get(i).end;
            sim.s.clock.queue.remove(&(end, i));
            let a = sim.edit(i);
            a.room = room;
            a.act = Rest;
            a.start = 100;
            a.end = 300;
            a.last_chat = 0;
            sim.s.clock.queue.insert((300, i));
            for j in [0, 1, 2] {
                if j != i {
                    let b = sim.edit(i).bonds.entry(j).or_default();
                    b.trust = 3;
                    b.friends = None;
                    b.rift = None;
                    b.owed = 0;
                }
            }
        }
        let picks = |sim: &mut Sim| {
            let (mut one, mut two) = (0, 0);
            for now in 200..290 {
                sim.s.clock.now = now;
                match sim.contact(0) {
                    Some((1, _)) => one += 1,
                    Some((2, _)) => two += 1,
                    _ => {}
                }
            }
            (one, two)
        };
        let (one, two) = picks(&mut sim);
        eprintln!("equals: {one} for #1, {two} for #2");
        assert!(one > 10 && two > 10, "an even choice at first");
        let fresh = Rift {
            event: 1,
            since: 200,
            blame: 1,
            mediator: None,
        };
        sim.edit(0).bonds.get_mut(&1).unwrap().rift = Some(fresh);
        let (one, two) = picks(&mut sim);
        eprintln!("fallen out, not ready: {one} for #1, {two} for #2");
        assert_eq!(
            one, 0,
            "nobody seeks out someone they have just fallen out with"
        );
        assert!(two > 40);
        sim.edit(0).bonds.get_mut(&1).unwrap().rift = Some(Rift { since: 0, ..fresh });
        sim.s.clock.now = 200 + 9 * DAY;
        sim.edit(0).bonds.get_mut(&1).unwrap().rift = Some(Rift { since: 0, ..fresh });
        // Time moves on, so move the residents' own windows with it.
        for i in [0, 1, 2] {
            let end = sim.get(i).end;
            sim.s.clock.queue.remove(&(end, i));
            let a = sim.edit(i);
            a.start = 100 + 9 * DAY;
            a.end = 300 + 9 * DAY;
            sim.s.clock.queue.insert((300 + 9 * DAY, i));
        }
        let ready = (200..290)
            .filter(|n| {
                sim.s.clock.now = n + 9 * DAY;
                matches!(sim.contact(0), Some((1, _)))
            })
            .count();
        eprintln!("ready to make it up: {ready} for #1");
        assert!(sim.ready(0, 1));
        assert!(
            ready > 60,
            "someone ready to apologize looks for them first"
        );
        sim.edit(0).bonds.get_mut(&1).unwrap().rift = None;
        sim.s.clock.now = 200;
        for i in [0, 1, 2] {
            let end = sim.get(i).end;
            sim.s.clock.queue.remove(&(end, i));
            let a = sim.edit(i);
            a.start = 100;
            a.end = 300;
            sim.s.clock.queue.insert((300, i));
        }
        sim.edit(0).bonds.get_mut(&1).unwrap().friends = Some(0);
        let (one, two) = picks(&mut sim);
        eprintln!("friend: {one} for #1, {two} for #2");
        assert!(one > two);
    }

    /// One sharp word is remembered but opens nothing; a second within a week
    /// can open a rift, and one eight or more days later cannot.
    #[test]
    fn one_sharp_word_does_not_open_a_rift() {
        let mut sim = Sim::new(42, VILLAGE);
        for (x, y) in [(0, 1), (1, 0)] {
            sim.edit(x).bonds.insert(y, Bond::default());
        }
        let first = 1000;
        let sharp = |sim: &mut Sim, at: Minute, prev: Option<Minute>| {
            sim.s.clock.now = at;
            sim.edit(0).bonds.get_mut(&1).unwrap().sharp_at = prev;
            let over = sim.falling_out(0, 1, "disagree", [0, 0], false);
            (over, sim.get(0).bonds[&1].sharp_at)
        };
        // One disagreement: no rift, but the day is noted.
        let at = (first..first + 5000)
            .find(|&n| matches!(sharp(&mut sim, n, None), (None, Some(_))))
            .expect("some minute makes a sharp word");
        assert_eq!(sharp(&mut sim, at, None), (None, Some(at)));
        // A second within 7 days can open one.
        let within =
            (at + 1..=at + 7 * DAY).any(|n| sharp(&mut sim, n, Some(at)).0 == Some(Over::Words));
        assert!(within, "a second sharp word within a week can open a rift");
        // A second 8 or more days later never does.
        for n in at + 8 * DAY..at + 8 * DAY + 4000 {
            assert_eq!(sharp(&mut sim, n, Some(at)).0, None, "minute {n}");
        }
        // The note survives a save and restore, on a fresh world.
        let mut fresh = Sim::new(42, VILLAGE);
        fresh.edit(0).bonds.insert(1, Bond::default());
        fresh.edit(0).bonds.get_mut(&1).unwrap().sharp_at = Some(777);
        let (state, agents) = fresh.snapshot();
        let back = Sim::restore(state, agents).unwrap();
        assert_eq!(back.get(0).bonds[&1].sharp_at, Some(777));
    }

    /// Criterion 8: the private social state survives save and resume exactly.
    #[test]
    fn social_state_survives_save_and_resume() {
        let mut whole = Sim::new(7, VILLAGE);
        whole.advance(12 * 1440);
        assert!(whole.agents.iter().any(|a| !a.tidings.is_empty()));
        assert!(
            whole
                .agents
                .iter()
                .any(|a| a.bonds.values().any(|b| b.rift.is_some()))
        );
        let (state, agents) = whole.snapshot();
        let mut resumed = Sim::restore(state, agents).unwrap();
        whole.advance(20 * 1440);
        resumed.advance(20 * 1440);
        let a = format!("{:?}", whole.save_view());
        let b = format!("{:?}", resumed.save_view());
        assert!(a == b, "a resumed month diverged from the unbroken one");
        assert!(whole.s.stats.quarrels > 0 && whole.s.stats.told > 0);
    }
}
