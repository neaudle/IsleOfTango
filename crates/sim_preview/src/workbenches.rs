//! Two trades read from what their hands are on: the Reach relay yard's
//! cable stand, where salvaged cable is spliced and piles up waiting to be
//! hauled, and the Reach cooperative's net loft, where that cable is worked
//! into nets. The two stations sit on one real supply line: the yard's pile
//! is the cable it has salvaged (`ResourceStock::gathered`), the loft's coils
//! are what has been hauled into the cooperative store (`stored`), and a haul
//! between them is the kernel's own `Payload::Haul`.
//!
//! Nothing here is decided in the preview. A station's worker is the
//! resident the kernel has at that duty in that room (at the loft, only while
//! there is cable on the pegs to pull); the hand-over-hand pull or the splice
//! is drawn only for them, only while they are there. The
//! staged material shows only while the stock exists, and a stopped station
//! says why from the same reading the kernel asks its fetches on
//! (`Sim::bench_waiting_on`).
use std::f32::consts::{FRAC_PI_2, PI};

use bevy::gltf::GltfAssetLabel;
use bevy::prelude::*;
use sim_core::{Act, Content, Id, Leg, Payload, Sim};

use crate::{
    Feed,
    bridge::Pose,
    interior::FLOOR,
    scene::{Figure, Part, center, color, facing},
};

/// Which station a resident is working at.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Trade {
    /// The relay yard's splicing stand and its pile of salvaged drums.
    CableStand,
    /// The cooperative's net loft frame and its cable coils.
    NetLoft,
    ShedNet,
}

struct Spec {
    trade: Trade,
    room: &'static str,
    /// The duty that puts a resident at the station.
    duty: &'static str,
    input: &'static str,
}

const SPECS: [Spec; 2] = [
    Spec {
        trade: Trade::CableStand,
        room: "reach-relay-yard",
        duty: "reach-relay-yard-splice",
        input: "salvaged-cable",
    },
    Spec {
        trade: Trade::NetLoft,
        room: "reach-cooperative",
        duty: "reach-cooperative-nets",
        input: "salvaged-cable",
    },
];

/// Room-local floor points (x across, z toward the door): the station's
/// centre, where its worker stands facing it (toward -z), and the staging
/// spot for its material. Clear of the back-wall benches, the side desks and
/// the rounds and carry routes `activity::station` walks.
const STATION: Vec2 = Vec2::new(4.5, 0.);
const STAND_Z: f32 = 1.3;
pub(crate) const NEEDLE_COVE: &str = "bay-needle-cove-shed";

pub(crate) fn stitching(d: &Content, pose: &Pose) -> bool {
    pose.bench == Some(Trade::ShedNet) && d.rooms[pose.room].key == NEEDLE_COVE
}

fn station_x(trade: Trade) -> f32 {
    if trade == Trade::ShedNet {
        9.
    } else {
        STATION.x
    }
}
const STAGE: Vec2 = Vec2::new(7.6, 0.2);
/// How many coils or drums can stand on a staging spot.
const STAGED: usize = 4;
/// One delivery adds up to a drum-sized coil to the visible stack.
const COIL_KG: usize = 12;
/// How long a haul from the yard stays news at both stations, minutes.
const HAUL_NEWS: u64 = 360;

/// One station as the kernel has it this minute.
#[derive(Clone, Debug)]
pub struct Bench {
    pub trade: Trade,
    pub room: Id,
    /// The material the station works, as a resource ordinal.
    pub input: Id,
    /// The resident working the station now.
    pub worker: Option<Id>,
    /// Kilograms of the material staged at the station.
    pub stock_kg: usize,
    /// Kilograms that fill the staging spot.
    pub full_kg: usize,
    /// What a bench in the room cannot be worked for: the material and how
    /// many kilograms it is short.
    pub waiting: Option<(Id, usize)>,
    /// The cooperative store has no room, so the yard's pile cannot go.
    pub store_full: bool,
    /// The latest haul of the material from the yard: who, how many kg, when.
    pub haul: Option<(Id, usize, u64)>,
    /// Residents walking a lifted load to this room: who, what, how many kg.
    pub incoming: Vec<(Id, Id, usize)>,
}

