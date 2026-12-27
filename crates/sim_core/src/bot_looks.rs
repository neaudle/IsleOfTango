//! The delivery bot as a record of what it has done.
//!
//! Every metre it rolls leaves road on it, and wet ground leaves far more.
//! Rain rinses the loose dirt off a standing bot but not the caked mud;
//! someone at the depot will hose it down, and people who already know it
//! wipe it with whatever they have in a pocket when it
//! turns up filthy. The same people leave things on it: after the third
//! plate, the third bag they asked for, the second time they had to push
//! it out of trouble. A bot left out on its own among people who like it
//! may come back wearing a hat that nobody will own up to.
//!
//! Nothing here is decoration for its own sake. A caked bot grips worse
//! and loses its way more often; what it wears names who put it there.
use super::*;
use crate::town_bots::Trim;

/// Soil at which the bot is as filthy as it gets.
pub const FILTH: u32 = 100_000;
/// Soil a metre of dry road leaves, and a metre in the wet.
const DRY: u32 = 25;
const WET: u32 = 60;
/// What sitting bogged to the axles adds.
const BOG: u32 = 15_000;
/// What a minute of rain takes off a standing bot, and what it leaves.
const RINSE: u32 = 120;
const RINSED: u32 = 50_000;
/// What a sleeve or a rag takes off.
const WIPE: u32 = 45_000;
/// Good turns for one person before they leave something on it.
const KEEPSAKE: u32 = 3;
/// Rescues by one person before they do.
const RESCUES: u32 = 2;
/// Nobody wipes the same bot twice in this long.
const WIPED: Minute = 12 * 60;
/// How long it must have been out alone before a hat turns up, and how
/// near whoever leaves it has to be.
const ALONE: Minute = 6 * 60;
const NEAR: f64 = 60.;

/// How dirty it looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Grime {
    Clean,
    Dusty,
    Muddy,
    Caked,
}

impl Grime {
    pub fn of(soil: u32) -> Grime {
        match soil * 10 / FILTH {
            0 | 1 => Grime::Clean,
            2..=4 => Grime::Dusty,
            5..=7 => Grime::Muddy,
            _ => Grime::Caked,
        }
    }

    pub fn words(self) -> &'static str {
        match self {
            Grime::Clean => "Clean",
            Grime::Dusty => "Dusty",
            Grime::Muddy => "Muddy",
            Grime::Caked => "Caked in mud",
        }
    }
}

/// Why somebody left something on the bot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Earned {
    Plates,
    Salt,
    Pushed,
    /// It pushed their truck out of the mud.
    Shove,
    /// It brought in what fell off their truck.
    Found,
    /// Nobody has said.
    Unsaid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Keepsake {
    pub kind: Trim,
    pub by: Id,
    pub at: Minute,
    pub why: Earned,
}

/// What one person has had to do with the bot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fond {
    pub who: Id,
    /// Plates and asked-for bags it has brought them.
    pub turns: u32,
    /// Times they have pushed it out of trouble.
    pub pushed: u32,
    /// When they last wiped it down.
    pub wiped: Minute,
}

/// Who last got the dirt off it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cleaned {
    pub by: Id,
    pub at: Minute,
    /// Hosed down at the depot, not wiped with a sleeve.
    pub hose: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Looks {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fond: Vec<Fond>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub worn: Vec<Keepsake>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cleaned: Option<Cleaned>,
}

impl Looks {
    pub fn wears(&self, kind: Trim) -> bool {
        self.worn.iter().any(|k| k.kind == kind)
    }

    fn fond(&mut self, who: Id) -> &mut Fond {
        let at = self.fond.iter().position(|f| f.who == who).unwrap_or_else(|| {
            self.fond.push(Fond { who, turns: 0, pushed: 0, wiped: 0 });
            self.fond.len() - 1
        });
        &mut self.fond[at]
    }

    pub(crate) fn valid(&self, people: usize, now: Minute) -> bool {
        self.fond.iter().all(|f| f.who < people)
            && self.worn.iter().all(|k| k.by < people && k.at <= now)
            && self.cleaned.is_none_or(|c| c.by < people)
    }
}

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

/// What a keepsake is, in a couple of words.
pub fn keepsake_name(kind: Trim) -> &'static str {
    match kind {
        Trim::Ribbon => "Red ribbon",
        Trim::Star => "Paper star",
        Trim::Sprig => "Sprig of lupin",
        Trim::Cap => "Knitted cap",
        Trim::Pennant => "Pennant",
        Trim::Bell => "Bell",
        Trim::Hat => "Straw hat",
    }
}

