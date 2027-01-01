// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rover's parts (`tango_core/src/rover/parts.rs`), lying about and fitted.
//! The same castings do for both, so what Chompy picks up is what goes on.

use super::body::{AMBER, BRASS, CREAM, DARK, IRON, OAK, STEEL, TEAL};
use super::casting::Casting;
use crate::models::model;
use bevy::prelude::*;
use std::collections::HashMap;
use std::sync::{LazyLock, OnceLock};
use std::f32::consts::{FRAC_PI_2, TAU};
use tango_core::rover::RoverSpec;
use tango_core::rover::parts::Slot;
use tango_core::cargo::ItemKind;

const FLAME: u32 = 0xe2502a;

/// The workshop also needs these triangles for picking. Decode each export
/// once, then size the unit tyre for its actual axle (including the trailer).
pub(super) fn wheel(kind: ItemKind, radius: f32, half: f32, side: f32) -> Casting {
    static ROAD: OnceLock<Casting> = OnceLock::new();
    static BUSH: OnceLock<Casting> = OnceLock::new();
    static PADDLE: OnceLock<Casting> = OnceLock::new();
    static SWIVEL: OnceLock<Casting> = OnceLock::new();
    let source = match kind {
        ItemKind::RoadWheel => ROAD.get_or_init(|| Casting::read(model!("wheel-road.glb"))),
        ItemKind::BushWheel => BUSH.get_or_init(|| Casting::read(model!("wheel-bush.glb"))),
        ItemKind::PaddleWheel => PADDLE.get_or_init(|| Casting::read(model!("wheel-paddle.glb"))),
        ItemKind::SwivelWheel => SWIVEL.get_or_init(|| Casting::read(model!("wheel-swivel.glb"))),
        _ => unreachable!("expected a wheel"),
    };
    // Turn the cap outwards around Y, preserving triangle winding.
    source.clone().moved(Mat4::from_scale(Vec3::new(side * 2.0 * half, radius, side * radius)))
}

/// Where a wheel goes, with none on it.
pub(super) fn hub(side: f32) -> Casting {
    let mut c = Casting::default();
    c.boss(IRON, [0.0; 3], Vec3::X, 40.0, 60.0);
    c.boss(STEEL, [side * 31.0, 0.0, 0.0], Vec3::X, 33.0, 8.0);
    c.boss(BRASS, [side * 38.0, 0.0, 0.0], Vec3::X, 11.0, 12.0);
    for k in 0..5 {
        let at = Quat::from_rotation_x(TAU * k as f32 / 5.0) * Vec3::new(side * 41.0, 24.0, 0.0);
        c.boss(STEEL, at.to_array(), Vec3::X, 4.0, 16.0);
    }
    c
}

/// Loose decks have both end rails. Once mounted, only the outside edges
/// of the combined rack stop cargo. The extension carries its own axle stubs
/// until the suspension takes their place.
pub(super) fn deck(kind: ItemKind, mounted: Option<&RoverSpec>) -> Casting {
    static BED: LazyLock<HashMap<String, Casting>> = LazyLock::new(|| Casting::pieces(model!("flatbed.glb")));
    static FRAME: LazyLock<HashMap<String, Casting>> = LazyLock::new(|| Casting::pieces(model!("ladder-frame.glb")));
    let parts = match kind {
        ItemKind::Flatbed => &*BED,
        ItemKind::LadderFrame => &*FRAME,
        _ => unreachable!(),
    };
    let piece = |name: &str| {
        parts.get(name).cloned().unwrap_or_else(|| {
            warn!("{kind:?} has no {name}");
            Casting::default()
        })
    };
    let mut deck = piece("Deck");
    if kind == ItemKind::Flatbed || mounted.is_none_or(|spec| !spec.has_bed()) {
        deck.join(piece("Front"));
    }
    if kind == ItemKind::LadderFrame || mounted.is_none_or(|spec| spec.links == 0) {
        deck.join(piece("Rear"));
    }
    if kind == ItemKind::LadderFrame && mounted.is_none() {
        deck.join(piece("Stubs"));
    }
    deck
}

