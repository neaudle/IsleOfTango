//! The bot's own shape: a worn cooler on a steel frame, made in Blender
//! (`assets/blender-bot.py`) and carried in the program, so it is there on
//! the first frame of a still as surely as in play. Each mesh is one rigid
//! piece in the bot's own axes, with its paint, grime and bare edges in the
//! vertex colours.
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use std::collections::HashMap;

const GLB: &[u8] = include_bytes!("../../assets/models/tango/bot/cooler_bot.glb");

/// Every piece by its name in the file.
pub(super) fn pieces() -> HashMap<String, Mesh> {
    read(GLB).expect("the bot's model is a GLB of plain coloured meshes")
}

fn read(glb: &[u8]) -> Option<HashMap<String, Mesh>> {
    let word = |at: usize| Some(u32::from_le_bytes(glb.get(at..at + 4)?.try_into().ok()?) as usize);
    let json_len = word(12)?;
    let json: serde_json::Value = serde_json::from_slice(glb.get(20..20 + json_len)?).ok()?;
    let bin = glb.get(20 + json_len + 8..)?;
    // One accessor as rows of f32, whatever it was stored as.
    let rows = |index: &serde_json::Value| -> Option<Vec<Vec<f32>>> {
        let a = &json["accessors"][index.as_u64()? as usize];
        let view = &json["bufferViews"][a["bufferView"].as_u64()? as usize];
        let start = (view["byteOffset"].as_u64().unwrap_or(0) + a["byteOffset"].as_u64().unwrap_or(0)) as usize;
        let width = match a["type"].as_str()? {
            "SCALAR" => 1,
            "VEC3" => 3,
            "VEC4" => 4,
            _ => return None,
        };
        let kind = a["componentType"].as_u64()?;
        let size = match kind {
            5121 => 1,
            5123 => 2,
            _ => 4,
        };
        let stride = view["byteStride"].as_u64().map_or(width * size, |s| s as usize);
        let whole = a["normalized"].as_bool().unwrap_or(false);
        (0..a["count"].as_u64()? as usize)
            .map(|i| {
                (0..width)
                    .map(|j| {
                        let b = bin.get(start + i * stride + j * size..)?;
                        Some(match kind {
                            5121 => f32::from(b[0]) / if whole { 255. } else { 1. },
                            5123 => f32::from(u16::from_le_bytes([b[0], b[1]])) / if whole { 65535. } else { 1. },
                            5125 => u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32,
                            _ => f32::from_le_bytes([b[0], b[1], b[2], b[3]]),
                        })
                    })
                    .collect()
            })
            .collect()
    };
    let mut out = HashMap::new();
    for mesh in json["meshes"].as_array()? {
        let p = &mesh["primitives"][0];
        let three = |v: Vec<Vec<f32>>| v.into_iter().map(|r| [r[0], r[1], r[2]]).collect::<Vec<_>>();
        let colours: Vec<[f32; 4]> = rows(&p["attributes"]["COLOR_0"])?
            .into_iter()
            .map(|r| [r[0], r[1], r[2], r.get(3).copied().unwrap_or(1.)])
            .collect();
        let made = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, three(rows(&p["attributes"]["POSITION"])?))
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, three(rows(&p["attributes"]["NORMAL"])?))
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours)
            .with_inserted_indices(Indices::U32(rows(&p["indices"])?.into_iter().map(|r| r[0] as u32).collect()));
        out.insert(mesh["name"].as_str()?.to_string(), made);
    }
    Some(out)
}

#[test]
fn every_piece_is_in_the_file_and_the_right_size() {
    let all = pieces();
    for name in [
        "body", "body_metal", "body_rubber", "lamp", "wheel_tyre", "wheel_hub", "swing_arm", "spring", "damper",
        "rod", "link", "joint", "jaw", "palm",
    ] {
        let mesh = all.get(name).unwrap_or_else(|| panic!("no {name}"));
        assert!(mesh.count_vertices() > 8 && mesh.indices().is_some_and(|i| i.len() % 3 == 0), "{name}");
    }
    let reach = |name: &str| {
        use bevy::camera::primitives::MeshAabb;
        let bounds = all[name].compute_aabb().unwrap();
        (Vec3::from(bounds.min()), Vec3::from(bounds.max()))
    };
    // The cooler stands where the old boxes stood: lid at 0.64 m and its
    // turret just over, nose at -z, clear of the ground. A tyre is 0.38 m
    // across, about its axle.
    let (lo, hi) = reach("body");
    assert!((hi.y - 0.68).abs() < 0.03 && lo.y > 0.2 && (hi.x - 0.37).abs() < 0.02 && (lo.z + 0.505).abs() < 0.02, "{lo} {hi}");
    let (lo, hi) = reach("wheel_tyre");
    assert!((hi.y - 0.19).abs() < 0.012 && (lo.y + 0.19).abs() < 0.012 && (hi.x - 0.075).abs() < 0.01, "{lo} {hi}");
    let (lo, hi) = reach("spring");
    assert!(lo.y.abs() < 0.05 && (hi.y - 1.).abs() < 0.05);
}
