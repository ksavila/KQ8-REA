//! The camera that follows Connor (M2 step 2f, docs/DESIGN.md), using
//! `kq8_core::camera` (rules from docs/behaviour/camera.md). Its logic runs
//! in the fixed 15-per-second schedule right after Connor; drawing blends
//! between its last two updates. F switches to the free flying camera and
//! back.
//!
//! Keys from `MASK/Camera.sae` (F11 mode, Page Up/Down tilt, Home reset)
//! and `MASK/Connor.sae` (right mouse `MoveCamera`, Shift `ModifyDn`).
//! Mouse value = the mouse's movement as a share of the window (one window
//! width sideways, one window height forward/back; camera.md "Swinging and
//! zooming" rule 1, M3 3o-3).

use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use kq8_core::camera::{connor_moved, follow_switch, ground_line_hit, view_angles, view_direction, wrap, Camera, Followed, Input, Mode, ViewBlockers, DEFAULT_TILT, FOLLOW_TURN_FROM};
use kq8_core::camera_flight::{Flight, Spots, View};
use kq8_core::collide::{BoxCollider, BuildingCollider};

use crate::connor_view::{key_code, ConnorSim};
use crate::log::Log;
use crate::door_view::DoorSim;
use crate::load::VIEW_BLOCKING;
use crate::terrain_view::{Buildings, Fly, GroundLookup, ViewBlockerSet};
use crate::{to_bevy, Shared, UNITS_PER_METRE};

/// What blocks the view line now (camera.md "Obstacles"): the drawn
/// ground, the blocking buildings, object boxes and doors as they stand.
/// (Clicks used it too until M3 step 3g-2; they now test only clickable
/// shapes, clicking.md rules 1-8.)
pub struct Blockers<'a> {
    terrain: &'a kq8_data::Terrain,
    buildings: Vec<&'a BuildingCollider>,
    boxes: &'a [BoxCollider],
    doors: Vec<BoxCollider>,
}

impl ViewBlockers for Blockers<'_> {
    fn first_block(&self, from: [f32; 3], to: [f32; 3]) -> Option<([f32; 3], String)> {
        let dist = |p: [f32; 3]| (0..3).map(|k| (p[k] - from[k]).powi(2)).sum::<f32>();
        let surface = |x: f32, y: f32| self.terrain.height_at(x, y).map(|g| g.height);
        let mut hits: Vec<([f32; 3], String)> = Vec::new();
        if let Some(h) = ground_line_hit(&surface, self.terrain.settings.square_size(), from, to) {
            hits.push((h, "the ground".into()));
        }
        for b in &self.buildings {
            if let Some(h) = b.line_hit(from, to) {
                hits.push((h, format!("building {}", b.name)));
            }
        }
        for b in self.boxes.iter().chain(&self.doors) {
            if let Some(h) = b.line_hit(from, to) {
                hits.push((h, format!("box {}", b.name)));
            }
        }
        hits.into_iter().min_by(|a, b| dist(a.0).total_cmp(&dist(b.0)))
    }

    fn surface_hit(&self, from: [f32; 3], to: [f32; 3]) -> Option<[f32; 3]> {
        surface_line(self.terrain)(from, to)
    }
}

/// The line test against the drawn surface (camera.md "Obstacles" item 1),
/// for the height rule's deep lift (Q100 b).
pub fn surface_line(terrain: &kq8_data::Terrain) -> impl Fn([f32; 3], [f32; 3]) -> Option<[f32; 3]> + '_ {
    move |from, to| ground_line_hit(&|x, y| terrain.height_at(x, y).map(|g| g.height), terrain.settings.square_size(), from, to)
}

/// The view blockers as they stand now (doors move).
pub fn view_blockers<'a>(
    terrain: &'a kq8_data::Terrain,
    buildings: Option<&'a Buildings>,
    blockers: Option<&'a ViewBlockerSet>,
    doors: Option<&DoorSim>,
) -> Blockers<'a> {
    Blockers {
        terrain,
        buildings: match (buildings, blockers) {
            (Some(b), Some(v)) => b.0.iter().zip(&v.building_types).filter(|(_, t)| *t & VIEW_BLOCKING != 0).map(|(b, _)| b).collect(),
            (Some(b), None) => b.0.iter().collect(),
            _ => Vec::new(),
        },
        boxes: blockers.map_or(&[][..], |v| &v.boxes[..]),
        doors: doors
            .map(|d| {
                let w = &d.active.world;
                // Not while its collider is out (object-lighting.md rule 41).
                w.doors.iter().filter(|a| a.collision_type & VIEW_BLOCKING != 0 && !w.is_switched_off(&a.door.name)).filter_map(|a| a.collider()).collect()
            })
            .unwrap_or_default(),
    }
}

impl Blockers<'_> {
    /// The building whose solid `p` is in (for logs).
    pub fn inside_building(&self, p: [f32; 3]) -> Option<String> {
        self.buildings.iter().find(|b| b.solid_at(p)).map(|b| b.name.clone())
    }
}

/// Which camera draws the view: the game camera or the free one.
#[derive(Resource)]
pub struct CameraChoice {
    pub game: bool,
}

struct Keys {
    first_person: Option<KeyCode>,
    change_mode: Option<KeyCode>,
    tilt_up: Option<KeyCode>,
    tilt_down: Option<KeyCode>,
    reset: Option<KeyCode>,
    shift: Option<KeyCode>,
    mouse: Option<MouseButton>,
}

/// One sample of the current controls, shared by distinct full updates in
/// the same sync. Mouse deltas/presses are consumed once; held Page input
/// belongs to the final normal phase or the first fixed-mode calculation.
struct SyncInput {
    input: Input,
    consumed: bool,
    zoomed: bool,
    first_person: bool,
}

impl SyncInput {
    fn new(input: Input) -> Self { Self { input, consumed: false, zoomed: false, first_person: false } }

    fn for_update(&mut self, mode: Mode, final_phase: bool) -> Input {
        let mut input = self.input;
        if self.consumed {
            input.mouse_x = 0.0; input.mouse_forward = 0.0;
            input.change_mode = false; input.reset_tilt = false;
        }
        self.consumed = true;
        let fixed = !self.first_person && (matches!(mode, Mode::Fixed { .. }) != input.change_mode);
        if fixed {
            if self.zoomed { input.tilt_keys = 0; }
            self.zoomed |= input.tilt_keys != 0;
        } else if !final_phase {
            input.tilt_keys = 0;
        }
        input
    }
}

/// Cut setup has disabled avoidance. These adapters let its one normal
/// calculation retain the same floor and drawn-surface height queries.
struct CutScene<'a> {
    ground: &'a dyn Fn(f32, f32) -> Option<f32>,
    surface_line: &'a dyn Fn([f32; 3], [f32; 3]) -> Option<[f32; 3]>,
}
impl kq8_core::connor_mover::GroundLookup for CutScene<'_> {
    fn ground(&self, x: f32, y: f32) -> Option<(f32, [f32; 3])> {
        (self.ground)(x,y).map(|h| (h,[0.0,0.0,1.0]))
    }
}
impl ViewBlockers for CutScene<'_> {
    fn first_block(&self, _: [f32; 3], _: [f32; 3]) -> Option<([f32; 3], String)> { None }
    fn surface_hit(&self, from: [f32; 3], to: [f32; 3]) -> Option<[f32; 3]> { (self.surface_line)(from,to) }
}

