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
//! The shift that is spent on such a part is also the look taken at it: the
//! keeper who works the duty the part is named for sees the condition the
//! station's own part is actually in, and the island records that condition as
//! observed (`work/seen`). The telling decides nothing: the shift wears the part
//! the one use it always wore, a station out of it is told as it always was
//! (`work/dark`), and the book is written by the midnight count, not by a look.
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
//! The same walk carries the worked-down part home. A station keeps its part
//! until a replacement comes over the cape; the hands that bring the fresh one
//! take the worn one off its shelf and hand it into the depot's own bin for spent
//! parts, on the walk the island already walks. Nothing is asked for it and no
//! second walk is walked for it, and a spent part is never counted as the depot's
//! serviceable stock: a lamp worked out is not a spare.
//!
//! The same walk carries a report home as well. The look the keeper's own shift
//! took at the station's lamp - the `work/seen` telling, by its own event id -
//! goes home in the keeper's keeping and is told on the one minute the keeper
//! stands at the depot, to the one resident standing there. Nobody is told on the
//! road and nobody is told before the keeper is there; a depot with nobody in it
//! is told nothing, and the report stays in the keeper's keeping until it is. It
//! tells what the keeper saw and decides nothing: no order, walk, mending or
//! worked hour follows from it.
//!
//! The same run is walked to more than one working place. The repair shop in
//! Lantern Bay keeps a spare of the same part on its own tool cabinet and works
//! it on the shift that fits a replacement piece; when its own spare is worked
//! out it is written into the same book and asked of the same depot, and the
//! lamp is walked to the shop's own cabinet by one of the shop's own people, on
//! the same plan and the same road. Nothing is invented for the shop: no second
//! depot, no second transport, no second book, and no second inventory - the
//! shop's spare lies in the same containers the island already counts.
//!
//! A workshop also answers a part carried into it. The hands that walk in with a
//! worked-out core of the part the shop keeps are answered there and then, on the
//! one minute they walk in: the shop's whole spare comes off its own cabinet into
//! those hands, and the core is hung on the cabinet in the slot the spare left, by
//! the one transfer a part is always moved by. Each part keeps the wear it came
//! with, so the core the shop is left with and the spare walked out with are the
//! two parts that were in the room. A shop with no whole spare to give, and a
//! cabinet with no free slot for the core, leave both parts where they stood.
//!
//! The same walk carries a word. A resident standing in the depot's room on the
//! minute the part is lifted there leaves the day's weather with the hands walking
//! out of it, named for the one keeper who keeps the shelf the part is for, and
//! that keeper hears it on the one minute the carrier walks into their room - by
//! their own ears and by nobody else's, on the walk and not before it. There is no
//! post here: no box, no route, no round, no reader. A word is a thing in a
//! resident's keeping, told to the person it names in the room its carrier
//! arrives at, and left unsaid where that person is not standing.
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
/// The working place this slice keeps supplied: the light, asked of the depot
/// it is reached from on foot, and the repair shop in the depot's own town. Both
/// are content's own rooms and both keep their spare in a container content
/// authors for them; a working place content has no shelf for is asked for
/// nothing, and nothing is asked of anywhere the ferry goes out to.
const SHOPS: [(&str, &str); 1] = [("bay-forge", "bay-forge-cabinet")];
/// The wind the cape road is not walked in, km/h. It is the wind the ferry
/// itself is refused at: the road along the cape is as bare as the water.
const ROAD_WIND_KMH: u64 = 56;
/// The part a working station cannot be kept without, as an item key. A signal
/// lamp is the island's own: the ferry depot makes it and hangs it on its own
/// cabinet, and the tower's lamp and the fog signal are both kept with one.
const PART: &str = "signal-lamp";
/// The depot's bin for parts that are worked out, read from content. A spent
/// part is handed into this and never onto the cabinet a spare is counted on, so
/// the shop that made the part is where a worn one belongs and the depot's
/// serviceable stock is untouched by it.
const SPENT_BIN: &str = "bay-ferry-spent-bin";
/// The share of a made part's uses that is left before a station is counted out
/// of it: a quarter, of a thing made with two hundred. A part worked down to that
/// is no longer the station's to keep: it goes home to the shop that made it, on
/// the next walk that is walked that way anyway.
const WEAR_WORN: usize = 4;
/// The channel a word carried by hand is heard by, as `Payload::Heard` numbers
/// them: after the radio, the quay notice, the neighbour and the station's own
/// board. A word is news the island already has a field and an event for; this
/// slice only adds the feet it came on.
const CARRIED_WORD: u8 = 4;

/// Where a part is asked at, where it is wanted and where it is put down: the
/// depot and its own cabinet, one working place and its own shelf, every id read
/// from content. One of these per working place the depot keeps supplied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Run {
    /// The part, as an item ordinal.
    pub(super) part: Id,
    /// The depot room it is asked at.
    pub(super) depot: Id,
    /// The depot's container of serviceable parts, which is the stock that can
    /// be spoken for: the island's first storage container of the depot room, in
    /// content order, and never the bin a spent part is handed into.
    pub(super) cabinet: Id,
    /// The room it is wanted at: a station, a shop, any working place content
    /// writes a shelf and a part-naming duty for.
    pub(super) station: Id,
    /// The container of that room the part is put in.
    pub(super) shelf: Id,
    /// The depot's container for parts that are worked out, which is where a
    /// worn one is handed in on the way back. It is not the cabinet a spare is
    /// counted on.
    pub(super) bin: Id,
}

/// The depot end of a supply run: the part, the room it is asked at, the
/// cabinet its spares are counted on and the bin worked-out ones are handed
/// into. The whole island has one of these, and one part.
struct Depot {
    part: Id,
    depot: Id,
    cabinet: Id,
    bin: Id,
}

