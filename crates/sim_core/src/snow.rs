//! Snow that lies in the towns, and what people do about it.
//!
//! How deep it lies is `conditions.rs`: a pure function of the seed and the
//! clock. What is kept here is only what people did to it:
//!
//! - **Digging out.** A door with a fresh fall against it wants digging. It
//!   is an ordinary chore (`dig-out`), so it competes with breakfast and the
//!   shift like any other. Whoever lives there does it; a household with
//!   nobody able (the old, a child alone) is dug out by a neighbour who is
//!   free, and that is a favour done, told and owed like any other favour.
//!   A town's roads come clear as its doors do.
//! - **Snow figures.** With enough lying, children (and adults who never grew
//!   out of it) build a figure by their door: another chore (`snow-figure`).
//!   It stands, named for whoever built it, until the thaw takes it.
//!
//! What must stay true:
//! - Nothing here changes the weather or the depth; it only reads them.
//! - A door is dug by a person spending real minutes at it.
//! - A figure is one per home and goes when its snow has gone.

use super::*;

pub const DIG_KIND: &str = "dig-out";
pub const FIGURE_KIND: &str = "snow-figure";
/// The provider name of rolling a figure out of the snow.
pub(crate) const PLAY: &str = "snow play";
/// Lying snow, in centimetres, before a door wants digging.
pub const DIG_FROM_CM: f64 = 8.0;
/// A fall, since the door was last dug, that buries it again.
const FRESH_CM: f64 = 4.0;
/// Lying snow before anyone can roll a figure out of it.
const FIGURE_FROM_CM: f64 = 12.0;
/// A figure outlasts the snow round it by this long, as a slumped lump.
const FIGURE_LINGERS: Minute = 1440;

/// What the recent weather left, worked out once per weather sample.
#[derive(Clone, Debug, Default)]
pub(crate) struct Memo {
    slot: u64,
    /// Centimetres lying at sea level.
    depth: f64,
    /// Each sample of the last month that added snow at sea level.
    falls: Vec<(Minute, f32)>,
}

/// A figure somebody rolled out of the snow by their door.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SnowFigure {
    pub home: Id,
    pub by: Id,
    pub built: Minute,
    /// The last minute there was snow lying round it.
    pub snow_until: Minute,
    /// Others who have added to it since.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub helpers: Vec<Id>,
}

/// One home's door in the snow, for whoever draws it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Door {
    pub home: Id,
    /// Who dug it out since the last fall, if anyone has.
    pub dug: Option<(Id, Minute)>,
}

/// The towns under snow: every home's door, and the figures standing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SnowScene {
    /// Centimetres lying in the towns.
    pub cm: f32,
    pub doors: Vec<Door>,
    pub figures: Vec<SnowFigure>,
}

impl SnowScene {
    /// How much of a settlement's roadway is clear: the share of its doors
    /// that have been dug, since the same people dig the road in front.
    pub fn roads_dug(&self, data: &Content, district: usize) -> f32 {
        let (mut dug, mut all) = (0, 0);
        for door in &self.doors {
            if data.district(door.home) == district {
                all += 1;
                dug += usize::from(door.dug.is_some());
            }
        }
        if all == 0 {
            0.
        } else {
            dug as f32 / all as f32
        }
    }
}

impl Sim {
    fn snow_memo(&self) -> Memo {
        let now = self.s.clock.now;
        let slot = now / SNOW_SAMPLE_MINUTES;
        let mut memo = self.snow_memo.lock().unwrap_or_else(|e| e.into_inner());
        if memo.as_ref().is_none_or(|m| m.slot != slot) {
            let mut falls = vec![];
            let depth = self.snow_walk(now, 0., |t, cm| falls.push((t, cm as f32)));
            *memo = Some(Memo { slot, depth, falls });
        }
        memo.clone().unwrap_or_default()
    }

    /// Centimetres of snow lying in the towns now.
    pub fn town_snow_cm(&self) -> f64 {
        self.snow_memo().depth
    }

    /// Whether a home's door has snow against it that nobody has dug since
    /// it fell.
    pub fn door_buried(&self, home: Id) -> bool {
        let memo = self.snow_memo();
        if memo.depth < DIG_FROM_CM {
            return false;
        }
        self.upkeep(home).dug.is_none_or(|(_, at)| {
            let fresh: f32 = memo
                .falls
                .iter()
                .filter(|(t, _)| *t > at)
                .map(|(_, cm)| cm)
                .sum();
            f64::from(fresh) >= FRESH_CM
        })
    }

