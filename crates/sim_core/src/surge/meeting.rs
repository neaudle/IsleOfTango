//! Lantern Bay's repair meeting.
//!
//! When one gale both tears the ferry gangway off its hinge and brings the
//! ridge line down, the yard's one toolbox can go with only one repair at a
//! time. A council clerk calls the works crew, the ferry pilot and a Radio
//! operator to the Pier walk. Each voice argues for their service, and the
//! decision sets which repair goes first. The other repair waits for the
//! toolbox, and the losing side's objection is kept in the surge's story.
//!
//! The meeting only changes the order of two repairs the island already
//! makes. With one outage, or no pole in the depot, nobody meets and both
//! crews work as before.

use super::*;

/// Time for the people called to walk to the Pier walk.
const GATHER: Minute = 25;
/// How long they talk once gathered before the clerk sums up.
const TALK: Minute = 20;
/// Called between the ferry crew's 06:00 start and 15:00, so the decision
/// lands before the works van stops going out at 16:00.
const CALL_HOURS: std::ops::Range<Minute> = 360..900;
/// The clerk never sums up before 07:30, so people called at the start of
/// the day have time to wake and walk over.
const EARLIEST_SUM_UP: Minute = 450;
/// A decision stops holding the other repair after this long, so a gangway a
/// lasting wind keeps shut never strands the line for days, or the reverse.
const HOLD_LIMIT: Minute = 1440;

/// Which repair the meeting sends the yard toolbox to first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RepairChoice {
    /// The toolbox stays at the ferry; the works van waits in the yard.
    Gangway,
    /// The works van takes the toolbox to the downed line; the gangway waits.
    Line,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct RepairMeeting {
    venue: Id,
    starts: Minute,
    ends: Minute,
    chair: Id,
    ferry_voice: Id,
    line_voice: Id,
    crew: [Id; 2],
    called: u64,
    /// The choice, when it was made and its event.
    #[serde(default)]
    decided: Option<(RepairChoice, Minute, u64)>,
    /// Who was standing on the Pier walk when the clerk summed up.
    #[serde(default)]
    present: Vec<Id>,
    /// The held side has been told once why it is waiting.
    #[serde(default)]
    wait_noted: bool,
}

impl RepairMeeting {
    fn people(&self) -> Vec<Id> {
        let mut people = Vec::new();
        for j in [
            self.chair,
            self.ferry_voice,
            self.line_voice,
            self.crew[0],
            self.crew[1],
        ] {
            if !people.contains(&j) {
                people.push(j);
            }
        }
        people
    }
}

/// The meeting as the observer sees it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RepairMeetingView {
    /// Where they meet: the Pier walk.
    pub venue: Id,
    /// When the people called should have gathered, and when the clerk sums up.
    pub starts: Minute,
    pub ends: Minute,
    /// The council clerk who called it.
    pub chair: Id,
    /// Who speaks for the ferry crossing and for the ridge line.
    pub ferry_voice: Id,
    pub line_voice: Id,
    /// The works crew whose toolbox is being allocated.
    pub crew: [Id; 2],
    pub choice: Option<RepairChoice>,
    /// Who stood in the meeting when it decided; empty before that.
    pub present: Vec<Id>,
}

impl Sim {
    fn bay_meeting(&self) -> Option<&RepairMeeting> {
        self.s
            .surge
            .as_ref()?
            .gangway_damage
            .as_ref()?
            .meeting
            .as_ref()
    }

    fn bay_meeting_mut(&mut self) -> Option<&mut RepairMeeting> {
        self.s
            .surge
            .as_mut()?
            .gangway_damage
            .as_mut()?
            .meeting
            .as_mut()
    }

    /// Lantern Bay's open repair meeting, from the call until the gangway it
    /// was about is fitted.
    pub fn bay_repair_meeting(&self) -> Option<RepairMeetingView> {
        let m = self.bay_meeting()?;
        Some(RepairMeetingView {
            venue: m.venue,
            starts: m.starts,
            ends: m.ends,
            chair: m.chair,
            ferry_voice: m.ferry_voice,
            line_voice: m.line_voice,
            crew: m.crew,
            choice: m.decided.map(|(choice, _, _)| choice),
            present: m.present.clone(),
        })
    }

