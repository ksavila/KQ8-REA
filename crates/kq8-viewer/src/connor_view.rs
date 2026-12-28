//! Connor in the ground view (M2 steps 2a, 2b, 2c and the falls of 2e,
//! docs/DESIGN.md).
//!
//! - His mover (`kq8_core::connor_mover`, docs/behaviour/connor-physics.md) and his
//!   walking (`kq8_core::connor`, docs/behaviour/connor-movement.md) run at
//!   a fixed 15 updates per second, gravity on.
//! - Keys from `MASK/Connor.sae`; the intent comes from the keys held (the
//!   note's recommendation), so releasing one of two opposite keys gives the
//!   other back.
//! - Every frame of his current movement is drawn in turn; position,
//!   heading, lean and loop position are blended between the last two
//!   updates (display only).
//! - Banking (M2 step 2i, connor-movement.md "Turning" rule 3): the
//!   walker's lean is turned in before his heading, about his forward axis
//!   through his feet (pivot: stand-in, Q56 b). Drawing only.
//!
//! - Falling: `jumphold` while the mover is in Fall, then `jumpend` or
//!   `jumpdie` once (connor-physics.md "Falling off an edge").
//! - Walls: walking head-on stops (`stop`), running head-on plays `crash`
//!   once (connor-physics.md "Walls"; M2 steps 2d-3, 2d-3b, 2d-4).
//!
//! Test keys: G lifts him 5,000 (should die on landing), B lifts him 2,000
//! (safe). `--at X,Y,H` starts him somewhere else. The camera that follows
//! him is in `game_camera.rs`.

use kq8_core::weapons::WeaponMode;
use bevy::prelude::*;
use kq8_data::objects::Placement;
use kq8_core::connor::{Intent, Mode, MoveKey, MovementLoop, Walker};
use kq8_core::connor_mover::{Mover, MoverWorld, Scene as MoverScene, State};

use crate::load::ConnorAssets;
use crate::log::Log;
use crate::terrain_view::{bevy_transform, bevy_transform_from, Buildings, GroundLookup, ObjectColliders};
use crate::object_light::{object_material, ObjectLight, ObjectMaterial};
use crate::Shared;

#[path = "connor_tile.rs"]
mod tile;
#[path = "connor_secondary_tiles.rs"]
mod secondary_tiles;
pub use secondary_tiles::{Call as SecondaryTileCall,SavedSecondaryTile};
#[path = "connor_scales.rs"]
mod scales;
pub use scales::SavedScales;
pub use tile::{unlit_step, SavedTile, TileCall};

/// One drawable movement: its loop for the walker and its number of frames.
pub struct DrawnMovement {
    pub name: &'static str,
    /// Identifies the playing model even while another view's bank is requested.
    pub qualified: &'static str,
    pub first_person: bool,
    pub movement_loop: MovementLoop,
    pub frames: usize,
    /// Its animation's number for the new drawing (Animation memory 4f):
    /// the index in `AnimGpu::connor` and in his slots' movements.
    pub anim: usize,
    /// Each frame's named model parts and their placements (the `arrow`
    /// part his bolt starts at, `ranged-weapons.md` rule 24; M5 5f-5; the
    /// part an `Inv` item is laid on, `anim-scripts.md` rule 16).
    pub parts: Vec<kq8_data::shape::FrameParts>,
}

pub mod route;
#[path = "connor_requests.rs"]
mod requests;
#[path = "connor_owner_exit.rs"]
mod owner_exit;
#[path = "connor_weapons.rs"]
mod weapon_entry;
#[path = "temple_armor_view.rs"]
pub(crate) mod temple_armor_view;
pub use requests::SavedPendingState;

#[cfg(test)]
#[path = "weapon_selection_tests.rs"]
mod weapon_selection_tests;
#[cfg(test)]
#[path = "weapon_admission_tests.rs"]
mod weapon_admission_tests;
#[cfg(test)]
#[path = "forced_choice_tests.rs"]
mod forced_choice_tests;

/// Keys from `Connor.sae`, and which of them are held, oldest first.
pub struct Controls {
    forward: Option<KeyCode>,
    back: Option<KeyCode>,
    left: Option<KeyCode>,
    right: Option<KeyCode>,
    run: Option<KeyCode>,
    jump: Option<KeyCode>,
    /// `Draw` (Delete), `Away` (Alt), `ModifyDn` (Shift)
    /// (`ranged-weapons.md` rule 1; M5 5f-3).
    draw: Option<KeyCode>,
    away: Option<KeyCode>,
    shift: Option<KeyCode>,
    held: Vec<KeyCode>,
}

#[path = "conversation_pose.rs"]
mod conversation_pose;
pub use conversation_pose::{SavedTalkPose, SavedControllerPose};
#[path = "rope_checkpoint.rs"]
mod rope_checkpoint;
pub use rope_checkpoint::SavedClimb;

#[path = "choice_checkpoint.rs"]
mod choice_checkpoint;
pub use choice_checkpoint::SavedChoice;

impl Controls {
    /// The value of the pair (`plus` gives +1, `minus` −1) from the keys
    /// held: the one pressed last wins.
    fn axis(&self, plus: Option<KeyCode>, minus: Option<KeyCode>) -> i8 {
        for k in self.held.iter().rev() {
            if Some(*k) == plus {
                return 1;
            }
            if Some(*k) == minus {
                return -1;
            }
        }
        0
    }
}

/// Connor's mover, walker, drawing and logs.
#[derive(Resource)]
pub struct ConnorSim {
    /// His mouth (M4 4a-6, `talking.md` rule 18): the materials that show
    /// the face texture `baseLip`, and the image of each mouth shape
    /// 0-7 (`None`: not found, the face stays).
    pub face: Vec<Handle<ObjectMaterial>>,
    pub lip_images: Vec<Option<Handle<Image>>>,
    /// What the potions change on him (M5 5g-5).
    pub looks: crate::potion_view::ConnorLooks,
    /// The mouth shape shown now (0 = rest).
    pub mouth: u16,
    /// Presses that cut his line short (`talking.md` rule 16, M4 4a-5):
    /// forward, back, a turn key or Jump, not during `handsOff`; taken
    /// by the door simulation.
    pub cut_presses: Vec<String>,
    pub mover: Mover,
    pub walker: Walker,
    pub intent: Intent,
    pub controls: Controls,
    pub movements: Vec<DrawnMovement>,
    /// Loaded pose points for Temple 3's push movements (drawing only).
    push_poses: crate::push_pose_view::Frames,
    push_tile_contact: Option<(String, [f32; 2])>,
    push_pose_log_update: u64,
    /// Placement (name, angles) used to build his transform; angle Z is
    /// the walker's heading.
    pub placement: Placement,
    /// Position, heading, loop position and lean after the last two updates.
    previous: ([f32; 3], f32, f32, f32),
    current: ([f32; 3], f32, f32, f32),
    /// Share of the loop played per update (for blending the loop position).
    phase_step: f32,
    pub updates: u64,
    /// The Jump key was pressed since the last update.
    jump_pressed: bool,
    /// Height where the last jump started (for the log).
    jump_start_z: Option<f32>,
    /// The turn keys as events (M4 4a-7, `kq8_core::turn_keys`): the
    /// turn direction changes only on a key going down or up.
    pub turn_keys: kq8_core::turn_keys::TurnKeys,
    /// The gamepad's stick, while he walks by the Modern camera's view (M8).
    stick: Option<kq8_core::gamepad::Walk>,
    /// How far its other stick turns him in first person since the last
    /// update, radians, left positive (M8).
    look_left: f32,
    /// `--hold`'s turn key held now: its direction, 0 for none.
    hold_turn_down: i8,
    /// `--hold`'s run switch has been set (once, at the start).
    hold_run_set: bool,
    /// Keyboard auto-repeat: the movement key pressed last, while it is
    /// still held (its key, `None` for the `--turn` test). Each update it
    /// counts as pressed again (user's check in the original, 2026-10-12:
    /// a held turn key keeps clearing the wall blocks).
    repeat: Option<(Option<KeyCode>, MoveKey)>,
    /// One line per update: `kq8-artifacts/logs/connor.log`.
    pub log: Log,
    last_state: &'static str,
    /// What the last down-pass contact was (`terrain`, a building, or
    /// `none`), to log only when it changes.
    last_down: String,
    /// The frame entity shown now (its children are the model parts; the
    /// shadow reads them, M4 4d-7b-2).
    pub(crate) shown: Option<Entity>,
    /// Drawn the new way too (Animation memory 4f): him, and the rope
    /// model.
    pub(crate) slots: Option<crate::anim_gpu::Slots>,
    rope_slots: Option<crate::anim_gpu::Slots>,
    /// His materials' groups (the same texture and settings) and their
    /// animated copies, shared by both slot sets and the weapon sets.
    groups: std::collections::HashMap<String, Handle<ObjectMaterial>>,
    copies: crate::anim_gpu::Copies,
    /// Sounds his cues started (M3 3h-4), taken by `sound_view`.
    pub sounds: Vec<kq8_core::sound::Start>,
    /// Picks the footstep file (`sound.md` rule 38).
    dice: kq8_core::sound::Dice,
    /// The building his steps sound like (`sound.md` rule 39a).
    step_ground: kq8_core::sound::StepGround,
    /// His play-once movements that ended (plain names), for `getEndLoop`
    /// listeners; taken by `door_view::trap_step` (M3 3i-7).
    pub ended: Vec<String>,
    /// Physical pushables he moved this update (`pushing.md` rule 4):
    /// name and movement; applied by [`push_apply`] (M3 3j-2).
    pub pushed: Vec<kq8_core::connor_mover::PropMove>,
    /// Scripted pushables he pushed this update, whose scripts get `Push`
    /// (`door_view::trap_step`, M3 3j-3).
    pub push_calls: Vec<(String, [f32; 2])>,
    /// Scripted pushables whose script didn't take control: walls for him
    /// from then on (`pushing.md` "Do not reproduce").
    pub not_pushable: Vec<String>,
    /// `handsOff 1` (M3 3k-3, Q89 a stand-in): movement keys and Jump
    /// count as let go.
    pub hands_off: bool,
    /// Scripted turns and walks that ended (M3 3l-2), whose cues
    /// `door_view::trap_step` sends.
    pub auto_ends: Vec<kq8_core::connor_auto::AutoEnd>,
    /// The common replaceable request slot. Retried only at a state-request
    /// boundary, before the proposed new owner is committed.
    pub pending_state: Option<kq8_core::active::Request>,
    /// The Choice state (`characters.md` "Connor's Choice state", Q155),
    /// while he is in it.
    pub choice: Option<kq8_core::choice::Choice>,
    pub(super) forced_choice: Option<kq8_core::choice::ChoiceList>,
    /// The Choice state's script calls (`StartChoice`, `DoChoice`; its
    /// arguments), run by `door_view::trap_step`.
    pub choice_calls: Vec<Vec<String>>,
    /// The death hall's `Tile` state (`tile-puzzle.md`; batch 2, D-4),
    /// while he is in it, and what it asks of the world this update.
    pub tile: Option<tile::TileRun>,
    pub secondary_tile: Option<secondary_tiles::Run>,
    pub secondary_calls: Vec<SecondaryTileCall>,
    pub scales: Option<scales::Scales>,
    pub tile_calls: Vec<TileCall>,
    /// The lit stone changed (rule 10): the new one, for the drawing.
    pub tile_lit_changed: Option<Option<kq8_core::tile_puzzle::Cell>>,
    /// The end of a scripted walk being watched (M3 3n-5, Q98: logs only).
    walk_end: Option<WalkEnd>,
    /// `fighting.md` rules 23, 24, 29 (M5 5c-4): when his last flinch ends
    /// (game time) and when his ouch sound last played.
    flinch_end: f64,
    last_ouch: f64,
    /// The swing playing or waiting for his turn (M5 5c-5, `fighting.md`
    /// rules 39-41).
    pub swing: Option<Swing>,
    /// His swing passed its `Do` cue this update: taken by `door_view`.
    pub do_cues: Vec<String>,
    /// The shot asked or playing (`ranged-weapons.md` rule 20; M5 5f-5).
    pub shot: Option<Shot>,
    /// His swing's target, kept until another pick within reach replaces
    /// it (`ranged-weapons.md` rule 32; M5 5f-7).
    pub melee_target: Option<String>,
    /// His shot's `do` cue passed this update, or a moving shot left
    /// (movement, the phase of the frame, moving): taken by `door_view`.
    pub shot_cues: Vec<(&'static str, f32, bool)>,
    /// `ranged-weapons.md` rule 20 (M5 5f-6): when the next moving shot
    /// may leave (seconds of his updates), and when the run comes back on
    /// after a moving shot made him walk.
    next_moving_shot: f64,
    run_back_at: Option<f64>,
    /// A moving shot's aim point, for `door_view`.
    pub moving_aim: Option<[f32; 3]>,
    /// The hand weapon's movement list in use (`confists.anm`), while one
    /// is ready (M5 5c fix, **stand-in**, Q138): his movements come from
    /// it where it has them.
    pub weapon_set: Option<String>,
    /// The weapon list he is readying or has ready (switched at the click;
    /// `weapon_set` follows when the draw part starts), the switch still
    /// to come (set, list item it waits for), and whether a draw or
    /// put-away is playing (no slot clicks meanwhile: the user's check,
    /// 5d fix 10).
    pub weapon_target: Option<String>,
    pub first_person: bool,
    pending_set: Option<(Option<String>, WeaponMode, usize)>,
    weapon_selection: WeaponSelection,
    readying: bool,
    /// The mode and item of `weapon_target`, and the mode of `weapon_set`,
    /// for the pointer (`ranged-weapons.md` rules 6, 11; M5 5f-3).
    target_mode: WeaponMode,
    ready_item: Option<String>,
    pub set_mode: WeaponMode,
    /// Delete / Alt pressed since the last update: taken by `door_view`
    /// (rule 1).
    pub weapon_keys: Vec<(kq8_core::weapons::Ask, String)>,
    /// The big-swing key (Shift) is held (rule 6's `away2`).
    pub shift_held: bool,
    /// Actual runtime music service, refreshed by the host before dispatch.
    /// Transient: only controls Tile3's documented exit pop scheduling.
    pub(crate) choice_music_available: bool,
    /// A script's walk asked while a script's swap starts: it waits for
    /// the swap's end (Q141, the user's check).
    held_walk: Option<kq8_core::connor_auto::AutoMove>,
    /// The rope state (M6 6a-3, `ropeandhook.md` rules 12-26), run by
    /// `rope_view::rope_step`.
    pub rope: Option<kq8_core::rope::Climb>,
    /// The separate rope model playing (rule 15): its movement and phase
    /// now and after the last update (for drawing), shown frame.
    pub rope_model: Option<(&'static str, f32, f32)>,
    /// His rope-state movements that ended this update, for `rope_step`.
    pub rope_ended: Vec<&'static str>,
    /// He climbed last update (for the log's "frozen" line, rule 22).
    pub rope_was_climbing: bool,
    /// The hammer-throw state (`azriel-hammer.md` rules 2-4; M6 6b-3).
    pub throw: Option<Throw>,
    pub rock: Option<RockThrow>,
    /// His throw's `do` cue passed this update (movement, the cue's
    /// phase): the hammer leaves, taken by `door_view`.
    pub throw_cues: Vec<(&'static str, f32)>,
    /// His throw-state movements that ended this update.
    throw_ended: Vec<&'static str>,
    /// The weapon sets not loaded at start-up (M6 6c-2, `late_set_step`).
    pub late: Option<crate::load::LateSets>,
}

/// Connor's `attackDelay` (`ranged-weapons.md` rule 20: the default 0.5 s;
/// `Connor.kq` gives none): moving shots at most this often, seconds.
pub const MOVING_SHOT_DELAY: f64 = 0.5;

/// Connor's shot (`ranged-weapons.md` rule 20; M5 5f-5).
#[derive(Debug, Clone)]
pub struct Shot {
    /// The ranged list's `attack` (`conscbow.anm/attack`).
    pub movement: &'static str,
    /// The aim point (after the steepness limit).
    pub aim: [f32; 3],
    /// Waiting for the turn (more than 45° off at the click).
    pub waiting: bool,
    /// `attack` started.
    pub started: bool,
}

/// Connor's throw of Azriel's Hammer (`azriel-hammer.md` rules 2-4; M6
/// 6b-3): the hammer list's movements, the aim point, where it stands.
#[derive(Debug, Clone)]
pub struct Throw {
    pub attack: &'static str,
    pub wait: &'static str,
    pub catch: &'static str,
    pub aim: [f32; 3],
    /// The hammer came back (rule 9): `catch` plays next.
    pub back: bool,
    /// His update at the click, for the log's times.
    pub from_update: u64,
}

pub struct RockThrow {
    pub file: String,
    pub aim: [f32; 3],
    throw: &'static str,
    out: Option<&'static str>,
    saved_list: Option<String>,
    saved_mode: WeaponMode,
    saved_projectile: Option<String>,
}

/// One of Connor's swings (M5 5c-5).
#[derive(Debug, Clone)]
pub struct Swing {
    /// The movement as loaded (`confists.anm/attack`).
    pub movement: &'static str,
    /// His target at the swing (`ranged-weapons.md` rule 32: kept from
    /// the last pick within reach), if any.
    pub target: Option<String>,
    pub big: bool,
    /// It waits until his turn toward `point` has 8 updates or fewer to
    /// go (rule 32: the picked thing was more than 45° off).
    pub waiting: bool,
    pub point: [f32; 2],
}

/// The part of Connor's live melee swing that a disk slot must resume.
/// Movement names are resolved against the installed animation list on load.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SavedSwing {
    movement: String,
    target: Option<String>,
    big: bool,
    waiting: bool,
    point: [f32; 2],
    walker_mode: Mode,
    walker_movement: String,
    phase: f32,
    bank: f32,
    fresh: bool,
    auto: Option<kq8_core::connor_auto::AutoMove>,
    wanted: Option<String>,
    transition_waiting: Option<SavedSwingTransition>,
    transition_playing: Option<SavedSwingTransition>,
}

/// A standing ranged attack or its pending turn, resolved from the installed
/// animation list after a disk load. The phase is the cue cursor: restoring
/// after `do` must not release the projectile a second time.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SavedShot {
    movement: String,
    aim: [f32; 3],
    waiting: bool,
    started: bool,
    walker_mode: Mode,
    walker_movement: String,
    phase: f32,
    bank: f32,
    fresh: bool,
    auto: Option<kq8_core::connor_auto::AutoMove>,
    wanted: Option<String>,
    transition_waiting: Option<SavedSwingTransition>,
    transition_playing: Option<SavedSwingTransition>,
}

/// Remaining moving-shot timers on Connor's own 15 Hz update clock. Disk
/// loads start a new clock, so absolute deadlines cannot be stored.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SavedShotTiming {
    next_shot_in: f64,
    run_back_in: Option<f64>,
    run: bool,
}

/// Time until Connor may flinch again and until his next ouch sound may play.
/// Both clocks restart on disk load, so keep only the remaining durations.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SavedHitTiming {
    flinch_in: f64,
    ouch_in: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reaction: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reaction_playing: Option<String>,
    #[serde(default)]
    animation_input_lock: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reaction_pose: Option<SavedControllerPose>,
}

impl SavedHitTiming {
    pub fn has_reaction_pose(&self) -> bool { self.reaction_pose.is_some() }
    pub fn valid(&self) -> bool {
        [self.flinch_in, self.ouch_in]
            .into_iter()
            .all(|t| t.is_finite() && (0.0..=120.0).contains(&t))
            && self.reaction.as_deref().is_none_or(valid_swing_name)
            && self.reaction_playing.as_deref().is_none_or(valid_swing_name)
            && self.reaction_pose.as_ref().is_none_or(|pose| pose.valid() && pose.reaction() == self.reaction.as_deref()
                && pose.reaction_playing() == self.reaction_playing.as_deref() && pose.animation_input_lock() == self.animation_input_lock)
    }
}

impl SavedShotTiming {
    pub fn valid(&self) -> bool {
        self.next_shot_in.is_finite() && (0.0..=60.0).contains(&self.next_shot_in)
            && self.run_back_in.is_none_or(|t| t.is_finite() && (0.0..=60.0).contains(&t))
    }
}

/// A Special list with its current cue position. A tile jump or teleport
/// keeps this movement alongside its puzzle state. Movement names are
/// resolved again from the installed data on load.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SavedSpecial {
    movement: String,
    phase: f32,
    bank: f32,
    fresh: bool,
    steps: Vec<SavedSpecialStep>,
    at: usize,
    auto: Option<kq8_core::connor_auto::AutoMove>,
    wanted: Option<String>,
    transition_waiting: Option<SavedSwingTransition>,
    transition_playing: Option<SavedSwingTransition>,
    death: Option<String>,
}

/// Inventory selection is cleared only by an actual ordinary assignment.
/// Internal list changes do not manufacture that side effect. Legacy Rust
/// slots lack this provenance and retain their previous no-clear behavior.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct WeaponSelection {
    pending_ordinary: bool,
    assigned_ordinary: bool,
}

/// The movement list already in use and the list selected by the player.
/// They differ while an `away` / `out` swap is still playing.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SavedWeaponState {
    weapon_set: Option<String>,
    weapon_target: Option<String>,
    /// A script may change the camera before this controller can select
    /// its next model. Older slots only recorded the camera mode.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    actor_first_person: Option<bool>,
    /// On a mode change an old model or transition may still be playing.
    /// Restore its bank before reconstructing the saved controller.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    first_person_banks: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    third_person_banks: Vec<String>,
    pending_set: Option<(Option<String>, WeaponMode, usize)>,
    #[serde(default)]
    selection: WeaponSelection,
    readying: bool,
    target_mode: WeaponMode,
    ready_item: Option<String>,
    set_mode: WeaponMode,
    held_walk: Option<kq8_core::connor_auto::AutoMove>,
}

/// Animation cues emitted after the world's combat pass. They must be
/// consumed by that pass after a reload, even if the pose is past `do`.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SavedCombatCues {
    melee: Vec<String>,
    shots: Vec<(String, f32, bool)>,
    moving_aim: Option<[f32; 3]>,
}

impl SavedCombatCues {
    pub fn valid(&self) -> bool {
        self.melee.len() <= 32 && self.shots.len() <= 32
            && self.melee.iter().all(|m| valid_swing_name(m))
            && self.shots.iter().all(|(m, phase, _)| valid_swing_name(m) && phase.is_finite() && (0.0..=1.0).contains(phase))
            && self.moving_aim.is_none_or(|p| p.iter().all(|n| n.is_finite()))
            && self.shots.iter().filter(|(_, _, moving)| *moving).count() <= 1
            && self.shots.iter().any(|(_, _, moving)| *moving) == self.moving_aim.is_some()
    }
}

impl SavedWeaponState {
    pub fn actor_first_person(&self, camera: bool) -> bool {
        self.actor_first_person.unwrap_or(camera)
    }

    pub fn first_person_banks(&self) -> &[String] {
        &self.first_person_banks
    }
    pub fn third_person_banks(&self) -> &[String] { &self.third_person_banks }

    pub fn swapping(&self) -> bool { self.readying }
    pub fn retains_drawn_list(&self) -> bool {
        self.weapon_set.is_some() && self.weapon_set == self.weapon_target
            && self.set_mode != WeaponMode::None && self.set_mode == self.target_mode && self.ready_item.is_some()
            && !self.readying && self.pending_set.is_none() && self.held_walk.is_none()
    }

    pub fn matches_ready(&self, item: Option<&str>, mode: WeaponMode) -> bool {
        self.ready_item.as_deref() == item && self.target_mode == mode
            || self.readying && self.set_mode == mode
    }

