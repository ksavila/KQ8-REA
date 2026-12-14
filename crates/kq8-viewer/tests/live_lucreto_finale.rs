//! Controlled Temple 4 combat through the vortex, original film and Main.
//! This starts at the altar cue, not at an earned campaign checkpoint.
use std::{
    fs,
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

const MAIN: &str = "credits: returned to Main after one-second theme fade";

fn run_to_main(command: &mut Command, root: &Path) -> String {
    let mut child = command
        .env("KQ8_SAVE_DIR", root.join("saves"))
        .stdin(Stdio::null())
        .stdout(fs::File::create(root.join("stdout.log")).unwrap())
        .stderr(fs::File::create(root.join("stderr.log")).unwrap())
        .spawn()
        .unwrap();
    // killGame stops simulation updates. The movie and 128 seconds of
    // credits advance in real time, independently of the GPU's frame rate.
    let log = root.join("kq8-artifacts/logs/viewer.log");
    let deadline = Instant::now() + Duration::from_secs(360);
    loop {
        let status = child.try_wait().unwrap();
        let text = fs::read_to_string(&log).unwrap_or_default();
        if let Some(status) = status {
            panic!("viewer exited early ({status}), inspect {}", root.display());
        }
        let failed = text.contains("awaiting acknowledgement")
            || text.contains("presentation: missing movie");
        // Let Main draw after the fade, then stop only this test's viewer.
        let returned = text
            .split_once(MAIN)
            .is_some_and(|(_, tail)| tail.contains("frames="));
        if returned || failed || Instant::now() >= deadline {
            let _ = child.kill();
            child.wait().unwrap();
            assert!(!failed, "ending decoder failed, inspect {}", root.display());
            assert!(returned, "finale timed out, inspect {}", root.display());
            return text;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

fn verify_ending(viewer: &str, root: &Path) {
    let mut rest = viewer;
    for marker in [
        "ending: killGame disabled gameplay",
        "movie: w32ndg_1.dll first picture, PCM start 1136116 stereo samples",
        "movie: w32ndg_1.dll finished after 774 intervals, 774 decoded pictures, returning to Menu",
    ] {
        rest = rest
            .split_once(marker)
            .unwrap_or_else(|| {
                panic!(
                    "missing or out of order {marker:?}, inspect {}",
                    root.display()
                )
            })
            .1;
    }
    let mut credits = rest.lines().filter(|line| line.starts_with("credits: "));
    for card in 1..=25 {
        let source = if card == 1 { "doCredits" } else { "timer" };
        // This fixture starts at level 43 with 34,970 XP and earns 10
        // for the rope. The last card adds 163,830 + 28 × 150,000.
        let score = if card == 25 { Some(4_398_810) } else { None };
        let expected = format!(
            "credits: {source} 400.MSG card {card}/25, team photo {}, score {score:?}",
            card == 25
        );
        assert_eq!(
            credits.next(),
            Some(expected.as_str()),
            "inspect {}",
            root.display()
        );
    }
    assert_eq!(
        credits.next(),
        Some("credits: fading menu theme for one second before Main")
    );
    assert_eq!(credits.next(), Some(MAIN));
}

#[test]
#[ignore = "requires KQ8_GAME_DIR, KQ8_FFMPEG and a Windows graphics device"]
fn temple_sword_staggers_lucreto_into_the_final_trap() {
    let game =
        fs::canonicalize(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
    let options = fs::read(game.join("Options.cs")).unwrap();
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../kq8-artifacts/live-lucreto-finale/{nonce}"));
    fs::create_dir_all(&root).unwrap();
    println!("controlled finale evidence {}", root.display());
    let decoder =
        fs::canonicalize(std::env::var_os("KQ8_FFMPEG").expect("set KQ8_FFMPEG")).unwrap();

    let mut command = Command::new(env!("CARGO_BIN_EXE_kq8-viewer"));
    command.env("KQ8_FFMPEG", decoder);
    command.current_dir(&root).arg("--game").arg(&game).args([
        "--windowed",
        "--sound",
        "on",
        "--world",
        "temple4",
        "--command",
        "sendEvent 0 altar KQCueEvent 6 7,5",
        "--command",
        "move Connor 0 101180 96100 5938 0 0 0,20",
        "--command",
        "KQMonster::inventory Connor INVITEM_Invulnerable 1,20",
        "--command",
        "move Connor 0 101180 95000 5938 0 0 0,170",
        "--command",
        "KQMonster::inventory Connor INVITEM_Invulnerable 1,320",
        "--key",
        "5,25",
        "--key",
        "5,330",
        "--command",
        "KQConner::setDoMode 0,35",
    ]);
    for update in (60..=600).step_by(20) {
        command.args(["--aim", &format!("LucEnd,{update}")]);
    }
    let viewer = run_to_main(command.args(["--updates", "730"]), &root);
    let logs = root.join("kq8-artifacts/logs");
    let fight = fs::read_to_string(logs.join("fight.log")).unwrap();
    let traps = fs::read_to_string(logs.join("traps.log")).unwrap();
    let items = fs::read_to_string(logs.join("items.log")).unwrap();
    assert!(
        items.contains("INVITEM_Invulnerable, slot used): the shield: protection 82 -> 100"),
        "the ordinary shield item did not apply; inspect {}",
        root.display()
    );
    let close_staggers = fight
        .lines()
        .filter(|line| {
            line.contains("LucEnd: hit by Connor, Normal:")
                && line.contains("flinches: 'reactback' starts at once")
        })
        .count();
    assert!(
        fight.contains("Connor: hit by LucEnd, Normal:")
            && close_staggers >= 2
            && !fight.contains("god mode is on")
            && !fight.contains("Connor: dies"),
        "the damage-enabled sword fight did not survive; inspect {}",
        root.display()
    );
    let trapped = traps
        .find("trap vortexTrap: On LucEnd")
        .expect("LucEnd entered the vortex");
    let last_reposition = traps
        .rfind("test --command: applied: moved Connor")
        .expect("Connor's fight placement");
    assert!(
        last_reposition < trapped
            && traps
                .matches("test --command: applied: moved Connor")
                .count()
                == 2,
        "the fixture changed Connor's place after the vortex triggered; inspect {}",
        root.display()
    );
    let first = traps
        .find("loadAnim lsuck1: playing lu_suck1.kqs")
        .expect("first finale movement");
    let second = traps
        .find("loadAnim lsuck2: playing lu_suck2.kqs")
        .expect("second finale movement");
    let goodbye = traps
        .find("loadAnim vortexbye: playing vrtexbye.kqs")
        .expect("vortex exit");
    let end = traps
        .find("loadAnim imdone: playing c_imdone.kqs")
        .expect("last finale movement");
    assert!(
        trapped < first && first < second && second < goodbye && goodbye < end,
        "the scripted finale did not advance in order; inspect {}",
        root.display()
    );
    verify_ending(&viewer, &root);
    assert_eq!(fs::read(game.join("Options.cs")).unwrap(), options);
}
