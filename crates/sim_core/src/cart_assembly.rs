//! A Reach hand cart commission. The order assigns workers; the objects'
//! identities and places determine what work remains, including after restore.
use super::*;

pub(super) const ASSEMBLY: &str = "cart assembly";
const DECK: &str = "cart-deck";
pub(super) const WHEELS: &str = "cart-wheelset";
const CART: &str = "hand-cart";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Commission {
    pub supplier_order: usize,
    pub workshop_order: usize,
    pub collector: Id,
    pub driver: Id,
    fitter: Id,
    pub(super) wheelset: u32,
    pub(super) opening: Minute,
    reassigned: bool,
    cart: Option<u32>,
    used: bool,
    events: Vec<Event>,
    /// Who made the wheelset at the Cooperative bench, and when. Older saves
    /// opened with a stocked wheelset and have no maker.
    #[serde(default)]
    made: Option<(Id, Minute)>,
    /// The day the Cooperative last reported it could not make the wheelset.
    #[serde(default)]
    short_day: Option<u64>,
    /// The finished cart's first basalt load: picked up, unloaded and then
    /// drawn on. Older saves that already hauled carry no load record.
    #[serde(default)]
    first_load: Option<FirstLoad>,
}

/// One real haul shift by the commissioned cart, as the sim moved it: the
/// stock it added at the destination, and the first craft that drew on that
/// stock afterwards. The store is a shared pile, so the next use is the first
/// draw after the unload, not a claim about which stones went where.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct FirstLoad {
    hauler: Id,
    resource: Id,
    kg: usize,
    trips: usize,
    from: Id,
    to: Id,
    before: usize,
    after: usize,
    at: Minute,
    next_use: Option<(Id, Id, Minute)>,
}

/// Where one haul shift took its stone, for the commission record.
pub(super) struct HaulLeg {
    pub resource: Id,
    pub kg: usize,
    pub trips: usize,
    pub from: Id,
    pub to: Id,
    pub before: usize,
}

/// What the Cooperative bench uses up to make one commission wheelset: the
/// axle and rim bands are drawn from salvaged cable in its store.
const WHEELSET_INPUTS: [(&str, usize); 1] = [("salvaged-cable", 6)];
/// A drum of cable already hauled to the Cooperative before the order opens.
const OPENING_CABLE_KG: usize = 12;

pub const COMMISSION_NAME: &str = "Basalt crew hand cart";

#[derive(Clone, Debug)]
pub struct CartFreight {
    pub order: u64,
    pub supplier_order: u64,
    pub supplier: Id,
    pub depot: Id,
    pub workshop: Id,
    pub bench: Id,
    pub fitter: Id,
    pub finished_cart: Option<u32>,
    pub status: String,
}

struct Stations {
    shop: Id,
    prep: Id,
    bench: Id,
    cabinet: Id,
}

impl Stations {
    fn find(data: &Content) -> Option<Self> {
        let room = |key| data.rooms.iter().position(|r| r.key == key);
        Some(Self {
            shop: room("reach-workshop")?,
            prep: room("reach-prep-room")?,
            bench: room("reach-repair-room")?,
            cabinet: data
                .containers
                .iter()
                .position(|c| c.key == "reach-tool-cabinet")?,
        })
    }
}

// A saved bench trip must also shorten the work on the ordinary clock.
const MINIMUM_SAVING: Minute = 1;
const METHOD: &str = "cart-method";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct CartBatch {
    pairs: [[u32; 2]; 5],
    round: usize,
    control: bool,
    baseline: Vec<(Minute, u64)>,
    tried: bool,
    known: BTreeMap<Id, u64>,
    started: Option<Minute>,
    attempt: Option<u64>,
    combined: bool,
    inspection: Option<(Id, u64)>,
    demonstrated: Option<u64>,
    output: Option<u32>,
    last_delivery: Option<u32>,
}

#[derive(Clone, Copy)]
enum Step {
    Take(u32),
    Stage(u32),
    ClearPrep,
    LoadTogether(u32),
    Standby,
    Reassign,
    Join([u32; 2]),
    Deliver(u32),
}

impl Sim {
    /// Opening stock for the same commission with or without a wheelset.
    pub fn cart_assembly_scene(seed: u64, missing_wheels: bool) -> Self {
        let (mut state, mut agents) = Self::initial_state(seed, VILLAGE);
        let stations = Stations::find(&state.data).expect("Reach workshop stations");
        let workers = {
            let mut crew = state
                .data
                .active_residents()
                .filter(|p| p.job == stations.shop && p.machine.is_none());
            [crew.next().unwrap().id, crew.next().unwrap().id]
        };
        state.cart_assembly = Some(workers);
        let cart = state.data.item_id(CART).unwrap();
        state.things.retain(|r| r.item != Some(cart));
        for key in [DECK, WHEELS] {
            // Reserve the same serials in both runs so only the stock differs.
            let serial = state.thing_next;
            state.thing_next += 1;
            if missing_wheels && key == WHEELS {
                continue;
            }
            let item = state.data.item_id(key).unwrap();
            state.things.push(ThingRecord {
                serial,
                kind: state.data.implement_kind(),
                item: Some(item),
                name: state.data.items[item].name.clone(),
                left: state.data.items[item].uses as i32,
                defects: vec![],
                place: Place::Stored(stations.cabinet),
                user: None,
                owner: Owner::Workplace(stations.shop),
                loan: None,
                handler: None,
                refit: None,
                garment_mended: false,
            });
        }
        for (offset, i) in workers.into_iter().enumerate() {
            let a = &mut agents[i];
            a.room = stations.shop;
            a.target = stations.shop;
            a.act = Wait;
            a.end = 480 + offset as u64;
        }
        Self::restore(state, agents).expect("valid cart commission")
    }

    /// Five equal orders, with the same opening stock in both workshop runs.
    pub fn cart_method_scene(seed: u64, control: bool) -> Self {
        let (mut state, agents) = Self::cart_assembly_scene(seed, false).snapshot();
        let st = Stations::find(&state.data).unwrap();
        let first = state.thing_next - 2;
        let parts = [first, first + 1].map(|serial| {
            let record = state
                .things
                .iter_mut()
                .find(|r| r.serial == serial)
                .unwrap();
            record.place = Place::Room(st.shop);
            record.clone()
        });
        let pairs = std::array::from_fn(|round| {
            if round == 0 {
                return [first, first + 1];
            }
            std::array::from_fn(|part| {
                let mut record = parts[part].clone();
                record.serial = state.thing_next;
                state.thing_next += 1;
                let serial = record.serial;
                state.things.push(record);
                serial
            })
        });
        state.cart_batch = Some(CartBatch {
            pairs,
            round: 0,
            control,
            baseline: vec![],
            tried: false,
            known: BTreeMap::new(),
            started: None,
            attempt: None,
            combined: false,
            inspection: None,
            demonstrated: None,
            output: None,
            last_delivery: None,
        });
        Self::restore(state, agents).expect("valid repeated cart orders")
    }

    /// Show the current workpieces and the cart the crew just handed over.
    pub fn cart_batch_workpiece(&self, serial: u32) -> Option<bool> {
        self.s.cart_batch.as_ref().map(|batch| {
            batch
                .pairs
                .get(batch.round)
                .is_some_and(|pair| pair.contains(&serial))
                || batch.output == Some(serial)
                || batch.last_delivery == Some(serial)
        })
    }