    pub fn matches_list(&self, list: Option<&str>) -> bool {
        self.weapon_target.as_deref() == list || self.readying && self.weapon_set.as_deref() == list
    }

    pub fn valid(&self, special: Option<&SavedSpecial>) -> bool {
        let name = |value: &Option<String>| value.as_ref().is_none_or(|s| valid_swing_name(s));
        if !name(&self.weapon_set) || !name(&self.weapon_target) || !name(&self.ready_item) {
            return false;
        }
        if self.first_person_banks.len() > 64 || self.first_person_banks.iter().any(|file| !valid_swing_name(file)) {
            return false;
        }
        if self.third_person_banks.len() > 256 || self.third_person_banks.iter().any(|file| !valid_swing_name(file)) { return false; }
        if self.readying && special.is_none() {
            return false;
        }
        if self.held_walk.is_some() && !self.readying {
            return false;
        }
        if self.selection.pending_ordinary && self.pending_set.is_none() {
            return false;
        }
        if let Some((set, mode, at)) = &self.pending_set {
            if !self.readying || !name(set) || set != &self.weapon_target || mode != &self.target_mode
                || !special.is_some_and(|s| *at > s.at && *at <= s.steps.len()) {
                return false;
            }
        }
        self.held_walk.as_ref().is_none_or(|auto| {
            use kq8_core::connor_auto::AutoPhase;
            auto.target.iter().all(|n| n.is_finite())
                && auto.turn_updates < u32::MAX / 2
                && auto.cue.as_ref().is_none_or(|cue| [cue.who.as_str(), cue.c.as_str(), cue.d.as_str()].into_iter().all(valid_swing_name))
                && match auto.phase {
                    AutoPhase::Turning => true,
                    AutoPhase::Walking { from, distance } => from.iter().all(|n| n.is_finite()) && distance.is_finite(),
                }
        })
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
enum SavedSpecialStep {
    Play(String, String),
    Kill,
    Inv(String),
    Note(String),
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
struct SavedSwingTransition {
    from: f32,
    to: String,
    to_phase: f32,
    via: String,
}

impl SavedSwingTransition {
    fn take(t: kq8_core::connor::Transition) -> Self {
        Self { from: t.from, to: t.to.into(), to_phase: t.to_phase, via: t.via.into() }
    }

    fn valid(&self) -> bool {
        self.from.is_finite() && self.to_phase.is_finite() && valid_swing_name(&self.to) && valid_swing_name(&self.via)
    }
}

fn valid_swing_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= 256 && !name.chars().any(char::is_control)
}

impl SavedSwing {
    pub fn valid(&self) -> bool {
        valid_swing_name(&self.movement) && valid_swing_name(&self.walker_movement)
            && self.target.as_ref().is_none_or(|name| valid_swing_name(name))
            && matches!(self.walker_mode, Mode::Free | Mode::Special)
            && self.waiting == (self.walker_mode == Mode::Free)
            && (self.waiting || self.walker_movement.eq_ignore_ascii_case(&self.movement))
            && self.point.iter().all(|p| p.is_finite())
            && self.phase.is_finite() && (0.0..=1.0).contains(&self.phase) && self.bank.is_finite()
            && self.wanted.as_ref().is_none_or(|name| valid_swing_name(name))
            && [self.transition_waiting.as_ref(), self.transition_playing.as_ref()].into_iter().flatten().all(SavedSwingTransition::valid)
            && self.auto.as_ref().is_none_or(|auto| {
                use kq8_core::connor_auto::AutoPhase;
                auto.target.iter().all(|n| n.is_finite())
                    && auto.turn_updates < u32::MAX / 2
                    && auto.cue.as_ref().is_none_or(|cue| [cue.who.as_str(), cue.c.as_str(), cue.d.as_str()].into_iter().all(valid_swing_name))
                    && match auto.phase {
                        AutoPhase::Turning => true,
                        AutoPhase::Walking { from, distance } => from.iter().all(|n| n.is_finite()) && distance.is_finite(),
                    }
            })
    }
}

impl SavedShot {
    pub fn valid(&self) -> bool {
        valid_swing_name(&self.movement) && valid_swing_name(&self.walker_movement)
            && self.aim.iter().all(|p| p.is_finite())
            && self.waiting != self.started
            && matches!(self.walker_mode, Mode::Free | Mode::Special)
            && (!self.waiting || self.walker_mode == Mode::Free)
            && (self.waiting || self.walker_mode == Mode::Free
                || self.walker_movement.eq_ignore_ascii_case(&self.movement))
            && (!self.waiting || self.auto.as_ref().is_some_and(|auto| auto.target == [self.aim[0], self.aim[1]]))
            && self.phase.is_finite() && (0.0..=1.0).contains(&self.phase) && self.bank.is_finite()
            && self.wanted.as_ref().is_none_or(|name| valid_swing_name(name))
            && [self.transition_waiting.as_ref(), self.transition_playing.as_ref()].into_iter().flatten().all(SavedSwingTransition::valid)
            && self.auto.as_ref().is_none_or(|auto| {
                use kq8_core::connor_auto::AutoPhase;
                auto.target.iter().all(|n| n.is_finite())
                    && auto.turn_updates < u32::MAX / 2
                    && auto.cue.as_ref().is_none_or(|cue| [cue.who.as_str(), cue.c.as_str(), cue.d.as_str()].into_iter().all(valid_swing_name))
                    && match auto.phase {
                        AutoPhase::Turning => true,
                        AutoPhase::Walking { from, distance } => from.iter().all(|n| n.is_finite()) && distance.is_finite(),
                    }
            })
    }
}

impl SavedSpecial {
    /// Hit deaths already carry their final movement and a terminal Kill.
    /// This also identifies old slots that predate the explicit world flag.
    pub fn combat_death(&self) -> bool {
        matches!(self.steps.last(), Some(SavedSpecialStep::Kill))
            && self.steps.iter().rev().find_map(|step| match step {
                SavedSpecialStep::Play(name, _) => Some(name), _ => None,
            }).zip(self.death.as_ref()).is_some_and(|(last, death)| last.eq_ignore_ascii_case(death))
    }

    pub fn valid(&self) -> bool {
        valid_swing_name(&self.movement)
            && self.phase.is_finite() && (0.0..=1.0).contains(&self.phase) && self.bank.is_finite()
            && (1..=128).contains(&self.steps.len()) && self.at < self.steps.len()
            && matches!(&self.steps[self.at], SavedSpecialStep::Play(name, _) if
                name.eq_ignore_ascii_case(&self.movement) || (self.movement.contains('/')
                    && self.wanted.as_deref() == Some(name.as_str())
                    && kq8_core::connor::plain_movement_name(&self.movement).eq_ignore_ascii_case(name)))
            && self.steps.iter().all(|step| match step {
                SavedSpecialStep::Play(name, written) => valid_swing_name(name) && valid_swing_name(written),
                SavedSpecialStep::Inv(item) => valid_swing_name(item),
                SavedSpecialStep::Note(note) => note.len() <= 1024 && !note.chars().any(char::is_control),
                SavedSpecialStep::Kill => true,
            })
            && self.wanted.as_ref().is_none_or(|name| valid_swing_name(name))
            && self.death.as_ref().is_none_or(|name| valid_swing_name(name))
            && [self.transition_waiting.as_ref(), self.transition_playing.as_ref()].into_iter().flatten().all(SavedSwingTransition::valid)
            && self.auto.as_ref().is_none_or(|auto| {
                use kq8_core::connor_auto::AutoPhase;
                auto.target.iter().all(|n| n.is_finite())
                    && auto.turn_updates < u32::MAX / 2
                    && auto.cue.as_ref().is_none_or(|cue| [cue.who.as_str(), cue.c.as_str(), cue.d.as_str()].into_iter().all(valid_swing_name))
                    && match auto.phase {
                        AutoPhase::Turning => true,
                        AutoPhase::Walking { from, distance } => from.iter().all(|n| n.is_finite()) && distance.is_finite(),
                    }
            })
    }
}

/// A real Die controller can own a previous uninterruptible animation
/// while the new death movement waits. Save both through the shared pose.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SavedCombatDeath {
    final_movement: String,
    pose: SavedControllerPose,
}

impl SavedCombatDeath {
    pub fn valid(&self) -> bool {
        self.pose.valid() && self.pose.animation_input_lock()
            && ["die", "projdie", "firedie", "icedie"].iter().any(|name|
                kq8_core::connor::plain_movement_name(&self.final_movement).eq_ignore_ascii_case(name))
            && valid_swing_name(&self.final_movement)
    }
}

impl ConnorSim {
    pub fn saved_combat_death(&self) -> Option<SavedCombatDeath> {
        if self.walker.mode != Mode::CombatDie { return None; }
        Some(SavedCombatDeath { final_movement: self.walker.death?.into(), pose: self.capture_controller_pose() })
    }

    pub fn restore_combat_death(&mut self, saved: &SavedCombatDeath) -> Result<(), String> {
        if !saved.valid() { return Err("invalid saved Die pose".into()); }
        let final_movement = self.drawn(&saved.final_movement)
            .ok_or_else(|| format!("missing saved death movement {}", saved.final_movement))?.name;
        self.restore_controller_pose(&saved.pose, Mode::CombatDie, "combat Die")?;
        self.walker.death = Some(final_movement);
        Ok(())
    }
    pub fn saved_combat_cues(&self) -> Option<SavedCombatCues> {
        let saved = SavedCombatCues {
            melee: self.do_cues.clone(),
            shots: self.shot_cues.iter().map(|(name, phase, moving)| ((*name).into(), *phase, *moving)).collect(),
            moving_aim: self.moving_aim,
        };
        saved.valid().then_some(saved)
    }

    pub fn restore_combat_cues(&mut self, saved: &SavedCombatCues) -> Result<(), String> {
        if !saved.valid() { return Err("invalid pending combat cues".into()); }
        let shots = saved.shots.iter().map(|(name, phase, moving)| {
            let found = self.saved_movement_name(name)
                .ok_or_else(|| format!("pending shot movement '{name}' is missing from the installed game data"))?;
            Ok((found, *phase, *moving))
        }).collect::<Result<Vec<_>, String>>()?;
        self.do_cues.clone_from(&saved.melee);
        self.shot_cues = shots;
        self.moving_aim = saved.moving_aim;
        Ok(())
    }

    pub fn saved_weapon_state(&self, special: Option<&SavedSpecial>) -> Option<SavedWeaponState> {
        let first_person_banks: std::collections::BTreeSet<_> = self.movements.iter()
            .filter(|movement| movement.first_person)
            .filter_map(|movement| movement.name.split_once('/').map(|(bank, _)| bank))
            .collect();
        let saved = SavedWeaponState {
            weapon_set: self.weapon_set.clone(), weapon_target: self.weapon_target.clone(),
            actor_first_person: Some(self.first_person),
            first_person_banks: first_person_banks.into_iter().map(str::to_owned).collect(),
            third_person_banks: self.movements.iter().filter(|m| !m.first_person)
                .filter_map(|m| m.name.split_once('/').map(|(bank, _)| bank.to_string()))
                .collect::<std::collections::BTreeSet<_>>().into_iter().collect(),
            pending_set: self.pending_set.clone(), readying: self.readying,
            selection: self.weapon_selection,
            target_mode: self.target_mode, ready_item: self.ready_item.clone(),
            set_mode: self.set_mode, held_walk: self.held_walk.clone(),
        };
        saved.valid(special).then_some(saved)
    }

    pub fn restore_weapon_state(&mut self, saved: &SavedWeaponState, special: Option<&SavedSpecial>) -> Result<(), String> {
        if !saved.valid(special) { return Err("invalid Connor weapon checkpoint".into()); }
        for list in [saved.weapon_set.as_deref(), saved.weapon_target.as_deref()].into_iter().flatten() {
            let prefix = format!("{list}/").to_ascii_lowercase();
            if !self.movements.iter().any(|m| m.name.to_ascii_lowercase().starts_with(&prefix)) {
                return Err(format!("weapon movement list '{list}' is missing from the installed game data"));
            }
        }
        self.weapon_set.clone_from(&saved.weapon_set);
        self.weapon_target.clone_from(&saved.weapon_target);
        self.pending_set.clone_from(&saved.pending_set);
        self.weapon_selection = saved.selection;
        self.readying = saved.readying;
        self.walker.restore_swap_owner(saved.readying);
        self.target_mode = saved.target_mode;
        self.ready_item.clone_from(&saved.ready_item);
        self.set_mode = saved.set_mode;
        self.held_walk.clone_from(&saved.held_walk);
        self.walker.hand_mode = if self.set_mode == WeaponMode::None { kq8_core::connor::EMPTY_HANDS } else { self.set_mode.number() };
        Ok(())
    }

    pub fn saved_hit_timing(&self) -> Option<SavedHitTiming> {
        use kq8_core::fight::{FLINCH_PAUSE, OUCH_EVERY};
        let now = self.clock();
        let saved = SavedHitTiming {
            flinch_in: (self.flinch_end + FLINCH_PAUSE - now).max(0.0),
            ouch_in: (self.last_ouch + OUCH_EVERY - now).max(0.0),
            reaction: self.walker.reaction.map(str::to_owned),
            reaction_playing: self.walker.reaction_playing.map(str::to_owned),
            animation_input_lock: self.walker.animation_input_lock,
            reaction_pose: ((self.walker.reaction.is_some() || self.walker.reaction_playing.is_some() || self.walker.animation_input_lock)
                && self.walker.mode == Mode::Free && self.choice.is_none()).then(|| self.capture_controller_pose()),
        };
        saved.valid().then_some(saved)
    }

    pub fn restore_hit_timing(&mut self, saved: &SavedHitTiming) -> Result<(), String> {
        use kq8_core::fight::{FLINCH_PAUSE, OUCH_EVERY};
        if !saved.valid() { return Err("invalid Connor hit timing checkpoint".into()); }
        let reaction = saved.reaction.as_deref().map(|name| find(&self.movements,self.weapon_set.as_deref(),name).map(|m| m.name)
            .ok_or_else(|| format!("saved reaction '{name}' is absent"))).transpose()?;
        let reaction_playing = saved.reaction_playing.as_deref().map(|name| find(&self.movements,self.weapon_set.as_deref(),name).map(|m| m.name)
            .ok_or_else(|| format!("saved playing reaction '{name}' is absent"))).transpose()?;
        if let Some(pose) = &saved.reaction_pose { self.restore_controller_pose(pose,Mode::Free,"reaction")?; }
        self.walker.reaction = reaction;
        self.walker.reaction_playing = reaction_playing;
        self.walker.animation_input_lock = saved.animation_input_lock;
        let now = self.clock();
        self.flinch_end = now + saved.flinch_in - FLINCH_PAUSE;
        self.last_ouch = now + saved.ouch_in - OUCH_EVERY;
        Ok(())
    }

    pub fn saved_shot_timing(&self) -> Option<SavedShotTiming> {
        let now = self.clock();
        let saved = SavedShotTiming {
            next_shot_in: (self.next_moving_shot - now).max(0.0),
            run_back_in: self.run_back_at.map(|at| (at - now).max(0.0)),
            run: self.intent.run,
        };
        saved.valid().then_some(saved)
    }

    pub fn restore_shot_timing(&mut self, saved: &SavedShotTiming) -> Result<(), String> {
        if !saved.valid() { return Err("invalid moving-shot timing checkpoint".into()); }
        let now = self.clock();
        self.next_moving_shot = now + saved.next_shot_in;
        self.run_back_at = saved.run_back_in.map(|t| now + t);
        self.intent.run = saved.run;
        Ok(())
    }

    pub fn saved_special(&self) -> Option<SavedSpecial> {
        use kq8_core::connor::SpecialStep;
        let walker = &self.walker;
        if walker.mode != Mode::Special || self.swing.is_some() || self.shot.is_some()
            || self.throw.is_some() || self.rock.is_some() || self.rope.is_some() {
            return None;
        }
        let steps = walker.special.iter().map(|step| match step {
            SpecialStep::Play(name, written) => SavedSpecialStep::Play((*name).into(), written.clone()),
            SpecialStep::Kill => SavedSpecialStep::Kill,
            SpecialStep::Inv(item) => SavedSpecialStep::Inv(item.clone()),
            SpecialStep::Note(note) => SavedSpecialStep::Note(note.clone()),
        }).collect();
        let saved = SavedSpecial {
            movement: walker.movement.into(), phase: walker.phase, bank: walker.bank,
            fresh: walker.fresh, steps, at: walker.special_at, auto: walker.auto.clone(),
            wanted: walker.wanted.map(str::to_owned),
            transition_waiting: walker.waiting.map(SavedSwingTransition::take),
            transition_playing: walker.playing.map(SavedSwingTransition::take),
            death: walker.death.map(str::to_owned),
        };
        saved.valid().then_some(saved)
    }

    pub fn restore_special(&mut self, saved: &SavedSpecial) -> Result<(), String> {
        use kq8_core::connor::SpecialStep;
        if !saved.valid() { return Err("invalid Special movement checkpoint".into()); }
        let resolve = |name: &str| self.saved_movement_name(name)
            .ok_or_else(|| format!("Special movement '{name}' is missing from the installed game data"));
        let movement = resolve(&saved.movement)?;
        let steps = saved.steps.iter().map(|step| match step {
            SavedSpecialStep::Play(name, written) => Ok(SpecialStep::Play(resolve(name)?, written.clone())),
            SavedSpecialStep::Kill => Ok(SpecialStep::Kill),
            SavedSpecialStep::Inv(item) => Ok(SpecialStep::Inv(item.clone())),
            SavedSpecialStep::Note(note) => Ok(SpecialStep::Note(note.clone())),
        }).collect::<Result<Vec<_>, String>>()?;
        let wanted = saved.wanted.as_deref().map(&resolve).transpose()?;
        let death = saved.death.as_deref().map(&resolve).transpose()?;
        let transition = |t: &SavedSwingTransition| -> Result<kq8_core::connor::Transition, String> {
            Ok(kq8_core::connor::Transition { from: t.from, to: resolve(&t.to)?, to_phase: t.to_phase, via: resolve(&t.via)? })
        };
        let waiting = saved.transition_waiting.as_ref().map(&transition).transpose()?;
        let playing = saved.transition_playing.as_ref().map(&transition).transpose()?;
        let legacy_death = saved.combat_death();
        self.walker.mode = if legacy_death { Mode::CombatDie } else { Mode::Special };
        self.walker.special = if legacy_death { Vec::new() } else { steps };
        self.walker.special_at = saved.at;
        self.walker.movement = movement;
        self.walker.phase = saved.phase;
        self.walker.bank = saved.bank;
        self.walker.fresh = saved.fresh;
        self.walker.auto = saved.auto.clone();
        self.walker.wanted = wanted;
        self.walker.waiting = waiting;
        self.walker.playing = playing;
        self.walker.death = death;
        self.walker.restore_swap_owner(self.readying && !legacy_death);
        if legacy_death { self.walker.animation_input_lock = true; }
        self.redraw_from_walker();
        Ok(())
    }

    pub fn saved_shot(&self) -> Option<SavedShot> {
        let shot = self.shot.as_ref()?;
        let walker = &self.walker;
        let saved = SavedShot {
            movement: shot.movement.into(), aim: shot.aim, waiting: shot.waiting, started: shot.started,
            walker_mode: walker.mode, walker_movement: walker.movement.into(), phase: walker.phase,
            bank: walker.bank, fresh: walker.fresh, auto: walker.auto.clone(),
            wanted: walker.wanted.map(str::to_owned),
            transition_waiting: walker.waiting.map(SavedSwingTransition::take),
            transition_playing: walker.playing.map(SavedSwingTransition::take),
        };
        saved.valid().then_some(saved)
    }

    pub fn restore_shot(&mut self, saved: &SavedShot) -> Result<(), String> {
        if !saved.valid() { return Err("invalid ranged shot checkpoint".into()); }
        let resolve = |name: &str| self.saved_movement_name(name)
            .ok_or_else(|| format!("ranged shot movement '{name}' is missing from the installed game data"));
        let movement = resolve(&saved.movement)?;
        let walker_movement = resolve(&saved.walker_movement)?;
        let wanted = saved.wanted.as_deref().map(&resolve).transpose()?;
        let transition = |t: &SavedSwingTransition| -> Result<kq8_core::connor::Transition, String> {
            Ok(kq8_core::connor::Transition { from: t.from, to: resolve(&t.to)?, to_phase: t.to_phase, via: resolve(&t.via)? })
        };
        let waiting = saved.transition_waiting.as_ref().map(&transition).transpose()?;
        let playing = saved.transition_playing.as_ref().map(&transition).transpose()?;
        if saved.walker_mode == Mode::Special {
            self.walker.start_special(vec![kq8_core::connor::SpecialStep::Play(movement, "attack".into())]);
        }
        self.walker.mode = saved.walker_mode;
        self.walker.movement = walker_movement;
        self.walker.phase = saved.phase;
        self.walker.bank = saved.bank;
        self.walker.fresh = saved.fresh;
        self.walker.auto = saved.auto.clone();
        self.walker.wanted = wanted;
        self.walker.waiting = waiting;
        self.walker.playing = playing;
        self.shot = Some(Shot { movement, aim: saved.aim, waiting: saved.waiting, started: saved.started });
        self.redraw_from_walker();
        Ok(())
    }

    pub fn saved_swing(&self) -> Option<SavedSwing> {
        let swing = self.swing.as_ref()?;
        let walker = &self.walker;
        let saved = SavedSwing {
            movement: swing.movement.into(), target: swing.target.clone(), big: swing.big,
            waiting: swing.waiting, point: swing.point, walker_mode: walker.mode,
            walker_movement: walker.movement.into(), phase: walker.phase, bank: walker.bank,
            fresh: walker.fresh, auto: walker.auto.clone(), wanted: walker.wanted.map(str::to_owned),
            transition_waiting: walker.waiting.map(SavedSwingTransition::take),
            transition_playing: walker.playing.map(SavedSwingTransition::take),
        };
        saved.valid().then_some(saved)
    }

