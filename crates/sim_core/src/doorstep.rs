//! Out of doors at home.
//!
//! A home is a refuge from the weather, and when there is no weather to
//! take refuge from, its people come out of it. Whoever is at home with
//! something to do that can be done in the open does it there: the dust is
//! swept out over the step, the washing is pegged out, the mending and the
//! tools are taken to the bench by the door, and the knitting, the carving
//! or the borrowed comic goes out to the step with whoever would otherwise
//! have sat at the table with it. Someone with nothing to do at all may
//! simply sit out and watch the lane.
//!
//! Nothing here is decided or stored. It is read off what the resident is
//! already doing and what the sky is doing, so rain, a rising wind, a cold
//! hour or the dusk sends everyone back in, and a fine afternoon fills the
//! yards. Fur makes an islander slower to feel the cold than a mainlander,
//! not proof against it.
use super::*;

/// What someone at home has taken out of doors.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Doorstep {
    /// The end of a sweep: the dust goes out over the step.
    Sweep,
    /// The end of a wash: the linen goes on the line.
    PegOut,
    /// Household mending, done sitting by the door.
    Mend,
    /// Tools oiled and whetted by the door.
    Tools,
    /// A pastime of the hands or the eyes, taken out to the step.
    Handwork(Id),
    /// An idle hour spent seeing to the yard: whatever stands in it.
    Potter,
    /// Nothing at all: sitting out, watching the lane.
    Air,
    /// A talk between two people of the house, or with a caller, had out
    /// by the door instead of in the room.
    Word,
    /// Out at the shed with a hammer, boarding up the hole the delivery
    /// bot left, with the bot holding the boards (`bot_shed`).
    Patch,
}

impl Doorstep {
    /// Done sitting down.
    pub fn seated(self) -> bool {
        matches!(self, Self::Mend | Self::Tools | Self::Handwork(_) | Self::Air)
    }
}

/// Pastimes that need nothing but the hands and the light.
const PORTABLE: [&str; 6] = ["carving", "crochet", "knitting", "sewing", "poetry", "comics"];

/// How far below a body's comfortable temperature it will still sit out.
const HARDY: i32 = 17;
/// Wind, in km/h, that takes the washing and the pleasure with it.
const BLOWN: u64 = 50;
/// Lying snow, in centimetres, that buries the step.
const BURIED: f64 = 4.;

impl Sim {
    /// Whether the island's sky lets anyone sit out at all this minute.
    pub(crate) fn sitting_sky(&self) -> bool {
        let w = self.weather();
        let light = self.daylight();
        let minute = (self.s.clock.now % 1440) as u32;
        let lit = match (light.sunrise, light.sunset) {
            (Some(rise), Some(set)) => (rise + 20..set + 10).contains(&minute),
            // The midnight sun keeps ordinary hours; the polar night has none.
            _ => light.hours > 12. && (420..1320).contains(&minute),
        };
        lit && !w.precip && w.wind_kmh < BLOWN
    }

    /// Whether the air is warm enough for this resident's body.
    pub(crate) fn hardy_enough(&self, i: Id) -> bool {
        let p = &self.s.data.people[i];
        self.weather().celsius + HARDY >= self.s.data.bodies[p.body].ideal && !self.snowed_in(i)
    }

    /// Everyone's doorstep at once, for a reader that wants the whole
    /// island every frame: the sky is looked at once, and the lying snow
    /// once for each height that homes stand at.
    pub fn doorsteps(&self) -> Vec<Option<Doorstep>> {
        let n = self.agents.len();
        // A hole in the wall does not wait for the weather.
        let patching = |i: Id| self.shed_mender(i).map(|_| Doorstep::Patch);
        if !self.sitting_sky() {
            return (0..n).map(patching).collect();
        }
        let mut clear = std::collections::BTreeMap::new();
        (0..n)
            .map(|i| {
                if let Some(patch) = patching(i) {
                    return Some(patch);
                }
                let what = self.doorstep_task(i)?;
                let z = self.s.data.rooms[self.get(i).room].z;
                let open = *clear
                    .entry((z / 25.).round() as i64)
                    .or_insert_with(|| self.snow_cm(z) < BURIED);
                (open && self.hardy_enough(i)).then_some(what)
            })
            .collect()
    }

    /// What this resident has taken out of doors at home right now, if the
    /// hour and the sky allow it. The Preview decides where in the yard.
    pub fn doorstep(&self, i: Id) -> Option<Doorstep> {
        if self.shed_mender(i).is_some() {
            return Some(Doorstep::Patch);
        }
        let what = self.doorstep_task(i)?;
        let z = self.s.data.rooms[self.get(i).room].z;
        (self.sitting_sky() && self.hardy_enough(i) && self.snow_cm(z) < BURIED).then_some(what)
    }

