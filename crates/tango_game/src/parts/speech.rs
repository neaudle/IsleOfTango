// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What somebody says to the rover (`tango_core/src/talk.rs`), on a slip of paper over their head,
//! letter by letter. If they are out of the picture it waits at the edge they are beyond.
//!
//! The lettering is here too: capitals from the signposts, with small letters to go with them,
//! each only as wide as it is.

use crate::overlay::{DARK, Ink, Lens, PAPER, SPEECH, Sheet};
use crate::roadside::glyph;
use crate::{MainCam, Play, Stage};
use bevy::prelude::*;

/// The window is at least this many dots across and down.
pub const ROOM: Vec2 = Vec2::new(480.0, 300.0);
/// From line to line, in from the rim, and as wide as the words get.
const LINE: usize = 11;
const IN: usize = 7;
const WIDEST: usize = 184;
/// Dots kept clear round the edge of the window, and at the foot of it, where the hints are.
const EDGE: f32 = 8.0;
const FOOT: f32 = 38.0;
/// Clear of somebody from the middle of them, m.
const SHOULDERS: f32 = 0.55;
/// Letters a second.
const PACE: f32 = 42.0;
const NAME: Ink = [166, 62, 34, 255];
/// The bit that points at whoever it is: across and down.
const TAIL: (usize, usize) = (11, 8);

/// Nine rows, the first seven as tall as a capital and the rest below the line.
fn small(c: char) -> [u8; 9] {
    match c {
        'a' => [0, 0, 0x0e, 0x01, 0x0f, 0x11, 0x0f, 0, 0],
        'b' => [0x10, 0x10, 0x1e, 0x11, 0x11, 0x11, 0x1e, 0, 0],
        'c' => [0, 0, 0x0e, 0x10, 0x10, 0x10, 0x0e, 0, 0],
        'd' => [0x01, 0x01, 0x0f, 0x11, 0x11, 0x11, 0x0f, 0, 0],
        'e' => [0, 0, 0x0e, 0x11, 0x1f, 0x10, 0x0e, 0, 0],
        'f' => [0x06, 0x08, 0x1c, 0x08, 0x08, 0x08, 0x08, 0, 0],
        'g' => [0, 0, 0x0f, 0x11, 0x11, 0x11, 0x0f, 0x01, 0x0e],
        'h' => [0x10, 0x10, 0x1e, 0x11, 0x11, 0x11, 0x11, 0, 0],
        'i' => [0x04, 0, 0x04, 0x04, 0x04, 0x04, 0x04, 0, 0],
        'j' => [0x02, 0, 0x02, 0x02, 0x02, 0x02, 0x02, 0x12, 0x0c],
        'k' => [0x10, 0x10, 0x12, 0x14, 0x18, 0x14, 0x12, 0, 0],
        'l' => [0x04, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04, 0, 0],
        'm' => [0, 0, 0x1a, 0x15, 0x15, 0x15, 0x15, 0, 0],
        'n' => [0, 0, 0x1e, 0x11, 0x11, 0x11, 0x11, 0, 0],
        'o' => [0, 0, 0x0e, 0x11, 0x11, 0x11, 0x0e, 0, 0],
        'p' => [0, 0, 0x1e, 0x11, 0x11, 0x11, 0x1e, 0x10, 0x10],
        'q' => [0, 0, 0x0f, 0x11, 0x11, 0x11, 0x0f, 0x01, 0x01],
        'r' => [0, 0, 0x16, 0x18, 0x10, 0x10, 0x10, 0, 0],
        's' => [0, 0, 0x0f, 0x10, 0x0e, 0x01, 0x1e, 0, 0],
        't' => [0x08, 0x08, 0x1c, 0x08, 0x08, 0x08, 0x06, 0, 0],
        'u' => [0, 0, 0x11, 0x11, 0x11, 0x11, 0x0f, 0, 0],
        'v' => [0, 0, 0x11, 0x11, 0x11, 0x0a, 0x04, 0, 0],
        'w' => [0, 0, 0x11, 0x15, 0x15, 0x15, 0x0a, 0, 0],
        'x' => [0, 0, 0x11, 0x0a, 0x04, 0x0a, 0x11, 0, 0],
        'y' => [0, 0, 0x11, 0x11, 0x11, 0x11, 0x0f, 0x01, 0x0e],
        'z' => [0, 0, 0x1f, 0x02, 0x04, 0x08, 0x1f, 0, 0],
        '?' => [0x0e, 0x11, 0x01, 0x02, 0x04, 0, 0x04, 0, 0],
        '/' => [0x01, 0x01, 0x02, 0x04, 0x08, 0x10, 0x10, 0, 0],
        '+' => [0, 0x04, 0x04, 0x1f, 0x04, 0x04, 0, 0, 0],
        // Hangs below the line, as it does not on a signpost.
        ',' => [0, 0, 0, 0, 0, 0, 0x04, 0x04, 0x08],
        '.' => [0, 0, 0, 0, 0, 0, 0x04, 0, 0],
        _ => {
            let mut rows = [0; 9];
            rows[..7].copy_from_slice(&glyph(c));
            rows
        }
    }
}

