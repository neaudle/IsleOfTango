//! The work tools of the fishery, kelp shed, harbour, hall yard, forge and
//! ferry, set out in the room they belong to (docs/visual/blender-props,
//! batch 6). Each one is a registry tool the workplace owns: it shows while
//! the workplace still has one at home, goes when a resident carries it off
//! to work, and is gone for good once the last one wears out. The anvil,
//! bellows and drying rack stay put while in use, so they show whenever the
//! workplace owns one.
use std::f32::consts::{FRAC_PI_2, PI};

use bevy::{ecs::system::EntityCommands, prelude::*};
use sim_core::{Content, Place};

use crate::{
    Feed,
    interior::FLOOR,
    scene::{Part, center, facing},
};

/// How a tool is set down in its room.
#[derive(Clone, Copy)]
enum Rest {
    /// On the floor as modelled, turned `yaw` about Y.
    Floor(f32),
    /// On the raised apron at the Bay ferry entrance.
    FerryApron(f32),
    /// An upright tool `height` metres tall (`tango_models`), its top resting
    /// on something toward -X: the inner face of the left wall indoors, or a
    /// timber lean-rack set up for it in an open yard. `spot[0]` is then
    /// that surface's distance from the left edge.
    Leaning { height: f32, on: Lean },
    /// On top of the first work bench (`furniture::layout`), turned `yaw`.
    Bench(f32),
}

#[derive(Clone, Copy, PartialEq)]
enum Lean {
    Wall,
    Rack,
}

/// How far an upright tool tips from vertical, about its base.
const LEAN: f32 = 0.2;
/// Inner face of a room wall, metres in from the room edge (`interior`:
/// the limewash sits 0.12 to 0.2 m inside the wall line).
const WALL_FACE: f32 = 0.2;
/// Half the thickness of a tool shaft and of the lean-rack's rail.
const SHAFT: f32 = 0.04;
const RAIL: f32 = 0.03;
/// The lean-rack: a rail this long between two posts, along the wall line.
const RACK_LENGTH: f32 = 1.4;
const POST: f32 = 0.08;

struct Tool {
    item: &'static str,
    room: &'static str,
    model: &'static str,
    /// Room-local floor point: metres in from the left wall, and along it
    /// (+Z toward the door).
    spot: [f32; 2],
    rest: Rest,
    /// Shown while in use as well as at rest.
    fixed: bool,
}

const fn tool(
    item: &'static str,
    room: &'static str,
    model: &'static str,
    spot: [f32; 2],
    rest: Rest,
    fixed: bool,
) -> Tool {
    Tool {
        item,
        room,
        model,
        spot,
        rest,
        fixed,
    }
}

