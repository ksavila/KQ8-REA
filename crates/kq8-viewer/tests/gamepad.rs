//! The gamepad (M8; docs/DESIGN.md "M8 gamepad") in the real game, through a
//! made-up controller that enters where a real one's readings do.
use std::{fs, path::{Path, PathBuf}, process::Command};

fn run(name: &str, args: &[&str]) -> PathBuf {
    launch(name, &[&["--camera", "modern", "--key", "popup:autohelp,0"], args].concat())
}

/// Without a camera style, and help pages stay open.
fn launch(name: &str, args: &[&str]) -> PathBuf {
    let game = fs::canonicalize(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
    let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../kq8-artifacts/gamepad/{nonce}-{name}"));
    fs::create_dir_all(&dir).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_kq8-viewer")).current_dir(&dir).env_remove("KQ8_SAVE_DIR").arg("--game").arg(&game)
        .args(["--windowed", "--sound", "off", "--no-ai", "--god"])
        .args(args).output().unwrap();
    fs::write(dir.join("stderr.log"), &output.stderr).unwrap();
    let logs = dir.join("kq8-artifacts/logs");
    assert!(output.status.success() && read(&logs, "viewer.log").contains("RESULT: PASS"), "inspect {}", dir.display());
    logs
}

fn read(logs: &Path, file: &str) -> String { fs::read_to_string(logs.join(file)).unwrap_or_default() }

const KEEP: [&str; 6] = ["--world", "Daventry", "--at", "217400,279300,3.14159", "--key", "pad:r3,20"];

fn opened(logs: &Path) -> bool {
    let doors = read(logs, "doors.log");
    ["keepdrl", "keepdrr"].iter().all(|d| doors.contains(&format!("door {d}: movement 'open' finished; state opened")))
}

#[test]
#[ignore = "requires KQ8_GAME_DIR and a Windows graphics device"]
fn the_sticks_walk_and_look_and_b_declines_the_portal() {
    // Away from the player lies the region's portal; B says No.
    let logs = run("walk", &["--world", "DeadCity", "--updates", "300",
        "--key", "pad-stick:left:0:1:50,20", "--key", "pad-ui:b,30",
        "--key", "pad-stick:left:0:-1:100,60", "--key", "pad-stick:left:-0.7:0.7:130,105", "--key", "pad-stick:right:1:0:150,135",
        "--command", "KQMonster::inventory Connor INVITEM_BroadSword 1,150",
        "--key", "pad:y,165", "--key", "pad:rt,190", "--key", "pad-stick:left:0:-1:240,215",
        "--key", "pad-hold:lt:252,244", "--key", "pad:rt,247", "--key", "pad:l3,270"]);
    let (pad, viewer, fight) = (read(&logs, "gamepad.log"), read(&logs, "viewer.log"), read(&logs, "fight.log"));
    assert!(viewer.contains("popup: No (popup:no): portal gets Decline"), "inspect {}", logs.display());
    // The view looks along -2.477; he faces the other way to walk away.
    let facing = |update: std::ops::Range<u64>| pad.lines().rev().find_map(|l| {
        let n: u64 = l.strip_prefix("connor update ")?.split(':').next()?.parse().ok()?;
        if !update.contains(&n) { return None; }
        l.split("Connor faces ").nth(1)?.split(',').next()?.parse::<f32>().ok()
    }).unwrap();
    let apart = |a: f32, b: f32| (a - b + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    assert!(apart(facing(75..101), -2.477).abs() < 0.01, "toward the player he turns round");
    assert!(apart(facing(112..131), -2.477 + std::f32::consts::PI * 1.25).abs() < 0.01, "ahead and to the left");
    assert!(pad.contains("back: true"), "with the sword out he backs away");
    assert!(fight.contains("draw or sheathe pressed") && fight.contains("swing (third person") && fight.contains("swing (Shift: Attack2)"));
    assert!(viewer.contains("run switch on"));
}

#[test]
#[ignore = "requires KQ8_GAME_DIR and a Windows graphics device"]
fn x_opens_a_lock_with_the_item_chosen_in_the_inventory_and_in_first_person() {
    let mut args = KEEP.to_vec();
    args.extend(["--command", "KQMonster::inventory Connor INVITEM_KeepKey 1,8", "--key", "pad:b,60", "--key", "pad:right,64",
        "--key", "pad:a,68", "--key", "pad:x,74", "--updates", "150"]);
    let logs = run("lock", &args);
    assert!(opened(&logs) && read(&logs, "doors.log").contains("click on keepdrr (interact)"), "inspect {}", logs.display());

    let mut args = KEEP.to_vec();
    args.extend(["--item", "INVITEM_KeepKey", "--key", "physical:f2,40", "--key", "pad:x,60", "--updates", "100"]);
    let logs = run("lock-first-person", &args);
    assert!(opened(&logs) && read(&logs, "doors.log").contains("(Ctrl held)"), "inspect {}", logs.display());
}

#[test]
#[ignore = "requires KQ8_GAME_DIR and a Windows graphics device"]
fn r3_twice_goes_to_first_person_and_back() {
    // Two slow presses, then two quick pairs.
    let mut args = KEEP.to_vec();
    args.extend(["--key", "pad:r3,40", "--key", "pad:r3,50", "--key", "pad:r3,80", "--key", "pad:r3,83",
        "--key", "pad:r3,110", "--key", "pad:r3,113", "--updates", "140"]);
    let logs = run("first-person", &args);
    let (viewer, pad) = (read(&logs, "viewer.log"), read(&logs, "gamepad.log"));
    let views: Vec<bool> = viewer.lines().filter_map(|l| l.split("CameraFirstPerson: first person ").nth(1)?.trim().parse().ok()).collect();
    assert_eq!(views, [true, false], "inspect {}", logs.display());
    assert_eq!(pad.matches("r3 twice in Play").count(), 2, "inspect {}", logs.display());
    assert_eq!(pad.matches(": Some(Row(7))").count(), 5, "the other presses centre; inspect {}", logs.display());
}

#[test]
#[ignore = "requires KQ8_GAME_DIR and a Windows graphics device"]
fn the_right_stick_looks_around_in_first_person() {
    // Left, up, a walk with the view still up, then R3 levels it.
    let logs = run("first-person-look", &["--world", "Daventry", "--updates", "150", "--key", "pad:r3,20", "--key", "pad:r3,23",
        "--key", "pad-stick:right:-1:0:50,40", "--key", "pad-stick:right:0:1:65,60", "--key", "pad-stick:left:0:1:100,75", "--key", "pad:r3,120"]);
    // (tilt, heading) after each camera update that drew one.
    let seen: Vec<(u64, f32, f32)> = read(&logs, "camera.log").lines().filter_map(|l| {
        let (tick, rest) = l.strip_prefix("camera tick ")?.split_once(": first person ")?;
        let angles: Vec<f32> = rest.split("angles [").nth(1)?.split(']').next()?.split(',').map(|v| v.trim().parse().unwrap()).collect();
        Some((tick.parse().ok()?, angles[0], angles[2]))
    }).collect();
    let at = |update: u64| *seen.iter().rev().find(|s| s.0 <= update).unwrap();
    let apart = |a: f32, b: f32| (a - b + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    let (start, turned, up, walked, level) = (at(38), at(57), at(72), at(110), at(149));
    println!("{start:?} {turned:?} {up:?} {walked:?} {level:?}\ninspect {}", logs.display());
    assert!(apart(turned.2, start.2) > 1.0, "left is positive");
    assert!((turned.1 - start.1).abs() < 0.05, "sideways does not tilt");
    assert!(up.1 > turned.1 + 0.4 && apart(up.2, turned.2).abs() < 0.02);
    // The slope he stands on changes the tilt a little.
    assert!(seen.iter().filter(|s| (80..=100).contains(&s.0)).count() > 10, "he walked");
    assert!(walked.1 > turned.1 + 0.3, "walking keeps the tilt");
    assert!(level.1 < walked.1 - 0.4, "R3 levels it");
}

#[test]
#[ignore = "requires KQ8_GAME_DIR and a Windows graphics device"]
fn everything_in_both_bars_is_described_without_a_pointer() {
    let quest = ["KeepKey", "Candle", "KeyToDeathMaze", "Ashes", "GoodSkull", "LadyBell", "Feather", "RingOfLight"];
    let given = [("Crossbow", 1), ("BroadSword", 1), ("LeatherArmor", 1), ("SilverCoins", 5), ("Rock", 5), ("RopeAndHook", 1), ("Mushroom", 3),
        ("Crystal", 2), ("SacredWater", 2), ("ElixerOfLife", 2), ("Invulnerable", 2), ("Strength", 2), ("Clarity", 2), ("Invisible", 2)];
    let mut args: Vec<String> = ["--world", "Daventry", "--updates", "330", "--key", "space,50"].map(String::from).to_vec();
    for (item, count) in quest.map(|q| (q, 1)).into_iter().chain(given) {
        args.extend(["--command".into(), format!("KQMonster::inventory Connor INVITEM_{item} {count},8")]);
    }
    let mut key = |what: &str, at: u32| args.extend(["--key".into(), format!("{what},{at}")]);
    key("pad:b", 70);
    let mut at = 80;
    for way in ["left"; 3].into_iter().chain(["right"; 16]).chain(["down"]).chain(["left"; 14]).chain(["right"; 14]) {
        key("pad:x", at);
        key(&format!("pad:{way}"), at + 2);
        at += 4;
    }
    key("pad:x", at);
    key("pad-stick:left:0:-1:300", 285);
    key("pad:b", 300);
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let logs = run("describe", &args);
    let (items, gui) = (read(&logs, "items.log"), read(&logs, "gui.log"));
    let told = |what: &str| items.lines().any(|l| l.contains("bar click right") && l.contains(what) && l.contains("describes it: 0.MSG") && !l.contains("no voice file"));
    let missing: Vec<&str> = quest.into_iter().chain(given.map(|g| g.0)).chain(["Piece1A", "Mask1A"]).filter(|name| {
        !items.lines().any(|l| l.contains("bar click right") && l.to_ascii_lowercase().contains(&format!("invitem_{name},").to_ascii_lowercase()))
    }).collect();
    assert!(missing.is_empty(), "never described: {missing:?}; inspect {}", logs.display());
    assert!(told("IDCTL_INVBAR_ARMOR") && told("IDCTL_INVBAR_SHORT") && told("IDCTL_INVBAR_LONG") && told("IDCTL_HEALTHBAR_8"));
    assert!(!items.contains("slot used"), "listening uses nothing");
    let end = gui.split("inventory closed (B)").nth(1).expect("B ends it");
    assert!(end.contains("it was away before"), "inspect {}", logs.display());
    assert!(!items.lines().any(|l| l.contains("bar click right") && l.contains("no voice file")));
    assert_eq!(gui.matches("inventory closed (B)").count(), 1);
    assert!(read(&logs, "gamepad.log").contains("place Inventory { crosshair: true } -> Play"));
}

#[test]
#[ignore = "requires KQ8_GAME_DIR and a Windows graphics device"]
fn a_in_the_inventory_heals_and_takes_and_b_cancels_before_it_opens_again() {
    let logs = run("use", &["--world", "Daventry", "--updates", "130", "--command", "KQMonster::inventory Connor INVITEM_Mushroom 3,8",
        // Nothing in play any more: the D-pad's left.
        "--key", "pad:left,57",
        "--key", "pad:b,62", "--key", "pad:down,66", "--key", "pad:right,70", "--key", "pad:a,74", "--key", "pad:a,78",
        "--key", "pad:up,82", "--key", "pad:a,86",
        // Cancel, open, close; held, B still does one thing.
        "--key", "pad-hold:b:103,96", "--key", "pad:b,106", "--key", "pad:b,110", "--key", "pad:a,115"]);
    let (items, gui, pad) = (read(&logs, "items.log"), read(&logs, "gui.log"), read(&logs, "gamepad.log"));
    assert!(pad.contains("left in Play { crosshair: true }: None"), "inspect {}", logs.display());
    assert!(items.contains("x3 -> x2") && items.contains("x2 -> x1"), "it stays open for the next mushroom");
    let took = items.find("IDCTL_INVBAR_QUEST1): now the item in hand").expect("A takes a key item");
    assert!(items[took..].contains("it is the item in hand: put back"), "B cancels it; inspect {}", logs.display());
    let steps: Vec<&str> = gui.lines().filter_map(|l| ["inventory opened:", "inventory closed (an item taken", "B cancels", "inventory closed (B)"].into_iter().find(|s| l.starts_with("gamepad:") && l.contains(s))).collect();
    assert_eq!(steps, ["inventory opened:", "inventory closed (an item taken", "B cancels", "inventory opened:", "inventory closed (B)"], "inspect {}", logs.display());
    assert!(pad.contains("a in Play { crosshair: true }: Some(Row(5))"), "A jumps again");
}

#[test]
#[ignore = "requires KQ8_GAME_DIR and a Windows graphics device"]
fn d_pad_right_puts_the_bottom_bar_away_and_back_but_not_in_the_inventory() {
    // Held, it still does it once.
    let logs = run("bottom-bar", &["--world", "Daventry", "--updates", "130", "--key", "pad-hold:right:50,40", "--key", "pad:right,70",
        "--key", "pad:b,90", "--key", "pad:right,96", "--key", "pad:b,104"]);
    let (gui, pad) = (read(&logs, "gui.log"), read(&logs, "gamepad.log"));
    let moves: Vec<&str> = gui.lines().filter_map(|l| ["bottom bar hide (Space key)", "bottom bar show (Space key)"].into_iter().find(|s| l.contains(s))).collect();
    assert_eq!(moves, ["bottom bar hide (Space key)", "bottom bar show (Space key)"], "inspect {}", logs.display());
    assert!(pad.contains("right in Inventory { crosshair: true }: Some(Inventory(Step([1, 0])))"), "inspect {}", logs.display());
}

#[test]
#[ignore = "requires KQ8_GAME_DIR and a Windows graphics device"]
fn the_healing_slots_stay_up_with_the_button_on_the_selected_one() {
    // The bar put away; to the potion with RB; both used up.
    let logs = run("slots", &["--world", "Daventry", "--updates", "190", "--key", "pad:r3,20",
        "--command", "KQMonster::inventory Connor INVITEM_Mushroom 1,8", "--command", "KQMonster::inventory Connor INVITEM_Strength 1,9",
        "--key", "space,40", "--key", "pad:r3,50", "--key", "pad:rb,70", "--key", "pad:down,120", "--key", "pad:down,140"]);
    let (gui, hints) = (read(&logs, "gui.log"), read(&logs, "hints.log"));
    let seen: Vec<&str> = gui.lines().filter_map(|l| ["eight slots alone show", "eight slots alone hide", "all bright", "only the selected one bright"].into_iter().find(|s| l.contains(s))).collect();
    println!("{seen:?}\n{hints}\ninspect {}", logs.display());
    // The glyph's place, once settled, for each selected slot: the mushroom's
    // is the first, the potion's the sixth.
    let across: Vec<i32> = hints.lines().filter_map(|l| l.split("healing: down \"\" (Ready) at (").nth(1)?.split(',').next()?.parse().ok()).collect();
    let (first, sixth) = (*across.iter().min().unwrap(), *across.iter().max().unwrap());
    assert!(sixth > first && across.iter().all(|x| *x == first || *x == sixth), "{across:?}");
    assert!(hints.lines().rev().find(|l| l.contains("healing: ")).unwrap().ends_with("none"), "nothing left to use");
    assert_eq!(seen.last(), Some(&"eight slots alone hide"));
    assert!(gui.contains("eight slots alone show (kept up"));
}

/// What `hints.log` says a place showed, in order, without its position.
fn hinted(logs: &Path, place: &str) -> Vec<String> {
    let mut all: Vec<String> = read(logs, "hints.log").lines()
        .filter_map(|l| Some(l.split_once(&format!(": {place}: "))?.1.split(" at (").next()?.to_string())).collect();
    all.dedup();
    all
}

#[test]
#[ignore = "requires KQ8_GAME_DIR and a Windows graphics device"]
fn hints_name_the_button_for_the_rope_a_key_an_item_and_a_potion() {
    // From the foot of the rope at the wizard's house to the climb.
    let logs = run("hints-rope", &["--world", "Daventry", "--at", "147646,207586,-1.57",
        "--command", "KQMonster::inventory Connor INVITEM_RopeAndHook 1,1", "--key", "pad:r3,20", "--key", "pad:b,110",
        "--key", "pad:down,114", "--key", "pad:right,118", "--key", "pad:a,122", "--key", "pad:x,150", "--updates", "200"]);
    let shown = hinted(&logs, "crosshair 1");
    // The rope is not given away before the player takes it (the view may
    // pass over something else meanwhile), nor is there a word on the climb.
    assert!(shown.contains(&"x \"Use\" (Ready)".into()) && !shown.iter().any(|s| s.starts_with("b ")), "{shown:?}; inspect {}", logs.display());
    assert_eq!(shown.last().unwrap(), "none");
    assert!(read(&logs, "rope.log").contains("the rope state is asked for"));

    let mut args = KEEP.to_vec();
    args.extend(["--command", "KQMonster::inventory Connor INVITEM_KeepKey 1,8", "--command", "KQMonster::inventory Connor INVITEM_Strength 2,9",
        "--key", "pad:b,60", "--key", "pad:right,64", "--key", "pad:a,68", "--updates", "85"]);
    let logs = run("hints-key", &args);
    let shown = hinted(&logs, "crosshair 1");
    assert!(shown.contains(&"x \"Open\" (Ready)".into()) && shown.contains(&"x \"Use\" (Ready)".into()), "{shown:?}; inspect {}", logs.display());
    assert_eq!(hinted(&logs, "crosshair 2").last().unwrap(), "b \"Cancel\" (Ready)");
    assert_eq!(hinted(&logs, "healing").last().unwrap(), "down \"\" (Ready)");

    let mut args = KEEP.to_vec();
    args.extend(["--command", "KQMonster::inventory world SilverCoins 2 217850 279300 20560 0 0 0,8", "--key", "pad:x,60", "--updates", "85"]);
    let logs = run("hints-item", &args);
    assert!(hinted(&logs, "crosshair 1").contains(&"x \"Pick up\" (Ready)".into()), "inspect {}", logs.display());
    assert!(read(&logs, "items.log").contains("INVITEM_SilverCoins 0 -> 2"));
}

#[test]
#[ignore = "requires KQ8_GAME_DIR and a Windows graphics device"]
fn a_game_is_saved_without_a_keyboard() {
    let logs = run("save", &["--world", "DeadCity", "--updates", "60", "--key", "pad:start,30", "--key", "pad-ui:down,0", "--key", "pad-ui:down,0",
        "--key", "pad-ui:a,0", "--key", "pad-ui:a,0", "--key", "pad-ui:b,0"]);
    assert!(read(&logs, "viewer.log").contains("menu: Save screen -> Save(1, \"DeadCity 1\")"), "inspect {}", logs.display());
    assert!(logs.join("../saves/slot-1.json").exists());
}

#[test]
#[ignore = "requires KQ8_GAME_DIR and a Windows graphics device"]
fn the_map_slides_zooms_turns_its_page_and_closes() {
    let logs = run("map", &["--world", "Daventry", "--command", "KQMonster::inventory Connor INVITEM_MagicMap 1,8", "--updates", "170",
        "--key", "pad:view,60", "--key", "pad-stick:right:1:0:75,70", "--key", "pad-hold:rt:90,80", "--key", "pad-hold:lt:105,95",
        "--key", "pad:rb,110", "--key", "pad-stick:left:-0.8:0:130,120", "--key", "pad:b,140", "--key", "pad-stick:left:0:-1:165,150"]);
    let (gui, pad) = (read(&logs, "gui.log"), read(&logs, "gamepad.log"));
    let views: Vec<(f32, f32)> = gui.lines().filter(|l| l.starts_with("IDCTL_MAPWIN drawn")).filter_map(|l| {
        let left = l.split("view (").nth(1)?.split(',').next()?.parse().ok()?;
        Some((left, l.split("shown ").nth(1)?.split(' ').next()?.parse().ok()?))
    }).collect();
    let (first, widest, last) = (views[0], views.iter().map(|v| v.1).fold(0.0, f32::max), views[views.len() - 1]);
    assert!(views.iter().any(|v| v.1 == first.1 && v.0 < first.0 - 40.0), "right shows more of the right; inspect {}", logs.display());
    assert!(widest > first.1 * 1.5 && last.1 < widest * 0.7, "RT comes closer, LT goes back: {first:?} {widest} {last:?}");
    assert!(read(&logs, "map.log").contains("gamepad: page +1"));
    assert!(pad.contains("place Map -> Play") && pad.lines().last().unwrap().contains("rows [0]"), "he walks again");
}

/// Tutorial `case`, asked for at update 30: what `viewer.log` says of it.
fn tutorial(name: &str, case: u8, args: &[&str]) -> String {
    let ask = format!("doPopup {case},30");
    let logs = launch(name, &[&["--world", "DeadCity", "--updates", "110", "--command", &ask], args].concat());
    read(&logs, "viewer.log")
}

#[test]
#[ignore = "requires KQ8_GAME_DIR and a Windows graphics device"]
fn a_tutorial_names_the_controls_used_last() {
    let opened = |log: &str| log.lines().find(|l| l.contains("starting help: 500.MSG case")).unwrap().to_string();
    // The controller was used before it, and B closes it.
    let log = tutorial("help-pad", 140, &["--camera", "modern", "--key", "pad:r3,20", "--key", "pad-ui:b,0"]);
    let shown = opened(&log);
    assert!(shown.contains("Gamepad { modern: true }") && ["[Y]", "[D-pad Up]", "[RT]"].iter().all(|b| shown.contains(b)), "{shown}");
    assert!(log.contains("acknowledged case 140"));
    let log = tutorial("help-pad-classic", 140, &["--camera", "classic", "--key", "pad:r3,20", "--key", "pad-ui:b,0"]);
    assert!(opened(&log).contains("Gamepad { modern: false }") && !opened(&log).contains("[Y]"));
    // Keyboard and mouse: the Modern style's own text, or the original's.
    let log = tutorial("help-keys", 140, &["--camera", "modern", "--key", "popup:enter,0"]);
    let shown = opened(&log);
    assert!(shown.contains("ModernKeyboard") && ["[Q]", "[F]"].iter().all(|k| shown.contains(k)), "{shown}");
    let log = tutorial("help-keys-classic", 140, &["--camera", "classic", "--key", "popup:enter,0"]);
    assert!(opened(&log).contains("for Keyboard") && !opened(&log).contains("[F]"));
    // Nothing used yet and a page that is right for both styles: the original's, until the D-pad is touched.
    let log = tutorial("help-switch", 133, &["--camera", "modern", "--key", "pad-ui:up,0", "--key", "pad-ui:b,0"]);
    assert!(opened(&log).contains("Keyboard") && opened(&log).contains("[Space"), "{}", opened(&log));
    assert!(log.contains("help: case 133 now for Gamepad { modern: true }") && log.contains("[A]"));
}

#[test]
#[ignore = "requires KQ8_GAME_DIR and a Windows graphics device"]
fn the_back_flip_works_as_its_help_text_says() {
    let logs = run("back-flip", &["--world", "DeadCity", "--updates", "140", "--command", "KQMonster::inventory Connor INVITEM_BroadSword 1,20",
        "--key", "pad:y,35", "--key", "pad-stick:left:0:-1:100,60", "--key", "pad:a,80"]);
    assert!(read(&logs, "connor.log").contains("jump: backJump from back"), "inspect {}", logs.display());
}
