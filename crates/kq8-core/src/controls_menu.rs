//! Options > Controls (M8, ours; docs/DESIGN.md "M8 one Controls page"): a
//! tab with the keys and one with the gamepad's buttons. Drawn with the
//! original Keyboard page's captions, fonts and prompts (Movekey.gui) and the
//! Options page's slider.
use crate::{
    controls::{self, Keys},
    gamepad::{self, Effect},
    gui_draw::Canvas,
    keyboard_menu::{keyword, localized_key, Bindings},
    main_menu::{Art, Key},
    menu_layout::Layout,
    mouse_menu::{MouseSettings, MAX_PERCENT, MIN_PERCENT, STEP_PERCENT},
};
use std::path::Path;

/// The rows of `movekeys.kq`, by their captions' names in Movekey.gui.
const ORIGINAL: [&str; 13] = [
    "FORWARD", "BACK", "RIGHT", "LEFT", "RUN", "JUMP", "DRAW", "CTRCAMERA", "MAP", "MODIFY", "TGLCURS", "BTMBAR",
    "INVBAR",
];

/// What a key is chosen for: a row of `movekeys.kq`, or an action of the
/// player's own file.
#[derive(Clone, Copy, PartialEq)]
enum Slot {
    Row(usize),
    Own(controls::Action),
}

