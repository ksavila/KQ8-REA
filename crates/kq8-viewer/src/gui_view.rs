//! The game-play screen's panels (M4 step 4c, docs/DESIGN.md; rules:
//! docs/behaviour/interface.md and inventory.md).
//!
//! 4c-2, the always-visible bottom bar: bottom left (armour, hand and
//! ranged weapon slots with their numbers), the eight slots (empty until
//! 4c-3), the meters (health, experience, level) and bottom right (rope,
//! rocks, map icon), each drawn from its block of `Gplayscr.gui` with the
//! world's `8gui` pictures and fonts in the world's palette
//! (`kq8_core::gui_draw`), as one picture per panel, moved by
//! `kq8_core::panels` (sliding, Space, handsOff, the meters' pop-up, the
//! script commands). The status icons show the spinning mask during
//! handsOff. Every change goes to `kq8-artifacts/logs/gui.log`.
//!
//! The screen follows `set800mode` (640 × 480 or 800 × 600), drawn on
//! the largest 4:3 rectangle centred in the window ([`ScreenFrame`], 4c-6,
//! the user's choice); the panels' timers count real time.

use std::collections::HashMap;

use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use kq8_core::gui_draw::{self, Pic, Piece};
use kq8_core::meters::{self, Meters, Slot};
use kq8_core::controls::Action;
use kq8_core::panels::{Panel, Panels};
use kq8_data::font::Font;
use kq8_data::gui::{Control, Kind, Tags};
use kq8_data::palette::Rgb;
use kq8_data::{Bitmap, GameDir};

use crate::connor_view::ConnorSim;
use crate::door_view::DoorSim;
use crate::keyboard_input::Actions;
use crate::log::Log;
use crate::Shared;

/// Original GUI picture clock (interface.md Q171).
const GUI_FRAME_MS: f64 = 100.0;

pub(crate) fn picture_tick(elapsed_ms: f64) -> usize {
    (elapsed_ms / GUI_FRAME_MS) as usize
}

/// A one-shot shows its first frame again for one interval after its last.
fn one_shot_frame(elapsed_ms: f64, frames: usize) -> Option<usize> {
    let tick = picture_tick(elapsed_ms);
    if frames == 0 || tick > frames { None } else { Some(tick % frames) }
}

#[cfg(test)]
mod animation_tests {
    use super::{one_shot_frame, picture_tick};

    #[test]
    fn original_hud_frames_follow_elapsed_time_through_the_final_zero_frame() {
        for (ms, frame) in [(0.0, 0), (99.9, 0), (100.0, 1), (754.0, 7),
            (1599.9, 15), (1600.0, 16), (1699.9, 16), (1700.0, 0), (1799.9, 0)] {
            assert_eq!(one_shot_frame(ms, 17), Some(frame), "{ms} ms");
        }
        assert_eq!(one_shot_frame(1800.0, 17), None);
        assert_eq!(one_shot_frame(2301.0, 17), None);
        assert_eq!(one_shot_frame(0.0, 0), None);
        assert_eq!(picture_tick(1600.0) % 16, 0);
        assert_eq!(picture_tick(2499.0) % 16, 8);
    }
}

#[cfg(test)]
#[path = "inventory_hud_tests.rs"]
mod inventory_hud_tests;

#[cfg(test)]
#[path = "inventory_selection_tests.rs"]
mod inventory_selection_tests;

#[cfg(test)]
#[path = "cursor_map_tests.rs"]
mod cursor_map_tests;

#[cfg(test)]
#[path = "popup_geometry_tests.rs"]
mod popup_geometry_tests;

/// The play pointer (`Gplayscr.kq` `cursor=`, `interface.md` rule 1).
const PLAY_POINTER: &str = "IDBMA_CURS04";
/// The sword pointer while a hand weapon is ready (`fighting.md` rule 39,
/// manual: "the pointer is a sword"): `curs03.pba`, the only sword among
/// the attack cursors of `interface.md` rule 12 (seen in its picture; M5
/// 5c fix, Q138).
const SWORD_POINTER: &str = "IDBMA_CURS03";
/// The ranged weapon's pointer (`ranged-weapons.md` rule 11; the name from
/// the pointers' order, open question 4).
const BOW_POINTER: &str = "IDBMA_CURS05";

/// interface.md rule 12: only pointer-triggered opening has the cursor
/// exclusion. Authored news uses Panels::pop_top independently (rule 13).
fn follow_top_bar_pointer(panels: &mut Panels, pointer: &str, at_top_row: bool, below_bar: bool, right_held: bool) {
    let moving = panels.moving(Panel::Top);
    let blocked_cursor = [SWORD_POINTER, BOW_POINTER, "IDBMA_CURS06", "IDBMA_CURS07"]
        .iter().any(|name| pointer.eq_ignore_ascii_case(name));
    if at_top_row && !panels.shown(Panel::Top) && !moving && !right_held && !blocked_cursor {
        panels.set(kq8_core::panels::Group::Top, true, "the pointer at the top row (rule 12)");
    } else if below_bar && panels.shown(Panel::Top) && !moving && !panels.top_popped() {
        panels.set(kq8_core::panels::Group::Top, false, "the pointer below y 60 (rule 12)");
    }
}

/// Q109(f): the original handler tests client pixels before GUI scaling.
/// Physical samples avoid making the fixed 60-pixel boundary depend on DPI.
fn follow_top_bar_window(panels: &mut Panels, pointer: &str, window: &Window, right_held: bool) {
    if let Some(position) = window.physical_cursor_position() {
        let row = position.y.max(0.0) as i32;
        follow_top_bar_pointer(panels, pointer, row == 0, row > 60, right_held);
    }
}

/// The Mask is a menu control even before a mask item is carried. Its
/// handsOff-only guard is shared by physical and named clicks; ordinary
/// death animation/input locks do not block it (main-menu.md rule 7).
fn mask_control_result(control: &str, left: bool, hands_off: bool) -> Option<kq8_core::connor_inventory::BarResult> {
    use kq8_core::connor_inventory::BarResult;
    (control == "IDCTL_INVBAR_MASK" && left).then_some(if hands_off { BarResult::Ignored } else { BarResult::Menu })
}

/// Consuming other item results must not clear an already requested menu.
fn apply_bar_result(menu: &mut crate::startup_menu::MenuRequest, result: kq8_core::connor_inventory::BarResult) {
    if result == kq8_core::connor_inventory::BarResult::Menu {
        menu.0 = true;
    }
}

#[cfg(test)]
mod top_bar_input_tests {
    use super::*;
    use kq8_core::connor_inventory::BarResult;
    use kq8_core::panels::{Group, POP_MS, SLIDE_MS};

    #[test]
    fn top_bar_original_client_pixel_threshold_matrix() {
        for size in [[640, 480], [800, 600]] {
            for scale in [1.0, 1.5] {
                let mut window = Window {
                    resolution: bevy::window::WindowResolution::new(size[0], size[1])
                        .with_scale_factor_override(scale),
                    position: bevy::window::WindowPosition::At(IVec2::new(180, 120)),
                    ..default()
                };
                let mut closed = Panels::new(&[]);
                follow_top_bar_window(&mut closed, PLAY_POINTER, &window, false);
                assert!(!closed.shown(Panel::Top));
                window.set_physical_cursor_position(Some(bevy::math::DVec2::new(12.0, 0.0)));
                follow_top_bar_window(&mut closed, PLAY_POINTER, &window, false);
                assert!(closed.shown(Panel::Top), "client origin, not desktop origin");
                for row in [1, 59, 60, 61, 74, 75] {
                    let mut panels = Panels::new(&[Panel::Top]);
                    window.set_physical_cursor_position(Some(bevy::math::DVec2::new(12.0, f64::from(row))));
                    follow_top_bar_window(&mut panels, PLAY_POINTER, &window, false);
                    assert_eq!(panels.shown(Panel::Top), row <= 60, "{size:?} scale={scale}, row={row}");
                    assert_eq!(panels.sounds.len(), usize::from(row > 60));
                }
            }
        }
    }

    #[test]
    fn top_bar_pointer_eligibility_and_mask_dispatch_matrix() {
        // Drive the production pointer-follow operation and panel state,
        // including its sounds; these are not tests of a copied predicate.
        for (pointer, eligible) in [
            (PLAY_POINTER, true), ("IDBMA_CANDLE", true),
            (SWORD_POINTER, false), (BOW_POINTER, false),
            ("IDBMA_CURS06", false), ("IDBMA_CURS07", false),
        ] {
            for right_held in [false, true] {
                let mut panels = Panels::new(&[]);
                follow_top_bar_pointer(&mut panels, pointer, false, false, right_held);
                assert!(!panels.shown(Panel::Top), "away from top: {pointer}");
                follow_top_bar_pointer(&mut panels, pointer, true, false, right_held);
                let opens = eligible && !right_held;
                assert_eq!(panels.shown(Panel::Top), opens, "{pointer}, right={right_held}");
                assert_eq!(panels.sounds.len(), usize::from(opens));
                if opens {
                    assert_eq!(panels.sounds, ["intrup.aud"]);
                    panels.update(SLIDE_MS / 2.0);
                    follow_top_bar_pointer(&mut panels, pointer, false, true, right_held);
                    assert!(panels.shown(Panel::Top), "do not reverse a moving bar");
                    panels.update(SLIDE_MS / 2.0);
                    follow_top_bar_pointer(&mut panels, pointer, true, false, right_held);
                    assert_eq!(panels.sounds.len(), 1, "shown is not reopened");
                }
            }

            // A hiding bar must finish before any cursor may reopen it.
            let mut sliding = Panels::new(&[Panel::Top]);
            sliding.set(Group::Top, false, "test hide");
            sliding.update(SLIDE_MS / 2.0);
            follow_top_bar_pointer(&mut sliding, pointer, true, false, false);
            assert!(!sliding.shown(Panel::Top));
            assert_eq!(sliding.sounds, ["intrdown.aud"]);

            // Cursor exclusions/right-drag affect opening only, not closing.
            let mut shown = Panels::new(&[Panel::Top]);
            follow_top_bar_pointer(&mut shown, pointer, false, true, true);
            assert!(!shown.shown(Panel::Top));
            assert_eq!(shown.sounds, ["intrdown.aud"]);

            // News remains eligible for every cursor, and keeps its timer
            // even at the top edge or after the pointer moves below the bar.
            let mut news = Panels::new(&[]);
            news.pop_top("quest item received");
            news.update(SLIDE_MS);
            follow_top_bar_pointer(&mut news, pointer, true, false, false);
            follow_top_bar_pointer(&mut news, pointer, false, true, true);
            assert!(news.shown(Panel::Top) && news.top_popped());
            news.update(POP_MS - SLIDE_MS - 1.0);
            assert!(news.shown(Panel::Top));
            news.update(1.0);
            assert!(!news.shown(Panel::Top) && !news.top_popped());
            assert_eq!(news.sounds, ["intrup.aud", "intrdown.aud"]);
        }

        // Both input paths call this same control result and consumer before
        // inventory lookup: a missing mask item/death lock adds no new gate.
        for hands_off in [false, true] {
            let mut menu = crate::startup_menu::MenuRequest::default();
            let result = mask_control_result("IDCTL_INVBAR_MASK", true, hands_off).unwrap();
            assert_eq!(result, if hands_off { BarResult::Ignored } else { BarResult::Menu });
            apply_bar_result(&mut menu, result);
            assert_eq!(menu.0, !hands_off);
            assert_eq!(mask_control_result("IDCTL_INVBAR_MASK", false, hands_off), None,
                "right click stays with the ordinary description/empty-cell path");
            assert_eq!(mask_control_result("IDCTL_INVBAR_QUEST1", true, hands_off), None);
        }
        for result in [BarResult::Ignored, BarResult::Hold, BarResult::PutBack,
            BarResult::Applied, BarResult::Described, BarResult::Nothing] {
            let mut menu = crate::startup_menu::MenuRequest::default();
            apply_bar_result(&mut menu, result.clone());
            assert!(!menu.0, "non-menu item result: {result:?}");
            apply_bar_result(&mut menu, BarResult::Menu);
            apply_bar_result(&mut menu, result);
            assert!(menu.0, "a later item result preserves a pending menu request");
        }
    }
}

/// What Connor carries, as the bars show it (4c-3): item names, counts
/// and picture files.
#[derive(Debug, Clone, Default, PartialEq)]
struct InvView {
    /// The quest items in the order they were added (`inventory.md`
    /// rule 5): name, picture file.
    quest: Vec<(String, Option<String>)>,
    /// The mask piece (rule 41).
    mask: Option<(String, Option<String>)>,
    /// The coins: name, count, picture file (rule 43).
    gold: Option<(String, i64, Option<String>)>,
    /// The eight slots (rule 38): name, count, picture file.
    slots: [Option<(String, i64, Option<String>)>; 8],
    /// The rope's item (rule 45).
    rope: Option<String>,
    /// The rocks: name, count, picture file (rule 45).
    rocks: Option<(String, i64, Option<String>)>,
    /// The magic map's item (`magic-map.md` rule 1; M6 6d-5).
    map_item: Option<String>,
    /// Every carried item's count and category (for blinking and news).
    counts: std::collections::BTreeMap<String, (i64, String)>,
}

/// A click on the bars or a slot key, waiting for the next update.
#[derive(Debug, Clone, PartialEq)]
pub enum BarAction {
    /// A left (`true`) or right click on a control showing item `item`.
    Item { item: String, left: bool, how: String },
    /// The gamepad on the mask: the main menu.
    Mask,
    /// The quest strip's arrows (`inventory.md` rule 6).
    Scroll { by: i32, how: String },
    /// Keys 1-8 (`interface.md` rule 40), slot 0-7.
    Key { slot: usize, how: String },
    /// A left click on an empty inventory picture control (Q110).
    Empty { how: String },
}

/// The clicks and keys of the panels since the last update (4c-3).
#[derive(Resource, Default)]
pub struct BarActions(pub Vec<BarAction>);

fn inventory_picture_control(control: &str) -> bool {
    let numbered = |prefix: &str, limit: usize| control.strip_prefix(prefix)
        .and_then(|n| n.parse::<usize>().ok()).is_some_and(|n| (1..=limit).contains(&n));
    SLOT_PICTURES.contains(&control) || numbered("IDCTL_INVBAR_QUEST", 7)
        || numbered("IDCTL_HEALTHBAR_", 8)
        || matches!(control, "IDCTL_INVBAR_GOLD" | "IDCTL_INVBAR_ROPE" | "IDCTL_INVBAR_ROCKS")
}

/// What is drawn as its own picture: a sliding panel, or the status icons
/// (they don't slide; rule 7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Drawn {
    Panel(Panel),
    Status,
}

impl Drawn {
    fn layout_id(self) -> &'static str {
        match self {
            Drawn::Panel(p) => p.layout_id(),
            Drawn::Status => "IDCTL_TIMER",
        }
    }
}

/// The pictures drawn (4c-2; the top bar since 4c-3; the map window since
/// M6 6d-3).
/// M6 6e-6: the popup (the Portal state's question), drawn last so it is
/// on top.
const DRAWN: [Drawn; 8] = [
    Drawn::Panel(Panel::Top),
    Drawn::Panel(Panel::BottomLeft),
    Drawn::Panel(Panel::Slots),
    Drawn::Panel(Panel::Meters),
    Drawn::Panel(Panel::BottomRight),
    Drawn::Panel(Panel::Map),
    Drawn::Status,
    Drawn::Panel(Panel::Popup),
];

/// The popup's buttons in the layout (their dynamic places and pictures
/// are assigned by world-change.md rule 26).
const POPUP_BUTTONS: [&str; 3] = ["IDCTL_POPUP_BTN1", "IDCTL_POPUP_BTN2", "IDCTL_POPUP_BTN3"];

/// Final local pixels, not another input to generic GUI conversion.
/// The highlighted control keeps its taller box when focus changes.
const POPUP_ROWS_HIGHLIGHTED: [i32; 2] = [145, 183];
const POPUP_ROWS_OTHER: [i32; 2] = [146, 182];

/// The seven shared text rows (world-change.md rule 26): dynamic y
/// overwrites the converted control; its authored horizontal edges stay.
const POPUP_LINE_OFFSETS: [&[i32]; 7] = [&[52], &[36, 44], &[20, 28, 36], &[4, 12, 20, 28], &[4, 8, 12, 16, 20], &[2, 4, 6, 8, 10, 12], &[0; 7]];

fn popup_line_box(converted: [i32; 4], n: usize, k: usize, high: bool) -> [i32; 4] {
    let (base, pitch) = if high { (36, 22) } else { (12, 18) };
    let offset = POPUP_LINE_OFFSETS.get(n.clamp(1, 7) - 1).and_then(|t| t.get(k)).copied().unwrap_or(0);
    let top = base + k as i32 * pitch + offset;
    [converted[0], top, converted[2], top + pitch]
}

/// The popup's buttons' looks (Q151 e, traced): plain `yesbtn.pba` frame
/// 0; highlighted `buyhibtn.pba` (the layout's BTN1 picture, the gold
/// outline; 88 x 25) stretched to the button; held down (mouse button or
/// Enter, until let go) frame 1 of that button's own picture, the label 1
/// right and 1 down.
const POPUP_BUTTON_PICTURE: &str = "yesbtn.pba";
/// `interface.md` rule 20a: a picture modifier with this bit is stretched
/// to its box.
const STRETCHED: u32 = 0x8000;
/// Rule 20: the bars' empty part, `4black.pbm` (tag 351, not in the
/// layout's bars).
const BLACK_TAG: i32 = 351;
const POPUP_HIGHLIGHT_PICTURE: &str = "buyhibtn.pba";
const POPUP_PRESSED_SHIFT: [i32; 2] = [1, 1];

/// The question shown in the popup (M6 6e-6).
#[derive(Debug, Clone, PartialEq)]
pub struct PopupShown {
    /// Up to 7 lines (rule 26).
    pub lines: Vec<String>,
    labels: Vec<String>,
    key_cursor: Option<Vec2>,
    help: Option<HelpNotice>,
    /// 0 = Yes, 1 = No.
    pub highlight: usize,
    /// The button held down (mouse or Enter), answered when let go.
    pub pressed: Option<usize>,
}

#[derive(Debug, Clone, PartialEq)]
enum HelpPage {
    Tutorial(u8),
    Catalog(usize),
    MapGo,
}

impl HelpPage {
    fn case(&self) -> u8 {
        match self {
            Self::Tutorial(n) => *n,
            Self::Catalog(i) => kq8_core::starting_help::CATALOG[*i],
            Self::MapGo => 151,
        }
    }
    fn checkbox(&self) -> bool {
        matches!(self,Self::Tutorial(case) if *case<170)
    }
}

#[derive(Debug, Clone, PartialEq)]
struct HelpNotice {
    page: HelpPage,
    disable_label: String,
    disable: bool,
}

