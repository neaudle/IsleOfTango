//! Established households can decide to raise a child during their time at home.

use super::*;

const DAY: Minute = 1440;
pub(super) const FIRST_PLAY_DAYS: u64 = 30;
const CARE_MINUTES: Minute = 30;
const FAMILY_SEED: u64 = 0x4641_4d49_4c59;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct FamilyPlanning {
    /// Chance in a hundred on an eligible evening. Zero pauses family planning and births.
    pub chance_percent: u8,
    /// Lifetime limit on births in this save, in addition to the home's limits.
    pub max_births: usize,
}

impl Default for FamilyPlanning {
    fn default() -> Self {
        Self {
            chance_percent: 10,
            max_births: 12,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) struct FamilyPlan {
    peer: Id,
    home: Id,
    decided: Minute,
    event: u64,
}

impl State {
    pub(super) fn validate_families(&self, agents: &[Agent]) -> Result<(), String> {
        let now = self.clock.now;
        if self.family_planning.chance_percent > 100
            || self.family_plans.iter().any(|(&id, plan)| {
                id >= plan.peer
                    || plan.peer >= agents.len()
                    || plan.home >= self.data.rooms.len()
                    || plan.decided > now
                    || !(1..=self.stats.events).contains(&plan.event)
            })
        {
            return Err("invalid family planning record".into());
        }
        for (person, a) in self.data.people.iter().zip(agents) {
            if person.born_at.is_some_and(|at| {
                at > now
                    || person.age as u64 != (now / DAY - at / DAY) / 365
                    || person.family.parents.len() != 2
                    || person.family.caregivers.is_empty()
                    || self.data.bed(person.id).is_none()
                    || a.room != person.home
                    || !matches!(a.act, Sleep | Rest | Personal)
            }) || a.family_care.is_some_and(|(child, at)| {
                at > now
                    || !self.data.people.get(child).is_some_and(|p| {
                        p.born_at.is_some_and(|born| born <= at)
                            && p.family.caregivers.contains(&person.id)
                    })
            }) {
                return Err(format!("invalid birth or care record for {}", person.name));
            }
        }
        Ok(())
    }
}

impl Sim {
    pub(super) fn plan_family_at_home(
        &mut self,
        i: Id,
        j: Id,
        home: Id,
        evening: u64,
        previous_evening: Option<Minute>,
    ) -> bool {
        let now = self.s.clock.now;
        let [first, second] = [i.min(j), i.max(j)];
        let data = &self.s.data;
        let config = self.s.family_planning;
        if config.chance_percent == 0
            || [i, j].iter().any(|&p| data.people[p].home != home)
            || data.rooms[home].rule() != Entry::Household
            || previous_evening.is_none()
            || self.close_family(i, j)
            || now / DAY < self.get(i).bonds[&j].romance.unwrap().invited / DAY + 7
            || [i, j].iter().any(|&p| {
                data.bodies[data.people[p].body].key == "icon"
                    || draw(self.s.seed ^ FAMILY_SEED, p, 0) % 100 >= 80
                    || self.child_in_care(p).is_some()
            })
        {
            return false;
        }
        let births = data.people.iter().filter(|p| p.born_at.is_some()).count();
        let members = self.household(home);
        if births >= config.max_births
            || members.len() >= data.rooms[home].beds.len().min(data.rooms[home].capacity)
            || self.present[home].len() + self.reserved[home] >= data.rooms[home].capacity
        {
            return false;
        }
        if let Some(plan) = self.s.family_plans.get(&first).copied()
            && plan.peer == second
            && plan.home == home
            && now / DAY <= plan.decided / DAY + 90
        {
            if now / DAY >= plan.decided / DAY + 7 {
                self.s.family_plans.remove(&first);
                self.welcome_child([first, second], j, home, evening, plan.event);
                return true;
            }
            return false;
        }
        if draw(self.s.seed ^ FAMILY_SEED, home, now / DAY + 1) % 100
            >= u64::from(config.chance_percent)
        {
            return false;
        }
        let detail = format!(
            "{} and {} decided they would like to raise a child at {}.",
            self.name(first),
            self.name(second),
            data.rooms[home].name
        );
        let event = self.log(
            first,
            "family",
            "made plans",
            Some(second),
            detail,
            Payload::Romance,
            vec![evening],
        );
        self.s.family_plans.insert(
            first,
            FamilyPlan {
                peer: second,
                home,
                decided: now,
                event,
            },
        );
        false
    }

    fn welcome_child(
        &mut self,
        parents: [Id; 2],
        interrupted: Id,
        home: Id,
        evening: u64,
        plan: u64,
    ) {
        let now = self.s.clock.now;
        let id = self.s.data.people.len();
        let parent = family::inherited_parent(id, &parents);
        let source = &self.s.data.people[parent];
        let surname = source
            .name
            .split_once(' ')
            .map_or(source.name.as_str(), |(_, surname)| surname);
        let names = population::GIVEN_NAMES;
        let start = draw(self.s.seed ^ FAMILY_SEED, id, now) as usize % names.len();
        let name = names
            .iter()
            .cycle()
            .skip(start)
            .take(names.len())
            .map(|given| format!("{given} {surname}"))
            .find(|name| self.s.data.people.iter().all(|p| &p.name != name))
            .unwrap_or_else(|| format!("{} {surname} {}", names[start], id + 1));
        let history = format!(
            "{} and {} welcomed {name} at {}.",
            self.name(parents[0]),
            self.name(parents[1]),
            self.s.data.rooms[home].name
        );
        let child = Person {
            id,
            name,
            born_at: Some(now),
            age: 0,
            home,
            job: home,
            role: "Child".into(),
            family: Family {
                parents: parents.to_vec(),
                caregivers: parents.to_vec(),
            },
            body: source.body,
            inherited_from: Some((parent, source.body_tone_source())),
            machine: None,
            inactive: false,
            skill: String::new(),
            likes: String::new(),
            dislikes: String::new(),
            favorite_meal: None,
            needs_step_free_path: false,
            task: String::new(),
            goal: String::new(),
            history: history.clone(),
            memory: String::new(),
            social: 0,
            duty: 0,
            community: 0,
            friend: parents[0],
            trust: 10,
            specialties: vec![],
            hours: [0; 3],
            stature: String::new(),
            build: String::new(),
            favorite_colour: String::new(),
            favorite_fabric: String::new(),
            favorite_brand: String::new(),
        };
        let data = &mut self.s.data;
        let inventory = vec![ItemStack::default(); data.items.len()];
        let mut agent = Self::opening_agent(self.s.seed, data, &child, inventory);
        agent.act = Sleep;
        agent.start = now;
        agent.end = now + 360;
        agent.hunger = 0;
        agent.bonds = parents
            .into_iter()
            .map(|caregiver| {
                (
                    caregiver,
                    Bond {
                        trust: 10,
                        familiar: 12,
                        ..Default::default()
                    },
                )
            })
            .collect();
        data.people.push(child);
        data.index_owners();
        data.index.beds = data
            .build_beds(&data.index.walks)
            .expect("birth has a spare bed");
        let district = data.district(home);
        data.index.diners[district] += 1;
        self.s.clock.schedule(agent.end, id);
        self.agents.push(agent);
        self.present[home].insert(id);

        let event = self.log(
            id,
            "family",
            "birth",
            Some(parents[0]),
            history.clone(),
            Payload::FamilyBirth { parents },
            vec![plan, evening],
        );
        self.remember(id, event, history.clone());
        self.account_for_interrupted_chat(interrupted, now);
        for caregiver in parents {
            let bond = self.get(id).bonds[&caregiver].clone();
            self.edit(caregiver).bonds.insert(id, bond);
            self.remember(caregiver, event, history.clone());
            self.start_family_care(caregiver, id, home);
        }
    }

    pub(super) fn continue_dependent_child(&mut self, i: Id) -> bool {
        if self.s.data.people[i].born_at.is_none() {
            return false;
        }
        let now = self.s.clock.now;
        let hour = now % DAY / 60;
        let awake =
            self.s.data.people[i].ready_for_floor_play(now) && matches!(hour, 8..12 | 14..21);
        // End at an hour boundary so naps and bedtime keep their place in the day.
        let end = if self.s.data.people[i].ready_for_floor_play(now) {
            (now / 60 + 1) * 60
        } else {
            now + 360
        };
        self.s.clock.schedule(end, i);
        let a = self.edit(i);
        a.start = now;
        a.end = end;
        a.act = if awake { Rest } else { Sleep };
        true
    }

    pub(super) fn child_in_care(&self, i: Id) -> Option<Id> {
        let home = self.s.data.people[i].home;
        self.present[home].iter().copied().find(|&child| {
            let p = &self.s.data.people[child];
            p.home == home && p.born_at.is_some() && p.family.caregivers.contains(&i)
        })
    }

    pub(super) fn continue_family_care(&mut self, i: Id) -> bool {
        let now = self.s.clock.now;
        let home = self.s.data.people[i].home;
        let a = self.get(i);
        if a.room != home
            || a.end != now
            || a.plan.is_some()
            || self.s.assigned.contains_key(&i)
            || !(17..21).contains(&(now % DAY / 60))
            || a.hunger >= 185
            || a.fatigue >= 720
            || a.ill_until > now
            || self.on_shift(i)
        {
            return false;
        }
        let Some(child) = self.child_in_care(i) else {
            return false;
        };
        // One evening turn per child, including the weeks before play.
        // Both parents still stay together on the night of the birth.
        let p = &self.s.data.people[child];
        if p.family.caregivers.iter().any(|&j| {
            self.get(j).family_care.is_some_and(|(c, at)| c == child && at / DAY == now / DAY)
        }) || (p.ready_for_floor_play(now)
            && (now % DAY + CARE_MINUTES > 21 * 60 || self.get(child).act != Rest))
        {
            return false;
        }
        self.start_family_care(i, child, home);
        true
    }

    fn start_family_care(&mut self, caregiver: Id, child: Id, home: Id) {
        let now = self.s.clock.now;
        self.start(caregiver, Rest, home, CARE_MINUTES);
        let p = &self.s.data.people[child];
        if p.ready_for_floor_play(now) {
            // The last care timestamps survive saves and the event ring. A
            // turn while the child still slept doesn't count as a game.
            let played = |i| self.get(i).family_care
                .is_some_and(|(c, at)| c == child && p.ready_for_floor_play(at));
            let first = !played(caregiver);
            let teacher = p.family.caregivers.iter().copied().find(|&i| played(i));
            self.start(child, Personal, home, CARE_MINUTES);
            if first {
                self.first_game(child, caregiver, teacher);
            }
        }
        self.edit(caregiver).family_care = Some((child, now));
        if self.s.data.people[child].born_at != Some(now) {
            self.supper_for_caregiver(caregiver, child, home);
        }
    }

    // Someone in the room can leave a real portion for the end of a turn.
    // No calendar lottery, and nobody sends a plate from across town.
    fn supper_for_caregiver(&mut self, caregiver: Id, child: Id, home: Id) {
        if self.get(caregiver).hunger < 140 || self.carried_meal(caregiver).is_some() {
            return;
        }
        let last = match self.meals_ready(home) {
            0 => None,
            1 => self.larder(home).zip(self.larder_meal_for(caregiver, home)),
            _ => return,
        };
        for giver in self.meal_neighbours(caregiver) {
            let a = self.get(giver);
            if a.room != home || a.hunger >= 140 || !self.can_interrupt_routine(giver) {
                continue;
            }
            let (item, portion) = if let Some((larder, dish)) = last {
                if self.s.data.people[giver].home != home
                    || !self.take_larder_plate(caregiver, dish, larder)
                {
                    continue;
                }
                (dish, "the last portion")
            } else if let Some(item) = self.transfer_spare_meal(giver, caregiver) {
                (item, "a portion")
            } else {
                continue;
            };
            let detail = format!(
                "While {} looked after {}, {} saved {portion} of {} for them.",
                self.name(caregiver), self.name(child), self.name(giver),
                self.s.data.items[item].name
            );
            let help = self.log(
                giver, "family", "shared supper", Some(caregiver), detail.clone(),
                Payload::FamilyMeal { child, item }, vec![],
            );
            self.bond_over(giver, caregiver, 2);
            for person in [giver, caregiver, child] {
                self.remember(person, help, detail.clone());
            }
            break;
        }
    }

    fn first_game(&mut self, child: Id, caregiver: Id, teacher: Option<Id>) {
        let kid = self.name(child);
        let adult = self.name(caregiver);
        let rhythm = draw(self.s.seed ^ FAMILY_SEED, child, 1) % 2 == 0;
        let detail = match (teacher, rhythm) {
            (None, true) => format!(
                "{adult} tapped twice on the floor beside {kid}. A kick. Two more taps. Another kick."
            ),
            (None, false) => format!(
                "{adult} hid behind both hands. When the hands came down, {kid} was looking straight at {adult}."
            ),
            (Some(other), true) => format!(
                "{kid} kicked as soon as {adult} sat down. {adult} tapped twice, just like {}.", self.name(other)
            ),
            (Some(other), false) => format!(
                "{adult} tried the game {} had played with {kid}. This time {kid} smiled before the hands came down.", self.name(other)
            ),
        };
        self.bond_over(caregiver, child, 2);
        let event = self.log(
            child, "family", "first game", Some(caregiver), detail.clone(),
            Payload::FamilyGrowth, vec![],
        );
        self.remember(child, event, detail.clone());
        self.remember(caregiver, event, detail);
    }

    pub fn family_care(&self, i: Id) -> Option<Id> {
        let a = self.get(i);
        a.family_care
            .filter(|&(_, at)| a.act == Rest && a.start == at && a.end > self.s.clock.now)
            .map(|(child, _)| child)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn household() -> (Sim, Id, Id, Id, Id) {
        let mut sim = Sim::new(42, ISLAND);
        let (a, b) = (VILLAGE, VILLAGE + 1);
        let home = sim.s.data.people[a].home;
        let child = sim.agents.len();
        for i in [a, b] {
            assert_eq!(sim.get(i).room, home);
            sim.s.data.people[i].hours = [0; 3];
            sim.edit(i).hunger = 0;
            sim.edit(i).fatigue = 0;
        }
        let plan = sim.log(
            a, "family", "made plans", Some(b), "They made plans.".into(),
            Payload::Romance, vec![],
        );
        sim.welcome_child([a, b], b, home, plan, plan);
        (sim, a, b, child, home)
    }

    #[test]
    fn games_follow_the_people_who_actually_show_up() {
        let (mut sim, a, b, child, _) = household();
        assert_eq!(sim.family_care(a), Some(child));
        assert_eq!(sim.family_care(b), Some(child));
        for (day, adult) in [(1, a), (30, b), (31, b), (34, a)] {
            let now = day * DAY + 18 * 60;
            sim.s.clock.now = now;
            sim.edit(a).end = now;
            sim.edit(b).end = now;
            sim.continue_dependent_child(child);
            assert!(sim.continue_family_care(adult));
            assert!(!sim.continue_family_care(if adult == a { b } else { a }));
            assert_eq!(sim.get(child).act, if day == 1 { Sleep } else { Personal });
            assert!(!sim.can_interrupt_routine(child));
        }
        let mut stories = stories::Stories::default();
        let family: Vec<_> = sim.s.events.iter().filter(|e| e.system == "family").collect();
        for e in &family {
            stories.observe(e);
        }
        assert_eq!(family.len(), 4);
        assert_eq!((family[2].peer, family[3].peer), (Some(b), Some(a)));
        assert!(family[3].detail.contains(&sim.name(b)));
        for i in [a, b] {
            assert_eq!(sim.get(child).bonds[&i].trust, 12);
            assert_eq!(sim.get(i).bonds[&child].trust, 12);
        }
        let told = stories.told(&sim, Some(&sim.name(child)), 5);
        assert_eq!(told.len(), 1);
        assert_eq!(told[0].cited, family.iter().map(|e| e.id).collect::<Vec<_>>());
        assert!(told[0].story.contains("4 days later"));
    }

    #[test]
    fn a_plate_has_to_be_here_spare_and_needed() {
        let (mut sim, a, b, child, home) = household();
        let larder = sim.larder(home).unwrap();
        let item = sim.s.data.items.iter().position(|it| it.category == "meal").unwrap();
        for slot in &mut sim.s.container_inventory[larder] {
            slot.count = 0;
        }
        for i in [a, b] {
            for slot in &mut sim.edit(i).inventory {
                slot.count = 0;
            }
        }
        sim.s.clock.now = DAY + 18 * 60;
        sim.start(b, Rest, home, CARE_MINUTES);
        sim.edit(a).bonds.get_mut(&b).unwrap().trust = 10;
        sim.edit(b).inventory[item].count = 1;
        sim.supper_for_caregiver(a, child, home);
        assert_eq!(sim.get(b).inventory[item].count, 1);
        sim.edit(a).hunger = 160;
        sim.edit(b).room = sim.s.data.people[b].job;
        sim.supper_for_caregiver(a, child, home);
        assert_eq!(sim.get(b).inventory[item].count, 1);
        sim.edit(b).room = home;
        sim.edit(b).packed = Some(item);
        sim.supper_for_caregiver(a, child, home);
        assert_eq!(sim.get(b).inventory[item].count, 1);
        sim.edit(b).packed = None;
        sim.supper_for_caregiver(a, child, home);
        assert_eq!(sim.get(b).inventory[item].count, 0);
        assert_eq!(sim.get(a).inventory[item].count, 1);
        assert_eq!(sim.get(a).bonds[&b].trust, 12);
        assert_eq!(sim.s.events.back().unwrap().kind, "shared supper");

        // With one portion left in the house, the other parent can save
        // it before another diner takes it. It still has a plate record.
        sim.edit(a).inventory[item].count = 0;
        sim.s.container_inventory[larder][item].count = 1;
        sim.supper_for_caregiver(a, child, home);
        assert_eq!(sim.meals_ready(home), 0);
        assert_eq!(sim.get(a).inventory[item].count, 1);
        assert_eq!(sim.get(a).plate.unwrap().item, item);
        assert!(sim.s.events.back().unwrap().detail.contains("last portion"));
    }
}
