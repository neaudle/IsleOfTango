//! Pottering about at home, made into something a watcher can name.
//!
//! An hour at home with no pastime used to run as a bare `Personal` act: the
//! viewer could only say "passing the time". Now the leisure planner asks the
//! home what is worth an idle half hour, and the resident's own nature picks
//! one of the household pottering chores (`kind = "straighten"` or
//! `"keepsake"` in `content/craft/chores/`):
//!
//! - **Straighten the cupboard** (a tidy body, or things left lying about):
//!   household things lying in the home go back in the cupboard through the
//!   ordinary object rules, and the room is left a little neater.
//! - **Show a keepsake** (a sociable body, a housemate at home, something
//!   brought back from an errand): the two sit with it, and the bond between
//!   them grows.
//!
//! Both run through the chore mechanism (`begin_chore`, `complete_chore`),
//! so the preview places the resident at the right furniture and names the
//! chore. Unlike housework, a pottering chore broken off is let go at once:
//! it leaves no task to take up, moves no object, and never reads as done.

use super::*;

/// Chore kinds that are a pastime at home rather than housework.
pub(crate) const POTTER_KINDS: [&str; 2] = ["straighten", "keepsake"];

/// Minutes before the same pottering chore is chosen again.
const AGAIN: [(&str, u64); 2] = [("straighten", 720), ("keepsake", 1440)];

/// Home dirt at which a tidy body sees the shelves want straightening, well
/// short of the sweeping a dirty floor (`DIRTY`) calls for.
const UNTIDY: i32 = 20;

/// A pottering chore the leisure planner can attach to an hour at home.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Potter {
    pub chore: Id,
    pub peer: Option<Id>,
    pub score: i32,
}

impl Sim {
    /// Whether a chore is pottering rather than housework.
    pub(crate) fn is_potter(&self, k: Id) -> bool {
        POTTER_KINDS.contains(&self.s.data.chores[k].kind.as_str())
    }

    /// The household pottering this resident would rather do with an idle
    /// hour at home, if any: chosen by their own tidiness or sociability,
    /// and by what the home and the household hold right now.
    pub(crate) fn potter_choice(&self, i: Id) -> Option<Potter> {
        let data = &self.s.data;
        let p = &data.people[i];
        let a = self.get(i);
        let now = self.s.clock.now;
        let minute = now % 1440;
        if p.machine.is_some()
            || a.task.is_some()
            || a.hunger > CHORE_HUNGER
            || a.fatigue > 850
            || data.route_for(i, a.room, p.home).is_none()
        {
            return None;
        }
        let home = p.home;
        let walk = if a.room == home {
            0
        } else {
            self.travel_minutes(i, a.room, home)
        };
        let (open, _) = self.workday(i);
        let mut best: Option<Potter> = None;
        for (k, c) in data.chores.iter().enumerate() {
            if !POTTER_KINDS.contains(&c.kind.as_str()) {
                continue;
            }
            let end = minute + walk + c.minutes;
            // Never into the night, and never into the shift.
            if minute < c.from
                || end > c.until.min(CHORE_END)
                || (!self.free_day() && minute < open && end + 15 > open)
            {
                continue;
            }
            let again = AGAIN
                .iter()
                .find(|(kind, _)| *kind == c.kind)
                .map_or(360, |&(_, m)| m);
            if let Some(&(_, last)) = a.chores.get(&k)
                && now < last + again
            {
                continue;
            }
            let found = match c.kind.as_str() {
                // A tidy body, and more so with things left lying about or
                // the place getting dusty. A home already in order is left be.
                "straighten" => self.cupboard(home).and_then(|_| {
                    let lying = self.strays(i).iter().filter(|(_, r)| *r == home).count();
                    let dirt = self.upkeep(home).dirt;
                    (lying > 0 || dirt >= UNTIDY)
                        .then_some((None, 30 + p.duty / 2 + 12 * lying.min(3) as i32 + dirt / 4))
                }),
                // A sociable body, and more so with a housemate held dear.
                // A gift from a birthday table is still on the mind and
                // wants showing more than anything long held.
                "keepsake" => self.keepsake_to_show(i).map(|(j, item)| {
                    let trust = a.bonds.get(&j).map_or(0, |b| b.trust);
                    let fresh = if self.table_gift(i, item).is_some() {
                        40
                    } else {
                        0
                    };
                    (Some(j), 40 + p.social / 2 + trust / 4 + fresh)
                }),
                _ => None,
            };
            let Some((peer, score)) = found else {
                continue;
            };
            if best.as_ref().is_none_or(|b| score > b.score) {
                best = Some(Potter {
                    chore: k,
                    peer,
                    score,
                });
            }
        }
        best
    }

