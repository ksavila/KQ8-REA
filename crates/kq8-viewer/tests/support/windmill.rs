//! Resume a Wizard save using the ordinary windmill input route.
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

// Keep every leg of a long replay on one viewer build, even during a rebuild.
pub fn viewer_path() -> PathBuf {
    std::env::var_os("KQ8_EARLY_VIEWER")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_BIN_EXE_kq8-viewer")))
}

pub fn earn_axe(game: &Path, root: &Path) -> PathBuf {
    let slots = root.join("slots");
    let replay = root.join("windmill");
    fs::create_dir_all(&replay).unwrap();
    let route = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/routes/daventry_windmill.json");
    let inputs = [
        "--menu-input", "down,enter,release,enter,release",
        "--key", "popup:autohelp,0",
        // Page Up after the stop animation. Walking resets the camera tilt.
        "--key", "physical-hold:prior:1160,1127", "--key", "physical:c,1490",
        "--walk-route", route.to_str().unwrap(),
        "--key", "menu:down:down:down:enter:release:enter:release:escape:type=Hillside:enter:release:escape,838",
        "--key", "menu:down:down:down:enter:release:enter:release:escape:type=Windmill:enter:release:escape,1550",
        "--key", "menu:up:enter:release:left:enter:release,1560", "--frames", "26000", "--updates", "1800",
    ];
    fs::write(replay.join("inputs.txt"), inputs.join("\n")).unwrap();
    let output = Command::new(viewer_path())
        .current_dir(&replay).env("KQ8_SAVE_DIR", &slots).arg("--game").arg(game)
        .args(["--windowed", "--sound", "off"]).args(inputs)
        .output().unwrap();
    fs::write(replay.join("stderr.log"), output.stderr).unwrap();
    let log = fs::read_to_string(replay.join("kq8-artifacts/logs/viewer.log")).unwrap();
    assert!(
        output.status.success()
            && log.contains("RESULT: PASS")
            && log.contains("Save screen -> Save(3, \"Windmill\")"),
        "inspect {}",
        replay.display()
    );
    for (name, count) in [("NoName12", 1), ("NoName11", 1), ("Winddoor", 1), ("ax", 2)] {
        let aim = format!("test --aim {name} (camera through gameplay pixel");
        let hit = format!("hits {name} first");
        assert_eq!(log.lines().filter(|l| l.contains(&aim) && l.contains(&hit)).count(),
            count, "visible clicks on {name}, inspect {}", replay.display());
    }
    slots.join("slot-3.json")
}
