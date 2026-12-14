//! The skeleton archers on the road from the Dead City arrival to the first hall.


#[test]
#[ignore = "requires GOG assets, graphics and genuine KQ8_SKULL_POTION_SLOT"]
fn carry_good_skull_back_across_the_river_and_reload() {
    let play = Play::new("earned-skull-return-bank");
    let source = earned_slot("KQ8_SKULL_POTION_SLOT")
        .expect("set KQ8_SKULL_POTION_SLOT to the earned SkullChamberPotionReload save");
    let start = prepare(&play, &source);
    assert_eq!(start["label"], "SkullChamberPotionReload");
    assert_eq!(start["world"], "DeadCity");
    campaign_health(&start, 12, [85, 27, 11, 2474]);
    assert!(carries_one(&start, "INVITEM_GoodSkull"));
    assert!(carries_one(&start, "INVITEM_Invulnerable"));
    assert!(region_flag(&start, "DeadCity::Portal::SixOn", "true"));
    assert!(region_flag(&start, "DeadCity::Portal::FiveOn", "false"));

    // Stay on the high bank until the launch point. The pillar blocks
    // a direct approach from the landing, so pass it on the east.
    let path = play.root.join("skull-return-bank.json");
    let route = json!({"start":25,"landmarks":[
        {"name":"Cross the high shelf","xy":[30059,203052],"radius":100,"run":false},
        {"name":"West end of the shelf","xy":[27000,203000],"radius":100,"run":false},
        {"name":"Jump south over the skull river","xy":[27000,201550],"radius":40,
            "run":false,"jump_toward":[27000,194500],"running_jump":true},
        {"name":"Land on the dry south bank","xy":[27000,194500],"radius":110,"run":false},
        {"name":"Pass east of the pillar","xy":[30000,194500],"radius":100,"run":false},
        {"name":"Face the return portal","xy":[30000,192412],"radius":100,"run":false},
        {"name":"Return with the Good Skull","xy":[27003,192412],"radius":80,"run":false,
            "until_var":{"name":"DeadCity::Portal::FiveOn","value":"true"}}
    ]});
    fs::write(&path, serde_json::to_vec(&route).unwrap()).unwrap();
    let (crossed, viewer) = leg(&play, 1, "SkullReturned", 810,
        &["--walk-route", path.to_str().unwrap()]);
    assert!(viewer.contains("walk-route at Land on the dry south bank"));
    assert!(viewer.contains("walk-route at Return with the Good Skull"));
    assert_eq!(viewer.matches("walk-route landed on update").count(), 1);
    assert!(log(&play, "SkullReturned", "connor.log").contains("jump: runJump from"));
    let traps = log(&play, "SkullReturned", "traps.log");
    assert_eq!(traps.matches("trap portrap6: On Connor").count(), 1);
    assert_eq!(traps.to_ascii_lowercase().matches("script portrap6.cs portrap6 cue 5 0").count(), 1);
    let (reloaded, _) = leg(&play, 2, "SkullReturnedReload", 45, &[]);
    for saved in [&crossed, &reloaded] {
        assert_eq!(saved["world"], "DeadCity");
        for field in ["items", "stats", "flags", "potions"] {
            assert_eq!(saved["journey"][field], start["journey"][field], "{field}");
        }
        assert!((saved["position"][0].as_f64().unwrap() - 63691.).abs() < 100.);
        assert!((saved["position"][1].as_f64().unwrap() - 110436.).abs() < 100.);
        assert!(region_flag(saved, "DeadCity::Portal::FirstFive", "true"));
        assert!(region_flag(saved, "DeadCity::Portal::FiveOn", "true"));
        assert!(region_flag(saved, "DeadCity::Portal::SixOn", "false"));
        assert_eq!(western_plate_rock(saved), western_plate_rock(&start));
        for name in ["skeleton16", "skeleton17"] {
            assert!(saved["kept"]["deadcity"]["gone"].as_array().unwrap().iter().any(|v| v == name));
        }
        assert!(!log(&play, saved["label"].as_str().unwrap(), "doors.log")
            .contains("KQStatsChangeRequestEvent 0 0 0 0 4000 to Connor"));
    }
    assert!(!log(&play, "SkullReturnedReload", "traps.log").contains("trap portrap6: On Connor"));
    assert_eq!(fs::read(play.game.join("Options.cs")).unwrap(), play.options);
}

#[test]
#[ignore = "requires GOG assets, graphics and genuine KQ8_GOOD_SKULL_SLOT"]
fn skull_chamber_potion_is_earned_and_reloaded_with_the_good_skull() {
    let play = Play::new("earned-skull-chamber-potion");
    let source = earned_slot("KQ8_GOOD_SKULL_SLOT")
        .expect("set KQ8_GOOD_SKULL_SLOT to a genuine GoodSkullReload save");
    let start = prepare(&play, &source);
    assert_eq!(start["label"], "GoodSkullReload");
    assert!(carries_one(&start, "INVITEM_GoodSkull"));
    assert!(!carries_one(&start, "INVITEM_Invulnerable"));
    let item = start["items"].as_array().unwrap().iter()
        .find(|item| item["kind"] == "INVITEM_Invulnerable"
            && item["place"]["World"]["position"] == json!([33111.,203729.,2000.])).unwrap();
    let name = item["name"].as_str().unwrap();
    let path = play.root.join("north-bank-potion.json");
    fs::write(&path, serde_json::to_vec(&json!({"start":25,"landmarks":[
        {"name":"Collect the original skull chamber potion","xy":[32750,204000],
            "radius":100,"run":false,"aim":name}
    ]})).unwrap()).unwrap();
    let (taken, viewer) = leg(&play, 1, "SkullChamberPotion", 180,
        &["--walk-route",path.to_str().unwrap()]);
    assert!(viewer.lines().any(|line| line.contains(&format!("test --aim {name} (camera through gameplay pixel"))
        && line.contains(&format!("hits {name} first"))));
    assert!(log(&play, "SkullChamberPotion", "items.log")
        .contains("IN REACH: picked up; Connor's INVITEM_Invulnerable 0 -> 1"));
    let (restored, _) = leg(&play, 2, "SkullChamberPotionReload", 45, &[]);
    for saved in [&taken,&restored] {
        assert_eq!(saved["world"], "DeadCity");
        assert!(carries_one(saved, "INVITEM_GoodSkull"));
        assert!(carries_one(saved, "INVITEM_Invulnerable"));
        let potion = saved["journey"]["items"].as_array().unwrap().iter()
            .find(|item| item["kind"] == "INVITEM_Invulnerable").unwrap();
        assert_eq!(potion["name"], name);
        assert_eq!(potion["place"]["Carried"], "Connor");
        let other: Vec<_> = saved["journey"]["items"].as_array().unwrap().iter()
            .filter(|item| item["kind"] != "INVITEM_Invulnerable").cloned().collect();
        assert_eq!(other, start["journey"]["items"].as_array().unwrap().clone());
        for field in ["stats","flags","potions"] {
            assert_eq!(saved["journey"][field], start["journey"][field]);
        }
        for field in ["object_copies","vars"] {
            assert_eq!(saved["kept"]["deadcity"][field], start["kept"]["deadcity"][field], "{field}");
        }
        let mut expected_gone = start["kept"]["deadcity"]["gone"].as_array().unwrap().clone();
        expected_gone.push(json!(name.to_ascii_lowercase()));
        expected_gone.sort_by(|a,b| a.as_str().unwrap().cmp(b.as_str().unwrap()));
        expected_gone.dedup();
        assert_eq!(saved["kept"]["deadcity"]["gone"], json!(expected_gone));
        assert_eq!(western_plate_rock(saved), western_plate_rock(&start));
    }
    assert_eq!(taken["journey"]["items"], restored["journey"]["items"]);
    assert_eq!(fs::read(play.game.join("Options.cs")).unwrap(), play.options);
}



#[test]
#[ignore = "requires GOG assets, graphics and genuine KQ8_SKULL_EASTERN_ARCHER_SLOT"]
fn original_blocks_and_jumps_cross_the_skull_river_and_reload() {
    let play = Play::new("earned-skull-river-crossing");
    let source = earned_slot("KQ8_SKULL_EASTERN_ARCHER_SLOT")
        .expect("set KQ8_SKULL_EASTERN_ARCHER_SLOT to SkullEasternArcherReload");
    let start: Value = serde_json::from_slice(&fs::read(&source).unwrap()).unwrap();
    assert_eq!(start["label"], "SkullEasternArcherReload");
    campaign_health(&start, 12, [85, 27, 11, 2474]);
    let check_state = |saved: &Value| {
        assert_eq!(saved["world"], "DeadCity");
        for field in ["stats","items","flags"] {
            assert_eq!(saved["journey"][field], start["journey"][field], "{field}");
        }
        assert_eq!(saved["view_flags"]["active"], false);
        for name in ["skeleton16","skeleton17"] {
            assert!(saved["kept"]["deadcity"]["gone"].as_array().unwrap().iter().any(|gone| gone == name));
        }
        for (flag,value) in [("FirstFive","true"),("FiveOn","false"),("SixOn","true")] {
            assert!(region_flag(saved, &format!("DeadCity::Portal::{flag}"), value));
        }
        assert_eq!(western_plate_rock(saved), western_plate_rock(&start));
        assert!(!carries_one(saved, "INVITEM_GoodSkull"));
        assert!(!carries_one(saved, "INVITEM_BadSkull"));
    };
    let labels = ["SkullLowerBlock","SkullHigherBlock","SkullRiverCrossed"];
    // Original walk-stop motion continues after the last key release.
    // The bank's safe slope starts before the flat 864-unit shelf; test
    // the actual hazard boundary, not the landmark's arrival radius.
    let check_bank = |saved: &Value| {
        assert!(saved["position"][1].as_f64().unwrap()>202250.);
        assert!(saved["position"][2].as_f64().unwrap()>614.);
    };
    let routes = [
        json!({"start":25,"landmarks":[
            {"name":"Return along the dry south bank 1","xy":[34500,193000],"radius":100,"run":false},
            {"name":"Return along the dry south bank 2","xy":[33000,192850],"radius":100,"run":false},
            {"name":"Approach the lower block from dry ground","xy":[31550,192700],"radius":50,"run":false},
            {"name":"Jump onto the lower original block","xy":[31550,193400],"radius":50,"run":false,
                "jump_toward":[32757,194133]}
        ]}),
        json!({"start":25,"landmarks":[
            {"name":"Jump onto the higher original block","xy":[32900,194300],"radius":50,"run":false,
                "jump_toward":[34550,195332]}
        ]}),
        json!({"start":25,"landmarks":[
            {"name":"Run and jump across the skull river","xy":[34600,196100],"radius":50,"run":false,
                "jump_toward":[34600,205000],"running_jump":true},
            {"name":"Reach the dry north bank","xy":[34600,203000],"radius":90,"run":false}
        ]}),
    ];
    let (mut saved, first) = if let Some(checkpoint) = earned_slot("KQ8_SKULL_RIVER_CHECKPOINT") {
        let saved = prepare(&play, &checkpoint);
        check_state(&saved);
        let first = labels.iter().position(|label| saved["label"] == *label)
            .expect("checkpoint must be an earned block or river-crossing save") + 1;
        (saved, first)
    } else {
        (prepare(&play, &source), 0)
    };
    let mut slot = 1;
    for i in first..routes.len() {
        let path = play.root.join(format!("skull-river-{i}.json"));
        fs::write(&path, serde_json::to_vec(&routes[i]).unwrap()).unwrap();
        let mut inputs = vec!["--walk-route",path.to_str().unwrap()];
        if saved["view_flags"]["active"] == true {
            inputs.extend(["--key","physical:F2,3"]);
        }
        let (next, viewer) = leg(&play, slot, labels[i], [300,150,220][i], &inputs);
        assert!(viewer.contains("walk-route landed on update"), "no landing for {}", labels[i]);
        let motion = log(&play, labels[i], "connor.log");
        assert!(motion.contains(if i == 2 { "jump: runJump from" } else { "jump: jump from" }),
            "original jump kind was not accepted for {}", labels[i]);
        assert!(!motion.contains("jump refused:"), "jump refused for {}", labels[i]);
        check_state(&next);
        let p = next["position"].as_array().unwrap();
        if i < 2 {
            assert!((p[2].as_f64().unwrap()-[1779.,2689.][i]).abs()<30.,
                "{} did not end on the original block: {p:?}",labels[i]);
        } else {
            assert!(viewer.contains("walk-route at Reach the dry north bank"));
            check_bank(&next);
        }
        saved = next;
        slot += 1;
    }
    let (restored, _) = leg(&play, slot, "SkullRiverCrossedReload", 45, &[]);
    check_state(&restored);
    assert_eq!(restored["journey"]["stats"], saved["journey"]["stats"]);
    check_bank(&saved);
    check_bank(&restored);
    assert_eq!(fs::read(play.game.join("Options.cs")).unwrap(), play.options);
}

use super::{
    carries_one, earned_slot, hero_flag,
    shadow::{leg, log, prepare},
    wizard_ring::enter_dead_city,
    Play,
};
use serde_json::{json, Value};
use std::{fs, path::PathBuf};

fn check_first_hall(save: &Value) {
    assert_eq!(save["world"], "DeadCity");
    assert!(carries_one(save, "INVITEM_Paddle"));
    let removed = save["kept"]["deadcity"]["gone"].as_array().unwrap();
    for name in ["introtp", "skeleton14", "skeleton15", "dpaddle"] {
        assert!(
            removed
                .iter()
                .any(|v| v.as_str().is_some_and(|n| n.eq_ignore_ascii_case(name))),
            "{name} was not removed"
        );
    }
}

#[test]
#[ignore = "requires GOG assets and graphics; optional earned KQ8_DEAD_CITY_ARRIVAL_SLOT"]
fn entrance_archers_and_paddle() {
    earn_paddle();
}

fn earn_paddle() -> PathBuf {
    let play = Play::new("dead-city-first-hall");
    let source = earned_slot("KQ8_DEAD_CITY_ARRIVAL_SLOT").unwrap_or_else(enter_dead_city);
    let start = prepare(&play, &source);
    assert_eq!(start["label"], "DeadCityReload");
    assert_eq!(start["world"], "DeadCity");
    assert!(hero_flag(&start, "Daventry::BeenThere::DoneThat", "1"));
    assert!(carries_one(&start, "INVITEM_SmallAx") && carries_one(&start, "INVITEM_SmCrossbow"));
    let path = play.root.join("first-hall.json");
    let route = json!({"start":3,"landmarks":[
        {"name":"Enter the skeleton archers' approach","xy":[182262,53700],"radius":150,"scene":{"trigger":"introtp","controller":"introtp"}},
        {"name":"Fight the west skeleton archer","xy":[181530,64660],"radius":220,"run":true,"fight":"skeleton14","big_swing":true},
        {"name":"Fight the east skeleton archer","xy":[182680,65060],"radius":250,"run":true,"fight":"skeleton15","big_swing":true},
        {"name":"Go west of the first hall","xy":[177950,67400],"radius":240,"run":true},
        {"name":"Approach the paddle rack","xy":[173750,74689],"radius":145,"run":false,"aim":"dpaddle"}
    ]});
    fs::write(&path, serde_json::to_vec(&route).unwrap()).unwrap();
    let (saved, viewer) = leg(
        &play,
        1,
        "FirstHallPaddle",
        1450,
        &["--walk-route", path.to_str().unwrap()],
    );
    assert!(viewer.contains("walk-route scene complete at Enter the skeleton archers' approach"));
    assert!(viewer.lines().any(|line| line
        .contains("test --aim dpaddle (camera through gameplay pixel")
        && line.contains("hits dpaddle first")));
    assert!(log(&play, "FirstHallPaddle", "doors.log")
        .contains("TalkComplete 2000 64 0 86 2 to introtp"));
    let fight = log(&play, "FirstHallPaddle", "fight.log");
    for enemy in ["skeleton14", "skeleton15"] {
        assert!(fight.contains(&format!("{enemy}: hit by Connor")));
        assert_eq!(
            fight
                .matches(&format!("{enemy}: its death ended (rule 32)"))
                .count(),
            1
        );
    }
    let items = log(&play, "FirstHallPaddle", "items.log");
    assert_eq!(items.matches("INVITEM_Paddle 0 -> 1").count(), 1);
    check_first_hall(&saved);
    let (again, _) = leg(&play, 2, "FirstHallReload", 55, &[]);
    check_first_hall(&again);
    assert_eq!(saved["journey"]["stats"], again["journey"]["stats"]);
    assert_eq!(
        fs::read(play.game.join("Options.cs")).unwrap(),
        play.options
    );
    play.slots.join("slot-3.json")
}

fn region_flag(save: &Value, name: &str, value: &str) -> bool {
    save["kept"]["deadcity"]["vars"]
        .as_array()
        .unwrap()
        .iter()
        .any(|pair| pair[0] == name && pair[1] == value)
}

#[test]
#[ignore = "requires GOG assets and graphics; optional earned KQ8_DEAD_CITY_PADDLE_SLOT"]
fn four_paddle_pedestals_open_the_death_hall() {
    open_death_hall();
}

fn open_death_hall() -> PathBuf {
    let play = Play::new("dead-city-pedestals");
    let source = earned_slot("KQ8_DEAD_CITY_PADDLE_SLOT").unwrap_or_else(earn_paddle);
    let first = prepare(&play, &source);
    assert_eq!(first["label"], "FirstHallReload");
    check_first_hall(&first);
    let steps = [
        (
            "Scary3",
            "FirstPedestal",
            [173620, 65850],
            [175015, 65850],
            None,
            "pushccw",
            "1",
            620,
        ),
        (
            "Scary2",
            "SecondPedestal",
            [176400, 57860],
            [175015, 57860],
            None,
            "pushcw",
            "2",
            620,
        ),
        (
            "Scary4",
            "ThirdPedestal",
            [187920, 67100],
            [189395, 67100],
            Some(([186180, 67000], true)),
            "pushcw",
            "3",
            720,
        ),
        (
            "Scary5",
            "HallOpened",
            [190870, 59090],
            [189395, 59090],
            Some(([189120, 63360], false)),
            "pushoff",
            "3",
            1000,
        ),
    ];
    for (i, (name, label, at, push, approach, movement, count, tick)) in
        steps.into_iter().enumerate()
    {
        let mut points = Vec::new();
        if let Some((xy, run)) = approach {
            points.push(json!({"name":"Round the pedestal","xy":xy,"radius":145,"run":run}));
        }
        points.push(json!({"name":format!("Place the paddle on {name}"),"xy":at,"radius":145,"run":false,"aim":name}));
        points.push(
            json!({"name":format!("Push the paddle at {name}"),"xy":push,"radius":80,"run":false,
            "until_var":{"name":"DeadCity::Paddle::Active","value":name}}),
        );
        if i == 0 {
            points.push(json!({"name":"Defeat the skeleton approaching the pedestal","xy":[175440,65904],"radius":330,"fight":"skeleton20","big_swing":true}));
        }
        let path = play.root.join(format!("{name}.json"));
        fs::write(
            &path,
            serde_json::to_vec(&json!({"start":3,"landmarks":points})).unwrap(),
        )
        .unwrap();
        let (saved, viewer) = leg(
            &play,
            i as u32 + 1,
            label,
            tick,
            &[
                "--key",
                "left:IDCTL_INVBAR_QUEST2,8",
                "--walk-route",
                path.to_str().unwrap(),
            ],
        );
        assert!(viewer.lines().any(|line| line
            .contains(&format!("test --aim {name} (camera through gameplay pixel"))
            && line.contains(&format!("hits {name} first"))));
        assert!(region_flag(&saved, "DeadCity::Paddle::Active", name));
        assert!(region_flag(&saved, "DeadCity::Paddle::Used", count));
        let doors = log(&play, label, "doors.log");
        if i < 3 {
            assert_eq!(
                doors
                    .matches(&format!("movement '{movement}' ended: tells"))
                    .count(),
                1
            );
            assert!(carries_one(&saved, "INVITEM_Paddle"));
        } else {
            assert!(region_flag(&saved, "DeadCity::Paddle::Activate", name));
            assert!(doors.contains("laserctr.cs line 69: handsOff 0"));
            assert_eq!(
                saved["kept"]["deadcity"]["interactions"]["doors"]["ltddoor2"]["state"],
                "Opened"
            );
            assert_eq!(
                saved["kept"]["deadcity"]["interactions"]["doors"]["rtddoor2"]["state"],
                "Opened"
            );
        }
    }
    assert_eq!(
        fs::read(play.game.join("Options.cs")).unwrap(),
        play.options
    );
    play.slots.join("slot-5.json")
}

#[test]
#[ignore = "requires GOG assets and graphics; optional earned KQ8_DEATH_HALL_SLOT"]
fn opened_doors_to_tile_floor() {
    reach_tiles();
}

fn reach_tiles() -> PathBuf {
    let play = Play::new("earned-tile-floor");
    let source = earned_slot("KQ8_DEATH_HALL_SLOT").unwrap_or_else(open_death_hall);
    let hall = prepare(&play, &source);
    assert_eq!(hall["label"], "HallOpened");
    assert_eq!(
        hall["kept"]["deadcity"]["interactions"]["doors"]["ltddoor2"]["state"],
        "Opened"
    );
    let path = play.root.join("enter-hall.json");
    let route = json!({"start":3,"landmarks":[
        {"name":"Approach the unlocked hall doors","xy":[182290,70000],"radius":155,"run":false},
        {"name":"Enter the hall of death","xy":[182290,74400],"radius":120,
            "until_var":{"name":"DeadCity::DeadHall::TrapOn","value":"false"}}
    ]});
    fs::write(&path, serde_json::to_vec(&route).unwrap()).unwrap();
    let (entry, _) = leg(
        &play,
        1,
        "TileEntry",
        750,
        &["--walk-route", path.to_str().unwrap()],
    );
    assert!(
        log(&play, "TileEntry", "connor.log").contains("enters the Tile state: 64 of 64 stones")
    );
    assert_eq!(entry["tile"]["stage"], "Keys");
    assert_eq!(entry["tile"]["expected"], 0);
    assert_eq!(
        fs::read(play.game.join("Options.cs")).unwrap(),
        play.options
    );
    play.slots.join("slot-2.json")
}

#[test]
#[ignore = "requires GOG assets and graphics; optional earned KQ8_TILE_ENTRY_SLOT"]
fn saved_tile_jump_finishes_once_and_returns_to_the_strip() {
    let play = Play::new("earned-tile-jump");
    let source = earned_slot("KQ8_TILE_ENTRY_SLOT").unwrap_or_else(reach_tiles);
    let start = prepare(&play, &source);
    assert_eq!(start["label"], "TileEntry");
    assert_eq!(start["tile"]["stage"], "Keys");
    let (air, _) = leg(&play, 1, "TileJump", 31, &["--hold", "1,0,0,15,18"]);
    assert_eq!(
        air["tile"]["stage"]["Jumping"]["to"],
        json!({"row":0,"col":4})
    );
    assert_eq!(air["special"]["movement"], "tilejump1");
    let phase = air["special"]["phase"].as_f64().unwrap();
    assert!(phase > 0. && phase < 1.);
    let (ground, _) = leg(&play, 2, "TileLanding", 165, &[]);
    let log = log(&play, "TileLanding", "connor.log");
    assert!(
        log.contains("restored Tile: 64 of 64 stones rebuilt; completed 0 letters; stage Jumping")
    );
    assert_eq!(log.matches("expected D tile07: WRONG").count(), 1);
    assert_eq!(log.matches("Tile: teleportup ended:").count(), 1);
    assert_eq!(ground["tile"]["stage"], "Keys");
    assert_eq!(ground["tile"]["expected"], 0);
    assert_eq!(ground["tile"]["lines"]["teleported"], true);
    assert_eq!(ground["journey"]["stats"], air["journey"]["stats"]);
    assert_eq!(
        fs::read(play.game.join("Options.cs")).unwrap(),
        play.options
    );
}

