//! What the bot has earned, what is bolted to it and how worn it is, as the
//! driver feels and reads it. The simulation owns all of it (`bot_kit`).
use super::*;
use sim_core::{Handling, Job, TREAD};

#[derive(Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct Gear {
    /// Metres driven that the island has not been told about yet.
    rolled: f32,
    seen_tip: Option<u32>,
    /// How many keepsakes it wore, and when it was last cleaned, at the
    /// last look: a new one is said once.
    seen_worn: Option<usize>,
    seen_clean: Option<Option<u64>>,
    pub(super) flash: Option<(String, f32)>,
    /// The depot's parts are on the board instead of the jobs.
    pub shop: bool,
    /// A row clicked on the board, waiting for the next frame.
    #[serde(skip)]
    pub picked: std::sync::Mutex<Option<board::Pick>>,
}

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

const DIGITS: [KeyCode; 9] = [
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::Digit5,
    KeyCode::Digit6,
    KeyCode::Digit7,
    KeyCode::Digit8,
    KeyCode::Digit9,
];

impl Rover {
    pub(super) fn handling(&self, feed: &Feed) -> Handling {
        self.range().through(feed.view.rover_kit.handling())
    }

    /// Stopped where it first loaded: the depot's lead and bench are in reach.
    pub(super) fn at_bay(&self) -> bool {
        self.velocity().length() < 0.5 && self.bumps.home.is_some_and(|(home, _)| home.distance(self.pos) < 6.)
    }

    /// Tell the island how far the wheels have turned, ten metres at a time.
    pub(super) fn odometer(&mut self, feed: &Feed, metres: f32) {
        self.gear.rolled += metres;
        if self.gear.rolled >= 10. {
            let whole = self.gear.rolled as u32;
            self.gear.rolled -= whole as f32;
            let _ = feed.input.try_send(Cmd::RoverRolled(whole));
        }
    }

    pub(super) fn gear_step(&mut self, feed: &Feed, keys: &ButtonInput<KeyCode>, dt: f32) {
        let kit = &feed.view.rover_kit;
        let last = kit.ledger.last();
        if let (Some(seen), Some(tip)) = (self.gear.seen_tip, last)
            && tip.serial > seen
        {
            // They say so themselves (`console.rs`).
            self.console_step(feed, Some(*tip), dt);
        } else {
            self.console_step(feed, None, dt);
        }
        self.gear.seen_tip = Some(last.map_or(0, |t| t.serial));
        // Somebody wiped it down, or left something on it.
        let looks = &feed.view.rover_looks;
        let clean = looks.cleaned.map(|c| c.at);
        if let (Some(seen), Some(c)) = (self.gear.seen_clean, looks.cleaned)
            && seen != clean
            && !c.hose
        {
            let name = first(&feed.data.people[c.by].name);
            self.gear.flash = Some((format!("{name} wiped the mud off you"), 8.));
        }
        self.gear.seen_clean = Some(clean);
        if let (Some(seen), Some(k)) = (self.gear.seen_worn, looks.worn.last())
            && looks.worn.len() > seen
        {
            let name = first(&feed.data.people[k.by].name);
            let what = sim_core::keepsake_name(k.kind).to_lowercase();
            self.gear.flash = Some((format!("{name} left a {what} on you · it stays on"), 10.));
        }
        self.gear.seen_worn = Some(looks.worn.len());
        if let Some((_, left)) = &mut self.gear.flash {
            *left -= dt;
            if *left <= 0. {
                self.gear.flash = None;
            }
        }
        if let Some((k, since)) = self.detour
            && let Some(bot) = feed.view.town_bots.get(k)
        {
            let snag = bot.trip.as_ref().and_then(|t| t.stuck(feed.view.minute)).filter(|s| s.at == since);
            if snag.is_none_or(|s| s.helper.is_some()) {
                self.detour = None;
                if let Some((who, _)) = snag.and_then(|s| s.helper) {
                    let name = first(&feed.data.people[who].name);
                    self.gear_flash(format!("{name} is helping {} · back to your route", bot.name));
                }
            }
        }
        let bay = self.at_bay();
        if !bay {
            self.gear.shop = false;
        }
        let mut pick = self.gear.picked.lock().ok().and_then(|mut p| p.take());
        if self.assisting() || !self.hand.idle() {
            return;
        }
        if bay && keys.just_pressed(KeyCode::KeyP) {
            pick = Some(board::Pick::Shop(!self.gear.shop));
        }
        if bay && keys.just_pressed(KeyCode::KeyC) {
            pick = Some(board::Pick::Plug);
        }
        let rows = if self.charge_view(feed) && !self.gear.shop {
            Vec::new()
        } else {
            self.rows(feed)
        };
        for (i, key) in DIGITS.into_iter().enumerate() {
            if keys.just_pressed(key)
                && let Some(row) = rows.get(i).filter(|r| r.enabled)
            {
                pick = Some(row.pick);
            }
        }
        if let Some(pick) = pick {
            self.pick(feed, pick);
        }
    }