/// The wind-up motor mounts by its face. The others mount by their centres.
fn motor(kind: ItemKind) -> Casting {
    static STOCK: OnceLock<Casting> = OnceLock::new();
    static RALLY: OnceLock<Casting> = OnceLock::new();
    static DRUM: OnceLock<Casting> = OnceLock::new();
    match kind {
        ItemKind::StockMotor => STOCK.get_or_init(|| Casting::read(model!("motor-stock.glb"))),
        ItemKind::RallyMotor => RALLY.get_or_init(|| Casting::read(model!("motor-rally.glb"))),
        ItemKind::Clockwork => DRUM.get_or_init(|| Casting::read(model!("motor-clockwork.glb"))),
        _ => unreachable!("expected a motor"),
    }.clone()
}

pub(super) fn key() -> Casting {
    static KEY: OnceLock<Casting> = OnceLock::new();
    KEY.get_or_init(|| Casting::read(model!("motor-key.glb"))).clone()
}

/// How often the key goes round between slack and tight.
const TURNS: f32 = 4.0;

/// Where the key is on the back of a rover, for how tight the spring is and
/// how much room there is behind, 0..1. It goes in as a trailer draws up.
pub(super) fn turned(spec: &RoverSpec, tight: f32, room: f32) -> Transform {
    let stem = 27.0 + 31.0 * room.clamp(0.0, 1.0);
    let pivot = spec.motor_centre(ItemKind::Clockwork) + Vec3::Z * (stem * 0.001);
    Transform::from_translation(pivot).with_rotation(Quat::from_rotation_z(-tight * TURNS * TAU))
}

/// One float, along Z: orange, with a white band, and blunt at both ends.
pub(super) fn float(long: f32) -> Casting {
    let mut c = Casting::default();
    c.boss(FLAME, [0.0; 3], Vec3::Z, 62.0, long * 2.0 - 130.0);
    for s in [-1.0, 1.0] {
        c.boss(FLAME, [0.0, 0.0, s * (long - 52.0)], Vec3::Z, 54.0, 40.0);
        c.boss(FLAME, [0.0, 0.0, s * (long - 26.0)], Vec3::Z, 41.0, 30.0);
        c.boss(DARK, [0.0, 0.0, s * (long - 8.0)], Vec3::Z, 22.0, 14.0);
        c.boss(CREAM, [0.0, 0.0, s * 170.0], Vec3::Z, 64.0, 46.0);
        c.boss(IRON, [0.0, 0.0, s * 60.0], Vec3::Z, 65.0, 20.0);
    }
    c
}

/// What is bolted on, and what holds it there. The pipes move and glow, so those
/// are drawn by themselves (`jets`). Along a flank with nothing on it is a step.
pub(super) fn bolted(spec: &RoverSpec) -> Casting {
    let mut c = stays(spec);
    for (slot, kind) in spec.bolts().filter(|(_, kind)| *kind == ItemKind::Float) {
        let (at, turn) = spec.place(slot, kind);
        c.set(float(340.0), turn, at * 1000.0);
    }
    c
}

