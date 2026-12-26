//! Where the Reach's two great Icons live, down in the town.
//!
//! Neither is a house. The Perch is a roost: four old rails holding a roof
//! of sun panels high enough for a ten-foot raven to stand under, a charging
//! post, a barrow with a power pack for cloudy weeks, beds of kale because
//! the Icon who lives here grows things, and a long table with a pot on it
//! because it cooks for everybody and eats nothing. The Apron is a
//! horseshoe of banked turf open to the lane, floored with landing planks,
//! with a bed made of an old raft, a buoy that has plainly been chewed, a
//! model aeroplane somebody's child nailed to a post, and a windsock.
//!
//! Both have a bench, set where whoever sits on it is beside the Icon and
//! not in front of it: the old custom (`sim_core::custom`) is to come and
//! sit with one that has gone quiet.
use super::*;

pub const PERCH: &str = "reach-perch";
pub const APRON: &str = "reach-apron";

const PANEL: u32 = 0x232f63;
const PANEL_LINE: u32 = 0x8f9bd6;
const TEAL: u32 = 0x3fae8c;
const CORAL: u32 = 0xdc8566;
const RAFT: u32 = 0xb5673a;
const TYRE: u32 = 0x232325;
const BANK: u32 = 0x55603f;
const BANK_DRY: u32 = 0x6d6a48;

/// Where the Icon stands at its post, and where the bench is, room-local.
/// +x is the way out to the lane.
const PERCH_ICON: Vec2 = Vec2::new(-3.6, -1.4);
const PERCH_BENCH: Vec2 = Vec2::new(-1.3, 1.3);
const APRON_ICON: Vec2 = Vec2::new(-1.6, 0.);
const APRON_BENCH: Vec2 = Vec2::new(1.1, -2.7);
/// How far back from the middle of the lane each place's middle lies.
const SETBACK: f32 = 11.;
/// How many sit on a bench.
const SEATS: usize = 3;

pub(super) fn frame(feed: &Feed, key: &str) -> Option<Frame> {
    let d = &feed.data;
    let r = d.rooms.iter().find(|r| r.key == key)?;
    let lane = center(r);
    // Turned to the lane, which runs through the middle of the room, and
    // set back from it on the side away from the room's old front.
    let out = r
        .face
        .map(|[x, y]| Vec2::new(x as f32 - lane.x, y as f32 - lane.z))
        .unwrap_or(Vec2::X)
        .normalize_or(Vec2::X);
    Some(Frame {
        origin: lane - Vec3::new(out.x, 0., out.y) * SETBACK,
        q: Quat::from_rotation_y(-out.y.atan2(out.x)),
        sea: 0.,
    })
}

fn spots(key: &str) -> Option<(Vec2, Vec2)> {
    match key {
        PERCH => Some((PERCH_ICON, PERCH_BENCH)),
        APRON => Some((APRON_ICON, APRON_BENCH)),
        _ => None,
    }
}

/// Which seat of the bench somebody has, if they are sitting at an Icon's.
fn seat(feed: &Feed, i: usize) -> Option<usize> {
    let d = &feed.data;
    let a = feed.view.poses.get(i)?;
    let sits = |p: &crate::bridge::Pose, who: usize| {
        p.room == a.room
            && d.people[who].machine.is_none()
            && !matches!(p.act, Act::Travel | Act::Sleep | Act::Wake | Act::Work | Act::Assist)
    };
    spots(d.rooms[a.room].key.as_str())?;
    if !sits(a, i) {
        return None;
    }
    let rank = feed.view.poses.iter().enumerate().take(i).filter(|(j, p)| sits(p, *j)).count();
    (rank < SEATS).then_some(rank)
}

/// Sitting on the bench at an Icon's home.
pub fn seated(feed: &Feed, i: usize) -> bool {
    seat(feed, i).is_some()
}

/// Where the bench's sitters look: at the Icon.
fn bench_look(icon: Vec2, bench: Vec2) -> f32 {
    let d = icon - bench;
    d.y.atan2(d.x)
}

