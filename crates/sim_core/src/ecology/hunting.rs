//! The Bay's shared seasonal permit and the trip from meadow to larder.

use super::*;

const HABITAT: &str = "bay-upper-meadow";
const MEAL: &str = "meadow-hare-supper";
pub const HUNT: &str = "meadow hunt";
pub const RETURN: &str = "hare delivery";
const RESERVE: u32 = 12;
const PORTIONS: usize = 3;
const FIELD_MINUTES: u64 = 35;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MeadowHares {
    pub count: u32,
    /// One field outing across the Bay per week, including empty outings.
    permit_week: Option<u64>,
}

impl Default for MeadowHares {
    fn default() -> Self {
        Self {
            count: 22,
            permit_week: None,
        }
    }
}

fn season_open(day: u64) -> bool {
    (250..310).contains(&(day % 365))
}

impl MeadowHares {
    pub(super) fn renew(&mut self, doy: u64) {
        // Slow summer recruitment. Harvest depletion persists through autumn
        // and winter, and the habitat never recruits above its capacity.
        if (150..240).contains(&doy) && doy % 4 == 0 && (2..30).contains(&self.count) {
            self.count += 1;
        }
    }

    fn closure(&self, day: u64) -> Option<&'static str> {
        if !season_open(day) {
            Some("the season is closed")
        } else if self.count <= RESERVE {
            Some("the meadow hare count is too low")
        } else if self.permit_week == Some(day / 7) {
            Some("this week's permit has been used")
        } else {
            None
        }
    }
}

impl Sim {
    // Saves embed the item catalog. Append the new dish to older catalogs so
    // every existing item reference keeps its index.
    pub(crate) fn restore_hunt_item(state: &mut State, agents: &mut [Agent]) {
        if state.data.item_id(MEAL).is_some() || !state.data.rooms.iter().any(|r| r.key == HABITAT)
        {
            return;
        }
        let len = state.data.items.len();
        state.data.items.push(
            toml::from_str(include_str!(
                "../../../../content/items/meals/0177-meadow-hare-supper.toml"
            ))
            .expect("valid meadow hare meal"),
        );
        for inventory in state
            .container_inventory
            .iter_mut()
            .chain(agents.iter_mut().map(|a| &mut a.inventory))
        {
            if inventory.len() == len {
                inventory.push(ItemStack::default());
            }
        }
    }

    pub fn meadow_hunt_status(&self) -> Option<(Id, u32, &'static str)> {
        let room = self.s.data.rooms.iter().position(|r| r.key == HABITAT)?;
        let hares = &self.s.ecology.meadow_hares;
        let status = hares
            .closure(self.s.clock.now / 1440)
            .unwrap_or("a local permit is available");
        Some((room, hares.count, status))
    }

    fn hunt_weather(&self, i: Id) -> bool {
        let weather = self.weather();
        self.light() == Light::Day
            && !weather.fog
            && weather.wind_kmh < 42
            && storms::spell_at(self.s.seed, self.s.clock.now).is_none()
            && !self.vulnerable(i)
    }

    fn delivery_space(&self, i: Id) -> Option<(Id, Id)> {
        let item = self.s.data.item_id(MEAL)?;
        let larder = self.larder(self.s.data.people[i].home)?;
        (self.container_room_for(larder, Some(item)) >= PORTIONS).then_some((larder, item))
    }

    // Bay adults share the local permit. Keep the outing within walking
    // range of home and leave enough time to make the return in daylight.
    fn hunt_walk(&self, i: Id, room: Id) -> Option<Minute> {
        let p = &self.s.data.people[i];
        let here = self.get(i).room;
        let data = &self.s.data;
        let district = data.district(room);
        if p.machine.is_some()
            || !(18..65).contains(&p.age)
            || data.district(p.home) != district
            || data.district(here) != district
        {
            return None;
        }
        let out = self.walk_estimate(i, here, room)?;
        let back = self.walk_estimate(i, room, p.home)?;
        let time = self.s.clock.now % 1440;
        (out + back <= 150 && time + out + FIELD_MINUTES + back <= 16 * 60).then_some(out)
    }

    pub(crate) fn hunt_offer(&self, i: Id) -> Option<(Id, Minute)> {
        let now = self.s.clock.now;
        let a = self.get(i);
        if !(9..15).contains(&(now / 60 % 24))
            || a.hunt_attempt_day == Some(now / 1440)
            || a.hunt_cargo.is_some()
            || self.s.ecology.meadow_hares.closure(now / 1440).is_some()
        {
            return None;
        }
        let (room, _, _) = self.meadow_hunt_status()?;
        let walk = self.hunt_walk(i, room)?;
        let home = self.s.data.people[i].home;
        (self.hunt_weather(i)
            && self.meals_ready(home) < PORTIONS
            && self.delivery_space(i).is_some())
        .then_some((room, walk))
    }