#[test]
#[ignore = "requires GOG assets and graphics; optional pre-checkpoint KQ8_LEGACY_TILE_ENTRY_SLOT"]
fn old_tile_entrance_recovers_the_original_first_jump() {
    let play = Play::new("legacy-tile-entrance");
    let old = earned_slot("KQ8_LEGACY_TILE_ENTRY_SLOT");
    let source = old
        .clone()
        .unwrap_or_else(|| earned_slot("KQ8_TILE_ENTRY_SLOT").unwrap_or_else(reach_tiles));
    let mut entrance = prepare(&play, &source);
    assert_eq!(entrance["label"], "TileEntry");
    if old.is_none() {
        // Isolate the prior on-disk representation without changing the
        // player's position, stats, camera, scripts or installed files.
        assert_eq!(entrance["tile"]["expected"], 0);
        entrance.as_object_mut().unwrap().remove("tile");
        fs::write(
            play.slots.join("slot-1.json"),
            serde_json::to_vec(&entrance).unwrap(),
        )
        .unwrap();
    }
    assert!(entrance.get("tile").is_none());
    let (saved, _) = leg(&play, 1, "RecoveredTile", 165, &["--hold", "1,0,0,15,18"]);
    let connor = log(&play, "RecoveredTile", "connor.log");
    assert!(connor.contains("restored Tile from the original hall entrance in an older save"));
    assert_eq!(connor.matches("expected D tile07: WRONG").count(), 1);
    assert_eq!(saved["tile"]["expected"], 0);
    assert_eq!(saved["tile"]["stage"], "Keys");
    assert_eq!(
        fs::read(play.game.join("Options.cs")).unwrap(),
        play.options
    );
}

fn tile_route(play: &Play, file: &str, cells: &[(i32, i32)]) -> PathBuf {
    use kq8_core::tile_puzzle::{ORIGIN, SPACING};
    let points: Vec<_> = cells
        .iter()
        .map(|&(row, col)| {
            json!({
                "name":format!("Jump to row {row} column {col}"),
                "xy":[ORIGIN[0]+col as f32*SPACING,ORIGIN[1]+row as f32*SPACING],
                "radius":125,"tile_jump":true
            })
        })
        .collect();
    let path = play.root.join(file);
    fs::write(
        &path,
        serde_json::to_vec(&json!({"start":3,"landmarks":points})).unwrap(),
    )
    .unwrap();
    path
}

#[test]
#[ignore = "requires GOG assets and graphics; optional earned KQ8_TILE_ENTRY_SLOT"]
fn tile_teleport_resumes_its_flight_and_speaks_once() {
    let play = Play::new("earned-tile-teleport");
    let source = earned_slot("KQ8_TILE_ENTRY_SLOT").unwrap_or_else(reach_tiles);
    let start = prepare(&play, &source);
    assert_eq!(start["label"], "TileEntry");
    let path = tile_route(&play, "d.json", &[(-1, 5), (-1, 6), (0, 7)]);
    let (down, _) = leg(
        &play,
        1,
        "TileDescending",
        132,
        &["--walk-route", path.to_str().unwrap()],
    );
    assert_eq!(down["tile"]["stage"]["Down"]["right"], true);
    assert_eq!(down["tile"]["expected"], 1);
    assert_eq!(down["special"]["movement"], "teleportdown");
    let (up, _) = leg(&play, 2, "TileRising", 19, &[]);
    assert_eq!(up["tile"]["stage"]["Up"]["right"], true);
    assert_eq!(up["special"]["movement"], "teleportup");
    assert!(up["camera"]["flight"].is_object());
    let (idle, _) = leg(&play, 3, "TileTeleportReload", 155, &[]);
    assert_eq!(idle["tile"]["stage"], "Keys");
    assert_eq!(idle["tile"]["expected"], 1);
    assert_eq!(idle["tile"]["lines"]["had_right"], true);
    assert_eq!(idle["camera"]["cam"]["hold"], true);
    assert_eq!(
        log(&play, "TileRising", "connor.log")
            .matches("Tile: teleportdown ended: put at")
            .count(),
        1
    );
    let final_log = log(&play, "TileTeleportReload", "connor.log");
    assert_eq!(
        final_log
            .matches("Tile: teleportup ended: says 2000/2/0/3")
            .count(),
        1
    );
    assert!(!final_log.contains("Tile: teleportdown ended:"));
    assert_eq!(
        fs::read(play.game.join("Options.cs")).unwrap(),
        play.options
    );
}

#[test]
#[ignore = "requires GOG assets and graphics; optional earned KQ8_TILE_ENTRY_SLOT"]
fn restored_letter_sequence_earns_deaths_key() {
    earn_maze_key();
}

fn earn_maze_key() -> PathBuf {
    let play = Play::new("earned-death-maze-key");
    let source = earned_slot("KQ8_TILE_ENTRY_SLOT").unwrap_or_else(reach_tiles);
    let start = prepare(&play, &source);
    assert_eq!(start["label"], "TileEntry");
    let path = tile_route(&play, "d.json", &[(-1, 5), (-1, 6), (0, 7)]);
    let (letter, _) = leg(
        &play,
        1,
        "TileD",
        400,
        &["--walk-route", path.to_str().unwrap()],
    );
    assert_eq!(letter["tile"]["expected"], 1);
    assert_eq!(letter["tile"]["stage"], "Keys");
    assert_eq!(letter["tile"]["lines"]["had_right"], true);
    assert!(letter["special"].is_null());
    // Each tile-owned Special must actually finish before the next input.
    // Two jumps cross the strip, then D lands and teleports exactly once.
    let d = log(&play, "TileD", "connor.log");
    assert_eq!(d.matches("Tile: landed from").count(), 3);
    assert_eq!(d.matches("the start strip: nothing").count(), 2);
    assert_eq!(d.matches("expected D tile07: RIGHT").count(), 1);
    assert_eq!(d.matches("Tile: teleportdown ended:").count(), 1);
    assert_eq!(d.matches("Tile: teleportup ended:").count(), 1);
    let path = tile_route(&play, "eath.json", &[(6, 3), (2, 1), (5, 6), (1, 0)]);
    let (key, _) = leg(
        &play,
        2,
        "DeathMazeKey",
        2650,
        &["--walk-route", path.to_str().unwrap()],
    );
    let connor = log(&play, "DeathMazeKey", "connor.log");
    assert!(
        connor.contains("restored Tile: 64 of 64 stones rebuilt; completed 1 letters; stage Keys")
    );
    for right in [
        "expected E tile63: RIGHT",
        "expected A tile21: RIGHT",
        "expected T tile56: RIGHT",
        "expected H tile10: RIGHT",
    ] {
        assert_eq!(connor.matches(right).count(), 1);
    }
    assert_eq!(connor.matches("SOLVED: leaves the Tile state").count(), 1);
    assert!(key["tile"].is_null() && carries_one(&key, "INVITEM_KeyToDeathMaze"));
    let (restored, _) = leg(&play, 3, "MazeKeyReload", 55, &[]);
    assert!(restored["tile"].is_null() && carries_one(&restored, "INVITEM_KeyToDeathMaze"));
    assert_eq!(key["journey"]["stats"], restored["journey"]["stats"]);
    assert_eq!(
        fs::read(play.game.join("Options.cs")).unwrap(),
        play.options
    );
    play.slots.join("slot-4.json")
}

fn gate_approach(play: &Play) -> PathBuf {
    let mut points = Vec::new();
    for xy in [
        [177500, 70250],
        [177500, 84000],
        [178750, 88250],
        [180500, 90000],
    ] {
        points.push(json!({"name":format!("Approach the gate {}",points.len()+1),"xy":xy,"radius":235,"run":true}));
    }
    points.push(json!({"name":"Use Death's key","xy":[181750,100700],"radius":150,"run":true,"aim":"spmove"}));
    let path = play.root.join("unlock.json");
    fs::write(
        &path,
        serde_json::to_vec(&json!({"start":3,"landmarks":points})).unwrap(),
    )
    .unwrap();
    path
}

fn check_gate_used_key(start: &Value, opened: &Value, doors: &str) {
    let item = start["journey"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| {
            item["kind"] == "INVITEM_KeyToDeathMaze" && item["place"]["Carried"] == "Connor"
        })
        .unwrap();
    let key_name = item["name"].as_str().unwrap();
    let request = format!("spmove.cs line 20: {key_name}: item deletion requested");
    let removed = format!("{key_name}: item destruction completed after trap departures");
    assert_eq!(doors.matches(&request).count(), 1);
    assert_eq!(doors.matches(&removed).count(), 1);
    assert!(doors.find(&request).unwrap() < doors.find(&removed).unwrap());
    assert!(!opened["journey"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .any(|item| item["kind"] == "INVITEM_KeyToDeathMaze"));
}

#[test]
#[ignore = "requires GOG assets and graphics; optional earned KQ8_DEATH_KEY_SLOT"]
fn death_key_opens_the_spike_gate() {
    let play = Play::new("earned-spike-gate");
    let source = earned_slot("KQ8_DEATH_KEY_SLOT").unwrap_or_else(earn_maze_key);
    let start = prepare(&play, &source);
    assert_eq!(start["label"], "MazeKeyReload");
    assert!(carries_one(&start, "INVITEM_KeyToDeathMaze"));
    let path = gate_approach(&play);
    let (opened, viewer) = leg(
        &play,
        1,
        "MazeGateOpen",
        397,
        &[
            "--key",
            "left:IDCTL_INVBAR_QUEST2,8",
            "--walk-route",
            path.to_str().unwrap(),
        ],
    );
    assert!(viewer.lines().any(
        |l| l.contains("test --aim spmove (camera through gameplay pixel")
            && l.contains("hits spmove first")
    ));
    let doors = log(&play, "MazeGateOpen", "doors.log");
    check_gate_used_key(&start, &opened, &doors);
    assert_eq!(
        doors
            .matches("door spmove: movement 'open' finished; state opened")
            .count(),
        1
    );
    assert!(doors.contains("spmove.cs line 22: addMapIcon dc_gate1.bmp"));
    assert_eq!(
        opened["kept"]["deadcity"]["interactions"]["doors"]["spmove"]["state"],
        "Opened"
    );
    let path = play.root.join("cross.json");
    let route = json!({"start":3,"landmarks":[{"name":"Cross the lowered gate","xy":[181750,104750],"radius":240,"run":true}]});
    fs::write(&path, serde_json::to_vec(&route).unwrap()).unwrap();
    let (crossed, viewer) = leg(
        &play,
        2,
        "AcrossMazeGate",
        54,
        &["--walk-route", path.to_str().unwrap()],
    );
    assert!(viewer.contains("walk-route at Cross the lowered gate"));
    assert!(crossed["position"][1].as_f64().unwrap() > 104000.0);
    assert_eq!(
        crossed["kept"]["deadcity"]["interactions"]["doors"]["spmove"]["state"],
        "Opened"
    );
    assert!(!crossed["journey"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .any(|item| item["kind"] == "INVITEM_KeyToDeathMaze"));
    assert_eq!(
        fs::read(play.game.join("Options.cs")).unwrap(),
        play.options
    );
}

/// Identify the earned drop by kind and hall, independent of its generated name.
fn hall_drop<'a>(save: &'a Value, kind: &str) -> &'a Value {
    let mut drops = save["items"].as_array().unwrap().iter().filter(|item| {
        let pos = &item["place"]["World"]["position"];
        item["kind"] == kind
            && pos[0]
                .as_f64()
                .is_some_and(|x| (170000.0..190000.0).contains(&x))
            && pos[1]
                .as_f64()
                .is_some_and(|y| (58000.0..75000.0).contains(&y))
    });
    let drop = drops
        .next()
        .unwrap_or_else(|| panic!("missing {kind} in the first hall"));
    assert!(drops.next().is_none(), "ambiguous {kind} in the first hall");
    drop
}

#[test]
#[ignore = "requires GOG assets and graphics; optional earned KQ8_DEATH_KEY_SLOT"]
fn hall_combat_drops_replace_the_axe_and_reload() {
    earn_hall_equipment();
}

fn earn_hall_equipment() -> PathBuf {
    let play = Play::new("earned-hall-equipment");
    let source = earned_slot("KQ8_DEATH_KEY_SLOT").unwrap_or_else(earn_maze_key);
    let start = prepare(&play, &source);
    assert_eq!(start["label"], "MazeKeyReload");
    assert!(carries_one(&start, "INVITEM_SmallAx"));
    let axe = start["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["kind"] == "INVITEM_SmallAx" && item["place"]["Carried"] == "Connor")
        .unwrap();
    let crystal = hall_drop(&start, "INVITEM_Crystal");
    let sword = hall_drop(&start, "INVITEM_BroadSword");
    let mut points = Vec::new();
    for (drop, dx, dy, radius) in [(crystal, 430.0, -320.0, 160), (sword, 490.0, -300.0, 150)] {
        let p = &drop["place"]["World"]["position"];
        points.push(
            json!({"name":format!("Pick up {}",drop["kind"]),"aim":drop["name"],
            "xy":[p[0].as_f64().unwrap()+dx,p[1].as_f64().unwrap()+dy],"radius":radius}),
        );
    }
    let path = play.root.join("pickups.json");
    fs::write(
        &path,
        serde_json::to_vec(&json!({"start":3,"landmarks":points})).unwrap(),
    )
    .unwrap();
    let (taken, viewer) = leg(
        &play,
        1,
        "HallEquipment",
        170,
        &["--walk-route", path.to_str().unwrap()],
    );
    for item in [crystal, sword] {
        let name = item["name"].as_str().unwrap();
        assert!(viewer.lines().any(|line| line
            .contains(&format!("test --aim {name} (camera through gameplay pixel"))
            && line.contains(&format!("hits {name} first"))));
    }
    let (restored, _) = leg(&play, 2, "HallEquipmentReload", 45, &[]);
    let mut expected = start["journey"]["stats"].clone();
    let hand = expected["stats"][1].as_i64().unwrap();
    expected["stats"][1] = json!(hand + 2);
    for save in [&taken, &restored] {
        assert_eq!(save["journey"]["stats"], expected);
        assert!(carries_one(save, "INVITEM_KeyToDeathMaze"));
        for drop in [crystal, sword] {
            assert!(carries_one(save, drop["kind"].as_str().unwrap()));
            assert!(save["items"]
                .as_array()
                .unwrap()
                .iter()
                .any(|i| i["name"] == drop["name"] && i["place"]["Carried"] == "Connor"));
        }
        let exchanged = hall_drop(save, "INVITEM_SmallAx");
        assert_eq!(exchanged["name"], axe["name"]);
        assert_eq!(
            exchanged["place"]["World"]["position"],
            sword["place"]["World"]["position"]
        );
    }
    assert_eq!(
        fs::read(play.game.join("Options.cs")).unwrap(),
        play.options
    );
    play.slots.join("slot-2.json")
}

#[test]
#[ignore = "requires GOG assets and graphics; optional earned KQ8_HALL_EQUIPMENT_SLOT"]
fn equipped_connor_defeats_the_three_maze_guards() {
    earn_gate_victory();
}

fn draw_key(tick: u32) -> String {
    use kq8_core::keyboard_menu::{keyword, Bindings};
    // Each leg uses a fresh preference directory. The installed key is
    // the logical action, while physical: expects the viewer's binding.
    let bindings = Bindings::modern_default();
    format!("physical:{},{tick}", keyword(bindings.0[6]).unwrap())
}

fn earn_gate_victory() -> PathBuf {
    let play = Play::new("earned-maze-guards");
    let source = earned_slot("KQ8_HALL_EQUIPMENT_SLOT").unwrap_or_else(earn_hall_equipment);
    let start = prepare(&play, &source);
    assert_eq!(start["label"], "HallEquipment");
    for kind in [
        "INVITEM_KeyToDeathMaze",
        "INVITEM_Crystal",
        "INVITEM_BroadSword",
    ] {
        assert!(carries_one(&start, kind));
    }
    let path = gate_approach(&play);
    let draw = draw_key(348);
    let (armed, _) = leg(
        &play,
        1,
        "ArmedMazeGate",
        390,
        &[
            "--key",
            "left:IDCTL_INVBAR_QUEST2,8",
            "--key",
            &draw,
            "--walk-route",
            path.to_str().unwrap(),
        ],
    );
    check_gate_used_key(&start, &armed, &log(&play, "ArmedMazeGate", "doors.log"));
    assert_eq!(armed["weapon_state"]["set_mode"], "Hand");
    assert_eq!(armed["weapon_state"]["ready_item"], "INVITEM_BroadSword");
    assert_eq!(
        armed["kept"]["deadcity"]["interactions"]["doors"]["spmove"]["state"],
        "Opened"
    );
    // Defeating the first guard raises Connor to level nine and refills
    // health. Reserve the crystal for the damage taken after that refill.
    let heal = json!({"slot":2,"at_health":1});
    let path = play.root.join("guards.json");
    let points = json!([
        {"name":"Fight the east guard","xy":[181970,103520],"radius":235,"run":true,
            "fight":"skeleton5","keep_weapon":true,"heal":heal},
        {"name":"Fight the west guard","xy":[181970,103520],"radius":435,
            "fight":"skeleton4","keep_weapon":true,"heal":heal},
        // The archer retreats out of sword reach before a swing connects.
        {"name":"Fight the archer","xy":[182210,106400],"radius":250,"run":true,
            "fight":"skeleton6","ranged":true,"heal":heal}
    ]);
    fs::write(
        &path,
        serde_json::to_vec(&json!({"start":3,"landmarks":points})).unwrap(),
    )
    .unwrap();
    let (cleared, viewer) = leg(
        &play,
        2,
        "MazeSentries",
        550,
        &["--walk-route", path.to_str().unwrap(), "--key", "2,330"],
    );
    let combat = log(&play, "MazeSentries", "fight.log");
    let items = log(&play, "MazeSentries", "items.log");
    assert!(viewer.lines().any(|line| line
        .contains("test --aim skeleton6 (camera through gameplay pixel")
        && line.contains("the aim pick meets character skeleton6")));
    assert!(combat.contains("skeleton6: hit by Connor, Projectile"));
    assert!(!combat.contains("test --swing skeleton6"));
    assert_eq!(items.matches("INVITEM_Crystal, slot used").count(), 1);
    for name in ["skeleton5", "skeleton4", "skeleton6"] {
        assert!(combat.contains(&format!("{name}: hit by Connor")));
        assert_eq!(
            combat
                .matches(&format!("{name}: its death ended (rule 32)"))
                .count(),
            1
        );
    }
    let (restored, _) = leg(&play, 3, "MazeGuardsReload", 45, &[]);
    for save in [&cleared, &restored] {
        assert!(carries_one(save, "INVITEM_BroadSword"));
        assert!(!carries_one(save, "INVITEM_Crystal"));
        let gone = save["kept"]["deadcity"]["gone"].as_array().unwrap();
        for name in ["skeleton5", "skeleton4", "skeleton6"] {
            assert!(gone
                .iter()
                .any(|v| v.as_str().is_some_and(|n| n.eq_ignore_ascii_case(name))));
        }
    }
    assert_eq!(restored["journey"]["stats"], cleared["journey"]["stats"]);
    assert_eq!(
        fs::read(play.game.join("Options.cs")).unwrap(),
        play.options
    );
    play.slots.join("slot-4.json")
}

#[test]
#[ignore = "requires GOG assets and graphics; optional earned KQ8_MAZE_GUARDS_SLOT"]
fn gate_drops_and_northwest_passage_reload() {
    reach_north_corner();
}

fn reach_north_corner() -> PathBuf {
    let play = Play::new("earned-north-maze-corner");
    let source = earned_slot("KQ8_MAZE_GUARDS_SLOT").unwrap_or_else(earn_gate_victory);
    let start = prepare(&play, &source);
    assert_eq!(start["label"], "MazeGuardsReload");
    let mut herbs: Vec<_> = start["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|item| {
            let pos = &item["place"]["World"]["position"];
            item["kind"] == "INVITEM_Mushroom"
                && pos[0]
                    .as_f64()
                    .is_some_and(|x| (180000.0..186000.0).contains(&x))
                && pos[1]
                    .as_f64()
                    .is_some_and(|y| (100000.0..108000.0).contains(&y))
        })
        .collect();
    assert_eq!(herbs.len(), 2);
    herbs.sort_by(|a, b| {
        let y = |v: &Value| v["place"]["World"]["position"][1].as_f64().unwrap();
        y(b).total_cmp(&y(a))
    });
    let mut points = Vec::new();
    for item in &herbs {
        let p = &item["place"]["World"]["position"];
        // Drops near the gate can land against its wall. Stop short and
        // let the gameplay camera and the normal pickup reach decide.
        points.push(json!({"name":format!("Collect {}",item["name"]),"aim":item["name"],
            "xy":[p[0].as_f64().unwrap()-180.0,p[1].as_f64().unwrap()+280.0],"radius":950,"run":true}));
    }
    for xy in [
        [182185, 110160],
        [178000, 110250],
        [168000, 112250],
        [165750, 112250],
        [162250, 116000],
    ] {
        points.push(json!({"name":format!("Northwest passage {}",points.len()),"xy":xy,"radius":180,"run":true}));
    }
    let path = play.root.join("corner.json");
    fs::write(
        &path,
        serde_json::to_vec(&json!({"start":3,"landmarks":points})).unwrap(),
    )
    .unwrap();
    let (corner, viewer) = leg(
        &play,
        1,
        "NorthMazeCorner",
        480,
        &["--walk-route", path.to_str().unwrap()],
    );
    for item in &herbs {
        let name = item["name"].as_str().unwrap();
        assert!(viewer.lines().any(|l| l
            .contains(&format!("test --aim {name} (camera through gameplay pixel"))
            && l.contains(&format!("hits {name} first"))));
    }
    let (restored, _) = leg(&play, 2, "NorthCornerReload", 45, &[]);
    for save in [&corner, &restored] {
        assert!((161500.0..163000.0).contains(&save["position"][0].as_f64().unwrap()));
        assert!((115500.0..117000.0).contains(&save["position"][1].as_f64().unwrap()));
        assert_eq!(save["journey"]["stats"], start["journey"]["stats"]);
        assert!(save["journey"]["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["kind"] == "INVITEM_Mushroom"
                && item["place"]["Carried"] == "Connor"
                && item["quantity"] == 2));
    }
    assert_eq!(
        fs::read(play.game.join("Options.cs")).unwrap(),
        play.options
    );
    play.slots.join("slot-3.json")
}

#[test]
#[ignore = "requires GOG assets and graphics; optional earned KQ8_NORTH_MAZE_CORNER_SLOT"]
fn northern_mace_guard_and_archers_reload() {
    earn_north_junction();
}