    /// The people called who are standing on the Pier walk while the meeting
    /// is still talking. Empty once it has decided.
    pub fn bay_repair_meeting_present(&self) -> Vec<Id> {
        let Some(m) = self.bay_meeting().filter(|m| m.decided.is_none()) else {
            return Vec::new();
        };
        m.people()
            .into_iter()
            .filter(|&j| self.at_meeting(j, m.venue))
            .collect()
    }

    fn at_meeting(&self, j: Id, venue: Id) -> bool {
        let a = self.get(j);
        a.room == venue && !(a.act == Travel && a.end > self.s.clock.now)
    }

    /// Whether the meeting keeps the gangway from being fitted now: it is
    /// still talking, or it sent the toolbox to the line and the toolbox is
    /// not back yet.
    pub(super) fn meeting_holds_gangway(&self) -> bool {
        let Some(m) = self.bay_meeting() else {
            return false;
        };
        match m.decided {
            None => true,
            Some((RepairChoice::Gangway, _, _)) => false,
            Some((RepairChoice::Line, at, _)) => {
                self.s.clock.now < at + HOLD_LIMIT
                    && (self.transport_closure().is_some() || !self.yard_toolbox_home())
            }
        }
    }

    /// Whether the meeting keeps the works van in the yard: it is still
    /// talking, or it kept the toolbox for the gangway. The driver says why
    /// once.
    pub(crate) fn meeting_holds_works(&mut self, driver: Id) -> bool {
        let now = self.s.clock.now;
        // The driver's turn can come before anyone else settles the meeting
        // in the same minute; settle it here so the van follows the decision.
        if self
            .bay_meeting()
            .is_some_and(|m| m.decided.is_none() && now >= m.ends)
        {
            self.decide_repair_meeting();
        }
        let Some(m) = self.bay_meeting() else {
            return false;
        };
        let (held, noted) = match m.decided {
            None => (true, true),
            Some((RepairChoice::Gangway, at, _)) => (now < at + HOLD_LIMIT, m.wait_noted),
            Some((RepairChoice::Line, _, _)) => (false, true),
        };
        if held && !noted {
            let decided = m.decided.map(|(_, _, event)| event);
            self.bay_meeting_mut().unwrap().wait_noted = true;
            let spell = self.gangway_damage().spell;
            let name = &self.s.data.people[driver].name;
            self.surge_log(
                driver,
                "meeting_works_held",
                None,
                spell,
                format!(
                    "{name} keeps the works van in the yard: the meeting kept the toolbox at the ferry gangway, so the ridge road stays closed to vehicles."
                ),
                decided.into_iter().collect(),
            );
        }
        held
    }

    /// A fitter with the pin at the gangway is told once why they wait.
    pub(super) fn note_gangway_waits(&mut self, i: Id) {
        let Some(m) = self.bay_meeting() else {
            return;
        };
        let Some((RepairChoice::Line, _, decided)) = m.decided else {
            return;
        };
        if m.wait_noted {
            return;
        }
        self.bay_meeting_mut().unwrap().wait_noted = true;
        let spell = self.gangway_damage().spell;
        let name = &self.s.data.people[i].name;
        self.surge_log(
            i,
            "meeting_gangway_held",
            None,
            spell,
            format!(
                "{name} has the pin at the gangway but waits: the meeting sent the yard toolbox with the works van to the ridge line."
            ),
            vec![decided],
        );
    }

    /// One resident's turn while a meeting is called: call it if this is the
    /// moment, walk to it or stand in it, or settle it once the talking is
    /// done. Returns whether the resident is now busy with it.
    pub(super) fn attend_repair_meeting(&mut self, i: Id) -> bool {
        if self
            .s
            .surge
            .as_ref()
            .and_then(|s| s.gangway_damage.as_ref())
            .is_none()
        {
            return false;
        }
        self.call_repair_meeting();
        let Some(m) = self.bay_meeting() else {
            return false;
        };
        if m.decided.is_some() {
            return false;
        }
        let (venue, ends) = (m.venue, m.ends);
        if self.s.clock.now >= ends {
            self.decide_repair_meeting();
            return false;
        }
        if !m.people().contains(&i) {
            return false;
        }
        self.summon_to_meeting(i, venue, ends)
    }

