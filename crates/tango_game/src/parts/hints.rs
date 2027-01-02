// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Which button does what, at the foot of the picture, when there is something for it to do: picking
//! up what is in reach, getting back on four wheels, putting the trailer on. Only what is there just
//! then, by the keys or buttons as the player has them. The menu can turn them off.
//!
//! In Cinema Tango it is what the viewer can do, for as long as they are watching.

#[path = "hints/flight.rs"]
mod flight;
#[path = "hints/fitting.rs"]
mod fitting;
use fitting::Plan;
pub(crate) use fitting::effect;
use crate::binds::Act;
use crate::chomp;
use crate::overlay::{AMBER, DARK, HINTS, Lens, PAPER, Sheet};
use crate::speech::{ROOM, width, write};
use crate::{CamMode, Play, Stage};
use bevy::prelude::*;
use tango_core::cargo::ItemKind;
use tango_core::chompy::Balk;
use tango_core::rover::parts::fitted;

/// How far a new rover goes before its driver is taken to know how, m.
const LEARNING: f32 = 25.0;
/// Seconds of getting nowhere.
const STUCK: f32 = 2.5;
/// How long the map is mentioned for after something has been written down, s, or a reach that fell short.
const MENTIONED: f32 = 9.0;
/// One has to be gone for this long before it is taken down, s, and a new one there for so long.
const LAG: f32 = 0.35;
const SETTLES: f32 = 0.12;
/// Dots: round a key, between a key and what it does, and from one to the next.
const CAP: usize = 3;
const NEXT: usize = 4;
const APART: usize = 11;
const IN: usize = 7;
const TALL: usize = 21;
/// From one row of them to the next, where there is more than one.
const ROW: usize = 15;

#[derive(Clone, PartialEq, Debug)]
pub struct Hint {
    pub key: String,
    pub does: String,
}

/// What can be done from the director's chair. It keeps out of the way of the card that looking closer
/// brings up, which can be as tall as the picture, and of the almanac, which has the same place.
fn watching(play: &Play) -> Vec<Hint> {
    let busy = play.menu_up() || play.chart.open || play.workshop.is_some();
    if play.menu.no_hints || busy || play.look.on.is_some() || play.hurry.shows > 0.0 {
        return Vec::new();
    }
    let has = |act| play.menu.binds.has(act, play.by_pad);
    let hint = |key: String, does: &str| Hint { key, does: does.into() };
    let mut all = Vec::new();
    match (has(Act::Last), has(Act::Next)) {
        (true, true) => all.push(hint(format!("{} {}", play.key(Act::Last), play.key(Act::Next)), "Change subject")),
        (true, false) => all.push(hint(play.key(Act::Last), "Previous subject")),
        (false, true) => all.push(hint(play.key(Act::Next), "Next subject")),
        (false, false) => {}
    }
    if has(Act::Any) {
        all.push(hint(play.key(Act::Any), "Let the director choose"));
    }
    if has(Act::Study) {
        all.push(hint(format!("HOLD {}", play.key(Act::Study)), "Look closer"));
    }
    if has(Act::Watch) {
        all.push(hint(play.key(Act::Watch), "Back to rover"));
    }
    all
}