pub(super) fn pose(feed: &Feed, i: usize) -> Option<(Vec3, Option<f64>, bool)> {
    let d = &feed.data;
    let a = feed.view.poses.get(i)?;
    let key = d.rooms[a.room].key.as_str();
    let (icon, bench) = spots(key)?;
    if matches!(a.act, Act::Travel | Act::Sleep | Act::Wake) {
        return None;
    }
    let plan = plan(feed);
    let f = if key == PERCH { plan.perch.as_ref()? } else { plan.apron.as_ref()? };
    let look = bench_look(icon, bench);
    let (at, dir) = if d.people[i].machine.is_some() {
        if d.rooms[d.people[i].home].key == key {
            // At its post, turned a little toward the bench.
            (icon, polar(look + PI, 1.).lerp(Vec2::X, 0.5).normalize())
        } else {
            // Another Icon come to look: standing in the way in.
            let at = icon + Vec2::new(4.6, 1.2);
            (at, (icon - at).normalize())
        }
    } else {
        let k = seat(feed, i)?;
        let along = polar(look, 1.).perp();
        (bench + along * (k as f32 - 1.) * 0.8, polar(look, 1.))
    };
    let w = f.flat(at);
    let y = feed.ground.reach_walk_height(w.x.into(), w.z.into(), w.y);
    Some((w.with_y(y), Some(f.heading(dir)), false))
}

/// A sun panel in its frame, lying in x and z about its middle.
fn panel(s: &mut Soup, mid: Vec3, half: Vec2, rot: Quat) {
    s.boxed(mid, Vec3::new(half.x, 0.035, half.y), rot, rgb(PANEL));
    for k in 1..4 {
        let x = -half.x + 2. * half.x * k as f32 / 4.;
        s.boxed(mid + rot * Vec3::new(x, 0.04, 0.), Vec3::new(0.012, 0.004, half.y), rot, rgb(PANEL_LINE));
    }
}