/// For the Modern camera (M8, `modern_camera`).
impl GameCam {
    /// Nothing scripted, no other view and no puzzle needs this camera.
    pub fn free_for_modern(&self) -> bool {
        self.following && self.places && self.aims && !self.cam.hold
            && self.flight.is_none() && self.around.is_none() && self.first_person.is_none()
            && !self.pending.contains(&"start (stand-in)")
    }

    #[cfg(test)]
    pub(crate) fn started_for_test(&mut self) { self.pending.clear(); }

    /// The view after the last update: position, tilt, heading.
    pub fn drawn(&self) -> ([f32; 3], f32, f32) { self.current }

    /// The farthest a script lets the camera go here.
    pub fn farthest(&self) -> f32 { self.cam.range.1 }

    pub fn centre_pressed(&self, keys: &ButtonInput<KeyCode>) -> bool { self.key_pressed(self.keys.reset, keys) }

    /// Takes the Modern camera's place and view, so whatever comes next (a
    /// cutscene, a save, Classic) starts from it. Returns the script
    /// shake's angles; `None` (nothing changed) if a script just took over.
    pub fn adopt(&mut self, eye: [f32; 3], tilt: f32, heading: f32) -> Option<[f32; 2]> {
        if !self.free_for_modern() { return None; }
        let [shaken_tilt, shaken_heading] = self.cam.offset_angles();
        let shake = if self.shake.active() { [shaken_tilt - DEFAULT_TILT, shaken_heading] } else { [0.0; 2] };
        self.cam.position = eye;
        self.cam.placed();
        self.cam.swing = None;
        self.cam.heading = wrap(heading);
        self.cam.view_tilt = tilt;
        self.cam.heading_state = kq8_core::camera::HeadingState::Idle;
        self.cam.turn_back = false;
        self.view = View { tilt, heading: self.cam.heading, roll: 0.0, locked: false };
        self.current = (eye, tilt, self.cam.heading);
        Some(shake)
    }

    /// The camera's position after the last update (game units).
    pub fn position(&self) -> [f32; 3] {
        if self.first_person.is_some() { self.current.0 } else { self.cam.position }
    }

    pub fn set_alternate_height(&mut self, height: f32) -> String {
        self.cam.alternate_min_height = height;
        let line = format!("camera height: alternate {height:.1}; view unchanged until setHeight");
        self.log.detail(line.clone());
        line
    }

    pub fn select_height(&mut self, alternate: bool) -> String {
        let height = self.cam.select_height(alternate);
        self.pending.push("setHeight");
        let line = format!("camera height: selected {height:.1}; queued full camera refresh");
        self.log.detail(line.clone());
        line
    }

    /// `KQCamera::setRange` from a script (M3 step 3d-3); false = refused.
    pub fn set_range(&mut self, min: f32, max: f32) -> bool {
        let old = self.cam.range;
        let ok = self.cam.set_range(min, max);
        self.log.detail(format!(
            "camera update {}: range ({:.0}, {:.0}) -> {} (script)",
            self.updates,
            old.0,
            old.1,
            if ok { format!("({min:.0}, {max:.0})") } else { "refused".into() }
        ));
        ok
    }
}

#[path = "camera_checkpoint.rs"]
mod checkpoint;
pub use checkpoint::SavedCamera;

#[derive(Resource)]
pub struct GameCam {
    cam: Camera,
    first_person: Option<FirstPersonView>,
    actor: Option<ActorFrame>,
    /// (position, view tilt, view heading) after the last two updates.
    previous: ([f32; 3], f32, f32),
    current: ([f32; 3], f32, f32),
    /// Where the camera was before a move that is drawn gliding, not cut
    /// (the rope climb, [`GameCam::glide_look_from`]): the next tick's
    /// `previous`.
    glide_from: Option<([f32; 3], f32, f32)>,
    /// The roll at the start of this update, drawn blended to `view.roll`
    /// (G-2).
    roll_before: f32,
    keys: Keys,
    /// Mouse movement (pixels) and presses gathered between updates.
    mouse: Vec2,
    /// The gamepad's look up in first person, radians, gathered likewise.
    look_up: f32,
    /// The button was held at the last tick (its press and release are
    /// causes for a camera update).
    mouse_was_held: bool,
    pressed_mode: bool,
    pressed_reset: bool,
    /// Choice clears logical camera controls. A physically held control
    /// stays cleared until its release; this transient latch is not saved.
    reset_keys: Vec<KeyCode>,
    reset_mouse: bool,
    updates: u64,
    log: Log,
    /// `KQCamera::follow none` (M3 3k-3, `camera.md` rule 1): `false` =
    /// the camera stays where it is.
    pub following: bool,
    /// `camera.md` "Camera flights and cuts" (M3 3m-4): the spot list,
    /// the flight under way, the view of a flight or cut (with the roll,
    /// drawn), and the "places" / "aims" switches `follow`
    /// sets.
    spots: Spots,
    flight: Option<Flight>,
    /// The Ice Lord's installed script resumes at Cue 201 when its
    /// authored camera flight ends (icelord.cs, Cue branch).
    flight_scene_cue: Option<(&'static str, &'static str, i32)>,
    completed_scene_cue: Option<(&'static str, &'static str, i32)>,
    /// A flight took its last step in this update.
    flight_ended: bool,
    /// The flight was asked for during this update: its first step is the
    /// next update's (the note's timing: watermill cue 5, 30 updates after
    /// cue 4, comes one update before the flight's last).
    flight_fresh: bool,
    view: View,
    places: bool,
    aims: bool,
    /// `camera.md` "When the camera updates at all" (M3 3n-1): Connor's
    /// base and heading at the last tick (for the "Connor moved" test),
    /// causes waiting for this tick's camera update (`follow`, the start)
    /// and the scripts' `move Connor` this tick (for the log). The "turn
    /// back" switch is the camera's (`Camera::turn_back`).
    last_connor: Option<([f32; 3], f32)>,
    pending: Vec<&'static str>,
    script_moves: Vec<String>,
    /// A conversation's right button (M4 4e-5, `conversation.md` rule 14):
    /// the camera swings and zooms around this point instead of Connor;
    /// Connor's moves don't move it.
    around: Option<[f32; 3]>,
    /// `ropeandhook.md` rule 9 (Q147 c): after the rope is taken at the
    /// top, Connor's first move is not followed (once); `move_skipped`
    /// tells `rope_view` it happened (the first-person lock goes then).
    pub skip_next_move: bool,
    pub move_skipped: bool,
    /// `tile-puzzle.md` rules 7a, 13 (Q178, I-4): when the flight under
    /// way ends, follow Connor again with the hold switch set to this;
    /// `follow_due` carries it from the flight's last update to the tick.
    after_flight: Option<bool>,
    follow_due: Option<bool>,
    shake: kq8_core::camera_shake::Shake,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
struct FirstPersonView {
    eye: kq8_core::camera_first_person::FirstPerson,
    saved_angles: [f32; 2],
    saved_roll: f32,
    mouse_vertical: f32,
}

impl FirstPersonView {
    fn valid(&self) -> bool {
        self.eye.valid() && self.saved_angles.iter().all(|v| v.is_finite())
            && self.saved_roll.is_finite() && self.mouse_vertical.is_finite()
    }
}

#[derive(Clone, Copy)]
struct ActorFrame {
    base: [f32; 3],
    angles: [f32; 3],
    support: Option<[f32; 3]>,
}

impl GameCam {
    pub(crate) fn reset_input(&mut self, keys: &ButtonInput<KeyCode>, buttons: &ButtonInput<MouseButton>) {
        self.reset_keys = [self.keys.first_person, self.keys.change_mode, self.keys.tilt_up,
            self.keys.tilt_down, self.keys.reset, self.keys.shift].into_iter().flatten()
            .filter(|k| keys.pressed(*k)).collect();
        self.reset_mouse = self.keys.mouse.is_some_and(|b| buttons.pressed(b));
        self.mouse = Vec2::ZERO;
        self.look_up = 0.0;
        self.mouse_was_held = false;
        self.pressed_mode = false;
        self.pressed_reset = false;
    }

