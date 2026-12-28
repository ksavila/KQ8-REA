//! Dead City's girl: pushing the metal box out of her tower's trigger must
//! start her rescue scene (`girltrap.cs`, `girl.cs`).
use std::{fs, path::Path, process::Command};

#[test]
#[ignore = "requires KQ8_GAME_DIR and a graphics device"]
fn pushing_the_box_out_frees_the_girl_and_gives_control_back() {
    let game = fs::canonicalize(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
    let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../kq8-artifacts/girl-rescue/{nonce}"));
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("route.json"), r#"{"start":12,"landmarks":[{"name":"push east","xy":[71500,66605],
        "radius":150,"run":false,"until_var":{"name":"DeadCity::Girl::free","value":"1"}}]}"#).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_kq8-viewer"))
        .current_dir(&dir)
        .env("KQ8_SAVE_DIR", dir.join("saves"))
        .arg("--game")
        .arg(&game)
        .args(["--windowed", "--sound", "off", "--no-ai", "--god", "--camera", "classic", "--world", "DeadCity"])
        .args(["--console", "move Connor 0 64800 66605 -1 0 0 1.57,4", "--walk-route", "route.json"])
        .args(["--updates", "1500", "--frames", "60000"])
        .output()
        .unwrap();
    fs::write(dir.join("stdout.log"), &out.stdout).unwrap();
    assert!(out.status.success(), "inspect {}", dir.display());
    let logs = dir.join("kq8-artifacts/logs");
    let traps = fs::read_to_string(logs.join("traps.log")).unwrap();
    assert!(traps.contains("girltrap Cue 302 girlbx.02"), "the box left without its cue; inspect {}", dir.display());
    let doors = fs::read_to_string(logs.join("doors.log")).unwrap();
    let mut rest = doors.as_str();
    for step in ["script girl.cs Girl Cue 10 0", "script girl.cs Girl EndLoop exit", "girl.cs line 92: handsOff 0", "girl.cs line 101: deleteObject Girl"] {
        rest = rest.split_once(step).unwrap_or_else(|| panic!("no '{step}' in order; inspect {}", dir.display())).1;
    }
}
