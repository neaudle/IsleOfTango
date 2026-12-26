//! Room-local cuboids batched into one furnished floor and four cutaway walls.
use crate::{
    Feed,
    exterior::{Role, TRIM},
    furniture,
    infra::Soup,
    scene::{HomeDoor, Part, center, facing},
    style::{self, LIMEWASH, WALL_CAP},
};
use bevy::prelude::*;
use sim_core::Content;

/// An Icon's bay is built around its tenant (about 4 m, the crawler 4.5 m),
/// not around a hangar: under a 10 m wall a ten-foot Icon read as tiny.
pub const BAY_HEIGHT: f32 = 6.;
/// Sliding bay door; sim_core::walk checks the same gap against the wall.
pub const BAY_DOOR: f32 = 6.;

fn bay(d: &Content, j: usize) -> bool {
    d.people.iter().any(|p| p.machine.is_some() && p.home == j)
}

/// The charging cradle an Icon docks on, in the middle of its bay where
/// the simulation stands it: a striped floor plate, and behind it a mast
/// with a feed arm over the tenant and a cabinet with a lit status lamp.
fn cradle(room: &mut Blocks) {
    const PLATE: f32 = 3.6;
    const MAST: f32 = 5.2;
    const AMBER: u32 = 0xe0a33a;
    const STEEL: u32 = 0x5c646f;
    let back = -PLATE / 2. - 0.5;
    room.add(0x3b4048, 0., FLOOR + 0.04, 0., PLATE, 0.08, PLATE);
    for side in [-1., 1.] {
        let edge = side * (PLATE / 2. - 0.14);
        room.add(AMBER, edge, FLOOR + 0.09, 0., 0.16, 0.03, PLATE);
        room.add(AMBER, 0., FLOOR + 0.09, edge, PLATE - 0.5, 0.03, 0.16);
    }
    // Mast, foot and the arm reaching forward over the plate.
    room.add(0x4d545e, 0., FLOOR + 0.2, back, 1.5, 0.4, 0.9);
    room.add(STEEL, 0., MAST / 2., back, 0.42, MAST, 0.42);
    room.add(STEEL, 0., MAST - 0.15, back + 1.3, 0.3, 0.3, 2.6);
    room.add(0x2c3036, 0., MAST - 0.55, back + 2.5, 0.55, 0.5, 0.55);
    // Feed cabinet beside the mast, with its lamp and cable run.
    room.add(0x6f7a86, 1.35, 1., back, 1.1, 2., 0.7);
    room.add(0x7fe3c1, 1.35, 1.65, back + 0.37, 0.5, 0.22, 0.04);
    room.add(AMBER, 1.35, 1.25, back + 0.37, 0.5, 0.1, 0.04);
    room.add(0x24272c, 0.6, FLOOR + 0.07, back + 0.6, 0.16, 0.1, 1.4);
}

pub fn wall_height(d: &Content, j: usize) -> f32 {
    if bay(d, j) {
        BAY_HEIGHT
    } else {
        3.8
    }
}

pub fn door_width(d: &Content, j: usize) -> f32 {
    if d.door(j).is_none() {
        0.
    } else if d.rooms[j].key == "kitt-boatshed" {
        6.
    } else if bay(d, j) {
        BAY_DOOR
    } else {
        3.
    }
}

/// A path-linked station on the same indoor floor has furniture and a
/// logical work area, but shares its enclosing room's architecture.
pub(crate) fn open_station(d: &Content, j: usize) -> bool {
    let r = &d.rooms[j];
    let parent = &d.rooms[r.parent];
    r.parent != j
        && !r.outdoor
        && !parent.outdoor
        && r.building != "outside"
        && r.building == parent.building
        && r.z == parent.z
        && matches!(r.portal, sim_core::Portal::Path)
}

/// In each wall's frame, +Z is outside and x runs along the wall.
#[derive(Component)]
pub struct Wall {
    at: Vec3,
    rotation: Quat,
    length: f32,
    role: Role,
    door: Option<(f32, f32)>,
    pub authored_window: bool,
    partition: bool,
    /// The band of service paint a lived-in hut still wears below its
    /// windows, under the household's own limewash.
    dado: Option<u32>,
}

