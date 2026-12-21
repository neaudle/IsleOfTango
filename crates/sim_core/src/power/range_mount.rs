//! The café range sits on a heavy cast stand. Ordinary cooking shifts at the
//! range work its bolts loose, and a loose range is taken out of use: the
//! range duty drops out of the café's shifts (`duty_has_power`), so the cooks
//! prep and serve instead until two Workshop hands re-seat it.
//!
//! Re-seating needs the range's weight taken off the stand. Tanny's Sunbeam
//! frame can hold it, so when the Workshop crew is called and Tanny is on
//! watch, healthy and able to reach the café kitchen, Tanny comes down and
//! holds it while the crew bolts it. When Tanny is unwell, asleep, worn out,
//! busy or still recharging from the last lift, the crew first sets up the
//! Workshop's floor props, and the range is back in use later. Afterwards
//! Tanny goes home to the perch to recharge before taking another lift.
use super::*;

/// Range shifts before the stand's bolts work loose.
pub(super) const RANGE_WEAR: u16 = 12;
/// The Workshop sends a crew out in its day hours only.
const CREW_FROM: Minute = 8 * 60;
const CREW_UNTIL: Minute = 17 * 60;
/// Setting up the floor props when nobody can take the weight.
pub(super) const PROP_MINUTES: Minute = 30;
/// Bolting the range back onto its stand once its weight is off.
pub(super) const SECURE_MINUTES: Minute = 20;
/// How long the Sunbeam frame charges at home after a lift.
pub(super) const CHARGE_MINUTES: Minute = 40;
/// How often a resident waiting at the range checks again.
const WAIT_STEP: Minute = 2;
/// How long after the call the crew waits for a Sunbeam on its way before
/// putting up the props itself.
const WAIT_FOR_ICON: Minute = 40;
/// How long the crew waits for a missing partner before standing down.
const WAIT_FOR_PARTNER: Minute = 90;

