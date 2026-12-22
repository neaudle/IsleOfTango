//! The Reach workshop crew's commission to cover the Hall yard.
use super::*;

pub(super) const BUILD: &str = "Hall yard construction";
const MATERIALS: [(&str, usize); 2] = [("driftwood", 32), ("sailcloth", 18)];
pub const CONSTRUCTION_START: Minute = 480;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BuildStage {
    Inspect,
    Stage,
    Frame,
    Finish,
    Open,
}

impl BuildStage {
    fn minutes(self) -> Option<Minute> {
        match self {
            Self::Inspect => Some(20),
            Self::Stage => Some(12),
            Self::Frame => Some(75),
            Self::Finish => Some(45),
            Self::Open => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Inspect => "Inspect and mark out the yard",
            Self::Stage => "Deliver timber and sailcloth",
            Self::Frame => "Raise the timber frame",
            Self::Finish => "Fit the sailcloth roof",
            Self::Open => "Shelter open",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Project {
    room: Id,
    crew: [Id; 2],
    resources: [Id; 2],
    stage: BuildStage,
    // Staged material belongs to the site. The frame incorporates the timber
    // and the roof incorporates the sailcloth, each only on completion.
    staged_kg: [usize; 2],
    shift: Option<(Id, Minute)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    requester: Option<Id>,
}

impl Project {
    pub(super) fn hall_yard(data: &Content) -> Option<Self> {
        let room = data.rooms.iter().position(|r| r.key == "reach-hall-yard")?;
        let worker = |name| {
            data.active_residents()
                .find(|p| p.name == name)
                .map(|p| p.id)
        };
        let resource = |key| data.resources.iter().position(|r| r.key == key);
        Some(Self {
            room,
            crew: [worker("Bo Vale")?, worker("Kit Snow")?],
            resources: [resource(MATERIALS[0].0)?, resource(MATERIALS[1].0)?],
            stage: BuildStage::Inspect,
            staged_kg: [0; 2],
            shift: None,
            requester: None,
        })
    }

    fn material(&self, resource: Id) -> Option<usize> {
        self.resources.iter().position(|&id| id == resource)
    }

    fn lead(&self) -> Id {
        self.crew[usize::from(matches!(
            self.stage,
            BuildStage::Frame | BuildStage::Finish | BuildStage::Open
        ))]
    }

    pub(super) fn valid(&self, data: &Content, agents: &[Agent], now: Minute) -> bool {
        let [wood, canvas] = MATERIALS.map(|(_, kg)| kg);
        let expected = match self.stage {
            BuildStage::Frame => [wood, canvas],
            BuildStage::Finish => [0, canvas],
            _ => [0, 0],
        };
        let staged_valid = if self.stage == BuildStage::Stage {
            self.staged_kg[0] <= wood
                && self.staged_kg[1] <= canvas
                && self.staged_kg != [wood, canvas]
        } else {
            self.staged_kg == expected
        };
        staged_valid
            && data
                .rooms
                .get(self.room)
                .is_some_and(|r| r.key == "reach-hall-yard")
            && self.requester.is_none_or(|i| i < agents.len())
            && self.crew[0] != self.crew[1]
            && self.crew.iter().all(|&i| i < agents.len())
            && self
                .resources
                .iter()
                .zip(MATERIALS)
                .all(|(&id, (key, _))| data.resources.get(id).is_some_and(|r| r.key == key))
            && self.shift.is_none_or(|(i, end)| {
                self.crew.contains(&i)
                    && self.stage != BuildStage::Open
                    && end > now
                    && agents[i].room == self.room
                    && agents[i].target == self.room
                    && agents[i].act == Wait
                    && agents[i].end == end
            })
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ConstructionView {
    pub room: Id,
    pub requester: Option<Id>,
    pub crew: [Id; 2],
    pub lead: Id,
    pub worker: Option<Id>,
    pub stage: BuildStage,
    pub staged_kg: [usize; 2],
    pub unloading: Option<Id>,
    pub missing_kg: [usize; 2],
}

impl Sim {
    pub(super) fn observe_yard_shelter_shortfall(&mut self, i: Id, room: Id) {
        if self.s.construction.is_some()
            || self.s.data.rooms[room].key != "reach-hall-yard"
            || self.s.data.people[i].machine.is_some()
        {
            return;
        }
        let day = self.s.clock.now / 1440;
        let Some((first, first_day)) = self.s.yard_shelter_demand else {
            self.s.yard_shelter_demand = Some((i, day));
            return;
        };
        if first == i || first_day >= day {
            return;
        }
        let Some(mut project) = Project::hall_yard(&self.s.data) else {
            return;
        };
        if !project
            .crew
            .iter()
            .any(|&worker| self.eligible_builder(worker))
            || project
                .resources
                .into_iter()
                .zip(MATERIALS)
                .any(|(resource, (_, kg))| self.construction_available(resource) < kg)
        {
            return;
        }
        project.requester = Some(i);
        self.s.construction = Some(project);
        self.s.yard_shelter_demand = None;
        self.log(
            i,
            "construction",
            "requested",
            None,
            format!("{} asked for a roof over the Hall yard after getting wet there. {} had also spent a visit in the rain",
                self.s.data.people[i].name, self.s.data.people[first].name),
            Payload::Activity {
                act: Personal,
                object: None,
                hobby: None,
                precip: true,
            },
            vec![],
        );
    }

    pub fn construction_scene(seed: u64, missing_canvas: bool) -> Self {
        let (mut state, mut agents) = Self::initial_state(seed, VILLAGE);
        let project = Project::hall_yard(&state.data).expect("Hall yard construction commission");
        for (n, resource) in project.resources.into_iter().enumerate() {
            state.resources[resource].stored = if n == 1 && missing_canvas {
                0
            } else {
                2 * MATERIALS[n].1
            };
        }
        if missing_canvas {
            let canvas = project.resources[1];
            state.resources[canvas].source = 0;
        }
        for (i, end) in project.crew.into_iter().zip([CONSTRUCTION_START, 530]) {
            let a = &mut agents[i];
            a.room = project.room;
            a.target = project.room;
            a.act = Wake;
            a.end = end;
        }
        state.construction = Some(project);
        Self::restore(state, agents).expect("valid construction commission")
    }

    fn construction_available(&self, resource: Id) -> usize {
        self.s.resources[resource]
            .stored
            .saturating_sub(self.s.data.resources[resource].daily_use)
    }

    fn construction_shortage(&self, project: &Project) -> [usize; 2] {
        std::array::from_fn(|n| {
            let resource = project.resources[n];
            (MATERIALS[n].1 - project.staged_kg[n])
                .saturating_sub(self.construction_available(resource))
                .saturating_sub(self.construction_load(project, n))
        })
    }

    fn construction_load(&self, project: &Project, n: usize) -> usize {
        project
            .crew
            .iter()
            .filter_map(|&i| self.get(i).carried)
            .filter(|load| {
                load.recipe.is_none()
                    && load.to == project.room
                    && load.resource == project.resources[n]
            })
            .map(|load| load.kg)
            .sum()
    }

    pub(super) fn carrying_for_construction(&self, i: Id) -> bool {
        self.s.construction.as_ref().is_some_and(|project| {
            project.crew.contains(&i)
                && self.get(i).carried.is_some_and(|load| {
                    load.recipe.is_none()
                        && load.to == project.room
                        && project.material(load.resource).is_some()
                })
        })
    }

    pub(super) fn construction_store_in_transit(&self, resource: Id) -> usize {
        self.s.construction.as_ref().map_or(0, |project| {
            project
                .material(resource)
                .map_or(0, |n| self.construction_load(project, n))
        })
    }

    fn construction_pickup(&self, project: &Project, i: Id) -> Option<(usize, Id, usize)> {
        if project
            .resources
            .iter()
            .enumerate()
            .any(|(n, _)| self.construction_load(project, n) > 0)
        {
            return None;
        }
        project
            .resources
            .iter()
            .enumerate()
            .find_map(|(n, &resource)| {
                let kg = (MATERIALS[n].1 - project.staged_kg[n]).min(production::HAND_KG);
                let from = self.s.data.resources[resource].destination_room?;
                (kg > 0
                    && self.construction_available(resource) >= kg
                    && self.s.data.route_for(i, self.get(i).room, from).is_some())
                .then_some((n, from, kg))
            })
    }

    pub fn construction_view(&self) -> Option<ConstructionView> {
        let project = self.s.construction.as_ref()?;
        Some(ConstructionView {
            room: project.room,
            requester: project.requester,
            crew: project.crew,
            lead: project.lead(),
            worker: project.shift.map(|(i, _)| i),
            stage: project.stage,
            staged_kg: project.staged_kg,
            unloading: project
                .shift
                .map(|(i, _)| i)
                .filter(|&i| self.carrying_for_construction(i)),
            missing_kg: if project.stage == BuildStage::Stage {
                self.construction_shortage(project)
            } else {
                [0; 2]
            },
        })
    }

    pub fn construction_shelters(&self, room: Id) -> bool {
        self.s
            .construction
            .as_ref()
            .is_some_and(|project| project.room == room && project.stage == BuildStage::Open)
    }

    fn eligible_builder(&self, i: Id) -> bool {
        let a = self.get(i);
        self.active_resident(i).is_some()
            && a.ill_until <= self.s.clock.now
            && a.hunger < 500
            && a.fatigue < 800
    }

    pub(super) fn construction_plan(&self, i: Id) -> Option<Plan> {
        let project = self.s.construction.as_ref()?;
        let lead = project.lead();
        if !project.crew.contains(&i)
            || !self.eligible_builder(i)
            || (i != lead && self.eligible_builder(lead))
            || project.shift.is_some()
            || project.stage == BuildStage::Open
            || !(CONSTRUCTION_START..1080).contains(&(self.s.clock.now % 1440))
        {
            return None;
        }
        let to = if project.stage == BuildStage::Stage && !self.carrying_for_construction(i) {
            self.construction_pickup(project, i)?.1
        } else {
            project.room
        };
        Some(Plan {
            to,
            act: if self.carrying_for_construction(i) {
                Fetch
            } else {
                Wait
            },
            score: 0,
            peer: None,
            packed: None,
            errand: None,
            chore: None,
            visit: None,
            why: None,
        })
    }

    pub(super) fn start_construction_shift(&mut self, i: Id, plan: &Plan) -> bool {
        if !plan.why.as_ref().is_some_and(|why| why.provider == BUILD) {
            return false;
        }
        let here = self.get(i).room;
        let Some(project) = self.s.construction.as_ref() else {
            return false;
        };
        let unloading = project.stage == BuildStage::Stage
            && self.carrying_for_construction(i)
            && here == project.room;
        if !unloading
            && self
                .construction_plan(i)
                .is_none_or(|current| current.to != here)
        {
            self.start(i, Wait, here, 1);
            return true;
        }
        if project.stage == BuildStage::Stage && !unloading {
            let (n, from, kg) = self.construction_pickup(project, i).unwrap();
            let resource = project.resources[n];
            let to = project.room;
            let now = self.s.clock.now;
            self.s.resources[resource].stored -= kg;
            let request = self.log(
                i,
                "construction",
                "pickup",
                None,
                format!(
                    "{} collected {kg} kg of {} at the {} for the Hall yard shelter",
                    self.s.data.people[i].name, MATERIALS[n].0, self.s.data.rooms[from].name
                ),
                Payload::Activity {
                    act: Fetch,
                    object: None,
                    hobby: None,
                    precip: self.weather().precip,
                },
                vec![],
            );
            self.edit(i).carried = Some(Carried {
                resource,
                kg,
                from,
                to,
                request,
                recipe: None,
                lifted: now,
            });
            self.run_activity_plan(
                i,
                Plan {
                    act: Fetch,
                    to,
                    ..plan.clone()
                },
            );
            return true;
        }
        let end = self.s.clock.now + project.stage.minutes().unwrap();
        let Some(claim) = reservation::reserve(project.shift, (i, end)) else {
            return false;
        };
        self.start(i, Wait, here, end - self.s.clock.now);
        self.s.construction.as_mut().unwrap().shift = Some(claim);
        true
    }

    pub(super) fn construction_worker(&self, i: Id) -> bool {
        self.s
            .construction
            .as_ref()
            .is_some_and(|project| project.shift.is_some_and(|(worker, _)| worker == i))
    }

    pub(super) fn interrupt_construction_shift(&mut self, i: Id) {
        if let Some(project) = self.s.construction.as_mut() {
            let holder = (i, self.agents[i].end);
            let stopped = reservation::commit(project.shift, holder, || project.shift.take());
            if stopped.is_some() && self.carrying_for_construction(i) {
                self.drop_ask(i);
            }
        }
    }

    pub(super) fn finish_construction_shift(&mut self, i: Id) {
        let Some(project) = self.s.construction.as_ref() else {
            return;
        };
        let holder = (i, self.s.clock.now);
        let unloading = self.carrying_for_construction(i);
        let _ = reservation::commit(project.shift, holder, || {
            let project = self.s.construction.as_mut().unwrap();
            project.shift = None;
            if project.stage == BuildStage::Stage {
                // Older saves can still have a staging shift without a load.
                if !unloading {
                    return Some(());
                }
                let load = self.agents[i].carried.take().unwrap();
                let n = project.material(load.resource).unwrap();
                project.staged_kg[n] += load.kg;
                if project.staged_kg == MATERIALS.map(|(_, kg)| kg) {
                    project.stage = BuildStage::Frame;
                }
                self.s.stats.hauled += load.kg as u64;
                self.log(
                    i,
                    "construction",
                    "stage",
                    None,
                    format!(
                        "{} unloaded {} kg of {} at the Hall yard shelter",
                        self.s.data.people[i].name, load.kg, MATERIALS[n].0
                    ),
                    Payload::Haul {
                        resource: load.resource,
                        kg: load.kg,
                        trips: 1,
                        destination: load.to,
                        vehicle: None,
                    },
                    vec![load.request],
                );
                return Some(());
            }
            let (next, kind, detail) = match project.stage {
                BuildStage::Inspect => (
                    BuildStage::Stage,
                    "inspect",
                    "marked out the Hall yard shelter",
                ),
                BuildStage::Stage => unreachable!(),
                BuildStage::Frame => {
                    project.staged_kg[0] = 0;
                    (
                        BuildStage::Finish,
                        "frame",
                        "raised the timber frame at the Hall yard",
                    )
                }
                BuildStage::Finish => {
                    project.staged_kg[1] = 0;
                    (
                        BuildStage::Open,
                        "open",
                        "fitted the roof and opened the Hall yard shelter",
                    )
                }
                BuildStage::Open => return None,
            };
            project.stage = next;
            self.log(
                i,
                "construction",
                kind,
                None,
                format!("{} {detail}", self.s.data.people[i].name),
                Payload::Activity {
                    act: Wait,
                    object: None,
                    hobby: None,
                    precip: self.weather().precip,
                },
                vec![],
            );
            Some(())
        });
    }
}

#[test]
fn hall_yard_stages_resume_once_and_missing_canvas_pauses() {
    fn round_trip(sim: &Sim) -> Sim {
        let encoded = serde_json::to_vec(&sim.snapshot()).unwrap();
        let (state, agents) = serde_json::from_slice(&encoded).unwrap();
        Sim::restore(state, agents).unwrap()
    }

    let mut ordinary = Sim::new(42, ISLAND);
    let candidate = Project::hall_yard(&ordinary.s.data).unwrap();
    let [first, second] = candidate.crew;
    let [_, canvas] = candidate.resources;
    for (resource, (_, kg)) in candidate.resources.into_iter().zip(MATERIALS) {
        ordinary.s.resources[resource].stored = kg + ordinary.s.data.resources[resource].daily_use;
    }
    ordinary.edit(first).hunger = 0;
    ordinary.edit(first).fatigue = 0;
    assert!(ordinary.construction_view().is_none());
    ordinary.observe_yard_shelter_shortfall(first, candidate.room);
    ordinary.observe_yard_shelter_shortfall(second, candidate.room);
    assert!(ordinary.construction_view().is_none());
    let mut ordinary = round_trip(&ordinary);
    ordinary.s.clock.now = 1440;
    let stocked_canvas = ordinary.s.resources[canvas].stored;
    ordinary.s.resources[canvas].stored = 0;
    ordinary.observe_yard_shelter_shortfall(second, candidate.room);
    assert!(ordinary.construction_view().is_none());
    ordinary.s.resources[canvas].stored = stocked_canvas;
    ordinary.observe_yard_shelter_shortfall(second, candidate.room);
    ordinary.observe_yard_shelter_shortfall(second, candidate.room);
    assert_eq!(
        ordinary.construction_view().unwrap().requester,
        Some(second)
    );
    assert_eq!(ordinary.s.resources[canvas].stored, stocked_canvas);
    assert_eq!(
        ordinary
            .s
            .events
            .iter()
            .filter(|e| e.system == "construction" && e.kind == "requested")
            .count(),
        1
    );

    let (mut state, mut agents) = Sim::construction_scene(42, false).snapshot();
    let project = state.construction.as_mut().unwrap();
    let [bo, kit] = project.crew;
    let [wood, canvas] = project.resources;
    let yard = project.room;
    let market = state.data.rooms[yard].parent;
    let depot = state.data.resources[canvas].destination_room.unwrap();

    // Check the last delivery with the frame still waiting on its canvas.
    project.stage = BuildStage::Stage;
    project.staged_kg = [32, 6];
    state.clock.now = CONSTRUCTION_START;
    for agent in &mut agents {
        agent.end = 1200;
    }
    agents[bo].room = depot;
    agents[bo].target = depot;
    agents[bo].hunger = 0;
    agents[bo].fatigue = 0;
    let mut sim = Sim::restore(state, agents).unwrap();
    let before = sim.s.resources[canvas].stored;
    sim.s.resources[canvas].stored = 0;
    assert!(sim.construction_plan(bo).is_none());
    assert_eq!(sim.construction_view().unwrap().missing_kg, [0, 12]);
    assert_eq!(sim.construction_view().unwrap().staged_kg, [32, 6]);
    assert!(!sim.construction_shelters(yard));
    sim.s.resources[canvas].stored = before;

    let plan = sim.choose(bo).0;
    assert_eq!(plan.to, depot);
    sim.run_activity_plan(bo, plan);
    assert_eq!(sim.s.resources[canvas].stored, before - 12);
    assert_eq!(sim.get(bo).carried.unwrap().kg, 12);
    assert!(sim.construction_plan(kit).is_none());
    assert_eq!(sim.construction_view().unwrap().staged_kg, [32, 6]);

    let (state, mut agents) = round_trip(&sim).snapshot();
    // Start the final leg with the same load, skipping the ferry crossing.
    agents[bo].room = market;
    agents[bo].target = market;
    agents[bo].act = Wake;
    let mut sim = Sim::restore(state, agents).unwrap();
    let plan = sim.choose(bo).0;
    assert_eq!(plan.to, yard);
    sim.run_activity_plan(bo, plan);
    sim.advance(sim.get(bo).end);
    assert_eq!(sim.construction_view().unwrap().unloading, Some(bo));
    let mut sim = round_trip(&sim);
    sim.advance(sim.get(bo).end);
    assert_eq!(sim.s.resources[canvas].stored, before - 12);
    assert_eq!(sim.construction_view().unwrap().staged_kg, [32, 18]);
    assert_eq!(sim.construction_view().unwrap().stage, BuildStage::Frame);
    assert!(sim.get(bo).carried.is_none());
    assert!(!sim.construction_shelters(yard));

    let plan = sim.choose(kit).0;
    assert_eq!(plan.to, yard);
    sim.run_activity_plan(kit, plan);
    let mut sim = round_trip(&sim);
    sim.advance(sim.get(kit).end);
    assert_eq!(sim.construction_view().unwrap().staged_kg, [0, 18]);
    assert!(!sim.construction_shelters(yard));
    sim.advance(sim.get(kit).end);
    assert!(sim.construction_shelters(yard));
    assert_eq!(sim.construction_view().unwrap().staged_kg, [0, 0]);
    assert_eq!(sim.s.resources[canvas].stored, before - 12);
    assert_eq!(
        sim.s
            .events
            .iter()
            .filter(|e| e.system == "construction")
            .map(|e| (e.kind.as_str(), e.actor))
            .collect::<Vec<_>>(),
        [("pickup", bo), ("stage", bo), ("frame", kit), ("open", kit)]
    );
    assert_eq!(sim.s.resources[wood].stored, 64);
}