impl PopupShown {
    fn button_box(&self, k: usize, parent_width: i32, high: bool) -> [i32; 4] {
        // Divide first, then multiply the integer spacing: W=370 gives
        // three-button left edges 48/140/232 (world-change.md rule 26).
        let spacing = parent_width / (self.labels.len() as i32 + 1);
        let left = spacing * (k as i32 + 1) - 44;
        let [top, bottom] = if self.help.as_ref().is_some_and(|h| h.page.checkbox()) {
            [142, 167]
        } else if k == self.highlight { POPUP_ROWS_HIGHLIGHTED } else { POPUP_ROWS_OTHER };
        let shift = if high { 44 } else { 0 };
        [left, top + shift, left + 88, bottom + shift]
    }
}

/// The map window's parts (`magic-map.md` rule 5).
const MAP_AREA: &str = "IDCTL_MAPWIN_MAP";
/// Rule 8: one line, or two.
const MAP_NAME_ONE: &str = "IDCTL_MAPWIN_NAME_TEXT1";
const MAP_NAME_TWO: [&str; 2] = ["IDCTL_MAPWIN_NAME_TEXT2", "IDCTL_MAPWIN_NAME_TEXT3"];
/// The page arrows and the "Go" button (unlit; rules 32, 38).
const MAP_BUTTONS: [&str; 3] = ["IDCTL_MAPWIN_LEFT", "IDCTL_MAPWIN_RIGHT", "IDCTL_MAPWIN_TELEPORT"];
/// The "Go" button and its lit picture's control, parked off screen
/// (`magic-map.md` rules 5, 38).
const MAP_GO: &str = "IDCTL_MAPWIN_TELEPORT";
const MAP_GO_ON: &str = "IDCTL_MAPWIN_TELEPORT_ON";
/// The bottom-right map slot (`interface.md` rule 45).
const MINIMAP: &str = "IDCTL_INVBAR_MINIMAP";

/// The magic map as the panels show it (M6 6d-3), copied from the rules
/// each update (the picture only when it changed).
#[derive(Debug, Clone, Default)]
struct MapShown {
    /// `magic-map.md` rule 2.
    active: bool,
    version: Option<u64>,
    /// The picture the big map shows (rule 34: another world's, or this
    /// world's) and this world's own (the mini-map, rule 27).
    pixels: Vec<u8>,
    own: Vec<u8>,
    /// Rule 34: another world's map is shown (no arrow).
    other: bool,
    /// Rule 8: the shown map's `mapName` number.
    name_number: Option<u32>,
    /// Rule 38: the "Go" button is lit.
    go_lit: bool,
    /// Rule 22 (display pixels from the area's centre).
    view: [f64; 4],
    /// Rule 27: the mini-map's own view (its size is used).
    mini_view: [f64; 4],
    /// Rule 11: Connor's last map pixel; rule 17: the arrow frame.
    pixel: Option<(i32, i32)>,
    frame: usize,
    arrow_file: String,
    /// Rule 8: the name (`500.MSG` 0 0 38 + index), its lines.
    name: Vec<String>,
}

/// The armour, hand and ranged slot pictures, their numbers and their
/// flashes, by layout name (rules 33, 34, 36), in [`Slot::ALL`] order.
const SLOT_PICTURES: [&str; 3] = ["IDCTL_INVBAR_ARMOR", "IDCTL_INVBAR_SHORT", "IDCTL_INVBAR_LONG"];
const SLOT_NUMBERS: [&str; 3] = ["IDCTL_INVBAR_ARMORTEXT", "IDCTL_INVBAR_SHORTTEXT", "IDCTL_INVBAR_LONGTEXT"];
const SLOT_FLASHES: [&str; 3] = ["IDCTL_INVBAR_ARMOR_FX", "IDCTL_INVBAR_SHORT_FX", "IDCTL_INVBAR_LONG_FX"];
/// Their red numbers (`interface.md` rule 32, `potions.md` rule 37).
const SLOT_RED_NUMBERS: [&str; 3] = ["IDCTL_INVBAR_ARMOR_ALTTXT", "IDCTL_INVBAR_SHORT_ALTTXT", "IDCTL_INVBAR_LONG_ALTTXT"];
/// The level-up flame over the level number (`interface.md` rule 26).
const LEVEL_FLAME: &str = "IDCTL_METERS_LEVELUP";

/// The status icons' picture (M5 5g-3): the layout's 336 wide, 57 tall
/// (from 4c-8, when the mask was drawn at its own 57 rows; now every icon
/// fits its 48-row place, Q143); every icon stands on its bottom.
const STATUS_SIZE: [i32; 2] = [336, 57];