pub(super) fn stays(spec: &RoverSpec) -> Casting {
    let mut c = Casting::default();
    let (w, h, l) = (spec.body_half.x * 1000.0, spec.body_half.y * 1000.0, spec.tail() * 1000.0);
    for (s, slot) in [(-1.0, Slot::Left), (1.0, Slot::Right)] {
        if spec.bolts().any(|(on, _)| on == slot) {
            continue;
        }
        c.case(OAK, [s * (w + 40.0), -62.0, 0.0], [84.0, 14.0, 170.0], 3.0);
        for z in [-50.0, 50.0] {
            c.case(IRON, [s * (w + 30.0), -74.0, z], [70.0, 10.0, 14.0], 2.0);
        }
    }
    for (slot, kind) in spec.bolts() {
        let (at, turn) = spec.place(slot, kind);
        let at = at * 1000.0;
        if kind == ItemKind::GullWing {
            // A short ladder on each side of the bed. The slides rest on
            // the crossbars, leaving room to withdraw the lower fittings.
            let side = at.x.signum();
            for z in [at.z - 105., at.z + 105.] {
                let foot = Vec3::new(side * w, h * 0.6, z);
                let knee = Vec3::new(side * (w + 54.), at.y - 74., z);
                let end = Vec3::new(at.x, knee.y, z);
                for (a, b) in [(foot, knee), (knee, end)] {
                    c.boss(STEEL, ((a+b)*0.5).to_array(), (b-a).normalize(), 11., a.distance(b));
                }
                c.boss(IRON, foot.to_array(), Vec3::X, 21., 16.);
                c.boss(IRON, knee.to_array(), Vec3::Z, 15., 28.);
            }
            continue;
        }
        if kind == ItemKind::SpringLeg {
            // A pair of clamps round the barrel, one over the other, off whichever side it is on.
            let out = if slot == Slot::Tail { Vec3::Z } else { Vec3::X * at.x.signum() };
            let from = if slot == Slot::Tail { l } else { w } - 4.0;
            let to = at.dot(out);
            for y in [at.y - 24.0, at.y - 66.0] {
                let middle = (at - out * (to - from) * 0.5).with_y(y);
                c.boss(STEEL, middle.to_array(), out, 11.0, to - from);
                c.boss(IRON, (at - out * (to - from - 4.0)).with_y(y).to_array(), out, 19.0, 10.0);
            }
            continue;
        }
        for s in [-1.0, 1.0] {
            if slot.on_extension() {
                // Twin struts to the raised engine, landing on the two
                // iron bands around the intake, clear of the rear wheel.
                let side = at.x.signum();
                let foot = Vec3::new(side * w, h * 0.8, l - 212. + s * 102.);
                let collar = at + turn * Vec3::Z * (-221. + s * 47.);
                let brace = collar - foot;
                c.boss(STEEL, ((foot + collar) * 0.5).to_array(), brace.normalize(), 14., brace.length());
                c.boss(IRON, foot.to_array(), Vec3::X, 22., 22.);
                c.boss(AMBER, foot.to_array(), Vec3::X, 11., 25.);
            } else if slot == Slot::Tail {
                // A stay up from each side of the tail.
                let foot = Vec3::new(s * 120.0, h * 0.7, l + 6.0);
                let to = Vec3::new(s * if kind == ItemKind::Float { 120.0 } else { 34.0 }, at.y, at.z) + if kind == ItemKind::Float { Vec3::ZERO } else { turn * Vec3::NEG_Z * 170.0 };
                c.boss(STEEL, ((foot + to) * 0.5).to_array(), (to - foot).normalize(), 9.0, foot.distance(to));
                c.boss(IRON, foot.to_array(), Vec3::Z, 17.0, 10.0);
            } else {
                let side = at.x.signum();
                c.boss(STEEL, [side * (w + at.x.abs()) * 0.5, at.y + 10.0, s * 52.0], Vec3::X, 9.0, at.x.abs() - w);
            }
        }
    }
    c
}

/// Slide the recessed stock motor out for service. The bench draws and picks
/// this same assembly, including the brackets.
pub(super) fn serviced(kind: ItemKind, spec: &RoverSpec) -> Casting {
    let mut c = tail(Some(kind), spec);
    if kind == ItemKind::StockMotor && spec.has_bed() {
        c.set(motor(kind), Quat::IDENTITY, service_point(spec) * 1000.0);
    }
    c
}

pub(super) fn service_point(spec: &RoverSpec) -> Vec3 {
    Vec3::new(0., -0.04, spec.tail() + 0.055)
}

