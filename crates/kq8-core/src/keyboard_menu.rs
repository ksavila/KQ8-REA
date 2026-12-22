//! The thirteen configurable controls in movekeys.kq and Movekey.gui.
use crate::{
    controls::{self, Keys},
    gui_draw::Canvas,
    main_menu::{Art, Key},
    menu_layout::Layout,
};
use kq8_data::kq_text;
use std::path::Path;

const ROWS: [&str; 13] = [
    "FORWARD",
    "BACK",
    "RIGHT",
    "LEFT",
    "RUN",
    "JUMP",
    "DRAW",
    "CTRCAMERA",
    "MAP",
    "MODIFY",
    "TGLCURS",
    "BTMBAR",
    "INVBAR",
];

/// The second page (M8, ours; docs/DESIGN.md "M8 modern controls" step 6).
/// It borrows the first rows' places from the original page.
const MODERN: [(&str, controls::Action); 8] = [
    ("Interact", controls::Action::Interact),
    ("Draw or Sheathe", controls::Action::DrawOrSheathe),
    ("Previous Healing", controls::Action::PreviousHealing),
    ("Next Healing", controls::Action::NextHealing),
    ("Use Healing Item", controls::Action::UseHealing),
    ("Previous Item", controls::Action::PreviousQuest),
    ("Next Item", controls::Action::NextQuest),
    ("Put Item Back", controls::Action::PutBack),
];

/// What a key is being chosen for: a row of `movekeys.kq`, or an action of
/// the player's own file.
#[derive(Clone, Copy, PartialEq)]
enum Slot {
    Row(usize),
    Own(controls::Action),
}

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

#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    None,
    Capture,
    Rejected,
    Bound(usize, u8),
    /// A key for an action outside movekeys.kq, now in `Screen::keys`.
    Assigned(controls::Action, u8),
    /// The other page; true: the modern keys.
    Page(bool),
    Back,
}

pub struct Screen {
    layout: Layout,
    /// The original page's, then the modern keys'.
    backgrounds: [Canvas; 2],
    /// The modern keys' page is shown.
    modern: bool,
    /// The page's rows, then the way back, then the tab to the other page.
    row: usize,
    pub capture: bool,
    rejected: bool,
    pub keys: Keys,
    /// The modern actions are in use, so the original page must not take
    /// their keys.
    pub modern_style: bool,
}

impl Screen {
    pub fn resize(&mut self, art: &Art) {
        self.layout.resize(art.size(), false);
        self.backgrounds = [false, true].map(|modern| Self::backdrop(&self.layout, art, modern));
    }

    fn backdrop(layout: &Layout, art: &Art, modern: bool) -> Canvas {
        let mut out = Canvas::new(layout.size[0], layout.size[1]);
        let mut draw = |name: &str, rect, caption| layout.draw(&mut out, art, name, name, rect, 0, caption);
        let rect = |name: &str| layout.controls[name].rect;
        draw("BACKGROUND", rect("BACKGROUND"), None);
        draw("TITLE", rect("TITLE"), modern.then_some("Modern Keys"));
        draw("TO_MAIN", rect("TO_MAIN"), None);
        for (i, row) in ROWS.iter().enumerate() {
            if !modern {
                draw(row, rect(row), None);
            } else if let Some((caption, _)) = MODERN.get(i) {
                draw(row, rect(row), Some(caption));
            }
        }
        if modern { draw("TITLE", Self::note_rect(layout), Some("Used with the Modern camera")); }
        draw(ROWS[0], Self::tab_rect(layout), Some(if modern { "Original Keys" } else { "Modern Keys" }));
        out
    }

    /// The tab ends where the keys' column does, beside the title.
    fn tab_rect(layout: &Layout) -> [i32; 4] {
        let [_, t, _, b] = layout.controls["TITLE"].rect;
        let [l, _, r, _] = layout.controls["FORWARD_VAL"].rect;
        [l + (r - l) / 3, t, r, b]
    }

    /// Under the modern page's last row.
    fn note_rect(layout: &Layout) -> [i32; 4] {
        let [l, _, _, t] = layout.controls[ROWS[MODERN.len()]].rect;
        let [_, _, r, _] = layout.controls["FORWARD_VAL"].rect;
        [l, t, r, layout.controls[ROWS[MODERN.len() + 1]].rect[3]]
    }

