use super::*;

const CLEAR_WORK: Minute = 35;

impl Sim {
    pub(crate) fn continue_wastewater_repair(&mut self, i: Id) -> bool {
        let phase = self.s.wastewater.phase;
        let now = self.s.clock.now;
        if self.get(i).end != now
            || !matches!(
                phase,
                Phase::Blocked | Phase::Carrying { .. } | Phase::Clearing { .. }
            )
        {
            return false;
        }
        let d = &self.s.data;
        let Some((spares, hatch, item)) = (|| {
            let container = |key| d.containers.iter().position(|c| c.key == key);
            Some((container(SPARES)?, container(HATCH)?, d.item_id(PART)?))
        })() else {
            return false;
        };
        let (Some(shop), Some(landing)) = (d.containers[spares].room, d.containers[hatch].room)
        else {
            return false;
        };
        let person = &d.people[i];
        let a = self.get(i);
        let here = a.room;
        let name = person.name.clone();

        match phase {
            Phase::Blocked
                if here == shop
                    && person.job == shop
                    && person.machine.is_none()
                    && matches!(a.act, Work | Travel | Wait) =>
            {
                let Some(part) = self.parts_in(spares, item).first().copied() else {
                    if self.s.wastewater.event == self.s.wastewater.outage {
                        self.wastewater_news(i, "waiting for a part", format!(
                            "{name} found the boatshed spare shelf empty. Kittiwake Wash house stays closed."
                        ));
                    }
                    return false;
                };
                self.return_tools(i, here);
                if !self.take_thing(i, part, spares) {
                    return false;
                }
                self.s.wastewater.phase = Phase::Carrying { fitter: i, part };
                self.wastewater_news(
                    i,
                    "part collected",
                    format!(
                        "{name} took the boatshed's spare insert to repair the wash-house outflow."
                    ),
                );
                self.walk_to_outflow(i, landing);
                true
            }
            Phase::Carrying { fitter, part } | Phase::Clearing { fitter, part, .. }
                if fitter == i =>
            {
                if !self.carried_things(i).contains(&part) {
                    self.s.wastewater.phase = Phase::Blocked;
                    self.wastewater_news(i, "repair stalled", format!(
                        "{name} no longer has the spare insert. Kittiwake Wash house stays closed."
                    ));
                    return false;
                }
                if here != landing {
                    self.s.wastewater.phase = Phase::Carrying { fitter, part };
                    self.walk_to_outflow(i, landing);
                    return true;
                }
                if let Phase::Clearing { since, .. } = phase
                    && a.act == Wait
                    && a.start == since
                    && now - since == CLEAR_WORK
                    && self.put_thing(i, part, hatch)
                {
                    self.s.wastewater.phase = Phase::Draining { fitter };
                    self.s.wastewater.drain_at = Some(now + DRAIN);
                    self.wastewater_news(i, "draining", format!(
                        "{name} fitted the spare insert and cleared the outflow. Kittiwake Wash house will reopen once the backed-up water drains."
                    ));
                    return false;
                }
                if matches!(phase, Phase::Carrying { .. }) {
                    self.wastewater_news(
                        i,
                        "repair started",
                        format!("{name} is clearing the wash-house outflow at the landing hatch."),
                    );
                }
                self.s.wastewater.phase = Phase::Clearing {
                    fitter,
                    part,
                    since: now,
                };
                self.edit(i).plan = None;
                self.start(i, Wait, landing, CLEAR_WORK);
                true
            }
            _ => false,
        }
    }

    fn walk_to_outflow(&mut self, i: Id, landing: Id) {
        self.run_activity_plan(
            i,
            Plan {
                act: Wait,
                to: landing,
                why: None,
                packed: None,
                peer: None,
                score: 0,
                chore: None,
                visit: None,
                errand: None,
            },
        );
    }
}