impl Bench {
    /// How many coils or drums stand on the staging spot.
    pub fn staged(&self) -> usize {
        if self.stock_kg == 0 {
            0
        } else {
            (self.stock_kg * STAGED)
                .div_ceil(self.full_kg.max(1))
                .clamp(1, STAGED)
        }
    }
}

/// Read both stations from the kernel.
pub fn read(s: &Sim) -> Vec<Bench> {
    let d = &s.state().data;
    let now = s.state().clock.now;
    SPECS
        .iter()
        .filter_map(|spec| {
            let room = d.rooms.iter().position(|r| r.key == spec.room)?;
            let duty = d.duties.iter().position(|x| x.key == spec.duty)?;
            let input = d.resources.iter().position(|r| r.key == spec.input)?;
            let resource = &d.resources[input];
            let stock = &s.state().resources[input];
            let staff: Vec<Id> = d
                .people
                .iter()
                .filter(|p| p.job == room)
                .map(|p| p.id)
                .collect();
            let (stock_kg, full_kg) = match spec.trade {
                // What the yard has salvaged and not yet hauled; the yard
                // stops gathering at ten harvests' worth (`FIELD_FULL`).
                Trade::ShedNet => unreachable!("shed nets do not draw from the cable store"),
                Trade::CableStand => (stock.gathered, resource.take * 10),
                Trade::NetLoft => (stock.stored, COIL_KG * STAGED),
            };
            // A shift already at the frame can run out of cable before its
            // next duty choice, so the animation still reads the live store.
            let workable = spec.trade != Trade::NetLoft || stock_kg > 0;
            let worker = staff.iter().copied().filter(|_| workable).find(|&i| {
                let a = s.get(i);
                a.act == Act::Work && a.room == room && a.duty == Some(duty)
            });
            let waiting = match spec.trade {
                Trade::NetLoft => staff
                    .iter()
                    .find_map(|&i| s.bench_waiting_on(i))
                    .map(|(_, material, kg)| (material, kg)),
                Trade::CableStand | Trade::ShedNet => None,
            };
            let store_full = resource
                .storage_capacity
                .is_some_and(|capacity| stock.stored >= capacity);
            let haul = s
                .state()
                .events
                .iter()
                .rev()
                .take_while(|e| e.time + HAUL_NEWS >= now)
                .find_map(|e| match e.payload {
                    Payload::Haul { resource, kg, .. } if resource == input => {
                        Some((e.actor, kg, e.time))
                    }
                    _ => None,
                });
            let incoming = d
                .people
                .iter()
                .filter_map(|p| {
                    let c = s.get(p.id).carried.as_ref()?;
                    (c.to == room && c.lifted != u64::MAX).then_some((p.id, c.resource, c.kg))
                })
                .collect();
            Some(Bench {
                trade: spec.trade,
                room,
                input,
                worker,
                stock_kg,
                full_kg,
                waiting,
                store_full,
                haul,
                incoming,
            })
        })
        .collect()
}

/// Mark the workers using the fixtures. Lifted material is read in the bridge.
pub fn dress(d: &Content, benches: &[Bench], poses: &mut [Pose]) {
    for pose in poses.iter_mut() {
        if pose.act == Act::Work
            && d.rooms[pose.room].key == "kitt-boatshed"
            && pose
                .duty
                .is_some_and(|duty| d.duties[duty].key == "kitt-boatshed-mend")
        {
            pose.bench = Some(Trade::ShedNet);
        }
    }
    for bench in benches {
        if let Some(i) = bench.worker {
            poses[i].bench = Some(bench.trade);
        }
    }
}