    fn update_input_reset(&mut self, keys: &ButtonInput<KeyCode>, buttons: &ButtonInput<MouseButton>) {
        self.reset_keys.retain(|k| keys.pressed(*k));
        self.reset_mouse &= self.keys.mouse.is_some_and(|b| buttons.pressed(b));
    }

    fn key_held(&self, key: Option<KeyCode>, keys: &ButtonInput<KeyCode>) -> bool {
        key.is_some_and(|k| keys.pressed(k) && !self.reset_keys.contains(&k))
    }

    fn key_pressed(&self, key: Option<KeyCode>, keys: &ButtonInput<KeyCode>) -> bool {
        key.is_some_and(|k| keys.just_pressed(k) && !self.reset_keys.contains(&k))
    }

    fn mouse_held(&self, buttons: &ButtonInput<MouseButton>) -> bool {
        !self.reset_mouse && self.keys.mouse.is_some_and(|b| buttons.pressed(b))
    }

    fn perspective(&mut self, first_person: bool, actor: ActorFrame) {
        if first_person == self.first_person.is_some() { return; }
        if first_person {
            self.follow(true, actor.base);
            self.first_person = Some(FirstPersonView {
                eye: Default::default(), saved_angles: self.cam.offset_angles(),
                saved_roll: self.view.roll, mouse_vertical: 0.0,
            });
        } else if let Some(previous) = self.first_person.take() {
            self.cam.restore_offset_angles(previous.saved_angles);
            self.view.roll = previous.saved_roll;
        }
        self.cam.look_at(Camera::aim_for(actor.base));
        self.pending.push("perspective");
        self.log.detail(format!("camera update {}: first person {first_person}", self.updates));
    }

    fn show_eye(&mut self, pose: kq8_core::camera_first_person::Pose) {
        let [tilt, roll, heading] = pose.angles;
        self.view.tilt = tilt;
        self.view.roll = roll;
        self.view.heading = heading;
        self.current = (pose.eye, tilt, heading);
    }

    pub fn start_shake(&mut self, parameters: kq8_core::camera_shake::Parameters) -> String {
        let line = match self.shake.start(parameters) {
            Ok(()) => format!("shake started: {} s, angular maxima {:?}, phase rates {:?}; next camera sync is sample 1",parameters.seconds,parameters.maximum,parameters.rate),
            Err(why) => format!("shake refused: {why}"),
        };
        self.log.detail(format!("camera update {}: {line}",self.updates));
        line
    }

    /// One camera sync. Aiming samples require a full update afterwards;
    /// non-aiming samples accumulate in the drawn angles without a move.
    fn shake_sync(&mut self) -> bool {
        use kq8_core::camera_shake::Tick;
        match self.shake.tick() {
            Tick::Idle => false,
            Tick::Stopped | Tick::Invalid => {
                if let Some(first) = self.first_person.as_mut() {
                    first.eye.stop_shake();
                } else {
                    self.cam.reset_shake_angles();
                }
                self.log.detail(format!("camera tick {}: shake stopped; shared angles reset, drawn pose retained",self.updates));
                false
            }
            Tick::Sample(sample) => {
                if let (Some(first), Some(actor)) = (self.first_person.as_mut(), self.actor) {
                    let pose = first.eye.shake_sample(actor.base, actor.angles, sample.angle);
                    self.show_eye(pose);
                    self.log.detail(format!("camera tick {}: first-person shake sample {}: eye {:?}, angles {:?}",
                        self.updates, sample.number, pose.eye, pose.angles));
                    return false;
                }
                if self.aims {
                    self.cam.shake_angles(sample.angle);
                } else {
                    self.cam.view_tilt += sample.angle[0];
                    self.cam.heading = wrap(self.cam.heading + sample.angle[1]);
                    self.view.tilt = self.cam.view_tilt;
                    self.view.heading = self.cam.heading;
                    self.current = (self.cam.position,self.cam.view_tilt,self.cam.heading);
                }
                self.log.detail(format!("camera tick {}: shake sample {}: amplitude {:.10} {:.10}, angle {:.10} {:.10}, aiming {}, placing {}, view {:.10} {:.10}, position {:.3} {:.3} {:.3}",
                    self.updates,sample.number,sample.amplitude[0],sample.amplitude[1],sample.angle[0],sample.angle[1],self.aims,self.places,
                    self.cam.view_tilt,self.cam.heading,self.cam.position[0],self.cam.position[1],self.cam.position[2]));
                self.aims
            }
        }
    }

    /// `tile-puzzle.md` rule 7a (I-4): the hold switch.
    pub fn set_hold(&mut self, on: bool) -> String {
        let was = std::mem::replace(&mut self.cam.hold, on);
        let line = format!("camera update {}: hold switch {} -> {} (tile-puzzle.md rule 7a)", self.updates, onoff(was), onoff(on));
        self.log.detail(line.clone());
        line
    }

    /// `tile-puzzle.md` rule 13 (I-4): when the flight under way (or the
    /// one asked for this update) ends, follow Connor again, the hold
    /// switch then `hold`.
    pub fn follow_after_flight(&mut self, hold: bool) -> String {
        self.after_flight = Some(hold);
        let line = format!("camera update {}: when the flight ends: follow Connor again, hold switch {} (tile-puzzle.md rule 13)", self.updates, onoff(hold));
        self.log.detail(line.clone());
        line
    }

    /// The view drawn now as (tilt, heading).
    fn view_now(&self) -> (f32, f32) {
        (self.cam.view_tilt, self.cam.heading)
    }

    /// `KQCamera::follow Connor|none` (`camera.md` rule 1, "Shake and
    /// cutscene cameras"). Following Connor again starts from where the
    /// camera is: its next update pulls it in or pushes it out to the
    /// range; a view more than 0.4 rad off Connor switches the "turn back"
    /// switch on (the heading then turns back 1/3 per update), otherwise
    /// the heading goes by the four states ("Turning the view toward
    /// Connor"); the tilt is the default at once.
    pub fn follow(&mut self, connor: bool, connor_base: [f32; 3]) -> String {
        self.following = connor;
        let around = self.around.take().map_or(String::new(), |p| format!(" (no longer around ({:.0}, {:.0}, {:.0}))", p[0], p[1], p[2]));
        if !around.is_empty() {
            self.log.detail(format!("camera update {}: follow{around}", self.updates));
        }
        // Both switches follow `follow` (rule 1 of the flights); following
        // an object switches the obstacle avoidance on again.
        self.places = connor;
        self.aims = connor;
        if !connor {
            let flying = if self.flight.is_some() { "; the flight goes on without aiming" } else { "" };
            return format!("the camera stays where it is (places and aims off){flying}");
        }
        self.cam.avoid = true;
        let flying = match self.flight.as_ref() {
            Some(f) => format!(" (the flight continues from update {} of {}; its remaining steps precede the ordinary full updates)", f.k, f.n),
            None => String::new(),
        };
        let p = self.cam.position;
        let aim = Camera::aim_for(connor_base);
        let towards = view_angles(std::array::from_fn(|k| aim[k] - p[k])).1;
        let heading = self.cam.heading;
        let off = wrap(heading - towards);
        let turns = off.abs() > FOLLOW_TURN_FROM;
        self.cam.tilt = DEFAULT_TILT;
        // Setup copies the live transform without changing stillness;
        // the queued notification is serviced by camera_step.
        self.cam.not_moved(connor_base);
        // "When the camera updates at all" item 2: one update right after
        // the command, with the aim point counting as not moved.
        self.pending.push("follow");
        // Item 3: the "turn back" switch: on when the view is more than 0.4
        // rad off, then off when the camera is farther than the maximum (one
        // `follow` finding both leaves it off, Q100 c).
        let distance = (0..3).map(|k| (p[k] - aim[k]).powi(2)).sum::<f32>().sqrt();
        let was = self.cam.turn_back;
        self.cam.turn_back = follow_switch(was, off, distance, self.cam.range.1);
        let switch = match (was, self.cam.turn_back) {
            (false, true) => "the \"turn back\" switch goes ON: the camera updates every update until a flight ends (the original clears it no other way)".to_string(),
            (true, false) => format!("the \"turn back\" switch goes OFF (camera {distance:.1} from the aim point, farther than the maximum {:.0})", self.cam.range.1),
            (true, true) => "the \"turn back\" switch stays ON".to_string(),
            (false, false) => String::new(),
        };
        if !switch.is_empty() {
            self.log.detail(format!("camera tick {}: {switch}", self.updates));
        }
        format!(
            "the camera follows Connor again, from where it is: view heading {heading:.3}, Connor at {towards:.3} ({off:+.3} off): {}{flying}{}",
            if turns { "turns back 1/3 per update" } else { "0.4 rad or less: the heading goes by the four states" },
            if switch.is_empty() { String::new() } else { format!("; {switch}") }
        )
    }

