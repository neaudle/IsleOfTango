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
    /// Whether an open order has this very part set aside for its walk.
    pub(super) fn spoken_for(&self, serial: u32) -> bool {
        self.s.orders.iter().any(|o| o.reserved == Some(serial))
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
    fn order_line(&self, run: &Run) -> Option<(u64, Order)> {
        self.s
            .orders
            .iter()
            .enumerate()
            .find(|(_, line)| {
                line.part == run.part && line.station == run.station && line.filled.is_none()
            })
            .map(|(k, line)| (k as u64 + 1, *line))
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
        let k = (order - 1) as usize;
        // The cabinet gives its spare up the minute the keeper commits - unless
        // the order is already holding one from a walk that was given up on, in
        // which case there is nothing here to take and the keeper sets out with
        // what the order keeps.
        if self.s.orders[k].reserved.is_none() {
            self.s.orders[k].reserved = self.parts_in(run.cabinet, run.part).first().copied();
        }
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
        self.assigned_order(i, &carried)
    }
    /// The book's line a part record belongs to, read from the record itself:
    /// the open line that names this resident as its carrier and asks the same
    /// part at the same station. It is read from the record, not from the
    /// resident's own keeping, so it still answers on the minute that keeping is
    /// cleared - a walk given up on cannot release what it can no longer name.
    fn assigned_order(&self, i: Id, carried: &CarriedPart) -> Option<(u64, Order)> {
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
        if line.reserved.is_none() {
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
                order,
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
            Plan { why: None,
                packed: None,
                errand: None,
                act: Act::Supply,
                to: home,
                peer: None,
                score: 1,
                chore: None,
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
        let k = (order - 1) as usize;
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
            self.s.orders[k].reserved = None;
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
                    order,
                    part: carried.part,
                    from: carried.from,
                    to: carried.to,
                    stage: Supply::Deferred,
                },
                vec![carried.request],
            );
            return;
        };
        self.s.orders[k].filled = Some(self.s.clock.now);
        self.s.orders[k].carrier = None;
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
                order,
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
        let k = (order - 1) as usize;
        self.edit(i).order = None;
        self.s.orders[k].carrier = None;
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
            self.s.orders[k].reserved = None;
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
mod tests {
    use super::*;

    /// Make a container hold exactly `n` whole parts of one kind.
    fn set_stock(sim: &mut Sim, container: Id, part: Id, n: usize) {
        for t in sim.things_at(Place::Stored(container)) {
            if sim.thing(t).is_some_and(|r| r.item == Some(part)) {
                sim.things.remove(t);
            }
        }
        for _ in 0..n {
            sim.spawn_object(part, Owner::Nobody, Place::Stored(container));
        }
    }

    /// The one observable thing this slice adds: the light's own shelf runs out
    /// of the part its duties are named for, the bay depot is asked for one, a
    /// keeper walks the cape road for it, and the depot's own lamp is carried
    /// over and put on the shelf once. The order stays in the book closed.
    #[test]
    fn a_lit_lighthouse_halves_the_fog_delay_on_the_ferry() {
        let mut sim = Sim::new(42, VILLAGE);
        let run = sim.supply_run().unwrap();
        let ferry_room = crate::tests::room(&sim.s.data, "bay-ferry");
        let local = sim.s.data.district(ferry_room);
        let other = sim.s.data.index.towns[(local + 1) % 2].center;
        // Find a foggy minute and compare the leg with the shelf empty and stocked.
        let foggy = (0..90 * 1440)
            .step_by(60)
            .find(|&t| sim.weather_at(t).fog)
            .expect("fog in 90 days");
        sim.s.clock.now = foggy;
        set_stock(&mut sim, run.shelf, run.part, 0);
        assert!(!sim.lighthouse_lit());
        let dark = sim.leg_minutes(ferry_room, other);
        set_stock(&mut sim, run.shelf, run.part, 1);
        assert!(sim.lighthouse_lit());
        let lit = sim.leg_minutes(ferry_room, other);
        let delay = sim.s.data.ferry_fog_delay(ferry_room);
        assert!(delay >= 2, "authored ferry fog delay");
        assert_eq!(dark - lit, delay - delay / 2);
    }

    #[test]
    fn the_light_asks_the_bay_for_a_lamp_and_carries_it_over_the_cape() {
        let mut sim = Sim::new(42, VILLAGE);
        let run = sim.supply_run().expect("the authored depot and shelf");
        assert_eq!(sim.s.data.rooms[run.depot].key, DEPOT);
        assert_eq!(sim.s.data.rooms[run.station].key, STATION_ROOM);
        assert_eq!(sim.s.data.items[run.part].key, PART);
        let lamp = |sim: &Sim, box_: Id| sim.stock(box_, run.part);
        // The world this needs: the light's own shelf has never held a spare,
        // and the bay's cabinet is the island's one shop that makes them. Both
        // counts are the island's own stock, read as the sim holds it.
        assert_eq!(lamp(&sim, run.shelf), 0, "the light starts with no spare");
        assert_eq!(
            sim.s.data.items[run.part].workplace.as_deref(),
            Some(DEPOT),
            "the part is made at the depot it is asked of"
        );
        let mut stock = vec![(0, lamp(&sim, run.shelf), lamp(&sim, run.cabinet))];
        // The month is walked an hour at a time and the island's own log is read
        // as it runs: the log is a ring of a few thousand events, so a count
        // taken at the end of a month would have lost the day it happened.
        let mut tale: Vec<(Minute, Supply)> = vec![];
        let mut told = 0u64;
        for hour in 1..=30 * 24 {
            sim.advance(60 * hour);
            if (60 * hour) % 1440 == 0 {
                sim.check();
            }
            stock.push((60 * hour, lamp(&sim, run.shelf), lamp(&sim, run.cabinet)));
            let newest = sim.s.events.iter().map(|e| e.id).max().unwrap_or(told);
            for e in sim.s.events.iter().filter(|e| e.id > told) {
                if let Payload::Supply { stage, .. } = e.payload {
                    tale.push((e.time, stage));
                }
            }
            told = newest;
        }
        let told = |stage: Supply| tale.iter().filter(|t| t.1 == stage).count();
        let when = |stage: Supply| {
            tale.iter()
                .find(|(_, told)| *told == stage)
                .map(|(at, _)| *at)
                .expect("the island told of this stage")
        };
        // One part, asked once, carried once and put down once.
        assert_eq!(sim.s.orders.len(), 1, "one line in the order book");
        assert_eq!(sim.s.stats.supplied, 1, "the lamp is put down once");
        assert_eq!(told(Supply::Asked), 1, "the bay is asked once, not daily");
        assert_eq!(told(Supply::Reserved), 1, "the bay gives up its stock once");
        assert_eq!(told(Supply::Lifted), 1, "the part is taken up once");
        assert_eq!(
            told(Supply::Delivered),
            1,
            "the part is put on the shelf once"
        );
        assert_eq!(
            told(Supply::Deferred),
            0,
            "the walk was not given up on: {tale:?}"
        );
        let (order, spoke, landed) = (
            &sim.s.orders[0],
            when(Supply::Reserved),
            when(Supply::Delivered),
        );
        println!(
            "order #1, asked m{}, spoken for m{}, landed m{}, part {}, {} -> {}: supplied {} dark {}",
            order.asked,
            spoke,
            landed,
            sim.s.data.items[order.part].name,
            sim.s.data.rooms[order.depot].key,
            sim.s.data.rooms[order.station].key,
            sim.s.stats.supplied,
            sim.s.stats.dark
        );
        println!("  the island told of {tale:?}");
        // The consequence, read across the two minutes it happens at: the minute
        // the keeper is made the carrier, the depot's own cabinet holds one lamp
        // less than it held that hour; the minute the keeper walks in, the
        // station's shelf holds one lamp more. The depot's cabinet moves for
        // other reasons too (its own hands borrow the lamp for a shift), so it
        // is measured across the order's own minutes and nowhere else.
        let gave_up = stock
            .iter()
            .position(|s| s.0 > spoke)
            .expect("an hour to come");
        let came_in = stock
            .iter()
            .position(|s| s.0 > landed)
            .expect("an hour to come");
        let (store_before, store_after) = (stock[gave_up - 1].2, stock[gave_up].2);
        let (shelf_before, shelf_after) = (stock[came_in - 1].1, stock[came_in].1);
        println!(
            "  the bay held {store_before} lamp(s) before m{spoke} and {store_after} after; the light held {} before m{landed} and {shelf_after} after",
            stock[came_in - 1].1
        );
        assert_eq!(
            store_after + 1,
            store_before,
            "the depot's stock falls by its one spare when the walk is walked"
        );
        assert_eq!(
            shelf_after,
            shelf_before + 1,
            "the station's stock rises by that one spare when the keeper arrives"
        );
        assert!(
            landed > spoke,
            "the shelf is filled on the arrival, not before it: m{spoke} then m{landed}"
        );
        // And it is the only such move the order book makes in the month.
        let let_in: Vec<_> = stock
            .windows(2)
            .filter(|w| w[1].1 == w[0].1 + 1)
            .map(|w| w[1].0)
            .collect();
        println!("  the light took a lamp in at minute {let_in:?} of the month");
        assert_eq!(
            let_in,
            vec![stock[came_in].0],
            "the station's shelf rises once, on the hour the keeper came in, and rests"
        );
        assert_eq!(
            sim.s.stats.supplied,
            let_in.len() as u64,
            "one delivery, one putting down"
        );
        let (at, on_shelf, in_cabinet) = stock[stock.len() - 1];
        println!("  minute {at}: {on_shelf} on the shelf, {in_cabinet} at the depot");
        assert_eq!(on_shelf, 1, "the light ends the month with its spare");
        assert_eq!(
            order.reserved, None,
            "what the depot gave up is not held in two places"
        );
        assert_eq!(
            order.carrier, None,
            "the order is nobody's errand once it is filled"
        );
        assert!(order.filled.is_some(), "the order stands open: {order:?}");
        assert!(
            sim.s.stats.dark > 0,
            "the light was kept in the dark while its shelf was out"
        );
    }

    /// Set one resident down in a room as if they had walked in: a walk that is
    /// given up on the road has to release its seat in the room it was heading
    /// for first, or the island's own reservation book is left lying.
    fn stand_in(sim: &mut Sim, i: Id, room: Id) {
        if sim.get(i).act == Travel {
            let target = sim.get(i).target;
            sim.reserved[target] -= 1;
        }
        crate::tests::relocate(sim, i, room);
    }
    /// One keeper with the depot's own lamp spoken for the walk: the light's
    /// shelf has never held a spare, the bay's cabinet holds the island's one,
    /// and the keeper posted to the light is the order's carrier with the lamp in
    /// the order's keeping.
    fn a_keeper_with_a_spoken_for_lamp() -> (Sim, Run, Id) {
        let mut sim = Sim::new(42, VILLAGE);
        let run = sim.supply_run().expect("the authored depot and shelf");
        assert_eq!(sim.stock(run.shelf, run.part), 0);
        assert_eq!(sim.stock(run.cabinet, run.part), 1);
        sim.write_orders();
        let keeper = sim
            .station_keeper(&run)
            .expect("a keeper posted to the light");
        assert!(
            sim.reserve_for_order(keeper),
            "the keeper is offered the walk"
        );
        assert_eq!(
            sim.stock(run.cabinet, run.part),
            0,
            "the depot has given its lamp up"
        );
        assert_eq!(sim.s.orders[0].carrier, Some(keeper));
        assert!(sim.s.orders[0].reserved.is_some());
        (sim, run, keeper)
    }
    #[test]
    fn a_postcard_changes_hands_only_on_arrival_with_its_addressee_present() {
        for recipient_present in [false, true] {
            let mut sim = Sim::new(42, VILLAGE);
            let run = sim.supply_run().unwrap();
            let recipient = sim.station_keeper(&run).unwrap();
            sim.write_orders();
            let carrier = (0..sim.s.data.people.len())
                .find(|&id| id != recipient && sim.order_offer(id).is_some())
                .expect("another station resident can carry the part");
            assert!(sim.reserve_for_order(carrier));
            let sender = (0..sim.s.data.people.len())
                .find(|&id| {
                    id != carrier && id != recipient && sim.s.data.people[id].machine.is_none()
                })
                .unwrap();
            for (id, room) in [
                (carrier, run.depot),
                (sender, run.depot),
                (
                    recipient,
                    if recipient_present {
                        run.station
                    } else {
                        run.depot
                    },
                ),
            ] {
                stand_in(&mut sim, id, room);
                if id != carrier {
                    let end = sim.get(id).end;
                    sim.s.clock.queue.remove(&(end, id));
                    sim.start(id, Act::Rest, room, 400);
                }
            }
            sim.run_plan(
                carrier,
                Plan { why: None,
                    act: Act::Supply,
                    to: run.depot,
                    packed: None,
                    peer: None,
                    score: 1,
                    errand: None,
                    chore: None,
                },
            );
            let card = sim.get(carrier).postcard.expect("a postcard in hand");
            assert_eq!((card.sender, card.recipient), (sender, recipient));
            let arrival = loop {
                let a = sim.get(carrier);
                assert_eq!(a.act, Act::Travel);
                let (arrives, destination) = (a.end, a.target);
                assert!(arrives < 400);
                sim.advance(arrives - 1);
                let held = sim.thing(card.thing).unwrap();
                assert_eq!(
                    (held.owner, held.place),
                    (Owner::Person(sender), Place::Carried(carrier))
                );
                assert!(
                    !sim.s
                        .events
                        .iter()
                        .any(|e| e.system == "postcard" && e.kind == "deliver")
                );
                sim.advance(arrives);
                if destination == run.station {
                    break arrives;
                }
            };
            assert_eq!(sim.get(carrier).room, run.station);
            let held = sim.thing(card.thing).unwrap();
            let mut deliveries = sim
                .s
                .events
                .iter()
                .filter(|e| e.system == "postcard" && e.kind == "deliver");
            if recipient_present {
                assert_eq!(
                    (held.owner, held.place),
                    (Owner::Person(recipient), Place::Carried(recipient))
                );
                assert_eq!(sim.get(carrier).postcard, None);
                let delivered = deliveries.next().unwrap();
                assert_eq!(
                    (
                        delivered.actor,
                        delivered.peer,
                        delivered.room,
                        delivered.time
                    ),
                    (carrier, Some(recipient), run.station, arrival)
                );
                assert!(delivered.parents.contains(&card.accepted));
                assert!(
                    matches!(delivered.payload, Payload::Postcard { sender: from, recipient: to, thing }
                    if (from, to, thing) == (sender, recipient, card.thing))
                );
            } else {
                assert_eq!(
                    (held.owner, held.place),
                    (Owner::Person(sender), Place::Carried(carrier))
                );
                assert_eq!(sim.get(carrier).postcard, Some(card));
            }
            assert!(deliveries.next().is_none());
        }
    }

    /// The lamp lying in one of the island's own holders, as keeper and wear, so
    /// a part that was written over rather than transferred can be seen.
    fn lamp(sim: &Sim, box_: Id, part: Id) -> (usize, i32) {
        let lying = sim.parts_in(box_, part);
        (
            lying.len(),
            lying.first().map_or(0, |&t| sim.thing(t).unwrap().left),
        )
    }
    /// What the island told of the station order, in the order it told it.
    fn supply_told(sim: &Sim) -> Vec<String> {
        sim.s
            .events
            .iter()
            .filter(|e| e.system == "supply")
            .map(|e| e.kind.clone())
            .collect()
    }
    /// What a walk given up on owes the depot. The lamp came off the depot's own
    /// shelf the minute the keeper committed, so turning aside has to put it
    /// back: the order is read out of the book before the keeper's own record is
    /// cleared, the lamp is transferred into the cabinet's own empty slot, and
    /// the order stands open and unclaimed for the next walk.
    #[test]
    fn a_keeper_turned_aside_gives_the_depot_lamp_back() {
        let (mut sim, run, keeper) = a_keeper_with_a_spoken_for_lamp();
        let wears = sim.s.data.items[run.part].uses as i32;
        assert_eq!(lamp(&sim, run.cabinet, run.part), (0, 0));
        // The keeper is turned aside on the way: the walk to the depot is no
        // longer the plan, which is exactly what interrupts a reservation.
        let here = sim.get(keeper).room;
        sim.run_plan(
            keeper,
            Plan { why: None,
                packed: None,
                errand: None,
                act: Rest,
                to: here,
                peer: None,
                score: 1,
                chore: None,
            },
        );
        sim.check();
        assert_eq!(
            lamp(&sim, run.cabinet, run.part),
            (1, wears),
            "the depot has its own lamp back, whole"
        );
        assert_eq!(
            sim.s.orders[0].reserved, None,
            "the order holds nothing in two places"
        );
        assert_eq!(
            sim.s.orders[0].carrier, None,
            "the order is nobody's errand"
        );
        assert!(
            sim.s.orders[0].filled.is_none(),
            "the order stands open: {:?}",
            sim.s.orders[0]
        );
        assert_eq!(sim.get(keeper).order, None, "the keeper carries nothing");
        assert!(
            sim.order_offer(keeper).is_some(),
            "the same keeper is offered the walk again"
        );
        assert_eq!(
            supply_told(&sim),
            vec!["ask", "reserve", "defer"],
            "the walk is told as far as it came"
        );
    }

    /// A keeper who walks in with the depot's lamp to a station that has found a
    /// lamp of its own while they walked. The shelf's own slot is occupied then,
    /// so nothing is put on top of it: the order is not filled, the station's own
    /// lamp keeps its wear, and the carried lamp stays in the hands that lifted
    /// it.
    #[test]
    fn a_station_shelf_that_is_full_keeps_the_lamp_in_hand() {
        let (mut sim, run, keeper) = a_keeper_with_a_spoken_for_lamp();
        let wears = sim.s.data.items[run.part].uses as i32;
        stand_in(&mut sim, keeper, run.depot);
        sim.lift_order(keeper);
        assert!(
            sim.get(keeper)
                .order
                .is_some_and(|line| line.lifted < Minute::MAX),
            "the lamp is in the keeper's hands"
        );
        assert!(
            sim.s.orders[0].reserved.is_some(),
            "and walked in the order's keeping"
        );
        set_stock(&mut sim, run.shelf, run.part, 1);
        let own = sim.parts_in(run.shelf, run.part)[0];
        sim.things
            .set::<crate::things::Durability>(own, |d| d.0 = 3);
        // The walk home is walked, not teleported: every leg is timed, the
        // keeper is travelling the whole way, and on the minute they stand in
        // the station they are still scheduled - the lamp that cannot be put
        // down must not cost them the rest of their day.
        let mut from = run.depot;
        for to in sim.s.data.route_for(keeper, from, run.station).unwrap() {
            assert!(
                sim.s.data.ferry_between(from, to).is_none(),
                "the lamp is carried over the cape, not by ferry"
            );
            assert!(
                !matches!(sim.s.data.rooms[to].portal, Portal::Sea),
                "and walked, not rowed"
            );
            from = to;
        }
        while sim.get(keeper).room != run.station {
            assert_eq!(sim.get(keeper).act, Travel, "walking all the way");
            sim.advance(sim.get(keeper).end);
        }
        assert!(
            sim.get(keeper).end > sim.s.clock.now,
            "the keeper who cannot put the lamp down keeps their clock"
        );
        sim.check();
        assert_eq!(
            lamp(&sim, run.shelf, run.part),
            (1, 3),
            "the station's own worn lamp is not written over"
        );
        let held = sim.s.orders[0]
            .reserved
            .expect("the lamp is still the order's");
        assert_eq!(
            (1, sim.thing(held).unwrap().left),
            (1, wears),
            "the lamp that could not be put down is still accounted for"
        );
        assert!(
            sim.s.orders[0].filled.is_none(),
            "a lamp that did not land fills nothing: {:?}",
            sim.s.orders[0]
        );
        assert_eq!(
            sim.s.orders[0].carrier,
            Some(keeper),
            "the keeper who lifted it is still the one carrying it"
        );
        assert_eq!(sim.s.stats.supplied, 0, "nothing was put down");
        assert!(
            sim.get(keeper)
                .order
                .is_some_and(|line| line.lifted < Minute::MAX),
            "the lamp stays in the hands that lifted it"
        );
        assert_eq!(
            supply_told(&sim),
            vec!["ask", "reserve", "carry", "defer"],
            "the walk is told as far as it came"
        );

        // Once the station's own lamp is gone from the shelf, the keeper can
        // put down the one they have been carrying. The order that opened on
        // the first arrival is the one that closes on the second.
        set_stock(&mut sim, run.shelf, run.part, 0);
        sim.edit(keeper).plan = Some(Plan { why: None,
            packed: None,
            errand: None,
            act: Act::Supply,
            to: run.station,
            peer: None,
            score: 1,
            chore: None,
        });
        sim.advance(sim.get(keeper).end);
        sim.check();
        assert_eq!(sim.s.orders.len(), 1, "one ask, one line");
        assert!(
            sim.s.orders[0].filled.is_some(),
            "the order that opened is the one that closes: {:?}",
            sim.s.orders[0]
        );
        assert!(
            sim.s.orders[0].reserved.is_none(),
            "and nothing is left in the order's keeping"
        );
        assert_eq!(sim.s.stats.supplied, 1, "one lamp came down");
        assert_eq!(
            lamp(&sim, run.shelf, run.part),
            (1, wears),
            "the station's shelf has the carried lamp, whole"
        );
    }

    /// The month's one spare is a tool, and a tool is used up. The light's shelf
    /// holds the lamp the keeper carried over, the lamp is spent by the keeper's
    /// own shifts, and the island is asked again - with the filled order still
    /// standing in the book exactly as it was written.
    #[test]
    fn a_light_that_runs_out_again_is_asked_for_again() {
        let mut sim = Sim::new(42, VILLAGE);
        let run = sim.supply_run().expect("the authored depot and shelf");
        let mut asked = 0;
        let mut told = 0u64;
        let mut history: Vec<Order> = vec![];
        let mut spent = None;
        for hour in 1..=30 * 24 {
            sim.advance(60 * hour);
            if (60 * hour) % 1440 == 0 {
                sim.check();
            }
            for e in sim.s.events.iter().filter(|e| e.id > told) {
                if matches!(
                    e.payload,
                    Payload::Supply {
                        stage: Supply::Asked,
                        ..
                    }
                ) {
                    asked += 1;
                }
            }
            told = sim.s.events.iter().map(|e| e.id).max().unwrap_or(told);
            // The lamp the keeper carried over is spent the hour it lands, which
            // is the depletion the second ask is written for. The depot has no
            // second spare to hand, so the book is what has to change.
            if spent.is_none() && sim.s.stats.supplied == 1 {
                spent = Some(60 * hour);
                history = sim.s.orders.clone();
                set_stock(&mut sim, run.shelf, run.part, 0);
            }
        }
        let spent = spent.expect("the lamp is carried over inside the month");
        assert_eq!(history.len(), 1, "the month's one ask: {history:?}");
        assert!(
            history[0].filled.is_some(),
            "the first ask was filled: {:?}",
            history[0]
        );
        assert_eq!(
            sim.s.orders.len(),
            2,
            "the light is asked for again: {:?}",
            sim.s.orders
        );
        assert_eq!(
            sim.s.orders[0], history[0],
            "the filled order stays in the book as it was written"
        );
        // The later depletion is a fresh ask and the filled line is kept: the
        // book grows, it is not written over.
        assert!(
            sim.s.orders.len() >= 2,
            "the light is asked for again: {:?}",
            sim.s.orders
        );
        assert!(
            sim.s.orders[1].asked > spent,
            "the second ask is written at a later depletion, not before it: {spent} then {}",
            sim.s.orders[1].asked
        );
        // One depletion is one ask: the book is not written again the next
        // midnight, and a filled line is history, never an open ask.
        assert_eq!(
            asked as usize,
            sim.s.orders.len(),
            "one ask written per real depletion, not one per day: {asked} asks, {:?}",
            sim.s.orders
        );
        assert!(
            sim.s
                .orders
                .iter()
                .filter(|line| line.filled.is_none())
                .count()
                <= 1,
            "one open line at a time: {:?}",
            sim.s.orders
        );
        // And the new line is a live order, not a written-down nothing: the bay
        // makes a second spare and it is walked over too.
        assert!(
            sim.s.orders[1].filled.is_some(),
            "the new line is a live order the depot answers: {:?}",
            sim.s.orders[1]
        );
        assert_eq!(
            sim.s.stats.supplied as usize,
            sim.s
                .orders
                .iter()
                .filter(|line| line.filled.is_some())
                .count(),
            "one delivery per filled line: {:?}, supplied {}",
            sim.s.orders,
            sim.s.stats.supplied
        );
        sim.check();
        println!(
            "  asked m{}, landed m{}, asked again m{}: {asked} asks, {} lines, {} deliveries",
            history[0].asked,
            history[0].filled.expect("the first ask was filled"),
            sim.s.orders[1].asked,
            sim.s.orders.len(),
            sim.s.stats.supplied
        );
    }

    /// The look a kept lamp shift takes: the condition told is the registry
    /// thing's own, read off its shelf before the shift wears it by one use.
    #[test]
    fn the_keeper_tells_the_lamp_condition_seen_before_the_shift_wears_it() {
        let mut sim = Sim::new(42, VILLAGE);
        let run = sim.supply_run().expect("the authored depot and shelf");
        let made = sim.s.data.items[run.part].uses;
        set_stock(&mut sim, run.shelf, run.part, 1);
        let worn = made as i32 - made as i32 / 4;
        let own = sim.parts_in(run.shelf, run.part)[0];
        sim.things
            .set::<crate::things::Durability>(own, |d| d.0 = worn);
        let lamp_duty = (0..sim.s.data.duties.len())
            .find(|&k| sim.s.data.duties[k].needs == Some(run.part))
            .expect("the authored lamp duty");
        let tower = sim.s.data.duties[lamp_duty].room;
        let keeper = sim
            .s
            .data
            .people
            .iter()
            .find(|p| p.job == tower)
            .expect("a keeper posted to the tower")
            .id;
        let mut at = 0;
        for minute in (7 * 60..16 * 60).step_by(5) {
            sim.s.clock.now = minute;
            if sim.pick_duty(keeper, tower) == Some(lamp_duty) {
                at = minute;
                break;
            }
        }
        assert!(at > 0, "the lamp duty is never offered");
        sim.s.clock.now = at;
        stand_in(&mut sim, keeper, tower);
        sim.run_plan(
            keeper,
            Plan { why: None,
                packed: None,
                errand: None,
                chore: None,
                act: Act::Work,
                to: tower,
                peer: None,
                score: 1,
            },
        );
        assert_eq!(sim.get(keeper).duty, Some(lamp_duty));
        let end = sim.get(keeper).end;
        sim.advance(end + 1);
        sim.check();
        let told: Vec<_> = sim
            .s
            .events
            .iter()
            .filter(|e| e.system == "work" && e.kind == "seen")
            .collect();
        assert_eq!(told.len(), 1, "{told:?}");
        assert_eq!(told[0].actor, keeper);
        assert_eq!(told[0].room, tower);
        let Payload::Seen {
            duty,
            part,
            room,
            container,
            uses,
            made: m,
        } = told[0].payload.clone()
        else {
            panic!("typed event expected");
        };
        assert_eq!(
            (duty, part, room, container),
            (lamp_duty, run.part, tower, run.shelf)
        );
        assert_eq!((uses, m), (worn, made), "seen before wear, from the thing");
        assert_eq!(
            lamp(&sim, run.shelf, run.part),
            (1, worn - 1),
            "one use worn, as always"
        );
        assert!(sim.s.orders.is_empty());
        assert_eq!((sim.s.stats.supplied, sim.s.stats.returned), (0, 0));
    }
}
