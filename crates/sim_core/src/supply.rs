//! Station orders: the part a working place asks the island's own depot for.
//!
//! A station is a place that works rather than gathers: Storm Cape Light is
//! reached on foot from Lantern Bay by the authored cape road, and the lamp and
//! the fog signal there are kept with a part the village makes, not with
//! anything that grows. When the station's own shelf runs out, a shift spent on
//! the duty that names the part is spent in the dark, and the order is written
//! in the island's order book (`State::orders`), where it stays: an order that
//! is filled is never written again, a depot with nothing on its shelf is asked
//! once, and nothing is asked of anywhere the ferry goes out to.
//!
//! The walk is an ordinary one. The keeper sets out on the work clock, is
//! checked against the same roads, weather and room capacities as every other
//! plan, and carries the part in the order itself, so a tool the depot lends out
//! for a shift is not also walked over the cape.
use super::*;

/// The shore depot the island's freight comes ashore at, in Lantern Bay. This
/// is the on-island depot and the only one asked: nothing here is ordered from
/// across the water.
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
}

impl Sim {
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
        })
    }
    /// How many of a part lie in one of the island's own containers.
    fn stock(&self, container: Id, part: Id) -> usize {
        self.s.container_inventory[container][part].count
    }
    /// The wind the cape road is walked in.
    pub(super) fn road_open(&self) -> bool {
        self.weather().wind_kmh <= ROAD_WIND_KMH
    }
    /// The order book's line for a run, with its id: the position it sits at,
    /// one based, so `0` is no order at all.
    fn order_line(&self, run: &Run) -> Option<(u64, Order)> {
        self.s
            .orders
            .iter()
            .enumerate()
            .find(|(_, line)| line.part == run.part && line.station == run.station)
            .map(|(k, line)| (k as u64 + 1, *line))
    }
    /// The order one resident's own walk is for: written, unfilled, nobody's
    /// errand yet, a part lying at the depot, a route to walk it on and weather
    /// to walk it in. The keeper who has the depot's stock spoken for is offered
    /// the walk again, so a keeper turned aside on the cape road comes back for
    /// the lamp that is already set aside for them. A keeper already carrying a
    /// load for a bench carries one thing at a time.
    pub(super) fn order_offer(&self, i: Id) -> Option<Run> {
        let run = self.supply_run()?;
        let (_, line) = self.order_line(&run)?;
        let a = self.get(i);
        let mine = a.order.is_some_and(|carried| {
            carried.to == run.station && carried.part == run.part && carried.lifted == Minute::MAX
        });
        if self.s.data.district(self.s.data.people[i].job) != self.s.data.district(run.station)
            || line.filled.is_some()
            || line.carrier.is_some_and(|c| c != i)
            || (a.order.is_some() && !mine)
            || a.carried.is_some()
            || (!mine
                && (!self.road_open()
                    || self.stock(run.cabinet, run.part) == 0
                    || self.s.data.route_for(i, a.room, run.depot).is_none()))
        {
            return None;
        }
        Some(run)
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
            self.s
                .data
                .people
                .iter()
                .find(|p| self.s.data.district(p.job) == town && p.job == room)
        };
        posted(run.station)
            .or_else(|| {
                self.s
                    .data
                    .people
                    .iter()
                    .find(|p| self.s.data.district(p.job) == town)
            })
            .map(|p| p.id)
    }
    /// The midnight count: a station whose own shelf is out of a part the depot
    /// has is written into the book, in the name of the keeper who counts it.
    /// One line per part and station, written once and kept after it is filled.
    pub(super) fn write_orders(&mut self) {
        let Some(run) = self.supply_run() else {
            return;
        };
        let Some(keeper) = self.station_keeper(&run) else {
            return;
        };
        if self.order_line(&run).is_some() || self.stock(run.shelf, run.part) > 0 {
            return;
        }
        let (on_shelf, part, at, to) = (
            self.stock(run.cabinet, run.part),
            self.s.data.items[run.part].name.clone(),
            self.s.data.rooms[run.depot].name.clone(),
            self.s.data.rooms[run.station].name.clone(),
        );
        let now = self.s.clock.now;
        self.s.orders.push(Order {
            part: run.part,
            depot: run.depot,
            station: run.station,
            asked: now,
            filled: None,
            carrier: None,
            reserved: ItemStack::default(),
        });
        let order = self.s.orders.len() as u64;
        let detail = if on_shelf > 0 {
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
        let k = (order - 1) as usize;
        let stock = std::mem::take(&mut self.s.container_inventory[run.cabinet][run.part]);
        self.s.orders[k].reserved = stock;
        self.s.orders[k].carrier = Some(i);
        let (part, at, to) = (
            self.s.data.items[run.part].name.clone(),
            self.s.data.rooms[run.depot].name.clone(),
            self.s.data.rooms[run.station].name.clone(),
        );
        let request = self.get(i).cause;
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
            format!("{part}: spoken for at the {at} for the {to}"),
            Payload::Supply {
                order,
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
    fn order_of(&self, i: Id) -> Option<(u64, Order)> {
        let carried = self.get(i).order?;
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
            .map(|(k, line)| (k as u64 + 1, *line))
    }
    /// Arrived where the part was said to lie. What the depot gave up is in the
    /// order's keeping now, and the keeper is sent home the way they came, part
    /// in hand. A depot that gave its last to somebody else while the keeper
    /// walked is a walk spent, and the island says so.
    pub(super) fn lift_order(&mut self, i: Id) {
        let Some(carried) = self.get(i).order.filter(|line| line.lifted == Minute::MAX) else {
            return;
        };
        let Some((order, line)) = self.order_of(i) else {
            return;
        };
        let (part, at, to) = (
            self.s.data.items[carried.part].name.clone(),
            self.s.data.rooms[carried.from].name.clone(),
            self.s.data.rooms[carried.to].name.clone(),
        );
        if line.reserved.count == 0 {
            self.edit(i).order = None;
            self.s.orders[(order - 1) as usize].carrier = None;
            self.log(
                i,
                "supply",
                "defer",
                None,
                format!("{part}: the {to} still waits, the {at} has none left to give"),
                Payload::Supply {
                    order,
                    part: carried.part,
                    from: carried.from,
                    to: carried.to,
                    stage: Supply::Deferred,
                },
                vec![carried.request],
            );
            return;
        }
        self.edit(i).order = Some(CarriedPart {
            lifted: self.s.clock.now,
            ..carried
        });
        self.log(
            i,
            "supply",
            "carry",
            None,
            format!("{part}: lifted at the {at} in the keeper's own hands for the {to}"),
            Payload::Supply {
                order,
                part: carried.part,
                from: carried.from,
                to: carried.to,
                stage: Supply::Lifted,
            },
            vec![carried.request],
        );
        let home = carried.to;
        self.run_plan(
            i,
            Plan {
                packed: None,
                errand: None,
                act: Act::Supply,
                to: home,
                peer: None,
                score: 1,
            },
        );
    }


    /// The part put on the station's own shelf, once. The order is closed the
    /// minute it is filled and stays in the book closed: it is not written
    /// again, and what the depot gave up is not made back on its own shelf.
    pub(super) fn fill_order(&mut self, i: Id) {
        let Some(carried) = self.get(i).order.filter(|line| line.lifted < Minute::MAX) else {
            return;
        };
        if self.get(i).room != carried.to {
            return;
        }
        let Some((order, line)) = self.order_of(i) else {
            return;
        };
        let k = (order - 1) as usize;
        let (shelf, room, free) = {
            let shelf = &self.s.data.containers[carried.shelf];
            let free = shelf.capacity
                > self.s.container_inventory[carried.shelf]
                    .iter()
                    .map(|slot| slot.count)
                    .sum::<usize>();
            (shelf.name.clone(), shelf.room, free)
        };
        let (part, at, to) = (
            self.s.data.items[carried.part].name.clone(),
            self.s.data.rooms[carried.from].name.clone(),
            self.s.data.rooms[carried.to].name.clone(),
        );
        if room != Some(carried.to) || line.reserved.count == 0 || !free {
            self.edit(i).order = None;
            self.s.orders[k].carrier = None;
            if line.reserved.count > 0 {
                self.s.container_inventory[carried.cabinet][carried.part] = line.reserved;
                self.s.orders[k].reserved = ItemStack::default();
            }
            self.log(
                i,
                "supply",
                "defer",
                None,
                format!("{part}: the {to} still waits, no room for it on the {shelf}"),
                Payload::Supply {
                    order,
                    part: carried.part,
                    from: carried.from,
                    to: carried.to,
                    stage: Supply::Deferred,
                },
                vec![carried.request],
            );
            return;
        }
        self.s.container_inventory[carried.shelf][carried.part] = line.reserved;
        self.s.orders[k].reserved = ItemStack::default();
        self.s.orders[k].filled = Some(self.s.clock.now);
        self.s.orders[k].carrier = None;
        self.s.stats.supplied += 1;
        let stock = self.s.container_inventory[carried.shelf][carried.part].count;
        self.edit(i).order = None;
        self.log(
            i,
            "supply",
            "deliver",
            None,
            format!("{part}: carried from the {at} to the {to}, {stock} on the {shelf}"),
            Payload::Supply {
                order,
                part: carried.part,
                from: carried.from,
                to: carried.to,
                stage: Supply::Delivered,
            },
            vec![carried.request],
        );
    }
    /// A keeper who turns from an order leaves it behind them. Stock the depot
    /// has already given up goes back on its own shelf, so a part is neither
    /// lost nor doubled by a walk given up on, and the order stands open for
    /// whoever next walks.
    pub(super) fn drop_order(&mut self, i: Id) {
        // A part already in the hands walks on with the keeper: only a stock
        // that is merely spoken for goes back on the depot's shelf.
        if self
            .get(i)
            .order
            .is_some_and(|line| line.lifted < Minute::MAX)
        {
            return;
        }
        let Some(carried) = self.edit(i).order.take() else {
            return;
        };
        let Some((order, line)) = self.order_of(i) else {
            return;
        };
        let k = (order - 1) as usize;
        self.s.orders[k].carrier = None;
        if line.reserved.count == 0 {
            return;
        }
        self.s.container_inventory[carried.cabinet][carried.part] = line.reserved;
        self.s.orders[k].reserved = ItemStack::default();
        let (part, at, to) = (
            self.s.data.items[carried.part].name.clone(),
            self.s.data.rooms[carried.from].name.clone(),
            self.s.data.rooms[carried.to].name.clone(),
        );
        self.log(
            i,
            "supply",
            "defer",
            None,
            format!("{part}: the {to} still waits, the {at} has it back"),
            Payload::Supply {
                order,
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
    fn duty_need(&self, i: Id, room: Id) -> Option<(Id, Id)> {
        let duty = self.s.data.duties[*self.get(i).duty.as_ref()?].clone();
        let run = self.supply_run()?;
        let part = duty.needs.filter(|&need| need == run.part)?;
        (duty.room == room).then_some((part, run.shelf))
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
            Payload::Dark {
                duty,
                part,
                room,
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
        self.wear_tool(i, part, Some(shelf));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The one observable thing this slice adds: the light's own shelf runs out
    /// of the part its duties are named for, the bay depot is asked for one, a
    /// keeper walks the cape road for it, and the depot's own lamp is carried
    /// over and put on the shelf once. The order stays in the book closed.
    #[test]
    fn the_light_asks_the_bay_for_a_lamp_and_carries_it_over_the_cape() {
        let mut sim = Sim::new(42, VILLAGE);
        let run = sim.supply_run().expect("the authored depot and shelf");
        assert_eq!(sim.s.data.rooms[run.depot].key, DEPOT);
        assert_eq!(sim.s.data.rooms[run.station].key, STATION_ROOM);
        assert_eq!(sim.s.data.items[run.part].key, PART);
        let lamp = |sim: &Sim, box_: Id| sim.s.container_inventory[box_][run.part].count;
        let mut shelf_over_time = vec![];
        for day in 1..=120 {
            sim.advance(1440 * day);
            sim.check();
            shelf_over_time.push((day, lamp(&sim, run.shelf), lamp(&sim, run.cabinet)));
        }
        let out = shelf_over_time
            .iter()
            .filter(|(_, on_shelf, _)| *on_shelf == 0)
            .count();
        println!(
            "orders {:?} supplied {} dark {} shelf-empty days {} last {:?}",
            sim.s.orders, sim.s.stats.supplied, sim.s.stats.dark, out, shelf_over_time[119]
        );
        for (day, on_shelf, in_cabinet) in &shelf_over_time {
            if *day <= 3 || *day % 20 == 0 {
                println!("  day {day}: {on_shelf} on the shelf, {in_cabinet} at the depot");
            }
        }
        for k in 0..sim.s.events.len() {
            if let Payload::Supply {
                order,
                stage,
                from,
                to,
                ..
            } = &sim.s.events[k].payload
            {
                println!(
                    "  #{} m{} supply {stage:?} #{order} {} -> {} by {}",
                    sim.s.events[k].id,
                    sim.s.events[k].time,
                    sim.s.data.rooms[*from].key,
                    sim.s.data.rooms[*to].key,
                    sim.s.events[k].actor
                );
            }
        }
        let a = sim.get(76);
        println!(
            "keeper 76: room {} act {:?} job {} home {} plan {:?} order {:?}",
            sim.s.data.rooms[a.room].key,
            a.act,
            sim.s.data.rooms[sim.s.data.people[76].job].key,
            sim.s.data.rooms[sim.s.data.people[76].home].key,
            a.plan,
            a.order
        );
        let mut shown = 0;
        for k in 0..sim.s.events.len() {
            let e = &sim.s.events[k];
            if e.actor == 76 && shown < 26 {
                shown += 1;
                println!("  m{} #{} {}/{}: {}", e.time, e.id, e.system, e.kind, e.detail);
            }
        }
        println!(
            "keeper 74: room {} act {:?} order {:?}",
            sim.s.data.rooms[sim.get(74).room].key,
            sim.get(74).act,
            sim.get(74).order
        );
        assert_eq!(
            sim.s.orders.len(),
            1,
            "one part asked once, and the book does not refill itself"
        );
        assert!(
            sim.s.orders[0].filled.is_some(),
            "the order stands filled: {:?}",
            sim.s.orders[0]
        );
        assert_eq!(sim.s.stats.supplied, 1, "the lamp is put down once");
        assert!(
            lamp(&sim, run.shelf) > 0,
            "the part is on the station's own shelf"
        );
    }
}

