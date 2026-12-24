//! The social fabric: what each resident privately makes of every other.
//!
//! Standing is per observer and never read back as truth. It lives on the
//! observer's own [`Bond`]: `trust` (can I rely on them), `respect` (what I
//! think of them, much of it hearsay), `rivalry` (what I hold against them)
//! and `owed` (what I owe them). Opinions travel only along talk that was
//! accepted: the teller's view of a third person, bent in the telling and
//! weighed by how far the hearer trusts the teller. Rivalry past a threshold
//! hardens into a feud, which keeps the two out of each other's rooms until
//! direct dealings wear it down again.
use super::*;

/// Rivalry at which a grudge hardens into a feud, and below which it is put down.
const FEUD_AT: i32 = 20;
const MEND_AT: i32 = 8;

impl Sim {
    /// What `x` privately makes of `y`, about -100..100. Differs per observer.
    pub fn regard(&self, x: Id, y: Id) -> i32 {
        self.get(x).bonds.get(&y).map_or(0, |b| {
            b.trust + b.respect - b.rivalry
                + if b.friends.is_some() { 15 } else { 0 }
                + if b.owed > 0 { 6 } else { 0 }
                - if b.rift.is_some() { 25 } else { 0 }
                - if b.feud.is_some() { 20 } else { 0 }
        })
    }

    /// Whether `x` is feuding with `y`, on `x`'s own account.
    pub fn feuding(&self, x: Id, y: Id) -> bool {
        self.get(x).bonds.get(&y).is_some_and(|b| b.feud.is_some())
    }

    /// `helped` was done a good turn by `helper`: respect rises, a grudge
    /// eases. For aid given outside ordinary talk (storms, rescues, loans).
    pub(crate) fn fabric_owe(&mut self, helped: Id, helper: Id, amount: i32) {
        let b = self.edit(helped).bonds.entry(helper).or_default();
        b.respect = (b.respect + amount).clamp(-40, 40);
        b.rivalry = (b.rivalry - amount).max(0);
        self.settle(helped, helper);
    }

    /// `asker` asked `giver` for a favour outside ordinary talk and was
    /// granted it (`about` says what, `cause` is the event that asked). It
    /// is told as an accepted request for help, the way talk tells one, and
    /// it keeps talk's rule of one outstanding favour each way: if `giver`
    /// owed `asker`, this pays that back; otherwise `asker` now owes
    /// `giver`, and talk's own returning of favours can settle it later.
    /// Returns the `social/accepted` event.
    pub(super) fn owe_favour(&mut self, asker: Id, giver: Id, about: &str, cause: u64) -> u64 {
        let now = self.s.clock.now;
        let debt = self.get(giver).bonds.get(&asker).filter(|b| b.owed > 0);
        let repayment = debt.is_some();
        let origin = debt.and_then(|b| b.favor_event);
        let strain_before = self.get(asker).strain;
        let mut parents = vec![cause];
        parents.extend(origin);
        let aid = Aid {
            helper: giver,
            recipient: asker,
            repayment,
            origin,
            strain_before,
            relief: 0,
        };
        let payload = Payload::Exchange {
            intent: "request help".into(),
            trust_delta: [0, 0],
            aid: Some(aid),
        };
        let detail = format!("request help about {about}");
        let event = self.log(
            asker,
            "social",
            "accepted",
            Some(giver),
            detail,
            payload,
            parents,
        );
        self.voice_favor(event, asker, giver, about, repayment);
        self.s.stats.help_outcomes += 1;
        if repayment {
            let b = self.edit(giver).bonds.entry(asker).or_default();
            b.owed = 0;
            b.favor_event = None;
            b.revisit = None;
        } else {
            let b = self.edit(asker).bonds.entry(giver).or_default();
            b.familiar += 1;
            if b.owed == 0 {
                b.owed = 1;
                b.owed_at = now;
                b.favor_event = Some(event);
                b.revisit = None;
            }
        }
        // The one helped thinks the better of the helper for it.
        self.fabric_owe(asker, giver, 2);
        event
    }

