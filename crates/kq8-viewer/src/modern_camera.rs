//! The Modern camera and its crosshair (M8, ours; docs/DESIGN.md "M8 modern
//! third-person camera"). The original camera (`game_camera`) keeps running
//! at 15 updates per second; this replaces what is drawn, every frame, and
//! hands its view back so scripts, cutscenes and saves start from it.

use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll};
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorIcon, CursorOptions, CustomCursor, PrimaryWindow};
use kq8_core::camera::{view_direction, wrap};
use kq8_core::mouse_menu::CameraStyle;
use kq8_core::orbit_camera::{Pose, Rig};

use crate::connor_view::ConnorSim;
use crate::door_view::{CrosshairTarget, DoorSim};
use crate::game_camera::{view_blockers, CameraChoice, GameCam};
use crate::gui_view::Gui;
use crate::log::Log;
use crate::terrain_view::{Buildings, GroundLookup, ObjectColliders, ViewBlockerSet};
use crate::to_bevy;

/// Seconds to glide from another camera's view to this one.
const BLEND_SECONDS: f32 = 0.35;
/// Another camera's heading this close to the last one here is the same view.
const SAME_VIEW: f32 = 0.3;
/// The crosshair looks for a target this often (seconds).
const TARGET_EVERY: f32 = 1.0 / 15.0;

#[derive(Resource)]
pub struct ModernCamera {
    /// `--camera`, or Classic in timed test runs; else the player's setting.
    forced: Option<CameraStyle>,
    /// Timed test runs never take the desktop's real pointer.
    unattended: bool,
    /// The style in use, also while another camera draws.
    style: CameraStyle,
    rig: Rig,
    /// It draws the view now.
    driving: bool,
    /// The mouse turns the view and clicks act at the crosshair.
    captured: bool,
    /// The player asked for the pointer (Z or the middle button).
    pointer_free: bool,
    /// The pointer must be shown again once no film hides it.
    give_back: bool,
    pose: Option<Pose>,
    blend: Option<(Transform, f32)>,
    /// A world just came in: its first view is a cut, not a glide.
    arriving: bool,
    /// Script shake, as (tilt, heading).
    shake: [f32; 2],
    shake_drawn: [f32; 2],
    target: CrosshairTarget,
    since_target: f32,
    since_log: f32,
    log: Option<Log>,
}

impl ModernCamera {
    pub fn new(asked: Option<CameraStyle>, unattended: bool) -> Self {
        ModernCamera {
            forced: asked.or(unattended.then_some(CameraStyle::Classic)),
            unattended, style: CameraStyle::Classic, rig: Rig::default(), driving: false, captured: false, pointer_free: false,
            give_back: false, pose: None, blend: None, arriving: true, shake: [0.0; 2], shake_drawn: [0.0; 2],
            target: CrosshairTarget::Nothing, since_target: 0.0, since_log: 0.0,
            log: Log::create("modern-camera").ok(),
        }
    }

    pub fn driving(&self) -> bool { self.driving }
    pub fn captured(&self) -> bool { self.captured }
    /// The player chose the Modern style, so its controls apply.
    pub fn modern_style(&self) -> bool { self.style == CameraStyle::Modern }

    pub fn pointer_free(&self) -> bool { self.pointer_free }

    /// What Interact would act on now, if it is in reach.
    pub fn in_reach(&self) -> Option<&str> {
        match &self.target {
            CrosshairTarget::InReach(name) if self.driving && self.captured => Some(name),
            _ => None,
        }
    }

    /// The view's heading while Connor moves relative to it.
    pub fn steer_heading(&self) -> Option<f32> {
        self.driving.then_some(self.rig.yaw)
    }

    /// Clicks through the view start past what stands between it and Connor.
    pub fn pick_start(&self) -> f32 {
        self.pose.as_ref().filter(|_| self.driving).map_or(0.0, |p| p.pick_start)
    }

    fn note(&mut self, line: String) {
        if let Some(log) = &mut self.log { log.detail(line); }
    }

    /// After the original camera's update: put it where this one is.
    pub fn hand_over(&mut self, game: &mut GameCam) {
        if !self.driving { return; }
        if let Some(p) = &self.pose {
            if let Some(shake) = game.adopt(p.eye, p.tilt, p.heading) { self.shake = shake; }
        }
    }
}

fn set_cursor(options: &mut Mut<CursorOptions>, captured: bool) {
    let grab = if captured { CursorGrabMode::Locked } else { CursorGrabMode::None };
    if options.grab_mode != grab { options.grab_mode = grab; }
    if options.visible == captured { options.visible = !captured; }
}