    /// What the resident is doing at home that could be done outside.
    fn doorstep_task(&self, i: Id) -> Option<Doorstep> {
        let p = &self.s.data.people[i];
        let a = self.get(i);
        let now = self.s.clock.now;
        let grown = |k: Id| {
            let q = &self.s.data.people[k];
            q.is_active() && q.machine.is_none() && q.born_at.is_none()
        };
        if !grown(i) || !(a.start..a.end).contains(&now) {
            return None;
        }
        // The same person is not out every day: some days the step calls
        // and some days the stove does, and the sociable are out more.
        let day = now / 1440;
        let fancy_of = |k: Id| (draw(self.s.seed, k, day ^ 0xd005) % 100) as i32;
        let fancy = fancy_of(i);
        if a.act == Talk {
            // A word at the door: at the home of either, when either of
            // them is one for the open air today and both can stand it.
            let j = a.partner?;
            let b = self.get(j);
            let keen = |k: Id| fancy_of(k) < 30 + self.s.data.people[k].social / 3;
            let at_home = p.home == a.room || self.s.data.people[j].home == a.room;
            return (grown(j)
                && at_home
                && b.room == a.room
                && b.act == Talk
                && b.partner == Some(i)
                && (keen(i) || keen(j))
                && self.hardy_enough(j))
            .then_some(Doorstep::Word);
        }
        if a.room != p.home || a.partner.is_some() {
            return None;
        }
        let late = (now - a.start) * 100 >= (a.end - a.start) * 62;
        match a.act {
            Personal => {
                if let Some(k) = a.chore_run {
                    return match self.s.data.chores[k].kind.as_str() {
                        "sweep" if late => Some(Doorstep::Sweep),
                        "wash" if late && self.s.data.chores[k].key == "wash-linen" => {
                            Some(Doorstep::PegOut)
                        }
                        "mend" if fancy < 80 => Some(Doorstep::Mend),
                        "maintain" if fancy < 80 => Some(Doorstep::Tools),
                        _ => None,
                    };
                }
                match a.session {
                    Some(h) => (PORTABLE.contains(&self.s.data.hobby(h).key.as_str())
                        && fancy < 45 + p.social / 3)
                        .then_some(Doorstep::Handwork(h)),
                    // An idle hour at home: on some days the yard wants
                    // seeing to, on others the step is enough.
                    None => (fancy < 25 + p.social / 3).then_some(if fancy % 2 == 0 {
                        Doorstep::Potter
                    } else {
                        Doorstep::Air
                    }),
                }
            }
            // Resting, but not dropping: the tired sit by the stove.
            Rest => (a.fatigue < 420 && a.cold <= 0 && fancy < 20 + p.social / 3)
                .then_some(Doorstep::Air),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn people_come_out_by_day_and_nobody_sits_out_in_the_dark_or_the_rain() {
        let mut sim = Sim::new(42, VILLAGE);
        let mut out = 0;
        let mut kinds = std::collections::BTreeSet::new();
        let mut seen = vec![];
        for minute in (1440..1440 * 8).step_by(10) {
            sim.advance(minute);
            let w = sim.weather();
            let light = sim.daylight();
            let all = sim.doorsteps();
            for (i, what) in all.iter().enumerate() {
                // The whole-island read and the single read agree.
                assert_eq!(*what, sim.doorstep(i), "{minute} resident {i}");
                let Some(what) = *what else { continue };
                out += 1;
                kinds.insert(format!("{what:?}").split('(').next().unwrap().to_string());
                let a = sim.get(i);
                if what == Doorstep::Word {
                    // Both of a pair are out, or neither.
                    assert_eq!(all[a.partner.unwrap()], Some(Doorstep::Word), "{minute} {i}");
                } else {
                    assert_eq!(a.room, sim.state().data.people[i].home);
                }
                assert!(!w.precip && w.wind_kmh < BLOWN, "{minute}: out in {w:?}");
                let m = (minute % 1440) as u32;
                assert!(m > light.sunrise.unwrap() && m < light.sunset.unwrap() + 10, "{minute}");
                if let Doorstep::Handwork(h) = what {
                    assert_eq!(a.session, Some(h));
                }
            }
            seen.push(all);
        }
        assert!(out > 40, "only {out} sightings in a week");
        assert!(kinds.len() >= 3, "only {kinds:?} done outside");
        // Reading changes nothing: the same week again, unread until the end.
        let mut again = Sim::new(42, VILLAGE);
        again.advance(1440 * 8 - 10);
        assert_eq!(again.doorsteps(), *seen.last().unwrap());
    }
}
