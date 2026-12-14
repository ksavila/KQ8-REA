//! Exercise the original Hall of Light script through the viewer, including
//! the speech callback and both actors' movement-end notifications.
use serde_json::Value;
use std::{fs, path::Path, process::Command};

#[test]
#[ignore = "requires the GOG installation and a Windows graphics device"]
fn temple2_book_returns_control_and_light_key_opens_both_leaves_after_reload() {
    let game =
        fs::canonicalize(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
    let options = fs::read(game.join("Options.cs")).unwrap();
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../kq8-artifacts/temple2-book/{nonce}"));
    let slots = root.join("slots");
    fs::create_dir_all(&slots).unwrap();
    let route = serde_json::json!({
        "start": 10, "landmarks": [
            {"name":"push west","xy":[121530,70510],"radius":100,"run":false},
            {"name":"walk around","xy":[121650,72030],"radius":130,"run":false},
            {"name":"line up","xy":[121080,72030],"radius":120,"run":false},
            {"name":"push south","xy":[121080,69200],"radius":235,"run":false,
                "until_var":{"name":"Temple2::Book::Pushed","value":"true"}}
        ]
    });
    fs::write(root.join("book.json"), route.to_string()).unwrap();
    let run = |stage: &str, save_dir: &Path, args: &[&str]| {
        let dir = root.join(stage);
        fs::create_dir_all(&dir).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_kq8-viewer"))
            .current_dir(&dir)
            .env("KQ8_SAVE_DIR", save_dir)
            .arg("--game")
            .arg(&game)
            .args(["--windowed", "--sound", "off", "--no-ai"])
            .args(args)
            .output()
            .unwrap();
        fs::write(dir.join("stdout.log"), &output.stdout).unwrap();
        fs::write(dir.join("stderr.log"), &output.stderr).unwrap();
        let logs = dir.join("kq8-artifacts/logs");
        let viewer = fs::read_to_string(logs.join("viewer.log")).unwrap();
        assert!(
            output.status.success() && viewer.contains("RESULT: PASS"),
            "inspect {}",
            dir.display()
        );
        logs
    };
    // Diagnostic setup only. Start Connor beside the untouched pedestal.
    // The trigger, dialogue, movement ends and key spawn all have to
    // happen in the game. Never supply a cue, a quest flag or a key.
    let first = run("push", &slots, &[
        "--world", "temple2",
        "--command", "move Connor 0 123930 70510 6980 0 0 -1.57,4",
        "--walk-route", "../book.json",
        "--hold", "1,0,0,515,551",
        "--aim", "litekey,575",
        "--key", "menu:down:down:enter:release:enter:release:escape:type=LightKey:enter:release:down:down:down:enter:release:left:enter:release,610",
        "--updates", "675", "--frames", "16000",
    ]);
    let connor = fs::read_to_string(first.join("connor.log")).unwrap();
    let mut rest = connor.as_str();
    for marker in [
        "pushed pushbook",
        "handsOff true",
        "hallight.anm/one",
        "hallight.anm/stop",
        "hallight.anm/three",
        "handsOff false",
    ] {
        rest = rest
            .split_once(marker)
            .unwrap_or_else(|| panic!("missing {marker} in {}", first.display()))
            .1;
    }
    assert!(
        !connor.contains("pushed pushbk3"),
        "finished pedestal moved in {}",
        first.display()
    );
    let scene = fs::read_to_string(first.join("doors.log")).unwrap();
    let mut rest = scene.as_str();
    for marker in [
        "pushbk2 Cue 300 0 one",
        "pushbk2 TalkComplete",
        "pushbk2 Cue 300 0 three",
        "changeAnmFile Connor conner.anm",
        "pushbk2 EndLoop four",
        "pushbk2 EndLoop five",
        "loadKQ litekey.kq: a new copy",
        "set Temple2::Book::Pushed = 'true'",
        "KQCamera::follow Connor",
        "handsOff 0",
        "litekey ConnorAction do do",
    ] {
        rest = rest
            .split_once(marker)
            .unwrap_or_else(|| panic!("missing {marker} in {}", first.display()))
            .1;
    }
    let read_slot = |n| -> Value {
        let path = slots.join(format!("slot-{n}.json"));
        serde_json::from_slice(
            &fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display())),
        )
        .unwrap()
    };
    let saved = read_slot(1);
    assert_eq!(saved["label"], "LightKey");
    let has_key = |save: &Value| {
        save["journey"]["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["kind"] == "INVITEM_LightKey" && item["quantity"] == 1)
    };
    assert!(
        has_key(&saved),
        "missing key after pickup, inspect {}",
        first.display()
    );
    // Shorten travel to the lock. Select the earned key on the quest
    // strip and aim at the door. No script or inventory state is injected.
    let second = run("unlock", &slots, &[
        "--menu-input", "down,enter,release,enter,release",
        "--command", "move Connor 0 99600 95300 6750 0 0 3.14,6",
        "--key", "left:IDCTL_INVBAR_QUESTR,11",
        "--key", "left:IDCTL_INVBAR_QUESTR,13",
        "--key", "left:IDCTL_INVBAR_QUEST7,16",
        "--aim", "door01a,27",
        "--key", "menu:down:down:down:enter:release:enter:release:escape:type=DoorOpen:enter:release:down:down:down:enter:release:left:enter:release,80",
        "--updates", "115", "--frames", "3000",
    ]);
    let opened = read_slot(2);
    assert_eq!(opened["label"], "DoorOpen");
    assert!(!has_key(&opened));
    let items = fs::read_to_string(second.join("items.log")).unwrap();
    assert!(
        items.contains("(INVITEM_LightKey) in hand: accepted"),
        "inspect {}",
        second.display()
    );
    let viewer = fs::read_to_string(second.join("viewer.log")).unwrap();
    assert!(
        viewer.contains("restored non-pushable collider for pushbk3"),
        "inspect {}",
        second.display()
    );
    for save in [&saved, &opened] {
        let temple = &save["kept"]["temple2"];
        assert!(temple["vars"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v[0] == "Temple2::Book::Pushed" && v[1] == "true"));
        assert!(temple["gone"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s == "litekey"));
        let pedestal = temple["object_copies"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["name"] == "pushbk3")
            .expect("completed pedestal");
        assert_eq!(
            pedestal["placement"]["position"],
            serde_json::json!([121000.0, 68740.0, 6755.0])
        );
    }
    for leaf in ["door01a", "door01b"] {
        assert_eq!(
            opened["kept"]["temple2"]["interactions"]["doors"][leaf]["state"],
            "Opened"
        );
    }
    // Reload the open door by itself. Walk through the physical opening
    // and collect the armour on the far side with an ordinary camera ray.
    let after = root.join("after-door");
    fs::create_dir_all(&after).unwrap();
    fs::copy(slots.join("slot-2.json"), after.join("slot-1.json")).unwrap();
    let route = serde_json::json!({
        "start": 5, "landmarks": [
            {"name":"doorway","xy":[99960,97420],"radius":180,"run":false},
            {"name":"armor","xy":[99925,101650],"radius":240,"run":true,"aim":"armor"}
        ]
    });
    fs::write(root.join("armor.json"), route.to_string()).unwrap();
    let third = run("armor", &after, &[
        "--menu-input", "down,enter,release,enter,release",
        "--walk-route", "../armor.json",
        "--key", "menu:down:down:down:enter:release:enter:release:escape:type=TempleArmor:enter:release:down:down:down:enter:release:left:enter:release,380",
        "--updates", "415", "--frames", "10000",
    ]);
    let final_save: Value =
        serde_json::from_slice(&fs::read(after.join("slot-2.json")).unwrap()).unwrap();
    let inventory = final_save["journey"]["items"].as_array().unwrap();
    for category in ["INVITEM_TempleArmor", "INVITEM_MarbleTablet2"] {
        assert_eq!(
            inventory
                .iter()
                .filter(|item| item["kind"] == category && item["quantity"] == 1)
                .count(),
            1,
            "expected {category} after walking through the open door, inspect {}",
            third.display()
        );
    }
    assert!(!inventory
        .iter()
        .any(|item| item["kind"] == "INVITEM_MarbleTablet1" || item["kind"] == "INVITEM_LightKey"));
    assert_eq!(fs::read(game.join("Options.cs")).unwrap(), options);
}
