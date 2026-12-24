//! Reads the gamepad (M8, ours; docs/DESIGN.md "M8 gamepad") and passes it
//! on as what the game already takes: named actions, the original keys, the
//! left mouse button and the menus' keys. The rules are in
//! `kq8_core::gamepad`.

use bevy::input::gamepad::{
    GamepadConnection, GamepadConnectionEvent, GamepadInput, RawGamepadAxisChangedEvent,
    RawGamepadButtonChangedEvent, RawGamepadEvent,
};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use kq8_core::controls::Action;
use kq8_core::gamepad::{self, Inventory, Button, Effect, MenuKey, Place, Walk};
use kq8_core::weapons::WeaponMode;

use crate::connor_view::ConnorSim;
use crate::door_view::DoorSim;
use crate::gui_view::{Gui, KeyAt};
use crate::log::Log;
use crate::modern_camera::ModernCamera;
use crate::startup_menu::Menu;
use crate::world_build::WorldChange;

/// The pointer at full travel, window heights per second.
const POINTER_SPEED: f32 = 1.1;
/// The map at full travel: layout pixels per second, and the zoom's
/// sideways drag (64 pixels double it).
const MAP_SLIDE: f32 = 420.0;
const MAP_ZOOM: f32 = 96.0;
/// A held D-pad repeats in the menus after this long, then this often.
const REPEAT_AFTER: f32 = 0.4;
const REPEAT_EVERY: f32 = 0.08;

#[derive(Resource)]
pub struct Pad {
    /// Timed test runs take only the made-up controller of `--key pad:`.
    unattended: bool,
    scripted: Option<Entity>,
    known: Vec<(Entity, String)>,
    place: Place,
    down: Vec<Button>,
    /// What each held button started; it lasts until the button is let go
    /// or the place changes.
    held: Vec<(Button, Effect)>,
    /// The last button pressed and when, for two quick presses.
    last_press: Option<(Button, f64)>,
    repeat_in: f32,
    /// The stick moved the pointer after the last D-pad press.
    by_pointer: bool,
    pointer: Option<Vec2>,
    /// The controller was used after the keyboard.
    in_use: bool,
    keys_down: Vec<KeyCode>,
    click_down: bool,
    since_log: f32,
    log: Option<Log>,
    // What the game takes from it this frame.
    rows: Vec<usize>,
    actions: Vec<Action>,
    look: Vec2,
    walk: Option<Walk>,
    dismiss: bool,
    page: i32,
    slide: Vec2,
    zoom: f32,
    inventory: Option<Inventory>,
    first_person: bool,
    touched: bool,
}

impl Pad {
    pub fn new(unattended: bool) -> Self {
        Pad {
            unattended, scripted: None, known: Vec::new(), place: Place::Away, down: Vec::new(), held: Vec::new(),
            last_press: None, repeat_in: 0.0, by_pointer: false, pointer: None, in_use: false, keys_down: Vec::new(), click_down: false,
            since_log: 0.0, log: Log::create("gamepad").ok(), rows: Vec::new(), actions: Vec::new(), look: Vec2::ZERO,
            walk: None, dismiss: false, page: 0, slide: Vec2::ZERO, zoom: 0.0, inventory: None, first_person: false, touched: false,
        }
    }

    /// Rows of `movekeys.kq` held down.
    pub fn rows(&self) -> &[usize] { &self.rows }
    /// The named actions of this frame.
    pub fn actions(&self) -> &[Action] { &self.actions }
    /// How far the view turns this frame, radians: (right, down).
    pub fn look(&self) -> Vec2 { self.look }
    /// Connor's way in the Modern camera's view.
    pub fn walk(&self) -> Option<Walk> { self.walk }
    /// It is used in play now: the view is wanted back from the pointer.
    pub fn touched(&self) -> bool { self.touched }
    /// The question or help page is turned down.
    pub fn dismissed(&self) -> bool { self.dismiss }
    /// The map's page step, and its slide (layout pixels) and zoom drag.
    pub fn map(&self) -> (i32, Vec2, f32) { (self.page, self.slide, self.zoom) }

    /// The controller was used after the keyboard.
    pub fn in_use(&self) -> bool { self.in_use }

    /// The player plays with the controller now, so its buttons are shown.
    pub fn wants_hints(&self) -> bool { self.in_use && matches!(self.place, Place::Play { .. }) }

    /// What to do in the bars the player looks through.
    pub fn inventory(&self) -> Option<Inventory> { self.inventory }

