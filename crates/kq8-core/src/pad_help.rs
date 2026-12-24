//! The help popups' texts for a player with a gamepad (M8, ours;
//! docs/DESIGN.md "M8 help texts for the gamepad"). The wording is ours; the
//! original's texts are read from the player's own game.

use crate::controls::Action;
use crate::gamepad::{self, effect, Button, Effect, Inventory, MenuKey, Place, FIRST_PERSON};

/// The button that causes `wanted` in `place`, as the texts show it.
fn named(place: Place, wanted: Effect) -> String {
    let button = Button::ALL.into_iter().find(|b| effect(*b, place, false) == Some(wanted));
    format!("[{}]", button.map_or("?", Button::label))
}

/// What popup `case` (`500.MSG`) says instead of the original's text;
/// `None`: the original's names no key or click, so it stays. `modern`: the
/// camera style.
pub fn text(case: u8, modern: bool) -> Option<String> {
    let play = |wanted| named(Place::Play { crosshair: modern }, wanted);
    let row = |row| play(Effect::Row(row));
    let bars = |wanted| named(Place::Inventory { crosshair: modern }, Effect::Inventory(wanted));
    let (jump, run, centre, map) = (row(gamepad::JUMP), row(gamepad::RUN), row(gamepad::CENTRE), row(gamepad::MAP));
    let inventory = play(Effect::OpenInventory);
    let (take, describe) = (bars(Inventory::Use), bars(Inventory::Describe));
    let act = play(if modern { Effect::Do(Action::Interact) } else { Effect::InteractClick });
    let attack = play(Effect::Click);
    let swap = row(gamepad::SWAP_WEAPON);
    let first_person = format!("[{}]", FIRST_PERSON.label());
    // Without the crosshair a click lands in the middle of the view.
    let aim = if modern { "aim at" } else { "face" };
    Some(match case {
        127 if modern => format!("CAMERA: The right stick looks around Connor. Press {centre} to bring the view back behind him."),
        127 => format!("CAMERA: Press {centre} to bring the view back behind Connor. Press {first_person} twice quickly for first person; there the right stick looks around."),
        128 => format!("ROPE AND HOOK: Near a climbable place a rope and hook icon shows in the lower-right corner, with an arrow for up or down. Press {inventory}, pick the rope with the D-pad and {take}, then {aim} the place and press {act}."),
        131 if modern => format!(
            "HEALTH ITEMS: Mushrooms, crystals and potions, for example. {} and {} choose one, {} uses it. In the inventory, {inventory}, {describe} describes an item and {take} uses it.",
            play(Effect::Do(Action::PreviousHealing)), play(Effect::Do(Action::NextHealing)), play(Effect::Do(Action::UseHealing))),
        131 => format!("HEALTH ITEMS: Mushrooms, crystals and potions, for example. Press {inventory} and choose one with the D-pad. {describe} describes it and {take} uses it."),
        132 => format!("INVENTORY: Press {inventory} and choose an item with the D-pad. {describe} describes it and {take} takes it in hand. Then {aim} an object or character and press {act} to use it there. {inventory} puts it back."),
        133 => format!("JUMPING: Press {jump} to make Connor jump."),
        134 => format!("RUNNING JUMP: No jump goes farther. Run with the left stick, then press {jump}. {run} switches between walking and running."),
        135 if modern => format!("BACK FLIP: With a weapon out, pull the left stick back so that Connor backs away, then press {jump}."),
        135 => format!("BACK FLIP: Pull the left stick back so that Connor walks backward, then press {jump}."),
        139 if modern => "CAMERA TILT: Push the right stick up or down to tilt the view.".into(),
        139 => format!("CAMERA TILT: In first person, {first_person} twice quickly, push the right stick up or down to tilt the view."),
        140 if modern => format!("COMBAT: {} draws a weapon or puts it away, {swap} switches to another one. Aim at your opponent and press {attack} to attack.", play(Effect::Do(Action::DrawOrSheathe))),
        140 => format!("COMBAT: Press {swap} to switch weapons, or choose one in the inventory, {inventory}. Face your opponent and press {attack} to attack."),
        141 if modern => format!("MOVING CONNOR: He walks the way you push the left stick. {run} switches between walking and running."),
        141 => format!("MOVING CONNOR: The left stick walks him forward and backward and turns him, also both at once. {run} switches between walking and running."),
        143 => format!("SAVING: Save often. {} opens the Main Menu; choose \"Save\" there.", play(Effect::Key(MenuKey::Escape))),
        144 => format!("To look at something or pick it up, {aim} it and press {act}. This works with a weapon out too."),
        145 => format!("ROPE AND HOOK: Your rope can be used in some places. Take it in hand in the inventory, {inventory}, {aim} the wall and press {act}. On the rope, the left stick climbs up and down."),
        149 => format!("USING THINGS: You need not put your weapon away. {} something and press {act}.", if modern { "Aim at" } else { "Face" }),
        151 => format!(
            "TELEPORTING: Stand on the magical pad and open your map with {map}. {} and {} turn to a world where you have found another teleporter. Point at the teleport button with the left stick and press {}.",
            named(Place::Map, Effect::MapPage(-1)), named(Place::Map, Effect::MapPage(1)), named(Place::Map, Effect::Click)),
        153 => format!("MAP: Once you have the magic map, {map} opens and closes it. There the right stick moves it, [{}] zooms in and [{}] zooms out.", Button::Rt.label(), Button::Lt.label()),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::portal::popup_lines;
    use crate::starting_help::CATALOG;

    #[test]
    fn every_text_fits_the_popup_and_names_only_real_buttons() {
        for modern in [false, true] {
            for text in CATALOG.into_iter().filter_map(|case| text(case, modern)) {
                let lines = popup_lines(&text);
                assert!(lines.iter().all(|l| l.chars().count() <= 38), "{lines:?}");
                assert_eq!(lines.join(" "), text, "nothing is cut off");
                for name in text.split('[').skip(1).map(|s| s.split(']').next().unwrap()) {
                    assert!(Button::ALL.iter().any(|b| b.label() == name), "{name:?} in {text:?}");
                }
                for word in ["click", "mouse", "key", "arrow keys", "^"] { assert!(!text.contains(word), "{word:?} in {text:?}"); }
            }
        }
    }

    #[test]
    fn the_buttons_are_those_of_the_gamepads_table() {
        let has = |case, modern, names: &[&str]| {
            let text = text(case, modern).unwrap();
            for name in names { assert!(text.contains(&format!("[{name}]")), "{name} in {text:?}"); }
        };
        has(127, true, &["R3"]);
        has(131, true, &["LB", "RB", "D-pad Down", "B", "X", "A"]);
        has(133, true, &["A"]);
        has(140, true, &["Y", "D-pad Up", "RT"]);
        has(143, false, &["Start"]);
        has(144, true, &["X"]);
        has(151, true, &["View", "LB", "RB", "A"]);
        // The Classic style has no drawing and no healing selection.
        assert!(!text(140, false).unwrap().contains("[Y]") && !text(131, false).unwrap().contains("[LB]"));
        for case in [129, 130, 136, 137, 138, 142, 146, 150] { assert_eq!(text(case, true), None, "case {case} names no input"); }
    }
}