/// The first column of a letter that has anything in it, and how many there are from there.
fn span(c: char) -> (usize, usize) {
    let all = small(c).iter().fold(0, |sum, row| sum | row);
    if all == 0 {
        return (0, 2);
    }
    let first = all.leading_zeros() as usize - 3;
    (first, 5 - first - all.trailing_zeros() as usize)
}

/// How many dots across it is.
pub fn width(text: &str) -> usize {
    text.chars().map(|c| span(c).1 + 1).sum::<usize>().saturating_sub(1)
}

pub fn write(sheet: &mut Sheet, text: &str, x: usize, y: usize, ink: Ink) {
    let mut left = x;
    for c in text.chars() {
        let (first, wide) = span(c);
        for (row, bits) in small(c).iter().enumerate() {
            for col in (0..wide).filter(|col| bits >> (4 - first - col) & 1 == 1) {
                sheet.fill(left + col..left + col + 1, y + row..y + row + 1, ink);
            }
        }
        left += wide + 1;
    }
}

fn wrap(text: &str, room: usize) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match all.last_mut() {
            Some(line) if width(line) + 3 + width(word) <= room => {
                line.push(' ');
                line.push_str(word);
            }
            _ => all.push(word.to_owned()),
        }
    }
    all
}

/// The slip with this many letters of it written, as big as it will be with all of them.
fn slip(name: &str, text: &str, letters: usize) -> Sheet {
    let lines = wrap(text, WIDEST);
    let wide = lines.iter().map(|l| width(l)).max().unwrap_or(0).max(width(name)) + IN * 2;
    let tall = (lines.len() + 1) * LINE + IN * 2 - 2;
    let mut sheet = paper(wide, tall);
    write(&mut sheet, name, IN, IN, NAME);
    let mut left = letters;
    for (k, line) in lines.iter().enumerate() {
        let shown: String = line.chars().take(left).collect();
        left = left.saturating_sub(line.chars().count() + 1);
        write(&mut sheet, &shown, IN, IN + (k + 1) * LINE, DARK);
    }
    sheet
}

fn paper(wide: usize, tall: usize) -> Sheet {
    let dots = (0..wide * tall).map(|k| {
        let (x, y) = (k % wide, k / wide);
        let (left, top) = (x.min(wide - 1 - x), y.min(tall - 1 - y));
        match () {
            _ if left + top < 3 => [0; 4],
            _ if left < 1 || top < 1 || left + top < 4 => DARK,
            _ => PAPER,
        }
    });
    Sheet { wide, tall, dots: dots.collect() }
}