pub(super) const HOLDING: &str = "steadying the café range on the Sunbeam frame";
pub(super) const RECHARGING: &str = "recharging at the perch after holding the café range";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
enum Phase {
    #[default]
    Sound,
    /// Reported loose and out of use; no crew has set out yet.
    Loose { report: u64 },
    /// Two Workshop hands walking to the café, or waiting there.
    Gathering {
        crew: [Id; 2],
        called: u64,
        at: Minute,
    },
    /// Nobody can hold the range: the crew is setting up floor props.
    Propping {
        crew: [Id; 2],
        until: Minute,
        event: u64,
    },
    /// The weight is off the stand and the crew is bolting it down.
    Securing {
        crew: [Id; 2],
        due: Minute,
        braced: Option<Id>,
        event: u64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Stage {
    Coming,
    Holding,
    Returning,
    Charging,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Brace {
    who: Id,
    stage: Stage,
    since: Minute,
}

/// The last time the range was re-seated: when it went out of use, when it
/// came back, who held it (if anyone) and which two hands bolted it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RangeRepair {
    pub loosened: Minute,
    pub secured: Minute,
    pub braced: Option<Id>,
    pub crew: [Id; 2],
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct RangeMount {
    wear: u16,
    phase: Phase,
    #[serde(default)]
    brace: Option<Brace>,
    #[serde(default)]
    loosened: Minute,
    #[serde(default)]
    last: Option<RangeRepair>,
}

impl RangeMount {
    pub(super) fn out_of_use(&self) -> bool {
        self.phase != Phase::Sound
    }

    pub(super) fn last(&self) -> Option<RangeRepair> {
        self.last
    }

    pub(super) fn activity(&self, i: Id) -> Option<&'static str> {
        if let Some(b) = self.brace
            && b.who == i
        {
            return Some(match b.stage {
                Stage::Coming => "coming to steady the café range on the Sunbeam frame",
                Stage::Holding => HOLDING,
                Stage::Returning => "heading back to the perch to recharge",
                Stage::Charging => RECHARGING,
            });
        }
        match self.phase {
            Phase::Gathering { crew, .. } if crew.contains(&i) => {
                Some("going to re-seat the loose café range")
            }
            Phase::Propping { crew, .. } if crew.contains(&i) => {
                Some("setting up floor props under the café range because Tanny is away")
            }
            Phase::Securing {
                crew,
                braced: Some(_),
                ..
            } if crew.contains(&i) => Some("bolting the café range down while Tanny holds it"),
            Phase::Securing { crew, .. } if crew.contains(&i) => {
                Some("bolting the café range down on floor props")
            }
            _ => None,
        }
    }
}

impl Sim {
    fn range_sites(&self) -> Option<(Id, Id)> {
        let rooms = &self.s.data.rooms;
        Some((
            rooms.iter().position(|r| r.key == CAFE)?,
            rooms.iter().position(|r| r.key == WORKSHOP)?,
        ))
    }

    /// The Icon whose Sunbeam frame can take a heavy fixture's weight.
    fn sunbeam(&self) -> Option<Id> {
        self.s
            .data
            .active_residents()
            .find(|p| {
                p.machine
                    .as_ref()
                    .is_some_and(|m| m.platform.contains("Sunbeam"))
            })
            .map(|p| p.id)
    }

    fn range_log(
        &mut self,
        i: Id,
        kind: &str,
        peer: Option<Id>,
        detail: String,
        parents: Vec<u64>,
    ) -> u64 {
        let room = self.range_sites().map_or(0, |(cafe, _)| cafe);
        self.log(
            i,
            "kitchen",
            kind,
            peer,
            detail,
            Payload::KitchenRepair { room },
            parents,
        )
    }

    fn range_crew_names(&self, crew: [Id; 2]) -> String {
        let people = &self.s.data.people;
        format!("{} and {}", people[crew[0]].name, people[crew[1]].name)
    }

    /// One more range shift on the stand. Called for every logged shift.
    pub(crate) fn wear_range(&mut self, i: Id, duty: Id) {
        if self.s.data.duties[duty].key != RANGE || self.s.power.range.phase != Phase::Sound {
            return;
        }
        if self.range_sites().is_none() {
            return;
        }
        self.s.power.range.wear += 1;
        if self.s.power.range.wear < RANGE_WEAR {
            return;
        }
        let name = self.s.data.people[i].name.clone();
        let report = self.range_log(
            i,
            "range loose",
            None,
            format!(
                "{name} felt the café range rock on its stand at the end of the shift and took it out of use. Nobody can cook at the range until a Workshop crew re-seats it."
            ),
            vec![],
        );
        let now = self.s.clock.now;
        let mount = &mut self.s.power.range;
        mount.wear = 0;
        mount.phase = Phase::Loose { report };
        mount.loosened = now;
        // Anyone still cooking at the range moves to another café duty.
        self.replace_unpowered_duties();
    }

    /// Workshop hands and the Sunbeam Icon working on a loose range.
    pub(crate) fn continue_range_repair(&mut self, i: Id) -> bool {
        let (phase, brace) = (self.s.power.range.phase, self.s.power.range.brace);
        if phase == Phase::Sound && brace.is_none() {
            return false;
        }
        let Some((cafe, workshop)) = self.range_sites() else {
            return false;
        };
        if brace.is_some_and(|b| b.who == i) {
            return self.continue_range_brace(i, cafe);
        }
        let now = self.s.clock.now;
        match phase {
            Phase::Sound => false,
            Phase::Loose { report } => self.call_range_crew(i, report, cafe, workshop),
            Phase::Gathering { crew, called, at } if crew.contains(&i) => {
                self.gather_range_crew(i, crew, called, at, cafe)
            }
            Phase::Propping { crew, until, event } if crew.contains(&i) => {
                if now < until {
                    let here = self.get(i).room;
                    self.start(i, Wait, here, until - now);
                } else {
                    self.s.power.range.phase = Phase::Securing {
                        crew,
                        due: now + SECURE_MINUTES,
                        braced: None,
                        event,
                    };
                    for k in crew {
                        self.restart_at_range(k, cafe, SECURE_MINUTES);
                    }
                }
                true
            }
            Phase::Securing {
                crew,
                due,
                braced,
                event,
            } if crew.contains(&i) => {
                if now < due {
                    let here = self.get(i).room;
                    self.start(i, Wait, here, due - now);
                    return true;
                }
                self.finish_range(i, crew, braced, event);
                false
            }
            _ => false,
        }
    }

    /// A Workshop hand at the bench who could go out to the café now.
    fn range_hand_free(&self, j: Id, workshop: Id, due: bool) -> bool {
        let p = &self.s.data.people[j];
        let a = self.get(j);
        let now = self.s.clock.now;
        let act_free = if due {
            a.end == now && matches!(a.act, Work | Wait | Travel)
        } else {
            a.act == Work
        };
        p.is_active()
            && p.job == workshop
            && p.machine.is_none()
            && p.age >= 16
            && a.room == workshop
            && act_free
            && a.workshop_task.is_none()
            && a.ill_until <= now
            && self.s.power.repair_activity(j).is_none()
    }

    fn call_range_crew(&mut self, i: Id, report: u64, cafe: Id, workshop: Id) -> bool {
        let now = self.s.clock.now;
        if !(CREW_FROM..CREW_UNTIL).contains(&(now % 1440))
            || !self.range_hand_free(i, workshop, true)
            || self.s.data.route_for(i, workshop, cafe).is_none()
        {
            return false;
        }
        let Some(j) =
            (0..self.agents.len()).find(|&j| j != i && self.range_hand_free(j, workshop, false))
        else {
            return false;
        };
        let crew = [i, j];
        let names = self.range_crew_names(crew);
        let called = self.range_log(
            i,
            "range crew called",
            Some(j),
            format!("{names} left the Workshop to re-seat the café range on its stand."),
            vec![report],
        );
        self.s.power.range.phase = Phase::Gathering {
            crew,
            called,
            at: now,
        };
        for k in crew {
            self.return_tools(k, workshop);
            self.walk_to_range(k, cafe);
        }
        self.call_sunbeam(called, cafe);
        true
    }

    /// Why the Sunbeam Icon cannot come and take the weight now, if not.
    fn sunbeam_away(&self, t: Id, cafe: Id) -> Option<&'static str> {
        let a = self.get(t);
        let now = self.s.clock.now;
        let minute = now % 1440;
        let kitchen_open = self
            .s
            .data
            .duties
            .iter()
            .find(|d| d.key == RANGE)
            .is_some_and(|d| (d.from..d.until).contains(&minute));
        if self.s.power.range.brace.is_some() {
            Some("is still recharging at the perch after the last lift")
        } else if a.ill_until > now {
            Some("is laid up")
        } else if a.act == Sleep {
            Some("is asleep at the perch")
        } else if a.fatigue >= 850 || a.strain >= 350 {
            Some("is too worn down to take the weight")
        } else if a.act != Work || a.workshop_task.is_some() {
            Some("is busy elsewhere")
        } else if !kitchen_open || self.s.data.route_for(t, a.room, cafe).is_none() {
            Some("cannot get into the café kitchen")
        } else {
            None
        }
    }

    /// The Icon hears the crew has been called and decides whether to come.
    fn call_sunbeam(&mut self, called: u64, cafe: Id) {
        let Some(t) = self.sunbeam() else {
            return;
        };
        let name = self.s.data.people[t].name.clone();
        if let Some(reason) = self.sunbeam_away(t, cafe) {
            self.range_log(
                t,
                "range brace missed",
                None,
                format!(
                    "{name} {reason}, so the Workshop crew will have to set up floor props under the café range."
                ),
                vec![called],
            );
            return;
        }
        self.range_log(
            t,
            "range brace offered",
            None,
            format!(
                "{name} heard the café range had worked loose and left the watch to take its weight on the Sunbeam frame while the Workshop crew re-seats it."
            ),
            vec![called],
        );
        self.s.power.range.brace = Some(Brace {
            who: t,
            stage: Stage::Coming,
            since: self.s.clock.now,
        });
        let here = self.get(t).room;
        self.return_tools(t, here);
        self.walk_to_range(t, cafe);
    }

    fn gather_range_crew(
        &mut self,
        i: Id,
        crew: [Id; 2],
        called: u64,
        at: Minute,
        cafe: Id,
    ) -> bool {
        let now = self.s.clock.now;
        if self.get(i).room != cafe {
            self.walk_to_range(i, cafe);
            return true;
        }
        let other = if crew[0] == i { crew[1] } else { crew[0] };
        if self.get(other).room != cafe {
            if now >= at + WAIT_FOR_PARTNER {
                // The partner was kept elsewhere: stand down and let the
                // next free pair take it on.
                self.s.power.range.phase = Phase::Loose { report: called };
                return false;
            }
            self.start(i, Wait, cafe, WAIT_STEP);
            return true;
        }
        let brace = self.s.power.range.brace;
        let holding = brace
            .filter(|b| b.stage == Stage::Holding && self.get(b.who).room == cafe)
            .map(|b| b.who);
        let coming = brace.is_some_and(|b| b.stage == Stage::Coming);
        if holding.is_none() && coming && now < at + WAIT_FOR_ICON {
            self.start(i, Wait, cafe, WAIT_STEP);
            return true;
        }
        let names = self.range_crew_names(crew);
        if let Some(t) = holding {
            let tanny = self.s.data.people[t].name.clone();
            let event = self.range_log(
                t,
                "range braced",
                Some(i),
                format!(
                    "{tanny} took the café range's weight on the Sunbeam frame while {names} bolted it back onto its stand."
                ),
                vec![called],
            );
            self.s.power.range.phase = Phase::Securing {
                crew,
                due: now + SECURE_MINUTES,
                braced: Some(t),
                event,
            };
            for k in [crew[0], crew[1], t] {
                self.restart_at_range(k, cafe, SECURE_MINUTES);
            }
        } else {
            let event = self.range_log(
                i,
                "range props",
                Some(other),
                format!(
                    "With nobody to take the range's weight, {names} set up the Workshop's floor props under the café range before they can bolt it down."
                ),
                vec![called],
            );
            self.s.power.range.phase = Phase::Propping {
                crew,
                until: now + PROP_MINUTES,
                event,
            };
            for k in crew {
                self.restart_at_range(k, cafe, PROP_MINUTES);
            }
        }
        true
    }

    fn finish_range(&mut self, i: Id, crew: [Id; 2], braced: Option<Id>, event: u64) {
        let now = self.s.clock.now;
        let names = self.range_crew_names(crew);
        let other = if crew[0] == i { crew[1] } else { crew[0] };
        let help = match braced {
            Some(t) => format!(
                " {} held it, so nobody had to set up floor props.",
                self.s.data.people[t].name
            ),
            None => " The floor props had to go up first, so it took longer.".to_string(),
        };
        self.range_log(
            i,
            "range secured",
            Some(other),
            format!(
                "{names} have the café range bolted back onto its stand. Cooking at the range can start again.{help}"
            ),
            vec![event],
        );
        let mount = &mut self.s.power.range;
        mount.phase = Phase::Sound;
        mount.last = Some(RangeRepair {
            loosened: mount.loosened,
            secured: now,
            braced,
            crew,
        });
    }

    fn continue_range_brace(&mut self, i: Id, cafe: Id) -> bool {
        let now = self.s.clock.now;
        let Some(mut brace) = self.s.power.range.brace else {
            return false;
        };
        let home = self.s.data.people[i].home;
        let phase = self.s.power.range.phase;
        let needed = match phase {
            Phase::Gathering { .. } => true,
            Phase::Securing {
                braced: Some(t),
                due,
                ..
            } => t == i && now < due,
            _ => false,
        };
        match brace.stage {
            Stage::Coming | Stage::Holding if needed => {
                if self.get(i).room != cafe {
                    self.walk_to_range(i, cafe);
                    return true;
                }
                if brace.stage == Stage::Coming {
                    brace.stage = Stage::Holding;
                    brace.since = now;
                    self.s.power.range.brace = Some(brace);
                }
                let hold = match phase {
                    Phase::Securing { due, .. } => due - now,
                    _ => WAIT_STEP,
                };
                self.start(i, Wait, cafe, hold);
                true
            }
            Stage::Coming | Stage::Holding => {
                let held = brace.stage == Stage::Holding
                    && match phase {
                        Phase::Securing { braced, .. } => braced == Some(i),
                        Phase::Sound => {
                            self.s.power.range.last.is_some_and(|r| r.braced == Some(i))
                        }
                        _ => false,
                    };
                let name = self.s.data.people[i].name.clone();
                let perch = self.s.data.rooms[home].name.clone();
                let detail = if held {
                    format!(
                        "{name} let the café range settle onto its new bolts and headed back to {perch} to recharge."
                    )
                } else {
                    format!(
                        "The crew went ahead with floor props, so {name} headed back to {perch} to recharge."
                    )
                };
                self.range_log(i, "range brace released", None, detail, vec![]);
                brace.stage = Stage::Returning;
                brace.since = now;
                self.s.power.range.brace = Some(brace);
                self.walk_to_range(i, home);
                true
            }
            Stage::Returning => {
                if self.get(i).room != home {
                    self.walk_to_range(i, home);
                    return true;
                }
                brace.stage = Stage::Charging;
                brace.since = now;
                self.s.power.range.brace = Some(brace);
                self.start(i, Wait, home, CHARGE_MINUTES);
                true
            }
            Stage::Charging => {
                if now < brace.since + CHARGE_MINUTES {
                    self.start(i, Wait, home, brace.since + CHARGE_MINUTES - now);
                    return true;
                }
                self.s.power.range.brace = None;
                false
            }
        }
    }

    /// Replace whatever the resident is doing with a wait at the range.
    fn restart_at_range(&mut self, k: Id, cafe: Id, minutes: Minute) {
        let end = self.get(k).end;
        self.s.clock.queue.remove(&(end, k));
        self.start(k, Wait, cafe, minutes);
    }

    /// Walk to a room, stopping at each leg so the repair is rechecked.
    fn walk_to_range(&mut self, i: Id, to: Id) {
        if self.get(i).room == to {
            self.restart_at_range(i, to, WAIT_STEP);
            return;
        }
        self.run_activity_plan(
            i,
            Plan {
                act: Wait,
                to,
                peer: None,
                score: 0,
                why: None,
                packed: None,
                chore: None,
                visit: None,
                errand: None,
            },
        );
        self.edit(i).plan = None;
    }
}

/// The minute the paired range scene opens: mid-morning, Workshop hours.
pub const RANGE_SCENE_MINUTE: Minute = 10 * 60;

impl Sim {
    /// The same loose range with Tanny on watch or laid up. Lio Park is one
    /// minute from the end of the range shift that works it loose; Bo Vale is
    /// due a fresh choice at the Workshop and Kit Snow is at the bench.
    pub fn reach_range_scene(seed: u64, sunbeam_free: bool) -> Self {
        let now = RANGE_SCENE_MINUTE;
        let (mut state, mut agents) = Self::initial_state(seed, VILLAGE);
        let find = |name: &str| state.data.people.iter().position(|p| p.name == name);
        let cook = find("Lio Park").expect("Lio Park");
        let bo = find("Bo Vale").expect("Bo Vale");
        let kit = find("Kit Snow").expect("Kit Snow");
        let tanny = state
            .data
            .people
            .iter()
            .position(|p| {
                p.machine
                    .as_ref()
                    .is_some_and(|m| m.platform.contains("Sunbeam"))
            })
            .expect("Tanny");
        state.clock.now = now;
        state.power.range.wear = RANGE_WEAR - 1;
        for a in &mut agents {
            a.start += now;
            a.end += now;
        }
        for (k, due) in [(cook, 1), (bo, 2), (kit, 400), (tanny, 400)] {
            let job = state.data.people[k].job;
            let a = &mut agents[k];
            a.room = job;
            a.target = job;
            a.act = Wait;
            a.end = now + due;
            a.last_chat = now;
        }
        if !sunbeam_free {
            agents[tanny].ill_until = now + 1440;
        }
        let mut sim = Self::restore(state, agents).expect("valid Reach range scene");
        let range = sim.s.data.duties.iter().position(|d| d.key == RANGE);
        for (k, minutes, duty) in [(cook, 1, range), (kit, 300, None), (tanny, 300, None)] {
            let end = sim.get(k).end;
            sim.s.clock.queue.remove(&(end, k));
            let room = sim.get(k).room;
            sim.edit(k).duty = duty;
            sim.start(k, Work, room, minutes);
        }
        sim
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tanny_holds_the_cafe_range_or_the_crew_props_it_and_cooks_wait_longer() {
        let mut out_of_use = Vec::new();
        for free in [true, false] {
            let mut sim = Sim::reach_range_scene(42, free);
            let tanny = sim.sunbeam().unwrap();
            sim.advance(RANGE_SCENE_MINUTE + 2);
            assert!(sim.s.power.range_out_of_use());
            assert!(!sim.duty_has_power(RANGE));
            let (mut held, mut propped, mut charged) = (false, false, false);
            for minute in RANGE_SCENE_MINUTE + 3..RANGE_SCENE_MINUTE + 360 {
                sim.advance(minute);
                let phase = sim.s.power.range.phase;
                held |= matches!(phase, Phase::Securing { braced: Some(t), .. } if t == tanny)
                    && sim.s.power.kitchen_activity(tanny) == Some(HOLDING);
                propped |= matches!(phase, Phase::Propping { .. });
                charged |= sim.s.power.kitchen_activity(tanny) == Some(RECHARGING);
            }
            let repair = sim.s.power.last_range_repair().expect("range re-seated");
            assert_eq!(repair.braced, free.then_some(tanny));
            assert_eq!((held, propped, charged), (free, !free, free));
            assert!(!repair.crew.contains(&tanny));
            assert!(!sim.s.power.range_out_of_use());
            assert!(sim.duty_has_power(RANGE));
            let kinds: Vec<_> = sim
                .s
                .events
                .iter()
                .filter(|e| matches!(e.payload, Payload::KitchenRepair { .. }))
                .map(|e| e.kind.clone())
                .collect();
            assert!(kinds.contains(&"range secured".to_string()), "{kinds:?}");
            assert_eq!(
                kinds.contains(&"range brace missed".to_string()),
                !free,
                "{kinds:?}"
            );
            // A saved and restored island keeps the finished repair.
            let (state, agents) = sim.snapshot();
            let sim = Sim::restore(state, agents).unwrap();
            assert_eq!(sim.s.power.last_range_repair(), Some(repair));
            out_of_use.push(repair.secured - repair.loosened);
        }
        assert!(
            out_of_use[0] < out_of_use[1],
            "Tanny's brace should put the range back in use sooner: {out_of_use:?}"
        );
    }
}