/// The roost: +x is its open front.
fn roost(glow: &mut Vec<Vec3>) -> Soup {
    let mut s = Soup::default();
    let (hd, hw, front, back) = (2.6, 3.6, 5.6, 4.3);
    for (x, h) in [(hd, front), (-hd, back)] {
        for side in [-1., 1.] {
            s.boxed(Vec3::new(x, h / 2., side * hw), Vec3::new(0.12, h / 2., 0.12), Quat::IDENTITY, rgb(RUST));
            s.boxed(Vec3::new(x, 0.12, side * hw), Vec3::new(0.3, 0.12, 0.3), Quat::IDENTITY, rgb(STAINED));
        }
    }
    // A boarded windbreak along the back, to the height of a person.
    for k in 0..12 {
        let z = -hw + (k as f32 + 0.5) * (2. * hw / 12.);
        let h = 2.1 + 0.25 * jitter(k + 900);
        s.boxed(
            Vec3::new(-hd, h / 2., z),
            Vec3::new(0.06, h / 2., hw / 12. - 0.02),
            Quat::IDENTITY,
            rgb(if k % 4 == 1 { TIMBER_PALE } else { TIMBER }),
        );
    }
    // And down the weather side.
    for k in 0..8 {
        let x = -hd + (k as f32 + 0.5) * (2. * hd / 8.);
        s.boxed(
            Vec3::new(x, 1.0, -hw),
            Vec3::new(hd / 8. - 0.02, 1.0, 0.06),
            Quat::IDENTITY,
            rgb(if k % 3 == 0 { TIMBER_PALE } else { TIMBER }),
        );
    }
    // The roof: purlins, sheet, and the panels laid on it facing the sun.
    let pitch = ((front - back) / (2. * hd)).atan();
    let roof = Quat::from_rotation_z(pitch);
    let mid = Vec3::new(0., (front + back) / 2. + 0.12, 0.);
    for side in [-1., 0., 1.] {
        s.boxed(mid + Vec3::new(0., -0.1, side * hw), Vec3::new(hd + 0.5, 0.07, 0.07), roof, rgb(TIMBER));
    }
    s.boxed(mid, Vec3::new(hd + 0.7, 0.04, hw + 0.5), roof, rgb(RUST_PALE));
    for row in 0..2 {
        for col in 0..4 {
            let at = Vec3::new(-1.45 + 2.9 * row as f32, 0.09, -2.85 + 1.9 * col as f32);
            // One panel is missing and one is newer than the rest.
            if (row, col) == (1, 3) {
                continue;
            }
            panel(&mut s, mid + roof * at, Vec2::new(1.3, 0.85), roof);
        }
    }
    // A painted eave board, the Icon's own colours, flaking.
    for k in 0..9 {
        let z = -hw + (k as f32 + 0.5) * (2. * hw / 9.);
        if jitter(k + 930) < 0.18 {
            continue;
        }
        s.boxed(
            Vec3::new(hd + 0.62, front + 0.22, z),
            Vec3::new(0.03, 0.14, hw / 9. - 0.01),
            Quat::IDENTITY,
            rgb(if k % 3 == 2 { CORAL } else { TEAL }),
        );
    }
    // A boarded floor, and a shelf of things along the back wall.
    s.boxed(Vec3::Y * 0.04, Vec3::new(hd, 0.05, hw), Quat::IDENTITY, rgb(TIMBER_PALE));
    s.boxed(Vec3::new(-hd + 0.4, 1.5, 1.2), Vec3::new(0.26, 0.03, 1.9), Quat::IDENTITY, rgb(TIMBER_PALE));
    for k in 0..7 {
        let z = -0.5 + 0.52 * k as f32;
        let h = 0.16 + 0.14 * jitter(k + 950);
        let c = [GLASS, STRAW, WHITE, RED, GLASS, KALE, BRASS][k as usize];
        s.prism(Vec3::new(-hd + 0.4, 1.53, z), 0.09, h, 7, 0., rgb(c));
    }
    // Herbs hung to dry from the front beam.
    for k in 0..6 {
        let z = 0.6 + 0.42 * k as f32;
        s.beam(Vec3::new(hd, front - 0.15, z), Vec3::new(hd, front - 0.6, z), 0.012, rgb(DARK));
        s.prism(Vec3::new(hd, front - 1.05, z), 0.11, 0.45, 5, k as f32, rgb(if k % 2 == 0 { LEAF } else { STRAW }));
    }
    glow.push(Vec3::new(hd - 0.3, front - 0.7, -1.4));
    s.boxed(Vec3::new(hd - 0.3, front - 0.4, -1.4), Vec3::new(0.015, 0.3, 0.015), Quat::IDENTITY, rgb(DARK));
    s
}

/// A two-wheeled barrow carrying a power pack, its lead coiled on top.
fn barrow() -> Soup {
    let mut s = Soup::default();
    s.boxed(Vec3::new(0., 0.5, 0.), Vec3::new(0.75, 0.05, 0.45), Quat::IDENTITY, rgb(RED));
    for side in [-1., 1.] {
        s.boxed(Vec3::new(0., 0.62, side * 0.45), Vec3::new(0.75, 0.12, 0.03), Quat::IDENTITY, rgb(RED));
        // A wheel: a tyre and a pale hub.
        let hub = Vec3::new(-0.2, 0.3, side * 0.56);
        let turn = Quat::from_rotation_x(FRAC_PI_2);
        let mut wheel = Soup::default();
        wheel.prism(Vec3::Y * -0.05, 0.3, 0.1, 12, 0., rgb(TYRE));
        wheel.prism(Vec3::Y * -0.06, 0.13, 0.12, 8, 0., rgb(WHITE));
        s.append(wheel, hub, turn);
        s.beam(Vec3::new(0.75, 0.6, side * 0.4), Vec3::new(1.55, 0.85, side * 0.3), 0.03, rgb(TIMBER));
    }
    s.boxed(Vec3::new(0.6, 0.25, 0.), Vec3::new(0.04, 0.25, 0.04), Quat::IDENTITY, rgb(STEEL));
    // The pack: a grey case with a vent, a meter and a yellow switch.
    s.boxed(Vec3::new(-0.15, 0.85, 0.), Vec3::new(0.5, 0.3, 0.36), Quat::IDENTITY, rgb(STEEL));
    s.boxed(Vec3::new(0.36, 0.9, -0.12), Vec3::new(0.006, 0.12, 0.14), Quat::IDENTITY, rgb(DARK));
    s.boxed(Vec3::new(0.36, 0.95, 0.2), Vec3::new(0.006, 0.05, 0.08), Quat::IDENTITY, rgb(GLASS));
    s.boxed(Vec3::new(0.36, 0.78, 0.2), Vec3::new(0.012, 0.04, 0.05), Quat::IDENTITY, rgb(STRAW));
    s.prism(Vec3::new(-0.15, 1.15, 0.), 0.26, 0.09, 10, 0., rgb(DARK));
    s.prism(Vec3::new(-0.15, 1.24, 0.), 0.2, 0.06, 10, 0.3, rgb(DARK));
    s
}

