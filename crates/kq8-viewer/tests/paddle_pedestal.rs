//! Dead City's paddle pedestals (`scary.cs`): the first paddle placed makes
//! Connor turn away and walk to a spot close by. Standing beside that spot
//! he circled it for ever with the keys off (`connor_auto.rs`).
use std::{fs, path::Path, process::Command};

/// Puts Connor at `from` (x, y, z, heading), clicks `pedestal` with the
/// paddle in his hand and expects the scene to give control back.
fn place(pedestal: &str, from: &str) {
    let game = fs::canonicalize(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
    let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../kq8-artifacts/paddle-pedestal/{nonce}-{pedestal}"));
    fs::create_dir_all(&dir).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_kq8-viewer"))
        .current_dir(&dir)
        .env("KQ8_SAVE_DIR", dir.join("saves"))
        .arg("--game")
        .arg(&game)
        .args(["--windowed", "--sound", "off", "--no-ai", "--god", "--world", "DeadCity", "--item", "INVITEM_Paddle"])
        .args(["--console", &format!("move Connor 0 {from},20"), "--click", &format!("{pedestal},40"), "--updates", "160"])
        .output()
        .unwrap();
    assert!(out.status.success(), "inspect {}", dir.display());
    let doors = fs::read_to_string(dir.join("kq8-artifacts/logs/doors.log")).unwrap();
    assert!(doors.contains("scary.cs line 16: pointAndCue") || doors.contains("scary.cs line 23: pointAndCue"), "the close-by scene did not start; inspect {}", dir.display());
    assert!(doors.contains(&format!("script scary.cs {pedestal} Cue 50 0")), "Connor never arrived; inspect {}", dir.display());
    assert!(doors.contains("scary.cs line 59: handsOff 0"), "control never came back; inspect {}", dir.display());
}

#[test]
#[ignore = "requires KQ8_GAME_DIR and a graphics device"]
fn a_paddle_placed_from_beside_the_walk_target_gives_control_back() {
    place("Scary3", "175300 65100 1100 0 0 3.14");
    place("Scary4", "189100 67900 1100 0 0 0");
}
