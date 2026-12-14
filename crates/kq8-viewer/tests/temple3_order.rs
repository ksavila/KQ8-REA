//! Exercise the Archon, the Hall of Order and the return through both
//! doorways in a fresh viewer process after picking up the Order Key.
use serde_json::{json, Value};
use std::{fs, path::Path, process::Command};

#[test]
#[ignore = "requires the GOG installation and a Windows graphics device"]
fn temple3_order_key_and_solved_board_survive_the_walk_back_after_reload() {
    let game =
        fs::canonicalize(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
    let options = fs::read(game.join("Options.cs")).unwrap();
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../kq8-artifacts/temple3-order/{nonce}"));
    let slots = root.join("slots");
    fs::create_dir_all(&slots).unwrap();
    let viewer = || {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_kq8-viewer"));
        cmd.env("KQ8_SAVE_DIR", &slots)
            .arg("--game")
            .arg(&game)
            .args(["--windowed", "--sound", "off", "--no-ai"]);
        cmd
    };
    let run = |stage: &str, cmd: &mut Command| {
        let dir = root.join(stage);
        fs::create_dir_all(&dir).unwrap();
        let output = cmd.current_dir(&dir).output().unwrap();
        fs::write(dir.join("stdout.log"), &output.stdout).unwrap();
        fs::write(dir.join("stderr.log"), &output.stderr).unwrap();
        let logs = dir.join("kq8-artifacts/logs");
        let log = fs::read_to_string(logs.join("viewer.log")).unwrap();
        assert!(
            output.status.success() && log.contains("RESULT: PASS"),
            "inspect {}",
            dir.display()
        );
        assert_eq!(fs::read(game.join("Options.cs")).unwrap(), options);
        (log, fs::read_to_string(logs.join("doors.log")).unwrap())
    };
    // From manual-tests/Temple3-solution.md. Set up Connor's feet and
    // facing before each push. Only forward movement can move the tiles.
    // Each row gives x, y, heading and direction, tile number, chain length.
    const NORTH: (&str, &str) = ("3.14159", "Up");
    const WEST: (&str, &str) = ("-1.5708", "Left");
    const EAST: (&str, &str) = ("1.5708", "Right");
    const SOUTH: (&str, &str) = ("0", "Down");
    let pushes = [
        (99220, 129235, NORTH, 3, 3),
        (101515, 131530, WEST, 8, 3),
        (98485, 130750, EAST, 3, 3),
        (99220, 133045, SOUTH, 5, 2),
        (97705, 131530, EAST, 1, 3),
        (101515, 129970, WEST, 7, 2),
        (100780, 132265, SOUTH, 8, 2),
        (102295, 130750, WEST, 6, 4),
        (99220, 129235, NORTH, 2, 3),
        (100000, 132265, SOUTH, 5, 3),
        (100735, 129190, WEST, 7, 1),
        (98485, 131530, EAST, 3, 1),
        (99220, 130015, NORTH, 2, 1),
        (98485, 131530, EAST, 2, 2),
        (99220, 128455, NORTH, 7, 1),
        (99220, 133045, SOUTH, 1, 1),
        (97705, 130750, EAST, 4, 1),
    ];
    let mut solve = viewer();
    solve.args([
        "--world",
        "temple3",
        "--command",
        "move Connor 0 99337 119183 3600 0 0 -2.313,4",
        "--key",
        "physical:C,9",
        "--aim",
        "Archon,20",
    ]);
    for (i, (x, y, (heading, _), _, _)) in pushes.iter().enumerate() {
        let start = 256 + 42 * i;
        solve
            .arg("--command")
            .arg(format!("move Connor 0 {x} {y} 4110 0 0 {heading},{start}"))
            .arg("--hold")
            .arg(format!("1,0,0,{},{}", start + 4, start + 24));
    }
    solve.args([
        "--command", "move Connor 0 100000 138650 4200 0 0 3.14159,1070",
        "--aim", "NoName0,1090",
        "--key", "menu:down:down:enter:release:enter:release:escape:type=Order:enter:release:down:down:down:enter:release:left:enter:release,1130",
        "--updates", "1160", "--frames", "26000",
    ]);
    let (_, scene) = run("solve", &mut solve);
    let mut rest = scene.as_str();
    let mut expect = |marker: &str| {
        rest = rest
            .split_once(marker)
            .unwrap_or_else(|| panic!("missing {marker} in {}", root.display()))
            .1;
    };
    expect("script archon.cs Archon ConnorAction do do");
    expect("set Temple3::OrderDoor::Closed = 'false'");
    expect("script archon.cs Archon TalkComplete");
    expect("script archon.cs Archon EndLoop byebye");
    expect("handsOff 0");
    assert_eq!(scene.matches("KQPushTile push ").count(), pushes.len());
    for (_, _, (_, direction), tile, count) in pushes {
        expect(&format!(
            "order{tile:02}: KQPushTile push {direction}: {count} tile(s) moved, blocked=false"
        ));
    }
    expect("Hall of Order solved: Cue 1 sent to door03a");
    expect("script door03.cs door03a Cue 1 0");
    expect("object order04: movement 'right' finished");
    expect("set Temple3::KeyDoor::Closed = 'false'");
    expect("script door03.cs door03a Cue 4 0");
    expect("handsOff 0");
    expect("script keyget.cs NoName0 ConnorAction do do");
    let check_slot = |n, label: &str| {
        let path = slots.join(format!("slot-{n}.json"));
        let save: Value = serde_json::from_slice(
            &fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display())),
        )
        .unwrap();
        assert_eq!(save["label"], label);
        let temple = &save["kept"]["temple3"];
        let state = &temple["interactions"];
        assert_eq!(state["push_tiles"]["solved"], true);
        assert_eq!(
            state["push_tiles"]["cells"],
            json!({
                "order01":11, "order02":12, "order03":13,
                "order04":21, "order05":22, "order06":23,
                "order07":31, "order08":32, "order09":33
            })
        );
        for door in ["Temple3::OrderDoor::Closed", "Temple3::KeyDoor::Closed"] {
            assert!(temple["vars"]
                .as_array()
                .unwrap()
                .contains(&json!([door, "false"])));
        }
        for leaf in ["door02a", "door02b", "door03a", "door03b"] {
            assert_eq!(state["doors"][leaf]["state"], "Opened", "{label} {leaf}");
        }
        let keys: Vec<_> = save["journey"]["items"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|item| item["kind"] == "INVITEM_OrderKey")
            .collect();
        assert_eq!(keys.len(), 1);
        assert_eq!(keys[0]["quantity"], 1);
        assert_eq!(keys[0]["place"]["Carried"], "Connor");
        assert!(temple["gone"]
            .as_array()
            .unwrap()
            .contains(&json!("noname0")));
        save["position"][1].as_f64().unwrap()
    };
    assert!(check_slot(1, "Order") > 137962.0);

    // After a real menu load, walk out of the key room, around the tiles
    // and back past the Archon without repositioning or triggering doors.
    let route = json!({
        "start": 2, "landmarks": [
            {"name":"north doorway","xy":[99998,137950],"radius":145,"run":false},
            {"name":"through","xy":[99990,135000],"radius":230,"run":true},
            {"name":"west edge","xy":[97600,134400],"radius":160,"run":false},
            {"name":"west aisle","xy":[97500,127200],"radius":245,"run":true},
            {"name":"center","xy":[99975,125700],"radius":180,"run":false},
            {"name":"arch","xy":[100000,121610],"radius":165,"run":true},
            {"name":"south side","xy":[100000,119430],"radius":210,"run":true}
        ]
    });
    fs::write(root.join("return.json"), route.to_string()).unwrap();
    let (log, doors) = run("return", viewer().args(&[
        "--menu-input", "down,enter,release,enter,release",
        "--walk-route", "../return.json",
        "--key", "menu:down:down:down:enter:release:enter:release:escape:type=Returned:enter:release:down:down:down:enter:release:left:enter:release,330",
        "--updates", "365", "--frames", "15000",
    ]));
    assert!(log.contains("save restored in temple3"));
    assert!(
        log.contains("walk-route at south side"),
        "inspect {}",
        root.display()
    );
    assert!(!doors.contains("Hall of Order solved"));
    assert!(!doors.contains("Archon ConnorAction"));
    assert!(check_slot(2, "Returned") < 121570.0);
}
