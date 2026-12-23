//! The thirteen configurable keys in movekeys.kq. Their page is `controls_menu`.
use kq8_data::kq_text;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bindings(pub [u8; 13]);

impl Default for Bindings {
    fn default() -> Self {
        Self([38, 40, 39, 37, 35, 45, 46, 36, 9, 16, 17, 18, 32])
    }
}

impl Bindings {
    /// Viewer defaults. The original key order remains in `Default` for
    /// translating each action back to the GOG game's logical key.
    pub fn modern_default() -> Self {
        Self([
            b'W', b'S', b'D', b'A', b'R', 32, b'Q', b'C', 9, 16, b'E', 18, b'Z',
        ])
    }
}

// Special keys use the localized names in 500.MSG. Printable keys have
// their own key name, as distinct from a numbered message in KeyName<n>.
fn special(v: u8) -> Option<(u8, &'static str)> {
    Some(match v {
        8 => (107, "backspace"),
        9 => (93, "tab"),
        13 => (108, "enter"),
        16 => (89, "shift"),
        17 => (90, "control"),
        18 => (106, "alt"),
        32 => (91, "space"),
        33 => (87, "prior"),
        34 => (88, "next"),
        35 => (80, "end"),
        36 => (92, "home"),
        37 => (83, "left"),
        38 => (84, "up"),
        39 => (81, "right"),
        40 => (85, "down"),
        45 => (82, "insert"),
        46 => (86, "delete"),
        112..=123 => (
            94 + v - 112,
            [
                "f1", "f2", "f3", "f4", "f5", "f6", "f7", "f8", "f9", "f10", "f11", "f12",
            ][(v - 112) as usize],
        ),
        _ => return None,
    })
}

/// KeyName uses a localized 500.MSG label for named keys, and the
/// printable key itself for a letter or digit.
pub fn localized_key(code: u8, mut label: impl FnMut(u8) -> Option<String>) -> String {
    if let Some((case, _)) = special(code) {
        return label(case).unwrap_or_default();
    }
    if code.is_ascii_graphic() {
        char::from(code).to_string()
    } else {
        String::new()
    }
}

pub fn keyword(v: u8) -> Option<String> {
    if v.is_ascii_uppercase() || v.is_ascii_digit() {
        Some(char::from(v).to_ascii_lowercase().to_string())
    } else {
        special(v).map(|(_, s)| s.to_owned())
    }
}

pub fn virtual_key(word: &str) -> Option<u8> {
    (0..=123).find(|&v| keyword(v).is_some_and(|s| s.eq_ignore_ascii_case(word)))
}

impl Bindings {
    pub fn read(bytes: &[u8]) -> Option<Self> {
        let sections = kq_text::parse(bytes);
        let section = sections
            .iter()
            .find(|s| s.name.eq_ignore_ascii_case("MovekeysScreen"))?;
        let mut keys = [0; 13];
        for i in 0..keys.len() {
            let n = section.get(&format!("KeyChar{i}"))?.parse().ok()?;
            if keyword(n).is_none() || keys[..i].contains(&n) {
                return None;
            }
            keys[i] = n;
        }
        Some(Self(keys))
    }

    pub fn file(&self, template: &str) -> String {
        let mut lines = Vec::new();
        for line in template.lines() {
            let mut new = line.to_owned();
            if let Some((key, _)) = line.split_once('=') {
                let key = key.trim().to_ascii_lowercase();
                for (prefix, kind) in [("keychar", 0), ("keyname", 1), ("keyword", 2)] {
                    let Some(row) = key
                        .strip_prefix(prefix)
                        .and_then(|s| s.parse::<usize>().ok())
                    else {
                        continue;
                    };
                    if let Some(&v) = self.0.get(row) {
                        let value = match kind {
                            0 => v.to_string(),
                            1 => special(v)
                                .map(|(id, _)| format!("#{id}"))
                                .unwrap_or_else(|| char::from(v).to_string()),
                            _ => keyword(v).unwrap(),
                        };
                        new = format!("{}={value}", line.split_once('=').unwrap().0);
                    }
                }
            }
            lines.push(new);
        }
        lines.push(String::new());
        lines.join("\r\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modern_defaults_cover_all_actions_without_duplicate_keys() {
        let keys = Bindings::modern_default().0;
        assert_eq!(
            keys,
            [b'W', b'S', b'D', b'A', b'R', 32, b'Q', b'C', 9, 16, b'E', 18, b'Z']
        );
        for (row, key) in keys.iter().enumerate() {
            assert!(keyword(*key).is_some(), "row {row} has an invalid key");
            assert_eq!(
                keys.iter().filter(|other| *other == key).count(),
                1,
                "row {row} duplicates a key"
            );
        }
    }

    #[test]
    fn named_and_printable_keys_have_distinct_numbers() {
        for code in 0..=123 {
            if let Some(word) = keyword(code) {
                assert_eq!(virtual_key(&word), Some(code));
            }
        }
        assert_eq!(virtual_key("F1"), Some(112));
        assert_eq!(virtual_key("p"), Some(80));
    }
}
