//! What a shift is spent on. The island authors the kinds of work a workplace
//! has; the resident picks one with their own roll when the shift begins. The
//! pick decides how long the shift runs, how hard it is on the body and how it
//! is told. At the smokehouse, production checks whether the worker spent
//! the shift salting the catch.

use super::*;

const NET_DUTY: &str = "reach-cooperative-nets";

impl Sim {
    /// The duty a resident would begin now at their workplace, if it has any.
    /// A duty is open to the posted roles, in its hours, and never the same one
    /// twice running while another is on offer.
    pub(super) fn pick_duty(&self, i: Id, work: Id) -> Option<Id> {
        self.pick_duty_except(i, work, None)
    }

    pub(super) fn begin_duty(&mut self, i: Id, work: Id) -> Option<Id> {
        let normal = self.pick_duty(i, work);
        // A stocked bench takes precedence over routine tally and rack upkeep.
        let normal = if self.s.data.rooms[work].key == "kitt-smokehouse"
            && self.smokehouse_delay().is_none()
        {
            self.s
                .data
                .duties
                .iter()
                .position(|d| d.room == work && d.key == production::KITT_SALTING)
                .or(normal)
        } else {
            normal
        };
        if normal.is_some_and(|k| self.s.data.duties[k].key == production::KITT_SALTING)
            && let Some(reason) = self.smokehouse_delay()
        {
            let tally = self
                .s
                .data
                .duties
                .iter()
                .position(|d| d.key == "kitt-smokehouse-book");
            self.log(
                i,
                "production",
                "curing delayed",
                None,
                format!(
                    "{} switched to the smokehouse tally because {reason}.",
                    self.s.data.people[i].name
                ),
                Payload::Failure,
                vec![],
            );
            return tally;
        }
        if let Some(counter) = normal.filter(|&k| self.s.data.duties[k].key == "kitt-store-counter")
            && self.island_store_short_of_salt(work)
        {
            let other = self.pick_duty_except(i, work, Some(counter));
            let detail = other.map_or_else(
                || "left the salt counter closed because the Island store shelf was empty".into(),
                |duty| {
                    format!(
                        "switched to {} because the Island store salt shelf was empty",
                        self.s.data.duties[duty].name.to_lowercase()
                    )
                },
            );
            self.log(
                i,
                "freight",
                "shop shortage",
                None,
                detail,
                Payload::Failure,
                vec![],
            );
            return other;
        }

        if let Some(counter) = normal.filter(|&k| self.s.data.duties[k].key == supply::SALT_COUNTER)
            && self
                .s
                .missed_freight
                .as_ref()
                .is_some_and(|miss| miss.delivery.is_none())
            && self.salt_counter_empty(work)
        {
            let other = self.pick_duty_except(i, work, Some(counter));
            self.record_salt_shift(i, work, other);
            return other;
        }
        if normal.is_some_and(|k| self.s.data.duties[k].key == supply::SALT_COUNTER) {
            self.record_salt_recovery(i, work);
        }
        normal
    }

    pub(super) fn prepare_duty(&mut self, i: Id, room: Id) -> Minute {
        let duty = self.begin_duty(i, room);
        self.edit(i).duty = duty;
        if let Some(duty) = duty {
            self.note_workshop_restart(i, duty);
        }
        if self.second_shift_host(i) != Some(room) {
            self.take_duty_tool(i, room);
        }
        duty.map_or(100, |k| self.s.data.duties[k].minutes)
    }

