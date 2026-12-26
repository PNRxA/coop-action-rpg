//! Lists the levels of the game (`godot/levels`) for `src/content.rs` to compile in.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// Every `.zone` file under `dir`, by its path from there.
fn zones(dir: &Path, under: &str, out: &mut Vec<(String, PathBuf)>) {
    println!("cargo::rerun-if-changed={}", dir.display());
    let files = std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    for f in files {
        let path = f.expect("a folder that can be read").path();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let name = format!("{under}{name}");
        if path.is_dir() {
            zones(&path, &format!("{name}/"), out);
        } else if name.ends_with(".zone") {
            println!("cargo::rerun-if-changed={}", path.display());
            out.push((name, path));
        }
    }
}

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    let var = |k: &str| PathBuf::from(std::env::var_os(k).expect("cargo sets it"));
    let levels = var("CARGO_MANIFEST_DIR").join("../../godot/levels");
    let mut files = Vec::new();
    zones(&levels, "", &mut files);
    files.sort();
    let mut src = String::from("&[\n");
    for (name, path) in files {
        writeln!(src, "    ({name:?}, include_str!({path:?})),").expect("a String takes it");
    }
    src.push_str("]\n");
    std::fs::write(var("OUT_DIR").join("levels.rs"), src).expect("OUT_DIR can be written to");
}