/// It goes over the rim at the foot of the slip, and opens it.
fn tail() -> Sheet {
    let (wide, tall) = TAIL;
    let mut sheet = Sheet { wide, tall, dots: vec![[0; 4]; wide * tall] };
    for y in 0..tall {
        let half = (tall - 1 - y) * (wide / 2) / (tall - 1);
        let middle = wide / 2;
        sheet.fill(middle - half..middle + half + 1, y..y + 1, DARK);
        if half > 0 {
            sheet.fill(middle + 1 - half..middle + half, y..y + 1, PAPER);
        }
    }
    sheet
}

#[derive(Component)]
struct Slip;
#[derive(Component)]
struct Tail;

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, show.in_set(Stage::Surroundings));
}

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    let square = Mesh3d(meshes.add(Rectangle::new(1.0, 1.0)));
    let plain = || StandardMaterial { unlit: true, alpha_mode: AlphaMode::Blend, ..default() };
    commands.spawn((Slip, SPEECH, square.clone(), MeshMaterial3d(materials.add(plain())), Transform::default()));
    let tail = StandardMaterial { base_color_texture: Some(images.add(tail().image())), ..plain() };
    commands.spawn((Tail, SPEECH, square, MeshMaterial3d(materials.add(tail)), Transform::default()));
}

/// What is on the slip: who, what, how much of it, and which side of the picture they are off.
#[derive(Default)]
struct Spoken {
    who: usize,
    text: String,
    age: f32,
    drawn: Option<(usize, i8)>,
    size: Vec2,
    stood: Option<Vec2>,
}

type Slips<'w, 's> = Single<'w, 's, (&'static mut Transform, &'static MeshMaterial3d<StandardMaterial>), (With<Slip>, Without<Tail>, Without<MainCam>)>;
type Tails<'w, 's> = Single<'w, 's, (&'static mut Transform, &'static mut Visibility), (With<Tail>, Without<Slip>, Without<MainCam>)>;

