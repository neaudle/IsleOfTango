//! The board: every job the bot could take, as rows to click or pick by
//! number. Parked at the depot it turns over to show the lead, the tyres and
//! the parts whoever is working there will fit.
use super::*;
use crate::theme::*;
use egui::{FontId, Sense, Stroke, vec2};
use sim_core::{Fit, TREAD, TYRES, kitchen::dish_name};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Pick {
    Salt(usize),
    Assist(usize, u64),
    Plate(usize),
    Part(Fit),
    /// Go and get a part that lies out on the island.
    Find(Fit),
    Tyres,
    Wash,
    Plug,
    Shop(bool),
}

pub(super) struct Row {
    pub pick: Pick,
    pub title: String,
    pub detail: String,
    /// The errand in hand, or a part on the bot.
    pub on: bool,
    pub enabled: bool,
}

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

impl Rover {
    /// Only the bearing changes. Loading and unloading always use the
    /// actual cargo target, and a loose load takes priority.
    pub(super) fn rescue<'a>(&self, feed: &'a Feed) -> Option<(&'a sim_core::TownBot, Vec3)> {
        let (k, since) = self.detour?;
        let (snag, at) = crate::town_bots::stranded(feed, k)?;
        (snag.at == since && self.spill.is_none() && self.hand.fall.is_none())
            .then(|| (&feed.view.town_bots[k], at))
    }

    /// Everything the bot could be doing next.
    pub(super) fn jobs(&self, feed: &Feed) -> Vec<Row> {
        let f = &feed.view;
        let d = &feed.data;
        let metres = |at: Vec3| format!("{:.0} m", at.distance(self.pos));
        let plating = self.spill.is_none() && self.plating(feed);
        let mut rows = vec![];
        if f.rover_meal.is_none() {
            for (i, s) in f.salt_stops.iter().enumerate() {
                let name = &d.rooms[s.station].name;
                let state = if !s.space {
                    "shelf full"
                } else if s.bags == 0 {
                    "none left"
                } else if s.bags < s.low {
                    "running low"
                } else {
                    "in stock"
                };
                // Whoever asked, or whoever is in to see it arrive.
                let asked = match (self.calls.asked_by(i), self.keeper(feed, s.station)) {
                    (Some(who), _) => format!(" · {} asked", first(&d.people[who].name)),
                    (_, Some(who)) => format!(" · {} is in", first(&d.people[who].name)),
                    _ => " · nobody in".to_string(),
                };
                rows.push(Row {
                    pick: Pick::Salt(i),
                    title: if f.rover_loaded { format!("Salt to {name}") } else { format!("Salt for {name}") },
                    detail: format!(
                        "{} {} · {state}{}{asked} · {}",
                        s.bags,
                        if s.bags == 1 { "bag" } else { "bags" },
                        // How many it would take to see them right: the
                        // reason to pile more than one on.
                        match s.low.saturating_sub(s.bags) {
                            0 => String::new(),
                            n => format!(" · {n} short"),
                        },
                        metres(dock(feed, s.station))
                    ),
                    on: !plating && self.stop == i && self.find_target(feed).is_none(),
                    enabled: true,
                });
            }
        }
        if !f.rover_loaded {
            for who in self.diners(feed) {
                let name = &d.people[who].name;
                let place = &d.rooms[f.poses[who].room].name;
                let aboard = f.rover_meal.is_some();
                let job = self.plate_job(feed, who);
                let detail = if aboard {
                    format!("{place} · {}", metres(self.meet(feed, who)))
                } else if let Some((room, dish)) = job {
                    format!("{} from the {} · at {place}", dish_name(d, dish), d.rooms[room].name)
                } else {
                    "No pot open in town".to_string()
                };
                rows.push(Row {
                    pick: Pick::Plate(who),
                    title: if aboard { format!("Plate to {name}") } else { format!("Hot plate for {name}") },
                    detail,
                    on: self.plate.job.is_some_and(|j| j.who == who),
                    enabled: aboard || job.is_some(),
                });
            }
        }
        // One aboard is the errand in hand: it heads the board.
        let finds = self.find_rows(feed);
        if self.find_aboard(feed).is_some() {
            rows.splice(0..0, finds);
        } else {
            rows.extend(finds);
        }
        let mut rescues = Vec::new();
        for (k, bot) in f.town_bots.iter().enumerate() {
            let Some((snag, at)) = crate::town_bots::stranded(feed, k) else { continue };
            let on = self.detour == Some((k, snag.at));
            let job = if on { "End detour" } else if snag.cause == sim_core::Snagged::Tipped {
                "Right"
            } else {
                "Push free"
            };
            let why = crate::town_bots::cargo(feed, bot).unwrap_or_else(|| "Stuck on the road".into());
            rescues.push(Row {
                pick: Pick::Assist(k, snag.at),
                title: format!("{job} · {}", bot.name),
                detail: format!("{why} · {}", metres(at)),
                on,
                enabled: on || (self.spill.is_none() && self.hand.fall.is_none()),
            });
        }
        if self.rescue(feed).is_some() {
            for row in &mut rows {
                row.on = false;
            }
        }
        rows.splice(0..0, rescues);
        rows
    }

    /// The lead, the tyres and the shelf of parts at the depot.
    pub(super) fn parts(&self, feed: &Feed) -> Vec<Row> {
        let f = &feed.view;
        let kit = &f.rover_kit;
        let bench = f.rover_mechanic.is_some()
            && kit.fitting.is_none()
            && f.rover_bench.is_none()
            && f.rover_grounded.is_none();
        let mut rows = vec![Row {
            pick: Pick::Plug,
            title: if kit.plugged { "Unplug".into() } else { "Charge on the depot lead".into() },
            detail: format!("Cell {}% · {} m left · free here", kit.charge * 100 / kit.cell(), kit.range()),
            on: kit.plugged,
            enabled: kit.plugged || kit.charge < kit.cell(),
        }];
        if kit.tread * 5 >= TREAD {
            rows.push(Row {
                pick: Pick::Tyres,
                title: format!("New tyres · {TYRES} tips"),
                detail: format!("These are {}% worn", (kit.tread * 100 / TREAD).min(100)),
                on: false,
                enabled: bench && kit.tips >= TYRES,
            });
        }
        let grime = sim_core::Grime::of(kit.soil);
        if grime != sim_core::Grime::Clean {
            rows.push(Row {
                pick: Pick::Wash,
                title: "Hose it down · free".into(),
                detail: match grime {
                    sim_core::Grime::Caked => "Caked in mud: poor grip, and it loses its way alone".into(),
                    _ => format!("{} from the road. Rain only takes the loose dirt off", grime.words()),
                },
                on: false,
                enabled: bench,
            });
        }
        // What it brought home itself comes first; nobody sells those.
        let found = Fit::FOUND.into_iter().filter(|f| kit.owned.contains(f) || kit.has(*f));
        for fit in found.chain(Fit::ALL) {
            let (gain, loss) = fit.trade();
            let fitted = kit.has(fit);
            let owned = kit.owned.contains(&fit);
            let (title, detail) = if fitted {
                (format!("{} · fitted", fit.name()), format!("Take it off for nothing. {loss}."))
            } else if owned {
                (
                    format!("{} · on the shelf", fit.name()),
                    if fit.found() {
                        format!("You hauled it home: fitted for nothing. {gain}. {loss}.")
                    } else {
                        format!("Yours already. {gain}. {loss}.")
                    },
                )
            } else {
                (format!("{} · {} tips", fit.name(), fit.price()), format!("{gain}. {loss}."))
            };
            rows.push(Row {
                pick: Pick::Part(fit),
                title,
                detail,
                on: fitted,
                enabled: bench && (fitted || owned || kit.tips >= fit.price()),
            });
        }
        rows
    }

    pub(super) fn rows(&self, feed: &Feed) -> Vec<Row> {
        if self.gear.shop { self.parts(feed) } else { self.jobs(feed) }
    }

    pub(super) fn pick(&mut self, feed: &Feed, pick: Pick) {
        let f = &feed.view;
        if matches!(pick, Pick::Salt(_) | Pick::Plate(_) | Pick::Find(_)) {
            self.detour = None;
        }
        match pick {
            Pick::Assist(k, since) => {
                self.detour = (self.detour != Some((k, since))).then_some((k, since));
            }
            Pick::Salt(i) if i < f.salt_stops.len() && f.rover_meal.is_none() => {
                self.stop = i;
                self.plate.job = None;
                self.finds.seek = None;
            }
            Pick::Plate(who) if !f.rover_loaded => {
                self.finds.seek = None;
                self.plate_pick(feed, who)
            }
            Pick::Find(fit) if f.rover_meal.is_none() => {
                self.plate.job = None;
                self.find_pick(feed, fit);
            }
            Pick::Part(fit) => {
                let _ = feed.input.try_send(Cmd::RoverFit(fit, !f.rover_kit.has(fit)));
            }
            Pick::Tyres => {
                let _ = feed.input.try_send(Cmd::RoverTyres);
            }
            Pick::Wash => {
                let _ = feed.input.try_send(Cmd::RoverWash);
            }
            Pick::Plug => {
                if feed.input.try_send(Cmd::RoverPlug(!f.rover_kit.plugged)).is_ok() && !f.rover_kit.plugged {
                    self.gear.shop = false;
                }
            }
            Pick::Shop(open) => self.gear.shop = open && self.at_bay(),
            _ => {}
        }
    }

    fn board_title(&self, feed: &Feed) -> (String, String) {
        let f = &feed.view;
        let kit = &f.rover_kit;
        if !self.gear.shop {
            return ("Who needs something".into(), "Click one, or press its number".into());
        }
        let who = match (kit.fitting, f.rover_mechanic) {
            (Some(fitting), _) => format!("{} has you on the bench", first(&feed.data.people[fitting.by].name)),
            (_, Some(who)) => format!("{} is in and will fit parts", first(&feed.data.people[who].name)),
            _ => "Nobody is in. Parts need a pair of hands".into(),
        };
        (format!("Depot · {} tips in hand", kit.tips), who)
    }

    /// Draw the board with its top left corner at `at`.
    pub(super) fn board(&self, ctx: &egui::Context, feed: &Feed, at: egui::Pos2, room: f32) {
        let rows = self.rows(feed);
        let bay = self.at_bay();
        if rows.is_empty() && !bay {
            return;
        }
        let (head, sub) = self.board_title(feed);
        let mut clicked = None;
        egui::Area::new(egui::Id::new("rover_board")).fixed_pos(at).show(ctx, |ui| {
            egui::Frame::new().fill(NIGHT).corner_radius(8).inner_margin(8).show(ui, |ui| {
                ui.set_width(262.);
                ui.spacing_mut().item_spacing.y = 4.;
                ui.label(egui::RichText::new(head).size(16.).color(BRIGHT).strong());
                ui.label(egui::RichText::new(sub).size(12.5).color(FADED));
                let mut left = room - 70.;
                for (i, row) in rows.iter().enumerate() {
                    let width = ui.available_width();
                    let ink = if !row.enabled {
                        FADED
                    } else if row.on {
                        LAMP
                    } else {
                        BRIGHT
                    };
                    let wrap = width - 40.;
                    let title = ui.painter().layout(row.title.clone(), FontId::proportional(15.), ink, wrap);
                    let detail = ui.painter().layout(row.detail.clone(), FontId::proportional(12.5), FADED, wrap);
                    let height = title.size().y + detail.size().y + 11.;
                    left -= height + 4.;
                    if left < 0. {
                        break;
                    }
                    let sense = if row.enabled { Sense::click() } else { Sense::hover() };
                    let (rect, response) = ui.allocate_exact_size(vec2(width, height), sense);
                    let fill = if row.on {
                        RAISED
                    } else if row.enabled && response.hovered() {
                        HOVER
                    } else {
                        PANEL
                    };
                    let edge = if row.on { Stroke::new(2_f32, LAMP) } else { Stroke::new(1_f32, EDGE) };
                    let p = ui.painter();
                    p.rect(rect, 6., fill, edge, egui::StrokeKind::Inside);
                    if i < 9 {
                        let cap = egui::Rect::from_min_size(rect.min + vec2(7., 7.), vec2(20., 20.));
                        p.rect_filled(cap, 4., if row.on { LAMP } else { PRESSED });
                        p.text(
                            cap.center(),
                            egui::Align2::CENTER_CENTER,
                            (i + 1).to_string(),
                            FontId::proportional(13.),
                            if row.on { NIGHT } else { BRIGHT },
                        );
                    }
                    let x = rect.left() + 34.;
                    let y = rect.top() + 5.;
                    let drop = title.size().y;
                    p.galley(egui::pos2(x, y), title, ink);
                    p.galley(egui::pos2(x, y + drop + 1.), detail, FADED);
                    if response.clicked() {
                        clicked = Some(row.pick);
                    }
                }
                if self.gear.shop {
                    for tip in feed.view.rover_kit.ledger.iter().rev().take(3) {
                        let why = match tip.thanks {
                            sim_core::Thanks::Asked => "salt they asked for",
                            sim_core::Thanks::Shelf => "a filled shelf",
                            sim_core::Thanks::Plate => "a hot plate",
                            sim_core::Thanks::Kept => "a plate to keep",
                            sim_core::Thanks::Shove => "a shove out of the mud",
                            sim_core::Thanks::Found => "what fell off the truck",
                        };
                        let name = &feed.data.people[tip.who].name;
                        ui.label(
                            egui::RichText::new(format!("{name} tipped {} for {why}", tip.amount))
                                .size(12.5)
                                .color(FADED),
                        );
                    }
                }
                if bay {
                    let text = if !self.gear.shop {
                        "P  Parts and charging"
                    } else if self.charge_view(feed) {
                        "P  Close parts"
                    } else {
                        "P  Back to the jobs"
                    };
                    let button = egui::Button::new(egui::RichText::new(text).size(14.).color(LAMP)).fill(PANEL);
                    if ui.add(button).clicked() {
                        clicked = Some(Pick::Shop(!self.gear.shop));
                    }
                }
            });
        });
        if let Some(pick) = clicked
            && let Ok(mut slot) = self.gear.picked.lock()
        {
            *slot = Some(pick);
        }
    }
}