    fn pick_duty_except(&self, i: Id, work: Id, excluded: Option<Id>) -> Option<Id> {
        let now = self.s.clock.now;
        let minute = now % 1440;
        let role = self.s.data.people[i].role.to_lowercase();
        let last = self.get(i).duty;
        let at_work: Vec<Id> = (0..self.s.data.duties.len())
            .filter(|&k| {
                let duty = &self.s.data.duties[k];
                Some(k) != excluded
                    && duty.room == work
                    && self.duty_has_power(&duty.key)
                    && (duty.key != NET_DUTY || self.net_bench_has_inputs(i, work))
                    // Unloading freight is never an ordinary shift: it is
                    // begun only by the hand who walks a real consignment in
                    // (`supply::stack`), so no shift claims bags that are not there.
                    && duty.key != supply::FREIGHT_DUTY
                    // These legacy duties have no vessel reserved to the shed.
                    && !matches!(duty.key.as_str(), "kitt-boatshed-haul" | "kitt-boatshed-hull")
                    && (duty.key != "kitt-boatshed-mend"
                        || !self.present[work].iter().any(|&peer| {
                            peer != i && self.get(peer).act == Act::Work
                                && self.get(peer).duty == Some(k)
                        }))
            })
            .collect();
        let open = |k: &Id| {
            let d = &self.s.data.duties[*k];
            (d.from..d.until).contains(&minute)
                && (d.roles.is_empty() || d.roles.iter().any(|r| *r == role))
        };
        let mut fits: Vec<Id> = at_work.iter().copied().filter(open).collect();
        if self.s.data.rooms[work].key == power::WORKSHOP
            && self.workshop_has_backlog()
            && let Some(&duty) = fits
                .iter()
                .find(|&&k| power::workshop_powered_duty(&self.s.data.duties[k].key))
        {
            return Some(duty);
        }
        // Reopen the counter at the first eligible shift after the retry.
        // Until someone actually starts serving, the delivered stock is only shelf stock.
        if self.salt_counter_waiting_to_reopen(work)
            && let Some(&counter) = fits
                .iter()
                .find(|&&k| self.s.data.duties[k].key == supply::SALT_COUNTER)
        {
            return Some(counter);
        }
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

    /// The duty's usable tool and its holder, if it is out of the cabinet.
    /// Reads the live thing store, not the `things()` save snapshot: that is
    /// only refreshed when a run ends, so mid-run reads would depend on how
    /// the run was chunked.
    pub fn duty_tool_custody(&self, i: Id, duty: Id) -> Option<(Id, Id)> {
        let duty = &self.s.data.duties[duty];
        let item = duty.tool?;
        self.things
            .serials()
            .into_iter()
            .filter(|&t| self.thing_item(t) == Some(item))
            .filter_map(|t| self.things.record(t))
            .filter(|tool| tool.owner == Owner::Workplace(duty.room) && tool.left > 0)
            .filter_map(|tool| match tool.place {
                Place::Carried(holder) => Some(holder),
                _ => None,
            })
            .min_by_key(|&holder| holder != i)
            .map(|holder| (item, holder))
    }

    /// Record the shift just worked as one told thing.
    pub(super) fn log_duty(&mut self, i: Id, minutes: u64) {
        let Some(k) = self.get(i).duty else { return };
        let (line, name) = {
            let d = &self.s.data.duties[k];
            (d.line.clone(), d.name.clone())
        };
        let who = self.s.data.people[i].name.clone();
        let tool = self.duty_tool_custody(i, k);
        let tool_detail = tool.map_or_else(String::new, |(item, holder)| {
            let tool = &self.s.data.items[item].name;
            if holder == i {
                format!(" with the {tool}")
            } else {
                let holder = &self.s.data.people[holder].name;
                format!(" without the {tool}, which was out with {holder}")
            }
        });
        self.log(
            i,
            "work",
            if tool.is_some() { "tool duty" } else { "duty" },
            None,
            format!("{who} {line}{tool_detail} ({name}, {minutes} min)"),
            Payload::Duty { duty: k, minutes },
            vec![],
        );
        self.wear_range(i, k);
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
    fn ordinary_kittiwake_shifts_share_the_net_frame_without_claiming_a_hull() {
        let mut sim = Sim::new(42, ISLAND);
        let room = sim
            .s
            .data
            .rooms
            .iter()
            .position(|r| r.key == "kitt-boatshed")
            .unwrap();
        let crew: Vec<_> = sim
            .s
            .data
            .people
            .iter()
            .filter(|p| p.job == room)
            .map(|p| p.id)
            .collect();
        assert!(!crew.is_empty());
        let mut first = None;
        for minute in (15..=3 * 1440).step_by(15) {
            sim.advance(minute);
            let mut at_frame = Vec::new();
            for &i in &crew {
                let a = sim.get(i);
                if a.act != Act::Work || a.room != room {
                    continue;
                }
                if let Some(duty) = a.duty {
                    match sim.s.data.duties[duty].key.as_str() {
                        "kitt-boatshed-mend" => at_frame.push(i),
                        "kitt-boatshed-haul" | "kitt-boatshed-hull" => {
                            panic!("shed shift claimed a hull at minute {minute}")
                        }
                        _ => {}
                    }
                }
            }
            assert!(
                at_frame.len() <= 1,
                "net frame double booked at minute {minute}"
            );
            if let Some(&i) = at_frame.first() {
                first.get_or_insert((minute, i));
            }
        }
        let (minute, worker) = first.expect("ordinary shifts should reach the net frame");
        eprintln!(
            "Seed 42, kitt-boatshed, minute {minute}, {}",
            sim.s.data.people[worker].name
        );
    }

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
    fn cooperative_net_maker_switches_duties_until_cable_returns() {
        let mut sim = Sim::new(42, ISLAND);
        let data = &sim.s.data;
        let maker = data.people.iter().find(|p| p.name == "Len Wu").unwrap();
        let (who, work) = (maker.id, maker.job);
        let nets = data.duties.iter().position(|d| d.key == NET_DUTY).unwrap();
        let cable = data
            .resources
            .iter()
            .position(|r| r.key == "salvaged-cable")
            .unwrap();
        let (mut state, agents) = sim.snapshot();
        state.resources[cable].stored = 0;
        state.resources[cable].gathered = 0;
        state.resources[cable].source = 0;
        sim = Sim::restore(state, agents).unwrap();

        let mut worked_another_duty = false;
        for minute in (0..=7 * 1440).step_by(5) {
            sim.advance(minute);
            let agent = sim.get(who);
            if agent.act == Act::Work && agent.room == work {
                assert_eq!(sim.s.resources[cable].stored, 0);
                assert_ne!(agent.duty, Some(nets));
                if agent.duty.is_some() {
                    worked_another_duty = true;
                    break;
                }
            }
        }
        assert!(worked_another_duty);

        // Compare the same next duty choice with enough material for a net.
        let basalt = sim
            .s
            .data
            .resources
            .iter()
            .position(|r| r.key == "basalt")
            .unwrap();
        sim.s.resources[basalt].stored = 100;
        assert_ne!(sim.pick_duty(who, work), Some(nets));
        sim.s.resources[cable].stored = 100;
        assert_eq!(sim.pick_duty(who, work), Some(nets));
    }

    /// Turning from the beds to the barrow, a hall yard hand hangs the
    /// garden fork back in the cabinet and takes the wheel barrow out.
    #[test]
    fn the_tool_in_hand_follows_the_duty() {
        let mut sim = Sim::new(42, VILLAGE);
        let d = &sim.s.data;
        let yard = d
            .rooms
            .iter()
            .position(|r| r.key == "reach-hall-yard")
            .unwrap();
        let duty = |key: &str| d.duties.iter().position(|x| x.key == key).unwrap();
        let (beds, barrow) = (duty("reach-hall-yard-beds"), duty("reach-hall-yard-barrow"));
        let (fork, cart) = (
            d.item_id("garden-fork").unwrap(),
            d.item_id("wheel-barrow").unwrap(),
        );
        let hand = d.people.iter().find(|p| p.job == yard).unwrap().id;
        let other = d.people.iter().find(|p| p.id != hand).unwrap().id;
        sim.edit(hand).room = yard;
        let holding = |sim: &Sim, item: Id| {
            sim.carried_things(hand)
                .iter()
                .any(|&t| sim.thing_item(t) == Some(item))
        };
        sim.edit(hand).duty = Some(beds);
        sim.take_duty_tool(hand, yard);
        assert!(holding(&sim, fork), "the beds are turned with the fork");
        sim.edit(other).duty = Some(beds);
        sim.take_duty_tool(other, yard);
        assert_eq!(sim.duty_tool_custody(other, beds), Some((fork, hand)));
        assert!(
            !sim.carried_things(other)
                .iter()
                .any(|&t| sim.thing_item(t) == Some(fork))
        );
        // Ordinary end-of-shift borrowing takes nothing else alongside it.
        sim.borrow_tool(hand, yard);
        let yard_tools = sim
            .carried_things(hand)
            .into_iter()
            .filter(|&t| {
                sim.thing(t)
                    .is_some_and(|r| r.owner == Owner::Workplace(yard))
            })
            .count();
        assert_eq!(yard_tools, 1);
        sim.edit(hand).duty = Some(barrow);
        sim.take_duty_tool(hand, yard);
        assert!(holding(&sim, cart), "the soil goes in the barrow");
        assert_eq!(sim.duty_tool_custody(hand, barrow), Some((cart, hand)));
        assert_eq!(sim.duty_tool_custody(other, beds), None);
        assert!(!holding(&sim, fork), "the fork is hung back up");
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