    fn rows(&self) -> usize { if self.modern { MODERN.len() } else { ROWS.len() } }

    fn row_rect(&self, row: usize) -> [i32; 4] {
        match row.checked_sub(self.rows()) {
            None => self.layout.controls[ROWS[row]].rect,
            Some(0) => self.layout.controls["TO_MAIN"].rect,
            Some(_) => Self::tab_rect(&self.layout),
        }
    }

    fn slot(&self, row: usize) -> Slot {
        if !self.modern { return Slot::Row(row); }
        let action = MODERN[row].1;
        action.original_row().map_or(Slot::Own(action), Slot::Row)
    }

    /// Another action already has key `v`.
    fn taken(&self, v: u8, bindings: &Bindings) -> bool {
        let me = self.slot(self.row);
        bindings.0.iter().enumerate().any(|(i, k)| *k == v && Slot::Row(i) != me)
            || ((self.modern || self.modern_style) && MODERN.iter().any(|(_, a)|
                a.original_row().is_none() && Slot::Own(*a) != me && self.keys.key(*a, bindings) == Some(v)))
    }

    fn switch_page(&mut self) -> Action {
        self.modern = !self.modern;
        self.row = self.rows() + 1;
        Action::Page(self.modern)
    }

    pub fn open(path: &Path, art: &Art) -> Result<Self, String> {
        let mut layout = Layout::read(path, "movekey.gui", "IDCTL_MOVEKEYS_")?;
        layout.resize(art.size(), false);
        for name in ["BACKGROUND", "TITLE", "TO_MAIN", "CURS1", "CURS2"]
            .into_iter()
            .map(str::to_owned)
            .chain(
                ROWS.iter()
                    .flat_map(|r| [r.to_string(), format!("{r}_VAL")]),
            )
        {
            if !layout.controls.contains_key(&name) {
                return Err(format!("movekey.gui lacks {name}"));
            }
        }
        Ok(Self {
            backgrounds: [false, true].map(|modern| Self::backdrop(&layout, art, modern)),
            layout,
            modern: false,
            row: 0,
            capture: false,
            rejected: false,
            keys: Keys::default(),
            modern_style: false,
        })
    }

    pub fn input(&mut self, key: Key, bindings: &mut Bindings) -> Action {
        if self.capture {
            if key == Key::Escape {
                self.capture = false;
                self.rejected = false;
                return Action::None;
            }
            let Key::Physical(v) = key else {
                return Action::None;
            };
            // These keys already operate the game outside the configurable rows
            // (Camera.sae, Connor.sae and interface.md, rules 14, 17 and 40).
            // movekeys.kq has no names for the comma and period keys.
            let slot = self.slot(self.row);
            let named = match slot { Slot::Row(_) => keyword(v), Slot::Own(_) => controls::key_word(v) };
            if named.is_none()
                || matches!(v, 33 | 34 | 49..=56 | 112 | 113 | 122)
                || self.taken(v, bindings)
            {
                self.rejected = true;
                return Action::Rejected;
            }
            self.capture = false;
            self.rejected = false;
            return match slot {
                Slot::Row(row) => { bindings.0[row] = v; Action::Bound(row, v) }
                Slot::Own(action) => { self.keys.set(action, v); Action::Assigned(action, v) }
            };
        }
        let places = self.rows() + 2;
        match key {
            Key::Escape => return Action::Back,
            Key::Up => self.row = (self.row + places - 1) % places,
            Key::Down | Key::Tab => self.row = (self.row + 1) % places,
            Key::Click(x, y) => {
                let inside = |[l, t, r, b]: [i32; 4]| (l..r).contains(&x) && (t..b).contains(&y);
                let hit = |key: &str| inside(self.layout.controls[key].rect);
                if hit("TO_MAIN") {
                    return Action::Back;
                }
                if inside(Self::tab_rect(&self.layout)) {
                    return self.switch_page();
                }
                let Some(i) = ROWS[..self.rows()]
                    .iter()
                    .position(|key| hit(key) || hit(&format!("{key}_VAL")))
                else {
                    return Action::None;
                };
                self.row = i;
                self.capture = true;
                return Action::Capture;
            }
            Key::Enter if self.row == self.rows() => return Action::Back,
            Key::Enter if self.row > self.rows() => return self.switch_page(),
            Key::Enter => {
                self.capture = true;
                return Action::Capture;
            }
            _ => {}
        }
        Action::None
    }

