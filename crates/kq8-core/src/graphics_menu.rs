//! Original Graphics.gui layout and explicitly supplied device policy.
use crate::{
    graphics_devices::{Device, Family, Inventory, Selection, Targets},
    modern_display::{self, Choice as DisplayChoice, Ratio, ViewMode},
    gui_draw::Canvas,
    main_menu::{Art, Key},
    menu_layout::Layout,
    options_menu::Graphics,
};
use std::path::Path;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Row {
    DirectDraw,
    Direct3D,
    Glide,
    Low,
    High,
    Lights,
    Connor,
    Monster,
    Character,
    Object,
    Brightness,
    Back,
}

const ROWS: [Row; 12] = [
    Row::DirectDraw,
    Row::Direct3D,
    Row::Glide,
    Row::Low,
    Row::High,
    Row::Lights,
    Row::Connor,
    Row::Monster,
    Row::Character,
    Row::Object,
    Row::Brightness,
    Row::Back,
];

impl Row {
    fn key(self) -> &'static str {
        match self {
            Self::DirectDraw => "DIRECTDRAW",
            Self::Direct3D => "DIRECT3D",
            Self::Glide => "3DFX",
            Self::Low => "640X480",
            Self::High => "800X600",
            Self::Lights => "DYNAMIC_LIGHTS",
            Self::Connor => "CONNOR_SHADOWS",
            Self::Monster => "MONSTER_SHADOWS",
            Self::Character => "CHARACTER_SHADOWS",
            Self::Object => "OBJECT_SHADOWS",
            Self::Brightness => "BRIGHTNESS",
            Self::Back => "BACKTOMAIN",
        }
    }
    fn family(self) -> Option<Family> {
        match self {
            Self::DirectDraw => Some(Family::Software),
            Self::Direct3D => Some(Family::Direct3D),
            Self::Glide => Some(Family::Glide),
            _ => None,
        }
    }
    fn caption<'a>(self, layout: &Layout, art: &'a Art) -> &'a str {
        // Final IDSTR_DIRECTDRAW / IDSTR_DIRECT3D / IDSTR_3DFX tags in
        // kqGuiTag.TTAG. Graphics.gui's device text is a placeholder.
        match self {
            Self::DirectDraw => art.label(7),
            Self::Direct3D => art.label(8),
            Self::Glide => art.label(1),
            _ => layout.caption(self.key(), art).unwrap_or(""),
        }
    }
    fn value(self) -> Option<&'static str> {
        Some(match self {
            Self::Lights => "LIGHTS_BOOL",
            Self::Connor => "CONNOR_BOOL",
            Self::Monster => "MONSTER_BOOL",
            Self::Character => "CHARACTER_BOOL",
            Self::Object => "OBJECT_BOOL",
            Self::Brightness => "BRIGHTNESS_SLIDER",
            _ => return None,
        })
    }
    fn shadow_bit(self) -> Option<u32> {
        Some(match self {
            Self::Connor => 1,
            Self::Monster => 2,
            Self::Character => 4,
            Self::Object => 8,
            _ => return None,
        })
    }
}

pub struct Screen {
    layout: Layout,
    background: Canvas,
    row: Row,
    pub dragging: bool,
    high_available: bool,
    devices: Option<(Inventory, Device)>,
    targets: Targets,
    selection: Option<DeviceAction>,
    restart: Option<Restart>,
    modern: Option<Modern>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ModernRow { View, Ratio, Resolution, DrawFps, AntiAliasing, Anisotropic, SmoothAnimation, Lights, Connor, Monster, Character, Object, Brightness, Back }

const MODERN_ROWS: [ModernRow; 14] = [ModernRow::View, ModernRow::Ratio, ModernRow::Resolution, ModernRow::DrawFps, ModernRow::AntiAliasing, ModernRow::Anisotropic,
    ModernRow::SmoothAnimation, ModernRow::Lights, ModernRow::Connor, ModernRow::Monster, ModernRow::Character,
    ModernRow::Object, ModernRow::Brightness, ModernRow::Back];

struct Modern {
    row: ModernRow,
    choice: DisplayChoice,
    native: [u32; 2],
    modes: Vec<[u32; 2]>,
    requested: Option<DisplayChoice>,
    draw_fps: modern_display::DrawFps,
    requested_draw_fps: Option<modern_display::DrawFps>,
    anti_aliasing: modern_display::AntiAliasing,
    requested_anti_aliasing: Option<modern_display::AntiAliasing>,
    anisotropic: modern_display::Anisotropic,
    requested_anisotropic: Option<modern_display::Anisotropic>,
    smooth_animation: modern_display::SmoothAnimation,
    requested_smooth_animation: Option<modern_display::SmoothAnimation>,
    list: Option<List>,
}

/// The open list of the chosen row, Aspect Ratio or Resolution: what it
/// offers, the marked place and the place it opened at.
struct List {
    labels: Vec<String>,
    at: usize,
    from: usize,
}

/// Between the list's frame and its text.
const LIST_MARGIN: i32 = 6;
/// The brightness of the bar behind the list's marked size.
const MARK_PERCENT: u32 = 30;

impl ModernRow {
    fn has_list(self) -> bool { matches!(self, Self::Ratio | Self::Resolution) }
    /// The control that places and draws a display row's value.
    fn value_key(self) -> &'static str {
        if matches!(self, Self::View | Self::Ratio) { "DIRECTDRAW" } else { "640X480" }
    }
    fn legacy(self) -> Option<Row> {
        Some(match self {
            Self::Lights => Row::Lights, Self::Connor => Row::Connor,
            Self::Monster => Row::Monster, Self::Character => Row::Character,
            Self::Object => Row::Object, Self::Brightness => Row::Brightness,
            Self::Back => Row::Back, _ => return None,
        })
    }
    /// All rows but Back stand evenly, directly under one another, from the
    /// title down. They are as tall as the original's rows, or as tall as
    /// fits above Back.
    fn rect(self, layout: &Layout) -> [i32; 4] {
        let back = layout.controls[Row::Back.key()].rect;
        if self == Self::Back { return back; }
        let [_, top, _, end] = layout.controls["DIRECTDRAW"].rect;
        let height = (end - top).min((back[1] - 1 - top) / (MODERN_ROWS.len() as i32 - 1));
        let index = MODERN_ROWS.iter().position(|&row| row == self).unwrap() as i32;
        let (left, right) = match self {
            Self::View | Self::Ratio => ("MODE", "DIRECTDRAW"),
            _ => match self.legacy() {
                Some(row) => (row.key(), row.key()),
                None => ("RESOLUTION", "640X480"),
            },
        };
        let y = top + index * height;
        [layout.controls[left].rect[0], y, layout.controls[right].rect[2], y + height]
    }
}

/// Where a lower setting's label or value (`key`) is on the modern page: in
/// its row, as far below the row's top as in the original.
fn modern_lower_rect(layout: &Layout, key: &str) -> [i32; 4] {
    let row = MODERN_ROWS.into_iter()
        .find(|row| row.legacy().is_some_and(|row| row.key() == key || row.value() == Some(key)))
        .expect("a lower Graphics setting");
    let [_, top, _, bottom] = row.rect(layout);
    let [l, t, r, b] = layout.controls[key].rect;
    let shift = top - layout.controls[row.legacy().unwrap().key()].rect[1];
    [l, t + shift, r, (b + shift).min(bottom)]
}

/// The place of `now` in `sizes`, or of the last one no larger.
fn nearest_size(sizes: &[[u32; 2]], now: [u32; 2]) -> usize {
    sizes.iter().position(|&size| size == now)
        .or_else(|| sizes.iter().rposition(|size| size[0] <= now[0] && size[1] <= now[1]))
        .unwrap_or(0)
}

/// Only accepted UI decisions reach the presentation owner. Opening the
/// confirmation is internal; it must never be mistaken for permission to exit.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DeviceAction {
    Live(Device),
    RestartSoftware,
    /// Safe rejection of the original's undefined missing-target access.
    MissingTarget(Family),
}

struct Restart {
    answer: usize,
    key_pressed: bool,
    mouse_pressed: Option<usize>,
    pointer: Option<[i32; 2]>,
}

const ANSWERS: [[i32; 4]; 2] = [[188, 213, 276, 238], [361, 213, 449, 238]];

fn answer_at([x,y]: [i32; 2]) -> Option<usize> {
    ANSWERS.iter().position(|&[l,t,r,b]| (l..=r).contains(&x) && (t..=b).contains(&y))
}