/// A cold frame: a low box with a sloping glass lid, propped open.
fn cold_frame() -> Soup {
    let mut s = Soup::default();
    let (hx, hz) = (0.55, 1.1);
    s.boxed(Vec3::new(0., 0.2, 0.), Vec3::new(hx, 0.2, hz), Quat::IDENTITY, rgb(TIMBER));
    s.boxed(Vec3::new(0., 0.41, 0.), Vec3::new(hx - 0.06, 0.02, hz - 0.06), Quat::IDENTITY, rgb(SOIL));
    plants(&mut s, Vec2::new(hx, hz), 0.43, 9, 77, &[LEAF, KALE]);
    let lid = Quat::from_rotation_z(0.55);
    s.boxed(Vec3::new(-0.12, 0.72, 0.), Vec3::new(hx, 0.02, hz), lid, rgb(GLASS));
    for z in [-hz, 0., hz] {
        s.boxed(Vec3::new(-0.12, 0.74, z), Vec3::new(hx, 0.03, 0.03), lid, rgb(WHITE));
    }
    s.beam(Vec3::new(0.45, 0.42, 0.6), Vec3::new(0.3, 0.98, 0.6), 0.015, rgb(TIMBER_PALE));
    s
}

/// A wigwam of canes with something climbing it.
fn canes(seed: u32) -> Soup {
    let mut s = Soup::default();
    for k in 0..5 {
        let a = k as f32 / 5. * TAU;
        let foot = Vec3::new(a.cos() * 0.55, 0., a.sin() * 0.55);
        s.beam(foot, Vec3::Y * 2.1, 0.014, rgb(STRAW));
        for n in 0..4 {
            let t = 0.15 + 0.2 * n as f32 + 0.05 * jitter(seed + k * 4 + n);
            s.prism(foot.lerp(Vec3::Y * 2.1, t), 0.1, 0.16, 5, a, rgb(LEAF));
        }
    }
    s
}