    pub(crate) fn hunt_return(&self, i: Id) -> Option<Plan> {
        let a = self.get(i);
        a.hunt_cargo?;
        self.delivery_space(i)?;
        let home = self.s.data.people[i].home;
        let path = self.s.data.route_for(i, a.room, home)?;
        if let Some(&next) = path.first()
            && self.present[next].len() + self.reserved[next] >= self.s.data.rooms[next].capacity
        {
            return None;
        }
        Some(Plan {
            act: Personal,
            to: home,
            score: 0,
            peer: None,
            packed: None,
            errand: None,
            chore: None,
            visit: None,
            why: None,
        })
    }

    /// Recheck the shared permit and the route at each leg, then claim it on
    /// arrival. Decisions for the same minute may have seen the same permit.
    pub(crate) fn check_hunt_leg(&mut self, i: Id, room: Id) -> bool {
        let day = self.s.clock.now / 1440;
        self.edit(i).hunt_attempt_day = Some(day);
        let reason = self.s.ecology.meadow_hares.closure(day).or_else(|| {
            (self
                .meadow_hunt_status()
                .is_none_or(|(site, _, _)| site != room)
                || self.hunt_walk(i, room).is_none()
                || !self.hunt_weather(i))
            .then_some("the walk or weather has become too difficult")
        });
        if let Some(reason) = reason {
            self.hunt_empty(i, reason);
            self.start(i, Wait, self.get(i).room, 8);
            return false;
        }
        true
    }

    pub(crate) fn begin_hunt(&mut self, i: Id, plan: Plan) {
        self.s.ecology.meadow_hares.permit_week = Some(self.s.clock.now / 1440 / 7);
        self.start(i, Personal, plan.to, FIELD_MINUTES);
        let a = self.edit(i);
        a.session = None;
        a.activity_reason = plan.why.map(|reason| ActivityReason {
            hall_chair: None,
            act: Personal,
            start: a.start,
            reason,
        });
    }

    pub(crate) fn finish_hunt(&mut self, i: Id) {
        let day = self.s.clock.now / 1440;
        let before = self.s.ecology.meadow_hares.count;
        let reason = if !season_open(day) {
            Some("the season is closed")
        } else if before <= RESERVE {
            Some("the meadow hare count is too low")
        } else if !self.hunt_weather(i) {
            Some("conditions worsened")
        } else if draw(self.s.seed, 9720 + i, day) % 4 == 0 {
            Some("the outing came up empty")
        } else {
            None
        };
        if let Some(reason) = reason {
            self.hunt_empty(i, reason);
            return;
        }
        self.s.ecology.meadow_hares.count -= 1;
        let event = self.log(
            i, "hunting", "harvest", None,
            format!("{} is bringing a hare home from Upper Meadow. The meadow count fell from {before} to {}.", self.s.data.people[i].name, before - 1),
            Payload::MeadowHarvest { before, after: before - 1 },
            vec![],
        );
        self.edit(i).hunt_cargo = Some(event);
    }

    pub(crate) fn hunt_empty(&mut self, i: Id, reason: &str) {
        self.log(
            i,
            "hunting",
            "turned back",
            None,
            format!(
                "{} leaves the hunt empty-handed because {reason}.",
                self.s.data.people[i].name
            ),
            Payload::Failure,
            vec![],
        );
    }

    pub(crate) fn deliver_hunt(&mut self, i: Id) {
        let Some(harvest) = self.get(i).hunt_cargo else {
            return;
        };
        if self.get(i).room != self.s.data.people[i].home {
            return;
        }
        let Some((larder, item)) = self.delivery_space(i) else {
            return;
        };
        self.edit(i).hunt_cargo = None;
        self.s.container_inventory[larder][item].count += PORTIONS;
        self.log(i, "hunting", "delivery", None,
            format!("{} brought the hare home. Its meat made {PORTIONS} suppers for the household larder.", self.s.data.people[i].name),
            Payload::Item { item, container: Some(larder), quantity: PORTIONS, used: false },
            vec![harvest]);
    }
}