fn earn_north_junction() -> PathBuf {
    let play = Play::new("earned-north-maze-guards");
    let source = earned_slot("KQ8_NORTH_MAZE_CORNER_SLOT").unwrap_or_else(reach_north_corner);
    let start = prepare(&play, &source);
    assert_eq!(start["label"], "NorthCornerReload");
    assert!(carries_one(&start, "INVITEM_BroadSword"));
    let draw = draw_key(8);
    let path = play.root.join("junction.json");
    let points = json!([
        {"name":"Fight the mace guard","xy":[162250,122500],"radius":400,"run":true,
            "fight":"skeleton29","keep_weapon":true},
        {"name":"Fight the east junction archer","xy":[162250,122500],"radius":500,"run":true,
            "fight":"skeleton28","ranged":true,"keep_weapon":true},
        {"name":"Fight the west junction archer","xy":[162250,122500],"radius":500,"run":true,
            "fight":"skeleton27","ranged":true}
    ]);
    fs::write(
        &path,
        serde_json::to_vec(&json!({"start":3,"landmarks":points})).unwrap(),
    )
    .unwrap();
    let (cleared, _) = leg(
        &play,
        1,
        "NorthMazeGuards",
        760,
        &["--key", &draw, "--walk-route", path.to_str().unwrap()],
    );
    let combat = log(&play, "NorthMazeGuards", "fight.log");
    for name in ["skeleton29", "skeleton28", "skeleton27"] {
        assert!(combat.contains(&format!("{name}: hit by Connor")));
        assert_eq!(
            combat
                .matches(&format!("{name}: its death ended (rule 32)"))
                .count(),
            1
        );
    }
    assert_eq!(
        log(&play, "NorthMazeGuards", "items.log")
            .matches("INVITEM_Mushroom, slot used")
            .count(),
        2
    );
    assert_eq!(
        cleared["journey"]["stats"]["level"],
        start["journey"]["stats"]["level"]
    );
    assert_eq!(
        cleared["journey"]["stats"]["stats"][4].as_i64().unwrap(),
        start["journey"]["stats"]["stats"][4].as_i64().unwrap() + 650
    );
    let (restored, _) = leg(&play, 2, "NorthJunctionReload", 45, &[]);
    assert_eq!(restored["journey"]["stats"], cleared["journey"]["stats"]);
    for name in ["skeleton29", "skeleton28", "skeleton27"] {
        assert!(restored["kept"]["deadcity"]["gone"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == name));
    }
    assert_eq!(
        fs::read(play.game.join("Options.cs")).unwrap(),
        play.options
    );
    play.slots.join("slot-3.json")
}

#[test]
#[ignore = "requires GOG assets and graphics; optional earned KQ8_NORTH_JUNCTION_SLOT"]
fn northern_drops_equip_mace_and_heal_before_the_cell_gate() {
    earn_north_supplies();
}

fn earn_north_supplies() -> PathBuf {
    let play = Play::new("earned-north-road-supplies");
    let source = earned_slot("KQ8_NORTH_JUNCTION_SLOT").unwrap_or_else(earn_north_junction);
    let start = prepare(&play, &source);
    assert_eq!(start["label"], "NorthJunctionReload");
    let drops: Vec<_> = start["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|item| {
            let pos = &item["place"]["World"]["position"];
            matches!(
                item["kind"].as_str(),
                Some("INVITEM_Mace" | "INVITEM_Mushroom")
            ) && pos[0]
                .as_f64()
                .is_some_and(|x| (160000.0..165000.0).contains(&x))
                && pos[1]
                    .as_f64()
                    .is_some_and(|y| (122000.0..131000.0).contains(&y))
        })
        .collect();
    let mace = drops
        .iter()
        .find(|item| item["kind"] == "INVITEM_Mace")
        .unwrap();
    let mut herbs: Vec<_> = drops
        .iter()
        .filter(|item| item["kind"] == "INVITEM_Mushroom")
        .collect();
    assert_eq!(drops.len(), 4);
    assert_eq!(herbs.len(), 3);
    herbs.sort_by(|a, b| {
        let y = |v: &Value| v["place"]["World"]["position"][1].as_f64().unwrap();
        y(a).total_cmp(&y(b))
    });
    let mut points = Vec::new();
    for item in std::iter::once(mace).chain(herbs.into_iter()) {
        let p = &item["place"]["World"]["position"];
        points.push(json!({"name":format!("Take {}",item["name"]),"aim":item["name"],
            "xy":[p[0].as_f64().unwrap()+360.0,p[1].as_f64().unwrap()-250.0],"radius":400,"run":true}));
    }
    for y in [132000, 134000, 136000] {
        points.push(
            json!({"name":format!("Use a Mushroom at {y}"),"xy":[162250,y],
            "radius":350,"run":true,"inventory_slot":1}),
        );
    }
    points.push(json!({"name":"North road before the cell gates","xy":[162000,140750],"radius":300,"run":true}));
    let path = play.root.join("supplies.json");
    fs::write(
        &path,
        serde_json::to_vec(&json!({"start":3,"landmarks":points})).unwrap(),
    )
    .unwrap();
    let draw = draw_key(210);
    let (supplied, viewer) = leg(
        &play,
        1,
        "NorthRoadSupplies",
        300,
        // The northern archers may have left the ranged slot selected.
        // Draw, then choose the newly collected mace on the inventory bar.
        &["--key", &draw, "--key", "left:IDCTL_INVBAR_SHORT,245",
          "--walk-route", path.to_str().unwrap()],
    );
    for item in &drops {
        let name = item["name"].as_str().unwrap();
        assert!(viewer.lines().any(|l| l
            .contains(&format!("test --aim {name} (camera through gameplay pixel"))
            && l.contains(&format!("hits {name} first"))));
    }
    assert_eq!(
        log(&play, "NorthRoadSupplies", "items.log")
            .matches("INVITEM_Mushroom, slot used")
            .count(),
        3
    );
    let (restored, _) = leg(&play, 2, "NorthSuppliesReload", 45, &[]);
    let mut expected = start["journey"]["stats"].clone();
    expected["stats"][0] = json!(expected["stats"][0].as_i64().unwrap() + 15);
    expected["stats"][1] = json!(expected["stats"][1].as_i64().unwrap() + 3);
    for save in [&supplied, &restored] {
        assert_eq!(save["journey"]["stats"], expected);
        assert!(carries_one(save, "INVITEM_Mace"));
        assert!(!carries_one(save, "INVITEM_Mushroom"));
        assert_eq!(save["weapon_state"]["ready_item"], "INVITEM_Mace");
        assert_eq!(
            save["kept"]["deadcity"]["interactions"]["doors"]["cell04"]["state"],
            "Closed"
        );
        assert!(save["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["kind"] == "INVITEM_BroadSword"
                && item["place"]["World"]["position"] == mace["place"]["World"]["position"]));
        assert!((161600.0..162800.0).contains(&save["position"][0].as_f64().unwrap()));
        assert!((140000.0..143000.0).contains(&save["position"][1].as_f64().unwrap()));
    }
    assert_eq!(
        fs::read(play.game.join("Options.cs")).unwrap(),
        play.options
    );
    play.slots.join("slot-3.json")
}

#[test]
#[ignore = "requires GOG assets and graphics; optional earned KQ8_NORTH_SUPPLIES_SLOT"]
fn outer_mace_guard_retreats_after_running_and_reloads() {
    earn_outer_guard();
}

fn earn_outer_guard() -> PathBuf {
    let play = Play::new("earned-outer-mace-guard");
    let source = earned_slot("KQ8_NORTH_SUPPLIES_SLOT").unwrap_or_else(earn_north_supplies);
    let start = prepare(&play, &source);
    assert_eq!(start["label"], "NorthSuppliesReload");
    assert!(carries_one(&start, "INVITEM_Mace"));
    let path = play.root.join("patrol.json");
    let route = json!({"start":3,"landmarks":[
        {"name":"East side of the cells","xy":[162250,149500],"radius":250,"run":true},
        {"name":"North side of the cells","xy":[159750,152000],"radius":250,"run":true},
        {"name":"Counterattack the outer mace guard","xy":[158600,152100],"radius":500,"run":false,
            "fight":"skeleton56","retreat":true}
    ]});
    fs::write(&path, serde_json::to_vec(&route).unwrap()).unwrap();
    let (won, _) = leg(
        &play,
        1,
        "OuterMaceGuard",
        760,
        &["--walk-route", path.to_str().unwrap()],
    );
    let combat = log(&play, "OuterMaceGuard", "fight.log");
    assert!(combat.contains("skeleton56 missing Connor, too far away"));
    assert!(combat.contains("skeleton56: hit by Connor"));
    assert_eq!(
        combat
            .matches("skeleton56: its death ended (rule 32)")
            .count(),
        1
    );
    assert_eq!(
        won["journey"]["stats"]["level"],
        start["journey"]["stats"]["level"]
    );
    assert_eq!(
        won["journey"]["stats"]["stats"][4].as_i64().unwrap(),
        start["journey"]["stats"]["stats"][4].as_i64().unwrap() + 450
    );
    let (restored, _) = leg(&play, 2, "OuterGuardReload", 45, &[]);
    assert_eq!(restored["journey"]["stats"], won["journey"]["stats"]);
    assert!(restored["kept"]["deadcity"]["gone"]
        .as_array()
        .unwrap()
        .iter()
        .any(|v| v == "skeleton56"));
    assert!(carries_one(&restored, "INVITEM_Mace"));
    assert_eq!(
        restored["kept"]["deadcity"]["interactions"]["doors"]["cell04"]["state"],
        "Closed"
    );
    assert_eq!(
        fs::read(play.game.join("Options.cs")).unwrap(),
        play.options
    );
    play.slots.join("slot-3.json")
}

#[test]
#[ignore = "requires GOG assets and graphics; optional earned KQ8_OUTER_GUARD_SLOT"]
fn first_hall_supplies_heal_the_return_to_the_outer_corridor() {
    earn_corridor_supplies();
}

fn earn_corridor_supplies() -> PathBuf {
    let play = Play::new("earned-corridor-supplies");
    let source = earned_slot("KQ8_OUTER_GUARD_SLOT").unwrap_or_else(earn_outer_guard);
    let start = prepare(&play, &source);
    assert_eq!(start["label"], "OuterGuardReload");
    let mut herbs: Vec<_> = start["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|item| {
            item["kind"] == "INVITEM_Mushroom"
                && item["place"]["World"]["position"][1]
                    .as_f64()
                    .is_some_and(|y| y < 80000.0)
        })
        .collect();
    assert_eq!(herbs.len(), 4);
    herbs.sort_by(|a, b| {
        a["place"]["World"]["position"][0]
            .as_f64()
            .unwrap()
            .total_cmp(&b["place"]["World"]["position"][0].as_f64().unwrap())
    });
    let mut points: Vec<Value> = [
        [159750, 152000],
        [162250, 149500],
        [161885, 144000],
        [161885, 140750],
        [162250, 129750],
        [162250, 116000],
        [165750, 112250],
        [168750, 112250],
        [178000, 108000],
        [180000, 107250],
        [181750, 104750],
        [181750, 101500],
        [180500, 90000],
        [178750, 88250],
        [177500, 84000],
        [177500, 70250],
    ]
    .into_iter()
    .enumerate()
    .map(|(i, xy)| {
        let narrow = i == 2 || i == 3;
        json!({"name":format!("Return to the first hall {}",i+1),"xy":xy,
            "radius":if narrow {90} else {280},"run":!narrow})
    })
    .collect();
    for herb in &herbs {
        let p = &herb["place"]["World"]["position"];
        points.push(
            json!({"name":format!("Take first hall Mushroom {}",herb["name"]),
            "xy":[p[0].as_f64().unwrap()+360.0,p[1].as_f64().unwrap()-250.0],
            "radius":300,"run":true,"aim":herb["name"]}),
        );
    }
    let pickup_path = play.root.join("hall-supplies.json");
    fs::write(
        &pickup_path,
        serde_json::to_vec(&json!({"start":3,"landmarks":points})).unwrap(),
    )
    .unwrap();
    let (picked, viewer) = leg(
        &play,
        1,
        "HallHerbs",
        1120,
        &["--walk-route", pickup_path.to_str().unwrap()],
    );
    assert_eq!(picked["journey"]["stats"], start["journey"]["stats"]);
    assert!(picked["journey"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .any(|item| item["kind"] == "INVITEM_Mushroom"
            && item["quantity"] == 4
            && item["place"]["Carried"] == "Connor"));
    for herb in &herbs {
        let name = herb["name"].as_str().unwrap();
        assert!(viewer.lines().any(|line| line
            .contains(&format!("test --aim {name} (camera through gameplay pixel"))
            && line.contains(&format!("hits {name} first"))));
    }
    let points: Vec<Value> = [
        [177500, 70250],
        [177500, 84000],
        [178750, 88250],
        [180500, 90000],
        [181750, 101500],
        [181750, 104750],
        [180000, 107250],
        [178000, 108000],
        [168750, 112250],
        [165750, 112250],
        [162250, 116000],
        [162250, 129750],
        [161885, 140750],
        [161885, 144000],
        [162250, 149500],
        [159750, 152000],
    ]
    .into_iter()
    .enumerate()
    .map(|(i, xy)| {
        let narrow = i == 12 || i == 13;
        let mut point = json!({"name":format!("Return with supplies {}",i+1),"xy":xy,
            "radius":if narrow {90} else {280},"run":!narrow});
        // Space out the last use past the tight turn into the long hall.
        // The turn at waypoint four can miss the inventory key in fast replay.
        if matches!(i, 0..=2 | 4) {
            point["inventory_slot"] = json!(1);
        }
        point
    })
    .collect();
    let return_path = play.root.join("supplied-return.json");
    fs::write(
        &return_path,
        serde_json::to_vec(&json!({"start":3,"landmarks":points})).unwrap(),
    )
    .unwrap();
    let (healed, viewer) = leg(
        &play,
        2,
        "RestockedCorridor",
        1040,
        &["--walk-route", return_path.to_str().unwrap()],
    );
    assert!(viewer.contains("walk-route at Return with supplies 16"));
    assert_eq!(
        log(&play, "RestockedCorridor", "items.log")
            .matches("INVITEM_Mushroom, slot used")
            .count(),
        4
    );
    let (restored, _) = leg(&play, 3, "CorridorSuppliesReload", 45, &[]);
    let mut expected = start["journey"]["stats"].clone();
    expected["stats"][0] = json!(expected["stats"][0].as_i64().unwrap() + 20);
    for saved in [&healed, &restored] {
        assert_eq!(saved["journey"]["stats"], expected);
        assert!(
            !saved["journey"]["items"]
                .as_array()
                .unwrap()
                .iter()
                .any(|item| item["kind"] == "INVITEM_Mushroom"
                    && item["place"]["Carried"] == "Connor")
        );
        assert!(carries_one(saved, "INVITEM_Mace"));
        assert!(carries_one(saved, "INVITEM_SmCrossbow"));
        assert!((159000.0..160500.0).contains(&saved["position"][0].as_f64().unwrap()));
        assert!((151500.0..152500.0).contains(&saved["position"][1].as_f64().unwrap()));
        assert_eq!(
            saved["kept"]["deadcity"]["interactions"]["doors"]["cell04"]["state"],
            "Closed"
        );
        for herb in &herbs {
            assert!(!saved["items"]
                .as_array()
                .unwrap()
                .iter()
                .any(|item| item["name"] == herb["name"] && item["place"].get("World").is_some()));
        }
    }
    assert_eq!(
        fs::read(play.game.join("Options.cs")).unwrap(),
        play.options
    );
    play.slots.join("slot-4.json")
}

#[test]
#[ignore = "requires GOG assets and graphics; optional earned KQ8_CORRIDOR_SUPPLIES_SLOT"]
fn supplied_western_patrol_victory_and_award_reload() {
    earn_western_patrol();
}

fn earn_western_patrol() -> PathBuf {
    let play = Play::new("earned-western-patrol");
    let source = earned_slot("KQ8_CORRIDOR_SUPPLIES_SLOT").unwrap_or_else(earn_corridor_supplies);
    let start = prepare(&play, &source);
    assert_eq!(start["label"], "CorridorSuppliesReload");
    assert!(carries_one(&start, "INVITEM_Mace"));
    assert!(carries_one(&start, "INVITEM_SmCrossbow"));
    let path = play.root.join("western-patrol.json");
    let route = json!({"start":3,"landmarks":[
        {"name":"Follow the northern corridor 1","xy":[146000,152000],"radius":300,"run":true},
        {"name":"Follow the northern corridor 2","xy":[132250,152000],"radius":300,"run":true},
        {"name":"Follow the northern corridor 3","xy":[118500,153250],"radius":300,"run":true},
        {"name":"Fight the western swordsman","xy":[102700,153250],"radius":250,"run":true,
            "fight":"skeleton55","ranged":true,"aim_when_ready":true}
    ]});
    fs::write(&path, serde_json::to_vec(&route).unwrap()).unwrap();
    // Reload during the encounter. The patrol has approached from the
    // west, so switch back to the mace through the normal inventory bar.
    let (contact, approach) = leg(
        &play,
        1,
        "WesternContact",
        // End the approach after the opening shots. Swapping the
        // inventory slots takes both the away and draw animations.
        408,
        &["--walk-route", path.to_str().unwrap()],
    );
    let guard = contact["kept"]["deadcity"]["characters"].as_array().unwrap()
        .iter().find(|c| c["name"] == "skeleton55").unwrap();
    let health = guard["character"]["fight"]["stats"][0].as_i64().unwrap();
    assert!((1..250).contains(&health));
    assert_eq!(contact["journey"]["stats"]["stats"][4], start["journey"]["stats"]["stats"][4]);
    assert!(log(&play, "WesternContact", "fight.log").contains("skeleton55: hit by Connor, Projectile"));
    assert!(approach.lines().any(|line| line
        .contains("test --aim skeleton55 (camera through gameplay pixel")
        && line.contains("the aim pick meets character skeleton55")));
    let close = play.root.join("western-close.json");
    let pos = &contact["position"];
    let route = json!({"start":3,"landmarks":[
        {"name":"Counter the western swordsman","xy":[pos[0],pos[1]],"radius":500,
            "fight":"skeleton55","retreat":true,"run":false}
    ]});
    fs::write(&close, serde_json::to_vec(&route).unwrap()).unwrap();
    let (won, viewer) = leg(
        &play,
        2,
        "WesternPatrol",
        530,
        &["--walk-route", close.to_str().unwrap()],
    );
    assert!(viewer.contains("walk-route at Counter the western swordsman"));
    let combat = log(&play, "WesternPatrol", "fight.log");
    let first_hit = combat.lines().find(|l| l.contains("skeleton55: hit by Connor,")).unwrap();
    assert!(first_hit.contains(&format!("health {health} ->")), "{first_hit}");
    assert!(combat.contains("skeleton55: hit by Connor, Normal"));
    assert!(combat.contains("conmace.anm/attack"));
    assert_eq!(
        combat
            .matches("skeleton55: its death ended (rule 32)")
            .count(),
        1
    );
    let mut expected = start["journey"]["stats"].clone();
    // The damage rolls vary. Every other stat and the exact award must match.
    expected["stats"][0] = won["journey"]["stats"]["stats"][0].clone();
    expected["stats"][4] = json!(expected["stats"][4].as_i64().unwrap() + 500);
    assert_eq!(won["journey"]["stats"], expected);
    let (restored, _) = leg(&play, 3, "WesternPatrolReload", 45, &[]);
    assert_eq!(restored["journey"]["stats"], expected);
    assert!(!log(&play, "WesternPatrolReload", "fight.log")
        .contains("skeleton55: its death ended (rule 32)"));
    for saved in [&won, &restored] {
        let gone = saved["kept"]["deadcity"]["gone"].as_array().unwrap();
        assert!(gone.iter().any(|name| name == "skeleton55"));
        assert!(!gone.iter().any(|name| name == "weeper15"));
        assert!(carries_one(saved, "INVITEM_Mace"));
        assert!(carries_one(saved, "INVITEM_SmCrossbow"));
        assert_eq!(
            saved["kept"]["deadcity"]["interactions"]["doors"]["cell04"]["state"],
            "Closed"
        );
    }
    assert_eq!(
        fs::read(play.game.join("Options.cs")).unwrap(),
        play.options
    );
    play.slots.join("slot-4.json")
}

#[test]
#[ignore = "requires GOG assets, graphics and a genuine KQ8_WESTERN_PATROL_SLOT victory"]
fn saved_western_patrol_victory_reloads_without_another_award() {
    let play = Play::new("western-patrol-victory-reload");
    let source = earned_slot("KQ8_WESTERN_PATROL_SLOT")
        .expect("set KQ8_WESTERN_PATROL_SLOT to an earned WesternPatrol save");
    let won = prepare(&play, &source);
    assert_eq!(won["label"], "WesternPatrol");
    assert_eq!(won["world"], "DeadCity");
    assert_eq!(won["journey"]["god_mode"], false);
    assert_eq!(won["journey"]["ai_off"], false);
    assert!(won["kept"]["deadcity"]["gone"]
        .as_array()
        .unwrap()
        .iter()
        .any(|name| name == "skeleton55"));
    let (restored, _) = leg(&play, 1, "WesternPatrolReload", 45, &[]);
    assert_eq!(restored["journey"]["stats"], won["journey"]["stats"]);
    assert_eq!(restored["journey"]["items"], won["journey"]["items"]);
    assert!(restored["kept"]["deadcity"]["gone"]
        .as_array()
        .unwrap()
        .iter()
        .any(|name| name == "skeleton55"));
    assert!(carries_one(&restored, "INVITEM_Mace"));
    assert!(carries_one(&restored, "INVITEM_SmCrossbow"));
    assert!(!log(&play, "WesternPatrolReload", "fight.log")
        .contains("skeleton55: its death ended (rule 32)"));
    assert_eq!(
        fs::read(play.game.join("Options.cs")).unwrap(),
        play.options
    );
}

#[test]
#[ignore = "requires GOG assets, graphics and a genuine KQ8_WESTERN_PATROL_RELOAD_SLOT"]
fn earned_crossbow_defeats_the_river_weeper_and_restores_its_award() {
    let play = Play::new("earned-river-weeper");
    let source = earned_slot("KQ8_WESTERN_PATROL_RELOAD_SLOT")
        .expect("set KQ8_WESTERN_PATROL_RELOAD_SLOT to an earned WesternPatrolReload save");
    let start = prepare(&play, &source);
    assert_eq!(start["label"], "WesternPatrolReload");
    assert_eq!(start["world"], "DeadCity");
    assert_eq!(start["journey"]["stats"]["level"], 9);
    assert_eq!(start["journey"]["stats"]["stats"][4], 2317);
    assert!(carries_one(&start, "INVITEM_Mace"));
    assert!(carries_one(&start, "INVITEM_SmCrossbow"));
    let path = play.root.join("river-weeper.json");
    let route = json!({"start":25,"landmarks":[
        {"name":"Follow the cleared river approach 1","xy":[92000,153250],"radius":230,"run":true},
        {"name":"Follow the cleared river approach 2","xy":[88500,157000],"radius":230,"run":true},
        {"name":"Follow the cleared river approach 3","xy":[88250,158000],"radius":230,"run":true},
        {"name":"Follow the cleared river approach 4","xy":[82000,158750],"radius":230,"run":true},
        {"name":"Use the earned Small Crossbow against the river Weeper","xy":[74250,158750],
            "radius":180,"run":true,"fight":"weeper15","ranged":true}
    ]});
    fs::write(&path, serde_json::to_vec(&route).unwrap()).unwrap();
    let (won, viewer) = leg(
        &play,
        1,
        "RiverWeeper",
        900,
        &[
            "--walk-route",
            path.to_str().unwrap(),
            "--key",
            "physical:F2,3",
        ],
    );
    assert!(viewer.contains("walk-route selects the ranged weapon slot for weeper15"));
    assert!(viewer.lines().any(|line| line
        .contains("test --aim weeper15 (camera through gameplay pixel")
        && line.contains("the aim pick meets character weeper15")));
    assert!(viewer.contains("walk-route at Use the earned Small Crossbow against the river Weeper"));
    let combat = log(&play, "RiverWeeper", "fight.log");
    assert!(combat.contains("weeper15: hit by Connor, Projectile"));
    assert_eq!(
        combat
            .matches("weeper15: its death ended (rule 32)")
            .count(),
        1
    );
    assert!(!combat.contains("test --swing weeper15"));
    let (restored, _) = leg(&play, 2, "RiverWeeperReload", 45, &[]);
    for saved in [&won, &restored] {
        assert_eq!(saved["journey"]["stats"]["level"], 10);
        assert_eq!(
            saved["journey"]["stats"]["stats"],
            json!([100, 75, 23, 9, 332])
        );
        assert!(saved["kept"]["deadcity"]["gone"]
            .as_array()
            .unwrap()
            .iter()
            .any(|name| name == "weeper15"));
        assert!(carries_one(saved, "INVITEM_Mace"));
        assert!(carries_one(saved, "INVITEM_SmCrossbow"));
        assert_eq!(saved["view_flags"]["active"], true);
    }
    assert!(!log(&play, "RiverWeeperReload", "fight.log")
        .contains("weeper15: its death ended (rule 32)"));
    assert_eq!(
        fs::read(play.game.join("Options.cs")).unwrap(),
        play.options
    );
}

