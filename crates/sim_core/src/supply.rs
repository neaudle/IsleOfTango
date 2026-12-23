//! Station orders: the part a working place asks the island's own depot for.
//!
//! A station is a place that works rather than gathers: Storm Cape Light is
//! reached on foot from Lantern Bay by the authored cape road, and the lamp and
//! the fog signal there are kept with a part the village makes, not with
//! anything that grows. When the station's own shelf runs out, a shift spent on
//! the duty that names the part is spent in the dark, and the order is written
//! in the island's order book (`State::orders`), where it stays: a filled order
//! is kept as history and never written twice, so a station is asked for a part
//! once per real depletion, a depot with nothing on its shelf is asked once, and
//! nothing is asked of anywhere the ferry goes out to.
//!
//! A part is only ever in one holder. It leaves the depot's cabinet when a
//! keeper commits to the walk, is held by the order while it is walked, and is
//! given up only on the minute a valid transfer puts it where it is wanted: an
//! empty slot of a container of that room with a place on its shelf. A walk
//! given up on gives the part back the same way, and a room that cannot take it
//! leaves it with the keeper or the order that was carrying it, so the island
//! never puts one part on top of another and never loses one on a road.
//!
//! The walk is an ordinary one. The keeper sets out on the work clock, is
//! checked against the same roads, weather and room capacities as every other
//! plan, and carries the part in the order itself, so a tool the depot lends out
//! for a shift is not also walked over the cape.
//!
//! The same book keeps one shop. Lantern Bay's market sells coarse salt off its
//! own shelf, and the salt it sells comes from the bay depot's store, which is
//! in the same town. When the shelf runs low, a midnight count writes the ask
//! in the market clerk's name, and one of the market's own hands walks to the
//! depot. Counted goods are not registry things, so nothing is set aside when
//! the walk starts. The depot's store gives up one batch on the minute the
//! carrier lifts it. That is the only time the depot's stock falls for the
//! order. The order holds the batch until it reaches the market shelf. A
//! larger load goes by depot vehicle along the quay road and by trolley into
//! the market. The kelp shed, which cures with the same salt, is a second shop
//! on a second road: the shed lane from the depot to its own door. The depot
//! truck and the utility cart are shared by both (see `freight`). One hand
//! batch can still go on foot when no vehicle can go. A depot with nothing to
//! give is not walked to. Each step is logged.
use super::*;
mod freight;
mod parcels;
mod stack;
pub(crate) use freight::SALT_COUNTER;
pub use freight::{
    FreightDrop, FreightRoute, FreightTruck, MissedFreight, RoadRecovery, SaltCounter,
};
pub(crate) use parcels::Parcel;
pub use parcels::ParcelView;
pub(crate) use stack::FREIGHT_DUTY;
pub use stack::StoreStack;

/// The shore depot the island's freight comes ashore at, in Lantern Bay. This
/// is the on-island depot and the only one asked: nothing here is ordered from
/// across the water.
pub(super) const ISLAND_STORE: &str = "kitt-store";
const DEPOT: &str = "bay-ferry";
/// The working station this slice keeps supplied.
const STATION: &str = "light";
/// The room at the station the part is asked for, and the shelf spare gear is
/// kept on. Both are content's own: a station the content has no shelf for is
/// asked for nothing.
const STATION_ROOM: &str = "light-store";
const STATION_SHELF: &str = "light-store-shelf";
/// The wind the cape road is not walked in, km/h. It is the wind the ferry
/// itself is refused at: the road along the cape is as bare as the water.
const ROAD_WIND_KMH: u64 = 56;
/// The part a working station cannot be kept without, as an item key. A signal
/// lamp is the island's own: the ferry depot makes it and hangs it on its own
/// cabinet, and the tower's lamp and the fog signal are both kept with one.
const PART: &str = "signal-lamp";
/// The shop this slice keeps stocked, the counted good it sells off its own
/// shelf, and the depot store that good is kept in. The shop and the store are
/// both in Lantern Bay, so the walk never crosses the water.
const SHOP_ROOM: &str = "bay-market";
const SHOP_GOOD: &str = "coarse-salt";
const DEPOT_STORE: &str = "bay-ferry-stores";
/// The shop asks once its shelf holds fewer units than this.
const SHOP_LOW: usize = 2;
/// The second shop on the depot's roads: the kelp shed, which cures with the
/// same salt and keeps it in its own bin. It asks once the bin holds fewer
/// than `SHED_LOW` bags.
const SHED_ROOM: &str = "bay-kelp-shed";
const SHED_BIN: &str = "bay-kelp-salt-bin";
const SHED_LOW: usize = 2;
/// Units one pair of hands carries from the depot to the shop in one walk.
const SHOP_BATCH: usize = 4;
/// The market's perishable order: the depot smokes the morning catch, packs
/// it on ice in crates and the market asks for a lot once its pantry holds
/// fewer than `FISH_LOW`. It is the only smoked fish the market sells.
const FISH_GOOD: &str = "smoked-fish";
const FISH_LOW: usize = 2;
/// How long the ice keeps a lot once it is off the depot store. A normal run
/// to the market takes well under an hour, so only a lot stranded on the road
/// with nobody coming runs past it.
pub(super) const FRESH_MINUTES: Minute = 3 * 60;

/// Where a part is asked at and where it is wanted: the depot and its own
/// cabinet, the station and its own shelf, every id read from content.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Run {
    /// The part, as an item ordinal.
    pub(super) part: Id,
    /// The depot room it is asked at.
    pub(super) depot: Id,
    /// The depot's container, which is the stock that can be spoken for.
    pub(super) cabinet: Id,
    /// The station room it is wanted at.
    pub(super) station: Id,
    /// The station's container, which is where the part is put.
    pub(super) shelf: Id,
    /// The room whose own hands walk the run. `None` means anyone posted to
    /// the station's district. A shop is restocked by the people who work in it.
    pub(super) crew: Option<Id>,
    /// Units of a counted good one walk moves; zero for a part that is one thing.
    pub(super) batch: usize,
    /// The station asks once its shelf holds fewer than this.
    pub(super) low: usize,
}