    /// `ropeandhook.md` rules 18, 20 (M6 6a-3): the camera stops following
    /// and goes to `spot`, looking straight at `aim` (no roll).
    pub fn look_from(&mut self, spot: [f32; 3], aim: [f32; 3]) -> String {
        self.skip_next_move = false;
        if self.following {
            self.follow(false, aim);
        }
        let (tilt, heading) = view_angles(std::array::from_fn(|k| aim[k] - spot[k]));
        self.move_to(0, spot, [tilt, 0.0, heading])
    }

    /// [`Self::look_from`] drawn gliding from where the camera was, between
    /// the two updates, as the following camera is (ours: a script's move
    /// is a cut; the rope climb's moves each update were drawn as cuts and
    /// stuttered, the user's report 2026-10-25). Same place and view.
    pub fn glide_look_from(&mut self, spot: [f32; 3], aim: [f32; 3]) -> String {
        let before = self.glide_from.unwrap_or(self.current);
        let line = self.look_from(spot, aim);
        self.glide_from = Some(before);
        line
    }

    /// The camera-move (right) button, if the key map gives one.
    pub fn mouse_button(&self) -> Option<MouseButton> {
        self.keys.mouse
    }

    /// `conversation.md` rule 14 (M4 4e-5): the player swings and zooms the
    /// camera around `point` (its base, as Connor's feet), not Connor;
    /// `None`: around Connor again. STAND-IN (Q126): the following
    /// camera's rules with that point in Connor's place.
    pub fn around(&mut self, point: Option<[f32; 3]>) -> String {
        self.around = point;
        self.following = true;
        self.places = true;
        self.aims = true;
        self.cam.avoid = true;
        // Rebind the retained stationary actor record without adding a
        // new update cause to this existing Q126 conversation stand-in.
        if let Some(base) = point.or(self.last_connor.map(|actor| actor.0)) {
            self.cam.not_moved(base);
        }
        let line = match point {
            Some(p) => format!("the camera swings around ({:.0}, {:.0}, {:.0}) (aim 1400 above), not Connor; Connor's moves don't move it (Q126 stand-in)", p[0], p[1], p[2]),
            None => "the camera follows Connor again".to_string(),
        };
        self.log.detail(format!("camera update {}: {line}", self.updates));
        line
    }

    /// A script's `move Connor` this tick (for the log: the camera update
    /// it causes comes after the script, in `camera_step`).
    pub fn connor_moved_by_script(&mut self, at: &str) {
        self.script_moves.push(at.to_string());
    }

    /// `KQCamera::addCamLoc` (rule 1).
    pub fn add_spot(&mut self, spot: [f32; 3], newlist: bool) -> String {
        self.spots.add(spot, newlist);
        let line = format!("spot ({:.0}, {:.0}, {:.0}) added; the list has {}", spot[0], spot[1], spot[2], self.spots.0.len());
        self.log.detail(format!("camera update {}: {line}", self.updates));
        line
    }

    /// The view a flight or cut starts from: the one drawn now, with the
    /// roll kept.
    fn start_view(&self) -> View {
        let (tilt, heading) = self.view_now();
        View { tilt, heading, roll: self.view.roll, locked: false }
    }

    /// Retain the angles produced by the shared camera controller.
    fn show_view(&mut self) {
        self.view.heading = self.cam.heading;
        self.view.tilt = self.cam.view_tilt;
        self.view.locked = self.cam.heading_state == kq8_core::camera::HeadingState::Locked;
        self.current = (self.cam.position, self.view.tilt, self.view.heading);
    }

    /// `KQCamera::flyToCamLoc` (rule 4): to the spot nearest the camera, in
    /// N updates from the next camera update on (`camera_step`). An empty
    /// list: nothing, an error ("Do not reproduce").
    pub fn fly(&mut self, aim: [f32; 3], seconds: Option<f32>, end_roll: Option<f32>) -> String {
        self.flight_scene_cue = None;
        let Some(spot) = self.spots.nearest(self.cam.position) else {
            let line = "ERROR flyToCamLoc: no spot in the list (addCamLoc); the camera stays".to_string();
            self.log.detail(format!("camera update {}: {line}", self.updates));
            return line;
        };
        let p = self.cam.position;
        self.view = self.start_view();
        let f = Flight::new(p, self.view.roll, spot, aim, seconds, end_roll);
        self.following = false;
        f.begin(&mut self.cam);
        self.places = false;
        let line = format!(
            "flight: N = {} updates from ({:.1}, {:.1}, {:.1}) to the spot ({:.0}, {:.0}, {:.0}), step ({:.2}, {:.2}, {:.2}), roll {:.3} -> {:.3}; aiming at ({:.0}, {:.0}, {:.0}) + 1400; places off, aims {}",
            f.n, p[0], p[1], p[2], spot[0], spot[1], spot[2], f.step[0], f.step[1], f.step[2], self.view.roll, end_roll.unwrap_or(0.0), aim[0], aim[1], aim[2], if self.aims { "on" } else { "off" }
        );
        self.log.detail(format!("camera update {}: {line}", self.updates));
        self.flight = Some(f);
        self.flight_fresh = true;
        line
    }

    pub fn arm_ice_lord_scene_cue(&mut self, at: &str) {
        if at.starts_with("icelord.cs line ") && self.flight.is_some() {
            self.flight_scene_cue = Some(("icelord.cs", "Icelord", 201));
        }
    }