    /// The Workshop orders a wheelset that the Cooperative has yet to make.
    /// Its first bench shift turns stored cable into the wheelset; dispatch
    /// opens at 11:00. `missing_input` opens the same order with no cable in
    /// the Cooperative store and none waiting at the relay yard's salvage pile.
    pub fn cart_freight_scene(seed: u64, missing_input: bool) -> Self {
        let (mut state, mut agents) = Self::cart_assembly_scene(seed, true).snapshot();
        let [inspector, fitter] = state.cart_assembly.unwrap();
        let st = Stations::find(&state.data).unwrap();
        let [supplier, depot] = ["reach-cooperative", "reach-harbor"].map(|key| {
            state
                .data
                .rooms
                .iter()
                .position(|room| room.key == key)
                .unwrap()
        });
        let worker = |room, exclude: &[Id]| {
            state
                .data
                .active_residents()
                .find(|p| p.job == room && p.machine.is_none() && !exclude.contains(&p.id))
                .unwrap()
                .id
        };
        let collector = worker(depot, &[]);
        let driver = worker(st.shop, &[inspector, fitter]);
        // Not made yet: the Cooperative bench replaces this placeholder serial
        // with the serial of the wheelset it makes.
        let wheelset = state.thing_next - 1;
        let part = state.data.item_id(WHEELS).unwrap();
        for (key, _) in WHEELSET_INPUTS {
            if let Some(r) = state.data.resources.iter().position(|r| r.key == key) {
                let stock = &mut state.resources[r];
                if missing_input {
                    stock.stored = 0;
                    stock.gathered = 0;
                    stock.source = 0;
                } else {
                    stock.stored = stock.stored.max(OPENING_CABLE_KG);
                }
            }
        }
        let supplier_order = state.orders.len();
        for (from, to) in [(supplier, depot), (depot, st.shop)] {
            state.orders.push(Order {
                part,
                depot: from,
                station: to,
                asked: state.clock.now,
                filled: None,
                carrier: None,
                reserved: None,
                batch: 0,
                parcel: None,
                spoils: None,
            });
        }
        state.cart_freight = Some(Commission {
            supplier_order,
            workshop_order: supplier_order + 1,
            collector,
            driver,
            fitter,
            wheelset,
            opening: 11 * 60,
            reassigned: false,
            cart: None,
            used: false,
            events: vec![],
            made: None,
            short_day: None,
            first_load: None,
        });
        // Start the named crew on shift, with dispatch opening after bench work starts.
        for (i, room, end) in [(collector, depot, 11 * 60), (driver, st.shop, 482)] {
            let a = &mut agents[i];
            a.room = room;
            a.target = room;
            a.act = Wait;
            a.end = end;
        }
        let mut sim = Self::restore(state, agents).expect("valid Reach freight commission");
        sim.cart_order_news(
            fitter,
            "ask",
            "ordered a wheelset for the basalt crew’s hand cart. The Cooperative will make it at its bench; dispatch opens at 11:00".into(),
        );
        sim
    }

    /// Matched freight scene with the cart taken out of service during loading.
    pub fn cart_freight_cancellation_scene(seed: u64) -> Option<Self> {
        let mut sim = Self::cart_freight_scene(seed, false);
        let order = sim.cart_freight()?.order;
        for minute in sim.s.clock.now..2880 {
            sim.advance(minute);
            if sim
                .freight_fleet()
                .iter()
                .any(|trip| trip.order == Some(order) && trip.stage == Some(FreightStage::Loading))
            {
                sim.s.freight_truck_unavailable = true;
                return Some(sim);
            }
        }
        None
    }

    pub(super) fn cart_freight_plan(&self, i: Id) -> Option<Plan> {
        let to = self
            .carry_home(i)
            .filter(|_| {
                self.s
                    .cart_freight
                    .as_ref()
                    .is_some_and(|c| i == c.collector || i == c.driver)
            })
            .or_else(|| {
                self.cart_runs()
                    .into_iter()
                    .find(|run| self.offered_run(i, run))
                    .map(|run| run.depot)
            })?;
        Some(Plan {
            why: None,
            packed: None,
            errand: None,
            chore: None,
            visit: None,
            act: Act::Supply,
            to,
            peer: None,
            score: 0,
        })
    }

    /// The Cooperative still owes the order its wheelset: nothing has been made,
    /// collected or fitted yet.
    fn wheelset_owed(&self, work: Id) -> bool {
        self.s.cart_freight.as_ref().is_some_and(|c| {
            let source = &self.s.orders[c.supplier_order];
            source.depot == work
                && source.filled.is_none()
                && c.cart.is_none()
                && c.made.is_none()
                && self.thing(c.wheelset).is_none()
        })
    }

    /// Each wheelset input the Cooperative store cannot spare, with what it
    /// holds and what the bench needs. The store keeps its daily use back, the
    /// same margin the Cooperative's own recipes leave.
    fn wheelset_shortfall(&self) -> Vec<(Id, usize, usize)> {
        WHEELSET_INPUTS
            .iter()
            .filter_map(|&(key, kg)| {
                let r = self.s.data.resources.iter().position(|r| r.key == key)?;
                let stored = self.s.resources[r].stored;
                (stored < kg + self.s.data.resources[r].daily_use).then_some((r, stored, kg))
            })
            .collect()
    }

    /// Kilograms of this resource the store holds back for the owed wheelset,
    /// so other benches drawing on the same cable cannot spend the
    /// commission's share before a Cooperative shift makes it.
    pub(super) fn commission_reserve(&self, resource: Id) -> usize {
        let Some(c) = &self.s.cart_freight else {
            return 0;
        };
        if !self.wheelset_owed(self.s.orders[c.supplier_order].depot) {
            return 0;
        }
        let key = &self.s.data.resources[resource].key;
        WHEELSET_INPUTS
            .iter()
            .filter(|(input, _)| *input == key.as_str())
            .map(|&(_, kg)| kg)
            .sum()
    }

    /// A Cooperative bench shift can make the owed wheelset now.
    pub(super) fn commission_wheelset_ready(&self, work: Id) -> bool {
        self.wheelset_owed(work) && self.wheelset_shortfall().is_empty()
    }

    fn shortfall_words(&self, short: &[(Id, usize, usize)]) -> String {
        short
            .iter()
            .map(|&(r, stored, kg)| {
                format!(
                    "{} (the store has {stored} kg; the wheelset takes {kg} kg)",
                    self.s.data.resources[r].name
                )
            })
            .collect::<Vec<_>>()
            .join(" and ")
    }

    /// At the end of a Cooperative shift, the worker makes the commissioned
    /// wheelset from the store's cable and shelves it in the dispatch cabinet,
    /// or reports once a day which input is missing. Returns whether the shift
    /// went on the wheelset.
    pub(super) fn make_commission_wheelset(&mut self, i: Id, work: Id) -> bool {
        if !self.wheelset_owed(work) {
            return false;
        }
        let short = self.wheelset_shortfall();
        let today = self.s.clock.now / 1440;
        if !short.is_empty() {
            if self.s.cart_freight.as_ref().unwrap().short_day != Some(today) {
                self.s.cart_freight.as_mut().unwrap().short_day = Some(today);
                let detail = format!(
                    "could not make the Workshop’s wheelset: short of {}. The repair bench stays waiting",
                    self.shortfall_words(&short)
                );
                self.supplier_news(i, "short", detail);
            }
            return false;
        }
        let Some((part, cabinet, shop)) = (|| {
            let data = &self.s.data;
            Some((
                data.item_id(WHEELS)?,
                data.containers
                    .iter()
                    .position(|c| c.key == "reach-fishery-cabinet")?,
                Stations::find(data)?.shop,
            ))
        })() else {
            return false;
        };
        let mut used = Vec::new();
        for (key, kg) in WHEELSET_INPUTS {
            if let Some(r) = self.s.data.resources.iter().position(|r| r.key == key) {
                self.s.resources[r].stored -= kg;
                used.push(format!("{kg} kg of {}", self.s.data.resources[r].name));
            }
        }
        let serial = self.spawn_object(part, Owner::Workplace(shop), Place::Stored(cabinet));
        let name = self.s.data.people[i].name.clone();
        self.log_object_made(
            i,
            serial,
            format!("{name} made the Workshop’s cart wheelset at the Cooperative"),
        );
        let now = self.s.clock.now;
        let c = self.s.cart_freight.as_mut().unwrap();
        c.wheelset = serial;
        c.made = Some((i, now));
        let opening = c.opening;
        let dispatch = if now < opening {
            " It waits in the dispatch cabinet until 11:00"
        } else {
            " It is in the dispatch cabinet for the Harbor collector"
        };
        self.supplier_news(
            i,
            "made",
            format!(
                "made the Workshop’s cart wheelset from {}.{dispatch}",
                used.join(" and ")
            ),
        );
        true
    }

