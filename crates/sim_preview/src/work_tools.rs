//! The work tools of the fishery, kelp shed, harbour, hall yard, forge and
//! ferry, set out in the room they belong to (docs/visual/blender-props,
//! batch 6). Each one is a registry tool the workplace owns: it shows while
//! the workplace still has one at home, goes when a resident carries it off
//! to work, and is gone for good once the last one wears out. The anvil,
//! bellows and drying rack stay put while in use, so they show whenever the
//! workplace owns one.
use std::f32::consts::{FRAC_PI_2, PI};

use bevy::prelude::*;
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
    /// Upright tool leaning toward the left wall, as on a wall rack.
    Leaning,
    /// Upright tool laid on the ground, `depth` metres thick (`tango_models`).
    Flat(f32),
    /// On top of the first work bench (`furniture::layout`), turned `yaw`.
    Bench(f32),
}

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
static TOOLS: [Tool; 12] = [
    tool(
        "groundfish-net",
        "reach-cooperative",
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
        [0.7, -0.5],
        Rest::Leaning,
        false,
    ),
    tool(
        "kelp-knife",
        "bay-kelp-shed",
        "models/tango/tools/kelp_knife.glb#Scene0",
        [0., 0.35],
        Rest::Bench(0.4),
        false,
    ),
    tool(
        "drying-rack",
        "bay-kelp-shed",
        "models/tango/tools/drying_rack.glb#Scene0",
        [1.2, 1.5],
        Rest::Floor(FRAC_PI_2),
        true,
    ),
    tool(
        "clam-rake",
        "reach-harbor",
        "models/tango/tools/clam_rake.glb#Scene0",
        [1.5, 2.0],
        Rest::Flat(0.1),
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
        [1.2, 3.2],
        Rest::Floor(FRAC_PI_2),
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
        [1.2, 1.5],
        Rest::Floor(FRAC_PI_2),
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

/// Room-local pose of a tool in a room of this size, floor level at y = 0.
fn pose(t: &Tool, size: Vec2) -> Transform {
    let (x, z) = (-size.x / 2. + t.spot[0], t.spot[1]);
    match t.rest {
        Rest::Floor(yaw) => Transform::from_xyz(x, 0., z).with_rotation(Quat::from_rotation_y(yaw)),
        // Tip the top toward -X, the left wall, about the base.
        Rest::Leaning => Transform::from_xyz(x, 0., z).with_rotation(Quat::from_rotation_z(0.2)),
        // Lay it down along the wall, as the asset notes describe.
        Rest::Flat(depth) => {
            Transform::from_xyz(x, depth / 2., z).with_rotation(Quat::from_rotation_x(-FRAC_PI_2))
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

pub fn build(mut commands: Commands, server: Res<AssetServer>, feed: Res<Feed>) {
    let data = &feed.data;
    for (j, item, local, t) in placements(data) {
        let room = &data.rooms[j];
        let q = facing(data, j);
        let mut at = center(room) + q * local.translation;
        // Indoors and on a built yard the floor is at FLOOR; on open ground
        // (the harbour, the ferry landing) the tool rests on the terrain.
        let floor = if room.building == "outside" {
            (feed.ground.height(at.x as f64, at.z as f64) as f32).max(0.)
        } else {
            FLOOR
        };
        at.y += floor;
        // The cutaway drives the parent's visibility, the tool's presence
        // the model's own.
        commands
            .spawn((
                Transform::from_translation(at).with_rotation(q * local.rotation),
                Visibility::Inherited,
                Part {
                    room: j,
                    roof: false,
                    wall: false,
                },
            ))
            .with_child((
                SceneRoot(server.load(t.model)),
                Transform::from_scale(local.scale),
                Visibility::Hidden,
                WorkTool {
                    item,
                    fixed: t.fixed,
                },
            ));
    }
}

/// A tool shows while its workplace owns one that is not out in a hand;
/// fixed tools show whenever one exists.
pub fn show(feed: Res<Feed>, mut tools: Query<(&WorkTool, &mut Visibility)>) {
    for (tool, mut vis) in &mut tools {
        let here = feed.view.work_tools.iter().any(|&(item, place)| {
            item == tool.item && (tool.fixed || !matches!(place, Place::Carried(_)))
        });
        vis.set_if_neq(if here {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

#[test]
fn every_work_tool_has_an_item_a_room_and_starts_owned() {
    let feed = Feed::at(42, 0);
    let data = &feed.data;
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
        assert!(
            feed.view.work_tools.iter().any(|&(i, _)| i == *item),
            "{} is not owned by {} at the start",
            t.item,
            room.key
        );
    }
}