    /// A housemate at home and free who would be glad to see one of the
    /// resident's keepsakes, and the keepsake: one the housemate has not got
    /// first, the longest held first.
    pub(crate) fn keepsake_to_show(&self, i: Id) -> Option<(Id, Id)> {
        let a = self.get(i);
        if a.keepsakes.is_empty() {
            return None;
        }
        let home = self.s.data.people[i].home;
        let j = self
            .household(home)
            .into_iter()
            .filter(|&j| {
                j != i
                    && self.s.data.people[j].machine.is_none()
                    && self.get(j).room == home
                    && self.available(j)
                    && a.bonds.get(&j).is_none_or(|b| b.rift.is_none())
            })
            .max_by_key(|&j| (a.bonds.get(&j).map_or(0, |b| b.trust), std::cmp::Reverse(j)))?;
        Some((j, self.keepsake_for(i, j)?))
    }

    /// Which of the resident's keepsakes they would show `j`: a gift from
    /// a recent birthday table first, then the longest held.
    fn keepsake_for(&self, i: Id, j: Id) -> Option<Id> {
        let theirs = &self.get(j).keepsakes;
        self.get(i)
            .keepsakes
            .iter()
            .min_by_key(|&(&item, &since)| {
                (
                    theirs.contains_key(&item),
                    self.table_gift(i, item).is_none(),
                    since,
                    item,
                )
            })
            .map(|(&item, _)| item)
    }

    /// Why the resident took this pottering up, as a tail for the line
    /// that says they began: " to Finn Holt: the sea glass" or ": 2 things
    /// were left lying about".
    pub(super) fn potter_motive(&self, i: Id, k: Id, with: Option<Id>) -> String {
        let data = &self.s.data;
        match data.chores[k].kind.as_str() {
            "keepsake" => with
                .and_then(|j| Some((j, self.keepsake_for(i, j)?)))
                .map(|(j, item)| {
                    let from = self
                        .table_gift(i, item)
                        .map(|(giver, _)| {
                            format!(" {} gave at the birthday supper", data.people[giver].name)
                        })
                        .unwrap_or_default();
                    format!(
                        " to {}: the {}{from}",
                        data.people[j].name,
                        data.items[item].name.to_lowercase()
                    )
                })
                .unwrap_or_default(),
            _ => {
                let home = data.people[i].home;
                match self.strays(i).iter().filter(|(_, r)| *r == home).count() {
                    0 => ": the shelves had got dusty".into(),
                    1 => ": a thing was left lying about".into(),
                    n => format!(": {n} things were left lying about"),
                }
            }
        }
    }

    /// At home to show a keepsake: the housemate the plan named has to be
    /// there and free. Returns them, or fails the chore and says why.
    pub(super) fn begin_keepsake(&mut self, i: Id, k: Id, peer: Option<Id>) -> Option<Id> {
        let shown = self
            .keepsake_to_show(i)
            .filter(|&(j, _)| peer.is_none_or(|p| p == j))
            .map(|(j, _)| j);
        if shown.is_none() {
            let why = match peer {
                Some(j) if self.get(j).room != self.get(i).room => {
                    format!("{} had gone out", self.s.data.people[j].name)
                }
                Some(j) => format!("{} was busy", self.s.data.people[j].name),
                None => "nobody was home to show it to".to_string(),
            };
            self.fail_chore(i, k, &why, None);
        }
        shown
    }

    /// The minutes with the keepsake have run: it was shown if the housemate
    /// is still in the room, and the two of them are the closer for it.
    pub(super) fn settle_keepsake(&mut self, i: Id, with: Option<Id>) -> String {
        let here = self.get(i).room;
        let Some((j, item)) = with.and_then(|j| Some((j, self.keepsake_for(i, j)?))) else {
            return "put the keepsake away unshown".into();
        };
        let name = self.s.data.items[item].name.to_lowercase();
        let them = self.s.data.people[j].name.clone();
        if self.get(j).room != here {
            return format!("put the {name} away unshown: {them} had gone out");
        }
        self.bond_over(i, j, 2);
        let b = self.edit(j);
        b.emotion = (b.emotion + 6).min(1000);
        self.show_table_gift(i, j, item);
        format!("showed {them} the {name}")
    }