#[test]
#[ignore = "requires GOG assets, graphics and a genuine KQ8_RIVER_WEEPER_SLOT"]
fn earned_mace_clears_the_boathouse_guard_and_reloads() {
    let play = Play::new("earned-boathouse-guard");
    let source = earned_slot("KQ8_RIVER_WEEPER_SLOT")
        .expect("set KQ8_RIVER_WEEPER_SLOT to an earned RiverWeeperReload save");
    let start = prepare(&play, &source);
    assert_eq!(start["label"], "RiverWeeperReload");
    assert_eq!(start["world"], "DeadCity");
    assert_eq!(start["journey"]["stats"]["level"], 10);
    assert_eq!(
        start["journey"]["stats"]["stats"],
        json!([100, 75, 23, 9, 332])
    );
    assert_eq!(start["view_flags"]["active"], true);
    assert!(carries_one(&start, "INVITEM_Mace"));
    assert!(carries_one(&start, "INVITEM_SmCrossbow"));
    let path = play.root.join("boathouse-guard.json");
    let mut points: Vec<Value> = [
        [72250, 158750],
        [68500, 155000],
        [67750, 153250],
        [63500, 153250],
        [63250, 153500],
        [61750, 167250],
    ]
    .into_iter()
    .enumerate()
    .map(|(i, xy)| {
        json!({"name":format!("Follow the cleared road to the boathouse {}",i+1),
            "xy":xy,"radius":230,"run":true})
    })
    .collect();
    points.push(json!({"name":"Fight the boathouse guard on his road",
        "xy":[59600,168500],"radius":300,"run":true,
        "fight":"skeleton38","big_swing":true}));
    fs::write(
        &path,
        serde_json::to_vec(&json!({"start":35,"landmarks":points})).unwrap(),
    )
    .unwrap();
    let (won, viewer) = leg(
        &play,
        1,
        "BoathouseGuard",
        850,
        &[
            "--walk-route",
            path.to_str().unwrap(),
            "--key",
            "physical:F2,3",
            "--key",
            "left:IDCTL_INVBAR_SHORT,8",
        ],
    );
    assert!(viewer.contains("walk-route at Fight the boathouse guard on his road"));
    let combat = log(&play, "BoathouseGuard", "fight.log");
    assert!(combat.contains("skeleton38: hit by Connor"));
    assert!(combat.contains("conmace.anm/attack2"));
    assert_eq!(
        combat
            .matches("skeleton38: its death ended (rule 32)")
            .count(),
        1
    );
    let mut expected = start["journey"]["stats"].clone();
    expected["stats"][0] = won["journey"]["stats"]["stats"][0].clone();
    expected["stats"][4] = json!(632);
    let (restored, _) = leg(&play, 2, "BoathouseGuardReload", 45, &[]);
    for saved in [&won, &restored] {
        assert_eq!(saved["journey"]["stats"], expected);
        for name in ["skeleton55", "weeper15", "skeleton38"] {
            assert!(saved["kept"]["deadcity"]["gone"]
                .as_array()
                .unwrap()
                .iter()
                .any(|value| value == name));
        }
        assert!(carries_one(saved, "INVITEM_Mace"));
        assert!(carries_one(saved, "INVITEM_SmCrossbow"));
        assert_eq!(saved["view_flags"]["active"], false);
    }
    assert!(!log(&play, "BoathouseGuardReload", "fight.log")
        .contains("skeleton38: its death ended (rule 32)"));
    assert_eq!(
        fs::read(play.game.join("Options.cs")).unwrap(),
        play.options
    );
}

#[test]
#[ignore = "requires GOG assets, graphics and a genuine KQ8_BOATHOUSE_GUARD_SLOT"]
fn four_ferryman_topics_earn_knowledge_and_reload() {
    let play = Play::new("earned-ferryman-topics");
    let source = earned_slot("KQ8_BOATHOUSE_GUARD_SLOT")
        .expect("set KQ8_BOATHOUSE_GUARD_SLOT to an earned BoathouseGuardReload save");
    let start = prepare(&play, &source);
    assert_eq!(start["label"], "BoathouseGuardReload");
    assert_eq!(start["world"], "DeadCity");
    assert_eq!(start["journey"]["stats"]["level"], 10);
    assert_eq!(start["journey"]["stats"]["stats"][4], 632);
    assert!(region_flag(&start, "DeadCity::Reaper::metConnor", "0"));
    assert!(!carries_one(&start, "INVITEM_Feather"));
    let mut previous = start.clone();
    for topic in 1..=4 {
        let label = format!("FerrymanTopic{topic}");
        let path = play.root.join(format!("ferryman-topic-{topic}.json"));
        let mut points: Vec<Value> = Vec::new();
        if topic == 1 {
            for xy in [
                [57000, 172000],
                [57000, 179500],
                [55750, 182250],
                [55900, 185500],
            ] {
                points.push(
                    json!({"name":format!("Enter the cleared boathouse {}",points.len()+1),
                    "xy":xy,"radius":180,"run":true}),
                );
            }
            points.push(json!({"name":"Meet the Ferryman","xy":[57000,192460],
                "radius":180,"run":false,"aim":"Ferryman"}));
        } else {
            let at = &previous["position"];
            points.push(json!({"name":format!("Ask Ferryman topic {topic}"),
                "xy":[at[0],at[1]],"radius":250,"aim":"Ferryman"}));
        }
        fs::write(
            &path,
            serde_json::to_vec(&json!({"start":3,"landmarks":points})).unwrap(),
        )
        .unwrap();
        let (saved, viewer) = leg(
            &play,
            topic,
            &label,
            if topic == 1 { 1200 } else { 1000 },
            &["--walk-route", path.to_str().unwrap()],
        );
        assert!(
            viewer.lines().any(|line| line
                .contains("test --aim Ferryman (camera through gameplay pixel")
                && line.contains("hits Ferryman first")),
            "{label}: no visible Ferryman click"
        );
        assert!(
            region_flag(&saved, "DeadCity::Reaper::metConnor", &topic.to_string()),
            "{label}: the original final TalkComplete did not advance the topic"
        );
        let conversation = log(&play, &label, "conversation.log");
        assert!(conversation.contains("the conversation with Ferryman ends"));
        assert!(!conversation.contains("walked out of the stay area"));
        let doors = log(&play, &label, "doors.log");
        let last = if topic < 3 { 7 } else { 5 };
        assert_eq!(
            doors
                .matches(&format!(
                    "Ferryman: TalkComplete 2000 29 14 {} {last} (line #",
                    40 + topic
                ))
                .count(),
            1
        );
        assert_eq!(
            doors
                .matches("KQStatsChangeRequestEvent 0 0 0 0 2000 to Connor")
                .count(),
            usize::from(topic == 1)
        );
        assert_eq!(
            doors
                .matches("KQStatsChangeRequestEvent 0 0 0 0 3000 to Connor")
                .count(),
            usize::from(topic == 4)
        );
        assert!(region_flag(&saved, "DeadCity::Reaper::Experience", "true"));
        if topic < 4 {
            let mut expected = start["journey"]["stats"].clone();
            expected["stats"][4] = json!(2632);
            assert_eq!(saved["journey"]["stats"], expected);
        } else {
            assert_eq!(saved["journey"]["stats"]["level"], 11);
            assert_eq!(saved["journey"]["stats"]["stats"][0], 110);
            assert_eq!(saved["journey"]["stats"]["stats"][4], 512);
        }
        assert_eq!(
            saved["journey"]["flags"]["KnowAboutFeather"] == true,
            topic >= 3
        );
        if topic == 3 {
            assert!(
                log(&play, &label, "items.log").contains("invClick Feather: right-click message")
            );
            assert!(!doors.contains("invClick: no item type"));
        }
        assert_eq!(saved["journey"]["items"], start["journey"]["items"]);
        assert!(!carries_one(&saved, "INVITEM_Feather"));
        previous = saved;
    }
    let (restored, _) = leg(&play, 5, "FerrymanKnowledgeReload", 45, &[]);
    assert_eq!(restored["journey"]["stats"], previous["journey"]["stats"]);
    assert_eq!(restored["journey"]["items"], previous["journey"]["items"]);
    assert_eq!(restored["journey"]["flags"]["KnowAboutFeather"], true);
    assert!(region_flag(&restored, "DeadCity::Reaper::metConnor", "4"));
    let reload = log(&play, "FerrymanKnowledgeReload", "doors.log");
    assert!(!reload.contains("KQStatsChangeRequestEvent 0 0 0 0 2000 to Connor"));
    assert!(!reload.contains("KQStatsChangeRequestEvent 0 0 0 0 3000 to Connor"));
    assert_eq!(
        fs::read(play.game.join("Options.cs")).unwrap(),
        play.options
    );
}

#[test]
#[ignore = "requires GOG assets, graphics and a genuine KQ8_FERRYMAN_KNOWLEDGE_SLOT"]
fn western_archers_and_rock_survive_reload() {
    let play = Play::new("earned-western-rock");
    let source = earned_slot("KQ8_FERRYMAN_KNOWLEDGE_SLOT")
        .expect("set KQ8_FERRYMAN_KNOWLEDGE_SLOT to an earned FerrymanKnowledgeReload save");
    let start = prepare(&play, &source);
    assert_eq!(start["label"], "FerrymanKnowledgeReload");
    assert_eq!(start["world"], "DeadCity");
    assert_eq!(start["journey"]["stats"]["level"], 11);
    assert_eq!(start["journey"]["stats"]["stats"][4], 512);
    assert!(region_flag(&start, "DeadCity::Reaper::metConnor", "4"));
    assert!(carries_one(&start, "INVITEM_Mace"));
    assert!(!carries_one(&start, "INVITEM_Rock"));
    let path = play.root.join("western-rock.json");
    let mut points: Vec<Value> = [
        [55900, 185500],
        [55750, 182250],
        [57000, 179500],
        [57000, 172000],
        [59623, 168567],
        [59750, 157750],
        [59250, 157250],
        [54000, 155500],
    ]
    .into_iter()
    .enumerate()
    .map(|(i, xy)| {
        json!({"name":format!("Leave the boathouse for the western road {}",i+1),
            "xy":xy,"radius":180,"run":true})
    })
    .collect();
    for (name, xy, radius) in [
        ("BowGuys16", [50250, 150250], 300),
        // These two marks are the actor centers. Stop outside their bodies
        // before beginning the ordinary attack input.
        ("BowGuys15", [47857, 150050], 900),
        ("BowGuys17", [48498, 149000], 900),
    ] {
        points.push(json!({"name":format!("Clear western archer {name}"),
            "xy":xy,"radius":radius,"run":true,"fight":name,"big_swing":true}));
    }
    for (i, xy) in [[50750, 147000], [50250, 146500], [50250, 133750]]
        .into_iter()
        .enumerate()
    {
        points.push(
            json!({"name":format!("Follow the western road to the rock {}",i+1),
            "xy":xy,"radius":220,"run":true}),
        );
    }
    points.push(
        json!({"name":"Pick up the western rock","xy":[56600,126200],
        "radius":150,"run":true,"aim":"NoName45"}),
    );
    fs::write(
        &path,
        serde_json::to_vec(&json!({"start":30,"landmarks":points})).unwrap(),
    )
    .unwrap();
    let (earned, viewer) = leg(
        &play,
        1,
        "WesternRock",
        2100,
        &[
            "--walk-route",
            path.to_str().unwrap(),
            "--key",
            "left:IDCTL_INVBAR_SHORT,8",
        ],
    );
    assert!(viewer.contains("walk-route at Pick up the western rock"));
    assert!(viewer.lines().any(|line| line
        .contains("test --aim NoName45 (camera through gameplay pixel")
        && line.contains("hits NoName45 first")));
    let fight = log(&play, "WesternRock", "fight.log").to_ascii_lowercase();
    for name in ["bowguys15", "bowguys16", "bowguys17"] {
        assert!(fight.contains(&format!("{name}: hit by Connor").to_ascii_lowercase()));
        assert_eq!(
            fight
                .matches(&format!("{name}: its death ended (rule 32)"))
                .count(),
            1
        );
    }
    assert!(log(&play, "WesternRock", "items.log").contains("INVITEM_Rock 0 -> 1"));
    let (restored, _) = leg(&play, 2, "WesternRockReload", 45, &[]);
    for saved in [&earned, &restored] {
        assert!(carries_one(saved, "INVITEM_Rock"));
        assert!(carries_one(saved, "INVITEM_Mace"));
        assert!(carries_one(saved, "INVITEM_SmCrossbow"));
        assert_eq!(saved["journey"]["stats"]["level"], 11);
        assert_eq!(saved["journey"]["stats"]["stats"][4], 1112);
        assert_eq!(saved["journey"]["flags"]["KnowAboutFeather"], true);
        assert!(!carries_one(saved, "INVITEM_Feather"));
        assert!(region_flag(saved, "DeadCity::Reaper::metConnor", "4"));
        for name in ["BowGuys15", "BowGuys16", "BowGuys17"] {
            assert!(saved["kept"]["deadcity"]["gone"]
                .as_array()
                .unwrap()
                .iter()
                .any(|v| v.as_str().is_some_and(|n| n.eq_ignore_ascii_case(name))));
        }
    }
    assert_eq!(earned["journey"]["stats"], restored["journey"]["stats"]);
    assert_eq!(earned["journey"]["items"], restored["journey"]["items"]);
    assert!(!log(&play, "WesternRockReload", "fight.log").contains("its death ended (rule 32)"));
    assert_eq!(
        fs::read(play.game.join("Options.cs")).unwrap(),
        play.options
    );
}

fn assert_physical_push(motion: &str, id: u8) {
    let contact = format!("push touch block{id} (physical,");
    assert!(motion.lines().any(|line| line.contains(&contact) && line.contains(" -> Push;")),
        "no accepted physical push on block{id}");
    assert!(motion.contains(&format!("pushed block{id} by ")), "block{id} did not move");
}

#[test]
#[ignore = "requires GOG assets, graphics and a genuine KQ8_WESTERN_ROCK_SLOT"]
fn first_sylph_block_lights_its_tower_and_reloads() {
    let play = Play::new("earned-sylph-first-block");
    let source = earned_slot("KQ8_WESTERN_ROCK_SLOT")
        .expect("set KQ8_WESTERN_ROCK_SLOT to an earned WesternRockReload save");
    let start = prepare(&play, &source);
    assert_eq!(start["label"], "WesternRockReload");
    assert_eq!(start["world"], "DeadCity");
    assert!(region_flag(&start, "DeadCity::Sylph::B15", "down"));
    assert_eq!(start["weapon_state"]["set_mode"], "None");
    let path = play.root.join("block15.json");
    fs::write(&path, serde_json::to_vec(&json!({"start":3,"landmarks":[
        {"name":"Stand north of the western block","xy":[55657,125300],"radius":120,"run":false},
        {"name":"Push block15 off its plate","xy":[55657,121500],"radius":150,"run":false,
            "until_var":{"name":"DeadCity::Sylph::B15","value":"up"}},
        {"name":"Leave the first raised plate clear","xy":[56800,121500],"radius":160,"run":false}
    ]})).unwrap()).unwrap();
    let (earned, viewer) = leg(
        &play,
        1,
        "FirstSylphBlock",
        550,
        &["--walk-route", path.to_str().unwrap()],
    );
    assert!(viewer.contains("walk-route at Push block15 off its plate"));
    assert!(viewer.contains("walk-route at Leave the first raised plate clear"));
    let motion = log(&play, "FirstSylphBlock", "connor.log");
    assert_physical_push(&motion, 15);
    let doors = log(&play, "FirstSylphBlock", "doors.log");
    assert_eq!(
        doors.matches("KQAnimPlayEvent up to object trip15").count(),
        1
    );
    let (restored, _) = leg(&play, 2, "FirstSylphBlockReload", 45, &[]);
    for saved in [&earned, &restored] {
        assert!(region_flag(saved, "DeadCity::Sylph::B15", "up"));
        for name in ["B12", "B13", "B14"] {
            assert!(region_flag(
                saved,
                &format!("DeadCity::Sylph::{name}"),
                "down"
            ));
        }
        assert!(region_flag(saved, "DeadCity::Sylph::isIn", "false"));
        assert!(region_flag(saved, "DeadCity::Sylph::FirstTime", "false"));
        let position = &saved["kept"]["deadcity"]["prop_placements"]["block15"]["position"];
        assert!(position[1].as_f64().unwrap() < 122900.0);
        assert_eq!(position[2], 950.0);
        let trap = saved["traps"]["states"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["name"] == "trptrp15")
            .unwrap();
        assert!(trap["inside"].as_array().unwrap().is_empty());
        assert!(saved["kept"]["deadcity"]["object_copies"]
            .as_array()
            .unwrap()
            .iter()
            .any(|object| object["name"] == "flame.port501"));
        assert_eq!(saved["journey"]["stats"], start["journey"]["stats"]);
        assert_eq!(saved["journey"]["items"], start["journey"]["items"]);
    }
    assert_eq!(
        earned["kept"]["deadcity"]["prop_placements"],
        restored["kept"]["deadcity"]["prop_placements"]
    );
    assert_eq!(
        fs::read(play.game.join("Options.cs")).unwrap(),
        play.options
    );
}

#[test]
#[ignore = "requires GOG assets, graphics and a genuine KQ8_FIRST_SYLPH_BLOCK_SLOT"]
fn all_four_sylph_plates_summon_her_once_and_reload() {
    let play = Play::new("earned-sylph-summoned");
    let source = earned_slot("KQ8_FIRST_SYLPH_BLOCK_SLOT")
        .expect("set KQ8_FIRST_SYLPH_BLOCK_SLOT to an earned FirstSylphBlockReload save");
    let start = prepare(&play, &source);
    assert_eq!(start["label"], "FirstSylphBlockReload");
    assert!(region_flag(&start, "DeadCity::Sylph::B15", "up"));
    assert!(region_flag(&start, "DeadCity::Sylph::FirstTime", "false"));
    let path = play.root.join("remaining-blocks.json");
    let mut points = Vec::<Value>::new();
    for (id, approach, end, clear) in [
        (
            14,
            vec![
                [70500, 121500],
                [78750, 123000],
                [82500, 125000],
                [83657, 125300],
            ],
            [83657, 121500],
            // Leave sideways once the plate is up; otherwise the next
            // northbound leg keeps pushing the block along the road.
            [85500, 123000],
        ),
        (
            13,
            vec![
                [86250, 112500],
                [86250, 98750],
                [86250, 85000],
                [83657, 79300],
            ],
            [83657, 75500],
            [85500, 77000],
        ),
        (
            12,
            vec![
                // Keep the crossing clear of the Y80540 torches. The
                // input driver accepts 0.13 rad of heading error, so a
                // long segment grazing those colliders is not a safe
                // route even when its ideal center line is walkable.
                [85500, 82500],
                [77500, 82500],
                [73500, 82500],
                [69500, 82500],
                [65500, 82500],
                [58250, 80500],
                [55657, 79300],
            ],
            [55657, 75500],
            [57500, 77000],
        ),
    ] {
        for (i, xy) in approach.iter().enumerate() {
            points.push(json!({"name":format!("Approach block{id} {}",i+1),"xy":xy,
                "radius":if i+1==approach.len(){120}else{220},"run":i+1<approach.len()}));
        }
        points.push(
            json!({"name":format!("Push block{id} clear"),"xy":end,"radius":150,"run":false,
            "until_var":{"name":format!("DeadCity::Sylph::B{id}"),"value":"up"}}),
        );
        points.push(
            json!({"name":format!("Leave plate {id} clear"),"xy":clear,"radius":160,"run":false}),
        );
    }
    fs::write(
        &path,
        serde_json::to_vec(&json!({"start":3,"landmarks":points})).unwrap(),
    )
    .unwrap();
    let (earned, viewer) = leg(
        &play,
        1,
        "SylphSummoned",
        1600,
        &["--walk-route", path.to_str().unwrap()],
    );
    let motion = log(&play, "SylphSummoned", "connor.log");
    for id in [14, 13, 12] {
        assert!(viewer.contains(&format!("walk-route at Leave plate {id} clear")));
        assert_physical_push(&motion, id);
    }
    let doors = log(&play, "SylphSummoned", "doors.log");
    assert_eq!(
        doors
            .matches("KQStatsChangeRequestEvent 0 0 0 0 2000 to Connor")
            .count(),
        1
    );
    let mut stats = start["journey"]["stats"].clone();
    stats["stats"][4] = json!(3112);
    let (restored, _) = leg(&play, 2, "SylphSummonedReload", 45, &[]);
    for saved in [&earned, &restored] {
        for id in [12, 13, 14, 15] {
            assert!(region_flag(saved, &format!("DeadCity::Sylph::B{id}"), "up"));
            let trap = saved["traps"]["states"]
                .as_array()
                .unwrap()
                .iter()
                .find(|t| t["name"] == format!("trptrp{id}"))
                .unwrap();
            assert!(trap["inside"].as_array().unwrap().is_empty());
            assert!(saved["kept"]["deadcity"]["prop_placements"][format!("block{id}")].is_object());
        }
        assert!(region_flag(saved, "DeadCity::Sylph::isIn", "true"));
        assert!(region_flag(saved, "DeadCity::Sylph::FirstTime", "true"));
        assert!(region_flag(saved, "DeadCity::Sylph::metConnor", "0"));
        let sylph = saved["kept"]["deadcity"]["characters"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["name"] == "Sylph")
            .unwrap();
        assert_eq!(
            sylph["character"]["ai"]["home"],
            json!([70662.0, 105677.0, 1584.0])
        );
        assert_eq!(saved["journey"]["stats"], stats);
        assert_eq!(saved["journey"]["items"], start["journey"]["items"]);
    }
    assert_eq!(
        earned["kept"]["deadcity"]["prop_placements"],
        restored["kept"]["deadcity"]["prop_placements"]
    );
    assert!(!log(&play, "SylphSummonedReload", "doors.log")
        .contains("KQStatsChangeRequestEvent 0 0 0 0 2000 to Connor"));
    assert_eq!(
        fs::read(play.game.join("Options.cs")).unwrap(),
        play.options
    );
}