/// What is worth saying just now. `noted` if something has just been written in the notebook.
pub fn wanted(play: &Play, noted: bool) -> Vec<Hint> {
    if play.cam == CamMode::Cinema {
        return watching(play);
    }
    if play.menu.no_hints || !play.at_the_wheel() || play.hurry.asked() {
        return Vec::new();
    }
    let game = &play.game;
    let key = |act| play.key(act);
    let hint = |key: String, does: &str| Hint { key, does: does.into() };
    if matches!(game.arm.chompy.task, tango_core::chompy::Task::Swing(_)) {
        return vec![hint(key(Act::Chompy), "aim up or down - release on green")];
    }
    let chompy = || {
        chomp::would(play).into_iter().map(|(hold, does)| Hint { key: if hold { format!("HOLD {}", key(Act::Chompy)) } else { key(Act::Chompy) }, does }).collect::<Vec<_>>()
    };
    let home = || hint(format!("HOLD {}", key(Act::Tow)), "tow home");
    let r = &game.rover;
    if r.toppled() {
        let mut all = chompy();
        all.push(home());
        return all;
    }
    if game.bogged > STUCK {
        return vec![hint(format!("HOLD {}", key(Act::Chompy)), "haul yourself along"), home()];
    }
    if let Some((who, to)) = game.berry_ride() {
        let p = &game.people[who];
        let ride = p.lift().unwrap();
        if !ride.seated() {
            return vec![hint(key(Act::Handbrake), &format!("hold still for {}", p.name))];
        }
        let distance = to.distance(r.pos.xz());
        if distance < ride.drop_off_distance() {
            return vec![hint(key(Act::Handbrake), "stop here for salmonberries")];
        }
        return vec![hint(key(Act::Chart), &format!("orange X - salmonberries  {:.0} m", (distance / 5.0).round() * 5.0))];
    }
    if play.chomp.approaching_berries && play.chomp.cluster.is_none() && chompy().is_empty() && game.picking_basket().is_some() {
        return vec![hint(key(Act::Ahead), "nose up to the salmonberries")];
    }
    // After the last pour the basket itself can be the closest target,
    // especially when the last visible cluster has just disappeared.
    let looking_at_load = play.chomp.item.is_some_and(|(i, _)|
        game.items[i].kind == ItemKind::Basket && game.on_rover(i));
    if (play.chomp.cluster.is_some() || looking_at_load) && game.picking_basket().is_none() {
        let mut actions = chompy();
        let basket = game.berries.baskets.iter().find(|b| game.on_rover(b.item));
        if let Some(b) = basket {
            let kg = tango_core::berries::inside(&game.items[b.item]);
            actions.insert(0, hint(key(Act::Chart), &format!("{kg:.1} kg - park by a front door to share")));
        } else if !r.spec.has_bed() {
            actions.insert(0, hint(key(Act::Chart), "find a bed for the berry basket"));
        } else if let Some(action) = actions.first_mut().filter(|_| play.chomp.item.is_some_and(|(i, _)| game.on_rover(i))) {
            action.does.push_str(" to clear the bed for berries");
        }
        return actions;
    }
    let crab = || hint(format!("HOLD {}", key(Act::Jets)), "crab walk - steer and drive");
    let legs = r.spec.bolts().any(|(_, k)| k == ItemKind::SpringLeg);
    let leap = || {
        let paired = r.spec.bolted[..2] == [Some(ItemKind::SpringLeg); 2] && r.spec.bolted[2] != Some(ItemKind::SpringLeg);
        hint(format!("HOLD {}", key(Act::Legs)), if paired { "release to leap, again on BOUNCE" } else { "release to leap" })
    };
    if game.at_workshop() {
        let mut actions = chompy();
        actions.insert(0, hint(key(Act::Hitch), "rover workshop"));
        if r.spec.can_crab() { actions.push(crab()); }
        if legs { actions.push(leap()); }
        return actions;
    }
    if game.picker_nearby().is_some() && game.rover.spec.has_bed() {
        if let Some(who) = game.can_take_picker() {
            return vec![hint(key(Act::Hitch), &format!("take {} to the salmonberries", game.people[who].name))];
        }
        if !game.parked() && !game.trailer.as_ref().is_some_and(|t| t.hitched) && chompy().is_empty() {
            return vec![hint(key(Act::Handbrake), "stop beside the picker to offer a lift")];
        }
    }
    if game.approaching_workshop() && chomp::would(play).is_empty() {
        return vec![hint(key(Act::Handbrake), "stop by the bench to fit parts")];
    }
    if noted && chomp::would(play).is_empty() {
        return vec![hint(key(Act::Chart), "map and notebook")];
    }
    // Just now reached for, and too far off.
    let tried = game.arm.chompy.balked && game.arm.chompy.since < MENTIONED;
    if let (true, Some((i, Some(Balk::Far)))) = (tried, play.chomp.item) {
        return vec![hint(format!("{} {}", key(Act::Ahead), key(Act::Back)), &format!("get closer to the {}", game.items[i].kind.name().to_lowercase()))];
    }
    let mut all = chompy();
    if let Some(i) = chomp::selectable(play) {
        let multiple = game.items[i].kind.has_a_choice();
        let label = match (multiple, play.chomp.slot) {
            (true, Some(_)) => Some("next mount"),
            (true, None) => Some("choose mount"),
            (false, None) => Some("swap back"),
            (false, Some(_)) => None,
        };
        if let Some(label) = label {
            let tap = play.chomp.slot.is_some() || play.chomp.spot.is_some();
            all.insert(usize::from(tap).min(all.len()), hint(key(Act::Handbrake), label));
        }
    }
    if game.roadside_builds() && (play.controls.handbrake || game.nearby_parts().any(|i| game.on_rover(i))) {
        all.push(hint(key(Act::Hitch), "roadside builds"));
    }
    if r.spec.can_crab() && all.is_empty() && (r.vel.length() < 0.5 || play.controls.jets) {
        return if legs { vec![crab(), leap()] } else { vec![crab()] };
    }
    if r.odometer < LEARNING && r.heat() == 0. && !legs && !r.paired_wings() && all.is_empty() && game.arm.held.is_none() {
        let (steer, look) = if play.by_pad { ("L STICK".into(), "R STICK") } else { (format!("{} {}", key(Act::Left), key(Act::Right)), "MOUSE") };
        return vec![hint(format!("{} {}", key(Act::Ahead), key(Act::Back)), "drive"), hint(steer, "steer"), hint(look.into(), "look round")];
    }
    if game.trailer.as_ref().is_some_and(|t| t.could_hitch(r)) {
        all.push(hint(key(Act::Hitch), "hitch the trailer"));
    }
    let on = |part| fitted(&game.items).any(|(_, _, kind)| kind == part);
    if all.is_empty() && r.spread == 0.0 && r.heat() == 0.0 && r.vel.length() < 0.5 {
        let jets = on(ItemKind::PulseJet);
        if r.paired_wings() {
            let mut action = if jets {
                format!("wings - add {} for jet", key(Act::Ahead))
            } else { "spread wings at speed".to_owned() };
            let wind = game.sky.wind;
            if wind.length() >= 2. {
                let from = (-wind.x).atan2(wind.y);
                let sector = ((from / std::f32::consts::FRAC_PI_4).round() as i32).rem_euclid(8);
                let compass = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"][sector as usize];
                action.push_str(&format!(" - wind from {compass}"));
            }
            all.push(hint(format!("HOLD {}", key(Act::Jets)), &action));
        } else if jets {
            all.push(hint(format!("HOLD {}", key(Act::Jets)), "light the pulsejets"));
        } else if on(ItemKind::GullWing) {
            all.push(hint(format!("HOLD {}", key(Act::Jets)), "lift one side - fit a pair to glide"));
        }
        if legs {
            all.push(leap());
            if !r.paired_wings() && r.spec.pull > 0.0 && r.spec.tyres().next().is_some() {
                all.push(hint(format!("{} {}", key(Act::Ahead), key(Act::Back)), "tap in air - nose up / down"));
            }
        }
    }
    all
}