/// The long table where the pot goes out. +x is the side people come to.
fn kitchen() -> Soup {
    let mut s = Soup::default();
    let (hx, hz, top) = (0.5, 1.7, 0.92);
    s.boxed(Vec3::new(0., top, 0.), Vec3::new(hx, 0.04, hz), Quat::IDENTITY, rgb(TIMBER_PALE));
    for z in [-hz + 0.3, hz - 0.3] {
        s.boxed(Vec3::new(0., top / 2., z), Vec3::new(hx - 0.08, top / 2., 0.05), Quat::IDENTITY, rgb(TIMBER));
    }
    // The pot on a ring, a ladle across it, a stack of bowls, a board.
    s.prism(Vec3::new(0., top + 0.04, -0.7), 0.24, 0.07, 10, 0., rgb(DARK));
    s.prism(Vec3::new(0., top + 0.11, -0.7), 0.33, 0.36, 12, 0., rgb(STEEL));
    s.prism(Vec3::new(0., top + 0.45, -0.7), 0.3, 0.02, 12, 0., rgb(STRAW));
    s.beam(Vec3::new(-0.2, top + 0.5, -0.9), Vec3::new(0.35, top + 0.62, -0.45), 0.014, rgb(BRASS));
    for k in 0..4 {
        s.prism(Vec3::new(0.1, top + 0.04 + 0.035 * k as f32, 0.25), 0.12, 0.03, 9, 0., rgb(WHITE));
    }
    s.boxed(Vec3::new(-0.05, top + 0.055, 0.95), Vec3::new(0.2, 0.012, 0.3), Quat::IDENTITY, rgb(TIMBER));
    s.prism(Vec3::new(-0.05, top + 0.07, 0.9), 0.07, 0.05, 6, 0., rgb(KALE));
    // A crock under the table and a stool nobody tall could use.
    s.prism(Vec3::new(-0.05, 0., 0.9), 0.24, 0.42, 9, 0., rgb(STAINED));
    s.prism(Vec3::new(0.95, 0., 0.3), 0.2, 0.46, 8, 0., rgb(TIMBER));
    s
}

fn perch(p: &mut Site) {
    p.worn(Vec2::new(-1.6, 0.), 7.4, 610, 0.2, TROD);
    p.worn(Vec2::new(5.4, 0.), 2.8, 640, 0.2, TROD);
    // The roost at the back, open to the lane.
    let mid = Vec2::new(-4.4, -0.6);
    let mut lights = vec![];
    let piece = roost(&mut lights);
    let base = p.at(mid) + Vec3::Y * STAND;
    let turn = p.f.turn(0.);
    for l in lights {
        p.lamp(base + turn * l, LAMP, 240_000., 14.);
    }
    p.set(piece, mid, 0.);
    dock(p, PERCH_ICON + Vec2::new(-1.8, 0.), 0.);
    p.set(barrow(), Vec2::new(-5.3, 1.9), 0.35);
    // The bench, beside where the Icon stands.
    p.set(bench_piece(2.6), PERCH_BENCH, bench_look(PERCH_ICON, PERCH_BENCH));
    // The garden down the sunny side: crate beds, a cold frame, canes.
    for k in 0..4 {
        let kinds: &[u32] = if k % 2 == 0 { &[KALE, LEAF] } else { &[LEAF, HEATHER, STRAW] };
        p.set(crate_bed(k * 13 + 3, kinds), Vec2::new(-5.6 + 2.5 * k as f32, 6.1), FRAC_PI_2);
    }
    p.set(cold_frame(), Vec2::new(4.6, 5.8), FRAC_PI_2);
    p.set(canes(21), Vec2::new(-7.6, 4.2), 0.);
    p.set(canes(57), Vec2::new(-8.1, 2.3), 0.4);
    p.set(watering_can(), Vec2::new(0.9, 4.9), 2.2);
    // The table by the way in, where the pot goes out to whoever is passing.
    p.set(kitchen(), Vec2::new(3.2, -4.6), 0.);
    // A row of stones along the lane side, painted white so nobody
    // ten feet tall treads on the beds in the dark.
    for k in 0..7 {
        let at = Vec2::new(7.4, -5.4 + 1.8 * k as f32);
        if (2..5).contains(&k) {
            continue;
        }
        let mut stone = Soup::default();
        stone.prism(Vec3::ZERO, 0.22 + 0.08 * jitter(k + 700), 0.22, 6, k as f32, rgb(WHITE));
        p.set(stone, at, 0.);
    }
}

