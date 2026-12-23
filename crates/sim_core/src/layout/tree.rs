//! Read the files in `content/` and build the island's starting data.
//!
//! The folder says what a file contains. References in the files use names
//! such as `home = "reach-tern"`. We turn those names into numbers after sorting
//! each kind of file. Saved games use the numbers, so add new files at the end
//! of their kind instead of renumbering old ones.
use std::{collections::BTreeMap, sync::OnceLock};
use toml::{Table, Value};

include!(concat!(env!("OUT_DIR"), "/content_files.rs"));

/// Directory prefix to the `Content` array its files fill.
const KINDS: &[(&str, &str)] = &[
    ("world/settlements/", "settlements"),
    ("world/landmarks/", "landmarks"),
    ("bodies/", "bodies"),
    ("items/", "items"),
    ("containers/", "containers"),
    ("resources/", "resources"),
    ("recipes/", "recipes"),
    ("services/", "objects"),
    ("craft/hobbies/", "hobby_list"),
    ("craft/hours/", "hours"),
    ("craft/duties/", "duties"),
    ("craft/errands/", "errands"),
    ("craft/chores/", "chores"),
    ("things/kinds/", "thing_kinds"),
    ("things/placed/", "things"),
    ("craft/specialties/", "specialties"),
    ("craft/skill-families/", "skill_families"),
    ("rooms/", "rooms"),
    ("people/", "people"),
];
/// Sections a resident file groups its fields under; they are flattened.
const PERSON_SECTIONS: &[&str] = &[
    "identity",
    "place",
    "personality",
    "story",
    "relations",
    "craft",
    "style",
];

pub(crate) fn village_toml() -> &'static str {
    static DOC: OnceLock<String> = OnceLock::new();
    DOC.get_or_init(|| {
        let table = assemble(FILES).unwrap_or_else(|e| panic!("content tree: {e}"));
        toml::to_string(&table).expect("content serialises")
    })
}

fn keys_of(items: &[Table]) -> Result<BTreeMap<String, i64>, String> {
    let mut map = BTreeMap::new();
    for (i, t) in items.iter().enumerate() {
        let key = t
            .get("key")
            .and_then(Value::as_str)
            .ok_or("entry without a key")?;
        if map.insert(key.to_string(), i as i64).is_some() {
            return Err(format!("duplicate key {key:?}"));
        }
    }
    Ok(map)
}

/// Replace a key reference in `field` with the index it names. Integers pass.
fn link(t: &mut Table, field: &str, map: &BTreeMap<String, i64>) -> Result<(), String> {
    if let Some(Value::String(key)) = t.get(field) {
        let index = *map
            .get(key)
            .ok_or_else(|| format!("{field} names unknown {key:?}"))?;
        t.insert(field.into(), Value::Integer(index));
    }
    Ok(())
}

