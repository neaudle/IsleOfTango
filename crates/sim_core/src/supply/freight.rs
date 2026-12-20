//! One depot truck serves the market's salt order over the quay road.

use super::*;

pub(super) const TRUCK_BATCH: usize = 12;
const LOADING_MINUTES: Minute = 8;
const RETRY_MINUTES: Minute = 8;
// The next depot pickup is in the afternoon, after the market's morning shift.
const COLLECTION_MINUTE: Minute = 14 * 60;
pub(crate) const SALT_COUNTER: &str = "bay-market-stall";

/// The latest missed market load and its consequences, pinned for inspection.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MissedFreight {
    pub order: u64,
    pub retry_at: Minute,
    pub delay: Event,
    pub shift: Option<Event>,
    pub delivery: Option<Event>,
}

#[derive(Clone, Copy, Debug)]
pub struct SaltCounter {
    pub room: Id,
    pub bags: usize,
}

#[derive(Clone, Copy, Debug)]
pub struct FreightTruck {
    pub depot: Id,
    pub pier: Id,
    pub market: Id,
    pub driver: Option<Id>,
    pub order: Option<u64>,
    pub stage: Option<FreightStage>,
    /// Salt still in transit. The order book owns these units through unloading.
    pub units: usize,
}

impl Content {
    // The model follows the same single outdoor leg that both rooms use.
    // The indoor end of the trip is served from the pier by hand trolley.
    pub(super) fn freight_pier(&self, depot: Id, market: Id) -> Option<Id> {
        let pier = self.rooms[market].parent;
        if self.rooms[pier].parent != depot
            || !self.rooms[depot].outdoor
            || !self.rooms[pier].outdoor
            || self.district(depot) != self.district(pier)
        {
            return None;
        }
        let road = self.approach(depot, pier);
        (!road.is_empty() && road.iter().all(|&id| self.streets()[id].road)).then_some(pier)
    }
}

impl State {
    pub(crate) fn validate_freight(&self, agents: &[Agent]) -> Result<(), String> {
        let Some(trip) = self.freight_trip else {
            return Ok(());
        };
        let invalid = || "invalid depot truck assignment".to_string();
        let order = self.orders.get(trip.order).ok_or_else(invalid)?;
        let driver = agents.get(trip.driver).ok_or_else(invalid)?;
        let d = &self.data;
        if !d.rooms.get(order.depot).is_some_and(|r| r.key == DEPOT)
            || !d
                .rooms
                .get(order.station)
                .is_some_and(|r| r.key == SHOP_ROOM)
            || !d
                .items
                .get(order.part)
                .is_some_and(|item| item.key == SHOP_GOOD)
        {
            return Err(invalid());
        }
        let pier = d
            .freight_pier(order.depot, order.station)
            .ok_or_else(invalid)?;
        let holds_order = order.carrier == Some(trip.driver)
            && driver.order.is_some_and(|carried| {
                (carried.part, carried.from, carried.to) == (order.part, order.depot, order.station)
            });
        let valid = match trip.stage {
            FreightStage::Loading => {
                holds_order && order.batch == 0 && driver.room == order.depot && driver.act == Wait
            }
            FreightStage::Outbound => {
                holds_order
                    && order.batch > 0
                    && order.batch <= TRUCK_BATCH
                    && driver.act == Travel
                    && (driver.room, driver.target) == (order.depot, pier)
            }
            FreightStage::AtPier => {
                (holds_order && order.batch > 0) || (order.filled.is_some() && order.batch == 0)
            }
            FreightStage::Returning => {
                order.filled.is_some()
                    && order.batch == 0
                    && driver.act == Travel
                    && (driver.room, driver.target) == (pier, order.depot)
            }
        };
        valid.then_some(()).ok_or_else(invalid)
    }
}

impl Sim {
    pub fn salt_counter(&self) -> Option<SaltCounter> {
        let run = self.shop_run()?;
        Some(SaltCounter {
            room: run.station,
            bags: self.stock(run.shelf, run.part),
        })
    }

    pub(crate) fn salt_counter_empty(&self, room: Id) -> bool {
        self.salt_counter()
            .is_some_and(|counter| counter.room == room && counter.bags == 0)
    }

