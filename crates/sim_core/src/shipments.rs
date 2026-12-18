//! The mainland boat: the one way goods come onto the island from off the map.
//!
//! Nothing of the mainland is simulated. All the island has of it is a
//! timetable in `content/trade/mainland/` and a boat that either comes to the
//! depot on its day or does not. The boat is held off by the same wind the
//! island's own ferry is held off by, it may not sail at all, and a boat that
//! waits too long gives the run up and does not make it good later. What it
//! lands is counted into the depot's freight shed, which has room for only so
//! much, and every unit that goes on from there to the shop shelf is walked
//! over by a resident (`supply.rs`), so the shelf never holds more than the
//! island was brought.

use super::*;

impl Sim {
    /// The depot's own hand who takes a landing in: someone whose job is the
    /// depot room, else anyone posted to its district.
    fn depot_hand(&self, depot: Id) -> Option<Id> {
        let d = &self.s.data;
        d.people
            .iter()
            .find(|p| p.job == depot && p.machine.is_none())
            .or_else(|| {
                d.people
                    .iter()
                    .find(|p| d.district(p.job) == d.district(depot) && p.machine.is_none())
            })
            .map(|p| p.id)
    }

    /// The dawn count of the mainland boats: a sailing falls due on its days,
    /// and every sailing still waiting is landed, held another day, or given up.
    pub(super) fn mainland_day(&mut self, day: u64) {
        for run in 0..self.s.data.mainland.len() {
            let m = self.s.data.mainland[run].clone();
            let Some(hand) = self.depot_hand(m.depot_id) else {
                continue;
            };
            if day >= m.first_day && (day - m.first_day) % m.every_days == 0 {
                self.s.shipments.push(Shipment {
                    run,
                    due: day,
                    offered: m.count,
                    landed: 0,
                    settled: None,
                    held: 0,
                    event: 0,
                });
                let k = self.s.shipments.len() - 1;
                if draw(self.s.seed, 7000 + run, day) % 100 < m.skip_percent {
                    self.settle_missed(hand, k, "the boat did not sail");
                }
            }
            for k in 0..self.s.shipments.len() {
                let ship = self.s.shipments[k];
                if ship.run != run || ship.settled.is_some() {
                    continue;
                }
                let wind = self.weather_at(day * 1440 + 6 * 60).wind_kmh;
                if wind > self.s.data.ferry_max_wind(m.depot_id) {
                    self.s.shipments[k].held += 1;
                    if self.s.shipments[k].held > m.patience_days {
                        self.settle_missed(hand, k, "held off by wind until it gave the run up");
                    } else {
                        self.tell_freight(hand, k, Landing::Held, "held at the mainland quay by wind");
                    }
                    continue;
                }
                self.land(hand, k);
            }
        }
    }

    /// Put what the freight shed has room for ashore. The rest stays aboard and
    /// goes back; nothing makes it up.
    fn land(&mut self, hand: Id, k: usize) {
        let ship = self.s.shipments[k];
        let m = self.s.data.mainland[ship.run].clone();
        let room = self.s.data.containers[m.container_id]
            .capacity
            .saturating_sub(self.container_load(m.container_id));
        let units = ship.offered.min(room);
        self.s.container_inventory[m.container_id][m.item_id].count += units;
        self.s.stats.landed += units as u64;
        self.s.shipments[k].landed = units;
        self.s.shipments[k].settled = Some(self.s.clock.now);
        let detail = format!(
            "{} {} landed at the {} of the {} offered ({})",
            units,
            self.s.data.items[m.item_id].name.to_lowercase(),
            self.s.data.containers[m.container_id].name,
            ship.offered,
            m.name
        );
        let id = self.log(
            hand,
            "mainland",
            "landed",
            None,
            detail,
            Payload::Freight {
                shipment: k as u64,
                item: m.item_id,
                offered: ship.offered,
                units,
                stage: Landing::Landed,
            },
            vec![],
        );
        self.s.shipments[k].event = id;
    }

    fn settle_missed(&mut self, hand: Id, k: usize, why: &str) {
        self.s.shipments[k].settled = Some(self.s.clock.now);
        self.s.stats.missed += 1;
        self.tell_freight(hand, k, Landing::Missed, why);
    }

    fn tell_freight(&mut self, hand: Id, k: usize, stage: Landing, why: &str) {
        let ship = self.s.shipments[k];
        let m = self.s.data.mainland[ship.run].clone();
        let detail = format!(
            "{}: {why}, {} {} not landed",
            m.name,
            ship.offered,
            self.s.data.items[m.item_id].name.to_lowercase()
        );
        let id = self.log(
            hand,
            "mainland",
            if stage == Landing::Held { "held" } else { "missed" },
            None,
            detail,
            Payload::Freight {
                shipment: k as u64,
                item: m.item_id,
                offered: ship.offered,
                units: 0,
                stage,
            },
            vec![],
        );
        self.s.shipments[k].event = id;
    }
}