/// A ball of the size a very large dog would want: an old mooring buoy.
fn buoy() -> Soup {
    let mut s = Soup::default();
    for (k, (r, y)) in [(0.3, 0.0), (0.5, 0.16), (0.56, 0.4), (0.5, 0.66), (0.3, 0.88)].into_iter().enumerate() {
        s.prism(Vec3::Y * y, r, 0.26, 10, 0., rgb(if k == 2 { WHITE } else { ORANGE }));
    }
    // Toothmarks.
    for k in 0..5 {
        let a = 0.4 + 0.5 * k as f32;
        s.boxed(
            Vec3::new(a.cos() * 0.55, 0.52 + 0.05 * jitter(k + 40), a.sin() * 0.55),
            Vec3::new(0.03, 0.05, 0.03),
            Quat::from_rotation_y(-a),
            rgb(DARK),
        );
    }
    s
}

/// A tyre lying flat, big enough to have come off an aircraft.
fn tyre() -> Soup {
    let mut s = Soup::default();
    for k in 0..14 {
        let a = k as f32 / 14. * TAU;
        s.boxed(
            Vec3::new(a.cos() * 0.62, 0.17, a.sin() * 0.62),
            Vec3::new(0.17, 0.17, 0.17),
            Quat::from_rotation_y(-a),
            rgb(TYRE),
        );
    }
    s
}

/// The bed: an old raft's ring, patched, with blankets trodden flat in it.
fn raft_bed() -> Soup {
    let mut s = Soup::default();
    let n = 18;
    for k in 0..n {
        let a = k as f32 / n as f32 * TAU;
        let c = if k == 4 || k == 11 { CANVAS } else if k % 5 == 0 { 0xa35c33 } else { RAFT };
        s.boxed(
            Vec3::new(a.cos() * 2.5, 0.26, a.sin() * 2.5),
            Vec3::new(0.3, 0.26, 0.47),
            Quat::from_rotation_y(-a),
            rgb(c),
        );
    }
    s.prism(Vec3::ZERO, 2.3, 0.1, 18, 0., rgb(CANVAS));
    for (k, (x, z, c)) in [(-0.9, 0.7, 0x5d6b7a), (0.8, -0.6, RED), (0.3, 1.1, DRAB_WORN)].into_iter().enumerate() {
        s.boxed(
            Vec3::new(x, 0.13 + 0.02 * k as f32, z),
            Vec3::new(0.9, 0.03, 0.7),
            Quat::from_rotation_y(k as f32 * 0.9),
            rgb(c),
        );
    }
    s
}

/// A model aeroplane on a post, turning to the wind. +x is its nose.
fn model_plane() -> Soup {
    let mut s = Soup::default();
    s.prism(Vec3::ZERO, 0.06, 2.6, 6, 0., rgb(TIMBER_PALE));
    let y = 2.72;
    s.boxed(Vec3::new(0., y, 0.), Vec3::new(0.5, 0.07, 0.07), Quat::IDENTITY, rgb(WHITE));
    s.boxed(Vec3::new(0.1, y + 0.04, 0.), Vec3::new(0.13, 0.015, 0.62), Quat::IDENTITY, rgb(RED));
    s.boxed(Vec3::new(-0.45, y + 0.03, 0.), Vec3::new(0.07, 0.012, 0.24), Quat::IDENTITY, rgb(RED));
    s.boxed(Vec3::new(-0.45, y + 0.14, 0.), Vec3::new(0.07, 0.1, 0.012), Quat::IDENTITY, rgb(WHITE));
    s.boxed(Vec3::new(0.53, y, 0.), Vec3::new(0.012, 0.2, 0.03), Quat::from_rotation_x(0.6), rgb(STRAW));
    s
}

