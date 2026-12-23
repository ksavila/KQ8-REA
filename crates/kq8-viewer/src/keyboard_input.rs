//! Translate the player's configured physical keys before gameplay reads
//! its action maps. Menus keep the physical keyboard for navigation and
//! binding capture. An old binding becomes available for another action.
use bevy::input::mouse::{AccumulatedMouseScroll, MouseScrollUnit};
use bevy::prelude::*;
use kq8_core::controls::{self, Action};
use kq8_core::keyboard_menu::Bindings;
use kq8_data::GameDir;
use std::{fs, path::Path};

const LETTERS: [KeyCode; 26] = {
    use KeyCode::*;
    [
        KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyM, KeyN, KeyO,
        KeyP, KeyQ, KeyR, KeyS, KeyT, KeyU, KeyV, KeyW, KeyX, KeyY, KeyZ,
    ]
};
const NUMBERS: [KeyCode; 10] = {
    use KeyCode::*;
    [
        Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9,
    ]
};
const FUNCTIONS: [KeyCode; 12] = {
    use KeyCode::*;
    [F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12]
};
const SPECIAL: [(u8, KeyCode); 20] = {
    use KeyCode::*;
    [
        (8, Backspace),
        (9, Tab),
        (13, Enter),
        (16, ShiftLeft),
        (17, ControlLeft),
        (18, AltLeft),
        (27, Escape),
        (32, Space),
        (33, PageUp),
        (34, PageDown),
        (35, End),
        (36, Home),
        (37, ArrowLeft),
        (38, ArrowUp),
        (39, ArrowRight),
        (40, ArrowDown),
        (45, Insert),
        (46, Delete),
        (kq8_core::controls::COMMA, Comma),
        (kq8_core::controls::PERIOD, Period),
    ]
};

/// Viewer helpers that a player could press by accident beside W/S/D/A:
/// hidden objects, ground view, flying camera and lifting Connor. They work
/// only with `--dev-keys`.
const DEV_KEYS: [KeyCode; 5] = [
    KeyCode::KeyF,
    KeyCode::KeyG,
    KeyCode::KeyB,
    KeyCode::KeyH,
    KeyCode::KeyU,
];

pub fn physical(code: u8) -> Option<KeyCode> {
    match code {
        b'A'..=b'Z' => Some(LETTERS[(code - b'A') as usize]),
        b'0'..=b'9' => Some(NUMBERS[(code - b'0') as usize]),
        112..=123 => Some(FUNCTIONS[(code - 112) as usize]),
        _ => SPECIAL.iter().find(|(vk, _)| *vk == code).map(|(_, k)| *k),
    }
}

pub fn virtual_key(key: KeyCode) -> Option<u8> {
    let key = match key {
        KeyCode::ShiftRight => KeyCode::ShiftLeft,
        KeyCode::AltRight => KeyCode::AltLeft,
        KeyCode::ControlRight => KeyCode::ControlLeft,
        KeyCode::NumpadEnter => KeyCode::Enter,
        other => other,
    };
    for (base, keys) in [
        (b'A', LETTERS.as_slice()),
        (b'0', NUMBERS.as_slice()),
        (112, FUNCTIONS.as_slice()),
    ] {
        if let Some(i) = keys.iter().position(|k| *k == key) {
            return Some(base + i as u8);
        }
    }
    SPECIAL.iter().find(|(_, k)| *k == key).map(|(v, _)| *v)
}

#[derive(Resource)]
pub struct Keyboard {
    installed: Bindings,
    saved: Bindings,
    pub active: Bindings,
    template: String,
    /// `--dev-keys`.
    pub dev_keys: bool,
    /// The keys of the actions outside `movekeys.kq` (M8 modern controls).
    pub keys: controls::Keys,
    saved_keys: controls::Keys,
}

const KEYS_FILE: &str = "kq8-artifacts/controls.json";

impl Keyboard {
    pub(crate) fn load(game: &Path, dev_keys: bool) -> Self {
        let original = GameDir::open(game)
            .ok()
            .and_then(|game| game.find("movekeys.kq"))
            .and_then(|p| fs::read(p).ok())
            .unwrap_or_default();
        let installed = Bindings::read(&original).unwrap_or_default();
        let active = fs::read("kq8-artifacts/movekeys.kq")
            .ok()
            .and_then(|b| Bindings::read(&b))
            .unwrap_or_else(Bindings::modern_default);
        let keys = fs::read(KEYS_FILE)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .map(|words| controls::Keys::from_words(&words))
            .unwrap_or_default();
        Self {
            installed,
            active,
            saved: active,
            template: String::from_utf8_lossy(&original).into_owned(),
            dev_keys,
            keys,
            saved_keys: keys,
        }
    }