    pub(crate) fn record_salt_shift(&mut self, i: Id, room: Id, duty: Option<Id>) {
        let Some(miss) = self.s.missed_freight.as_ref().filter(|miss| {
            miss.delivery.is_none() && miss.shift.is_none() && self.salt_counter_empty(room)
        }) else {
            return;
        };
        let order = miss.order;
        let delay = miss.delay.id;
        let task = duty.map_or("other work", |k| self.s.data.duties[k].name.as_str());
        self.log(
            i,
            "freight",
            "shift",
            None,
            format!(
                "closed the empty salt counter and switched to {} for this shift",
                task.to_lowercase()
            ),
            Payload::Freight { order, to: room },
            vec![delay],
        );
        self.s.missed_freight.as_mut().unwrap().shift = self.s.events.back().cloned();
    }

    pub(super) fn freight_collection_due(&self, order: u64) -> bool {
        self.s
            .missed_freight
            .as_ref()
            .is_none_or(|miss| miss.order != order || self.s.clock.now >= miss.retry_at)
    }

    fn miss_freight_collection(&mut self, i: Id, id: OrderId, line: Order, why: &str) -> bool {
        let order = id.number();
        if self
            .s
            .missed_freight
            .as_ref()
            .is_some_and(|miss| miss.order == order)
        {
            // The next collection can go on foot if the truck still cannot run.
            return false;
        }
        let market = &self.s.data.rooms[line.station].name;
        self.log(
            i,
            "freight",
            "delayed",
            None,
            format!("missed the salt delivery to the {market} because {why}. The next collection is tomorrow at 14:00"),
            Payload::Freight { order, to: line.station },
            vec![],
        );
        self.s.missed_freight = Some(MissedFreight {
            order,
            retry_at: (self.s.clock.now / 1440 + 1) * 1440 + COLLECTION_MINUTE,
            delay: self
                .s
                .events
                .back()
                .expect("logged the missed load")
                .clone(),
            shift: None,
            delivery: None,
        });
        self.drop_order(i);
        self.start(i, Wait, line.depot, RETRY_MINUTES);
        true
    }

    pub fn freight_truck(&self) -> Option<FreightTruck> {
        let run = self.shop_run()?;
        let pier = self.s.data.freight_pier(run.depot, run.station)?;
        let trip = self.s.freight_trip;
        if self.s.freight_truck_unavailable && trip.is_none() {
            return None;
        }
        Some(FreightTruck {
            depot: run.depot,
            pier,
            market: run.station,
            driver: trip.map(|trip| trip.driver),
            order: trip.map(|trip| OrderId::at(trip.order).number()),
            stage: trip.map(|trip| trip.stage),
            units: trip.map_or(0, |trip| self.s.orders[trip.order].batch),
        })
    }

    fn freight_leg_open(&self, i: Id, from: Id, to: Id) -> bool {
        self.road_open()
            && self.s.data.can_enter(i, to)
            && !self.apron_leg_closed(i, from, to)
            && self.present[to].len() + self.reserved[to] < self.s.data.rooms[to].capacity
    }

    pub(in crate::supply) fn freight_load(&self, run: Run) -> usize {
        let space = self.s.data.containers[run.shelf]
            .capacity
            .saturating_sub(self.container_load(run.shelf));
        TRUCK_BATCH
            .min(space)
            .min(self.stock(run.cabinet, run.part))
    }

    pub(in crate::supply) fn is_freight_loading(&self, i: Id) -> bool {
        self.s
            .freight_trip
            .is_some_and(|trip| trip.driver == i && trip.stage == FreightStage::Loading)
    }

    pub(crate) fn begin_freight_loading(&mut self, i: Id) -> bool {
        if self.s.freight_trip.is_some() {
            return false;
        }
        let Some((id, line)) = self.order_of(i) else {
            return false;
        };
        let Some(run) = self.shop_run().filter(|run| {
            run.part == line.part && run.station == line.station && run.depot == self.get(i).room
        }) else {
            return false;
        };
        if line.batch != 0 || self.freight_load(run) <= SHOP_BATCH {
            return false;
        }
        let Some(truck) = self.freight_truck().filter(|truck| {
            self.freight_leg_open(i, truck.depot, truck.pier)
                && self
                    .s
                    .data
                    .route_for(i, truck.depot, truck.market)
                    .is_some_and(|path| path == [truck.pier, truck.market])
        }) else {
            let why = if self.s.freight_truck_unavailable {
                "the depot truck was unavailable"
            } else {
                "the truck could not use the quay road"
            };
            return self.miss_freight_collection(i, id, line, why);
        };
        self.s.freight_trip = Some(FreightTrip {
            driver: i,
            order: id.0,
            stage: FreightStage::Loading,
        });
        self.freight_news(
            i,
            "loading",
            format!(
                "is loading the truck for the {}",
                self.s.data.rooms[truck.market].name
            ),
        );
        self.start(i, Wait, truck.depot, LOADING_MINUTES);
        true
    }