    /// Send one person called to the Pier walk, or keep them standing there
    /// until the clerk sums up. People who are ill, asleep, mid-step, on a
    /// service run, busy at the workshop or on their way somewhere else come
    /// at a later turn or not at all.
    fn summon_to_meeting(&mut self, j: Id, venue: Id, ends: Minute) -> bool {
        let now = self.s.clock.now;
        let a = self.get(j);
        let elsewhere = a
            .plan
            .as_ref()
            .is_some_and(|p| p.to != venue && p.to != a.room);
        if ends <= now
            || a.ill_until > now
            || a.act == Sleep
            || a.workshop_task.is_some()
            || (a.act == Travel && a.end > now)
            || elsewhere
            || self.on_service_run(j)
            || self.s.data.district(a.room) != self.s.data.district(venue)
        {
            return false;
        }
        if a.room == venue {
            let end = a.end;
            if end > now {
                self.s.clock.queue.remove(&(end, j));
            }
            self.edit(j).plan = None;
            self.start(j, Wait, venue, ends - now);
        } else {
            self.walk_surge(j, venue);
        }
        true
    }

    fn call_repair_meeting(&mut self) {
        let now = self.s.clock.now;
        let Some(site) = self.surge_site.as_ref() else {
            return;
        };
        let (venue, crew_list) = (site.yard, site.crew.clone());
        let Some(damage) = self
            .s
            .surge
            .as_ref()
            .and_then(|s| s.gangway_damage.as_ref())
        else {
            return;
        };
        if damage.meeting.is_some()
            || damage.repair.is_some()
            || now < damage.spell.ends
            || !CALL_HOURS.contains(&(now % 1440))
            || !self.bay_gangway_closed()
            || !self.line_repair_ready()
        {
            return;
        }
        let (spell, broken) = (damage.spell, damage.event);
        let Some(crew) = self.works_crew() else {
            return;
        };
        let Some(radio) = self.ridge_radio() else {
            return;
        };
        let d = &self.s.data;
        let Some(chair) = d
            .active_residents()
            .find(|p| p.machine.is_none() && p.age >= 16 && d.rooms[p.job].key == "bay-council")
            .map(|p| p.id)
        else {
            return;
        };
        let Some(ferry_voice) = crew_list
            .iter()
            .copied()
            .find(|&j| d.people[j].role == "pilot")
            .or_else(|| crew_list.first().copied())
        else {
            return;
        };
        let Some(line_voice) = d
            .active_residents()
            .find(|p| p.machine.is_none() && p.age >= 16 && p.job == radio)
            .map(|p| p.id)
        else {
            return;
        };
        let detail = format!(
            "{} calls a repair meeting on the {}: the ferry gangway and the ridge line are both down, and the yard has one toolbox for one repair at a time. {} speaks for the crossing, {} for the Radio road, and {} and {} will do the work.",
            d.people[chair].name,
            d.rooms[venue].name,
            d.people[ferry_voice].name,
            d.people[line_voice].name,
            d.people[crew[0]].name,
            d.people[crew[1]].name,
        );
        let parents = std::iter::once(broken)
            .chain(self.line_damage_event())
            .collect();
        let called = self.surge_log(chair, "meeting_called", None, spell, detail, parents);
        // An early call waits for people still waking up; the works van
        // cannot go out before 08:00 anyway.
        let ends = (now + GATHER + TALK).max(now / 1440 * 1440 + EARLIEST_SUM_UP);
        let meeting = RepairMeeting {
            venue,
            starts: ends - TALK,
            ends,
            chair,
            ferry_voice,
            line_voice,
            crew,
            called,
            decided: None,
            present: Vec::new(),
            wait_noted: false,
        };
        let people = meeting.people();
        self.gangway_damage_mut().meeting = Some(meeting);
        for j in people {
            self.summon_to_meeting(j, venue, ends);
        }
    }