    pub fn store(&mut self) -> Result<(), String> {
        if self.keys != self.saved_keys {
            let bytes = serde_json::to_vec_pretty(&self.keys.words()).map_err(|e| format!("controls: {e}"))?;
            crate::option_settings::write_preferences(Path::new(KEYS_FILE), &bytes)?;
            self.saved_keys = self.keys;
        }
        if self.active == self.saved {
            return Ok(());
        }
        if Bindings::read(self.template.as_bytes()).is_none() {
            return Err("invalid or missing original movekeys.kq".into());
        }
        crate::option_settings::write_preferences(
            Path::new("kq8-artifacts/movekeys.kq"),
            self.active.file(&self.template).as_bytes(),
        )?;
        self.saved = self.active;
        Ok(())
    }

    /// The key of a named action; `None` while the player uses that key for
    /// one of the thirteen original actions, or it is a developer key now.
    pub fn action_key(&self, action: Action) -> Option<u8> {
        let key = self.keys.key(action, &self.active)?;
        let developer = self.dev_keys && physical(key).is_some_and(|k| DEV_KEYS.contains(&k));
        (action.original_row().is_some() || !developer).then_some(key)
    }

    fn logical(&self, key: KeyCode) -> Option<KeyCode> {
        let Some(code) = virtual_key(key) else {
            return Some(key);
        };
        if let Some(row) = self.active.0.iter().position(|v| *v == code) {
            return physical(self.installed.0[row]);
        }
        if DEV_KEYS.contains(&key) && !self.dev_keys {
            return None;
        }
        // A key chosen for a named action does nothing else.
        if Action::ALL.iter().any(|a| self.action_key(*a) == Some(code)) {
            return None;
        }
        (!self.installed.0.contains(&code)).then_some(key)
    }
}

/// The named actions that happened this frame.
#[derive(Default, Resource)]
pub struct Actions(Vec<Action>);

impl Actions {
    pub fn just_pressed(&self, action: Action) -> bool {
        self.0.contains(&action)
    }

    /// The wheel can turn several notches in one frame.
    pub fn times(&self, action: Action) -> usize {
        self.0.iter().filter(|a| **a == action).count()
    }
}

/// How far the wheel turned this frame, in notches; up is positive.
pub fn wheel_notches(scroll: &AccumulatedMouseScroll) -> f32 {
    if scroll.unit == MouseScrollUnit::Pixel { scroll.delta.y / 100.0 } else { scroll.delta.y }
}

fn read_actions(
    raw: Res<ButtonInput<KeyCode>>,
    map: Res<Keyboard>,
    keys: Res<GameKeys>,
    scroll: Res<AccumulatedMouseScroll>,
    pad: Option<Res<crate::gamepad_input::Pad>>,
    mut part: Local<f32>,
    mut actions: ResMut<Actions>,
) {
    actions.0.clear();
    if let Some(pad) = pad { actions.0.extend_from_slice(pad.actions()); }
    // A plain turn of the wheel chooses the item in use; with the power
    // key (Shift) it is the camera's. Fine wheels send parts of a notch.
    let turned = if keys.modify_held() { 0.0 } else { wheel_notches(&scroll) };
    if keys.modify_held() || turned * *part < 0.0 { *part = 0.0; }
    *part += turned;
    let whole = part.trunc();
    *part -= whole;
    let step = if whole > 0.0 { Action::PreviousQuest } else { Action::NextQuest };
    actions.0.extend(std::iter::repeat_n(step, whole.abs().min(8.0) as usize));
    for action in Action::ALL {
        let key = map.action_key(action);
        if key.is_some() && raw.get_just_pressed().any(|k| virtual_key(*k) == key) {
            actions.0.push(action);
        }
    }
}

