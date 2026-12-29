// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A hand camera and a pointer measured in screen heights from its centre.
//! The camera and the picking ray share one lens, including during orbit.
use bevy::prelude::*;
use tango_core::{cargo, game::Game, island, kit::{Fitting, MOVABLE}};

pub const FOV: f32 = 0.94;
/// The narrowest gap beside equipment on the lid worth fitting a load into, m.
const PASS: f32 = 0.1;

#[derive(Default)]
pub struct Assist {
    pub cursor: Vec2,
    pub orbit: Vec2,
    pub active: bool,
}

#[derive(Clone, Copy)]
pub struct Landing {
    pub corners: [Vec3; 4],
    pub caution: bool,
    pub fitting: Option<Fitting>,
}

pub struct Aim {
    pub landing: Option<Landing>,
    pub point: Vec3,
    pub name: &'static str,
    pub item: Option<usize>,
}

/// Test the projected boxes along each edge normal. Two diagonal
/// parcels can fit beside each other even when their bounds overlap.
fn overlap(delta: Vec2, a: Quat, ha: Vec3, b: Quat, hb: Vec3) -> bool {
    for rot in [a, b] {
        for edge in [Vec3::X, Vec3::Y, Vec3::Z] {
            let axis = (rot * edge).xz().perp();
            if axis.length_squared() < 1e-8 { continue; }
            let n = Vec3::new(axis.x, 0.0, axis.y);
            let reach = (a.inverse() * n).abs().dot(ha) + (b.inverse() * n).abs().dot(hb);
            if delta.dot(axis).abs() >= reach { return false; }
        }
    }
    true
}

struct Deck {
    centre: Vec3,
    rot: Quat,
    floor: Vec2,
    rim: Vec2, // thickness, height
    name: &'static str,
    sled: Option<usize>,
}

impl Assist {
    pub fn camera(&self, game: &Game) -> Transform {
        let r = &game.rover;
        let focus = r.pos + r.rot * game.arm.spec.base - Vec3::Y * 0.12;
        // Looking the way the crane faces.
        let faces = game.arm.foot.unwrap_or_default().turn.rot();
        let turn = Quat::from_rotation_y(-r.heading() - self.orbit.x) * faces
            * Quat::from_rotation_x(-(1.18 + self.orbit.y).clamp(0.65, 1.54));
        Transform::from_translation(focus + turn * Vec3::Z * 2.25).with_rotation(turn)
    }

    pub fn control(&self, game: &mut Game) -> f32 {
        if self.active && game.arm.bite.is_none() && let Some(aim) = self.pick(game) {
            return game.arm.steer_to(&game.rover, aim.point).unwrap_or(0.0);
        }
        0.0
    }

    /// The line of sight through the pointer: where from, which way.
    pub fn ray(&self, game: &Game) -> (Vec3, Vec3) {
        let camera = self.camera(game);
        let xy = self.cursor * (2.0 * (FOV * 0.5).tan());
        (camera.translation, camera.rotation * Vec3::new(xy.x, -xy.y, -1.0))
    }