    /// To first person or back, as F2.
    pub fn first_person(&self) -> bool { self.first_person }

    fn note(&mut self, line: String) {
        if let Some(log) = &mut self.log { log.detail(line); }
    }
}

/// The controllers' state, all of them taken together.
#[derive(Default)]
struct Reading {
    down: Vec<Button>,
    left: [f32; 2],
    right: [f32; 2],
    triggers: [f32; 2],
}

fn engine_button(button: Button) -> GamepadButton {
    match button {
        Button::A => GamepadButton::South,
        Button::B => GamepadButton::East,
        Button::X => GamepadButton::West,
        Button::Y => GamepadButton::North,
        Button::Lb => GamepadButton::LeftTrigger,
        Button::Rb => GamepadButton::RightTrigger,
        Button::Lt => GamepadButton::LeftTrigger2,
        Button::Rt => GamepadButton::RightTrigger2,
        Button::Up => GamepadButton::DPadUp,
        Button::Down => GamepadButton::DPadDown,
        Button::Left => GamepadButton::DPadLeft,
        Button::Right => GamepadButton::DPadRight,
        Button::L3 => GamepadButton::LeftThumb,
        Button::R3 => GamepadButton::RightThumb,
        Button::View => GamepadButton::Select,
        Button::Start => GamepadButton::Start,
    }
}

impl Reading {
    fn add(&mut self, pad: &Gamepad, before: &[Button]) {
        for button in Button::ALL {
            let engine = engine_button(button);
            let travel = pad.get(engine).unwrap_or(0.0);
            let down = match button {
                Button::Lt | Button::Rt => {
                    let side = usize::from(button == Button::Rt);
                    self.triggers[side] = self.triggers[side].max(travel);
                    gamepad::trigger_down(before.contains(&button), travel)
                }
                // A whole tap can fall between two frames.
                _ => pad.pressed(engine) || pad.just_pressed(engine),
            };
            if down && !self.down.contains(&button) { self.down.push(button); }
        }
        for (mine, stick) in [(&mut self.left, pad.left_stick()), (&mut self.right, pad.right_stick())] {
            if stick.length() > mine[0].hypot(mine[1]) { *mine = stick.to_array(); }
        }
    }
}

fn menu_key(key: MenuKey) -> KeyCode {
    match key {
        MenuKey::Up => KeyCode::ArrowUp,
        MenuKey::Down => KeyCode::ArrowDown,
        MenuKey::Left => KeyCode::ArrowLeft,
        MenuKey::Right => KeyCode::ArrowRight,
        MenuKey::Enter => KeyCode::Enter,
        MenuKey::Escape => KeyCode::Escape,
    }
}