impl Sim {
    /// The road the wheels have just covered is on the bot now.
    pub(super) fn rover_soiled(&mut self, metres: u32) {
        let now = self.s.clock.now;
        // Ground stays wet for a while after the rain stops.
        let wet = self.weather_at(now).precip || self.weather_at(now.saturating_sub(90)).precip;
        let kit = &mut self.s.rover_kit;
        kit.soil = (kit.soil + metres * if wet { WET } else { DRY }).min(FILTH);
    }

    /// It sat spinning in the wet until someone came.
    pub(super) fn rover_bogged(&mut self) {
        let kit = &mut self.s.rover_kit;
        kit.soil = (kit.soil + BOG).min(FILTH);
    }

    /// Something the bot did for someone: a plate, or a bag they asked for.
    /// Enough of them and they leave something on it; turn up filthy at
    /// the door of someone who likes it and they clean it first.
    pub(super) fn rover_helped(&mut self, who: Id, because: Option<u64>, why: Earned) {
        let now = self.s.clock.now;
        let person = &self.s.data.people[who];
        if person.machine.is_some() || person.born_at.is_some() || self.active_resident(who).is_none() {
            return;
        }
        let child = person.is_child();
        let f = self.s.rover_looks.fond(who);
        f.turns += 1;
        let (turns, known, wiped) = (f.turns, f.turns + f.pushed, f.wiped);
        // Anyone cleans a bot that turns up caked at their door; people
        // who know it will not have it going about merely muddy.
        let grime = Grime::of(self.s.rover_kit.soil);
        if !child
            && (grime == Grime::Caked || known >= 2 && grime == Grime::Muddy)
            && (wiped == 0 || now >= wiped + WIPED)
        {
            self.rover_wiped(who, because);
        }
        if turns == KEEPSAKE {
            self.rover_keepsake(who, because, why);
        }
    }

    /// Someone pushed the bot out of trouble while it was out alone.
    pub(super) fn rover_pushed_free(&mut self, who: Id, event: u64) {
        let person = &self.s.data.people[who];
        if person.machine.is_some() || person.born_at.is_some() {
            return;
        }
        let f = self.s.rover_looks.fond(who);
        f.pushed += 1;
        if f.pushed == RESCUES {
            self.rover_keepsake(who, Some(event), Earned::Pushed);
        }
    }

    fn rover_wiped(&mut self, who: Id, because: Option<u64>) {
        let now = self.s.clock.now;
        let caked = Grime::of(self.s.rover_kit.soil) == Grime::Caked;
        let name = self.name(who);
        let with = ["their sleeve", "a rag from their pocket", "a handful of dry grass"]
            [(draw(self.s.seed, who * 83 + 41, now) % 3) as usize];
        let detail = format!(
            "{name} would not take anything off the delivery bot until they had wiped the {} off its lid and lamps with {with}.",
            if caked { "worst of the mud" } else { "mud" }
        );
        let event =
            self.log(who, "street", "wiped the bot down", None, detail, Payload::Bot, because.into_iter().collect());
        let text = [
            "Look at the state of you. Hold still. You can’t go about like that.",
            "Who sent you out like this? Come here. There. Now you look like somebody’s.",
            "You’ve half the road on you. Give me a moment before you go anywhere.",
        ][(draw(self.s.seed, who * 89 + 7, now) % 3) as usize];
        if let Some(e) = self.s.event_mut(event) {
            e.said = vec![Line { who, text: text.to_string() }];
        }
        self.remember(who, event, "I wiped the mud off the delivery bot. Somebody has to.".to_string());
        let kit = &mut self.s.rover_kit;
        kit.soil = kit.soil.saturating_sub(WIPE);
        self.s.rover_looks.fond(who).wiped = now;
        self.s.rover_looks.cleaned = Some(Cleaned { by: who, at: now, hose: false });
        if self.s.rover_shift.as_ref().is_some_and(|s| s.working()) {
            self.shift_note(format!("{} wiped the mud off it", first(&name)), false);
        }
    }