    /// `KQCamera::cutToCamLoc` (rule 3): on the nearest spot at once, then
    /// one follow update. An empty list: nothing, an error.
    pub fn cut_to(&mut self, aim: [f32; 3], roll: f32, ground: &dyn Fn(f32, f32) -> Option<f32>, surface_line: &dyn Fn([f32; 3], [f32; 3]) -> Option<[f32; 3]>) -> String {
        let Some(spot) = self.spots.nearest(self.cam.position) else {
            let line = "ERROR cutToCamLoc: no spot in the list (addCamLoc); the camera stays".to_string();
            self.log.detail(format!("camera update {}: {line}", self.updates));
            return line;
        };
        self.view = self.start_view();
        // Rule 6 (Q172): a running flight goes on from the cut's spot (its
        // count and steps kept); its last update pulls the camera onto the
        // range around the cut's aim point.
        let flying = match self.flight.as_mut() {
            Some(f) => {
                f.aim = aim;
                format!("; the flight goes on ({} of {} updates done), now aiming at the cut's point", f.k, f.n)
            }
            None => String::new(),
        };
        self.following = false;
        kq8_core::camera_flight::cut(&mut self.cam, &mut self.view, spot, aim, roll);
        let scene = CutScene { ground, surface_line };
        let report = self.cam.full_update(Followed {base:aim,facing:0.0}, false, &Input::default(), &scene, Some(&scene), self.places, self.aims);
        let p = self.cam.position;
        self.show_view();
        self.previous = self.current;
        let height = report.height.map_or(String::new(), |h| height_note((h,report.terrain_below)));
        let line = format!(
            "cut to the spot ({:.0}, {:.0}, {:.0}){}; at ({:.1}, {:.1}, {:.1}), view heading {:.3}, tilt {:+.3}, roll {:.3}; places {}, aims {}{height}{flying}",
            spot[0], spot[1], spot[2],
            report.pulled_in.map_or(String::new(), |d| format!(", obstacle pull-in {d:.1}")),
            p[0], p[1], p[2], self.view.heading, self.view.tilt, self.view.roll, self.places, self.aims
        );
        self.log.detail(format!("camera update {}: {line}", self.updates));
        line
    }

    /// Position/roll motion followed by the same full camera calculation.
    fn flight_step(&mut self, input: &mut SyncInput, followed: Followed, lookup: &GroundLookup, view: &Blockers<'_>, shared: &Shared) {
        if std::mem::take(&mut self.flight_fresh) { return; }
        let Some(f) = self.flight.as_mut() else { return; };
        let s = f.advance(&mut self.cam, &mut self.view.roll, &mut self.places);
        let step = f.step;
        let controls = input.for_update(self.cam.mode, false);
        self.full_update(followed, false, &controls, lookup, view, "flight", shared);
        let p = self.cam.position;
        let mut line = format!(
            "camera update {}: flight {}/{}: at ({:.1}, {:.1}, {:.1}), step ({:.2}, {:.2}, {:.2}), roll {:.3}, view heading {:.3}, tilt {:+.3}; places {}, aims {}",
            self.updates, s.k, s.n, p[0], p[1], p[2], step[0], step[1], step[2], self.view.roll, self.cam.heading, self.cam.view_tilt,
            self.places, self.aims
        );
        if s.k >= s.n {
            line += "; last update: its last step, places on and heading idle before the one full update; the flight is over";
            self.flight = None;
            self.completed_scene_cue = self.flight_scene_cue.take();
            self.flight_ended = true;
            if let Some(hold) = self.after_flight.take() {
                self.follow_due = Some(hold);
                line += "; Connor follow notice queued (tile-puzzle.md rule 13)";
            }
        }
        self.log.detail(line);
    }
    /// `handsOff 1` (`anim-scripts.md` rule 21): fixed mode (F11) goes back
    /// to normal mode; the mouse is ignored while it is on (`camera_step`).
    pub fn hands_off(&mut self) -> Option<String> {
        if let Mode::Fixed { .. } = self.cam.mode {
            self.cam.mode = Mode::Normal;
            return Some("fixed camera mode back to normal".into());
        }
        None
    }