/// What a status icon place shows (M5 5g-3, `potions.md` rule 35).
#[derive(Debug, Clone, PartialEq)]
enum StatusShown {
    Mask,
    /// A potion: its picture file (`extraData`) and the percent left.
    Potion { item: String, file: Option<String>, percent: i64 },
    /// A hook icon (`ropeandhook.md` rule 7; M6 6a-1): its picture file
    /// (the hook item type's `extraData`).
    Hook { name: &'static str, file: Option<String> },
}

/// One thing to draw, before its pictures and fonts are looked up.
#[derive(Debug, Clone, PartialEq)]
enum Spec {
    /// A picture (`interface.md` rule 20a): `stretch` = its modifier has
    /// 0x8000 (else once at its own size); `see_through`: its attribute's
    /// kind is 1 (`None`: not from a layout control, the picture's own
    /// flag).
    Pic { rect: [i32; 4], file: String, frame: usize, stretch: bool, see_through: Option<bool> },
    /// A meter's bar (rule 20): `file` over `shown` screen pixels,
    /// `black` (`4black.pbm`) over the rest.
    Bar { rect: [i32; 4], file: String, black: String, shown: u32 },
    /// A picture stretched to its rectangle (the popup's highlighted
    /// button).
    Stretch { rect: [i32; 4], file: String, frame: usize },
    /// Only the lowest `rows` rows of a picture (a potion's part left).
    Lower { rect: [i32; 4], file: String, frame: usize, rows: u32 },
    Text { rect: [i32; 4], font: String, justification: u32, text: String },
    /// The magic map (M6 6d-3): the picture's version, the view, the
    /// arrow (file, frame, top-left from the area's centre); `own`: this
    /// world's map (the mini-map), else the one shown (6d-6).
    Map { rect: [i32; 4], version: u64, view: [f64; 4], arrow: Option<(String, usize, [i32; 2])>, own: bool },
    /// Ours (M8 modern controls): the outline of the selected healing slot
    /// and of the item being chosen, and the gamepad's in the bars.
    Mark { rect: [i32; 4], rgb: [u8; 3] },
    /// Ours (M8 button hints rule 6): a healing slot that is not selected.
    Dim { rect: [i32; 4] },
}

/// The selected slot's outline: its width in screen pixels, and the gold
/// of the crosshair's ring.
const MARK_WIDTH: i32 = 2;
const MARK_COLOR: [u8; 3] = [255, 209, 64];
/// The brightness of the healing slots not selected, percent.
const DIM_PERCENT: u32 = 45;
/// The outline while the player looks through the bars.
const LOOK_COLOR: [u8; 3] = [255, 255, 255];

/// The healing slot chosen last (M8 modern controls); the shown selection
/// is `kq8_core::healing::selected`. Kept from world to world.
#[derive(Resource, Default)]
pub struct HealingSlot(pub usize);

/// A choice becomes the item in use this long after the last step (real
/// ms), so passing over an item does nothing.
const PICK_MS: f64 = 400.0;

/// The item being chosen with the wheel (M8 modern controls rule 4), kept
/// while the top bar shows it. `item` `None`: no item.
#[derive(Debug, Clone, PartialEq)]
struct QuestPick {
    item: Option<String>,
    wait_ms: f64,
    /// Not yet the item in use.
    pending: bool,
}

/// Looking through the bars with the gamepad (M8 gamepad rule 9).
struct BarLook {
    /// The outlined slot's control.
    control: String,
    /// The bottom bar was away and goes away again.
    bottom_was_away: bool,
}

/// The panels and what they show.
#[derive(Resource)]
pub struct Gui {
    game: GameDir,
    gui_files: crate::load::GuiFiles,
    tags: Tags,
    authored_root: Control,
    root: Control,
    screen: [u32; 2],
    scale: f32,
    pub(crate) palette: [Rgb; 256],
    source_palette: [Rgb; 256],
    palette_values: crate::live_palette::Values,
    palette_revision: u64,
    /// Pictures by lower-case file name (a `.pbm` is one, a `.pba` many);
    /// `None`: not found or not readable (logged once).
    files: HashMap<String, Option<Vec<Bitmap>>>,
    fonts: HashMap<String, Option<Font>>,
    pub panels: Panels,
    /// The Portal state's question, while open (M6 6e-6).
    pub popup: Option<PopupShown>,
    meters: Meters,
    /// The armour, hand and ranged slots' item types (rule 34).
    slot_types: [Option<String>; 3],
    /// Their picture files (their types' `GUIBitmap`).
    slot_files: [Option<String>; 3],
    /// The item objects worn there.
    slot_items: [Option<String>; 3],
    /// What Connor carries (4c-3); `None` before the first update.
    inv: InvView,
    first_inv: bool,
    /// The quest strip's first-shown index (`inventory.md` rule 6).
    quest_first: usize,
    /// Bound object/type identity by picture control. Count-only updates
    /// preserve the binding and do not restart its blink (Q109/Q110).
    inventory_bindings: HashMap<String, (String, String)>,
    blinks: HashMap<String, kq8_core::inventory::PictureBlink>,
    /// The description voice playing (`talking.md` rule 20).
    description: Option<u64>,
    /// The item in hand (4c-4) and the pointer's tag: its type's `cursor`,
    /// or the play pointer `IDBMA_CURS04` (`Gplayscr.kq`).
    hand: Option<String>,
    pointer: String,
    /// Each slot number's flash: when it started (real ms; rule 33).
    flashes: [Option<f64>; 3],
    /// Real time when the current level-up flame started.
    level_flame: Option<f64>,
    /// The bottom-bar key (`movekeys.kq` row 12, rule 10).
    space_key: Option<KeyCode>,
    /// The map key (`movekeys.kq` row 8, rule 10; `magic-map.md` rule 30).
    map_key: Option<KeyCode>,
    /// The magic map (M6 6d-3); `None` while the world has none.
    map: Option<MapShown>,
    /// 4c-11 (not in the original, the user's idea): the bottom bar's
    /// left and right panels at the window's edges instead of the 4:3
    /// screen's; `--corners on|off`, F6.
    pub corners: bool,
    /// The selected healing slot, drawn with an outline; the Modern style's.
    healing_mark: Option<usize>,
    /// The other seven are dimmed.
    slots_dim: bool,
    pick: Option<QuestPick>,
    /// The player looks through the bars with the gamepad.
    look: Option<BarLook>,
    /// The slot looked at last.
    looked_at: String,
    /// A choice ended: the strip closes its gap without blinking.
    strip_moved: bool,
    /// Connor's stats events already sent (rule 24).
    stats_events: Option<u64>,
    hands_off: bool,
    /// The status icon places (M5 5g-3), `IDCTL_TIMER_1` first.
    status: [Option<StatusShown>; kq8_core::potions::ICON_PLACES],
    /// What each drawn picture was last made from.
    last: HashMap<&'static str, Vec<Spec>>,
    log: Option<Log>,
}

/// The screen rectangles of the shown panels, as shares of the window
/// (left, top, right, bottom): a click there is not a world click.
#[derive(Resource, Default)]
pub struct GuiCover(pub Vec<(&'static str, [f32; 4])>);

impl Gui {
    #[cfg(test)]
    pub(crate) fn help_snapshot(&self) -> Option<(u8, Option<usize>, usize)> {
        let popup = self.popup.as_ref()?;
        let help = popup.help.as_ref()?;
        let catalog = match help.page { HelpPage::Catalog(index) => Some(index), _ => None };
        Some((help.page.case(), catalog, popup.highlight))
    }

    /// Q207: resolve again from authored edges without replacing panel,
    /// inventory, map, animation or palette state.
    pub(crate) fn resize(&mut self, screen: [u32; 2]) {
        if self.screen == screen { return; }
        self.root = gui_draw::resolve_layout(&self.authored_root, screen);
        self.screen = screen;
        self.scale = kq8_core::caption::scale(screen);
        self.last.clear();
        self.note(format!("GUI resized to {}x{}; retained panel/item/map clocks and state", screen[0], screen[1]));
    }

    pub(crate) fn screen_size(&self) -> [u32; 2] { self.screen }

    pub fn apply_palette(&mut self, values: crate::live_palette::Values) {
        if values == self.palette_values { return; }
        self.palette = kq8_data::palette::for_output(self.source_palette,values.brightness,values.output);
        self.palette_values = values;
        self.palette_revision += 1;
        self.last.clear();
    }

    pub fn restore_panels(&mut self, saved: &Panels) -> Result<(), String> {
        if !saved.valid_checkpoint() { return Err("invalid HUD panel checkpoint".into()); }
        self.panels = saved.clone();
        self.hands_off = saved.hands_off_active();
        self.note(format!("HUD checkpoint restored: {}", self.panels.status()));
        Ok(())
    }
}

/// M6 6d-4 (`magic-map.md` rules 23, 24): a drag that started on the map
/// area: left (pan) or right (zoom), the pointer's last place (screen
/// pixels), and the movements so far. The camera leaves the mouse alone
/// while one runs.
#[derive(Resource, Default)]
pub struct MapDrag(pub Option<(bool, [f32; 2], u32)>);

/// 4c-6: the game's 4:3 screen in the window (left, top, width, height,
/// window pixels), from `kq8_core::panels::screen_frame`.
#[derive(Resource, Default, Clone, Copy)]
pub struct ScreenFrame(pub [f32; 4]);

/// Every frame, first: fits the 4:3 screen into the window; each new
/// frame in `viewer.log`.
pub fn fit_screen(window: Query<&Window, With<bevy::window::PrimaryWindow>>, mut frame: ResMut<ScreenFrame>, shared: Res<crate::Shared>) {
    let Ok(w) = window.single() else { return };
    let new = kq8_core::panels::screen_frame([w.width(), w.height()]);
    if new != frame.0 {
        frame.0 = new;
        let [l, t, fw, fh] = new;
        shared.log.lock().unwrap().detail(format!(
            "screen: window {}x{}: the game's 4:3 screen at left {l:.1} top {t:.1}, {fw:.1}x{fh:.1} (the panels, the caption and the pointer on it; the world fills the window; 4c-6)",
            w.width(),
            w.height()
        ));
    }
}

/// Where the caption box goes (`interface.md` rule 51), screen pixels:
/// the top of the highest bottom panel; the map's right edge.
#[derive(Resource, Default, Clone, Copy)]
pub struct CaptionPlace {
    pub bottom: Option<f32>,
    pub map_right: Option<f32>,
}

/// `--key NAME,N` (4c-2): a key pressed before update N + 1 (`space`,
/// `1`-`8`), or a click on a control of the bars (`left:NAME`,
/// `right:NAME`, NAME as in `Gplayscr.gui`, 4c-3).
#[derive(Resource, Default)]
pub struct KeyAt(pub Vec<(String, u64)>);

/// A Windows virtual-key number (`movekeys.kq` `KeyChar<n>`) as a Bevy
/// key; only the ones the panels use.
fn virtual_key(n: i64) -> Option<KeyCode> {
    u8::try_from(n).ok().and_then(crate::keyboard_input::physical)
}

/// The first of `names` (paths under the install) that exists.
fn first_found(game: &GameDir, names: &[String]) -> Option<(String, Vec<u8>)> {
    names.iter().find_map(|n| Some((n.clone(), std::fs::read(game.find(n)?).ok()?)))
}

/// Reads the layout, the tag file, the world's palette and the keys
/// (`movekeys.kq`). `None` (logged) if the layout can't be read.
pub fn load_gui(game: &GameDir, region: &crate::load::World, main: &mut Log) -> Option<Gui> {
    let world = &region.name;
    let fail = |main: &mut Log, why: String| {
        main.summary(format!("gui: {why}; no panels drawn"));
        None
    };
    let Some((_, tag_bytes)) = first_found(game, &["GAME/Resource/kqGuiTag.TTAG".into()]) else { return fail(main, "no kqGuiTag.TTAG".into()) };
    let (tags, _) = Tags::parse(&String::from_utf8_lossy(&tag_bytes));
    let Some((_, gui_bytes)) = first_found(game, &["GAME/Resource/Gplayscr.gui".into()]) else { return fail(main, "no Gplayscr.gui".into()) };
    let root = match kq8_data::gui::parse(&gui_bytes) {
        Ok(l) => l,
        Err(e) => return fail(main, format!("Gplayscr.gui: {e}")),
    };
    // interface.md rules 1c-1f (Q118): the world's objectPalette.
    let (pal_names, pal_note) = crate::load::screen_palette_paths(game, world);
    let Some((pal_path, pal_bytes)) = first_found(game, &pal_names) else { return fail(main, format!("no palette found ({pal_note}; tried {pal_names:?})")) };
    let source_palette = match kq8_data::Palette::parse(&pal_bytes) {
        Ok(p) => p.shown_colors(),
        Err(e) => return fail(main, format!("{pal_path}: {e}")),
    };
    let palette = crate::option_settings::screen_palette(game,source_palette);
    let wide = crate::talk_view::set800mode(game);
    let screen = kq8_core::caption::screen(wide);
    let scale = kq8_core::caption::scale(screen);
    let authored_root = root;
    let root = gui_draw::resolve_layout(&authored_root, screen);
    // Rule 10: the bottom-bar key is row 12 of movekeys.kq, the map key
    // row 8 (M6 6d-3).
    let keys_file = first_found(game, &["movekeys.kq".into()]).map(|(_, b)| kq8_data::kq_text::parse(&b));
    let row = |n: u32, default: KeyCode, manual: &str| match &keys_file {
        Some(file) => {
            let s = file.first();
            let char_n = s.and_then(|s| s.number(&format!("KeyChar{n}"))).and_then(Result::ok).map(|v| v as i64);
            let word_n = s.and_then(|s| s.get(&format!("KeyWord{n}"))).unwrap_or("?").to_string();
            let key = char_n.and_then(virtual_key);
            (key, format!("movekeys.kq row {n}: KeyChar{n}={char_n:?} KeyWord{n}={word_n} -> {key:?}"))
        }
        None => (Some(default), format!("no movekeys.kq: {manual} (the manual's default)")),
    };
    let (space_key, key_line) = row(12, KeyCode::Space, "Space");
    let (map_key, map_key_line) = row(8, KeyCode::Tab, "Tab");
    let mut log = match Log::create("gui") {
        Ok(l) => Some(l),
        Err(e) => {
            main.summary(format!("gui: cannot create gui.log: {e}; panels still drawn, not logged"));
            None
        }
    };
    let head = format!(
        "gui: Gplayscr.gui read; screen {}x{} (set800mode {wide}; parent-relative integer geometry, Q207); palette {pal_path} (world.cs: {pal_note}; interface.md rule 1c); the bottom-bar key: {key_line}; the map key: {map_key_line} (interface.md rule 10)",
        screen[0], screen[1]
    );
    main.summary(&head);
    main.summary(format!("gui: fresh palette brightness {}; display gamma not applied", crate::option_settings::brightness(game)));
    if let Some(l) = &mut log {
        l.detail("gui.log: panels shown and hidden with the reason and real time; per stats event the values sent and the bar widths (docs/behaviour/interface.md)");
        l.detail(&head);
    }
    // The screen opens with the bottom bar shown (the user's check 3 in
    // the original; rule 19).
    let panels = Panels::new(&[Panel::BottomLeft, Panel::Slots, Panel::Meters, Panel::BottomRight]);
    Some(Gui {
        popup: None,
        game: game.clone(),
        gui_files: region.gui_files(),
        tags,
        authored_root,
        root,
        screen,
        scale,
        palette,
        source_palette,
        palette_values: region.palette_values(),
        palette_revision: 0,
        files: HashMap::new(),
        fonts: HashMap::new(),
        panels,
        meters: Meters::default(),
        slot_types: [None, None, None],
        slot_files: [None, None, None],
        slot_items: [None, None, None],
        inv: InvView::default(),
        first_inv: true,
        quest_first: 0,
        inventory_bindings: HashMap::new(),
        blinks: HashMap::new(),
        description: None,
        hand: None,
        pointer: PLAY_POINTER.into(),
        flashes: [None; 3],
        level_flame: None,
        space_key,
        map_key,
        map: None,
        corners: false,
        healing_mark: None,
        slots_dim: false,
        pick: None,
        look: None,
        looked_at: String::new(),
        strip_moved: false,
        stats_events: None,
        hands_off: false,
        status: Default::default(),
        last: HashMap::new(),
        log,
    })
}

impl Gui {
    fn note(&mut self, line: impl AsRef<str>) {
        if let Some(l) = &mut self.log {
            l.detail(line);
        }
    }

    /// Loads a picture file once (`.pbm` one bitmap, `.pba` an array).
    fn load_file(&mut self, name: &str) {
        let key = name.to_ascii_lowercase();
        if self.files.contains_key(&key) {
            return;
        }
        let read = self.gui_files.read(&self.game, name).map(|(path, b)| {
            let r = if key.ends_with(".pba") { kq8_data::font::bitmap_array(&b) } else { Bitmap::parse(&b).map(|b| vec![b]) };
            (path, r)
        });
        let value = match read {
            Some((path, Ok(v))) => {
                let sizes: Vec<String> = v.iter().take(3).map(|b| format!("{}x{}", b.width, b.height)).collect();
                self.note(format!("picture {path}: {} frame(s), {} (flags 0x{:x})", v.len(), sizes.join(", "), v.first().map_or(0, |b| b.flags)));
                Some(v)
            }
            Some((path, Err(e))) => {
                self.note(format!("picture {path}: {e}; not drawn"));
                None
            }
            None => {
                self.note(format!("picture {name}: absent from regional and shared GUI files"));
                None
            }
        };
        self.files.insert(key, value);
    }

    fn load_font(&mut self, name: &str) {
        let key = name.to_ascii_lowercase();
        if self.fonts.contains_key(&key) {
            return;
        }
        let font = self.gui_files.read(&self.game, name).and_then(|(path, b)| match Font::parse(&b) {
            Ok(f) => {
                self.note(format!("font {path}: height {}", f.char_height));
                Some(gui_draw::gui_font(f))
            }
            Err(e) => {
                self.note(format!("font {path}: {e}; its texts not drawn"));
                None
            }
        });
        self.fonts.insert(key, font);
    }

    /// A tag name's file (`IDBMP_2SORD1` → `2sord1.pbm`).
    fn file_of(&self, tag_name: &str) -> Option<String> {
        self.tags.id_of(tag_name).and_then(|id| self.tags.string(id)).map(str::to_string)
    }

    /// The control named `name` in the layout.
    fn control(&self, name: &str) -> Option<&Control> {
        self.tags.id_of(name).and_then(|id| self.root.find(id as u32))
    }

    fn authored_control(&self, name: &str) -> Option<&Control> {
        self.tags.id_of(name).and_then(|id| self.authored_root.find(id as u32))
    }

    /// Dynamic popup geometry overwrites already converted local controls
    /// (world-change.md rule 26); drawing adds the parent origin once.
    fn popup_line_rect(&self, lines: usize, k: usize) -> Option<[i32; 4]> {
        let dialog = self.control(Panel::Popup.layout_id())?;
        let name = format!("IDCTL_POPUP_TEXT{}", k + 1);
        let (_, rect) = self.controls(dialog).into_iter().find(|(c, _)| self.name_of(c) == name)?;
        Some(popup_line_box(rect, lines, k, self.screen == [800, 600]))
    }

    fn popup_button_rect(&self, popup: &PopupShown, k: usize) -> Option<[i32; 4]> {
        let dialog = self.control(Panel::Popup.layout_id())?;
        Some(popup.button_box(k, dialog.rect[2] - dialog.rect[0], self.screen == [800, 600]))
    }

    fn popup_key_target(&self, popup: &PopupShown, frame: [f32; 4]) -> Option<Vec2> {
        let dialog = self.control(Panel::Popup.layout_id())?;
        let rect = self.popup_button_rect(popup, popup.highlight)?;
        let [left, top, width, _] = frame;
        let scale = width / self.screen[0] as f32;
        // The 16-pixel y offset follows the midpoint/origin addition at
        // both original resolutions (world-change.md rule 26).
        Some(Vec2::new(
            left + (dialog.rect[0] + (rect[0] + rect[2]) / 2) as f32 * scale,
            top + (dialog.rect[1] + (rect[1] + rect[3]) / 2 + 16) as f32 * scale,
        ))
    }

    fn name_of(&self, c: &Control) -> String {
        self.tags.name(c.id as i32).unwrap_or("?").to_string()
    }

    /// Every control of `dialog` with its rectangle relative to it; a
    /// child dialog's controls are moved by its corner (rule 5).
    fn controls<'a>(&'a self, dialog: &'a Control) -> Vec<(&'a Control, [i32; 4])> {
        let mut out: Vec<(&Control, [i32; 4])> = dialog.controls.iter().map(|c| (c, c.rect)).collect();
        for child in &dialog.dialogs {
            let [dx, dy, ..] = child.rect;
            out.extend(self.controls(child).into_iter().map(|(c, [l, t, r, b])| (c, [l + dx, t + dy, r + dx, b + dy])));
        }
        out
    }

    fn blank(&self, control: &str) -> bool {
        // While the player chooses, every picture stays visible.
        let choosing = self.shows_held() && (control.starts_with("IDCTL_INVBAR_QUEST")
            || matches!(control, "IDCTL_INVBAR_GOLD" | "IDCTL_INVBAR_ROPE" | "IDCTL_INVBAR_ROCKS"));
        !choosing && self.blinks.get(control).is_some_and(|blink| blink.blank())
    }

    /// The picture file an item shows in its slot, or `None` while it
    /// blinks (then the layout's empty picture).
    fn shown_file(&self, control: &str, item: &Option<(String, Option<String>)>) -> Option<String> {
        let (_, file) = item.as_ref()?;
        if self.blank(control) {
            None
        } else {
            file.clone()
        }
    }

    /// A real assignment, including rebuilding an initially empty panel,
    /// begins blinking. Re-observing the same object/type does not.
    fn bind_inventory_pictures(&mut self, items: &kq8_core::item::Items) {
        let controls = SLOT_PICTURES.into_iter().map(str::to_owned)
            .chain((1..=7).map(|i| format!("IDCTL_INVBAR_QUEST{i}")))
            .chain((1..=8).map(|i| format!("IDCTL_HEALTHBAR_{i}")))
            .chain(["IDCTL_INVBAR_MASK", "IDCTL_INVBAR_GOLD", "IDCTL_INVBAR_ROPE", "IDCTL_INVBAR_ROCKS"].map(str::to_owned));
        let next: HashMap<_, _> = controls.filter_map(|control| {
            let name = self.item_at(&control, false)?;
            let kind = items.get(&name)?.kind.clone();
            Some((control, (name, kind)))
        }).collect();
        self.blinks.retain(|control, _| next.contains_key(control));
        // Choosing with the wheel only moves pictures along the strip.
        let quiet = std::mem::take(&mut self.strip_moved) || self.shows_held();
        for (control, identity) in &next {
            if quiet && control.starts_with("IDCTL_INVBAR_QUEST") { continue; }
            if self.inventory_bindings.get(control) != Some(identity) {
                self.blinks.insert(control.clone(), kq8_core::inventory::PictureBlink::assigned());
            }
        }
        self.inventory_bindings = next;
    }

    /// Observe only pictures actually drawn. Shared real-time phase is
    /// supplied by the renderer; missed bands are not replayed afterward.
    fn observe_inventory_pictures(&mut self, d: Drawn, shared_ms: f64) {
        let controls: Vec<_> = self.control(d.layout_id()).map(|dialog|
            self.controls(dialog).into_iter().map(|(c, _)| self.name_of(c)).collect()).unwrap_or_default();
        for control in controls {
            if control == "IDCTL_INVBAR_GOLD" && self.inv.gold.as_ref().is_some_and(|(name, ..)| self.hand.as_ref() == Some(name)) {
                continue; // Held money refreshes its normal picture at draw.
            }
            if let Some(blink) = self.blinks.get_mut(&control) { blink.draw(shared_ms); }
        }
        self.blinks.retain(|_, blink| !blink.finished());
    }

    /// The quest strip's items now: the held one left out, the others
    /// closing the gap (`inventory.md` rule 7). While the player chooses
    /// all are shown, so the strip stands still under the outline.
    fn strip(&self) -> Vec<(String, Option<String>)> {
        self.inv.quest.iter().filter(|(n, _)| self.shows_held() || self.hand.as_deref() != Some(n.as_str())).cloned().collect()
    }

    /// What item a control shows (for clicks): its name.
    fn item_at(&self, control: &str, left: bool) -> Option<String> {
        let strip = self.strip();
        let slot_no = |prefix: &str| control.strip_prefix(prefix).and_then(|k| k.parse::<usize>().ok());
        if let Some(k) = slot_no("IDCTL_INVBAR_QUEST") {
            // Rule 12: a left click on the empty place returns the held
            // quest item. A right click on an empty cell does nothing
            // (rule 10); it must not describe the item in the pointer.
            return strip.get(self.quest_first + k - 1).map(|(n, _)| n.clone()).or_else(|| {
                if left { self.hand.clone().filter(|h| self.inv.quest.iter().any(|(n, _)| n == h)) }
                else { None }
            });
        }
        if let Some(k) = slot_no("IDCTL_HEALTHBAR_") {
            return self.inv.slots.get(k.wrapping_sub(1))?.as_ref().filter(|(_, c, _)| *c > 0).map(|(n, ..)| n.clone());
        }
        if let Some(k) = SLOT_PICTURES.iter().position(|n| *n == control) {
            return self.slot_items[k].clone();
        }
        match control {
            "IDCTL_INVBAR_MASK" => self.inv.mask.as_ref().map(|(n, _)| n.clone()),
            "IDCTL_INVBAR_GOLD" => self.inv.gold.as_ref().map(|(n, ..)| n.clone()),
            "IDCTL_INVBAR_ROPE" => self.inv.rope.clone(),
            "IDCTL_INVBAR_ROCKS" => self.inv.rocks.as_ref().map(|(n, ..)| n.clone()),
            _ => None,
        }
    }

    /// What drawn picture `d` is made of now (its layout size and the
    /// pieces), or `None` if its block is missing.
    fn specs(&self, d: Drawn) -> Option<([i32; 2], Vec<Spec>)> {
        if d == Drawn::Status {
            return self.status_specs();
        }
        let dialog = self.control(d.layout_id())?;
        let [l, t, r, b] = dialog.rect;
        let now = self.panels.now_ms;
        let strip = self.strip();
        let mut out = Vec::new();
        // The popup's buttons' font (6e-6).
        let mut popup_font = None;
        let mut popup_text_font: Option<String> = None;
        let mut dims = Vec::new();
        for (c, rect) in self.controls(dialog) {
            let name = self.name_of(c);
            if let (Some(k), Kind::Text { text, .. }) = (POPUP_BUTTONS.iter().position(|b| *b == name), &c.kind) {
                if k == 0 {
                    popup_font = self.tags.string(text.font).map(str::to_string);
                }
                continue;
            }
            // These three controls belong to starting help. Region
            // confirmations share the panel but hide the checkbox.
            if name.starts_with("IDCTL_POPUP_CHECKBOX") {
                if let Some(help) = self.popup.as_ref().and_then(|popup| popup.help.as_ref()).filter(|h|h.page.checkbox()) {
                    match &c.kind {
                        Kind::Bitmap(p) => {
                            if let Some(file) = self.tags.string(p.bitmap) {
                                out.push(Spec::Pic { rect, file: file.into(), frame: 0, stretch: p.modifier & STRETCHED != 0, see_through: None });
                            }
                        }
                        Kind::Text { text, .. } => {
                            let label = if name == "IDCTL_POPUP_CHECKBOX_TEXT" { &help.disable_label } else if help.disable { "X" } else { "" };
                            if let Some(font) = self.tags.string(text.font).filter(|_| !label.is_empty()) {
                                out.push(Spec::Text { rect, font: font.into(), justification: text.justification, text: label.into() });
                            }
                        }
                        _ => {}
                    }
                }
                continue;
            }
            let slot = |list: &[&str; 3]| list.iter().position(|n| *n == name);
            let numbered = |prefix: &str| name.strip_prefix(prefix).and_then(|k| k.parse::<usize>().ok());
            match &c.kind {
                Kind::Bitmap(p) => {
                    let default = self.tags.string(p.bitmap).map(str::to_string);
                    // On top of the picture, as on the healing slots below.
                    if self.look.as_ref().is_some_and(|look| look.control == name) { out.push(Spec::Mark { rect, rgb: LOOK_COLOR }); }
                    if self.pick_mark().is_some_and(|m| self.item_at(&name, false).as_deref() == Some(m)) { out.push(Spec::Mark { rect, rgb: MARK_COLOR }); }
                    let file = if let Some(k) = slot(&SLOT_PICTURES) {
                        // Rule 34: the worn item's picture, else the empty one.
                        (!self.blank(&name)).then(|| self.slot_files[k].clone()).flatten()
                    } else if let Some(k) = numbered("IDCTL_INVBAR_QUEST") {
                        // inventory.md rules 5-6: from the first-shown index.
                        self.shown_file(&name, &strip.get(self.quest_first + k - 1).cloned())
                    } else if let Some(k) = numbered("IDCTL_HEALTHBAR_") {
                        // Rules 38-39: a stack at 0 shows the empty picture.
                        let item = self.inv.slots.get(k - 1).cloned().flatten().filter(|(_, n, _)| *n > 0).map(|(n, _, f)| (n, f));
                        // On top of the slot's picture, under its number.
                        if self.healing_mark == Some(k - 1) {
                            out.push(Spec::Mark { rect, rgb: MARK_COLOR });
                        } else if self.slots_dim {
                            dims.push(Spec::Dim { rect });
                        }
                        self.shown_file(&name, &item)
                    } else {
                        match name.as_str() {
                            // Rule 41: the mask piece carried.
                            "IDCTL_INVBAR_MASK" => self.shown_file(&name, &self.inv.mask),
                            // Rule 43: the coins by count.
                            "IDCTL_INVBAR_GOLD" => {
                                let held = self.inv.gold.as_ref().is_some_and(|(n, ..)| self.hand.as_ref() == Some(n));
                                if !held && self.blank(&name) {
                                    None
                                } else {
                                    self.file_of(kq8_core::inventory::CountedPicture::Gold.tag(self.inv.gold.as_ref().map_or(0, |(_, count, _)| *count)))
                                }
                            },
                            // Rule 45: the rope carried.
                            "IDCTL_INVBAR_ROPE" => self.inv.rope.as_ref().filter(|_| !self.blank(&name)).and_then(|_| self.file_of("IDBMP_2ROPE1")),
                            "IDCTL_INVBAR_ROCKS" => if self.blank(&name) { None } else {
                                self.file_of(kq8_core::inventory::CountedPicture::Rocks.tag(self.inv.rocks.as_ref().map_or(0, |(_, count, _)| *count)))
                            },
                            _ => None,
                        }
                    }
                    .or(default);
                    // Rule 20: the meters' bars cut to a width.
                    let full = (rect[2] - rect[0]).max(0) as u32;
                    let cut = match name.as_str() {
                        "IDCTL_METERS_HEALTH" => Some(meters::bar_width(full, self.meters.health_percent)),
                        "IDCTL_METERS_EXP" => Some(meters::bar_width(full, self.meters.experience_percent)),
                        _ => None,
                    };
                    // M6 6d-5 (magic-map.md rule 27): while the map is active
                    // the slot draws it at the mini-map's own size, Connor's
                    // pixel at its middle, with his arrow, over the empty
                    // picture; it never blinks (Q150 d, interface.md rule 44).
                    if name == MINIMAP {
                        if let Some((m, p)) = self.map.as_ref().filter(|m| m.active && m.version.is_some()).and_then(|m| m.pixel.map(|p| (m, p))) {
                            let (w, h) = (m.mini_view[2] - m.mini_view[0], m.mini_view[3] - m.mini_view[1]);
                            let (left, top) = (-(p.0 as f64) * w / kq8_data::magic_map::MAP_SIZE as f64, -(p.1 as f64) * h / kq8_data::magic_map::MAP_SIZE as f64);
                            let view = kq8_core::magic_map::View { left, top, right: left + w, bottom: top + h };
                            out.push(Spec::Map { rect, version: m.version.unwrap_or(0), view: view.as_array(), arrow: Some((m.arrow_file.clone(), m.frame, [p.0, p.1])), own: true });
                        }
                    }
                    // M6 6d-3 (magic-map.md rules 6, 18): the map over the
                    // black area, the arrow when Connor's pixel is known.
                    if name == MAP_AREA {
                        if let Some(m) = self.map.as_ref().filter(|m| m.version.is_some()) {
                            // Rule 34: no arrow on another world's map.
                            let arrow = m.pixel.filter(|_| !m.other).map(|p| {
                                (m.arrow_file.clone(), m.frame, [p.0, p.1])
                            });
                            out.push(Spec::Map { rect, version: m.version.unwrap_or(0), view: m.view, arrow, own: false });
                        }
                    }
                    // Rule 20 (Q108 b): a bar is its picture over the shown
                    // width and `4black.pbm` over the rest (the black the
                    // user saw in the original, Q111 d); nothing if either
                    // picture is missing. Rule 20a: others by their modifier
                    // and attribute.
                    match (file, cut) {
                        (Some(file), Some(shown)) => {
                            if let Some(black) = self.tags.string(BLACK_TAG) {
                                out.push(Spec::Bar { rect, file, black: black.to_string(), shown });
                            }
                        }
                        (Some(file), None) => out.push(Spec::Pic { rect, file, frame: 0, stretch: p.modifier & STRETCHED != 0, see_through: Some(p.attribute & 7 == 1) }),
                        (None, _) => {}
                    }
                }
                Kind::Text { text, pictures: None } => {
                    // Rules 23, 36, 39, 43, 45: the numbers we set; the
                    // layout's own placeholder texts ("0", "3Dfx") are not
                    // drawn, nor the red alternative numbers (rule 32, M5).
                    let count = kq8_core::inventory::count_text;
                    let value = match (slot(&SLOT_NUMBERS), name.as_str()) {
                        // potions.md rule 37: the red number replaces the
                        // white one while it is on.
                        (Some(k), _) if self.meters.red[k] => None,
                        (Some(k), _) => self.meters.numbers.map(|n| n[k].to_string()),
                        (None, n) if slot(&SLOT_RED_NUMBERS).is_some() => {
                            let k = SLOT_RED_NUMBERS.iter().position(|x| *x == n).expect("listed");
                            self.meters.numbers.filter(|_| self.meters.red[k]).map(|n| n[k].to_string())
                        }
                        (None, "IDCTL_METERS_LEVEL") => Some(self.meters.level.to_string()),
                        // world-change.md rule 26: the question's lines are
                        // placed below (6e fix), not in the layout's slots.
                        (None, n) if n.starts_with("IDCTL_POPUP_TEXT") => {
                            if n == "IDCTL_POPUP_TEXT1" {
                                popup_text_font = self.tags.string(text.font).map(str::to_string);
                            }
                            None
                        }
                        // magic-map.md rule 8: one line in TEXT1, two in
                        // TEXT2 and TEXT3.
                        (None, MAP_NAME_ONE) => self.map.as_ref().filter(|m| m.name.len() == 1).map(|m| m.name[0].clone()),
                        (None, n) if MAP_NAME_TWO.contains(&n) => {
                            let k = MAP_NAME_TWO.iter().position(|x| *x == n).expect("listed");
                            self.map.as_ref().filter(|m| m.name.len() >= 2).map(|m| m.name[k].clone())
                        }
                        (None, "IDCTL_INVBAR_GOLDTEXT") => count(self.inv.gold.as_ref().map(|(_, c, _)| *c), true),
                        (None, "IDCTL_INVBAR_ROCKSTEXT") => count(self.inv.rocks.as_ref().map(|(_, c, _)| *c), true),
                        (None, n) => match n.strip_prefix("IDCTL_HEALTHBAR_").and_then(|k| k.strip_suffix("TEXT")).and_then(|k| k.parse::<usize>().ok()) {
                            Some(k) => count(self.inv.slots.get(k - 1).cloned().flatten().map(|(_, c, _)| c), false),
                            None => None,
                        },
                    };
                    if let (Some(value), Some(font)) = (value, self.tags.string(text.font)) {
                        out.push(Spec::Text { rect, font: font.to_string(), justification: text.justification, text: value });
                    }
                }
                Kind::Text { pictures: Some(p), .. } => {
                    let Some(file) = self.tags.string(p.bitmap).map(str::to_string) else { continue };
                    // Rule 33: a slot's flash plays once over its slot.
                    // Its colour 0 by the file's own transparent flag, not
                    // the attribute (0x8, "solid" by rule 20a): drawn
                    // solid they were black boxes, see-through in the
                    // original (the user's check 2026-10-25; asked: Q171).
                    if let Some(k) = slot(&SLOT_FLASHES) {
                        let frame = self.flashes[k].and_then(|start| one_shot_frame(now - start, self.frame_count(&file)));
                        if let (Some(frame), Some(at)) = (frame, self.control(SLOT_PICTURES[k])) {
                            out.push(Spec::Pic { rect: at.rect, file, frame, stretch: p.modifier & STRETCHED != 0, see_through: None });
                        }
                    } else if MAP_BUTTONS.contains(&name.as_str()) {
                        // magic-map.md rule 5: the page arrows and the "Go"
                        // button, their first frames; rule 38 (M6 6d-7): lit,
                        // the "on" picture over it.
                        let lit = name == MAP_GO && self.map.as_ref().is_some_and(|m| m.go_lit);
                        let on = self.control(MAP_GO_ON).and_then(|c| match &c.kind {
                            Kind::Text { pictures: Some(p), .. } => self.tags.string(p.bitmap).map(str::to_string),
                            _ => None,
                        });
                        let file = on.filter(|_| lit).unwrap_or(file);
                        out.push(Spec::Pic { rect, file, frame: 0, stretch: p.modifier & STRETCHED != 0, see_through: Some(p.attribute & 7 == 1) });
                    } else if name == LEVEL_FLAME {
                        if let Some(frame) = self.level_flame.and_then(|start| one_shot_frame(now - start, self.frame_count(&file))) {
                            out.push(Spec::Pic { rect, file, frame, stretch: p.modifier & STRETCHED != 0, see_through: None });
                        }
                    }
                }
                _ => {}
            }
        }
        // Over the slots' pictures and numbers.
        out.splice(0..0, dims);
        // 6e-6, rule 26: Yes left, No right, the highlighted one in its
        // look; on top of everything else (first in the list).
        if d == Drawn::Panel(Panel::Popup) {
            if let Some(p) = &self.popup {
                let mut buttons = Vec::new();
                for (k, label) in p.labels.iter().enumerate() {
                    if label.is_empty() { continue; }
                    let Some(rect) = self.popup_button_rect(p, k) else { continue };
                    let down = p.pressed == Some(k);
                    if let Some(font) = &popup_font {
                        let [dx, dy] = if down { POPUP_PRESSED_SHIFT } else { [0, 0] };
                        let at = [rect[0] + dx, rect[1] + dy, rect[2] + dx, rect[3] + dy];
                        buttons.push(Spec::Text { rect: at, font: font.clone(), justification: 0xC, text: label.clone() });
                    }
                    buttons.push(if p.highlight == k {
                        Spec::Stretch { rect, file: POPUP_HIGHLIGHT_PICTURE.to_string(), frame: usize::from(down) }
                    } else if down {
                        Spec::Pic { rect, file: POPUP_BUTTON_PICTURE.to_string(), frame: 1, stretch: true, see_through: None }
                    } else {
                        Spec::Pic { rect, file: POPUP_BUTTON_PICTURE.to_string(), frame: 0, stretch: true, see_through: None }
                    });
                }
                // The lines (Q151 d), each centred in its box.
                if let Some(font) = popup_text_font.clone().or_else(|| popup_font.clone()) {
                    for (k, line) in p.lines.iter().enumerate() {
                        let Some(rect) = self.popup_line_rect(p.lines.len(), k) else { continue };
                        buttons.push(Spec::Text { rect, font: font.clone(), justification: 0xC, text: line.clone() });
                    }
                }
                out.splice(0..0, buttons);
            }
        }
        Some(([r - l, b - t], out))
    }

    /// Where the question's lines land (left, top, width) in layout pixels,
    /// for the log.
    fn popup_text_places(&mut self) -> Vec<(i32, i32, i32)> {
        let Some(p) = self.popup.clone() else { return Vec::new() };
        let Some(dialog) = self.control(Panel::Popup.layout_id()) else { return Vec::new() };
        let font = self.controls(dialog).into_iter().find_map(|(c, _)| match &c.kind {
            Kind::Text { text, pictures: None } if self.name_of(c) == "IDCTL_POPUP_TEXT1" => self.tags.string(text.font).map(str::to_string),
            _ => None,
        });
        let Some(font) = font else { return Vec::new() };
        self.load_font(&font);
        let Some(Some(f)) = self.fonts.get(&font.to_ascii_lowercase()) else { return Vec::new() };
        p.lines
            .iter()
            .enumerate()
            .filter_map(|(k, line)| {
                let w = gui_draw::text_width(f, line);
                let (x, ty) = gui_draw::text_origin(self.popup_line_rect(p.lines.len(), k)?, 0xC, w, f.char_height, 1.0);
                Some((x, ty, w))
            })
            .collect()
    }

    /// The popup's button under window point `at` (6e-6): 0 Yes, 1 No.
    fn popup_button_at(&self, frame: [f32; 4], at: Vec2) -> Option<usize> {
        let dialog = self.control(Panel::Popup.layout_id())?;
        let [fl, ft, fw, _] = frame;
        let k = fw / self.screen[0] as f32;
        // Window pixels -> resolved GUI pixels from the panel's top-left.
        let x = (at.x - fl) / k - dialog.rect[0] as f32;
        let y = (at.y - ft) / k - dialog.rect[1] as f32;
        let popup = self.popup.as_ref()?;
        let inside = |r: [i32; 4]| x >= r[0] as f32 && x < r[2] as f32 && y >= r[1] as f32 && y < r[3] as f32;
        if let Some(k)=(0..popup.labels.len()).find(|&k| self.popup_button_rect(popup, k).is_some_and(inside)) {return Some(k);}
        let checkbox=popup.help.as_ref().is_some_and(|h|h.page.checkbox()) &&
            self.controls(dialog).into_iter().any(|(c,r)|self.name_of(c).starts_with("IDCTL_POPUP_CHECKBOX") && inside(r));
        checkbox.then_some(3)
    }

    /// The control under screen point (`x`, `y`) of drawn picture `d`
    /// standing at (`left`, `top`): the first listed is on top; texts and
    /// the flashes parked off screen don't count.
    fn control_at(&self, d: Drawn, left: f32, top: f32, x: f32, y: f32) -> Option<String> {
        let dialog = self.control(d.layout_id())?;
        let (px, py) = (x - left, y - top);
        self.controls(dialog)
            .into_iter()
            .filter(|(c, r)| r[2] > r[0] && r[3] > r[1] && r[1] < self.screen[1] as i32 && !matches!(c.kind, Kind::Text { pictures: None, .. }))
            .find(|(_, r)| {
                let [l, t, r, b] = r.map(|v| v as f32);
                px >= l && px < r && py >= t && py < b
            })
            .map(|(c, _)| self.name_of(c))
    }

    /// Draws a picture `size` layout pixels big from `specs`, loading the
    /// pictures and fonts it needs.
    fn draw(&mut self, origin: [i32; 2], size: [i32; 2], specs: &[Spec], scale: f32) -> gui_draw::Canvas {
        for s in specs {
            match s {
                Spec::Pic { file, .. } | Spec::Stretch { file, .. } | Spec::Lower { file, .. } | Spec::Map { arrow: Some((file, ..)), .. } => self.load_file(file),
                Spec::Bar { file, black, .. } => {
                    self.load_file(file);
                    self.load_file(black);
                }
                Spec::Text { font, .. } => self.load_font(font),
                Spec::Map { .. } | Spec::Mark { .. } | Spec::Dim { .. } => {}
            }
        }
        let mut pieces = Vec::new();
        for s in specs {
            match s {
                Spec::Pic { rect, file, frame, stretch, see_through } => {
                    let Some(Some(frames)) = self.files.get(&file.to_ascii_lowercase()) else { continue };
                    let Some(mut pic) = frames.get(*frame % frames.len().max(1)).and_then(Pic::of) else { continue };
                    pic.see_through = see_through.unwrap_or(pic.see_through);
                    pieces.push(Piece::Picture { rect: *rect, pic, stretch: *stretch });
                }
                Spec::Bar { rect, file, black, shown } => {
                    let first = |f: &str| self.files.get(&f.to_ascii_lowercase()).and_then(|f| f.as_ref()).and_then(|f| f.first()).and_then(Pic::of);
                    let (Some(pic), Some(black)) = (first(file), first(black)) else { continue };
                    pieces.push(Piece::Bar { rect: *rect, pic, black, shown: *shown });
                }
                Spec::Stretch { rect, file, frame } => {
                    let Some(Some(frames)) = self.files.get(&file.to_ascii_lowercase()) else { continue };
                    let Some(pic) = frames.get(*frame % frames.len().max(1)).and_then(Pic::of) else { continue };
                    pieces.push(Piece::Picture { rect: *rect, pic, stretch: true });
                }
                Spec::Lower { rect, file, frame, rows } => {
                    let Some(Some(frames)) = self.files.get(&file.to_ascii_lowercase()) else { continue };
                    let Some(pic) = frames.get(*frame % frames.len().max(1)).and_then(Pic::of) else { continue };
                    pieces.push(Piece::Lower { rect: *rect, pic, rows: *rows });
                }
                Spec::Text { rect, font, justification, text } => {
                    let Some(Some(f)) = self.fonts.get(&font.to_ascii_lowercase()) else { continue };
                    pieces.push(Piece::Text { rect: *rect, font: f, justification: *justification, text: text.clone() });
                }
                Spec::Mark { rect: [l, t, r, b], rgb } => {
                    let (l, t, r, b, w) = (*l, *t, *r, *b, MARK_WIDTH);
                    for rect in [[l, t, r, t + w], [l, b - w, r, b], [l, t, l + w, b], [r - w, t, r, b]] {
                        pieces.push(Piece::Fill { rect, rgb: *rgb });
                    }
                }
                Spec::Dim { rect } => pieces.push(Piece::Dim { rect: *rect, percent: DIM_PERCENT }),
                Spec::Map { rect, view, arrow, own, .. } => {
                    let Some(m) = &self.map else { continue };
                    let pixels = if *own { &m.own } else { &m.pixels };
                    let arrow = arrow.as_ref().and_then(|(file, frame, at)| {
                        let frames = self.files.get(&file.to_ascii_lowercase())?.as_ref()?;
                        frames.get(*frame % frames.len().max(1)).and_then(Pic::of).map(|p| (p, *at))
                    });
                    pieces.push(Piece::Map { rect: *rect, pixels, view: *view, arrow, content_scale: 1.0 });
                }
            }
        }
        gui_draw::draw(origin, size, scale, &pieces, &self.palette)
    }

    /// M5 5g-3 (`potions.md` rule 35): the status icons, each at its
    /// layout place standing on the picture's bottom. A potion: the lower
    /// part (the time left) from its picture's frame 1, the part used
    /// from frame 0 (each potion `.pba` has two frames: 0 is a black
    /// square with the gold outline, 1 the picture; the user saw a black
    /// background and a gold outline where it is used). The spinning mask
    /// shrunk to its own place (57 x 57 into 48 x 48; Q143 c: each icon is
    /// clipped to its place and the user saw no cut edges), at 10 frames a
    /// second.
    fn status_specs(&self) -> Option<([i32; 2], Vec<Spec>)> {
        let [w, h] = STATUS_SIZE;
        let mut out = Vec::new();
        for (k, shown) in self.status.iter().enumerate() {
            let Some(shown) = shown else { continue };
            let Some(c) = self.authored_control(&format!("IDCTL_TIMER_{}", k + 1)) else { continue };
            let [l, t, r, b] = c.rect;
            let tall = b - t;
            match shown {
                StatusShown::Mask => {
                    let Some(file) = self.mask_file() else { continue };
                    let frame = picture_tick(self.panels.now_ms);
                    out.push(Spec::Stretch { rect: [l, h - tall, r, h], file, frame });
                }
                StatusShown::Potion { file: Some(file), percent, .. } => {
                    let rect = [l, h - tall, r, h];
                    let rows = (tall as i64 * percent / 100).clamp(0, tall as i64) as u32;
                    out.push(Spec::Lower { rect, file: file.clone(), frame: 1, rows });
                    out.push(Spec::Pic { rect, file: file.clone(), frame: 0, stretch: true, see_through: None });
                }
                StatusShown::Potion { file: None, .. } => {}
                // M6 6a-1: drawn whole at its place; a picture of several
                // frames animates at 10 a second like the mask (potions.md
                // rule 35, last point: no duration).
                StatusShown::Hook { file: Some(file), .. } => {
                    let frame = picture_tick(self.panels.now_ms);
                    out.push(Spec::Pic { rect: [l, h - tall, r, h], file: file.clone(), frame, stretch: true, see_through: None });
                }
                StatusShown::Hook { file: None, .. } => {}
            }
        }
        Some(([w, h], out))
    }

    /// The spinning mask's file (`IDCTL_TIMER_7`).
    fn mask_file(&self) -> Option<String> {
        match &self.control("IDCTL_TIMER_7")?.kind {
            Kind::Text { pictures: Some(p), .. } => self.tags.string(p.bitmap).map(str::to_string),
            _ => None,
        }
    }

    /// How many frames a `.pba` has (0 if not loaded).
    fn frames(&mut self, file: &str) -> usize {
        self.load_file(file);
        self.frame_count(file)
    }

    fn frame_count(&self, file: &str) -> usize {
        self.files.get(&file.to_ascii_lowercase()).and_then(|f| f.as_ref()).map_or(0, Vec::len)
    }

    /// The level-up flame's picture file (`flame14.pba`, from the layout).
    fn flame_file(&self) -> Option<String> {
        self.control(LEVEL_FLAME).and_then(|c| match &c.kind {
            Kind::Text { pictures: Some(p), .. } => self.tags.string(p.bitmap).map(str::to_string),
            _ => None,
        })
    }

    /// `magic-map.md` rule 30 (M6 6d-3): the map key or a left click on
    /// the mini-map toggles the window, only if the map is active; nothing
    /// else is checked (not handsOff, not a conversation).
    /// The key that shows and hides the bars was pressed this frame.
    pub fn bar_key_pressed(&self, keys: &ButtonInput<KeyCode>) -> bool {
        self.space_key.is_some_and(|k| keys.just_pressed(k))
    }

    pub fn holds_item(&self) -> bool { self.hand.is_some() }

    fn healing_carried(&self) -> [bool; kq8_core::healing::SLOTS] {
        std::array::from_fn(|k| self.inv.slots[k].as_ref().is_some_and(|(_, count, _)| *count > 0))
    }

    /// For the button hints: the middle of the top edge of the healing slot
    /// used next, in the window (`frame`: the game's screen there), while
    /// the slots show.
    pub fn healing_slot_top(&self, frame: [f32; 4]) -> Option<[f32; 2]> {
        let name = format!("IDCTL_HEALTHBAR_{}", self.healing_mark? + 1);
        let dialog = self.control(Panel::Slots.layout_id()).filter(|_| self.panels.visible(Panel::Slots))?;
        let [l, t, r, _] = self.controls(dialog).into_iter().find(|(c, _)| self.name_of(c) == name)?.1.map(|v| v as f32);
        let screen = self.screen.map(|v| v as f32);
        let (x, y) = kq8_core::panels::place(Panel::Slots, dialog.rect.map(|v| v as f32), screen, self.panels.away(Panel::Slots));
        let scale = frame[2] / screen[0];
        Some([frame[0] + (x + (l + r) / 2.0) * scale, frame[1] + (y + t) * scale])
    }

    /// M8 button hints rules 5 and 6. `play`: the Modern style, outside
    /// conversations; `pointing`: the mouse can click the slots.
    fn show_slots(&mut self, play: bool, pointing: bool) {
        let carried = self.healing_carried().contains(&true);
        self.panels.keep_slots(play && carried && !self.panels.hands_off_active());
        if pointing || self.look.is_some() { self.panels.focus_slots(); }
        let dim = self.healing_mark.is_some() && !self.panels.slots_in_focus();
        if dim != self.slots_dim {
            self.slots_dim = dim;
            self.note(format!("eight slots: {}", if dim { "only the selected one bright" } else { "all bright" }));
        }
    }

    /// M8 modern controls rule 3: cycling selects and uses nothing; using
    /// goes the way of the slot's own number key.
    fn healing_input(&mut self, pressed: impl Fn(Action) -> bool, modern: bool, slot: &mut usize, actions: &mut Vec<BarAction>) {
        use kq8_core::healing::{cycle, selected};
        let carried = self.healing_carried();
        if modern && !self.hands_off && self.popup.is_none() {
            for (action, next) in [(Action::PreviousHealing, false), (Action::NextHealing, true)] {
                if !pressed(action) { continue; }
                self.panels.focus_slots();
                if let Some(to) = cycle(*slot, carried, next) { *slot = to; }
                self.note(format!("{}: selected {}", action.name(), slot_label(selected(*slot, carried))));
            }
            if pressed(Action::UseHealing) {
                let now = selected(*slot, carried);
                self.note(format!("{}: {}", Action::UseHealing.name(), slot_label(now)));
                if let Some(k) = now {
                    actions.push(BarAction::Key { slot: k, how: format!("{} (slot {})", Action::UseHealing.name(), k + 1) });
                }
            }
        }
        // An emptied slot hands over for good: finding more of it later
        // does not take the selection back.
        let now = selected(*slot, carried);
        if let Some(k) = now { *slot = k; }
        let mark = now.filter(|_| modern);
        if mark != self.healing_mark {
            self.note(format!("healing selection: {} -> {}", slot_label(self.healing_mark), slot_label(mark)));
            self.healing_mark = mark;
        }
    }

    /// The item the outline shows: the choice, while it is still waiting or
    /// in use.
    fn pick_mark(&self) -> Option<&str> {
        // The open inventory shows which item is in use.
        if self.look.is_some() { return self.hand.as_deref(); }
        let pick = self.pick.as_ref()?;
        pick.item.as_deref().filter(|item| pick.pending || self.hand.as_deref() == Some(*item))
    }

    fn end_pick(&mut self) {
        if self.pick.take().is_some() { self.strip_moved = true; }
    }

    /// The item in hand keeps its picture in the strip meanwhile.
    fn shows_held(&self) -> bool { self.pick.is_some() || self.look.is_some() }

    pub fn inventory_open(&self) -> bool { self.look.is_some() }

    /// The slots of both bars with something in them, and their places on
    /// the screen.
    fn filled_slots(&self) -> Vec<(String, [f32; 4])> {
        let mut out = Vec::new();
        for p in [Panel::Top, Panel::BottomLeft, Panel::Slots, Panel::BottomRight] {
            let Some(dialog) = self.control(p.layout_id()) else { continue };
            let [x, y, ..] = dialog.rect;
            for (c, [l, t, r, b]) in self.controls(dialog) {
                let name = self.name_of(c);
                let slot = matches!(c.kind, Kind::Bitmap(_)) && (name == "IDCTL_INVBAR_MASK" || inventory_picture_control(&name));
                if slot && self.item_at(&name, false).is_some() {
                    out.push((name, [l + x, t + y, r + x, b + y].map(|v| v as f32)));
                }
            }
        }
        out
    }

    /// M8 gamepad rule 9. `held`: the item in use.
    fn look_input(&mut self, input: Option<kq8_core::gamepad::Inventory>, held: Option<String>, actions: &mut Vec<BarAction>) {
        use kq8_core::gamepad::{next_slot, Inventory};
        if self.look.is_some() && (self.hands_off || !self.panels.bottom_shown() || self.panels.shown(Panel::Map)) {
            self.end_look("something else took the screen");
        }
        if input == Some(Inventory::Open) && self.look.is_none() && !self.hands_off && self.popup.is_none() {
            // As a click on it in the bar.
            if let Some(item) = held {
                self.note(format!("gamepad: B cancels {item}"));
                actions.push(BarAction::Item { item, left: true, how: "gamepad: cancel".into() });
                return;
            }
            self.end_pick();
            let bottom_was_away = !self.panels.bottom_shown();
            if bottom_was_away { self.panels.set(kq8_core::panels::Group::Bottom, true, "gamepad: inventory opened"); }
            self.look = Some(BarLook { control: self.looked_at.clone(), bottom_was_away });
            let slots = self.filled_slots();
            self.note(format!("gamepad: inventory opened: {slots:?}"));
        }
        if self.look.is_none() { return; }
        self.panels.hold_top(true, "gamepad: inventory opened");
        let slots = self.filled_slots();
        // What was in the outlined slot may be gone.
        let mut at = slots.iter().position(|(name, _)| self.look.as_ref().is_some_and(|look| look.control == *name))
            .or_else(|| slots.iter().position(|(name, _)| name == "IDCTL_INVBAR_QUEST1")).unwrap_or(0);
        match input {
            Some(Inventory::Step(way)) => {
                // The strip shows seven of the key items: at its ends it moves.
                let here = slots.get(at).map_or("", |(name, _)| name.as_str());
                let more = self.inv.quest.len().saturating_sub(7);
                if here == "IDCTL_INVBAR_QUEST7" && way[0] > 0 && self.quest_first < more {
                    self.quest_first += 1;
                } else if here == "IDCTL_INVBAR_QUEST1" && way[0] < 0 && self.quest_first > 0 {
                    self.quest_first -= 1;
                } else {
                    let places: Vec<_> = slots.iter().map(|(_, place)| *place).collect();
                    at = next_slot(&places, at, way).unwrap_or(at);
                }
            }
            Some(Inventory::Close) => return self.end_look("B"),
            _ => {}
        }
        let Some((control, _)) = slots.get(at).cloned() else { return };
        let item = self.item_at(&control, false);
        if matches!(input, Some(Inventory::Step(_))) { self.note(format!("gamepad: outline on {control}: {item:?}")); }
        match (input, item) {
            // The mask is the menu's button, as for the mouse.
            (Some(Inventory::Use), _) if control == "IDCTL_INVBAR_MASK" => actions.push(BarAction::Mask),
            (Some(Inventory::Use), Some(item)) => actions.push(BarAction::Item { item, left: true, how: format!("gamepad: use {control}") }),
            (Some(Inventory::Describe), Some(item)) => actions.push(BarAction::Item { item, left: false, how: format!("gamepad: describe {control}") }),
            _ => {}
        }
        self.looked_at = control.clone();
        if let Some(look) = &mut self.look { look.control = control; }
    }

    fn end_look(&mut self, why: &str) {
        let Some(look) = self.look.take() else { return };
        self.strip_moved = true;
        self.note(format!("gamepad: inventory closed ({why})"));
        self.panels.hold_top(false, "gamepad: inventory closed");
        if look.bottom_was_away && self.panels.bottom_shown() {
            self.panels.set(kq8_core::panels::Group::Bottom, false, "gamepad: inventory closed; it was away before");
        }
    }

    /// M8 modern controls rule 4: each step moves the choice, brings the top
    /// bar down and starts the wait again; nothing is taken yet.
    fn quest_input(&mut self, named: &Actions, modern: bool, w: &kq8_core::active::WorldState, owner: kq8_core::connor_inventory::BarOwner, ms: f64) {
        use kq8_core::quest_items::{choices, cycle};
        if !modern || self.hands_off || self.popup.is_some() { return self.end_pick(); }
        if let Some(pick) = self.pick.as_mut() { pick.wait_ms -= ms; }
        for (action, next) in [(Action::PreviousQuest, false), (Action::NextQuest, true)] {
            let steps = named.times(action);
            if steps == 0 { continue; }
            let choices = choices(w, owner);
            let mut item = match &self.pick {
                Some(p) if p.pending => p.item.clone(),
                _ => w.hand.clone(),
            };
            for _ in 0..steps { item = cycle(&choices, item.as_deref(), next); }
            // The strip shows seven: bring the chosen one into view.
            if let Some(k) = self.inv.quest.iter().position(|(n, _)| Some(n) == item.as_ref()) {
                self.quest_first = self.quest_first.clamp(k.saturating_sub(6), k);
            }
            self.panels.pop_top(action.name());
            self.note(format!("{} x{steps}: chosen {item:?} of {choices:?}", action.name()));
            self.pick = Some(QuestPick { item, wait_ms: PICK_MS, pending: true });
        }
        if named.just_pressed(Action::PutBack) {
            self.note(format!("{}: {:?}", Action::PutBack.name(), w.hand));
            self.pick = Some(QuestPick { item: None, wait_ms: 0.0, pending: true });
        }
    }

    /// The choice becomes the item in use, once its wait is over or
    /// `at_once` (a click in the world).
    pub(crate) fn use_pick(&mut self, w: &mut kq8_core::active::WorldState, owner: kq8_core::connor_inventory::BarOwner, at_once: bool, how: &str) {
        let Some(pick) = self.pick.as_mut().filter(|p| p.pending && (at_once || p.wait_ms <= 0.0)) else { return };
        pick.pending = false;
        let item = pick.item.clone();
        let done = kq8_core::quest_items::take(w, item.as_deref(), self.hands_off, owner, how);
        self.note(format!("update {}: the choice {item:?} ({how}): in use {:?}{}", w.updates, w.hand, if done { "" } else { "; refused" }));
    }

    fn toggle_map(&mut self, how: &str) {
        if self.map.as_ref().is_some_and(|m| m.active) {
            self.panels.toggle_map(&format!("{how} (magic-map.md rule 30)"));
        } else {
            let line = format!("{how}: the map is not active (or this world has none); nothing (magic-map.md rule 30)");
            self.note(line);
        }
    }

    /// The shown rectangle of a drawn picture on the screen, pixels.
    fn rect(&self, d: Drawn) -> Option<[f32; 4]> {
        self.control(d.layout_id()).map(|c| c.rect.map(|v| v as f32))
    }

    /// Map follow uses the same converted, sliding parent origin as drawing,
    /// then the map-area control's local rectangle (magic-map.md25–25a).
    fn map_area_rect(&self) -> Option<[f64; 4]> {
        let dialog = self.control(Panel::Map.layout_id())?;
        let rect = self.controls(dialog).into_iter()
            .find(|(control, _)| self.name_of(control) == MAP_AREA)?.1;
        let (left, top) = kq8_core::panels::place(Panel::Map,
            dialog.rect.map(|v| v as f32), self.screen.map(|v| v as f32), self.panels.away(Panel::Map));
        Some([f64::from(left) + f64::from(rect[0]), f64::from(top) + f64::from(rect[1]),
            f64::from(left) + f64::from(rect[2]), f64::from(top) + f64::from(rect[3])])
    }

    fn map_arrow_size(&mut self) -> Option<[u32; 2]> {
        let map = self.map.as_ref()?;
        let (file,frame) = (map.arrow_file.clone(),map.frame);
        self.load_file(&file);
        let frames = self.files.get(&file.to_ascii_lowercase())?.as_ref()?;
        let pic = frames.get(frame % frames.len().max(1)).and_then(Pic::of)?;
        Some([pic.width,pic.height])
    }
}

/// Supplied surface-pixel mouse motion is not divided by GUI or map zoom.
fn map_drag_motion(view: &mut kq8_core::magic_map::View, left: bool, previous: [f32; 2], current: [f32; 2]) -> bool {
    let [dx, dy] = [f64::from(current[0] - previous[0]), f64::from(current[1] - previous[1])];
    if dx == 0.0 && dy == 0.0 { return false; }
    if left { view.pan(dx, dy); } else { view.zoom(dx); }
    true
}

fn slot_label(slot: Option<usize>) -> String {
    slot.map_or("none".into(), |k| format!("slot {} ({})", k + 1, kq8_core::connor_inventory::SLOT_TYPES[k]))
}

/// What Connor carries, for the bars (4c-3).
fn inventory_view(gui: &Gui, items: &kq8_core::item::Items) -> InvView {
    let mut v = InvView::default();
    let mut carried: Vec<&kq8_core::item::ItemObject> = items.objects.iter().filter(|o| o.carried_by("Connor")).collect();
    carried.sort_by_key(|o| o.added);
    for o in carried {
        let Some(t) = items.kind(&o.kind) else { continue };
        let file = gui.file_of(&t.picture);
        v.counts.insert(o.name.clone(), (o.quantity, t.category.clone()));
        match t.category.as_str() {
            "QuestItem" => v.quest.push((o.name.clone(), file)),
            "MaskPiece" => v.mask = Some((o.name.clone(), file)),
            "Money" => v.gold = Some((o.name.clone(), o.quantity, file)),
            "Rope" => v.rope = Some(o.name.clone()),
            "Rock" => v.rocks = Some((o.name.clone(), o.quantity, file)),
            kq8_core::magic_map::MAP_CATEGORY => v.map_item = Some(o.name.clone()),
            "HealthItem" => {
                if let Some(k) = kq8_core::connor_inventory::SLOT_TYPES.iter().position(|s| s.eq_ignore_ascii_case(&o.kind)) {
                    v.slots[k] = Some((o.name.clone(), o.quantity, file));
                }
            }
            _ => {}
        }
    }
    v
}

/// One drawn picture's node.
#[derive(Component)]
pub struct GuiPicture(usize);

/// Spawns one hidden node per drawn picture.
pub fn setup_gui(mut commands: Commands, gui: Option<Res<Gui>>, mut images: ResMut<Assets<Image>>) {
    if gui.is_none() {
        return;
    }
    for k in 0..DRAWN.len() {
        let image = images.add(Image::new_fill(Extent3d { width: 1, height: 1, depth_or_array_layers: 1 }, TextureDimension::D2, &[0, 0, 0, 0], TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default()));
        commands.spawn((
            Node { position_type: PositionType::Absolute, left: Val::Percent(0.0), top: Val::Percent(100.0), width: Val::Percent(0.0), height: Val::Percent(0.0), ..default() },
            // 4c-10: the picture fills its box exactly (Bevy's default
            // keeps its proportions and centres it, which left the world
            // showing at the meters' ends, the user's check).
            ImageNode { image_mode: bevy::ui::widget::NodeImageMode::Stretch, ..ImageNode::new(image) },
            Visibility::Hidden,
            GuiPicture(k),
        ));
    }
}

/// The last experience percent the meters showed (`interface.md` rule
/// 26a): 0 when the program starts, never reset, not even by a world
/// change.
static LAST_EXPERIENCE_PERCENT: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);

/// One game update (15 per second), after the scripts and Connor: the
/// stats events, handsOff, the script commands, `--key`, and what the
/// slots show.
/// Rock's selection restriction belongs to the live puzzle controller,
/// not the world's name or a general movement lock (inventory.md rule 9).
pub(crate) fn inventory_bar_owner(connor: Option<&ConnorSim>) -> kq8_core::connor_inventory::BarOwner {
    use kq8_core::connor_inventory::BarOwner;
    let Some(connor) = connor else { return BarOwner::Ordinary };
    if connor.tile.is_some() { return BarOwner::Tile; }
    if let Some(tile) = &connor.secondary_tile {
        return match tile.kind {
            kq8_core::secondary_tiles::Kind::Swamp => BarOwner::Tile2,
            kq8_core::secondary_tiles::Kind::Barren => BarOwner::Tile3,
        };
    }
    if connor.scales.is_some() { BarOwner::Scales } else { BarOwner::Ordinary }
}

#[allow(clippy::too_many_arguments)]
pub fn gui_step(
    gui: Option<ResMut<Gui>>,
    sim: Option<ResMut<DoorSim>>,
    connor: Option<Res<ConnorSim>>,
    route: Option<Res<crate::connor_view::route::Replay>>,
    aim: Option<Res<crate::door_view::AimAt>>,
    mut key_at: ResMut<KeyAt>,
    mut actions: ResMut<BarActions>,
    mut speech: ResMut<crate::talk_view::Speech>,
    shared: Res<Shared>,
    keys: Res<crate::keyboard_input::GameKeys>,
    mut menu: ResMut<crate::startup_menu::MenuRequest>,
    mut healing: Option<ResMut<HealingSlot>>,
) {
    let (Some(mut gui), Some(mut sim)) = (gui, sim) else { return };
    let gui = &mut *gui;
    let updates = sim.active.world.updates;
    // Test keys (`--key NAME,N`); `popup:` ones are the popup step's
    // (M6 6e-6).
    let route_ready = route.is_some_and(|route| route.finished())
        && aim.is_some_and(|aim| aim.landmark.is_none())
        && connor.as_ref().is_some_and(|connor| !connor.hands_off)
        && sim.active.world.conversation.is_none()
        && gui.popup.is_none();
    let (due, later): (Vec<_>, Vec<_>) = std::mem::take(&mut key_at.0)
        .into_iter()
        .partition(|(name, n)| {
            updates >= *n
                && name != "f1"
                && !name.starts_with("popup:")
                && !name.starts_with("physical:")
                && !name.starts_with("physical-hold:")
                && !name.starts_with("pad")
                && (!name.to_ascii_lowercase().starts_with("menu-ready:") || route_ready)
        });
    key_at.0 = later;
    for (name, _) in due {
        let how = format!("test --key {name} before update {updates}");
        match name.to_ascii_lowercase().as_str() {
            "menu" => menu.0 = true,
            k if k.starts_with("menu:") || k.starts_with("menu-ready:") => {
                let (_, inputs) = name.split_once(':').unwrap();
                match crate::startup_menu::parse_keys(&inputs.replace(':', ",")) {
                    Ok(inputs) => { menu.0 = true; menu.1 = inputs; }
                    Err(e) => gui.note(e),
                }
            }
            "space" => gui.panels.toggle_bottom(&how),
            "tab" => gui.toggle_map(&how),
            // M6 6d-4 test keys: a pan or zoom drag of so many layout
            // pixels on the map, through the same rules as the mouse.
            k if k.starts_with("mappan:") || k.starts_with("mapzoom:") => {
                let n: Vec<f64> = k.split(':').skip(1).filter_map(|v| v.parse().ok()).collect();
                let w = &mut sim.active.world;
                let line = match (w.map.as_mut(), k.starts_with("mappan:"), n.as_slice()) {
                    (Some(m), true, [dx, dy]) => {
                        m.view.pan(*dx, *dy);
                        Some(m.view)
                    }
                    (Some(m), false, [dx]) => {
                        m.view.zoom(*dx);
                        Some(m.view)
                    }
                    _ => None,
                }
                .map(|v| {
                    w.map_view = v;
                    format!("update {updates}: {how}: view ({:.2}, {:.2})-({:.2}, {:.2}), shown {:.1} x {:.1} layout px (magic-map.md rules 22-24)", v.left, v.top, v.right, v.bottom, v.width(), v.height())
                })
                .unwrap_or_else(|| format!("update {updates}: {how}: no map, or not mappan:DX:DY / mapzoom:DX; nothing"));
                w.map_log.push(line);
            }
            "f4" => crate::door_view::flip_ai(&mut sim, &how),
            "f3" => crate::door_view::flip_god(&mut sim, &how),
            // ranged-weapons.md rule 1 (M5 5f-3): Delete (Draw), Alt (Away).
            "delete" => sim.active.world.ask_weapon(kq8_core::weapons::Ask::Draw, &format!("update {updates}: {how} (Draw)")),
            "alt" => sim.active.world.ask_weapon(kq8_core::weapons::Ask::Away, &format!("update {updates}: {how} (Away)")),
            k if k.len() == 1 && ("1"..="8").contains(&k) => actions.0.push(BarAction::Key { slot: k.parse::<usize>().unwrap_or(1) - 1, how }),
            // A click on a control of the bars: left:NAME / right:NAME.
            k if k.starts_with("left:") || k.starts_with("right:") => {
                let (button, control) = name.split_once(':').unwrap_or_default();
                let control = control.to_ascii_uppercase();
                let left = button.eq_ignore_ascii_case("left");
                if let Some(result) = mask_control_result(&control, left, gui.hands_off) {
                    apply_bar_result(&mut menu, result);
                    continue;
                }
                match (control.as_str(), gui.item_at(&control, left)) {
                    ("IDCTL_INVBAR_QUESTL", _) if left => actions.0.push(BarAction::Scroll { by: -1, how }),
                    ("IDCTL_INVBAR_QUESTR", _) if left => actions.0.push(BarAction::Scroll { by: 1, how }),
                    (MINIMAP, _) if left => gui.toggle_map(&how),
                    // magic-map.md rule 32 (M6 6d-6): the page arrows.
                    ("IDCTL_MAPWIN_LEFT", _) if left => sim.active.world.map_page(-1, &format!("update {updates}: {how}")),
                    ("IDCTL_MAPWIN_RIGHT", _) if left => sim.active.world.map_page(1, &format!("update {updates}: {how}")),
                    // Rules 38, 39 (M6 6d-7): the "Go" button.
                    (MAP_GO, _) if left => sim.active.map_go(&format!("update {updates}: {how}")),
                    (_, Some(item)) => actions.0.push(BarAction::Item { item, left, how }),
                    (_, None) if left && inventory_picture_control(&control) => actions.0.push(BarAction::Empty { how }),
                    _ => {
                        let line = format!("update {updates}: {how}: nothing there; nothing (inventory.md rule 10)");
                        gui.note(line);
                    }
                }
            }
            other => {
                let line = format!("update {updates}: test --key {other}: not a panel key; nothing");
                gui.note(line);
            }
        }
    }
    // inventory.md rules 6, 9-11, interface.md rule 40: the bars' clicks
    // and keys since the last update.
    let owner = inventory_bar_owner(connor.as_deref());
    for action in std::mem::take(&mut actions.0) {
        let w = &mut sim.active.world;
        // M8 modern controls: a number key or a click selects its slot too.
        let chosen = match &action {
            BarAction::Key { slot, .. } => gui.healing_carried()[*slot].then_some(*slot),
            BarAction::Item { item, left: true, .. } => gui.inv.slots.iter().position(|s| s.as_ref().is_some_and(|(n, ..)| n == item)),
            _ => None,
        };
        if let (Some(k), Some(healing)) = (chosen, healing.as_mut()) { healing.0 = k; }
        // Using the bar itself replaces a choice made with the wheel.
        if matches!(action, BarAction::Key { .. } | BarAction::Empty { .. } | BarAction::Item { left: true, .. }) { gui.end_pick(); }
        match action {
            BarAction::Scroll { by, how } => {
                // Rule 6: +-1, then kept between 0 and count - 7; the held
                // item still counts (rule 7).
                let count = gui.inv.quest.len();
                let before = gui.quest_first;
                gui.quest_first = (before as i64 + by as i64).clamp(0, count.saturating_sub(7) as i64) as usize;
                let line = format!("update {updates}: quest strip arrow {by:+} ({how}): first shown {before} -> {} of {count} (inventory.md rule 6)", gui.quest_first);
                gui.note(line);
            }
            BarAction::Key { slot, how } => match kq8_core::connor_inventory::slot_item(w, slot) {
                Some(name) => {
                    let result = kq8_core::connor_inventory::bar_click_with_owner(w, &name, true, gui.hands_off, owner, &how);
                    apply_bar_result(&mut menu, result);
                }
                _ => {
                    let result = kq8_core::connor_inventory::empty_bar_click(w, gui.hands_off, &how);
                    apply_bar_result(&mut menu, result);
                    let line = format!("update {updates}: {how}: slot {} is empty; ordinary empty-cell selection (interface.md rule 40, inventory.md rule 9)", slot + 1);
                    gui.note(line);
                }
            },
            BarAction::Item { item, left, how } => {
                let result = kq8_core::connor_inventory::bar_click_with_owner(w, &item, left, gui.hands_off, owner, &how);
                // An item taken is wanted in the world.
                use kq8_core::connor_inventory::BarResult;
                if matches!(result, BarResult::Hold | BarResult::PutBack) { gui.end_look("an item taken or put back"); }
                apply_bar_result(&mut menu, result);
            }
            BarAction::Mask => {
                let result = mask_control_result("IDCTL_INVBAR_MASK", true, gui.hands_off);
                apply_bar_result(&mut menu, result.unwrap_or(kq8_core::connor_inventory::BarResult::Nothing));
            }
            BarAction::Empty { how } => {
                let result = kq8_core::connor_inventory::empty_bar_click(w, gui.hands_off, &how);
                apply_bar_result(&mut menu, result);
            }
        }
    }
    gui.use_pick(&mut sim.active.world, owner, false, "chosen with the wheel or put back");
    // talking.md rule 20: a description is a plain voice; a new one stops
    // the last one.
    for v in std::mem::take(&mut sim.active.world.item_voices) {
        if let Some(id) = gui.description.take() {
            speech.voices.push(crate::talk_view::VoiceOrder::Stop { line: id });
        }
        if let Some(path) = v.path {
            static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1 << 62);
            let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            gui.description = Some(id);
            speech.voices.push(crate::talk_view::VoiceOrder::Start { line: id, path, at: None, why: v.why, offset: 0.0 });
        }
    }
    // Rule 15: handsOff going on or off.
    let hands_off = connor.as_ref().is_some_and(|c| c.hands_off);
    gui.hands_off = hands_off;
    // Before the panels note what was shown.
    if hands_off { gui.end_look("handsOff"); }
    // azriel-hammer.md rule 3 (M6 6b-3): the hammer throw's handsOff
    // leaves the panels as they are (STAND-IN, Q148 e); clicks on them are
    // still ignored (`gui.hands_off`).
    gui.panels.hands_off(connor.as_ref().is_some_and(|c| c.hands_off && c.throw.is_none()));
    // M5 5g-3 (potions.md rule 35): the spinning mask takes a status icon
    // place like a potion (STAND-IN, Q143: first free).
    {
        use kq8_core::potions::{free_place, take_place, StatusIcon};
        let places = &mut sim.active.world.status_icons;
        let has = places.contains(&Some(StatusIcon::Mask));
        let change = match (gui.panels.mask_icon, has) {
            (true, false) => take_place(places, StatusIcon::Mask).map(|k| format!("the spinning mask takes IDCTL_TIMER_{}", k + 1)),
            (false, true) => free_place(places, &StatusIcon::Mask).map(|k| format!("the spinning mask leaves IDCTL_TIMER_{}", k + 1)),
            _ => None,
        };
        if let Some(line) = change {
            gui.note(format!("update {updates}: {line} (potions.md rule 35; first free: stand-in, Q143)"));
        }
    }
    let status: [Option<StatusShown>; kq8_core::potions::ICON_PLACES] = sim.active.world.status_icons.clone().map(|p| {
        p.map(|icon| match icon {
            kq8_core::potions::StatusIcon::Mask => StatusShown::Mask,
            kq8_core::potions::StatusIcon::Hook(hook) => {
                let file = sim.active.world.items.kind(hook.item_type()).and_then(|t| t.extra.clone()).and_then(|tag| gui.file_of(&tag));
                StatusShown::Hook { name: hook.name(), file }
            }
            kq8_core::potions::StatusIcon::Potion(item) => {
                let w = &sim.active.world;
                let running = w.potions.iter().find(|r| r.item == item);
                let file = running.and_then(|r| w.items.kind(&r.kind)).and_then(|t| t.extra.clone()).and_then(|tag| gui.file_of(&tag));
                StatusShown::Potion { item, file, percent: running.map_or(0, |r| r.percent()) }
            }
        })
    });
    if status != gui.status {
        for (k, (old, new)) in gui.status.clone().iter().zip(&status).enumerate() {
            if old != new {
                let what = match new {
                    None => "empty".to_string(),
                    Some(StatusShown::Mask) => "the spinning mask".to_string(),
                    Some(StatusShown::Hook { name, file }) => format!("the hook icon {name}, {} (ropeandhook.md rule 7)", file.as_deref().unwrap_or("no picture")),
                    Some(StatusShown::Potion { item, file, percent }) => format!("{item} {} at {percent} % (its lowest {} of 48 rows from frame 1, the rest frame 0)", file.as_deref().unwrap_or("no picture"), 48 * percent / 100),
                };
                gui.note(format!("update {updates}: IDCTL_TIMER_{}: {what} (potions.md rule 35)", k + 1));
            }
        }
        gui.status = status;
    }
    // Rule 15: the script commands.
    for order in std::mem::take(&mut sim.active.world.gui_orders) {
        match order {
            kq8_core::active::GuiOrder::Set { group, on, at } => {
                gui.panels.set(group, on, &at);
            }
            kq8_core::active::GuiOrder::Status { at } => {
                let line = format!("update {updates}: {at}: getGuiStatus: {}", gui.panels.status());
                gui.note(line);
            }
            // M4 4e-3: interface.md rule 16 (built in 4c-2).
            kq8_core::active::GuiOrder::Conversation { start, at } => {
                gui.note(format!("update {updates}: {at}"));
                if start { gui.end_look("a conversation"); }
                gui.panels.conversation(start);
            }
        }
    }
    // M6 6d-3: the magic map as the panels show it.
    if let Some(m) = &sim.active.world.map {
        let shown = gui.map.get_or_insert_with(MapShown::default);
        if shown.version != Some(m.version) {
            shown.pixels = m.shown_picture().to_vec();
            shown.own.clone_from(&m.picture);
            shown.version = Some(m.version);
        }
        shown.other = m.other.is_some();
        shown.go_lit = m.go_lit;
        let was_active = shown.active;
        shown.active = m.active;
        shown.view = m.view.as_array();
        shown.mini_view = m.mini_view.as_array();
        shown.pixel = m.last_pixel;
        shown.frame = m.frame;
        shown.arrow_file.clone_from(&m.keys.arrow_pba);
        let number = m.other.as_ref().map_or(m.keys.map_name, |o| o.keys.map_name);
        if shown.name_number != number || shown.name.is_empty() {
            shown.name_number = number;
            // Rule 8: 500.MSG noun 0 verb 0 case n; a line break gives two lines.
            let n = number.unwrap_or(0);
            let text = sim.active.world.talk.book.files.get(&500).and_then(|(_, f)| f.lines.iter().find(|l| l.tuple.noun == 0 && l.tuple.verb == 0 && l.tuple.seq == 1 && l.tuple.case as u32 == n)).map(|l| l.raw.clone());
            shown.name = text.as_deref().unwrap_or("").split('\n').map(|l| l.trim_end_matches('\r').to_string()).filter(|l| !l.is_empty()).take(2).collect();
            let line = format!("update {updates}: the map's name plate: 500.MSG 0 0 {n}: {:?} ({} line(s); magic-map.md rule 8)", shown.name, shown.name.len());
            gui.note(line);
        }
        if was_active != m.active {
            let line = format!("update {updates}: the map is {} (magic-map.md rule 2): the map key and the mini-map slot {}", if m.active { "active" } else { "not active" }, if m.active { "work" } else { "do nothing" });
            gui.note(line);
        }
    }
    // Rules 34-35: the slot pictures follow what Connor wears.
    let (worn, why) = kq8_core::inventory::slot_items(&sim.active.world.items, "Connor");
    let types = worn.clone().map(|name| name.and_then(|name| sim.active.world.items.get(&name).map(|o| o.kind.clone())));
    // 4c-4: the item in hand and the pointer (inventory.md rules 7, 9).
    let hand = kq8_core::connor_inventory::hand(&mut sim.active.world);
    // fighting.md rule 39 (manual): with a hand weapon ready the pointer
    // is the sword; Ctrl held gives the play pointer.
    let ctrl = keys.change_cursor_held();
    // ranged-weapons.md rules 11, 12 (M5 5f-3): by the mode at the list
    // switch: hand the sword, ranged the bow, none the play pointer; Ctrl
    // with a weapon ready: the play pointer.
    let mode = connor.as_ref().map_or(sim.active.world.weapon_mode, |c| c.set_mode);
    let pointer = hand.as_ref().and_then(|(_, kind)| sim.active.world.items.kind(kind).and_then(|t| t.cursor.clone())).unwrap_or_else(|| {
        match mode {
            _ if ctrl => PLAY_POINTER,
            kq8_core::weapons::WeaponMode::Hand => SWORD_POINTER,
            kq8_core::weapons::WeaponMode::Ranged => BOW_POINTER,
            kq8_core::weapons::WeaponMode::None | kq8_core::weapons::WeaponMode::Raw(_) => PLAY_POINTER,
        }
        .to_string()
    });
    let hand = hand.map(|(n, _)| n);
    if hand != gui.hand || pointer != gui.pointer {
        let line = format!("update {updates}: the item in hand {:?} -> {hand:?}; the pointer {pointer} (inventory.md rules 7, 9, 12)", gui.hand);
        gui.note(line);
        gui.hand = hand;
        gui.pointer = pointer;
    }
    gui.slot_items = worn;
    // A new quest item or mask piece pops the top bar (rule 13).
    // Picture assignment below owns blinking; a count alone does not.
    let inv = inventory_view(gui, &sim.active.world.items);
    if inv != gui.inv {
        let mut news = Vec::new();
        if !gui.first_inv {
            for (name, (_, category)) in &inv.counts {
                if !gui.inv.counts.contains_key(name) && (category == "QuestItem" || category == "MaskPiece") {
                    news.push(name.clone());
                }
            }
        }
        let line = format!(
            "update {updates}: the bars show: quest strip {:?} (first shown {}), mask {:?}, gold {:?}, slots {:?}, rope {:?}, rocks {:?}, map {:?}; blinking {:?}",
            inv.quest.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>(),
            gui.quest_first,
            inv.mask.as_ref().map(|(n, _)| n),
            inv.gold.as_ref().map(|(n, c, _)| (n, c)),
            inv.slots.iter().map(|s| s.as_ref().map(|(_, c, _)| *c).unwrap_or(0)).collect::<Vec<_>>(),
            inv.rope,
            inv.rocks.as_ref().map(|(n, c, _)| (n, c)),
            inv.map_item,
            gui.blinks.keys().collect::<Vec<_>>()
        );
        gui.note(line);
        gui.inv = inv;
        gui.first_inv = false;
        let count = gui.inv.quest.len();
        gui.quest_first = gui.quest_first.min(count.saturating_sub(7));
        if !news.is_empty() {
            gui.panels.pop_top(&format!("new in the inventory: {news:?} (rule 13)"));
        }
    }
    if types != gui.slot_types {
        let items = &sim.active.world.items;
        let files = types.clone().map(|t| t.and_then(|t| items.kind(&t).map(|k| k.picture.clone())).and_then(|tag| gui.file_of(&tag)));
        let line = format!(
            "update {updates}: slot pictures armour {:?} ({why}), hand {:?}, ranged {:?}: files {files:?} (interface.md rules 34-35)",
            types[0], types[1], types[2]
        );
        gui.note(line);
        gui.slot_types = types;
        gui.slot_files = files;
    }
    gui.bind_inventory_pictures(&sim.active.world.items);
    // Rule 24: after every stats event on Connor, all values are sent.
    let events = sim.active.world.connor_stats_events;
    let Some(stats) = sim.active.world.connor_stats else { return };
    if gui.stats_events == Some(events) {
        return;
    }
    let first = gui.stats_events.is_none();
    gui.stats_events = Some(events);
    let red = kq8_core::potions::red_numbers(&sim.active.world.potions);
    let old_level = gui.meters.level;
    let sent = gui.meters.send(&stats, sim.active.world.connor_death_entered, red);
    let width = |name: &str| {
        gui.control(name).map_or(0, |c| (c.rect[2] - c.rect[0]).max(0) as u32)
    };
    let (hw, ew) = (width("IDCTL_METERS_HEALTH"), width("IDCTL_METERS_EXP"));
    let exp = match sent.experience_percent {
        Some(p) => format!("{p} % (bar {} of {ew} px)", meters::bar_width(ew, p)),
        None => "not sent (unchanged, rule 22)".into(),
    };
    let line = format!(
        "update {updates}: {}: Connor {:?} level {}: sent armour {}, hand {}, ranged {}, health {} % (bar {} of {hw} px), experience {exp}, level {}; flashes {:?}; red armour {}, hand {}, ranged {} (interface.md rules 20-24, 32-33, potions.md rule 37)",
        if first { "the screen opens".to_string() } else { format!("stats event #{events}") },
        stats.stats.0,
        stats.level,
        sent.numbers[0],
        sent.numbers[1],
        sent.numbers[2],
        sent.health_percent,
        meters::bar_width(hw, sent.health_percent),
        sent.level,
        sent.flashes.iter().map(|s| s.name()).collect::<Vec<_>>(),
        sent.red[0],
        sent.red[1],
        sent.red[2]
    );
    gui.note(&line);
    shared.log.lock().unwrap().detail(format!("gui: {line}"));
    let now = gui.panels.now_ms;
    for s in &sent.flashes {
        let k = Slot::ALL.iter().position(|x| x == s).expect("listed");
        gui.flashes[k] = Some(now);
    }
    // interface.md rule 26a (Q159): the experience sound, when the percent
    // is set (also when the screen opens: Connor added to a world).
    if let Some(p) = sent.experience_percent {
        let last = LAST_EXPERIENCE_PERCENT.swap(p.clamp(0, 100), std::sync::atomic::Ordering::Relaxed);
        let plays = kq8_core::stats::experience_sound_plays(p, last);
        if plays {
            sim.active.world.sounds.push(kq8_core::sound::Start::plain_one_shot(kq8_core::stats::EXPERIENCE_SOUND, format!("experience {p} % (was {last} %)")));
        }
        let line = format!("update {updates}: experience {p} % set (last shown {last} %): {} (interface.md rule 26a)", if plays { "STATS.AUD plays" } else { "no sound" });
        gui.note(&line);
        shared.log.lock().unwrap().detail(format!("gui: {line}"));
    }
    // Rule 26 (Q149 b): the shown level changed (not when the screen opens:
    // not traced): the flame from its first frame and LEVEL.AUD.
    if !first && sent.level != old_level {
        gui.level_flame = Some(now);
        sim.active.world.sounds.push(kq8_core::sound::Start::plain_one_shot(kq8_core::stats::LEVEL_UP_SOUND, format!("the meters' level {old_level} -> {}", sent.level)));
        let frames = gui.flame_file().map_or(0, |f| gui.frames(&f));
        let line = format!(
            "update {updates}: level {old_level} -> {}: the level-up flame starts and LEVEL.AUD plays ({frames} frames, {GUI_FRAME_MS} ms each)",
            sent.level
        );
        gui.note(&line);
        shared.log.lock().unwrap().detail(format!("gui: {line}"));
    }
    if !first {
        gui.panels.meters_sent(&format!("stats event #{events}"));
    }
}

