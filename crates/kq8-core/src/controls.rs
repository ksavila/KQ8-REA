//! Named player actions beyond the thirteen keys of `movekeys.kq` (M8;
//! docs/DESIGN.md "M8 modern controls"). The game asks whether an action
//! happened, not which key caused it, so a gamepad can cause the same ones.

use crate::keyboard_menu::Bindings;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Out: put the weapon away. Nothing out: draw the one put away last.
    DrawOrSheathe,
    /// Act on the crosshair target, weapon out or not, with the item in use.
    Interact,
    /// Select the healing item before or after the selected one.
    PreviousHealing,
    NextHealing,
    /// Use the selected healing item.
    UseHealing,
    /// Choose the item in use: a quest item, coins, rocks, the rope or none.
    PreviousQuest,
    NextQuest,
    /// Put the item in use back.
    PutBack,
}

/// Windows key numbers for , and . (not among the keys `movekeys.kq` takes).
pub const COMMA: u8 = 188;
pub const PERIOD: u8 = 190;

/// A key's name in the log and in `--key physical:NAME`.
pub fn key_word(key: u8) -> Option<String> {
    match key {
        COMMA => Some("comma".into()),
        PERIOD => Some("period".into()),
        _ => crate::keyboard_menu::keyword(key),
    }
}

pub fn key_named(word: &str) -> Option<u8> {
    [COMMA, PERIOD].into_iter().find(|k| key_word(*k).is_some_and(|w| w.eq_ignore_ascii_case(word)))
        .or_else(|| crate::keyboard_menu::virtual_key(word))
}

/// What a key is called on the Modern Keys page, where the original's
/// message file has no name for it.
pub fn key_label(key: u8, label: impl FnMut(u8) -> Option<String>) -> String {
    match key {
        COMMA => "Comma".into(),
        PERIOD => "Period".into(),
        _ => crate::keyboard_menu::localized_key(key, label),
    }
}

/// The player's keys for the actions that are not in `movekeys.kq`, in
/// [`Action::ALL`] order. `None`: none, or the mouse wheel alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Keys([Option<u8>; Action::ALL.len()]);

impl Default for Keys {
    fn default() -> Self {
        Keys(Action::ALL.map(|a| a.default_key().filter(|_| a.original_row().is_none())))
    }
}

impl Keys {
    /// The key that works now. A key of the thirteen original actions stays
    /// theirs, and one key does one thing: the first action listed.
    pub fn key(&self, action: Action, original: &Bindings) -> Option<u8> {
        if let Some(row) = action.original_row() { return Some(original.0[row]); }
        let key = self.0[action as usize]?;
        let earlier = self.0[..action as usize].contains(&Some(key));
        (!earlier && !original.0.contains(&key)).then_some(key)
    }

    pub fn set(&mut self, action: Action, key: u8) {
        if action.original_row().is_none() { self.0[action as usize] = Some(key); }
    }

    /// For the player's file: each action's name and its key's name.
    pub fn words(&self) -> std::collections::BTreeMap<String, String> {
        Action::ALL.into_iter().filter_map(|a| Some((a.name().to_string(), key_word(self.0[a as usize]?)?))).collect()
    }

    /// An action the file leaves out or names no known key for keeps its default.
    pub fn from_words(words: &std::collections::BTreeMap<String, String>) -> Self {
        let mut keys = Self::default();
        for action in Action::ALL {
            if let Some(key) = words.get(action.name()).and_then(|w| key_named(w)) { keys.set(action, key); }
        }
        keys
    }
}

impl Action {
    pub const ALL: [Action; 8] = [
        Action::DrawOrSheathe,
        Action::Interact,
        Action::PreviousHealing,
        Action::NextHealing,
        Action::UseHealing,
        Action::PreviousQuest,
        Action::NextQuest,
        Action::PutBack,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Action::DrawOrSheathe => "draw or sheathe",
            Action::Interact => "interact",
            Action::PreviousHealing => "previous healing item",
            Action::NextHealing => "next healing item",
            Action::UseHealing => "use healing item",
            Action::PreviousQuest => "previous quest item",
            Action::NextQuest => "next quest item",
            Action::PutBack => "put the item back",
        }
    }

    /// The Windows key number, as in `movekeys.kq`; `None`: the mouse
    /// wheel's (up is previous, down is next).
    pub fn default_key(self) -> Option<u8> {
        Some(match self {
            Action::DrawOrSheathe => b'F',
            Action::Interact => b'E',
            Action::PreviousHealing => COMMA,
            Action::NextHealing => PERIOD,
            Action::UseHealing => b'V',
            Action::PutBack => b'X',
            Action::PreviousQuest | Action::NextQuest => return None,
        })
    }

    /// The row of `movekeys.kq` whose key this action takes over, with any
    /// remap. Interact: the original's hold-to-interact key (TGLCURS).
    pub fn original_row(self) -> Option<usize> {
        match self {
            Action::Interact => Some(10),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_players_keys_survive_their_file_and_never_share_a_key() {
        let original = Bindings::modern_default();
        let mut keys = Keys::default();
        for action in Action::ALL { assert_eq!(keys.key(action, &original), action.default_key(), "{action:?}"); }
        keys.set(Action::NextQuest, b'J');
        keys.set(Action::UseHealing, COMMA);
        assert_eq!(Keys::from_words(&keys.words()), keys);
        assert_eq!(keys.key(Action::NextQuest, &original), Some(b'J'));
        assert_eq!(keys.key(Action::UseHealing, &original), None, "comma already selects");
        keys.set(Action::PutBack, b'W');
        assert_eq!(keys.key(Action::PutBack, &original), None, "W walks");
        let odd = [("use healing item", "nonsense"), ("unknown", "k")].map(|(a, b)| (a.to_string(), b.to_string()));
        assert_eq!(Keys::from_words(&odd.into()), Keys::default());
    }

    #[test]
    fn default_keys_are_known_and_free_or_their_own_row() {
        let taken = Bindings::modern_default().0;
        for action in Action::ALL {
            let Some(key) = action.default_key() else { continue };
            assert_eq!(key_word(key).and_then(|w| key_named(&w)), Some(key), "{action:?}");
            assert_eq!(taken.iter().position(|k| *k == key), action.original_row(), "{action:?}");
            assert_eq!(Action::ALL.iter().filter(|a| a.default_key() == Some(key)).count(), 1);
        }
    }
}
