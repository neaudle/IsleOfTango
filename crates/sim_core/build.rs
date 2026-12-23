//! Embed every `.toml` file under `content/` so the island is assembled from
//! whatever the tree contains. Adding, moving or deleting a content file needs
//! no Rust edit; the loader in `src/layout/tree.rs` decides what each file is
//! from the directory it sits in.
use std::{
    env, fs,
    path::{Path, PathBuf},
};

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", dir.display()))
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            walk(&path, out);
        } else if path.extension().is_some_and(|e| e == "toml") {
            out.push(path);
        }
    }
}

fn main() {
    let root = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../content");
    let root = root.canonicalize().expect("content directory");
    println!("cargo:rerun-if-changed={}", root.display());
    let mut files = Vec::new();
    walk(&root, &mut files);
    let mut code = String::from("pub(super) const FILES: &[(&str, &str)] = &[\n");
    let mut resident_count = 0;
    for file in files {
        let rel = file
            .strip_prefix(&root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        if rel.starts_with("people/") {
            resident_count += 1;
        }
        let abs = file.to_string_lossy().replace('\\', "/");
        let abs = abs.strip_prefix("//?/").unwrap_or(&abs);
        code.push_str(&format!("    ({rel:?}, include_str!({abs:?})),\n"));
    }
    code.push_str("];\n");
    code.push_str(&format!(
        "pub(crate) const AUTHORED_RESIDENT_COUNT: usize = {resident_count};\n"
    ));
    fs::write(
        Path::new(&env::var("OUT_DIR").unwrap()).join("content_files.rs"),
        code,
    )
    .unwrap();
}