/// Number keys and their keypad equivalents for the eight original inventory slots.
pub(crate) const INVENTORY_DIGITS: [(KeyCode, KeyCode); 8] = [
    (KeyCode::Digit1, KeyCode::Numpad1),
    (KeyCode::Digit2, KeyCode::Numpad2),
    (KeyCode::Digit3, KeyCode::Numpad3),
    (KeyCode::Digit4, KeyCode::Numpad4),
    (KeyCode::Digit5, KeyCode::Numpad5),
    (KeyCode::Digit6, KeyCode::Numpad6),
    (KeyCode::Digit7, KeyCode::Numpad7),
    (KeyCode::Digit8, KeyCode::Numpad8),
];

/// Every frame: real time moves the panels; Space; each picture redrawn
/// when what it shows changed, and placed; the panels' sounds; the
/// caption's place; where clicks are not world clicks.
#[allow(clippy::too_many_arguments)]
pub fn gui_draw(
    gui: Option<ResMut<Gui>>,
    mut sim: Option<ResMut<DoorSim>>,
    time: Res<Time<Real>>,
    keys: Res<crate::keyboard_input::GameKeys>,
    buttons: Res<ButtonInput<MouseButton>>,
    window: Query<&Window, With<bevy::window::PrimaryWindow>>,
    mut actions: ResMut<BarActions>,
    mut nodes: Query<(&GuiPicture, &mut Node, &ImageNode, &mut Visibility)>,
    mut images: ResMut<Assets<Image>>,
    mut cover: ResMut<GuiCover>,
    mut caption: ResMut<CaptionPlace>,
    frame: Res<ScreenFrame>,
    mut status_at: Local<Option<[i32; 4]>>,
    (mut drag, change, mut seen, mut menu, modern): (ResMut<MapDrag>, Res<crate::world_build::WorldChange>, Local<u64>, ResMut<crate::startup_menu::MenuRequest>, Option<Res<crate::modern_camera::ModernCamera>>),
    (named, healing, connor): (Option<Res<Actions>>, Option<ResMut<HealingSlot>>, Option<Res<ConnorSim>>),
    pad: Option<Res<crate::gamepad_input::Pad>>,
) {
    // A new world's panels (M6 6e-2): the status icons are placed again.
    if crate::world_build::new_world(&change, &mut seen) {
        *status_at = None;
    }
    let Some(mut gui) = gui else { return };
    let gui = &mut *gui;
    if gui.space_key.is_some_and(|k| keys.just_pressed(k)) {
        gui.panels.toggle_bottom("Space key");
    }
    // magic-map.md rule 30 (M6 6d-3): the map key, also in handsOff.
    if gui.map_key.is_some_and(|k| keys.just_pressed(k)) {
        gui.toggle_map("the map key");
    }
    // 4c-11: F6, the corner panels on or off.
    if keys.just_pressed(KeyCode::F6) {
        gui.corners = !gui.corners;
        let line = format!("F6: corner panels {} (4c-11, not in the original)", if gui.corners { "on: bottom left and right at the window's edges" } else { "off: on the 4:3 screen" });
        gui.note(line);
    }
    // interface.md rule 40: keys 1-8 and the keypad's.
    for (k, (a, b)) in INVENTORY_DIGITS.iter().enumerate() {
        if keys.just_pressed(*a) || keys.just_pressed(*b) {
            actions.0.push(BarAction::Key { slot: k, how: format!("key {}", k + 1) });
        }
    }
    if let (Some(named), Some(mut healing)) = (named, healing) {
        let modern = modern.as_ref().is_some_and(|m| m.modern_style());
        let mut slot = healing.0;
        gui.healing_input(|a| named.just_pressed(a), modern, &mut slot, &mut actions.0);
        if slot != healing.0 { healing.0 = slot; }
        if let Some(sim) = sim.as_ref() {
            gui.quest_input(&named, modern, &sim.active.world, inventory_bar_owner(connor.as_deref()), time.delta_secs_f64() * 1000.0);
        }
    }
    let held = sim.as_ref().and_then(|s| s.active.world.hand.clone());
    gui.look_input(pad.as_ref().and_then(|p| p.inventory()), held, &mut actions.0);
    let talking = sim.as_ref().is_some_and(|s| s.active.world.conversation.is_some());
    let (modern_style, pointing) = modern.as_ref().map_or((false, false), |m| (m.modern_style(), m.modern_style() && m.pointer_free()));
    gui.show_slots(modern_style && !talking, pointing);
    gui.panels.update(time.delta_secs_f64() * 1000.0);
    if gui.pick.as_ref().is_some_and(|p| !p.pending) && !gui.panels.visible(Panel::Top) { gui.end_pick(); }
    // Flashes that have played out (rule 33: once).
    let fx = gui.control(SLOT_FLASHES[0]).and_then(|c| match &c.kind {
        Kind::Text { pictures: Some(p), .. } => gui.tags.string(p.bitmap).map(str::to_string),
        _ => None,
    });
    let frames = fx.map_or(0, |f| gui.frames(&f));
    let now = gui.panels.now_ms;
    let flame_frames = gui.flame_file().map_or(0, |f| gui.frames(&f));
    if let Some(start) = gui.level_flame.filter(|start| one_shot_frame(now - start, flame_frames).is_none()) {
        gui.level_flame = None;
        gui.note(format!("the level-up flame played out after {:.0} ms ({flame_frames} frames, {GUI_FRAME_MS} ms each)", now - start));
    }
    for k in 0..3 {
        if let Some(start) = gui.flashes[k].filter(|start| one_shot_frame(now - start, frames).is_none()) {
            gui.flashes[k] = None;
            let line = format!("{} number's flash played out after {:.0} ms ({frames} frames, {GUI_FRAME_MS} ms each)", Slot::ALL[k].name(), now - start);
            gui.note(line);
        }
    }
    let [sw, sh] = gui.screen.map(|v| v as f32);
    // 4c-6: screen pixels to window pixels.
    let [fl, ft, fw, _] = frame.0;
    let k = fw / sw;
    let (ww, wh) = window.single().map_or((fw, frame.0[3]), |w| (w.width(), w.height()));
    let mut covered = Vec::new();
    // Each visible panel: what, left, top, width, height (screen pixels).
    let mut places: Vec<(Drawn, f32, f32, f32, f32)> = Vec::new();
    // The top of the highest bottom panel as they slide (the screen's
    // bottom when they are away): the caption stands on it (rule 51).
    // 4c-9, 4c-10 (the user's checks): the spinning mask stands on the
    // bottom bar, but not on the meters when they pop up alone.
    let mut bottom = sh;
    let mut bar_top = sh;
    for p in [Panel::BottomLeft, Panel::Slots, Panel::Meters] {
        if let Some(rect) = gui.rect(Drawn::Panel(p)) {
            let top = kq8_core::panels::place(p, rect, [sw, sh], gui.panels.away(p)).1;
            bottom = bottom.min(top);
            // Nor on the healing slots when they come up alone (M8).
            if p == Panel::BottomLeft || (p == Panel::Slots && gui.panels.visible(Panel::BottomLeft)) {
                bar_top = bar_top.min(top);
            }
        }
    }
    for (picture, mut node, image, mut vis) in &mut nodes {
        let d = DRAWN[picture.0];
        let Some(rect) = gui.rect(d) else { continue };
        let (away, panel) = match d {
            Drawn::Panel(p) => (gui.panels.away(p), Some(p)),
            Drawn::Status => (if gui.status.iter().any(Option::is_some) { 0.0 } else { 1.0 }, None),
        };
        // 4c-7 (the user's check in the original, Q111): the status
        // icons at their own size (not scaled with the screen), the
        // spinning mask in the screen's bottom right corner.
        // 4c-8: only the mask is drawn, at its own size (57 x 57).
        if panel.is_none() {
            if let Some(f) = gui.mask_file() {
                gui.frames(&f);
            }
        }
        let ((mut left, top), (w, h)) = match panel {
            Some(p) => (kq8_core::panels::place(p, rect, [sw, sh], away), (rect[2] - rect[0], rect[3] - rect[1])),
            // 4c-9 (the user's check): it rises and falls with the
            // bottom bar, on top of it. 5g-3: the status icons' picture,
            // its right edge at the screen's.
            None => {
                let [w, h] = STATUS_SIZE.map(|v| v as f32);
                ((sw - w, bar_top - h), (w, h))
            }
        };
        // 4c-11: with the corner panels on, the bottom bar's left panel at
        // the window's left edge, its right panel and the spinning mask
        // at the window's right edge (screen units; off the 4:3 screen on
        // a wide window). Clicks follow, as they use these places.
        if gui.corners {
            let (window_left, window_right) = (-fl / k, (ww - fl) / k);
            match panel {
                Some(Panel::BottomLeft) => left = window_left,
                Some(Panel::BottomRight) | None => left = window_right - w,
                _ => {}
            }
        }
        if away >= 1.0 {
            *vis = Visibility::Hidden;
            continue;
        }
        *vis = Visibility::Inherited;
        if panel.is_none() {
            let at = [left, top, left + w, top + h].map(|v| v.round() as i32);
            if *status_at != Some(at) {
                *status_at = Some(at);
                let line = format!("status icons at {at:?} of {sw}x{sh} (own size; at the right, on the bottom bar (not on the meters alone) or the screen's bottom: the user's checks, 4c-7 to 4c-10, Q111; 5g-3)");
                gui.note(line);
            }
        }
        node.left = Val::Px(fl + left * k);
        node.top = Val::Px(ft + top * k);
        node.width = Val::Px(w * k);
        node.height = Val::Px(h * k);
        if panel.is_some() {
            covered.push((d.layout_id(), [(fl + left * k) / ww, (ft + top * k) / wh, (fl + (left + w) * k) / ww, (ft + (top + h) * k) / wh]));
            places.push((d, left, top, w, h));
        }
        gui.observe_inventory_pictures(d, time.elapsed_secs_f64() * 1000.0);
        let Some((size, specs)) = gui.specs(d) else { continue };
        if gui.last.get(d.layout_id()) == Some(&specs) {
            continue;
        }
        let scale = 1.0;
        // 4c-9: drawn where it stands, so its rows match its place.
        let origin = match panel {
            Some(_) => gui.control(d.layout_id()).map_or([0, 0], |c| [c.rect[0], c.rect[1]]),
            None => [0, 0],
        };
        let canvas = gui.draw(origin, size, &specs, scale);
        // Where the drawn picture is see-through (the world shows), by
        // column and row ranges, for the log.
        let clear: Vec<(u32, u32)> = (0..canvas.height).flat_map(|y| (0..canvas.width).map(move |x| (x, y))).filter(|&(x, y)| canvas.at(x, y)[3] == 0).collect();
        if !clear.is_empty() && panel.is_some() {
            let xs = (clear.iter().map(|p| p.0).min().unwrap(), clear.iter().map(|p| p.0).max().unwrap());
            let ys = (clear.iter().map(|p| p.1).min().unwrap(), clear.iter().map(|p| p.1).max().unwrap());
            let line = format!("{} drawn {}x{}: {} see-through pixels, columns {}-{}, rows {}-{}", d.layout_id(), canvas.width, canvas.height, clear.len(), xs.0, xs.1, ys.0, ys.1);
            gui.note(line);
        }
        // Q108 b (interface.md rule 20): each bar's two parts, with the
        // colour drawn at the first pixel of each.
        for s in &specs {
            if let Spec::Bar { rect, file, black, shown } = s {
                let x = |v: i32| (gui_draw::scaled(origin[0] + v, scale) - gui_draw::scaled(origin[0], scale)).max(0) as u32;
                let y = ((gui_draw::scaled(origin[1] + (rect[1] + rect[3]) / 2, scale) - gui_draw::scaled(origin[1], scale)).max(0) as u32).min(canvas.height.saturating_sub(1));
                let (l, r) = (x(rect[0]), x(rect[2]));
                let at = |px: u32| if px < r && px < canvas.width { format!("{:?}", &canvas.at(px, y)[..3]) } else { "none".to_string() };
                let line = format!("{} drawn: bar {file} stretched over {shown} of {} px (first pixel {}), {black} over the rest (first pixel {}) (interface.md rule 20)", d.layout_id(), r - l, at(l), at(l + shown));
                gui.note(line);
            }
        }
        let mut picture = Image::new(Extent3d { width: canvas.width, height: canvas.height, depth_or_array_layers: 1 }, TextureDimension::D2, canvas.rgba, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default());
        picture.sampler = ImageSampler::nearest();
        if let Some(mut slot) = images.get_mut(&image.image) {
            *slot = picture;
        }
        // M6 6d-5: the mini-map slot showing its empty picture while the
        // map is active (the item's blink, or no pixel yet).
        if d == Drawn::Panel(Panel::BottomRight) && gui.map.as_ref().is_some_and(|m| m.active) && !specs.iter().any(|s| matches!(s, Spec::Map { .. })) {
            let line = format!("{} drawn: the mini-map slot shows its empty picture (Connor's pixel not known yet; magic-map.md rule 27) at {:.0} ms", d.layout_id(), gui.panels.now_ms);
            gui.note(line);
        }
        // M6 6d-3: each redraw of the map with its view and arrow.
        for s in &specs {
            if let Spec::Map { version, view, arrow, .. } = s {
                let arrow = arrow.as_ref().map_or("no arrow (another world's map, or Connor's pixel not known yet)".to_string(), |(_, frame, at)| format!("arrow frame {frame}, map pixel ({}, {}), integer placement shared with follow", at[0], at[1]));
                let line = format!("{} drawn at {:.0} ms: picture version {version}, view ({:.2}, {:.2})-({:.2}, {:.2}) from the area's centre, shown {:.1} x {:.1} layout px; {arrow} (magic-map.md rules 6, 18, 22)", d.layout_id(), gui.panels.now_ms, view[0], view[1], view[2], view[3], view[2] - view[0], view[3] - view[1]);
                gui.note(line);
            }
        }
        gui.last.insert(d.layout_id(), specs);
    }
    cover.0 = covered;
    // The pointer: on the screen's 800 x 600 (or 640 x 480).
    // Modern camera (M8): behind the crosshair there is no pointer.
    let crosshair = modern.is_some_and(|m| m.captured());
    if crosshair {
        follow_top_bar_pointer(&mut gui.panels, &gui.pointer, false, true, false);
    } else if let Ok(window) = window.single() {
        follow_top_bar_window(&mut gui.panels, &gui.pointer, window, buttons.pressed(MouseButton::Right));
    }
    let pointer = window.single().ok().filter(|_| !crosshair).and_then(|w| w.cursor_position());
    if let Some(c) = pointer {
        let (x, y) = ((c.x - fl) / k, (c.y - ft) / k);
        // inventory.md rules 6, 9, 10: clicks on the bars.
        for (button, left) in [(MouseButton::Left, true), (MouseButton::Right, false)] {
            if !buttons.just_pressed(button) {
                continue;
            }
            let hit = places.iter().find(|(_, l, t, w, h)| x >= *l && x < l + w && y >= *t && y < t + h).copied();
            let Some((d, l, t, ..)) = hit else { continue };
            let Some(control) = gui.control_at(d, l, t, x, y) else { continue };
            let how = format!("{} click on {control}", if left { "left" } else { "right" });
            // M6 6d-4: a press on the map area starts a drag (below).
            if control == MAP_AREA {
                if drag.0.is_none() {
                    drag.0 = Some((left, [x, y], 0));
                    let line = format!("{how}: {} drag starts (magic-map.md rule {})", if left { "pan" } else { "zoom" }, if left { 23 } else { 24 });
                    gui.note(line);
                }
                continue;
            }
            if let Some(result) = mask_control_result(&control, left, gui.hands_off) {
                apply_bar_result(&mut menu, result);
                continue;
            }
            match (control.as_str(), gui.item_at(&control, left)) {
                ("IDCTL_INVBAR_QUESTL", _) if left => actions.0.push(BarAction::Scroll { by: -1, how }),
                ("IDCTL_INVBAR_QUESTR", _) if left => actions.0.push(BarAction::Scroll { by: 1, how }),
                (MINIMAP, _) if left => gui.toggle_map(&how),
                // magic-map.md rule 32 (M6 6d-6): the page arrows.
                ("IDCTL_MAPWIN_LEFT" | "IDCTL_MAPWIN_RIGHT", _) if left => {
                    if let Some(sim) = sim.as_mut() {
                        let at = format!("update {}: {how}", sim.active.world.updates);
                        sim.active.world.map_page(if control == "IDCTL_MAPWIN_LEFT" { -1 } else { 1 }, &at);
                    }
                }
                // Rules 38, 39 (M6 6d-7): the "Go" button.
                (MAP_GO, _) if left => {
                    if let Some(sim) = sim.as_mut() {
                        let at = format!("update {}: {how}", sim.active.world.updates);
                        sim.active.map_go(&at);
                    }
                }
                (_, Some(item)) => actions.0.push(BarAction::Item { item, left, how }),
                (_, None) if left && inventory_picture_control(&control) => actions.0.push(BarAction::Empty { how }),
                _ => {
                    let line = format!("{how}: nothing there; nothing (inventory.md rule 10)");
                    gui.note(line);
                }
            }
        }
    }
    // M6 6d-4 (magic-map.md rules 23-25): the drag, then the follow at this
    // draw; the view is stored on Connor after each change (rule 22).
    if let Some((left, last, moves)) = drag.0 {
        let button = if left { MouseButton::Left } else { MouseButton::Right };
        let at = pointer.map(|c| [(c.x - fl) / k, (c.y - ft) / k]);
        let map = sim.as_mut().and_then(|s| s.active.world.map.as_mut());
        match (map, at) {
            (Some(m), Some(at)) if buttons.pressed(button) => {
                let moved = map_drag_motion(&mut m.view, left, last, at);
                drag.0 = Some((left, at, moves + u32::from(moved)));
            }
            _ => {
                drag.0 = None;
                if let Some(s) = sim.as_mut() {
                    let w = &mut s.active.world;
                    if let Some(view) = w.map.as_ref().map(|m| m.view) {
                        w.map_view = view;
                        let v = view.as_array();
                        w.map_log.push(format!(
                            "{} drag ends after {moves} movements: view ({:.2}, {:.2})-({:.2}, {:.2}), shown {:.1} x {:.1} display px (magic-map.md rules 22-24)",
                            if left { "pan" } else { "zoom" },
                            v[0],
                            v[1],
                            v[2],
                            v[3],
                            view.width(),
                            view.height()
                        ));
                    }
                }
            }
        }
    }
    // M8: the gamepad moves the map without a pointer.
    if let (Some(pad), Some(sim)) = (pad, sim.as_mut()) {
        let (page, slide, zoom) = pad.map();
        if page != 0 {
            let at = format!("update {}: gamepad", sim.active.world.updates);
            sim.active.world.map_page(page, &at);
        }
        let w = &mut sim.active.world;
        if let Some(m) = w.map.as_mut().filter(|_| slide != Vec2::ZERO || zoom != 0.0) {
            map_drag_motion(&mut m.view, true, [0.0; 2], slide.to_array());
            map_drag_motion(&mut m.view, false, [0.0; 2], [zoom, 0.0]);
            w.map_view = m.view;
        }
    }
    if gui.panels.away(Panel::Map) < 1.0 {
        if let (Some(area), Some(arrow_size), Some(w)) = (gui.map_area_rect(), gui.map_arrow_size(), sim.as_mut().map(|s| &mut s.active.world)) {
            if let Some(m) = w.map.as_mut() {
                let steps = m.follow_step_with_arrow(area, arrow_size);
                if steps > 0 {
                    let v = m.view;
                    w.map_view = v;
                    let [ax, ay] = m.last_pixel.map_or([0,0], |p| v.arrow_position(p, area.map(|v|v as i32), arrow_size));
                    w.map_log.push(format!(
                        "follow: {steps} step(s); view ({:.2}, {:.2})-({:.2}, {:.2}); the arrow's top-left at ({}, {}) on the display{} (rule 25; fixed x20..280/y20..340)",
                        v.left,
                        v.top,
                        v.right,
                        v.bottom,
                        ax,
                        ay,
                        if m.follow { ", still outside" } else { "" }
                    ));
                }
            }
        }
    }
    // Input/follow run on rendered frames, so the next picture must not
    // wait for a simulation update to copy the changed view into the HUD.
    if let (Some(shown), Some(map)) = (gui.map.as_mut(), sim.as_ref().and_then(|s| s.active.world.map.as_ref())) {
        shown.view = map.view.as_array();
    }
    *caption = CaptionPlace { bottom: Some(bottom), map_right: Some(kq8_core::caption::map_away_right(sw)) };
    // The panels' sounds (rule 9): plain one-shots in group 0.
    let sounds = std::mem::take(&mut gui.panels.sounds);
    if let Some(sim) = sim.as_mut() {
        for s in sounds {
            sim.active.world.sounds.push(kq8_core::sound::Start::plain_one_shot(&s, "a panel starts to slide (interface.md rule 9)".into()));
        }
    }
    let lines = std::mem::take(&mut gui.panels.log);
    for line in lines {
        gui.note(line);
    }
}

