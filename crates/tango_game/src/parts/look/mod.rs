// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Looking closer. While the button is held the view draws in on whoever or
//! whatever is nearest the middle of it, and a small glass beside them says who
//! that is, what they are at and what has happened to them, including where a thing
//! came from (`words.rs`). It only looks: the island goes on, the rover can still be driven, and nobody notices.
//!
//! In Cinema Tango it is whoever the picture is of.

pub mod words;

use crate::overlay::{AMBER, DARK, DIM, Ink, Lens, LOOK, PAPER, Sheet};
use crate::{CamMode, MainCam, Play, Stage};
use bevy::prelude::*;
use tango_core::cinema::Subject;
use tango_core::game::Game;
use tango_core::hearing::hidden;
use tango_core::world::Look as Kind;
use words::{Card, Sign};

/// How far from the middle of the view something can be and still be meant, radians.
const CONE: f32 = 0.2;
/// How much nearer the middle something else has to be to take over, radians.
const KEEPS: f32 = 0.035;
/// How far off people, things and houses can be made out, m.
const PEOPLE: f32 = 80.0;
const THINGS: f32 = 30.0;
const HOUSES: f32 = 120.0;
/// How much of the picture is left when it has drawn right in, and how long that takes, s.
const CLOSER: f32 = 0.62;
const EASE: f32 = 0.22;

/// Somebody or something there is a card for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Seen {
    Person(usize),
    Thing(usize),
    /// By its obstacle, like everywhere else.
    House(usize),
    Rover,
    Trailer,
}

#[derive(Default)]
pub struct Look {
    pub on: Option<Seen>,
    /// A playtest has asked for this one, and holds the button.
    pub asked: Option<Seen>,
    /// 0 as usual .. 1 drawn right in.
    drawn: f32,
}

impl Look {
    fn eased(&self) -> f32 {
        self.drawn * self.drawn * (3.0 - 2.0 * self.drawn)
    }

    /// What the lens and the hand on the view are to be multiplied by.
    pub fn closer(&self) -> f32 {
        1.0 - (1.0 - CLOSER) * self.eased()
    }
}

/// Once a frame: whether the button is down.
pub fn hands(play: &mut Play, down: bool, dt: f32) {
    let down = down || play.look.asked.is_some();
    let step = dt / EASE;
    play.look.drawn = (play.look.drawn + if down { step } else { -step }).clamp(0.0, 1.0);
    if down {
        play.look.on = play.look.asked.or_else(|| match play.cinema.as_ref().map(|c| c.subject) {
            _ if play.cam != CamMode::Cinema => pick(&play.game, play.view, play.look.on),
            Some(Subject::Person(who)) if play.game.people[who].outdoors() => Some(Seen::Person(who)),
            Some(Subject::Rover) => Some(Seen::Rover),
            _ => None,
        });
    } else if play.look.drawn == 0.0 {
        play.look.on = None;
    }
}

/// The box round it: its middle, which way it lies and half its size.
fn bounds(game: &Game, on: Seen) -> (Vec3, Quat, Vec3) {
    match on {
        Seen::Person(who) => {
            let p = &game.people[who];
            let (at, tall) = (game.shown_person(p).pos, p.build.height * (1.0 - 0.35 * p.crouch));
            (at + Vec3::Y * tall * 0.5, Quat::IDENTITY, Vec3::new(0.24, 0.52, 0.24) * tall)
        }
        Seen::Thing(i) => {
            let it = &game.items[i];
            (it.pos, it.rot, it.half)
        }
        Seen::House(h) => {
            let ob = &game.world.obstacles[h];
            (ob.centre, Quat::from_rotation_y(ob.yaw), ob.half)
        }
        Seen::Rover => {
            let (at, rot) = game.shown_rover();
            (at + rot * game.rover.spec.body_offset, rot, game.rover.spec.body_half + Vec3::new(0.05, 0.1, 0.05))
        }
        Seen::Trailer => {
            let Some(t) = &game.trailer else { return (Vec3::ZERO, Quat::IDENTITY, Vec3::ZERO) };
            (t.body.pos + t.body.rot * t.body.spec.body_offset, t.body.rot, t.body.spec.body_half + Vec3::splat(0.05))
        }
    }
}

