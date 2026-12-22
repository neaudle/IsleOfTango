//! Thanks for a rescue: a resident who really helped someone out of trouble
//! may be thanked at an evening bonfire hosted by the person they helped, or
//! by someone who saw it.
//!
//! Nothing here picks a hero. A thanks is owed only when a recorded rescue
//! ended with a named helper: a harbor hand who brought a struggling swimmer
//! ashore (`swimming.rs`), or one who sailed out and mended a disabled boat at
//! sea (`boat_assist.rs`). A swimmer who made it back alone, a sailor who
//! rowed home, or a flooded crossing the road crew patched on its ordinary
//! shift owes nobody a party.
//!
//! The thanks then runs through the ordinary evening bonfire (`potluck.rs`):
//! the same weather, duty, distance and larder checks decide whether a
//! witness can host and whether the helper comes. A rescue nobody living near
//! the Hall yard saw goes unthanked, and an invitation the helper never
//! answers is kept as missed. When the helper does sit at the fire, the host
//! raises a cup to them and from then on owes them a favor, which the host
//! returns through the ordinary `talk` exchange the next time they meet.
//!
//! Every record stays in the save, so a rescue, its bonfire and what came of
//! it can be told after the rolling event log has moved on.
use super::*;

/// How many days a rescue waits for an evening when a witness can host.
const WAIT_DAYS: Minute = 5;
/// Past rescues the island keeps.
const KEPT: usize = 12;
/// How much a raised cup adds to the host's trust in the helper.
const TRUST: i32 = 3;

/// What the helper did.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Rescue {
    /// Brought a swimmer in distress back to the shore.
    Swimmer,
    /// Sailed out and mended a disabled boat where it lay.
    Boat,
}

/// How far the thanks for one rescue has come.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThanksStage {
    /// Nobody has called a bonfire for the helper yet.
    Owed,
    /// A bonfire in the helper's honor has been called; its invitation.
    Invited { host: Id, invitation: u64 },
    /// The helper sat at the fire and the host raised a cup to them.
    Honored { host: Id, event: u64 },
    /// The bonfire ended without the helper at it.
    Missed { host: Id, event: u64 },
    /// No evening came when a witness could host and the helper could come.
    Lapsed { event: u64 },
}

/// One rescue a named resident made, and the thanks it earned.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Thanks {
    /// The event that closed the rescue, which also keys the record.
    pub act: u64,
    pub rescue: Rescue,
    pub helper: Id,
    pub rescued: Id,
    /// Where it happened.
    pub place: Id,
    pub at: Minute,
    /// Who saw it, the rescued first. Only these may host.
    pub witnesses: Vec<Id>,
    pub stage: ThanksStage,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Gratitude {
    pub rescues: Vec<Thanks>,
}

impl Thanks {
    /// The host, once a bonfire has been called.
    pub fn host(&self) -> Option<Id> {
        match self.stage {
            ThanksStage::Invited { host, .. }
            | ThanksStage::Honored { host, .. }
            | ThanksStage::Missed { host, .. } => Some(host),
            ThanksStage::Owed | ThanksStage::Lapsed { .. } => None,
        }
    }
}

impl Sim {
    /// Rescues a named helper made, oldest first, with their thanks so far.
    pub fn thanks(&self) -> &[Thanks] {
        &self.s.thanks.rescues
    }

    /// What the helper did, in a phrase that follows "for": "helping Ada
    /// ashore at Reach Harbor on day 12".
    pub fn rescue_phrase(&self, t: &Thanks) -> String {
        let d = &self.s.data;
        let (rescued, place, day) = (
            &d.people[t.rescued].name,
            &d.rooms[t.place].name,
            t.at / 1440 + 1,
        );
        match t.rescue {
            Rescue::Swimmer => format!("helping {rescued} ashore at {place} on day {day}"),
            Rescue::Boat => {
                format!("sailing out to mend {rescued}'s disabled boat at {place} on day {day}")
            }
        }
    }

