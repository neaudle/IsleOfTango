//! The Workshop feeder has one serviceable relay. Repair is resident work
//! with an actual part, independent of the generator's fuel delivery.
use super::*;

pub(crate) const PART: &str = "feeder-relay";
pub(crate) const SPARES: &str = "reach-feeder-spares";
const HOUSING: &str = "reach-feeder-housing";
pub(super) const FAULT_MINUTE: Minute = 19 * 60 + 30;
pub(super) fn ordinary_fault_minute() -> Minute {
    14 * 60
}

const DIAGNOSIS: Minute = 8;
const INSTALLATION: Minute = 18;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
enum Phase {
    #[default]
    Ready,
    WaitingForOperator,
    Diagnosing(Id),
    WaitingForPart,
    Delivering {
        fitter: Id,
        part: u32,
    },
    Installing {
        fitter: Id,
        part: u32,
    },
    Installed {
        fitter: Id,
        part: u32,
    },
    Repaired {
        resumed: bool,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct FeederRepair {
    phase: Phase,
    opened: Minute,
    event: u64,
    /// The outage that opened this repair: what every changed shift stands
    /// on. Zero in older saves, which fall back to the latest stage.
    #[serde(default)]
    outage: u64,
}

impl FeederRepair {
    pub(super) fn isolated(&self) -> bool {
        !matches!(
            self.phase,
            Phase::Ready | Phase::Installed { .. } | Phase::Repaired { .. }
        )
    }

    pub(super) fn activity(&self, i: Id) -> Option<&'static str> {
        match self.phase {
            Phase::Diagnosing(operator) if operator == i => Some("checking the Workshop feeder"),
            Phase::Delivering { fitter, .. } if fitter == i => {
                Some("carrying a feeder relay to Relay Yard")
            }
            Phase::Installing { fitter, .. } if fitter == i => Some("installing the feeder relay"),
            _ => None,
        }
    }
}

struct Sites {
    yard: Id,
    workshop: Id,
    spares: Id,
    housing: Id,
    item: Id,
}

impl Sim {
    fn feeder_sites(&self) -> Option<Sites> {
        let d = &self.s.data;
        let container = |key| d.containers.iter().position(|c| c.key == key);
        let spares = container(SPARES)?;
        let housing = container(HOUSING)?;
        Some(Sites {
            yard: d.containers[housing].room?,
            workshop: d.containers[spares].room?,
            spares,
            housing,
            item: d.item_id(PART)?,
        })
    }

    pub(super) fn feeder_fault_deadline(&self) -> Minute {
        self.feeder_fault_deadline_from(self.s.clock.now)
    }

    pub(super) fn feeder_fault_deadline_from(&self, previous: Minute) -> Minute {
        // One fault per island run. Old saves without this feeder's part and
        // shelves retain their original fuel-only grid.
        if previous < self.s.power.fault_at && self.s.power.repair.phase == Phase::Ready {
            self.s.power.fault_at
        } else {
            Minute::MAX
        }
    }

    pub(super) fn open_workshop_feeder(&mut self) {
        let Some(sites) = self.feeder_sites() else {
            return;
        };
        let Some(operator) = self
            .s
            .data
            .active_residents()
            .find(|p| p.job == sites.yard && p.machine.is_none())
            .map(|p| p.id)
        else {
            return;
        };
        self.s.power.repair.phase = Phase::WaitingForOperator;
        self.s.power.repair.opened = self.s.clock.now;
        let weather = if self
            .spell()
            .is_some_and(|s| s.kind == storms::SpellKind::Gale)
        {
            " during the gale"
        } else {
            ""
        };
        let cafe = if self.s.power.room_powered(CAFE) {
            "The generator is keeping the café's range and cold store on."
        } else {
            "The café is also waiting for generator fuel."
        };
        self.feeder_news(operator, &sites, "outage", None, format!(
            "The Workshop feeder failed at Relay Yard{weather}. The Workshop went dark and its powered benches stopped. {cafe} A yard operator needs to check the fault."
        ));
    }

    fn feeder_news(&mut self, i: Id, sites: &Sites, kind: &str, part: Option<u32>, detail: String) {
        let previous = self.s.power.repair.event;
        let event = self.log_caused(
            i,
            "power",
            kind,
            None,
            detail,
            Payload::FeederRepair {
                site: sites.yard,
                workshop: sites.workshop,
                part,
            },
            vec![
                Cause::new(previous, Why::Follows)
                    .place(sites.yard)
                    .thing(part),
            ],
        );
        self.s.power.repair.event = event;
        if kind == "outage" {
            self.s.power.repair.outage = event;
        }
    }

