// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The words over the workshop: saved builds along the top, what the hand is at just above the shelf,
//! and how many there are of each part on it. The rest of the picture is left alone.

use super::{From, Spot, To, Workshop};
use crate::binds::{self, Act};
use crate::overlay::{AMBER, DARK, DIM, Ink, PAPER, Sheet, WORKSHOP};
use crate::pad::Btn;
use crate::rover_view::bench::Grip;
use crate::speech::{width, write};
use crate::{Play, Stage};
use bevy::prelude::*;
use std::ops::Range;
use tango_core::game::Game;
use tango_core::rover::parts::fitted;
use tango_core::rover::{Ride, build::Build};

const CORAL: Ink = [255, 128, 94, 255];
const CYAN: Ink = [102, 211, 218, 255];
const EDGE: i32 = 7;
const TALL: i32 = 17;
/// The buttons down the right hand side.
const SIDE: i32 = 92;

pub struct Slip {
    pub x: Range<i32>,
    pub y: Range<i32>,
}

/// Everything that can be pressed, and where it is, in dots.
pub fn slips(w: &Workshop, game: &Game) -> Vec<(Spot, Slip)> {
    let wide = w.lens.dots().x as i32;
    let mut all = Vec::new();
    let (mut x, mut y) = (EDGE, EDGE);
    let mut put = |parts: &[(Spot, i32)], x: &mut i32, y: &mut i32| {
        let whole: i32 = parts.iter().map(|(_, wide)| wide).sum();
        if *x + whole > wide - SIDE - EDGE * 2 && *x > EDGE { (*x, *y) = (EDGE, *y + TALL + 3); }
        for &(spot, part) in parts {
            all.push((spot, Slip { x: *x..*x + part, y: *y..*y + TALL }));
            *x += part;
        }
        *x += 4;
    };
    for (n, build) in game.builds.iter().enumerate() {
        let name = (Spot::Build(n), width(build.nickname()) as i32 + 12);
        if w.roadside {
            put(&[name], &mut x, &mut y);
        } else {
            put(&[name, (Spot::Pack(n), 32), (Spot::Forget(n), 13)], &mut x, &mut y);
        }
    }
    if !game.builds.contains(&game.current_build()) {
        put(&[(Spot::Save, width("Save this build") as i32 + 12)], &mut x, &mut y);
    }
    let side = [Some(Spot::Mirror), Some(Spot::Ride), (!w.history.is_empty()).then_some(Spot::Undo)];
    for (n, spot) in side.into_iter().flatten().enumerate() {
        let y = EDGE + n as i32 * (TALL + 3);
        all.push((spot, Slip { x: wide - EDGE - SIDE..wide - EDGE, y: y..y + TALL }));
    }
    all
}

/// Everything on the glass. It is drawn again when any of it changes.
#[derive(PartialEq, Default)]
struct Words {
    dots: UVec2,
    /// What each says, where it is, and its key. Lit is where the hand is.
    slips: Vec<(Spot, [i32; 4], String, bool)>,
    /// The places along the shelf: what is under each, and whether it is the one.
    cells: Vec<(i32, String, bool)>,
    selected_cell: Option<usize>,
    title: String,
    line: String,
    aside: String,
    warn: bool,
    keys: Vec<(String, &'static str)>,
}

fn ride(ride: Ride) -> &'static str {
    match ride { Ride::Low => "low", Ride::Stock => "stock", Ride::High => "high" }
}

/// What this build changes about the way it stands, worth saying before anything about the part.
fn learned(play: &Play, now: &Build, then: &Build) -> Option<String> {
    let (was, will) = (now.spec(), then.spec());
    if will.can_crab() && !was.can_crab() {
        return Some(format!("Hold {} and steer to drive sideways.", play.key(Act::Jets)));
    }
    if was.can_crab() && !will.can_crab() {
        return Some("This takes away crab steering.".into());
    }
    if will.twin_jets() && !was.twin_jets() {
        return Some(format!("Two jets! Hold {} and steer under power to spin.", play.key(Act::Handbrake)));
    }
    None
}

