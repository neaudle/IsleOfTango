// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Temporary play on the live terrain. Menu actions use the same setups as
//! the playtest mailbox. A checkpoint stays out of reach of those actions.
use super::{Do, Menu, Original, Page, Rig, Row, begin};
use crate::{Game, Play, save::Session};
use tango_core::{glam::Vec3Swizzles, island::upgrade_sites::SITES, people::heading_to};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Panel { Home, Places, Upgrades, Upgrade(usize), Watch, Visit, Rover, Weather, Scenes, Kolikko }

impl Panel {
    pub(super) fn heading(self) -> String {
        let heading = match self {
            Self::Home => "DEBUG MENU",
            Self::Places => "PARK ON THE NEAREST ROAD",
            Self::Upgrades => "UPGRADE POIS",
            Self::Upgrade(i) => return SITES[i].name.to_uppercase(),
            Self::Watch => "FOLLOW IN CINEMA TANGO",
            Self::Visit => "PARK OUTSIDE THEIR HOME",
            Self::Rover => "ROVER AND TRAILER",
            Self::Weather => "TIME AND WEATHER",
            Self::Kolikko => "KOLIKKO",
            Self::Scenes => "PLAY A SCENE",
        };
        heading.into()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Action {
    Command(String),
    Park(usize),
    AtUpgrade(usize),
    ApproachUpgrade(usize),
    Hour(u8),
    BringCoin,
    Credit,
    Spend,
    EmptyWallet,
    Restore,
}

#[derive(Default)]
pub(super) struct Catalog {
    places: Vec<Row>,
    watch: Vec<Row>,
    visit: Vec<Row>,
}

fn command(label: &str, text: &str) -> Row {
    Row::new(label, Do::Test(Action::Command(text.into())))
}

impl Menu {
    pub fn debug(&mut self, game: &Game) {
        let mut catalog = Catalog::default();
        for (i, place) in game.world.places.iter().enumerate() {
            let mut row = Row::new(place.name.to_uppercase(), Do::Test(Action::Park(i)));
            let distance = place.pos.distance(game.rover.pos.xz());
            row.aside = format!("{distance:.0} M");
            catalog.places.push(row);
        }
        for p in &game.people {
            let label = p.name.to_uppercase();
            let mut row = command(&label, &format!("cinema {}", p.name));
            row.aside = if p.outdoors() { "OUTSIDE" } else { "INDOORS" }.into();
            catalog.watch.push(row);
            if p.house.is_some() {
                catalog.visit.push(command(&label, &format!("outside {}", p.name)));
            }
        }
        for list in [&mut catalog.places, &mut catalog.watch, &mut catalog.visit] {
            list.sort_by(|a, b| a.label.cmp(&b.label));
        }
        self.catalog = catalog;
        self.go(Page::Debug(Panel::Home));
    }

    pub(super) fn tools(&self, panel: Panel) -> Vec<Row> {
        use Panel::*;
        let page = |name, panel| Row::new(name, Do::Go(Page::Debug(panel)));
        let hour = |name, h| Row::new(name, Do::Test(Action::Hour(h)));
        match panel {
            Home => {
                let mut rows = vec![
                    page("PLAY A SCENE", Scenes),
                    page("MOVE ROVER TO A PLACE", Places),
                    page("UPGRADE POIS", Upgrades),
                    page("VISIT A RESIDENT", Visit),
                    page("FOLLOW A RESIDENT", Watch),
                    page("ROVER AND TRAILER", Rover),
                    page("TIME AND WEATHER", Weather),
                    page("KOLIKKO", Kolikko),
                ];
                if self.original.is_some() {
                    rows.push(Row::new("END TEST AND RESTORE ISLAND", Do::Test(Action::Restore)));
                }
                rows
            }
            Places => self.catalog.places.clone(),
            Upgrades => SITES.iter().enumerate().map(|(i, site)| {
                let mut row = Row::new(site.name.to_uppercase(), Do::Go(Page::Debug(Upgrade(i))));
                row.aside = site.upgrades.to_uppercase();
                row
            }).collect(),
            Upgrade(i) => {
                let mut approach = Row::new("ON THE APPROACH ROAD", Do::Test(Action::ApproachUpgrade(i)));
                approach.aside = SITES[i].road.to_uppercase();
                vec![Row::new("AT THE POI", Do::Test(Action::AtUpgrade(i))), approach]
            }
            Visit => self.catalog.visit.clone(),
            Watch => self.catalog.watch.clone(),
            Kolikko => vec![
                Row::new("PLACE COIN IN FRONT", Do::Test(Action::BringCoin)),
                Row::new("ADD 100 KOLIKKO", Do::Test(Action::Credit)),
                Row::new("SPEND 1 KOLIKKO", Do::Test(Action::Spend)),
                Row::new("EMPTY WALLET", Do::Test(Action::EmptyWallet)),
            ],
            Scenes => vec![
                command("JETTY JUMP - SHORT RUN", "leap 13"),
                command("JETTY JUMP - LONG RUN", "leap 40"),
                command("OVERTURNED ROVER", "topple"),
                command("TRAILER RIDE WITH GRETA", "outing Greta"),
                command("REPAIR A WALL FOR ORLA", "board Orla"),
                command("FOLLOW THE OTTERS", "cinema otters"),
            ],
            Rover => vec![
                command("STANDARD ROVER", "outfit"),
                command("BUSH WHEELS AND RALLY POWERTRAIN", "outfit BushWheel RallyMotor"),
                command("FIT LEFT WING", "fit wing-a left"),
                command("FIT RIGHT WING", "fit wing-b right"),
                command("FIT LEFT JET", "fit jet-a left"),
                command("FIT RIGHT JET", "fit jet-b right"),
                command("FIT LEFT SPRING LEG", "fit leg-a left"),
                command("FIT RIGHT SPRING LEG", "fit leg-b right"),
                command("FIT TAIL SPRING LEG", "fit leg-c tail"),
                command("HITCH TRAILER", "trailer"),
                command("BRING A FOOTBALL", "bring saltgrass-ball"),
                command("BRING A LADDER FRAME", "bring ladder-frame"),
            ],
            Weather => vec![
                hour("NEXT 06:00", 6), hour("NEXT 12:00", 12),
                hour("NEXT 18:00", 18), hour("NEXT MIDNIGHT", 0),
                command("HOLD FAIR WEATHER", "weather fair"),
                command("HOLD RAIN", "weather rain"),
                command("RELEASE WEATHER", "weather auto"),
                command("NEXT GALE", "weather gale"),
                command("MORNING AFTER GALE", "weather wrack"),
            ],
        }
    }
}

fn apply(play: &mut Play, action: Action) -> Result<(), String> {
    let game = &mut play.game;
    match action {
        Action::Park(i) => {
            let to = game.world.places[i].pos;
            let pair = game.world.roads.iter().filter(|r| r.takes_wheels())
                .flat_map(|r| r.pts.windows(2))
                .min_by(|a, b| a[0].xz().distance_squared(to).total_cmp(&b[0].xz().distance_squared(to)))
                .ok_or("NO ROAD")?;
            game.place_rover(pair[0].xz(), heading_to((pair[1] - pair[0]).xz()));
        }
        Action::AtUpgrade(i) | Action::ApproachUpgrade(i) => {
            let site = &SITES[i];
            let (at, toward) = if matches!(action, Action::AtUpgrade(_)) {
                site.at_pickup()
            } else {
                site.on_road(&game.world).ok_or("APPROACH ROAD UNAVAILABLE")?
            };
            game.place_rover(at, heading_to(toward - at));
        }
        Action::BringCoin => {
            // Reuse the same rendered coin even after it has been collected.
            let i = tango_core::island::tagged(&game.items, "kolikko-a").ok_or("NO COIN")?;
            game.items[i].carried = false;
            crate::harness::command(play, "bring kolikko-a")?;
        }
        Action::Credit => {
            return game.wallet.credit(100).then_some(()).ok_or_else(|| "WALLET FULL".into());
        }
        Action::Spend => {
            return game.wallet.try_spend(1).then_some(()).ok_or_else(|| "NOT ENOUGH KOLIKKO".into());
        }
        Action::EmptyWallet => {
            game.wallet = Default::default();
            game.pickup_seconds = 0.0;
            return Ok(());
        }
        Action::Hour(hour) => {
            let time = game.clock.div_euclid(86_400.) * 86_400. + f64::from(hour) * 3600.;
            game.clock = if time <= game.clock { time + 86_400. } else { time };
            game.look_up();
            game.gather();
            return Ok(());
        }
        Action::Command(text) => {
            crate::harness::command(play, &text)?;
            if text.starts_with("cinema ") || text.starts_with("weather ") { return Ok(()); }
        }
        Action::Restore => unreachable!(),
    }
    crate::harness::command(play, "cam chase")?;
    play.chase = tango_core::chase::Chase::behind(&play.game.rover);
    play.after = None;
    play.glance = 0.;
    Ok(())
}

pub(super) fn run(play: &mut Play, rig: &mut Rig, action: Action) {
    if action == Action::Restore {
        let Original { game, session, title } = *play.menu.original.take().unwrap();
        let (mut restored, camera) = session.load(game.resume_on(&play.game), play.fixed_dt.is_some());
        restored.menu = std::mem::take(&mut play.menu);
        restored.menu.title = title;
        restored.menu.unfold();
        restored.menu.say("ISLAND RESTORED");
        *play = restored;
        *rig = camera;
        return;
    }
    let checkpoint = play.menu.original.is_none().then(|| Box::new(Original {
        game: play.game.fork(),
        session: Session::capture(play, rig),
        title: play.menu.title,
    }));
    match apply(play, action) {
        Ok(()) => {
            if checkpoint.is_some() { play.menu.original = checkpoint; }
            begin(play, None);
        }
        Err(why) => {
            if let Some(original) = checkpoint {
                play.game = original.game.resume_on(&play.game);
            }
            play.menu.note = why.to_uppercase().chars().take(super::glass::LETTERS).collect();
        }
    }
}