    pub(crate) fn continue_power_repair(&mut self, i: Id) -> bool {
        let phase = self.s.power.repair.phase;
        if !self.s.power.workshop_isolated() || self.get(i).end != self.s.clock.now {
            return false;
        }
        let Some(sites) = self.feeder_sites() else {
            return false;
        };
        let a = self.get(i);
        let here = a.room;
        let person = &self.s.data.people[i];
        let free = person.machine.is_none()
            && matches!(a.act, Work | Travel | Wait)
            && a.workshop_task.is_none();
        let name = person.name.clone();
        match phase {
            Phase::WaitingForOperator if free && here == sites.yard && person.job == here => {
                self.s.power.repair.phase = Phase::Diagnosing(i);
                self.start(i, Wait, here, DIAGNOSIS);
                true
            }
            Phase::Diagnosing(operator) if operator == i => {
                self.s.power.repair.phase = Phase::WaitingForPart;
                self.feeder_news(i, &sites, "diagnosed", None, format!(
                    "{name} found a failed relay at Relay Yard. The Workshop feeder needs a replacement from the Workshop spare-parts shelf."
                ));
                if self.parts_in(sites.spares, sites.item).is_empty() {
                    self.feeder_news(i, &sites, "waiting for part", None,
                        "The Workshop spare-parts shelf is empty. The powered benches will stay idle. The next shift will try to make a replacement from salvaged cable.".into());
                }
                false
            }
            Phase::WaitingForPart if free && here == sites.workshop && person.job == here => {
                let Some(part) = self.parts_in(sites.spares, sites.item).first().copied() else {
                    return false;
                };
                // Make room on the work belt before signing the replacement out.
                self.return_tools(i, here);
                if !self.take_thing(i, part, sites.spares) {
                    return false;
                }
                self.s.power.repair.phase = Phase::Delivering { fitter: i, part };
                self.feeder_news(i, &sites, "part collected", Some(part), format!(
                    "{name} took the replacement feeder relay from the Workshop and is carrying it to Relay Yard."
                ));
                self.walk_with_relay(i, sites.yard);
                true
            }
            Phase::Delivering { fitter, part } if fitter == i => {
                if here != sites.yard {
                    self.walk_with_relay(i, sites.yard);
                } else {
                    self.s.power.repair.phase = Phase::Installing { fitter, part };
                    self.start(i, Wait, here, INSTALLATION);
                }
                true
            }
            Phase::Installing { fitter, part } if fitter == i => {
                if !self.put_thing(i, part, sites.housing) {
                    // An occupied housing must be cleared before the relay can go in.
                    self.start(i, Wait, here, INSTALLATION);
                    return true;
                }
                self.s.power.repair.phase = Phase::Installed { fitter, part };
                self.feeder_news(
                    i,
                    &sites,
                    "part installed",
                    Some(part),
                    format!("{name} installed the replacement feeder relay at Relay Yard."),
                );
                if self.s.power.room_service(WORKSHOP) == Service::Normal {
                    self.announce_feeder_restored();
                } else {
                    self.feeder_news(i, &sites, "waiting for fuel", Some(part),
                        "The Workshop feeder is repaired. Its benches are waiting for full supply after the next fuel delivery.".into());
                }
                false
            }
            _ => false,
        }
    }

    pub(super) fn announce_feeder_restored(&mut self) {
        let Phase::Installed { fitter, part } = self.s.power.repair.phase else {
            return;
        };
        let Some(sites) = self.feeder_sites() else {
            return;
        };
        self.s.power.repair.phase = Phase::Repaired { resumed: false };
        self.feeder_news(fitter, &sites, "restored", Some(part),
            "The Workshop feeder is back on. The lights can come on and the powered benches are available again.".into());
    }

    fn walk_with_relay(&mut self, i: Id, yard: Id) {
        self.run_activity_plan(
            i,
            Plan {
                act: Wait,
                to: yard,
                peer: None,
                score: 0,
                why: None,
                packed: None,
                chore: None,
                visit: None,
                errand: None,
            },
        );
    }

    pub(crate) fn feeder_replacement_due(&self) -> bool {
        let repair = &self.s.power.repair;
        repair.phase == Phase::WaitingForPart
            && self.s.clock.now >= (repair.opened / 1440 + 1) * 1440 + DELIVERY
    }

    pub(crate) fn workshop_has_backlog(&self) -> bool {
        self.s.power.room_service(WORKSHOP) == Service::Normal
            && self.s.power.repair.phase == (Phase::Repaired { resumed: false })
    }

    pub(super) fn note_workshop_substitute(&mut self, i: Id) {
        if !self.s.power.workshop_isolated() {
            return;
        }
        let Some(sites) = self.feeder_sites() else {
            return;
        };
        if self.get(i).room != sites.workshop {
            return;
        }
        let who = &self.s.data.people[i].name;
        let detail = self.get(i).duty.map_or_else(
            || format!("{who} is waiting for the Workshop benches to have power."),
            |k| {
                format!(
                    "{who} switched to {} while the powered Workshop benches are idle.",
                    self.s.data.duties[k].name.to_lowercase()
                )
            },
        );
        // This is a consequence of the outage, not a prerequisite for the
        // repair: it stands on the outage itself, at the dark Workshop.
        let repair = &self.s.power.repair;
        let outage = if repair.outage > 0 {
            repair.outage
        } else {
            repair.event
        };
        self.log_caused(
            i,
            "power",
            "changed shift",
            None,
            detail,
            Payload::FeederRepair {
                site: sites.yard,
                workshop: sites.workshop,
                part: None,
            },
            vec![Cause::new(outage, Why::Disrupted).place(sites.workshop)],
        );
    }

    pub(crate) fn note_workshop_restart(&mut self, i: Id, duty: Id) {
        if !self.workshop_has_backlog()
            || duty_feeder(&self.s.data.duties[duty].key) != Some(WORKSHOP)
        {
            return;
        }
        let Some(sites) = self.feeder_sites() else {
            return;
        };
        self.s.power.repair.phase = Phase::Repaired { resumed: true };
        let who = &self.s.data.people[i].name;
        let task = self.s.data.duties[duty].name.to_lowercase();
        self.feeder_news(
            i,
            &sites,
            "work resumed",
            None,
            format!("{who} is back at a powered Workshop bench, {task}."),
        );
    }
}