    /// Predict the box at the end of the swing. The wrist turns with the
    /// boom, and the fingers need not have caught the centre of the box.
    fn place(&self, game: &Game, deck: Deck, hit: Vec3, load: &[usize]) -> Aim {
        let r = &game.rover;
        let Deck { centre, rot: frame, floor, rim, name: lid, sled } = deck;
        let Some(held) = game.arm.held else {
            return Aim { point: centre + r.up() * 0.13, name: lid, item: None, landing: None };
        };
        let half = game.items[held.item].half;
        let inside = floor - Vec2::splat(rim.x);
        let cursor = (frame.inverse() * (hit - centre)).xz();
        // Equipment standing on this deck. Use the same boxes the load will
        // land against.
        let parts: Vec<_> = MOVABLE
            .into_iter()
            .filter(|f| sled.is_none() && r.spec.stands(*f))
            .map(|f| {
                let (mount, size) = f.room(&r.spec);
                (f, mount - r.rot.inverse() * (centre - r.pos), size)
            })
            .filter(|(_, p, size)| p.z + size.z > -inside.y && p.z - size.z < inside.y)
            .collect();
        // Some of it leaves no room to pass on either side, and shares the
        // floor out. Keep the pointer on the deck, but fit the load into
        // the stretch nearest to it.
        let (mut low, mut high, mut off) = (-inside.y, inside.y, f32::INFINITY);
        let mut walls: Vec<_> = parts.iter().filter(|(_, p, size)| inside.x + p.x.abs() - size.x < PASS).map(|(_, p, size)| (p.z - size.z, p.z + size.z)).collect();
        walls.sort_by(|a, b| a.0.total_cmp(&b.0));
        walls.push((inside.y, inside.y));
        let mut from = -inside.y;
        for (near, far) in walls {
            let away = (from - cursor.y).max(cursor.y - near).max(0.0);
            if near - from > PASS && away < off {
                (low, high, off) = (from, near, away);
            }
            from = from.max(far);
        }
        let middle = Vec2::new(0.0, (low + high) * 0.5);
        let available = Vec2::new(inside.x, (high - low) * 0.5);
        let margin = Vec2::splat(0.006);
        // A little play at centre makes a balanced load easy to pick.
        let wanted = cursor.map(|v| v.signum() * (v.abs() - 0.02).max(0.0));
        // The boom turns in rover space, while clearance is measured
        // in the deck frame, which can yaw and pitch independently.
        let origin = r.rot.inverse() * (centre - r.pos) - game.arm.spec.base;
        let to_deck = frame.inverse() * r.rot;
        let relative = Quat::from_array(held.rel);
        let anchor = Vec3::from(held.anchor);
        let pose = |grip: Vec3| {
            let d = (origin + to_deck.inverse() * grip).xz();
            let rot = to_deck * Quat::from_rotation_y(-d.x.atan2(-d.y) - game.arm.wrist) * relative;
            let span = Mat3::from_quat(rot).abs() * half;
            (rot, span, rot * anchor)
        };
        // Moving in from a rail changes the swing angle too. Relax toward
        // the nearest fit, centring loads too long to tuck between rails.
        let mut grip = Vec3::new(wanted.x, half.y + 0.035, wanted.y);
        for _ in 0..10 {
            let (_, span, offset) = pose(grip);
            let room = (available - span.xz() - margin).max(Vec2::ZERO);
            let mut at = wanted.clamp(middle - room, middle + room);
            // Even if the case is in the way, stay between the rails.
            let limit = (inside.y - span.z).max(0.0);
            at.y = at.y.clamp(-limit, limit);
            grip = grip.lerp(Vec3::new(at.x, span.y + 0.035, at.y) + offset, 0.55);
        }
        let (rot, span, offset) = pose(grip);
        let at = grip.xz() - offset.xz();
        let over = (at.abs() + span.xz()).cmpgt(inside).any();
        let mut height = if over { rim.y } else { 0.0 };
        let mut name = match (over, rim.y > 0.0) {
            (false, _) => lid,
            (true, true) => "OVER RAIL",
            (true, false) => "OVER EDGE",
        };
        for &(f, p, size) in &parts {
            if p.y + size.y > height && overlap(p.xz() - at, rot, half, Quat::IDENTITY, size) {
                height = p.y + size.y;
                name = match f {
                    Fitting::Crane => "OVER CRANE",
                    Fitting::Winch => "OVER WINCH",
                    Fitting::Pack => "OVER PACK",
                    _ => "OVER BLOWER",
                };
            }
        }
        for &i in load {
            let other = &game.items[i];
            let p = frame.inverse() * (other.pos - centre);
            let other_rot = frame.inverse() * other.rot;
            let top = p.y + (Mat3::from_quat(other_rot).abs() * other.half).y;
            if top > height && overlap(p.xz() - at, rot, half, other_rot, other.half) {
                height = top;
                name = "STACK";
            }
        }
        let bottom = centre + frame * Vec3::new(at.x, height, at.y);
        const ROUND: [(f32, f32); 4] = [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)];
        let mut corners = ROUND.map(|(x, z)| bottom + frame * (Vec3::Y * span.y + rot * (half * Vec3::new(x, -1., z))));
        let point = bottom + frame * (offset + Vec3::Y * (span.y + 0.035));
        // A bundle can overhang the bare edge and still seat when its
        // centre is supported. A rail or a stack lifts it off the lid.
        let supported = height == 0.0 && at.abs().cmplt(floor).all();
        let fitting = if sled.is_none() && supported { Fitting::of(game.items[held.item].kind) } else { None };
        if let Some(f) = fitting.filter(|f| f.mount(&r.spec).is_some()) {
            // It slides over to the nearest holes. Show it standing there.
            let lies = r.rot.inverse() * (bottom + frame * (Vec3::Y * span.y) - r.pos);
            let Some(to) = game.seat_for(held.item, lies, r.rot.inverse() * frame * rot) else {
                let landing = Landing { corners, caution: true, fitting: None };
                return Aim { point, name: "MOUNT BLOCKED", item: None, landing: Some(landing) };
            };
            let (c, size) = f.room(&f.tried(to, &r.spec));
            corners = ROUND.map(|(x, z)| r.pos + r.rot * (c + size * Vec3::new(x, -1., z)));
        }
        if fitting.is_some() {
            name = lid;
        }
        // A parcel with only a couple of millimetres to spare can catch
        // on the rail as it drops. Turning the wrist can free up room.
        let tight = supported && !over && fitting.is_none() && (span.xz() + margin).cmpgt(available).any();
        if tight { name = "TIGHT FIT"; }
        let caution = tight || !supported || (over && fitting.is_none());
        Aim { point, name, item: None, landing: Some(Landing { corners, caution, fitting }) }
    }

    pub fn pick(&self, game: &Game) -> Option<Aim> {
        let (eye, dir) = self.ray(game);
        let r = &game.rover;
        let held = game.arm.held;
        // Intersect the three pairs of faces in each object's local frame.
        let hit = |centre: Vec3, rot: Quat, half: Vec3| {
            let origin = rot.inverse() * (eye - centre);
            let ray = rot.inverse() * dir;
            let a = (-half - origin) / ray;
            let b = (half - origin) / ray;
            let near = a.min(b).max_element().max(0.0);
            (near <= a.max(b).min_element()).then_some(near)
        };
        let mut best = 5.0;
        let mut deck = None;
        // The lid, or the deck behind it that carries it on.
        let solids = cargo::rover_solids(r);
        let body = solids[0];
        let floors = cargo::FLOORS.map(|k| solids[k]).into_iter().filter(|s| s.half != Vec3::ZERO);
        if let Some(t) = floors.filter_map(|s| hit(s.centre, s.rot, s.half)).min_by(f32::total_cmp) {
            best = t;
            let local = body.rot.inverse() * (eye + dir * t - body.centre);
            let (front, back) = r.spec.rack();
            if local.y >= body.half.y - 0.002 && (front..=back).contains(&local.z) {
                let middle = body.half.y * Vec3::Y + Vec3::Z * (front + back) * 0.5;
                deck = Some(Deck {
                    centre: body.centre + r.rot * middle, rot: r.rot,
                    floor: Vec2::new(r.spec.body_half.x, (back - front) * 0.5),
                    rim: if r.spec.rails { Vec2::new(cargo::RAIL_T, cargo::RAIL_H) } else { Vec2::ZERO },
                    name: if r.spec.rails { "RACK" } else { "LID" }, sled: None,
                });
            }
        }
        // Find the supporting surface first, so an existing load can be
        // aimed through regardless of which parcel spawned first.
        if let Some(h) = held {
            for (i, s) in game.items.iter().enumerate() {
                if s.kind != cargo::ItemKind::Sled || h.item == i || s.carried { continue; }
                if let Some(t) = hit(s.pos, s.rot, s.half) && t < best {
                    let local = s.rot.inverse() * (eye + dir * t - s.pos);
                    if local.y < s.half.y - 0.002 { continue; }
                    best = t;
                    deck = Some(Deck {
                        centre: s.pos + s.rot * Vec3::Y * s.half.y, rot: s.rot,
                        floor: s.half.xz(), rim: Vec2::new(cargo::BOARD_T, cargo::BOARD_H),
                        name: "SLED", sled: Some(i),
                    });
                }
            }
        }
        let sled = deck.as_ref().and_then(|d| d.sled);
        let load = match (held, sled) {
            (_, Some(i)) => game.sled_load(i),
            (Some(h), None) if deck.is_some() => (0..game.items.len()).filter(|&i| i != h.item && game.aboard(i)).collect(),
            _ => Vec::new(),
        };
        let mut aim = deck.map(|d| self.place(game, d, eye + dir * best, &load));
        for (i, item) in game.items.iter().enumerate() {
            // Bolted parts have no loose box to grab. The winch and blower can
            // be lifted, but while loading they are part of the deck above.
            if item.carried && game.kit.wears(item.tag) {
                if Fitting::of(item.kind).and_then(|f| f.mount(&r.spec)).is_none()
                    || (held.is_some() && sled.is_none() && aim.is_some())
                {
                    continue;
                }
            }
            if let Some(h) = held && (h.item == i || sled == Some(i) || load.contains(&i)) {
                continue;
            }
            if let Some(t) = hit(item.pos, item.rot, item.half) && t < best {
                best = t;
                aim = held.is_none().then(|| {
                    // Beside the pedestal the boom cannot retract all the
                    // way to the centre. Follow the same swing and lift to
                    // a grip on the outer half, still inside the case.
                    let spec = &game.arm.spec;
                    let pivot = r.pos + r.rot * (spec.base - Vec3::Y * spec.drop);
                    let d = item.pos - pivot;
                    let mut point = item.pos;
                    if d.length() < spec.min_len {
                        let edge = pivot + d.normalize_or_zero() * (spec.min_len + 0.004);
                        let local = item.rot.inverse() * (edge - item.pos);
                        let grip = item.pos + item.rot * local.clamp(-item.half, item.half);
                        if game.arm.solve(r, grip).is_some() {
                            point = grip;
                        }
                    }
                    Aim { landing: None, point, name: item.kind.name(), item: Some(i) }
                });
            }
        }
        for ob in game.world.obstacles_near(r.pos.x, r.pos.z) {
            if let Some(t) = hit(ob.centre, Quat::from_rotation_y(ob.yaw), ob.half) && t < best {
                best = t;
                // Stand the grip off the face so the fingers can close
                // without driving the joint through the solid.
                aim = if held.is_none() && game.arm.can_hook(ob) {
                    use tango_core::world::Look;
                    let face = eye + dir * t;
                    let q = ob.to_local(face);
                    let gaps = (ob.half - q.abs()).abs();
                    let axis = if gaps.y < gaps.x.min(gaps.z) { Vec3::Y } else if gaps.x < gaps.z { Vec3::X } else { Vec3::Z };
                    let normal = Quat::from_rotation_y(ob.yaw) * (axis * q.signum());
                    let name = match ob.look {
                        Look::Rock => "ROCK",
                        Look::Spruce | Look::Alder => "TREE",
                        Look::Post | Look::Signpost | Look::TrialPost | Look::GoalPost => "POST",
                        Look::Stall => "STALL",
                        Look::Fence => "FENCE",
                        _ => "HOLD",
                    };
                    Some(Aim { landing: None, point: face + normal * 0.035, name, item: None })
                } else {
                    None
                };
            }
        }
        // The view points steeply down. Bisect to the ground only if it
        // comes before the nearest solid.
        let above = |t| {
            let p: Vec3 = eye + dir * t;
            p.y > game.world.height(p.x, p.z)
        };
        if above(best) { return aim; }
        let mut lo = 0.0;
        for _ in 0..14 {
            let mid = (lo + best) * 0.5;
            if above(mid) { lo = mid; } else { best = mid; }
        }
        let mut point = eye + dir * best;
        let c = island::JETTY_CRADLE;
        let cradle = point.xz().distance(c) < island::CRADLE_REACH;
        if cradle {
            point = Vec3::new(c.x, game.world.height(c.x, c.y), c.y);
        }
        point.y += held.map_or(0.04, |h| game.items[h.item].half.y + 0.035);
        Some(Aim { landing: None, point, name: if cradle { "CRADLE" } else { "GROUND" }, item: None })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use tango_core::{cargo::{Item, ItemKind}, rover::Controls, world::World};

    fn run(game: &mut Game, a: &Assist, seconds: usize) {
        for _ in 0..60 * seconds {
            let reach = a.control(game);
            game.tick(&Controls { reach, ..default() }, 1.0 / 60.0);
        }
    }

    #[test]
    fn pointer_lifts_fittings_beside_either_crane_mount_after_a_reload() {
        use tango_core::kit::{End, Spot};
        let mut game = Game::new(42);
        let idle = Assist::default();
        run(&mut game, &idle, 1);
        game.fit(Fitting::Winch);
        game.fit(Fitting::Blower);
        let crane = island::tagged(&game.items, "kit-crane").unwrap();
        let drum = island::tagged(&game.items, "kit-winch").unwrap();
        let fan = island::tagged(&game.items, "kit-blower").unwrap();
        for end in [End::Nose, End::Tail] {
            run(&mut game, &idle, 1);
            for i in [crane, drum, fan] {
                game.bench_put(i, Spot::Ground).unwrap();
            }
            for (i, f) in [(crane, Fitting::Crane), (drum, Fitting::Winch), (fan, Fitting::Blower)] {
                game.bench_put(i, Spot::At(f.at_end(end, &game.rover.spec))).unwrap();
            }
            run(&mut game, &idle, 1);
            let save = game.save();
            for i in [drum, fan] {
                game.load(&save).unwrap();
                let view = idle.camera(&game);
                let v = view.rotation.inverse() * (game.items[i].pos - view.translation);
                let cursor = Vec2::new(v.x, -v.y) / (-v.z * 2.0 * (FOV * 0.5).tan());
                let a = Assist { cursor, active: true, ..default() };
                let aim = a.pick(&game).unwrap();
                assert_eq!(aim.item, Some(i));
                run(&mut game, &a, 4);
                assert_eq!(game.claw_close(), Some(i), "{end:?} {}", aim.name);
                assert!(!game.kit.wears(game.items[i].tag));
            }
            game.load(&save).unwrap();
        }
    }

    #[test]
    fn a_winch_let_go_over_the_lid_bolts_where_the_outline_shows() {
        let mut game = Game::new(42);
        let idle = Assist::default();
        run(&mut game, &idle, 1);
        let drum = game.item_of(ItemKind::Winch).unwrap();
        game.items[drum].pos = game.arm.grip(&game.rover);
        // Across the rover, facing right.
        game.items[drum].rot = game.rover.rot * tango_core::kit::Turn::Right.rot();
        assert_eq!(game.claw_close(), Some(drum));
        let a = Assist { cursor: Vec2::new(0.0, 0.15), active: true, ..default() };
        run(&mut game, &a, 5);
        let landing = a.pick(&game).unwrap().landing.unwrap();
        assert!(landing.fitting == Some(Fitting::Winch) && !landing.caution);
        let shown = landing.corners.into_iter().sum::<Vec3>() * 0.25;
        assert_eq!(game.claw_open(), Some(drum));
        run(&mut game, &idle, 3);
        assert!(game.kit.has(Fitting::Winch));
        assert!(game.items[drum].pos.xz().distance(shown.xz()) < 0.03, "{shown} {}", game.items[drum].pos);
        // Well inside the rack, where there was only ever room for a load.
        let (front, back) = game.rover.spec.rack();
        let z = game.kit.layout.winch.at(&game.rover.spec).z;
        assert!(z > front + 0.05 && z < back - 0.05);
    }

    #[test]
    fn unload_beside_a_parcel_on_a_crosswise_sled() {
        let world = Arc::new(World::bench(tango_core::world::Surface::Asphalt, 0.0, 0.0));
        let mut game = Game::in_world(world, Vec2::splat(1000.0), 0.0);
        let sled = game.items.len();
        game.items.push(Item::on_ground(ItemKind::Sled, &game.world, 1000.0, 999.32, std::f32::consts::FRAC_PI_2));
        let centre = game.items[sled].pos + Vec3::Y * 0.05;
        let first = game.items.len();
        game.items.push(Item::at(ItemKind::Parcel, centre + Vec3::new(-0.16, 0.065, 0.0), Quat::IDENTITY));
        let second = game.items.len();
        game.items.push(Item::at(ItemKind::Parcel, cargo::rack_centre(&game.rover) + Vec3::Y * 0.065, Quat::IDENTITY));
        let idle = Assist::default();
        run(&mut game, &idle, 1);
        let mut a = Assist { cursor: Vec2::new(0.0, 0.13), active: true, ..default() };
        run(&mut game, &a, 3);
        assert_eq!(game.claw_close(), Some(second));
        let point_at = |p: Vec3| {
            let view = idle.camera(&game);
            let v = view.rotation.inverse() * (p - view.translation);
            Vec2::new(v.x, -v.y) / (-v.z * 2.0 * (FOV * 0.5).tan())
        };
        a.cursor = point_at(centre - Vec3::X * 0.16);
        let stack = a.pick(&game).unwrap();
        assert_eq!(stack.name, "STACK");
        assert!(stack.landing.unwrap().caution);
        a.cursor = point_at(centre + Vec3::X * 0.18);
        let aim = a.pick(&game).unwrap();
        assert_eq!(aim.name, "SLED");
        let landing = aim.landing.unwrap();
        assert!(!landing.caution && landing.fitting.is_none());
        run(&mut game, &a, 5);
        let goal = a.pick(&game).unwrap().point;
        assert!(game.arm.at(&game.rover, goal, 0.025), "{goal:?} {:?}", game.arm.grip(&game.rover));
        assert_eq!(game.claw_open(), Some(second));
        run(&mut game, &idle, 2);
        assert_eq!(game.sled_load(sled), vec![first, second]);
        let predicted = landing.corners.into_iter().sum::<Vec3>() * 0.25;
        assert!(game.items[second].pos.xz().distance(predicted.xz()) < 0.04);
        // With empty jaws the same pointer selects the parcel again.
        assert_eq!(a.pick(&game).unwrap().item, Some(second));
        run(&mut game, &a, 2);
        assert_eq!(game.claw_close(), Some(second));
    }

    #[test]
    fn diagonal_boxes_can_clear_each_other() {
        let rot = Quat::from_rotation_y(std::f32::consts::FRAC_PI_4);
        let half = ItemKind::Parcel.build().0;
        let across = (rot * Vec3::X).xz();
        assert!(!overlap(across * 0.19, rot, half, rot, half));
        assert!(overlap(across * 0.17, rot, half, rot, half));
    }

    #[test]
    fn a_bare_lid_does_not_lift_a_long_load_over_invisible_rails() {
        let mut game = Game::in_world(Arc::new(World::new(42)), Vec2::new(2590.4, 2375.65), 0.0);
        game.strip_kit();
        let a = Assist { cursor: Vec2::new(0.0, 0.13), active: true, ..default() };
        assert_eq!(a.pick(&game).unwrap().name, "LID");
        let i = game.item_of(ItemKind::Paddle).unwrap();
        game.items[i].pos = game.arm.grip(&game.rover);
        game.items[i].rot = game.rover.rot;
        assert_eq!(game.claw_close(), Some(i));
        let bare = a.pick(&game).unwrap();
        assert_eq!(bare.name, "OVER EDGE");
        assert!(bare.landing.unwrap().caution);
        assert!(bare.landing.unwrap().fitting.is_none());
        game.fit(tango_core::kit::Fitting::Rack);
        let rails = a.pick(&game).unwrap();
        assert_eq!(rails.name, "OVER RAIL");
        assert!(rails.landing.unwrap().caution);
        assert!(((rails.point - bare.point).dot(game.rover.up()) - cargo::RAIL_H).abs() < 0.001);
    }

    #[test]
    fn aim_past_the_blower_and_land_on_the_remaining_floor() {
        let mut game = Game::new(42);
        let idle = Assist::default();
        run(&mut game, &idle, 1);
        game.fit(Fitting::Blower);
        game.fit(Fitting::Winch);
        let blower = game.item_of(ItemKind::Blower).unwrap();
        let winch = game.item_of(ItemKind::Winch).unwrap();
        use tango_core::kit::{End, Spot};
        let crane = game.item_of(ItemKind::Crane).unwrap();
        let start = game.save();
        for (arm, fan_end) in [(End::Nose, End::Tail), (End::Tail, End::Nose)] {
            game.load(&start).unwrap();
            run(&mut game, &idle, 1);
            for part in [crane, blower, winch] {
                game.bench_put(part, Spot::Ground).unwrap();
            }
            for (i, f, end) in [(crane, Fitting::Crane, arm), (winch, Fitting::Winch, fan_end), (blower, Fitting::Blower, fan_end)] {
                game.bench_put(i, Spot::At(f.at_end(end, &game.rover.spec))).unwrap();
            }
            // Opposite ends leave just 4 mm to spare along the parcel.
            let saved = game.save();
            game.load(&saved).unwrap();
            let i = game.item_of(ItemKind::Parcel).unwrap();
            game.items[i].pos = game.arm.grip(&game.rover);
            game.items[i].rot = game.rover.rot;
            assert_eq!(game.claw_close(), Some(i));
            let a = Assist { cursor: Vec2::new(0.0, 0.15), active: true, ..default() };
            let tight = a.pick(&game).unwrap();
            assert_eq!(tight.name, "TIGHT FIT");
            assert!(tight.landing.unwrap().caution);
            let mut blocked = false;
            for _ in 0..180 {
                if game.arm.wrist >= std::f32::consts::FRAC_PI_2 { break; }
                game.tick(&Controls { wrist: 1.0, ..default() }, 1.0 / 60.0);
                let turning = a.pick(&game).unwrap();
                blocked |= turning.name == "OVER BLOWER" && turning.landing.unwrap().caution;
            }
            assert!(blocked);
            let aim = a.pick(&game).unwrap();
            assert!(!aim.landing.unwrap().caution, "{}", aim.name);
            let fan = &game.items[blower];
            let clear = |p| game.rover.rot.inverse() * (fan.pos - p);
            assert_eq!(aim.name, "RACK");
            assert!(aim.landing.unwrap().corners.iter().all(|&p| clear(p).z.abs() > fan.half.z));
            run(&mut game, &a, 4);
            assert_eq!(game.claw_open(), Some(i));
            run(&mut game, &idle, 2);
            let local = game.rover.rot.inverse() * (game.items[i].pos - cargo::rack_centre(&game.rover));
            assert!((local.y - game.items[i].half.y).abs() < 0.005, "{local:?}");
            assert!(game.bench_put(winch, Spot::At(Fitting::Winch.at_end(arm, &game.rover.spec))).is_err());
        }
    }

    #[test]
    fn crosswise_rails_can_seat_even_with_a_corner_past_the_edge() {
        let mut game = Game::in_world(Arc::new(World::new(42)), Vec2::new(2598.2, 2375.7), 0.0);
        game.strip_kit();
        let idle = Assist::default();
        run(&mut game, &idle, 1);
        let mut a = Assist { cursor: Vec2::new(0.0, -0.135), active: true, ..default() };
        run(&mut game, &a, 2);
        assert_eq!(game.claw_close(), game.item_of(ItemKind::LidRack));
        a.cursor = Vec2::new(0.0, 0.13);
        run(&mut game, &a, 3);
        let over_edge = |game: &Game| {
            let r = &game.rover;
            a.pick(game).unwrap().landing.unwrap().corners.iter().any(|&p| {
                (r.rot.inverse() * (p - cargo::rack_centre(r))).x.abs() > r.spec.body_half.x + 0.003
            })
        };
        for _ in 0..240 {
            if over_edge(&game) { break; }
            let reach = a.control(&mut game);
            game.tick(&Controls { reach, wrist: 1.0, ..default() }, 1.0 / 60.0);
        }
        assert!(over_edge(&game));
        let aim = a.pick(&game).unwrap();
        let landing = aim.landing.unwrap();
        assert_eq!(aim.name, "LID");
        assert_eq!(landing.fitting, Some(Fitting::Rack));
        assert!(!landing.caution);
        game.claw_open();
        run(&mut game, &idle, 2);
        assert!(game.rover.spec.rails);
    }

    #[test]
    fn pack_a_second_parcel_behind_the_first() {
        // The parcel lying beside the rover, and another fetched from across
        // the yard: one that comes before it in the game's list, then one
        // that comes after. A stack stands the same whichever is on top.
        for other in ["drive-belt", "relay-part"] {
            pack_and_stack(other);
        }
    }

    fn pack_and_stack(other: &str) {
        let mut game = Game::in_world(Arc::new(World::new(42)), Vec2::new(2590.4, 2375.65), 0.0);
        let i = tango_core::island::tagged(&game.items, "hull-paint").unwrap();
        let j = tango_core::island::tagged(&game.items, other).unwrap();
        assert_eq!(i < j, other == "relay-part", "one of the two stands before the paint and one after");
        let across = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
        let front = cargo::rack_centre(&game.rover) + Vec3::new(0.0, 0.065, -0.11);
        game.items[j] = Item::at(ItemKind::Parcel, front, across);
        game.items[i].rot = Quat::IDENTITY;
        let idle = Assist::default();
        run(&mut game, &idle, 1);
        let mut a = Assist { cursor: Vec2::new(0.19, 0.045), active: true, ..default() };
        run(&mut game, &a, 3);
        assert_eq!(game.claw_close(), Some(i));
        a.cursor = Vec2::new(0.0, 0.085);
        assert_eq!(a.pick(&game).unwrap().name, "STACK");
        a.cursor.y = 0.22;
        assert_eq!(a.pick(&game).unwrap().name, "RACK");
        run(&mut game, &a, 4);
        assert!(game.arm.at(&game.rover, a.pick(&game).unwrap().point, 0.025));
        assert_eq!(game.claw_open(), Some(i));
        run(&mut game, &idle, 2);
        let local = |index: usize| game.rover.rot.inverse() * (game.items[index].pos - cargo::rack_centre(&game.rover));
        assert!(local(j).z < -0.08 && local(i).z > 0.08 && local(i).y < 0.08, "{:?} {:?}", local(j), local(i));

        // Lift the rear parcel again and set it down on the front one.
        a.cursor.y = 0.18;
        run(&mut game, &a, 2);
        assert_eq!(game.claw_close(), Some(i));
        a.cursor.y = 0.08;
        run(&mut game, &a, 3);
        let target = a.pick(&game).unwrap();
        assert_eq!(target.name, "STACK");
        assert!(game.arm.at(&game.rover, target.point, 0.025));
        assert_eq!(game.claw_open(), Some(i));
        run(&mut game, &idle, 2);
        let separation = game.rover.rot.inverse() * (game.items[i].pos - game.items[j].pos);
        assert!((separation.y - 0.12).abs() < 0.015, "{separation:?}");
    }

    #[test]
    fn point_at_the_rack_then_unload_at_the_jetty() {
        let at = island::JETTY_CRADLE - Vec2::new(0.46, 0.34);
        let mut game = Game::in_world(Arc::new(World::new(42)), at, std::f32::consts::PI);
        let pack = game.item_of(ItemKind::Battery).unwrap();
        let supported = cargo::rack_centre(&game.rover) + Vec3::Y * 0.09;
        game.items[pack] = Item::at(ItemKind::Battery, supported, game.rover.rot);
        run(&mut game, &Assist::default(), 1);
        let mut a = Assist { cursor: Vec2::new(0.0, 0.13), active: true, ..default() };
        assert_eq!(a.pick(&game).unwrap().item, Some(pack));
        run(&mut game, &a, 4);
        assert_eq!(game.claw_close(), Some(pack));
        a.cursor = Vec2::new(-0.18, 0.02);
        assert_eq!(a.pick(&game).unwrap().name, "CRADLE");
        run(&mut game, &a, 7);
        assert!(!game.jetty_powered());
        assert_eq!(game.claw_open(), Some(pack));
        run(&mut game, &Assist::default(), 2);
        assert!(game.jetty_powered());
    }

    #[test]
    fn turn_paddle_at_mirror_tarn() {
        let at = island::PADDLE_AT + Vec2::new(0.0, 0.76);
        let mut game = Game::in_world(Arc::new(World::new(42)), at, 0.0);
        let i = game.item_of(ItemKind::Paddle).unwrap();
        let run = |game: &mut Game, a: &Assist, wrist, frames| {
            for _ in 0..frames {
                let reach = a.control(game);
                game.tick(&Controls { reach, wrist, ..default() }, 1.0 / 60.0);
            }
        };
        let idle = Assist::default();
        run(&mut game, &idle, 0.0, 60);
        let mut a = Assist { cursor: Vec2::new(0.037, -0.167), active: true, ..default() };
        assert_eq!(a.pick(&game).unwrap().item, Some(i));
        run(&mut game, &a, 0.0, 240);
        assert!(game.arm.at(&game.rover, game.items[i].pos, 0.025));
        assert_eq!(game.claw_close(), None);
        game.claw_open();
        run(&mut game, &a, 1.0, 26);
        assert_eq!(game.claw_close(), Some(i));
        a.cursor = Vec2::new(0.0, 0.13);
        assert_eq!(a.pick(&game).unwrap().name, "OVER RAIL");
        run(&mut game, &a, 0.0, 300);
        let axis = |g: &Game| g.rover.rot.inverse() * (g.items[i].rot * Vec3::Z);
        let before = axis(&game);
        let gap = game.arm.gap;
        game.load(&game.save()).unwrap();
        assert!((game.arm.gap - gap).abs() < 0.001);
        run(&mut game, &idle, 0.0, 60);
        assert!(before.dot(axis(&game)) > 0.99);
        run(&mut game, &a, -1.0, 32);
        run(&mut game, &idle, 0.0, 60);
        assert!(game.items[i].ang.length() < 0.2, "paddle still spinning");
        assert!(axis(&game).z.abs() > 0.95);
        assert!(before.dot(axis(&game)) < 0.8);
        assert_eq!(game.claw_open(), Some(i));
        run(&mut game, &idle, 0.0, 150);
        assert!(game.aboard(i));
    }
}
