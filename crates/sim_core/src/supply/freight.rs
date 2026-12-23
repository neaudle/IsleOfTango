//! The depot's two vehicles serve two shops over two roads.
//!
//! The depot truck and the utility cart are shared by the Market, reached by
//! the quay road to the Pier walk and a trolley inside, and the Kelp shed,
//! reached by the shed lane to its own door. A shop hand who reaches the depot
//! for a load bigger than one pair of hands takes the truck for the Market
//! when it is free. Otherwise they take the smallest free vehicle that holds
//! it all, else the biggest free one. With both out, they wait for
//! one that is already driving back, or carry one hand batch. A vehicle with
//! room to spare takes the other shop's waiting order along and goes on to it
//! by way of the depot. The order book owns every bag throughout: a vehicle's
//! load leaves the depot store when loading starts and is in no container
//! until it is put on the shop's shelf, or back in the store.
//!
//! The market's smoked fish is the one perishable load. It leaves the store
//! on ice with a deadline kept on its order line, and takes the truck when the
//! truck is free. If the truck stalls with it, a free hand at the depot drives
//! the cart out, the two of them lift the same crates across and the cart goes
//! on to the market while the empty truck waits for its driver to fix it. If
//! nobody can reach the road before the ice runs out, the lot is written off
//! there and the order stays open for a fresh one.

use super::*;

/// The most one shop's order takes off the depot store at once.
pub(super) const TRUCK_BATCH: usize = 12;
/// Bags the depot truck carries: one shop's full order and part of another's.
const TRUCK_LOAD: usize = 16;
/// Bags the utility cart carries: the kelp shed's bin full.
const CART_LOAD: usize = 8;
const LOADING_MINUTES: Minute = 8;
const RETRY_MINUTES: Minute = 8;
// The next depot pickup is in the afternoon, after the market's morning shift.
const COLLECTION_MINUTE: Minute = 14 * 60;
pub(crate) const SALT_COUNTER: &str = "bay-market-stall";

/// A minute of the island clock as a reader says it, such as `17:20`.
fn clock_words(t: Minute) -> String {
    format!("{:02}:{:02}", t / 60 % 24, t % 60)
}

impl Vehicle {
    /// The depot's shared fleet, biggest first.
    pub const FLEET: [Vehicle; 2] = [Vehicle::Truck, Vehicle::Cart];

    /// Bags of salt one trip can carry.
    pub fn capacity(self) -> usize {
        match self {
            Vehicle::Truck => TRUCK_LOAD,
            Vehicle::Cart => CART_LOAD,
        }
    }

    /// Road speed in metres per minute.
    pub fn speed(self) -> f64 {
        match self {
            Vehicle::Truck => 135.,
            Vehicle::Cart => 80.,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Vehicle::Truck => "depot truck",
            Vehicle::Cart => "utility cart",
        }
    }
}

/// The latest missed market load and its consequences, pinned for inspection.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MissedFreight {
    pub order: u64,
    pub retry_at: Minute,
    pub delay: Event,
    pub shift: Option<Event>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pickup: Option<Event>,
    pub delivery: Option<Event>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub serving: Option<Event>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supper: Option<Event>,
}

#[derive(Clone, Copy, Debug)]
pub struct SaltCounter {
    pub room: Id,
    pub bags: usize,
}

/// A second shop's load riding on a vehicle, to be delivered after the first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FreightDrop {
    pub shop: Id,
    pub stop: Id,
    pub order: u64,
    pub units: usize,
}

/// A roadside stop on an existing freight leg. The order book still owns the load.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RoadRecovery {
    pub driver: Id,
    pub depot: Id,
    pub stop: Id,
    pub fraction: f64,
    pub responder: Option<Id>,
    pub walking: Minute,
    pub arrived: bool,
    pub returning: bool,
    elapsed: Minute,
    remaining: Minute,
    pub event: u64,
    /// The stalled order, one-based, so a later step can still name it.
    #[serde(default)]
    pub order: u64,
    /// The responder is bringing the utility cart out to take a perishable
    /// lot off the truck, rather than walking out to fix the belt.
    #[serde(default)]
    pub replacement: bool,
    /// The truck is empty on the road and its driver is fixing it alone:
    /// the lot went on by cart or was written off. Nobody can book the truck.
    #[serde(default)]
    pub stranded: bool,
}

/// One depot vehicle as the observer sees it: parked at the depot, or out on
/// one shop's road with that shop's bags.
#[derive(Clone, Copy, Debug)]
pub struct FreightTruck {
    pub vehicle: Vehicle,
    pub depot: Id,
    /// Where the vehicle parks to unload: the Pier walk, or the shop's door.
    pub pier: Id,
    /// The shop this trip is serving now. An idle vehicle names its usual shop.
    pub market: Id,
    pub driver: Option<Id>,
    pub order: Option<u64>,
    pub stage: Option<FreightStage>,
    /// Salt still in transit for `market`. The order book owns these units
    /// through unloading.
    pub units: usize,
    /// The other shop's bags aboard, delivered next by way of the depot.
    pub then: Option<FreightDrop>,
    pub recovery: Option<RoadRecovery>,
    /// What `units` count, as the observer reads them: "bags of salt" or
    /// "crates of smoked fish".
    pub cargo: &'static str,
}

/// One shop's road from the depot and who, if anyone, is serving it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FreightRoute {
    pub depot: Id,
    pub stop: Id,
    pub shop: Id,
    /// The shop's open order, one-based, while it waits or is being served.
    pub order: Option<u64>,
    /// The vehicle loading for or driving to this shop now.
    pub serving: Option<Vehicle>,
    /// The vehicle carrying this shop's bags as its second stop.
    pub next: Option<Vehicle>,
}

impl FreightRoute {
    /// Whether the shop has an order that no vehicle is driving to yet.
    pub fn waiting(&self) -> bool {
        self.order.is_some() && self.serving.is_none()
    }
}

impl Content {
    /// Where a depot vehicle parks to serve a shop. A shop off the depot's own
    /// yard is driven to its door. A shop off a square next to the depot is
    /// served from that square by hand trolley. Either way the one outdoor leg
    /// is a road the model follows.
    pub(super) fn freight_stop(&self, depot: Id, shop: Id) -> Option<Id> {
        let shop = if self.rooms[shop].key == ISLAND_STORE {
            // The Island store uses the same quay road as the Market. The
            // consignment goes on foot from that stop to the ferry landing.
            self.rooms.iter().position(|room| room.key == SHOP_ROOM)?
        } else {
            shop
        };
        let parent = self.rooms[shop].parent;
        let stop = if parent == depot { shop } else { parent };
        if (self.rooms[stop].parent != depot && self.rooms[depot].parent != stop)
            || !self.rooms[depot].outdoor
            || (stop != shop && !self.rooms[stop].outdoor)
            || self.district(depot) != self.district(stop)
        {
            return None;
        }
        let road = self.approach(depot, stop);
        (!road.is_empty() && road.iter().all(|&id| self.streets()[id].road)).then_some(stop)
    }
}