#[test]
#[ignore = "requires GOG assets, graphics and a genuine KQ8_SYLPH_SUMMONED_SLOT"]
fn three_sylph_topics_award_experience_once_and_reload() {
    let play = Play::new("earned-sylph-topics");
    let source = earned_slot("KQ8_SYLPH_SUMMONED_SLOT")
        .expect("set KQ8_SYLPH_SUMMONED_SLOT to an earned SylphSummonedReload save");
    let start = prepare(&play, &source);
    assert_eq!(start["label"], "SylphSummonedReload");
    assert_eq!(start["world"], "DeadCity");
    assert!(region_flag(&start, "DeadCity::Sylph::metConnor", "0"));
    assert!(region_flag(&start, "DeadCity::Sylph::isIn", "true"));
    assert_eq!(start["journey"]["stats"]["level"], 11);
    assert_eq!(start["journey"]["stats"]["stats"][4], 3112);
    let mut previous = start.clone();
    for topic in 1..=3 {
        let label = format!("SylphTopic{topic}");
        let path = play.root.join(format!("sylph-topic-{topic}.json"));
        let mut points = Vec::<Value>::new();
        if topic == 1 {
            // Use the wide route around portsa2 and portsa5, then
            // enter SylphInfo's original conversation start area.
            for xy in [
                [58000, 83500],
                [57750, 90750],
                [57000, 98750],
                [57000, 104500],
                [57750, 113000],
                [59750, 115000],
                [62750, 115000],
                [66500, 111380],
            ] {
                points.push(json!({"name":format!("Approach Sylph {}",points.len()+1),
                    "xy":xy,"radius":180,"run":true}));
            }
            points.push(json!({"name":"Meet Sylph at the well","xy":[70000,108000],
                "radius":150,"run":false,"aim":"Sylph"}));
        } else {
            let at = &previous["position"];
            points.push(json!({"name":format!("Ask Sylph topic {topic}"),
                "xy":[at[0],at[1]],"radius":250,"aim":"Sylph"}));
        }
        fs::write(
            &path,
            serde_json::to_vec(&json!({"start":3,"landmarks":points})).unwrap(),
        )
        .unwrap();
        let (saved, viewer) = leg(
            &play,
            topic,
            &label,
            if topic == 1 { 1300 } else { 1000 },
            &["--walk-route", path.to_str().unwrap()],
        );
        assert!(viewer.lines().any(|line| line
            .contains("test --aim Sylph (camera through gameplay pixel")
            && line.contains("hits Sylph first")), "{label}: no visible Sylph click");
        assert!(region_flag(&saved, "DeadCity::Sylph::metConnor", &topic.to_string()),
            "{label}: the original final TalkComplete did not advance the topic");
        let conversation = log(&play, &label, "conversation.log");
        assert!(conversation.contains("the conversation with Sylph ends"));
        assert!(!conversation.contains("walked out of the stay area"));
        let doors = log(&play, &label, "doors.log");
        let last = [2, 5, 3][topic as usize - 1];
        assert_eq!(doors.matches(&format!(
            "Sylph: TalkComplete 2000 7 14 {} {last} (line #", 9 + topic
        )).count(), 1);
        assert_eq!(doors.matches("KQStatsChangeRequestEvent 0 0 0 0 3000 to Connor").count(),
            usize::from(topic == 2));
        assert!(!doors.contains("KQStatsChangeRequestEvent 0 0 0 0 2000 to Connor"));
        let mut expected = start["journey"]["stats"].clone();
        expected["stats"][4] = json!(if topic == 1 { 3112 } else { 6112 });
        assert_eq!(saved["journey"]["stats"], expected);
        assert_eq!(saved["journey"]["items"], start["journey"]["items"]);
        for id in [12, 13, 14, 15] {
            assert!(region_flag(&saved, &format!("DeadCity::Sylph::B{id}"), "up"));
        }
        assert!(region_flag(&saved, "DeadCity::Sylph::isIn", "true"));
        assert_eq!(saved["kept"]["deadcity"]["prop_placements"],
            start["kept"]["deadcity"]["prop_placements"]);
        previous = saved;
    }
    let (restored, _) = leg(&play, 4, "SylphKnowledgeReload", 45, &[]);
    assert!(region_flag(&restored, "DeadCity::Sylph::metConnor", "3"));
    assert!(region_flag(&restored, "DeadCity::Sylph::isIn", "true"));
    assert_eq!(restored["journey"]["stats"], previous["journey"]["stats"]);
    assert_eq!(restored["journey"]["items"], previous["journey"]["items"]);
    assert_eq!(restored["kept"]["deadcity"]["prop_placements"],
        start["kept"]["deadcity"]["prop_placements"]);
    for id in [12, 13, 14, 15] {
        assert!(region_flag(&restored, &format!("DeadCity::Sylph::B{id}"), "up"));
    }
    let reload = log(&play, "SylphKnowledgeReload", "doors.log");
    assert!(!reload.contains("KQStatsChangeRequestEvent 0 0 0 0 2000 to Connor"));
    assert!(!reload.contains("KQStatsChangeRequestEvent 0 0 0 0 3000 to Connor"));
    assert_eq!(fs::read(play.game.join("Options.cs")).unwrap(), play.options);
}

#[test]
#[ignore = "requires GOG assets, graphics and a genuine KQ8_SYLPH_KNOWLEDGE_SLOT"]
fn sylph_to_southern_passage_preserves_campaign_and_reloads() {
    let play = Play::new("earned-southern-passage");
    let source = earned_slot("KQ8_SYLPH_KNOWLEDGE_SLOT")
        .expect("set KQ8_SYLPH_KNOWLEDGE_SLOT to an earned SylphKnowledgeReload save");
    let start = prepare(&play, &source);
    assert_eq!(start["label"], "SylphKnowledgeReload");
    assert_eq!(start["world"], "DeadCity");
    let mut points = vec![json!({"name":"Leave Sylph's talking area",
        "xy":[70000,108000],"radius":140,"run":false})];
    let mut from = [70000_f32, 108000_f32];
    for (to, run) in [
        ([75250_f32, 107250_f32], false),
        ([80250., 103000.], true),
        ([90000., 93250.], true),
        ([91750., 82000.], false),
        ([95500., 80250.], false),
        ([96250., 80250.], false),
        ([98750., 77750.], false),
        ([100000., 71500.], false),
    ] {
        let steps = ((to[0] - from[0]).hypot(to[1] - from[1]) / 3000.).ceil() as u32;
        for i in 1..=steps {
            let t = i as f32 / steps as f32;
            let xy = [from[0] + t * (to[0] - from[0]), from[1] + t * (to[1] - from[1])];
            points.push(json!({"name":format!("Southern approach {}",points.len()),
                "xy":xy,"radius":140,"run":run}));
        }
        from = to;
    }
    points.push(json!({"name":"Southern passage reached","xy":from,"radius":300,"run":false}));
    let path = play.root.join("approach.json");
    fs::write(&path, serde_json::to_vec(&json!({"start":3,"landmarks":points})).unwrap()).unwrap();
    let (arrived, viewer) = leg(&play, 1, "SouthernPassage", 1800,
        &["--walk-route",path.to_str().unwrap()]);
    assert!(viewer.contains("walk-route at Southern passage reached"));
    let (restored, _) = leg(&play, 2, "SouthernPassageReload", 45, &[]);
    for saved in [&arrived, &restored] {
        assert!((saved["position"][0].as_f64().unwrap() - 100000.).abs() < 800.);
        assert!((saved["position"][1].as_f64().unwrap() - 71500.).abs() < 800.);
        assert_eq!(saved["journey"]["stats"], start["journey"]["stats"]);
        assert_eq!(saved["journey"]["items"], start["journey"]["items"]);
        assert!(region_flag(saved, "DeadCity::Sylph::metConnor", "3"));
        assert!(region_flag(saved, "DeadCity::Sylph::isIn", "true"));
        for id in [12,13,14,15] {
            assert!(region_flag(saved, &format!("DeadCity::Sylph::B{id}"), "up"));
        }
        assert_eq!(saved["kept"]["deadcity"]["prop_placements"],
            start["kept"]["deadcity"]["prop_placements"]);
    }
    assert_eq!(fs::read(play.game.join("Options.cs")).unwrap(), play.options);
}

#[test]
#[ignore = "requires GOG assets, graphics and a genuine KQ8_SOUTHERN_PASSAGE_SLOT"]
fn passage_weeper_with_earned_crossbow_survives_reload() {
    let play = Play::new("earned-passage-weeper");
    let source = earned_slot("KQ8_SOUTHERN_PASSAGE_SLOT")
        .expect("set KQ8_SOUTHERN_PASSAGE_SLOT to an earned SouthernPassageReload save");
    let start = prepare(&play, &source);
    assert_eq!(start["label"], "SouthernPassageReload");
    assert_eq!(start["world"], "DeadCity");
    assert_eq!(start["view_flags"]["active"], false);
    assert_eq!(start["journey"]["stats"]["level"], 11);
    assert_eq!(start["journey"]["stats"]["stats"][4], 6112);
    assert!(carries_one(&start, "INVITEM_SmCrossbow"));
    let path = play.root.join("passage-weeper.json");
    fs::write(&path, serde_json::to_vec(&json!({"start":25,"landmarks":[
        {"name":"Round the southern bend","xy":[102500,69250],"radius":150,"run":false},
        {"name":"Face the Weeper corridor","xy":[104750,71500],"radius":150,"run":false},
        {"name":"Shoot the passage Weeper with the earned crossbow","xy":[105000,74000],
            "radius":150,"run":false,"fight":"weeper16","ranged":true}
    ]})).unwrap()).unwrap();
    let (won, viewer) = leg(&play, 1, "PassageWeeper", 800, &[
        "--walk-route",path.to_str().unwrap(),"--key","physical:F2,3"
    ]);
    assert!(viewer.contains("walk-route at Shoot the passage Weeper with the earned crossbow"));
    assert!(viewer.contains("walk-route selects the ranged weapon slot for weeper16"));
    assert!(viewer.lines().any(|line| line
        .contains("test --aim weeper16 (camera through gameplay pixel")
        && line.contains("the aim pick meets character weeper16")));
    let combat = log(&play, "PassageWeeper", "fight.log");
    assert!(combat.contains("weeper16: hit by Connor, Projectile"));
    assert_eq!(combat.matches("weeper16: its death ended (rule 32)").count(), 1);
    assert!(!combat.contains("test --swing weeper16"));
    let mut expected = start["journey"]["stats"].clone();
    expected["stats"][0] = won["journey"]["stats"]["stats"][0].clone();
    expected["stats"][4] = json!(6612);
    assert!(expected["stats"][0].as_i64().unwrap() <= start["journey"]["stats"]["stats"][0].as_i64().unwrap());
    let (restored, _) = leg(&play, 2, "PassageWeeperReload", 45, &[]);
    for saved in [&won, &restored] {
        assert_eq!(saved["journey"]["stats"], expected);
        assert_eq!(saved["journey"]["items"], start["journey"]["items"]);
        assert!(saved["kept"]["deadcity"]["gone"].as_array().unwrap()
            .iter().any(|name| name == "weeper16"));
        assert!(region_flag(saved, "DeadCity::Sylph::metConnor", "3"));
        assert!(region_flag(saved, "DeadCity::Sylph::isIn", "true"));
        assert_eq!(saved["view_flags"]["active"], true);
    }
    assert!(!log(&play, "PassageWeeperReload", "fight.log")
        .contains("weeper16: its death ended (rule 32)"));
    assert_eq!(fs::read(play.game.join("Options.cs")).unwrap(), play.options);
}

#[test]
#[ignore = "requires GOG assets, graphics and a genuine KQ8_PASSAGE_WEEPER_SLOT"]
fn second_placed_rock_is_picked_up_and_reloaded() {
    let play = Play::new("earned-second-rock");
    let source = earned_slot("KQ8_PASSAGE_WEEPER_SLOT")
        .expect("set KQ8_PASSAGE_WEEPER_SLOT to an earned PassageWeeperReload save");
    let start = prepare(&play, &source);
    assert_eq!(start["label"], "PassageWeeperReload");
    assert_eq!(start["world"], "DeadCity");
    assert_eq!(start["view_flags"]["active"], true);
    assert!(carries_one(&start, "INVITEM_Rock"));
    let path = play.root.join("second-rock.json");
    fs::write(&path, serde_json::to_vec(&json!({"start":25,"landmarks":[
        {"name":"Pass the defeated Weeper","xy":[106250,78000],"radius":140,"run":false},
        {"name":"Round the eastern bend","xy":[108500,80250],"radius":140,"run":false},
        {"name":"Enter the rock corridor","xy":[111000,77750],"radius":140,"run":false},
        {"name":"Approach the second Rock","xy":[111750,74500],"radius":140,"run":false},
        {"name":"Pick up the second placed Rock","xy":[112595,71500],
            "radius":120,"run":false,"aim":"NoName44"}
    ]})).unwrap()).unwrap();
    let (earned, viewer) = leg(&play, 1, "SecondRock", 700, &[
        "--walk-route",path.to_str().unwrap(),"--key","physical:F2,3"
    ]);
    assert!(viewer.lines().any(|line| line
        .contains("test --aim NoName44 (camera through gameplay pixel")
        && line.contains("hits NoName44 first")));
    let others = |saved: &Value| saved["journey"]["items"].as_array().unwrap().iter()
        .filter(|item| item["kind"] != "INVITEM_Rock").cloned().collect::<Vec<_>>();
    let (restored, _) = leg(&play, 2, "SecondRockReload", 45, &[]);
    for saved in [&earned, &restored] {
        let rocks: i64 = saved["journey"]["items"].as_array().unwrap().iter()
            .filter(|item| item["kind"] == "INVITEM_Rock")
            .map(|item| item["quantity"].as_i64().unwrap()).sum();
        assert_eq!(rocks, 2);
        assert_eq!(others(saved), others(&start));
        assert_eq!(saved["journey"]["stats"], start["journey"]["stats"]);
        assert!(saved["kept"]["deadcity"]["gone"].as_array().unwrap()
            .iter().any(|name| name == "weeper16"));
        assert!(region_flag(saved, "DeadCity::Sylph::metConnor", "3"));
        assert!(region_flag(saved, "DeadCity::Sylph::isIn", "true"));
        assert_eq!(saved["view_flags"]["active"], false);
    }
    assert_eq!(earned["journey"]["items"], restored["journey"]["items"]);
    assert_eq!(fs::read(play.game.join("Options.cs")).unwrap(), play.options);
}

#[test]
#[ignore = "requires GOG assets, graphics and a genuine KQ8_SYLPH_WELL_SLOT"]
fn central_passage_guards_with_earned_mace_survive_reload() {
    let play = Play::new("earned-prepared-central-guards");
    let source = earned_slot("KQ8_SYLPH_WELL_SLOT")
        .expect("set KQ8_SYLPH_WELL_SLOT to an earned SylphWellReload save");
    let start = prepare(&play, &source);
    assert_eq!(start["label"], "SylphWellReload");
    assert_eq!(start["world"], "DeadCity");
    assert_eq!(start["view_flags"]["active"], false);
    assert_eq!(start["journey"]["stats"]["level"], 11);
    assert_eq!(start["journey"]["stats"]["stats"][0], 110);
    assert_eq!(start["journey"]["stats"]["stats"][4], 6612);
    assert!(carries_one(&start, "INVITEM_Mace"));
    let mut points = Vec::new();
    let mut from = [66725.86_f32, 104720.02_f32];
    for (to, run) in [
        ([67000.,105000.],false), ([70000.,108000.],false),
        ([75250.,107250.],false), ([80250.,103000.],true),
        ([90000.,93250.],true), ([91750.,82000.],false),
        ([95500.,80250.],false), ([96250.,80250.],false),
        ([98750.,77750.],false), ([100000.,71500.],false),
        ([102500.,69250.],false), ([104750.,71500.],false),
        ([105000.,74000.],false), ([106250.,78000.],false),
        ([108500.,80250.],false), ([107250.,81500.],false),
        ([106250.,81750.],false), ([106250.,87000.],false),
        ([107250.,87750.],false), ([121000.,87750.],false),
    ] {
        let steps = ((to[0] - from[0]).hypot(to[1] - from[1]) / 2500.).ceil() as u32;
        for i in 1..=steps {
            let t = i as f32 / steps as f32;
            let xy = [from[0] + t * (to[0] - from[0]), from[1] + t * (to[1] - from[1])];
            points.push(json!({"name":format!("Healed central approach {}",points.len()+1),
                "xy":xy,"radius":140,"run":run}));
        }
        from = to;
    }
    points.push(json!({"name":"Prepared before the central team","xy":from,"radius":900}));
    let approach = play.root.join("healed-approach.json");
    fs::write(&approach, serde_json::to_vec(&json!({"start":3,"landmarks":points})).unwrap()).unwrap();
    let (prepared, walked) = leg(&play, 1, "CentralPrepared", 1650,
        &["--walk-route",approach.to_str().unwrap()]);
    assert!(walked.contains("walk-route at Prepared before the central team"));
    assert_eq!(prepared["journey"]["stats"], start["journey"]["stats"]);
    assert_eq!(prepared["journey"]["items"], start["journey"]["items"]);
    assert!((prepared["position"][0].as_f64().unwrap() - 121000.).abs() < 900.);
    assert!((prepared["position"][1].as_f64().unwrap() - 87750.).abs() < 900.);
    let mut points = Vec::new();
    for x in [123062.5,125125.,127187.5,129250.] {
        points.push(json!({"name":format!("Central exposed approach {x}"),
            "xy":[x,87750.],"radius":140,"run":true}));
    }
    for (index, (name, xy, radius)) in [
        ("skeleton1", [129250,88750], 180),
        ("skeleton2", [129379,98863], 1000),
        ("skeleton3", [130629,98515], 1000),
    ].into_iter().enumerate() {
        // Approach the moving guard using the normal guard exchange.
        // A slow swing from the fixed waypoint can miss him by several
        // strides while the two archers have a clear shot.
        points.push(json!({"name":format!("Defeat central guard {name}"),
            "xy":xy,"radius":radius,"run":true,"fight":name,
            "retreat":index==0,"big_swing":false,"keep_weapon":index<2}));
    }
    for y in [96000, 99000, 102000, 104000] {
        points.push(json!({"name":format!("Beyond the central archers {y}"),
            "xy":[129500,y],"radius":160,"run":false}));
    }
    let path = play.root.join("central-guards.json");
    fs::write(&path, serde_json::to_vec(&json!({"start":25,"landmarks":points})).unwrap()).unwrap();
    let (won, viewer) = leg(&play, 2, "CentralGuards", 700, &[
        "--walk-route",path.to_str().unwrap(),"--key","left:IDCTL_INVBAR_SHORT,8"
    ]);
    assert!(viewer.contains("walk-route at Beyond the central archers 104000"));
    let combat = log(&play, "CentralGuards", "fight.log");
    for name in ["skeleton1", "skeleton2", "skeleton3"] {
        assert!(combat.contains(&format!("{name}: hit by Connor")));
        assert_eq!(combat.matches(&format!("{name}: its death ended (rule 32)")).count(), 1);
    }
    let mut expected = start["journey"]["stats"].clone();
    expected["stats"][0] = won["journey"]["stats"]["stats"][0].clone();
    expected["stats"][4] = json!(7112);
    assert!(expected["stats"][0].as_i64().unwrap() <= start["journey"]["stats"]["stats"][0].as_i64().unwrap());
    let (restored, _) = leg(&play, 3, "CentralGuardsReload", 45, &[]);
    for saved in [&won, &restored] {
        assert!((saved["position"][0].as_f64().unwrap() - 129500.).abs() < 900.);
        assert!((saved["position"][1].as_f64().unwrap() - 104000.).abs() < 900.);
        assert_eq!(saved["journey"]["stats"], expected);
        assert_eq!(saved["journey"]["items"], start["journey"]["items"]);
        for name in ["skeleton1", "skeleton2", "skeleton3", "weeper16"] {
            assert!(saved["kept"]["deadcity"]["gone"].as_array().unwrap()
                .iter().any(|gone| gone == name));
        }
        assert!(region_flag(saved, "DeadCity::Sylph::metConnor", "3"));
        assert!(region_flag(saved, "DeadCity::Sylph::isIn", "true"));
        assert_eq!(saved["view_flags"]["active"], false);
    }
    let reload = log(&play, "CentralGuardsReload", "fight.log");
    for name in ["skeleton1", "skeleton2", "skeleton3"] {
        assert!(!reload.contains(&format!("{name}: its death ended (rule 32)")));
    }
    assert_eq!(fs::read(play.game.join("Options.cs")).unwrap(), play.options);
}

// Incoming damage varies between Normal runs. Check all other stats
// exactly and use the earned health to bound damage and count heals.
fn campaign_health(saved: &Value, level: u64, other_stats: [u64; 4]) -> u64 {
    let stats = &saved["journey"]["stats"];
    assert_eq!(stats["level"], level);
    let values = stats["stats"].as_array().unwrap();
    let health = values[0].as_u64().unwrap();
    assert!((1..=level * 10).contains(&health));
    assert_eq!(&values[1..], json!(other_stats).as_array().unwrap());
    health
}

#[test]
#[ignore = "requires GOG assets, graphics and a genuine KQ8_SECOND_ROCK_SLOT"]
fn earned_return_to_sylph_well_heals_through_visible_clicks_and_reloads() {
    let play = Play::new("earned-sylph-well");
    let source = earned_slot("KQ8_SECOND_ROCK_SLOT")
        .expect("set KQ8_SECOND_ROCK_SLOT to an earned SecondRockReload save");
    let start = prepare(&play, &source);
    assert_eq!(start["label"], "SecondRockReload");
    assert_eq!(start["world"], "DeadCity");
    assert_eq!(start["view_flags"]["active"], false);
    let health = campaign_health(&start, 11, [80, 25, 10, 6612]);
    let max_health = 110;
    assert!(health < max_health);
    let drinks = (max_health - health).div_ceil(5) as usize;
    let mut points = Vec::new();
    let mut from = [112862_f32, 70939_f32];
    for (to, run) in [
        ([112250.,71750.],false), ([111750.,74500.],false),
        ([111000.,77750.],false), ([108500.,80250.],false),
        ([106250.,78000.],false), ([105000.,74000.],false),
        ([104750.,71500.],false), ([102500.,69250.],false),
        ([100000.,71500.],false), ([98750.,77750.],false),
        ([96250.,80250.],false), ([95500.,80250.],false),
        ([91750.,82000.],false), ([90000.,93250.],false),
        ([80250.,103000.],true), ([75250.,107250.],true),
        ([70000.,108000.],false), ([67000.,105000.],false),
    ] {
        let steps = ((to[0] - from[0]).hypot(to[1] - from[1]) / 2500.).ceil() as u32;
        for i in 1..=steps {
            let t = i as f32 / steps as f32;
            let xy = [from[0] + t * (to[0] - from[0]), from[1] + t * (to[1] - from[1])];
            points.push(json!({"name":format!("Return to the Sylph well {}",points.len()+1),
                "xy":xy,"radius":140,"run":run}));
        }
        from = to;
    }
    for drink in 1..=drinks {
        points.push(json!({"name":format!("Drink from the Sylph well {drink}"),
            "xy":from,"radius":900,"run":false,"aim":"well2"}));
    }
    let path = play.root.join("sylph-well.json");
    fs::write(&path, serde_json::to_vec(&json!({"start":3,"landmarks":points})).unwrap()).unwrap();
    let (healed, viewer) = leg(&play, 1, "SylphWellHealed", 2300,
        &["--walk-route",path.to_str().unwrap()]);
    assert!(viewer.contains(&format!("walk-route at Drink from the Sylph well {drinks}")));
    assert_eq!(viewer.lines().filter(|line| line
        .contains("test --aim well2 (camera through gameplay pixel")
        && line.contains("hits well2 first")
        && !line.contains("walk-route turns the camera")).count(), drinks);
    let doors = log(&play, "SylphWellHealed", "doors.log");
    assert_eq!(doors.matches("KQStatsChangeRequestEvent 5 0 0 0 0 to Connor").count(), drinks);
    let mut expected = start["journey"]["stats"].clone();
    expected["stats"][0] = json!(max_health);
    let (restored, _) = leg(&play, 2, "SylphWellReload", 45, &[]);
    for saved in [&healed, &restored] {
        assert_eq!(saved["journey"]["stats"], expected);
        assert_eq!(saved["journey"]["items"], start["journey"]["items"]);
        assert!(region_flag(saved, "DeadCity::Sylph::metConnor", "3"));
        assert!(region_flag(saved, "DeadCity::Sylph::isIn", "true"));
        assert_eq!(saved["journey"]["flags"], start["journey"]["flags"]);
        assert_eq!(saved["kept"]["deadcity"]["prop_placements"],
            start["kept"]["deadcity"]["prop_placements"]);
        assert!(saved["kept"]["deadcity"]["gone"].as_array().unwrap()
            .iter().any(|name| name == "weeper16"));
    }
    assert!(!log(&play, "SylphWellReload", "doors.log")
        .contains("KQStatsChangeRequestEvent 5 0 0 0 0 to Connor"));
    assert_eq!(fs::read(play.game.join("Options.cs")).unwrap(), play.options);
}

