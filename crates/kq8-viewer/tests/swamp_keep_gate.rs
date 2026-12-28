//! The Swamp tower's iron gate (`keepgate`): it stops Connor while closed, and
//! lets him in once an arrow on the pulley has opened it (`switch01.cs`).
use std::{fs, path::Path, process::Command};

/// Walks Connor north at the gate; returns `connor.log`, `doors.log` and his last y.
fn walk_at_the_gate(name: &str, extra: &[&str]) -> (String, String, f32) {
    let game = fs::canonicalize(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
    let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../kq8-artifacts/swamp-keep-gate/{nonce}-{name}"));
    fs::create_dir_all(&dir).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_kq8-viewer"))
        .current_dir(&dir)
        .env("KQ8_SAVE_DIR", dir.join("saves"))
        .arg("--game")
        .arg(&game)
        .args(["--windowed", "--sound", "off", "--no-ai", "--god", "--camera", "classic", "--world", "Swamp"])
        .args(["--at", "159632,19500,3.14", "--command", "deleteObject Swmpwich,10"])
        .args(["--command", "KQMonster::inventory Connor INVITEM_ShortBow 1,20", "--command", "KQConner::setDoMode 1,35"])
        .args(["--hold", "1,0,0,200,520", "--updates", "540", "--frames", "60000"])
        .args(extra)
        .output()
        .unwrap();
    fs::write(dir.join("stdout.log"), &out.stdout).unwrap();
    assert!(out.status.success(), "inspect {}", dir.display());
    let logs = dir.join("kq8-artifacts/logs");
    let connor = fs::read_to_string(logs.join("connor.log")).unwrap();
    let doors = fs::read_to_string(logs.join("doors.log")).unwrap();
    // The table's columns: update time_s x y z ...
    let y = connor.lines().rev().find_map(|l| {
        let w: Vec<&str> = l.split_whitespace().collect();
        w.first()?.parse::<u64>().ok()?;
        w.get(3)?.parse::<f32>().ok()
    });
    (connor, doors, y.unwrap_or_else(|| panic!("no position; inspect {}", dir.display())))
}

#[test]
#[ignore = "requires KQ8_GAME_DIR and a graphics device"]
fn the_gate_stops_connor_until_the_pulley_is_shot() {
    let (connor, _, y) = walk_at_the_gate("closed", &[]);
    assert!(connor.contains("across pass hit keepgate"), "the closed gate must stop him");
    assert!(y < 24_700.0, "he went through the closed gate, to y {y}");

    let (connor, doors, y) = walk_at_the_gate("open", &["--aim", "switch01,90"]);
    assert!(doors.contains("switch01.cs line 18: collisionType keepgate -9312: 0x2020 -> 0x0"), "the arrow did not open the gate");
    assert!(!connor.contains("hit keepgate"), "the open gate still stops him");
    assert!(y > 30_000.0, "he did not get into the tower, only to y {y}");
}