/// How far across one goes, with the gap after it.
fn one(h: &Hint) -> usize {
    width(&h.key) + CAP * 2 + NEXT + width(&h.does) + APART
}

/// A row of them, from `x` on and with the tops of the keys at `y`.
fn caps(sheet: &mut Sheet, row: &[Hint], mut x: usize, y: usize) {
    for h in row {
        let cap = width(&h.key) + CAP * 2;
        sheet.fill(x..x + cap, y..y + TALL - 10, AMBER);
        write(sheet, &h.key, x + CAP, y + 2, DARK);
        write(sheet, &h.does, x + cap + NEXT, y + 2, PAPER);
        x += one(h);
    }
}

/// All of them, in rows narrower than `room`.
fn broken(all: &[Hint], room: usize) -> Vec<&[Hint]> {
    let mut rows = Vec::new();
    let (mut from, mut wide) = (0, IN * 2 - APART);
    for (k, h) in all.iter().enumerate() {
        if k > from && wide + one(h) >= room {
            rows.push(&all[from..k]);
            (from, wide) = (k, IN * 2 - APART);
        }
        wide += one(h);
    }
    rows.push(&all[from..]);
    rows
}

/// In as few rows as there is room for, and those as even as they go, so that it covers
/// less of the picture.
fn rows(all: &[Hint]) -> Vec<&[Hint]> {
    let room = ROOM.x as usize;
    let least = broken(all, room).len();
    let widest = all.iter().map(one).max().unwrap_or(0) + IN * 2 - APART;
    (widest + 1..room).map(|room| broken(all, room)).find(|rows| rows.len() == least).unwrap_or_else(|| broken(all, room))
}