    /// News about the Cooperative's leg of the commission, filed under its order.
    fn supplier_news(&mut self, i: Id, kind: &str, detail: String) {
        if let Some(c) = &self.s.cart_freight {
            let line = self.s.orders[c.supplier_order];
            self.log(
                i,
                "cart-assembly",
                kind,
                None,
                detail,
                Payload::Freight {
                    order: c.supplier_order as u64 + 1,
                    to: line.station,
                },
                vec![],
            );
            self.pin_cart_freight_event();
        }
    }

    pub(super) fn cart_order_news(&mut self, i: Id, kind: &str, detail: String) {
        if let Some(c) = &self.s.cart_freight {
            let line = self.s.orders[c.workshop_order];
            self.log(
                i,
                "cart-assembly",
                kind,
                None,
                detail,
                Payload::Freight {
                    order: c.workshop_order as u64 + 1,
                    to: line.station,
                },
                vec![],
            );
            self.pin_cart_freight_event();
        }
    }

    pub fn cart_freight_events(&self) -> &[Event] {
        self.s
            .cart_freight
            .as_ref()
            .map_or(&[], |c| c.events.as_slice())
    }

    pub(super) fn pin_cart_freight_event(&mut self) {
        let (Some(c), Some(event)) = (&mut self.s.cart_freight, self.s.events.back()) else {
            return;
        };
        let order = match event.payload {
            Payload::Freight { order, .. } | Payload::Supply { order, .. } => order,
            _ => return,
        };
        if [c.supplier_order as u64 + 1, c.workshop_order as u64 + 1].contains(&order)
            && !c.events.iter().any(|e| {
                e.kind == event.kind
                    && e.system == event.system
                    && match e.payload {
                        Payload::Freight { order: key, .. }
                        | Payload::Supply { order: key, .. } => key == order,
                        _ => false,
                    }
            })
        {
            c.events.push(event.clone());
        }
    }

    pub(super) fn record_commission_haul(&mut self, i: Id, vehicle: Option<u32>, leg: HaulLeg) {
        let after = self.s.resources[leg.resource].stored;
        let Some(c) = self.s.cart_freight.as_mut() else {
            return;
        };
        if c.cart.is_none() || c.cart != vehicle || c.used {
            return;
        }
        c.used = true;
        c.first_load = Some(FirstLoad {
            hauler: i,
            resource: leg.resource,
            kg: leg.kg,
            trips: leg.trips,
            from: leg.from,
            to: leg.to,
            before: leg.before,
            after,
            at: self.s.clock.now,
            next_use: None,
        });
        let serial = vehicle.unwrap_or_default();
        let stone = self.s.data.resources[leg.resource].name.clone();
        let from = self.s.data.rooms[leg.from].name.clone();
        let to = self.s.data.rooms[leg.to].name.clone();
        let (kg, trips, before) = (leg.kg, leg.trips, leg.before);
        self.cart_order_news(
            i,
            "in-use",
            format!(
                "loaded {kg} kg of {stone} into the commissioned hand cart (#{serial}) at {from} and pulled it to {to} in {trips} trip(s)"
            ),
        );
        self.cart_order_news(
            i,
            "unloaded",
            format!(
                "unloaded the hand cart (#{serial}) at {to}: {stone} in the store went from {before} kg to {after} kg"
            ),
        );
    }

    /// The first craft to draw on the stock the cart's first load filled.
    pub(super) fn note_first_load_use(&mut self, i: Id, recipe: Id) {
        let Some(load) = self
            .s
            .cart_freight
            .as_ref()
            .and_then(|c| c.first_load.as_ref())
            .filter(|l| l.next_use.is_none())
        else {
            return;
        };
        let r = &self.s.data.recipes[recipe];
        let Some(kg) = r
            .inputs
            .iter()
            .find(|input| input.resource_id == load.resource)
            .map(|input| input.kg)
        else {
            return;
        };
        let (resource, to) = (load.resource, load.to);
        let detail = format!(
            "drew {kg} kg of {} from the {} store the hand cart had filled to make {} at {}; {} kg left there",
            self.s.data.resources[resource].name,
            self.s.data.rooms[to].name,
            self.s.data.items[r.output_item].name.to_lowercase(),
            self.s.data.rooms[r.work_room].name,
            self.s.resources[resource].stored,
        );
        let now = self.s.clock.now;
        if let Some(l) = self
            .s
            .cart_freight
            .as_mut()
            .and_then(|c| c.first_load.as_mut())
        {
            l.next_use = Some((i, recipe, now));
        }
        self.cart_order_news(i, "next-use", detail);
    }

    fn first_load_words(&self, load: &FirstLoad) -> String {
        let p = |i: Id| &self.s.data.people[i].name;
        let stone = &self.s.data.resources[load.resource].name;
        let mut words = format!(
            "{} hauled the cart’s first load, {} kg of {stone} in {} trip(s), from {} to {} at {:02}:{:02}; the store there went from {} kg to {} kg.",
            p(load.hauler),
            load.kg,
            load.trips,
            self.s.data.rooms[load.from].name,
            self.s.data.rooms[load.to].name,
            load.at % 1440 / 60,
            load.at % 60,
            load.before,
            load.after,
        );
        match load.next_use {
            Some((who, recipe, _)) => {
                let r = &self.s.data.recipes[recipe];
                words.push_str(&format!(
                    " {} then drew on it to make {}.",
                    p(who),
                    self.s.data.items[r.output_item].name.to_lowercase()
                ));
            }
            None => words.push_str(" No bench has drawn on it yet."),
        }
        words
    }