    /// A rescue has just ended with `helper` having brought `rescued` out of
    /// trouble at `place`. Everyone awake there saw it.
    pub(super) fn owe_thanks(
        &mut self,
        rescue: Rescue,
        helper: Id,
        rescued: Id,
        place: Id,
        act: u64,
    ) {
        if helper == rescued || self.s.thanks.rescues.iter().any(|t| t.act == act) {
            return;
        }
        let mut witnesses = vec![rescued];
        witnesses.extend(self.present[place].iter().copied().filter(|&j| {
            j != helper
                && j != rescued
                && self.s.data.people[j].machine.is_none()
                && self.get(j).act != Sleep
        }));
        let rescues = &mut self.s.thanks.rescues;
        rescues.push(Thanks {
            act,
            rescue,
            helper,
            rescued,
            place,
            at: self.s.clock.now,
            witnesses,
            stage: ThanksStage::Owed,
        });
        if rescues.len() > KEPT {
            rescues.remove(0);
        }
    }

    /// Whether a rescue is still waiting for someone to host its bonfire.
    pub(super) fn thanks_waiting(&self) -> bool {
        self.s
            .thanks
            .rescues
            .iter()
            .any(|t| t.stage == ThanksStage::Owed)
    }

    /// A rescue nobody could host for within `WAIT_DAYS` is let go. The
    /// helper's act stays on record; only the party never came.
    pub(super) fn lapse_thanks(&mut self) {
        let now = self.s.clock.now;
        let Some(k) = self
            .s
            .thanks
            .rescues
            .iter()
            .position(|t| t.stage == ThanksStage::Owed && now >= t.at + WAIT_DAYS * 1440)
        else {
            return;
        };
        let t = self.s.thanks.rescues[k].clone();
        let d = &self.s.data;
        let detail = format!(
            "Nobody who saw it could hold a bonfire for {} for {} before the moment passed.",
            d.people[t.helper].name,
            self.rescue_phrase(&t)
        );
        let event = self.thanks_event(t.rescued, "lapsed", &t, vec![t.act], detail);
        self.s.thanks.rescues[k].stage = ThanksStage::Lapsed { event };
    }

    /// At the evening bonfire hour: a witness of an unthanked rescue who can
    /// host this evening asks the helper first, and the other witnesses and
    /// the host's trusted neighbors after. Returns whether a bonfire was called.
    pub(super) fn propose_thanks_bonfire(&mut self, day: Minute, venue: Id, locals: &[Id]) -> bool {
        let now = self.s.clock.now;
        let owed: Vec<usize> = (0..self.s.thanks.rescues.len())
            .filter(|&k| self.s.thanks.rescues[k].stage == ThanksStage::Owed)
            .collect();
        for k in owed {
            let t = self.s.thanks.rescues[k].clone();
            if !locals.contains(&t.helper) || self.active_resident(t.helper).is_none() {
                continue;
            }
            let helper_home = self.s.data.people[t.helper].home;
            let on_terms = |sim: &Sim, x: Id, y: Id| {
                sim.get(x)
                    .bonds
                    .get(&y)
                    .is_none_or(|b| b.feud.is_none() && b.rift.is_none())
            };
            let Some(host) = t.witnesses.iter().copied().find(|&w| {
                let a = self.get(w);
                let home = self.s.data.people[w].home;
                locals.contains(&w)
                    && home != helper_home
                    && on_terms(self, w, t.helper)
                    && on_terms(self, t.helper, w)
                    && !self.bonfire_duty(w)
                    && matches!(a.act, Wake | Wait | Talk | Personal | Rest)
                    && a.end <= now + 15
                    && self.meals_ready(home) > 1
                    && self.walk_estimate(w, a.room, home).is_some_and(|d| d <= 15)
                    && self.walk_estimate(w, home, venue).is_some_and(|d| d <= 22)
            }) else {
                continue;
            };
            let host_bonds = &self.get(host).bonds;
            let mut friends: Vec<Id> = locals
                .iter()
                .copied()
                .filter(|&j| {
                    j != t.helper
                        && !t.witnesses.contains(&j)
                        && host_bonds
                            .get(&j)
                            .is_some_and(|b| b.trust >= 2 && b.familiar >= 2 && b.feud.is_none())
                })
                .collect();
            friends.sort_by_key(|j| (std::cmp::Reverse(host_bonds[j].trust), *j));
            let neighbors: Vec<Id> = std::iter::once(t.helper)
                .chain(
                    t.witnesses
                        .iter()
                        .copied()
                        .filter(|&w| w != host && locals.contains(&w)),
                )
                .chain(friends)
                .collect();
            let invitation = self.invite_thanks_bonfire(day, venue, host, neighbors, &t);
            self.s.thanks.rescues[k].stage = ThanksStage::Invited { host, invitation };
            return true;
        }
        false
    }