/// Paint the services left on a hut's walls: sage, grey-blue, drab, oxide.
const DADOS: [u32; 4] = [0x7f9279, 0x7c8d99, 0xa8935f, 0x9a6a55];

pub(crate) fn light_cottage_annex(key: &str) -> bool {
    matches!(key, "light-cottage-bedroom" | "light-cottage-bathroom")
}

// The annex doorway walls close the back of the hall. The bathroom's
// side wall also divides the two annexes.
fn wall_built(key: &str, side: usize) -> bool {
    !matches!(
        (key, side),
        ("light-cottage", 2) | ("light-cottage-bedroom", 1)
    )
}

pub fn walls(d: &Content, j: usize) -> [Wall; 4] {
    let r = &d.rooms[j];
    let gap = door_width(d, j);
    std::array::from_fn(|i| {
        let (length, depth) = if i % 2 == 0 {
            (r.width, r.depth)
        } else {
            (r.depth, r.width)
        };
        let rotation = Quat::from_rotation_y(i as f32 * std::f32::consts::FRAC_PI_2);
        Wall {
            at: rotation * Vec3::Z * (depth as f32 * 0.5),
            rotation,
            length: length as f32,
            role: Role::of(d, j),
            authored_window: false,
            dado: (Role::of(d, j) == Role::Home && r.is_hut()).then(|| {
                let pick = r.building.bytes().fold(5_u32, |hash, byte| {
                    hash.wrapping_mul(33).wrapping_add(u32::from(byte))
                });
                DADOS[pick as usize % DADOS.len()]
            }),
            partition: (light_cottage_annex(&r.key) && i == 0)
                || (r.key == "light-cottage-bathroom" && i == 3),
            door: (i == 0 && gap > 0.).then_some((r.door_x as f32, gap)),
        }
    })
}

/// The four walls of room `j` as `belongings` places things against them.
pub fn faces(d: &Content, j: usize) -> [crate::belongings::Face; 4] {
    let open = open_station(d, j);
    let key = &d.rooms[j].key;
    let mut side = 0;
    walls(d, j).map(|wall| {
        let built = !open && wall_built(key, side);
        side += 1;
        crate::belongings::Face {
            at: wall.at,
            rotation: wall.rotation,
            length: wall.length,
            windows: wall.windows(),
            door: wall.door,
            built,
        }
    })
}

impl Wall {
    /// Only the standard three-metre entrance has a canopy in scene::setup.
    pub fn canopy_x(&self) -> Option<f32> {
        self.door.filter(|&(_, gap)| gap == 3.).map(|(x, _)| x)
    }

    /// Where along the wall its door is, if it has one.
    pub fn door_x(&self) -> Option<f32> {
        self.door.map(|(x, _)| x)
    }

    pub fn is_partition(&self) -> bool {
        self.partition
    }

    pub fn length(&self) -> f32 {
        self.length
    }

    pub fn role(&self) -> Role {
        self.role
    }

    /// Solid runs (centre, length), split at the actual door jambs.
    fn runs(&self) -> Vec<(f32, f32)> {
        let Some((x, gap)) = self.door else {
            return vec![(0., self.length)];
        };
        [-1., 1.]
            .map(|s| {
                (
                    x / 2. + s * (self.length + gap) / 4.,
                    (self.length - gap) / 2. - s * x,
                )
            })
            .to_vec()
    }

    /// Share positions and frame widths with the after-dark window lights.
    pub fn windows(&self) -> Vec<(f32, f32)> {
        let mut panes = Vec::new();
        if self.partition {
            return panes;
        }
        for (mid, span) in self.runs() {
            let (spacing, max_width) = match self.role {
                Role::Home => (4., 1.65),
                Role::Shop if self.door.is_some() => (6., 4.4),
                Role::Workshop => (5., 2.8),
                _ => (7., 2.4),
            };
            // Leave a solid bay for the pictogram on the right of a public entrance.
            let signed =
                self.door.is_some_and(|(x, _)| mid > x) && self.role != Role::Home && span > 9.;
            let span = if signed { span - 4. } else { span };
            let mid = if signed { mid - 2. } else { mid };
            let count = (span / spacing).round().max(1.) as usize;
            let bay = span / count as f32;
            let width = (bay * 0.72).min(self.length / 3.).min(max_width);
            for i in 0..count {
                let x = mid - span / 2. + (i as f32 + 0.5) * bay;
                panes.push((x, width));
            }
        }
        panes
    }

