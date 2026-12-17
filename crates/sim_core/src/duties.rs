//! What a shift is spent on. The island authors the kinds of work a workplace
//! has; the resident picks one with their own roll when the shift begins. The
//! pick decides how long the shift runs, how hard it is on the body and how it
//! is told. It never decides what the shift produces: production does that.

use super::*;

impl Sim {
    /// The duty a resident would begin now at their workplace, if it has any.
    /// A duty is open to the posted roles, in its hours, and never the same one
    /// twice running while another is on offer.
    pub(super) fn pick_duty(&self, i: Id, work: Id) -> Option<Id> {
        let now = self.s.clock.now;
        let minute = now % 1440;
        let role = self.s.data.people[i].role.to_lowercase();
        let last = self.get(i).duty;
        let at_work: Vec<Id> = (0..self.s.data.duties.len())
            .filter(|&k| self.s.data.duties[k].room == work)
            .collect();
        let open = |k: &Id| {
            let d = &self.s.data.duties[*k];
            (d.from..d.until).contains(&minute)
                && (d.roles.is_empty() || d.roles.iter().any(|r| *r == role))
        };
        let mut fits: Vec<Id> = at_work.iter().copied().filter(open).collect();
        if fits.len() > 1 {
            fits.retain(|k| Some(*k) != last);
        }
        if fits.is_empty() {
            // The hour or the post fits none of them: any duty at the
            // workplace is better than none, but not the one just done.
            fits = at_work
                .iter()
                .copied()
                .filter(|k| Some(*k) != last)
                .collect();
            if fits.is_empty() {
                fits = at_work;
            }
        }
        if fits.is_empty() {
            return None;
        }
        Some(fits[(draw(self.s.seed, i, now) % fits.len() as u64) as usize])
    }

    /// Record the shift just worked as one told thing.
    pub(super) fn log_duty(&mut self, i: Id, minutes: u64) {
        let Some(k) = self.get(i).duty else { return };
        let (line, name) = {
            let d = &self.s.data.duties[k];
            (d.line.clone(), d.name.clone())
        };
        let who = self.s.data.people[i].name.clone();
        self.log(
            i,
            "work",
            "duty",
            None,
            format!("{who} {line} ({name}, {minutes} min)"),
            Payload::Duty { duty: k, minutes },
            vec![],
        );
    }

    /// Strain percent of an ordinary shift's for the shift just worked.
    pub(super) fn duty_effort(&self, i: Id) -> i32 {
        self.get(i)
            .duty
            .map_or(100, |k| self.s.data.duties[k].effort)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_workplace_has_a_variety_of_duties() {
        let sim = Sim::new(42, VILLAGE);
        let d = &sim.s.data;
        let mut jobs: Vec<Id> = d.people.iter().map(|p| p.job).collect();
        jobs.sort();
        jobs.dedup();
        for job in jobs {
            let at: Vec<_> = d.duties.iter().filter(|x| x.room == job).collect();
            let mut stances: Vec<_> = at.iter().map(|x| x.stance.as_str()).collect();
            stances.sort();
            stances.dedup();
            assert!(
                at.len() >= 4,
                "{} has {} duties",
                d.rooms[job].key,
                at.len()
            );
            assert!(
                stances.len() >= 3,
                "{} has stances {stances:?}",
                d.rooms[job].key
            );
            // Something is always open to anyone posted there at any hour.
            for hour in (0..1440).step_by(60) {
                assert!(
                    at.iter()
                        .any(|x| x.roles.is_empty() && (x.from..x.until).contains(&hour)),
                    "{} has no open duty at minute {hour}",
                    d.rooms[job].key
                );
            }
        }
    }

    #[test]
    fn a_duty_is_never_repeated_back_to_back_and_belongs_to_the_workplace() {
        let mut sim = Sim::new(42, VILLAGE);
        let p = sim.s.data.people[0].clone();
        let mut previous = None;
        for t in 0..40u64 {
            sim.s.clock.now = 400 + t * 7;
            let duty = sim.pick_duty(p.id, p.job).expect("workplace has duties");
            assert_ne!(Some(duty), previous);
            assert_eq!(sim.s.data.duties[duty].room, p.job);
            sim.edit(p.id).duty = Some(duty);
            previous = Some(duty);
        }
    }

    #[test]
    fn heavy_duties_tire_more_than_desk_duties() {
        let sim = Sim::new(42, VILLAGE);
        let d = &sim.s.data;
        let effort = |s: &str| {
            let v: Vec<_> = d.duties.iter().filter(|x| x.stance == s).collect();
            v.iter().map(|x| x.effort).sum::<i32>() / v.len() as i32
        };
        assert!(effort("carry") > effort("rounds"));
        assert!(effort("rounds") > effort("desk"));
    }
}
