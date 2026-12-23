//! Options.gui and Options.cs. Volume rules: docs/behaviour/sound.md 50–52.
//! The GOG manual describes these options on pages 12–14.
use crate::{
    gui_draw::Canvas,
    main_menu::{Art as MenuArt, Key},
    menu_layout::Layout,
    mouse_menu::CameraStyle,
    sound::Groups,
};
use std::path::Path;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Settings {
    // Music (groups 4/5), effects (0/1/2) and speech (3), in menu order.
    pub volume: [u8; 3],
    pub subtitles: bool,
    pub help: bool,
    /// The original reserves notStartingHelp 2 for a locked-off preference.
    pub help_locked: bool,
    pub graphics: Graphics,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Graphics {
    /// The original engine's mode name, retained verbatim from Options.cs.
    pub mode: String,
    pub high_resolution: bool,
    pub brightness: u8,
    /// Bits 1, 2, 4 and 8 control Connor, monsters, other characters and objects.
    pub shadow_mask: u32,
    pub dynamic_lighting: bool,
}

impl Default for Graphics {
    fn default() -> Self {
        Self { mode: "Software".into(), high_resolution: false, brightness: 50, shadow_mask: 1, dynamic_lighting: false }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            volume: [100; 3],
            subtitles: true,
            help: true,
            help_locked: false,
            graphics: Graphics::default(),
        }
    }
}

fn position(n: u8) -> u8 {
    if n == 0 {
        0
    } else {
        n.clamp(10, 100)
    }
}

impl Settings {
    pub fn from_script(bytes: &[u8]) -> Self {
        let mut groups = Groups::default();
        groups.apply_script(bytes);
        let mut settings = Self {
            // Script commands accept 0..1. The ten-percent floor applies
            // when a player moves the slider (sound.md rules 51–52).
            volume: [4, 0, 3].map(|g| (groups.slider[g].clamp(0.0, 1.0) * 100.).round() as u8),
            ..Self::default()
        };
        let text = String::from_utf8_lossy(bytes);
        for line in text.lines() {
            let words: Vec<_> = line
                .split("//")
                .next()
                .unwrap_or("")
                .split_whitespace()
                .collect();
            let command = words.first().map(|w| w.to_ascii_lowercase()).unwrap_or_default();
            let value = words.get(1).copied();
            match (command.as_str(), value) {
                ("set", Some(key)) if key.eq_ignore_ascii_case("Options::Captions") => {
                    settings.subtitles = words.get(2).is_some_and(|v| v.eq_ignore_ascii_case("true") || *v == "1");
                }
                ("notstartinghelp", Some(v)) => {
                    settings.help = matches!(v, "0" | "false");
                    settings.help_locked = v == "2";
                }
                ("assigngmodename", Some(v)) if v.len() <= 64 && !v.chars().any(char::is_control) => settings.graphics.mode = v.into(),
                ("set800mode", Some(v)) if matches!(v, "0" | "1") => settings.graphics.high_resolution = v == "1",
                ("setbrightness", Some(v)) => {
                    if let Ok(n) = v.parse::<u8>() { settings.graphics.brightness = n.min(100); }
                }
                ("setshadowmask", Some(v)) => {
                    if let Ok(n) = v.parse::<u32>() { settings.graphics.shadow_mask = n; }
                }
                ("usedynamiclighting", Some(v)) if matches!(v, "0" | "1") => settings.graphics.dynamic_lighting = v == "1",
                _ => {}
            }
        }
        settings
    }

    pub fn write_script(&self) -> String {
        let [music, effects, speech] = self.volume.map(|v| f32::from(v) / 100.);
        format!("KQSound::setSpeechVol {speech:.2}\nKQSound::setSfxVol {effects:.2}\nKQSound::setMusicVol {music:.2}\nset Options::Captions {}\nnotStartingHelp {}\nassignGModeName {}\nset800mode {}\nsetBrightness {}\nsetShadowMask {}\nuseDynamicLighting {}\n",
            self.subtitles, if self.help_locked { 2 } else { u8::from(!self.help) },
            self.graphics.mode, u8::from(self.graphics.high_resolution), self.graphics.brightness,
            self.graphics.shadow_mask, u8::from(self.graphics.dynamic_lighting))
    }