    /// `x` was turned away by `y`: it rankles.
    pub(super) fn snub(&mut self, x: Id, y: Id) {
        if let Some(b) = self.edit(x).bonds.get_mut(&y) {
            b.rivalry = (b.rivalry + 2).min(40);
            b.respect = (b.respect - 1).max(-40);
        }
        self.settle(x, y);
    }

    /// Open or close `x`'s feud with `y` as the grudge crosses its bounds.
    fn settle(&mut self, x: Id, y: Id) {
        let now = self.s.clock.now;
        let Some(b) = self.get(x).bonds.get(&y) else {
            return;
        };
        let (rivalry, feud) = (b.rivalry, b.feud);
        if feud.is_none() && rivalry >= FEUD_AT {
            self.edit(x).bonds.get_mut(&y).unwrap().feud = Some(now);
            self.log(
                x,
                "social",
                "feud",
                Some(y),
                "will not sit with them".into(),
                Payload::Standing {
                    teller: x,
                    hearer: x,
                    about: y,
                    shift: -rivalry,
                },
                vec![],
            );
            // Friends take sides: those close to `x` who know `y` and are
            // not `y`'s friend too cool toward them. A friend of both stays
            // out of it, and is the one who can talk the feud down later.
            let sides: Vec<Id> = self
                .get(x)
                .bonds
                .iter()
                .filter(|(f, b)| {
                    **f != y
                        && b.friends.is_some()
                        && !self.friends(**f, y)
                        && self.get(**f).bonds.contains_key(&y)
                })
                .map(|(f, _)| *f)
                .collect();
            for f in sides {
                let b = self.edit(f).bonds.get_mut(&y).unwrap();
                b.rivalry = (b.rivalry + 4).min(40);
                b.respect = (b.respect - 3).max(-40);
                self.settle(f, y);
            }
        } else if feud.is_some() && rivalry <= MEND_AT {
            self.edit(x).bonds.get_mut(&y).unwrap().feud = None;
            self.log(
                x,
                "social",
                "mend",
                Some(y),
                "lets the grudge go".into(),
                Payload::Standing {
                    teller: x,
                    hearer: x,
                    about: y,
                    shift: rivalry,
                },
                vec![],
            );
        }
    }

    /// An accepted talk between `i` and `j`. Dealing face to face wears a
    /// grudge down; then one of them may say what they think of a third.
    pub(super) fn confide(&mut self, i: Id, j: Id) {
        let now = self.s.clock.now;
        for (x, y) in [(i, j), (j, i)] {
            if let Some(b) = self.edit(x).bonds.get_mut(&y) {
                b.rivalry = (b.rivalry - 2).max(0);
                b.respect = (b.respect + 1).min(40);
            }
            self.settle(x, y);
        }
        let roll = draw(self.s.seed, i * 613 + j, now + 21);
        if roll % 100 >= 45 {
            return;
        }
        let (teller, hearer) = if roll & 256 == 0 { (i, j) } else { (j, i) };
        // The teller speaks of whoever weighs most on their mind, and only of
        // someone the hearer also knows.
        let Some((about, view)) = self
            .get(teller)
            .bonds
            .iter()
            .filter(|(k, _)| **k != hearer && self.get(hearer).bonds.contains_key(k))
            .map(|(k, b)| {
                (
                    *k,
                    b.trust / 2 + b.respect - b.rivalry - if b.rift.is_some() { 12 } else { 0 },
                )
            })
            .filter(|(_, v)| v.abs() >= 6)
            .max_by_key(|(k, v)| (v.abs(), std::cmp::Reverse(*k)))
        else {
            return;
        };
        // Bent in the telling: a little noise, and ill news grows.
        let garble = (draw(self.s.seed, teller * 977 + about, now + 23) % 7) as i32 - 3;
        let told = view / 3 + garble + if view < 0 { -1 } else { 0 };
        // Weighed by the hearer's trust in the teller; a distrusted teller is
        // heard against themselves.
        let credence = self.get(hearer).bonds.get(&teller).map_or(0, |b| b.trust);
        let mut shift = told * (credence + 20).clamp(-20, 60) / 60;
        let loyal = self.friends(hearer, about);
        if loyal && shift < 0 {
            // Ill talk of a friend lands on the teller instead.
            let b = self.edit(hearer).bonds.entry(teller).or_default();
            b.respect = (b.respect - 2).max(-40);
            b.rivalry = (b.rivalry + 2).min(40);
            self.settle(hearer, teller);
            shift = 0;
        }
        if shift == 0 {
            return;
        }
        // A friend's good word for someone the hearer is feuding with is
        // an urging to make it up.
        let urged = shift > 0 && self.feuding(hearer, about) && self.friends(hearer, teller);
        let b = self.edit(hearer).bonds.get_mut(&about).unwrap();
        b.respect = (b.respect + shift).clamp(-40, 40);
        if urged {
            b.rivalry = (b.rivalry - 5).max(0);
        }
        if shift < 0 {
            b.rivalry = (b.rivalry - shift / 2).min(40);
        }
        if shift.abs() >= 3 {
            self.log(
                teller,
                "social",
                "gossip",
                Some(hearer),
                if shift > 0 {
                    "speaks well of another"
                } else {
                    "speaks ill of another"
                }
                .into(),
                Payload::Standing {
                    teller,
                    hearer,
                    about,
                    shift,
                },
                vec![],
            );
        }
        self.settle(hearer, about);
    }