    /// Whether a household has anyone fit to dig: not a child, not old.
    fn household_can_dig(&self, home: Id) -> bool {
        self.household(home)
            .into_iter()
            .any(|j| !self.is_child(j) && self.s.data.people[j].age < 68)
    }

    /// The door this resident would dig now, whom it is for when it is not
    /// their own, and how much it wants doing.
    pub(crate) fn dig_offer(&self, i: Id) -> Option<(Id, Option<Id>, i32)> {
        let memo = self.snow_memo();
        if memo.depth < DIG_FROM_CM || self.snowed_in(i) {
            return None;
        }
        let p = &self.s.data.people[i];
        if self.is_child(i) || p.age >= 68 {
            return None;
        }
        let deep = (memo.depth as i32).min(60);
        if self.door_buried(p.home) {
            return Some((p.home, None, 170 + deep));
        }
        // Their own door is clear. Is there one nearby nobody can dig?
        let local = self.s.data.district(p.home);
        let mut best: Option<(Id, Id, i32)> = None;
        for q in self.active_residents() {
            // A house with nobody fit to dig holds only the old and the young.
            if (!self.is_child(q.id) && q.age < 68)
                || q.machine.is_some()
                || q.home == p.home
                || self.s.data.district(q.home) != local
                || best.is_some_and(|(home, ..)| home == q.home)
                || self.household_can_dig(q.home)
                || !self.door_buried(q.home)
            {
                continue;
            }
            // Somebody already at it is enough.
            if self.present[q.home]
                .iter()
                .any(|&j| self.digging(j) && self.get(j).room == q.home)
            {
                continue;
            }
            let want = 60 + deep / 2 + self.regard(i, q.id).clamp(-30, 40) + p.community / 2;
            if best.is_none_or(|(_, _, w)| want > w) {
                best = Some((q.home, q.id, want));
            }
        }
        best.filter(|&(.., want)| want >= 80)
            .map(|(home, member, want)| (home, Some(member), want))
    }

    /// Whether a resident is at work with a shovel.
    pub fn digging(&self, j: Id) -> bool {
        let a = self.get(j);
        a.act == Personal
            && a.chore_run
                .is_some_and(|k| self.s.data.chores[k].kind == DIG_KIND)
    }

    /// Whether a resident is rolling a snow figure.
    pub fn rolling_snow(&self, j: Id) -> bool {
        let a = self.get(j);
        a.act == Personal
            && a.chore_run
                .is_some_and(|k| self.s.data.chores[k].kind == FIGURE_KIND)
    }

    /// A dig has reached its door. Returns why it cannot go on.
    pub(crate) fn begin_dig(&self, here: Id) -> Option<String> {
        (!self.door_buried(here)).then(|| "the door was already dug out".into())
    }

    /// The digging is done: the door is clear, and a neighbour's door is a
    /// favour done.
    pub(crate) fn settle_dig(&mut self, i: Id, here: Id) -> String {
        let now = self.s.clock.now;
        let cm = self.town_snow_cm().round() as i32;
        self.s.upkeep.entry(here).or_default().dug = Some((i, now));
        let home = self.s.data.people[i].home;
        if here == home {
            return format!("dug the door out of {cm} cm of snow");
        }
        let household = self.household(here);
        let Some(&helped) = household
            .iter()
            .max_by_key(|&&j| (self.s.data.people[j].age, std::cmp::Reverse(j)))
        else {
            return format!("dug out an empty house's door, {cm} cm deep");
        };
        let cause = self.log(
            i,
            "household",
            "snow",
            Some(helped),
            format!(
                "{} dug {}'s door out of the snow, {cm} cm deep, because nobody in that house could",
                self.s.data.people[i].name, self.s.data.people[helped].name
            ),
            Payload::Failure,
            vec![],
        );
        self.fabric_owe(helped, i, 4);
        self.owe_favour(helped, i, "digging the door out of the snow", cause);
        format!(
            "dug {}'s door out of {cm} cm of snow",
            self.s.data.people[helped].name
        )
    }

