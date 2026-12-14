//! Daventry's original doorway script and the menu's successful-save signal.
use kq8_core::active::Active;
use kq8_data::world_script::Vars;
use std::{fs, path::Path, process::Command};

#[test]
#[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
fn doorway_requests_the_save_reminder_only_once_before_saving() {
    let game =
        fs::canonicalize(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
    let source = fs::read(game.join("GAME/Kq/walk_la.cs")).unwrap();
    for saved in [false, true] {
        let mut active = Active::new(
            Vars::default(),
            vec![],
            vec![],
            [],
            [("walk_la.cs".into(), source.clone())],
        );
        active.world.saved_this_session = saved;
        active
            .scripts
            .vars
            .set("Daventry::Dialog::SaveGame", "1".into());
        for _ in 0..2 {
            assert!(active.run_script("walk_la.cs", &["doorway".into(), "On".into()]));
        }
        let trace = active.take_log().join("\n");
        assert_eq!(
            trace
                .matches("requested starting help, 500.MSG case 143")
                .count(),
            usize::from(!saved),
            "{trace}"
        );
        assert_eq!(
            active.scripts.vars.get("Daventry::Dialog::SaveGame"),
            Some(if saved { "1" } else { "0" })
        );
    }
}

#[test]
#[ignore = "requires KQ8_GAME_DIR and a Windows graphics device"]
fn menu_save_changes_check_save_only_for_the_running_session() {
    let game =
        fs::canonicalize(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../kq8-artifacts/save-reminder/{nonce}"));
    let slots = root.join("slots");
    fs::create_dir_all(&slots).unwrap();
    let run = |stage: &str, args: &[&str]| {
        let dir = root.join(stage);
        fs::create_dir_all(&dir).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_kq8-viewer"))
            .current_dir(&dir)
            .env("KQ8_SAVE_DIR", &slots)
            .arg("--game")
            .arg(&game)
            .args([
                "--windowed",
                "--sound",
                "off",
                "--frames",
                "2000",
                "--updates",
                "45",
            ])
            .args(args)
            .output()
            .unwrap();
        fs::write(dir.join("stdout.log"), &output.stdout).unwrap();
        fs::write(dir.join("stderr.log"), &output.stderr).unwrap();
        assert!(output.status.success(), "inspect {}", dir.display());
        fs::read_to_string(dir.join("kq8-artifacts/logs/doors.log")).unwrap()
    };
    let saved = run("save", &[
        "--world", "Daventry", "--command", "checkSave,8",
        "--key", "menu:down:down:enter:release:enter:release:escape:type=Reminder:enter:release:escape,15",
        "--command", "checkSave,30",
    ]);
    assert!(slots.join("slot-1.json").exists());
    let (_, after) = saved
        .split_once("checkSave -> 0")
        .expect("before menu save");
    assert!(
        after.contains("checkSave -> 1"),
        "inspect {}",
        root.display()
    );
    let loaded = run(
        "reload",
        &[
            "--menu-input",
            "down,enter,release,enter,release",
            "--command",
            "checkSave,15",
        ],
    );
    assert!(loaded.contains("checkSave -> 0") && !loaded.contains("checkSave -> 1"));
}