    /// The minutes at the cupboard have run: what of the household's was
    /// left lying in the home goes back in it, by the ordinary object rules.
    pub(super) fn settle_straighten(&mut self, i: Id) -> String {
        let home = self.s.data.people[i].home;
        let here = self.get(i).room;
        let Some(c) = self.cupboard(home) else {
            return "found no cupboard to straighten".into();
        };
        let mut put = vec![];
        for (t, room) in self.strays(i) {
            if room != here || put.len() >= 3 || !self.container_has_room(c) {
                continue;
            }
            if self.pick_up(i, t) {
                if self.put_thing(i, t, c) {
                    put.push(self.things.name(t).to_lowercase());
                } else {
                    // No room after all: it goes back where it lay.
                    self.set_down(i, t);
                }
            }
        }
        if put.is_empty() {
            "straightened and dusted the cupboard shelves".into()
        } else {
            format!(
                "straightened the cupboard and put back the {}",
                put.join(" and the ")
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn move_to(sim: &mut Sim, who: Id, room: Id) {
        let from = sim.agents[who].room;
        sim.present[from].remove(&who);
        sim.present[room].insert(who);
        sim.agents[who].room = room;
    }

    fn plan(act: Act, to: Id, peer: Option<Id>, chore: Option<Id>) -> Plan {
        Plan {
            why: None,
            act,
            to,
            peer,
            score: 1,
            packed: None,
            errand: None,
            chore,
            visit: None,
        }
    }

    /// Eva Holt and her brother Finn at home in Tern on a Saturday
    /// afternoon, both resting, fed and rested, and no chore behind them.
    fn tern(hour: u64) -> (Sim, Id, Id) {
        let mut sim = Sim::new(42, VILLAGE);
        let who = |sim: &Sim, name: &str| {
            sim.s
                .data
                .people
                .iter()
                .position(|p| p.name == name)
                .unwrap()
        };
        let (eva, finn) = (who(&sim, "Eva Holt"), who(&sim, "Finn Holt"));
        let home = sim.s.data.people[eva].home;
        assert_eq!(sim.s.data.people[finn].home, home, "they share Tern");
        sim.s.clock.now = 5 * 1440 + hour * 60;
        assert!(sim.free_day());
        for i in [eva, finn] {
            move_to(&mut sim, i, home);
            let a = sim.edit(i);
            a.hunger = 60;
            a.fatigue = 100;
            a.task = None;
            a.chores.clear();
            a.keepsakes.clear();
            a.last_chat = 0;
            sim.run_plan(i, plan(Rest, home, None, None));
        }
        sim.s.clock.now += 15;
        (sim, eva, finn)
    }

    fn told(sim: &Sim, i: Id, stage: ChoreStage) -> Vec<String> {
        sim.s
            .events
            .iter()
            .filter(|e| {
                e.actor == i && matches!(&e.payload, Payload::Chore { stage: s, .. } if *s == stage)
            })
            .map(|e| e.detail.clone())
            .collect()
    }

    /// Begin the chosen pottering at home and run it to its end.
    fn potter(sim: &mut Sim, i: Id, o: &Potter) {
        let home = sim.s.data.people[i].home;
        sim.run_plan(i, plan(Personal, home, o.peer, Some(o.chore)));
        assert_eq!(sim.get(i).act, Personal);
        assert_eq!(sim.get(i).chore_run, Some(o.chore));
        sim.s.clock.now = sim.get(i).end;
        sim.finish(i);
    }

    fn trinket(sim: &Sim) -> Id {
        sim.s
            .data
            .items
            .iter()
            .position(|t| t.category == "trinket")
            .unwrap()
    }

    #[test]
    fn a_tidy_hour_at_home_puts_a_stray_back_in_the_cupboard() {
        let (mut sim, eva, _) = tern(14);
        let home = sim.s.data.people[eva].home;
        let cupboard = sim.cupboard(home).unwrap();
        // Something of the household's is lying on the floor.
        let stray = sim
            .things_at(Place::Stored(cupboard))
            .into_iter()
            .next()
            .expect("the cupboard holds something");
        assert!(sim.take_thing(eva, stray, cupboard));
        sim.set_down(eva, stray);
        assert_eq!(sim.thing(stray).unwrap().place, Place::Room(home));
        let choice = sim.potter_choice(eva).expect("something to potter at");
        assert_eq!(sim.s.data.chores[choice.chore].key, "straighten-cupboard");
        let things = sim.things.serials().len();
        potter(&mut sim, eva, &choice);
        assert_eq!(sim.thing(stray).unwrap().place, Place::Stored(cupboard));
        assert_eq!(sim.things.serials().len(), things, "nothing made or lost");
        let done = told(&sim, eva, ChoreStage::Done);
        assert!(done.iter().any(|d| d.contains("put back the")), "{done:?}");
        let begun = told(&sim, eva, ChoreStage::Begun);
        assert!(
            begun
                .iter()
                .any(|d| d.ends_with(": a thing was left lying about")),
            "{begun:?}"
        );
        assert!(sim.get(eva).task.is_none());
        // Not again the same afternoon.
        assert_ne!(sim.potter_choice(eva).map(|o| o.chore), Some(choice.chore));
    }

    #[test]
    fn a_home_already_in_order_is_left_be_until_it_gets_dusty() {
        let (mut sim, eva, _) = tern(14);
        let home = sim.s.data.people[eva].home;
        sim.s.upkeep.entry(home).or_default().dirt = 0;
        assert!(sim.strays(eva).iter().all(|(_, r)| *r != home));
        assert_eq!(sim.potter_choice(eva), None, "nothing to potter at");
        sim.s.upkeep.entry(home).or_default().dirt = UNTIDY + 10;
        let choice = sim.potter_choice(eva).expect("dusty shelves");
        assert_eq!(sim.s.data.chores[choice.chore].key, "straighten-cupboard");
        potter(&mut sim, eva, &choice);
        assert!(
            sim.upkeep(home).dirt < UNTIDY + 10,
            "the room is the neater"
        );
        let begun = told(&sim, eva, ChoreStage::Begun);
        assert!(
            begun
                .iter()
                .any(|d| d.ends_with(": the shelves had got dusty")),
            "{begun:?}"
        );
    }

    #[test]
    fn a_keepsake_is_shown_to_a_housemate_who_is_home() {
        let (mut sim, eva, finn) = tern(15);
        let item = trinket(&sim);
        sim.edit(eva).keepsakes.insert(item, 1);
        let before = sim.get(eva).bonds.get(&finn).map_or(0, |b| b.trust);
        let choice = sim.potter_choice(eva).expect("something to potter at");
        assert_eq!(sim.s.data.chores[choice.chore].key, "show-keepsake");
        assert_eq!(choice.peer, Some(finn));
        potter(&mut sim, eva, &choice);
        let after = sim.get(eva).bonds.get(&finn).map_or(0, |b| b.trust);
        assert_eq!(after, (before + 2).min(40));
        let begun = told(&sim, eva, ChoreStage::Begun);
        assert!(
            begun
                .iter()
                .any(|d| d.contains("is showing a keepsake to Finn Holt: the ")),
            "{begun:?}"
        );
        let done = told(&sim, eva, ChoreStage::Done);
        assert!(
            done.iter().any(|d| d.contains("showed Finn Holt the")),
            "{done:?}"
        );
        assert!(
            sim.get(eva).keepsakes.contains_key(&item),
            "shown, not given"
        );
    }

    #[test]
    fn a_keepsake_broken_off_is_let_go_and_never_reads_as_shown() {
        let (mut sim, eva, finn) = tern(15);
        let item = trinket(&sim);
        sim.edit(eva).keepsakes.insert(item, 1);
        let before = sim.get(eva).bonds.get(&finn).map_or(0, |b| b.trust);
        let choice = sim.potter_choice(eva).unwrap();
        let home = sim.s.data.people[eva].home;
        sim.run_plan(eva, plan(Personal, home, choice.peer, Some(choice.chore)));
        // Called away halfway: something else starts.
        sim.s.clock.now += 5;
        let end = sim.get(eva).end;
        sim.s.clock.queue.remove(&(end, eva));
        sim.start(eva, Wait, home, 10);
        assert!(sim.get(eva).task.is_none(), "nothing left to take up");
        assert!(sim.get(eva).chore_run.is_none());
        assert!(told(&sim, eva, ChoreStage::Done).is_empty());
        assert_eq!(told(&sim, eva, ChoreStage::Broken).len(), 1);
        let after = sim.get(eva).bonds.get(&finn).map_or(0, |b| b.trust);
        assert_eq!(after, before);
    }

    #[test]
    fn with_the_housemate_out_the_cupboard_is_straightened_instead() {
        let (mut sim, eva, finn) = tern(15);
        let item = trinket(&sim);
        sim.edit(eva).keepsakes.insert(item, 1);
        let away = sim.s.data.people[finn].job;
        move_to(&mut sim, finn, away);
        let home = sim.s.data.people[eva].home;
        sim.s.upkeep.entry(home).or_default().dirt = UNTIDY;
        let choice = sim.potter_choice(eva).unwrap();
        assert_eq!(sim.s.data.chores[choice.chore].key, "straighten-cupboard");
        assert_eq!(choice.peer, None);
    }

    #[test]
    fn the_housemate_gone_out_on_arrival_fails_the_showing_honestly() {
        let (mut sim, eva, finn) = tern(15);
        let item = trinket(&sim);
        sim.edit(eva).keepsakes.insert(item, 1);
        let choice = sim.potter_choice(eva).unwrap();
        let away = sim.s.data.people[finn].job;
        move_to(&mut sim, finn, away);
        let home = sim.s.data.people[eva].home;
        sim.run_plan(eva, plan(Personal, home, choice.peer, Some(choice.chore)));
        assert_eq!(sim.get(eva).act, Wait);
        assert!(sim.get(eva).task.is_none());
        let failed = told(&sim, eva, ChoreStage::Failed);
        assert!(
            failed.iter().any(|d| d.contains("Finn Holt had gone out")),
            "{failed:?}"
        );
    }
}
