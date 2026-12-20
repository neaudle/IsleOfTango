//! Reach's isolated grid. Fuel is measured in load-minutes, with a morning
//! delivery topping up the tank. Both feeders are served as a single block.

use super::*;

pub const SITE: &str = "reach-relay-yard";
pub const NAME: &str = "Relay Yard Generator";
pub const FEEDERS: [(&str, u64); 2] = [("reach-cafe", 1), ("reach-workshop", 2)];
const CAPACITY: u64 = 3;
const DELIVERY: Minute = 6 * 60;
const TANK: u64 = 870 * CAPACITY;
const RANGE: &str = "reach-cafe-range";
const LATHE: &str = "reach-workshop-lathe";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Grid {
    fuel: u64,
}

impl Default for Grid {
    fn default() -> Self {
        Self { fuel: TANK }
    }
}

impl Grid {
    pub fn demand(&self) -> u64 {
        FEEDERS.iter().map(|(_, load)| load).sum()
    }

    pub fn supply(&self) -> u64 {
        if self.fuel >= CAPACITY { CAPACITY } else { 0 }
    }

    pub fn serving(&self) -> bool {
        self.supply() >= self.demand()
    }

    fn burn_rate(&self) -> u64 {
        if self.serving() { self.demand() } else { 0 }
    }
}

pub fn dependent_room(key: &str) -> bool {
    FEEDERS.iter().any(|&(room, _)| room == key)
}

fn powered_duty(key: &str) -> bool {
    matches!(key, RANGE | LATHE | "reach-workshop-weld")
}

impl Sim {
    pub(super) fn duty_has_power(&self, key: &str) -> bool {
        !powered_duty(key) || self.s.power.serving()
    }

    pub(super) fn power_deadline(&self) -> Minute {
        let now = self.s.clock.now;
        let today = now / 1440 * 1440;
        let delivery = today + DELIVERY + if now % 1440 >= DELIVERY { 1440 } else { 0 };
        let burn = self.s.power.burn_rate();
        if burn == 0 {
            delivery
        } else {
            delivery.min(now + self.s.power.fuel / burn)
        }
    }

    /// Finish work through the last supplied minute before opening the feeders.
    /// Starts and choices at this boundary then see the new supply.
    pub(super) fn settle_power(&mut self, previous: Minute) {
        let now = self.s.clock.now;
        let was_serving = self.s.power.serving();
        self.s.power.fuel -= (now - previous) * self.s.power.burn_rate();
        if now != previous && now % 1440 == DELIVERY {
            self.s.power.fuel = TANK;
        }
        let serving = self.s.power.serving();
        if was_serving == serving {
            return;
        }
        if !serving {
            // The counter can still serve today's fare. Take older chilled
            // portions out of circulation when the cold store loses service.
            if let Some(counter) = self
                .s
                .data
                .objects
                .iter()
                .position(|o| o.key == "reach-main")
            {
                self.s.stock[counter] = self.s.stock[counter].saturating_sub(self.s.reach_aged);
                self.s.reach_aged = 0;
            }
            for i in 0..self.s.data.people.len() {
                let a = self.get(i);
                if a.act != Act::Work
                    || a.end <= now
                    || !a
                        .duty
                        .is_some_and(|k| powered_duty(&self.s.data.duties[k].key))
                {
                    continue;
                }
                let (room, end) = (a.room, a.end);
                self.s.clock.queue.remove(&(end, i));
                self.return_tools(i, room);
                let duration = self.prepare_duty(i, room);
                self.start(i, Act::Work, room, duration);
            }
        }
        if let Some(site) = self.s.data.rooms.iter().position(|r| r.key == SITE)
            && let Some(operator) = self.s.data.people.iter().find(|p| p.job == site)
        {
            let (kind, detail) = if serving {
                (
                    "restored",
                    format!("{NAME} has fuel again. The café and workshop have power."),
                )
            } else {
                (
                    "outage",
                    format!(
                        "{NAME} ran out of fuel. The café put aside older chilled food, and the workshop's powered machines stopped."
                    ),
                )
            };
            self.log(
                operator.id,
                "power",
                kind,
                None,
                detail,
                Payload::GridPower { site, serving },
                vec![],
            );
        }
    }
}

const SCENE_START: Minute = DELIVERY + TANK / CAPACITY - 10;
pub const SCENE_MINUTE: Minute = SCENE_START + 12;