#[cfg(test)]
impl Rover {
    pub(crate) fn line_up(&mut self, feed: &Feed, at: Vec3, way: Vec3) {
        self.init(feed);
        self.pos = ground(feed, at);
        self.yaw = (-way.x).atan2(-way.z);
        self.settle(feed);
        let pad = self.target(feed);
        let mut keys = ButtonInput::default();
        keys.press(KeyCode::Digit1);
        self.gear_step(feed, &keys, 0.);
        let (bot, _) = self.rescue(feed).expect("first job offers a detour");
        assert_eq!(self.target(feed), pad, "detour must not redirect a load");
        let ctx = egui::Context::default();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1280., 720.));
        let output = ctx.run(egui::RawInput { screen_rect: Some(screen), ..default() }, |ctx| {
            hud(ctx, feed, self, |_| None)
        });
        assert!(output.shapes.iter().any(|s| matches!(&s.shape,
            egui::Shape::Text(t) if t.galley.text().contains(&format!("Detour to {}", bot.name))
        )));
    }
}

#[test]
#[ignore = "full island"]
fn board() {
    use KeyCode::*;
    let mut feed = Feed::from_sim(42, sim_core::Sim::new(42, sim_core::EVERYONE), 5060);
    let mut rover = Rover::default();
    rover.start(&feed);
    let press = |r: &mut Rover, f: &Feed, key: Option<KeyCode>| {
        let mut keys = ButtonInput::default();
        if let Some(k) = key {
            keys.press(k);
        }
        r.frame(f, &keys, 0.05);
    };
    press(&mut rover, &feed, None);
    let rows = rover.jobs(&feed);
    assert!(rows.len() >= 2 && rows.iter().all(|r| r.title.starts_with("Salt for")));
    assert_eq!(rows.iter().filter(|r| r.on).count(), 1);
    let other = (rover.stop + 1) % feed.view.salt_stops.len();
    press(&mut rover, &feed, Some([Digit1, Digit2][other]));
    assert_eq!(rover.stop, other);
    // A click on a row does what its number does.
    let ctx = egui::Context::default();
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1024., 700.));
    let run = |r: &Rover, events: Vec<egui::Event>| {
        ctx.run(egui::RawInput { screen_rect: Some(screen), events, ..default() }, |ctx| hud(ctx, &feed, r, |_| None))
    };
    run(&rover, vec![]);
    let output = run(&rover, vec![]);
    let wanted = &rover.jobs(&feed)[1 - other].title;
    let at = output
        .shapes
        .iter()
        .find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text() == wanted => Some(t.visual_bounding_rect().center()),
            _ => None,
        })
        .expect("the other job is on the board");
    assert!(screen.contains(at));
    let button = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: default(),
    };
    run(&rover, vec![egui::Event::PointerMoved(at)]);
    run(&rover, vec![button(true)]);
    run(&rover, vec![button(false)]);
    press(&mut rover, &feed, None);
    assert_eq!(rover.stop, 1 - other, "the click chose the job");
    // Parked where it loaded, the board turns over to the depot.
    assert!(rover.at_bay());
    press(&mut rover, &feed, Some(KeyP));
    assert!(rover.gear.shop);
    let text = plate::shown(&rover, &feed);
    for part in ["Charge on the depot lead", "Rewound motor · 8 tips", "Quad tyres", "tips in hand"] {
        assert!(text.contains(part), "missing {part} in {text}");
    }
    assert!(rover.parts(&feed).iter().skip(1).all(|r| !r.enabled), "nothing to spend yet");
    let wait = |f: &mut Feed, done: &dyn std::ops::Fn(&Feed) -> bool| {
        for _ in 0..500 {
            f.refresh();
            if done(f) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("the island never answered");
    };
    feed.input.try_send(Cmd::RoverRolled(300)).unwrap();
    wait(&mut feed, &|f| f.view.rover_kit.charge < sim_core::CELL);
    assert!(rover.gear_status(&feed).contains("Cell 85%"), "{}", rover.gear_status(&feed));
    press(&mut rover, &feed, Some(KeyC));
    wait(&mut feed, &|f| f.view.rover_kit.plugged);
    let text = plate::shown(&rover, &feed);
    assert!(text.contains("Depot") && text.contains("85%") && text.contains("Unplug"), "{text}");
    for hidden in ["Salt for", "Rewound motor", "Brake", "Time is passing", "M  All stops"] {
        assert!(!text.contains(hidden), "{text}");
    }
    press(&mut rover, &feed, Some([Digit1, Digit2][other]));
    assert_eq!(rover.stop, 1 - other, "hidden jobs must not redirect the rover");
    press(&mut rover, &feed, Some(KeyM));
    let map = plate::shown(&rover, &feed);
    assert!(map.contains("M  Close") && map.contains("Unplug"), "{map}");
    press(&mut rover, &feed, Some(KeyM));
    press(&mut rover, &feed, Some(KeyH));
    assert!(plate::shown(&rover, &feed).contains("Salt for"));
    press(&mut rover, &feed, Some(KeyH));
    press(&mut rover, &feed, Some(KeyP));
    assert!(plate::shown(&rover, &feed).contains("Rewound motor"));
    press(&mut rover, &feed, Some(KeyC));
    wait(&mut feed, &|f| !f.view.rover_kit.plugged);
    let text = plate::shown(&rover, &feed);
    assert!(text.contains("M  All stops") && !text.contains("Unplug"), "{text}");
    // Driving off leaves the board for the jobs again.
    rover.pos += Vec3::X * 30.;
    press(&mut rover, &feed, None);
    assert!(!rover.gear.shop);
}