/// Q110c: scale a selected frame from the authored screen dimensions,
/// retaining its own transparency. The top-left remains the click point.
fn cursor_canvas(pic: Pic, screen: [u32; 2], palette: &[Rgb; 256]) -> gui_draw::Canvas {
    let rect = gui_draw::resolve_rect([0, 0, pic.width as i32, pic.height as i32],
        [640, 480], screen.map(|v| v as i32));
    let mut canvas = gui_draw::Canvas::new(rect[2].max(1) as u32, rect[3].max(1) as u32);
    canvas.picture(rect, pic, true, 1.0, palette);
    canvas
}

/// Interface rules 6a–6c: normal, held-item and attack cursors share
/// top-left anchoring, fractional screen scaling and the 100ms real clock.
pub fn pointer_draw(
    gui: Option<ResMut<Gui>>,
    window: Query<(Entity, &Window), With<bevy::window::PrimaryWindow>>,
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut shown: Local<Option<(String, [u32; 2], u64, usize)>>,
    frame: Res<ScreenFrame>,
    time: Res<Time<Real>>,
) {
    use bevy::window::{CursorIcon, CustomCursor, CustomCursorImage};
    let Some(mut gui) = gui else { return };
    let fresh = gui.is_added();
    let Ok((entity, _)) = window.single() else { return };
    let screen = [frame.0[2], frame.0[3]].map(|n| n.round().max(1.0) as u32);
    let mut wanted = (gui.pointer.clone(), screen, gui.palette_revision, 0);
    let Some(file) = gui.file_of(&gui.pointer.clone()) else {
        if shown.as_ref() != Some(&wanted) {
            let line = format!("pointer {}: no file in the tag file; the system pointer stays", gui.pointer);
            gui.note(line);
        }
        *shown = Some(wanted);
        return;
    };
    gui.load_file(&file);
    let Some(Some(frames)) = gui.files.get(&file.to_ascii_lowercase()) else {
        *shown = Some(wanted);
        return;
    };
    let frame_index = picture_tick(time.elapsed().as_millis() as f64) % frames.len().max(1);
    wanted.3 = frame_index;
    if shown.as_ref() == Some(&wanted) && !fresh { return; }
    let Some(pic) = frames.get(frame_index).and_then(Pic::of) else {
        *shown = Some(wanted);
        return;
    };
    let canvas = cursor_canvas(pic, screen, &gui.palette);
    let dimensions = [canvas.width, canvas.height];
    let mut image = Image::new(Extent3d { width: canvas.width, height: canvas.height, depth_or_array_layers: 1 }, TextureDimension::D2, canvas.rgba, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default());
    image.sampler = ImageSampler::nearest();
    let handle = images.add(image);
    commands.entity(entity).insert(CursorIcon::Custom(CustomCursor::Image(CustomCursorImage { handle, hotspot: (0, 0), ..default() })));
    if shown.as_ref().is_none_or(|old| old.0 != wanted.0 || old.1 != wanted.1 || old.2 != wanted.2) {
        let line = format!("pointer: {} ({file}, frame {frame_index}, {dimensions:?} display pixels; top-left hotspot, 100ms clock; interface 6a–6c)", gui.pointer);
        gui.note(line);
    }
    *shown = Some(wanted);
}