    /// The clerk sums up. Both voices are heard if they came, the toolbox is
    /// given to one repair and the other side's objection is recorded.
    fn decide_repair_meeting(&mut self) {
        let Some(m) = self.bay_meeting().cloned() else {
            return;
        };
        let Some(ferry) = self.surge_site.as_ref().map(|site| site.ferry) else {
            return;
        };
        let damage = self.gangway_damage();
        let (spell, turned_back) = (damage.spell, damage.turned_back.len());
        let present: Vec<Id> = m
            .people()
            .into_iter()
            .filter(|&j| self.at_meeting(j, m.venue))
            .collect();
        let pin = self.gangway_spare().is_some();
        let wind = self.weather().wind_kmh;
        let limit = self.s.data.ferry_max_wind(ferry);
        // The crossing strands people on foot as well as vehicles, so it comes
        // first whenever it can be fitted today. Otherwise the toolbox would
        // sit idle at the ferry while the line could be mended.
        let choice = if pin && wind <= limit {
            RepairChoice::Gangway
        } else {
            RepairChoice::Line
        };
        let d = &self.s.data;
        let name = |j: Id| d.people[j].name.clone();
        let mut parents = vec![m.called];
        let mut claims = Vec::new();
        if present.contains(&m.ferry_voice) {
            let stranded = if turned_back == 0 {
                String::new()
            } else {
                format!(
                    ", and {turned_back} {} already been turned back at the ferry",
                    if turned_back == 1 {
                        "person has"
                    } else {
                        "people have"
                    }
                )
            };
            claims.push((
                m.ferry_voice,
                format!(
                    "{} asks for the gangway first: the crossing is shut to everyone, on foot too{stranded}.",
                    name(m.ferry_voice)
                ),
            ));
        }
        if present.contains(&m.line_voice) {
            claims.push((
                m.line_voice,
                format!(
                    "{} asks for the ridge line first: the shuttle and the works van cannot reach the Radio until a new pole is up.",
                    name(m.line_voice)
                ),
            ));
        }
        let speaker = if present.contains(&m.chair) {
            name(m.chair)
        } else {
            "With the clerk absent, the meeting".to_string()
        };
        let (a, b) = (name(m.crew[0]), name(m.crew[1]));
        let decision = match choice {
            RepairChoice::Gangway => format!(
                "{speaker} sums up: the yard toolbox stays at the ferry so the gangway is fitted first. {a} and {b} keep the works van in the yard, and the ridge road stays closed to vehicles until the crossing is open."
            ),
            RepairChoice::Line if !pin => format!(
                "{speaker} sums up: Pier Walk stores have no spare hinge pin, so {a} and {b} take the toolbox to the ridge line first. The ferry stays shut."
            ),
            RepairChoice::Line => format!(
                "{speaker} sums up: the wind is still {wind} km/h, over the {limit} the gangway can be worked in, so {a} and {b} take the toolbox to the ridge line first. The ferry stays shut until it is back."
            ),
        };
        let dissent = match choice {
            RepairChoice::Gangway => present.contains(&m.line_voice).then(|| {
                (
                    m.line_voice,
                    format!(
                        "{} objects: the Radio crew will walk the ridge road while the van waits.",
                        name(m.line_voice)
                    ),
                )
            }),
            RepairChoice::Line => present.contains(&m.ferry_voice).then(|| {
                (
                    m.ferry_voice,
                    format!(
                        "{} objects: every hour the toolbox is away keeps people from crossing.",
                        name(m.ferry_voice)
                    ),
                )
            }),
        };
        for (who, detail) in claims {
            let claim = self.surge_log(who, "meeting_claim", None, spell, detail, vec![m.called]);
            parents.push(claim);
        }
        let decided = self.surge_log(m.chair, "meeting_decided", None, spell, decision, parents);
        if let Some((who, detail)) = dissent {
            self.surge_log(who, "meeting_dissent", None, spell, detail, vec![decided]);
        }
        let now = self.s.clock.now;
        let meeting = self.bay_meeting_mut().unwrap();
        meeting.decided = Some((choice, now, decided));
        meeting.present = present;
    }

