//! One depot truck serves the market's salt order over the quay road.

use super::*;

pub(super) const TRUCK_BATCH: usize = 12;
const LOADING_MINUTES: Minute = 8;
const RETRY_MINUTES: Minute = 8;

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
    fn freight_pier(&self, depot: Id, market: Id) -> Option<Id> {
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
            let market = &self.s.data.rooms[run.station].name;
            let detail = format!(
                "can carry {SHOP_BATCH} bags of salt to the {market} on foot while the truck or road is unavailable"
            );
            self.log(
                i,
                "freight",
                "delayed",
                None,
                detail,
                Payload::Freight {
                    order: id.number(),
                    to: line.station,
                },
                vec![],
            );
            return false;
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
                    if !usable {
                        self.freight_news(i, "delayed", format!(
                            "is taking salt to the {} on foot because the road closed during loading",
                            self.s.data.rooms[truck.market].name
                        ));
                    }
                    self.s.freight_trip = None;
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