    pub fn apply_groups(&self, groups: &mut Groups) {
        let [music, effects, speech] = self.volume.map(|v| f32::from(v) / 100.);
        groups.slider[..3].fill(effects);
        groups.slider[3] = speech;
        groups.slider[4..6].fill(music);
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Row {
    Graphics,
    /// The Controls page (M8); the original's Keyboard.
    Keys,
    /// Camera Style (M8), only on the modern page.
    Camera,
    Music,
    Effects,
    Speech,
    Subtitles,
    Help,
    Credits,
    Back,
}

const ROWS: [Row; 9] = [
    Row::Graphics,
    Row::Keys,
    Row::Music,
    Row::Effects,
    Row::Speech,
    Row::Subtitles,
    Row::Help,
    Row::Credits,
    Row::Back,
];
const ACTIVE: [Row; 9] = [
    Row::Graphics,
    Row::Keys,
    Row::Music,
    Row::Effects,
    Row::Speech,
    Row::Subtitles,
    Row::Help,
    Row::Credits,
    Row::Back,
];
const MODERN_ROWS: [Row; 10] = [Row::Graphics,Row::Keys,Row::Camera,
    Row::Music,Row::Effects,Row::Speech,Row::Subtitles,Row::Help,
    Row::Credits,Row::Back];

impl Row {
    fn label(self) -> &'static str {
        match self {
            Self::Graphics => "MODE_LABEL",
            Self::Keys => "REMAP_MOVEKEYS",
            // Drawn like Subtitles, in its own place.
            Self::Camera => "SUBTITLES_LABEL",
            Self::Music => "MUSICVOLUME_LABEL",
            Self::Effects => "SFXVOLUME_LABEL",
            Self::Speech => "SPEECHVOLUME_LABEL",
            Self::Subtitles => "SUBTITLES_LABEL",
            Self::Help => "STARTHELP_LABEL",
            Self::Credits => "CREDITS",
            Self::Back => "BACKTOMAIN",
        }
    }
    fn value(self) -> Option<&'static str> {
        Some(match self {
            Self::Music => "MUSICVOLUME_VALUE",
            Self::Effects => "SFXVOLUME_VALUE",
            Self::Speech => "SPEECHVOLUME_VALUE",
            Self::Subtitles => "SUBTITLES_VALUE",
            Self::Help => "STARTHELP_VALUE",
            Self::Camera => "SUBTITLES_VALUE",
            _ => return None,
        })
    }
    fn slider(self) -> Option<usize> {
        match self {
            Self::Music => Some(0),
            Self::Effects => Some(1),
            Self::Speech => Some(2),
            _ => None,
        }
    }
}

pub struct Screen {
    layout: Layout,
    background: Canvas,
    row: Row,
    pub dragging: bool,
    modern: bool,
    /// The Camera Style row; the owner sets it and takes it over.
    pub camera_style: CameraStyle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Destination {
    Stay,
    Graphics,
    Controls,
    Credits,
    Back,
}

impl Screen {
    fn row_rect(layout: &Layout, modern: bool, row: Row) -> [i32; 4] {
        Self::moved(layout, modern, row, layout.controls[row.label()].rect)
    }

    /// The two rows between Graphics and the volumes on the modern page.
    fn moved(layout: &Layout, modern: bool, row: Row, [l, t, r, b]: [i32; 4]) -> [i32; 4] {
        if !modern || !matches!(row, Row::Keys | Row::Camera) { return [l, t, r, b]; }
        let keys = layout.controls[Row::Keys.label()].rect;
        let height = keys[3]-keys[1];
        let top = layout.controls[Row::Graphics.label()].rect[3] + if row == Row::Camera { height } else { 0 };
        [l, top, r, top+height]
    }