    /// Friend groups as they stand now: residents joined by mutual
    /// friendship, with any pair split apart where either side is feuding or
    /// holds an open quarrel. Sorted, so the answer is the same per seed.
    pub fn circles(&self) -> Vec<Vec<Id>> {
        let n = self.agents.len();
        let mut circle: Vec<usize> = (0..n).collect();
        fn root(c: &mut [usize], mut x: usize) -> usize {
            while c[x] != x {
                c[x] = c[c[x]];
                x = c[x];
            }
            x
        }
        for x in self.active_residents().map(|p| p.id) {
            for (&y, b) in &self.agents[x].bonds {
                let split = |p: Id, q: Id| {
                    self.agents[p]
                        .bonds
                        .get(&q)
                        .is_some_and(|b| b.feud.is_some() || b.rift.is_some())
                };
                if self.active_resident(y).is_some()
                    && b.friends.is_some()
                    && self.friends(y, x)
                    && !split(x, y)
                    && !split(y, x)
                {
                    let (a, c) = (root(&mut circle, x), root(&mut circle, y));
                    circle[a.max(c)] = a.min(c);
                }
            }
        }
        let mut groups: BTreeMap<usize, Vec<Id>> = BTreeMap::new();
        for x in 0..n {
            let r = root(&mut circle, x);
            groups.entry(r).or_default().push(x);
        }
        groups.into_values().filter(|g| g.len() > 1).collect()
    }

    /// How the village at large holds `y`: the mean regard of everyone who
    /// knows them, and how far the best and worst opinions lie apart. A wide
    /// spread is a divisive figure; no one holds this number themselves.
    pub fn renown(&self, y: Id) -> (i32, i32) {
        let views: Vec<i32> = self
            .active_residents()
            .map(|p| p.id)
            .filter(|&x| x != y && self.agents[x].bonds.contains_key(&y))
            .map(|x| self.regard(x, y))
            .collect();
        if views.is_empty() {
            return (0, 0);
        }
        let mean = views.iter().sum::<i32>() / views.len() as i32;
        (
            mean,
            views.iter().max().unwrap() - views.iter().min().unwrap(),
        )
    }

    /// Everyone `x` is feuding with, on `x`'s own account.
    pub fn feuds(&self, x: Id) -> Vec<Id> {
        self.get(x)
            .bonds
            .iter()
            .filter(|(_, b)| b.feud.is_some())
            .map(|(k, _)| *k)
            .collect()
    }
}
