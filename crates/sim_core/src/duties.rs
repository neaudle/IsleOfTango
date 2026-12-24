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
        let duty = self.kitchen_duty(i, room, duty);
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