/// One line of the order book, named by where it sits. The book only grows,
/// so a line's id never moves; events carry it one-based, with `0` meaning
/// no order, and only this type turns that number back into a position.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct OrderId(usize);

impl OrderId {
    fn at(position: usize) -> Self {
        Self(position)
    }
    /// The id as events carry it: one-based.
    fn number(self) -> u64 {
        self.0 as u64 + 1
    }
}

impl Sim {
    fn line_mut(&mut self, id: OrderId) -> &mut Order {
        &mut self.s.orders[id.0]
    }
    /// The depot, the station and the part the station's duties are kept with.
    pub(super) fn supply_run(&self) -> Option<Run> {
        let d = &self.s.data;
        let part = d.items.iter().position(|item| item.key == PART)?;
        let depot = d.rooms.iter().position(|room| room.key == DEPOT)?;
        let station = d.rooms.iter().position(|room| room.key == STATION_ROOM)?;
        let town = d.settlements.iter().position(|t| t.key == STATION)?;
        let cabinet = d
            .containers
            .iter()
            .position(|c| c.category == "storage" && c.room == Some(depot))?;
        let shelf = d.containers.iter().position(|c| c.key == STATION_SHELF)?;
        (d.district(station) == town).then_some(Run {
            part,
            depot,
            cabinet,
            station,
            shelf,
            crew: None,
            batch: 0,
            low: 1,
        })
    }
    /// The bay market's salt: the depot's store, the market and its own shelf.
    pub(super) fn shop_run(&self) -> Option<Run> {
        let d = &self.s.data;
        let part = d.items.iter().position(|item| item.key == SHOP_GOOD)?;
        let depot = d.rooms.iter().position(|room| room.key == DEPOT)?;
        let station = d.rooms.iter().position(|room| room.key == SHOP_ROOM)?;
        let cabinet = d.containers.iter().position(|c| c.key == DEPOT_STORE)?;
        let shelf = self.shelf(station)?;
        (!d.items[part].is_individual()
            && d.containers[cabinet].room == Some(depot)
            && d.district(depot) == d.district(station))
        .then_some(Run {
            part,
            depot,
            cabinet,
            station,
            shelf,
            crew: Some(station),
            batch: SHOP_BATCH,
            low: SHOP_LOW,
        })
    }

    pub(super) fn curing_salt_bin(&self, work: Id) -> Option<(Id, Id)> {
        let d = &self.s.data;
        let salt = d.item_id(SHOP_GOOD)?;
        let bin = d.containers.iter().position(|c| c.key == SHED_BIN)?;
        (d.rooms[work].key == SHED_ROOM
            && d.containers[bin].room == Some(work)
            && !d.items[salt].is_individual())
        .then_some((bin, salt))
    }

    /// The kelp shed's salt: the same depot store, the shed and its salt bin.
    pub(super) fn shed_run(&self) -> Option<Run> {
        let d = &self.s.data;
        let depot = d.rooms.iter().position(|room| room.key == DEPOT)?;
        let station = d.rooms.iter().position(|room| room.key == SHED_ROOM)?;
        let cabinet = d.containers.iter().position(|c| c.key == DEPOT_STORE)?;
        let (shelf, part) = self.curing_salt_bin(station)?;
        (d.containers[cabinet].room == Some(depot) && d.district(depot) == d.district(station))
            .then_some(Run {
                part,
                depot,
                cabinet,
                station,
                shelf,
                crew: Some(station),
                batch: SHOP_BATCH,
                low: SHED_LOW,
            })
    }
    /// The market's iced smoked fish: the same depot store, the market and
    /// its pantry, walked or driven by the market's own hands.
    pub(super) fn fish_run(&self) -> Option<Run> {
        let d = &self.s.data;
        let part = d.items.iter().position(|item| item.key == FISH_GOOD)?;
        Some(Run {
            part,
            batch: SHOP_BATCH,
            low: FISH_LOW,
            ..self.shop_run()?
        })
        .filter(|run| !d.items[run.part].is_individual())
    }
    pub(super) fn island_store_short_of_salt(&self, room: Id) -> bool {
        self.island_store_run()
            .is_some_and(|run| run.station == room && self.stock(run.shelf, run.part) == 0)
    }

    /// Link the latest delivery as context for a draw from the destination stock.
    pub(super) fn latest_salt_delivery(&self, run: Run) -> Option<u64> {
        self.s.events.iter().rev().find_map(|event| {
            matches!(event.payload, Payload::Supply { to, part: item, stage: Supply::Delivered, .. }
                if to == run.station && item == run.part)
            .then_some(event.id)
        })
    }

    pub(super) fn island_store_run(&self) -> Option<Run> {
        let station = self
            .s
            .data
            .rooms
            .iter()
            .position(|room| room.key == ISLAND_STORE)?;
        Some(Run {
            station,
            shelf: self.shelf(station)?,
            crew: Some(station),
            batch: SHOP_BATCH,
            low: 1,
            ..self.shop_run()?
        })
    }

    pub(super) fn smokehouse_salt_run(&self) -> Option<Run> {
        let source = self.island_store_run()?;
        let data = &self.s.data;
        let station = data
            .rooms
            .iter()
            .position(|room| room.key == "kitt-smokehouse")?;
        let shelf = data
            .containers
            .iter()
            .position(|c| c.key == "kitt-smokehouse-salt-bin" && c.room == Some(station))?;
        Some(Run {
            part: source.part,
            depot: source.station,
            cabinet: source.shelf,
            station,
            shelf,
            crew: Some(station),
            batch: 1,
            low: 1,
        })
    }