impl State {
    pub(crate) fn validate_freight(&self, agents: &[Agent]) -> Result<(), String> {
        let invalid = || "invalid depot vehicle assignment".to_string();
        let d = &self.data;
        let line_supported = |k, o: &Order, vehicle| {
            if self
                .cart_freight
                .as_ref()
                .is_some_and(|c| c.workshop_order == k)
            {
                return vehicle == Vehicle::Cart;
            }

            d.rooms.get(o.depot).is_some_and(|r| r.key == DEPOT)
                && d.rooms.get(o.station).is_some_and(|r| {
                    r.key == SHOP_ROOM || r.key == SHED_ROOM || r.key == ISLAND_STORE
                })
                && d.items
                    .get(o.part)
                    .is_some_and(|item| item.key == SHOP_GOOD || item.key == FISH_GOOD)
        };
        for (n, trip) in self.freight_trips.iter().enumerate() {
            let earlier = &self.freight_trips[..n];
            let orders = |t: &FreightTrip| [Some(t.order), t.then];
            if earlier.iter().any(|t| {
                t.vehicle == trip.vehicle
                    || t.driver == trip.driver
                    || orders(t)
                        .into_iter()
                        .flatten()
                        .any(|k| orders(trip).contains(&Some(k)))
            }) {
                return Err(invalid());
            }
            let order = self.orders.get(trip.order).ok_or_else(invalid)?;
            let driver = agents.get(trip.driver).ok_or_else(invalid)?;
            if !line_supported(trip.order, order, trip.vehicle) {
                return Err(invalid());
            }
            let stop = d
                .freight_stop(order.depot, order.station)
                .ok_or_else(invalid)?;
            let mut aboard = 0;
            if let Some(b) = trip.then {
                let other = self.orders.get(b).ok_or_else(invalid)?;
                if b == trip.order
                    || !line_supported(b, other, trip.vehicle)
                    || !d
                        .items
                        .get(order.part)
                        .is_some_and(|item| !item.is_individual())
                    || other.depot != order.depot
                    || other.station == order.station
                    || other.filled.is_some()
                    || other.carrier.is_some()
                    || other.batch == 0
                    || d.freight_stop(other.depot, other.station).is_none()
                {
                    return Err(invalid());
                }
                aboard = other.batch;
            }
            let holds_order = order.carrier == Some(trip.driver)
                && driver.order.is_some_and(|carried| {
                    (carried.part, carried.from, carried.to)
                        == (order.part, order.depot, order.station)
                });
            let loaded = order.batch > 0 || order.reserved.is_some();
            let valid = match trip.stage {
                FreightStage::Loading => {
                    // Old truck saves took the bags from the store at departure.
                    holds_order
                        && (loaded
                            || (trip.vehicle == Vehicle::Truck
                                && trip.then.is_none()
                                && d.rooms[order.station].key == SHOP_ROOM))
                        && driver.room == order.depot
                        && driver.act == Wait
                }
                FreightStage::Outbound => {
                    holds_order
                        && loaded
                        && driver.act == Travel
                        && (driver.room, driver.target) == (order.depot, stop)
                }
                FreightStage::Stalled => {
                    holds_order
                        && loaded
                        && trip.vehicle == Vehicle::Truck
                        && driver.act == Wait
                        && driver.room == order.depot
                        && self.road_recovery.is_some_and(|r| {
                            r.driver == trip.driver
                                && !r.returning
                                && !r.stranded
                                && (r.depot, r.stop) == (order.depot, stop)
                        })
                }
                FreightStage::AtPier => {
                    (holds_order && loaded) || (order.filled.is_some() && !loaded)
                }
                FreightStage::Returning => {
                    order.filled.is_some()
                        && !loaded
                        && driver.act == Travel
                        && (driver.room, driver.target) == (stop, order.depot)
                }
            };
            if !valid
                || order.batch + usize::from(order.reserved.is_some()) + aboard
                    > trip.vehicle.capacity()
            {
                return Err(invalid());
            }
        }
        if let Some(r) = self.road_recovery {
            let valid = r.driver < agents.len()
                && r.depot < d.rooms.len()
                && r.stop < d.rooms.len()
                && r.fraction > 0.
                && r.fraction < 1.
                && r.elapsed > 0
                && r.remaining > 0
                && (r.returning || r.stranded)
                    != self
                        .freight_trips
                        .iter()
                        .any(|t| t.driver == r.driver && t.stage == FreightStage::Stalled)
                && !(r.stranded && (r.returning || r.replacement))
                && !(r.replacement
                    && (r.responder.is_none()
                        || self
                            .freight_trips
                            .iter()
                            .any(|t| t.vehicle == Vehicle::Cart)))
                && r.responder.is_none_or(|i| {
                    (i == r.driver) == r.stranded
                        && agents.get(i).is_some_and(|a| {
                            a.act == Wait && (a.room == r.depot || a.room == r.stop)
                        })
                        && r.walking > 0
                });
            if !valid {
                return Err(invalid());
            }
        }
        Ok(())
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

    pub(crate) fn salt_counter_waiting_to_reopen(&self, room: Id) -> bool {
        self.s.missed_freight.as_ref().is_some_and(|miss| {
            miss.serving.is_none()
                && miss.delivery.as_ref().is_some_and(
                    |delivery| matches!(delivery.payload, Payload::Supply { to, .. } if to == room),
                )
        }) && self
            .salt_counter()
            .is_some_and(|counter| counter.room == room && counter.bags > 0)
    }

    /// The first staffed salt shift after this load actually reached the shelf.
    pub(crate) fn record_salt_recovery(&mut self, i: Id, room: Id) {
        if !self.salt_counter_waiting_to_reopen(room) {
            return;
        }
        let miss = self.s.missed_freight.as_ref().unwrap();
        let order = miss.order;
        let delivery = miss.delivery.as_ref().unwrap().id;
        self.log(
            i,
            "freight",
            "serving",
            None,
            "started serving at the restocked salt counter".into(),
            Payload::Freight { order, to: room },
            vec![delivery],
        );
        self.s.missed_freight.as_mut().unwrap().serving = self.s.events.back().cloned();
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
            // The next collection can go on foot if no vehicle still can run.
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
            pickup: None,
            delivery: None,
            serving: None,
            supper: None,
        });
        self.drop_order(i);
        self.start(i, Wait, line.depot, RETRY_MINUTES);
        true
    }

    /// Each shop the vehicles serve, with the stop its road ends at.
    fn freight_route_stops(&self) -> Vec<(Run, Id)> {
        self.shop_runs()
            .into_iter()
            .chain(self.cart_runs().into_iter().skip(1))
            .filter_map(|run| Some((run, self.s.data.freight_stop(run.depot, run.station)?)))
            .collect()
    }

    /// The shop run an order book line belongs to.
    fn freight_run_of(&self, line: &Order) -> Option<Run> {
        self.freight_route_stops()
            .into_iter()
            .map(|(run, _)| run)
            .find(|run| (run.part, run.depot, run.station) == (line.part, line.depot, line.station))
    }

    /// Whether this resident is driving a freight trip.
    pub(crate) fn hauling_freight(&self, i: Id) -> bool {
        self.trip_of(i).is_some()
    }

    fn trip_of(&self, i: Id) -> Option<(usize, FreightTrip)> {
        self.s
            .freight_trips
            .iter()
            .enumerate()
            .find(|(_, trip)| trip.driver == i)
            .map(|(k, trip)| (k, *trip))
    }

    fn trip_mut(&mut self, i: Id) -> &mut FreightTrip {
        self.s
            .freight_trips
            .iter_mut()
            .find(|trip| trip.driver == i)
            .expect("driver has a trip")
    }

    fn vehicle_holder(&self, vehicle: Vehicle) -> Option<Id> {
        self.s
            .freight_trips
            .iter()
            .find(|trip| trip.vehicle == vehicle)
            .map(|trip| trip.driver)
    }

    fn vehicle_free(&self, vehicle: Vehicle) -> bool {
        !self.s.freight_truck_unavailable
            && self.vehicle_holder(vehicle).is_none()
            && !self.held_roadside(vehicle)
    }

    /// A vehicle the roadside needs: the truck left empty on the road, or the
    /// cart on its way out to take a lot off it.
    fn held_roadside(&self, vehicle: Vehicle) -> bool {
        self.s.road_recovery.is_some_and(|r| match vehicle {
            Vehicle::Truck => r.stranded,
            Vehicle::Cart => r.replacement,
        })
    }

    fn reserve_vehicle(&mut self, trip: FreightTrip) -> bool {
        if self.s.freight_truck_unavailable
            || self.held_roadside(trip.vehicle)
            || self.trip_of(trip.driver).is_some()
            || reservation::reserve(self.vehicle_holder(trip.vehicle), trip.driver).is_none()
        {
            return false;
        }
        self.s.freight_trips.push(trip);
        true
    }

    fn release_vehicle(&mut self, driver: Id) -> Option<FreightTrip> {
        let (index, trip) = self.trip_of(driver)?;
        reservation::release(self.vehicle_holder(trip.vehicle), driver, || {
            self.s.freight_trips.remove(index);
        });
        Some(trip)
    }

    /// Whether this order's bags ride on a vehicle as its second stop.
    pub(super) fn freight_aboard(&self, order: usize) -> bool {
        self.s.freight_trips.iter().any(|t| t.then == Some(order))
    }

    /// Road speed of the vehicle this resident drives, metres per minute.
    pub(crate) fn freight_speed(&self, i: Id) -> f64 {
        self.trip_of(i)
            .map_or(Vehicle::Truck.speed(), |(_, trip)| trip.vehicle.speed())
    }

    pub(super) fn freight_vehicle_name(&self, i: Id) -> &'static str {
        self.trip_of(i)
            .map_or(Vehicle::Truck.name(), |(_, trip)| trip.vehicle.name())
    }

    /// Every depot vehicle, out on a road or parked at the depot.
    pub fn freight_fleet(&self) -> Vec<FreightTruck> {
        let routes = self.freight_route_stops();
        let Some(&first) = routes.first() else {
            return vec![];
        };
        let aboard = |k: usize| {
            let o = self.s.orders[k];
            FreightDrop {
                shop: o.station,
                stop: self
                    .s
                    .data
                    .freight_stop(o.depot, o.station)
                    .unwrap_or(o.station),
                order: OrderId::at(k).number(),
                units: o.batch,
            }
        };
        Vehicle::FLEET
            .into_iter()
            .filter_map(|vehicle| {
                let trip = self
                    .s
                    .freight_trips
                    .iter()
                    .find(|t| t.vehicle == vehicle)
                    .copied();
                let Some(trip) = trip else {
                    if self.s.freight_truck_unavailable {
                        return None;
                    }
                    // Left empty on the road, the truck still stands where it
                    // stalled while its driver works on it.
                    if let Some(r) = self
                        .s
                        .road_recovery
                        .filter(|r| r.stranded && vehicle == Vehicle::Truck)
                    {
                        return Some(FreightTruck {
                            vehicle,
                            depot: r.depot,
                            pier: r.stop,
                            market: first.0.station,
                            driver: Some(r.driver),
                            order: None,
                            stage: Some(FreightStage::Stalled),
                            units: 0,
                            then: None,
                            recovery: Some(r),
                            cargo: self.cargo_label(first.0.part),
                        });
                    }
                    // The truck usually serves the market, the cart the shed.
                    let (run, stop) = if vehicle == Vehicle::Truck {
                        first
                    } else {
                        routes
                            .iter()
                            .rev()
                            .find(|(run, _)| {
                                !self.perishable(run.part)
                                    && self.s.data.rooms[run.station].key != ISLAND_STORE
                            })
                            .copied()
                            .unwrap_or(first)
                    };
                    return Some(FreightTruck {
                        vehicle,
                        depot: run.depot,
                        pier: stop,
                        market: run.station,
                        driver: None,
                        order: None,
                        stage: None,
                        units: 0,
                        then: None,
                        recovery: self.s.road_recovery.filter(|_| vehicle == Vehicle::Truck),
                        cargo: self.cargo_label(run.part),
                    });
                };
                let order = self.s.orders[trip.order];
                Some(FreightTruck {
                    vehicle,
                    depot: order.depot,
                    pier: self.s.data.freight_stop(order.depot, order.station)?,
                    market: order.station,
                    driver: Some(trip.driver),
                    order: Some(OrderId::at(trip.order).number()),
                    stage: Some(trip.stage),
                    units: order.batch + usize::from(order.reserved.is_some()),
                    then: trip.then.map(aboard),
                    recovery: self.s.road_recovery.filter(|_| vehicle == Vehicle::Truck),
                    cargo: self.cargo_label(order.part),
                })
            })
            .collect()
    }

    /// Both shops out of salt and asked for at once, with the depot store as
    /// full as it holds: the opening of the two-road freight scene. The shops'
    /// own hands then decide who takes which vehicle.
    pub fn freight_routes_scene(seed: u64) -> Self {
        let mut sim = Self::new(seed, VILLAGE);
        let runs: Vec<Run> = sim
            .shop_runs()
            .into_iter()
            .filter(|run| !sim.perishable(run.part))
            .collect();
        for run in &runs {
            sim.s.container_inventory[run.shelf][run.part].count = 0;
        }
        if let Some(run) = runs.first() {
            sim.s.container_inventory[run.cabinet][run.part].count = 0;
            let room = sim.s.data.containers[run.cabinet]
                .capacity
                .saturating_sub(sim.container_load(run.cabinet));
            sim.s.container_inventory[run.cabinet][run.part].count = room;
        }
        sim.write_orders();
        sim
    }

    /// Matched Preview starts as the clerk collects salt and Nessa waits
    /// at the Market for the afternoon shop.
    pub fn freight_supper_scene(seed: u64, missed: bool) -> Self {
        let mut sim = Self::new(seed, VILLAGE);
        sim.advance(5 * 1440 + 12 * 60 + 30);
        let run = sim.shop_run().expect("Market freight route");
        let clerk = sim.station_keeper(&run).expect("Market clerk");
        let nessa = sim
            .s
            .data
            .people
            .iter()
            .position(|p| p.name == "Nessa Sill")
            .expect("Sill House shopper");
        let home = sim.s.data.people[nessa].home;
        let (mut state, mut agents) = sim.snapshot();
        state.freight_truck_unavailable = missed;
        state.container_inventory[run.shelf][run.part].count = 0;
        for (i, room, wait) in [(clerk, run.depot, 1), (nessa, run.station, 40)] {
            let a = &mut agents[i];
            a.room = room;
            a.target = room;
            a.act = Wait;
            a.start = state.clock.now;
            a.end = state.clock.now + wait;
            a.plan = None;
            a.seat = None;
            a.partner = None;
            a.task = None;
            a.chore_run = None;
        }
        agents[nessa].inventory[run.part].count = 0;
        agents[nessa].hunger = 0;
        agents[nessa].fatigue = 100;
        agents[nessa].money = agents[nessa].money.max(20);
        let mut sim = Self::restore(state, agents).expect("valid supper start");
        for bin in [sim.larder(home), sim.cupboard(home)].into_iter().flatten() {
            for (item, stock) in sim
                .s
                .data
                .items
                .iter()
                .zip(&mut sim.s.container_inventory[bin])
            {
                if item.category == "meal" || item.key == SHOP_GOOD {
                    stock.count = 0;
                }
            }
        }
        for key in ["dried-kelp", "smoked-fish", "rye-flour", "stove-wood"] {
            let item = sim.s.data.item_id(key).expect("supper ingredient");
            if sim.stores_of(home, item) == 0 {
                sim.stow_stores(home, item, 1);
            }
        }
        sim.write_order(run);
        if sim.reserve_for_order(clerk) {
            let end = sim.get(clerk).end;
            sim.s.clock.queue.remove(&(end, clerk));
            if !sim.begin_freight_loading(clerk) {
                sim.s.clock.schedule(end, clerk);
            }
        }
        sim
    }

    /// The depot truck, as the first freight slice watched it.
    pub fn freight_truck(&self) -> Option<FreightTruck> {
        self.freight_fleet()
            .into_iter()
            .find(|truck| truck.vehicle == Vehicle::Truck)
    }

    /// Each shop's road, its open order, and which vehicle serves it. The
    /// market's fish travels the market's own road, so it adds no second road:
    /// its trips show in the fleet instead.
    pub fn freight_routes(&self) -> Vec<FreightRoute> {
        self.freight_route_stops()
            .into_iter()
            .filter(|(run, _)| !self.perishable(run.part))
            .map(|(run, stop)| {
                let open = self.order_line(&run).map(|(id, _)| id.0);
                let trips = &self.s.freight_trips;
                FreightRoute {
                    depot: run.depot,
                    stop,
                    shop: run.station,
                    order: open.map(|k| OrderId::at(k).number()),
                    serving: open
                        .and_then(|k| {
                            trips
                                .iter()
                                .find(|t| t.order == k && t.stage != FreightStage::Stalled)
                        })
                        .map(|t| t.vehicle),
                    next: open
                        .and_then(|k| trips.iter().find(|t| t.then == Some(k)))
                        .map(|t| t.vehicle),
                }
            })
            .collect()
    }

    fn freight_leg_open(&self, i: Id, from: Id, to: Id) -> bool {
        self.road_open()
            && self.s.data.can_enter(i, to)
            && !self.apron_leg_closed(i, from, to)
            && self.present[to].len() + self.reserved[to] < self.s.data.rooms[to].capacity
    }

    /// Whether this resident can drive from the depot to the shop's stop now.
    fn freight_road_open(&self, i: Id, run: &Run, stop: Id) -> bool {
        self.freight_leg_open(i, run.depot, stop)
            && self
                .s
                .data
                .route_for(
                    i,
                    run.depot,
                    if self.s.data.rooms[run.station].key == ISLAND_STORE {
                        stop
                    } else {
                        run.station
                    },
                )
                .is_some_and(|path| path.first() == Some(&stop))
    }

    pub(super) fn legacy_freight_load(&self, order: &Order) -> usize {
        self.freight_run_of(order)
            .map_or(0, |run| self.freight_load(run, TRUCK_BATCH))
    }

    /// Bags a vehicle of this capacity would take for one shop now.
    pub(in crate::supply) fn freight_load(&self, run: Run, capacity: usize) -> usize {
        let space = self.s.data.containers[run.shelf]
            .capacity
            .saturating_sub(self.container_load(run.shelf));
        capacity
            .min(TRUCK_BATCH)
            .min(space)
            .min(self.stock(run.cabinet, run.part))
    }

    pub(in crate::supply) fn is_freight_loading(&self, i: Id) -> bool {
        self.trip_of(i)
            .is_some_and(|(_, trip)| trip.stage == FreightStage::Loading)
    }

    /// Bags loaded for an order go back into the depot store.
    fn unload_at_depot(&mut self, k: usize) {
        let line = self.s.orders[k];
        if line.batch == 0 || line.filled.is_some() {
            return;
        }
        let Some(run) = self.freight_run_of(&line) else {
            return;
        };
        let space = self.s.data.containers[run.cabinet]
            .capacity
            .saturating_sub(self.container_load(run.cabinet));
        let returned = line.batch.min(space);
        self.s.container_inventory[run.cabinet][run.part].count += returned;
        // A full depot leaves the rest in the open order for the next pickup.
        self.s.orders[k].batch -= returned;
        if self.s.orders[k].batch == 0 {
            self.s.orders[k].spoils = None;
        }
    }

    fn freight_log(&mut self, i: Id, k: usize, kind: &str, detail: String) {
        let to = self.s.orders[k].station;
        self.log(
            i,
            "freight",
            kind,
            None,
            detail,
            Payload::Freight {
                order: OrderId::at(k).number(),
                to,
            },
            vec![],
        );
        self.pin_cart_freight_event();
    }

    fn freight_news(&mut self, i: Id, kind: &str, detail: String) {
        let (_, trip) = self.trip_of(i).expect("assigned vehicle");
        self.freight_log(i, trip.order, kind, detail);
    }

    /// The other shop's waiting order, if the vehicle has room for some of it
    /// and its road is open: its bags come off the store with this load.
    fn share_load(&mut self, i: Id, run: &Run, spare: usize) -> Option<usize> {
        if spare == 0 {
            return None;
        }
        let (other, stop) = self.freight_route_stops().into_iter().find(|(other, _)| {
            self.s.data.rooms[other.station].key != ISLAND_STORE
                && other.station != run.station
                && other.depot == run.depot
                && other.part == run.part
        })?;
        let (id, line) = self.order_line(&other)?;
        if line.carrier.is_some()
            || line.batch != 0
            || self.freight_aboard(id.0)
            || !self.freight_collection_due(id.number())
            || !self.freight_road_open(i, &other, stop)
        {
            return None;
        }
        let units = self.freight_load(other, spare);
        if units == 0 {
            return None;
        }
        self.s.container_inventory[other.cabinet][other.part].count -= units;
        self.line_mut(id).batch = units;
        Some(id.0)
    }

    pub(crate) fn begin_freight_loading(&mut self, i: Id) -> bool {
        if self.trip_of(i).is_some() {
            return false;
        }
        let Some((id, line)) = self.order_of(i) else {
            return false;
        };
        let here = self.get(i).room;
        let Some(run) = self.freight_run_of(&line).filter(|run| run.depot == here) else {
            return false;
        };
        let Some(stop) = self.s.data.freight_stop(run.depot, run.station) else {
            return false;
        };
        if self
            .s
            .cart_freight
            .as_ref()
            .is_some_and(|c| c.workshop_order == id.0)
        {
            return self.begin_wheelset_loading(i, id, line, run, stop);
        }
        let island = self.s.data.rooms[run.station].key == ISLAND_STORE;
        let minimum = if island { 0 } else { SHOP_BATCH };
        let want = if island && line.batch > 0 {
            line.batch
        } else {
            self.freight_load(run, if island { SHOP_BATCH } else { TRUCK_BATCH })
        };
        if (!island && line.batch != 0) || want <= minimum {
            return false;
        }
        let shop = self.s.data.rooms[run.station].name.clone();
        let market = self.shop_run() == Some(run);
        if self.s.freight_truck_unavailable || !self.freight_road_open(i, &run, stop) {
            if island {
                self.start(i, Wait, here, RETRY_MINUTES);
                return true;
            }
            let why = if self.s.freight_truck_unavailable {
                "the depot truck was unavailable"
            } else {
                "no vehicle could use the road"
            };
            // The market's missed load costs a counter shift; the shed's hand
            // carries what they can.
            return market && self.miss_freight_collection(i, id, line, why);
        }
        let free: Vec<Vehicle> = Vehicle::FLEET
            .into_iter()
            .filter(|&v| {
                self.vehicle_free(v) && (v != Vehicle::Cart || self.s.cart_freight.is_none())
            })
            .collect();
        // The truck serves the Market's quay route. Keeping the cart at the
        // depot leaves it available for the shed lane or an iced load rescue.
        let perishable = self.perishable(run.part);
        let pick = free
            .iter()
            .copied()
            .find(|&v| (market || perishable) && v == Vehicle::Truck)
            .or_else(|| {
                free.iter()
                    .copied()
                    .filter(|v| v.capacity() >= want)
                    .min_by_key(|v| v.capacity())
            })
            .or_else(|| free.iter().copied().max_by_key(|v| v.capacity()))
            .filter(|v| want.min(v.capacity()) > minimum);
        let Some(vehicle) = pick else {
            if island {
                self.start(i, Wait, here, RETRY_MINUTES);
                return true;
            }
            return self.freight_busy(i, id, run, want, &shop);
        };
        if !self.reserve_vehicle(FreightTrip {
            driver: i,
            order: id.0,
            stage: FreightStage::Loading,
            vehicle,
            then: None,
        }) {
            return self.freight_busy(i, id, run, want, &shop);
        }
        let load = want.min(vehicle.capacity());
        self.s.container_inventory[run.cabinet][run.part].count -= load - line.batch;
        self.line_mut(id).batch = load;
        let spoils = perishable.then(|| self.s.clock.now + super::FRESH_MINUTES);
        self.line_mut(id).spoils = spoils;
        let then = if island {
            None
        } else {
            self.share_load(i, &run, vehicle.capacity() - load)
        };
        self.trip_mut(i).then = then;
        let left = if vehicle != Vehicle::Truck && want > load {
            format!(
                " The depot truck is out, so {} bags stay in the store",
                want - load
            )
        } else {
            String::new()
        };
        let ice = spoils.map_or(String::new(), |t| {
            format!(
                " They are packed on ice that lasts until {}",
                clock_words(t)
            )
        });
        self.freight_news(
            i,
            "loading",
            format!(
                "is loading {} onto the {} for the {shop}.{left}{ice}",
                self.cargo_words(run.part, load),
                vehicle.name()
            ),
        );
        if let Some(b) = then {
            let other = self.s.orders[b];
            let other_shop = self.s.data.rooms[other.station].name.clone();
            self.freight_log(
                i,
                b,
                "shared",
                format!(
                    "put {} bags for the waiting {other_shop} on the {} too: it has room, and it will go on there by way of the depot after the {shop}",
                    other.batch,
                    vehicle.name()
                ),
            );
        }
        self.start(i, Wait, run.depot, LOADING_MINUTES);
        true
    }

    fn begin_wheelset_loading(
        &mut self,
        i: Id,
        id: OrderId,
        line: Order,
        run: Run,
        stop: Id,
    ) -> bool {
        if line.reserved.is_none() {
            return false;
        }
        if !self.freight_road_open(i, &run, stop)
            || !self.reserve_vehicle(FreightTrip {
                driver: i,
                order: id.0,
                stage: FreightStage::Loading,
                vehicle: Vehicle::Cart,
                then: None,
            })
        {
            self.defer_wheelset(i, id.0, run.depot, "delayed");
            return true;
        }
        self.freight_news(
            i,
            "loading",
            "is loading the Workshop wheelset onto the utility cart".into(),
        );
        self.start(i, Wait, run.depot, LOADING_MINUTES);
        true
    }

    fn defer_wheelset(&mut self, i: Id, order: usize, depot: Id, kind: &str) {
        let reason = if !self.road_open() {
            "high winds closed the road"
        } else if self.s.freight_truck_unavailable {
            "the utility cart was taken out of service"
        } else if !self.vehicle_free(Vehicle::Cart) {
            "the utility cart is unavailable"
        } else {
            "the road to Market walk is blocked"
        };
        if !self.s.events.iter().rev().take(96).any(|e| {
            e.kind == kind && matches!(e.payload, Payload::Freight { order: n, .. } if n == OrderId::at(order).number())
        }) {
            let detail = if kind == "cancelled" {
                format!("released the utility cart before departure because {reason}. The wheelset stayed at the Harbor depot")
            } else {
                format!("left the wheelset at the Harbor depot because {reason}. The repair bench still waits")
            };
            self.freight_log(i, order, kind, detail);
        }
        self.drop_order(i);
        self.start(i, Wait, depot, RETRY_MINUTES);
    }

    /// Both vehicles are out. Wait for one already driving back empty, or
    /// carry one hand batch now.
    fn freight_busy(&mut self, i: Id, id: OrderId, run: Run, want: usize, shop: &str) -> bool {
        let coming = self
            .s
            .freight_trips
            .iter()
            .find(|t| t.stage == FreightStage::Returning && t.then.is_none())
            .map(|t| t.vehicle);
        let order = id.number();
        let told = |sim: &Sim, kind: &str| {
            sim.s.events.iter().rev().take(64).any(|e| {
                e.actor == i
                    && e.kind == kind
                    && matches!(e.payload, Payload::Freight { order: o, .. } if o == order)
            })
        };
        if let Some(vehicle) = coming {
            if !told(self, "wait") {
                self.freight_log(
                    i,
                    id.0,
                    "wait",
                    format!(
                        "is waiting at the depot with {want} bags for the {shop}: the {} is on its way back",
                        vehicle.name()
                    ),
                );
            }
            self.start(i, Wait, run.depot, RETRY_MINUTES);
            return true;
        }
        if !told(self, "by-hand") {
            self.freight_log(
                i,
                id.0,
                "by-hand",
                format!(
                    "is carrying {SHOP_BATCH} bags to the {shop} by hand: the depot truck and the utility cart are both out"
                ),
            );
        }
        false
    }

    /// Loading is done: the vehicle sets out.
    pub(in crate::supply) fn freight_depart(&mut self, i: Id) {
        self.trip_mut(i).stage = FreightStage::Outbound;
    }

    pub(crate) fn driving_freight(&self, i: Id, from: Id, to: Id) -> bool {
        let Some((_, trip)) = self.trip_of(i) else {
            return false;
        };
        let order = self.s.orders[trip.order];
        let Some(stop) = self.s.data.freight_stop(order.depot, order.station) else {
            return false;
        };
        match trip.stage {
            FreightStage::Outbound => (from, to) == (order.depot, stop),
            FreightStage::Returning => (from, to) == (stop, order.depot),
            _ => false,
        }
    }

    pub(super) fn freight_plan(&mut self, i: Id, act: Act, to: Id) {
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

    /// Ends a trip, putting any bags still aboard back in the depot store.
    fn end_trip(&mut self, i: Id) {
        if let Some(b) = self.release_vehicle(i).and_then(|trip| trip.then) {
            self.unload_at_depot(b);
        }
    }

    // The existing truck starts with seed-dependent wear. A roadside repair
    // resets the service interval. Each completed loaded leg adds one unit.
    const SERVICE_INTERVAL: u64 = 48;

    fn truck_wear(&self) -> u64 {
        self.s
            .truck_wear
            .unwrap_or_else(|| draw(self.s.seed, 0, 451) % (Self::SERVICE_INTERVAL + 1))
    }

    pub(crate) fn next_truck_stall(&self) -> Minute {
        if self.s.road_recovery.is_some() || self.truck_wear() < Self::SERVICE_INTERVAL {
            return Minute::MAX;
        }
        self.s
            .freight_trips
            .iter()
            .find_map(|trip| {
                let a = self.get(trip.driver);
                (trip.vehicle == Vehicle::Truck
                    && trip.stage == FreightStage::Outbound
                    && a.act == Travel
                    && a.end > a.start + 1)
                    .then(|| a.start + (a.end - a.start) / 2)
                    .filter(|&at| at > self.s.clock.now)
            })
            .unwrap_or(Minute::MAX)
    }

    pub(crate) fn stall_truck(&mut self) {
        let trip = *self
            .s
            .freight_trips
            .iter()
            .find(|t| t.vehicle == Vehicle::Truck)
            .unwrap();
        let i = trip.driver;
        let a = self.get(i);
        let (depot, stop, end) = (a.room, a.target, a.end);
        let elapsed = self.s.clock.now - a.start;
        let remaining = end - self.s.clock.now;
        self.s.clock.queue.remove(&(end, i));
        self.reserved[stop] -= 1;
        self.trip_mut(i).stage = FreightStage::Stalled;
        let line = self.s.orders[trip.order];
        let shop = &self.s.data.rooms[line.station].name;
        let road = &self.s.data.rooms[stop].name;
        let event = self.log(i, "freight", "breakdown", None,
            format!("stopped the depot truck on the road to {road} when a worn belt slipped. The {shop} is waiting for {}", self.cargo_words(line.part, line.batch)),
            Payload::Freight { order: OrderId::at(trip.order).number(), to: line.station }, vec![]);
        self.s.roadside_outcome = None;
        self.s.road_recovery = Some(RoadRecovery {
            driver: i,
            depot,
            stop,
            fraction: elapsed as f64 / (elapsed + remaining) as f64,
            responder: None,
            walking: 0,
            arrived: false,
            returning: false,
            elapsed,
            remaining,
            event,
            order: OrderId::at(trip.order).number(),
            replacement: false,
            stranded: false,
        });
        self.continue_stalled_truck(i);
    }

    pub(crate) fn continue_road_responder(&mut self, i: Id) -> bool {
        let Some(r) = self.s.road_recovery.filter(|r| r.responder == Some(i)) else {
            return false;
        };
        if r.returning {
            self.s.road_recovery = None;
            return false;
        }
        if r.stranded {
            // Alone with an empty truck, the driver reseats the belt and
            // brings it back, which frees it for the next booking.
            self.s.road_recovery = None;
            self.s.truck_wear = Some(0);
            let to = (r.order as usize)
                .checked_sub(1)
                .and_then(|k| self.s.orders.get(k))
                .map_or(r.depot, |line| line.station);
            self.log(
                i,
                "freight",
                "truck recovered",
                None,
                "reseated the empty depot truck's belt alone and drove it back to the depot".into(),
                Payload::Freight { order: r.order, to },
                vec![r.event],
            );
            return false;
        }
        // The driver advances the shared roadside activity once both turns
        // are due. The responder cannot choose a new activity mid-repair.
        true
    }

    /// A resident standing in one of these rooms who can drop what they are
    /// doing to help at the stalled truck.
    fn roadside_helper(&self, i: Id, r: &RoadRecovery, rooms: &[Id]) -> Option<Id> {
        rooms.iter().find_map(|&here| {
            self.present[here].iter().copied().find(|&j| {
                j != i
                    && self.available_roadside_helper(j)
                    && !self.apron_leg_closed(j, r.depot, r.stop)
            })
        })
    }

    pub(crate) fn available_roadside_helper(&self, i: Id) -> bool {
        let a = self.get(i);
        self.active_resident(i).is_some()
            && self.s.data.people[i].machine.is_none()
            && matches!(a.act, Personal | Rest | Work | Wait)
            && a.end > self.s.clock.now
            && a.order.is_none()
            && a.carried.is_none()
            && a.partner.is_none()
            && a.errand.is_none()
            && a.swim.is_none()
            && a.ill_until <= self.s.clock.now
            && self.clinic_role(i).is_none()
            && !self.hauling_freight(i)
    }

    fn continue_stalled_truck(&mut self, i: Id) -> bool {
        let mut r = self.s.road_recovery.expect("stalled truck");
        let now = self.s.clock.now;
        let trip = self.trip_of(i).unwrap().1;
        let line = self.s.orders[trip.order];
        let payload = Payload::Freight {
            order: OrderId::at(trip.order).number(),
            to: line.station,
        };
        // Only an iced lot has a deadline; salt waits on the road for as long
        // as it takes.
        let spoils = line.spoils.filter(|_| self.perishable(line.part));
        if r.responder.is_none() && spoils.is_some_and(|t| now >= t) {
            return self.spoil_on_road(i, trip, r);
        }
        let mut delay = RETRY_MINUTES;
        if let Some(helper) = r.responder {
            let here = self.get(helper).room;
            if r.replacement {
                if r.arrived {
                    return self.hand_over_to_cart(i, helper, trip, r);
                }
                r.arrived = true;
                let (driver, crew) = (
                    self.s.data.people[i].name.clone(),
                    self.s.data.people[helper].name.clone(),
                );
                r.event = self.log(
                    helper,
                    "freight",
                    "roadside transfer",
                    Some(i),
                    format!(
                        "pulled the utility cart up beside the stalled depot truck. {crew} and {driver} are lifting the {} across",
                        self.cargo_words(line.part, line.batch)
                    ),
                    payload,
                    vec![r.event],
                );
                self.s.road_recovery = Some(r);
                self.start(helper, Wait, here, LOADING_MINUTES);
                self.start(i, Wait, r.depot, LOADING_MINUTES);
                return true;
            }
            if !r.arrived {
                r.arrived = true;
                r.event = self.log(
                    helper,
                    "freight",
                    "roadside help",
                    Some(i),
                    "reached the stalled depot truck and is reseating its drive belt".into(),
                    payload,
                    vec![r.event],
                );
            } else if self.freight_leg_open(i, r.depot, r.stop) {
                self.log(
                    i,
                    "freight",
                    "roadside recovery",
                    Some(helper),
                    format!(
                        "got the depot truck moving again with {} still aboard for the {}",
                        self.cargo_words(line.part, line.batch),
                        self.s.data.rooms[line.station].name
                    ),
                    payload,
                    vec![r.event],
                );
                self.s.roadside_outcome = self.s.events.back().cloned();
                r.returning = true;
                self.s.road_recovery = Some(r);
                self.s.truck_wear = Some(0);
                self.start(helper, Wait, here, r.walking);
                self.trip_mut(i).stage = FreightStage::Outbound;
                self.reserved[r.stop] += 1;
                self.start(i, Travel, r.stop, r.remaining);
                // Preserve the fraction already driven for the vehicle pose.
                self.edit(i).start = now - r.elapsed;
                return true;
            }
            self.start(helper, Wait, here, delay);
        } else if self.road_open() {
            // An iced lot goes on in the depot's free utility cart when someone
            // at the depot can drive it out and load it before the ice runs out.
            let cart_ready = spoils.is_some()
                && trip.then.is_none()
                && line.batch <= Vehicle::Cart.capacity()
                && self.s.cart_freight.is_none()
                && self.vehicle_free(Vehicle::Cart);
            let drive = ((self.s.data.leg(r.depot, r.stop).length() * r.fraction)
                / Vehicle::Cart.speed())
            .ceil()
            .max(1.) as Minute;
            let cart_helper = self
                .roadside_helper(i, &r, &[r.depot])
                .filter(|_| cart_ready)
                .filter(|_| spoils.is_some_and(|t| now + drive + LOADING_MINUTES < t));
            if let Some(helper) = cart_helper {
                let end = self.get(helper).end;
                self.s.clock.queue.remove(&(end, helper));
                self.start(helper, Wait, r.depot, drive);
                r.responder = Some(helper);
                r.walking = drive;
                r.replacement = true;
                delay = drive;
                let ice = spoils.map_or(String::new(), clock_words);
                r.event = self.log(
                    helper,
                    "freight",
                    "roadside response",
                    Some(i),
                    format!(
                        "took the utility cart out to the stalled depot truck: the {} aboard are on ice only until {ice}",
                        self.cargo_words(line.part, line.batch)
                    ),
                    payload,
                    vec![r.event],
                );
            } else if let Some(helper) = self.roadside_helper(i, &r, &[r.depot, r.stop]) {
                let a = self.get(helper);
                let (here, end) = (a.room, a.end);
                let fraction = if here == r.depot {
                    r.fraction
                } else {
                    1. - r.fraction
                };
                let walk = self
                    .paced_minutes(
                        helper,
                        (self.leg_minutes(r.depot, r.stop) as f64 * fraction).ceil() as Minute,
                    )
                    .max(1);
                // A belt fixed after the ice has gone saves nothing.
                if spoils.is_none_or(|t| now + walk < t) {
                    delay = walk;
                    self.s.clock.queue.remove(&(end, helper));
                    self.start(helper, Wait, here, delay);
                    r.responder = Some(helper);
                    r.walking = delay;
                    r.event = self.log(
                        helper,
                        "freight",
                        "roadside response",
                        Some(i),
                        "is walking out to help with the stalled depot truck".into(),
                        payload,
                        vec![r.event],
                    );
                }
            }
        }
        if let Some(t) = spoils.filter(|_| r.responder.is_none()) {
            // Come back to the lot no later than the minute it spoils.
            delay = delay.min(t.saturating_sub(now).max(1));
        }
        self.s.road_recovery = Some(r);
        self.start(i, Wait, r.depot, delay);
        true
    }

    /// The cart is loaded at the roadside. In one step the truck's trip ends,
    /// the cart's trip takes the same order line and the same counted crates,
    /// and the cart drives on from where the truck stopped. The truck stays on
    /// the road with its driver until the belt is reseated.
    fn hand_over_to_cart(
        &mut self,
        i: Id,
        helper: Id,
        trip: FreightTrip,
        mut r: RoadRecovery,
    ) -> bool {
        let now = self.s.clock.now;
        let k = trip.order;
        let line = self.s.orders[k];
        let carried = self.get(i).order;
        if carried.is_none() || !self.freight_leg_open(helper, r.depot, r.stop) {
            // The road ahead filled on the minute: both wait by the vehicles.
            self.start(helper, Wait, r.depot, RETRY_MINUTES);
            self.s.road_recovery = Some(r);
            self.start(i, Wait, r.depot, RETRY_MINUTES);
            return true;
        }
        self.release_vehicle(i);
        self.s.freight_trips.push(FreightTrip {
            driver: helper,
            order: k,
            stage: FreightStage::Outbound,
            vehicle: Vehicle::Cart,
            then: None,
        });
        self.edit(i).order = None;
        self.edit(helper).order = carried;
        self.line_mut(OrderId::at(k)).carrier = Some(helper);
        // The cart is slower, so the same stretch of road takes it longer.
        let slower = |m: Minute| {
            ((m as f64 * Vehicle::Truck.speed() / Vehicle::Cart.speed()).ceil() as Minute).max(1)
        };
        let (elapsed, remaining) = (slower(r.elapsed), slower(r.remaining));
        self.reserved[r.stop] += 1;
        self.start(helper, Travel, r.stop, remaining);
        // The cart's pose starts where the truck stopped.
        self.edit(helper).start = now.saturating_sub(elapsed);
        let (driver, shop) = (
            self.s.data.people[i].name.clone(),
            self.s.data.rooms[line.station].name.clone(),
        );
        r.event = self.log(
            helper,
            "freight",
            "transfer",
            Some(i),
            format!(
                "drove the utility cart on toward the {shop} with the {} {driver} handed over from the stalled depot truck",
                self.cargo_words(line.part, line.batch)
            ),
            Payload::Freight {
                order: OrderId::at(k).number(),
                to: line.station,
            },
            vec![r.event],
        );
        self.s.roadside_outcome = self.s.events.back().cloned();
        self.strand_truck(i, r);
        true
    }

    /// Nobody could reach the iced lot before it spoiled. It is written off
    /// on the road: the crates go back into no container, the order stays
    /// open for a fresh lot, and the shop stays short until one comes.
    fn spoil_on_road(&mut self, i: Id, trip: FreightTrip, mut r: RoadRecovery) -> bool {
        let k = trip.order;
        let line = self.s.orders[k];
        let lost = self.cargo_words(line.part, line.batch);
        let at = line.spoils.map_or(String::new(), clock_words);
        self.end_trip(i);
        self.edit(i).order = None;
        {
            let line = self.line_mut(OrderId::at(k));
            line.batch = 0;
            line.spoils = None;
            line.carrier = None;
        }
        let shop = self.s.data.rooms[line.station].name.clone();
        r.event = self.log(
            i,
            "freight",
            "spoiled",
            None,
            format!(
                "wrote off {lost} on the stalled depot truck: the ice ran out at {at} before any help could reach the road. The {shop} stays short"
            ),
            Payload::Freight {
                order: OrderId::at(k).number(),
                to: line.station,
            },
            vec![r.event],
        );
        self.s.roadside_outcome = self.s.events.back().cloned();
        self.strand_truck(i, r);
        true
    }

    /// The empty truck stays on the road while its own driver works on it.
    fn strand_truck(&mut self, i: Id, mut r: RoadRecovery) {
        r.responder = Some(i);
        r.replacement = false;
        r.stranded = true;
        r.arrived = false;
        r.walking = Self::BELT_MINUTES;
        self.s.road_recovery = Some(r);
        self.start(i, Wait, r.depot, Self::BELT_MINUTES);
    }

    /// How long one pair of hands takes to reseat the belt alone.
    const BELT_MINUTES: Minute = 40;

    /// A consignment uses the real crossing and one cargo place. A place is
    /// held only while its carrier is in flight, including across a reload.
    fn wait_for_freight_ferry(&mut self, i: Id, trip: FreightTrip, here: Id, shop: Id) -> bool {
        let d = &self.s.data;
        let Some(next) = d
            .route_for(i, here, shop)
            .and_then(|path| path.first().copied())
        else {
            return false;
        };
        let Some(ferry) = d.ferry_between(here, next) else {
            return false;
        };
        let cargo_aboard = self.s.freight_trips.iter().any(|other| {
            if other.driver == i || other.stage != FreightStage::AtPier {
                return false;
            }
            let carrier = self.get(other.driver);
            carrier.act == Travel
                && carrier.end > self.s.clock.now
                && self.s.orders[other.order].batch > 0
                && d.ferry_between(carrier.room, carrier.target) == Some(ferry)
        });
        let reason = match self.ferry_availability(here, next) {
            Availability::Available if !cargo_aboard => return false,
            Availability::Available => "the ferry's cargo place is occupied".into(),
            Availability::Unavailable(reason) => reason.describe(d),
            Availability::Queueable { .. } => "the ferry is full".into(),
            Availability::Unknown => return false,
        };
        if !self.s.events.iter().rev().any(|event| {
            event.kind == "ferry-wait"
                && matches!(event.payload,
                Payload::Freight { order, .. } if order == OrderId::at(trip.order).number())
        }) {
            self.freight_news(
                i,
                "ferry-wait",
                format!(
                    "is waiting at {} with consignment #{} for the Island store. {reason}",
                    self.s.data.rooms[here].name,
                    trip.order + 1
                ),
            );
        }
        self.start(i, Wait, here, RETRY_MINUTES);
        true
    }

    pub(crate) fn note_freight_boarding(&mut self, i: Id) {
        if let Some((_, trip)) = self.trip_of(i)
            && trip.stage == FreightStage::AtPier
            && self.s.orders[trip.order].batch > 0
            && self.s.data.rooms[self.s.orders[trip.order].station].key == ISLAND_STORE
        {
            self.freight_news(
                i,
                "ferry-boarding",
                format!(
                    "boarded the ferry with consignment #{} for the Island store",
                    trip.order + 1
                ),
            );
        }
    }

    pub(crate) fn continue_freight(&mut self, i: Id) -> bool {
        let Some((_, trip)) = self.trip_of(i) else {
            return false;
        };
        let order = self.s.orders[trip.order];
        let Some(stop) = self.s.data.freight_stop(order.depot, order.station) else {
            self.end_trip(i);
            return false;
        };
        let here = self.get(i).room;
        let shop = self.s.data.rooms[order.station].name.clone();
        let island = self.s.data.rooms[order.station].key == ISLAND_STORE;
        let vehicle = trip.vehicle.name();
        match trip.stage {
            FreightStage::Loading => {
                let wheelset = self.is_wheelset_order(OrderId::at(trip.order));
                if (wheelset && self.s.freight_truck_unavailable)
                    || !self
                        .freight_run_of(&order)
                        .is_some_and(|run| self.freight_road_open(i, &run, stop))
                {
                    self.end_trip(i);
                    self.unload_at_depot(trip.order);
                    if wheelset {
                        self.defer_wheelset(i, trip.order, order.depot, "cancelled");
                        return true;
                    }
                    let market = self
                        .shop_run()
                        .is_some_and(|run| run.station == order.station && run.part == order.part);
                    if island {
                        self.start(i, Wait, here, RETRY_MINUTES);
                        return true;
                    }
                    if market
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
                    self.end_trip(i);
                    self.unload_at_depot(trip.order);
                    return false;
                }
                if self.get(i).act != Travel || self.get(i).target != stop {
                    self.end_trip(i);
                }
            }
            FreightStage::Stalled => return self.continue_stalled_truck(i),
            FreightStage::Outbound => {
                if trip.vehicle == Vehicle::Truck {
                    self.s.truck_wear = Some(self.truck_wear() + 1);
                }
                self.trip_mut(i).stage = FreightStage::AtPier;
                let units = order.batch;
                if island {
                    self.freight_news(i, "unloading", format!("unloaded consignment #{} from the {vehicle} for the ferry to the {shop}", trip.order + 1));
                    self.freight_plan(i, Act::Supply, order.station);
                } else if order.reserved.is_some() {
                    self.freight_news(
                        i,
                        "unloading",
                        format!(
                            "parked the {vehicle} and is carrying the wheelset inside the {shop}"
                        ),
                    );
                    self.freight_plan(i, Act::Supply, order.station);
                } else if stop == order.station {
                    self.freight_news(
                        i,
                        "unloading",
                        format!(
                            "parked the {vehicle} at the {shop} door and is unloading {}",
                            self.cargo_words(order.part, units)
                        ),
                    );
                    self.fill_order(i);
                    self.start(i, Wait, here, 2);
                } else {
                    let pier = self.s.data.rooms[stop].name.clone();
                    self.freight_news(
                        i,
                        "unloading",
                        format!("parked the {vehicle} at the {pier} and is taking {} by trolley to the {shop}", self.cargo_words(order.part, units)),
                    );
                    self.freight_plan(i, Act::Supply, order.station);
                }
            }
            FreightStage::AtPier => {
                if self.s.orders[trip.order].filled.is_none() {
                    if island && self.wait_for_freight_ferry(i, trip, here, order.station) {
                        return true;
                    }
                    self.freight_plan(i, Act::Supply, order.station);
                } else if here != stop {
                    // Unloading filled the order. The driver can walk back to
                    // the vehicle and drive it home without taking another one.
                    self.freight_plan(i, Act::Wait, stop);
                } else if self.freight_leg_open(i, here, order.depot) {
                    self.trip_mut(i).stage = FreightStage::Returning;
                    self.freight_plan(i, Act::Wait, order.depot);
                    if self.get(i).act != Travel || self.get(i).target != order.depot {
                        self.trip_mut(i).stage = FreightStage::AtPier;
                        return true;
                    }
                    let detail = match trip.then.map(|b| self.s.orders[b]) {
                        Some(next) => format!(
                            "is driving the {vehicle} back by the depot after the {shop}, with {} bags still aboard for the {}",
                            next.batch, self.s.data.rooms[next.station].name
                        ),
                        None => format!(
                            "is driving the empty {vehicle} back to the depot after delivering to the {shop}"
                        ),
                    };
                    self.freight_news(i, "returning", detail);
                } else {
                    self.start(i, Wait, here, RETRY_MINUTES);
                }
            }
            FreightStage::Returning => {
                if let Some(b) = trip.then
                    && self.go_on_to(i, b)
                {
                    return true;
                }
                self.end_trip(i);
                return false;
            }
        }
        true
    }

    /// Back at the depot with the other shop's bags aboard: the driver takes
    /// that order as their own and drives on along its road.
    fn go_on_to(&mut self, i: Id, b: usize) -> bool {
        let line = self.s.orders[b];
        let Some(run) = self.freight_run_of(&line) else {
            return false;
        };
        let Some(stop) = self.s.data.freight_stop(run.depot, run.station) else {
            return false;
        };
        if line.filled.is_some()
            || line.carrier.is_some()
            || line.batch == 0
            || self.get(i).order.is_some()
            || !self.freight_road_open(i, &run, stop)
        {
            return false;
        }
        let request = self.get(i).cause;
        self.edit(i).order = Some(CarriedPart {
            part: run.part,
            cabinet: run.cabinet,
            from: run.depot,
            to: run.station,
            shelf: run.shelf,
            request,
            lifted: self.s.clock.now,
        });
        self.line_mut(OrderId::at(b)).carrier = Some(i);
        {
            let trip = self.trip_mut(i);
            trip.order = b;
            trip.then = None;
            trip.stage = FreightStage::Outbound;
        }
        self.freight_plan(i, Act::Supply, run.station);
        if self.get(i).act != Travel || self.get(i).target != stop {
            // The road filled up on the minute: the bags go back in the store
            // and the trip ends at the depot.
            self.edit(i).order = None;
            self.line_mut(OrderId::at(b)).carrier = None;
            self.unload_at_depot(b);
            return false;
        }
        let (vehicle, shop) = (
            self.freight_vehicle_name(i),
            self.s.data.rooms[run.station].name.clone(),
        );
        self.freight_news(
            i,
            "detour",
            format!(
                "drove the {vehicle} on from the depot with {} bags for the {shop}",
                line.batch
            ),
        );
        true
    }
}