/// Logs each action's key, at the start and when a remap changes it.
fn report_action_keys(map: Res<Keyboard>, shared: Option<Res<crate::Shared>>, mut last: Local<String>) {
    if !map.is_changed() { return; }
    let Some(shared) = shared else { return };
    let line = Action::ALL.map(|a| match (map.action_key(a).and_then(controls::key_word), a.default_key()) {
        (Some(key), Some(_)) => format!("{} = {key}", a.name()),
        (Some(key), None) => format!("{} = mouse wheel and {key}", a.name()),
        (None, Some(_)) => format!("{} has no key (its key is in use)", a.name()),
        (None, None) => format!("{} = mouse wheel", a.name()),
    }).join(", ");
    if *last != line {
        shared.log.lock().unwrap().summary(format!("controls: {line}"));
        *last = line;
    }
}

#[derive(Default, Resource, Deref)]
pub struct GameKeys {
    #[deref]
    buttons: ButtonInput<KeyCode>,
    original: Bindings,
    route_held: Vec<KeyCode>,
}

impl GameKeys {
    /// Keep unattended route actions pressed across physical-key translation.
    pub fn set_route_keys(&mut self, wanted: &[KeyCode]) {
        for key in self.route_held.drain(..) {
            if !wanted.contains(&key) {
                self.buttons.release(key);
            }
        }
        for &key in wanted {
            self.buttons.press(key);
        }
        self.route_held.extend_from_slice(wanted);
    }

    pub fn modify_held(&self) -> bool {
        physical(self.original.0[9]).is_some_and(|k| self.pressed(k))
    }

    pub fn change_cursor_held(&self) -> bool {
        physical(self.original.0[10]).is_some_and(|k| self.pressed(k))
    }
}

pub fn register(app: &mut App, game: &Path, dev_keys: bool) {
    app.insert_resource(Keyboard::load(game, dev_keys))
        .init_resource::<GameKeys>()
        .init_resource::<Actions>()
        .add_systems(
            PreUpdate,
            (crate::gamepad_input::read, scripted_key, translate, read_actions, report_action_keys)
                .chain()
                .after(bevy::input::InputSystems),
        )
        .add_systems(PreUpdate, crate::gamepad_input::script.before(bevy::input::InputSystems));
}

fn translate(raw: Res<ButtonInput<KeyCode>>, map: Res<Keyboard>, pad: Option<Res<crate::gamepad_input::Pad>>, mut keys: ResMut<GameKeys>) {
    // Retain the make/break semantics when both left and right modifiers
    // map to the same control, or a complete tap happens within one frame.
    let mut pressed: Vec<_> = raw.get_pressed().filter_map(|k| map.logical(*k)).collect();
    pressed.extend(keys.route_held.iter().copied());
    // The gamepad's, whatever keys the player chose for these rows.
    if let Some(pad) = &pad { pressed.extend(pad.rows().iter().filter_map(|row| physical(map.installed.0[*row]))); }
    let old: Vec<_> = keys.get_pressed().copied().collect();
    keys.original = map.installed;
    keys.buttons.clear();
    for k in old {
        if !pressed.contains(&k) {
            keys.buttons.release(k);
        }
    }
    for &k in &pressed {
        keys.buttons.press(k);
    }
    for &k in raw.get_just_pressed().filter(|k| raw.just_released(**k)) {
        let Some(key) = map.logical(k) else { continue };
        if raw
            .get_pressed()
            .any(|other| *other != k && map.logical(*other) == Some(key))
        {
            continue;
        }
        if raw.pressed(k) {
            keys.buttons.release(key);
            keys.buttons.press(key);
        } else {
            keys.buttons.press(key);
            keys.buttons.release(key);
        }
    }
}

