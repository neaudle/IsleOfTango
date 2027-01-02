// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! cargo run -p house_import -- update|verify
#[path = "../../house_markers.rs"]
mod markers;
use glam::{Quat, Vec3, Vec3Swizzles};
use markers::Marker;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
    process::ExitCode,
};

macro_rules! houses {
    ($($kind:ident $stem:literal $style:tt),* $(,)?) => { const HOUSES: &[&str] = &[$($stem),*]; };
}
include!("../../houses.rs");

fn marker(
    name: &str,
    at: Vec3,
    turn: Quat,
    size: Vec3,
    props: &BTreeSet<String>,
) -> Result<Option<Marker>, String> {
    let mut fields = name.split('.');
    let kind = fields.next().unwrap();
    let rest = fields.next().unwrap_or_default();
    let ahead = turn * Vec3::NEG_Z;
    let half = size * 0.5;
    let m = match kind {
        "Solid" | "Vault" | "Floor" => {
            if size.min_element() <= 0.0 || turn.xyz().length() > 0.0001 {
                return Err(
                    "boxes must have positive volume and be axis-aligned (apply rotation)".into(),
                );
            }
            // The original houses also use the visible Floor mesh as floor.
            if kind == "Floor" {
                Marker::Floor((at - half).xz(), (at + half).xz())
            } else if kind == "Vault" || at.y - half.y > 0.3 {
                Marker::Vault(at, half, rest.starts_with("Entry"))
            } else if ["Wall", "End", "Entry", "Knee"]
                .iter()
                .any(|w| rest.starts_with(w))
            {
                Marker::Wall(at, half, rest.starts_with("Entry"))
            } else {
                Marker::Furniture(at, half)
            }
        }
        "Door" => Marker::Door(at),
        "Stand" | "Sit" | "Lie" => {
            let face = ahead
                .xz()
                .try_normalize()
                .ok_or("pose must face across the floor")?;
            match kind {
                "Stand" => Marker::Stand(at, face),
                "Sit" => Marker::Sit(at, face),
                _ => Marker::Lie(at, face),
            }
        }
        "Pane" => {
            if size.x <= 0.0 || size.y <= 0.0 {
                return Err("window has no area".into());
            }
            Marker::Pane(at, ahead, size.truncate() * 2.0)
        }
        "Flue" => Marker::Flue(at),
        "Prop" => {
            let names: Vec<_> = rest.split('|').map(str::to_ascii_lowercase).collect();
            for key in &names {
                if key != "none" && !props.contains(key) {
                    return Err(format!("unknown furniture, expected prop-{key}.glb"));
                }
            }
            Marker::Prop(at, turn, names)
        }
        _ => return Ok(None),
    };
    if !at.is_finite() || !turn.is_finite() || !turn.is_normalized() || !size.is_finite() {
        return Err("invalid marker transform".into());
    }
    Ok(Some(m))
}

fn extract(path: &Path, house: bool, props: &BTreeSet<String>) -> Result<String, String> {
    let file = gltf::Gltf::open(path).map_err(|e| e.to_string())?;
    let mut data = Vec::new();
    let mut floor = false;
    let mut outer = false;
    let children: BTreeSet<_> = file
        .nodes()
        .flat_map(|n| n.children().map(|c| c.index()))
        .collect();
    for node in file.nodes() {
        let Some(name) = node.name() else { continue };
        let (t, r, s) = node.transform().decomposed();
        let Some(m) = marker(
            name,
            t.into(),
            Quat::from_array(r),
            Vec3::from(s).abs(),
            props,
        )
        .map_err(|e| format!("{name}: {e}"))?
        else {
            continue;
        };
        if children.contains(&node.index()) {
            return Err(format!("{name}: export markers at the scene root"));
        }
        if matches!(m, Marker::Floor(..)) {
            floor = true;
        }
        if matches!(m, Marker::Prop(..)) && !house {
            return Err(format!("{name}: furniture cannot contain another prop"));
        }
        if matches!(m, Marker::Door(_)) && name.split('.').nth(1) == Some("Outer") {
            if outer {
                return Err(format!("{name}: duplicate outer door"));
            }
            outer = true;
            data.insert(0, m);
        } else {
            data.push(m);
        }
    }
    if house && (!floor || !outer) {
        return Err("expected Floor and Door.Outer markers".into());
    }
    let mut text = String::from("[\n");
    for item in data {
        text.push_str(&format!(
            "  {},\n",
            ron::to_string(&item).map_err(|e| e.to_string())?
        ));
    }
    Ok(text + "]\n")
}

