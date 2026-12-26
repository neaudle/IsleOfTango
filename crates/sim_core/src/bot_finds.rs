//! Parts nobody sells. A very few old machine parts still lie out on the
//! island in what is left of the things they came off, and the delivery bot
//! can go and get them: find the wreck, get the part onto the tray, bring
//! it home over ground no road goes near, and hand it to whoever is at the
//! depot. Then it is on the shelf with the bot's name on, like any other
//! part, except that it cost a journey instead of tips.
//!
//! The island keeps what people know and what has happened: who told the
//! bot where to look, which parts it has laid eyes on, which is on the tray
//! or lying where it fell off, and who took each one in. Where the wrecks
//! stand is the shape of the ground, which the preview knows.
use super::*;
use crate::{Fit, RoverWord};

/// What a blast from the start-cart bottle costs the cell.
pub const HOP: u32 = crate::CELL / 25;
/// Tips the bot must have earned before a second and a third person think
/// to tell it what they know.
const TRUSTED: [u64; 3] = [0, 4, 10];

/// Somebody told the bot where a part lies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hearsay {
    pub fit: Fit,
    /// Depot talk, when nobody in particular.
    pub from: Option<Id>,
    pub at: Minute,
}

/// A part brought home.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Haul {
    pub fit: Fit,
    pub at: Minute,
    /// Whoever was at the depot to take it in.
    pub by: Option<Id>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Finds {
    pub heard: Vec<Hearsay>,
    /// Parts the bot has stood beside, told about or not.
    pub seen: Vec<Fit>,
    /// The one on the tray.
    pub aboard: Option<Fit>,
    /// Parts left somewhere other than their wreck (world east, south).
    pub lying: Vec<(Fit, [f64; 2])>,
    pub home: Vec<Haul>,
    /// Blasts fired from the bottle, ever.
    #[serde(default)]
    pub hops: u32,
}

impl Finds {
    pub fn heard(&self, fit: Fit) -> bool {
        self.heard.iter().any(|h| h.fit == fit)
    }

    pub fn hauled(&self, fit: Fit) -> bool {
        self.home.iter().any(|h| h.fit == fit)
    }

    /// Where a part lies if it is not at its wreck.
    pub fn lies(&self, fit: Fit) -> Option<[f64; 2]> {
        self.lying.iter().find(|l| l.0 == fit).map(|l| l.1)
    }

    /// Parts the bot knows of and has not brought home.
    pub fn wanted(&self) -> impl Iterator<Item = Fit> + '_ {
        Fit::FOUND
            .into_iter()
            .filter(|&f| !self.hauled(f) && (self.heard(f) || self.seen.contains(&f)))
    }
}

impl Fit {
    /// What it is, to someone who has never seen one.
    pub fn relic(self) -> &'static str {
        match self {
            Fit::Bottle => "an air bottle off the cart that used to kick the patrol planes’ engines over",
            Fit::Balloons => "four fat low-pressure tyres off the nose bogie of a transport",
            Fit::Searchlight => "the lamp out of a coast searchlight, mirror and all",
            _ => "a part",
        }
    }

    /// The wreck it lies in.
    pub fn wreck(self) -> &'static str {
        match self {
            Fit::Bottle => "the old start cart",
            Fit::Balloons => "the nose bogie",
            Fit::Searchlight => "the searchlight pit",
            _ => "the depot",
        }
    }

    /// What somebody who knows says about it, before the bot has been.
    pub fn rumour(self) -> &'static str {
        match self {
            Fit::Bottle => {
                "There’s a start cart rusting in the heather out past the last houses. The air bottle’s still on it. \
                 Nobody’s wanted it enough to carry it back."
            }
            Fit::Balloons => {
                "You’re a good little thing. Listen: there’s a bogie off some old transport lying out on the moor, \
                 tyres still on. Fat ones. They’d float you over a bog."
            }
            Fit::Searchlight => {
                "Since you’re out at all hours. The searchlight pit still has its lamp in it. My grandfather said it \
                 lit the far shore. Mind the edge."
            }
            _ => "",
        }
    }
}

