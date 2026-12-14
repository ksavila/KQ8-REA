//! Resume at the first wizard meeting, enter the windmill and earn the Small Axe.
//! By default the New Game route earns the wizard checkpoint in a separate process.
#[path = "support/daventry.rs"]
mod daventry;
#[path = "support/windmill.rs"]
mod windmill;

use serde_json::Value;
use std::{fs, path::Path, process::Command};

fn quantity(slot: &Value, name: &str) -> i64 {
    slot["journey"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| {
            i["kind"]
                .as_str()
                .is_some_and(|k| k.eq_ignore_ascii_case(name))
        })
        .map(|i| i["quantity"].as_i64().unwrap())
        .sum()
}

#[test]
#[ignore = "requires KQ8_GAME_DIR and a graphics device"]
fn wizard_to_windmill_archer_bale_and_axe() {
    let game = daventry::game();
    let root = daventry::test_root("windmill-route");
    let slots = root.join("slots");
    fs::create_dir_all(&slots).unwrap();
    let supplied = std::env::var_os("KQ8_WIZARD_SLOT");
    if let Some(existing) = &supplied {
        fs::copy(existing, slots.join("slot-1.json")).expect("copy the earned wizard slot");
    } else {
        daventry::earn_magic_map(&game, &root);
    }
    let read_slot = |file: &str| -> Value {
        serde_json::from_slice(&fs::read(slots.join(file)).unwrap()).unwrap()
    };
    let start = read_slot("slot-1.json");
    assert!(start["world"]
        .as_str()
        .is_some_and(|s| s.eq_ignore_ascii_case("daventry")));
    assert_eq!(start["journey"]["god_mode"], false);
    assert_eq!(start["journey"]["ai_off"], false);
    assert_eq!(quantity(&start, "INVITEM_MagicMap"), 1);
    assert_eq!(quantity(&start, "INVITEM_SmallAx"), 0);
    let mushrooms = quantity(&start, "INVITEM_Mushroom");
    let shields = quantity(&start, "INVITEM_Invulnerable");
    if supplied.is_none() {
        assert_eq!(mushrooms, 0);
        assert_eq!(shields, 0);
    }
    windmill::earn_axe(&game, &root);
    let replay = root.join("windmill");
    let log = |name: &str| fs::read_to_string(replay.join("kq8-artifacts/logs").join(name)).unwrap();
    let viewer = log("viewer.log");
    let hillside = read_slot("slot-2.json");
    assert_eq!(quantity(&hillside, "INVITEM_Mushroom"), mushrooms + 5);
    assert_eq!(quantity(&hillside, "INVITEM_Invulnerable"), shields);

    let fight = log("fight.log");
    for case in [131, 137, 142, 149] {
        if case == 131 && start["journey"]["helps_asked"].as_array().unwrap()
            .iter().any(|v| v == "0x83")
        {
            // The cottage route has already shown the first mushroom help.
            assert!(!viewer.contains("starting help: 500.MSG case 131 opened"));
            continue;
        }
        assert!(viewer.contains(&format!("starting help: acknowledged case {case}")),
            "case {case} was not acknowledged; inspect {}", replay.display());
    }
    assert!(fight
        .lines()
        .any(|l| l.contains("Do (confists.anm/") && l.contains("hits sprigwnd1")));
    assert!(fight.contains("sprigwnd1: dies (rule 30)"));
    let connor = log("connor.log");
    assert!(connor
        .lines()
        .any(|l| l.contains("push touch haybail.01 (physical,")
            && l.contains(" -> Push;")
            && l.contains("moved (")));
    let doors = log("doors.log");
    let checks: Vec<_> = doors
        .lines()
        .filter(|l| l.contains("checkDistance Connor") && l.contains(" to ax ("))
        .collect();
    assert_eq!(checks.len(), 2, "inspect {}", replay.display());
    assert!(
        checks[0].contains("> 1700: 0") && checks[1].contains("<= 1700: 1"),
        "the original axe script must reject the floor and accept the hay bale: {checks:?}"
    );
    let second_tick = checks[1]
        .strip_prefix("update ")
        .unwrap()
        .split_once(':')
        .unwrap()
        .0;
    let feet = connor
        .lines()
        .find(|l| l.split_whitespace().next() == Some(second_tick))
        .unwrap();
    let fields: Vec<_> = feet.split_whitespace().collect();
    assert!(
        fields[4].parse::<f32>().unwrap() > 16_000.
            && fields[5] == "true"
            && feet.contains(" haybail.01 "),
        "the click must land with Connor standing on the bale: {feet}"
    );
    assert!(doors.contains("sendEvent 0 Connor KQStatsChangeRequestEvent 0 0 0 0 25"));
    assert!(doors.contains("loadKQ henchtp.kq: Henchtp comes into the world"));
    let end = read_slot("slot-3.json");
    assert_eq!(quantity(&end, "INVITEM_SmallAx"), 1);
    assert_eq!(quantity(&end, "INVITEM_MagicMap"), 1);
    assert_eq!(quantity(&end, "INVITEM_Invulnerable"), shields);
    assert_eq!(end["journey"]["ai_off"], false);
    assert_eq!(end["journey"]["god_mode"], false);
    assert!(end["journey"]["stats"]["stats"][0].as_i64().unwrap() > 0);
    let props = &end["kept"]["daventry"]["prop_placements"];
    assert_eq!(
        props["ax"]["position"],
        serde_json::json!([150910.0, 249914.0, 17670.0])
    );
    let final_push = connor
        .lines()
        .rev()
        .find(|line| line.contains("pushed haybail.01 by "))
        .unwrap();
    let xyz = final_push
        .split_once("now at (")
        .unwrap()
        .1
        .trim_end_matches(')');
    let logged: Vec<f64> = xyz.split(", ").map(|v| v.parse().unwrap()).collect();
    for (saved, logged) in props["haybail.01"]["position"]
        .as_array()
        .unwrap()
        .iter()
        .zip(logged)
    {
        assert!(
            (saved.as_f64().unwrap() - logged).abs() < 0.11,
            "{final_push}"
        );
    }
    verify_reloaded_windmill(&game, &root, &slots.join("slot-3.json"), &end);
}