/// Every drawn tool. The models are true size, which reads at yard zoom;
/// only the kelp knife is enlarged so it shows on its bench.
static TOOLS: [Tool; 13] = [
    tool(
        "groundfish-net",
        "reach-cooperative",
        "models/tango/tools/groundfish_net.glb#Scene0",
        [1.2, 1.5],
        Rest::Floor(FRAC_PI_2),
        false,
    ),
    tool(
        "kitt-groundfish-net",
        "kitt-boatshed",
        "models/tango/tools/groundfish_net.glb#Scene0",
        [1.2, 1.5],
        Rest::Floor(FRAC_PI_2),
        false,
    ),
    tool(
        "fish-basket",
        "reach-cooperative",
        "models/tango/tools/fish_basket.glb#Scene0",
        [1.1, 3.0],
        Rest::Floor(FRAC_PI_2),
        false,
    ),
    tool(
        "gaff-pole",
        "reach-cooperative",
        "models/tango/tools/gaff_pole.glb#Scene0",
        [WALL_FACE, -5.5],
        Rest::Leaning {
            height: 2.2,
            on: Lean::Wall,
        },
        false,
    ),
    tool(
        "kelp-knife",
        "bay-kelp-shed",
        "models/tango/tools/kelp_knife.glb#Scene0",
        [0., 0.5],
        Rest::Bench(0.),
        false,
    ),
    tool(
        "drying-rack",
        "bay-kelp-shed",
        "models/tango/tools/drying_rack.glb#Scene0",
        [3.2, 1.5],
        Rest::Floor(FRAC_PI_2),
        true,
    ),
    tool(
        "clam-rake",
        "reach-harbor",
        "models/tango/tools/clam_rake.glb#Scene0",
        [1.0, 2.0],
        Rest::Leaning {
            height: 1.6,
            on: Lean::Rack,
        },
        false,
    ),
    tool(
        "shell-bucket",
        "reach-harbor",
        "models/tango/tools/shell_bucket.glb#Scene0",
        [1.6, 3.4],
        Rest::Floor(0.),
        false,
    ),
    tool(
        "wheel-barrow",
        "reach-hall-yard",
        "models/tango/tools/wheel_barrow.glb#Scene0",
        [2.2, 1.5],
        Rest::Floor(-FRAC_PI_2),
        false,
    ),
    tool(
        "garden-fork",
        "reach-hall-yard",
        "models/tango/tools/garden_fork.glb#Scene0",
        [1.0, 3.6],
        Rest::Leaning {
            height: 1.2,
            on: Lean::Rack,
        },
        false,
    ),
    tool(
        "anvil-stand",
        "bay-forge",
        "models/tango/tools/anvil_stand.glb#Scene0",
        [2.4, 0.],
        Rest::Floor(FRAC_PI_2),
        true,
    ),
    tool(
        "bellows",
        "bay-forge",
        "models/tango/tools/bellows.glb#Scene0",
        [1.0, 2.2],
        Rest::Floor(PI),
        true,
    ),
    tool(
        "signal-lamp",
        "bay-ferry",
        "models/tango/tools/signal_lamp.glb#Scene0",
        [18., 3.2],
        Rest::FerryApron(FRAC_PI_2),
        false,
    ),
];

const KNIFE_SCALE: f32 = 1.5;
/// Top of a `Bench` block, and the first bench's z as a share of the depth.
const BENCH_TOP: f32 = 1.2;
const BENCH_Z: f32 = -0.38;

/// Whether the preview draws this item, so the bridge sends only these.
pub fn drawn(key: &str) -> bool {
    TOOLS.iter().any(|t| t.item == key)
}

#[derive(Component)]
pub struct WorkTool {
    item: usize,
    fixed: bool,
}

#[derive(Resource)]
pub(crate) struct WearMarkerAssets {
    mesh: Handle<Mesh>,
    material: Handle<StandardMaterial>,
}

#[derive(Component)]
pub(crate) struct WearMarker;

impl WearMarkerAssets {
    fn attach(&self, tool: &mut EntityCommands, offset: Vec3, scale: Vec3) {
        tool.with_child((
            WearMarker,
            Mesh3d(self.mesh.clone()),
            MeshMaterial3d(self.material.clone()),
            Transform::from_translation(offset / scale)
                .with_rotation(Quat::from_rotation_z(PI / 4.))
                .with_scale(scale.recip()),
            Visibility::Hidden,
        ));
    }
}

fn near_failure(left: i32, capacity: usize) -> bool {
    left > 0 && (left as usize).saturating_mul(5) < capacity
}

/// Height of the lean-rack's rail for a tool this tall: just under its top.
fn rail_height(height: f32) -> f32 {
    height * LEAN.cos() - 0.15
}

