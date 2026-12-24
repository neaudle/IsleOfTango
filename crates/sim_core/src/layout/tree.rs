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