    /// The bonfire in the helper's honor is under way and the helper is at
    /// the fire: the host raises a cup to them. Called when supper is served
    /// and when a guest arrives after it, so it happens once, whichever
    /// comes first.
    pub(super) fn raise_a_cup(&mut self, act: u64, seated: &[Id], cause: u64) {
        let Some(k) = self.s.thanks.rescues.iter().position(|t| t.act == act) else {
            return;
        };
        let t = self.s.thanks.rescues[k].clone();
        let ThanksStage::Invited { host, invitation } = t.stage else {
            return;
        };
        if !seated.contains(&t.helper) || !seated.contains(&host) {
            return;
        }
        let d = &self.s.data;
        let (host_name, helper_name) =
            (d.people[host].name.clone(), d.people[t.helper].name.clone());
        let others: Vec<&str> = seated
            .iter()
            .filter(|&&j| j != host && j != t.helper)
            .map(|&j| d.people[j].name.as_str())
            .collect();
        let company = match others.as_slice() {
            [] => String::new(),
            [one] => format!(" {one} raised theirs too."),
            many => format!(" {} raised theirs too.", many.join(", ")),
        };
        let phrase = self.rescue_phrase(&t);
        let detail = format!(
            "{host_name} raised a cup to {helper_name} at the Hall yard bonfire for {phrase}.{company}"
        );
        let event = self.thanks_event(
            host,
            "raised a cup",
            &t,
            vec![cause, invitation, t.act],
            detail,
        );
        self.remember(
            host,
            event,
            format!("Raised a cup to {helper_name} for {phrase}"),
        );
        self.remember(
            t.helper,
            event,
            format!("{host_name} raised a cup to me at the Hall yard for {phrase}"),
        );
        for &j in seated.iter().filter(|&&j| j != host && j != t.helper) {
            self.remember(
                j,
                event,
                format!("Raised a cup to {helper_name} at the Hall yard"),
            );
        }
        self.bond_over(host, t.helper, TRUST);
        // The host now owes the helper a favor. The ordinary talk exchange
        // returns it: the host seeks the helper out and offers a hand, and
        // that help names this cup as its origin.
        let now = self.s.clock.now;
        let bond = self.edit(host).bonds.get_mut(&t.helper).unwrap();
        bond.cause = event;
        if bond.owed == 0 {
            bond.owed = 1;
            bond.owed_at = now;
            bond.favor_event = Some(event);
            bond.revisit = None;
        }
        self.edit(t.helper).bonds.get_mut(&host).unwrap().cause = event;
        let a = self.edit(t.helper);
        a.emotion = (a.emotion + 25).clamp(-1000, 1000);
        self.s.thanks.rescues[k].stage = ThanksStage::Honored { host, event };
    }

    /// The bonfire called for the helper ended before they sat at it.
    pub(super) fn thanks_missed(&mut self, act: u64) {
        let Some(k) = self.s.thanks.rescues.iter().position(|t| t.act == act) else {
            return;
        };
        let t = self.s.thanks.rescues[k].clone();
        let ThanksStage::Invited { host, invitation } = t.stage else {
            return;
        };
        let d = &self.s.data;
        let detail = format!(
            "{} had called the bonfire to thank {} for {}, but {} never sat at the fire.",
            d.people[host].name,
            d.people[t.helper].name,
            self.rescue_phrase(&t),
            d.people[t.helper].name
        );
        let event = self.thanks_event(host, "missed", &t, vec![invitation, t.act], detail);
        self.s.thanks.rescues[k].stage = ThanksStage::Missed { host, event };
    }

    fn thanks_event(
        &mut self,
        actor: Id,
        kind: &str,
        t: &Thanks,
        parents: Vec<u64>,
        detail: String,
    ) -> u64 {
        let venue = self
            .s
            .data
            .rooms
            .iter()
            .position(|r| r.key == "reach-hall-yard")
            .unwrap_or(t.place);
        self.log(
            actor,
            "thanks",
            kind,
            Some(t.helper).filter(|&h| h != actor),
            detail,
            Payload::Thanks {
                act: t.act,
                helper: t.helper,
                venue,
            },
            parents,
        )
    }
}

#[cfg(test)]
mod tests;