fn apron(p: &mut Site) {
    p.worn(Vec2::ZERO, 7.6, 710, 0.2, TROD);
    p.worn(Vec2::new(6.9, 0.), 2.2, 740, 0.2, TROD);
    // The floor: landing planks, laid across.
    let (half, planks) = (5.4f32, 12);
    let width = 2. * half / planks as f32;
    for k in 0..planks {
        let x = -half + k as f32 * width;
        // Cut to a rough circle.
        let reach = (half * half - (x + width / 2.).powi(2)).max(0.).sqrt().max(1.2);
        let tone = match (jitter(k as u32 + 311) * 4.) as u32 {
            0 => RUST,
            1 => RUST_PALE,
            2 => 0x64493a,
            _ => 0x75523d,
        };
        p.pave(
            &[
                Vec2::new(x + 0.03, -reach),
                Vec2::new(x + width - 0.03, -reach),
                Vec2::new(x + width - 0.03, reach),
                Vec2::new(x + 0.03, reach),
            ],
            0.27,
            tone,
        );
    }
    // The bank: a horseshoe of turf, open to the lane, sandbags along the top.
    let n = 22;
    for k in 0..n {
        let a = 0.75 + (TAU - 1.5) * (k as f32 + 0.5) / n as f32;
        let h = 1.25 + 0.35 * jitter(k as u32 + 800) - if k == 0 || k == n - 1 { 0.5 } else { 0. };
        let seg = 6.9 * (TAU - 1.5) / n as f32 / 2. + 0.06;
        p.block(polar(a, 6.9), -0.3, Vec3::new(1.0, (h + 0.3) / 2., seg), a, if k % 4 == 1 { BANK_DRY } else { BANK });
        p.block(polar(a, 7.5), -0.3, Vec3::new(0.7, (h * 0.55 + 0.3) / 2., seg), a, BANK);
        if k % 3 != 2 {
            p.block(polar(a, 6.75), h, Vec3::new(0.28, 0.11, seg - 0.08), a, CANVAS);
        }
    }
    // The bed, and the post beside it.
    p.set(raft_bed(), APRON_ICON + Vec2::new(-0.6, 0.), 0.3);
    dock(p, Vec2::new(-5.2, 2.2), -0.4);
    // Things to chase.
    p.set(buoy(), Vec2::new(3.6, 2.9), 0.);
    p.set(tyre(), Vec2::new(2.2, 4.1), 0.);
    let mut ball = Soup::default();
    for (r, y) in [(0.12, 0.), (0.19, 0.07), (0.19, 0.2), (0.12, 0.3)] {
        ball.prism(Vec3::Y * y, r, 0.12, 8, 0., rgb(RED));
    }
    p.set(ball, Vec2::new(4.4, -0.9), 0.);
    // The bench, beside the bed.
    p.set(bench_piece(2.6), APRON_BENCH, bench_look(APRON_ICON, APRON_BENCH));
    // A windsock on the bank, the model aeroplane at the way in, a lamp.
    p.set(windsock(), polar(2.5, 7.1), 0.6);
    p.set(model_plane(), Vec2::new(6.6, -3.9), 0.8);
    let at = Vec2::new(6.4, 4.2);
    p.block(at, 0., Vec3::new(0.07, 1.6, 0.07), 0., TIMBER);
    let top = p.at(at) + Vec3::Y * 3.45;
    p.lamp(top, LAMP, 200_000., 13.);
    // A locker of brushes and rags: somebody grooms an airframe here.
    let mut chest = Soup::default();
    chest.boxed(Vec3::new(0., 0.35, 0.), Vec3::new(0.4, 0.35, 0.8), Quat::IDENTITY, rgb(DRAB));
    chest.boxed(Vec3::new(-0.3, 0.95, 0.), Vec3::new(0.03, 0.4, 0.8), Quat::from_rotation_z(0.3), rgb(DRAB_WORN));
    chest.prism(Vec3::new(0.05, 0.7, -0.3), 0.14, 0.12, 8, 0., rgb(CANVAS));
    chest.boxed(Vec3::new(0.05, 0.74, 0.3), Vec3::new(0.08, 0.04, 0.26), Quat::IDENTITY, rgb(STRAW));
    p.set(chest, Vec2::new(-2.6, -4.6), 1.1);
}

pub(super) fn places(plan: &Plan) -> [(&'static str, Option<Frame>, fn(&mut Site)); 2] {
    [("Perch", plan.perch, perch), ("Apron", plan.apron, apron)]
}