    fn value_rect(&self, row: Row) -> Option<[i32; 4]> {
        row.value().map(|key| Self::moved(&self.layout, self.modern, row, self.layout.controls[key].rect))
    }

    fn active(&self) -> &'static [Row] {
        if self.modern { &MODERN_ROWS } else { &ACTIVE }
    }

    pub fn resize(&mut self, art: &MenuArt) {
        self.layout.resize(art.size(), false);
        self.background = Self::backdrop(&self.layout, art, self.modern);
    }

    pub fn palette_changed(&mut self, art: &MenuArt) {
        self.background = Self::backdrop(&self.layout,art,self.modern);
    }

    pub fn open(game: &Path, menu: &MenuArt) -> Result<Self, String> {
        let mut layout = Layout::read(game, "Options.gui", "IDCTL_OPT_")?;
        layout.resize(menu.size(), false);
        for name in ["BACKGROUND", "OPTIONS", "CURSOR1", "CURSOR2"]
            .into_iter()
            .chain(ROWS.iter().map(|r| r.label()))
            .chain(ROWS.iter().filter_map(|r| r.value()))
        {
            if !layout.controls.contains_key(name) {
                return Err(format!("Options.gui lacks {name}"));
            }
        }
        Ok(Self {
            background: Self::backdrop(&layout, menu, false),
            layout,
            row: Row::Graphics,
            dragging: false,
            modern: false,
            camera_style: CameraStyle::default(),
        })
    }

    pub fn open_modern(game: &Path, menu: &MenuArt) -> Result<Self, String> {
        let mut screen = Self::open(game,menu)?;
        screen.modern = true;
        screen.background = Self::backdrop(&screen.layout,menu,true);
        Ok(screen)
    }

    fn hit(rect: [i32;4], x: i32, y: i32) -> bool {
        let [l, t, r, b] = rect;
        (l..r).contains(&x) && (t..b).contains(&y)
    }
    fn set_x(&self, x: i32, settings: &mut Settings) {
        if let (Some(i), Some(k)) = (self.row.slider(), self.row.value()) {
            let [l, _, r, _] = self.layout.controls[k].rect;
            let travel = (r - l - 10).max(1);
            settings.volume[i] =
                position(((100 * (x - l - 5).clamp(0, travel) + travel / 2) / travel) as u8);
        }
    }

    pub fn input(&mut self, key: Key, settings: &mut Settings) -> Destination {
        match key {
            Key::Escape => return Destination::Back,
            Key::Up | Key::Down | Key::Tab => {
                let active = self.active();
                let i = active.iter().position(|r| *r == self.row).unwrap_or(0);
                self.row = active[(i + if key == Key::Up { active.len() - 1 } else { 1 }) % active.len()];
            }
            Key::Click(x, y) => {
                for &row in self.active() {
                    if Self::hit(Self::row_rect(&self.layout,self.modern,row), x, y)
                        || self.value_rect(row).is_some_and(|r| Self::hit(r,x,y))
                    {
                        self.row = row;
                        if row.slider().is_some() {
                            self.dragging = Self::hit(self.layout.controls[row.value().unwrap()].rect,x,y);
                            if self.dragging {
                                self.set_x(x, settings);
                            }
                        } else {
                            return self.toggle(settings);
                        }
                        break;
                    }
                }
            }
            Key::Drag(x, _) if self.dragging => self.set_x(x, settings),
            Key::MouseUp => self.dragging = false,
            Key::Left | Key::Right => {
                if let Some(i) = self.row.slider() {
                    let v = settings.volume[i];
                    settings.volume[i] = if key == Key::Left && v <= 10 {
                        0
                    } else if key == Key::Left {
                        v - 1
                    } else {
                        position(v.saturating_add(1))
                    };
                } else if self.row != Row::Back {
                    self.toggle(settings);
                }
            }
            Key::Enter => return self.toggle(settings),
            _ => {}
        }
        Destination::Stay
    }