    /// `move KQCamera <flags> x y z rx ry rz` (`camera.md` "Shake and
    /// cutscene cameras"): flags bit 1 adds the position, bit 2 adds the
    /// angles to the current view; rx = tilt, rz = heading; the camera
    /// takes that place and view at once. ry (roll) is not drawn (logged).
    pub fn move_to(&mut self, flags: u32, position: [f32; 3], turn: [f32; 3]) -> String {
        let old = self.cam.position;
        let (old_tilt, old_heading) = self.view_now();
        self.cam.position = if flags & 1 != 0 { std::array::from_fn(|k| old[k] + position[k]) } else { position };
        self.cam.placed();
        let (tilt, heading) = if flags & 2 != 0 { (old_tilt + turn[0], old_heading + turn[2]) } else { (turn[0], turn[2]) };
        let dir = view_direction(tilt, heading);
        let p = self.cam.position;
        self.cam.heading = wrap(heading);
        self.cam.view_tilt = tilt;
        self.current = (p, tilt, self.cam.heading);
        self.previous = self.current;
        // A flight under way goes on from here; with "aims" on it turns
        // back to its aim at the next update (flights rule 6).
        self.view = View { tilt, heading, roll: if flags & 2 != 0 { self.view.roll + turn[1] } else { turn[1] }, locked: false };
        self.roll_before = self.view.roll;
        let roll = if turn[1] != 0.0 { format!("; roll {:.3}", self.view.roll) } else { String::new() };
        // While following (camera.md "`move KQCamera` while following"):
        // this place and view stand until the next camera update; its
        // heading then goes by the four states, from this one.
        let held = if self.following && self.flight.is_none() {
            "; still following: stays until the next camera update (tilt set at once, heading by the four states from here)"
        } else {
            ""
        };
        let line = format!(
            "camera moved from ({:.0}, {:.0}, {:.0}) to ({:.0}, {:.0}, {:.0}), view tilt {tilt:.3}, heading {heading:.3} (looks along ({:.3}, {:.3}, {:.3})){roll}{held}",
            old[0], old[1], old[2], p[0], p[1], p[2], dir[0], dir[1], dir[2]
        );
        self.log.detail(format!("camera update {}: {line}", self.updates));
        line
    }
}

/// The height rule on a flight's last update or a cut (Q97: the aim point
/// counts as not moved), for the log.
fn height_note((h, ground): (kq8_core::camera::HeightStep, Option<f32>)) -> String {
    format!(
        "; height rule, aim not moved (Q97): {} (z before it {:.1}; wanted {:.1}; the floor-grid ground here {}{})",
        h.words(),
        h.before,
        h.wanted,
        ground.map_or("none".to_string(), |g| format!("{g:.1}, + 1400 = {:.1}", g + kq8_core::camera::MIN_HEIGHT)),
        match h.then {
            kq8_core::camera::HeightThen::Kept if h.before > h.wanted => format!(", {:.1} above the wanted height: kept", h.before - h.wanted),
            kq8_core::camera::HeightThen::Kept => format!(", {:.1} under the wanted height: kept", h.wanted - h.before),
            _ => String::new(),
        }
    )
}

/// Makes the game camera. `start`: where the world script put `KQCamera`
/// (Q27 d), else behind Connor.
pub fn make(
    connor_at: [f32; 3],
    heading: f32,
    start: Option<[f32; 3]>,
    camera_keys: &[kq8_data::action_map::Binding],
    connor_keys: &[kq8_data::action_map::Binding],
    main_log: &mut Log,
) -> Option<GameCam> {
    use kq8_data::action_map::key_for;
    let position = start.unwrap_or_else(|| {
        let forward = [heading.sin(), -heading.cos()];
        [connor_at[0] - forward[0] * 3000.0, connor_at[1] - forward[1] * 3000.0, connor_at[2] + 1400.0]
    });
    let key = |list: &[kq8_data::action_map::Binding], action: &str, value: f32| key_for(list, action, value).and_then(key_code);
    let mouse = connor_keys
        .iter()
        .find(|b| b.press && b.device == "MOU" && b.action.eq_ignore_ascii_case("MoveCamera"))
        .and_then(|b| match b.key.split_whitespace().next() {
            Some("r") => Some(MouseButton::Right),
            Some("l") => Some(MouseButton::Left),
            _ => None,
        });
    let keys = Keys {
        first_person: key(connor_keys, "CameraFirstPerson", 0.0),
        change_mode: key(camera_keys, "CameraChangeMode", 0.0),
        tilt_up: key(camera_keys, "RotateX", 0.05),
        tilt_down: key(camera_keys, "RotateX", -0.05),
        reset: key(camera_keys, "ResetX", 0.0),
        shift: key(connor_keys, "ModifyDn", 0.0),
        mouse,
    };
    main_log.summary(format!(
        "camera: starts at ({:.0}, {:.0}, {:.0}) ({}); keys: mode {:?}, tilt up {:?}, tilt down {:?}, reset {:?}, modifier {:?}, mouse {:?}",
        position[0],
        position[1],
        position[2],
        if start.is_some() { "the world script's KQCamera" } else { "behind Connor" },
        keys.change_mode,
        keys.tilt_up,
        keys.tilt_down,
        keys.reset,
        keys.shift,
        keys.mouse
    ));
    let log = match Log::create("camera") {
        Ok(l) => l,
        Err(e) => {
            main_log.summary(format!("camera: cannot create camera.log: {e}"));
            return None;
        }
    };
    let mut cam = Camera::new(position);
    cam.look_at(Camera::aim_for(connor_at));
    let mut g = GameCam {
        first_person: None,
        actor: None,
        previous: (position, cam.view_tilt, cam.heading),
        current: (position, cam.view_tilt, cam.heading),
        glide_from: None,
        roll_before: 0.0,
        cam,
        keys,
        mouse: Vec2::ZERO,
        look_up: 0.0,
        mouse_was_held: false,
        pressed_mode: false,
        pressed_reset: false,
        reset_keys: Vec::new(),
        reset_mouse: false,
        updates: 0,
        log,
        following: true,
        spots: Spots::default(),
        flight: None,
        flight_scene_cue: None,
        completed_scene_cue: None,
        flight_ended: false,
        flight_fresh: false,
        view: View { tilt: DEFAULT_TILT, heading: 0.0, roll: 0.0, locked: false },
        places: true,
        aims: true,
        last_connor: None,
        // STAND-IN (Q27 d): Daventry's start-up script has `KQCamera::follow
        // none`; how the original's camera starts following was not traced.
        // One update on the first tick, as before 3n-1.
        pending: vec!["start (stand-in)"],
        script_moves: Vec::new(),
        around: None,
        skip_next_move: false,
        move_skipped: false,
        after_flight: None,
        follow_due: None,
        shake: Default::default(),
    };
    g.log.detail("update x y z distance_to_aim terrain_below height_above_terrain tilt mode range_min range_max | connor_moving blocked_by hit swing_step swing_left pulled_in inside_building | causes (one line per camera update; a tick without one has no line) | height_step aim_moved_sum wanted start_z before_z | heading_state_before->after error turn left [mouse_offset] [switched] heading view_tilt | centre_line_at_connor (height above his feet where the view's centre line passes him; his box is 1,300 tall)");
    Some(g)
}

/// Gathers mouse movement and key presses between updates; F switches
/// between the game camera and the free one.
// A Bevy system gets everything it uses as arguments; splitting it up
// would not make it clearer.
#[allow(clippy::too_many_arguments)]
pub fn camera_input(
    keys: Res<crate::keyboard_input::GameKeys>,
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    mouse_settings: Option<Res<crate::option_settings::Preferences>>,
    game: Option<ResMut<GameCam>>,
    connor: Option<Res<ConnorSim>>,
    doors: Option<ResMut<DoorSim>>,
    mut choice: ResMut<CameraChoice>,
    mut fly: ResMut<Fly>,
    camera: Query<&Transform, With<Camera3d>>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    shared: Res<Shared>,
    map_drag: Res<crate::gui_view::MapDrag>,
    modern: Option<Res<crate::modern_camera::ModernCamera>>,
    pad: Option<Res<crate::gamepad_input::Pad>>,
) {
    let Some(mut game) = game else { return };
    game.update_input_reset(&keys, &buttons);
    if keys.just_pressed(KeyCode::KeyF) {
        choice.game = !choice.game;
        if !choice.game {
            // The free camera starts where the game camera was looking.
            if let Ok(t) = camera.single() {
                let (yaw, pitch, _) = t.rotation.to_euler(EulerRot::YXZ);
                fly.yaw = yaw;
                fly.pitch = pitch;
            }
        }
        shared.log.lock().unwrap().summary(format!("camera: {}", if choice.game { "game camera (follows Connor)" } else { "free flying camera" }));
    }
    if !choice.game {
        return;
    }
    if game.key_pressed(game.keys.first_person, &keys) || pad.as_ref().is_some_and(|p| p.first_person()) {
        if let (Some(connor), Some(mut doors)) = (connor, doors) {
            let changed = doors.active.world.first_person_key(connor.hands_off || connor.walker.animation_input_lock);
            if changed {
                shared.log.lock().unwrap().summary(format!("CameraFirstPerson: first person {}", doors.active.world.first_person));
            }
        }
    }
    if let (Some(pad), true) = (&pad, game.first_person.is_some()) { game.look_up -= pad.look().y; }
    // The mouse's own movement (not the cursor's place, so a drag doesn't
    // stop at the window's edge: our method) as a share of the window.
    // M6 6d-4: not while a drag that started on the magic map runs.
    // The Modern camera has the mouse while it draws.
    let modern = modern.is_some_and(|m| m.driving());
    if let (true, Ok(w)) = (game.mouse_held(&buttons) && map_drag.0.is_none() && !modern, windows.single()) {
        let settings = mouse_settings.as_ref().map_or(
            kq8_core::mouse_menu::MouseSettings::default(),|settings|settings.mouse);
        game.mouse += camera_mouse_fraction(motion.delta,w,settings);
    }
    if game.key_pressed(game.keys.change_mode, &keys) {
        game.pressed_mode = true;
    }
    if game.key_pressed(game.keys.reset, &keys) {
        game.pressed_reset = true;
    }
}

fn camera_mouse_fraction(delta: Vec2, window: &Window,
    settings: kq8_core::mouse_menu::MouseSettings) -> Vec2 {
    if window.width() <= 0.0 || window.height() <= 0.0 { return Vec2::ZERO; }
    delta / Vec2::new(window.width(),window.height()) * settings.camera_gain()
}


impl GameCam {
    #[allow(clippy::too_many_arguments)]
    fn full_update(&mut self, followed: Followed, moved: bool, input: &Input, lookup: &GroundLookup, view: &Blockers<'_>, cause: &str, shared: &Shared) {
        let base=followed.base;
        let report = self.cam.full_update(followed, moved, input, &lookup.0, Some(view), self.places, self.aims);
        // Check from the numbers: is the camera inside a building's solid?
        let inside: Vec<&str> = view.buildings.iter().filter(|b| b.solid_at(self.cam.position)).map(|b| b.name.as_str()).collect();
        self.show_view();
        if let (Some(first), Some(actor)) = (self.first_person.as_mut(), self.actor) {
            let vertical = if input.mouse_held {
                // The viewer reports mouse down as positive; it tilts the eye down.
                first.mouse_vertical -= input.mouse_forward;
                Some(first.mouse_vertical)
            } else {
                first.mouse_vertical = 0.0;
                None
            };
            let pose = first.eye.full_update(actor.base, actor.angles, actor.support,
                self.cam.retained_horizontal_motion(followed.base), vertical, input.tilt_keys, input.reset_tilt);
            self.show_eye(pose);
            self.log.detail(format!("camera tick {}: first person {cause}: eye {:?}, angles {:?}, support {:?}",
                self.updates, pose.eye, pose.angles, actor.support));
        }
        let p = self.cam.position;
        let line = format!(
            "{} {:.1} {:.1} {:.1} {:.1} {} {} {:.3} {} {} {} | {} {} {} {} {} {} {} | {} | {} | {} {:.3} {:+.3} | {}",
            self.updates,
            p[0],
            p[1],
            p[2],
            report.distance,
            report.terrain_below.map_or("none".into(), |t| format!("{t:.1}")),
            report.terrain_below.map_or("none".into(), |t| format!("{:.1}", p[2] - t)),
            self.cam.tilt,
            match self.cam.mode {
                Mode::Normal => "normal".to_string(),
                Mode::Fixed { distance } => format!("fixed({distance:.0})"),
            },
            self.cam.range.0,
            self.cam.range.1,
            report.moving,
            report.blocked.as_ref().map_or("-".to_string(), |(_, w)| w.replace(' ', "_")),
            report.blocked.as_ref().map_or("-".to_string(), |(h, _)| format!("({:.0},{:.0},{:.0})", h[0], h[1], h[2])),
            report.swing.map_or("-".to_string(), |(s, _)| format!("{s:.3}")),
            report.swing.map_or("-".to_string(), |(_, l)| format!("{l:.3}")),
            report.pulled_in.map_or("-".to_string(), |d| format!("{d:.1}")),
            if inside.is_empty() { "-".to_string() } else { inside.join(",") },
            cause,
            report.height.map_or("-".to_string(), |h| format!("{} {:.1} {:.1} {:.1} {:.1}", h.words(), h.sum, h.wanted, h.start, h.before)),
            report.heading.map_or("-".to_string(), |h| h.words()),
            self.cam.heading,
            self.cam.view_tilt,
            kq8_core::camera::centre_line_height(p, self.cam.view_tilt, self.cam.heading, base).map_or("-".to_string(), |h| format!("{h:.0}"))
        );
        self.log.detail(line);
        if !report.events.is_empty() {
            let mut main = shared.log.lock().unwrap();
            for e in report.events {
                main.detail(format!("camera update {}: {e}", self.updates));
            }
        }
    }
}

/// One camera update, right after Connor's (fixed 15 per second).
#[allow(clippy::too_many_arguments)]
pub fn camera_step(
    game: Option<ResMut<GameCam>>,
    sim: Option<Res<ConnorSim>>,
    lookup: Option<Res<GroundLookup>>,
    buildings: Option<Res<Buildings>>,
    blockers: Option<Res<ViewBlockerSet>>,
    mut doors: Option<ResMut<DoorSim>>,
    keys: Res<crate::keyboard_input::GameKeys>,
    buttons: Res<ButtonInput<MouseButton>>,
    choice: Res<CameraChoice>,
    route_aim: Res<crate::door_view::AimAt>,
    shared: Res<Shared>,
    modern: Option<ResMut<crate::modern_camera::ModernCamera>>,
) {
    let (Some(mut game), Some(sim), Some(lookup)) = (game, sim, lookup) else { return };
    let g = &mut *game;
    g.updates += 1;
    g.roll_before = g.view.roll;
    let actor = ActorFrame {
        base: sim.mover.position, angles: kq8_data::objects::angles_of(sim.turn_matrix()),
        support: sim.mover.support_normal,
    };
    g.actor = Some(actor);
    if let Some(doors) = doors.as_ref() {
        g.perspective(doors.active.world.first_person, actor);
    }
    // A gliding move since the last tick (the rope climb) is drawn from
    // where the camera was before it.
    g.previous = match g.glide_from.take() {
        Some(from) => {
            let (a, b) = (from.0, g.current.0);
            g.log.detail(format!("camera tick {}: drawn gliding from ({:.0}, {:.0}, {:.0}) to ({:.0}, {:.0}, {:.0}) over this update (the rope climb; ours)", g.updates, a[0], a[1], a[2], b[0], b[1], b[2]));
            from
        }
        None => g.current,
    };
    // "Connor moved" (camera.md "When the camera updates at all" item 1):
    // his position or facing changed since the last tick. Our camera runs
    // after Connor's update and this tick's scripts, so the update it
    // causes comes after a trap's `move KQCamera` (the note's queue).
    let now = (sim.mover.position, sim.walker.heading);
    // M4 4e-5: around a conversation partner, Connor's moves don't count.
    let mut moved = g.last_connor.is_some_and(|l| connor_moved(l, now)) && g.around.is_none();
    g.last_connor = Some(now);
    // ropeandhook.md rule 9 (Q147 c): the first move after the rope was
    // taken at the top is not followed; the flag goes.
    if moved && g.following && std::mem::take(&mut g.skip_next_move) {
        moved = false;
        g.move_skipped = true;
        g.log.detail(format!("camera tick {}: Connor's first move since the rope was taken at the top: not followed, the camera stays (ropeandhook.md rule 9); the flag is cleared", g.updates));
    }
    let script_moves = std::mem::take(&mut g.script_moves);
    g.update_input_reset(&keys, &buttons);
    let held = |k: Option<KeyCode>| choice.game && g.key_held(k, &keys);
    // A walking route can orbit from the player's current position until
    // its intended click is visible. Use the normal bound drag input.
    let orbit = route_aim.orbit && g.first_person.is_none()
        && choice.game && !sim.hands_off && g.keys.mouse.is_some();
    let input = Input {
        mouse_held: orbit || (choice.game && !sim.hands_off && g.mouse_held(&buttons)),
        mouse_x: -g.mouse.x + if orbit { 0.02 * route_aim.orbit_direction } else { 0.0 },
        mouse_forward: g.mouse.y,
        shift: held(g.keys.shift),
        tilt_keys: i8::from(held(g.keys.tilt_up)) - i8::from(held(g.keys.tilt_down)),
        reset_tilt: g.pressed_reset,
        change_mode: g.pressed_mode,
    };
    g.mouse = Vec2::ZERO;
    let look_up = std::mem::take(&mut g.look_up);
    let looked = look_up != 0.0 && !sim.hands_off;
    if let (true, Some(first)) = (looked, g.first_person.as_mut()) { first.eye.look(look_up); }
    g.pressed_mode = false;
    g.pressed_reset = false;
    let mut controls = SyncInput::new(input);
    controls.first_person = g.first_person.is_some();
    let mut pending = std::mem::take(&mut g.pending);
    let live_actor = Followed {base:g.around.unwrap_or(sim.mover.position),facing:sim.walker.heading};
    let centered = input.reset_tilt && g.first_person.is_none() && g.following
        && !sim.hands_off && !sim.walker.animation_input_lock;
    if centered {
        g.cam.center_behind(live_actor);
        pending.push("center_camera");
        g.log.detail(format!("camera tick {}: Center Camera put the view behind Connor at {:?}",
            g.updates, g.cam.position));
    }
    let view = view_blockers(&lookup.0,buildings.as_deref(),blockers.as_deref(),doors.as_deref());
    if !script_moves.is_empty() {
        g.log.detail(format!("camera tick {}: script's move Connor ({}): {}",g.updates,script_moves.join("; "),
            if moved && g.following { "queued moved full update before this Rust camera sync" } else { "no followed moved notification" }));
    }
    if (g.following && (!pending.is_empty() || moved)) || pending.contains(&"setHeight") {
        if pending.contains(&"start (stand-in)") {
            g.cam.look_at(Camera::aim_for(live_actor.base));
        }
        if !pending.is_empty() { g.cam.not_moved(live_actor.base); }
        g.cam.record_actor(live_actor,true);
        let mut causes: Vec<String> = pending.iter().map(|s| s.replace(' ',"_")).collect();
        if moved { causes.push(if script_moves.is_empty() { "moved".into() } else { "moved(script)".into() }); }
        let sample = controls.for_update(g.cam.mode,false);
        g.full_update(live_actor,true,&sample,&lookup,&view,&causes.join(","),&shared);
    } else {
        g.cam.record_actor(live_actor,false);
    }
    // The ordinary moved notification above retains this Rust schedule's
    // phase. Q193 does not establish a universal original timer deadline.
    // Inside the sync the documented order is exact: stillness, one shake
    // sample, flight OR turn-back, then held Page tilt/zoom.
    let followed = g.cam.followed(live_actor);
    if g.cam.tick(false,followed.base,input.mouse_held) {
        g.log.detail(format!("camera tick {}: fourth sync after age zero: still; previous actor reset",g.updates));
    }
    if g.shake_sync() {
        let sample = controls.for_update(g.cam.mode,false);
        g.full_update(followed,false,&sample,&lookup,&view,"shake",&shared);
    }
    if g.flight.is_some() {
        g.flight_step(&mut controls,followed,&lookup,&view,&shared);
    } else if g.cam.turn_back {
        let sample = controls.for_update(g.cam.mode,false);
        g.full_update(followed,false,&sample,&lookup,&view,"turn_back",&shared);
    }
    let mouse_moved = input.mouse_held && (input.mouse_x != 0.0 || input.mouse_forward != 0.0);
    let pressed_or_released = std::mem::replace(&mut g.mouse_was_held,input.mouse_held) != input.mouse_held;
    let page_update = input.tilt_keys != 0 && !(g.first_person.is_none() && matches!(g.cam.mode,Mode::Fixed {..}) && input.mouse_held);
    // Mouse/change/reset events can provide the only full update in a sync.
    // If another cause already consumed them, only Page requests another.
    let player_update = page_update || (!controls.consumed && (mouse_moved || looked || pressed_or_released || input.reset_tilt || input.change_mode));
    if player_update {
        let sample = controls.for_update(g.cam.mode,true);
        g.full_update(followed,false,&sample,&lookup,&view,"player",&shared);
    }
    if let Some(hold) = g.follow_due.take() {
        g.follow(true,sim.mover.position);
        g.set_hold(hold);
    }
    if let Some((script, owner, cue)) = g.completed_scene_cue.take() {
        if let Some(doors) = doors.as_deref_mut() {
            doors.active.run_script(script, &[owner.into(), "Cue".into(), cue.to_string()]);
            g.log.detail(format!("camera update {}: completed Ice Lord scene flight: {owner} Cue {cue}", g.updates));
        }
    }
    if centered {
        g.previous = g.current;
        g.glide_from = None;
    }
    if let Some(mut modern) = modern { modern.hand_over(g); }
    let ended = std::mem::take(&mut g.flight_ended);
    if let Some(doors) = doors.as_deref_mut() {
        doors.active.world.camera_at = Some(g.cam.position);
        if ended { doors.active.world.camera_flight_ended(); }
    }
}
/// Draws the view from the game camera, blended between its last two
/// updates: from its position, along its view heading and tilt.
pub fn camera_draw(
    game: Option<Res<GameCam>>,
    choice: Res<CameraChoice>,
    fixed: Res<Time<Fixed>>,
    mut camera: Query<&mut Transform, With<Camera3d>>,
) {
    let Some(game) = game else { return };
    if !choice.game {
        return;
    }
    let Ok(mut t) = camera.single_mut() else { return };
    let a = fixed.overstep_fraction();
    let (p0, t0, h0) = game.previous;
    let (p1, t1, h1) = game.current;
    let p: [f32; 3] = std::array::from_fn(|i| p0[i] + (p1[i] - p0[i]) * a);
    // The heading the short way round.
    let dir = view_direction(t0 + (t1 - t0) * a, h0 + wrap(h1 - h0) * a);
    let eye = Vec3::from(to_bevy(p, [0.0; 3]));
    let aim = Vec3::from(to_bevy(std::array::from_fn(|i| p[i] + dir[i] * 1000.0), [0.0; 3]));
    if (aim - eye).length() * UNITS_PER_METRE < 1.0 {
        return;
    }
    *t = Transform::from_translation(eye).looking_at(aim, Vec3::Y);
    // camera.md rules 3-4 (G-2): the roll, about the line of sight. Which
    // way: the user's check in the original (`azrieltp.cs` `flyToCamLoc …
    // -.6`), G-5: G-2's sign turned it the wrong way, so the roll is
    // turned the other way round here.
    let roll = game.roll_before + (game.view.roll - game.roll_before) * a;
    if roll != 0.0 {
        t.rotate_local_z(-roll);
    }
}

fn onoff(on: bool) -> &'static str {
    if on {
        "on"
    } else {
        "off"
    }
}