/// Every one of them, with each row in the middle.
fn draw_all(all: &[Hint]) -> Sheet {
    let rows = rows(all);
    let long = |row: &[Hint]| row.iter().map(one).sum::<usize>().saturating_sub(APART);
    let wide = rows.iter().map(|row| long(row)).max().unwrap_or(0) + IN * 2;
    let mut sheet = Sheet::new(wide, TALL + ROW * (rows.len() - 1));
    for (k, row) in rows.iter().enumerate() {
        caps(&mut sheet, row, (wide - long(row)) / 2, 5 + k * ROW);
    }
    sheet
}

/// The first of them, and as many more as there is room for.
fn draw(all: &[Hint], plan: Option<&Plan>) -> Sheet {
    let lines = plan.map(Plan::lines).unwrap_or_default();
    let x = if plan.is_some() { 52 } else { IN };
    let wide = |n: usize| all[..n].iter().map(one).sum::<usize>() - APART + x + IN;
    let count = if plan.is_some() { all.len().min(2) } else { all.len() };
    let fit = (2..=count).rev().find(|&n| wide(n) < ROOM.x as usize).unwrap_or(1);
    // Keep the diagram still as the wording changes between mounts.
    let mut sheet = if plan.is_some() {
        Sheet::new(wide(fit).max(370).max(x + IN + width(&lines[0]).max(width(&lines[1]))), 47)
    } else {
        Sheet::new(wide(fit), TALL)
    };
    if let Some(plan) = plan {
        plan.diagram(&mut sheet);
        write(&mut sheet, &lines[0], x, 19, AMBER);
        write(&mut sheet, &lines[1], x, 31, PAPER);
    }
    caps(&mut sheet, &all[..fit], x, 5);
    sheet
}

#[derive(Component)]
struct Strip;

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, show.in_set(Stage::Surroundings));
}

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let sheer = StandardMaterial { unlit: true, alpha_mode: AlphaMode::Blend, ..default() };
    commands.spawn((Strip, HINTS, Mesh3d(meshes.add(Rectangle::new(1.0, 1.0))), MeshMaterial3d(materials.add(sheer)), Transform::default()));
}

#[derive(Default)]
struct Up {
    flight: Option<flight::Instrument>,
    sample_in: f32,
    shown: Vec<Hint>,
    /// Those are for watching by, and go the moment that is over.
    cinema: bool,
    plan: Option<Plan>,
    size: Vec2,
    /// Seconds since what is up stopped being what is wanted.
    off: f32,
    /// How many things were in the notebook, and how long there is left to mention it.
    notes: Option<usize>,
    mention: f32,
}