pub(crate) fn is_hunt(plan: &Plan) -> bool {
    plan.act == Personal && plan.why.as_ref().is_some_and(|why| why.provider == HUNT)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HuntStage {
    Outbound,
    InMeadow,
    CarryingHome,
}

impl Sim {
    pub fn hunt_stage(&self, i: Id) -> Option<HuntStage> {
        let a = self.get(i);
        if a.hunt_cargo.is_some() {
            Some(HuntStage::CarryingHome)
        } else if a.act == Travel && a.plan.as_ref().is_some_and(is_hunt) {
            Some(HuntStage::Outbound)
        } else if a.act == Personal
            && a.activity_reason
                .as_ref()
                .is_some_and(|active| active.reason.provider == HUNT)
        {
            Some(HuntStage::InMeadow)
        } else {
            None
        }
    }

    /// The same Bay household and starting population for the open and
    /// closed cases, with the sparse case at the conservation floor.
    pub fn meadow_hunt_scene(seed: u64, closed: bool, sparse: bool) -> (Self, Id) {
        let (mut state, mut agents) = Self::initial_state(seed, VILLAGE);
        let data = &state.data;
        let room = data.rooms.iter().position(|r| r.key == HABITAT).unwrap();
        let person = data.people.iter().find(|p| p.name == "June Orr").unwrap();
        let i = person.id;
        let larder = data.index.larders[person.home].unwrap();
        for (slot, item) in state.container_inventory[larder]
            .iter_mut()
            .zip(&data.items)
        {
            if item.category == "meal" {
                slot.count = 0;
            }
        }
        let approach = data.rooms[room].parent;
        let a = &mut agents[i];
        a.room = approach;
        a.target = approach;
        a.hunger = 0;
        a.fatigue = 0;
        if sparse {
            state.ecology.meadow_hares.count = RESERVE;
        }
        let mut sim = Self::restore(state, agents).expect("valid meadow hunt scene");
        let start = (252..300)
            .map(|day| day * 1440 + 10 * 60)
            .find(|&start| {
                let day = start / 1440;
                sim.s.clock.now = start;
                let Some(walk) = sim.hunt_walk(i, room) else {
                    return false;
                };
                draw(seed, 9720 + i, day) % 4 != 0
                    && (start..=start + 1 + walk + FIELD_MINUTES).all(|minute| {
                        sim.s.clock.now = minute;
                        sim.hunt_weather(i)
                    })
            })
            .unwrap_or(275 * 1440 + 10 * 60);
        let start = if closed { start - 90 * 1440 } else { start };
        sim.s.clock.now = start;
        sim.s.clock.queue.clear();
        // Leave the focus household's run of the chooser to settle before
        // releasing other residents into the same shared permit window.
        for j in 0..sim.agents.len() {
            let a = sim.edit(j);
            a.end = if j == i {
                start + 1
            } else {
                start + 240 + a.end
            };
            a.start += start;
            let end = a.end;
            sim.s.clock.schedule(end, j);
        }
        (sim, i)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_allowed_outing_thins_meadow_and_fills_larder() {
        for (closed, sparse) in [(false, false), (true, false), (false, true)] {
            let (mut sim, i) = Sim::meadow_hunt_scene(42, closed, sparse);
            let start = sim.s.clock.now;
            let before = sim.s.ecology.meadow_hares.count;
            let other_stocks = sim.s.ecology.counts;
            let item = sim.s.data.item_id(MEAL).unwrap();
            let home = sim.s.data.people[i].home;
            sim.advance(start + 1);
            assert_eq!(sim.stores_of(home, item), 0);
            if closed || sparse {
                assert!(!sim.get(i).plan.as_ref().is_some_and(is_hunt));
                sim.advance(start + 150);
                assert_eq!(sim.s.ecology.meadow_hares.count, before);
                assert_eq!(sim.stores_of(home, item), 0);
                assert!(!sim.s.events.iter().any(|e| e.system == "hunting"));
                continue;
            }
            assert_eq!(sim.hunt_stage(i), Some(HuntStage::Outbound));
            let mut cargo = None;
            for minute in start + 2..start + 150 {
                sim.advance(minute);
                if let Some(event) = sim.get(i).hunt_cargo {
                    cargo = Some(event);
                    break;
                }
            }
            let harvest = cargo.expect("allowed outing yields cargo");
            assert_eq!(sim.stores_of(home, item), 0);
            assert_eq!(sim.s.ecology.meadow_hares.count, before - 1);
            assert_eq!(sim.hunt_stage(i), Some(HuntStage::CarryingHome));
            let (state, agents) = sim.snapshot();
            let mut restored = Sim::restore(state, agents).unwrap();
            for run in [&mut sim, &mut restored] {
                for minute in run.s.clock.now + 1..start + 170 {
                    run.advance(minute);
                    if run.get(i).hunt_cargo.is_none() {
                        break;
                    }
                }
                assert_eq!(run.stores_of(home, item), PORTIONS);
                assert_eq!(run.s.ecology.meadow_hares.count, before - 1);
                assert_eq!(run.s.ecology.counts, other_stocks);
                assert!(run.s.events.iter().any(|e| {
                    e.system == "hunting"
                        && e.kind == "delivery"
                        && e.actor == i
                        && e.room == home
                        && e.parents.contains(&harvest)
                }));
            }
        }

        let (mut sim, i) = Sim::meadow_hunt_scene(42, false, false);
        let start = sim.s.clock.now;
        sim.advance(start + 1);
        assert_eq!(sim.hunt_stage(i), Some(HuntStage::Outbound));
        sim.s.ecology.meadow_hares.count = RESERVE;
        sim.advance(start + 150);
        assert_eq!(sim.s.ecology.meadow_hares.count, RESERVE);
        assert!(sim.get(i).hunt_cargo.is_none());
        assert!(sim.s.events.iter().any(|e| e.actor == i
            && e.system == "hunting"
            && e.kind == "turned back"
            && e.detail.contains("count is too low")));
        let item = sim.s.data.item_id(MEAL).unwrap();
        assert_eq!(sim.stores_of(sim.s.data.people[i].home, item), 0);
    }
}