fn verify_reloaded_windmill(game: &Path, root: &Path, earned_slot: &Path, end: &Value) {
    let dir = root.join("windmill-reloaded");
    let slots = dir.join("slots");
    fs::create_dir_all(&slots).unwrap();
    fs::copy(earned_slot, slots.join("slot-3.json")).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_kq8-viewer"))
        .current_dir(&dir).env("KQ8_SAVE_DIR", &slots).arg("--game").arg(game)
        .args(["--windowed", "--sound", "off", "--menu-input", "down,enter,release,enter,release",
            "--console", "KQObject::getLoc ax,10", "--click", "ax,18",
            "--key", "menu:down:down:down:enter:release:enter:release:escape:type=Restored:enter:release:escape,38",
            "--key", "menu:up:enter:release:left:enter:release,48", "--frames", "2200"])
        .output().unwrap();
    fs::write(dir.join("stderr.log"), &output.stderr).unwrap();
    let logs = dir.join("kq8-artifacts/logs");
    let viewer = fs::read_to_string(logs.join("viewer.log")).unwrap();
    assert!(
        output.status.success()
            && viewer.contains("save restored in Daventry without replaying Begin")
            && viewer.contains("RESULT: PASS"),
        "inspect {}",
        dir.display()
    );
    let locations = fs::read_to_string(logs.join("console.log")).unwrap();
    assert!(
        locations.contains("getLoc ax: 150910 249914 17670"),
        "{locations}"
    );
    let movement = fs::read_to_string(logs.join("connor.log")).unwrap();
    let feet = movement.lines().find(|l| l.starts_with("17 ")).unwrap();
    let fields: Vec<_> = feet.split_whitespace().collect();
    assert!(
        fields[4].parse::<f32>().unwrap() > 16_000.
            && fields[5] == "true"
            && feet.contains(" haybail.01 "),
        "the restored bale must support Connor: {feet}"
    );
    let again: Value = fs::read_dir(slots)
        .unwrap()
        .filter_map(|entry| serde_json::from_slice(&fs::read(entry.ok()?.path()).ok()?).ok())
        .find(|slot: &Value| slot["label"] == "Restored")
        .expect("saved again after reloading");
    assert_eq!(quantity(&again, "INVITEM_SmallAx"), 1);
    assert_eq!(again["journey"]["stats"], end["journey"]["stats"]);
    assert_eq!(
        again["kept"]["daventry"]["prop_placements"],
        end["kept"]["daventry"]["prop_placements"]
    );
}