#[test]
#[ignore = "requires GOG assets, graphics and a genuine KQ8_CENTRAL_GUARDS_SLOT"]
fn central_guard_drops_heal_and_preserve_supplies_after_reload() {
    let play = Play::new("earned-central-supplies");
    let source = earned_slot("KQ8_CENTRAL_GUARDS_SLOT")
        .expect("set KQ8_CENTRAL_GUARDS_SLOT to an earned CentralGuardsReload save");
    let start = prepare(&play, &source);
    assert_eq!(start["label"], "CentralGuardsReload");
    assert_eq!(start["world"], "DeadCity");
    assert_eq!(start["journey"]["stats"]["stats"][4], 7112);
    let drops: Vec<_> = start["items"].as_array().unwrap().iter().filter(|item| {
        let p = &item["place"]["World"]["position"];
        p[0].as_f64().is_some_and(|x| (127000.0..135000.0).contains(&x))
            && p[1].as_f64().is_some_and(|y| (85000.0..105000.0).contains(&y))
            && matches!(item["kind"].as_str(),
                Some("INVITEM_Mushroom" | "INVITEM_SilverCoins" | "INVITEM_Strength"))
    }).collect();
    assert_eq!(drops.len(), 7);
    assert_eq!(drops.iter().filter(|d| d["kind"]=="INVITEM_Mushroom").count(), 4);
    assert_eq!(drops.iter().filter(|d| d["kind"]=="INVITEM_SilverCoins")
        .map(|d| d["quantity"].as_i64().unwrap()).sum::<i64>(), 25);
    assert_eq!(drops.iter().filter(|d| d["kind"]=="INVITEM_Strength").count(), 1);
    let mut points = Vec::new();
    for y in [102000,100000,98000] {
        points.push(json!({"name":format!("Return to the archer drops {y}"),
            "xy":[129500,y],"radius":140,"run":false}));
    }
    for item in drops.iter().filter(|d| d["place"]["World"]["position"][1].as_f64().unwrap() > 95000.) {
        points.push(json!({"name":format!("Collect central drop {}",item["name"]),
            "xy":[129500,98000],"radius":900,"aim":item["name"]}));
    }
    for y in [95000,92500,90500] {
        points.push(json!({"name":format!("Return to the melee guard drops {y}"),
            "xy":[129500,y],"radius":140,"run":false}));
    }
    for item in drops.iter().filter(|d| d["place"]["World"]["position"][1].as_f64().unwrap() < 95000.) {
        points.push(json!({"name":format!("Collect central drop {}",item["name"]),
            "xy":[129500,90500],"radius":900,"aim":item["name"]}));
    }
    for y in [93000,95500,98000,100500,103000,104000] {
        points.push(json!({"name":format!("Return with central supplies {y}"),
            "xy":[129500,y],"radius":140,"run":false}));
    }
    let path = play.root.join("central-supplies.json");
    fs::write(&path, serde_json::to_vec(&json!({"start":3,"landmarks":points})).unwrap()).unwrap();
    // Queue all four ordinary inventory presses separately from walking.
    // A one-frame route key at the fourth turn was sometimes missed.
    let (supplied, viewer) = leg(&play, 1, "CentralSupplies", 1200,
        &["--walk-route",path.to_str().unwrap(),
          "--key","1,920","--key","1,950","--key","1,980","--key","1,1010"]);
    assert!(viewer.contains("walk-route at Return with central supplies 104000"));
    for item in &drops {
        let name = item["name"].as_str().unwrap();
        assert!(viewer.lines().any(|line| line
            .contains(&format!("test --aim {name} (camera through gameplay pixel"))
            && line.contains(&format!("hits {name} first"))));
    }
    assert_eq!(log(&play, "CentralSupplies", "items.log")
        .matches("INVITEM_Mushroom, slot used").count(), 4);
    let mut expected = start["journey"]["stats"].clone();
    expected["stats"][0] = json!(start["journey"]["stats"]["stats"][0].as_i64().unwrap()+20);
    let (restored, _) = leg(&play, 2, "CentralSuppliesReload", 45, &[]);
    for saved in [&supplied, &restored] {
        assert_eq!(saved["journey"]["stats"], expected);
        let items = saved["journey"]["items"].as_array().unwrap();
        for original in start["journey"]["items"].as_array().unwrap() { assert!(items.contains(original)); }
        assert!(items.iter().any(|i| i["kind"]=="INVITEM_SilverCoins" && i["quantity"]==25));
        assert!(items.iter().any(|i| i["kind"]=="INVITEM_Strength" && i["quantity"]==1));
        assert!(!items.iter().any(|i| i["kind"]=="INVITEM_Mushroom"));
        assert_eq!(items.len(), start["journey"]["items"].as_array().unwrap().len()+2);
        assert_eq!(saved["journey"]["flags"], start["journey"]["flags"]);
        assert!(region_flag(saved, "DeadCity::Sylph::metConnor", "3"));
        assert!(region_flag(saved, "DeadCity::Sylph::isIn", "true"));
        for name in ["skeleton1","skeleton2","skeleton3"] {
            assert!(saved["kept"]["deadcity"]["gone"].as_array().unwrap()
                .iter().any(|gone| gone==name));
        }
    }
    assert_eq!(supplied["journey"]["items"], restored["journey"]["items"]);
    assert_eq!(fs::read(play.game.join("Options.cs")).unwrap(), play.options);
}

#[test]
#[ignore = "requires GOG assets, graphics and a genuine KQ8_CENTRAL_SUPPLIES_SLOT"]
fn western_passage_guard_uses_earned_strength_and_reloads_after_expiry() {
    let play = Play::new("earned-western-passage-guard");
    let source = earned_slot("KQ8_CENTRAL_SUPPLIES_SLOT")
        .expect("set KQ8_CENTRAL_SUPPLIES_SLOT to an earned CentralSuppliesReload save");
    let start = prepare(&play, &source);
    assert_eq!(start["label"], "CentralSuppliesReload");
    assert_eq!(start["world"], "DeadCity");
    let health = campaign_health(&start, 11, [80, 25, 10, 7112]);
    assert!(carries_one(&start, "INVITEM_Strength"));
    assert!(carries_one(&start, "INVITEM_Mace"));
    let mut points = Vec::new();
    for xy in [
        [129500,107000],[129500,110000],[129500,112500],
        [129250,115000],[129250,117000],[126500,117000],
        [124000,117000],[121500,117000],
    ] {
        points.push(json!({"name":format!("Northern passage {}",points.len()+1),
            "xy":xy,"radius":140,"run":false}));
    }
    points.push(json!({"name":"Use the earned Strength before the western guard",
        "xy":[120000,117000],"radius":140,"run":false,"inventory_slot":6}));
    points.push(json!({"name":"Fight the western passage guard",
        "xy":[118000,117000],"radius":140,"run":false,"fight":"skeleton52","retreat":true}));
    for x in [115500,113000,110500,108250] {
        points.push(json!({"name":format!("Western passage cleared {x}"),
            "xy":[x,117000],"radius":140,"run":false}));
    }
    let path = play.root.join("western-guard.json");
    fs::write(&path, serde_json::to_vec(&json!({"start":25,"landmarks":points})).unwrap()).unwrap();
    let (won, viewer) = leg(&play, 1, "WesternPassageGuard", 1100, &[
        "--walk-route",path.to_str().unwrap(),"--key","left:IDCTL_INVBAR_SHORT,8"
    ]);
    assert!(viewer.contains("walk-route at Western passage cleared 108250"));
    let combat = log(&play, "WesternPassageGuard", "fight.log");
    assert!(combat.contains("skeleton52 missing Connor, too far away"));
    assert!(combat.contains("skeleton52: hit by Connor"));
    assert_eq!(combat.matches("skeleton52: its death ended (rule 32)").count(), 1);
    let items = log(&play, "WesternPassageGuard", "items.log");
    assert!(items.contains("INVITEM_Strength, slot used"));
    assert_eq!(items.matches("strength: hand number 80 -> 120").count(), 1);
    let mut expected = start["journey"]["stats"].clone();
    expected["stats"][0] = won["journey"]["stats"]["stats"][0].clone();
    expected["stats"][4] = json!(7512);
    assert!((1..=health).contains(&expected["stats"][0].as_u64().unwrap()));
    let remaining: Vec<_> = start["journey"]["items"].as_array().unwrap().iter()
        .filter(|item| item["kind"]!="INVITEM_Strength").cloned().collect();
    let (restored, _) = leg(&play, 2, "WesternPassageReload", 45, &[]);
    for saved in [&won,&restored] {
        assert_eq!(saved["journey"]["stats"], expected);
        assert_eq!(saved["journey"]["items"], json!(remaining));
        assert!(saved["kept"]["deadcity"]["gone"].as_array().unwrap()
            .iter().any(|name| name=="skeleton52"));
        assert_eq!(saved["journey"]["flags"], start["journey"]["flags"]);
        assert!(region_flag(saved, "DeadCity::Sylph::metConnor", "3"));
        assert!(region_flag(saved, "DeadCity::Sylph::isIn", "true"));
        assert!((saved["position"][0].as_f64().unwrap()-108250.).abs()<900.);
        assert!((saved["position"][1].as_f64().unwrap()-117000.).abs()<900.);
    }
    assert!(!log(&play, "WesternPassageReload", "fight.log")
        .contains("skeleton52: its death ended (rule 32)"));
    assert_eq!(fs::read(play.game.join("Options.cs")).unwrap(), play.options);
}

#[test]
#[ignore = "requires GOG assets, graphics and a genuine KQ8_WESTERN_PASSAGE_SLOT"]
fn graveyard_entrance_preserves_earned_state_and_reloads() {
    let play = Play::new("earned-graveyard-entrance");
    let source = earned_slot("KQ8_WESTERN_PASSAGE_SLOT")
        .expect("set KQ8_WESTERN_PASSAGE_SLOT to an earned WesternPassageReload save");
    let start = prepare(&play, &source);
    assert_eq!(start["label"], "WesternPassageReload");
    assert_eq!(start["world"], "DeadCity");
    campaign_health(&start, 11, [80, 25, 10, 7512]);
    let points: Vec<_> = [
        [106250,114750],[106250,112000],[106250,109250],
        [106250,106500],[106250,103750],[106250,101000],
        [105920,98500],[105580,96000],[105250,93750],
        [105250,93000],[106000,92750],[108500,93400],
        [110750,94000],[111000,94750],[111000,97000],[111000,99000],
    ].into_iter().enumerate().map(|(i,xy)| json!({
        "name":format!("Graveyard entrance {}",i+1),
        "xy":xy,"radius":140,"run":false
    })).collect();
    let path = play.root.join("graveyard-entrance.json");
    fs::write(&path, serde_json::to_vec(&json!({"start":25,"landmarks":points})).unwrap()).unwrap();
    let (entered, viewer) = leg(&play, 1, "GraveyardEntrance", 1400,
        &["--walk-route",path.to_str().unwrap()]);
    assert!(viewer.contains("walk-route at Graveyard entrance 16"));
    let (restored, _) = leg(&play, 2, "GraveyardEntranceReload", 45, &[]);
    for saved in [&entered,&restored] {
        assert_eq!(saved["journey"]["stats"], start["journey"]["stats"]);
        assert_eq!(saved["journey"]["items"], start["journey"]["items"]);
        assert_eq!(saved["journey"]["flags"], start["journey"]["flags"]);
        assert!(region_flag(saved, "DeadCity::Sylph::metConnor", "3"));
        assert!(region_flag(saved, "DeadCity::Sylph::isIn", "true"));
        assert!((saved["position"][0].as_f64().unwrap()-111000.).abs()<900.);
        assert!((saved["position"][1].as_f64().unwrap()-99000.).abs()<900.);
        assert!(!saved["kept"]["deadcity"]["gone"].as_array().unwrap()
            .iter().any(|name| name=="zombie6"));
    }
    assert_eq!(fs::read(play.game.join("Options.cs")).unwrap(), play.options);
}

#[test]
#[ignore = "known failing underground-target approach; requires GOG, graphics and KQ8_GRAVEYARD_ENTRANCE_SLOT"]
fn graveyard_zombie_and_plate_approach_survive_reload() {
    let play = Play::new("earned-graveyard-zombie");
    let source = earned_slot("KQ8_GRAVEYARD_ENTRANCE_SLOT")
        .expect("set KQ8_GRAVEYARD_ENTRANCE_SLOT to an earned GraveyardEntranceReload save");
    let start = prepare(&play, &source);
    assert_eq!(start["label"], "GraveyardEntranceReload");
    assert_eq!(start["world"], "DeadCity");
    assert_eq!(start["journey"]["stats"]["stats"], json!([39,80,25,10,7512]));
    assert!(carries_one(&start, "INVITEM_SmCrossbow"));
    assert_eq!(start["view_flags"]["active"], false);
    let path = play.root.join("graveyard-zombie.json");
    fs::write(&path, serde_json::to_vec(&json!({"start":25,"landmarks":[
        {"name":"Shoot the graveyard zombie from the entrance","xy":[111014,99472],
            "radius":140,"run":false,"fight":"zombie6","ranged":true},
        {"name":"Cleared southern graveyard floor","xy":[111000,102500],"radius":140,"run":false},
        {"name":"Cleared western graveyard floor","xy":[111000,105500],"radius":140,"run":false},
        {"name":"Western plate approach","xy":[111000,107500],"radius":140,"run":false},
        {"name":"Face the western plate","xy":[112000,108500],"radius":140,"run":false},
        {"name":"Outside the western plate","xy":[112800,108676],"radius":140,"run":false}
    ]})).unwrap()).unwrap();
    let (won, viewer) = leg(&play, 1, "GraveyardZombie", 800, &[
        "--walk-route",path.to_str().unwrap(),"--key","physical:F2,3"
    ]);
    assert!(viewer.contains("walk-route at Outside the western plate"));
    assert!(viewer.lines().any(|line| line
        .contains("test --aim zombie6 (camera through gameplay pixel")
        && line.contains("the aim pick meets character zombie6")));
    let fight = log(&play, "GraveyardZombie", "fight.log");
    assert!(fight.contains("zombie6: hit by Connor, Projectile"));
    assert!(!fight.contains("test --swing zombie6"));
    assert_eq!(fight.matches("zombie6: its death ended (rule 32)").count(), 1);
    let mut expected = start["journey"]["stats"].clone();
    expected["stats"][0] = won["journey"]["stats"]["stats"][0].clone();
    expected["stats"][4] = json!(7914);
    assert!(expected["stats"][0].as_i64().unwrap()<=39);
    let (restored, _) = leg(&play, 2, "GraveyardZombieReload", 45, &[]);
    for saved in [&won,&restored] {
        assert_eq!(saved["journey"]["stats"], expected);
        assert_eq!(saved["journey"]["items"], start["journey"]["items"]);
        assert_eq!(saved["journey"]["flags"], start["journey"]["flags"]);
        assert!(region_flag(saved, "DeadCity::Sylph::metConnor", "3"));
        assert!(region_flag(saved, "DeadCity::Sylph::isIn", "true"));
        assert!(saved["kept"]["deadcity"]["gone"].as_array().unwrap()
            .iter().any(|name| name=="zombie6"));
        assert!((saved["position"][0].as_f64().unwrap()-112800.).abs()<900.);
        assert!((saved["position"][1].as_f64().unwrap()-108676.).abs()<900.);
    }
    assert!(!log(&play, "GraveyardZombieReload", "fight.log")
        .contains("zombie6: its death ended (rule 32)"));
    assert_eq!(fs::read(play.game.join("Options.cs")).unwrap(), play.options);
}

/// Previously traversed roads around the ridges, not a straight line
/// across the high plateau or the still-closed graveyard portals.
fn graveyard_well_road(mut from: [f32; 2], towards_well: bool) -> Vec<Value> {
    let mut road = vec![
        [111014.,99472.],[111000.,97000.],[111000.,94750.],
        [110750.,94000.],[108500.,93400.],[106000.,92750.],
        [105250.,93000.],[105250.,93750.],[105580.,96000.],
        [105920.,98500.],[106250.,101000.],[106250.,103750.],
        [106250.,106500.],[106250.,109250.],[106250.,112000.],
        [106250.,114750.],[108250.,117000.],[110500.,117000.],
        [113000.,117000.],[115500.,117000.],[118000.,117000.],
        [120000.,117000.],[121500.,117000.],[124000.,117000.],
        [126500.,117000.],[129250.,117000.],[129250.,115000.],
        [129500.,112500.],[129500.,110000.],[129500.,107000.],
        [129500.,104000.],[129500.,102000.],[129500.,99000.],
        [129500.,96000.],[129500.,93500.],[129250.,91000.],
        [129250.,88750.],[129250.,87750.],[121000.,87750.],
        [107250.,87750.],[106250.,87000.],[106250.,81750.],
        [107250.,81500.],[108500.,80250.],[106250.,78000.],
        [105000.,74000.],[104750.,71500.],[102500.,69250.],
        [100000.,71500.],[98750.,77750.],[96250.,80250.],
        [95500.,80250.],[91750.,82000.],[90000.,93250.],
        [80250.,103000.],[75250.,107250.],[70000.,108000.],
        [67000.,105000.],
    ];
    if !towards_well { road.reverse(); }
    let destination = if towards_well { "well" } else { "graveyard" };
    let mut points = Vec::new();
    for to in road {
        let steps = ((to[0]-from[0]).hypot(to[1]-from[1])/2500.).ceil().max(1.) as u32;
        for i in 1..=steps {
            let t = i as f32/steps as f32;
            let xy = [from[0]+t*(to[0]-from[0]),from[1]+t*(to[1]-from[1])];
            points.push(json!({"name":format!("Prepared return to the {destination} {}",points.len()+1),
                "xy":xy,"radius":140,"run":false}));
        }
        from = to;
    }
    points
}

#[test]
#[ignore = "requires GOG assets, graphics and a genuine KQ8_GRAVEYARD_ENTRANCE_SLOT"]
fn graveyard_return_to_the_well_heals_and_preserves_campaign() {
    let play = Play::new("earned-graveyard-well");
    let source = earned_slot("KQ8_GRAVEYARD_ENTRANCE_SLOT")
        .expect("set KQ8_GRAVEYARD_ENTRANCE_SLOT to an earned GraveyardEntranceReload save");
    let start = prepare(&play, &source);
    assert_eq!(start["label"], "GraveyardEntranceReload");
    assert_eq!(start["world"], "DeadCity");
    let health = campaign_health(&start, 11, [80, 25, 10, 7512]);
    assert!(health < 110);
    let drinks = (110 - health).div_ceil(5) as usize;
    let from = [start["position"][0].as_f64().unwrap() as f32,
        start["position"][1].as_f64().unwrap() as f32];
    let mut points = graveyard_well_road(from, true);
    for drink in 1..=drinks {
        points.push(json!({"name":format!("Graveyard preparation drink {drink}"),
            "xy":[67000,105000],"radius":900,"run":false,"aim":"well2"}));
    }
    let path = play.root.join("graveyard-well.json");
    fs::write(&path, serde_json::to_vec(&json!({"start":25,"landmarks":points})).unwrap()).unwrap();
    let (healed, viewer) = leg(&play, 1, "GraveyardWell", 3400,
        &["--walk-route",path.to_str().unwrap()]);
    assert!(viewer.contains(&format!("walk-route at Graveyard preparation drink {drinks}")));
    assert_eq!(viewer.lines().filter(|line| line
        .contains("test --aim well2 (camera through gameplay pixel")
        && line.contains("hits well2 first")
        && !line.contains("walk-route turns the camera")).count(), drinks);
    assert_eq!(log(&play, "GraveyardWell", "doors.log")
        .matches("KQStatsChangeRequestEvent 5 0 0 0 0 to Connor").count(), drinks);
    let mut expected = start["journey"]["stats"].clone();
    expected["stats"][0] = json!(110);
    let (restored, _) = leg(&play, 2, "GraveyardWellReload", 45, &[]);
    for saved in [&healed,&restored] {
        assert_eq!(saved["journey"]["stats"], expected);
        assert_eq!(saved["journey"]["items"], start["journey"]["items"]);
        assert_eq!(saved["journey"]["flags"], start["journey"]["flags"]);
        assert_eq!(saved["kept"]["deadcity"]["prop_placements"],
            start["kept"]["deadcity"]["prop_placements"]);
        for name in ["skeleton1","skeleton2","skeleton3","skeleton52","weeper16"] {
            assert!(saved["kept"]["deadcity"]["gone"].as_array().unwrap()
                .iter().any(|gone| gone==name));
        }
        assert!(region_flag(saved, "DeadCity::Sylph::metConnor", "3"));
        assert!(region_flag(saved, "DeadCity::Sylph::isIn", "true"));
    }
    assert!(!log(&play, "GraveyardWellReload", "doors.log")
        .contains("KQStatsChangeRequestEvent 5 0 0 0 0 to Connor"));
    assert_eq!(fs::read(play.game.join("Options.cs")).unwrap(), play.options);
}

#[test]
#[ignore = "requires GOG assets, graphics and a genuine KQ8_GRAVEYARD_WELL_SLOT"]
fn healed_return_to_graveyard_preserves_health_and_earned_state() {
    let play = Play::new("earned-healed-graveyard-return");
    let source = earned_slot("KQ8_GRAVEYARD_WELL_SLOT")
        .expect("set KQ8_GRAVEYARD_WELL_SLOT to an earned GraveyardWellReload save");
    let start = prepare(&play, &source);
    assert_eq!(start["label"], "GraveyardWellReload");
    assert_eq!(start["world"], "DeadCity");
    assert_eq!(start["journey"]["stats"]["stats"], json!([110,80,25,10,7512]));
    let from = [start["position"][0].as_f64().unwrap() as f32,
        start["position"][1].as_f64().unwrap() as f32];
    let points = graveyard_well_road(from, false);
    let final_waypoint = points.last().unwrap()["name"].as_str().unwrap().to_string();
    let path = play.root.join("healed-graveyard-return.json");
    fs::write(&path, serde_json::to_vec(&json!({"start":25,"landmarks":points})).unwrap()).unwrap();
    let (arrived, viewer) = leg(&play, 1, "HealedGraveyard", 3400,
        &["--walk-route",path.to_str().unwrap()]);
    assert!(viewer.contains(&format!("walk-route at {final_waypoint}")));
    let (restored, _) = leg(&play, 2, "HealedGraveyardReload", 45, &[]);
    for saved in [&arrived,&restored] {
        assert_eq!(saved["journey"]["stats"], start["journey"]["stats"]);
        assert_eq!(saved["journey"]["items"], start["journey"]["items"]);
        assert_eq!(saved["journey"]["flags"], start["journey"]["flags"]);
        assert_eq!(saved["kept"]["deadcity"]["prop_placements"],
            start["kept"]["deadcity"]["prop_placements"]);
        assert!(region_flag(saved, "DeadCity::Sylph::metConnor", "3"));
        assert!(region_flag(saved, "DeadCity::Sylph::isIn", "true"));
        for name in ["skeleton1","skeleton2","skeleton3","skeleton52","weeper16"] {
            assert!(saved["kept"]["deadcity"]["gone"].as_array().unwrap()
                .iter().any(|gone| gone==name));
        }
        assert!((saved["position"][0].as_f64().unwrap()-111014.).abs()<900.);
        assert!((saved["position"][1].as_f64().unwrap()-99472.).abs()<900.);
        assert!(!saved["kept"]["deadcity"]["gone"].as_array().unwrap()
            .iter().any(|name| name=="zombie6"));
    }
    assert_eq!(fs::read(play.game.join("Options.cs")).unwrap(), play.options);
}

