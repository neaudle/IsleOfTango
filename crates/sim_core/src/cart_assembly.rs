//! A Reach hand cart commission. The order assigns workers; the objects'
//! identities and places determine what work remains, including after restore.
use super::*;

pub(super) const ASSEMBLY: &str = "cart assembly";
const DECK: &str = "cart-deck";
const WHEELS: &str = "cart-wheelset";
const CART: &str = "hand-cart";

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

#[derive(Clone, Copy)]
enum Step {
    Take(u32),
    Stage(u32),
    ClearPrep,
    Join([u32; 2]),
    Deliver(u32),
}

impl Sim {
    /// Opening stock for the same commission with or without a wheelset.
    pub fn cart_assembly_scene(seed: u64, missing_wheels: bool) -> Self {
        let (mut state, mut agents) = Self::initial_state(seed, VILLAGE);
        let stations = Stations::find(&state.data).expect("Reach workshop stations");
        let mut crew = state
            .data
            .people
            .iter()
            .filter(|p| p.job == stations.shop && p.machine.is_none());
        let workers = [crew.next().unwrap().id, crew.next().unwrap().id];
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
        let deck = self.cart_piece(DECK, bench, st.shop)?;
        if !self.sound_cart_piece(deck) {
            return Some("The cart deck is too worn to fit.");
        }
        match self.cart_piece(WHEELS, bench, st.shop) {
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
        let stored = Place::Stored(st.cabinet);
        let held = Place::Carried(i);
        let bench = Place::Room(st.bench);
        let inspect = Place::Room(st.prep);
        let piece = |key, place| self.cart_piece(key, place, st.shop);
        if i == inspector {
            if let Some(deck) = piece(DECK, held) {
                return Some((st.prep, Step::Stage(deck)));
            }
            if self.get(i).room == st.prep {
                return Some((st.shop, Step::ClearPrep));
            }
            return piece(DECK, stored)
                .filter(|&deck| self.can_hold(i, deck))
                .map(|deck| (st.shop, Step::Take(deck)));
        }
        if let Some(cart) = piece(CART, held) {
            return Some((st.shop, Step::Deliver(cart)));
        }
        if let Some(cart) = piece(CART, bench).filter(|&cart| self.can_hold(i, cart)) {
            return Some((st.bench, Step::Take(cart)));
        }
        if let Some(part) = piece(WHEELS, held).or_else(|| piece(DECK, held)) {
            return Some((st.bench, Step::Stage(part)));
        }
        if let Some(wheels) = piece(WHEELS, stored).filter(|&wheels| self.can_hold(i, wheels)) {
            return Some((st.shop, Step::Take(wheels)));
        }
        if let Some(deck) = piece(DECK, inspect).filter(|&deck| self.can_hold(i, deck)) {
            // Let the inspector finish at the bench and clear the room first.
            if self.get(inspector).room != st.prep {
                return Some((st.prep, Step::Take(deck)));
            }
        }
        let parts = [piece(DECK, bench)?, piece(WHEELS, bench)?];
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
                    self.cart_news(i, "lift", format!("picked up the {name}"), &[serial], None);
                }
            }
            Step::Stage(serial) => {
                if self.set_down(i, serial) {
                    let name = self.things.name(serial);
                    let room = &self.s.data.rooms[plan.to].name;
                    self.cart_news(
                        i,
                        "stage",
                        format!("set the {name} on the {room}"),
                        &[serial],
                        None,
                    );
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
            Step::ClearPrep => {}
            Step::Join(parts) => {
                // Recomputed at arrival from live stock. Consume both serials
                // and create the output in the same clock action.
                for serial in parts {
                    self.things.remove(serial);
                }
                let item = self.s.data.item_id(CART).unwrap();
                let cart =
                    self.spawn_object(item, Owner::Workplace(st.shop), Place::Room(st.bench));
                self.s.stats.crafted += 1;
                self.cart_news(
                    i,
                    "join",
                    "joined the cart deck and wheelset".into(),
                    &parts,
                    Some(cart),
                );
                minutes = 20;
            }
            Step::Deliver(cart) => {
                if self.put_thing(i, cart, st.cabinet) || self.set_down(i, cart) {
                    self.s.cart_assembly = None;
                    self.cart_news(
                        i,
                        "deliver",
                        "put the assembled hand cart into service for the basalt crew".into(),
                        &[],
                        Some(cart),
                    );
                }
            }
        }
        self.start(i, Wait, plan.to, minutes);
        true
    }

    fn cart_news(&mut self, i: Id, kind: &str, action: String, parts: &[u32], cart: Option<u32>) {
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
        );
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
