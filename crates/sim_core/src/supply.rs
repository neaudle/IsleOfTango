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
        })
    }
    /// How many of a part lie in one of the island's own containers.
    fn stock(&self, container: Id, part: Id) -> usize {
        self.parts_in(container, part).len()
    }
    /// The parts lying in one container that no order has spoken for, lowest
    /// serial first.
    fn parts_in(&self, container: Id, part: Id) -> Vec<u32> {
        self.things_at(Place::Stored(container))
            .into_iter()
            .filter(|&t| self.thing(t).is_some_and(|r| r.item == Some(part)) && !self.spoken_for(t))
            .collect()
    }
    /// Whether a station order or workshop commission has reserved this object.
    pub(super) fn spoken_for(&self, serial: u32) -> bool {
        self.s.orders.iter().any(|o| o.reserved == Some(serial))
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
    /// One part moved out of a holder's keeping into a container of one room.
    /// The move is a single transfer into a slot that is empty on a container
    /// that has room, and the stock is given up only on the minute it lands: the
    /// container it landed in comes back, and `None` means nothing was given up,
    /// so a part the room cannot take stays in the hands or the order that held
    /// it. The stock is the caller's copy until this says otherwise, and `named`
    /// is the container the part was asked for, tried before its neighbours.
    fn give_part_in(&mut self, named: Id, room: Id, part: Id, held: u32) -> Option<Id> {
        let place = self.part_place(named, room, part)?;
        self.set_place(held, Place::Stored(place));
        Some(place)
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
        let run = self.supply_run()?;
        let (_, line) = self.order_line(&run)?;
        let a = self.get(i);
        let mine = a.order.is_some_and(|carried| {
            carried.to == run.station && carried.part == run.part && carried.lifted == Minute::MAX
        });
        // The walk carries the depot's own spare, or the spare the order is
        // still holding from a walk that was given up on.
        let ready = line.reserved.is_some() || self.stock(run.cabinet, run.part) > 0;
        if self.s.data.district(self.s.data.people[i].job) != self.s.data.district(run.station)
            || line.carrier.is_some_and(|c| c != i)
            || (a.order.is_some() && !mine)
            || a.carried.is_some()
            || (!mine
                && (!self.road_open()
                    || !ready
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
    /// One open line per part and station, and a filled line stays in the book
    /// as history: the shelf running out again after a delivery is a fresh ask,
    /// written once the station is truly out and no order stands open.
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
            reserved: None,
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
        // The cabinet gives its spare up the minute the keeper commits - unless
        // the order is already holding one from a walk that was given up on, in
        // which case there is nothing here to take and the keeper sets out with
        // what the order keeps.
        if self.line_mut(order).reserved.is_none() {
            self.line_mut(order).reserved = self.parts_in(run.cabinet, run.part).first().copied();
        }
        self.line_mut(order).carrier = Some(i);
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
        if line.reserved.is_none() {
            self.edit(i).order = None;
            self.line_mut(order).carrier = None;
            self.log(
                i,
                "supply",
                "defer",
                None,
                format!("{part}: the {to} still waits, the {at} has none left to give"),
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
        }
        if let Some(t) = line.reserved {
            self.set_place(t, Place::Carried(i));
            self.handle(t, i);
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
                order: order.number(),
                part: carried.part,
                from: carried.from,
                to: carried.to,
                stage: Supply::Lifted,
            },
            vec![carried.request],
        );
        self.take_postcard(i, carried);
        let home = carried.to;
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
        let landed = line
            .reserved
            .and_then(|t| self.give_part_in(named, place, carried.part, t));
        if landed.is_some() {
            self.line_mut(order).reserved = None;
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
        self.s.stats.supplied += 1;
        let (stock, shelf) = (
            self.stock(box_, carried.part),
            self.s.data.containers[box_].name.clone(),
        );
        self.edit(i).order = None;
        self.log(
            i,
            "supply",
            "deliver",
            None,
            format!("{part}: carried from the {at} to the {to}, {stock} on the {shelf}"),
            Payload::Supply {
                order: order.number(),
                part: carried.part,
                from: carried.from,
                to: carried.to,
                stage: Supply::Delivered,
            },
            vec![carried.request],
        );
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
            self.line_mut(order).reserved = None;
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
    /// Whether the station's own shelf holds the lamp its light is trimmed with.
    pub(super) fn lighthouse_lit(&self) -> bool {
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
mod tests;
