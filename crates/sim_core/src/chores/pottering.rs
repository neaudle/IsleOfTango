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
pub(crate) const POTTER_KINDS: [&str; 3] = ["straighten", "keepsake", crate::cords::BENCH_KIND];

/// Minutes before the same pottering chore is chosen again.
const AGAIN: [(&str, u64); 3] =
    [("straighten", 720), ("keepsake", 1440), (crate::cords::BENCH_KIND, 600)];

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
                // A bench body, with a cord in reach when the hour wants one.
                crate::cords::BENCH_KIND => self.bench_offer(i).map(|score| (None, score)),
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
            crate::cords::BENCH_KIND => self.bench_motive(i),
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
