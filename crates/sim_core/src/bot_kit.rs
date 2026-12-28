//! The delivery bot as a machine that is earned, fitted and worn.
//!
//! People tip it out of their own pockets for help that mattered. Whoever
//! is working at the depot will fit a part for a price that goes into their
//! pocket, and every part gives something and takes something. The cell
//! runs down with distance, the tyres wear, and neither is ever spent or
//! mended without the driver asking.
use super::*;

/// Cell charge, in tenths of a metre of stock driving.
pub const CELL: u32 = 20_000;
/// Metres of driving that leave a set of tyres bald.
pub const TREAD: u32 = 3_000;
/// Bench minutes to fit or take off one part.
const BENCH: Minute = 2;
/// Charge taken on per minute on the depot lead.
const LEAD: u32 = CELL / 5;
/// What a new set of tyres costs.
pub const TYRES: u64 = 2;
/// Tips kept in the ledger for the driver to read back.
const KEPT: usize = 8;

/// A part somebody at the depot can fit. Each one costs the bot something.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fit {
    /// Quad-bike tyres: climb what the stock ones spin on, but slower.
    Knobbly,
    /// A rewound motor: much faster, twice as thirsty, hard on tyres.
    Overwound,
    /// Rails and a strap round the tray: the load stays in, the bot is heavy.
    Rails,
    /// A skiff fender across the nose: shrugs off dents, hits people harder.
    Fender,
    /// A second cell: twice the range, and the weight of it.
    SecondCell,
    /// Wire feelers off a crab pot: left to work alone it feels its way
    /// round steps, ruts and people. They catch on everything.
    Feelers,
    /// A lamp that knows the depot: left alone it goes home to the lead
    /// before the cell is flat. The lamp never goes out.
    Homing,
    /// A lidded hot box: left alone it carries plates as well as salt.
    /// It sits high.
    HotBox,
    /// Found, never sold (`bot_finds.rs`): the air bottle off an aircraft
    /// start cart, plumbed to blow straight down. A blast throws the bot
    /// into the air and costs a slice of the cell.
    Bottle,
    /// Found: four fat low-pressure aircraft tyres. They float over soft
    /// ground and take a landing; they are slow and steer like a barge.
    Balloons,
    /// Found: the lamp out of a coast searchlight. It lights the way and
    /// eats the cell.
    Searchlight,
}

impl Fit {
    /// Parts that lie out on the island and are never for sale.
    pub const FOUND: [Fit; 3] = [Fit::Bottle, Fit::Balloons, Fit::Searchlight];

    pub fn found(self) -> bool {
        Fit::FOUND.contains(&self)
    }