    fn freight_news(&mut self, i: Id, kind: &str, detail: String) {
        let trip = self.s.freight_trip.expect("assigned truck");
        let order = self.s.orders[trip.order];
        self.log(
            i,
            "freight",
            kind,
            None,
            detail,
            Payload::Freight {
                order: OrderId::at(trip.order).number(),
                to: order.station,
            },
            vec![],
        );
    }

    pub(crate) fn driving_freight(&self, i: Id, from: Id, to: Id) -> bool {
        let Some(trip) = self.s.freight_trip.filter(|trip| trip.driver == i) else {
            return false;
        };
        let order = self.s.orders[trip.order];
        let pier = self.s.data.rooms[order.station].parent;
        match trip.stage {
            FreightStage::Outbound => (from, to) == (order.depot, pier),
            FreightStage::Returning => (from, to) == (pier, order.depot),
            _ => false,
        }
    }

    fn freight_plan(&mut self, i: Id, act: Act, to: Id) {
        self.run_activity_plan(
            i,
            Plan {
                act,
                to,
                why: None,
                peer: None,
                score: 0,
                packed: None,
                errand: None,
                chore: None,
                visit: None,
            },
        );
    }

    pub(crate) fn continue_freight(&mut self, i: Id) -> bool {
        let Some(trip) = self.s.freight_trip.filter(|trip| trip.driver == i) else {
            return false;
        };
        let truck = self.freight_truck().expect("active truck has a route");
        let here = self.get(i).room;
        match trip.stage {
            FreightStage::Loading => {
                let run = self.shop_run().expect("active truck has a shop order");
                let usable = self.freight_leg_open(i, truck.depot, truck.pier);
                if !usable || self.freight_load(run) <= SHOP_BATCH {
                    self.s.freight_trip = None;
                    if !usable
                        && self.miss_freight_collection(
                            i,
                            OrderId::at(trip.order),
                            self.s.orders[trip.order],
                            "the quay road closed during loading",
                        )
                    {
                        return true;
                    }
                }
                if !self.lift_order(i) {
                    self.s.freight_trip = None;
                    return false;
                }
            }
            FreightStage::Outbound => {
                self.s.freight_trip.as_mut().unwrap().stage = FreightStage::AtPier;
                self.freight_news(i, "unloading", format!(
                    "parked at the Pier walk and is taking {units} bags of salt by trolley to the {}",
                    self.s.data.rooms[truck.market].name, units = truck.units,
                ));
                self.freight_plan(i, Act::Supply, truck.market);
            }
            FreightStage::AtPier => {
                if self.s.orders[trip.order].filled.is_none() {
                    self.freight_plan(i, Act::Supply, truck.market);
                } else if here != truck.pier {
                    // Unloading filled the order. The driver can walk back to
                    // the truck and drive it home without taking another one.
                    self.freight_plan(i, Act::Wait, truck.pier);
                } else if self.freight_leg_open(i, here, truck.depot) {
                    self.s.freight_trip.as_mut().unwrap().stage = FreightStage::Returning;
                    self.freight_plan(i, Act::Wait, truck.depot);
                    if self.get(i).act != Travel || self.get(i).target != truck.depot {
                        self.s.freight_trip.as_mut().unwrap().stage = FreightStage::AtPier;
                        return true;
                    }
                    self.freight_news(i, "returning", format!(
                        "is driving the empty truck back to the depot after delivering to the {}",
                        self.s.data.rooms[truck.market].name
                    ));
                } else {
                    self.start(i, Wait, here, RETRY_MINUTES);
                }
            }
            FreightStage::Returning => {
                self.s.freight_trip = None;
                return false;
            }
        }
        true
    }
}
