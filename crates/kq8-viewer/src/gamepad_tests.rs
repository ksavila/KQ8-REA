//! The reader from the engine's gamepad to the game's input, without a
//! window or a real controller.
use super::*;
use bevy::ecs::system::RunSystemOnce;

fn app() -> (App, Entity) {
    let mut app = App::new();
    let mut pad = Pad::new(false);
    pad.log = None;
    app.insert_resource(pad)
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<Time<Real>>();
    app.world_mut().spawn((Window { resolution: [800, 600].into(), focused: true, ..default() }, PrimaryWindow));
    let controller = app.world_mut().spawn(Gamepad::default()).id();
    (app, controller)
}

/// One frame in play: a world is in, no menu.
fn frame(app: &mut App) {
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().clear();
    app.world_mut().resource_mut::<ButtonInput<MouseButton>>().clear();
    app.world_mut().run_system_once(read).unwrap();
    // The engine does this before the next frame's readings.
    let mut pads = app.world_mut().query::<&mut Gamepad>();
    for mut pad in pads.iter_mut(app.world_mut()) { pad.digital_mut().clear(); }
}

fn playing(app: &mut App) {
    let mut change = WorldChange::default();
    change.current = "Fixture".into();
    change.gameplay_available = true;
    app.insert_resource(change);
}

fn set(app: &mut App, controller: Entity, button: Button, value: f32) {
    let mut state = app.world_mut().get_mut::<Gamepad>(controller).unwrap();
    let engine = engine_button(button);
    state.analog_mut().set(engine, value);
    if value > 0.5 { state.digital_mut().press(engine) } else { state.digital_mut().release(engine) }
}

#[test]
fn buttons_become_rows_clicks_and_actions_and_are_let_go() {
    let (mut app, c) = app();
    playing(&mut app);
    for b in [Button::A, Button::Y, Button::Rt, Button::Start] { set(&mut app, c, b, 1.0); }
    frame(&mut app);
    let pad = app.world().resource::<Pad>();
    assert_eq!((pad.rows(), pad.actions()), (&[5][..], &[Action::DrawOrSheathe][..]));
    assert!(app.world().resource::<ButtonInput<MouseButton>>().just_pressed(MouseButton::Left));
    assert!(app.world().resource::<ButtonInput<KeyCode>>().just_pressed(KeyCode::Escape));
    frame(&mut app);
    let pad = app.world().resource::<Pad>();
    assert_eq!((pad.rows(), pad.actions().len()), (&[5][..], 0), "held: the action happens once");
    assert!(app.world().resource::<ButtonInput<MouseButton>>().pressed(MouseButton::Left));
    for b in Button::ALL { set(&mut app, c, b, 0.0); }
    frame(&mut app);
    assert!(app.world().resource::<Pad>().rows().is_empty());
    assert!(!app.world().resource::<ButtonInput<MouseButton>>().pressed(MouseButton::Left));
    assert!(!app.world().resource::<ButtonInput<KeyCode>>().pressed(KeyCode::Escape));
}

#[test]
fn nothing_held_survives_a_window_behind_or_a_lost_controller() {
    for lose_controller in [false, true] {
        let (mut app, c) = app();
        playing(&mut app);
        set(&mut app, c, Button::Rt, 1.0);
        set(&mut app, c, Button::A, 1.0);
        frame(&mut app);
        if lose_controller {
            app.world_mut().despawn(c);
        } else {
            app.world_mut().query::<&mut Window>().single_mut(app.world_mut()).unwrap().focused = false;
        }
        frame(&mut app);
        assert!(app.world().resource::<Pad>().rows().is_empty(), "lost controller: {lose_controller}");
        assert!(!app.world().resource::<ButtonInput<MouseButton>>().pressed(MouseButton::Left));
    }
}

#[test]
fn b_opens_the_bars_at_once_and_only_once() {
    let (mut app, c) = app();
    playing(&mut app);
    set(&mut app, c, Button::B, 1.0);
    frame(&mut app);
    assert_eq!(app.world().resource::<Pad>().inventory(), Some(Inventory::Open));
    for _ in 0..3 {
        frame(&mut app);
        let pad = app.world().resource::<Pad>();
        assert!(pad.inventory().is_none() && pad.actions().is_empty());
    }
}

#[test]
fn r3_twice_quickly_changes_the_view_and_once_centres_it() {
    let (mut app, c) = app();
    playing(&mut app);
    // A press after `wait` ms, let go one frame later: (centred, first person).
    let press = |app: &mut App, button: Button, wait: u64| {
        app.world_mut().resource_mut::<Time<Real>>().update_with_duration(std::time::Duration::from_millis(wait));
        set(app, c, button, 1.0);
        frame(app);
        let pad = app.world().resource::<Pad>();
        let seen = (pad.rows().contains(&gamepad::CENTRE), pad.first_person());
        frame(app);
        assert!(!app.world().resource::<Pad>().first_person(), "held: it happens once");
        set(app, c, button, 0.0);
        frame(app);
        seen
    };
    let (centres, changes) = ((true, false), (false, true));
    assert_eq!(press(&mut app, Button::R3, 1000), centres);
    assert_eq!(press(&mut app, Button::R3, 200), changes);
    assert_eq!(press(&mut app, Button::R3, 200), centres, "a third press starts again");
    assert_eq!(press(&mut app, Button::R3, 200), changes);
    assert_eq!(press(&mut app, Button::R3, 1000), centres);
    assert_eq!(press(&mut app, Button::R3, 500), centres, "too slow");
    press(&mut app, Button::L3, 100);
    assert_eq!(press(&mut app, Button::R3, 100), centres, "another button between them");
}

#[test]
fn hints_follow_the_device_in_use_and_only_in_play() {
    let (mut app, c) = app();
    playing(&mut app);
    frame(&mut app);
    assert!(!app.world().resource::<Pad>().wants_hints(), "connected, but not used");
    set(&mut app, c, Button::R3, 1.0);
    frame(&mut app);
    set(&mut app, c, Button::R3, 0.0);
    frame(&mut app);
    assert!(app.world().resource::<Pad>().wants_hints(), "they stay when the button is let go");
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::KeyW);
    app.world_mut().run_system_once(read).unwrap();
    assert!(!app.world().resource::<Pad>().wants_hints(), "the keyboard took over");
    set(&mut app, c, Button::R3, 1.0);
    frame(&mut app);
    assert!(app.world().resource::<Pad>().wants_hints());
    app.world_mut().query::<&mut Window>().single_mut(app.world_mut()).unwrap().focused = false;
    frame(&mut app);
    assert!(!app.world().resource::<Pad>().wants_hints(), "not in play");
}

#[test]
fn a_timed_test_run_ignores_the_real_controller() {
    let (mut app, c) = app();
    playing(&mut app);
    app.world_mut().resource_mut::<Pad>().unattended = true;
    set(&mut app, c, Button::A, 1.0);
    frame(&mut app);
    assert!(app.world().resource::<Pad>().rows().is_empty());
    app.world_mut().resource_mut::<Pad>().scripted = Some(c);
    frame(&mut app);
    assert_eq!(app.world().resource::<Pad>().rows(), [5]);
}