    fn mesh(&self, paint: u32, finish: crate::cladding::Finish, h: f32, hung: Option<Soup>) -> Mesh {
        let mut wall = Blocks::default();
        // Whatever the household has hung on this wall leaves with it.
        if let Some(hung) = hung {
            wall.0.append(hung, Vec3::ZERO, Quat::IDENTITY);
        }
        for (x, w) in self.runs() {
            let mut clad = style::color(paint).to_linear().to_f32_array();
            clad[3] = finish.tag();
            wall.0.boxed(
                Vec3::new(x, h / 2., 0.04),
                Vec3::new(w, h, 0.32) * 0.5,
                Quat::IDENTITY,
                clad,
            );
            wall.add(0x67655f, x, 0.26, 0.22, w, 0.52, 0.12);
            wall.add(LIMEWASH, x, h / 2., -0.16, w, h, 0.08);
            wall.add(0x897c68, x, 0.32, -0.23, w, 0.34, 0.07);
            if let Some(dado) = self.dado {
                wall.add(dado, x, 0.79, -0.205, w, 0.6, 0.02);
                wall.add(0x4b5148, x, 1.105, -0.21, w, 0.05, 0.03);
            }
            wall.add(WALL_CAP, x, h, -0.01, w, 0.14, 0.52);
        }
        for (x, w) in self.windows() {
            let sides: &[f32] = if self.authored_window {
                &[-1.]
            } else {
                &[-1., 1.]
            };
            for &side in sides {
                wall.add(TRIM, x, 2.06, side * 0.22, w, 1.82, 0.08);
                wall.add(0x56737a, x, 2.06, side * 0.27, w - 0.3, 1.52, 0.06);
                wall.add(TRIM, x, 2.06, side * 0.32, 0.09, 1.52, 0.05);
                wall.add(TRIM, x, 2.31, side * 0.32, w - 0.3, 0.09, 0.05);
                wall.add(TRIM, x, 1.13, side * 0.31, w + 0.18, 0.13, 0.3);
            }
        }
        wall.0.mesh()
    }
}

#[derive(Default)]
struct Blocks(Soup);

impl Blocks {
    fn add(&mut self, c: u32, x: f32, y: f32, z: f32, w: f32, h: f32, l: f32) {
        self.0.boxed(
            Vec3::new(x, y, z),
            Vec3::new(w, h, l) * 0.5,
            Quat::IDENTITY,
            style::color(c).to_linear().to_f32_array(),
        );
    }
}

pub(crate) const FLOOR: f32 = 0.19;

pub fn home_door(d: &Content, j: usize) -> bool {
    Role::of(d, j) == Role::Home && door_width(d, j) == 3.
}

/// A repair shop's floor: a poured slab in bays, trowelled smooth and
/// long since stained, with the pour joints showing.
fn slab(room: &mut Blocks, size: Vec2) {
    const SLABS: [u32; 5] = [0x8f8d86, 0x959289, 0x8a8880, 0x98958d, 0x908c82];
    room.add(0x5f5d58, 0., 0.09, 0., size.x, 0.14, size.y);
    let (nx, nz) = ((size.x / 4.).round() as usize, (size.y / 3.6).round() as usize);
    let (px, pz) = (size.x / nx as f32, size.y / nz as f32);
    for i in 0..nx {
        for k in 0..nz {
            room.add(
                SLABS[(i * 7 + k * 3 + i * k) % SLABS.len()],
                -size.x / 2. + (i as f32 + 0.5) * px,
                FLOOR - 0.02,
                -size.y / 2. + (k as f32 + 0.5) * pz,
                px - 0.04,
                0.04,
                pz - 0.04,
            );
        }
    }
}

