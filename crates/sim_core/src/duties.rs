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

    /// The pair of hands a duty belongs to: the first resident posted to its
    /// workplace whose own role the duty names. A duty that names no role is
    /// open to anyone posted there, so it is nobody's to be covered.
    pub(super) fn duty_owner(&self, k: Id) -> Option<Id> {
        let d = &self.s.data.duties[k];
        if d.roles.is_empty() {
            return None;
        }
        (0..self.s.data.people.len()).find(|&j| {
            let p = &self.s.data.people[j];
            p.machine.is_none()
                && p.job == d.room
                && d.roles.iter().any(|r| *r == p.role.to_lowercase())
        })
    }

    /// The hands a duty's owner has gone away from: they stand in another
    /// settlement than the place the duty is done at, and the way back to it is
    /// the cape road or the water. This is the island's own `district`, the same
    /// one a walk is planned across and a delivery is asked across.
    fn owner_away(&self, j: Id, work: Id) -> bool {
        self.s.data.district(self.get(j).room) != self.s.data.district(work)
    }

    /// The duty this pair of hands takes over on the minute their own shift
    /// begins at the place it is done at: the hands the duty belongs to are away
    /// from that place and cannot come to it, and these hands are qualified for
    /// it by the very role it names - the same list, the same hour and the same
    /// workplace `pick_duty` offers a duty by. `None` while the duty's own hands
    /// are in the settlement it is done at. Nothing is asked of anybody, nobody
    /// is called in on their day off, and no shift is worked twice: the hands
    /// away work nothing on the minutes they are away.
    pub(super) fn cover_duty(&mut self, i: Id, work: Id) -> Option<Id> {
        let now = self.s.clock.now;
        let minute = now % 1440;
        let role = self.s.data.people[i].role.to_lowercase();
        let covered = (0..self.s.data.duties.len()).find(|&k| {
            let d = &self.s.data.duties[k];
            d.room == work
                && !d.roles.is_empty()
                && (d.from..d.until).contains(&minute)
                && d.roles.iter().any(|r| *r == role)
                && self
                    .duty_owner(k)
                    .is_some_and(|j| j != i && self.owner_away(j, work))
        })?;
        let owner = self.duty_owner(covered)?;
        let (who, name, room, for_whom) = (
            self.s.data.people[i].name.clone(),
            self.s.data.duties[covered].name.clone(),
            self.s.data.rooms[work].name.clone(),
            self.s.data.people[owner].name.clone(),
        );
        self.s.stats.covered += 1;
        self.edit(i).duty = Some(covered);
        self.log(
            i,
            "work",
            "covered",
            Some(owner),
            format!("{who} kept the {name} at the {room} in {for_whom}'s absence"),
            Payload::Cover {
                duty: covered,
                owner,
                room: work,
            },
            vec![],
        );
        Some(covered)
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

    /// The lamp is kept by the keeper who covers for the one over the cape. One
    /// authored duty (`light-tower-lamp`, which names the hands that do it by
    /// role), the pair of hands it belongs to standing in Lantern Bay while the
    /// shift begins in the tower, and the one pair of hands the very roles the
    /// duty names qualify working it in their place. The proof is of who is
    /// assigned: the lamp duty stands in that keeper's keeping on the minute the
    /// shift begins, is told once as cover for that named keeper, is worked as
    /// that duty's own shift, and is worked by nobody else - and the same shift
    /// with the head keeper standing at his own light is nobody's to cover.
    #[test]
    fn the_lamp_is_kept_by_the_keeper_that_covers_for_the_one_away() {
        /// The minute of the day the shift begins at, and the authored lamp duty
        /// is open at - it names no hour, so it is open all day.
        const AT: u64 = 9 * 60;
        /// The light on that morning, with the hands the lamp belongs to stood in
        /// `owner_in` and the relief keeper stood in the tower. Nothing is walked
        /// anywhere for the fixture: the two keepers are put where the shift and
        /// the absence need them, and no shift is worked before it.
        fn the_light_on_the_morning(owner_in: Id) -> (Sim, Id, Id, Id, Id) {
            let mut sim = Sim::new(42, VILLAGE);
            let tower = crate::tests::room(&sim.s.data, "light-tower");
            let lamp = (0..sim.s.data.duties.len())
                .find(|&k| sim.s.data.duties[k].key == "light-tower-lamp")
                .expect("the authored lamp duty");
            let owner = sim.duty_owner(lamp).expect("the lamp is somebody's duty");
            let peer = (0..sim.s.data.people.len())
                .find(|&j| j != owner && sim.s.data.people[j].job == tower)
                .expect("a second pair of hands posted to the tower");
            sim.s.clock.now = AT;
            crate::tests::relocate(&mut sim, owner, owner_in);
            crate::tests::relocate(&mut sim, peer, tower);
            // The keeper the lamp belongs to is kept where they are stood for the
            // whole of the shift: not walked anywhere, and not woken by a minute
            // of their own day that has already gone by.
            let sitting = sim.get(owner).end;
            sim.s.clock.queue.remove(&(sitting, owner));
            let a = sim.edit(owner);
            a.act = Rest;
            a.start = AT;
            a.end = AT + 600;
            sim.s.clock.queue.insert((AT + 600, owner));
            (sim, tower, lamp, owner, peer)
        }
        let bay = {
            let sim = Sim::new(42, VILLAGE);
            crate::tests::room(&sim.s.data, "bay-pier-walk")
        };
        let (mut sim, tower, lamp, owner, peer) = the_light_on_the_morning(bay);
        let role = |i: Id| sim.s.data.people[i].role.to_lowercase();
        let told = |sim: &Sim| {
            sim.s
                .events
                .iter()
                .filter(|e| e.system == "work" && e.kind == "covered")
                .cloned()
                .collect::<Vec<_>>()
        };
        // The premise, read off the content the island ships: the duty names the
        // hands it belongs to by role, the owner is one of them, this peer is
        // qualified for it by that same list, and both are posted to the very
        // room it is done at.
        let names = &sim.s.data.duties[lamp].roles;
        assert!(
            names.contains(&role(owner)) && names.contains(&role(peer)),
            "the lamp duty names {names:?}: {} and {}",
            role(owner),
            role(peer)
        );
        assert_eq!(
            (sim.s.data.people[owner].job, sim.s.data.people[peer].job),
            (tower, tower),
            "both pairs of hands are posted to the tower the lamp is kept at"
        );
        // Who is assigned before the shift begins: the lamp is the owner's duty,
        // the peer works no shift, and nothing has been covered.
        assert_eq!(sim.get(peer).duty, None, "the relief keeps no shift yet");
        assert_eq!(sim.s.stats.covered, 0, "and no duty is covered");
        assert!(told(&sim).is_empty(), "and nothing has been told");
        // The owner is away from the light: they stand in another settlement
        // than the tower stands in, and the way back is the cape road.
        assert_ne!(
            sim.s.data.district(sim.get(owner).room),
            sim.s.data.district(tower),
            "the keeper the lamp belongs to is over the cape"
        );
        // The relief's own shift begins in the tower on this minute.
        sim.run_plan(
            peer,
            Plan {
                packed: None,
                errand: None,
                act: Act::Work,
                to: tower,
                peer: None,
                score: 1,
            },
        );
        // Who is assigned, on the minute the shift begins: that duty, in those
        // hands, told once by the pair of hands that took it on.
        assert_eq!(
            sim.get(peer).duty,
            Some(lamp),
            "the relief keeper is assigned the lamp"
        );
        let cover = told(&sim);
        assert_eq!(cover.len(), 1, "one cover, told once: {cover:?}");
        let Payload::Cover {
            duty,
            owner: kept_for,
            room,
        } = cover[0].payload.clone()
        else {
            panic!("the cover is told as its own typed event: {:?}", cover[0]);
        };
        assert_eq!(
            (duty, kept_for, room),
            (lamp, owner, tower),
            "the cover names that duty, that keeper and that place"
        );
        assert_eq!(
            (cover[0].actor, cover[0].peer, cover[0].time),
            (peer, Some(owner), AT),
            "it is told by the hands that took it on, on the minute their shift begins"
        );
        assert_eq!(sim.s.stats.covered, 1, "and counted once");
        println!(
            "keeper {peer} kept the lamp from m{AT}: {}",
            cover[0].detail
        );
        // The consequence is the duty's own shift: the lamp's own hours, and the
        // shift told as the duty it was spent on.
        let minutes = sim.s.data.duties[lamp].minutes;
        let end = sim.get(peer).end;
        assert_eq!(end - AT, minutes, "the shift runs the lamp's own hours");
        sim.advance(end + 1);
        sim.check();
        let worked: Vec<_> = sim
            .s
            .events
            .iter()
            .filter(|e| e.system == "work" && e.kind == "duty" && e.actor == peer)
            .collect();
        assert_eq!(worked.len(), 1, "one shift, one telling: {worked:?}");
        let Payload::Duty {
            duty: kept,
            minutes: spent,
        } = worked[0].payload.clone()
        else {
            panic!(
                "the covered shift is told as the duty it was spent on: {:?}",
                worked[0]
            );
        };
        assert_eq!(
            (kept, spent),
            (lamp, minutes),
            "the shift the island tells is the lamp duty, at the lamp's own length"
        );
        // One pair of hands, not two: the duty was worked once on the minutes its
        // own hands were over the cape, and by that pair alone.
        assert_eq!(sim.s.stats.covered, 1, "and no second cover is counted");
        assert!(
            told(&sim)
                .iter()
                .all(|e| (e.actor, e.peer) == (peer, Some(owner))),
            "the lamp is covered by that one pair of hands and by nobody else"
        );
        assert!(
            sim.s
                .events
                .iter()
                .all(|e| !(e.system == "work" && e.kind == "duty" && e.actor == owner)),
            "the keeper the lamp belongs to keeps no shift at the light while they are away"
        );
        // And it is the absence that opens the shift, not the pair of keepers:
        // the same morning, the same tower, the head keeper stood at his own lamp
        // - and the relief's shift is the island's own pick, untouched.
        let (mut standing, tower, _lamp, owner, peer) = the_light_on_the_morning(tower);
        let own = standing
            .pick_duty(peer, tower)
            .expect("the tower has duties to offer");
        standing.run_plan(
            peer,
            Plan {
                packed: None,
                errand: None,
                act: Act::Work,
                to: tower,
                peer: None,
                score: 1,
            },
        );
        assert_eq!(
            standing.s.data.district(standing.get(owner).room),
            standing.s.data.district(tower),
            "the keeper the lamp belongs to is stood at the light"
        );
        assert_eq!(
            standing.get(peer).duty,
            Some(own),
            "with their own hands at the lamp, the relief works the duty the island offers them"
        );
        assert_eq!(standing.s.stats.covered, 0, "and nothing is covered");
        assert!(
            standing
                .s
                .events
                .iter()
                .all(|e| e.system != "work" || e.kind != "covered"),
            "and no cover is told"
        );
        // How often the island reaches this on its own, with nothing set up for
        // it: the same rule, a second seed, a fortnight. Measured and recorded
        // here, not promised anywhere.
        let mut island = Sim::new(7, VILLAGE);
        island.advance(14 * 1440);
        println!(
            "  a second seed, a fortnight: {} shifts kept in a duty's owner's absence",
            island.s.stats.covered
        );
    }
}