    pub fn cart_freight(&self) -> Option<CartFreight> {
        let c = self.s.cart_freight.as_ref()?;
        let source = self.s.orders[c.supplier_order];
        let line = self.s.orders[c.workshop_order];
        let st = Stations::find(&self.s.data)?;
        let fitter = &self.s.data.people[c.fitter].name;
        let maker = c.made.map(|(who, at)| {
            format!(
                "{} made it at the Cooperative bench at {:02}:{:02}. ",
                self.s.data.people[who].name,
                at % 1440 / 60,
                at % 60
            )
        });
        let (status, waiting) = if let Some(load) = &c.first_load {
            (self.first_load_words(load), false)
        } else if c.used {
            (
                "The basalt crew is hauling stone with the finished hand cart.".into(),
                false,
            )
        } else if c.cart.is_some() {
            ("The hand cart is built for the basalt crew.".into(), false)
        } else if let Some(wheel) = self.thing(c.wheelset) {
            match wheel.place {
                Place::Stored(_) if self.s.clock.now < c.opening => (
                    format!(
                        "{}The wheelset is in the Cooperative dispatch cabinet. Dispatch opens at 11:00.",
                        maker.unwrap_or_default()
                    ),
                    true,
                ),
                Place::Stored(_) if source.filled.is_none() => (
                    format!(
                        "{}The wheelset is at the Cooperative awaiting collection.",
                        maker.unwrap_or_default()
                    ),
                    true,
                ),
                Place::Stored(_) if line.filled.is_none() => (
                    if !self.road_open() {
                        "The wheelset is at the Harbor depot. High winds have closed the road."
                    } else if self.s.freight_truck_unavailable {
                        "The wheelset is at the Harbor depot. The utility cart is unavailable."
                    } else {
                        "The wheelset is at the Harbor depot awaiting the utility cart."
                    }
                    .into(),
                    true,
                ),
                Place::Carried(i) if line.filled.is_none() => {
                    let name = &self.s.data.people[i].name;
                    let where_to = &self.s.data.rooms[self.get(i).target].name;
                    (
                        format!("{name} has the wheelset and is taking it to {where_to}."),
                        true,
                    )
                }
                _ => (
                    format!(
                        "The wheelset has reached the Workshop. {fitter} can resume fitting the cart."
                    ),
                    false,
                ),
            }
        } else {
            let short = self.wheelset_shortfall();
            if short.is_empty() {
                (
                    "The Cooperative will make the wheelset from stored cable at its next bench shift."
                        .into(),
                    true,
                )
            } else {
                (
                    format!(
                        "The Cooperative cannot make the wheelset: it is short of {}.",
                        self.shortfall_words(&short)
                    ),
                    true,
                )
            }
        };
        let status = if waiting {
            format!("{status} {fitter} is waiting to fit it at the repair bench.")
        } else {
            status
        };
        Some(CartFreight {
            order: c.workshop_order as u64 + 1,
            supplier_order: c.supplier_order as u64 + 1,
            supplier: source.depot,
            depot: line.depot,
            workshop: line.station,
            bench: st.bench,
            fitter: c.fitter,
            finished_cart: c.cart,
            status,
        })
    }

    pub(super) fn validate_cart_assembly(state: &State) -> Result<(), String> {
        if let Some([inspector, fitter]) = state.cart_assembly {
            let valid_worker = |id| {
                state.data.people.get(id).is_some_and(|p: &Person| {
                    p.machine.is_none() && state.data.rooms[p.job].key == "reach-workshop"
                })
            };
            if inspector == fitter || !valid_worker(inspector) || !valid_worker(fitter) {
                return Err("invalid Reach cart commission crew".into());
            }
        }
        if let Some(batch) = &state.cart_batch {
            let parts: BTreeSet<_> = batch.pairs.iter().flatten().copied().collect();
            if batch.round > batch.pairs.len()
                || (batch.round < batch.pairs.len()) != state.cart_assembly.is_some()
                || state.cart_freight.is_some()
                || parts.len() != batch.pairs.len() * 2
                || parts.iter().any(|part| *part >= state.thing_next)
                || batch.baseline.len() > 2
                || batch.known.keys().any(|&id| id >= state.data.people.len())
            {
                return Err("invalid repeated Reach cart orders".into());
            }
        }
        if let Some(c) = &state.cart_freight {
            let key = |id| state.data.rooms.get(id).map(|r: &Room| r.key.as_str());
            let wheel = state.data.item_id(WHEELS);
            let leg = |id, from, to| {
                state.orders.get(id).is_some_and(|o: &Order| {
                    Some(o.part) == wheel
                        && key(o.depot) == Some(from)
                        && key(o.station) == Some(to)
                })
            };
            let worker = |i: Id, room| {
                state
                    .data
                    .people
                    .get(i)
                    .is_some_and(|p| p.machine.is_none() && key(p.job) == Some(room))
            };
            if !leg(c.supplier_order, "reach-cooperative", "reach-harbor")
                || !leg(c.workshop_order, "reach-harbor", "reach-workshop")
                || !worker(c.collector, "reach-harbor")
                || !worker(c.driver, "reach-workshop")
                || !worker(c.fitter, "reach-workshop")
                || c.driver == c.fitter
                || (state.cart_assembly.is_none() && c.cart.is_none())
            {
                return Err("invalid Reach cart freight commission".into());
            }
        }
        Ok(())
    }

    fn cart_piece(&self, key: &str, place: Place, shop: Id) -> Option<u32> {
        let item = self.s.data.item_id(key)?;
        self.things_at(place).into_iter().find(|&serial| {
            self.thing(serial).is_some_and(|r| {
                r.item == Some(item) && r.owner == Owner::Workplace(shop) && r.loan.is_none()
            })
        })
    }

    fn cart_input(&self, key: &str, place: Place, shop: Id) -> Option<u32> {
        let Some(batch) = &self.s.cart_batch else {
            return self.cart_piece(key, place, shop);
        };
        let serial = batch.pairs.get(batch.round)?[usize::from(key == WHEELS)];
        self.thing(serial)
            .filter(|r| r.place == place && r.owner == Owner::Workplace(shop) && r.loan.is_none())
            .map(|r| r.serial)
    }

    fn sound_cart_piece(&self, serial: u32) -> bool {
        self.thing(serial).is_some_and(|r| {
            r.item.is_some_and(|item| {
                let expected = self.s.data.items[item].uses as i32;
                r.left >= expected / 2
            }) && r.defects.is_empty()
        })
    }

