//! An Icon's neighbourly call: Tanny, Jetty and the other Icons talk with
//! residents all day, so they hear when a kitchen is going without. On a
//! free turn an Icon may walk to that household's door and introduce a
//! neighbour it also knows who has the missing good spare and could use
//! something the household has spare. The household then makes the swap
//! itself through its ordinary "swap" chore (`chores/barter.rs`), or the
//! member at the door politely declines.
//!
//! What must stay true:
//! - The Icon brings no goods or cash of its own; it only spends its time
//!   and what it knows. Everything that changes hands later comes out of
//!   the two households' own stores.
//! - The call is in person: the Icon walks to the door and the member must
//!   be home. One call a day per Icon, and a door that turned it away is
//!   left alone for three days.
//! - Nothing names the household as poor. The event says what the kitchen
//!   wanted and who had it spare, nothing about the purse.

use super::*;

/// The provider name of the walk to the household's door.
pub const NEIGHBOURLY_CALL: &str = "call on a neighbour in need";

/// An Icon makes at most one call a day: its free turns are short.
const CALL_GAP: Minute = 1440;
/// A household that declined is not called on again for this long.
const DECLINED_GAP: Minute = 3 * 1440;

/// One introduction an Icon could make at one household's door.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Introduction {
    /// The household member the Icon knows, at home.
    pub member: Id,
    pub doorstep: Id,
    /// A neighbour the Icon also knows, who has `take` spare.
    pub neighbour: Id,
    /// What the household would give from its own spare stores.
    pub give: Id,
    /// What the household's kitchen is short of.
    pub take: Id,
}

impl Sim {
    /// The introduction this Icon could make to one resident it knows, if
    /// that resident's household is short of a kept good, cannot pay for
    /// its list and knows nobody to swap with, and the Icon knows someone
    /// in the same settlement who would make the swap.
    pub(crate) fn introduction_to(&self, icon: Id, j: Id) -> Option<Introduction> {
        let q = self.active_resident(j)?;
        if q.machine.is_some() {
            return None;
        }
        let home = q.home;
        let local = self.s.data.district(home);
        let now = self.s.clock.now;
        let a = self.get(icon);
        if self.s.data.district(a.room) != local
            || self.get(j).room != home
            || self.larder(home).is_none()
            || a.neighbourly_call
                .is_some_and(|(h, at)| h == home && now < at + DECLINED_GAP)
            || !self.cash_tight(j)
            || self.swap_for(j).is_some()
        {
            return None;
        }
        let theirs = &self.get(j).bonds;
        a.bonds
            .iter()
            .filter(|&(&n, b)| n != j && b.familiar >= 1 && b.trust >= 0 && b.rift.is_none())
            .filter_map(|(&n, b)| {
                let p = self.active_resident(n)?;
                // Neither side would turn the other away at the door.
                if p.machine.is_some()
                    || theirs.get(&n).is_some_and(|b| b.trust < 0)
                    || self.get(n).bonds.get(&j).is_some_and(|b| b.trust < 0)
                    || p.home == home
                    || self.s.data.district(p.home) != local
                    || self.larder(p.home).is_none()
                {
                    return None;
                }
                let (give, take) = self.swap_with(j, p.home, true)?;
                let door = self.s.data.rooms[p.home].parent;
                self.s.data.route_for(j, home, door)?;
                Some((
                    (b.trust, std::cmp::Reverse(n)),
                    Introduction {
                        member: j,
                        doorstep: self.s.data.rooms[home].parent,
                        neighbour: n,
                        give,
                        take,
                    },
                ))
            })
            .max_by_key(|&(key, _)| key)
            .map(|(_, intro)| intro)
    }

    /// The best call this Icon could make now, and the walk to it: the
    /// resident it trusts most among those it knows whose household could
    /// use an introduction.
    pub(crate) fn neighbourly_call_for(&self, icon: Id) -> Option<(Introduction, Minute)> {
        self.candidate_neighbourly_call(icon)
            .filter(|(intro, walk)| self.icon_can_call(icon, intro.doorstep, *walk))
    }

