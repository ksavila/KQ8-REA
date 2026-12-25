//! Arriving through a portal onto a building's floor (world-change.md rule
//! 20.1): Connor stands at the portal's place from the first update. Left at
//! the world's own start until then, he fell through the floor, which the
//! distance test had taken out of the collision world.
use std::{fs, path::Path, process::Command};

/// Runs the viewer in `from` and returns Connor's (x, y, z) at each update
/// after the change to `to`.
fn arrive(from: &str, to: &str, args: &[&str]) -> Vec<[f32; 3]> {
    let game = fs::canonicalize(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
    let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../kq8-artifacts/portal-arrival/{nonce}-{from}"));
    fs::create_dir_all(&dir).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_kq8-viewer"))
        .current_dir(&dir)
        .env("KQ8_SAVE_DIR", dir.join("saves"))
        .arg("--game")
        .arg(&game)
        .args(["--windowed", "--sound", "off", "--no-ai", "--god", "--world", from])
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "inspect {}", dir.display());
    let log = fs::read_to_string(dir.join("kq8-artifacts/logs/connor.log")).unwrap();
    let change = format!("== world change: {from} -> {to} ");
    let (_, after) = log.rsplit_once(&change).unwrap_or_else(|| panic!("no change to {to}; inspect {}", dir.display()));
    let rows: Vec<[f32; 3]> = after
        .lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            words.next()?.parse::<u64>().ok()?;
            let numbers: Vec<f32> = words.skip(1).take(3).filter_map(|w| w.parse().ok()).collect();
            numbers.try_into().ok()
        })
        .collect();
    assert!(rows.len() > 5, "too few updates in {to}; inspect {}", dir.display());
    rows
}

#[test]
#[ignore = "requires KQ8_GAME_DIR and a graphics device"]
fn leaving_the_castle_lands_on_the_cave_floor() {
    // The castle's own exit and its question. On this first visit
    // Daventry's opening scene moves him away after the first update.
    let rows = arrive("CastleD", "Daventry", &[
        "--console", "move Connor 0 6005 111600 195 0 0 0,22", "--key", "popup:yes,22", "--frames", "420",
    ]);
    assert_eq!(rows[0], [158_281.0, 305_600.0, 9_781.0], "{:?}", &rows[..5]);
}

#[test]
#[ignore = "requires KQ8_GAME_DIR and a graphics device"]
fn ice_world_teleporter_lands_on_the_barren_floor() {
    let rows = arrive("IceWorld", "Barren", &["--console", "goworld portal teleport.kq,20", "--frames", "420"]);
    assert!(rows.iter().all(|r| r[2] > 3_200.0), "fell through the floor: {:?}", &rows[..8.min(rows.len())]);
}
