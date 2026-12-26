//! What stands on a repair shop's floor besides its benches.
//!
//! The benches along the back wall are where the simulation stands its
//! workers. Everything here is the rest of a shop that keeps an island's
//! machines going: a lift with a quad up on it and a wheel off, a welding
//! table with a bicycle frame in the jig, an old lathe and pillar drill on the
//! right wall, racking for what will be wanted one day, a wartime cabinet
//! that now sinters metal, a table of things brought in to be mended with
//! their owners' tags on, an engine on a chain, a hand cart half built on the
//! assembly table, and by the door a raven welded from what could not be saved.
//!
//! The pieces stand in two halves either side of an aisle from the door to
//! the benches. `walkway` is that aisle, the strip the bench workers stand
//! in and the room round the two stations on the shop's floor; a test holds
//! every prop out of it, and `occupancy` keeps standing places off the props. The models are `assets/blender-workshop.py`; presentation
//! only, nothing here reaches the kernel.
use bevy::prelude::*;

/// Rooms dressed as repair shops.
pub const ROOMS: [&str; 2] = ["reach-workshop", "bay-forge"];

pub fn is_workshop(key: &str) -> bool {
    ROOMS.contains(&key)
}

pub fn is_forge(key: &str) -> bool {
    key == ROOMS[1]
}

/// One model standing on the floor, in the room's frame (+Z is the wall
/// with the door).
#[derive(Clone, Copy, Debug)]
pub struct Prop {
    pub model: &'static str,
    pub at: Vec2,
    /// Height of the model's origin above the floor.
    pub lift: f32,
    /// Degrees about up. At 0 the side people work from faces the door wall.
    pub yaw: f32,
    /// The model's own bounds on the floor, before turning: min and max.
    pub bounds: (Vec2, Vec2),
    pub top: f32,
    pub scale: f32,
}