    /// Something the driver should read once, on the strip.
    pub(super) fn gear_flash(&mut self, text: String) {
        self.gear.flash = Some((text, 8.));
    }

    /// Money, range and rubber in words, for whoever hovers the gauges.
    pub(super) fn gear_status(&self, feed: &Feed) -> String {
        let kit = &feed.view.rover_kit;
        let cell = kit.charge * 100 / kit.cell();
        let worn = (kit.tread * 100 / TREAD).min(100);
        let tyres = match worn {
            0..60 => format!("Tyres {worn}% worn"),
            60..100 => format!("Tyres {worn}% worn · losing grip"),
            _ => "Tyres bald".to_string(),
        };
        format!("Tips {}   ·   Cell {cell}% · {} m   ·   {tyres}", kit.tips, kit.range())
    }

    pub(super) fn gear_rows(&self, ui: &mut egui::Ui, feed: &Feed) {
        let kit = &feed.view.rover_kit;
        if let Some((text, _)) = &self.gear.flash {
            ui.colored_label(crate::theme::LAMP, text);
        }
        if (kit.flat() || kit.charge * 5 < kit.cell()) && !kit.plugged {
            // Say where, not only that: the nearest lead by name.
            let (name, far) = self.lead_nearest(feed);
            let far = (far / 10.).round() * 10.;
            if kit.flat() {
                ui.colored_label(
                    crate::theme::TROUBLE,
                    format!("Cell flat · crawling on the reserve · nearest lead {far:.0} m, {name}"),
                );
            } else {
                ui.colored_label(
                    crate::theme::LAMP,
                    format!("Cell low · {} m left · nearest lead {far:.0} m, {name}", kit.range()),
                );
            }
        }
        if kit.bald() {
            ui.colored_label(
                crate::theme::LAMP,
                "Tyres bald · long stops, no grip on a slope · new ones at the depot",
            );
        }
        if sim_core::Grime::of(kit.soil) == sim_core::Grime::Caked {
            ui.colored_label(
                crate::theme::LAMP,
                "Caked in mud · slower, worse on a slope · the depot will hose it off",
            );
        }
    }

    /// What the bench or the lead is doing, ahead of any driving advice.
    pub(super) fn gear_instruction(&self, feed: &Feed) -> Option<String> {
        let f = &feed.view;
        let kit = &f.rover_kit;
        if let Some(fitting) = kit.fitting {
            let who = first(&feed.data.people[fitting.by].name);
            let left = fitting.until.saturating_sub(f.minute).max(1);
            let work = match fitting.job {
                Job::On(fit) => format!("fitting the {}", fit.name().to_lowercase()),
                Job::Off(fit) => format!("taking the {} off", fit.name().to_lowercase()),
                Job::Tyres => "changing the tyres".to_string(),
                Job::Wash => "hosing you down".to_string(),
            };
            return Some(format!("On the bench · {who} is {work} · {left} min"));
        }
        if kit.plugged && kit.lead.is_none() {
            return Some(format!(
                "On the depot lead · {}% · drive off when you like",
                kit.charge * 100 / kit.cell()
            ));
        }
        None
    }
}

#[test]
fn a_flat_cell_crawls_and_a_rewound_motor_flies() {
    let mut kit = sim_core::Kit::default();
    let stock = kit.handling();
    kit.fitted.push(sim_core::Fit::Overwound);
    assert!(kit.handling().top >= stock.top * 1.5);
    kit.charge = 0;
    assert!(kit.handling().top < 2.);
}
