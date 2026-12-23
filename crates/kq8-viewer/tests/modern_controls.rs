//! The Modern style's own controls, through physical keys in the real game.
use std::{fs, path::{Path, PathBuf}, process::Command};

fn run(name: &str, args: &[&str]) -> PathBuf {
    let game = fs::canonicalize(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
    let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../kq8-artifacts/modern-controls/{nonce}-{name}"));
    fs::create_dir_all(&dir).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_kq8-viewer")).current_dir(&dir).arg("--game").arg(&game)
        .args(["--world", "DeadCity", "--windowed", "--sound", "off", "--no-ai", "--god"]).args(args).output().unwrap();
    fs::write(dir.join("stderr.log"), &output.stderr).unwrap();
    let logs = dir.join("kq8-artifacts/logs");
    let viewer = fs::read_to_string(logs.join("viewer.log")).unwrap();
    assert!(output.status.success() && viewer.contains("RESULT: PASS"), "inspect {}", dir.display());
    logs
}

/// What each press asked for: `none -> hand`.
fn swaps(logs: &Path) -> Vec<String> {
    let fight = fs::read_to_string(logs.join("fight.log")).unwrap_or_default();
    fight.lines().filter(|l| l.contains("draw or sheathe pressed") && l.contains("taken, "))
        .map(|l| {
            let change = l.split("taken, ").nth(1).unwrap();
            let (from, to) = change.split_once(" -> ").unwrap();
            format!("{} -> {}", from.split(' ').next().unwrap(), to.split(' ').next().unwrap())
        }).collect()
}

const PRESSES: [&str; 18] = [
    "--command", "KQMonster::inventory Connor INVITEM_BroadSword 1,20",
    "--key", "physical:f,40", "--key", "physical:f,100",
    "--command", "KQMonster::inventory Connor INVITEM_SmCrossBow 1,150",
    "--command", "KQConner::setDoMode 1,170",
    "--key", "physical:f,230", "--key", "physical:f,290",
    "--key", "physical:f2,350", "--key", "physical:f,380",
];

#[test]
#[ignore = "requires KQ8_GAME_DIR and a Windows graphics device"]
fn one_key_draws_and_sheathes_the_last_weapon() {
    let mut args = PRESSES.to_vec();
    args.extend(["--camera", "modern", "--updates", "440"]);
    let logs = run("modern", &args);
    assert_eq!(swaps(&logs), ["none -> hand", "hand -> none", "ranged -> none", "none -> ranged", "ranged -> none"], "inspect {}", logs.display());
    let viewer = fs::read_to_string(logs.join("viewer.log")).unwrap();
    assert!(viewer.contains("CameraFirstPerson: first person true"), "the last press is in first person");
    assert!(viewer.contains("controls: draw or sheathe = f"));

    args.truncate(PRESSES.len());
    args.extend(["--camera", "classic", "--updates", "440"]);
    let logs = run("classic", &args);
    assert!(swaps(&logs).is_empty(), "Classic keeps the original keys; inspect {}", logs.display());
}

#[test]
#[ignore = "requires KQ8_GAME_DIR and a Windows graphics device"]
fn developer_keys_work_only_with_their_option() {
    let keys = ["--camera", "modern", "--key", "physical:g,20", "--key", "physical:f,40", "--key", "physical:h,50", "--key", "physical:u,60", "--updates", "90"];
    let seen = |logs: &Path| {
        let viewer = fs::read_to_string(logs.join("viewer.log")).unwrap();
        ["key KeyG: lifted", "camera: free flying camera", "key H: ", "key U: "].map(|s| viewer.contains(s))
    };
    let logs = run("no-dev-keys", &keys);
    assert_eq!(seen(&logs), [false; 4], "inspect {}", logs.display());
    let mut with = keys.to_vec();
    with.push("--dev-keys");
    let logs = run("dev-keys", &with);
    assert_eq!(seen(&logs), [true; 4], "inspect {}", logs.display());
    assert!(swaps(&logs).is_empty());
}

/// Daventry's keep door: two locked halves that open only with their key.
/// Connor stands before it with the view centred behind him.
fn at_the_keep(name: &str, camera: &str, args: &[&str]) -> (String, String) {
    let mut all = vec!["--world", "Daventry", "--at", "217400,279300,3.14159", "--camera", camera,
        "--key", "popup:autohelp,0", "--key", "physical:c,20", "--updates", "170"];
    all.extend(args);
    let logs = run(name, &all);
    let read = |f: &str| fs::read_to_string(logs.join(f)).unwrap_or_default();
    (read("doors.log"), read("fight.log") + &read("modern-camera.log"))
}

fn opened(doors: &str) -> bool {
    ["keepdrl", "keepdrr"].iter().all(|d| doors.contains(&format!("door {d}: movement 'open' finished; state opened")))
}

const SWORD_OUT_KEY_IN_USE: [&str; 8] = [
    "--command", "KQMonster::inventory Connor INVITEM_KeepKey 1,8",
    "--command", "KQMonster::inventory Connor INVITEM_BroadSword 1,10",
    "--key", "physical:f,40", "--key", "left:IDCTL_INVBAR_QUEST2,90",
];

#[test]
#[ignore = "requires KQ8_GAME_DIR and a Windows graphics device"]
fn interact_uses_the_item_on_its_lock_with_and_without_a_weapon_out() {
    let (doors, _) = at_the_keep("key-no-weapon", "modern", &["--item", "INVITEM_KeepKey", "--key", "physical:e,60"]);
    assert!(doors.contains("click on keepdrr (interact)") && opened(&doors));

    let mut args = SWORD_OUT_KEY_IN_USE.to_vec();
    args.extend(["--key", "physical:e,120"]);
    let (doors, fight) = at_the_keep("key-sword", "modern", &args);
    assert!(fight.contains("INVITEM_BroadSword") && !fight.contains("-> none"), "the sword stays out");
    assert!(fight.contains("InReach(\"keepdrr\")"), "the crosshair shows what Interact would use");
    assert!(doors.contains("(INVITEM_KeepKey) in hand: accepted") && opened(&doors));

    // Classic: the same key only changes what a click does.
    let (doors, _) = at_the_keep("key-classic", "classic", &["--item", "INVITEM_KeepKey", "--key", "physical:e,60"]);
    assert!(!doors.contains("click on keepdr") && !opened(&doors));
}

#[test]
#[ignore = "requires KQ8_GAME_DIR and a Windows graphics device"]
fn attack_uses_the_weapon_that_is_out_and_interacts_without_one() {
    let mut args = SWORD_OUT_KEY_IN_USE.to_vec();
    args.extend(["--aim-center", "120"]);
    let (doors, fight) = at_the_keep("attack-sword", "modern", &args);
    assert!(fight.contains("swing (third person") && !doors.contains("click on keepdr") && !opened(&doors));

    let (doors, _) = at_the_keep("attack-no-weapon", "modern", &["--item", "INVITEM_KeepKey", "--aim-center", "60"]);
    assert!(opened(&doors));

    // Interact offers the rock, which this door refuses; Attack throws it.
    let (doors, fight) = at_the_keep("rock", "modern", &["--item", "Rock", "--key", "physical:e,60", "--aim-center", "100"]);
    assert!(doors.contains("click on keepdrr (interact) -> Refused"));
    assert_eq!(fight.matches("ThrowRock: started=true").count(), 1);
}

/// The item types taken from the bar, in order.
fn taken(logs: &Path) -> Vec<String> {
    fs::read_to_string(logs.join("items.log")).unwrap().lines().filter(|l| l.contains("now the item in hand"))
        .map(|l| l.split("INVITEM_").nth(1).unwrap().split(',').next().unwrap().to_string()).collect()
}

#[test]
#[ignore = "requires KQ8_GAME_DIR and a Windows graphics device"]
fn a_lock_opens_from_the_wheel_and_interact_alone() {
    // One notch passes over the mask piece to the key; E follows before the
    // choice's own wait is over.
    let (doors, _) = at_the_keep("wheel-no-weapon", "modern", &["--command", "KQMonster::inventory Connor INVITEM_KeepKey 1,8",
        "--key", "physical:wheeldown,60", "--key", "physical:wheeldown,61", "--key", "physical:e,63"]);
    assert!(doors.contains("(INVITEM_KeepKey) in hand: accepted") && opened(&doors));
    assert!(!doors.contains("bar click left on Mask1a"), "passing over an item takes nothing");
    assert!(doors.contains("(INVITEM_KeepKey, QuestItem, x1; a click in the world)"), "taken by Interact itself");

    let (doors, fight) = at_the_keep("wheel-sword", "modern", &["--command", "KQMonster::inventory Connor INVITEM_KeepKey 1,8",
        "--command", "KQMonster::inventory Connor INVITEM_BroadSword 1,10", "--key", "physical:f,40",
        "--key", "physical:wheeldown,90", "--key", "physical:wheeldown,91", "--key", "physical:e,110"]);
    assert!(fight.contains("INVITEM_BroadSword") && !fight.contains("-> none"), "the sword stays out");
    assert!(doors.contains("(INVITEM_KeepKey) in hand: accepted") && opened(&doors));

    let (doors, _) = at_the_keep("wheel-classic", "classic", &["--command", "KQMonster::inventory Connor INVITEM_KeepKey 1,8",
        "--key", "physical:wheeldown,60", "--key", "physical:wheeldown,61", "--key", "physical:e,90"]);
    assert!(!doors.contains("now the item in hand") && !opened(&doors), "Classic keeps the original controls");
}

#[test]
#[ignore = "requires KQ8_GAME_DIR and a Windows graphics device"]
fn the_wheel_goes_through_what_can_be_used_and_x_puts_it_back() {
    let logs = run("wheel-items", &["--camera", "modern", "--key", "popup:autohelp,0",
        "--command", "KQMonster::inventory Connor INVITEM_RopeAndHook 1,8",
        "--command", "KQMonster::inventory Connor INVITEM_Rock 3,9",
        // Up from no item: the rope only once he stands at a rope place.
        "--key", "physical:wheelup,40", "--key", "physical:x,60",
        "--command", "KQConner::setRope Bottom 1 2 3 0 0 0,70",
        "--key", "physical:wheelup,80",
        // With Shift the wheel is the camera's.
        "--key", "physical-hold:shift:110,100", "--key", "physical:wheeldown,104",
        "--key", "physical:x,120", "--key", "physical:wheelup,160", "--key", "physical:e,175",
        "--updates", "190"]);
    let read = |f: &str| fs::read_to_string(logs.join(f)).unwrap();
    assert_eq!(taken(&logs), ["Rock", "RopeAndHook", "RopeAndHook"], "inspect {}", logs.display());
    let gui = read("gui.log");
    assert_eq!(gui.matches("the choice None (chosen with the wheel or put back): in use None").count(), 2, "X, twice");
    assert_eq!(gui.matches("previous quest item x1: chosen").count(), 3);
    assert!(!gui.contains("next quest item x"), "inspect {}", logs.display());
    assert!(gui.contains("top bar show (previous quest item)") && gui.contains("top bar hide (pop-up over"));
    assert!(read("modern-camera.log").contains("the wheel zooms by -1"));
    assert!(read("doors.log").contains("the rope is in hand: the click starts the climb"));
}

/// DeadCity's Connor starts with several Mushrooms and Sacred Waters and one
/// Crystal; one Clarity potion is added.
const HEALING: [&str; 24] = [
    "--key", "popup:autohelp,0",
    "--command", "KQMonster::inventory Connor INVITEM_Clarity 1,14",
    "--key", "physical:period,40", "--key", "physical:v,60",
    "--key", "physical:v,70", "--key", "1,80", "--key", "physical:comma,90",
    "--key", "physical:period,100", "--key", "left:IDCTL_HEALTHBAR_7,110",
    "--key", "physical:z,120", "--key", "physical:period,130",
    "--updates", "190",
];

#[test]
#[ignore = "requires KQ8_GAME_DIR and a Windows graphics device"]
fn healing_items_are_selected_without_use_and_used_with_one_key() {
    let read = |logs: &Path, f: &str| fs::read_to_string(logs.join(f)).unwrap();
    let mut args = HEALING.to_vec();
    args.extend(["--camera", "modern"]);
    let logs = run("healing", &args);
    let gui = read(&logs, "gui.log");
    let used: Vec<String> = read(&logs, "items.log").lines().filter(|l| l.contains("bar click left"))
        .map(|l| l.split("INVITEM_").nth(1).unwrap().split(',').next().unwrap().to_string()).collect();
    // Cycling used nothing: V, V, the key 1 and a click did.
    assert_eq!(used, ["Crystal", "SacredWater", "Mushroom", "Clarity"], "inspect {}", logs.display());
    let marks: Vec<&str> = gui.lines().filter_map(|l| l.split("healing selection: ").nth(1))
        .map(|l| l.split("-> ").nth(1).unwrap().split(' ').nth(1).unwrap()).collect();
    // The start; next; the emptied Crystal hands over; the key 1; previous
    // goes around; next; next with the bar away skips the empty slot 2.
    assert_eq!(marks, ["1", "2", "3", "1", "7", "1", "3"], "inspect {}", logs.display());
    assert!(gui.contains("eight slots alone show (kept up") && !gui.contains("eight slots alone hide"), "inspect {}", logs.display());
    assert!(gui.contains("eight slots: only the selected one bright") && gui.contains("eight slots: all bright"));

    let mut args = HEALING.to_vec();
    args.extend(["--camera", "classic"]);
    let logs = run("healing-classic", &args);
    assert!(!["healing", "eight slots alone", "eight slots: "].iter().any(|s| read(&logs, "gui.log").contains(s)), "Classic keeps the original keys; inspect {}", logs.display());
}