/// Before the other input: who draws, who has the mouse, and turning.
#[allow(clippy::too_many_arguments)]
pub fn input(
    mut modern: ResMut<ModernCamera>,
    game: Option<Res<GameCam>>,
    connor: Option<Res<ConnorSim>>,
    gui: Option<Res<Gui>>,
    preferences: Option<Res<crate::option_settings::Preferences>>,
    choice: Option<Res<CameraChoice>>,
    keys: Res<crate::keyboard_input::GameKeys>,
    buttons: Res<ButtonInput<MouseButton>>,
    (motion, scroll): (Res<AccumulatedMouseMotion>, Res<AccumulatedMouseScroll>),
    map_drag: Res<crate::gui_view::MapDrag>,
    mut window: Query<(&mut Window, &mut CursorOptions), With<PrimaryWindow>>,
    camera: Query<&Transform, With<Camera3d>>,
    (change, mut seen): (Res<crate::world_build::WorldChange>, Local<u64>),
    pad: Option<Res<crate::gamepad_input::Pad>>,
) {
    let m = &mut *modern;
    let fresh = crate::world_build::new_world(&change, &mut seen);
    let mouse = preferences.as_ref().map_or(Default::default(), |p| p.mouse);
    let style = m.forced.unwrap_or(mouse.camera_style);
    m.style = style;
    let (Some(game), Some(connor)) = (game, connor) else { return };
    m.arriving |= fresh;
    let was = m.driving && !fresh;
    m.driving = style == CameraStyle::Modern && choice.is_some_and(|c| c.game) && game.free_for_modern();
    if m.driving && !was {
        let (_, mut tilt, mut heading) = game.drawn();
        let arriving = std::mem::take(&mut m.arriving);
        if !arriving {
            // The original camera aims at Connor himself, not past his
            // shoulder: taking its angles each time would add up.
            tilt = m.rig.tilt;
            if wrap(heading - m.rig.yaw).abs() < SAME_VIEW { heading = m.rig.yaw; }
        }
        m.rig.take_over(heading, tilt);
        m.pose = None;
        m.blend = camera.single().ok().filter(|_| !arriving).map(|t| (*t, 0.0));
        m.note(format!("connor update {}: the Modern camera takes over, heading {heading:.3}{}", connor.updates, if arriving { " (new world)" } else { "" }));
    } else if was && !m.driving {
        m.note(format!("connor update {}: the original camera draws (a script, another view or the setting)", connor.updates));
    }

    if let Some(gui) = &gui {
        // The bars slide after this system: the key flips what is shown now.
        if gui.bar_key_pressed(&keys) { m.pointer_free = !gui.panels.bottom_shown(); }
    }
    if buttons.just_pressed(MouseButton::Middle) { m.pointer_free = !m.pointer_free; }
    // A gamepad has no use for a free pointer in play.
    if pad.as_ref().is_some_and(|p| p.touched()) { m.pointer_free = false; }
    let map = gui.as_ref().is_some_and(|g| g.panels.shown(kq8_core::panels::Panel::Map));
    let Ok((mut window, mut cursor)) = window.single_mut() else { return };
    let captured = m.driving && !m.pointer_free && !map && (window.focused || m.unattended);
    let taken = captured && !m.captured;
    if captured != m.captured {
        m.captured = captured;
        m.note(format!("connor update {}: the mouse {}", connor.updates, if captured { "turns the view (crosshair)" } else { "moves the pointer" }));
        // The pointer comes back in the middle, away from the top bar's edge.
        if !m.unattended && window.focused {
            let middle = Vec2::new(window.width(), window.height()) / 2.0;
            window.set_cursor_position(Some(middle));
        }
    }
    if !m.unattended && (style == CameraStyle::Modern || m.give_back) {
        set_cursor(&mut cursor, captured);
        m.give_back = captured;
    }
    if !m.driving || connor.hands_off { return; }

    let dragging = buttons.pressed(MouseButton::Right) && map_drag.0.is_none();
    // The movement that arrives as the mouse is taken is the pointer's jump.
    if (m.captured && !taken) || (!m.captured && dragging) {
        let share = motion.delta / window.height().max(1.0) * mouse.camera_gain();
        m.rig.look(share.x, share.y);
    }
    if let Some(look) = pad.map(|p| p.look()).filter(|_| m.captured) { m.rig.turn(look.x, look.y); }
    // The wheel alone chooses the item in use (`keyboard_input`).
    if m.captured && scroll.delta.y != 0.0 && keys.modify_held() {
        let notches = crate::keyboard_input::wheel_notches(&scroll).clamp(-5.0, 5.0);
        m.rig.zoom_by(notches);
        m.note(format!("connor update {}: the wheel zooms by {notches}", connor.updates));
    }
    if game.centre_pressed(&keys) { m.rig.centre_behind(connor.walker.heading); }
}

