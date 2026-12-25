//! Dead City's tower from the climb to the fall: the greeting, the fight, the knock-backs.
use std::{fs, path::{Path, PathBuf}, process::Command};

/// The real rope climb from the ground, then `more`. God mode only keeps
/// Connor alive. Returns the run's folder and its viewer, fight and traps logs.
fn climb(name: &str, updates: u32, more: Vec<String>) -> (PathBuf, [String; 3]) {
    let game = fs::canonicalize(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../kq8-artifacts/tower-climb/{name}-{nonce}"));
    fs::create_dir_all(&dir).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_kq8-viewer"))
        .current_dir(&dir).env("KQ8_SAVE_DIR", dir.join("slots"))
        .arg("--game").arg(&game)
        .args([
            "--windowed", "--sound", "off", "--world", "DeadCity", "--god", "--camera", "classic",
            "--command", "KQMonster::inventory Connor INVITEM_RopeAndHook 1,1",
            "--console", "move Connor 0 182000 123862 4600 0 0 1.5,30",
            "--hold", "1,0,0,40,43", "--key", "left:IDCTL_INVBAR_ROPE,60", "--aim-center", "66",
            "--hold", "1,0,0,150,300", "--frames", "60000",
        ])
        .args(["--updates".into(), updates.to_string()]).args(more).output().unwrap();
    fs::write(dir.join("stderr.log"), &output.stderr).unwrap();
    let logs = ["viewer.log", "fight.log", "traps.log"]
        .map(|log| fs::read_to_string(dir.join("kq8-artifacts/logs").join(log)).unwrap());
    assert!(output.status.success() && logs[0].contains("RESULT: PASS"), "inspect {}", dir.display());
    (dir, logs)
}

/// The texts are in the log, in this order.
fn in_order(dir: &Path, log: &str, texts: &[&str]) {
    let mut from = 0;
    for text in texts {
        let at = log[from..].find(text).unwrap_or_else(|| panic!("no '{text}' after byte {from}; inspect {}", dir.display()));
        from += at + text.len();
    }
}

#[test]
#[ignore = "requires KQ8_GAME_DIR and a Windows graphics device"]
fn climbing_the_tower_plays_the_greeting_and_the_skeleton_attacks() {
    let (dir, [_, fight, traps]) = climb("greeting", 530, vec![]);
    in_order(&dir, &fight, &["tower greeting: Connor got off the rope", "tower line 2000 16 0 18 1", "tower Cue 201", "Skeltowr: attack (rule 7", "Connor: hit by Skeltowr"]);
    in_order(&dir, &traps, &["tower greeting: applied: handsOff true", "tower greeting: applied: cut to the spot", "tower greeting ends: applied: flight", "tower skeleton: applied: handsOff false"]);
    assert!(!fight.contains("2000 16 0 98 1"), "no potion runs; inspect {}", dir.display());
}

#[test]
#[ignore = "requires KQ8_GAME_DIR and a Windows graphics device"]
fn knock_backs_push_the_skeleton_off_the_tower() {
    // A swing every 20 updates and a short step forward before every third
    // (closer steps make Connor slide round the skeleton).
    let mut more: Vec<String> = Vec::new();
    for n in (430..1400).step_by(20) {
        more.extend(["--swing".into(), format!("Skeltowr,{}", n + 8)]);
        if (n - 430) % 60 == 0 {
            more.extend(["--hold".into(), format!("1,0,0,{n},{}", n + 7)]);
        }
    }
    let (dir, [viewer, fight, _]) = climb("fall", 1500, more);
    in_order(&dir, &fight, &["tower Cue 201", "flinches: 'reactback'", "flinches: 'reactback'", "no support 400 behind, starts the fall", "INVITEM_ChainMailShirt x1", "tower fallend ended"]);
    assert!(viewer.contains("Skeltowr died (fighting.md rule 32): applied: Skeltowr deleted"), "inspect {}", dir.display());
}
