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
            Self::Stage => Some(25),
            Self::Frame => Some(75),
            Self::Finish => Some(45),
            Self::Open => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Inspect => "Inspect and mark out the yard",
            Self::Stage => "Set aside timber and sailcloth",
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
        })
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
        data.rooms
            .get(self.room)
            .is_some_and(|r| r.key == "reach-hall-yard")
            && self.crew[0] != self.crew[1]
            && self.crew.iter().all(|&i| i < agents.len())
            && self
                .resources
                .iter()
                .zip(MATERIALS)
                .all(|(&id, (key, _))| data.resources.get(id).is_some_and(|r| r.key == key))
            && self.staged_kg == expected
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
    pub crew: [Id; 2],
    pub lead: Id,
    pub worker: Option<Id>,
    pub stage: BuildStage,
    pub staged_kg: [usize; 2],
    pub missing_kg: [usize; 2],
}

impl Sim {
    pub fn construction_scene(seed: u64, missing_canvas: bool) -> Self {
        let (mut state, mut agents) = Self::initial_state(seed, VILLAGE);
        let project = Project::hall_yard(&state.data).expect("Hall yard construction commission");
        for (n, resource) in project.resources.into_iter().enumerate() {
            state.resources[resource].stored = if n == 1 && missing_canvas {
                0
            } else {
                2 * MATERIALS[n].1 + state.data.resources[resource].daily_use
            };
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

    fn construction_shortage(&self, project: &Project) -> [usize; 2] {
        std::array::from_fn(|n| {
            let resource = project.resources[n];
            let free = self.s.resources[resource]
                .stored
                .saturating_sub(self.s.data.resources[resource].daily_use);
            MATERIALS[n].1.saturating_sub(free)
        })
    }

    pub fn construction_view(&self) -> Option<ConstructionView> {
        let project = self.s.construction.as_ref()?;
        Some(ConstructionView {
            room: project.room,
            crew: project.crew,
            lead: project.lead(),
            worker: project.shift.map(|(i, _)| i),
            stage: project.stage,
            staged_kg: project.staged_kg,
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
            || (project.stage == BuildStage::Stage && self.construction_shortage(project) != [0; 2])
        {
            return None;
        }
        Some(Plan {
            to: project.room,
            act: Wait,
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
        let Some(current) = self.construction_plan(i) else {
            self.start(i, Wait, self.get(i).room, 1);
            return true;
        };
        let project = self.s.construction.as_ref().unwrap();
        let end = self.s.clock.now + project.stage.minutes().unwrap();
        let Some(claim) = reservation::reserve(project.shift, (i, end)) else {
            return false;
        };
        self.start(i, Wait, current.to, end - self.s.clock.now);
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
            reservation::release(project.shift, holder, || project.shift = None);
        }
    }

    pub(super) fn finish_construction_shift(&mut self, i: Id) {
        let Some(project) = self.s.construction.as_ref() else {
            return;
        };
        let holder = (i, self.s.clock.now);
        let shortage =
            project.stage == BuildStage::Stage && self.construction_shortage(project) != [0; 2];
        let _ = reservation::commit(project.shift, holder, || {
            let project = self.s.construction.as_mut().unwrap();
            project.shift = None;
            let (next, kind, detail) = match project.stage {
                BuildStage::Inspect => (
                    BuildStage::Stage,
                    "inspect",
                    "marked out the Hall yard shelter",
                ),
                BuildStage::Stage if shortage => return None,
                BuildStage::Stage => {
                    for (n, resource) in project.resources.into_iter().enumerate() {
                        let kg = MATERIALS[n].1;
                        self.s.resources[resource].stored -= kg;
                        project.staged_kg[n] = kg;
                    }
                    (
                        BuildStage::Frame,
                        "stage",
                        "set aside 32 kg of timber and 18 kg of sailcloth for the Hall yard shelter",
                    )
                }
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
            let peer = (next == BuildStage::Frame)
                .then(|| project.lead())
                .filter(|&lead| lead != i);
            self.log(
                i,
                "construction",
                kind,
                peer,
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

    let mut sim = Sim::construction_scene(42, false);
    sim.advance(490);
    assert_eq!(sim.construction_view().unwrap().stage, BuildStage::Inspect);
    let [bo, kit] = sim.construction_view().unwrap().crew;
    assert_eq!(sim.construction_view().unwrap().worker, Some(bo));
    sim = round_trip(&sim);
    sim.advance(524);
    let resources = sim.s.construction.as_ref().unwrap().resources;
    let before = resources.map(|r| sim.s.resources[r].stored);
    assert_eq!(
        sim.construction_view().unwrap().worker,
        Some(bo),
        "{:?}",
        sim.construction_view()
    );
    sim.advance(525);
    let staged = sim.construction_view().unwrap();
    assert_eq!(staged.stage, BuildStage::Frame);
    assert_eq!(staged.staged_kg, [32, 18]);
    assert_eq!(staged.lead, kit);
    assert!(!sim.construction_shelters(staged.room));
    assert_eq!(
        resources.map(|r| sim.s.resources[r].stored),
        std::array::from_fn(|n| before[n] - MATERIALS[n].1),
    );

    let mut control = Sim::construction_scene(42, true);
    control.advance(525);
    control = round_trip(&control);
    control.advance(650);
    let paused = control.construction_view().unwrap();
    assert_eq!(paused.stage, BuildStage::Stage);
    assert!(paused.missing_kg[1] > 0);
    assert_eq!(paused.staged_kg, [0, 0]);
    assert!(control.s.resources[resources[0]].stored >= 32);
    assert!(!control.construction_shelters(paused.room));

    sim.advance(580);
    assert_eq!(sim.construction_view().unwrap().worker, Some(kit));
    sim = round_trip(&sim);
    sim.advance(605);
    assert_eq!(sim.construction_view().unwrap().staged_kg, [0, 18]);
    sim = round_trip(&sim);
    sim.advance(650);
    assert!(sim.construction_shelters(staged.room));
    sim = round_trip(&sim);
    sim.advance(680);
    assert_eq!(sim.construction_view().unwrap().staged_kg, [0, 0]);
    let events: Vec<_> = sim
        .s
        .events
        .iter()
        .filter(|e| e.system == "construction")
        .map(|e| (e.kind.as_str(), e.actor))
        .collect();
    assert_eq!(
        events,
        [
            ("inspect", bo),
            ("stage", bo),
            ("frame", kit),
            ("open", kit)
        ]
    );
}