    /// What the depot will sell.
    pub const ALL: [Fit; 8] = [
        Fit::Feelers,
        Fit::Homing,
        Fit::HotBox,
        Fit::Knobbly,
        Fit::Overwound,
        Fit::Rails,
        Fit::Fender,
        Fit::SecondCell,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Fit::Knobbly => "Quad tyres",
            Fit::Overwound => "Rewound motor",
            Fit::Rails => "Tray rails",
            Fit::Fender => "Skiff fender",
            Fit::SecondCell => "Second cell",
            Fit::Feelers => "Kerb feelers",
            Fit::Homing => "Homing lamp",
            Fit::HotBox => "Hot box",
            Fit::Bottle => "Start-cart bottle",
            Fit::Balloons => "Aircraft tyres",
            Fit::Searchlight => "Searchlight lamp",
        }
    }

    /// What it gives, then what it takes.
    pub fn trade(self) -> (&'static str, &'static str) {
        match self {
            Fit::Knobbly => ("Climbs steep ground without spinning", "A fifth slower, and thirstier"),
            Fit::Overwound => ("Half as fast again, quick off the mark", "Half the range, tyres wear twice as fast"),
            Fit::Rails => ("The load stays in through a hard knock", "Heavy: slow to pick up speed"),
            Fit::Fender => ("Takes a crash without a dent", "Anyone you bump feels it more"),
            Fit::SecondCell => ("Twice the range", "Slower, and worse on a slope"),
            Fit::Feelers => (
                "Left working alone, it seldom sticks and stops for people",
                "The wires catch: the load tips out sooner",
            ),
            Fit::Homing => (
                "Left working alone, it goes home to charge before it runs flat",
                "The lamp never goes out: a fifth less range",
            ),
            Fit::HotBox => (
                "Left working alone, it carries hot plates as well as salt",
                "It sits high: worse on a slope",
            ),
            Fit::Bottle => (
                "J fires a blast of air that throws it a man’s height off the ground",
                "Each blast costs a twenty-fifth of the cell, and it comes down like anything else",
            ),
            Fit::Balloons => (
                "Rolls over turf and bog like road, climbs better, lands soft",
                "A sixth slower, thirstier, and slow to turn",
            ),
            Fit::Searchlight => ("Lights the way ahead after dark", "It eats the cell: a fifth less range"),
        }
    }

    pub fn price(self) -> u64 {
        match self {
            Fit::Knobbly => 5,
            Fit::Overwound => 8,
            Fit::Rails => 4,
            Fit::Fender => 4,
            Fit::SecondCell => 6,
            Fit::Feelers => 4,
            Fit::Homing => 5,
            Fit::HotBox => 5,
            // Not for sale at any price.
            Fit::Bottle | Fit::Balloons | Fit::Searchlight => 0,
        }
    }
}

/// How the bot drives with what is bolted to it and how worn it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Handling {
    /// Top speed with an empty tray, metres a second.
    pub top: f32,
    /// How hard it picks up speed, and how hard it stops.
    pub pick_up: f32,
    pub brake: f32,
    /// The steepest slope the wheels hold, as rise over run.
    pub grade: f32,
    /// Multipliers on the speeds at which a knock tips the load, dents the
    /// bot, and counts as a hard hit on a person.
    pub spill: f32,
    pub dent: f32,
    pub hard: f32,
    /// How far the load can slide in the tray, metres.
    pub sway: f32,
}

/// What is being done to the bot on the depot bench.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Job {
    On(Fit),
    Off(Fit),
    Tyres,
    /// Hosed down round the back (`bot_looks.rs`).
    Wash,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fitting {
    pub until: Minute,
    pub by: Id,
    pub job: Job,
}