    /// The current reason that the assembly bench is idle with a deck on it.
    pub fn cart_assembly_shortage(&self) -> Option<&'static str> {
        self.s.cart_assembly?;
        let st = Stations::find(&self.s.data)?;
        let bench = Place::Room(st.bench);
        let deck = self.cart_input(DECK, bench, st.shop)?;
        if !self.sound_cart_piece(deck) {
            return Some("The cart deck is too worn to fit.");
        }
        if self.s.cart_batch.as_ref().is_some_and(|batch| {
            batch.combined
                && self.s.cart_assembly.is_some_and(|[_, fitter]| {
                    self.cart_input(WHEELS, Place::Carried(fitter), st.shop)
                        .is_some()
                })
        }) {
            return None;
        }
        match self.cart_input(WHEELS, bench, st.shop) {
            Some(wheels) if self.sound_cart_piece(wheels) => None,
            Some(_) => Some("The wheelset is too worn to fit."),
            None => Some("The repair bench is waiting for a compatible wheelset."),
        }
    }

    fn cart_step(&self, i: Id) -> Option<(Id, Step)> {
        let [inspector, fitter] = self.s.cart_assembly?;
        if i != inspector && i != fitter {
            return None;
        }
        let st = Stations::find(&self.s.data)?;
        let batch = self.s.cart_batch.as_ref();
        let stored = if batch.is_some() {
            Place::Room(st.shop)
        } else {
            Place::Stored(st.cabinet)
        };
        let held = Place::Carried(i);
        let bench = Place::Room(st.bench);
        let inspect = Place::Room(st.prep);
        let piece = |key, place| self.cart_input(key, place, st.shop);
        let ready_deck = piece(DECK, inspect).filter(|_| self.get(inspector).room != st.prep);
        let standby = batch.map(|_| (st.shop, Step::Standby));
        if i == inspector {
            if let Some(deck) = piece(DECK, held) {
                return Some((st.prep, Step::Stage(deck)));
            }
            if self.get(i).room == st.prep {
                return Some((st.shop, Step::ClearPrep));
            }
            return piece(DECK, stored)
                .filter(|&deck| self.can_hold(i, deck))
                .map(|deck| (st.shop, Step::Take(deck)))
                .or(standby);
        }
        let finished = |place| {
            if let Some(batch) = batch {
                return batch
                    .output
                    .filter(|&cart| self.thing(cart).is_some_and(|r| r.place == place));
            }
            self.cart_piece(CART, place, st.shop)
        };
        if let Some(cart) = finished(held) {
            return Some((st.shop, Step::Deliver(cart)));
        }
        if let Some(cart) = finished(bench).filter(|&cart| self.can_hold(i, cart)) {
            return Some((st.bench, Step::Take(cart)));
        }
        if let Some(batch) = batch {
            if let Some(deck) = piece(DECK, held) {
                return Some((st.bench, Step::Stage(deck)));
            }
            if batch.attempt.is_some() && !batch.combined && piece(WHEELS, held).is_some() {
                return Some((st.prep, Step::LoadTogether(batch.pairs[batch.round][0])));
            }
        }
        if let Some(part) = piece(WHEELS, held).or_else(|| piece(DECK, held)) {
            return Some((st.bench, Step::Stage(part)));
        }
        let wheelset = if let Some(c) = &self.s.cart_freight {
            self.s.orders[c.workshop_order].filled.and_then(|_| {
                self.thing(c.wheelset).filter(|r| {
                    matches!(r.place, Place::Stored(box_) if self.s.data.containers[box_].room == Some(st.shop))
                }).map(|r| r.serial)
            })
        } else if batch.is_none() || ready_deck.is_some() {
            piece(WHEELS, stored)
        } else {
            None
        };
        if let Some(wheels) = wheelset.filter(|&wheels| self.can_hold(i, wheels)) {
            return Some((st.shop, Step::Take(wheels)));
        }
        if let Some(deck) = ready_deck.filter(|&deck| self.can_hold(i, deck)) {
            return Some((st.prep, Step::Take(deck)));
        }
        let Some(deck) = piece(DECK, bench) else {
            return standby;
        };
        if let Some(c) = &self.s.cart_freight
            && self.s.orders[c.workshop_order].filled.is_none()
            && !c.reassigned
        {
            return Some((st.shop, Step::Reassign));
        }
        let parts = [deck, piece(WHEELS, bench)?];
        parts
            .iter()
            .all(|&serial| self.sound_cart_piece(serial))
            .then_some((st.bench, Step::Join(parts)))
    }

    pub(super) fn cart_plan(&self, i: Id) -> Option<Plan> {
        let (to, _) = self.cart_step(i)?;
        Some(Plan {
            why: None,
            packed: None,
            errand: None,
            chore: None,
            visit: None,
            act: Personal,
            to,
            peer: None,
            score: 0,
        })
    }

    pub(super) fn start_cart_step(&mut self, i: Id, plan: &Plan) -> bool {
        if plan.why.as_ref().is_none_or(|w| w.provider != ASSEMBLY) {
            return false;
        }
        let Some((_, step)) = self.cart_step(i).filter(|(to, _)| *to == plan.to) else {
            self.start(i, Wait, plan.to, 5);
            return true;
        };
        let st = Stations::find(&self.s.data).unwrap();
        let mut minutes = 3;
        match step {
            Step::Take(serial) => {
                let taken = match self.thing(serial).unwrap().place {
                    Place::Stored(c) => self.take_thing(i, serial, c),
                    _ => self.pick_up(i, serial),
                };
                if taken {
                    let name = self.things.name(serial);
                    let lift =
                        self.cart_news(i, "lift", format!("picked up the {name}"), &[serial], None);
                    self.begin_cart_method(i, serial, lift);
                }
            }
            Step::Stage(serial) => {
                if self.set_down(i, serial) {
                    let name = self.things.name(serial);
                    let room = &self.s.data.rooms[plan.to].name;
                    let staged = self.cart_news(
                        i,
                        "stage",
                        format!("set the {name} on the {room}"),
                        &[serial],
                        None,
                    );
                    if plan.to == st.prep
                        && let Some(batch) = &mut self.s.cart_batch
                    {
                        batch.inspection = Some((i, staged));
                    }
                    if let Some(reason) = self.cart_assembly_shortage() {
                        self.cart_news(
                            i,
                            "blocked",
                            format!("left the cart assembly idle. {reason}"),
                            &[serial],
                            None,
                        );
                    }
                    minutes = if plan.to == st.prep { 18 } else { 35 };
                }
            }
            Step::LoadTogether(deck) => {
                if self.pick_up(i, deck) {
                    let lift = self.cart_news(
                        i,
                        "lift",
                        "picked up the inspected deck with the wheelset still in hand".into(),
                        &[deck],
                        None,
                    );
                    self.s.cart_batch.as_mut().unwrap().combined = true;
                    self.cart_method_news(
                        i,
                        "together",
                        None,
                        "picked up both parts for one trip to the repair bench".into(),
                        vec![lift],
                    );
                } else {
                    self.drop_cart_method(i, "could not lift the inspected deck alongside the wheelset. The parts will go to the bench separately");
                    minutes = 8;
                }
            }
            Step::Standby => minutes = 5,
            Step::ClearPrep => {}

            Step::Reassign => {
                self.s.cart_freight.as_mut().unwrap().reassigned = true;
                self.cart_order_news(i, "shift", "switched to regular Workshop work while the repair bench waits for the wheelset".into());
                self.run_activity_plan(
                    i,
                    Plan {
                        act: Work,
                        why: None,
                        ..plan.clone()
                    },
                );
                return true;
            }
            Step::Join(parts) => {
                // Recomputed at arrival from live stock. Consume both serials
                // and create the output in the same clock action.
                for serial in parts {
                    self.things.remove(serial);
                }
                let item = self.s.data.item_id(CART).unwrap();
                let cart =
                    self.spawn_object(item, Owner::Workplace(st.shop), Place::Room(st.bench));
                if let Some(c) = &mut self.s.cart_freight {
                    c.cart = Some(cart);
                }
                self.s.stats.crafted += 1;
                if let Some(batch) = &mut self.s.cart_batch {
                    batch.output = Some(cart);
                }
                let joined = self.cart_news(
                    i,
                    "join",
                    "joined the cart deck and wheelset".into(),
                    &parts,
                    Some(cart),
                );
                self.review_cart_method(i, joined);
                minutes = 20;
            }
            Step::Deliver(cart) => {
                if self.put_thing(i, cart, st.cabinet) || self.set_down(i, cart) {
                    let delivered = self.cart_news(
                        i,
                        "deliver",
                        "put the assembled hand cart into service for the basalt crew".into(),
                        &[],
                        Some(cart),
                    );
                    self.finish_cart_order(i, delivered);
                }
            }
        }
        self.start(i, Wait, plan.to, minutes);
        true
    }

    fn cart_method_news(
        &mut self,
        i: Id,
        kind: &str,
        peer: Option<Id>,
        detail: String,
        parents: Vec<u64>,
    ) -> u64 {
        let batch = self.s.cart_batch.as_ref().unwrap();
        let parts = batch.pairs[batch.round];
        self.log(
            i,
            METHOD,
            kind,
            peer,
            format!("{} {detail}", self.s.data.people[i].name),
            Payload::CartMethod { parts },
            parents,
        )
    }

    fn begin_cart_method(&mut self, i: Id, serial: u32, lift: u64) {
        let Some(batch) = &self.s.cart_batch else {
            return;
        };
        if batch.pairs[batch.round][1] != serial {
            return;
        }
        let known = batch.known.get(&i).copied();
        let experimenting = !batch.control && !batch.tried && batch.baseline.len() == 2;
        let attempt = if experimenting || known.is_some() {
            let (kind, reasons, detail) = if let Some(known) = known {
                (
                    "repeat",
                    vec![known, lift],
                    "set out to collect both cart parts before going to the repair bench",
                )
            } else {
                let mut reasons: Vec<_> = batch.baseline.iter().map(|&(_, event)| event).collect();
                reasons.push(lift);
                (
                    "try",
                    reasons,
                    "had to go back for the deck on two carts. This time they will collect both parts before going to the repair bench",
                )
            };
            Some(self.cart_method_news(i, kind, None, detail.into(), reasons))
        } else {
            None
        };
        let batch = self.s.cart_batch.as_mut().unwrap();
        batch.tried |= experimenting;
        batch.started = Some(self.s.clock.now);
        batch.attempt = attempt;
    }

    fn drop_cart_method(&mut self, i: Id, detail: &str) {
        let batch = self.s.cart_batch.as_mut().unwrap();
        let remembered = batch.known.remove(&i);
        let attempt = batch.attempt.take();
        batch.combined = false;
        self.cart_method_news(
            i,
            if remembered.is_some() {
                "dropped"
            } else {
                "failed"
            },
            None,
            detail.into(),
            attempt.into_iter().chain(remembered).collect(),
        );
    }

    fn review_cart_method(&mut self, i: Id, joined: u64) {
        let Some(batch) = &self.s.cart_batch else {
            return;
        };
        let Some(start) = batch.started else { return };
        let elapsed = self.s.clock.now - start;
        if batch.baseline.len() < 2 {
            let event = self.cart_method_news(
                i, "extra-trip", None,
                format!("staged the wheelset, then went back for the inspected deck. Getting both parts to the bench and fitting them took {elapsed} minutes"),
                vec![joined],
            );
            self.s
                .cart_batch
                .as_mut()
                .unwrap()
                .baseline
                .push((elapsed, event));
        } else if let Some(attempt) = batch.attempt {
            let baseline = batch
                .baseline
                .iter()
                .map(|&(minutes, _)| minutes)
                .min()
                .unwrap();
            let saved = baseline.saturating_sub(elapsed);
            if !batch.combined || saved < MINIMUM_SAVING {
                self.drop_cart_method(
                    i,
                    "saved too little time with the combined load and went back to separate trips",
                );
                return;
            }
            let already_known = batch.known.contains_key(&i);
            let outcome = self.cart_method_news(
                i,
                if already_known { "reused" } else { "kept" },
                None,
                format!("brought both parts to the repair bench in one trip and fitted the cart. That took {elapsed} minutes, {saved} fewer than the best separate run"),
                vec![attempt, joined],
            );
            let batch = self.s.cart_batch.as_mut().unwrap();
            if already_known {
                batch.demonstrated = Some(outcome);
            } else {
                batch.known.insert(i, outcome);
            }
        }
    }

    fn finish_cart_order(&mut self, i: Id, delivered: u64) {
        let Some(batch) = &self.s.cart_batch else {
            self.s.cart_assembly = None;
            return;
        };
        let [inspector, _] = self.s.cart_assembly.unwrap();
        let room = self.get(i).room;
        // The inspector handled this order's deck. At delivery the two can
        // compare how it traveled while both are at the finished cart.
        let lesson = batch.demonstrated.filter(|_| {
            !batch.known.contains_key(&inspector)
                && batch.round + 1 < batch.pairs.len()
                && self
                    .apprentice_peer(i, room, |p| {
                        p == inspector && !matches!(self.get(p).act, Travel | Sleep)
                    })
                    .is_some()
        });
        if let Some(demonstration) = lesson
            && let Some((helper, inspection)) = batch.inspection
            && helper == inspector
        {
            let teacher = &self.s.data.people[i].name;
            let observed = self.cart_method_news(
                inspector, "shown", Some(i),
                format!("helped prepare the deck and went over the one-trip route with {teacher} beside the finished cart"),
                vec![inspection, demonstration, delivered],
            );
            self.remember(
                inspector,
                observed,
                "Collect the inspected deck before taking the wheelset to the repair bench".into(),
            );
            self.s
                .cart_batch
                .as_mut()
                .unwrap()
                .known
                .insert(inspector, observed);
            self.s.cart_assembly = Some([i, inspector]);
        }
        let batch = self.s.cart_batch.as_mut().unwrap();
        batch.round += 1;
        batch.started = None;
        batch.attempt = None;
        batch.combined = false;
        batch.inspection = None;
        batch.last_delivery = batch.output.take();
        batch.demonstrated = None;
        if batch.round == batch.pairs.len() {
            self.s.cart_assembly = None;
        }
    }

    fn cart_news(
        &mut self,
        i: Id,
        kind: &str,
        action: String,
        parts: &[u32],
        cart: Option<u32>,
    ) -> u64 {
        self.cart_order_news(i, kind, action.clone());
        self.log(
            i,
            "cart-assembly",
            kind,
            None,
            format!("{} {action}", self.s.data.people[i].name),
            Payload::CartAssembly {
                parts: parts.to_vec(),
                cart,
            },
            vec![],
        )
    }
}