/// The motor where it hangs on the tail, under the lamps. The little one is
/// inside, and with the bed over it only its cap shows.
pub(super) fn tail(kind: Option<ItemKind>, spec: &RoverSpec) -> Casting {
    let mut c = Casting::default();
    let (h, l) = (spec.body_half.y * 1000.0, spec.tail() * 1000.0);
    if kind == Some(ItemKind::Clockwork) {
        c.set(motor(ItemKind::Clockwork), Quat::IDENTITY, spec.motor_centre(ItemKind::Clockwork) * 1000.0);
        for s in [-1.0, 1.0] {
            c.case(IRON, [s * 78.0, -h * 0.72, l + 9.0], [16.0, 34.0, 18.0], 3.0);
        }
        return c;
    }
    if kind != Some(ItemKind::RallyMotor) {
        c.boss(IRON, [0.0, -h * 0.55, l + 2.0], Vec3::Z, 34.0, 14.0);
        if kind.is_none() {
            // Daylight, very nearly.
            c.boss(DARK, [0.0, -h * 0.55, l + 8.0], Vec3::Z, 27.0, 4.0);
            return c;
        }
        c.boss(TEAL, [0.0, -h * 0.55, l + 10.0], Vec3::Z, 26.0, 8.0);
        if !spec.has_bed() {
            c.set(motor(ItemKind::StockMotor), Quat::IDENTITY, spec.motor_centre(ItemKind::StockMotor) * 1000.0 + Vec3::Y * 58.0);
        }
        return c;
    }
    let (at, turn) = spec.place(Slot::Motor, ItemKind::RallyMotor);
    c.set(motor(ItemKind::RallyMotor), turn, at * 1000.0);
    for s in [-1.0, 1.0] {
        // What it hangs by, and a pipe up each side with a lip on it.
        c.case(IRON, [s * 70.0, -h * 0.35, l + 14.0], [14.0, 90.0, 40.0], 3.0);
        let pipe = Quat::from_rotation_x(0.5) * Vec3::Y;
        let foot = Vec3::new(s * 172.0, -h * 0.6, l + 34.0);
        c.boss(STEEL, (foot + pipe * 60.0).to_array(), pipe, 15.0, 150.0);
        c.boss(BRASS, (foot + pipe * 138.0).to_array(), pipe, 21.0, 14.0);
        c.boss(DARK, (foot + pipe * 144.0).to_array(), pipe, 14.0, 6.0);
        c.boss(STEEL, [s * 140.0, foot.y, foot.z], Vec3::X, 12.0, 70.0);
    }
    c
}

/// Something for Chompy's head, the right way up on the ground, its front to -Z.
fn hat(kind: ItemKind) -> Option<Casting> {
    Some(Casting::read(match kind {
        ItemKind::HardHat => model!("hard-hat.glb"),
        ItemKind::Sombrero => model!("sombrero.glb"),
        ItemKind::SouWester => model!("sou-wester.glb"),
        ItemKind::CaptainsCap => model!("captains-cap.glb"),
        ItemKind::Duck => model!("duck.glb"),
        _ => return None,
    }))
}

/// A hat on Chompy: on the brow of the upper jaw, whose outside is its +X and
/// whose teeth point down its -Y.
pub(super) fn worn(kind: ItemKind) -> Casting {
    let up = match kind {
        ItemKind::HardHat => 26.0,
        ItemKind::SouWester => 24.0,
        ItemKind::CaptainsCap => 34.0,
        ItemKind::Duck => 62.0,
        _ => 38.0,
    };
    // Tipped back a little, so that the eyes show under it.
    let turn = Quat::from_mat3(&Mat3::from_cols(Vec3::Z, Vec3::X, Vec3::Y)) * Quat::from_rotation_x(0.12);
    hat(kind).unwrap_or_default().moved(Mat4::from_rotation_translation(turn, Vec3::new(44.0 + up, 62.0, 0.0) * 0.001))
}

