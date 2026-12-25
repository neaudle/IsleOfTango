//! The first toolsmithing operation uses two samples from the existing basalt
//! stock. A sample stays with the lesson if work is interrupted.

use super::*;

const SAMPLE_MINUTES: Minute = 45;
const SAMPLE_KG: usize = 1;

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct ToolLesson {
    demonstrated: Option<(Id, u64)>,
    practiced: Option<u64>,
    /// The current sample, already deducted from workshop stock.
    blank: bool,
    pub active: Option<ToolLessonSession>,
}

impl ToolLesson {
    pub(crate) fn is_empty(&self) -> bool {
        self.demonstrated.is_none() && !self.blank
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct ToolLessonSession {
    pub teacher: Id,
    pub practice: bool,
    teacher_start: Minute,
    started: u64,
}

impl Sim {
    fn tool_operation(&self, room: Id) -> Option<(Id, Id, Id)> {
        if self.s.data.rooms[room].key != "reach-workshop" {
            return None;
        }
        let (id, recipe) = self
            .s
            .data
            .recipes
            .iter()
            .enumerate()
            .find(|(_, recipe)| recipe.work_room == room && recipe.key == "stone-chisel")?;
        let basalt = recipe
            .inputs
            .iter()
            .find(|input| self.s.data.resources[input.resource_id].key == "basalt")?;
        Some((id, recipe.specialty_id?, basalt.resource_id))
    }

    pub(super) fn is_tool_training(&self, specialty: Id, room: Id) -> bool {
        self.tool_operation(room)
            .is_some_and(|(_, s, _)| s == specialty)
    }

    fn tool_mentor(&self, pupil: Id, room: Id, specialty: Id, until: Minute) -> Option<Id> {
        let pupil_state = self.get(pupil);
        let teacher_wanted = pupil_state
            .tool_lesson
            .demonstrated
            .map(|(teacher, _)| teacher)
            .or_else(|| {
                pupil_state
                    .request
                    .filter(|ask| ask.specialty == specialty)
                    .map(|ask| ask.teacher)
            });
        self.present[room].iter().copied().find(|&teacher| {
            if teacher == pupil
                || teacher_wanted.is_some_and(|wanted| wanted != teacher)
                || !self.has_specialty(teacher, specialty)
            {
                return false;
            }
            let a = self.get(teacher);
            a.act == Act::Work
                && a.target == room
                && a.end >= until
        })
    }

    // Routing and the actual start must agree. Keep a worker back from the
    // Cut only for a demonstration or practice that can start now.
    fn bench_teacher(&self, pupil: Id, room: Id, specialty: Id, resource: Id) -> Option<Id> {
        let lesson = self.get(pupil).tool_lesson;
        if lesson.practiced.is_some()
            || self.s.data.people[pupil].machine.is_some()
            || self.has_specialty(pupil, specialty)
            || (!lesson.blank
                && self.s.resources[resource].stored
                    < SAMPLE_KG + self.s.data.resources[resource].daily_use)
            || self.present[room]
                .iter()
                .any(|&other| self.get(other).tool_lesson.active.is_some())
        {
            return None;
        }
        self.tool_mentor(pupil, room, specialty, self.s.clock.now + SAMPLE_MINUTES)
    }

    pub(super) fn tool_lesson_at_bench(&self, pupil: Id, room: Id) -> bool {
        self.tool_operation(room).is_some_and(|(_, specialty, resource)| {
            self.bench_teacher(pupil, room, specialty, resource).is_some()
        })
    }

    pub(super) fn begin_tool_lesson(&mut self, pupil: Id, room: Id) -> Option<Minute> {
        let (recipe, specialty, resource) = self.tool_operation(room)?;
        if self.get(pupil).room != room {
            return None;
        }
        let teacher = self.bench_teacher(pupil, room, specialty, resource)?;
        let lesson = self.get(pupil).tool_lesson;
        let kg = if lesson.blank {
            0
        } else {
            self.s.resources[resource].stored -= SAMPLE_KG;
            self.edit(pupil).tool_lesson.blank = true;
            SAMPLE_KG
        };
        let practice = lesson.demonstrated.is_some();
        let mentor = &self.s.data.people[teacher].name;
        let learner = &self.s.data.people[pupil].name;
        let (kind, detail) = match (practice, kg > 0) {
            (false, true) => (
                "showing",
                format!(
                    "{mentor} takes 1 kg of workshop basalt and shows {learner} how to shape a chisel blank"
                ),
            ),
            (true, true) => (
                "handoff",
                format!("{mentor} hands {learner} 1 kg of workshop basalt to shape at the bench"),
            ),
            (false, false) => (
                "resume-demo",
                format!("{mentor} resumes showing {learner} how to shape the blank"),
            ),
            (true, false) => (
                "resume-practice",
                format!("{learner} takes up the same blank again with {mentor}"),
            ),
        };
        let teacher_start = self.get(teacher).start;
        let started = self.log(
            pupil,
            "skills",
            kind,
            Some(teacher),
            detail,
            Payload::BenchLesson {
                recipe,
                resource,
                kg,
                practice,
                minutes: 0,
            },
            lesson
                .demonstrated
                .into_iter()
                .map(|(_, event)| event)
                .collect(),
        );
        let a = self.edit(pupil);
        a.duty = None;
        a.tool_lesson.active = Some(ToolLessonSession {
            teacher,
            practice,
            teacher_start,
            started,
        });
        Some(SAMPLE_MINUTES)
    }

    pub fn active_tool_lesson(&self, pupil: Id) -> Option<ToolLessonSession> {
        let a = self.get(pupil);
        let session = a.tool_lesson.active?;
        let mentor = self.get(session.teacher);
        (a.act == Act::Work
            && mentor.room == a.room
            && mentor.target == a.room
            && mentor.act == Act::Work
            && mentor.start == session.teacher_start
            && mentor.end >= self.s.clock.now)
            .then_some(session)
    }

    pub(super) fn pause_tool_lesson(&mut self, pupil: Id) {
        if let Some(session) = self.edit(pupil).tool_lesson.active.take() {
            let (recipe, _, resource) = self.tool_operation(self.get(pupil).room).unwrap();
            self.log(
                pupil,
                "skills",
                "paused",
                Some(session.teacher),
                format!(
                    "{} sets the blank aside until the bench lesson can resume",
                    self.s.data.people[pupil].name
                ),
                Payload::BenchLesson {
                    recipe,
                    resource,
                    kg: 0,
                    practice: session.practice,
                    minutes: 0,
                },
                vec![session.started],
            );
        }
    }

    pub(super) fn finish_tool_lesson(&mut self, pupil: Id) -> bool {
        if self.get(pupil).tool_lesson.active.is_none() {
            return false;
        }
        let Some(session) = self.active_tool_lesson(pupil) else {
            self.pause_tool_lesson(pupil);
            return true;
        };
        let room = self.get(pupil).room;
        let (recipe, specialty, resource) = self.tool_operation(room).unwrap();
        let mentor = &self.s.data.people[session.teacher].name;
        let learner = &self.s.data.people[pupil].name;
        let (actor, peer, kind, detail) = if session.practice {
            (
                pupil,
                session.teacher,
                "practiced",
                format!("{learner} shaped the basalt blank while {mentor} watched"),
            )
        } else {
            (
                session.teacher,
                pupil,
                "demonstrated",
                format!("{mentor} shaped a basalt blank at the chisel bench for {learner}"),
            )
        };
        let event = self.log(
            actor,
            "skills",
            kind,
            Some(peer),
            detail,
            Payload::BenchLesson {
                recipe,
                resource,
                kg: 0,
                practice: session.practice,
                minutes: SAMPLE_MINUTES,
            },
            vec![session.started],
        );
        let lesson = &mut self.edit(pupil).tool_lesson;
        lesson.active = None;
        lesson.blank = false;
        if session.practice {
            lesson.practiced = Some(event);
            self.credit_lesson(
                pupil,
                session.teacher,
                specialty,
                SAMPLE_MINUTES,
                vec![event],
            );
        } else {
            lesson.demonstrated = Some((session.teacher, event));
        }
        true
    }

    // Settle each stretch of shared work when the first shift ends. If
    // both finish together the pupil counts it, regardless of finish order.
    pub(super) fn continue_tool_training(&mut self, worker: Id, room: Id) {
        let Some((_, specialty, _)) = self.tool_operation(room) else {
            return;
        };
        let now = self.s.clock.now;
        if self.has_specialty(worker, specialty) {
            let pupils: Vec<_> = self.present[room]
                .iter()
                .copied()
                .filter(|&i| {
                    let a = self.get(i);
                    a.act == Act::Work
                        && a.target == room
                        && a.end > now
                        && a.tool_lesson.demonstrated.is_some_and(|(mentor, _)| mentor == worker)
                        && !self.has_specialty(i, specialty)
                })
                .collect();
            for pupil in pupils {
                self.shared_tool_minutes(pupil, worker, specialty);
            }
        } else if self.get(worker).tool_lesson.practiced.is_some()
            && let Some(teacher) = self.tool_mentor(worker, room, specialty, now)
        {
            self.shared_tool_minutes(worker, teacher, specialty);
        }
    }

    fn shared_tool_minutes(&mut self, pupil: Id, teacher: Id, specialty: Id) {
        let a = self.get(pupil);
        let Some(practice) = a.tool_lesson.practiced else {
            return;
        };
        let minutes = self.s.clock.now - a.start.max(self.get(teacher).start);
        if minutes > 0 {
            self.credit_lesson(pupil, teacher, specialty, minutes, vec![practice]);
        }
    }

    pub(super) fn validate_tool_lesson(data: &Content, i: Id, a: &Agent) -> bool {
        let lesson = a.tool_lesson;
        lesson
            .demonstrated
            .is_none_or(|(teacher, _)| teacher != i && teacher < data.people.len())
            && (lesson.practiced.is_none() || (lesson.demonstrated.is_some() && !lesson.blank))
            && lesson.active.is_none_or(|session| {
                lesson.blank
                    && a.act == Act::Work
                    && a.target == a.room
                    && a.end.checked_sub(a.start) == Some(SAMPLE_MINUTES)
                    && session.teacher != i
                    && session.teacher < data.people.len()
                    && data
                        .rooms
                        .get(a.room)
                        .is_some_and(|room| room.key == "reach-workshop")
                    && data.recipes.iter().any(|r| {
                        r.work_room == a.room
                            && r.key == "stone-chisel"
                            && r.specialty_id.is_some()
                            && r.inputs
                                .iter()
                                .any(|input| data.resources[input.resource_id].key == "basalt")
                    })
                    && session.practice == lesson.demonstrated.is_some()
            })
    }
}

#[test]
fn the_apprentice_keeps_only_the_minutes_shared_with_the_mentor() {
    let mut sim = Sim::new(42, VILLAGE);
    let room = sim.s.data.rooms.iter().position(|r| r.key == "reach-workshop").unwrap();
    let (recipe, skill, basalt) = sim.tool_operation(room).unwrap();
    let worker = |trained| {
        sim.active_residents()
            .find(|p| p.job == room && sim.has_specialty(p.id, skill) == trained)
            .unwrap().id
    };
    let (mentor, pupil) = (worker(true), worker(false));
    for i in [mentor, pupil] {
        let old = sim.get(i).room;
        sim.present[old].remove(&i);
        sim.present[room].insert(i);
        sim.edit(i).room = room;
    }
    let reserve = sim.s.data.resources[basalt].daily_use;
    sim.s.resources[basalt].stored = reserve + 2;
    sim.start(mentor, Act::Work, room, 120);
    for end in [45, 90] {
        sim.start(pupil, Act::Work, room, 100);
        sim.s.clock.now = end;
        assert!(sim.finish_tool_lesson(pupil));
    }
    assert_eq!(sim.s.resources[basalt].stored, reserve);
    assert_eq!(sim.get(pupil).lessons[&skill], 45);

    sim.start(pupil, Act::Work, room, 100);
    sim.s.clock.now = 120;
    sim.continue_tool_training(mentor, room);
    assert_eq!(sim.get(pupil).lessons[&skill], 75);

    // A ten-minute break, then both finish at the same time.
    sim.s.clock.now = 130;
    sim.start(mentor, Act::Work, room, 60);
    sim.s.clock.now = 190;
    sim.continue_tool_training(mentor, room);
    sim.continue_tool_training(pupil, room);
    assert_eq!(sim.get(pupil).lessons[&skill], 135);
    assert!(!sim.may_make(pupil, &sim.s.data.recipes[recipe]));

    sim.start(mentor, Act::Work, room, 120);
    sim.start(pupil, Act::Work, room, 45);
    sim.s.clock.now = 235;
    sim.continue_tool_training(pupil, room);
    assert!(sim.may_make(pupil, &sim.s.data.recipes[recipe]));
    assert!(!sim.get(pupil).lessons.contains_key(&skill));
}