#[test]
#[ignore = "requires GOG assets, graphics and a genuine KQ8_HEALED_GRAVEYARD_SLOT"]
fn healed_graveyard_zombie_and_western_plate_survive_reload() {
    let play = Play::new("earned-healed-graveyard-zombie");
    let source = earned_slot("KQ8_HEALED_GRAVEYARD_SLOT")
        .expect("set KQ8_HEALED_GRAVEYARD_SLOT to an earned HealedGraveyardReload save");
    let start = prepare(&play, &source);
    assert_eq!(start["label"], "HealedGraveyardReload");
    assert_eq!(start["world"], "DeadCity");
    assert_eq!(start["journey"]["stats"]["stats"], json!([110,80,25,10,7512]));
    assert!(carries_one(&start, "INVITEM_Mace"));
    let path = play.root.join("healed-graveyard-zombie.json");
    fs::write(&path, serde_json::to_vec(&json!({"start":25,"landmarks":[
        {"name":"Approach the original zombie alarm radius","xy":[111000,101000],"radius":140,"run":false},
        {"name":"Use the earned Mace after the zombie rises","xy":[112000,103000],"radius":700,
            "run":false,"fight":"zombie6","big_swing":false},
        {"name":"Cleared western graveyard floor","xy":[111000,105500],"radius":140,"run":false},
        {"name":"Western plate approach","xy":[111000,107500],"radius":140,"run":false},
        {"name":"Face the western plate","xy":[112000,108500],"radius":140,"run":false},
        {"name":"Stop onto the western pressure plate","xy":[112800,108676],"radius":140,"run":false}
    ]})).unwrap()).unwrap();
    let (won, viewer) = leg(&play, 1, "WesternPlateHeld", 800, &[
        "--walk-route",path.to_str().unwrap(),"--key","left:IDCTL_INVBAR_SHORT,8"
    ]);
    assert!(viewer.contains("walk-route at Stop onto the western pressure plate"));
    assert!(log(&play, "WesternPlateHeld", "characters.log")
        .contains("zombie6: rises (rule 30)"));
    let fight = log(&play, "WesternPlateHeld", "fight.log");
    assert!(fight.contains("zombie6: hit by Connor, Normal"));
    assert_eq!(fight.matches("zombie6: its death ended (rule 32)").count(), 1);
    let mut expected = start["journey"]["stats"].clone();
    expected["stats"][4] = json!(7914);
    let traps = log(&play, "WesternPlateHeld", "traps.log");
    assert_eq!(traps.matches("trap triptrp5: On Connor").count(), 1);
    assert!(traps.contains("collision portrap5 +4: mask 0x0 -> 0x4"));
    assert!(traps.contains("collision portrp5b +4: mask 0x0 -> 0x4"));
    assert!(traps.contains("addMapIcon dc_port1.bmp 92 240 dedmap.pbm"));
    assert!(log(&play, "WesternPlateHeld", "doors.log")
        .contains("KQAnimPlayEvent down to object trip5"));
    let (restored, _) = leg(&play, 2, "WesternPlateHeldReload", 45, &[]);
    for saved in [&won,&restored] {
        assert_eq!(saved["journey"]["stats"], expected);
        assert_eq!(saved["journey"]["items"], start["journey"]["items"]);
        assert_eq!(saved["journey"]["flags"], start["journey"]["flags"]);
        assert!(region_flag(saved, "DeadCity::Sylph::metConnor", "3"));
        assert!(region_flag(saved, "DeadCity::Sylph::isIn", "true"));
        assert!(saved["kept"]["deadcity"]["gone"].as_array().unwrap()
            .iter().any(|name| name=="zombie6"));
        let states = saved["traps"]["states"].as_array().unwrap();
        for name in ["portrap5","portrp5b"] {
            assert_eq!(states.iter().find(|t| t["name"]==name).unwrap()["mask"], 4);
        }
        let plate = states.iter().find(|t| t["name"]=="triptrp5").unwrap();
        assert!(plate["inside"].as_array().unwrap().iter().any(|n| n=="Connor"));
        // The authored plate box extends 250 units from its center;
        // Connor's 200-unit body can touch it from either side.
        assert!((saved["position"][0].as_f64().unwrap()-113992.).abs()<=450.);
        assert!((saved["position"][1].as_f64().unwrap()-108676.).abs()<=450.);
    }
    assert!(!log(&play, "WesternPlateHeldReload", "fight.log")
        .contains("zombie6: its death ended (rule 32)"));
    assert!(!log(&play, "WesternPlateHeldReload", "traps.log")
        .contains("trap triptrp5: On Connor"));
    assert_eq!(fs::read(play.game.join("Options.cs")).unwrap(), play.options);
}

#[test]
#[ignore = "requires GOG assets, graphics and a genuine KQ8_WESTERN_PLATE_SLOT"]
fn western_plate_release_disables_portal_and_reloads() {
    let play = Play::new("earned-western-plate-release");
    let source = earned_slot("KQ8_WESTERN_PLATE_SLOT")
        .expect("set KQ8_WESTERN_PLATE_SLOT to an earned WesternPlateHeldReload save");
    let start = prepare(&play, &source);
    assert_eq!(start["label"], "WesternPlateHeldReload");
    assert_eq!(start["world"], "DeadCity");
    assert_eq!(start["journey"]["stats"]["stats"], json!([110,80,25,10,7914]));
    let states = start["traps"]["states"].as_array().unwrap();
    for name in ["portrap5","portrp5b"] {
        assert_eq!(states.iter().find(|t| t["name"]==name).unwrap()["mask"], 4);
    }
    let path = play.root.join("western-plate-release.json");
    fs::write(&path, serde_json::to_vec(&json!({"start":25,"landmarks":[
        {"name":"Leave the western pressure plate","xy":[112800,108676],"radius":140,"run":false}
    ]})).unwrap()).unwrap();
    let (released, viewer) = leg(&play, 1, "WesternPlateReleased", 220,
        &["--walk-route",path.to_str().unwrap()]);
    assert!(viewer.contains("walk-route at Leave the western pressure plate"));
    let traps = log(&play, "WesternPlateReleased", "traps.log");
    assert_eq!(traps.matches("trap triptrp5: Off Connor").count(), 1);
    assert!(traps.contains("collision portrap5 -4: mask 0x4 -> 0x0"));
    assert!(traps.contains("collision portrp5b -4: mask 0x4 -> 0x0"));
    assert!(traps.contains("removeMapIcon 92 240"));
    assert!(log(&play, "WesternPlateReleased", "doors.log")
        .contains("KQAnimPlayEvent up to object trip5"));
    let (restored, _) = leg(&play, 2, "WesternPlateReleasedReload", 45, &[]);
    for saved in [&released,&restored] {
        assert_eq!(saved["journey"]["stats"], start["journey"]["stats"]);
        assert_eq!(saved["journey"]["items"], start["journey"]["items"]);
        assert_eq!(saved["journey"]["flags"], start["journey"]["flags"]);
        let states = saved["traps"]["states"].as_array().unwrap();
        for name in ["portrap5","portrp5b"] {
            assert_eq!(states.iter().find(|t| t["name"]==name).unwrap()["mask"], 0);
        }
        assert!(states.iter().find(|t| t["name"]=="triptrp5").unwrap()["inside"]
            .as_array().unwrap().is_empty());
        assert!(saved["kept"]["deadcity"]["gone"].as_array().unwrap()
            .iter().any(|name| name=="zombie6"));
        assert!(region_flag(saved, "DeadCity::Sylph::metConnor", "3"));
        assert!(region_flag(saved, "DeadCity::Sylph::isIn", "true"));
    }
    assert!(!log(&play, "WesternPlateReleasedReload", "traps.log")
        .contains("trap triptrp5: Off Connor"));
    assert_eq!(fs::read(play.game.join("Options.cs")).unwrap(), play.options);
}

#[test]
#[ignore = "requires GOG assets, graphics and earned KQ8_WESTERN_PLATE_RELEASED_SLOT"]
fn earned_rock_holds_western_portal_open_after_reload() {
    let play = Play::new("earned-western-plate-rock");
    let source = earned_slot("KQ8_WESTERN_PLATE_RELEASED_SLOT")
        .expect("set KQ8_WESTERN_PLATE_RELEASED_SLOT to an earned WesternPlateReleasedReload save");
    let start = prepare(&play, &source);
    assert_eq!(start["label"], "WesternPlateReleasedReload");
    assert_eq!(start["world"], "DeadCity");
    let rocks = |saved: &Value| saved["journey"]["items"].as_array().unwrap().iter()
        .filter(|item| item["kind"]=="INVITEM_Rock")
        .map(|item| item["quantity"].as_i64().unwrap()).sum::<i64>();
    assert_eq!(rocks(&start), 2);
    let path = play.root.join("western-plate-rock.json");
    fs::write(&path, serde_json::to_vec(&json!({"start":25,"landmarks":[
        {"name":"Throw an earned Rock onto the western plate","xy":[112109,108775],
            "radius":140,"run":false,"aim_ground":[113992,108676,0]}
    ]})).unwrap()).unwrap();
    let (placed, viewer) = leg(&play, 1, "WesternPlateRock", 350, &[
        "--walk-route",path.to_str().unwrap(),"--key","left:IDCTL_INVBAR_ROCKS,8"
    ]);
    assert!(viewer.lines().any(|line| line.contains("test --aim-ground (113992, 108676, 0)")
        && line.contains("camera through gameplay pixel")
        && line.contains("Rock mask 0x29 after drawn-ground clip:")
        && line.contains("target None; immediate throw")
        && !line.contains("walk-route turns the camera")));
    let fight = log(&play, "WesternPlateRock", "fight.log");
    assert_eq!(fight.matches("ThrowRock: started=true").count(), 1);
    assert_eq!(fight.matches("shoots rock").count(), 1);
    assert!(log(&play, "WesternPlateRock", "items.log").to_ascii_lowercase().contains("rockhit.cs"));
    let others = |saved: &Value| saved["journey"]["items"].as_array().unwrap().iter()
        .filter(|item| item["kind"]!="INVITEM_Rock").cloned().collect::<Vec<_>>();
    let (restored, _) = leg(&play, 2, "WesternPlateRockReload", 45, &[]);
    for saved in [&placed,&restored] {
        assert_eq!(rocks(saved), 1);
        assert_eq!(others(saved), others(&start));
        assert_eq!(saved["journey"]["stats"], start["journey"]["stats"]);
        assert_eq!(saved["journey"]["flags"], start["journey"]["flags"]);
        let states = saved["traps"]["states"].as_array().unwrap();
        for name in ["portrap5","portrp5b"] {
            assert_eq!(states.iter().find(|t| t["name"]==name).unwrap()["mask"], 4);
        }
        let plate = states.iter().find(|t| t["name"]=="triptrp5").unwrap();
        let occupants = plate["inside"].as_array().unwrap();
        assert!(!occupants.iter().any(|name| name=="Connor"));
        assert!(occupants.iter().any(|name| saved["items"].as_array().unwrap().iter()
            .any(|item| item["name"]==*name && item["kind"]=="INVITEM_Rock"
                && item["quantity"]==1 && item["place"].get("World").is_some())));
    }
    assert_eq!(placed["journey"]["items"], restored["journey"]["items"]);
    assert!(!log(&play, "WesternPlateRockReload", "fight.log").contains("shoots rock"));
    assert_eq!(fs::read(play.game.join("Options.cs")).unwrap(), play.options);
}

#[test]
#[ignore = "requires GOG assets, graphics and earned KQ8_WESTERN_PLATE_ROCK_SLOT"]
fn picking_up_earned_rock_releases_western_plate_and_reloads() {
    let play = Play::new("earned-western-plate-rock-pickup");
    let source = earned_slot("KQ8_WESTERN_PLATE_ROCK_SLOT")
        .expect("set KQ8_WESTERN_PLATE_ROCK_SLOT to an earned WesternPlateRockReload save");
    let start = prepare(&play, &source);
    assert_eq!(start["label"], "WesternPlateRockReload");
    assert_eq!(start["world"], "DeadCity");
    let rocks = |saved: &Value| saved["journey"]["items"].as_array().unwrap().iter()
        .filter(|item| item["kind"] == "INVITEM_Rock")
        .map(|item| item["quantity"].as_i64().unwrap()).sum::<i64>();
    let others = |saved: &Value| saved["journey"]["items"].as_array().unwrap().iter()
        .filter(|item| item["kind"] != "INVITEM_Rock").cloned().collect::<Vec<_>>();
    assert_eq!(rocks(&start), 1);
    let plate = start["traps"]["states"].as_array().unwrap().iter()
        .find(|trap| trap["name"] == "triptrp5").unwrap();
    let occupants = plate["inside"].as_array().unwrap();
    assert_eq!(occupants.len(), 1);
    let name = occupants[0].as_str().unwrap();
    let item = start["items"].as_array().unwrap().iter().find(|item| item["name"] == name).unwrap();
    assert_eq!(item["kind"], "INVITEM_Rock");
    assert_eq!(item["quantity"], 1);
    assert!(item["place"].get("World").is_some());
    let path = play.root.join("western-plate-rock-pickup.json");
    fs::write(&path, serde_json::to_vec(&json!({"start":25,"landmarks":[
        {"name":"Pick up the earned Rock without entering the plate","xy":[112109,108775],
            "radius":140,"run":false,"aim":name}
    ]})).unwrap()).unwrap();
    let (picked, viewer) = leg(&play, 1, "WesternPlateRockPickup", 160,
        &["--windowed", "--walk-route", path.to_str().unwrap()]);
    assert!(viewer.contains("disk restore: prepared saved trap names"));
    assert!(viewer.contains("disk restore: registered") && viewer.contains("saved trap item candidate(s) before Init"));
    assert!(viewer.lines().any(|line| line.contains(&format!("test --aim {name} (camera through gameplay pixel"))
        && line.contains(&format!("hits {name} first"))));
    let items = log(&play, "WesternPlateRockPickup", "items.log");
    assert!(items.contains(&format!("item destruction {name}: trap triptrp5 Off {name}")));
    assert!(items.contains(&format!("{name}: item destruction completed after trap departures")));
    let (restored, _) = leg(&play, 2, "WesternPlateRockPickupReload", 45, &["--windowed"]);
    for saved in [&picked, &restored] {
        assert_eq!(rocks(saved), 2);
        assert_eq!(others(saved), others(&start));
        assert_eq!(saved["journey"]["stats"], start["journey"]["stats"]);
        assert_eq!(saved["journey"]["flags"], start["journey"]["flags"]);
        let states = saved["traps"]["states"].as_array().unwrap();
        assert!(states.iter().find(|trap| trap["name"] == "triptrp5").unwrap()["inside"].as_array().unwrap().is_empty());
        for portal in ["portrap5", "portrp5b"] {
            assert_eq!(states.iter().find(|trap| trap["name"] == portal).unwrap()["mask"], 0);
        }
        assert!(!saved["items"].as_array().unwrap().iter().any(|item| item["name"] == name
            && item["place"].get("World").is_some()));
    }
    assert_eq!(picked["journey"]["items"], restored["journey"]["items"]);
    assert!(!log(&play, "WesternPlateRockPickupReload", "items.log").contains(&format!("item destruction {name}:")));
    assert_eq!(fs::read(play.game.join("Options.cs")).unwrap(), play.options);
}

#[test]
#[ignore = "requires GOG assets, graphics and earned KQ8_WESTERN_PLATE_ROCK_SLOT"]
fn earned_rock_opens_the_western_portal_and_first_crossing_reloads() {
    let play = Play::new("earned-western-portal");
    let source = earned_slot("KQ8_WESTERN_PLATE_ROCK_SLOT")
        .expect("set KQ8_WESTERN_PLATE_ROCK_SLOT to an earned WesternPlateRockReload save");
    let start: Value = serde_json::from_slice(&fs::read(&source).unwrap()).unwrap();
    assert_eq!(start["label"], "WesternPlateRockReload");
    assert_eq!(start["world"], "DeadCity");
    assert_eq!(start["journey"]["stats"]["stats"], json!([110,80,25,10,7914]));
    assert_eq!(start["journey"]["stats"]["level"], 11);
    assert!(region_flag(&start, "DeadCity::Portal::FirstFive", "false"));
    assert!(region_flag(&start, "DeadCity::Portal::FiveOn", "true"));
    let initial_plate = start["traps"]["states"].as_array().unwrap().iter()
        .find(|trap| trap["name"] == "triptrp5").unwrap();
    assert_eq!(initial_plate["inside"].as_array().unwrap().len(), 1);
    let rock = initial_plate["inside"][0].as_str().unwrap();
    assert!(start["items"].as_array().unwrap().iter().any(|item| item["name"] == rock
        && item["kind"] == "INVITEM_Rock" && item["quantity"] == 1
        && item["place"].get("World").is_some()));
    let (approach, portal_slot) = if let Some(near) = earned_slot("KQ8_WESTERN_PORTAL_APPROACH_SLOT") {
        let saved = prepare(&play, &near);
        assert_eq!(saved["label"], "WesternPortalApproach");
        (saved, 1)
    } else {
        prepare(&play, &source);
        let mut points = Vec::new();
        for (i, xy) in [[111000,107500],[111000,105500],[111000,103000],
            [111000,101000],[111014,99472]].into_iter().enumerate() {
            points.push(json!({"name":format!("Leave the cleared graveyard {}",i+1),
                "xy":xy,"radius":140,"run":false}));
        }
        points.extend(graveyard_well_road([111014.,99472.], true));
        let last = points.last().unwrap()["name"].as_str().unwrap().to_string();
        let path = play.root.join("western-portal-road.json");
        fs::write(&path, serde_json::to_vec(&json!({"start":25,"landmarks":points})).unwrap()).unwrap();
        let (saved, viewer) = leg(&play, 1, "WesternPortalApproach", 3000,
            &["--walk-route", path.to_str().unwrap()]);
        assert!(viewer.contains(&format!("walk-route at {last}")));
        (saved, 2)
    };
    assert_eq!(approach["journey"]["stats"], start["journey"]["stats"]);
    assert_eq!(approach["journey"]["items"], start["journey"]["items"]);
    assert_eq!(approach["journey"]["flags"], start["journey"]["flags"]);
    assert!(region_flag(&approach, "DeadCity::Portal::FirstFive", "false"));
    assert!(region_flag(&approach, "DeadCity::Portal::FiveOn", "true"));
    let states = approach["traps"]["states"].as_array().unwrap();
    assert_eq!(states.iter().find(|trap| trap["name"] == "triptrp5").unwrap()["inside"], initial_plate["inside"]);
    assert_eq!(western_plate_rock(&approach), western_plate_rock(&start));
    for portal in ["portrap5", "portrp5b"] {
        assert_eq!(states.iter().find(|trap| trap["name"] == portal).unwrap()["mask"], 4);
    }
    // Full static segment planning goes east of the obstruction at the well;
    // isolated destination samples had missed the first approach's collision.
    let mut points = Vec::new();
    for (i, xy) in [[67250.,105750.],[66166.7,107166.7],[65083.3,108583.3],
        [64000.,110000.],[62500.,110436.]].into_iter().enumerate() {
        points.push(json!({"name":format!("Approach the enabled western portal {}",i+1),
            "xy":xy,"radius":140,"run":false}));
    }
    points.push(json!({"name":"Cross the western portal using the earned Rock",
        "xy":[61253,110436],"radius":100,"run":false,
        "until_var":{"name":"DeadCity::Portal::FirstFive","value":"true"}}));
    let path = play.root.join("western-portal.json");
    fs::write(&path, serde_json::to_vec(&json!({"start":25,"landmarks":points})).unwrap()).unwrap();
    let (crossed, viewer) = leg(&play, portal_slot, "WesternPortalCrossed", 600,
        &["--walk-route", path.to_str().unwrap()]);
    assert!(viewer.contains("walk-route at Cross the western portal using the earned Rock"));
    let traps = log(&play, "WesternPortalCrossed", "traps.log");
    assert!(traps.contains("trap portrap5: On Connor"));
    assert!(traps.contains("set DeadCity::Portal::FirstFive = 'true'"));
    let events = log(&play, "WesternPortalCrossed", "doors.log");
    assert_eq!(events.matches("KQStatsChangeRequestEvent 0 0 0 0 4000 to Connor").count(), 1);
    let (restored, _) = leg(&play, portal_slot + 1, "WesternPortalCrossedReload", 45, &[]);
    for saved in [&crossed, &restored] {
        check_western_portal_crossing(saved, &start);
    }
    assert!(!log(&play, "WesternPortalCrossedReload", "doors.log")
        .contains("KQStatsChangeRequestEvent 0 0 0 0 4000 to Connor"));
    assert_eq!(fs::read(play.game.join("Options.cs")).unwrap(), play.options);
}

// A distant reload defers the contact until the collider becomes active.
// Check the unique occupant and its actual placement in either case.
fn western_plate_rock(saved: &Value) -> (&str, &Value) {
    let plate = saved["traps"]["states"].as_array().unwrap().iter()
        .find(|trap| trap["name"] == "triptrp5").unwrap();
    let live = plate["inside"].as_array().unwrap();
    let pending = plate.get("pending_inside").map(|v| v.as_array().unwrap().as_slice()).unwrap_or(&[]);
    assert_eq!(live.len() + pending.len(), 1, "expected one western plate occupant");
    let name = live.first().or_else(|| pending.first()).unwrap().as_str().unwrap();
    let mut matching = saved["items"].as_array().unwrap().iter().filter(|item| item["name"] == name);
    let rock = matching.next().expect("western plate occupant missing from the world");
    assert!(matching.next().is_none());
    assert_eq!(rock["kind"], "INVITEM_Rock");
    assert_eq!(rock["quantity"], 1);
    let place = rock["place"].get("World").expect("western plate rock is no longer placed");
    assert_eq!(place["position"].as_array().unwrap().len(), 3);
    (name, place)
}