/// How far along this way it is to the box, if it is in the way at all.
fn meets((eye, way): (Vec3, Vec3), (middle, rot, half): (Vec3, Quat, Vec3)) -> Option<f32> {
    let (from, ray) = (rot.inverse() * (eye - middle), rot.inverse() * way);
    let (a, b) = ((-half - from) / ray, (half - from) / ray);
    let near = a.min(b).max_element();
    (near > 0.0 && near <= a.max(b).min_element()).then_some(near)
}

/// Whoever or whatever is meant by looking there. People come before things, things
/// before the machine the driver sits on, and a house is what is left.
fn pick(game: &Game, view: (Vec3, Vec3), was: Option<Seen>) -> Option<Seen> {
    let (eye, way) = view;
    let mut all: Vec<(f32, Seen)> = Vec::new();
    let mut offer = |on: Seen, far: f32, after: f32| {
        let (middle, _, half) = bounds(game, on);
        let to = middle - eye;
        let d = to.length();
        if d > far || to.dot(way) <= 0.0 {
            return;
        }
        let off = (to.angle_between(way) - (half.max_element() * 0.7 / d).atan()).max(0.0);
        if off < CONE {
            // Of two in line, the nearer one.
            all.push((off + after + d * 2e-4 - if was == Some(on) { KEEPS } else { 0.0 }, on));
        }
    };
    for who in (0..game.people.len()).filter(|&k| game.people[k].outdoors()) {
        offer(Seen::Person(who), PEOPLE, 0.0);
    }
    for (i, it) in game.items.iter().enumerate() {
        // Whatever is put by indoors or out at sea is a long way down.
        let there = it.pos.y > game.world.tide() - 3.0 && it.fitted.is_none();
        // One board of a bridge is hardly ever what anybody means.
        let part = it.carried && !game.people.iter().any(|p| p.carrying == Some(i));
        if there {
            offer(Seen::Thing(i), if part { 6.0 } else { THINGS }, if part { 0.09 } else { 0.02 });
        }
    }
    // The chase view aims past the rover. From behind the trailer the centre ray
    // often skims over its bed, so allow the same margin as for loose cargo.
    if let Some(t) = &game.trailer
        && t.body.pos.distance_squared(eye) < game.rover.pos.distance_squared(eye)
    {
        offer(Seen::Trailer, THINGS, 0.04);
    }
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    let clear = |on: Seen| {
        let (middle, _, half) = bounds(game, on);
        [0.0, 0.8].iter().any(|up| !hidden(&game.world, eye, middle + Vec3::Y * half.y * up))
    };
    let first = all.iter().find(|(_, on)| clear(*on)).copied();
    // What the middle of the view is right on.
    let solid = |on: Seen| meets(view, bounds(game, on)).map(|d| (d, on));
    let machine = [Seen::Rover, Seen::Trailer].into_iter().filter(|on| *on == Seen::Rover || game.trailer.is_some()).filter_map(solid);
    let machine = machine.min_by(|a, b| a.0.total_cmp(&b.0)).map(|m| (if was == Some(m.1) { 0.03 } else { 0.06 }, m.1));
    let best = [first, machine].into_iter().flatten().min_by(|a, b| a.0.total_cmp(&b.0));
    best.map(|b| b.1).or_else(|| house(game, view))
}