/// The original question uses character-count thirds, preferring the later
/// space at equal distance, then halves the remaining text (Q207 addendum).
fn question_lines(text: &str) -> [String; 3] {
    fn split(text: &str, divisor: usize) -> (&str, &str) {
        let target = text.chars().count() / divisor;
        let space = text.char_indices().enumerate().filter(|(_,(_,c))| *c == ' ')
            .min_by_key(|(index,_)| (index.abs_diff(target), std::cmp::Reverse(*index)));
        space.map_or((text,""), |(_, (byte,_))| (&text[..byte], &text[byte+1..]))
    }
    let (first, rest) = split(text, 3);
    let (second, third) = split(rest, 2);
    [first.into(), second.into(), third.into()]
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Action {
    Stay,
    Back,
}

impl Screen {
    pub fn open(game: &Path, art: &Art) -> Result<Self, String> {
        let mut layout = Layout::read(game, "Graphics.gui", "IDCTL_GRA_")?;
        layout.resize(art.size(), false);
        for key in [
            "BACKGROUND",
            "TITLE",
            "MODE",
            "DIRECTDRAW",
            "DIRECT3D",
            "3DFX",
            "RESOLUTION",
            "CURSOR1",
            "CURSOR2",
            "POP_BKGND", "TEXT1", "TEXT2", "TEXT3", "BTN1", "BTN2",
        ]
        .into_iter()
        .chain(ROWS.iter().map(|r| r.key()))
        .chain(ROWS.iter().filter_map(|r| r.value()))
        {
            if !layout.controls.contains_key(key) {
                return Err(format!("Graphics.gui lacks {key}"));
            }
        }
        let background = Self::backdrop(&layout,art);
        Ok(Self { layout, background, row: Row::DirectDraw, dragging: false, high_available: true,
            devices: None, targets: Targets::default(), selection: None, restart: None, modern: None })
    }

    /// Viewer-only page. Original Graphics.gui supplies its palette, font,
    /// lower controls and art, while the three display rows are new.
    pub fn open_modern(game: &Path, art: &Art, choice: DisplayChoice,
        native: [u32; 2], modes: Vec<[u32; 2]>) -> Result<Self, String> {
        let mut screen = Self::open(game, art)?;
        screen.modern = Some(Modern { row: ModernRow::View, choice, native, modes, requested: None,
            draw_fps: modern_display::DrawFps::default(), requested_draw_fps: None,
            anti_aliasing: modern_display::AntiAliasing::default(), requested_anti_aliasing: None,
            anisotropic: modern_display::Anisotropic::default(), requested_anisotropic: None,
            smooth_animation: modern_display::SmoothAnimation::default(), requested_smooth_animation: None, list: None });
        screen.background = Self::modern_backdrop(&screen.layout, art);
        Ok(screen)
    }

    pub fn set_modern_host(&mut self, native: [u32; 2], modes: Vec<[u32; 2]>) {
        if let Some(modern) = &mut self.modern {
            if modern.native != native || modern.modes != modes { modern.list = None; }
            modern.native = native;
            modern.modes = modes;
        }
    }

    pub fn set_modern_choice(&mut self, choice: DisplayChoice) {
        if let Some(modern) = &mut self.modern {
            modern.choice = choice;
            modern.requested = None;
            modern.list = None;
        }
    }

    /// The open list's row and how much it offers.
    pub fn open_list(&self) -> Option<(&'static str, usize)> {
        let modern = self.modern.as_ref()?;
        let name = if modern.row == ModernRow::Ratio { "Aspect Ratio" } else { "Resolution" };
        modern.list.as_ref().map(|list| (name, list.labels.len()))
    }

    /// Where the chosen row's list stands: under the row, or higher if it
    /// would reach Back.
    fn list_rect(&self, count: usize) -> [i32; 4] {
        let row = self.modern.as_ref().unwrap().row;
        let [_, top, _, bottom] = row.rect(&self.layout);
        let [l, _, r, _] = self.layout.controls[row.value_key()].rect;
        let height = (bottom - top) * count as i32;
        let y = bottom.min(ModernRow::Back.rect(&self.layout)[1] - 1 - height);
        [l - LIST_MARGIN, y, r, y + height]
    }

    fn show_list(&mut self) {
        let modern = self.modern.as_mut().unwrap();
        let (labels, from): (Vec<_>, _) = if modern.row == ModernRow::Ratio {
            (Ratio::ALL.iter().map(|ratio| ratio.label().to_owned()).collect(),
                Ratio::ALL.iter().position(|&ratio| ratio == modern.choice.ratio).unwrap())
        } else {
            let sizes = modern_display::choices(modern.native, &modern.modes, modern.choice.mode, modern.choice.ratio);
            (sizes.iter().map(|[width, tall]| format!("{width}x{tall}")).collect(), nearest_size(&sizes, modern.choice.pixels))
        };
        if !labels.is_empty() { modern.list = Some(List { labels, at: from, from }); }
    }

    /// Everything typed or clicked while the list is open is the list's.
    fn list_input(&mut self, key: Key, settings: &mut Graphics) -> Action {
        let count = self.modern.as_ref().unwrap().list.as_ref().unwrap().labels.len();
        let [l, t, r, b] = self.list_rect(count);
        let modern = self.modern.as_mut().unwrap();
        let list = modern.list.as_mut().unwrap();
        let chosen = match key {
            Key::Up => { list.at = list.at.saturating_sub(1); return Action::Stay; }
            Key::Down | Key::Tab => { list.at = (list.at + 1).min(count - 1); return Action::Stay; }
            Key::Enter => Some(list.at),
            Key::Click(x, y) => ((l..r).contains(&x) && (t..b).contains(&y))
                .then(|| (y - t) as usize * count / (b - t) as usize),
            Key::Escape => None,
            _ => return Action::Stay,
        };
        let from = list.from;
        modern.list = None;
        // The same as going there with Left or Right, without the stops.
        match chosen {
            Some(at) => self.modern_choose(settings, at as i32 - from as i32),
            None => Action::Stay,
        }
    }

    pub fn take_modern_request(&mut self) -> Option<DisplayChoice> {
        self.modern.as_mut().and_then(|modern|modern.requested.take())
    }

    pub fn set_draw_fps(&mut self, draw_fps: modern_display::DrawFps) {
        if let Some(modern) = &mut self.modern {
            modern.draw_fps = draw_fps;
            modern.requested_draw_fps = None;
        }
    }

    pub fn take_draw_fps_request(&mut self) -> Option<modern_display::DrawFps> {
        self.modern.as_mut().and_then(|modern|modern.requested_draw_fps.take())
    }

    pub fn set_anti_aliasing(&mut self, choice: modern_display::AntiAliasing) {
        if let Some(modern) = &mut self.modern {
            modern.anti_aliasing = choice;
            modern.requested_anti_aliasing = None;
        }
    }

    pub fn take_anti_aliasing_request(&mut self) -> Option<modern_display::AntiAliasing> {
        self.modern.as_mut().and_then(|modern|modern.requested_anti_aliasing.take())
    }

    pub fn set_anisotropic(&mut self, choice: modern_display::Anisotropic) {
        if let Some(modern) = &mut self.modern {
            modern.anisotropic = choice;
            modern.requested_anisotropic = None;
        }
    }

    pub fn take_anisotropic_request(&mut self) -> Option<modern_display::Anisotropic> {
        self.modern.as_mut().and_then(|modern|modern.requested_anisotropic.take())
    }

    pub fn set_smooth_animation(&mut self, choice: modern_display::SmoothAnimation) {
        if let Some(modern) = &mut self.modern {
            modern.smooth_animation = choice;
            modern.requested_smooth_animation = None;
        }
    }

    pub fn take_smooth_animation_request(&mut self) -> Option<modern_display::SmoothAnimation> {
        self.modern.as_mut().and_then(|modern|modern.requested_smooth_animation.take())
    }

    pub fn resize(&mut self, art: &Art) {
        self.layout.resize(art.size(), false);
        self.background = if self.modern.is_some() { Self::modern_backdrop(&self.layout,art) }
            else { Self::backdrop(&self.layout, art) };
        if let Some((inventory,_)) = &self.devices { self.targets.refresh(inventory,art.size()[0] == 800); }
    }

    /// Explicit capability input. This does not identify a host GPU as Glide.
    pub fn set_high_resolution_available(&mut self, available: bool) {
        self.high_available = available;
    }

    /// The presentation owner supplies actual logical device facts. Existing
    /// callers without a profile retain their independently supplied 640/800
    /// capability; no legacy inventory is inferred from the host GPU.
    pub fn set_device_inventory(&mut self, inventory: Inventory, active: Device, high_resolution: bool) {
        self.set_high_resolution_available(active.supports_800());
        self.targets.refresh(&inventory,high_resolution);
        self.devices = Some((inventory, active));
        self.selection = None;
        self.restart = None;
    }

    /// Acknowledge a successful live presentation change. Choosing a row
    /// alone never changes the active-device marker or saved mode name.
    pub fn set_active_device(&mut self, active: Device, high_resolution: bool) {
        if self.devices.is_none() { return; }
        self.set_high_resolution_available(active.supports_800());
        self.devices.as_mut().unwrap().1 = active;
        self.targets.refresh(&self.devices.as_ref().unwrap().0,high_resolution);
        self.selection = None;
    }

    pub fn take_device_selection(&mut self) -> Option<DeviceAction> { self.selection.take() }
    pub fn has_device_inventory(&self) -> bool { self.devices.is_some() }

    pub fn modal_open(&self) -> bool { self.restart.is_some() }

    /// The frontend owns saving/restoring the actual system cursor. These
    /// are original GUI coordinates, not a claim about desktop adaptation.
    pub fn key_pointer(&self) -> Option<[i32; 2]> {
        let restart = self.restart.as_ref().filter(|r| r.key_pressed)?;
        let [l,t,r,b] = ANSWERS[restart.answer];
        Some([(l+r)/2, (t+b)/2+16])
    }

    /// Feed normal GUI pointer coordinates before MouseUp. Pointer movement
    /// cannot change the keyboard answer or its temporary held-Enter pointer.
    pub fn pointer_moved(&mut self, point: [i32; 2]) {
        if let Some(restart) = &mut self.restart {
            if !restart.key_pressed { restart.pointer = Some(point); }
        }
    }

    /// Call before input(), as for the Main menu's sound contract.
    pub fn sound(&self, key: Key) -> Option<&'static str> {
        if let Some(restart) = &self.restart {
            return match key {
                Key::Enter if !restart.key_pressed => Some("button1.aud"),
                Key::Left if restart.answer == 1 && !restart.key_pressed => Some("button1.aud"),
                Key::Right if restart.answer == 0 && !restart.key_pressed => Some("button1.aud"),
                _ => None,
            };
        }
        match key {
            Key::Left | Key::Right if self.open_list().is_some() => None,
            Key::Up | Key::Down | Key::Left | Key::Right | Key::Tab => Some("click.aud"),
            Key::Click(_,_) | Key::Enter => Some("intrface.aud"),
            _ => None,
        }
    }

    fn answer_restart(&mut self, answer: usize) {
        self.restart = None;
        self.dragging = false;
        if answer == 0 { self.selection = Some(DeviceAction::RestartSoftware); }
    }

    fn restart_input(&mut self, key: Key) -> Action {
        let restart = self.restart.as_mut().unwrap();
        match key {
            Key::Escape => {
                self.restart = None;
                self.dragging = false;
                return Action::Back;
            }
            Key::Release if restart.key_pressed => {
                let answer = restart.answer;
                self.answer_restart(answer);
            }
            _ if restart.key_pressed => {},
            Key::Left => restart.answer = 0,
            Key::Right => restart.answer = 1,
            Key::Enter => restart.key_pressed = true,
            Key::Click(x,y) => {
                restart.pointer = Some([x,y]);
                restart.mouse_pressed = answer_at([x,y]);
                self.dragging = restart.mouse_pressed.is_some();
            }
            Key::Drag(x,y) => restart.pointer = Some([x,y]),
            Key::MouseUp => {
                let hit = restart.pointer.and_then(answer_at);
                let pressed = restart.mouse_pressed.take();
                self.dragging = false;
                if let Some(answer) = pressed.filter(|answer| Some(*answer) == hit) {
                    self.answer_restart(answer);
                }
            }
            _ => {},
        }
        Action::Stay
    }

    fn available(&self, row: Row, high_resolution: bool) -> bool {
        if let Some(family) = row.family() {
            return self.devices.as_ref().is_some_and(|(inventory, _)| inventory.choice(family, high_resolution).is_some());
        }
        row != Row::High || self.high_available
    }

    fn backdrop(layout: &Layout, art: &Art) -> Canvas {
        let mut background = Canvas::new(layout.size[0], layout.size[1]);
        for key in [
            "BACKGROUND",
            "TITLE",
            "MODE",
            "RESOLUTION",
        ]
        .into_iter()
        .chain(ROWS.iter().filter(|r| r.family().is_none() && !matches!(r, Row::Low | Row::High)).map(|r| r.key()))
        {
            layout.draw(
                &mut background,
                art,
                key,
                key,
                layout.controls[key].rect,
                0,
                None,
            );
        }
        background
    }

    fn modern_backdrop(layout: &Layout, art: &Art) -> Canvas {
        let mut background = Canvas::new(layout.size[0], layout.size[1]);
        for key in ["BACKGROUND","TITLE","BACKTOMAIN"] {
            layout.draw(&mut background,art,key,key,layout.controls[key].rect,0,None);
        }
        for row in [Row::Lights,Row::Connor,Row::Monster,Row::Character,Row::Object,Row::Brightness] {
            let key = row.key();
            layout.draw(&mut background,art,key,key,modern_lower_rect(layout,key),0,None);
        }
        background
    }

    pub fn palette_changed(&mut self, art: &Art) {
        self.background = if self.modern.is_some() { Self::modern_backdrop(&self.layout,art) }
            else { Self::backdrop(&self.layout,art) };
    }

    /// Actual uploaded pixels outside dynamic values and the two cursor
    /// columns. The authored rectangles make the sample independent of
    /// selection/animation without assuming that a fixed crop is static.
    pub fn palette_sample(&self, rgba: &[u8], width: u32, height: u32) -> Option<Vec<u8>> {
        if self.modal_open() || self.open_list().is_some() { return None; }
        if (width,height) != (self.background.width,self.background.height) || rgba.len() != width as usize*height as usize*4 { return None; }
        let value_rect = |key| {
            if self.modern.is_some() {
                modern_lower_rect(&self.layout, key)
            } else {
                self.layout.controls[key].rect
            }
        };
        let mut dynamic: Vec<[i32; 4]> = ROWS.iter().filter_map(|row| row.value()).map(value_rect).collect();
        let track = value_rect("BRIGHTNESS_SLIDER");
        // Proportional glyphs need a mask that fits every possible value.
        let mut readout_bounds = self.layout.slider_percent_pixel_bounds(Row::Brightness.key(), track, "0%");
        for value in 1..=100 {
            let [left, top, right, bottom] = self.layout.slider_percent_pixel_bounds(
                Row::Brightness.key(), track, &format!("{value}%"),
            );
            readout_bounds[0] = readout_bounds[0].min(left);
            readout_bounds[1] = readout_bounds[1].min(top);
            readout_bounds[2] = readout_bounds[2].max(right);
            readout_bounds[3] = readout_bounds[3].max(bottom);
        }
        dynamic.push(readout_bounds);
        dynamic.extend([Row::DirectDraw, Row::Direct3D, Row::Glide, Row::Low, Row::High].map(|row| self.layout.controls[row.key()].rect));
        if self.modern.is_some() {
            dynamic.extend([ModernRow::View,ModernRow::Ratio,ModernRow::Resolution,ModernRow::DrawFps,ModernRow::AntiAliasing,ModernRow::Anisotropic,ModernRow::SmoothAnimation]
                .map(|row|row.rect(&self.layout)));
        }
        for key in ["CURSOR1","CURSOR2"] {
            let [l,_,r,_] = self.layout.controls[key].rect;
            dynamic.push([l,0,r,height as i32]);
        }
        let mut sample = Vec::new();
        for y in 0..height as i32 {
            for x in 0..width as i32 {
                if dynamic.iter().any(|&[l,t,r,b]| (l..r).contains(&x) && (t..b).contains(&y)) { continue; }
                let offset = (y as usize*width as usize+x as usize)*4;
                sample.extend_from_slice(&rgba[offset..offset+4]);
            }
        }
        Some(sample)
    }

    fn hit(&self, key: &str, x: i32, y: i32) -> bool {
        let [l, t, r, b] = self.layout.controls[key].rect;
        (l..r).contains(&x) && (t..=b).contains(&y)
    }

    fn brightness_at(&self, x: i32, settings: &mut Graphics) {
        let [l, _, r, _] = self.layout.controls["BRIGHTNESS_SLIDER"].rect;
        let travel = (r - l - 10).max(1);
        settings.brightness = ((100 * (x - l - 5).clamp(0, travel) + travel / 2) / travel) as u8;
    }

    fn choose(&mut self, settings: &mut Graphics) -> Action {
        if let Some(family) = self.row.family() {
            if let Some((_, active)) = &self.devices {
                match self.targets.activate(active, family) {
                    Ok(Some(Selection::Live(device))) => self.selection = Some(DeviceAction::Live(device)),
                    Ok(Some(Selection::ConfirmSoftwareRestart)) => {
                        self.selection = None;
                        self.dragging = false;
                        self.restart = Some(Restart { answer: 1, key_pressed: false, mouse_pressed: None, pointer: None });
                    }
                    Ok(None) => {},
                    Err(family) => self.selection = Some(DeviceAction::MissingTarget(family)),
                }
            }
            return Action::Stay;
        }
        match self.row {
            Row::Low => settings.high_resolution = false,
            // Q207: Enter dispatches retained focus without rechecking row
            // availability. Pointer/navigation filtering is separate, and
            // the presentation owner decides whether this request can apply.
            Row::High => settings.high_resolution = true,
            Row::Lights => settings.dynamic_lighting = !settings.dynamic_lighting,
            Row::Brightness => {}
            Row::Back => return Action::Back,
            row => {
                if let Some(bit) = row.shadow_bit() {
                    settings.shadow_mask ^= bit;
                }
            }
        }
        Action::Stay
    }

    pub fn input(&mut self, key: Key, settings: &mut Graphics) -> Action {
        if self.modern.is_some() { return self.modern_input(key, settings); }
        if self.restart.is_some() { return self.restart_input(key); }
        match key {
            Key::Escape => return Action::Back,
            Key::Up | Key::Down | Key::Tab => {
                let i = ROWS.iter().position(|r| *r == self.row).unwrap();
                let by = if key == Key::Up { ROWS.len() - 1 } else { 1 };
                self.row = (1..=ROWS.len()).map(|step| ROWS[(i + by * step) % ROWS.len()])
                    .find(|&row| self.available(row, settings.high_resolution)).unwrap();
            }
            Key::Click(x, y) => {
                for row in ROWS {
                    if self.available(row, settings.high_resolution) && (self.hit(row.key(), x, y) || row.value().is_some_and(|v| self.hit(v, x, y))) {
                        self.row = row;
                        if row == Row::Brightness {
                            self.dragging = self.hit("BRIGHTNESS_SLIDER", x, y);
                            if self.dragging {
                                self.brightness_at(x, settings);
                            }
                        } else {
                            return self.choose(settings);
                        }
                        break;
                    }
                }
            }
            Key::Drag(x, _) if self.dragging => self.brightness_at(x, settings),
            Key::MouseUp => self.dragging = false,
            Key::Left | Key::Right if self.row == Row::Brightness => {
                settings.brightness = if key == Key::Left {
                    settings.brightness.saturating_sub(1)
                } else {
                    settings.brightness.saturating_add(1).min(100)
                };
            }
            Key::Left | Key::Right => return self.choose(settings),
            Key::Enter => return self.choose(settings),
            _ => {}
        }
        Action::Stay
    }

    fn modern_input(&mut self, key: Key, settings: &mut Graphics) -> Action {
        if self.open_list().is_some() { return self.list_input(key, settings); }
        let row = self.modern.as_ref().unwrap().row;
        match key {
            Key::Escape => return Action::Back,
            Key::Up | Key::Down | Key::Tab => {
                let index = MODERN_ROWS.iter().position(|&candidate| candidate == row).unwrap();
                let offset = if key == Key::Up { MODERN_ROWS.len()-1 } else { 1 };
                self.modern.as_mut().unwrap().row = MODERN_ROWS[(index+offset)%MODERN_ROWS.len()];
            }
            Key::Click(x,y) => {
                let Some(clicked) = MODERN_ROWS.into_iter().find(|candidate| {
                    let [l,t,r,b] = candidate.rect(&self.layout);
                    let label_hit = (l..r).contains(&x) && (t..=b).contains(&y);
                    let value_hit = candidate.legacy().and_then(Row::value).is_some_and(|key| {
                        let [l,t,r,b] = modern_lower_rect(&self.layout,key);
                        (l..r).contains(&x) && (t..=b).contains(&y)
                    });
                    label_hit || value_hit
                }) else { return Action::Stay };
                self.modern.as_mut().unwrap().row = clicked;
                if clicked == ModernRow::Brightness {
                    let [l,t,r,b] = modern_lower_rect(&self.layout,"BRIGHTNESS_SLIDER");
                    self.dragging = (l..r).contains(&x) && (t..=b).contains(&y);
                    if self.dragging { self.brightness_at(x,settings); }
                    return Action::Stay;
                }
                if clicked.has_list() {
                    self.show_list();
                    return Action::Stay;
                }
                return self.modern_choose(settings,1);
            }
            Key::Drag(x,_) if self.dragging => self.brightness_at(x,settings),
            Key::MouseUp => self.dragging = false,
            Key::Left | Key::Right if row == ModernRow::Brightness => {
                settings.brightness = if key == Key::Left { settings.brightness.saturating_sub(1) }
                    else { settings.brightness.saturating_add(1).min(100) };
            }
            Key::Enter if row.has_list() => self.show_list(),
            Key::Left | Key::Right | Key::Enter => {
                return self.modern_choose(settings,if key == Key::Left {-1} else {1});
            }
            _ => {}
        }
        Action::Stay
    }

    fn modern_choose(&mut self, settings: &mut Graphics, direction: i32) -> Action {
        let modern = self.modern.as_mut().unwrap();
        match modern.row {
            ModernRow::DrawFps => {
                modern.draw_fps = modern.draw_fps.step(direction);
                modern.requested_draw_fps = Some(modern.draw_fps);
            }
            ModernRow::AntiAliasing => {
                modern.anti_aliasing = modern.anti_aliasing.step(direction);
                modern.requested_anti_aliasing = Some(modern.anti_aliasing);
            }
            ModernRow::Anisotropic => {
                modern.anisotropic = modern.anisotropic.step(direction);
                modern.requested_anisotropic = Some(modern.anisotropic);
            }
            ModernRow::SmoothAnimation => {
                modern.smooth_animation = modern.smooth_animation.other();
                modern.requested_smooth_animation = Some(modern.smooth_animation);
            }
            ModernRow::View | ModernRow::Ratio | ModernRow::Resolution => {
                let old = modern.choice;
                let mut next = old;
                match modern.row {
                    ModernRow::View => {
                        next.mode = if old.mode == ViewMode::Windowed { ViewMode::Fullscreen }
                            else { ViewMode::Windowed };
                    }
                    ModernRow::Ratio => {
                        let index = Ratio::ALL.iter().position(|&ratio|ratio == old.ratio).unwrap() as i32;
                        next.ratio = Ratio::ALL[(index+direction).rem_euclid(Ratio::ALL.len() as i32) as usize];
                    }
                    _ => {}
                }
                let options = modern_display::choices(modern.native,&modern.modes,next.mode,next.ratio);
                if options.is_empty() {
                    if modern.row == ModernRow::View && next.mode == ViewMode::Fullscreen {
                        // A windowed ratio may have no exclusive counterpart.
                        // Use the monitor's largest advertised mode so the
                        // View Mode control still enters real fullscreen.
                        if let Some(&pixels) = modern.modes.iter()
                            .filter(|&&pixels| pixels[0] <= modern.native[0] && pixels[1] <= modern.native[1])
                            .max_by_key(|&&pixels| (u64::from(pixels[0])*u64::from(pixels[1]),pixels[0])) {
                            next.pixels = pixels;
                            next.ratio = Ratio::nearest(pixels);
                            modern.requested = Some(next);
                        }
                        return Action::Stay;
                    }
                    // Show every requested ratio, even when this monitor
                    // advertises no fullscreen mode for it. The preview is
                    // not written to preferences or sent to the host.
                    if modern.row == ModernRow::Ratio { modern.choice.ratio = next.ratio; }
                    return Action::Stay;
                }
                next.pixels = if modern.row == ModernRow::Resolution {
                    let index = nearest_size(&options, old.pixels);
                    options[(index as i32+direction).rem_euclid(options.len() as i32) as usize]
                } else if modern.row == ModernRow::View && next.mode == ViewMode::Windowed
                    && old.pixels == modern.native {
                    *options.iter().rfind(|&&pixels|pixels[0] < modern.native[0]
                        && pixels[1] < modern.native[1]).unwrap_or(options.first().unwrap())
                } else if options.contains(&old.pixels) { old.pixels }
                else { *options.iter().rfind(|&&pixels|pixels[0] <= old.pixels[0] && pixels[1] <= old.pixels[1]).unwrap_or(options.first().unwrap()) };
                if next != old { modern.requested = Some(next); }
            }
            ModernRow::Lights => settings.dynamic_lighting = !settings.dynamic_lighting,
            ModernRow::Connor | ModernRow::Monster | ModernRow::Character | ModernRow::Object => {
                settings.shadow_mask ^= modern.row.legacy().unwrap().shadow_bit().unwrap();
            }
            ModernRow::Brightness => {},
            ModernRow::Back => return Action::Back,
        }
        Action::Stay
    }

    fn modern_render(&self, settings: &Graphics, art: &Art, frame: usize) -> Canvas {
        let modern = self.modern.as_ref().unwrap();
        let mut out = self.background.clone();
        let options = modern_display::choices(modern.native,&modern.modes,modern.choice.mode,modern.choice.ratio);
        let ratio_value = if modern.choice.ratio.matches_pixels(modern.choice.pixels) {
            modern.choice.ratio.label().to_owned()
        } else {
            format!("{} {:.2}:1",if modern.choice.pixels == modern.native { "Native" } else { "Custom" },
                modern.choice.pixels[0] as f64/modern.choice.pixels[1].max(1) as f64)
        };
        for (row,label,value,label_key,value_key) in [
            (ModernRow::View,"View Mode",modern.choice.mode.label().to_owned(),"MODE","DIRECTDRAW"),
            (ModernRow::Ratio,"Aspect Ratio",ratio_value,"MODE","DIRECTDRAW"),
            (ModernRow::Resolution,"Resolution",if options.is_empty() { "Unavailable".into() }
                else { format!("{}x{}",modern.choice.pixels[0],modern.choice.pixels[1]) },"RESOLUTION","640X480"),
            (ModernRow::DrawFps,"Draw FPS",modern.draw_fps.label(),"RESOLUTION","640X480"),
            (ModernRow::AntiAliasing,"Anti-Aliasing",modern.anti_aliasing.label().to_owned(),"RESOLUTION","640X480"),
            (ModernRow::Anisotropic,"Anisotropic",modern.anisotropic.label(),"RESOLUTION","640X480"),
            (ModernRow::SmoothAnimation,"Smooth Animation",modern.smooth_animation.label().to_owned(),"RESOLUTION","640X480"),
        ] {
            let [_,t,_,b] = row.rect(&self.layout);
            let [l,_,r,_] = self.layout.controls[label_key].rect;
            let [vl,_,vr,_] = self.layout.controls[value_key].rect;
            self.layout.draw(&mut out,art,label_key,label_key,[l,t,r,b],0,Some(label));
            self.layout.draw(&mut out,art,value_key,value_key,[vl,t,vr,b],0,Some(&value));
        }
        for row in [Row::Lights,Row::Connor,Row::Monster,Row::Character,Row::Object,Row::Brightness] {
            let key = row.value().unwrap();
            let rect = modern_lower_rect(&self.layout,key);
            if row == Row::Brightness {
                self.layout.draw(&mut out,art,key,key,rect,0,None);
                let [l,t,r,b] = rect;
                let x = l+i32::from(settings.brightness)*(r-l-10)/100;
                self.layout.draw(&mut out,art,key,key,[x,t,x+10,b],1,None);
                self.layout.draw_slider_percent(&mut out,art,row.key(),rect,
                    u16::from(settings.brightness));
            } else {
                let enabled = if row == Row::Lights { settings.dynamic_lighting }
                    else { settings.shadow_mask & row.shadow_bit().unwrap() != 0 };
                self.layout.draw(&mut out,art,key,key,rect,0,Some(if enabled {"On"} else {"Off"}));
            }
        }
        let selected = modern.row.rect(&self.layout);
        for key in ["CURSOR1","CURSOR2"] {
            let [l,t,r,b] = self.layout.controls[key].rect;
            let y = (selected[1]+selected[3]-(b-t))/2;
            self.layout.draw(&mut out,art,key,key,[l,y,r,y+(b-t)],frame,None);
        }
        if let Some(list) = &modern.list { self.draw_list(&mut out, art, list); }
        out
    }

    fn draw_list(&self, out: &mut Canvas, art: &Art, list: &List) {
        let key = self.modern.as_ref().unwrap().row.value_key();
        let [l, t, r, b] = self.list_rect(list.labels.len());
        let height = (b - t) / list.labels.len() as i32;
        let gold = self.layout.text_color(key, art);
        out.fill([l - 1, t - 1, r + 1, b + 1], gold, 1.0);
        out.fill([l, t, r, b], [0; 3], 1.0);
        for (i, label) in list.labels.iter().enumerate() {
            let y = t + height * i as i32;
            if i == list.at {
                out.fill([l, y, r, y + height], gold.map(|v| (u32::from(v) * MARK_PERCENT / 100) as u8), 1.0);
            }
            self.layout.draw(out, art, key, key, [l + LIST_MARGIN, y, r, y + height], 0, Some(label));
        }
    }

    pub fn render(&self, settings: &Graphics, art: &Art, frame: usize) -> Canvas {
        if self.modern.is_some() { return self.modern_render(settings,art,frame); }
        let mut out = self.background.clone();
        for row in [Row::DirectDraw, Row::Direct3D, Row::Glide, Row::Low, Row::High] {
            let key = row.key();
            let selected = match row {
                Row::Low => !settings.high_resolution,
                Row::High => settings.high_resolution,
                _ => self.devices.as_ref().is_some_and(|(_, active)| row.family() == Some(active.family)),
            };
            let label = row.caption(&self.layout, art);
            let marked = if selected { format!("> {label} <") } else { label.to_owned() };
            let rect = self.layout.controls[key].rect;
            // Until a caller supplies an inventory, preserve the existing
            // backdrop labels instead of asserting historical availability.
            if self.available(row, settings.high_resolution) || (row.family().is_some() && self.devices.is_none()) {
                self.layout.draw(&mut out, art, key, key, rect, 0, Some(&marked));
            } else {
                let mut glyphs = Canvas::new(out.width, out.height);
                self.layout.draw(&mut glyphs, art, key, key, rect, 0, Some(&marked));
                for y in rect[1].max(0)..rect[3].min(out.height as i32) {
                    for x in rect[0].max(0)..rect[2].min(out.width as i32) {
                        let p = (y as usize * out.width as usize + x as usize) * 4;
                        if (x+y)%2 == 0 && glyphs.rgba[p+3] != 0 {
                            out.rgba[p..p+4].copy_from_slice(&glyphs.rgba[p..p+4]);
                        }
                    }
                }
            }
        }
        for row in ROWS {
            let Some(key) = row.value() else { continue };
            let rect = self.layout.controls[key].rect;
            if row == Row::Brightness {
                self.layout.draw(&mut out, art, key, key, rect, 0, None);
                let [l, t, r, b] = rect;
                let x = l + i32::from(settings.brightness) * (r - l - 10) / 100;
                self.layout
                    .draw(&mut out, art, key, key, [x, t, x + 10, b], 1, None);
                self.layout.draw_slider_percent(&mut out,art,row.key(),rect,
                    u16::from(settings.brightness));
            } else {
                let enabled = if row == Row::Lights {
                    settings.dynamic_lighting
                } else {
                    settings.shadow_mask & row.shadow_bit().unwrap() != 0
                };
                self.layout.draw(
                    &mut out,
                    art,
                    key,
                    key,
                    rect,
                    0,
                    Some(if enabled { "On" } else { "Off" }),
                );
            }
        }
        let selected = self.layout.controls[self.row.key()].rect;
        for key in ["CURSOR1", "CURSOR2"] {
            let [l, t, r, b] = self.layout.controls[key].rect;
            let y = (selected[1] + selected[3] - (b - t)) / 2;
            self.layout
                .draw(&mut out, art, key, key, [l, y, r, y + (b - t)], frame, None);
        }
        if let Some(restart) = &self.restart {
            self.layout.draw(&mut out,art,"POP_BKGND","POP_BKGND",[140,135,500,255],0,None);
            for (i, line) in question_lines(art.label(169)).iter().enumerate() {
                let key = ["TEXT1","TEXT2","TEXT3"][i];
                let top = 152 + i as i32 * 18;
                self.layout.draw(&mut out,art,key,key,[170,top,470,top+20],0,Some(line));
            }
            for (answer, rect) in ANSWERS.into_iter().enumerate() {
                let key = if answer == restart.answer { "BTN2" } else { "BTN1" };
                let pressed = (restart.key_pressed && answer == restart.answer)
                    || (restart.mouse_pressed == Some(answer) && restart.pointer.and_then(answer_at) == Some(answer));
                self.layout.draw(&mut out,art,key,key,rect,usize::from(pressed),Some(""));
                if let Some(text) = self.layout.controls[key].text {
                    let font = &self.layout.fonts[&text.font];
                    let mut caption = art.label(if answer == 0 {29} else {35});
                    while !caption.is_empty() && crate::gui_draw::text_width(font,caption) > rect[2]-rect[0] {
                        caption = &caption[..caption.char_indices().next_back().unwrap().0];
                    }
                    let caption_rect = rect.map(|edge| edge + i32::from(pressed));
                    out.text(caption_rect,font,text.justification,caption,1.0,&art.palette);
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires KQ8_GAME_DIR"]
    fn modern_graphics_menu_changes_only_acknowledged_display_and_keeps_original_controls() {
        let path = std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR");
        let mut art = Art::open(Path::new(&path)).unwrap();
        let native = [3440,1440];
        let modes = vec![[3440,1440],[2560,1080]];
        let initial = DisplayChoice { mode: ViewMode::Windowed, ratio: Ratio::FourThree, pixels: [640,480] };
        for high_art in [false,true] {
            art.resize(high_art);
            let mut screen = Screen::open_modern(Path::new(&path),&art,initial,native,modes.clone()).unwrap();
            let view = ModernRow::View.rect(&screen.layout);
            let ratio = ModernRow::Ratio.rect(&screen.layout);
            let resolution = ModernRow::Resolution.rect(&screen.layout);
            let draw_fps = ModernRow::DrawFps.rect(&screen.layout);
            let anti_aliasing = ModernRow::AntiAliasing.rect(&screen.layout);
            let anisotropic = ModernRow::Anisotropic.rect(&screen.layout);
            let lights = ModernRow::Lights.rect(&screen.layout);
            assert_eq!(view[1],screen.layout.controls["TITLE"].rect[3]);
            assert_eq!(ratio[1],view[3]);
            assert_eq!(resolution[1],ratio[3]);
            assert_eq!(draw_fps[1],resolution[3]);
            assert_eq!(anti_aliasing[1],draw_fps[3]);
            assert_eq!(anisotropic[1],anti_aliasing[3]);
            let smooth = ModernRow::SmoothAnimation.rect(&screen.layout);
            assert_eq!(smooth[1],anisotropic[3]);
            assert_eq!(lights[1],smooth[3]);
            assert_eq!(ModernRow::Connor.rect(&screen.layout)[1],lights[3]);
            assert!(ModernRow::Brightness.rect(&screen.layout)[3] < ModernRow::Back.rect(&screen.layout)[1]);
            let mut graphics = Graphics::default();
            let click = |screen: &Screen, row: ModernRow| {
                let [l,t,r,b] = row.rect(&screen.layout);
                Key::Click((l+r)/2,(t+b)/2)
            };
            let picture = screen.render(&graphics,&art,0);
            assert_eq!([picture.width,picture.height],art.size());
            let [_,top,right,bottom] = modern_lower_rect(&screen.layout,"BRIGHTNESS_SLIDER");
            let font_id = screen.layout.controls["BRIGHTNESS"].text.unwrap().font;
            let width = crate::gui_draw::text_width(&screen.layout.fonts[&font_id],"100%");
            assert!(right+8+width < art.size()[0] as i32-10,
                "Brightness percentage must fit beside the bar");
            let changed = Graphics { brightness: 100, ..graphics.clone() };
            let changed_picture = screen.render(&changed,&art,0);
            assert!((top..bottom).any(|y| (right+8..right+8+width).any(|x|
                picture.at(x as u32,y as u32) != changed_picture.at(x as u32,y as u32))),
                "Brightness percentage must update outside the selector");
            assert!(
                screen.palette_sample(&picture.rgba, picture.width, picture.height)
                    == screen.palette_sample(&changed_picture.rgba, changed_picture.width, changed_picture.height),
                "palette sample must stay stable while the brightness readout changes"
            );
            for (row,key,text) in [(ModernRow::View,"MODE","View Mode"),
                (ModernRow::Ratio,"MODE","Aspect Ratio"),
                (ModernRow::Resolution,"RESOLUTION","Resolution"),
                (ModernRow::DrawFps,"RESOLUTION","Draw FPS"),
                (ModernRow::AntiAliasing,"RESOLUTION","Anti-Aliasing"),
                (ModernRow::Anisotropic,"RESOLUTION","Anisotropic"),
                (ModernRow::SmoothAnimation,"RESOLUTION","Smooth Animation")] {
                let [l,t,_,b] = row.rect(&screen.layout);
                let right = screen.layout.controls[key].rect[2];
                let font = screen.layout.controls[key].text.unwrap().font;
                assert!(crate::gui_draw::text_width(&screen.layout.fonts[&font],text) <= right-l,"{text} must fit its column");
                let rect = [l,t,right,b];
                let mut expected = Canvas::new(picture.width,picture.height);
                screen.layout.draw(&mut expected,&art,key,key,rect,0,Some(text));
                let mut glyphs = 0;
                for y in t..b { for x in l..right {
                    if expected.at(x as u32,y as u32)[3] == 0 { continue; }
                    assert_eq!(picture.at(x as u32,y as u32),expected.at(x as u32,y as u32),"{text} at {x},{y}");
                    glyphs += 1;
                }}
                assert!(glyphs > 0,"{text} must render a visible caption");
            }
            assert_eq!(screen.input(click(&screen,ModernRow::View),&mut graphics),Action::Stay);
            assert_eq!(screen.take_modern_request(),Some(DisplayChoice {
                mode: ViewMode::Fullscreen, ratio: Ratio::TwentyOneNine, pixels: native }),
                "fullscreen uses the monitor's advertised mode when 4:3 is unavailable");
            screen.input(click(&screen,ModernRow::Ratio),&mut graphics);
            assert_eq!((screen.open_list(),screen.take_modern_request()),(Some(("Aspect Ratio",7)),None));
            screen.input(Key::Down,&mut graphics);
            screen.input(Key::Enter,&mut graphics);
            let ratio_request = screen.take_modern_request().unwrap();
            assert_eq!(ratio_request.ratio,Ratio::FiveFour);
            assert_eq!(ratio_request.pixels,[960,768]);
            // A request is not a committed menu choice. Host acknowledgement
            // must explicitly refresh it before the next selection.
            screen.set_modern_choice(ratio_request);
            screen.input(Key::Right,&mut graphics);
            let next = screen.take_modern_request().unwrap();
            assert_eq!(next.ratio,Ratio::ThreeTwo);
            assert_eq!(next.pixels,[720,480]);
            screen.set_modern_choice(next);
            screen.input(Key::Right,&mut graphics);
            let next = screen.take_modern_request().unwrap();
            assert_eq!(next.ratio,Ratio::SixteenNine);
            screen.set_modern_choice(next);
            screen.input(click(&screen,ModernRow::Lights),&mut graphics);
            assert!(graphics.dynamic_lighting);
            assert_eq!(screen.take_modern_request(),None);
            let [l,t,r,b] = modern_lower_rect(&screen.layout,"BRIGHTNESS_SLIDER");
            screen.input(Key::Click(l+1,(t+b)/2),&mut graphics);
            assert_eq!(graphics.brightness,0,"left end of the displayed bar must be clickable");
            assert!(screen.dragging);
            screen.input(Key::MouseUp,&mut graphics);
            screen.input(Key::Click(r-1,(t+b)/2),&mut graphics);
            assert_eq!(graphics.brightness,100,"right end of the displayed bar must be clickable");
            screen.input(Key::Drag(l+1,(t+b)/2),&mut graphics);
            assert_eq!(graphics.brightness,0,"the displayed bar must remain draggable");
            screen.input(Key::MouseUp,&mut graphics);
            assert!(!screen.dragging);
            for expected in [90,120,15,30,60] {
                screen.input(click(&screen,ModernRow::DrawFps),&mut graphics);
                assert_eq!(screen.take_draw_fps_request().unwrap().fps,expected);
                assert_eq!(screen.take_modern_request(),None);
            }
            for expected in [modern_display::AntiAliasing::Smaa,
                modern_display::AntiAliasing::Fxaa,modern_display::AntiAliasing::Off] {
                screen.input(click(&screen,ModernRow::AntiAliasing),&mut graphics);
                assert_eq!(screen.take_anti_aliasing_request(),Some(expected));
                assert_eq!(screen.take_modern_request(),None);
            }
            for expected in [8,16,1,4] {
                screen.input(click(&screen,ModernRow::Anisotropic),&mut graphics);
                assert_eq!(screen.take_anisotropic_request(),Some(modern_display::Anisotropic { level: expected }));
                assert_eq!(screen.take_modern_request(),None);
            }
            for (key,on) in [(click(&screen,ModernRow::SmoothAnimation),true),(Key::Left,false),(Key::Right,true),(Key::Enter,false)] {
                screen.input(key,&mut graphics);
                assert_eq!(screen.take_smooth_animation_request(),Some(modern_display::SmoothAnimation { on }));
                assert_eq!(screen.take_smooth_animation_request(),None);
                assert_eq!(screen.take_modern_request(),None);
            }
            let off = screen.render(&graphics,&art,0);
            screen.set_smooth_animation(modern_display::SmoothAnimation { on: true });
            assert_eq!(screen.take_smooth_animation_request(),None,"showing the live state is not a choice");
            let on = screen.render(&graphics,&art,0);
            assert!(off.rgba != on.rgba,"the row shows On and Off");
            assert!(screen.palette_sample(&off.rgba,off.width,off.height) == screen.palette_sample(&on.rgba,on.width,on.height));
            screen.input(click(&screen,ModernRow::Back),&mut graphics);
            assert_eq!(screen.input(Key::Enter,&mut graphics),Action::Back);
        }
        let fullscreen = DisplayChoice { mode: ViewMode::Fullscreen,
            ratio: Ratio::SixteenNine, pixels: [3440,1440] };
        let mut screen = Screen::open_modern(Path::new(&path),&art,fullscreen,native,vec![native]).unwrap();
        let mut graphics = Graphics::default();
        screen.modern.as_mut().unwrap().row = ModernRow::Ratio;
        screen.input(Key::Right,&mut graphics);
        assert_eq!(screen.modern.as_ref().unwrap().choice.ratio,Ratio::SixteenTen);
        assert_eq!(screen.take_modern_request(),None,"unavailable ratio is a local preview");
        screen.input(Key::Right,&mut graphics);
        assert_eq!(screen.modern.as_ref().unwrap().choice.ratio,Ratio::SixteenTen,
            "supported request still waits for acknowledgement");
        assert_eq!(screen.take_modern_request(),Some(DisplayChoice {
            mode: ViewMode::Fullscreen, ratio: Ratio::TwentyOneNine, pixels: native }));

        let remote_native = [2580,1328];
        let wide_window = DisplayChoice { mode: ViewMode::Windowed,
            ratio: Ratio::TwentyOneNine, pixels: [1920,800] };
        let mut screen = Screen::open_modern(Path::new(&path),&art,wide_window,
            remote_native,vec![remote_native]).unwrap();
        screen.input(Key::Enter,&mut graphics);
        assert_eq!(screen.take_modern_request(),Some(DisplayChoice {
            mode: ViewMode::Fullscreen, ratio: Ratio::SixteenNine, pixels: remote_native }),
            "an unsupported windowed ratio falls back to the monitor's advertised fullscreen mode");
        assert_eq!(screen.modern.as_ref().unwrap().choice,wide_window,
            "the displayed choice changes only after host acceptance");
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR"]
    fn the_resolution_row_opens_a_list_and_asks_once_for_the_chosen_size() {
        let path = std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR");
        let mut art = Art::open(Path::new(&path)).unwrap();
        let middle = |[l,t,r,b]: [i32; 4]| Key::Click((l+r)/2,(t+b)/2);
        for high_art in [false,true] {
            art.resize(high_art);
            let native = [3840,2160];
            let now = DisplayChoice { mode: ViewMode::Windowed, ratio: Ratio::FourThree, pixels: [1024,768] };
            let open = |choice| Screen::open_modern(Path::new(&path),&art,choice,native,vec![]).unwrap();
            let mut graphics = Graphics::default();
            let mut screen = open(now);
            let row = middle(ModernRow::Resolution.rect(&screen.layout));
            let line = |screen: &Screen, i: i32| {
                let count = screen.open_list().unwrap().1;
                let [l,t,r,b] = screen.list_rect(count);
                let height = (b-t)/count as i32;
                middle([l,t+height*i,r,t+height*(i+1)])
            };
            let closed = screen.render(&graphics,&art,0);

            // Open, and back out in both ways: nothing changes.
            for leave in [Key::Escape,middle(ModernRow::Lights.rect(&screen.layout)),Key::Click(1,1)] {
                assert_eq!(screen.input(row,&mut graphics),Action::Stay);
                let list = screen.modern.as_ref().unwrap().list.as_ref().unwrap();
                assert_eq!((list.labels.join(" "),list.at),
                    ("640x480 800x600 1024x768 1280x960 1440x1080 1600x1200 1920x1440 2048x1536".into(),2));
                assert_eq!(screen.open_list(),Some(("Resolution",8)));
                assert!(screen.render(&graphics,&art,0).rgba != closed.rgba);
                // The label of Dynamic Lighting is beside the list, not under it.
                assert_eq!(screen.input(leave,&mut graphics),Action::Stay);
                assert!(screen.open_list().is_none() && !graphics.dynamic_lighting,"{leave:?}");
                assert_eq!(screen.take_modern_request(),None);
            }
            assert_eq!(screen.input(Key::Escape,&mut graphics),Action::Back);

            // Every size is one click away.
            for (i,pixels) in [(0,[640,480]),(5,[1600,1200]),(7,[2048,1536])] {
                screen.input(row,&mut graphics);
                assert_eq!(screen.take_modern_request(),None,"opening asks for nothing");
                screen.input(line(&screen,i),&mut graphics);
                assert_eq!(screen.take_modern_request(),Some(DisplayChoice { pixels, ..now }));
                assert!(screen.open_list().is_none());
            }
            screen.input(row,&mut graphics);
            screen.input(line(&screen,2),&mut graphics);
            assert_eq!(screen.take_modern_request(),None,"it is this size already");

            // The same with keys; the mark stops at both ends.
            assert_eq!(screen.modern.as_ref().unwrap().row,ModernRow::Resolution);
            for (key,times,pixels) in [(Key::Down,1,[1280,960]),(Key::Down,20,[2048,1536]),(Key::Up,20,[640,480])] {
                screen.input(Key::Enter,&mut graphics);
                for _ in 0..times { screen.input(key,&mut graphics); }
                for sideways in [Key::Left,Key::Right] {
                    assert_eq!(screen.sound(sideways),None);
                    screen.input(sideways,&mut graphics);
                }
                assert_eq!(screen.take_modern_request(),None);
                screen.input(Key::Enter,&mut graphics);
                assert_eq!(screen.take_modern_request(),Some(DisplayChoice { pixels, ..now }));
            }
            // Closed, Left and Right still go one size.
            for (key,pixels) in [(Key::Right,[1280,960]),(Key::Left,[800,600])] {
                screen.input(key,&mut graphics);
                assert_eq!(screen.take_modern_request(),Some(DisplayChoice { pixels, ..now }));
            }

            // Other sizes or a changed display close it; the same ones do not.
            screen.input(row,&mut graphics);
            screen.set_modern_host(native,vec![]);
            assert!(screen.open_list().is_some());
            screen.set_modern_host([1920,1080],vec![]);
            assert!(screen.open_list().is_none());
            screen.input(row,&mut graphics);
            screen.set_modern_choice(now);
            assert!(screen.open_list().is_none());

            // Nothing to offer: nothing opens.
            let mut none = open(DisplayChoice { mode: ViewMode::Fullscreen, ..now });
            none.input(row,&mut graphics);
            assert!(none.open_list().is_none());
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR"]
    fn the_aspect_ratio_row_opens_the_same_list() {
        let path = std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR");
        let mut art = Art::open(Path::new(&path)).unwrap();
        let native = [3840,2160];
        for high_art in [false,true] {
            art.resize(high_art);
            let mut graphics = Graphics::default();
            let now = DisplayChoice { mode: ViewMode::Windowed, ratio: Ratio::FourThree, pixels: [1920,1440] };
            let mut screen = Screen::open_modern(Path::new(&path),&art,now,native,vec![]).unwrap();
            let [l,t,r,b] = ModernRow::Ratio.rect(&screen.layout);
            let row = Key::Click((l+r)/2,(t+b)/2);
            let closed = screen.render(&graphics,&art,0);
            screen.input(row,&mut graphics);
            assert_eq!((screen.open_list(),screen.take_modern_request()),(Some(("Aspect Ratio",7)),None));
            assert_eq!(screen.list_rect(7)[1],b,"it hangs under its own row");
            assert!(screen.render(&graphics,&art,0).rgba != closed.rgba);
            let font = &screen.layout.fonts[&screen.layout.controls["DIRECTDRAW"].text.unwrap().font];
            let [left,top,right,bottom] = screen.list_rect(7);
            assert!(left > screen.layout.controls["MODE"].rect[2] && bottom < ModernRow::Back.rect(&screen.layout)[1]);
            for ratio in Ratio::ALL { assert!(crate::gui_draw::text_width(font,ratio.label()) <= right-left-LIST_MARGIN); }
            assert_eq!(screen.input(Key::Escape,&mut graphics),Action::Stay);
            assert_eq!((screen.open_list(),screen.take_modern_request()),(None,None));
            // One click for every ratio; its nearest size is asked for once.
            for (i,ratio) in Ratio::ALL.into_iter().enumerate() {
                screen.input(row,&mut graphics);
                let height = (bottom-top)/7;
                screen.input(Key::Click(right-5,top+height*i as i32+height/2),&mut graphics);
                assert!(screen.open_list().is_none());
                let request = screen.take_modern_request();
                if ratio == now.ratio { assert_eq!(request,None,"it is this ratio already"); continue; }
                let request = request.unwrap();
                assert_eq!((request.mode,request.ratio),(now.mode,ratio));
                assert!(ratio.matches_pixels(request.pixels),"{request:?}");
            }
        }
        // A ratio this monitor can't show in fullscreen is only a preview.
        let full = DisplayChoice { mode: ViewMode::Fullscreen, ratio: Ratio::SixteenNine, pixels: native };
        let mut screen = Screen::open_modern(Path::new(&path),&art,full,native,vec![native]).unwrap();
        let mut graphics = Graphics::default();
        for key in [Key::Down,Key::Enter,Key::Up,Key::Enter] { screen.input(key,&mut graphics); }
        assert_eq!((screen.modern.as_ref().unwrap().choice.ratio,screen.take_modern_request()),(Ratio::ThreeTwo,None));
        for key in [Key::Down,Key::Enter] { screen.input(key,&mut graphics); }
        assert!(screen.open_list().is_none(),"no sizes, no list");
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR"]
    fn the_longest_resolution_lists_fit_the_page() {
        let path = std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR");
        let mut art = Art::open(Path::new(&path)).unwrap();
        for high_art in [false,true] {
            art.resize(high_art);
            for ratio in Ratio::ALL {
                let choice = DisplayChoice { mode: ViewMode::Windowed, ratio, pixels: [640,480] };
                let mut screen = Screen::open_modern(Path::new(&path),&art,choice,[16384,16384],vec![]).unwrap();
                screen.modern.as_mut().unwrap().row = ModernRow::Resolution;
                screen.input(Key::Enter,&mut Graphics::default());
                let sizes = screen.modern.as_ref().unwrap().list.as_ref().unwrap().labels.clone();
                let layout = &screen.layout;
                let value = ModernRow::Resolution.value_key();
                let font = &layout.fonts[&layout.controls[value].text.unwrap().font];
                // One more, as with a monitor's own size of that shape.
                for count in [sizes.len(),sizes.len()+1] {
                    let [l,t,r,b] = screen.list_rect(count);
                    println!("{high_art} {}: {count} sizes in {:?}",ratio.label(),[l,t,r,b]);
                    assert!(t >= layout.controls["TITLE"].rect[3] && b < ModernRow::Back.rect(layout)[1],"{count} sizes");
                    let label = layout.controls["RESOLUTION"].rect;
                    assert!(l > label[2] && r < art.size()[0] as i32,"the row labels stay free");
                    assert!((b-t)/count as i32 >= font.char_height);
                }
                for text in sizes {
                    let [l,_,r,_] = screen.list_rect(1);
                    assert!(crate::gui_draw::text_width(font,&text) <= r-l-LIST_MARGIN,"{text} is cut");
                }
            }
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR; headless original-data device menu matrix"]
    fn graphics_device_menu_grouped_original_data_selection_and_availability() {
        use crate::graphics_devices::GlideBoard;
        let path = std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR");
        let game = Path::new(&path);
        let mut art = Art::open(game).unwrap();
        let software = Device::software(true);
        let d3d = Device::direct3d("display", true);
        let glide = Device::glide(true, Some(GlideBoard { board_type: 0, framebuffer_mb: 4 }));
        let center = |screen: &Screen, row: Row| {
            let [l,t,r,b] = screen.layout.controls[row.key()].rect;
            Key::Click((l+r)/2, (t+b)/2)
        };
        let assert_row = |screen: &Screen, settings: &Graphics, art: &Art, row: Row, text: &str, enabled: bool| {
            let actual = screen.render(settings, art, 0);
            let key = row.key();
            let [l,t,r,b] = screen.layout.controls[key].rect;
            let mut glyphs = Canvas::new(actual.width, actual.height);
            screen.layout.draw(&mut glyphs, art, key, key, [l,t,r,b], 0, Some(text));
            let mut visible = 0;
            let mut skipped = 0;
            for y in t..b { for x in l..r {
                let pixel = glyphs.at(x as u32, y as u32);
                if pixel[3] == 0 { continue; }
                if enabled || (x+y)%2 == 0 {
                    assert_eq!(actual.at(x as u32,y as u32), pixel, "{key}: selected/localized glyph at {x},{y}");
                    visible += 1;
                } else {
                    assert_eq!(actual.at(x as u32,y as u32), screen.background.at(x as u32,y as u32),
                        "{key}: disabled glyph retains the original checker gaps");
                    skipped += 1;
                }
            }}
            assert!(visible > 0);
            if !enabled { assert!(skipped > 0); }
        };
        for high_art in [false, true] {
            art.resize(high_art);
            let mut screen = Screen::open(game, &art).unwrap();
            for (row, label) in [(Row::DirectDraw,"DirectDraw"), (Row::Direct3D,"Direct3D"), (Row::Glide,"3Dfx")] {
                assert_eq!(row.caption(&screen.layout, &art), label, "final original text tag, not GUI placeholder");
            }
            let mut settings = Graphics { mode: "Software".into(), brightness: 37, shadow_mask: 13,
                dynamic_lighting: false, high_resolution: false };
            screen.set_device_inventory(Inventory::new(vec![software.clone(), d3d.clone()]), software.clone(),settings.high_resolution);
            let initial = screen.render(&settings, &art, 0);
            let palette_sample = screen.palette_sample(&initial.rgba, initial.width, initial.height).unwrap();
            assert_row(&screen, &settings, &art, Row::DirectDraw, "> DirectDraw <", true);
            assert_row(&screen, &settings, &art, Row::Direct3D, "Direct3D", true);
            assert_row(&screen, &settings, &art, Row::Glide, "3Dfx", false);
            let before = settings.clone();
            assert_eq!(screen.input(center(&screen, Row::Direct3D), &mut settings), Action::Stay);
            assert_eq!(screen.take_device_selection(), Some(DeviceAction::Live(d3d.clone())));
            assert_eq!(screen.take_device_selection(), None, "request is delivered once");
            assert_eq!(settings, before, "selection alone cannot commit preferences");
            assert_row(&screen, &settings, &art, Row::DirectDraw, "> DirectDraw <", true);
            screen.set_active_device(d3d.clone(),settings.high_resolution);
            settings.mode = d3d.name.clone(); // presentation-owner acknowledgement
            assert_row(&screen, &settings, &art, Row::Direct3D, "> Direct3D <", true);
            screen.input(center(&screen, Row::Direct3D), &mut settings);
            assert_eq!(screen.take_device_selection(), None, "same active device is a no-op");
            screen.set_active_device(Device::direct3d("another-driver",true),settings.high_resolution);
            assert_row(&screen, &settings, &art, Row::Direct3D, "> Direct3D <", true);
            screen.input(center(&screen, Row::Direct3D), &mut settings);
            assert_eq!(screen.take_device_selection(), None, "same family with another retained driver is also a no-op");
            screen.set_active_device(d3d.clone(),settings.high_resolution);
            if !high_art {
                // Only the established 640 modal path: DirectDraw is disabled
                // at800, so forced800 popup geometry is not inferred here.
                let warning = art.label(169);
                let lines = question_lines(warning);
                // Tag169 resolves the catalogue warning, not the short TTAG
                // placeholder. Keep only its measured boundaries in source.
                assert_eq!(warning.chars().count(),106);
                assert_eq!(lines.each_ref().map(|line| line.chars().count()),[37,33,34]);
                assert_eq!(lines.join(" "),warning,"splitting preserves the resolved original message");
                assert_eq!(question_lines("abc d efghijk"), ["abc d", "efghijk", ""].map(str::to_owned), "later space wins a tie");
                let before = settings.clone();
                screen.input(center(&screen, Row::DirectDraw), &mut settings);
                assert!(screen.modal_open());
                assert_eq!(screen.take_device_selection(), None, "opening is not acceptance");
                assert_eq!(screen.key_pointer(), None, "opening does not move the pointer");
                assert_eq!(screen.restart.as_ref().unwrap().answer, 1, "Cancel is the default, not No");
                assert_eq!(screen.sound(Key::Right), None);
                assert_eq!(screen.sound(Key::Left), Some("button1.aud"));
                screen.input(Key::Left, &mut settings);
                assert_eq!(screen.sound(Key::Left), None, "arrow ends do not wrap or make a sound");
                for key in [Key::Up,Key::Down,Key::Tab] { screen.input(key, &mut settings); }
                assert_eq!(screen.restart.as_ref().unwrap().answer, 0);
                assert_eq!(screen.key_pointer(), None, "answer navigation does not move the pointer");
                assert_eq!(screen.sound(Key::Right), Some("button1.aud"));
                screen.input(Key::Right, &mut settings);
                screen.input(center(&screen,Row::Brightness), &mut settings);
                screen.input(Key::MouseUp, &mut settings);
                screen.input(center(&screen,Row::Back), &mut settings);
                screen.input(Key::MouseUp, &mut settings);
                assert!(screen.modal_open(), "underlying rows and Back are locked");
                assert_eq!(settings, before);
                let normal = screen.render(&settings,&art,0);
                assert_eq!(screen.sound(Key::Enter),Some("button1.aud"));
                screen.input(Key::Enter, &mut settings);
                assert_eq!(screen.key_pointer(), Some([405,241]));
                screen.pointer_moved([0,0]);
                screen.input(Key::Drag(0,0), &mut settings);
                assert_eq!(screen.key_pointer(), Some([405,241]), "held Enter owns the pointer");
                let pressed = screen.render(&settings,&art,0);
                assert_ne!(pressed.rgba,normal.rgba,"held button uses depressed artwork");
                let game_dir = kq8_data::GameDir::open(game).unwrap();
                let button_bytes = std::fs::read(game_dir.find("GAME/8Gui/g_yhibtn.pba").unwrap()).unwrap();
                let buttons = kq8_data::font::bitmap_array(&button_bytes).unwrap();
                assert_eq!(buttons.len(),2);
                assert_eq!((buttons[1].width,buttons[1].height),(88,36));
                let mut expected = screen.background.clone();
                screen.layout.draw(&mut expected,&art,"POP_BKGND","POP_BKGND",[140,135,500,255],0,None);
                expected.picture([361,213,449,238],crate::gui_draw::Pic::of(&buttons[1]).unwrap(),true,1.0,&art.palette);
                let text = screen.layout.controls["BTN2"].text.unwrap();
                expected.text([362,214,450,239],&screen.layout.fonts[&text.font],text.justification,art.label(35),1.0,&art.palette);
                for y in 213..238 { for x in 361..449 {
                    assert_eq!(pressed.at(x,y),expected.at(x,y),"pressed bitmap stretched88x25, caption shifted1px at{x},{y}");
                }}
                assert_eq!(screen.take_device_selection(),None,"press alone cannot invoke Cancel");
                screen.input(Key::Release, &mut settings);
                assert!(!screen.modal_open());
                assert_eq!(screen.key_pointer(),None,"frontend can restore saved pointer on this edge");
                assert_eq!(screen.take_device_selection(),None);
                assert_eq!(settings,before);

                screen.input(center(&screen,Row::DirectDraw), &mut settings);
                screen.input(Key::Left, &mut settings);
                screen.input(Key::Enter, &mut settings);
                assert_eq!(screen.key_pointer(),Some([232,241]));
                assert_eq!(screen.take_device_selection(),None);
                screen.input(Key::Release, &mut settings);
                assert_eq!(screen.take_device_selection(),Some(DeviceAction::RestartSoftware));
                assert_eq!(settings,before,"the presentation owner saves Software before exit");

                screen.input(center(&screen,Row::DirectDraw), &mut settings);
                screen.pointer_moved([232,225]);
                assert_eq!(screen.restart.as_ref().unwrap().answer,1,"hover does not change keyboard selection");
                screen.input(Key::Click(188,213), &mut settings);
                assert!(screen.modal_open());
                assert_eq!(screen.take_device_selection(),None,"mouse press alone does not invoke Yes");
                screen.input(Key::MouseUp, &mut settings);
                assert_eq!(screen.take_device_selection(),Some(DeviceAction::RestartSoftware),"inclusive top/left boundary and actual pointer answer");

                screen.input(center(&screen,Row::DirectDraw), &mut settings);
                screen.input(Key::Left, &mut settings);
                screen.input(Key::Click(449,238), &mut settings);
                screen.input(Key::MouseUp, &mut settings);
                assert!(!screen.modal_open());
                assert_eq!(screen.take_device_selection(),None,"right-side Cancel remains Cancel after selecting Yes; bottom/right boundaries inclusive");
                assert_eq!(settings,before);
                screen.input(center(&screen,Row::DirectDraw), &mut settings);
                assert_eq!(screen.input(Key::Escape,&mut settings),Action::Back,"Escape goes to Options");
                assert!(!screen.modal_open());
                assert_eq!(screen.take_device_selection(),None);
            }
            screen.input(center(&screen, Row::High), &mut settings);
            assert!(!settings.high_resolution, "Direct3D has no original800 capability");
            screen.input(center(&screen, Row::Glide), &mut settings);
            assert_eq!(screen.take_device_selection(), None, "disabled row cannot request a device");

            screen.set_device_inventory(Inventory::new(vec![software.clone(), d3d.clone(), glide.clone()]), glide.clone(),settings.high_resolution);
            settings.mode = "Glide".into();
            screen.input(center(&screen, Row::High), &mut settings);
            assert!(settings.high_resolution);
            assert_row(&screen, &settings, &art, Row::DirectDraw, "DirectDraw", false);
            assert_row(&screen, &settings, &art, Row::Direct3D, "Direct3D", false);
            assert_row(&screen, &settings, &art, Row::Glide, "> 3Dfx <", true);
            screen.row = Row::Low;
            screen.input(Key::Up, &mut settings);
            assert_eq!(screen.row, Row::Glide);
            screen.input(Key::Up, &mut settings);
            assert_eq!(screen.row, Row::Back, "navigation skips both disabled device rows");
            screen.input(center(&screen, Row::DirectDraw), &mut settings);
            assert_eq!(screen.take_device_selection(), None);
            screen.input(center(&screen, Row::Low), &mut settings);
            screen.input(center(&screen, Row::DirectDraw), &mut settings);
            assert_eq!(screen.take_device_selection(), Some(DeviceAction::Live(software.clone())), "Glide to Software is live");
            assert_eq!((settings.brightness,settings.shadow_mask,settings.dynamic_lighting), (37,13,false));
            let changed = screen.render(&settings, &art, 7);
            assert_eq!(screen.palette_sample(&changed.rgba,changed.width,changed.height).unwrap(), palette_sample,
                "dynamic device text is excluded from retained brightness evidence");

            screen.set_device_inventory(Inventory::new(vec![software.clone(),d3d.clone(),Device::glide(false,None)]),software.clone(),settings.high_resolution);
            settings.mode = "Software".into();
            assert_row(&screen, &settings, &art, Row::Direct3D, "Direct3D", false);
            assert_eq!(screen.row, Row::DirectDraw, "refresh retains the previously selected row");
            screen.input(Key::Up, &mut settings);
            assert_eq!(screen.row, Row::Back, "navigation steps backward from retained DirectDraw");
        }
        println!("device GUI matrix: original captions, markers/checker, supplied availability, navigation, request/acknowledgement, restart decision and unchanged settings at640/800");
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR; headless original Graphics focus lifecycle"]
    fn graphics_focus_grouped_original_order_refresh_and_reentry() {
        use crate::graphics_devices::GlideBoard;
        let path = std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR");
        let game = Path::new(&path);
        let mut art = Art::open(game).unwrap();
        let software = Device::software(true);
        let d3d = Device::direct3d("display",true);
        let glide = Device::glide(true,Some(GlideBoard { board_type:0,framebuffer_mb:4 }));
        let d3d_inventory = Inventory::new(vec![software.clone(),d3d.clone()]);
        let glide_inventory = Inventory::new(vec![software.clone(),glide.clone()]);
        let mut screen = Screen::open(game,&art).unwrap();
        let mut settings = Graphics::default();
        assert_eq!(screen.row,Row::DirectDraw,"fresh focus is independent of the active marker");
        screen.set_device_inventory(d3d_inventory.clone(),d3d.clone(),settings.high_resolution);
        assert_eq!(screen.row,Row::DirectDraw);
        let d3d_rows = [Row::DirectDraw,Row::Direct3D,Row::Low,Row::Lights,Row::Connor,Row::Monster,
            Row::Character,Row::Object,Row::Brightness,Row::Back];
        let glide_rows = [Row::DirectDraw,Row::Glide,Row::Low,Row::High,Row::Lights,Row::Connor,Row::Monster,
            Row::Character,Row::Object,Row::Brightness,Row::Back];
        for (inventory,active,rows) in [
            (d3d_inventory.clone(),d3d.clone(),d3d_rows.as_slice()),
            (glide_inventory.clone(),glide.clone(),glide_rows.as_slice()),
        ] {
            screen.set_device_inventory(inventory,active,settings.high_resolution);
            assert_eq!(screen.row,Row::DirectDraw);
            for &row in rows.iter().skip(1).chain(rows.iter().take(1)) {
                screen.input(Key::Down,&mut settings);
                assert_eq!(screen.row,row,"forward order and wrap skip unavailable rows");
            }
            for &row in rows.iter().skip(1).rev().chain(rows.iter().take(1)) {
                screen.input(Key::Up,&mut settings);
                assert_eq!(screen.row,row,"backward order and wrap skip unavailable rows");
            }
        }
        let click = |screen: &Screen,row: Row| {
            let [l,t,r,b] = screen.layout.controls[row.key()].rect;
            Key::Click((l+r)/2,(t+b)/2)
        };
        screen.set_device_inventory(d3d_inventory.clone(),d3d.clone(),settings.high_resolution);
        screen.input(click(&screen,Row::DirectDraw),&mut settings);
        assert!(screen.modal_open());
        screen.input(Key::Enter,&mut settings);
        screen.input(Key::Release,&mut settings);
        assert!(!screen.modal_open());
        assert_eq!(screen.row,Row::DirectDraw,"Cancel restores the opening row");
        assert_eq!(screen.take_device_selection(),None);

        screen.set_device_inventory(glide_inventory.clone(),software,settings.high_resolution);
        screen.input(click(&screen,Row::Glide),&mut settings);
        assert_eq!(screen.take_device_selection(),Some(DeviceAction::Live(glide.clone())));
        screen.set_active_device(glide.clone(),settings.high_resolution);
        settings.mode = "Glide".into();
        screen.palette_changed(&art);
        assert_eq!(screen.row,Row::Glide,"live device and palette acknowledgement retain focus");
        assert_eq!(screen.input(Key::Escape,&mut settings),Action::Back);
        screen.set_device_inventory(glide_inventory,glide,settings.high_resolution);
        assert_eq!(screen.row,Row::Glide,"same-screen activation retains focus");
        assert_eq!(Screen::open(game,&art).unwrap().row,Row::DirectDraw,"a different new screen starts afresh");

        screen.input(click(&screen,Row::High),&mut settings);
        assert!(settings.high_resolution);
        art.resize(true);
        screen.resize(&art);
        screen.palette_changed(&art);
        assert_eq!(screen.row,Row::High,"resolution/palette refresh does not select the first row");
        screen.set_high_resolution_available(false);
        assert_eq!(screen.row,Row::High,"capability loss retains even a disabled focus");
        screen.set_active_device(d3d.clone(),settings.high_resolution);
        screen.set_device_inventory(d3d_inventory,d3d,settings.high_resolution);
        assert_eq!(screen.row,Row::High,"device/capability refresh preserves the same stored index");
        // The presentation owner has restored/confirmed640, but the retained
        // keyboard row remains800. A pointer click still cannot activate it.
        settings.mode = "D3D-display".into();
        settings.high_resolution = false;
        art.resize(false);
        screen.resize(&art);
        screen.input(click(&screen,Row::High),&mut settings);
        assert!(!settings.high_resolution,"disabled pointer activation is rejected");
        for key in [Key::Enter,Key::Left,Key::Right] {
            assert_eq!(screen.input(key,&mut settings),Action::Stay);
            assert!(settings.high_resolution,"retained-disabled {key:?} reaches the800 request");
            settings.high_resolution = false;
        }
        assert_eq!(settings.mode,"D3D-display","the request does not invent a different device");
        screen.input(Key::Up,&mut settings);
        assert_eq!(screen.row,Row::Low,"Up steps away before seeking an enabled row");
        screen.input(Key::Right,&mut settings);
        assert!(!settings.high_resolution,"Right activates640; it does not toggle to800");
        screen.input(Key::Down,&mut settings);
        assert_eq!(screen.row,Row::Lights,"Down skips the disabled800 row");
        screen.input(click(&screen,Row::Brightness),&mut settings);
        let brightness = settings.brightness;
        screen.input(Key::Left,&mut settings);
        assert_eq!(settings.brightness,brightness-1);
        screen.input(Key::Right,&mut settings);
        assert_eq!(settings.brightness,brightness,"Brightness remains the Left/Right exception");

        // Remembered targets outlive current row eligibility. These requests
        // stop at the core boundary; native target lifetime/failure is separate.
        let software = Device::software(true);
        let d3d = Device::direct3d("retained",true);
        let glide = Device::glide(true,Some(GlideBoard { board_type:0,framebuffer_mb:4 }));
        let mut retained = Screen::open(game,&art).unwrap();
        retained.set_device_inventory(Inventory::new(vec![software.clone(),d3d.clone()]),software.clone(),false);
        retained.input(Key::Down,&mut settings);
        assert_eq!(retained.row,Row::Direct3D);
        for (inventory, active) in [
            (Inventory::new(vec![software.clone(),d3d.clone(),glide.clone()]),glide.clone()),
            (Inventory::new(vec![software.clone(),Device::direct3d("dd3dfx",true)]),software.clone()),
            (Inventory::new(vec![software.clone(),Device::direct3d("other",false)]),software.clone()),
        ] {
            retained.set_device_inventory(inventory,active,false);
            assert_eq!(retained.row,Row::Direct3D);
            assert!(!retained.available(Row::Direct3D,false));
            retained.input(click(&retained,Row::Direct3D),&mut settings);
            assert_eq!(retained.take_device_selection(),None);
            retained.input(Key::Left,&mut settings);
            assert_eq!(retained.take_device_selection(),Some(DeviceAction::Live(d3d.clone())),
                "suppressed/excluded/unavailable refresh cannot replace a previous target");
        }
        retained.set_active_device(Device::direct3d("active-other",true),false);
        retained.input(Key::Right,&mut settings);
        assert_eq!(retained.take_device_selection(),None,"retained disabled target still uses family no-op");

        let mut retained_glide = Screen::open(game,&art).unwrap();
        retained_glide.set_device_inventory(Inventory::new(vec![software.clone(),glide.clone()]),software.clone(),false);
        retained_glide.input(Key::Down,&mut settings);
        assert_eq!(retained_glide.row,Row::Glide);
        retained_glide.set_device_inventory(Inventory::new(vec![software.clone()]),software.clone(),false);
        retained_glide.input(Key::Right,&mut settings);
        assert_eq!(retained_glide.take_device_selection(),Some(DeviceAction::Live(glide.clone())));

        let mut retained_software = Screen::open(game,&art).unwrap();
        let inventory = Inventory::new(vec![software.clone(),glide.clone()]);
        retained_software.set_device_inventory(inventory.clone(),glide.clone(),false);
        settings.high_resolution = true;
        retained_software.set_device_inventory(inventory,glide.clone(),true);
        assert!(!retained_software.available(Row::DirectDraw,true));
        retained_software.input(Key::Enter,&mut settings);
        assert_eq!(retained_software.take_device_selection(),Some(DeviceAction::Live(software.clone())),
            "DirectDraw at800 retains its previously eligible Software target");

        // Retained D3D takes precedence even when Software has never resolved.
        let mut confirmation = Screen::open(game,&art).unwrap();
        confirmation.set_device_inventory(Inventory::new(vec![software.clone(),d3d.clone()]),d3d.clone(),true);
        confirmation.input(Key::Enter,&mut settings);
        assert!(confirmation.modal_open());
        confirmation.input(Key::Enter,&mut settings);
        confirmation.input(Key::Release,&mut settings);
        confirmation.set_device_inventory(Inventory::new(vec![glide.clone()]),d3d,true);
        confirmation.input(Key::Right,&mut settings);
        assert!(confirmation.modal_open(),"disabled retained D3D target still opens the DirectDraw confirmation");
        assert_eq!(confirmation.take_device_selection(),None);

        let mut missing = Screen::open(game,&art).unwrap();
        missing.set_device_inventory(Inventory::new(vec![glide.clone()]),glide,true);
        missing.input(Key::Enter,&mut settings);
        assert_eq!(missing.take_device_selection(),Some(DeviceAction::MissingTarget(Family::Software)),
            "safe explicit failure for original undefined missing-target access; no invented device");
        println!("Graphics focus lifecycle: original12-row order, wrap, focus retention, pointer eligibility versus Enter/Left/Right, remembered device targets and explicit never-resolved failure");
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR"]
    fn original_graphics_controls_change_only_their_own_settings() {
        let game = std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR");
        let art = Art::open(Path::new(&game)).unwrap();
        let mut screen = Screen::open(Path::new(&game), &art).unwrap();
        let mut graphics = Graphics {
            mode: "D3D-display".into(),
            high_resolution: false,
            brightness: 49,
            shadow_mask: 17,
            dynamic_lighting: false,
        };
        let before = screen.render(&graphics,&art,0);
        let sample = screen.palette_sample(&before.rgba,before.width,before.height).unwrap();
        assert_eq!(
            screen.input(Key::Click(350, 190), &mut graphics),
            Action::Stay
        );
        assert!(graphics.high_resolution);
        screen.input(Key::Click(350, 232), &mut graphics);
        assert!(graphics.dynamic_lighting);
        screen.input(Key::Click(350, 263), &mut graphics);
        assert_eq!(graphics.shadow_mask, 16);
        screen.input(Key::Click(335, 387), &mut graphics);
        screen.input(Key::Drag(525, 387), &mut graphics);
        screen.input(Key::MouseUp, &mut graphics);
        assert_eq!(graphics.brightness, 100);
        assert_eq!(graphics.mode, "D3D-display");
        let changed = screen.render(&graphics,&art,7);
        assert!(
            screen.palette_sample(&changed.rgba, changed.width, changed.height).unwrap() == sample,
            "palette evidence must exclude authored changing controls and animated selection cursors"
        );
        assert_eq!(
            screen.input(Key::Click(310, 450), &mut graphics),
            Action::Back
        );
    }
}