fn show(
    play: Res<Play>,
    lens: Single<(&Camera, &mut Lens)>,
    strip: Single<(&mut Transform, &MeshMaterial3d<StandardMaterial>), With<Strip>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut up: Local<Up>,
) {
    let (lens, mut overlay) = lens.into_inner();
    let dt = if play.waiting { 0.0 } else { play.fixed_dt.unwrap_or(play.frame_dt) };
    let notes = play.game.talk.notes.iter().filter(|n| n.done.is_none()).count();
    if up.notes.is_some_and(|was| notes > was) {
        up.mention = MENTIONED;
    }
    up.notes = Some(notes);
    if play.chart.open {
        up.mention = 0.0;
    }
    // Once they have finished talking.
    let quiet = play.game.talk.now.is_none();
    if quiet && play.at_the_wheel() {
        up.mention = (up.mention - dt).max(0.0);
    }
    let winding = play.at_the_wheel() && play.game.rover.coiled() > 0.;
    let pickup = play.game.pickup_seconds > 0.0 && play.at_the_wheel();
    let now = if pickup {
        vec![Hint { key: "+1".into(), does: "Kolikko".into() }]
    } else if winding { Vec::new() } else { wanted(&play, quiet && up.mention > 0.0) };
    let plan = if pickup || now.is_empty() || !quiet { None } else { Plan::offered(&play) };
    let cinema = play.cam == CamMode::Cinema;
    let mut redraw = None;
    if play.workshop.is_some() {
        // It has a glass of its own.
        *up = Up { notes: up.notes, ..default() };
    } else if now.is_empty() && quiet && flight::Instrument::visible(&play) {
        up.sample_in -= dt;
        if winding || matches!(up.flight, None | Some(flight::Instrument::Spring { .. })) || up.sample_in <= 0. {
            let flight = flight::Instrument::reading(&play);
            if up.flight.as_ref() != Some(&flight) {
                redraw = Some(flight.draw());
                up.flight = Some(flight);
            }
            up.sample_in = if play.game.rover.alight() > 0. { 0.05 } else { 0.12 };
        }
        up.shown.clear();
        up.cinema = false;
        up.plan = None;
        up.off = 0.;
    } else if now == up.shown && plan == up.plan {
        up.flight = None;
        up.off = 0.0;
    } else {
        up.off += dt;
        let gone = !play.at_the_wheel() || play.menu.no_hints || up.cinema;
        if gone || plan.is_some() || up.plan.is_some() || up.off > if now.is_empty() { LAG } else { SETTLES } {
            if !now.is_empty() {
                redraw = Some(if cinema { draw_all(&now) } else { draw(&now, plan.as_ref()) });
            }
            up.cinema = cinema && !now.is_empty();
            up.flight = None;
            (up.shown, up.plan, up.off) = (now, plan, 0.0);
        }
    }
    if let Some(sheet) = redraw {
        up.size = Vec2::new(sheet.wide as f32, sheet.tall as f32);
        if let Some(material) = materials.get_mut(&strip.1.0) {
            material.base_color_texture = Some(images.add(sheet.image()));
        }
    }
    let on = up.flight.is_some() || !up.shown.is_empty();
    if overlay.hinting != on {
        overlay.hinting = on;
    }
    let (Some(glass), Some(logical)) = (lens.physical_target_size(), lens.logical_target_size()) else { return };
    let (glass, pixel) = (glass.as_vec2(), logical.x / glass.x as f32);
    let size = up.size * (glass / ROOM).min_element().floor().max(1.0);
    let corner = Vec2::new(((glass.x - size.x) * 0.5).floor(), glass.y - size.y - 9.0 * size.y / up.size.y.max(1.0));
    let middle = (corner + size * 0.5) * pixel;
    let (mut at, _) = strip.into_inner();
    at.set_if_neq(Transform::from_xyz(middle.x - logical.x * 0.5, logical.y * 0.5 - middle.y, 2.0).with_scale((size * pixel).extend(1.0)));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(play: &Play) -> Vec<String> {
        wanted(play, false).into_iter().map(|h| format!("{}: {}", h.key, h.does)).collect()
    }

    #[test]
    fn they_say_what_can_be_done_here_and_go_when_they_are_not_wanted() {
        let mut play = Play::fresh();
        assert!(said(&play)[0].ends_with("drive") && said(&play).len() == 3, "{:?}", said(&play));
        play.game.rover.odometer = 500.0;
        // Something lying just ahead of the claw.
        let i = play.game.item_of(ItemKind::Plank).unwrap();
        let r = &play.game.rover;
        let by = r.pos + r.forward() * 0.85 + r.rot * Vec3::X * 0.35;
        let laid = tango_core::cargo::Item::on_ground(ItemKind::Plank, &play.game.world, by.x, by.z, 0.0);
        play.game.items[i].stand(laid.pos, laid.rot);
        let eye = r.pos + Vec3::Y - r.forward();
        play.view = (eye, (laid.pos - eye).normalize());
        chomp::look(&mut play);
        assert_eq!(said(&play), ["CLICK: pick up the board"]);
        // Out of reach it says nothing, until it has been tried.
        play.chomp.item = Some((i, Some(Balk::Far)));
        assert!(said(&play).is_empty());
        play.game.arm.chompy.balked = true;
        assert_eq!(said(&play), ["W S: get closer to the board"]);
        play.game.arm.chompy.balked = false;
        chomp::look(&mut play);
        play.by_pad = true;
        assert_eq!(said(&play), ["X: pick up the board"]);
        play.menu.no_hints = true;
        assert!(said(&play).is_empty());
        play.menu.no_hints = false;
        play.chart.open = true;
        assert!(said(&play).is_empty(), "the map has its own");
    }

    #[test]
    fn jump_advice_is_there_before_takeoff() {
        let mut play = Play::fresh();
        play.game.outfit(&[ItemKind::SpringLeg; 2]);
        let tips = wanted(&play, false);
        assert!(tips.iter().any(|h| h.does.contains("nose up")), "{tips:?}");
        assert!(draw(&tips, None).wide > draw(&tips[..1], None).wide);
        play.game.rover.vel = Vec3::Z;
        assert!(!said(&play).iter().any(|s| s.contains("nose up")));
    }

    #[test]
    fn launch_instruments_follow_the_legs_and_wings() {
        use flight::Instrument;
        use tango_core::cargo::ItemKind::*;
        let mut play = Play::fresh();
        play.game.outfit(&[SpringLeg, SpringLeg, GullWing, GullWing, PulseJet]);
        let hints = said(&play);
        assert!(hints.iter().any(|h| h.starts_with("HOLD E:")), "{hints:?}");
        assert!(!Instrument::visible(&play));
        let charge = tango_core::rover::Controls { legs: true, jets: true, ..Default::default() };
        for _ in 0..45 { play.game.tick(&charge, 1./60.); }
        assert!(Instrument::visible(&play));
        let full = Instrument::reading(&play);
        assert!(matches!(full, Instrument::Spring { charge: 24, .. }));
        assert!(full.draw().dots.contains(&[120, 239, 203, 255]));
        play.game.tick(&tango_core::rover::Controls { legs: false, ..charge }, 1./60.);
        assert!(matches!(Instrument::reading(&play), Instrument::Air(_)));
        play.menu.no_hints = true;
        assert!(!Instrument::visible(&play));
    }

    #[test]
    fn spring_gauge_marks_the_release_window_before_touchdown() {
        use flight::Instrument;
        use tango_core::{game::Game, rover::Controls, world::{Surface, World}};
        let mut game = Game::in_world(World::bench(Surface::Grass, 0., 0.).into(), Vec2::splat(1000.), 0.);
        game.outfit(&[ItemKind::SpringLeg; 2]);
        let mut play = Play::new(game, true);
        let mut cue = 0;
        for frame in 0..175 {
            let legs = (60..110).contains(&frame) || frame >= 120;
            play.game.tick(&Controls { legs, ..Default::default() }, 1./60.);
            if !Instrument::visible(&play) { continue; }
            let gauge = Instrument::reading(&play);
            if matches!(gauge, Instrument::Spring { bounce: true, .. }) {
                assert!(play.game.rover.vel.y < 0. && play.game.rover.grounded_wheels() == 0);
                assert!(gauge.draw().dots.contains(&[18, 35, 39, 255]));
                cue += 1;
            }
        }
        assert!(cue >= 14, "{cue} frames to react");
    }

    #[test]
    fn there_is_room_for_them() {
        let all = |n| vec![Hint { key: "HOLD RIGHT CLICK".into(), does: "set down the wind-up motor".into() }; n];
        assert!((draw(&all(1), None).wide as f32) < ROOM.x);
        assert_eq!(draw(&all(3), None).wide, draw(&all(1), None).wide, "off the edge of the picture");
        let drive = ["drive", "steer", "look round"].map(|does| Hint { key: "L STICK".into(), does: does.into() });
        assert!(draw(&drive, None).wide > draw(&drive[..2], None).wide, "room for all three");
    }

    /// A new island with somebody watching it, and these lines in the kept file of keys.
    fn cinema(changed: &str) -> Play {
        let mut play = Play::fresh();
        play.menu.binds = crate::binds::Binds::read(changed);
        play.toggle_cinema();
        play
    }

    #[test]
    fn the_viewer_is_told_what_the_keys_do() {
        use crate::pad::Family;
        let mut play = cinema("");
        assert_eq!(said(&play), ["A D: Change subject", "W: Let the director choose", "HOLD RIGHT CLICK: Look closer", "N: Back to rover"]);
        play.by_pad = true;
        assert_eq!(said(&play), ["LB RB: Change subject", "A: Let the director choose", "HOLD B: Look closer", "Y: Back to rover"]);
        play.menu.family = Family::Sony;
        assert_eq!(said(&play), ["L1 R1: Change subject", "CROSS: Let the director choose", "HOLD CIRCLE: Look closer", "TRIANGLE: Back to rover"]);
        let play = cinema("Any keys G -\nWatch keys BACKSPACE -\nStudy keys K -");
        assert_eq!(said(&play), ["A D: Change subject", "G: Let the director choose", "HOLD K: Look closer", "BACKSPACE: Back to rover"]);
    }

    #[test]
    fn what_no_key_does_is_left_out() {
        assert_eq!(said(&cinema("Last keys - -"))[0], "D: Next subject");
        assert_eq!(said(&cinema("Next keys - -"))[0], "A: Previous subject");
        for (off, gone) in [("Last keys - -\nNext keys - -", "subject"), ("Any keys - -", "director"), ("Study keys - -", "closer"), ("Watch keys - -", "rover")] {
            let mut play = cinema(off);
            let all = said(&play);
            assert!(all.len() == 3 && !all.iter().any(|s| s.contains(gone) || s.contains("NOTHING")), "{all:?}");
            play.by_pad = true;
            assert_eq!(said(&play).len(), 4, "the controller still has it");
        }
    }

    #[test]
    fn the_viewers_keys_make_way_for_everything_else() {
        let mut play = cinema("");
        let mut hides = |on: fn(&mut Play), off: fn(&mut Play)| {
            on(&mut play);
            assert!(said(&play).is_empty(), "{:?}", said(&play));
            off(&mut play);
            assert_eq!(said(&play).len(), 4);
        };
        hides(|p| p.chart.open = true, |p| p.chart.open = false);
        hides(|p| p.paused = true, |p| p.paused = false);
        hides(|p| p.menu.title = true, |p| p.menu.title = false);
        hides(|p| p.menu.no_hints = true, |p| p.menu.no_hints = false);
        hides(|p| p.look.on = Some(crate::look::Seen::Rover), |p| p.look.on = None);
        hides(|p| p.hurry.shows = 1.0, |p| p.hurry.shows = 0.0);
    }

    #[test]
    fn the_viewers_keys_all_fit() {
        for changed in ["", "Last keys NUMMINUS -\nNext keys BACKSPACE -", "Last keys BACKSLASH -\nNext keys SEMICOLON -\nAny keys BACKSPACE -\nStudy keys RBRACKET -\nWatch keys LBRACKET -"] {
            let all = wanted(&cinema(changed), false);
            let (rows, sheet) = (rows(&all), draw_all(&all));
            assert_eq!(rows.concat(), all, "none is dropped");
            assert!(sheet.wide < ROOM.x as usize && sheet.tall <= TALL + ROW, "{} by {}", sheet.wide, sheet.tall);
        }
        let all = wanted(&cinema(""), false);
        assert_eq!(rows(&all).iter().map(|row| row.len()).collect::<Vec<_>>(), [2, 2], "even rows cover less of the picture");
    }

    #[test]
    fn they_go_the_moment_the_watching_is_over() {
        let mut play = Play::fresh();
        play.game.rover.odometer = 500.0;
        assert!(said(&play).is_empty());
        play.fixed_dt = Some(1.0 / 60.0);
        play.toggle_cinema();
        let mut app = App::new();
        app.init_resource::<Assets<Image>>().init_resource::<Assets<StandardMaterial>>().insert_resource(play).add_systems(Update, show);
        let sheer = app.world_mut().resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial::default());
        app.world_mut().spawn((Strip, Transform::default(), MeshMaterial3d(sheer)));
        let lens = app.world_mut().spawn((Camera::default(), Lens::default())).id();
        let mut up_after = |change: fn(&mut Play)| {
            change(&mut app.world_mut().resource_mut::<Play>());
            app.update();
            app.world().get::<Lens>(lens).unwrap().hinting
        };
        assert!(up_after(|_| {}));
        assert!(!up_after(|p| p.menu.no_hints = true));
        assert!(up_after(|p| p.menu.no_hints = false));
        assert!(!up_after(|p| p.chart.open = true));
        assert!(up_after(|p| p.chart.open = false));
        assert!(!up_after(|p| p.paused = true));
        assert!(up_after(|p| p.paused = false));
        assert!(!up_after(Play::toggle_cinema));
        assert!(up_after(Play::toggle_cinema));
    }
}
