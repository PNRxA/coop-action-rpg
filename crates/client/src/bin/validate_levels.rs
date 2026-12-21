//! Level validator: parses every zone in `godot/levels/` (or the directory given as the first
//! argument) and checks that exits link up, the world map doesn't overlap and every zone is
//! reachable. Run with `just levels` or `cargo run -p coop-client --bin validate-levels`.

use std::path::PathBuf;
use std::process::ExitCode;

use coop_client::logic::world::WorldDef;

fn main() -> ExitCode {
    let dir = std::env::args().nth(1).map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../godot/levels"),
        PathBuf::from,
    );
    match WorldDef::load_dir(&dir) {
        Ok(w) => {
            for z in w.zones.values() {
                println!(
                    "ok  {:<18} {:>3}x{:<3} {:<8} exits: {}",
                    z.id,
                    z.width,
                    z.height,
                    z.biome.id(),
                    z.exits
                        .iter()
                        .map(|e| format!("{}->{}:{}", e.digit, e.target_zone, e.target_exit))
                        .collect::<Vec<_>>()
                        .join(" ")
                );
            }
            println!("{} zones valid (start: {})", w.zones.len(), w.start);
            ExitCode::SUCCESS
        }
        Err(errs) => {
            for e in &errs {
                eprintln!("error: {e}");
            }
            eprintln!("{} problem(s) in {}", errs.len(), dir.display());
            ExitCode::FAILURE
        }
    }
}