#[test]
fn cart_commission_uses_both_parts_and_survives_resume() {
    let mut sim = Sim::cart_assembly_scene(42, false);
    let st = Stations::find(&sim.s.data).unwrap();
    let deck = sim
        .cart_piece(DECK, Place::Stored(st.cabinet), st.shop)
        .unwrap();
    let wheels = sim
        .cart_piece(WHEELS, Place::Stored(st.cabinet), st.shop)
        .unwrap();
    let mut resumed = false;
    let cart = loop {
        assert!(sim.s.clock.now < 2880, "cart assembly did not finish");
        sim.advance(sim.s.clock.now + 1);
        let separate_benches = sim
            .thing(deck)
            .is_some_and(|r| r.place == Place::Room(st.prep))
            && sim
                .thing(wheels)
                .is_some_and(|r| r.place == Place::Room(st.bench));
        if !resumed && separate_benches {
            let (state, agents) = sim.snapshot();
            sim = Sim::restore(state, agents).unwrap();
            resumed = true;
        }
        if let Some(cart) = sim.cart_piece(CART, Place::Room(st.bench), st.shop) {
            break cart;
        }
    };
    assert!(resumed);
    assert!(sim.thing(deck).is_none() && sim.thing(wheels).is_none());
    while !matches!(sim.thing(cart).unwrap().place, Place::Carried(i) if sim.get(i).act == Travel) {
        assert!(sim.s.clock.now < 2880, "cart was not picked up");
        sim.advance(sim.s.clock.now + 1);
    }
    let (state, agents) = sim.snapshot();
    let mut sim = Sim::restore(state, agents).unwrap();
    let cart_item = sim.s.data.item_id(CART).unwrap();
    let hauled_by_cart = |sim: &Sim| {
        sim.s.events.iter().any(|event| {
            matches!(event.payload, Payload::Haul { vehicle: Some(item), kg, .. }
            if item == cart_item && kg > 0)
        })
    };
    while !hauled_by_cart(&sim) {
        assert!(
            sim.s.clock.now < 7 * 1440,
            "assembled cart never hauled basalt"
        );
        sim.advance(sim.s.clock.now + 15);
    }
    assert!(sim.thing(cart).unwrap().left < sim.s.data.items[cart_item].uses as i32);
    assert!(sim.thing(deck).is_none() && sim.thing(wheels).is_none());
    assert!(sim.s.cart_assembly.is_none());
    assert_eq!(
        sim.things()
            .iter()
            .filter(|r| r.item == Some(cart_item))
            .count(),
        1
    );

    let mut control = Sim::cart_assembly_scene(42, true);
    control.advance(2880);
    assert_eq!(control.thing(deck).unwrap().place, Place::Room(st.bench));
    assert!(control.thing(wheels).is_none());
    assert!(
        control
            .cart_assembly_shortage()
            .unwrap()
            .contains("wheelset")
    );
    let (state, agents) = control.snapshot();
    let mut control = Sim::restore(state, agents).unwrap();
    control.advance(4320);
    assert!(!control.things().iter().any(|r| r.item == Some(cart_item)));
    assert!(!hauled_by_cart(&control));
    assert_eq!(control.thing(deck).unwrap().place, Place::Room(st.bench));

    let (mut worn_state, worn_agents) = Sim::cart_assembly_scene(42, false).snapshot();
    worn_state
        .things
        .iter_mut()
        .find(|r| r.serial == wheels)
        .unwrap()
        .left = 1;
    let mut worn = Sim::restore(worn_state, worn_agents).unwrap();
    worn.advance(2880);
    assert_eq!(worn.thing(wheels).unwrap().place, Place::Room(st.bench));
    assert_eq!(
        worn.cart_assembly_shortage(),
        Some("The wheelset is too worn to fit.")
    );
    assert!(!worn.things().iter().any(|r| r.item == Some(cart_item)));
}