    fn key_text(&self, row: usize, bindings: &Bindings, label: impl FnMut(u8) -> Option<String>) -> String {
        let action = match self.slot(row) {
            Slot::Row(row) => return localized_key(bindings.0[row], label),
            Slot::Own(action) => action,
        };
        let key = self.keys.key(action, bindings).map(|k| controls::key_label(k, label));
        match (action.default_key(), key) {
            (None, Some(key)) => format!("Mouse Wheel, {key}"),
            (None, None) => "Mouse Wheel".into(),
            (Some(_), key) => key.unwrap_or_else(|| "None".into()),
        }
    }

    pub fn render(&self, bindings: &Bindings, art: &Art, frame: usize) -> Canvas {
        let mut out = self.backgrounds[usize::from(self.modern)].clone();
        for (i, row) in ROWS[..self.rows()].iter().enumerate() {
            let key = format!("{row}_VAL");
            let text = if i == self.row && self.capture {
                art.label(if self.rejected { 67 } else { 112 }).to_owned()
            } else {
                self.key_text(i, bindings, |label| Some(art.label(label).to_owned()))
            };
            self.layout.draw(
                &mut out,
                art,
                &key,
                &key,
                self.layout.controls[&key].rect,
                0,
                Some(&text),
            );
        }
        let [_, t, _, b] = self.row_rect(self.row);
        for name in ["CURS1", "CURS2"] {
            let [l, top, r, bottom] = self.layout.controls[name].rect;
            let h = bottom - top;
            let y = (t + b - h) / 2;
            self.layout
                .draw(&mut out, art, name, name, [l, y, r, y + h], frame, None);
        }
        out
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

    #[test]
    #[ignore = "requires the installed original Keyboard menu and message catalogue"]
    fn the_modern_page_assigns_its_own_keys_and_fits_at_both_sizes() {
        let path = std::env::var_os("KQ8_GAME_DIR").unwrap();
        let path = Path::new(&path);
        let mut art = Art::open(path).unwrap();
        for high in [false, true] {
            art.resize(high);
            let mut bindings = Bindings::modern_default();
            let mut page = Screen::open(path, &art).unwrap();
            page.modern_style = true;
            let middle = |[l, t, r, b]: [i32; 4]| Key::Click((l + r) / 2, (t + b) / 2);
            // The tab, the title and the note don't run into each other.
            let font = |key: &str| &page.layout.fonts[&page.layout.controls[key].text.unwrap().font];
            let tab = Screen::tab_rect(&page.layout);
            for (title, other) in [("Keyboard", "Modern Keys"), ("Modern Keys", "Original Keys")] {
                let [l, _, r, _] = page.layout.controls["TITLE"].rect;
                let title_end = (l + r + crate::gui_draw::text_width(font("TITLE"), title)) / 2;
                let tab_start = tab[2] - crate::gui_draw::text_width(font("FORWARD"), other);
                println!("{high}: {title} ends at {title_end}, {other} starts at {tab_start}");
                assert!(title_end + 10 < tab_start && tab[0] <= tab_start);
            }
            let note = Screen::note_rect(&page.layout);
            assert!(crate::gui_draw::text_width(font("TITLE"), "Used with the Modern camera") < note[2] - note[0]);
            assert!(note[1] >= page.row_rect(MODERN.len() - 1)[3] && note[3] <= page.layout.controls["TO_MAIN"].rect[1]);
            for (caption, _) in MODERN {
                let [l, _, r, _] = page.layout.controls[ROWS[0]].rect;
                assert!(crate::gui_draw::text_width(font("FORWARD"), caption) <= r - l, "{caption}");
            }

            let original = page.render(&bindings, &art, 0);
            // On the original page a modern action's key is refused.
            page.input(middle(page.row_rect(4)), &mut bindings);
            assert_eq!(page.input(Key::Physical(b'F'), &mut bindings), Action::Rejected);
            page.input(Key::Escape, &mut bindings);
            // Up from the first row reaches the tab.
            page.row = 0;
            page.input(Key::Up, &mut bindings);
            assert_eq!(page.input(Key::Enter, &mut bindings), Action::Page(true));
            assert_ne!(original.rgba, page.render(&bindings, &art, 0).rgba);
            let text = |page: &Screen, bindings: &Bindings| -> Vec<String> {
                (0..MODERN.len()).map(|i| page.key_text(i, bindings, |_| None)).collect()
            };
            assert_eq!(text(&page, &bindings), ["E", "F", "Comma", "Period", "V", "Mouse Wheel", "Mouse Wheel", "X"]);
            let mut assign = |page: &mut Screen, row: usize, key: u8| {
                assert_eq!(page.input(middle(page.row_rect(row)), &mut bindings), Action::Capture);
                let done = page.input(Key::Physical(key), &mut bindings);
                page.input(Key::Escape, &mut bindings);
                (done, bindings)
            };
            assert_eq!(assign(&mut page, 1, b'W').0, Action::Rejected, "an original action's key");
            assert_eq!(assign(&mut page, 1, b'V').0, Action::Rejected, "another modern action's key");
            assert_eq!(assign(&mut page, 1, b'1').0, Action::Rejected, "a slot's own key");
            assert_eq!(assign(&mut page, 1, b'T').0, Action::Assigned(controls::Action::DrawOrSheathe, b'T'));
            assert_eq!(assign(&mut page, 2, b'F').0, Action::Assigned(controls::Action::PreviousHealing, b'F'), "F is free now");
            assert_eq!(assign(&mut page, 6, b'J').0, Action::Assigned(controls::Action::NextQuest, b'J'));
            let (done, after) = assign(&mut page, 0, b'G');
            assert_eq!((done, after.0[10]), (Action::Bound(10, b'G'), b'G'), "Interact is the original's Toggle Cursor");
            assert_eq!(text(&page, &after), ["G", "T", "F", "Period", "V", "Mouse Wheel", "Mouse Wheel, J", "X"]);
            assert_eq!(page.input(middle(Screen::tab_rect(&page.layout)), &mut bindings), Action::Page(false));
            bindings = Bindings::modern_default();
            assert_eq!(page.render(&bindings, &art, 0).rgba[..], {
                let mut fresh = Screen::open(path, &art).unwrap();
                fresh.row = page.row;
                fresh.render(&bindings, &art, 0).rgba
            }[..], "the original page is as before");
            page.row = page.rows();
            assert_eq!(page.input(Key::Enter, &mut bindings), Action::Back);
        }
    }

    #[test]
    #[ignore = "requires the installed original Keyboard menu and message catalogue"]
    fn all_original_rows_capture_and_localize_keys_and_reject_duplicates() {
        let path = std::env::var_os("KQ8_GAME_DIR").unwrap();
        let dir = Path::new(&path);
        let file = kq8_data::GameDir::open(dir)
            .unwrap()
            .find("movekeys.kq")
            .unwrap();
        let template = std::fs::read_to_string(file).unwrap();
        let mut bindings = Bindings::read(template.as_bytes()).unwrap();
        let art = Art::open(dir).unwrap();
        let mut page = Screen::open(dir, &art).unwrap();
        let original = page.render(&bindings, &art, 0);
        assert_ne!(original.rgba, page.render(&bindings, &art, 1).rgba);
        assert_eq!(original.rgba, page.render(&bindings, &art, 16).rgba);
        assert!(!art.label(67).is_empty() && !art.label(112).is_empty());
        for i in 0..ROWS.len() {
            let [l, t, _, _] = page.layout.controls[ROWS[i]].rect;
            assert_eq!(
                page.input(Key::Click(l + 1, t + 1), &mut bindings),
                Action::Capture
            );
            let prompted = page.render(&bindings, &art, 0);
            let other = bindings.0[(i + 1) % ROWS.len()];
            assert_eq!(
                page.input(Key::Physical(other), &mut bindings),
                Action::Rejected
            );
            assert_ne!(prompted.rgba, page.render(&bindings, &art, 0).rgba);
            let code = b'A' + i as u8;
            assert_eq!(
                page.input(Key::Physical(code), &mut bindings),
                Action::Bound(i, code)
            );
        }
        let written = bindings.file(&template);
        assert_eq!(Bindings::read(written.as_bytes()), Some(bindings));
        assert!(written.contains("KeyName0=A") && written.contains("KeyWord0=a"));
        assert_eq!(page.input(Key::Down, &mut bindings), Action::None);
        assert_eq!(page.input(Key::Enter, &mut bindings), Action::Back);
    }
}