    /// The shops the depot's vehicles serve: the market's salt first, the
    /// shed's salt, then the market's fish, so older trips keep their order.
    pub(super) fn shop_runs(&self) -> Vec<Run> {
        self.shop_run()
            .into_iter()
            .chain(self.shed_run())
            .chain(self.fish_run())
            .chain(self.island_store_run())
            .collect()
    }
    /// Whether a lot of this good spoils once it is off the depot store.
    pub(super) fn perishable(&self, part: Id) -> bool {
        self.s.data.items[part].key == FISH_GOOD
    }
    /// What a counted load is carried in, as the island names it.
    pub(super) fn cargo_label(&self, part: Id) -> &'static str {
        if self.perishable(part) {
            "crates of smoked fish"
        } else {
            "bags of salt"
        }
    }
    /// A counted load with its number: `4 bags of salt`, `8 crates of smoked fish`.
    pub(super) fn cargo_words(&self, part: Id, units: usize) -> String {
        format!("{units} {}", self.cargo_label(part))
    }

    pub(super) fn cart_runs(&self) -> Vec<Run> {
        let Some(c) = &self.s.cart_freight else {
            return vec![];
        };
        let cabinet = |key| {
            self.s
                .data
                .containers
                .iter()
                .position(|box_| box_.key == key)
        };
        let (Some(supplier), Some(depot), Some(workshop)) = (
            cabinet("reach-fishery-cabinet"),
            cabinet("reach-harbor-cabinet"),
            cabinet("reach-tool-cabinet"),
        ) else {
            return vec![];
        };
        [
            (c.supplier_order, supplier, depot),
            (c.workshop_order, depot, workshop),
        ]
        .into_iter()
        .map(|(index, cabinet, shelf)| {
            let line = self.s.orders[index];
            Run {
                part: line.part,
                depot: line.depot,
                station: line.station,
                cabinet,
                shelf,
                crew: Some(line.station),
                batch: 0,
                low: 1,
            }
        })
        .collect()
    }

    /// Leave room on the shared market shelf for a full delivery at the low-stock threshold.
    pub(super) fn shop_restock_space(&self, container: Id, output: Option<Id>) -> usize {
        let Some(room) = self.s.data.containers[container].room else {
            return 0;
        };
        if self.s.data.rooms[room].key != SHOP_ROOM {
            return 0;
        }
        let Some(run) = self
            .shop_run()
            .filter(|run| run.shelf == container && Some(run.part) != output)
        else {
            return 0;
        };
        // Reserve the same shelf room for the order even if today's truck misses it.
        let wanted = if self.s.data.freight_stop(run.depot, run.station).is_some() {
            freight::TRUCK_BATCH
        } else {
            run.batch
        };
        (run.low - 1 + wanted).saturating_sub(self.stock(container, run.part))
    }

    /// Every run the order book keeps: the light's lamp, then the shops' salt.
    pub(super) fn supply_runs(&self) -> Vec<Run> {
        self.supply_run()
            .into_iter()
            .chain(self.shop_runs())
            .chain(self.smokehouse_salt_run())
            .chain(self.greenhouse_run())
            .chain(
                self.cart_runs()
                    .into_iter()
                    .filter(|run| self.order_line(run).is_some()),
            )
            .collect()
    }
    fn greenhouse_run(&self) -> Option<Run> {
        let data = &self.s.data;
        let cabinet = data
            .containers
            .iter()
            .position(|c| c.key == greenhouse::COOP_DISPATCH)?;
        let shelf = data
            .containers
            .iter()
            .position(|c| c.key == "reach-pantry")?;
        let depot = data.containers[cabinet].room?;
        let station = data.containers[shelf].room?;
        Some(Run {
            part: data.item_id("fresh-basil")?,
            depot,
            cabinet,
            station,
            shelf,
            crew: Some(station),
            batch: 4,
            low: 4,
        })
    }
    /// How many of a part lie in one of the island's own containers: things in
    /// the registry for a part that is one thing, the counted stack otherwise.
    fn stock(&self, container: Id, part: Id) -> usize {
        if self.s.data.items[part].is_individual() {
            self.parts_in(container, part).len()
        } else {
            self.s.container_inventory[container][part].count
        }
    }
    /// Whether an item moves as counted units rather than as registry things.
    fn counted(&self, part: Id) -> bool {
        !self.s.data.items[part].is_individual()
    }
    /// The parts lying in one container that no order has spoken for, lowest
    /// serial first.
    pub(super) fn parts_in(&self, container: Id, part: Id) -> Vec<u32> {
        self.things_at(Place::Stored(container))
            .into_iter()
            .filter(|&t| self.thing(t).is_some_and(|r| r.item == Some(part)) && !self.spoken_for(t))
            .collect()
    }
    fn part_claimant(&self, serial: u32) -> Option<OrderId> {
        self.s
            .orders
            .iter()
            .position(|o| o.reserved == Some(serial))
            .map(OrderId::at)
    }

    fn release_part(&mut self, serial: u32, order: OrderId) {
        reservation::release(self.part_claimant(serial), order, || {
            self.line_mut(order).reserved = None;
        });
    }

    fn is_wheelset_order(&self, order: OrderId) -> bool {
        self.s
            .cart_freight
            .as_ref()
            .is_some_and(|c| [c.supplier_order, c.workshop_order].contains(&order.0))
    }

    /// Whether a station order or workshop commission has reserved this object.
    pub fn spoken_for(&self, serial: u32) -> bool {
        self.garment_in_laundry(serial)
            || self.part_claimant(serial).is_some()
            || self
                .things
                .index
                .get(&serial)
                .is_some_and(|&entity| self.things.world.get::<SledgeRefit>(entity).is_some())
    }
    /// Whether one of the island's own containers can take a part right now: it
    /// is furniture standing in a room, the part's own slot on it is empty, and
    /// there is a place left on it. A part is never put on top of a part that is
    /// already lying there.
    fn part_fits(&self, container: Id, part: Id) -> bool {
        let box_ = &self.s.data.containers[container];
        box_.category == "storage"
            && box_.room.is_some()
            && self.container_has_room(container)
            && self
                .things_at(Place::Stored(container))
                .into_iter()
                .all(|t| self.thing(t).is_none_or(|r| r.item != Some(part)))
    }
    /// Where a part can be put down in one of the island's own rooms: the
    /// container it was asked for first, then the first other container of the
    /// room, in content order, that can take it. The depot's cabinet and the
    /// station's shelf are the room's own furniture, so a part that has to be
    /// given back goes back where it came from, and a part comes to rest in the
    /// room that asked for it and not in some corner of the island.
    fn part_place(&self, named: Id, room: Id, part: Id) -> Option<Id> {
        if named < self.s.data.containers.len() && self.part_fits(named, part) {
            return Some(named);
        }
        (0..self.s.data.containers.len())
            .filter(|&k| {
                self.s.data.containers[k].room == Some(room)
                    && self.s.data.index.shelves[room] != Some(k)
            })
            .find(|&k| self.part_fits(k, part))
    }
    /// The wind the cape road is walked in.
    pub(super) fn road_open(&self) -> bool {
        self.weather().wind_kmh <= ROAD_WIND_KMH
    }
    /// The order book's open line for a run, with its id: the position it sits
    /// at, one based, so `0` is no order at all. A line that is filled stays in
    /// the book as the island's own history and is never the line a walk is
    /// offered for, so a station that runs out again is served by a new line.
    fn order_line(&self, run: &Run) -> Option<(OrderId, Order)> {
        self.s
            .orders
            .iter()
            .enumerate()
            .find(|(_, line)| {
                line.part == run.part && line.station == run.station && line.filled.is_none()
            })
            .map(|(k, line)| (OrderId::at(k), *line))
    }
    /// The order one resident's own walk is for: written, unfilled, nobody's
    /// errand yet, a part lying at the depot or already kept by the order, a
    /// route to walk it on and weather to walk it in. The keeper who has the
    /// depot's stock spoken for is offered the walk again, so a keeper turned
    /// aside on the cape road comes back for the lamp that is already set aside
    /// for them. A keeper already carrying a load for a bench carries one thing
    /// at a time.
    pub(super) fn order_offer(&self, i: Id) -> Option<Run> {
        self.supply_runs()
            .into_iter()
            .find(|run| self.offered_run(i, run))
    }
    /// Whether this resident is offered the walk for one run. The cape road is
    /// shut in a gale; a shop's walk stays inside its own town and is not.
    pub(super) fn offered_run(&self, i: Id, run: &Run) -> bool {
        let Some((id, line)) = self.order_line(run) else {
            return false;
        };
        if let Some(c) = &self.s.cart_freight {
            if id.0 == c.supplier_order && (i != c.collector || self.s.clock.now < c.opening) {
                return false;
            }
            if id.0 == c.workshop_order
                && (i != c.driver || self.s.orders[c.supplier_order].filled.is_none())
            {
                return false;
            }
        }
        let a = self.get(i);
        let mine = a.order.is_some_and(|carried| {
            carried.to == run.station && carried.part == run.part && carried.lifted == Minute::MAX
        });
        // The walk carries the depot's own spare, or the spare the order is
        // still holding from a walk that was given up on.
        let ready = line.reserved.is_some() || self.stock(run.cabinet, run.part) > 0;
        let job = self.s.data.people[i].job;
        let posted = match run.crew {
            Some(room) => job == room,
            None => self.s.data.district(job) == self.s.data.district(run.station),
        };
        let weather = run.crew.is_some() || self.road_open();
        posted
            && self.freight_collection_due(id.number())
            && !self.freight_aboard(id.0)
            && !line.carrier.is_some_and(|c| c != i)
            && !(a.order.is_some() && !mine)
            && a.carried.is_none()
            && (mine || (weather && ready && self.s.data.route_for(i, a.room, run.depot).is_some()))
    }
    /// The station a lifted part is walking home to, if this resident has one in
    /// their hands: the walk back is the same plan, walked the other way.
    pub(super) fn carry_home(&self, i: Id) -> Option<Id> {
        self.get(i)
            .order
            .filter(|carried| carried.lifted < Minute::MAX)
            .map(|carried| carried.to)
    }
    /// The hands the station's orders belong to: the people posted to it, the
    /// storekeeper first, who is the one that counts the shelves.
    fn station_keeper(&self, run: &Run) -> Option<Id> {
        let town = self.s.data.district(run.station);
        let posted = |room: Id| {
            self.active_residents()
                .find(|p| self.s.data.district(p.job) == town && p.job == room)
        };
        posted(run.station)
            .or_else(|| {
                self.active_residents()
                    .find(|p| self.s.data.district(p.job) == town)
            })
            .map(|p| p.id)
    }
    /// The midnight count: a station whose own shelf is out of a part the depot
    /// has is written into the book, in the name of the keeper who counts it.
    /// One open line per part and station, and a filled line stays in the book
    /// as history: the shelf running out again after a delivery is a fresh ask,
    /// written once the station is truly out and no order stands open.
    pub(super) fn write_orders(&mut self) {
        for run in self.supply_runs() {
            self.write_order(run);
        }
    }
    fn write_order(&mut self, run: Run) {
        let Some(keeper) = self.station_keeper(&run) else {
            return;
        };
        if self.order_line(&run).is_some() || self.stock(run.shelf, run.part) >= run.low {
            return;
        }
        let (on_shelf, part, at, to) = (
            self.stock(run.cabinet, run.part),
            self.s.data.items[run.part].name.clone(),
            self.s.data.rooms[run.depot].name.clone(),
            self.s.data.rooms[run.station].name.clone(),
        );
        if on_shelf == 0
            && (self.s.data.rooms[run.depot].key == greenhouse::COOP_GREENHOUSE
                || self.s.data.rooms[run.station].key == ISLAND_STORE)
        {
            return;
        }
        let now = self.s.clock.now;
        self.s.orders.push(Order {
            part: run.part,
            depot: run.depot,
            station: run.station,
            asked: now,
            filled: None,
            carrier: None,
            reserved: None,
            batch: 0,
            parcel: None,
            spoils: None,
        });
        let order = self.s.orders.len() as u64;
        let detail = if run.batch > 0 {
            let left = self.stock(run.shelf, run.part);
            let part = part.to_lowercase();
            if on_shelf > 0 {
                format!("the {to} is down to {left} {part}: the {at} is asked, it holds {on_shelf}")
            } else {
                format!(
                    "the {to} is down to {left} {part}: the {at} is asked but its store is empty, so nobody is sent"
                )
            }
        } else if on_shelf > 0 {
            format!("the {to} is out of {part}: the {at} is asked for one of its {on_shelf}")
        } else {
            format!("the {to} is out of {part}: the {at} is asked and has none to spare")
        };
        self.log(
            keeper,
            "supply",
            "ask",
            None,
            detail,
            Payload::Supply {
                order,
                part: run.part,
                from: run.depot,
                to: run.station,
                stage: Supply::Asked,
            },
            vec![],
        );
    }

    /// The depot's own stock spoken for the walk: the cabinet gives it up the
    /// minute the keeper commits, so what is ordered is the depot's and nobody
    /// else borrows it, and the order has a carrier from that minute.
    pub(super) fn reserve_for_order(&mut self, i: Id) -> bool {
        let Some(run) = self.order_offer(i) else {
            return false;
        };
        let Some((order, _)) = self.order_line(&run) else {
            return false;
        };
        // The cabinet gives its spare up the minute the keeper commits - unless
        // the order is already holding one from a walk that was given up on, in
        // which case there is nothing here to take and the keeper sets out with
        // what the order keeps.
        if self.s.orders[order.0].reserved.is_none()
            && !self.counted(run.part)
            && let Some(serial) = self.parts_in(run.cabinet, run.part).first().copied()
            && reservation::reserve(self.part_claimant(serial), order).is_some()
        {
            self.line_mut(order).reserved = Some(serial);
        }
        self.line_mut(order).carrier = Some(i);
        let (part, at, to) = (
            self.s.data.items[run.part].name.clone(),
            self.s.data.rooms[run.depot].name.clone(),
            self.s.data.rooms[run.station].name.clone(),
        );
        let request = self.get(i).cause;
        let detail = if self.counted(run.part) {
            format!(
                "{}: set out for the {at} to fetch up to {} for the {to}",
                part.to_lowercase(),
                run.batch
            )
        } else {
            format!("{part}: spoken for at the {at} for the {to}")
        };
        self.edit(i).order = Some(CarriedPart {
            part: run.part,
            cabinet: run.cabinet,
            from: run.depot,
            to: run.station,
            shelf: run.shelf,
            request,
            lifted: Minute::MAX,
        });
        self.log(
            i,
            "supply",
            "reserve",
            None,
            detail,
            Payload::Supply {
                order: order.number(),
                part: run.part,
                from: run.depot,
                to: run.station,
                stage: Supply::Reserved,
            },
            vec![request],
        );
        true
    }
    /// The order one resident's walk is for, as the book's line and its id.
    fn order_of(&self, i: Id) -> Option<(OrderId, Order)> {
        let carried = self.get(i).order?;
        self.assigned_order(i, &carried)
    }
    /// The book's line a part record belongs to, read from the record itself:
    /// the open line that names this resident as its carrier and asks the same
    /// part at the same station. It is read from the record, not from the
    /// resident's own keeping, so it still answers on the minute that keeping is
    /// cleared - a walk given up on cannot release what it can no longer name.
    fn assigned_order(&self, i: Id, carried: &CarriedPart) -> Option<(OrderId, Order)> {
        self.s
            .orders
            .iter()
            .enumerate()
            .find(|(_, line)| {
                line.carrier == Some(i)
                    && line.part == carried.part
                    && line.station == carried.to
                    && line.filled.is_none()
            })
            .map(|(k, line)| (OrderId::at(k), *line))
    }
    /// Arrived where the part was said to lie. What the depot gave up is in the
    /// order's keeping now, and the keeper is sent home the way they came, part
    /// in hand. A depot that gave its last to somebody else while the keeper
    /// walked is a walk spent, and the island says so.
    /// Whether the keeper was sent on home; `false` leaves them for the
    /// caller to set going again.
    pub(super) fn lift_order(&mut self, i: Id) -> bool {
        let Some(carried) = self.get(i).order.filter(|line| line.lifted == Minute::MAX) else {
            return false;
        };
        let Some((order, line)) = self.order_of(i) else {
            return false;
        };
        let (part, at, to) = (
            self.s.data.items[carried.part].name.clone(),
            self.s.data.rooms[carried.from].name.clone(),
            self.s.data.rooms[carried.to].name.clone(),
        );
        // A counted good comes off the depot's store now, once: one batch of
        // what the store holds, or the batch the order already keeps.
        let counted = self.counted(carried.part);
        let trucking = self.is_freight_loading(i);
        let vehicle = self.freight_vehicle_name(i);
        let taken = if !counted {
            usize::from(line.reserved.is_some_and(|serial| {
                if self.is_wheelset_order(order) {
                    reservation::commit(self.part_claimant(serial), order, || {
                        self.transfer_thing(
                            serial,
                            Place::Stored(carried.cabinet),
                            Place::Carried(i),
                            i,
                        )
                        .then_some(())
                    })
                    .is_some()
                } else {
                    self.set_place(serial, Place::Carried(i));
                    self.handle(serial, i);
                    true
                }
            }))
        } else if line.batch > 0 {
            line.batch
        } else {
            let wanted = if trucking {
                self.legacy_freight_load(&line)
            } else {
                self.supply_runs()
                    .into_iter()
                    .find(|run| run.part == carried.part && run.station == carried.to)
                    .map_or(1, |run| run.batch.max(1))
            };
            let n = wanted.min(self.stock(carried.cabinet, carried.part));
            self.s.container_inventory[carried.cabinet][carried.part].count -= n;
            self.line_mut(order).batch = n;
            if n > 0 && self.perishable(carried.part) {
                self.line_mut(order).spoils = Some(self.s.clock.now + FRESH_MINUTES);
            }
            n
        };
        if taken == 0 {
            self.drop_order(i);
            let why = if counted {
                format!(
                    "{}: came away with nothing, the {at}'s store is empty and the {to} still waits",
                    part.to_lowercase()
                )
            } else {
                format!("{part}: the {to} still waits, the {at} has none left to give")
            };
            self.log(
                i,
                "supply",
                "defer",
                None,
                why,
                Payload::Supply {
                    order: order.number(),
                    part: carried.part,
                    from: carried.from,
                    to: carried.to,
                    stage: Supply::Deferred,
                },
                vec![carried.request],
            );
            return false;
        }
        self.edit(i).order = Some(CarriedPart {
            lifted: self.s.clock.now,
            ..carried
        });
        if trucking {
            self.freight_depart(i);
        }
        let mut parents = vec![carried.request];
        if self.s.data.rooms[carried.to].key == "kitt-smokehouse" {
            parents.extend(
                self.island_store_run()
                    .and_then(|run| self.latest_salt_delivery(run)),
            );
        }
        if let Some(miss) = self
            .s
            .missed_freight
            .as_ref()
            .filter(|miss| miss.order == order.number())
        {
            parents.push(miss.delay.id);
        }
        self.log(
            i,
            "supply",
            if trucking { "drive" } else { "carry" },
            None,
            if trucking && !counted {
                format!("drove the {vehicle} from the {at} with the {part} for the {to}")
            } else if trucking {
                format!(
                    "drove the {vehicle} out from the {at} with {} for the {to}",
                    self.cargo_words(carried.part, taken)
                )
            } else if counted {
                format!(
                    "{taken} {}: lifted from the {at}'s store to carry to the {to}",
                    part.to_lowercase()
                )
            } else {
                format!("{part}: lifted at the {at} in the keeper's own hands for the {to}")
            },
            Payload::Supply {
                order: order.number(),
                part: carried.part,
                from: carried.from,
                to: carried.to,
                stage: Supply::Lifted,
            },
            parents,
        );
        if let Some(miss) = self
            .s
            .missed_freight
            .as_mut()
            .filter(|miss| miss.order == order.number())
        {
            miss.pickup = self.s.events.back().cloned();
        }
        self.pin_cart_freight_event();
        if !counted {
            self.take_postcard(i, carried);
        }
        let home = if trucking && self.s.data.rooms[carried.to].key == ISLAND_STORE {
            self.s
                .data
                .freight_stop(carried.from, carried.to)
                .unwrap_or(carried.to)
        } else {
            carried.to
        };
        self.run_plan(
            i,
            Plan {
                why: None,
                packed: None,
                errand: None,
                act: Act::Supply,
                to: home,
                peer: None,
                score: 1,
                chore: None,
                visit: None,
            },
        );
        true
    }

    /// A resident at the depot can write a greeting for the station keeper
    /// when a different resident is already taking a part there.
    fn take_postcard(&mut self, carrier: Id, trip: CarriedPart) {
        if self.get(carrier).postcard.is_some() || self.get(carrier).room != trip.from {
            return;
        }
        let Some(recipient) = self
            .supply_run()
            .and_then(|run| self.station_keeper(&run))
            .filter(|&id| id != carrier)
        else {
            return;
        };
        let Some(sender) = self.present[trip.from].iter().copied().find(|&id| {
            id != carrier
                && id != recipient
                && self.s.data.people[id].machine.is_none()
                && matches!(self.get(id).act, Act::Rest | Act::Work | Act::Personal)
        }) else {
            return;
        };
        let Some((kind, definition)) = self
            .s
            .data
            .thing_kinds
            .iter()
            .enumerate()
            .find(|(_, kind)| kind.key == "postcard")
        else {
            return;
        };
        let thing = self.things.add(ThingRecord {
            serial: 0,
            kind,
            name: definition.name.clone(),
            left: definition.durability,
            defects: vec![],
            place: Place::Carried(carrier),
            user: None,
            item: None,
            owner: Owner::Person(sender),
            loan: None,
            handler: None,
            refit: None,
            garment_mended: false,
        });
        self.handle(thing, carrier);
        let accepted = self.log(
            carrier,
            "postcard",
            "accept",
            Some(sender),
            format!("took a postcard for {}", self.s.data.people[recipient].name),
            Payload::Postcard {
                sender,
                thing,
                recipient,
            },
            vec![],
        );
        self.edit(carrier).postcard = Some(Postcard {
            thing,
            sender,
            recipient,
            destination: trip.to,
            accepted,
        });
    }

    pub(super) fn deliver_postcard(&mut self, carrier: Id, room: Id) {
        let Some(Postcard {
            thing,
            sender,
            recipient,
            destination,
            accepted,
        }) = self.get(carrier).postcard
        else {
            return;
        };
        if room != destination
            || !self.present[room].contains(&recipient)
            || matches!(
                self.get(recipient).act,
                Act::Travel | Act::Sleep | Act::Wake
            )
            || !self.things.record(thing).is_some_and(|card| {
                card.place == Place::Carried(carrier) && card.owner == Owner::Person(sender)
            })
        {
            return;
        }
        self.set_owner(thing, Owner::Person(recipient));
        self.set_place(thing, Place::Carried(recipient));
        self.handle(thing, recipient);
        self.edit(carrier).postcard = None;
        let note = format!(
            "handed {} a postcard from {}",
            self.s.data.people[recipient].name, self.s.data.people[sender].name
        );
        let delivered = self.log(
            carrier,
            "postcard",
            "deliver",
            Some(recipient),
            note,
            Payload::Postcard {
                sender,
                thing,
                recipient,
            },
            vec![accepted],
        );
        let from = &self.s.data.people[sender].name;
        self.remember(
            recipient,
            delivered,
            format!("received a postcard from {from}"),
        );
    }

    /// The part put on the station's own shelf, once. The room it is put down
    /// in is read from the order itself, as a delivered load reads its own: the
    /// walk is finished before the keeper is written into their new room. The
    /// part is only given up on the minute a container of that room can take it,
    /// and a shelf that is out of room leaves the part in the hands that carried
    /// it: a lamp is never put on top of the lamp that is already lying there.
    /// The order is closed the minute it is filled and stays in the book closed:
    /// what the depot gave up is not made back on its own shelf.
    pub(super) fn fill_order(&mut self, i: Id) {
        let Some(carried) = self.get(i).order.filter(|line| line.lifted < Minute::MAX) else {
            return;
        };
        let Some((order, line)) = self.order_of(i) else {
            return;
        };
        // The station's own shelf is where the part is put, and only where the
        // authored shelf really stands in the station: a part that has nowhere
        // it belongs walks home to the depot again.
        let at_home = self.s.data.containers[carried.shelf].room == Some(carried.to);
        let place = if at_home { carried.to } else { carried.from };
        let named = if at_home { carried.shelf } else { Id::MAX };
        let (part, at, to, room) = (
            self.s.data.items[carried.part].name.clone(),
            self.s.data.rooms[carried.from].name.clone(),
            self.s.data.rooms[carried.to].name.clone(),
            self.s.data.rooms[place].name.clone(),
        );
        let counted = self.counted(carried.part);
        let units = line.batch;
        let trucking = self
            .s
            .freight_trips
            .iter()
            .any(|trip| trip.order == order.0);
        let vehicle = self.freight_vehicle_name(i);
        let landed = if counted {
            // The shelf takes what it has room for. What it has no room for
            // stays with the order, in the carrier's hands.
            let room = if named == Id::MAX {
                0
            } else {
                self.s.data.containers[named]
                    .capacity
                    .saturating_sub(self.container_load(named))
            };
            let put = units.min(room);
            if put > 0 {
                self.s.container_inventory[named][carried.part].count += put;
                self.line_mut(order).batch -= put;
                self.s.stats.restocked += put as u64;
            }
            (put > 0 && put == units).then_some(named)
        } else {
            let supplier = self
                .s
                .cart_freight
                .as_ref()
                .is_some_and(|c| c.supplier_order == order.0);
            line.reserved.and_then(|serial| {
                let destination = if supplier {
                    (named != Id::MAX && self.part_fits(named, carried.part)).then_some(named)
                } else {
                    self.part_place(named, place, carried.part)
                }?;
                if self.is_wheelset_order(order) {
                    reservation::commit(self.part_claimant(serial), order, || {
                        self.transfer_thing(
                            serial,
                            Place::Carried(i),
                            Place::Stored(destination),
                            i,
                        )
                        .then_some(destination)
                    })
                } else {
                    self.set_place(serial, Place::Stored(destination));
                    Some(destination)
                }
            })
        };
        if landed.is_some()
            && let Some(serial) = line.reserved
        {
            self.release_part(serial, order);
        }
        let Some(box_) = landed else {
            // The part has nowhere to be put down: the keeper who lifted it is
            // still the one carrying it, the order is still open and still
            // theirs, and the order keeps its share of the accounting.
            self.log(
                i,
                "supply",
                "defer",
                None,
                format!("{part}: the {to} still waits, no room for it at the {room}"),
                Payload::Supply {
                    order: order.number(),
                    part: carried.part,
                    from: carried.from,
                    to: carried.to,
                    stage: Supply::Deferred,
                },
                vec![carried.request],
            );
            return;
        };
        self.line_mut(order).filled = Some(self.s.clock.now);
        self.line_mut(order).carrier = None;
        if !counted {
            self.s.stats.supplied += 1;
        }
        let (stock, shelf) = (
            self.stock(box_, carried.part),
            self.s.data.containers[box_].name.clone(),
        );
        self.edit(i).order = None;
        let missed = self
            .s
            .missed_freight
            .as_ref()
            .filter(|miss| miss.order == order.number());
        let recovery = self.s.roadside_outcome.as_ref().and_then(|event| {
            matches!(event.payload, Payload::Freight { order: n, .. } if n == order.number())
                .then_some(event.id)
        });
        let mut parents = vec![carried.request];
        if self.s.data.rooms[carried.to].key == "kitt-smokehouse" {
            parents.extend(self.s.events.iter().rev().find_map(|event| {
                matches!(event.payload, Payload::Supply { order: n, stage: Supply::Lifted, .. }
                    if n == order.number())
                .then_some(event.id)
            }));
        }
        parents.extend(recovery);
        if let Some(miss) = missed {
            parents.push(miss.delay.id);
            parents.extend(miss.pickup.as_ref().map(|event| event.id));
            parents.extend(miss.shift.as_ref().map(|event| event.id));
        }
        self.log(
            i,
            "supply",
            "deliver",
            None,
            if trucking && !counted {
                format!("unloaded the {part} from the {vehicle} into the {shelf} at the {to}")
            } else if self.s.data.rooms[carried.to].key == ISLAND_STORE {
                format!(
                    "put {} from ferry consignment #{} on the {shelf}. The shelf now holds {stock}",
                    self.cargo_words(carried.part, units),
                    order.number()
                )
            } else if trucking {
                format!(
                    "put {} from the {vehicle} into the {to}. The {shelf} now holds {stock}",
                    self.cargo_words(carried.part, units)
                )
            } else if counted {
                format!(
                    "delivered {units} {} from the {at} to the {to}. The {shelf} now holds {stock}",
                    part.to_lowercase()
                )
            } else {
                format!("{part}: carried from the {at} to the {to}, {stock} on the {shelf}")
            },
            Payload::Supply {
                order: order.number(),
                part: carried.part,
                from: carried.from,
                to: carried.to,
                stage: Supply::Delivered,
            },
            parents,
        );
        if recovery.is_some() {
            self.s.roadside_outcome = self.s.events.back().cloned();
        }
        self.pin_cart_freight_event();
        if let Some(miss) = self
            .s
            .missed_freight
            .as_mut()
            .filter(|miss| miss.order == order.number())
        {
            miss.delivery = self.s.events.back().cloned();
        }
    }
    /// A keeper who turns from an order leaves the walk behind them, not the
    /// part. The order is read out of the book before the keeper's own record is
    /// cleared, and the stock the depot gave up is given back by one transfer
    /// into a slot that is free: a depot that has made another part in the
    /// meantime has no room for it, and then the order keeps what it was given.
    /// Either way the part is accounted for, the order is nobody's lost errand,
    /// and it stands open for whoever next walks.
    pub(super) fn drop_order(&mut self, i: Id) {
        // A part already in the hands walks on with the keeper: only a stock
        // that is merely spoken for is given back.
        let Some(carried) = self.get(i).order.filter(|line| line.lifted == Minute::MAX) else {
            return;
        };
        let Some((order, line)) = self.assigned_order(i, &carried) else {
            return;
        };
        self.edit(i).order = None;
        self.line_mut(order).carrier = None;
        let Some(held) = line.reserved else {
            return;
        };
        let (part, at, to) = (
            self.s.data.items[carried.part].name.clone(),
            self.s.data.rooms[carried.from].name.clone(),
            self.s.data.rooms[carried.to].name.clone(),
        );
        // Not yet lifted, the part never left the cabinet: letting the order
        // go gives it back to the depot's own stock.
        let back = (self.stored_in(held) == Some(carried.cabinet)).then_some(carried.cabinet);
        if back.is_some() {
            self.release_part(held, order);
        }
        let detail = if back.is_some() {
            format!("{part}: the {to} still waits, the {at} has it back")
        } else {
            format!("{part}: the {to} still waits, the {at} has no room, the order keeps it")
        };
        self.log(
            i,
            "supply",
            "defer",
            None,
            detail,
            Payload::Supply {
                order: order.number(),
                part: carried.part,
                from: carried.from,
                to: carried.to,
                stage: Supply::Deferred,
            },
            vec![carried.request],
        );
    }
}

