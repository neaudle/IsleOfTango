//! A depot worker takes the day's household orders on foot. Filled wrappers use
//! object custody while their contents use the existing freight order book.
use super::*;

const WRAPPER: &str = "delivery-parcel";
const PACKING: Minute = 10;
const AT_DOOR: Minute = 8;
const RETRY: Minute = 30;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Parcel {
    recipient: Id,
    door: Id,
    dispatched: Minute,
    returning: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct ParcelView {
    pub serial: u32,
    pub place: Place,
    pub carrier: Option<Id>,
    pub recipient: Id,
    pub home: Id,
    pub door: Id,
    pub returning: bool,
}

impl State {
    pub(crate) fn validate_parcels(&self, agents: &[Agent]) -> Result<(), String> {
        let mut claims = BTreeSet::new();
        let mut addresses = BTreeSet::new();
        for (index, order) in self.orders.iter().enumerate() {
            let Some(parcel) = order.parcel else { continue };
            let valid_address = self.data.people.get(parcel.recipient).is_some()
                && self
                    .data
                    .rooms
                    .get(order.station)
                    .is_some_and(|r| r.parent == parcel.door)
                && self.data.rooms.get(parcel.door).is_some_and(|r| r.outdoor)
                && self
                    .data
                    .rooms
                    .get(order.depot)
                    .is_some_and(|r| r.key == DEPOT)
                && self
                    .data
                    .items
                    .get(order.part)
                    .is_some_and(|item| item.key == SHOP_GOOD)
                && order.asked <= parcel.dispatched
                && parcel.dispatched <= self.clock.now;
            if !valid_address {
                return Err(format!(
                    "invalid household parcel order {}: address or dispatch time",
                    index + 1
                ));
            }
            let valid_load = if order.filled.is_some() {
                order.batch == 0 && order.reserved.is_none() && order.carrier.is_none()
            } else {
                order.batch == 1
                    && addresses.insert(order.station)
                    && order.reserved.is_some_and(|id| {
                        claims.insert(id)
                            && self.things.iter().any(|thing| {
                                thing.serial == id
                                    && thing.owner == Owner::Household(order.station)
                                    && self
                                        .data
                                        .thing_kinds
                                        .get(thing.kind)
                                        .is_some_and(|k| k.key == WRAPPER)
                                    && match (order.carrier, thing.place) {
                                        (Some(i), Place::Carried(who)) => {
                                            i == who && i < agents.len()
                                        }
                                        (Some(i), Place::Room(room)) => {
                                            room == order.depot
                                                && !parcel.returning
                                                && agents.get(i).is_some_and(|a| a.room == room)
                                        }
                                        (None, Place::Room(room)) => {
                                            room == parcel.door || room == order.depot
                                        }
                                        _ => false,
                                    }
                            })
                    })
            };
            if !valid_load {
                let wrapper = order
                    .reserved
                    .and_then(|id| self.things.iter().find(|thing| thing.serial == id));
                return Err(format!(
                    "invalid household parcel order {}: batch {}, filled {:?}, carrier {:?}, \
                     wrapper {:?}, wrapper place {:?}, wrapper owner {:?}, returning {}",
                    index + 1,
                    order.batch,
                    order.filled,
                    order.carrier,
                    order.reserved,
                    wrapper.map(|thing| thing.place),
                    wrapper.map(|thing| thing.owner),
                    parcel.returning,
                ));
            }
        }
        Ok(())
    }
}

impl Sim {
    pub fn parcels(&self) -> impl Iterator<Item = ParcelView> + '_ {
        self.s.orders.iter().filter_map(|order| {
            let parcel = order.parcel?;
            let serial = order.reserved?;
            Some(ParcelView {
                serial,
                place: self.thing(serial)?.place,
                carrier: order.carrier,
                recipient: parcel.recipient,
                home: order.station,
                door: parcel.door,
                returning: parcel.returning,
            })
        })
    }

    pub(crate) fn parcel_carrier(&self, i: Id) -> bool {
        self.s.data.rooms[self.s.data.people[i].job].key == DEPOT
            && self
                .s
                .orders
                .iter()
                .rev()
                .any(|o| o.parcel.is_some() && o.carrier == Some(i))
    }

    pub(crate) fn work_parcel_round(&mut self, i: Id) -> bool {
        let d = &self.s.data;
        let worker = &d.people[i];
        if d.rooms[worker.job].key != DEPOT || worker.machine.is_some() {
            return false;
        }
        if let Some(k) = self
            .s
            .orders
            .iter()
            .position(|o| o.parcel.is_some() && o.carrier == Some(i))
        {
            self.walk_parcel(i, k);
            return true;
        }
        false
    }

    pub(crate) fn take_parcel_round(&mut self, i: Id, depot: Id) -> bool {
        let worker = &self.s.data.people[i];
        let today = self.s.clock.now / 1440;
        if worker.job != depot
            || self.s.data.rooms[depot].key != DEPOT
            || worker.machine.is_some()
            || !self.on_shift(i)
            || self.get(i).order.is_some()
            || self.get(i).carried.is_some()
            || self.s.orders.iter().any(|o| {
                o.parcel
                    .is_some_and(|p| o.carrier.is_some() || p.dispatched / 1440 == today)
            })
        {
            return false;
        }
        self.start_parcel_round(i, depot)
    }

    fn start_parcel_round(&mut self, i: Id, depot: Id) -> bool {
        let d = &self.s.data;
        let Some(part) = d.item_id(SHOP_GOOD) else {
            return false;
        };
        let Some(cabinet) = d.containers.iter().position(|c| c.key == DEPOT_STORE) else {
            return false;
        };
        let Some(kind) = d.thing_kinds.iter().position(|k| k.key == WRAPPER) else {
            return false;
        };
        let now = self.s.clock.now;
        let held = self
            .carried_things(i)
            .into_iter()
            .filter(|&serial| {
                self.thing(serial)
                    .is_some_and(|t| !matches!(t.owner, Owner::Workplace(_)))
                    && !self.item_of(serial).is_some_and(|item| item.pocket)
            })
            .count();
        let max = crate::objects::HANDS.saturating_sub(held);
        if max == 0 {
            return false;
        }
        let mut stops = Vec::new();
        for p in self.active_residents().filter(|p| p.machine.is_none()) {
            let home = p.home;
            let door = d.rooms[home].parent;
            if !d.rooms[door].key.ends_with("-step")
                || d.rooms[d.rooms[door].parent].parent != depot
            {
                continue;
            }
            if stops.iter().any(|&(_, h, _, _, _)| h == home)
                || self.access(i, depot, door, Some(Wait)).is_err()
                || self.flood_blocks_entry(door, now)
            {
                continue;
            }
            let past = self
                .s
                .orders
                .iter()
                .enumerate()
                .rev()
                .find(|(_, o)| o.parcel.is_some() && o.station == home);
            let pending = past.filter(|(_, o)| o.filled.is_none());
            if pending.is_some_and(|(_, o)| {
                o.reserved
                    .and_then(|s| self.thing(s))
                    .is_none_or(|t| t.place != Place::Room(depot))
            }) || (pending.is_none() && self.stores_of(home, part) > 2)
            {
                continue;
            }
            stops.push((
                p.id,
                home,
                door,
                pending.map(|(k, _)| k),
                past.map(|(_, o)| o.asked),
            ));
        }
        // Retry previously packed boxes first, then homes served least recently.
        stops.sort_by_key(|&(recipient, _, _, pending, last)| (pending.is_none(), last, recipient));
        let owed: usize = self
            .shop_runs()
            .into_iter()
            .filter(|run| run.cabinet == cabinet && run.part == part)
            .filter(|run| {
                self.order_line(run).map_or_else(
                    // The first parcel round can leave before the midnight count.
                    || self.stock(run.shelf, part) < run.low,
                    |(_, order)| order.batch == 0,
                )
            })
            .map(|run| {
                if self.s.data.freight_stop(run.depot, run.station).is_some() {
                    self.freight_load(run, freight::TRUCK_BATCH)
                } else {
                    run.batch
                }
            })
            .sum();
        let mut count = 0;
        let mut first = None;
        for (recipient, home, door, pending, _) in stops {
            if count == max {
                break;
            }
            let k = if let Some(k) = pending {
                k
            } else {
                // Open shop orders draw first from the depot stock.
                if self.stock(cabinet, part) <= owed {
                    continue;
                }
                let serial = self.things.add(ThingRecord {
                    serial: 0,
                    kind,
                    name: format!("Salt parcel for {}", self.s.data.rooms[home].name),
                    left: 1,
                    defects: vec![],
                    place: Place::Room(depot),
                    user: None,
                    item: None,
                    owner: Owner::Household(home),
                    loan: None,
                    handler: None,
                    refit: None,
                    garment_mended: false,
                });
                self.s.container_inventory[cabinet][part].count -= 1;
                self.s.orders.push(Order {
                    part,
                    depot,
                    station: home,
                    asked: now,
                    filled: None,
                    carrier: None,
                    reserved: Some(serial),
                    batch: 1,
                    parcel: Some(Parcel {
                        recipient,
                        door,
                        dispatched: now,
                        returning: false,
                    }),
                    spoils: None,
                });
                self.s.orders.len() - 1
            };
            self.s.orders[k].carrier = Some(i);
            self.s.orders[k].parcel = Some(Parcel {
                recipient,
                door,
                dispatched: now,
                returning: false,
            });
            first.get_or_insert((k, door));
            count += 1;
        }
        let Some((first, door)) = first else {
            return false;
        };
        self.log(
            i,
            "parcel",
            "round",
            None,
            format!(
                "is taking {count} salt {} from the depot to homes along Pier walk",
                if count == 1 { "parcel" } else { "parcels" }
            ),
            Payload::Freight {
                order: OrderId::at(first).number(),
                to: door,
            },
            vec![],
        );
        self.parcel_pause(i, PACKING);
        true
    }

    fn parcel_pause(&mut self, i: Id, minutes: Minute) {
        let room = self.get(i).room;
        self.edit(i).plan = None;
        self.edit(i).crowd_wait = None;
        self.start(i, Wait, room, minutes);
    }

    fn walk_parcel(&mut self, i: Id, k: usize) {
        let order = self.s.orders[k];
        let parcel = order.parcel.unwrap();
        let here = self.get(i).room;
        let now = self.s.clock.now;
        if here == order.depot
            && self
                .thing(order.reserved.unwrap())
                .is_some_and(|t| t.place == Place::Room(here))
        {
            self.lift_parcels(i, here);
            self.parcel_pause(i, 5);
            return;
        }
        let dest = if parcel.returning {
            order.depot
        } else {
            parcel.door
        };
        if here != dest {
            if self.access(i, here, dest, Some(Wait)).is_ok() {
                self.freight_plan(i, Wait, dest);
                let a = self.get(i);
                if a.act == Travel || (a.plan.is_some() && a.crowd_wait.is_some()) {
                    return;
                }
            }
            if !parcel.returning {
                self.turn_parcels_back(i);
            }
            self.parcel_pause(i, RETRY);
            return;
        }
        if !parcel.returning {
            if self.flood_blocks_entry(here, now) {
                self.turn_parcels_back(i);
                self.parcel_pause(i, RETRY);
                return;
            }
            if self.get(i).act == Travel {
                self.parcel_pause(i, AT_DOOR);
                return;
            }
        }
        let serial = order.reserved.unwrap();
        if self.transfer_thing(serial, Place::Carried(i), Place::Room(dest), i) {
            self.s.orders[k].carrier = None;
            let home = &self.s.data.rooms[order.station].name;
            let (kind, detail) = if parcel.returning {
                (
                    "return",
                    format!("brought parcel #{serial} for {home} back to the depot"),
                )
            } else {
                (
                    "doorstep",
                    format!("left salt parcel #{serial} at the {home} doorstep"),
                )
            };
            self.parcel_event(i, k, kind, Place::Carried(i), ObjectAct::Set, detail);
        }
        self.parcel_pause(i, 3);
    }

    fn lift_parcels(&mut self, i: Id, depot: Id) {
        for k in 0..self.s.orders.len() {
            let order = self.s.orders[k];
            if order.parcel.is_none() || order.carrier != Some(i) {
                continue;
            }
            let serial = order.reserved.unwrap();
            if self.transfer_thing(serial, Place::Room(depot), Place::Carried(i), i) {
                let home = &self.s.data.rooms[order.station].name;
                self.parcel_event(
                    i,
                    k,
                    "pickup",
                    Place::Room(depot),
                    ObjectAct::Took,
                    format!("picked up salt parcel #{serial} for {home}"),
                );
            } else {
                self.s.orders[k].carrier = None;
            }
        }
    }

    /// A depot worker called away before lifting the packed boxes leaves the
    /// round behind: the boxes stay on the depot floor, unassigned, and the
    /// next round retries them first.
    pub(crate) fn leave_unlifted_parcels(&mut self, i: Id, from: Id) {
        let d = &self.s.data;
        if d.people[i].job != from || d.rooms[from].key != DEPOT {
            return;
        }
        for k in 0..self.s.orders.len() {
            let order = self.s.orders[k];
            if order.parcel.is_some()
                && order.carrier == Some(i)
                && order.depot == from
                && order
                    .reserved
                    .and_then(|serial| self.thing(serial))
                    .is_some_and(|t| t.place == Place::Room(from))
            {
                self.s.orders[k].carrier = None;
            }
        }
    }

    fn turn_parcels_back(&mut self, i: Id) {
        for order in &mut self.s.orders {
            if order.carrier == Some(i)
                && let Some(parcel) = &mut order.parcel
            {
                parcel.returning = true;
            }
        }
    }

    pub(crate) fn receive_parcel_at_home(&mut self, i: Id, from: Id) {
        let home = self.get(i).room;
        if self.s.data.people[i].home != home || !self.s.data.rooms[from].key.ends_with("-step") {
            return;
        }
        let Some(larder) = self.larder(home) else {
            return;
        };
        let Some((k, order, parcel, serial)) =
            self.s.orders.iter().enumerate().rev().find_map(|(k, o)| {
                let parcel = o.parcel?;
                let serial = o.reserved?;
                (o.station == home
                    && parcel.door == from
                    && o.carrier.is_none()
                    && self
                        .thing(serial)
                        .is_some_and(|t| t.place == Place::Room(parcel.door)))
                .then_some((k, *o, parcel, serial))
            })
        else {
            return;
        };
        if self.flood_blocks_entry(parcel.door, self.s.clock.now)
            || self.container_room_for(larder, Some(order.part)) < order.batch
            || !self.transfer_thing(serial, Place::Room(parcel.door), Place::Stored(larder), i)
        {
            return;
        }
        let home_name = &self.s.data.rooms[home].name;
        self.parcel_event(
            i,
            k,
            "receipt",
            Place::Room(parcel.door),
            ObjectAct::Put,
            format!("unpacked salt parcel #{serial} into the {home_name} larder"),
        );
        // Unpacking exchanges the wrapper's occupied slot for its one unit.
        self.things.remove(serial);
        self.s.container_inventory[larder][order.part].count += order.batch;
        self.release_part(serial, OrderId::at(k));
        let line = &mut self.s.orders[k];
        line.batch = 0;
        line.filled = Some(self.s.clock.now);
    }

    fn parcel_event(
        &mut self,
        i: Id,
        k: usize,
        kind: &str,
        from: Place,
        act: ObjectAct,
        detail: String,
    ) {
        let order = self.s.orders[k];
        let serial = order.reserved.unwrap();
        let thing = self.thing(serial).unwrap();
        self.log(
            i,
            "parcel",
            kind,
            Some(order.parcel.unwrap().recipient).filter(|&p| p != i),
            detail,
            Payload::Object {
                thing: serial,
                item: Some(order.part),
                from,
                to: thing.place,
                owner: thing.owner,
                act,
            },
            vec![],
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordinary_round_keeps_parcel_custody_through_resume_and_a_blocked_door() {
        let mut sim = Sim::new(42, ISLAND);
        let first = (480..=4 * 1440)
            .step_by(2)
            .find_map(|minute| {
                sim.advance(minute);
                let mut aboard = sim
                    .parcels()
                    .filter(|p| matches!(p.place, Place::Carried(_)));
                let first = aboard.next()?;
                let second = aboard.next()?;
                (first.place == second.place && first.door != second.door).then_some(first)
            })
            .unwrap_or_else(|| {
                panic!(
                    "expected two parcels in one round, saw parcel orders {:?}",
                    sim.s
                        .orders
                        .iter()
                        .filter(|order| order.parcel.is_some())
                        .collect::<Vec<_>>()
                )
            });
        let Place::Carried(courier) = first.place else {
            unreachable!()
        };
        let pickup = sim.s.clock.now;
        let (state, agents) = sim.snapshot();
        let mut resumed = Sim::restore(state.clone(), agents.clone()).unwrap();
        assert_eq!(resumed.thing(first.serial).unwrap().place, first.place);

        let mut blocked = Sim::restore(state, agents).unwrap();
        let capacity = blocked.s.data.rooms[first.door].capacity;
        blocked.s.data.rooms[first.door].capacity = 0;
        blocked.advance(pickup + 180);
        assert_eq!(
            blocked.thing(first.serial).unwrap().place,
            Place::Room(blocked.s.data.people[courier].job)
        );
        assert_eq!(
            blocked
                .s
                .orders
                .iter()
                .filter(|o| o.reserved == Some(first.serial))
                .count(),
            1
        );
        blocked.s.data.rooms[first.door].capacity = capacity;

        let mut door_seen = false;
        let mut receipt_seen = false;
        for end in (pickup + 1..=pickup + 1440).step_by(3) {
            resumed.advance(end);
            let thing = resumed.thing(first.serial);
            door_seen |= thing
                .as_ref()
                .is_some_and(|r| r.place == Place::Room(first.door));
            if thing.is_none() {
                receipt_seen = resumed.s.events.iter().rev().any(|event| {
                    event.system == "parcel" && event.kind == "receipt"
                        && matches!(event.payload, Payload::Object { thing, to: Place::Stored(larder), .. }
                            if thing == first.serial && Some(larder) == resumed.larder(first.home))
                });
                break;
            }
        }
        assert!(
            door_seen && receipt_seen,
            "the same box reaches its doorstep and household larder"
        );
        resumed.advance(8 * 1440);
        let delivered: BTreeSet<_> = resumed
            .s
            .orders
            .iter()
            .filter_map(|o| {
                let p = o.parcel?;
                o.filled.map(|_| (p.dispatched / 1440, p.recipient))
            })
            .collect();
        assert!(delivered.iter().any(|&(day, recipient)| {
            delivered.iter().any(|&(other_day, other_recipient)| {
                day != other_day && recipient != other_recipient
            })
        }));
    }
}