/// Room-local pose of a tool in a room of this size, floor level at y = 0.
fn pose(t: &Tool, size: Vec2) -> Transform {
    let (x, z) = (-size.x / 2. + t.spot[0], t.spot[1]);
    match t.rest {
        Rest::Floor(yaw) | Rest::FerryApron(yaw) => {
            Transform::from_xyz(x, 0., z).with_rotation(Quat::from_rotation_y(yaw))
        }
        // Stand the base out from the surface so that, tipped toward -X
        // about the base, the shaft touches the wall face or the rail.
        Rest::Leaning { height, on } => {
            let touch = match on {
                Lean::Wall => height * LEAN.cos(),
                Lean::Rack => rail_height(height),
            };
            let gap = SHAFT + if on == Lean::Rack { RAIL } else { 0. };
            let base = x + gap + touch * LEAN.tan();
            // Turned a quarter so the head, hook or grip lies along the
            // wall and the tines face into the room.
            Transform::from_xyz(base, 0., z)
                .with_rotation(Quat::from_rotation_z(LEAN) * Quat::from_rotation_y(FRAC_PI_2))
        }
        Rest::Bench(yaw) => Transform::from_xyz(
            crate::activity::bench_x(0) + t.spot[0],
            BENCH_TOP,
            size.y * BENCH_Z + t.spot[1],
        )
        .with_rotation(Quat::from_rotation_y(yaw))
        .with_scale(Vec3::splat(KNIFE_SCALE)),
    }
}

/// The room, item and room-local pose of each tool present in this content.
fn placements(data: &Content) -> Vec<(usize, usize, Transform, &'static Tool)> {
    TOOLS
        .iter()
        .filter_map(|t| {
            let j = data.rooms.iter().position(|r| r.key == t.room)?;
            let item = data.item_id(t.item)?;
            let room = &data.rooms[j];
            let size = Vec2::new(room.width as f32, room.depth as f32);
            Some((j, item, pose(t, size), t))
        })
        .collect()
}

/// Posts and rail of a lean-rack whose rail is `rail` m up, in the frame
/// of the tool's floor point: the rail runs along Z at `-dx` (toward the
/// left edge), `dx` being the tool base's distance from it.
fn rack_parts(dx: f32, rail: f32) -> [(Vec3, Vec3); 3] {
    let post = Vec3::new(POST, rail + RAIL, POST);
    let half = RACK_LENGTH / 2. - POST / 2.;
    [
        (Vec3::new(-dx, (rail + RAIL) / 2., -half), post),
        (Vec3::new(-dx, (rail + RAIL) / 2., half), post),
        (
            Vec3::new(-dx, rail, 0.),
            Vec3::new(RAIL * 2., RAIL * 2., RACK_LENGTH),
        ),
    ]
}

pub fn build(
    mut commands: Commands,
    server: Res<AssetServer>,
    feed: Res<Feed>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let data = &feed.data;
    let timber = materials.add(StandardMaterial {
        base_color: crate::style::color(crate::style::WOOD),
        perceptual_roughness: 0.9,
        ..default()
    });
    let marker = WearMarkerAssets {
        mesh: meshes.add(Cuboid::new(0.22, 0.22, 0.22)),
        material: materials.add(StandardMaterial {
            base_color: Color::srgb(1., 0.49, 0.06),
            unlit: true,
            ..default()
        }),
    };
    for (j, item, local, t) in placements(data) {
        let room = &data.rooms[j];
        let q = facing(data, j);
        let mut at = center(room) + q * local.translation;
        // Indoors and on a built yard the floor is at FLOOR; on open ground
        // (the harbour, the ferry landing) the tool rests on the terrain.
        let floor = if matches!(t.rest, Rest::FerryApron(_)) && feed.fleet.piers.room(j).is_some() {
            crate::scene::deck_top()
        } else if room.building == "outside" {
            crate::terrain::surface(&feed.ground, f64::from(at.x), f64::from(at.z)) as f32
        } else {
            FLOOR
        };
        at.y += floor;
        // The cutaway drives the parent's visibility, the tool's presence
        // the model's own; a lean-rack stays when its tool is out.
        let mut spot = commands.spawn((
            Transform::from_translation(at).with_rotation(q),
            Visibility::Inherited,
            Part {
                room: j,
                roof: false,
                wall: false,
            },
        ));
        spot.with_children(|parent| {
            let mut tool = parent.spawn((
                SceneRoot(server.load(t.model)),
                Transform::from_rotation(local.rotation).with_scale(local.scale),
                Visibility::Hidden,
                WorkTool {
                    item,
                    fixed: t.fixed,
                },
            ));
            let height = match t.rest {
                Rest::Leaning { height, .. } => height + 0.18,
                Rest::Bench(_) => 0.28,
                Rest::Floor(_) if t.item == "drying-rack" => 1.78,
                _ => 0.95,
            };
            marker.attach(&mut tool, Vec3::new(0., height, 0.), local.scale);
        });
        if let Rest::Leaning {
            height,
            on: Lean::Rack,
        } = t.rest
        {
            let dx = local.translation.x - (-(room.width as f32) / 2. + t.spot[0]);
            for (centre, size) in rack_parts(dx, rail_height(height)) {
                spot.with_child((
                    Mesh3d(meshes.add(Cuboid::from_size(size))),
                    MeshMaterial3d(timber.clone()),
                    Transform::from_translation(centre),
                ));
            }
        }
    }
    commands.insert_resource(marker);
}