    fn toggle(&mut self, s: &mut Settings) -> Destination {
        match self.row {
            Row::Subtitles => s.subtitles = !s.subtitles,
            Row::Help => { if !s.help_locked { s.help = !s.help; } },
            Row::Keys => return Destination::Controls,
            Row::Camera => self.camera_style = self.camera_style.other(),
            Row::Graphics => return Destination::Graphics,
            Row::Credits => return Destination::Credits,
            Row::Back => return Destination::Back,
            _ => {}
        }
        Destination::Stay
    }

    fn backdrop(layout: &Layout, menu: &MenuArt, modern: bool) -> Canvas {
        let [width, height] = layout.size;
        let mut out = Canvas::new(width, height);
        let rect = |key: &str| layout.controls[key].rect;
        let draw = |c: &mut Canvas, key: &str, r, frame, caption| {
            layout.draw(c, menu, key, key, r, frame, caption)
        };
        for key in ["BACKGROUND", "OPTIONS"] {
            draw(&mut out, key, rect(key), 0, None);
        }
        let rows: &[Row] = if modern { &MODERN_ROWS } else { &ROWS };
        for &row in rows {
            let key = row.label();
            let row_rect = Self::row_rect(layout,modern,row);
            if modern && row == Row::Keys {
                draw(&mut out,key,row_rect,0,Some("Controls"));
            } else if row == Row::Camera {
                draw(&mut out,key,row_rect,0,Some("Camera Style"));
            } else if ACTIVE.contains(&row) {
                draw(&mut out, key, row_rect, 0, None);
            } else {
                // Disabled items use the original menu's alternating pixels.
                let mut label = Canvas::new(width, height);
                draw(&mut label, key, row_rect, 0, None);
                let [l, t, r, b] = row_rect;
                for y in t.clamp(0, height as i32)..b.clamp(0, height as i32) {
                    for x in l.clamp(0, width as i32)..r.clamp(0, width as i32) {
                        let p = ((y * width as i32 + x) * 4) as usize;
                        if (x + y) % 2 == 0 && label.rgba[p + 3] != 0 {
                            out.rgba[p..p + 4].copy_from_slice(&label.rgba[p..p + 4]);
                        }
                    }
                }
            }
        }
        out
    }

