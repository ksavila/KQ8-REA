//! Who has the mouse, without a window or a world on screen.
use super::*;
use bevy::ecs::system::RunSystemOnce;

fn app() -> App {
    let mut app = App::new();
    let placement = kq8_data::objects::Placement::from_section(&kq8_data::kq_text::Section { name: "Connor".into(), entries: vec![] });
    let assets = crate::load::ConnorAssets {
        base_list: "fixture.anm".into(), movements: vec![], animations: vec![], keys: vec![], camera_keys: vec![],
        collision_box: None, lips: None, potion_looks: Default::default(), late: None,
    };
    let light = crate::object_light::ObjectLight::new(Default::default(), crate::light_view::LightMode::X1,
        kq8_data::haze::Haze::new(1000.0, 2000.0, [0.0; 3]), false);
    let mut queue = bevy::ecs::world::CommandQueue::default();
    let mut commands = Commands::new(&mut queue, app.world());
    crate::connor_view::spawn_connor(&mut commands, (placement, assets), None, &mut Assets::default(), &light,
        &mut Assets::default(), &mut Log::create("modern-camera-controller").unwrap(), &crate::anim_gpu::AnimGpu::default());
    queue.apply(app.world_mut());
    let mut preferences = crate::option_settings::Preferences::isolated_for_test(std::path::Path::new("."), Default::default());
    preferences.mouse.camera_style = CameraStyle::Modern;
    let mut modern = ModernCamera::new(None, false);
    modern.log = None;
    app.insert_resource(modern)
        .insert_resource(preferences)
        .init_resource::<crate::keyboard_input::GameKeys>()
        .init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<AccumulatedMouseMotion>()
        .init_resource::<AccumulatedMouseScroll>()
        .init_resource::<crate::gui_view::MapDrag>()
        .init_resource::<crate::world_build::WorldChange>();
    app.world_mut().spawn((Window { resolution: [800, 600].into(), focused: true, ..default() }, CursorOptions::default(), PrimaryWindow));
    app.world_mut().spawn((Camera3d::default(), Transform::default()));
    app.world_mut().resource_mut::<GameCam>().started_for_test();
    app
}

fn frame(app: &mut App, x: f32) -> f32 {
    app.world_mut().resource_mut::<AccumulatedMouseMotion>().delta = Vec2::new(x, 0.0);
    app.world_mut().run_system_once(input).unwrap();
    app.world().resource::<ModernCamera>().rig.yaw
}

fn cursor(app: &mut App) -> (bool, CursorGrabMode) {
    let mut q = app.world_mut().query::<&CursorOptions>();
    let c = q.single(app.world()).unwrap();
    (c.visible, c.grab_mode)
}

const TAKEN: (bool, CursorGrabMode) = (false, CursorGrabMode::Locked);
const FREE: (bool, CursorGrabMode) = (true, CursorGrabMode::None);

#[test]
fn the_mouse_is_taken_freed_and_taken_again() {
    let mut app = app();
    let start = frame(&mut app, 500.0);
    assert_eq!(cursor(&mut app), TAKEN);
    let turned = frame(&mut app, 60.0);
    assert!(turned < start, "the frame that takes the mouse must not turn the view, the next one must");

    app.world_mut().resource_mut::<ButtonInput<MouseButton>>().press(MouseButton::Middle);
    assert_eq!(frame(&mut app, 60.0), turned, "a free pointer does not turn the view");
    assert_eq!(cursor(&mut app), FREE);
    let mut buttons = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
    buttons.clear();
    buttons.press(MouseButton::Right);
    assert!(frame(&mut app, 60.0) < turned, "the right button still drags the view");

    let mut buttons = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
    buttons.reset_all();
    buttons.press(MouseButton::Middle);
    frame(&mut app, 0.0);
    assert_eq!(cursor(&mut app), TAKEN);
    app.world_mut().resource_mut::<ButtonInput<MouseButton>>().reset_all();

    // Another program in front.
    app.world_mut().query::<&mut Window>().single_mut(app.world_mut()).unwrap().focused = false;
    frame(&mut app, 0.0);
    assert_eq!(cursor(&mut app), FREE);
}

#[test]
fn menus_and_the_classic_style_get_the_pointer_back() {
    let mut app = app();
    frame(&mut app, 0.0);
    assert_eq!(cursor(&mut app), TAKEN);
    app.world_mut().run_system_once(release).unwrap();
    assert_eq!(cursor(&mut app), FREE);
    assert!(!app.world().resource::<ModernCamera>().captured());

    frame(&mut app, 0.0);
    app.world_mut().resource_mut::<crate::option_settings::Preferences>().mouse.camera_style = CameraStyle::Classic;
    frame(&mut app, 0.0);
    assert_eq!(cursor(&mut app), FREE);
    assert!(!app.world().resource::<ModernCamera>().driving());
}

#[test]
fn a_script_that_takes_the_camera_starts_from_the_modern_view() {
    let mut app = app();
    frame(&mut app, 0.0);
    let pose = Pose { eye: [100.0, 200.0, 3000.0], tilt: -0.3, heading: 1.0, pick_start: 0.0, distance: 3000.0, blocked: None };
    app.world_mut().resource_mut::<ModernCamera>().pose = Some(pose);
    let mut game = app.world_mut().remove_resource::<GameCam>().unwrap();
    app.world_mut().resource_mut::<ModernCamera>().hand_over(&mut game);
    assert_eq!(game.drawn(), ([100.0, 200.0, 3000.0], -0.3, 1.0));
    game.follow(false, [0.0; 3]);
    // Now the script's: the Modern camera may not move it.
    let mut modern = app.world_mut().resource_mut::<ModernCamera>();
    modern.pose.as_mut().unwrap().eye = [0.0; 3];
    modern.hand_over(&mut game);
    assert_eq!(game.drawn().0, [100.0, 200.0, 3000.0]);
    app.insert_resource(game);
    frame(&mut app, 0.0);
    assert!(!app.world().resource::<ModernCamera>().driving());
    assert_eq!(cursor(&mut app), FREE);
}

#[test]
fn borrowing_the_camera_again_and_again_does_not_tilt_or_turn_the_view() {
    let mut app = app();
    frame(&mut app, 0.0);
    let before = { let m = app.world().resource::<ModernCamera>(); (m.rig.yaw, m.rig.tilt) };
    for _ in 0..4 {
        app.world_mut().resource_mut::<GameCam>().follow(false, [0.0; 3]);
        frame(&mut app, 0.0);
        assert!(!app.world().resource::<ModernCamera>().driving());
        let mut game = app.world_mut().resource_mut::<GameCam>();
        game.follow(true, [0.0; 3]);
        // What the original camera's one update between them does.
        game.adopt([0.0; 3], before.1 - 0.2, before.0 + 0.15);
        frame(&mut app, 0.0);
        let m = app.world().resource::<ModernCamera>();
        assert!(m.driving());
        assert_eq!((m.rig.yaw, m.rig.tilt), before);
    }
}