/// Other benches drawing on the shared cable store must not spend the owed
/// wheelset's share; that is what kept the Cooperative from ever making it.
#[test]
fn owed_wheelset_holds_its_cable_back_from_other_benches() {
    let mut sim = Sim::cart_freight_scene(42, false);
    let (cable, coop, snips) = {
        let data = &sim.s.data;
        (
            data.resources
                .iter()
                .position(|r| r.key == "salvaged-cable")
                .unwrap(),
            data.rooms
                .iter()
                .position(|r| r.key == "reach-cooperative")
                .unwrap(),
            data.recipes
                .iter()
                .position(|r| r.key == "wire-snips")
                .unwrap(),
        )
    };
    let kg = WHEELSET_INPUTS[0].1;
    let daily = sim.s.data.resources[cable].daily_use;
    let snips_kg = sim.s.data.recipes[snips]
        .inputs
        .iter()
        .find(|input| input.resource_id == cable)
        .unwrap()
        .kg;
    // Exactly what the wheelset needs above the daily reserve: without the
    // hold, the Relay Yard could cut wire snips from it first.
    sim.s.resources[cable].stored = kg + daily;
    assert!(kg + daily >= snips_kg + daily);
    assert_eq!(sim.commission_reserve(cable), kg);
    assert!(sim.commission_wheelset_ready(coop));
    assert!(!sim.recipe_ready(&sim.s.data.recipes[snips]));
    // Once the Cooperative has made the wheelset, the cable is spare again.
    let now = sim.s.clock.now;
    sim.s.cart_freight.as_mut().unwrap().made = Some((0, now));
    assert_eq!(sim.commission_reserve(cable), 0);
    assert!(!sim.commission_wheelset_ready(coop));
}

#[test]
fn reach_freight_commission_tracks_one_wheelset_until_the_cart_hauls() {
    let (mut state, agents) = Sim::cart_freight_scene(42, false).snapshot();
    let placeholder = state.cart_freight.clone().unwrap();
    state.freight_truck_unavailable = true;
    let mut sim = Sim::restore(state, agents).unwrap();
    let st = Stations::find(&sim.s.data).unwrap();
    // Nothing exists until a Cooperative shift makes it from stored cable.
    assert!(sim.thing(placeholder.wheelset).is_none());
    let cable = sim
        .s
        .data
        .resources
        .iter()
        .position(|r| r.key == "salvaged-cable")
        .unwrap();
    let before = sim.s.resources[cable].stored;
    while sim.s.cart_freight.as_ref().unwrap().made.is_none() {
        assert!(
            sim.s.clock.now < 1440,
            "the Cooperative never made the wheelset"
        );
        sim.advance(sim.s.clock.now + 1);
    }
    let commission = sim.s.cart_freight.clone().unwrap();
    let (maker, _) = commission.made.unwrap();
    assert_eq!(
        sim.s.data.rooms[sim.s.data.people[maker].job].key,
        "reach-cooperative"
    );
    assert!(sim.s.resources[cable].stored <= before - WHEELSET_INPUTS[0].1);
    let wheel = sim.thing(commission.wheelset).unwrap();
    assert!(
        matches!(wheel.place, Place::Stored(c) if sim.s.data.containers[c].room == Some(sim.s.orders[commission.supplier_order].depot))
    );
    assert!(
        sim.s
            .events
            .iter()
            .any(|e| e.kind == "made" && e.actor == maker && e.system == "cart-assembly")
    );
    let order = commission.workshop_order as u64 + 1;
    let delayed = |sim: &Sim| {
        sim.s.events.iter().any(|e| {
            e.kind == "delayed"
                && matches!(e.payload, Payload::Freight { order: n, .. } if n == order)
        })
    };
    while !delayed(&sim) {
        assert!(sim.s.clock.now < 2880, "carrier never reported the delay");
        sim.advance(sim.s.clock.now + 1);
    }
    assert!(sim.s.cart_freight.as_ref().unwrap().reassigned);
    assert!(sim.cart_assembly_shortage().is_some());
    assert!(matches!(sim.thing(commission.wheelset).unwrap().place,
        Place::Stored(c) if sim.s.data.containers[c].room == Some(sim.s.orders[commission.workshop_order].depot)));
    let (mut state, agents) = sim.snapshot();
    state.freight_truck_unavailable = false;
    let mut sim = Sim::restore(state, agents).unwrap();
    while !sim.freight_fleet().iter().any(|trip| {
        trip.order == Some(order) && trip.stage == Some(FreightStage::Outbound) && trip.units == 1
    }) {
        assert!(sim.s.clock.now < 4320, "wheelset never went out by road");
        sim.advance(sim.s.clock.now + 1);
    }
    assert_eq!(
        sim.thing(commission.wheelset).unwrap().place,
        Place::Carried(commission.driver)
    );
    let (state, agents) = sim.snapshot();
    let mut sim = Sim::restore(state, agents).unwrap();
    let basalt = sim
        .s
        .data
        .resources
        .iter()
        .position(|r| r.key == "basalt")
        .unwrap();
    while !sim.s.cart_freight.as_ref().unwrap().used {
        assert!(sim.s.clock.now < 7 * 1440, "{}", {
            let commission = sim.s.cart_freight.as_ref().unwrap();
            let cart_place = commission
                .cart
                .and_then(|serial| sim.thing(serial))
                .map(|r| r.place);
            let stock = &sim.s.resources[basalt];
            let milestones: Vec<_> = sim
                .cart_freight_events()
                .iter()
                .map(|e| (e.time, &e.kind, &e.detail))
                .collect();
            format!(
                "cart never hauled basalt: cart {:?} at {cart_place:?}; {} kg cut, {} kg gathered ({} unreserved), {} kg stored; {} kg hauled across all resources; milestones {milestones:?}",
                commission.cart,
                sim.s.stats.harvested[basalt],
                stock.gathered,
                sim.unreserved_harvest(basalt),
                stock.stored,
                sim.s.stats.hauled,
            )
        });
        sim.advance(sim.s.clock.now + 5);
    }
    // The same cart carried the load and emptied it into a real store.
    let load = sim
        .s
        .cart_freight
        .as_ref()
        .unwrap()
        .first_load
        .clone()
        .unwrap();
    let cart = sim.s.cart_freight.as_ref().unwrap().cart.unwrap();
    assert_eq!(sim.s.data.resources[load.resource].key, "basalt");
    assert_eq!(load.after, load.before + load.kg);
    assert!(load.kg > 0 && load.from != load.to);
    let pinned = |sim: &Sim, kind: &str| {
        sim.cart_freight_events()
            .iter()
            .any(|e| e.kind == kind && e.detail.contains(&format!("#{cart}")))
    };
    assert!(pinned(&sim, "in-use") && pinned(&sim, "unloaded"));
    assert!(sim.cart_freight().unwrap().status.contains(&format!(
        "went from {} kg to {} kg",
        load.before, load.after
    )));
    let (state, agents) = sim.snapshot();
    let mut sim = Sim::restore(state, agents).unwrap();
    while sim
        .s
        .cart_freight
        .as_ref()
        .unwrap()
        .first_load
        .as_ref()
        .unwrap()
        .next_use
        .is_none()
    {
        assert!(sim.s.clock.now < 14 * 1440, "no bench drew on the stone");
        sim.advance(sim.s.clock.now + 15);
    }
    assert!(
        sim.cart_freight_events()
            .iter()
            .any(|e| e.kind == "next-use" && e.detail.contains("basalt"))
    );
    assert!(
        sim.cart_freight()
            .unwrap()
            .status
            .contains("then drew on it")
    );
    assert!(sim.thing(commission.wheelset).is_none());
    assert!(sim.s.orders[commission.workshop_order].filled.is_some());
    assert!(
        sim.cart_piece(DECK, Place::Room(st.bench), st.shop)
            .is_none()
    );
    assert_eq!(
        sim.things()
            .iter()
            .filter(|r| r.item == sim.s.data.item_id(CART))
            .count(),
        1
    );
    // Same order with no cable at the Cooperative: no wheelset appears, the
    // Cooperative says why, and the repair bench keeps waiting.
    let mut control = Sim::cart_freight_scene(42, true);
    control.advance(2880);
    assert!(control.s.cart_freight.as_ref().unwrap().made.is_none());
    assert!(
        !control
            .things()
            .iter()
            .any(|r| r.item == control.s.data.item_id(WHEELS))
    );
    assert!(
        control
            .cart_freight_events()
            .iter()
            .any(|e| e.kind == "short"
                && e.detail.contains("salvaged cable")
                && control.s.data.rooms[control.s.data.people[e.actor].job].key
                    == "reach-cooperative")
    );
    assert!(
        control
            .cart_freight()
            .unwrap()
            .status
            .contains("short of salvaged cable")
    );
    assert!(control.cart_assembly_shortage().is_some());
    assert!(control.s.orders[commission.supplier_order].filled.is_none());
    assert!(control.s.orders[commission.workshop_order].filled.is_none());
    assert!(
        control
            .s
            .cart_freight
            .as_ref()
            .unwrap()
            .first_load
            .is_none()
    );
    assert!(
        !control
            .cart_freight_events()
            .iter()
            .any(|e| e.kind == "unloaded")
    );
    assert!(
        !control
            .things()
            .iter()
            .any(|r| r.item == control.s.data.item_id(CART))
    );
}