/// 4c-9: where the engine actually put the bottom panels, in physical
/// pixels after its rounding (left, top, right, bottom) and the size of
/// the picture shown in each; each change in `gui.log`.
pub fn gui_layout_log(
    gui: Option<ResMut<Gui>>,
    nodes: Query<(&GuiPicture, &bevy::ui::ComputedNode, &bevy::ui::UiGlobalTransform, &ImageNode, &Visibility)>,
    images: Res<Assets<Image>>,
    mut last: Local<HashMap<&'static str, [i32; 6]>>,
    (change, mut seen): (Res<crate::world_build::WorldChange>, Local<u64>),
) {
    if crate::world_build::new_world(&change, &mut seen) {
        last.clear();
    }
    let Some(mut gui) = gui else { return };
    for (picture, computed, at, image, vis) in &nodes {
        let d = DRAWN[picture.0];
        if !matches!(d, Drawn::Panel(Panel::BottomLeft | Panel::Slots | Panel::Meters | Panel::BottomRight)) || *vis == Visibility::Hidden {
            continue;
        }
        let size = computed.size();
        let centre = at.affine().translation;
        let edges = [centre.x - size.x / 2.0, centre.y - size.y / 2.0, centre.x + size.x / 2.0, centre.y + size.y / 2.0];
        let texture = images.get(&image.image).map_or([0, 0], |i| [i.width(), i.height()]);
        let key = [edges[0].round() as i32, edges[1].round() as i32, edges[2].round() as i32, edges[3].round() as i32, texture[0] as i32, texture[1] as i32];
        if last.get(d.layout_id()) == Some(&key) {
            continue;
        }
        last.insert(d.layout_id(), key);
        let line = format!(
            "engine: {} at left {:.2} top {:.2} right {:.2} bottom {:.2} (physical px, {:.2}x{:.2}, unrounded {:.2}x{:.2}); picture {}x{}",
            d.layout_id(),
            edges[0],
            edges[1],
            edges[2],
            edges[3],
            size.x,
            size.y,
            computed.unrounded_size.x,
            computed.unrounded_size.y,
            texture[0],
            texture[1]
        );
        gui.note(line);
    }
}