/// Why somebody put a hand in their pocket.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Thanks {
    /// Salt they had asked the bot for in the street.
    Asked,
    /// Salt nobody asked for, put on a shelf that someone was minding.
    Shelf,
    /// A plate they ate.
    Plate,
    /// A plate they kept for later.
    Kept,
    /// Their truck, pushed out of a soft place in the road.
    Shove,
    /// What went off the back of their truck, brought in from the road.
    Found,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tip {
    /// Counts every tip the bot has had, so a new one can be noticed.
    pub serial: u32,
    pub who: Id,
    pub amount: u64,
    pub minute: Minute,
    pub thanks: Thanks,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kit {
    /// Parts on the bot now.
    pub fitted: Vec<Fit>,
    /// Parts paid for, on the bot or on the depot shelf with its name on.
    pub owned: Vec<Fit>,
    /// Tips in hand. Only the driver spends them.
    pub tips: u64,
    pub earned: u64,
    pub charge: u32,
    /// Metres on this set of tyres.
    pub tread: u32,
    pub odometer: u64,
    pub ledger: Vec<Tip>,
    pub fitting: Option<Fitting>,
    pub plugged: bool,
    /// The road it is carrying about, up to `FILTH` (`bot_looks.rs`).
    #[serde(default)]
    pub soil: u32,
    /// The lead it is on away from the depot (`bot_leads.rs`).
    #[serde(default)]
    pub lead: Option<Id>,
    /// Everyone who has had a reason to thank it, first thanks first.
    #[serde(default)]
    pub friends: Vec<Id>,
    /// Leads hung by doors for it.
    #[serde(default)]
    pub leads: Vec<crate::DoorLead>,
}

impl Default for Kit {
    fn default() -> Self {
        Kit {
            fitted: vec![],
            owned: vec![],
            tips: 0,
            earned: 0,
            charge: CELL,
            tread: 0,
            odometer: 0,
            ledger: vec![],
            fitting: None,
            plugged: false,
            soil: 0,
            lead: None,
            friends: vec![],
            leads: vec![],
        }
    }
}

impl Kit {
    pub fn has(&self, fit: Fit) -> bool {
        self.fitted.contains(&fit)
    }

    pub fn cell(&self) -> u32 {
        if self.has(Fit::SecondCell) { CELL * 2 } else { CELL }
    }

    /// Charge one metre costs.
    fn thirst(&self) -> u32 {
        let mut t = 10;
        if self.has(Fit::Overwound) {
            t *= 2;
        }
        if self.has(Fit::Knobbly) {
            t = t * 6 / 5;
        }
        if self.has(Fit::Homing) {
            t = t * 5 / 4;
        }
        if self.has(Fit::Balloons) {
            t = t * 6 / 5;
        }
        if self.has(Fit::Searchlight) {
            t = t * 5 / 4;
        }
        t
    }

    /// Metres left in the cell as the bot is fitted now.
    pub fn range(&self) -> u32 {
        self.charge / self.thirst()
    }

    pub fn flat(&self) -> bool {
        self.charge == 0
    }

    pub fn bald(&self) -> bool {
        self.tread >= TREAD
    }

    pub fn handling(&self) -> Handling {
        let mut h = Handling {
            top: 8.,
            pick_up: 4.,
            brake: 20.,
            grade: 0.38,
            spill: 1.,
            dent: 1.,
            hard: 1.,
            sway: 0.14,
        };
        for fit in &self.fitted {
            match fit {
                Fit::Knobbly => {
                    h.top *= 0.8;
                    h.grade += 0.2;
                }
                Fit::Overwound => {
                    h.top *= 1.5;
                    h.pick_up *= 1.7;
                }
                Fit::Rails => {
                    h.spill *= 1.7;
                    h.sway = 0.05;
                    h.pick_up *= 0.7;
                }
                Fit::Fender => {
                    h.dent *= 1.6;
                    h.hard *= 0.6;
                }
                Fit::SecondCell => {
                    h.top *= 0.9;
                    h.grade -= 0.05;
                }
                Fit::Feelers => h.spill *= 0.8,
                Fit::Homing => {}
                Fit::HotBox => h.grade -= 0.04,
                Fit::Balloons => {
                    h.top *= 0.85;
                    h.grade += 0.12;
                    h.spill *= 1.5;
                    h.dent *= 1.5;
                }
                Fit::Bottle | Fit::Searchlight => {}
            }
        }
        // Worn tyres let go sooner and take longer to stop.
        let worn = self.tread as f32 / TREAD as f32;
        if worn >= 1. {
            h.grade -= 0.1;
            h.brake = 8.;
        } else if worn >= 0.6 {
            h.grade -= 0.04;
            h.brake = 14.;
        }
        // Tread packed with mud is no tread at all.
        if crate::Grime::of(self.soil) == crate::Grime::Caked {
            h.grade -= 0.05;
            h.top *= 0.9;
        }
        if self.flat() {
            // The reserve gets it home, at a walk.
            h.top = 1.3;
        }
        h
    }
}

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

impl Sim {
    /// Somebody thanks the bot with what they have in their pocket. Nobody
    /// tips money they have not got; the thanks still stand.
    pub(super) fn rover_tip(&mut self, who: Id, wanted: u64, thanks: Thanks) -> u64 {
        if self.active_resident(who).is_none_or(|p| p.machine.is_some() || p.born_at.is_some()) {
            return 0;
        }
        // A household the bot has wronged and not put right keeps its money.
        if self.rover_shunned(who) {
            return 0;
        }
        self.rover_befriended(who);
        let amount = wanted.min(self.get(who).money);
        if amount == 0 {
            return 0;
        }
        self.edit(who).money -= amount;
        // Boards owed for come out first (`bot_shed`).
        let amount = self.shed_debt(amount);
        if amount == 0 {
            return 0;
        }
        let now = self.s.clock.now;
        let kit = &mut self.s.rover_kit;
        kit.tips += amount;
        kit.earned += amount;
        let serial = kit.ledger.last().map_or(0, |t| t.serial) + 1;
        kit.ledger.push(Tip { serial, who, amount, minute: now, thanks });
        if kit.ledger.len() > KEPT {
            kit.ledger.remove(0);
        }
        // Someone who has just thanked it may tell it what they know.
        self.rover_hearsay(Some(who));
        amount
    }

    /// Whoever is minding a shop the bot has just stocked unasked.
    pub(super) fn rover_shelf_tip(&mut self, station: Id) {
        let keeper = self
            .active_residents()
            .map(|p| p.id)
            .filter(|&j| self.get(j).room == station && self.get(j).act == Work)
            .min();
        if let Some(who) = keeper {
            self.rover_tip(who, 1, Thanks::Shelf);
        }
    }

    /// The wheels turned this far since the bot last said so.
    pub fn rover_rolled(&mut self, metres: u32) {
        let metres = metres.min(400);
        let kit = &mut self.s.rover_kit;
        if metres == 0 || kit.fitting.is_some() {
            return;
        }
        kit.plugged = false;
        kit.odometer += u64::from(metres);
        kit.tread = kit.tread.saturating_add(metres * if kit.has(Fit::Overwound) { 2 } else { 1 });
        kit.charge = kit.charge.saturating_sub(metres * kit.thirst());
        self.rover_soiled(metres);
    }

    /// Put the bot on the depot lead, or take it off.
    pub fn rover_plug(&mut self, on: bool) -> bool {
        let kit = &mut self.s.rover_kit;
        if on && (kit.charge >= kit.cell() || kit.fitting.is_some()) {
            return false;
        }
        kit.plugged = on;
        kit.lead = None;
        true
    }

    fn rover_bench_free(&self) -> Option<Id> {
        if self.s.rover_bench.is_some() || self.s.rover_grounded.is_some() || self.s.rover_kit.fitting.is_some() {
            return None;
        }
        self.rover_mechanic()
    }

    /// Ask whoever is at the depot to bolt a part on. A part not yet owned
    /// is paid for from the bot's tips, into the fitter's own pocket.
    pub fn rover_fit(&mut self, fit: Fit) -> bool {
        let Some(by) = self.rover_bench_free() else { return false };
        let kit = &self.s.rover_kit;
        if kit.has(fit) {
            return false;
        }
        let owned = kit.owned.contains(&fit);
        if !owned && fit.found() {
            // Nobody has one to sell. It has to be fetched.
            return false;
        }
        if !owned {
            if kit.tips < fit.price() {
                return false;
            }
            self.s.rover_kit.tips -= fit.price();
            self.s.rover_kit.owned.push(fit);
            let a = self.edit(by);
            a.money = a.money.saturating_add(fit.price());
        }
        let text = match fit {
            Fit::Knobbly => "Off a quad that drowned at the slip. They’ll climb anything. Slowly.",
            Fit::Overwound => "I rewound this one myself. Don’t tell the harbour master how fast it goes.",
            Fit::Rails => "Bit of bed frame and a cargo strap. Nothing’s leaving that tray.",
            Fit::Fender => "A fender off the old skiff. You’ll bounce. So will whoever you hit.",
            Fit::SecondCell => "It’s heavy and it’s flat. Sit on the lead a while after.",
            Fit::Feelers => "Whiskers, off a crab pot. It’ll feel the step before it hits it. Mostly.",
            Fit::Homing => "This lamp knows where the lead is. When it gets hungry it’ll come home by itself.",
            Fit::HotBox => "Lid off my mother’s stew pot. Now it can do the supper round without you.",
            Fit::Bottle => "Pointing straight down, on a lever. I am not standing near you when you try it.",
            Fit::Balloons => "Four of them, and I had to cut the arches. You’ll float. Steering is your problem.",
            Fit::Searchlight => "It ran a whole battery once. Don’t point it in anyone’s window.",
        };
        self.rover_to_bench(by, Job::On(fit), text);
        true
    }

    /// Have a part taken off and kept on the depot shelf. Costs nothing.
    pub fn rover_unfit(&mut self, fit: Fit) -> bool {
        let Some(by) = self.rover_bench_free() else { return false };
        if !self.s.rover_kit.has(fit) {
            return false;
        }
        self.rover_to_bench(by, Job::Off(fit), "Back on the shelf with your name on it. Hold still.");
        true
    }

    /// A new set of the tyres it has on.
    pub fn rover_tyres(&mut self) -> bool {
        let Some(by) = self.rover_bench_free() else { return false };
        let kit = &mut self.s.rover_kit;
        if kit.tread * 5 < TREAD || kit.tips < TYRES {
            return false;
        }
        kit.tips -= TYRES;
        let a = self.edit(by);
        a.money = a.money.saturating_add(TYRES);
        self.rover_to_bench(by, Job::Tyres, "You could shave with these. Up you come.");
        true
    }

    /// Put the bot on the bench for a job that costs nothing, if someone
    /// is in to do it.
    pub(super) fn rover_bench_job(&mut self, job: Job, text: &str) -> bool {
        let Some(by) = self.rover_bench_free() else { return false };
        self.rover_to_bench(by, job, text);
        true
    }

    fn rover_to_bench(&mut self, by: Id, job: Job, text: &str) {
        let now = self.s.clock.now;
        self.s.rover_kit.plugged = false;
        self.s.rover_kit.fitting = Some(Fitting { until: now + BENCH, by, job });
        let serial = self.s.rover_word.serial + 1;
        self.s.rover_word = RoverWord { serial, who: by, text: text.into(), took: false };
    }

    /// Charge on the lead, and finish bench work whose time has come.
    pub(super) fn update_rover_kit(&mut self) {
        let now = self.s.clock.now;
        if !self.s.rover_kit.plugged {
            self.s.rover_kit.lead = None;
        }
        let rate = self.rover_lead_rate().unwrap_or(LEAD);
        let kit = &mut self.s.rover_kit;
        if kit.plugged {
            kit.charge = (kit.charge + rate).min(kit.cell());
            if kit.charge >= kit.cell() {
                kit.plugged = false;
            }
        }
        let Some(f) = kit.fitting.filter(|f| now >= f.until) else { return };
        kit.fitting = None;
        let (did, memory) = match f.job {
            Job::On(fit) => {
                // One set of tyres on the axles at a time.
                let other = match fit {
                    Fit::Knobbly => Some(Fit::Balloons),
                    Fit::Balloons => Some(Fit::Knobbly),
                    _ => None,
                };
                kit.fitted.retain(|&x| Some(x) != other);
                kit.fitted.push(fit);
                let what = fit.name().to_lowercase();
                let (gain, loss) = fit.trade();
                (
                    format!(
                        "fitted {} to the delivery bot at the depot, {}. {gain}. {loss}.",
                        match fit {
                            Fit::Knobbly | Fit::Rails | Fit::Feelers | Fit::Balloons => what.clone(),
                            _ => format!("a {what}"),
                        },
                        if fit.found() {
                            "which it had hauled in off the open ground itself"
                        } else {
                            "paid for out of its tips"
                        }
                    ),
                    if fit.found() {
                        format!("I fitted the delivery bot with {what} it found and carried home itself.")
                    } else {
                        format!("I fitted the delivery bot with {what}. It paid me from its own tips.")
                    },
                )
            }
            Job::Off(fit) => {
                kit.fitted.retain(|&x| x != fit);
                kit.charge = kit.charge.min(kit.cell());
                return;
            }
            Job::Wash => self.rover_washed(f.by),
            Job::Tyres => {
                kit.tread = 0;
                (
                    "put a new set of tyres on the delivery bot at the depot.".to_string(),
                    "I put new tyres on the delivery bot.".to_string(),
                )
            }
        };
        if self.active_resident(f.by).is_none() {
            return;
        }
        let name = self.name(f.by);
        let kind = if f.job == Job::Wash { "washed the bot" } else { "fitted the bot" };
        let event = self.log(f.by, "street", kind, None, format!("{name} {did}"), Payload::Bot, vec![]);
        let serial = self.s.rover_word.serial + 1;
        let roll = (draw(self.s.seed, f.by * 67 + 9, now) % 3) as usize;
        let text = if f.job == Job::Wash {
            [
                "There. I can see what colour you are again.",
                "That’s the road back where it belongs. Try to stay off the moor.",
                "Clean as the day you came. It won’t last. Off you go.",
            ][roll]
        } else {
            [
                "There. Mind how it handles now. It won’t be what you’re used to.",
                "Done. Bring it back if you hate it. I’ll keep the old bits.",
                "Off you go. Try it somewhere quiet first.",
            ][roll]
        }
        .to_string();
        if let Some(e) = self.s.event_mut(event) {
            e.said = vec![Line { who: f.by, text: text.clone() }];
        }
        self.s.rover_word = RoverWord { serial, who: f.by, text, took: false };
        self.remember(f.by, event, memory);
    }

    /// A line for the ledger: who tipped, and for what.
    pub fn tip_line(&self, tip: &Tip) -> String {
        let name = self.name(tip.who);
        let why = match tip.thanks {
            Thanks::Asked => "for the salt they asked for",
            Thanks::Shelf => "for filling the shelf",
            Thanks::Plate => "for a hot plate",
            Thanks::Kept => "for a plate to keep",
            Thanks::Shove => "for a shove out of the mud",
            Thanks::Found => "for bringing in what fell off the truck",
        };
        format!("{} tipped {} {why}", first(&name), tip.amount)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_mechanic(sim: &mut Sim) -> Id {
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
    fn tips_come_out_of_a_real_pocket() {
        let mut sim = Sim::new(42, crate::EVERYONE);
        sim.advance(9 * 60);
        let who = sim.active_residents().map(|p| p.id).find(|&j| sim.s.data.people[j].machine.is_none()).unwrap();
        sim.edit(who).money = 3;
        assert_eq!(sim.rover_tip(who, 2, Thanks::Plate), 2);
        assert_eq!(sim.rover_tip(who, 2, Thanks::Asked), 1, "only what they have");
        assert_eq!(sim.rover_tip(who, 2, Thanks::Asked), 0);
        assert_eq!((sim.get(who).money, sim.s.rover_kit.tips), (0, 3));
        assert_eq!(sim.s.rover_kit.ledger.len(), 2);
        assert!(sim.tip_line(&sim.s.rover_kit.ledger[0]).contains("hot plate"));
        let kit = sim.s.rover_kit.clone();
        let (state, agents) = sim.snapshot();
        assert_eq!(Sim::restore(state, agents).unwrap().s.rover_kit, kit);
    }

    #[test]
    fn a_part_is_paid_for_once_fitted_by_someone_and_changes_the_drive() {
        let mut sim = Sim::new(42, crate::EVERYONE);
        sim.advance(9 * 60);
        let by = with_mechanic(&mut sim);
        let pocket = sim.get(by).money;
        assert!(!sim.rover_fit(Fit::Overwound), "no tips yet");
        sim.s.rover_kit.tips = 9;
        let stock = sim.s.rover_kit.handling();
        assert!(sim.rover_fit(Fit::Overwound));
        assert_eq!(sim.s.rover_kit.tips, 1);
        assert_eq!(sim.get(by).money, pocket + 8);
        assert_eq!(sim.s.rover_word.who, by);
        assert!(!sim.rover_fit(Fit::Rails), "one job on the bench at a time");
        assert!(!sim.s.rover_kit.has(Fit::Overwound));
        // The fitter stays at the bench in this test.
        let until = sim.s.rover_kit.fitting.unwrap().until;
        sim.s.clock.now = until;
        sim.update_rover_kit();
        let kit = &sim.s.rover_kit;
        assert!(kit.has(Fit::Overwound) && kit.fitting.is_none());
        let hot = kit.handling();
        assert!(hot.top > stock.top * 1.4 && hot.pick_up > stock.pick_up);
        assert_eq!(kit.range() * 2, Kit::default().range());
        let e = sim.s.events.back().unwrap();
        assert_eq!(e.kind, "fitted the bot");
        assert!(e.detail.contains(&sim.name(by)) && e.detail.contains("rewound motor"), "{}", e.detail);
        // Off costs nothing, and back on costs nothing a second time.
        let by = with_mechanic(&mut sim);
        assert!(sim.rover_unfit(Fit::Overwound));
        sim.s.clock.now += BENCH;
        sim.update_rover_kit();
        assert!(!sim.s.rover_kit.has(Fit::Overwound));
        let _ = by;
        assert!(sim.rover_fit(Fit::Overwound));
        assert_eq!(sim.s.rover_kit.tips, 1);
    }

    #[test]
    fn nobody_in_means_no_fitting() {
        let mut sim = Sim::new(42, crate::EVERYONE);
        sim.advance(2 * 60);
        sim.s.rover_kit.tips = 20;
        if sim.rover_mechanic().is_none() {
            assert!(!sim.rover_fit(Fit::Rails));
            assert_eq!(sim.s.rover_kit.tips, 20);
        }
    }

    #[test]
    fn driving_drains_the_cell_and_wears_the_tyres() {
        let mut sim = Sim::new(42, crate::EVERYONE);
        sim.advance(9 * 60);
        let full = sim.s.rover_kit.range();
        assert_eq!(full, 2000);
        sim.rover_rolled(300);
        assert_eq!(sim.s.rover_kit.range(), 1700);
        assert_eq!(sim.s.rover_kit.tread, 300);
        for _ in 0..10 {
            sim.rover_rolled(300);
        }
        let kit = &sim.s.rover_kit;
        assert!(kit.flat() && kit.bald());
        let limp = kit.handling();
        assert!(limp.top < 2. && limp.brake < 10. && limp.grade < 0.3);
        // The lead fills it in sim time, and driving off pulls the plug.
        assert!(sim.rover_plug(true));
        let now = sim.s.clock.now;
        sim.advance(now + 2);
        let part = sim.s.rover_kit.charge;
        assert!(part > 0 && part < CELL, "{part}");
        sim.rover_rolled(1);
        assert!(!sim.s.rover_kit.plugged);
        assert!(sim.rover_plug(true));
        sim.advance(now + 30);
        assert_eq!(sim.s.rover_kit.charge, CELL);
        assert!(!sim.s.rover_kit.plugged && !sim.rover_plug(true));
        // New tyres are asked and paid for, never taken.
        let by = with_mechanic(&mut sim);
        assert!(!sim.rover_tyres(), "no money, no tyres");
        sim.s.rover_kit.tips = 2;
        assert!(sim.rover_tyres());
        sim.s.clock.now += BENCH;
        sim.update_rover_kit();
        assert_eq!((sim.s.rover_kit.tread, sim.s.rover_kit.tips), (0, 0));
        let _ = by;
    }
}