impl Sim {
    /// The shift that keeps a light: a duty that names the part it cannot be
    /// done without, done at the place that names it.
    /// Whether this resident's current shift at `room` is one that keeps a light.
    pub(super) fn keeps_a_light(&self, i: Id, room: Id) -> bool {
        self.duty_need(i, room).is_some()
    }
    fn duty_need(&self, i: Id, room: Id) -> Option<(Id, Id)> {
        let duty = self.s.data.duties[*self.get(i).duty.as_ref()?].clone();
        let run = self.supply_run()?;
        let part = duty.needs.filter(|&need| need == run.part)?;
        (duty.room == room).then_some((part, run.shelf))
    }
    /// Replay the ordinary delivery to its first fog, or replay that same
    /// minute with the depot cabinet kept empty of lamps for comparison.
    pub fn lamp_fog_capture(seed: u64, empty_cabinet: bool) -> Self {
        let mut stocked = Self::new(seed, crate::VILLAGE);
        let run = stocked.supply_run().expect("the light's lamp supply route");
        let deadline = 6 * 1440;
        let mut delivered = false;
        while stocked.s.clock.now < deadline {
            stocked.advance(stocked.s.clock.now + 1);
            delivered |= stocked.s.orders.iter().any(|order| {
                order.part == run.part && order.station == run.station && order.filled.is_some()
            });
            if delivered && stocked.weather().fog {
                break;
            }
        }
        assert!(
            delivered && stocked.weather().fog && stocked.lighthouse_lit(),
            "expected the first fog after delivery with the lamp still lit"
        );
        if !empty_cabinet {
            return stocked;
        }

        let control = Self::lamp_fog_control(seed, stocked.s.clock.now);
        assert!(control.weather().fog && !control.lighthouse_lit());
        control
    }