/// `500.MSG` noun 0 verb 0 case `n` (the popup's texts), if read.
fn message_500(sim: &DoorSim, n: u32) -> Option<String> {
    sim.active.world.talk.book.files.get(&500).and_then(|(_, f)| f.lines.iter().find(|l| l.tuple.noun == 0 && l.tuple.verb == 0 && l.tuple.seq == 1 && l.tuple.case as u32 == n)).map(|l| l.raw.clone())
}

fn help_lines(
    sim: &DoorSim,
    keys: &kq8_core::keyboard_menu::Bindings,
    case: u8,
) -> Option<Vec<String>> {
    let text = message_500(sim, u32::from(case))?;
    let text =
        kq8_core::starting_help::expand_bindings(&text, keys, |n| message_500(sim, u32::from(n)));
    Some(kq8_core::portal::popup_lines(&text))
}

fn log_popup(gui: &mut Gui, shared: &Shared, line: String) {
    gui.note(&line);
    shared.log.lock().unwrap().summary(line);
}

fn open_help(
    gui: &mut Gui,
    sim: &DoorSim,
    keys: &kq8_core::keyboard_menu::Bindings,
    page: HelpPage,
    shared: &Shared,
) {
    let case = page.case();
    let Some(lines) = help_lines(sim, keys, case) else {
        gui.note(format!("popup: missing 500.MSG case {case}"));
        return;
    };
    let catalog = matches!(page, HelpPage::Catalog(_));
    let labels = if catalog {
        vec![
            message_500(sim, 155).unwrap_or_default(),
            "<<".into(),
            ">>".into(),
        ]
    } else {
        vec![message_500(sim, 148).unwrap_or_default()]
    };
    let mode = match page {
        HelpPage::Catalog(_) => "F1 help",
        HelpPage::MapGo => "map Go help",
        HelpPage::Tutorial(_) => "starting help",
    };
    let cue = if catalog {
        "intrface.aud"
    } else {
        "button1.aud"
    };
    gui.panels.sounds.push(cue.into());
    log_popup(gui,shared,format!("{mode}: 500.MSG case {case} opened on update {}: {lines:?}; buttons {labels:?}, checkbox {}, cue {cue}",sim.active.world.updates,page.checkbox()));
    gui.popup = Some(PopupShown {
        lines,
        labels,
        key_cursor: None,
        highlight: 0,
        pressed: None,
        help: Some(HelpNotice {
            page,
            disable_label: message_500(sim, 147).unwrap_or_default(),
            disable: false,
        }),
    });
    gui.panels.set(kq8_core::panels::Group::Popup, true, mode);
}