/// Before the keyboard is translated, so both go the same way from there.
#[allow(clippy::too_many_arguments)]
pub fn read(
    pad: Option<ResMut<Pad>>,
    pads: Query<(Entity, &Gamepad, Option<&Name>)>,
    (mut raw, mut mouse): (ResMut<ButtonInput<KeyCode>>, ResMut<ButtonInput<MouseButton>>),
    mut window: Query<&mut Window, With<PrimaryWindow>>,
    change: Option<Res<WorldChange>>,
    mut menu: Option<ResMut<Menu>>,
    gui: Option<Res<Gui>>,
    modern: Option<Res<ModernCamera>>,
    (connor, doors): (Option<Res<ConnorSim>>, Option<Res<DoorSim>>),
    preferences: Option<Res<crate::option_settings::Preferences>>,
    shared: Option<Res<crate::Shared>>,
    time: Res<Time<Real>>,
) {
    let Some(mut pad) = pad else { return };
    let p = &mut *pad;
    let dt = time.delta_secs().min(0.1);
    p.actions.clear();
    p.rows.clear();
    p.inventory = None;
    p.first_person = false;
    (p.look, p.slide, p.zoom, p.page, p.dismiss, p.touched) = (Vec2::ZERO, Vec2::ZERO, 0.0, 0, false, false);

    // Which controllers there are.
    let mut now = Reading::default();
    let mut known = Vec::new();
    for (entity, state, name) in &pads {
        if p.unattended && p.scripted != Some(entity) { continue; }
        known.push((entity, name.map_or("no name".into(), |n| n.to_string())));
        now.add(state, &p.down);
    }
    if known != p.known {
        let line = if known.is_empty() { "gamepad: none connected".to_string() } else {
            format!("gamepad: connected: {}", known.iter().map(|(_, n)| n.as_str()).collect::<Vec<_>>().join(", "))
        };
        if let Some(shared) = &shared { shared.log.lock().unwrap().summary(&line); }
        p.note(line);
        p.known = known;
    }

    let front = p.unattended || window.single().is_ok_and(|w| w.focused);
    let place = match (&menu, &change, &gui) {
        _ if !front => Place::Away,
        (Some(menu), ..) => menu.pad_place(),
        (None, Some(change), _) if !change.accepts_menu() || !change.gameplay_available => Place::Away,
        (None, None, _) => Place::Away,
        (_, _, Some(gui)) if gui.popup.is_some() => Place::Question,
        (_, _, Some(gui)) if gui.panels.shown(kq8_core::panels::Panel::Map) => Place::Map,
        (_, _, gui) => {
            let crosshair = modern.as_ref().is_some_and(|m| m.driving());
            if gui.as_ref().is_some_and(|g| g.inventory_open()) { Place::Inventory { crosshair } } else { Place::Play { crosshair } }
        }
    };
    let update = connor.as_ref().map_or(0, |c| c.updates);
    if place != p.place {
        if !p.known.is_empty() { p.note(format!("connor update {update}: place {:?} -> {place:?}", p.place)); }
        if !place.same_kind(p.place) {
            p.held.clear();
            p.last_press = None;
            p.by_pointer = false;
            p.pointer = None;
        }
        p.place = place;
    }

    // Buttons: what was let go, then what is new.
    p.held.retain(|(b, _)| now.down.contains(b));
    let new: Vec<Button> = now.down.iter().copied().filter(|b| !p.down.contains(b)).collect();
    let (left, right) = (gamepad::pull(now.left), gamepad::pull(now.right));
    if raw.get_just_pressed().next().is_some() { p.in_use = false; }
    if !new.is_empty() || left != [0.0; 2] || right != [0.0; 2] { p.in_use = true; }
    for button in new {
        let at = time.elapsed_secs_f64();
        let quick = p.last_press.take().is_some_and(|(b, before)| b == button && at - before <= gamepad::TWICE_WITHIN);
        let twice = if quick { gamepad::effect_twice(button, place) } else { None };
        // After a pair the count starts again: a third press is a first one.
        if twice.is_none() { p.last_press = Some((button, at)); }
        let effect = twice.or_else(|| gamepad::effect(button, place, p.by_pointer));
        p.note(format!("connor update {update}: {}{} in {place:?}: {effect:?}", button.name(), if twice.is_some() { " twice" } else { "" }));
        match effect {
            None => {}
            Some(Effect::Do(action)) => p.actions.push(action),
            Some(Effect::Dismiss) => p.dismiss = true,
            Some(Effect::MapPage(by)) => p.page = by,
            Some(Effect::OpenInventory) => p.inventory = Some(Inventory::Open),
            Some(Effect::Inventory(what)) => p.inventory = Some(what),
            Some(Effect::FirstPerson) => p.first_person = true,
            Some(lasting) => {
                // Without the crosshair a click acts at the pointer, which
                // may be anywhere: a controller aims at the middle.
                if let (Some(false), Effect::Click | Effect::InteractClick, Ok(mut window)) = (place.in_play(), lasting, window.single_mut()) {
                    let middle = Vec2::new(window.width(), window.height()) / 2.0;
                    window.set_cursor_position(Some(middle));
                }
                if let Effect::Key(MenuKey::Up | MenuKey::Down | MenuKey::Left | MenuKey::Right) = lasting {
                    p.by_pointer = false;
                    p.repeat_in = REPEAT_AFTER;
                }
                p.held.push((button, lasting));
            }
        }
        p.touched |= place.in_play().is_some();
    }
    p.down = now.down;

    // What the held buttons keep down.
    let (mut keys, mut click) = (Vec::new(), false);
    for (_, effect) in &p.held {
        match *effect {
            Effect::Row(row) => p.rows.push(row),
            Effect::Click => click = true,
            Effect::InteractClick => { click = true; p.rows.push(gamepad::HOLD_TO_INTERACT); }
            Effect::Key(key) => keys.push(menu_key(key)),
            Effect::Do(_) | Effect::Dismiss | Effect::MapPage(_) | Effect::OpenInventory | Effect::Inventory(_) | Effect::FirstPerson => {}
        }
    }
    for key in &p.keys_down { if !keys.contains(key) { raw.release(*key); } }
    for key in &keys { if !p.keys_down.contains(key) { raw.press(*key); } }
    let arrows = [KeyCode::ArrowUp, KeyCode::ArrowDown, KeyCode::ArrowLeft, KeyCode::ArrowRight];
    if let Some(key) = keys.iter().find(|k| arrows.contains(k) && p.keys_down.contains(k)) {
        p.repeat_in -= dt;
        if p.repeat_in <= 0.0 {
            p.repeat_in = REPEAT_EVERY;
            raw.release(*key);
            raw.press(*key);
        }
    }
    p.keys_down = keys;
    if click != p.click_down {
        if click { mouse.press(MouseButton::Left) } else { mouse.release(MouseButton::Left) }
        p.click_down = click;
    }

    // The sticks.
    let before = p.walk.take();
    match place {
        Place::Play { crosshair } | Place::Inventory { crosshair } => {
            let gain = preferences.as_ref().map_or(Default::default(), |p| p.mouse).camera_gain();
            p.look = Vec2::from(gamepad::look_speed(right)) * gain * dt;
            p.touched |= p.look != Vec2::ZERO;
            if crosshair && !connor.as_ref().is_some_and(|c| c.choosing()) {
                let armed = doors.as_ref().is_some_and(|d| matches!(d.active.world.weapon_mode, WeaponMode::Hand | WeaponMode::Ranged));
                p.walk = gamepad::walk(left, armed, before);
                p.rows.extend(p.walk.map(|w| if w.back { gamepad::BACK } else { gamepad::FORWARD }));
            } else {
                p.rows.extend(gamepad::movement_rows(left));
            }
        }
        Place::Map => {
            // The picture moves against the stick: right shows more of the right.
            p.slide = Vec2::new(-right[0], right[1]) * MAP_SLIDE * dt;
            let travel = now.triggers.map(|t| if t > 0.1 { t } else { 0.0 });
            p.zoom = (travel[1] - travel[0]) * MAP_ZOOM * dt;
        }
        _ => {}
    }
    if let (true, true, Ok(mut window)) = (place.has_pointer(), left != [0.0; 2], window.single_mut()) {
        let size = Vec2::new(window.width(), window.height());
        // The system rounds the pointer to whole pixels; slow movements
        // need the parts.
        let seen = window.cursor_position();
        let from = match (p.pointer, seen) {
            (Some(mine), Some(seen)) if mine.distance(seen) < 2.0 => mine,
            (_, Some(seen)) => seen,
            (_, None) => size / 2.0,
        };
        let [x, y] = gamepad::finer(left);
        let to = (from + Vec2::new(x, -y) * POINTER_SPEED * size.y * dt).clamp(Vec2::ZERO, (size - 1.0).max(Vec2::ZERO));
        window.set_cursor_position(Some(to));
        p.pointer = Some(to);
        p.by_pointer = true;
    }
    if let (true, Place::Menu { choosing_key: false }, Some(menu)) = (p.in_use, place, menu.as_mut()) {
        let world = change.as_ref().map(|c| c.current.clone()).filter(|w| !w.is_empty()).unwrap_or("Game".into());
        // Looked at unchanged first: this runs every frame.
        if let Some(name) = menu.name_new_save(&world) { p.note(format!("the new save is named {name}")); }
    }

    p.since_log += dt;
    if (left != [0.0; 2] || right != [0.0; 2] || p.zoom != 0.0) && p.since_log >= 0.5 {
        p.since_log = 0.0;
        let facing = connor.as_ref().map_or(0.0, |c| c.walker.heading);
        p.note(format!(
            "connor update {update}: sticks: left {left:.2?}, right {right:.2?}; walk {:?}, rows {:?}, Connor faces {facing:.3}, look {:.4?}, pointer {:.0?}, map slide {:.1?} zoom {:.2}",
            p.walk, p.rows, p.look.to_array(), p.pointer.map(|v| v.to_array()), p.slide.to_array(), p.zoom));
    }
}

