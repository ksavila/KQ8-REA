//! Two fresh processes. Configure keys at the title, exercise them through
//! gameplay input, then rebind one of those actions while the game is paused.
use kq8_core::keyboard_menu::Bindings;
use std::{fs, path::Path, process::Command};

#[test]
#[ignore = "requires the original game and a graphics device"]
fn remapped_physical_keys_reach_connor_and_the_interface_after_restart() {
    let path = fs::canonicalize(std::env::var_os("KQ8_GAME_DIR").unwrap()).unwrap();
    let original_path = kq8_data::GameDir::open(&path)
        .unwrap()
        .find("movekeys.kq")
        .unwrap();
    let original = fs::read(&original_path).unwrap();
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../kq8-artifacts/menu-tests/keyboard-{nonce}"));
    fs::create_dir_all(&dir).unwrap();
    let run = |name: &str, args: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_kq8-viewer"))
            .current_dir(&dir)
            .env("KQ8_SAVE_DIR", dir.join("saves"))
            .arg("--game")
            .arg(&path)
            .args(["--sound", "off"])
            .args(args)
            .output()
            .unwrap();
        fs::write(dir.join(format!("{name}.stderr.log")), &output.stderr).unwrap();
        let log = fs::read_to_string(dir.join("kq8-artifacts/logs/viewer.log")).unwrap();
        fs::write(dir.join(format!("{name}.viewer.log")), &log).unwrap();
        assert!(
            output.status.success() && log.contains("RESULT: PASS"),
            "see {}",
            dir.display()
        );
        log
    };
    let startup=run("startup",&["--menu-input",
        // Controls; up twice is the last row, Open/Close Interface; then Walk/Run.
        "down,enter,release,click=310x125,up,up,enter,bind=p,down,down,down,click=344x217,bind=w,bind=t,click=360x450,click=315x451",
        "--frames","100"]);
    let prefs = dir.join("kq8-artifacts/movekeys.kq");
    let saved = Bindings::read(&fs::read(&prefs).unwrap()).unwrap();
    assert_eq!((saved.0[4], saved.0[12]), (b'T', b'P'));
    for s in [
        "controls: opened with the Modern camera's actions",
        "controls: key in use; retry",
        "controls: assigned row 4 to Windows key 84",
        "controls: assigned row 12 to Windows key 80",
        "controls: returned to Options",
        "options: back to main",
    ] {
        assert!(startup.contains(s), "{s}");
    }
    let world=run("world",&["--world","Daventry",
        "--key","physical:end,9","--key","physical:r,13","--key","physical:t,17","--key","physical:z,23","--key","physical:p,29",
        "--key","menu:down:down:down:enter:release:click=310x125:click=344x217:bind=g:escape:escape:escape,36",
        "--key","physical:t,44","--key","physical:g,51","--frames","280"]);
    let (before, after) = world
        .split_once("controls: assigned row 4 to Windows key 71")
        .expect("rebound Run while paused");
    assert_eq!(before.matches(": run switch ").count(), 1);
    assert_eq!(after.matches(": run switch ").count(), 1);
    // Connor starts with Run enabled. T turns it off and the reassigned G
    // turns it on again; End (the original's), R (the default) and the
    // vacated T have no effect. The same for Z and P with the interface.
    assert!(before.contains(": run switch off") && after.contains(": run switch on"));
    assert!(
        !world.contains("key KeyG: lifted"),
        "configured G also triggered a viewer shortcut"
    );
    let gui = fs::read_to_string(dir.join("kq8-artifacts/logs/gui.log")).unwrap();
    assert_eq!(
        gui.lines()
            .filter(|s| s.contains("Space: intrup.aud") || s.contains("Space: intrdown.aud"))
            .count(),
        1
    );
    assert_eq!(
        Bindings::read(&fs::read(&prefs).unwrap()).unwrap().0[4],
        b'G'
    );
    assert_eq!(fs::read(original_path).unwrap(), original);
}