#[test]
fn cart_method_changes_real_staging_and_requires_an_encounter() {
    fn run(control: bool) -> (Sim, Vec<Event>) {
        let mut sim = Sim::cart_method_scene(42, control);
        let mut seen = sim.s.stats.events;
        let mut events = Vec::new();
        let mut resumed = false;
        while sim.s.cart_assembly.is_some() {
            assert!(sim.s.clock.now < 1440, "{events:#?}");
            sim.advance(sim.s.clock.now + 1);
            events.extend(
                sim.s
                    .events
                    .iter()
                    .filter(|e| {
                        e.id > seen && matches!(e.system.as_str(), METHOD | "cart-assembly")
                    })
                    .cloned(),
            );
            seen = sim.s.stats.events;
            if !resumed && sim.s.cart_batch.as_ref().unwrap().combined {
                let (state, agents) = sim.snapshot();
                sim = Sim::restore(state, agents).unwrap();
                resumed = true;
            }
        }
        assert_eq!(resumed, !control);
        (sim, events)
    }

    let (learned, log) = run(false);
    let (control, old_log) = run(true);
    let order = learned.s.cart_batch.as_ref().unwrap();
    assert_eq!(order.pairs, control.s.cart_batch.as_ref().unwrap().pairs);
    let bench = Stations::find(&learned.s.data).unwrap().bench;
    let staging = |events: &[Event], pair: [u32; 2]| -> Vec<u32> {
        events
            .iter()
            .filter_map(|event| match &event.payload {
                Payload::CartAssembly { parts, .. }
                    if event.kind == "stage"
                        && event.room == bench
                        && parts.len() == 1
                        && pair.contains(&parts[0]) =>
                {
                    Some(parts[0])
                }
                _ => None,
            })
            .collect()
    };
    for (n, &pair) in order.pairs.iter().enumerate() {
        let [deck, wheels] = pair;
        assert_eq!(staging(&old_log, pair), [wheels, deck]);
        let expected = if n < 2 {
            [wheels, deck]
        } else {
            [deck, wheels]
        };
        assert_eq!(staging(&log, pair), expected);
        assert!(learned.thing(deck).is_none() && learned.thing(wheels).is_none());
    }

    let method = |kind: &str| {
        log.iter()
            .find(|e| e.system == METHOD && e.kind == kind)
            .unwrap()
    };
    let trial = method("try");
    assert_eq!(
        log.iter()
            .filter(|e| e.kind == "extra-trip" && trial.parents.contains(&e.id))
            .count(),
        2
    );
    let kept = method("kept");
    assert!(kept.parents.contains(&trial.id));
    let reused = method("reused");
    let lesson = method("shown");
    assert_eq!(lesson.peer, Some(kept.actor));
    assert_ne!(lesson.actor, kept.actor);
    assert!(lesson.parents.contains(&reused.id));
    assert!(log.iter().any(|event| event.kind == "stage"
        && event.actor == lesson.actor
        && lesson.parents.contains(&event.id)));
    assert!(log.iter().any(|event| event.kind == "repeat"
        && event.actor == lesson.actor
        && event.parents.contains(&lesson.id)
        && event.time > lesson.time));
    assert!(control.s.cart_batch.as_ref().unwrap().known.is_empty());

    // Fill the fitter's remaining slots before the first trial. A rejected
    // lift spends time at inspection and leaves the same two parts intact.
    for learned_already in [false, true] {
        let mut sim = Sim::cart_method_scene(42, false);
        let [_, fitter] = sim.s.cart_assembly.unwrap();
        let st = Stations::find(&sim.s.data).unwrap();
        let round = if learned_already { 3 } else { 2 };
        while sim.s.cart_batch.as_ref().unwrap().round < round {
            assert!(sim.s.clock.now < 1440);
            sim.advance(sim.s.clock.now + 1);
        }
        let [deck, wheels] = sim.s.cart_batch.as_ref().unwrap().pairs[round];
        let item = sim.s.data.item_id(DECK).unwrap();
        for _ in 0..(crate::objects::WORK_KIT - 1) {
            sim.spawn_object(item, Owner::Workplace(st.shop), Place::Carried(fitter));
        }
        let practice = sim.get(fitter).practice;
        let cart = sim.s.data.item_id(CART);
        let cart_count = |sim: &Sim| sim.things().iter().filter(|r| r.item == cart).count();
        let count = cart_count(&sim);
        let expected = if learned_already { "dropped" } else { "failed" };
        loop {
            assert!(sim.s.clock.now < 1440);
            sim.advance(sim.s.clock.now + 1);
            if sim
                .s
                .events
                .iter()
                .any(|e| e.system == METHOD && e.kind == expected)
            {
                break;
            }
        }
        assert_eq!(sim.get(fitter).act, Wait);
        assert_eq!(sim.get(fitter).room, st.prep);
        assert_eq!(sim.get(fitter).end - sim.s.clock.now, 8);
        assert_eq!(sim.thing(wheels).unwrap().place, Place::Carried(fitter));
        assert_eq!(sim.thing(deck).unwrap().place, Place::Room(st.prep));
        assert_eq!(sim.get(fitter).practice, practice);
        assert_eq!(cart_count(&sim), count);
        assert!(sim.s.cart_batch.as_ref().unwrap().known.is_empty());
    }
}