/// `--key pad:NAME,N` taps a button at update N, `pad-hold:NAME:UNTIL,N` holds
/// it, `pad-stick:left:X:Y:UNTIL,N` holds a stick. While a menu or question
/// stops the updates, `pad-ui:NAME,N` and `pad-ui:stick:X:Y:SECONDS,N` act one
/// after the other. They enter where a real controller's readings do.
#[derive(Default)]
pub struct Script {
    until_update: Vec<(GamepadInput, u64)>,
    until_time: Vec<GamepadInput>,
    wait: f32,
}

#[allow(clippy::too_many_arguments)]
pub fn script(
    mut commands: Commands,
    pad: Option<ResMut<Pad>>,
    queue: Option<ResMut<KeyAt>>,
    (sim, menu, gui): (Option<Res<DoorSim>>, Option<Res<Menu>>, Option<Res<Gui>>),
    time: Res<Time<Real>>,
    mut connected: MessageWriter<GamepadConnectionEvent>,
    mut raw: MessageWriter<RawGamepadEvent>,
    mut state: Local<Script>,
) {
    let (Some(mut pad), Some(mut queue)) = (pad, queue) else { return };
    if pad.scripted.is_none() {
        if !queue.0.iter().any(|(name, _)| name.starts_with("pad")) { return; }
        let entity = commands.spawn_empty().id();
        connected.write(GamepadConnectionEvent::new(entity, GamepadConnection::Connected {
            name: "test controller".into(), vendor_id: None, product_id: None,
        }));
        pad.scripted = Some(entity);
        return;
    }
    let Some(entity) = pad.scripted else { return };
    let mut set = |input: GamepadInput, value: f32| {
        raw.write(match input {
            GamepadInput::Button(b) => RawGamepadButtonChangedEvent::new(entity, b, value).into(),
            GamepadInput::Axis(a) => RawGamepadAxisChangedEvent::new(entity, a, value).into(),
        });
    };
    let update = sim.as_ref().map_or(0, |s| s.active.world.updates);
    let state = &mut *state;
    let stopped = menu.is_some() || gui.is_some_and(|g| g.popup.is_some());
    if stopped {
        for (input, _) in state.until_update.drain(..) { set(input, 0.0); }
        state.wait -= time.delta_secs().min(0.1);
        if state.wait > 0.0 { return; }
        if !state.until_time.is_empty() {
            for input in state.until_time.drain(..) { set(input, 0.0); }
            state.wait = 0.4;
            return;
        }
        let Some(next) = queue.0.iter().position(|(name, n)| name.starts_with("pad-ui:") && *n <= update) else { return };
        let word = queue.0.remove(next).0;
        let parts: Vec<&str> = word.split(':').skip(1).collect();
        state.wait = 0.1;
        if let ["stick", x, y, seconds] = parts[..] {
            for (axis, value) in [(GamepadAxis::LeftStickX, x), (GamepadAxis::LeftStickY, y)] {
                set(axis.into(), value.parse().unwrap_or(0.0));
                state.until_time.push(axis.into());
            }
            state.wait = seconds.parse().unwrap_or(0.1);
        } else if let Some(button) = parts.first().and_then(|b| Button::named(b)) {
            let input = engine_button(button).into();
            set(input, 1.0);
            state.until_time.push(input);
        }
        return;
    }
    for input in state.until_time.drain(..) { set(input, 0.0); }
    state.wait = 0.5;
    state.until_update.retain(|(input, until)| {
        if update < *until { return true; }
        set(*input, 0.0);
        false
    });
    let holds = &mut state.until_update;
    queue.0.retain(|(name, n)| {
        if *n > update || !name.starts_with("pad") || name.starts_with("pad-ui:") { return true; }
        let parts: Vec<&str> = name.split(':').collect();
        let (inputs, until): (Vec<(GamepadInput, f32)>, u64) = match parts[..] {
            ["pad", b] => (Button::named(b).map(|b| (engine_button(b).into(), 1.0)).into_iter().collect(), update + 1),
            ["pad-hold", b, until] => (Button::named(b).map(|b| (engine_button(b).into(), 1.0)).into_iter().collect(), until.parse().unwrap_or(0)),
            ["pad-stick", side, x, y, until] => {
                let axes = if side == "left" { [GamepadAxis::LeftStickX, GamepadAxis::LeftStickY] } else { [GamepadAxis::RightStickX, GamepadAxis::RightStickY] };
                (axes.into_iter().zip([x, y]).map(|(a, v)| (a.into(), v.parse().unwrap_or(0.0))).collect(), until.parse().unwrap_or(0))
            }
            _ => (Vec::new(), 0),
        };
        for (input, value) in inputs {
            set(input, value);
            holds.retain(|(i, _)| *i != input);
            holds.push((input, until));
        }
        false
    });
}

#[cfg(test)]
#[path = "gamepad_tests.rs"]
mod tests;