impl Sim {
    /// The same evening shifts with the ordinary fuel delivery or a full
    /// spare tank. Both branches start their machinery before the cutoff.
    pub fn reach_power_scene(seed: u64, reserve_fuel: bool) -> Self {
        let (mut state, mut agents) = Self::initial_state(seed, VILLAGE);
        let now = SCENE_START - 1;
        state.clock.now = now;
        state.power.fuel = if reserve_fuel {
            TANK
        } else {
            11 * state.power.demand()
        };
        for a in &mut agents {
            a.start += now;
            a.end += now;
        }
        let crew = [
            ("Lio Park", RANGE),
            ("Bo Vale", LATHE),
            ("Kit Snow", "reach-workshop-stock"),
        ]
        .map(|(person, duty)| {
            let p = state.data.people.iter().find(|p| p.name == person).unwrap();
            let duty = state
                .data
                .duties
                .iter()
                .position(|d| d.key == duty)
                .unwrap();
            let a = &mut agents[p.id];
            a.room = p.job;
            a.target = p.job;
            a.act = Act::Wait;
            a.end = SCENE_START;
            a.last_chat = now;
            (p.id, p.job, duty)
        });
        let mut sim = Self::restore(state, agents).expect("valid Reach generator scene");
        for (i, room, duty) in crew {
            sim.s.clock.queue.remove(&(SCENE_START, i));
            sim.edit(i).duty = Some(duty);
            sim.take_duty_tool(i, room);
            sim.start(i, Act::Work, room, sim.s.data.duties[duty].minutes);
        }
        sim
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fuel_cutoff_changes_shifts_and_survives_restore() {
        let mut supplied = Sim::reach_power_scene(42, true);
        let mut cutoff = Sim::reach_power_scene(42, false);
        let cutoff_minute = SCENE_START + 10;
        assert_eq!(cutoff.s.power.fuel, 11 * cutoff.s.power.demand());
        cutoff.advance(cutoff_minute - 1);
        assert_eq!(cutoff.s.power.fuel, cutoff.s.power.demand());
        let counter = cutoff
            .s
            .data
            .objects
            .iter()
            .position(|o| o.key == "reach-main")
            .unwrap();
        cutoff.s.stock[counter] = 20;
        cutoff.s.reach_aged = 4;
        let (state, agents) = cutoff.snapshot();
        let mut restored = Sim::restore(state, agents).unwrap();

        supplied.advance(SCENE_MINUTE);
        cutoff.advance(SCENE_MINUTE);
        restored.advance(SCENE_MINUTE);
        assert!(supplied.s.power.serving());
        assert_eq!(supplied.s.power.fuel, TANK - 13 * supplied.s.power.demand());
        assert!(!cutoff.s.power.serving());
        assert_eq!(cutoff.s.power.fuel, 0);
        assert_eq!(restored.s.power.fuel, 0);
        assert_eq!(cutoff.s.reach_aged, 0);
        assert_eq!(cutoff.s.stock[counter], restored.s.stock[counter]);
        assert!(cutoff.s.stock[counter] <= 16);
        for (person, expected) in [
            ("Lio Park", RANGE),
            ("Bo Vale", LATHE),
            ("Kit Snow", "reach-workshop-stock"),
        ] {
            let i = supplied
                .s
                .data
                .people
                .iter()
                .find(|p| p.name == person)
                .unwrap()
                .id;
            let a = supplied.get(i);
            let b = cutoff.get(i);
            assert_eq!(a.act, Act::Work);
            assert_eq!(b.act, Act::Work);
            assert_eq!(supplied.s.data.duties[a.duty.unwrap()].key, expected);
            assert_eq!(b.duty, restored.get(i).duty);
            if powered_duty(expected) {
                assert_eq!(b.start, cutoff_minute);
                assert!(!powered_duty(&cutoff.s.data.duties[b.duty.unwrap()].key));
            } else {
                assert_eq!((a.duty, a.start, a.end), (b.duty, b.start, b.end));
            }
        }
        let outages = |sim: &Sim| {
            sim.s
                .events
                .iter()
                .filter_map(|e| {
                    matches!(e.payload, Payload::GridPower { serving: false, .. })
                        .then_some((e.id, e.time))
                })
                .collect::<Vec<_>>()
        };
        assert!(outages(&supplied).is_empty());
        assert_eq!(outages(&cutoff).len(), 1);
        assert_eq!(outages(&cutoff)[0].1, cutoff_minute);
        assert_eq!(outages(&cutoff), outages(&restored));
        let dawn = 1440 + DELIVERY;
        cutoff.advance(dawn);
        assert_eq!(cutoff.s.power.fuel, TANK);
        assert!(cutoff.s.power.serving());
    }
}