// The acceptance test uses a single physical keypress. It travels
// through the same mapping and gameplay input systems as a real key.
fn scripted_key(
    queue: Option<ResMut<crate::gui_view::KeyAt>>,
    sim: Option<Res<crate::door_view::DoorSim>>,
    menu: Option<Res<crate::startup_menu::Menu>>,
    mut raw: ResMut<ButtonInput<KeyCode>>,
    mut scroll: Option<ResMut<AccumulatedMouseScroll>>,
    mut release: Local<Vec<KeyCode>>,
    mut held: Local<Vec<(KeyCode, u64)>>,
) {
    for k in release.drain(..) {
        raw.release(k);
    }
    let now = sim.as_ref().map(|s| s.active.world.updates);
    held.retain(|(key, until)| {
        if now.is_none_or(|n| n >= *until) {
            raw.release(*key);
            false
        } else {
            true
        }
    });
    let (Some(mut queue), Some(sim), None) = (queue, sim, menu) else {
        return;
    };
    queue.0.retain(|(name, tick)| {
        // A fixed-update click may happen many render frames after a one-frame
        // test key. Keep this physical key down through the requested update.
        if let Some(spec) = name.strip_prefix("physical-hold:") {
            if *tick > sim.active.world.updates { return true; }
            if let Some((word, until)) = spec.rsplit_once(':') {
                if let (Some(key), Ok(until)) = (controls::key_named(word).and_then(physical), until.parse::<u64>()) {
                    if until > sim.active.world.updates {
                        raw.press(key);
                        held.push((key, until));
                    }
                }
            }
            return false;
        }
        let Some(word) = name.strip_prefix("physical:") else {
            return true;
        };
        if *tick > sim.active.world.updates {
            return true;
        }
        // One notch of the mouse wheel.
        let notch = match word.to_ascii_lowercase().as_str() { "wheelup" => 1.0, "wheeldown" => -1.0, _ => 0.0 };
        if let (Some(scroll), true) = (scroll.as_mut(), notch != 0.0) { scroll.delta.y += notch; }
        if let Some(key) = controls::key_named(word).and_then(physical) {
            raw.press(key);
            release.push(key);
        }
        false
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modern_physical_keys_translate_to_original_game_actions() {
        let installed = Bindings::default();
        let active = Bindings::modern_default();
        let keyboard = Keyboard {
            installed,
            saved: active,
            active,
            template: String::new(),
            dev_keys: false,
            keys: Default::default(),
            saved_keys: Default::default(),
        };
        for (source, target) in active.0.into_iter().zip(installed.0) {
            assert_eq!(keyboard.logical(physical(source).unwrap()), physical(target));
        }
        assert_eq!(keyboard.logical(KeyCode::KeyC), Some(KeyCode::Home),
            "the modern Center Camera binding must reach Camera.sae ResetX");
        assert_eq!(keyboard.logical(KeyCode::ArrowUp), None);
    }

    #[test]
    fn developer_keys_need_the_option_unless_the_player_assigned_them() {
        let installed = Bindings::default();
        let active = Bindings::modern_default();
        let mut keyboard = Keyboard {
            installed,
            saved: active,
            active,
            template: String::new(),
            dev_keys: false,
            keys: Default::default(),
            saved_keys: Default::default(),
        };
        for key in DEV_KEYS {
            assert_eq!(keyboard.logical(key), None, "{key:?}");
        }
        assert_eq!(keyboard.logical(KeyCode::F6), Some(KeyCode::F6));
        keyboard.active.0[4] = b'G';
        assert_eq!(keyboard.logical(KeyCode::KeyG), Some(KeyCode::End), "a chosen key still runs its action");
        keyboard.active = active;
        keyboard.dev_keys = true;
        for key in DEV_KEYS {
            assert_eq!(keyboard.logical(key), Some(key));
        }
    }

    #[test]
    fn an_action_fires_once_per_press_and_yields_its_key_to_a_remap() {
        let active = Bindings::modern_default();
        let mut app = App::new();
        app.insert_resource(Keyboard { installed: Bindings::default(), saved: active, active, template: String::new(), dev_keys: false, keys: Default::default(), saved_keys: Default::default() })
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<GameKeys>()
            .init_resource::<AccumulatedMouseScroll>()
            .init_resource::<Actions>()
            .add_systems(Update, read_actions);
        let fired = |app: &mut App| {
            app.world_mut().run_schedule(Update);
            app.world().resource::<Actions>().just_pressed(Action::DrawOrSheathe)
        };
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::KeyF);
        assert!(fired(&mut app));
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().clear();
        assert!(!fired(&mut app), "holding the key is one press");
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().reset_all();
        app.world_mut().resource_mut::<Keyboard>().active.0[4] = b'F';
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::KeyF);
        assert!(!fired(&mut app), "the player chose F for walk/run");
        let mut keyboard = app.world_mut().resource_mut::<Keyboard>();
        keyboard.active = active;
        keyboard.dev_keys = true;
        assert!(!fired(&mut app), "F is the flying camera with --dev-keys");
    }

    #[test]
    fn the_wheel_chooses_items_by_whole_notches_unless_shift_is_held() {
        let active = Bindings::modern_default();
        let mut app = App::new();
        app.insert_resource(Keyboard { installed: Bindings::default(), saved: active, active, template: String::new(), dev_keys: false, keys: Default::default(), saved_keys: Default::default() })
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<GameKeys>()
            .init_resource::<AccumulatedMouseScroll>()
            .init_resource::<Actions>()
            .add_systems(Update, (translate, read_actions).chain());
        let turn = |app: &mut App, y: f32| {
            app.world_mut().resource_mut::<AccumulatedMouseScroll>().delta.y = y;
            app.world_mut().run_schedule(Update);
            let a = app.world().resource::<Actions>();
            (a.times(Action::PreviousQuest), a.times(Action::NextQuest))
        };
        assert_eq!(turn(&mut app, 1.0), (1, 0));
        assert_eq!(turn(&mut app, 0.0), (0, 0));
        assert_eq!(turn(&mut app, -2.0), (0, 2), "down is next");
        assert_eq!([turn(&mut app, -0.5), turn(&mut app, -0.5)], [(0, 0), (0, 1)], "a fine wheel");
        assert_eq!([turn(&mut app, -0.5), turn(&mut app, 0.5), turn(&mut app, 0.5)], [(0, 0), (0, 0), (1, 0)], "turning back starts again");
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::ShiftLeft);
        assert_eq!(turn(&mut app, -3.0), (0, 0), "the camera's");
    }

    #[test]
    fn interact_follows_the_players_own_key_for_it() {
        let active = Bindings::modern_default();
        let mut keyboard = Keyboard { installed: Bindings::default(), saved: active, active, template: String::new(), dev_keys: true, keys: Default::default(), saved_keys: Default::default() };
        assert_eq!(keyboard.action_key(Action::Interact), Some(b'E'));
        keyboard.active.0[10] = b'F';
        assert_eq!(keyboard.action_key(Action::Interact), Some(b'F'));
        assert_eq!(keyboard.action_key(Action::DrawOrSheathe), None);
    }

    #[test]
    fn route_game_action_remains_held_until_the_route_releases_it() {
        let installed = Bindings::default();
        let active = Bindings::modern_default();
        let mut app = App::new();
        app.insert_resource(Keyboard { installed, saved: active, active, template: String::new(), dev_keys: false, keys: Default::default(), saved_keys: Default::default() })
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<GameKeys>()
            .add_systems(Update, translate);
        app.world_mut().run_schedule(Update);
        app.world_mut().resource_mut::<GameKeys>().set_route_keys(&[KeyCode::ArrowRight]);
        assert!(app.world().resource::<GameKeys>().just_pressed(KeyCode::ArrowRight));
        app.world_mut().run_schedule(Update);
        let keys = app.world().resource::<GameKeys>();
        assert!(keys.pressed(KeyCode::ArrowRight));
        assert!(!keys.just_pressed(KeyCode::ArrowRight));
        app.world_mut().resource_mut::<GameKeys>().set_route_keys(&[]);
        assert!(app.world().resource::<GameKeys>().just_released(KeyCode::ArrowRight));
        app.world_mut().run_schedule(Update);
        assert!(!app.world().resource::<GameKeys>().pressed(KeyCode::ArrowRight));
    }

    #[test]
    fn all_thirteen_actions_receive_only_the_assigned_press_and_release() {
        let installed = Bindings::default();
        let mut configured = installed;
        for (i, v) in configured.0.iter_mut().enumerate() {
            *v = b'A' + i as u8;
        }
        let mut app = App::new();
        app.insert_resource(Keyboard {
            installed,
            saved: configured,
            active: configured,
            template: String::new(),
            dev_keys: false,
            keys: Default::default(),
            saved_keys: Default::default(),
        })
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<GameKeys>()
        .add_systems(Update, translate);
        for (source, target) in configured.0.into_iter().zip(installed.0) {
            let (source, target) = (physical(source).unwrap(), physical(target).unwrap());
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(target);
            app.world_mut().run_schedule(Update);
            assert!(
                !app.world().resource::<GameKeys>().pressed(target),
                "old binding {target:?}"
            );
            let mut raw = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            raw.release(target);
            raw.clear();
            raw.press(source);
            app.world_mut().run_schedule(Update);
            let keys = app.world().resource::<GameKeys>();
            assert!(keys.just_pressed(target) && !keys.pressed(source));
            let mut raw = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            raw.clear();
            raw.release(source);
            app.world_mut().run_schedule(Update);
            assert!(app.world().resource::<GameKeys>().just_released(target));
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .clear();
        }
    }
}