/// A caption (`None`: the original's) and what the row is for.
type TableRow = (Option<&'static str>, Slot);

const CLASSIC: [TableRow; 13] = {
    let mut rows = [(None, Slot::Row(0)); 13];
    let mut i = 0;
    while i < rows.len() {
        rows[i] = (None, Slot::Row(i));
        i += 1;
    }
    rows
};

const MODERN: [TableRow; 20] = [
    (None, Slot::Row(0)),
    (None, Slot::Row(1)),
    (None, Slot::Row(2)),
    (None, Slot::Row(3)),
    (None, Slot::Row(4)),
    (None, Slot::Row(5)),
    // The original's Toggle Cursor.
    (Some("Interact"), Slot::Row(gamepad::HOLD_TO_INTERACT)),
    (Some("Draw or Sheathe"), Slot::Own(controls::Action::DrawOrSheathe)),
    (None, Slot::Row(6)),
    (None, Slot::Row(11)),
    (None, Slot::Row(9)),
    (Some("Previous Healing"), Slot::Own(controls::Action::PreviousHealing)),
    (Some("Next Healing"), Slot::Own(controls::Action::NextHealing)),
    (Some("Use Healing Item"), Slot::Own(controls::Action::UseHealing)),
    (Some("Previous Item"), Slot::Own(controls::Action::PreviousQuest)),
    (Some("Next Item"), Slot::Own(controls::Action::NextQuest)),
    (Some("Put Item Back"), Slot::Own(controls::Action::PutBack)),
    (None, Slot::Row(7)),
    (None, Slot::Row(8)),
    (None, Slot::Row(12)),
];

#[derive(Clone, Copy)]
enum Caption {
    Original(usize),
    Ours(&'static str),
}

#[derive(Clone, Copy)]
enum Pad {
    Stick(&'static str),
    Button(Effect),
    /// Two quick presses.
    Twice(gamepad::Button),
    /// The buttons for the item before and the one after.
    Pair(Effect, Effect),
}

const CLASSIC_PAD: [(Caption, Pad); 12] = [
    (Caption::Ours("Move"), Pad::Stick("Left Stick")),
    (Caption::Ours("Attack"), Pad::Button(Effect::Click)),
    (Caption::Original(gamepad::POWER), Pad::Button(Effect::Row(gamepad::POWER))),
    (Caption::Original(gamepad::JUMP), Pad::Button(Effect::Row(gamepad::JUMP))),
    (Caption::Ours("Interact"), Pad::Button(Effect::InteractClick)),
    (Caption::Original(gamepad::SWAP_WEAPON), Pad::Button(Effect::Row(gamepad::SWAP_WEAPON))),
    (Caption::Ours("Inventory"), Pad::Button(Effect::OpenInventory)),
    (Caption::Original(gamepad::RUN), Pad::Button(Effect::Row(gamepad::RUN))),
    (Caption::Original(gamepad::CENTRE), Pad::Button(Effect::Row(gamepad::CENTRE))),
    (Caption::Ours("First Person"), Pad::Twice(gamepad::FIRST_PERSON)),
    (Caption::Original(gamepad::MAP), Pad::Button(Effect::Row(gamepad::MAP))),
    (Caption::Ours("Menu"), Pad::Button(Effect::Key(gamepad::MenuKey::Escape))),
];

const MODERN_PAD: [(Caption, Pad); 17] = [
    (Caption::Ours("Move"), Pad::Stick("Left Stick")),
    (Caption::Ours("Look"), Pad::Stick("Right Stick")),
    (Caption::Ours("Attack"), Pad::Button(Effect::Click)),
    (Caption::Original(gamepad::POWER), Pad::Button(Effect::Row(gamepad::POWER))),
    (Caption::Original(gamepad::JUMP), Pad::Button(Effect::Row(gamepad::JUMP))),
    (Caption::Ours("Interact"), Pad::Button(Effect::Do(controls::Action::Interact))),
    (Caption::Ours("Draw or Sheathe"), Pad::Button(Effect::Do(controls::Action::DrawOrSheathe))),
    (Caption::Original(gamepad::SWAP_WEAPON), Pad::Button(Effect::Row(gamepad::SWAP_WEAPON))),
    (Caption::Ours("Choose Healing Item"), Pad::Pair(Effect::Do(controls::Action::PreviousHealing), Effect::Do(controls::Action::NextHealing))),
    (Caption::Ours("Use Healing Item"), Pad::Button(Effect::Do(controls::Action::UseHealing))),
    (Caption::Ours("Inventory"), Pad::Button(Effect::OpenInventory)),
    // The same press with an item in hand ("M8 gamepad" rule 9).
    (Caption::Ours("Put Item Back"), Pad::Button(Effect::OpenInventory)),
    (Caption::Original(gamepad::RUN), Pad::Button(Effect::Row(gamepad::RUN))),
    (Caption::Original(gamepad::CENTRE), Pad::Button(Effect::Row(gamepad::CENTRE))),
    (Caption::Ours("First Person"), Pad::Twice(gamepad::FIRST_PERSON)),
    (Caption::Original(gamepad::MAP), Pad::Button(Effect::Row(gamepad::MAP))),
    (Caption::Ours("Menu"), Pad::Button(Effect::Key(gamepad::MenuKey::Escape))),
];

/// Rows of a list that show at once.
const VISIBLE: usize = CLASSIC.len();
/// Camera Sensitivity and the tabs stand above them.
const LINES: usize = VISIBLE + 2;
/// The brightness of the tab that is not open.
const OTHER_TAB_PERCENT: u32 = 45;
/// The brightness of the bar beside its handle.
const BAR_PERCENT: u32 = 25;
const BAR_WIDTH: i32 = 6;

const SLIDER: &str = "MUSICVOLUME_VALUE";
/// Options.gui's control with the rows' font and centered text.
const TAB_NAME: &str = "CREDITS";
/// No key or button.
const NOTHING: &str = "-";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Keyboard,
    Gamepad,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum At {
    Sensitivity,
    Tabs,
    Row(usize),
    Back,
}

#[derive(Clone, Copy, PartialEq)]
enum Drag {
    Slider,
    Bar,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    None,
    Capture,
    Rejected,
    Bound(usize, u8),
    /// A key for an action outside movekeys.kq, now in `Screen::keys`.
    Assigned(controls::Action, u8),
    /// Another tab is open now.
    Shows(Tab),
    Back,
}

pub struct Screen {
    /// Movekey.gui.
    layout: Layout,
    /// Options.gui, for its slider.
    options: Layout,
    background: Canvas,
    tab: Tab,
    /// The Modern camera style's rows. With Classic the actions the page
    /// leaves out do nothing, so their keys are free.
    modern: bool,
    at: At,
    /// The first row of the list that shows.
    first: usize,
    /// Of a wheel turn, what did not make a whole row yet.
    turned: f32,
    drag: Option<Drag>,
    pub capture: bool,
    rejected: bool,
    pub keys: Keys,
}

fn inside([l, t, r, b]: [i32; 4], x: i32, y: i32) -> bool { (l..r).contains(&x) && (t..b).contains(&y) }

impl Screen {
    pub fn open(path: &Path, art: &Art, modern: bool) -> Result<Self, String> {
        let mut layout = Layout::read(path, "movekey.gui", "IDCTL_MOVEKEYS_")?;
        let mut options = Layout::read(path, "Options.gui", "IDCTL_OPT_")?;
        for name in ["BACKGROUND", "TITLE", "TO_MAIN", "CURS1", "CURS2", "FORWARD_VAL"].iter().chain(&ORIGINAL) {
            if !layout.controls.contains_key(*name) { return Err(format!("movekey.gui lacks {name}")); }
        }
        for name in [SLIDER, "MUSICVOLUME_LABEL", TAB_NAME] {
            if !options.controls.contains_key(name) { return Err(format!("Options.gui lacks {name}")); }
        }
        layout.resize(art.size(), false);
        options.resize(art.size(), false);
        let mut page = Self {
            background: Canvas::new(layout.size[0], layout.size[1]),
            layout,
            options,
            tab: Tab::Keyboard,
            modern,
            at: At::Sensitivity,
            first: 0,
            turned: 0.0,
            drag: None,
            capture: false,
            rejected: false,
            keys: Keys::default(),
        };
        page.palette_changed(art);
        Ok(page)
    }

    pub fn resize(&mut self, art: &Art) {
        self.layout.resize(art.size(), false);
        self.options.resize(art.size(), false);
        self.palette_changed(art);
    }

    /// Draws again what stays the same.
    pub fn palette_changed(&mut self, art: &Art) {
        let mut out = Canvas::new(self.layout.size[0], self.layout.size[1]);
        let rect = |name: &str| self.layout.controls[name].rect;
        for (name, caption) in [("BACKGROUND", None), ("TITLE", Some("Controls")), ("TO_MAIN", None)] {
            self.layout.draw(&mut out, art, name, name, rect(name), 0, caption);
        }
        self.caption(&mut out, art, 0, "FORWARD", Some("Camera Sensitivity"));
        for (tab, name) in [(Tab::Keyboard, "Keyboard"), (Tab::Gamepad, "Gamepad")] {
            let rect = self.tab_rect(tab);
            self.options.draw(&mut out, art, TAB_NAME, TAB_NAME, rect, 0, Some(name));
            if tab != self.tab { out.dim(rect, OTHER_TAB_PERCENT, 1.0); }
        }
        self.background = out;
    }

    /// An action's name, against the key column as on the original page.
    fn caption(&self, out: &mut Canvas, art: &Art, line: usize, name: &str, caption: Option<&str>) {
        self.layout.draw(out, art, name, name, self.action_rect(line), 0, caption);
    }

    fn text(&self, out: &mut Canvas, art: &Art, rect: [i32; 4], text: &str) {
        self.layout.draw(out, art, "FORWARD_VAL", "FORWARD_VAL", rect, 0, Some(text));
    }

    fn keys(&self) -> &'static [TableRow] { if self.modern { &MODERN } else { &CLASSIC } }
    fn pads(&self) -> &'static [(Caption, Pad)] { if self.modern { &MODERN_PAD } else { &CLASSIC_PAD } }

    /// Rows in the open tab's list.
    fn rows(&self) -> usize {
        match self.tab { Tab::Keyboard => self.keys().len(), Tab::Gamepad => self.pads().len() }
    }

    /// Where line `n` stands. Together the lines are as high as the original
    /// page's 13 rows.
    fn line(&self, n: usize) -> [i32; 4] {
        let [l, t, _, _] = self.layout.controls["FORWARD"].rect;
        let [_, _, r, _] = self.layout.controls["FORWARD_VAL"].rect;
        let b = self.layout.controls["INVBAR"].rect[3];
        let y = |n: usize| t + (b - t) * n as i32 / LINES as i32;
        [l, y(n), r, y(n + 1)]
    }

    /// The original page's two columns.
    fn action_rect(&self, line: usize) -> [i32; 4] {
        let ([l, t, _, b], [_, _, r, _]) = (self.line(line), self.layout.controls["FORWARD"].rect);
        [l, t, r, b]
    }

    /// Up to the bar.
    fn value_rect(&self, line: usize) -> [i32; 4] {
        let ([_, t, r, b], [l, ..]) = (self.line(line), self.layout.controls["FORWARD_VAL"].rect);
        [l, t, r - 12, b]
    }

    fn tab_rect(&self, tab: Tab) -> [i32; 4] {
        let [l, t, r, b] = self.line(1);
        let middle = (l + r) / 2;
        match tab { Tab::Keyboard => [l, t, middle - 2, b], Tab::Gamepad => [middle + 2, t, r, b] }
    }

    fn show(&mut self, tab: Tab, art: &Art) -> Action {
        self.at = At::Tabs;
        if self.tab == tab { return Action::None; }
        self.tab = tab;
        self.first = 0;
        self.turned = 0.0;
        self.palette_changed(art);
        Action::Shows(tab)
    }

    fn slider_rect(&self) -> [i32; 4] {
        let [l, t, _, b] = self.value_rect(0);
        let [sl, st, sr, sb] = self.options.controls[SLIDER].rect;
        let top = (t + b - (sb - st)) / 2;
        [l, top, l + sr - sl, top + sb - st]
    }

    /// The letters are shaded gold with a black outline: their middle gold.
    fn text_color(&self, art: &Art) -> [u8; 3] {
        let font = &self.layout.fonts[&self.layout.controls["FORWARD_VAL"].text.expect("a key has text").font];
        let gold: Vec<_> = font.glyph(b'M').and_then(|g| font.glyph_pixels(g)).unwrap_or_default().into_iter()
            .map(|pixel| art.palette[pixel as usize]).filter(|color| *color != [0; 3]).collect();
        std::array::from_fn(|k| (gold.iter().map(|color| u32::from(color[k])).sum::<u32>() / gold.len().max(1) as u32) as u8)
    }

    fn last_first(&self) -> usize { self.rows().saturating_sub(VISIBLE) }

    /// The bar at the right edge and its handle; nothing if all rows fit.
    fn bar(&self) -> Option<[[i32; 4]; 2]> {
        let last = self.last_first() as i32;
        if last == 0 { return None; }
        let [_, t, r, _] = self.line(2);
        let b = self.line(LINES - 1)[3];
        let length = (b - t) * VISIBLE as i32 / self.rows() as i32;
        let top = t + (b - t - length) * self.first as i32 / last;
        Some([[r - BAR_WIDTH, t, r, b], [r - BAR_WIDTH, top, r, top + length]])
    }

    /// The handle's middle goes to `y`, as far as it can.
    fn pull_bar(&mut self, y: i32) {
        let Some([[_, t, _, b], [_, top, _, bottom]]) = self.bar() else { return };
        let (length, last) = (bottom - top, self.last_first() as i32);
        let travel = (b - t - length).max(1);
        let gone = (y - length / 2 - t).clamp(0, travel);
        self.first = ((gone * last + travel / 2) / travel) as usize;
    }

    /// The mouse wheel, in rows; down is positive. The chosen row stays.
    pub fn scroll(&mut self, rows: f32) {
        if self.turned * rows < 0.0 { self.turned = 0.0; }
        self.turned += rows;
        let whole = self.turned.trunc();
        self.turned -= whole;
        self.first = (self.first as i32 + whole as i32).clamp(0, self.last_first() as i32) as usize;
    }

    pub fn dragging(&self) -> bool { self.drag.is_some() }

    fn step(&mut self, forward: bool) {
        let rows = self.rows();
        let places = rows + 3;
        let now = match self.at { At::Sensitivity => 0, At::Tabs => 1, At::Row(i) => i + 2, At::Back => rows + 2 };
        self.at = match (now + if forward { 1 } else { places - 1 }) % places {
            0 => At::Sensitivity,
            1 => At::Tabs,
            n if n < rows + 2 => At::Row(n - 2),
            _ => At::Back,
        };
        self.show_chosen();
    }

    /// Moves the list only as far as the chosen row needs.
    fn show_chosen(&mut self) {
        match self.at {
            At::Sensitivity | At::Tabs => self.first = 0,
            At::Row(i) => self.first = self.first.clamp((i + 1).saturating_sub(VISIBLE), i.min(self.last_first())),
            At::Back => {}
        }
    }

    /// Another action already has key `v`.
    fn taken(&self, v: u8, me: Slot, bindings: &Bindings) -> bool {
        bindings.0.iter().enumerate().any(|(i, k)| *k == v && Slot::Row(i) != me)
            || (self.modern && controls::Action::ALL.into_iter().any(|a|
                a.original_row().is_none() && Slot::Own(a) != me && self.keys.key(a, bindings) == Some(v)))
    }

    fn choose_key(&mut self, row: usize, key: Key, bindings: &mut Bindings) -> Action {
        if key == Key::Escape {
            self.capture = false;
            self.rejected = false;
            return Action::None;
        }
        let Key::Physical(v) = key else { return Action::None };
        let slot = self.keys()[row].1;
        // movekeys.kq has no names for the comma and period keys. The other
        // keys refused already operate the game outside the table
        // (Camera.sae, Connor.sae and interface.md, rules 14, 17 and 40).
        let named = match slot { Slot::Row(_) => keyword(v), Slot::Own(_) => controls::key_word(v) };
        if named.is_none() || matches!(v, 33 | 34 | 49..=56 | 112 | 113 | 122) || self.taken(v, slot, bindings) {
            self.rejected = true;
            return Action::Rejected;
        }
        self.capture = false;
        self.rejected = false;
        match slot {
            Slot::Row(row) => { bindings.0[row] = v; Action::Bound(row, v) }
            Slot::Own(action) => { self.keys.set(action, v); Action::Assigned(action, v) }
        }
    }

    fn set_slider(&self, x: i32, settings: &mut MouseSettings) {
        let [l, _, r, _] = self.slider_rect();
        let (travel, range) = ((r - l - 10).max(1), i32::from(MAX_PERCENT - MIN_PERCENT));
        let step = i32::from(STEP_PERCENT);
        let percent = i32::from(MIN_PERCENT) + (range * (x - l - 5).clamp(0, travel) + travel / 2) / travel;
        settings.camera_sensitivity_percent = ((percent + step / 2) / step * step) as u16;
    }

    fn click(&mut self, x: i32, y: i32, settings: &mut MouseSettings, art: &Art) -> Action {
        if inside(self.layout.controls["TO_MAIN"].rect, x, y) {
            self.at = At::Back;
            return Action::Back;
        }
        if let Some(tab) = [Tab::Keyboard, Tab::Gamepad].into_iter().find(|t| inside(self.tab_rect(*t), x, y)) {
            return self.show(tab, art);
        }
        if inside(self.line(0), x, y) {
            self.at = At::Sensitivity;
            let [l, _, r, _] = self.slider_rect();
            if (l..r).contains(&x) {
                self.drag = Some(Drag::Slider);
                self.set_slider(x, settings);
            }
            return Action::None;
        }
        // A little wider than it looks.
        if self.bar().is_some_and(|[[l, t, r, b], _]| inside([l - 2, t, r + 6, b], x, y)) {
            self.drag = Some(Drag::Bar);
            self.pull_bar(y);
            return Action::None;
        }
        let row = (2..LINES).find(|n| inside(self.line(*n), x, y)).map(|line| self.first + line - 2);
        let Some(row) = row.filter(|row| *row < self.rows()) else { return Action::None };
        self.at = At::Row(row);
        self.choose()
    }

    /// The chosen row waits for its new key. Buttons can't be changed.
    fn choose(&mut self) -> Action {
        if self.tab == Tab::Gamepad { return Action::None; }
        self.capture = true;
        Action::Capture
    }

    pub fn input(&mut self, key: Key, bindings: &mut Bindings, settings: &mut MouseSettings, art: &Art) -> Action {
        if let (true, At::Row(row)) = (self.capture, self.at) { return self.choose_key(row, key, bindings); }
        let percent = &mut settings.camera_sensitivity_percent;
        match key {
            Key::Escape => return Action::Back,
            Key::Up => self.step(false),
            Key::Down | Key::Tab => self.step(true),
            Key::Left if self.at == At::Sensitivity => *percent = percent.saturating_sub(STEP_PERCENT).max(MIN_PERCENT),
            Key::Right if self.at == At::Sensitivity => *percent = percent.saturating_add(STEP_PERCENT).min(MAX_PERCENT),
            Key::Left => return self.show(Tab::Keyboard, art),
            Key::Right => return self.show(Tab::Gamepad, art),
            Key::Click(x, y) => return self.click(x, y, settings, art),
            Key::Drag(x, y) => match self.drag {
                Some(Drag::Slider) => self.set_slider(x, settings),
                Some(Drag::Bar) => self.pull_bar(y),
                None => {}
            },
            Key::MouseUp => self.drag = None,
            Key::Enter => match self.at {
                At::Sensitivity => {}
                At::Tabs => return self.show(if self.tab == Tab::Keyboard { Tab::Gamepad } else { Tab::Keyboard }, art),
                At::Back => return Action::Back,
                At::Row(_) => {
                    // The wheel may have turned it out of sight.
                    self.show_chosen();
                    return self.choose();
                }
            },
            _ => {}
        }
        Action::None
    }

    fn key_text(&self, slot: Slot, bindings: &Bindings, label: impl FnMut(u8) -> Option<String>) -> String {
        let action = match slot {
            Slot::Row(row) => return localized_key(bindings.0[row], label),
            Slot::Own(action) => action,
        };
        let key = self.keys.key(action, bindings).map(|k| controls::key_label(k, label));
        match (action.default_key(), key) {
            (None, Some(key)) => format!("Wheel, {key}"),
            (None, None) => "Mouse Wheel".into(),
            (Some(_), key) => key.unwrap_or_else(|| NOTHING.into()),
        }
    }

    fn pad_text(&self, pad: Pad) -> String {
        let button = |effect| gamepad::button_for(effect, self.modern).unwrap_or(NOTHING);
        match pad {
            Pad::Stick(name) => name.into(),
            Pad::Button(effect) => button(effect).into(),
            Pad::Twice(button) => format!("{} Twice", button.label()),
            Pad::Pair(before, after) => format!("{} / {}", button(before), button(after)),
        }
    }

    /// Row `i` of the open tab: its caption's name in Movekey.gui, ours if it
    /// has one, and the key or button.
    fn row(&self, i: usize, bindings: &Bindings, art: &Art) -> (&'static str, Option<&'static str>, String) {
        match self.tab {
            Tab::Keyboard => {
                let (caption, slot) = self.keys()[i];
                let name = match slot { Slot::Row(row) => ORIGINAL[row], Slot::Own(_) => ORIGINAL[0] };
                (name, caption, self.key_text(slot, bindings, |label| Some(art.label(label).to_owned())))
            }
            Tab::Gamepad => {
                let (caption, pad) = self.pads()[i];
                let (name, ours) = match caption { Caption::Original(row) => (ORIGINAL[row], None), Caption::Ours(text) => (ORIGINAL[0], Some(text)) };
                (name, ours, self.pad_text(pad))
            }
        }
    }

    pub fn render(&self, bindings: &Bindings, settings: MouseSettings, art: &Art, frame: usize) -> Canvas {
        let mut out = self.background.clone();
        let track @ [l, t, r, b] = self.slider_rect();
        let percent = settings.camera_sensitivity_percent;
        let slider = |out: &mut Canvas, rect, frame| self.options.draw(out, art, SLIDER, SLIDER, rect, frame, None);
        let x = l + i32::from(percent.saturating_sub(MIN_PERCENT)) * (r - l - 10) / i32::from(MAX_PERCENT - MIN_PERCENT);
        slider(&mut out, track, 0);
        slider(&mut out, [x, t, x + 10, b], 1);
        self.options.draw_slider_percent(&mut out, art, "MUSICVOLUME_LABEL", track, percent);
        // Plain, not the slider's art: that is uneven when stretched tall.
        if let Some([bar, handle]) = self.bar() {
            let color = self.text_color(art);
            out.fill(bar, color.map(|v| (u32::from(v) * BAR_PERCENT / 100) as u8), 1.0);
            out.fill(handle, color, 1.0);
        }
        for i in (self.first..self.rows()).take(VISIBLE) {
            let line = i - self.first + 2;
            let (name, ours, value) = self.row(i, bindings, art);
            self.caption(&mut out, art, line, name, ours);
            let prompt = art.label(if self.rejected { 67 } else { 112 });
            self.text(&mut out, art, self.value_rect(line), if self.capture && self.at == At::Row(i) { prompt } else { &value });
        }
        let [_, t, _, b] = match self.at {
            At::Sensitivity => self.line(0),
            At::Tabs => self.line(1),
            At::Back => self.layout.controls["TO_MAIN"].rect,
            At::Row(i) if (self.first..self.first + VISIBLE).contains(&i) => self.line(i - self.first + 2),
            At::Row(_) => return out,
        };
        for name in ["CURS1", "CURS2"] {
            let [l, top, r, bottom] = self.layout.controls[name].rect;
            let y = (t + b - (bottom - top)) / 2;
            self.layout.draw(&mut out, art, name, name, [l, y, r, y + bottom - top], frame, None);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gui_draw::text_width;

    fn middle([l, t, r, b]: [i32; 4]) -> Key { Key::Click((l + r) / 2, (t + b) / 2) }

    struct Fixture { art: Art, page: Screen, bindings: Bindings, settings: MouseSettings }

    impl Fixture {
        fn open(high: bool, modern: bool) -> Self {
            let game = std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR");
            let mut art = Art::open(Path::new(&game)).unwrap();
            art.resize(high);
            let page = Screen::open(Path::new(&game), &art, modern).unwrap();
            Self { art, page, bindings: Bindings::modern_default(), settings: MouseSettings::default() }
        }
        fn input(&mut self, key: Key) -> Action { self.page.input(key, &mut self.bindings, &mut self.settings, &self.art) }
        fn picture(&self) -> Vec<u8> { self.page.render(&self.bindings, self.settings, &self.art, 0).rgba }
        fn width(&self, text: &str) -> i32 {
            text_width(&self.page.layout.fonts[&self.page.layout.controls["FORWARD_VAL"].text.unwrap().font], text)
        }
        /// (action, key or button) of every row in the open tab.
        fn words(&self) -> Vec<(String, String)> {
            (0..self.page.rows()).map(|i| {
                let (name, ours, value) = self.page.row(i, &self.bindings, &self.art);
                (ours.unwrap_or_else(|| self.page.layout.caption(name, &self.art).unwrap()).to_owned(), value)
            }).collect()
        }
    }

    #[test]
    fn each_table_has_every_action_once() {
        for i in 0..ORIGINAL.len() {
            assert!(CLASSIC[i] == (None, Slot::Row(i)));
            assert_eq!(MODERN.iter().filter(|(_, s)| *s == Slot::Row(i)).count(), 1, "row {i}");
        }
        for action in controls::Action::ALL.into_iter().filter(|a| a.original_row().is_none()) {
            assert_eq!(MODERN.iter().filter(|(_, s)| *s == Slot::Own(action)).count(), 1, "{action:?}");
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR"]
    fn both_tabs_say_what_acts_and_fit_at_both_sizes() {
        for (high, modern) in [(false, true), (true, true), (false, false), (true, false)] {
            let mut f = Fixture::open(high, modern);
            let keys = f.words();
            let of = |words: &[(String, String)], name: &str| words.iter().find(|w| w.0 == name).map(|w| w.1.clone());
            let some = |text: &str| Some(text.to_owned());
            assert_eq!(of(&keys, "Forward"), some("W"));
            assert_eq!(of(&keys, if modern { "Interact" } else { "Toggle Cursor" }), some("E"));
            assert_eq!(of(&keys, "Draw or Sheathe"), modern.then(|| "F".to_owned()));
            assert_eq!(of(&keys, "Next Item"), modern.then(|| "Mouse Wheel".to_owned()));
            assert_eq!(f.page.bar().is_some(), modern, "Classic's keys need no bar");
            assert_eq!(f.input(Key::Down), Action::None);
            assert_eq!(f.input(Key::Right), Action::Shows(Tab::Gamepad));
            let pads = f.words();
            for (action, value) in keys.iter().chain(&pads) { println!("{action} | {value}"); }
            assert!(pads.iter().all(|w| !w.1.contains(NOTHING) || w.1.starts_with("D-pad")), "every row has a button");
            for (name, button) in [("Move", "Left Stick"), ("Attack", "RT"), ("Modify Action", "LT"), ("Jump", "A"), ("Interact", "X"), ("Switch Weapon", "D-pad Up"),
                ("Inventory", "B"), ("Walk/Run", "L3"), ("Center Camera", "R3"), ("First Person", "R3 Twice"), ("Open/Close Map", "View"), ("Menu", "Start")] {
                assert_eq!(of(&pads, name), some(button), "{name}");
            }
            for (name, button) in [("Look", "Right Stick"), ("Draw or Sheathe", "Y"), ("Choose Healing Item", "LB / RB"), ("Use Healing Item", "D-pad Down"), ("Put Item Back", "B")] {
                assert_eq!(of(&pads, name), modern.then(|| button.to_owned()), "{name}");
            }
            let wide = |[l, _, r, _]: [i32; 4]| r - l;
            let (actions, values) = (wide(f.page.action_rect(2)), wide(f.page.value_rect(2)));
            for name in keys.iter().chain(&pads).map(|w| w.0.as_str()).chain(["Camera Sensitivity"]) { assert!(f.width(name) <= actions, "{name}"); }
            for (_, value) in keys.iter().chain(&pads) { assert!(f.width(value) <= values, "{value}"); }
            // Every key that can be chosen, for the actions that have the wheel too.
            for key in (0..=255).filter(|k| controls::key_word(*k).is_some()) {
                let label = controls::key_label(key, |id| Some(f.art.label(id).to_owned()));
                assert!(!label.is_empty() && f.width(&format!("Wheel, {label}")) <= values, "{label}");
            }
            for prompt in [67, 112] { assert!(f.width(f.art.label(prompt)) <= values, "{}: {} in {values}", f.art.label(prompt), f.width(f.art.label(prompt))); }
            // Lines are as high as the letters, and all stand between the title and the way back.
            let font = f.page.layout.controls["FORWARD_VAL"].text.unwrap().font;
            for n in 0..LINES { let [_, t, _, b] = f.page.line(n); assert!(b - t >= f.page.layout.fonts[&font].char_height); }
            assert!(f.page.line(0)[1] >= f.page.layout.controls["TITLE"].rect[3]);
            assert!(f.page.line(LINES - 1)[3] <= f.page.layout.controls["TO_MAIN"].rect[1]);
            assert!(f.page.slider_rect()[2] + 8 + f.width("200%") <= f.page.line(0)[2]);
            if let Some([[left, ..], _]) = f.page.bar() { assert!(f.page.value_rect(2)[2] <= left); }
            assert!(f.page.layout.fonts[&font].glyph(b'-').is_some_and(|g| f.page.layout.fonts[&font].glyph_pixels(g).is_some()));
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR"]
    fn the_tabs_change_by_keys_and_mouse_and_the_open_one_is_bright() {
        for high in [false, true] {
            let mut f = Fixture::open(high, true);
            // The brightest point of a tab's name.
            let bright = |f: &Fixture, tab| {
                let ([l, t, r, b], out) = (f.page.tab_rect(tab), f.page.render(&f.bindings, f.settings, &f.art, 0));
                (t..b).flat_map(|y| (l..r).map(move |x| (x, y))).map(|(x, y)| out.at(x as u32, y as u32)[..3].iter().map(|v| u32::from(*v)).sum::<u32>()).max().unwrap()
            };
            assert!(bright(&f, Tab::Keyboard) > bright(&f, Tab::Gamepad) * 3 / 2);
            // On the slider Left and Right are the slider's.
            assert_eq!(f.input(Key::Right), Action::None);
            assert_eq!((f.page.tab, f.settings.camera_sensitivity_percent), (Tab::Keyboard, 105));
            for _ in 0..16 { f.input(Key::Down); }
            assert_eq!((f.page.at, f.page.first), (At::Row(14), 2));
            assert_eq!(f.input(Key::Left), Action::None, "it is open");
            for _ in 0..15 { f.input(Key::Down); }
            assert_eq!(f.input(Key::Right), Action::Shows(Tab::Gamepad));
            assert_eq!((f.page.at, f.page.first), (At::Tabs, 0), "a new list starts at its top");
            assert!(bright(&f, Tab::Gamepad) > bright(&f, Tab::Keyboard) * 3 / 2);
            // Its rows can be walked through and scrolled to, not changed.
            for _ in 0..MODERN_PAD.len() {
                f.input(Key::Down);
                assert_eq!((f.input(Key::Enter), f.page.capture), (Action::None, false));
            }
            assert_eq!((f.page.at, f.page.first), (At::Row(16), 4));
            assert_eq!((f.input(middle(f.page.line(4))), f.page.at, f.page.capture), (Action::None, At::Row(6), false));
            assert_eq!(f.input(middle(f.page.tab_rect(Tab::Keyboard))), Action::Shows(Tab::Keyboard));
            assert_eq!(f.input(Key::Enter), Action::Shows(Tab::Gamepad));
            assert_eq!(f.input(Key::Enter), Action::Shows(Tab::Keyboard));
            assert_eq!(f.settings.camera_sensitivity_percent, 105);
            // Under a list shorter than the page there is nothing to press.
            let mut classic = Fixture::open(high, false);
            classic.input(middle(classic.page.tab_rect(Tab::Gamepad)));
            assert!(classic.page.bar().is_none());
            classic.input(middle(classic.page.line(LINES - 1)));
            assert_eq!(classic.page.at, At::Tabs);
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR"]
    fn keys_are_assigned_and_refused_in_one_list() {
        for high in [false, true] {
            let mut f = Fixture::open(high, true);
            let row = |slot| MODERN.iter().position(|(_, s)| *s == slot).unwrap();
            let own = |a| row(Slot::Own(a));
            let assign = |f: &mut Fixture, row: usize, key: u8| {
                f.page.first = row.min(f.page.last_first());
                let cell = f.page.value_rect(row - f.page.first + 2);
                assert_eq!(f.input(middle(cell)), Action::Capture);
                let prompt = f.picture();
                let done = f.input(Key::Physical(key));
                if done == Action::Rejected { assert_ne!(f.picture(), prompt, "the prompt says why"); }
                f.input(Key::Escape);
                assert!(!f.page.capture);
                done
            };
            use controls::Action as Do;
            assert_eq!(assign(&mut f, 4, b'F'), Action::Rejected, "draw or sheathe has it");
            assert_eq!(assign(&mut f, own(Do::DrawOrSheathe), b'W'), Action::Rejected, "forward has it");
            assert_eq!(assign(&mut f, own(Do::DrawOrSheathe), b'V'), Action::Rejected, "use healing has it");
            assert_eq!(assign(&mut f, own(Do::DrawOrSheathe), b'1'), Action::Rejected, "a slot's own key");
            assert_eq!(assign(&mut f, 0, controls::COMMA), Action::Rejected, "movekeys.kq has no name for it");
            assert_eq!(assign(&mut f, own(Do::DrawOrSheathe), b'T'), Action::Assigned(Do::DrawOrSheathe, b'T'));
            assert_eq!(assign(&mut f, 4, b'F'), Action::Bound(4, b'F'), "F is free now");
            assert_eq!(assign(&mut f, own(Do::NextQuest), b'J'), Action::Assigned(Do::NextQuest, b'J'));
            assert_eq!(assign(&mut f, row(Slot::Row(10)), b'G'), Action::Bound(10, b'G'));
            assert_eq!(assign(&mut f, row(Slot::Row(12)), b'P'), Action::Bound(12, b'P'), "the last row, scrolled to");
            let words = f.words();
            for (name, key) in [("Walk/Run", "F"), ("Draw or Sheathe", "T"), ("Next Item", "Wheel, J"), ("Interact", "G"), ("Open/Close Interface", "P")] {
                assert_eq!(words.iter().find(|w| w.0 == name).unwrap().1, key, "{name}");
            }
            // With Classic the seven others do nothing, so their keys are free.
            let mut classic = Fixture::open(high, false);
            assert_eq!(assign(&mut classic, 4, b'F'), Action::Bound(4, b'F'));
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR"]
    fn the_list_scrolls_with_arrows_wheel_and_bar() {
        for high in [false, true] {
            let mut f = Fixture::open(high, true);
            let last = f.page.last_first();
            assert_eq!(last, 7);
            f.input(Key::Down);
            assert_eq!(f.page.at, At::Tabs);
            for i in 0..MODERN.len() {
                f.input(Key::Down);
                assert_eq!(f.page.at, At::Row(i));
                assert_eq!(f.page.first, (i + 1).saturating_sub(VISIBLE), "only as far as needed");
            }
            f.input(Key::Down);
            assert_eq!((f.page.at, f.page.first), (At::Back, last));
            f.input(Key::Down);
            assert_eq!((f.page.at, f.page.first), (At::Sensitivity, 0));
            f.input(Key::Up);
            f.input(Key::Up);
            assert_eq!((f.page.at, f.page.first), (At::Row(19), last));
            // The wheel leaves the choice; Enter brings it back into view.
            f.page.scroll(-0.5);
            assert_eq!(f.page.first, last);
            f.page.scroll(-0.5);
            assert_eq!(f.page.first, last - 1);
            f.page.scroll(-50.0);
            assert_eq!((f.page.at, f.page.first), (At::Row(19), 0));
            f.picture();
            assert_eq!(f.input(Key::Enter), Action::Capture);
            assert_eq!((f.page.at, f.page.first), (At::Row(19), last));
            f.input(Key::Escape);
            let [[l, t, _, b], _] = f.page.bar().unwrap();
            f.input(Key::Click(l + 1, t + 1));
            assert!(f.page.dragging() && f.page.first == 0);
            f.input(Key::Drag(l + 1, (t + b) / 2));
            assert!((3..=4).contains(&f.page.first));
            f.input(Key::Drag(l + 1, b + 40));
            assert_eq!(f.page.first, last);
            assert_eq!(f.page.bar().unwrap()[1][3], b, "the handle ends with the bar");
            f.input(Key::MouseUp);
            f.input(Key::Drag(l + 1, t));
            assert_eq!((f.page.dragging(), f.page.first), (false, last));
            let mut classic = Fixture::open(high, false);
            classic.page.scroll(5.0);
            assert_eq!(classic.page.first, 0);
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR"]
    fn the_bar_has_one_width_and_a_handle_of_one_bright_color() {
        for high in [false, true] {
            let mut f = Fixture::open(high, true);
            f.page.scroll(3.0);
            let [bar, handle] = f.page.bar().unwrap();
            assert_eq!([bar[0], bar[2], bar[2] - bar[0]], [handle[0], handle[2], BAR_WIDTH]);
            let out = f.page.render(&f.bindings, f.settings, &f.art, 0);
            let color = f.page.text_color(&f.art);
            let sum = |c: &[u8]| c.iter().take(3).map(|v| u32::from(*v)).sum::<u32>();
            assert!(sum(&color) > 250, "it shows on the black page: {color:?}");
            let strip = out.at(bar[0] as u32, bar[1] as u32);
            println!("{high}: strip {strip:?}, handle {color:?}, {handle:?} in {bar:?}");
            for y in bar[1]..bar[3] { for x in bar[0]..bar[2] {
                let here = out.at(x as u32, y as u32);
                if (handle[1]..handle[3]).contains(&y) { assert_eq!(here[..3], color); }
                else { assert_eq!(here, strip); }
            }}
            assert!(sum(&strip) > 40 && sum(&strip) * 2 < sum(&color));
            // Nothing of it stands out at the sides.
            for y in bar[1]..bar[3] { for x in [bar[0] - 1, bar[2]] {
                assert_eq!(out.at(x as u32, y as u32), f.page.background.at(x as u32, y as u32));
            }}
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR"]
    fn the_sensitivity_slider_works_by_keys_and_mouse() {
        for high in [false, true] {
            let mut f = Fixture::open(high, true);
            let before = f.picture();
            f.input(Key::Right);
            assert_eq!(f.settings.camera_sensitivity_percent, 105);
            assert_ne!(f.picture(), before);
            f.input(Key::Left);
            assert_eq!(f.settings, MouseSettings::default());
            let [l, t, r, b] = f.page.slider_rect();
            let y = (t + b) / 2;
            f.input(Key::Click(l + 1, y));
            assert_eq!(f.settings.camera_sensitivity_percent, MIN_PERCENT);
            f.input(Key::Drag(r - 1, y));
            assert_eq!(f.settings.camera_sensitivity_percent, MAX_PERCENT);
            f.input(Key::MouseUp);
            f.input(Key::Drag(l + 1, y));
            assert_eq!(f.settings.camera_sensitivity_percent, MAX_PERCENT);
            f.input(Key::Click(l + 5 + (r - l - 10) / 2, y));
            assert_eq!(f.settings.camera_sensitivity_percent, 115);
            f.input(Key::MouseUp);
            f.input(Key::Down);
            assert_eq!(f.input(Key::Right), Action::Shows(Tab::Gamepad));
            assert_eq!(f.settings.camera_sensitivity_percent, 115, "only on its own row");
            assert_eq!(f.input(middle(f.page.layout.controls["TO_MAIN"].rect)), Action::Back);
            assert_eq!(f.input(Key::Escape), Action::Back);
        }
    }
}