fn words(play: &Play, w: &Workshop) -> Words {
    let game = &play.game;
    let now = game.current_build();
    let dots = w.lens.dots();
    let key = |act| play.menu.binds.word(act, play.by_pad, play.menu.family);
    let b = binds::in_words(Btn::B.name(play.menu.family));
    let mut it = Words { dots: dots.as_uvec2(), ..default() };
    for (spot, r) in slips(w, game) {
        let says = match spot {
            Spot::Build(n) => game.builds[n].nickname().into(),
            Spot::Pack(_) => "Pack".into(),
            Spot::Forget(n) => if w.doubt == Some(n) { "?".into() } else { "x".into() },
            Spot::Save => "Save this build".into(),
            Spot::Mirror => format!("{}  {}", key(Act::Mirror), if w.mirror { "Both sides" } else { "One side" }),
            Spot::Ride => format!("{}  Ride {}", key(Act::Ride), ride(w.shown.ride)),
            _ => format!("{}  Undo", key(Act::Undo)),
        };
        let here = matches!(spot, Spot::Build(n) if game.builds[n] == now);
        let says = if here { format!("{says}*") } else { says };
        it.slips.push((spot, [r.x.start, r.x.end, r.y.start, r.y.end], says, w.hand.is_none() && w.spot == Some(spot)));
    }
    let (wide, left) = w.lens.cells(w.shelf.len());
    for (n, cell) in w.shelf.iter().enumerate() {
        let under = match (cell.spare, cell.away) {
            (0, Some(_)) => "away".into(),
            (0, None) => "-".into(),
            (n, _) => n.to_string(),
        };
        let lit = match &w.hand {
            Some(h) => h.kind == Some(cell.kind) && h.to.is_none(),
            None => w.spot == Some(Spot::Shelf(n)),
        };
        if lit && w.selected && w.hand.is_none() { it.selected_cell = Some(n); }
        it.cells.push(((left + wide * (n as f32 + 0.5)) as i32, under, lit));
    }

    let mass = |build: &Build| build.spec().mass;
    let clearance = |build: &Build| {
        let spec = build.spec();
        let tyres = spec.wheels.iter().filter(|w| w.tyre.is_some()).count();
        let load: f32 = game.items.iter().enumerate().filter(|(i, _)| game.on_rover(*i)).map(|(_, item)| item.mass).sum();
        let sag = load * tango_core::rover::GRAVITY / (tyres.max(1) as f32 * spec.spring);
        (tyres == spec.wheels.len()).then(|| (spec.ride_height() - spec.body_half.y - sag).max(0.) * 100.)
    };
    it.aside = format!("{:.1} kg", mass(&now));
    if let Some(hand) = &w.hand {
        let then = w.proposed(game);
        if (mass(&then) - mass(&now)).abs() > 0.05 { it.aside = format!("{:.1} to {:.1} kg", mass(&now), mass(&then)); }
        it.title = hand.kind.map_or("Chompy", |k| k.name()).into();
        it.line = match (hand.to, hand.kind) {
            _ if hand.refused.is_some() => hand.refused.clone().unwrap(),
            (Some(To::Socket(s)), _) => match s {
                tango_core::arm::Socket::Left => "Further over to the left.",
                tango_core::arm::Socket::Centre => "The same reach on either side.",
                tango_core::arm::Socket::Right => "Further over to the right.",
            }.into(),
            (Some(To::Mount(slot)), _) if hand.from == From::Mount(slot) => "Back where it was.".into(),
            (Some(To::Mount(slot)), Some(kind)) => learned(play, &now, &then).unwrap_or_else(|| {
                let others: Vec<_> = then.parts.iter().copied().filter(|(s, _)| *s != slot).collect();
                crate::hints::effect(slot, kind, &others).into()
            }),
            (Some(To::Mount(_)), None) => String::new(),
            (Some(To::Rack(_)), _) => "Comes along loose on the bed, to be fitted on the way.".into(),
            (None, _) if w.roadside => "Goes on the rack, if there is room.".into(),
            (None, _) if hand.from == From::Shelf => "Take it to one of the lights on the rover.".into(),
            (None, _) => "Goes on the shelf.".into(),
        };
        it.warn = hand.refused.is_some();
        it.keys = if play.by_pad || w.pointer.is_none() {
            let bed = hand.targets.iter().any(|(to, _)| matches!(to, To::Rack(_)));
            let onto = bed.then(|| (key(Act::Pack), if matches!(hand.to, Some(To::Rack(_))) { "to a mount" } else { "to the bed" }));
            let first = [(go(play), "choose"), (key(Act::Fit), if matches!(hand.to, Some(To::Rack(_))) { "load" } else { "fit" })].into_iter().chain(onto);
            first.chain([(if play.by_pad { b } else { "Esc".into() }, "cancel")]).collect()
        } else {
            vec![("Let go".into(), "on a light to fit"), ("Anywhere else".into(), "to put it away"), ("Right click".into(), "never mind")]
        };
        return it;
    }
    let on = |kind| fitted(&game.items).filter(|(_, _, k)| *k == kind).count();
    match w.spot {
        Some(Spot::Shelf(n)) if n < w.shelf.len() => {
            let cell = &w.shelf[n];
            it.title = cell.kind.name().into();
            it.line = match (cell.spare, cell.away) {
                (0, Some(far)) => format!("Left behind {far:.0} m from here. Pick it up to have it fetched."),
                (0, None) => format!("None to spare. {} on the rover.", on(cell.kind)),
                _ => match now.mounts(cell.kind).next() {
                    Some(slot) => crate::hints::effect(slot, cell.kind, &now.parts).into(),
                    None => "On every mount it goes on already.".into(),
                },
            };
        }
        Some(Spot::On(Grip::Part(slot))) => if let Some(kind) = now.at(slot) {
            it.title = kind.name().into();
            let others: Vec<_> = now.parts.iter().copied().filter(|(s, _)| *s != slot).collect();
            it.line = crate::hints::effect(slot, kind, &others).into();
        },
        Some(Spot::On(Grip::Load(i))) => {
            it.title = game.items[i].kind.name().into();
            it.line = "A spare for the road. Fit it, or put it on the shelf.".into();
        }
        Some(Spot::On(Grip::Chompy)) => {
            it.title = "Chompy".into();
            it.line = "Stands on any of three sockets. Move him nearer the work.".into();
        }
        Some(Spot::Build(n) | Spot::Pack(n) | Spot::Forget(n)) if n < game.builds.len() => {
            let build = &game.builds[n];
            it.title = build.nickname().into();
            if (mass(build) - mass(&now)).abs() > 0.05 { it.aside = format!("{:.1} to {:.1} kg", mass(&now), mass(build)); }
            (it.line, it.warn) = match w.spot {
                Some(Spot::Forget(_)) if w.doubt == Some(n) => ("Again to forget it. No parts are lost.".into(), true),
                Some(Spot::Forget(_)) => ("Forget this build. No parts are lost.".into(), false),
                Some(Spot::Pack(_)) => ("Load the parts it needs on the bed, to change over on the road.".into(), false),
                _ => match game.build_order(build, None) {
                    Err(why) => (why, true),
                    Ok(plan) if plan.order.is_empty() && game.set_up_as(build) => ("This is how it stands.".into(), false),
                    Ok(_) => ("All the parts are here. Press to put it together.".into(), false),
                },
            };
        }
        Some(Spot::Save) => {
            it.title = now.nickname().into();
            it.line = "Keep this setup to come back to, here or on the road.".into();
        }
        Some(Spot::Mirror) => {
            it.title = if w.mirror { "Both sides" } else { "One side" }.into();
            it.line = if w.mirror { "Pairs go on, move and come off together." } else { "One part at a time. Lopsided is allowed." }.into();
        }
        Some(Spot::Ride) => {
            it.title = format!("Ride {}", ride(now.ride));
            it.line = match now.ride {
                Ride::Low => "Leans less in bends. A heavy load can scrape the belly.",
                Ride::Stock => "For everyday loads.",
                Ride::High => "Clears ruts and rocks. Take bends gently with a load.",
            }.into();
            if let Some(gap) = clearance(&now) { it.aside = format!("{gap:.0} cm under the belly"); }
        }
        _ => {
            it.title = now.nickname().into();
            it.line = if w.pointer.is_some() { "Drag a part onto the rover, or off it." } else { "Pick a part." }.into();
        }
    }
    if !w.message.is_empty() { it.line = w.message.clone(); }
    it.keys = if play.by_pad || w.pointer.is_none() {
        let mut keys = Vec::new();
        if !w.selected { keys.push((go(play), "browse")); }
        let action = match w.spot {
            Some(Spot::Shelf(_) | Spot::On(_)) if w.selected || !play.by_pad => "move",
            Some(Spot::Shelf(_) | Spot::On(_)) => "select",
            _ => "choose",
        };
        keys.push((key(Act::Fit), action));
        if matches!(w.spot, Some(Spot::On(Grip::Part(_) | Grip::Load(_)))) { keys.push((key(Act::Stow), "stash")); }
        if matches!(w.spot, Some(Spot::Build(_))) && !w.roadside { keys.extend([(key(Act::Pack), "pack"), (key(Act::Stow), "forget")]); }
        keys.push((key(Act::SwitchSide), if matches!(w.spot, Some(Spot::On(_))) { "storage" } else { "rover" }));
        if play.by_pad {
            keys.push(("Right stick".into(), "orbit"));
        } else {
            keys.push((format!("{} {}", key(Act::TurnLeft), key(Act::TurnRight)), "turn"));
        }
        keys.push((if play.by_pad { b } else { "Esc".into() }, if w.selected { "deselect" } else { "drive off" }));
        keys
    } else {
        vec![("Click".into(), "select"), ("Drag".into(), "move"), ("Drag the floor".into(), "orbit"), ("Wheel".into(), "zoom"),
             ("Esc".into(), if w.selected { "deselect" } else { "drive off" })]
    };
    it
}

