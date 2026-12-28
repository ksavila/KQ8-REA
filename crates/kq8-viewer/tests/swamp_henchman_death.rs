//! Swamp's Henchman: his death plays Connor's execution (`kill2`), one model
//! with both of them in it, filmed by three script cameras.
use std::{fs, path::Path, process::Command};

/// Puts both on the tower's bridge, gives Connor `weapon`, leaves the
/// Henchman 5 health and strikes him with a real swing. Returns
/// (connor.log, fight.log, doors.log, camera.log).
fn kill_with(weapon: &str, extra: &[&str]) -> [String; 4] {
    let game = fs::canonicalize(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
    let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../kq8-artifacts/swamp-henchman-death/{weapon}-{nonce}"));
    fs::create_dir_all(&dir).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_kq8-viewer"))
        .current_dir(&dir)
        .arg("--game")
        .arg(&game)
        .args(["--world", "Swamp", "--windowed", "--sound", "off", "--god", "--no-ai"])
        .args(["--command", "set Swamp::Henchman::metConnor 1,1"])
        .args(["--console", "move Connor 0 146500 31300 14530 0 0 -1.57,15"])
        .args(["--console", "move Henchman 0 148200 31300 14800 0 0 -1.57,15"])
        .args(["--command", &format!("KQMonster::inventory Connor INVITEM_{weapon} 1,20")])
        .args(["--command", "sendEvent 0 Henchman KQStatsChangeRequestEvent -845 0 0 0 0,30"])
        .args(["--command", "KQConner::setDoMode 0,40", "--swing", "Henchman,120"])
        .args(extra)
        .args(["--updates", "460", "--frames", "30000"])
        .output()
        .unwrap();
    fs::write(dir.join("stdout.log"), &output.stdout).unwrap();
    let read = |name: &str| fs::read_to_string(dir.join("kq8-artifacts/logs").join(name)).unwrap();
    assert!(output.status.success() && read("viewer.log").contains("RESULT: PASS"), "inspect {}", dir.display());
    [read("connor.log"), read("fight.log"), read("doors.log"), read("camera.log")]
}

/// The update number in the first line that has all of `words`.
fn update_of(log: &str, words: &[&str]) -> u32 {
    let line = log.lines().find(|l| words.iter().all(|w| l.contains(w))).unwrap_or_else(|| panic!("no line with {words:?}"));
    line.split_once("update ").unwrap().1.split(':').next().unwrap().parse().unwrap()
}

fn plays_whole(bank: &str, [connor, fight, doors, camera]: &[String; 4]) {
    assert_eq!(fight.matches("Henchman: dies (rule 30)").count(), 1);
    let movement = format!("{bank}/kill2");
    let start = update_of(connor, &["special kill2: special: plays kill2", &movement]);
    let end = update_of(connor, &[&format!("movement {movement} -> stop")]);
    // 149 frames at 15 per second.
    assert!((147..=151).contains(&(end - start)), "{movement} played {} updates", end - start);
    // The script turns him to -1.69; nothing turns the scene after that.
    let (_, scene) = connor.split_once("heading -1.690").expect("the script did not place him");
    assert!(!scene.contains("scripted turn update"), "the scene was turned while it played");
    // From below, while he throws the body over the edge (from 7.5 s on).
    let below = update_of(camera, &["camera moved from", "to (148000, 34103, 5000)"]);
    assert!(start < below && below < start + 112, "camera below at {below}, scene from {start}");
    let hand = update_of(doors, &["INVITEM_hmhand x1 in the world"]);
    assert!(hand > end, "the hand came before the scene's end");
    assert!(connor.contains("handsOff false"), "the keys stayed off");
}

#[test]
#[ignore = "requires KQ8_GAME_DIR and a Windows graphics device"]
fn the_execution_plays_with_the_weapon_that_killed_him() {
    for (weapon, bank) in [("SmallAx", "conaxe.anm"), ("BroadSword", "conbswd.anm"), ("Mace", "conmace.anm"),
        ("LakeSword", "consword.anm"), ("SkelKingSword", "conkng.anm")] {
        plays_whole(bank, &kill_with(weapon, &[]));
    }
}

#[test]
#[ignore = "requires KQ8_GAME_DIR and a Windows graphics device"]
fn a_weapon_without_an_execution_of_its_own_borrows_one() {
    plays_whole("conaxe.anm", &kill_with("FlameSword", &[]));
}

#[test]
#[ignore = "requires KQ8_GAME_DIR and a Windows graphics device"]
fn in_first_person_the_execution_is_still_shown_from_outside() {
    let logs = kill_with("SkelKingSword", &["--camera", "classic", "--command", "setFirstPerson,90"]);
    assert!(logs[1].contains("Connor: first person true"), "first person never came on");
    // The blow lands before he has turned round to him.
    assert!(logs[0].contains("his unfinished automatic turn dropped"), "no turn was left over");
    plays_whole("conkng.anm", &logs);
}
