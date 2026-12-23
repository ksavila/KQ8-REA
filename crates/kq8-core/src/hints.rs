//! Which button does what right now (M8, ours; docs/DESIGN.md "M8 button
//! hints"). Reads the game and changes nothing; the viewer draws it.
use crate::active::Active;
use crate::chest::ChestState;
use crate::connor_inventory::SLOT_TYPES;
use crate::door::DoorState;
use crate::gamepad::Button;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Ready,
    /// The button is right, but nothing is in reach yet.
    Waiting,
    /// A potion: too good to use by accident.
    Potion,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hint {
    pub button: Button,
    pub label: String,
    pub tone: Tone,
}

impl Hint {
    fn new(button: Button, label: impl Into<String>, tone: Tone) -> Self {
        Hint { button, label: label.into(), tone }
    }
}

/// The healing slots' names, in [`SLOT_TYPES`] order; the last four are
/// potions.
const SLOT_NAMES: [&str; SLOT_TYPES.len()] = [
    "Mushroom", "Crystal", "Sacred Water", "Elixir of Life",
    "Invulnerability Potion", "Strength Potion", "Clarity Potion", "Invisibility Potion",
];
const FIRST_POTION: usize = 4;

/// What Interact does to `target` with nothing in hand.
fn verb(a: &Active, target: &str) -> Option<&'static str> {
    let w = &a.world;
    Some(if w.conv_infos.iter().any(|f| f.partner().eq_ignore_ascii_case(target)) {
        "Talk"
    } else if w.items.index(target).is_some() {
        "Pick up"
    } else if let Some(i) = w.chest_index(target) {
        match w.chests[i].chest.state {
            ChestState::Closed => "Open",
            ChestState::Open => "Take",
            ChestState::Empty => return None,
        }
    } else if w.door_index(target).is_some_and(|i| matches!(w.doors[i].door.state, DoorState::Closed | DoorState::Closing)) {
        "Open"
    } else {
        "Interact"
    })
}

/// Beside the crosshair (rules 1-3): only for what the player aims at or has
/// taken in hand, never what to try next. `target`: what Interact would act on,
/// if it is in reach.
pub fn at_crosshair(a: &Active, target: Option<&str>) -> Vec<Hint> {
    let w = &a.world;
    let Some(held) = w.hand.as_ref().and_then(|h| w.items.get(h)) else {
        return target.and_then(|t| verb(a, t)).map(|v| Hint::new(Button::X, v, Tone::Ready)).into_iter().collect();
    };
    let category = w.items.kind(&held.kind).map_or("", |k| k.category.as_str());
    let refuses = target.is_some_and(|t| w.items.index(t).is_some() || w.chest_index(t).is_some());
    let mut hints = Vec::new();
    if category == crate::rope::ROPE_CATEGORY {
        hints.push(Hint::new(Button::X, "Use", Tone::Ready));
    } else if category == "Rock" {
        hints.push(Hint::new(Button::Rt, "Throw", Tone::Ready));
    } else if !refuses {
        let tone = if target.is_some() { Tone::Ready } else { Tone::Waiting };
        hints.push(Hint::new(Button::X, "Use", tone));
    }
    hints.push(Hint::new(Button::B, "Cancel", Tone::Ready));
    hints
}

/// What D-pad down uses (rule 4).
pub fn healing(slot: usize, count: i64) -> Hint {
    let tone = if slot >= FIRST_POTION { Tone::Potion } else { Tone::Ready };
    Hint::new(Button::Down, format!("{} x{count}", SLOT_NAMES[slot]), tone)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::controls::Action;
    use crate::gamepad::{effect, Effect, Place};
    use crate::item::Place as At;
    use crate::quest_items::tests::active;

    fn said(a: &Active, target: Option<&str>) -> Vec<(Button, String, Tone)> {
        at_crosshair(a, target).into_iter().map(|h| (h.button, h.label, h.tone)).collect()
    }

    #[test]
    fn every_hinted_button_does_what_its_hint_says() {
        let play = Place::Play { crosshair: true };
        assert_eq!(effect(Button::X, play, false), Some(Effect::Do(Action::Interact)));
        assert_eq!(effect(Button::Rt, play, false), Some(Effect::Click));
        assert_eq!(effect(Button::B, play, false), Some(Effect::OpenInventory));
        assert_eq!(effect(Button::Down, play, false), Some(Effect::Do(Action::UseHealing)));
    }

    #[test]
    fn the_item_in_use_decides_the_hint() {
        let (mut a, n) = active(&["KeepKey", "RopeAndHook", "Rock", "SilverCoins"]);
        let back = (Button::B, "Cancel".to_string(), Tone::Ready);
        assert!(said(&a, None).is_empty(), "nothing in hand, nothing to do");

        a.world.hand = Some(n[0].clone());
        assert_eq!(said(&a, None), [(Button::X, "Use".into(), Tone::Waiting), back.clone()]);
        assert_eq!(said(&a, Some("keepdrr"))[0], (Button::X, "Use".into(), Tone::Ready));
        let lying = a.world.items.make("Candle", 1, At::World { position: [0.0; 3], angles: [0.0; 3] }).unwrap().name.clone();
        assert_eq!(said(&a, Some(&lying)), [back.clone()], "things on the ground accept no item");

        a.world.hand = Some(n[1].clone());
        assert_eq!(said(&a, None), [(Button::X, "Use".into(), Tone::Ready), back.clone()]);
        a.world.hand = Some(n[2].clone());
        assert_eq!(said(&a, None), [(Button::Rt, "Throw".into(), Tone::Ready), back]);

        a.world.hand = None;
        assert_eq!(said(&a, Some(&lying)), [(Button::X, "Pick up".into(), Tone::Ready)]);
        a.world.rope.status = crate::rope::Status::Bottom;
        assert!(said(&a, None).is_empty(), "a rope place does not give away the rope");
    }

    #[test]
    fn potions_stand_out_from_healing_items() {
        assert_eq!(healing(0, 3), Hint { button: Button::Down, label: "Mushroom x3".into(), tone: Tone::Ready });
        let potions: Vec<usize> = (0..SLOT_TYPES.len()).filter(|k| healing(*k, 1).tone == Tone::Potion).collect();
        assert_eq!(potions.iter().map(|k| SLOT_TYPES[*k]).collect::<Vec<_>>(),
            ["INVITEM_Invulnerable", "INVITEM_Strength", "INVITEM_Clarity", "INVITEM_Invisible"]);
    }
}