/// Model, its bounds on the floor, its height, and the scale it is drawn at
/// beside the game's generous furniture.
type Kind = (&'static str, (Vec2, Vec2), f32, f32);

const fn b(x0: f32, x1: f32, z0: f32, z1: f32) -> (Vec2, Vec2) {
    (Vec2::new(x0, z0), Vec2::new(x1, z1))
}

const LIFT: Kind = ("service_lift", b(-1.59, 1.45, -2.65, 2.2), 1.19, 1.15);
const CHEST: Kind = ("tool_chest", b(-0.58, 0.87, -0.41, 0.65), 1.85, 1.35);
const WELDING: Kind = ("welding_bay", b(-1.73, 2.16, -1.07, 1.5), 2.1, 1.3);
const LATHE: Kind = ("lathe", b(-1.5, 1.9, -0.6, 1.3), 2.06, 1.35);
const DRILL: Kind = ("drill_press", b(-0.3, 0.3, -0.71, 0.43), 2.36, 1.35);
const RACK: Kind = ("parts_rack", b(-2.17, 2.13, -0.48, 0.48), 3.0, 1.35);
const PRINTER: Kind = ("metal_printer", b(-1.81, 1.16, -0.57, 0.76), 3.53, 1.25);
const MENDING: Kind = ("mending_table", b(-2.66, 2.45, -0.44, 0.76), 1.75, 1.3);
const OUTBOARD: Kind = ("outboard_stand", b(-0.91, 1.14, -0.63, 0.62), 1.77, 1.35);
const HOIST: Kind = ("gantry_hoist", b(-1.5, 1.5, -0.77, 0.77), 3.16, 1.2);
const ASSEMBLY: Kind = ("assembly_table", b(-1.6, 1.6, -0.9, 1.6), 1.78, 1.25);
const STOCK: Kind = ("stock_rack", b(-2.22, 2.07, -0.55, 0.56), 2.26, 1.3);
const HEARTH: Kind = ("forge_hearth", b(-2.05, 2.15, -0.85, 0.85), 3.9, 1.25);
const ANVIL: Kind = ("anvil_stand", b(-1.35, 1.5, -0.55, 0.75), 1.2, 1.3);
const RAVEN: Kind = ("scrap_raven", b(-0.32, 0.32, -0.65, 0.62), 2.1, 1.3);
/// The shared quad, up on the lift for its turn (`road_rides` draws the
/// ones in service).
const QUAD: Kind = ("quad", b(-0.85, 0.85, -1.14, 1.14), 1.15, 1.0);
/// Height of the lift's deck over the floor.
const DECK: f32 = 1.07 * 1.15;

fn path(name: &str) -> String {
    if name == "quad" {
        "models/tango/transport/cargo_quad.glb#Scene0".into()
    } else {
        format!("models/tango/workshop/{name}.glb#Scene0")
    }
}

impl Prop {
    fn new((model, (lo, hi), top, scale): Kind, x: f32, z: f32, yaw: f32) -> Self {
        Self {
            model,
            at: Vec2::new(x, z),
            lift: 0.,
            yaw,
            bounds: (lo * scale, hi * scale),
            top: top * scale,
            scale,
        }
    }

    fn rotation(&self) -> Quat {
        Quat::from_rotation_y(self.yaw.to_radians())
    }

    /// The floor the prop covers, in the room's frame.
    pub fn footprint(&self) -> Rect {
        let q = self.rotation();
        let (lo, hi) = self.bounds;
        let mut rect: Option<Rect> = None;
        for corner in [lo, Vec2::new(lo.x, hi.y), hi, Vec2::new(hi.x, lo.y)] {
            let p = self.at + (q * Vec3::new(corner.x, 0., corner.y)).xz();
            let point = Rect::from_center_size(p, Vec2::ZERO);
            rect = Some(rect.map_or(point, |r| r.union(point)));
        }
        rect.unwrap()
    }

    pub fn scene(&self) -> (String, Transform) {
        (
            path(self.model),
            Transform::from_xyz(self.at.x, self.lift, self.at.y)
                .with_rotation(self.rotation())
                .with_scale(Vec3::splat(self.scale)),
        )
    }
}

/// The path-linked stations that stand on the shop's own floor (the
/// inspection station and the repair bench), in the room's frame, with the
/// room people need round each.
const STATIONS: [(Vec2, f32); 2] = [(Vec2::new(-5.24, -1.35), 2.3), (Vec2::new(4.6, 1.6), 3.4)];

/// The floor people cross or work on: the aisle from the door straight to
/// the benches, the strip the bench workers stand in, and the room round the
/// two stations. `p` is in the room's frame.
pub fn walkway(size: Vec2, door_x: f32, p: Vec2) -> bool {
    let row = -size.y * 0.38 + 1.5;
    let reach = crate::activity::bench_x(crate::activity::BENCHES - 1) + 1.6;
    (p.x - door_x).abs() < 1.6
        || p.y < row + 2.6 && p.x.abs() < reach
        || STATIONS.iter().any(|&(at, room)| p.distance(at) < room)
}

/// Everything on the shop floor for a room of this size. `forge` is the
/// Lantern Bay smithy.
pub fn props(size: Vec2, door_x: f32, forge: bool) -> Vec<Prop> {
    let (x, z) = (size.x / 2. - 0.27, size.y / 2. - 0.27);
    if size.x < 26. || size.y < 18. {
        return Vec::new();
    }
    let lift_at = Vec2::new(-x + 6.2, 1.6);
    let mut quad = Prop::new(QUAD, lift_at.x, lift_at.y + 0.1, 0.);
    quad.lift = DECK;
    quad.top += DECK;
    let mut all = vec![
        // Left: the lift bay in the middle of the floor, the engine that
        // came out last week, racking down the wall.
        Prop::new(LIFT, lift_at.x, lift_at.y, 0.),
        quad,
        Prop::new(CHEST, lift_at.x + 0.3, lift_at.y + 4.5, 20.),
        Prop::new(HOIST, -x + 3.6, -2.6, 0.),
        Prop::new(RACK, -x + 0.75, 6.6, 90.),
        Prop::new(RACK, -x + 0.75, 0.6, 90.),
        Prop::new(RACK, -x + 4.3, z - 0.75, 180.),
        Prop::new(OUTBOARD, -x + 3.5, z - 3.8, 140.),
        // Front wall: what people have brought in, and the printer.
        Prop::new(MENDING, door_x - 5.1, z - 1.1, 180.),
        Prop::new(RAVEN, door_x + 2.9, z - 1.0, 205.),
        // Right: hot work in the corner, machines along the wall, and in
        // the middle the table where new things are put together.
        Prop::new(WELDING, x - 3.2, z - 1.65, 180.),
        Prop::new(DRILL, x - 1.1, 5.2, -90.),
        Prop::new(LATHE, x - 0.95, 0.8, -90.),
        Prop::new(ASSEMBLY, 9.2, 2.6, 90.),
        Prop::new(CHEST, 12.0, -1.0, -150.),
        Prop::new(STOCK, 8.6, -2.9, 0.),
    ];
    // Lantern Bay's shop is a smithy first: where Kettle Reach keeps its
    // printer, the Bay keeps a fire.
    if forge {
        all.push(Prop::new(HEARTH, door_x + 7.0, z - 1.15, 180.));
        all.push(Prop::new(ANVIL, door_x + 7.2, z - 4.1, 170.));
    } else {
        all.push(Prop::new(PRINTER, door_x + 6.8, z - 0.85, 180.));
    }
    all
}

/// Paint and wear on the slab: the lift's bay lines, a rubber mat along the
/// benches, the welding corner's hatching, old oil. Flat boxes in the
/// room's frame, `y` measured from the floor's surface.
pub fn marks(size: Vec2, mut emit: impl FnMut(u32, Vec3, Vec3)) {
    let (x, z) = (size.x / 2. - 0.27, size.y / 2. - 0.27);
    if size.x < 26. || size.y < 18. {
        return;
    }
    let yellow = 0xc9a23a;
    let mut flat = |c: u32, cx: f32, cz: f32, w: f32, l: f32, y: f32| {
        emit(c, Vec3::new(cx, y, cz), Vec3::new(w, 0.012, l));
    };
    // Bay lines round the lift, worn through where people step over.
    let (bx, bz, bw, bl) = (-x + 6.2, 1.4, 5.2, 7.4);
    for s in [-1., 1.] {
        flat(yellow, bx + s * bw / 2., bz - 1.2, 0.14, bl - 2.6, 0.006);
        flat(yellow, bx + s * bw / 2., bz + 2.7, 0.14, 1.0, 0.006);
        flat(yellow, bx - s * 1.3, bz + s * bl / 2., bw / 2. - 0.5, 0.14, 0.006);
    }
    // The mat the bench workers stand on.
    let row = -size.y * 0.38 + 1.5;
    let reach = crate::activity::bench_x(crate::activity::BENCHES - 1) + 1.5;
    flat(0x4a4d4c, 0., row + 0.1, reach * 2., 1.5, 0.008);
    for k in 1..12 {
        flat(0x565958, -reach + reach * 2. * k as f32 / 12., row + 0.1, 0.05, 1.5, 0.012);
    }
    // A scorched plate where the welding is done, and the aisle's edge.
    flat(0x6e6c66, x - 3.2, z - 4.4, 5., 1.5, 0.006);
    for s in [-1., 1.] {
        let mut k = 0.;
        while k < z + 3. {
            flat(yellow, s * 1.75, z - 2.2 - k, 0.1, 1.1, 0.005);
            k += 2.2;
        }
    }
    // Oil that never quite came out: a shade darker than the slab.
    for (cx, cz, w, l) in [
        (bx + 0.4, bz + 3.9, 1.3, 0.9),
        (bx - 1.2, bz - 3.6, 0.8, 1.1),
        (-x + 3.6, -1.4, 1.1, 0.7),
        (x - 2.6, 3.0, 0.9, 1.2),
        (7.2, 0.4, 0.7, 0.5),
    ] {
        flat(0x7f7d76, cx, cz, w, l, 0.004);
        flat(0x74726b, cx + 0.1, cz - 0.05, w * 0.55, l * 0.6, 0.006);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: Vec2 = Vec2::new(32., 22.);

    #[test]
    fn nothing_stands_in_the_way_to_the_benches() {
        for forge in [false, true] {
        let all = props(SIZE, 0., forge);
        assert!(all.len() >= 12);
        let inside = Rect::from_center_size(Vec2::ZERO, SIZE - Vec2::splat(0.54));
        for prop in &all {
            let foot = prop.footprint();
            assert!(
                inside.contains(foot.min) && inside.contains(foot.max),
                "{} goes through a wall: {foot:?}",
                prop.model
            );
            for i in 0..=8 {
                for k in 0..=8 {
                    let p = foot.min + foot.size() * Vec2::new(i as f32, k as f32) / 8.;
                    assert!(
                        !walkway(SIZE, 0., p),
                        "{} stands in the way at {p}",
                        prop.model
                    );
                }
            }
        }
        }
    }

    #[test]
    fn props_do_not_stand_in_one_another() {
        for forge in [false, true] {
        let all = props(SIZE, 0., forge);
        for (i, a) in all.iter().enumerate() {
            for c in &all[i + 1..] {
                // The quad is on the lift.
                if a.lift != c.lift {
                    continue;
                }
                let overlap = a.footprint().intersect(c.footprint());
                assert!(
                    overlap.is_empty() || overlap.width().min(overlap.height()) < 0.05,
                    "{} and {} overlap by {:?}",
                    a.model,
                    c.model,
                    overlap.size()
                );
            }
        }
        }
    }

    #[test]
    fn every_model_is_in_the_assets() {
        for prop in props(SIZE, 0., false).into_iter().chain(props(SIZE, 0., true)) {
            let (path, _) = prop.scene();
            let file = path.trim_end_matches("#Scene0");
            let full = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets").join(file);
            assert!(full.exists(), "{file} is missing");
        }
    }

    #[test]
    fn a_small_room_is_left_alone() {
        assert!(props(Vec2::new(12., 10.), 0., false).is_empty());
    }
}