impl Sim {
    /// The depot, the part it keeps, the cabinet its spares lie on and the bin
    /// spent ones are handed into - the end of every run that is the same.
    fn supply_depot(&self) -> Option<Depot> {
        let d = &self.s.data;
        let part = d.items.iter().position(|item| item.key == PART)?;
        let depot = d.rooms.iter().position(|room| room.key == DEPOT)?;
        let cabinet = d
            .containers
            .iter()
            .position(|c| c.category == "storage" && c.room == Some(depot))?;
        let bin = d.containers.iter().position(|c| c.key == SPENT_BIN)?;
        Some(Depot {
            part,
            depot,
            cabinet,
            bin,
        })
    }
    /// The light's own run: the cape station, its spare gear shelf, and the
    /// depot the keeper walks to for it. The island's first working place, and
    /// the one every supply walk over the cape is walked for.
    pub(super) fn supply_run(&self) -> Option<Run> {
        let d = &self.s.data;
        let at = self.supply_depot()?;
        let station = d.rooms.iter().position(|room| room.key == STATION_ROOM)?;
        let shelf = d.containers.iter().position(|c| c.key == STATION_SHELF)?;
        let town = d.settlements.iter().position(|t| t.key == STATION)?;
        (d.district(station) == town).then_some(Run {
            part: at.part,
            depot: at.depot,
            cabinet: at.cabinet,
            station,
            shelf,
            bin: at.bin,
        })
    }
    /// A working place the depot keeps supplied, read out of content: the room,
    /// the container its spare is put in, and the depot end every run shares. A
    /// room content has no shelf for is a working place the island asks nothing
    /// of, and a shop is served by the depot of the town it stands in: a place
    /// with no depot of its own is served by the light's rule, on the cape road.
    fn supply_shop(&self, room: &str, box_: &str) -> Option<Run> {
        let d = &self.s.data;
        let at = self.supply_depot()?;
        let station = d.rooms.iter().position(|r| r.key == room)?;
        let shelf = d.containers.iter().position(|c| c.key == box_)?;
        (d.district(station) == d.district(at.depot)).then_some(Run {
            part: at.part,
            depot: at.depot,
            cabinet: at.cabinet,
            station,
            shelf,
            bin: at.bin,
        })
    }
    /// The workshops the depot keeps supplied, in content order: a room content
    /// writes a shelf for, in the town the depot stands in. A room content has no
    /// shelf for is not a workshop, and a shop with no depot of its own is served
    /// by the light's rule, on the cape road.
    pub(super) fn shop_runs(&self) -> Vec<Run> {
        SHOPS
            .iter()
            .filter_map(|(room, box_)| self.supply_shop(*room, *box_))
            .collect()
    }
    /// Every working place the depot keeps supplied, in content order: the light
    /// first, then the shops. The book is written across all of them and a walk
    /// is walked for one of them, so a place with no depot to ask has no run at
    /// all and drops out of the list.
    fn supply_runs(&self) -> Vec<Run> {
        let mut runs: Vec<Run> = self.supply_run().into_iter().collect();
        runs.extend(self.shop_runs());
        runs
    }
    /// The workshop a room is, as its run: the room, the container its spares are
    /// counted on, and the depot end every run shares. A room the depot keeps no
    /// shelf supplied in is not a workshop, and nothing is swapped in it.
    fn shop_at(&self, room: Id) -> Option<Run> {
        self.shop_runs().into_iter().find(|run| run.station == room)
    }
    /// The run one resident's walk belongs to: the working place they are posted
    /// to, which is the place the part is wanted at. A keeper posted nowhere the
    /// depot serves has no walk to walk.
    fn supply_at(&self, i: Id) -> Option<Run> {
        let town = self.s.data.district(self.s.data.people[i].job);
        self.supply_runs()
            .into_iter()
            .find(|run| self.s.data.district(run.station) == town)
    }
    /// How many of a part lie in one of the island's own containers.
    fn stock(&self, container: Id, part: Id) -> usize {
        self.s.container_inventory[container][part].count
    }
    /// The part lying in one of the island's own containers, worked down past
    /// what a station keeps: a quarter or less of the uses it was made with, and
    /// still a thing that can be carried. A whole part is the station's to keep,
    /// and a part with no uses left is no longer a part at all.
    fn worn_part(&self, shelf: Id, part: Id) -> Option<usize> {
        let worn = self.s.container_inventory[shelf][part];
        let made = self.s.data.items[part].uses;
        (worn.count > 0 && worn.uses > 0 && worn.uses * WEAR_WORN <= made).then_some(worn.uses)
    }
    /// Whether one of the island's own containers can take a part right now: it
    /// is furniture standing in a room, the part's own slot on it is empty, and
    /// there is a place left on it. A part is never put on top of a part that is
    /// already lying there. The depot's bin for spent parts is not one of the
    /// island's shelves for a whole part: a spare is never laid among the spent
    /// parts, and only a part that is worked out is ever handed into that bin.
    fn part_fits(&self, container: Id, part: Id) -> bool {
        let box_ = &self.s.data.containers[container];
        box_.category == "storage"
            && box_.room.is_some()
            && box_.key != SPENT_BIN
            && box_.capacity
                > self.s.container_inventory[container]
                    .iter()
                    .map(|slot| slot.count)
                    .sum::<usize>()
            && self.s.container_inventory[container][part].count == 0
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
            .filter(|&k| self.s.data.containers[k].room == Some(room))
            .find(|&k| self.part_fits(k, part))
    }
    /// One part moved out of a holder's keeping into a container of one room.
    /// The move is a single transfer into a slot that is empty on a container
    /// that has room, and the stock is given up only on the minute it lands: the
    /// container it landed in comes back, and `None` means nothing was given up,
    /// so a part the room cannot take stays in the hands or the order that held
    /// it. The stock is the caller's copy until this says otherwise, and `named`
    /// is the container the part was asked for, tried before its neighbours.
    fn give_part_in(&mut self, named: Id, room: Id, part: Id, held: &mut ItemStack) -> Option<Id> {
        if held.count == 0 {
            return None;
        }
        let place = self.part_place(named, room, part)?;
        self.s.container_inventory[place][part] = *held;
        *held = ItemStack::default();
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
        let run = self.supply_at(i)?;
        let (_, line) = self.order_line(&run)?;
        let a = self.get(i);
        let mine = a.order.is_some_and(|carried| {
            carried.to == run.station && carried.part == run.part && carried.lifted == Minute::MAX
        });
        // The walk carries the depot's own spare, or the spare the order is
        // still holding from a walk that was given up on.
        let ready = line.reserved.count > 0 || self.stock(run.cabinet, run.part) > 0;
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
    /// their hands: the walk back is the same plan, walked the other way, and a
    /// worked-down part taken off the station's shelf is carried by the same
    /// hands, back to the depot that made it.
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
    /// The midnight count: a working place whose own shelf is out of a part the
    /// depot has is written into the book, in the name of the keeper who counts
    /// it. One open line per part and place, and a filled line stays in the book
    /// as history: the shelf running out again after a delivery is a fresh ask,
    /// written once the place is truly out and no order stands open.
    pub(super) fn write_orders(&mut self) {
        for run in self.supply_runs() {
            self.write_order(run);
        }
    }
    /// The one ask a midnight count writes for one working place: nothing is
    /// asked by a place that has a spare of its own, and nothing is asked twice
    /// while a line stands open.
    fn write_order(&mut self, run: Run) {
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
        // The cabinet gives its spare up the minute the keeper commits - unless
        // the order is already holding one from a walk that was given up on, in
        // which case there is nothing here to take and the keeper sets out with
        // what the order keeps.
        if self.s.orders[k].reserved.count == 0 {
            let stock = std::mem::take(&mut self.s.container_inventory[run.cabinet][run.part]);
            self.s.orders[k].reserved = stock;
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
            home: false,
            // Nothing has been seen at the station yet: the walk is only spoken
            // for, and a report is written at the station, not at the depot.
            report: Seen::default(),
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
    /// The order one resident's walk is for, as the book's line and its id: the
    /// line that sent them out, whether they are walking a part over the cape to
    /// the station that asked for it or carrying its worked-down twin home.
    fn order_of(&self, i: Id) -> Option<(u64, Order)> {
        let carried = self.get(i).order?;
        self.assigned_order(i, &carried)
    }
    /// The book's line a part record belongs to, read from the record itself:
    /// the line that names this resident as its carrier and names the same part -
    /// the open line a walk out is walking, or the filled line a worked-down part
    /// is walking home. It is read from the record, not from the resident's own
    /// keeping, so it still answers on the minute that keeping is cleared - a walk
    /// given up on cannot release what it can no longer name.
    fn assigned_order(&self, i: Id, carried: &CarriedPart) -> Option<(u64, Order)> {
        self.s
            .orders
            .iter()
            .enumerate()
            .find(|(_, line)| {
                let mine = line.carrier == Some(i) && line.part == carried.part;
                if carried.home {
                    mine && line.depot == carried.to && line.filled.is_some()
                } else {
                    mine && line.station == carried.to && line.filled.is_none()
                }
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
        // A word the depot's room leaves with the hands walking out of it rides
        // the walk on their own feet, named for one keeper at the far end of it.
        self.speak_word(i, carried.to);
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

    /// The part put on the station's own shelf, once. The room it is put down
    /// in is read from the order itself, as a delivered load reads its own: the
    /// walk is finished before the keeper is written into their new room. The
    /// part is only given up on the minute a container of that room can take it,
    /// and a shelf that is out of room leaves the part in the hands that carried
    /// it: a lamp is never put on top of the lamp that is already lying there.
    /// The order is closed the minute it is filled and stays in the book closed:
    /// what the depot gave up is not made back on its own shelf. And the
    /// station's worked-down part goes back the way the fresh one came, in the
    /// same hands, on the same walk walked the other way.
    pub(super) fn fill_order(&mut self, i: Id) {
        let Some(carried) = self.get(i).order.filter(|line| line.lifted < Minute::MAX) else {
            return;
        };
        // A part walked the other way is handed into the depot's own bin for
        // spent parts, on the minute the hands that carried it walk in.
        if carried.home {
            self.hand_in(i, carried);
            return;
        }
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
        let mut held = line.reserved;
        // A station keeps its part until a replacement walks in, and the same
        // hands carry the worked-down one back over the cape. It comes off the
        // shelf the minute the fresh one is put on it: one part for one part, in
        // one minute, and the station's own shelf is never left without a lamp.
        let taken = if at_home && self.worn_part(carried.shelf, carried.part).is_some() {
            std::mem::take(&mut self.s.container_inventory[carried.shelf][carried.part])
        } else {
            ItemStack::default()
        };
        let landed = self.give_part_in(named, place, carried.part, &mut held);
        self.s.orders[k].reserved = held;
        let Some(box_) = landed else {
            // The part has nowhere to be put down: the keeper who lifted it is
            // still the one carrying it, the order is still open and still
            // theirs, and the order keeps its share of the accounting. Nothing
            // was swapped, so a part taken off the shelf goes back on it.
            if taken.count > 0 {
                self.s.container_inventory[carried.shelf][carried.part] = taken;
            }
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
        self.s.stats.supplied += 1;
        let (stock, shelf) = (
            self.s.container_inventory[box_][carried.part].count,
            self.s.data.containers[box_].name.clone(),
        );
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
        // The order is nobody's errand once it is filled - unless the same hands
        // have the station's worked-down part in them, and the walk the island
        // already walks back over the cape is the one that carries it home.
        if taken.count == 0 {
            self.s.orders[k].carrier = None;
            self.edit(i).order = None;
        } else {
            self.walk_worn_home(i, order, carried, taken, self.s.clock.now);
        }
        // And the word the depot's room left with those hands is told here, in the
        // room the carrier walked into, to the one keeper it is named for - and to
        // nobody else standing in it.
        self.carry_word(i, carried.to);
    }
    /// The station's worked-down part taken up by the hands that brought its
    /// replacement: it is written into the keeper's own keeping, the filled order
    /// keeps its carrier for the walk back, and the record reads the other way
    /// round - the station's room is where it was taken up, the depot's is where
    /// it is for, and the depot container it is for is the bin spent parts go in.
    /// Nothing is asked for it, no second walk is walked for it, and a station
    /// whose shelf holds a whole part sends nothing home.
    fn walk_worn_home(
        &mut self,
        i: Id,
        order: u64,
        carried: CarriedPart,
        worn: ItemStack,
        now: Minute,
    ) {
        let Some(depot) = self.supply_depot() else {
            return;
        };
        let (bin, k) = (depot.bin, (order - 1) as usize);
        let (part, at, to) = (
            self.s.data.items[carried.part].name.clone(),
            self.s.data.rooms[carried.to].name.clone(),
            self.s.data.rooms[carried.from].name.clone(),
        );
        let (made, uses) = (self.s.data.items[carried.part].uses, worn.uses);
        // The look the keeper's own shift took at this very part, on this very
        // station's shelf, is taken up with the worn lamp and walks home in the
        // keeper's own keeping. Nothing is composed for the walk: a keeper who
        // never looked at the lamp has no report to carry.
        let report = self.keeper_observation(i, carried.part, carried.shelf);
        self.edit(i).inventory[carried.part] = worn;
        self.edit(i).order = Some(CarriedPart {
            part: carried.part,
            cabinet: bin,
            from: carried.to,
            to: carried.from,
            shelf: carried.shelf,
            request: carried.request,
            lifted: now,
            home: true,
            report,
        });
        self.s.orders[k].carrier = Some(i);
        self.log(
            i,
            "supply",
            "carry",
            None,
            format!(
                "{part}: worn to {uses} of {made} uses, taken up at the {at} for the {to}{}",
                if report.id > 0 {
                    ", the keeper's own look at it in hand"
                } else {
                    ""
                }
            ),
            Payload::Supply {
                order,
                part: carried.part,
                from: carried.to,
                to: carried.from,
                stage: Supply::Lifted,
            },
            vec![carried.request],
        );
    }
    /// The worked-down part handed into the depot's own bin for spent parts, in
    /// the minute the carrier walks in: it leaves their hands for a bin that is
    /// not the cabinet a spare is counted on, so the depot's serviceable stock is
    /// left exactly as it stood. A depot with no room on its bin keeps the part in
    /// the hands that carried it, and the island says so.
    ///
    /// The same minute the keeper walks in is the minute the report the walk
    /// carried is told: the look the keeper took at the station's own lamp is
    /// heard by whoever stands at the depot, and by nobody anywhere on the road.
    /// A depot with nobody standing in it is told nothing.
    fn hand_in(&mut self, i: Id, carried: CarriedPart) {
        let Some((order, _)) = self.order_of(i) else {
            return;
        };
        let k = (order - 1) as usize;
        // The keeper who walked in out of the cape carries the station's look in
        // their keeping as surely as the lamp in their hands, and it is told
        // here, on the minute they stand at the depot. A report the depot takes
        // in is off the keeper's hands with the lamp off them, so a walk that
        // finds the bin full, or the depot empty of lamp, has still told it.
        let told = self.told_at_depot(i, carried.report, carried.to, carried.shelf, carried.part);
        if told {
            self.edit(i).order = None;
        }
        let bin = carried.cabinet;
        let (box_, part, from, to) = (
            self.s.data.containers[bin].name.clone(),
            self.s.data.items[carried.part].name.clone(),
            self.s.data.rooms[carried.from].name.clone(),
            self.s.data.rooms[carried.to].name.clone(),
        );
        let worn = self.get(i).inventory[carried.part];
        let uses = worn.uses;
        if worn.count == 0 {
            // Nothing is in the hands to hand in: the walk is over all the same.
            self.edit(i).order = None;
            self.s.orders[k].carrier = None;
            return;
        }
        // Only the bin spent parts belong in, and only that bin: the cabinet the
        // island's spares are counted on is not a place a worked-out part is hung,
        // and a bin that is full leaves the part in the hands that carried it.
        let free = {
            let spent = &self.s.data.containers[bin];
            spent.category == "storage"
                && spent.key == SPENT_BIN
                && spent.room == Some(carried.to)
                && spent.capacity
                    > self.s.container_inventory[bin]
                        .iter()
                        .map(|slot| slot.count)
                        .sum::<usize>()
                && self.s.container_inventory[bin][carried.part].count == 0
        };
        if !free {
            self.log(
                i,
                "supply",
                "defer",
                None,
                format!("{part}: the {to} has no room on its {box_}, the keeper keeps it"),
                Payload::Supply {
                    order,
                    part: carried.part,
                    from: carried.from,
                    to: carried.to,
                    stage: Supply::Deferred,
                },
                vec![carried.request],
            );
            // A report the depot has taken in is off the keeper's hands, even
            // when the bin has no room for the lamp it rode in with.
            if told {
                self.edit(i).order = None;
            }
            return;
        }
        self.s.container_inventory[bin][carried.part] = worn;
        self.edit(i).inventory[carried.part] = ItemStack::default();
        self.edit(i).order = None;
        self.s.orders[k].carrier = None;
        self.s.stats.returned += 1;
        self.log(
            i,
            "supply",
            "returned",
            None,
            format!("{part}: worked down to {uses} uses, handed in at the {to} on the {box_}"),
            Payload::Supply {
                order,
                part: carried.part,
                from: carried.from,
                to: carried.to,
                stage: Supply::Returned,
            },
            vec![carried.request],
        );
    }
    /// The swap a workshop answers on the minute a resident walks into it: the
    /// worked-out core in their hands is hung on the shop's own cabinet, and the
    /// whole spare that hung there goes into those hands. Both parts are the ones
    /// that were in the room, each with the wear it came with; nothing is made for
    /// the swap and nothing is paid for it. The shop's spare is given up first, so
    /// the core has the slot it left to hang on in the same minute, and a cabinet
    /// with no slot free for the core gets its spare back on that very minute.
    pub(super) fn swap_worn_for_spare(&mut self, i: Id, room: Id) -> bool {
        let Some(run) = self.shop_at(room) else {
            return false;
        };
        let (made, spare, core, cause) = (
            self.s.data.items[run.part].uses,
            self.s.container_inventory[run.shelf][run.part],
            self.get(i).inventory[run.part],
            self.get(i).cause,
        );
        // A core is a core by the wear on it and a shop's spare is a spare by the
        // wear it has left, both read off the parts themselves: a shop that is down
        // to a core of its own has nothing to swap, and a whole part carried in is
        // the resident's own to keep.
        if core.count == 0
            || core.uses == 0
            || core.uses * WEAR_WORN > made
            || spare.count == 0
            || self.worn_part(run.shelf, run.part).is_some()
        {
            return false;
        }
        // One part for one part, in the one minute the hands carrying the core walk
        // in, each moved by the transfer every part is moved by.
        self.s.container_inventory[run.shelf][run.part] = ItemStack::default();
        self.edit(i).inventory[run.part] = ItemStack::default();
        let mut worn = core;
        let Some(box_) = self.give_part_in(run.shelf, run.station, run.part, &mut worn) else {
            // Nowhere to hang the core: the shop has its spare back on the minute it
            // gave it up, and the resident walks on with the core in their hands.
            self.s.container_inventory[run.shelf][run.part] = spare;
            self.edit(i).inventory[run.part] = core;
            return false;
        };
        self.edit(i).inventory[run.part] = spare;
        self.s.stats.swapped += 1;
        let (part, keeper, box_) = (
            self.s.data.items[run.part].name.clone(),
            self.s.data.people[i].name.clone(),
            self.s.data.containers[box_].name.clone(),
        );
        self.log(
            i,
            "supply",
            "swap",
            None,
            format!(
                "{part}: a core worn to {} of {made} uses hung on the {box_}, a whole one of {} uses carried out by {keeper}",
                core.uses, spare.uses
            ),
            Payload::Supply {
                order: 0,
                part: run.part,
                from: run.station,
                to: run.station,
                stage: Supply::Swapped,
            },
            vec![cause],
        );
        true
    }
    /// The look the keeper's own shift wrote at the station's own shelf, for the
    /// very part this walk is for: the keeper's own `work/seen` telling, copied
    /// into the keeper's keeping to be carried home. An empty report is no look: a
    /// keeper who never looked at the lamp has nothing to tell, and the island
    /// invents none for the sake of a walk.
    fn keeper_observation(&self, i: Id, part: Id, shelf: Id) -> Seen {
        match self
            .s
            .events
            .iter()
            .rev()
            .find(|e| {
                e.actor == i
                    && e.system == "work"
                    && e.kind == "seen"
                    && matches!(e.payload, Payload::Seen { part: seen, container, .. } if seen == part && container == shelf)
            })
            .map(|e| (e.id, e.payload.clone()))
        {
            Some((
                id,
                Payload::Seen {
                    duty,
                    room,
                    uses,
                    made,
                    ..
                },
            )) => Seen {
                id,
                duty,
                room,
                uses,
                made,
            },
            _ => Seen::default(),
        }
    }
    /// The report the walk carried over the cape, told on the minute the hands
    /// that carried it stand at the depot: the one resident the island finds
    /// standing in that room learns the look the keeper actually took, by its own
    /// event id and from the keeper who took it. Nobody is told on the road and
    /// nobody is told before the keeper is standing there; a depot with nobody in
    /// it is told nothing, and the report stays in the keeper's keeping for the
    /// next time. It tells no more than the keeper saw, and decides nothing: no
    /// order, walk, mending or hour of work follows from it.
    fn told_at_depot(&mut self, i: Id, report: Seen, at: Id, shelf: Id, part: Id) -> bool {
        if report.id == 0 {
            return false;
        }
        let Some(told) = (0..self.s.data.people.len()).find(|&k| {
            k != i && self.s.data.people[k].machine.is_none() && self.occupants(at).contains(&k)
        }) else {
            return false;
        };
        // The report is told as the keeper wrote it: the wear, the shelf and the
        // room are the ones the keeper's own shift read them off, carried in the
        // keeper's keeping, and nothing is made up for the telling.
        let (name, seen_at, box_, at_name, keeper) = (
            self.s.data.items[part].name.clone(),
            self.s.data.rooms[report.room].name.clone(),
            self.s.data.containers[shelf].name.clone(),
            self.s.data.rooms[at].name.clone(),
            self.s.data.people[i].name.clone(),
        );
        let detail = format!(
            "{} at the {seen_at} on the {box_}: {} of {} uses left, told at the {at_name} by keeper {keeper}",
            name, report.uses, report.made
        );
        let heard = self.log(
            told,
            "work",
            "seen",
            Some(i),
            detail.clone(),
            Payload::Seen {
                duty: report.duty,
                part,
                room: report.room,
                container: shelf,
                uses: report.uses,
                made: report.made,
            },
            vec![report.id],
        );
        self.edit(told).cause = report.id;
        self.remember(told, heard, detail);
        true
    }
    /// The word one resident leaves with the hands that are walking out of the
    /// depot's room: it is named for the one keeper who keeps the very shelf this
    /// walk is for, and it carries no more than the news the speaker holds - the
    /// weather they have actually heard. It is given in charge on the minute the
    /// carrier stands in that room with the part in hand, and only by a resident
    /// standing in it: nothing is spoken to an empty room, no word is composed for
    /// a walk, and no word is spoken by lips that do not have the news. Nothing is
    /// posted, no box receives it and no route is worked out for it: it rides on a
    /// resident's feet, along the road this walk was written for, or it goes
    /// nowhere at all.
    fn speak_word(&mut self, i: Id, to: Id) {
        let (issued, room) = (self.bulletin_issued(), self.get(i).room);
        if issued == 0 {
            return;
        }
        let Some(from) = (0..self.s.data.people.len()).find(|&k| {
            k != i
                && self.s.data.people[k].machine.is_none()
                && self.occupants(room).contains(&k)
                && self.get(k).heard >= issued
        }) else {
            return;
        };
        // The word is named for somebody, and named by their own id: the keeper
        // who keeps the shelf this walk is for, the one the island's own book
        // already asks for the part. It is not left for whoever stands nearest.
        let posted = |room: Id| {
            self.s
                .data
                .people
                .iter()
                .find(|p| p.machine.is_none() && p.job == room)
        };
        let town = self.s.data.district(to);
        let Some(for_whom) = posted(to)
            .or_else(|| {
                self.s
                    .data
                    .people
                    .iter()
                    .find(|p| p.machine.is_none() && self.s.data.district(p.job) == town)
            })
            .map(|p| p.id)
        else {
            return;
        };
        let (speaker, keeper, carrier, at) = (
            self.s.data.people[from].name.clone(),
            self.s.data.people[for_whom].name.clone(),
            self.s.data.people[i].name.clone(),
            self.s.data.rooms[room].name.clone(),
        );
        let said = self.log(
            from,
            "word",
            "spoke",
            Some(i),
            format!("{speaker} leaves the day's weather with {carrier} for {keeper} at the {at}"),
            Payload::Word {
                from,
                to: for_whom,
                room,
                issued,
            },
            vec![],
        );
        self.edit(i).word = Some(Word {
            from,
            to: for_whom,
            room,
            issued,
            said,
        });
    }
    /// The word told, on the minute the hands that carried it walk into the room
    /// its addressee is standing in, and to that one addressee: they hear the
    /// weather as the speaker had it, by the island's own field and its own
    /// channel, and remember who it came from and whose feet brought it. Nobody
    /// else in that room hears it, nobody on the road hears it, and a word whose
    /// addressee is not standing there is not told at all - it stays in the
    /// carrier's keeping for the next time those two are in one room. It changes
    /// nothing the walk is for: no order, shelf, part, hour or plan moves by it.
    fn carry_word(&mut self, i: Id, at: Id) {
        let Some(carried) = self.get(i).word else {
            return;
        };
        if carried.to >= self.s.data.people.len() || !self.occupants(at).contains(&carried.to) {
            return;
        }
        if self.get(carried.to).heard >= carried.issued {
            // The word is no news where the news is already pinned up, and the
            // speaker had it off a notice too: it is given up, and said to nobody.
            self.edit(i).word = None;
            return;
        }
        let (keeper, speaker, carrier, from) = (
            self.s.data.people[carried.to].name.clone(),
            self.s.data.people[carried.from].name.clone(),
            self.s.data.people[i].name.clone(),
            self.s.data.rooms[carried.room].name.clone(),
        );
        let detail = format!(
            "the day's weather told to {keeper} as {speaker} gave it, carried from the {from} by {carrier}"
        );
        // It is heard as news is always heard here: by the ears it is spoken to,
        // and by nobody else.
        self.hear_bulletin(carried.to, CARRIED_WORD);
        let heard = self.log(
            carried.to,
            "word",
            "carried",
            Some(i),
            detail.clone(),
            Payload::Word {
                from: carried.from,
                to: carried.to,
                room: at,
                issued: carried.issued,
            },
            vec![carried.said],
        );
        self.edit(carried.to).cause = carried.said;
        self.remember(carried.to, heard, detail);
        self.edit(i).word = None;
        self.s.stats.words += 1;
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
        if line.reserved.count == 0 {
            return;
        }
        let (part, at, to) = (
            self.s.data.items[carried.part].name.clone(),
            self.s.data.rooms[carried.from].name.clone(),
            self.s.data.rooms[carried.to].name.clone(),
        );
        let mut held = line.reserved;
        let back = self.give_part_in(carried.cabinet, carried.from, carried.part, &mut held);
        self.s.orders[k].reserved = held;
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
    /// The shift that is spent on a part: a duty that names the part it cannot
    /// be done without, done at the place that names it, at the shelf that place
    /// keeps its spare on. A station is a settlement, not a room: the tower's
    /// lamp shift is kept by the station's own store shelf, as the shop's bench
    /// shift is kept by the shop's own cabinet.
    fn duty_need(&self, i: Id, room: Id) -> Option<(Id, Id)> {
        let duty = self.s.data.duties[*self.get(i).duty.as_ref()?].clone();
        (duty.room == room).then(|| {
            let here = self.s.data.district(duty.room);
            self.supply_runs()
                .into_iter()
                .find(|run| {
                    self.s.data.district(run.station) == here && duty.needs == Some(run.part)
                })
                .map(|run| (run.part, run.shelf))
        })?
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
    /// The look the keeper takes at the part on the shift that is spent on it:
    /// the condition the station's own part is actually in, read off the shelf it
    /// lies on and told as it stands. Nothing is decided by the telling: the
    /// shift wears the part the same one use it always wore, a station out of the
    /// part has its own tell (`work/dark`), and the order book is written by the
    /// midnight count, not by an opinion about a lamp.
    pub(super) fn inspect_duty_part(&mut self, i: Id, room: Id) {
        let Some((part, shelf)) = self.duty_need(i, room) else {
            return;
        };
        let Some(duty) = self.get(i).duty else {
            return;
        };
        let lamp = self.s.container_inventory[shelf][part];
        if lamp.count == 0 {
            // Nothing lying there to look at: the shift is told as `work/dark`.
            return;
        }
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
            format!(
                "{name} at the {at} on the {box_}: {} of {made} uses left",
                lamp.uses
            ),
            Payload::Seen {
                duty,
                part,
                room,
                container: shelf,
                uses: lamp.uses,
                made,
            },
            vec![],
        );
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
            order.reserved.count, 0,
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
        assert_eq!(sim.s.container_inventory[run.shelf][run.part].count, 0);
        assert_eq!(sim.s.container_inventory[run.cabinet][run.part].count, 1);
        sim.write_orders();
        let keeper = sim
            .station_keeper(&run)
            .expect("a keeper posted to the light");
        assert!(
            sim.reserve_for_order(keeper),
            "the keeper is offered the walk"
        );
        assert_eq!(
            sim.s.container_inventory[run.cabinet][run.part].count, 0,
            "the depot has given its lamp up"
        );
        assert_eq!(sim.s.orders[0].carrier, Some(keeper));
        assert_eq!(sim.s.orders[0].reserved.count, 1);
        (sim, run, keeper)
    }
    /// The lamp lying in one of the island's own holders, as keeper and wear, so
    /// a part that was written over rather than transferred can be seen.
    fn lamp(sim: &Sim, box_: Id, part: Id) -> (usize, usize) {
        let slot = sim.s.container_inventory[box_][part];
        (slot.count, slot.uses)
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
        let wears = sim.s.data.items[run.part].uses;
        assert_eq!(lamp(&sim, run.cabinet, run.part), (0, 0));
        // The keeper is turned aside on the way: the walk to the depot is no
        // longer the plan, which is exactly what interrupts a reservation.
        let here = sim.get(keeper).room;
        sim.run_plan(
            keeper,
            Plan {
                packed: None,
                errand: None,
                act: Rest,
                to: here,
                peer: None,
                score: 1,
            },
        );
        sim.check();
        assert_eq!(
            lamp(&sim, run.cabinet, run.part),
            (1, wears),
            "the depot has its own lamp back, whole"
        );
        assert_eq!(
            sim.s.orders[0].reserved,
            ItemStack::default(),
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

    /// The same walk given up on at a depot that has made another lamp in the
    /// meantime. The cabinet's own slot is occupied then, and a lamp is never
    /// hung on top of the lamp that hangs there: the order keeps what it was
    /// given, so the part is accounted for and the next walk can carry it.
    #[test]
    fn a_depot_with_no_room_for_it_keeps_the_lamp_in_the_order() {
        let (mut sim, run, keeper) = a_keeper_with_a_spoken_for_lamp();
        let wears = sim.s.data.items[run.part].uses;
        sim.s.container_inventory[run.cabinet][run.part] =
            ItemStack::one(&sim.s.data.items[run.part]);
        sim.drop_order(keeper);
        sim.check();
        assert_eq!(
            lamp(&sim, run.cabinet, run.part),
            (1, wears),
            "the depot's own lamp is not written over"
        );
        let kept = sim.s.orders[0].reserved;
        assert_eq!(
            (kept.count, kept.uses),
            (1, wears),
            "the order keeps the lamp it was given"
        );
        assert_eq!(
            sim.s.orders[0].carrier, None,
            "the order is nobody's errand"
        );
        assert_eq!(
            sim.get(keeper).order,
            None,
            "the keeper is free of the walk"
        );
        assert!(
            sim.order_offer(keeper).is_some(),
            "the next walk carries what the order is holding"
        );
        assert_eq!(
            supply_told(&sim),
            vec!["ask", "reserve", "defer"],
            "the giving-back is told, and told as a kept lamp"
        );
        assert!(
            sim.s
                .events
                .iter()
                .filter(|e| e.system == "supply" && e.kind == "defer")
                .next()
                .is_some_and(|e| e.detail.contains("the order keeps it")),
            "the teller names where the lamp went"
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
        let wears = sim.s.data.items[run.part].uses;
        stand_in(&mut sim, keeper, run.depot);
        sim.lift_order(keeper);
        assert!(
            sim.get(keeper)
                .order
                .is_some_and(|line| line.lifted < Minute::MAX),
            "the lamp is in the keeper's hands"
        );
        assert_eq!(
            sim.s.orders[0].reserved.count, 1,
            "and walked in the order's keeping"
        );
        // The lamp the station found for itself is a whole one: the station's to
        // keep, and not one for the keeper to carry home.
        sim.s.container_inventory[run.shelf][run.part] = ItemStack {
            count: 1,
            uses: wears - 10,
        };
        // The walk is walked, not teleported: every leg is timed, the keeper is
        // travelling the whole way, and on the minute they stand in the station
        // they are still scheduled - the lamp that cannot be put down must not
        // cost them the rest of their day.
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
            (1, wears - 10),
            "the station's own lamp is not written over"
        );
        let held = sim.s.orders[0].reserved;
        assert_eq!(
            (held.count, held.uses),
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

        // Once the station's own lamp wears out, the keeper can put down the
        // one they have been carrying. The original order is the one that closes.
        sim.s.container_inventory[run.shelf][run.part] = ItemStack::default();
        sim.edit(keeper).plan = Some(Plan {
            packed: None,
            errand: None,
            act: Act::Supply,
            to: run.station,
            peer: None,
            score: 1,
        });
        sim.advance(sim.get(keeper).end);
        sim.check();
        assert_eq!(sim.s.orders.len(), 1, "one ask, one line");
        assert!(
            sim.s.orders[0].filled.is_some(),
            "the order that opened is the one that closes"
        );
        assert_eq!(
            sim.s.orders[0].reserved,
            ItemStack::default(),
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
                sim.s.container_inventory[run.shelf][run.part] = ItemStack::default();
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

    /// The same walk walked back with the lamp it came for. A station keeps its
    /// part until a replacement comes over the cape, and the hands that bring the
    /// fresh one take the worked-down one off its shelf and hand it into the
    /// depot's own bin for spent parts - the depot's serviceable stock is left
    /// exactly as it stood, because a lamp worked out is not a spare.
    #[test]
    fn the_worn_lamp_walks_home_with_the_keeper_that_brought_the_new_one() {
        let (mut sim, run, keeper) = a_keeper_with_a_spoken_for_lamp();
        let made = sim.s.data.items[run.part].uses;
        let worn = made / WEAR_WORN;
        assert!(
            worn * WEAR_WORN <= made,
            "the lamp the station is out of is a worked-down one"
        );
        // The light's own shelf holds the lamp its own shifts have worked down;
        // the bay's cabinet has given its one lamp up to this very walk, and its
        // bin for spent parts has never held one.
        sim.s.container_inventory[run.shelf][run.part] = ItemStack {
            count: 1,
            uses: worn,
        };
        assert_eq!(
            lamp(&sim, run.bin, run.part),
            (0, 0),
            "the depot's bin starts empty"
        );
        // Every lamp the island owns: at the depot, at the station, in the depot's
        // bin for spent parts, in the order's keeping and in a keeper's hands.
        // What the island has before the walk is what it has after it.
        let lamps = |sim: &Sim| {
            sim.s.container_inventory[run.cabinet][run.part].count
                + sim.s.container_inventory[run.shelf][run.part].count
                + sim.s.container_inventory[run.bin][run.part].count
                + sim.s.orders[0].reserved.count
                + sim.get(keeper).inventory[run.part].count
        };
        let asked_for = lamps(&sim);
        assert_eq!(
            sim.stock(run.cabinet, run.part),
            0,
            "the depot has given its one lamp to this walk"
        );
        // The walk out, walked as the island walks it: lifted at the depot,
        // carried over the cape, put on the station's own shelf.
        stand_in(&mut sim, keeper, run.depot);
        sim.lift_order(keeper);
        stand_in(&mut sim, keeper, run.station);
        sim.fill_order(keeper);
        sim.check();
        assert_eq!(
            lamp(&sim, run.shelf, run.part),
            (1, made),
            "the station keeps the fresh lamp, whole"
        );
        assert_eq!(
            sim.get(keeper).inventory[run.part],
            ItemStack {
                count: 1,
                uses: worn
            },
            "the worked-down lamp is in the hands that brought the new one"
        );
        assert_eq!(
            lamp(&sim, run.bin, run.part),
            (0, 0),
            "nothing is handed in on the way out"
        );
        assert_eq!(
            sim.carry_home(keeper),
            Some(run.depot),
            "the way home is the same plan, walked the other way"
        );
        // And the keeper walks it, part in hand, on the walk the island already
        // offers them for the way back.
        sim.run_plan(
            keeper,
            Plan {
                packed: None,
                errand: None,
                act: Act::Supply,
                to: run.depot,
                peer: None,
                score: 1,
            },
        );
        // The way home is walked as the island walks it: leg by leg, on the same
        // plan, on the keeper's own clock, until the depot's bin has the lamp.
        let by = sim.s.clock.now + 1440;
        while sim.s.stats.returned == 0 && sim.s.clock.now < by {
            sim.advance(sim.s.clock.now + 1);
        }
        sim.check();
        assert_eq!(
            sim.s.stats.returned,
            1,
            "the keeper walks the worn lamp in to the depot: {:?}",
            supply_told(&sim)
        );
        sim.check();
        // What the island told, in the order it told it: asked, spoken for,
        // lifted, put down, taken up again, and handed in at the shop that made
        // the lamp - one part out, one part home, and no walk walked for either.
        assert_eq!(
            supply_told(&sim),
            vec!["ask", "reserve", "carry", "deliver", "carry", "returned"],
            "one part, one way home, on the walk the island already walks"
        );
        let told = sim
            .s
            .events
            .iter()
            .find(|e| e.system == "supply" && e.kind == "returned")
            .expect("the island told of the hand in");
        assert_eq!(
            sim.get(keeper).room,
            run.depot,
            "handed in on the minute the keeper walks in at the depot"
        );
        assert!(
            matches!(
                told.payload,
                Payload::Supply {
                    stage: Supply::Returned,
                    from,
                    to,
                    ..
                } if from == run.station && to == run.depot
            ),
            "the station's own room walked to the depot's own room"
        );
        // The consequence, read where it lands: the depot's bin holds the
        // station's lamp, wear and all, and the depot's serviceable stock is not
        // one lamp the richer for the walk back.
        assert_eq!(
            lamp(&sim, run.bin, run.part),
            (1, worn),
            "the depot's bin holds the worked-down lamp, wear and all"
        );
        assert_eq!(
            (sim.stock(run.cabinet, run.part), lamps(&sim)),
            (0, asked_for),
            "a worked-out lamp is not a spare: the depot's serviceable stock is as it stood, and no lamp is lost on the road"
        );
        assert_eq!(
            sim.get(keeper).inventory[run.part],
            ItemStack::default(),
            "the lamp is out of the carrier's hands"
        );
        assert!(
            sim.get(keeper).order.is_none(),
            "and the keeper carries nothing on from it"
        );
        assert_eq!(
            sim.s.orders[0].carrier, None,
            "the order is nobody's errand once it is handed in"
        );
        assert!(
            sim.s.orders[0].filled.is_some(),
            "the walk out stays filled: {:?}",
            sim.s.orders[0]
        );
        assert_eq!(
            sim.s.stats.returned, 1,
            "one part, one way home, counted once"
        );
        assert_eq!(
            sim.s.stats.supplied, 1,
            "and the walk out is the walk it rode on"
        );
        // The spent lamp in the depot's bin is not a spare the light is served by
        // and not a shelf the midnight count reads as fed: the station has its
        // fresh lamp, so the book is left as it stands.
        sim.write_orders();
        assert_eq!(
            sim.s.orders.len(),
            1,
            "one ask, one way home, one line in the book: {:?}",
            sim.s.orders
        );
        println!(
            "  worn lamp: {worn} of {made} uses, carried from the {} to the {} by keeper {keeper}: bin {}, cabinet {}, shelf {}",
            sim.s.data.rooms[run.station].key,
            sim.s.data.rooms[run.depot].key,
            lamp(&sim, run.bin, run.part).0,
            lamp(&sim, run.cabinet, run.part).0,
            lamp(&sim, run.shelf, run.part).0,
        );
    }

    /// The one look a station's own part gets: the shift spent on the duty that
    /// part is named for is spent with it in front of the keeper, and what the
    /// island records is the condition that part is actually in on its own shelf
    /// - a number read off the shelf, not a number written into a rule. The look
    /// asks for nothing, moves nothing and mends nothing.
    #[test]
    fn the_lamp_the_keeper_looks_at_is_the_one_on_the_station_shelf() {
        let mut sim = Sim::new(42, VILLAGE);
        let run = sim.supply_run().expect("the authored depot and shelf");
        let made = sim.s.data.items[run.part].uses;
        // The station's own lamp, worked down by its own shifts to three quarters
        // of the uses it was made with. The look has to tell *that*: a condition
        // written from a rule instead of read off the shelf cannot.
        let worn = made - made / 4;
        sim.s.container_inventory[run.shelf][run.part] = ItemStack {
            count: 1,
            uses: worn,
        };
        // Tower, keeper and duty are all content's own: nothing here is authored
        // new for the sake of looking at a lamp.
        let tower = sim
            .s
            .data
            .rooms
            .iter()
            .position(|r| r.key == "light-tower")
            .expect("the authored tower");
        let lamp_duty = (0..sim.s.data.duties.len())
            .find(|&k| sim.s.data.duties[k].key == "light-tower-lamp")
            .expect("the authored lamp duty");
        assert_eq!(
            sim.s.data.duties[lamp_duty].needs,
            Some(run.part),
            "the duty is already the one the lamp is named for"
        );
        let keeper = sim
            .s
            .data
            .people
            .iter()
            .find(|p| p.job == tower)
            .expect("a keeper posted to the tower")
            .id;
        // The minute of a working day the island puts that keeper on that duty:
        // the pick is the island's own seeded one, so the day is walked until it
        // lands there, and the shift is worked from that minute.
        let mut at = 0;
        for minute in (7 * 60..16 * 60).step_by(5) {
            sim.s.clock.now = minute;
            if sim.pick_duty(keeper, tower) == Some(lamp_duty) {
                at = minute;
                break;
            }
        }
        assert!(at > 0, "the lamp duty is never offered to keeper {keeper}");
        sim.s.clock.now = at;
        stand_in(&mut sim, keeper, tower);
        sim.run_plan(
            keeper,
            Plan {
                packed: None,
                errand: None,
                act: Act::Work,
                to: tower,
                peer: None,
                score: 1,
            },
        );
        assert_eq!(
            sim.get(keeper).duty,
            Some(lamp_duty),
            "the shift is spent on the duty the lamp is named for"
        );
        let end = sim.get(keeper).end;
        sim.advance(end + 1);
        sim.check();
        // What the island told of the look, and told once: by the keeper who
        // worked, at the tower, on the minute the shift ended.
        let told: Vec<_> = sim
            .s
            .events
            .iter()
            .filter(|e| e.system == "work" && e.kind == "seen")
            .collect();
        assert_eq!(told.len(), 1, "one shift, one look: {told:?}");
        let seen = told[0];
        println!("  keeper {keeper}, m{at}: {}", seen.detail);
        assert_eq!(seen.actor, keeper, "told by the hands that looked");
        assert_eq!(seen.room, tower, "told where the shift was spent");
        assert_eq!(seen.time, end, "told on the minute the shift ended");
        let Payload::Seen {
            duty,
            part,
            room,
            container,
            uses,
            made: told_of,
        } = seen.payload.clone()
        else {
            panic!("the look is told as its own typed event: {seen:?}");
        };
        assert_eq!(
            (duty, part, room, container),
            (lamp_duty, run.part, tower, run.shelf),
            "the tower's keeper, on the tower's own duty, at the shelf the lamp lies on"
        );
        assert_eq!(
            (uses, told_of),
            (worn, made),
            "the condition told is the condition the lamp is in, read off its own shelf"
        );
        assert!(
            seen.detail.contains(&format!("{worn} of {made} uses")),
            "the telling says what was seen: {}",
            seen.detail
        );
        // And the look left the station as it found it: the shift wore the lamp
        // by the one use a shift has always worn it by, and no order, walk,
        // return or mending follows from having looked.
        assert_eq!(
            lamp(&sim, run.shelf, run.part),
            (1, worn - 1),
            "the shift spent its one use on the lamp, as it always did"
        );
        assert!(
            sim.s.orders.is_empty(),
            "a look at a worn lamp writes no order: {:?}",
            sim.s.orders
        );
        assert_eq!(sim.s.stats.supplied, 0, "nothing is walked over for it");
        assert_eq!(sim.s.stats.returned, 0, "and nothing is walked home");
    }

    /// The report the walk carries, told the minute the keeper walks in. The look
    /// the keeper's own shift took at the station's lamp travels over the cape in
    /// the keeper's keeping and is heard by one Lantern Bay resident standing at
    /// the depot - and heard on the one minute of the hand-in. The island knows
    /// the wear from the first minute of the walk; the depot's people do not, and
    /// learn it from the keeper's mouth, in the room the keeper walked into.
    #[test]
    fn the_depot_hears_the_keeper_s_look_on_the_minute_the_keeper_walks_in() {
        let mut sim = Sim::new(42, VILLAGE);
        let run = sim.supply_run().expect("the authored depot and shelf");
        let made = sim.s.data.items[run.part].uses;
        // The station's own lamp, worked down by its own shifts to three quarters
        // of the uses it was made with. That wear is the report: a number read off
        // the station's shelf and written down nowhere else on the island.
        let worn = made - made / 4;
        sim.s.container_inventory[run.shelf][run.part] = ItemStack {
            count: 1,
            uses: worn,
        };
        // 1. The look, taken by the island's own duty pick on the tower's own lamp
        // duty, on a minute the cape road is walked on - the walk that carries the
        // report has to be a walk the island really walks.
        let tower = sim
            .s
            .data
            .rooms
            .iter()
            .position(|r| r.key == "light-tower")
            .expect("the authored tower");
        let lamp_duty = (0..sim.s.data.duties.len())
            .find(|&k| sim.s.data.duties[k].key == "light-tower-lamp")
            .expect("the authored lamp duty");
        let posted = sim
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
            if sim.pick_duty(posted, tower) == Some(lamp_duty) && sim.road_open() {
                at = minute;
                break;
            }
        }
        assert!(
            at > 0,
            "the lamp duty is never offered on a day the cape road is walked: keeper {posted}"
        );
        sim.s.clock.now = at;
        stand_in(&mut sim, posted, tower);
        sim.run_plan(
            posted,
            Plan {
                packed: None,
                errand: None,
                act: Act::Work,
                to: tower,
                peer: None,
                score: 1,
            },
        );
        let shift = sim.get(posted).end;
        sim.advance(shift + 1);
        sim.check();
        let looked = {
            let told: Vec<_> = sim
                .s
                .events
                .iter()
                .filter(|e| e.system == "work" && e.kind == "seen")
                .collect();
            assert_eq!(told.len(), 1, "one shift, one look: {told:?}");
            let Payload::Seen {
                uses,
                made: of,
                container,
                ..
            } = told[0].payload.clone()
            else {
                panic!("the look is told as its own typed event: {:?}", told[0]);
            };
            assert_eq!(
                (uses, of, container),
                (worn, made, run.shelf),
                "the look is of the station's own lamp, at the wear its shelf holds"
            );
            told[0].id
        };
        // 2. The station is out of the lamp it keeps by and the depot's cabinet
        // holds the spare, so the walk the island walks is the trip the report
        // rides. One line in the book, written here because the wear this fixture
        // set is a lamp the station keeps, and the midnight count adds no second.
        sim.s.container_inventory[run.shelf][run.part] = ItemStack {
            count: 1,
            uses: made / WEAR_WORN,
        };
        sim.s.container_inventory[run.cabinet][run.part] = ItemStack {
            count: 1,
            uses: made,
        };
        sim.s.orders.push(Order {
            part: run.part,
            depot: run.depot,
            station: run.station,
            asked: sim.s.clock.now,
            filled: None,
            carrier: None,
            reserved: ItemStack::default(),
        });
        sim.write_orders();
        assert_eq!(sim.s.orders.len(), 1, "one open line: {:?}", sim.s.orders);
        // The island offers the walk to the people posted to the station, so the
        // keeper who took the look is the one who walks it - and one Lantern Bay
        // resident stands at the depot for the whole of it, so the report has
        // somebody to be told to and nobody else is near the road.
        let keeper = posted;
        let bay = (0..sim.s.data.people.len())
            .find(|&k| {
                k != keeper
                    && sim.s.data.people[k].machine.is_none()
                    && sim.s.data.district(sim.s.data.people[k].home)
                        == sim.s.data.district(run.depot)
            })
            .expect("a Lantern Bay resident to stand at the depot");
        // 3. The keeper sets out for the depot on the work clock, from the station
        // they were posted to: the island's own walk, spoken for as it speaks for
        // every such walk.
        stand_in(&mut sim, keeper, tower);
        sim.run_plan(
            keeper,
            Plan {
                packed: None,
                errand: None,
                act: Act::Supply,
                to: run.depot,
                peer: None,
                score: 1,
            },
        );
        let spoken = sim.get(keeper).order.expect("the walk is the keeper's");
        assert_eq!(
            spoken.report.id, 0,
            "a keeper who has not been to the station carries no report"
        );
        let arrive = sim.get(keeper).end;
        stand_in(&mut sim, bay, run.depot);
        let (now, sitting) = (sim.s.clock.now, sim.get(bay).end);
        sim.s.clock.queue.remove(&(sitting, bay));
        // The depot's resident keeps their place at the depot for the whole of
        // the walk, so the report has somebody to be told to on the minute the
        // keeper walks in. Nothing is scheduled for them after that.
        let stay = arrive + 3 * 1440;
        let listener = sim.edit(bay);
        listener.act = Rest;
        listener.start = now;
        listener.end = stay;
        listener.last_chat = 0;
        sim.s.clock.queue.insert((stay, bay));
        // What the depot's resident knows, read at the minutes the report is not
        // told at and once more on the minute it is.
        let known = |sim: &Sim| {
            (
                sim.get(bay)
                    .memories
                    .iter()
                    .map(|(e, n)| (*e, n.clone()))
                    .collect::<Vec<_>>(),
                sim.get(bay)
                    .observations
                    .iter()
                    .copied()
                    .collect::<Vec<_>>(),
            )
        };
        let learned = known(&sim);
        assert!(
            !learned.1.contains(&looked),
            "the depot's own resident has not seen the station's lamp"
        );
        // The walk, walked as the island walks it: out to the depot, the lamp
        // lifted there, over the cape to the shelf that asked for it, and home with
        // the worn one - the report in the keeper's keeping all the way home.
        let by = sim.s.clock.now + 3 * 1440;
        let mut wrote = 0;
        let mut before = learned.clone();
        let mut receipt = 0;
        while sim.s.stats.returned == 0 && sim.s.clock.now < by {
            before = known(&sim);
            sim.advance(sim.s.clock.now + 1);
            if wrote == 0 && sim.get(keeper).order.is_some_and(|c| c.report.id > 0) {
                wrote = sim.s.clock.now;
                assert_eq!(
                    sim.get(keeper)
                        .order
                        .expect("the report is in the keeper's keeping")
                        .report
                        .id,
                    looked,
                    "the report the keeper carries home is the keeper's own look at the station's lamp"
                );
                assert_eq!(
                    known(&sim),
                    learned,
                    "the report is written at the station and the depot is told nothing there"
                );
            }
            if sim.s.stats.returned > 0 {
                receipt = sim.s.clock.now;
                break;
            }
        }
        sim.check();
        assert_eq!(
            sim.s.stats.returned,
            1,
            "the keeper walks home and hands the lamp in: {:?}",
            supply_told(&sim)
        );
        assert!(
            wrote > at && receipt > wrote,
            "the look is written at the station (m{wrote}) and told at the depot (m{receipt})"
        );
        assert_eq!(
            sim.get(keeper).room,
            run.depot,
            "the report is told in the room the keeper walked into"
        );
        // The one focused check: knowledge of the station's lamp changes on the
        // minute of the receipt and on no minute before it.
        assert_eq!(
            before, learned,
            "nothing is learned on the road: not when the keeper sets out, not when the look is written at the station, not on the minute before the keeper walks in"
        );
        let after = known(&sim);
        assert_eq!(
            after.0.len() - learned.0.len(),
            1,
            "one report heard, and one thing remembered: {:?}",
            after.0
        );
        assert_eq!(after.1.len() - learned.1.len(), 1, "one observation");
        let told = sim
            .s
            .events
            .iter()
            .find(|e| e.system == "work" && e.kind == "seen" && e.room == run.depot)
            .expect("the depot was told the look");
        assert_eq!(
            after.1.last(),
            Some(&told.id),
            "the depot's resident now holds the telling they heard, which names the keeper's own look as its cause"
        );
        assert_eq!(
            sim.s
                .events
                .iter()
                .filter(|e| e.system == "work" && e.kind == "seen" && e.room == run.depot)
                .count(),
            1,
            "the look is told at the depot once: not on the road and not daily"
        );
        assert_eq!(
            (told.actor, told.room, told.time, told.peer),
            (bay, run.depot, receipt, Some(keeper)),
            "heard by the one resident standing at the depot, on the minute of the receipt, from the keeper who walked in"
        );
        assert!(
            told.parents.contains(&looked),
            "the telling is caused by the look it tells: {:?} does not name {looked}",
            told.parents
        );
        let Payload::Seen {
            duty,
            part,
            room,
            container,
            uses,
            made: told_of,
        } = told.payload.clone()
        else {
            panic!("the report is told as the observation it is: {told:?}");
        };
        assert_eq!(
            (duty, part, room, container, uses, told_of),
            (lamp_duty, run.part, tower, run.shelf, worn, made),
            "the depot is told the wear the station's own shelf holds, and no other number"
        );
        assert!(
            told.detail.contains(&format!("{worn} of {made} uses")),
            "the telling says what the keeper saw: {}",
            told.detail
        );
        assert!(
            after
                .0
                .iter()
                .any(|(e, n)| *e == told.id && n == &told.detail),
            "the resident remembers the look as it was told: {:?}",
            after.0
        );
        // No new channel and no chatter: the report travelled on the keeper's
        // feet, so no conversation, notice or bulletin carries it at the minute it
        // is told - and nothing the depot now knows makes the island do a single
        // thing it was not doing.
        let chatter = sim
            .s
            .events
            .iter()
            .filter(|e| {
                e.time == receipt
                    && e.room == run.depot
                    && (e.system == "social" || e.system == "weather" || e.kind == "share")
            })
            .count();
        assert_eq!(
            chatter, 0,
            "the depot is told on the receipt minute by the keeper who walked in, and by no other channel"
        );
        let talk = sim
            .s
            .events
            .iter()
            .filter(|e| {
                e.system == "social"
                    && ((e.actor == keeper && e.peer == Some(bay))
                        || (e.actor == bay && e.peer == Some(keeper)))
            })
            .count();
        assert_eq!(
            talk, 0,
            "the keeper and the depot's resident never met on the way: the report came on the walk, not in a talk"
        );
        assert_eq!(
            sim.s
                .events
                .iter()
                .filter(|e| e.system == "work" && e.kind == "seen" && e.actor == bay)
                .count(),
            1,
            "the depot's resident is told the look, and sees nothing"
        );
        assert_eq!(sim.s.stats.supplied, 1, "one lamp over the cape");
        assert_eq!(sim.s.orders.len(), 1, "one line in the book");
        assert_eq!(
            sim.s.orders[0].carrier, None,
            "and it is nobody's errand once it is filled"
        );
        assert!(
            sim.get(keeper).order.is_none(),
            "the keeper carries nothing on from the walk: {:?}",
            sim.get(keeper).order
        );
        println!(
            "  keeper {keeper} looked at m{at} (look #{looked}), wrote it at the light m{wrote}, told it at the {} m{receipt} to {bay}: {}",
            sim.s.data.rooms[run.depot].key, told.detail
        );
    }

    /// The shop's own parts stock, served by the walk the island already walks:
    /// the repair shop in Lantern Bay keeps one spare of the island's one part on
    /// its own tool cabinet, works it on the shift that fits a replacement piece,
    /// and is written into the same order book and asked of the same depot as the
    /// light is. The one thing this proves is where the spare moves: the depot's
    /// cabinet gives its one spare up the minute the walk is spoken for, and the
    /// shop's cabinet takes it in on the minute the carrier walks in - and on no
    /// minute of the walk.
    #[test]
    fn the_shop_that_runs_out_of_its_spare_is_walked_one() {
        let mut sim = Sim::new(42, VILLAGE);
        // Shop, depot, shelf and part are all content's own: the authored forge,
        // the authored ferry depot, the forge's own tool cabinet and the lamp the
        // depot makes. Nothing is invented for the walk.
        let shop = sim
            .supply_runs()
            .into_iter()
            .find(|run| sim.s.data.rooms[run.station].key == "bay-forge")
            .expect("the authored shop the depot serves");
        assert_eq!(sim.s.data.rooms[shop.depot].key, DEPOT);
        assert_eq!(sim.s.data.rooms[shop.station].key, "bay-forge");
        assert_eq!(
            sim.s.data.containers[shop.shelf].key, "bay-forge-cabinet",
            "the spare is put on the shop's own cabinet"
        );
        assert_eq!(sim.s.data.items[shop.part].key, PART);
        let made = sim.s.data.items[shop.part].uses;
        let fit = (0..sim.s.data.duties.len())
            .filter(|&k| sim.s.data.duties[k].room == shop.station)
            .filter(|&k| sim.s.data.duties[k].needs == Some(shop.part))
            .map(|k| sim.s.data.duties[k].key.clone())
            .collect::<Vec<_>>();
        assert_eq!(
            fit,
            vec!["bay-forge-fit".to_string()],
            "the shop's own shift is the one the spare is named for"
        );
        let in_shop = |sim: &Sim| sim.s.container_inventory[shop.shelf][shop.part].count;
        let at_depot = |sim: &Sim| sim.s.container_inventory[shop.cabinet][shop.part].count;
        // The world the shop starts in, as the island has it: the shop keeps one
        // spare of its own, and the depot's cabinet holds the island's next one.
        assert_eq!(in_shop(&sim), 1, "the shop starts with a spare");
        assert_eq!(at_depot(&sim), 1, "the depot has one spare to spare");
        // The shop's own shifts have worked its spare out. That is the depletion
        // the midnight count writes an ask for, and the depot has the spare that
        // answers it - which is the ask, the walk and the putting down below.
        sim.s.container_inventory[shop.shelf][shop.part] = ItemStack::default();
        sim.write_orders();
        // The midnight count writes one ask for every working place that is out
        // of the part - the light's shelf is out of it too, and is asked on its
        // own line. What matters here is that the shop is asked for once, and
        // asked of the depot, on a line of its own.
        let asked: Vec<Id> = sim.s.orders.iter().map(|o| o.station).collect();
        assert_eq!(
            asked.iter().filter(|s| **s == shop.station).count(),
            1,
            "the shop is asked for once, not nightly: {asked:?}"
        );
        let line = sim
            .s
            .orders
            .iter()
            .position(|o| o.station == shop.station)
            .expect("the shop's own line in the book");
        let order = &sim.s.orders[line];
        assert_eq!(
            (order.part, order.depot, order.station),
            (shop.part, shop.depot, shop.station),
            "the shop asks its own depot for the part its own duty names"
        );
        assert!(
            order.filled.is_none(),
            "the shop's ask stands open: {order:?}"
        );
        // The hands the walk belongs to are the shop's own people, and the depot
        // gives its spare up the minute they commit to the walk.
        let keeper = sim
            .station_keeper(&shop)
            .expect("a keeper posted to the shop");
        assert_eq!(
            sim.s.data.district(sim.s.data.people[keeper].job),
            sim.s.data.district(shop.station),
            "the walk is walked by a hand the shop itself posts"
        );
        assert!(
            sim.reserve_for_order(keeper),
            "the shop's own keeper is offered the walk"
        );
        let spoke = sim.s.clock.now;
        assert_eq!(
            (at_depot(&sim), in_shop(&sim)),
            (0, 0),
            "the depot has given its one spare up and the shop has nothing to hang it on"
        );
        // Arrived where the part was said to lie, the spare is taken up in the
        // carrier's own hands, on the shop's own walk.
        stand_in(&mut sim, keeper, shop.depot);
        sim.lift_order(keeper);
        assert!(
            sim.get(keeper)
                .order
                .is_some_and(|line| line.lifted < Minute::MAX),
            "the spare is in the hands that lifted it"
        );
        assert_eq!(
            sim.s.orders[line].reserved.count, 1,
            "and walked in the order's keeping"
        );
        // The walk is walked, not teleported: it is ferry-free and boat-free leg
        // by leg, and the shop's count is read on every minute of it, so a spare
        // put down on the road - or before the carrier walks in - cannot pass.
        let mut from = shop.depot;
        for to in sim.s.data.route_for(keeper, from, shop.station).unwrap() {
            assert!(
                sim.s.data.ferry_between(from, to).is_none(),
                "the spare is carried across the town, not by ferry"
            );
            assert!(
                !matches!(sim.s.data.rooms[to].portal, Portal::Sea),
                "and walked, not rowed"
            );
            from = to;
        }
        let mut seen = vec![(sim.s.clock.now, in_shop(&sim), at_depot(&sim))];
        let by = sim.s.clock.now + 3 * 1440;
        while sim.get(keeper).room != shop.station && sim.s.clock.now < by {
            sim.advance(sim.s.clock.now + 1);
            seen.push((sim.s.clock.now, in_shop(&sim), at_depot(&sim)));
        }
        let landed = sim.s.clock.now;
        sim.check();
        assert!(
            landed > spoke,
            "the shop is served on the arrival, not before it: m{spoke} then m{landed}"
        );
        println!(
            "  shop ask m{spoke}, lifted m{spoke}, landed m{landed}: {} minutes of town road walked by {} to the {}",
            landed - spoke,
            sim.s.data.people[keeper].name,
            sim.s.data.rooms[shop.station].name
        );
        println!("  the shop's cabinet read {seen:?}");
        // The one focused check, read minute by minute: the depot's cabinet is one
        // spare down from the minute the walk is spoken for and stays there, and
        // the shop's cabinet holds no spare on any minute of the walk - then holds
        // the depot's on the minute the carrier walks in.
        assert_eq!(
            seen[0],
            (spoke, 0, 0),
            "the depot has given its one spare up before the first minute of the walk"
        );
        let walked: Vec<_> = seen.iter().filter(|s| s.0 < landed).collect();
        assert!(
            walked.len() > 1,
            "the walk is walked over minutes, not in one: {seen:?}"
        );
        for (at, at_shop, left) in &walked[..] {
            assert_eq!(
                (*at_shop, *left),
                (0, 0),
                "no spare at the shop and none back at the depot on m{at} of the walk"
            );
        }
        assert_eq!(seen.last().map(|s| s.1), Some(1), "the shop has the spare");
        assert_eq!(
            (in_shop(&sim), at_depot(&sim)),
            (1, 0),
            "the depot lost its one spare and the shop gained it, on the arrival"
        );
        assert_eq!(
            lamp(&sim, shop.shelf, shop.part),
            (1, made),
            "the shop's spare is the depot's whole one, and was not made for the walk"
        );
        assert_eq!(
            (sim.get(keeper).room, sim.s.orders[line].filled),
            (shop.station, Some(landed)),
            "the spare is put down in the room the carrier walked into, on the minute they walked in"
        );
        assert_eq!(
            sim.s.orders[line].reserved,
            ItemStack::default(),
            "what the depot gave up is not held in two places"
        );
        assert_eq!(
            sim.get(keeper).order,
            None,
            "the carrier carries nothing on"
        );
        // What the island told of this shop's order, in the order it told it. The
        // light's ask is in the book too, and is told on its own line.
        let told: Vec<String> = sim
            .s
            .events
            .iter()
            .filter(|e| e.system == "supply")
            .filter_map(|e| match &e.payload {
                Payload::Supply { to, .. } if *to == shop.station => Some(e.kind.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(
            told,
            vec!["ask", "reserve", "carry", "deliver"],
            "one ask, one spare given up, one lifted, one put down"
        );
        assert_eq!(sim.s.stats.supplied, 1, "the spare is put down once");
        assert_eq!(
            sim.s.stats.returned, 0,
            "and nothing walks home: the shop's own spare was worked out, not carried"
        );
        let told = sim
            .s
            .events
            .iter()
            .find(|e| e.system == "supply" && e.kind == "deliver")
            .expect("the island told of the delivery");
        assert!(
            matches!(
                told.payload,
                Payload::Supply {
                    stage: Supply::Delivered,
                    from,
                    to,
                    ..
                } if from == shop.depot && to == shop.station
            ),
            "the depot's own room walked to the shop's own room: {told:?}"
        );
        assert_eq!(
            told.time, landed,
            "the delivery is told on the arrival minute"
        );
        println!("  the island told: {}", told.detail);
        // And the ask is spent: the shop's own line is filled, and the midnight
        // count writes no second ask for a shop that has its spare back.
        sim.write_orders();
        let asked: Vec<Id> = sim.s.orders.iter().map(|o| o.station).collect();
        assert_eq!(
            asked.iter().filter(|s| **s == shop.station).count(),
            1,
            "one ask, one line, and no second ask for a shop that has its spare: {asked:?}"
        );
        assert!(
            sim.s.orders[line].filled.is_some(),
            "the shop's ask is closed: {:?}",
            sim.s.orders[line]
        );
    }

    /// The one observable thing this slice adds: a workshop answers a worked-out
    /// core carried into it with the whole spare lying on its own cabinet, there and
    /// then, and both parts leave the room with the wear they came in with. The one
    /// thing this proves is where each part lands: the core on the shop's own
    /// cabinet and the spare in the hands that carried the core in - and on no
    /// minute of the walk before the hands walk in.
    #[test]
    fn the_worn_core_carried_into_the_shop_is_swapped_for_its_spare() {
        let mut sim = Sim::new(42, VILLAGE);
        // Shop, cabinet and part are all content's own: the authored forge in
        // Lantern Bay, the tool cabinet standing in it, and the lamp the depot
        // makes. Nothing is invented for the swap.
        let shop = sim
            .shop_runs()
            .into_iter()
            .find(|run| sim.s.data.rooms[run.station].key == "bay-forge")
            .expect("the authored workshop the depot serves");
        assert_eq!(sim.s.data.containers[shop.shelf].key, "bay-forge-cabinet");
        assert_eq!(sim.s.data.items[shop.part].key, PART);
        let made = sim.s.data.items[shop.part].uses;
        // A worked-out core, by the island's own rule for one: a quarter of the
        // uses it was made with, less. It was worked by shifts, not made for this.
        let worn = made / WEAR_WORN - 10;
        assert!(worn * WEAR_WORN <= made, "a core is a core: {worn} uses");
        // The world the swap needs, as the island has it: the shop keeps one whole
        // spare of its own on its own cabinet, and the hands the shop posts are the
        // hands that walk in.
        assert_eq!(
            lamp(&sim, shop.shelf, shop.part),
            (1, made),
            "the shop starts with a whole spare of its own"
        );
        let keeper = sim
            .station_keeper(&shop)
            .expect("a keeper posted to the shop");
        let quay = (0..sim.s.data.rooms.len())
            .find(|&k| sim.s.data.rooms[k].key == "bay-pier-walk")
            .expect("the room the shop's own door stands in");
        let in_hands = |sim: &Sim, i: Id, part: Id| {
            let slot = sim.get(i).inventory[part];
            (slot.count, slot.uses)
        };
        let lamps = |sim: &Sim| {
            let mut all = 0;
            for box_ in 0..sim.s.data.containers.len() {
                all += sim.s.container_inventory[box_][shop.part].count;
            }
            for k in 0..sim.s.data.people.len() {
                all += sim.get(k).inventory[shop.part].count;
            }
            all
        };
        sim.edit(keeper).inventory[shop.part] = ItemStack {
            count: 1,
            uses: worn,
        };
        assert_eq!(
            sim.s.data.people[keeper].job, shop.station,
            "the shop's own hand is the one that walks in"
        );
        stand_in(&mut sim, keeper, quay);
        let whole = lamps(&sim);
        assert!(whole >= 3, "the island owns more than these two: {whole}");
        // The walk in is the island's own shift walk, walked and not teleported: the
        // shop's own hand walks in from the room its door stands in, for a shift.
        sim.run_plan(
            keeper,
            Plan {
                packed: None,
                errand: None,
                act: Work,
                to: shop.station,
                peer: None,
                score: 1,
            },
        );
        let mut seen = vec![(
            sim.s.clock.now,
            lamp(&sim, shop.shelf, shop.part),
            in_hands(&sim, keeper, shop.part),
        )];
        let by = sim.s.clock.now + 3 * 1440;
        while sim.get(keeper).room != shop.station && sim.s.clock.now < by {
            sim.advance(sim.s.clock.now + 1);
            seen.push((
                sim.s.clock.now,
                lamp(&sim, shop.shelf, shop.part),
                in_hands(&sim, keeper, shop.part),
            ));
        }
        let swapped = sim.s.clock.now;
        sim.check();
        assert!(
            sim.get(keeper).room == shop.station,
            "the keeper walked into the shop, not out of it: {seen:?}"
        );
        println!(
            "  keeper {keeper} walked in m{swapped}: cabinet {:?}, hands {:?}, {} lamps on the island",
            lamp(&sim, shop.shelf, shop.part),
            in_hands(&sim, keeper, shop.part),
            lamps(&sim)
        );
        println!("  the swap read {seen:?}");
        // Both parts stand where they stood on every minute of the walk: a part
        // moved on the road, or before the keeper walked in, cannot pass here.
        for (at, on_shelf, in_hand) in seen.iter().filter(|s| s.0 < swapped) {
            assert_eq!(
                (*on_shelf, *in_hand),
                ((1, made), (1, worn)),
                "the shop's whole spare and the keeper's own core, on m{at} of the walk"
            );
        }
        // The one focused check, read on the minute the keeper walks in: the shop's
        // cabinet is hung with the keeper's core, wear and all, and the keeper's
        // hands carry the shop's whole spare, wear and all.
        assert_eq!(
            seen.last().cloned(),
            Some((swapped, (1, worn), (1, made))),
            "both parts reach their new keepers on the arrival minute, and on no minute before"
        );
        assert_eq!(
            (
                lamp(&sim, shop.shelf, shop.part),
                in_hands(&sim, keeper, shop.part)
            ),
            ((1, worn), (1, made)),
            "the core is the shop's to work and the spare is the keeper's to carry"
        );
        assert_eq!(
            lamps(&sim),
            whole,
            "and the island owns exactly the parts it owned before the swap"
        );
        // What the island told of it: one telling, by the keeper who walked in, in
        // the shop they walked into, naming both parts by the wear they carry.
        let told: Vec<&String> = sim
            .s
            .events
            .iter()
            .filter(|e| e.system == "supply" && e.kind == "swap")
            .map(|e| &e.kind)
            .collect();
        assert_eq!(told.len(), 1, "the swap is told once: {told:?}");
        let told = sim
            .s
            .events
            .iter()
            .find(|e| e.kind == "swap")
            .expect("the island told of the swap");
        assert_eq!(
            (told.time, told.actor, told.room),
            (swapped, keeper, shop.station),
            "told on the arrival minute, by the hand that carried the core, at the shop"
        );
        assert!(
            matches!(
                told.payload,
                Payload::Supply {
                    order: 0,
                    stage: Supply::Swapped,
                    from,
                    to,
                    ..
                } if from == shop.station && to == shop.station
            ),
            "a swap answers nobody's order, in the one room it is answered at: {told:?}"
        );
        assert_eq!(sim.s.stats.swapped, 1, "one swap, told once, counted once");
        assert!(
            told.detail.contains(&format!("{worn} of {made} uses"))
                && told.detail.contains(&format!("a whole one of {made} uses")),
            "both identities are in the telling: {}",
            told.detail
        );
        // And it is no delivery, no hand-in and nobody's order: the shop was asked
        // for nothing, and nothing was asked of the shop.
        assert_eq!(
            sim.s.stats.supplied, 0,
            "the swap is not a walk the order book wrote"
        );
        assert_eq!(
            sim.s.stats.returned, 0,
            "and the core is hung on the shop's cabinet, not handed to a depot bin"
        );
        assert!(
            sim.s.orders.iter().all(|o| o.station != shop.station),
            "no line of the book asked for this: {:?}",
            sim.s.orders
        );
        assert_eq!(
            sim.get(keeper).order,
            None,
            "and the keeper carries no part for any order"
        );
        // The consequence, read on the same day: the shop works the core it was
        // given, so that wear moves, and the whole spare the shop kept is the
        // island's to count no longer.
        sim.advance(1440);
        sim.check();
        let (count, uses) = lamp(&sim, shop.shelf, shop.part);
        assert_eq!(count, 1, "the shop keeps the core it was given");
        assert!(
            uses < worn,
            "and its own shifts work it: {uses} of {made} uses left"
        );
        println!("  the shop's cabinet reads {count} at {uses} of {made} uses by m1440");
        // How often the island reaches this on its own, with nothing set up for it:
        // the same rule, a second seed, a fortnight. Measured and recorded here, not
        // promised anywhere: the swap is rare, because a worked-out part in the hands
        // that walk into a workshop is a coincidence the island rarely arranges.
        let mut island = Sim::new(7, VILLAGE);
        island.advance(14 * 1440);
        println!(
            "  a second seed, a fortnight: {} swaps at the workshop",
            island.s.stats.swapped
        );
    }

    /// The word one settlement leaves with the hands walking out of it, told by
    /// the one keeper it is named for. A Lantern Bay resident at the ferry depot
    /// leaves the day's weather with the keeper carrying the depot's lamp over the
    /// cape, named for the storekeeper who keeps the shelf that lamp is for: that
    /// one keeper hears it on the minute the carrier walks in, and on no minute of
    /// the walk over. The word reaches exactly the ears it is named for: the keeper
    /// standing in the same room is told nothing by it, and the news the island
    /// carries on its own - the yard board, a neighbour's talk, the quay notice -
    /// goes on reaching everybody it has always reached.
    #[test]
    fn the_keeper_a_word_is_named_for_hears_it_on_the_minute_the_carrier_walks_in() {
        /// One resident keeps one room until the walk is over: the word has to be
        /// spoken to somebody standing at the depot and heard by somebody standing
        /// at the store, and nobody here is walked anywhere to make that true.
        fn keep(sim: &mut Sim, i: Id, until: Minute) {
            let now = sim.s.clock.now;
            let sitting = sim.get(i).end;
            sim.s.clock.queue.remove(&(sitting, i));
            let a = sim.edit(i);
            a.act = Rest;
            a.start = now;
            a.end = until;
            a.last_chat = 0;
            sim.s.clock.queue.insert((until, i));
        }
        let mut sim = Sim::new(42, VILLAGE);
        let run = sim.supply_run().expect("the authored depot and shelf");
        let made = sim.s.data.items[run.part].uses;
        // The world the walk needs: the station is out of the lamp its own duties
        // are named for, the depot's cabinet holds the island's one spare, and the
        // word is named for the keeper the order book itself asks.
        sim.s.container_inventory[run.shelf][run.part] = ItemStack::default();
        sim.s.container_inventory[run.cabinet][run.part] = ItemStack {
            count: 1,
            uses: made,
        };
        let keeper = sim
            .station_keeper(&run)
            .expect("a keeper posted to the shelf the part is for");
        let carrier = (0..sim.s.data.people.len())
            .find(|&k| {
                k != keeper
                    && sim.s.data.people[k].machine.is_none()
                    && sim.s.data.district(sim.s.data.people[k].job)
                        == sim.s.data.district(run.station)
            })
            .expect("a second pair of hands posted to the station");
        let bystander = (0..sim.s.data.people.len())
            .find(|&k| {
                ![carrier, keeper].contains(&k)
                    && sim.s.data.people[k].machine.is_none()
                    && sim.s.data.district(sim.s.data.people[k].job)
                        == sim.s.data.district(run.station)
            })
            .expect("a keeper standing in the same room the word is told in");
        // The day the walk is walked: a morning the cape road is walked on, with a
        // bulletin out to be read at the quay notice the depot's freight comes
        // ashore at. The trip is the island's own, between two of its settlements.
        let from = sim.s.data.people[carrier].job;
        let (mut speaker, mut issued, mut set_out, mut by) = (0, 0, 0, 0);
        let mut walked = false;
        for day in 1..=20u64 {
            for morning in [7 * 60, 7 * 60 + 5, 7 * 60 + 10] {
                let morning = day * 1440 + morning;
                sim.s.clock.now = morning;
                if sim.bulletin_issued() == 0
                    || !sim.road_open()
                    || sim.s.data.route_for(carrier, from, run.depot).is_none()
                {
                    continue;
                }
                issued = sim.bulletin_issued();
                let Some(k) = (0..sim.s.data.people.len()).find(|&k| {
                    ![carrier, keeper, bystander].contains(&k)
                        && sim.s.data.people[k].machine.is_none()
                        && sim.s.data.district(sim.s.data.people[k].home)
                            == sim.s.data.district(run.depot)
                }) else {
                    continue;
                };
                speaker = k;
                // The day's weather, heard the island's own way: the notice pinned
                // at the ferry quay, where the depot's freight comes ashore.
                stand_in(&mut sim, speaker, run.depot);
                sim.hear_bulletin(speaker, 1);
                // Nobody at the store has the day's weather, and nobody can be
                // walked out to the yard to read it off the station's own board:
                // that board is the island's other way in, and this fixture keeps
                // every keeper off the yard, so a word carried over the cape is the
                // only news that reaches the store.
                for k in [keeper, carrier, bystander] {
                    sim.edit(k).heard = 0;
                }
                assert_eq!(
                    sim.get(speaker).heard,
                    issued,
                    "the speaker has the day's weather"
                );
                // The carrier sets out from the station they are posted to, so the
                // walk the word rides is the island's own trip between two of its
                // settlements: out over the cape to the Lantern Bay depot, and home
                // to the store the lamp it carries is for.
                stand_in(&mut sim, bystander, run.station);
                stand_in(&mut sim, keeper, run.station);
                stand_in(&mut sim, carrier, from);
                sim.write_orders();
                assert_eq!(sim.s.orders.len(), 1, "one open line: {:?}", sim.s.orders);
                set_out = morning;
                sim.run_plan(
                    carrier,
                    Plan {
                        packed: None,
                        errand: None,
                        act: Act::Supply,
                        to: run.depot,
                        peer: None,
                        score: 1,
                    },
                );
                assert!(
                    sim.get(carrier)
                        .plan
                        .as_ref()
                        .is_some_and(|p| p.act == Act::Supply),
                    "the keeper is given the walk over the cape: {:?}",
                    supply_told(&sim)
                );
                assert_ne!(
                    sim.s.data.district(from),
                    sim.s.data.district(run.depot),
                    "and it is walked between two settlements, {from} and the depot"
                );
                by = morning + 3 * 1440;
                keep(&mut sim, speaker, by);
                keep(&mut sim, bystander, by);
                keep(&mut sim, keeper, by);
                walked = true;
                break;
            }
            if walked {
                break;
            }
        }
        assert!(
            walked,
            "the island walks the cape road on no morning of twenty days: {:?}",
            supply_told(&sim)
        );
        // What one resident knows of the day's weather, read as a whole: what they
        // remember, what they have seen, and the bulletin they have heard.
        let known = |sim: &Sim, i: Id| {
            (
                sim.get(i)
                    .memories
                    .iter()
                    .map(|(e, n)| (*e, n.clone()))
                    .collect::<Vec<_>>(),
                sim.get(i).observations.iter().copied().collect::<Vec<_>>(),
                sim.get(i).heard,
            )
        };
        assert_eq!(
            sim.get(keeper).heard,
            0,
            "the keeper the word is named for has no news of the day"
        );
        assert_eq!(
            sim.get(bystander).heard,
            0,
            "and neither has the keeper standing in the same room"
        );
        assert_eq!(
            sim.get(carrier).heard,
            0,
            "and the hands that are to carry it have none either"
        );
        let before = known(&sim, keeper);
        let (mut rode, mut on) = (vec![], vec![]);
        let (mut arrive, mut spoke) = (0, 0);
        let mut at = set_out;
        // The walk, minute by minute, from the minute the keeper sets out for the
        // depot to the minute they walk back in at the store.
        while sim.s.stats.words == 0 && at < by {
            at = sim.s.clock.now + 1;
            sim.advance(at);
            // Three residents hold their rooms for the whole of it: the one at the
            // depot with a word to leave, the one the word is for, and the keeper
            // standing beside them. A resident asked into a talk, or walked off to
            // a meal, is not standing where the word arrives, so all three are set
            // down in their room again on every minute of the watched walk.
            for k in [speaker, bystander, keeper] {
                keep(&mut sim, k, by);
            }
            if sim.s.stats.words > 0 {
                arrive = at;
                break;
            }
            // The word rides on the carrier's own feet, and is in nobody's keeping
            // but theirs the whole way over.
            if let Some(w) = sim.get(carrier).word {
                spoke = at;
                assert_eq!(
                    (w.from, w.to, w.room, w.issued),
                    (speaker, keeper, run.depot, issued),
                    "the word names the lips that spoke it, the keeper it is for, the room it was spoken in and the weather it carries"
                );
                assert!(w.said > 0, "a word is a telling the island keeps: {w:?}");
                rode.push((at, w));
            }
            assert_eq!(
                known(&sim, keeper),
                before,
                "the keeper is told nothing on the road, minute {at}"
            );
            // The word is not told on the road, in this room or in any other: the
            // only telling of it is the one the carrier's arrival writes. Keepers
            // do read the station's own board out on the yard and take the news
            // from each other, and this island keeps doing that on its own.
            assert!(
                sim.s.stats.words == 0
                    && sim
                        .s
                        .events
                        .iter()
                        .all(|e| e.system != "word" || e.kind != "carried"),
                "the word is told on no minute of the road, m{at}: {:?}",
                sim.s
                    .events
                    .iter()
                    .filter(|e| e.system == "word")
                    .map(|e| (e.id, e.kind.clone(), e.time))
                    .collect::<Vec<_>>()
            );
            on.push(at);
        }
        assert!(
            arrive > set_out,
            "the word is never told on the walk over: the carrier held it to m{spoke} of m{set_out}..m{by}, {:?}",
            supply_told(&sim)
        );
        sim.check();
        // The one focused check: the keeper the word is named for learns it on the
        // minute the carrier walks in, and on no minute of the walk over.
        assert_eq!(
            sim.s.clock.now, arrive,
            "the walk is watched minute by minute to its end"
        );
        let after = known(&sim, keeper);
        assert_eq!(
            sim.get(keeper).heard,
            issued,
            "the keeper hears the weather the speaker had, and no other"
        );
        assert_eq!(
            after.0.len(),
            before.0.len() + 1,
            "one word heard, one thing remembered: {:?}",
            after.0
        );
        assert_eq!(after.1.len(), before.1.len() + 1, "one observation");
        // The carrier has the day's weather as well, and not from the word in their
        // keeping: the depot is a ferry quay, its notice is pinned where the island's
        // freight comes ashore, and a keeper who walks in under it reads it, as the
        // island has always let anybody do.
        let read = sim
            .s
            .events
            .iter()
            .find(|e| e.system == "weather" && e.kind == "heard" && e.actor == carrier)
            .expect("the carrier hears the weather somewhere on the walk");
        assert!(
            !matches!(read.payload, Payload::Heard { channel } if channel == CARRIED_WORD),
            "and what they heard came off the quay notice, not off the word: {read:?}"
        );
        assert_eq!(
            sim.get(carrier).word,
            None,
            "the word is off the carrier's hands with the lamp off them"
        );
        assert_eq!(
            sim.s.stats.words, 1,
            "one word over the cape, and told once"
        );
        // The word reached the ears it names and nobody else's. The island's own
        // ways of hearing weather - the radio, the quay notice, a neighbour's talk,
        // the station's own board - all go on working, and are not what told this
        // keeper anything: of every resident the island has, exactly the one the
        // word is named for hears it, and hears it as a word carried by hand.
        for k in [keeper, bystander] {
            assert!(
                sim.occupants(run.station).contains(&k),
                "the two keepers stand in the room the lamp is carried into: {:?}",
                sim.occupants(run.station)
            );
        }
        let heard = sim
            .s
            .events
            .iter()
            .filter(|e| {
                e.system == "weather"
                    && e.kind == "heard"
                    && matches!(e.payload, Payload::Heard { channel } if channel == CARRIED_WORD)
            })
            .map(|e| e.actor)
            .collect::<Vec<_>>();
        assert_eq!(
            heard,
            vec![keeper],
            "the word is heard by exactly the pair of ears it is named for: {heard:?}"
        );
        let spoke_at = sim
            .s
            .events
            .iter()
            .find(|e| e.system == "word" && e.kind == "spoke")
            .expect("the depot's room left a word with the hands walking out of it");
        let told = sim
            .s
            .events
            .iter()
            .find(|e| e.system == "word" && e.kind == "carried")
            .expect("the word was told to the keeper it names");
        assert!(
            spoke_at.time > set_out && spoke_at.time < arrive,
            "the word is spoken on the walk, at the depot and before the arrival: m{} of m{set_out}..m{arrive}",
            spoke_at.time
        );
        assert_eq!(
            (spoke_at.actor, spoke_at.room, spoke_at.peer),
            (speaker, run.depot, Some(carrier)),
            "spoken by the resident standing at the depot, to the hands walking out of it"
        );
        assert_eq!(
            (told.actor, told.room, told.time, told.peer),
            (keeper, run.station, arrive, Some(carrier)),
            "heard by the one keeper the word names, on the minute the carrier walks in, from the hands that carried it"
        );
        assert!(
            told.parents.contains(&spoke_at.id),
            "the telling is caused by the word it tells: {:?}",
            told.parents
        );
        assert!(
            matches!(told.payload, Payload::Word { from, to, .. } if from == speaker && to == keeper),
            "the word is told with the two residents it is between: {told:?}"
        );
        assert_eq!(
            rode.first().map(|(at, _)| *at),
            Some(spoke_at.time),
            "the word is in the carrier's keeping from the minute it is spoken to the minute it is told: {}",
            rode.len()
        );
        assert_eq!(
            on.last(),
            Some(&(arrive - 1)),
            "and the walk is watched on every one of its minutes"
        );
        for name in [
            sim.s.data.people[speaker].name.as_str(),
            sim.s.data.people[carrier].name.as_str(),
            sim.s.data.people[keeper].name.as_str(),
        ] {
            assert!(
                told.detail.contains(name),
                "the telling names whose word it was, whose feet brought it and whose ears it reached ({}): {name}",
                told.detail
            );
        }
        // It is heard as news is always heard here: the island's own field for the
        // bulletin, told by the island's own event, with one more channel on the
        // list the island already reads news off.
        let heard = sim
            .s
            .events
            .iter()
            .find(|e| e.system == "weather" && e.kind == "heard" && e.actor == keeper)
            .expect("the keeper hears the word as the island hears news");
        assert!(
            matches!(heard.payload, Payload::Heard { channel } if channel == CARRIED_WORD),
            "and it is heard by the channel a carried word is heard by: {heard:?}"
        );
        assert_eq!(
            sim.s.events.iter().filter(|e| e.system == "word").count(),
            2,
            "one word: spoken once, told once, and put on no channel at all"
        );
        assert_eq!(
            sim.s
                .events
                .iter()
                .filter(|e| e.time == arrive && e.room == run.station && e.system == "social")
                .count(),
            0,
            "no conversation carries it: the word came on the walk"
        );
        assert_eq!(
            sim.s
                .events
                .iter()
                .filter(|e| e.system == "social"
                    && ((e.actor == carrier && e.peer == Some(keeper))
                        || (e.actor == keeper && e.peer == Some(carrier))))
                .count(),
            0,
            "the carrier and the keeper never met on the way: the word came on their feet, not in a talk"
        );
        // The consequence, read where the island reads the news. A resident without
        // the bulletin is turned away before a storm's worth of work is scored
        // (`planning.rs`), and an outing into a forecast gale is offered only to a
        // resident who has it (`errands.rs`): the keeper the word was named for is
        // now in that book, and the word told no one else standing in that room.
        assert!(
            issued > 0 && sim.get(keeper).heard >= issued,
            "the keeper the word was for now plans by the day's weather"
        );
        assert_eq!(
            sim.s
                .events
                .iter()
                .filter(|e| e.system == "word" && e.kind == "carried" && e.actor == bystander)
                .count(),
            0,
            "and the keeper standing beside them is told nothing by the word"
        );
        // The walk the word rode is the island's own, and the word moved nothing of
        // it: one lamp over the cape, on one line of one book, put down once.
        assert_eq!(sim.s.stats.supplied, 1, "one lamp over the cape");
        assert_eq!(sim.s.orders.len(), 1, "one line in the book");
        assert_eq!(
            sim.s.orders[0].filled,
            Some(arrive),
            "the shelf is filled on the minute the word is told"
        );
        assert_eq!(
            lamp(&sim, run.shelf, run.part),
            (1, made),
            "and the lamp on the station's shelf is the depot's whole one"
        );
        assert_eq!(
            sim.get(carrier).room,
            run.station,
            "the word is told in the room the carrier walked into"
        );
        assert_eq!(
            sim.get(keeper).room,
            run.station,
            "and heard by a keeper standing in that room, not met on the road"
        );
        println!(
            "  {speaker} spoke the word m{}, {carrier} carried it over the cape, {keeper} heard it m{arrive}: {}",
            spoke_at.time, told.detail
        );
        // How often the island reaches this on its own, with nothing set up for it:
        // the same rule, a second seed, a fortnight. Measured and recorded here, not
        // promised anywhere.
        let mut island = Sim::new(7, VILLAGE);
        island.advance(14 * 1440);
        println!(
            "  a second seed, a fortnight: {} words carried from one settlement to another",
            island.s.stats.words
        );
    }
}