    pub(crate) fn candidate_neighbourly_call(&self, icon: Id) -> Option<(Introduction, Minute)> {
        if self.s.data.people[icon].machine.is_none() {
            return None;
        }
        let a = self.get(icon);
        let now = self.s.clock.now;
        if a.neighbourly_call
            .is_some_and(|(_, at)| now < at + CALL_GAP)
        {
            return None;
        }
        a.bonds
            .iter()
            .filter(|(_, b)| b.familiar >= 1 && b.trust >= 0 && b.rift.is_none())
            .filter_map(|(&j, b)| {
                let intro = self.introduction_to(icon, j)?;
                let walk = self.walk_estimate(icon, a.room, intro.doorstep)?;
                Some(((b.trust, std::cmp::Reverse(j)), intro, walk))
            })
            .max_by_key(|&(key, ..)| key)
            .map(|(_, intro, walk)| (intro, walk))
    }

    /// At the household's door. Whatever happens, the call is spent: the
    /// Icon has had its walk for the day.
    pub(super) fn finish_neighbourly_call(&mut self, i: Id, plan: &Plan) -> bool {
        if !plan
            .why
            .as_ref()
            .is_some_and(|why| why.provider == NEIGHBOURLY_CALL)
        {
            return false;
        }
        let here = self.get(i).room;
        let now = self.s.clock.now;
        let Some(j) = plan.peer else {
            self.start(i, Wait, here, 5);
            return true;
        };
        let home = self.s.data.people[j].home;
        let intro = (self.s.data.rooms[home].parent == here)
            .then(|| self.introduction_to(i, j))
            .flatten();
        self.edit(i).neighbourly_call = Some((home, now));
        let icon = self.s.data.people[i].name.clone();
        let member = self.s.data.people[j].name.clone();
        let place = self.s.data.rooms[home].name.clone();
        let Some(intro) = intro else {
            let note = if self.get(j).room == home {
                format!("{icon} called at {place} for {member}; the kitchen had what it needed")
            } else {
                format!("{icon} called at {place} for {member} and nobody was in")
            };
            self.log(
                i,
                "social",
                "neighbourly-call",
                Some(j),
                note,
                Payload::NeighbourlyCall {
                    member: j,
                    neighbour: None,
                    give: None,
                    take: None,
                    accepted: false,
                },
                vec![],
            );
            self.start(i, Wait, here, 5);
            return true;
        };
        let n = intro.neighbour;
        let neighbour = self.s.data.people[n].name.clone();
        let their_place = self.s.data.rooms[self.s.data.people[n].home].name.clone();
        let (give, take) = (
            self.s.data.items[intro.give].name.to_lowercase(),
            self.s.data.items[intro.take].name.to_lowercase(),
        );
        // A self-reliant resident, or one who does not get on with the
        // Icon, may thank it and say the household will manage.
        let reliance = self.s.data.people[j].trust;
        let declined = self.get(j).bonds.get(&i).is_some_and(|b| b.trust < 0)
            || (draw(self.s.seed, j, now) % 100) < (40 - reliance / 2).clamp(5, 30) as u64;
        let (kind, note) = if declined {
            (
                "help-declined",
                format!(
                    "{icon} called at {place} to tell {member} that {neighbour} at {their_place} had {take} spare; {member} thanked {icon} and said the household would manage"
                ),
            )
        } else {
            for (x, y) in [(j, n), (n, j)] {
                let b = self.edit(x).bonds.entry(y).or_default();
                b.trust = b.trust.max(1);
                b.familiar += 1;
            }
            self.bond_over(i, j, 1);
            (
                "introduction",
                format!(
                    "{icon} called at {place} and put {member} in touch with {neighbour} at {their_place}, who has {take} spare and could use {give}"
                ),
            )
        };
        let id = self.log(
            i,
            "social",
            kind,
            Some(j),
            note.clone(),
            Payload::NeighbourlyCall {
                member: j,
                neighbour: Some(n),
                give: Some(intro.give),
                take: Some(intro.take),
                accepted: !declined,
            },
            vec![],
        );
        self.remember(i, id, note.clone());
        self.remember(j, id, note.clone());
        if !declined {
            self.remember(n, id, note);
        }
        // A few minutes at the door, then the Icon goes back to its day.
        self.start(i, Personal, here, 10);
        true
    }
}