/// Unbroken dark decking under staggered courses. Only the loft leaves
/// an opening, directly above the 2 m staircase in scene::setup.
fn floor(room: &mut Blocks, size: Vec2, loft: bool, home: bool) {
    let boards = if home {
        style::HOME_BOARDS
    } else {
        style::WORN_BOARDS
    };
    let mut deck = |x: f32, z: f32, w: f32, l: f32| {
        room.add(0x685646, x, 0.09, z, w, 0.14, l);
        let rows = (l / 0.72).ceil() as usize;
        let pitch = l / rows as f32;
        for row in 0..rows {
            let mut left = 0.;
            let mut end = 3. + ((row * 3) % 5) as f32;
            let mut k = row;
            while left < w {
                if end > w - 1. {
                    end = w;
                }
                let c = boards[(k * 3 + row / 3) % boards.len()];
                room.add(
                    c,
                    x + (left + end - w) * 0.5,
                    FLOOR - 0.02,
                    z - l / 2. + (row as f32 + 0.5) * pitch,
                    end - left - 0.025,
                    0.04,
                    pitch - 0.025,
                );
                left = end;
                end += 6.;
                k += 1;
            }
        }
    };
    let (w, l) = (size.x, size.y);
    if loft {
        for s in [-1., 1.] {
            deck(s * (w + 2.4) / 4., 0., (w - 2.4) / 2., l);
            deck(0., s * (l + 8.) / 4., 2.4, (l - 8.) / 2.);
        }
    } else {
        deck(0., 0., w, l);
    }
    if home {
        // A woven mat under the chairs, clear of the door swing.
        let t = furniture::home_table(size);
        room.add(0x65797a, t.x, FLOOR + 0.012, t.y, 5.6, 0.024, 4.6);
        for sign in [-1., 1.] {
            for offset in [2.33, 2.55] {
                room.add(
                    0xceb78c,
                    t.x + sign * offset,
                    FLOOR + 0.03,
                    t.y,
                    0.09,
                    0.015,
                    4.6,
                );
            }
        }
    }
}