/// Refuse a key in use, assign three actions that are not in movekeys.kq,
/// save them, and use them in a fresh process with the Modern camera.
#[test]
#[ignore = "requires the original game and a graphics device"]
fn modern_keys_are_assigned_saved_and_used_after_restart() {
    let game = fs::canonicalize(std::env::var_os("KQ8_GAME_DIR").unwrap()).unwrap();
    let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../kq8-artifacts/menu-tests/modern-keys-{nonce}"));
    fs::create_dir_all(&dir).unwrap();
    let run = |args: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_kq8-viewer")).current_dir(&dir).env("KQ8_SAVE_DIR", dir.join("saves"))
            .arg("--game").arg(&game).args(["--sound", "off"]).args(args).output().unwrap();
        fs::write(dir.join("stderr.log"), &output.stderr).unwrap();
        let log = fs::read_to_string(dir.join("kq8-artifacts/logs/viewer.log")).unwrap();
        assert!(output.status.success() && log.contains("RESULT: PASS"), "see {}", dir.display());
        log
    };
    // To the Gamepad tab and back; then Draw or Sheathe, Previous Healing and,
    // further down, Next Item.
    let menu = run(&["--menu-input", "down,enter,release,click=310x125,click=450x97,left,\
        click=344x290,bind=w,bind=t,click=344x387,bind=f,down,down,down,down,enter,bind=j,escape,escape", "--frames", "110"]);
    for s in ["controls: shows the Gamepad tab", "controls: shows the Keyboard tab", "controls: key in use; retry", "controls: assigned draw or sheathe to Windows key 84",
        "controls: assigned previous healing item to Windows key 70", "controls: assigned next quest item to Windows key 74", "controls: returned to Options"] {
        assert!(menu.contains(s), "{s}; see {}", dir.display());
    }
    let saved = fs::read_to_string(dir.join("kq8-artifacts/controls.json")).unwrap();
    assert!(saved.contains(r#""draw or sheathe": "t""#) && saved.contains(r#""next quest item": "j""#), "{saved}");
    assert!(!dir.join("kq8-artifacts/movekeys.kq").exists(), "the original keys were not touched");

    let world = run(&["--world", "DeadCity", "--windowed", "--camera", "modern", "--no-ai", "--god", "--key", "popup:autohelp,0",
        "--command", "KQMonster::inventory Connor INVITEM_KeepKey 1,8",
        "--key", "physical:t,40", "--key", "physical:f,80", "--key", "physical:comma,90", "--key", "physical:j,100", "--updates", "130"]);
    assert!(world.contains("controls: draw or sheathe = t, interact = e, previous healing item = f, next healing item = period"));
    assert!(world.contains("next quest item = mouse wheel and j"));
    let read = |f: &str| fs::read_to_string(dir.join("kq8-artifacts/logs").join(f)).unwrap();
    assert_eq!(read("fight.log").lines().filter(|l| l.contains("draw or sheathe pressed") && l.contains("taken, ")).count(), 1, "T only; see {}", dir.display());
    let gui = read("gui.log");
    assert_eq!(gui.matches("previous healing item: selected").count(), 1, "F only, no longer the comma");
    assert_eq!(gui.matches("next quest item x1: chosen").count(), 1);
}

#[test]
#[ignore = "requires GOG assets and graphics"]
fn original_selection_masks_advance_on_each_menu_screen() {
    let game = fs::canonicalize(std::env::var_os("KQ8_GAME_DIR").unwrap()).unwrap();
    let original = fs::read(game.join("Options.cs")).unwrap();
    let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../kq8-artifacts/menu-masks/{nonce}"));
    for (page, input) in [
        ("Main", None),
        ("Options", Some("down,enter,release")),
        ("Graphics", Some("down,enter,release,enter,release")),
        ("Controls", Some("down,enter,release,click=310x125")),
    ] {
        let dir = root.join(page);
        fs::create_dir_all(&dir).unwrap();
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_kq8-viewer"));
        cmd.current_dir(&dir).arg("--game").arg(&game).args(["--sound", "off", "--menu", "--frames", "85"]);
        if let Some(keys) = input { cmd.args(["--menu-input", keys]); }
        let output = cmd.output().unwrap();
        fs::write(dir.join("stderr.log"), &output.stderr).unwrap();
        let log = fs::read_to_string(dir.join("kq8-artifacts/logs/viewer.log")).unwrap();
        assert!(output.status.success() && log.contains("RESULT: PASS"), "{}", dir.display());
        assert!(log.contains(&format!("menu: {page} mask advanced on its 100 ms clock")), "{}", dir.display());
    }
    assert_eq!(fs::read(game.join("Options.cs")).unwrap(), original);
}