fn go(play: &Play) -> String {
    if play.by_pad { return "Stick/D-pad".into(); }
    let keys = [Act::Ahead, Act::Left, Act::Back, Act::Right].map(|act| play.menu.binds.word(act, false, play.menu.family));
    keys.join(if keys.iter().all(|k| k.len() == 1) { "" } else { " " })
}

fn draw(it: &Words) -> Sheet {
    let (wide, tall) = (it.dots.x as usize, it.dots.y as usize);
    let mut sheet = Sheet::clear(wide, tall);
    for (spot, [x0, x1, y0, y1], says, lit) in &it.slips {
        let (x, y) = (*x0 as usize..*x1 as usize, *y0 as usize..*y1 as usize);
        let ink = match spot { Spot::Forget(_) => CORAL, Spot::Pack(_) => CYAN, _ => AMBER };
        if *lit { sheet.fill(x.clone(), y.clone(), ink); } else { sheet.slip(x.clone(), y.clone(), DIM); }
        let (says, here) = (says.trim_end_matches('*'), says.ends_with('*'));
        let at = if matches!(spot, Spot::Mirror | Spot::Ride | Spot::Undo) { x.start + 6 } else { x.start + (x.len() - width(says)) / 2 };
        write(&mut sheet, says, at, y.start + 5, if *lit { DARK } else if here { AMBER } else { PAPER });
    }
    for (n, (x, under, lit)) in it.cells.iter().enumerate() {
        let x = *x as usize;
        let ink = if it.selected_cell == Some(n) {
            let half = (width(under) / 2 + 3).max(8);
            sheet.fill(x.saturating_sub(half)..x + half, tall - 27..tall - 16, AMBER);
            DARK
        } else if *lit { AMBER } else if under == "-" || under == "away" { DIM } else { PAPER };
        write(&mut sheet, under, x.saturating_sub(width(under) / 2), tall - 25, ink);
    }
    let big = width(&it.title).max(it.title.chars().count() * 12);
    let across = (big + 24 + width(&it.aside)).max(width(&it.line)).max(230) + 16;
    let left = wide.saturating_sub(across) / 2;
    let top = tall - super::lens::SHELF as usize - 40;
    sheet.slip(left..left + across, top..top + 35, DIM);
    sheet.write(&it.title, left + 8, top + 5, 2, AMBER);
    write(&mut sheet, &it.aside, left + across - 8 - width(&it.aside), top + 9, DIM);
    write(&mut sheet, &it.line, left + 8, top + 23, if it.warn { CORAL } else { PAPER });
    let whole: usize = it.keys.iter().map(|(k, does)| width(k) + width(does) + 20).sum();
    let mut x = (wide + 14).saturating_sub(whole) / 2;
    for (k, does) in &it.keys {
        write(&mut sheet, k, x, tall - 12, AMBER);
        x += width(k) + 5;
        write(&mut sheet, does, x, tall - 12, PAPER);
        x += width(does) + 15;
    }
    sheet
}