    pub fn restore_swing(&mut self, saved: &SavedSwing) -> Result<(), String> {
        if !saved.valid() { return Err("invalid melee swing checkpoint".into()); }
        let resolve = |name: &str| self.saved_movement_name(name)
            .ok_or_else(|| format!("melee swing movement '{name}' is missing from the installed game data"));
        let movement = resolve(&saved.movement)?;
        let walker_movement = resolve(&saved.walker_movement)?;
        let wanted = saved.wanted.as_deref().map(&resolve).transpose()?;
        let transition = |t: &SavedSwingTransition| -> Result<kq8_core::connor::Transition, String> {
            Ok(kq8_core::connor::Transition { from: t.from, to: resolve(&t.to)?, to_phase: t.to_phase, via: resolve(&t.via)? })
        };
        let waiting = saved.transition_waiting.as_ref().map(&transition).transpose()?;
        let playing = saved.transition_playing.as_ref().map(&transition).transpose()?;
        if saved.walker_mode == Mode::Special {
            self.walker.start_special(vec![kq8_core::connor::SpecialStep::Play(movement, kq8_core::connor::plain_movement_name(movement).into())]);
        }
        self.walker.mode = saved.walker_mode;
        self.walker.movement = walker_movement;
        self.walker.phase = saved.phase;
        self.walker.bank = saved.bank;
        self.walker.fresh = saved.fresh;
        self.walker.auto = saved.auto.clone();
        self.walker.wanted = wanted;
        self.walker.waiting = waiting;
        self.walker.playing = playing;
        self.swing = Some(Swing { movement, target: saved.target.clone(), big: saved.big, waiting: saved.waiting, point: saved.point });
        self.melee_target.clone_from(&saved.target);
        self.redraw_from_walker();
        Ok(())
    }
}

/// `ranged-weapons.md` rule 32: a waiting swing starts when the turn has
/// this many updates or fewer to go.
pub const SWING_TURN_UPDATES: f32 = 8.0;

/// Q98 (M3 3n-5, logs only): from the update a scripted walk ends until
/// its stop transition has ended, what he did.
struct WalkEnd {
    update: u64,
    at: [f32; 3],
    heading: f32,
    /// The stop transition seen playing, and the updates it played in.
    via: Option<&'static str>,
    first: u64,
    last: u64,
    /// Flat distance along his path since the walk ended, and while the
    /// transition played.
    path: f32,
    via_path: f32,
    via_from: [f32; 3],
    previous: [f32; 3],
}

/// Each building's `footsoundType` by lower-case name (`sound.md` rule 39).
#[derive(Resource, Default)]
pub struct FootSounds(pub std::collections::BTreeMap<String, Option<i64>>);

/// A movement by the name the walker knows it by: with a hand weapon
/// ready (`set`, its list file) the weapon's own version first
/// (`confists.anm/stop` for `stop`), else his own (M5 5c fix,
/// **stand-in**, Q138).
fn find<'a>(movements: &'a [DrawnMovement], set: Option<&str>, name: &str) -> Option<&'a DrawnMovement> {
    if let Some(file) = set.filter(|_| !name.contains('/')) {
        let wanted = kq8_core::connor::special_movement_name(file, name);
        if let Some(movement) = movements.iter().find(|m| m.name.eq_ignore_ascii_case(&wanted)) {
            return Some(movement);
        }
        // A loaded first-person list replaces the actor's ordinary list.
        // A missing action cannot be drawn using the full third-person body.
        if movements.iter().any(|m| m.first_person && m.name.split_once('/')
            .is_some_and(|(bank, _)| bank.eq_ignore_ascii_case(file))) {
            return None;
        }
    }
    movements.iter().find(|m| m.name.eq_ignore_ascii_case(name) || m.qualified.eq_ignore_ascii_case(name))
}

/// A movement a script's Special list names without an `AnimList`: as
/// [`find`]; when neither the weapon's list nor his own has it (Swamp's
/// Henchman killed with a weapon that has no `kill2`), the first other
/// weapon's version. That last part is ours, not the original's: without it
/// the scene's cameras would film Connor standing still.
fn find_scripted<'a>(movements: &'a [DrawnMovement], set: Option<&str>, name: &str) -> Option<&'a DrawnMovement> {
    find(movements, set, name).or_else(|| movements.iter().find(|m| !m.first_person
        && m.name.contains('/') && kq8_core::connor::plain_movement_name(m.name).eq_ignore_ascii_case(name)))
}

impl ConnorSim {
    fn saved_movement_name(&self, name: &str) -> Option<&'static str> {
        let movement = self.drawn(name)?;
        // Preserve an explicitly named old model through a mode change.
        // Its plain action could now belong to a different weapon or view.
        Some(if name.contains('/') { movement.qualified } else { kq8_core::connor::plain_movement_name(movement.name) })
    }

    fn bank_after_toggle(&self, w: &kq8_core::active::WorldState) -> Option<String> {
        w.equipped_weapon_bank(!self.first_person, self.set_mode)
    }

    pub(crate) fn refresh_perspective(&mut self, w: &kq8_core::active::WorldState) -> Option<String> {
        if self.first_person == w.first_person { return None; }
        w.connor_fight.as_ref()?;
        let next = self.bank_after_toggle(w);
        if next.is_none() && (w.first_person || self.set_mode != WeaponMode::None) { return None; }
        let action = kq8_core::connor::plain_movement_name(self.walker.movement);
        if let Some(bank) = &next {
            let wanted = kq8_core::connor::special_movement_name(bank, action);
            if !self.movements.iter().any(|m| m.qualified.eq_ignore_ascii_case(&wanted)) { return None; }
        }
        let old = self.drawn(self.walker.movement)?.qualified;
        let target = w.equipped_weapon_bank(!self.first_person, self.target_mode);
        if let Some((file, mode, at)) = &mut self.pending_set {
            let mapped = w.equipped_weapon_bank(!self.first_person, *mode);
            // The swap controller queued its next clip when the player chose
            // the weapon. It has not started; resolve it in the new bank.
            if let Some(kq8_core::connor::SpecialStep::Play(movement, _)) = self.walker.special.get_mut(*at) {
                let plain = kq8_core::connor::plain_movement_name(movement);
                *movement = find(&self.movements, mapped.as_deref(), plain)?.name;
            }
            *file = mapped;
        }
        self.first_person = w.first_person;
        self.weapon_set = next;
        self.weapon_target = target;
        self.ready_item = w.weapon_item(self.target_mode);
        let movements = &self.movements;
        let bank = self.weapon_set.as_deref();
        let loops = |n: &str| find(movements, bank, n).map(|m| &m.movement_loop);
        self.walker.animation_input_lock = false;
        let notes = self.walker.rerequest_view(old, action, &loops);
        let selected_attack = |movement: &'static str, waiting: bool| {
            if waiting {
                find(movements, bank, kq8_core::connor::plain_movement_name(movement)).map_or(movement, |m| m.name)
            } else if movement.eq_ignore_ascii_case(old) {
                self.walker.movement
            } else {
                movement
            }
        };
        if let Some(swing) = &mut self.swing { swing.movement = selected_attack(swing.movement, swing.waiting); }
        if let Some(shot) = &mut self.shot { shot.movement = selected_attack(shot.movement, shot.waiting); }
        self.redraw_from_walker();
        Some(format!("first person {}: bank {:?}; re-request {action} from {old}: {}",
            self.first_person,self.weapon_set,notes.join("; ")))
    }

    pub(crate) fn target_matches(&self, list: &Option<String>, item: Option<&str>) -> bool {
        self.weapon_target == *list && self.ready_item.as_deref() == item
    }

    fn movement_loop(&self, name: &str) -> Option<&MovementLoop> {
        self.drawn(name).map(|m| &m.movement_loop)
    }

    /// See [`find`].
    fn drawn(&self, name: &str) -> Option<&DrawnMovement> {
        find(&self.movements, self.weapon_set.as_deref(), name)
    }
}

#[derive(Component)]
pub struct ConnorBody;

/// `--lift N`: lift Connor this much once at the start (a test, like G/B).
#[derive(Resource)]
pub struct StartLift(pub Option<f32>);

/// `--hold F,T,R[,N]`: a test that holds this intent (forward, turn, run
/// 0/1) instead of the keys; with N, only for the first N updates, then
/// forward and turn are let go (run stays as it was).
#[derive(Resource)]
pub struct HoldIntent(pub Vec<([i8; 3], u64, Option<u64>)>);

/// Scripted holds use game ticks, including catch-up ticks after loading.
/// Run before door_step copies Connor's backward key for enemy hit tests.
pub fn test_hold_step(sim: Option<ResMut<ConnorSim>>, hold: Res<HoldIntent>, shared: Res<Shared>) {
    let Some(mut sim) = sim else { return; };
    apply_test_hold(&mut sim, &hold, &shared);
}

fn apply_test_hold(sim: &mut ConnorSim, hold: &HoldIntent, shared: &Shared) {
    let Some(&([forward, turn, run], _, _)) = hold.0.iter()
        .find(|(_, from, until)| sim.updates >= *from && until.is_none_or(|end| sim.updates < end))
    else {
        if sim.hold_turn_down != 0 {
            let was = std::mem::replace(&mut sim.hold_turn_down, 0);
            turn_key_event(sim, was, false, "test --hold", shared);
            sim.intent.turn = sim.turn_keys.turn;
        }
        return;
    };
    sim.intent.forward = forward;
    if turn != sim.hold_turn_down {
        let was = std::mem::replace(&mut sim.hold_turn_down, turn);
        if was != 0 { turn_key_event(sim, was, false, "test --hold", shared); }
        if turn != 0 { turn_key_event(sim, turn, true, "test --hold", shared); }
    }
    sim.intent.turn = sim.turn_keys.turn;
    // Set the run switch only once, so later scripts can change it.
    if !sim.hold_run_set {
        sim.hold_run_set = true;
        sim.intent.run = run != 0;
    }
}

/// `--jump N` (repeatable): a test that presses Jump once, before update
/// N + 1, for each N given.
#[derive(Resource)]
pub struct JumpAt(pub Vec<u64>);

/// `--turn N[,T]`: a test that presses a turn key (T = 1 left, the
/// default, or −1 right) before update N + 1 and holds it from then on
/// (with `--hold`, on top of its intent).
#[derive(Resource)]
pub struct TurnAt(pub Option<(u64, i8)>);

/// `--at X,Y,H`: a test that starts Connor on the ground at X, Y facing
/// heading H (radians) instead of where the world script puts him.
#[derive(Resource)]
pub struct StartAt(pub Option<[f32; 3]>);

/// Bevy key for a key name in a `.sae` file. Only the names Connor's
/// movement uses so far, plus letters and function keys.
pub(crate) fn key_code(name: &str) -> Option<KeyCode> {
    let word=match name {"pageup"=>"prior","pagedown"=>"next",other=>other};
    kq8_core::keyboard_menu::virtual_key(word).and_then(crate::keyboard_input::physical)
}

/// An animation's loop data (the movements add speed, flags, transitions).
fn animation_loop(a: &crate::load::Animation) -> MovementLoop {
    MovementLoop { duration: a.duration, step_sum: a.step_sum, frames: a.frame_count, frame_steps: a.frame_steps.clone(), first_in_file: a.first_in_file, ..Default::default() }
}

/// A movement drawn with its animation's loop, frames and parts.
#[allow(clippy::type_complexity)]
fn drawn_movement(m: &crate::load::ConnorMovement, loops: &[MovementLoop], frames: &[usize], parts: &[Vec<kq8_data::shape::FrameParts>], anims: &[usize], base_list: &str) -> DrawnMovement {
    DrawnMovement {
        name: m.name,
        qualified: if m.name.contains('/') { m.name } else {
            kq8_core::connor::intern(&kq8_core::connor::special_movement_name(base_list, m.name))
        },
        first_person: m.first_person,
        anim: anims.get(m.animation).copied().unwrap_or(usize::MAX),
        movement_loop: MovementLoop {
            speed: m.speed,
            start: m.start,
            repeat: m.repeat,
            cut_short: m.cut_short,
            transitions: m.transitions.clone(),
            cues: m.cues.clone(),
            ..loops[m.animation].clone()
        },
        frames: frames[m.animation],
        parts: parts[m.animation].clone(),
    }
}

/// One animation's materials: one per look (its texture file and own
/// picture go to `all_materials`, the face's to `face`; the drawing uses
/// their animated copies, `share_copies`). With `record`, also the first
/// frame's smooth normals (for the light log, M1 5b), built from its model.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn animation_materials(
    anim: crate::load::Animation,
    lip_base: Option<&str>,
    materials: &mut Assets<ObjectMaterial>,
    light: &ObjectLight,
    images: &mut Assets<Image>,
    face: &mut Vec<Handle<ObjectMaterial>>,
    all_materials: &mut Vec<(Handle<ObjectMaterial>, String, Option<Handle<Image>>)>,
    record: bool,
) -> (Option<Vec<Vec3>>, Vec<(i32, Handle<ObjectMaterial>)>) {
    let looks: Vec<(i32, Handle<ObjectMaterial>, crate::load::Shading)> = anim
        .looks
        .into_iter()
        .map(|(m, look, l)| {
            // The look's name is where it was found (`vol:…/CF0.BMP`).
            let file = |name: &str| name.rsplit(['/', '\\']).next().unwrap_or(name).to_string();
            let is_face = matches!(&look, crate::load::Look::Texture { name, .. } if lip_base.is_some_and(|b| b.eq_ignore_ascii_case(&file(name))));
            let texture = match &look {
                crate::load::Look::Texture { name, .. } => file(name).to_ascii_lowercase(),
                _ => String::new(),
            };
            let handle = materials.add(object_material(look, l, light, images));
            all_materials.push((handle.clone(), texture, materials.get(&handle).and_then(|m| m.texture.clone())));
            if is_face {
                face.push(handle.clone());
            }
            (m, handle, l)
        })
        .collect();
    let first = record.then(|| {
        let triangles = anim.source.as_ref().map(|s| s.shape.geometry(s.first).triangles).unwrap_or_default();
        let mut by_material: std::collections::BTreeMap<i32, Vec<kq8_data::shape::Triangle>> = Default::default();
        for t in triangles {
            by_material.entry(t.material).or_default().push(t);
        }
        by_material
            .into_iter()
            .filter_map(|(m, triangles)| looks.iter().find(|(i, _, _)| *i == m).map(|(_, _, shading)| crate::object_light::smooth_normals(&triangles, shading.lighting)))
            .flatten()
            .collect()
    });
    let by_index = looks.iter().map(|(m, h, _)| (*m, h.clone())).collect();
    (first, by_index)
}

/// Step 4f: the new drawing's material copies join the face (mouth
/// shapes) and the potion looks (textures, see-through), as their
/// originals are.
/// (`originals`: key -> its material; `original_face`, `original_all`:
/// the lists the originals are in.)
#[allow(clippy::type_complexity)]
fn share_copies(
    copies: &[((usize, i32), Handle<ObjectMaterial>)],
    originals: &[((usize, i32), Handle<ObjectMaterial>)],
    (original_face, original_all): (&[Handle<ObjectMaterial>], &[(Handle<ObjectMaterial>, String, Option<Handle<Image>>)]),
    face: &mut Vec<Handle<ObjectMaterial>>,
    all: &mut Vec<(Handle<ObjectMaterial>, String, Option<Handle<Image>>)>,
) {
    for (key, copy) in copies {
        let Some((_, original)) = originals.iter().find(|(k, _)| k == key) else { continue };
        if original_face.iter().any(|f| f.id() == original.id()) && !face.iter().any(|f| f.id() == copy.id()) {
            face.push(copy.clone());
        }
        if all.iter().any(|(h, _, _)| h.id() == copy.id()) {
            continue;
        }
        if let Some((_, texture, image)) = original_all.iter().find(|(h, _, _)| h.id() == original.id()).cloned() {
            all.push((copy.clone(), texture, image));
        }
    }
}

/// Step 4f: one material per group of the same look (texture file and
/// settings) stands for all of them in the new drawing; `groups` keeps
/// each group's first.
#[allow(clippy::type_complexity)]
fn group_materials(
    by_index: &[((usize, i32), Handle<ObjectMaterial>)],
    materials: &Assets<ObjectMaterial>,
    all: &[(Handle<ObjectMaterial>, String, Option<Handle<Image>>)],
    groups: &mut std::collections::HashMap<String, Handle<ObjectMaterial>>,
) -> Vec<((usize, i32), Handle<ObjectMaterial>)> {
    by_index
        .iter()
        .map(|(k, h)| {
            let texture = all.iter().find(|(m, _, _)| m.id() == h.id()).map_or("", |(_, t, _)| t.as_str());
            let group = match materials.get(h) {
                Some(m) => format!("{texture}|{:?}|{}|{}|{}", m.settings.base_colour, m.settings.lighting, m.settings.haze_halved, m.settings.textured),
                None => format!("{:?}", h.id()),
            };
            (*k, groups.entry(group).or_insert_with(|| h.clone()).clone())
        })
        .collect()
}

/// M6 6c-2 (DESIGN "6c"; not from a behaviour note): a weapon Connor
/// carries whose movement set was not loaded at start-up (a console `give`
/// of a weapon no file of this world names) gets it now: the world's
/// archives opened again, the set read as at start-up (`connor_set`), drawn
/// as at start-up, its materials added to the potion looks and the mouth.
/// Logged in `viewer.log` and `connor.log` with the time it took.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn late_set_step(
    mut commands: Commands,
    connor: Option<ResMut<ConnorSim>>,
    sim: Option<Res<crate::door_view::DoorSim>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ObjectMaterial>>,
    mut images: ResMut<Assets<Image>>,
    light: Option<Res<ObjectLight>>,
    shared: Res<Shared>,
    (mut gpu, anim_buffers, mut buffers): (Option<ResMut<crate::anim_gpu::AnimGpu>>, Option<Res<crate::anim_gpu::AnimBuffers>>, ResMut<Assets<bevy::render::storage::ShaderBuffer>>),
) {
    let (Some(mut c), Some(sim), Some(light)) = (connor, sim, light) else { return };
    let c = &mut *c;
    let carried: Vec<String> = sim.active.world.items.objects.iter().filter(|o| o.carried_by(kq8_core::talk::CONNOR)).map(|o| o.kind.to_ascii_lowercase()).collect();
    let mut wanted_fp = std::collections::BTreeSet::new();
    if sim.active.world.first_person {
        let world = &sim.active.world;
        if let Some(banks) = &world.connor_fight {
            use kq8_core::weapons::WeaponMode;
            let hand = kq8_core::connor_inventory::hand_weapon(world);
            let ranged = world.ranged_weapon();
            for file in [
                banks.first_person.stowed.as_deref(),
                banks.bank(true, WeaponMode::Hand, Some(hand.as_deref().unwrap_or(kq8_core::weapons::FISTS))),
                banks.bank(true, WeaponMode::Ranged, ranged.as_deref()),
                banks.bank(true, world.weapon_mode, world.weapon_ready.as_deref()),
            ].into_iter().flatten() {
                wanted_fp.insert(file.to_ascii_lowercase());
            }
        }
        if !c.first_person {
            if let Some(drawn) = c.bank_after_toggle(&sim.active.world) {
                wanted_fp.insert(drawn.to_ascii_lowercase());
            }
        }
    }
    let inventory_banks = c.missing_inventory_banks(&sim.active.world);
    let Some(mut late) = c.late.take_if(|l| !inventory_banks.is_empty() || l.sets.iter().any(|(k, _)| carried.contains(k))
        || !wanted_fp.is_disjoint(&l.first_person_files)) else { return };
    let mut due: Vec<(String, String, bool)> = late.sets.iter().filter(|(k, _)| carried.contains(k))
        .map(|(kind,file)| (kind.clone(),file.clone(),false)).collect();
    late.sets.retain(|(k, _)| !carried.contains(k));
    for file in inventory_banks { due.push(("inventory mapping".into(), file, false)); }
    for file in wanted_fp.into_iter().filter(|file| late.first_person_files.remove(file)) {
        due.push(("first person".into(),file,true));
    }
    let due = plan_late_banks(&c.movements, due);
    if due.is_empty() { c.late = Some(late); return; }
    let started = std::time::Instant::now();
    let mut log = shared.log.lock().unwrap();
    match crate::load::World::open(&late.game, &late.world) {
        Err(e) => log.summary(format!("connor: weapon sets {due:?}: world {} can't be opened again: {e}; not loaded", late.world)),
        Ok(world) => {
            for (kind, file, entire_list) in due {
                let sections = crate::load::read_set(&late.game, &world, &file);
                let Some(list) = sections.first().map(|s| s.name.clone()) else {
                    log.summary(format!("connor: weapon set {file} ({kind}): not found; not loaded"));
                    continue;
                };
                let (mut movements, mut animations, mut index_of) = (Vec::new(), Vec::new(), std::collections::BTreeMap::new());
                if let Err(e) = crate::load::connor_set(&late.game, &world, &late.palette, &mut log, &sections, &list, Some(&file), entire_list, &mut movements, &mut animations, &mut index_of) {
                    log.summary(format!("connor: weapon set {file} ({kind}): {e}; not loaded"));
                    continue;
                }
                // potions.md rule 29: the `I_` versions of its textures.
                let mut textures: Vec<String> = animations.iter().flat_map(|a| a.looks.iter()).filter_map(|(_, l, _)| match l {
                    crate::load::Look::Texture { name, .. } => Some(name.rsplit(['/', '\\']).next().unwrap_or(name).to_ascii_lowercase()),
                    _ => None,
                }).collect();
                textures.sort();
                textures.dedup();
                let ghosts: Vec<(String, crate::load::Look)> = textures.into_iter().filter_map(|t| {
                    let ghost = format!("i_{}", t.get(2..)?);
                    Some((t, crate::load::ghost_texture(&world, &ghost, &late.palette)?))
                }).collect();
                let loops: Vec<MovementLoop> = animations.iter().map(animation_loop).collect();
                let parts: Vec<_> = animations.iter().map(|a| a.frame_parts.clone()).collect();
                // Step 4f: packed and sent to the graphics card first.
                let (anims, slot_movements) = match (gpu.as_deref_mut(), anim_buffers.as_deref()) {
                    (Some(g), Some(b)) => {
                        let (indices, line) = g.add_connor(&animations, b, &mut buffers, &mut meshes);
                        log.summary(format!("connor: weapon set {file}: {line}"));
                        let slot_movements: Vec<_> = indices.iter().zip(&animations).filter_map(|(i, a)| Some(((*i)?, a.source.clone(), crate::shadow_view::ModelBall::of(a.ball)))).collect();
                        (indices.iter().map(|i| i.unwrap_or(usize::MAX)).collect::<Vec<usize>>(), slot_movements)
                    }
                    _ => (vec![usize::MAX; animations.len()], Vec::new()),
                };
                let (mut original_face, mut original_all) = (Vec::new(), Vec::new());
                let mut by_index = Vec::new();
                let frames: Vec<usize> = animations
                    .into_iter()
                    .enumerate()
                    .map(|(n, a)| {
                        let count = a.frame_count;
                        let (_, own) = animation_materials(a, late.lip_base.as_deref(), &mut materials, &light, &mut images, &mut original_face, &mut original_all, false);
                        by_index.extend(own.into_iter().map(|(m, h)| ((anims[n], m), h)));
                        count
                    })
                    .collect();
                let mut added = Vec::new();
                if let Some(g) = gpu.as_deref() {
                    let grouped = group_materials(&by_index, &materials, &original_all, &mut c.groups);
                    for s in [c.slots.as_mut(), c.rope_slots.as_mut()].into_iter().flatten() {
                        let copies = s.extend(&mut commands, g, slot_movements.clone(), grouped.clone(), &mut materials, &mut c.copies);
                        share_copies(&copies, &by_index, (&original_face, &original_all), &mut c.face, &mut added);
                    }
                }
                let mut new = 0;
                for m in &movements {
                    if !c.movements.iter().any(|d| d.name == m.name) {
                        c.movements.push(drawn_movement(m, &loops, &frames, &parts, &anims, &file));
                        new += 1;
                    }
                }
                let (n_materials, n_ghosts) = (added.len(), ghosts.len());
                c.looks.add(added, ghosts, &mut images, &light);
                let line = format!(
                    "weapon set {file} ({kind}) loaded while playing: {new} movements, {} animations, {n_materials} materials ({n_ghosts} I_ pictures), {} ms so far (M6 6c-2)",
                    frames.len(),
                    started.elapsed().as_millis()
                );
                log.summary(format!("connor: {line}"));
                c.log.detail(format!("connor update {}: {line}", c.updates));
            }
        }
    }
    c.late = Some(late);
}

/// The startup catalogue and live mapping scan can overlap. Resolve that
/// before model/material allocation; movement-name deduplication is too late.
fn bank_walk_loaded(movements: &[DrawnMovement], file: &str, first_person: bool) -> bool {
    // Startup special steps can load attack/away/out for a late bank without
    // loading its ordinary movement list. Every installed weapon bank has walk.
    movements.iter().any(|movement| movement.first_person == first_person
        && movement.qualified.split_once('/').is_some_and(|(bank, action)|
            bank.eq_ignore_ascii_case(file) && action.eq_ignore_ascii_case("walk")))
}