/// The house at the end of this line of sight, if it ends at one.
fn house(game: &Game, view: (Vec3, Vec3)) -> Option<Seen> {
    let end = view.0 + view.1 * HOUSES;
    let (a, b) = (view.0.xz().min(end.xz()) - 8.0, view.0.xz().max(end.xz()) + 8.0);
    let near = |c: Vec3| c.x > a.x && c.x < b.x && c.z > a.y && c.z < b.y;
    let houses = game.world.obstacles.iter().enumerate().filter(|(_, o)| o.look == Kind::House && near(o.centre));
    let hit = |h: usize| meets(view, bounds(game, Seen::House(h))).filter(|d| *d < HOUSES).map(|d| (d, h));
    let (d, h) = houses.filter_map(|(h, _)| hit(h)).min_by(|a, b| a.0.total_cmp(&b.0))?;
    // Not through a hill.
    let above = |k: usize| {
        let p = view.0 + view.1 * (d * k as f32 / 40.0);
        p.y > game.world.height(p.x, p.z)
    };
    (1..38).all(above).then_some(Seen::House(h))
}

/// Dots across, in from the rim, from the pictures to the words, and from line to line.
const WIDE: usize = 208;
const IN: usize = 9;
const STEP: usize = 16;
const LINE: usize = 9;
/// The window is at least this many dots across and down.
const ROOM: Vec2 = Vec2::new(560.0, 400.0);
const RUST: Ink = [214, 84, 58, 255];

/// Seven rows of seven, the first dot of each in the top bit but one.
fn picture(sign: Sign) -> [u8; 7] {
    match sign {
        Sign::Rover => [0b0011100, 0b0010000, 0b0010000, 0b1111111, 0b1111111, 0b1100011, 0b1100011],
        Sign::Person => [0b0011100, 0b0011100, 0b0001000, 0b0111110, 0b0001000, 0b0010100, 0b0100010],
        Sign::Wind => [0b0000110, 0b1111001, 0b0000001, 0b1111110, 0b0000000, 0b1111100, 0b0000000],
        Sign::Mend => [0b1111110, 0b1111111, 0b0011000, 0b0011000, 0b0011000, 0b0011000, 0b0011000],
        Sign::Break => [0b1000001, 0b0100010, 0b0010100, 0b0001000, 0b0010100, 0b0100010, 0b1000001],
        // The one above, the other way up.
        Sign::Fall => [0b0100010, 0b0010100, 0b0001000, 0b0111110, 0b0001000, 0b0011100, 0b0011100],
        Sign::Good => [0b0110110, 0b1111111, 0b1111111, 0b0111110, 0b0011100, 0b0001000, 0b0000000],
    }
}

/// Broken between words, as many letters to a line as there is room for.
fn wrap(text: &str, room: usize) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match all.last_mut() {
            Some(line) if line.chars().count() + 1 + word.chars().count() <= room => {
                line.push(' ');
                line.push_str(word);
            }
            _ => all.push(word.to_owned()),
        }
    }
    all
}

pub fn inspection_card(play: &Play, on: Seen) -> Card {
    use crate::binds::Act;
    use tango_core::asking::Help;
    let mut card = words::card(&play.game, on);
    if !play.at_the_wheel() { return card; }
    let (act, label, bright) = match on {
        Seen::Person(who) => {
            let state = play.game.help(who);
            let label = if state == Help::Busy { "Busy right now" } else { "Need a hand?" };
            (Act::Help, label, state == Help::Needed)
        }
        Seen::Trailer => {
            let Some(t) = &play.game.trailer else { return card };
            let ready = !play.game.bed_passenger() && (t.hitched || t.could_hitch(&play.game.rover));
            (Act::Couple, if t.hitched { "Unhitch" } else { "Hitch" }, ready)
        }
        _ => return card,
    };
    if play.menu.binds.has(act, play.by_pad) {
        card.action = Some((play.key(act), label, bright));
    }
    card
}