fn check_western_portal_crossing(saved: &Value, before: &Value) {
    assert_eq!(before["label"], "WesternPlateRockReload");
    assert_eq!(saved["world"], "DeadCity");
    assert!(region_flag(saved, "DeadCity::Portal::FirstFive", "true"));
    assert!(region_flag(saved, "DeadCity::Portal::FiveOn", "false"));
    assert!(region_flag(saved, "DeadCity::Portal::SixOn", "true"));
    // The original 4,000-point first-use award crosses level 11's 10240 threshold.
    assert_eq!(saved["journey"]["stats"]["stats"], json!([120,85,27,11,1674]));
    assert_eq!(saved["journey"]["stats"]["level"], 12);
    assert_eq!(saved["journey"]["items"], before["journey"]["items"]);
    assert_eq!(saved["journey"]["flags"], before["journey"]["flags"]);
    assert!((saved["position"][0].as_f64().unwrap()-29021.).abs()<1500.);
    assert!((saved["position"][1].as_f64().unwrap()-192412.).abs()<1500.);
    let states = saved["traps"]["states"].as_array().unwrap();
    for portal in ["portrap5", "portrp5b", "portrap6"] {
        assert_eq!(states.iter().find(|trap| trap["name"] == portal).unwrap()["mask"], 4);
    }
    assert_eq!(western_plate_rock(saved), western_plate_rock(before));
}

#[test]
#[ignore = "requires GOG assets, graphics and genuine KQ8_WESTERN_PORTAL_CROSSED_SLOT and KQ8_WESTERN_PLATE_ROCK_SLOT"]
fn saved_western_portal_crossing_reloads_without_another_award() {
    let play = Play::new("earned-western-portal-reload");
    let source = earned_slot("KQ8_WESTERN_PORTAL_CROSSED_SLOT")
        .expect("set KQ8_WESTERN_PORTAL_CROSSED_SLOT to a genuine WesternPortalCrossed save");
    let before_source = earned_slot("KQ8_WESTERN_PLATE_ROCK_SLOT")
        .expect("set KQ8_WESTERN_PLATE_ROCK_SLOT to its genuine WesternPlateRockReload ancestor");
    let before: Value = serde_json::from_slice(&fs::read(before_source).unwrap()).unwrap();
    let crossed = prepare(&play, &source);
    assert_eq!(crossed["label"], "WesternPortalCrossed");
    check_western_portal_crossing(&crossed, &before);
    let (restored, _) = leg(&play, 1, "WesternPortalCrossedReload", 45, &[]);
    check_western_portal_crossing(&restored, &before);
    assert!(!log(&play, "WesternPortalCrossedReload", "doors.log")
        .contains("KQStatsChangeRequestEvent 0 0 0 0 4000 to Connor"));
    assert_eq!(fs::read(play.game.join("Options.cs")).unwrap(), play.options);
}

#[test]
#[ignore = "requires GOG assets, graphics and genuine KQ8_WESTERN_PORTAL_SLOT"]
fn earned_crossbow_defeats_the_western_skull_archer_and_reloads() {
    let play = Play::new("earned-skull-river-guards");
    let source = earned_slot("KQ8_WESTERN_PORTAL_SLOT")
        .expect("set KQ8_WESTERN_PORTAL_SLOT to a genuine WesternPortalCrossedReload save");
    let start = prepare(&play, &source);
    assert_eq!(start["label"], "WesternPortalCrossedReload");
    assert_eq!(start["world"], "DeadCity");
    assert_eq!(start["journey"]["stats"]["level"], 12);
    assert_eq!(start["journey"]["stats"]["stats"], json!([120,85,27,11,1674]));
    assert!(carries_one(&start, "INVITEM_SmCrossbow"));
    let path = play.root.join("skull-river-guards.json");
    let route = json!({"start":25,"landmarks":[
        {"name":"Approach the original river-bank cover 1","xy":[31000,192650],"radius":100,"run":true},
        // Full bolt sweeps identify this firing lane: Connor can hit skeleton17,
        // while the original tall block intercepts skeleton16's return path.
        {"name":"Defeat the western skull-river archer","xy":[33300,192800],
            "radius":60,"run":false,"fight":"skeleton17","ranged":true}
    ]});
    fs::write(&path, serde_json::to_vec(&route).unwrap()).unwrap();
    let (won, viewer) = leg(&play, 1, "SkullWesternArcher", 450,
        &["--walk-route",path.to_str().unwrap(),"--key","physical:F2,3",
            "--key","left:IDCTL_INVBAR_LONG,4"]);
    let combat = log(&play, "SkullWesternArcher", "fight.log");
    for name in ["skeleton17"] {
        assert!(viewer.lines().any(|line| line.contains(&format!("test --aim {name} (camera through gameplay pixel"))
            && line.contains(&format!("the aim pick meets character {name}"))));
        assert!(combat.contains(&format!("{name}: hit by Connor, Projectile")));
        assert_eq!(combat.matches(&format!("{name}: its death ended (rule 32)")).count(), 1);
        assert!(!combat.contains(&format!("test --swing {name}")));
    }
    assert!(viewer.contains("walk-route at Defeat the western skull-river archer"));
    let (restored, _) = leg(&play, 2, "SkullWesternArcherReload", 45, &[]);
    for saved in [&won, &restored] {
        assert_eq!(saved["journey"]["stats"]["level"], 12);
        let stats = saved["journey"]["stats"]["stats"].as_array().unwrap();
        assert!((1..=120).contains(&stats[0].as_i64().unwrap()));
        assert_eq!(&stats[1..], json!([85,27,11,2074]).as_array().unwrap());
        assert_eq!(saved["journey"]["items"], start["journey"]["items"]);
        assert_eq!(saved["journey"]["flags"], start["journey"]["flags"]);
        assert!(region_flag(saved, "DeadCity::Skulls::SkullMsg", "0"));
        for name in ["skeleton17"] {
            assert!(saved["kept"]["deadcity"]["gone"].as_array().unwrap().iter().any(|gone| gone == name));
        }
        assert!(!saved["kept"]["deadcity"]["gone"].as_array().unwrap().iter().any(|gone| gone == "skeleton16"));
        assert_eq!(western_plate_rock(saved), western_plate_rock(&start));
    }
    assert_eq!(won["journey"]["stats"], restored["journey"]["stats"]);
    let reload_combat = log(&play, "SkullWesternArcherReload", "fight.log");
    for name in ["skeleton17"] {
        assert!(!reload_combat.contains(&format!("{name}: its death ended (rule 32)")));
    }
    assert_eq!(fs::read(play.game.join("Options.cs")).unwrap(), play.options);
}

#[test]
#[ignore = "requires GOG assets, graphics and genuine KQ8_SKULL_WESTERN_ARCHER_SLOT"]
fn skull_return_portal_and_sylph_healing_preserve_the_earned_victory() {
    let play = Play::new("earned-skull-return-well");
    let source = earned_slot("KQ8_SKULL_WESTERN_ARCHER_SLOT")
        .expect("set KQ8_SKULL_WESTERN_ARCHER_SLOT to a genuine SkullWesternArcherReload save");
    let start: Value = serde_json::from_slice(&fs::read(&source).unwrap()).unwrap();
    assert_eq!(start["label"], "SkullWesternArcherReload");
    assert_eq!(start["world"], "DeadCity");
    let initial_health = campaign_health(&start, 12, [85, 27, 11, 2074]);
    assert!(region_flag(&start, "DeadCity::Portal::SixOn", "true"));
    assert!(region_flag(&start, "DeadCity::Portal::FiveOn", "false"));
    let (returned, return_slot) = if let Some(checkpoint) = earned_slot("KQ8_SKULL_RETURN_PORTAL_SLOT") {
        let saved = prepare(&play, &checkpoint);
        assert_eq!(saved["label"], "SkullReturnPortal");
        (saved, 1)
    } else {
        prepare(&play, &source);
        let path = play.root.join("skull-return-portal.json");
        let route = json!({"start":25,"landmarks":[
            {"name":"Leave the cleared archer firing lane","xy":[31000,192650],"radius":100,"run":true},
            {"name":"Approach the northwest return portal","xy":[29021,192412],"radius":100,"run":true},
            {"name":"Return through the original northwest portal","xy":[27003,192412],"radius":80,"run":false,
                "until_var":{"name":"DeadCity::Portal::FiveOn","value":"true"}}
        ]});
        fs::write(&path, serde_json::to_vec(&route).unwrap()).unwrap();
        let (saved, viewer) = leg(&play, 1, "SkullReturnPortal", 450,
            &["--walk-route",path.to_str().unwrap()]);
        assert!(viewer.contains("walk-route at Return through the original northwest portal"));
        let traps = log(&play, "SkullReturnPortal", "traps.log");
        assert!(traps.contains("trap portrap6: On Connor"));
        let events = log(&play, "SkullReturnPortal", "doors.log");
        assert!(!events.contains("KQStatsChangeRequestEvent 0 0 0 0 4000 to Connor"));
        assert_eq!(traps.to_ascii_lowercase().matches("script portrap6.cs portrap6 cue 5 0").count(), 1);
        (saved, 2)
    };
    assert!((returned["position"][0].as_f64().unwrap()-63691.).abs()<100.);
    assert!((returned["position"][1].as_f64().unwrap()-110436.).abs()<100.);
    let health = campaign_health(&returned, 12, [85, 27, 11, 2074]);
    assert!(health <= initial_health && health < 120);
    let drinks = (120 - health).div_ceil(5);
    let mut points = Vec::new();
    let from = [63691_f32,110436_f32];
    let to = [67250_f32,105750_f32];
    for i in 1..=3 {
        let t = i as f32/3.;
        points.push(json!({"name":format!("Return from the portal toward the well {i}"),
            "xy":[from[0]+t*(to[0]-from[0]),from[1]+t*(to[1]-from[1])],"radius":120,"run":false}));
    }
    // The third waypoint already faces the well within click reach.
    // Walking closer collides with wellbmp1 or turns the view away.
    for i in 1..=drinks {
        points.push(json!({"name":format!("Recover health after the skull archer {i}"),
            "xy":to,"radius":900,"run":false,"aim":"well2"}));
    }
    let path = play.root.join("skull-return-well.json");
    fs::write(&path, serde_json::to_vec(&json!({"start":25,"landmarks":points})).unwrap()).unwrap();
    let mut inputs = vec!["--walk-route",path.to_str().unwrap()];
    // The paired original setThirdPerson calls restore the preceding view.
    // Select the third-person view used by the already reached well approach.
    if returned["view_flags"]["active"] == true {
        inputs.extend(["--key","physical:F2,3"]);
    }
    let (healed, viewer) = leg(&play, return_slot, "SkullReturnWell", 350,
        &inputs);
    assert!(viewer.contains(&format!("walk-route at Recover health after the skull archer {drinks}")));
    assert_eq!(viewer.lines().filter(|line| line.contains("test --aim well2 (camera through gameplay pixel")
        && line.contains("hits well2 first") && !line.contains("walk-route turns the camera")).count(), drinks as usize);
    assert_eq!(log(&play, "SkullReturnWell", "doors.log")
        .matches("KQStatsChangeRequestEvent 5 0 0 0 0 to Connor").count(), drinks as usize);
    let (restored, _) = leg(&play, return_slot+1, "SkullReturnWellReload", 45, &[]);
    for saved in [&returned,&healed,&restored] {
        assert_eq!(saved["journey"]["stats"]["level"], 12);
        assert_eq!(&saved["journey"]["stats"]["stats"].as_array().unwrap()[1..],
            &start["journey"]["stats"]["stats"].as_array().unwrap()[1..]);
        assert_eq!(saved["journey"]["items"], start["journey"]["items"]);
        assert_eq!(saved["journey"]["flags"], start["journey"]["flags"]);
        assert!(region_flag(saved, "DeadCity::Portal::FirstFive", "true"));
        assert!(region_flag(saved, "DeadCity::Portal::SixOn", "false"));
        for flag in ["TwoOn","ThreeOn","FourOn","FiveOn"] {
            assert!(region_flag(saved, &format!("DeadCity::Portal::{flag}"), "true"));
        }
        assert!(region_flag(saved, "DeadCity::Skulls::SkullMsg", "0"));
        let gone = saved["kept"]["deadcity"]["gone"].as_array().unwrap();
        assert!(gone.iter().any(|name| name == "skeleton17"));
        assert!(!gone.iter().any(|name| name == "skeleton16"));
        let states = saved["traps"]["states"].as_array().unwrap();
        assert_eq!(western_plate_rock(saved), western_plate_rock(&start));
        for portal in ["portrap5","portrp5b","portrap6"] {
            assert_eq!(states.iter().find(|trap| trap["name"] == portal).unwrap()["mask"], 4);
        }
    }
    let expected = json!({"stats":[120,85,27,11,2074],"level":12});
    assert_eq!(healed["journey"]["stats"], expected);
    assert_eq!(restored["journey"]["stats"], expected);
    assert_eq!(healed["view_flags"]["active"], false);
    assert_eq!(restored["view_flags"]["active"], false);
    assert!(!log(&play, "SkullReturnWellReload", "doors.log")
        .contains("KQStatsChangeRequestEvent 5 0 0 0 0 to Connor"));
    assert_eq!(fs::read(play.game.join("Options.cs")).unwrap(), play.options);
}

#[test]
#[ignore = "requires GOG assets, graphics and genuine KQ8_SKULL_RETURN_WELL_SLOT"]
fn healed_return_defeats_the_eastern_skull_archer_and_reloads() {
    let play = Play::new("earned-skull-eastern-archer");
    let source = earned_slot("KQ8_SKULL_RETURN_WELL_SLOT")
        .expect("set KQ8_SKULL_RETURN_WELL_SLOT to a genuine SkullReturnWellReload save");
    let start: Value = serde_json::from_slice(&fs::read(&source).unwrap()).unwrap();
    assert_eq!(start["label"], "SkullReturnWellReload");
    assert_eq!(start["world"], "DeadCity");
    assert_eq!(start["journey"]["stats"], json!({"stats":[120,85,27,11,2074],"level":12}));
    assert!(region_flag(&start, "DeadCity::Portal::FirstFive", "true"));
    assert!(region_flag(&start, "DeadCity::Portal::FiveOn", "true"));
    assert!(region_flag(&start, "DeadCity::Portal::SixOn", "false"));
    let (returned, chamber_slot) = if let Some(checkpoint) = earned_slot("KQ8_HEALED_SKULL_CHAMBER_SLOT") {
        let saved = prepare(&play, &checkpoint);
        assert_eq!(saved["label"], "HealedSkullChamber");
        (saved, 1)
    } else {
        prepare(&play, &source);
        let mut points = Vec::new();
        let mut from = [66544_f32,104638_f32];
        for to in [[66000_f32,104750_f32],[64000.,107000.],[64000.,110000.],[62500.,110436.]] {
            let steps = ((to[0]-from[0]).hypot(to[1]-from[1])/1800.).ceil().max(1.) as u32;
            for i in 1..=steps {
                let t = i as f32/steps as f32;
                points.push(json!({"name":format!("Return healed to the skull portal {}",points.len()+1),
                    "xy":[from[0]+t*(to[0]-from[0]),from[1]+t*(to[1]-from[1])],"radius":120,"run":false}));
            }
            from = to;
        }
        points.push(json!({"name":"Revisit the skull chamber without another portal award",
            "xy":[61253,110436],"radius":100,"run":false,
            "until_var":{"name":"DeadCity::Portal::SixOn","value":"true"}}));
        let path = play.root.join("healed-skull-return.json");
        fs::write(&path, serde_json::to_vec(&json!({"start":25,"landmarks":points})).unwrap()).unwrap();
        let (saved, viewer) = leg(&play, 1, "HealedSkullChamber", 500,
            &["--walk-route",path.to_str().unwrap()]);
        assert!(viewer.contains("walk-route at Revisit the skull chamber without another portal award"));
        assert!(log(&play, "HealedSkullChamber", "traps.log").contains("trap portrap5: On Connor"));
        assert!(!log(&play, "HealedSkullChamber", "doors.log")
            .contains("KQStatsChangeRequestEvent 0 0 0 0 4000 to Connor"));
        (saved, 2)
    };
    assert_eq!(returned["journey"]["stats"], start["journey"]["stats"]);
    assert!((returned["position"][0].as_f64().unwrap()-29021.).abs()<100.);
    assert!((returned["position"][1].as_f64().unwrap()-192412.).abs()<100.);
    assert_eq!(returned["view_flags"]["active"], false);
    let route = json!({"start":25,"landmarks":[
        {"name":"Cross the cleared south bank 1","xy":[31000,192650],"radius":100,"run":true},
        {"name":"Cross the cleared south bank 2","xy":[33300,192800],"radius":100,"run":true},
        {"name":"Cross the cleared south bank 3","xy":[35000,193100],"radius":100,"run":true},
        {"name":"Defeat the eastern skull-river archer","xy":[36250,193250],"radius":60,"run":false,
            "fight":"skeleton16","ranged":true}
    ]});
    let path = play.root.join("skull-eastern-archer.json");
    fs::write(&path, serde_json::to_vec(&route).unwrap()).unwrap();
    let (won, viewer) = leg(&play, chamber_slot, "SkullEasternArcher", 450,
        &["--walk-route",path.to_str().unwrap(),"--key","physical:F2,3","--key","left:IDCTL_INVBAR_LONG,4"]);
    assert!(viewer.contains("walk-route at Defeat the eastern skull-river archer"));
    assert!(viewer.lines().any(|line| line.contains("test --aim skeleton16 (camera through gameplay pixel")
        && line.contains("the aim pick meets character skeleton16")));
    let combat = log(&play, "SkullEasternArcher", "fight.log");
    assert!(combat.contains("skeleton16: hit by Connor, Projectile"));
    assert_eq!(combat.matches("skeleton16: its death ended (rule 32)").count(), 1);
    assert!(!combat.contains("test --swing skeleton16"));
    assert!(!combat.contains("skeleton17: its death ended (rule 32)"));
    let (restored, _) = leg(&play, chamber_slot+1, "SkullEasternArcherReload", 45, &[]);
    for saved in [&returned,&won,&restored] {
        assert_eq!(saved["journey"]["items"], start["journey"]["items"]);
        assert_eq!(saved["journey"]["flags"], start["journey"]["flags"]);
        for (flag,value) in [("FirstFive","true"),("FiveOn","false"),("SixOn","true")] {
            assert!(region_flag(saved, &format!("DeadCity::Portal::{flag}"), value));
        }
        assert_eq!(western_plate_rock(saved), western_plate_rock(&start));
    }
    for saved in [&won,&restored] {
        assert_eq!(saved["journey"]["stats"]["level"], 12);
        let stats = saved["journey"]["stats"]["stats"].as_array().unwrap();
        assert!((1..=120).contains(&stats[0].as_i64().unwrap()));
        assert_eq!(&stats[1..], json!([85,27,11,2474]).as_array().unwrap());
        for name in ["skeleton16","skeleton17"] {
            assert!(saved["kept"]["deadcity"]["gone"].as_array().unwrap().iter().any(|gone| gone == name));
        }
    }
    assert_eq!(won["journey"]["stats"], restored["journey"]["stats"]);
    let reload_combat = log(&play, "SkullEasternArcherReload", "fight.log");
    for name in ["skeleton16","skeleton17"] {
        assert!(!reload_combat.contains(&format!("{name}: its death ended (rule 32)")));
    }
    assert_eq!(fs::read(play.game.join("Options.cs")).unwrap(), play.options);
}

#[test]
#[ignore = "requires GOG assets, graphics and genuine KQ8_SKULL_RIVER_CROSSED_SLOT"]
fn earned_good_skull_and_its_shelf_replacement_survive_reload() {
    let play = Play::new("earned-good-skull");
    let source = earned_slot("KQ8_SKULL_RIVER_CROSSED_SLOT")
        .expect("set KQ8_SKULL_RIVER_CROSSED_SLOT to a genuine SkullRiverCrossedReload save");
    let start = prepare(&play, &source);
    assert_eq!(start["label"], "SkullRiverCrossedReload");
    assert_eq!(start["world"], "DeadCity");
    assert!(start["journey"]["hand"].is_null());
    assert!(region_flag(&start, "DeadCity::Reaper::metConnor", "4"));
    assert!(region_flag(&start, "DeadCity::Skulls::SkullMsg", "0"));
    assert!(region_flag(&start, "DeadCity::Skulls::StatHasGoodSkull", "false"));
    assert!(!start["journey"]["items"].as_array().unwrap().iter()
        .any(|item| item["kind"] == "INVITEM_GoodSkull" || item["kind"] == "INVITEM_BadSkull"));
    let points = json!([
        {"name":"Walk up the north bank slope","xy":[34000,202800],"radius":100,"run":false},
        {"name":"Follow the cleared north bank","xy":[32750,203250],"radius":100,"run":false},
        {"name":"Take the original good skull from the shelf",
            "xy":[31500,204500],"radius":140,"run":false,"aim":"skull.22"}
    ]);
    let path = play.root.join("good-skull.json");
    fs::write(&path, serde_json::to_vec(&json!({"start":25,"landmarks":points})).unwrap()).unwrap();
    let (taken, viewer) = leg(&play, 1, "GoodSkull", 300,
        &["--walk-route",path.to_str().unwrap()]);
    assert!(viewer.lines().any(|line| line.contains("test --aim skull.22 (camera through gameplay pixel")
        && line.contains("hits skull.22 first")));
    let events = log(&play, "GoodSkull", "doors.log").to_ascii_lowercase();
    assert!(events.contains("script gskull.cs skull.22 connoraction do do"));
    assert_eq!(events.matches("script gskull.cs skull.22 cue 1 0").count(), 1);
    let (restored, _) = leg(&play, 2, "GoodSkullReload", 45, &[]);
    let other_items = |saved: &Value| saved["journey"]["items"].as_array().unwrap().iter()
        .filter(|item| item["kind"] != "INVITEM_GoodSkull").cloned().collect::<Vec<_>>();
    let mut clicker_copy = None;
    for saved in [&taken, &restored] {
        assert!(carries_one(saved, "INVITEM_GoodSkull"));
        assert!(!saved["journey"]["items"].as_array().unwrap().iter()
            .any(|item| item["kind"] == "INVITEM_BadSkull"));
        assert_eq!(other_items(saved), start["journey"]["items"].as_array().unwrap().clone());
        for name in ["skeleton16","skeleton17"] {
            assert!(saved["kept"]["deadcity"]["gone"].as_array().unwrap().iter().any(|gone| gone == name));
        }
        for (flag,value) in [("FirstFive","true"),("FiveOn","false"),("SixOn","true")] {
            assert!(region_flag(saved, &format!("DeadCity::Portal::{flag}"), value));
        }
        assert_eq!(saved["journey"]["stats"], start["journey"]["stats"]);
        assert_eq!(saved["journey"]["flags"], start["journey"]["flags"]);
        assert!(region_flag(saved, "DeadCity::Skulls::SkullMsg", "1"));
        assert!(region_flag(saved, "DeadCity::Skulls::StatHasGoodSkull", "false"));
        assert!(saved["kept"]["deadcity"]["gone"].as_array().unwrap().iter().any(|name| name == "skull.22"));
        let vars = saved["kept"]["deadcity"]["vars"].as_array().unwrap();
        let clicker = vars.iter().find(|pair| pair[0] == "DeadCity::Skulls::ClickerName").unwrap()[1].as_str().unwrap();
        let copy = saved["kept"]["deadcity"]["object_copies"].as_array().unwrap().iter()
            .find(|copy| copy["name"] == clicker).unwrap();
        assert_eq!(copy["file"], "clicker.kq");
        assert_eq!(copy["placement"]["position"], json!([31583.,206637.,994.]));
        if let Some(first) = &clicker_copy { assert_eq!(copy, first); }
        else { clicker_copy = Some(copy.clone()); }
        assert_eq!(western_plate_rock(saved), western_plate_rock(&start));
    }
    assert_eq!(taken["journey"]["items"], restored["journey"]["items"]);
    assert!(!log(&play, "GoodSkullReload", "doors.log").to_ascii_lowercase()
        .contains("script gskull.cs skull.22 cue 1 0"));
    assert_eq!(fs::read(play.game.join("Options.cs")).unwrap(), play.options);
}