    fn rover_keepsake(&mut self, by: Id, because: Option<u64>, why: Earned) {
        let now = self.s.clock.now;
        let looks = &self.s.rover_looks;
        let free: Vec<Trim> = [Trim::Ribbon, Trim::Star, Trim::Sprig, Trim::Cap, Trim::Pennant]
            .into_iter()
            .filter(|&k| !looks.wears(k))
            .collect();
        if free.is_empty() || looks.worn.iter().any(|k| k.by == by) {
            return;
        }
        // A child's is always something they made.
        let child = self.s.data.people[by].is_child();
        let kind = if child && free.contains(&Trim::Star) { Trim::Star } else { free[0] };
        let did = match kind {
            Trim::Ribbon => "tied a red ribbon round the delivery bot’s lamp bar",
            Trim::Star => "stuck a paper star on the delivery bot’s lid",
            Trim::Sprig => "tucked a sprig of lupin under the delivery bot’s lid strap",
            Trim::Cap => "pulled an old knitted cap down over one of the delivery bot’s lamps",
            Trim::Pennant => "fixed a little pennant on a wire to the delivery bot’s back",
            Trim::Bell | Trim::Hat => return,
        };
        let reason = match why {
            Earned::Plates => "after the third plate it had brought them",
            Earned::Salt => "after the third bag it had fetched when they asked",
            Earned::Pushed => "having pushed it out of trouble twice now, “so the next one knows it’s somebody’s”",
            Earned::Shove => "for the times it put its bumper to their truck",
            Earned::Found => "for what it has brought in off the road",
            Earned::Unsaid => "and would not say why",
        };
        let name = self.name(by);
        let detail = format!("{name} {did}, {reason}.");
        let event =
            self.log(by, "street", "decorated the bot", None, detail, Payload::Bot, because.into_iter().collect());
        self.remember(by, event, format!("I {did}."));
        self.s.rover_looks.worn.push(Keepsake { kind, by, at: now, why });
        if self.s.rover_shift.as_ref().is_some_and(|s| s.working()) {
            let what = keepsake_name(kind).to_lowercase();
            self.shift_note(format!("{} left a {what} on it", first(&name)), false);
        }
    }

    /// Rain on a standing bot, and the hat.
    pub(super) fn update_rover_looks(&mut self) {
        let now = self.s.clock.now;
        let rolling = self.s.rover_shift.as_ref().is_some_and(|s| s.placed() && s.trip.is_some());
        if !rolling && self.s.rover_kit.soil > RINSED && self.weather_at(now).precip {
            let kit = &mut self.s.rover_kit;
            kit.soil = kit.soil.saturating_sub(RINSE).max(RINSED);
        }
        if now % 10 == 0 {
            self.rover_hatted();
        }
    }

    /// A bot that has been out by itself for hours, standing of an evening
    /// near someone it has done right by, gets a hat. They never say so.
    fn rover_hatted(&mut self) {
        let now = self.s.clock.now;
        let Some(s) = self.s.rover_shift.as_ref().filter(|s| s.placed() && s.trip.is_none()) else { return };
        if now < s.since + ALONE || !(17..23).contains(&(now % 1440 / 60)) || self.s.rover_looks.wears(Trim::Hat) {
            return;
        }
        let at = crate::shift_pose(&self.s.data, s, now as f64).xyz;
        let d = &self.s.data;
        let by = self
            .s
            .rover_looks
            .fond
            .iter()
            .filter(|f| f.turns + f.pushed >= 2)
            .map(|f| f.who)
            .filter(|&j| {
                let Some(p) = self.active_resident(j) else { return false };
                let a = self.get(j);
                let here = self.position(j).xyz;
                !d.people[p.id].is_child()
                    && !matches!(a.act, Sleep)
                    && a.partner.is_none()
                    && (here[0] - at[0]).hypot(here[1] - at[1]) < NEAR
                    && draw(self.s.seed, 9300 + j, now) % 100 < 30
            })
            .min();
        let Some(by) = by else { return };
        let place = d.rooms[s.room].spoken();
        let detail = format!(
            "Somebody left a straw hat on the visiting delivery bot as it stood by {place} with nobody driving it. Nobody there will say who."
        );
        let event = self.log(by, "street", "decorated the bot", None, detail, Payload::Bot, vec![]);
        self.remember(by, event, "I put my old straw hat on the delivery bot. I am not telling anybody.".to_string());
        self.s.rover_looks.worn.push(Keepsake { kind: Trim::Hat, by, at: now, why: Earned::Unsaid });
        self.shift_note("Somebody has put a straw hat on it".to_string(), false);
    }

    /// Ask whoever is at the depot to hose the bot down. It costs nothing.
    pub fn rover_wash(&mut self) -> bool {
        if Grime::of(self.s.rover_kit.soil) == Grime::Clean {
            return false;
        }
        self.rover_bench_job(
            crate::Job::Wash,
            "You’re carrying half the island about. Round the back. Mind the hose.",
        )
    }