#[derive(Component)]
struct Pane;

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, show.in_set(Stage::Surroundings));
}

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let sheer = StandardMaterial { unlit: true, alpha_mode: AlphaMode::Blend, ..default() };
    commands.spawn((Pane, WORKSHOP, Mesh3d(meshes.add(Rectangle::new(1., 1.))), MeshMaterial3d(materials.add(sheer)), Transform::default(), Visibility::Hidden));
}

fn show(
    play: Res<Play>,
    lens: Single<&Camera, With<crate::overlay::Lens>>,
    pane: Single<(&mut Transform, &mut Visibility, &MeshMaterial3d<StandardMaterial>), With<Pane>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut up: Local<Words>,
) {
    let (mut at, mut seen, material) = pane.into_inner();
    let Some(w) = play.workshop.as_ref().filter(|_| play.lift > 0.6) else {
        seen.set_if_neq(Visibility::Hidden);
        return;
    };
    seen.set_if_neq(Visibility::Visible);
    let now = words(&play, w);
    if *up != now {
        if let Some(material) = materials.get_mut(&material.0) {
            material.base_color_texture = Some(images.add(draw(&now).image()));
        }
        *up = now;
    }
    let Some(logical) = lens.logical_target_size() else { return };
    // The sheet can be a dot or so larger than the picture. Its top left corner is where it should be.
    let size = w.lens.dots() * w.lens.dot() * logical.x / w.lens.glass.x;
    let middle = (size - logical) * 0.5;
    at.set_if_neq(Transform::from_xyz(middle.x, -middle.y, 2.).with_scale(size.extend(1.)));
}

/// What is written on the glass just now.
#[cfg(test)]
pub fn said(play: &Play) -> String {
    let it = words(play, play.workshop.as_ref().unwrap());
    format!("{} | {} | {}", it.title, it.line, it.aside)
}

#[cfg(test)]
pub fn sheet(play: &Play) -> Sheet {
    draw(&words(play, play.workshop.as_ref().unwrap()))
}