/// Connect the outdoor footpath to the props at each end of a drum haul.
pub fn haul_leg(d: &Content, pose: &Pose, leg: &Leg) -> Option<Leg> {
    let (yard, loft) = pose.cable_haul?;
    let local = |room, x, z, height| {
        let at = center(&d.rooms[room]) + facing(d, room) * Vec3::new(x, height, z);
        [at.x as f64, at.z as f64, at.y as f64]
    };
    if pose.room == yard {
        let mut points = vec![
            local(yard, STAGE.x, STAGE.y + 1.6, 0.),
            local(yard, STAGE.x, 3., 0.),
            local(yard, 0., 3., 0.),
        ];
        points.extend_from_slice(leg.points());
        Some(Leg::new(points))
    } else if pose.target == loft {
        let mut points = leg.points().to_vec();
        // Turn off the door approach before it reaches the middle of the room.
        points.pop();
        points.push(local(loft, STAGE.x, 7., FLOOR));
        points.push(local(loft, STAGE.x, STAGE.y + 1.25, FLOOR));
        Some(Leg::new(points))
    } else {
        None
    }
}

/// Where a station's worker stands and the heading they face (kernel
/// convention, as `activity::station` returns it).
pub fn stand(d: &Content, room: Id, trade: Trade) -> (Vec3, f64) {
    let r = &d.rooms[room];
    // The stitch rig reaches the tear from this offset on the frame's +Z face.
    let offset = if r.key == NEEDLE_COVE {
        Vec3::new(0.48, 0., 0.62)
    } else {
        Vec3::new(0., 0., STAND_Z)
    };
    let at = center(r) + facing(d, room) * (Vec3::X * station_x(trade) + offset);
    // Facing local -z is the room's yaw plus pi in the preview's frame.
    let face = d.yaw(room) as f32 + PI;
    (at, std::f64::consts::FRAC_PI_2 - face as f64)
}

/// Shoulder angle at a station: hand over hand on the net, or both hands
/// close in at the splice, the right one working the fid.
pub fn arm(trade: Trade, side: f32, now: f32) -> f32 {
    match trade {
        Trade::NetLoft | Trade::ShedNet => -2.05 + 0.5 * (now * 2.2 + side * FRAC_PI_2).sin(),
        Trade::CableStand if side > 0. => -1.2 + 0.3 * (now * 5.).sin().max(-0.4),
        Trade::CableStand => -1.0 + 0.06 * (now * 2.).sin(),
    }
}

/// A plain-language name and status line for a station.
pub fn caption(d: &Content, b: &Bench) -> (String, String) {
    let name = |i: Id| d.people[i].name.as_str();
    let material = &d.resources[b.input].name;
    let title = match b.trade {
        Trade::CableStand => "Relay yard · cable stand",
        Trade::NetLoft => "Cooperative · net loft",
        Trade::ShedNet => "Boat shed · net frame",
    }
    .to_string();
    let haul = b.haul.map(|(who, kg, _)| (name(who), kg));
    let status = match (b.trade, b.worker) {
        (Trade::ShedNet, worker) => worker.map_or_else(
            || "Net frame idle".to_string(),
            |i| format!("{} is mending the net", name(i)),
        ),
        (Trade::NetLoft, Some(i)) => {
            format!(
                "{} is pulling a net across the frame · {} kg {material} on the pegs",
                name(i),
                b.stock_kg
            )
        }
        (Trade::CableStand, Some(i)) => {
            format!(
                "{} is splicing cable · {} kg salvaged, waiting to go",
                name(i),
                b.stock_kg
            )
        }
        (Trade::NetLoft, None) => {
            if let Some(&(who, what, kg)) = b.incoming.first() {
                format!(
                    "{} is bringing {kg} kg {}",
                    name(who),
                    d.resources[what].name
                )
            } else if let Some((what, kg)) = b.waiting {
                format!(
                    "Frame stopped · waiting for {}, {kg} kg short",
                    d.resources[what].name
                )
            } else if b.stock_kg == 0 {
                format!("Frame stopped · no {material} on the pegs")
            } else if let Some((who, kg)) = haul {
                format!("{who} hauled {kg} kg {material} in from the yard")
            } else {
                format!("Frame idle · {} kg {material} on the pegs", b.stock_kg)
            }
        }
        (Trade::CableStand, None) => {
            if b.store_full && b.stock_kg > 0 {
                format!(
                    "Stand stopped · cooperative store full, {} kg can't go",
                    b.stock_kg
                )
            } else if let Some((who, kg)) = haul {
                format!("{who} hauled {kg} kg {material} to the cooperative")
            } else if b.stock_kg == 0 {
                "Stand stopped · no salvaged cable in the yard".into()
            } else {
                format!(
                    "Stand empty · {} kg salvaged, waiting to be hauled",
                    b.stock_kg
                )
            }
        }
    };
    (title, status)
}