impl Sim {
    /// The depot talks, and people who have tipped the bot tell it things.
    /// Called when the bot is tipped and when the driver takes the wheel.
    pub fn rover_hearsay(&mut self, from: Option<Id>) -> Option<Fit> {
        let finds = &self.s.rover_finds;
        let n = finds.heard.len();
        let fit = *Fit::FOUND.get(n)?;
        if self.s.rover_kit.earned < TRUSTED[n] || (n > 0 && from.is_none()) {
            return None;
        }
        let now = self.s.clock.now;
        // The first is plain depot talk: whoever is in says it.
        let from = from.or_else(|| self.rover_mechanic());
        self.s.rover_finds.heard.push(Hearsay { fit, from, at: now });
        if let Some(who) = from {
            // Not on the bot's speech line: whoever is thanking it or
            // answering it has that. The driver reads it on the strip.
            let name = self.name(who);
            let detail = format!(
                "{} told the delivery bot where {} lies: in {}, out on the open ground.",
                first(&name),
                fit.relic(),
                fit.wreck()
            );
            let event = self.log(who, "street", "told the bot of a find", None, detail, Payload::Bot, vec![]);
            if let Some(e) = self.s.event_mut(event) {
                e.said = vec![Line { who, text: fit.rumour().into() }];
            }
        }
        Some(fit)
    }

    /// The bot is beside a part in its wreck.
    pub fn rover_find_seen(&mut self, fit: Fit) {
        let finds = &mut self.s.rover_finds;
        if fit.found() && !finds.seen.contains(&fit) {
            finds.seen.push(fit);
        }
    }

    /// The part is on the tray.
    pub fn rover_find_lift(&mut self, fit: Fit) -> bool {
        let finds = &self.s.rover_finds;
        if !fit.found() || finds.aboard.is_some() || finds.hauled(fit) || self.s.rover_loaded || self.s.rover_meal.is_some()
        {
            return false;
        }
        self.rover_find_seen(fit);
        let finds = &mut self.s.rover_finds;
        finds.lying.retain(|l| l.0 != fit);
        finds.aboard = Some(fit);
        true
    }

    /// It came off the tray and lies here.
    pub fn rover_find_drop(&mut self, at: [f64; 2]) {
        let finds = &mut self.s.rover_finds;
        if let Some(fit) = finds.aboard.take() {
            finds.lying.retain(|l| l.0 != fit);
            finds.lying.push((fit, at));
        }
    }

    /// The bot has brought it to the depot. It goes on the shelf whether or
    /// not anyone is in; somebody who is has something to say.
    pub fn rover_find_home(&mut self) -> Option<Fit> {
        let fit = self.s.rover_finds.aboard.take()?;
        let now = self.s.clock.now;
        let by = self.rover_mechanic();
        self.s.rover_finds.home.push(Haul { fit, at: now, by });
        if !self.s.rover_kit.owned.contains(&fit) {
            self.s.rover_kit.owned.push(fit);
        }
        let Some(who) = by else { return Some(fit) };
        let text = match fit {
            Fit::Bottle => {
                "Is that off the start cart? You carried that? It’s held its air for forty years. I can plumb it to \
                 blow straight down, if you want to find out what that does."
            }
            Fit::Balloons => {
                "Those are off the bogie on the moor. Look at the size of them. They’ll take some fitting, and you’ll \
                 steer like a barge. You won’t sink, though."
            }
            _ => {
                "The searchlight lamp. My word. The mirror’s hardly marked. It’ll flatten your cell, but you’ll see \
                 where you’re going for once."
            }
        };
        let serial = self.s.rover_word.serial + 1;
        self.s.rover_word = RoverWord { serial, who, text: text.into(), took: false };
        let name = self.name(who);
        let detail = format!(
            "The delivery bot came in off the open ground carrying {} from {}. {} took it in and put it on the depot \
             shelf with the bot’s name on.",
            fit.relic(),
            fit.wreck(),
            first(&name)
        );
        let event = self.log(who, "street", "took in the bot’s find", None, detail, Payload::Bot, vec![]);
        if let Some(e) = self.s.event_mut(event) {
            e.said = vec![Line { who, text: text.into() }];
        }
        self.remember(
            who,
            event,
            format!("The delivery bot hauled {} home from {} by itself.", fit.relic(), fit.wreck()),
        );
        Some(fit)
    }