    /// The snow-figure chore and how much this resident wants to build one
    /// by their door now: children after school and on free days, grown-ups
    /// when the mood takes them, which is not often.
    pub(crate) fn figure_offer(&self, i: Id) -> Option<(Id, i32)> {
        let memo = self.snow_memo();
        if memo.depth < FIGURE_FROM_CM || self.weather().precip || self.snowed_in(i) {
            return None;
        }
        let data = &self.s.data;
        let k = data.chores.iter().position(|c| c.kind == FIGURE_KIND)?;
        let c = &data.chores[k];
        let p = &data.people[i];
        let a = self.get(i);
        let now = self.s.clock.now;
        let minute = now % 1440;
        if p.machine.is_some()
            || a.task.is_some()
            || a.hunger >= 300
            || a.fatigue > 850
            || minute < c.from
            || minute + c.minutes > c.until
            || a.chores.get(&k).is_some_and(|&(_, last)| now < last + 720)
        {
            return None;
        }
        let child = self.is_child(i);
        if child {
            if !self.free_day() && minute < crate::school::HOME_TIME {
                return None;
            }
        } else if self.on_shift(i) || draw(self.s.seed, 8811 + i, now / 1440) % 100 >= 6 {
            return None;
        }
        let want = match self.s.snow_figures.iter().find(|f| f.home == p.home) {
            // One figure a home; two others in the house may add to it.
            Some(f) if f.by == i || f.helpers.contains(&i) || f.helpers.len() >= 2 => return None,
            Some(_) => {
                if child { 130 } else { 70 }
            }
            None => {
                if child { 180 } else { 95 }
            }
        };
        Some((k, want))
    }

    /// The figure is built, or added to.
    pub(crate) fn settle_figure(&mut self, i: Id) -> String {
        let now = self.s.clock.now;
        let home = self.s.data.people[i].home;
        if let Some(f) = self.s.snow_figures.iter_mut().find(|f| f.home == home) {
            f.helpers.push(i);
            let by = f.by;
            return format!(
                "gave {}'s snow figure something to wear",
                self.s.data.people[by].name
            );
        }
        self.s.snow_figures.push(SnowFigure {
            home,
            by: i,
            built: now,
            snow_until: now,
            helpers: vec![],
        });
        "built a snow figure by the door".into()
    }

    /// Once a sample: figures remember the snow, and go a day after it has.
    pub(crate) fn thaw_figures(&mut self) {
        if self.s.snow_figures.is_empty() {
            return;
        }
        let now = self.s.clock.now;
        let lying = self.town_snow_cm() > 0.5;
        self.s.snow_figures.retain_mut(|f| {
            if lying {
                f.snow_until = now;
            }
            now < f.snow_until + FIGURE_LINGERS
        });
    }

    /// The towns under snow as they stand now. Empty of doors when nothing
    /// lies, so a green day costs nothing.
    pub fn snow_scene(&self) -> SnowScene {
        let memo = self.snow_memo();
        let mut doors = vec![];
        if memo.depth >= 1. {
            let mut homes: Vec<Id> = self
                .active_residents()
                .filter(|p| p.machine.is_none())
                .map(|p| p.home)
                .collect();
            homes.sort_unstable();
            homes.dedup();
            doors = homes
                .into_iter()
                .map(|home| Door {
                    home,
                    dug: self.upkeep(home).dug.filter(|_| !self.door_buried(home)),
                })
                .collect();
        }
        SnowScene {
            cm: memo.depth as f32,
            doors,
            figures: self.s.snow_figures.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cold_snap_leaves_real_snow_in_town_and_it_goes_again() {
        let sim = Sim::new(42, 40);
        let deepest = (0..365u64)
            .map(|d| sim.snow_cm_at(d * 1440 + 720, 0.))
            .fold(0., f64::max);
        assert!(deepest >= 50., "the worst storm of the year left {deepest} cm");
        assert!(deepest <= crate::conditions::SNOW_DEEPEST_CM);
        let summer = (150..250u64).all(|d| sim.snow_cm_at(d * 1440 + 720, 0.) == 0.);
        assert!(summer, "no snow lies in summer");
        let white = (0..365u64)
            .filter(|d| sim.snow_cm_at(d * 1440 + 720, 0.) > 3.)
            .count();
        assert!((8..150).contains(&white), "{white} white days in the year");
    }

    #[test]
    fn people_dig_their_doors_out_after_a_fall() {
        // Seed 42's first cold snap breaks on day 5 and leaves about a foot.
        let mut sim = Sim::new(42, 60);
        sim.advance(6 * 1440 + 720);
        assert!(sim.town_snow_cm() >= DIG_FROM_CM, "{} cm", sim.town_snow_cm());
        sim.advance(8 * 1440);
        let diggers: BTreeSet<Id> = sim
            .state()
            .upkeep
            .values()
            .filter_map(|u| u.dug.map(|(who, _)| who))
            .collect();
        assert!(!diggers.is_empty(), "nobody dug a door out in two days");
        for &who in &diggers {
            assert!(!sim.is_child(who), "children do not dig doors out");
        }
    }
}