/// What a station piece does with the state.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    /// The frame or stand itself: always there.
    Fixture,
    /// Work in hand on the station: only while its worker is at it.
    Handled,
    /// The k-th coil or drum on the staging spot.
    Staged(usize),
}

#[derive(Component)]
pub struct Piece {
    room: Id,
    trade: Trade,
    role: Role,
}

/// The net panel or the turning cable loop, moved while worked.
#[derive(Component)]
pub struct Moving(Trade, Id);

/// Material in a resident's arms, a child of their figure.
#[derive(Component)]
pub struct Load {
    person: usize,
    resource: usize,
}

fn paint(materials: &mut Assets<StandardMaterial>, c: u32) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial {
        base_color: color(c),
        perceptual_roughness: 0.9,
        ..default()
    })
}

const TIMBER: u32 = 0x6b4f36;
const NET: u32 = 0x528b7c;
const FLOAT: u32 = 0xd9662f;
const CABLE: u32 = 0x2b2d31;
const DRUM: u32 = 0x9a6b3f;
const STEEL: u32 = 0x7d8a92;

pub fn build(
    mut commands: Commands,
    feed: Res<Feed>,
    server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let d = &feed.data;
    let timber = paint(&mut materials, TIMBER);
    let net = paint(&mut materials, NET);
    let float = paint(&mut materials, FLOAT);
    let cable = paint(&mut materials, CABLE);
    let drum = paint(&mut materials, DRUM);
    let steel = paint(&mut materials, STEEL);
    for (key, trade) in SPECS.iter().map(|spec| (spec.room, spec.trade)).chain([
        ("kitt-boatshed", Trade::ShedNet),
        (NEEDLE_COVE, Trade::ShedNet),
    ]) {
        let Some(j) = d.rooms.iter().position(|r| r.key == key) else {
            continue;
        };
        let room = &d.rooms[j];
        let mut at = center(room);
        at.y += if room.building == "outside" {
            (feed.ground.kernel.height(at.x as f64, at.z as f64) as f32).max(0.)
        } else {
            FLOOR
        };
        // The cutaway drives the root's visibility, the state each piece's.
        let root = commands
            .spawn((
                Transform::from_translation(at).with_rotation(facing(d, j)),
                Visibility::Inherited,
                Part {
                    room: j,
                    roof: false,
                    wall: false,
                },
            ))
            .id();
        let station = Vec3::new(station_x(trade), 0., STATION.y);
        let stage = Vec3::new(STAGE.x, 0., STAGE.y);
        if key == NEEDLE_COVE {
            let path = "models/tango/workshop/needle_cove_net_frame.glb";
            // The export keeps the timber and the net in separate meshes.
            for (mesh, count, first_material, role) in
                [(0, 12, 0, Role::Fixture), (1, 6, 12, Role::Handled)]
            {
                let piece = commands
                    .spawn((
                        Transform::from_translation(station),
                        Visibility::Hidden,
                        Piece {
                            room: j,
                            trade,
                            role,
                        },
                        ChildOf(root),
                    ))
                    .id();
                commands.entity(piece).with_children(|parent| {
                    for primitive in 0..count {
                        parent.spawn((
                            Mesh3d(server.load(
                                GltfAssetLabel::Primitive { mesh, primitive }.from_asset(path),
                            )),
                            MeshMaterial3d::<StandardMaterial>(
                                server.load(
                                    GltfAssetLabel::Material {
                                        index: first_material + primitive,
                                        is_scale_inverted: false,
                                    }
                                    .from_asset(path),
                                ),
                            ),
                        ));
                    }
                });
            }
            continue;
        }
        // Fixed timber and steel, there whenever the station is.
        let mut fixture = |size: Vec3, at: Vec3, m: &Handle<StandardMaterial>| {
            commands.spawn((
                Mesh3d(meshes.add(Cuboid::from_size(size))),
                MeshMaterial3d(m.clone()),
                Transform::from_translation(at),
                Visibility::Hidden,
                Piece {
                    room: j,
                    trade,
                    role: Role::Fixture,
                },
                ChildOf(root),
            ));
        };
        match trade {
            Trade::NetLoft | Trade::ShedNet => {
                // Two posts, a head beam and a foot rail: a frame 3.2 m wide
                // and 2.5 m high that reads at yard zoom.
                for side in [-1.6, 1.6] {
                    fixture(
                        Vec3::new(0.14, 2.5, 0.14),
                        station + Vec3::new(side, 1.25, 0.),
                        &timber,
                    );
                }
                fixture(Vec3::new(3.5, 0.14, 0.16), station + Vec3::Y * 2.5, &timber);
                fixture(Vec3::new(3.3, 0.08, 0.1), station + Vec3::Y * 0.35, &timber);
            }
            Trade::CableStand => {
                // A trestle with an axle across it, and a short splicing
                // board in front of it.
                for side in [-0.9, 0.9] {
                    fixture(
                        Vec3::new(0.12, 1.1, 0.5),
                        station + Vec3::new(side, 0.55, -0.2),
                        &timber,
                    );
                }
                fixture(
                    Vec3::new(2.0, 0.08, 0.08),
                    station + Vec3::new(0., 1.05, -0.2),
                    &steel,
                );
                fixture(
                    Vec3::new(1.6, 0.08, 0.5),
                    station + Vec3::new(0., 0.9, 0.45),
                    &timber,
                );
            }
        }
        match trade {
            Trade::NetLoft | Trade::ShedNet => {
                // The net being worked: a mesh of cord hung from the head
                // beam, with a float line along its top.
                let panel = commands
                    .spawn((
                        Transform::from_translation(station + Vec3::new(0., 1.4, 0.06)),
                        Visibility::Hidden,
                        Piece {
                            room: j,
                            trade,
                            role: Role::Handled,
                        },
                        Moving(trade, j),
                        ChildOf(root),
                    ))
                    .id();
                let mut cords = Vec::new();
                for k in 0..9 {
                    let x = -1.4 + k as f32 * 0.35;
                    cords.push((Vec3::new(0.055, 2.0, 0.055), Vec3::new(x, 0., 0.), &net));
                }
                for k in 0..6 {
                    let y = -0.95 + k as f32 * 0.38;
                    cords.push((Vec3::new(2.9, 0.055, 0.055), Vec3::new(0., y, 0.), &net));
                }
                for k in 0..5 {
                    let x = -1.2 + k as f32 * 0.6;
                    cords.push((Vec3::splat(0.16), Vec3::new(x, 1.0, 0.04), &float));
                }
                for (size, local, m) in cords {
                    commands.spawn((
                        Mesh3d(meshes.add(Cuboid::from_size(size))),
                        MeshMaterial3d(m.clone()),
                        Transform::from_translation(local),
                        ChildOf(panel),
                    ));
                }
                // Coils of salvaged cable on the staging spot, one per
                // quarter of the cooperative's store.
                for k in 0..STAGED {
                    commands.spawn((
                        Mesh3d(meshes.add(Torus::new(0.18, 0.42))),
                        MeshMaterial3d(cable.clone()),
                        Transform::from_translation(stage + Vec3::Y * (0.12 + k as f32 * 0.24)),
                        Visibility::Hidden,
                        Piece {
                            room: j,
                            trade,
                            role: Role::Staged(k),
                        },
                        ChildOf(root),
                    ));
                }
            }
            Trade::CableStand => {
                // The cable being spliced: a loop on the axle that turns
                // while it is worked.
                commands.spawn((
                    Mesh3d(meshes.add(Torus::new(0.22, 0.5))),
                    MeshMaterial3d(cable.clone()),
                    Transform::from_translation(station + Vec3::new(0., 1.05, -0.2))
                        .with_rotation(Quat::from_rotation_z(FRAC_PI_2)),
                    Visibility::Hidden,
                    Piece {
                        room: j,
                        trade,
                        role: Role::Handled,
                    },
                    Moving(trade, j),
                    ChildOf(root),
                ));
                // The splice is on the board, where the worker reaches.
                commands.spawn((
                    Mesh3d(meshes.add(Cuboid::new(0.95, 0.07, 0.07))),
                    MeshMaterial3d(cable.clone()),
                    Transform::from_translation(station + Vec3::new(0., 0.975, 0.5)),
                    Visibility::Hidden,
                    Piece {
                        room: j,
                        trade,
                        role: Role::Handled,
                    },
                    ChildOf(root),
                ));
                // Salvaged drums standing on their rims, waiting to be hauled.
                for k in 0..STAGED {
                    commands.spawn((
                        Mesh3d(meshes.add(Cylinder::new(0.5, 0.45))),
                        MeshMaterial3d(drum.clone()),
                        Transform::from_translation(
                            stage + Vec3::new(0., 0.5, -1.2 + k as f32 * 0.8),
                        )
                        .with_rotation(Quat::from_rotation_x(FRAC_PI_2)),
                        Visibility::Hidden,
                        Piece {
                            room: j,
                            trade,
                            role: Role::Staged(k),
                        },
                        ChildOf(root),
                    ));
                }
            }
        }
    }
}