    /// A blast from the bottle. Returns whether there was the charge for it.
    pub fn rover_hop(&mut self) -> bool {
        let kit = &mut self.s.rover_kit;
        if !kit.has(Fit::Bottle) || kit.charge < HOP || kit.fitting.is_some() {
            return false;
        }
        kit.charge -= HOP;
        kit.plugged = false;
        self.s.rover_finds.hops += 1;
        true
    }
}

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mechanic(sim: &mut Sim) -> Id {
        let depot = sim.salt_stops()[0].depot;
        let who = sim
            .active_residents()
            .map(|p| p.id)
            .find(|&j| sim.s.data.people[j].machine.is_none() && sim.s.data.people[j].born_at.is_none())
            .unwrap();
        let a = sim.edit(who);
        a.room = depot;
        a.act = Work;
        sim.rover_mechanic().unwrap()
    }

    #[test]
    fn a_find_is_heard_of_hauled_and_fitted_for_nothing() {
        let mut sim = Sim::new(42, crate::EVERYONE);
        sim.advance(9 * 60);
        let who = mechanic(&mut sim);
        // Depot talk names the first; nobody tells an unproven bot more.
        assert_eq!(sim.rover_hearsay(None), Some(Fit::Bottle));
        assert_eq!(sim.rover_hearsay(None), None);
        assert_eq!(sim.rover_hearsay(Some(who)), None, "not trusted yet");
        assert!(sim.s.events.back().unwrap().said[0].text.contains("start cart"));
        assert!(!sim.rover_fit(Fit::Bottle), "nobody sells one");
        // Out to the wreck, onto the tray, off again on a bad landing.
        assert!(sim.rover_find_lift(Fit::Bottle));
        assert!(!sim.rover_find_lift(Fit::Balloons), "one at a time");
        sim.rover_find_drop([12., -40.]);
        assert_eq!(sim.s.rover_finds.lies(Fit::Bottle), Some([12., -40.]));
        assert_eq!(sim.rover_find_home(), None, "it is not aboard");
        assert!(sim.rover_find_lift(Fit::Bottle));
        assert_eq!(sim.s.rover_finds.lies(Fit::Bottle), None);
        // Home: on the shelf, and the bench fits it for nothing.
        assert_eq!(sim.rover_find_home(), Some(Fit::Bottle));
        assert_eq!(sim.s.rover_finds.home[0].by, Some(who));
        assert!(sim.s.rover_finds.wanted().next().is_none());
        assert_eq!(sim.s.rover_kit.tips, 0);
        assert!(sim.rover_fit(Fit::Bottle));
        sim.s.clock.now = sim.s.rover_kit.fitting.unwrap().until;
        sim.update_rover_kit();
        assert!(sim.s.rover_kit.has(Fit::Bottle));
        let told = sim.s.events.iter().filter(|e| e.kind == "took in the bot’s find").count();
        assert_eq!(told, 1);
        // Every blast is paid for out of the cell.
        let before = sim.s.rover_kit.charge;
        assert!(sim.rover_hop());
        assert_eq!(sim.s.rover_kit.charge, before - HOP);
        sim.s.rover_kit.charge = HOP - 1;
        assert!(!sim.rover_hop());
        // Earned trust brings the next word.
        sim.s.rover_kit.earned = 4;
        assert_eq!(sim.rover_hearsay(Some(who)), Some(Fit::Balloons));
        assert_eq!(sim.s.rover_finds.wanted().collect::<Vec<_>>(), vec![Fit::Balloons]);
    }

    #[test]
    fn fat_tyres_and_quad_tyres_do_not_share_an_axle() {
        let mut sim = Sim::new(42, crate::EVERYONE);
        sim.advance(9 * 60);
        mechanic(&mut sim);
        sim.s.rover_kit.owned = vec![Fit::Knobbly, Fit::Balloons];
        sim.s.rover_kit.fitted = vec![Fit::Knobbly];
        assert!(sim.rover_fit(Fit::Balloons));
        sim.s.clock.now = sim.s.rover_kit.fitting.unwrap().until;
        sim.update_rover_kit();
        assert_eq!(sim.s.rover_kit.fitted, vec![Fit::Balloons]);
        let h = sim.s.rover_kit.handling();
        let stock = crate::Kit::default().handling();
        assert!(h.top < stock.top && h.grade > stock.grade && h.spill > stock.spill);
    }
}