pub fn build(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut clads: ResMut<Assets<crate::cladding::CladMaterial>>,
    feed: Res<Feed>,
    assets: Option<Res<AssetServer>>,
) {
    let d = &feed.data;
    let mut cladding = std::collections::HashMap::new();
    let matte = materials.add(StandardMaterial {
        perceptual_roughness: 0.9,
        ..default()
    });
    let needle = materials.add(StandardMaterial {
        base_color: Color::srgb_u8(0xa8, 0x32, 0x2c),
        perceptual_roughness: 0.6,
        ..default()
    });
    let mut kept = Vec::new();
    for (j, r) in d.rooms.iter().enumerate() {
        if r.outdoor || r.building == "outside" {
            continue;
        }
        let q = facing(d, j);
        // A home is dressed for the people who live in it.
        let faces = faces(d, j);
        let mut order = [0, 1, 2, 3];
        let seen = |side: usize| (q * faces[side].rotation * Vec3::Z).dot(crate::belongings::VIEW);
        order.sort_by(|&a, &b| seen(b).total_cmp(&seen(a)));
        let decor = crate::belongings::furnish(d, j, &faces, order);
        kept.extend(decor.things.into_iter().map(|mut thing| {
            thing.at = center(r) + q * thing.at;
            (j, thing)
        }));
        let mut hung = decor.walls.map(Some);
        let role = Role::of(d, j);
        let (finish, wear) = role.cladding(&r.town, &r.building);
        let step = (wear * 6.) as u8;
        let clad = cladding
            .entry(step)
            .or_insert_with(|| {
                clads.add(crate::cladding::material(
                    Color::WHITE,
                    crate::cladding::Finish::Plain,
                    step as f32 / 6.,
                ))
            })
            .clone();
        let mut spawn = |mesh: Mesh, at: Vec3, rotation: Quat, wall: Option<Wall>| {
            let mut entity = commands.spawn((
                Mesh3d(meshes.add(mesh)),
                Transform::from_translation(center(r) + q * at).with_rotation(q * rotation),
                Part {
                    room: j,
                    roof: false,
                    wall: wall.is_some(),
                },
            ));
            if let Some(wall) = wall {
                entity.insert((wall, MeshMaterial3d(clad.clone())));
            } else {
                entity.insert(MeshMaterial3d(matte.clone()));
            }
            entity.id()
        };
        let paint = role.finishes(j, &r.town, &r.building).0;
        let open = open_station(d, j);
        let mut windows = Vec::new();
        for (side, mut wall) in walls(d, j)
            .into_iter()
            .enumerate()
            .filter(|(side, _)| !open && wall_built(&r.key, *side))
        {
            wall.authored_window = assets.is_some() && wall.role == Role::Home;
            let panes = if wall.authored_window {
                wall.windows()
            } else {
                Vec::new()
            };
            let entity = spawn(
                wall.mesh(paint, finish, wall_height(d, j), hung[side].take()),
                wall.at,
                wall.rotation,
                Some(wall),
            );
            windows.extend(panes.into_iter().map(|(x, width)| (entity, x, width)));
        }
        let kind = furniture::kind(d, j);
        let size = Vec2::new(r.width as f32, r.depth as f32);
        let mut room = Blocks::default();
        if !open {
            if matches!(kind, furniture::Kind::Workshop(..)) {
                slab(&mut room, size);
            } else {
                floor(
                    &mut room,
                    size,
                    r.z > 0.,
                    matches!(kind, furniture::Kind::Home(..)),
                );
            }
        }
        if light_cottage_annex(&r.key) {
            // Keep the jambs and threshold visible when the wall cuts away.
            let z = size.y / 2.;
            for side in [-1., 1.] {
                room.add(TRIM, r.door_x as f32 + side * 1.5, 1.6, z, 0.18, 2.8, 0.46);
            }
            room.add(TRIM, r.door_x as f32, 3., z, 3.18, 0.18, 0.46);
            room.add(TRIM, r.door_x as f32, FLOOR, z, 3., 0.06, 0.46);
        }
        if bay(d, j) {
            cradle(&mut room);
        }
        let mut models = Vec::new();
        let fixtures = if r.key == "kitt-boatshed" {
            // The landing-side threshold feeds a central roller bed. Keep
            // the net frame and gear store outside the sweep of the hull.
            for x in [-1.1, 1.1] {
                room.add(0x6b4f36, x, FLOOR + 0.10, 4.0, 0.22, 0.20, 13.);
            }
            for z in [-2., 0., 2., 4., 6., 8., 10.] {
                room.add(0x667278, 0., FLOOR + 0.22, z, 2.6, 0.18, 0.28);
            }
            for x in [-13., -10.] {
                room.add(0x6b4f36, x, FLOOR + 1.1, -8., 2.8, 2.2, 0.85);
                for y in [0.55, 1.1, 1.65] {
                    room.add(TRIM, x, FLOOR + y, -7.55, 2.6, 0.07, 0.12);
                }
            }
            Vec::new()
        } else {
            furniture::layout(kind, size)
        };
        // A cold store's fridge is the authored appliance; a home without
        // one keeps a larder cupboard in its place, and a café nothing.
        let cold = feed.view.cold_stores.get(j).is_some_and(Option::is_some);
        if let furniture::Kind::Home(beds, _) = kind
            && let Some(plan) = furniture::bedroom(size, beds)
        {
            // The bedroom doorway's head, and its curtain drawn back to
            // the right-hand post.
            let jamb = furniture::BEDROOM_DOOR / 2.;
            room.add(0x74503d, 0., FLOOR + 2.5, plan.front, 2. * jamb + 0.28, 0.12, 0.08);
            room.add(0x8a5a50, jamb - 0.1, FLOOR + 1.5, plan.front - 0.07, 0.2, 1.9, 0.07);
            room.add(0xc4ac7c, jamb - 0.1, FLOOR + 1.35, plan.front - 0.07, 0.22, 0.06, 0.08);
        }
        for piece in fixtures {
            if !cold
                && !matches!(kind, furniture::Kind::Home(..))
                && piece.fridge_scene().is_some()
            {
                continue;
            }
            if let Some(server) = &assets
                && let Some((path, local)) = piece
                    .shop_shelf_scene(&r.key)
                    .or_else(|| piece.appliance_scene())
                    .or_else(|| piece.fridge_scene().filter(|_| cold))
                    .or_else(|| piece.smoker_scene())
                    .or_else(|| piece.smokehouse_rack_scene())
                    .or_else(|| piece.console_scene())
                    .or_else(|| piece.wash_house_scene())
            {
                models.push((server.load(path), local));
                if let Some((c, at, size)) = piece.flue_rise() {
                    room.add(c, at.x, at.y + FLOOR, at.z, size.x, size.y, size.z);
                }
                continue;
            }
            if let Some(server) = &assets
                && let Some((path, local)) = piece.repair_vise_scene()
            {
                models.push((server.load(path), local));
            }
            piece.blocks(|c, at, size| {
                let p = at + FLOOR * Vec3::Y;
                room.add(c, p.x, p.y, p.z, size.x, size.y, size.z);
            });
        }
        if let furniture::Kind::Workshop(door_x, forge) = kind {
            crate::workshop_floor::marks(size, |c, at, size| {
                room.add(c, at.x, at.y + FLOOR, at.z, size.x, size.y, size.z);
            });
            if let Some(server) = &assets {
                for prop in crate::workshop_floor::props(size, door_x, forge) {
                    let (path, local) = prop.scene();
                    models.push((server.load(path), local));
                }
            }
        }
        room.0.append(decor.floor, Vec3::ZERO, Quat::IDENTITY);
        spawn(room.0.mesh(), Vec3::ZERO, Quat::IDENTITY, None);
        if let Some(server) = &assets {
            let window = server.load("models/tango/home/home_window.glb#Scene0");
            for (wall, x, width) in windows {
                commands.spawn((
                    SceneRoot(window.clone()),
                    Transform::from_xyz(x, 1.45, 0.25).with_scale(Vec3::new(width, 1., 1.)),
                    ChildOf(wall),
                ));
            }
            if home_door(d, j) && !light_cottage_annex(&r.key) {
                // The model's step shifts its origin 0.27 m out from the jambs.
                let at = Vec3::new(r.door_x as f32, 0., size.y / 2. + 0.27);
                commands.spawn((
                    SceneRoot(server.load("models/tango/home/home_door.glb#Scene0")),
                    Transform::from_translation(center(r) + q * at).with_rotation(q),
                    HomeDoor,
                    Part {
                        room: j,
                        roof: false,
                        wall: true,
                    },
                ));
                models.extend(
                    furniture::home_fixtures(size, r.door_x as f32)
                        .map(|fixture| (server.load(fixture.model), fixture.pose)),
                );
            }
        }
        for (scene, local) in models {
            commands.spawn((
                SceneRoot(scene),
                Transform::from_translation(center(r) + q * (local.translation + FLOOR * Vec3::Y))
                    .with_rotation(q * local.rotation)
                    .with_scale(local.scale),
                Visibility::Inherited,
                Part {
                    room: j,
                    roof: false,
                    wall: false,
                },
            ));
        }
        // The console's wind dial is flat paint; a live needle over it turns
        // with the same wind the mast's sock shows (`landmark::WindDial`).
        if let Some((_, console)) = furniture::layout(kind, size)
            .into_iter()
            .find_map(|piece| piece.console_scene())
        {
            let dial = console.transform_point(furniture::CONSOLE_WIND_DIAL + Vec3::Z * 0.012);
            let length = 0.1 * console.scale.y;
            commands
                .spawn((
                    crate::landmark::WindDial(q * console.rotation),
                    Transform::from_translation(center(r) + q * (dial + FLOOR * Vec3::Y))
                        .with_rotation(q * console.rotation),
                    Visibility::Inherited,
                    Part {
                        room: j,
                        roof: false,
                        wall: false,
                    },
                ))
                .with_children(|pivot| {
                    pivot.spawn((
                        Mesh3d(meshes.add(Cuboid::new(0.025, length, 0.012))),
                        MeshMaterial3d(needle.clone()),
                        Transform::from_xyz(0., length / 2., 0.),
                    ));
                });
        }
    }
    crate::belongings::list(&kept);
    commands.insert_resource(crate::belongings::Kept(kept));
}