fn close_popup(gui: &mut Gui, why: &str) {
    gui.popup = None;
    gui.panels.set(kq8_core::panels::Group::Popup, false, why);
}

/// Every rendered frame, including while a help or portal panel holds game time.
#[allow(clippy::too_many_arguments)]
pub fn popup_step(
    gui: Option<ResMut<Gui>>,
    sim: Option<ResMut<DoorSim>>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    mut window: Query<&mut Window, With<bevy::window::PrimaryWindow>>,
    frame: Res<ScreenFrame>,
    mut key_at: ResMut<KeyAt>,
    shared: Res<Shared>,
    mut menu: ResMut<crate::startup_menu::MenuRequest>,
    mut preferences: ResMut<crate::option_settings::Preferences>,
    bindings: Res<crate::keyboard_input::Keyboard>,
    pad: Option<Res<crate::gamepad_input::Pad>>,
) {
    let (Some(mut gui), Some(mut sim)) = (gui, sim) else {
        return;
    };
    let gui = &mut *gui;
    let asking = sim.active.world.portal_asking();
    let w = &mut sim.active.world;
    let updates = w.updates;
    use kq8_core::character::state_number::{MOVE, WAIT};
    let busy = w.connor_hands_off
        || !matches!(w.connor_state, Some(WAIT | MOVE))
        || w.talk.is_talking("Connor");
    let now = w.now() as f32;
    let due = w.help_prompts.due_at(
        now,
        preferences.settings.help,
        busy,
        gui.popup.is_some() || asking,
    );
    let test_f1 = key_at
        .0
        .iter()
        .position(|(key, n)| key == "f1" && *n <= updates);
    if let Some(i) = test_f1 {
        key_at.0.remove(i);
    }
    if gui.popup.is_none() {
        if asking {
            let text = message_500(&sim, 114).unwrap_or_else(|| {
                "You are about to load a new region. Are you sure you want to do that?".into()
            });
            let lines = kq8_core::portal::popup_lines(&text);
            let labels = vec![
                message_500(&sim, 29).unwrap_or_else(|| "Yes".into()),
                message_500(&sim, 14).unwrap_or_else(|| "No".into()),
            ];
            let line=format!("popup: the Portal state's question opens: {lines:?}, buttons {:?} (left) and {:?} (right), {:?} highlighted (Q151); the game pauses, the sounds go on (world-change.md rule 26)",labels[0],labels[1],labels[0]);
            gui.popup = Some(PopupShown {
                lines,
                labels,
                help: None,
                key_cursor: None,
                highlight: 0,
                pressed: None,
            });
            gui.panels.set(
                kq8_core::panels::Group::Popup,
                true,
                "the Portal state's question",
            );
            log_popup(gui, &shared, line);
            let places = gui.popup_text_places();
            gui.note(format!("popup: text placed (layout px from the panel's top left; line boxes by Q151 d): {places:?}"));
        } else {
            let page = if let Some(case) = due {
                Some(HelpPage::Tutorial(case))
            } else if std::mem::take(&mut sim.active.world.help_prompts.map_go) {
                Some(HelpPage::MapGo)
            } else if keys.just_pressed(KeyCode::F1) || test_f1.is_some() {
                Some(HelpPage::Catalog(0))
            } else {
                None
            };
            if let Some(page) = page {
                open_help(gui, &sim, &bindings.active, page, &shared);
            }
            return;
        }
    }
    let page = gui.popup.as_ref().unwrap();
    if page.help.is_none() && !asking {
        close_popup(gui, "the question is answered");
        return;
    }
    let active_help = page.help.as_ref().map(|h| h.page.case());
    let mut pressed = Vec::<String>::new();
    key_at.0.retain(|(key, n)| {
        let Some(word) = key.strip_prefix("popup:") else {
            return true;
        };
        if *n > updates {
            return true;
        }
        if word.eq_ignore_ascii_case("autohelp") {
            if active_help.is_some() {
                pressed.push("enter".into());
            }
            return true;
        }
        if let Some(id) = word.strip_prefix("help=") {
            if id.parse::<u8>().ok() != active_help || active_help.is_none() {
                return true;
            }
            pressed.push("enter".into());
        } else {
            pressed.push(word.to_ascii_lowercase());
        }
        false
    });
    let scripted_inputs = pressed.len();
    if test_f1.is_some() {
        pressed.push("enter".into());
    }
    for (key, word) in [
        (KeyCode::ArrowLeft, "left"),
        (KeyCode::ArrowRight, "right"),
        (KeyCode::Escape, "escape"),
    ] {
        if keys.just_pressed(key) {
            pressed.push(word.into());
        }
    }
    // The gamepad's B: No to the question, or the help page's own button.
    if pad.is_some_and(|p| p.dismissed()) {
        pressed.push(if asking { "no" } else { "yes" }.into());
    }
    let mut win = window.single_mut().ok();
    let cursor = win.as_ref().and_then(|w| w.cursor_position());
    let over = cursor.and_then(|at| gui.popup_button_at(frame.0, at));
    let accept = [KeyCode::Enter, KeyCode::NumpadEnter, KeyCode::F1];
    let target = gui.popup_key_target(page, frame.0);
    let p = gui.popup.as_mut().unwrap();
    if keys.any_just_pressed(accept) {
        p.pressed = Some(p.highlight);
        p.key_cursor = cursor;
        if let (Some(w), Some(at)) = (win.as_mut(), target) {
            w.set_cursor_position(Some(at));
        }
    }
    if buttons.just_pressed(MouseButton::Left) {
        p.pressed = over;
    }
    if keys.any_just_released(accept) {
        if p.pressed == Some(p.highlight) {
            pressed.push("enter".into());
        }
        if let (Some(w), Some(at)) = (win.as_mut(), p.key_cursor.take()) {
            w.set_cursor_position(Some(at));
        }
        p.pressed = None;
    }
    if buttons.just_released(MouseButton::Left) {
        if let Some(k) = p.pressed.filter(|k| over == Some(*k)) {
            pressed.push(["yes", "no", "next", "checkbox"][k].into());
        }
        p.pressed = None;
    }
    for (i, word) in pressed.into_iter().enumerate() {
        let Some(p) = gui.popup.as_mut() else { break };
        let how = if i < scripted_inputs {
            format!("test --key popup:{word}")
        } else {
            format!("popup:{word}")
        };
        if matches!(word.as_str(), "left" | "right") {
            let before = p.highlight;
            p.highlight = if word == "left" {
                p.highlight.saturating_sub(1)
            } else {
                (p.highlight + 1).min(p.labels.len() - 1)
            };
            // Shared popup control: Portal swaps and help focus changes
            // both click; a press past either end does nothing (rule 26).
            if p.highlight != before {
                gui.panels.sounds.push("button1.aud".into());
            }
            let line = format!("popup: {how}: {} highlighted", p.labels[p.highlight]);
            gui.note(line);
            continue;
        }
        let button = match word.as_str() {
            "yes" => Some(0),
            "no" => Some(1),
            "next" => Some(2),
            "enter" | "f1" => Some(p.highlight),
            _ => None,
        };
        if let Some(h) = &mut p.help {
            let case = h.page.case();
            if word == "checkbox" && h.page.checkbox() && !preferences.settings.help_locked {
                h.disable = !h.disable;
                preferences.settings.help = !h.disable;
                if let Err(e) = preferences.store() {
                    gui.note(format!("starting help: {e}"));
                }
                gui.panels.sounds.push("button1.aud".into());
                continue;
            }
            if word == "escape" {
                if !sim.active.world.connor_hands_off {
                    menu.0 = true;
                    close_popup(gui, "Escape to menu");
                }
                break;
            }
            let Some(k) = button.filter(|i| *i < p.labels.len()) else {
                continue;
            };
            gui.panels.sounds.push("button1.aud".into());
            if let HelpPage::Catalog(index) = &mut h.page {
                if k != 0 {
                    let all = kq8_core::starting_help::CATALOG;
                    *index = (*index + if k == 1 { all.len() - 1 } else { 1 }) % all.len();
                    let new_case = all[*index];
                    p.lines = help_lines(&sim, &bindings.active, new_case).unwrap_or_default();
                    let info=format!("F1 help: selected case {new_case} on update {updates}, focus {}, text {:?}",p.labels[p.highlight],p.lines);
                    log_popup(gui, &shared, info);
                    continue;
                }
            }
            let info = format!(
                "starting help: acknowledged case {case} on update {updates}, help enabled {}",
                preferences.settings.help
            );
            log_popup(gui, &shared, info);
            close_popup(gui, "help acknowledged");
            break;
        }
        let yes = match (button, word.as_str()) {
            (Some(k), _) => k == 0,
            (None, "escape") if !sim.active.world.connor_hands_off => {
                menu.0 = true;
                false
            }
            _ => continue,
        };
        for line in sim.active.portal_answer(yes, &how) {
            shared.log.lock().unwrap().summary(format!("popup: {line}"));
        }
        close_popup(gui, "answered");
        break;
    }
}