/// A tool shows while its workplace owns one that is not out in a hand;
/// fixed tools show whenever one exists.
pub fn show(feed: Res<Feed>, mut tools: Query<(&WorkTool, &mut Visibility)>) {
    for (tool, mut vis) in &mut tools {
        let here =
            feed.view.work_tools.iter().any(|&(item, place, left)| {
                item == tool.item && left > 0 && at_workplace(tool, place)
            });
        vis.set_if_neq(if here {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

fn at_workplace(tool: &WorkTool, place: Place) -> bool {
    tool.fixed || !matches!(place, Place::Carried(_))
}

pub fn show_wear(
    feed: Res<Feed>,
    resting: Query<&WorkTool>,
    held: Query<&HeldTool>,
    mut markers: Query<(&ChildOf, &mut Visibility), With<WearMarker>>,
) {
    for (parent, mut visibility) in &mut markers {
        let left = if let Ok(tool) = resting.get(parent.parent()) {
            // One model represents the available copies at the workplace.
            feed.view
                .work_tools
                .iter()
                .filter_map(|&(item, place, left)| {
                    (item == tool.item && at_workplace(tool, place)).then_some(left)
                })
                .max()
                .map(|left| (tool.item, left))
        } else if let Ok(tool) = held.get(parent.parent()) {
            feed.view
                .work_tools
                .iter()
                .find_map(|&(item, place, left)| {
                    (item == tool.item && left > 0 && place == Place::Carried(tool.person))
                        .then_some((item, left))
                })
        } else {
            None
        };
        visibility.set_if_neq(
            if left.is_some_and(|(item, left)| near_failure(left, feed.data.items[item].uses)) {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            },
        );
    }
}

/// How a tool is held by a resident working with it, in the figure's own
/// frame: +Z ahead, the right hand toward +X, the feet at y = 0.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Hold {
    /// A long tool `height` m tall, planted ahead of the feet and tipped back
    /// `tilt` radians toward the hands, its head or hook ahead. Worked, it
    /// rakes or digs: `stroke` metres back and forth along the ground.
    Planted { height: f32, tilt: f32, stroke: f32 },
    /// Pushed ahead on its wheel, the handles at the hands.
    Pushed,
    /// Carried in both arms against the chest, at this scale.
    Arms(f32),
    /// Hanging from the right hand, its base this high off the ground.
    Hand(f32),
    /// A blade in the right hand, pointing ahead, at this scale.
    Blade(f32),
}

/// How each drawn tool that goes out in the hands is held; the anvil,
/// bellows and drying rack stay where they stand.
fn hold_of(key: &str) -> Option<Hold> {
    Some(match key {
        "gaff-pole" => Hold::Planted {
            height: 2.2,
            tilt: 0.14,
            stroke: 0.,
        },
        "clam-rake" => Hold::Planted {
            height: 1.6,
            tilt: 0.55,
            stroke: 0.16,
        },
        "garden-fork" => Hold::Planted {
            height: 1.2,
            tilt: 0.38,
            stroke: 0.08,
        },
        "wheel-barrow" => Hold::Pushed,
        "groundfish-net" | "kitt-groundfish-net" => Hold::Arms(0.6),
        "fish-basket" => Hold::Hand(0.3),
        "shell-bucket" => Hold::Hand(0.2),
        "signal-lamp" => Hold::Hand(0.3),
        "kelp-knife" => Hold::Blade(KNIFE_SCALE),
        _ => return None,
    })
}

/// Whether this drawn tool is shown in a resident's hands while carried.
pub fn held_in_hand(key: &str) -> bool {
    hold_of(key).is_some()
}

/// Where the right hand hangs, in the figure's frame.
const HAND: Vec3 = Vec3::new(0.38, 0.7, 0.12);
/// The barrow's half length, wheel to handle ends, and how far its handles
/// are lifted off their legs while it rolls.
const BARROW_HALF: f32 = 0.75;
const BARROW_LIFT: f32 = 0.08;

/// The tool's pose in the holder's frame at `now` seconds, `working` when
/// they are at the work rather than walking with it.
fn held_pose(hold: Hold, now: f32, working: bool) -> Transform {
    let ahead = Quat::from_rotation_y(-FRAC_PI_2);
    match hold {
        Hold::Planted {
            height,
            tilt,
            stroke,
        } => {
            // Walking, the tool is carried upright at the side.
            if !working {
                return Transform::from_xyz(HAND.x + 0.06, 0.25, HAND.z)
                    .with_rotation(Quat::from_rotation_x(-0.08) * ahead);
            }
            let pull = stroke * (now * 2.4).sin();
            let base = HAND.z + height * tilt.sin() + pull;
            Transform::from_xyz(HAND.x, 0., base)
                .with_rotation(Quat::from_rotation_x(-tilt) * ahead)
        }
        Hold::Pushed => {
            // The wheel ahead on the ground, the handles lifted to the hands.
            let roll = if working {
                0.05 * (now * 1.3).sin()
            } else {
                0.
            };
            Transform::from_xyz(
                0.,
                BARROW_HALF * BARROW_LIFT.sin(),
                HAND.z + 0.2 + BARROW_HALF + roll,
            )
            .with_rotation(Quat::from_rotation_x(BARROW_LIFT) * ahead)
        }
        Hold::Arms(scale) => Transform::from_xyz(0., 0.78, 0.38)
            .with_rotation(Quat::from_rotation_y(FRAC_PI_2))
            .with_scale(Vec3::splat(scale)),
        Hold::Hand(base) => {
            let sway = if working {
                0.03 * (now * 1.9).sin()
            } else {
                0.
            };
            Transform::from_xyz(HAND.x + 0.08, base, HAND.z + sway)
        }
        Hold::Blade(scale) => {
            let cut = if working {
                0.25 * (now * 3.1).sin()
            } else {
                0.
            };
            Transform::from_xyz(HAND.x, HAND.y + 0.05, HAND.z + 0.25)
                .with_rotation(Quat::from_rotation_x(cut) * ahead)
                .with_scale(Vec3::splat(scale))
        }
    }
}

#[derive(Resource)]
pub(crate) struct HallYardShot {
    pub workers: Vec<(usize, usize)>,
}

/// Find the first overlapping yard duties, then follow the fork worker until
/// that same resident works with the barrow. Both presets replay the same seed.
pub(crate) fn hall_yard_capture(seed: u64, stage: &str) -> Option<(sim_core::Sim, HallYardShot)> {
    use sim_core::{Act, Owner, Place, Sim};

    let mut sim = Sim::new(seed, sim_core::ISLAND);
    let data = &sim.state().data;
    let yard = data.rooms.iter().position(|r| r.key == "reach-hall-yard")?;
    let fork = data.item_id("garden-fork")?;
    let barrow = data.item_id("wheel-barrow")?;
    let mut fork_worker = None;
    for minute in 1..=14 * 1440 {
        sim.advance(minute);
        let worker = |item| {
            sim.things().iter().find_map(|tool| {
                let Place::Carried(i) = tool.place else {
                    return None;
                };
                let person = sim.get(i);
                (tool.item == Some(item)
                    && tool.owner == Owner::Workplace(yard)
                    && person.room == yard
                    && person.act == Act::Work
                    && person.start < minute
                    && person.duty.and_then(|d| sim.state().data.duties[d].tool) == Some(item))
                .then_some(i)
            })
        };
        let workers = match (stage, fork_worker) {
            ("pair" | "later", None) => {
                let (Some(a), Some(b)) = (worker(fork), worker(barrow)) else {
                    continue;
                };
                if a == b {
                    continue;
                }
                if stage == "later" {
                    fork_worker = Some(a);
                    continue;
                }
                vec![(a, fork), (b, barrow)]
            }
            ("later", Some(a)) if worker(barrow) == Some(a) => vec![(a, barrow)],
            ("later", Some(_)) => continue,
            _ => return None,
        };
        return Some((sim, HallYardShot { workers }));
    }
    None
}

/// A drawn tool in a resident's hands, a child of their figure.
#[derive(Component)]
pub struct HeldTool {
    person: usize,
    item: usize,
    hold: Hold,
}

/// Put the tool each resident is working with into their hands, and change
/// it when the kernel hands them another: the duty's own tool comes out of
/// the cabinet as the shift begins (`sim_core` `take_duty_tool`).
pub fn hold(
    mut commands: Commands,
    server: Res<AssetServer>,
    feed: Res<Feed>,
    walking: Res<crate::activity::Walking>,
    marker: Res<WearMarkerAssets>,
    figures: Query<(Entity, &crate::scene::Figure)>,
    mut held: Query<(Entity, &HeldTool, &mut Transform)>,
) {
    let poses = &feed.view.poses;
    let now = feed.view.visual_time() as f32;
    let working = |i: usize| {
        matches!(poses[i].act, sim_core::Act::Work | sim_core::Act::Assist)
            && !walking.0.get(i).copied().unwrap_or(false)
    };
    // At the net loft the net is on the frame, not in the arms.
    let in_hand = |i: usize| {
        poses
            .get(i)
            .filter(|p| p.bench.is_none())
            .and_then(|p| p.work_tool)
    };
    let mut shown = vec![false; poses.len()];
    for (entity, tool, mut tr) in &mut held {
        if in_hand(tool.person) != Some(tool.item) {
            commands.entity(entity).despawn();
            continue;
        }
        shown[tool.person] = true;
        tr.set_if_neq(held_pose(tool.hold, now, working(tool.person)));
    }
    for (root, figure) in &figures {
        let i = figure.0;
        let Some(item) = in_hand(i) else {
            continue;
        };
        if shown[i] {
            continue;
        }
        let key = &feed.data.items[item].key;
        let (Some(t), Some(hold)) = (TOOLS.iter().find(|t| t.item == key.as_str()), hold_of(key))
        else {
            continue;
        };
        shown[i] = true;
        let pose = held_pose(hold, now, working(i));
        let mut tool = commands.spawn((
            SceneRoot(server.load(t.model)),
            pose,
            Visibility::Inherited,
            HeldTool {
                person: i,
                item,
                hold,
            },
        ));
        marker.attach(&mut tool, Vec3::new(0.32, 0.4, 0.), pose.scale);
        let tool = tool.id();
        commands.entity(root).add_child(tool);
    }
}

#[test]
fn every_work_tool_binding_names_an_existing_glb() {
    for t in &TOOLS {
        let path = t
            .model
            .strip_prefix("models/tango/")
            .and_then(|p| p.strip_suffix("#Scene0"))
            .unwrap_or_else(|| panic!("{}: {} is not a tango model scene", t.item, t.model));
        // Reads the file and checks it is a GLB with at least one triangle.
        let glb = crate::tango_models::read(path);
        assert!(glb.triangles > 0, "{}: {path} has no triangles", t.item);
        if let Rest::Leaning { height, .. } = t.rest {
            let modelled = glb.max[1] - glb.min[1];
            assert!(
                (modelled - height).abs() < 0.05,
                "{}: leans as {height} m tall but {path} is {modelled} m",
                t.item
            );
        }
    }
}

/// Upright tools rest their top on the wall face or the rack's rail, rather
/// than hanging in the air or sinking into it.
#[test]
fn leaning_tools_touch_what_they_lean_on() {
    let size = Vec2::new(32., 22.);
    for t in TOOLS.iter() {
        let Rest::Leaning { height, on } = t.rest else {
            continue;
        };
        let p = pose(t, size);
        let surface = -size.x / 2. + t.spot[0];
        let at = match on {
            Lean::Wall => height * LEAN.cos(),
            Lean::Rack => rail_height(height),
        };
        // The shaft's centre line at the touching height, after the tilt.
        let shaft = p.translation + p.rotation * (Vec3::Y * at / LEAN.cos());
        let gap = shaft.x - surface - if on == Lean::Rack { RAIL } else { 0. };
        assert!((gap - SHAFT).abs() < 0.01, "{}: gap {gap}", t.item);
        assert!(shaft.y > 0.9 * at && shaft.y < 1.1 * at, "{}", t.item);
    }
}

#[test]
fn every_work_tool_has_an_item_a_room_and_starts_owned() {
    let sim = sim_core::Sim::new(42, sim_core::VILLAGE);
    let data = &sim.state().data;
    let frame = crate::bridge::Frame::read(&sim, 0);
    let placed = placements(data);
    assert_eq!(
        placed.len(),
        TOOLS.len(),
        "a tool's item or room is missing"
    );
    for (j, item, local, t) in &placed {
        let room = &data.rooms[*j];
        let p = local.translation;
        assert!(
            p.x.abs() < room.width as f32 / 2. && p.z.abs() < room.depth as f32 / 2.,
            "{}: at {p} outside {}",
            t.item,
            room.key
        );
        assert_eq!(data.items[*item].work_room, Some(*j), "{} room", t.item);
        let tool = sim
            .things()
            .iter()
            .find(|thing| {
                thing.item == Some(*item) && thing.owner == sim_core::Owner::Workplace(*j)
            })
            .unwrap_or_else(|| panic!("{} is not owned by {} at the start", t.item, room.key));
        // Some tools start worn. Preview should carry through their actual condition.
        assert!(
            frame.work_tools.contains(&(*item, tool.place, tool.left)),
            "{} is missing from Preview or has the wrong place or wear",
            t.item
        );
    }
}

/// Every tool that leaves its spot in the hands has a way to be held, a
/// planted tool is drawn at its modelled height, and while it is worked its
/// foot stays on the ground ahead of the holder.
#[test]
fn carried_tools_are_held_with_their_foot_on_the_ground() {
    for t in TOOLS.iter() {
        assert_eq!(held_in_hand(t.item), !t.fixed, "{}", t.item);
        let Some(hold) = hold_of(t.item) else {
            continue;
        };
        if let Hold::Planted { height, .. } = hold {
            let glb = crate::tango_models::read(
                t.model
                    .strip_prefix("models/tango/")
                    .and_then(|p| p.strip_suffix("#Scene0"))
                    .unwrap(),
            );
            assert!(
                (glb.max[1] - glb.min[1] - height).abs() < 0.05,
                "{}",
                t.item
            );
            for now in [0., 0.7, 1.9] {
                let p = held_pose(hold, now, true);
                assert!(p.translation.y.abs() < 1e-4, "{}", t.item);
                assert!(p.translation.z > HAND.z, "{} behind the holder", t.item);
                let top = p.transform_point(Vec3::Y * height);
                assert!(top.y > HAND.y && top.z < p.translation.z, "{}", t.item);
            }
        }
    }
}

#[test]
fn workplace_tool_wear_marker_requires_positive_uses_below_twenty_percent() {
    assert!(!near_failure(100, 100));
    assert!(!near_failure(20, 100));
    assert!(near_failure(19, 100));
    assert!(near_failure(1, 6));
    assert!(!near_failure(0, 100));
}