fn draw(card: &Card) -> Sheet {
    let (whole, beside) = ((WIDE - IN * 2) / 6, (WIDE - IN * 2 - STEP) / 6);
    // Title, then who that is, then how they are, then what has been.
    let mut rows: Vec<(String, usize, Ink)> = Vec::new();
    let mut signs: Vec<(usize, Sign, bool)> = Vec::new();
    let mut y = IN + 20;
    let mut put = |y: &mut usize, text: &str, x: usize, room: usize, ink: Ink| {
        for line in wrap(text, room) {
            rows.push((line, *y << 16 | x, ink));
            *y += LINE;
        }
    };
    put(&mut y, &card.under, IN, whole, DIM);
    if !card.now.is_empty() {
        y += 4;
        put(&mut y, &card.now, IN, whole, AMBER);
    }
    if !card.lines.is_empty() {
        y += 5;
    }
    for line in &card.lines {
        signs.push((y, line.sign, line.ours));
        let top = y;
        put(&mut y, &line.text, IN + STEP, beside, PAPER);
        put(&mut y, &line.when, IN + STEP, beside, DIM);
        y = y.max(top + 12) + 4;
    }
    if !card.foot.is_empty() {
        y += 3;
        put(&mut y, &card.foot, IN, whole, AMBER);
    }
    let mut sheet = Sheet::new(WIDE, y + IN - 3 + if card.action.is_some() { 18 } else { 0 });
    if let Some((key, label, bright)) = &card.action {
        let end = IN + key.len() * 6 + 5;
        sheet.fill(IN..end, y + 4..y + 15, if *bright { AMBER } else { DIM });
        sheet.write(key, IN + 3, y + 6, 1, DARK);
        sheet.write(label, end + 6, y + 6, 1, if *bright { PAPER } else { DIM });
    }
    let big = if card.title.chars().count() * 12 <= WIDE - IN * 2 { 2 } else { 1 };
    sheet.write(&card.title, IN, IN + if big == 1 { 4 } else { 0 }, big, AMBER);
    for (text, at, ink) in rows {
        sheet.write(&text, at & 0xffff, at >> 16, 1, ink);
    }
    for (y, sign, ours) in signs {
        // A small enamel plate, amber round the edge if it was the rover's doing.
        let rim = if ours { AMBER } else { RUST };
        let (x, y) = (IN, y - 1);
        sheet.fill(x + 1..x + 10, y..y + 11, rim);
        sheet.fill(x..x + 11, y + 1..y + 10, rim);
        sheet.fill(x + 1..x + 10, y + 1..y + 10, PAPER);
        for (row, bits) in picture(sign).iter().enumerate() {
            for col in (0..7).filter(|col| bits >> (6 - col) & 1 == 1) {
                sheet.fill(x + 2 + col..x + 3 + col, y + 2 + row..y + 3 + row, DARK);
            }
        }
    }
    sheet
}

#[derive(Component)]
struct Pane;

/// One arm of a corner round whatever it is: across or down, and which corner.
#[derive(Component)]
struct Corner {
    across: bool,
    side: Vec2,
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, show.in_set(Stage::Surroundings));
}

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let square = meshes.add(Rectangle::new(1.0, 1.0));
    let mut sheer = || materials.add(StandardMaterial { unlit: true, alpha_mode: AlphaMode::Blend, ..default() });
    commands.spawn((Pane, LOOK, Mesh3d(square.clone()), MeshMaterial3d(sheer()), Transform::default()));
    let ink = sheer();
    for side in [Vec2::new(-1.0, -1.0), Vec2::new(1.0, -1.0), Vec2::new(-1.0, 1.0), Vec2::ONE] {
        for across in [true, false] {
            commands.spawn((Corner { across, side }, LOOK, Mesh3d(square.clone()), MeshMaterial3d(ink.clone()), Transform::default()));
        }
    }
}

/// The part of the window it fills, in logical pixels from the top left, if it is in front at all.
fn outline(camera: &Camera, from: &GlobalTransform, (middle, rot, half): (Vec3, Quat, Vec3)) -> Option<Rect> {
    let corner = |k: usize| {
        let s = |bit: usize| if k & bit == 0 { -1.0 } else { 1.0 };
        camera.world_to_viewport(from, middle + rot * (half * Vec3::new(s(1), s(2), s(4)))).ok()
    };
    let all: Vec<Vec2> = (0..8).filter_map(corner).collect();
    let first = *all.first()?;
    Some(all.iter().fold(Rect::from_corners(first, first), |r, p| r.union_point(*p)))
}