    /// Paired preview and test scene. A real gale breaks the Lantern Bay
    /// gangway (the ferry crew is ill while the warning is out, so nobody
    /// lashes it) and the ridge line comes down with it. With the spare pin
    /// in Pier Walk stores the meeting keeps the toolbox for the gangway; the
    /// control has no pin, so the meeting sends it to the line.
    pub fn repair_meeting_scene(spare_pin: bool) -> Self {
        let (mut state, mut agents) = Self::initial_state(988, VILLAGE);
        if !spare_pin {
            let kinds = &state.data.thing_kinds;
            state
                .things
                .retain(|part| kinds[part.kind].key != "gangway-spare");
        }
        for (person, agent) in state.data.people.iter().zip(&mut agents) {
            if state.data.rooms[person.job].key == "bay-ferry" {
                agent.ill_until = 2080;
            }
        }
        let mut sim = Self::restore(state, agents).expect("repair meeting scene");
        // The seeded gale ebbs at 3159, before the crew's 06:00 start.
        sim.advance(3160);
        assert!(
            sim.bay_gangway_closed(),
            "the gale did not break the gangway"
        );
        sim.bring_ridge_line_down();
        sim
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Run until both services are open again or the second day ends, and
    /// return (meeting, minute the gangway reopened, minute the line did).
    fn follow(mut sim: Sim) -> (Sim, Option<Minute>, Option<Minute>) {
        let (mut gangway, mut line) = (None, None);
        for minute in 3161..3160 + 2 * 1440 {
            sim.advance(minute);
            if gangway.is_none() && !sim.bay_gangway_closed() {
                gangway = Some(minute);
            }
            if line.is_none() && sim.transport_closure().is_none() {
                line = Some(minute);
            }
            if gangway.is_some() && line.is_some() {
                break;
            }
        }
        (sim, gangway, line)
    }

    fn kinds(sim: &Sim) -> Vec<String> {
        sim.surge_incidents()
            .last()
            .unwrap()
            .steps
            .iter()
            .map(|s| s.kind.clone())
            .filter(|k| k.starts_with("meeting_"))
            .collect()
    }

    #[test]
    fn the_meeting_decides_which_service_reopens_first() {
        let sim = Sim::repair_meeting_scene(true);
        let mut seen = None;
        let mut gathered = Vec::new();
        let mut sim = sim;
        for minute in 3161..3160 + 1440 {
            sim.advance(minute);
            if let Some(m) = sim.bay_repair_meeting() {
                seen.get_or_insert(m.ends);
                let here = sim.bay_repair_meeting_present();
                if here.len() > gathered.len() {
                    gathered = here;
                }
                if m.choice.is_some() {
                    break;
                }
            }
        }
        assert!(seen.is_some(), "a repair meeting was called");
        assert!(
            gathered.len() >= 3,
            "named residents gather on the Pier walk: {gathered:?}"
        );
        let decided = sim.bay_repair_meeting().unwrap();
        assert!(!decided.present.is_empty());
        // With the pin in stores only a wind over the ferry's limit sends the
        // toolbox to the line; either way the chosen service opens first.
        let wind = sim.weather().wind_kmh;
        let expected = if wind <= 48 {
            RepairChoice::Gangway
        } else {
            RepairChoice::Line
        };
        assert_eq!(decided.choice, Some(expected), "wind {wind} km/h");
        let (sim, gangway, line) = follow(sim);
        match expected {
            RepairChoice::Gangway => {
                let gangway = gangway.expect("the gangway was fitted");
                assert!(
                    line.is_none_or(|line| line > gangway),
                    "the line waits for the gangway: gangway {gangway}, line {line:?}"
                );
            }
            RepairChoice::Line => {
                let line = line.expect("the line was restored");
                assert!(
                    gangway.is_none_or(|gangway| gangway > line),
                    "the gangway waits for the line: line {line}, gangway {gangway:?}"
                );
            }
        }
        let kinds = kinds(&sim);
        assert!(kinds.contains(&"meeting_called".to_string()));
        assert!(kinds.contains(&"meeting_decided".to_string()));

        // Control: no spare pin, so the toolbox goes to the line, the ridge
        // road reopens and the ferry stays shut.
        let (control, gangway, line) = follow(Sim::repair_meeting_scene(false));
        let view = control.bay_repair_meeting().expect("control meeting");
        assert_eq!(view.choice, Some(RepairChoice::Line));
        assert!(gangway.is_none());
        assert!(line.is_some(), "the works crew restored the ridge line");
    }

    /// Ordinary seeds whose storm deal leaves the ferry crew no chance to
    /// lash the gangway: a second force-three gale breaks in the small hours
    /// while the apron still waits for its morning inspection after the first,
    /// so the second gale gets no warning. Found by scanning
    /// `storms::spell_in` over the first 40 days of 200,000 seeds (77 such
    /// seeds; these break earliest). Each pair is (seed, the unwarned gale's
    /// first minute). Nothing here sets the weather, a resident or the line.
    const UNWARNED_GALES: [(u64, Minute); 3] = [(167_563, 5974), (151_336, 6082), (169_485, 6105)];

    struct Watched {
        called: Option<Minute>,
        gathered: Vec<Id>,
        decided: Option<(Minute, RepairChoice)>,
        gangway: Option<Minute>,
        line: Option<Minute>,
    }

    /// Follow an ordinary run from the unwarned gale until both services are
    /// open again or three days pass.
    fn watch(mut sim: Sim, surge: Minute) -> Option<Watched> {
        sim.advance(surge + 1);
        if !(sim.bay_gangway_closed() && sim.transport_closure().is_some()) {
            return None;
        }
        let mut w = Watched {
            called: None,
            gathered: Vec::new(),
            decided: None,
            gangway: None,
            line: None,
        };
        for minute in surge + 2..surge + 3 * 1440 {
            sim.advance(minute);
            if let Some(m) = sim.bay_repair_meeting() {
                w.called.get_or_insert(minute);
                let here = sim.bay_repair_meeting_present();
                if here.len() > w.gathered.len() {
                    w.gathered = here;
                }
                if w.decided.is_none()
                    && let Some(choice) = m.choice
                {
                    w.decided = Some((minute, choice));
                }
            }
            if w.gangway.is_none() && !sim.bay_gangway_closed() {
                w.gangway = Some(minute);
            }
            if w.line.is_none() && sim.transport_closure().is_none() {
                w.line = Some(minute);
            }
            if w.gangway.is_some() && w.line.is_some() {
                break;
            }
        }
        Some(w)
    }

    /// The chosen service reopens first; the other waits for it.
    fn chosen_first(w: &Watched, choice: RepairChoice) {
        match choice {
            RepairChoice::Gangway => {
                let gangway = w.gangway.expect("the gangway was fitted");
                assert!(w.line.is_none_or(|line| line > gangway));
            }
            RepairChoice::Line => {
                let line = w.line.expect("the line was restored");
                assert!(w.gangway.is_none_or(|gangway| gangway > line));
            }
        }
    }

    #[test]
    fn an_ordinary_double_outage_calls_the_meeting() {
        let mut found = None;
        for (seed, surge) in UNWARNED_GALES {
            let Some(w) = watch(Sim::new(seed, VILLAGE), surge) else {
                eprintln!("seed {seed}: the gale at {surge} did not leave both services down");
                continue;
            };
            found = Some((seed, surge, w));
            break;
        }
        let (seed, surge, w) = found.expect("one ordinary seed loses the gangway and the line");
        let called = w.called.expect("the meeting was called");
        let (decided, choice) = w.decided.expect("the meeting decided");
        eprintln!(
            "seed {seed}: called {called}, gathered {:?}, decided {decided} for {choice:?}, gangway reopened {:?}, line restored {:?}",
            w.gathered, w.gangway, w.line
        );
        assert!(
            w.gathered.len() >= 3,
            "residents gathered: {:?}",
            w.gathered
        );
        chosen_first(&w, choice);

        // Control: the same seed without the spare hinge pin in Pier Walk
        // stores. The same gale meets, but the toolbox goes to the line.
        let (mut state, agents) = Sim::initial_state(seed, VILLAGE);
        let kinds = &state.data.thing_kinds;
        state
            .things
            .retain(|part| kinds[part.kind].key != "gangway-spare");
        let mut control = Sim::restore(state, agents).unwrap();
        control.open_coop_greenhouse();
        let c = watch(control, surge).expect("the control loses both services");
        let (_, control_choice) = c.decided.expect("the control meeting decided");
        assert_eq!(control_choice, RepairChoice::Line);
        chosen_first(&c, RepairChoice::Line);
        assert!(c.gangway.is_none(), "no pin, so the gangway stays shut");
    }
}