pub(super) fn assemble(files: &[(&str, &str)]) -> Result<Table, String> {
    let mut root = Table::new();
    let mut kinds: BTreeMap<&str, Vec<(String, Table)>> = BTreeMap::new();
    for (path, text) in files {
        let table: Table = toml::from_str(text).map_err(|e| format!("{path}: {e}"))?;
        if *path == "world/world.toml" {
            root.extend(table);
            continue;
        }
        let (_, array) = KINDS
            .iter()
            .find(|(prefix, _)| path.starts_with(prefix))
            .ok_or_else(|| format!("{path}: not in a known content directory"))?;
        let stem = path.rsplit('/').next().unwrap_or(path).to_string();
        kinds.entry(array).or_default().push((stem, table));
    }
    let number = |name: &str| -> Option<u32> { name.split_once('-')?.0.parse().ok() };
    let mut kinds: BTreeMap<&str, Vec<Table>> = kinds
        .into_iter()
        .map(|(array, mut list)| {
            // Sort by filename across folders. Breaking old ties differently
            // would give existing items different IDs.
            list.sort_by(|a, b| number(&a.0).cmp(&number(&b.0)).then_with(|| a.0.cmp(&b.0)));
            (array, list.into_iter().map(|(_, t)| t).collect())
        })
        .collect();
    for person in kinds.entry("people").or_default() {
        for section in PERSON_SECTIONS {
            if let Some(Value::Table(fields)) = person.remove(*section) {
                for (name, value) in fields {
                    if person.insert(name.clone(), value).is_some() {
                        return Err(format!("resident field {name:?} set twice"));
                    }
                }
            }
        }
    }
    let get = |kinds: &BTreeMap<&str, Vec<Table>>, array: &str| -> Vec<Table> {
        kinds.get(array).cloned().unwrap_or_default()
    };
    let rooms = keys_of(&get(&kinds, "rooms")).map_err(|e| format!("rooms: {e}"))?;
    let people = keys_of(&get(&kinds, "people")).map_err(|e| format!("people: {e}"))?;
    let landmarks = keys_of(&get(&kinds, "landmarks")).map_err(|e| format!("landmarks: {e}"))?;
    let bodies = keys_of(&get(&kinds, "bodies")).map_err(|e| format!("bodies: {e}"))?;
    let items = keys_of(&get(&kinds, "items")).map_err(|e| format!("items: {e}"))?;
    let shifts = keys_of(&get(&kinds, "hours")).map_err(|e| format!("hours: {e}"))?;
    let thing_kinds =
        keys_of(&get(&kinds, "thing_kinds")).map_err(|e| format!("thing kinds: {e}"))?;
    let at = |what: &str, t: &Table| {
        format!(
            "{what} {}",
            t.get("key").and_then(Value::as_str).unwrap_or("?")
        )
    };
    for room in kinds.entry("rooms").or_default() {
        link(room, "parent", &rooms).map_err(|e| format!("{}: {e}", at("room", room)))?;
    }
    for duty in kinds.entry("duties").or_default() {
        let who = at("duty", duty);
        link(duty, "room", &rooms).map_err(|e| format!("{who}: {e}"))?;
        link(duty, "needs", &items).map_err(|e| format!("{who}: {e}"))?;
        link(duty, "tool", &items).map_err(|e| format!("{who}: {e}"))?;
    }
    for thing in kinds.entry("things").or_default() {
        let who = at("thing", thing);
        link(thing, "kind", &thing_kinds).map_err(|e| format!("{who}: {e}"))?;
        link(thing, "at", &rooms).map_err(|e| format!("{who}: {e}"))?;
    }
    for container in kinds.entry("containers").or_default() {
        link(container, "owner", &people)
            .map_err(|e| format!("{}: {e}", at("container", container)))?;
    }
    for resource in kinds.entry("resources").or_default() {
        let who = at("resource", resource);
        link(resource, "site", &landmarks).map_err(|e| format!("{who}: {e}"))?;
        link(resource, "work", &rooms).map_err(|e| format!("{who}: {e}"))?;
    }
    for (i, person) in kinds.entry("people").or_default().iter_mut().enumerate() {
        let who = at("resident", person);
        for (field, map) in [
            ("home", &rooms),
            ("job", &rooms),
            ("friend", &people),
            ("body", &bodies),
        ] {
            link(person, field, map).map_err(|e| format!("{who}: {e}"))?;
        }
        if let Some(Value::Table(family)) = person.get_mut("family") {
            for field in ["parents", "caregivers"] {
                if let Some(Value::Array(relatives)) = family.get_mut(field) {
                    for relative in relatives {
                        if let Value::String(key) = relative {
                            let id = people.get(key.as_str()).ok_or_else(|| {
                                format!("{who}: {field} names unknown resident {key:?}")
                            })?;
                            *relative = Value::Integer(*id);
                        }
                    }
                }
            }
        }
        if let Some(Value::Array(hours)) = person.get_mut("hours") {
            for hour in hours {
                if let Value::String(key) = hour {
                    let index = shifts
                        .get(key.as_str())
                        .ok_or_else(|| format!("{who}: unknown hour {key:?}"))?;
                    *hour = Value::Integer(*index);
                }
            }
        }
        person.insert("id".into(), Value::Integer(i as i64));
    }
    for array in ["people", "landmarks"] {
        for t in kinds.entry(array).or_default() {
            t.remove("key");
        }
    }
    for (array, list) in kinds {
        root.insert(
            array.into(),
            Value::Array(list.into_iter().map(Value::Table).collect()),
        );
    }
    Ok(root)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Files in the same folder whose names start with the same number, as
    /// one message per pair naming both. The number fixes a file's place in
    /// its kind (and so its persistent id); two files with one number in a
    /// folder are almost always a copy whose number was not changed.
    fn number_prefix_clashes(files: &[(&str, &str)]) -> Vec<String> {
        let mut seen: BTreeMap<(&str, &str), &str> = BTreeMap::new();
        let mut clashes = Vec::new();
        for (path, _) in files {
            let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
            let Some((number, _)) = name.split_once('-') else {
                continue;
            };
            if number.is_empty() || !number.bytes().all(|b| b.is_ascii_digit()) {
                continue;
            }
            if let Some(first) = seen.insert((folder, number), path) {
                clashes.push(format!(
                    "{first} and {path} share number prefix {number} in {folder}/"
                ));
            }
        }
        clashes
    }

    #[test]
    fn content_number_prefixes_clash_names_both_files() {
        let clashes = number_prefix_clashes(&[
            ("items/tools/0010-axe.toml", ""),
            ("items/tools/0010-axe-copy.toml", ""),
            ("items/meals/0010-stew.toml", ""),
            ("world/world.toml", ""),
        ]);
        assert_eq!(clashes.len(), 1, "{clashes:?}");
        assert!(clashes[0].contains("items/tools/0010-axe.toml"));
        assert!(clashes[0].contains("items/tools/0010-axe-copy.toml"));
    }

    #[test]
    fn content_number_prefixes_are_unique_within_each_folder() {
        let clashes = number_prefix_clashes(FILES);
        assert!(clashes.is_empty(), "{}", clashes.join("\n"));
    }

    /// Items share one id sequence across all their folders, so a new item
    /// that reuses a number from another folder slides every later item up
    /// by one and old saves read the wrong goods. The clashes at 0157-0163
    /// were already saved that way; they stay as they are.
    #[test]
    fn new_item_numbers_are_unique_across_folders() {
        let mut seen: BTreeMap<u32, &str> = BTreeMap::new();
        let mut clashes = Vec::new();
        for &(path, _) in FILES.iter().filter(|(p, _)| p.starts_with("items/")) {
            let name = path.rsplit('/').next().unwrap_or(path);
            let Some(number) = name.split_once('-').and_then(|(n, _)| n.parse().ok()) else {
                continue;
            };
            if let Some(first) = seen.insert(number, path)
                && !(157..=163).contains(&number)
            {
                clashes.push(format!("{first} and {path} share item number {number}"));
            }
        }
        assert!(clashes.is_empty(), "{}", clashes.join("\n"));
    }

    #[test]
    fn keys_become_positions_in_file_name_order() {
        let table = assemble(&[
            ("rooms/x/0001-b.toml", "key=\"b\"\nparent=\"a\""),
            ("rooms/x/0000-a.toml", "key=\"a\"\nparent=\"a\""),
            ("rooms/x/10000-d.toml", "key=\"d\"\nparent=\"a\""),
            ("rooms/x/9999-c.toml", "key=\"c\"\nparent=\"a\""),
            ("bodies/0000-human.toml", "key=\"human\"\nname=\"human\""),
            (
                "people/x/0000-p.toml",
                "key=\"p\"\n[identity]\nbody=\"human\"\n[place]\nhome=\"b\"\njob=\"a\"\n[relations]\nfriend=\"p\"",
            ),
        ])
        .unwrap();
        let rooms = table["rooms"].as_array().unwrap();
        assert_eq!(rooms[0]["key"].as_str(), Some("a"));
        assert_eq!(rooms[1]["parent"].as_integer(), Some(0));
        assert_eq!(rooms[2]["key"].as_str(), Some("c"));
        assert_eq!(rooms[3]["key"].as_str(), Some("d"));
        let p = &table["people"].as_array().unwrap()[0];
        assert_eq!(p["home"].as_integer(), Some(1));
        assert_eq!(p["job"].as_integer(), Some(0));
        assert_eq!(p["id"].as_integer(), Some(0));
        assert!(p.get("key").is_none() && p.get("identity").is_none());
    }

    #[test]
    fn stray_files_and_dangling_references_are_refused() {
        assert!(
            assemble(&[("misc/0.toml", "a=1")])
                .unwrap_err()
                .contains("known content directory")
        );
        let dangling = [("rooms/x/0.toml", "key=\"a\"\nparent=\"nowhere\"")];
        assert!(assemble(&dangling).unwrap_err().contains("nowhere"));
        let twice = [
            ("rooms/x/0.toml", "key=\"a\""),
            ("rooms/y/1.toml", "key=\"a\""),
        ];
        assert!(assemble(&twice).unwrap_err().contains("duplicate"));
    }

    #[test]
    fn the_shipped_tree_assembles() {
        let content = crate::Content::parse(village_toml()).expect("shipped content resolves");
        assert_eq!(
            content.people.len(),
            crate::VILLAGE,
            "Update the curated roster size when adding or removing authored residents."
        );
        assert!(content.rooms.len() >= 66);
    }
}