type Panes<'w, 's> = Single<'w, 's, (&'static mut Transform, &'static MeshMaterial3d<StandardMaterial>), (With<Pane>, Without<Corner>, Without<MainCam>)>;
type Corners<'w, 's> = Query<'w, 's, (&'static Corner, &'static mut Transform, &'static MeshMaterial3d<StandardMaterial>), (Without<Pane>, Without<MainCam>)>;

#[allow(clippy::too_many_arguments)]
fn show(
    play: Res<Play>,
    main: Single<(&Camera, &Transform), (With<MainCam>, Without<Lens>)>,
    lens: Single<(&Camera, &mut Lens)>,
    pane: Panes,
    mut corners: Corners,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut drawn: Local<Option<(Card, usize)>>,
    mut stood: Local<Option<(Seen, Vec2)>>,
) {
    let on = play.look.on.filter(|_| !play.menu_up() && !play.chart.open && play.look.drawn > 0.0);
    let (camera, from) = main.into_inner();
    let seen = on.and_then(|on| Some((on, outline(camera, &GlobalTransform::from(*from), bounds(&play.game, on))?)));
    let (lens, mut overlay) = lens.into_inner();
    overlay.inspecting = false;
    let (Some(glass), Some(logical)) = (lens.physical_target_size(), lens.logical_target_size()) else { return };
    // Nothing is said of what is out of the picture.
    let Some((on, round)) = seen.filter(|(_, r)| !r.intersect(Rect::from_corners(Vec2::ZERO, logical)).is_empty()) else {
        *stood = None;
        return;
    };
    overlay.inspecting = true;
    let card = inspection_card(&play, on);
    let (mut at, material) = pane.into_inner();
    let tall = match &*drawn {
        Some((was, tall)) if *was == card => *tall,
        _ => {
            let sheet = draw(&card);
            let tall = sheet.tall;
            if let Some(material) = materials.get_mut(&material.0) {
                material.base_color_texture = Some(images.add(sheet.image()));
            }
            *drawn = Some((card, tall));
            tall
        }
    };
    let there = play.look.eased();
    if let Some(material) = materials.get_mut(&material.0) {
        material.base_color = Color::WHITE.with_alpha(there);
    }

    // Whole pixels to the dot, and from here on logical ones.
    let glass = glass.as_vec2();
    let dot = (glass / ROOM).min_element().floor().max(1.0) * logical.x / glass.x;
    let size = Vec2::new(WIDE as f32, tall as f32) * dot;
    let edge = 10.0 * dot;
    let window = Rect::from_corners(Vec2::splat(edge), logical - edge);
    // Something that fills the picture is only marked where it can be seen.
    let grown = round.inflate(5.0 * dot);
    let round = Rect { min: grown.min.clamp(window.min, window.max), max: grown.max.clamp(window.min, window.max) };
    // To the right of it, or else to the left, or else wherever there is most room.
    let gap = 10.0 * dot;
    let x = if round.max.x + gap + size.x <= window.max.x {
        round.max.x + gap
    } else if round.min.x - gap - size.x >= window.min.x {
        round.min.x - gap - size.x
    } else if round.center().x < logical.x * 0.5 {
        window.max.x - size.x
    } else {
        window.min.x
    };
    let y = (round.center().y - size.y * 0.35).min(window.max.y - size.y).max(window.min.y);
    // It keeps up with them, and does not shake with every step.
    let dt = play.fixed_dt.unwrap_or(play.frame_dt).min(0.1);
    // A change of side must not slide the action across the resident.
    let corner = match *stood {
        Some((was, p)) if was == on && (p.x - x).abs() < size.x => p.lerp(Vec2::new(x, y), 1.0 - (-9.0 * dt).exp()),
        _ => Vec2::new(x, y),
    };
    *stood = Some((on, corner));
    let snap = |p: Vec2| (p * glass.x / logical.x).round() * logical.x / glass.x;
    let put = |min: Vec2, size: Vec2, z: f32| {
        let middle = min + size * 0.5;
        Transform::from_xyz(middle.x - logical.x * 0.5, logical.y * 0.5 - middle.y, z).with_scale(size.extend(1.0))
    };
    at.set_if_neq(put(snap(corner), size, 1.0));

    // The corners close in on it as the view does.
    let round = round.inflate((1.0 - there) * 14.0 * dot);
    let arm = (round.size().min_element() * 0.3).clamp(3.0 * dot, 9.0 * dot);
    for (c, mut t, ink) in &mut corners {
        let tip = round.center() + round.half_size() * c.side;
        let long = if c.across { Vec2::new(arm, dot) } else { Vec2::new(dot, arm) };
        let min = tip - long * (c.side + 1.0) * 0.5;
        t.set_if_neq(put(snap(min), long, 0.0));
        if let Some(ink) = materials.get_mut(&ink.0) {
            ink.base_color = Color::srgb_u8(AMBER[0], AMBER[1], AMBER[2]).with_alpha(there);
        }
    }
}

/// Whoever or whatever goes by this name, for a playtest: a resident, a house, the
/// tag of a thing, `rover` or `trailer`.
pub fn named(game: &Game, name: &str) -> Option<Seen> {
    if name.eq_ignore_ascii_case("rover") {
        return Some(Seen::Rover);
    }
    if name.eq_ignore_ascii_case("trailer") {
        return game.trailer.as_ref().map(|_| Seen::Trailer);
    }
    let house = |h: &usize| game.world.obstacles[*h].look == Kind::House && game.house_name(*h).eq_ignore_ascii_case(name);
    let person = || game.people.iter().position(|p| p.name.eq_ignore_ascii_case(name)).map(Seen::Person);
    let thing = || game.items.iter().position(|it| it.tag.eq_ignore_ascii_case(name)).map(Seen::Thing);
    person().or_else(thing).or_else(|| (0..game.world.obstacles.len()).find(house).map(Seen::House))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tango_core::game::save::snapshot;

    /// Somebody stood on the open green in front of the rover, and the view from behind it.
    fn face_to_face() -> (Play, usize) {
        let mut play = Play::fresh();
        play.game.force_sky(Some(tango_core::weather::Sky::FAIR));
        let r = &play.game.rover;
        let (eye, ahead) = (r.pos + Vec3::Y * 1.2, r.forward().with_y(0.0).normalize());
        let world = play.game.world.clone();
        let at = r.pos + ahead * 5.0;
        play.game.people[3].stand_at(&world, at.xz());
        let to = play.game.people[3].pos + Vec3::Y * 0.8;
        play.view = (eye, (to - eye).normalize());
        (play, 3)
    }

    fn look(play: &mut Play, down: bool, seconds: f32) {
        for _ in 0..(seconds * 60.0) as usize {
            hands(play, down, 1.0 / 60.0);
        }
    }

    #[test]
    fn whoever_is_in_the_middle_is_who_is_meant_and_looking_changes_nothing() {
        let (mut play, who) = face_to_face();
        let before = snapshot(&play.game).unwrap();
        look(&mut play, true, 0.5);
        assert_eq!(play.look.on, Some(Seen::Person(who)));
        assert!((play.look.closer() - CLOSER).abs() < 1e-3);
        let card = words::card(&play.game, Seen::Person(who));
        assert!(card.title == play.game.people[who].name && !card.now.is_empty());
        look(&mut play, false, 0.5);
        assert!(play.look.on.is_none() && play.look.closer() == 1.0);
        assert!(snapshot(&play.game).unwrap() == before, "looking is not touching");
    }

    #[test]
    fn the_part_in_the_claw_remembers_the_drive() {
        use tango_core::cargo::{Item, ItemKind};
        use tango_core::rover::Controls;
        let mut play = Play::fresh();
        let i = play.game.item_of(ItemKind::RallyMotor).unwrap();
        let r = &play.game.rover;
        let by = r.pos + r.forward() * 0.85 + r.rot * Vec3::X * 0.35;
        let laid = Item::on_ground(ItemKind::RallyMotor, &play.game.world, by.x, by.z, 0.0);
        play.game.items[i].stand(laid.pos, laid.rot);
        let aim = |play: &mut Play| {
            let eye = play.game.rover.pos + Vec3::Y - play.game.rover.forward();
            play.view = (eye, (play.game.items[i].pos - eye).normalize());
        };
        aim(&mut play);
        crate::chomp::look(&mut play);
        crate::chomp::hands(&mut play, true, true, 1.0 / 60.0);
        crate::chomp::hands(&mut play, false, false, 1.0 / 60.0);
        for frame in 0..300 {
            let throttle = if frame < 120 { 0.0 } else { 0.6 };
            play.game.tick(&Controls { throttle, ..default() }, 1.0 / 60.0);
        }
        assert_eq!(play.game.arm.held.map(|h| h.item), Some(i));
        aim(&mut play);
        look(&mut play, true, 0.3);
        assert_eq!(play.look.on, Some(Seen::Thing(i)));
        let card = words::card(&play.game, play.look.on.unwrap());
        assert_eq!(card.lines.len(), 1);
        let line = &card.lines[0];
        assert!(line.ours && line.text.starts_with("You carried it") && line.text.contains("Saltgrass Depot"), "{card:?}");
        assert!(draw(&card).tall as f32 <= ROOM.y - 20.0);
    }

    #[test]
    fn nobody_is_seen_through_a_house() {
        let (mut play, who) = face_to_face();
        let game = &mut play.game;
        let (h, ob) = game.world.obstacles.iter().enumerate().find(|(h, o)| o.look == Kind::House && !game.house_name(*h).is_empty()).unwrap();
        let (centre, reach) = (ob.centre, ob.half.xz().length() + 2.0);
        let world = game.world.clone();
        let way = Quat::from_rotation_y(ob.yaw) * Vec3::Z;
        game.people[who].stand_at(&world, (centre - way * reach).xz());
        play.view = (centre + way * (reach + 3.0), -way);
        look(&mut play, true, 0.2);
        assert_ne!(play.look.on, Some(Seen::Person(who)));
        let there = words::card(&play.game, Seen::House(h));
        assert_eq!(there.title, play.game.house_name(h));
    }

    /// Every letter on every card there could be just now has a stencil, and the glass has room for it.
    #[test]
    fn everything_on_the_island_can_be_read() {
        let mut play = Play::fresh();
        for _ in 0..60 * 20 {
            play.game.tick(&default(), 0.05);
        }
        let game = &play.game;
        let people = (0..game.people.len()).map(Seen::Person);
        let homes = (0..game.world.obstacles.len()).filter(|&h| game.world.obstacles[h].look == Kind::House).map(Seen::House);
        let all = people.chain((0..game.items.len()).map(Seen::Thing)).chain(homes).chain([Seen::Rover, Seen::Trailer]);
        for on in all {
            let card = words::card(game, on);
            let text = [&card.title, &card.under, &card.now, &card.foot].into_iter().chain(card.lines.iter().flat_map(|l| [&l.text, &l.when]));
            for c in text.flat_map(|t| t.chars()).filter(|c| *c != ' ' && *c != ',') {
                assert!(crate::roadside::glyph(c.to_ascii_uppercase()) != [0; 7], "no {c:?} for {on:?}: {card:?}");
            }
            assert!(!card.title.is_empty());
            let sheet = draw(&card);
            assert!(sheet.tall as f32 <= ROOM.y - 20.0, "{} dots of {card:?}", sheet.tall);
        }
    }

    #[test]
    fn long_lines_break_between_words() {
        assert_eq!(wrap("the quick brown fox", 9), ["the quick", "brown fox"]);
        assert!(wrap("", 9).is_empty());
    }
}