/// While the game does not run (menus, films, questions, loading): give the
/// pointer back and hide the crosshair.
pub fn release(
    mut modern: ResMut<ModernCamera>,
    menu: Option<Res<crate::startup_menu::Menu>>,
    mut cursor: Query<&mut CursorOptions, With<PrimaryWindow>>,
    mut marks: Query<&mut Visibility, With<Mark>>,
) {
    modern.captured = false;
    for mut v in &mut marks { v.set_if_neq(Visibility::Hidden); }
    if !modern.give_back { return; }
    let Ok(mut cursor) = cursor.single_mut() else { return };
    if cursor.grab_mode != CursorGrabMode::None { cursor.grab_mode = CursorGrabMode::None; }
    // A film hides the pointer itself and restores what it found.
    if menu.is_some_and(|m| m.plays_movie()) { return; }
    cursor.visible = true;
    modern.give_back = false;
}

/// After the original camera's drawing: the Modern view, and what the
/// crosshair points at.
#[allow(clippy::too_many_arguments)]
pub fn draw(
    mut modern: ResMut<ModernCamera>,
    game: Option<Res<GameCam>>,
    connor: Option<Res<ConnorSim>>,
    doors: Option<Res<DoorSim>>,
    lookup: Option<Res<GroundLookup>>,
    (buildings, blockers, objects): (Option<Res<Buildings>>, Option<Res<ViewBlockerSet>>, Option<Res<ObjectColliders>>),
    (time, fixed): (Res<Time>, Res<Time<Fixed>>),
    mut camera: Query<&mut Transform, With<Camera3d>>,
) {
    let m = &mut *modern;
    if !m.driving { return; }
    let (Some(game), Some(connor), Some(lookup)) = (game, connor, lookup) else { return };
    let Ok(mut transform) = camera.single_mut() else { return };
    let dt = time.delta_secs();
    let base = connor.drawn_position(fixed.overstep_fraction());
    let view = view_blockers(&lookup.0, buildings.as_deref(), blockers.as_deref(), doors.as_deref());
    let pose = m.rig.place(base, game.farthest(), dt, &view);
    // The shake arrives 15 times a second; smooth the steps.
    let t = 1.0 - (-30.0 * dt).exp();
    for k in 0..2 { m.shake_drawn[k] += (m.shake[k] - m.shake_drawn[k]) * t; }
    let dir = view_direction(pose.tilt + m.shake_drawn[0], pose.heading + m.shake_drawn[1]);
    let eye = Vec3::from(to_bevy(pose.eye, [0.0; 3]));
    let ahead = Vec3::from(to_bevy(dir, [0.0; 3]));
    let mut now = Transform::from_translation(eye).looking_to(ahead, Vec3::Y);
    if let Some((from, spent)) = m.blend.take() {
        let spent = spent + dt;
        if spent < BLEND_SECONDS {
            let x = spent / BLEND_SECONDS;
            let x = x * x * (3.0 - 2.0 * x);
            now.translation = from.translation.lerp(now.translation, x);
            now.rotation = from.rotation.slerp(now.rotation, x);
            m.blend = Some((from, spent));
        }
    }
    *transform = now;

    m.since_target += dt;
    if m.since_target >= TARGET_EVERY {
        m.since_target = 0.0;
        let target = match (&doors, m.captured) {
            (Some(doors), true) => {
                let origin = std::array::from_fn(|k| pose.eye[k] + dir[k] * pose.pick_start);
                doors.crosshair_target(origin, dir, &connor,
                    objects.as_deref().map_or(&[][..], |o| &o.0[..]), buildings.as_deref().map_or(&[][..], |b| &b.0[..]))
            }
            _ => CrosshairTarget::Nothing,
        };
        if target != m.target {
            m.note(format!("connor update {}: crosshair {:?} -> {target:?}", connor.updates, m.target));
            m.target = target;
        }
    }
    m.since_log += dt;
    if m.since_log >= 1.0 {
        m.since_log = 0.0;
        let ground = lookup.0.height_at(pose.eye[0], pose.eye[1]).map_or("none".into(), |g| format!("{:.0}", pose.eye[2] - g.height));
        let inside = view.inside_building(pose.eye).unwrap_or_else(|| "-".into());
        m.note(format!("connor update {}: eye ({:.0}, {:.0}, {:.0}), {ground} above ground, heading {:.3}, tilt {:.3}, distance {:.0}, blocked by {}, inside {inside}; Connor heading off view {:.3}, captured {}",
            connor.updates, pose.eye[0], pose.eye[1], pose.eye[2], pose.heading, pose.tilt, pose.distance,
            pose.blocked.as_deref().unwrap_or("-"), wrap(connor.walker.heading - pose.heading - std::f32::consts::PI), m.captured));
    }
    m.pose = Some(pose);
}