    /// The hose has done its work.
    pub(super) fn rover_washed(&mut self, by: Id) -> (String, String) {
        let now = self.s.clock.now;
        self.s.rover_kit.soil = 0;
        self.s.rover_looks.cleaned = Some(Cleaned { by, at: now, hose: true });
        (
            "hosed the road off the delivery bot at the depot and dried its lamps.".to_string(),
            "I hosed the delivery bot down. It had half the island on it.".to_string(),
        )
    }

    /// A line for the card: what it wears, who put it there and why.
    pub fn keepsake_line(&self, k: &Keepsake) -> String {
        let what = keepsake_name(k.kind);
        let day = k.at / 1440 + 1;
        let name = self.name(k.by);
        let who = first(&name);
        match k.why {
            Earned::Plates => format!("{what} · {who}, after the third plate · day {day}"),
            Earned::Salt => format!("{what} · {who}, after the third bag they asked for · day {day}"),
            Earned::Pushed => format!("{what} · {who}, who has pushed it free twice · day {day}"),
            Earned::Shove => format!("{what} · {who}, whose truck it pushed out of the mud · day {day}"),
            Earned::Found => format!("{what} · {who}, whose load it brought in off the road · day {day}"),
            Earned::Unsaid => format!("{what} · found on it on day {day} · nobody will say who"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn someone(sim: &Sim, child: bool) -> Id {
        sim.active_residents()
            .map(|p| p.id)
            .find(|&j| {
                let p = &sim.s.data.people[j];
                p.machine.is_none() && p.born_at.is_none() && p.is_child() == child
            })
            .unwrap()
    }

    #[test]
    fn wet_roads_cake_it_rain_rinses_and_the_depot_hoses_it_clean() {
        let mut sim = Sim::new(42, crate::EVERYONE);
        sim.advance(9 * 60);
        let dry = (0..40_000u64).map(|m| m * 30).find(|&m| !sim.weather_at(m).precip && !sim.weather_at(m.saturating_sub(90)).precip);
        let wet = (0..40_000u64).map(|m| m * 30).find(|&m| sim.weather_at(m).precip);
        let (dry, wet) = (dry.unwrap(), wet.unwrap());
        sim.s.clock.now = dry;
        sim.rover_rolled(400);
        let dusty = sim.s.rover_kit.soil;
        assert_eq!(dusty, 400 * DRY);
        assert_eq!(Grime::of(dusty), Grime::Clean);
        sim.s.rover_kit.soil = 0;
        sim.s.clock.now = wet;
        sim.rover_rolled(400);
        assert_eq!(sim.s.rover_kit.soil, 400 * WET);
        for _ in 0..3 {
            sim.rover_rolled(400);
        }
        assert_eq!(Grime::of(sim.s.rover_kit.soil), Grime::Caked);
        // Caked tread grips worse.
        sim.s.rover_kit.charge = crate::CELL;
        let caked = sim.s.rover_kit.handling();
        let clean = Kit { soil: 0, ..sim.s.rover_kit.clone() }.handling();
        assert!(caked.grade < clean.grade && caked.top < clean.top);
        // Rain takes the loose dirt off a standing bot and no more.
        for _ in 0..2000 {
            sim.update_rover_looks();
        }
        assert_eq!(sim.s.rover_kit.soil, RINSED);
        // Only someone at the depot gets the rest off.
        sim.s.rover_kit.soil = FILTH;
        let depot = sim.salt_stops()[0].depot;
        let by = someone(&sim, false);
        let a = sim.edit(by);
        a.room = depot;
        a.act = Work;
        let by = sim.rover_mechanic().unwrap();
        assert!(sim.rover_wash());
        assert!(!sim.rover_wash(), "one job on the bench at a time");
        sim.s.clock.now = sim.s.rover_kit.fitting.unwrap().until;
        sim.update_rover_kit();
        assert_eq!(sim.s.rover_kit.soil, 0);
        assert_eq!(sim.s.rover_looks.cleaned, Some(Cleaned { by, at: sim.s.clock.now, hose: true }));
        assert_eq!(sim.s.events.back().unwrap().kind, "washed the bot");
        assert!(!sim.rover_wash(), "nothing to wash");
    }

    #[test]
    fn the_third_good_turn_leaves_something_on_it_and_a_filthy_bot_gets_wiped() {
        let mut sim = Sim::new(42, crate::EVERYONE);
        sim.advance(9 * 60);
        let who = someone(&sim, false);
        sim.rover_helped(who, None, Earned::Plates);
        sim.rover_helped(who, None, Earned::Plates);
        assert!(sim.s.rover_looks.worn.is_empty());
        sim.s.rover_kit.soil = FILTH;
        sim.rover_helped(who, None, Earned::Plates);
        let looks = sim.s.rover_looks.clone();
        assert_eq!(looks.worn.len(), 1);
        assert_eq!((looks.worn[0].kind, looks.worn[0].by), (Trim::Ribbon, who));
        assert!(sim.keepsake_line(&looks.worn[0]).contains("third plate"));
        assert_eq!(sim.s.rover_kit.soil, FILTH - WIPE);
        assert_eq!(looks.cleaned.map(|c| (c.by, c.hose)), Some((who, false)));
        let kinds: Vec<&str> = sim.s.events.iter().rev().take(2).map(|e| e.kind.as_str()).collect();
        assert_eq!(kinds, ["decorated the bot", "wiped the bot down"]);
        // One thing each, and not a second wipe the same day.
        for _ in 0..4 {
            sim.rover_helped(who, None, Earned::Salt);
        }
        assert_eq!(sim.s.rover_looks.worn.len(), 1);
        assert_eq!(sim.s.rover_kit.soil, FILTH - WIPE);
        // A child's is a paper star; a rescuer's comes after the second push.
        let child = someone(&sim, true);
        for _ in 0..3 {
            sim.rover_helped(child, None, Earned::Plates);
        }
        assert!(sim.s.rover_looks.worn.iter().any(|k| k.kind == Trim::Star && k.by == child));
        assert_eq!(sim.s.rover_kit.soil, FILTH - WIPE, "children do not wipe it");
        let other = sim
            .active_residents()
            .map(|p| p.id)
            .find(|&j| j != who && !sim.s.data.people[j].is_child() && sim.s.data.people[j].machine.is_none())
            .unwrap();
        sim.rover_pushed_free(other, 0);
        assert_eq!(sim.s.rover_looks.worn.len(), 2);
        sim.rover_pushed_free(other, 0);
        let last = *sim.s.rover_looks.worn.last().unwrap();
        assert_eq!((last.by, last.why), (other, Earned::Pushed));
        // It all survives a save.
        let (looks, soil) = (sim.s.rover_looks.clone(), sim.s.rover_kit.soil);
        let (state, agents) = sim.snapshot();
        let back = Sim::restore(state, agents).unwrap();
        assert_eq!((back.s.rover_looks.clone(), back.s.rover_kit.soil), (looks, soil));
    }

    #[test]
    fn a_bot_left_out_among_friends_comes_back_in_a_hat_nobody_owns_up_to() {
        let mut sim = Sim::new(42, crate::EVERYONE);
        sim.advance(18 * 60);
        let depot = sim.salt_stops()[0].depot;
        let at = crate::shift_berth(&sim.s.data, depot);
        assert!(sim.rover_shift_start(at, 0.));
        sim.rover_shift_send(Some(depot));
        let now = sim.s.clock.now;
        sim.s.rover_shift.as_mut().unwrap().since = now - ALONE;
        // Whoever is standing nearest has been fed by it twice.
        let near = sim
            .active_residents()
            .map(|p| p.id)
            .filter(|&j| {
                let p = &sim.s.data.people[j];
                let here = sim.position(j).xyz;
                p.machine.is_none()
                    && p.born_at.is_none()
                    && !p.is_child()
                    && sim.get(j).act != Sleep
                    && sim.get(j).partner.is_none()
                    && (here[0] - at[0]).hypot(here[1] - at[1]) < NEAR
            })
            .min();
        let Some(near) = near else { return };
        sim.rover_helped(near, None, Earned::Plates);
        sim.rover_helped(near, None, Earned::Plates);
        for step in 0..40 {
            sim.s.clock.now = now - now % 10 + step * 10;
            if sim.s.clock.now % 1440 / 60 >= 23 {
                break;
            }
            sim.rover_hatted();
        }
        let hat = sim.s.rover_looks.worn.iter().find(|k| k.kind == Trim::Hat).copied();
        if let Some(hat) = hat {
            assert_eq!(hat.by, near);
            let line = sim.keepsake_line(&hat);
            assert!(line.contains("nobody will say who") && !line.contains(first(&sim.name(near))), "{line}");
            let note = &sim.s.rover_shift.as_ref().unwrap().notes.last().unwrap().text;
            assert!(note.contains("straw hat"), "{note}");
        }
    }
}