fn show(
    play: Res<Play>,
    main: Single<(&Camera, &Transform), (With<MainCam>, Without<Lens>)>,
    lens: Single<(&Camera, &mut Lens)>,
    slips: Slips,
    tails: Tails,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut spoken: Local<Spoken>,
) {
    let (lens, mut overlay) = lens.into_inner();
    let said = play.game.talk.now.as_ref().filter(|_| play.at_the_wheel());
    if overlay.speaking != said.is_some() {
        overlay.speaking = said.is_some();
    }
    let Some(said) = said else {
        *spoken = default();
        return;
    };
    let (Some(glass), Some(logical)) = (lens.physical_target_size(), lens.logical_target_size()) else { return };
    let dt = if play.waiting || play.still.is_some() { 0.0 } else { play.fixed_dt.unwrap_or(play.frame_dt) };
    if spoken.who != said.who || spoken.text != said.text {
        // Somebody going on with what they were saying says it from where they are.
        let stood = spoken.stood.filter(|_| spoken.who == said.who);
        *spoken = Spoken { who: said.who, text: said.text.clone(), stood, ..default() };
    }
    spoken.age += dt;

    let glass = glass.as_vec2();
    let dot = (glass / ROOM).min_element().floor().max(1.0) * logical.x / glass.x;
    let p = &play.game.people[said.who];
    let head = play.game.shown_person(p).pos + Vec3::Y * (p.build.height * (1.0 - 0.35 * p.crouch) + 0.2);
    let (camera, from) = main.into_inner();
    let from = GlobalTransform::from(*from);
    let local = from.affine().inverse().transform_point3(head);
    let at = if local.z < -0.3 { camera.world_to_viewport(&from, head).ok() } else { None };
    // Behind the camera there is only which way to turn.
    let at = at.unwrap_or(Vec2::new(if local.x < 0.0 { -logical.x } else { logical.x * 2.0 }, logical.y * 0.4));
    let beyond = if at.x < 0.0 { -1 } else if at.x > logical.x { 1 } else { 0 };

    let (mut slip_at, material) = slips.into_inner();
    let letters = ((spoken.age * PACE) as usize).min(said.text.chars().count());
    if spoken.drawn != Some((letters, beyond)) {
        spoken.drawn = Some((letters, beyond));
        let name = match beyond {
            -1 => format!("< {}", p.name),
            1 => format!("{} >", p.name),
            _ => p.name.to_owned(),
        };
        let sheet = slip(&name, &said.text, letters);
        spoken.size = Vec2::new(sheet.wide as f32, sheet.tall as f32);
        if let Some(material) = materials.get_mut(&material.0) {
            material.base_color_texture = Some(images.add(sheet.image()));
        }
    }
    let size = spoken.size * dot;
    let long = (TAIL.1 - 1) as f32 * dot;
    let window = Rect::new(EDGE * dot, EDGE * dot, logical.x - EDGE * dot, logical.y - FOOT * dot);
    let mut wants = Vec2::new(at.x - size.x * 0.5, at.y - long - size.y);
    // Too close for that, it goes beside them, on the side there is more room, and not over their face.
    if wants.y < window.min.y && beyond == 0 {
        let aside = camera.world_to_viewport(&from, head + from.right() * SHOULDERS).map_or(0.0, |p| p.x - at.x);
        wants.x = if at.x > logical.x * 0.5 { at.x - aside - size.x } else { at.x + aside };
    }
    let wants = wants.min(window.max - size).max(window.min);
    // It keeps up with them, and does not shake with every step.
    let corner = spoken.stood.map_or(wants, |was| was.lerp(wants, 1.0 - (-14.0 * dt.min(0.1)).exp()));
    spoken.stood = Some(corner);
    let snap = |p: Vec2| (p * glass.x / logical.x).round() * logical.x / glass.x;
    let put = |min: Vec2, size: Vec2, z: f32| {
        let middle = min + size * 0.5;
        Transform::from_xyz(middle.x - logical.x * 0.5, logical.y * 0.5 - middle.y, z).with_scale(size.extend(1.0))
    };
    let corner = snap(corner);
    slip_at.set_if_neq(put(corner, size, 2.0));
    let (mut tail_at, mut seen) = tails.into_inner();
    let tail = Vec2::new(TAIL.0 as f32, TAIL.1 as f32) * dot;
    let (left, right) = (corner.x + 5.0 * dot, corner.x + size.x - 5.0 * dot - tail.x);
    // Only while there is somebody under it to point at.
    let points = beyond == 0 && at.y > corner.y + size.y && at.x > corner.x && at.x < corner.x + size.x;
    seen.set_if_neq(if points { Visibility::Inherited } else { Visibility::Hidden });
    tail_at.set_if_neq(put(snap(Vec2::new((at.x - tail.x * 0.5).clamp(left, right.max(left)), corner.y + size.y - dot)), tail, 3.0));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_letter_anybody_says_can_be_written() {
        for c in ('a'..='z').chain('A'..='Z').chain('0'..='9').chain("?!.,'-:<>/+".chars()) {
            assert!(small(c) != [0; 9], "no {c:?}");
            let (first, wide) = span(c);
            assert!(first + wide <= 5 && wide > 0, "{c:?} is {wide} from {first}");
        }
    }

    #[test]
    fn a_long_line_fits_on_the_smallest_window() {
        let long = "Somebody hauled a rally motor to the top of the old volcano and never brought it down. The Lid, we call it, and there it lies.";
        let (none, all) = (slip("Hesper", long, 0), slip("Hesper", long, 999));
        assert_eq!((none.wide, none.tall), (all.wide, all.tall), "it grows as it is written");
        assert!(none.dots != all.dots);
        assert!((all.wide as f32) < ROOM.x * 0.5 && (all.tall as f32) < ROOM.y * 0.4, "{} by {}", all.wide, all.tall);
    }
}