#[cfg(test)]
mod sync_input_tests {
    use super::*;

    #[test]
    fn camera_sensitivity_is_twenty_five_percent_faster_at_every_setting() {
        use kq8_core::mouse_menu::MouseSettings;
        let window = Window { resolution: [800,600].into(), ..default() };
        let delta = Vec2::new(80.0,60.0);
        let original = delta / Vec2::new(window.width(),window.height());
        assert_eq!(camera_mouse_fraction(delta,&window,MouseSettings::default()),original*1.25);
        assert_eq!(camera_mouse_fraction(delta,&window,
            MouseSettings { camera_sensitivity_percent: 25, ..Default::default() }),original*0.3125);
        assert_eq!(camera_mouse_fraction(delta,&window,
            MouseSettings { camera_sensitivity_percent: 200, ..Default::default() }),original*2.5);
    }

    #[test]
    fn extra_full_updates_consume_mouse_and_fixed_zoom_once_but_defer_normal_page_tilt() {
        let mut controls = SyncInput::new(Input {mouse_held:true,mouse_x:0.2,mouse_forward:0.3,tilt_keys:1,reset_tilt:true,..Input::default()});
        let first = controls.for_update(Mode::Normal,false);
        assert_eq!((first.mouse_x,first.mouse_forward,first.tilt_keys),(0.2,0.3,0));
        assert!(first.reset_tilt);
        let next = controls.for_update(Mode::Normal,false);
        assert_eq!((next.mouse_x,next.mouse_forward,next.tilt_keys),(0.0,0.0,0));
        assert!(next.mouse_held && !next.reset_tilt);
        let page = controls.for_update(Mode::Normal,true);
        assert_eq!(page.tilt_keys,1);
        let mut controls = SyncInput::new(Input {tilt_keys:1,..Input::default()});
        assert_eq!(controls.for_update(Mode::Fixed {distance:3000.0},false).tilt_keys,1);
        assert_eq!(controls.for_update(Mode::Fixed {distance:3000.0},false).tilt_keys,0);
        assert_eq!(controls.for_update(Mode::Fixed {distance:3000.0},true).tilt_keys,0);
        let mut controls = SyncInput::new(Input {change_mode:true,tilt_keys:-1,..Input::default()});
        assert_eq!(controls.for_update(Mode::Normal,false).tilt_keys,-1);
        let later = controls.for_update(Mode::Fixed {distance:3000.0},true);
        assert!(!later.change_mode); assert_eq!(later.tilt_keys,0);
    }
}