    fn lamp_fog_control(seed: u64, until: Minute) -> Self {
        let mut control = Self::new(seed, crate::VILLAGE);
        let run = control.supply_run().expect("the light's lamp supply route");
        for serial in control.parts_in(run.cabinet, run.part) {
            control.things.remove(serial);
        }
        // Production and reservation can happen in the same minute. Leave
        // the depot unable to replenish its lamp before any keeper sets out.
        control.s.data.recipes.retain(|recipe| {
            recipe.output_item != run.part || recipe.output_container != run.cabinet
        });
        while control.s.clock.now < until {
            control.advance(control.s.clock.now + 1);
        }
        control
    }

    /// The station room whose shelf keeps the island's light, if content has one.
    pub fn light_station(&self) -> Option<Id> {
        self.supply_run().map(|run| run.station)
    }
    /// Whether the station's own shelf holds the lamp its light is trimmed with.
    pub fn lighthouse_lit(&self) -> bool {
        self.supply_run()
            .is_some_and(|run| self.stock(run.shelf, run.part) > 0)
    }
    /// Whether this shift has what it is named for. Everything that does not
    /// name a part is kept exactly as it always was.
    pub(super) fn light_kept(&self, i: Id, room: Id) -> bool {
        self.duty_need(i, room)
            .is_none_or(|(part, shelf)| self.stock(shelf, part) > 0)
    }
    /// A shift spent on a duty its part is missing for: the work is done, the
    /// light is not kept, and the minutes are not paid for in skill.
    pub(super) fn light_unkept(&mut self, i: Id, room: Id) {
        let Some((part, _)) = self.duty_need(i, room) else {
            return;
        };
        let Some(duty) = self.get(i).duty else {
            return;
        };
        self.s.stats.dark += 1;
        let (name, thing) = (
            self.s.data.duties[duty].name.clone(),
            self.s.data.items[part].name.clone(),
        );
        self.log(
            i,
            "work",
            "dark",
            None,
            format!("{name}: no {thing} on the station shelf, the work done for nothing"),
            Payload::Dark { duty, part, room },
            vec![],
        );
    }
    /// The look a kept shift takes at the part it is about to wear: the part
    /// `spend_duty_part` will wear, its uses left read off the registry thing.
    /// Told as `work/seen`; nothing is asked, moved or mended by it.
    pub(super) fn inspect_duty_part(&mut self, i: Id, room: Id) {
        let Some((part, shelf)) = self.duty_need(i, room) else {
            return;
        };
        let (Some(duty), Some(&t)) = (self.get(i).duty, self.parts_in(shelf, part).first()) else {
            return;
        };
        let left = self.thing(t).unwrap().left;
        let made = self.s.data.items[part].uses;
        let (name, at, box_) = (
            self.s.data.items[part].name.clone(),
            self.s.data.rooms[room].name.clone(),
            self.s.data.containers[shelf].name.clone(),
        );
        self.log(
            i,
            "work",
            "seen",
            None,
            format!("{name} at the {at} on the {box_}: {left} of {made} uses left"),
            Payload::Seen {
                duty,
                part,
                room,
                container: shelf,
                uses: left,
                made,
            },
            vec![],
        );
    }
    /// The part a kept shift spends: a lamp lit and trimmed is a lamp used up,
    /// and a station out of lamps has to ask the depot again.
    pub(super) fn spend_duty_part(&mut self, i: Id, room: Id) {
        let Some((part, shelf)) = self.duty_need(i, room) else {
            return;
        };
        if self.stock(shelf, part) == 0 {
            return;
        }
        if let Some(&t) = self.parts_in(shelf, part).first() {
            self.wear_tool(i, t, 1);
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;
