//! Dead City's cracked pillar (`eplrdie.cs`): it must fall where it stands at
//! Connor's first touch, not be pushed about by his empty hands.
use std::{fs, path::Path, process::Command};

#[test]
#[ignore = "requires KQ8_GAME_DIR and a graphics device"]
fn the_pillar_falls_in_place_and_connor_crosses_on_it() {
    let game = fs::canonicalize(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
    let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../kq8-artifacts/cracked-pillar/{nonce}"));
    fs::create_dir_all(&dir).unwrap();
    // Touch it, step back, jump up, walk to its end and leap to the far bank.
    // Damage is on: the liquid would kill him, and the route would fail.
    fs::write(dir.join("route.json"), r#"{"start":40,"landmarks":[
        {"name":"touch","xy":[36800,204000],"radius":120,"run":false},
        {"name":"back","xy":[36800,204900],"radius":120,"run":false},
        {"name":"hop on","xy":[36800,204800],"radius":120,"run":false,"jump_toward":[36800,203000]},
        {"name":"pillar end","xy":[36800,200900],"radius":120,"run":false,"z":1414,"z_tolerance":100},
        {"name":"leap","xy":[36800,200650],"radius":120,"run":true,"jump_toward":[36800,195000],"running_jump":true},
        {"name":"far bank","xy":[36800,194300],"radius":250,"run":false}]}"#).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_kq8-viewer"))
        .current_dir(&dir)
        .env("KQ8_SAVE_DIR", dir.join("saves"))
        .arg("--game")
        .arg(&game)
        .args(["--windowed", "--sound", "off", "--no-ai", "--camera", "classic", "--world", "DeadCity"])
        .args(["--console", "move Connor 0 36800 205000 -1 0 0 0,10", "--walk-route", "route.json"])
        .args(["--updates", "300", "--frames", "60000"])
        .output()
        .unwrap();
    fs::write(dir.join("stdout.log"), &out.stdout).unwrap();
    assert!(out.status.success(), "inspect {}", dir.display());
    let logs = dir.join("kq8-artifacts/logs");
    let connor = fs::read_to_string(logs.join("connor.log")).unwrap();
    assert!(!connor.contains("pushed Pillar.SR1"), "the pillar was pushed; inspect {}", dir.display());
    let doors = fs::read_to_string(logs.join("doors.log")).unwrap();
    assert!(doors.contains("eplrdie.cs line 5: getLoc Pillar.SR1: 36800 203632 "), "it did not fall in place; inspect {}", dir.display());
    assert_eq!(doors.matches("script eplrdie.cs Pillar.SR1 Cue").count(), 1, "inspect {}", dir.display());
    let viewer = fs::read_to_string(logs.join("viewer.log")).unwrap();
    assert!(viewer.contains("walk-route at far bank"), "Connor did not get across; inspect {}", dir.display());
}