/// Show what each station holds this minute and move the work in hand.
pub fn show(
    feed: Res<Feed>,
    mut pieces: Query<(&Piece, &mut Visibility)>,
    mut moving: Query<(&Moving, &mut Transform)>,
) {
    let benches = &feed.view.workbenches;
    let bench = |trade: Trade| benches.iter().find(|b| b.trade == trade);
    let working = |trade, room| {
        if trade == Trade::ShedNet {
            feed.view
                .poses
                .iter()
                .any(|pose| pose.room == room && pose.bench == Some(trade))
        } else {
            bench(trade).is_some_and(|b| b.worker.is_some())
        }
    };
    for (piece, mut vis) in &mut pieces {
        let on = match piece.role {
            Role::Fixture => piece.trade == Trade::ShedNet || bench(piece.trade).is_some(),
            Role::Handled => working(piece.trade, piece.room),
            Role::Staged(k) => bench(piece.trade).is_some_and(|b| k < b.staged()),
        };
        vis.set_if_neq(if on {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    let now = feed.view.visual_time() as f32;
    for (Moving(trade, room), mut tr) in &mut moving {
        if !working(*trade, *room) {
            continue;
        }
        let station = Vec3::new(station_x(*trade), 0., STATION.y);
        match trade {
            // Drawn across the frame a hand at a time, swinging as it goes.
            Trade::NetLoft | Trade::ShedNet => {
                tr.translation = station
                    + Vec3::new(
                        0.3 * (now * 1.1).sin(),
                        1.4,
                        0.06 + 0.05 * (now * 2.2).sin(),
                    );
                tr.rotation = Quat::from_rotation_x(0.06 * (now * 2.2).sin());
            }
            Trade::CableStand => {
                tr.rotation = Quat::from_rotation_x(now * 0.8) * Quat::from_rotation_z(FRAC_PI_2);
            }
        }
    }
}

/// Put staged material in the arms of the residents carrying it, and take it
/// away once it is put down.
pub fn carry_loads(
    mut commands: Commands,
    feed: Res<Feed>,
    figures: Query<(Entity, &Figure)>,
    mut loads: Query<(Entity, &Load, &mut Transform)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let poses = &feed.view.poses;
    let source = |i: usize| {
        let pose = poses.get(i)?;
        if feed
            .fleet
            .passenger(i)
            .is_some_and(|(s, _)| s.loads_stowed())
        {
            return None;
        }
        let laid_out = pose.road_patch.and_then(|patch| patch.laid_out());
        pose.load
            .or(laid_out)
            .map(|resource| (resource, laid_out.is_some()))
    };
    let location = |laid_out| {
        if laid_out {
            Vec3::new(0., 0.12, 0.7)
        } else {
            Vec3::new(0., 0.8, 0.38)
        }
    };
    let mut shown = vec![false; poses.len()];
    for (entity, load, mut transform) in &mut loads {
        let Some((_, laid_out)) =
            source(load.person).filter(|&(resource, _)| resource == load.resource)
        else {
            commands.entity(entity).despawn();
            continue;
        };
        transform.translation = location(laid_out);
        shown[load.person] = true;
    }
    for (root, Figure(i)) in &figures {
        let i = *i;
        let Some((resource, laid_out)) = source(i) else {
            continue;
        };
        if shown[i] {
            continue;
        }
        shown[i] = true;
        let key = feed.data.resources[resource].key.as_str();
        let (mesh, c, rotation) = match key {
            "salvaged-cable" => (
                meshes.add(Cylinder::new(0.26, 0.43)),
                CABLE,
                Quat::from_rotation_z(FRAC_PI_2),
            ),
            "driftwood" | "sorted-driftwood" => (
                meshes.add(Cuboid::new(1.35, 0.22, 0.28)),
                0xa37854,
                Quat::IDENTITY,
            ),
            "sailcloth" => (
                meshes.add(Cylinder::new(0.19, 0.85)),
                0x537f78,
                Quat::from_rotation_z(FRAC_PI_2),
            ),
            "basalt" => (
                meshes.add(Cuboid::new(0.4, 0.3, 0.3)),
                0x5d6166,
                Quat::IDENTITY,
            ),
            _ => (
                meshes.add(Cuboid::new(0.45, 0.35, 0.3)),
                0xb59a6a,
                Quat::IDENTITY,
            ),
        };
        let load = commands
            .spawn((
                Mesh3d(mesh),
                MeshMaterial3d(paint(&mut materials, c)),
                Transform::from_translation(location(laid_out)).with_rotation(rotation),
                Visibility::Inherited,
                Load {
                    person: i,
                    resource,
                },
            ))
            .id();
        commands.entity(root).add_child(load);
        if key == "salvaged-cable" {
            let rim = meshes.add(Cylinder::new(0.34, 0.065));
            let wood = paint(&mut materials, DRUM);
            for y in [-0.24, 0.24] {
                commands.spawn((
                    Mesh3d(rim.clone()),
                    MeshMaterial3d(wood.clone()),
                    Transform::from_xyz(0., y, 0.),
                    ChildOf(load),
                ));
            }
        }
    }
}

/// A feed at the first working minute the asked view shows: `net-loft`
/// (a net maker at the frame), `net-waiting` (the cooperative's cable store
/// emptied, the frame stopped) or `cable-stand` (a splicer at the yard).
/// Pair it with `--capture-room` for the station's room.
pub fn capture_feed(seed: u64, shot: &str) -> Option<Feed> {
    let want = match shot {
        "net-loft" | "net-waiting" => Trade::NetLoft,
        "cable-stand" => Trade::CableStand,
        _ => return None,
    };
    let mut sim = Sim::new(seed, sim_core::ISLAND);
    let mut alternate_worker = None;
    if shot == "net-waiting" {
        let (mut state, agents) = sim.snapshot();
        let cable = state
            .data
            .resources
            .iter()
            .position(|r| r.key == "salvaged-cable")?;
        // The store and the yard's pile are empty and the salvage site is
        // picked clean, so no haul refills the pegs before the shift.
        state.resources[cable].stored = 0;
        state.resources[cable].gathered = 0;
        state.resources[cable].source = 0;
        let maker = state.data.people.iter().find(|p| p.name == "Len Wu")?;
        let nets = state
            .data
            .duties
            .iter()
            .position(|d| d.key == "reach-cooperative-nets")?;
        alternate_worker = Some((maker.id, maker.job, nets));
        sim = Sim::restore(state, agents).ok()?;
    }
    for minute in (0..=14 * 1440).step_by(5) {
        sim.advance(minute);
        if !(8 * 60..17 * 60).contains(&(minute % 1440)) {
            continue;
        }
        let benches = read(&sim);
        let ready = benches.iter().find(|b| b.trade == want).is_some_and(|b| {
            if let Some((who, room, nets)) = alternate_worker {
                let agent = sim.get(who);
                b.stock_kg == 0
                    && agent.act == Act::Work
                    && agent.room == room
                    && agent.duty.is_some_and(|duty| duty != nets)
            } else {
                b.worker.is_some()
            }
        });
        if ready {
            return Some(Feed::from_sim(seed, sim, minute));
        }
    }
    None
}

#[test]
fn both_stations_and_their_duties_exist_in_content() {
    let feed = Feed::at(42, 0);
    let d = &feed.data;
    for spec in &SPECS {
        let room = d.rooms.iter().position(|r| r.key == spec.room).unwrap();
        let duty = d.duties.iter().find(|x| x.key == spec.duty).unwrap();
        assert_eq!(duty.room, room, "{}", spec.duty);
        assert!(d.resources.iter().any(|r| r.key == spec.input));
    }
    assert_eq!(feed.view.workbenches.len(), SPECS.len());
}

#[test]
fn a_cooperative_without_cable_stops_its_net_frame_and_says_why() {
    let sim = sim_core::Sim::new(42, sim_core::ISLAND);
    let (mut state, agents) = sim.snapshot();
    let cable = state
        .data
        .resources
        .iter()
        .position(|r| r.key == "salvaged-cable")
        .unwrap();
    state.resources[cable].stored = 0;
    state.resources[cable].gathered = 0;
    let sim = sim_core::Sim::restore(state, agents).unwrap();
    let benches = read(&sim);
    let loft = benches.iter().find(|b| b.trade == Trade::NetLoft).unwrap();
    let yard = benches
        .iter()
        .find(|b| b.trade == Trade::CableStand)
        .unwrap();
    assert_eq!(loft.staged(), 0);
    assert_eq!(yard.staged(), 0);
    assert!(loft.worker.is_none() && loft.incoming.is_empty());
    // Whichever reading stops it, the frame names the material it lacks.
    let (_, status) = caption(&sim.state().data, loft);
    assert!(status.starts_with("Frame stopped"), "{status}");
    let lacking = loft.waiting.map_or(cable, |(material, kg)| {
        assert!(kg > 0);
        material
    });
    let name = &sim.state().data.resources[lacking].name;
    assert!(status.contains(name.as_str()), "{status}");
    let (_, status) = caption(&sim.state().data, yard);
    assert!(status.contains("no salvaged cable"), "{status}");
}

#[test]
fn the_stopped_frame_scene_is_reached_on_a_working_day() {
    // The `workbench-net-waiting` capture: a shift at the cooperative with no
    // cable shows the frame stopped while the net maker works elsewhere.
    let feed = capture_feed(42, "net-waiting").expect("net-waiting is reached");
    let loft = feed
        .view
        .workbenches
        .iter()
        .find(|b| b.trade == Trade::NetLoft)
        .unwrap();
    assert!(loft.worker.is_none());
    assert!((8 * 60..17 * 60).contains(&(feed.view.minute % 1440)));
    let (_, status) = caption(&feed.data, loft);
    assert!(
        status.starts_with("Frame stopped") || status.contains("is bringing"),
        "{status}"
    );
}