fn run(dir: &Path, update: bool) -> Result<(), String> {
    let mut props = BTreeSet::new();
    let mut old = BTreeSet::new();
    for entry in fs::read_dir(dir).map_err(|e| e.to_string())? {
        let file = entry.map_err(|e| e.to_string())?.file_name();
        let file = file.to_string_lossy();
        if let Some(name) = file
            .strip_prefix("prop-")
            .and_then(|s| s.strip_suffix(".glb"))
        {
            if name.is_empty()
                || name == "none"
                || !name.bytes().all(|c| {
                    c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'-' | b'_')
                })
            {
                return Err(format!("{file}: expected a lowercase prop name"));
            }
            props.insert(name.to_owned());
        }
        if file.ends_with(".layout.ron")
            && (file.starts_with("house-") || file.starts_with("prop-"))
        {
            old.insert(file.to_string());
        }
    }
    // Validate the entire set before changing any outputs.
    let mut out = BTreeMap::new();
    let mut catalog = String::from("// Generated by house_import.\nprops! {\n");
    for name in &props {
        catalog.push_str(&format!("    {name:?},\n"));
    }
    out.insert("props.rs".to_owned(), catalog + "}\n");
    for stem in HOUSES
        .iter()
        .map(|s| s.to_string())
        .chain(props.iter().map(|n| format!("prop-{n}")))
    {
        let file = format!("{stem}.glb");
        let text = extract(&dir.join(&file), stem.starts_with("house-"), &props)
            .map_err(|e| format!("{file}: {e}"))?;
        let layout = format!("{stem}.layout.ron");
        old.remove(&layout);
        out.insert(layout, text);
    }
    let mut stale = Vec::new();
    for (file, text) in out {
        let path = dir.join(&file);
        if fs::read_to_string(&path).ok().as_ref() == Some(&text) {
            continue;
        }
        if update {
            fs::write(path, text).map_err(|e| format!("{file}: {e}"))?;
        }
        stale.push(file);
    }
    for file in old {
        if update {
            fs::remove_file(dir.join(&file)).map_err(|e| format!("{file}: {e}"))?;
        }
        stale.push(file);
    }
    if !update && !stale.is_empty() {
        return Err(format!(
            "stale outputs: {}. Run cargo run -p house_import -- update",
            stale.join(", ")
        ));
    }
    println!(
        "{} houses, {} props, {} changed",
        HOUSES.len(),
        props.len(),
        stale.len()
    );
    Ok(())
}

const MODELS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../tango_game/assets/models");

fn main() -> ExitCode {
    let update = match std::env::args().nth(1).as_deref() {
        Some("update") => true,
        Some("verify") => false,
        _ => {
            eprintln!("usage: house_import update|verify");
            return ExitCode::FAILURE;
        }
    };
    match run(Path::new(MODELS), update) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn committed_layouts_match_the_exports() {
        run(Path::new(MODELS), false).unwrap();
    }

    #[test]
    fn numbered_slots_preserve_the_order_of_choices_and_reject_missing_props() {
        let props = BTreeSet::from(["sofa".into(), "settle".into()]);
        let slot = |name| marker(name, Vec3::ZERO, Quat::IDENTITY, Vec3::ONE, &props);
        assert_eq!(
            slot("Prop.Sofa|none|Settle.001").unwrap(),
            Some(Marker::Prop(
                Vec3::ZERO,
                Quat::IDENTITY,
                vec!["sofa".into(), "none".into(), "settle".into()]
            ))
        );
        assert!(
            slot("Prop.Sofa|Table")
                .unwrap_err()
                .contains("prop-table.glb")
        );
    }

    #[test]
    fn boxes_must_have_volume_and_applied_rotation() {
        let wall = |turn, size| marker("Solid.Wall", Vec3::ZERO, turn, size, &BTreeSet::new());
        assert!(wall(Quat::IDENTITY, Vec3::X).is_err());
        assert!(wall(Quat::from_rotation_y(0.5), Vec3::ONE).is_err());
    }
}