/// The crosshair's parts.
#[derive(Component, Clone, Copy, PartialEq)]
pub enum Mark { Dot, Ring, Held }

const DOT: f32 = 4.0;
const RING: f32 = 24.0;
const HELD: f32 = 32.0;

/// From the crosshair's middle to where the button hints start: right of
/// the picture of the item in use, if there is one.
pub fn held_corner(held: bool) -> Vec2 {
    Vec2::new(RING / 2.0 + if held { HELD } else { 0.0 } + 6.0, RING / 2.0)
}

pub fn setup(mut commands: Commands) {
    let node = |size: f32, border: f32| Node {
        position_type: PositionType::Absolute,
        width: Val::Px(size), height: Val::Px(size),
        border: UiRect::all(Val::Px(border)),
        border_radius: BorderRadius::MAX,
        ..default()
    };
    commands.spawn((node(DOT, 0.0), BackgroundColor(Color::WHITE), Visibility::Hidden, Mark::Dot));
    commands.spawn((node(RING, 2.0), BorderColor::all(Color::WHITE), Visibility::Hidden, Mark::Ring));
    commands.spawn((Node { position_type: PositionType::Absolute, ..default() }, ImageNode::default(), Visibility::Hidden, Mark::Held));
}

pub fn draw_crosshair(
    modern: Res<ModernCamera>,
    gui: Option<Res<Gui>>,
    camera: Query<&Camera, With<Camera3d>>,
    icon: Query<&CursorIcon, With<PrimaryWindow>>,
    images: Res<Assets<Image>>,
    mut marks: Query<(&Mark, &mut Node, &mut Visibility, &mut BackgroundColor, &mut BorderColor, Option<&mut ImageNode>)>,
) {
    let centre = camera.single().ok().and_then(|c| c.logical_viewport_rect()).map(|r| r.center());
    let shown = modern.driving && modern.captured;
    let ring = match modern.target {
        CrosshairTarget::Nothing => None,
        CrosshairTarget::TooFar(_) => Some(Color::srgba(0.75, 0.75, 0.75, 0.6)),
        CrosshairTarget::InReach(_) => Some(Color::srgb(1.0, 0.82, 0.25)),
        CrosshairTarget::Enemy(_) => Some(Color::srgb(0.95, 0.2, 0.15)),
    };
    for (mark, mut node, mut visible, mut fill, mut border, image) in &mut marks {
        let (mut on, mut corner) = (shown, Vec2::ZERO);
        match mark {
            Mark::Dot => {
                corner = Vec2::splat(-DOT / 2.0);
                fill.set_if_neq(BackgroundColor(ring.unwrap_or(Color::srgba(1.0, 1.0, 1.0, 0.8))));
            }
            Mark::Ring => {
                corner = Vec2::splat(-RING / 2.0);
                on &= ring.is_some();
                if let Some(c) = ring { border.set_if_neq(BorderColor::all(c)); }
            }
            Mark::Held => {
                on &= gui.as_ref().is_some_and(|g| g.holds_item());
                let held = icon.single().ok().and_then(|i| match i {
                    CursorIcon::Custom(CustomCursor::Image(i)) => Some(i.handle.clone()),
                    _ => None,
                });
                if let (true, Some(handle), Some(mut image)) = (on, held, image) {
                    corner = Vec2::splat(RING / 2.0);
                    let size = images.get(&handle).map_or(Vec2::splat(HELD), |i| i.size_f32());
                    let size = size * (HELD / size.max_element().max(1.0));
                    (node.width, node.height) = (Val::Px(size.x), Val::Px(size.y));
                    if image.image != handle { image.image = handle; }
                } else {
                    on = false;
                }
            }
        }
        if let (true, Some(c)) = (on, centre) {
            let at = c + corner;
            if node.left != Val::Px(at.x) || node.top != Val::Px(at.y) {
                (node.left, node.top) = (Val::Px(at.x), Val::Px(at.y));
            }
        }
        visible.set_if_neq(if on && centre.is_some() { Visibility::Inherited } else { Visibility::Hidden });
    }
}

#[cfg(test)]
#[path = "modern_camera_tests.rs"]
mod tests;
