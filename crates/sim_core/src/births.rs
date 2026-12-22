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
            tourist: false,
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
            || a.family_care.is_some_and(|(_, at)| at / DAY == now / DAY)
        {
            return false;
        }
        let Some(child) = self.child_in_care(i) else {
            return false;
        };
        if self.s.data.people[child].ready_for_floor_play(now) {
            if now % DAY + CARE_MINUTES > 21 * 60
                || self.get(child).act != Rest
                || self.s.data.people[child]
                    .family
                    .caregivers
                    .iter()
                    .any(|&j| {
                        self.get(j)
                            .family_care
                            .is_some_and(|(c, at)| c == child && at / DAY == now / DAY)
                    })
            {
                return false;
            }
        }
        self.start_family_care(i, child, home);
        true
    }

    fn start_family_care(&mut self, caregiver: Id, child: Id, home: Id) {
        let now = self.s.clock.now;
        self.start(caregiver, Rest, home, CARE_MINUTES);
        self.edit(caregiver).family_care = Some((child, now));
        let playing = self.s.data.people[child].ready_for_floor_play(now);
        let detail = if playing {
            self.start(child, Personal, home, CARE_MINUTES);
            format!(
                "{} put aside half an hour to play with {} on the floor at {}.",
                self.name(caregiver),
                self.name(child),
                self.s.data.rooms[home].name
            )
        } else {
            format!(
                "{} stayed home to care for {}.",
                self.name(caregiver),
                self.name(child)
            )
        };
        let event = self.log(
            caregiver,
            "family",
            "care",
            Some(child),
            detail,
            Payload::FamilyCare,
            vec![],
        );
        if playing
            && self.meals_ready(home) == 0
            && self.carried_meal(caregiver).is_none()
            && let Some((neighbour, item)) = self.share_neighbour_meal(caregiver)
        {
            let detail = format!(
                "{} gave {} a portion of {} while they cared for {} at {}.",
                self.name(neighbour),
                self.name(caregiver),
                self.s.data.items[item].name,
                self.name(child),
                self.s.data.rooms[home].name
            );
            let help = self.log(
                neighbour,
                "family",
                "shared supper",
                Some(caregiver),
                detail.clone(),
                Payload::FamilyMeal { child, item },
                vec![event],
            );
            for person in [neighbour, caregiver, child] {
                self.remember(person, help, detail.clone());
            }
        }
    }

    pub(super) fn record_first_floor_play(&mut self, child: Id) {
        let person = &self.s.data.people[child];
        let caregivers = person.family.caregivers.clone();
        let detail = format!(
            "{} is ready for floor play at {} and now stays awake between naps.",
            person.name, self.s.data.rooms[person.home].name
        );
        let event = self.log(
            child,
            "family",
            "ready for floor play",
            caregivers.first().copied(),
            detail.clone(),
            Payload::FamilyGrowth,
            vec![],
        );
        self.remember(child, event, detail.clone());
        for caregiver in caregivers {
            self.remember(caregiver, event, detail.clone());
        }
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

    #[test]
    fn a_family_plan_survives_reload_and_birth_requires_room() {
        let (mut state, mut agents) = Sim::initial_state(42, ISLAND);
        let [first, second] = state.data.people[VILLAGE..]
            .windows(2)
            .find_map(|pair| {
                let [a, b] = [pair[0].id, pair[1].id];
                (pair[0].home == pair[1].home
                    && [a, b]
                        .into_iter()
                        .all(|id| draw(42 ^ FAMILY_SEED, id, 0) % 100 < 80))
                .then_some([a, b])
            })
            .unwrap();
        let home = state.data.people[first].home;
        state.family_planning.chance_percent = 100;
        let planned = 12 * DAY + 18 * 60;
        state.clock.now = planned;
        for a in &mut agents {
            a.start = planned - 15;
            a.end = planned + 90;
        }
        for (i, peer) in [(first, second), (second, first)] {
            let a = &mut agents[i];
            a.hunger = 0;
            a.act = Rest;
            let bond = a.bonds.get_mut(&peer).unwrap();
            bond.friends = Some(0);
            bond.familiar = 12;
            bond.romance = Some(Romance {
                invited: DAY,
                mutual: true,
                evening: Some(planned - DAY),
            });
        }
        let mut sim = Sim::restore(state, agents).unwrap();
        sim.start_romance(first, second);
        assert!(sim.s.family_plans.contains_key(&first));
        assert_eq!(sim.s.data.people.len(), ISLAND);

        let save = |sim: &Sim| serde_json::to_vec(&sim.save_view()).unwrap();
        let resume = |bytes: &[u8]| {
            let (state, agents) = serde_json::from_slice(bytes).unwrap();
            Sim::restore(state, agents).unwrap()
        };
        let welcomed = planned + 8 * DAY;
        let mut sim = resume(&save(&sim));
        sim.s.clock.now = welcomed;
        let mut agents = sim.agents;
        for a in &mut agents {
            a.start = welcomed - 15;
            a.end = welcomed + 90;
        }
        for i in [first, second] {
            agents[i].act = Rest;
            agents[i].partner = None;
            agents[i].started_talk = false;
        }

        let mut full = sim.s.clone();
        full.data.rooms[home].beds.pop();
        let mut control = Sim::restore(full, agents.clone()).unwrap();
        control.start_romance(first, second);
        assert_eq!(control.s.data.people.len(), ISLAND);
        assert!(!control.s.events.iter().any(|e| e.kind == "birth"));

        let mut sim = Sim::restore(sim.s, agents).unwrap();
        sim.start_romance(first, second);
        let child = &sim.s.data.people[ISLAND];
        let expected_parent = [first, second][ISLAND % 2];
        assert_eq!(child.family.parents, [first, second]);
        assert_eq!(child.family.caregivers, [first, second]);
        assert_eq!(child.home, home);
        assert_eq!(child.born_at, Some(welcomed));
        assert_eq!(child.body_parent(), Some(expected_parent));
        assert_eq!(child.body, sim.s.data.people[expected_parent].body);
        assert_eq!(sim.birthday_of(ISLAND), welcomed / DAY);
        assert_eq!(sim.family_care(first), Some(ISLAND));
        assert_eq!(sim.family_care(second), Some(ISLAND));
        assert_eq!(sim.household(home).last(), Some(&ISLAND));

        let mut restored = resume(&save(&sim));
        assert_eq!(restored.s.data.people[ISLAND].name, child.name);
        assert_eq!(restored.family_care(first), Some(ISLAND));
        assert_eq!(restored.s.data.bed(ISLAND), sim.s.data.bed(ISLAND));
        let later = welcomed + 420;
        restored.advance(later);
        sim.advance(later);
        assert_eq!(save(&restored), save(&sim));
        assert!(restored.audit().is_empty(), "{:?}", restored.audit());
        let child = &sim.s.data.people[ISLAND];
        let milestone = (welcomed / DAY + FIRST_PLAY_DAYS) * DAY;
        assert!(!child.ready_for_floor_play(milestone - 1));
        assert!(child.ready_for_floor_play(milestone));

        // Exercise the new care interval without waiting a month for this fixture.
        sim.s.clock.now = milestone + 18 * 60;
        let previous_end = sim.get(ISLAND).end;
        sim.s.clock.queue.remove(&(previous_end, ISLAND));
        assert!(sim.continue_dependent_child(ISLAND));
        assert_eq!(sim.get(ISLAND).act, Rest);
        sim.start_family_care(first, ISLAND, home);
        assert_eq!(sim.get(ISLAND).act, Personal);
        assert_eq!(sim.get(ISLAND).end, sim.get(first).end);
        assert_eq!(sim.family_care(first), Some(ISLAND));
    }
}