    pub fn render(&self, s: &Settings, menu: &MenuArt, frame: usize) -> Canvas {
        let mut out = self.background.clone();
        let rect = |key: &str| self.layout.controls[key].rect;
        let draw = |c: &mut Canvas, key: &str, r, frame, caption| {
            self.layout.draw(c, menu, key, key, r, frame, caption)
        };
        for row in ROWS {
            if let Some(k) = row.value() {
                let [l, t, r, b] = rect(k);
                if let Some(i) = row.slider() {
                    draw(&mut out, k, [l, t, r, b], 0, None);
                    let x = l + i32::from(s.volume[i]) * (r - l - 10) / 100;
                    draw(&mut out, k, [x, t, x + 10, b], 1, None);
                    self.layout.draw_slider_percent(&mut out,menu,row.label(),
                        [l,t,r,b],u16::from(s.volume[i]));
                } else {
                    let yes = if row == Row::Subtitles {
                        s.subtitles
                    } else {
                        s.help
                    };
                    draw(
                        &mut out,
                        k,
                        [l, t, r, b],
                        0,
                        Some(menu.label(if yes { 29 } else { 14 })),
                    );
                }
            }
        }
        if let Some(r) = self.value_rect(Row::Camera).filter(|_| self.modern) {
            draw(&mut out, "SUBTITLES_VALUE", r, 0, Some(self.camera_style.label()));
        }
        let selected = Self::row_rect(&self.layout,self.modern,self.row);
        for k in ["CURSOR1", "CURSOR2"] {
            let [l, t, r, b] = rect(k);
            let y = (selected[1] + selected[3] - (b - t)) / 2;
            draw(&mut out, k, [l, y, r, y + (b - t)], frame, None);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires KQ8_GAME_DIR"]
    fn all_volume_percentages_update_beside_their_bars_at_both_sizes() {
        let dir = std::env::var_os("KQ8_GAME_DIR").unwrap();
        let game = Path::new(&dir);
        let mut art = MenuArt::open(game).unwrap();
        for high in [false,true] {
            art.resize(high);
            let page = Screen::open_modern(game,&art).unwrap();
            let settings = Settings::default();
            let original = page.render(&settings,&art,0);
            for (row,index) in [(Row::Music,0),(Row::Effects,1),(Row::Speech,2)] {
                let [_,t,r,b] = page.layout.controls[row.value().unwrap()].rect;
                let font_id = page.layout.controls[row.label()].text.unwrap().font;
                let width = crate::gui_draw::text_width(&page.layout.fonts[&font_id],"100%");
                let left = r+8;
                assert!(left+width < art.size()[0] as i32-10,
                    "{} percentage must fit beside the bar",row.label());
                let mut changed = settings.clone();
                changed.volume[index] = 0;
                let other = page.render(&changed,&art,0);
                assert!((t..b).any(|y| (left..left+width).any(|x|
                    original.at(x as u32,y as u32) != other.at(x as u32,y as u32))),
                    "{} percentage must update outside the selector",row.label());
            }
        }
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR"]
    fn modern_options_has_controls_and_camera_style_at_both_sizes() {
        let dir = std::env::var_os("KQ8_GAME_DIR").unwrap();
        let game = Path::new(&dir);
        let mut menu = MenuArt::open(game).unwrap();
        for high in [false,true] {
            menu.resize(high);
            let mut page = Screen::open_modern(game,&menu).unwrap();
            let mut settings = Settings::default();
            let graphics = Screen::row_rect(&page.layout,true,Row::Graphics);
            let keys = Screen::row_rect(&page.layout,true,Row::Keys);
            let camera = Screen::row_rect(&page.layout,true,Row::Camera);
            let value = page.value_rect(Row::Camera).unwrap();
            let music = Screen::row_rect(&page.layout,true,Row::Music);
            assert_eq!(keys[1],graphics[3]);
            assert_eq!(camera[1],keys[3]);
            assert!(camera[3] < music[1]);
            assert_eq!([camera[1],camera[3]],[value[1],value[3]]);
            assert_eq!(value[0],page.value_rect(Row::Subtitles).unwrap()[0],"in line with the other answers");
            assert_eq!(page.render(&settings,&menu,0).width,menu.size()[0]);
            page.input(Key::Down,&mut settings);
            assert_eq!(page.input(Key::Enter,&mut settings),Destination::Controls);
            assert_eq!(page.input(Key::Click((keys[0]+keys[2])/2,(keys[1]+keys[3])/2),
                &mut settings),Destination::Controls);
            page.input(Key::Down,&mut settings);
            let modern = page.render(&settings,&menu,0);
            for (key,style) in [(Key::Enter,CameraStyle::Classic),(Key::Left,CameraStyle::Modern),(Key::Right,CameraStyle::Classic)] {
                assert_eq!(page.input(key,&mut settings),Destination::Stay);
                assert_eq!(page.camera_style,style);
            }
            let classic = page.render(&settings,&menu,0);
            let changed = |x: i32,y: i32| modern.at(x as u32,y as u32) != classic.at(x as u32,y as u32);
            assert!((value[1]..value[3]).any(|y| (value[0]..value[2]).any(|x| changed(x,y))),"the style's name changes");
            assert_eq!(page.input(Key::Click(value[0]+4,(value[1]+value[3])/2),&mut settings),Destination::Stay);
            assert_eq!(page.camera_style,CameraStyle::Modern);
            assert_eq!(settings,Settings::default(),"the original's settings are not touched");
            assert_eq!(page.input(Key::Click((graphics[0]+graphics[2])/2,(graphics[1]+graphics[3])/2),
                &mut settings),Destination::Graphics);
        }
    }

    #[test]
    fn locked_off_starting_help_survives_preference_saves() {
        let s=Settings::from_script(b"notStartingHelp 2");
        assert!(s.help_locked && !s.help);
        assert!(s.write_script().contains("notStartingHelp 2"));
    }

    #[test]
    fn option_script_roundtrip_and_mixer_group_mapping() {
        let prefs=Settings::from_script(b"KQSound::setMusicVol 0\r\nKQSound::setSpeechVol 0.93\nKQSound::setSfxVol 0.05\nset Options::Captions false\nnotStartingHelp 1\n");
        assert_eq!(prefs.volume, [0, 5, 93]);
        assert!(!prefs.subtitles && !prefs.help);
        assert_eq!(
            Settings::from_script(prefs.write_script().as_bytes()),
            prefs
        );
        let mut groups = Groups::default();
        groups.duck[0] = 0.2;
        prefs.apply_groups(&mut groups);
        assert_eq!(groups.slider, [0.05, 0.05, 0.05, 0.93, 0.0, 0.0]);
        assert_eq!(groups.duck[0], 0.2);
    }

    #[test]
    fn graphics_commands_roundtrip_without_dropping_shadow_bits() {
        let s = Settings::from_script(b"assignGModeName D3D-display\nset800mode 1\nsetBrightness 49\nsetShadowMask 17\nuseDynamicLighting 1\n");
        assert_eq!(s.graphics.mode, "D3D-display");
        assert!(s.graphics.high_resolution && s.graphics.dynamic_lighting);
        assert_eq!(s.graphics.brightness, 49);
        assert_eq!(s.graphics.shadow_mask, 17);
        assert_eq!(Settings::from_script(s.write_script().as_bytes()), s);
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR"]
    fn installed_options_graphics_values_are_readable() {
        let dir = std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR");
        let bytes = std::fs::read(Path::new(&dir).join("Options.cs")).unwrap();
        let s = Settings::from_script(&bytes);
        assert_eq!(s.graphics.mode, "D3D-display");
        assert!(!s.graphics.high_resolution && !s.graphics.dynamic_lighting);
        assert_eq!((s.graphics.brightness, s.graphics.shadow_mask), (49, 1));
    }

    #[test]
    #[ignore = "requires original controls and fonts in KQ8_GAME_DIR"]
    fn installed_options_click_drag_key_and_animated_masks() {
        let dir = std::env::var_os("KQ8_GAME_DIR").unwrap();
        let game = Path::new(&dir);
        let menu = MenuArt::open(game).unwrap();
        let mut page = Screen::open(game, &menu).unwrap();
        let mut settings = Settings::default();
        let still = page.render(&settings, &menu, 0);
        let spinning = page.render(&settings, &menu, 1);
        assert!(
            still.rgba != spinning.rgba,
            "Mskicng.pba has animated frames"
        );
        assert_eq!(still.rgba, page.render(&settings, &menu, 16).rgba);
        for (key, expected) in [
            (Key::Click(330, 198), 0),
            (Key::Right, 10),
            (Key::Left, 0),
            (Key::Drag(525, 198), 100),
        ] {
            assert_eq!(page.input(key, &mut settings), Destination::Stay);
            assert_eq!(settings.volume[0], expected);
        }
        page.input(Key::MouseUp, &mut settings);
        page.input(Key::Drag(333, 198), &mut settings);
        assert_eq!(settings.volume[0], 100);
        for k in [
            Key::Down,
            Key::Click(344, 228),
            Key::MouseUp,
            Key::Down,
            Key::Click(330, 258),
            Key::MouseUp,
        ] {
            page.input(k, &mut settings);
        }
        assert_eq!(settings.volume, [100, 10, 0]);
        page.input(Key::Click(481, 285), &mut settings);
        page.input(Key::Down, &mut settings);
        page.input(Key::Enter, &mut settings);
        assert!(!settings.subtitles && !settings.help);
        assert_eq!(
            page.input(Key::Click(315, 451), &mut settings),
            Destination::Back
        );
    }
}