#[cfg(test)]
mod reservation_tests {
    use super::*;

    #[test]
    fn wheelset_cancellation_releases_cart_without_moving_stock() {
        let cancelled = Sim::cart_freight_cancellation_scene(42).expect("wheelset starts loading");
        let commission = cancelled.s.cart_freight.clone().unwrap();
        let driver = commission.driver;
        let other = commission.collector;
        let (_, trip) = cancelled.trip_of(driver).unwrap();
        let serial = commission.wheelset;
        let wheel = cancelled.thing(serial).unwrap();
        assert!(matches!(wheel.place, Place::Stored(_)));
        assert_eq!(cancelled.vehicle_holder(Vehicle::Cart), Some(driver));

        let (mut state, agents) = cancelled.snapshot();
        state.freight_truck_unavailable = false;
        let mut control = Sim::restore(state, agents).unwrap();
        let (state, agents) = control.snapshot();
        let mut release_only = Sim::restore(state, agents).unwrap();
        let contender = FreightTrip {
            driver: other,
            ..trip
        };
        assert!(!release_only.reserve_vehicle(contender));
        assert!(release_only.release_vehicle(other).is_none());
        assert_eq!(release_only.vehicle_holder(Vehicle::Cart), Some(driver));
        let inventory = release_only.s.container_inventory.clone();
        assert!(release_only.release_vehicle(driver).is_some());
        assert_eq!(release_only.thing(serial), Some(wheel.clone()));
        assert_eq!(release_only.s.container_inventory, inventory);
        assert_eq!(
            release_only.part_claimant(serial),
            Some(OrderId::at(trip.order))
        );
        assert!(release_only.reserve_vehicle(contender));

        // A stale pickup must not move the load or consume its reservation.
        let order = OrderId::at(trip.order);
        assert_eq!(
            reservation::commit(release_only.part_claimant(serial), order, || {
                release_only
                    .transfer_thing(
                        serial,
                        Place::Carried(other),
                        Place::Carried(driver),
                        driver,
                    )
                    .then_some(())
            }),
            None,
        );
        assert_eq!(release_only.thing(serial), Some(wheel.clone()));
        assert_eq!(release_only.part_claimant(serial), Some(order));

        let (state, agents) = cancelled.snapshot();
        let mut cancelled = Sim::restore(state, agents).unwrap();
        let departure = cancelled.get(driver).end;
        cancelled.advance(departure);
        control.advance(departure);
        assert_eq!(cancelled.vehicle_holder(Vehicle::Cart), None);
        assert_eq!(cancelled.thing(serial), Some(wheel.clone()));
        assert!(!cancelled.spoken_for(serial));
        assert!(
            cancelled
                .cart_freight_events()
                .iter()
                .any(|e| e.kind == "cancelled")
        );
        assert_eq!(control.vehicle_holder(Vehicle::Cart), Some(driver));
        let carried = control.thing(serial).unwrap();
        assert_eq!(carried.place, Place::Carried(driver));
        assert_eq!(carried.owner, wheel.owner);
        assert_eq!(carried.loan, wheel.loan);

        let (state, agents) = control.snapshot();
        let mut control = Sim::restore(state, agents).unwrap();
        while control.vehicle_holder(Vehicle::Cart).is_some() {
            assert!(
                control.s.clock.now < departure + 1440,
                "cart did not return"
            );
            control.advance(control.s.clock.now + 1);
        }
        assert!(control.s.orders[trip.order].filled.is_some());
        assert!(
            control
                .cart_freight_events()
                .iter()
                .any(|e| e.kind == "deliver"
                    && matches!(e.payload, Payload::Supply { order: n, .. } if n == order.number()))
        );
    }
}