fn plan_late_banks(movements: &[DrawnMovement], candidates: Vec<(String, String, bool)>) -> Vec<(String, String, bool)> {
    let mut planned = std::collections::BTreeSet::new();
    candidates.into_iter().filter(|(_, file, first_person)| {
        let key = (file.to_ascii_lowercase(), *first_person);
        planned.insert(key) && !bank_walk_loaded(movements, file, *first_person)
    }).collect()
}

/// Spawns Connor (every frame of every movement, hidden but one) and
/// starts his mover with gravity on (connor-physics.md "Is gravity on at
/// the start?", recommendation).
#[allow(clippy::too_many_arguments)]
pub fn spawn_connor(
    commands: &mut Commands,
    (placement, mut assets): (Placement, ConnorAssets),
    camera_start: Option<[f32; 3]>,
    materials: &mut Assets<ObjectMaterial>,
    light: &ObjectLight,
    images: &mut Assets<Image>,
    main_log: &mut Log,
    gpu: &crate::anim_gpu::AnimGpu,
) {
    let camera_keys = assets.camera_keys.clone();
    let connor_keys = assets.keys.clone();
    // His mouth (M4 4a-6): the face materials are found below.
    let lip_base = assets.lips.as_ref().map(|(b, _)| b.clone());
    let lip_images: Vec<Option<Handle<Image>>> = assets
        .lips
        .take()
        .map(|(_, looks)| {
            looks
                .into_iter()
                .map(|l| match l {
                    Some(look) => light.palette.look(look,images,bevy::image::ImageAddressMode::Repeat),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default();
    let mut face = Vec::new();
    // M5 5g-5: every material with its texture file and own picture.
    let mut all_materials = Vec::new();
    let potion_looks = std::mem::take(&mut assets.potion_looks);
    let late = assets.late.take();
    // Each animation's loop data; the movements add speed, flags and
    // transitions.
    let loops: Vec<MovementLoop> = assets.animations.iter().map(animation_loop).collect();
    // Each animation: one material per look, one entity per frame.
    let frame_counts: Vec<usize> = assets.animations.iter().map(|a| a.frame_count).collect();
    let push_poses = crate::push_pose_view::Frames::from_assets(&assets.movements, &assets.animations);
    let body = commands.spawn((bevy_transform(&placement), Visibility::default(), ConnorBody)).id();
    // His first animation's first frame, for the light log (M1 5b).
    let mut first_frame_normals: Option<Vec<Vec3>> = None;
    // ranged-weapons.md rule 24 (M5 5f-5): each animation's named parts.
    let frame_parts: Vec<_> = assets.animations.iter().map(|a| a.frame_parts.clone()).collect();
    // Step 4f: his animations n = 0.. are `AnimGpu::connor[n]`.
    let slot_movements: Vec<_> = assets.animations.iter().enumerate().map(|(n, a)| (n, a.source.clone(), crate::shadow_view::ModelBall::of(a.ball))).collect();
    let anims: Vec<usize> = (0..assets.animations.len()).collect();
    let mut by_index = Vec::new();
    let (mut original_face, mut original_all) = (Vec::new(), Vec::new());
    for (n, anim) in assets.animations.into_iter().enumerate() {
        let record = first_frame_normals.is_none();
        let (normals, own) = animation_materials(anim, lip_base.as_deref(), materials, light, images, &mut original_face, &mut original_all, record);
        if normals.is_some() {
            first_frame_normals = normals;
        }
        by_index.extend(own.into_iter().map(|(m, h)| ((n, m), h)));
    }
    // His drawing and the rope model's; one material per look, shared by
    // both (Animation memory step 4).
    let mut groups = std::collections::HashMap::new();
    let mut copies = crate::anim_gpu::Copies::default();
    let grouped = group_materials(&by_index, materials, &original_all, &mut groups);
    let slots = crate::anim_gpu::Slots::spawn(commands, body, gpu, crate::anim_gpu::List::Connor, slot_movements.clone(), grouped.clone(), materials, &mut copies);
    let rope_slots = crate::anim_gpu::Slots::spawn(commands, body, gpu, crate::anim_gpu::List::Connor, slot_movements, grouped, materials, &mut copies);
    for s in [&slots, &rope_slots].into_iter().flatten() {
        let copies: Vec<_> = s.materials.iter().map(|(k, h)| (*k, h.clone())).collect();
        share_copies(&copies, &by_index, (&original_face, &original_all), &mut face, &mut all_materials);
    }
    main_log.summary(format!(
        "connor: drawn from the compact data (Animation memory 4): {} part entities, rope model {}; {} materials stand for {}",
        slots.as_ref().map_or(0, |s| s.len()),
        rope_slots.as_ref().map_or(0, |s| s.len()),
        copies.len(),
        by_index.len()
    ));
    let rotation = bevy_transform(&placement).rotation;
    match first_frame_normals.as_deref().and_then(|n| crate::object_light::light_stats(light, n, rotation)) {
        Some(stats) => main_log.summary(format!("object light: Connor at his start (first frame): {stats}")),
        None => main_log.summary("object light: Connor has no smooth corners in his first frame"),
    }
    let movements: Vec<DrawnMovement> = assets.movements.iter().map(|m| drawn_movement(m, &loops, &frame_counts, &frame_parts, &anims, &assets.base_list)).collect();
    for d in &movements {
        main_log.summary(format!(
            "connor: {} moves at {:.1} units/s ({} frames)",
            d.name,
            d.movement_loop.ground_speed(),
            d.frames
        ));
    }

    let mut key = |action: &str, value: f32| {
        kq8_data::action_map::key_for(&assets.keys, action, value).and_then(|name| {
            let code = key_code(name);
            if code.is_none() {
                main_log.summary(format!("connor: key '{name}' for {action} {value} is not known to the viewer"));
            }
            code
        })
    };
    let controls = Controls {
        forward: key("MoveY", 1.0),
        back: key("MoveY", -1.0),
        left: key("RotateZ", 1.0),
        right: key("RotateZ", -1.0),
        run: key("Run", 0.0),
        jump: key("Jump", 0.0),
        draw: key("Draw", 0.0),
        away: key("Away", 0.0),
        shift: key("ModifyDn", 0.0),
        held: Vec::new(),
    };
    main_log.summary(format!(
        "connor: keys from Connor.sae: forward {:?}, back {:?}, turn left {:?}, turn right {:?}, run on/off {:?}, jump {:?}, draw {:?}, away {:?}, modifier {:?}",
        controls.forward, controls.back, controls.left, controls.right, controls.run, controls.jump, controls.draw, controls.away, controls.shift
    ));

    let mut mover = Mover::new(placement.position, true);
    if let Some((min, max)) = assets.collision_box {
        mover.balls = kq8_core::collide::BallStack::from_box(min, max);
    }
    main_log.summary(format!("connor: collision balls radius {} at heights {:?}", mover.balls.radius, mover.balls.heights));
    let log = match Log::create("connor") {
        Ok(l) => l,
        Err(e) => {
            main_log.summary(format!("connor: cannot create connor.log: {e}"));
            return;
        }
    };
    main_log.summary(format!(
        "connor: mover started at ({:.0}, {:.0}, {:.0}), gravity {}, step up/down {}/{}, {} updates per second, run on; per-update log in {}",
        mover.position[0],
        mover.position[1],
        mover.position[2],
        if mover.use_gravity { "on" } else { "off" },
        mover.step_up,
        mover.step_down,
        kq8_core::UPDATES_PER_SECOND,
        log.path().display()
    ));
    let heading = placement.angles[2];
    let start = (mover.position, heading, 0.0, 0.0);
    let mut sim = ConnorSim {
        mover,
        walker: Walker::new(heading),
        // A freshly made Connor runs (connor-movement.md rule 4).
        intent: Intent { forward: 0, turn: 0, run: true },
        controls,
        movements,
        push_poses,
        push_tile_contact: None,
        push_pose_log_update: 0,
        placement,
        previous: start,
        current: start,
        phase_step: 0.0,
        updates: 0,
        jump_pressed: false,
        cut_presses: Vec::new(),
        face,
        lip_images,
        looks: crate::potion_view::ConnorLooks::new(potion_looks, all_materials, images, light),
        mouth: 0,
        jump_start_z: None,
        turn_keys: Default::default(),
        stick: None,
        look_left: 0.0,
        hold_turn_down: 0,
        hold_run_set: false,
        repeat: None,
        log,
        last_state: "normal",
        last_down: "terrain".to_string(),
        shown: None,
        slots,
        rope_slots,
        groups,
        copies,
        sounds: Vec::new(),
        dice: Default::default(),
        step_ground: Default::default(),
        ended: Vec::new(),
        pushed: Vec::new(),
        push_calls: Vec::new(),
        not_pushable: Vec::new(),
        hands_off: false,
        auto_ends: Vec::new(),
        pending_state: None,
        choice: None,
        forced_choice: None,
        choice_calls: Vec::new(),
        tile: None,
        secondary_tile: None,
        secondary_calls: Vec::new(),
        scales: None,
        tile_calls: Vec::new(),
        tile_lit_changed: None,
        walk_end: None,
        flinch_end: f64::NEG_INFINITY,
        last_ouch: f64::NEG_INFINITY,
        swing: None,
        do_cues: Vec::new(),
        shot: None,
        melee_target: None,
        shot_cues: Vec::new(),
        next_moving_shot: 0.0,
        run_back_at: None,
        moving_aim: None,
        weapon_set: None,
        weapon_target: None,
        first_person: false,
        pending_set: None,
        weapon_selection: WeaponSelection::default(),
        readying: false,
        target_mode: WeaponMode::None,
        ready_item: None,
        set_mode: WeaponMode::None,
        weapon_keys: Vec::new(),
        shift_held: false,
        choice_music_available: false,
        held_walk: None,
        rope: None,
        rope_model: None,
        rope_ended: Vec::new(),
        rope_was_climbing: false,
        throw: None,
        rock: None,
        throw_cues: Vec::new(),
        throw_ended: Vec::new(),
        late,
    };
    sim.log.detail(
        "update time_s x y z on_ground gravity fall_timer air_updates state drop ground_z ground_normal_z began_on_ground up_contact_nz down contact_nx contact_ny contact_nz push check pull_z forward turn run mode movement heading phase wanted_x wanted_y across hits down_what touch_gap blocked played played_from played_to wanted_movement step_left step_forward above_jump_start submerged surface_z bank",
    );
    sim.log.detail(
        "  (played = the animation that moved him this update, with its phase before and after; wanted_movement = asked for and not reached yet; step_left / step_forward = that animation's step in his own axes; movement / phase = where he is after the update)",
    );
    if let Some(cam) = crate::game_camera::make(
        sim.mover.position,
        heading,
        camera_start,
        &camera_keys,
        &connor_keys,
        main_log,
    ) {
        commands.insert_resource(cam);
        commands.insert_resource(crate::game_camera::CameraChoice { game: true });
    }
    commands.insert_resource(sim);
}

/// Keys: Connor's movement keys (held order) and the test keys G and B.
#[allow(clippy::too_many_arguments)]
pub fn connor_keys(
    keys: Res<crate::keyboard_input::GameKeys>,
    actions: Res<crate::keyboard_input::Actions>,
    modern: Option<Res<crate::modern_camera::ModernCamera>>,
    sim: Option<ResMut<ConnorSim>>,
    shared: Res<Shared>,
    mut start_lift: ResMut<StartLift>,
    mut start_at: ResMut<StartAt>,
    hold: Res<HoldIntent>,
    mut jump_at: ResMut<JumpAt>,
    mut turn_at: ResMut<TurnAt>,
    lookup: Option<Res<GroundLookup>>,
    pad: Option<Res<crate::gamepad_input::Pad>>,
) {
    let Some(mut sim) = sim else { return };
    sim.stick = pad.as_ref().and_then(|p| p.walk());
    sim.look_left -= pad.map_or(0.0, |p| p.look().x);
    if let (Some([x, y, heading]), Some(lookup)) = (start_at.0, &lookup) {
        start_at.0 = None;
        let line = match lookup.0.floor_at(x, y) {
            Some(g) => {
                let balls = sim.mover.balls.clone();
                sim.mover = Mover::new([x, y, g.height], sim.mover.use_gravity);
                sim.mover.balls = balls;
                sim.walker = Walker::new(heading);
                let p = sim.mover.position;
                sim.previous = (p, heading, 0.0, 0.0);
                sim.current = sim.previous;
                format!(
                    "connor update {}: test --at: put on the ground at ({x:.0}, {y:.0}, {:.0}), heading {heading:.3}, ground normal z {:.3}",
                    sim.updates, g.height, g.normal[2]
                )
            }
            None => format!("connor update {}: test --at ({x:.0}, {y:.0}): no ground there; not moved", sim.updates),
        };
        shared.log.lock().unwrap().summary(&line);
        sim.log.detail(line);
    }
    // Movement keys, in the order they were pressed.
    let c = &sim.controls;
    let movement_keys: Vec<KeyCode> = [c.forward, c.back, c.left, c.right].into_iter().flatten().collect();
    for k in &movement_keys {
        if keys.just_pressed(*k) {
            sim.controls.held.retain(|h| h != k);
            sim.controls.held.push(*k);
        }
        if keys.just_released(*k) {
            sim.controls.held.retain(|h| h != k);
        }
    }
    // A key let go while this didn't run (the game paused by the Portal
    // state's question, or a world being loaded; M6 6e fix, the user's
    // check: Connor walked on after No) is no longer held.
    let missed: Vec<KeyCode> = sim.controls.held.iter().copied().filter(|k| !keys.pressed(*k)).collect();
    if !missed.is_empty() {
        sim.controls.held.retain(|k| keys.pressed(*k));
        if sim.repeat.is_some_and(|(k, _)| k.is_some_and(|k| missed.contains(&k))) {
            sim.repeat = None;
        }
        let line = format!("connor update {}: keys {missed:?} were let go while the game was paused: no longer held", sim.updates);
        sim.log.detail(&line);
        // The turn keys keep their own record: they get the release too
        // (the user's check: he kept turning after No).
        let c = &sim.controls;
        let turns: Vec<i8> = [(c.left, 1i8), (c.right, -1i8)].into_iter().filter(|(k, _)| k.is_some_and(|k| missed.contains(&k))).map(|(_, d)| d).collect();
        for dir in turns {
            turn_key_event(&mut sim, dir, false, "key let go while paused", &shared);
        }
    }
    // Movement key events clear wall blocks (connor-physics.md "Walk held
    // against a wall").
    let c = &sim.controls;
    let mut key_events = Vec::new();
    for (key, what) in [(c.forward, MoveKey::Forward), (c.back, MoveKey::Back), (c.left, MoveKey::Turn), (c.right, MoveKey::Turn)] {
        let Some(key) = key else { continue };
        if keys.just_pressed(key) {
            key_events.push((what, true));
        }
        if keys.just_released(key) {
            key_events.push((what, false));
        }
    }
    // Only the key pressed last repeats, as in Windows; letting it go
    // ends the repeat.
    for (key, what) in [(c.forward, MoveKey::Forward), (c.back, MoveKey::Back), (c.left, MoveKey::Turn), (c.right, MoveKey::Turn)] {
        let Some(key) = key else { continue };
        if keys.just_released(key) && sim.repeat.is_some_and(|(k, _)| k == Some(key)) {
            sim.repeat = None;
        }
        if keys.just_pressed(key) {
            sim.repeat = Some((Some(key), what));
        }
    }
    for (what, pressed) in key_events {
        // handsOff (anim-scripts.md rule 21): presses are swallowed,
        // releases still count.
        if pressed && (sim.hands_off || sim.walker.animation_input_lock) {
            continue;
        }
        if pressed {
            sim.cut_presses.push(format!("{what:?} pressed"));
        }
        let cleared = sim.walker.key_event(what, pressed);
        if cleared != (false, false) {
            let block = match cleared {
                (true, true) => "forward and back blocks",
                (true, false) => "forward block",
                _ => "back block",
            };
            let line = format!("connor update {}: {what:?} {}: {block} cleared", sim.updates, if pressed { "pressed" } else { "released" });
            shared.log.lock().unwrap().detail(&line);
            sim.log.detail(line);
        }
    }
    // The turn keys as events (connor-movement.md "Turning" rule 2, Q104
    // a): releases first, then presses.
    let c = &sim.controls;
    let mut turn_events = Vec::new();
    for (key, dir) in [(c.left, 1i8), (c.right, -1i8)] {
        if key.is_some_and(|k| keys.just_released(k)) {
            turn_events.push((dir, false));
        }
    }
    for (key, dir) in [(c.left, 1i8), (c.right, -1i8)] {
        if key.is_some_and(|k| keys.just_pressed(k)) {
            turn_events.push((dir, true));
        }
    }
    for (dir, down) in turn_events {
        let what = if down { "key" } else { "key released" };
        turn_key_event(&mut sim, dir, down, what, &shared);
    }
    // ranged-weapons.md rule 1 (M5 5f-3): Delete and Alt ask for a mode;
    // Shift held for rule 6's `away2`.
    let c = &sim.controls;
    let (draw, away) = (c.draw.is_some_and(|k| keys.just_pressed(k)), c.away.is_some_and(|k| keys.just_pressed(k)));
    sim.shift_held = c.shift.is_some_and(|k| keys.pressed(k));
    if draw {
        sim.weapon_keys.push((kq8_core::weapons::Ask::Draw, "Delete (Draw) pressed".into()));
    }
    if away {
        sim.weapon_keys.push((kq8_core::weapons::Ask::Away, "Alt (Away) pressed".into()));
    }
    // Ours, with the Modern style only (M8 modern controls).
    let action = kq8_core::controls::Action::DrawOrSheathe;
    if actions.just_pressed(action) && modern.is_some_and(|m| m.modern_style()) {
        sim.weapon_keys.push((kq8_core::weapons::Ask::DrawOrSheathe, format!("{} pressed", action.name())));
    }
    let c = &sim.controls;
    let forward = c.axis(c.forward, c.back);
    let run_pressed = c.run.is_some_and(|k| keys.just_pressed(k));
    if c.jump.is_some_and(|k| keys.just_pressed(k)) {
        sim.jump_pressed = true;
        if !sim.hands_off {
            sim.cut_presses.push("Jump pressed".into());
        }
    }
    let due = jump_at.0.len();
    jump_at.0.retain(|n| sim.updates < *n);
    if jump_at.0.len() < due {
        sim.jump_pressed = true;
        if !sim.hands_off {
            sim.cut_presses.push("test --jump: Jump pressed".into());
        }
        let line = format!("connor update {}: test --jump: Jump pressed", sim.updates);
        shared.log.lock().unwrap().summary(&line);
        sim.log.detail(line);
    }
    sim.intent.forward = forward;
    // Keep frame-based click/aim handling on the same synthetic intent;
    // the fixed sampler also applies it before every individual game tick.
    apply_test_hold(&mut sim, &hold, &shared);
    if let Some((_, t)) = turn_at.0.filter(|&(n, _)| sim.updates >= n) {
        turn_at.0 = None;
        turn_key_event(&mut sim, t, true, "test --turn (pressed and held)", &shared);
        sim.repeat = Some((None, MoveKey::Turn));
        if !sim.hands_off {
            sim.cut_presses.push("test --turn: turn pressed".into());
        }
        let cleared = sim.walker.key_event(MoveKey::Turn, true);
        let side = if t > 0 { "left" } else { "right" };
        let line = format!("connor update {}: test --turn: {side} pressed and held; blocks cleared (forward, back): {cleared:?}", sim.updates);
        shared.log.lock().unwrap().summary(&line);
        sim.log.detail(line);
    }
    sim.intent.turn = sim.turn_keys.turn;
    if run_pressed && sim.hands_off {
        let line = format!("connor update {}: run key pressed: ignored (handsOff)", sim.updates);
        sim.log.detail(line);
    } else if run_pressed {
        sim.intent.run = !sim.intent.run;
        let line = format!("connor update {}: run switch {}", sim.updates, if sim.intent.run { "on" } else { "off" });
        shared.log.lock().unwrap().summary(&line);
        sim.log.detail(line);
    }

    let start = start_lift.0.take().map(|h| ("--lift".to_string(), h));
    let pressed = [(KeyCode::KeyG, 5000.0), (KeyCode::KeyB, 2000.0)]
        .into_iter()
        .filter(|(k, _)| keys.just_pressed(*k))
        .map(|(k, h)| (format!("key {k:?}"), h));
    for (what, height) in start.into_iter().chain(pressed) {
        let was = sim.mover.state;
        sim.mover.lift(height);
        sim.walker.set_mode(Mode::Free);
        let p = sim.mover.position;
        sim.previous.0 = p;
        sim.current.0 = p;
        let line = format!(
            "connor update {}: test {what}: lifted {height} to z={:.0}{}",
            sim.updates,
            p[2],
            if was == State::Dead { " (was dead: alive again)" } else { "" }
        );
        shared.log.lock().unwrap().summary(&line);
        sim.log.detail(line);
    }
}

/// One turn key event (+1 left, −1 right; `down` or up) reaching Connor
/// (`connor-movement.md` "Turning" rule 2, Q104 a): sets the turn
/// direction; a down that reaches him (not swallowed by `handsOff`)
/// cancels an automatic turn at his next update. Logged in `connor.log`,
/// with "auto-turn cancelled" only on a down during an automatic turn.
fn turn_key_event(sim: &mut ConnorSim, dir: i8, down: bool, what: &str, shared: &Shared) {
    let hands_off = sim.hands_off || sim.walker.animation_input_lock;
    let e = if down { sim.turn_keys.press(dir, hands_off) } else { sim.turn_keys.release(dir, hands_off) };
    let turning = sim.walker.auto.as_ref().is_some_and(|a| a.phase == kq8_core::connor_auto::AutoPhase::Turning);
    if e.is_down() {
        sim.walker.turn_press = true;
    }
    let cancel = if e.is_down() && turning { "; auto-turn cancelled (at the next update)" } else if turning { "; the automatic turn goes on" } else { "" };
    sim.intent.turn = sim.turn_keys.turn;
    let line = format!(
        "connor update {}: turn key {} ({what}): {e}; turn direction {:+}{cancel}",
        sim.updates,
        if dir > 0 { "left" } else { "right" },
        sim.turn_keys.turn
    );
    shared.log.lock().unwrap().detail(&line);
    sim.log.detail(line);
}

/// Modern camera (M8, ours): the most Connor turns toward the way he is
/// steered, radians per update (9 per second).
const STEER_STEP: f32 = 9.0 / 15.0;

impl ConnorSim {
    /// Where he is drawn, `share` of the way through this update.
    pub fn drawn_position(&self, share: f32) -> [f32; 3] {
        let (a, b) = (self.previous.0, self.current.0);
        std::array::from_fn(|k| a[k] + (b[k] - a[k]) * share)
    }

    /// Modern camera: the movement keys go by the view (`heading`), so the
    /// turn keys become side steps. Only while he stands or moves freely;
    /// a click's own turn is left to finish.
    fn steer_by_view(&mut self, intent: &mut Intent, heading: f32) {
        if self.hands_off || self.walker.mode != Mode::Free || self.choosing() || self.walker.animation_input_lock {
            return;
        }
        let left = self.turn_keys.held_last().unwrap_or(0);
        intent.turn = 0;
        let stick = self.stick.filter(|_| intent.forward != 0).map(|s| kq8_core::orbit_camera::steer_to(heading, s.angle, s.back));
        let Some((wanted, walk)) = stick.or_else(|| kq8_core::orbit_camera::steer(heading, intent.forward, left)) else { return };
        intent.forward = walk;
        if self.walker.auto.is_none() {
            // Kept unwrapped: the drawing blends from the last heading.
            self.walker.heading += kq8_core::connor_auto::wrap(wanted - self.walker.heading).clamp(-STEER_STEP, STEER_STEP);
        }
    }

    /// First person: the gamepad's right stick turns him where the turn
    /// keys would. Like a held turn key it clears wall blocks.
    fn turn_by_look(&mut self, left: f32) {
        if left == 0.0 || self.hands_off || self.walker.animation_input_lock || self.choosing() || self.walker.auto.is_some()
            || !matches!(self.walker.mode, Mode::Free | Mode::Push | Mode::Crash) {
            return;
        }
        self.walker.key_event(MoveKey::Turn, true);
        self.walker.heading += left;
    }

    /// He can turn to face a listener (`talking.md` rule 7): in Wait,
    /// Move or the talk state.
    pub fn can_turn_to_listener(&self) -> bool {
        matches!(self.walker.mode, Mode::Free | Mode::Talk)
    }

    /// His state for the turn after a click (`clicking.md` rule 28): Wait
    /// or Move turn (talk, weapon draw, throwing and the tile puzzle are
    /// not built); anything else doesn't. The state's name, for the log.
    pub fn click_turn_state(&self) -> (bool, &'static str) {
        if self.scales.is_some() { return (false, "Scales"); }
        match self.walker.mode {
            Mode::Free if self.walker.moving() => (true, "Move"),
            Mode::Free => (true, "Wait"),
            // Rule 28: the talk state turns too (M4 4e-3).
            Mode::Talk => (true, "Talk"),
            Mode::Throw if self.rock.is_some() => (true, "ThrowRock"),
            m => (false, m.name()),
        }
    }

    /// His state's number for `StateChange` messages (`characters.md`
    /// rules 15-16, Q156). A weapon swap is its own state (32) while it
    /// plays; our Free mode is Wait or Move. **Stand-ins** (our modes the
    /// rule doesn't name): falling and landing count as Jump, the crash
    /// as Wait or Move. The Portal state is the caller's.
    pub fn state_number(&self) -> u32 {
        use kq8_core::character::state_number::*;
        if self.readying {
            return SWAP_WEAPONS;
        }
        if self.choosing() {
            return CHOICE;
        }
        if self.tile.is_some() {
            return TILE;
        }
        if let Some(t)=&self.secondary_tile {return if t.kind==kq8_core::secondary_tiles::Kind::Swamp {TILE2} else {TILE3};}
        match self.walker.mode {
            Mode::Free if self.walker.moving() => MOVE,
            Mode::Special if self.swing.is_some() || self.shot.is_some() => WAIT,
            Mode::Free | Mode::Crash => WAIT,
            Mode::Fall | Mode::Land | Mode::Jump => JUMP,
            Mode::Dying | Mode::CombatDie | Mode::ScriptedDie | Mode::Dead => DIE,
            Mode::Special => SPECIAL,
            Mode::Push => PUSH,
            Mode::Talk => TALK,
            Mode::Rope => ROPE,
            Mode::Throw if self.rock.is_some() => THROW_ROCK,
            Mode::Throw => HAMMER_THROW,
        }
    }

    /// The jump he is in (`jump`, `runJump`, `backJump`) for the scripts'
    /// `KQConner::JumpDir` / `endJump` (M3 3m-1), `None` outside the Jump
    /// state.
    pub fn jump_state(&self) -> Option<&'static str> {
        (self.walker.mode == Mode::Jump).then(|| self.walker.kind.jump())
    }

    /// `KQConner::endJump` (`anim-scripts.md` rule 28): the jump finished,
    /// no state change. Returns a line for the script logs.
    pub fn end_jump(&mut self, at: &str) -> String {
        let line = kq8_core::connor_update::finish_jump(&mut self.mover, &mut self.walker)
            .unwrap_or_else(|| "not in the Jump state any more; nothing".into());
        self.log.detail(format!("connor update {}: endJump: {line} ({at})", self.updates));
        format!("endJump: {line}")
    }

    /// A script asks for another state (`anim-scripts.md` rule 28): during
    /// an unfinished jump, with `handsOff` on the jump is finished first;
    /// without it the request is refused (`false`). Logged either way.
    pub fn state_request(&mut self, what: &str, at: &str) -> bool {
        if self.secondary_tile.is_some() {
            if what=="dying state" || !self.secondary_holds() {self.leave_secondary_tile();}
            else {self.log.detail(format!("{at}: {what} refused by secondary tile controller"));return false;}
        }
        if self.scales.is_some() {
            self.log.detail(format!("connor update {}: {what}: refused in Scales ({at})", self.updates));
            return false;
        }
        // ropeandhook.md rule 28 (M6 6a-6): the rope state refuses every
        // other state; the caller drops the request (`roping`).
        // tile-puzzle.md rule 20 (D-4): refused while the exit switch is off.
        if self.tile_holds() {
            self.log.detail(format!("connor update {}: {what}: refused, he is in the Tile state and its exit switch is off (tile-puzzle.md rule 20); dropped ({at})", self.updates));
            return false;
        }
        if self.roping() {
            self.log.detail(format!("connor update {}: {what}: refused, he is in the rope state (ropeandhook.md rule 28); dropped ({at})", self.updates));
            return false;
        }
        // azriel-hammer.md rule 3 (M6 6b-3): the throw state can't be left
        // before `catch` has ended; tried again next update (STAND-IN, as a
        // jump's refusal; Q148 d).
        if self.rock.is_some() {
            self.log.detail(format!("connor update {}: {what}: waiting for rock throw ({at})", self.updates));
            return false;
        }
        if self.throw.is_some() {
            self.log.detail(format!("connor update {}: {what}: refused, the hammer throw goes on (azriel-hammer.md rule 3); tried again next update (stand-in, Q148 d) ({at})", self.updates));
            return false;
        }
        match kq8_core::connor_update::state_request(&mut self.mover, &mut self.walker, self.hands_off) {
            Ok(None) => true,
            Ok(Some(note)) => {
                self.log.detail(format!("connor update {}: {what}: {note} ({at})", self.updates));
                true
            }
            Err(why) => {
                self.log.detail(format!("connor update {}: {what}: refused, {why}; tried again next update (stand-in) ({at})", self.updates));
                false
            }
        }
    }

    /// `fighting.md` rules 23, 24, 29 (M5 5c-4): a hit took health and he
    /// lives. He requests `react` in the owning state when the roll is
    /// above normalReactPercent * D, his movement can be
    /// cut short (the keys choose it, no start or stop transition plays,
    /// its `loop=` line says so or it has ended) and his last flinch ended
    /// over 2 s ago; otherwise his ouch sound, at most once a second (a
    /// flinch also starts that second). Returns the line for `fight.log`.
    pub fn hurt(&mut self, roll_over: bool, forced: bool, special: Option<&str>, ouch: &str, world_hit: bool, now: f64) -> String {
        use kq8_core::fight::{FLINCH_PAUSE, OUCH_EVERY};
        let can_cut=self.can_be_cut_short();
        let mode=self.walker.mode;
        // Native Wait/Move/Choice share Free here. A melee action's
        // temporary Special representation is still ordinary combat.
        let selector=self.secondary_tile.is_none() && (matches!(mode,Mode::Free|Mode::Talk) || (mode==Mode::Special && (self.swing.is_some() || self.shot.is_some())));
        let wanted=special.unwrap_or("react");
        let react=self.drawn(wanted).map(|m| (m.name,m.movement_loop.duration/m.movement_loop.speed.abs().max(1e-3)));
        let why_not=if !selector {
            Some(format!("{} uses base hurt handling, without reaction selection",mode.name()))
        } else if !forced && special.is_none() && !roll_over {
            Some("the roll is not above his normalReactPercent x D".to_string())
        } else if !forced && !can_cut {
            Some(format!("'{}' can't be cut short now (mode {})",self.walker.movement,mode.name()))
        } else if !forced && now <= self.flinch_end+FLINCH_PAUSE {
            Some(format!("his last flinch ended {:.2} s ago (2 s pause)",now-self.flinch_end))
        } else if react.is_none() {
            Some(format!("no {wanted} in his list"))
        } else { None };
        let line=match (why_not,react) {
            (None,Some((name,length))) => {
                let before=(self.walker.movement,self.walker.phase);
                let retained=self.walker.reaction == Some(name);
                let was_locked=self.walker.animation_input_lock;
                let movements=&self.movements;
                let bank=self.weapon_set.as_deref();
                let loops=|n:&str| find(movements,bank,n).map(|m| &m.movement_loop);
                let notes=self.walker.request_reaction(name,&loops);
                if !was_locked && self.walker.animation_input_lock {
                    self.turn_keys.turn=0;
                    self.intent.turn=0;
                }
                let playing=self.walker.movement==name;
                if (self.walker.movement,self.walker.phase)!=before {
                    self.current.2=self.walker.phase; self.previous.2=self.walker.phase;
                    self.phase_step=self.phase_step_now();
                }
                if self.swing.as_ref().is_some_and(|s| s.movement!=self.walker.movement) {
                    self.swing=None;
                    self.log.detail(format!("connor update {}: reaction replaced the melee movement; its unfinished attack is cancelled",self.updates));
                }
                if self.shot.as_ref().is_some_and(|s| s.movement!=self.walker.movement) {
                    self.shot=None;
                    self.log.detail(format!("connor update {}: reaction replaced the ranged movement; its unfinished shot is cancelled",self.updates));
                }
                self.last_ouch=now;
                format!("{}: '{name}' ({length:.2} s, forced {forced}, ordinary owner {}); {} (Q194/Q195)",if retained {"retained reaction"} else if playing {"flinches"} else {"reaction queued"},self.walker.mode.name(),notes.join("; "))
            }
            (why,_) => {
                let why=why.unwrap_or_default();
                if world_hit {
                    // Q206: suppressed sound does not advance this ordinary
                    // ouch timer. A reaction above still advances it normally.
                    format!("no flinch ({why}): combat ouch suppressed for world hit")
                } else if now+1e-6>=self.last_ouch+OUCH_EVERY {
                    self.last_ouch=now;
                    self.sounds.push(kq8_core::sound::Start::placed_one_shot(ouch,self.mover.position,"his ouch sound (fighting.md rule 24)".into()));
                    format!("no flinch ({why}): his ouch sound {ouch} (rule 24)")
                } else {
                    format!("no flinch ({why}); no ouch sound, the last was {:.2} s ago (at most once a second, rule 24)",now-self.last_ouch)
                }
            }
        };
        self.log.detail(format!("connor update {}: hurt: {line}",self.updates));
        line
    }
    /// His running movement can be cut short now (`fighting.md` rules 23,
    /// 40): the keys choose it (or it is his swing) and no start or stop
    /// transition plays, and its `loop=` line with its `interruptable`
    /// cues says so, or it has ended.
    fn can_be_cut_short(&self) -> bool {
        let w = &self.walker;
        let swinging = self.swing.as_ref().is_some_and(|s| !s.waiting && w.mode == Mode::Special && w.movement == s.movement);
        if !(w.keys_choose() || swinging) || w.playing.is_some() {
            return false;
        }
        self.movement_loop(w.movement).is_none_or(|l| w.current_interruptible(l))
    }

    /// `ranged-weapons.md` rule 32 (M5 5f-7; `fighting.md` rules 39-40): a
    /// click with a hand weapon ready. `picked`: what the click line met
    /// (types with bit 0x40 or 0x20) and its position, `None` for nothing
    /// or a building; `point`: where he turns (the picked thing's
    /// position, else the click point); `reach`: his `attackDist`.
    /// Nothing while a swing plays or his movement can't be cut short.
    /// A picked thing within reach (straight 3D distance between the two
    /// positions) becomes his target, which stays until another pick
    /// replaces it. He turns toward the point (the automatic turn); for a
    /// picked thing more than 45° off his facing the swing waits until
    /// the turn has 8 updates or fewer to go; otherwise it starts at once
    /// and he turns during it. Third person uses `Attack` / `AttackB`
    /// 50/50; first person forces `Attack` after consuming that draw.
    /// Shift selects `Attack2` without a draw (`fighting.md` rule 40),
    /// from the weapon's list (`list`). Returns the line for
    /// `fight.log`.
    #[allow(clippy::too_many_arguments)]
    pub fn swing_click(&mut self, list: &str, picked: Option<(String, [f32; 3])>, point: [f32; 2], big: bool, coin: f32, reach: f32) -> String {
        use kq8_core::connor_auto::{heading_towards, wrap, AutoKind, AutoMove};
        if self.swing.is_some() {
            return "a swing is already playing or waiting: nothing (rule 40)".into();
        }
        if !self.can_be_cut_short() {
            return format!("'{}' can't be cut short (mode {}): no swing (rule 40)", self.walker.movement, self.walker.mode.name());
        }
        let word = if big { "attack2" } else if self.first_person || coin < 0.5 { "attack" } else { "attackb" };
        let wanted = kq8_core::connor::special_movement_name(list, word);
        let Some(movement) = self.movements.iter().find(|m| m.name.eq_ignore_ascii_case(&wanted)).map(|m| m.name) else {
            return format!("no {wanted} loaded: no swing");
        };
        let feet = self.mover.position;
        let pick = match &picked {
            Some((name, at)) => {
                let d = (0..3).map(|k| (at[k] - feet[k]).powi(2)).sum::<f32>().sqrt();
                if d <= reach {
                    self.melee_target = Some(name.clone());
                    format!("{name} picked, {d:.0} away: within {reach:.0}, his target now")
                } else {
                    format!("{name} picked, {d:.0} away: beyond {reach:.0}, his target stays {:?}", self.melee_target)
                }
            }
            None => format!("nothing or a building picked: his target stays {:?}", self.melee_target),
        };
        let off = wrap(heading_towards(feet, point) - self.walker.heading);
        let waits = picked.is_some() && off.abs() > kq8_core::weapons::SHOT_WAIT_ANGLE;
        let turn = self.walker.start_auto(AutoMove::new(AutoKind::Point, point, None));
        self.swing = Some(Swing { movement, target: self.melee_target.clone(), big, waiting: waits, point });
        let start = if waits {
            "more than 45 deg off: the swing waits until 8 updates of turn are left".to_string()
        } else {
            self.walker.start_special(vec![kq8_core::connor::SpecialStep::Play(movement, word.into())]);
            format!("'{movement}' starts at once, he turns during it")
        };
        let line = format!(
            "swing ({}): {pick} (rule 32); {start}; turn toward ({:.0}, {:.0}), {:.0} deg off his heading; {turn}",
            if big { "Shift: Attack2" } else if self.first_person { "first person: Attack" } else { "third person: Attack or AttackB, 50/50" },
            point[0],
            point[1],
            off.to_degrees()
        );
        self.log.detail(format!("connor update {}: {line}", self.updates));
        line
    }

    /// The weapon swap (`ranged-weapons.md` rule 6; M5 5f-3), or a weapon
    /// readied or put away outside a request (`at_once`: picked up while
    /// another is ready, 5d fix 11: straight into its stance). `list`: the
    /// new mode's movement list (`None`: his own); `mode`, `item`: the new
    /// mode and item; `shift`: the big-swing key held; `script`: asked by
    /// `KQConner::setDoMode` (rule 9: he is put into standing first). In
    /// rule 6's order:
    /// 1. none → the Fists: the list switches first, then `draw`;
    /// 2. the Fists → none: `undraw`, the switch back when it ends;
    /// 3. from a hand weapon with Shift: `away2` (else `away`), then as 4;
    /// 4. otherwise `away` in the list in use now; when it ends, the switch
    ///    (the mode, the list, the pointer), and `out` from the new list.
    ///
    /// Then standing. The movement playing is asked again by name in the
    /// new list (rule 8): our movements are looked up by name in the set
    /// in use. Plays only while he stands or moves (or for a script);
    /// otherwise the set switches at once. Returns the line for `fight.log`.
    #[allow(clippy::too_many_arguments)]
    pub fn ready_set(&mut self, list: Option<String>, mode: WeaponMode, item: Option<String>, at_once: bool, shift: bool, script: bool) -> String {
        self.ready_set_with_origin(list, mode, item, at_once, shift, script, false)
    }

    /// The accepted ordinary request path owns selection clearing. The
    /// shared ready_set callers (Rope/Tile/Scales/list synchronization)
    /// do not inherit that side effect (inventory.md rule 12a).
    pub(crate) fn ready_weapon_request(&mut self, world: &mut kq8_core::active::WorldState,
        list: Option<String>, change: &kq8_core::weapons::Change, shift: bool) -> String {
        let line = self.ready_set_with_origin(list, change.to, change.to_item.clone(), false, shift, change.script, true);
        self.apply_weapon_assignment(world);
        line
    }

    /// Drain an actual assignment, including a saved undrained notice,
    /// once. Restoring a movement list does not create another notice.
    pub(crate) fn apply_weapon_assignment(&mut self, world: &mut kq8_core::active::WorldState) -> bool {
        if !std::mem::take(&mut self.weapon_selection.assigned_ordinary) { return false; }
        world.commit_weapon_change(self.set_mode, false);
        kq8_core::connor_inventory::weapon_mode_assigned(world);
        true
    }

    #[allow(clippy::too_many_arguments)]
    fn ready_set_with_origin(&mut self, list: Option<String>, mode: WeaponMode, item: Option<String>, at_once: bool, shift: bool, script: bool, ordinary: bool) -> String {
        weapon_entry::enter(&mut self.walker, &self.movements, &mut self.weapon_target,
            &mut self.target_mode, &mut self.ready_item, &mut self.weapon_selection,
            &mut self.pending_set, &mut self.weapon_set, &mut self.set_mode,
            &mut self.held_walk, &mut self.readying, &mut self.log, &self.updates,
            list, mode, item, at_once, shift, script, ordinary, None)
    }
    /// The movement set switches (5d fix 10; `ranged-weapons.md` rule 8),
    /// with his hand mode (`pushing.md`: sword 0, bow 1, empty hands 4;
    /// `conversation.md` rule 7, gestures, pushing) and the pointer's mode
    /// (rule 11).
    fn switch_set(&mut self, list: Option<String>, mode: WeaponMode) {
        self.walker.hand_mode = if mode == WeaponMode::None { kq8_core::connor::EMPTY_HANDS } else { mode.number() };
        self.weapon_set = list;
        self.set_mode = mode;
    }

    fn assign_swap_set(&mut self, list: Option<String>, mode: WeaponMode, ordinary: bool) {
        self.switch_set(list, mode);
        self.weapon_selection.pending_ordinary = false;
        self.weapon_selection.assigned_ordinary |= ordinary;
    }

    /// After his own update: the waiting set switch when its list item
    /// starts (or the list ended or was replaced); the swap is over when
    /// the Special state is.
    fn weapon_step(&mut self) {
        if let Some((set, mode, at)) = self.pending_set.clone() {
            if self.walker.mode != Mode::Special || self.walker.special_at >= at {
                self.pending_set = None;
                let ordinary = self.weapon_selection.pending_ordinary;
                self.assign_swap_set(set, mode, ordinary);
                let n = self.updates;
                self.log.detail(format!("connor update {n}: weapon: the set switches now ({:?}, {})", self.weapon_set, mode.name()));
            }
        }
        if self.readying && self.walker.mode != Mode::Special {
            self.readying = false;
            self.walker.restore_swap_owner(false);
            // characters.md rule 11 (Q155): a swap before the choice ends in
            // a fresh Choice: StartChoice again, the points measured again.
            // Ordinary completion already arbitrated the remembered Choice
            // synchronously; do not queue a second entry callback here.
            // Q141: the scripted walk held during the swap starts now.
            if let Some(a) = self.held_walk.take() {
                let line = self.walker.start_auto(a);
                self.log.detail(format!("connor update {}: weapon: the swap is over: {line} (Q141)", self.updates));
            }
        }
    }

    /// Keep the assignment and its inventory side effect at the same
    /// production completion boundary; no later frame-based retry.
    fn finish_weapon_step(&mut self, world: Option<&mut kq8_core::active::WorldState>) {
        if let Some(world) = world.as_deref() { self.prepare_pending_weapon_list(world); }
        self.weapon_step();
        if let Some(world) = world { self.apply_weapon_assignment(world); }
    }

    /// `ranged-weapons.md` rule 5 (M5 5f-3): a request is taken only while
    /// he stands or moves (our Free mode), not while a swap plays; the
    /// landings `jumprun` / `jumpstop` play in Free mode but are the
    /// landing (the user's checks, 5c fixes 2, 3). `Err`: why not.
    pub fn may_ready(&self) -> Result<(), String> {
        let w = &self.walker;
        if self.readying {
            return Err("a weapon swap plays".into());
        }
        if w.mode != Mode::Free {
            return Err(format!("mode {}", w.mode.name()));
        }
        let landing = |n: &str| n.eq_ignore_ascii_case("jumprun") || n.eq_ignore_ascii_case("jumpstop");
        if landing(w.movement) || w.playing.is_some_and(|t| landing(t.via)) {
            return Err(format!("the landing {} plays", w.movement));
        }
        Ok(())
    }

    pub(crate) fn weapon_swap_in_progress(&self) -> bool { self.readying }

    /// The scripted player can request another aimed click. The ordinary
    /// world-click handler still decides whether the click is accepted.
    pub(crate) fn ready_for_aim(&self) -> bool {
        self.walker.mode == kq8_core::connor::Mode::Free && self.walker.special.is_empty()
            && self.shot.is_none() && !self.hands_off
    }

    /// His full turn now: the lean about his forward axis, then his
    /// heading (as he is drawn; `ranged-weapons.md` rule 23).
    pub fn turn_matrix(&self) -> [[f32; 3]; 3] {
        let (_, heading, _, bank) = self.current;
        self.turn_matrix_at(heading, bank)
    }

    fn turn_matrix_at(&self, heading: f32, bank: f32) -> [[f32; 3]; 3] {
        let [pitch, roll, _] = self.placement.angles;
        let lean = kq8_data::objects::rotation([0.0, bank, 0.0]);
        let r = kq8_data::objects::rotation([pitch, roll, heading]);
        std::array::from_fn(|i| std::array::from_fn(|j| (0..3).map(|k| lean[i][k] * r[k][j]).sum()))
    }

    /// `anim-scripts.md` rule 16 (Q167; C-3): the `Inv <item>` items his
    /// Special list reached since the last call: the item as written, the
    /// part of his pose named like it (the last frame of the movement
    /// before it) in the world, his place and turn (from where he is
    /// drawn), and that frame for the log.
    pub fn take_inv_laid(&mut self) -> Vec<(String, Option<kq8_data::shape::Transform>, kq8_data::shape::Transform, String)> {
        let laid = std::mem::take(&mut self.walker.inv_laid);
        let owner = kq8_data::shape::Transform { flags: 0, m: self.turn_matrix(), p: self.mover.position };
        laid.into_iter()
            .map(|(item, movement)| {
                let m = self.drawn(movement);
                let frame = m.map_or(0, |m| m.frames.saturating_sub(1));
                let key = kq8_core::fight::drop_part_name(&item);
                let part = m.and_then(|m| m.parts.get(frame)).and_then(|p| p.iter().find(|(n, _)| n.eq_ignore_ascii_case(key))).map(|(_, t)| kq8_core::door::chain(&owner, t));
                (item, part, owner, format!("'{movement}' frame {frame}"))
            })
            .collect()
    }

    /// The named part `part` of `movement`'s frame at `phase` (rule 24).
    pub fn part_at(&self, movement: &str, phase: f32, part: &str) -> Option<([f32; 3], String)> {
        self.part_transform_at(movement, phase, part).map(|(t, how)| (t.p, how))
    }

    pub fn part_transform_at(&self, movement: &str, phase: f32, part: &str) -> Option<(kq8_data::shape::Transform, String)> {
        let m = self.drawn(movement)?;
        let frame = m.movement_loop.frame_at(phase);
        let place = m.parts.get(frame)?.iter().find(|(n, _)| n.eq_ignore_ascii_case(part))?.1;
        Some((place, format!("its part '{part}' in frame {frame} of '{movement}'")))
    }

    /// Where his named part `part` is in the world now, in the frame
    /// playing (`potions.md` rule 20: the shield's orbit centre, M5 5g-4).
    pub fn part_now(&self, part: &str) -> Option<[f32; 3]> {
        let (o, _) = self.part_at(self.walker.movement, self.walker.phase, part)?;
        let (r, feet) = (self.turn_matrix(), self.mover.position);
        Some(std::array::from_fn(|k| feet[k] + o[0] * r[0][k] + o[1] * r[1][k] + o[2] * r[2][k]))
    }

    /// `ranged-weapons.md` rule 20 (M5 5f-5): a shot click with the ranged
    /// weapon ready, aim point `aim` (rules 16, 18). He turns toward it
    /// (the automatic turn, 3.5 rad/s; we are always in third person);
    /// more than 45° off his facing the shot waits until the turn has 3
    /// updates or fewer to go; otherwise it is asked at once. Returns the
    /// line for `fight.log`.
    pub fn shot_click(&mut self, list: &str, aim: [f32; 3]) -> String {
        use kq8_core::connor_auto::{heading_towards, wrap, AutoKind, AutoMove};
        let wanted = kq8_core::connor::special_movement_name(list, "attack");
        let Some(movement) = self.movements.iter().find(|m| m.name.eq_ignore_ascii_case(&wanted)).map(|m| m.name) else {
            return format!("no {wanted} loaded: no shot");
        };
        let off = wrap(heading_towards(self.mover.position, [aim[0], aim[1]]) - self.walker.heading);
        let turn = self.walker.start_auto(AutoMove::new(AutoKind::Point, [aim[0], aim[1]], None));
        let waits = off.abs() > kq8_core::weapons::SHOT_WAIT_ANGLE;
        if self.shot.as_ref().is_some_and(|s| s.waiting) {
            self.log.detail(format!("connor update {}: a new click: the shot waiting for the turn is lost (rule 20)", self.updates));
        }
        // A shot already playing stays; only a waiting one is replaced.
        if self.shot.as_ref().is_some_and(|s| s.started) {
            let line = self.ask_shot(movement, aim);
            return format!("{:.0} deg off his facing; {turn}; {line}", off.to_degrees());
        }
        self.shot = Some(Shot { movement, aim, waiting: waits, started: false });
        let line = if waits { "more than 45 deg off: the shot waits until 3 updates of turn are left (rule 20)".to_string() } else { self.ask_shot(movement, aim) };
        format!("{:.0} deg off his facing; {turn}; {line}", off.to_degrees())
    }

    /// `azriel-hammer.md` rules 2-4 (M6 6b-3): a throw click with the hammer
    /// ready, aim point `aim` (after `ranged-weapons.md` rules 13-18). Only
    /// from standing or moving, not kept otherwise; he turns toward the aim
    /// point (the automatic turn) with no waiting; handsOff on; `attack`.
    /// Returns the line for `fight.log`.
    pub fn throw_click(&mut self, list: &str, aim: [f32; 3]) -> String {
        use kq8_core::connor_auto::{heading_towards, wrap, AutoKind, AutoMove};
        if self.throw.is_some() {
            return "a throw goes on: nothing (rule 4)".into();
        }
        if let Err(why) = self.may_ready() {
            return format!("not standing or moving ({why}): no throw, the click is not kept (rule 2)");
        }
        let find = |word: &str| {
            let wanted = kq8_core::connor::special_movement_name(list, word);
            self.movements.iter().find(|m| m.name.eq_ignore_ascii_case(&wanted)).map(|m| m.name)
        };
        let (Some(attack), Some(wait), Some(catch)) = (find("attack"), find("wait"), find("catch")) else {
            return format!("{list} lacks attack, wait or catch: no throw");
        };
        let off = wrap(heading_towards(self.mover.position, [aim[0], aim[1]]) - self.walker.heading);
        let turn = if self.first_person {
            "first-person aim: no turn (rule 2)".to_string()
        } else {
            self.walker.start_auto(AutoMove::new(AutoKind::Point, [aim[0], aim[1]], None))
        };
        let was = self.walker.movement;
        self.walker.throw_play(attack);
        self.hands_off = true;
        self.throw = Some(Throw { attack, wait, catch, aim, back: false, from_update: self.updates });
        let line = format!(
            "{:.0} deg off his facing; {turn}, no waiting (rule 2); from '{was}': the hammer-throw state, handsOff on (keys and clicks; the panels and the pointer unchanged: stand-in, Q148 e), '{attack}' starts (rule 3)",
            off.to_degrees()
        );
        self.log.detail(format!("connor update {}: throw: {line}", self.updates));
        line
    }

    /// ranged-weapons.md section 8: away in his current set, throw in his
    /// own set, and (if armed on entry) out in the remembered set.
    pub fn start_rock_throw(&mut self, file: String, aim: [f32; 3], saved_projectile: Option<String>) -> bool {
        if self.may_ready().is_err() || self.hands_off {
            return false;
        }
        let Some(away) = self.drawn("away").map(|m| m.name) else { return false };
        let Some(throw) = find(&self.movements, None, "throw").map(|m| m.name) else { return false };
        let out = (self.set_mode != WeaponMode::None).then(|| self.drawn("out").map(|m| m.name)).flatten();
        self.swing = None;
        self.shot = None;
        self.rock = Some(RockThrow { file, aim, throw, out, saved_list: self.weapon_set.clone(), saved_mode: self.set_mode, saved_projectile });
        self.walker.throw_play(away);
        true
    }

    pub fn rock_step(&mut self, active: &mut kq8_core::active::Active) -> Option<Option<String>> {
        let Some(r) = self.rock.take() else { return None };
        let ended = std::mem::take(&mut self.throw_ended);
        if !ended.contains(&self.walker.movement) {
            self.rock = Some(r);
            return None;
        }
        if Some(self.walker.movement) == r.out {
            self.dispatch_state(active, kq8_core::active::Request::ConnorTransition(kq8_core::conversation::StateRequest::Wait));
        } else if self.walker.movement == r.throw {
            if self.secondary_rock_finished() {self.redraw_from_walker();return None;}
            let projectile = r.saved_projectile.clone();
            active.world.connor_projectile = projectile.clone();
            self.switch_set(r.saved_list.clone(), r.saved_mode);
            if let Some(out) = r.out {
                self.walker.throw_play(out);
                self.rock = Some(r);
            } else {
                self.dispatch_state(active, kq8_core::active::Request::ConnorTransition(kq8_core::conversation::StateRequest::Wait));
            }
            self.redraw_from_walker();
            return Some(projectile);
        } else {
            let projectile = r.file.clone();
            active.world.connor_projectile = Some(projectile.clone());
            self.switch_set(None, WeaponMode::None);
            self.walker.throw_play(r.throw);
            self.rock = Some(r);
            self.redraw_from_walker();
            return Some(Some(projectile));
        }
        self.redraw_from_walker();
        None
    }

    /// Rule 9 (M6 6b-3): the hammer came back: `catch` at once, from
    /// `wait` or cutting `attack` short (the user's check in the original,
    /// Q148 c: against a wall he catches it as soon as it leaves his hand).
    /// Returns the line for `fight.log`.
    pub fn throw_caught(&mut self, how: &str) -> String {
        let Some(t) = self.throw.as_mut() else {
            return format!("{how}: he is not throwing: nothing");
        };
        t.back = true;
        let secs = (self.updates - t.from_update) as f64 / kq8_core::UPDATES_PER_SECOND;
        if self.walker.mode != Mode::Throw || self.walker.movement == t.catch {
            return format!("{how}: '{}' plays already or he is not in the throw state ({secs:.2} s after the click)", t.catch);
        }
        let (c, attack, was, phase) = (t.catch, t.attack, self.walker.movement, self.walker.phase);
        self.walker.throw_play(c);
        // Drawn from its start at once (as the rope's, 6a fix).
        self.redraw_from_walker();
        let cut = if was == attack { format!(", '{was}' cut short at {phase:.3} (the user's check, Q148 c)") } else { String::new() };
        format!("{how}: '{c}' starts{cut}, {secs:.2} s after the click (rule 3)")
    }

    /// Rule 3 (M6 6b-3), each update after his own: `attack` ended ->
    /// `wait` (or `catch` if the hammer is back); `catch` ended -> handsOff
    /// off, standing. Returns the line for `fight.log`.
    pub fn throw_step(&mut self, active: &mut kq8_core::active::Active) -> Option<String> {
        let ended = std::mem::take(&mut self.throw_ended);
        let t = self.throw.clone()?;
        let mut lines = Vec::new();
        for e in ended {
            // Not when the hammer's return already cut it short (Q148 c).
            if e == t.attack && self.walker.movement == t.attack {
                let next = if t.back { t.catch } else { t.wait };
                self.walker.throw_play(next);
                self.redraw_from_walker();
                lines.push(format!("'{e}' ended: '{next}' (rule 3)"));
            } else if e == t.catch {
                self.throw = None;
                self.hands_off = false;
                // Open Throw's gate while it still owns the walker. Its
                // Wait proposal can discard Talk or admit pending Special/Die.
                self.dispatch_state(active, kq8_core::active::Request::ConnorTransition(kq8_core::conversation::StateRequest::Wait));
                let again = self.keys_sent_again();
                let secs = (self.updates - t.from_update) as f64 / kq8_core::UPDATES_PER_SECOND;
                lines.push(format!("'{e}' ended: handsOff off ({again}), standing; the throw took {secs:.2} s (rule 3)"));
            }
        }
        if lines.is_empty() {
            return None;
        }
        let line = lines.join("; ");
        self.log.detail(format!("connor update {}: throw: {line}", self.updates));
        Some(line)
    }

    /// Rule 20 (M5 5f-6): his updates as seconds.
    pub(crate) fn clock(&self) -> f64 {
        self.updates as f64 / kq8_core::UPDATES_PER_SECOND
    }

    /// Rule 20: the shot is asked. Standing (our Free mode, no movement
    /// key): `attack` only if his movement can be cut short (a click
    /// during `attack` does nothing). Moving (M5 5f-6): no `attack`; if
    /// his `attackDelay` (0.5 s) has passed since the last shot the bolt
    /// leaves at once from the frame playing, and a run becomes a walk
    /// for 1 s.
    fn ask_shot(&mut self, movement: &'static str, aim: [f32; 3]) -> String {
        use kq8_core::connor::SpecialStep;
        if self.intent.forward != 0 && self.walker.mode == Mode::Free {
            self.shot = None;
            let now = self.clock();
            if now + 1e-6 < self.next_moving_shot {
                return format!("moving: the last shot was less than 0.5 s ago (next at {:.2} s, now {now:.2} s): nothing (rule 20)", self.next_moving_shot);
            }
            self.next_moving_shot = now + MOVING_SHOT_DELAY;
            let run = if self.intent.run {
                self.intent.run = false;
                self.run_back_at = Some(now + 2.0 * MOVING_SHOT_DELAY);
                "; he was running: he walks, the run comes back 1 s after the last moving shot".to_string()
            } else if self.run_back_at.is_some() {
                self.run_back_at = Some(now + 2.0 * MOVING_SHOT_DELAY);
                "; the run comes back 1 s from now".to_string()
            } else {
                String::new()
            };
            self.shot_cues.push((self.walker.movement, self.walker.phase, true));
            self.moving_aim = Some(aim);
            let line = format!("moving ('{}' at {:.4}): the bolt leaves at once, no attack; the next moving shot at {:.2} s{run} (rule 20)", self.walker.movement, self.walker.phase, self.next_moving_shot);
            self.log.detail(format!("connor update {}: shot: {line}", self.updates));
            return line;
        }
        let can = {
            let w = &self.walker;
            let shooting = self.shot.as_ref().is_some_and(|s| s.started && w.mode == Mode::Special && w.movement == s.movement);
            !shooting && w.keys_choose() && w.playing.is_none() && self.movement_loop(w.movement).is_none_or(|l| w.current_interruptible(l))
        };
        if !can {
            if !self.shot.as_ref().is_some_and(|s| s.started) {
                self.shot = None;
            }
            return format!("standing: '{}' can't be cut short (mode {}): no shot (rule 20)", self.walker.movement, self.walker.mode.name());
        }
        let notes = self.walker.start_special(vec![SpecialStep::Play(movement, "attack".into())]);
        self.shot = Some(Shot { movement, aim, waiting: false, started: true });
        let line = format!("standing: '{movement}' starts ({}); the bolt leaves at its do cue (rule 20)", notes.join("; "));
        self.log.detail(format!("connor update {}: shot: {line}", self.updates));
        line
    }

    /// Each update after his own (rule 20): a waiting shot is asked when
    /// the turn has 3 updates or fewer to go (lost if the turn was
    /// replaced or cancelled); a shot whose `attack` ended is over.
    pub fn shot_step(&mut self) -> Option<String> {
        use kq8_core::connor_auto::{heading_towards, wrap};
        let s = self.shot.clone()?;
        if s.waiting {
            let Some(auto) = &self.walker.auto else {
                self.shot = None;
                return Some("the turn was replaced or cancelled: the waiting shot is lost (rule 20)".into());
            };
            if auto.target != [s.aim[0], s.aim[1]] {
                self.shot = None;
                return Some("another turn order: the waiting shot is lost (rule 20)".into());
            }
            let left = wrap(heading_towards(self.mover.position, [s.aim[0], s.aim[1]]) - self.walker.heading);
            let per_update = kq8_core::connor_auto::AUTO_TURN_RATE / kq8_core::UPDATES_PER_SECOND as f32;
            if left.abs() > kq8_core::weapons::SHOT_TURN_UPDATES * per_update + 1e-4 {
                return None;
            }
            let line = self.ask_shot(s.movement, s.aim);
            return Some(format!("{:.2} rad of turn left (3 updates or fewer): {line}", left.abs()));
        }
        if s.started && (self.walker.mode != Mode::Special || self.walker.movement != s.movement) {
            self.shot = None;
            // Rule 20: the end of a standing `attack` also sets the next
            // moving shot.
            self.next_moving_shot = self.clock() + MOVING_SHOT_DELAY;
            return Some(format!("'{}' is over: the next shot can start (no extra delay); the next moving shot at {:.2} s (rule 20)", s.movement, self.next_moving_shot));
        }
        None
    }

    /// Rule 20, "Do not reproduce" (the simpler way): the run comes back
    /// 1 s after the last moving shot.
    pub fn run_back_step(&mut self) -> Option<String> {
        let at = self.run_back_at?;
        if self.clock() + 1e-6 < at {
            return None;
        }
        self.run_back_at = None;
        self.intent.run = true;
        Some(format!("1 s after the last moving shot: the run is switched on again (rule 20, the simpler way of Do not reproduce) at {:.2} s", self.clock()))
    }

    /// Each update after his own (M5 5c-5): a swing that waited for his
    /// turn starts when the turn is over; a swing that ended (or was
    /// replaced) is forgotten. Returns a line for `fight.log`.
    pub fn swing_step(&mut self) -> Option<String> {
        let s = self.swing.as_mut()?;
        if s.waiting {
            // Rule 32: when the turn has 8 updates or fewer to go (or is
            // over).
            let left = kq8_core::connor_auto::wrap(kq8_core::connor_auto::heading_towards(self.mover.position, s.point) - self.walker.heading);
            let per_update = kq8_core::connor_auto::AUTO_TURN_RATE / kq8_core::UPDATES_PER_SECOND as f32;
            if self.walker.auto.is_some() && left.abs() > SWING_TURN_UPDATES * per_update + 1e-4 {
                return None;
            }
            s.waiting = false;
            let m = s.movement;
            self.walker.start_special(vec![kq8_core::connor::SpecialStep::Play(m, kq8_core::connor::plain_movement_name(m).to_string())]);
            return Some(format!("{:.2} rad of turn left (8 updates or fewer): '{m}' starts (rule 32)", left.abs()));
        }
        if self.walker.mode != Mode::Special || self.walker.movement != s.movement {
            let m = s.movement;
            self.swing = None;
            return Some(format!("'{m}' is over: the next click can swing"));
        }
        None
    }

    pub fn wait_retains_stop(&self) -> bool {
        if self.walker.pre_special_stop { return true; }
        !self.readying && self.swing.as_ref().is_none_or(|s| s.waiting)
            && self.shot.as_ref().is_none_or(|s| !s.started)
            && self.walker.reaction.is_none()
            && self.walker.state_wanted.is_none_or(|m| m.eq_ignore_ascii_case("stop"))
    }

    pub fn pre_special(&mut self, at: &str) -> String {
        self.walker.pre_special();
        let line = format!("preSpecial: current {} phase {:.6}, owner {} retained; interruptible, remembers Stop",
            self.walker.movement, self.walker.phase, self.walker.mode.name());
        self.log.detail(format!("connor update {}: {line} ({at})", self.updates));
        line
    }

    /// Admit the waiting state during the real end handler, before a new
    /// update spends a tick standing in the replay's temporary Special.
    pub fn release_pending_die_after_end(&mut self, ended: &str, world: &mut kq8_core::active::WorldState) -> bool {
        let w = &self.walker;
        if w.mode != Mode::Special || w.special_at + 1 != w.special.len()
            || !(self.readying || self.swing.is_some() || self.shot.is_some())
            || w.phase < 1.0 || !kq8_core::connor::plain_movement_name(w.movement).eq_ignore_ascii_case(ended) {
            return false;
        }
        let bank = self.weapon_set.as_deref();
        let movements = &self.movements;
        let loops = |n: &str| find(movements, bank, n).map(|m| &m.movement_loop);
        self.walker.enter_wait(&loops);
        self.finish_weapon_step(Some(world));
        self.swing_step();
        self.shot_step();
        true
    }

    fn request_death_movement(&mut self, name: &'static str) -> String {
        let bank = self.weapon_set.as_deref();
        let movements = &self.movements;
        let loops = |n: &str| find(movements, bank, n).map(|m| &m.movement_loop);
        let notes = self.walker.request_die_movement(name, &loops);
        self.turn_keys.turn = 0;
        self.intent.turn = 0;
        self.redraw_from_walker();
        notes.join("; ")
    }

    pub fn complete_death(&mut self, active: &mut kq8_core::active::Active, die_now: bool) {
        let bank = self.weapon_set.as_deref();
        let movements = &self.movements;
        let loops = |n: &str| find(movements, bank, n).map(|m| &m.movement_loop);
        if die_now {
            active.enter_scripted_death(&mut self.walker, &mut self.mover, &loops);
        } else {
            active.complete_connor_death(&mut self.walker, &mut self.mover, &loops);
        }
    }

    /// Select the original list's movement on accepted Die entry (Q192).
    pub fn die_from_hit(&mut self, kind: kq8_core::fight::HitKind) -> String {
        use kq8_core::fight::HitKind;
        // An attack still waiting for an automatic turn has not selected an
        // attack movement. A genuine Wait attack must finish before entry.
        if self.shot.as_ref().is_some_and(|s| s.waiting && !s.started) {
            self.log.detail(format!("connor update {}: Die entered while the ranged aim was still turning", self.updates));
        }
        self.swing = None;
        self.shot = None;
        let final_name = match kind {
            HitKind::Normal => "die",
            HitKind::Projectile if self.drawn("projdie").is_some() => "projdie",
            HitKind::Projectile => "die",
            HitKind::Fire => "firedie",
            HitKind::Ice => "icedie",
        };
        let first = if matches!(kind, HitKind::Fire | HitKind::Ice) { "dropweapon" } else { final_name };
        let names: Vec<_> = if first == final_name { vec![first] } else { vec![first, final_name] };
        self.walker.death = self.drawn(final_name).map(|m| m.name);
        self.walker.mode = Mode::CombatDie;
        let note = match self.drawn(first).map(|m| m.name) {
            Some(name) => self.request_death_movement(name),
            None => format!("missing {first} in the active list"),
        };
        let line = format!("dies ({}): plays {names:?}, Die owns the animation ({note})", kind.name());
        self.log.detail(format!("connor update {}: {line}", self.updates));
        line
    }

    /// Receives the actual ended name, after common pending-animation work.
    /// Only the recognized final end enters the shared completion action.
    pub fn death_movement_ended(&mut self, ended: &str) -> bool {
        if self.walker.mode != Mode::CombatDie { return false; }
        if ended.eq_ignore_ascii_case("dropweapon") {
            if let Some(name) = self.walker.death {
                self.request_death_movement(name);
            }
            return false;
        }
        ["die", "projdie", "firedie", "icedie"].iter().any(|name| ended.eq_ignore_ascii_case(name))
    }

    /// `KQMonster::setState Connor special <items>` (`anim-scripts.md`
    /// rule 16): the items worked out against the movements loaded (his
    /// own and the Special lists'), then the Special state. Returns a
    /// line for the script logs.
    pub fn start_special(&mut self, items: &str, at: &str) -> String {
        let movements = &self.movements;
        let current_set = self.weapon_set.as_deref();
        let resolve = |list: Option<&str>, word: &str| -> Option<&'static str> {
            match list {
                Some(file) => {
                    let wanted = kq8_core::connor::special_movement_name(file, word);
                    movements.iter().find(|m| m.name.eq_ignore_ascii_case(&wanted)).map(|m| m.name)
                }
                None => find(movements, current_set, word).map(|m| m.name),
            }
        };
        let steps = kq8_core::connor::special_steps(items, &resolve);
        let plays: Vec<&str> = steps.iter().filter_map(|s| if let kq8_core::connor::SpecialStep::Play(n, _) = s { Some(*n) } else { None }).collect();
        let line = format!("special {items}: plays {plays:?}");
        let notes = self.walker.start_special(steps);
        self.log.detail(format!("connor update {}: KQMonster::setState Connor special {items} ({at}): {}", self.updates, notes.join("; ")));
        line
    }

    /// `KQMonster::setState Connor Wait` (`characters.md` rule 22, Q160):
    /// his walker enters Wait afresh and asks for `Stop`. Returns a line for
    /// the log.
    pub fn enter_wait(&mut self, at: &str) -> String {
        let movements = &self.movements;
        let loops = |n: &str| movements.iter().find(|m| m.name == n).map(|m| &m.movement_loop);
        let notes = self.walker.enter_wait(&loops);
        self.log.detail(format!("connor update {}: setState Wait ({at}): {}", self.updates, notes.join("; ")));
        format!("setState Wait: {}; now '{}' phase {:.4}", notes.join("; "), self.walker.movement, self.walker.phase)
    }

    /// A script's `KQAnimPlayEvent <movement>` to Connor (`anim-scripts.md`
    /// rules 4-5): his walker asks for it by name (capitals ignored). A
    /// name not in his list: nothing (**stand-in**; rule 5 says movement 0
    /// for objects, not checked for his list). Returns a line for the log.
    pub fn script_anim(&mut self, name: &str, at: &str) -> String {
        let movements = &self.movements;
        let Some(wanted) = movements.iter().find(|m| m.name.eq_ignore_ascii_case(name)).map(|m| m.name) else {
            return format!("KQAnimPlayEvent {name}: not in his movement list; nothing (stand-in)");
        };
        let loops = |n: &str| movements.iter().find(|m| m.name == n).map(|m| &m.movement_loop);
        let before = (self.walker.movement, self.walker.phase);
        let notes = self.walker.script_request(wanted, &loops);
        // A movement switched at once is drawn from its own phase now, not
        // the old movement's (the user's check, 2026-10-31: Death.cs's
        // `teleportup` was drawn at `stop`'s 0.77 for one update).
        if (self.walker.movement, self.walker.phase) != before {
            self.current.2 = self.walker.phase;
            self.previous.2 = self.walker.phase;
            self.phase_step = self.phase_step_now();
        }
        self.log.detail(format!("connor update {}: KQAnimPlayEvent {wanted} ({at}): {}; drawn from phase {:.4}", self.updates, notes.join("; "), self.current.2));
        format!("KQAnimPlayEvent {wanted}: {}; now '{}' phase {:.4}", notes.join("; "), self.walker.movement, self.walker.phase)
    }

    /// `move Connor <flags> x y z rx ry rz` from a script (M3 3k-1,
    /// `objects.md` "(d)"): his position set or added, his heading (rz)
    /// set or added; no collision passes; the mover's state is kept. Then
    /// the move step's own vertical bookkeeping (one gravity step, the
    /// terrain raise; refined Q92), and when the script ran **inside his
    /// update** (a `Push` call, `pushing.md` rule 11) the rest of that
    /// update: the down pass and the ground check (M3 3l-1). Returns a
    /// line for the script logs.
    #[allow(clippy::too_many_arguments)]
    pub fn move_to(&mut self, flags: u32, position: [f32; 3], turn: [f32; 3], at: &str, world: &dyn MoverWorld, inside: bool) -> String {
        let old = (self.mover.position, self.walker.heading);
        let [pitch, roll, _] = self.placement.angles;
        let placed = kq8_core::collide::Placement { position: old.0, rotation: kq8_data::objects::rotation([pitch, roll, old.1]) };
        let (moved, note) = kq8_core::active::moved_placement(placed, flags, position, turn);
        self.mover.position = moved.position;
        // The established relative-turn rule composes only a world-Z turn.
        // Preserve the walker's unwrapped heading for existing script users.
        self.placement.angles = if flags & 2 == 0 { turn }
            else if note.is_none() { [pitch, roll, old.1 + turn[2]] } else { [pitch, roll, old.1] };
        self.walker.heading = self.placement.angles[2];
        let mut tilt = note.map_or_else(String::new, |reason| format!(" ({reason})"));
        // A script has prepared him for a scene (`preSpecial`) and now turns
        // him itself: what was left of the turn of his last swing or click
        // must not go on (ours: it swung the Henchman's whole death round).
        use kq8_core::connor_auto::{AutoKind, AutoPhase};
        if self.walker.pre_special_stop && flags & 2 == 0
            && self.walker.auto.as_ref().is_some_and(|a| a.kind == AutoKind::Point && a.phase == AutoPhase::Turning && a.cue.is_none()) {
            self.walker.auto = None;
            tilt += " (his unfinished automatic turn dropped)";
        }
        let set = self.mover.position;
        let drop = self.mover.after_move(world);
        let mut rest = format!("; the move step: gravity step {drop:.1} -> z {:.1}", self.mover.position[2]);
        if inside {
            let r = self.mover.rest_of_update(world);
            let on = r.hits.iter().find(|h| h.pass == "down").map_or(r.check.to_string(), |h| format!("{} ({})", h.hit.what, h.result));
            rest += &format!(
                "; inside his update (a trap touch or a Push call): the rest of it: drop {:.1}, step-down 325, down pass on {on} -> z {:.1}, on ground {}",
                r.drop, self.mover.position[2], self.mover.on_ground
            );
        } else {
            rest += "; outside his update: he falls from there";
        }
        // No blending from the old place in the drawing.
        self.current = (self.mover.position, self.walker.heading, self.walker.phase, self.walker.bank);
        self.previous = self.current;
        let line = format!(
            "moved Connor from ({:.0}, {:.0}, {:.0}) heading {:.3} to ({:.0}, {:.0}, {:.0}) heading {:.3}{tilt}{rest}",
            old.0[0], old.0[1], old.0[2], old.1, set[0], set[1], set[2], self.walker.heading
        );
        self.log.detail(format!("connor update {}: {line} ({at})", self.updates));
        line
    }

    /// The share of the movement playing now that one update plays, for
    /// blending the drawn frame between updates.
    fn phase_step_now(&self) -> f32 {
        self.movement_loop(self.walker.movement).map_or(0.0, |l| {
            let time = l.play_time();
            // A one-shot's phase always grows, even played backwards
            // (`undraw`; `frame_at` shows those last frame first): blend
            // forward too (M5 5c fix 2: the put-away jittered).
            let speed = if l.repeat { l.speed } else { l.speed.abs() };
            // Hanging on the rope: the climb is moved by the keys, not
            // blended (rule 22).
            let hanging = self.walker.mode == Mode::Rope && self.walker.rope_hang;
            if time > 0.0 && !matches!(self.walker.mode, Mode::Dead | Mode::ScriptedDie) && !hanging { (1.0 / kq8_core::UPDATES_PER_SECOND) as f32 * speed / time } else { 0.0 }
        })
    }

    /// The movement was switched after his own update (the rope state,
    /// M6 6a fix): what is drawn starts from the walker's movement and
    /// phase now, not from where the old movement ended (which drew the
    /// new one's last frame for one update: the user's check, a snap).
    /// The phase the drawing uses now.
    pub fn drawn_phase(&self) -> f32 {
        self.current.2
    }

    pub fn redraw_from_walker(&mut self) {
        let p = self.walker.phase;
        self.current.2 = p;
        self.previous.2 = p;
        self.current.3 = self.walker.bank;
        self.previous.3 = self.walker.bank;
        self.phase_step = self.phase_step_now();
    }

    /// He is in the rope state (`ropeandhook.md` rules 13–26).
    pub fn roping(&self) -> bool {
        self.rope.is_some()
    }

    /// Puts him at `position` with `heading` at once, not blended from his
    /// old place (the rope state, `ropeandhook.md` rules 15–23).
    pub fn put(&mut self, position: [f32; 3], heading: f32) {
        self.mover.position = position;
        self.walker.heading = heading;
        self.current = (position, heading, self.walker.phase, self.walker.bank);
        self.previous = self.current;
    }

    /// A movement of his by the name the rope state asks for: his own
    /// list's in use (the weapon's first), or `Conrope.anm`'s.
    pub fn rope_movement(&self, anim: kq8_core::rope::Anim) -> Option<&'static str> {
        match anim {
            kq8_core::rope::Anim::Own(n) => self.drawn(n).map(|m| m.name),
            kq8_core::rope::Anim::Rope(n) => {
                let wanted = kq8_core::connor::special_movement_name(kq8_core::rope::ROPE_LIST, n);
                self.movements.iter().find(|m| m.name.eq_ignore_ascii_case(&wanted)).map(|m| m.name)
            }
        }
    }

    /// A movement's loop by its loaded name (for the rope model).
    pub fn loop_of(&self, name: &str) -> Option<&MovementLoop> {
        self.movements.iter().find(|m| m.name == name).map(|m| &m.movement_loop)
    }

    /// `handsOff 0` (`anim-scripts.md` rule 22): every movement key still
    /// held is sent to him again as a press (which clears wall blocks as a
    /// press does), so it acts at once. Returns a line for the log.
    pub fn keys_sent_again(&mut self) -> String {
        let mut sent = Vec::new();
        let keys = [(self.intent.forward == 1, MoveKey::Forward), (self.intent.forward == -1, MoveKey::Back)];
        for (held, key) in keys {
            if held {
                let cleared = self.walker.key_event(key, true);
                sent.push(format!("{key:?} (blocks cleared {cleared:?})"));
            }
        }
        // The held turn key goes down again (Q104 a: a down event).
        sent.extend(self.turn_sent_again());
        if sent.is_empty() { "no movement key held".into() } else { format!("held keys sent again: {}", sent.join(", ")) }
    }

    /// Only the held turn is replayed after animSetHandsOff clears; the
    /// scripted handsOff path above also replays forward/back (rule 23).
    pub fn turn_sent_again(&mut self) -> Option<String> {
        let dir = self.turn_keys.held_last()?;
        let e = self.turn_keys.press(dir, self.hands_off || self.walker.animation_input_lock);
        if e.is_down() { self.walker.turn_press = true; }
        self.intent.turn = self.turn_keys.turn;
        let cleared = if e.is_down() { self.walker.key_event(MoveKey::Turn, true) } else { (false, false) };
        Some(format!("Turn: {e} (blocks cleared {cleared:?})"))
    }

    /// `characters.md` rules 3-4 (Q155): into the Choice state at once,
    /// whatever he is doing (an unfinished jump is ended first): his held
    /// movement and turn keys are cleared and `Stop` plays; the caller then
    /// runs the script with `StartChoice`. The points are measured at his
    /// next update, after that script's `move` (rule 5).
    pub fn enter_choice(&mut self, list: kq8_core::choice::ChoiceList, at: &str) -> String {
        let mut notes = Vec::new();
        if self.walker.mode == Mode::Jump {
            notes.push(self.end_jump(at));
        }
        let was = self.walker.mode.name();
        self.walker.auto = None;
        self.walker.stand_now();
        self.intent.forward = 0;
        self.intent.turn = 0;
        let line = format!(
            "enters the Choice state (was {was}{}): held keys cleared, Stop; {} gets StartChoice; {} point(s) measured at the next update (characters.md rules 3-5)",
            if notes.is_empty() { String::new() } else { format!("; {}", notes.join("; ")) },
            list.script,
            list.points.len()
        );
        self.choice = Some(kq8_core::choice::Choice::new(list));
        self.forced_choice = self.choice.as_ref().map(|c| c.list.clone());
        self.log.detail(format!("connor update {}: {line} ({at})", self.updates));
        line
    }

    /// He is in the Choice state and it is his own state now (not a weapon
    /// swap under way, rule 11).
    pub fn choosing(&self) -> bool {
        self.choice.is_some() && self.walker.mode == Mode::Free && !self.readying
    }

    /// `characters.md` rules 5-12 (Q155), before his update: the points
    /// measured once (rule 6); a forward or back key makes the choice
    /// (rule 7) once (Do not reproduce: not every update), and `DoChoice`
    /// goes to the script with the triple's number (rule 10). After a swap
    /// he is back in a fresh Choice (rule 11). After the choice, any other
    /// state ends it (rule 12). Returns lines for the log.
    fn choice_step(&mut self) -> Vec<String> {
        let mut lines = Vec::new();
        let Some(c) = self.choice.as_ref() else { return lines };
        // Rule 12: the script changed his state after the choice.
        if c.made && (self.walker.mode != Mode::Free || self.readying || self.walker.auto.is_some()) {
            self.choice = None;
            lines.push(format!("leaves the Choice state (mode {}{}; rule 12)", self.walker.mode.name(), if self.readying { ", a weapon swap" } else { "" }));
            return lines;
        }
        if !self.choosing() {
            return lines;
        }
        // A completed swap queues its fresh entry for the next script pass.
        // Its StartChoice must move Connor before we measure the circle.
        if self.choice_calls.iter().any(|args| args.get(1).is_some_and(|kind| kind == "StartChoice")) {
            return lines;
        }
        let at = [self.mover.position[0], self.mover.position[1]];
        let c = self.choice.as_mut().unwrap();
        if c.circle.is_none() {
            let circle = kq8_core::choice::on_circle(at, &c.list.points);
            let shown: Vec<String> = circle.iter().map(|(n, p)| format!("{n} at ({:.0}, {:.0})", p[0], p[1])).collect();
            lines.push(format!("Choice points measured from ({:.0}, {:.0}): {} (rule 6)", at[0], at[1], shown.join(", ")));
            c.circle = Some(circle);
        }
        if c.made || self.hands_off || self.intent.forward == 0 {
            return lines;
        }
        let forward = self.intent.forward > 0;
        let circle = c.circle.as_ref().unwrap();
        if let Some(i) = kq8_core::choice::pick(at, self.walker.heading, forward, circle) {
            let number = circle[i].0.clone();
            requests::commit_choice(&mut self.pending_state, &mut self.forced_choice, &mut c.made, &mut self.choice_calls, number.clone());
            lines.push(format!(
                "{} key: chooses {number} (heading {:.2}, the point nearest {:.0} {}; rule 7); {} gets DoChoice {number} (rule 10)",
                if forward { "forward" } else { "back" },
                self.walker.heading,
                kq8_core::choice::PROBE,
                if forward { "ahead" } else { "behind" },
                c.list.script
            ));
        }
        lines
    }

    /// `KQConner::setRun` from a script (M3 step 3d-3).
    pub fn set_run(&mut self, run: bool, at: &str) {
        let was = self.intent.run;
        self.intent.run = run;
        self.log.detail(format!(
            "connor update {}: run switch {} -> {} ({at})",
            self.updates,
            if was { "on" } else { "off" },
            if run { "on" } else { "off" }
        ));
    }
}

/// Moves the physical pushables Connor pushed this update (M3 3j-2,
/// `pushing.md` rule 4): their colliders (his and the camera's) and their
/// drawn entities. Runs right after `connor_step`.
pub fn push_apply(
    sim: Option<ResMut<ConnorSim>>,
    colliders: Option<ResMut<ObjectColliders>>,
    view: Option<ResMut<crate::terrain_view::ViewBlockerSet>>,
    mut drawn: Query<(&crate::terrain_view::ObjectName, &mut Transform)>,
    mut doors: Option<ResMut<crate::door_view::DoorSim>>,
    shared: Res<Shared>,
) {
    let Some(mut sim) = sim else { return };
    let (mut colliders, mut view) = (colliders, view);
    for movement in std::mem::take(&mut sim.pushed) {
        let (name, d) = (&movement.name, movement.delta);
        if doors.as_ref().is_some_and(|s| s.active.world.is_deleted(name)) { continue; }
        let before = colliders.as_ref().and_then(|c| c.0.iter().find(|b| b.name == *name)).cloned();
        let mut boxes = 0;
        let mut at = None;
        for list in [colliders.as_mut().map(|c| &mut c.0), view.as_mut().map(|v| &mut v.boxes)].into_iter().flatten() {
            for b in list.iter_mut().filter(|b| b.name == *name) {
                for (p, v) in b.placement.position.iter_mut().zip(d) {
                    *p += v;
                }
                at = Some(b.placement);
                boxes += 1;
            }
        }
        let shift = Vec3::from(crate::to_bevy(d, [0.0; 3]));
        let mut entities = 0;
        for (_, mut t) in drawn.iter_mut().filter(|(n, _)| n.0 == *name) {
            t.translation += shift;
            entities += 1;
        }
        // Logical placement precedes the callback (checkDistance/getLoc).
        // The callback may delete or script-move this prop; do not overwrite
        // its request by applying the physical displacement afterwards.
        if let (Some(world), Some(before)) = (doors.as_mut(), before.as_ref()) {
            world.active.prop_moved(before, &movement);
        }
        let line = format!(
            "connor update {}: pushed {name} by ({:.1}, {:.1}, {:.1}): {boxes} collider(s), {entities} drawn part(s) moved; now at {}",
            sim.updates,
            d[0],
            d[1],
            d[2],
            at.map_or("?".into(), |p| format!("({:.1}, {:.1}, {:.1})", p.position[0], p.position[1], p.position[2]))
        );
        if sim.updates % 15 == 0 {
            shared.log.lock().unwrap().detail(&line);
        }
        sim.log.detail(line);
    }
}

/// One update; runs in Bevy's fixed-rate schedule (15 per second).
/// Q98 (`anim-scripts.md` rules 24–25, open question 6; logs only): in
/// the update a scripted walk ends, the walk's phase, its stop transitions
/// and which comes next from that phase; then, once the stop transition
/// has played, the updates it took and how far it carried him.
fn watch_walk_end(sim: &mut ConnorSim, ended: bool) {
    let p = sim.mover.position;
    // This update's number (`sim.updates` grows later in `connor_step`).
    let n = sim.updates + 1;
    if ended {
        let movement = sim.walker.movement;
        let phase = sim.walker.phase;
        let lp = sim.movement_loop(movement);
        let stops: Vec<String> = lp.map_or(Vec::new(), |l| l.transitions.iter().filter(|t| t.to == "stop").map(|t| format!("{} from {:.2}", t.via, t.from)).collect());
        let next = lp.and_then(|l| l.choose_transition(phase, "stop")).map_or("none".to_string(), |(t, d)| format!("{} from {:.2} ({d:.4} of a loop on)", t.via, t.from));
        sim.log.detail(format!(
            "connor update {n}: Q98: the scripted walk ends at ({:.1}, {:.1}), heading {:.3}: {movement} at phase {phase:.4} after this update's move; {movement}'s stop transitions: [{}]; the next from this phase: {next}",
            p[0],
            p[1],
            sim.walker.heading,
            stops.join(", ")
        ));
        sim.walk_end = Some(WalkEnd { update: n, at: p, heading: sim.walker.heading, via: None, first: 0, last: 0, path: 0.0, via_path: 0.0, via_from: p, previous: p });
        return;
    }
    let Some(w) = sim.walk_end.as_mut() else { return };
    let moved = ((p[0] - w.previous[0]).powi(2) + (p[1] - w.previous[1]).powi(2)).sqrt();
    w.path += moved;
    let playing = sim.walker.playing.map(|t| t.via);
    match (w.via, playing) {
        (None, Some(via)) => {
            // It started this update; its share of this update's move is
            // counted with it (the walk played on to the from point first).
            w.via = Some(via);
            w.first = n;
            w.last = n;
            w.via_from = w.previous;
            w.via_path = moved;
        }
        (Some(v), Some(via)) if v == via => {
            w.last = n;
            w.via_path += moved;
        }
        _ => {}
    }
    w.previous = p;
    let done = w.via.is_some() && playing.is_none();
    if done || n > w.update + 60 {
        let w = sim.walk_end.take().expect("watched");
        let straight = ((p[0] - w.at[0]).powi(2) + (p[1] - w.at[1]).powi(2)).sqrt();
        // The transition's own steps in the data (its frames added up, flat).
        let own = |via: &str| {
            sim.drawn(via).map_or("unknown".to_string(), |m| {
                let l = &m.movement_loop;
                let sum = if l.frame_steps.is_empty() { l.step_sum } else { l.frame_steps.iter().fold([0.0; 3], |a, f| [a[0] + f[0], a[1] + f[1], a[2] + f[2]]) };
                format!("{:.1} (left {:.1}, forward {:.1}) over {:.3} s", (sum[0] * sum[0] + sum[1] * sum[1]).sqrt(), sum[0], -sum[1], l.duration)
            })
        };
        let line = match w.via {
            Some(via) => format!(
                "connor update {n}: Q98: {via} (its own steps in the data: {}) played in updates {}-{} ({} updates; the update it started in also played the walk up to its from point): {:.1} along his path from ({:.1}, {:.1}); since the walk ended (update {}): {:.1} along his path, {straight:.1} straight, now at ({:.1}, {:.1}), heading {:.3} -> {:.3}",
                own(via),
                w.first,
                w.last,
                w.last - w.first + 1,
                w.via_path,
                w.via_from[0],
                w.via_from[1],
                w.update,
                w.path,
                p[0],
                p[1],
                w.heading,
                sim.walker.heading
            ),
            None => format!("connor update {n}: Q98: no stop transition seen in 60 updates after the walk ended (update {}); now {}", w.update, sim.walker.movement),
        };
        sim.log.detail(line);
    }
}

#[allow(clippy::too_many_arguments)]
pub fn connor_step(
    sim: Option<ResMut<ConnorSim>>,
    lookup: Option<Res<GroundLookup>>,
    buildings: Option<Res<Buildings>>,
    objects: Option<Res<ObjectColliders>>,
    order: Option<Res<crate::terrain_view::ColliderOrder>>,
    footsounds: Option<Res<FootSounds>>,
    shared: Res<Shared>,
    mut characters: ResMut<crate::door_view::CharacterColliders>,
    mut doors: Option<ResMut<crate::door_view::DoorSim>>,
    modern: Option<Res<crate::modern_camera::ModernCamera>>,
) {
    let (Some(mut sim), Some(lookup)) = (sim, lookup) else { return };
    let sim = &mut *sim;
    let look_left = std::mem::take(&mut sim.look_left);
    if let Some(doors) = doors.as_mut() { sim.finish_talk_request(&mut doors.active); }
    if sim.walker.mode == Mode::ScriptedDie {
        sim.updates += 1;
        return;
    }
    // Asked again each update: a script may have opened a gate.
    let solid_order = objects.as_ref().map(|c| kq8_core::connor_mover::solid_for_connor(&c.0, order.as_ref().map(|o| &o.0[..])));
    let mut scene = MoverScene::new(
        &lookup.0,
        buildings.as_ref().map_or(&[][..], |b| &b.0),
        objects.as_ref().map_or(&[][..], |o| &o.0),
    );
    scene.not_pushable = sim.not_pushable.clone();
    if let Some(doors) = doors.as_ref() {
        // pushing.md "Do not reproduce": an object whose own script answers
        // Connor's touch (Dead City's cracked pillar) is a wall for him, so
        // the touch is a hit and its script hears of it.
        use kq8_core::collide::{PUSHABLE, SCRIPTED_PUSH};
        scene.not_pushable.extend(objects.iter().flat_map(|o| &o.0)
            .filter(|o| o.kind.collision_type & (PUSHABLE | SCRIPTED_PUSH) == PUSHABLE && doors.active.has_contact_script(&o.name))
            .map(|o| o.name.clone()));
        if let Some(tiles) = &doors.active.world.push_tiles {
            if tiles.solved {
                scene.not_pushable.extend(tiles.cells.keys().cloned());
            } else {
                scene.hold_scripted_pushes.extend(tiles.cells.keys().cloned());
            }
        }
    }
    scene.order = solid_order.as_deref();
    // M4 4d-12-3: the characters solid for him now.
    let solid = characters.list.clone();
    scene.characters = &solid;
    if let Some((_, what)) = sim.repeat.filter(|_| !sim.hands_off && !sim.walker.animation_input_lock) {
        let cleared = sim.walker.key_event(what, true);
        if cleared != (false, false) {
            let line = format!("connor update {}: {what:?} held (repeat): blocks cleared (forward, back): {cleared:?}", sim.updates);
            shared.log.lock().unwrap().detail(&line);
            sim.log.detail(line);
        }
    }
    // handsOff (Q89 a stand-in): the keys count as let go (the run
    // switch stays as it is).
    let mut intent = if sim.hands_off { Intent { forward: 0, turn: 0, ..sim.intent } }
        else if sim.walker.animation_input_lock { Intent { turn: 0, ..sim.intent } } else { sim.intent };
    let mut jump = std::mem::take(&mut sim.jump_pressed) && !sim.hands_off;
    // characters.md rules 7-8, 11 (Q155): in the Choice state forward and
    // back choose, he never walks; the turn keys pivot him; before the
    // choice a jump is refused.
    let choice_lines = sim.choice_step();
    if sim.choosing() {
        intent.forward = 0;
        if jump && !sim.choice.as_ref().is_some_and(|c| c.made) {
            jump = false;
            sim.log.detail(format!("connor update {}: Jump refused in the Choice state (characters.md rule 11)", sim.updates));
        }
    }
    // tile-puzzle.md rules 8-15 (D-4): the death-hall stones.
    let tile_lines = sim.tile_step(&mut intent, jump);
    if let Some(d)=doors.as_ref() {sim.secondary_rebuild(&d.active.world);}
    sim.secondary_step(&mut intent,jump);
    sim.scales_step(&mut intent);
    if sim.tile.is_some() || sim.secondary_tile.is_some() || sim.scales.is_some() {
        jump = false;
    } else if let Some(heading) = modern.and_then(|m| m.steer_heading()) {
        sim.steer_by_view(&mut intent, heading);
    } else if doors.as_ref().is_some_and(|d| d.active.world.first_person) {
        sim.turn_by_look(look_left);
    }
    for l in choice_lines.into_iter().chain(tile_lines) {
        let l = format!("connor update {}: {l}", sim.updates);
        shared.log.lock().unwrap().detail(&l);
        sim.log.detail(l);
    }
    let z_before = sim.mover.position[2];
    // Choice owns Free movements, but not the Special movement of a
    // nested weapon swap whose completion restores a fresh Choice.
    let choice_owned_movement = sim.choosing();
    let reaction_before = sim.walker.reaction_playing;
    let animation_was_locked = sim.walker.animation_input_lock;
    let tick = sim.tick_with_state_requests(doors.as_mut().map(|d| &mut d.active), intent, jump, &scene);
    // 5d fix 10: the weapon set switch waiting for its list item.
    sim.finish_weapon_step(doors.as_mut().map(|doors| &mut doors.active.world));
    if sim.walker.mode == Mode::Jump && sim.jump_start_z.is_none() {
        sim.jump_start_z = Some(z_before);
    }
    let kq8_core::connor_update::Tick { step, report, wall_stop, notes: jump_notes, auto_end, auto_turn_ended, jump_completed } = tick;
    if let (Some(movement), Some(doors)) = (jump_completed, doors.as_mut()) {
        let now = doors.active.world.now() as f32;
        doors.active.world.help_prompts.standing_jump_completed(now, movement);
    }
    if sim.secondary_tile.is_some() && matches!(sim.walker.mode,Mode::Dying|Mode::Dead|Mode::CombatDie|Mode::ScriptedDie) {sim.leave_secondary_tile();}
    if animation_was_locked && !sim.walker.animation_input_lock && !sim.hands_off {
        let replay = sim.turn_sent_again().unwrap_or_else(|| "no turn key held".into());
        sim.log.detail(format!("connor update {}: animation input lock cleared; {replay} (anim-scripts.md rule 23)", sim.updates));
    }
    // Q104 a: the end of an automatic turn sets the turn direction to 0;
    // a held turn key is not sent again.
    if auto_turn_ended {
        sim.turn_keys.auto_turn_ended();
        sim.intent.turn = 0;
    }
    // M3 3n-5 (Q98): the end of a scripted walk, logged.
    let walk_ended = auto_end.as_ref().is_some_and(|a| a.why.starts_with("walked") || a.why == "head-on");
    watch_walk_end(sim, walk_ended);
    // M3 3l-2: a scripted turn or walk ended: its cue.
    sim.auto_ends.extend(auto_end);
    // M3 3j-2: physical pushables moved by his move.
    sim.pushed.extend(scene.moved.take());
    // M3 3j-3: scripted pushables pushed: their scripts get Push.
    for t in report.pushes.iter().filter(|t| t.scripted && t.result == kq8_core::connor_mover::PushResult::Push) {
        if scene.hold_scripted_pushes.iter().any(|name| name.eq_ignore_ascii_case(&t.object)) {
            sim.push_tile_contact = Some((t.object.clone(), t.contact_axis));
        }
        if !sim.push_calls.iter().any(|(name, _)| name == &t.object) {
            sim.push_calls.push((t.object.clone(), t.contact_axis));
        }
    }
    // M3 3i-7: a play-once movement ended: for getEndLoop listeners.
    if let Some(e) = step.as_ref().and_then(|s| s.ended) {
        if reaction_before == Some(e) {
            sim.flinch_end = sim.clock();
            sim.log.detail(format!("connor update {}: reaction {e} ended; next ordinary selection strictly after {:.6}",sim.updates,sim.flinch_end+kq8_core::fight::FLINCH_PAUSE));
        }
        sim.ended.push(kq8_core::connor::plain_movement_name(e).to_string());
        sim.secondary_motion_ended(e);
        if choice_owned_movement && sim.choosing() {
            sim.choice_movement_ended(e);
        }
        // M6 6a-3: the rope state's next step (rope_view).
        if sim.walker.mode == Mode::Rope {
            sim.rope_ended.push(e);
        }
        // M6 6b-3: the throw state's next movement (`throw_step`).
        if sim.walker.mode == Mode::Throw {
            sim.throw_ended.push(e);
        }
    }
    // tile-puzzle.md rules 12-14: a tile jump or `teleportdown` that ended
    // in this update is followed now, before he is drawn.
    for l in sim.tile_follow_on() {
        let l = format!("connor update {}: {l} (in the same update)", sim.updates);
        shared.log.lock().unwrap().detail(&l);
        sim.log.detail(l);
    }
    sim.phase_step = sim.phase_step_now();
    let wanted = step.as_ref().map_or([0.0; 3], |s| s.wanted);
    sim.updates += 1;
    sim.previous = sim.current;
    let bank_before = sim.current.3;
    sim.current = (sim.mover.position, sim.walker.heading, sim.walker.phase, sim.walker.bank);
    if let Some(doors) = doors.as_mut() {
        for contact in &report.hits {
            doors.active.connor_contact(&contact.hit.what, contact.hit.normal);
        }
    }
    // M4 4d-12-3: his hits on characters, for characters.log.
    for h in report.hits.iter().filter(|h| h.hit.monster) {
        let at = solid.iter().find(|c| c.name == h.hit.what).map_or([0.0; 3], |c| c.position);
        let (t, n, p) = (h.hit.touch, h.hit.normal, h.hit.position);
        let moved = [sim.current.0[0] - sim.previous.0[0], sim.current.0[1] - sim.previous.0[1]];
        let (want, got) = ((wanted[0] * wanted[0] + wanted[1] * wanted[1]).sqrt(), (moved[0] * moved[0] + moved[1] * moved[1]).sqrt());
        characters.hits.push(format!(
            "update {}: {}: Connor's hit ({} pass, {}): touched with his feet at ({:.1}, {:.1}, {:.1}), {:.1} level from its position; put at ({:.1}, {:.1}, {:.1}); surface direction ({:.3}, {:.3}, {:.3}); angle from head-on {}; this update he wanted {want:.1} and moved {got:.1}: {}",
            sim.updates,
            h.hit.what,
            h.pass,
            h.result,
            t[0],
            t[1],
            t[2],
            ((t[0] - at[0]).powi(2) + (t[1] - at[1]).powi(2)).sqrt(),
            p[0],
            p[1],
            p[2],
            n[0],
            n[1],
            n[2],
            h.angle.map_or("none".into(), |a| format!("{:.1} deg", a.to_degrees())),
            if want < 0.001 { "not walking" } else if got < 0.05 * want { "stayed" } else { "slid" }
        ));
    }
    let m = &sim.mover;
    let down_hit = report.hits.iter().find(|h| h.pass == "down");
    // The drawn ground (the water's surface where there is water).
    let surface_z = scene.water(m.position[0], m.position[1]).map_or("none".into(), |(s, _)| format!("{s:.1}"));
    let normal = |n: Option<[f32; 3]>, i: usize| n.map_or("none".into(), |n| format!("{:.3}", n[i]));
    let line = format!(
        "{} {:.3} {:.1} {:.1} {:.1} {} {} {:.2} {} {} {:.1} {} {} {} {} {} {} {} {} {:.1} {} {:.3} {} {} {} {} {} {:.4} {:.3} {:.1} {:.1} {} {} {} {} {} {} {} {} {} {:.2} {:.2} {} {} {} {:.3}",
        sim.updates,
        sim.updates as f64 / kq8_core::UPDATES_PER_SECOND,
        m.position[0],
        m.position[1],
        m.position[2],
        m.on_ground,
        m.use_gravity,
        m.fall_timer,
        m.air_updates,
        m.state.name(),
        report.drop,
        report.ground.map_or("none".into(), |g| format!("{:.1}", g.0)),
        report.ground.map_or("none".into(), |g| format!("{:.3}", g.1[2])),
        report.began_on_ground,
        normal(report.up_contact, 2),
        report.down.name(),
        normal(report.down_normal, 0),
        normal(report.down_normal, 1),
        normal(report.down_normal, 2),
        report.push,
        report.check,
        m.pull[2],
        intent.forward,
        intent.turn,
        intent.run,
        sim.walker.mode.name(),
        sim.walker.movement,
        sim.walker.heading,
        sim.walker.phase,
        wanted[0],
        wanted[1],
        report.across,
        report.hits.len(),
        down_hit.map_or("none".into(), |h| h.hit.what.replace(' ', "_")),
        down_hit.map_or("none".into(), |h| format!("{:.1}", h.hit.position[2] - h.hit.touch[2])),
        sim.walker.blocked_name(),
        step.as_ref().map_or("none", |s| s.played),
        step.as_ref().map_or("none".into(), |s| format!("{:.4}", s.played_from)),
        step.as_ref().map_or("none".into(), |s| format!("{:.4}", s.played_to)),
        sim.walker.wanted.unwrap_or("none"),
        step.as_ref().map_or(0.0, |s| s.own_step[0]),
        step.as_ref().map_or(0.0, |s| -s.own_step[1]),
        sim.jump_start_z.map_or("none".into(), |z| format!("{:.1}", sim.mover.position[2] - z)),
        m.submerged,
        surface_z,
        sim.walker.bank,
    );
    if sim.walker.mode == Mode::Free {
        sim.jump_start_z = None;
    }
    sim.log.detail(line);
    let mut events = jump_notes;
    events.extend(report.events.iter().cloned());
    if report.up_contact.is_some() {
        events.push(format!("up pass hit the terrain (normal z {})", normal(report.up_contact, 2)));
    }
    if let Some(s) = &step {
        if let Some((from, to)) = s.mode_changed {
            events.push(format!("animation mode {} -> {}", from.name(), to.name()));
            if to == Mode::Dead {
                events.push(format!("{} finished: Die state", sim.walker.death.unwrap_or("jumpdie")));
            }
        }
        events.extend(s.notes.iter().cloned());
        if let Some((from, to)) = s.changed {
            // The version drawn (M5 5c fix): the weapon's with one ready.
            let drawn = sim.drawn(to).map_or("none", |m| m.name);
            events.push(if drawn == to { format!("movement {from} -> {to}") } else { format!("movement {from} -> {to} (drawn: {drawn})") });
        }
        if s.missing {
            events.push(format!("movement {} has no loop loaded; not moving", sim.walker.movement));
        }
    }
    let bank = sim.walker.bank;
    if bank_before == 0.0 && bank != 0.0 {
        events.push(format!("lean starts: {bank:.3} rad ({})", if bank > 0.0 { "left" } else { "right" }));
    } else if bank_before != 0.0 && bank == 0.0 {
        events.push(format!("lean back upright (was {bank_before:.3} rad)"));
    }
    let down_now = down_hit.map_or("none".to_string(), |h| h.hit.what.clone());
    if down_now != sim.last_down && down_now != "none" {
        events.push(format!("standing on {down_now} (was {})", sim.last_down));
    }
    // sound.md rule 39a: the building his steps sound like.
    let down = (down_now != "none").then_some(down_now.as_str());
    let is_building = down.is_some_and(|d| footsounds.as_ref().is_some_and(|f| f.0.contains_key(&d.to_ascii_lowercase())));
    if let Some(line) = sim.step_ground.after_update(down, is_building, sim.mover.use_gravity) {
        events.push(line);
    }
    if down_now != "none" {
        sim.last_down = down_now;
    }
    for h in &report.hits {
        // Floor landings are in the columns. Log exceptional terrain
        // stops too, so a campaign route can distinguish a steep slope
        // from an object or a changed ground tile.
        if (h.hit.what != "terrain" && h.result != "landing")
            || (h.hit.what == "terrain" && matches!(h.result, "head-on" | "3 hits")) {
            events.push(format!(
                "{} pass hit {} ({}): normal ({:.3}, {:.3}, {:.3}), angle {}, put at ({:.1}, {:.1}, {:.1}), touched at ({:.1}, {:.1}, {:.1})",
                h.pass,
                h.hit.what,
                h.result,
                h.hit.normal[0],
                h.hit.normal[1],
                h.hit.normal[2],
                h.angle.map_or("none".into(), |a| format!("{:.1} deg", a.to_degrees())),
                h.hit.position[0],
                h.hit.position[1],
                h.hit.position[2],
                h.hit.touch[0],
                h.hit.touch[1],
                h.hit.touch[2]
            ));
        }
    }
    if let Some((from, to)) = wall_stop {
        events.push(if to == "crash" {
            format!("head-on into a wall: {from} -> {to} from the next update (turn keys turn him; forward, back and run wait until it ends)")
        } else {
            format!("head-on into a wall: movement {from} -> {to}; blocked: {}", sim.walker.blocked_name())
        });
    }
    // M3 3h-4: the cues his movement passed this update (doors.md rule 9,
    // sound.md rules 34-39).
    if let Some(s) = &step {
        let fired: Vec<String> =
            sim.movement_loop(s.played).map(|l| l.cues_between(s.played_from, s.played_to).into_iter().map(String::from).collect()).unwrap_or_default();
        for cue in fired {
            let mut words = cue.split_whitespace();
            let action = words.next().unwrap_or("").to_ascii_lowercase();
            let what = match action.as_str() {
                "footstep" => footstep(sim, &lookup.0, footsounds.as_deref(), doors.as_deref().map(|d| &d.active.world.footstep_types)),
                "playsound" => match words.next() {
                    Some(name) => {
                        let at = sim.mover.position;
                        sim.sounds.push(kq8_core::sound::Start::placed_one_shot(name, at, format!("Connor {} cue", s.played)));
                        "sound started".to_string()
                    }
                    None => "playsound without a file name; nothing".to_string(),
                },
                // anim-scripts.md rule 35: Connor's movement cues enter the
                // same event queue as every other animated actor's cues.
                "sendevent" => doors.as_mut().and_then(|d| d.active.world.cue_event("Connor", &cue))
                    .unwrap_or_else(|| "sendEvent cue could not be queued".to_string()),
                // fighting.md rule 41 (M5 5c-5): his swing's hit test.
                "do" if sim.swing.as_ref().is_some_and(|w| w.movement == s.played) => {
                    sim.do_cues.push(s.played.to_string());
                    "his hit test (fighting.md rule 41)".to_string()
                }
                // ranged-weapons.md rule 20 (M5 5f-5): the bolt leaves.
                // Q140 c: the arrow part from the frame after this update's
                // step (the queued `do` is handled after the update).
                "do" if sim.shot.as_ref().is_some_and(|w| w.started && w.movement == s.played) => {
                    sim.shot_cues.push((s.played, s.played_to, false));
                    "his bolt leaves (ranged-weapons.md rule 23)".to_string()
                }
                "do" if sim.rock.as_ref().is_some_and(|r| r.throw == s.played) && sim.walker.mode == Mode::Throw => {
                    sim.throw_cues.push((s.played, s.played_to));
                    "the rock leaves (ranged-weapons.md section 8)".into()
                }
                // azriel-hammer.md rules 3, 5 (M6 6b-3): the hammer leaves.
                "do" if sim.throw.as_ref().is_some_and(|t| t.attack == s.played) && sim.walker.mode == Mode::Throw => {
                    let phase = sim.movement_loop(s.played).and_then(|l| l.cues.iter().find(|(p, a)| a.trim().eq_ignore_ascii_case("do") && *p >= s.played_from.min(s.played_to) - 1e-4).map(|(p, _)| *p)).unwrap_or(s.played_to);
                    sim.throw_cues.push((s.played, phase));
                    "the hammer leaves (azriel-hammer.md rule 3)".to_string()
                }
                "interruptable" => "can be cut short or not from here (anim-scripts.md rule 7)".to_string(),
                _ => "cue action not done for Connor".to_string(),
            };
            events.push(format!("cue '{cue}' of {} fires (phase {:.4} -> {:.4}): {what}", s.played, s.played_from, s.played_to));
        }
    }
    let state = sim.mover.state.name();
    if state != sim.last_state || !events.is_empty() {
        let mut main = shared.log.lock().unwrap();
        for e in &events {
            let e = format!("connor update {}: {e}", sim.updates);
            main.detail(&e);
            sim.log.detail(e);
        }
        if state != sim.last_state {
            main.summary(format!("connor update {}: state {} -> {state}", sim.updates, sim.last_state));
        }
        sim.last_state = state;
    }
}

/// A `FootStep` cue (`sound.md` rules 36-39a): the remembered building's
/// `footsoundType`, else the terrain's flags under him now, give the flags,
/// the flags the set, a roll the file; a plain one-shot. Returns the log
/// text.
fn footstep(sim: &mut ConnorSim, terrain: &kq8_data::Terrain, footsounds: Option<&FootSounds>, overrides: Option<&std::collections::BTreeMap<String, i64>>) -> String {
    use kq8_core::sound::{building_floor_flags, footstep_file, footstep_set, Start};
    let [x, y, _] = sim.mover.position;
    let building = sim.step_ground.building().map(str::to_string);
    let t = building.as_ref().and_then(|b| {
        let key = b.to_ascii_lowercase();
        overrides.and_then(|m| m.get(&key)).map(|n| Some(*n))
            .or_else(|| footsounds.and_then(|f| f.0.get(&key)).copied())
    });
    let (on, flags, from) = match (building, t) {
        (Some(b), Some(t)) => {
            let from = match t {
                Some(n) => format!("building footsoundType={n}"),
                None => "building without footsoundType: 0, so 0x1 (rule 39)".to_string(),
            };
            (b, building_floor_flags(t), from)
        }
        _ => ("terrain".to_string(), terrain.flags_at(x, y), "the terrain's envInfo.kq flags under him (rule 39a)".to_string()),
    };
    let Some(set) = footstep_set(flags) else {
        return format!("footstep on {on} ({from}), flags {flags:#x}: no step sound (rule 37)");
    };
    let roll = sim.dice.roll4();
    let file = footstep_file(set, roll);
    sim.sounds.push(Start::plain_one_shot(&file, format!("Connor's footstep on {on}, flags {flags:#x} -> {set}, roll {roll}")));
    format!("footstep on {on} ({from}), flags {flags:#x} -> {set}, roll {roll} -> {file}")
}

/// Draws Connor between his last two updates (display only): position,
/// heading, and the frame of his current movement.
pub fn connor_draw(
    mut commands: Commands,
    sim: Option<ResMut<ConnorSim>>,
    fixed: Res<Time<Fixed>>,
    mut body: Query<&mut Transform, (With<ConnorBody>, Without<Camera3d>)>,
    mut visibility: Query<&mut Visibility>,
    mut frames: Query<&mut Transform, (Without<ConnorBody>, Without<Camera3d>)>,
    gpu: Option<Res<crate::anim_gpu::AnimGpu>>,
    objects: Option<Res<ObjectColliders>>,
    // Smooth joins (J-3): the movement drawn last, for the log.
    mut drawn_name: Local<&'static str>,
) {
    let Some(mut sim) = sim else { return };
    let a = fixed.overstep_fraction();
    let (p0, h0, phase0, b0) = sim.previous;
    let (p1, h1, phase, b1) = sim.current;
    let p: [f32; 3] = std::array::from_fn(|i| p0[i] + (p1[i] - p0[i]) * a);
    let heading = h0 + (h1 - h0) * a;
    let bank = b0 + (b1 - b0) * a;
    let rotation = sim.turn_matrix_at(heading, bank);
    // The frame: loop position blended forward from the last update.
    let movement = sim.walker.movement;
    // Smooth animation (S-4): and how far toward the next frame. Hanging on
    // the rope the keys move the climb (no steady rate to push it on by):
    // with smooth animation it is drawn between its last two updates, as
    // his place is (ours; the user's report: the climb stepped).
    let hanging = sim.walker.mode == Mode::Rope && sim.walker.rope_hang;
    let pushed = if hanging && crate::smooth_view::on() { phase0 + (phase - phase0) * a } else { phase + sim.phase_step * a };
    let shown_at = sim.drawn(movement).and_then(|m| {
        (m.frames > 0).then(|| {
            let (k, mix) = crate::smooth_view::frame_at(pushed, &m.movement_loop);
            (m.anim, k.min(m.frames - 1), mix)
        })
    });
    let mut draw_p = p;
    if movement.starts_with("tempush.anm/") {
        if let (Some((name, axis)), Some((anim, frame, mix)), Some(objects)) =
            (sim.push_tile_contact.clone(), shown_at, objects.as_ref()) {
            if let Some(tile) = objects.0.iter().find(|tile| tile.name.eq_ignore_ascii_case(&name)) {
                let correction = [frame, frame + usize::from(mix > 0)]
                    .into_iter()
                    .filter_map(|i| sim.push_poses.get(anim, i))
                    .map(|pose| crate::push_pose_view::correction(pose, p, rotation, tile, axis))
                    .fold(0.0_f32, f32::max);
                draw_p[0] += axis[0] * correction;
                draw_p[1] += axis[1] * correction;
                if correction > 1.0 && sim.push_pose_log_update != sim.updates {
                    let update = sim.updates;
                    let message = format!("connor update {update}: Temple 3 push pose shifted {correction:.1} from {name} face; collision remains ({:.1}, {:.1})", p[0], p[1]);
                    sim.push_pose_log_update = update;
                    sim.log.detail(message);
                }
            }
        }
    }
    let t = bevy_transform_from(rotation, draw_p);
    for mut b in &mut body {
        *b = t;
    }
    // Animation memory step 4: his parts show it.
    let sim = &mut *sim;
    if let (Some(slots), Some(gpu)) = (sim.slots.as_mut(), gpu.as_deref()) {
        let join = match shown_at {
            Some((anim, k, mix)) if slots.stale(anim, k) => slots.show_mixed(&mut commands, gpu, anim, k, mix, &mut visibility),
            Some((_, _, mix)) => {
                slots.set_amount(&mut commands, gpu, mix);
                None
            }
            None => {
                slots.hide(&mut visibility);
                None
            }
        };
        sim.shown = shown_at.map(|_| slots.root());
        // Smooth joins (J-3): a change of movement drawn mixed (named as
        // drawn: `back` is `walk`'s animation played backwards).
        let now = sim.drawn(movement).map_or("?", |m| m.name);
        if let Some(j) = join {
            let line = j.line(&drawn_name, now);
            sim.log.detail(format!("connor update {}: {line}", sim.updates));
        }
        if shown_at.is_some() {
            if *drawn_name != now {
                sim.log.detail(format!("connor update {}: drawn movement {now} for {movement} with set {:?}", sim.updates, sim.weapon_set));
            }
            *drawn_name = now;
        }
    }
    // M6 6a-3 (ropeandhook.md rule 15, Q147 f): the separate rope model,
    // 2,000 along the rope's +y from his place (he stands at the rope's
    // place and direction while it plays, so that is his own +y, his back).
    let rope_at = sim.rope_model.and_then(|(name, p0, p1)| {
        let m = sim.movements.iter().find(|m| m.name == name)?;
        let at = p0 + (p1 - p0) * a;
        (m.frames > 0).then(|| {
            let (k, mix) = crate::smooth_view::frame_at(at, &m.movement_loop);
            (m.anim, k.min(m.frames - 1), mix)
        })
    });
    if let (Some(slots), Some(gpu)) = (sim.rope_slots.as_mut(), gpu.as_deref()) {
        match rope_at {
            Some((anim, k, mix)) => {
                if slots.stale(anim, k) {
                    slots.show_mixed(&mut commands, gpu, anim, k, mix, &mut visibility);
                } else {
                    slots.set_amount(&mut commands, gpu, mix);
                }
                slots.set_offset(&mut frames, Vec3::from(crate::to_bevy(kq8_core::rope::ROPE_MODEL_OFFSET, [0.0; 3])));
            }
            None => slots.hide(&mut visibility),
        }
    }
}
