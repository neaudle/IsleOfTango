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
pub(super) const SHARP_WINDOW: Minute = 7 * DAY;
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

/// The version actually told, including any shift of blame in transit.
pub(super) struct SpokenNews {
    pub tale: Tale,
    pub who: Id,
    pub other: Id,
    pub blame: Option<Id>,
    pub believed: bool,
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
                b.amends_before_help = helping.is_none().then_some(made);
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
        } else if intent != "belated birthday"
            && let Some(over) = self.falling_out(i, j, intent, feelings, helping.is_some())
        {
            self.quarrel(i, j, event, over);
        }
        // Resolve the argument before a gift can turn the pair into friends.
        // The friend brings their own present in the birthday exchange.
        if helping.is_none() && intent != "belated birthday"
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
                    return Some(Over::Words);
                }
                let speaker = self.edit(i).bonds.get_mut(&j).unwrap();
                speaker.sharp_at = Some(now);
                speaker.sharp_remark = None;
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
            b.sharp_at = None;
            b.sharp_remark = None;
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
    pub(super) fn befriend(&mut self, i: Id, j: Id, cause: u64) {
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
        // People who share a home grow close as a matter of course: it
        // counts between them, but it is not news and nobody retells it.
        if self.s.data.people[i].home == self.s.data.people[j].home {
            for (x, y) in [(i, j), (j, i)] {
                self.edit(x).bonds.get_mut(&y).unwrap().friends = Some(0);
            }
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
            // The first telling can change what the second has to tell, so
            // each is chosen only when its turn comes.
            let Some((k, blame)) = self.news_for(t, l, false) else {
                continue;
            };
            self.pass_on(t, l, k, blame, exchange);
        }
    }

    /// The piece of news `t` would pass on to `l` just now, and whom this
    /// telling of it blames. A guest from another settlement (`far`) leads
    /// with what happened to themselves and need not keep to people the
    /// listener knows.
    pub(super) fn news_for(&self, t: Id, l: Id, far: bool) -> Option<(Tiding, Option<Id>)> {
        let now = self.s.clock.now;
        let known = |sim: &Sim, k: &Tiding| {
            sim.get(l)
                .tidings
                .iter()
                .any(|m| m.origin == k.origin && m.blame == k.blame)
        };
        let own = |k: &Tiding| far && (k.who == t || k.other == t);
        let k = self
            .get(t)
            .tidings
            .iter()
            .copied()
            .filter(|k| {
                // Everyday help is hardly worth repeating.
                let dull = matches!(k.tale, Tale::Helped | Tale::Repaid)
                    && if far {
                        !own(k)
                    } else {
                        draw(self.s.seed, t, now + 67) % 100 >= 40
                    };
                k.told < if k.hops == 0 { 3 } else { 1 }
                    // Only news of someone the listener knows is worth the telling.
                    && (far
                        || self.get(l).bonds.contains_key(&k.who)
                        || self.get(l).bonds.contains_key(&k.other))
                    && (k.tale != Tale::Quarrel || k.hops < QUARREL_HOPS)
                    && now < k.at + HOT
                    && k.who != l
                    && k.other != l
                    && !known(self, k)
                    && !dull
            })
            .max_by_key(|k| (weight(k.tale) + 2 * u8::from(own(k)), k.at))?;
        // A retelling of a quarrel can turn the blame round.
        let garbled = k.tale == Tale::Quarrel
            && k.hops >= 1
            && k.blame.is_some()
            && draw(self.s.seed, t, now + 61) % 100 < 25;
        let blame = match (garbled, k.blame) {
            (true, Some(b)) => Some(if b == k.who { k.other } else { k.who }),
            (_, b) => b,
        };
        Some((k, blame))
    }

    /// How sure `l` would be of `k` on hearing it from `t`, and whether they
    /// would believe it. Somebody who trusts easily believes more.
    pub(super) fn credit(&self, t: Id, l: Id, k: &Tiding) -> (i32, bool) {
        let trust = self.get(l).bonds.get(&t).map_or(0, |b| b.trust);
        let confidence = (k.confidence - 8 - 6 * k.hops as i32 + trust / 2).clamp(5, 95);
        (confidence, confidence >= 35 - self.person(l).trust)
    }

    /// `t` tells `l` the news `k`, holding `blame` in the wrong. The telling
    /// is logged; a listener who believes it learns it and thinks differently
    /// of the people in it.
    pub(super) fn pass_on(&mut self, t: Id, l: Id, k: Tiding, blame: Option<Id>, exchange: u64) {
        {
            let garbled = blame != k.blame;
            let (confidence, believed) = self.credit(t, l, &k);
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

    /// The same news as `t` would say it aloud, in the first person when it
    /// is their own, and what `l` says back.
    pub(super) fn say_aloud(&self, t: Id, l: Id, k: SpokenNews) -> [String; 2] {
        let spoken_name = |i: Id| {
            let n = &self.person(i).name;
            let given = n.split(' ').next().unwrap_or(n);
            if self.s.data.people.iter().any(|p| {
                p.name != *n && p.name.split(' ').next() == Some(given)
            }) {
                n.clone()
            } else {
                given.to_string()
            }
        };
        let (w, o) = (spoken_name(k.who), spoken_name(k.other));
        // The other one in the teller's own news, if it is theirs.
        let with = if k.who == t {
            Some(&o)
        } else if k.other == t {
            Some(&w)
        } else {
            None
        };
        let salt = draw(self.s.seed, l, self.s.clock.now + 7741 + t as u64) as usize;
        let pick = |xs: &[&str]| xs[salt % xs.len()].to_string();
        let gave = k.who == t;
        let line = match (k.tale, with) {
            (Tale::Quarrel, Some(x)) => match k.blame {
                Some(b) if b == t => format!("{x} and I have fallen out. My doing, mostly."),
                Some(_) => format!("{x} and I have fallen out, and I'm not the one who owes the apology."),
                None => format!("{x} and I have fallen out. I couldn't tell you who started it."),
            },
            (Tale::Quarrel, None) => match k.blame {
                Some(b) => format!(
                    "{w} and {o} have fallen out. {} was in the wrong, by all accounts.",
                    spoken_name(b)
                ),
                None => format!("{w} and {o} have fallen out. Nobody can say who started it."),
            },
            (Tale::Amends, Some(x)) => format!("{x} and I are speaking again. It took long enough."),
            (Tale::Amends, None) => format!("{w} and {o} have made it up at last."),
            (Tale::Friends, Some(x)) => format!("I've made a friend of {x}. Didn't see that coming."),
            (Tale::Friends, None) => format!("{w} and {o} are thick as thieves these days."),
            (Tale::Gift, Some(x)) if gave => format!("I found a keepsake and gave it to {x}."),
            (Tale::Gift, Some(x)) => format!("{x} gave me a keepsake, out of nowhere."),
            (Tale::Gift, None) => format!("{w} gave {o} a keepsake. I wonder where {o} will keep it."),
            (Tale::Helped, Some(x)) if gave => format!("{x} was run ragged, so I lent a hand."),
            (Tale::Helped, Some(x)) => format!("I was run ragged, and {x} stepped in without being asked twice."),
            (Tale::Helped, None) => format!("{w} went out of the way to help {o}."),
            (Tale::Repaid, Some(x)) if gave => format!("I owed {x} a favor, and I've paid it back."),
            (Tale::Repaid, Some(x)) => match (salt / 2) % 4 {
                0 => format!("{x} paid me back a favor I'd half forgotten."),
                1 => format!("I gave {x} a hand once. This time it was the other way round."),
                2 => format!("{x} and I are square now. I got that favor back."),
                _ => format!("I did {x} a good turn once. I've had one back now."),
            },
            (Tale::Repaid, None) => format!("{w} paid {o} back a favor."),
        };
        let reply = if !k.believed {
            match with {
                Some(x) => format!("Is that so. I'd want to hear {x}'s side of it."),
                None => format!("I'll believe that when I hear it from {w}."),
            }
        } else {
            match (k.tale, with.is_some()) {
                (Tale::Quarrel, true) if k.blame == Some(t) => pick(&[
                    "Have you said that to them? It might help.",
                    "That can't have been easy to admit.",
                ]),
                (Tale::Quarrel, true) => pick(&[
                    "That's a shame. Give it a week before you decide anything.",
                    "I'm sorry to hear it. These things mend, mostly.",
                    "Well. You'd not say so without cause.",
                ]),
                (Tale::Quarrel, false) => pick(&[
                    "That'll be all over the island by Sunday.",
                    "I wouldn't want to be caught between those two.",
                    "I'd not have guessed it. I'll mind what I say.",
                ]),
                (Tale::Amends, _) => pick(&[
                    "Good. Life's too short on a rock this size.",
                    "About time. I'm glad of it.",
                ]),
                (Tale::Friends, _) => pick(&[
                    "Good. Everyone needs somebody to walk home with.",
                    "I'm glad of it. Bring them over next time.",
                ]),
                (Tale::Gift, true) if !gave => pick(&[
                    "Go on, let me have a look.",
                    "I bet you'll find a good spot for it.",
                ]),
                (Tale::Gift, _) => pick(&[
                    "I love it when somebody picks something out just for you.",
                    "It's nice to be thought of.",
                ]),
                (Tale::Helped, true) if gave => format!("I bet {o} was glad to see you."),
                (Tale::Helped, true) => pick(&[
                    "I'm glad you didn't have to do it all yourself.",
                    "You could ask me too, you know.",
                ]),
                (Tale::Helped, false) => pick(&[
                    &format!("I'm glad {o} had some help."),
                    &format!("I'll remember that about {w}."),
                ]),
                (Tale::Repaid, true) if gave => pick(&[
                    "Feels good to be square again, doesn't it?",
                    "I bet that's a weight off your mind.",
                ]),
                (Tale::Repaid, _) => pick(&[
                    &format!("Good of {w} to remember."),
                    &format!("Sounds like you can count on {w}."),
                ]),
            }
        };
        [line, reply]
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
mod tests {
    use super::*;

    #[test]
    fn only_an_apology_heard_out_prevents_a_second_slight_becoming_a_rift() {
        for accepts in [true, false] {
            let mut sim = Sim::new(42, VILLAGE);
            let (i, j) = (0, 1);
            let room = sim.get(j).room;
            sim.edit(i).room = room;
            let words = "I'd get more sense out of a boot.";
            let origin = sim.log(i, "social", "accepted", Some(j), "disagree".into(),
                Payload::Exchange { intent: "disagree".into(), aid: None, trust_delta: [-2; 2] },
                vec![]);
            let at = sim.s.clock.now;
            sim.edit(i).bonds.insert(j, Bond {
                sharp_at: Some(at),
                sharp_remark: Some(Box::new((origin, words.into()))),
                ..Bond::default()
            });
            sim.edit(j).bonds.insert(i, Bond { trust: -10, ..Bond::default() });
            let now = (DAY..2 * DAY)
                .find(|&t| !crate::social::offers_help(sim.s.seed, i, t, false))
                .unwrap();
            sim.s.clock.now = now - 15;
            sim.start(j, Personal, room, 90);
            sim.s.clock.now = now;
            sim.edit(j).mood = if accepts { 100 } else { -200 };
            sim.talk(i, j);
            let reply = sim.s.events.iter().find(|e| e.id > origin && e.system == "social"
                && matches!(e.kind.as_str(), "accepted" | "declined")).unwrap();
            assert_eq!(reply.kind == "accepted", accepts);
            assert!(reply.parents.contains(&origin));
            assert!(reply.said[1].text.contains(words));
            let b = &sim.get(i).bonds[&j];
            assert_eq!(b.sharp_remark.is_none(), accepts);
            assert_eq!(b.sharp_at.is_none(), accepts);
            // The next sharp word can come from either side.
            sim.s.clock.now = (now + 120..now + DAY)
                .find(|t| draw(sim.s.seed, j, t + 41) % 100 == 0).unwrap();
            assert_eq!(sim.falling_out(j, i, "disagree", [-5; 2], false), (!accepts).then_some(Over::Words));
        }
    }

    #[test]
    fn peace_offering_costs_time_but_never_creates_a_debt() {
        for (owes, accepts) in [(false, true), (true, true), (true, false)] {
            let mut sim = Sim::new(42, VILLAGE);
            let (i, j) = (0, 1);
            let room = sim.get(j).room;
            sim.edit(i).room = room;
            let origin = sim.log(
                j, "social", "accepted", Some(i), String::new(),
                Payload::Exchange {
                    intent: "disagree".into(),
                    aid: None,
                    trust_delta: [0, 0],
                },
                vec![],
            );
            sim.edit(j).bonds.insert(i, Bond::default());
            sim.edit(i).bonds.insert(j, Bond::default());
            if owes {
                sim.owe_favour(i, j, "the washing", origin);
            }
            sim.quarrel(j, i, origin, if owes { Over::Unpaid } else { Over::Words });
            let listener = sim.person(j);
            let threshold = 30 + listener.community / 2 + listener.duty / 4;
            let now = (13 * DAY..14 * DAY)
                .find(|t| (((draw(sim.s.seed, j, t + 2) % 100) as i32) < threshold) == accepts)
                .unwrap();
            sim.s.clock.now = now - 15;
            let activity = if owes { Personal } else { Work };
            sim.start(j, activity, room, 90);
            sim.s.clock.now = now;
            // The debtor is tired enough to ask for help themselves.
            // The other speaker notices strain from the ongoing shift.
            sim.edit(i).strain = if owes { 130 } else { 0 };
            sim.edit(i).fatigue = 0;
            sim.edit(i).hunger = 0;
            sim.edit(j).strain = if owes { 200 } else { 45 };
            sim.talk(i, j);
            let mut stories = stories::Stories::default();
            for e in &sim.s.events {
                stories.observe(e);
            }
            let told = stories.told(&sim, None, 10);
            if !accepts {
                assert!(told.is_empty());
                assert_eq!(sim.get(j).strain, 200);
                assert_eq!(sim.get(i).bonds[&j].owed, 1);
                assert!(sim.get(j).bonds[&i].rift.is_some());
                assert_eq!(sim.get(j).act, Personal);
                continue;
            }
            assert_eq!(sim.get(j).strain, if owes { 140 } else { 0 });
            for (x, y) in [(i, j), (j, i)] {
                assert_eq!(sim.get(x).act, Assist);
                assert_eq!(sim.get(x).end, now + 30);
                let b = &sim.get(x).bonds[&y];
                assert!(b.rift.is_none() && b.amends_before_help.is_none());
                assert_eq!(b.owed, 0);
            }
            assert_eq!(told.len(), 1);
            assert_eq!(told[0].cited.len(), 3);
            assert_eq!(told[0].story.contains("returning the favor"), owes);
            assert!(told[0].story.contains("answered"));
        }
    }
}