/// A part lying loose, this half size, if it is one.
pub fn lying(kind: ItemKind, half: Vec3) -> Option<Mesh> {
    let mut c = Casting::default();
    match kind {
        // On its back, with its face up.
        ItemKind::RoadWheel | ItemKind::BushWheel | ItemKind::PaddleWheel | ItemKind::SwivelWheel => c.set(wheel(kind, half.x, half.y, 1.0), Quat::from_rotation_z(FRAC_PI_2), Vec3::ZERO),
        ItemKind::Flatbed | ItemKind::LadderFrame => c = deck(kind, None),
        ItemKind::StockMotor | ItemKind::RallyMotor => c = motor(kind),
        ItemKind::Clockwork => {
            c.set(motor(kind), Quat::IDENTITY, Vec3::Z * 30.0);
            c.set(key(), Quat::from_rotation_z(0.5), Vec3::Z * 98.0);
        }
        ItemKind::Float => c = float(half.z * 1000.0),
        ItemKind::PulseJet => c = super::jets::lying(),
        ItemKind::GullWing => c = super::wings::folded(),
        ItemKind::SpringLeg => c = super::legs::lying(),
        _ => c = hat(kind)?,
    }
    Some(c.mesh())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn end_rails_only_where_cargo_stops() {
        let bed = (Slot::Bed, ItemKind::Flatbed);
        let frame = (Slot::Frame, ItemKind::LadderFrame);
        for parts in [&[bed][..], &[frame], &[bed, frame]] {
            let spec = RoverSpec::fitted(parts.iter().copied());
            let (front, back) = spec.rack();
            let mut ends = [false; 2];
            for &(slot, kind) in parts {
                let (at, turn) = spec.place(slot, kind);
                let deck = deck(kind, Some(&spec));
                assert!(deck.colors.iter().any(|c| c != &deck.colors[0]));
                for point in deck.points {
                    let p = at + turn * Vec3::from(point);
                    if p.x.abs() < 0.17 && p.y > spec.body_half.y + 0.005 {
                        let end = usize::from(p.z > (front + back) * 0.5);
                        assert!((p.z - [front, back][end]).abs() <= tango_core::cargo::RAIL_T + 0.002, "{kind:?} blocks rack at {p}");
                        ends[end] |= (p.y - spec.body_half.y - spec.rails).abs() < 0.001;
                    }
                }
            }
            assert_eq!(ends, [true, true], "{parts:?}");
        }
    }

    #[test]
    fn drive_exports_retain_their_material_colours() {
        for part in [motor(ItemKind::StockMotor), motor(ItemKind::RallyMotor), motor(ItemKind::Clockwork), key()] {
            assert!(part.colors.iter().any(|c| c != &part.colors[0]), "flat grey Blender export");
        }
    }

    #[test]
    fn wheel_exports_keep_the_rim_visible_and_tread_on_the_contact_circle() {
        for kind in [ItemKind::RoadWheel, ItemKind::BushWheel, ItemKind::SwivelWheel, ItemKind::PaddleWheel] {
            let half = kind.build().0;
            let tyre = wheel(kind, half.x, half.y, -1.0);
            let radius = tyre.points.iter().map(|&[_, y, z]| y.hypot(z)).fold(0.0, f32::max);
            assert!((radius - half.x).abs() < 0.001, "{kind:?} rolls at {radius}");
            // Blender can export every material as the same default grey.
            let first = tyre.colors[0];
            assert!(tyre.colors.iter().any(|c| *c != first), "{kind:?} lost its colours");
        }
    }

    #[test]
    fn every_part_is_drawn_the_size_it_is() {
        for kind in ItemKind::ALL.iter().filter(|k| k.is_part()) {
            let half = kind.build().0;
            let mesh = lying(*kind, half).unwrap_or_else(|| panic!("{kind:?} is not drawn"));
            let points = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
            for axis in 0..3 {
                let far = points.iter().map(|p| p[axis].abs()).fold(0.0, f32::max);
                assert!((far - half[axis]).abs() < 0.022, "{kind:?} is {far} along {axis}, not {}", half[axis]);
            }
        }
    }
}
