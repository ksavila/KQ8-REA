//! The world's active objects while the game plays (M3 step 3a): doors,
//! the event queue, the scripts they run, and Connor's clicks.
//!
//! Rules from `docs/behaviour/doors.md`; how one update is ordered is our
//! stand-in (docs/DESIGN.md M3 3a-2, Q45 d):
//!
//! 1. clicks (handled by [`Active::click`] before [`Active::update`]);
//! 2. events due by now, also those just sent with delay 0;
//! 3. each moving door moves (one started in this update waits for the
//!    next), its cues fire, and a finished `open` / `close` calls the
//!    script with `Open` / `Close`;
//! 4. the events sent meanwhile with delay 0 (M4 4e-10, `anim-scripts.md`
//!    rule 8, Q119: handled before the frame is drawn).
//!
//! Every line worth checking goes to [`WorldState::log`], which the caller
//! writes to `doors.log`.
//!
//! Traps (M3 step 3d-2, `docs/behaviour/traps.md`) share the variables,
//! scripts and event queue. Each trap's script gets `Init` at the start
//! (rule 13); after Connor's update, if he moved, every trap checks him
//! ([`Active::connor_moved`], `crate::trap`) and runs its script with `On`,
//! `Off` or `Cue` (rules 6-8); `KQCueEvent`s sent to a trap run it with
//! `Cue` (rule 14); `KQObject::collision` changes a trap's mask (rule 16).
//! Lines from trap calls go to [`WorldState::trap_log`] (`traps.log`).
//!
//! Items (M3 step 3e-2, `docs/behaviour/items.md`, `crate::item`): scripts
//! make them (`KQMonster::inventory`, `give`), ask for them
//! (`KQMonster::checkInventory`) and change them (`KQObject::setScript`,
//! `setDontLook`, `setHidden`, `deleteObject`); Connor picks a world item
//! up by clicking it in reach (rules 6-8). Item lines also go to
//! [`WorldState::item_log`] (`items.log`).
//!
//! Chests (M3 step 3e-4, `docs/behaviour/chests.md`, `crate::chest`):
//! clicked like doors (reach, "too far", "doesn't work"), but a click runs
//! the chest's own three steps instead of its script (rules 6-9); its
//! script gets `Init`, `EndLoop <movement>` and `Cue`.
//!
//! Scripted objects (M3 step 3e-5): clickable animated objects with a
//! script that are not doors, chests or items (`smlchst1`, `jar1`, the
//! mushroom baskets): a click runs `ConnorAction` as for doors (`chests.md`
//! rule 11, `doors.md` rules 12-14); `KQAnimPlayEvent` plays a movement
//! (`doors.md` rule 6); `Init` and `EndLoop` (Q64, `clicking.md` rules
//! 19-21).
//!
//! `EndLoop` (M3 step 3g-4, `clicking.md` rule 21): when a play-once
//! movement of a door, chest or scripted object ends, the object cues
//! itself 3333 through the queue (handled at the end of the same update,
//! Q119) and its
//! script gets `EndLoop <movement>`; doors get it after `Open`/`Close`.
//! `getEndLoop <from> <to> 1` makes `<to>` get `Cue 300 0 <movement>` at
//! the same moment. Cue 500 (projectile) is only logged.
//!
//! Other clickable objects with a script (M3 step 3f: the fish, the
//! swinging signs, still objects): clicked the same way, `Init` at the
//! start; `deleteObject` removes them (and 3e-5 objects) for good and asks
//! the viewer to hide them and drop their collision (Q64 d stand-in).
//!
//! The click line (M3 step 3g-2, `clicking.md` rules 1-12): only shapes
//! with the clickable bit 0x20 are tested, nearest wins; buildings are
//! clickable by default (type 0x28), so a wall in front takes the click
//! and, with no script, swallows it. The ground is never tested.

use std::collections::{BTreeMap, BTreeSet};

const TRAP_LOOKUP_EVENT: &str = "KQLookupEvent";

use kq8_data::world_script::Vars;

use crate::chest::{Chest, ChestState};
use crate::click::{distance_to_box, ray_box, CLICKABLE};
use crate::collide::{pair_collides, BoxCollider, ColliderKind, Placement, CONNOR_MASK, CONNOR_TYPE};
use crate::door::{turn_degrees, Door};
use crate::events::{EventQueue, Pending};
#[path = "saved_world.rs"]
mod saved_world;
use crate::item::{Accepts, Items, Place};
use crate::music::MusicRequest;
use crate::named_anim::{NamedAnimPlayer, Request as AnimRequest, Started};
use crate::script::{looks_like_number, number_value, ScriptHost, Scripts};
use crate::sound::Start;
use crate::stats::{ConnorStats, Stats};
use crate::talk::{Finished, Speak, Talk, CONNOR, TOO_FAR, WONT_WORK};
use kq8_data::msg::Tuple;
use crate::trap::{Trap, Visitor};

/// A `KQCueEvent` with this first number is an `EndLoop` call, not a `Cue`
/// (`clicking.md` rule 21).
pub const CUE_END_LOOP: &str = "3333";
/// A `KQCueEvent` with this first number launches the object's projectile
/// (combat, not studied; `clicking.md` rule 21).
pub const CUE_PROJECTILE: &str = "500";
/// What a `getEndLoop` listener is told: `Cue 300 0 <movement>`.
pub const CUE_HEARD_END: &str = "300";

/// Event types we know (doors.md "Commands door scripts use"). Any other
/// is an error and is not sent.
/// Script `KQMusic::push` / `pop` act this much game time later
/// (`sound.md` rule 57f).
pub const MUSIC_DELAY: f64 = 0.2;
/// The event queue's target for them (our name; no object is called this).
const MUSIC_TARGET: &str = "<KQMusic>";

pub const EVENT_TYPES: [&str; 6] = ["KQDoorEvent", "KQAnimPlayEvent", "KQCueEvent", "KQStatsChangeRequestEvent", "KQAttackEvent", "KQMoveEvent"];

/// `Die`'s `$3` (`anim-scripts.md` rule 20, Q86 e): the kind of the last
/// weapon hit the object took, `Normal` if it was never hit. Nothing is
/// hit by a weapon yet (fighting is M5), so always `Normal`.
pub const DIE_KIND: &str = "Normal";

/// The class with its own push (`pushing.md` rule 11a: Dead City's
/// `paddle2`).
pub const PADDLE_CLASS: &str = "KQPaddleObject";
/// Rule 11d: the pedestal pairs are split at this x (west below).
const PADDLE_WEST_OF: f32 = 182_000.0;
/// Rule 11f: the paddle's type after its push, and the pedestals put to
/// type 0.
const PADDLE_TYPE_AFTER: u32 = 0x21;
const PADDLE_PEDESTALS: [&str; 4] = ["Scary2", "Scary3", "Scary4", "Scary5"];
/// Rule 11d: Connor's turn is the paddle's ± this (the original's own
/// 1.5708, kept as given).
#[allow(clippy::approx_constant)]
const PADDLE_QUARTER: f32 = 1.5708;

/// What a script asked of Connor or the camera, for the caller to apply
/// (M3 step 3d-3). `at` is where in which script.
#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    /// The original conversation start message; preparation happens once.
    ConnorConversationStart,
    /// An already prepared Talk request, retained in the common state slot.
    ConnorTalk,
    /// Internal ordinary state proposals at completion boundaries.
    ConnorTransition(crate::conversation::StateRequest),
    /// A script's `setDoMode`, ordered with its other Connor requests.
    ConnorWeaponMode(crate::weapons::Request),
    /// A Connor state subscription following a queued weapon command.
    ConnorStateWatch { recipient: String, listen: bool, at: String },
    ConnorWeaponSwap(crate::weapons::SwapRequest),
    /// `KQConner::setRun 0|1` (connor-movement.md rule 4).
    SetRun { run: bool, at: String },
    /// `KQCamera::setRange <min> <max>` (camera.md "Distance" rule 2),
    /// already checked: min < max.
    SetRange { min: f32, max: f32, at: String },
    CameraHeightAlternate { height: f32, at: String },
    CameraHeightSelect { alternate: bool, at: String },
    /// `deleteObject` on a placed object (3f): hide it, drop its
    /// collision and view box.
    Delete { name: String, at: String },
    /// `setActiveCamera <n>` (`object-lighting.md` rule 42): the draw
    /// distance is measured from the camera (`true`) or Connor.
    ActiveCamera { camera: bool, at: String },
    /// `makeActive <name> <n>` (rule 42): `name` always near (`true`) or
    /// back to the distance test.
    MakeActive { name: String, on: bool, at: String },
    /// `KQMonster::setState Connor special <list>` (`anim-scripts.md`
    /// rule 16): the comma-separated items as written.
    ConnorSpecial { items: String, at: String },
    /// Prepare live playback without changing its owner, name or phase.
    ConnorPreSpecial { at: String },
    ConnorThrowRock { aim: Option<[f32; 3]> },
    /// `setHaze <n>` (`object-lighting.md` rule 33a, Q161): the caller
    /// sets `hazeDistance` n and `visibleDistance` 1.5 n at once.
    SetHaze { haze: f32, at: String },
    /// Switch a named ground animator to its alternate materials.
    TerrainCycle { animator: String, repeat: Option<bool>, at: String },
    /// `tileExit 0|1` (`tile-puzzle.md` rule 21): the tile state's exit
    /// switch; with 1 Connor goes to Wait at once. Nothing outside it.
    TileExit { can_exit: bool, at: String },
    /// `KQMonster::setState Connor Tile` (`tile-puzzle.md` rule 7).
    ConnorTile { at: String },
    ConnorSecondaryTile { kind: crate::secondary_tiles::Kind, at: String },
    /// Enter the Dead City scales after the original portal sequence.
    ConnorScales { at: String },
    /// `deadHallTeleport <from> <to>` (`tile-puzzle.md` rule 22): Connor
    /// and the camera moved by the two buildings' offset.
    HallTeleport { from: String, to: String, at: String },
    /// `KQMonster::setState Connor Wait` (`characters.md` rule 22, Q160):
    /// his walker enters Wait afresh and asks for `Stop`.
    ConnorWait { at: String },
    /// The script's Die Now bypasses the usual fatal-damage animation.
    ConnorDieNow { at: String },
    ConnorGravity { on: bool, at: String },
    /// A script's `KQAnimPlayEvent <movement>` to Connor (`anim-scripts.md`
    /// rules 4-5): asked of his walker.
    ConnorAnim { movement: String, at: String },
    /// `KQMonster::setState Connor Choice <list>` (`characters.md` rules
    /// 1-5, Q155): the caller puts him into the Choice state at once and
    /// runs the list's script with `StartChoice`.
    ConnorChoice { list: crate::choice::ChoiceList, at: String },
    /// Connor straight to standing (M6 6e: after No to the Portal state's
    /// question).
    ConnorStandNow { at: String },
    /// A nonlethal hit reached Connor (`fighting.md` rule 29, Q194).
    /// The receiving controller selects a reaction using its configured
    /// percent, interruption and deadline gates; `forced` bypasses those
    /// selection gates. Playback still uses ordinary animation requests.
    /// The viewer supplies the current movement and owning controller.
    ConnorHurt { roll_over: bool, forced: bool, special: Option<String>, world_hit: bool, at: String },
    /// Connor's health fell below 0 (rules 18, 29): his dying state, by
    /// the hit's kind.
    ConnorDies { kind: crate::fight::HitKind, at: String },
    /// `move <who> <flags> x y z rx ry rz` (`objects.md` "(d)") for
    /// Connor, the camera or a plain placed object: the caller moves it.
    Move { who: String, flags: u32, position: [f32; 3], turn: [f32; 3], at: String },
    /// `KQCamera::follow Connor|none` (`camera.md` rule 1): `true` =
    /// follow Connor, `false` = stay where it is.
    CameraFollow { connor: bool, at: String },
    /// Ordered old-controller exit / Choice entry camera effects.
    CameraHold { on: bool, at: String },
    ResetCameraInput { at: String },
    /// Independent camera-sync angular shake (camera-shake.md, Q187).
    CameraShake { parameters: crate::camera_shake::Parameters, at: String },
    /// The player swings and zooms the camera around `point` instead of
    /// Connor (`conversation.md` rule 14, the right button; M4 4e-5);
    /// `None`: around Connor again. `KQCamera::follow` ends it too.
    CameraAround { point: Option<[f32; 3]>, at: String },
    /// `ropeandhook.md` rule 9 (M6 6a-2): the camera goes to `spot` and
    /// looks at `aim` (no roll), as a `move KQCamera` does while it
    /// follows; Connor's first move after is not followed (Q147 c).
    RopeCamera { spot: [f32; 3], aim: [f32; 3], at: String },
    /// `handsOff 1|0` (Q89 a stand-in): the player's movement keys, Jump
    /// and clicks are ignored while on.
    HandsOff { on: bool, at: String },
    /// `loadKQ <file>` while playing (M3 3k-4, Q90 stand-in): the copy
    /// of `name` prepared at the start comes into the world.
    Load { file: String, name: String, at: String },
    /// `loadKQ` while playing made a new copy of a template (M5 5d-2):
    /// the viewer draws it there.
    Spawn { file: String, name: String, placement: Placement, at: String },
    /// `KQConner::walkTo` / `runTo` / `pointAndCue` (`anim-scripts.md`
    /// rules 24–25, M3 3l-2): a scripted walk or turn; a walk also
    /// switches `handsOff` on.
    ConnorAuto { auto: crate::connor_auto::AutoMove, at: String },
    /// `walkExit`: a scripted walk ends now, with its cue (rule 24).
    WalkExit { at: String },
    /// `KQConner::endJump` while Connor is in the Jump state
    /// (`anim-scripts.md` rule 28, M3 3m-1): the jump is finished as a
    /// crash finishes it (gravity on, steps 325, cut short), no state
    /// change.
    EndJump { at: String },
    /// `KQCamera::addCamLoc x y z [newlist]` (`camera.md` "Camera flights
    /// and cuts" rule 1, M3 3m-4): a spot for the camera's list.
    CamSpot { spot: [f32; 3], newlist: bool, at: String },
    /// `KQCamera::flyToCamLoc x y z [seconds [endRoll]]` (rule 4).
    CamFly { aim: [f32; 3], seconds: Option<f32>, end_roll: Option<f32>, at: String },
    /// `KQCamera::cutToCamLoc x y z [roll]` (rule 3).
    CamCut { aim: [f32; 3], roll: f32, at: String },
    /// The turn after a click (`clicking.md` rules 25–33, M4 4a-8): after
    /// a `ConnorAction` call Connor turns to face `target` (the clicked
    /// object's position) with the automatic turn, if his state allows it
    /// (rule 28). Queued after the script's own requests, so the caller
    /// looks at his state after those (rule 27).
    ClickTurn { name: String, target: [f32; 2], at: String },
}

/// A panel command of a script (`interface.md` rule 15, M4 4c-2).
#[derive(Debug, Clone, PartialEq)]
pub enum GuiOrder {
    /// `setLowerGui` / `setUpperGui` / `setMapGui` 0|1.
    Set { group: crate::panels::Group, on: bool, at: String },
    /// `getGuiStatus`.
    Status { at: String },
    /// A conversation starts (`true`) or ends (`interface.md` rule 16,
    /// `conversation.md` rules 2, 15; M4 4e-3).
    Conversation { start: bool, at: String },
}

/// A placement moved by `move` (`objects.md` "(d)", Q21): flags 1 and 3
/// add the position along the world axes, 0 and 2 set it; flags 2 and 3
/// add the turn, 0 and 1 set it. Adding turns is done only about Z (all
/// cases in the game); otherwise the turn stays, and the note says so.
pub fn moved_placement(p: Placement, flags: u32, position: [f32; 3], turn: [f32; 3]) -> (Placement, Option<&'static str>) {
    let position = if flags & 1 != 0 { std::array::from_fn(|k| p.position[k] + position[k]) } else { position };
    let (rotation, note) = if flags & 2 == 0 {
        (kq8_data::objects::rotation(turn), None)
    } else if turn == [0.0; 3] {
        (p.rotation, None)
    } else if turn[..2] == [0.0; 2] {
        // Row vectors: the old turn, then a turn about Z.
        let z = kq8_data::objects::rotation([0.0, 0.0, turn[2]]);
        (std::array::from_fn(|i| std::array::from_fn(|j| (0..3).map(|k| p.rotation[i][k] * z[k][j]).sum())), None)
    } else {
        (p.rotation, Some("a relative turn not about Z: not applied (not traced)"))
    };
    (Placement { rotation, position }, note)
}

/// A door and what clicking and collision need to know about it.
#[derive(Debug, Clone)]
pub struct ActiveDoor {
    pub door: Door,
    /// `script=`, if any.
    pub script: Option<String>,
    /// Its `BOUNDS.KQ` box (own space); `None` = no box (never clicked,
    /// never collides).
    pub bounds: Option<([f32; 3], [f32; 3])>,
    /// `colliderType` now (scripts change it).
    pub collision_type: u32,
    pub collision_mask: u32,
    /// `acceptsInventory=<item type>`.
    pub accepts_inventory: Option<String>,
    /// `acceptAllItems=1`.
    pub accept_all_items: bool,
    /// `tooFarAwayAction` (default 0).
    pub too_far_away_action: i64,
    /// `doNotPointAt` set.
    pub do_not_point_at: bool,
    /// Deleted (`deleteObject`, 3g-5): no collider, not clicked, not drawn.
    pub gone: bool,
}

impl ActiveDoor {
    /// Its collision settings now (3j).
    pub fn kind(&self) -> ColliderKind {
        ColliderKind { collision_type: self.collision_type, collision_mask: self.collision_mask, ..Default::default() }
    }

    /// Its collider where it stands now (the box turns with the door);
    /// `None` once deleted.
    pub fn collider(&self) -> Option<BoxCollider> {
        let (min, max) = self.bounds.filter(|_| !self.gone)?;
        Some(BoxCollider { name: self.door.name.clone(), min, max, placement: self.door.placement(), kind: self.kind() })
    }

    /// Collides with Connor by the type and mask rule.
    pub fn collides_with_connor(&self) -> bool {
        self.bounds.is_some() && pair_collides(CONNOR_TYPE, CONNOR_MASK, self.collision_type, self.collision_mask)
    }
}

/// A chest and what clicking and collision need to know about it.
#[derive(Debug, Clone)]
pub struct ActiveChest {
    pub chest: Chest,
    pub script: Option<String>,
    /// Its `BOUNDS.KQ` box (own space); `None`: never clicked.
    pub bounds: Option<([f32; 3], [f32; 3])>,
    /// 0x8021 unless `colliderType` (chests.md rule 2); scripts change it.
    pub collision_type: u32,
    pub collision_mask: u32,
    /// `hidden=1` / `KQObject::setHidden`: not drawn, can't be clicked.
    pub hidden: bool,
    pub do_not_point_at: bool,
    /// Deleted (`deleteObject`, 3g-5).
    pub gone: bool,
}

impl ActiveChest {
    /// Its collision settings now (3j).
    pub fn kind(&self) -> ColliderKind {
        ColliderKind { collision_type: self.collision_type, collision_mask: self.collision_mask, ..Default::default() }
    }

    /// `None` once deleted.
    pub fn collider(&self) -> Option<BoxCollider> {
        let (min, max) = self.bounds.filter(|_| !self.gone)?;
        Some(BoxCollider { name: self.chest.name.clone(), min, max, placement: self.chest.placement(), kind: self.kind() })
    }

    pub fn collides_with_connor(&self) -> bool {
        self.bounds.is_some() && pair_collides(CONNOR_TYPE, CONNOR_MASK, self.collision_type, self.collision_mask)
    }
}

/// A clickable animated object with a script that is not a door, chest or
/// item (3e-5).
#[derive(Debug, Clone)]
pub struct ActiveObject {
    pub player: NamedAnimPlayer,
    pub script: Option<String>,
    pub bounds: Option<([f32; 3], [f32; 3])>,
    pub collision_type: u32,
    pub collision_mask: u32,
    pub accepts_inventory: Option<String>,
    pub accept_all_items: bool,
    pub too_far_away_action: i64,
    pub do_not_point_at: bool,
    pub hidden: bool,
    /// Deleted (`deleteObject`, 3f): never comes back.
    pub gone: bool,
    /// `setDeleteWhenDone <name> 1` on a `KQAnimOnce` (`anim-scripts.md`
    /// rules 11.3, 13): deleted when its movement ends.
    pub delete_when_done: bool,
}

impl ActiveObject {
    /// Its collision settings now (3j).
    pub fn kind(&self) -> ColliderKind {
        ColliderKind { collision_type: self.collision_type, collision_mask: self.collision_mask, ..Default::default() }
    }

    pub fn name(&self) -> &str {
        &self.player.name
    }

    pub fn collider(&self) -> Option<BoxCollider> {
        self.bounds.map(|(min, max)| BoxCollider { name: self.player.name.clone(), min, max, placement: self.player.placement(), kind: self.kind() })
    }

    pub fn collides_with_connor(&self) -> bool {
        self.bounds.is_some() && pair_collides(CONNOR_TYPE, CONNOR_MASK, self.collision_type, self.collision_mask)
    }
}

/// Any other animated object (M3 step 3i-4): the ones the viewer's
/// `anim_view` draws (`water`, the waterfall, torches, the windmill...).
/// Its movements follow `anim-scripts.md` rules 1–10 like the others;
/// clicking it is as before (a `Clickable` by the same name, if any).
#[derive(Debug, Clone)]
pub struct AnimObject {
    pub player: NamedAnimPlayer,
    /// `script=`: gets `EndLoop` and `Cue` when no clickable by that name
    /// has it.
    pub script: Option<String>,
    /// Deleted (`deleteObject`).
    pub gone: bool,
    /// A character's states (M4 4d-3, `characters.md`); `None` for other
    /// animated objects.
    pub character: Option<Box<crate::character::Character>>,
    /// `makeTranslucent` (characters.md rule 22): the see-through value a
    /// script set (256 = solid), for the viewer; `None` = as loaded.
    pub translucency: Option<f32>,
}

/// A character file and its original type, prepared before a script calls
/// `KQMonster::add`. The actor is still at its initial state, not in play.
#[derive(Debug, Clone)]
pub struct MonsterTemplate {
    pub actor: AnimObject,
    pub keys: kq8_data::characters::CharacterKeys,
    pub kind: kq8_data::characters::MonsterType,
    pub combat_scaled: bool,
}

/// One live character made by `KQMonster::add`, without game-owned model data.
/// The command selects the installed type; the rest restores its live clock.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SavedMonster {
    command: Vec<String>,
    animation: crate::kept_interactions::Playback,
    character: crate::character::checkpoint::SpawnedCharacter,
    script: Option<String>,
    translucency: Option<f32>,
    hidden: Option<bool>,
    state_seen: Option<u32>,
}

impl SavedMonster {
    pub fn valid(&self) -> bool {
        !self.command.is_empty() && self.command.len() <= 32
            && self.command.iter().all(|s| !s.is_empty() && s.len() <= 256 && !s.chars().any(char::is_control))
            && self.animation.valid() && self.character.valid()
            && self.translucency.is_none_or(f32::is_finite)
    }
}

/// Runtime state of a living character from the installed world files.
/// Its model, movement list and immutable type rules are loaded as usual.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SavedPlacedCharacter {
    name: String,
    animation: crate::kept_interactions::Playback,
    character: crate::character::checkpoint::SpawnedCharacter,
    script: Option<String>,
    translucency: Option<f32>,
    hidden: Option<bool>,
    state_seen: Option<u32>,
}

impl SavedPlacedCharacter {
    pub fn valid(&self) -> bool {
        !self.name.is_empty() && self.name.len() <= 256 && !self.name.chars().any(char::is_control)
            && self.animation.valid() && self.character.valid()
            && self.translucency.is_none_or(f32::is_finite)
    }
}

/// What a kept world keeps of an animated or scripted object whose state
/// changed while Connor was there (`world-change.md` rules 12, 15; DESIGN
/// "kept worlds keep animated objects' state", K-1): put back into its
/// `.kq` values (`currAnimName`, `animPos`, its place, `colliderType`)
/// when it loads on a return.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct KeptState {
    pub name: String,
    /// The current movement's name.
    pub movement: String,
    /// Where in that movement, 0–1 (`animPos`).
    pub phase: f32,
    /// The waiting movement (`nextAnimName`), if any.
    pub waiting: Option<String>,
    pub placement: Placement,
    /// Scripted objects only (`objects`); animated objects' collision
    /// type is not tracked.
    pub collision_type: Option<u32>,
}

/// A `KQCueEvent`'s script arguments (`doors.md` rule 23): `Cue`, its first
/// two numbers, and the third only if it is not zero. A word there (the
/// movement name of a `getEndLoop` relay, `clicking.md` rule 21) counts as
/// not zero.
fn cue_args(data: &[String]) -> Vec<String> {
    let n = |k: usize| data.get(k).cloned().unwrap_or_else(|| "0".into());
    let mut args = vec!["Cue".to_string(), n(0), n(1)];
    if let Some(v) = data.get(2).filter(|v| !looks_like_number(v) || number_value(v) != 0.0) {
        args.push(v.clone());
    }
    args
}

/// `KQAnimPlayEvent <movement>` to an object's player (`anim-scripts.md`
/// rule 4), and its log line.
fn anim_request(player: &mut NamedAnimPlayer, data: &[String], what: &str, from: &str) -> String {
    let Some(m) = data.first() else {
        return format!("KQAnimPlayEvent to {what}{from}: no movement named; nothing");
    };
    let before = format!("current '{}' phase {:.4}", player.movement_name(), player.phase);
    let outcome = match player.request(m) {
        AnimRequest::AtOnce(s) => format!("starts at once: {}", s.describe(&player.movements)),
        AnimRequest::Waiting => "waiting (the running movement can't be cut short; starts when it ends)".to_string(),
        AnimRequest::WaitingForever => "waiting forever (rule 6: a stopped movement that can't be cut short never ends)".to_string(),
        AnimRequest::Transition(t) => format!("transition '{}' chosen: waits for phase {} of '{}', then '{}' at {} (rule 4.2)", t.via, t.from, player.movement_name(), t.to, t.to_phase),
    };
    format!("KQAnimPlayEvent {m} to {what}{from}: {before}: {outcome}")
}

/// The line for a waiting movement that started in an update (rules 3, 8).
fn started_line(what: &str, s: &Started, movements: &[crate::door::DoorMovement], why: &str) -> String {
    format!("{what}: waiting movement starts ({why}): {}", s.describe(movements))
}

/// A building (`KQInterior`) as a click target (`clicking.md` rules 3, 4,
/// 10, 12). Its solid space is tested by the caller ([`ClickWalls`]).
#[derive(Debug, Clone)]
pub struct ActiveBuilding {
    pub name: String,
    /// `colliderType`, default 0x28 (clickable); 136 = not clickable.
    pub collision_type: u32,
    pub script: Option<String>,
    pub accepts_inventory: Option<String>,
    pub accept_all_items: bool,
    /// Default **1** for buildings (rule 10; other objects 0).
    pub too_far_away_action: i64,
    /// `doNotPointAt=1`: no turn after a click (`clicking.md` rule 36, Q105
    /// c; M4 4c-5).
    pub do_not_point_at: bool,
    /// Its `.dig` header box, in its own axes, and its placement: reach is
    /// measured to this box in the building's own axes (`clicking.md`
    /// rule 9, Q75; M1 7i).
    pub bounds: ([f32; 3], [f32; 3]),
    pub placement: Placement,
}

/// A building's `tooFarAwayAction` when its file gives none (`clicking.md`
/// rule 10).
pub const BUILDING_TOO_FAR_AWAY_ACTION: i64 = 1;

/// How far the click line reaches. `clicking.md` rule 1: a fixed length
/// from the camera's view, which setting is not identified (open question
/// 1); our stand-in: far beyond any world.
pub const CLICK_LINE_LENGTH: f32 = 1_000_000.0;

/// The clickable buildings' solid space, for the click line (the BSP line
/// test the camera uses, `clicking.md` rule 2). The caller tests only the
/// buildings whose type has bit 0x20 ([`Active::clickable_building`]).
pub trait ClickWalls {
    /// The nearest clickable building the line from `from` to `to` enters:
    /// its name and the distance from `from`.
    fn first_hit(&self, from: [f32; 3], to: [f32; 3]) -> Option<(String, f32)>;
}

/// What decides a click's script call (`doors.md` rules 12-14): the
/// object's name (for its accept list, `clicking.md` rules 13-18) and its
/// `tooFarAwayAction`.
struct ClickRules<'a> {
    name: &'a str,
    too_far_away_action: i64,
}

/// An accept list for the log.
fn describe_accepts(a: &Accepts) -> String {
    match (a.all, a.types.is_empty()) {
        (true, _) => "everything".into(),
        (false, true) => "nothing".into(),
        (false, false) => a.types.join(","),
    }
}

/// A file a script may load while playing (M5 5d-2; `objects.md` "Where
/// a world's objects come from" rules 2, 6): what the viewer read from it
/// at the start, to make new copies of.
#[derive(Debug, Clone)]
pub struct Template {
    /// Its section name (kept with `same` or no name word).
    pub name: String,
    pub script: Option<String>,
    /// The file's own place (used when the line gives none).
    pub placement: Placement,
    pub kind: TemplateKind,
    /// Its file's `dithered=` (`objects.md` "Dithered objects" rule 8:
    /// applied when a copy is added to the world).
    pub dithered: u8,
    /// Its file's `classType` (a still copy's class: Dead City's
    /// `paddle2` is a `KQPaddleObject`, `pushing.md` rule 11a).
    pub class: String,
}

#[derive(Debug, Clone)]
pub enum TemplateKind {
    /// An animated object (`KQAnimOnce`, `KQAnimObject`): its player.
    Anim(Box<NamedAnimPlayer>, Option<Clickable>),
    /// A still model: its `BOUNDS.KQ` box, if any, and collision type.
    Still { bounds: Option<([f32; 3], [f32; 3])>, collision_type: u32 },
}

/// Any other object that can be clicked: never moves in this step.
#[derive(Debug, Clone)]
pub struct Clickable {
    pub name: String,
    pub class: String,
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub placement: Placement,
    pub collision_type: u32,
    /// `script=` (3f): clicking it runs `ConnorAction`.
    pub script: Option<String>,
    pub accepts_inventory: Option<String>,
    pub accept_all_items: bool,
    pub too_far_away_action: i64,
    pub do_not_point_at: bool,
    /// Deleted (`deleteObject`, 3f).
    pub gone: bool,
}

impl Clickable {
    /// A clickable object with no script and the default click keys.
    pub fn plain(name: &str, class: &str, min: [f32; 3], max: [f32; 3], placement: Placement, collision_type: u32) -> Self {
        Clickable {
            name: name.into(),
            class: class.into(),
            min,
            max,
            placement,
            collision_type,
            script: None,
            accepts_inventory: None,
            accept_all_items: false,
            too_far_away_action: 0,
            do_not_point_at: false,
            gone: false,
        }
    }
}

/// An inventory item in Connor's hand (only a test option sets one; no
/// inventory yet).
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    /// The item object's name (`$3`).
    pub object: String,
    /// Its type name, e.g. `INVITEM_KeepKey` (`$4`).
    pub kind: String,
}

/// What a click led to.
#[derive(Debug, Clone, PartialEq)]
pub enum ClickResult {
    /// No such object, or it is not clickable.
    Nothing,
    /// A clickable object that is not a door: logged only (doors only in
    /// this step).
    NotADoor,
    /// The door's script ran with these arguments.
    Script(Vec<String>),
    /// Out of reach, `tooFarAwayAction` 0: Connor's remark, nothing sent.
    TooFar,
    /// The item is not accepted: Connor's remark, no script.
    Refused,
    /// A picked building with no script: the call is dropped, nothing
    /// happens, Connor doesn't turn (`clicking.md` rule 10).
    Swallowed,
    /// A world item went into Connor's inventory (items.md rule 7).
    PickedUp(String),
    /// A chest's own click steps ran (chests.md rules 7-9).
    Chest { before: ChestState, after: ChestState },
}

/// What the click line picked (M3 step 3g-2, `clicking.md` rules 1-8).
#[derive(Debug, Clone, PartialEq)]
pub enum Pick {
    /// The nearest clickable box, `t` units along the line.
    Seen { name: String, t: f32 },
    /// A clickable building's wall, floor or ceiling, `t` units along the
    /// line, nearer than any clickable box; `behind`: the box it hides.
    Building { name: String, t: f32, behind: Option<(String, f32)> },
    /// Nothing clickable on the line.
    Nothing,
}

/// Ground height at (x, y): the floor (`true`) or the surface (`false`).
pub type Heights = Box<dyn Fn(f32, f32, bool) -> Option<f32> + Send + Sync>;

struct ItemRegistration {
    name: String,
    next_trap: usize,
    new_inv_item: bool,
    restore_trap_log: Option<bool>,
    checked_activity: bool,
    drop_after: Option<ItemDrop>,
}

struct ItemDrop {
    selected: String,
    kind: String,
    destination: crate::item::StoredPose,
    rock: bool,
    at: String,
}

/// Everything a script can touch, apart from the variables.
pub struct WorldState {
    pub doors: Vec<ActiveDoor>,
    pub chests: Vec<ActiveChest>,
    pub objects: Vec<ActiveObject>,
    /// The other animated objects (3i-4), in the viewer's order.
    pub anims: Vec<AnimObject>,
    pub traps: Vec<Trap>,
    /// Stay checks due after a script directly places a character already inside a trap (Q102).
    placed_in_trap: Vec<(usize, [f32; 3])>,
    /// Installed prop shapes, also rebuilt on reload; placements are updated
    /// by script commands and physical pushes, never inferred from drawing.
    prop_colliders: BTreeMap<String, BoxCollider>,
    /// Names moved during the current outer script, checked at its end (Q102).
    placed_props_in_trap: Vec<String>,
    pending_item_deletions: Vec<String>,
    /// Clicks and departure callbacks finish their current work before the
    /// next deletion/stay batch; nested script calls cannot drain it early.
    item_event_depth: usize,
    item_registrations: BTreeMap<u64, ItemRegistration>,
    item_registration_requests: Vec<u64>,
    next_item_registration: u64,
    item_reference: [f32; 3],
    item_visible_distance: f32,
    item_always_near: BTreeSet<String>,
    item_collider_states: BTreeMap<String, bool>,
    pub clickables: Vec<Clickable>,
    /// The buildings, in the caller's order (3g-2).
    pub buildings: Vec<ActiveBuilding>,
    /// Saved collision types also apply to buildings loaded later by script.
    pub(crate) retained_building_types: BTreeMap<String, u32>,
    /// Interior lighting choices (object-lighting.md rule 12), by lower-case name.
    pub interior_lighting: BTreeMap<String, bool>,
    /// Every loaded object's name, lower case (for "unknown object").
    pub known: BTreeSet<String>,
    /// The world's scripts by lower-case file name.
    sources: BTreeMap<String, Vec<u8>>,
    /// Placed objects that request ConnorCollision, with their last touch
    /// update in each of the six directions (connor-collision.md rules 7–10).
    contact_scripts: BTreeMap<String, (String, [u64; 6])>,
    pub queue: EventQueue,
    /// Local update cadence and diagnostic count; separate from simulation time.
    pub updates: u64,
    simulation_time: f32,
    pub terrain_changes: crate::ground_anim::GroundChanges,
    /// Cases in the installed 500.MSG requested by the world's help scripts.
    pub help_prompts: crate::starting_help::Requests,
    /// The Daventry doorway script asks whether a save has succeeded
    /// since this session began. Existing slots alone do not count.
    pub saved_this_session: bool,
    pub presentations: std::collections::VecDeque<crate::credits::Presentation>,
    /// Lines for `doors.log`, taken by the caller.
    pub log: Vec<String>,
    /// Lines for `traps.log`: everything while a trap's call runs.
    pub trap_log: Vec<String>,
    /// A trap's call is running: lines go to `trap_log`.
    in_trap: bool,
    /// Requests for Connor and the camera, taken by the caller.
    pub requests: Vec<Request>,
    /// Every item object and the item types (3e-2).
    pub items: Items,
    /// Lines about items for `items.log` (also in the other logs).
    pub item_log: Vec<String>,
    /// Sounds to start (M3 step 3h-2, `sound.md`), taken by the caller.
    pub sounds: Vec<Start>,
    /// Music requests now due (M3 step 3h-5, `sound.md` rule 57f), taken
    /// by the caller.
    pub music: Vec<MusicRequest>,
    /// For z -1 / -2 of a new world item; `None`: kept as written.
    pub heights: Option<Heights>,
    /// Variables a command set, for the script runner.
    vars_out: Vec<(String, String)>,
    /// Each object's accept list by lower-case name, read when it enters
    /// the world (or when first asked) and added to by
    /// `KQObject::setAccepts` (3g-3).
    accepts: BTreeMap<String, Accepts>,
    /// `getEndLoop <from> <to> 1`: lower-case `<from>` → `<to>` (one
    /// listener per object, `clicking.md` rule 21).
    end_loop_listeners: BTreeMap<String, String>,
    end_loop_listener_ids: BTreeMap<String,u64>,
    pending_end_loop_listeners: BTreeMap<String,String>,
    /// A script can select a temporary list across several callbacks.
    /// Connor is driven by the viewer, separate from the NPC players.
    connor_script_list: Option<String>,
    /// Every deleted object, lower case (`deleteObject`, 3g-5): events to
    /// it are dropped.
    deleted: BTreeSet<String>,
    /// `KQObject::setHidden` on other placed objects (3k-2), by
    /// lower-case name: overrides their file's `hidden=`.
    pub(crate) plain_hidden: BTreeMap<String, bool>,
    /// Script replacements for the near/far group masks, by lower-case
    /// object name (`objects.md` Q217). None in either slot uses the file.
    pub group_masks: BTreeMap<String, [Option<u16>; 2]>,
    /// Objects prepared for a script's `loadKQ` (3k-4): lower-case file
    /// name → the object's name and script.
    dormant: BTreeMap<String, (String, Option<String>)>,
    /// The prepared files a script's `loadKQ` brought in, in order: file
    /// and object name (`world-change.md` rule 12: kept with the world).
    came_in: Vec<(String, String)>,
    /// Template-created ordinary instances, with their original source and alias.
    pub object_copies: Vec<crate::object_checkpoint::ObjectCopy>,
    /// Each animated (not a character) and scripted object as added, by
    /// lower-case name: movement name, place, collision type (K-1).
    start_states: BTreeMap<String, (String, Placement, Option<u32>)>,
    /// Named KQObject props loaded while the persist manager was active.
    /// Only props moved while playing have a saved placement.
    pub prop_placements: BTreeMap<String, Option<Placement>>,
    /// Names deleted during the event running now: free only once it has
    /// finished (`clicking.md` rule 22, 3l-7).
    deleted_this_event: BTreeSet<String>,
    /// A deleted prop's last place is available to `tossItems` until its
    /// current script event ends. It is never restored as a live object.
    deleted_placements_this_event: BTreeMap<String, Placement>,
    /// Names a script's `loadKQ` brought in that the viewer has not yet
    /// handed over (it does so after the update, in `apply_loads`), lower
    /// case; and the events for them held meanwhile. `objects.md` "Where a
    /// world's objects come from" rule 6: the object is in the world at
    /// once, so a `sendEvent 0` on the next line reaches it in the same
    /// update (the Wizard's `magicmap` and its `Map1`).
    loading: BTreeSet<String>,
    held_for_load: Vec<Pending>,
    /// A script can set a newly loaded character's state before the
    /// viewer hands over its animated actor (objects.md rule 6).
    deferred_character_states: Vec<(String, String, Vec<String>, String)>,
    /// The files scripts may load while playing, by lower-case base name
    /// (M5 5d-2).
    pub(crate) templates: BTreeMap<String, Template>,
    /// Original monster type name to its prepared model and character.
    monster_templates: BTreeMap<String, MonsterTemplate>,
    /// Resolved command fields for live script-created monsters, by name.
    spawned_monsters: BTreeMap<String, Vec<String>>,
    /// KQS models used by scripts' loadAnim commands in the current world.
    pub script_shapes: BTreeMap<String, crate::door::DoorMovement>,
    /// Scripts a world command asked to run at once (`ScriptHost::take_calls`).
    calls_out: Vec<(String, Vec<String>)>,
    /// The active perspective and the script's paired-call memory (Q89/Q193).
    pub first_person: bool,
    /// Where the game camera is, set by the caller after its update.
    pub camera_at: Option<[f32; 3]>,
    pub camera_world: String,
    first_person_locked: bool,
    was_first_person: bool,
    scripted_first_person_pair: bool,
    /// Connor's jump, set by the caller before scripts run (M3 3m-1,
    /// `anim-scripts.md` rules 28–29): the jump movement (`jump`,
    /// `runJump`, `backJump`) while he is in the Jump state, else `None`.
    pub connor_jump: Option<&'static str>,
    /// Connor's stats and level (`Connor.kq`; 3i-6).
    pub connor_stats: Option<ConnorStats>,
    /// Ordinary terrain immunity and the separate world-hit sound gate.
    pub terrain_hazards: crate::terrain_hazards::State,
    /// How many stats events Connor has had (M4 4c-2): the bottom bar
    /// sends its values after each (`interface.md` rule 24).
    pub connor_stats_events: u64,
    /// The panel commands of scripts since the caller last looked (M4
    /// 4c-2, `interface.md` rule 15).
    pub gui_orders: Vec<GuiOrder>,
    /// Applied items with a duration: the running potions and their
    /// whole-second timers (M5 5g-2, `potions.md` rules 33–34).
    pub potions: Vec<crate::potions::Running>,
    /// Experience due for an item added (`potions.md` rule 41; M5 5g-8):
    /// game time, amount, the item type.
    pub pickup_experience: Vec<(f64, i64, String)>,
    /// The objects whose `groupsAlways` has bit 2048 (`potions.md` rule
    /// 31), set by the loader (M5 5g-7).
    pub reveal_objects: Vec<String>,
    /// `Reveal True` / `False` script calls to make, taken by
    /// `Active::update` (M5 5g-7).
    pub reveal_calls: Vec<(String, bool)>,
    /// `KQObject::dither <name> 1` (lower case), for the viewer (M5 5g-7;
    /// STAND-IN, Q144).
    pub dithered: BTreeMap<String, u8>,
    /// `KQObject::changeBmp <name> <old> <new>` (lower-case name): the one
    /// pair remembered per object, for the viewer (`characters.md` rule
    /// 4a; batch 2 D-6). `normal` removes it.
    pub bmp_swaps: BTreeMap<String, (String, String)>,
    pub swamp_tiles: BTreeMap<String, crate::tile_objects::SwampTile>,
    pub lava_tiles: BTreeMap<String, crate::tile_objects::LavaTile>,
    pub swamp_power: crate::tile_objects::SwampPower,
    pub solved_tile3: bool,
    pub object_projectiles: BTreeMap<String, crate::tile_objects::ObjectProjectile>,
    /// Scripted footsoundType values; loaded building defaults remain in the caller.
    pub footstep_types: BTreeMap<String, i64>,
    /// Connor's handsOff is on (a cutscene), set by the caller before each
    /// update (M5 5g-9, `potions.md` rule 26).
    pub connor_hands_off: bool,
    /// `makeTranslucent Connor <n>` (characters.md rule 22): his see-through
    /// value (256 = solid), for the viewer; `None` = never set. Dead City's
    /// Shadow fight (`ShadBat.cs`) uses it: the Shadow is part of his model.
    pub connor_translucency: Option<f32>,
    /// `allowShadows`: the script switch, separate from Graphics preferences.
    pub shadows_allowed: bool,
    /// The reason last logged by [`WorldState::note_connor_report`].
    connor_hidden_logged: Option<&'static str>,
    /// `setConnorFlag InTemple4 1` (M5 5g-4, `potions.md` rule 19).
    pub connor_in_temple4: bool,
    /// Every `setConnorFlag` flag (M6 6e-3, `world-change.md` rule 17:
    /// they go with Connor from world to world).
    pub connor_flags: BTreeMap<String, bool>,
    /// Connor's rope settings and status (M6 6a-1, `ropeandhook.md`
    /// rules 1–6).
    pub rope: crate::rope::Rope,
    /// Connor hangs on the rope (rule 7: no hook icon), set by the caller
    /// (M6 6a-3).
    pub connor_on_rope: bool,
    /// Connor is in the rope state, from `away` to `out` (rules 8, 27–30),
    /// set by the caller (M6 6a-3).
    pub connor_roping: bool,
    /// The rope's own first-person lock (rules 9, 12, 13, 26; M6 6a-2):
    /// kept apart from the paired `setThirdPerson` script calls.
    pub rope_first_person_lock: bool,
    pub(crate) resume_after_rope: bool,
    /// Lines for `rope.log` (M6 6a), taken by the caller.
    pub rope_log: Vec<String>,
    /// The current world's magic map (M6 6d, `magic-map.md` rule 3), set
    /// by the caller once loaded.
    pub map: Option<crate::magic_map::MapState>,
    /// Connor's per-map marks (rules 33, 37).
    pub map_marks: crate::magic_map::ConnorMapMarks,
    /// The map's view stored on Connor (rule 22), carried into the next
    /// world.
    pub map_view: crate::magic_map::View,
    /// Other worlds' maps by map index (rule 34): file, keys, where they
    /// came from (kept when Connor left the world, or the shipped file).
    pub other_maps: BTreeMap<usize, (String, kq8_data::magic_map::MapKeys, String)>,
    /// Whether Connor carried the `MagicMap` item at the last update
    /// (rule 2: arriving and leaving switch the map).
    pub map_item: Option<bool>,
    /// Lines for `map.log` (M6 6d), taken by the caller.
    pub map_log: Vec<String>,
    /// The world's portals by lower-case object name (M6 6e-6): their
    /// files' keys, set by the loader and by a `loadKQ` of a portal file.
    pub portals: BTreeMap<String, kq8_data::magic_map::PortalKeys>,
    /// Local controllers of the world haze edge (`hazer.md`, Q229).
    pub hazers: Vec<crate::hazer::Hazer>,
    /// Temple 3 Hall of Order logical cells (`push-tile.md`, Q228).
    pub push_tiles: Option<crate::push_tile::PushTiles>,
    /// Connor's Portal state (`world-change.md` rules 2-5), if he is in it.
    pub connor_portal: Option<crate::portal::PortalState>,
    /// Portal files a script may `loadKQ` while playing (M6 6e-6c).
    portal_files: BTreeMap<String, kq8_data::magic_map::PortalKeys>,
    /// The status icon places (M5 5g-3, `potions.md` rule 35).
    pub status_icons: [Option<crate::potions::StatusIcon>; crate::potions::ICON_PLACES],
    /// Item descriptions to play (M4 4c-3, `talking.md` rule 20).
    pub item_voices: Vec<crate::connor_inventory::ItemVoice>,
    /// The item Connor holds as the pointer (M4 4c-4, `inventory.md`
    /// rules 9, 12): its object's name.
    pub hand: Option<String>,
    /// `goldCoinPersists 1` (`inventory.md` rule 12).
    pub gold_persists: bool,
    /// When Connor last said the scroll can't be taken (game time; rule 9).
    pub scroll_remark_at: Option<f64>,
    /// Other objects' stats by lower-case name (`stats=`, doors 10,000
    /// health without one; 3i-6).
    pub stats: BTreeMap<String, Stats>,
    /// Non-character names loaded with the original persist manager on.
    pub persistent_stat_objects: BTreeSet<String>,
    /// Last damaging weapon kind for an ordinary object's Die callback.
    pub object_hit_kinds: BTreeMap<String, crate::fight::HitKind>,
    /// Immutable .kq stats defaults, independent of the live named copy.
    pub object_stat_defaults: BTreeMap<String, Stats>,
    /// Objects whose collider is out of the collision world now (group
    /// bit 0x8 lost: far, off or hidden; `object-lighting.md` rule 41),
    /// lower case: clicks pass through them (M1 step 7b).
    switched_off: BTreeSet<String>,
    /// The props present from the start have had their first trap contact
    /// ([`Active::register_standing_props`]). False again after a restore.
    pub standing_props_registered: bool,
    /// Remarks and speech (M4 4a-2, `talking.md`): every character's
    /// queue of lines.
    pub talk: Talk,
    /// `KQMonster::stateChangeNotify <recipient> <issuer>` (rule 13):
    /// lower-case issuer → its recipients, in the order registered.
    notify: BTreeMap<String, Vec<String>>,
    /// Connor can turn to face a listener now: he is in Wait or Move
    /// (`talking.md` rule 7). Set by the caller before scripts run.
    pub connor_can_turn: bool,
    /// Where Connor stands, set by the caller before scripts run.
    pub connor_at: Option<[f32; 3]>,
    /// His heading (the turn about z, as `move Connor … rz` sets it), set
    /// with `connor_at`: `getLoc Connor` gives it as his turn.
    pub connor_heading: f32,
    /// Connor's flinch settings from scripts (`fighting.md` rules 23, 29;
    /// batch 2 D-7): `normalReactPercent` (`None`: his own 0.5) and the
    /// special react movement with its percent.
    pub connor_react: (Option<f32>, Option<(String, f32)>),
    /// `KQConner::setRequiredWeaponMode` (`ranged-weapons.md` rule 9):
    /// the mode required (-1 none) and the script named.
    pub required_weapon_mode: (i64, Option<String>),
    /// Objects `KQObject::lightOnFire` set on fire (`object-lighting.md`
    /// rule 37: group bit 0x1000; the hazard path reads it).
    pub on_fire: BTreeSet<String>,
    /// The world's `KQMonster` objects (`talking.md` rule 6).
    pub monsters: Vec<Monster>,
    /// Characters prepared for a script's `loadKQ`: they join `monsters`
    /// when loaded (2026-10-22, the Castle's Lucreto).
    pub dormant_monsters: Vec<Monster>,
    /// Characters near or far now (lower case), set by the caller before
    /// each update (`characters.md` rule 11).
    pub characters_in_range: BTreeSet<String>,
    /// Characters whose collider is on now (lower case): near, not far,
    /// off or hidden (`characters.md` rule 33), set by the caller before
    /// each update (M4 4d-12-2).
    pub characters_solid: BTreeSet<String>,
    /// The characters solid for Connor where they stand now, rebuilt by
    /// [`Active::characters_gravity`] (M4 4d-12-2).
    pub character_colliders: Vec<crate::collide::CylinderCollider>,
    /// Lines for `characters.log` (M4 4d-3), taken by the caller.
    pub character_log: Vec<String>,
    /// Lines for `fight.log` (M5 5c), taken by the caller.
    pub fight_log: Vec<String>,
    /// The active characters, lower case, in the order they joined
    /// (`character-movement.md` rule 20; M5 5a-4).
    pub active_list: Vec<String>,
    /// `KQWorld::MaxMonsters` (rule 20), set by the caller.
    pub max_monsters: usize,
    /// Connor's forward or back key is held now (`character-movement.md`
    /// rule 25, Q133 b; a scripted walk sends no key), set by the caller.
    pub connor_move_key: bool,
    /// Connor's back key is held now (`fighting.md` rule 13: the reach is
    /// 1.25 × then; M5 5c-3), set by the caller.
    pub connor_back_key: bool,
    /// What `Connor.kq` gives the fight (M5 5c-4), set by the caller.
    pub connor_fight: Option<crate::fight::ConnorFight>,
    /// Connor is in his dying state: hits are ignored (`fighting.md` rule
    /// 29).
    pub connor_dying: bool,
    /// A state request waiting for its current owner's exit gate (Q192).
    pub pending_combat_death: Option<crate::fight::HitKind>,
    /// Wait retains Stop at rest. The viewer supplies its live selection
    /// before the world processes damage and end-of-movement events.
    pub connor_wait_retains_stop: bool,
    /// Logical dying entry occurred once, independent of presentation/state mirroring.
    pub connor_death_entered: bool,
    /// Last accepted weapon hit; stats-event deaths retain its kind
    /// (anim-scripts.md rule 20), Normal before any hit.
    pub connor_last_hit: Option<crate::fight::HitKind>,
    /// At 15 updates per second, the scripted game-over check is due 45 updates after entry.
    pub scripted_death: crate::connor::ScriptedDeath,
    /// The fight's random draws (the rolls, M5 5c).
    pub fight_rng: crate::emitter::Rng,
    /// Shared unseen-hit/battle-cry speech deadline. It survives an
    /// in-process world change, but the original save path did not expose
    /// it in Q214's bounded study (`fighting.md` rule 25).
    pub combat_speech_deadline: f64,
    /// The weapon Connor has ready (its type name; `inventory.md` rule 9,
    /// `fighting.md` rule 39; M5 5c-5), `None` = none drawn; since M5 5f-3
    /// the hand or the ranged one, as `weapon_mode` says.
    pub weapon_ready: Option<String>,
    /// What is ready: hand, ranged or none (`ranged-weapons.md` rule 1;
    /// M5 5f-3).
    pub weapon_mode: crate::weapons::WeaponMode,
    /// The last weapon put away was the ranged one (rule 2's Delete).
    pub last_away_ranged: bool,
    /// Requests for a new mode, taken by the viewer, which knows his
    /// state (rules 1, 5, 9).
    pub weapon_requests: Vec<crate::weapons::Request>,
    /// The bolt file Connor shoots and his shoot offset (own space): the
    /// start values of `Connor.kq`, then the last ranged item's
    /// (`ranged-weapons.md` rules 17, 21; M5 5f-4), set by
    /// [`WorldState::set_connor_fight`].
    pub connor_projectile: Option<String>,
    pub connor_shoot_offset: [f32; 3],
    /// The ready weapon was swapped by picking up another (5d fix 11):
    /// Connor takes its stance at once, nothing plays. Taken by the viewer.
    pub weapon_swapped: bool,
    /// The combat level's factor (`fighting.md` rule 3): 1.0 by default.
    pub combat_level: f32,
    /// Test switch (ours, not in the original): no character is alarmed,
    /// so none chases or attacks Connor; the alarmed ones give up.
    pub ai_off: bool,
    /// Test switch (ours, not in the original): god mode. Hits on Connor
    /// do nothing (no health lost, no flinch, no death); the viewer also
    /// switches off his fall death (`Mover::no_fall_death`).
    pub god_mode: bool,
    /// Bodies left by the dead (`fighting.md` rule 32; M5 5c-7).
    pub corpses: Vec<crate::fight::Corpse>,
    /// Scripts of the dead to call with `Die <kind>` (rule 32.3), taken
    /// by `Active::update`.
    pub die_calls: Vec<(String, &'static str)>,
    /// Scripts to call with `ProjImmune`: a bolt hit them and their type
    /// has bit 0x4000 (`ranged-weapons.md` rule 30; M5 5f-1).
    pub immune_calls: Vec<String>,
    pub(crate) projectile_calls: Vec<(String, String, &'static str, Placement)>,
    projectile_caller: Option<(String, Placement)>,
    /// Scripts to call with `ConnorAction`: Azriel's Hammer touched the
    /// Dead City lever (`azriel-hammer.md` rule 8; M6 6b-2).
    pub hammer_calls: Vec<String>,
    /// Azriel's Hammer came back (rule 9): the thrower and a log text,
    /// taken by the viewer (Connor plays `catch`).
    pub hammers_back: Vec<(String, String)>,
    /// Thrown items in the air (`items.md` rule 12; M5 5c-8).
    pub flights: Vec<crate::item::Flight>,
    /// Weapons laid where a death left them, waiting for their line test
    /// (`fighting.md` rule 31a; C-2): done with the thrown items' step.
    pub laid_checks: Vec<crate::fight::LaidCheck>,
    /// The item a death made last (`fighting.md` rules 31, 31a: the
    /// script variable `NewInvItem`), set before the next `Die` calls.
    pub new_inv_item: Option<String>,
    /// Projectile files by lower-case name (`fighting.md` rule 36; M5
    /// 5c-9), set by the caller.
    pub projectiles: std::collections::BTreeMap<String, kq8_data::characters::ProjectileKeys>,
    /// Bolts in the air (M5 5c-9), and how many were shot (their names).
    pub bolts: Vec<crate::fight::Bolt>,
    /// Elemental launch notices pending the renderer's effect step.
    pub bolt_effect_spawns: Vec<crate::fight::BoltEffectSpawn>,
    pub weeper_drains: Vec<crate::weeper::Drain>,
    pub weeper_links: std::collections::BTreeSet<usize>,
    pub bolts_shot: u64,
    /// Where Connor was at the last update (his speed for the aim, rule
    /// 36).
    pub connor_was: Option<[f32; 3]>,
    /// The conversation info objects (M4 4e-3, `conversation.md` rule 3).
    pub conv_infos: Vec<kq8_data::conv_info::ConvInfo>,
    /// The conversation going on or asked for (`crate::conversation`).
    pub conversation: Option<crate::conversation::Conversation>,
    /// Connor is to leave his talk state (why), at the next
    /// `Active::conversation_tick` (rule 15).
    pub connor_leave: Option<String>,
    /// Lines for `conversation.log` (M4 4e-3), taken by the caller.
    pub conversation_log: Vec<String>,
    /// Connor's lip-sync codes 8–16 of this update (gestures,
    /// `conversation.md` rule 18; M4 4e-7), taken by the caller.
    pub connor_gestures: Vec<u16>,
    /// Connor's state number now (`characters.md` rule 16), set by the
    /// caller after his update; `None` = not known (no Connor).
    pub connor_state: Option<u32>,
    /// The state number last seen per character (lower case), for the
    /// `StateChange` messages (rules 14-16).
    pub(crate) state_seen: BTreeMap<String, u32>,
    /// The script command `random`'s draws (`anim-scripts.md` rule 36).
    script_rng: crate::emitter::Rng,
}

/// A placed `KQMonster` (M4 4a-2): monsters don't move or fight yet (M5);
/// for speech only their name, place and script.
#[derive(Debug, Clone, PartialEq)]
pub struct Monster {
    pub name: String,
    pub position: [f32; 3],
    pub script: Option<String>,
    /// Its goodbye and welcome-back lines (`conversation.md` rule 20).
    pub goodbye: Option<Tuple>,
    pub welcome_back: Option<Tuple>,
}

impl WorldState {
    /// The objects that have left this world (M6 6e-8, `world-change.md`
    /// rule 12: deleted objects are not in the kept world): deleted ones,
    /// items carried by Connor or used up, characters dead or gone. Lower
    /// case. On a return they are not loaded again.
    pub fn gone_names(&self) -> Vec<String> {
        self.gone_names_with_dying(true)
    }

    /// A disk save resumes the current world's death movements. Those
    /// actors leave only after their death-end event has run.
    pub fn gone_names_for_disk_save(&self) -> Vec<String> {
        self.gone_names_with_dying(false)
    }

    fn gone_names_with_dying(&self, include_dying: bool) -> Vec<String> {
        let mut out: BTreeSet<String> = self.deleted.clone();
        for o in &self.items.objects {
            if o.carried_by(crate::talk::CONNOR) || matches!(o.place, crate::item::Place::Gone) {
                out.insert(o.name.to_ascii_lowercase());
            }
        }
        // A name legally reused after deletion belongs to the new live
        // actor; the retired animation is only a renderer tombstone.
        let removed = |a: &AnimObject| a.gone || (include_dying
            && a.character.as_deref().is_some_and(|c| c.removed_on_departure()));
        let live_names: BTreeSet<_> = self.anims.iter().filter(|a| !removed(a))
            .map(|a| a.player.name.to_ascii_lowercase()).collect();
        for (i, a) in self.anims.iter().enumerate() {
            if removed(a) && !self.weeper_links.contains(&i) && !live_names.contains(&a.player.name.to_ascii_lowercase()) {
                out.insert(a.player.name.to_ascii_lowercase());
            }
        }
        out.into_iter().collect()
    }

    /// The animated (not characters) and scripted objects still here whose
    /// movement, place or collision type changed since they were added
    /// (K-1, `world-change.md` rule 12). **Ours:** unchanged ones are
    /// left out (the original keeps every object): they load as on a
    /// first visit.
    pub fn kept_states(&self) -> Vec<KeptState> {
        self.kept_states_including(&BTreeSet::new())
    }

    /// Called after a physical push or a script move has actually moved a prop.
    pub fn record_prop_placement(&mut self, name: &str, placement: Placement) {
        if let Some(saved) = self.prop_placements.get_mut(&name.to_ascii_lowercase()) {
            *saved = Some(placement);
        }
    }

    /// An object restored on a prior visit started this visit in its
    /// modified state. Keep tracking it even if its movement stays there.
    pub fn kept_states_including(&self, previously_kept: &BTreeSet<String>) -> Vec<KeptState> {
        let anims = self.anims.iter().filter(|a| !a.gone && a.character.is_none()).map(|a| {
            let copy = self.object_copies.iter().any(|c| c.name.eq_ignore_ascii_case(&a.player.name));
            let kind = copy.then(|| self.clickables.iter().find(|c| !c.gone && c.name.eq_ignore_ascii_case(&a.player.name)))
                .flatten().map(|c| c.collision_type);
            (&a.player, kind)
        });
        let objects = self.objects.iter().filter(|o| !o.gone).map(|o| (&o.player, Some(o.collision_type)));
        anims
            .chain(objects)
            .filter(|(p, collision_type)| {
                let name = p.name.to_ascii_lowercase();
                previously_kept.contains(&name) || self.start_states.get(&name).is_some_and(|(movement, placement, start_type)| {
                    !p.movement_name().eq_ignore_ascii_case(movement) || p.base != *placement || collision_type != start_type
                })
            })
            .map(|(p, collision_type)| KeptState {
                name: p.name.clone(),
                movement: p.movement_name().to_string(),
                phase: p.phase,
                waiting: p.waiting.clone(),
                placement: p.base,
                collision_type,
            })
            .collect()
    }

    /// The prepared files a script's `loadKQ` brought into this world
    /// while playing whose object is still here, in the order they came
    /// (M6 6e-8, `world-change.md` rules 12, 14.5: kept with the world and
    /// loaded again on a return; Daventry's `waterfa2.kq` from `bricks.cs`).
    /// Lower-case file names.
    pub fn came_in_files(&self) -> Vec<String> {
        let gone: BTreeSet<String> = self.gone_names().into_iter().collect();
        self.came_in.iter().filter(|(_, name)| !gone.contains(&name.to_ascii_lowercase())).map(|(file, _)| file.clone()).collect()
    }

    pub fn saved_object_copies(&self) -> Vec<crate::object_checkpoint::ObjectCopy> {
        self.object_copies.iter().filter_map(|copy| {
            let key = copy.name.to_ascii_lowercase();
            if !self.known.contains(&key) || self.is_gone(&copy.name) || !self.persistent_stat_objects.contains(&key) { return None; }
            let mut saved = copy.clone();
            saved.placement = self.prop_placements.get(&key).copied().flatten()
                .or_else(|| self.objects.iter().rev().find(|o| !o.gone && o.name().eq_ignore_ascii_case(&copy.name)).map(|o| o.player.base))
                .or_else(|| self.anims.iter().rev().find(|o| !o.gone && o.player.name.eq_ignore_ascii_case(&copy.name)).map(|o| o.player.base))
                .or_else(|| self.clickables.iter().rev().find(|o| !o.gone && o.name.eq_ignore_ascii_case(&copy.name)).map(|o| o.placement))
                .unwrap_or(copy.placement);
            Some(saved)
        }).collect()
    }

    fn object_die_kind(&self, name: &str) -> &'static str {
        self.object_hit_kinds.get(&name.to_ascii_lowercase()).map_or(DIE_KIND, |kind| kind.name())
    }

    pub fn now(&self) -> f64 {
        self.simulation_time as f64
    }

    /// `potions.md` rule 26 (M5 5g-6, 5g-9): where the characters are
    /// told Connor is: 100,000 below his place while Invisible runs, he is
    /// in the rope state (`ropeandhook.md` rule 29, M6 6a-6) or a cutscene
    /// has handsOff on.
    /// `potions.md` rules 31, 32: the reveal objects in the world now (a
    /// copy prepared for a script's `loadKQ` only once it came in; not
    /// one deleted). Batch 2 D-6: Dead City's `tileshow`.
    pub fn reveal_objects_here(&self) -> Vec<String> {
        self.reveal_objects.iter().filter(|n| self.known.contains(&n.to_ascii_lowercase()) && !self.deleted.contains(&n.to_ascii_lowercase())).cloned().collect()
    }

    pub fn connor_reported(&self) -> Option<[f32; 3]> {
        let p = self.connor_at?;
        Some(if self.connor_hidden_why().is_some() { [p[0], p[1], p[2] - crate::potions::HIDDEN_DROP] } else { p })
    }

    /// Why the characters are told Connor is far below (rule 26), if they
    /// are.
    pub fn connor_hidden_why(&self) -> Option<&'static str> {
        if self.connor_invisible() {
            Some("the Invisible potion")
        } else if self.connor_roping {
            // ropeandhook.md rule 29 (M6 6a-6).
            Some("the rope state")
        } else if self.connor_hands_off {
            Some("a cutscene (handsOff)")
        } else if self.connor_state == Some(crate::character::state_number::TALK) {
            // potions.md rule 26 (Q146): only his talk state, not remarks.
            Some("his talk state (a conversation)")
        } else {
            None
        }
    }

    /// Rule 26: logs each change of what the characters are told
    /// (`characters.log`), once per update.
    pub(crate) fn note_connor_report(&mut self) {
        let why = self.connor_hidden_why();
        if why == self.connor_hidden_logged {
            return;
        }
        self.connor_hidden_logged = why;
        let line = match why {
            Some(w) => format!("characters are told Connor is 100,000 below where he is: {w} (potions.md rule 26)"),
            None => "characters are told where Connor really is again (potions.md rule 26)".to_string(),
        };
        self.character_log.push(format!("update {}: Connor: {line}", self.updates));
        self.note(line);
    }

    /// The Invisible potion runs (rule 28: `KQConner::checkInvisible`).
    pub fn connor_invisible(&self) -> bool {
        self.potions.iter().any(|r| r.effect == crate::potions::Effect::Invisible)
    }

    /// A line about the fight (M5 5c): `fight.log`, `characters.log` and
    /// the current log.
    pub fn fight_note(&mut self, who: &str, line: impl AsRef<str>) {
        self.fight_log.push(format!("update {}: {who}: {}", self.updates, line.as_ref()));
        self.character_note(who, line);
    }

    /// A line about a character: the current log and `characters.log`.
    pub(crate) fn character_note(&mut self, who: &str, line: impl AsRef<str>) {
        let line = format!("{who}: {}", line.as_ref());
        self.character_log.push(format!("update {}: {line}", self.updates));
        self.note(line);
    }

    /// `characters.md` rule 12 (M4 4d-9): the start-up runs before a
    /// character's first movement request (`why`), whatever its range.
    pub(crate) fn start_up_character(&mut self, i: usize, why: &str) {
        let now = self.now();
        let a = &mut self.anims[i];
        let Some(c) = a.character.as_mut() else { return };
        if let Some(line) = c.start_up(&mut a.player, now, why) {
            let name = a.player.name.clone();
            self.character_note(&name, line);
        }
    }

    /// Rule 12.2: each character's queued Wait, if due (after each pass
    /// over the event queue; whatever its range).
    fn characters_due(&mut self, now: f64) {
        for i in 0..self.anims.len() {
            if self.anims[i].gone {
                continue;
            }
            let a = &mut self.anims[i];
            let Some(c) = a.character.as_mut() else { continue };
            if let Some(line) = c.wait_due(&mut a.player, now) {
                let name = a.player.name.clone();
                self.character_note(&name, line);
            }
        }
        self.mandragor_roots_due(now);
        self.dragon_heads_due(now);
    }

    /// `characters.md` rule 8 (M4 4d-6b-2): every character's mover, once
    /// per update after the characters' own update.
    ///
    /// M5 5a-3 (`character-movement.md` rules 6, 33–35, Q128): each
    /// character's move sees the terrain, the buildings (mask bit 0x8),
    /// and as obstacles the plain objects, the other characters (their
    /// cylinders where they stand now, while solid) and Connor whose type
    /// its mask covers in the bits of its own touch table; `colliderMask=0`
    /// sees nothing but the ground check.
    fn move_character(&mut self, i: usize, ground: &dyn crate::connor_mover::GroundLookup, buildings: &[crate::collide::BuildingCollider], objects: &[crate::collide::BoxCollider], by_mask: &mut BTreeMap<u32, Vec<crate::collide::BoxCollider>>) {
        use crate::collide::CylinderCollider;
        let now = self.now();
        let Some(c) = self.anims[i].character.as_deref() else { return };
        let (mask, hits_buildings) = (c.collision_mask, c.hits_buildings);
        let obstacle = |t: u32| mask & t & crate::character::OWN_TOUCH_OBSTACLES != 0;
        let objs = by_mask.entry(mask).or_insert_with(|| objects.iter().filter(|o| obstacle(o.kind.collision_type)).cloned().collect());
        // The others where they stand now (those already moved in this
        // pass, at their new place).
        let mut others: Vec<CylinderCollider> = self
            .anims
            .iter()
            .enumerate()
            .filter(|(j, a)| *j != i && !a.gone && self.characters_solid.contains(&a.player.name.to_ascii_lowercase()))
            .filter_map(|(_, a)| {
                let o = a.character.as_deref()?;
                if o.unborn || !obstacle(o.collision_type) { return None; }
                o.movement_collider(&a.player.name, a.player.base)
            })
            .collect();
        // Q132 (c) stand-in: Connor as the same cylinder, from his box.
        let (connor_type, connor_mask) = self.connor_collision();
        if let (true, Some(at)) = (obstacle(connor_type), self.connor_at) {
            let (min, max) = crate::connor_mover::CONNOR_BOX;
            others.push(CylinderCollider::from_box("Connor", at, min, max, connor_type, connor_mask));
        }
        let mut world = crate::connor_mover::Scene::new(ground, if hits_buildings { buildings } else { &[] }, if mask == 0 { &[] } else { objs });
        if mask != 0 {
            world.characters = &others;
        }
        let a = &mut self.anims[i];
        let Some(c) = a.character.as_deref_mut() else { return };
        let notes = c.gravity_step(&mut a.player, &world, now);
        let name = a.player.name.clone();
        let at = a.player.placement();
        if let Some(k) = self.clickables.iter_mut().find(|k| k.name.eq_ignore_ascii_case(&name)) {
            k.placement = at;
        }
        for n in notes {
            self.character_note(&name, n);
        }
    }

    /// Q209: a Mandragor root follows its sibling tree's world pose rather
    /// than taking an independent gravity or walking step.
    fn sync_mandragor_roots(&mut self) {
        let roots: Vec<_> = self.anims.iter().enumerate().filter_map(|(i, a)| {
            let link = a.character.as_deref()?.mandragor_root.as_ref()?;
            (!a.gone && link.linked).then(|| (i, link.tree.clone(), link.offset, link.last_tree_pose))
        }).collect();
        for (i, tree_name, offset, last_tree_pose) in roots {
            let Some(tree_i) = self.anim_index(&tree_name) else { continue };
            if self.anims[tree_i].gone { continue; }
            let tree_pose = self.anims[tree_i].player.base;
            if last_tree_pose == Some(tree_pose) { continue; }
            let pose = crate::character::mandragor_root_pose(tree_pose, offset);
            let a = &mut self.anims[i];
            a.character.as_deref_mut().unwrap().mandragor_root.as_mut().unwrap().last_tree_pose = Some(tree_pose);
            if a.player.base == pose {
                if last_tree_pose.is_some() { self.mandragor_root_proximity(i); }
                continue;
            }
            a.player.base = pose;
            if let Some(mover) = a.character.as_deref_mut().and_then(|c| c.mover.as_deref_mut()) {
                mover.position = pose.position;
            }
            let name = a.player.name.clone();
            if let Some(k) = self.clickables.iter_mut().find(|k| k.name.eq_ignore_ascii_case(&name)) {
                k.placement = a.player.placement();
            }
            self.character_note(&name, format!(
                "Mandragor root follows {tree_name} at ({:.0}, {:.0}, {:.0})",
                pose.position[0], pose.position[1], pose.position[2],
            ));
            if last_tree_pose.is_some() {
                self.mandragor_root_proximity(i);
            }
        }
    }

    /// Q209: a linked root reacts to a tree-movement notification or the
    /// start of its rebirth. The move event is resolved by Connor's normal
    /// mover; this helper does not deal damage or guess collision outcomes.
    pub(crate) fn mandragor_root_proximity(&mut self, i: usize) {
        let Some(connor) = self.connor_at else { return };
        if self.connor_state == Some(crate::character::state_number::SPECIAL) { return; }
        let Some(root) = self.anims.get(i) else { return };
        let Some(link) = root.character.as_deref().and_then(|c| c.mandragor_root.as_ref()) else { return };
        if !link.linked || link.too_close <= 0.0 || link.repel_dist <= 0.0 { return; }
        let Some(tree_i) = self.anim_index(&link.tree) else { return };
        if self.anims[tree_i].gone { return; }
        let root_at = root.player.base.position;
        let tree_at = self.anims[tree_i].player.base.position;
        let nearby = (connor[0] - root_at[0]).hypot(connor[1] - root_at[1]);
        if nearby >= link.too_close { return; }
        let toward_tree = [tree_at[0] - connor[0], tree_at[1] - connor[1]];
        let length = toward_tree[0].hypot(toward_tree[1]);
        if length <= f32::EPSILON { return; }
        let destination = [
            root_at[0] + link.repel_dist * toward_tree[0] / length,
            root_at[1] + link.repel_dist * toward_tree[1] / length,
            connor[2],
        ];
        let name = root.player.name.clone();
        let data = ["0".to_string(), destination[0].to_string(), destination[1].to_string(),
            destination[2].to_string(), "0".into(), "0".into(), self.connor_heading.to_string()];
        self.queue.send(self.now(), 0.0, CONNOR, "KQMoveEvent", &data, &format!("Mandragor root {name}"));
        self.requests.push(Request::ConnorSpecial { items: "reactback".into(), at: format!("Mandragor root {name}") });
        self.character_note(&name, format!("Mandragor proximity: Connor horizontal distance {nearby:.1}, move event toward ({:.1}, {:.1}, {:.1}), reactback, no direct damage", destination[0], destination[1], destination[2]));
    }

    /// M4 4d-12-2: the characters solid for Connor, as cylinders where they
    /// stand now (`connor-collision.md` rules 2, 4, 18; `characters.md`
    /// rules 9, 16, 33): not deleted, with a box, not in Birth, its
    /// collider on, and Connor's mask covering its type (so he is told and
    /// it is a wall for him). Logs each change to solid / not solid.
    pub fn update_character_colliders(&mut self) {
        let mut now = Vec::new();
        let mut why_not = Vec::new();
        for a in &self.anims {
            let Some(c) = a.character.as_deref() else { continue };
            let name = &a.player.name;
            let why = if a.gone {
                Some("deleted")
            } else if c.unborn {
                // characters.md rule 16; a sinking zombie stays solid
                // until its `hide` ends (character-movement.md rule 30).
                Some("underground (rule 16)")
            } else if !self.characters_solid.contains(&name.to_ascii_lowercase()) {
                Some("its collider is off (far, off or hidden, rule 33)")
            } else if CONNOR_MASK & !crate::trap::TRAP_TYPE & c.collision_type == 0 {
                // Rule 4: he ignores type 0x10 (traps).
                Some("Connor's mask does not cover its type (traps' 0x10 ignored)")
            } else {
                None
            };
            if let Some(w) = why {
                why_not.push((name.clone(), w));
            } else if let Some(body) = c.movement_collider(name, a.player.base) {
                now.push(body);
            } else {
                why_not.push((name.clone(), "no box (rule 9)"));
            }
        }
        let was: Vec<String> = self.character_colliders.iter().map(|c| c.name.clone()).collect();
        for c in now.iter().filter(|c| !was.contains(&c.name)) {
            if let Some(b) = &c.box_shape {
                self.character_note(&c.name, format!(
                    "solid for Connor: collisionShape=2 box {:?} .. {:?} at {:?} (Q222)",
                    b.min, b.max, b.placement.position,
                ));
                continue;
            }
            let p = c.position;
            let line = format!(
                "solid for Connor: cylinder radius {:.0} (+ his ball radius), height {:.0} from ({:.0}, {:.0}, {:.0}); type {:#x} mask {:#x}{} (connor-collision.md rule 18)",
                c.radius,
                c.height,
                p[0],
                p[1],
                p[2],
                c.collision_type,
                c.collision_mask,
                if c.collision_type & crate::collide::CREATURE_BITS != 0 { "; a creature: starting inside is no hit" } else { "; not a creature: starting inside is a hit" }
            );
            self.character_note(&c.name.clone(), line);
        }
        for (name, why) in why_not.into_iter().filter(|(n, _)| was.contains(n)) {
            self.character_note(&name, format!("not solid for Connor: {why}"));
        }
        self.character_colliders = now;
    }

    /// During scripted Die, neither side of Connor's collision pair participates.
    pub fn connor_collision(&self) -> (u32, u32) {
        if self.scripted_death != crate::connor::ScriptedDeath::None { (0, 0) } else { (CONNOR_TYPE, CONNOR_MASK) }
    }

    /// The character called `name` (not deleted): its index in `anims`.
    pub fn character_index(&self, name: &str) -> Option<usize> {
        self.anims.iter().position(|a| !a.gone && a.character.is_some() && a.player.name.eq_ignore_ascii_case(name))
    }

    pub(crate) fn note(&mut self, line: impl AsRef<str>) {
        let line = format!("update {}: {}", self.updates, line.as_ref());
        if self.in_trap {
            self.trap_log.push(line);
        } else {
            self.log.push(line);
        }
    }

    /// A line about items: `items.log` and the current log.
    /// A line about the rope (M6 6a): `rope.log` and the current log.
    pub fn rope_note(&mut self, line: impl AsRef<str>) {
        self.rope_log.push(format!("update {}: {}", self.updates, line.as_ref()));
        self.note(line);
    }

    /// Connor carries an item of category `Rope` (`ropeandhook.md` rule
    /// 4): its object's name.
    pub fn connor_rope(&self) -> Option<String> {
        self.items.objects.iter().filter(|o| o.carried_by(CONNOR)).find(|o| self.items.kind(&o.kind).is_some_and(|t| t.category == crate::rope::ROPE_CATEGORY)).map(|o| o.name.clone())
    }

    /// The six `KQConner::setRope*` commands (M6 6a-1, rules 2–6).
    fn rope_command(&mut self, words: &[String], at: &str) -> Option<String> {
        let carries = self.connor_rope().is_some();
        let now = self.now();
        let d = self.rope.command(words, carries, now)?;
        let mut line = format!("{at}: {}", d.line);
        if d.put_back {
            // Rule 6: a held rope goes back.
            let held = self.hand.as_ref().filter(|h| self.items.get(h).and_then(|o| self.items.kind(&o.kind)).is_some_and(|t| t.category == crate::rope::ROPE_CATEGORY)).cloned();
            if let Some(h) = held {
                self.hand = None;
                line += &format!("; {h} was in hand: put back, the play pointer again (rule 6)");
                self.item_note(format!("{h}: put back by setRope None (ropeandhook.md rule 6)"));
            }
        }
        self.rope_note(line);
        self.rope_icon_step();
        Some(d.result.to_string())
    }

    /// Rule 7: the hook icon for the status now (and rule 4: none without
    /// the rope; none while on the rope), each change logged.
    pub fn rope_icon_step(&mut self) {
        let wanted = self.rope.icon(self.connor_rope().is_some(), self.connor_on_rope);
        for line in crate::rope::sync_icon(&mut self.status_icons, wanted) {
            self.rope_note(format!("hook icon: {line}"));
        }
    }

    pub(crate) fn item_note(&mut self, line: impl AsRef<str>) {
        self.item_log.push(format!("update {}: {}", self.updates, line.as_ref()));
        self.note(line);
    }

    /// The animated object `name`: the live one when a deleted copy of
    /// the same name is still listed (Dead City's `tikip3.kq` loaded as
    /// `UniqueTikiName2` on every push), else the listed one.
    pub fn anim_index(&self, name: &str) -> Option<usize> {
        let same = |a: &AnimObject| a.player.name.eq_ignore_ascii_case(name);
        self.anims.iter().position(|a| !a.gone && same(a)).or_else(|| self.anims.iter().position(same))
    }

    /// The scripted object `name`, the live one first (as `anim_index`).
    pub fn object_index(&self, name: &str) -> Option<usize> {
        let same = |o: &ActiveObject| o.name().eq_ignore_ascii_case(name);
        self.objects.iter().position(|o| !o.gone && same(o)).or_else(|| self.objects.iter().position(same))
    }

    pub fn chest_index(&self, name: &str) -> Option<usize> {
        self.chests.iter().position(|c| c.chest.name.eq_ignore_ascii_case(name))
    }

    /// Makes a world item at `position` (z -1 / -2: floor / surface,
    /// `objects.md` Q17 rule 2) and returns its name.
    /// What Connor's inventory plays when an item of type `kind` goes in
    /// (items.md rule 7, Q61: every add, not placed in the world): a plain
    /// one-shot in group 0 (`sound.md` rule 42).
    fn pickup_sound(&mut self, kind: &str) -> String {
        let sound = self.items.kind(kind).and_then(|t| t.pickup_sound.clone());
        if let Some(name) = &sound {
            self.sounds.push(Start::plain_one_shot(name, format!("pickup of {kind}")));
        }
        format!("pickup sound {}", sound.as_deref().unwrap_or("none"))
    }

    /// A `playsound` cue of an animated object at `position` (`sound.md`
    /// rule 35): a placed one-shot, 5,000 / 25,000, group 0. Returns what
    /// the log line says about it.
    fn cue_sound(&mut self, what: &str, cue: &str, position: [f32; 3]) -> &'static str {
        let mut words = cue.split_whitespace();
        let first = words.next().unwrap_or("");
        // anim-scripts.md rule 7 (M5 5c-2): done by the player itself.
        if first.eq_ignore_ascii_case("interruptable") {
            return if words.next().and_then(|n| n.parse::<f64>().ok()).is_some_and(|n| n != 0.0) { "can be cut short from here, anim-scripts.md rule 7" } else { "can't be cut short from here, anim-scripts.md rule 7" };
        }
        if !first.eq_ignore_ascii_case("playsound") {
            return "cue action not done";
        }
        match words.next() {
            Some(name) => {
                self.sounds.push(Start::placed_one_shot(name, position, format!("{what} cue")));
                "sound started"
            }
            None => "playsound without a file name; nothing",
        }
    }

    /// `KQSound::play <file>` (`sound.md` rule 40): a plain one-shot in
    /// group 0 (group 1 only while the game is paused; there is no pause
    /// yet).
    fn play_sound(&mut self, words: &[String], at: &str) -> String {
        match words.get(1) {
            Some(name) => {
                self.sounds.push(Start::plain_one_shot(name, format!("KQSound::play, {at}")));
                self.note(format!("{at}: KQSound::play {name}: plain sound started"));
                "0".into()
            }
            None => {
                self.note(format!("{at}: KQSound::play without a file name; nothing"));
                "1".into()
            }
        }
    }

    fn make_world_item(&mut self, kind: &str, quantity: i64, mut position: [f32; 3], angles: [f32; 3], at: &str, new_inv_item: bool) -> Result<String, String> {
        if position[2] == -1.0 || position[2] == -2.0 {
            let floor = position[2] == -1.0;
            match self.heights.as_ref().and_then(|h| h(position[0], position[1], floor)) {
                Some(z) => position[2] = z,
                None => self.note(format!("{at}: z {} at ({:.0}, {:.0}): no ground height known; kept", position[2], position[0], position[1])),
            }
        }
        let name = self.items.make(kind, quantity, Place::World { position, angles })?.name.clone();
        self.register_event_receiver(&name);
        self.known.insert(name.to_ascii_lowercase());
        self.queue_item_registration(&name, new_inv_item);
        Ok(name)
    }

    fn trap_contact_at(&mut self, i: usize, v: &Visitor, placed: bool, is_connor: bool, path: Option<&[([f32; 3], [f32; 3])]>) -> Option<(String, Vec<String>)> {
        let t = &self.traps[i];
        if t.gone || ((!t.counts(v.collision_type) || placed) && !t.inside.iter().any(|n| n.eq_ignore_ascii_case(v.name))) {
            return None;
        }
        let shrunk_before = self.traps[i].shrunk;
        let c = if placed { self.traps[i].stay_check(v) }
            else if let Some(path) = path { self.traps[i].check_path(v, path) }
            else { self.traps[i].check(v) };
        let args = c.call?;
        let t = &self.traps[i];
        let (name, gone) = (t.settings.name.clone(), t.gone);
        let change = match (shrunk_before, t.shrunk) {
            (true, false) => "; grows to full",
            (false, true) => "; shrinks again",
            _ => "",
        };
        let line = format!(
            "trap {name}: {}{} at ({:.0}, {:.0}, {:.0}): touching {}, box centre inside {}, {} box ({:.0}, {:.0}, {:.0})..({:.0}, {:.0}, {:.0}){change}; inside now: [{}]",
            args.join(" "),
            if placed { " (stay test right after a script's move, rule 5)" } else { "" },
            v.position[0],
            v.position[1],
            v.position[2],
            c.touching,
            c.centre_inside,
            if shrunk_before { "inner (shrunk)" } else { "full" },
            c.min[0],
            c.min[1],
            c.min[2],
            c.max[0],
            c.max[1],
            c.max[2],
            t.inside.join(", ")
        );
        let was = std::mem::replace(&mut self.in_trap, true);
        self.note(line);
        self.spirit_touch(i, &args, is_connor);
        if gone {
            self.note(format!("trap {name}: one-shot, deleted after its On (rule 11)"));
        }
        self.in_trap = was;
        let call = format!("{name} {}", args.join(" "));
        Some((call, args))
    }

    /// One already-active collider touching a newly registered trap. The
    /// caller runs a returned script before it submits the next contact or
    /// the trap's Init. Saved matching names attach without a script call.
    pub fn register_trap_contact(&mut self, index: usize, contact: &crate::trap::RegistrationContact)
        -> Option<(String, Vec<String>)>
    {
        if !contact.active || contact.collision_detail == 1 || index >= self.traps.len()
            || self.is_deleted(&contact.name) || self.is_switched_off(&contact.name)
            || self.pending_item_deletions.iter().any(|name| name.eq_ignore_ascii_case(&contact.name))
            || self.items.get(&contact.name).is_some_and(|item| !item.in_world())
        {
            return None;
        }
        // A prior contact's synchronous script can move or disable the next
        // collider. Keep the registration order and original shape, but ask
        // the live world for its present placement and collision type.
        let mut current = contact.clone();
        if contact.name.eq_ignore_ascii_case(CONNOR) {
            current.collision_type = self.connor_collision().0;
        } else if let Some(collision_type) = self.collision_type_of(&contact.name) {
            current.collision_type = collision_type;
        }
        if let Some(placement) = self.place_of(&contact.name) {
            current.position = placement.position;
            match &mut current.shape {
                crate::trap::RegistrationShape::OrientedBalls(_, rotation)
                | crate::trap::RegistrationShape::Box(rotation) => *rotation = placement.rotation,
                crate::trap::RegistrationShape::Balls(_) => {}
            }
        }
        let (_, args) = self.trap_contact_at(index, &current.visitor(), false,
            contact.name.eq_ignore_ascii_case(CONNOR), None)?;
        let trap = &self.traps[index];
        if trap.settings.spirit.is_some() { return None; }
        let script = trap.settings.script.clone()?;
        let mut call = vec![trap.settings.name.clone()];
        call.extend(args);
        Some((script, call))
    }

    /// Register one resolved animated actor. The caller owns when its
    /// returned Init call runs: bulk startup groups those calls, while an
    /// ordered `loadKQ` executes each before the following script line.
    pub fn register_loaded_door(&mut self, door: ActiveDoor) -> Option<(String, Vec<String>)> {
        let name = door.door.name.clone();
        let init = (!door.gone).then(|| door.script.clone()).flatten()
            .map(|script| (script, vec![name.clone(), "Init".into()]));
        if !door.gone { self.register_event_receiver(&name); }
        self.known.insert(name.to_ascii_lowercase());
        self.doors.push(door);
        init
    }

    pub fn register_loaded_chest(&mut self, chest: ActiveChest) -> Option<(String, Vec<String>)> {
        let name = chest.chest.name.clone();
        let init = (!chest.gone).then(|| chest.script.clone()).flatten()
            .map(|script| (script, vec![name.clone(), "Init".into()]));
        if !chest.gone { self.register_event_receiver(&name); }
        self.known.insert(name.to_ascii_lowercase());
        self.chests.push(chest);
        init
    }

    pub fn register_loaded_object(&mut self, object: ActiveObject) -> Option<(String, Vec<String>)> {
        let name = object.name().to_string();
        let init = (!object.gone).then(|| object.script.clone()).flatten()
            .map(|script| (script, vec![name.clone(), "Init".into()]));
        if !object.gone { self.register_event_receiver(&name); }
        self.known.insert(name.to_ascii_lowercase());
        let player = &object.player;
        self.start_states.insert(name.to_ascii_lowercase(),
            (player.movement_name().to_string(), player.base, Some(object.collision_type)));
        self.objects.push(object);
        init
    }

    /// Register a general animated actor at its `loadKQ` line. Its model
    /// frames are supplied by the viewer; this owns the live movement and
    /// optional click/collision state before the synchronous Init call.
    pub fn register_loaded_anim(&mut self, anim: AnimObject,
        collider: BoxCollider, clickable: Option<Clickable>) -> Option<(String, Vec<String>)>
    {
        let name = anim.player.name.clone();
        let key = name.to_ascii_lowercase();
        let init = (!anim.gone).then(|| anim.script.clone()).flatten()
            .map(|script| (script, vec![name.clone(), "Init".into()]));
        if !anim.gone { self.register_event_receiver(&name); }
        self.known.insert(key.clone());
        self.start_states.insert(key.clone(),
            (anim.player.movement_name().to_string(), anim.player.base, None));
        self.prop_colliders.insert(key, collider);
        if let Some(clickable) = clickable { self.clickables.push(clickable); }
        self.anims.push(anim);
        init
    }

    /// A direct character is visible to speech, movement and Init as soon
    /// as its ordered load finishes. The caller supplies its live placement
    /// and character controller; animation frames stay in the viewer.
    pub fn register_loaded_character(&mut self, mut anim: AnimObject,
        goodbye: Option<Tuple>, welcome_back: Option<Tuple>)
        -> Option<(String, Vec<String>)>
    {
        let name = anim.player.name.clone();
        let init = (!anim.gone).then(|| anim.script.clone()).flatten()
            .map(|script| (script, vec![name.clone(), "Init".into()]));
        if !anim.gone { self.register_event_receiver(&name); }
        self.known.insert(name.to_ascii_lowercase());
        if let Some(character) = anim.character.as_deref_mut() {
            if character.tower.is_some() {
                if let Some(ai) = character.ai.as_mut() { ai.settings.alarm_radius = 0.0; }
            }
            if character.fight.as_ref().is_some_and(|fight| fight.ranged()) {
                if let Some(ai) = character.ai.as_mut() { ai.settings.do_mode = 1; }
            }
            if let Some(fight) = character.fight.as_mut().filter(|fight| fight.combat_scaled) {
                fight.apply_combat_level(self.combat_level);
            }
            if let (Some(root), Some(fight)) = (character.mandragor_root.as_mut(), character.fight.as_ref()) {
                root.baseline_health = fight.stats.0[0];
            }
        }
        self.monsters.push(Monster {
            name, position: anim.player.base.position, script: anim.script.clone(),
            goodbye, welcome_back,
        });
        self.anims.push(anim);
        init
    }

    /// Register an ordinary scripted or clickable prop without running its
    /// Init. Bulk startup keeps grouping those calls; ordered loading runs
    /// the returned call before the enclosing script's next line.
    pub fn register_loaded_clickable(&mut self, clickable: Clickable) -> Option<(String, Vec<String>)> {
        let name = clickable.name.clone();
        let init = (!clickable.gone).then(|| clickable.script.clone()).flatten()
            .map(|script| (script, vec![name.clone(), "Init".into()]));
        if !clickable.gone { self.register_event_receiver(&name); }
        self.known.insert(name.to_ascii_lowercase());
        self.clickables.push(clickable);
        init
    }

    /// Keep even a non-clickable prop's location available to `getLoc` and
    /// later `move`. A zero-type box records a prop with no collision box.
    pub fn register_loaded_prop(&mut self, collider: BoxCollider, clickable: Option<Clickable>)
        -> Option<(String, Vec<String>)>
    {
        let key = collider.name.to_ascii_lowercase();
        self.known.insert(key.clone());
        self.prop_colliders.insert(key, collider);
        clickable.and_then(|actor| self.register_loaded_clickable(actor))
    }

    /// Make an installed portal available to the script and event queue at
    /// its authored load point. Its visual and collision placement is
    /// registered separately as an ordinary object.
    pub fn register_loaded_portal(&mut self, keys: kq8_data::magic_map::PortalKeys) {
        let name = keys.name.clone();
        self.register_event_receiver(&name);
        let key = name.to_ascii_lowercase();
        self.known.insert(key.clone());
        self.portals.insert(key, keys);
    }

    /// Make Connor visible to following startup script lines and trap
    /// registration. The viewer owns his model and animation controller.
    pub fn register_loaded_connor(&mut self, position: [f32; 3], heading: f32) {
        self.connor_at = Some(position);
        self.connor_heading = heading;
        self.known.insert("connor".into());
        self.register_event_receiver("Connor");
    }

    /// Register an interior when its ordered `loadKQ` line runs. The caller
    /// keeps the matching BSP collider in the same order for physical hits.
    pub fn register_loaded_building(&mut self, mut building: ActiveBuilding)
        -> Option<(String, Vec<String>)>
    {
        let name = building.name.clone();
        let key = name.to_ascii_lowercase();
        if let Some(&saved) = self.retained_building_types.get(&key) {
            building.collision_type = saved;
        }
        let init = building.script.as_ref()
            .map(|script| (script.clone(), vec![name.clone(), "Init".into()]));
        self.register_event_receiver(&name);
        self.known.insert(key);
        self.buildings.push(building);
        init
    }

    fn queue_item_registration(&mut self, name: &str, new_inv_item: bool) {
        let token = self.next_item_registration;
        self.next_item_registration += 1;
        self.item_registrations.insert(token, ItemRegistration { name: name.into(), next_trap: 0,
            new_inv_item, restore_trap_log: None, checked_activity: false, drop_after: None });
        self.item_registration_requests.push(token);
    }

    /// The same item test feeds immediate registration and the viewer's frame
    /// test. Item bounds are a fixed unturned sphere (lighting rules 35, 43).
    pub fn item_activity(&self, name: &str) -> Option<(kq8_data::objects::Activity, f32)> {
        use kq8_data::objects::Activity;
        let item = self.items.get(name)?;
        let pose = item.stored_pose();
        let (centre, radius) = self.items.click_box(item)
            .map(|(min, max)| kq8_data::objects::shape_ball(min, max))
            .unwrap_or(([0.; 3], 100.));
        let d = (0..3).map(|i| (pose.position[i] + centre[i] - self.item_reference[i]).powi(2)).sum::<f32>().sqrt() - radius;
        let activity = if !item.in_world() || item.hidden {
            Activity::Off
        } else if self.item_always_near.contains(&item.name.to_ascii_lowercase()) {
            Activity::Near
        } else {
            Activity::of(d, self.item_visible_distance, 0.83)
        };
        Some((activity, d))
    }

    fn resume_item_registration(&mut self, token: u64) -> Option<(String, Vec<String>)> {
        let mut work = self.item_registrations.remove(&token)?;
        if let Some(was) = work.restore_trap_log.take() { self.in_trap = was; }
        loop {
        if !work.checked_activity {
            let key = work.name.to_ascii_lowercase();
            let on = self.item_activity(&work.name).is_some_and(|(a, _)| a == kq8_data::objects::Activity::Near);
            let was = self.item_collider_states.insert(key.clone(), on).unwrap_or(false);
            if on { self.switched_off.remove(&key); } else { self.switched_off.insert(key); }
            if !on || was { work.next_trap = self.traps.len(); }
            work.checked_activity = true;
        }
        while work.next_trap < self.traps.len() {
            let i = work.next_trap;
            work.next_trap += 1;
            // Registration is a contact at the live transform, not a sweep.
            // Earlier callbacks may move/delete this item or disable a trap.
            if self.is_deleted(&work.name) || self.is_switched_off(&work.name) { break; }
            let Some(item) = self.items.get(&work.name).filter(|o| o.in_world()) else { break };
            let Some(placement) = item.placement() else { break };
            let Some((min, max)) = self.items.click_box(item) else { break };
            let balls = crate::collide::BallStack::from_box(min, max);
            let v = Visitor { name: &work.name, collision_type: crate::item::ITEM_TYPE,
                from: placement.position, position: placement.position, min, max,
                shape: crate::trap::VisitorShape::OrientedBalls(&balls, placement.rotation) };
            let Some((_, args)) = self.trap_contact_at(i, &v, false, false, None) else { continue };
            let t = &self.traps[i];
            if t.settings.spirit.is_some() { continue; }
            let Some(script) = t.settings.script.clone() else { continue };
            let mut all = vec![t.settings.name.clone()];
            all.extend(args);
            work.restore_trap_log = Some(std::mem::replace(&mut self.in_trap, true));
            self.item_registrations.insert(token, work);
            return Some((script, all));
        }
        if work.new_inv_item { self.vars_out.push(("NewInvItem".into(), work.name.clone())); }
        let Some(drop) = work.drop_after.take() else { return None };
        // Old last-item registration has returned. Its callbacks observed the
        // preceding NewInvItem; only now does common removal publish this name.
        self.vars_out.push(("NewInvItem".into(), drop.selected.clone()));
        if drop.rock {
            let fresh = self.items.make(&drop.kind, 1, drop.destination.world()).expect("validated item type").name.clone();
            self.register_event_receiver(&fresh);
            self.known.insert(fresh.to_ascii_lowercase());
            self.item_note(format!("{}: dropItem: fresh landing {}; old identity {} retained", drop.at, self.items.describe(&fresh), drop.selected));
            work.name = fresh;
            work.next_trap = 0;
            work.new_inv_item = true;
            work.checked_activity = false;
        } else {
            if let Some(i) = self.items.index(&drop.selected) {
                if matches!(self.items.objects[i].place, Place::Carried(_)) {
                    self.items.objects[i].carried_pose = drop.destination;
                } else if self.items.objects[i].in_world() {
                    self.items.objects[i].place = drop.destination.world();
                    self.placed_props_in_trap.push(drop.selected.to_ascii_lowercase());
                }
            }
            self.item_note(format!("{}: dropItem: same selected identity {} placed without a new contact probe", drop.at, drop.selected));
            return None;
        }
        }
    }

    pub fn door_index(&self, name: &str) -> Option<usize> {
        self.doors.iter().position(|d| d.door.name.eq_ignore_ascii_case(name))
    }

    pub fn has_script(&self, name: &str) -> bool {
        self.sources.contains_key(&name.to_ascii_lowercase())
    }

    fn sync_character_collision(&mut self, index: usize) {
        let actor = &self.anims[index];
        let Some(character) = actor.character.as_deref() else { return; };
        for click in self.clickables.iter_mut().filter(|click| !click.gone && click.name.eq_ignore_ascii_case(&actor.player.name)) {
            click.placement = actor.player.placement();
            click.collision_type = character.collision_type;
        }
    }

    pub fn trap_index(&self, name: &str) -> Option<usize> {
        self.traps.iter().position(|t| t.settings.name.eq_ignore_ascii_case(name))
    }

    /// `KQObject::collision <name> <+-bits>`: adds or removes bits of an
    /// object's collision mask (traps.md rule 16; characters, traps and doors).
    fn collision_mask(&mut self, words: &[String], at: &str) -> String {
        let (Some(name), Some(bits)) = (words.get(1), words.get(2)) else {
            self.note(format!("{at}: usage: KQObject::collision <name> <bits>"));
            return "1".into();
        };
        let Ok(bits) = bits.parse::<i64>() else {
            self.note(format!("{at}: collision {name} {bits}: not a whole number"));
            return "1".into();
        };
        if bits == 0 {
            self.note(format!("{at}: collision {name} 0: refused"));
            return "1".into();
        }
        let change = |m: u32| if bits >= 0 { m | bits as u32 } else { m & !(bits.unsigned_abs() as u32) };
        let character = self.character_index(name);
        let (old, new, inside) = if let Some(i) = character {
            let c = self.anims[i].character.as_deref_mut().unwrap();
            let old = c.collision_mask;
            c.set_collision(c.collision_type, change(old));
            (old, c.collision_mask, Vec::new())
        } else if let Some(i) = self.trap_index(name) {
            let t = &mut self.traps[i];
            let old = t.settings.mask;
            t.settings.mask = change(old);
            (old, t.settings.mask, t.inside.clone())
        } else if let Some(i) = self.door_index(name) {
            let d = &mut self.doors[i];
            let old = d.collision_mask;
            d.collision_mask = change(old);
            (old, d.collision_mask, Vec::new())
        } else {
            let why = if self.known.contains(&name.to_ascii_lowercase()) { "object kind not tracked yet" } else { "unknown object" };
            self.note(format!("{at}: collision {name} {bits}: {why}; not changed"));
            return "1".into();
        };
        if let Some(index) = character { self.sync_character_collision(index); self.update_character_colliders(); }
        let mut line = format!("{at}: collision {name} {bits:+}: mask {old:#x} -> {new:#x}");
        if !inside.is_empty() {
            // traps.md rule 16: nothing sent now; they get Off when they leave.
            line.push_str(&format!("; inside now: {} (stay inside, Off when they leave)", inside.join(", ")));
        }
        self.note(line);
        "0".into()
    }

    /// `KQObject::collisionType <name> <±bits>`.
    fn collision_type(&mut self, words: &[String], at: &str) -> String {
        let (Some(name), Some(bits)) = (words.get(1), words.get(2)) else {
            self.note(format!("{at}: usage: KQObject::collisionType <name> <bits>"));
            return "1".into();
        };
        let Ok(bits) = bits.parse::<i64>() else {
            self.note(format!("{at}: collisionType {name} {bits}: not a whole number"));
            return "1".into();
        };
        if bits == 0 {
            self.note(format!("{at}: collisionType {name} 0: refused"));
            return "1".into();
        }
        let change = |t: u32| if bits > 0 { t | bits as u32 } else { t & !(bits.unsigned_abs() as u32) };
        let character = self.character_index(name);
        let (old, new) = if let Some(i) = character {
            let c = self.anims[i].character.as_deref_mut().unwrap();
            let old = c.collision_type;
            c.set_collision(change(old), c.collision_mask);
            (old, c.collision_type)
        } else if let Some(i) = self.door_index(name) {
            let d = &mut self.doors[i];
            let old = d.collision_type;
            d.collision_type = change(old);
            (old, d.collision_type)
        } else if let Some(i) = self.object_index(name) {
            let o = &mut self.objects[i];
            let old = o.collision_type;
            o.collision_type = change(old);
            (old, o.collision_type)
        } else if let Some(i) = self.chest_index(name) {
            let c = &mut self.chests[i];
            let old = c.collision_type;
            c.collision_type = change(old);
            (old, c.collision_type)
        } else if let Some(c) = self.live_clickable(name).map(|i| &mut self.clickables[i]) {
            let old = c.collision_type;
            c.collision_type = change(old);
            (old, c.collision_type)
        } else if let Some(b) = self.buildings.iter_mut().find(|b| b.name.eq_ignore_ascii_case(name)) {
            let old = b.collision_type;
            b.collision_type = change(old);
            (old, b.collision_type)
        } else {
            let why = if self.known.contains(&name.to_ascii_lowercase()) { "object kind not tracked yet" } else { "unknown object" };
            self.note(format!("{at}: collisionType {name} {bits}: {why}; not changed"));
            return "1".into();
        };
        if let Some(index) = character { self.sync_character_collision(index); self.update_character_colliders(); }
        self.note(format!(
            "{at}: collisionType {name} {bits:+}: {old:#x} -> {new:#x} (clickable {} -> {})",
            old & CLICKABLE != 0,
            new & CLICKABLE != 0
        ));
        // Doors, chests and scripted animated objects hand their type to
        // his collision each update; plain objects and buildings don't yet.
        let followed = self.door_index(name).is_some() || self.object_index(name).is_some() || self.chest_index(name).is_some();
        if character.is_none() && !followed && (old ^ new) & CONNOR_MASK != 0 {
            self.note(format!("{at}: NOTE bits Connor collides with changed on {name}; not applied to his collision (not done)"));
        }
        "0".into()
    }

    /// `KQConner::setRun 0|1`: the run switch (connor-movement.md rule 4;
    /// any number but 0 counts as on: our reading).
    fn set_run(&mut self, words: &[String], at: &str) -> String {
        match words.get(1).filter(|w| looks_like_number(w)) {
            Some(v) => {
                let run = number_value(v) != 0.0;
                self.note(format!("{at}: setRun {v}: Connor's run switch {}", if run { "on" } else { "off" }));
                self.requests.push(Request::SetRun { run, at: at.to_string() });
                "0".into()
            }
            None => {
                self.note(format!("{at}: usage: KQConner::setRun 0|1: '{}'", words.join(" ")));
                "1".into()
            }
        }
    }

    /// `KQConner::setLevel <n>` (every world's `conStart.cs`;
    /// `interface.md` rule 30a, Q149 a): only the level number is set;
    /// nothing is sent to the meters (the next stats change shows it).
    fn set_level(&mut self, words: &[String], at: &str) -> String {
        let level = words.get(1).filter(|w| looks_like_number(w)).map(|v| number_value(v) as i64).filter(|l| *l >= 1);
        match (level, self.connor_stats.as_mut()) {
            (Some(l), Some(c)) => {
                let (was, stats) = (c.level, c.stats.0);
                c.level = l;
                self.note(format!("{at}: setLevel {l}: Connor's level {was} -> {l}; stats unchanged {stats:?}; nothing sent to the meters (interface.md rule 30a)"));
                "0".into()
            }
            (Some(_), None) => {
                self.note(format!("{at}: setLevel: Connor's stats unknown (no Connor.kq); nothing"));
                "1".into()
            }
            (None, _) => {
                self.note(format!("{at}: usage: KQConner::setLevel <level from 1>: '{}'", words.join(" ")));
                "1".into()
            }
        }
    }

    /// `KQCamera::setRange <min> <max>`: refused unless min < max
    /// (camera.md "Distance" rule 2).
    fn set_range(&mut self, words: &[String], at: &str) -> String {
        let (Some(a), Some(b)) = (words.get(1), words.get(2)) else {
            self.note(format!("{at}: usage: KQCamera::setRange <min> <max>: '{}'", words.join(" ")));
            return "1".into();
        };
        if !looks_like_number(a) || !looks_like_number(b) {
            self.note(format!("{at}: setRange {a} {b}: not numbers; refused"));
            return "1".into();
        }
        let (min, max) = (number_value(a) as f32, number_value(b) as f32);
        if min >= max {
            self.note(format!("{at}: setRange {min} {max}: min not below max; refused (camera.md)"));
            return "1".into();
        }
        self.note(format!("{at}: setRange {min} {max}: camera range"));
        self.requests.push(Request::SetRange { min, max, at: at.to_string() });
        "0".into()
    }

    fn set_camera_height2(&mut self, words: &[String], at: &str) -> String {
        let [_, value] = words else {
            self.note(format!("{at}: usage: KQCamera::setHeight2 <height>"));
            return "1".into();
        };
        let height = number_value(value) as f32;
        let height = if height.is_finite() { height } else { 0.0 };
        self.requests.push(Request::CameraHeightAlternate { height, at: at.to_string() });
        "0".into()
    }

    fn set_camera_height(&mut self, words: &[String], at: &str) -> String {
        let [_, value] = words else {
            self.note(format!("{at}: usage: KQCamera::setHeight <choice>"));
            return "1".into();
        };
        let choice = number_value(value) as i64;
        self.requests.push(Request::CameraHeightSelect { alternate: choice != 0, at: at.to_string() });
        "0".into()
    }

    /// `KQMonster::inventory <who> <type> [qty] [x y z [rx ry rz]]`
    /// (items.md rule 9); `give <type> [qty]` is the same for Connor.
    /// Result 0 and `NewInvItem` = the new object's name, or 1 on an error.
    fn make_item(&mut self, words: &[String], at: &str) -> String {
        let m = match crate::item::read_make(words) {
            Ok(m) => m,
            Err(e) => {
                self.note(format!("{at}: {e}; nothing made"));
                return "1".into();
            }
        };
        let made = match m.position.filter(|_| m.in_world()) {
            Some(p) => self.make_world_item(&m.kind, m.quantity, p, m.angles, at, true),
            None => {
                if !self.known.contains(&m.who.to_ascii_lowercase()) {
                    self.note(format!("{at}: ERROR {}: unknown character '{}'; nothing made", words.join(" "), m.who));
                    return "1".into();
                }
                let made = self.items.make(&m.kind, m.quantity, Place::Carried(m.who.clone())).map(|o| {
                    // inventory.md rule 8, Q109 e: placement is established
                    // before Connor's equipment exchange, including omitted zero.
                    o.carried_pose = crate::item::StoredPose { position: m.position.unwrap_or([0.0; 3]), angles: m.angles };
                    o.name.clone()
                });
                if let Ok(name) = &made {
                    self.register_event_receiver(name);
                    self.known.insert(name.to_ascii_lowercase());
                }
                made
            }
        };
        match made {
            Ok(name) => {
                let sound = if m.who.eq_ignore_ascii_case("Connor") && !m.in_world() { format!("; {}", self.pickup_sound(&m.kind)) } else { String::new() };
                let line = format!("{at}: made {}; NewInvItem = {name}{sound}", self.items.describe(&name));
                if !m.in_world() { self.vars_out.push(("NewInvItem".into(), name.clone())); }
                self.item_note(line);
                // M4 4c-3: Connor's inventory rules (inventory.md rule 8).
                if m.who.eq_ignore_ascii_case("Connor") && !m.in_world() {
                    crate::connor_inventory::receive(self, &name, None, &format!("{at}: {}", words[0]));
                }
                "0".into()
            }
            Err(e) => {
                self.item_note(format!("{at}: ERROR {}: {e}; nothing made", words.join(" ")));
                "1".into()
            }
        }
    }

    /// `KQMonster::checkInventory <who> <type> [variable]` (items.md rule
    /// 10): 1 if found, 0 if not or on any error; the variable gets the
    /// found object's name.
    fn check_inventory(&mut self, words: &[String], at: &str) -> String {
        let (Some(who), Some(kind)) = (words.get(1), words.get(2)) else {
            self.note(format!("{at}: usage: KQMonster::checkInventory <who> <type> [variable]"));
            return "0".into();
        };
        // The Gnome armorer passes the numeric IDs returned by getConInventory.
        let item_type = self.items.kind(kind).or_else(|| {
            let id = kind.parse::<i64>().ok()?;
            self.items.types.types.iter().find(|t| t.id == Some(id))
        });
        let Some(item_type) = item_type else {
            self.item_note(format!("{at}: ERROR checkInventory {who} {kind}: no such item type; 0"));
            return "0".into();
        };
        match self.items.find(who, &item_type.name).map(|o| o.name.clone()) {
            Some(name) => {
                let into = words.get(3).map_or(String::new(), |v| format!(" (into {v})"));
                if let Some(var) = words.get(3) {
                    self.vars_out.push((var.clone(), name.clone()));
                }
                self.item_note(format!("{at}: checkInventory {who} {kind}: found {name}{into}: 1"));
                "1".into()
            }
            None => {
                self.item_note(format!("{at}: checkInventory {who} {kind}: none: 0"));
                "0".into()
            }
        }
    }

    /// Place a carried item at the script's position and rotation (items.md
    /// rule 11). The Gnome armorer immediately attaches a script to NewInvItem.
    fn drop_item(&mut self, words: &[String], at: &str) -> String {
        let [_, who, kind, x, y, z, rx, ry, rz] = words else {
            self.item_note(format!("{at}: usage: KQMonster::dropItem <who> <type> x y z rx ry rz"));
            return "1".into();
        };
        let pose = [x, y, z, rx, ry, rz].map(|w| w.parse::<f32>().ok().filter(|v| v.is_finite()));
        let [Some(x), Some(y), Some(z), Some(rx), Some(ry), Some(rz)] = pose else {
            self.item_note(format!("{at}: dropItem {who} {kind}: invalid placement"));
            return "1".into();
        };
        let Some(item) = self.items.find(who, kind).filter(|o| o.carried_by(who) && o.quantity > 0) else {
            self.item_note(format!("{at}: dropItem: {who} carries no {kind}"));
            return "1".into();
        };
        let name = item.name.clone();
        let quantity = item.quantity;
        let stored = item.stored_pose();
        let kind = item.kind.clone();
        let rock = self.items.kind(&kind).is_some_and(|t| t.category == "Rock");
        let idx = self.items.index(&name).expect("found carried item");
        if quantity > 1 {
            self.items.objects[idx].quantity -= 1;
        } else {
            if who.eq_ignore_ascii_case("Connor") {
                let removed = crate::connor_inventory::unapply(self, &name, "dropItem");
                if !removed.is_empty() {
                    self.item_note(removed);
                }
                if self.hand.as_deref() == Some(&name) {
                    self.hand = None;
                }
                if self.weapon_ready.as_deref().is_some_and(|ready| ready.eq_ignore_ascii_case(&self.items.objects[idx].kind)) {
                    self.weapon_ready = None;
                    self.weapon_mode = crate::weapons::WeaponMode::None;
                    self.weapon_swapped = true;
                }
            }
            self.items.objects[idx].place = stored.world();
            self.item_collider_states.insert(name.to_ascii_lowercase(), false);
        }
        // One command-owned continuation completes removal/old registration
        // before the category-specific destination action, including nesting.
        let token = self.next_item_registration;
        self.next_item_registration += 1;
        self.item_registrations.insert(token, ItemRegistration {
            name: name.clone(), next_trap: if quantity > 1 { usize::MAX } else { 0 },
            new_inv_item: false, restore_trap_log: None, checked_activity: quantity > 1,
            drop_after: Some(ItemDrop { selected: name, kind,
                destination: crate::item::StoredPose { position: [x, y, z], angles: [rx, ry, rz] }, rock, at: at.into() }),
        });
        self.item_registration_requests.push(token);
        "0".into()
    }

    /// `getConInventory` (`inventory.md` rules 20–26, Q166): nine
    /// `ConInv::` variables, each the `ID #` of the first carried item
    /// whose category is exactly that place (placeholders count), else 0;
    /// what he carries, not what is drawn. Always 0; the nine lines go to
    /// the log (our console). Our Connor and his list always exist, so the
    /// "can't find Connor" errors (rule 26) never happen here.
    fn get_con_inventory(&mut self, at: &str) -> String {
        const PLACES: [(&str, &str); 9] = [
            ("Long", "LongWeapon"),
            ("Short", "ShortWeapon"),
            ("Armor", "Armor"),
            ("FullArmor", "FullArmor"),
            ("UnderArmor", "UnderArmor"),
            ("Pants", "Pants"),
            ("Gloves", "Gloves"),
            ("Helmet", "Helmet"),
            ("Boots", "FootWear"),
        ];
        for (var, category) in PLACES {
            let id = self
                .items
                .objects
                .iter()
                .filter(|o| o.carried_by("Connor"))
                .filter_map(|o| self.items.kind(&o.kind))
                .find(|t| t.category.eq_ignore_ascii_case(category))
                .map_or(0, |t| t.id.unwrap_or(0));
            let var = format!("ConInv::{var}");
            self.item_note(format!("{at}: getConInventory: {:<20}{id}", format!("{var}:")));
            self.vars_out.push((var, id.to_string()));
        }
        "0".into()
    }

    /// `exist <name>` (`anim-scripts.md` rule 38, Q162): 0 if the name is
    /// a world object now, 1 if not; a name deleted in this same event
    /// still counts. Prints nothing (we log it). Wrong word count: the
    /// usage line and 0.
    fn exist(&mut self, words: &[String], at: &str) -> String {
        let [_, name] = words else {
            self.note(format!("{at}: usage: exist Object; 0 (anim-scripts.md rule 38)"));
            return "0".into();
        };
        let lower = name.to_ascii_lowercase();
        let found = (self.known.contains(&lower) && !self.deleted.contains(&lower)) || self.deleted_this_event.contains(&lower);
        let why = match (found, self.deleted.contains(&lower)) {
            (true, true) => "deleted in this same event: still there",
            (true, false) => "there",
            (false, true) => "deleted",
            (false, false) => "no such object",
        };
        self.note(format!("{at}: exist {name}: {why}: {}", if found { 0 } else { 1 }));
        if found { "0" } else { "1" }.into()
    }

    /// `KQObject::setScript <name> <script | none>` (`anim-scripts.md` rule
    /// 33, Q154): any object with a script slot (items, characters,
    /// clickables, doors, scripted objects, chests, buildings) takes the
    /// new script, which gets `Init` at once, inside the command; `none`
    /// removes it with no call; an unknown name does nothing (the original
    /// writes nothing; we log it).
    fn set_script(&mut self, words: &[String], at: &str) -> String {
        let [_, name, value] = words else {
            self.note(format!("{at}: usage: KQObject::setScript <object> <script>; nothing"));
            return "1".into();
        };
        let script = (!value.eq_ignore_ascii_case("none")).then(|| value.clone());
        let same = |n: &str| n.eq_ignore_ascii_case(name);
        let mut kinds = Vec::new();
        if let Some(tile)=self.swamp_tiles.get_mut(&name.to_ascii_lowercase()) {
            tile.has_script=script.is_some();
            kinds.push("Swamp tile");
        }
        if let Some(i) = self.items.index(name) {
            self.items.objects[i].script = script.clone();
            kinds.push("item");
        }
        for a in self.anims.iter_mut().filter(|a| same(&a.player.name)) {
            a.script = script.clone();
            kinds.push(if a.character.is_some() { "character" } else { "animated object" });
        }
        for c in self.clickables.iter_mut().filter(|c| same(&c.name)) {
            c.script = script.clone();
            kinds.push("clickable");
        }
        for m in self.monsters.iter_mut().filter(|m| same(&m.name)) {
            m.script = script.clone();
            kinds.push("talker");
        }
        for d in self.doors.iter_mut().filter(|d| same(&d.door.name)) {
            d.script = script.clone();
            kinds.push("door");
        }
        for c in self.chests.iter_mut().filter(|c| same(&c.chest.name)) {
            c.script = script.clone();
            kinds.push("chest");
        }
        for o in self.objects.iter_mut().filter(|o| same(o.name())) {
            o.script = script.clone();
            kinds.push("scripted object");
        }
        for b in self.buildings.iter_mut().filter(|b| same(&b.name)) {
            b.script = script.clone();
            kinds.push("building");
        }
        if kinds.is_empty() {
            self.note(format!("{at}: setScript {name}: no object by that name; nothing (rule 33)"));
            return "0".into();
        }
        let init = match &script {
            Some(s) => {
                self.calls_out.push((s.clone(), vec![name.clone(), "Init".into()]));
                "; its Init runs now"
            }
            None => "; no call",
        };
        let line = format!("{at}: setScript {name} ({}): script {script:?}{init} (anim-scripts.md rule 33)", kinds.join(", "));
        if kinds.contains(&"item") {
            self.item_note(line.clone());
        }
        self.note(line);
        "0".into()
    }

    /// `setDontLook`, `setHidden` and `deleteObject` on an item object.
    /// `setHidden` and `deleteObject` on other objects stay stubs (as
    /// before 3e-2); `setDontLook` is not tracked there.
    fn item_change(&mut self, words: &[String], at: &str) -> String {
        let command = words[0].as_str();
        let Some(name) = words.get(1) else {
            self.note(format!("{at}: usage: {command} <object> ..."));
            return "1".into();
        };
        if let (Some(o), "KQObject::setHidden") = (self.object_index(name), command) {
            let hidden = words.get(2).is_some_and(|v| looks_like_number(v) && number_value(v) != 0.0);
            self.objects[o].hidden = hidden;
            self.plain_hidden.insert(name.to_ascii_lowercase(), hidden);
            self.note(format!("{at}: setHidden {name}: object hidden {hidden}"));
            return "0".into();
        }
        if let (Some(c), "KQObject::setHidden") = (self.chest_index(name), command) {
            // A chest (`wizchest.cs` on `Reveal`): not drawn, not clickable.
            let hidden = words.get(2).is_some_and(|v| looks_like_number(v) && number_value(v) != 0.0);
            self.chests[c].hidden = hidden;
            self.note(format!("{at}: setHidden {name}: chest hidden {hidden}"));
            return "0".into();
        }
        let Some(i) = self.items.index(name) else {
            if command == "KQObject::setHidden" {
                // Any other placed object (3k-2, objects.md "Hidden
                // objects"): the draw-distance test makes it not drawn and
                // not touched (its collider leaves the collision world).
                if !self.known.contains(&name.to_ascii_lowercase()) {
                    self.note(format!("{at}: setHidden: unknown object '{name}'; nothing"));
                    return "1".into();
                }
                let hidden = words.get(2).is_some_and(|v| looks_like_number(v) && number_value(v) != 0.0);
                self.plain_hidden.insert(name.to_ascii_lowercase(), hidden);
                self.note(format!("{at}: setHidden {name}: placed object hidden {hidden} (not drawn, not touched, from the next frame)"));
                return "0".into();
            }
            let why = if self.known.contains(&name.to_ascii_lowercase()) { "object kind not tracked yet" } else { "unknown object" };
            self.note(format!("{at}: {}: {why}; not changed", words.join(" ")));
            return "1".into();
        };
        let value = words.get(2).cloned().unwrap_or_default();
        let flag = looks_like_number(&value).then(|| number_value(&value) != 0.0);
        let o = &mut self.items.objects[i];
        let line = match (command, flag) {
            ("KQObject::setDontLook", Some(on)) => {
                o.do_not_point_at = on;
                format!("setDontLook {}: doNotPointAt {on}", o.name)
            }
            ("KQObject::setHidden", Some(on)) => {
                o.hidden = on;
                format!("setHidden {}: hidden {on}", o.name)
            }
            _ => {
                self.note(format!("{at}: usage: '{}'", words.join(" ")));
                return "1".into();
            }
        };
        self.item_note(format!("{at}: {line}"));
        "0".into()
    }

    /// The original setters replace one 16-bit distance group mask.
    fn set_distance_groups(&mut self, words: &[String], at: &str) -> String {
        let command = words[0].as_str();
        if words.len() != 3 {
            self.note(format!("{at}: usage: {command} <object> <flags>"));
            return "0".into();
        }
        let name = words[1].to_ascii_lowercase();
        if !self.known.contains(&name) || self.is_deleted(&name) {
            // The authored scripts use names. Numeric original object IDs
            // have no stable counterpart in this recreation yet (Q217).
            self.note(format!("{at}: {command}: object '{}' not found; nothing", words[1]));
            return "0".into();
        }
        let text = words[2].trim_start();
        let (negative, digits) = match text.as_bytes().first() {
            Some(b'-') => (true, &text[1..]),
            Some(b'+') => (false, &text[1..]),
            _ => (false, text),
        };
        let mut flags = 0u16;
        for digit in digits.bytes().take_while(u8::is_ascii_digit) {
            flags = flags.wrapping_mul(10).wrapping_add(u16::from(digit - b'0'));
        }
        if negative {
            flags = flags.wrapping_neg();
        }
        let slot = usize::from(command == "KQObject::setGroupsActive3DFar");
        self.group_masks.entry(name.clone()).or_insert([None, None])[slot] = Some(flags);
        self.note(format!("{at}: {command} {name}: {} mask replaced with {flags} (objects.md Q217)", if slot == 0 { "near" } else { "far" }));
        "0".into()
    }

    /// The `acceptsInventory` / `acceptAllItems` values an object was
    /// loaded with (doors, scripted objects, clickables, buildings; chests
    /// and items have none).
    fn accept_keys(&self, name: &str) -> Option<(Option<String>, bool)> {
        let same = |n: &str| n.eq_ignore_ascii_case(name);
        if let Some(d) = self.doors.iter().find(|d| same(&d.door.name)) {
            return Some((d.accepts_inventory.clone(), d.accept_all_items));
        }
        if let Some(o) = self.objects.iter().find(|o| same(o.name())) {
            return Some((o.accepts_inventory.clone(), o.accept_all_items));
        }
        if let Some(c) = self.clickables.iter().find(|c| same(&c.name)) {
            return Some((c.accepts_inventory.clone(), c.accept_all_items));
        }
        self.buildings.iter().find(|b| same(&b.name)).map(|b| (b.accepts_inventory.clone(), b.accept_all_items))
    }

    /// Object `name`'s accept list (`clicking.md` rules 13-15), read from
    /// its keys the first time (normally when it enters the world).
    fn accepts_entry(&mut self, name: &str) -> &mut Accepts {
        let key = name.to_ascii_lowercase();
        if !self.accepts.contains_key(&key) {
            let mut a = Accepts::default();
            if let Some((list, all)) = self.accept_keys(name) {
                a.all = all;
                let unknown = list.as_deref().map_or_else(Vec::new, |v| a.read(v, &self.items.types));
                if !unknown.is_empty() {
                    self.note(format!("{name}: acceptsInventory names no item type {unknown:?}; skipped (the original would crash)"));
                }
            }
            self.accepts.insert(key.clone(), a);
        }
        self.accepts.get_mut(&key).expect("just inserted")
    }

    /// A copy of object `name`'s accept list.
    fn accepts_of(&mut self, name: &str) -> Accepts {
        self.accepts_entry(name).clone()
    }

    /// Rock puzzles handle an offered rock in their own ConnorAction
    /// scripts. A rock clicked elsewhere can be thrown directly.
    pub fn accepts_rock(&mut self, name: &str) -> bool {
        self.accepts_of(name).takes("INVITEM_Rock", &self.items.types)
    }

    /// Q202: the special Rock offer uses the held type and strict
    /// feet-to-box reach, independent of weapon attack distance.
    pub fn rock_offer(&mut self, name: &str, feet: [f32; 3], kind: &str) -> Option<([f32; 3], bool)> {
        let file = self.items.kind(kind).filter(|t| t.category == "Rock")?.extra.as_ref()?;
        let range = self.projectiles.get(&file.to_ascii_lowercase())?.max_distance;
        if self.is_switched_off(name) || !self.accepts_of(name).takes(kind, &self.items.types) { return None; }
        let (placement, bounds, suppress) = if let Some(i) = self.door_index(name) {
            let d = &self.doors[i]; (d.door.placement(), d.bounds?, d.do_not_point_at)
        } else if let Some(i) = self.chest_index(name) {
            let c = &self.chests[i]; (c.chest.placement(), c.bounds?, c.do_not_point_at)
        } else if let Some(i) = self.object_index(name) {
            let o = &self.objects[i]; (o.player.placement(), o.bounds?, o.do_not_point_at)
        } else if let Some(c) = self.clickables.iter().find(|c| !c.gone && c.name.eq_ignore_ascii_case(name)) {
            (c.placement.clone(), (c.min, c.max), c.do_not_point_at)
        } else if let Some(i) = self.character_index(name) {
            let a = &self.anims[i]; (a.player.placement(), a.character.as_ref()?.bounds?, false)
        } else if let Some(o) = self.items.get(name) {
            (o.placement()?, self.items.click_box(o)?, o.do_not_point_at)
        } else if let Some(b) = self.buildings.iter().find(|b| b.name.eq_ignore_ascii_case(name)) {
            (b.placement.clone(), b.bounds, b.do_not_point_at)
        } else { return None; };
        let distance = crate::click::distance_to_box(feet, &placement, bounds.0, bounds.1);
        (distance < range).then_some((placement.position, suppress))
    }

    /// `KQObject::setAccepts <object> <value>` (`clicking.md` rule 16):
    /// adds to what the object accepts.
    fn set_accepts(&mut self, words: &[String], at: &str) -> String {
        let [_, name, value @ ..] = words else {
            self.note(format!("{at}: usage: KQObject::setAccepts <object> <value>: '{}'", words.join(" ")));
            return "1".into();
        };
        if value.is_empty() || !self.known.contains(&name.to_ascii_lowercase()) {
            self.note(format!("{at}: ERROR KQObject::setAccepts: unknown object or no value: '{}'", words.join(" ")));
            return "1".into();
        }
        let types = self.items.types.clone();
        let entry = self.accepts_entry(name);
        let unknown = entry.read(&value.join(" "), &types);
        let now = describe_accepts(entry);
        let skipped = if unknown.is_empty() { String::new() } else { format!("; skipped unknown {unknown:?}") };
        self.note(format!("{at}: KQObject::setAccepts {name} {}: now accepts {now}{skipped}", value.join(" ")));
        "0".into()
    }

    /// `getEndLoop <from> <to> <1|0>` (`clicking.md` rule 21): with 1, `<to>`
    /// is told whenever one of `<from>`'s play-once movements ends; 0 stops
    /// it. One listener per object; a new one replaces the old (inferred
    /// by A from the usage text).
    fn get_end_loop(&mut self, words: &[String], at: &str) -> String {
        let [_, from, to, on] = words else {
            self.note(format!("{at}: usage: getEndLoop <from> <to> <1|0>: '{}'", words.join(" ")));
            return "1".into();
        };
        for n in [from, to] {
            if self.queue.receiver(n).is_none() {
                self.note(format!("{at}: ERROR getEndLoop: unknown object '{n}'"));
                return "1".into();
            }
        }
        let key = from.to_ascii_lowercase();
        if number_value(on) != 0.0 {
            self.note(format!("{at}: getEndLoop: {to} hears when {from}'s play-once movements end"));
            self.end_loop_listener_ids.insert(key.clone(), self.queue.receiver(to).unwrap());
            self.end_loop_listeners.insert(key, to.clone());
        } else {
            self.note(format!("{at}: getEndLoop: {from} no longer reports its movements' ends"));
            self.end_loop_listeners.remove(&key);
            self.end_loop_listener_ids.remove(&key);
            self.pending_end_loop_listeners.remove(&key);
        }
        "0".into()
    }

    /// `KQCamera::follow <name>` (`camera.md` rule 1): Connor, or `none`
    /// (the camera stays where it is). Following another object is not
    /// done (logged; no Daventry script does it while playing).
    fn camera_follow(&mut self, words: &[String], at: &str) -> String {
        let Some(who) = words.get(1) else {
            self.note(format!("{at}: usage: KQCamera::follow <object|none>"));
            return "1".into();
        };
        let connor = if who.eq_ignore_ascii_case("Connor") {
            true
        } else if who.eq_ignore_ascii_case("none") {
            false
        } else {
            self.note(format!("{at}: KQCamera::follow {who}: following another object is not done; nothing"));
            return "1".into();
        };
        self.note(format!("{at}: KQCamera::follow {who}: {}", if connor { "the camera follows Connor" } else { "the camera stays where it is (camera.md rule 1)" }));
        self.requests.push(Request::CameraFollow { connor, at: at.to_string() });
        "0".into()
    }

    /// Five-argument camera shake, with the original atof-style conversion.
    fn camera_shake(&mut self, words: &[String], at: &str) -> String {
        let [_, seconds, x_max, x_rate, z_max, z_rate] = words else {
            self.note(format!("{at}: usage: KQCamera::shake seconds xMax xPeriod zMax zPeriod"));
            return "1".into();
        };
        let value = |word: &str| number_value(word) as f32;
        let parameters = crate::camera_shake::Parameters { seconds:value(seconds),
            maximum:[value(x_max),value(z_max)],rate:[value(x_rate),value(z_rate)] };
        if !parameters.valid() {
            self.note(format!("{at}: KQCamera::shake: invalid/nonfinite parameters; refused"));
            return "1".into();
        }
        self.requests.push(Request::CameraShake { parameters, at:at.to_string() });
        self.note(format!("{at}: KQCamera::shake: {} s, angular maxima {:?}, phase rates {:?}; replaces the effect at camera sync",parameters.seconds,parameters.maximum,parameters.rate));
        "0".into()
    }

    /// Connor's normal F2 action. The animation and script input gates
    /// refuse audibly before the silent perspective lock is consulted.
    pub fn first_person_key(&mut self, animation_locked: bool) -> bool {
        if self.connor_hands_off || animation_locked {
            self.sounds.push(Start::plain_one_shot("no.aud", "CameraFirstPerson: hands off".into()));
            return false;
        }
        if self.first_person_locked || self.rope_first_person_lock || self.connor_portal.is_some()
            || self.conversation.as_ref().is_some_and(|c| c.stage != crate::conversation::Stage::Asked)
            || self.connor_at.is_none() {
            return false;
        }
        self.first_person = !self.first_person;
        true
    }

    pub fn view_flags(&self) -> crate::camera_first_person::ModeFlags {
        crate::camera_first_person::ModeFlags {
            active: self.first_person, script_locked: self.first_person_locked,
            resume_after_script: self.was_first_person,
            scripted_first_person_pair: self.scripted_first_person_pair,
            rope_locked: self.rope_first_person_lock, resume_after_rope: self.resume_after_rope,
        }
    }

    pub fn restore_view_flags(&mut self, flags: crate::camera_first_person::ModeFlags) {
        self.first_person = flags.active;
        self.first_person_locked = flags.script_locked;
        self.was_first_person = flags.resume_after_script;
        self.scripted_first_person_pair = flags.scripted_first_person_pair;
        self.rope_first_person_lock = flags.rope_locked;
        self.resume_after_rope = flags.resume_after_rope;
    }

    fn remember_script_view(&mut self, active: bool) {
        self.was_first_person = active;
        if !self.camera_world.is_empty() {
            self.vars_out.push((format!("{}::SetThirdPerson::WasFirstPerson", self.camera_world), u8::from(active).to_string()));
        }
    }

    /// Paired calls in cutscenes restore first person only when it was active.
    fn set_third_person(&mut self, words: &[String], at: &str) -> String {
        if self.first_person {
            self.first_person = false;
            self.first_person_locked = true;
            self.remember_script_view(true);
            self.note(format!("{at}: setThirdPerson: switched to third person, first-person key is now locked"));
            return "0".into();
        }
        if self.was_first_person {
            self.remember_script_view(false);
            self.first_person_locked = false;
            self.first_person = self.connor_at.is_some();
            self.note(format!("{at}: setThirdPerson: WasFirstPerson 1: key unlocked, first person {}", self.first_person));
            return "0".into();
        }
        self.first_person_locked = !self.first_person_locked;
        if words.get(1).is_some_and(|w| w == "1") {
            self.remember_script_view(false);
        }
        self.note(format!(
            "{at}: setThirdPerson: third person, WasFirstPerson 0: the first-person key is now {}",
            if self.first_person_locked { "locked" } else { "allowed" }
        ));
        "0".into()
    }

    fn set_first_person(&mut self, words: &[String], at: &str) -> String {
        if words.len() != 1 {
            self.note(format!("{at}: usage: setFirstPerson"));
            return "1".into();
        }
        if self.connor_at.is_none() {
            self.note(format!("{at}: setFirstPerson: Connor unavailable"));
            return "1".into();
        }
        if !self.first_person {
            self.first_person = true;
            self.first_person_locked = true;
            self.scripted_first_person_pair = true;
        } else if self.scripted_first_person_pair {
            self.first_person = false;
            self.first_person_locked = false;
            self.scripted_first_person_pair = false;
        } else {
            self.first_person_locked = !self.first_person_locked;
        }
        self.note(format!("{at}: setFirstPerson: first person {}, F2 locked {}, pair {}",
            self.first_person, self.first_person_locked, self.scripted_first_person_pair));
        "0".into()
    }

    /// The camera's spot list, flights and cuts (`camera.md` "Camera
    /// flights and cuts" rules 1, 3, 4): requests for the viewer's camera.
    /// `addCamLoc x y z [newlist]`; `flyToCamLoc x y z [seconds [endRoll]]`
    /// (`endRoll` only read with exactly those five numbers);
    /// `cutToCamLoc x y z [roll]`.
    fn cam_loc(&mut self, words: &[String], at: &str) -> String {
        let n = words.len() - 1;
        // camera.md rule 4b (Q180, I-7): at least 3 numbers (`addCamLoc`
        // exactly 3 or 4); every word read as C's `atof` (`-.6`, `5.`; no
        // number at its start = 0, no message).
        let add = words[0] == "KQCamera::addCamLoc";
        if n < 3 || (add && n > 4) {
            self.note(format!("{at}: usage: {} x y z …: '{}'", words[0], words.join(" ")));
            return "1".into();
        }
        let v = |i: usize| words.get(i).map(|w| c_atof(w) as f32);
        let p = [v(1).unwrap_or(0.0), v(2).unwrap_or(0.0), v(3).unwrap_or(0.0)];
        let at_s = at.to_string();
        let (line, request) = match words[0].as_str() {
            "KQCamera::addCamLoc" => {
                // `newlist` as a whole number (C `atoi`: `1.9` is 1).
                let newlist = words.get(4).is_some_and(|w| c_atof(w).trunc() != 0.0);
                (format!("spot ({:.0}, {:.0}, {:.0}){}", p[0], p[1], p[2], if newlist { ", a new list" } else { " added to the list" }), Request::CamSpot { spot: p, newlist, at: at_s })
            }
            "KQCamera::flyToCamLoc" => {
                // Rule 4b: seconds below 0 count as 0; the end roll only
                // with exactly 5 numbers.
                let seconds = v(4).map(|s| s.max(0.0));
                let end_roll = if n == 5 { v(5) } else { None };
                (
                    format!("fly to the nearest spot, aiming at ({:.0}, {:.0}, {:.0}), {}, end roll {:.3}", p[0], p[1], p[2], seconds.map_or("no seconds (5,000 per second)".into(), |s| format!("{s} s")), end_roll.unwrap_or(0.0)),
                    Request::CamFly { aim: p, seconds, end_roll, at: at_s },
                )
            }
            _ => {
                // Rule 4b: the roll only with exactly 4 numbers.
                let roll = if n == 4 { v(4).unwrap_or(0.0) } else { 0.0 };
                (format!("cut to the nearest spot, aiming at ({:.0}, {:.0}, {:.0}), roll {roll:.3}", p[0], p[1], p[2]), Request::CamCut { aim: p, roll, at: at_s })
            }
        };
        self.note(format!("{at}: {}: {line}", words[0]));
        self.requests.push(request);
        "0".into()
    }

    /// `KQConner::JumpDir` (`anim-scripts.md` rule 29): 1 in the Jump
    /// state with `backJump`, 0 with `jump` or `runJump`; outside a jump 0
    /// and the usage text on the console.
    fn jump_dir(&mut self, at: &str) -> String {
        match self.connor_jump {
            Some(jump) => {
                let back = jump.eq_ignore_ascii_case("backJump");
                self.note(format!("{at}: KQConner::JumpDir: {} (Connor is in the Jump state with {jump})", u8::from(back)));
                u8::from(back).to_string()
            }
            None => {
                self.note(format!("{at}: KQConner::JumpDir: 0; console: \"returns 0 if forward, 1 if backward\" (Connor is not in the Jump state)"));
                "0".into()
            }
        }
    }

    /// `KQConner::endJump` (`anim-scripts.md` rule 28): in the Jump state a
    /// request that finishes the jump (gravity on, steps 325, cut short;
    /// no state change), result 1; otherwise the usage text on the console
    /// and 0.
    fn end_jump(&mut self, at: &str) -> String {
        match self.connor_jump {
            Some(jump) => {
                self.note(format!("{at}: KQConner::endJump: Connor's {jump} is finished (gravity on, steps 325, cut short; he stays in the Jump state)"));
                self.requests.push(Request::EndJump { at: at.to_string() });
                "1".into()
            }
            None => {
                self.note(format!("{at}: KQConner::endJump: 0; console: \"use when Connor is in the jump state to get him out of it\" (he is not in it)"));
                "0".into()
            }
        }
    }

    /// `KQConner::walkTo x y [<who> <c> <d>]`, `KQConner::runTo …` and
    /// `pointAndCue x y z [<who> <c> <d>]` (`anim-scripts.md` rules
    /// 24–25): a request for Connor. Without `<who>` no cue is sent
    /// (`walkTo x y`, 6 lines in the data); a missing `<c>` or `<d>` is 0.
    fn connor_auto(&mut self, words: &[String], at: &str) -> String {
        use crate::connor_auto::{AutoKind, AutoMove, Cue};
        let point = words[0] == "pointAndCue";
        let numbers = if point { 3 } else { 2 };
        let ok = words.len() > numbers && words[1..=numbers].iter().all(|w| looks_like_number(w));
        if !ok {
            self.note(format!("{at}: usage: {} x y{} [<who> <cue> <data>]: '{}'", words[0], if point { " z" } else { "" }, words.join(" ")));
            return "1".into();
        }
        let target = [number_value(&words[1]) as f32, number_value(&words[2]) as f32];
        let kind = if point { AutoKind::Point } else { AutoKind::Walk { run: words[0] == "KQConner::runTo" } };
        let rest = &words[numbers + 1..];
        // `walkTo` / `runTo` with an object but not both cue numbers (4 or
        // 5 words): a console line, the walk, no cue (rule 24, Q94 d).
        if !point && (1..3).contains(&rest.len()) {
            self.note(format!("{at}: {}: console: \"must have objName...\" (an object without both cue numbers): the walk happens, no cue", words[0]));
        }
        let cue = rest.first().filter(|_| point || rest.len() >= 3).map(|who| Cue {
            who: who.clone(),
            c: rest.get(1).cloned().unwrap_or_else(|| "0".into()),
            d: rest.get(2).cloned().unwrap_or_else(|| "0".into()),
        });
        let then = cue.as_ref().map_or("no cue (no object named)".to_string(), |c| format!("then KQCueEvent {} {} to {}", c.c, c.d, c.who));
        self.note(format!("{at}: {}: Connor {} ({:.0}, {:.0}), {then}", words[0], if point { "turns to face" } else { "turns, then goes straight ahead to" }, target[0], target[1]));
        self.requests.push(Request::ConnorAuto { auto: AutoMove::new(kind, target, cue), at: at.to_string() });
        "0".into()
    }

    /// `loadKQ <file>` while playing (`objects.md` "Where a world's objects
    /// come from" rule 6, Q90): a file prepared at the start comes into the
    /// world as at the start (a sound starts at once) and its script gets
    /// `Init` at once, during this line. A name still used by a live
    /// object, or deleted during this same event (`clicking.md` rule 22):
    /// the original stops with a fatal error; we log an error and refuse
    /// the load. With a name or a position on the line, or a file not
    /// prepared: not done (logged).
    pub(crate) fn load_kq(&mut self, words: &[String], at: &str) -> String {
        let Some(file) = words.get(1) else {
            self.note(format!("{at}: usage: loadKQ <file> [name [x y z [rx ry rz]]]"));
            return "1".into();
        };
        let key = file.rsplit(['/', '\\']).next().unwrap_or(file).to_ascii_lowercase();
        // M5 5d-2: a name or a place on the line, or no prepared copy: a
        // new copy of its template.
        if words.len() > 2 || !self.dormant.contains_key(&key) {
            if let Some(t) = self.templates.get(&key).cloned() {
                return self.load_copy(&key, t, words, at);
            }
        }
        // M6 6e-6c: a portal file (the teleporters' `GAME/Kq/*tele.kq`).
        if let Some(keys) = self.portal_files.get(&key).cloned() {
            return self.load_portal(&key, keys, words, at);
        }
        if words.len() > 2 {
            self.note(format!("{at}: loadKQ {}: a name or position while playing, and no template of {file}: not done", words[1..].join(" ")));
            return "0".into();
        }
        let Some((name, script)) = self.dormant.get(&key).cloned() else {
            self.note(format!("{at}: loadKQ {file}: no copy prepared at the start (already loaded, or not found): not done"));
            return "0".into();
        };
        let lower = name.to_ascii_lowercase();
        let live = self.known.contains(&lower) && !self.deleted.contains(&lower);
        if live || self.deleted_this_event.contains(&lower) {
            let why = if live { "a live object already has that name" } else { "its name was deleted in this same event and is not free yet" };
            self.note(format!("{at}: ERROR loadKQ {file}: {why} ({name}): the original stops with a fatal error; load refused"));
            return "1".into();
        }
        self.initialize_loaded_object_stats(&name, &key);
        self.dormant.remove(&key);
        self.came_in.push((key.clone(), name.clone()));
        self.loading.insert(lower.clone());
        self.persistent_stat_objects.insert(lower.clone());
        self.register_event_receiver(&name);
        self.known.insert(lower);
        // A trap: its box is in place from now on (it was off since the start).
        let trap = match self.trap_index(&name) {
            Some(i) => {
                self.traps[i].gone = false;
                "; its trap box is in place now (traps.md rules 1, 2)"
            }
            None => "",
        };
        self.note(format!("{at}: loadKQ {file}: {name} comes into the world (as at the start){}{trap}", if script.is_some() { "; its script gets Init now" } else { "; no script" }));
        // A character brought in by a script can speak, as the ones placed
        // at the start (`talking.md` rule 6; found 2026-10-22: Castle
        // Daventry's `mirror.cs` loads `lucreto.kq`, then has him speak).
        if let Some(k) = self.dormant_monsters.iter().position(|m| m.name.eq_ignore_ascii_case(&name)) {
            let m = self.dormant_monsters.remove(k);
            self.note(format!("{at}: loadKQ {file}: {} is a character: it can speak now (talking.md rule 6)", m.name));
            self.monsters.push(m);
        }
        // Its click box, made at the start and off until now (as a
        // character placed at the start: doors.md rule 10, clicking.md).
        if let Some(c) = self.clickables.iter_mut().find(|c| c.gone && c.name.eq_ignore_ascii_case(&name)) {
            c.gone = false;
            self.note(format!("{at}: loadKQ {file}: {name} can be clicked now (its box from the start)"));
        }
        self.requests.push(Request::Load { file: key, name: name.clone(), at: at.to_string() });
        if let Some(script) = script {
            self.calls_out.push((script, vec![name.clone(), "Init".into()]));
        }
        "0".into()
    }

    /// `loadKQ <portal file> [name ...]` while playing (M6 6e-6c,
    /// `magic-map.md` rule 39: the teleport scripts load the shown world's
    /// `TeleportPortalKQ` at their pad, then start the Portal state with
    /// `$ObjectName`): the portal is known by its new name (`@`: the next
    /// `NoName<n>`); `$ObjectName` is set. It is not drawn (its model is a
    /// marker, `clicker.kqs`) and has no collider (`colliderType=0`).
    fn load_portal(&mut self, key: &str, mut keys: kq8_data::magic_map::PortalKeys, words: &[String], at: &str) -> String {
        let name = match words.get(2).map(String::as_str) {
            None | Some("same") => keys.name.clone(),
            Some("@") => self.items.next_name(),
            Some(n) => n.to_string(),
        };
        let lower = name.to_ascii_lowercase();
        if self.known.contains(&lower) && !self.deleted.contains(&lower) {
            self.note(format!("{at}: ERROR loadKQ {key}: a live object already has that name ({name}): load refused"));
            return "1".into();
        }
        self.deleted.remove(&lower);
        self.register_event_receiver(&name);
        self.known.insert(lower.clone());
        keys.name = name.clone();
        self.note(format!("{at}: loadKQ {key}: the portal {name} to {:?} (magic-map.md rule 39); $ObjectName = {name}", keys.world));
        self.portals.insert(lower, keys);
        self.vars_out.push(("ObjectName".into(), name));
        "0".into()
    }

    /// The portal files a script may load while playing, by lower-case
    /// file name (M6 6e-6c), from the viewer at the start.
    pub fn set_portal_files(&mut self, files: impl IntoIterator<Item = (String, kq8_data::magic_map::PortalKeys)>) {
        self.portal_files.extend(files.into_iter().map(|(f, k)| (f.to_ascii_lowercase(), k)));
    }

    /// The template files (M5 5d-2), from the viewer at the start.
    pub fn set_templates(&mut self, t: impl IntoIterator<Item = (String, Template)>) {
        self.templates.extend(t.into_iter().map(|(f, t)| (f.to_ascii_lowercase(), t)));
    }

    fn initialize_loaded_object_stats(&mut self, name: &str, file: &str) {
        let key = name.to_ascii_lowercase();
        let stats = self.object_stat_defaults.get(file).copied().unwrap_or_default();
        self.stats.insert(key.clone(), stats);
        self.object_hit_kinds.remove(&key);
        self.note(format!("loadKQ {file}: fresh stats for {name}: {:?}; no previous hit kind", stats.0));
    }

    pub fn set_monster_templates(&mut self, t: impl IntoIterator<Item = (String, MonsterTemplate)>) {
        self.monster_templates.extend(t.into_iter().map(|(name, t)| (name.to_ascii_lowercase(), t)));
    }

    pub fn saved_spawned_monsters(&self) -> Vec<SavedMonster> {
        self.saved_spawned_monsters_with_dying(false)
    }

    pub fn saved_spawned_monsters_for_disk_save(&self) -> Vec<SavedMonster> {
        self.saved_spawned_monsters_with_dying(true)
    }

    fn saved_spawned_monsters_with_dying(&self, include_dying: bool) -> Vec<SavedMonster> {
        self.spawned_monsters.iter().filter_map(|(name, command)| {
            let index = self.character_index(name)?;
            let actor = &self.anims[index];
            let character = actor.character.as_deref()?;
            if self.deleted.contains(name) || (!include_dying && character.removed_on_departure()) { return None; }
            Some(SavedMonster {
                command: command.clone(), animation: crate::kept_interactions::Playback::take(&actor.player),
                character: crate::character::checkpoint::SpawnedCharacter::take(character, self.now()),
                script: actor.script.clone(), translucency: actor.translucency,
                hidden: self.plain_hidden.get(name).copied(), state_seen: self.state_seen.get(name).copied(),
            })
        }).collect()
    }

    pub fn saved_placed_characters(&self) -> Vec<SavedPlacedCharacter> {
        self.saved_placed_characters_with_dying(false)
    }

    pub fn saved_placed_characters_for_disk_save(&self) -> Vec<SavedPlacedCharacter> {
        self.saved_placed_characters_with_dying(true)
    }

    fn saved_placed_characters_with_dying(&self, include_dying: bool) -> Vec<SavedPlacedCharacter> {
        self.anims.iter().filter_map(|actor| {
            let name = actor.player.name.to_ascii_lowercase();
            let character = actor.character.as_deref()?;
            if actor.gone || self.deleted.contains(&name) || self.spawned_monsters.contains_key(&name)
                || (!include_dying && character.removed_on_departure()) { return None; }
            Some(SavedPlacedCharacter {
                name: actor.player.name.clone(), animation: crate::kept_interactions::Playback::take(&actor.player),
                character: crate::character::checkpoint::SpawnedCharacter::take(character, self.now()),
                script: actor.script.clone(), translucency: actor.translucency,
                hidden: self.plain_hidden.get(&name).copied(), state_seen: self.state_seen.get(&name).copied(),
            })
        }).collect()
    }

    pub fn restore_placed_characters(&mut self, saved: &[SavedPlacedCharacter]) {
        let now = self.now();
        let updates = self.updates;
        for entry in saved {
            if !entry.valid() { continue; }
            let name = entry.name.to_ascii_lowercase();
            let Some(index) = self.character_index(&name) else { continue; };
            let actor = &mut self.anims[index];
            let dragon_default_no_gravity = actor.character.as_ref()
                .is_some_and(|c| c.dragon_head.is_some() && !c.gravity);
            entry.animation.restore(&mut actor.player);
            actor.script.clone_from(&entry.script);
            actor.translucency = entry.translucency;
            let mut repaired_head = None;
            if let Some(character) = actor.character.as_deref_mut() {
                entry.character.restore(character, now, updates);
                // Saves made before Q226 let the stationary heads fall through
                // Ice Cave. Repair only that recognizable old Rust state.
                if dragon_default_no_gravity && character.gravity
                    && character.dragon_head.as_ref().is_some_and(|h| h.phase == crate::character::DragonHeadPhase::Alive)
                {
                    if let Some(home) = character.ai.as_ref().map(|ai| ai.home) {
                        let saved = actor.player.base.position;
                        if (saved[0] - home[0]).abs() < 1.0 && (saved[1] - home[1]).abs() < 1.0 {
                            let position = if home[2] - saved[2] > 1000.0 { home } else { saved };
                            actor.player.base.position = position;
                            character.gravity = false;
                            if let Some(mover) = character.mover.as_deref_mut() {
                                mover.position = position;
                                mover.use_gravity = false;
                                mover.on_ground = false;
                                mover.fall_timer = 0.0;
                            }
                            repaired_head = Some((saved[2], position[2]));
                        }
                    }
                }
            }
            if let Some(hidden) = entry.hidden { self.plain_hidden.insert(name.clone(), hidden); }
            if let Some(state) = entry.state_seen { self.state_seen.insert(name, state); }
            self.sync_character_collision(index);
            if let Some((old_z, new_z)) = repaired_head {
                self.note(format!("save restore: repaired pre-Q226 DragonHead {} z {old_z:.0} -> {new_z:.0}; gravity off", entry.name));
            }
        }
        self.update_character_colliders();
    }

    /// Keep the saved order, which matters when `MaxMonsters` is full.
    /// Ignore names whose actor did not rebuild from the installed world.
    pub fn restore_active_list(&mut self, saved: &[String]) {
        self.active_list = saved.iter().filter_map(|name| {
            let index = self.character_index(name)?;
            self.anims[index].character.as_deref()?.ai.as_ref()?.active.then(|| name.to_ascii_lowercase())
        }).collect();
    }

    /// Rebuild actors after the installed world's types are prepared. Their
    /// Init already ran before the save, so no script call is replayed.
    pub fn restore_spawned_monsters(&mut self, saved: &[SavedMonster]) {
        for entry in saved {
            if !entry.valid() { continue; }
            let mut words = vec!["KQMonster::add".to_string()];
            words.extend(entry.command.iter().cloned());
            if self.add_monster(&words, "kept world") != "0" { continue; }
            let name = &entry.command[0];
            self.calls_out.retain(|(_, call)| !(call.len() >= 2 && call[0].eq_ignore_ascii_case(name) && call[1] == "Init"));
            self.vars_out.retain(|(key, value)| !(key == "ObjectName" && value.eq_ignore_ascii_case(name)));
            let now = self.now();
            let updates = self.updates;
            if let Some(index) = self.character_index(name) {
                let actor = &mut self.anims[index];
                entry.animation.restore(&mut actor.player);
                actor.script.clone_from(&entry.script);
                actor.translucency = entry.translucency;
                if let Some(character) = actor.character.as_deref_mut() {
                    entry.character.restore(character, now, updates);
                    if character.ai.as_ref().is_some_and(|ai| ai.active)
                        && !self.active_list.iter().any(|n| n.eq_ignore_ascii_case(name)) {
                        self.active_list.push(name.to_ascii_lowercase());
                    }
                }
                if let Some(Request::Spawn { placement, .. }) = self.requests.iter_mut().rev().find(|r| matches!(r, Request::Spawn { name: n, .. } if n.eq_ignore_ascii_case(name))) {
                    *placement = actor.player.base;
                }
                if let Some(hidden) = entry.hidden { self.plain_hidden.insert(name.to_ascii_lowercase(), hidden); }
                if let Some(state) = entry.state_seen { self.state_seen.insert(name.to_ascii_lowercase(), state); }
                self.sync_character_collision(index);
            }
        }
        self.update_character_colliders();
    }

    /// `KQMonster::add`: the same 20-field line as monsters.kq, or the
    /// documented name/type form. The prepared actor supplies its model and
    /// collision shape; this command creates fresh AI and fight state.
    fn add_monster(&mut self, words: &[String], at: &str) -> String {
        let line = match kq8_data::characters::MonsterLine::from_command(&words[1..]) {
            Ok(line) => line,
            Err(e) => { self.note(format!("{at}: {e}; nothing made")); return "1".into(); }
        };
        let Some(template) = self.monster_templates.get(&line.type_name.to_ascii_lowercase()).cloned() else {
            self.note(format!("{at}: KQMonster::add - Monster type undefined ('{}'); nothing made", line.type_name));
            return "1".into();
        };
        let lower = line.name.to_ascii_lowercase();
        if (self.known.contains(&lower) && !self.deleted.contains(&lower)) || self.deleted_this_event.contains(&lower) {
            self.note(format!("{at}: KQMonster::add {}: name still in use; nothing made", line.name));
            return "1".into();
        }
        let mut position = line.position;
        if position[2] == -1.0 {
            if let Some(z) = self.heights.as_ref().and_then(|h| h(position[0], position[1], true)) { position[2] = z; }
        }
        let placement = Placement { rotation: kq8_data::objects::rotation([0.0, 0.0, line.heading]), position };
        let mut actor = template.actor;
        actor.player.name = line.name.clone();
        actor.player.base = placement;
        actor.gone = false;
        let Some(character) = actor.character.as_deref_mut() else {
            self.note(format!("{at}: KQMonster::add {}: type has no character model; nothing made", line.type_name));
            return "1".into();
        };
        character.reseed_for(&line.name);
        character.birth_delay = line.birth_delay.or(template.kind.birth_delay);
        character.ai = Some(crate::character_ai::Ai::new(
            kq8_data::characters::AiSettings::from_line(&template.keys, &line, &template.kind),
            position,
            character.bounds.map_or(1000.0, |(_, max)| max[2]),
            actor.player.available().iter().any(|m| m.name.eq_ignore_ascii_case("hide")),
        ));
        if let Some(ai) = character.ai.as_mut() {
            ai.has_birth = actor.player.available().iter().any(|m| m.name.eq_ignore_ascii_case("Birth"));
        }
        if let Some(old) = character.mover.as_ref() {
            if let Some((min, max)) = character.bounds {
                let keep = if old.keep_on_surface { 1 } else if old.keep_on_ground { -1 } else { 0 };
                character.mover = Some(Box::new(crate::connor_mover::Mover::character(position, character.gravity, min, max,
                    (character.collision_type, character.collision_mask), (old.step_up, old.step_down), keep)));
            }
        }
        let mut fight = crate::fight::Fight::new(kq8_data::characters::FightSettings::from_line(&template.keys, &line, &template.kind, &self.items.types));
        fight.combat_scaled = template.combat_scaled;
        // fighting.md rule 3, Q218: world entry scales when the apply
        // switch is on; KQMonster::add then scales the current integer
        // stats again even if that switch was off.
        let entry_scale = fight.combat_scaled.then(|| fight.apply_combat_level(self.combat_level));
        let command_scale = fight.apply_combat_level(self.combat_level);
        character.fight = Some(fight);
        if let Some((from, to)) = line.skin.clone() {
            self.bmp_swaps.insert(lower.clone(), (from, to));
        }
        self.deleted.remove(&lower);
        self.register_event_receiver(&line.name);
        self.known.insert(lower);
        self.monsters.retain(|m| !m.name.eq_ignore_ascii_case(&line.name));
        self.monsters.push(Monster { name: line.name.clone(), position, script: actor.script.clone(),
            goodbye: template.keys.goodbye, welcome_back: template.keys.welcome_back });
        self.anims.push(actor);
        self.spawned_monsters.insert(line.name.to_ascii_lowercase(), words[1..].to_vec());
        self.requests.push(Request::Spawn { file: template.kind.file.to_ascii_lowercase(), name: line.name.clone(), placement, at: at.to_string() });
        if let Some(script) = self.anims.last().and_then(|a| a.script.clone()) {
            self.calls_out.push((script, vec![line.name.clone(), "Init".into()]));
        }
        self.vars_out.push(("ObjectName".into(), line.name.clone()));
        self.note(format!("{at}: KQMonster::add {} type {} at {:?}: live character, AI and fight created", line.name, template.kind.name, position));
        self.fight_note(&line.name, format!("KQMonster::add combat scaling: entry {}; command {command_scale}", entry_scale.as_deref().unwrap_or("applyCombatLevel off")));
        "0".into()
    }

    /// `loadObject <name> <file> [x y z [rx ry rz]]` (`anim-scripts.md`
    /// rule 34, Q157): `.kqs` / `.dts` make a plain object with no
    /// animation, script or sound, not solid and not clickable: drawn as
    /// the corpses are (`fighting.md` rule 32, made the same way). Missing
    /// numbers are 0; `@` gives `NoName<n>`; no duplicate check; z −1 / −2:
    /// the ground height (inferred by A).
    fn load_object(&mut self, words: &[String], at: &str) -> String {
        let [_, name, file, rest @ ..] = words else {
            self.note(format!("{at}: usage: loadObject <name> <file> [x y z [rx ry rz]]; nothing"));
            return "1".into();
        };
        let ext = file.rsplit_once('.').map_or(String::new(), |(_, e)| e.to_ascii_lowercase());
        if ext != "kqs" && ext != "dts" {
            let what = if ext == "dig" { "a building (not done)" } else { "unknown object" };
            self.note(format!("{at}: loadObject {name} {file}: {what} '{ext}'; nothing made"));
            return "1".into();
        }
        let name = if name.starts_with('@') { self.items.next_name() } else { name.clone() };
        let n: Vec<f32> = (0..6).map(|k| rest.get(k).filter(|w| looks_like_number(w)).map_or(0.0, |w| number_value(w) as f32)).collect();
        let mut position = [n[0], n[1], n[2]];
        if position[2] == -1.0 || position[2] == -2.0 {
            match self.heights.as_ref().and_then(|h| h(position[0], position[1], position[2] == -1.0)) {
                Some(g) => position[2] = g,
                None => self.note(format!("{at}: loadObject {name}: z {} at ({:.0}, {:.0}): no ground height known; kept", position[2], position[0], position[1])),
            }
        }
        let rotation = kq8_data::objects::rotation([n[3], n[4], n[5]]);
        self.corpses.push(crate::fight::Corpse { name: name.clone(), shape: file.clone(), position, rotation, skins: Vec::new(), loaded: true });
        // A world object by that name now (`deleteObject` finds it).
        let key = name.to_ascii_lowercase();
        self.deleted.remove(&key);
        self.register_event_receiver(&name);
        self.known.insert(key);
        self.note(format!(
            "{at}: loadObject {name} {file}: a still plain object at ({:.0}, {:.0}, {:.0}) turned ({:.3}, {:.3}, {:.3}); no script, not solid, not clickable (anim-scripts.md rule 34)",
            position[0], position[1], position[2], n[3], n[4], n[5]
        ));
        "0".into()
    }

    /// `loadKQ <file> [name [x y z [rx ry rz]]]` making a new copy of a
    /// template (M5 5d-2; `objects.md` rules 2, 6; `anim-scripts.md` rule
    /// 12): the name (`same` or none: the file's; `@`: `NoName<n>` now; else
    /// that name), the place (x y z and the angles, 0 0 0 if missing,
    /// replace the file's; z −1 / −2: the floor / surface height), refused
    /// for a name in use as today; `$ObjectName` set; the object is in the
    /// world at once (core side), its script gets `Init` now, and the
    /// viewer is asked to draw it.
    fn load_copy(&mut self, key: &str, t: Template, words: &[String], at: &str) -> String {
        let name = match words.get(2).map(String::as_str) {
            None | Some("same") => t.name.clone(),
            Some("@") => self.items.next_name(),
            Some(n) => n.to_string(),
        };
        let lower = name.to_ascii_lowercase();
        let live = self.known.contains(&lower) && !self.deleted.contains(&lower);
        if live || self.deleted_this_event.contains(&lower) {
            let why = if live { "a live object already has that name" } else { "its name was deleted in this same event and is not free yet" };
            self.note(format!("{at}: ERROR loadKQ {key}: {why} ({name}): the original stops with a fatal error; load refused"));
            return "1".into();
        }
        let num = |k: usize| words.get(k).filter(|w| looks_like_number(w)).map(|w| number_value(w) as f32);
        let placement = match (num(3), num(4), num(5)) {
            (Some(x), Some(y), Some(mut z)) => {
                if z == -1.0 || z == -2.0 {
                    match self.heights.as_ref().and_then(|h| h(x, y, z == -1.0)) {
                        Some(g) => z = g,
                        None => self.note(format!("{at}: loadKQ {key}: z {z} at ({x:.0}, {y:.0}): no ground height known; kept")),
                    }
                }
                let angles = [num(6).unwrap_or(0.0), num(7).unwrap_or(0.0), num(8).unwrap_or(0.0)];
                Placement { rotation: kq8_data::objects::rotation(angles), position: [x, y, z] }
            }
            _ => t.placement,
        };
        self.initialize_loaded_object_stats(&name, key);
        self.deleted.remove(&lower);
        // objects.md "Dithered objects" rule 8 (Q165): every class applies
        // its file's `dithered=` when it is added to the world.
        if t.dithered != 0 {
            self.dithered.insert(lower.clone(), t.dithered);
            self.note(format!("{at}: loadKQ {key}: {name} dithered={} from its file (objects.md \"Dithered objects\" rule 8)", t.dithered));
        } else {
            self.dithered.remove(&lower);
        }
        if kq8_data::characters::Class::of(&t.class).is_none() {
            self.persistent_stat_objects.insert(lower.clone());
        }
        self.register_event_receiver(&name);
        self.known.insert(lower);
        let what = match &t.kind {
            TemplateKind::Anim(p, clickable) => {
                let mut player = (**p).clone();
                player.name = name.clone();
                player.base = placement;
                self.anims.push(AnimObject { player, script: t.script.clone(), gone: false, character: None, translucency: None });
                let kind = clickable.as_ref().map(|source| {
                    let mut c = source.clone();
                    c.name = name.clone();
                    c.placement = placement;
                    c.gone = false;
                    let initial = c.collision_type;
                    self.clickables.push(c);
                    initial
                });
                let player = &self.anims.last().unwrap().player;
                self.start_states.insert(name.to_ascii_lowercase(), (player.movement_name().to_string(), placement, kind));
                "animated"
            }
            TemplateKind::Still { bounds: Some((min, max)), collision_type } => {
                let mut c = Clickable::plain(&name, &t.class, *min, *max, placement, *collision_type);
                c.script = t.script.clone();
                self.clickables.push(c);
                "still, with its box"
            }
            TemplateKind::Still { bounds: None, .. } => "still, no box",
        };
        self.vars_out.push(("ObjectName".into(), name.clone()));
        let p = placement.position;
        self.note(format!(
            "{at}: loadKQ {key}: a new copy {name} ({what}) at ({:.0}, {:.0}, {:.0}); $ObjectName = {name}{} (objects.md rules 2, 6)",
            p[0],
            p[1],
            p[2],
            if t.script.is_some() { "; its script gets Init now" } else { "; no script" }
        ));
        self.requests.push(Request::Spawn { file: key.to_string(), name: name.clone(), placement, at: at.to_string() });
        if kq8_data::characters::Class::of(&t.class).is_none() {
            self.object_copies.retain(|copy| !copy.name.eq_ignore_ascii_case(&name));
            self.object_copies.push(crate::object_checkpoint::ObjectCopy { file: key.into(), name: name.clone(), placement });
        }
        if let Some(script) = t.script {
            self.calls_out.push((script, vec![name, "Init".into()]));
        }
        "0".into()
    }

    /// Spawn the named one-shot synchronously. In vortrap.cs the very next
    /// commands subscribe to its end and ask it to disappear after playing.
    fn load_anim(&mut self, words: &[String], at: &str) -> String {
        let [_, name, file, start, speed, repeat, cut, placement @ ..] = words else {
            self.note(format!("{at}: loadAnim requires a name, shape, playback settings and placement"));
            return "1".into();
        };
        let coordinates: Option<Vec<f32>> = placement.iter().flat_map(|s| s.split_whitespace())
            .map(|n| n.parse::<f32>().ok().filter(|n| n.is_finite())).collect();
        let Some(values) = coordinates.filter(|v| v.len() == 3 || v.len() == 6) else {
            self.note(format!("{at}: invalid loadAnim placement for {name}"));
            return "1".into();
        };
        let file_key = file.to_ascii_lowercase();
        let Some(mut movement) = self.script_shapes.get(&file_key).cloned() else {
            self.note(format!("{at}: loadAnim {name}: missing model {file}"));
            return "1".into();
        };
        let key = name.to_ascii_lowercase();
        if (self.known.contains(&key) && !self.deleted.contains(&key)) || self.deleted_this_event.contains(&key) {
            self.note(format!("{at}: loadAnim: {name} is already in use"));
            return "1".into();
        }
        let (Ok(phase), Ok(rate), Ok(repeats), Ok(interruptible)) = (start.parse::<f32>(), speed.parse::<f32>(), repeat.parse::<i32>(), cut.parse::<i32>()) else {
            self.note(format!("{at}: invalid loadAnim playback settings for {name}"));
            return "1".into();
        };
        movement.name = file.clone();
        movement.start = phase;
        movement.speed = rate;
        movement.repeat = repeats != 0;
        movement.cut_short = interruptible != 0;
        let angles = values.get(3..6).map_or([0.; 3], |v| [v[0], v[1], v[2]]);
        let placement = Placement { position: [values[0], values[1], values[2]], rotation: kq8_data::objects::rotation(angles) };
        let mut player = NamedAnimPlayer::new(name, vec![movement], 0, placement);
        player.once = true;
        self.persistent_stat_objects.insert(key.clone());
        self.register_event_receiver(name);
        self.known.insert(key.clone());
        self.deleted.remove(&key);
        self.end_loop_listeners.remove(&key);
        self.end_loop_listener_ids.remove(&key);
        self.anims.push(AnimObject { player, script: None, gone: false, character: None, translucency: None });
        self.requests.push(Request::Spawn { file: file_key, name: name.clone(), placement, at: at.into() });
        self.note(format!("{at}: loadAnim {name}: playing {file} at {:?}", placement.position));
        "0".into()
    }

    /// `goldCoinPersists 0|1` (`inventory.md` rule 12, M4 4c-4): while on,
    /// coins accepted from the hand stay there; 0 also empties the hand at
    /// once.
    /// `KQObject::dither <name> 0|1` (`potions.md` rule 31: the keep wall
    /// "becomes see-through"): kept for the viewer. STAND-IN (Q144): how a
    /// dithered object is drawn is not described; the viewer draws it half
    /// see-through.
    /// `KQObject::dither <name> <mode>` (`objects.md` "Dithered objects"
    /// rules 1-5, Q144): 0 none, 1 dithered (a screen-door texture), 2
    /// "justTrans" (the colour key only), 3 stored, no change to the look.
    fn dither(&mut self, words: &[String], at: &str) -> String {
        let [_, name, v] = words else {
            self.note(format!("{at}: usage: KQObject::dither <name> 0|1|2; nothing"));
            return "1".into();
        };
        if !self.known.contains(&name.to_ascii_lowercase()) {
            self.note(format!("{at}: KQObject::dither cannot find '{name}'"));
            return "1".into();
        }
        let mode = (number_value(v) as i64).clamp(0, 3) as u8;
        if mode == 0 {
            self.dithered.remove(&name.to_ascii_lowercase());
        } else {
            self.dithered.insert(name.to_ascii_lowercase(), mode);
        }
        let look = match mode {
            0 => "as before (texture loaded again, no colour key)",
            1 => "dithered: about 1 texel in 4 drawn, black not drawn, full brightness",
            2 => "colour key only: black texels not drawn, full brightness",
            _ => "mode 3 stored, the look unchanged",
        };
        self.item_note(format!("{at}: KQObject::dither {name} {mode}: {look} (objects.md \"Dithered objects\", Q144)"));
        "0".into()
    }

    /// `KQObject::changeBmp <obj> <oldBmp> <newBmp>` / `<obj> normal`
    /// (`characters.md` rule 4a): the object's one remembered pair, drawn
    /// by the viewer; `normal` drops it. Unknown object: a console line.
    fn change_bmp(&mut self, words: &[String], at: &str) -> String {
        let (name, pair) = match words {
            [_, name, n] if n.eq_ignore_ascii_case("normal") => (name, None),
            [_, name, old, new] => (name, Some((old.clone(), new.clone()))),
            _ => {
                self.note(format!("{at}: usage: KQObject::changeBmp <obj> <oldBmp> <newBmp> | <obj> normal; nothing"));
                return "1".into();
            }
        };
        let key = name.to_ascii_lowercase();
        if !self.known.contains(&key) || self.deleted.contains(&key) {
            self.note(format!("{at}: KQObject::changeBmp cannot find '{name}' (characters.md rule 4a)"));
            return "1".into();
        }
        let line = match pair {
            Some((old, new)) => {
                let l = format!("{name}: textures first named {old} drawn as {new}");
                self.bmp_swaps.insert(key, (old, new));
                l
            }
            None => {
                self.bmp_swaps.remove(&key);
                format!("{name}: normal: its model's own textures again")
            }
        };
        self.item_note(format!("{at}: KQObject::changeBmp {line} (characters.md rule 4a)"));
        "0".into()
    }

    /// `setConnorFlag <flag> 0|1`: every flag is kept on Connor
    /// (`world-change.md` rule 17); only `InTemple4` changes a rule
    /// (`potions.md` rule 19, `temple4/kq/archon.cs`).
    fn set_connor_flag(&mut self, words: &[String], at: &str) -> String {
        let (Some(flag), Some(v)) = (words.get(1), words.get(2).filter(|v| looks_like_number(v))) else {
            self.note(format!("{at}: usage: setConnorFlag <flag> 0|1; nothing"));
            return "1".into();
        };
        self.connor_flags.insert(flag.clone(), number_value(v) != 0.0);
        if !flag.eq_ignore_ascii_case("InTemple4") {
            self.note(format!("{at}: setConnorFlag {flag} {v}: kept on Connor (world-change.md rule 17)"));
            return "0".into();
        }
        self.connor_in_temple4 = number_value(v) != 0.0;
        self.item_note(format!("{at}: setConnorFlag InTemple4 {}: the shield gives half its raise per hit, at most 85 (potions.md rule 19)", u8::from(self.connor_in_temple4)));
        "0".into()
    }

    /// The armorer and other merchants check for 1 before handing over a
    /// purchase. The poor box charges one coin; barter scripts pass the
    /// selected item's type instead (doors.md, script return values).
    fn pay(&mut self, words: &[String], at: &str) -> String {
        let [_, kind, quantity] = words else { return "0".into() };
        let Some(price) = quantity.parse::<i64>().ok().filter(|n| *n > 0) else { return "0".into() };
        let Some(kind) = self.items.kind(kind).map(|t| t.name.clone()) else { return "0".into() };
        let balance = self.items.count("Connor", &kind);
        if balance < price {
            self.item_note(format!("{at}: payment refused: Connor has {balance} {kind}, needs {price}"));
            return "0".into();
        }
        let mut remaining = price;
        for i in 0..self.items.objects.len() {
            let o = &mut self.items.objects[i];
            if !o.carried_by("Connor") || o.kind != kind || o.quantity <= 0 { continue; }
            let spent = remaining.min(o.quantity);
            o.quantity -= spent;
            remaining -= spent;
            if o.quantity == 0 {
                let name = o.name.clone();
                crate::connor_inventory::unapply(self, &name, "payment");
                self.delete_one(&name, at);
                if self.hand.as_deref() == Some(&name) { self.hand = None; }
            }
            if remaining == 0 { break; }
        }
        self.item_note(format!("{at}: Connor paid {price} {kind}, {} left", balance - price));
        "1".into()
    }

    /// Shared inventory transfer for a world click and a merchant script
    /// reclaiming equipment. Both run the item's callback after equipping it.
    fn collect_world_item(&mut self, i: usize, position: [f32; 3], context: &str) -> Option<(String, Vec<String>)> {
        let o = self.items.objects[i].clone();
        let before = self.items.count("Connor", &o.kind);
        crate::connor_inventory::receive(self, &o.name, Some(position), "picked up");
        let after = self.items.count("Connor", &o.kind);
        let sound = self.pickup_sound(&o.kind);
        self.item_note(format!("{context}: picked up; Connor's {} {before} -> {after}; {sound}; gone from the world", o.kind));
        let script = o.script?;
        let args = vec![o.name, "ConnorAction".into(), "do".into(), "do".into()];
        self.item_note(format!("script {script} {}", args.join(" ")));
        Some((script, args))
    }

    fn con_click_item(&mut self, words: &[String], at: &str) -> String {
        let [_, name] = words else { return "1".into() };
        let Some(i) = self.items.index(name) else { return "1".into() };
        if !self.items.objects[i].in_world() { return "1".into(); }
        let Some(placement) = self.items.objects[i].placement() else { return "1".into() };
        if let Some(call) = self.collect_world_item(i, placement.position, at) {
            // The merchant clears ClickFromCode on the very next line.
            // The interpreter drains calls_out before executing that line.
            self.calls_out.push(call);
        }
        "0".into()
    }

    fn gold_coin_persists(&mut self, words: &[String], at: &str) -> String {
        let Some(v) = words.get(1).filter(|v| looks_like_number(v)) else {
            self.note(format!("{at}: usage: goldCoinPersists 0|1; nothing"));
            return "1".into();
        };
        self.gold_persists = number_value(v) != 0.0;
        let hand = if self.gold_persists {
            String::new()
        } else {
            match self.hand.take() {
                Some(h) => format!("; the hand ({h}) emptied, the play pointer back"),
                None => "; the hand was empty".into(),
            }
        };
        self.item_note(format!("{at}: goldCoinPersists {}{hand} (inventory.md rule 12)", u8::from(self.gold_persists)));
        "0".into()
    }

    /// `setLowerGui`, `setUpperGui`, `setMapGui` 0|1 and `getGuiStatus`
    /// (`interface.md` rule 15, M4 4c-2): orders for the panels, carried
    /// out by the caller.
    fn gui_command(&mut self, words: &[String], at: &str) -> String {
        use crate::panels::Group;
        let group = match words[0].as_str() {
            "setLowerGui" => Group::Bottom,
            "setUpperGui" => Group::Top,
            "setMapGui" => Group::Map,
            _ => {
                self.note(format!("{at}: getGuiStatus: the panels' groups are written to gui.log"));
                self.gui_orders.push(GuiOrder::Status { at: at.to_string() });
                return "0".into();
            }
        };
        let Some(v) = words.get(1).filter(|v| looks_like_number(v)) else {
            self.note(format!("{at}: usage: {} 0|1; nothing", words[0]));
            return "1".into();
        };
        let on = number_value(v) != 0.0;
        self.note(format!("{at}: {} {}: the {} {} (interface.md rule 15)", words[0], v, group.name(), if on { "slides in" } else { "slides out" }));
        self.gui_orders.push(GuiOrder::Set { group, on, at: at.to_string() });
        "0".into()
    }

    /// `handsOff 1|0`: not in any note (Q89 a). Stand-in: the player's
    /// movement keys, Jump and clicks are ignored while on.
    fn hands_off(&mut self, words: &[String], at: &str) -> String {
        let on = words.get(1).is_some_and(|v| looks_like_number(v) && number_value(v) != 0.0);
        // N, the "number of dropable frames" (rule 21): logged only.
        let frames = words.get(2).filter(|_| on).map_or(String::new(), |n| format!("; at most ({n} + 1) / 15 s of game time per drawn frame (logged only)"));
        self.note(format!(
            "{at}: handsOff {}: the player's keys, mouse look and clicks {} (anim-scripts.md rules 21-22){frames}",
            if on { 1 } else { 0 },
            if on { "ignored" } else { "work again; held movement keys sent again" }
        ));
        self.requests.push(Request::HandsOff { on, at: at.to_string() });
        "0".into()
    }

    /// `KQObject::getLoc <name>` / `getLoc <name>` while playing
    /// (`objects.md` "Script variables, getLoc and move" rule 1): its
    /// current position and turn into `$KQObject::loc` (`x y z dirX dirY
    /// dirZ`) and `$KQObject::locOnly` (`x y z`). Objects, animated objects
    /// and characters, chests and doors; Connor by his position (his turn:
    /// 0 0 0, **ours**). Unknown: 1, the variables unchanged.
    fn get_loc(&mut self, words: &[String], at: &str) -> String {
        let Some(who) = words.get(1) else {
            self.note(format!("{at}: getLoc without a name; nothing"));
            return "1".into();
        };
        let Some(b) = self.place_of(who) else {
            self.note(format!("{at}: getLoc {who}: no such object; variables unchanged"));
            return "1".into();
        };
        let a = angles_of(&b.rotation);
        let f = |v: &[f32]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(" ");
        let only = f(&b.position);
        self.vars_out.push(("KQObject::loc".into(), format!("{only} {}", f(&a))));
        self.vars_out.push(("KQObject::locOnly".into(), only.clone()));
        self.note(format!("{at}: getLoc {who}: {only} (turn {:.3} {:.3} {:.3})", a[0], a[1], a[2]));
        "0".into()
    }

    /// `checkDistance` (`anim-scripts.md` rule 31): `<obj1> <obj2> <max>`,
    /// `<obj1> <x> <y> <z> <max>` or `<x> <y> <z> <x2> <y2> <z2> <max>`.
    /// Straight 3D distance between the positions (Connor: his feet; an
    /// object: where it stands now); 1 when at most `max`, else 0. An
    /// unknown name or a wrong number of words: an error line and 0.
    fn check_distance(&mut self, words: &[String], at: &str) -> String {
        let point = |a: &Self, w: &[String]| -> Result<[f32; 3], String> {
            match w {
                [name] => a.place_of(name).map(|b| b.position).ok_or_else(|| format!("can't find '{name}'")),
                [x, y, z] => Ok([x, y, z].map(|v| number_value(v) as f32)),
                _ => unreachable!(),
            }
        };
        let args = &words[1..];
        let (one, two, max) = match args.len() {
            3 => (&args[0..1], &args[1..2], &args[2]),
            5 => (&args[0..1], &args[1..4], &args[4]),
            7 => (&args[0..3], &args[3..6], &args[6]),
            _ => {
                self.note(format!("{at}: ERROR usage: checkDistance <obj1> <obj2> <maxDist> | <obj1> <x> <y> <z> <maxDist> | <x> <y> <z> <x2> <y2> <z2> <maxDist>: '{}'; 0 (anim-scripts.md rule 31)", words.join(" ")));
                return "0".into();
            }
        };
        let (a, b) = match (point(self, one), point(self, two)) {
            (Ok(a), Ok(b)) => (a, b),
            (Err(e), _) | (_, Err(e)) => {
                self.note(format!("{at}: ERROR checkDistance: {e}; 0 (anim-scripts.md rule 31)"));
                return "0".into();
            }
        };
        let max = number_value(max) as f32;
        let d = ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
        let within = d <= max;
        self.note(format!(
            "{at}: checkDistance {} ({:.0}, {:.0}, {:.0}) to {} ({:.0}, {:.0}, {:.0}): {d:.0} {} {max:.0}: {} (anim-scripts.md rule 31)",
            one.join(" "), a[0], a[1], a[2], two.join(" "), b[0], b[1], b[2],
            if within { "<=" } else { ">" }, u8::from(within)
        ));
        u8::from(within).to_string()
    }

    /// `KQObject::tossItems <object> <offsetZ> <type1,type2,...>`
    /// (`items.md` rule 12; M5 5d-5): one item (quantity 1) per listed type
    /// (`INVITEM_` optional), thrown from the object's place raised by
    /// `offsetZ`, each with its own flight and tumble (`thrown-items.md`). An
    /// object that doesn't exist: an error line, nothing made.
    fn toss_items(&mut self, words: &[String], at: &str) -> String {
        let (Some(who), Some(dz), Some(list)) = (words.get(1), words.get(2), words.get(3)) else {
            self.note(format!("{at}: usage: KQObject::tossItems <object> <offsetZ> <type1,type2,...>: '{}'", words.join(" ")));
            return "1".into();
        };
        let Some(b) = self.place_of(who).or_else(|| {
            self.deleted_placements_this_event.get(&who.to_ascii_lowercase()).copied()
        }) else {
            self.note(format!("{at}: ERROR tossItems: no object '{who}'; nothing made (items.md rule 12)"));
            return "1".into();
        };
        let from = [b.position[0], b.position[1], b.position[2] + number_value(dz) as f32];
        let lines: Vec<String> = list.split(',').map(str::trim).filter(|t| !t.is_empty()).map(|t| self.toss(t, 1, from)).collect();
        self.item_note(format!("{at}: tossItems {who} {dz}: {} (items.md rule 12)", lines.join("; ")));
        "0".into()
    }

    /// Where an object stands, for `getLoc` and `tossItems`.
    pub fn place_of(&self, who: &str) -> Option<Placement> {
        if let Some((_, p)) = self.projectile_caller.as_ref().filter(|(n, _)| n.eq_ignore_ascii_case(who)) {
            return Some(*p);
        }
        if let Some(item) = self.items.get(who) {
            return match &item.place {
                Place::Carried(_) => Some(Placement { position: item.carried_pose.position,
                    rotation: kq8_data::objects::rotation(item.carried_pose.angles) }),
                _ => item.placement(),
            };
        }
        if let Some(i) = self.object_index(who) {
            Some(self.objects[i].player.base)
        } else if let Some(i) = self.anim_index(who) {
            Some(self.anims[i].player.base)
        } else if let Some(i) = self.chest_index(who) {
            Some(self.chests[i].chest.player.base)
        } else if let Some(i) = self.door_index(who) {
            Some(self.doors[i].door.player.base)
        } else if let Some(t) = self.traps.iter().find(|t| !t.gone && t.settings.name.eq_ignore_ascii_case(who)) {
            // Original booktrap/girltrap/bouldtrp callbacks name their own
            // trigger in checkDistance. Its loaded height is already resolved.
            Some(Placement::at(t.settings.position))
        } else if who.eq_ignore_ascii_case("Connor") {
            self.connor_at.map(|p| Placement { rotation: kq8_data::objects::rotation([0.0, 0.0, self.connor_heading]), position: p })
        } else {
            // A box object (a barrel; M5 5c fix 5).
            self.clickables.iter().find(|c| !c.gone && c.name.eq_ignore_ascii_case(who)).map(|c| c.placement)
                .or_else(|| self.buildings.iter().find(|b| b.name.eq_ignore_ascii_case(who)).map(|b| b.placement))
                .or_else(|| self.prop_placements.get(&who.to_ascii_lowercase()).copied().flatten())
                .or_else(|| self.prop_colliders.get(&who.to_ascii_lowercase()).map(|b| b.placement))
        }
    }

    /// `move <who> <flags> x y z [rx ry rz]` (`objects.md` "(d)"): set
    /// directly, without collision passes. Doors, chests, scripted and
    /// animated objects are moved here; Connor, the camera and plain
    /// placed objects by the caller (a request). Flags above 3: not moved.
    fn move_command(&mut self, words: &[String], at: &str) -> String {
        let (who, flags, position, turn) = match kq8_data::world_script::parse_move(&words[1..]) {
            Ok(m) => m,
            Err(e) => {
                self.note(format!("{at}: move: {e}: '{}'", words.join(" ")));
                return "1".into();
            }
        };
        if flags > 3 {
            self.note(format!("{at}: move {who}: flags {flags} unknown; not moved"));
            return "1".into();
        }
        if let Some(i) = self.items.index(&who).filter(|&i| self.items.objects[i].in_world()) {
            let old = self.items.objects[i].placement().unwrap();
            let new = moved_placement(old, flags, position, turn).0;
            self.items.objects[i].place = Place::World { position: new.position,
                angles: kq8_data::objects::angles_of(new.rotation) };
            self.placed_props_in_trap.push(who.to_ascii_lowercase());
            self.note(format!("{at}: script-placed item {who} at {:?}; stay check after the event", new.position));
            return "0".into();
        }
        let base = if let Some(i) = self.object_index(&who) {
            Some(&mut self.objects[i].player.base)
        } else if let Some(i) = self.anim_index(&who) {
            Some(&mut self.anims[i].player.base)
        } else if let Some(i) = self.chest_index(&who) {
            Some(&mut self.chests[i].chest.player.base)
        } else if let Some(i) = self.door_index(&who) {
            Some(&mut self.doors[i].door.player.base)
        } else {
            None
        };
        if let Some(base) = base {
            let old = base.position;
            let (new, note) = moved_placement(*base, flags, position, turn);
            *base = new;
            for monster in self.monsters.iter_mut().filter(|m| m.name.eq_ignore_ascii_case(&who)) {
                monster.position = new.position;
            }
            for click in self.clickables.iter_mut().filter(|c| !c.gone && c.name.eq_ignore_ascii_case(&who)) {
                click.placement = new;
            }
            if self.traps.iter().any(|t| t.inside.iter().any(|name| name.eq_ignore_ascii_case(&who))) {
                if let Some(i) = self.anim_index(&who).filter(|&i| self.anims[i].character.is_some()) {
                    self.placed_in_trap.push((i, new.position));
                } else {
                    self.placed_props_in_trap.push(who.to_ascii_lowercase());
                }
            }
            self.note(format!(
                "{at}: move {who} {flags}: ({:.0}, {:.0}, {:.0}) -> ({:.0}, {:.0}, {:.0}){}",
                old[0],
                old[1],
                old[2],
                new.position[0],
                new.position[1],
                new.position[2],
                note.map_or(String::new(), |n| format!("; {n}"))
            ));
            return "0".into();
        }
        let known = who.eq_ignore_ascii_case("Connor") || who.eq_ignore_ascii_case("KQCamera") || self.known.contains(&who.to_ascii_lowercase());
        if !known {
            self.note(format!("{at}: move: unknown object '{who}'; not moved"));
            return "1".into();
        }
        // A box object (a barrel, a script's copy such as Dead City's
        // `paddle2`): its click box moves here; its drawing and collider
        // in the viewer.
        let mut placement = self.place_of(&who).map(|old| moved_placement(old, flags, position, turn).0);
        // Below the floor, a prop with `keepOnGround` is lifted onto it, as
        // after any move (buildings.md rule 3): Dead City's `girlbx.02` is
        // put at z -1.
        let (mut flags, mut position, mut lifted) = (flags, position, String::new());
        if self.prop_colliders.get(&who.to_ascii_lowercase()).is_some_and(|b| b.kind.keep_on_ground) {
            if let Some(p) = placement.as_mut() {
                let floor = self.heights.as_ref().and_then(|h| h(p.position[0], p.position[1], true));
                if let Some(z) = floor.filter(|z| *z > p.position[2]) {
                    lifted = format!("; lifted from {:.0} onto the floor at {z:.0}", p.position[2]);
                    p.position[2] = z;
                    (flags, position) = (flags & !1, p.position);
                }
            }
        }
        let click_box = match self.clickables.iter_mut().find(|c| !c.gone && c.name.eq_ignore_ascii_case(&who)) {
            Some(c) => {
                c.placement = moved_placement(c.placement, flags, position, turn).0;
                let p = c.placement.position;
                format!("; its click box now at ({:.0}, {:.0}, {:.0})", p[0], p[1], p[2])
            }
            None => String::new(),
        };
        if let Some(placement) = placement.filter(|_| !who.eq_ignore_ascii_case("Connor")) {
            let key = who.to_ascii_lowercase();
            if let Some(b) = self.prop_colliders.get_mut(&key) { b.placement = placement; }
            if !who.eq_ignore_ascii_case("KQCamera") {
                self.record_prop_placement(&who, placement);
                if self.traps.iter().any(|t| !t.gone && t.inside.iter().any(|n| n.eq_ignore_ascii_case(&who))) {
                    self.placed_props_in_trap.push(key);
                }
            }
        }
        self.note(format!("{at}: move {who} {flags} {position:?} {turn:?}: handed to the viewer{click_box}{lifted}"));
        self.requests.push(Request::Move { who, flags, position, turn, at: at.to_string() });
        "0".into()
    }

    /// `tileExit <0|1>` and `deadHallTeleport <from> <to>`
    /// (`tile-puzzle.md` rules 21, 22): handed to the caller, which has
    /// Connor's tile state, the buildings and the camera. The usage lines
    /// are the original's.
    fn tile_command(&mut self, words: &[String], at: &str) -> String {
        match words {
            [w, flag] if w == "tileExit" => {
                let can_exit = number_value(flag) != 0.0;
                self.note(format!("{at}: tileExit {}: handed to Connor's tile state (rule 21)", u8::from(can_exit)));
                self.requests.push(Request::TileExit { can_exit, at: at.to_string() });
            }
            [w, ..] if w == "tileExit" => self.note(format!("{at}: usage:  tileExit <1 = can exit | 0 = cannot exit>")),
            [_, from, to] => {
                self.note(format!("{at}: deadHallTeleport {from} {to}: handed to the viewer (rule 22)"));
                self.requests.push(Request::HallTeleport { from: from.clone(), to: to.clone(), at: at.to_string() });
            }
            _ => self.note(format!("{at}: usage:  DeadHallTeleport fromHallName toHallName")),
        }
        "0".into()
    }

    /// `KQMonster::setReactPercent <who> <p>` and `KQMonster::setSpecialReact
    /// <who> <movement> <p>` (`fighting.md` rule 23, batch 2): `-1` puts
    /// the normal percent back to the default (0.9, Connor 0.5); `none` or
    /// `null` clears the special react and needs no percent (the tower's
    /// `Off` gives none). Other short lines are refused (Do not reproduce:
    /// the original reads past the end).
    fn react_command(&mut self, words: &[String], at: &str) -> String {
        let special = words[0] == "KQMonster::setSpecialReact";
        let clears = special && words.get(2).is_some_and(|m| m.eq_ignore_ascii_case("none") || m.eq_ignore_ascii_case("null"));
        let need = if special { 4 } else { 3 };
        if !clears && (words.len() < need || !looks_like_number(&words[need - 1])) {
            self.note(format!("{at}: usage: {} <name> {}<percent>; nothing (fighting.md rule 23)", words[0], if special { "<movement> " } else { "" }));
            return "1".into();
        }
        let who = words[1].clone();
        let p = if clears { 0. } else { number_value(&words[need - 1]) as f32 };
        let movement = (special && !clears).then(|| words[2].clone());
        let shown = |v: Option<f32>, default: f32| v.map_or(format!("default {default}"), |v| v.to_string());
        let line = if who.eq_ignore_ascii_case(CONNOR) {
            if special {
                self.connor_react.1 = movement.clone().map(|m| (m, p));
                format!("Connor's special react now {:?}", self.connor_react.1)
            } else {
                self.connor_react.0 = (p != -1.0).then_some(p);
                format!("Connor's normalReactPercent now {}", shown(self.connor_react.0, crate::fight::CONNOR_REACT_PERCENT))
            }
        } else {
            let Some(f) = self.character_index(&who).and_then(|i| self.anims[i].character.as_mut()).and_then(|c| c.fight.as_mut()) else {
                self.note(format!("{at}: {} {who}: not a fighting character; nothing", words[0]));
                return "1".into();
            };
            if special {
                f.settings.special_react_anim = movement.clone();
                f.settings.special_react_percent = movement.is_some().then_some(p);
                format!("{who}'s special react now {:?} {:?}", f.settings.special_react_anim, f.settings.special_react_percent)
            } else {
                f.settings.normal_react_percent = (p != -1.0).then_some(p);
                format!("{who}'s normalReactPercent now {}", shown(f.settings.normal_react_percent, crate::fight::REACT_PERCENT))
            }
        };
        self.fight_note(&who, format!("{at}: {}: {line} (fighting.md rule 23)", words.join(" ")));
        "0".into()
    }

    /// Rule 9: direct lower-controller request, without setDoMode preparation.
    /// Requirement and callback lifetime are independent of admission.
    fn required_weapon_mode_command(&mut self, words: &[String], at: &str) -> String {
        let Some(mode) = words.get(1).and_then(|w| w.parse::<i64>().ok()) else {
            self.note(format!("{at}: usage: KQConner::setRequiredWeaponMode <mode> [script]; nothing"));
            return "1".into();
        };
        let differs = mode != -1 && mode != self.weapon_mode.number();
        if differs {
            self.ask_weapon(crate::weapons::Ask::Required(crate::weapons::WeaponMode::from_raw(mode)), &format!("{at}: setRequiredWeaponMode"));
            if let Some(script) = words.get(2) { self.required_weapon_mode.1 = Some(script.clone()); }
        }
        self.required_weapon_mode.0 = mode;
        self.note(format!("{at}: required weapon mode {mode}; direct controller request={differs}, callback {:?}", self.required_weapon_mode.1));
        "0".into()
    }

    /// `invClick <itemType> <N> <V> <C> <S>` (`inventory.md` rule 10, batch
    /// 2): the item's right-click message numbers, each kept 0-255. Do not
    /// reproduce: the original always changes `INVITEM_Feather`; ours looks
    /// the item up by name, including the short form (items.md rule 2).
    fn inv_click(&mut self, words: &[String], at: &str) -> String {
        let numbers: Vec<i64> = words.iter().skip(2).filter_map(|w| w.parse::<i64>().ok()).collect();
        let (Some(kind), &[n, v, c, s]) = (words.get(1), &numbers[..]) else {
            self.note(format!("{at}: usage: invClick <itemType> <noun> <verb> <condition> <sequence>; nothing"));
            return "1".into();
        };
        let message = [n, v, c, s].iter().map(|x| (x & 0xFF).to_string()).collect::<Vec<_>>().join(" ");
        let full = kq8_data::items::full_name(kind);
        match self.items.types.types.iter_mut().find(|t| t.name.eq_ignore_ascii_case(&full)) {
            Some(t) => {
                let was = std::mem::replace(&mut t.message, message.clone());
                self.item_note(format!("{at}: invClick {kind}: right-click message '{was}' -> '{message}' (inventory.md rule 10)"));
                "0".into()
            }
            None => {
                self.note(format!("{at}: invClick: no item type {kind}; nothing"));
                "1".into()
            }
        }
    }

    /// `KQObject::lightOnFire <obj> <0|1>` (`object-lighting.md` rule 37,
    /// Q206): sets or clears the group bit 0x1000 used by terrain hazards.
    fn light_on_fire(&mut self, words: &[String], at: &str) -> String {
        let (Some(who), Some(v)) = (words.get(1), words.get(2)) else {
            self.note(format!("{at}: usage: KQObject::lightOnFire <object> <0|1>; nothing"));
            return "1".into();
        };
        let on = number_value(v) != 0.0;
        let key = who.to_ascii_lowercase();
        if on {
            self.on_fire.insert(key);
        } else {
            self.on_fire.remove(&key);
        }
        self.note(format!("{at}: KQObject::lightOnFire {who} {}: group bit 0x1000 {}; terrain hazard reads it (object-lighting.md rule 37, Q206)", u8::from(on), if on { "set" } else { "cleared" }));
        "0".into()
    }

    /// `KQCamera::setCamRelConner <dist> <zDir>` and `KQCamera::setCamRelObj
    /// <obj> <dist> <zDir>` (`camera.md`, batch 2): the camera does not
    /// move; a point `dist` from Connor (or the object) in the direction of
    /// his heading + `zDir` goes to `$KQCamera::newLoc`, his place to
    /// `$KQCamera::pointAt`, as "x y z". Its height: his own (the note's
    /// "probably"; logged).
    fn cam_rel(&mut self, words: &[String], at: &str) -> String {
        let obj = words[0] == "KQCamera::setCamRelObj";
        let rest = &words[1 + usize::from(obj)..];
        let (Some(dist), Some(dir)) = (rest.first().filter(|w| looks_like_number(w)), rest.get(1).filter(|w| looks_like_number(w))) else {
            self.note(format!("{at}: usage: {} {}<dist> <zDir>; nothing", words[0], if obj { "<object> " } else { "" }));
            return "1".into();
        };
        let place = if obj { self.place_of(&words[1]) } else { self.place_of(CONNOR) };
        let Some(place) = place else {
            self.note(format!("{at}: {}: can't find {}; nothing", words[0], if obj { words[1].as_str() } else { CONNOR }));
            return "1".into();
        };
        let p = place.position;
        // The heading as `move` sets it: the turn about z (0 faces -Y).
        let heading = if obj { place.rotation[0][1].atan2(place.rotation[0][0]) } else { self.connor_heading };
        let a = heading + number_value(dir) as f32;
        let d = number_value(dist) as f32;
        let new = [p[0] + d * a.sin(), p[1] - d * a.cos(), p[2]];
        let text = |v: [f32; 3]| format!("{:.0} {:.0} {:.0}", v[0], v[1], v[2]);
        self.vars_out.push(("KQCamera::newLoc".into(), text(new)));
        self.vars_out.push(("KQCamera::pointAt".into(), text(p)));
        self.note(format!("{at}: {}: heading {heading:.3} + {}: newLoc ({}), pointAt ({}); the camera does not move (camera.md; the height is the note's \"probably\")", words.join(" "), number_value(dir), text(new), text(p)));
        "0".into()
    }

    /// `KQMonster::walkSlope <name> <degrees>` (`character-movement.md`,
    /// Do not reproduce: degrees converted properly, 90 = every surface).
    /// Kept on the character and applied to its mover on the next update.
    fn walk_slope(&mut self, words: &[String], at: &str) -> String {
        let (Some(who), Some(deg)) = (words.get(1), words.get(2).filter(|w| looks_like_number(w))) else {
            self.note(format!("{at}: usage: KQMonster::walkSlope <name> <degrees>; nothing"));
            return "1".into();
        };
        let Some(i) = self.character_index(who) else {
            self.note(format!("{at}: KQMonster::walkSlope {who}: not a character; nothing"));
            return "1".into();
        };
        let deg = number_value(deg) as f32;
        let limit = if deg >= 90.0 { -1.0 } else { deg.to_radians().cos() };
        self.anims[i].character.as_mut().unwrap().walk_slope = Some(limit);
        let name = self.anims[i].player.name.clone();
        self.character_note(&name, format!("{at}: KQMonster::walkSlope {deg}: walkable when the surface faces up more than {limit:.3} (90 = everything); applied on the next mover update"));
        "0".into()
    }

    /// `KQMonster::setState <who> <state> [list]`: Connor's Special state
    /// is handed to the caller (`anim-scripts.md` rule 16); other states
    /// and other characters are later milestones (logged only, `0` as the
    /// stubs).
    fn set_state(&mut self, words: &[String], at: &str) -> String {
        if words.get(1).is_some_and(|who| who.eq_ignore_ascii_case("Connor"))
            && self.connor_death_entered {
            self.note(format!("{at}: Connor Die refuses a state change"));
            return "1".into();
        }
        match words {
            [_, who, state] if who.eq_ignore_ascii_case("Connor") && state.eq_ignore_ascii_case("ThrowRock") => {
                self.requests.push(Request::ConnorThrowRock { aim: None });
            }
            [_, who, state, now] if who.eq_ignore_ascii_case("Connor") && state.eq_ignore_ascii_case("Die") && now.eq_ignore_ascii_case("Now") => {
                self.requests.push(Request::ConnorDieNow { at: at.into() });
            }
            [_, who, state, items @ ..] if who.eq_ignore_ascii_case("Connor") && state.eq_ignore_ascii_case("special") => {
                // One word in the data; several are joined as more items.
                let items = items.join(",");
                // Capture the list at request time. The state may wait for
                // admission while the script continues or restores Conner.anm.
                let items = match &self.connor_script_list {
                    Some(file) => format!("AnimList={file},AnimListOn,{items}"),
                    None => items,
                };
                self.note(format!("{at}: KQMonster::setState Connor special {items}: handed to Connor (rule 16)"));
                self.requests.push(Request::ConnorSpecial { items, at: at.to_string() });
            }
            [_, who, state, ..] if who.eq_ignore_ascii_case("Connor") && state.eq_ignore_ascii_case("Wait") => {
                self.note(format!("{at}: KQMonster::setState Connor Wait: handed to Connor (characters.md rule 22)"));
                self.requests.push(Request::ConnorWait { at: at.to_string() });
            }
            [_, who, state, rest @ ..] if who.eq_ignore_ascii_case("Connor") && state.eq_ignore_ascii_case("Choice") => {
                // characters.md rules 1-2 (Q155): exactly four words.
                let line = match rest {
                    [list] => match crate::choice::ChoiceList::parse(list) {
                        Ok(list) => {
                            let n = list.points.len();
                            self.requests.push(Request::ConnorChoice { list, at: at.to_string() });
                            format!("handed to Connor ({n} points; characters.md rules 3-5)")
                        }
                        Err(e) => format!("the list can't be read ({e}); nothing"),
                    },
                    _ => "Choice requires string argument; nothing (rule 1)".to_string(),
                };
                self.note(format!("{at}: KQMonster::setState Connor Choice {}: {line}", rest.join(" ")));
            }
            [_, who, state, ..] if who.eq_ignore_ascii_case("Connor") && state.eq_ignore_ascii_case("Scales") => {
                self.requests.push(Request::ConnorScales { at: at.to_string() });
                self.note(format!("{at}: KQMonster::setState Connor Scales: handed to Connor"));
            }
            [_, who, state, ..] if who.eq_ignore_ascii_case("Connor") && state.eq_ignore_ascii_case("Tile") => {
                // tile-puzzle.md rule 7 (batch 2, D-4).
                self.note(format!("{at}: KQMonster::setState Connor Tile: handed to Connor (tile-puzzle.md rule 7)"));
                self.requests.push(Request::ConnorTile { at: at.to_string() });
            }
            [_, who, state, ..] if who.eq_ignore_ascii_case("Connor") && (state.eq_ignore_ascii_case("Tile2") || state.eq_ignore_ascii_case("Tile3")) => {
                let kind=if state.eq_ignore_ascii_case("Tile2") {crate::secondary_tiles::Kind::Swamp} else {crate::secondary_tiles::Kind::Barren};
                self.requests.push(Request::ConnorSecondaryTile {kind,at:at.into()});
            }
            [_, who, state, rest @ ..] if who.eq_ignore_ascii_case("Connor") && state.eq_ignore_ascii_case("Portal") => {
                // world-change.md rules 1-2, magic-map.md rule 40 (M6 6e-6).
                return self.start_portal(rest, at);
            }
            [_, who, state, rest @ ..] if state.eq_ignore_ascii_case("Die") && self.character_index(who).is_some_and(|i| self.anims[i].character.as_deref().is_some_and(|c| c.fight.is_some())) => {
                // fighting.md rule 30 (M5 5c-7): `Die now` skips the movement.
                let i = self.character_index(who).unwrap();
                let now_flag = rest.iter().any(|w| w.eq_ignore_ascii_case("now"));
                self.fight_note(who, format!("{at}: KQMonster::setState {who} Die {}", rest.join(" ")));
                let kind = self.anims[i].character.as_deref().and_then(|c| c.fight.as_ref()).and_then(|f| f.last_kind).unwrap_or(crate::fight::HitKind::Normal);
                self.character_dies(i, kind, now_flag);
            }
            [_, who, state, rest @ ..] if self.character_index(who).is_some() => {
                // characters.md rule 22.
                let i = self.character_index(who).unwrap();
                let now = self.now();
                let a = &mut self.anims[i];
                let line = a.character.as_mut().unwrap().set_state(&mut a.player, state, rest, now);
                let name = a.player.name.clone();
                self.character_note(&name, format!("{at}: KQMonster::setState {state} {}: {line}", rest.join(" ")));
            }
            [_, who, state, rest @ ..] if self.loading.contains(&who.to_ascii_lowercase())
                && self.monsters.iter().any(|m| m.name.eq_ignore_ascii_case(who)) => {
                self.deferred_character_states.push((who.clone(), state.clone(), rest.to_vec(), at.to_string()));
                self.note(format!("{at}: KQMonster::setState {who} {state} {}: held until the loaded character arrives (objects.md rule 6)", rest.join(" ")));
            }
            _ => self.note(format!("{at}: stub (later milestone, nothing done): {}", words.join(" "))),
        }
        "0".into()
    }

    /// `makeTranslucent <name> <0–256>` (`characters.md` rule 22): the
    /// see-through value, at once, no fade; 256 = solid (`objects.md`
    /// "See-through objects" rule 2). Built for animated objects,
    /// characters (the only Daventry use is the Wizard) and Connor.
    fn make_translucent(&mut self, words: &[String], at: &str) -> String {
        let (Some(who), Some(value)) = (words.get(1), words.get(2).filter(|v| looks_like_number(v))) else {
            self.note(format!("{at}: usage: makeTranslucent <name> <0-256>; nothing"));
            return "1".into();
        };
        let n = number_value(value) as f32;
        let what = |n: f32| if n >= 256.0 { "solid".to_string() } else { format!("opacity {:.3}", (n / 255.0).clamp(0.0, 1.0)) };
        if who.eq_ignore_ascii_case(crate::talk::CONNOR) {
            self.connor_translucency = Some(n);
            self.note(format!("{at}: makeTranslucent Connor {n}: {}, at once, every part of his model (rule 22)", what(n)));
            return "0".into();
        }
        match self.anims.iter_mut().position(|a| !a.gone && a.player.name.eq_ignore_ascii_case(who)) {
            Some(i) => {
                self.anims[i].translucency = Some(n);
                let name = self.anims[i].player.name.clone();
                let line = format!("{at}: makeTranslucent {name} {n}: {}, at once (rule 22)", what(n));
                if self.anims[i].character.is_some() {
                    self.character_note(&name, line);
                } else {
                    self.note(line);
                }
                "0".into()
            }
            None => {
                self.note(format!("{at}: makeTranslucent {who} {n}: not an animated object or character of ours: not done"));
                "1".into()
            }
        }
    }

    /// `KQObject::setUseGravity`, `KQMonster::setMonUseGravity`,
    /// `KQMonster::setCanTurn <name> 0|1` (characters.md rules 8, 22, 23):
    /// kept on the character for the steps that use them (4d-4, 4d-6).
    /// `KQMonster::changeAnmFile <name> <file>` selects a prepared movement
    /// list when the current motion ends (characters.md rule 22).
    fn character_switch(&mut self, words: &[String], at: &str) -> String {
        let (Some(who), Some(value)) = (words.get(1), words.get(2)) else {
            self.note(format!("{at}: usage: {} <name> <value>; nothing", words[0]));
            return "1".into();
        };
        if who.eq_ignore_ascii_case("Connor") && words[0] == "KQMonster::changeAnmFile" {
            self.connor_script_list = (!value.eq_ignore_ascii_case("conner.anm")).then(|| value.clone());
            self.note(format!("{at}: changeAnmFile Connor {value}: selected for scripted movements"));
            return "0".into();
        }
        if who.eq_ignore_ascii_case("Connor") && words[0] == "KQObject::setUseGravity" {
            self.requests.push(Request::ConnorGravity { on: number_value(value) != 0., at: at.into() });
            return "0".into();
        }
        let Some(i) = self.character_index(who) else {
            self.note(format!("{at}: {} {who}: not a character; nothing", words[0]));
            return "1".into();
        };
        if words[0] == "KQMonster::changeAnmFile" {
            let found = self.anims[i].player.request_list(value);
            let outcome = if found { "at the next movement boundary" } else { "list not available" };
            self.character_note(who, format!("{at}: changeAnmFile {value}: {outcome}"));
            return if found { "0" } else { "1" }.into();
        }
        let on = number_value(value) != 0.0;
        let c = self.anims[i].character.as_mut().unwrap();
        let line = match words[0].as_str() {
            "KQMonster::setCanTurn" => {
                c.no_turn = !on;
                format!("setCanTurn {}: noTurn now {} (used from 4d-4)", u8::from(on), u8::from(c.no_turn))
            }
            other => {
                c.gravity = on;
                format!("{other} {}: gravity {} (used from 4d-6)", u8::from(on), if on { "on" } else { "off" })
            }
        };
        let name = self.anims[i].player.name.clone();
        self.character_note(&name, format!("{at}: {line}"));
        "0".into()
    }

    /// The current `colliderType` of a door, chest, scripted object or
    /// clickable object.
    /// The box object `name`: the live one when a deleted copy of the
    /// same name is still listed (Dead City's second `paddle2`), else the
    /// listed one.
    pub(crate) fn live_clickable(&self, name: &str) -> Option<usize> {
        let same = |c: &Clickable| c.name.eq_ignore_ascii_case(name);
        self.clickables.iter().position(|c| !c.gone && same(c)).or_else(|| self.clickables.iter().position(same))
    }

    pub fn collision_type_of(&self, name: &str) -> Option<u32> {
        if let Some(i) = self.character_index(name) { return Some(self.anims[i].character.as_deref().unwrap().collision_type); }
        if let Some(i) = self.object_index(name) {
            return Some(self.objects[i].collision_type);
        }
        if let Some(i) = self.door_index(name) {
            return Some(self.doors[i].collision_type);
        }
        if let Some(i) = self.chest_index(name) {
            return Some(self.chests[i].collision_type);
        }
        self.live_clickable(name).map(|i| self.clickables[i].collision_type)
            .or_else(|| self.buildings.iter().find(|b| b.name.eq_ignore_ascii_case(name)).map(|b| b.collision_type))
    }

    /// The movement player of the door, chest or scripted object `name`
    /// (not deleted).
    fn player_mut(&mut self, name: &str) -> Option<&mut NamedAnimPlayer> {
        if self.is_gone(name) {
            return None;
        }
        if let Some(i) = self.object_index(name) {
            return Some(&mut self.objects[i].player);
        }
        if let Some(i) = self.chest_index(name) {
            return Some(&mut self.chests[i].chest.player);
        }
        if let Some(i) = self.anim_index(name) {
            return Some(&mut self.anims[i].player);
        }
        let i = self.door_index(name)?;
        Some(&mut self.doors[i].door.player)
    }

    /// `pauseAnim <name>` toggles the pause; `setAnimPos <name> <phase>`
    /// sets the phase (`anim-scripts.md` rules 14, 15). Both print
    /// `<name>, <phase>`. Return values and the usage line are ours (the
    /// note gives none): 0 done, 1 failed.
    fn anim_pos(&mut self, words: &[String], at: &str) -> String {
        let set = words[0] == "setAnimPos";
        let (name, phase) = match (set, words) {
            (false, [_, name]) => (name, None),
            (true, [_, name, phase]) => (name, Some(number_value(phase) as f32)),
            _ => {
                let usage = if set { "setAnimPos <object> <phase 0-1>" } else { "pauseAnim <object>" };
                self.note(format!("{at}: usage: {usage}: '{}'", words.join(" ")));
                return "1".into();
            }
        };
        let Some(p) = self.player_mut(name) else {
            // The note's line, with its two spaces.
            self.note(format!("{at}: {}:  could not find anim {name}", words[0]));
            return "1".into();
        };
        let what = match phase {
            Some(v) => {
                p.phase = v;
                "phase set (rule 15)"
            }
            None => {
                p.paused = !p.paused;
                if p.paused { "paused (rule 14)" } else { "resumed (rule 14)" }
            }
        };
        let line = format!("{name}, {}", p.phase);
        self.note(format!("{at}: {}: {line}: {what}", words[0]));
        "0".into()
    }

    /// `setDeleteWhenDone <name> 1|0` (`anim-scripts.md` rule 13): only
    /// for `KQAnimOnce` objects. The usage line's wording is ours (the
    /// note gives none).
    fn set_delete_when_done(&mut self, words: &[String], at: &str) -> String {
        let [_, name, on] = words else {
            self.note(format!("{at}: usage: setDeleteWhenDone <object> <1|0>: '{}'", words.join(" ")));
            return "1".into();
        };
        let on = number_value(on) != 0.0;
        // M5 5d-1: a KQAnimOnce among the other animated objects too.
        if let Some(j) = self.anim_index(name).filter(|&j| self.anims[j].player.once && !self.anims[j].gone) {
            self.anims[j].player.delete_when_done = on;
            self.note(format!("{at}: setDeleteWhenDone {name}: {}", if on { "deleted when its movement ends" } else { "stays when its movement ends" }));
            return "0".into();
        }
        let Some(i) = self.object_index(name).filter(|&i| self.objects[i].player.once && !self.objects[i].gone) else {
            self.note(format!("{at}: setDeleteWhenDone: could not find object '{name}'"));
            return "1".into();
        };
        self.objects[i].delete_when_done = on;
        self.note(format!("{at}: setDeleteWhenDone {name}: {}", if on { "deleted when its movement ends" } else { "stays when its movement ends" }));
        "0".into()
    }

    /// A play-once movement of `name` ended (`clicking.md` rule 21): the
    /// object cues itself (3333 = `EndLoop`, through the queue) if it has a
    /// script, and its `getEndLoop` listener gets `Cue 300 0 <movement>`.
    fn movement_ended(&mut self, name: &str, movement: &str, has_script: bool) {
        self.report_end(name, movement, has_script);
    }

    /// The end of a movement: `EndLoop` to the object itself if `end_loop`
    /// (it has a script and is not a `KQAnimOnce`), and `Cue 300` to its
    /// `getEndLoop` listener.
    fn report_end(&mut self, name: &str, movement: &str, end_loop: bool) {
        let has_script = end_loop;
        let now = self.now();
        let at = format!("{name}: '{movement}' ended");
        if has_script {
            self.queue.send(now, 0.0, name, "KQCueEvent", &[CUE_END_LOOP.into(), "0".into(), movement.into()], &at);
            self.note(format!("{name}: movement '{movement}' ended: cues itself {CUE_END_LOOP} (EndLoop {movement}, through the queue)"));
        }
        if let Some(to) = self.end_loop_listeners.get(&name.to_ascii_lowercase()).cloned()
            .filter(|to|self.end_loop_listener_ids.get(&name.to_ascii_lowercase()).copied()==self.queue.receiver(to)) {
            self.queue.send(now, 0.0, &to, "KQCueEvent", &[CUE_HEARD_END.into(), "0".into(), movement.into()], &at);
            self.note(format!("{name}: movement '{movement}' ended: tells {to} (getEndLoop: Cue {CUE_HEARD_END} 0 {movement})"));
        }
    }

    /// `deleteObject <name…>` (`clicking.md` rule 22): each named object
    /// is deleted at once: no longer clicked, collided with or drawn, and
    /// events to it are dropped. `0` when something was deleted; an unknown
    /// name prints an error (and leaves `1` if nothing was deleted). The
    /// original stops after the first name that exists; we delete every
    /// listed one ("Do not reproduce"; no data passes more than one).
    fn delete_objects(&mut self, words: &[String], at: &str) -> String {
        if words.len() < 2 {
            self.note(format!("{at}: usage: deleteObject <object>"));
            return "1".into();
        }
        let mut any = false;
        for name in &words[1..] {
            if self.delete_one(name, at) {
                any = true;
            } else {
                self.note(format!("{at}: deleteObject: Object \"{name}\" doesn't exist"));
            }
        }
        if any { "0" } else { "1" }.into()
    }

    /// A carried entry keeps its identity but resets its complete transform.
    /// Only existing trap memberships receive a later stay check (Q203).
    pub(crate) fn carry_item(&mut self, name: &str) {
        let Some(i) = self.items.index(name) else { return };
        self.items.objects[i].place = Place::Carried("Connor".into());
        self.items.objects[i].carried_pose = crate::item::StoredPose::default();
        self.item_collider_states.insert(name.to_ascii_lowercase(), false);
        self.switched_off.insert(name.to_ascii_lowercase());
        if self.traps.iter().any(|t| t.inside.iter().any(|n| n.eq_ignore_ascii_case(name))) {
            self.placed_props_in_trap.push(name.to_ascii_lowercase());
        }
    }

    pub(crate) fn request_item_deletion(&mut self, name: &str, at: &str) -> bool {
        let Some(i) = self.items.index(name) else { return false };
        let item = &mut self.items.objects[i];
        if item.place == Place::Gone || item.pending_delete { return false; }
        item.pending_delete = true;
        self.pending_item_deletions.push(item.name.clone());
        self.deleted_this_event.insert(name.to_ascii_lowercase());
        self.item_note(format!("{at}: {name}: item deletion requested; trap departure before destruction"));
        true
    }

    /// Deletes one object; `false` if there is no such object (or it was
    /// already deleted).
    pub(crate) fn delete_one(&mut self, name: &str, at: &str) -> bool {
        let key = name.to_ascii_lowercase();
        if self.deleted.contains(&key) {
            return false;
        }
        let last_place = self.place_of(name);
        let same = |n: &str| n.eq_ignore_ascii_case(name);
        // An animated object stops playing; the rest as for its kind.
        if let Some(i) = self.anim_index(name) {
            self.anims[i].gone = true;
        }
        let what = if self.items.index(name).is_some() {
            return self.request_item_deletion(name, at);
        } else if let Some(i) = self.object_index(name) {
            let o = &mut self.objects[i];
            (o.gone, o.hidden) = (true, true);
            "scripted object"
        } else if let Some(c) = self.clickables.iter_mut().find(|c| !c.gone && same(&c.name)) {
            c.gone = true;
            "clickable object"
        } else if let Some(i) = self.door_index(name) {
            self.doors[i].gone = true;
            "door"
        } else if let Some(i) = self.chest_index(name) {
            let c = &mut self.chests[i];
            (c.gone, c.hidden) = (true, true);
            "chest"
        } else if let Some(i) = self.trap_index(name) {
            self.traps[i].gone = true;
            "trap"
        } else if let Some(b) = self.buildings.iter_mut().find(|b| same(&b.name)) {
            b.collision_type = 0;
            "building (not clicked any more; its solid space for Connor and the camera stays: not built)"
        } else if self.known.contains(&key) {
            "placed object"
        } else {
            return false;
        };
        self.note(format!("{at}: deleteObject {name}: {what} deleted (not drawn, not clickable, no collision; events to it dropped)"));
        self.requests.push(Request::Delete { name: name.to_string(), at: at.to_string() });
        if let Some(place) = self.prop_placements.get_mut(&key) {
            *place = None;
        }
        self.deleted_this_event.insert(key.clone());
        if let Some(place) = last_place {
            self.deleted_placements_this_event.insert(key.clone(), place);
        }
        // Do not transfer a deferred moved notice to a future copy with the
        // same name. Deletion's own occupancy behavior remains Q203.
        self.prop_colliders.remove(&key);
        self.placed_props_in_trap.retain(|n| n != &key);
        self.remove_event_receiver(name);
        self.deleted.insert(key);
        true
    }

    /// Whether `name` was deleted (events to it are dropped).
    pub(crate) fn is_gone(&self, name: &str) -> bool {
        self.deleted.contains(&name.to_ascii_lowercase())
    }

    /// Whether `name` was deleted (`deleteObject`).
    pub fn is_deleted(&self, name: &str) -> bool {
        self.is_gone(name)
    }

    /// Whether `name`'s collider is out of the collision world now
    /// (`object-lighting.md` rule 41).
    pub fn is_switched_off(&self, name: &str) -> bool {
        self.switched_off.contains(&name.to_ascii_lowercase())
    }

    /// The final altar fight's two characters (lucreto-forms.md, rules 1–5).
    /// A pause or a handoff replaces this update's sight and combat decisions.
    pub(crate) fn lucreto_form_update(&mut self, i: usize, now: f64) -> bool {
        use crate::character::State;
        let a = &self.anims[i];
        let Some(c) = a.character.as_ref() else { return false };
        let Some(limit) = c.lucreto_change_dist else { return false };
        if self.hidden_now(&a.player.name, false) { return true; }
        if !matches!(c.state, State::Wait | State::Move) { return false; }
        if now < c.resume_move_at {
            if c.state == State::Move {
                let a = &mut self.anims[i];
                a.character.as_mut().unwrap().set_state(&mut a.player, "Wait", &[], now);
            }
            return true;
        }
        let Some(at) = self.connor_at else { return false };
        let placement = a.player.base;
        let [x, y, z] = placement.position;
        let distance = ((x - at[0]).powi(2) + (y - at[1]).powi(2) + (z - at[2]).powi(2)).sqrt();
        let ranged = c.fight.as_ref().is_some_and(|f| f.settings.projectile.is_some());
        let next = match ranged {
            true if distance < limit => "LucEnd",
            false if distance > limit => "LucEndFar",
            _ => return false,
        };
        let name = a.player.name.clone();
        let Some(j) = self.character_index(next).filter(|&j| j != i) else {
            self.character_note(&name, format!("cannot change form: missing partner {next}"));
            return false;
        };
        let outgoing = self.anims[i].character.as_mut().unwrap();
        outgoing.gravity = false;
        outgoing.in_range = false;
        if let Some(m) = outgoing.mover.as_mut() { m.use_gravity = false; }
        let home = outgoing.ai.as_ref().map(|ai| ai.home);
        let key = name.to_ascii_lowercase();
        self.characters_solid.remove(&key);
        self.characters_in_range.remove(&key);
        self.plain_hidden.insert(key, true);

        let target = &mut self.anims[j];
        target.player.base = placement;
        let incoming = target.character.as_mut().unwrap();
        incoming.gravity = true;
        if let Some(m) = &mut incoming.mover {
            m.position = placement.position;
            m.use_gravity = true;
        }
        if !ranged {
            if let Some(ai) = &mut incoming.ai { ai.home = placement.position; }
        }
        let next_home = incoming.ai.as_ref().map(|ai| ai.home);
        self.plain_hidden.insert(next.to_ascii_lowercase(), false);
        if let Some(click) = self.clickables.iter_mut().find(|c| !c.gone && c.name.eq_ignore_ascii_case(next)) {
            click.placement = placement;
        }
        self.character_note(&name, format!("Connor {distance:.1} away: {name} hidden, gravity off, home {home:?}; {next} shown, gravity on, home {next_home:?}; both at {placement:?}"));
        true
    }

    /// Whether placed object `name` is hidden now: a script's `setHidden`
    /// wins over its file's `hidden=` (`file_hidden`); scripted objects,
    /// chests and items as [`Self::is_hidden`].
    pub fn hidden_now(&self, name: &str, file_hidden: bool) -> bool {
        if let Some(h) = self.plain_hidden.get(&name.to_ascii_lowercase()) {
            return *h;
        }
        // M5 5g-7: a tracked object starts from its file's `hidden=`, so
        // its own state wins (`wizchest1` shown by `setHidden 0`).
        if self.object_index(name).is_some() || self.chest_index(name).is_some() || self.items.get(name).is_some() {
            return self.is_hidden(name);
        }
        file_hidden
    }

    /// Whether `name` is hidden now (scripted objects, chests, items;
    /// `objects.md` "Hidden objects"). Other objects: `false` (their
    /// hiding is fixed at load and known to the caller).
    pub fn is_hidden(&self, name: &str) -> bool {
        if let Some(i) = self.object_index(name) {
            return self.objects[i].hidden;
        }
        if let Some(i) = self.chest_index(name) {
            return self.chests[i].hidden;
        }
        self.items.get(name).is_some_and(|o| o.hidden)
    }

    /// `setActiveCamera <n>` (rule 42): 0 = Connor, any other number =
    /// the camera; the usage line if the word count is not 2.
    fn set_active_camera(&mut self, words: &[String], at: &str) -> String {
        let [_, n] = words else {
            self.note(format!("{at}: usage: setActiveCamera <0|1>: '{}'", words.join(" ")));
            return "1".into();
        };
        let camera = number_value(n) != 0.0;
        self.note(format!("{at}: setActiveCamera {n}: the draw distance is measured from {} from the next frame", if camera { "the camera" } else { "Connor" }));
        self.requests.push(Request::ActiveCamera { camera, at: at.to_string() });
        "0".into()
    }

    /// `makeActive <name> <n>` (rule 42): n not 0 = always near.
    fn make_active(&mut self, words: &[String], at: &str) -> String {
        let [_, name, n] = words else {
            self.note(format!("{at}: usage: makeActive <object> <0|1>: '{}'", words.join(" ")));
            return "1".into();
        };
        if !self.known.contains(&name.to_ascii_lowercase()) {
            self.note(format!("{at}: ERROR makeActive: unknown object '{name}'"));
            return "1".into();
        }
        let on = number_value(n) != 0.0;
        self.note(format!("{at}: makeActive {name} {n}: {} from the next frame", if on { "always near" } else { "back to the distance test" }));
        self.requests.push(Request::MakeActive { name: name.clone(), on, at: at.to_string() });
        "0".into()
    }

    /// `KQMusic::push|pop|play <file>` (`sound.md` rule 57f): push and pop
    /// go into the event queue and act 0.2 s of game time later, in the
    /// order sent; play acts at once. `create` and `delete` are obsolete.
    fn music_command(&mut self, words: &[String], at: &str) -> String {
        let verb = words[0].trim_start_matches("KQMusic::");
        if verb == "create" || verb == "delete" {
            self.note(format!("{at}: {} is obsolete, use music.kq instead", words[0]));
            return "0".into();
        }
        let Some(name) = words.get(1) else {
            self.note(format!("{at}: Usage: KQMusic::{verb} music_file"));
            return "1".into();
        };
        if verb == "play" {
            self.music.push(MusicRequest::Play(name.clone()));
            self.note(format!("{at}: KQMusic::play {name}: at once (rule 57f)"));
        } else {
            let now = self.now();
            self.queue.send(now, MUSIC_DELAY, MUSIC_TARGET, &words[0], std::slice::from_ref(name), at);
            self.note(format!("{at}: {} {name}: due at {:.4} s (rule 57f: 0.2 later)", words[0], now + MUSIC_DELAY));
        }
        "0".into()
    }

    /// `random [min] [max]` (`anim-scripts.md` rule 36, Q158 b): a whole
    /// number in `$Console::Return`: 0-100, 0-max or min-max; the numbers
    /// read as whole numbers; min + round(u × (max − min)), so the ends come
    /// up half as often. Four or more words: the usage line, 0 (inferred).
    fn random(&mut self, words: &[String], at: &str) -> String {
        let whole = |w: &String| number_value(w).trunc() as i64;
        let (min, max) = match words {
            [_] => (0, 100),
            [_, max] => (0, whole(max)),
            [_, min, max] => (whole(min), whole(max)),
            _ => {
                self.note(format!("{at}: usage: random [min] [max]; 0"));
                return "0".into();
            }
        };
        let u = f64::from(self.script_rng.fraction());
        let r = min + (u * (max - min) as f64).round() as i64;
        self.note(format!("{at}: random {min} {max}: {r}"));
        r.to_string()
    }

    /// `anim-scripts.md` rule 35 (Q158 a): a movement's cue `sendEvent
    /// <target> <Event> <numbers…>`, no delay word, queued for now. With an
    /// `@`, everything before it is dropped and the `@` is the name of the
    /// object playing the movement (`owner`). `None`: not a `sendEvent` cue.
    pub fn cue_event(&mut self, owner: &str, cue: &str) -> Option<String> {
        let t = cue.trim();
        if !t.get(..9).is_some_and(|w| w.eq_ignore_ascii_case("sendEvent")) {
            return None;
        }
        let text = match t.find('@') {
            Some(i) => format!("{owner}{}", &t[i + 1..]),
            None => t[9..].to_string(),
        };
        let words: Vec<String> = text.split_whitespace().map(str::to_string).collect();
        let [target, kind, data @ ..] = &words[..] else {
            return Some(format!("sendEvent cue '{t}' without a target and an event; nothing"));
        };
        if !self.known.contains(&target.to_ascii_lowercase()) {
            return Some(format!("sendEvent cue to unknown object '{target}'; not sent"));
        }
        if !EVENT_TYPES.contains(&kind.as_str()) {
            return Some(format!("sendEvent cue: event type '{kind}' unknown to us; not sent"));
        }
        let now = self.now();
        self.queue.send(now, 0.0, target, kind, data, &format!("a cue of {owner}"));
        Some(format!("sendEvent {target} {kind} {} queued for now (anim-scripts.md rule 35)", data.join(" ")))
    }

    /// A cue's action: a `sendEvent` (rule 35), else a sound or the
    /// cut-short switch ([`Self::cue_sound`]).
    fn cue_action(&mut self, owner: &str, what: &str, cue: &str, position: [f32; 3]) -> String {
        match self.cue_event(owner, cue) {
            Some(line) => line,
            None => self.cue_sound(what, cue, position).to_string(),
        }
    }

    /// `sendEvent <delay> <object> <type> [data…]`.
    fn send_event(&mut self, words: &[String], at: &str) -> String {
        if words.len() < 4 {
            self.note(format!("{at}: usage: sendEvent <delay> <object> <EventType> [data]: '{}'", words.join(" ")));
            return "1".into();
        }
        let (delay, target, kind) = (&words[1], &words[2], &words[3]);
        if !looks_like_number(delay) {
            self.note(format!("{at}: sendEvent: delay '{delay}' is not a number; not sent"));
            return "1".into();
        }
        if !self.known.contains(&target.to_ascii_lowercase()) {
            self.note(format!("{at}: ERROR sendEvent to unknown object '{target}'; not sent"));
            return "1".into();
        }
        if !EVENT_TYPES.contains(&kind.as_str()) {
            self.note(format!("{at}: ERROR sendEvent: event type '{kind}' unknown to us; not sent"));
            return "1".into();
        }
        let delay = number_value(delay);
        let now = self.now();
        self.queue.send_script(now, delay, target, kind, &words[4..], at);
        self.note(format!("{at}: sendEvent {delay} {target} {kind} {} (due at {:.4} s)", words[4..].join(" "), now + delay.max(0.0)));
        "0".into()
    }
}

/// A tuple from five script words (`talking.md` rule 14: the file as a
/// 16-bit number, the others as single bytes); `None` if one is not a
/// number.
pub(crate) fn tuple_of(words: &[String]) -> Option<Tuple> {
    if words.len() != 5 || !words.iter().all(|w| looks_like_number(w)) {
        return None;
    }
    let n = |k: usize| number_value(&words[k]) as i64;
    Some(Tuple::new(n(0) as u16, n(1) as u8, n(2) as u8, n(3) as u8, n(4) as u8))
}

impl WorldState {
    fn queue_trap_lookup(&mut self, i: usize, reason: &str) {
        let t = &self.traps[i];
        if t.gone || self.is_gone(&t.settings.name) { return; }
        // Every ordinary trap posts after Init; flag/script gate delivery only.
        // scripted-controller-commands.md rule 7; saved-world-events.md rule 2.
        let name = t.settings.name.clone();
        self.queue.send(self.now(), 0.0, &name, TRAP_LOOKUP_EVENT, &[], reason);
        self.trap_log.push(format!("update {}: trap {name}: Lookup notice queued after {reason} (scripted-controller-commands.md rule 7)", self.updates));
    }

    /// Each registration posts its own lookup; saved/live work is not deduplicated.
    pub fn queue_trap_lookups(&mut self, reason: &str) {
        for i in 0..self.traps.len() { self.queue_trap_lookup(i, reason); }
    }

    /// The `KQMonster` (or Connor) called `name`, as the world writes it
    /// (`talking.md` rule 6).
    pub(crate) fn monster_name(&self, name: &str) -> Option<String> {
        if name.eq_ignore_ascii_case(CONNOR) {
            return Some(CONNOR.to_string());
        }
        self.monsters.iter().find(|m| m.name.eq_ignore_ascii_case(name)).map(|m| m.name.clone())
    }

    /// Where the object called `name` stands now (its placement's
    /// position; Connor's from the caller), `None` if there is none.
    pub fn object_point(&self, name: &str) -> Option<[f32; 3]> {
        if name.eq_ignore_ascii_case(CONNOR) {
            return self.connor_at;
        }
        if self.is_gone(name) {
            return None;
        }
        if let Some(i) = self.door_index(name) {
            return Some(self.doors[i].door.placement().position);
        }
        if let Some(i) = self.chest_index(name) {
            return Some(self.chests[i].chest.placement().position);
        }
        if let Some(i) = self.object_index(name) {
            return Some(self.objects[i].player.placement().position);
        }
        if let Some(i) = self.anim_index(name) {
            return Some(self.anims[i].player.placement().position);
        }
        if let Some(m) = self.monsters.iter().find(|m| m.name.eq_ignore_ascii_case(name)) {
            return Some(m.position);
        }
        if let Some(o) = self.items.get(name) {
            return o.placement().map(|p| p.position);
        }
        self.live_clickable(name).map(|i| self.clickables[i].placement.position)
    }

    /// `KQMonster::speak <issuer> <to> <file> <noun> <verb> <case> <first>
    /// <last> [nofade]` (`talking.md` rules 6-9).
    fn speak(&mut self, words: &[String], at: &str) -> String {
        let usage = "usage: KQMonster::speak <issuer> <to> <file> <noun> <verb> <case> <first> <last> [nofade]";
        if !(9..=10).contains(&words.len()) {
            self.note(format!("{at}: {usage} (got {} words); nothing", words.len()));
            // The original handler returns zero from its too-few-words
            // usage path (Q216, including skelking.cs's eight-word line).
            return if words.len() < 9 { "0" } else { "1" }.into();
        }
        let Some(first) = tuple_of(&words[3..8]) else {
            self.note(format!("{at}: {usage}: a number is not a number: '{}'; nothing", words.join(" ")));
            return "1".into();
        };
        if !looks_like_number(&words[8]) {
            self.note(format!("{at}: {usage}: <last> '{}' is not a number; nothing", words[8]));
            return "1".into();
        }
        // Rule 6: `nofade` only as the 10th word, exactly.
        let nofade = words.get(9).is_some_and(|w| w == "nofade");
        if words.len() == 10 && !nofade {
            self.note(format!("{at}: 10th word '{}' is not 'nofade': ignored", words[9]));
        }
        let Some(issuer) = self.monster_name(&words[1]) else {
            self.note(format!("{at}: console: '{}' is not KQMonster; nothing (rule 6)", words[1]));
            return "1".into();
        };
        // Rule 8: Connor or the partner while either is in its talk state.
        if self.speak_ignored(&issuer) {
            self.talk_note(format!("{at}: KQMonster::speak {issuer}: ignored: {issuer} or the conversation's partner is in a talk state (talking.md rule 8)"));
            return "0".into();
        }
        let last_word = number_value(&words[8]) as i64 as u8;
        let last = if last_word == 0 {
            match self.talk.book.last_of_run(first) {
                Some(l) => l,
                None => {
                    self.note(format!("{at}: <last> 0 and line {first} is not in its message file: tried as one line (it will be dropped)"));
                    first.seq
                }
            }
        } else {
            last_word
        };
        let s = Speak { issuer: issuer.clone(), first, last, nofade };
        let to = &words[2];
        let head = format!("{at}: KQMonster::speak {issuer} to {to}: {first}…{last}{}", if last_word == 0 { " (<last> 0)" } else { "" });
        let now = self.now();
        let line = if to.eq_ignore_ascii_case(&issuer) {
            format!("{head}: to itself, no turn; {}", self.talk.queue(&s, now))
        } else {
            match self.object_point(to) {
                None => format!("{head}: no object '{to}': no turn; {}", self.talk.queue(&s, now)),
                Some(_) if issuer == CONNOR && !self.connor_can_turn => {
                    format!("{head}: Connor is not in Wait or Move: no turn; {}", self.talk.queue(&s, now))
                }
                Some(p) if issuer == CONNOR => {
                    use crate::connor_auto::{AutoKind, AutoMove};
                    self.requests.push(Request::ConnorAuto { auto: AutoMove::new(AutoKind::Point, [p[0], p[1]], None), at: at.to_string() });
                    format!("{head}: Connor turns to face {to} at ({:.0}, {:.0}) (rule 7); {}", p[0], p[1], self.talk.queue_later(s, now))
                }
                Some(p) => {
                    // characters.md rule 23 (M4 4d-4): the character turns,
                    // unless noTurn.
                    let turned = match self.character_index(&issuer) {
                        Some(i) => self.anims[i].character.as_mut().unwrap().ask_turn([p[0], p[1]]).to_string(),
                        None => "not a drawn character: nothing turns".to_string(),
                    };
                    self.character_log.push(format!("update {}: {issuer}: speak to {to}: {turned}", self.updates));
                    format!(
                        "{head}: {issuer} turns to face {to} at ({:.0}, {:.0}) (rule 7, Q103 d: always, no state check): {turned}; {}",
                        p[0],
                        p[1],
                        self.talk.queue_later(s, now)
                    )
                }
            }
        };
        self.talk_note(line);
        "0".into()
    }

    /// A line for the current log and `talk.log`.
    fn talk_note(&mut self, line: String) {
        self.talk.log.push(format!("t {:8.3}: {line}", self.now()));
        self.note(line);
    }

    /// `KQMonster::clearSpeak <name>` (rule 15).
    fn clear_speak(&mut self, words: &[String], at: &str) -> String {
        let Some(name) = words.get(1) else {
            self.note(format!("{at}: usage: KQMonster::clearSpeak <name>; nothing"));
            return "1".into();
        };
        let now = self.now();
        self.talk.clear(name, now);
        self.note(format!("{at}: KQMonster::clearSpeak {name} (talk.log)"));
        // conversation.md rule 23: a partner's conversation queue too; the
        // partner to Wait, Connor sent an empty "line finished" (his mouth
        // to rest, his notify group TalkComplete 0 0 0 0 0); his talk state
        // goes on.
        if let Some(line) = self.talk.clear_conv(name, now) {
            let mut notes = vec![line];
            if let Some(i) = self.character_index(name) {
                let a = &mut self.anims[i];
                let who = a.player.name.clone();
                let line = a.character.as_mut().unwrap().set_state(&mut a.player, "Wait", &[], now);
                self.character_note(&who, format!("clearSpeak on a partner: {line} (conversation.md rule 23)"));
                notes.push(format!("{who} to Wait"));
            }
            self.talk.events.push(crate::talk::TalkEvent::Mouth { id: 0, speaker: CONNOR.into(), shape: 0 });
            let data: Vec<String> = vec!["0".into(); 5];
            let recipients = self.notify.get(&CONNOR.to_ascii_lowercase()).cloned().unwrap_or_default();
            for r in &recipients {
                self.queue.send(now, 0.0, r, "TalkComplete", &data, &format!("clearSpeak {name}"));
            }
            notes.push(format!(
                "Connor: an empty line finished: mouth at rest; his notify group gets TalkComplete 0 0 0 0 0: {}",
                if recipients.is_empty() { "nobody".to_string() } else { recipients.join(", ") }
            ));
            self.conversation_note(format!("{at}: KQMonster::clearSpeak {name} on a partner (rule 23): {}; Connor's talk state goes on", notes.join("; ")));
        }
        "0".into()
    }

    /// `KQMonster::testMessage f n v c [s] f n v c [s]` (rule 14): 0 when
    /// the two tuples are equal, 1 otherwise.
    fn test_message(&mut self, words: &[String], at: &str) -> String {
        let n = match words.len() {
            9 => 4,
            11 => 5,
            k => {
                self.note(format!(
                    "{at}: usage: KQMonster::testMessage f n v c f n v c; usage: KQMonster::testMessage f n v c s f n v c s (got {k} words); 1"
                ));
                return "1".into();
            }
        };
        let pad = |w: &[String]| -> Vec<String> { w.iter().cloned().chain((n == 4).then(|| "0".to_string())).collect() };
        let (a, b) = (tuple_of(&pad(&words[1..1 + n])), tuple_of(&pad(&words[1 + n..])));
        let equal = a.is_some() && a == b;
        let show = |t: Option<Tuple>| {
            t.map_or("(not numbers)".to_string(), |t| if n == 4 { format!("{} {} {} {}", t.file, t.noun, t.verb, t.case) } else { t.to_string() })
        };
        self.talk_note(format!("{at}: testMessage {} vs {}: {}", show(a), show(b), if equal { "equal: 0" } else { "different: 1" }));
        if equal { "0" } else { "1" }.into()
    }

    /// `KQMonster::stateChangeNotify <recipient> <issuer>` and
    /// `clearStateChangeNotify` (rule 13).
    fn state_change_notify(&mut self, words: &[String], at: &str) -> String {
        let [_, recipient, issuer] = words else {
            self.note(format!("{at}: usage: {} <recipient> <issuer>; nothing", words[0]));
            return "1".into();
        };
        let listen = words[0] == "KQMonster::stateChangeNotify";
        if issuer.eq_ignore_ascii_case(CONNOR) && self.requests.iter().any(|request| {
            matches!(request, Request::ConnorWeaponMode(_) | Request::ConnorStateWatch { .. })
        }) {
            self.requests.push(Request::ConnorStateWatch {
                recipient: recipient.clone(), listen, at: at.to_string(),
            });
        } else {
            self.change_state_watch(recipient, issuer, listen, at);
        }
        "0".into()
    }

    /// Who hears Connor's state changes now.
    pub(crate) fn connor_listeners(&self) -> Vec<String> {
        self.notify.get(&CONNOR.to_ascii_lowercase()).cloned().unwrap_or_default()
    }

    pub fn change_state_watch(&mut self, recipient: &str, issuer: &str, listen: bool, at: &str) {
        let list = self.notify.entry(issuer.to_ascii_lowercase()).or_default();
        let line = if listen {
            if list.iter().any(|r| r.eq_ignore_ascii_case(recipient)) {
                format!("{recipient} already hears {issuer}")
            } else {
                list.push(recipient.to_string());
                format!("{recipient} now hears {issuer}'s TalkComplete and StateChange")
            }
        } else {
            let before = list.len();
            list.retain(|r| !r.eq_ignore_ascii_case(recipient));
            if list.len() < before {
                format!("{recipient} no longer hears {issuer}")
            } else {
                format!("{recipient} did not hear {issuer}; nothing")
            }
        };
        let command = if listen { "stateChangeNotify" } else { "clearStateChangeNotify" };
        self.talk_note(format!("{at}: KQMonster::{command}: {line}"));
    }

    /// `characters.md` rules 15-16 (Q156): every character whose state
    /// number changed since the last look sends `StateChange <who> <old>
    /// <new>` to each recipient registered for it, through the queue with
    /// no delay. Connor's number comes from the caller. Rule 16a (Q163):
    /// "no state" is 0, every
    /// character starts in it, and leaving it is sent with `$4` = 0, also
    /// when the first look already finds a real state (killed or started
    /// before it); a change to it is not sent (we never make one).
    pub fn state_changes(&mut self) {
        self.observe_connor_state();
        let mut now = Vec::new();
        for a in &self.anims {
            if let Some(c) = a.character.as_deref().filter(|_| !a.gone) {
                now.push((a.player.name.clone(), c.state.number()));
            }
        }
        for (who, number) in now {
            self.observe_state(&who, number, Some(0));
        }
    }

    /// Observe the owner after a movement step, before an end cue can
    /// register a listener for the next owner.
    pub fn observe_connor_state(&mut self) {
        if let Some(number) = self.connor_state {
            self.observe_state(CONNOR, Some(number), None);
        }
    }

    fn observe_state(&mut self, who: &str, number: Option<u32>, initial: Option<u32>) {
        let key = who.to_ascii_lowercase();
        let Some(new) = number else {
            self.state_seen.insert(key, 0);
            return;
        };
        let seen = self.state_seen.insert(key.clone(), new);
        let Some(old) = seen.or(initial).filter(|&o| o != new) else { return; };
        let recipients = self.notify.get(&key).cloned().unwrap_or_default();
        if recipients.is_empty() { return; }
        let at = format!("{who}'s state change");
        let data = [who.to_string(), old.to_string(), new.to_string()];
        let now = self.now();
        for r in &recipients {
            self.queue.send(now, 0.0, r, "StateChange", &data, &at);
        }
        self.note(format!("{who}: state {old} -> {new}: StateChange to {} (characters.md rule 15)", recipients.join(", ")));
    }

    /// Connor's built-in remarks (`talking.md` rule 19): one line through
    /// his queue, without turning. Returns a line for the log.
    pub fn connor_remark(&mut self, t: Tuple, what: &str) -> String {
        let s = Speak { issuer: CONNOR.to_string(), first: t, last: t.seq, nofade: false };
        let line = self.talk.queue(&s, self.now());
        format!("Connor's \"{what}\" remark {t}: {line}")
    }

    /// A chest's `Take…` / `Empty…` remark (`talking.md` rule 19,
    /// `chests.md` rules 8-10): its six numbers are the tuple and the last
    /// sequence (`End`, 0: the run). Connor turns to the chest first
    /// unless it has `doNotPointAt`, then the 0.5 s wait; the turn and the
    /// wait go together and don't depend on his state (Q103 e: any state,
    /// unlike `speak`); with `doNotPointAt` queued at once.
    fn chest_remark(&mut self, c: &ActiveChest, r: crate::chest::Remark) -> String {
        let [f, n, v, k, q, end] = r.0;
        let first = Tuple::new(f as u16, n as u8, v as u8, k as u8, q as u8);
        let last = if end == 0 { self.talk.book.last_of_run(first).unwrap_or(first.seq) } else { end as u8 };
        let s = Speak { issuer: CONNOR.to_string(), first, last, nofade: false };
        let now = self.now();
        let at = c.chest.placement().position;
        let line = if c.do_not_point_at {
            format!("doNotPointAt: no turn; {}", self.talk.queue(&s, now))
        } else {
            use crate::connor_auto::{AutoKind, AutoMove};
            let why = format!("chest {} remark", c.chest.name);
            self.requests.push(Request::ConnorAuto { auto: AutoMove::new(AutoKind::Point, [at[0], at[1]], None), at: why });
            let state = if self.connor_can_turn { "Wait or Move" } else { "not Wait or Move" };
            format!("Connor ({state}) turns to face the chest at ({:.0}, {:.0}) (any state, Q103 e); {}", at[0], at[1], self.talk.queue_later(s, now))
        };
        format!("{first}…{last}: {line}")
    }

    /// Lines for `talk.log` since the last call.
    pub fn take_talk_log(&mut self) -> Vec<String> {
        std::mem::take(&mut self.talk.log)
    }
}

impl Active {
    /// Runs `script` with `args` (`$1`, `$2`, ...) at once, as a script
    /// line naming it would (M6 6e-4b: a portal's `exitScript` with its
    /// name and `Exit`, `world-change.md` rule 20.4). False if the world
    /// has no such script.
    pub fn run_script(&mut self, script: &str, args: &[String]) -> bool {
        let file = if script.contains('.') { script.to_string() } else { format!("{script}.cs") };
        if ScriptHost::read(&self.world, &file).is_none() {
            self.world.note(format!("script {file} {}: no such script in this world; nothing", args.join(" ")));
            return false;
        }
        self.world.note(format!("script {file} {}", args.join(" ")));
        self.call_script(&file, args);
        true
    }

    /// A test option (`--command`, viewer): one script command, its words
    /// split at spaces (no variables, no quotes), run as if a script did.
    /// Returns its result, or `None` for a command the world doesn't know.
    pub fn test_command(&mut self, line: &str, at: &str) -> Option<String> {
        let words = self.command_words(line, at)?;
        ScriptHost::world_command(&mut self.world, &words, at)
    }

    /// The interactive viewer must complete side effects before returning
    /// to the player. Raw host probes above can inspect the emitted values.
    pub fn console_command(&mut self, line: &str, at: &str) -> Option<String> {
        let words = self.command_words(line, at)?;
        let result = self.scripts.console_world_command(&words, &mut self.world, at);
        self.finish_item_events();
        result
    }

    fn command_words(&mut self, line: &str, at: &str) -> Option<Vec<String>> {
        let words: Vec<String> = line.split_whitespace().map(str::to_string).collect();
        if words.is_empty() {
            return None;
        }
        self.world.note(format!("{at}: {line}"));
        Some(words)
    }
}

impl ScriptHost for WorldState {
    fn variables_changed(&mut self, vars: &Vars) {
        self.swamp_power = crate::tile_objects::SwampPower::from_vars(vars);
    }
    fn read(&self, name: &str) -> Option<Vec<u8>> {
        let base = name.rsplit(['/', '\\']).next().unwrap_or(name).to_ascii_lowercase();
        self.sources.get(&base).cloned()
    }

    fn world_command(&mut self, words: &[String], at: &str) -> Option<String> {
        match words[0].as_str() {
            "killGame" => {
                self.presentations.push_back(crate::credits::Presentation::EndGame);
                Some("0".into())
            }
            "playAvi" if words.len() == 2 => {
                self.presentations
                    .push_back(crate::credits::Presentation::Movie(words[1].clone()));
                Some("0".into())
            }
            command if command.eq_ignore_ascii_case("stopHelp") => {
                self.help_prompts.stop_help();
                self.note(format!("{at}: stopHelp set Connor startHelp to 127"));
                Some("0".into())
            }
            "checkSave" => {
                let result = u8::from(self.saved_this_session).to_string();
                self.note(format!("{at}: checkSave -> {result}"));
                Some(result)
            }
            "doPopup" => {
                let Some(case) = words.get(1).and_then(|n| n.parse().ok()) else {
                    self.note(format!("{at}: doPopup requires a message case"));
                    return Some("1".into());
                };
                let now = self.now() as f32;
                self.help_prompts.script_at(now, case);
                self.note(format!("{at}: requested starting help, 500.MSG case {case}"));
                Some("0".into())
            }
            "doCredits" => {
                if words.len() != 1 {
                    self.note(format!("{at}: usage: doCredits (no arguments)"));
                    return Some("1".into());
                }
                self.presentations.push_back(crate::credits::Presentation::Credits);
                Some("0".into())
            }
            "sendEvent" => Some(self.send_event(words, at)),
            "KQObject::collisionType" => Some(self.collision_type(words, at)),
            "KQObject::collision" => Some(self.collision_mask(words, at)),
            "KQConner::setRun" => Some(self.set_run(words, at)),
            "KQConner::setLevel" => Some(self.set_level(words, at)),
            "KQConner::reduceHealth" => Some(self.reduce_health(words, at)),
            "KQConner::inTrap" => Some(self.saved_trap_command(words, at, false)),
            "KQConner::removeFromTrap" => Some(self.saved_trap_command(words, at, true)),
            "KQMonster::preSpecial" => Some(self.pre_special(words, at)),
            "KQConner::setRelDamage" => {
                let fraction = words.get(1).filter(|s| looks_like_number(s)).map(|s| number_value(s));
                let (Some(fraction), Some(connor)) = (fraction, self.connor_stats) else {
                    self.note(format!("{at}: setRelDamage requires a fraction and Connor's level"));
                    return Some("1".into());
                };
                let damage = (fraction * 10.0 * connor.level as f64) as i64;
                self.vars_out.push(("CurRelDamage".into(), damage.saturating_neg().to_string()));
                self.vars_out.push(("CurRelHealth".into(), damage.to_string()));
                Some("0".into())
            }
            c if c.starts_with("KQConner::setRope") => self.rope_command(words, at),
            "KQConner::getDoMode" => {
                // pushing.md "Words used here": the hand mode, sword 0, bow
                // 1, empty hands 4 (the game's help text); ranged-weapons.md
                // rule 1 (M5 5f-3).
                let mode = self.weapon_mode.number();
                self.note(format!("{at}: KQConner::getDoMode: {mode} ({:?} ready)", self.weapon_ready));
                Some(mode.to_string())
            }
            "KQConner::setDoMode" => {
                let Some(mode) = words.get(1).and_then(|w| w.parse::<i64>().ok()).map(crate::weapons::WeaponMode::from_raw) else {
                    self.note(format!("{at}: usage: KQConner::setDoMode <number> [movement]; nothing"));
                    return Some("1".into());
                };
                let ask = words.get(2).map_or(crate::weapons::Ask::Script(mode), |movement|
                    crate::weapons::Ask::ScriptMovement { mode, movement: movement.clone() });
                self.requests.push(Request::ConnorWeaponMode(crate::weapons::Request {
                    ask, how: format!("{at}: setDoMode {}", mode.number()),
                }));
                Some("0".into())
            }
            "KQConner::helmetize" => {
                let [_, short, long] = words else {
                    self.note(format!("{at}: usage: KQConner::helmetize <hand-list> <ranged-list>"));
                    return Some("1".into());
                };
                self.helmetize(short, long, at);
                Some("0".into())
            }
            "KQConner::JumpDir" => Some(self.jump_dir(at)),
            "KQConner::endJump" => Some(self.end_jump(at)),
            "KQCamera::setRange" => Some(self.set_range(words, at)),
            "KQCamera::setHeight2" => Some(self.set_camera_height2(words, at)),
            "KQCamera::setHeight" => Some(self.set_camera_height(words, at)),
            "KQCamera::shake" => Some(self.camera_shake(words, at)),
            "KQCamera::addCamLoc" | "KQCamera::flyToCamLoc" | "KQCamera::cutToCamLoc" => Some(self.cam_loc(words, at)),
            "KQMonster::inventory" | "give" => Some(self.make_item(words, at)),
            "KQMonster::checkInventory" => Some(self.check_inventory(words, at)),
            "KQMonster::dropItem" => Some(self.drop_item(words, at)),
            "getConInventory" => Some(self.get_con_inventory(at)),
            "exist" => Some(self.exist(words, at)),
            "matchHeights" => {
                let values: Option<Vec<i32>> = words[1..].iter().map(|w| w.parse().ok()).collect();
                let Some([x0, y0, x1, y1, frames]) = values.as_deref() else {
                    self.note(format!("{at}: expected matchHeights minX minY maxX maxY frames"));
                    return Some("1".into());
                };
                let op = kq8_data::terrain::HeightMatch {
                    rect: [*x0, *y0, *x1, *y1], frames: (*frames).max(0) as u32, elapsed: 0,
                };
                if !op.valid() { return Some("1".into()); }
                if self.terrain_changes.heights.iter().any(|m| m.rect == op.rect && m.elapsed == m.frames) {
                    return Some("0".into());
                }
                if self.terrain_changes.heights.iter().filter(|m| m.elapsed < m.frames).count() >= 32 {
                    self.note(format!("{at}: 32 height changes already running"));
                    return Some("1".into());
                }
                self.note(format!("{at}: matchHeights {:?} over {} updates", op.rect, op.frames));
                self.terrain_changes.heights.push(op);
                Some("0".into())
            }
            "terAnimSwitch" => {
                match words {
                    [_, name, tail @ ..] if tail.len() <= 1 => {
                        let repeat = tail.first().map(|v| number_value(v) != 0.0);
                        self.terrain_changes.record_switch(name, repeat);
                        self.requests.push(Request::TerrainCycle {
                            animator: name.clone(),
                            repeat,
                            at: at.to_string(),
                        });
                        Some("0".into())
                    }
                    _ => {
                        self.note(format!("{at}: usage: terAnimSwitch <animator> [repeatFlag]"));
                        Some("1".into())
                    }
                }
            }
            "setHaze" => {
                // object-lighting.md rule 33a (Q161): always 0.
                match words {
                    [_, n] => {
                        let haze = number_value(n) as f32;
                        self.note(format!("{at}: setHaze {n}: haze {haze:.0}, visible {:.0}: handed to the viewer (object-lighting.md rule 33a)", 1.5 * haze));
                        self.requests.push(Request::SetHaze { haze, at: at.to_string() });
                    }
                    _ => self.note(format!("{at}: usage: setHaze hazeVal; nothing changes")),
                }
                Some("0".into())
            }
            "KQObject::setAccepts" => Some(self.set_accepts(words, at)),
            "getEndLoop" => Some(self.get_end_loop(words, at)),
            "setDeleteWhenDone" => Some(self.set_delete_when_done(words, at)),
            "KQMonster::setState" => Some(self.set_state(words, at)),
            "KQMonster::add" => Some(self.add_monster(words, at)),
            "setCombatLevel" => Some(self.set_combat_level(words, at)),
            "KQMonster::setHome" => Some(self.set_home(words, at)),
            "KQObject::getLoc" | "getLoc" | "getloc" => Some(self.get_loc(words, at)),
            "random" => Some(self.random(words, at)),
            "loadObject" => Some(self.load_object(words, at)),
            "KQObject::tossItems" => Some(self.toss_items(words, at)),
            "checkDistance" => Some(self.check_distance(words, at)),
            "KQMonster::goHome" | "KQMonster::setAlarmRadius" | "KQMonster::setChaseRadius" | "KQMonster::setHomeRadius" => Some(self.monster_ai_command(words, at)),
            "makeTranslucent" => Some(self.make_translucent(words, at)),
            "KQObject::setFootStepSound" => {
                let (Some(name), Some(value)) = (words.get(1), words.get(2)) else {
                    self.note(format!("{at}: usage: KQObject::setFootStepSound object type"));
                    return Some("1".into());
                };
                let key = name.to_ascii_lowercase();
                if !self.known.contains(&key) {
                    self.note(format!("{at}: KQObject::setFootStepSound: unknown object '{name}'"));
                    return Some("1".into());
                }
                let value = number_value(value) as i64;
                self.footstep_types.insert(key, value);
                self.note(format!("{at}: KQObject::setFootStepSound {name} {value} (sound.md rule 39)"));
                Some("0".into())
            }
            "useAlternateLightmap" => {
                let [_, name, value] = words else {
                    self.note(format!("{at}: usage: useAlternateLightmap <interior> <0|1>"));
                    return Some("1".into());
                };
                if !matches!(value.as_str(), "0" | "1") {
                    self.note(format!("{at}: useAlternateLightmap: expected 0 or 1; nothing changed"));
                    return Some("1".into());
                }
                let Some(mode) = self.interior_lighting.get_mut(&name.to_ascii_lowercase()) else {
                    self.note(format!("{at}: useAlternateLightmap: no loaded interior named {name}"));
                    return Some("1".into());
                };
                let changed = *mode != (value == "1");
                *mode = value == "1";
                self.note(format!("{at}: useAlternateLightmap {name} {value}: {} (object-lighting.md rule 12)", if changed { "choice changed" } else { "already selected" }));
                Some("0".into())
            }
            "allowShadows" => {
                self.shadows_allowed = words.get(1).is_some_and(|v| number_value(v) != 0.0);
                self.note(format!("{at}: allowShadows {}", u8::from(self.shadows_allowed)));
                Some("0".into())
            }
            "KQObject::setUseGravity" | "KQMonster::setMonUseGravity" | "KQMonster::setCanTurn" | "KQMonster::changeAnmFile" => {
                Some(self.character_switch(words, at))
            }
            "move" => Some(self.move_command(words, at)),
            "setCurrentTime" => {
                let result=match words { [_,time]=>time.parse::<f32>().map_err(|_|"invalid simulation time".to_string()).and_then(|t|self.set_current_time(t)), _=>Err("usage: setCurrentTime seconds".into()) };
                Some(match result {Ok(())=>"0".into(),Err(error)=>{self.note(format!("{at}: {error}"));"1".into()}})
            }
            "tileExit" | "deadHallTeleport" => Some(self.tile_command(words, at)),
            "KQMonster::setReactPercent" | "KQMonster::setSpecialReact" => Some(self.react_command(words, at)),
            "KQConner::setRequiredWeaponMode" => Some(self.required_weapon_mode_command(words, at)),
            "KQConner::addImmunity" => {
                if let [_, bits] = words {
                    if let Ok(bits) = bits.parse::<i64>() {
                        self.terrain_hazards.add_immune(bits);
                        self.note(format!("{at}: addImmunity {bits}: terrain immunity {:#06x} (terrain-hazards.md rule 8)", self.terrain_hazards.immunity));
                    } else {
                        self.note(format!("{at}: usage: KQConner::addImmune <decimal integer>"));
                    }
                } else {
                    // The original usage text misspells the registered name.
                    self.note(format!("{at}: usage: KQConner::addImmune <decimal integer>"));
                }
                Some("0".into())
            }
            "invClick" => Some(self.inv_click(words, at)),
            "KQObject::lightOnFire" => Some(self.light_on_fire(words, at)),
            "KQCamera::setCamRelConner" | "KQCamera::setCamRelObj" => Some(self.cam_rel(words, at)),
            "KQMonster::walkSlope" => Some(self.walk_slope(words, at)),
            "KQCamera::follow" => Some(self.camera_follow(words, at)),
            "handsOff" => Some(self.hands_off(words, at)),
            "setLowerGui" | "setUpperGui" | "setMapGui" | "getGuiStatus" => Some(self.gui_command(words, at)),
            "KQMap::activate" | "KQMap::deactivate" | "KQMap::stopLoc" | "KQMap::useFog" | "KQMap::setFogRadius" | "addMapIcon" | "removeMapIcon" => Some(self.map_command(words, at)),
            "onTeleport" | "offTeleport" | "earnTeleport" | "teleportersEarned" => Some(self.teleport_command(words, at)),
            "KQConner::pay" => Some(self.pay(words, at)),
            "conClickItem" => Some(self.con_click_item(words, at)),
            "goldCoinPersists" => Some(self.gold_coin_persists(words, at)),
            "setConnorFlag" => Some(self.set_connor_flag(words, at)),
            "getConnorFlag" => Some(match &words[1..] {
                [flag] if self.connor_flags.get(flag).copied().unwrap_or(false) => "1".into(),
                _ => "0".into(),
            }),
            "KQObject::dither" => Some(self.dither(words, at)),
            "KQObject::changeBmp" => Some(self.change_bmp(words, at)),
            "KQConner::checkInvisible" => {
                let v = u8::from(self.connor_invisible());
                self.note(format!("{at}: KQConner::checkInvisible: {v} (potions.md rule 28)"));
                Some(v.to_string())
            }
            "setThirdPerson" => Some(self.set_third_person(words, at)),
            "setFirstPerson" => Some(self.set_first_person(words, at)),
            "KQConner::walkTo" | "KQConner::runTo" | "pointAndCue" => Some(self.connor_auto(words, at)),
            "walkExit" => {
                self.note(format!("{at}: walkExit: a scripted walk ends now, with its cue (anim-scripts.md rule 24)"));
                self.requests.push(Request::WalkExit { at: at.to_string() });
                Some("0".into())
            }
            "loadKQ" => Some(self.load_kq(words, at)),
            "loadAnim" => Some(self.load_anim(words, at)),
            "pauseAnim" | "setAnimPos" => Some(self.anim_pos(words, at)),
            "setActiveCamera" => Some(self.set_active_camera(words, at)),
            "makeActive" => Some(self.make_active(words, at)),
            "KQSound::play" => Some(self.play_sound(words, at)),
            "KQMusic::push" | "KQMusic::pop" | "KQMusic::play" | "KQMusic::create" | "KQMusic::delete" => {
                Some(self.music_command(words, at))
            }
            "deleteObject" => Some(self.delete_objects(words, at)),
            "KQMonster::speak" => Some(self.speak(words, at)),
            "KQConner::conversation" => Some(self.conversation_command(words, at)),
            "KQMonster::clearSpeak" => Some(self.clear_speak(words, at)),
            "KQMonster::testMessage" => Some(self.test_message(words, at)),
            "KQMonster::stateChangeNotify" | "KQMonster::clearStateChangeNotify" | "KQMonster::clearstateChangeNotify" => Some(self.state_change_notify(words, at)),
            "KQObject::setScript" => Some(self.set_script(words, at)),
            "KQObject::setGroupsActive3D" | "KQObject::setGroupsActive3DFar" => Some(self.set_distance_groups(words, at)),
            "KQObject::setDontLook" | "KQObject::setHidden" => Some(self.item_change(words, at)),
            _ => None,
        }
    }

    fn log(&mut self, line: String) {
        self.note(line);
    }

    fn take_vars(&mut self) -> Vec<(String, String)> {
        std::mem::take(&mut self.vars_out)
    }

    fn take_calls(&mut self) -> Vec<(String, Vec<String>)> {
        std::mem::take(&mut self.calls_out)
    }

    fn take_continuations(&mut self) -> Vec<u64> {
        std::mem::take(&mut self.item_registration_requests)
    }

    fn resume_continuation(&mut self, token: u64) -> Option<(String, Vec<String>)> {
        self.resume_item_registration(token)
    }

    fn call_returned(&mut self, script: &str, args: &[String]) {
        if args.get(1).is_some_and(|a| a == "Init") {
            if let Some(i) = args.first().and_then(|name| self.trap_index(name)) {
                if self.traps[i].settings.script.as_deref().is_some_and(|s| s.eq_ignore_ascii_case(script)) {
                    self.queue_trap_lookup(i, "runtime trap Init");
                }
            }
        }
    }

    fn event_done(&mut self) {
        if self.item_event_depth == 0 && self.pending_item_deletions.is_empty() {
            self.deleted_this_event.clear();
            self.deleted_placements_this_event.clear();
        }
    }
}

/// The scripts and the world they act on.
pub struct Active {
    pub scripts: Scripts,
    pub world: WorldState,
    river_dip: Option<RiverDip>,
}

struct RiverDip {
    control: String,
    item: String,
    rusted_kind: &'static str,
    feet: [f32; 3],
    phase: RiverPhase,
}

enum RiverPhase {
    WaitingForSpeech,
    Preparing { at: f64 },
    Playing { convert_at: f64, entered: bool, converted: bool },
}

impl Active {
    /// `vars`: the variables the start-up scripts left; `sources`: every
    /// `.cs` of the world (name, bytes); `known`: every loaded object's
    /// name.
    pub fn new(
        vars: Vars,
        doors: Vec<ActiveDoor>,
        clickables: Vec<Clickable>,
        known: impl IntoIterator<Item = String>,
        sources: impl IntoIterator<Item = (String, Vec<u8>)>,
    ) -> Self {
        let mut known: BTreeSet<String> = known.into_iter().map(|n| n.to_ascii_lowercase()).collect();
        known.extend(doors.iter().map(|d| d.door.name.to_ascii_lowercase()));
        known.extend(clickables.iter().map(|c| c.name.to_ascii_lowercase()));
        let sources = sources.into_iter().map(|(n, b)| (n.to_ascii_lowercase(), b)).collect();
        let swamp_power = crate::tile_objects::SwampPower::from_vars(&vars);
        let mut active = Active {
            scripts: Scripts::new(vars),
            river_dip: None,
            world: WorldState {
                doors: Vec::new(),
                chests: Vec::new(),
                objects: Vec::new(),
                anims: Vec::new(),
                traps: Vec::new(),
                placed_in_trap: Vec::new(),
                prop_colliders: BTreeMap::new(),
                placed_props_in_trap: Vec::new(),
                pending_item_deletions: Vec::new(),
                item_event_depth: 0,
                item_registrations: BTreeMap::new(),
                item_registration_requests: Vec::new(),
                next_item_registration: 0,
                item_reference: [0.; 3],
                item_visible_distance: 30_000.,
                item_always_near: BTreeSet::new(),
                item_collider_states: BTreeMap::new(),
                clickables: Vec::new(),
                buildings: Vec::new(),
                retained_building_types: BTreeMap::new(),
                interior_lighting: BTreeMap::new(),
                known,
                sources,
                contact_scripts: BTreeMap::new(),
                queue: EventQueue::default(),
                updates: 0,
                simulation_time: 0.,
                terrain_changes: Default::default(),
                log: Vec::new(),
                trap_log: Vec::new(),
                in_trap: false,
                requests: Vec::new(),
                help_prompts: Default::default(),
                saved_this_session: false,
                presentations: Default::default(),
                items: Items::default(),
                item_log: Vec::new(),
                sounds: Vec::new(),
                music: Vec::new(),
                heights: None,
                vars_out: Vec::new(),
                accepts: BTreeMap::new(),
                end_loop_listeners: BTreeMap::new(),
                end_loop_listener_ids: BTreeMap::new(),
                pending_end_loop_listeners: BTreeMap::new(),
                connor_script_list: None,
                deleted: BTreeSet::new(),
                switched_off: BTreeSet::new(),
                standing_props_registered: false,
                connor_stats: None,
                terrain_hazards: Default::default(),
                connor_stats_events: 0,
                gui_orders: Vec::new(),
                potions: Vec::new(),
                status_icons: Default::default(),
                rope: Default::default(),
                connor_on_rope: false,
                connor_roping: false,
                rope_first_person_lock: false,
                resume_after_rope: false,
                rope_log: Vec::new(),
                map: None,
                map_marks: Default::default(),
                map_view: Default::default(),
                other_maps: BTreeMap::new(),
                map_item: None,
                map_log: Vec::new(),
                portals: BTreeMap::new(),
                hazers: Vec::new(),
                push_tiles: None,
                connor_portal: None,
                portal_files: BTreeMap::new(),
                connor_in_temple4: false,
                connor_flags: BTreeMap::new(),
                connor_hands_off: false,
                connor_translucency: None,
                shadows_allowed: true,
                connor_hidden_logged: None,
                reveal_objects: Vec::new(),
                pickup_experience: Vec::new(),
                reveal_calls: Vec::new(),
                dithered: BTreeMap::new(),
                bmp_swaps: BTreeMap::new(),
                swamp_tiles: BTreeMap::new(),
                lava_tiles: BTreeMap::new(),
                swamp_power,
                solved_tile3: false,
                object_projectiles: BTreeMap::new(),
                footstep_types: BTreeMap::new(),
                item_voices: Vec::new(),
                hand: None,
                gold_persists: false,
                scroll_remark_at: None,
                stats: BTreeMap::new(),
                persistent_stat_objects: BTreeSet::new(),
                object_hit_kinds: BTreeMap::new(),
                object_stat_defaults: BTreeMap::new(),
                plain_hidden: BTreeMap::new(),
                group_masks: BTreeMap::new(),
                dormant: BTreeMap::new(),
                came_in: Vec::new(),
                object_copies: Vec::new(),
                start_states: BTreeMap::new(),
                prop_placements: BTreeMap::new(),
                deleted_this_event: BTreeSet::new(),
                deleted_placements_this_event: BTreeMap::new(),
                loading: BTreeSet::new(),
                held_for_load: Vec::new(),
                deferred_character_states: Vec::new(),
                calls_out: Vec::new(),
                templates: BTreeMap::new(),
                monster_templates: BTreeMap::new(),
                spawned_monsters: BTreeMap::new(),
                script_shapes: BTreeMap::new(),
                first_person: false,
                camera_at: None,
                camera_world: String::new(),
                first_person_locked: false,
                was_first_person: false,
                scripted_first_person_pair: false,
                connor_jump: None,
                talk: Talk::default(),
                notify: BTreeMap::new(),
                connor_state: None,
                state_seen: BTreeMap::new(),
                script_rng: crate::emitter::Rng::new(0x5C41_9700),
                connor_can_turn: false,
                connor_at: None,
                connor_heading: 0.0,
                connor_react: (None, None),
                required_weapon_mode: (-1, None),
                on_fire: BTreeSet::new(),
                monsters: Vec::new(),
                dormant_monsters: Vec::new(),
                characters_in_range: BTreeSet::new(),
                characters_solid: BTreeSet::new(),
                character_colliders: Vec::new(),
                character_log: Vec::new(),
                fight_log: Vec::new(),
                active_list: Vec::new(),
                max_monsters: crate::character_ai::DEFAULT_MAX_MONSTERS,
                connor_move_key: false,
                connor_back_key: false,
                connor_fight: None,
                connor_dying: false,
                pending_combat_death: None,
                connor_wait_retains_stop: true,
                connor_death_entered: false,
                connor_last_hit: None,
                scripted_death: Default::default(),
                fight_rng: crate::emitter::Rng::new(0x5EED_F1647),
                combat_speech_deadline: 0.0,
                weapon_ready: None,
                weapon_mode: crate::weapons::WeaponMode::None,
                last_away_ranged: false,
                weapon_requests: Vec::new(),
                connor_projectile: None,
                connor_shoot_offset: [0.0; 3],
                weapon_swapped: false,
                combat_level: 1.0,
                ai_off: false,
                god_mode: false,
                corpses: Vec::new(),
                die_calls: Vec::new(),
                immune_calls: Vec::new(),
                projectile_calls: Vec::new(),
                projectile_caller: None,
                hammer_calls: Vec::new(),
                hammers_back: Vec::new(),
                flights: Vec::new(),
                laid_checks: Vec::new(),
                new_inv_item: None,
                projectiles: Default::default(),
                bolts: Vec::new(),
                bolt_effect_spawns: Vec::new(),
                weeper_drains: Vec::new(),
                weeper_links: Default::default(),
                bolts_shot: 0,
                connor_was: None,
                conv_infos: Vec::new(),
                conversation: None,
                connor_leave: None,
                conversation_log: Vec::new(),
                connor_gestures: Vec::new(),
            },
        };
        for door in doors { active.world.register_loaded_door(door); }
        for clickable in clickables { active.world.register_loaded_clickable(clickable); }
        active.world.register_event_receiver(MUSIC_TARGET);
        active
    }

    /// Adds the world's chests (before [`Active::start`]).
    pub fn add_chests(&mut self, chests: impl IntoIterator<Item = ActiveChest>) {
        for c in chests {
            self.world.register_loaded_chest(c);
        }
    }

    /// Adds the buildings (before [`Active::start`]), in the order the
    /// caller's [`ClickWalls`] uses.
    pub fn add_buildings(&mut self, buildings: impl IntoIterator<Item = ActiveBuilding>) {
        for mut b in buildings {
            if let Some(&saved) = self.world.retained_building_types.get(&b.name.to_ascii_lowercase()) {
                b.collision_type = saved;
            }
            self.world.register_event_receiver(&b.name);
            self.world.known.insert(b.name.to_ascii_lowercase());
            self.world.buildings.push(b);
        }
    }

    /// Whether building `i` takes clicks now (bit 0x20, `clicking.md`
    /// rules 3-4; not while its collider is out, `object-lighting.md` rule
    /// 41).
    pub fn clickable_building(&self, i: usize) -> bool {
        self.world.buildings.get(i).is_some_and(|b| b.collision_type & CLICKABLE != 0 && !self.world.is_switched_off(&b.name))
    }

    /// The collider switch (`object-lighting.md` rule 41): `on` = `name`'s
    /// collider is in the collision world. Returns whether it changed.
    pub fn switch_collider(&mut self, name: &str, on: bool) -> bool {
        let key = name.to_ascii_lowercase();
        if on { self.world.switched_off.remove(&key) } else { self.world.switched_off.insert(key) }
    }

    /// Seed the bulk loader's existing items without replaying their contacts.
    /// Ordered initial object registration remains the shared loading contract;
    /// items subsequently created by scripts register inside their command.
    pub fn initialize_item_activity(&mut self, reference: [f32; 3], visible: f32) {
        self.world.item_reference = reference;
        self.world.item_visible_distance = visible;
        let states: Vec<_> = self.world.items.objects.iter().map(|item| {
            let on = self.world.item_activity(&item.name).is_some_and(|(a, _)| a == kq8_data::objects::Activity::Near);
            (item.name.to_ascii_lowercase(), on)
        }).collect();
        for (name, on) in states {
            self.world.item_collider_states.insert(name.clone(), on);
            if on { self.world.switched_off.remove(&name); } else { self.world.switched_off.insert(name); }
        }
    }

    /// A disk-loaded trap has saved names but no live occupants yet. Give
    /// matching saved items their ordinary first collider registration before
    /// Init; far or carried items stay pending until they become active.
    pub fn register_saved_item_contacts(&mut self) -> usize {
        let pending: BTreeSet<_> = self.world.traps.iter().flat_map(|trap| trap.pending_occupants.iter())
            .map(|name| name.to_ascii_lowercase()).collect();
        let names: Vec<_> = self.world.items.objects.iter()
            .filter(|item| pending.contains(&item.name.to_ascii_lowercase()))
            .map(|item| item.name.clone()).collect();
        for name in &names {
            self.world.item_collider_states.insert(name.to_ascii_lowercase(), false);
            self.world.queue_item_registration(name, false);
        }
        self.scripts.finish_host_effects(&mut self.world, "saved item registration", 0);
        self.finish_item_events();
        names.len()
    }

    /// Publish the effective frame's distance inputs, then register stationary
    /// items whose collider changes from off to on. Script-requested reference
    /// and forced-near changes arrive here only when the viewer applies them.
    pub fn sync_item_activity(&mut self, reference: [f32; 3], visible: f32, always_near: impl IntoIterator<Item = String>) {
        self.world.item_reference = reference;
        self.world.item_visible_distance = visible;
        self.world.item_always_near = always_near.into_iter().map(|s| s.to_ascii_lowercase()).collect();
        let states: Vec<_> = self.world.items.objects.iter().map(|item| {
            let on = self.world.item_activity(&item.name).is_some_and(|(a, _)| a == kq8_data::objects::Activity::Near);
            (item.name.clone(), on)
        }).collect();
        for (name, on) in states {
            let key = name.to_ascii_lowercase();
            let was = self.world.item_collider_states.get(&key).copied().unwrap_or(false);
            if on && !was {
                self.world.queue_item_registration(&name, false);
            } else {
                self.world.item_collider_states.insert(key.clone(), on);
                if on { self.world.switched_off.remove(&key); } else { self.world.switched_off.insert(key); }
            }
        }
        self.scripts.finish_host_effects(&mut self.world, "item distance activation", 0);
        self.finish_item_events();
    }

    fn building_index(&self, name: &str) -> Option<usize> {
        self.world.buildings.iter().position(|b| b.name.eq_ignore_ascii_case(name))
    }

    /// A scripted pushable was pushed (`pushing.md` rules 3, 10): its
    /// script runs with `$1` = its name, `$2` = `Push`. Returns `false`
    /// when it is still a pushable afterwards (its script didn't take
    /// control, or it has none): the caller makes its later touches wall
    /// hits ("Do not reproduce").
    pub fn push_call(&mut self, name: &str) -> bool {
        self.push_call_at(name, [0.0, 0.0])
    }

    /// A push with Connor's contact axis. The Hall of Order tiles own a
    /// numbered grid and do not run an ordinary object Push script.
    pub fn push_call_at(&mut self, name: &str, contact_axis: [f32; 2]) -> bool {
        if let Some(tiles) = self.world.push_tiles.as_ref().filter(|tiles|
            tiles.cells.contains_key(&name.to_ascii_lowercase())) {
            if tiles.solved { return false; }
            self.push_tile(name, contact_axis);
            return true;
        }
        // pushing.md rule 11a: a `KQPaddleObject` runs its own push.
        if self.world.clickables.iter().any(|c| !c.gone && c.class.eq_ignore_ascii_case(PADDLE_CLASS) && c.name.eq_ignore_ascii_case(name)) {
            self.paddle_push(name);
            return true;
        }
        self.world.note(format!("{name}: pushed by Connor: its script gets Push (pushing.md rule 3)"));
        if !self.call_named(name, &["Push"]) {
            self.world.note(format!("{name}: no object with a script by that name: Push not called"));
        }
        let still = self.world.collision_type_of(name).is_some_and(|t| t & crate::collide::PUSHABLE != 0);
        if still {
            self.world.note(format!("{name}: still a pushable after its Push call: from now on a wall for Connor (pushing.md \"Do not reproduce\")"));
        }
        !still
    }

    fn push_tile(&mut self, name: &str, contact_axis: [f32; 2]) {
        use crate::push_tile::Direction;
        let Some(direction) = Direction::from_contact(contact_axis) else {
            self.world.note(format!("{name}: KQPushTile push ignored: contact axis {contact_axis:?} is not cardinal"));
            return;
        };
        let Some(result) = self.world.push_tiles.as_mut().and_then(|tiles| tiles.push(name, direction)) else {
            self.world.note(format!("{name}: KQPushTile push ignored: tile grid is unavailable"));
            return;
        };
        for moved in &result.moved {
            let Some(i) = self.world.anim_index(&moved.name) else {
                self.world.note(format!("{}: KQPushTile has no live animation", moved.name));
                continue;
            };
            let player = &mut self.world.anims[i].player;
            match player.play(direction.movement()) {
                Ok(()) => {
                    // A tile's one-pass movement returns to its stopped
                    // pose only after its last frame has displaced it.
                    player.waiting = Some("stop".into());
                    self.world.note(format!("{}: KQPushTile {} -> {}, plays {} then stop",
                        moved.name, moved.from, moved.to, direction.movement()));
                }
                Err(e) => self.world.note(format!("{}: KQPushTile movement failed: {e}", moved.name)),
            }
        }
        let animation = if result.blocked { "trypush" } else { "tempush" };
        self.world.requests.push(Request::ConnorSpecial {
            items: format!("AnimList=tempush.anm,AnimListOn,{animation}"),
            at: format!("{name} (KQPushTile push)"),
        });
        self.world.note(format!("{name}: KQPushTile push {direction:?}: {} tile(s) moved, blocked={}",
            result.moved.len(), result.blocked));
        if result.newly_solved {
            let now = self.world.now();
            self.world.queue.send(now, 0.0, "door03a", "KQCueEvent",
                &["1".into(), "0".into()], "Hall of Order solved");
            self.world.note("Hall of Order solved: Cue 1 sent to door03a");
        }
    }

    /// A `KQPaddleObject`'s push (`pushing.md` rules 11a–11g, Q173): no
    /// `Push` call; at once, in the rule's order, the steps the class
    /// takes, run as the matching script commands: controls and view,
    /// Connor put beside the paddle by his side of it, the camera, the
    /// collision types, his push movement, then `padpush.cs` /
    /// `padpush2.cs` with `$1` = the paddle.
    fn paddle_push(&mut self, name: &str) {
        let Some(paddle) = self.world.live_clickable(name).map(|i| self.world.clickables[i].placement) else { return };
        let at = format!("{name} ({PADDLE_CLASS} push, pushing.md rule 11)");
        let Some(connor) = self.world.connor_at else {
            self.world.note(format!("{at}: Connor's place not known; nothing"));
            return;
        };
        let p = paddle.position;
        let turn = kq8_data::objects::angles_of(paddle.rotation)[2];
        // Rule 11c, plainly ("Do not reproduce"): which side of the line
        // through the paddle along its facing (turn 0 looks along +y);
        // exactly on it is side A.
        let facing = [-turn.sin(), turn.cos()];
        let to = [connor[0] - p[0], connor[1] - p[1]];
        let side_a = facing[0] * to[1] - facing[1] * to[0] >= 0.0;
        // Rule 11d's table: fixed world offsets by side and pedestal pair.
        let west = p[0] < PADDLE_WEST_OF;
        let ((dx, dy), cam_dx, quarter) = match (side_a, west) {
            (true, true) => ((-600.0, -570.0), 2000.0, PADDLE_QUARTER),
            (true, false) => ((600.0, 570.0), -2000.0, PADDLE_QUARTER),
            (false, true) => ((570.0, -510.0), -2000.0, -PADDLE_QUARTER),
            (false, false) => ((-570.0, 510.0), 2000.0, -PADDLE_QUARTER),
        };
        let place = [p[0] + dx, p[1] + dy, p[2]];
        // Rule 11g: the movement by side and `Used`.
        let used = self.scripts.vars.get("DeadCity::Paddle::Used").map_or(0.0, number_value);
        let last = used == 3.0;
        let (movement, script) = match (side_a, last) {
            (true, false) => ("pushccw", "padpush.cs"),
            (true, true) => ("pushoff", "padpush.cs"),
            (false, false) => ("pushcw", "padpush2.cs"),
            (false, true) => ("pushoff2", "padpush2.cs"),
        };
        self.world.note(format!(
            "{at}: Connor at ({:.0}, {:.0}), the paddle at ({:.0}, {:.0}, {:.0}) turned {turn:.3}: side {} (11c), {} pedestal; DeadCity::Paddle::Used {used}: {movement}, then {script} (11g)",
            connor[0],
            connor[1],
            p[0],
            p[1],
            p[2],
            if side_a { "A" } else { "B" },
            if west { "west" } else { "east" }
        ));
        // Rule 11f: the paddle's type to 0x21, every live pedestal's to 0
        // (as `collisionType` takes bits away).
        let mut types = Vec::new();
        if let Some(t) = self.world.collision_type_of(name).filter(|t| t & !PADDLE_TYPE_AFTER != 0) {
            types.push(format!("KQObject::collisionType {name} -{}", t & !PADDLE_TYPE_AFTER));
        }
        for pedestal in PADDLE_PEDESTALS {
            if let Some(t) = self.world.collision_type_of(pedestal).filter(|t| *t != 0) {
                types.push(format!("KQObject::collisionType {pedestal} -{t}"));
            }
        }
        let mut lines = vec![
            // Rule 11b.
            "handsOff 1".to_string(),
            "setThirdPerson".to_string(),
            "KQMonster::setState Connor Wait".to_string(),
            // Rule 11d.
            format!("move Connor 0 {} {} {} 0 0 {}", place[0], place[1], place[2], turn + quarter),
            // Rule 11e (ours: `follow Connor` sets both switches on; in
            // normal play they are on already).
            format!("KQCamera::addCamLoc {} {} {} 1", p[0] + cam_dx, p[1], p[2]),
            format!("KQCamera::cutToCamLoc {} {} {} 0", place[0], place[1], place[2]),
            "KQCamera::follow Connor".to_string(),
        ];
        lines.extend(types);
        // Rule 11g.
        lines.push(format!("KQMonster::setState Connor Special AnimList=padpush.anm,AnimListOn,{movement}"));
        for line in lines {
            let words: Vec<String> = line.split_whitespace().map(str::to_string).collect();
            if ScriptHost::world_command(&mut self.world, &words, &at).is_none() {
                self.world.note(format!("{at}: {line}: not a command this world knows; skipped"));
            }
        }
        self.run_script(script, &[name.to_string()]);
    }

    /// One of Connor's play-once movements ended (`plain` name, e.g.
    /// `push`): his `getEndLoop` listener gets `Cue 300 0 <movement>`
    /// (`clicking.md` rule 21, `anim-scripts.md` rule 16). He has no
    /// script, so no `EndLoop`.
    pub fn connor_movement_ended(&mut self, movement: &str) {
        self.world.report_end("Connor", movement, false);
    }

    /// A scripted turn or walk of Connor ended (`anim-scripts.md` rules
    /// 24–25): `KQCueEvent <c> <d>` to the object the script named.
    pub fn connor_auto_cue(&mut self, cue: &crate::connor_auto::Cue, why: &str) {
        let now = self.world.now();
        let at = format!("Connor's scripted movement ({why})");
        self.world.note(format!("{at}: KQCueEvent {} {} to {}", cue.c, cue.d, cue.who));
        self.world.queue.send(now, 0.0, &cue.who, "KQCueEvent", &[cue.c.clone(), cue.d.clone()], &at);
    }

    /// The objects prepared for a script's `loadKQ` (3k-4): file name,
    /// object name and its script. Their names are not known to the
    /// scripts until loaded.
    pub fn set_dormant(&mut self, files: impl IntoIterator<Item = (String, String, Option<String>)>) {
        for (file, name, script) in files {
            self.world.remove_event_receiver(&name);
            self.world.known.remove(&name.to_ascii_lowercase());
            self.world.dormant.insert(file.to_ascii_lowercase(), (name, script));
        }
    }

    /// Connor's starting stats and level (`Connor.kq`).
    pub fn set_connor_stats(&mut self, c: ConnorStats) {
        self.world.register_event_receiver(CONNOR);
        self.world.connor_stats = Some(c);
    }

    /// Enter a script's accepted Die Now request. The vortex placed Connor
    /// offstage while a separate animated object played his last movement.
    pub fn enter_scripted_death<'a>(&mut self, walker: &mut crate::connor::Walker, mover: &mut crate::connor_mover::Mover,
        loops: &dyn Fn(&str) -> Option<&'a crate::connor::MovementLoop>) {
        use crate::connor::Mode;
        if walker.mode == Mode::ScriptedDie { return; }
        walker.set_mode(Mode::ScriptedDie);
        self.world.enter_connor_death();
        self.complete_connor_death(walker, mover, loops);
    }

    /// Q192: the ordinary final movement end and Die Now share this action.
    pub fn complete_connor_death<'a>(&mut self, walker: &mut crate::connor::Walker, mover: &mut crate::connor_mover::Mover,
        loops: &dyn Fn(&str) -> Option<&'a crate::connor::MovementLoop>) {
        use crate::connor::{Mode, ScriptedDeath};
        if self.world.scripted_death != ScriptedDeath::None { return; }
        let reincarnate = self.scripts.vars.get("KQConner::reincarnate").is_some_and(|v| v.eq_ignore_ascii_case("true") || number_value(v) != 0.);
        if reincarnate {
            if let Some(stats) = &mut self.world.connor_stats {
                stats.stats.0[0] = stats.max_health();
                self.world.connor_stats_events += 1;
            }
            walker.mode = Mode::Free;
            walker.death = None;
            walker.enter_wait(loops);
            self.world.connor_state = Some(crate::character::state_number::WAIT);
            self.world.connor_dying = false;
            self.world.connor_death_entered = false;
            self.world.scripted_death = crate::connor::ScriptedDeath::None;
            return;
        }
        mover.use_gravity = false;
        mover.keep_on_ground = false;
        mover.keep_on_surface = false;
        self.world.connor_dying = true;
        self.world.connor_death_entered = true;
        self.world.scripted_death = crate::connor::ScriptedDeath::HoldUntil(self.world.updates + 45);
    }

    /// Check the owning state at the actual deadline.
    pub fn finish_scripted_death(&mut self, walker: &mut crate::connor::Walker) -> bool {
        use crate::connor::Mode;
        use crate::connor::ScriptedDeath;
        let ScriptedDeath::HoldUntil(due) = self.world.scripted_death else { return false };
        if self.world.updates < due { return false; }
        if !matches!(walker.mode, Mode::ScriptedDie | Mode::CombatDie) {
            self.world.scripted_death = ScriptedDeath::None;
            return false;
        }
        self.world.scripted_death = ScriptedDeath::GameOver;
        self.world.connor_portal = None;
        true
    }

    /// An object's starting stats (its `stats=` line).
    pub fn set_stats(&mut self, name: &str, s: Stats) {
        self.world.stats.insert(name.to_ascii_lowercase(), s);
    }

    /// `KQStatsChangeRequestEvent` (`anim-scripts.md` rule 19,
    /// `clicking.md` rule 24): the five numbers are added. An object other
    /// than Connor whose health drops below 0 gets `Die`.
    fn stats_change(&mut self, e: &Pending, from: &str) {
        let (mut d, problems) = Stats::parse(&e.data);
        // Rule 19: the event's own fourth number is cut to at most 100
        // when read (negative values stay).
        d.0[3] = d.0[3].min(crate::stats::FOURTH_CAP);
        let head = format!("KQStatsChangeRequestEvent {} to {}{from}", e.data.join(" "), e.target);
        for p in problems {
            self.world.note(format!("{head}: {p}"));
        }
        if e.target.eq_ignore_ascii_case("Connor") {
            let Some(c) = self.world.connor_stats.as_mut() else {
                self.world.note(format!("{head}: Connor's stats unknown (no Connor.kq); nothing"));
                return;
            };
            let before = *c;
            // Rule 19: "below 0" is checked right after the adding,
            // before the cap and any level-up heal.
            let dies = {
                let mut t = c.stats;
                t.add(d);
                t.dead()
            };
            let level = c.change(d);
            let after = *c;
            self.world.connor_stats_events += 1;
            self.world.note(format!(
                "{head}: Connor {:?} level {} -> {:?} level {} (health / second / third / fourth / experience){}",
                before.stats.0,
                before.level,
                after.stats.0,
                after.level,
                level.map_or(String::new(), |l| format!("; {l}"))
            ));
            if dies && !self.world.connor_dying {
                let kind = self.world.connor_last_hit.unwrap_or(crate::fight::HitKind::Normal);
                self.world.note(format!("{head}: Connor's health fell below 0 before caps/level processing: requests Die, last hit {} (rules 19–20)", kind.name()));
                self.world.request_connor_death(kind,head);
            }
            return;
        }
        // anim-scripts.md rules 19–20: a combat character owns its
        // current stats in Fight, and dies through its movement controller.
        if let Some(i) = self.world.character_index(&e.target).filter(|&i| {
            self.world.anims[i].character.as_ref().is_some_and(|c| c.fight.is_some())
        }) {
            let (before, after, kind) = {
                let f = self.world.anims[i].character.as_mut().unwrap().fight.as_mut().unwrap();
                let before = f.stats;
                f.stats.add(d);
                (before, f.stats, f.last_kind.unwrap_or(crate::fight::HitKind::Normal))
            };
            self.world.note(format!("{head}: live combat stats {:?} -> {:?}", before.0, after.0));
            if after.dead() {
                self.world.note(format!("{head}: health below 0: dying state, last hit {} (rules 19–20)", kind.name()));
                self.world.character_dies(i, kind, false);
            }
            return;
        }
        let key = e.target.to_ascii_lowercase();
        let known = self.world.stats.contains_key(&key);
        let s = self.world.stats.entry(key).or_default();
        let before = *s;
        s.add(d);
        let after = *s;
        let start = if known { "" } else { " (no stats= line: started from 0 0 0 0 0, Q86 d stand-in)" };
        self.world.note(format!("{head}: {:?} -> {:?}{start}", before.0, after.0));
        if after.dead() {
            let kind = self.world.object_die_kind(&e.target);
            self.world.note(format!("{head}: health below 0: its script gets Die {kind} (rules 19-20)"));
            if !self.call_named(&e.target, &["Die", kind]) {
                self.world.note(format!("{}: no script by that name; Die not called", e.target));
            }
        }
    }

    /// Adds the other animated objects (3i-4), in the viewer's order.
    pub fn add_anims(&mut self, anims: impl IntoIterator<Item = AnimObject>) {
        for a in anims {
            if !a.gone {self.world.register_event_receiver(&a.player.name);}
            self.world.known.insert(a.player.name.to_ascii_lowercase());
            if a.character.is_none() {
                let p = &a.player;
                self.world.start_states.insert(p.name.to_ascii_lowercase(), (p.movement_name().to_string(), p.base, None));
            }
            // fighting.md rule 2 (M5 5c-1): what it brings to the fight.
            let mut a = a;
            if let Some(c) = a.character.as_deref_mut().filter(|c| c.tower.is_some()) {
                if let Some(ai) = c.ai.as_mut() { ai.settings.alarm_radius = 0.; }
            }
            // fighting.md rule 34 (M5 5c-9): holding a LongWeapon, doMode 1.
            let ranged = a.character.as_deref_mut().is_some_and(|c| {
                let r = c.fight.as_ref().is_some_and(|f| f.ranged());
                if let (true, Some(ai)) = (r, c.ai.as_mut()) {
                    ai.settings.do_mode = 1;
                }
                r
            });
            // fighting.md rule 3 (M5 5c-10): the combat level on entry.
            let factor = self.world.combat_level;
            let scaled = a.character.as_deref_mut().and_then(|c| c.fight.as_mut()).filter(|f| f.combat_scaled).map(|f| f.apply_combat_level(factor));
            if let Some(c) = a.character.as_deref_mut() {
                if let (Some(root), Some(fight)) = (c.mandragor_root.as_mut(), c.fight.as_ref()) {
                    root.baseline_health = fight.stats.0[0];
                }
            }
            if let Some(f) = a.character.as_deref().and_then(|c| c.fight.as_ref()) {
                let mut line = format!("fights (rule 2): {}; from {}", f.settings.describe(), f.settings.from);
                line.push_str(&match scaled {
                    Some(s) => format!("; {s}"),
                    None => "; loaded while applyCombatLevel was off: not scaled (rule 3)".to_string(),
                });
                if ranged {
                    line.push_str("; ranged: doMode 1 (rule 34)");
                }
                let name = a.player.name.clone();
                self.world.anims.push(a);
                self.world.fight_note(&name, line);
                continue;
            }
            self.world.anims.push(a);
        }
    }

    /// Adds the scripted objects (before [`Active::start`]).
    pub fn add_objects(&mut self, objects: impl IntoIterator<Item = ActiveObject>) {
        for o in objects {
            self.world.register_loaded_object(o);
        }
    }

    /// Runs object `i`'s script with `args` (`$1` is its name).
    fn call_object(&mut self, i: usize, args: &[&str]) -> bool {
        let o = &self.world.objects[i];
        let name = o.name().to_string();
        let mut all = vec![name.clone()];
        all.extend(args.iter().map(|a| a.to_string()));
        match o.script.clone() {
            Some(script) => {
                self.world.note(format!("script {script} {}", all.join(" ")));
                self.call_script(&script, &all);
                true
            }
            None => {
                self.world.note(format!("object {name} has no script; {} not called", all.join(" ")));
                false
            }
        }
    }

    /// Runs chest `i`'s script with `args` (`$1` is the chest's name).
    fn call_chest(&mut self, i: usize, args: &[&str]) {
        let c = &self.world.chests[i];
        let name = c.chest.name.clone();
        let mut all = vec![name.clone()];
        all.extend(args.iter().map(|a| a.to_string()));
        match c.script.clone() {
            Some(script) => {
                self.world.note(format!("script {script} {}", all.join(" ")));
                self.call_script(&script, &all);
            }
            None => self.world.note(format!("chest {name} has no script; {} not called", all.join(" "))),
        }
    }

    /// Adds the world's traps (before [`Active::start`]).
    pub fn add_traps(&mut self, traps: impl IntoIterator<Item = Trap>) {
        for t in traps {
            if !t.gone {self.world.register_event_receiver(&t.settings.name);}
            self.world.known.insert(t.settings.name.to_ascii_lowercase());
            self.world.traps.push(t);
        }
    }

    /// Runs trap `i`'s script with `args` (`$1` is the trap's name); its
    /// lines go to the trap log.
    fn call_trap(&mut self, i: usize, args: &[&str]) {
        let was = std::mem::replace(&mut self.world.in_trap, true);
        let t = &self.world.traps[i];
        let name = t.settings.name.clone();
        let mut all = vec![name.clone()];
        all.extend(args.iter().map(|a| a.to_string()));
        match t.settings.script.clone() {
            Some(script) => {
                self.world.note(format!("script {script} {}", all.join(" ")));
                self.call_script(&script, &all);
            }
            None => self.world.note(format!("trap {name} has no script; {} not called", all.join(" "))),
        }
        self.world.in_trap = was;
    }

    /// Sweep Connor against the traps and run their scripts for `On`, `Off`
    /// or `Cue` (traps.md rules 6–9). Returns `<trap> <args>` per call.
    pub fn connor_moved(&mut self, v: &Visitor) -> Vec<String> {
        self.traps_check(v, false, true)
    }

    /// Q206: after a movement request, use the final position and the
    /// moving object's on-fire bit, even if coordinates are unchanged.
    pub fn connor_terrain_damage(&mut self, surface: Option<(f32, u32)>, feet: f32,
        on_ontop: impl FnOnce(&mut Self, bool)) {
        let now = self.world.now();
        let settings = crate::terrain_hazards::Settings::from_vars(&self.scripts.vars);
        let level = self.world.connor_stats.map(|c| c.level);
        let on_fire = self.world.on_fire.contains("connor");
        let ontop = !on_fire && surface.is_some_and(|(_, flags)| flags & crate::terrain_hazards::ONTOP != 0);
        let (hit, sinking) = if ontop {
            let Some(result) = crate::terrain_hazards::ontop(surface, feet, self.world.terrain_hazards.immunity,
                settings, level, now, self.world.connor_collision().0) else { return };
            (result.hit, Some(result.sink))
        } else {
            let Some(hit) = crate::terrain_hazards::moving_object(surface, feet, on_fire,
                self.world.terrain_hazards.immunity, settings, level, now) else { return };
            (hit, None)
        };
        if let Some(sink) = sinking { on_ontop(self, sink); }
        let (height, flags) = surface.unwrap_or((feet, 0));
        let kind = match hit.kind { crate::fight::HitKind::Fire => "2", crate::fight::HitKind::Ice => "3", _ => "0" };
        self.world.note(format!("terrain {} flags {flags:#x}, depth {:.3}, {}: world attack {}, base {}, phase {:.6}",
            if on_fire { "on-fire" } else if ontop { "ontop" } else { "liquid" }, height - feet, hit.source, hit.kind.name(), hit.base, now.fract()));
        self.world.queue.send(now, 0.0, CONNOR, "KQAttackEvent",
            &["world".into(), kind.into(), hit.base.to_string(), "0".into()],
            if on_fire { "on-fire terrain hazard" } else if ontop { "ontop terrain hazard" } else { "ordinary terrain liquid" });
        self.handle_due(now);
    }

    /// Accepted physical push, with the same shape/path used by its mover.
    /// Traps see the updated logical placement before running their scripts
    /// (traps.md rules 4-9; pushing.md rule 4).
    pub fn prop_moved(&mut self, before: &crate::collide::BoxCollider, movement: &crate::connor_mover::PropMove) -> Vec<String> {
        if movement.delta == [0.; 3] || self.world.deleted.contains(&before.name.to_ascii_lowercase()) { return Vec::new(); }
        let name = &before.name;
        let from = before.placement.position;
        let position = std::array::from_fn(|i| from[i] + movement.delta[i]);
        let placement = Placement { position, rotation: before.placement.rotation };
        let mut collider = before.clone();
        collider.placement = placement;
        self.register_prop_colliders([collider]);
        self.world.record_prop_placement(name, placement);
        if let Some(c) = self.world.clickables.iter_mut().find(|c| !c.gone && c.name.eq_ignore_ascii_case(name)) {
            c.placement = placement;
        }
        if let Some(i) = self.world.object_index(name) { self.world.objects[i].player.base = placement; }
        if let Some(i) = self.world.anim_index(name) { self.world.anims[i].player.base = placement; }
        let balls = crate::collide::BallStack::from_box(before.min, before.max);
        let shape = if before.kind.ball_stack { crate::trap::VisitorShape::Balls(&balls) }
            else { crate::trap::VisitorShape::Box(placement.rotation) };
        let collision_type = self.world.collision_type_of(name).unwrap_or(before.kind.collision_type);
        let v = Visitor { name, collision_type, from, position,
            min: before.min, max: before.max, shape };
        let path: Vec<_> = movement.path.iter().map(|(a, b)|
            (std::array::from_fn(|i| from[i] + a[i]), std::array::from_fn(|i| from[i] + b[i]))).collect();
        let calls = self.traps_check_path(&v, false, false, Some(&path));
        self.character_placements();
        calls
    }

    /// A prop's collider has just joined the collision world: it enters
    /// every trap it already stands in, without having to move (traps.md
    /// rule 5c, object-lighting.md rule 41). Dead City's `girltrap` needs
    /// its two fixed bumpers inside, so that the box leaving gives `Cue 302`.
    pub fn register_standing_prop(&mut self, name: &str) -> Vec<String> {
        let mut calls = Vec::new();
        for i in 0..self.world.traps.len() {
            // An earlier trap's script may have moved, deleted or changed it.
            if self.world.is_deleted(name) || self.world.is_switched_off(name) { break; }
            let Some(b) = self.world.prop_colliders.get(&name.to_ascii_lowercase()) else { break };
            let collision_type = self.world.collision_type_of(name).unwrap_or(b.kind.collision_type);
            let trap = &self.world.traps[i];
            if !trap.counts(collision_type) || trap.inside.iter().any(|n| n.eq_ignore_ascii_case(name)) { continue; }
            let b = b.clone();
            let placement = self.world.place_of(name).unwrap_or(b.placement);
            let balls = crate::collide::BallStack::from_box(b.min, b.max);
            let shape = if b.kind.ball_stack { crate::trap::VisitorShape::Balls(&balls) }
                else { crate::trap::VisitorShape::Box(placement.rotation) };
            let v = Visitor { name: &b.name, collision_type, from: placement.position,
                position: placement.position, min: b.min, max: b.max, shape };
            calls.extend(self.trap_check_at(i, &v, false, false, None));
        }
        self.character_placements();
        calls
    }

    /// The same for every prop whose collider is in the world now: once
    /// after the world is built, and once more after a save is restored.
    pub fn register_standing_props(&mut self) -> Vec<String> {
        self.world.standing_props_registered = true;
        let names: Vec<_> = self.world.prop_colliders.values().map(|b| b.name.clone()).collect();
        names.iter().flat_map(|name| self.register_standing_prop(name)).collect()
    }

    /// Retain original shapes for script placement, including restored occupants.
    pub fn register_prop_colliders(&mut self, colliders: impl IntoIterator<Item = BoxCollider>) {
        for b in colliders {
            self.world.prop_colliders.insert(b.name.to_ascii_lowercase(), b);
        }
    }

    /// Q102: nested scripts finish before moved notices are handled. The final
    /// placement is tested, not the path or intermediate `move` commands.
    fn call_script(&mut self, script: &str, args: &[String]) -> bool {
        let result = self.scripts.call(script, args, &mut self.world);
        self.finish_item_events();
        result
    }

    /// Complete live item lifecycle work; restoring saved fields or shutting
    /// down a world does not dispatch this cleanup.
    /// Each departure can request further work; do not recurse into the item
    /// currently being destroyed or free its name before its last callback.
    fn finish_item_events(&mut self) {
        if self.world.item_event_depth != 0 { return; }
        self.world.item_event_depth += 1;
        while !self.world.placed_props_in_trap.is_empty() || !self.world.pending_item_deletions.is_empty() {
            self.prop_placements_after_script();
            for name in std::mem::take(&mut self.world.pending_item_deletions) {
                for t in 0..self.world.traps.len() {
                    let Some(args) = self.world.traps[t].remove_visitor(&name) else { continue };
                    let trap = &self.world.traps[t];
                    self.world.item_note(format!("item destruction {name}: trap {} {}; inside now [{}]",
                        trap.settings.name, args.join(" "), trap.inside.join(", ")));
                    self.world.spirit_touch(t, &args, false);
                    if self.world.traps[t].settings.spirit.is_none() {
                        self.call_trap(t, &args.iter().map(String::as_str).collect::<Vec<_>>());
                    }
                }
                if let Some(i) = self.world.items.index(&name) {
                    self.world.items.objects[i].place = Place::Gone;
                    self.world.items.objects[i].pending_delete = false;
                }
                let key = name.to_ascii_lowercase();
                self.world.remove_event_receiver(&name);
                self.world.deleted.insert(key.clone());
                self.world.flights.retain(|f| !f.item.eq_ignore_ascii_case(&name));
                self.world.placed_props_in_trap.retain(|n| n != &key);
                self.world.item_note(format!("{name}: item destruction completed after trap departures"));
            }
        }
        self.world.item_event_depth -= 1;
        ScriptHost::event_done(&mut self.world);
    }

    fn prop_placements_after_script(&mut self) {
        let mut seen = BTreeSet::new();
        for name in std::mem::take(&mut self.world.placed_props_in_trap) {
            if !seen.insert(name.clone()) || self.world.is_deleted(&name)
                || self.world.items.get(&name).is_some_and(|item| item.pending_delete) { continue; }
            for i in 0..self.world.traps.len() {
                // A preceding Off callback can move or delete this same prop.
                // Each subsequent listener must see that current state.
                if self.world.is_deleted(&name)
                    || self.world.items.get(&name).is_some_and(|item| item.pending_delete) { break; }
                let shape = self.world.prop_colliders.get(&name).cloned()
                    .or_else(|| self.world.items.get(&name).and_then(|item| {
                        let (min, max) = self.world.items.click_box(item)?;
                        Some(BoxCollider { name: item.name.clone(), min, max, placement: self.world.place_of(&name)?,
                            kind: ColliderKind { collision_type: crate::item::ITEM_TYPE,
                                collision_mask: crate::item::ITEM_MASK, ball_stack: true, keep_on_ground: false } })
                    }))
                    .or_else(|| self.world.object_index(&name).and_then(|i| self.world.objects[i].collider()))
                    .or_else(|| self.world.chest_index(&name).and_then(|i| self.world.chests[i].collider()))
                    .or_else(|| self.world.door_index(&name).and_then(|i| self.world.doors[i].collider()));
                let Some(b) = shape else {
                    self.world.note(format!("script-placed {name}: occupied trap shape unavailable; stay check not done"));
                    continue;
                };
                let Some(placement) = self.world.place_of(&name) else { continue };
                let balls = crate::collide::BallStack::from_box(b.min, b.max);
                let shape = if self.world.items.get(&name).is_some() { crate::trap::VisitorShape::OrientedBalls(&balls, placement.rotation) }
                    else if b.kind.ball_stack { crate::trap::VisitorShape::Balls(&balls) }
                    else { crate::trap::VisitorShape::Box(placement.rotation) };
                let v = Visitor { name: &b.name,
                    collision_type: self.world.collision_type_of(&name).unwrap_or(b.kind.collision_type),
                    from: placement.position, position: placement.position, min: b.min, max: b.max, shape };
                self.trap_check_at(i, &v, true, false, None);
            }
        }
    }

    /// Tossed loot moves through ordinary traps (traps.md rules 4-9;
    /// thrown-items.md rules 7/11). Dispatch each item's touch before the
    /// next flight, so scripts can affect subsequent visitors. Placement
    /// alone and unshaped items do not enter.
    pub fn flights_step(&mut self, ground: &dyn crate::connor_mover::GroundLookup, buildings: &[crate::collide::BuildingCollider], objects: &[crate::collide::BoxCollider]) {
        if self.world.flights.is_empty() { return; }
        let blocking: Vec<_> = objects.iter().filter(|o| o.kind.collision_type & crate::item::ITEM_OBSTACLE_BITS != 0).cloned().collect();
        let shaped = crate::connor_mover::Scene::new(ground, buildings, &blocking);
        let bare = crate::connor_mover::Scene::new(ground, &[], &[]);
        for mut flight in std::mem::take(&mut self.world.flights) {
            let before = self.world.items.get(&flight.item).and_then(|o| o.placement());
            let Some(step) = self.world.flight_step(&mut flight, &shaped, &bare) else { continue };
            let shape = self.world.items.get(&flight.item).and_then(|o| self.world.items.click_box(o));
            let visitor_shape = shape.filter(|_| flight.shaped).map(|(min, max)| (min, max, flight.mover.balls.clone()));
            let name = flight.item.clone();
            if step.ended.is_none() { self.world.flights.push(flight); }
            let (Some(before), Some((min, max, balls))) = (before, visitor_shape) else { continue };
            let turned = before.rotation != kq8_data::objects::rotation(step.angles);
            if step.path.is_empty() && !turned { continue; }
            let point = [(step.position, step.position)];
            let path = if step.path.is_empty() { &point[..] } else { &step.path[..] };
            let visitor = Visitor { name: &name, collision_type: crate::item::ITEM_TYPE,
                from: before.position, position: step.position, min, max, shape: crate::trap::VisitorShape::Balls(&balls) };
            self.traps_check_path(&visitor, false, false, Some(path));
            self.character_placements();
        }
    }

    /// Move each character through the world, dispatching its trap touches before
    /// moving the next character. A trap can reposition either one from its script.
    pub fn characters_gravity(&mut self, ground: &dyn crate::connor_mover::GroundLookup, buildings: &[crate::collide::BuildingCollider], objects: &[crate::collide::BoxCollider]) {
        let mut by_mask = BTreeMap::new();
        for i in 0..self.world.anims.len() {
            let a = &self.world.anims[i];
            if a.gone || a.character.is_none() { continue; }
            if a.character.as_ref().is_some_and(|c| c.mandragor_root.is_some()) { continue; }
            let from = a.player.base.position;
            self.world.move_character(i, ground, buildings, objects, &mut by_mask);
            let to = self.world.anims[i].player.base.position;
            if from != to {
                self.character_traps(i, from, to, false);
                self.character_placements();
            }
        }
        self.world.sync_mandragor_roots();
        self.world.update_character_colliders();
    }

    fn character_traps(&mut self, i: usize, from: [f32; 3], position: [f32; 3], placed: bool) {
        let a = &self.world.anims[i];
        let Some(c) = a.character.as_deref().filter(|c| !a.gone && !c.unborn) else { return };
        let Some((min, max)) = c.bounds else { return };
        let name = &a.player.name;
        let eligible = self.world.traps.iter().any(|t| {
            !t.gone && ((!placed && t.counts(c.collision_type)) || t.inside.iter().any(|n| n.eq_ignore_ascii_case(name)))
        });
        if !eligible { return; }
        let Some(mover) = c.mover.as_ref() else { return };
        let (name, balls) = (name.clone(), mover.balls.clone());
        let visitor = Visitor { name: &name, collision_type: c.collision_type, from, position, min, max, shape: crate::trap::VisitorShape::Balls(&balls) };
        self.traps_check(&visitor, placed, false);
    }

    fn character_placements(&mut self) {
        while !self.world.placed_in_trap.is_empty() {
            for (i, p) in std::mem::take(&mut self.world.placed_in_trap) {
                self.character_traps(i, p, p, true);
            }
        }
    }

    /// After a script's `move Connor` (traps.md rule 5 "Placed by a
    /// script", Q102 b): every trap he is inside runs its stay test at the
    /// new spot, so the one he was taken out of gets `Off` (or `Cue 302`)
    /// now; no trap is entered (that waits for his next ordinary move).
    pub fn connor_placed(&mut self, v: &Visitor) -> Vec<String> {
        self.traps_check(v, true, true)
    }

    fn traps_check(&mut self, v: &Visitor, placed: bool, is_connor: bool) -> Vec<String> {
        self.traps_check_path(v, placed, is_connor, None)
    }

    fn traps_check_path(&mut self, v: &Visitor, placed: bool, is_connor: bool, path: Option<&[([f32; 3], [f32; 3])]>) -> Vec<String> {
        (0..self.world.traps.len()).filter_map(|i| self.trap_check_at(i, v, placed, is_connor, path)).collect()
    }

    fn trap_check_at(&mut self, i: usize, v: &Visitor, placed: bool, is_connor: bool, path: Option<&[([f32; 3], [f32; 3])]>) -> Option<String> {
        let (call, args) = self.world.trap_contact_at(i, v, placed, is_connor, path)?;
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        if self.world.traps[i].settings.spirit.is_none() { self.call_trap(i, &refs); }
        Some(call)
    }
    pub fn register_contact_script(&mut self, name: &str, script: String) {
        self.world.contact_scripts.insert(name.to_ascii_lowercase(), (script, [0; 6]));
    }

    pub fn has_contact_script(&self, name: &str) -> bool {
        let key = name.to_ascii_lowercase();
        self.world.contact_scripts.contains_key(&key) || self.world.swamp_tiles.contains_key(&key)
    }

    /// A contact with Connor from either mover. Continuous contact
    /// refreshes the clock even when it does not call the script.
    pub fn connor_contact(&mut self, name: &str, normal: [f32; 3]) -> bool {
        self.world.variables_changed(&self.scripts.vars);
        let class_contact = self.world.swamp_contact(name);
        let now = self.world.updates;
        let Some((script, last)) = self.world.contact_scripts.get_mut(&name.to_ascii_lowercase()) else {
            return class_contact;
        };
        let [x, y, z] = normal;
        let direction = if z > 0.0 { 1 } else if z < 0.0 { 6 }
            else if x > 0.0 { if x < y.abs() { 3 } else { 2 } }
            else if x < 0.0 { if -x < y.abs() { 5 } else { 4 } }
            else if y > 0.0 { 4 } else { 6 };
        let previous = std::mem::replace(&mut last[direction - 1], now);
        // The original uses a strict 0.2 s interval at 15 updates per second.
        if now.saturating_sub(previous) <= 3 { return false; }
        let script = script.clone();
        self.run_script(&script, &[name.into(), "ConnorCollision".into(), direction.to_string()])
    }

    /// Runs the named object's script with `args`, including a world
    /// item's or a character's script. Returns false if none was found.
    pub fn call_named(&mut self, name: &str, args: &[&str]) -> bool {
        let w = &self.world;
        if let Some(i) = w.door_index(name).filter(|&i| w.doors[i].script.is_some()) {
            self.call_door(i, args);
        } else if let Some(i) = w.chest_index(name).filter(|&i| w.chests[i].script.is_some()) {
            self.call_chest(i, args);
        } else if let Some(i) = w.object_index(name).filter(|&i| w.objects[i].script.is_some()) {
            self.call_object(i, args);
        } else if let Some(i) = w.clickables.iter().position(|c| c.script.is_some() && c.name.eq_ignore_ascii_case(name)) {
            self.call_clickable(i, args);
        } else if let Some(i) = w.trap_index(name).filter(|&i| w.traps[i].settings.script.is_some()) {
            self.call_trap(i, args);
        } else if let Some((n, script)) = w.anim_index(name).and_then(|i| Some((w.anims[i].player.name.clone(), w.anims[i].script.clone()?))) {
            let mut all = vec![n];
            all.extend(args.iter().map(|a| a.to_string()));
            self.world.note(format!("script {script} {}", all.join(" ")));
            self.call_script(&script, &all);
        } else if let Some((n, script)) = w.items.get(name).filter(|o| o.in_world()).and_then(|o| Some((o.name.clone(), o.script.clone()?))) {
            let mut all = vec![n];
            all.extend(args.iter().map(|a| a.to_string()));
            self.world.note(format!("script {script} {}", all.join(" ")));
            self.call_script(&script, &all);
        } else if let Some(b) = w.buildings.iter().find(|b| b.name.eq_ignore_ascii_case(name)).and_then(|b| Some((b.name.clone(), b.script.clone()?))) {
            let mut all = vec![b.0];
            all.extend(args.iter().map(|a| a.to_string()));
            self.world.note(format!("script {} {}", b.1, all.join(" ")));
            self.call_script(&b.1, &all);
        } else if let Some((n, script)) = w.monsters.iter().find(|m| m.name.eq_ignore_ascii_case(name)).and_then(|m| Some((m.name.clone(), m.script.clone()?))) {
            // A monster's script (M4 4a-2: only for TalkComplete; monsters
            // don't get Init yet, M5).
            let mut all = vec![n];
            all.extend(args.iter().map(|a| a.to_string()));
            self.world.note(format!("script {script} {}", all.join(" ")));
            self.call_script(&script, &all);
        } else {
            return false;
        }
        true
    }

    /// Runs door `i`'s script with `args` (`$1` is the door's name).
    fn call_door(&mut self, i: usize, args: &[&str]) -> bool {
        let d = &self.world.doors[i];
        let name = d.door.name.clone();
        let mut all = vec![name.clone()];
        all.extend(args.iter().map(|a| a.to_string()));
        match d.script.clone() {
            Some(script) => {
                self.world.note(format!("script {script} {}", all.join(" ")));
                self.call_script(&script, &all);
                true
            }
            None => {
                self.world.note(format!("{name} has no script; {} not called", all.join(" ")));
                false
            }
        }
    }

    /// Rule 22: each door's script gets `Init` as it enters the world.
    /// Every object's accept list is read first (`clicking.md` rule 21:
    /// before `Init`).
    pub fn start(&mut self) {
        let w = &self.world;
        let names: Vec<String> = (w.doors.iter().map(|d| d.door.name.clone()))
            .chain(w.objects.iter().map(|o| o.name().to_string()))
            .chain(w.clickables.iter().map(|c| c.name.clone()))
            .chain(w.buildings.iter().map(|b| b.name.clone()))
            .collect();
        for name in names {
            let a = self.world.accepts_entry(&name).clone();
            if a.all || !a.types.is_empty() {
                self.world.note(format!("{name} accepts {}", describe_accepts(&a)));
            }
        }
        for i in 0..self.world.doors.len() {
            self.call_door(i, &["Init"]);
        }
        // chests.md rule 6 (after the doors: our order).
        for i in 0..self.world.chests.len() {
            self.call_chest(i, &["Init"]);
        }
        // Scripted objects (Q64 stand-in; after the chests: our order).
        for i in 0..self.world.objects.len() {
            self.call_object(i, &["Init"]);
        }
        // One object, one script slot (anim-scripts.md rule 33): a
        // character's click box takes the script a start-up `setScript`
        // gave the character.
        let mut synced = Vec::new();
        for a in self.world.anims.iter().filter(|a| a.character.is_some() && a.script.is_some()) {
            if let Some(c) = self.world.clickables.iter_mut().find(|c| c.name.eq_ignore_ascii_case(&a.player.name) && c.script != a.script) {
                synced.push(format!("{}: its click box's script {:?} -> {:?} (the character's, set by setScript)", c.name, c.script, a.script));
                c.script = a.script.clone();
            }
        }
        for line in synced {
            self.world.note(line);
        }
        // Other scripted clickables (3f, Q64 c stand-in).
        for i in 0..self.world.clickables.len() {
            // A character a script loads later gets its Init then (loadKQ).
            if self.world.clickables[i].script.is_some() && !self.world.clickables[i].gone {
                self.call_clickable(i, &["Init"]);
            }
        }
        // anim-scripts.md rule 33 (Q154), clicking.md rule 21: characters
        // without a scripted click box and items with a script get `Init`
        // too (after the clickables: our order). A character's script set by
        // a start-up `setScript` is the one called (the original called its
        // type's `Init` first, then the new one's; no Daventry type script
        // does anything on `Init`).
        let mut more: Vec<(String, String)> = Vec::new();
        for a in self.world.anims.iter().filter(|a| a.character.is_some() && !a.gone) {
            let clicked = self.world.clickables.iter().any(|c| c.script.is_some() && c.name.eq_ignore_ascii_case(&a.player.name));
            if let (Some(s), false) = (&a.script, clicked) {
                more.push((s.clone(), a.player.name.clone()));
            }
        }
        for o in self.world.items.objects.iter().filter(|o| o.place != Place::Gone) {
            if let Some(s) = &o.script {
                more.push((s.clone(), o.name.clone()));
            }
        }
        for (script, name) in more {
            self.world.note(format!("script {script} {name} Init (anim-scripts.md rule 33)"));
            self.call_script(&script, &[name, "Init".into()]);
        }
        // traps.md rule 13 (after the doors, chests, objects: our order).
        for i in 0..self.world.traps.len() {
            // A trap a script loads later gets its Init then (loadKQ).
            if self.world.traps[i].gone {
                continue;
            }
            self.call_trap(i, &["Init"]);
            self.world.queue_trap_lookup(i, "trap Init");
        }
        // Compatibility bulk startup. The ordered loader calls the same hook
        // immediately after each individual object's Init instead.
        let pending:Vec<_>=self.world.pending_end_loop_listeners.keys().cloned().collect();
        for name in pending {self.world.finish_saved_object_init(&name);}
    }

    /// The nearest clickable box the ray `origin + t × dir` meets (rule
    /// 10): doors where they stand now, and the other clickable objects.
    /// Only those boxes are tested (stand-in, Q45 b).
    pub fn pick(&self, origin: [f32; 3], dir: [f32; 3]) -> Option<(String, f32)> {
        self.world.box_hits(origin, dir, CLICKABLE).into_iter().map(|(name, t, _)| (name, t)).min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// An attack click's target (M5 5c fix 4, **stand-in**, Q139): the
    /// nearest character that fights (not dying) whose box (`BOUNDS.KQ`,
    /// as it stands) the line meets, whatever its collision type: the
    /// creatures' type 0x42 has no clickable bit (`characters.md` rule 8,
    /// `clicking.md` rule 1), yet `fighting.md` rule 39 says the clicked
    /// character becomes his target. Fix 5: also an object with a script
    /// and a box (the barrels, type 0x141), which a hit can kill
    /// (`doors.md` rules 19-20). Name and distance along the line.
    pub fn pick_attack(&self, origin: [f32; 3], dir: [f32; 3]) -> Option<(String, f32)> {
        let off = |n: &str| self.world.is_switched_off(n);
        let objects = self
            .world
            .clickables
            .iter()
            .filter(|c| c.script.is_some() && !c.gone && !off(&c.name))
            .filter_map(|c| Some((c.name.clone(), ray_box(origin, dir, &c.placement, c.min, c.max)?)));
        let animated = self.world.objects.iter().filter(|o| o.script.is_some() && !o.hidden && !o.gone && !off(o.name())).filter_map(|o| {
            let (min, max) = o.bounds?;
            Some((o.name().to_string(), ray_box(origin, dir, &o.player.placement(), min, max)?))
        });
        self.world
            .anims
            .iter()
            .filter(|a| !a.gone && !self.world.is_switched_off(&a.player.name))
            .filter_map(|a| {
                let c = a.character.as_deref()?;
                let f = c.fight.as_ref()?;
                if f.dying.is_some() {
                    return None;
                }
                let (min, max) = c.bounds?;
                Some((a.player.name.clone(), ray_box(origin, dir, &a.player.placement(), min, max)?))
            })
            .chain(objects)
            .chain(animated)
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// The middle of a clickable object's box in the world (for the
    /// viewer's `--aim` test option).
    pub fn target_point(&self, name: &str) -> Option<[f32; 3]> {
        self.target_box(name).map(|(p, (min, max))| p.to_world(std::array::from_fn(|k| 0.5 * (min[k] + max[k]))))
    }

    /// A clickable object's placement and box.
    fn target_box(&self, name: &str) -> Option<(Placement, ([f32; 3], [f32; 3]))> {
        let w = &self.world;
        if let Some(i) = w.door_index(name) {
            return w.doors[i].bounds.map(|b| (w.doors[i].door.placement(), b));
        }
        // A character's box (M5 5c fix 4: `--aim` at a creature).
        if let Some(j) = w.character_index(name) {
            return w.anims[j].character.as_ref()?.bounds.map(|b| (w.anims[j].player.placement(), b));
        }
        if let Some(i) = w.chest_index(name) {
            return w.chests[i].bounds.map(|b| (w.chests[i].chest.placement(), b));
        }
        if let Some(i) = w.object_index(name) {
            return w.objects[i].bounds.map(|b| (w.objects[i].player.placement(), b));
        }
        if let Some(o) = w.items.get(name) {
            return Some((o.placement()?, w.items.click_box(o)?));
        }
        w.live_clickable(name).map(|i| &w.clickables[i]).map(|c| (c.placement, (c.min, c.max)))
    }

    /// For the Modern crosshair (M8, ours): whether a click on `name`
    /// from `feet` would be in reach, by the click's own rules (a
    /// conversation partner's areas, the river's 1,300, else the box).
    /// `None`: a click there does nothing (no script). Changes nothing.
    /// Also `None` for every tile of the Swamp's floor puzzle: only its safe
    /// tiles have a script (secondary-tile-puzzles.md rule 17), so showing
    /// that would give the answer away.
    pub fn click_reach(&self, name: &str, feet: [f32; 3], attack_dist: f32) -> Option<bool> {
        let w = &self.world;
        if w.swamp_tiles.contains_key(&name.to_ascii_lowercase()) { return None; }
        let known = w.items.index(name).is_some() || w.chest_index(name).is_some() || w.object_index(name).is_some() || w.door_index(name).is_some();
        if !known {
            let clickable = w.clickables.iter().find(|c| c.name.eq_ignore_ascii_case(name))
                .is_some_and(|c| c.script.is_some() || c.class.eq_ignore_ascii_case("RiverControl"));
            let building = self.building_index(name).is_some_and(|i| w.buildings[i].script.is_some());
            if !clickable && !building { return None; }
        }
        Some(self.in_click_reach(name, feet, attack_dist))
    }

    fn in_click_reach(&self, name: &str, feet: [f32; 3], attack_dist: f32) -> bool {
        if let Some(info) = self.world.conv_infos.iter().find(|f| f.partner().eq_ignore_ascii_case(name)) {
            let p = [feet[0], feet[1]];
            return info.special_area(p).is_some() || info.in_area(0, p);
        }
        let river = self.world.clickables.iter().any(|c| c.name.eq_ignore_ascii_case(name) && c.class.eq_ignore_ascii_case("RiverControl"));
        let reach = if river { 1300.0 } else { 2.0 * attack_dist };
        let target = self.target_box(name).or_else(|| {
            self.building_index(name).map(|i| &self.world.buildings[i]).map(|b| (b.placement, b.bounds))
        });
        target.is_some_and(|(p, (min, max))| distance_to_box(feet, &p, min, max) < reach)
    }

    /// The click line from `origin` (the camera's eye) along `dir` (length
    /// 1), `clicking.md` rules 1-8: the nearest clickable box
    /// ([`Active::pick`]) or clickable building ([`ClickWalls`]), whichever
    /// comes first. The ground and objects without bit 0x20 are not
    /// tested.
    pub fn pick_line(&self, origin: [f32; 3], dir: [f32; 3], walls: &dyn ClickWalls) -> Pick {
        let boxed = self.pick(origin, dir);
        let length = boxed.as_ref().map_or(CLICK_LINE_LENGTH, |(_, t)| *t);
        let to: [f32; 3] = std::array::from_fn(|k| origin[k] + dir[k] * length);
        match (walls.first_hit(origin, to), boxed) {
            (Some((name, t)), behind) if behind.as_ref().is_none_or(|(_, tb)| t < *tb) => Pick::Building { name, t, behind },
            (_, Some((name, t))) => Pick::Seen { name, t },
            _ => Pick::Nothing,
        }
    }

    /// Connor clicks object `name` (rules 11–17). `feet`: his position;
    /// `attack_dist`: his `attackDist` (reach = twice that); `item`: what
    /// he holds.
    pub fn click(&mut self, name: &str, feet: [f32; 3], attack_dist: f32, item: Option<&Item>) -> ClickResult {
        let pending = self.world.requests.len();
        let position = self.world.place_of(name).map(|p| p.position);
        self.world.item_event_depth += 1;
        let result = self.click_target(name, feet, attack_dist, item);
        self.world.item_event_depth -= 1;
        for r in self.world.requests.iter_mut().skip(pending) {
            if let Request::ConnorThrowRock { aim } = r {
                *aim = position;
            }
        }
        self.finish_item_events();
        result
    }

    /// A ray-selected accepting Rock target owns this action. There is
    /// no automatic throw after the callback, and no ordinary refusal or
    /// out-of-reach speech. Input queues this just like other clicks.
    pub fn click_rock(&mut self, name: &str, feet: [f32; 3], item: &Item) -> ClickResult {
        let Some((position, suppress)) = self.world.rock_offer(name, feet, &item.kind) else { return ClickResult::Nothing };
        if self.world.swamp_tiles.contains_key(&name.to_ascii_lowercase()) {
            return self.click(name, feet, 0., Some(item));
        }
        let kind = self.world.items.kind(&item.kind).map_or(item.kind.clone(), |t| t.name.clone());
        let args = vec!["ConnorAction".to_string(), item.object.clone(), kind];
        let pending = self.world.requests.len();
        self.world.item_event_depth += 1;
        let called = self.call_named(name, &args.iter().map(String::as_str).collect::<Vec<_>>());
        self.world.item_event_depth -= 1;
        for r in self.world.requests.iter_mut().skip(pending) {
            if let Request::ConnorThrowRock { aim } = r { *aim = Some(position); }
        }
        self.click_turn(name, &args, called, position, suppress);
        self.finish_item_events();
        ClickResult::Script(std::iter::once(name.to_string()).chain(args).collect())
    }

    fn click_target(&mut self, name: &str, feet: [f32; 3], attack_dist: f32, item: Option<&Item>) -> ClickResult {
        let reach = 2.0 * attack_dist;
        // conversation.md rule 19 (M4 4e-4): in the talk state a world click
        // does nothing, except one on the partner with an item held.
        if let Some(c) = self.world.conversation.as_ref().filter(|c| c.entered()) {
            let partner = c.partner.clone();
            match item {
                Some(it) if name.eq_ignore_ascii_case(&partner) => {
                    let kind = self.world.items.kind(&it.kind).map_or_else(|| it.kind.clone(), |t| t.name.clone());
                    self.world.conversation_note(format!("click {name} with {} ({kind}) during the talk state: InvConv {kind} to its script, Connor leaves (with TalkExit), then the click goes on (rule 19)", it.object));
                    self.call_named(&partner, &["InvConv", &kind]);
                    self.conversation_leave("an item clicked on the partner", true);
                }
                _ => {
                    self.world.conversation_note(format!("click {name}{}: Connor is in his talk state: nothing (rule 19)", item.map_or(String::new(), |it| format!(" with {}", it.object))));
                    return ClickResult::Nothing;
                }
            }
        }
        if self.world.is_switched_off(name) {
            // object-lighting.md rule 41: no collider, nothing to click.
            self.world.note(format!("click {name}: its collider is out (far, off or hidden); nothing"));
            return ClickResult::Nothing;
        }
        let key = name.to_ascii_lowercase();
        if self.world.lava_tiles.contains_key(&key) { return ClickResult::Swallowed; }
        if self.world.swamp_tiles.contains_key(&key) {
            if let Some(p) = self.world.place_of(name) {
                self.world.requests.push(Request::ClickTurn {name:name.into(),target:[p.position[0],p.position[1]],at:"KQSwampTile ConnorAction".into()});
                if item.is_some_and(|i| self.world.items.kind(&i.kind).map_or(i.kind.as_str(),|kind|kind.name.as_str()).eq_ignore_ascii_case("INVITEM_Rock")) {
                    self.world.requests.push(Request::ConnorThrowRock {aim:Some(p.position)});
                }
            }
            return ClickResult::Swallowed;
        }
        let feet_text = format!("({:.0}, {:.0}, {:.0})", feet[0], feet[1], feet[2]);
        if let Some(i) = self.world.items.index(name) {
            return self.click_item(i, feet, reach, item);
        }
        if let Some(i) = self.world.chest_index(name) {
            return self.click_chest(i, feet, reach, item);
        }
        if let Some(i) = self.world.object_index(name) {
            return self.click_object(i, feet, reach, item);
        }
        if let Some(i) = self.building_index(name).filter(|_| self.world.door_index(name).is_none()) {
            return self.click_building(i, feet, reach, item);
        }
        let Some(i) = self.world.door_index(name) else {
            let found = self.world.clickables.iter().position(|c| c.name.eq_ignore_ascii_case(name));
            if let Some(i) = found.filter(|&i| self.world.clickables[i].class.eq_ignore_ascii_case("RiverControl")) {
                return self.click_river(i, feet, item);
            }
            // conversation.md rule 5: a character with an info object.
            if let Some(i) = found.filter(|&i| self.world.clickables[i].script.is_some()) {
                if let Some(info) = self.world.conv_infos.iter().find(|f| f.partner().eq_ignore_ascii_case(name)).cloned() {
                    return self.click_partner(i, &info, feet, item);
                }
                return self.click_clickable(i, feet, reach, item);
            }
            match found.map(|i| self.world.clickables[i].clone()) {
                Some(c) if c.gone => self.world.note(format!("click {}: deleted; nothing", c.name)),
                Some(c) if c.collision_type & CLICKABLE != 0 => {
                    let d = distance_to_box(feet, &c.placement, c.min, c.max);
                    self.world.note(format!(
                        "click {} (class {}): Connor at {feet_text}, distance to its box {d:.1}, reach {reach:.0}: {}; not a door, nothing done (only doors in this step)",
                        c.name,
                        c.class,
                        if d < reach { "in reach" } else { "out of reach" }
                    ));
                    return ClickResult::NotADoor;
                }
                Some(c) => self.world.note(format!("click {}: not clickable (collision type {:#x}); nothing", c.name, c.collision_type)),
                None => self.world.note(format!("click {name}: no clickable object by that name; nothing")),
            }
            return ClickResult::Nothing;
        };
        let d = self.world.doors[i].clone();
        if d.collision_type & CLICKABLE == 0 || d.gone {
            self.world.note(format!("click {}: not clickable now (collision type {:#x}); nothing", d.door.name, d.collision_type));
            return ClickResult::Nothing;
        }
        let Some((min, max)) = d.bounds else {
            self.world.note(format!("click {}: no box in BOUNDS.KQ; can't be clicked", d.door.name));
            return ClickResult::Nothing;
        };
        let distance = distance_to_box(feet, &d.door.placement(), min, max);
        let in_reach = distance < reach;
        let state = d.door.state.name();
        let head = format!(
            "click {}: Connor at {feet_text}, distance to its box {distance:.1}, reach {reach:.0} (2 x attackDist): {}; state {state}",
            d.door.name,
            if in_reach { "IN REACH" } else { "OUT OF REACH" }
        );
        let rules = ClickRules { name: &d.door.name, too_far_away_action: d.too_far_away_action };
        let args = match self.script_args(&head, in_reach, item, &rules) {
            Ok(a) => a,
            Err(r) => return r,
        };
        self.world.note(format!("{head}; script arguments: {} {}", d.door.name, args.join(" ")));
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        let called = self.call_door(i, &refs);
        self.click_turn(&d.door.name, &args, called, d.door.placement().position, d.do_not_point_at);
        let mut full = vec![d.door.name.clone()];
        full.extend(args);
        ClickResult::Script(full)
    }

    fn click_river(&mut self, i: usize, feet: [f32; 3], item: Option<&Item>) -> ClickResult {
        let control = self.world.clickables[i].clone();
        let distance = distance_to_box(feet, &control.placement, control.min, control.max);
        if distance >= 1300.0 {
            let line = self.world.connor_remark(TOO_FAR, "too far from river");
            self.world.note(format!("river {}: {distance:.0} from box: {line}", control.name));
            return ClickResult::TooFar;
        }
        let Some(item) = item else {
            let line = self.world.connor_remark(Tuple::new(2000, 13, 14, 0, 1), "river without an item");
            self.world.note(format!("river {}: {line}", control.name));
            return ClickResult::Swallowed;
        };
        let kind = self.world.items.kind(&item.kind).map_or(item.kind.as_str(), |k| k.name.as_str());
        let rusted_kind = if kind.eq_ignore_ascii_case("INVITEM_BrokenShield") {
            "INVITEM_RustedBrokenShield"
        } else if kind.eq_ignore_ascii_case("INVITEM_IronLock") {
            "INVITEM_RustedLock"
        } else {
            self.world.note(format!("river {}: {} is not accepted; nothing", control.name, item.kind));
            return ClickResult::Nothing;
        };
        if self.river_dip.is_some() { return ClickResult::Nothing; }
        let line = self.world.connor_remark(Tuple::new(2000, 8, 7, 16, 1), "river dip part 1");
        self.world.note(format!("river {}: {} accepted; {line}", control.name, item.kind));
        self.river_dip = Some(RiverDip { control: control.name, item: item.object.clone(), rusted_kind, feet, phase: RiverPhase::WaitingForSpeech });
        ClickResult::Swallowed
    }

    /// The turn after a click (`clicking.md` rules 25–33, M4 4a-8): after
    /// a `ConnorAction` call (`args` = `ConnorAction`, `$3`, `$4`; `called`:
    /// a script ran) Connor is asked to turn to `position`, the object's
    /// placement point, unless it has `doNotPointAt` (rule 29). His state
    /// is looked at when the request is applied, after the script's own
    /// requests (rules 27–28). Logs the call kind and the outcome.
    fn click_turn(&mut self, name: &str, args: &[String], called: bool, position: [f32; 3], do_not_point_at: bool) {
        let call = match args.get(1).map(String::as_str) {
            Some(k @ ("do" | "TooFar" | "Special")) => k.to_string(),
            Some(object) => format!("item {object} ({})", args.get(2).map_or("?", |s| s.as_str())),
            None => "none".into(),
        };
        let outcome = if !called {
            "no script, no call: no turn (rule 26)".to_string()
        } else if do_not_point_at {
            "doNotPointAt: no turn (rule 29)".to_string()
        } else {
            let at = format!("click {name} ({call})");
            self.world.requests.push(Request::ClickTurn { name: name.to_string(), target: [position[0], position[1]], at });
            format!(
                "turn to {name} at ({:.0}, {:.0}) asked for; Connor's state is looked at after the script's requests (rules 27-28)",
                position[0], position[1]
            )
        };
        self.world.note(format!("click {name}: call {call}: {outcome}"));
    }

    /// The script arguments of a click (`doors.md` rules 12-14), or what
    /// happened instead (logged).
    fn script_args(&mut self, head: &str, in_reach: bool, item: Option<&Item>, rules: &ClickRules) -> Result<Vec<String>, ClickResult> {
        match (in_reach, item) {
            (true, None) => Ok(vec!["ConnorAction".into(), "do".into(), "do".into()]),
            (true, Some(it)) => {
                let accepts = self.world.accepts_of(rules.name);
                if !accepts.takes(&it.kind, &self.world.items.types) {
                    let remark = self.world.connor_remark(WONT_WORK, "This will not work");
                    self.world.note(format!(
                        "{head}; holds {} ({}): not accepted (accepts {}): {remark}; script not run; no call: no turn (clicking.md rule 26)",
                        it.object,
                        it.kind,
                        describe_accepts(&accepts)
                    ));
                    return Err(ClickResult::Refused);
                }
                // Rule 18: $4 is the item's type name as the type list
                // spells it.
                let kind = self.world.items.kind(&it.kind).map_or_else(|| it.kind.clone(), |t| t.name.clone());
                Ok(vec!["ConnorAction".into(), it.object.clone(), kind])
            }
            (false, _) if rules.too_far_away_action == 0 => {
                let remark = self.world.connor_remark(TOO_FAR, "too far");
                self.world.note(format!("{head}; tooFarAwayAction 0: {remark}; nothing sent; no call: no turn (clicking.md rule 26)"));
                Err(ClickResult::TooFar)
            }
            (false, _) => Ok(vec!["ConnorAction".into(), "TooFar".into(), "TooFar".into()]),
        }
    }

    /// Connor clicks building `i` (`clicking.md` rules 9-12): the calls a
    /// door gets; with no script they are dropped (no remark, no turn).
    fn click_building(&mut self, i: usize, feet: [f32; 3], reach: f32, item: Option<&Item>) -> ClickResult {
        let b = self.world.buildings[i].clone();
        if b.collision_type & CLICKABLE == 0 {
            self.world.note(format!("click building {}: not clickable (type {:#x}); nothing", b.name, b.collision_type));
            return ClickResult::Nothing;
        }
        // Rule 9 (Q75): to the .dig box in the building's own axes.
        let distance = distance_to_box(feet, &b.placement, b.bounds.0, b.bounds.1);
        let in_reach = distance < reach;
        let head = format!(
            "click building {}: Connor at ({:.0}, {:.0}, {:.0}), distance to its .dig box (its own axes) {distance:.1}, reach {reach:.0}: {}",
            b.name,
            feet[0],
            feet[1],
            feet[2],
            if in_reach { "IN REACH" } else { "OUT OF REACH" }
        );
        let rules = ClickRules { name: &b.name, too_far_away_action: b.too_far_away_action };
        let args = match self.script_args(&head, in_reach, item, &rules) {
            Ok(a) => a,
            Err(r) => return r,
        };
        let Some(script) = b.script.clone() else {
            self.world.note(format!("{head}; {} {}: swallowed, no script: nothing happens, no call: no turn (rules 10, 26)", b.name, args.join(" ")));
            return ClickResult::Swallowed;
        };
        let mut all = vec![b.name.clone()];
        all.extend(args);
        self.world.note(format!("{head}; script {script} {}", all.join(" ")));
        self.call_script(&script, &all);
        self.click_turn(&b.name, &all[1..], true, b.placement.position, b.do_not_point_at);
        ClickResult::Script(all)
    }

    /// Connor clicks scripted object `i` (3e-5): as a door (`doors.md`
    /// rules 11-16, `chests.md` rule 11).
    fn click_object(&mut self, i: usize, feet: [f32; 3], reach: f32, item: Option<&Item>) -> ClickResult {
        let o = self.world.objects[i].clone();
        let name = o.name().to_string();
        if o.collision_type & CLICKABLE == 0 || o.hidden {
            self.world.note(format!("click {name}: not clickable now (type {:#x}, hidden {}); nothing", o.collision_type, o.hidden));
            return ClickResult::Nothing;
        }
        let Some((min, max)) = o.bounds else {
            self.world.note(format!("click {name}: no box in BOUNDS.KQ; can't be clicked"));
            return ClickResult::Nothing;
        };
        let distance = distance_to_box(feet, &o.player.placement(), min, max);
        let in_reach = distance < reach;
        let head = format!(
            "click {name} (scripted object): Connor at ({:.0}, {:.0}, {:.0}), distance to its box {distance:.1}, reach {reach:.0}: {}; movement {}",
            feet[0],
            feet[1],
            feet[2],
            if in_reach { "IN REACH" } else { "OUT OF REACH" },
            o.player.movement_name()
        );
        let rules = ClickRules { name: &name, too_far_away_action: o.too_far_away_action };
        let args = match self.script_args(&head, in_reach, item, &rules) {
            Ok(a) => a,
            Err(r) => return r,
        };
        self.world.note(format!("{head}; script arguments: {name} {}", args.join(" ")));
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        let called = self.call_object(i, &refs);
        self.click_turn(&name, &args, called, o.player.placement().position, o.do_not_point_at);
        let mut full = vec![name];
        full.extend(args);
        ClickResult::Script(full)
    }

    /// Connor clicks clickable object `i`, which has a script (3f): as a
    /// door (Q64 a stand-in).
    fn click_clickable(&mut self, i: usize, feet: [f32; 3], reach: f32, item: Option<&Item>) -> ClickResult {
        let c = self.world.clickables[i].clone();
        if c.gone || c.collision_type & CLICKABLE == 0 {
            self.world.note(format!("click {}: deleted or not clickable now (type {:#x}); nothing", c.name, c.collision_type));
            return ClickResult::Nothing;
        }
        let distance = distance_to_box(feet, &c.placement, c.min, c.max);
        let in_reach = distance < reach;
        let head = format!(
            "click {} (class {}, scripted): Connor at ({:.0}, {:.0}, {:.0}), distance to its box {distance:.1}, reach {reach:.0}: {}",
            c.name,
            c.class,
            feet[0],
            feet[1],
            feet[2],
            if in_reach { "IN REACH" } else { "OUT OF REACH" }
        );
        let rules = ClickRules { name: &c.name, too_far_away_action: c.too_far_away_action };
        let args = match self.script_args(&head, in_reach, item, &rules) {
            Ok(a) => a,
            Err(r) => return r,
        };
        self.world.note(format!("{head}; script arguments: {} {}", c.name, args.join(" ")));
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        self.call_clickable(i, &refs);
        // Only clickables with a script come here: always a call.
        self.click_turn(&c.name, &args, true, c.placement.position, c.do_not_point_at);
        let mut full = vec![c.name];
        full.extend(args);
        ClickResult::Script(full)
    }

    /// Connor clicks conversation partner `i` (`conversation.md` rule 5,
    /// M4 4e-4): no reach test; where he stands decides. In a special area
    /// (`box2`…): `ConnorAction Special Special`; else in the start area
    /// (`box0`): in reach whatever the distance (`do do`, or the held item
    /// as usual); else `TooFar TooFar` (`tooFarAwayAction` not looked at).
    /// The turn afterwards as for any click.
    fn click_partner(&mut self, i: usize, info: &kq8_data::conv_info::ConvInfo, feet: [f32; 3], item: Option<&Item>) -> ClickResult {
        let c = self.world.clickables[i].clone();
        if c.gone || c.collision_type & CLICKABLE == 0 {
            self.world.note(format!("click {}: deleted or not clickable now (type {:#x}); nothing", c.name, c.collision_type));
            return ClickResult::Nothing;
        }
        let p = [feet[0], feet[1]];
        let special = info.special_area(p);
        let start = info.in_area(0, p);
        let head = format!(
            "click {} (conversation partner, {}): Connor at ({:.0}, {:.0}, {:.0}): {}",
            c.name,
            info.name,
            feet[0],
            feet[1],
            feet[2],
            match (special, start) {
                (Some(k), _) => format!("in special area box{k}: Special (rule 5.1)"),
                (None, true) => "in the start area box0: in reach whatever the distance (rule 5.2)".to_string(),
                (None, false) => "in no area: TooFar (rule 5.3; tooFarAwayAction not looked at)".to_string(),
            }
        );
        let args = match (special, start) {
            (Some(_), _) => vec!["ConnorAction".to_string(), "Special".into(), "Special".into()],
            (None, true) => {
                let rules = ClickRules { name: &c.name, too_far_away_action: c.too_far_away_action };
                match self.script_args(&head, true, item, &rules) {
                    Ok(a) => a,
                    Err(r) => return r,
                }
            }
            (None, false) => vec!["ConnorAction".to_string(), "TooFar".into(), "TooFar".into()],
        };
        self.world.note(format!("{head}; script arguments: {} {}", c.name, args.join(" ")));
        self.world.conversation_note(format!("{head}: {} {}", c.name, args.join(" ")));
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        self.call_clickable(i, &refs);
        self.click_turn(&c.name, &args, true, c.placement.position, c.do_not_point_at);
        let mut full = vec![c.name];
        full.extend(args);
        ClickResult::Script(full)
    }

    /// Runs clickable `i`'s script with `args` (`$1` is its name).
    fn call_clickable(&mut self, i: usize, args: &[&str]) {
        let c = &self.world.clickables[i];
        let (name, script) = (c.name.clone(), c.script.clone());
        let mut all = vec![name.clone()];
        all.extend(args.iter().map(|a| a.to_string()));
        match script {
            Some(script) => {
                self.world.note(format!("script {script} {}", all.join(" ")));
                self.call_script(&script, &all);
            }
            None => self.world.note(format!("{name} has no script; {} not called", all.join(" "))),
        }
    }

    /// Connor clicks item object `i` (items.md rules 6-8).
    fn click_item(&mut self, i: usize, feet: [f32; 3], reach: f32, item: Option<&Item>) -> ClickResult {
        let o = self.world.items.objects[i].clone();
        if !o.in_world() { return ClickResult::Nothing; }
        let (Some(placement), false) = (o.placement(), o.hidden) else {
            self.world.item_note(format!("click {}: not lying in the world (or hidden); nothing", o.name));
            return ClickResult::Nothing;
        };
        let Some((min, max)) = self.world.items.click_box(&o) else {
            self.world.item_note(format!("click {}: its type's shape has no box in BOUNDS.KQ; can't be clicked", o.name));
            return ClickResult::Nothing;
        };
        let distance = distance_to_box(feet, &placement, min, max);
        let head = format!(
            "click {} ({} x{}): Connor at ({:.0}, {:.0}, {:.0}), distance to its box {distance:.1}, reach {reach:.0}",
            o.name, o.kind, o.quantity, feet[0], feet[1], feet[2]
        );
        if distance >= reach {
            let remark = self.world.connor_remark(TOO_FAR, "too far");
            self.world.item_note(format!("{head}: OUT OF REACH: {remark}; nothing; no call: no turn (clicking.md rule 26)"));
            return ClickResult::TooFar;
        }
        if let Some(it) = item {
            let remark = self.world.connor_remark(WONT_WORK, "This will not work");
            self.world.item_note(format!("{head}: holds {} ({}): items accept nothing: {remark}; no call: no turn (clicking.md rule 26)", it.object, it.kind));
            return ClickResult::Refused;
        }
        let called = self.world.collect_world_item(i, placement.position, &format!("{head}: IN REACH"));
        if let Some((script, args)) = &called {
            self.call_script(script, args);
        }
        let do_args = ["ConnorAction".to_string(), "do".into(), "do".into()];
        self.click_turn(&o.name, &do_args, called.is_some(), placement.position, o.do_not_point_at);
        ClickResult::PickedUp(o.name)
    }

    /// Connor clicks chest `i` (chests.md rules 4-10).
    fn click_chest(&mut self, i: usize, feet: [f32; 3], reach: f32, item: Option<&Item>) -> ClickResult {
        let c = self.world.chests[i].clone();
        let name = c.chest.name.clone();
        if c.collision_type & CLICKABLE == 0 || c.hidden || c.gone {
            self.world.note(format!("click {name}: not clickable now (type {:#x}, hidden {}, deleted {}); nothing", c.collision_type, c.hidden, c.gone));
            return ClickResult::Nothing;
        }
        let Some((min, max)) = c.bounds else {
            self.world.note(format!("click {name}: no box in BOUNDS.KQ; can't be clicked"));
            return ClickResult::Nothing;
        };
        let distance = distance_to_box(feet, &c.chest.placement(), min, max);
        let before = c.chest.state;
        let head = format!(
            "click {name} (chest): Connor at ({:.0}, {:.0}, {:.0}), distance to its box {distance:.1}, reach {reach:.0}",
            feet[0], feet[1], feet[2]
        );
        if distance >= reach {
            let remark = self.world.connor_remark(TOO_FAR, "too far");
            self.world.note(format!("{head}: OUT OF REACH: {remark}; nothing"));
            return ClickResult::TooFar;
        }
        if let Some(it) = item {
            // Rule 5: chests accept no item.
            let remark = self.world.connor_remark(WONT_WORK, "This will not work");
            self.world.note(format!("{head}: holds {} ({}): chests accept nothing: {remark}", it.object, it.kind));
            return ClickResult::Refused;
        }
        let at = format!("chest {name}");
        self.world.note(format!("click {name}: chest: no ConnorAction call: no click turn (clicking.md rule 33)"));
        match before {
            ChestState::Closed => {
                // Rule 7: open plays; the item appears at invLoc / invDir.
                let s = c.chest.settings.clone();
                let opened = self.world.chests[i].chest.play("open");
                let made = s.item.as_ref().map(|kind| self.world.make_world_item(kind, s.quantity, s.item_position, s.item_angles, &at, false));
                self.scripts.finish_host_effects(&mut self.world, &at, 0);
                let (after, what) = match made {
                    Some(Ok(item_name)) => {
                        let line = format!("{at}: made {}", self.world.items.describe(&item_name));
                        self.world.item_note(line);
                        self.world.chests[i].chest.remembered = Some(item_name.clone());
                        (ChestState::Open, format!("item {item_name} put out, remembered"))
                    }
                    Some(Err(e)) => (ChestState::Empty, format!("ERROR item {:?}: {e}; counts as holding nothing (our choice)", s.item)),
                    None => (ChestState::Empty, "holds nothing".to_string()),
                };
                self.world.chests[i].chest.state = after;
                let play = match opened {
                    Ok(()) => "plays 'open'".to_string(),
                    Err(e) => e,
                };
                self.world.note(format!("{head}: IN REACH: 1st click (closed): {play}; {what}; state closed -> {}", after.name()));
            }
            ChestState::Open => {
                // Rule 8: the remembered item goes to Connor, then Take.
                let remembered = self.world.chests[i].chest.remembered.take();
                let what = match remembered.as_deref().and_then(|n| self.world.items.index(n)) {
                    Some(k) => {
                        let o = self.world.items.objects[k].clone();
                        if o.carried_by("Connor") {
                            // The note's stand-in ("Edge cases").
                            format!("item {} already in Connor's inventory: only the state changes", o.name)
                        } else if o.place == Place::Gone {
                            format!("item {} no longer exists", o.name)
                        } else {
                            let count = self.world.items.count("Connor", &o.kind);
                            let lay = o.placement().map(|p| p.position);
                            crate::connor_inventory::receive(&mut self.world, &o.name, lay, "from a chest");
                            let sound = self.world.pickup_sound(&o.kind);
                            let line = format!(
                                "{at}: 2nd click: {} moved into Connor's inventory ({} {count} -> {}); {sound}",
                                o.name,
                                o.kind,
                                self.world.items.count("Connor", &o.kind),
                            );
                            self.world.item_note(line);
                            format!("item {} moved into Connor's inventory", o.name)
                        }
                    }
                    None => format!("remembered item {remembered:?} no longer exists"),
                };
                let take = match c.chest.settings.take.filter(|r| r.said()) {
                    Some(r) => format!("; Take remark {}", self.world.chest_remark(&c, r)),
                    None => "; no Take remark".into(),
                };
                self.world.chests[i].chest.state = ChestState::Empty;
                self.world.note(format!("{head}: IN REACH: 2nd click (open): {what}{take}; state open -> empty"));
            }
            ChestState::Empty => {
                let empty = match c.chest.settings.empty.filter(|r| r.said()) {
                    Some(r) => format!("Empty remark {}", self.world.chest_remark(&c, r)),
                    None => "no Empty remark: nothing".into(),
                };
                self.world.note(format!("{head}: IN REACH: click (empty): {empty}"));
            }
        }
        if before == ChestState::Closed {
            // Registration callbacks are nested inside opening the chest.
            // Finish the click's own remembered-item/state changes first,
            // then deliver movement notices and release deleted names.
            ScriptHost::event_done(&mut self.world);
            self.character_placements();
        }
        ClickResult::Chest { before, after: self.world.chests[i].chest.state }
    }

    /// Lines for `items.log` since the last call.
    pub fn take_item_log(&mut self) -> Vec<String> {
        std::mem::take(&mut self.world.item_log)
    }

    fn deliver_immune_calls(&mut self) {
        for name in std::mem::take(&mut self.world.immune_calls) {
            if !self.call_named(&name, &["ProjImmune"]) {
                self.world.fight_note(&name, "no script: ProjImmune not called (ranged-weapons.md rule 30)");
            }
        }
    }

    /// The events due by `now`, in time order, until none is left: what
    /// they send with delay 0 is handled in the same pass (`anim-scripts.md`
    /// rule 8, Q119).
    fn handle_due(&mut self, now: f64) -> usize {
        let mut handled = 0;
        self.finish_item_events();
        self.character_placements();
        while let Some(e) = self.world.queue.take_due(now) {
            self.handle(e);
            self.finish_item_events();
            self.character_placements();
            handled += 1;
            if handled > 1000 {
                self.world.note("more than 1000 events in one update; the rest wait (a guard of ours)");
                break;
            }
        }
        handled
    }

    /// The viewer has handed over `name`, which a script's `loadKQ` brought
    /// in (after the update that loaded it, before drawing): the events
    /// held for it are handled now, in send order, then what they sent
    /// with delay 0.
    pub fn loaded(&mut self, name: &str) {
        let lower = name.to_ascii_lowercase();
        if !self.world.loading.remove(&lower) {
            return;
        }
        let (states, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.world.deferred_character_states)
            .into_iter().partition(|(who, _, _, _)| who.eq_ignore_ascii_case(name));
        self.world.deferred_character_states = rest;
        for (_, state, words, at) in states {
            if let Some(i) = self.world.character_index(name) {
                let now = self.world.now();
                let actor = &mut self.world.anims[i];
                let line = actor.character.as_mut().unwrap().set_state(&mut actor.player, &state, &words, now);
                self.world.character_note(name, format!("{at}: deferred KQMonster::setState {state} {}: {line}", words.join(" ")));
            } else {
                self.world.note(format!("{at}: deferred KQMonster::setState {name} {state}: loaded character absent; dropped"));
            }
        }
        let (held, rest): (Vec<Pending>, Vec<Pending>) = std::mem::take(&mut self.world.held_for_load).into_iter().partition(|e| e.target.eq_ignore_ascii_case(name));
        self.world.held_for_load = rest;
        for e in held {
            self.world.note(format!("event {} {} to {name}: handed over now, the held event is handled", e.kind, e.data.join(" ")));
            self.handle(e);
        }
        self.handle_due(self.world.now());
    }

    /// One update (15 per second): events due, then the doors move; then
    /// the events sent meanwhile with delay 0 (the ends of movements,
    /// `EndLoop`, `Cue 300`, scripts' `sendEvent 0`), before the frame is
    /// drawn (`anim-scripts.md` rule 8, Q119; M4 4e-10).
    pub fn update(&mut self) {
        self.world.variables_changed(&self.scripts.vars);
        let now = self.world.now();
        self.world.terrain_hazards.rearm(now);
        self.handle_due(now);
        self.world.help_prompts.service_at(now as f32, false);
        self.world.characters_due(now);
        self.talk_step(now);
        self.river_step(now);
        // M5 5g-2: the potions' whole seconds (potions.md rule 33).
        crate::connor_inventory::timers(&mut self.world);
        // M5 5g-9: what the characters are told (potions.md rule 26).
        self.world.note_connor_report();
        // M6 6a-1: the hook icon (ropeandhook.md rule 7).
        self.world.rope_icon_step();
        // M5 5g-7: Clarity's Reveal calls (potions.md rule 31).
        for (name, on) in std::mem::take(&mut self.world.reveal_calls) {
            self.world.swamp_reveal(&name, on);
            let word = if on { "True" } else { "False" };
            let line = if self.call_named(&name, &["Reveal", word]) { format!("{name}: its script gets Reveal {word}") } else { format!("{name}: no script: Reveal {word} not called") };
            self.world.item_note(format!("clarity: {line} (potions.md rule 31)"));
        }
        let dt = (1.0 / crate::UPDATES_PER_SECOND) as f32;
        for i in 0..self.world.doors.len() {
            let a = self.world.doors[i].door.advance(dt);
            let d = &self.world.doors[i].door;
            let name = d.name.clone();
            if a.from != a.to {
                let line = format!(
                    "door {name}: movement {} phase {:.4} -> {:.4} frame {} turn {:.2} deg state {}",
                    a.finished_movement.as_deref().unwrap_or(d.movement_name()),
                    a.from,
                    a.to,
                    d.movement().map_or(0, |m| m.frame_at(a.to)),
                    turn_degrees(&d.movement().map_or_else(crate::door::identity, |m| m.turn_at_frame(m.frame_at(a.to)))),
                    d.state.name()
                );
                self.world.note(line);
            }
            let at = self.world.doors[i].door.player.base.position;
            for cue in &a.cues {
                let what = self.world.cue_action(&name, &format!("door {name}"), cue, at);
                self.world.note(format!("door {name}: cue '{cue}' fires ({what})"));
            }
            if let Some(st) = &a.started {
                let line = started_line(&format!("door {name}"), st, &self.world.doors[i].door.player.movements, "rule 8: the movement before it ended");
                self.world.note(line);
            }
            if let Some(p) = &a.problem {
                self.world.note(format!("door {name}: {p}"));
            }
            if let Some(m) = &a.finished_movement {
                let d = &self.world.doors[i].door;
                self.world.note(format!(
                    "door {name}: movement '{m}' finished; state {}, shows '{}' (frame {}, turn {:.2} deg){}",
                    d.state.name(),
                    d.movement_name(),
                    d.frame(),
                    turn_degrees(&d.turn()),
                    a.finished.map_or(String::new(), |c| format!("; calls its script with {c}"))
                ));
            }
            if let Some(call) = a.finished {
                self.call_door(i, &[call]);
            }
            // clicking.md rule 21: after Open/Close, EndLoop through the queue.
            if let Some(m) = &a.finished_movement {
                let has_script = self.world.doors[i].script.is_some();
                self.world.movement_ended(&name, m, has_script);
            }
        }
        for i in 0..self.world.chests.len() {
            let a = self.world.chests[i].chest.advance(dt);
            let c = &self.world.chests[i].chest;
            let name = c.name.clone();
            if a.from != a.to {
                let line = format!("chest {name}: movement {} phase {:.4} -> {:.4} frame {}", c.movement_name(), a.from, a.to, c.frame());
                self.world.note(line);
            }
            let at = self.world.chests[i].chest.placement().position;
            for cue in &a.cues {
                let what = self.world.cue_action(&name, &format!("chest {name}"), cue, at);
                self.world.note(format!("chest {name}: cue '{cue}' fires ({what})"));
            }
            if let Some(st) = &a.started {
                let why = if a.finished.is_some() { "rule 8: the movement before it ended" } else { "rule 3: no current movement name" };
                let line = started_line(&format!("chest {name}"), st, &self.world.chests[i].chest.player.movements, why);
                self.world.note(line);
            }
            if let Some(m) = a.finished {
                // chests.md rule 6, clicking.md rule 21: EndLoop through the queue.
                let after = if a.started.is_some() { "the waiting movement plays" } else { "stays on its last frame" };
                self.world.note(format!("chest {name}: movement '{m}' finished; {after}"));
                let has_script = self.world.chests[i].script.is_some();
                self.world.movement_ended(&name, &m, has_script);
            }
        }
        for i in 0..self.world.objects.len() {
            let a = self.world.objects[i].player.advance(dt);
            let p = &self.world.objects[i].player;
            let name = p.name.clone();
            if a.from != a.to {
                let line = format!("object {name}: movement {} phase {:.4} -> {:.4} frame {}", p.movement_name(), a.from, a.to, p.frame());
                self.world.note(line);
            }
            let at = self.world.objects[i].player.placement().position;
            for cue in &a.cues {
                let what = self.world.cue_action(&name, &format!("object {name}"), cue, at);
                self.world.note(format!("object {name}: cue '{cue}' fires ({what})"));
            }
            if let Some(st) = &a.started {
                let why = if a.finished.is_some() { "rule 8: the movement before it ended" } else { "rule 3: no current movement name" };
                let line = started_line(&format!("object {name}"), st, &self.world.objects[i].player.movements, why);
                self.world.note(line);
            }
            if let Some(m) = a.finished {
                if self.world.objects[i].player.once {
                    self.anim_once_ended(i, &m);
                    continue;
                }
                // anim-scripts.md rule 8, clicking.md rule 21: EndLoop
                // through the queue, naming the movement that ended.
                let after = if a.started.is_some() { "the waiting movement plays" } else { "stays on its last frame" };
                self.world.note(format!("object {name}: movement '{m}' finished; {after}"));
                let has_script = self.world.objects[i].script.is_some();
                self.world.movement_ended(&name, &m, has_script);
            }
        }
        // The other animated objects (3i-4): only starts, cues and ends
        // are logged here (their phases go to anim.log).
        let now = self.world.now();
        let update = self.world.updates;
        for i in 0..self.world.anims.len() {
            if self.world.anims[i].gone {
                continue;
            }
            let tile = self.world.push_tiles.as_ref().is_some_and(|tiles|
                tiles.cells.contains_key(&self.world.anims[i].player.name.to_ascii_lowercase()));
            let tile_last_step = if tile {
                self.world.anims[i].player.movement()
                    .filter(|m| ["up", "down", "left", "right"].iter().any(|n| m.name.eq_ignore_ascii_case(n)))
                    .map(|m| m.turn_at_frame(m.frames().saturating_sub(1)).p)
            } else { None };
            // A character (M4 4d-3): its states drive the player, and only
            // while near or far (characters.md rule 11).
            let in_range = self.world.characters_in_range.contains(&self.world.anims[i].player.name.to_ascii_lowercase());
            let connor_at = self.world.connor_at.map(|p| [p[0], p[1]]);
            let obj = &mut self.world.anims[i];
            let heading_before = obj.player.base.rotation;
            let (a, notes) = match obj.character.as_deref_mut() {
                Some(c) => {
                    c.in_range = in_range;
                    c.connor_at = connor_at;
                    let step = c.update(&mut obj.player, now, dt, update);
                    match step.played {
                        Some(a) => (a, step.notes),
                        None => continue,
                    }
                }
                None => (obj.player.advance(dt), Vec::new()),
            };
            if a.finished.is_some() {
                if let Some(step) = tile_last_step {
                    let rotation = obj.player.base.rotation;
                    for j in 0..3 {
                        obj.player.base.position[j] += (0..3).map(|k| step[k] * rotation[k][j]).sum::<f32>();
                    }
                }
            }
            if obj.character.is_some() && obj.player.base.rotation != heading_before {
                let p = obj.player.base.position;
                self.character_traps(i, p, p, false);
                self.character_placements();
            }
            let who = self.world.anims[i].player.name.clone();
            for n in notes {
                // M5 5c: the character's own fight lines go to fight.log too.
                match n.strip_prefix("fight: ") {
                    Some(f) => self.world.fight_note(&who, f),
                    None => self.world.character_note(&who, n),
                }
            }
            // A character's click box is where the character is (after a
            // script's `move` or a turn, M4 4d-4).
            if self.world.anims[i].character.is_some() || tile {
                let now_at = self.world.anims[i].player.placement();
                if let Some(c) = self.world.clickables.iter_mut().find(|c| c.name.eq_ignore_ascii_case(&who)) {
                    c.placement = now_at;
                }
            }
            let p = &self.world.anims[i].player;
            let (name, at) = (p.name.clone(), p.placement().position);
            for cue in &a.cues {
                // fighting.md rule 13 (M5 5c): a fighter's `Do` cue.
                if cue.trim().eq_ignore_ascii_case("do") && self.world.anims[i].character.as_deref().is_some_and(|c| c.fight.is_some()) {
                    self.world.character_do(i);
                    continue;
                }
                let what = self.world.cue_action(&name, &format!("object {name}"), cue, at);
                self.world.note(format!("object {name}: cue '{cue}' fires ({what})"));
            }
            if let Some(st) = &a.started {
                let why = if a.finished.is_some() { "rule 8: the movement before it ended" } else { "rule 3: no current movement name" };
                let line = started_line(&format!("object {name}"), st, &self.world.anims[i].player.movements, why);
                self.world.note(line);
            }
            if let Some(m) = a.finished {
                // anim-scripts.md rule 11 (M5 5d-1): a KQAnimOnce's end.
                if self.world.anims[i].player.once {
                    let kind = self.world.object_die_kind(&name);
                    self.world.note(format!("object {name} (KQAnimOnce): movement '{m}' finished: its script gets Die {kind} (rules 11, 20)"));
                    if !self.call_named(&name, &["Die", kind]) {
                        self.world.note(format!("object {name} (KQAnimOnce): no script; Die not called"));
                    }
                    self.world.report_end(&name, &m, false);
                    if self.world.anims[i].player.delete_when_done {
                        let at = format!("{name}: KQAnimOnce done");
                        if self.world.delete_one(&name, &at) {
                            self.world.note(format!("object {name} (KQAnimOnce): deleted (setDeleteWhenDone, rule 11.3)"));
                        }
                    }
                    continue;
                }
                let after = if a.started.is_some() { "the waiting movement plays" } else { "stays on its last frame" };
                self.world.note(format!("object {name}: movement '{m}' finished; {after}"));
                let w = &self.world;
                let has_script = w.anims[i].script.is_some()
                    || w.clickables.iter().any(|c| c.script.is_some() && c.name.eq_ignore_ascii_case(&name))
                    || w.monsters.iter().any(|monster| monster.script.is_some() && monster.name.eq_ignore_ascii_case(&name));
                self.world.movement_ended(&name, &m, has_script);
                // fighting.md rule 32 (M5 5c-7): its die movement ended.
                self.world.lava_ended(i, &m);
                let dying = self.world.anims[i].character.as_deref().and_then(|c| c.fight.as_ref()).and_then(|f| f.dying.clone());
                if m.eq_ignore_ascii_case("die") && self.world.anims[i].character.as_deref()
                    .is_some_and(|c| c.dragon_body && c.state == crate::character::State::Die) {
                    let name = self.world.dragon_body_death_ended(i);
                    self.call_named(&name, &["Init"]);
                } else if dying.flatten().is_some_and(|d| d.eq_ignore_ascii_case(&m)) {
                    if !self.world.tower_fall_end(i, &m) {
                        self.world.death_ended(i, now);
                    }
                }
            }
        }
        // fighting.md rules 31, 31a: `NewInvItem` is the item a death made
        // last (before the `Die` calls that may read it).
        if let Some(item) = self.world.new_inv_item.take() {
            self.world.note(format!("NewInvItem = {item} (made by a death, fighting.md rules 31, 31a)"));
            self.scripts.vars.set("NewInvItem", item);
        }
        // doors.md rule 21: an ordinary object hit of zero sends
        // ProjImmune before Die when its health was already below zero.
        self.deliver_immune_calls();
        // Rule 32.3: the dead's scripts get `Die <kind>`.
        for (name, kind) in std::mem::take(&mut self.world.die_calls) {
            if !self.call_named(&name, &["Die", kind]) {
                self.world.fight_note(&name, format!("no script: Die {kind} not called (rule 32)"));
            }
            // anim-scripts.md rule 38 (Q162): a dead character is removed
            // after its own `Die`; its corpse has no name of its own.
            if self.world.anims.iter().any(|a| a.gone && a.character.is_some() && a.player.name.eq_ignore_ascii_case(&name)) {
                self.world.remove_event_receiver(&name);
                self.world.deleted.insert(name.to_ascii_lowercase());
            }
        }
        // rockHit.cs asks for the projectile's final placement before
        // dropping one inventory rock there. Keep it resolvable only
        // during its callback, even when several land on the same tick.
        for (name, script, event, position) in std::mem::take(&mut self.world.projectile_calls) {
            self.world.projectile_caller = Some((name.clone(), position));
            self.call_script(&script, &[name, event.into()]);
            self.world.projectile_caller = None;
        }
        // azriel-hammer.md rule 8 (M6 6b-2): the hammer on the lever.
        for name in std::mem::take(&mut self.world.hammer_calls) {
            if !self.call_named(&name, &["ConnorAction"]) {
                self.world.fight_note(&name, "no script: ConnorAction from the hammer not called (azriel-hammer.md rule 8)");
            }
        }
        // characters.md rule 15 (Q156): state changes, handled below.
        self.world.state_changes();
        // Thrown items fly after the characters' movers (M5 5e-1:
        // `Active::flights_step`, called with the buildings and objects).
        // Q119: nothing sent with delay 0 waits for the next update.
        let late = self.handle_due(now);
        if late > 0 {
            self.world.note(format!("{late} event(s) sent with delay 0 during this update handled before drawing (anim-scripts.md rule 8, Q119)"));
        }
        self.world.characters_due(now);
        for op in &mut self.world.terrain_changes.heights {
            if op.elapsed < op.frames { op.elapsed += 1; }
        }
        self.world.updates += 1;
        // The existing recreation scheduler is fixed at 15 updates/second;
        // Q208 establishes f32 time, not that scheduler's historical accuracy.
        self.world.simulation_time += (1.0 / crate::UPDATES_PER_SECOND) as f32;
    }

    fn river_step(&mut self, now: f64) {
        let Some(mut dip) = self.river_dip.take() else { return };
        let mut finished = false;
        match &mut dip.phase {
            RiverPhase::WaitingForSpeech => {}
            RiverPhase::Preparing { at } if now >= *at => {
                let movement = if dip.rusted_kind == "INVITEM_RustedBrokenShield" { "dipShield" } else { "dipLock" };
                self.world.requests.push(Request::ConnorSpecial {
                    items: format!("away,AnimList=river.anm,AnimListOn,{movement},AnimListOff,out"),
                    at: format!("RiverControl {}", dip.control),
                });
                self.world.note(format!("river {}: Connor starts {movement}", dip.control));
                dip.phase = RiverPhase::Playing { convert_at: now + 3.0, entered: false, converted: false };
            }
            RiverPhase::Playing { convert_at, entered, converted } => {
                if self.world.connor_state == Some(crate::character::state_number::SPECIAL) {
                    *entered = true;
                }
                if !*converted && now >= *convert_at {
                    let at = format!("RiverControl {}", dip.control);
                    if self.world.request_item_deletion(&dip.item, &at) {
                        match self.world.items.make(dip.rusted_kind, 1, Place::Carried(CONNOR.into())) {
                            Ok(item) => {
                                let name = item.name.clone();
                                self.world.known.insert(name.to_ascii_lowercase());
                                self.world.register_event_receiver(&name);
                                crate::connor_inventory::receive(&mut self.world, &name, None, &at);
                                self.world.item_note(format!("{at}: {} became {name} ({})", dip.item, dip.rusted_kind));
                            }
                            Err(problem) => self.world.item_note(format!("{at}: could not make {}: {problem}", dip.rusted_kind)),
                        }
                        self.finish_item_events();
                        let key = format!("DeadCity::RiverControl::{}::Used", dip.control);
                        if self.scripts.vars.get(&key) != Some("true") {
                            self.scripts.vars.set(&key, "true".into());
                            self.world.queue.send(now, 0.0, CONNOR, "KQStatsChangeRequestEvent", &["0".into(),"0".into(),"0".into(),"0".into(),"2000".into()], &at);
                            self.handle_due(now);
                        }
                        let line = self.world.connor_remark(Tuple::new(2000, 8, 7, 16, 2), "river dip part 2");
                        self.world.note(format!("{at}: {line}"));
                    }
                    *converted = true;
                }
                if *entered && *converted && self.world.connor_state != Some(crate::character::state_number::SPECIAL) {
                    self.world.requests.push(Request::HandsOff { on: false, at: format!("RiverControl {} out ended", dip.control) });
                    self.world.requests.push(Request::CameraFollow { connor: true, at: format!("RiverControl {} out ended", dip.control) });
                    self.world.note(format!("river {}: out ended; controls restored", dip.control));
                    finished = true;
                }
            }
            RiverPhase::Preparing { .. } => {}
        }
        if !finished { self.river_dip = Some(dip); }
    }

    /// Remarks and speech, once per update after the events (M4 4a-2,
    /// `talking.md` rules 7, 10-11): waits after a turn, lines ending and
    /// starting, mouth changes; then each finished line's `TalkComplete`.
    fn talk_step(&mut self, now: f64) {
        // Rule 10: captions follow the console variable (Options.cs).
        let captions = self.scripts.vars.get("Options::Captions") == Some("true");
        let mut talk = std::mem::take(&mut self.world.talk);
        let w = &self.world;
        let exists = |name: &str| w.known.contains(&name.to_ascii_lowercase()) && !w.is_gone(name);
        let fresh = talk.events.len();
        let finished = talk.update(now, captions, &exists);
        // Characters (M4 4d-5, characters.md rules 25-28): each mouth code
        // and line end.
        for e in &talk.events {
            match e {
                // conversation.md rule 18: Connor's gesture codes, for his
                // walker (the caller's).
                crate::talk::TalkEvent::Mouth { speaker, shape: shape @ 8..=16, .. } if speaker.eq_ignore_ascii_case(CONNOR) => {
                    if !self.world.first_person {
                        self.world.connor_gestures.push(*shape);
                    }
                }
                crate::talk::TalkEvent::Mouth { speaker, shape, .. } => {
                    if let Some(i) = self.world.character_index(speaker) {
                        self.world.start_up_character(i, &format!("lip-sync code {shape}"));
                        let a = &mut self.world.anims[i];
                        let line = a.character.as_mut().unwrap().mouth_code(&mut a.player, *shape);
                        self.world.character_note(speaker, line);
                    }
                }
                crate::talk::TalkEvent::End { speaker, .. } => {
                    if let Some(i) = self.world.character_index(speaker) {
                        let c = self.world.anims[i].character.as_mut().unwrap();
                        if c.mouth_moves {
                            // talking.md rule 18a (Q179): the shape back
                            // to 0 is the texture mouth, which he hasn't.
                            self.world.character_note(speaker, "line ended: nothing, the last pose stays (talking.md rule 18a)");
                        } else if !c.geometry && c.mouth != 0 {
                            c.mouth = 0;
                            self.world.character_note(speaker, "line ended: mouth shape 0 (rule 25)");
                        }
                    }
                }
                _ => {}
            }
        }
        let goodbyes = std::mem::take(&mut talk.goodbyes_ended);
        // conversation.md rule 14: a conversation line with a camera number.
        let cuts: Vec<(String, u32, u64)> = talk.events[fresh..]
            .iter()
            .filter_map(|e| match e {
                crate::talk::TalkEvent::Start { issuer, camera: Some(n), conv: true, id, .. } => Some((issuer.clone(), *n, *id)),
                _ => None,
            })
            .collect();
        self.world.talk = talk;
        for (partner, n, id) in cuts {
            self.conversation_camera(&partner, n, id);
        }
        for f in finished {
            if f.issuer == CONNOR && f.tuple == Tuple::new(2000, 8, 7, 16, 1) {
                if let Some(dip) = self.river_dip.as_mut().filter(|dip| matches!(dip.phase, RiverPhase::WaitingForSpeech)) {
                    let feet = dip.feet;
                    let at = format!("RiverControl {}", dip.control);
                    let spot = [feet[0] + 200.0, feet[1] + 3700.0, feet[2] + 1400.0];
                    let aim = [feet[0] - spot[0], feet[1] - spot[1], feet[2] - spot[2]];
                    let (tilt, heading) = crate::camera::view_angles(aim);
                    self.world.requests.push(Request::ClickTurn { name: dip.control.clone(), target: [feet[0], feet[1] + 1300.0], at: at.clone() });
                    self.world.requests.push(Request::HandsOff { on: true, at: at.clone() });
                    self.world.requests.push(Request::CameraFollow { connor: false, at: at.clone() });
                    self.world.requests.push(Request::Move { who: "KQCamera".into(), flags: 0, position: spot, turn: [tilt, 0.0, heading], at });
                    dip.phase = RiverPhase::Preparing { at: now + 0.5 };
                }
            }
            // conversation.md rule 15: the conversation's last line ends
            // Connor's talk state, TalkExit before its TalkComplete.
            let ends = f.conv && f.conv_end && self.world.conversation.as_ref().is_some_and(|c| c.entered() && c.partner.eq_ignore_ascii_case(&f.issuer));
            if ends {
                self.conversation_leave("the conversation's last line ended", true);
            }
            // talking.md rule 13a (Q117): the line marked last of a speak in
            // a character's queue: Stop and Wait, before its TalkComplete.
            if f.last && !self.world.tower_speech_ended(&f.issuer, f.tuple) {
                if let Some(i) = self.world.character_index(&f.issuer) {
                    self.world.start_up_character(i, "the end of its speak");
                    let a = &mut self.world.anims[i];
                    let line = a.character.as_mut().unwrap().after_speech(&mut a.player);
                    let name = a.player.name.clone();
                    self.world.character_note(&name, format!("line #{}: {line}", f.id));
                }
            }
            self.talk_complete(&f, now);
        }
        // Rule 22: a goodbye ended: TalkExit (no TalkComplete).
        for partner in goodbyes {
            self.talk_exit(&partner);
        }
    }

    /// Rule 13: after every line, `TalkComplete <file> <noun> <verb>
    /// <case> <sequence>` to the issuer's own script at once (never
    /// Connor's: he has none), and through the event queue to every
    /// object registered with `stateChangeNotify` for the issuer. A
    /// registration of the issuer for itself is skipped: that is the
    /// message coming back from the group ("Do not reproduce": the
    /// original decided this by a reused address and sometimes swallowed
    /// the next line's message; ours never does).
    fn talk_complete(&mut self, f: &Finished, now: f64) {
        let t = f.tuple;
        let data: Vec<String> = [t.file as u32, t.noun as u32, t.verb as u32, t.case as u32, t.seq as u32].iter().map(u32::to_string).collect();
        let mut args = vec!["TalkComplete"];
        args.extend(data.iter().map(String::as_str));
        let issuer = f.issuer.clone();
        let own = if issuer == CONNOR {
            "Connor has no script (rule 13)".to_string()
        } else if self.call_named(&issuer, &args) {
            "its own script ran".to_string()
        } else {
            "no script of its own".to_string()
        };
        let recipients = self.world.notify.get(&issuer.to_ascii_lowercase()).cloned().unwrap_or_default();
        let mut sent = Vec::new();
        for r in recipients {
            if r.eq_ignore_ascii_case(&issuer) {
                sent.push(format!("{r}: skipped (the issuer itself: the message coming back from its group)"));
                continue;
            }
            self.world.queue.send(now, 0.0, &r, "TalkComplete", &data, &format!("line #{} of {issuer}", f.id));
            sent.push(format!("{r}: queued"));
        }
        let line = format!(
            "{issuer}: TalkComplete {} (line #{}): {own}; notify group: {}",
            data.join(" "),
            f.id,
            if sent.is_empty() { "nobody".to_string() } else { sent.join(", ") }
        );
        self.world.talk.log.push(format!("t {now:8.3}: {line}"));
        self.world.note(line);
    }

    /// A `KQAnimOnce`'s movement ended (`anim-scripts.md` rule 11): its
    /// script gets `Die`, its listener `Cue 300 0 <movement>`, then it is
    /// deleted if `setDeleteWhenDone` asked. No `EndLoop`, no waiting
    /// movement.
    fn anim_once_ended(&mut self, i: usize, movement: &str) {
        let name = self.world.objects[i].name().to_string();
        let kind = self.world.object_die_kind(&name);
        self.world.note(format!("object {name} (KQAnimOnce): movement '{movement}' finished: its script gets Die {kind} (rules 11, 20)"));
        self.call_object(i, &["Die", kind]);
        self.world.report_end(&name, movement, false);
        if self.world.objects[i].delete_when_done {
            let at = format!("{name}: KQAnimOnce done");
            if self.world.delete_one(&name, &at) {
                self.world.note(format!("object {name} (KQAnimOnce): deleted (setDeleteWhenDone, rule 11.3)"));
            } else {
                self.world.note(format!("object {name} (KQAnimOnce): setDeleteWhenDone, but already deleted (by its script)"));
            }
        }
    }

    fn handle(&mut self, e: Pending) {
        if !self.world.queue.deliverable(&e) {
            self.world.note(format!("saved event {} to {} discarded: receiver lifetime absent",e.kind,e.target));
            return;
        }
        let from = if e.from.is_empty() { String::new() } else { format!(" (sent by {})", e.from) };
        if e.kind == TRAP_LOOKUP_EVENT || e.kind == "__kq8_trap_lookup" {
            self.world.resolve_saved_listener(&e.target);
            let trap = self.world.trap_index(&e.target).filter(|&i| {
                let t = &self.world.traps[i];
                !t.gone && t.settings.lookup_call && t.settings.script.is_some() && !self.world.is_gone(&e.target)
            });
            if let Some(i) = trap {
                self.world.note(format!("trap {}: Lookup notice delivered{from}", e.target));
                self.call_trap(i, &["Lookup"]);
            } else {
                self.world.note(format!("trap {}: Lookup notice dropped (no live flagged scripted trap){from}", e.target));
            }
            return;
        }
        // sound.md rule 57f: a script's push or pop, now due.
        if e.target == MUSIC_TARGET {
            let name = e.data.first().cloned().unwrap_or_default();
            let req = match crate::events::canonical_kind(&e.kind) {"KQMusicPushEvent"=>MusicRequest::Push(name),"KQMusicPopEvent"=>MusicRequest::Pop(name),"KQMusicPlayEvent"=>MusicRequest::Play(name),_=>{self.world.note(format!("unsupported music event {}",e.kind));return;}};
            self.world.note(format!("{} now due{from}: handed to the music", req.describe()));
            self.world.music.push(req);
            return;
        }
        // talking.md rule 13: a notify group's TalkComplete, a moment after
        // the line ended.
        if crate::events::canonical_kind(&e.kind) == "KQTalkMessageCompleteEvent" {
            let line = if self.world.is_gone(&e.target) {
                "deleted; dropped".to_string()
            } else {
                let mut args = vec!["TalkComplete"];
                args.extend(e.data.iter().map(String::as_str));
                if self.call_named(&e.target, &args) { "its script ran".to_string() } else { "no object with a script by that name; dropped".to_string() }
            };
            let line = format!("TalkComplete {} to {}{from}: {line}", e.data.join(" "), e.target);
            self.world.talk.log.push(format!("t {:8.3}: {line}", self.world.now()));
            self.world.note(line);
            return;
        }
        // characters.md rule 15 (Q156): `$3` who changed, `$4` old, `$5` new.
        if crate::events::canonical_kind(&e.kind) == "KQStateChangeNotifyEvent" {
            let line = if self.world.is_gone(&e.target) {
                "deleted; dropped".to_string()
            } else {
                self.world.tower_notified(&e.target, &e.data);
                let mut args = vec!["StateChange"];
                args.extend(e.data.iter().map(String::as_str));
                if self.call_named(&e.target, &args) { "its script ran".to_string() } else { "no object with a script by that name; dropped".to_string() }
            };
            self.world.note(format!("StateChange {} to {}{from}: {line}", e.data.join(" "), e.target));
            return;
        }
        // clicking.md rule 21: reserved cue numbers.
        if e.kind == "KQCueEvent" && !self.world.is_gone(&e.target) {
            if self.world.lava_cue(&e.target, &e.data) { return; }
            if let Some(i) = self.world.trap_index(&e.target).filter(|&i| self.world.traps[i].settings.spirit.is_some()) {
                let cue = e.data.first().map_or(0, |n| number_value(n) as i32);
                let was = std::mem::replace(&mut self.world.in_trap,true);
                self.world.spirit_cue(i,cue,&e.from);
                self.world.in_trap = was;
                return;
            }
            if self.world.tower_cue(&e.target, e.data.first()) {
                return;
            }
            match e.data.first().map(String::as_str) {
                Some(CUE_END_LOOP) => {
                    let m = e.data.get(2).cloned().unwrap_or_default();
                    self.world.note(format!("KQCueEvent {CUE_END_LOOP} to {}{from}: EndLoop {m}", e.target));
                    if !self.call_named(&e.target, &["EndLoop", &m]) {
                        self.world.note(format!("{}: no object with a script by that name; EndLoop dropped", e.target));
                    }
                    return;
                }
                Some(CUE_PROJECTILE) => {
                    self.world.object_projectile_cue(&e.target,&e.data);
                    let args=cue_args(&e.data);
                    self.call_named(&e.target,&args.iter().map(String::as_str).collect::<Vec<_>>());
                    return;
                }
                _ => {}
            }
        }
        if let Some(i) = self.world.trap_index(&e.target) {
            let was = std::mem::replace(&mut self.world.in_trap, true);
            if e.kind == "KQCueEvent" {
                // traps.md rule 14, as doors (rule 23).
                let args = cue_args(&e.data);
                self.world.note(format!("KQCueEvent {} to trap {}{from}", e.data.join(" "), e.target));
                let refs: Vec<&str> = args.iter().map(String::as_str).collect();
                self.call_trap(i, &refs);
            } else {
                self.world.note(format!("event {} {} to trap {}{from}: not handled for traps", e.kind, e.data.join(" "), e.target));
            }
            self.world.in_trap = was;
            return;
        }
        if self.world.is_gone(&e.target) {
            self.world.note(format!("event {} {} to {}{from}: deleted; dropped", e.kind, e.data.join(" "), e.target));
            return;
        }
        if self.world.loading.contains(&e.target.to_ascii_lowercase()) {
            self.world.note(format!("event {} {} to {}{from}: loaded by loadKQ, handed over after this update: held until then (objects.md \"Where a world's objects come from\" rule 6)", e.kind, e.data.join(" "), e.target));
            self.world.held_for_load.push(e);
            return;
        }
        if e.kind == "KQStatsChangeRequestEvent" {
            self.stats_change(&e, &from);
            return;
        }
        if e.kind == "KQAttackEvent" {
            self.world.scripted_attack(&e.target, &e.data, &e.from);
            self.deliver_immune_calls();
            return;
        }
        // objects.md "Loops that move the whole object" rule 3 (batch 2,
        // D-1): on an object it is a `move` with the same flag bits; only
        // 7 numbers are read after the flags (the 8th is ignored).
        if e.kind == "KQMoveEvent" && e.target.eq_ignore_ascii_case(CONNOR) {
            let mut words = vec!["move".to_string(), CONNOR.to_string()];
            words.extend(e.data.iter().take(7).cloned());
            self.world.move_command(&words, &format!("KQMoveEvent{from}"));
            return;
        }
        if e.kind == "KQMoveEvent" && !e.target.eq_ignore_ascii_case(CONNOR) && !e.target.eq_ignore_ascii_case("KQCamera") {
            // Q176 (answered; I-2 not built, the user's choice
            // 2026-10-31): in the original a relative move from the
            // object's own cue nearly cancels its loop's leftover (the
            // death-hall stones keep +0.011 a cycle, about 18 units an
            // hour). We draw a loop's pose from its phase, so there is no
            // leftover and the stones stay level; the move is not applied.
            let own_cue = e.from.eq_ignore_ascii_case(&format!("a cue of {}", e.target));
            if own_cue && e.data.first().is_some_and(|f| number_value(f) as u32 & 1 != 0) {
                self.world.note(format!("KQMoveEvent {} to {}{from}: a relative move from its own loop's cue: not applied, our loops leave no leftover (stand-in, Q176)", e.data.join(" "), e.target));
                return;
            }
            let mut words = vec!["move".to_string(), e.target.clone()];
            words.extend(e.data.iter().take(7).cloned());
            let at = format!("KQMoveEvent{from}");
            self.world.move_command(&words, &at);
            return;
        }
        // anim-scripts.md rules 4-5: Connor takes the request as every
        // animated object does; his walker is the viewer's.
        if e.kind == "KQAnimPlayEvent" && e.target.eq_ignore_ascii_case(CONNOR) {
            let movement = e.data.first().cloned().unwrap_or_default();
            self.world.note(format!("KQAnimPlayEvent {movement} to Connor{from}: handed to his walker (anim-scripts.md rules 4-5)"));
            self.world.requests.push(Request::ConnorAnim { movement, at: format!("KQAnimPlayEvent{from}") });
            return;
        }
        // anim-scripts.md rule 4 for the other animated objects (3i-4).
        if let Some(i) = self.world.anim_index(&e.target).filter(|_| e.kind == "KQAnimPlayEvent") {
            if self.world.lava_tiles.get(&e.target.to_ascii_lowercase()).is_some_and(|t| !t.accepts_animation_event()) {
                self.world.note(format!("{}: stale platform animation event {} suppressed", e.target, e.data.join(" ")));
                return;
            }
            self.world.start_up_character(i, &format!("KQAnimPlayEvent {}", e.data.join(" ")));
            let line = anim_request(&mut self.world.anims[i].player, &e.data, &format!("object {}", e.target), &from);
            self.world.note(line);
            return;
        }
        // A cue to a character (or another animated object) with a script:
        // its own script gets `Cue …`, as for objects (anim-scripts.md
        // rule 37: the ravens' `Cue 10`; Daventry's Shadow gets `Cue 10`
        // from `sdwtrap1.cs`).
        if e.kind == "KQCueEvent" && self.world.anim_index(&e.target).is_some_and(|i| self.world.anims[i].script.is_some()) {
            let args = cue_args(&e.data);
            self.world.note(format!("KQCueEvent {} to {}{from}", e.data.join(" "), e.target));
            let refs: Vec<&str> = args.iter().map(String::as_str).collect();
            self.call_named(&e.target, &refs);
            return;
        }
        if let Some(i) = self.world.clickables.iter().position(|c| c.script.is_some() && c.name.eq_ignore_ascii_case(&e.target)) {
            if e.kind == "KQCueEvent" {
                let args = cue_args(&e.data);
                self.world.note(format!("KQCueEvent {} to {}{from}", e.data.join(" "), e.target));
                let refs: Vec<&str> = args.iter().map(String::as_str).collect();
                self.call_clickable(i, &refs);
            } else {
                // Their animation belongs to the viewer's anim_view (3f).
                self.world.note(format!("event {} {} to {}{from}: not handled for this object (its animation isn't run here yet)", e.kind, e.data.join(" "), e.target));
            }
            return;
        }
        if let Some(i) = self.world.object_index(&e.target) {
            match e.kind.as_str() {
                "KQAnimPlayEvent" => {
                    let line = anim_request(&mut self.world.objects[i].player, &e.data, &format!("object {}", e.target), &from);
                    self.world.note(line);
                }
                "KQCueEvent" => {
                    let args = cue_args(&e.data);
                    self.world.note(format!("KQCueEvent {} to object {}{from}", e.data.join(" "), e.target));
                    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
                    self.call_object(i, &refs);
                }
                other => self.world.note(format!("event {other} {} to object {}{from}: not handled for scripted objects", e.data.join(" "), e.target)),
            }
            return;
        }
        if let Some(i) = self.world.chest_index(&e.target) {
            if e.kind == "KQCueEvent" {
                let args = cue_args(&e.data);
                self.world.note(format!("KQCueEvent {} to chest {}{from}", e.data.join(" "), e.target));
                let refs: Vec<&str> = args.iter().map(String::as_str).collect();
                self.call_chest(i, &refs);
            } else if e.kind == "KQAnimPlayEvent" {
                // anim-scripts.md rule 4: chests are ordinary animated objects.
                let line = anim_request(&mut self.world.chests[i].chest.player, &e.data, &format!("chest {}", e.target), &from);
                self.world.note(line);
            } else {
                self.world.note(format!("event {} {} to chest {}{from}: not handled for chests (not in chests.md)", e.kind, e.data.join(" "), e.target));
            }
            return;
        }
        let Some(i) = self.world.door_index(&e.target) else {
            let why = if e.kind == "KQStatsChangeRequestEvent" { "stats are M5" } else { "object kind not implemented yet" };
            self.world.note(format!("event {} {} to {}{from}: not handled ({why})", e.kind, e.data.join(" "), e.target));
            return;
        };
        match e.kind.as_str() {
            "KQDoorEvent" => {
                let value = match e.data.first() {
                    None => None,
                    Some(v) => match v.parse::<i64>() {
                        Ok(n) => Some(n),
                        Err(_) => {
                            self.world.note(format!("KQDoorEvent value '{v}' is not a whole number; counts as no number (toggle)"));
                            None
                        }
                    },
                };
                let door = &mut self.world.doors[i].door;
                let (before, note) = door.door_event(value);
                let (after, name) = (door.state, door.name.clone());
                self.world.note(format!(
                    "KQDoorEvent {} to {name}{from}: state {} -> {}: {note}",
                    value.map_or("(no number)".to_string(), |v| v.to_string()),
                    before.name(),
                    after.name()
                ));
            }
            "KQAnimPlayEvent" => {
                // anim-scripts.md rule 4 (doors.md rule 6: the state stays).
                let door = &mut self.world.doors[i].door;
                let what = format!("door {} (state {})", door.name, door.state.name());
                let line = anim_request(&mut door.player, &e.data, &what, &from);
                self.world.note(line);
            }
            "KQCueEvent" => {
                // Rule 23: Cue, $3, $4, and $5 only if non-zero.
                let args = cue_args(&e.data);
                self.world.note(format!("KQCueEvent {} to {}{from}", e.data.join(" "), e.target));
                let refs: Vec<&str> = args.iter().map(String::as_str).collect();
                self.call_door(i, &refs);
            }
            other => self.world.note(format!("event {other} {} to {}{from}: not handled for doors", e.data.join(" "), e.target)),
        }
    }

    /// Lines for the log since the last call.
    pub fn take_log(&mut self) -> Vec<String> {
        std::mem::take(&mut self.world.log)
    }

    /// Lines for the trap log since the last call.
    pub fn take_trap_log(&mut self) -> Vec<String> {
        std::mem::take(&mut self.world.trap_log)
    }
}

/// The `dirX dirY dirZ` angles of a rotation, the reverse of
/// `kq8_data::objects::rotation` (y, then x, then z, row vectors): the
/// second row is (−cos x sin z, cos x cos z, sin x).
pub fn angles_of(r: &[[f32; 3]; 3]) -> [f32; 3] {
    let x = r[1][2].clamp(-1.0, 1.0).asin();
    let z = (-r[1][0]).atan2(r[1][1]);
    let y = (-r[0][2]).atan2(r[2][2]);
    [x, y, z]
}

/// A word read as C's `atof` (`camera.md` rule 4b, Q180): leading spaces
/// skipped, an optional sign, digits with an optional decimal point (a
/// leading `.` and a trailing one are fine) and an optional exponent;
/// reading stops at the first character that doesn't fit; no number at
/// the start gives 0. (C's `inf`, `nan` and hex forms: not read, ours.)
pub fn c_atof(word: &str) -> f64 {
    let s = word.trim_start().as_bytes();
    let mut i = 0;
    if i < s.len() && (s[i] == b'+' || s[i] == b'-') {
        i += 1;
    }
    let digits = |i: &mut usize| {
        let from = *i;
        while *i < s.len() && s[*i].is_ascii_digit() {
            *i += 1;
        }
        *i - from
    };
    let mut seen = digits(&mut i);
    if i < s.len() && s[i] == b'.' {
        i += 1;
        seen += digits(&mut i);
    }
    if seen == 0 {
        return 0.0;
    }
    let mantissa = i;
    if i < s.len() && (s[i] == b'e' || s[i] == b'E') {
        let mut j = i + 1;
        if j < s.len() && (s[j] == b'+' || s[j] == b'-') {
            j += 1;
        }
        if digits(&mut j) > 0 {
            i = j;
        }
    }
    let text = std::str::from_utf8(&s[..i]).unwrap_or("0");
    text.parse::<f64>().or_else(|_| std::str::from_utf8(&s[..mantissa]).unwrap_or("0").parse::<f64>()).unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    #[test]
    fn camera_numbers_are_read_as_c_atof() {
        // camera.md rule 4b (Q180).
        for (w, v) in [("-.6", -0.6), ("5.", 5.0), (".5", 0.5), ("  12abc", 12.0), ("abc", 0.0), ("-", 0.0), ("1e3", 1000.0), ("2e", 2.0), ("+7", 7.0), ("1.5e-1x", 0.15)] {
            assert!((c_atof(w) - v).abs() < 1e-9, "{w}: {}", c_atof(w));
        }
    }

    use super::*;
    use crate::door::{tests::test_door, DoorState};

    /// Made-up scripts in the style of the door scripts (not copies).
    const PLAIN: &str = "if test $2 == ConnorAction\n\tsendEvent 0 $1 KQDoorEvent 1\nendif\n";
    const FRONT: &str = "if test $2 == ConnorAction\n  if test $Front::Entered == 0\n    KQMonster::speak Connor $1 1000 11 14 10 1 0\n    set Front::Entered 1\n  endif\n  sendEvent 0 $1 KQDoorEvent 1\nelse if test $2 == Open\n  echo opened $1\nendif\nendif\n";
    const KEY: &str = "if test $2 == ConnorAction\n if test $4 == do\n  echo locked\n else if test $4 == INVITEM_Crystal\n  deleteObject $3\n  sendEvent 0 $1 KQDoorEvent 0\n  KQObject::collisionType $1 -32\n endif\n endif\nendif\n";
    const SWITCH: &str = "if test $3 == do\n if test $Sw::On == true\n  sendEvent 0 $1 KQDoorEvent 1\n  set Sw::On false\n else\n  sendEvent 0 $1 KQDoorEvent 2\n  set Sw::On true\n endif\nendif\n";
    const CUE: &str = "if test $2 == ConnorAction\n sendEvent .07 $1 KQCueEvent 1 0\nelse if test $2 == Cue\n echo cue $3 $4\nendif\nendif\n";

    fn door_box() -> Option<([f32; 3], [f32; 3])> {
        Some(([-630.0, -190.0, 0.0], [600.0, -60.0, 1730.0]))
    }

    pub(super) fn active(script: &'static str, vars: &[(&str, &str)]) -> Active {
        let mut d = ActiveDoor {
            door: test_door(None),
            script: Some("door.cs".into()),
            bounds: door_box(),
            collision_type: 0x5021,
            collision_mask: 0,
            accepts_inventory: Some("crystal".into()),
            accept_all_items: false,
            too_far_away_action: 0,
            do_not_point_at: false,
            gone: false,
        };
        d.door.player.base = Placement::at([0.0; 3]);
        let mut v = Vars::default();
        for (k, val) in vars {
            v.set(k, val.to_string());
        }
        let mut a = Active::new(v, vec![d], vec![], ["Connor".to_string()], [("door.cs".to_string(), script.as_bytes().to_vec())]);
        a.world.items = crate::item::tests::items();
        a
    }

    #[test]
    fn set_script_gives_the_new_script_init_at_once_and_none_calls_nothing() {
        // anim-scripts.md rule 33 (Q154).
        let mut d = active("", &[]).world.doors.remove(0);
        d.script = Some("door.cs".into());
        let name = d.door.name.clone();
        let scripts = [
            ("door.cs".to_string(), b"if test $2 == Init
 set D::init $1
endif
".to_vec()),
            ("new.cs".to_string(), b"if test $2 == Init
 set N::init $1
endif
".to_vec()),
            ("cmd.cs".to_string(), format!("KQObject::setScript {name} new.cs
set After $N::init
").into_bytes()),
            ("off.cs".to_string(), format!("KQObject::setScript {name} none
KQObject::setScript nobody new.cs
").into_bytes()),
        ];
        let mut a = Active::new(Vars::default(), vec![d], vec![], ["Connor".to_string()], scripts);
        a.start();
        assert_eq!(a.scripts.vars.get("D::init"), Some(name.as_str()));
        a.scripts.call("cmd.cs", &[], &mut a.world);
        // Inside the command: the next line already sees it.
        assert_eq!(a.scripts.vars.get("After"), Some(name.as_str()));
        assert_eq!(a.world.doors[0].script.as_deref(), Some("new.cs"));
        a.scripts.vars.set("N::init", "x".into());
        a.scripts.call("off.cs", &[], &mut a.world);
        assert_eq!((a.world.doors[0].script.as_deref(), a.scripts.vars.get("N::init")), (None, Some("x")));
    }

    #[test]
    fn set_accepts_adds_to_what_the_door_takes() {
        let mut a = active(KEY, &[]);
        a.start();
        let coins = Item { object: "coins.1".into(), kind: "INVITEM_SilverCoins".into() };
        assert_eq!(a.click("Condoor", NEAR, 2350.0, Some(&coins)), ClickResult::Refused);
        a.world.sources.insert("s.cs".into(), b"KQObject::setAccepts Condoor silverCoins,LadyBell\nset R $Console::Return\nKQObject::setAccepts nobody all\n".to_vec());
        a.scripts.call("s.cs", &[], &mut a.world);
        assert_eq!(a.scripts.vars.get("R"), Some("0"));
        assert!(matches!(a.click("Condoor", NEAR, 2350.0, Some(&coins)), ClickResult::Script(_)));
        // The crystal from its file is still accepted (setAccepts adds).
        let crystal = Item { object: "c.1".into(), kind: "INVITEM_Crystal".into() };
        assert!(matches!(a.click("Condoor", NEAR, 2350.0, Some(&crystal)), ClickResult::Script(_)));
        let log = a.take_log().join("\n");
        assert!(log.contains("Condoor accepts INVITEM_Crystal"), "{log}");
        assert!(log.contains("now accepts INVITEM_Crystal,INVITEM_SilverCoins; skipped unknown [\"LadyBell\"]"), "{log}");
        assert!(log.contains("ERROR KQObject::setAccepts: unknown object"), "{log}");
    }

    /// Connor 1,000 in front of the door (in reach).
    const NEAR: [f32; 3] = [0.0, -1190.0, 0.0];
    const FAR: [f32; 3] = [0.0, -6000.0, 0.0];

    fn state(a: &Active) -> DoorState {
        a.world.doors[0].door.state
    }

    #[test]
    fn click_in_reach_opens_for_15_updates_then_open_and_a_second_click_keeps_it_open() {
        let mut a = active(FRONT, &[("Front::Entered", "0")]);
        let r = a.click("condoor", NEAR, 2350.0, None);
        assert_eq!(r, ClickResult::Script(vec!["Condoor".into(), "ConnorAction".into(), "do".into(), "do".into()]));
        assert_eq!(a.scripts.vars.get("Front::Entered"), Some("1"));
        // The event (delay 0) is handled in the same update.
        a.update();
        assert_eq!(state(&a), DoorState::Opening);
        let mut opening = 1;
        while state(&a) == DoorState::Opening {
            a.update();
            opening += 1;
        }
        assert_eq!((opening, state(&a)), (16, DoorState::Opened), "started in update 1, moved in 2..16");
        let log = a.take_log().join("\n");
        assert!(log.contains("KQDoorEvent 1 to Condoor"), "{log}");
        assert!(log.contains("script door.cs Condoor Open") && log.contains("echo opened Condoor"), "{log}");
        assert!(log.contains("cue 'playsound door4.aud' fires (sound started)"), "{log}");
        // sound.md rule 35: a placed one-shot at the door, 5,000 / 25,000.
        let door_at = a.world.doors[0].door.player.base.position;
        assert_eq!(a.world.sounds, [Start::placed_one_shot("door4.aud", door_at, "door Condoor cue".into())]);
        // Second click: script runs, event ignored, door stays open.
        a.click("Condoor", NEAR, 2350.0, None);
        a.update();
        assert_eq!(state(&a), DoorState::Opened);
        assert!(a.take_log().join("\n").contains("open: ignored while opened"));
    }

    /// Made-up door script that writes down every call.
    const LISTEN: &str = "if test $2 == Init\n getEndLoop $1 $1 1\nendif\nif test $2 == ConnorAction\n sendEvent 0 $1 KQDoorEvent 1\nendif\nif test $2 == Open\n set D::Open yes\nendif\nif test $2 == EndLoop\n set D::End $3\nendif\nif test $2 == Cue\n set D::Cue $3 $4 $5\nendif\n";

    #[test]
    fn a_door_gets_end_loop_after_open_and_get_end_loop_relays() {
        let mut a = active(LISTEN, &[]);
        a.start();
        a.click("Condoor", NEAR, 2350.0, None);
        while state(&a) != DoorState::Opened {
            a.update();
        }
        // Open at once; EndLoop and the listener's cue go through the queue,
        // handled in the same update before drawing (anim-scripts.md rule 8,
        // Q119).
        assert_eq!(a.scripts.vars.get("D::Open"), Some("yes"));
        assert_eq!(a.scripts.vars.get("D::End"), Some("open"), "clicking.md rule 21: doors get EndLoop too");
        assert_eq!(a.scripts.vars.get("D::Cue"), Some("300 0 open"), "getEndLoop: Cue 300 0 <movement>");
        // getEndLoop ... 0 stops it; the door's own EndLoop stays.
        a.world.sources.insert("stop.cs".into(), b"getEndLoop Condoor Condoor 0\ngetEndLoop Condoor nobody 1\nset R $Console::Return\nsendEvent 0 Condoor KQCueEvent 500 0\nsendEvent 0 Condoor KQDoorEvent 0\n".to_vec());
        a.scripts.call("stop.cs", &[], &mut a.world);
        assert_eq!(a.scripts.vars.get("R"), Some("1"), "unknown object");
        a.scripts.vars.set("D::End", String::new());
        a.scripts.vars.set("D::Cue", String::new());
        for _ in 0..20 {
            a.update();
        }
        assert_eq!(state(&a), DoorState::Closed);
        assert_eq!(a.scripts.vars.get("D::End"), Some("close"));
        assert_eq!(a.scripts.vars.get("D::Cue"), Some("500 0"), "no relay after getEndLoop 0; Cue500 now reaches the ordinary callback after projectile handling");
        let log = a.take_log().join("\n");
        assert!(log.contains("script door.cs Condoor Cue 500 0"), "{log}");
    }

    #[test]
    fn a_switched_off_collider_is_not_clicked_and_scripts_ask_for_the_reference_point() {
        let mut a = active(PLAIN, &[]);
        assert!(a.switch_collider("condoor", false));
        assert!(!a.switch_collider("Condoor", false), "no change");
        assert_eq!(a.pick([0.0, -5000.0, 1000.0], [0.0, 1.0, 0.0]), None);
        assert_eq!(a.click("Condoor", NEAR, 2350.0, None), ClickResult::Nothing);
        assert!(a.switch_collider("Condoor", true));
        assert!(a.pick([0.0, -5000.0, 1000.0], [0.0, 1.0, 0.0]).is_some());
        a.world.sources.insert("c.cs".into(), b"setActiveCamera 1\nmakeActive Condoor 1\nmakeActive nobody 1\nset R $Console::Return\nsetActiveCamera\nsetActiveCamera 0\n".to_vec());
        a.scripts.call("c.cs", &[], &mut a.world);
        assert_eq!(a.scripts.vars.get("R"), Some("1"), "unknown object");
        let r: Vec<String> = a.world.requests.iter().map(|r| format!("{r:?}")).collect();
        assert_eq!(r.len(), 3, "{r:?}");
        assert!(matches!(&a.world.requests[0], Request::ActiveCamera { camera: true, .. }));
        assert!(matches!(&a.world.requests[1], Request::MakeActive { name, on: true, .. } if name == "Condoor"));
        assert!(matches!(&a.world.requests[2], Request::ActiveCamera { camera: false, .. }));
        assert!(a.take_log().join("\n").contains("usage: setActiveCamera"));
    }

    #[test]
    fn too_far_sends_nothing() {
        let mut a = active(PLAIN, &[]);
        assert_eq!(a.click("Condoor", FAR, 2350.0, None), ClickResult::TooFar);
        a.update();
        assert_eq!(state(&a), DoorState::Closed);
        assert!(a.world.queue.is_empty());
        // With tooFarAwayAction set the script gets TooFar TooFar.
        a.world.doors[0].too_far_away_action = 1;
        let r = a.click("Condoor", FAR, 2350.0, None);
        assert_eq!(r, ClickResult::Script(vec!["Condoor".into(), "ConnorAction".into(), "TooFar".into(), "TooFar".into()]));
    }

    #[test]
    fn an_accepted_item_unlocks_and_makes_the_door_unclickable() {
        let mut a = active(KEY, &[]);
        let wrong = Item { object: "bread.1".into(), kind: "INVITEM_Bread".into() };
        assert_eq!(a.click("Condoor", NEAR, 2350.0, Some(&wrong)), ClickResult::Refused);
        let key = Item { object: "key.1".into(), kind: "INVITEM_Crystal".into() };
        a.click("Condoor", NEAR, 2350.0, Some(&key));
        a.update();
        assert_eq!(state(&a), DoorState::Opening, "KQDoorEvent 0 toggles a closed door open");
        assert_eq!(a.world.doors[0].collision_type, 0x5001);
        assert_eq!(a.click("Condoor", NEAR, 2350.0, None), ClickResult::Nothing, "-32: no longer clickable");
        assert_eq!(a.pick([0.0, -5000.0, 1000.0], [0.0, 1.0, 0.0]), None);
        let log = a.take_log().join("\n");
        // key.1 is only the test's hand item, not an object: clicking.md rule 22's error line.
        assert!(log.contains("deleteObject: Object \"key.1\" doesn't exist"), "{log}");
    }

    #[test]
    fn a_switch_clicked_while_moving_gets_out_of_step() {
        // The edge case of doors.md: the variable flips on every click.
        let mut a = active(SWITCH, &[("Sw::On", "true")]);
        a.click("Condoor", NEAR, 2350.0, None);
        a.update();
        a.update();
        // Second click while it opens: the script asks to close (2), which
        // a moving door ignores, but the variable flips back to true.
        a.click("Condoor", NEAR, 2350.0, None);
        a.update();
        assert_eq!((state(&a), a.scripts.vars.get("Sw::On")), (DoorState::Opening, Some("true")));
        for _ in 0..20 {
            a.update();
        }
        // Opened, while the variable says "on" (as before the first click).
        assert_eq!((state(&a), a.scripts.vars.get("Sw::On")), (DoorState::Opened, Some("true")));
    }

    #[test]
    fn a_cue_event_reaches_the_script_two_updates_later() {
        let mut a = active(CUE, &[]);
        a.click("Condoor", NEAR, 2350.0, None);
        a.update();
        a.update();
        assert!(!a.take_log().join("\n").contains("echo cue"));
        a.update();
        let log = a.take_log().join("\n");
        assert!(log.contains("script door.cs Condoor Cue 1 0") && log.contains("echo cue 1 0"), "{log}");
    }

    #[test]
    fn unknown_objects_and_event_types_are_not_sent() {
        let mut a = active("sendEvent 0 nobody KQDoorEvent 1\nsendEvent 0 $1 KQFlyEvent\nsendEvent 0 $1\nsendEvent 0 Connor KQStatsChangeRequestEvent 0 0 0 0 25\n", &[]);
        a.click("Condoor", NEAR, 2350.0, None);
        assert_eq!(a.world.queue.len(), 1);
        a.update();
        let log = a.take_log().join("\n");
        assert!(log.contains("unknown object 'nobody'") && log.contains("'KQFlyEvent' unknown") && log.contains("usage: sendEvent"), "{log}");
        assert!(log.contains("KQStatsChangeRequestEvent 0 0 0 0 25 to Connor") && log.contains("Connor's stats unknown"), "{log}");
    }

    #[test]
    fn the_open_door_box_stands_out_of_the_doorway() {
        let mut a = active(PLAIN, &[]);
        let closed = a.world.doors[0].collider().unwrap();
        a.click("Condoor", NEAR, 2350.0, None);
        for _ in 0..20 {
            a.update();
        }
        let open = a.world.doors[0].collider().unwrap();
        // The middle of the doorway (own (0, -125, 900) when closed) is
        // inside the closed box and outside the open one.
        let middle = closed.placement.to_world([0.0, -125.0, 900.0]);
        let inside = |c: &BoxCollider| distance_to_box(middle, &c.placement, c.min, c.max) == 0.0;
        assert!(inside(&closed) && !inside(&open));
        // The pick ray finds the door when closed.
        assert_eq!(
            Active::pick(&active(PLAIN, &[]), [0.0, -5000.0, 900.0], [0.0, 1.0, 0.0]).map(|(n, t)| (n, t.round())),
            Some(("Condoor".to_string(), 4810.0))
        );
    }

    /// A made-up trap script in the style of `clifTrap.cs` (not a copy):
    /// on its first On it cues itself and switches itself off for Connor.
    const TRAP: &str = "if test $2 == Init\n set T::Init 1\nelse if test $2 == On\n set T::Who $3\n sendEvent 0 $1 KQCueEvent 10 0\n KQObject::collision $1 -4\nelse if test $2 == Off\n set T::Out $3\nelse if test $2 == Cue\n echo cue $3\nendif\nendif\nendif\nendif\n";

    fn with_trap(script: &'static str) -> Active {
        use crate::trap::TrapSettings;
        let mut a = Active::new(Vars::default(), vec![], vec![], ["Connor".to_string()], [("trap.cs".to_string(), script.as_bytes().to_vec())]);
        a.add_traps([Trap::new(TrapSettings {
            name: "clifTrap".into(),
            position: [0.0; 3],
            min: [-500.0, -500.0, 0.0],
            max: [500.0, 500.0, 1000.0],
            script: Some("trap.cs".into()),
            lookup_call: false,
            mask: 4,
            trap_type: 0,
            inner_percent: None,
            spirit: None,
        })]);
        a.start();
        a
    }

    #[test]
    fn a_watched_state_change_reaches_the_recipient_with_old_and_new() {
        // characters.md rules 14-17 (Q156): sdwtrap1.cs waits for $4 == 32.
        let mut a = with_trap("if test $2 == StateChange
 set L::seen $3 $4 $5
 if test $4 == 32
  set L::swapped 1
 endif
endif
");
        a.world.connor_state = Some(2);
        a.update();
        assert_eq!(a.scripts.vars.get("L::seen"), None, "not registered yet");
        a.world.state_change_notify(&["KQMonster::stateChangeNotify".into(), "clifTrap".into(), "Connor".into()], "t");
        a.world.connor_state = Some(32);
        a.update();
        assert_eq!(a.scripts.vars.get("L::seen"), Some("Connor 2 32"));
        assert_eq!(a.scripts.vars.get("L::swapped"), None);
        a.update();
        assert_eq!(a.scripts.vars.get("L::seen"), Some("Connor 2 32"), "no change, no message");
        a.world.connor_state = Some(2);
        a.update();
        assert_eq!(a.scripts.vars.get("L::seen"), Some("Connor 32 2"));
        assert_eq!(a.scripts.vars.get("L::swapped"), Some("1"));
        let log = a.take_log().join("
");
        assert!(log.contains("StateChange Connor 32 2 to clifTrap (sent by Connor's state change): its script ran"), "{log}");
    }

    #[test]
    fn load_object_makes_a_still_object_that_can_be_deleted() {
        // anim-scripts.md rule 34 (Q157): sprgnbow.cs's corpse.
        let mut a = with_trap("");
        a.test_command("loadObject deadsprg sp_cadth.kqs 224700 183000 8345 0 0 -1.57", "t");
        let c = a.world.corpses.last().unwrap().clone();
        assert_eq!((c.name.as_str(), c.shape.as_str(), c.position, c.loaded), ("deadsprg", "sp_cadth.kqs", [224700.0, 183000.0, 8345.0], true));
        assert_eq!(c.rotation, kq8_data::objects::rotation([0.0, 0.0, -1.57]));
        assert_eq!(c.drawn_name(), "deadsprg");
        // Missing numbers are 0; `@` gives an automatic name.
        a.test_command("loadObject @ rok.kqs 5", "t");
        let c = a.world.corpses.last().unwrap();
        assert!(c.name.starts_with("NoName") && c.position == [5.0, 0.0, 0.0], "{c:?}");
        // Other files make nothing.
        let n = a.world.corpses.len();
        a.test_command("loadObject hut hut.dig", "t");
        a.test_command("loadObject x x.kq", "t");
        assert_eq!(a.world.corpses.len(), n);
        // apothgnm.cs deletes its `mortar` later.
        a.world.requests.clear();
        a.test_command("deleteObject deadsprg", "t");
        assert!(a.world.requests.iter().any(|r| matches!(r, Request::Delete { name, .. } if name == "deadsprg")), "{:?}", a.world.requests);
    }

    #[test]
    fn random_gives_whole_numbers_with_the_ends_half_as_often() {
        // anim-scripts.md rule 36 (Q158 b).
        let mut a = with_trap("");
        let mut counts = [0u32; 6];
        for _ in 0..12000 {
            let r: i64 = a.test_command("random 0 5", "t").unwrap().parse().unwrap();
            counts[r as usize] += 1;
        }
        assert!(counts[0] > 1000 && counts[0] < 1400 && counts[5] > 1000 && counts[5] < 1400, "{counts:?}");
        assert!(counts[1..5].iter().all(|&c| c > 2100 && c < 2700), "{counts:?}");
        for _ in 0..200 {
            let r: i64 = a.test_command("random 3.9 4.7", "t").unwrap().parse().unwrap();
            assert_eq!(r, 3 + (r - 3), "whole numbers");
            assert!((3..=4).contains(&r));
            let r: i64 = a.test_command("random", "t").unwrap().parse().unwrap();
            assert!((0..=100).contains(&r));
        }
    }

    #[test]
    fn a_send_event_cue_with_at_goes_to_the_object_playing_it_now() {
        // anim-scripts.md rule 35 (Q158 a): raven.anm's cue at 0.0.
        let mut a = with_trap("if test $2 == Cue
 set T::cue $3 $4
endif
");
        let line = a.world.cue_event("clifTrap", "sendEvent @ KQCueEvent 10 0").unwrap();
        assert!(line.contains("queued for now"), "{line}");
        a.update();
        assert_eq!(a.scripts.vars.get("T::cue"), Some("10 0"));
        assert_eq!(a.world.cue_event("clifTrap", "playsound x.wav"), None);
        assert!(a.world.cue_event("clifTrap", "sendEvent nobody KQCueEvent 1").unwrap().contains("unknown object"));
    }

    fn connor_at(a: &mut Active, x: f32) -> Vec<String> {
        let balls = crate::collide::BallStack::from_box([-200.0, -200.0, 0.0], [200.0, 200.0, 1300.0]);
        let p = [x, 0.0, 0.0];
        let v = Visitor { name: "Connor", collision_type: CONNOR_TYPE, from: p, position: p, min: [-200.0, -200.0, 0.0], max: [200.0, 200.0, 1300.0], shape: crate::trap::VisitorShape::Balls(&balls) };
        a.connor_moved(&v)
    }

    #[test]
    fn ordered_trap_registration_reads_later_collider_after_first_on_script() {
        use crate::collide::BallStack;
        use crate::trap::{RegistrationContact, RegistrationShape, TrapSettings};

        let mut a = Active::new(Vars::default(), vec![], vec![],
            ["Connor".to_string(), "BoxB".to_string()],
            [("trap.cs".to_string(), b"if test $2 == On\n move BoxB 0 5000 0 0\nendif\n".to_vec())]);
        a.world.connor_at = Some([0.; 3]);
        a.world.register_event_receiver("Connor");
        a.world.clickables.push(Clickable::plain("BoxB", "KQObject", [-20.; 3], [20.; 3],
            Placement::at([0.; 3]), 1));
        a.world.traps.push(Trap::new(TrapSettings {
            name: "ContactTrap".into(), position: [0.; 3], min: [-100.; 3], max: [100.; 3],
            script: Some("trap.cs".into()), lookup_call: false, mask: 5,
            trap_type: 0, inner_percent: None, spirit: None,
        }));
        let min = [-200., -200., 0.];
        let max = [200., 200., 1300.];
        let first = RegistrationContact { name: "Connor".into(), collision_type: CONNOR_TYPE,
            collision_detail: 2, active: true, position: [0.; 3], min, max,
            shape: RegistrationShape::Balls(BallStack::from_box(min, max)) };
        let second = RegistrationContact { name: "BoxB".into(), collision_type: 1,
            collision_detail: 2, active: true, position: [0.; 3], min: [-20.; 3], max: [20.; 3],
            shape: RegistrationShape::Box(Placement::at([0.; 3]).rotation) };
        let (script, args) = a.world.register_trap_contact(0, &first).expect("first contact calls On");
        assert_eq!(args, ["ContactTrap", "On", "Connor"]);
        assert!(a.scripts.call(&script, &args, &mut a.world));
        assert_eq!(a.world.place_of("BoxB").unwrap().position, [5000., 0., 0.]);
        assert!(a.world.register_trap_contact(0, &second).is_none(), "later contact uses the script-moved position");
        assert_eq!(a.world.traps[0].inside, ["Connor"]);

        assert_eq!(a.test_command("move BoxB 0 0 0 0", "test"), Some("0".into()));
        a.world.switched_off.insert("boxb".into());
        assert!(a.world.register_trap_contact(0, &second).is_none(), "inactive collider does not attach");
        a.world.switched_off.remove("boxb");
        let (_, args) = a.world.register_trap_contact(0, &second).expect("active collider can attach");
        assert_eq!(args, ["ContactTrap", "Cue", "301", "BoxB"]);
    }

    #[test]
    fn a_trap_loaded_while_playing_works_only_from_its_load_kq() {
        // objects.md rule 6, traps.md rules 1, 2: `ax.cs` loads
        // `henchtp.kq` when Connor takes the axe; its box counts from then.
        use crate::trap::TrapSettings;
        let mut a = Active::new(Vars::default(), vec![], vec![], ["Connor".to_string()], [("trap.cs".to_string(), TRAP.as_bytes().to_vec())]);
        let settings = TrapSettings { name: "Henchtp".into(), position: [0.0; 3], min: [-500.0, -500.0, 0.0], max: [500.0, 500.0, 500.0], script: Some("trap.cs".into()), lookup_call: false, mask: 4, trap_type: 0, inner_percent: None, spirit: None };
        a.add_traps([Trap { gone: true, ..Trap::new(settings) }]);
        a.set_dormant([("henchtp.kq".to_string(), "Henchtp".to_string(), Some("trap.cs".to_string()))]);
        a.start();
        assert_eq!(a.scripts.vars.get("T::Init"), None, "no Init before its loadKQ");
        assert!(connor_at(&mut a, 0.0).is_empty(), "switched off: Connor walks through");
        connor_at(&mut a, 5000.0);
        assert_eq!(a.console_command("loadKQ henchtp.kq", "t").as_deref(), Some("0"));
        assert_eq!(a.scripts.vars.get("T::Init"), Some("1"), "console loadKQ completes its script before returning");
        assert!(!a.world.traps[0].gone, "its box is in place");
        assert!(a.take_log().join("
").contains("its trap box is in place now"));
        assert_eq!(connor_at(&mut a, 0.0), vec!["Henchtp On Connor".to_string()]);
    }

    #[test]
    fn a_character_teleport_neither_sweeps_nor_enters_until_it_moves() {
        let mut a = with_trap("if test $2 == On\n set T::on $3\nendif\nif test $2 == Off\n set T::off $3\nendif\n");
        a.world.traps[0].settings.mask = 2;
        let (mut c, mut player) = crate::character::tests::walker(900., 1500.);
        let name = player.name.clone();
        c.bounds = Some(([-350., -800., 0.], [350., 800., 1300.]));
        c.set_state(&mut player, "Wait", &[], 0.);
        a.add_anims([AnimObject { player, character: Some(Box::new(c)), script: None, gone: false, translucency: None }]);
        a.world.characters_in_range.insert(name.to_ascii_lowercase());
        for x in [3500, -3500, 0] {
            a.test_command(&format!("move {name} 0 {x} 0 100"), "test");
            a.update();
            a.characters_gravity(&FlatGround, &[], &[]);
        }
        assert_eq!(a.scripts.vars.get("T::on"), None);
        a.test_command(&format!("KQMonster::setState {name} Move"), "test");
        for _ in 0..3 {
            a.update();
            a.characters_gravity(&FlatGround, &[], &[]);
        }
        assert_eq!(a.scripts.vars.get("T::on"), Some(name.as_str()));
        a.test_command(&format!("move {name} 0 4000 0 100"), "test");
        a.update();
        assert_eq!(a.scripts.vars.get("T::off"), Some(name.as_str()));
    }

    #[test]
    fn a_trap_gets_init_on_and_off_with_its_name_and_connors() {
        let mut a = with_trap("if test $2 == Init\n set T::Init $1\nelse if test $2 == On\n set T::Who $3\nelse if test $2 == Off\n set T::Out $3\nendif\nendif\nendif\n");
        assert_eq!(a.scripts.vars.get("T::Init"), Some("clifTrap"));
        assert!(connor_at(&mut a, -2000.0).is_empty());
        assert_eq!(connor_at(&mut a, -600.0), ["clifTrap On Connor"]);
        assert_eq!(a.scripts.vars.get("T::Who"), Some("Connor"));
        assert!(connor_at(&mut a, 0.0).is_empty());
        assert_eq!(connor_at(&mut a, 800.0), ["clifTrap Off Connor"]);
        assert_eq!(a.scripts.vars.get("T::Out"), Some("Connor"));
        let log = a.take_trap_log().join("\n");
        assert!(log.contains("script trap.cs clifTrap Init") && log.contains("trap clifTrap: On Connor at (-600, 0, 0)"), "{log}");
        let door_log = a.take_log();
        assert!(door_log.is_empty(), "trap lines stay out of doors.log: {door_log:?}");
    }

    #[test]
    fn a_script_s_move_out_of_a_trap_gives_off_at_once() {
        let mut a = with_trap("if test $2 == On\n set T::Who $3\nelse if test $2 == Off\n set T::Out $3\nendif\nendif\n");
        assert_eq!(connor_at(&mut a, 0.0), ["clifTrap On Connor"]);
        let balls = crate::collide::BallStack::from_box([-200.0, -200.0, 0.0], [200.0, 200.0, 1300.0]);
        let far = [20_000.0, 0.0, 0.0];
        let v = Visitor { name: "Connor", collision_type: CONNOR_TYPE, from: far, position: far, min: [-200.0, -200.0, 0.0], max: [200.0, 200.0, 1300.0], shape: crate::trap::VisitorShape::Balls(&balls) };
        assert_eq!(a.connor_placed(&v), ["clifTrap Off Connor"]);
        assert_eq!(a.scripts.vars.get("T::Out"), Some("Connor"));
        // Put back inside by a script: not entered until he moves.
        let v = Visitor { from: [0.0; 3], position: [0.0; 3], ..v };
        assert!(a.connor_placed(&v).is_empty());
        assert!(a.take_trap_log().join("\n").contains("Off Connor (stay test right after a script's move, rule 5)"));
    }

    #[test]
    fn a_trap_cues_itself_and_switches_itself_off_for_connor() {
        let mut a = with_trap(TRAP);
        assert_eq!(connor_at(&mut a, 0.0), ["clifTrap On Connor"]);
        assert_eq!(a.world.traps[0].settings.mask, 0, "bit 4 removed (rule 16)");
        // The cue (delay 0) is handled in the next update's events.
        a.update();
        let log = a.take_trap_log().join("\n");
        assert!(log.contains("KQCueEvent 10 0 to trap clifTrap") && log.contains("echo cue 10"), "{log}");
        assert!(log.contains("mask 0x4 -> 0x0; inside now: Connor"), "{log}");
        // Leaving: he was inside, so he still gets the Off (rule 16) ...
        assert_eq!(connor_at(&mut a, 5000.0), ["clifTrap Off Connor"]);
        assert_eq!(a.scripts.vars.get("T::Out"), Some("Connor"));
        // ... but can't come in again.
        assert!(connor_at(&mut a, 0.0).is_empty());
    }

    /// Made-up scripts in the style of `WorldInv.cs` and `Tavcoin.cs` (not
    /// copies).
    const MAKE: &str = "KQMonster::inventory world Crystal 3 1000 0 500 0 0 1.57\nKQObject::setScript $NewInvItem coin.cs\nset First $NewInvItem\nKQMonster::inventory\tworld\tcrystal\t1\t2000\t0\t-1\t0\t0\t0\ngive silverCoins 5\nset Gave $NewInvItem\n";
    const COIN: &str = "if test $2 == ConnorAction\n KQMonster::speak Connor Connor 1000 15 14 108 1 0\n KQObject::setScript $1 none\n set Coin::Said $1\nendif\n";

    fn with_items(script: &'static str) -> Active {
        let sources = [("s.cs".to_string(), script.as_bytes().to_vec()), ("coin.cs".to_string(), COIN.as_bytes().to_vec())];
        let mut a = Active::new(Vars::default(), vec![], vec![], ["Connor".to_string()], sources);
        a.world.items = crate::item::tests::items();
        // Floor 700 below the surface everywhere (for z -1 / -2).
        a.world.heights = Some(Box::new(|_, _, floor| Some(if floor { 100.0 } else { 800.0 })));
        a.scripts.call("s.cs", &[], &mut a.world);
        a
    }

    #[test]
    fn river_control_converts_the_held_shield_after_the_dip_and_awards_once() {
        let control = Clickable::plain("rivercn2", "RiverControl", [-100.0, -100.0, -100.0], [100.0, 100.0, 100.0], Placement::at([0.0; 3]), CLICKABLE);
        let mut a = Active::new(Vars::default(), vec![], vec![control], [CONNOR.into()], []);
        a.world.items = crate::item::tests::items();
        a.set_connor_stats(ConnorStats { level: 10, stats: Stats([100, 10, 0, 0, 0]) });
        for kind in ["INVITEM_BrokenShield", "INVITEM_RustedBrokenShield"] {
            let mut item_type = a.world.items.types.types[0].clone();
            item_type.name = kind.into();
            item_type.category = "QuestItem".into();
            a.world.items.types.types.push(item_type);
        }
        let shield = a.world.items.make("INVITEM_BrokenShield", 1, Place::Carried(CONNOR.into())).unwrap().name.clone();
        let held = Item { object: shield.clone(), kind: "INVITEM_BrokenShield".into() };
        assert_eq!(a.click("rivercn2", [0.0; 3], 10.0, Some(&held)), ClickResult::Swallowed);
        assert!(matches!(a.river_dip.as_ref().unwrap().phase, RiverPhase::WaitingForSpeech));
        a.river_dip.as_mut().unwrap().phase = RiverPhase::Preparing { at: 0.0 };
        a.update();
        assert!(a.world.requests.iter().any(|r| matches!(r, Request::ConnorSpecial { items, .. } if items.contains("dipShield"))));
        a.world.connor_state = Some(crate::character::state_number::SPECIAL);
        for _ in 0..48 { a.update(); }
        assert!(a.world.items.get(&shield).is_some_and(|item| item.place == Place::Gone));
        assert!(a.world.items.find(CONNOR, "INVITEM_RustedBrokenShield").is_some());
        assert_eq!(a.world.connor_stats.unwrap().stats.0[4], 2000);
        assert_eq!(a.scripts.vars.get("DeadCity::RiverControl::rivercn2::Used"), Some("true"));
        a.world.connor_state = Some(crate::character::state_number::WAIT);
        a.update();
        assert!(a.river_dip.is_none());
        assert!(a.world.requests.iter().any(|r| matches!(r, Request::HandsOff { on: false, .. })));
        let next = a.world.items.make("INVITEM_BrokenShield", 1, Place::Carried(CONNOR.into())).unwrap().name.clone();
        let held = Item { object: next, kind: "INVITEM_BrokenShield".into() };
        assert_eq!(a.click("rivercn2", [0.0; 3], 10.0, Some(&held)), ClickResult::Swallowed);
        a.river_dip.as_mut().unwrap().phase = RiverPhase::Preparing { at: 0.0 };
        a.update();
        a.world.connor_state = Some(crate::character::state_number::SPECIAL);
        for _ in 0..48 { a.update(); }
        assert_eq!(a.world.connor_stats.unwrap().stats.0[4], 2000, "each river box awards experience only once");
    }

    #[test]
    fn object_contacts_rearm_after_separation_in_each_direction() {
        let mut a = Active::new(Vars::default(), vec![], vec![], ["plate".into()],
            [("plate.cs".into(), b"set LastContact $1 $2 $3".to_vec())]);
        a.register_contact_script("plate", "plate.cs".into());
        let up = [0.0, 0.0, 1.0];
        let side = [1.0, 0.0, 0.0];
        a.world.updates = 10;
        assert!(!a.connor_contact("other", up));
        assert!(a.connor_contact("plate", up));
        assert_eq!(a.scripts.vars.get("LastContact"), Some("plate ConnorCollision 1"));
        assert!(a.connor_contact("plate", side));
        assert_eq!(a.scripts.vars.get("LastContact"), Some("plate ConnorCollision 2"));
        a.world.updates = 13;
        assert!(!a.connor_contact("plate", up));
        a.world.updates = 16;
        assert!(!a.connor_contact("plate", up));
        a.world.updates = 20;
        assert!(a.connor_contact("plate", up));
    }

    #[test]
    fn merchant_click_equips_item_and_calls_its_script_before_continuing() {
        let a = with_items("KQMonster::inventory world Crystal 2 1000 2000 3000\nset Item $NewInvItem\nKQObject::setScript $Item coin.cs\nconClickItem $Item\nset PaidFor $Coin::Said\nconClickItem $Item");
        assert_eq!(a.scripts.vars.get("PaidFor"), a.scripts.vars.get("Item"));
        assert_eq!(a.world.items.count("Connor", "INVITEM_Crystal"), 2);
        assert_eq!(a.scripts.vars.get(crate::script::RETURN), Some("1"));
    }

    #[test]
    fn merchant_charges_only_affordable_purchases_and_returns_one_when_paid() {
        let a = with_items("give SilverCoins 5\nKQConner::pay silvercoins 6\nset refused $Console::Return\nKQConner::pay INVITEM_SilverCoins 3\nset bought $Console::Return\nKQConner::pay silvercoins 2\nset last $Console::Return\nKQConner::pay silvercoins 1\nset empty $Console::Return");
        for (var, result) in [("refused", "0"), ("bought", "1"), ("last", "1"), ("empty", "0")] {
            assert_eq!(a.scripts.vars.get(var), Some(result), "{var}");
        }
        assert!(a.world.items.find("Connor", "SilverCoins").is_none());
    }

    #[test]
    fn inventory_description_script_accepts_short_and_full_type_names() {
        let a = with_items("invClick cRyStAl 76 0 0 1\nset short $Console::Return\ninvClick INVITEM_SilverCoins 5 2 0 1\nset full $Console::Return\ninvClick missing 99 3 2 1\nset unknown $Console::Return");
        assert_eq!(a.scripts.vars.get("short"), Some("0"));
        assert_eq!(a.scripts.vars.get("full"), Some("0"));
        assert_eq!(a.scripts.vars.get("unknown"), Some("1"));
        assert_eq!(a.world.items.types.find("Crystal").unwrap().message, "76 0 0 1");
        assert_eq!(a.world.items.types.find("SilverCoins").unwrap().message, "5 2 0 1");
        assert!(a.world.items.objects.is_empty(), "description changes must not grant items");
    }

    #[test]
    fn scripts_make_items_in_the_world_and_in_inventories() {
        let a = with_items(MAKE);
        let v = |k: &str| a.scripts.vars.get(k).map(str::to_string);
        assert_eq!((v("First"), v("Gave"), v("NewInvItem")), (Some("NoName0".into()), Some("NoName2".into()), Some("NoName2".into())));
        let it = &a.world.items;
        let c = it.get("noname0").unwrap();
        assert_eq!((c.quantity, c.place.clone(), c.script.as_deref()), (3, Place::World { position: [1000.0, 0.0, 500.0], angles: [0.0, 0.0, 1.57] }, Some("coin.cs")));
        // z -1 is the floor height there.
        assert_eq!(it.get("NoName1").unwrap().place, Place::World { position: [2000.0, 0.0, 100.0], angles: [0.0; 3] });
        assert_eq!(it.count("Connor", "INVITEM_SilverCoins"), 5);
        assert_eq!(a.scripts.vars.get(crate::script::RETURN), Some("0"));
        assert!(a.world.known.contains("noname0"), "new items are known objects");
        assert!(a.world.item_log.iter().any(|l| l.contains("made NoName0: INVITEM_Crystal x3 in the world at (1000, 0, 500)")), "{:?}", a.world.item_log);
    }

    #[test]
    fn errors_make_nothing() {
        let a = with_items("KQMonster::inventory world ladybell 1 0 0 0\nset R1 $Console::Return\nKQMonster::inventory world Crystal 1\nset R2 $Console::Return\nKQMonster::inventory nobody Crystal\nset R3 $Console::Return\nKQMonster::inventory world Crystal 1 5 6\nset R4 $Console::Return\n");
        for r in ["R1", "R2", "R3", "R4"] {
            assert_eq!(a.scripts.vars.get(r), Some("1"), "{r}");
        }
        assert!(a.world.items.objects.is_empty());
        assert_eq!(a.scripts.vars.get("NewInvItem"), None);
    }

    #[test]
    fn scripted_non_rock_drop_preserves_the_selected_identity() {
        // The Gnome armorer looks up an ID, drops the item at a six-number
        // script variable, then assigns a pickup script to NewInvItem.
        let a = with_items("give Crystal 2\nKQMonster::checkInventory Connor 3020 carried\nset loc 10 20 30 0 0 1.5\nKQMonster::dropItem Connor Crystal $loc\nset first $NewInvItem\nKQObject::setScript $NewInvItem coin.cs\nKQMonster::dropItem Connor Crystal $loc\nset second $NewInvItem\nKQMonster::dropItem Connor Crystal $loc\nset failed $Console::Return\n");
        assert_eq!(a.scripts.vars.get("carried"), Some("NoName0"));
        let first = a.world.items.get(a.scripts.vars.get("first").unwrap()).unwrap();
        let second = a.world.items.get(a.scripts.vars.get("second").unwrap()).unwrap();
        assert_eq!(first.name, second.name);
        assert_eq!((first.quantity, second.quantity), (1, 1));
        assert_eq!(first.script.as_deref(), Some("coin.cs"));
        assert_eq!(second.name, "NoName0");
        assert_eq!(first.place, Place::World { position: [10., 20., 30.], angles: [0., 0., 1.5] });
        assert_eq!(second.place, first.place);
        assert_eq!(a.world.items.count("Connor", "INVITEM_Crystal"), 0);
        assert_eq!(a.scripts.vars.get("failed"), Some("1"));
        assert_eq!(a.world.items.objects.len(), 1);
    }

    #[test]
    fn scripted_drop_unapplies_equipment_only_after_validating_placement() {
        let mut a = with_items("");
        let t = &mut a.world.items.types.types[0];
        t.name = "INVITEM_ChainMailSuit".into();
        t.category = "UnderArmor".into();
        t.duration = 0.;
        t.stats = [0, 0, 0, 12, 0];
        a.world.connor_stats = Some(crate::stats::ConnorStats { stats: crate::stats::Stats([10, 10, 0, 2, 0]), level: 1 });
        a.test_command("give ChainMailSuit", "t");
        assert_eq!(a.world.connor_stats.unwrap().stats.0[3], 14);
        assert_eq!(a.test_command("KQMonster::dropItem Connor ChainMailSuit 1 2 no 0 0 0", "t").as_deref(), Some("1"));
        assert_eq!(a.world.connor_stats.unwrap().stats.0[3], 14);
        assert_eq!(a.console_command("KQMonster::dropItem connor ChainMailSuit 1 2 3 0 0 0", "t").as_deref(), Some("0"));
        assert_eq!(a.world.connor_stats.unwrap().stats.0[3], 2);
        let armor = a.world.items.find("world", "ChainMailSuit").unwrap();
        assert_eq!((armor.name.as_str(), armor.third), ("NoName0", -1));
    }

    #[test]
    fn an_item_or_control_lock_takes_precedence_over_an_attack_click() {
        use crate::weapons::{WeaponMode, WorldClick};
        let mut a = with_items("give SilverCoins 1");
        a.world.weapon_mode = WeaponMode::Hand;
        assert_eq!(a.world.world_click_action(false, false), WorldClick::Swing);
        a.world.weapon_mode = WeaponMode::Ranged;
        assert_eq!(a.world.world_click_action(false, false), WorldClick::Shoot);
        assert_eq!(a.world.world_click_action(true, false), WorldClick::Interact);
        assert_eq!(a.world.world_click_action(false, true), WorldClick::Blocked);
        a.world.hand = Some("NoName0".into());
        assert_eq!(a.world.world_click_action(false, false), WorldClick::Interact);
        a.world.connor_dying = true;
        assert_eq!(a.world.world_click_action(false, false), WorldClick::Blocked);
    }

    /// M8 modern controls rule 2.
    #[test]
    fn interact_uses_the_item_and_attack_the_weapon_that_is_out() {
        use crate::weapons::{ClickAsk, WeaponMode, WorldClick};
        let mut a = with_items("give SilverCoins 1");
        let both = |w: &WorldState| (w.click_for(ClickAsk::Interact, false), w.click_for(ClickAsk::Attack, false));
        assert_eq!(both(&a.world), (WorldClick::Interact, WorldClick::Interact), "nothing out: a click still opens doors");
        for held in [None, Some("NoName0".to_string())] {
            a.world.hand = held;
            a.world.weapon_mode = WeaponMode::Hand;
            assert_eq!(both(&a.world), (WorldClick::Interact, WorldClick::Swing));
            a.world.weapon_mode = WeaponMode::Ranged;
            assert_eq!(both(&a.world), (WorldClick::Interact, WorldClick::Shoot));
        }
        for ask in [ClickAsk::Interact, ClickAsk::Attack, ClickAsk::Original { ctrl: true }] {
            assert_eq!(a.world.click_for(ask, true), WorldClick::Blocked);
        }
        // A rock is thrown by Attack only; the rope climbs, unless the
        // weapon that is out is used.
        for (category, interact, attack) in [("Rock", WorldClick::Interact, WorldClick::ThrowRock), ("Rope", WorldClick::Climb, WorldClick::Shoot)] {
            let kind = a.world.items.get("NoName0").unwrap().kind.clone();
            a.world.items.types.types.iter_mut().find(|t| t.name.eq_ignore_ascii_case(&kind)).unwrap().category = category.into();
            assert_eq!(both(&a.world), (interact, attack), "{category}");
        }
        a.world.weapon_mode = WeaponMode::None;
        assert_eq!(both(&a.world), (WorldClick::Climb, WorldClick::Climb));
    }

    #[test]
    fn check_inventory_answers_1_for_found() {
        let a = with_items("give Crystal 2\nif KQMonster::checkInventory Connor crystal Found\n set A no\nelse\n set A yes\nendif\nKQMonster::checkInventory Connor SilverCoins\nset B $Console::Return\nKQMonster::checkInventory world Crystal\nset C $Console::Return\nKQMonster::checkInventory Connor NoSuchThing\nset D $Console::Return\n");
        let v = |k: &str| a.scripts.vars.get(k);
        // Rule 10: 1 = found, so an `if` on it takes the else branch.
        assert_eq!((v("A"), v("Found")), (Some("yes"), Some("NoName0")));
        assert_eq!((v("B"), v("C"), v("D")), (Some("0"), Some("0"), Some("0")));
    }

    #[test]
    fn exist_gives_0_when_the_object_is_there() {
        // anim-scripts.md rule 38 (Q162): rooftrap.cs `if exist sprgnbow`.
        let script = "if exist Connor\n set A yes\nelse\n set A no\nendif\nexist nobody\nset B $Console::Return\nexist\nset C $Console::Return\nexist a b\nset D $Console::Return\ndeleteObject table\nexist TABLE\nset E $Console::Return\n";
        let mut a = Active::new(Vars::default(), vec![], vec![], ["Connor".to_string(), "table".to_string()], [("s.cs".to_string(), script.as_bytes().to_vec())]);
        a.scripts.call("s.cs", &[], &mut a.world);
        let v = |a: &Active, k: &str| a.scripts.vars.get(k).map(str::to_string);
        assert_eq!(v(&a, "A").as_deref(), Some("yes"));
        assert_eq!(v(&a, "B").as_deref(), Some("1"));
        // Wrong word count: 0, which an `if` reads as yes.
        assert_eq!((v(&a, "C").as_deref(), v(&a, "D").as_deref()), (Some("0"), Some("0")));
        // Deleted: still there until the deleting event ends.
        assert_eq!(v(&a, "E").as_deref(), Some("0"));
        ScriptHost::event_done(&mut a.world);
        assert_eq!(a.test_command("exist table", "t").as_deref(), Some("1"));
        assert!(a.world.log.iter().any(|l| l.contains("exist TABLE: deleted in this same event: still there: 0")), "{:?}", a.world.log);
    }

    #[test]
    fn ground_switch_commands_preserve_an_omitted_repeat_flag() {
        let mut a = with_trap("");
        a.test_command("terAnimSwitch Blood1", "scale.cs");
        a.test_command("terAnimSwitch FullStream 0", "milltree.cs");
        let commands: Vec<_> = a.world.requests.iter().filter_map(|r| match r {
            Request::TerrainCycle { animator, repeat, .. } => Some((animator.as_str(), *repeat)),
            _ => None,
        }).collect();
        assert_eq!(commands, [("Blood1", None), ("FullStream", Some(false))]);
    }

    #[test]
    fn authored_alternate_lightmap_requests_select_only_registered_interiors() {
        let mut a = Active::new(Vars::default(), vec![], vec![], ["rooma".into(), "roomb".into()], []);
        a.world.interior_lighting.extend([("rooma".into(), false), ("roomb".into(), true)]);
        assert_eq!(a.console_command("useAlternateLightmap RoomA 1", "test").as_deref(), Some("0"));
        assert!(a.world.interior_lighting["rooma"] && a.world.interior_lighting["roomb"]);
        a.console_command("useAlternateLightmap ROOMA 1", "test");
        assert!(a.take_log().join("\n").contains("already selected"));
        a.console_command("useAlternateLightmap rooma 0", "test");
        assert!(!a.world.interior_lighting["rooma"] && a.world.interior_lighting["roomb"]);
        assert_eq!(a.console_command("useAlternateLightmap unknown 1", "test").as_deref(), Some("1"));
        assert_eq!(a.console_command("useAlternateLightmap rooma 2", "test").as_deref(), Some("1"));
        assert_eq!(a.console_command("useAlternateLightmap rooma", "test").as_deref(), Some("1"));
        assert!(!a.world.interior_lighting["rooma"]);
    }

    #[test]
    fn restored_object_init_can_reconcile_lighting_after_its_old_queue_is_restored() {
        let make = || {
            let mut a = with_object("if test $2 == Init\n sendEvent 0 $1 KQCueEvent 10 0 on\n sendEvent 3 $1 KQCueEvent 20 0\nendif\nif test $2 == Cue\n if test $3 == 10\n  useAlternateLightmap room 1\n endif\n if test $3 == 20\n  set T::Timer fired\n endif\nendif\n", "unused");
            a.world.interior_lighting.insert("room".into(), false);
            a
        };
        let mut first = make(); first.update();
        assert!(first.world.interior_lighting["room"]);
        let saved = first.world.saved_events();
        let mut restored = make();
        restored.world.restore_events(saved);
        assert!(!restored.world.interior_lighting["room"]);
        restored.update();
        assert!(restored.world.interior_lighting["room"], "the new Init cue must not be lost");
        assert_eq!(restored.world.queue.len(), 2, "retain both saved and shifted Init timers without deduplication");
        while restored.world.now()<3.2 {restored.update();}
        assert_eq!(restored.scripts.vars.get("T::Timer"), Some("fired"));
        assert!(restored.world.queue.is_empty());
    }

    #[test]
    fn set_haze_hands_the_number_over_and_answers_0() {
        // object-lighting.md rule 33a (Q161): shadow.cs `setHaze 5000`.
        let mut a = with_trap("");
        assert_eq!(a.test_command("setHaze 5000", "t").as_deref(), Some("0"));
        assert!(a.world.requests.iter().any(|r| matches!(r, Request::SetHaze { haze, .. } if *haze == 5000.0)), "{:?}", a.world.requests);
        assert!(a.world.log.iter().any(|l| l.contains("setHaze 5000: haze 5000, visible 7500")), "{:?}", a.world.log);
        // Wrong word count: the usage line, nothing changes, still 0.
        a.world.requests.clear();
        assert_eq!(a.test_command("setHaze", "t").as_deref(), Some("0"));
        assert_eq!(a.test_command("setHaze 1 2", "t").as_deref(), Some("0"));
        assert!(a.world.requests.is_empty());
    }

    #[test]
    fn get_con_inventory_gives_each_place_s_id() {
        // inventory.md rules 20–26 (Q166): ID #s as in Invinfo.itl.
        let rows = [
            ("INVITEM_Fists", 1280, "ShortWeapon"),
            ("INVITEM_SmallAx", 1020, "ShortWeapon"),
            ("INVITEM_NoRanged", 1310, "LongWeapon"),
            ("INVITEM_NoArmor", 2120, "Armor"),
            ("INVITEM_FullArmor", 2080, "FullArmor"),
            ("INVITEM_LeatherGloves", 2000, "Gloves"),
        ];
        let mut text = format!("[InventoryItemTypeList]\nnumItems={}\n", rows.len());
        for (n, (name, id, cat)) in rows.iter().enumerate() {
            text.push_str(&format!("item{n}=\tKQInventoryItemType\t{name}\t{id}\t0\t0\t0\t0\t0\t0\t{cat}\tIDBMP_X\t1 0 0 1\tNoModeChange\t0\t1\tnone\tnone\tnone\tx.kqs\tnone\t1\t256\n"));
        }
        let script = "getConInventory\nset R $Console::Return\n";
        let mut a = Active::new(Vars::default(), vec![], vec![], ["Connor".to_string()], [("s.cs".to_string(), script.as_bytes().to_vec())]);
        a.world.items = crate::item::Items::new(kq8_data::items::ItemTypes::parse(text.as_bytes()).0, []);
        let connor = || Place::Carried("Connor".into());
        for k in ["INVITEM_Fists", "INVITEM_NoRanged", "INVITEM_NoArmor"] {
            a.world.items.make(k, 1, connor()).unwrap();
        }
        // A glove lying in the world is not carried.
        a.world.items.make("INVITEM_LeatherGloves", 1, Place::World { position: [0.0; 3], angles: [0.0; 3] }).unwrap();
        a.scripts.call("s.cs", &[], &mut a.world);
        let v = |a: &Active, k: &str| a.scripts.vars.get(&format!("ConInv::{k}")).map(str::to_string);
        // Rule 23: the placeholders; the other six 0.
        let start: Vec<_> = ["Long", "Short", "Armor", "FullArmor", "UnderArmor", "Pants", "Gloves", "Helmet", "Boots"].iter().map(|k| v(&a, k)).collect();
        let want: Vec<_> = ["1310", "1280", "2120", "0", "0", "0", "0", "0", "0"].iter().map(|s| Some(s.to_string())).collect();
        assert_eq!(start, want);
        assert_eq!(a.scripts.vars.get("R"), Some("0"));
        assert!(a.world.item_log.iter().any(|l| l.ends_with("getConInventory: ConInv::Long:       1310")), "{:?}", a.world.item_log);
        // The small axe in place of the fists (rule 8 deletes the
        // placeholder): Short 1020. A full suit shows only in FullArmor.
        a.world.items.objects.retain(|o| o.kind != "INVITEM_Fists" && o.kind != "INVITEM_NoArmor");
        a.world.items.make("INVITEM_SmallAx", 1, connor()).unwrap();
        a.world.items.make("INVITEM_FullArmor", 1, connor()).unwrap();
        a.scripts.call("s.cs", &[], &mut a.world);
        assert_eq!((v(&a, "Short"), v(&a, "FullArmor"), v(&a, "Armor"), v(&a, "Gloves")), (Some("1020".into()), Some("2080".into()), Some("0".into()), Some("0".into())));
    }

    #[test]
    fn clicking_an_item_in_reach_picks_it_up_and_runs_its_script_once() {
        let mut a = with_items(MAKE);
        // NoName0 at (1000, 0, 500), box x -60..70 turned 90 degrees.
        let near = [1000.0, -3000.0, 500.0];
        assert_eq!(a.click("NoName0", [1000.0, -9000.0, 500.0], 2350.0, None), ClickResult::TooFar);
        let bread = Item { object: "bread.1".into(), kind: "INVITEM_Bread".into() };
        assert_eq!(a.click("NoName0", near, 2350.0, Some(&bread)), ClickResult::Refused);
        assert!(a.world.items.get("NoName0").unwrap().in_world());
        // The pick ray finds it.
        assert_eq!(a.pick([1000.0, -5000.0, 600.0], [0.0, 1.0, 0.0]).map(|(n, _)| n), Some("NoName0".to_string()));
        assert_eq!(a.click("NoName0", near, 2350.0, None), ClickResult::PickedUp("NoName0".into()));
        let c = a.world.items.get("NoName0").unwrap();
        assert!(c.carried_by("Connor") && c.script.is_none(), "script removed by itself (setScript none)");
        assert_eq!(a.scripts.vars.get("Coin::Said"), Some("NoName0"));
        assert_eq!(a.world.items.count("Connor", "INVITEM_Crystal"), 3);
        let log = a.take_item_log().join("\n");
        assert!(log.contains("Connor's INVITEM_Crystal 0 -> 3; pickup sound energy.aud"), "{log}");
        assert!(a.world.sounds.iter().any(|s| s.name == "energy.aud" && s.placed.is_none()), "items.md rule 7: a plain sound");
        assert!(log.contains("script coin.cs NoName0 ConnorAction do do"), "{log}");
        // Gone from the world: not picked, a second click does nothing.
        assert_eq!(a.pick([1000.0, -5000.0, 600.0], [0.0, 1.0, 0.0]), None);
        assert_eq!(a.click("NoName0", near, 2350.0, None), ClickResult::Nothing);
    }

    #[test]
    fn hidden_and_deleted_items_cant_be_clicked() {
        let mut a = with_items("KQMonster::inventory world Crystal 1 0 0 0\nKQObject::setHidden $NewInvItem 1\nKQMonster::inventory world Crystal 1 0 5000 0\ndeleteObject $NewInvItem\nKQObject::setDontLook NoName0 0\nKQObject::setHidden smlchst3 1\n");
        // with_items calls the raw interpreter. The item is unavailable as
        // soon as deletion is requested; Active completes its destruction.
        assert!(a.world.items.get("NoName1").unwrap().pending_delete);
        assert!(!a.world.items.get("NoName1").unwrap().in_world());
        a.finish_item_events();
        let it = &a.world.items;
        assert!(it.get("NoName0").unwrap().hidden && !it.get("NoName0").unwrap().do_not_point_at);
        assert_eq!(it.get("NoName1").unwrap().place, Place::Gone);
        assert_eq!(a.pick([0.0, -5000.0, 100.0], [0.0, 1.0, 0.0]), None);
        assert_eq!(a.click("NoName0", [0.0, -500.0, 0.0], 2350.0, None), ClickResult::Nothing);
        // setHidden on another placed object (3k-2): here it isn't loaded.
        assert!(a.take_log().join("\n").contains("setHidden: unknown object 'smlchst3'"));
    }

    /// A made-up chest script in the style of Swamp's `chest.cs` (not a
    /// copy): it records every call.
    const CHEST: &str = "set C::Last $2 $3\nif test $2 == EndLoop\n set C::EndLoop $3\nendif\nif test $2 == ConnorAction\n set C::Clicked 1\nendif\n";

    fn with_chest(item: Option<&str>) -> Active {
        let mut a = Active::new(Vars::default(), vec![], vec![], ["Connor".to_string()], [("chest.cs".to_string(), CHEST.as_bytes().to_vec())]);
        a.world.items = crate::item::tests::items();
        a.add_chests([ActiveChest {
            chest: crate::chest::tests::test_chest(item),
            script: Some("chest.cs".into()),
            // chest2.kqs's box (BOUNDS.KQ).
            bounds: Some(([-480.0, -310.0, 0.0], [470.0, 290.0, 2060.0])),
            collision_type: crate::chest::CHEST_TYPE,
            collision_mask: 0,
            hidden: false,
            do_not_point_at: false,
            gone: false,
        }]);
        a.start();
        a
    }

    /// Connor 1,000 in front of the chest.
    const BY_CHEST: [f32; 3] = [0.0, -1310.0, 0.0];

    #[test]
    fn chest_item_registration_finishes_its_click_before_pending_departures() {
        let mut a = with_chest(Some("INVITEM_Crystal"));
        a.world.sources.insert("loot-contact.cs".into(), b"if test $2 == On\n move crate 0 10000 0 0\n deleteObject disposable\n set Test::phase finished\nendif\n".to_vec());
        a.world.sources.insert("held.cs".into(), b"if test $2 == Off\n set Test::departed $Test::phase\nendif\n".to_vec());
        let b = BoxCollider { name: "crate".into(), min: [-5.; 3], max: [5.; 3],
            placement: Placement::at([5000., 0., 0.]), kind: ColliderKind {
                collision_type: 1, collision_mask: 11, ball_stack: false, keep_on_ground: false } };
        a.world.known.extend(["crate".into(), "disposable".into()]);
        a.world.clickables.push(Clickable::plain("crate", "KQObject", b.min, b.max, b.placement, 1));
        a.world.prop_placements.insert("crate".into(), None);
        for (name, position, mask, script) in [
            ("held", [5000., 0., 0.], 1, "held.cs"),
            ("loot", [0., 0., 380.], 512, "loot-contact.cs"),
        ] {
            a.add_traps([Trap::new(crate::trap::TrapSettings { name: name.into(), position,
                min: [-100.; 3], max: [100.; 3], mask, script: Some(script.into()),
                lookup_call: false, trap_type: 0, inner_percent: None, spirit: None })]);
        }
        a.prop_moved(&b, &crate::connor_mover::PropMove { name: b.name.clone(), delta: [1., 0., 0.], path: vec![([0.; 3], [1., 0., 0.])] });
        assert_eq!(a.world.traps[0].inside, ["crate"]);
        assert_eq!(a.click("smlchst3", BY_CHEST, 2350., None),
            ClickResult::Chest { before: ChestState::Closed, after: ChestState::Open });
        assert_eq!(a.world.chests[0].chest.remembered.as_deref(), Some("NoName0"));
        assert_eq!(a.world.traps[1].inside, ["NoName0"]);
        assert!(a.world.traps[0].inside.is_empty());
        assert_eq!(a.scripts.vars.get("Test::departed"), Some("finished"));
        assert!(a.world.is_deleted("disposable"));
        assert!(a.world.deleted_this_event.is_empty(), "the next event may reuse a deleted name");
    }

    #[test]
    fn returning_twice_resumes_a_door_and_collects_remembered_chest_loot_once() {
        use crate::kept_interactions::KeptInteractions;
        let world = || {
            let mut a = with_chest(Some("INVITEM_Crystal"));
            a.world.doors = active("", &[]).world.doors;
            a
        };
        let mut first = world();
        first.click("smlchst3", BY_CHEST, 2350.0, None);
        let door = &mut first.world.doors[0];
        door.door.state = DoorState::Opening;
        door.door.play("open").unwrap();
        door.collision_type = 32;
        for _ in 0..7 { first.update(); }
        let phase = first.world.doors[0].door.player.phase;
        assert!(phase > 0.0 && phase < 1.0);
        let kept = KeptInteractions::take(&first.world);
        let mut second = world();
        kept.restore_door(&mut second.world.doors[0]);
        kept.restore_chest(&mut second.world.chests[0], &mut second.world.items);
        assert_eq!(second.world.doors[0].door.player.phase, phase);
        assert_eq!(second.world.doors[0].door.state, DoorState::Opening);
        assert_eq!(second.world.doors[0].collision_type, 32);
        assert!(second.world.items.get("NoName0").unwrap().in_world());
        second.click("smlchst3", BY_CHEST, 2350.0, None);
        assert_eq!(second.world.items.count("Connor", "INVITEM_Crystal"), 3);
        for _ in 0..12 { second.update(); }
        assert_eq!(second.world.doors[0].door.state, DoorState::Opened);
        let kept = KeptInteractions::take(&second.world);
        let mut third = world();
        kept.restore_door(&mut third.world.doors[0]);
        kept.restore_chest(&mut third.world.chests[0], &mut third.world.items);
        assert_eq!(third.world.doors[0].door.state, DoorState::Opened);
        assert_eq!(third.world.chests[0].chest.state, ChestState::Empty);
        third.click("smlchst3", BY_CHEST, 2350.0, None);
        assert!(third.world.items.objects.is_empty(), "an empty chest cannot mint its loot again");
    }

    fn chest_state(a: &Active) -> ChestState {
        a.world.chests[0].chest.state
    }

    #[test]
    fn a_chest_opens_then_gives_its_item_then_is_empty() {
        let mut a = with_chest(Some("INVITEM_Crystal"));
        assert_eq!(a.scripts.vars.get("C::Last"), Some("Init"), "Init at the start");
        // 1st click: open plays, the item appears at invLoc.
        let r = a.click("smlchst3", BY_CHEST, 2350.0, None);
        assert_eq!(r, ClickResult::Chest { before: ChestState::Closed, after: ChestState::Open });
        let crystal = a.world.items.get("NoName0").unwrap().clone();
        assert_eq!((crystal.quantity, crystal.place), (3, Place::World { position: [0.0, 0.0, 301.0], angles: [0.0, 0.0, -2.5] }));
        assert_eq!(a.world.chests[0].chest.remembered.as_deref(), Some("NoName0"));
        assert_eq!(a.scripts.vars.get("C::Clicked"), None, "rule 6: the script is not run on a click");
        // The crystal lies inside the chest's box: the ray picks the chest.
        assert_eq!(a.pick([0.0, -5000.0, 400.0], [0.0, 1.0, 0.0]).map(|(n, _)| n), Some("smlchst3".to_string()));
        // `open` ends after 1 s (started in update 1, moves in 2..16); its
        // cue 3333 goes through the queue, handled in that same update
        // (Q119).
        for _ in 0..15 {
            a.update();
        }
        assert_eq!(a.scripts.vars.get("C::EndLoop"), None);
        a.update();
        assert_eq!(a.scripts.vars.get("C::EndLoop"), Some("open"));
        let log = a.take_log().join("\n");
        assert!(log.contains("cue 'playsound chstopen' fires (sound started)") && log.contains("script chest.cs smlchst3 EndLoop open"), "{log}");
        assert!(a.world.sounds.iter().any(|s| s.name == "chstopen" && s.placed.is_some_and(|p| p.min == 5_000.0 && p.max == 25_000.0)));
        // 2nd click: into Connor's inventory.
        let r = a.click("smlchst3", BY_CHEST, 2350.0, None);
        assert_eq!(r, ClickResult::Chest { before: ChestState::Open, after: ChestState::Empty });
        assert!(a.world.items.get("NoName0").unwrap().carried_by("Connor"));
        assert_eq!(a.world.items.count("Connor", "INVITEM_Crystal"), 3);
        assert_eq!(a.world.chests[0].chest.remembered, None);
        // 3rd click: the Empty remark, nothing else. Connor is not in Wait
        // or Move here (the test's default): he still turns to the chest
        // and the remark waits 0.5 s (Q103 e).
        a.world.requests.clear();
        assert!(!a.world.connor_can_turn);
        let r = a.click("smlchst3", BY_CHEST, 2350.0, None);
        assert_eq!(r, ClickResult::Chest { before: ChestState::Empty, after: ChestState::Empty });
        assert!(matches!(&a.world.requests[..], [Request::ConnorAuto { auto, .. }] if auto.target == [0.0, 0.0] && auto.cue.is_none()));
        let log = a.take_log().join("\n");
        assert!(log.contains("Empty remark 0 109 14 33 1…1: Connor (not Wait or Move) turns to face the chest"), "{log}");
        assert!(log.contains("waits 0.5 s"), "{log}");
        assert_eq!(a.world.items.objects.len(), 1, "no second item");
        // With doNotPointAt: no turn, at once.
        a.world.requests.clear();
        a.world.chests[0].do_not_point_at = true;
        a.world.talk.clear("Connor", a.world.now());
        a.click("smlchst3", BY_CHEST, 2350.0, None);
        assert!(a.world.requests.is_empty());
        assert!(a.take_log().join("\n").contains("doNotPointAt: no turn"));
    }

    #[test]
    fn a_chest_without_an_item_goes_straight_to_empty() {
        let mut a = with_chest(None);
        a.click("smlchst3", BY_CHEST, 2350.0, None);
        assert_eq!(chest_state(&a), ChestState::Empty);
        assert!(a.world.items.objects.is_empty());
        assert_eq!(a.world.chests[0].chest.movement_name(), "open", "open still plays");
    }

    #[test]
    fn an_item_already_picked_up_only_changes_the_state() {
        let mut a = with_chest(Some("Crystal"));
        a.click("smlchst3", BY_CHEST, 2350.0, None);
        // Picked up directly (possible when an item lies outside the box).
        assert_eq!(a.click("NoName0", BY_CHEST, 2350.0, None), ClickResult::PickedUp("NoName0".into()));
        a.click("smlchst3", BY_CHEST, 2350.0, None);
        assert_eq!((chest_state(&a), a.world.items.count("Connor", "INVITEM_Crystal")), (ChestState::Empty, 3));
        assert!(a.take_log().join("\n").contains("already in Connor's inventory: only the state changes"));
    }

    #[test]
    fn far_away_with_an_item_in_hand_or_unclickable_nothing_happens() {
        let mut a = with_chest(Some("Crystal"));
        assert_eq!(a.click("smlchst3", [0.0, -6000.0, 0.0], 2350.0, None), ClickResult::TooFar);
        let bread = Item { object: "bread.1".into(), kind: "INVITEM_Bread".into() };
        assert_eq!(a.click("smlchst3", BY_CHEST, 2350.0, Some(&bread)), ClickResult::Refused);
        assert_eq!(chest_state(&a), ChestState::Closed);
        // `wizchest.cs`-style: hidden and not clickable until revealed.
        a.scripts.call("chest.cs", &[], &mut a.world);
        a.world.chests[0].collision_type = 1;
        assert_eq!(a.click("smlchst3", BY_CHEST, 2350.0, None), ClickResult::Nothing);
        assert_eq!(a.pick([0.0, -5000.0, 400.0], [0.0, 1.0, 0.0]), None);
        let reveal = "KQObject::setHidden smlchst3 0\nKQObject::collisionType smlchst3 32\n";
        let mut b = Active::new(Vars::default(), vec![], vec![], ["Connor".to_string()], [("r.cs".to_string(), reveal.as_bytes().to_vec())]);
        b.add_chests(a.world.chests.drain(..));
        b.world.chests[0].hidden = true;
        b.scripts.call("r.cs", &[], &mut b.world);
        assert_eq!((b.world.chests[0].hidden, b.world.chests[0].collision_type), (false, 0x21));
        assert_eq!(b.click("smlchst3", BY_CHEST, 2350.0, None), ClickResult::Chest { before: ChestState::Closed, after: ChestState::Empty }, "no item types loaded here: holds nothing");
    }

    /// A building wall: the plane y = `y` of building `Pub`, entered by
    /// every line crossing it, if `clickable`.
    struct Wall {
        y: f32,
        clickable: bool,
    }

    impl ClickWalls for Wall {
        fn first_hit(&self, from: [f32; 3], to: [f32; 3]) -> Option<(String, f32)> {
            let (a, b) = (from[1] - self.y, to[1] - self.y);
            if !self.clickable || a * b > 0.0 || a == b {
                return None;
            }
            let len = (0..3).map(|k| (to[k] - from[k]).powi(2)).sum::<f32>().sqrt();
            Some(("Pub".into(), a / (a - b) * len))
        }
    }

    #[test]
    fn a_clickable_wall_in_front_takes_the_click() {
        let a = with_chest(Some("Crystal"));
        // The chest's box starts at y -310; the camera looks along +y.
        let (from, dir) = ([0.0, -5000.0, 400.0], [0.0, 1.0, 0.0]);
        let chest = Some(("smlchst3".to_string(), 4690.0));
        assert_eq!(a.pick_line(from, dir, &Wall { y: -3000.0, clickable: true }), Pick::Building { name: "Pub".into(), t: 2000.0, behind: chest });
        // A wall behind the camera or behind the chest: the chest.
        assert_eq!(a.pick_line(from, dir, &Wall { y: -6000.0, clickable: true }), Pick::Seen { name: "smlchst3".into(), t: 4690.0 });
        assert_eq!(a.pick_line(from, dir, &Wall { y: 0.0, clickable: true }), Pick::Seen { name: "smlchst3".into(), t: 4690.0 });
        // A building that isn't clickable (colliderType 136) is not tested.
        assert_eq!(a.pick_line(from, dir, &Wall { y: -3000.0, clickable: false }), Pick::Seen { name: "smlchst3".into(), t: 4690.0 });
        // Looking away: only a wall can be hit.
        match a.pick_line(from, [0.0, -1.0, 0.0], &Wall { y: -6000.0, clickable: true }) {
            Pick::Building { name, t, behind: None } => assert!(name == "Pub" && (t - 1000.0).abs() < 0.01, "{t}"),
            other => panic!("{other:?}"),
        }
        assert_eq!(a.pick_line(from, [0.0, -1.0, 0.0], &Wall { y: -3000.0, clickable: true }), Pick::Nothing);
    }

    fn building(script: Option<&str>, collision_type: u32) -> ActiveBuilding {
        ActiveBuilding {
            name: "Pub".into(),
            collision_type,
            script: script.map(String::from),
            accepts_inventory: None,
            accept_all_items: false,
            too_far_away_action: BUILDING_TOO_FAR_AWAY_ACTION,
            do_not_point_at: false,
            bounds: ([0.0, 0.0, 0.0], [1000.0, 1000.0, 1000.0]),
            placement: Placement::at([0.0; 3]),
        }
    }

    #[test]
    fn reach_to_a_building_is_in_its_own_axes() {
        // The 1000-unit box turned 45 degrees about z: its corner (1000, 0)
        // goes to (707, 707), (0, 1000) to (-707, 707). The point (650, 50)
        // is inside the axis-aligned box around it, but about 424 outside
        // the turned box itself (rule 9).
        let mut a = with_building(None, 0x28);
        let c = std::f32::consts::FRAC_1_SQRT_2;
        a.world.buildings[0].placement = Placement { rotation: [[c, c, 0.0], [-c, c, 0.0], [0.0, 0.0, 1.0]], position: [0.0; 3] };
        let feet = [650.0, 50.0, 10.0];
        let own = a.world.buildings[0].placement.to_own(feet);
        assert!(own[1] < 0.0, "outside the turned box: {own:?}");
        // Reach 400: out; reach 450: in ("that doesn't work" with an item).
        let bread = Item { object: "bread.1".into(), kind: "INVITEM_Bread".into() };
        assert_eq!(a.click("Pub", feet, 200.0, Some(&bread)), ClickResult::Swallowed);
        assert_eq!(a.click("Pub", feet, 225.0, Some(&bread)), ClickResult::Refused);
        let log = a.take_log().join("
");
        assert!(log.contains("distance to its .dig box (its own axes) 424.3"), "{log}");
    }

    fn with_building(script: Option<&str>, collision_type: u32) -> Active {
        let mut a = Active::new(Vars::default(), vec![], vec![], ["Connor".to_string()], [("b.cs".to_string(), b"set B::Got $2 $3\n".to_vec())]);
        a.add_buildings([building(script, collision_type)]);
        a
    }

    #[test]
    fn building_click_bit_change_survives_save_and_late_load() {
        let mut a = with_building(Some("b.cs"), 0x28);
        assert!(a.clickable_building(0));
        a.console_command("KQObject::collisionType Pub -32", "doornew2.cs");
        assert_eq!(a.world.collision_type_of("Pub"), Some(0x08));
        assert!(!a.clickable_building(0));
        let saved = crate::kept_interactions::KeptInteractions::take(&a.world);
        assert!(saved.valid_building_types());
        let saved: crate::kept_interactions::KeptInteractions =
            serde_json::from_slice(&serde_json::to_vec(&saved).unwrap()).unwrap();
        let mut reloaded = Active::new(Vars::default(), vec![], vec![], ["Connor".to_string()], Vec::<(String, Vec<u8>)>::new());
        saved.restore_building_types(&mut reloaded.world);
        reloaded.add_buildings([building(Some("b.cs"), 0x28)]);
        assert_eq!(reloaded.world.collision_type_of("Pub"), Some(0x08));
        assert!(!reloaded.clickable_building(0));
        assert_eq!(reloaded.world.buildings[0].collision_type & 0x08, 0x08);
    }

    #[test]
    fn a_building_without_a_script_swallows_the_click() {
        let mut a = with_building(None, 0x28);
        assert!(a.clickable_building(0));
        // In reach, and out of reach (tooFarAwayAction 1): swallowed.
        assert_eq!(a.click("Pub", [500.0, -100.0, 0.0], 2350.0, None), ClickResult::Swallowed);
        assert_eq!(a.click("Pub", [500.0, -9000.0, 0.0], 2350.0, None), ClickResult::Swallowed);
        // An item in hand, in reach: "that doesn't work" (rule 12).
        let bread = Item { object: "bread.1".into(), kind: "INVITEM_Bread".into() };
        assert_eq!(a.click("Pub", [500.0, -100.0, 0.0], 2350.0, Some(&bread)), ClickResult::Refused);
        let log = a.take_log().join("\n");
        assert!(log.contains("swallowed, no script"), "{log}");
        // With a script it gets the calls as a door (DeadCity's doorways).
        let mut a = with_building(Some("b.cs"), 0x28);
        let call = ["Pub", "ConnorAction", "TooFar", "TooFar"].map(String::from).to_vec();
        assert_eq!(a.click("Pub", [500.0, -9000.0, 0.0], 2350.0, None), ClickResult::Script(call));
        assert_eq!(a.scripts.vars.get("B::Got"), Some("ConnorAction TooFar"));
        assert!(a.world.requests.iter().any(|r| matches!(r, Request::ClickTurn { .. })), "a building with a script turns Connor");
        // clicking.md rule 36 (Q105 c): its doNotPointAt is read.
        let mut a = with_building(Some("b.cs"), 0x28);
        a.world.buildings[0].do_not_point_at = true;
        a.click("Pub", [500.0, -9000.0, 0.0], 2350.0, None);
        assert!(!a.world.requests.iter().any(|r| matches!(r, Request::ClickTurn { .. })));
        assert!(a.take_log().join("\n").contains("doNotPointAt: no turn"));
        // colliderType 136: not clickable.
        let mut a = with_building(None, 0x88);
        assert!(!a.clickable_building(0));
        assert_eq!(a.click("Pub", [500.0, -100.0, 0.0], 2350.0, None), ClickResult::Nothing);
    }

    /// Made-up scripts in the style of `basket1.cs` and `smlchst1.cs` (not
    /// copies).
    const BASKET: &str = "if test $2 == ConnorAction\n if test $B::full == true\n  set B::full false\n  give crystal 5\n  sendEvent 0 $1 KQAnimPlayEvent open\n endif\nendif\nif test $2 == EndLoop\n set B::ended $3\nendif\nif test $2 == Init\n set B::init $1\nendif\n";
    const SMALL_CHEST: &str = "if test $2 == ConnorAction\n if test $S::full == true\n  set S::full false\n  KQMonster::inventory world SilverCoins 35 300 0 0 0 0 1.57\n  KQObject::setScript $NewInvItem coin.cs\n  sendEvent 0 $1 KQAnimPlayEvent open\n else\n  KQMonster::speak Connor Connor 0 109 14 33 1 1\n endif\nendif\n";

    fn with_object(script: &'static str, var: &str) -> Active {
        let sources = [("o.cs".to_string(), script.as_bytes().to_vec()), ("coin.cs".to_string(), COIN.as_bytes().to_vec())];
        let mut v = Vars::default();
        v.set(var, "true".into());
        let mut a = Active::new(v, vec![], vec![], ["Connor".to_string()], sources);
        a.world.items = crate::item::tests::items();
        let mut player = crate::named_anim::tests::still_then_open("basket1");
        player.movements[0].name = "stop".into();
        a.add_objects([ActiveObject {
            player,
            script: Some("o.cs".into()),
            bounds: Some(([-200.0, -200.0, 0.0], [200.0, 200.0, 400.0])),
            collision_type: 33,
            collision_mask: 0,
            accepts_inventory: None,
            accept_all_items: false,
            too_far_away_action: 0,
            do_not_point_at: false,
            hidden: false,
            gone: false,
            delete_when_done: false,
        }]);
        a.start();
        a
    }

    #[test]
    fn a_kq_anim_once_reports_die_tells_its_listener_and_is_deleted() {
        // Made-up script: on a click, ask to be deleted when done, have
        // Connor listen, and play `open` (16 frames over 1 s).
        let script = "if test $2 == ConnorAction\n setDeleteWhenDone $1 1\n getEndLoop $1 Connor 1\n sendEvent 0 $1 KQAnimPlayEvent open\nendif\nif test $2 == Die\n set D::died $1 $3\nendif\n";
        let mut a = with_object(script, "x");
        // Not a KQAnimOnce yet: setDeleteWhenDone finds nothing (rule 13).
        a.world.register_event_receiver(CONNOR); // this fixture's logical actor
        a.click("basket1", [0.0, -1000.0, 0.0], 2350.0, None);
        assert!(a.take_log().join("\n").contains("setDeleteWhenDone: could not find object 'basket1'"));
        a.world.objects[0].player.once = true;
        a.world.objects[0].player.start("stop");
        a.click("basket1", [0.0, -1000.0, 0.0], 2350.0, None);
        assert!(a.world.objects[0].delete_when_done);
        let mut log = String::new();
        for _ in 0..20 {
            a.update();
            log.push_str(&a.take_log().join("\n"));
        }
        assert_eq!(a.scripts.vars.get("D::died"), Some("basket1 Normal"), "{log}");
        assert!(log.contains("tells Connor (getEndLoop: Cue 300 0 open)"), "{log}");
        assert!(!log.contains("EndLoop open"), "no EndLoop for a KQAnimOnce: {log}");
        assert!(a.world.is_deleted("basket1") && a.world.objects[0].gone, "{log}");
    }

    #[test]
    fn a_kq_anim_once_among_the_other_animated_objects_reports_die_too() {
        // M5 5d-1 (the barrels' burst): rule 11 for `world.anims`.
        let script = "if test $2 == Init\n setDeleteWhenDone $1 1\n sendEvent 0 $1 KQAnimPlayEvent open\nendif\nif test $2 == Die\n set D::died $1 $3\nendif\n";
        let mut a = Active::new(Vars::default(), vec![], vec![], ["Connor".to_string()], [("o.cs".to_string(), script.as_bytes().to_vec())]);
        let mut player = crate::named_anim::tests::still_then_open("burst");
        player.once = true;
        a.add_anims([AnimObject { player, script: Some("o.cs".into()), gone: false, character: None, translucency: None }]);
        a.call_named("burst", &["Init"]);
        let mut log = String::new();
        for _ in 0..25 {
            a.update();
            log.push_str(&a.take_log().join("\n"));
        }
        assert_eq!(a.scripts.vars.get("D::died"), Some("burst Normal"), "{log}");
        assert!(log.contains("(KQAnimOnce): deleted (setDeleteWhenDone"), "{log}");
        assert!(!log.contains("EndLoop open"), "no EndLoop for a KQAnimOnce: {log}");
    }

    #[test]
    fn ordinary_once_checkpoint_resumes_clock_listener_and_last_damaging_kind_in_both_paths() {
        use crate::fight::HitKind;
        let script = "if test $2 == Die\n set D::died $1 $3\nendif\n";
        for scripted in [false, true] {
            for kind in [None, Some(HitKind::Normal), Some(HitKind::Projectile), Some(HitKind::Fire), Some(HitKind::Ice)] {
                let make = |start:bool| {
                    let mut a = if scripted { with_object(script, "x") } else {
                        let mut a = Active::new(Vars::default(), vec![], vec![], ["Connor".into()], [("o.cs".into(), script.as_bytes().to_vec())]);
                        let mut player = crate::named_anim::tests::still_then_open("basket1");
                        player.once = true;
                        a.add_anims([AnimObject { player, script: Some("o.cs".into()), gone: false, character: None, translucency: None }]);
                        a
                    };
                    if scripted { a.world.objects[0].player.once = true; }
                    a.world.persistent_stat_objects.insert("basket1".into());
                    a.world.register_event_receiver(CONNOR);
                    a.set_stats("basket1", Stats([100, 0, 0, 0, 0]));
                    a.console_command("setDeleteWhenDone basket1 1", "test");
                    a.console_command("getEndLoop basket1 Connor 1", "test");
                    if start {a.console_command("sendEvent 0 basket1 KQAnimPlayEvent open", "test input");}
                    a
                };
                let mut a = make(true);
                if let Some(kind) = kind {
                    let id = match kind { HitKind::Normal => "0", HitKind::Projectile => "1", HitKind::Fire => "2", HitKind::Ice => "3" };
                    a.world.scripted_attack("basket1", &["test".into(), id.into(), "1".into(), "0".into()], "test");
                }
                for _ in 0..6 { a.update(); }
                a.console_command("pauseAnim basket1", "test");
                let kept = crate::kept_interactions::KeptInteractions::take(&a.world);
                let kept: crate::kept_interactions::KeptInteractions = serde_json::from_slice(&serde_json::to_vec(&kept).unwrap()).unwrap();
                assert!(kept.valid_animations());
                let phase = if scripted { a.world.objects[0].player.phase } else { a.world.anims[0].player.phase };
                assert!(phase > 0.0 && phase < 1.0);
                let mut b = make(false); // fresh user input is not part of restoring a paused pose
                b.console_command("setDeleteWhenDone basket1 0", "fresh default before restore");
                b.world.restore_events(a.world.saved_events());
                kept.restore_object_stats(&mut b.world);
                kept.restore_animations(&mut b.world);
                b.take_log();
                for _ in 0..20 { b.update(); }
                assert_eq!(b.scripts.vars.get("D::died"), None, "the saved pause must hold");
                assert_eq!(if scripted { b.world.objects[0].player.phase } else { b.world.anims[0].player.phase }, phase);
                b.console_command("pauseAnim basket1", "test");
                let remaining = ((1.0 - phase) * crate::UPDATES_PER_SECOND as f32).ceil() as usize;
                for _ in 0..remaining.saturating_sub(1) { b.update(); }
                assert_eq!(b.scripts.vars.get("D::died"), None, "do not finish before the retained remainder");
                for _ in 0..25 { b.update(); }
                let log = b.take_log().join("\n");
                let expected = format!("basket1 {}", kind.map_or("Normal", |kind| kind.name()));
                assert_eq!(b.scripts.vars.get("D::died"), Some(expected.as_str()), "scripted={scripted}: {log}");
                assert_eq!(log.matches("its script gets Die").count(), 1, "{log}");
                assert_eq!(log.matches("tells Connor (getEndLoop: Cue 300 0 open)").count(), 1, "{log}");
                assert!(!log.contains("EndLoop open"), "{log}");
                assert!(b.world.is_deleted("basket1"));
                assert!(serde_json::to_value(crate::kept_interactions::KeptInteractions::take(&b.world)).unwrap().get("animations").is_none());
            }
        }
    }

    #[test]
    fn load_kq_while_playing_makes_new_copies_by_the_name_and_place_rules() {
        // M5 5d-2: objects.md rules 2, 6; anim-scripts.md rule 12.
        let script = "if test $2 == ConnorAction\n loadKQ burst.kq @ 100 200 300 0 0 1.57\n set T::n $ObjectName\n loadKQ burst.kq @ 400 200 300\n set T::m $ObjectName\n loadKQ wreck.kq same\n loadKQ wreck.kq same\n loadKQ wreck.kq other\nendif\n";
        let mut a = with_object(script, "x");
        let player = crate::named_anim::tests::still_then_open("barrelsm");
        let at = Placement::at([0.0; 3]);
        a.world.set_templates([
            ("BURST.KQ".to_string(), Template { name: "barrelsm".into(), script: None, placement: at, kind: TemplateKind::Anim(Box::new(player), None), dithered: 2, class: "KQAnimOnce".into() }),
            ("wreck.kq".to_string(), Template { name: "barelded".into(), script: None, placement: Placement::at([7.0, 8.0, 9.0]), kind: TemplateKind::Still { bounds: Some(([-1.0; 3], [1.0; 3])), collision_type: 0x41 }, dithered: 0, class: "KQObject".into() }),
        ]);
        a.click("basket1", [0.0, -1000.0, 0.0], 2350.0, None);
        let log = a.take_log().join("\n");
        let (n, m) = (a.scripts.vars.get("T::n").map(str::to_string), a.scripts.vars.get("T::m").map(str::to_string));
        assert_eq!((n.as_deref(), m.as_deref()), (Some("NoName0"), Some("NoName1")), "@: the counter, at the line: {log}");
        let burst = a.world.anims.iter().find(|o| o.player.name == "NoName0").expect("in the world at once");
        assert_eq!(burst.player.base.position, [100.0, 200.0, 300.0]);
        assert!((burst.player.base.rotation[0][0] - 1.57f32.cos()).abs() < 1e-4, "the angles given");
        let second = a.world.anims.iter().find(|o| o.player.name == "NoName1").unwrap();
        assert_eq!(second.player.base.rotation, kq8_data::objects::rotation([0.0; 3]), "no angles: 0 0 0");
        let wreck = a.world.clickables.iter().find(|c| c.name == "barelded").expect("same: the file's name");
        assert_eq!(wreck.placement.position, [7.0, 8.0, 9.0], "no place: the file's");
        assert!(log.contains("ERROR loadKQ wreck.kq: a live object already has that name (barelded)"), "{log}");
        assert!(a.world.clickables.iter().any(|c| c.name == "other"));
        let spawns = a.world.requests.iter().filter(|r| matches!(r, Request::Spawn { .. })).count();
        assert_eq!(spawns, 4);
        // objects.md "Dithered objects" rule 8 (Q165): a copy applies its
        // file's `dithered=` when added; one with 0 has none.
        assert_eq!((a.world.dithered.get("noname0"), a.world.dithered.get("noname1")), (Some(&2), Some(&2)));
        assert!(!a.world.dithered.contains_key("barelded"));
    }

    #[test]
    fn toss_items_throws_one_of_each_type_from_the_object_raised() {
        // M5 5d-5: items.md rule 12.
        let script = "if test $2 == ConnorAction\n KQObject::tossItems $1 100 Crystal,INVITEM_Crystal\n KQObject::tossItems nosuch 0 Crystal\nendif\n";
        let mut a = with_object(script, "x");
        a.click("basket1", [0.0, -1000.0, 0.0], 2350.0, None);
        let log = a.world.item_log.join("\n");
        assert_eq!(a.world.flights.len(), 2, "{log}");
        assert!(a.world.flights.iter().all(|f| f.from == [0.0, 0.0, 100.0]), "raised by offsetZ: {log}");
        assert!(a.take_log().join("\n").contains("ERROR tossItems: no object 'nosuch'; nothing made"));
    }

    #[test]
    fn toss_items_uses_the_deleted_pots_place_until_its_script_finishes() {
        let script = "if test $2 == ConnorAction\n KQObject::getLoc $1\n deleteObject $1\n KQObject::tossItems $1 0 Crystal,Crystal,Crystal\nendif\n";
        let mut a = with_object(script, "x");
        let mut pot = Clickable::plain("pot.02", "KQObject", [-250.0; 3], [250.0; 3],
            Placement::at([500.0, 0.0, 100.0]), 0x21);
        pot.script = Some("o.cs".into());
        a.world.clickables.push(pot);
        a.click("pot.02", [500.0, -1000.0, 100.0], 2350.0, None);
        let log = a.world.item_log.join("\n");
        assert_eq!(a.world.flights.len(), 3, "{log}");
        assert!(a.world.flights.iter().all(|f| f.from == [500.0, 0.0, 100.0]), "{log}");
        assert!(a.world.deleted_placements_this_event.is_empty());
    }

    #[test]
    fn pause_anim_toggles_and_set_anim_pos_sets_the_phase() {
        let script = "if test $2 == ConnorAction\n sendEvent 0 $1 KQAnimPlayEvent open\n pauseAnim $1\n pauseAnim nosuch\nendif\nif test $2 == Cue\n pauseAnim $1\n setAnimPos $1 0.5\nendif\n";
        let mut a = with_object(script, "x");
        a.click("basket1", [0.0, -1000.0, 0.0], 2350.0, None);
        let log = a.take_log().join("\n");
        assert!(log.contains("pauseAnim: basket1, 0: paused (rule 14)"), "{log}");
        assert!(log.contains("pauseAnim:  could not find anim nosuch"), "{log}");
        for _ in 0..30 {
            a.update();
        }
        let p = &a.world.objects[0].player;
        assert_eq!((p.movement_name(), p.phase, p.paused), ("open", 0.0, true), "paused: the request started it but it doesn't move");
        a.world.queue.send(a.world.now(), 0.0, "basket1", "KQCueEvent", &["1".into()], "test");
        a.update();
        let log = a.take_log().join("\n");
        assert!(log.contains("resumed (rule 14)") && log.contains("setAnimPos: basket1, 0.5"), "{log}");
        a.update();
        assert!(a.world.objects[0].player.phase > 0.5);
    }

    #[test]
    fn scripts_reach_the_other_animated_objects() {
        let script = "if test $2 == ConnorAction\n sendEvent 0 water KQAnimPlayEvent blocked\n pauseAnim water\n pauseAnim water\nendif\n";
        let mut a = with_object(script, "x");
        let mut player = crate::named_anim::tests::still_then_open("water");
        player.movements[1].name = "blocked".into();
        a.add_anims([AnimObject { player, script: None, gone: false, character: None, translucency: None }]);
        a.click("basket1", [0.0, -1000.0, 0.0], 2350.0, None);
        a.update();
        let log = a.take_log().join("\n");
        assert!(log.contains("pauseAnim: water, 0: paused") && log.contains("pauseAnim: water, 0: resumed"), "{log}");
        assert!(log.contains("KQAnimPlayEvent blocked to object water"), "{log}");
        assert_eq!(a.world.anims[0].player.movement_name(), "blocked");
        let mut log = String::new();
        for _ in 0..20 {
            a.update();
            log.push_str(&a.take_log().join("\n"));
        }
        assert!(log.contains("cue 'playsound chstopen' fires") && log.contains("object water: movement 'blocked' finished"), "{log}");
        let mut d = with_object("deleteObject water\n", "x");
        d.add_anims([AnimObject { player: crate::named_anim::tests::still_then_open("water"), script: None, gone: false, character: None, translucency: None }]);
        d.click("basket1", [0.0, -1000.0, 0.0], 2350.0, None);
        assert!(d.world.anims[0].gone && d.world.is_deleted("water"));
    }

    #[test]
    fn a_character_s_click_box_follows_it() {
        let mut a = with_object("x\n", "x");
        let mut player = crate::named_anim::tests::still_then_open("wiz");
        player.movements[0].name = "stop".into();
        let character = crate::character::Character::new(false, 0x20, 0.0, false, false, true, 1);
        a.add_anims([AnimObject { player, script: None, gone: false, character: Some(Box::new(character)), translucency: None }]);
        let at = Placement { rotation: crate::door::identity().m, position: [0.0; 3] };
        a.world.clickables.push(Clickable::plain("wiz", "KQMonster", [-100.0; 3], [100.0; 3], at, 33));
        a.world.characters_in_range.insert("wiz".into());
        assert_eq!(a.test_command("move wiz 0 5000 0 0 0 0 0", "t").as_deref(), Some("0"));
        a.update();
        let c = a.world.clickables.iter().find(|c| c.name == "wiz").unwrap();
        assert_eq!(c.placement.position, [5000.0, 0.0, 0.0]);
    }

    #[test]
    fn a_monsters_animation_end_reaches_its_monster_script() {
        // The Barren Archon keeps its script on the Monster record, not
        // on the animated actor. Its fade EndLoop must release handsOff.
        let script = "if test $2 == EndLoop\n if test $3 == open\n set Test::Ended $3\n handsOff 0\n endif\nendif\n";
        let mut a = Active::new(Vars::default(), vec![], vec![], ["Connor".into()],
            [("spirit.cs".into(), script.as_bytes().to_vec())]);
        let player = crate::named_anim::tests::still_then_open("spirit");
        let character = crate::character::Character::new(false, 0x20, 0.0, false, false, true, 1);
        a.add_anims([AnimObject { player, script: None, gone: false,
            character: Some(Box::new(character)), translucency: None }]);
        a.world.monsters.push(Monster { name: "spirit".into(), position: [0.0; 3],
            script: Some("spirit.cs".into()), goodbye: None, welcome_back: None });
        a.world.characters_in_range.insert("spirit".into());
        a.update(); // its birth-delay Wait must not overwrite the test movement
        a.console_command("sendEvent 0 spirit KQAnimPlayEvent open", "test");
        for _ in 0..25 { a.update(); }
        let log = a.take_log().join("\n");
        assert_eq!(a.scripts.vars.get("Test::Ended"), Some("open"), "{log}");
        assert!(!a.world.connor_hands_off);
    }

    #[test]
    fn the_swing_pick_meets_a_click_box_with_no_solid_box() {
        // ranged-weapons.md rule 32: clickables (0x21) are in the swing
        // pick; the bell a script brings in has a click box but no solid
        // box (the user's report: the swing met nothing). Away from the test's
        // own object at the origin.
        let mut a = with_object("x\n", "x");
        let at = Placement { rotation: crate::door::identity().m, position: [20000.0, 1000.0, 0.0] };
        a.world.clickables.push(Clickable::plain("bell", "KQAnimObject", [-100.0; 3], [100.0; 3], at, 0x8021));
        let hit = a.world.mask_pick([20000.0, 0.0, 0.0], [0.0, 1.0, 0.0], crate::weapons::SWING_PICK, &[], &[]);
        assert_eq!(hit.as_ref().map(|h| (h.name.as_str(), h.collision_type)), Some(("bell", 0x8021)));
        assert_eq!(a.world.melee_pick_target(hit.as_ref().unwrap(), &[]), Some(("bell".into(), at.position)));
        assert_eq!(hit.map(|h| h.point[1].round()), Some(900.0));
        assert_eq!(a.world.mask_pick([20000.0, 0.0, 0.0], [0.0, 1.0, 0.0], crate::weapons::AIM_PICK, &[], &[]), None, "no 0x40 or 0x08");
        assert_eq!(a.pick([20000.0, 0.0, 0.0], [0.0, 1.0, 0.0]).map(|(n, t)| (n, t.round())), Some(("bell".to_string(), 900.0)));
    }

    struct FlatGround;
    impl crate::connor_mover::GroundLookup for FlatGround {
        fn ground(&self, _x: f32, _y: f32) -> Option<(f32, [f32; 3])> {
            Some((100.0, [0.0, 0.0, 1.0]))
        }
    }

    /// M5 5a-3: a goblin walking −Y at 917 for 25 updates from (0, 0,
    /// 100) (it moves 24 × 917 / 15 = 1,467; not long enough for a stuck
    /// escape); where does it end?
    fn walk_into(setup: impl FnOnce(&mut Active, &mut Vec<crate::collide::BoxCollider>)) -> ([f32; 3], String) {
        let mut a = with_object("x\n", "x");
        let (mut c, mut p) = crate::character::tests::walker(917.0, 3068.0);
        p.name = "gob".into();
        c.collision_type = 0x42;
        c.bounds = Some(([-350.0, -800.0, 0.0], [350.0, 800.0, 1300.0]));
        a.add_anims([AnimObject { player: p, script: None, gone: false, character: Some(Box::new(c)), translucency: None }]);
        a.world.characters_in_range.insert("gob".into());
        a.world.characters_solid.insert("gob".into());
        let mut objects = Vec::new();
        setup(&mut a, &mut objects);
        assert_eq!(a.test_command("KQMonster::setState gob Move", "t").as_deref(), Some("0"));
        for _ in 0..25 {
            a.update();
            a.characters_gravity(&FlatGround, &[], &objects);
        }
        let log = a.world.character_log.join("\n");
        (a.world.anims[0].player.base.position, log)
    }

    #[test]
    fn a_character_s_own_move_meets_objects_characters_and_connor() {
        // character-movement.md rule 33 (Q128): obstacles in its own move.
        let (free, _) = walk_into(|_, _| {});
        assert!((free[1] + 1467.0).abs() < 1.0, "nothing in the way: {free:?}");
        // A plain object (type 0x41) across its way at y −2000: it stops
        // with its ball a radius (800) short of the box, less 25.
        let (at, log) = walk_into(|_, o| {
            let mut b = crate::collide::BoxCollider { name: "cart".into(), min: [-3000.0, -100.0, 0.0], max: [3000.0, 100.0, 1000.0], placement: Placement { rotation: crate::door::identity().m, position: [0.0, -2000.0, 100.0] }, kind: Default::default() };
            b.kind.collision_type = 0x41;
            o.push(b);
        });
        assert!(at[1] > -1100.0 && at[1] < -1000.0, "{at:?}");
        assert!(log.contains("own move: across pass hit cart"), "{log}");
        // A trap (0x10): nothing.
        let (at, _) = walk_into(|_, o| {
            let mut b = crate::collide::BoxCollider { name: "trap".into(), min: [-3000.0, -100.0, 0.0], max: [3000.0, 100.0, 1000.0], placement: Placement { rotation: crate::door::identity().m, position: [0.0, -2000.0, 100.0] }, kind: Default::default() };
            b.kind.collision_type = 0x10;
            o.push(b);
        });
        assert!((at[1] + 1467.0).abs() < 1.0, "{at:?}");
        // Connor standing in its way (stand-in cylinder, radius 200): it
        // stops 800 + 200 from his position, less 25.
        let (at, log) = walk_into(|a, _| a.world.connor_at = Some([0.0, -2300.0, 100.0]));
        assert!(at[1] > -1300.0 && at[1] < -1250.0, "{at:?} {log}");
        assert!(log.contains("hit Connor"), "{log}");
        // Another goblin, standing (solid): 800 + 800.
        let (at, log) = walk_into(|a, _| {
            let mut player = crate::named_anim::tests::still_then_open("gob2");
            player.movements[0].name = "stop".into();
            player.base.position = [0.0, -2800.0, 100.0];
            let mut c = crate::character::Character::new(false, 0x20, 0.0, false, false, false, 2);
            c.bounds = Some(([-350.0, -800.0, 0.0], [350.0, 800.0, 1300.0]));
            a.add_anims([AnimObject { player, script: None, gone: false, character: Some(Box::new(c)), translucency: None }]);
            a.world.characters_solid.insert("gob2".into());
        });
        assert!(at[1] > -1200.0 && at[1] < -1150.0, "{at:?} {log}");
        assert!(log.contains("hit gob2"), "{log}");
        // colliderMask 0 (the Wizard, the Knight): through everything.
        let (at, _) = walk_into(|a, _| {
            a.world.connor_at = Some([0.0, -2300.0, 100.0]);
            a.world.anims[0].character.as_mut().unwrap().collision_mask = 0;
        });
        assert!((at[1] + 1467.0).abs() < 1.0, "{at:?}");
    }

    /// M5 5a-4: standing characters with their movement rules, in Wait.
    fn watchers(names: &[(&str, Option<&str>, f32)]) -> Active {
        let mut a = with_object("x\n", "x");
        for (k, (name, team, alarm)) in names.iter().enumerate() {
            let mut player = crate::named_anim::tests::still_then_open(name);
            player.movements[0].name = "stop".into();
            player.base.position = [k as f32 * 1000.0, 0.0, 100.0];
            let mut c = crate::character::Character::new(false, 0x20, 0.0, false, false, false, k as u64);
            c.bounds = Some(([-350.0, -800.0, 0.0], [350.0, 800.0, 1300.0]));
            let kq = kq8_data::kq_text::parse(b"[Gob]\nclassType=KQMonster\nanimFile=g.anm\n");
            let mut s = kq8_data::characters::AiSettings::from_keys(&kq8_data::characters::CharacterKeys::from_section(&kq[0]).unwrap());
            s.team = team.map(str::to_string);
            s.alarm_radius = *alarm;
            c.ai = Some(crate::character_ai::Ai::new(s, player.base.position, 1300.0, false));
            a.add_anims([AnimObject { player, script: None, gone: false, character: Some(Box::new(c)), translucency: None }]);
            a.world.characters_in_range.insert(name.to_ascii_lowercase());
        }
        a.world.connor_at = Some([0.0, -5000.0, 100.0]);
        a
    }

    /// Updates until update `to`, with the movement rules.
    fn watch(a: &mut Active, objects: &[crate::collide::BoxCollider], to: u64) {
        while a.world.updates < to {
            a.update();
            a.world.characters_ai(&FlatGround, &[], objects);
            a.characters_gravity(&FlatGround, &[], objects);
        }
    }

    #[test]
    fn mandragor_tree_team_alarm_reads_its_prior_three_dimensional_distance() {
        let mut a = watchers(&[("scout", Some("mand"), 4000.0), ("tree", Some("mand"), 4000.0)]);
        a.world.connor_at = Some([0.0, -3000.0, 100.0]);
        a.world.anims[1].character.as_deref_mut().unwrap().mandragor_tree = true;
        a.world.anims[0].character.as_deref_mut().unwrap().ai.as_mut().unwrap().mon_tick_count = 14;
        let tree_ai = a.world.anims[1].character.as_deref().unwrap().ai.as_ref().unwrap();
        assert_eq!(tree_ai.connor_distance, 1_000_000.0);
        watch(&mut a, &[], 1);
        let log = a.world.character_log.join("\n");
        assert!(log.contains("tree: alarmed: told by its team member scout")
            && log.contains("target position unchanged"), "{log}");
        let tree_ai = a.world.anims[1].character.as_deref().unwrap().ai.as_ref().unwrap();
        assert_eq!(tree_ai.last_seen, None);
        assert!((tree_ai.connor_distance - (1000.0_f32.powi(2) + 3000.0_f32.powi(2)).sqrt()).abs() < 0.01);

        // The next update measures the full 3D separation, including height.
        a.world.connor_at = Some([0.0, -3000.0, 3100.0]);
        watch(&mut a, &[], 2);
        let tree_ai = a.world.anims[1].character.as_deref().unwrap().ai.as_ref().unwrap();
        assert!((tree_ai.connor_distance - (1000.0_f32.powi(2) + 3000.0_f32.powi(2) + 3000.0_f32.powi(2)).sqrt()).abs() < 0.01);
        assert!(tree_ai.connor_distance > tree_ai.settings.alarm_radius);

        let saved = serde_json::to_value(tree_ai).unwrap();
        let loaded: crate::character_ai::Ai = serde_json::from_value(saved.clone()).unwrap();
        assert_eq!(loaded.connor_distance, tree_ai.connor_distance);
        let records: Vec<SavedPlacedCharacter> = serde_json::from_slice(
            &serde_json::to_vec(&a.world.saved_placed_characters_for_disk_save()).unwrap(),
        ).unwrap();
        let mut resumed = watchers(&[("scout", Some("mand"), 4000.0), ("tree", Some("mand"), 4000.0)]);
        resumed.world.anims[1].character.as_deref_mut().unwrap().mandragor_tree = true;
        resumed.world.restore_placed_characters(&records);
        let resumed_ai = resumed.world.anims[1].character.as_deref().unwrap().ai.as_ref().unwrap();
        assert_eq!(resumed_ai.connor_distance, tree_ai.connor_distance);
        let mut old = saved;
        old.as_object_mut().unwrap().remove("connor_distance");
        let loaded_old: crate::character_ai::Ai = serde_json::from_value(old).unwrap();
        assert_eq!(loaded_old.connor_distance, 1_000_000.0);
    }

    #[test]
    fn characters_see_connor_and_join_the_active_list() {
        // Rule 20: the sight test every 15th update, from the box top; in
        // Wait, seen → active (at most MaxMonsters).
        let mut a = watchers(&[("g1", None, 0.0), ("g2", None, 0.0), ("g3", Some("windguys"), 0.0)]);
        a.world.max_monsters = 2;
        watch(&mut a, &[], 14);
        assert!(!a.world.character_log.join("\n").contains("sight"), "the first test is at update 15");
        assert!(a.world.active_list.is_empty());
        watch(&mut a, &[], 16);
        let log = a.world.character_log.join("\n");
        assert!(log.contains("update 15: g1: sight (rule 20): can see Connor (a clear line; eye 1300"), "{log}");
        assert!(log.contains("g1: status:") && log.contains("Connor 5000 away"), "{log}");
        // g1 and g2 fill the two places; g3 (a team) takes g1's.
        assert_eq!(a.world.active_list, ["g2", "g3"], "{}", a.world.character_log.join("\n"));
        let log = a.world.character_log.join("\n");
        assert!(log.contains("g1: leaves the active list (rule 21): pushed off the active list by g3 (team windguys)"), "{log}");
        // Alarm radius 0: Connor is always farther than twice it: home.
        assert!(log.contains("put back on its home point (0, 0, 100) at once"), "{log}");
    }

    #[test]
    fn team_alarm_obtains_a_slot_before_alerting_an_inactive_member() {
        // Rule 24 and Mandragor Q209: a teammate may replace a solo
        // monster, but it cannot overflow a full team-only list.
        let mut replace = watchers(&[("scout", Some("mand"), 4000.0),
            ("solo", None, 4000.0), ("root", Some("mand"), 4000.0)]);
        replace.world.max_monsters = 2;
        replace.world.join_active_pub(0, 0.0);
        replace.world.join_active_pub(1, 0.0);
        replace.world.alarm_pub(0, "sees Connor", 0.0);
        assert_eq!(replace.world.active_list, ["scout", "root"]);
        assert!(replace.world.anims[2].character.as_deref().unwrap().ai.as_ref().unwrap().alarmed);

        let mut full = watchers(&[("scout", Some("mand"), 4000.0),
            ("blocker", Some("mand"), 4000.0), ("root", Some("mand"), 4000.0)]);
        full.world.max_monsters = 2;
        full.world.join_active_pub(0, 0.0);
        full.world.join_active_pub(1, 0.0);
        full.world.alarm_pub(0, "sees Connor", 0.0);
        assert_eq!(full.world.active_list, ["scout", "blocker"]);
        let root = full.world.anims[2].character.as_deref().unwrap().ai.as_ref().unwrap();
        assert!(!root.active && !root.alarmed);
        assert!(full.world.character_log.iter().any(|line| line.contains("root: team alarm from scout: no active-list slot")));
    }

    #[test]
    fn a_plain_object_blocks_the_sight_line_a_character_does_not() {
        let mut a = watchers(&[("g1", None, 0.0)]);
        // A wall of a box between them (type 0x41).
        let mut wall = crate::collide::BoxCollider { name: "cart".into(), min: [-3000.0, -100.0, 0.0], max: [3000.0, 100.0, 3000.0], placement: Placement { rotation: crate::door::identity().m, position: [0.0, -2500.0, 100.0] }, kind: Default::default() };
        wall.kind.collision_type = 0x41;
        watch(&mut a, std::slice::from_ref(&wall), 20);
        let log = a.world.character_log.join("\n");
        assert!(log.contains("g1: sight (rule 20): can't see Connor (blocked by object cart"), "{log}");
        assert!(a.world.active_list.is_empty());
        // A character's type (0x42) is not in the line's mask: no block.
        wall.kind.collision_type = 0x42;
        watch(&mut a, std::slice::from_ref(&wall), 31);
        assert_eq!(a.world.active_list, ["g1"], "{}", a.world.character_log.join("\n"));
        // Going off takes it off the list; Connor near (alarm 3,000:
        // within 6,000): it stays where it is.
        a.world.anims[0].character.as_mut().unwrap().ai.as_mut().unwrap().settings.alarm_radius = 3000.0;
        a.world.anims[0].player.base.position = [0.0, -1000.0, 100.0];
        a.world.characters_in_range.clear();
        watch(&mut a, &[], 32);
        assert!(a.world.active_list.is_empty());
        assert_eq!(a.world.anims[0].player.base.position, [0.0, -1000.0, 100.0]);
        assert!(a.world.character_log.join("\n").contains("went off (neither near nor far); Connor 4000 away (2 × alarm radius 6000)"));
    }

    /// M5 5a-5: a goblin walker (917 / 3,068) at (0, 0, 100) with the
    /// movement field `wander`, seeing Connor.
    fn wanderer(wander: kq8_data::characters::Wander) -> Active {
        let mut a = with_object("x\n", "x");
        let (mut c, mut p) = crate::character::tests::walker(917.0, 3068.0);
        p.name = "gob".into();
        c.bounds = Some(([-350.0, -800.0, 0.0], [350.0, 800.0, 1300.0]));
        let kq = kq8_data::kq_text::parse(b"[Gob]\nclassType=KQMonster\nanimFile=g.anm\n");
        let mut s = kq8_data::characters::AiSettings::from_keys(&kq8_data::characters::CharacterKeys::from_section(&kq[0]).unwrap());
        s.wanders = wander.wanders();
        s.wander = wander;
        s.alarm_radius = 1000.0;
        c.ai = Some(crate::character_ai::Ai::new(s, p.base.position, 1300.0, false));
        a.add_anims([AnimObject { player: p, script: None, gone: false, character: Some(Box::new(c)), translucency: None }]);
        a.world.characters_in_range.insert("gob".into());
        a.world.connor_at = Some([20_000.0, 0.0, 100.0]);
        a
    }

    #[test]
    fn lucreto_waits_through_recovery_and_needs_a_live_named_partner() {
        let mut active = wanderer(kq8_data::characters::Wander::None);
        let world = &mut active.world;
        let source = &mut world.anims[0];
        source.player.name = "LucEnd".into();
        let c = source.character.as_mut().unwrap();
        c.state = crate::character::State::Move;
        c.lucreto_change_dist = Some(2000.);
        c.resume_move_at = 2.;
        assert!(world.lucreto_form_update(0, 1.999));
        assert_eq!(world.anims[0].character.as_ref().unwrap().state, crate::character::State::Wait);
        assert!(!world.lucreto_form_update(0, 2.));
        assert!(!world.hidden_now("LucEnd", false));
        assert!(world.character_log.iter().any(|l| l.contains("missing partner LucEndFar")));
        let mut partner = world.anims[0].clone();
        partner.player.name = "LucEndFar".into();
        world.anims.push(partner);
        assert!(world.lucreto_form_update(0, 2.));
        assert!(world.hidden_now("LucEnd", false));
        assert!(!world.hidden_now("LucEndFar", true));
    }

    #[test]
    fn an_active_wanderer_follows_its_points() {
        // Rules 9–11: active → Move; the first point (its own position) is
        // reached at once, it turns to the second and walks there, then
        // back to the first.
        use kq8_data::characters::Wander;
        let mut a = wanderer(Wander::Loop(vec![[0.0, 0.0, -1.0], [0.0, -5000.0, -1.0]]));
        watch(&mut a, &[], 14);
        assert_eq!(a.world.anims[0].character.as_ref().unwrap().state, crate::character::State::Wait, "not active before the first sight test");
        watch(&mut a, &[], 18);
        let log = a.world.character_log.join("\n");
        assert!(log.contains("wander points (rule 10): loop: (0, 0) (0, -5000)"), "{log}");
        assert!(log.contains("state Move (from Wait; wandering"), "{log}");
        assert!(log.contains("point 1 reached (0 < 250); heads for point 2 (0, -5000), 5000 away"), "{log}");
        // 5,000 − 250 at 917 a second: about 5.2 s.
        watch(&mut a, &[], 18 + 15 * 6);
        let log = a.world.character_log.join("\n");
        assert!(log.contains("point 2 reached") && log.contains("heads for point 1 (0, 0)"), "{log}");
        assert!(!log.contains("is stuck"), "{log}");
        // It turns round (3.5 rad/s) and walks back.
        watch(&mut a, &[], 18 + 15 * 8);
        let y = a.world.anims[0].player.base.position[1];
        assert!(y > -4600.0, "on its way back: {y}");
    }

    #[test]
    fn an_active_character_fidgets_then_walks_on() {
        // Rules 15–18: the first fidget as soon as it is active, then Wait's
        // Stop and walking; the next due 2–12 s after the fidget ended; a
        // walking wanderer stops for it.
        use kq8_data::characters::Wander;
        let mut a = wanderer(Wander::Loop(vec![[0.0, 0.0, -1.0], [0.0, -50_000.0, -1.0]]));
        a.world.anims[0].player.movements.push(crate::named_anim::tests::movement("idle:react", 0.0, 1.0, false, false, vec![]));
        watch(&mut a, &[], 17);
        let log = a.world.character_log.join("\n");
        assert!(log.contains("idle time: fidget 'react' (1 of 1, at random) starts at once"), "{log}");
        assert!(!log.contains("state Move"), "no walking during the fidget: {log}");
        // The fidget lasts 1 s; then Stop, and walking on.
        watch(&mut a, &[], 40);
        let log = a.world.character_log.join("\n");
        let due_line = log.lines().find(|l| l.contains("fidget 'react' ended")).expect("ended");
        assert!(log.contains("'idle:react' ended in Wait: asks for Stop again"), "{log}");
        assert!(log.contains("state Move (from Wait; wandering"), "{log}");
        let secs: f64 = due_line.split("due in ").nth(1).unwrap().split(' ').next().unwrap().parse().unwrap();
        assert!((2.0..=12.0).contains(&secs), "{due_line}");
        // When it is due again it stops walking and fidgets.
        watch(&mut a, &[], 40 + ((secs + 1.0) * 15.0) as u64);
        let log = a.world.character_log.join("\n");
        assert!(log.contains("idle time: stops walking for a fidget"), "{log}");
        assert_eq!(log.matches("idle time: fidget 'react'").count(), 2, "{log}");
    }

    #[test]
    fn an_alarmed_character_chases_stops_at_reach_gives_up_and_goes_home() {
        // Rules 23–28 (the fight itself is the next study).
        use kq8_data::characters::Wander;
        let mut a = wanderer(Wander::None);
        {
            let ai = a.world.anims[0].character.as_mut().unwrap().ai.as_mut().unwrap();
            (ai.settings.alarm_radius, ai.settings.attack_dist, ai.settings.home_radius, ai.settings.chase_radius) = (4000.0, 1500.0, 3000.0, 6000.0);
        }
        a.world.connor_at = Some([0.0, -3500.0, 100.0]);
        watch(&mut a, &[], 16);
        let log = a.world.character_log.join("\n");
        assert!(log.contains("alarmed: sees Connor 3500 away, within its alarm radius 4000 (rule 23); reacts in"), "{log}");
        // Within 1 s it reacts: after him (walking or running).
        watch(&mut a, &[], 32);
        let log = a.world.character_log.join("\n");
        assert!(log.contains("state Move (from Wait; after Connor"), "{log}");
        // It stops within its attack distance, facing him.
        watch(&mut a, &[], 90);
        let log = a.world.character_log.join("\n");
        assert!(log.contains("within its attack distance 1500, and he has no forward / back key: stops, facing him") && log.contains("its attack is not due yet"), "{log}");
        let y = a.world.anims[0].player.base.position[1];
        assert!(y < -1900.0 && y > -2100.0, "1,500 short of him, give or take one update: {y}");
        // Connor runs far off (beyond twice the alarm radius): after the
        // chase timer it gives up and goes home, where it waits.
        a.world.connor_at = Some([0.0, -20_000.0, 100.0]);
        watch(&mut a, &[], 120);
        let log = a.world.character_log.join("\n");
        assert!(log.contains("gives up: Connor") && log.contains("beyond twice its alarm radius (rule 27); on its way home"), "{log}");
        watch(&mut a, &[], 300);
        let log = a.world.character_log.join("\n");
        assert!(log.contains("home reached (0, 0)"), "{log}");
        assert_eq!(a.world.anims[0].character.as_ref().unwrap().state, crate::character::State::Wait);
    }

    #[test]
    fn a_zombie_rises_chases_and_sinks_back() {
        // character-movement.md rules 28, 30 (M5 5a-8).
        let mut a = with_object("x\n", "x");
        let (_, mut p) = crate::character::tests::walker(511.0, 511.0);
        p.name = "zom".into();
        p.movements.push(crate::named_anim::tests::movement("birth", 0.0, 1.0, false, false, vec![]));
        p.movements.push(crate::named_anim::tests::movement("hide", 0.0, 1.0, false, false, vec![]));
        let mut c = crate::character::Character::new(false, 0x10, 1.0, true, false, true, 3);
        c.in_range = true;
        c.unborn = true;
        c.bounds = Some(([-350.0, -350.0, 0.0], [350.0, 350.0, 1750.0]));
        c.mover = Some(Box::new(crate::connor_mover::Mover::character(p.base.position, true, [-350.0, -350.0, 0.0], [350.0, 350.0, 1750.0], (0x42, 0x281F), (325.0, 325.0), -1)));
        let kq = kq8_data::kq_text::parse(b"[Zombie]\nclassType=KQMonster\nanimFile=zombie.anm\nwanders=0\n");
        let mut s = kq8_data::characters::AiSettings::from_keys(&kq8_data::characters::CharacterKeys::from_section(&kq[0]).unwrap());
        (s.alarm_radius, s.attack_dist, s.home_radius, s.chase_radius) = (4000.0, 1100.0, 8000.0, 12000.0);
        let mut ai = crate::character_ai::Ai::new(s, p.base.position, 1750.0, true);
        ai.has_birth = true;
        c.ai = Some(ai);
        a.add_anims([AnimObject { player: p, script: None, gone: false, character: Some(Box::new(c)), translucency: None }]);
        a.world.characters_in_range.insert("zom".into());
        a.world.connor_at = Some([0.0, -3000.0, 100.0]);
        watch(&mut a, &[], 16);
        let log = a.world.character_log.join("\n");
        assert!(log.contains("alarmed: seen from underground within its alarm radius (rule 30)") && log.contains("rises in 1 s"), "{log}");
        assert!(a.world.anims[0].character.as_ref().unwrap().unborn, "still underground");
        watch(&mut a, &[], 32);
        let log = a.world.character_log.join("\n");
        assert!(log.contains("rises (rule 30): Connor 3000 away") && log.contains("'birth' starts at once"), "{log}");
        let c = a.world.anims[0].character.as_ref().unwrap();
        assert!(!c.unborn && c.state != crate::character::State::Birth);
        // After 'birth' it comes after him.
        watch(&mut a, &[], 60);
        assert!(a.world.character_log.join("\n").contains("state Move (from Wait; after Connor"));
        // Connor far away: it gives up, sinks back ('hide'), underground again.
        a.world.connor_at = Some([0.0, -50_000.0, 100.0]);
        watch(&mut a, &[], 140);
        let log = a.world.character_log.join("\n");
        assert!(log.contains("its list has hide: Birth, 'hide'") && log.contains("'hide' ended in Birth: underground again"), "{log}");
        assert!(a.world.anims[0].character.as_ref().unwrap().unborn);
        // When `hide` ended it left the list and is back on its home point.
        assert!(log.contains("underground (rule 30): its 'hide' ended; off the active list") && log.contains("on its home point (0, 0, 100)"), "{log}");
        assert!(a.world.active_list.is_empty());
        assert_eq!(a.world.anims[0].player.base.position, [0.0, 0.0, 100.0]);
        // Connor comes back within its alarm radius: it rises again by the
        // rising test (rule 30), from home.
        a.world.connor_at = Some([0.0, -3000.0, 100.0]);
        watch(&mut a, &[], 200);
        let log = a.world.character_log.join("\n");
        assert_eq!(log.matches("alarmed: seen from underground").count(), 2, "{log}");
        assert_eq!(log.matches("rises (rule 30)").count(), 2, "{log}");
        assert!(!a.world.anims[0].character.as_ref().unwrap().unborn);

        // A script can also send a risen zombie back to Unborn. It must
        // cease blocking Connor in the same update, before a later AI step.
        a.world.characters_solid.insert("zom".into());
        a.world.update_character_colliders();
        assert_eq!(a.world.character_colliders.len(), 1);
        let actor = &mut a.world.anims[0];
        let line = actor.character.as_deref_mut().unwrap().set_state(
            &mut actor.player, "Unborn", &[], a.world.updates as f64 / 15.0,
        );
        assert!(line.contains("underground"), "{line}");
        a.world.update_character_colliders();
        assert!(a.world.character_colliders.is_empty());

        // PreBirth is the loader's visible Birth exception.
        let actor = &mut a.world.anims[0];
        actor.player.movements.push(crate::named_anim::tests::movement(
            "PreBirth", 0.0, 1.0, true, false, vec![],
        ));
        let line = actor.character.as_deref_mut().unwrap().set_state(
            &mut actor.player, "Unborn", &[], a.world.updates as f64 / 15.0,
        );
        assert!(line.contains("PreBirth stays visible"), "{line}");
        assert!(actor.player.movement_name().eq_ignore_ascii_case("PreBirth"));
        a.world.update_character_colliders();
        assert_eq!(a.world.character_colliders.len(), 1);
        a.world.anims[0].character.as_deref_mut().unwrap().ai.as_mut().unwrap().rise_at = Some(0.0);
        watch(&mut a, &[], 201);
        assert_ne!(a.world.anims[0].character.as_deref().unwrap().state, crate::character::State::Birth);
        assert!(a.world.character_log.join("\n").contains("rises (rule 30): Connor 3000 away"));
    }

    #[test]
    fn within_reach_it_follows_a_connor_who_holds_a_move_key() {
        // Rule 25 (Q133 b, the user's check): it stops only while he has no
        // forward / back key.
        use kq8_data::characters::Wander;
        let mut a = wanderer(Wander::None);
        {
            let ai = a.world.anims[0].character.as_mut().unwrap().ai.as_mut().unwrap();
            (ai.settings.alarm_radius, ai.settings.attack_dist, ai.settings.home_radius, ai.settings.chase_radius) = (4000.0, 1500.0, 3000.0, 6000.0);
        }
        a.world.connor_at = Some([0.0, -3500.0, 100.0]);
        a.world.connor_move_key = true;
        // (He doesn't really move here: held long enough, it would walk
        // into him, be stuck and run off, rule 7.)
        watch(&mut a, &[], 70);
        let log = a.world.character_log.join("
");
        assert!(log.contains("within reach but moving (forward / back key): it follows him at reach"), "{log}");
        assert!(!log.contains("stops, facing him"), "{log}");
        // He lets go of the key: it stops.
        a.world.connor_move_key = false;
        watch(&mut a, &[], 73);
        let log = a.world.character_log.join("\n");
        assert!(log.contains("he has no forward / back key: stops, facing him"), "{log}");
    }

    /// goblin22 for the fight (M5 5c): the wanderer with `attack` (1 s,
    /// cut short until 0.1875, `Do` at 0.5), alarm 4,000, reach 1,500,
    /// stats 15 / 2 / 2 / 0 / 3, attack delay 1 s.
    fn fighter() -> Active {
        use crate::door::Cue;
        let mut a = wanderer(kq8_data::characters::Wander::None);
        let cue = |phase: f32, action: &str| Cue { phase, action: action.into() };
        let o = &mut a.world.anims[0];
        o.player.movements.push(crate::named_anim::tests::movement("attack", 0.0, 1.0, false, false, vec![cue(0.0, "interruptable 1"), cue(0.1875, "interruptable 0"), cue(0.5, "do")]));
        let c = o.character.as_mut().unwrap();
        c.fight = Some(crate::fight::Fight::new(crate::fight::tests::settings([15, 2, 2, 0, 3], 1.0)));
        let ai = c.ai.as_mut().unwrap();
        (ai.settings.alarm_radius, ai.settings.attack_dist, ai.settings.home_radius, ai.settings.chase_radius) = (4000.0, 1500.0, 3000.0, 6000.0);
        a
    }

    fn mandragor_root_fixture(delay: f64) -> Active {
        let mut a = fighter();
        let mut tree = a.world.anims[0].clone();
        tree.player.name = "mand3t".into();
        let tree_character = tree.character.as_deref_mut().unwrap();
        tree_character.mandragor_tree = true;
        tree_character.ai = None;
        tree_character.fight.as_mut().unwrap().settings.dead_dts = Some("mt_dead.kqs".into());
        a.world.anims.push(tree);
        let root = &mut a.world.anims[0];
        root.player.name = "mand3r".into();
        root.player.movements.push(crate::named_anim::tests::movement("die", 0.0, 1.0, false, false, vec![]));
        root.player.movements.push(crate::named_anim::tests::movement("birth", 0.0, 1.0, false, false, vec![]));
        let c = root.character.as_deref_mut().unwrap();
        c.mandragor_root = Some(crate::character::MandragorRoot {
            tree: "mand3t".into(), linked: true, offset: [600.0, -1000.0, 0.0],
            rebirth_delay: delay, baseline_health: 15,
            too_close: 700.0, repel_dist: 800.0,
            phase: crate::character::MandragorRootPhase::Alive, last_tree_pose: None,
        });
        c.state = crate::character::State::Wait;
        a
    }

    fn dragon_head_fixture() -> Active {
        let mut a = fighter();
        let types = b"[InventoryItemTypeList]\nnumItems=1\nitem0=\tKQInventoryItemType\tINVITEM_FlameSword\t1\t0\t0\t0\t0\t0\t0\tShortWeapon\tIDBMP_X\t1 0 0 1\tNoModeChange\t0\t1\tnone\tnone\tnone\tx.kqs\tnone\t1\t256\n";
        a.world.items.types = kq8_data::items::ItemTypes::parse(types).0;
        let actor = &mut a.world.anims[0];
        actor.player.name = "draglhed".into();
        actor.player.movements.push(crate::named_anim::tests::movement("attack2", 0.0, 1.0, false, false, vec![]));
        for (name, repeat) in [("lopt", true), ("rebirth", false), ("synge", false)] {
            actor.player.movements.push(crate::named_anim::tests::movement(name, 0.0, 1.0, repeat, false, vec![]));
        }
        let c = actor.character.as_deref_mut().unwrap();
        let ai = c.ai.as_mut().unwrap();
        (ai.settings.alarm_radius, ai.settings.attack_dist, ai.settings.chase_radius) = (6000.0, 6000.0, 0.0);
        c.state = crate::character::State::Wait;
        c.set_collision(0x4042, 0);
        c.fight.as_mut().unwrap().stats.0[0] = 600;
        c.dragon_head = Some(crate::character::DragonHead {
            dead_pause: 3.0, bite_rad: 3000.0, fire_file: Some("draglfir.kq".into()),
            full_health: 600, original_collision: (0x4042, 0),
            phase: crate::character::DragonHeadPhase::Alive,
        });
        a
    }

    fn dragon_encounter_fixture() -> Active {
        let mut a = dragon_head_fixture();
        let mut right = a.world.anims[0].clone();
        right.player.name = "dragrhed".into();
        right.character.as_deref_mut().unwrap().dragon_head.as_mut().unwrap().fire_file = Some("dragrfir.kq".into());
        a.world.anims.push(right);
        let mut body = a.world.anims[0].clone();
        body.player.name = "dragbody".into();
        body.player.movements.push(crate::named_anim::tests::movement("die", 0.0, 1.0, false, false, vec![]));
        let c = body.character.as_deref_mut().unwrap();
        c.dragon_head = None;
        c.dragon_body = true;
        c.fight = Some(crate::fight::Fight::new(crate::fight::tests::settings([300, 25, 25, 100, 50_000], 1.0)));
        if let Some(ai) = c.ai.as_mut() {
            (ai.settings.alarm_radius, ai.settings.attack_dist, ai.settings.chase_radius) = (4000.0, 2000.0, 0.0);
        }
        c.state = crate::character::State::Wait;
        a.world.anims.push(body);
        for name in ["draglhed", "dragrhed", "dragbody", "dragwall"] {
            a.world.known.insert(name.into());
        }
        a.world.dormant.insert("dragdbox.kq".into(), ("dragdbox".into(), Some("dragwall.cs".into())));
        a
    }

    #[test]
    fn dragon_heads_survive_departure_and_repeat_disk_saves_until_the_encounter_ends() {
        use crate::character::DragonHeadPhase;

        let mut a = dragon_encounter_fixture();
        a.world.simulation_time = 40.0;
        a.world.character_dies(0, crate::fight::HitKind::Normal, false);
        a.world.items.add_named("Sword", "FlameSword", 1, -1, crate::item::Place::Carried("Connor".into())).unwrap();
        a.world.weapon_mode = crate::weapons::WeaponMode::Hand;
        a.world.character_dies(1, crate::fight::HitKind::Fire, false);
        a.world.simulation_time = 41.0;

        // Rebuild on each cycle. A removed head never gets a chance to
        // restore its timer or count toward the two-head victory condition.
        for disk in [false, true, true, false] {
            let (gone, actors) = if disk {
                (a.world.gone_names_for_disk_save(), a.world.saved_placed_characters_for_disk_save())
            } else {
                (a.world.gone_names(), a.world.saved_placed_characters())
            };
            assert!(!gone.iter().any(|n| n == "draglhed" || n == "dragrhed"), "{gone:?}");
            assert_eq!(actors.len(), 3);
            let json = serde_json::to_vec(&(actors, a.world.saved_events())).unwrap();
            let (actors, events): (Vec<SavedPlacedCharacter>, crate::events::SavedEvents) =
                serde_json::from_slice(&json).unwrap();
            a = dragon_encounter_fixture();
            if disk {
                a.world.restore_events(events);
                a.world.restore_placed_characters(&actors);
            } else {
                a.world.restore_returning_actors(&actors, &[], Some(events));
            }
            for (i, phase) in [DragonHeadPhase::Waiting(43.0), DragonHeadPhase::Permanent].into_iter().enumerate() {
                let c = a.world.anims[i].character.as_deref().unwrap();
                assert_eq!(c.dragon_head.as_ref().unwrap().phase, phase);
                assert_eq!(c.collision_type, 0);
                assert_eq!(c.fight.as_ref().unwrap().dying, Some(None));
            }
        }
        a.world.dragon_heads_due(42.99);
        assert_eq!(a.world.anims[0].player.movement_name(), "lopt");
        a.world.dragon_heads_due(43.0);
        assert_eq!(a.world.anims[0].player.movement_name(), "rebirth");
        assert_eq!(a.world.anims[1].player.movement_name(), "synge");
        a.world.death_ended(0, 44.0);
        a.world.items.add_named("Sword", "FlameSword", 1, -1, crate::item::Place::Carried("Connor".into())).unwrap();
        a.world.weapon_mode = crate::weapons::WeaponMode::Hand;
        a.world.character_dies(0, crate::fight::HitKind::Fire, false);
        assert!(["draglhed", "dragrhed", "dragwall"].iter().all(|n| a.world.is_deleted(n)));
        assert_eq!(a.world.came_in_files(), ["dragdbox.kq"]);
        let survivors = a.world.saved_placed_characters();
        assert_eq!(survivors.len(), 1);
        assert_eq!(survivors[0].name, "dragbody");
        assert!(!a.world.gone_names().iter().any(|n| n == "dragbody"));
    }

    #[test]
    fn dragon_second_permanent_head_starts_body_death_and_replaces_wall() {
        use crate::character::DragonHeadPhase as Phase;
        let mut a = dragon_encounter_fixture();
        a.world.items.add_named("Sword", "FlameSword", 1, -1, crate::item::Place::Carried("Connor".into())).unwrap();
        a.world.weapon_mode = crate::weapons::WeaponMode::Hand;
        a.world.character_dies(0, crate::fight::HitKind::Normal, false);
        assert_eq!(a.world.anims[0].character.as_deref().unwrap().dragon_head.as_ref().unwrap().phase, Phase::Permanent);
        assert!(!a.world.is_deleted("dragwall") && a.world.character_index("dragbody").is_some());
        // A disk save after the first permanent defeat must still count
        // that head when the second is defeated in a fresh process.
        let saved: Vec<SavedPlacedCharacter> = serde_json::from_slice(&serde_json::to_vec(&a.world.saved_placed_characters_for_disk_save()).unwrap()).unwrap();
        let mut loaded = dragon_encounter_fixture();
        loaded.world.restore_placed_characters(&saved);
        loaded.world.items.add_named("Sword", "FlameSword", 1, -1, crate::item::Place::Carried("Connor".into())).unwrap();
        loaded.world.weapon_mode = crate::weapons::WeaponMode::Hand;
        loaded.world.character_dies(1, crate::fight::HitKind::Fire, false);
        let body = &loaded.world.anims[2];
        assert!(body.character.as_deref().unwrap().dragon_body);
        assert_eq!(body.character.as_deref().unwrap().state, crate::character::State::Die);
        assert!(body.player.movement_name().eq_ignore_ascii_case("die"));
        assert_eq!(body.character.as_deref().unwrap().collision_type, 0);
        assert!(loaded.world.came_in.iter().any(|(file, name)| file == "dragdbox.kq" && name == "dragdbox"));
        assert!(["draglhed", "dragrhed", "dragwall"].iter().all(|n| loaded.world.is_deleted(n)));
        assert!(loaded.world.anims[0].gone && loaded.world.anims[1].gone && !loaded.world.anims[2].gone);
        let body = loaded.world.anims[2].character.as_deref().unwrap();
        assert!(body.fight.as_ref().unwrap().dying.as_ref().and_then(|m| m.as_deref())
            .is_some_and(|m| m.eq_ignore_ascii_case("die")));
        assert!(!body.ai.as_ref().unwrap().active);
        loaded.world.hit_character(2, "Connor", 5000, crate::fight::HitKind::Fire);
        assert_eq!(loaded.world.anims[2].character.as_deref().unwrap().fight.as_ref().unwrap().stats.0[0], 0);
        assert!(loaded.world.anims[2].player.movement_name().eq_ignore_ascii_case("die"), "late hit interrupted body death");
        loaded.world.dragon_body_death_ended(2);
        assert!(!loaded.world.anims[2].gone && !loaded.world.is_deleted("dragdbox"));
    }

    #[test]
    fn dragon_body_death_completion_assigns_script_and_calls_init() {
        let mut a = dragon_encounter_fixture();
        a.world.sources.insert("dragwall.cs".into(),
            b"if test $2 == Init\n if test $1 == dragbody\n  set Dragon::BodyInit $1\n endif\nendif\n".to_vec());
        a.world.items.add_named("Sword", "FlameSword", 1, -1, crate::item::Place::Carried("Connor".into())).unwrap();
        a.world.weapon_mode = crate::weapons::WeaponMode::Hand;
        a.world.character_dies(0, crate::fight::HitKind::Normal, false);
        a.world.character_dies(1, crate::fight::HitKind::Normal, false);
        assert_eq!(a.world.anims[2].script, None, "body script must wait for its death movement");
        assert_eq!(a.scripts.vars.get("Dragon::BodyInit"), None);
        a.world.characters_in_range.insert("dragbody".into());
        for _ in 0..20 { a.update(); }
        assert_eq!(a.world.anims[2].script.as_deref(), Some("dragwall.cs"));
        assert_eq!(a.scripts.vars.get("Dragon::BodyInit"), Some("dragbody"));
        assert!(!a.world.anims[2].gone && !a.world.is_deleted("dragdbox"));
    }

    #[test]
    fn dragon_temporary_defeat_does_not_finish_the_body() {
        let mut a = dragon_encounter_fixture();
        a.world.character_dies(0, crate::fight::HitKind::Normal, false);
        a.world.items.add_named("Sword", "FlameSword", 1, -1, crate::item::Place::Carried("Connor".into())).unwrap();
        a.world.weapon_mode = crate::weapons::WeaponMode::Hand;
        a.world.character_dies(1, crate::fight::HitKind::Fire, false);
        assert_eq!(a.world.anims[2].character.as_deref().unwrap().state, crate::character::State::Wait);
        assert!(!a.world.is_deleted("dragwall"));
        assert!(a.world.came_in.is_empty());
    }

    #[test]
    fn dragon_head_temporary_defeat_rebirth_and_checkpoint() {
        use crate::character::DragonHeadPhase as Phase;
        let mut a = dragon_head_fixture();
        a.world.simulation_time = 2.0;
        // An interrupted Attack owns the NEVER deadline when the head dies.
        a.world.anims[0].character.as_deref_mut().unwrap().fight.as_mut().unwrap().attack_time = crate::fight::NEVER;
        a.world.character_dies(0, crate::fight::HitKind::Normal, false);
        let head = a.world.anims[0].character.as_deref().unwrap();
        assert_eq!(head.dragon_head.as_ref().unwrap().phase, Phase::Waiting(5.0));
        assert_eq!((head.fight.as_ref().unwrap().stats.0[0], head.collision_type), (0, 0));
        assert_eq!(a.world.anims[0].player.movement_name(), "lopt");
        a.world.simulation_time = 3.0;
        let saved: Vec<SavedPlacedCharacter> = serde_json::from_slice(&serde_json::to_vec(&a.world.saved_placed_characters_for_disk_save()).unwrap()).unwrap();
        let mut loaded = dragon_head_fixture();
        loaded.world.restore_placed_characters(&saved);
        let restored = loaded.world.anims[0].character.as_deref().unwrap().dragon_head.as_ref().unwrap();
        assert_eq!(restored.phase, Phase::Waiting(2.0));
        assert_eq!((restored.bite_rad, restored.fire_file.as_deref()), (3000.0, Some("draglfir.kq")));
        loaded.world.dragon_heads_due(1.99);
        assert!(matches!(loaded.world.anims[0].character.as_deref().unwrap().dragon_head.as_ref().unwrap().phase, Phase::Waiting(_)));
        loaded.world.dragon_heads_due(2.0);
        let head = loaded.world.anims[0].character.as_deref().unwrap();
        assert_eq!(head.dragon_head.as_ref().unwrap().phase, Phase::RebirthMovement);
        assert_eq!((head.fight.as_ref().unwrap().stats.0[0], head.collision_type), (600, 0));
        loaded.world.death_ended(0, 3.0);
        let head = loaded.world.anims[0].character.as_deref().unwrap();
        assert_eq!(head.dragon_head.as_ref().unwrap().phase, Phase::Alive);
        assert_eq!((head.state, head.collision_type, head.collision_mask), (crate::character::State::Wait, 0x4042, 0));
        assert!(head.fight.as_ref().unwrap().dying.is_none());
        assert!(head.fight.as_ref().unwrap().due(3.0), "the interrupted attack must become due after rebirth");
        assert!(loaded.world.corpses.is_empty() && !loaded.world.anims[0].gone);
        loaded.world.connor_at = Some([0.0, -1000.0, 100.0]);
        loaded.world.characters_in_range.insert("draglhed".into());
        loaded.world.anims[0].character.as_deref_mut().unwrap().ai.as_mut().unwrap().settings.can_always_see = true;
        watch(&mut loaded, &[], 45);
        assert!(loaded.world.active_list.contains(&"draglhed".to_string())
            && loaded.world.fight_log.iter().any(|line| line.contains("draglhed: attack (rule 7")),
            "the reborn head did not resume ordinary attack AI: {}", loaded.world.fight_log.join("\n"));
    }

    #[test]
    fn dragon_head_flame_sword_defeat_stays_permanent() {
        use crate::character::DragonHeadPhase as Phase;
        let mut a = dragon_head_fixture();
        a.world.items.add_named("Sword", "FlameSword", 1, -1, crate::item::Place::Carried("Connor".into())).unwrap();
        a.world.weapon_mode = crate::weapons::WeaponMode::Hand;
        a.world.character_dies(0, crate::fight::HitKind::Fire, false);
        let head = a.world.anims[0].character.as_deref().unwrap();
        assert_eq!(head.dragon_head.as_ref().unwrap().phase, Phase::Permanent);
        assert_eq!(a.world.anims[0].player.movement_name(), "synge");
        a.world.dragon_heads_due(100.0);
        a.world.death_ended(0, 100.0);
        assert_eq!(a.world.anims[0].character.as_deref().unwrap().dragon_head.as_ref().unwrap().phase, Phase::Permanent);
        assert!(!a.world.anims[0].gone && a.world.corpses.is_empty());

        let mut stowed = dragon_head_fixture();
        stowed.world.items.add_named("Sword", "FlameSword", 1, -1, crate::item::Place::Carried("Connor".into())).unwrap();
        stowed.world.weapon_mode = crate::weapons::WeaponMode::None;
        stowed.world.character_dies(0, crate::fight::HitKind::Fire, false);
        assert!(matches!(stowed.world.anims[0].character.as_deref().unwrap().dragon_head.as_ref().unwrap().phase, Phase::Waiting(_)));
    }

    #[test]
    fn dragon_head_selects_bite_and_fire_and_uses_3d_cue_reach() {
        use crate::fight::HitKind;
        let mut choices = dragon_head_fixture();
        let mut bite = 0;
        let mut fire = 0;
        for _ in 0..128 {
            let actor = &mut choices.world.anims[0];
            actor.player.start("stop");
            actor.player.cut_short = true;
            let c = actor.character.as_deref_mut().unwrap();
            c.start_attack(&mut actor.player, 0.0);
            let current = actor.player.movement_name();
            if current.eq_ignore_ascii_case("attack") { bite += 1; }
            else if current.eq_ignore_ascii_case("attack2") { fire += 1; }
            else { panic!("unexpected Dragon head attack {current}"); }
        }
        assert!(bite > 0 && fire > bite && bite + fire == 128, "bite {bite}, fire {fire}");

        let hit = |movement: &str, target: [f32; 3], live: bool| {
            let mut a = dragon_head_fixture();
            a.set_connor_stats(crate::stats::ConnorStats {
                stats: crate::stats::Stats([1000, 0, 0, 0, 0]), level: 1,
            });
            a.world.connor_at = Some(target);
            let actor = &mut a.world.anims[0];
            actor.player.base.position = [0.0; 3];
            actor.player.start(movement);
            let c = actor.character.as_deref_mut().unwrap();
            c.ai.as_mut().unwrap().alarmed = true;
            if !live { c.dragon_head.as_mut().unwrap().phase = crate::character::DragonHeadPhase::Waiting(5.0); }
            a.world.character_do(0);
            (a.world.connor_last_hit, a.world.fight_log.join("\n"))
        };
        let (kind, log) = hit("attack", [2000.0, 0.0, 0.0], true);
        assert_eq!(kind, Some(HitKind::Normal), "sideways bite should hit without an extra facing gate: {log}");
        assert_eq!(hit("attack", [3001.0, 0.0, 0.0], true).0, None);
        assert_eq!(hit("attack2", [5000.0, 0.0, 0.0], true).0, Some(HitKind::Fire));
        assert_eq!(hit("attack2", [6001.0, 0.0, 0.0], true).0, None);
        assert_eq!(hit("attack2", [1000.0, 0.0, 0.0], false).0, None);
        assert_eq!(hit("attack", [0.0, 0.0, 3001.0], true).0, None);
    }

    #[test]
    fn mandragor_root_proximity_queues_connors_move_and_reactback() {
        let mut a = mandragor_root_fixture(4.0);
        a.world.anims[0].player.base.position = [100.0, 0.0, 0.0];
        a.world.anims[1].player.base.position = [0.0, 0.0, 0.0];
        a.world.connor_at = Some([100.0, -600.0, 42.0]);
        a.world.connor_heading = 1.25;
        a.world.connor_state = Some(crate::character::state_number::WAIT);
        a.world.register_event_receiver(CONNOR);
        a.world.mandragor_root_proximity(0);
        a.handle_due(a.world.now());
        let move_request = a.world.requests.iter().find_map(|r| match r {
            Request::Move { who, flags, position, turn, .. } if who == CONNOR => Some((*flags, *position, *turn)),
            _ => None,
        }).expect("root sends Connor an immediate move event");
        let direction_length = 100.0_f32.hypot(600.0);
        let expected = [100.0 - 800.0 * 100.0 / direction_length,
            800.0 * 600.0 / direction_length, 42.0];
        assert_eq!(move_request.0, 0);
        assert!((move_request.1[0] - expected[0]).abs() < 0.01);
        assert!((move_request.1[1] - expected[1]).abs() < 0.01);
        assert_eq!(move_request.1[2], 42.0);
        assert_eq!(move_request.2, [0.0, 0.0, 1.25]);
        assert!(a.world.requests.iter().any(|r| matches!(r, Request::ConnorSpecial { items, .. } if items == "reactback")));
    }

    #[test]
    fn mandragor_root_proximity_respects_radius_and_special_state() {
        let mut a = mandragor_root_fixture(4.0);
        a.world.anims[0].player.base.position = [100.0, 0.0, 0.0];
        a.world.anims[1].player.base.position = [0.0, 0.0, 0.0];
        a.world.connor_state = Some(crate::character::state_number::WAIT);
        a.world.connor_at = Some([100.0, -700.0, 42.0]);
        a.world.mandragor_root_proximity(0);
        a.handle_due(a.world.now());
        assert!(a.world.requests.is_empty(), "distance exactly equal to tooClose is outside");
        a.world.connor_at = Some([100.0, -600.0, 42.0]);
        a.world.connor_state = Some(crate::character::state_number::SPECIAL);
        a.world.mandragor_root_proximity(0);
        a.handle_due(a.world.now());
        assert!(a.world.requests.is_empty(), "Special Connor cannot be pushed again");
    }

    #[test]
    fn mandragor_root_rebirth_rechecks_connors_proximity() {
        let mut a = mandragor_root_fixture(4.0);
        a.world.anims[0].player.base.position = [100.0, 0.0, 0.0];
        a.world.anims[1].player.base.position = [0.0, 0.0, 0.0];
        a.world.connor_at = Some([100.0, -600.0, 42.0]);
        a.world.connor_state = Some(crate::character::state_number::WAIT);
        a.world.anims[0].character.as_deref_mut().unwrap().mandragor_root.as_mut().unwrap().phase = crate::character::MandragorRootPhase::Waiting(0.0);
        a.world.mandragor_roots_due(0.0);
        a.handle_due(a.world.now());
        assert!(a.world.requests.iter().any(|r| matches!(r, Request::Move { who, .. } if who == CONNOR)));
        assert!(a.world.requests.iter().any(|r| matches!(r, Request::ConnorSpecial { items, .. } if items == "reactback")));
        assert_eq!(a.world.anims[0].character.as_deref().unwrap().mandragor_root.as_ref().unwrap().phase,
            crate::character::MandragorRootPhase::BirthMovement);
    }

    #[test]
    fn mandragor_root_dies_waits_and_rebirths_without_a_corpse() {
        use crate::character::MandragorRootPhase as Phase;
        for delay in [4.0, 5.0] {
            let mut a = mandragor_root_fixture(delay);
            a.world.character_dies(0, crate::fight::HitKind::Fire, false);
            let root = a.world.anims[0].character.as_deref().unwrap();
            assert_eq!((root.state, root.collision_type, root.collision_mask), (crate::character::State::Die, 0, 0));
            assert_eq!(root.mandragor_root.as_ref().unwrap().phase, Phase::DieMovement);
            assert_eq!(a.world.anims[1].character.as_deref().unwrap().mandragor_down_roots, 1);
            assert!(a.world.anims[1].character.as_deref().unwrap().no_turn);
            a.world.death_ended(0, 2.0);
            assert_eq!(a.world.anims[0].character.as_deref().unwrap().mandragor_root.as_ref().unwrap().phase, Phase::Waiting(2.0 + delay));
            a.world.mandragor_roots_due(2.0 + delay - 0.01);
            assert!(matches!(a.world.anims[0].character.as_deref().unwrap().mandragor_root.as_ref().unwrap().phase, Phase::Waiting(_)));
            a.world.mandragor_roots_due(2.0 + delay);
            assert_eq!(a.world.anims[0].character.as_deref().unwrap().mandragor_root.as_ref().unwrap().phase, Phase::BirthMovement);
            assert_eq!(a.world.anims[0].character.as_deref().unwrap().fight.as_ref().unwrap().stats.0[0], 15);
            a.world.death_ended(0, 3.0 + delay);
            let root = a.world.anims[0].character.as_deref().unwrap();
            assert_eq!(root.mandragor_root.as_ref().unwrap().phase, Phase::Alive);
            assert_eq!((root.state, root.collision_type, root.collision_mask), (crate::character::State::Wait, 0x4042, 0x201f));
            assert!(root.fight.as_ref().unwrap().dying.is_none());
            assert_eq!(a.world.anims[1].character.as_deref().unwrap().mandragor_down_roots, 0);
            assert!(!a.world.anims[1].character.as_deref().unwrap().no_turn);
            assert!(a.world.corpses.is_empty() && !a.world.anims[0].gone);
        }
    }

    #[test]
    fn mandragor_tree_death_ends_alive_and_rebirthing_roots() {
        use crate::character::MandragorRootPhase as Phase;
        let mut alive = mandragor_root_fixture(4.0);
        alive.world.character_dies(1, crate::fight::HitKind::Normal, false);
        let c = alive.world.anims[0].character.as_deref().unwrap();
        assert!(!c.mandragor_root.as_ref().unwrap().linked);
        assert_eq!(c.state, crate::character::State::Die);
        assert_eq!(c.fight.as_ref().unwrap().dying, Some(Some("Die".into())));

        let mut down = mandragor_root_fixture(4.0);
        down.world.character_dies(0, crate::fight::HitKind::Normal, false);
        down.world.death_ended(0, 1.0);
        down.world.character_dies(1, crate::fight::HitKind::Normal, false);
        assert!(!down.world.anims[0].character.as_deref().unwrap().mandragor_root.as_ref().unwrap().linked);
        down.world.mandragor_roots_due(5.0);
        assert_eq!(down.world.anims[0].character.as_deref().unwrap().mandragor_root.as_ref().unwrap().phase, Phase::BirthMovement);
        down.world.death_ended(0, 6.0);
        let c = down.world.anims[0].character.as_deref().unwrap();
        assert_eq!(c.state, crate::character::State::Die);
        assert_eq!(c.fight.as_ref().unwrap().dying, Some(Some("Die".into())));
    }

    #[test]
    fn mandragor_root_checkpoint_keeps_the_remaining_rebirth_time() {
        use crate::character::MandragorRootPhase as Phase;
        let mut a = mandragor_root_fixture(4.0);
        a.world.simulation_time = 2.0;
        a.world.character_dies(0, crate::fight::HitKind::Normal, false);
        a.world.death_ended(0, a.world.now());
        a.world.simulation_time = 3.0;
        assert_eq!(a.world.saved_placed_characters().len(), 2, "the tree needs its recovering root on return");
        let saved: Vec<SavedPlacedCharacter> = serde_json::from_slice(&serde_json::to_vec(&a.world.saved_placed_characters_for_disk_save()).unwrap()).unwrap();
        let mut loaded = mandragor_root_fixture(4.0);
        loaded.world.restore_placed_characters(&saved);
        assert_eq!(loaded.world.anims[1].character.as_deref().unwrap().mandragor_down_roots, 1);
        assert!(loaded.world.anims[1].character.as_deref().unwrap().no_turn);
        let root = loaded.world.anims[0].character.as_deref().unwrap();
        assert_eq!((root.state, root.collision_type, root.collision_mask), (crate::character::State::Die, 0, 0));
        assert_eq!(root.fight.as_ref().unwrap().stats.0[0], 0);
        assert_eq!(root.fight.as_ref().unwrap().dying, Some(None));
        assert!(!root.ai.as_ref().unwrap().active);
        assert_eq!(loaded.world.anims[0].character.as_deref().unwrap().mandragor_root.as_ref().unwrap().phase, Phase::Waiting(3.0));
        loaded.world.mandragor_roots_due(2.99);
        assert!(matches!(loaded.world.anims[0].character.as_deref().unwrap().mandragor_root.as_ref().unwrap().phase, Phase::Waiting(_)));
        loaded.world.mandragor_roots_due(3.0);
        let root = loaded.world.anims[0].character.as_deref().unwrap();
        assert_eq!(root.mandragor_root.as_ref().unwrap().phase, Phase::BirthMovement);
        assert_eq!((root.collision_type, root.collision_mask), (0, 0));
        assert_eq!(root.fight.as_ref().unwrap().stats.0[0], 15);
        loaded.world.death_ended(0, 4.0);
        let root = loaded.world.anims[0].character.as_deref().unwrap();
        assert_eq!(root.mandragor_root.as_ref().unwrap().phase, Phase::Alive);
        assert_eq!((root.collision_type, root.collision_mask), (0x4042, 0x201f));
        assert_eq!(loaded.world.anims[1].character.as_deref().unwrap().mandragor_down_roots, 0);
        assert!(!loaded.world.anims[1].character.as_deref().unwrap().no_turn);
    }

    #[test]
    fn authored_alarm_dialogue_queues_once_and_old_ai_slots_still_load() {
        let mut a = fighter();
        a.world.simulation_time = 1.0;
        let line = (kq8_data::msg::Tuple::new(3000, 4, 0, 24, 1), 2);
        let ai = a.world.anims[0].character.as_deref_mut().unwrap().ai.as_mut().unwrap();
        ai.settings.alarm_line = Some(line);
        let saved = serde_json::to_value(&*ai).unwrap();
        let mut old = saved.clone();
        old["settings"].as_object_mut().unwrap().remove("alarm_line");
        let restored: crate::character_ai::Ai = serde_json::from_value(old).unwrap();
        assert_eq!(restored.settings.alarm_line, None);
        assert_eq!(serde_json::from_value::<crate::character_ai::Ai>(saved).unwrap().settings.alarm_line, Some(line));

        let now = a.world.now();
        a.world.alarm_pub(0, "sees Connor", now);
        assert_eq!(a.world.talk.log.iter().filter(|line| line.contains("queued 3000 4 0 24 1…2")).count(), 1, "{:?}", a.world.talk.log);
        a.world.alarm_pub(0, "told again", now);
        assert_eq!(a.world.talk.log.iter().filter(|line| line.contains("queued 3000 4 0 24 1…2")).count(), 1, "the line is spoken only on the first alarm");
    }

    #[test]
    fn keyed_alarm_waits_for_shared_deadline_then_allows_a_later_built_in_cry() {
        let mut a = fighter();
        let ai = a.world.anims[0].character.as_deref_mut().unwrap().ai.as_mut().unwrap();
        ai.settings.alarm_line = Some((kq8_data::msg::Tuple::new(3000, 4, 0, 24, 1), 2));
        ai.settings.monster_type = Some("SkElEtOn2".into());
        a.world.combat_speech_deadline = 2.0;

        a.world.simulation_time = 1.0;
        a.world.alarm_pub(0, "first alarm during a surprise cooldown", 1.0);
        assert!(a.world.talk.log.is_empty());
        assert!(!a.world.anims[0].character.as_deref().unwrap().ai.as_ref().unwrap().keyed_alarm_spoken);

        a.world.simulation_time = 3.0;
        a.world.alarm_pub(0, "later alarm", 3.0);
        assert_eq!(a.world.talk.log.iter().filter(|l| l.contains("queued 3000 4 0 24 1…2")).count(), 1);
        assert!(a.world.anims[0].character.as_deref().unwrap().ai.as_ref().unwrap().keyed_alarm_spoken);
        assert_eq!(a.world.combat_speech_deadline, 2.0, "the keyed line does not move the shared deadline");

        let seed = (0..20_u64).find(|seed| {
            let mut rng = crate::emitter::Rng::new(*seed);
            rng.fraction() >= 0.5
        }).unwrap();
        a.world.fight_rng = crate::emitter::Rng::new(seed);
        a.world.simulation_time = 4.0;
        a.world.alarm_pub(0, "another alarm after keyed line", 4.0);
        assert!(a.world.talk.log.iter().any(|l| l.contains("queued 2000 65 0 89")));
        assert_eq!(a.world.combat_speech_deadline, 7.0);

        let saved = serde_json::to_value(a.world.anims[0].character.as_deref().unwrap().ai.as_ref().unwrap()).unwrap();
        assert!(saved.get("keyed_alarm_spoken").is_none());
        let loaded: crate::character_ai::Ai = serde_json::from_value(saved).unwrap();
        assert!(!loaded.keyed_alarm_spoken, "a newly loaded actor has no in-memory one-time mark");
    }

    #[test]
    fn unseen_surviving_hits_share_a_strict_speech_deadline() {
        let mut a = fighter();
        let line = kq8_data::msg::Tuple::new(2000, 65, 0, 98, 1);
        let first = a.world.anims[0].character.as_deref_mut().unwrap().ai.as_mut().unwrap();
        first.settings.surprise_line = Some((line, 4));
        first.settings.alarm_radius = 0.0;
        first.sees = false;
        let mut second = a.world.anims[0].clone();
        second.player.name = "other_skeleton".into();
        second.character.as_deref_mut().unwrap().ai.as_mut().unwrap().settings.surprise_line =
            Some((line.with_seq(1), 1));
        a.world.anims.push(second);

        a.world.simulation_time = 1.0;
        a.world.hit_character(0, "Connor", 1, crate::fight::HitKind::Normal);
        assert_eq!(a.world.combat_speech_deadline, 21.0);
        assert_eq!(a.world.talk.log.iter().filter(|line| line.contains("queued 2000 65 0 98")).count(), 1);

        // A different actor cannot speak at the exact shared deadline.
        a.world.simulation_time = 21.0;
        a.world.hit_character(1, "Connor", 1, crate::fight::HitKind::Normal);
        assert_eq!(a.world.combat_speech_deadline, 21.0);
        assert!(!a.world.talk.log.iter().any(|line| line.contains("other_skeletonTalk")));

        a.world.simulation_time = 21.1;
        a.world.hit_character(1, "Connor", 1, crate::fight::HitKind::Normal);
        assert!(a.world.combat_speech_deadline > 41.0);
        assert!(a.world.talk.log.iter().any(|line| line.contains("other_skeletonTalk") && line.contains("queued 2000 65 0 98 1…1")));

        // A visible hit and a lethal hit do not spend another window.
        a.world.simulation_time = 50.0;
        a.world.anims[1].character.as_deref_mut().unwrap().ai.as_mut().unwrap().sees = true;
        a.world.hit_character(1, "Connor", 1, crate::fight::HitKind::Normal);
        assert!(a.world.combat_speech_deadline < 42.0);
        a.world.hit_character(0, "Connor", 100, crate::fight::HitKind::Normal);
        assert!(a.world.combat_speech_deadline < 42.0);
    }

    fn ranged_flee_fighter(chase: f32, must: bool, chance: f32, limits: [f32; 2]) -> Active {
        let mut a = fighter();
        a.world.connor_at = Some([0.0, -1000.0, 100.0]);
        let c = a.world.anims[0].character.as_deref_mut().unwrap();
        c.state = crate::character::State::Wait;
        let f = c.fight.as_mut().unwrap();
        f.settings.ranged_weapon = Some("INVITEM_SmCrossbow".into());
        f.settings.attack_more = Some(limits);
        f.settings.likely_to_flee = Some(chance);
        f.attack_time = 100.0;
        f.must_flee = must;
        let ai = c.ai.as_mut().unwrap();
        ai.active = true;
        ai.alarmed = true;
        ai.sees = true;
        ai.checked = true;
        ai.react_at = 0.0;
        ai.chase_until = 100.0;
        ai.settings.can_always_see = true;
        ai.settings.do_mode = 1;
        ai.settings.attack_dist = 5000.0;
        ai.settings.chase_radius = chase;
        a
    }

    #[test]
    fn ranged_character_keeps_distance_with_forced_and_chance_starts() {
        // Fighting rule 37: mustFlee is immediate; ordinary retreat is
        // checked on the monster's own 15-update phase.
        let mut forced = ranged_flee_fighter(20_000.0, true, 0.0, [0.4, 3.0]);
        forced.world.updates = 14;
        forced.world.simulation_time = 0.93;
        forced.world.characters_ai(&FlatGround, &[], &[]);
        let c = forced.world.anims[0].character.as_ref().unwrap();
        assert_eq!(c.state, crate::character::State::Move);
        assert!(c.walk.run && c.ai.as_ref().unwrap().keeping_distance);
        assert_eq!(c.ai.as_ref().unwrap().mon_tick_count, 1);
        assert_eq!(c.walk.steer, Some([0.0, 1000.0]));
        assert!(!c.fight.as_ref().unwrap().must_flee);
        let saved = serde_json::to_value(c.ai.as_ref().unwrap()).unwrap();
        let restored: crate::character_ai::Ai = serde_json::from_value(saved.clone()).unwrap();
        assert!(restored.keeping_distance);
        assert_eq!(restored.mon_tick_count, 1);
        let mut legacy = saved;
        legacy.as_object_mut().unwrap().remove("keeping_distance");
        legacy.as_object_mut().unwrap().remove("mon_tick_count");
        let old_slot: crate::character_ai::Ai = serde_json::from_value(legacy).unwrap();
        assert!(!old_slot.keeping_distance);
        assert_eq!(old_slot.mon_tick_count, 0);
        forced.world.updates = 16;
        forced.world.simulation_time = 1.07;
        forced.world.characters_ai(&FlatGround, &[], &[]);
        assert!(forced.world.anims[0].character.as_ref().unwrap().ai.as_ref().unwrap().keeping_distance);
        forced.world.connor_at = Some([0.0, -16_000.0, 100.0]);
        forced.world.updates = 17;
        forced.world.simulation_time = 1.13;
        forced.world.characters_ai(&FlatGround, &[], &[]);
        let c = forced.world.anims[0].character.as_ref().unwrap();
        assert_eq!(c.state, crate::character::State::Wait);
        assert!(!c.ai.as_ref().unwrap().keeping_distance);

        let mut chance = ranged_flee_fighter(20_000.0, false, 1.0, [0.4, 3.0]);
        chance.world.anims[0].character.as_deref_mut().unwrap().ai.as_mut().unwrap().mon_tick_count = 14;
        chance.world.updates = 4;
        chance.world.simulation_time = 1.0;
        chance.world.characters_ai(&FlatGround, &[], &[]);
        assert!(chance.world.anims[0].character.as_ref().unwrap().ai.as_ref().unwrap().keeping_distance);
        let mut outside = ranged_flee_fighter(20_000.0, false, 1.0, [0.1, 3.0]);
        outside.world.anims[0].character.as_deref_mut().unwrap().ai.as_mut().unwrap().mon_tick_count = 14;
        outside.world.updates = 4;
        outside.world.simulation_time = 1.0;
        outside.world.characters_ai(&FlatGround, &[], &[]);
        assert!(!outside.world.anims[0].character.as_ref().unwrap().ai.as_ref().unwrap().keeping_distance);
        let mut guard = ranged_flee_fighter(0.0, true, 0.0, [0.4, 3.0]);
        guard.world.updates = 4;
        guard.world.simulation_time = 1.0;
        guard.world.characters_ai(&FlatGround, &[], &[]);
        assert!(guard.world.anims[0].character.as_ref().unwrap().ai.as_ref().unwrap().keeping_distance);
        assert!(!guard.world.anims[0].character.as_ref().unwrap().fight.as_ref().unwrap().must_flee);
        guard.world.updates = 5;
        guard.world.simulation_time = 1.0 + 1.0 / 15.0;
        guard.world.characters_ai(&FlatGround, &[], &[]);
        assert!(guard.world.anims[0].character.as_ref().unwrap().ai.as_ref().unwrap().keeping_distance,
            "a forced zero-chase retreat remains active after mustFlee clears");
    }

    #[test]
    fn ranged_retreat_precedes_a_due_shot_on_its_own_update_phase() {
        let mut retreat = ranged_flee_fighter(20_000.0, false, 1.0, [0.4, 3.0]);
        {
            let c = retreat.world.anims[0].character.as_deref_mut().unwrap();
            c.ai.as_mut().unwrap().mon_tick_count = 14;
            c.fight.as_mut().unwrap().attack_time = 0.0;
        }
        retreat.world.updates = 4;
        retreat.world.simulation_time = 1.0;
        retreat.world.characters_ai(&FlatGround, &[], &[]);
        let c = retreat.world.anims[0].character.as_deref().unwrap();
        assert_eq!(c.ai.as_ref().unwrap().mon_tick_count, 15);
        assert!(c.ai.as_ref().unwrap().keeping_distance);
        assert_eq!(c.fight.as_ref().unwrap().attack_time, 0.0, "the due shot did not start");

        let mut shoot = ranged_flee_fighter(20_000.0, false, 1.0, [0.4, 3.0]);
        {
            let c = shoot.world.anims[0].character.as_deref_mut().unwrap();
            c.ai.as_mut().unwrap().mon_tick_count = 13;
            c.fight.as_mut().unwrap().attack_time = 0.0;
        }
        shoot.world.updates = 15;
        shoot.world.simulation_time = 1.0;
        shoot.world.characters_ai(&FlatGround, &[], &[]);
        let c = shoot.world.anims[0].character.as_deref().unwrap();
        assert_eq!(c.ai.as_ref().unwrap().mon_tick_count, 14);
        assert!(!c.ai.as_ref().unwrap().keeping_distance);
        assert!(c.fight.as_ref().unwrap().attack_time > 1.0, "the shot remained due");

        let mut unseen = ranged_flee_fighter(0.0, true, 0.0, [0.4, 3.0]);
        {
            let ai = unseen.world.anims[0].character.as_deref_mut().unwrap().ai.as_mut().unwrap();
            ai.settings.can_always_see = false;
            ai.mon_tick_count = 1;
            ai.sees = false;
        }
        unseen.world.updates = 15;
        unseen.world.simulation_time = 1.0;
        unseen.world.characters_ai(&FlatGround, &[], &[]);
        let ai = unseen.world.anims[0].character.as_deref().unwrap().ai.as_ref().unwrap();
        assert_eq!(ai.mon_tick_count, 2);
        assert!(!ai.sees && ai.keeping_distance, "forced retreat does not need a sight sample");
    }

    #[test]
    fn sight_sample_uses_each_monsters_update_phase() {
        let mut a = ranged_flee_fighter(0.0, false, 0.0, [0.4, 3.0]);
        {
            let ai = a.world.anims[0].character.as_deref_mut().unwrap().ai.as_mut().unwrap();
            ai.settings.can_always_see = false;
            ai.mon_tick_count = 13;
            ai.sees = false;
            ai.checked = false;
        }
        a.world.updates = 15;
        a.world.simulation_time = 1.0;
        a.world.characters_ai(&FlatGround, &[], &[]);
        let ai = a.world.anims[0].character.as_deref().unwrap().ai.as_ref().unwrap();
        assert_eq!(ai.mon_tick_count, 14);
        assert!(!ai.checked, "world update 15 is not this monster's sight phase");
        a.world.updates = 16;
        a.world.simulation_time = 1.0 + 1.0 / 15.0;
        a.world.characters_ai(&FlatGround, &[], &[]);
        let ai = a.world.anims[0].character.as_deref().unwrap().ai.as_ref().unwrap();
        assert_eq!(ai.mon_tick_count, 15);
        assert!(ai.checked && ai.sees);
        a.world.characters_in_range.clear();
        a.world.updates = 17;
        a.world.simulation_time = 1.0 + 2.0 / 15.0;
        a.world.characters_ai(&FlatGround, &[], &[]);
        assert_eq!(a.world.anims[0].character.as_deref().unwrap().ai.as_ref().unwrap().mon_tick_count, 15,
            "an off actor does not advance its update phase");
        let name = a.world.anims[0].player.name.to_ascii_lowercase();
        a.world.characters_in_range.insert(name);
        a.world.updates = 200;
        a.world.simulation_time = 2.0;
        a.world.characters_ai(&FlatGround, &[], &[]);
        assert_eq!(a.world.anims[0].character.as_deref().unwrap().ai.as_ref().unwrap().mon_tick_count, 16,
            "rejoining continues the actor's own phase");
        a.world.anims[0].character.as_deref_mut().unwrap().ai.as_mut().unwrap().mon_tick_count = 149;
        a.world.updates = 201;
        a.world.simulation_time = 2.0 + 1.0 / 15.0;
        a.world.characters_ai(&FlatGround, &[], &[]);
        assert_eq!(a.world.anims[0].character.as_deref().unwrap().ai.as_ref().unwrap().mon_tick_count, 0,
            "the actor's 150th update is also a periodic sight update");
    }

    #[test]
    fn scripted_character_grouped_preparation_dispatch_and_ordinary_monster() {
        let mut a=fighter();
        a.world.anims[0].player.start("attack");
        a.world.anims[0].player.phase=0.4;
        a.world.anims[0].player.cut_short=false;
        let state=a.world.anims[0].character.as_ref().unwrap().state;
        for command in ["KQMonster::preSpecial", "KQMonster::preSpecial gob extra", "KQMonster::preSpecial GOB", "KQMonster::preSpecial absent", "KQMonster::preSpecial 123"] {
            assert_eq!(a.test_command(command,"matrix"),Some("0".into()));
            assert!(!a.world.anims[0].player.cut_short);
        }
        assert_eq!(a.test_command("KQMonster::preSpecial gob","matrix"),Some("0".into()));
        let actor=&a.world.anims[0];
        assert_eq!((actor.player.movement_name(),actor.player.phase),("attack",0.4));
        assert!(actor.player.cut_short && actor.character.as_ref().unwrap().pre_special_stop);
        assert_eq!(actor.character.as_ref().unwrap().state,state);
        assert!(a.world.requests.is_empty());
        a.world.connor_wait_retains_stop=false;
        a.test_command("KQMonster::preSpecial connor","matrix");
        assert!(!a.world.connor_wait_retains_stop,"exact-case object lookup");
        a.test_command("KQMonster::preSpecial Connor","matrix");
        assert!(a.world.connor_wait_retains_stop);
        assert!(matches!(a.world.requests.last(),Some(Request::ConnorPreSpecial { .. })));
    }

    #[test]
    fn stats_events_change_live_monster_fight_stats_and_keep_zero_alive() {
        let mut a = fighter();
        a.world.hit_character(0, "Connor", 3, crate::fight::HitKind::Projectile);
        let before = a.world.anims[0].character.as_ref().unwrap().fight.as_ref().unwrap().stats;
        let event = |a: &mut Active, data: &[&str]| a.stats_change(&Pending { due: 0.0, seq: 0, receiver: None,
            target: "gob".into(), kind: "KQStatsChangeRequestEvent".into(),
            data: data.iter().map(|s| s.to_string()).collect(), from: "test".into() }, "");
        event(&mut a, &["2", "-150", "4", "150", "5"]);
        let f = a.world.anims[0].character.as_ref().unwrap().fight.as_ref().unwrap();
        assert_eq!(f.stats, Stats([before.0[0] + 2, before.0[1] - 150, before.0[2] + 4, 100, before.0[4] + 5]));
        assert!(f.dying.is_none());
        let health = f.stats.0[0];
        event(&mut a, &[&(-health).to_string(), "0", "0", "-30", "0"]);
        let f = a.world.anims[0].character.as_ref().unwrap().fight.as_ref().unwrap();
        assert_eq!((f.stats.0[0], f.stats.0[3]), (0, 70));
        assert!(f.dying.is_none(), "zero health is not below zero");
    }

    #[test]
    fn fatal_monster_stats_event_uses_last_hit_and_waits_for_death_completion() {
        use crate::fight::HitKind;
        for prior in [None, Some(HitKind::Projectile), Some(HitKind::Fire), Some(HitKind::Ice)] {
            let mut a = fighter();
            a.set_connor_stats(ConnorStats { stats: Stats([10, 10, 0, 0, 0]), level: 1 });
            let o = &mut a.world.anims[0];
            for movement in ["die", "projdie", "firedie", "icedie"] {
                o.player.movements.push(crate::named_anim::tests::movement(movement, 0.0, 1.0, false, false, vec![]));
            }
            let f = o.character.as_mut().unwrap().fight.as_mut().unwrap();
            f.last_kind = prior;
            f.settings.dead_dts = Some("g2dead.kqs".into());
            f.stats.0[0] = 2;
            a.world.sources.insert("gob.cs".into(), b"if test $2 == Die\n inc S::Dead\n set S::Kind $3\nendif\n".to_vec());
            a.world.anims[0].script = Some("gob.cs".into());
            let e = Pending { due: 0.0, seq: 0, receiver: None, target: "gob".into(), kind: "KQStatsChangeRequestEvent".into(), data: vec!["-3".into()], from: "test".into() };
            a.stats_change(&e, "");
            let c = a.world.anims[0].character.as_ref().unwrap();
            assert_eq!(c.state, crate::character::State::Die);
            assert_eq!(c.fight.as_ref().unwrap().last_kind, Some(prior.unwrap_or(crate::fight::HitKind::Normal)));
            let expected = match prior { None | Some(HitKind::Normal) => "die", Some(HitKind::Projectile) => "projdie",
                Some(HitKind::Fire) => "firedie", Some(HitKind::Ice) => "icedie" };
            assert!(a.world.anims[0].player.movement_name().eq_ignore_ascii_case(expected));
            assert_eq!(a.world.connor_stats.unwrap().stats.0[4], 0);
            assert_eq!(a.scripts.vars.get("S::Dead"), None, "Die script must wait for the movement");
            a.stats_change(&e, "");
            watch(&mut a, &[], 50);
            assert_eq!(a.scripts.vars.get("S::Dead"), Some("1"));
            assert_eq!(a.scripts.vars.get("S::Kind"), Some(prior.unwrap_or(crate::fight::HitKind::Normal).name()));
            assert_eq!(a.world.connor_stats.unwrap().stats.0[4], 3);
            assert!(a.world.anims[0].gone);
        }
    }

    #[test]
    fn placed_fighters_keep_injury_motion_and_active_order_after_json_reload() {
        let mut a = fighter();
        let mut second = a.world.anims[0].clone();
        second.player.name = "gob2".into();
        a.world.anims.push(second);
        a.world.hit_character(0, "Connor", 4, crate::fight::HitKind::Normal);
        a.world.updates = 150;
        a.world.advance_clock_for_test(10.);
        let first = &mut a.world.anims[0];
        first.player.base.position = [1200., 1300., 100.];
        first.player.phase = 0.4;
        let c = first.character.as_deref_mut().unwrap();
        c.mover.as_deref_mut().unwrap().position = first.player.base.position;
        c.ai.as_mut().unwrap().active = true;
        c.ai.as_mut().unwrap().chase_until = 15.0;
        a.world.anims[1].character.as_deref_mut().unwrap().ai.as_mut().unwrap().active = true;
        a.world.active_list = vec!["gob2".into(), "gob".into()];
        let bytes = serde_json::to_vec(&a.world.saved_placed_characters()).unwrap();
        let saved: Vec<SavedPlacedCharacter> = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(saved.len(), 2);
        let mut loaded = fighter();
        let mut second = loaded.world.anims[0].clone();
        second.player.name = "gob2".into();
        loaded.world.anims.push(second);
        loaded.world.restore_placed_characters(&saved);
        loaded.world.restore_active_list(&a.world.active_list);
        let first = &loaded.world.anims[0];
        let c = first.character.as_deref().unwrap();
        assert_eq!(first.player.base.position, [1200., 1300., 100.]);
        assert_eq!(first.player.phase, 0.4);
        assert_eq!(c.mover.as_ref().unwrap().position, first.player.base.position);
        assert_eq!(c.ai.as_ref().unwrap().chase_until, 5.0);
        assert!(c.fight.as_ref().unwrap().stats.0[0] < 15);
        assert_eq!(loaded.world.active_list, ["gob2", "gob"]);
    }

    #[test]
    fn a_character_attacks_at_once_then_every_swing_plus_its_delay() {
        // fighting.md rules 6–10 and the Do instead of rule 11b (M5 5c-3).
        let mut a = fighter();
        a.world.connor_at = Some([0.0, -3500.0, 100.0]);
        watch(&mut a, &[], 200);
        let log = a.world.fight_log.join("
");
        let starts: Vec<u64> = a.world.fight_log.iter().filter(|l| l.contains(": attack (rule 7,")).map(|l| l["update ".len()..].split(':').next().unwrap().parse().unwrap()).collect();
        assert!(log.contains("attack (rule 7, moving)") && log.contains("attack time 0.00 -> never"), "the first comes at once, from Move: {log}");
        assert!(log.contains("attack (rule 7, standing)"), "then standing (no key held): {log}");
        assert!(log.contains("Do (Attack at phase 0.5"), "{log}");
        assert!(log.contains("'Attack' ended: next attack due at") && log.contains("now + attackDelay 1 s"), "{log}");
        assert!(starts.len() >= 3, "{log}");
        // Between two swings: its length (1 s) + the delay (1 s), give or
        // take the update it starts in.
        for w in starts.windows(2).skip(1) {
            assert!((29..=32).contains(&(w[1] - w[0])), "{starts:?}
{log}");
        }
        // Rule 11b's Do instead: no stop while the swing from Move plays.
        let first = a.world.character_log.iter().position(|l| l.contains("attack (rule 7, moving)")).unwrap();
        let ended = a.world.character_log.iter().position(|l| l.contains("'Attack' ended")).unwrap();
        assert!(!a.world.character_log[first..ended].iter().any(|l| l.contains("stops, facing him")), "{log}");
    }

    #[test]
    fn unboxed_character_zaps_connor_while_returning_home() {
        // fighting.md rule 15: the unboxed homeward path uses hand damage
        // without an attack movement, front test, or chase retake.
        let mut a = fighter();
        a.set_connor_stats(ConnorStats { stats: Stats([100, 10, 0, 0, 0]), level: 10 });
        a.world.connor_at = Some([0.0, -1000.0, 100.0]);
        let c = a.world.anims[0].character.as_deref_mut().unwrap();
        c.bounds = None;
        c.state = crate::character::State::Move;
        let ai = c.ai.as_mut().unwrap();
        ai.active = true;
        ai.on_way_home = true;
        ai.home = [0.0, 10_000.0, 100.0];
        ai.sees = true;
        ai.checked = true;
        ai.settings.can_always_see = true;
        a.world.updates = 1;
        a.world.characters_ai(&FlatGround, &[], &[]);
        let first = a.world.fight_log.iter().filter(|l| l.contains("direct Normal hit on Connor")).count();
        assert_eq!(first, 1, "{}", a.world.fight_log.join("\n"));
        assert!(a.world.anims[0].character.as_ref().unwrap().ai.as_ref().unwrap().on_way_home);
        assert!(!a.world.anims[0].character.as_ref().unwrap().ai.as_ref().unwrap().alarmed);
        assert_ne!(a.world.anims[0].player.movement_name(), "attack");
        a.world.updates = 15;
        a.world.simulation_time = 0.99;
        a.world.characters_ai(&FlatGround, &[], &[]);
        assert_eq!(a.world.fight_log.iter().filter(|l| l.contains("direct Normal hit on Connor")).count(), 1);
        a.world.updates = 16;
        a.world.simulation_time = 1.0;
        a.world.characters_ai(&FlatGround, &[], &[]);
        assert_eq!(a.world.fight_log.iter().filter(|l| l.contains("direct Normal hit on Connor")).count(), 2, "fight: {:?}; character: {:?}", a.world.fight_log, a.world.character_log);

        let mut boxed = fighter();
        boxed.set_connor_stats(ConnorStats { stats: Stats([100, 10, 0, 0, 0]), level: 10 });
        boxed.world.connor_at = Some([0.0, -1000.0, 100.0]);
        let c = boxed.world.anims[0].character.as_deref_mut().unwrap();
        c.state = crate::character::State::Move;
        let ai = c.ai.as_mut().unwrap();
        ai.active = true;
        ai.on_way_home = true;
        ai.home = [0.0, 10_000.0, 100.0];
        ai.sees = true;
        ai.checked = true;
        ai.settings.can_always_see = true;
        boxed.world.updates = 1;
        boxed.world.characters_ai(&FlatGround, &[], &[]);
        assert!(!boxed.world.fight_log.iter().any(|l| l.contains("direct Normal hit on Connor")));
        assert!(boxed.world.anims[0].character.as_ref().unwrap().ai.as_ref().unwrap().alarmed);
    }

    #[test]
    fn its_swings_hurt_connor_until_he_dies() {
        // fighting.md rules 13, 16, 18, 29 (M5 5c-4): a zombie's 15.
        let mut a = fighter();
        a.world.anims[0].character.as_mut().unwrap().fight.as_mut().unwrap().stats.0[1] = 15;
        a.set_connor_stats(ConnorStats { stats: Stats([10, 10, 0, 0, 0]), level: 1 });
        a.world.connor_at = Some([0.0, -3500.0, 100.0]);
        watch(&mut a, &[], 600);
        let log = a.world.fight_log.join("
");
        assert!(log.contains("Do (Attack at phase 0.5333): hits Connor: distance") && log.contains("hand damage 15, Normal"), "{log}");
        assert!(log.contains("Connor: hit by gob, Normal: D 15, R "), "{log}");
        assert!(log.contains("empty-hands hit: help case 140 due at game time"), "{log}");
        assert_ne!(a.world.help_prompts.history(a.world.updates).start_help & crate::starting_help::FIRST_HIT, 0);
        assert!(log.contains("is below 0: requests Die, hit kind Normal"), "{log}");
        assert_eq!(a.world.connor_stats.unwrap().stats.0[0], 0, "accepted Wait death clamps health on entry (Q192)");
        assert!(a.world.connor_dying);
        // While dying, hits are ignored (the requests are taken by the
        // viewer, so here they pile up: one ConnorDies only).
        assert_eq!(a.world.requests.iter().filter(|r| matches!(r, Request::ConnorDies { .. })).count(), 1);
        assert!(log.contains("ignored, he is dying (rule 29)"), "{log}");
    }

    #[test]
    fn a_swing_misses_when_connor_is_behind_it() {
        // Rule 13: the front half. Connor stands right behind it, within
        // reach; it can't turn (noTurn), so its swings miss.
        let mut a = fighter();
        a.set_connor_stats(ConnorStats { stats: Stats([10, 10, 0, 0, 0]), level: 1 });
        a.world.anims[0].character.as_mut().unwrap().no_turn = true;
        a.world.connor_at = Some([0.0, 1000.0, 100.0]);
        watch(&mut a, &[], 120);
        let log = a.world.fight_log.join("
");
        assert!(log.contains("gob missing Connor, too far away: miss, not in its front half: distance 1000, reach 1500"), "{log}");
        assert!(!log.contains("hits Connor"), "{log}");
        assert_eq!(a.world.connor_stats.unwrap().stats.0[0], 10);
    }

    #[test]
    fn connor_s_do_hits_his_target_misses_or_hits_dead_air() {
        // fighting.md rules 39-41, 16 (M5 5c-5).
        let mut a = fighter();
        a.set_connor_stats(ConnorStats { stats: Stats([10, 10, 0, 0, 0]), level: 1 });
        a.world.connor_fight = Some(crate::fight::ConnorFight { list_refresh_pending: false, ouch_sound: "conrow3.aud".into(), min_damage_factor: 0.75, max_damage_factor: 4.0, third_person: Default::default(), first_person: Default::default(), shoot_offsets: vec![], start_projectile: None, start_offset: [0.0; 3] });
        // The goblin at (0, 0, 100); Connor 2,000 south of it, facing it
        // (heading pi faces +y).
        let from = [0.0, -2000.0, 100.0];
        a.world.connor_do(from, std::f32::consts::PI, 2350.0, Some("gob"), false, "attack");
        let log = a.world.fight_log.join("\n");
        assert!(log.contains("hits gob: distance 2000, reach 2350") && log.contains("hand damage 10 = 10, Normal"), "{log}");
        assert!(log.contains("gob: hit by Connor, Normal: D 10, R "), "{log}");
        let h = a.world.anims[0].character.as_ref().unwrap().fight.as_ref().unwrap().stats.0[0];
        assert!((3..=7).contains(&h), "15 - (8 to 12): {h}");
        // Facing away: a miss; no target: dead air.
        a.world.connor_do(from, 0.0, 2350.0, Some("gob"), false, "attack");
        a.world.connor_do(from, std::f32::consts::PI, 2350.0, None, false, "attack");
        let log = a.world.fight_log.join("\n");
        assert!(log.contains("Connor missing gob, too far away: miss, not in its front half"), "{log}");
        assert!(log.contains("no target: he hits dead air"), "{log}");
        // The big swing: x 0.75 to 4, cut.
        a.world.connor_do(from, std::f32::consts::PI, 2350.0, Some("gob"), true, "attack2");
        assert!(a.world.fight_log.join("\n").contains("(the big swing, 0.75 to 4, cut)"));
    }

    /// The goblin with a `react` (0.6 s, one-shot) added, health 500 so it
    /// never dies, Connor 1,400 south of it standing.
    fn hit_goblin() -> Active {
        let mut a = fighter();
        let o = &mut a.world.anims[0];
        let mut react = crate::named_anim::tests::movement("react", 0.0, 1.0, false, false, vec![]);
        react.play_time = 0.6;
        o.player.movements.push(react);
        o.character.as_mut().unwrap().fight.as_mut().unwrap().stats.0[0] = 500;
        a.set_connor_stats(ConnorStats { stats: Stats([10, 10, 0, 0, 0]), level: 1 });
        a.world.connor_at = Some([0.0, -1400.0, 100.0]);
        a
    }

    #[test]
    fn a_standing_hit_repairs_the_attack_deadline_only_if_it_reacts() {
        use crate::{character::State, fight::{HitKind, NEVER}};
        // Fighting rule 22.7: both Wait and Move repair an interrupted
        // attack only when the surviving hit selects a reaction.
        for (state, cut_short, locked, threshold, reacts, repairs) in [
            (State::Wait, false, false, 0.9, false, false),
            (State::Wait, true, true, 0.9, false, false),
            (State::Wait, true, false, 2.0, false, false),
            (State::Wait, true, false, 0.9, true, true),
            (State::Move, false, false, 0.9, false, false),
            (State::Move, true, false, 0.9, true, true),
        ] {
            let mut a = hit_goblin();
            a.world.updates = 150;
            a.world.ai_off = true;
            let now = a.world.now();
            let o = &mut a.world.anims[0];
            o.player.cut_short = cut_short;
            o.player.phase = 0.25;
            let c = o.character.as_deref_mut().unwrap();
            c.state = state;
            c.ai.as_mut().unwrap().alarmed = true;
            let f = c.fight.as_mut().unwrap();
            f.attack_time = NEVER;
            f.settings.attack_delay = 0.5;
            f.settings.normal_react_percent = Some(threshold);
            f.flinch_end = if locked { now } else { f64::NEG_INFINITY };
            a.world.hit_character(0, "Connor", 2, HitKind::Normal);
            let o = &a.world.anims[0];
            let f = o.character.as_ref().unwrap().fight.as_ref().unwrap();
            assert!((497..500).contains(&f.stats.0[0]));
            assert_eq!(f.last_kind, Some(HitKind::Normal));
            assert_eq!(f.attack_time, if repairs { now + 0.5 } else { NEVER }, "{state:?}, cut {cut_short}, locked {locked}, threshold {threshold}");
            assert_eq!(f.flinching.is_some(), reacts);
            if !reacts { assert_eq!(o.player.phase, 0.25, "a nonreacting hit must not restart the movement"); }
        }
    }

    #[test]
    fn a_second_flinch_waits_past_the_full_pause_for_ordinary_and_tower_fighters() {
        use crate::fight::HitKind;
        for (tower, pause) in [(false, 2.0), (true, 1.2)] {
            for (elapsed, reacts) in [(pause, false), (pause + 1.0 / 15.0, true)] {
                let mut a = hit_goblin();
                a.world.updates = 150;
                a.world.ai_off = true;
                let now = a.world.now();
                let o = &mut a.world.anims[0];
                o.player.cut_short = true;
                let c = o.character.as_deref_mut().unwrap();
                c.state = crate::character::State::Wait;
                c.ai.as_mut().unwrap().alarmed = true;
                if tower {
                    let keys = kq8_data::characters::TowerKeys {
                        real_alarm: 5000.0, react_pause: 1.2, stun_pause: 1.5, move_time: 0.0,
                    };
                    let mut special = crate::tower_skeleton::Tower::new(keys);
                    special.flinch_pause = pause;
                    c.tower = Some(special);
                }
                let f = c.fight.as_mut().unwrap();
                f.settings.normal_react_percent = Some(0.0);
                f.flinch_end = now - elapsed;
                a.world.hit_character(0, "Connor", 2, HitKind::Normal);
                let f = a.world.anims[0].character.as_ref().unwrap().fight.as_ref().unwrap();
                assert!(f.stats.0[0] < 500, "damage still applies during the pause");
                assert_eq!(f.flinching.is_some(), reacts, "tower {tower}, elapsed {elapsed}");
            }
        }
    }

    #[test]
    fn a_hit_character_flinches_or_says_ouch_and_runs_after_connor() {
        // fighting.md rules 22-24, 26 (M5 5c-6).
        let mut a = hit_goblin();
        watch(&mut a, &[], 40);
        let from = [0.0, -1400.0, 100.0];
        let mut flinches = 0;
        let mut ouches = 0;
        for k in 0..40 {
            watch(&mut a, &[], 40 + k * 5);
            let last = a.world.fight_log.len();
            a.world.connor_do(from, std::f32::consts::PI, 2350.0, Some("gob"), false, "attack");
            let new = a.world.fight_log[last..].join("\n");
            flinches += new.matches("flinches: 'React'").count();
            ouches += new.matches("ouch sound sword.aud").count();
        }
        let log = a.world.fight_log.join("\n");
        assert!(flinches > 0 && ouches > 0, "{log}");
        let ouch_updates: Vec<u64> = a.world.fight_log.iter()
            .filter(|line| line.contains("ouch sound sword.aud"))
            .map(|line| line["update ".len()..].split(':').next().unwrap().parse().unwrap())
            .collect();
        for pair in ouch_updates.windows(2) {
            assert!(pair[1] - pair[0] >= 15, "ordinary ouch sounds are at most once a second: {ouch_updates:?}");
        }
        assert!(log.contains("chase timer 5 s, hit count 1 (rule 22)"), "{log}");
        assert!(log.contains("the alarm with run (rule 26): gob (hit count 2, chase timer 10 s"), "{log}");
        assert!(log.contains("its last flinch ended") || log.contains("can't be cut short"), "a flinch refused at some point: {log}");
        assert!(log.contains("its flinch 'React' ended: no flinch for 2 s"), "{log}");
        // Never two flinches starting within 2 s of a flinch's end: with
        // hits every 5 updates (1/3 s) and a 0.6 s flinch, at most one in
        // about every 2.6 s.
        let starts: Vec<u64> = a.world.fight_log.iter().filter(|l| l.contains("flinches: 'React'")).map(|l| l["update ".len()..].split(':').next().unwrap().parse().unwrap()).collect();
        for w in starts.windows(2) {
            assert!(w[1] - w[0] >= 39, "{starts:?}");
        }
        assert!(a.world.anims[0].character.as_ref().unwrap().ai.as_ref().unwrap().hit_count >= 2, "the alarm with run: hit count 2 at least");
    }

    #[test]
    fn hit_unseen_with_no_team_it_runs_with_no_target() {
        // fighting.md rule 28 (M5 5c-6): it could not see him.
        let mut a = hit_goblin();
        a.world.connor_at = Some([0.0, -3000.0, 100.0]);
        {
            let ai = a.world.anims[0].character.as_mut().unwrap().ai.as_mut().unwrap();
            ai.settings.alarm_radius = 1500.0;
        }
        watch(&mut a, &[], 20);
        assert!(a.world.anims[0].character.as_ref().unwrap().ai.as_ref().unwrap().active, "active by its first sight test");
        a.world.anims[0].character.as_mut().unwrap().ai.as_mut().unwrap().sees = false;
        a.world.hit_character(0, "Connor", 10, crate::fight::HitKind::Normal);
        let log = a.world.fight_log.join("\n");
        assert!(log.contains("hit while not alarmed, no team: runs with no target, fighting.md rule 28"), "{log}");
        assert!(a.world.anims[0].character.as_ref().unwrap().ai.as_ref().unwrap().hunting);
        // It heads for the point 0.52 rad anticlockwise off the line to
        // him; within its alarm radius it is alarmed with no delay.
        watch(&mut a, &[], 120);
        let log = a.world.fight_log.join("\n");
        assert!(log.contains("alarmed while hunting: no reaction delay (fighting.md rule 28)"), "{}", a.world.character_log.join("
"));
    }

    #[test]
    fn mandragor_tree_keeps_its_corpse_for_all_hit_kinds() {
        for (kind, movement) in [
            (crate::fight::HitKind::Normal, "Die"),
            (crate::fight::HitKind::Projectile, "Die"),
            (crate::fight::HitKind::Fire, "firedie"),
            (crate::fight::HitKind::Ice, "icedie"),
        ] {
            let mut a = fighter();
            let o = &mut a.world.anims[0];
            for name in ["die", "firedie", "icedie"] {
                o.player.movements.push(crate::named_anim::tests::movement(name, 0.0, 1.0, false, false, vec![]));
            }
            let c = o.character.as_deref_mut().unwrap();
            c.mandragor_tree = true;
            c.ai = None; // The class-specific attack controller is still under study.
            c.fight.as_mut().unwrap().settings.dead_dts = Some("mt_dead.kqs".into());
            a.set_connor_stats(ConnorStats { stats: Stats([10, 10, 0, 0, 0]), level: 1 });
            a.world.character_dies(0, kind, false);
            assert_eq!(a.world.anims[0].player.movement_name().to_ascii_lowercase(), movement.to_ascii_lowercase());
            watch(&mut a, &[], 75);
            assert!(a.world.anims[0].gone, "{kind:?} did not finish");
            assert_eq!(a.world.corpses.len(), 1, "{kind:?} lost its authored corpse");
            assert_eq!(a.world.corpses[0].shape, "mt_dead.kqs");
            assert_eq!(a.world.connor_stats.unwrap().stats.0[4], 3, "{kind:?} experience changed");
            assert!(a.world.die_calls.is_empty(), "{kind:?} used the ordinary Die callback");
            assert!(a.world.fight_log.iter().any(|s| s.contains("Mandragor tree finalizer has no ordinary Die callback")));
        }
    }

    #[test]
    fn a_character_dies_then_gives_experience_a_corpse_and_goes() {
        // fighting.md rules 30, 32, 33 (M5 5c-7).
        let mut a = fighter();
        let o = &mut a.world.anims[0];
        o.character.as_deref_mut().unwrap().skin = Some(("test2.bmp".into(), "test3.bmp".into()));
        a.world.bmp_swaps.insert("gob".into(), ("test3.bmp".into(), "test4.bmp".into()));
        o.player.movements.push(crate::named_anim::tests::movement("die", 0.0, 1.0, false, false, vec![]));
        let f = o.character.as_mut().unwrap().fight.as_mut().unwrap();
        f.settings.dead_dts = Some("g2dead.kqs".into());
        a.set_connor_stats(ConnorStats { stats: Stats([10, 10, 0, 0, 0]), level: 1 });
        a.world.connor_at = Some([0.0, -1400.0, 100.0]);
        watch(&mut a, &[], 40);
        a.world.hit_character(0, "Connor", 100, crate::fight::HitKind::Normal);
        let c = a.world.anims[0].character.as_ref().unwrap();
        assert_eq!((c.state, c.collision_type, c.collision_mask, c.gravity), (crate::character::State::Die, 0, 0, false));
        assert_eq!(c.fight.as_ref().unwrap().stats.0[0], 0);
        assert!(!a.world.active_list.iter().any(|n| n == "gob"));
        // It never changes state again; hits only take health.
        assert!(a.test_command("KQMonster::setState gob Wait", "t").is_some());
        assert_eq!(a.world.anims[0].character.as_ref().unwrap().state, crate::character::State::Die);
        a.world.hit_character(0, "Connor", 10, crate::fight::HitKind::Normal);
        assert!(a.world.fight_log.join("\n").contains("it is dying: nothing else (rule 21)"));
        assert!(a.world.anims[0].character.as_ref().unwrap().fight.as_ref().unwrap().stats.0[0] < 0,
            "a later hit still removes health during the death movement (rule 21)");
        assert_eq!(a.test_command("exist gob", "t").as_deref(), Some("0"), "dying: still there");
        // Experience only when the death movement ends (1 s).
        assert_eq!(a.world.connor_stats.unwrap().stats.0[4], 0);
        watch(&mut a, &[], 60);
        let log = a.world.fight_log.join("\n");
        assert!(log.contains("its death ended (rule 32): Connor gets its experience 3"), "{log}");
        assert_eq!(a.world.connor_stats.unwrap().stats.0[4], 3);
        assert_eq!(a.world.corpses.len(), 1);
        assert_eq!((a.world.corpses[0].shape.as_str(), a.world.corpses[0].position), ("g2dead.kqs", a.world.anims[0].player.base.position));
        assert_eq!(a.world.corpses[0].skins, [("test2.bmp".into(), "test3.bmp".into()), ("test3.bmp".into(), "test4.bmp".into())]);
        assert!(a.world.anims[0].gone);
        assert!(log.contains("first qualifying character death: intermediate help event due at game time"), "{log}");
        assert_ne!(a.world.help_prompts.history(a.world.updates).start_help & crate::starting_help::FIRST_KILL, 0);
        assert!(log.contains("no script: Die Normal not called"), "{log}");
        // anim-scripts.md rule 38 (Q162): removed after its Die; the
        // corpse has no name of its own.
        assert_eq!(a.test_command("exist gob", "t").as_deref(), Some("1"));
    }

    #[test]
    fn disk_checkpoint_resumes_an_original_monsters_death_once() {
        let mut a = fighter();
        a.world.anims[0].player.movements.push(crate::named_anim::tests::movement("die", 0.0, 1.0, false, false, vec![]));
        a.set_connor_stats(ConnorStats { stats: Stats([10, 10, 0, 0, 0]), level: 1 });
        a.world.connor_at = Some([0.0, -1400.0, 100.0]);
        watch(&mut a, &[], 40);
        a.world.hit_character(0, "Connor", 100, crate::fight::HitKind::Normal);
        assert!(a.world.gone_names().contains(&"gob".to_string()), "world travel discards a dying actor");
        assert!(!a.world.gone_names_for_disk_save().contains(&"gob".to_string()), "a disk save must rebuild it");
        assert!(a.world.saved_placed_characters().is_empty());
        let bytes = serde_json::to_vec(&a.world.saved_placed_characters_for_disk_save()).unwrap();
        let saved: Vec<SavedPlacedCharacter> = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(saved.len(), 1);

        let mut loaded = fighter();
        loaded.world.anims[0].player.movements.push(crate::named_anim::tests::movement("die", 0.0, 1.0, false, false, vec![]));
        loaded.set_connor_stats(ConnorStats { stats: Stats([10, 10, 0, 0, 0]), level: 1 });
        loaded.world.restore_placed_characters(&saved);
        let c = loaded.world.anims[0].character.as_deref().unwrap();
        assert_eq!(c.state, crate::character::State::Die);
        assert!(c.fight.as_ref().unwrap().dying.is_some());
        watch(&mut loaded, &[], 60);
        assert_eq!(loaded.world.connor_stats.unwrap().stats.0[4], 3);
        assert!(loaded.world.anims[0].gone);
        watch(&mut loaded, &[], 20);
        assert_eq!(loaded.world.connor_stats.unwrap().stats.0[4], 3, "experience is awarded once");
    }

    #[test]
    fn disk_checkpoint_keeps_dying_script_created_monsters() {
        let mut a = fighter();
        a.world.anims[0].player.movements.push(crate::named_anim::tests::movement("die", 0.0, 1.0, false, false, vec![]));
        a.world.spawned_monsters.insert("gob".into(), vec!["gob".into(), "rat".into()]);
        a.world.hit_character(0, "Connor", 100, crate::fight::HitKind::Normal);
        assert!(a.world.saved_spawned_monsters().is_empty(), "world travel drops the dying actor");
        let bytes = serde_json::to_vec(&a.world.saved_spawned_monsters_for_disk_save()).unwrap();
        let saved: Vec<SavedMonster> = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(saved.len(), 1);
        assert!(!serde_json::to_value(&saved[0]).unwrap()["character"]["fight"]["dying"].is_null());
    }

    /// fighting.md rules 31, 31a (C-2): a goblin dropping a crossbow
    /// (named like a part of its die movement) and coins; dies, runs to
    /// the death's end. Returns it and the part's place in the last frame.
    fn weapon_dropper() -> (Active, kq8_data::shape::Transform) {
        use kq8_data::shape::Transform;
        let mut a = fighter();
        let rows = [("INVITEM_SmCrossbow", "LongWeapon", "scbow.kqs"), ("INVITEM_SilverCoins", "Money", "coin.kqs")];
        let mut text = format!("[InventoryItemTypeList]\nnumItems={}\n", rows.len());
        for (n, (name, cat, shape)) in rows.iter().enumerate() {
            text.push_str(&format!("item{n}=\tKQInventoryItemType\t{name}\t{n}\t0\t0\t0\t0\t0\t0\t{cat}\tIDBMP_X\t1 0 0 1\tNoModeChange\t0\t1\tnone\tnone\tnone\t{shape}\tnone\t1\t256\n"));
        }
        a.world.items = crate::item::Items::new(kq8_data::items::ItemTypes::parse(text.as_bytes()).0, []);
        // `scbow.kqs`'s body (kq8 shape-parts): half a turn about z.
        a.world.items.set_bodies([("SCBOW.kqs".to_string(), Transform { flags: 0, m: [[-1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0]], p: [-2.0, 214.1, 0.0] })]);
        // The die movement: the crossbow part falls from the hand to the
        // ground, a quarter turn about z in the last frame.
        let start = Transform { flags: 0, m: crate::door::identity().m, p: [-565.0, -20.0, 478.0] };
        let last = Transform { flags: 0, m: [[0.0, 1.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 0.0, 1.0]], p: [-550.0, -415.0, -48.0] };
        let mut die = crate::named_anim::tests::movement("die", 0.0, 1.0, false, false, vec![]);
        die.frame_parts = (0..16).map(|k| vec![("body".to_string(), start), ("SmCrossbow".to_string(), if k == 15 { last } else { start })]).collect();
        let o = &mut a.world.anims[0];
        o.player.movements.push(die);
        let f = o.character.as_mut().unwrap().fight.as_mut().unwrap();
        f.settings.drops = vec![kq8_data::characters::ItemEntry { name: "INVITEM_SmCrossbow".into(), quantity: 1 }, kq8_data::characters::ItemEntry { name: "INVITEM_SilverCoins".into(), quantity: 3 }];
        a.set_connor_stats(ConnorStats { stats: Stats([10, 10, 0, 0, 0]), level: 1 });
        a.world.connor_at = Some([0.0, -1400.0, 100.0]);
        watch(&mut a, &[], 40);
        a.world.hit_character(0, "Connor", 100, crate::fight::HitKind::Normal);
        // Rule 31: the coins fly at once; the crossbow is not made yet.
        let log = a.world.item_log.join("\n");
        assert!(log.contains("INVITEM_SmCrossbow x1: names a part of 'Die' frame 0: kept for the die movement's end, not thrown (rule 31a)"), "{log}");
        assert_eq!(a.world.flights.len(), 1, "{log}");
        assert_eq!(a.world.items.objects.iter().map(|o| o.kind.as_str()).collect::<Vec<_>>(), ["INVITEM_SilverCoins"]);
        // A movement waiting starts when the death ends (as `Stop` does
        // in Dead City): the weapon still goes on the die movement's last
        // frame.
        a.world.anims[0].player.waiting = Some("attack".into());
        watch(&mut a, &[], 60);
        assert_eq!(a.world.anims[0].player.movement_name(), "attack");
        let base = a.world.anims[0].player.base;
        let owner = Transform { flags: 0, m: base.rotation, p: base.position };
        (a, crate::door::chain(&owner, &last))
    }

    #[test]
    fn a_dying_characters_weapon_is_laid_where_the_death_leaves_it() {
        let (mut a, part) = weapon_dropper();
        // Rule 31a.1: made at the end, its body on the part.
        let bow = a.world.items.objects.iter().find(|o| o.kind == "INVITEM_SmCrossbow").cloned().expect("made at the end");
        let at = bow.placement().unwrap();
        let body_at = at.to_world([-2.0, 214.1, 0.0]);
        assert!((0..3).all(|k| (body_at[k] - part.p[k]).abs() < 0.5), "{body_at:?} vs {:?}", part.p);
        // Its x axis: the body's (−x) turned by the part's quarter turn.
        let x = at.direction_to_world([-1.0, 0.0, 0.0]);
        let want = std::array::from_fn::<f32, 3, _>(|k| part.m[0][k]);
        assert!((0..3).all(|k| (x[k] - want[k]).abs() < 1e-4), "{x:?} vs {want:?}");
        assert_eq!(a.world.flights.iter().filter(|f| f.item == bow.name).count(), 0, "not thrown");
        assert_eq!(a.scripts.vars.get("NewInvItem"), Some(bow.name.as_str()));
        // Rule 31a.2, 31a.3: the line is free: it stays exactly there.
        assert_eq!(a.world.laid_checks.len(), 1);
        a.world.laid_checks_step(&FlatGround, &[], &[]);
        let log = a.world.item_log.join("\n");
        assert!(log.contains("it stays there, no throw, no fall (rule 31a.3)"), "{log}");
        assert_eq!(a.world.items.get(&bow.name).unwrap().placement(), Some(at));
        assert!(a.world.laid_checks.is_empty() && a.world.flights.iter().all(|f| f.item != bow.name));
    }

    #[test]
    fn a_laid_weapon_behind_a_wall_is_thrown_instead() {
        let (mut a, _) = weapon_dropper();
        let feet = a.world.anims[0].player.placement().position;
        let bow = a.world.items.objects.iter().find(|o| o.kind == "INVITEM_SmCrossbow").unwrap().name.clone();
        let lying = a.world.items.get(&bow).unwrap().placement().unwrap().position;
        // A wall halfway between the item and the feet, 1,000 up.
        let mid: [f32; 3] = std::array::from_fn(|k| (lying[k] + feet[k]) / 2.0);
        let mut kind = crate::collide::ColliderKind::default();
        kind.collision_type = 1;
        let wall = crate::collide::BoxCollider { name: "wall".into(), min: [-30.0, -30.0, 0.0], max: [30.0, 30.0, 3000.0], placement: Placement { rotation: crate::door::identity().m, position: [mid[0], mid[1], feet[2]] }, kind };
        a.world.laid_checks_step(&FlatGround, &[], &[wall]);
        let log = a.world.item_log.join("\n");
        assert!(log.contains("line test blocked by object wall: thrown instead (rule 31a.2)"), "{log}");
        assert_eq!(a.world.flights.iter().filter(|f| f.item == bow).map(|f| f.from).collect::<Vec<_>>(), [feet], "thrown from the feet");
    }

    #[test]
    fn inv_in_connors_special_list_lays_a_real_item_on_the_named_part() {
        // anim-scripts.md rule 16 (Q167; C-3): the roof kill's
        // `Inv,SmCrossBow`: no throw, no line test, no NewInvItem.
        use kq8_data::shape::Transform;
        let (mut a, _) = weapon_dropper();
        let (flights, checks) = (a.world.flights.len(), a.world.laid_checks.len());
        a.scripts.vars.set("NewInvItem", "before".into());
        let owner = Transform { flags: 0, m: kq8_data::objects::rotation([0.0, 0.0, -1.57]), p: [224700.0, 183000.0, 8160.0] };
        let part = Transform { flags: 0, m: [[-0.939, 0.270, -0.215], [-0.329, -0.888, 0.321], [-0.104, 0.372, 0.922]], p: [1990.1, 2108.3, 66.1] };
        let on = crate::door::chain(&owner, &part);
        let line = a.world.lay_inv_item("SmCrossBow", Some(on), &owner, "'hdthree' frame 54");
        assert!(line.contains("its body part on part 'SmCrossBow' of 'hdthree' frame 54"), "{line}");
        let bow = a.world.items.objects.last().unwrap().clone();
        assert_eq!((bow.kind.as_str(), bow.quantity), ("INVITEM_SmCrossbow", 1));
        let body_at = bow.placement().unwrap().to_world([-2.0, 214.1, 0.0]);
        assert!((0..3).all(|k| (body_at[k] - on.p[k]).abs() < 1.0), "{body_at:?} vs {:?}", on.p);
        assert_eq!((a.world.flights.len(), a.world.laid_checks.len()), (flights, checks), "no throw, no line test");
        a.update();
        assert_eq!(a.scripts.vars.get("NewInvItem"), Some("before"));
        // No such part: his place and turn, 750 up.
        let line = a.world.lay_inv_item("SmCrossBow", None, &owner, "'stop' frame 0");
        assert!(line.contains("no part 'SmCrossBow' in 'stop' frame 0"), "{line}");
        let p = a.world.items.objects.last().unwrap().placement().unwrap().position;
        assert_eq!(p, [224700.0, 183000.0, 8910.0]);
    }

    #[test]
    fn killed_before_its_first_update_it_reports_leaving_no_state_as_0() {
        // characters.md rule 16a (Q163, B-8): `bossprig.cs` registers for
        // itself in `Init` and waits for `$5 == 8`; killed before any
        // update, the message is 0 -> 8.
        let mut a = fighter();
        a.set_connor_stats(ConnorStats { stats: Stats([10, 10, 0, 0, 0]), level: 1 });
        assert_eq!(a.world.anims[0].character.as_ref().unwrap().state, crate::character::State::None);
        a.world.state_change_notify(&["KQMonster::stateChangeNotify".into(), "gob".into(), "gob".into()], "t");
        assert!(a.world.console_kill("gob").is_ok());
        a.world.state_changes();
        let log = a.take_log().join("\n");
        assert!(log.contains("gob: state 0 -> 8: StateChange to gob"), "{log}");
    }

    #[test]
    fn a_listener_registered_by_an_end_cue_observes_the_next_weapon_swap() {
        use crate::character::state_number::{SPECIAL, SWAP_WEAPONS, WAIT};
        let mut a = with_object("x\n", "x");
        a.world.connor_state = Some(SPECIAL);
        a.world.state_changes();
        a.test_command("KQConner::setDoMode 1", "end cue");
        a.test_command("KQMonster::stateChangeNotify x Connor", "end cue");
        assert!(!a.world.notify.contains_key("connor"));
        let orders = std::mem::take(&mut a.world.requests);
        let [Request::ConnorWeaponMode(_), Request::ConnorStateWatch { recipient, listen, at }] = orders.as_slice() else {
            panic!("expected the weapon request before the subscription: {orders:?}");
        };

        a.world.connor_state = Some(WAIT);
        a.world.observe_connor_state();
        a.world.connor_state = Some(SWAP_WEAPONS);
        a.world.observe_connor_state();
        a.world.change_state_watch(recipient, CONNOR, *listen, at);
        a.world.connor_state = Some(WAIT);
        a.world.state_changes();

        let log = a.take_log().join("\n");
        assert!(log.contains("Connor: state 32 -> 2: StateChange to x"), "{log}");
        assert!(!log.contains("Connor: state 256 ->"), "{log}");
        assert!(!log.contains("Connor: state 2 -> 32: StateChange to x"), "{log}");
    }

    #[test]
    fn the_console_kill_dies_as_from_a_hit_once() {
        // The viewer console's `kill` (ours): rule 30's death, no alarm.
        let mut a = fighter();
        a.set_connor_stats(ConnorStats { stats: Stats([10, 10, 0, 0, 0]), level: 1 });
        assert_eq!(a.world.console_kill("GOB"), Ok("gob".to_string()));
        let c = a.world.anims[0].character.as_ref().unwrap();
        assert_eq!(c.state, crate::character::State::Die);
        assert_eq!(c.fight.as_ref().unwrap().last_kind, Some(crate::fight::HitKind::Normal));
        assert!(a.world.console_kill("gob").unwrap_err().contains("already dying"));
        assert!(a.world.console_kill("nobody").unwrap_err().contains("no character"));
    }

    #[test]
    fn die_now_skips_the_movement_and_fire_leaves_no_corpse() {
        // Rules 30, 32: `setState <name> Die now`; a Fire kill burns away.
        let mut a = fighter();
        a.set_connor_stats(ConnorStats { stats: Stats([10, 10, 0, 0, 0]), level: 1 });
        a.world.anims[0].character.as_mut().unwrap().fight.as_mut().unwrap().last_kind = Some(crate::fight::HitKind::Fire);
        a.test_command("KQMonster::setState gob Die now", "t");
        let log = a.world.fight_log.join("\n");
        assert!(log.contains("Die now: no movement") && log.contains("no corpse (Fire: burnt away)"), "{log}");
        assert!(a.world.anims[0].gone && a.world.corpses.is_empty());
    }

    #[test]
    fn the_hand_weapon_slot_readies_and_puts_away() {
        // inventory.md rule 9, fighting.md rule 39 (M5 5c-5; putting it
        // away with a second click is our stand-in).
        let mut a = with_object("x\n", "x");
        assert_eq!(crate::connor_inventory::ready_hand_weapon(&mut a.world, "INVITEM_Fists").split(':').next(), Some("readies INVITEM_Fists"));
        assert_eq!(a.world.weapon_ready.as_deref(), Some("INVITEM_Fists"));
        assert!(crate::connor_inventory::ready_hand_weapon(&mut a.world, "INVITEM_Fists").starts_with("puts INVITEM_Fists away"));
        assert_eq!(a.world.weapon_ready, None);
    }

    #[test]
    fn weapon_requests_are_taken_standing_or_moving_and_scripts_ask_too() {
        // ranged-weapons.md rules 1-5, 9 (M5 5f-3).
        use crate::weapons::{Ask, Request, WeaponMode};
        let mut a = with_object("x\n", "x");
        let r = |ask: Ask| Request { ask, how: "t".into() };
        // Delete at the start: his fists (no hand weapon carried here).
        let ch = a.world.take_weapon_request(&r(Ask::Draw), Ok(()), false).unwrap();
        assert_eq!((ch.from, ch.to, ch.to_item.as_deref()), (WeaponMode::None, WeaponMode::Hand, Some("INVITEM_Fists")));
        assert_eq!((a.world.weapon_mode, a.world.weapon_ready.as_deref()), (WeaponMode::Hand, Some("INVITEM_Fists")));
        // Delete again: no real ranged weapon: nothing.
        assert!(a.world.take_weapon_request(&r(Ask::Draw), Ok(()), false).is_none());
        // Alt while jumping: dropped, not kept (rule 5).
        assert!(a.world.take_weapon_request(&r(Ask::Away), Err("mode Jump".into()), false).is_none());
        assert_eq!(a.world.weapon_mode, WeaponMode::Hand);
        assert!(a.world.fight_log.join("\n").contains("dropped, he is not standing or moving (mode Jump) (rule 5)"));
        // handsOff: ignored.
        assert!(a.world.take_weapon_request(&r(Ask::Away), Ok(()), true).is_none());
        // Script preparation belongs to the viewer; the lower handler never bypasses its current owner.
        assert_eq!(a.test_command("KQConner::setDoMode 4", "t").as_deref(), Some("0"));
        let super::Request::ConnorWeaponMode(req) = a.world.requests.remove(0) else { panic!("expected a script weapon request") };
        assert!(a.world.take_weapon_request(&req, Err("mode Special".into()), false).is_none());
        let ch = a.world.take_weapon_request(&req, Ok(()), false).unwrap();
        assert!(ch.script && ch.to == WeaponMode::None && a.world.weapon_ready.is_none());
        assert_eq!(a.test_command("KQConner::getDoMode", "t").as_deref(), Some("4"));
    }

    #[test]
    fn the_tile_state_puts_the_weapon_away_itself() {
        // tile-puzzle.md rule 7 (G-1): no request; the mode and the item
        // become none at once; nothing ready: nothing.
        use crate::weapons::{Ask, Request, WeaponMode};
        let mut a = with_object("x\n", "x");
        assert!(a.world.put_weapon_away("t").is_none());
        a.world.take_weapon_request(&Request { ask: Ask::Draw, how: "t".into() }, Ok(()), false).unwrap();
        let ch = a.world.put_weapon_away("t").unwrap();
        assert_eq!((ch.from, ch.to, ch.from_item.as_deref(), ch.to_item), (WeaponMode::Hand, WeaponMode::None, Some("INVITEM_Fists"), None));
        assert_eq!((a.world.weapon_mode, a.world.weapon_ready.clone()), (WeaponMode::None, None));
        assert!(a.world.weapon_requests.is_empty() && !a.world.last_away_ranged);
        assert_eq!(a.test_command("KQConner::getDoMode", "t").as_deref(), Some("4"));
    }

    #[test]
    fn go_home_and_the_radius_commands() {
        // Rules 23, 27, 29.
        let mut a = wanderer(kq8_data::characters::Wander::None);
        assert_eq!(a.test_command("KQMonster::setAlarmRadius gob 4500", "t").as_deref(), Some("0"));
        assert_eq!(a.test_command("KQMonster::setChaseRadius gob 100", "t").as_deref(), Some("0"));
        assert_eq!(a.test_command("KQMonster::setHomeRadius gob 6000", "t").as_deref(), Some("0"));
        let s = a.world.anims[0].character.as_ref().unwrap().ai.as_ref().unwrap().settings.clone();
        assert_eq!((s.alarm_radius, s.chase_radius, s.home_radius), (4500.0, 100.0, 6000.0));
        // goHome: never alarmed until goHome 0.
        a.world.connor_at = Some([0.0, -2000.0, 100.0]);
        assert_eq!(a.test_command("KQMonster::goHome gob", "t").as_deref(), Some("0"));
        watch(&mut a, &[], 40);
        assert!(!a.world.character_log.join("\n").contains("alarmed:"));
        assert_eq!(a.test_command("KQMonster::goHome gob 0", "t").as_deref(), Some("0"));
        watch(&mut a, &[], 46);
        assert!(a.world.character_log.join("\n").contains("alarmed: sees Connor 2000 away"), "{}", a.world.character_log.join("\n"));
    }

    #[test]
    fn patrol_and_random_points() {
        use kq8_data::characters::Wander;
        let kq = kq8_data::kq_text::parse(b"[Gob]\nclassType=KQMonster\nanimFile=g.anm\n");
        let mut s = kq8_data::characters::AiSettings::from_keys(&kq8_data::characters::CharacterKeys::from_section(&kq[0]).unwrap());
        s.wander = Wander::Patrol(vec![[1.0, 0.0, 0.0], [2.0, 0.0, 0.0], [3.0, 0.0, 0.0], [4.0, 0.0, 0.0]]);
        let mut ai = crate::character_ai::Ai::new(s, [0.0; 3], 1300.0, false);
        let (r, _) = ai.make_route([0.0; 3], &mut || 0.5);
        assert_eq!(r.iter().map(|p| p[0]).collect::<Vec<_>>(), [1.0, 2.0, 3.0, 4.0, 3.0, 2.0, 1.0]);
        ai.settings.wander = Wander::Random;
        ai.settings.alarm_radius = 1000.0;
        let mut k = 0.0;
        let (r, _) = ai.make_route([100.0, 200.0, 0.0], &mut || {
            k += 0.25;
            k % 1.0
        });
        assert_eq!(r.len(), 4);
        assert_eq!(r[0], [100.0, 200.0]);
        for p in &r[1..] {
            let d = ((p[0] - 100.0).powi(2) + (p[1] - 200.0).powi(2)).sqrt();
            assert!((2000.0..=3000.0).contains(&d), "{d}");
        }
        ai.has_birth = true;
        assert_eq!(ai.make_route([5.0, 6.0, 0.0], &mut || 0.5).0, [[5.0, 6.0]]);
    }

    #[test]
    fn get_loc_while_playing_feeds_set_home() {
        // objects.md "Script variables, getLoc and move" rule 1: zomtrap.cs
        // runs `getloc zograv3` then `KQMonster::setHome zograv3
        // $KQObject::locOnly`.
        let mut a = wanderer(kq8_data::characters::Wander::None);
        a.world.anims[0].player.base.rotation = kq8_data::objects::rotation([0.1, -0.2, 1.3]);
        assert_eq!(a.test_command("KQObject::getLoc gob", "t").as_deref(), Some("0"));
        let vars = std::mem::take(&mut a.world.vars_out);
        assert_eq!(vars[1], ("KQObject::locOnly".to_string(), "0 0 100".to_string()));
        let loc: Vec<f32> = vars[0].1.split(' ').map(|w| w.parse().unwrap()).collect();
        for (got, want) in loc[3..].iter().zip([0.1, -0.2, 1.3]) {
            assert!((got - want).abs() < 1e-5, "{loc:?}");
        }
        // Connor's turn is his heading (sprgnbow.cs lays the body by it;
        // it was always 0, so the body lay a quarter turn off).
        (a.world.connor_at, a.world.connor_heading) = (Some([224700.0, 183000.0, 8160.0]), -1.57);
        a.test_command("KQObject::getLoc Connor", "t");
        let vars = std::mem::take(&mut a.world.vars_out);
        let loc: Vec<f32> = vars[0].1.split(' ').map(|w| w.parse().unwrap()).collect();
        assert!((loc[5] + 1.57).abs() < 1e-5 && loc[3].abs() < 1e-5 && loc[4].abs() < 1e-5, "{loc:?}");
        assert_eq!(a.test_command("getLoc nobody", "t").as_deref(), Some("1"));
    }

    #[test]
    fn check_distance_is_straight_3d_and_inclusive() {
        // anim-scripts.md rule 31; gob stands at (0, 0, 100).
        let mut a = wanderer(kq8_data::characters::Wander::None);
        a.world.connor_at = Some([300.0, 0.0, 500.0]);
        // 3D distance 500 (300 sideways, 400 up): equal counts as within.
        assert_eq!(a.test_command("checkDistance gob Connor 500", "t").as_deref(), Some("1"));
        assert_eq!(a.test_command("checkDistance Connor gob 499", "t").as_deref(), Some("0"));
        assert_eq!(a.test_command("checkDistance gob 0 0 5100 5000", "t").as_deref(), Some("1"));
        assert_eq!(a.test_command("checkDistance 0 0 0 0 0 5001 5000", "t").as_deref(), Some("0"));
        // Errors leave 0.
        assert_eq!(a.test_command("checkDistance nobody Connor 99999", "t").as_deref(), Some("0"));
        assert_eq!(a.test_command("checkDistance gob 99999", "t").as_deref(), Some("0"));
    }

    #[test]
    fn set_home_never_moves_the_character() {
        let mut a = wanderer(kq8_data::characters::Wander::None);
        assert_eq!(a.test_command("KQMonster::setHome gob 10 20 -1", "t").as_deref(), Some("0"));
        let c = a.world.anims[0].character.as_ref().unwrap();
        assert_eq!(c.ai.as_ref().unwrap().home, [10.0, 20.0, -1.0]);
        assert_eq!(a.world.anims[0].player.base.position, [0.0, 0.0, 100.0]);
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn original_prophet_tree_allows_leaving_the_talk_spot_but_blocks_the_trunk() {
        use crate::connor_mover::{tests::Flat, Mover, Scene};
        use kq8_data::{bounds::BoundingBoxes, characters::CharacterKeys, conv_info::ConvInfo};
        let game = kq8_data::GameDir::open(std::env::var_os("KQ8_GAME_DIR").unwrap()).unwrap();
        let vol = kq8_data::VolArchive::open(&game.volume_path("Swamp", "kq").unwrap()).unwrap();
        let read = |file| kq8_data::kq_text::parse(&vol.unpack(vol.find(file).unwrap()).unwrap().data);
        let tree = &read("PROTREE.KQ")[0];
        let keys = CharacterKeys::from_section(tree).unwrap();
        let p = kq8_data::objects::Placement::from_section(tree);
        let talk = ConvInfo::from_section(&read("profinfo.kq")[0]).unwrap();
        assert!(keys.box_collision && talk.partner().eq_ignore_ascii_case(&p.name));
        let boxes = std::fs::read(game.find("GAME/patch/BOUNDS.KQ").unwrap()).unwrap();
        let bounds = BoundingBoxes::parse(&boxes).0.lookup(&p.name).unwrap();
        let mut player = crate::named_anim::tests::still_then_open(&p.name);
        player.base = Placement { position: p.position, rotation: kq8_data::objects::rotation(p.angles) };
        let mut c = crate::character::Character::new(true, keys.flags, 0., false, keys.no_turn, keys.gravity, 1);
        c.set_collision(keys.collider_type, keys.collider_mask);
        c.bounds = Some((bounds.min, bounds.max));
        c.box_collision = keys.box_collision;
        let mut a = active("", &[]);
        a.add_anims([AnimObject { player, script: None, gone: false, character: Some(Box::new(c)), translucency: None }]);
        a.world.characters_solid.insert(p.name.to_ascii_lowercase());
        a.world.update_character_colliders();
        let [body] = a.world.character_colliders.as_slice() else { panic!("missing Prophet Tree body") };
        assert!(body.box_shape.is_some());
        // Isolate the tree. Floor height equals the recorded save after
        // the scripted move's gravity step. No quest flags are involved.
        let floor = Flat(talk.spot[2] - 36.);
        let mut scene = Scene::new(&floor, &[], &[]);
        scene.characters = &a.world.character_colliders;
        for z in [talk.spot[2], floor.0] {
            let mut m = Mover::new([talk.spot[0], talk.spot[1], z], true);
            for _ in 0..40 { m.update([-48., -54., 0.], &scene); }
            assert!(m.position[0] < talk.spot[0] - 1800. && m.position[1] < talk.spot[1] - 2100., "{:?}", m.position);
        }
        let mut m = Mover::new(talk.spot, true);
        let stop = p.position[1] + bounds.min[1] - m.balls.radius;
        let mut touched = false;
        for _ in 0..60 {
            let r = m.update([0., 72., 0.], &scene);
            touched |= r.hits.iter().any(|h| h.hit.what == p.name);
            assert!(m.position[1] <= stop, "passed through tree at {:?}", m.position);
        }
        assert!(touched && m.position[1] >= stop - 100., "wrong trunk contact at {:?}", m.position);
        for _ in 0..10 { m.update([0., -72., 0.], &scene); }
        assert!(m.position[1] < stop - 700., "stuck on return at {:?}", m.position);
    }

    #[test]
    fn characters_are_solid_for_connor_only_with_their_collider_on() {
        let mut a = with_object("x
", "x");
        let mut add = |name: &str, kind: u32, bounds: bool| {
            let mut player = crate::named_anim::tests::still_then_open(name);
            player.movements[0].name = "stop".into();
            let mut c = crate::character::Character::new(false, 0x20, 0.0, false, false, false, 1);
            c.collision_type = kind;
            c.bounds = bounds.then_some(([-350.0, -800.0, 0.0], [350.0, 800.0, 1300.0]));
            a.add_anims([AnimObject { player, script: None, gone: false, character: Some(Box::new(c)), translucency: None }]);
        };
        add("gob", 0x42, true);
        add("wiz", 0xC021, true);
        add("ghost", 0x10, true);
        add("nobox", 0x42, true);
        a.world.anims[3].character.as_mut().unwrap().bounds = None;
        for n in ["gob", "wiz", "ghost", "nobox"] {
            a.world.characters_solid.insert(n.into());
        }
        a.world.characters_in_range.insert("gob".into());
        assert_eq!(a.test_command("move gob 0 5000 0 0 0 0 0", "t").as_deref(), Some("0"));
        a.update();
        a.world.update_character_colliders();
        let names: Vec<&str> = a.world.character_colliders.iter().map(|c| c.name.as_str()).collect();
        // Only 0x10 (traps, which he ignores); no box: never solid.
        assert_eq!(names, ["gob", "wiz"]);
        let gob = &a.world.character_colliders[0];
        assert_eq!((gob.position, gob.radius, gob.height), ([5000.0, 0.0, 0.0], 800.0, 1600.0));
        // Far (collider off) or deleted: no longer solid, logged.
        a.world.characters_solid.remove("gob");
        a.world.anims[1].gone = true;
        a.world.update_character_colliders();
        assert!(a.world.character_colliders.is_empty());
        let log = a.world.character_log.join("
");
        assert!(log.contains("gob: solid for Connor: cylinder radius 800") && log.contains("gob: not solid for Connor: its collider is off"), "{log}");
        assert!(log.contains("wiz: not solid for Connor: deleted") && log.contains("not a creature"), "{log}");
    }

    #[test]
    fn make_translucent_sets_the_value_on_an_animated_object() {
        let mut a = with_object("makeTranslucent water 150\nmakeTranslucent nobody 150\nmakeTranslucent Connor 180\n", "x");
        a.add_anims([AnimObject { player: crate::named_anim::tests::still_then_open("water"), script: None, gone: false, character: None, translucency: None }]);
        a.click("basket1", [0.0, -1000.0, 0.0], 2350.0, None);
        assert_eq!(a.world.anims[0].translucency, Some(150.0));
        let log = a.take_log().join("\n");
        assert!(log.contains("opacity 0.588, at once") && log.contains("makeTranslucent nobody 150: not an animated object"), "{log}");
        // Connor (Dead City's Shadow fight): kept for the viewer.
        assert_eq!(a.world.connor_translucency, Some(180.0));
        assert!(log.contains("makeTranslucent Connor 180: opacity 0.706"), "{log}");
    }

    #[test]
    fn stats_events_add_and_an_object_below_0_gets_die() {
        let script = "if test $2 == ConnorAction\n sendEvent 0 Connor KQStatsChangeRequestEvent 2 0 0 0 50\n sendEvent 0 $1 KQStatsChangeRequestEvent -3 0 0 0 0\nendif\nif test $2 == Die\n set D::died $1 $3\nendif\n";
        let mut a = with_object(script, "x");
        a.set_connor_stats(ConnorStats { stats: Stats([10, 10, 0, 0, 0]), level: 1 });
        a.set_stats("basket1", Stats([2, 0, 0, 0, 0]));
        a.click("basket1", [0.0, -1000.0, 0.0], 2350.0, None);
        a.update();
        let log = a.take_log().join("\n");
        assert_eq!(a.world.connor_stats.map(|c| (c.stats.0, c.level)), Some(([20, 15, 2, 1, 40], 2)), "{log}");
        // interface.md rule 26 (Q149): the level-up sound is the meters'
        // (the viewer's), not played here.
        assert_eq!(a.world.sounds.iter().filter(|s| s.name == crate::stats::LEVEL_UP_SOUND).count(), 0, "{log}");
        assert_eq!(a.world.connor_stats_events, 1);
        assert_eq!(a.world.stats.get("basket1"), Some(&Stats([-1, 0, 0, 0, 0])));
        assert_eq!(a.scripts.vars.get("D::died"), Some("basket1 Normal"), "{log}");
    }

    #[test]
    fn connor_stats_events_are_counted_and_panel_commands_handed_over() {
        let mut a = with_items("setLowerGui 0
setUpperGui 1
setMapGui
set R $Console::Return
getGuiStatus
");
        use crate::panels::Group;
        assert_eq!(
            a.world.gui_orders,
            vec![
                GuiOrder::Set { group: Group::Bottom, on: false, at: "s.cs line 1".into() },
                GuiOrder::Set { group: Group::Top, on: true, at: "s.cs line 2".into() },
                GuiOrder::Status { at: "s.cs line 5".into() },
            ]
        );
        assert_eq!(a.scripts.vars.get("R"), Some("1"), "setMapGui without 0|1: refused");
        // interface.md rule 24: every stats event on Connor counts, even
        // all zeros.
        a.set_connor_stats(ConnorStats { stats: Stats([10, 10, 0, 0, 0]), level: 1 });
        let e = |d: &[&str]| Pending { due: 0.0, seq: 0, receiver: None, target: "Connor".into(), kind: "KQStatsChangeRequestEvent".into(), data: d.iter().map(|s| s.to_string()).collect(), from: "test".into() };
        a.stats_change(&e(&["0", "0", "0", "0", "0"]), "");
        a.stats_change(&e(&["-2", "0", "0", "0", "0"]), "");
        assert_eq!((a.world.connor_stats_events, a.world.connor_stats.map(|c| c.stats.0[0])), (2, Some(8)));
    }

    #[test]
    fn connor_stats_death_remembers_weapon_kind_through_journey_json() {
        use crate::fight::HitKind;
        let event = |a: &mut Active| a.stats_change(&Pending { due: 0.0, seq: 0, receiver: None, target: "Connor".into(),
            kind: "KQStatsChangeRequestEvent".into(), data: vec!["-1000".into()], from: "test".into() }, "");
        for prior in [None, Some(HitKind::Normal), Some(HitKind::Projectile), Some(HitKind::Fire), Some(HitKind::Ice)] {
            let mut a = fighter();
            a.set_connor_stats(ConnorStats { stats: Stats([80, 10, 0, 100, 0]), level: 8 });
            if let Some(kind) = prior { a.world.hit_connor("hazard", 1, kind); }
            assert_eq!(a.world.connor_last_hit, prior);
            let saved = crate::journey::Journey::take(&a.world, &a.scripts.vars, "Daventry");
            let saved: crate::journey::Journey = serde_json::from_slice(&serde_json::to_vec(&saved).unwrap()).unwrap();
            let mut b = fighter();
            saved.give(&mut b.world, &mut b.scripts.vars);
            assert_eq!(b.world.connor_last_hit, prior);
            event(&mut b); event(&mut b);
            let deaths: Vec<_> = b.world.requests.iter().filter_map(|r| if let Request::ConnorDies { kind, .. } = r { Some(*kind) } else { None }).collect();
            assert_eq!(deaths, [prior.unwrap_or(HitKind::Normal)]);
            assert!(b.world.connor_dying);
        }
        let mut old = fighter();
        old.set_connor_stats(ConnorStats { stats: Stats([1, 10, 0, 0, 0]), level: 1 });
        old.world.connor_last_hit = Some(HitKind::Ice);
        let mut value = serde_json::to_value(crate::journey::Journey::take(&old.world, &old.scripts.vars, "Daventry")).unwrap();
        value.as_object_mut().unwrap().remove("last_hit_kind");
        let legacy: crate::journey::Journey = serde_json::from_value(value).unwrap();
        legacy.give(&mut old.world, &mut old.scripts.vars);
        event(&mut old);
        assert!(matches!(old.world.requests.last(), Some(Request::ConnorDies { kind: HitKind::Normal, .. })));
    }

    #[test]
    fn connor_stats_death_precedes_level_healing_and_ignored_hits_keep_history() {
        use crate::fight::HitKind;
        let mut a = fighter();
        a.set_connor_stats(ConnorStats { stats: Stats([1, 10, 0, 0, 0]), level: 1 });
        a.world.connor_last_hit = Some(HitKind::Projectile);
        a.world.god_mode = true; a.world.hit_connor("ignored", 1, HitKind::Fire);
        a.world.god_mode = false; a.world.connor_roping = true; a.world.hit_connor("ignored", 1, HitKind::Ice);
        a.world.connor_roping = false; a.world.connor_dying = true; a.world.hit_connor("ignored", 1, HitKind::Normal);
        assert_eq!(a.world.connor_last_hit, Some(HitKind::Projectile));
        a.world.connor_dying = false;
        let event = |data: &[&str]| Pending { due: 0.0, seq: 0, receiver: None, target: "Connor".into(), kind: "KQStatsChangeRequestEvent".into(),
            data: data.iter().map(|v| v.to_string()).collect(), from: "test".into() };
        a.stats_change(&event(&["-1"]), "");
        assert_eq!(a.world.connor_stats.unwrap().stats.0[0], 0);
        assert!(!a.world.connor_dying && a.world.requests.is_empty());
        a.stats_change(&event(&["-1", "0", "0", "0", "11"]), "");
        assert_eq!((a.world.connor_stats.unwrap().level, a.world.connor_stats.unwrap().stats.0[0]), (2, 0),
            "Die entry follows the stats action, including its level processing");
        assert!(a.world.connor_dying, "level-up healing must not undo the earlier death check");
        assert!(matches!(a.world.requests.last(), Some(Request::ConnorDies { kind: HitKind::Projectile, .. })));
    }

    #[test]
    fn combat_death_waits_for_stop_and_uses_the_last_hit_at_entry() {
        use crate::character::state_number::{DIE, MOVE, SWAP_WEAPONS, WAIT};
        use crate::fight::HitKind;
        for state in [WAIT, SWAP_WEAPONS] {
            let mut a = active("x\n", &[]);
            a.set_connor_stats(ConnorStats { level: 3, stats: Stats([1, 10, 0, 0, 0]) });
            a.world.connor_state = Some(state);
            a.world.connor_wait_retains_stop = false;
            a.world.hit_connor("attacker", 1000, HitKind::Fire);
            let hp = a.world.connor_stats.unwrap().stats.0[0];
            assert!(hp < 0 && !a.world.connor_dying && !a.world.connor_death_entered);
            assert_eq!(a.world.pending_combat_death, Some(HitKind::Fire));
            a.world.hit_connor("attacker", 1000, HitKind::Ice);
            assert!(a.world.connor_stats.unwrap().stats.0[0] < hp);
            assert_eq!(a.world.pending_combat_death, Some(HitKind::Ice));
            a.world.enter_connor_death();
            assert_eq!(a.world.connor_state, Some(DIE));
            assert_eq!(a.world.connor_stats.unwrap().stats.0[0], 0);
            assert!(a.world.pending_combat_death.is_none());
            a.world.hit_connor("late", 1000, HitKind::Normal);
            assert_eq!(a.world.connor_last_hit, Some(HitKind::Ice));
        }
        let mut moving = active("x\n", &[]);
        moving.set_connor_stats(ConnorStats { level: 3, stats: Stats([1, 10, 0, 0, 0]) });
        moving.world.connor_state = Some(MOVE);
        moving.world.connor_wait_retains_stop = false;
        moving.world.hit_connor("attacker", 1000, HitKind::Normal);
        assert!(moving.world.connor_death_entered && moving.world.connor_dying);
        assert_eq!(moving.world.connor_stats.unwrap().stats.0[0], 0);
    }

    #[test]
    fn scripted_death_reincarnates_or_checks_connors_state_at_the_deadline() {
        use crate::{connor::{Mode, Walker}, connor_mover::Mover, stats::{ConnorStats, Stats}};
        let mut a = active("x\n", &[("KQConner::reincarnate", "1")]);
        a.set_connor_stats(ConnorStats { level: 3, stats: Stats([1, 10, 0, 0, 0]) });
        let mut walker = Walker::new(0.);
        let mut mover = Mover::new([0.; 3], true);
        a.enter_scripted_death(&mut walker, &mut mover, &|_| None);
        assert_eq!((walker.mode, a.world.connor_dying, a.world.scripted_death), (Mode::Free, false, crate::connor::ScriptedDeath::None));
        assert_eq!(a.world.connor_stats.unwrap().stats.0[0], 30);
        assert!(mover.use_gravity && mover.keep_on_ground);

        a.scripts.vars.set("KQConner::reincarnate", "0".into());
        a.enter_scripted_death(&mut walker, &mut mover, &|_| None);
        walker.set_mode(Mode::Free);
        a.world.updates += 45;
        assert!(!a.finish_scripted_death(&mut walker));
        assert_eq!(walker.mode, Mode::Free);
        assert_eq!(a.world.scripted_death, crate::connor::ScriptedDeath::None);
    }

    #[test]
    fn connor_animation_file_spans_callbacks_until_the_script_restores_his_list() {
        let mut a = with_object("", "x");
        a.console_command("KQMonster::changeAnmFile Connor scene.anm", "start");
        a.console_command("KQMonster::setState Connor Special first,stop", "start");
        a.console_command("KQMonster::setState Connor Special last", "after speech");
        a.console_command("KQMonster::changeAnmFile Connor Conner.anm", "restore");
        a.console_command("KQMonster::setState Connor Special kneel", "ordinary");
        let requests: Vec<_> = a.world.requests.iter().filter_map(|r| match r {
            Request::ConnorSpecial { items, .. } => Some(items.as_str()),
            _ => None,
        }).collect();
        assert_eq!(requests, [
            "AnimList=scene.anm,AnimListOn,first,stop",
            "AnimList=scene.anm,AnimListOn,last",
            "kneel",
        ]);
    }

    #[test]
    fn set_state_connor_special_is_handed_over_and_his_ends_are_relayed() {
        let script = "if test $2 == ConnorAction\n getEndLoop Connor $1 1\n KQMonster::setState Connor special 'AnimList=bricks.anm,AnimListOn,push'\n KQMonster::setState ogre attack\nendif\nif test $2 == Cue\n set C::heard $5\nendif\n";
        let mut a = with_object(script, "x");
        a.world.register_event_receiver(CONNOR);
        a.click("basket1", [0.0, -1000.0, 0.0], 2350.0, None);
        assert_eq!(a.world.requests.iter().filter(|r| matches!(r, Request::ConnorSpecial { items, .. } if items == "AnimList=bricks.anm,AnimListOn,push")).count(), 1);
        assert!(a.take_log().join("\n").contains("stub (later milestone, nothing done): KQMonster::setState ogre attack"));
        a.connor_movement_ended("push");
        a.update();
        assert_eq!(a.scripts.vars.get("C::heard"), Some("push"));
    }

    #[test]
    fn a_paddle_runs_its_own_push_by_connors_side() {
        // pushing.md rules 11a-11g with Dead City's numbers.
        let run = |connor: [f32; 3], turn: f32, used: &str| {
            let sources = [("padpush.cs".to_string(), b"set P::a $1\n".to_vec()), ("padpush2.cs".to_string(), b"set P::b $1\n".to_vec())];
            let mut v = Vars::default();
            v.set("DeadCity::Paddle::Used", used.into());
            let mut a = Active::new(v, vec![], vec![], ["Connor".to_string()], sources);
            let at = Placement { rotation: kq8_data::objects::rotation([0.0, 0.0, turn]), position: [175006.0, 58451.0, 1177.0] };
            let mut c = Clickable::plain("paddle2", PADDLE_CLASS, [-50.0, -940.0, 0.0], [20.0, 0.0, 900.0], at, 0x10121);
            c.script = Some("paddle2.cs".into());
            a.world.clickables.push(c);
            a.world.known.insert("paddle2".into());
            a.world.connor_at = Some(connor);
            assert!(a.push_call("paddle2"));
            let moved = a.world.requests.iter().find_map(|r| match r {
                Request::Move { who, position, turn, .. } if who == "Connor" => Some((*position, turn[2])),
                _ => None,
            });
            let special = a.world.requests.iter().find_map(|r| match r {
                Request::ConnorSpecial { items, .. } => Some(items.clone()),
                _ => None,
            });
            let ran = [("padpush.cs", "P::a"), ("padpush2.cs", "P::b")].iter().find_map(|(s, v)| a.scripts.vars.get(v).map(|n| format!("{s} {n}")));
            (moved.unwrap(), special.unwrap(), ran, a.world.collision_type_of("paddle2"))
        };
        // Side A (x smaller on a turn-0, west pedestal): pushccw, padpush.cs.
        let ((p, t), items, ran, ty) = run([174952.0, 57370.0, 1152.0], 0.0, "0");
        assert_eq!((p, t), ([174406.0, 57881.0, 1177.0], PADDLE_QUARTER));
        assert_eq!((items.as_str(), ran.as_deref(), ty), ("AnimList=padpush.anm,AnimListOn,pushccw", Some("padpush.cs paddle2"), Some(0x21)));
        // Side B, the last pedestal: pushoff2, padpush2.cs.
        let ((p, t), items, ran, _) = run([175206.0, 57649.0, 1152.0], 0.0, "3");
        assert_eq!((p, t), ([175576.0, 57941.0, 1177.0], -PADDLE_QUARTER));
        assert_eq!((items.as_str(), ran.as_deref()), ("AnimList=padpush.anm,AnimListOn,pushoff2", Some("padpush2.cs paddle2")));
    }

    #[test]
    fn a_scripted_pushable_gets_push_and_takes_control_or_becomes_a_wall() {
        // Made-up script in the style of the push scripts: removes its
        // push and click bits once.
        let mut a = with_object("if test $2 == Push\n set P::n 1\n KQObject::collisionType $1 -288\nendif\n", "x");
        a.world.objects[0].collision_type = 0x10121;
        assert!(a.push_call("basket1"));
        assert_eq!((a.scripts.vars.get("P::n"), a.world.objects[0].collision_type), (Some("1"), 0x10001));
        // A script that does nothing: still pushable, so a wall from now on.
        let mut b = with_object("echo nothing\n", "x");
        b.world.objects[0].collision_type = 0x10121;
        assert!(!b.push_call("basket1"));
    }

    #[test]
    fn move_sets_or_adds_along_the_world_axes() {
        let p = Placement { rotation: kq8_data::objects::rotation([0.0, 0.0, 1.57]), position: [100.0, 200.0, 300.0] };
        // Flags 3: both relative; a turn of 0 keeps the turn.
        let (q, note) = moved_placement(p, 3, [0.0, -200.0, -300.0], [0.0; 3]);
        assert_eq!((q.position, q.rotation, note), ([100.0, 0.0, 0.0], p.rotation, None));
        // Flags 0: both absolute.
        let (q, _) = moved_placement(p, 0, [1.0, 2.0, 3.0], [0.0, 0.0, 0.5]);
        assert_eq!((q.position, q.rotation), ([1.0, 2.0, 3.0], kq8_data::objects::rotation([0.0, 0.0, 0.5])));
        // Flags 2: relative turn about Z adds.
        let (q, _) = moved_placement(p, 2, [1.0, 2.0, 3.0], [0.0, 0.0, 0.43]);
        let want = kq8_data::objects::rotation([0.0, 0.0, 2.0]);
        assert!((0..3).all(|i| (0..3).all(|j| (q.rotation[i][j] - want[i][j]).abs() < 1e-5)));
        // In a script: a scripted object moves at once, Connor by request.
        let mut a = with_object("move $1 3 0 -200 -300\nmove Connor 0 1 2 3 0 0 1.57\nmove nobody 0 1 2 3\n", "x");
        let before = a.world.objects[0].player.base.position;
        a.click("basket1", [0.0, -1000.0, 0.0], 2350.0, None);
        assert_eq!(a.world.objects[0].player.base.position, [before[0], before[1] - 200.0, before[2] - 300.0]);
        assert!(a.world.requests.iter().any(|r| matches!(r, Request::Move { who, flags: 0, .. } if who == "Connor")));
        assert!(a.take_log().join("\n").contains("move: unknown object 'nobody'"));
    }

    #[test]
    fn walk_to_point_and_cue_and_walk_exit_become_requests() {
        use crate::connor_auto::{AutoKind, Cue};
        let mut a = with_object(
            "KQConner::walkTo 190800 230100 $1 2 0\nKQConner::runTo 1 2\npointAndCue 188000 230000 9000 $1 3\nwalkExit\nKQConner::walkTo 5\nKQConner::walkTo 1 2 $1 4\n",
            "x",
        );
        // The helper's start ran the script once already (Init).
        a.world.requests.clear();
        a.click("basket1", [0.0, -1000.0, 0.0], 2350.0, None);
        let autos: Vec<_> = a
            .world
            .requests
            .iter()
            .filter_map(|r| if let Request::ConnorAuto { auto, .. } = r { Some(auto.clone()) } else { None })
            .collect();
        assert_eq!(autos.len(), 4);
        // An object without both cue numbers: a console line, no cue.
        assert_eq!(autos[3].cue, None);
        assert_eq!((autos[0].kind, autos[0].target), (AutoKind::Walk { run: false }, [190800.0, 230100.0]));
        assert_eq!(autos[0].cue, Some(Cue { who: "basket1".into(), c: "2".into(), d: "0".into() }));
        // No object named: no cue.
        assert_eq!((autos[1].kind, autos[1].cue.clone()), (AutoKind::Walk { run: true }, None));
        // pointAndCue: z ignored; a missing data word is 0.
        assert_eq!((autos[2].kind, autos[2].target), (AutoKind::Point, [188000.0, 230000.0]));
        assert_eq!(autos[2].cue.as_ref().map(|c| c.d.as_str()), Some("0"));
        assert!(a.world.requests.iter().any(|r| matches!(r, Request::WalkExit { .. })));
        let log = a.take_log().join("\n");
        assert!(log.contains("usage: KQConner::walkTo x y") && log.contains("must have objName"), "{log}");
    }

    #[test]
    fn set_third_person_flips_the_key_lock_and_hands_off_logs_its_frames() {
        let mut a = with_object("setThirdPerson\nhandsOff 1 2\nsetThirdPerson\nhandsOff 0\n", "x");
        a.take_log();
        a.click("basket1", [0.0, -1000.0, 0.0], 2350.0, None);
        let log = a.take_log().join("\n");
        let locked = log.find("first-person key is now locked").expect(&log);
        let allowed = log.find("first-person key is now allowed").expect(&log);
        assert!(locked < allowed, "{log}");
        assert!(log.contains("at most (2 + 1) / 15 s"), "{log}");
        assert!(log.contains("held movement keys sent again"), "{log}");
    }

    #[test]
    fn first_person_key_obeys_the_input_gates_and_paired_cutscenes_restore_the_view() {
        let mut a = with_object("if test $2 == ConnorAction\n setThirdPerson\nendif\n", "x");
        a.world.camera_world = "Daventry".into();
        a.world.connor_at = Some([0.; 3]);
        a.world.connor_hands_off = true;
        let sounds = a.world.sounds.len();
        assert!(!a.world.first_person_key(false));
        a.world.connor_hands_off = false;
        assert!(!a.world.first_person_key(true));
        assert_eq!(a.world.sounds.len(), sounds + 2);
        assert!(a.world.first_person_key(false));
        a.click("basket1", [0., -1000., 0.], 2350., None);
        let remembered = "Daventry::SetThirdPerson::WasFirstPerson";
        assert_eq!(a.scripts.vars.get(remembered), Some("1"));
        assert!(!a.world.first_person && a.world.first_person_locked);
        assert!(!a.world.first_person_key(false));
        assert_eq!(a.world.sounds.len(), sounds + 2);
        a.click("basket1", [0., -1000., 0.], 2350., None);
        assert_eq!(a.scripts.vars.get(remembered), Some("0"));
        assert!(a.world.first_person && !a.world.first_person_locked);
        assert!(a.world.first_person_key(false));
        assert!(!a.world.first_person);
        a.world.connor_at = None;
        assert!(!a.world.first_person_key(false));
    }

    #[test]
    fn scripted_first_person_pair_and_height_commands_keep_their_independent_state() {
        let mut a = with_items("");
        a.world.connor_at = Some([0.; 3]);
        assert_eq!(a.test_command("setFirstPerson", "t"), Some("0".into()));
        assert!(a.world.first_person && a.world.first_person_locked);
        assert!(a.world.view_flags().scripted_first_person_pair);
        assert_eq!(a.test_command("KQCamera::setHeight2 2000", "t"), Some("0".into()));
        assert_eq!(a.test_command("KQCamera::setHeight 1", "t"), Some("0".into()));
        assert!(matches!(&a.world.requests[..], [Request::CameraHeightAlternate { height, .. }, Request::CameraHeightSelect { alternate: true, .. }] if *height == 2000.));
        let flags = a.world.view_flags();
        a.world.restore_view_flags(flags);
        assert_eq!(a.test_command("setFirstPerson", "t"), Some("0".into()));
        assert!(!a.world.first_person && !a.world.first_person_locked);
        assert!(!a.world.view_flags().scripted_first_person_pair);
        assert_eq!(a.test_command("KQCamera::setHeight 0", "t"), Some("0".into()));
        assert!(matches!(a.world.requests.last(), Some(Request::CameraHeightSelect { alternate: false, .. })));
        assert!(a.world.first_person_key(false));
        assert_eq!(a.test_command("setFirstPerson", "t"), Some("0".into()));
        assert!(a.world.first_person && a.world.first_person_locked && !a.world.scripted_first_person_pair);
        assert_eq!(a.test_command("setFirstPerson", "t"), Some("0".into()));
        assert!(a.world.first_person && !a.world.first_person_locked);
        assert_eq!(a.test_command("setFirstPerson extra", "t"), Some("1".into()));
        assert_eq!(a.test_command("KQCamera::setHeight2 words", "t"), Some("0".into()));
        assert!(matches!(a.world.requests.last(), Some(Request::CameraHeightAlternate { height: 0.0, .. })));
        assert_eq!(a.test_command("KQCamera::setHeight words", "t"), Some("0".into()));
        assert!(matches!(a.world.requests.last(), Some(Request::CameraHeightSelect { alternate: false, .. })));
        let request_count = a.world.requests.len();
        assert_eq!(a.test_command("KQCamera::setHeight2 2000 extra", "t"), Some("1".into()));
        assert_eq!(a.world.requests.len(), request_count);
        a.world.connor_at = None;
        assert_eq!(a.test_command("setFirstPerson", "t"), Some("1".into()));
    }

    #[test]
    fn get_do_mode_answers_empty_hands() {
        // miltrap1.cs: the "no weapon out" branch, not the bow's.
        let script = "if test $2 == ConnorAction
 KQConner::getDoMode
 set M::mode $Console::Return
endif
";
        let mut a = with_object(script, "x");
        a.click("basket1", [0.0, -1000.0, 0.0], 2350.0, None);
        assert_eq!(a.scripts.vars.get("M::mode"), Some("4"));
    }

    #[test]
    fn jump_dir_and_end_jump_answer_from_connors_jump() {
        // miltrap1.cs's two calls (anim-scripts.md rules 28-29).
        let script = "if test $2 == ConnorAction
 KQConner::JumpDir
 set M::dir $Console::Return
 KQConner::endJump
 set M::end $Console::Return
endif
";
        let run = |jump: Option<&'static str>| {
            let mut a = with_object(script, "x");
            a.world.connor_jump = jump;
            a.click("basket1", [0.0, -1000.0, 0.0], 2350.0, None);
            let ends = a.world.requests.iter().filter(|r| matches!(r, Request::EndJump { .. })).count();
            (a.scripts.vars.get("M::dir").map(str::to_string), a.scripts.vars.get("M::end").map(str::to_string), ends, a.take_log().join("\n"))
        };
        let (dir, end, ends, _) = run(Some("backJump"));
        assert_eq!((dir.as_deref(), end.as_deref(), ends), (Some("1"), Some("1"), 1));
        for jump in ["jump", "runJump"] {
            let (dir, end, ends, _) = run(Some(jump));
            assert_eq!((dir.as_deref(), end.as_deref(), ends), (Some("0"), Some("1"), 1), "{jump}");
        }
        // Outside a jump: 0, a console line each, no request.
        let (dir, end, ends, log) = run(None);
        assert_eq!((dir.as_deref(), end.as_deref(), ends), (Some("0"), Some("0"), 0));
        assert!(log.contains("returns 0 if forward, 1 if backward") && log.contains("use when Connor is in the jump state"), "{log}");
    }

    #[test]
    fn camera_shake_requires_five_finite_arguments_and_uses_atof_conversion() {
        use crate::camera_shake::Parameters;
        let mut a=with_object("KQCamera::shake 4 .02 4 .03 5\nKQCamera::shake 0 bad 2 -.6 3\nKQCamera::shake 4 .01 2 .01\nKQCamera::shake NaN .01 2 .01 2\n","x");
        a.world.requests.clear();
        a.click("basket1",[0.0,-1000.0,0.0],2350.0,None);
        let parameters:Vec<_>=a.world.requests.iter().filter_map(|r| match r { Request::CameraShake {parameters,..}=>Some(*parameters),_=>None }).collect();
        assert_eq!(parameters,[Parameters {seconds:4.0,maximum:[0.02,0.03],rate:[4.0,5.0]},
            Parameters {seconds:0.0,maximum:[0.0,-0.6],rate:[2.0,3.0]}]);
        let log=a.take_log().join("\n");
        assert!(log.contains("usage: KQCamera::shake") && log.contains("invalid/nonfinite parameters"));
    }

    #[test]
    fn cam_loc_fly_and_cut_become_requests() {
        // wtrmwalk.cs and wheeltp1.cs lines, and the end roll rule
        // (written `-.6` as in azrieltp.cs, F-5).
        let mut a = with_object(
            "KQCamera::addCamLoc 190000 230000 10600 1\nKQCamera::flyToCamLoc 186960 228000 10000 2\nKQCamera::flyToCamLoc 1 2 3 4 -.6\nKQCamera::flyToCamLoc 1 2 3\nKQCamera::cutToCamLoc 1 2 3 0.25\nKQCamera::addCamLoc 5 6\n",
            "x",
        );
        a.world.requests.clear();
        a.click("basket1", [0.0, -1000.0, 0.0], 2350.0, None);
        let r = &a.world.requests;
        // The click's own turn comes after the script's requests
        // (clicking.md rule 27).
        assert_eq!(r.len(), 6, "{r:?}");
        assert!(matches!(&r[5], Request::ClickTurn { name, .. } if name == "basket1"));
        assert!(matches!(&r[0], Request::CamSpot { spot, newlist: true, .. } if *spot == [190000.0, 230000.0, 10600.0]));
        assert!(matches!(&r[1], Request::CamFly { seconds: Some(s), end_roll: None, .. } if *s == 2.0));
        assert!(matches!(&r[2], Request::CamFly { end_roll: Some(e), .. } if (*e + 0.6).abs() < 1e-6));
        assert!(matches!(&r[3], Request::CamFly { seconds: None, end_roll: None, .. }));
        assert!(matches!(&r[4], Request::CamCut { roll, .. } if *roll == 0.25));
        assert!(a.take_log().join("\n").contains("usage: KQCamera::addCamLoc x y z"));
    }

    #[test]
    fn change_bmp_keeps_the_last_pair_and_normal_drops_it() {
        // characters.md rule 4a; tileshow.cs's lines (batch 2 D-6).
        let mut a = with_object("KQObject::changeBmp tile21 tilea.bmp tileacl.bmp\nKQObject::changeBmp nosuch a.bmp b.bmp\nKQObject::changeBmp tile21\n", "x");
        a.world.known.insert("tile21".into());
        a.click("basket1", [0.0, -1000.0, 0.0], 2350.0, None);
        assert_eq!(a.world.bmp_swaps.get("tile21"), Some(&("tilea.bmp".to_string(), "tileacl.bmp".to_string())));
        let log = a.take_log().join("\n");
        assert!(log.contains("cannot find 'nosuch'") && log.contains("usage: KQObject::changeBmp"), "{log}");
        let mut b = with_object("KQObject::changeBmp tile21 tilea.bmp tileacl.bmp\nKQObject::changeBmp tile21 tilea.bmp tilea.bmp\nKQObject::changeBmp Tile21 Normal\n", "x");
        b.world.known.insert("tile21".into());
        b.click("basket1", [0.0, -1000.0, 0.0], 2350.0, None);
        assert!(b.world.bmp_swaps.is_empty());
    }

    #[test]
    fn set_hidden_on_a_plain_placed_object_overrides_its_file() {
        let mut a = with_object("KQObject::setHidden Table 1\nKQObject::setHidden nosuch 1\n", "x");
        a.world.known.insert("table".into());
        assert!(!a.world.hidden_now("Table", false));
        a.click("basket1", [0.0, -1000.0, 0.0], 2350.0, None);
        assert!(a.world.hidden_now("Table", false));
        assert!(a.take_log().join("\n").contains("setHidden: unknown object 'nosuch'"));
        let mut b = with_object("KQObject::setHidden Table 0\n", "x");
        b.world.known.insert("table".into());
        b.click("basket1", [0.0, -1000.0, 0.0], 2350.0, None);
        assert!(!b.world.hidden_now("Table", true), "a script's 0 wins over hidden=1");
    }

    #[test]
    fn scripted_distance_group_setters_replace_low_16_bits() {
        let mut a = with_object("", "x");
        a.world.known.insert("snowmane".into());
        assert_eq!(a.test_command("KQObject::setGroupsActive3D Snowmane 1097", "t"), Some("0".into()));
        assert_eq!(a.test_command("KQObject::setGroupsActive3DFar snowmane 1088", "t"), Some("0".into()));
        assert_eq!(a.world.group_masks["snowmane"], [Some(1097), Some(1088)]);
        assert_eq!(a.test_command("KQObject::setGroupsActive3D snowmane 65545", "t"), Some("0".into()));
        assert_eq!(a.world.group_masks["snowmane"], [Some(9), Some(1088)]);
        a.test_command("KQObject::setGroupsActive3DFar snowmane -1", "t");
        assert_eq!(a.world.group_masks["snowmane"], [Some(9), Some(u16::MAX)]);
        a.test_command("KQObject::setGroupsActive3DFar snowmane nonsense", "t");
        assert_eq!(a.world.group_masks["snowmane"], [Some(9), Some(0)]);
        a.test_command("KQObject::setGroupsActive3D nobody 20", "t");
        a.test_command("KQObject::setGroupsActive3D snowmane", "t");
        assert_eq!(a.world.group_masks.len(), 1);
        assert!(a.take_log().join("\n").contains("usage: KQObject::setGroupsActive3D"));
    }

    #[test]
    fn load_kq_while_playing_brings_a_prepared_copy_in_once() {
        let mut a = with_object("loadKQ waterfa2.kq\nloadKQ waterfa2.kq\nloadKQ other.kq\nloadKQ x.kq name 1 2 3\n", "x");
        a.set_dormant([("WATERFA2.KQ".to_string(), "waterfall2".to_string(), None)]);
        a.click("basket1", [0.0, -1000.0, 0.0], 2350.0, None);
        let loads: Vec<&Request> = a.world.requests.iter().filter(|r| matches!(r, Request::Load { .. })).collect();
        assert_eq!(loads.len(), 1);
        assert!(a.world.known.contains("waterfall2"));
        assert_eq!(a.world.came_in_files(), vec!["waterfa2.kq".to_string()]);
        let log = a.take_log().join("\n");
        assert!(log.contains("loadKQ waterfa2.kq: no copy prepared") && log.contains("loadKQ other.kq: no copy prepared") && log.contains("a name or position while playing"), "{log}");
    }

    #[test]
    fn only_objects_whose_movement_place_or_collision_changed_are_kept() {
        // K-1 (world-change.md rule 12), as `bricks.cs`: a move and a
        // collision type change; then a new movement.
        let mut a = with_object("if test $2 == ConnorAction
 move $1 3 0 -200 -300
 KQObject::collisionType $1 -32
endif
", "x");
        assert!(a.world.kept_states().is_empty(), "nothing changed yet");
        let start = a.world.objects[0].player.base.position;
        let movement = a.world.objects[0].player.movement_name().to_string();
        a.click("basket1", [0.0, -1000.0, 0.0], 2350.0, None);
        let kept = a.world.kept_states();
        assert_eq!(kept.len(), 1, "{kept:?}");
        assert_eq!(kept[0].name, "basket1");
        assert_eq!(kept[0].placement.position, [start[0], start[1] - 200.0, start[2] - 300.0]);
        assert_eq!(kept[0].collision_type, Some(1));
        assert_eq!(kept[0].movement, movement, "same movement: kept for its place");
        a.world.objects[0].player.start("open");
        a.world.objects[0].player.phase = 0.5;
        let kept = a.world.kept_states();
        assert_eq!((kept[0].movement.as_str(), kept[0].phase), ("open", 0.5));
        // Deleted: not kept.
        a.world.objects[0].gone = true;
        assert!(a.world.kept_states().is_empty());
    }

    #[test]
    fn a_move_event_to_an_object_moves_it_with_the_move_flags() {
        // objects.md "Loops that move the whole object" rule 3 (D-1): flags
        // 1 add the position, the 8th number is ignored; 0 places it.
        let mut a = with_object("if test $2 == ConnorAction
 sendEvent 0 $1 KQMoveEvent 3 0 0 -2.5 0 0 0 9
 sendEvent 0 $1 KQMoveEvent 1 10 0 0 0 0 0 0
endif
", "x");
        let start = a.world.objects[0].player.base.position;
        a.click("basket1", [0.0, -1000.0, 0.0], 2350.0, None);
        a.update();
        let moved = a.world.objects[0].player.base.position;
        assert_eq!(moved, [start[0] + 10.0, start[1], start[2] - 2.5], "{:?}", a.take_log());
        // From its own cue, a relative move is not applied (Q176 stand-in).
        a.world.queue.send(a.world.now(), 0.0, "basket1", "KQMoveEvent", &["3".into(), "0".into(), "0".into(), "5".into()], "a cue of basket1");
        a.update();
        assert_eq!(a.world.objects[0].player.base.position[2], start[2] - 2.5);
        assert!(a.take_log().join("\n").contains("not applied, our loops leave no leftover"));
    }

    #[test]
    fn batch_2_small_commands() {
        // D-7: fighting.md rule 23 (the tower's lines), camera.md
        // setCamRelConner, object-lighting.md rule 37.
        let mut a = with_object("", "x");
        a.test_command("KQMonster::setReactPercent Connor 0.21", "t");
        a.test_command("KQMonster::setSpecialReact Connor reactback 0.48", "t");
        assert_eq!(a.world.connor_react, (Some(0.21), Some(("reactback".to_string(), 0.48))));
        a.test_command("KQMonster::setReactPercent Connor -1", "t");
        a.test_command("KQMonster::setSpecialReact Connor none -1", "t");
        assert_eq!(a.world.connor_react, (None, None), "back to his own 0.5");
        for clear in ["none", "null"] {
            a.test_command("KQMonster::setSpecialReact Connor reactback 0.48", "t");
            assert_eq!(a.test_command(&format!("KQMonster::setSpecialReact Connor {clear}"), "t").as_deref(), Some("0"));
            assert_eq!(a.world.connor_react.1, None, "clearing needs no percent (towSklTp.cs Off)");
        }
        assert_eq!(a.test_command("KQMonster::setSpecialReact Connor reactback", "t").as_deref(), Some("1"), "a short line is refused");
        a.world.connor_at = Some([1000.0, 2000.0, 300.0]);
        a.world.connor_heading = 0.0;
        a.test_command("KQCamera::setCamRelConner 1500 0", "t");
        let vars = std::mem::take(&mut a.world.vars_out);
        assert_eq!(vars, vec![("KQCamera::newLoc".to_string(), "1000 500 300".to_string()), ("KQCamera::pointAt".to_string(), "1000 2000 300".to_string())]);
        a.test_command("KQObject::lightOnFire basket1 1", "t");
        assert!(a.world.on_fire.contains("basket1"));
        a.test_command("KQObject::lightOnFire basket1 0", "t");
        assert!(a.world.on_fire.is_empty());
    }

    #[test]
    fn a_copy_brought_in_then_deleted_is_not_kept_with_the_world() {
        // world-change.md rule 12: deleted objects are not in the kept world.
        let mut a = with_object("loadKQ waterfa2.kq
loadKQ watrfsn2.kq
deleteObject waterfall2
", "x");
        a.set_dormant([
            ("waterfa2.kq".to_string(), "waterfall2".to_string(), None),
            ("watrfsn2.kq".to_string(), "Waterfall2Sound".to_string(), None),
        ]);
        a.click("basket1", [0.0, -1000.0, 0.0], 2350.0, None);
        assert_eq!(a.world.came_in_files(), vec!["watrfsn2.kq".to_string()]);
    }

    #[test]
    fn an_event_to_an_object_still_coming_in_waits_for_it() {
        // objects.md "Where a world's objects come from" rule 6: the object
        // is in the world at once; ours is handed over after the update, so
        // `sendEvent 0` on the next line (the Wizard's `Map1`) is held.
        let mut a = with_object("loadKQ magicmap.kq\nsendEvent 0 magicmap KQAnimPlayEvent open\n", "x");
        a.set_dormant([("MAGICMAP.KQ".to_string(), "magicmap".to_string(), None)]);
        a.click("basket1", [0.0, -1000.0, 0.0], 2350.0, None);
        a.update();
        let log = a.take_log().join("\n");
        assert!(log.contains("KQAnimPlayEvent open to magicmap") && log.contains("held until then"), "{log}");
        a.add_anims([AnimObject { player: crate::named_anim::tests::still_then_open("magicmap"), script: None, gone: false, character: None, translucency: None }]);
        a.loaded("magicmap");
        let log = a.take_log().join("\n");
        assert!(log.contains("handed over now") && log.contains("KQAnimPlayEvent open to object magicmap"), "{log}");
        a.loaded("magicmap");
        assert!(!a.take_log().join("\n").contains("handed over now"), "once");
    }

    #[test]
    fn a_character_loaded_while_playing_gets_init_then_and_can_be_clicked() {
        // Daventry's raven `Ravens` (`stngrl.cs`: loadKQ ravensrh.kq): its
        // click box is made at the start, off: no Init at the start, no
        // click; the load switches it on.
        let mut a = with_object("if test $2 == ConnorAction\n loadKQ rav.kq\nendif\n", "x");
        a.world.sources.insert("rav.cs".into(), b"if test $2 == Init\n set R::init $1\nelse if test $2 == ConnorAction\n set R::clicked $1\nendif\nendif\n".to_vec());
        let mut rav = Clickable::plain("Ravens", "KQMonster", [-100.0; 3], [100.0; 3], Placement::at([0.0, 500.0, 0.0]), 0xC022);
        rav.script = Some("rav.cs".into());
        rav.gone = true;
        a.world.clickables.push(rav);
        a.set_dormant([("rav.kq".to_string(), "Ravens".to_string(), Some("rav.cs".to_string()))]);
        a.start();
        assert_eq!(a.scripts.vars.get("R::init"), None, "no Init before the load");
        a.click("Ravens", [0.0, 0.0, 0.0], 2350.0, None);
        assert_eq!(a.scripts.vars.get("R::clicked"), None, "not clickable before the load");
        a.click("basket1", [0.0, -1000.0, 0.0], 2350.0, None);
        a.update();
        assert_eq!(a.scripts.vars.get("R::init"), Some("Ravens"));
        a.click("Ravens", [0.0, 0.0, 0.0], 2350.0, None);
        assert_eq!(a.scripts.vars.get("R::clicked"), Some("Ravens"));
    }

    #[test]
    fn load_kq_while_playing_calls_init_at_once_and_refuses_a_name_in_use() {
        // objects.md "Where a world's objects come from" rule 6 (Q90 b, d).
        let mut a = with_object("loadKQ new.kq\nset T::after $W::init\nloadKQ dup.kq\n", "x");
        a.world.sources.insert("new.cs".into(), b"if test $2 == Init\n set W::init $1\nendif\n".to_vec());
        a.world.sources.insert("again.cs".into(), b"loadKQ dup.kq\n".to_vec());
        a.set_dormant([
            ("new.kq".to_string(), "newthing".to_string(), Some("new.cs".to_string())),
            ("dup.kq".to_string(), "basket1".to_string(), None),
        ]);
        a.world.known.insert("basket1".into());
        a.click("basket1", [0.0, -1000.0, 0.0], 2350.0, None);
        // Init ran during the loadKQ line, before the next line.
        assert_eq!(a.scripts.vars.get("T::after"), Some("newthing"));
        let log = a.take_log().join("\n");
        assert!(log.contains("ERROR loadKQ dup.kq: a live object already has that name (basket1)"), "{log}");
        assert!(!a.world.requests.iter().any(|r| matches!(r, Request::Load { name, .. } if name == "basket1")));
        // Deleted in the same event: still refused; free in the next one.
        let mut b = with_object("if test $2 == ConnorAction\n deleteObject basket1\n loadKQ dup.kq\nendif\n", "x");
        b.world.sources.insert("again.cs".into(), b"loadKQ dup.kq\n".to_vec());
        b.set_dormant([("dup.kq".to_string(), "basket1".to_string(), None)]);
        b.world.known.insert("basket1".into());
        b.click("basket1", [0.0, -1000.0, 0.0], 2350.0, None);
        assert!(b.take_log().join("\n").contains("deleted in this same event"));
        b.scripts.call("again.cs", &[], &mut b.world);
        assert!(b.world.requests.iter().any(|r| matches!(r, Request::Load { name, .. } if name == "basket1")));
    }

    /// A made-up script in the style of `fishies.cs` (not a copy).
    const FISH: &str = "if test $2 == Init\n set F::init $1\nendif\nif test $2 == ConnorAction\n if test $F::full == true\n  set F::full false\n  sendEvent 1.0 $1 KQCueEvent 1 0\n  deleteObject $1\n  KQSound::play eat.aud\n  sendEvent 0 Connor KQStatsChangeRequestEvent 2 0 0 0 0\n endif\nendif\n";

    fn with_clickables(script: Option<&str>) -> Active {
        let mut fish = Clickable::plain("fishies.01", "KQAnimObject", [-200.0, -200.0, 0.0], [200.0, 200.0, 300.0], Placement::at([0.0; 3]), 33);
        fish.script = script.map(|_| "fish.cs".to_string());
        let sources = [("fish.cs".to_string(), FISH.as_bytes().to_vec())];
        let mut v = Vars::default();
        v.set("F::full", "true".into());
        let mut a = Active::new(v, vec![], vec![fish], ["Connor".to_string()], sources);
        a.start();
        a
    }

    /// `prscbolt.kq` with `scbolt.kqs`'s `BOUNDS.KQ` box (data).
    fn scbolt() -> kq8_data::characters::ProjectileKeys {
        let mut p = kq8_data::characters::ProjectileKeys::from_section(&kq8_data::kq_text::parse(b"[Arrow]\nclassType=KQProjectile\nshapeName=scbolt.kqs\nvelocity=8000\nmaxDistance=18000\nmeshName=arrow\n")[0]).unwrap();
        p.bounds = Some(([-50.0, 0.0, 0.0], [50.0, 470.0, 50.0]));
        p
    }

    /// One bolt update, with the flat ground at 100.
    fn fly(a: &mut Active) {
        a.world.bolts_step(&FlatGround, &[], &[]);
    }

    #[test]
    fn weeper_bolt_obeys_special_then_drains_twelve_hp_before_a_fresh_attack_delay() {
        let file = b"[beam]\nclassType=KQWeepBolt\nvelocity=8000\ncolliderMask=13\nduration=3\nsuckFile=beam.kq\nsuckEnd=end.kq\nsuckSound=drain.aud\nfireAnim=suck\nhurtAnim=magicReact\ndoneAnim=suckstop\nshootOffset=1400\nhitOffset=1000\n";
        let p = kq8_data::characters::ProjectileKeys::from_section(&kq8_data::kq_text::parse(file)[0]).unwrap();
        let from = [0., 0., 900.];
        let to = [0., -1500., 900.];
        let mut a = fighter();
        a.set_connor_stats(ConnorStats { stats: Stats([25, 0, 0, 999, 0]), level: 3 });
        a.world.connor_at = Some([0., -1500., 100.]);
        let model = &a.world.anims[0].player;
        let template = Template {
            name: "link".into(), script: None, placement: model.base,
            kind: TemplateKind::Anim(Box::new(model.clone()), None), dithered: 0, class: "KQAnimObject".into(),
        };
        a.world.set_templates([("beam.kq".into(), template.clone()), ("end.kq".into(), template)]);
        let shoot = |a: &mut Active| {
            a.world.launch_bolt("gob", "beam.kq", &p, from, to, 150, "weeper test");
            for _ in 0..4 {
                fly(a);
                if a.world.bolts.is_empty() { break; }
            }
            assert!(a.world.bolts.is_empty());
        };
        a.world.connor_state = Some(crate::character::state_number::SPECIAL);
        shoot(&mut a);
        assert!(a.world.weeper_drains.is_empty());
        a.world.connor_state = None;
        shoot(&mut a);
        assert_eq!(a.world.weeper_drains.len(), 1);
        let links = a.world.weeper_links.clone();
        assert_eq!(links.len(), 8);
        assert!(links.iter().all(|i| !a.world.anims[*i].gone));
        assert_eq!(a.world.anims[0].player.movement_name(), "suck");
        assert!(a.world.requests.iter().any(|r| matches!(r, Request::ConnorSpecial { items, .. } if items == "magicReact")));
        for tick in 1..=45 {
            a.world.updates += 1;
            fly(&mut a);
            assert_eq!(a.world.connor_stats.unwrap().stats.0[0], 25 - (tick * 4 / 15), "tick {tick}");
        }
        assert!(a.world.weeper_drains.is_empty());
        assert!(links.iter().all(|i| a.world.anims[*i].gone));
        assert!(a.world.gone_names().iter().all(|name| !name.starts_with("weep")));
        assert!(a.world.requests.iter().any(|r| matches!(r, Request::ConnorWait { .. })));
        assert_eq!(a.world.anims[0].player.movement_name(), "suckstop");
        let fight = a.world.anims[0].character.as_ref().unwrap().fight.as_ref().unwrap();
        assert_eq!(fight.attack_time, a.world.now() + f64::from(fight.settings.attack_delay));
        shoot(&mut a);
        assert_eq!(a.world.weeper_links, links);
        assert!(links.iter().all(|i| !a.world.anims[*i].gone));
    }

    #[test]
    fn tower_greets_connor_as_he_gets_off_the_rope_and_the_camera_flight_starts_the_fight() {
        use crate::character::state_number::{MOVE, ROPE, WAIT};
        let mut a = fighter();
        let name = a.world.anims[0].player.name.clone();
        let c = a.world.anims[0].character.as_deref_mut().unwrap();
        c.tower = Some(crate::tower_skeleton::Tower::new(kq8_data::characters::TowerKeys { real_alarm: 5000., react_pause: 1.2, stun_pause: 1.5, move_time: 0. }));
        c.ai.as_mut().unwrap().settings.alarm_radius = 0.;
        a.world.connor_at = Some([0., -2500., 100.]);
        a.world.camera_at = Some([10., 20., 30.]);
        a.world.first_person = true;
        // Its trap makes it listen while he already hangs on the rope.
        a.world.connor_state = Some(ROPE);
        a.world.observe_connor_state();
        a.world.change_state_watch(&name, "Connor", true, "test");
        a.update();
        let told = |a: &Active, text: &str| a.world.fight_log.iter().filter(|l| l.contains(text)).count();
        let radius = |a: &Active| a.world.anims[0].character.as_ref().unwrap().ai.as_ref().unwrap().settings.alarm_radius;
        assert_eq!(told(&a, "tower greeting"), 0, "not while he climbs");
        a.world.requests.clear();
        a.world.connor_state = Some(WAIT);
        a.update();
        assert_eq!(told(&a, "tower greeting"), 1);
        assert!(!a.world.first_person && a.world.rope_first_person_lock);
        assert!(matches!(&a.world.requests[..], [Request::HandsOff { on: true, .. }, Request::CamSpot { newlist: true, .. }, Request::CamCut { .. }]), "{:?}", a.world.requests);
        assert_eq!(radius(&a), 0.);

        a.world.requests.clear();
        assert!(a.world.tower_speech_ended(&name, kq8_data::msg::Tuple::new(2000, 16, 0, 18, 1)));
        assert!(matches!(&a.world.requests[..], [Request::CamSpot { spot, .. }, Request::CamFly { seconds: None, .. }] if *spot == [10., 20., 30.]), "{:?}", a.world.requests);
        for _ in 0..5 { a.update(); }
        assert_eq!(radius(&a), 0., "not before the camera is back");
        a.world.camera_flight_ended();
        a.update();
        assert_eq!(radius(&a), 5000.);
        assert!(a.world.first_person && !a.world.rope_first_person_lock);
        assert!(a.world.requests.iter().any(|r| matches!(r, Request::HandsOff { on: false, .. })));
        assert_eq!(told(&a, "tower line 2000 16 0 98 1"), 0, "only when the Invisible potion runs");

        for state in [MOVE, ROPE, WAIT] { a.world.connor_state = Some(state); a.update(); }
        assert_eq!(told(&a, "tower greeting:"), 1, "once only");

        // The slot does not hold the radius: a load must give it back.
        let saved = a.world.saved_placed_characters_for_disk_save();
        let saved: Vec<SavedPlacedCharacter> = serde_json::from_value(serde_json::to_value(saved).unwrap()).unwrap();
        a.world.anims[0].character.as_deref_mut().unwrap().ai.as_mut().unwrap().settings.alarm_radius = 0.;
        a.world.restore_placed_characters(&saved);
        assert_eq!(radius(&a), 5000.);
    }

    #[test]
    fn tower_waits_at_a_drop_and_holds_its_attack_while_connor_is_on_the_rope() {
        struct Ledge;
        impl crate::connor_mover::GroundLookup for Ledge {
            fn ground(&self, _: f32, y: f32) -> Option<(f32, [f32; 3])> {
                Some((if y < -500. { -3000. } else { 100. }, [0., 0., 1.]))
            }
        }
        let mut a = fighter();
        let enemy = &mut a.world.anims[0];
        let c = enemy.character.as_mut().unwrap();
        c.tower = Some(crate::tower_skeleton::Tower::new(kq8_data::characters::TowerKeys { real_alarm: 5000., react_pause: 1.2, stun_pause: 1.5, move_time: 0. }));
        c.set_state(&mut enemy.player, "Wait", &[], 0.);
        enemy.player.start("stop");
        let ai = c.ai.as_mut().unwrap();
        ai.active = true;
        ai.alarmed = true;
        ai.sees = true;
        ai.settings.can_always_see = true;
        ai.settings.attack_dist = 1000.;
        a.world.connor_at = Some([0., -2500., 100.]);
        a.world.characters_ai(&Ledge, &[], &[]);
        assert_eq!(a.world.anims[0].character.as_ref().unwrap().state, crate::character::State::Wait);
        a.world.connor_roping = true;
        a.world.connor_at = Some([0., -700., 100.]);
        a.world.characters_ai(&Ledge, &[], &[]);
        assert_ne!(a.world.anims[0].player.movement_name().to_lowercase(), "attack");
        a.world.connor_roping = false;
        a.world.characters_ai(&Ledge, &[], &[]);
        assert_eq!(a.world.anims[0].player.movement_name().to_lowercase(), "attack");
    }

    #[test]
    fn tower_stagger_recovers_on_solid_ground_with_its_state_specific_pause() {
        for (state, pause) in [(crate::character::State::Wait, 2.), (crate::character::State::Move, 1.2)] {
            let mut a = fighter();
            let enemy = &mut a.world.anims[0];
            let c = enemy.character.as_mut().unwrap();
            c.tower = Some(crate::tower_skeleton::Tower::new(kq8_data::characters::TowerKeys { real_alarm: 5000., react_pause: 1.2, stun_pause: 1.5, move_time: 0. }));
            c.state = state;
            c.started = true;
            c.fight.as_mut().unwrap().flinching = Some("reactback".into());
            enemy.player.movements.push(crate::named_anim::tests::movement("reactback", 0., 1., false, false, vec![]));
            enemy.player.start("reactback");
            a.world.connor_at = Some([0., -15_000., 100.]);
            // Finish the authored flinch as a character update, then let
            // the tower test the floor behind before returning to Wait.
            for _ in 0..25 {
                a.update();
                a.world.characters_ai(&FlatGround, &[], &[]);
                if a.world.anims[0].character.as_ref().unwrap().fight.as_ref().unwrap().flinching.is_none() { break; }
            }
            let c = a.world.anims[0].character.as_ref().unwrap();
            let t = c.tower.as_ref().unwrap();
            assert_eq!(c.state, crate::character::State::Wait);
            assert_eq!(t.flinch_pause, pause);
            assert!((t.move_time - a.world.now() - 1.5).abs() < 0.001);
        }
    }

    #[test]
    fn tower_fall_checkpoint_restores_controller_and_accepts_old_slots() {
        use crate::character::state_number;
        let keys = kq8_data::characters::TowerKeys { real_alarm: 5000., react_pause: 1.2, stun_pause: 1.5, move_time: 0. };
        let mut a = fighter();
        let name = a.world.anims[0].player.name.clone();
        a.world.simulation_time = 10.0;
        a.world.anims[0].character.as_deref_mut().unwrap().tower = Some(crate::tower_skeleton::Tower::new(keys));
        a.world.tower_notified(&name, &["Connor".into(), state_number::ROPE.to_string(), state_number::WAIT.to_string()]);
        a.world.tower_fall_start(0);
        {
            let tower = a.world.anims[0].character.as_deref_mut().unwrap().tower.as_mut().unwrap();
            tower.move_time = 14.0;
            tower.time_to_run = 12.0;
            tower.stagger_ended = true;
            tower.flinch_pause = 1.2;
        }
        let value = serde_json::to_value(a.world.saved_placed_characters_for_disk_save()).unwrap();
        assert!(value[0]["character"]["tower"]["fall"].is_object());
        assert_eq!(value[0]["character"]["tower"]["move_due"], 4.0);
        let records: Vec<SavedPlacedCharacter> = serde_json::from_value(value.clone()).unwrap();

        let mut restored = fighter();
        restored.world.simulation_time = 2.0;
        restored.world.anims[0].character.as_deref_mut().unwrap().tower = Some(crate::tower_skeleton::Tower::new(keys));
        restored.world.restore_placed_characters(&records);
        let tower = restored.world.anims[0].character.as_deref().unwrap().tower.as_ref().unwrap();
        assert_eq!((tower.move_time, tower.time_to_run, tower.flinch_pause), (6.0, 4.0, 1.2));
        assert!(tower.stagger_ended);
        restored.world.tower_notified(&name, &["Connor".into(), state_number::ROPE.to_string(), state_number::WAIT.to_string()]);
        assert!(!restored.world.fight_log.iter().any(|line| line.contains("tower line 2000 16 0 18 1")), "the greeting must not repeat");
        assert!(restored.world.tower_cue(&name, Some(&"50".into())));
        assert!(restored.world.fight_log.iter().any(|line| line.contains("tower line 2000 16 12 22 2")), "the saved fall must continue to its second scream");

        let mut old = value;
        old[0]["character"].as_object_mut().unwrap().remove("tower");
        let old: Vec<SavedPlacedCharacter> = serde_json::from_value(old).unwrap();
        let mut legacy = fighter();
        legacy.world.anims[0].character.as_deref_mut().unwrap().tower = Some(crate::tower_skeleton::Tower::new(keys));
        legacy.world.restore_placed_characters(&old);
        let tower = legacy.world.anims[0].character.as_deref().unwrap().tower.as_ref().unwrap();
        assert_eq!((tower.move_time, tower.time_to_run), (0.0, 5.0));
        assert!(!legacy.world.tower_cue(&name, Some(&"50".into())));
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn original_dead_city_add_creates_a_live_rat_and_handles_short_form() {
        use kq8_data::characters::{CharacterKeys, MonsterTypes};
        let game = kq8_data::GameDir::open(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
        let volume = kq8_data::VolArchive::open(&game.volume_path("DeadCity", "kq").unwrap()).unwrap();
        let read = |name: &str| std::fs::read(game.find(name).unwrap()).unwrap();
        let types = MonsterTypes::parse(&read("GAME/Kq/Monstats.mtl")).0;
        let kind = types.find("rat").unwrap().0.clone();
        let file = volume.unpack(volume.find(&kind.file).unwrap()).unwrap().data;
        let keys = CharacterKeys::from_section(&kq8_data::kq_text::parse(&file)[0]).unwrap();
        let script = volume.unpack(volume.find("ratkarma.cs").unwrap()).unwrap().data;
        let source = String::from_utf8_lossy(&script);
        let add = source.lines().map(str::trim).find(|line| line.starts_with("KQMonster::add rat1 ")).unwrap();
        // One original-data fixture covers Easy, Hard and the world-entry
        // switch without reloading the Dead City archive for each case.
        let mut scaled = fighter();
        let scaled_actor = scaled.world.anims[0].clone();
        scaled.world.set_monster_templates([("rat".into(), MonsterTemplate {
            actor: scaled_actor.clone(), keys: keys.clone(), kind: kind.clone(), combat_scaled: true,
        })]);
        for (name, factor, expected) in [
            ("easyRat", 0.66, [1, 1, 1, 2, 1]),
            ("hardRat", 1.5, [10, 10, 10, 2, 1]),
        ] {
            scaled.world.combat_level = factor;
            assert_eq!(scaled.test_command(&format!("KQMonster::add {name} rat"), "difficulty").as_deref(), Some("0"));
            let found = scaled.world.anims.iter().find(|a| a.player.name == name).unwrap();
            assert_eq!(found.character.as_deref().unwrap().fight.as_ref().unwrap().stats.0, expected,
                "{name}: the GOG rat's 5/5/5 stats need two separate cuts; protection and experience stay fixed");
        }
        scaled.world.set_monster_templates([("rat".into(), MonsterTemplate {
            actor: scaled_actor, keys: keys.clone(), kind: kind.clone(), combat_scaled: false,
        })]);
        scaled.world.combat_level = 0.66;
        assert_eq!(scaled.test_command("KQMonster::add offRat rat", "difficulty").as_deref(), Some("0"));
        let off = scaled.world.anims.iter().find(|a| a.player.name == "offRat").unwrap();
        assert_eq!(off.character.as_deref().unwrap().fight.as_ref().unwrap().stats.0, [3, 3, 3, 2, 1],
            "with applyCombatLevel off, only the command's scale runs");
        let mut a = fighter();
        let actor = a.world.anims[0].clone();
        a.world.set_monster_templates([("rat".into(), MonsterTemplate { actor: actor.clone(), keys: keys.clone(), kind: kind.clone(), combat_scaled: false })]);
        a.world.heights = Some(Box::new(|_, _, floor| floor.then_some(100.0)));
        assert_eq!(a.test_command(add, "ratkarma.cs").as_deref(), Some("0"));
        let rat = a.world.anims.iter().find(|a| a.player.name == "rat1").unwrap();
        let c = rat.character.as_deref().unwrap();
        assert_eq!(rat.player.base.position, [1000.0, 1000.0, 100.0]);
        assert_eq!(c.ai.as_ref().unwrap().home, [1000.0, 1000.0, 100.0]);
        assert!(!c.ai.as_ref().unwrap().settings.wanders, "the original line's patrol text is dependents, not movement");
        assert_eq!(c.fight.as_ref().unwrap().stats.0[0], 5);
        assert_eq!(c.mover.as_ref().unwrap().position, rat.player.base.position);
        assert!(a.world.requests.iter().any(|r| matches!(r, Request::Spawn { name, .. } if name == "rat1")));
        a.world.hit_character(1, "Connor", 5, crate::fight::HitKind::Normal);
        assert!(a.world.anims[1].character.as_ref().unwrap().fight.as_ref().unwrap().stats.0[0] < 5,
            "the new actor must receive combat damage");
        a.world.updates = 135;
        a.world.simulation_time = 9.0;
        let rat = &mut a.world.anims[1];
        rat.player.base.position = [1200., 1300., 100.];
        rat.player.phase = 0.37;
        let c = rat.character.as_deref_mut().unwrap();
        c.mover.as_deref_mut().unwrap().position = rat.player.base.position;
        c.ai.as_mut().unwrap().alarmed = true;
        c.ai.as_mut().unwrap().chase_until = 14.0;
        c.fight.as_mut().unwrap().attack_time = crate::fight::NEVER;
        let saved = a.world.saved_spawned_monsters();
        assert_eq!(saved.len(), 1);
        let bytes = serde_json::to_vec(&saved).unwrap();
        let saved: Vec<SavedMonster> = serde_json::from_slice(&bytes).unwrap();
        let mut loaded = fighter();
        loaded.world.set_monster_templates([("rat".into(), MonsterTemplate { actor, keys, kind, combat_scaled: false })]);
        loaded.world.restore_spawned_monsters(&saved);
        let restored = &loaded.world.anims[loaded.world.character_index("rat1").unwrap()];
        let c = restored.character.as_deref().unwrap();
        assert_eq!(restored.player.base.position, [1200., 1300., 100.]);
        assert_eq!(restored.player.phase, 0.37);
        assert_eq!(c.mover.as_ref().unwrap().position, restored.player.base.position);
        assert!(c.ai.as_ref().unwrap().alarmed);
        assert_eq!(c.ai.as_ref().unwrap().chase_until, 5.0);
        assert!(c.fight.as_ref().unwrap().stats.0[0] < 5);
        assert_eq!(c.fight.as_ref().unwrap().attack_time, crate::fight::NEVER);
        assert!(loaded.world.active_list.contains(&"rat1".to_string()));
        assert!(loaded.world.requests.iter().any(|r| matches!(r, Request::Spawn { name, placement, .. } if name == "rat1" && placement.position == [1200., 1300., 100.])));
        assert_eq!(a.test_command("KQMonster::add simple rat", "short").as_deref(), Some("0"));
        assert!(a.world.anims.iter().any(|a| a.player.name == "simple" && a.character.is_some()));
        assert_eq!(a.test_command("KQMonster::add none missingtype", "unknown").as_deref(), Some("1"));
        assert!(!a.world.anims.iter().any(|a| a.player.name == "none"));
        assert_eq!(a.test_command("deleteObject rat1", "delete").as_deref(), Some("0"));
        assert!(a.world.is_deleted("rat1"));
        assert!(a.world.saved_spawned_monsters().iter().all(|m| m.command[0] != "rat1"));
        ScriptHost::event_done(&mut a.world);
        assert_eq!(a.test_command(add, "ratkarma.cs again").as_deref(), Some("0"));
        assert!(!a.world.is_deleted("rat1"));
        assert_eq!(a.world.character_index("rat1"), Some(3), "the replacement is live after the old actor was deleted");
    }

    #[test]
    #[ignore = "requires KQ8_GAME_DIR pointing to the GOG installation"]
    fn dead_city_monster_list_equips_the_weeper_and_its_shot_drains_connor() {
        use kq8_data::characters::{CharacterKeys, FightSettings, MonsterList, MonsterTypes, ProjectileKeys};
        let game = kq8_data::GameDir::open(std::env::var_os("KQ8_GAME_DIR").expect("set KQ8_GAME_DIR")).unwrap();
        let volume = kq8_data::VolArchive::open(&game.volume_path("DeadCity", "kq").unwrap()).unwrap();
        let sections = |name: &str| kq8_data::kq_text::parse(&volume.unpack(volume.find(name).unwrap()).unwrap().data);
        let read = |name: &str| std::fs::read(game.find(name).unwrap()).unwrap();
        let list = MonsterList::from_section(&sections("monsters.kq")[0]).0;
        let line = list.lines.iter().find(|l| l.name.eq_ignore_ascii_case("weeper14")).unwrap();
        let types = MonsterTypes::parse(&read("GAME/Kq/Monstats.mtl")).0;
        let (kind, _) = types.find(&line.type_name).unwrap();
        let keys = CharacterKeys::from_section(&sections(&kind.file)[0]).unwrap();
        let items = kq8_data::items::ItemTypes::parse(&read("GAME/Kq/Invinfo.itl")).0;
        let settings = FightSettings::from_line(&keys, line, kind, &items);
        let file = settings.projectile.as_ref().unwrap().to_ascii_lowercase();
        assert_eq!(file, "prweeper.kq");
        assert_eq!(settings.shoot_fallback, [0., 0., 1500.]);
        let mut p = ProjectileKeys::from_section(&sections(&file)[0]).unwrap();
        let boxes = kq8_data::bounds::BoundingBoxes::parse(&read("GAME/patch/BOUNDS.KQ")).0;
        p.bounds = boxes.lookup(p.shape.as_deref().unwrap()).map(|e| (e.min, e.max));
        let drain = p.drain.as_ref().unwrap();
        assert_eq!((drain.duration, drain.shoot_height, drain.hit_height), (3., 1400., 1000.));
        for link in [&drain.segment, &drain.end] {
            assert_eq!(sections(link)[0].get("classType").unwrap(), "KQAnimObject");
        }
        assert!(kq8_data::aud::find(&game, "DeadCity", &drain.sound).is_some());

        let mut a = fighter();
        a.world.projectiles.insert(file, p);
        let enemy = &mut a.world.anims[0];
        enemy.player.name.clone_from(&line.name);
        let c = enemy.character.as_mut().unwrap();
        c.ai.as_mut().unwrap().alarmed = true;
        c.fight = Some(crate::fight::Fight::new(settings));
        enemy.player.start("attack");
        a.set_connor_stats(ConnorStats { stats: Stats([30, 0, 0, 0, 0]), level: 3 });
        a.world.connor_at = Some([0., -1800., 100.]);
        a.world.character_do(0);
        assert_eq!(a.world.bolts[0].position[2], 1600.);
        for _ in 0..60 { a.world.updates += 1; fly(&mut a); }
        assert!(a.world.bolts.is_empty() && a.world.weeper_drains.is_empty());
        assert_eq!(a.world.connor_stats.unwrap().stats.0[0], 18);
        assert!(a.world.fight_log.iter().any(|l| l.contains("ends drain after 12 pulses; suckstop")));
    }

    #[test]
    fn a_rock_from_the_bar_can_trigger_a_puzzle_throw_land_and_be_picked_up() {
        use crate::connor_inventory::{bar_click, BarResult};
        let mut a = active("if test $4 == INVITEM_Rock\n KQMonster::setState Connor ThrowRock\nendif\n", &[]);
        a.world.doors[0].accepts_inventory = Some("Rock".into());
        a.world.items = crate::item::tests::items();
        let t = &mut a.world.items.types.types[0];
        t.name = "INVITEM_Rock".into();
        t.category = "Rock".into();
        t.cursor = Some("rock-cursor".into());
        t.extra = Some("prrock.kq".into());
        t.stats = [0; 5];
        a.world.sources.insert("land.cs".into(), b"if test $2 == Die\n getLoc $1\n set impact $KQObject::loc\n KQMonster::dropItem Connor Rock $impact\nendif\n".to_vec());
        let p = kq8_data::kq_text::parse(b"[Rock]\nclassType=KQProjectile\nscript=land.cs\nvelocity=2500\nmaxDistance=2500\nparabola=1\nupVelocity=2500\npeakHeightOffset=500\n");
        a.world.projectiles.insert("prrock.kq".into(), kq8_data::characters::ProjectileKeys::from_section(&p[0]).unwrap());
        a.world.connor_projectile = Some("bow.kq".into());
        a.start();
        a.test_command("give Rock 2", "setup");
        let carried = a.world.items.find("Connor", "Rock").unwrap().name.clone();
        assert_eq!(bar_click(&mut a.world, &carried, true, false, "rock slot"), BarResult::Hold);
        assert_eq!(a.world.world_click_action(false, false), crate::weapons::WorldClick::ThrowRock);
        assert!(a.world.accepts_rock("Condoor"));
        let feet = [0., -1000., 100.];
        let held = Item { object: carried, kind: "INVITEM_Rock".into() };
        a.click("Condoor", feet, 2350., Some(&held));
        let aim = a.world.requests.iter().find_map(|r| if let Request::ConnorThrowRock { aim } = r { *aim } else { None }).unwrap();
        crate::connor_inventory::after_world_click(&mut a.world, &held.object, true);
        let file = a.world.rock_file().unwrap();
        a.world.shoot_rock(&file, feet, kq8_data::objects::rotation([0.; 3]), Some((kq8_data::shape::Transform {flags:3,p:[0.,0.,600.],m:kq8_data::objects::rotation([0.;3])}, "throwing hand".into())), aim, true, "throw do");
        assert_eq!(a.world.bolts[0].kind, crate::fight::HitKind::Normal);
        assert_eq!(a.world.bolts[0].position, [0., -1000., 700.]);
        assert_eq!(a.world.connor_projectile.as_deref(), Some("bow.kq"));
        let mut apex = 0_f32;
        for _ in 0..45 {
            fly(&mut a);
            a.update();
            if let Some(b) = a.world.bolts.first() {
                apex = apex.max(b.position[2]);
            } else {
                break;
            }
        }
        assert!((650. ..=700.).contains(&apex), "Q202 peak is the launch height, not launch + 500: {apex}");
        assert!(a.world.bolts.is_empty());
        assert_eq!(a.world.items.count("Connor", "INVITEM_Rock"), 1);
        let landed = a.world.items.find("world", "Rock").unwrap();
        let (stone, p) = (landed.name.clone(), landed.placement().unwrap().position);
        assert_eq!(p[2], 100.);
        assert!(p[1] > feet[1] && p[1] < aim[1], "floor ends the authored descending segment before the clicked centre");
        a.click(&stone, p, 2350., None);
        assert_eq!(a.world.items.count("Connor", "INVITEM_Rock"), 2);
        assert!(a.world.items.find("world", "Rock").is_none());
    }

    /// Daventry's `prhammer.kq` with `hammer.kqs`'s `BOUNDS.KQ` box (data).
    fn prhammer() -> kq8_data::characters::ProjectileKeys {
        let mut p = kq8_data::characters::ProjectileKeys::from_section(&kq8_data::kq_text::parse(b"[Hammer]\nclassType=KQHammer\nshapeName=hammer.kqs\nvelocity=24000\nmaxDistance=15000\nmeshName=hammer\nmodifier=30\nminDamage=0\nmaxDamage=300\n")[0]).unwrap();
        p.bounds = Some(([-90.0, 370.0, 0.0], [80.0, 470.0, 70.0]));
        p
    }

    #[test]
    fn the_hammer_s_damage_is_capped_then_raised() {
        // azriel-hammer.md rule 8 and "Do not reproduce" (the order kept).
        assert_eq!(crate::fight::hammer_damage(30, 10, 0, 300), 40);
        assert_eq!(crate::fight::hammer_damage(30, 400, 0, 300), 300);
        assert_eq!(crate::fight::hammer_damage(0, 10, 0, 0), 0, "a world without the keys: 0");
        assert_eq!(crate::fight::hammer_damage(30, 10, 50, 20), 50, "a minimum above the maximum wins");
    }

    #[test]
    fn the_hammer_hits_one_character_flies_back_and_is_caught() {
        // azriel-hammer.md rules 7-9 (M6 6b-2): Connor 5,000 south of gob,
        // a second character behind gob on the same line.
        let mut a = fighter();
        a.world.anims[0].character.as_mut().unwrap().collision_type = 0x42;
        a.world.characters_solid.insert("gob".into());
        let mut second = a.world.anims[0].clone();
        second.player.name = "gob2".into();
        second.player.base.position = [0.0, 3000.0, 100.0];
        a.world.anims.push(second);
        a.world.characters_solid.insert("gob2".into());
        a.world.connor_at = Some([0.0, -5000.0, 100.0]);
        a.world.launch_bolt("Connor", "prhammer.kq", &prhammer(), [0.0, -4400.0, 1300.0], [0.0, 5000.0, 1300.0], 10, "test");
        assert_eq!(a.world.bolts[0].name, "hammer1");
        for _ in 0..12 {
            fly(&mut a);
        }
        assert!(a.world.bolts.is_empty(), "back in his hands");
        let log = a.world.fight_log.join("\n");
        assert!(log.contains("touches gob at") && log.contains("a hit of 40 (modifier 30 + ranged damage 10 = 40, capped at 300, at least 0: 40), Projectile"), "{log}");
        assert!(!log.contains("touches gob2"), "one thing only: {log}");
        // Out: 1,600 per update; the touch in update 3 (cylinder at y −1,035
        // minus the ball): put back at its place after update 2.
        assert!(log.contains("hammer1: turns back (its touch) at (") && log.contains(", -1200, 1300), its place at the start of the update; 3200 flown out, range back 3200 (its count 4800 - one step 1600: back to its start point)"), "{log}");
        // Back to its start point, where Connor stands: he catches it.
        assert!(log.contains("hammer1 update 6 (back): touches Connor at") && log.contains("hammer1: the way back ends (touching Connor)"), "{log}");
        assert_eq!(a.world.hammers_back.len(), 1);
        assert_eq!(a.world.hammers_back[0].0, "Connor");
        assert_eq!(a.world.anims[1].character.as_ref().unwrap().fight.as_ref().unwrap().stats.0[0], 15, "gob2 untouched");
    }

    #[test]
    fn the_hammer_turns_back_at_its_range_and_at_the_ground() {
        // Rules 7, 9: nothing in the way: out past 15,000, then back to its
        // start point.
        let mut a = fighter();
        a.world.connor_at = Some([0.0, 1_000_000.0, 100.0]);
        a.world.launch_bolt("Connor", "prhammer.kq", &prhammer(), [0.0, 0.0, 1300.0], [0.0, -5000.0, 1300.0], 10, "test");
        let mut updates = 0;
        while !a.world.bolts.is_empty() && updates < 40 {
            fly(&mut a);
            updates += 1;
        }
        let log = a.world.fight_log.join("\n");
        // azriel-hammer.md rule 9's worked example (Q148 a): turns at
        // 14,400, range back 14,400, caught after 20 updates (1.33 s).
        assert!(log.contains("hammer1: turns back (more than its range 15000) at (0, -14400, 1300), its place at the start of the update; 14400 flown out, range back 14400"), "{log}");
        assert!(log.contains("hammer1: the way back ends (more than its range 14400): removed; Connor is told it came back, 20 updates after the throw"), "{log}");
        // 14,400 back is reached at update 19; it ends on passing it.
        assert_eq!(updates, 20, "never reaches him: caught anyway");
        // At the ground near him: back at once.
        a.world.hammers_back.clear();
        a.world.launch_bolt("Connor", "prhammer.kq", &prhammer(), [0.0, 0.0, 600.0], [0.0, -700.0, 0.0], 10, "test");
        fly(&mut a);
        fly(&mut a);
        let log = a.world.fight_log.join("\n");
        assert!(log.contains("hammer2: turns back (at or below the floor grid (100)) at (0, 0, 600)"), "{log}");
        assert_eq!(a.world.hammers_back.len(), 1, "{log}");
        // Connor on its line: ignored on the way out, he stops it on the way back.
        a.world.hammers_back.clear();
        a.world.connor_at = Some([0.0, -8000.0, 100.0]);
        a.world.launch_bolt("Connor", "prhammer.kq", &prhammer(), [0.0, 0.0, 1300.0], [0.0, -5000.0, 1300.0], 10, "test");
        for _ in 0..20 {
            fly(&mut a);
        }
        let log = a.world.fight_log.join("\n");
        assert!(log.contains("hammer3 update 5 (out): at (") && !log.contains("hammer3 update 5 (out): touches"), "{log}");
        assert!(log.contains("(back): touches Connor at") && log.contains("hammer3: the way back ends (touching Connor)"), "{log}");
        assert_eq!(a.world.hammers_back.len(), 1);
    }

    #[test]
    fn the_hammer_on_the_lever_runs_its_script_and_spares_immune_ones() {
        // Rule 8: `tmblrcyl` (type 0x461) runs lever1's script; an object
        // with bit 0x4000 takes 0 and gets no ProjImmune.
        let mut a = fighter();
        a.world.connor_at = None;
        let obj = |name: &str, t: u32| crate::collide::BoxCollider {
            name: name.into(),
            min: [-300.0, -300.0, 0.0],
            max: [300.0, 300.0, 2000.0],
            placement: Placement::at([0.0, -4000.0, 100.0]),
            kind: crate::collide::ColliderKind { collision_type: t, ..Default::default() },
        };
        a.world.launch_bolt("Connor", "prhammer.kq", &prhammer(), [0.0, 0.0, 1300.0], [0.0, -5000.0, 1300.0], 10, "test");
        for _ in 0..3 {
            a.world.bolts_step(&FlatGround, &[], &[obj("tmblrcyl", 0x461)]);
        }
        assert_eq!(a.world.hammer_calls, vec!["lever1".to_string()]);
        assert!(a.world.fight_log.join("\n").contains("object tmblrcyl at") && a.world.fight_log.join("\n").contains("no damage; lever1's script runs with lever1 ConnorAction"));
        a.world.hammer_calls.clear();
        a.world.bolts.clear();
        a.world.launch_bolt("Connor", "prhammer.kq", &prhammer(), [0.0, 0.0, 1300.0], [0.0, -5000.0, 1300.0], 10, "test");
        for _ in 0..3 {
            a.world.bolts_step(&FlatGround, &[], &[obj("statue", 0x4001)]);
        }
        let log = a.world.fight_log.join("\n");
        assert!(log.contains("object statue at") && log.contains("a hit of 0, no ProjImmune"), "{log}");
        assert!(a.world.immune_calls.is_empty() && a.world.hammer_calls.is_empty());
    }

    #[test]
    fn a_bolt_flies_straight_and_hits_the_first_character() {
        // ranged-weapons.md rules 26-30 (M5 5f-1).
        let mut a = fighter();
        a.world.anims[0].character.as_mut().unwrap().collision_type = 0x42;
        a.world.characters_solid.insert("gob".into());
        a.world.connor_at = Some([0.0, 50_000.0, 100.0]);
        // From 5,000 south of gob (at 0, 0, 100) at 1,000 up, aimed level at it.
        a.world.launch_bolt("shooter", "prscbolt.kq", &scbolt(), [0.0, -5000.0, 1000.0], [0.0, 0.0, 1000.0], 5, "test");
        let b = a.world.bolts[0].clone();
        assert!((b.heading - std::f32::consts::PI).abs() < 1e-4 && b.pitch.abs() < 1e-6, "{b:?}");
        let balls = b.balls.clone().unwrap();
        assert_eq!((balls.radius, balls.heights.clone()), (235.0, vec![235.0]), "one ball of 235 (Q140 a)");
        fly(&mut a);
        let y = a.world.bolts[0].position[1];
        assert!((y + 5000.0 - 8000.0 / 15.0).abs() < 0.1, "533 per update: {y}");
        for _ in 0..10 {
            fly(&mut a);
        }
        a.handle_due(a.world.now());
        assert!(a.world.bolts.is_empty());
        let log = a.world.fight_log.join("\n");
        // Gob's cylinder: radius 800 (+235), so the ball touches it at y −1,035.
        assert!(log.contains("bolt1 update 8: touches gob at (") && log.contains(", -1035, 1000), 3965 travelled") && log.contains("a hit of 5, Projectile"), "{log}");
        assert!(log.contains("gob: hit by shooter, Projectile"), "{log}");
        // Pitched: aimed 1,000 down over 5,000, asin(1000 / 5099).
        a.world.launch_bolt("shooter", "prscbolt.kq", &scbolt(), [0.0, -5000.0, 2000.0], [0.0, 0.0, 1000.0], 5, "test");
        let p = a.world.bolts[0].pitch.to_degrees();
        assert!((p + 11.31).abs() < 0.01, "{p}");
    }

    #[test]
    fn a_bolt_ends_at_the_floor_grid_or_its_range_and_spares_its_shooter() {
        let mut a = fighter();
        a.world.anims[0].character.as_mut().unwrap().collision_type = 0x42;
        a.world.characters_solid.insert("gob".into());
        a.world.connor_at = None;
        // Shot by gob itself from inside its own cylinder: not hit (rule 29);
        // level at 1,000 up, away from anything: gone after 34 updates (18,133 > 18,000).
        a.world.launch_bolt("gob", "prscbolt.kq", &scbolt(), [0.0, 0.0, 1000.0], [0.0, -5000.0, 1000.0], 5, "test");
        for _ in 0..33 {
            fly(&mut a);
        }
        assert_eq!(a.world.bolts.len(), 1);
        fly(&mut a);
        assert!(a.world.bolts.is_empty());
        let log = a.world.fight_log.join("\n");
        assert!(log.contains("bolt1 update 34: at (0, -18133, 1000), 18133 travelled; more than its range 18000: removed"), "{log}");
        // Aimed down at the ground: removed below the floor grid (100).
        a.world.launch_bolt("shooter", "prscbolt.kq", &scbolt(), [0.0, -20_000.0, 600.0], [0.0, -19_000.0, 0.0], 5, "test");
        fly(&mut a);
        fly(&mut a);
        assert!(a.world.bolts.is_empty());
        assert!(a.world.fight_log.join("\n").contains("at or below the floor grid (100): removed, no damage"));
        // A different shooter's bolt begins inside gob's cylinder. Its
        // first step contacts at the starting point, then delivers one
        // queued hit; the earlier gob-owned bolt was excluded above.
        let health = a.world.anims[0].character.as_ref().unwrap().fight.as_ref().unwrap().stats.0[0];
        a.world.launch_bolt("shooter", "prscbolt.kq", &scbolt(), [0.0, 0.0, 1000.0], [0.0, -5000.0, 1000.0], 5, "start inside");
        fly(&mut a);
        assert!(a.world.bolts.is_empty());
        assert_eq!(a.world.anims[0].character.as_ref().unwrap().fight.as_ref().unwrap().stats.0[0], health,
            "contact damage waits for event service");
        assert!(a.world.fight_log.join("\n").contains("touches gob at (0, 0, 1000), 0 travelled"));
        a.handle_due(a.world.now());
        assert!(a.world.anims[0].character.as_ref().unwrap().fight.as_ref().unwrap().stats.0[0] < health);
        assert!(a.world.fight_log.join("\n").contains("gob: hit by shooter, Projectile"));
        // Standard level-1 projectiles cross one another without contact.
        // Their 235-radius swept balls overlap, but there is no other
        // collider in this lane and neither has reached its range.
        let hits = a.world.fight_log.iter().filter(|line| line.contains(": hit by ")).count();
        a.world.launch_bolt("left", "prscbolt.kq", &scbolt(), [-400.0, -30_000.0, 1000.0], [400.0, -30_000.0, 1000.0], 5, "crossing pair");
        a.world.launch_bolt("right", "prscbolt.kq", &scbolt(), [400.0, -30_000.0, 1000.0], [-400.0, -30_000.0, 1000.0], 5, "crossing pair");
        fly(&mut a);
        assert_eq!(a.world.bolts.len(), 2, "crossing level-1 bolts must not stop each other");
        assert!(a.world.bolts[0].position[0] > 0.0 && a.world.bolts[1].position[0] < 0.0,
            "the swept projectile paths must cross");
        a.handle_due(a.world.now());
        assert_eq!(a.world.fight_log.iter().filter(|line| line.contains(": hit by ")).count(), hits,
            "the projectile pair must not queue a hit");
    }

    #[test]
    fn a_character_s_bolt_starts_at_its_arrow_part_found_once() {
        // ranged-weapons.md rule 24 (M5 5f-2): spbattck's `arrow` at its
        // `do` frame, about (−55, −1,367, 954); gob faces −y (heading 0).
        let mut a = fighter();
        {
            let o = &mut a.world.anims[0];
            let attack = o.player.movements.iter_mut().find(|m| m.name == "attack").unwrap();
            attack.frame_parts = (0..16).map(|k| if k == 9 { vec![("arrow".to_string(), kq8_data::shape::Transform { flags: 0, m: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], p: [-55.0, -1367.0, 954.0] })] } else { vec![] }).collect();
            o.player.start("attack");
            // The update that passed its `do` cue (0.5, frame 8) ends at
            // 0.6: frame 9, shown now, counts (Q140 c).
            o.player.phase = 0.6;
            let c = o.character.as_mut().unwrap();
            let f = c.fight.as_mut().unwrap();
            f.settings.ranged_weapon = Some("INVITEM_SmCrossbow".into());
            f.settings.projectile = Some("Prscbolt.kq".into());
            c.ai.as_mut().unwrap().alarmed = true;
        }
        a.world.projectiles.insert("prscbolt.kq".into(), scbolt());
        a.world.connor_at = Some([0.0, -8000.0, 100.0]);
        a.world.character_do(0);
        let b = a.world.bolts[0].clone();
        assert_eq!(b.position.map(f32::round), [-55.0, -1367.0, 1054.0], "gob at (0, 0, 100) + the part");
        let log = a.world.fight_log.join("\n");
        assert!(log.contains("start offset (-55, -1367, 954): its part 'arrow' in frame 9 of 'attack' (kept from now on)"), "{log}");
        // Kept: a later shot from another frame starts at the same offset.
        a.world.anims[0].player.phase = 0.0;
        a.world.character_do(0);
        assert!(a.world.fight_log.join("\n").contains("start offset (-55, -1367, 954): kept from an earlier shot"));
    }

    #[test]
    fn connor_s_bolt_starts_at_the_crossbow_part_and_flies_to_the_aim_point() {
        // ranged-weapons.md rules 17, 21-25 (M5 5f-4, 5f-5).
        let mut a = fighter();
        a.world.anims[0].character.as_mut().unwrap().collision_type = 0x42;
        a.world.characters_solid.insert("gob".into());
        a.set_connor_stats(ConnorStats { stats: Stats([10, 10, 5, 0, 0]), level: 1 });
        a.world.projectiles.insert("prscbolt.kq".into(), scbolt());
        a.world.connor_projectile = Some("Prscbolt.kq".into());
        a.world.connor_shoot_offset = [-315.0, -327.0, 1027.0];
        // Connor 5,000 south of gob, facing it (heading pi: +y).
        let r = kq8_data::objects::rotation([0.0, 0.0, std::f32::consts::PI]);
        a.world.connor_shoot([0.0, -5000.0, 100.0], r, Some(([-231.0, -832.0, 1067.0], "test part".into())), [0.0, 0.0, 1167.0], "attack");
        let b = a.world.bolts[0].clone();
        assert_eq!(b.position.map(f32::round), [231.0, -4168.0, 1167.0], "832 ahead, 231 to his right, 1,067 up");
        assert_eq!((b.damage, b.shooter.as_str()), (5, "Connor"));
        assert_eq!(a.world.connor_shoot_offset, [-231.0, -832.0, 1067.0], "kept as his shoot offset");
        for _ in 0..10 {
            fly(&mut a);
        }
        a.handle_due(a.world.now());
        assert!(a.world.fight_log.join("\n").contains("gob: hit by Connor, Projectile"));
        // No part in the frame: his shoot offset; NoRanged: no bolt.
        a.world.connor_shoot([0.0, -5000.0, 100.0], r, None, [0.0, 0.0, 1167.0], "attack");
        assert!(a.world.fight_log.join("\n").contains("start offset (-231, -832, 1067): no such part in the frame: his shoot offset"));
        a.world.connor_projectile = None;
        a.world.connor_shoot([0.0, -5000.0, 100.0], r, None, [0.0, 0.0, 1167.0], "attack");
        assert!(a.world.fight_log.join("\n").contains("he has no bolt file (NoRanged): no shot"));
    }

    #[test]
    fn a_bolt_on_an_immune_character_does_no_damage_and_tells_its_script() {
        // Rule 30: type bit 0x4000 (the Wizard and the Knight, 0xC021).
        let mut a = fighter();
        a.world.anims[0].character.as_mut().unwrap().collision_type = 0xC021;
        a.world.characters_solid.insert("gob".into());
        a.world.connor_at = None;
        a.world.launch_bolt("shooter", "prscbolt.kq", &scbolt(), [0.0, -3000.0, 1000.0], [0.0, 0.0, 1000.0], 5, "test");
        for _ in 0..6 {
            fly(&mut a);
        }
        let log = a.world.fight_log.join("\n");
        assert!(log.contains("has the immune bit 0x4000: a hit of 0, its script gets ProjImmune"), "{log}");
        assert!(a.world.immune_calls.is_empty(), "victim callback waits for the queued hit");
        a.handle_due(a.world.now());
        assert_eq!(a.world.anims[0].character.as_ref().unwrap().fight.as_ref().unwrap().stats.0[0], 15);
        assert!(a.world.immune_calls.is_empty());
        assert!(a.world.fight_log.join("\n").contains("gob: no script: ProjImmune not called"));
    }

    #[test]
    fn dragon_bolt_stops_at_the_first_zero_mask_actor() {
        // dragon.md Q210: a Dragon's mask zero does not erase its type.
        // A head blocks the first bolt with 0 damage; a body blocks the
        // other with 100 protection. The actor behind must get no hit.
        for (body_y, head_y, first) in [(0.0, 3000.0, "dragbody"), (3000.0, 0.0, "draglhed")] {
            let mut a = fighter();
            let mut head = a.world.anims[0].clone();
            head.player.name = "draglhed".into();
            head.player.base.position = [0.0, head_y, 100.0];
            let c = head.character.as_deref_mut().unwrap();
            c.bounds = Some(([-140.0, -470.0, 0.0], [250.0, 450.0, 2170.0]));
            c.set_collision(0x4042, 0);
            c.fight.as_mut().unwrap().stats.0[0] = 600;
            a.world.anims.push(head);

            let body = &mut a.world.anims[0];
            body.player.name = "dragbody".into();
            body.player.base.position = [0.0, body_y, 100.0];
            let c = body.character.as_deref_mut().unwrap();
            c.bounds = Some(([-40.0, -520.0, 0.0], [1340.0, 2210.0, 1130.0]));
            c.set_collision(1, 0);
            c.fight.as_mut().unwrap().stats.0 = [300, 25, 25, 100, 50_000];
            a.world.characters_solid.extend(["dragbody".into(), "draglhed".into()]);
            a.world.connor_at = None;

            a.world.launch_bolt("shooter", "prscbolt.kq", &scbolt(),
                [0.0, -4000.0, 1000.0], [0.0, 4000.0, 1000.0], 50, "Dragon contact");
            for _ in 0..12 { fly(&mut a); }
            assert!(a.world.bolts.is_empty(), "the first Dragon shape must stop the bolt");
            assert_eq!(a.world.queue.len(), 1, "one hit event, not a pass-through");
            a.handle_due(a.world.now());
            let log = a.world.fight_log.join("\n");
            assert!(log.contains(&format!("touches {first}")), "{log}");
            assert_eq!(log.matches("touches dragbody").count() + log.matches("touches draglhed").count(), 1, "{log}");
            assert_eq!(a.world.anims[0].character.as_deref().unwrap().fight.as_ref().unwrap().stats.0[0], 300, "body protection");
            assert_eq!(a.world.anims[1].character.as_deref().unwrap().fight.as_ref().unwrap().stats.0[0], 600, "head immunity or untouched head");
            if first == "draglhed" {
                assert!(log.contains("a hit of 0") && log.contains("draglhed: hit by shooter, Projectile: D 0"), "{log}");
            } else {
                assert!(log.contains("dragbody: hit by shooter, Projectile: D 50") && log.contains("P 100: no loss"), "{log}");
            }
        }
    }

    #[test]
    fn ordinary_bolt_queues_contact_damage_until_event_service() {
        let mut a = fighter();
        a.world.anims[0].character.as_mut().unwrap().collision_type = 0x42;
        a.world.characters_solid.insert("gob".into());
        a.world.connor_at = None;
        a.world.launch_bolt("shooter", "prscbolt.kq", &scbolt(),
            [0.0, -3000.0, 1000.0], [0.0, 0.0, 1000.0], 5, "test");
        for _ in 0..6 {
            a.world.bolts_step(&FlatGround, &[], &[]);
        }
        assert_eq!(a.world.anims[0].character.as_ref().unwrap().fight.as_ref().unwrap().stats.0[0], 15,
            "contact must enqueue, not deliver damage during the bolt step");
        assert_eq!(a.world.queue.len(), 1, "one zero-delay attack event is due");
        a.handle_due(a.world.now());
        assert!(a.world.anims[0].character.as_ref().unwrap().fight.as_ref().unwrap().stats.0[0] < 15);
        assert!(a.world.fight_log.join("\n").contains("gob: hit by shooter, Projectile:"));
        assert!(a.world.queue.is_empty(), "the hit must be delivered exactly once");
    }

    #[test]
    fn connor_s_hit_on_a_scripted_object_kills_it_below_0() {
        // M5 Q139 e: a barrel's type 0x141 is not plain-clickable;
        // ordinary objects share the damage roll and zero-hit callbacks.
        let script = "if test $2 == ProjImmune\n inc B::immuneCount\n set B::immune yes\nendif\nif test $2 == Die\n set B::died $1 $3\n set B::order $B::immune\nendif\n";
        let mut barrel = Clickable::plain("barrel.07", "KQObject", [-300.0, -310.0, 0.0], [300.0, 310.0, 680.0], Placement::at([0.0, 0.0, 100.0]), 0x141);
        barrel.script = Some("barelup.cs".into());
        let plain = Clickable::plain("plain", "KQObject", [-300.0, -310.0, 0.0], [300.0, 310.0, 680.0], Placement::at([4000.0, 0.0, 100.0]), 0x41);
        let mut a = Active::new(Vars::default(), vec![], vec![barrel, plain], ["Connor".to_string()], [("barelup.cs".to_string(), script.as_bytes().to_vec())]);
        a.start();
        a.set_connor_stats(ConnorStats { stats: Stats([10, 10, 0, 0, 0]), level: 1 });
        assert_eq!(a.pick_attack([0.0, -5000.0, 400.0], [0.0, 1.0, 0.0]).map(|(n, _)| n).as_deref(), Some("barrel.07"));
        assert!(a.pick([0.0, -5000.0, 400.0], [0.0, 1.0, 0.0]).is_none(), "the plain click doesn't pick it");
        a.world.connor_do([0.0, -1500.0, 100.0], std::f32::consts::PI, 2350.0, Some("barrel.07"), false, "attack");
        let log = a.world.fight_log.join("\n");
        assert!(log.contains("hits object barrel.07") && log.contains("health 0 -> -") && log.contains("Die Normal"), "{log}");
        a.update();
        assert_eq!(a.scripts.vars.get("B::died"), Some("barrel.07 Normal"));

        // A zero-damage hit on an already broken object still sends
        // ProjImmune first and then repeats Die with the new hit kind.
        a.scripts.vars.set("B::immune", "no".into());
        a.world.clickables.iter_mut().find(|c| c.name == "barrel.07").unwrap().collision_type |= 0x4000;
        let before = a.world.stats["barrel.07"].0[0];
        a.world.scripted_attack("barrel.07", &["test", "2", "0", "0"].map(str::to_string), "test");
        assert_eq!(a.world.stats["barrel.07"].0[0], before);
        assert_eq!(a.world.object_hit_kinds["barrel.07"], crate::fight::HitKind::Fire);
        a.update();
        assert_eq!(a.scripts.vars.get("B::immune"), Some("yes"));
        assert_eq!(a.scripts.vars.get("B::immuneCount"), Some("1"));
        assert_eq!(a.scripts.vars.get("B::order"), Some("yes"));
        assert_eq!(a.scripts.vars.get("B::died"), Some("barrel.07 Fire"));

        // The same receiver protects an unscripted object, and negative
        // nonzero damage takes the minimum one point instead of healing.
        a.world.stats.insert("plain".into(), Stats([5, 0, 0, 100, 0]));
        a.world.scripted_attack("plain", &["test", "0", "10", "0"].map(str::to_string), "test");
        assert_eq!(a.world.stats["plain"].0[0], 5);
        a.world.stats.insert("plain".into(), Stats([5, 0, 0, 0, 0]));
        a.world.scripted_attack("plain", &["test", "0", "-20", "0"].map(str::to_string), "test");
        assert_eq!(a.world.stats["plain"].0[0], 4);
    }

    #[test]
    fn striking_a_chest_checks_its_current_origin_then_runs_its_script() {
        let mut a = with_chest(None);
        a.set_connor_stats(ConnorStats { stats: Stats([10, 10, 0, 0, 0]), level: 1 });
        let chest = &a.world.chests[0].chest;
        let name = chest.name.clone();
        let p = chest.placement().position;
        let outside = [p[0], p[1] + 2400., p[2]];
        let ray = [outside[0], outside[1], p[2] + 100.];
        let hit = a.world.mask_pick(ray, [0., -1., 0.], crate::weapons::SWING_PICK, &[], &[]).unwrap();
        assert!((hit.point[1] - outside[1]).abs() < 2350., "visible box face is within weapon reach");
        assert_eq!(a.world.melee_pick_target(&hit, &[]), Some((name.clone(), p)));
        a.world.connor_do(outside, 0., 2350., Some(&name), false, "attack");
        assert!(a.world.die_calls.is_empty(), "the origin is beyond reach");
        a.world.connor_do([p[0], p[1] + 2000., p[2]], 0., 2350., Some(&name), false, "attack");
        assert_eq!(a.world.die_calls, vec![(name, "Normal")]);
        a.update();
        assert_eq!(a.scripts.vars.get("C::Last"), Some("Die Normal"));
    }

    #[test]
    fn a_world_item_gets_its_hit_script_only_while_it_is_in_the_world() {
        let mut a = with_items("if test $2 == Die\n set I::hit $1 $3\nendif\n");
        a.test_command("KQMonster::inventory world Crystal 1 0 0 100 0 0 0", "t");
        let name = a.world.items.objects[0].name.clone();
        a.test_command(&format!("KQObject::setScript {name} s.cs"), "t");
        a.set_connor_stats(ConnorStats { stats: Stats([10, 10, 0, 0, 0]), level: 1 });
        let hit = a.world.mask_pick([0., -1000., 200.], [0., 1., 0.], crate::weapons::SWING_PICK, &[], &[]).unwrap();
        let (target, p) = a.world.melee_pick_target(&hit, &[]).unwrap();
        assert_eq!((target.as_str(), p), (name.as_str(), [0., 0., 100.]));
        a.world.connor_do([0., -1000., 100.], std::f32::consts::PI, 2350., Some(&target), false, "attack");
        a.update();
        assert_eq!(a.scripts.vars.get("I::hit"), Some(format!("{name} Normal").as_str()));
        a.test_command(&format!("KQObject::setScript {name} none"), "t");
        a.click(&name, p, 2350., None);
        assert!(a.world.items.get(&name).unwrap().carried_by("Connor"));
        a.world.connor_do([0., -1000., 100.], std::f32::consts::PI, 2350., Some(&target), false, "attack");
        assert!(a.world.die_calls.is_empty(), "the retained target has been picked up");
    }

    #[test]
    fn connor_s_hit_on_a_door_runs_die_below_0() {
        // doors.md rules 18-20 (Daventry's Tombdor2, stats=1 0 0 0 0): the
        // swing's target is the door (ranged-weapons.md rule 32); a door
        // without a stats= line keeps its 10,000.
        let script = "if test $2 == Die\n set D::died $1 $3\nendif\n";
        let mut a = super::tests::active(script, &[]);
        a.start();
        a.set_connor_stats(ConnorStats { stats: Stats([10, 10, 0, 0, 0]), level: 1 });
        a.set_stats("Condoor", Stats([crate::stats::DOOR_HEALTH, 0, 0, 0, 0]));
        a.world.connor_do([0.0, -1500.0, 0.0], std::f32::consts::PI, 2350.0, Some("Condoor"), false, "attack");
        a.update();
        let log = a.world.fight_log.join("\n");
        assert!(log.contains("hits object Condoor") && !log.contains("Die Normal"), "{log}");
        assert_eq!(a.scripts.vars.get("D::died"), None, "10,000 health: still above 0");
        a.set_stats("Condoor", Stats([1, 0, 0, 0, 0]));
        a.world.connor_do([0.0, -1500.0, 0.0], std::f32::consts::PI, 2350.0, Some("Condoor"), false, "attack");
        a.update();
        assert_eq!(a.scripts.vars.get("D::died"), Some("Condoor Normal"));
    }

    #[test]
    fn object_stats_death_uses_a_saved_damaging_hit_kind_and_keeps_zero_alive() {
        use crate::fight::HitKind;
        for kind in [HitKind::Normal, HitKind::Projectile, HitKind::Fire, HitKind::Ice] {
            let script = "if test $2 == Die\n set D::died $1 $3\nendif\n";
            let mut a = active(script, &[]);
            a.world.persistent_stat_objects.insert("condoor".into());
            a.set_stats("Condoor", Stats([1, 0, 0, 0, 0]));
            a.world.scripted_attack("Condoor", &["weapon".into(), match kind { HitKind::Normal => "0", HitKind::Projectile => "1", HitKind::Fire => "2", HitKind::Ice => "3" }.into(), "1".into(), "0".into()], "test");
            assert_eq!(a.world.stats["condoor"].0[0], 0);
            assert!(a.world.die_calls.is_empty());
            let kept = crate::kept_interactions::KeptInteractions::take(&a.world);
            let kept: crate::kept_interactions::KeptInteractions = serde_json::from_slice(&serde_json::to_vec(&kept).unwrap()).unwrap();
            let mut b = active(script, &[]);
            b.world.persistent_stat_objects.insert("condoor".into());
            b.set_stats("Condoor", Stats([10000, 0, 0, 0, 0]));
            kept.restore_object_stats(&mut b.world);
            b.world.queue.send(0.0, 0.0, "Condoor", "KQStatsChangeRequestEvent", &["-1".into()], "test");
            b.update();
            assert_eq!(b.scripts.vars.get("D::died"), Some(format!("Condoor {}", kind.name()).as_str()));
        }
    }

    #[test]
    fn a_zero_strength_door_hit_sends_projimmune_but_a_blocked_hit_does_not() {
        let script = "if test $2 == ProjImmune\n set D::immune $1\nendif\nif test $2 == Die\n inc D::dieCount\n set D::died $1\nendif\n";
        let mut a = active(script, &[]);
        a.start();
        // This door has already been broken. It remains in the world until
        // its script removes it (doors.md rule 20).
        a.set_stats("Condoor", Stats([-1, 0, 0, 100, 0]));
        let strike = |a: &mut Active, damage| {
            a.set_connor_stats(ConnorStats { stats: Stats([10, damage, 0, 0, 0]), level: 1 });
            a.world.connor_do([0.0, -1500.0, 0.0], std::f32::consts::PI, 2350.0, Some("Condoor"), false, "attack");
            a.update();
        };
        strike(&mut a, 10);
        assert_eq!(a.scripts.vars.get("D::immune"), None);
        assert_eq!(a.scripts.vars.get("D::died"), Some("Condoor"));
        assert_eq!(a.scripts.vars.get("D::dieCount"), Some("1"));
        strike(&mut a, 0);
        assert_eq!(a.scripts.vars.get("D::immune"), Some("Condoor"));
        assert_eq!(a.scripts.vars.get("D::dieCount"), Some("2"));
        assert_eq!(a.world.stats["condoor"].0[0], -1);
    }

    #[test]
    fn a_scripted_clickable_eats_itself_once() {
        let mut a = with_clickables(Some("fish.cs"));
        assert_eq!(a.scripts.vars.get("F::init"), Some("fishies.01"), "Init (Q64 c stand-in)");
        let near = [0.0, -1000.0, 0.0];
        let r = a.click("fishies.01", near, 2350.0, None);
        assert_eq!(r, ClickResult::Script(["fishies.01", "ConnorAction", "do", "do"].map(String::from).to_vec()));
        assert!(a.world.clickables[0].gone);
        // It still turns Connor: the removal waits for the end of the
        // event (clicking.md rule 22; our reading, Q105).
        assert!(matches!(&a.world.requests[..], [Request::Delete { name, .. }, Request::ClickTurn { name: t, .. }] if name == "fishies.01" && t == "fishies.01"));
        let log = a.take_log().join("\n");
        assert!(log.contains("KQSound::play eat.aud: plain sound started"), "{log}");
        assert!(matches!(&a.world.sounds[..], [s] if s.name == "eat.aud" && s.placed.is_none() && !s.looping && s.group == 0));
        assert!(log.contains("deleteObject fishies.01: clickable object deleted"), "{log}");
        // Gone: not picked, a click does nothing, its cue (1 s later) is dropped.
        assert_eq!(a.pick([0.0, -5000.0, 100.0], [0.0, 1.0, 0.0]), None);
        assert_eq!(a.click("fishies.01", near, 2350.0, None), ClickResult::Nothing);
        for _ in 0..20 {
            a.update();
        }
        let log = a.take_log().join("\n");
        assert!(log.contains("KQStatsChangeRequestEvent 2 0 0 0 0 to Connor") && log.contains("Connor's stats unknown"), "{log}");
        assert!(!log.contains("event KQCueEvent 1 0 to fishies.01"), "removal cancels queued work before delivery: {log}");
        assert!(a.world.queue.is_empty());
    }

    #[test]
    fn a_click_call_asks_for_a_turn_to_the_object_after_the_script() {
        // clicking.md rules 25-29: after the ConnorAction call, a turn to
        // the object's placement point; not with doNotPointAt; not for a
        // stock remark.
        let mut a = with_object("set Clicked $3
", "x");
        a.world.requests.clear();
        a.click("basket1", [0.0, -1000.0, 0.0], 2350.0, None);
        assert!(matches!(&a.world.requests[..], [Request::ClickTurn { name, target, at }] if name == "basket1" && *target == [0.0, 0.0] && at.contains("(do)")));
        let log = a.take_log().join("
");
        assert!(log.contains("click basket1: call do: turn to basket1 at (0, 0) asked for"), "{log}");
        a.world.requests.clear();
        a.world.objects[0].do_not_point_at = true;
        a.click("basket1", [0.0, -1000.0, 0.0], 2350.0, None);
        assert!(a.world.requests.is_empty());
        assert!(a.take_log().join("
").contains("call do: doNotPointAt: no turn (rule 29)"));
        // Out of reach, tooFarAwayAction 0: the stock remark, no call.
        a.world.objects[0].do_not_point_at = false;
        assert_eq!(a.click("basket1", [0.0, -90000.0, 0.0], 2350.0, None), ClickResult::TooFar);
        assert!(a.world.requests.is_empty());
        assert!(a.take_log().join("
").contains("no call: no turn (clicking.md rule 26)"));
        // tooFarAwayAction 1: the TooFar call turns him from any distance.
        a.world.objects[0].too_far_away_action = 1;
        a.click("basket1", [0.0, -90000.0, 0.0], 2350.0, None);
        assert!(matches!(&a.world.requests[..], [Request::ClickTurn { at, .. }] if at.contains("(TooFar)")));
    }

    #[test]
    fn a_picked_up_item_does_not_turn_him_by_default() {
        // clicking.md rule 29: items default to doNotPointAt 1.
        let mut a = with_items(MAKE);
        a.world.requests.clear();
        a.click("NoName0", [1000.0, -3000.0, 500.0], 2350.0, None);
        assert!(!a.world.requests.iter().any(|r| matches!(r, Request::ClickTurn { .. })));
        assert!(a.take_log().join("
").contains("click NoName0: call do: doNotPointAt: no turn (rule 29)"));
    }

    #[test]
    fn a_clickable_without_a_script_is_only_logged() {
        let mut a = with_clickables(None);
        assert_eq!(a.click("fishies.01", [0.0, -1000.0, 0.0], 2350.0, None), ClickResult::NotADoor);
        assert!(a.world.requests.is_empty());
    }

    #[test]
    fn delete_object_on_a_scripted_object_and_on_other_objects() {
        let script = "if test $2 == ConnorAction\n deleteObject $1\n deleteObject keepwall\n set R1 $Console::Return\n deleteObject nothere\n set R2 $Console::Return\nendif\n";
        let mut a = with_object(script, "x");
        a.world.known.insert("keepwall".into());
        a.click("basket1", [0.0, -1000.0, 0.0], 2350.0, None);
        assert!(a.world.objects[0].gone && a.world.objects[0].hidden);
        assert_eq!(a.pick([0.0, -5000.0, 200.0], [0.0, 1.0, 0.0]), None);
        // Any placed object (here `keepwall`) is deleted too: the viewer hides it.
        assert_eq!(a.world.requests.len(), 3, "{}", a.world.log.join("
"));
        assert_eq!((a.scripts.vars.get("R1"), a.scripts.vars.get("R2")), (Some("0"), Some("1")));
        let log = a.take_log().join("\n");
        assert!(log.contains("deleteObject keepwall: placed object deleted") && log.contains("deleteObject: Object \"nothere\" doesn't exist"), "{log}");
    }

    #[test]
    fn delete_object_on_doors_and_chests_and_several_names() {
        let mut a = with_chest(Some("Crystal"));
        let door = active(PLAIN, &[]).world.doors.remove(0);
        a.world.known.insert(door.door.name.to_ascii_lowercase());
        a.world.doors.push(door);
        a.world.sources.insert("d.cs".into(), b"deleteObject Condoor smlchst3\n".to_vec());
        a.scripts.call("d.cs", &[], &mut a.world);
        assert!(a.world.doors[0].gone && a.world.doors[0].collider().is_none());
        assert!(a.world.chests[0].gone && a.world.chests[0].collider().is_none());
        assert_eq!(a.pick([0.0, -5000.0, 400.0], [0.0, 1.0, 0.0]), None);
        assert_eq!(a.click("Condoor", NEAR, 2350.0, None), ClickResult::Nothing);
        assert_eq!(a.world.requests.len(), 2);
        // Deleting again: no such object any more.
        a.scripts.call("d.cs", &[], &mut a.world);
        assert_eq!(a.scripts.vars.get(crate::script::RETURN), Some("1"));
    }

    #[test]
    fn what_an_end_loop_script_sends_with_delay_0_happens_before_drawing() {
        // anim-scripts.md rule 8 (Q119): the Uglybeast's `pivot` → `stand`.
        let script = "if test $2 == ConnorAction\n sendEvent 0 $1 KQAnimPlayEvent open\nelse if test $2 == EndLoop\n sendEvent 0 $1 KQAnimPlayEvent stop\nendif\nendif\n";
        let mut a = with_object(script, "x");
        a.click("basket1", [0.0, -1000.0, 0.0], 2350.0, None);
        let mut n = 0;
        while a.world.objects[0].player.movement_name() != "open" && n < 5 {
            a.update();
            n += 1;
        }
        // Until `open` has played: then, in the update it ends, `stop` is
        // already the movement (never a frame of `open`'s end left over).
        while a.world.objects[0].player.movement_name() == "open" && n < 40 {
            a.update();
            n += 1;
        }
        assert_eq!(a.world.objects[0].player.movement_name(), "stop");
        let log = a.take_log().join("\n");
        assert!(log.contains("handled before drawing"), "{log}");
        let ended = log.lines().find(|l| l.contains("movement 'open' finished")).map(|l| l.split(':').next().unwrap().to_string());
        let stopped = log.lines().find(|l| l.contains("KQAnimPlayEvent stop to")).map(|l| l.split(':').next().unwrap().to_string());
        assert_eq!(ended, stopped, "the same update: {log}");
    }

    #[test]
    fn a_basket_gives_once_and_opens() {
        let mut a = with_object(BASKET, "B::full");
        assert_eq!(a.scripts.vars.get("B::init"), Some("basket1"), "Init at the start (Q64 stand-in)");
        let near = [0.0, -1000.0, 0.0];
        let r = a.click("basket1", near, 2350.0, None);
        assert_eq!(r, ClickResult::Script(["basket1", "ConnorAction", "do", "do"].map(String::from).to_vec()));
        assert_eq!(a.world.items.count("Connor", "INVITEM_Crystal"), 5);
        // The event is handled in the next update, which starts `open`.
        a.update();
        assert_eq!(a.world.objects[0].player.movement_name(), "open");
        for _ in 0..14 {
            a.update();
        }
        assert_eq!(a.scripts.vars.get("B::ended"), None, "open still playing");
        a.update();
        assert_eq!(a.scripts.vars.get("B::ended"), Some("open"), "EndLoop open (clicking.md rule 21)");
        // Second click: empty now, nothing more given.
        a.click("basket1", near, 2350.0, None);
        assert_eq!(a.world.items.count("Connor", "INVITEM_Crystal"), 5);
        // Too far; an item in hand that it doesn't accept.
        assert_eq!(a.click("basket1", [0.0, -6000.0, 0.0], 2350.0, None), ClickResult::TooFar);
        let bread = Item { object: "bread.1".into(), kind: "INVITEM_Bread".into() };
        assert_eq!(a.click("basket1", near, 2350.0, Some(&bread)), ClickResult::Refused);
        // The pick ray finds it.
        assert_eq!(a.pick([0.0, -5000.0, 200.0], [0.0, 1.0, 0.0]).map(|(n, _)| n), Some("basket1".to_string()));
    }

    #[test]
    fn a_small_chest_puts_coins_beside_itself_then_says_empty() {
        let mut a = with_object(SMALL_CHEST, "S::full");
        a.click("basket1", [0.0, -1000.0, 0.0], 2350.0, None);
        let coins = a.world.items.get("NoName0").unwrap().clone();
        assert_eq!((coins.quantity, coins.place, coins.script.as_deref()), (35, Place::World { position: [300.0, 0.0, 0.0], angles: [0.0, 0.0, 1.57] }, Some("coin.cs")));
        a.update();
        assert_eq!(a.world.objects[0].player.movement_name(), "open");
        a.take_log();
        a.click("basket1", [0.0, -1000.0, 0.0], 2350.0, None);
        let log = a.take_log().join("\n");
        assert!(log.contains("KQMonster::speak Connor to Connor: 0 109 14 33 1…1: to itself, no turn; ConnorTalk: queued"), "{log}");
        // A movement it doesn't have: movement 0 under that name
        // (anim-scripts.md rule 5), logged.
        let mut b = with_object("sendEvent 0 $1 KQAnimPlayEvent fly\n", "x");
        b.click("basket1", [0.0, -1000.0, 0.0], 2350.0, None);
        b.update();
        let log = b.take_log().join("\n");
        assert!(log.contains("starts at once: 'fly' (unknown name: movement 0 'stop' plays)"), "{log}");
        assert_eq!((b.world.objects[0].player.current, b.world.objects[0].player.movement_name()), (0, "fly"));
    }

    #[test]
    fn walk_and_run_zones_ask_for_the_run_switch_and_the_camera_range() {
        let mut a = with_trap("if test $2 == On\n KQConner::setRun 0\n KQCamera::setRange 1000 2500\n KQMusic::push minside.aud\nelse if test $2 == Off\n KQCamera::setRange 3000 3000\nendif\nendif\n");
        connor_at(&mut a, 0.0);
        let r = std::mem::take(&mut a.world.requests);
        assert!(matches!(&r[..], [Request::SetRun { run: false, .. }, Request::SetRange { min, max, .. }] if *min == 1000.0 && *max == 2500.0), "{r:?}");
        assert!(a.take_trap_log().join("\n").contains("KQMusic::push minside.aud: due at"));
        // Refused: min not below max; nothing asked.
        connor_at(&mut a, 5000.0);
        assert!(a.world.requests.is_empty());
        assert_eq!(a.scripts.vars.get(crate::script::RETURN), Some("1"));
    }

    #[test]
    fn music_push_and_pop_act_02_s_later_in_order_play_at_once() {
        // sound.md rule 57f, the church trap's pattern (not a copy).
        let mut a = with_trap("if test $2 == On\n KQMusic::push mchurch.aud\n KQMusic::pop mbattle.aud\n KQMusic::play mwizard.aud\nelse if test $2 == Off\n KQMusic::push\n KQMusic::create x\nendif\nendif\n");
        connor_at(&mut a, 0.0);
        assert_eq!(a.world.music, [MusicRequest::Play("mwizard.aud".into())], "play: at once");
        a.world.music.clear();
        // Sent at game time 0; each update handles what is due at its
        // start (0, 1/15, 2/15, 3/15 s).
        for _ in 0..3 {
            a.update();
        }
        assert!(a.world.music.is_empty(), "not before 0.2 s");
        a.update();
        assert_eq!(a.world.music, [MusicRequest::Push("mchurch.aud".into()), MusicRequest::Pop("mbattle.aud".into())], "at 0.2 s, in order");
        connor_at(&mut a, 5000.0);
        let log = a.take_trap_log().join("\n");
        assert!(log.contains("Usage: KQMusic::push music_file"), "{log}");
        assert!(log.contains("KQMusic::create is obsolete, use music.kq instead"), "{log}");
    }
}

#[cfg(test)]
mod talk_tests {
    use super::tests::active;
    use super::*;
    use crate::talk::Voice;
    use kq8_data::msg::{Line, MessageFile, Talkers};

    /// Made-up lines (never the game's): 63/1 and 55/1-2 Connor's.
    fn with_book(a: &mut Active) {
        let line = |noun, seq, raw: &str| Line { tuple: Tuple::new(1000, noun, 0, 0, seq), talker: 4, raw: raw.into() };
        let file = MessageFile { kind: 0x0F, version: 5010, last_id: 0, lines: vec![line(63, 1, "Rip."), line(55, 1, "([#]) A."), line(55, 2, "B.")] };
        a.world.talk.book.add("daventry/English", file, 1000);
        a.world.talk.book.talkers = Talkers::parse(b"(define CONNOR 4)\n");
        a.world.talk.voices = Some(Box::new(|folder, t| Some(Voice { path: format!("{folder}/{}", t.voice_name()), seconds: 0.4, mouths: vec![] })));
        a.scripts.vars.set("Options::Captions", "true".into());
    }

    /// The pattern of a book that waits for Connor's line (not a copy).
    const LISTENER: &str = "if test $2 == Init\n KQMonster::stateChangeNotify $1 Connor\n KQMonster::stateChangeNotify Connor Connor\nelse if test $2 == ConnorAction\n KQMonster::speak Connor Connor 1000 63 0 0 1 1\nelse if test $2 == TalkComplete\n if eval KQMonster::testMessage $3 $4 $5 $6 $7 1000 63 0 0 1\n  set L::heard $3 $4 $5 $6 $7\n endif\nendif\nendif\nendif\n";

    #[test]
    fn talk_complete_reaches_the_notify_group_a_moment_later() {
        let mut a = active(LISTENER, &[]);
        with_book(&mut a);
        a.start();
        let door = a.world.doors[0].door.name.clone();
        a.scripts.call("door.cs", &[door.clone(), "ConnorAction".into()], &mut a.world);
        // 0.4 s = 6 updates: the line ends in update 6; the group hears it
        // through the queue, in that same update (Q119: delay 0 doesn't wait).
        for _ in 0..6 {
            a.update();
        }
        assert_eq!(a.scripts.vars.get("L::heard"), None);
        a.update();
        assert_eq!(a.scripts.vars.get("L::heard"), Some("1000 63 0 0 1"));
        let talk = a.world.take_talk_log().join("\n");
        assert!(talk.contains("Connor has no script (rule 13); notify group: ") && talk.contains("Connor: skipped (the issuer itself"), "{talk}");
        assert!(talk.contains(&format!("TalkComplete 1000 63 0 0 1 to {door} (sent by line #0 of Connor): its script ran")), "{talk}");
        // A different line: testMessage says 1, nothing set.
        a.scripts.vars.set("L::heard", "none".into());
        a.scripts.call("door.cs", &[door.clone(), "TalkComplete".into(), "1000".into(), "55".into(), "0".into(), "0".into(), "1".into()], &mut a.world);
        assert_eq!(a.scripts.vars.get("L::heard"), Some("none"));
        // Cleared: no longer hears.
        a.scripts.call("door.cs", &[], &mut a.world);
        let mut w = &mut a.world;
        w.state_change_notify(&["KQMonster::clearStateChangeNotify".into(), door.clone(), "Connor".into()], "t");
        w = &mut a.world;
        assert!(w.notify["connor"].iter().all(|r| !r.eq_ignore_ascii_case(&door)));
    }

    #[test]
    fn connor_turns_to_the_listener_only_in_wait_or_move() {
        let mut a = active("", &[]);
        with_book(&mut a);
        let door = a.world.doors[0].door.name.clone();
        a.world.connor_at = Some([0.0, -3000.0, 0.0]);
        let speak = |to: &str| -> Vec<String> { ["KQMonster::speak", "Connor", to, "1000", "55", "0", "0", "1", "0"].iter().map(|s| s.to_string()).collect() };
        // Not in Wait or Move: queued at once, no turn.
        a.world.speak(&speak(&door), "t");
        assert!(a.world.requests.is_empty());
        a.update();
        assert!(a.world.talk.is_talking("Connor"));
        a.world.talk.clear("Connor", a.world.now());
        // In Wait or Move: the turn, the lines 0.5 s later; <last> 0 = 2.
        a.world.connor_can_turn = true;
        a.world.speak(&speak(&door), "t");
        assert!(matches!(&a.world.requests[..], [Request::ConnorAuto { auto, .. }] if auto.target == [0.0, 0.0] && auto.cue.is_none()));
        let log = a.world.take_talk_log().join("\n");
        assert!(log.contains("1000 55 0 0 1…2 waits 0.5 s"), "{log}");
        // Not a KQMonster: nothing.
        assert_eq!(a.world.speak(&["KQMonster::speak".into(), door.clone(), "Connor".into(), "0".into(), "0".into(), "0".into(), "1".into(), "1".into(), "1".into()], "t"), "1");
    }

    #[test]
    fn eight_word_speak_returns_zero_and_queues_no_line() {
        let mut a = active("", &[]);
        let words: Vec<String> = "KQMonster::speak Connor Connor 1000 1 0 1 1"
            .split_whitespace().map(str::to_string).collect();
        assert_eq!(words.len(), 8);
        assert_eq!(a.world.speak(&words, "short speech"), "0");
        assert!(!a.world.talk.is_talking("Connor"));
        assert!(a.world.requests.is_empty());
        assert!(a.take_log().iter().any(|line| line.contains("usage: KQMonster::speak")
            && line.contains("got 8 words")));
    }

    #[test]
    fn test_message_takes_9_or_11_words() {
        let mut a = active("", &[]);
        let w = |s: &str| -> Vec<String> { s.split_whitespace().map(str::to_string).collect() };
        assert_eq!(a.world.test_message(&w("KQMonster::testMessage 1000 63 0 0 1 1000 63 0 0 1"), "t"), "0");
        assert_eq!(a.world.test_message(&w("KQMonster::testMessage 1000 63 0 0 1000 63 0 0"), "t"), "0");
        assert_eq!(a.world.test_message(&w("KQMonster::testMessage 1000 63 0 0 1 1000 63 0 0 2"), "t"), "1");
        // The file as 16 bits, the others as bytes.
        assert_eq!(a.world.test_message(&w("KQMonster::testMessage 66536 319 0 0 1000 63 0 0"), "t"), "0");
        assert_eq!(a.world.test_message(&w("KQMonster::testMessage 1 2 3"), "t"), "1");
    }
}

#[cfg(test)]
mod scripted_footstep_tests {
    use super::*;

    #[test]
    fn footstep_command_changes_known_targets_and_keeps_out_of_range_fallback() {
        let mut a = Active::new(Default::default(), vec![], vec![], ["Floor".into()], []);
        let words = |s: &str| s.split_whitespace().map(str::to_string).collect::<Vec<_>>();
        for (value, set) in [(3, "water"), (0, "dirt"), (2, "rock"), (9, "dirt"), (-1, "dirt")] {
            let command = words(&format!("KQObject::setFootStepSound FLOOR {value}"));
            assert_eq!(a.world.world_command(&command, "test"), Some("0".into()));
            assert_eq!(a.world.footstep_types.get("floor"), Some(&value));
            assert_eq!(crate::sound::footstep_set(crate::sound::building_floor_flags(Some(value))), Some(set));
        }
        let before = a.world.footstep_types.clone();
        for command in ["KQObject::setFootStepSound Missing 3", "KQObject::setFootStepSound Floor"] {
            assert_eq!(a.world.world_command(&words(command), "test"), Some("1".into()));
            assert_eq!(a.world.footstep_types, before);
        }
    }
}

#[cfg(test)]
mod loaded_actor_registration_tests {
    use super::*;

    #[test]
    fn doors_chests_and_scripted_objects_share_ordered_registration() {
        let mut active = Active::new(Vars::default(), vec![], vec![], ["Connor".into()], []);
        let door = ActiveDoor {
            door: crate::door::tests::test_door(None), script: Some("door.cs".into()),
            bounds: None, collision_type: 0x21, collision_mask: 0,
            accepts_inventory: None, accept_all_items: false,
            too_far_away_action: 0, do_not_point_at: false, gone: false,
        };
        let chest = ActiveChest {
            chest: crate::chest::tests::test_chest(Some("Crystal")),
            script: Some("chest.cs".into()), bounds: None,
            collision_type: crate::chest::CHEST_TYPE, collision_mask: 0,
            hidden: false, do_not_point_at: false, gone: false,
        };
        let object = ActiveObject {
            player: crate::named_anim::tests::still_then_open("lever"),
            script: Some("lever.cs".into()), bounds: None,
            collision_type: 0x21, collision_mask: 0,
            accepts_inventory: None, accept_all_items: false,
            too_far_away_action: 0, do_not_point_at: false,
            hidden: false, gone: false, delete_when_done: false,
        };
        assert_eq!(active.world.register_loaded_door(door),
            Some(("door.cs".into(), vec!["Condoor".into(), "Init".into()])));
        assert_eq!(active.world.register_loaded_chest(chest),
            Some(("chest.cs".into(), vec!["smlchst3".into(), "Init".into()])));
        assert_eq!(active.world.register_loaded_object(object),
            Some(("lever.cs".into(), vec!["lever".into(), "Init".into()])));
        for name in ["Condoor", "smlchst3", "lever"] {
            assert!(active.world.known.contains(&name.to_ascii_lowercase()));
            assert!(active.world.queue.receiver(name).is_some());
        }
        assert_eq!(active.world.doors.len(), 1);
        assert_eq!(active.world.chests.len(), 1);
        assert_eq!(active.world.objects.len(), 1);
        assert_eq!(active.world.start_states.get("lever").unwrap().0, "closed");
        assert!(active.scripts.vars.get("Door::Init").is_none(),
            "registration returns Init without running it");
    }
}

#[cfg(test)]
mod trap_lookup_tests {
    use super::*;

    const SCRIPT: &str = "if test $2 == Init\n inc T::Init\n sendEvent 0 $1 KQCueEvent 99 0\nelse if test $2 == Lookup\n inc T::Lookup\n set T::Args $1 $2\n set T::InitCueSeen $T::InitCue\n exist Late\n set T::LateKnown $Console::Return\nelse if test $2 == Cue\n set T::InitCue done\nendif\nendif\nendif\n";

    fn fixture(flag: bool, script: bool, gone: bool) -> Active {
        let mut a = Active::new(Default::default(), vec![], vec![], ["Connor".into()], [("gate.cs".into(), SCRIPT.as_bytes().to_vec())]);
        let mut t = Trap::new(crate::trap::TrapSettings { name: "Gate".into(), position: [0.0; 3], min: [0.0; 3], max: [1.0; 3],
            script: script.then(|| "gate.cs".into()), lookup_call: flag, mask: 4, trap_type: 0, inner_percent: None, spirit: None });
        t.gone = gone;
        a.add_traps([t]);
        a
    }

    #[test]
    fn lookup_waits_for_queue_service_and_retains_saved_and_new_registrations() {
        let mut a = fixture(true, true, false);
        a.start();
        assert_eq!(a.scripts.vars.get("T::Init"), Some("1"));
        assert_eq!(a.scripts.vars.get("T::Lookup"), None);
        let pending = a.world.saved_events();
        let mut loaded = fixture(true, true, false);
        loaded.start();
        loaded.world.restore_events(pending);
        loaded.world.queue_trap_lookups("restore");
        loaded.world.queue_trap_lookups("same pending restore");
        assert_eq!(loaded.world.queue.len(), 6, "two Init cues and four distinct lookup postings");
        loaded.world.known.insert("late".into());
        loaded.update();
        assert_eq!(loaded.scripts.vars.get("T::Lookup"), Some("4"));
        assert_eq!(loaded.scripts.vars.get("T::Args"), Some("Gate Lookup"));
        assert_eq!(loaded.scripts.vars.get("T::InitCueSeen"), Some("done"));
        assert_eq!(loaded.scripts.vars.get("T::LateKnown"), Some("0"));
        assert_eq!(loaded.scripts.vars.get("T::Init"), Some("1"));
        let completed = loaded.world.saved_events();
        loaded.world.restore_events(completed);
        loaded.world.queue_trap_lookups("another restore after completion");
        loaded.update();
        assert_eq!(loaded.scripts.vars.get("T::Lookup"), Some("5"));
        assert_eq!(loaded.scripts.vars.get("T::Init"), Some("1"));
    }

    #[test]
    fn lookup_posts_for_every_live_trap_but_callbacks_require_a_flagged_script() {
        for (flag, script, gone) in [(false, true, false), (true, false, false), (false, false, false), (true, true, true)] {
            let mut a = fixture(flag, script, gone);
            a.start();
            assert_eq!(a.world.queue.len(), if gone { 0 } else { 1 + usize::from(script) },
                "every live trap posts lookup, in addition to its scripted Init cue");
            a.update();
            assert_eq!(a.scripts.vars.get("T::Lookup"), None);
        }
        let mut removed = fixture(true, true, false);
        removed.start(); removed.world.traps[0].gone = true; removed.update();
        assert_eq!(removed.scripts.vars.get("T::Lookup"), None);
        let mut late = fixture(true, true, true);
        late.set_dormant([("gate.kq".into(), "Gate".into(), Some("gate.cs".into()))]);
        late.start();
        assert_eq!(late.scripts.vars.get("T::Init"), None);
        late.console_command("loadKQ gate.kq", "test runtime load");
        assert_eq!(late.scripts.vars.get("T::Init"), Some("1"));
        assert_eq!(late.scripts.vars.get("T::Lookup"), None);
        late.world.known.insert("late".into());
        late.update();
        assert_eq!(late.scripts.vars.get("T::Lookup"), Some("1"));
        assert_eq!(late.scripts.vars.get("T::InitCueSeen"), Some("done"));
        assert_eq!(late.scripts.vars.get("T::LateKnown"), Some("0"));
    }
}

#[cfg(test)]
mod character_collision_tests {
    use super::*;

    fn world(proxy: bool) -> Active {
        let mut a = Active::new(Default::default(), vec![], vec![], [], []);
        let mut player = crate::named_anim::tests::still_then_open("Dragon");
        player.base = Placement::at([0.,1000.,0.]);
        let (min, max) = ([-100.,-100.,0.], [100.,100.,1000.]);
        let mut c = crate::character::Character::new(false, 0, 0., false, false, false, 7);
        c.bounds = Some((min,max)); c.in_range = true;
        c.mover = Some(Box::new(crate::connor_mover::Mover::character(player.base.position, false, min, max,
            (0x4002,0x281f), (325.,325.), 0)));
        c.set_collision(0x4002,0x281f);
        a.add_anims([AnimObject { player, script: None, gone: false, character: Some(Box::new(c)), translucency: None }]);
        a.world.characters_in_range.insert("dragon".into());
        a.world.characters_solid.insert("dragon".into());
        if proxy {
            let mut retired = Clickable::plain("Dragon", "KQMonster", min, max, Placement::at([9.;3]), 33);
            retired.gone = true; a.world.clickables.push(retired);
            a.world.clickables.push(Clickable::plain("Dragon", "KQMonster", min, max, Placement::at([0.;3]), 0x4002));
        }
        a.world.update_character_colliders();
        a
    }

    #[test]
    fn character_type_changes_drive_aiming_real_actor_and_live_proxy_immediately() {
        for proxy in [false,true] {
            let mut a = world(proxy);
            let aim = |w: &WorldState| w.mask_pick([0.,0.,500.], [0.,1.,0.], crate::weapons::AIM_PICK, &[], &[]);
            assert!(aim(&a.world).is_none());
            assert_eq!(a.console_command("KQObject::collisionType DRAGON +64", "fuse").as_deref(), Some("0"));
            let picked = aim(&a.world).unwrap();
            assert_eq!((picked.name.as_str(),picked.character,picked.collision_type), ("Dragon",Some(0),0x4042));
            assert_eq!(a.world.collision_type_of("dragon"), Some(0x4042));
            assert_eq!(a.world.character_colliders[0].collision_type, 0x4042);
            if proxy {
                assert_eq!(a.world.clickables[0].collision_type, 33, "retired proxy must not revive");
                assert_eq!(a.world.clickables[1].collision_type, 0x4042);
            }
            a.console_command("KQObject::collisionType Dragon -64", "fuse");
            assert!(aim(&a.world).is_none());
            assert_eq!(a.world.anims[0].character.as_ref().unwrap().collision_type, 0x4002);
            assert_eq!(a.console_command("KQObject::collisionType Dragon 0", "fuse").as_deref(), Some("1"));
        }
    }

    #[test]
    fn character_mask_and_type_restore_derived_mover_flags_and_preserve_eligibility() {
        let mut a = world(true);
        a.console_command("KQObject::collisionType Dragon +68", "test");
        a.console_command("KQObject::collision Dragon -2056", "test"); // terrain 0x800 and building 0x8
        let c = a.world.anims[0].character.as_ref().unwrap();
        assert_eq!((c.collision_type,c.collision_mask,c.hits_buildings), (0x4046,0x2017,false));
        assert!(!c.mover.as_ref().unwrap().terrain_in_passes && c.mover.as_ref().unwrap().falls);
        assert_eq!(a.world.character_colliders[0].collision_mask, 0x2017);
        let records = a.world.saved_placed_characters_for_disk_save();
        let records: Vec<SavedPlacedCharacter> = serde_json::from_slice(&serde_json::to_vec(&records).unwrap()).unwrap();
        let mut b = world(true); b.world.restore_placed_characters(&records);
        let c = b.world.anims[0].character.as_ref().unwrap();
        assert_eq!((c.collision_type,c.collision_mask,c.hits_buildings), (0x4046,0x2017,false));
        assert!(!c.mover.as_ref().unwrap().terrain_in_passes && c.mover.as_ref().unwrap().falls);
        assert_eq!(b.world.clickables[1].collision_type, 0x4046);
        assert_eq!((b.world.character_colliders[0].collision_type,b.world.character_colliders[0].collision_mask), (0x4046,0x2017));
        b.console_command("KQObject::collision Dragon +2056", "test");
        b.console_command("KQObject::collisionType Dragon -4", "test");
        let c = b.world.anims[0].character.as_ref().unwrap();
        assert!(c.hits_buildings && c.mover.as_ref().unwrap().terrain_in_passes && !c.mover.as_ref().unwrap().falls);
        assert_eq!(b.console_command("KQObject::collision Dragon 0", "test").as_deref(), Some("1"));
        b.world.characters_solid.clear();
        b.console_command("KQObject::collisionType Dragon -64", "test");
        assert!(b.world.character_colliders.is_empty(), "a flag change must not force a far/hidden collider back on");
    }

    #[test]
    fn special_checkpoint_restores_live_flags_without_updating_a_retired_proxy() {
        let mut a = world(true);
        a.console_command("KQObject::collisionType Dragon +68", "test");
        a.console_command("KQObject::collision Dragon -2056", "test");
        a.console_command("KQMonster::setState Dragon Special open", "test");
        let kept = crate::kept_interactions::KeptInteractions::take(&a.world);
        let kept: crate::kept_interactions::KeptInteractions =
            serde_json::from_slice(&serde_json::to_vec(&kept).unwrap()).unwrap();
        let mut b = world(true);
        kept.restore_special_actors(&mut b.world);
        let c = b.world.anims[0].character.as_deref().unwrap();
        assert_eq!((c.state,c.collision_type,c.collision_mask), (crate::character::State::Special,0x4046,0x2017));
        assert!(!c.hits_buildings && !c.mover.as_ref().unwrap().terrain_in_passes && c.mover.as_ref().unwrap().falls);
        assert_eq!((b.world.clickables[0].collision_type,b.world.clickables[1].collision_type), (33,0x4046));
        assert_eq!((b.world.character_colliders[0].collision_type,b.world.character_colliders[0].collision_mask), (0x4046,0x2017));
    }
}

#[cfg(test)]
mod loaded_stats_tests {
    use super::*;
    use crate::fight::HitKind;

    fn world() -> Active {
        Active::new(Default::default(), vec![], vec![], Vec::<String>::new(), [
            ("init.cs".into(), b"if test $2 == Init\n sendEvent 0 $1 KQStatsChangeRequestEvent 2 0 0 0 0\nendif\n".to_vec()),
            ("replace.cs".into(), b"deleteObject copy\n loadKQ a.kq copy\n set T::Refused $Console::Return\n".to_vec())])
    }

    #[test]
    fn new_copy_uses_source_stats_before_init_and_name_refusal_cannot_reset_it() {
        let mut a = world();
        a.world.object_stat_defaults.insert("a.kq".into(), Stats([3, 4, 5, 6, 7]));
        a.world.set_templates([("a.kq".into(), Template { name: "original".into(), script: Some("init.cs".into()),
            placement: Placement::at([0.0; 3]), kind: TemplateKind::Still { bounds: None, collision_type: 0x41 }, dithered: 0, class: "KQObject".into() })]);
        a.world.stats.insert("copy".into(), Stats([-99, 0, 0, 0, 0]));
        a.world.object_hit_kinds.insert("copy".into(), HitKind::Ice);
        assert_eq!(a.console_command("loadKQ path/A.KQ copy", "test").as_deref(), Some("0"));
        assert_eq!(a.world.stats["copy"], Stats([3, 4, 5, 6, 7]));
        assert!(!a.world.object_hit_kinds.contains_key("copy"));
        for _ in 0..3 { a.update(); }
        assert_eq!(a.world.stats["copy"].0[0], 5, "Init's event must add to the file's stats");
        a.world.object_hit_kinds.insert("copy".into(), HitKind::Fire);
        assert_eq!(a.console_command("loadKQ a.kq copy", "test").as_deref(), Some("1"));
        assert_eq!(a.world.stats["copy"].0[0], 5);
        assert_eq!(a.world.object_hit_kinds["copy"], HitKind::Fire);
        a.run_script("replace.cs", &[]);
        assert_eq!(a.scripts.vars.get("T::Refused"), Some("1"), "same-event deletion does not free the name");
        assert_eq!(a.world.stats["copy"].0[0], 5);
        assert_eq!(a.console_command("loadKQ a.kq copy", "next event").as_deref(), Some("0"));
        assert_eq!(a.world.stats["copy"].0[0], 3);
        assert!(!a.world.object_hit_kinds.contains_key("copy"));
        assert_eq!(a.world.object_stat_defaults["a.kq"], Stats([3, 4, 5, 6, 7]));
    }

    #[test]
    fn dormant_activation_uses_source_stats_and_unlisted_files_start_at_zero() {
        let mut a = world();
        a.set_dormant([("a.kq".into(), "prepared".into(), Some("init.cs".into())), ("b.kq".into(), "bare".into(), None)]);
        a.world.object_stat_defaults.insert("a.kq".into(), Stats([10, 1, 2, 3, 4]));
        for name in ["prepared", "bare"] {
            a.world.stats.insert(name.into(), Stats([-99, 0, 0, 0, 0]));
            a.world.object_hit_kinds.insert(name.into(), HitKind::Ice);
        }
        a.console_command("loadKQ a.kq", "test");
        assert_eq!(a.world.stats["prepared"], Stats([10, 1, 2, 3, 4]));
        a.loaded("prepared");
        for _ in 0..3 { a.update(); }
        assert_eq!(a.world.stats["prepared"].0[0], 12);
        assert!(!a.world.object_hit_kinds.contains_key("prepared"));
        a.console_command("loadKQ b.kq", "test");
        assert_eq!(a.world.stats["bare"], Stats::default());
        assert!(!a.world.object_hit_kinds.contains_key("bare"));
    }

    #[test]
    fn animated_load_copy_gains_click_bit_and_keeps_it_for_disk() {
        let mut a = world();
        let at = Placement::at([100.0, 200.0, 300.0]);
        let click = Clickable::plain("feather", "KQAnimObject", [-10.0; 3], [10.0; 3], at, 1);
        a.world.set_templates([("feather.kq".into(), Template {
            name: "feather".into(), script: None, placement: at,
            kind: TemplateKind::Anim(Box::new(crate::named_anim::tests::still_then_open("feather")), Some(click)),
            dithered: 0, class: "KQAnimObject".into(),
        })]);
        a.console_command("loadKQ feather.kq", "test");
        assert_eq!(a.world.collision_type_of("feather"), Some(1));
        assert!(a.pick([100.0, 200.0, 500.0], [0.0, 0.0, -1.0]).is_none());
        a.console_command("KQObject::collisionType feather 32", "EndLoop fall");
        assert_eq!(a.world.collision_type_of("feather"), Some(0x21));
        assert_eq!(a.pick([100.0, 200.0, 500.0], [0.0, 0.0, -1.0]).unwrap().0, "feather");
        a.console_command("move feather 0 200 300 400", "script move");
        assert_eq!(a.target_point("feather"), Some([200.0, 300.0, 400.0]));
        assert!(a.pick([100.0, 200.0, 500.0], [0.0, 0.0, -1.0]).is_none());
        assert_eq!(a.pick([200.0, 300.0, 500.0], [0.0, 0.0, -1.0]).unwrap().0, "feather");
        let kept = a.world.kept_states_including(&Default::default());
        assert_eq!(kept.iter().find(|s| s.name == "feather").unwrap().collision_type, Some(0x21));
        a.console_command("deleteObject feather", "test");
        assert!(a.pick([200.0, 300.0, 500.0], [0.0, 0.0, -1.0]).is_none());
        a.console_command("loadKQ feather.kq", "later event");
        assert_eq!(a.world.clickables.iter().filter(|c| !c.gone && c.name == "feather").count(), 1);
        assert_eq!(a.world.collision_type_of("feather"), Some(1));
        a.console_command("KQObject::collisionType feather 32", "later fall");
        a.console_command("deleteObject feather", "later pickup");
        assert!(a.pick([100.0, 200.0, 500.0], [0.0, 0.0, -1.0]).is_none());
        assert_eq!(a.world.clickables.iter().filter(|c| !c.gone && c.name == "feather").count(), 0);
    }

    #[test]
    fn a_live_reused_name_is_not_saved_gone_by_its_deleted_predecessor() {
        let mut a = world();
        a.world.set_templates([("a.kq".into(), Template { name: "copy".into(), script: None,
            placement: Placement::at([0.0; 3]), kind: TemplateKind::Anim(Box::new(crate::named_anim::tests::still_then_open("copy")), None),
            dithered: 0, class: "KQAnimObject".into() })]);
        a.console_command("loadKQ a.kq", "test");
        a.console_command("deleteObject copy", "test");
        a.console_command("loadKQ a.kq", "next event");
        assert!(a.world.anims[0].gone && !a.world.anims[1].gone);
        assert!(!a.world.gone_names().iter().any(|name| name == "copy"));
        assert!(!a.world.gone_names_for_disk_save().iter().any(|name| name == "copy"));
    }

    #[test]
    fn copy_identity_keeps_aliases_order_current_places_and_only_the_live_replacement() {
        let mut a = world();
        a.world.set_templates(["a.kq", "b.kq"].map(|file| (file.into(), Template { name: "original".into(), script: None,
            placement: Placement::at([1.0, 2.0, 3.0]), kind: TemplateKind::Anim(Box::new(crate::named_anim::tests::still_then_open("original")), None),
            dithered: 0, class: "KQAnimObject".into() })));
        a.console_command("loadKQ a.kq Zed 10 20 30", "test");
        a.console_command("loadKQ a.kq Alpha 40 50 60", "test");
        a.world.anims[0].player.base.position = [11.0, 22.0, 33.0];
        let copies = a.world.saved_object_copies();
        assert_eq!(copies.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["Zed", "Alpha"]);
        assert_eq!(copies[0].placement.position, [11.0, 22.0, 33.0]);
        let copies: Vec<crate::object_checkpoint::ObjectCopy> = serde_json::from_slice(&serde_json::to_vec(&copies).unwrap()).unwrap();
        assert!(crate::object_checkpoint::valid_copies(&copies));
        a.console_command("deleteObject Zed", "test");
        assert_eq!(a.world.saved_object_copies().len(), 1);
        a.console_command("loadKQ b.kq Zed 70 80 90", "next event");
        let copies = a.world.saved_object_copies();
        assert_eq!(copies.iter().map(|c| (c.file.as_str(), c.name.as_str())).collect::<Vec<_>>(), [("a.kq", "Alpha"), ("b.kq", "Zed")]);
        assert_eq!(copies[1].placement.position, [70.0, 80.0, 90.0]);
        let mut bad = copies.clone(); bad.push(copies[0].clone());
        assert!(!crate::object_checkpoint::valid_copies(&bad));
        for file in ["../a.kq", "C:a.kq", "a\n.kq", "a.cs"] {
            let mut bad = copies[0].clone(); bad.file = file.into(); assert!(!bad.valid());
        }
        let mut bad = copies[0].clone(); bad.placement.position[0] = f32::NAN; assert!(!bad.valid());
    }
}
